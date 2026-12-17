use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use regex::Regex;
use syn::{Ident, Visibility};

use crate::helper::{Generics_, ProvideTarget};

pub fn build_provider(
    ident: &Ident,
    provide_target: &ProvideTarget,
    is_async: bool,
    for_trait: bool,
    vis: Option<&Visibility>,
) -> TokenStream {
    let type_params_str = provide_target.generics.type_params_str();
    let provider_type = format_ident!("{}{}Provider", provide_target.ident, type_params_str);
    let provide_target_ident = &provide_target.ident;
    let provide_target_generics = &provide_target.generics;
    let dyn_keyword = if for_trait { Some(quote!(dyn)) } else { None };
    let vis = vis.map(|vis| quote!(#vis)).unwrap_or(quote!(pub));
    if is_async {
        let asyn_trait_attr = async_trait_attr();
        quote! {
            #vis struct #provider_type;

            #asyn_trait_attr
            impl portaldi::AsyncDIProvider for #provider_type {
                type Output = #dyn_keyword #provide_target_ident #provide_target_generics;
                async fn di_on(container: &portaldi::DIContainer) -> portaldi::DI<Self::Output> {
                    #ident::di_on(container).await
                }
            }
        }
    } else {
        quote! {
            #vis struct #provider_type;

            impl portaldi::DIProvider for #provider_type {
                type Output = #dyn_keyword #provide_target_ident #provide_target_generics;
                fn di_on(container: &portaldi::DIContainer) -> portaldi::DI<Self::Output> {
                    #ident::di_on(container)
                }
            }
        }
    }
}

pub fn build_provider_by_env(ident: &Ident, is_async: bool) -> TokenStream {
    let ident_str = &ident.to_string();
    let provider_target_cap = std::env::var("PORTALDI_PROVIDER_PATTERN")
        .ok()
        .as_ref()
        .and_then(|pattern| {
            let re = Regex::new(pattern).unwrap();
            re.captures(ident_str)
        });

    if let Some(cap) = provider_target_cap {
        let provide_target = ProvideTarget {
            ident: quote::format_ident!("{}", &cap[1]),
            generics: Generics_::default(),
        };
        build_provider(ident, &provide_target, is_async, true, None)
    } else {
        quote! {}
    }
}

// Must match the `single_thread` alias of portaldi-core. The alias is not
// visible in the user's crate where this code is compiled, so the target
// condition is spelled out, while `multi-thread` is resolved here at expansion.
pub fn async_trait_attr() -> proc_macro2::TokenStream {
    if cfg!(feature = "multi-thread") {
        quote! {
            #[async_trait::async_trait]
        }
    } else {
        quote! {
            #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
            #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
        }
    }
}

/// Must be expanded inside a provider impl, where `Self::Output` is the target trait object.
/// Requiring `NullObject` tells to add `#[impl_null_object]` when the trait lacks it.
pub fn null_object_expr() -> TokenStream {
    quote! { <Self::Output as portaldi::NullObject>::null_object() }
}

/// Calls `create_fn` with the container `c`.
/// Passing the closure through a bound gives its argument the type `&DIContainer`,
/// so that methods can be called on it without a type annotation.
/// The lifetime is not higher-ranked, so that a returned future can borrow the container.
pub fn call_create_fn(create_fn: &syn::ExprClosure) -> TokenStream {
    quote! {{
        fn typed<'a, R, F: Fn(&'a portaldi::DIContainer) -> R>(f: F) -> F {
            f
        }
        (typed(#create_fn))(c)
    }}
}
