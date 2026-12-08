//! The attributes that write the bookkeeping of a device: the declaration of each entry of a shape, the three
//! lists of a function, the unpacking of a frame. Four attributes (`shape_tables`, `device_code`, `function`,
//! `reaction`) and thirteen helper attributes that sit beside the author's own declarations. An attribute adds
//! inherent constants and methods to the author's type and nothing else; the author's item is emitted unchanged.
//!
//! Module map: this file holds the four entries, one line each; `arguments` the closed key set of each attribute
//! (`AttributeArguments`); `authoring_error` the ten errors (`AuthoringError`); `shape_tables` the expansion of `#[shape_tables]` (`ShapeTablesExpansion`); `function` the expansion of `#[function]` (`FunctionExpansion`); `reaction` the expansion of `#[reaction]` (`ReactionExpansion`); `device_code` the expansion of `#[device_code]` (`DeviceCodeExpansion`); `tables` the `tables: &T` parameter of a specification (`TablesParameter`); `signature` the checks of a method's signature (`MethodSignature`); `origin` the `file:line:column` of a declaration (`OriginStamp`); `expansion_golden` (tests only) the golden files and the audit of an expansion (`ExpansionGolden`, `ExpansionAudit`); `twin_expansion` (tests only) the expansion of the six twins of `tests/twins`.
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
#[cfg(test)]
mod twin_expansion;

use proc_macro::TokenStream;

/// On a struct whose fields are typed table indices: adds `declare`, which adds each field's entry to a shape.
#[proc_macro_attribute]
pub fn shape_tables(attribute: TokenStream, item: TokenStream) -> TokenStream {
    shape_tables::ShapeTablesExpansion::expand_or_refuse(attribute.into(), item.into()).into()
}

/// On an inherent `impl` block: adds the index constants and the dispatch of its functions and reactions.
///
#[doc = include_str!("../tests/doc/index_of_another_table.md")]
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

#[cfg(test)]
mod tests {
    use proc_macro2::TokenStream;

    use crate::device_code::DeviceCodeExpansion;
    use crate::function::FunctionExpansion;
    use crate::reaction::ReactionExpansion;
    use crate::shape_tables::ShapeTablesExpansion;

    /// The four entries, each run on a misuse.
    #[derive(Clone, Copy, Debug)]
    enum Entry {
        /// `#[shape_tables]`.
        ShapeTables,
        /// `#[function]`.
        Function,
        /// `#[reaction(triggering_events(Self::RISE))]`.
        Reaction,
        /// `#[device_code(tables = T)]`.
        DeviceCode,
    }

    impl Entry {
        /// The error the entry refuses `source` with: its message, line and column (from one).
        fn refusal(self, attribute: &str, source: &str) -> (String, usize, usize) {
            let item: TokenStream = source.parse().expect("tokens");
            let attribute: TokenStream = attribute.parse().expect("tokens");
            let error = match self {
                Entry::ShapeTables => ShapeTablesExpansion::parse(attribute, item).err(),
                Entry::Function => FunctionExpansion::parse(attribute, item).err(),
                Entry::Reaction => ReactionExpansion::parse(attribute, item).err(),
                Entry::DeviceCode => DeviceCodeExpansion::parse(attribute, item).err(),
            }
            .expect("the misuse is refused");
            let start = error.span().start();
            (error.to_string(), start.line, start.column + 1)
        }
    }

    /// One misuse per error of the specification's table.
    struct Misuse {
        number: &'static str,
        entry: Entry,
        attribute: &'static str,
        source: &'static str,
        message: &'static str,
        line: usize,
        column: usize,
    }

    impl Misuse {
        /// The ten, in the order of the table, none merged.
        fn all() -> Vec<Misuse> {
            vec![
                Misuse { number: "E1", entry: Entry::ShapeTables, attribute: "", source: "struct Tables {\n    p: ContinuousPinIndex,\n}",
                    message: "`p` is in no table: add #[continuous_pin(...)], #[discrete_pin(...)], #[event_pin(...)], #[term(...)], #[limit], #[small_signal_source(...)], #[crossing(...)], #[operating_point_variable(...)] or #[trace(...)]", line: 2, column: 5 },
                Misuse { number: "E2", entry: Entry::Function, attribute: "",
                    source: "fn sense(&self,\n  #[read(continuous_pin_value(Self::A))]\n  #[read(continuous_pin_value(Self::B))] input: f64) -> Result<(), Fault> { Ok(()) }",
                    message: "`input` has two ABI attributes; a parameter is one entry of one list", line: 3, column: 3 },
                Misuse { number: "E3", entry: Entry::Function, attribute: "",
                    source: "fn current(&self, #[read(continuous_pin_value(Self::A))] a: f64, #[write(term_value(Self::I))] i: &mut f64,\n #[partials(of = i, against(b))] g: &mut [f64; 1]) -> Result<(), Fault> { Ok(()) }",
                    message: "`b` is not a #[read] parameter of `current`", line: 2, column: 29 },
                Misuse { number: "E4", entry: Entry::Function, attribute: "",
                    source: "fn current(&self, #[read(continuous_pin_value(Self::A))] a: f64, #[write(term_value(Self::I))] i: &mut f64,\n   #[partials(of = i, against(a))] g: &mut [f64; 3]) -> Result<(), Fault> { Ok(()) }",
                    message: "the gradient of `i` lists 1 reads and its type holds 3", line: 2, column: 4 },
                Misuse { number: "E5", entry: Entry::Function, attribute: "",
                    source: "fn sense(&self,\n  #[read(continuous_pin_value(Self::A))] a: &f64) -> Result<(), Fault> { Ok(()) }",
                    message: "a read is taken by value: the frame gives no alignment (ABI §8.1)", line: 2, column: 45 },
                Misuse { number: "E6", entry: Entry::Reaction, attribute: "triggering_events(Self::RISE)",
                    source: "fn capture(&self,\n  #[write(term_value(Self::I))] i: &mut f64) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }",
                    message: "a function writes, a reaction commits (ABI §7)", line: 2, column: 3 },
                Misuse { number: "E7", entry: Entry::Reaction, attribute: "irreversible",
                    source: "fn capture(&self) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }",
                    message: "a reaction names the event pins that trigger it: #[reaction(triggering_events(...))]", line: 1, column: 1 },
                Misuse { number: "E8", entry: Entry::DeviceCode, attribute: "tables = GateTables",
                    source: "impl Gate {\n    #[function]\n    fn level(&self) -> f64 { 0.0 }\n}",
                    message: "a function returns Result<(), Fault>", line: 3, column: 24 },
                Misuse { number: "E9", entry: Entry::Reaction, attribute: "triggering_events(Self::RISE)",
                    source: "async fn capture(&self) -> Result<ReactionOutcome, Fault> { Ok(ReactionOutcome::Continue) }",
                    message: "an ABI function is a plain method taking &self", line: 1, column: 1 },
                Misuse { number: "E10", entry: Entry::ShapeTables, attribute: "",
                    source: "struct Tables { #[limit(colour = 1)] l: LimitIndex }",
                    message: "unknown key `colour`; `limit` takes: name", line: 1, column: 25 },
            ]
        }
    }

    #[test]
    fn each_of_the_ten_misuses_stops_with_its_message_at_its_token() {
        let misuses = Misuse::all();
        assert_eq!(misuses.len(), 10);
        for misuse in misuses {
            let (message, line, column) = misuse.entry.refusal(misuse.attribute, misuse.source);
            assert_eq!((message.as_str(), line, column), (misuse.message, misuse.line, misuse.column), "{} through {:?}", misuse.number, misuse.entry);
        }
    }
}
