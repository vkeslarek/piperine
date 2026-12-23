//! `CsvTable`: a result table as CSV, whole or a row at a time.

use std::io::{self, Write};

use crate::render_number::RenderNumber;
use crate::table::{Table, TableCell};

/// A table laid out for a file a spreadsheet or a script reads.
pub struct CsvTable;

impl CsvTable {
    /// One header row with the column names, then one row per data row; a column of composite values
    /// is one column per dotted leaf (`Top.pair.a`, `Top.v[1]`; an enum a variant column and its payload
    /// leaves `Top.tx.Data.n`); cells separated by `,`,
    /// numbers as the text table writes them. A cell holding a comma, a quote or a line break is
    /// quoted, its quotes doubled (RFC 4180).
    pub fn write(table: &Table, out: &mut dyn Write) -> io::Result<()> {
        // a column of composite values is one column per dotted leaf (D13)
        let table = &table.expanded(true).map_err(|failure| io::Error::other(failure.to_string()))?;
        CsvTable::write_header(&table.columns, out)?;
        for row in &table.rows {
            CsvTable::write_row(row, out)?;
        }
        Ok(())
    }

    /// The header row: the column names, quoted as a cell is. A table with no composite column has these names as its
    /// leaf names, so a file written a row at a time starts with the line `write` starts with.
    pub fn write_header(columns: &[String], out: &mut dyn Write) -> io::Result<()> {
        let header: Vec<String> = columns.iter().map(|name| CsvTable::cell(name)).collect();
        writeln!(out, "{}", header.join(","))
    }

    /// One data row, its numbers as the text table writes them.
    pub fn write_row(row: &[TableCell], out: &mut dyn Write) -> io::Result<()> {
        let cells: Vec<String> = row.iter().map(|cell| CsvTable::cell(&RenderNumber::text(cell))).collect();
        writeln!(out, "{}", cells.join(","))
    }

    /// Quotes and escapes a cell when its contents require CSV quoting.
    fn cell(text: &str) -> String {
        if text.contains([',', '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_with_a_comma_or_a_quote_is_quoted() {
        // RFC 4180: the cell is wrapped in quotes and its quotes are doubled
        let table = Table { columns: vec!["a,b".into(), "say \"x\"".into()], rows: vec![vec![TableCell::Real(1.0), TableCell::Bool(true)]].into() };
        let mut out = Vec::new();
        CsvTable::write(&table, &mut out).expect("a vector takes writes");
        assert_eq!(String::from_utf8(out).expect("text"), "\"a,b\",\"say \"\"x\"\"\"\n1.000000e0,true\n");
    }

    #[test]
    fn a_file_written_a_row_at_a_time_is_the_file_of_the_whole_table() {
        // DP-38: the header and the rows, one call each, make the bytes `write` makes for a table of scalar columns
        let table = Table { columns: vec!["time".into(), "T.q".into()], rows: vec![vec![TableCell::Real(0.0), TableCell::Bool(false)], vec![TableCell::Real(1e-9), TableCell::Bool(true)]].into() };
        let mut whole = Vec::new();
        CsvTable::write(&table, &mut whole).expect("a vector takes writes");
        let mut streamed = Vec::new();
        CsvTable::write_header(&table.columns, &mut streamed).expect("a vector takes writes");
        for row in &table.rows {
            CsvTable::write_row(row, &mut streamed).expect("a vector takes writes");
        }
        assert_eq!(streamed, whole);
    }
}
