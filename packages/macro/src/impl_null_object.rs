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
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{
    Expr, GenericArgument, GenericParam, Ident, ItemTrait, PathArguments, ReturnType, Signature,
    TraitItemFn, TraitItemType, Type, TypeParamBound, WherePredicate, parse_quote,
};

use crate::helper::{
    DelegateImpls, DelegatedFn, Receiver, RenamedArgs, build_delegate_impls, copied_attrs,
    delegate, parse_trait, rename_args,
};

const MACRO_NAME: &str = "#[impl_null_object]";

pub fn exec(attr: TokenStream2, input: TokenStream2) -> TokenStream2 {
    let item_trait = parse_trait(MACRO_NAME, attr, input);
    let DelegateImpls {
        item_trait,
        di_impl,
        fns,
        assoc_items,
        assoc_types,
        async_trait_attrs,
        trait_path,
        inner,
    } = build_delegate_impls(MACRO_NAME, item_trait);

    let mut option_items = assoc_items;
    for DelegatedFn {
        f,
        receiver,
        when_null_object,
    } in fns
    {
        match receiver {
            Receiver::Ref | Receiver::RefMut | Receiver::Value => {
                let body = null_object_body(&f, when_null_object);
                option_items.push(build_fn_for_option(&f, &trait_path, &inner, body));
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

    let unsafety = &item_trait.unsafety;
    let option_generics = {
        let mut g = item_trait.generics.clone();
        g.params.push(parse_quote!(#inner: #trait_path));
        g
    };
    let (option_impl_generics, _, option_where_clause) = option_generics.split_for_impl();
    let null_object_impl = build_null_object_impl(&item_trait, &assoc_types);

    quote! {
        #item_trait

        #di_impl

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
