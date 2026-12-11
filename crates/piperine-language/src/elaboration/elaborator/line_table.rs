//! The line starts of one source file: the line of an offset by binary search, not by a count from the file's start.

/// The byte offsets at which the lines of one text start, built once per file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::elaboration) struct LineTable {
    /// The offset of the first byte of each line: `0`, then one past every `'\n'`, in order.
    starts: Vec<usize>,
}

impl LineTable {
    /// The table of `text`.
    pub(in crate::elaboration) fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.bytes().enumerate().filter(|(_, byte)| *byte == b'\n').map(|(at, _)| at + 1));
        LineTable { starts }
    }

    /// The 1-based line and column of `offset` in `text`, the text the table was built from; the column counted in
    /// characters. An offset past the end is the end; an offset inside a character is the start of the file, as the
    /// count from the start of the file answers it (it takes no text before such an offset).
    pub(in crate::elaboration) fn position(&self, text: &str, offset: usize) -> (u32, u32) {
        let offset = offset.min(text.len());
        if !text.is_char_boundary(offset) {
            return (1, 1);
        }
        let line = self.starts.partition_point(|start| *start <= offset);
        let line_start = self.starts[line - 1];
        let column = text[line_start..offset].chars().count() + 1;
        (line as u32, column as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::LineTable;

    /// The answer `Locator::origin` gave before the table: the newlines counted from the start of the file, per offset.
    struct CountFromStart;

    impl CountFromStart {
        /// The line and column of `offset` in `text`, counted from the start.
        fn position(text: &str, offset: usize) -> (u32, u32) {
            let offset = offset.min(text.len());
            let before = text.get(..offset).unwrap_or("");
            let line = before.matches('\n').count() + 1;
            let line_start = before.rfind('\n').map_or(0, |at| at + 1);
            let column = before[line_start..].chars().count() + 1;
            (line as u32, column as u32)
        }
    }

    #[test]
    fn the_line_table_answers_what_the_count_answers_at_every_offset() {
        let texts = [
            "",
            "\n",
            "module Top() {}\n",
            "a\n\n\nb",
            "\n\nlet x = 1;\n\n",
            "// \u{e9}t\u{e9}\nlet \u{3bc} = 2;\n\u{1f600}\n  x\n",
            "no final newline\nsecond line",
            "\u{1f600}\u{1f600}",
        ];
        for text in texts {
            let table = LineTable::new(text);
            for offset in 0..=text.len() + 2 {
                assert_eq!(table.position(text, offset), CountFromStart::position(text, offset), "{text:?} at {offset}");
            }
        }
        let empty = LineTable::new("");
        assert_eq!(empty.position("", 0), (1, 1));
        assert_eq!(LineTable::new("ab\ncd").position("ab\ncd", 5), (2, 3), "the offset after the last line");
        assert_eq!(LineTable::new("ab\ncd").position("ab\ncd", 2), (1, 3), "the offset of a line's end");
    }
}
