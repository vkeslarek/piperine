//! The attributes that write the bookkeeping of a device: the declaration of each entry of a shape, the three
//! lists of a function, the unpacking of a frame. Four attributes (`shape_tables`, `device_code`, `function`,
//! `reaction`) and thirteen helper attributes that sit beside the author's own declarations. An attribute adds
//! inherent constants and methods to the author's type and nothing else; the author's item is emitted unchanged.
//!
//! Module map: this file holds the four entries, one line each; `arguments` the closed key set of each attribute
//! (`AttributeArguments`); `authoring_error` the ten errors (`AuthoringError`); `shape_tables` the expansion of `#[shape_tables]` (`ShapeTablesExpansion`); `function` the expansion of `#[function]` (`FunctionExpansion`); `reaction` the expansion of `#[reaction]` (`ReactionExpansion`); `device_code` the expansion of `#[device_code]` (`DeviceCodeExpansion`); `tables` the `tables: &T` parameter of a specification (`TablesParameter`); `signature` the checks of a method's signature (`MethodSignature`); `origin` the `file:line:column` of a declaration (`OriginStamp`); `expansion_golden` (tests only) the golden files and the audit of an expansion (`ExpansionGolden`, `ExpansionAudit`); 
//!
//! Data path: the attribute and the item it is on → its expander, over `proc_macro2` so a unit test calls it
//! without a compiler (`ShapeTablesExpansion` for `#[shape_tables]`, `FunctionExpansion` for `#[function]`,
//! `ReactionExpansion` for `#[reaction]`, `DeviceCodeExpansion` for `#[device_code]`) → the item with its inherent additions.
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
mod tables;
mod device_code;
#[cfg(test)]
mod expansion_golden;

use proc_macro::TokenStream;

/// On a struct whose fields are typed table indices: adds `declare`, which adds each field's entry to a shape.
#[proc_macro_attribute]
pub fn shape_tables(attribute: TokenStream, item: TokenStream) -> TokenStream {
    shape_tables::ShapeTablesExpansion::expand_or_refuse(attribute.into(), item.into()).into()
}

/// On an inherent `impl` block: adds the index constants and the dispatch of its functions and reactions.
#[proc_macro_attribute]
pub fn device_code(attribute: TokenStream, item: TokenStream) -> TokenStream {
    device_code::DeviceCodeExpansion::expand_or_refuse(attribute.into(), item.into()).into()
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
