//! The parse of each file of the embedded standard library, made once for the process: the text of such a file is part of
//! the binary, so its tree is the same in every design. A process that builds many designs (a matrix of circuits, a host
//! that opens its runs one by one) reads them from here after the first.

use std::sync::{Arc, OnceLock};

use super::standard_library::EMBEDDED;
use crate::msl::parser::{ParseResult, SourceParser};

/// The parses of the embedded files, by their place in [`EMBEDDED`].
static PARSED: [OnceLock<Arc<ParseResult>>; EMBEDDED.len()] = [const { OnceLock::new() }; EMBEDDED.len()];

/// Where the tree of a file read while a design is built comes from.
pub(crate) struct StandardParses;

impl StandardParses {
    /// The parse of `bytes`: the one kept when they are the text of an embedded file, else made now and not kept.
    pub(crate) fn of(bytes: &[u8]) -> Arc<ParseResult> {
        match EMBEDDED.iter().position(|(_, text)| text.as_bytes() == bytes) {
            Some(place) => PARSED[place].get_or_init(|| Arc::new(Self::parse(bytes))).clone(),
            None => Arc::new(SourceParser::parse_bytes(bytes)),
        }
    }

    /// The embedded text `bytes`, parsed.
    fn parse(bytes: &[u8]) -> ParseResult {
        #[cfg(test)]
        Self::PARSES.with(|count| count.set(count.get() + 1));
        SourceParser::parse_bytes(bytes)
    }

    #[cfg(test)]
    thread_local!(static PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
}

#[cfg(test)]
mod tests {
    use super::StandardParses;
    use crate::pom::Design;

    /// The second design that reads a namespace of `std` parses no file of it again.
    #[test]
    fn a_file_of_std_is_parsed_once_for_every_design_of_a_process() {
        let source = "use std::spice::passive::Resistor;\nmodule Top() { }";
        let first = Design::builder().source("top.msl", source).build();
        let before = StandardParses::PARSES.with(std::cell::Cell::get);
        let second = Design::builder().source("top.msl", source).build();
        assert_eq!(StandardParses::PARSES.with(std::cell::Cell::get), before);
        assert_eq!(first.file_count(), second.file_count());
        assert!(second.diagnostics().is_empty(), "{:?}", second.diagnostics());
    }
}
