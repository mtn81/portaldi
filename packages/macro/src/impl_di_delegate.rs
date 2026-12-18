macro_rules! define {
    () => {
        /// Generate a `DI<T>` implementation of a trait. (attribute macro)
        ///
        /// `impl<T: Trait + ?Sized> Trait for DI<T>` delegates every `&self` method to `T`,
        /// including those with a default implementation, so that an override of `T` is used.
        /// It is the `DI<T>` half of `#[impl_null_object]`, for a trait that should not have a
        /// null object: no `Option<T>` implementation and no `NullObject` are generated.
        ///
        /// ```ignore
        /// #[impl_di_delegate] // either above or below #[async_trait]
        /// #[async_trait]
        /// pub trait EventStore: DITarget {
        ///     async fn add(&self, events: &[Event]) -> anyhow::Result<()>;
        ///
        ///     // delegated as well
        ///     async fn purge(&self) -> anyhow::Result<u64> {
        ///         anyhow::bail!("not supported")
        ///     }
        /// }
        /// ```
        #[proc_macro_error]
        #[proc_macro_attribute]
        pub fn impl_di_delegate(attr: TokenStream, input: TokenStream) -> TokenStream {
            impl_di_delegate::exec(attr.into(), input.into()).into()
        }
    };
}
pub(crate) use define;

use proc_macro_error::abort;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use crate::helper::{DelegateImpls, build_delegate_impls, parse_trait};

const MACRO_NAME: &str = "#[impl_di_delegate]";

pub fn exec(attr: TokenStream2, input: TokenStream2) -> TokenStream2 {
    let item_trait = parse_trait(MACRO_NAME, attr, input);
    let DelegateImpls {
        item_trait,
        di_impl,
        fns,
        ..
    } = build_delegate_impls(MACRO_NAME, item_trait);

    if let Some(expr) = fns.iter().find_map(|f| f.when_null_object.as_ref()) {
        abort!(
            expr,
            "#[when_null_object] can not be used with #[impl_di_delegate]";
            help = "#[impl_di_delegate] does not generate a null object. Use #[impl_null_object] to generate one"
        );
    }

    quote! {
        #item_trait

        #di_impl
    }
}
