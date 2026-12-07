//! The ten ways an attribute can be misused that `rustc` cannot judge (errors E1 to E10 of the
//! specification, and the counterparts of E1 and E2 for the fields of a `#[shape_tables]` struct), each with its message and the span of the offending token. The macro checks the shape of a
//! declaration and nothing else: an aspect that does not exist, or an index of the wrong table, is `rustc`'s own
//! error on the author's token.

use std::fmt;

use proc_macro2::{Span, TokenStream};

/// Which list a parameter named by a gradient must belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientList {
    /// A `#[write]` parameter: what is differentiated.
    Write,
    /// A `#[read]` parameter: what it is differentiated against.
    Read,
}

impl GradientList {
    /// The attribute that makes a parameter a member of the list.
    const fn attribute(self) -> &'static str {
        match self {
            GradientList::Write => "#[write]",
            GradientList::Read => "#[read]",
        }
    }
}

/// How a parameter is wrongly taken (E5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterMode {
    /// A write or a gradient that is not `&mut T`.
    WriteNotMutableReference,
    /// A read that is a reference.
    ReadIsReference,
}

/// What a method of the wrong kind returns (E8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnKind {
    /// A `#[function]`: `Result<(), Fault>`.
    Function,
    /// A `#[reaction]`: `Result<ReactionOutcome, Fault>`.
    Reaction,
}

impl ReturnKind {
    /// Whether `written` is the success type of a method of this kind: `()` or `ReactionOutcome`.
    pub fn is_success(self, written: &syn::Type) -> bool {
        match self {
            ReturnKind::Function => matches!(written, syn::Type::Tuple(unit) if unit.elems.is_empty()),
            ReturnKind::Reaction => crate::signature::MethodSignature::last_segment_is(written, "ReactionOutcome"),
        }
    }
}

/// An attribute misused in one of the ten ways, with the span of the offending token.
#[derive(Clone, Debug)]
pub enum AuthoringError {
    /// E1: a parameter other than `&self` with no ABI attribute.
    ParameterWithoutAttribute {
        /// The parameter.
        name: String,
        /// Its span.
        span: Span,
    },
    /// E1's counterpart for fields: a field of a `#[shape_tables]` struct with no table attribute.
    FieldWithoutTable {
        /// The field.
        name: String,
        /// Its span.
        span: Span,
    },
    /// E2: two ABI attributes on one parameter.
    ParameterWithTwoAttributes {
        /// The parameter.
        name: String,
        /// The second attribute's span.
        span: Span,
    },
    /// E2's counterpart for fields: two table attributes on one field of a `#[shape_tables]` struct.
    FieldWithTwoTables {
        /// The field.
        name: String,
        /// The second attribute's span.
        span: Span,
    },
    /// E3: a gradient naming something that is not a parameter of the right list of this function.
    UnknownGradientTarget {
        /// What the gradient names.
        name: String,
        /// The function.
        function: String,
        /// The list it should have been in.
        list: GradientList,
        /// The span of the name.
        span: Span,
    },
    /// E4: a gradient whose array length differs from the number of reads it lists.
    GradientLengthMismatch {
        /// The write the gradient is of.
        write: String,
        /// The number of reads it lists.
        listed: usize,
        /// The length its type holds.
        held: usize,
        /// The span of the gradient.
        span: Span,
    },
    /// E5: a parameter taken in the wrong mode.
    WrongParameterMode {
        /// How it is wrongly taken.
        mode: ParameterMode,
        /// The span of the parameter's type.
        span: Span,
    },
    /// E6: a commit site in a function, or a write or gradient in a reaction.
    MisplacedAttribute {
        /// The span of the attribute.
        span: Span,
    },
    /// E7: a reaction with no `triggering_events(...)`.
    ReactionWithoutTriggeringEvents {
        /// The span of the attribute.
        span: Span,
    },
    /// E8: a return type other than the one of the kind of method.
    WrongReturnType {
        /// The kind of method.
        kind: ReturnKind,
        /// The span of the return type.
        span: Span,
    },
    /// E9: no `&self` receiver, or a generic, `async` or `unsafe` method.
    NotAPlainMethod {
        /// The span of the signature.
        span: Span,
    },
    /// E10: an unknown key or helper attribute.
    UnknownKey {
        /// The key as written.
        key: String,
        /// The attribute that was given it.
        attribute: &'static str,
        /// The keys the attribute takes, as a line.
        allowed: String,
        /// The span of the key.
        span: Span,
    },
}

