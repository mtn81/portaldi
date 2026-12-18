use proc_macro_error::abort;
use proc_macro2::{TokenStream as TokenStream2, TokenTree};
use quote::{format_ident, quote};
use syn::{
    Attribute, Expr, FnArg, Ident, ItemTrait, Meta, ReceiverKind, Safety, Signature, TraitItem,
    TraitItemFn, TraitItemType, parse_quote, parse2, spanned::Spanned,
};

use super::partition_attrs;

const WHEN_NULL_OBJECT: &str = "when_null_object";

pub fn parse_trait(macro_name: &str, attr: TokenStream2, input: TokenStream2) -> ItemTrait {
    if !attr.is_empty() {
        abort!(attr, "{} takes no arguments", macro_name);
    }
    let span = input.span();
    parse2::<ItemTrait>(input)
        .unwrap_or_else(|e| abort!(span, format!("{macro_name} must be on a trait: {e}")))
}

/// The trait read by `build_delegate_impls`, and its `DI<T>` implementation.
pub struct DelegateImpls {
    /// The trait without `#[when_null_object]`, to be output as is.
    pub item_trait: ItemTrait,
    /// `impl<T: Trait + ?Sized> Trait for DI<T>`.
    pub di_impl: TokenStream2,
    pub fns: Vec<DelegatedFn>,
    /// The associated types and consts delegated to `T`, which can be put in any
    /// implementation whose type parameter is `inner`.
    pub assoc_items: Vec<TokenStream2>,
    pub assoc_types: Vec<TraitItemType>,
    pub async_trait_attrs: Vec<Attribute>,
    pub trait_path: TokenStream2,
    /// The type parameter `T` of the implementations.
    pub inner: Ident,
}

pub struct DelegatedFn {
    pub f: TraitItemFn,
    pub receiver: Receiver,
    pub when_null_object: Option<Expr>,
}

