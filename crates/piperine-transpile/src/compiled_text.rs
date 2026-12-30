//! `CompiledText`: a printed source as the compiler reads it, which is what a cached library is keyed by. The text of
//! each line comment is taken out and its line stays: a comment changes no code, and the lines keep their numbers, which
//! a panic of the built library names. Two designs whose texts differ in comments alone, such as the place a model is
//! written at or the name of the top, are one library. What stands in a string or a character literal is no comment and
//! stays, whatever it looks like.

/// A source with the text of its line comments taken out.
pub(crate) struct CompiledText;

impl CompiledText {
    /// `source` without the text of its line comments, every line break kept.
    pub(crate) fn of(source: &str) -> String {
        let mut kept = String::with_capacity(source.len());
        let mut at = 0;
        let mut copied = 0;
        while at < source.len() {
            let rest = &source.as_bytes()[at..];
            if rest.starts_with(b"//") {
                kept.push_str(&source[copied..at]);
                at += rest.iter().position(|&byte| byte == b'\n').unwrap_or(rest.len());
                copied = at;
            } else {
                at += Self::token_length(source, at);
            }
        }
        kept.push_str(&source[copied..]);
        kept
    }

    /// The bytes of what starts at `at` and no comment can start within: a block comment, a literal, else one byte.
    fn token_length(source: &str, at: usize) -> usize {
        let rest = &source.as_bytes()[at..];
        match rest[0] {
            b'/' if rest.get(1) == Some(&b'*') => Self::through(rest, 2, b"*/"),
            b'"' => Self::quoted(rest, b'"'),
            b'\'' if Self::is_character(&source[at + 1..]) => Self::quoted(rest, b'\''),
            b'r' if Self::starts_a_word(source, at) => Self::raw_string(rest),
            _ => 1,
        }
    }

    /// The bytes up to and with the first `end` at or past `from`; all of `rest` without one.
    fn through(rest: &[u8], from: usize, end: &[u8]) -> usize {
        rest[from..].windows(end.len()).position(|window| window == end).map_or(rest.len(), |found| from + found + end.len())
    }

    /// The bytes of the literal that opens `rest` with `quote`, escapes passed over.
    fn quoted(rest: &[u8], quote: u8) -> usize {
        let mut at = 1;
        while at < rest.len() && rest[at] != quote {
            at += if rest[at] == b'\\' { 2 } else { 1 };
        }
        (at + 1).min(rest.len())
    }

    /// Whether what follows a `'` closes it as a character; a lifetime or a label does not.
    fn is_character(after: &str) -> bool {
        let mut characters = after.chars();
        match characters.next() {
            Some('\\') => true,
            Some(_) => characters.next() == Some('\''),
            None => false,
        }
    }

    /// Whether the `r` at `at` can open a raw string: no identifier runs into it, but the `b` or `c` of `br` and `cr`.
    fn starts_a_word(source: &str, at: usize) -> bool {
        let before = &source.as_bytes()[..at];
        let before = before.strip_suffix(b"b").or_else(|| before.strip_suffix(b"c")).unwrap_or(before);
        !before.last().is_some_and(|&byte| byte.is_ascii_alphanumeric() || byte == b'_')
    }

    /// The bytes of the raw string `rest` opens; one byte when it opens none (`r#name`, a word that starts with `r`).
    fn raw_string(rest: &[u8]) -> usize {
        let hashes = rest[1..].iter().take_while(|&&byte| byte == b'#').count();
        if rest.get(1 + hashes) != Some(&b'"') {
            return 1;
        }
        let end: Vec<u8> = std::iter::once(b'"').chain(std::iter::repeat_n(b'#', hashes)).collect();
        Self::through(rest, 2 + hashes, &end)
    }
}

#[cfg(test)]
mod tests {
    use super::CompiledText;

    #[test]
    fn only_what_the_compiler_reads_as_a_comment_is_taken_out() {
        let code = "fn f<'a>(x: &'a u8) { g(\"a // b\\\" // c\", r#\"// \"d\" // e\"#, '\"', '\\'', br\"//\", r#type, \"two\n// lines\") } /* // */\n";
        assert_eq!(CompiledText::of(code), code);
        assert_eq!(CompiledText::of("// @ top.msl:3:1\nlet a = 1; // é \"\n/// doc\n'x: loop {}"), "\nlet a = 1; \n\n'x: loop {}");
    }
}