impl AuthoringError {
    /// The number of the error in the specification's table, `E1` to `E10`.
    pub const fn number(&self) -> &'static str {
        match self {
            AuthoringError::ParameterWithoutAttribute { .. } | AuthoringError::FieldWithoutTable { .. } => "E1",
            AuthoringError::ParameterWithTwoAttributes { .. } | AuthoringError::FieldWithTwoTables { .. } => "E2",
            AuthoringError::UnknownGradientTarget { .. } => "E3",
            AuthoringError::GradientLengthMismatch { .. } => "E4",
            AuthoringError::WrongParameterMode { .. } => "E5",
            AuthoringError::MisplacedAttribute { .. } => "E6",
            AuthoringError::ReactionWithoutTriggeringEvents { .. } => "E7",
            AuthoringError::WrongReturnType { .. } => "E8",
            AuthoringError::NotAPlainMethod { .. } => "E9",
            AuthoringError::UnknownKey { .. } => "E10",
        }
    }

    /// The span of the offending token.
    pub fn span(&self) -> Span {
        match self {
            AuthoringError::ParameterWithoutAttribute { span, .. }
            | AuthoringError::FieldWithoutTable { span, .. }
            | AuthoringError::ParameterWithTwoAttributes { span, .. }
            | AuthoringError::FieldWithTwoTables { span, .. }
            | AuthoringError::UnknownGradientTarget { span, .. }
            | AuthoringError::GradientLengthMismatch { span, .. }
            | AuthoringError::WrongParameterMode { span, .. }
            | AuthoringError::MisplacedAttribute { span }
            | AuthoringError::ReactionWithoutTriggeringEvents { span }
            | AuthoringError::WrongReturnType { span, .. }
            | AuthoringError::NotAPlainMethod { span }
            | AuthoringError::UnknownKey { span, .. } => *span,
        }
    }

    /// The error as a parse error at its span.
    pub fn to_parse_error(&self) -> syn::Error {
        syn::Error::new(self.span(), self.to_string())
    }

    /// The error as a compiler error at its span.
    pub fn to_compile_error(&self) -> TokenStream {
        self.to_parse_error().to_compile_error()
    }
}

impl fmt::Display for AuthoringError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthoringError::ParameterWithoutAttribute { name, .. } => {
                write!(formatter, "`{name}` is neither read nor written: add #[read(...)], #[write(...)], #[partials(...)] or #[commit_site(...)]")
            }
            AuthoringError::FieldWithoutTable { name, .. } => write!(
                formatter,
                "`{name}` is in no table: add #[continuous_pin(...)], #[discrete_pin(...)], #[event_pin(...)], #[term(...)], #[limit], \
                 #[small_signal_source(...)], #[crossing(...)], #[operating_point_variable(...)] or #[trace(...)]"
            ),
            AuthoringError::ParameterWithTwoAttributes { name, .. } => {
                write!(formatter, "`{name}` has two ABI attributes; a parameter is one entry of one list")
            }
            AuthoringError::FieldWithTwoTables { name, .. } => {
                write!(formatter, "`{name}` has two table attributes; a field is one entry of one table")
            }
            AuthoringError::UnknownGradientTarget { name, function, list, .. } => {
                write!(formatter, "`{name}` is not a {} parameter of `{function}`", list.attribute())
            }
            AuthoringError::GradientLengthMismatch { write, listed, held, .. } => {
                write!(formatter, "the gradient of `{write}` lists {listed} reads and its type holds {held}")
            }
            AuthoringError::WrongParameterMode { mode: ParameterMode::WriteNotMutableReference, .. } => {
                write!(formatter, "a write is a `&mut T`: the function fills it")
            }
            AuthoringError::WrongParameterMode { mode: ParameterMode::ReadIsReference, .. } => {
                write!(formatter, "a read is taken by value: the frame gives no alignment (ABI §8.1)")
            }
            AuthoringError::MisplacedAttribute { .. } => write!(formatter, "a function writes, a reaction commits (ABI §7)"),
            AuthoringError::ReactionWithoutTriggeringEvents { .. } => {
                write!(formatter, "a reaction names the event pins that trigger it: #[reaction(triggering_events(...))]")
            }
            AuthoringError::WrongReturnType { kind: ReturnKind::Function, .. } => write!(formatter, "a function returns Result<(), Fault>"),
            AuthoringError::WrongReturnType { kind: ReturnKind::Reaction, .. } => {
                write!(formatter, "a reaction returns Result<ReactionOutcome, Fault>")
            }
            AuthoringError::NotAPlainMethod { .. } => write!(formatter, "an ABI function is a plain method taking &self"),
            AuthoringError::UnknownKey { key, attribute, allowed, .. } => {
                write!(formatter, "unknown key `{key}`; `{attribute}` takes: {allowed}")
            }
        }
    }
}

