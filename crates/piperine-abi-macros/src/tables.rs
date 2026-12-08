//! `TablesParameter`: the `tables: &T` parameter that the specification of a function or a reaction takes when
//! its `impl` is under `#[device_code(tables = T)]`, and that the author's index expressions (`tables.p`) are
//! written against. With no `tables = T` the specification takes no parameter and the author's expressions name
//! associated constants.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{Ident, Type};

/// The parameter `tables: &T` of a specification.
pub struct TablesParameter;

impl TablesParameter {
    /// The parameter for the tables type `tables`, or nothing when the device has none. The name is at the call
    /// site, so that it is the `tables` the author's expressions name.
    pub fn of(tables: Option<&Type>) -> TokenStream {
        let name = Ident::new("tables", Span::call_site());
        tables.map(|tables| quote!(#name: &#tables)).unwrap_or_default()
    }
}
