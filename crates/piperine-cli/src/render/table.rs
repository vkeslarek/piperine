//! `TextTable`: a result table as aligned text.

use std::io::{self, Write};

use piperine_api::{TableCell, Table, RenderNumber};


/// A table laid out for a terminal.
pub struct TextTable;

impl TextTable {
    /// One header row and one row per data row; cells left-aligned, each column padded to its
    /// widest cell, columns separated by two spaces, no trailing space on a line.
    pub fn write(table: &Table, out: &mut dyn Write) -> io::Result<()> {
        TextTable::write_within(table, usize::MAX, out)
    }

    /// As [`TextTable::write`], but a cell of more than `widest` characters pads no column: it is written whole and moves the
    /// rest of its own line alone.
    pub fn write_within(table: &Table, widest: usize, out: &mut dyn Write) -> io::Result<()> {
        let mut lines: Vec<Vec<String>> = vec![table.columns.clone()];
        lines.extend(table.rows.iter().map(|row| row.iter().map(RenderNumber::text).collect::<Vec<_>>()));
        TextTable::tell_times_apart(table, &mut lines);
        let widths: Vec<usize> = (0..table.columns.len()).map(|c| lines.iter().map(|l| l.get(c).map_or(0, |cell| cell.chars().count())).filter(|width| *width <= widest).max().unwrap_or(0)).collect();
        for line in &lines {
            let padded: Vec<String> = line.iter().zip(&widths).map(|(cell, width)| format!("{cell:<width$}")).collect();
            writeln!(out, "{}", padded.join("  ").trim_end())?;
        }
        Ok(())
    }

    /// Writes the time column of `lines`, the header first, with the digits that tell its rows apart.
    fn tell_times_apart(table: &Table, lines: &mut [Vec<String>]) {
        if table.columns.first().is_none_or(|name| name != "time") {
            return;
        }
        let times = table.rows.iter().map(|row| match row.first() {
            Some(TableCell::Real(time)) => Some(*time),
            _ => None,
        });
        let Some(times) = times.collect::<Option<Vec<f64>>>() else { return };
        for (line, time) in lines.iter_mut().skip(1).zip(RenderNumber::told_apart(&times)) {
            line[0] = time;
        }
    }

    /// The summary lines of a run after its rows, one per line as `name  value`, the value
    /// written as a table cell is.
    pub fn write_summary(lines: &[(String, f64)], out: &mut dyn Write) -> io::Result<()> {
        for (name, value) in lines {
            writeln!(out, "{name}  {}", RenderNumber::text(&TableCell::Real(*value)))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_api::{TableCell, CompositeCell};

    /// A table as the lines a terminal shows.
    struct LaidOutTable;

    impl LaidOutTable {
        fn laid_out(table: &Table) -> String {
            let mut out = Vec::new();
            TextTable::write(table, &mut out).expect("a vector takes writes");
            String::from_utf8(out).expect("text")
        }
    }

    #[test]
    fn a_table_is_left_aligned_two_spaces_no_trailing_space() {
        // CLI-07 AC 2: the operating point of the Book's RC (chapter 13), column by column
        let op = Table::new(vec!["signal".into(), "value".into()], vec![
                vec![TableCell::Text("Step.vin".into()), TableCell::Real(1.0)],
                vec![TableCell::Text("Step.vout".into()), TableCell::Real(1.0)],
            ].into());
        assert_eq!(LaidOutTable::laid_out(&op), "signal     value\nStep.vin   1.000000e0\nStep.vout  1.000000e0\n");
        // a column wider in its header than in its cells, an absent `Option`, and a last column whose
        // cells are shorter than its header: no line ends in a space
        let tran = Table::new(vec!["time".into(), "Step.vout".into(), "ok".into()], vec![
                vec![TableCell::Real(0.0), TableCell::Composite(Box::new(CompositeCell::Variant { enum_name: "Option".into(), variant: "None".into(), form: piperine_api::TypeFieldsForm::Unit, optional: true, fields: vec![] })), TableCell::Bool(true)],
                vec![TableCell::Real(1e-6), TableCell::Real(0.5), TableCell::Integer(7)],
            ].into());
        let text = LaidOutTable::laid_out(&tran);
        let want = [
            "time         Step.vout    ok",
            "0.000000e0   None         true",
            "1.000000e-6  5.000000e-1  7",
            "",
        ];
        assert_eq!(text, want.join("\n"));
        assert!(text.lines().all(|l| l == l.trim_end()), "{text:?}");
        // a table with no row is its header
        let empty = Table::new(vec!["signal".into(), "value".into()], Default::default());
        assert_eq!(LaidOutTable::laid_out(&empty), "signal  value\n");
    }
}