impl std::error::Error for AuthoringError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// One error of each kind, built at the call site.
    struct Samples;

    impl Samples {
        fn span() -> Span {
            Span::call_site()
        }

        fn all() -> Vec<(AuthoringError, &'static str)> {
            let span = Self::span();
            vec![
                (
                    AuthoringError::ParameterWithoutAttribute { name: "vd".into(), span },
                    "`vd` is neither read nor written: add #[read(...)], #[write(...)], #[partials(...)] or #[commit_site(...)]",
                ),
                (
                    AuthoringError::FieldWithoutTable { name: "p".into(), span },
                    "`p` is in no table: add #[continuous_pin(...)], #[discrete_pin(...)], #[event_pin(...)], #[term(...)], #[limit], \
                     #[small_signal_source(...)], #[crossing(...)], #[operating_point_variable(...)] or #[trace(...)]",
                ),
                (
                    AuthoringError::ParameterWithTwoAttributes { name: "vd".into(), span },
                    "`vd` has two ABI attributes; a parameter is one entry of one list",
                ),
                (
                    AuthoringError::FieldWithTwoTables { name: "p".into(), span },
                    "`p` has two table attributes; a field is one entry of one table",
                ),
                (
                    AuthoringError::UnknownGradientTarget { name: "x".into(), function: "current".into(), list: GradientList::Write, span },
                    "`x` is not a #[write] parameter of `current`",
                ),
                (
                    AuthoringError::UnknownGradientTarget { name: "x".into(), function: "current".into(), list: GradientList::Read, span },
                    "`x` is not a #[read] parameter of `current`",
                ),
                (
                    AuthoringError::GradientLengthMismatch { write: "i".into(), listed: 3, held: 2, span },
                    "the gradient of `i` lists 3 reads and its type holds 2",
                ),
                (
                    AuthoringError::WrongParameterMode { mode: ParameterMode::WriteNotMutableReference, span },
                    "a write is a `&mut T`: the function fills it",
                ),
                (
                    AuthoringError::WrongParameterMode { mode: ParameterMode::ReadIsReference, span },
                    "a read is taken by value: the frame gives no alignment (ABI §8.1)",
                ),
                (AuthoringError::MisplacedAttribute { span }, "a function writes, a reaction commits (ABI §7)"),
                (
                    AuthoringError::ReactionWithoutTriggeringEvents { span },
                    "a reaction names the event pins that trigger it: #[reaction(triggering_events(...))]",
                ),
                (AuthoringError::WrongReturnType { kind: ReturnKind::Function, span }, "a function returns Result<(), Fault>"),
                (
                    AuthoringError::WrongReturnType { kind: ReturnKind::Reaction, span },
                    "a reaction returns Result<ReactionOutcome, Fault>",
                ),
                (AuthoringError::NotAPlainMethod { span }, "an ABI function is a plain method taking &self"),
                (
                    AuthoringError::UnknownKey { key: "colour".into(), attribute: "limit", allowed: "name".into(), span },
                    "unknown key `colour`; `limit` takes: name",
                ),
            ]
        }
    }

    #[test]
    fn each_message_equals_the_table_of_the_specification() {
        for (error, message) in Samples::all() {
            assert_eq!(error.to_string(), message, "{}", error.number());
        }
    }

    #[test]
    fn the_errors_are_numbered_in_the_order_of_the_table() {
        let mut numbers: Vec<&str> = Samples::all().iter().map(|(error, _)| error.number()).collect();
        numbers.dedup();
        assert_eq!(numbers, ["E1", "E2", "E3", "E4", "E5", "E6", "E7", "E8", "E9", "E10"]);
    }

    #[test]
    fn an_error_becomes_a_compiler_error_with_its_message() {
        for (error, message) in Samples::all() {
            let tokens = error.to_compile_error().to_string();
            assert!(tokens.contains("compile_error"), "{tokens}");
            assert!(tokens.contains(message), "{tokens}");
            assert_eq!(error.to_parse_error().to_string(), message);
        }
    }
}
