//! The attributes that write the bookkeeping of a device: the declaration of each entry of a shape, the three
//! lists of a function, the unpacking of a frame. Four attributes (`shape_tables`, `device_code`, `function`,
//! `reaction`) and thirteen helper attributes that sit beside the author's own declarations. An attribute adds
//! inherent constants and methods to the author's type and nothing else; the author's item is emitted unchanged.
//!
//! Module map: this file holds the four entries, one line each; `arguments` the closed key set of each attribute
//! (`AttributeArguments`); `authoring_error` the ten errors (`AuthoringError`); `shape_tables` the expansion of `#[shape_tables]` (`ShapeTablesExpansion`); `function` the expansion of `#[function]` (`FunctionExpansion`); `reaction` the expansion of `#[reaction]` (`ReactionExpansion`); `signature` the checks of a method's signature (`MethodSignature`); `origin` the `file:line:column` of a declaration (`OriginStamp`); `expansion_golden` (tests only) the golden files and the audit of an expansion (`ExpansionGolden`, `ExpansionAudit`); the expanders follow in the modules the tasks of the feature add.
//!
//! Data path: the attribute and the item it is on → its expander, over `proc_macro2` so a unit test calls it
//! without a compiler (`ShapeTablesExpansion` for `#[shape_tables]`, `FunctionExpansion` for `#[function]`,
//! `ReactionExpansion` for `#[reaction]`; `ItemPassThrough` for `#[device_code]` until the tasks of the feature add theirs) → the item with its inherent additions.
//!
//! No crate of the tree depends on this one except as a dev-dependency of its own tests; the device ABI crate
//! never depends on it and never re-exports it.

#![deny(missing_docs)]

mod arguments;
mod origin;
mod authoring_error;
mod function;
mod reaction;
mod shape_tables;
mod signature;
#[cfg(test)]
mod expansion_golden;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;

/// What the entries do until the expanders of their attributes exist: the item is parsed, so that a token
/// stream that is no item is refused at its own span, and emitted unchanged.
struct ItemPassThrough;

impl ItemPassThrough {
    /// The item of `item`, unchanged, or the error naming what is not an item.
    fn expand(item: Tokens) -> Tokens {
        match syn::parse2::<syn::Item>(item) {
            Ok(parsed) => quote::quote!(#parsed),
            Err(error) => error.to_compile_error(),
        }
    }
}

/// On a struct whose fields are typed table indices: adds `declare`, which adds each field's entry to a shape.
#[proc_macro_attribute]
pub fn shape_tables(attribute: TokenStream, item: TokenStream) -> TokenStream {
    shape_tables::ShapeTablesExpansion::expand_or_refuse(attribute.into(), item.into()).into()
}

/// On an inherent `impl` block: adds the index constants and the dispatch of its functions and reactions.
#[proc_macro_attribute]
pub fn device_code(_attribute: TokenStream, item: TokenStream) -> TokenStream {
    ItemPassThrough::expand(item.into()).into()
}

/// On a method: adds the specification of the function it is and the unpacking of its frame.
#[proc_macro_attribute]
pub fn function(attribute: TokenStream, item: TokenStream) -> TokenStream {
    function::FunctionExpansion::expand_or_refuse(attribute.into(), item.into()).into()
}

/// On a method: adds the specification of the reaction it is and the unpacking of its frame.
#[proc_macro_attribute]
pub fn reaction(attribute: TokenStream, item: TokenStream) -> TokenStream {
    reaction::ReactionExpansion::expand_or_refuse(attribute.into(), item.into()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_passes_through_unchanged() {
        let item: Tokens = "struct Tables { p: u32 }".parse().expect("tokens");
        assert_eq!(ItemPassThrough::expand(item.clone()).to_string(), item.to_string());
    }

    #[test]
    fn what_is_no_item_is_refused_with_an_error() {
        let refused = ItemPassThrough::expand("1 + 2".parse().expect("tokens")).to_string();
        assert!(refused.contains("compile_error"), "{refused}");
    }
}
