macro_rules! define {
    () => {
        /// Generate `DI<T>` and `Option<T>` implementations of a trait. (attribute macro)
        ///
        /// * `impl<T: Trait + ?Sized> Trait for DI<T>` delegates every `&self` method to `T`.
        /// * `impl<T: Trait> Trait for Option<T>` delegates to `T` on `Some`, and does
        ///   what `#[when_null_object(<expr>)]` (or the default implementation) says on `None`.
        ///
        /// With both, `Option<DI<dyn Trait>>` implements the trait. It also implements `NullObject`
        /// for `dyn Trait`, so the trait must be dyn compatible, and
        /// `def_di_provider!(dyn Trait by null_object)` and `DI::<dyn Trait>::null_object()` give the null object.
        ///
        /// ```ignore
        /// #[impl_null_object] // either above or below #[async_trait]
        /// #[async_trait]
        /// pub trait Transactor: DITarget {
        ///     #[when_null_object(Ok(Ctx::none()))]
        ///     async fn begin(&self) -> anyhow::Result<Ctx>;
        ///
        ///     #[when_null_object(Ok(()))]
        ///     async fn commit(&self, ctx: Ctx) -> anyhow::Result<()>;
        ///
        ///     // without #[when_null_object], the default implementation runs on `None`
        ///     fn enabled(&self) -> bool {
        ///         false
        ///     }
        /// }
        ///
        /// def_di_provider!(dyn Transactor by null_object);
        /// ```
        #[proc_macro_error]
        #[proc_macro_attribute]
        pub fn impl_null_object(attr: TokenStream, input: TokenStream) -> TokenStream {
            impl_null_object::exec(attr.into(), input.into()).into()
        }
    };
}
pub(crate) use define;

use proc_macro_error::abort;
use proc_macro2::{TokenStream as TokenStream2, TokenTree};
use quote::{format_ident, quote};
use syn::{
    Attribute, Expr, FnArg, GenericArgument, GenericParam, Ident, ItemTrait, Meta, PathArguments,
    ReceiverKind, ReturnType, Safety, Signature, TraitItem, TraitItemFn, TraitItemType, Type,
    TypeParamBound, WherePredicate, parse_quote, parse2, spanned::Spanned,
};

use crate::helper::partition_attrs;

const WHEN_NULL_OBJECT: &str = "when_null_object";

pub fn exec(attr: TokenStream2, input: TokenStream2) -> TokenStream2 {
    if !attr.is_empty() {
        abort!(attr, "#[impl_null_object] takes no arguments");
    }
    let span = input.span();
    let mut item_trait = parse2::<ItemTrait>(input)
        .unwrap_or_else(|e| abort!(span, format!("#[impl_null_object] must be on a trait: {e}")));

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
    let mut option_items = Vec::new();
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
                        "#[impl_null_object] can not delegate `{}` through `DI<T>`", f.sig.ident;
                        help = "only `&self` methods can be delegated. Give it a default implementation to leave it to the default"
                    ),
                    // left to the default implementation
                    _ => {}
                }

                match receiver {
                    Receiver::Ref | Receiver::RefMut | Receiver::Value => {
                        let body = null_object_body(f, when_null_object);
                        option_items.push(build_fn_for_option(f, &trait_path, &inner, body));
                    }
                    // left to the default implementation
                    Receiver::Other => {
                        if let Some(expr) = when_null_object {
                            abort!(
                                expr,
                                "#[when_null_object] has no effect on `{}`", f.sig.ident;
                                help = "a method without `self` (or with a typed `self`) can not tell `Some` from `None`, so the default implementation is used"
                            );
                        }
                    }
                }
            }
            TraitItem::Type(t) => {
                if !t.generics.params.is_empty() {
                    abort!(
                        t,
                        "#[impl_null_object] does not support a generic associated type";
                        help = "a trait with a generic associated type can not be used as `dyn Trait`"
                    );
                }
                let copied_attrs = copied_attrs(&t.attrs);
                let ident = &t.ident;
                let impl_item = quote! {
                    #(#copied_attrs)*
                    type #ident = <#inner as #trait_path>::#ident;
                };
                di_items.push(impl_item.clone());
                option_items.push(impl_item);
                assoc_types.push(t.clone());
            }
            TraitItem::Const(c) => abort!(
                c,
                "#[impl_null_object] does not support an associated const";
                help = "a trait with an associated const can not be used as `dyn Trait`"
            ),
            other => abort!(
                other,
                "#[impl_null_object] does not support this item in a trait"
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
    let option_generics = {
        let mut g = item_trait.generics.clone();
        g.params.push(parse_quote!(#inner: #trait_path));
        g
    };
    let (di_impl_generics, _, di_where_clause) = di_generics.split_for_impl();
    let (option_impl_generics, _, option_where_clause) = option_generics.split_for_impl();
    let null_object_impl = build_null_object_impl(&item_trait, &assoc_types);

    quote! {
        #item_trait

        // The generated impls refer to the trait and its methods, which may be deprecated.
        #[allow(deprecated)]
        #(#async_trait_attrs)*
        #unsafety impl #di_impl_generics #trait_path for portaldi::DI<#inner> #di_where_clause {
            #(#di_items)*
        }

        #[allow(deprecated)]
        #(#async_trait_attrs)*
        #unsafety impl #option_impl_generics #trait_path for ::core::option::Option<#inner> #option_where_clause {
            #(#option_items)*
        }

        #null_object_impl
    }
}

