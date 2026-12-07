//! `OriginStamp`: where the author declared an entry. Every entry a macro declares from a field carries the
//! `file:line:column` of that field, so that a diagnostic of the shape (ABI §6) points at the author's source
//! and not at the expansion.
//!
//! Data path: the span of the field's name → `OriginStamp::of` → the expression of the `origin(..)` call.

use proc_macro2::{Span, TokenStream};
use quote::quote;

/// The place of a declaration, as the text the `origin` of a specification takes.
pub struct OriginStamp {
    line: usize,
    column: usize,
}

impl OriginStamp {
    /// The stamp of the declaration whose first token has the span `span`; columns count from one, as `rustc`
    /// writes them.
    pub fn of(span: Span) -> Self {
        let start = span.start();
        Self { line: start.line, column: start.column + 1 }
    }

    /// The `&'static str` expression `file:line:column`: the file is the one the attribute is in, which is the
    /// file of the field.
    pub fn expression(&self) -> TokenStream {
        let line = self.line.to_string();
        let column = self.column.to_string();
        quote!(::core::concat!(::core::file!(), ":", #line, ":", #column))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_counts_lines_and_columns_from_one() {
        let tokens: TokenStream = "\n   field".parse().expect("tokens");
        let span = tokens.into_iter().next().expect("one token").span();
        let stamp = OriginStamp::of(span);
        assert_eq!((stamp.line, stamp.column), (2, 4));
        assert_eq!(stamp.expression().to_string(), ":: core :: concat ! (:: core :: file ! () , \":\" , \"2\" , \":\" , \"4\")");
    }
}
