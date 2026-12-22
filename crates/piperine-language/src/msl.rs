//! # MSL front end
//!
//! Parser for the Piperine mixed-signal language specified in `docs/spec/`
//! (Appendix A lexical structure, Appendix B.3 grammar): text to tokens to a
//! spanned AST, plus diagnostics; the plain comments beside the tokens and
//! the formatter that keeps them.

pub mod ast;
pub mod comments;
pub mod diagnostic;
pub mod format;
pub mod lexer;
pub mod parser;
pub mod print;
pub mod span;
pub mod words;

pub use diagnostic::{Diagnostic, ForeignLabel, Severity};
pub use lexer::Lexer;
pub use print::SyntaxPrinter;
pub use span::Span;
