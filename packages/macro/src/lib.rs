//! proc-macros for generating trait implementations.

pub(crate) mod helper;

use proc_macro::TokenStream;
use proc_macro_error::proc_macro_error;

mod def_async_di_provider;
def_async_di_provider::define!();

mod def_async_di_provider_raw;
def_async_di_provider_raw::define!();

mod def_di_provider;
def_di_provider::define!();

mod def_di_provider_raw;
def_di_provider_raw::define!();

mod derive_di_portal;
derive_di_portal::define!();

mod di;
di::define!();

mod impl_di_delegate;
impl_di_delegate::define!();

mod impl_null_object;
impl_null_object::define!();

mod provider;
provider::define!();
