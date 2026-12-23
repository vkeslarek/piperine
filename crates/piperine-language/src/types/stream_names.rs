//! The spelling of a stream name (§19 rule 16): identifiers joined by `.`, a keyword included, one flat name. Any other is `E0607`, at the
//! site that writes it when the checker reads the name there, else where elaboration knows it.

use crate::msl::lexer::{Lexer, Token};

/// The name an `emit` gives its stream.
pub(crate) struct StreamName<'a>(&'a str);

impl<'a> StreamName<'a> {
    /// The name `text`.
    pub(crate) fn new(text: &'a str) -> StreamName<'a> {
        StreamName(text)
    }

    /// Whether the name is identifiers joined by `.`: every part between dots is one word and nothing else, a keyword included
    /// (`loop`): a name in a string is no identifier of the grammar.
    pub(crate) fn is_well_formed(&self) -> bool {
        self.0.split('.').all(|part| {
            let (tokens, faults) = Lexer::tokenize(part);
            faults.is_empty()
                && match tokens.first() {
                    Some((Token::Identifier(word), _)) => word == part,
                    Some((Token::Keyword(word), _)) => word.as_str() == part,
                    _ => false,
                }
        })
    }

    /// What `E0607` says of this name.
    pub(crate) fn refusal(&self) -> String {
        format!("`{}` is no stream name: a stream name is identifiers joined by `.` (§19 rule 16)", self.0)
    }
}
