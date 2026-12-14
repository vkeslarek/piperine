//! MSL parser: spanned tokens to AST, built from `chumsky` combinators.
//!
//! The grammar is split by area: `ty` (types, paths, generics), `pat`
//! (patterns), `expr` (expressions and statements), `item` (Rust items).
//! Mutually recursive parts (an expression holds types, a type holds
//! constant expressions) reach each other through the declared [`Handles`].

use chumsky::prelude::*;

use super::ast::*;
use super::diagnostic::Diagnostic;
use super::lexer::{Keyword, Lexer, Punctuation, Token};
use super::span::Span;

mod tokens;
mod check;
mod diagnostics;
mod parse;
pub mod expression;
pub mod item;
pub mod msl;
pub mod pattern;
pub mod type_syntax;
mod input;
mod recovery;

pub(crate) use tokens::*;
pub(crate) use diagnostics::ParseDiagnostics;
pub(crate) use input::TokenInput;
pub(crate) use recovery::Recovery;
pub use tokens::Custom;
pub use expression::ExpressionGrammar;
pub use msl::ModuleGrammar;
pub(crate) use msl::{RefusedNatureField, RefusedNatureHead};
use super::print::SyntaxPrinter;
pub(crate) use check::ParseCheck;
pub(crate) use item::ItemGrammar;
pub use pattern::PatternGrammar;
pub use type_syntax::{GenericsGrammar, TypeGrammar};
pub use parse::{MAX_CHAIN, MAX_DEPTH, ParseResult, SourceParser};