/// Builds `impl<T: Trait + ?Sized> Trait for DI<T>`, which delegates to `T`.
pub fn build_delegate_impls(macro_name: &str, mut item_trait: ItemTrait) -> DelegateImpls {
    let async_trait_attrs: Vec<Attribute> = item_trait
        .attrs
        .iter()
        .filter(|a| mentions_async_trait(a))
        .cloned()
        .collect();

    let trait_ident = item_trait.ident.clone();
    let (_, trait_ty_generics, _) = item_trait.generics.split_for_impl();
    let trait_path = quote! { #trait_ident #trait_ty_generics };
    let inner = format_ident!("__PortaldiT");

    let mut di_items = Vec::new();
    let mut fns = Vec::new();
    let mut assoc_items = Vec::new();
    let mut assoc_types = Vec::new();
    for trait_item in item_trait.items.iter_mut() {
        match trait_item {
            TraitItem::Fn(f) => {
                let when_null_object = take_when_null_object(f);
                let receiver = receiver_of(&f.sig);
                match receiver {
                    Receiver::Ref => di_items.push(build_fn_for_di(f, &trait_path, &inner)),
                    _ if f.default.is_none() => abort!(
                        f.sig,
                        "{} can not delegate `{}` through `DI<T>`", macro_name, f.sig.ident;
                        help = "only `&self` methods can be delegated. Give it a default implementation to leave it to the default"
                    ),
                    // left to the default implementation
                    _ => {}
                }
                fns.push(DelegatedFn {
                    f: f.clone(),
                    receiver,
                    when_null_object,
                });
            }
            TraitItem::Type(t) => {
                if !t.generics.params.is_empty() {
                    abort!(
                        t,
                        "{} does not support a generic associated type",
                        macro_name
                    );
                }
                let copied_attrs = copied_attrs(&t.attrs);
                let ident = &t.ident;
                assoc_items.push(quote! {
                    #(#copied_attrs)*
                    type #ident = <#inner as #trait_path>::#ident;
                });
                assoc_types.push(t.clone());
            }
            // A trait with an associated const is not dyn compatible, so `T` of `DI<T>` is sized.
            TraitItem::Const(c) => {
                let copied_attrs = copied_attrs(&c.attrs);
                let ident = &c.ident;
                let ty = &c.ty;
                assoc_items.push(quote! {
                    #(#copied_attrs)*
                    const #ident: #ty = <#inner as #trait_path>::#ident;
                });
            }
            other => abort!(
                other,
                "{} does not support this item in a trait",
                macro_name
            ),
        }
    }

    let unsafety = &item_trait.unsafety;
    let di_generics = {
        let mut g = item_trait.generics.clone();
        g.params
            .push(parse_quote!(#inner: #trait_path + ?::core::marker::Sized));
        g
    };
    let (di_impl_generics, _, di_where_clause) = di_generics.split_for_impl();
    let di_impl = quote! {
        // The generated impls refer to the trait and its methods, which may be deprecated.
        #[allow(deprecated)]
        #(#async_trait_attrs)*
        #unsafety impl #di_impl_generics #trait_path for portaldi::DI<#inner> #di_where_clause {
            #(#assoc_items)*
            #(#di_items)*
        }
    };

    DelegateImpls {
        item_trait,
        di_impl,
        fns,
        assoc_items,
        assoc_types,
        async_trait_attrs,
        trait_path,
        inner,
    }
}

fn build_fn_for_di(f: &TraitItemFn, trait_path: &TokenStream2, inner: &Ident) -> TokenStream2 {
    let copied_attrs = copied_attrs(&f.attrs);
    let RenamedArgs {
        sig, arg_idents, ..
    } = rename_args(&f.sig);
    let call = delegate(&sig, trait_path, inner, quote! { &**self }, &arg_idents);
    quote! {
        #(#copied_attrs)*
        #sig {
            #call
        }
    }
}

pub struct RenamedArgs {
    pub sig: Signature,
    pub arg_idents: Vec<Ident>,
    /// Binds the original patterns, so that `#[when_null_object]` and the default
    /// implementation can refer to the arguments by their names.
    pub rebinds: Vec<TokenStream2>,
}

/// Renames the arguments, so that pattern arguments and the names async-trait uses
/// (`__arg0`) do not collide.
pub fn rename_args(sig: &Signature) -> RenamedArgs {
    let mut sig = sig.clone();
    let mut arg_idents = Vec::new();
    let mut rebinds = Vec::new();
    for (i, arg) in sig.inputs.iter_mut().enumerate() {
        if let FnArg::Typed(pat_type) = arg {
            let arg_ident = format_ident!("__portaldi_arg{}", i);
            let pat = pat_type.pat.clone();
            *pat_type.pat = parse_quote!(#arg_ident);
            pat_type.attrs.clear();
            rebinds.push(quote! {
                #[allow(unused_variables, unused_mut)]
                let #pat = #arg_ident;
            });
            arg_idents.push(arg_ident);
        }
    }
    RenamedArgs {
        sig,
        arg_idents,
        rebinds,
    }
}

pub fn delegate(
    sig: &Signature,
    trait_path: &TokenStream2,
    inner: &Ident,
    receiver: TokenStream2,
    arg_idents: &[Ident],
) -> TokenStream2 {
    let ident = &sig.ident;
    let await_ = sig.asyncness.map(|_| quote! { .await });
    let unsafe_ = matches!(sig.safety, Safety::Unsafe(_)).then(|| quote! { unsafe });
    quote! {
        #unsafe_ { <#inner as #trait_path>::#ident(#receiver, #(#arg_idents),*) } #await_
    }
}

fn take_when_null_object(f: &mut TraitItemFn) -> Option<Expr> {
    let (found, rest) = partition_attrs(&f.attrs, WHEN_NULL_OBJECT);
    f.attrs = rest;
    if let Some(dup) = found.get(1) {
        abort!(dup, "#[when_null_object] is specified more than once");
    }
    let attr = found.first()?;
    Some(attr.parse_args::<Expr>().unwrap_or_else(|e| {
        abort!(
            attr,
            format!("invalid #[when_null_object]: {e}");
            help = "usage: #[when_null_object(<expression returned when it is a null object>)]"
        )
    }))
}

pub enum Receiver {
    /// `&self`: delegated by both `DI<T>` and `Option<T>`.
    Ref,
    /// `&mut self`: delegated by `Option<T>` only, because `DI<T>` does not lend `&mut T`.
    RefMut,
    /// `self`: delegated by `Option<T>` only, because `DI<T>` can not move `T` out.
    Value,
    /// No `self`, or a typed `self` such as `self: Box<Self>`: left to the default implementation.
    Other,
}

/// Bounds on `Self` (such as `where Self: Sized`) are not checked, and are left to rustc,
/// because whether they hold for `T` depends on the trait and can not be decided from the syntax.
fn receiver_of(sig: &Signature) -> Receiver {
    match sig.receiver().map(|r| &r.kind) {
        Some(ReceiverKind::Reference(_, _, None)) => Receiver::Ref,
        Some(ReceiverKind::Reference(_, _, Some(_))) => Receiver::RefMut,
        Some(ReceiverKind::Value) => Receiver::Value,
        _ => Receiver::Other,
    }
}

/// `#[async_trait]`, `#[async_trait(?Send)]`, `#[async_trait::async_trait]` or a `cfg_attr` containing one.
fn mentions_async_trait(attr: &Attribute) -> bool {
    if attr
        .path()
        .segments
        .last()
        .is_some_and(|s| s.ident == "async_trait")
    {
        return true;
    }
    match &attr.meta {
        Meta::List(list) if list.path.is_ident("cfg_attr") => {
            contains_ident(&list.tokens, "async_trait")
        }
        _ => false,
    }
}

fn contains_ident(tokens: &TokenStream2, name: &str) -> bool {
    tokens.clone().into_iter().any(|t| match t {
        TokenTree::Ident(i) => i == name,
        TokenTree::Group(g) => contains_ident(&g.stream(), name),
        _ => false,
    })
}

/// `#[cfg]` must match the trait. `#[allow]` is also copied, because async-trait adds it to
/// the methods for the code it generates.
pub fn copied_attrs(attrs: &[Attribute]) -> Vec<&Attribute> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("cfg") || a.path().is_ident("allow"))
        .collect()
}