/// `impl NullObject for dyn Trait<.., Assoc = __PortaldiAssoc>`. Associated types must be
/// specified in a trait object, so each of them becomes a type parameter of the impl.
fn build_null_object_impl(item_trait: &ItemTrait, assoc_types: &[TraitItemType]) -> TokenStream2 {
    let trait_ident = &item_trait.ident;
    let mut generics = item_trait.generics.clone();
    let mut args: Vec<TokenStream2> = item_trait
        .generics
        .params
        .iter()
        .map(|p| match p {
            GenericParam::Lifetime(l) => {
                let l = &l.lifetime;
                quote! { #l }
            }
            GenericParam::Type(t) => {
                let ident = &t.ident;
                quote! { #ident }
            }
            GenericParam::Const(c) => {
                let ident = &c.ident;
                quote! { #ident }
            }
        })
        .collect();
    for t in assoc_types {
        let ident = &t.ident;
        let param = format_ident!("__PortaldiAssoc{}", ident);
        let bounds = &t.bounds;
        generics.params.push(parse_quote!(#param: #bounds));
        args.push(quote! { #ident = #param });
    }
    // A trait object is `'static` by default, and so must be the null object coerced into it.
    let static_bounds: Vec<TokenStream2> = generics
        .params
        .iter()
        .filter_map(|p| match p {
            GenericParam::Lifetime(l) => {
                let l = &l.lifetime;
                Some(quote! { #l: 'static })
            }
            GenericParam::Type(t) => {
                let ident = &t.ident;
                Some(quote! { #ident: 'static })
            }
            GenericParam::Const(_) => None,
        })
        .collect();
    generics.make_where_clause().predicates.extend(
        static_bounds
            .into_iter()
            .map(|b| -> WherePredicate { parse_quote!(#b) }),
    );
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let args = (!args.is_empty()).then(|| quote! { <#(#args),*> });
    let dyn_trait = quote! { dyn #trait_ident #args };

    quote! {
        #[allow(deprecated)]
        impl #impl_generics portaldi::NullObject for #dyn_trait #where_clause {
            fn null_object_in_di() -> portaldi::DI<Self> {
                portaldi::DI::new(<Self as portaldi::NullObject>::null_object())
            }
        }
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

fn build_fn_for_option(
    f: &TraitItemFn,
    trait_path: &TokenStream2,
    inner: &Ident,
    null_object_body: TokenStream2,
) -> TokenStream2 {
    let copied_attrs = copied_attrs(&f.attrs);
    let RenamedArgs {
        sig,
        arg_idents,
        rebinds,
    } = rename_args(&f.sig);
    let call = delegate(
        &sig,
        trait_path,
        inner,
        quote! { __portaldi_inner },
        &arg_idents,
    );
    quote! {
        #(#copied_attrs)*
        #sig {
            match self {
                ::core::option::Option::Some(__portaldi_inner) => #call,
                ::core::option::Option::None => {
                    #(#rebinds)*
                    #null_object_body
                }
            }
        }
    }
}

struct RenamedArgs {
    sig: Signature,
    arg_idents: Vec<Ident>,
    /// Binds the original patterns, so that `#[when_null_object]` and the default
    /// implementation can refer to the arguments by their names.
    rebinds: Vec<TokenStream2>,
}

/// Renames the arguments, so that pattern arguments and the names async-trait uses
/// (`__arg0`) do not collide.
fn rename_args(sig: &Signature) -> RenamedArgs {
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

fn delegate(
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

/// `#[when_null_object]`, or the default implementation run on the `Option<T>`.
fn null_object_body(f: &TraitItemFn, when_null_object: Option<Expr>) -> TokenStream2 {
    match (when_null_object, &f.default) {
        (Some(expr), _) => match async_trait_output(&f.sig) {
            // The output type is annotated, because it can not be inferred through `dyn Future`.
            Some(output) => quote! {
                ::std::boxed::Box::pin(async move {
                    let __portaldi_ret: #output = #expr;
                    __portaldi_ret
                })
            },
            None => quote! { #expr },
        },
        // A default implementation rewritten by async-trait already returns `Box::pin(..)`.
        (None, Some(block)) => quote! { #block },
        (None, None) => abort!(
            f.sig,
            "no value for `{}` when it is a null object", f.sig.ident;
            help = "add #[when_null_object(<expr>)] to the method, or give it a default implementation"
        ),
    }
}

/// The `Output` of the future, if the method has been rewritten by async-trait, that is,
/// `#[impl_null_object]` is expanded after `#[async_trait]` (e.g. placed below it, or by
/// another macro that adds it). Such a method returns
/// `Pin<Box<dyn Future<Output = T> + Send + 'async_trait>>` instead of being `async`.
fn async_trait_output(sig: &Signature) -> Option<&Type> {
    let rewritten = sig
        .generics
        .params
        .iter()
        .any(|p| matches!(p, GenericParam::Lifetime(l) if l.lifetime.ident == "async_trait"));
    if !rewritten {
        return None;
    }
    let output = match &sig.output {
        ReturnType::Type(_, ty) => last_type_arg(ty)
            .and_then(last_type_arg)
            .and_then(|ty| match ty {
                Type::TraitObject(t) => t.bounds.iter().find_map(|b| match b {
                    TypeParamBound::Trait(t) => t.path.segments.last(),
                    _ => None,
                }),
                _ => None,
            })
            .and_then(|future| match &future.arguments {
                PathArguments::AngleBracketed(args) => args.args.iter().find_map(|a| match a {
                    GenericArgument::AssocType(t) if t.ident == "Output" => Some(&t.ty),
                    _ => None,
                }),
                _ => None,
            }),
        ReturnType::Default => None,
    };
    Some(output.unwrap_or_else(|| {
        abort!(
            sig,
            "#[impl_null_object] can not read the future returned by `{}`", sig.ident;
            help = "expected `Pin<Box<dyn Future<Output = T> + ..>>` rewritten by async-trait"
        )
    }))
}

/// `T` of `Pin<T>` or `Box<T>`.
fn last_type_arg(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else {
        return None;
    };
    match &path.path.segments.last()?.arguments {
        PathArguments::AngleBracketed(args) => args.args.iter().find_map(|a| match a {
            GenericArgument::Type(t) => Some(t),
            _ => None,
        }),
        _ => None,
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

enum Receiver {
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
fn copied_attrs(attrs: &[Attribute]) -> Vec<&Attribute> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("cfg") || a.path().is_ident("allow"))
        .collect()
}
