//! `RenderNumber`: the one place a value of a table or a record becomes text, for the terminal and for the files a run writes.

use crate::table::TableCell;

/// How a value is written.
pub struct RenderNumber;

impl RenderNumber {
    /// A real as `{:.6e}`, a `bool` as `true` or `false`, an integer in decimal, a name as it
    /// is, a composite value in the language's literal syntax (`Pair { a: 7, b: true }`,
    /// `[1, 2, 3]`, `Tx::Data { n: 5 }`, `Some(4)`, `None`) with each scalar written the same way, and the
    /// absent cell (part VIII) as an empty field.
    pub fn text(cell: &TableCell) -> String {
        match cell {
            TableCell::Real(v) => format!("{v:.6e}"),
            TableCell::Bool(v) => v.to_string(),
            TableCell::Integer(v) => v.to_string(),
            // exact: the shortest decimal that reads back in the type (floats), the exact decimal (integers)
            TableCell::Float(v) => v.text(),
            TableCell::Wide(v) => v.text(),
            TableCell::Text(v) | TableCell::Logic(v) => v.clone(),
            TableCell::Composite(value) => value.literal(&RenderNumber::text),
            TableCell::Absent => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_one_text_each() {
        // CLI-05 AC 10: a real as `{:.6e}`, a bool as `true` or `false`, an integer in decimal,
        // the reals are the Book's (`1.000000e0`, `6.321206e-1`)
        let cases = [
            (TableCell::Real(1.0), "1.000000e0"),
            (TableCell::Real(0.0), "0.000000e0"),
            (TableCell::Real(0.632_120_558_828_557_7), "6.321206e-1"),
            (TableCell::Real(-2.5e-7), "-2.500000e-7"),
            (TableCell::Real(1234.5), "1.234500e3"),
            (TableCell::Bool(true), "true"),
            (TableCell::Bool(false), "false"),
            (TableCell::Integer(128), "128"),
            (TableCell::Integer(-7), "-7"),
            (TableCell::Integer(u64::MAX as i128), "18446744073709551615"),
            (TableCell::Text("Step.vout".into()), "Step.vout"),
            // part VIII: the absent cell is an empty field, never a value written in its place
            (TableCell::Absent, ""),
        ];
        for (cell, want) in cases {
            assert_eq!(RenderNumber::text(&cell), want, "{cell:?}");
        }
    }
}
