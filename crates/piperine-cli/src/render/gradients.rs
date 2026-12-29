//! `GradientTable`: the derivatives of a run's records as one table, after the run's own.

use std::io::{self, Write};

use piperine_api::{GradientEntry, Gradients, Table, TableCell};

use crate::render::table::TextTable;

/// The gradients of a run laid out for a terminal.
pub struct GradientTable;

impl GradientTable {
    /// An empty line, the line `gradients`, then the columns `record`, `field`, `param` and `value` with one row per entry, in
    /// the order the run gives them; nothing for a run with no entry, whose signals' derivatives are columns of its table.
    pub fn write(gradients: &Gradients, out: &mut dyn Write) -> io::Result<()> {
        if gradients.entries.is_empty() {
            return Ok(());
        }
        writeln!(out)?;
        writeln!(out, "gradients")?;
        TextTable::write(&Self::table(gradients), out)
    }

    /// An empty line, then one line for each param by which nothing the run was asked for has a derivative; nothing when there is none.
    pub fn write_lost(gradients: &Gradients, table: &Table, out: &mut dyn Write) -> io::Result<()> {
        let lost = gradients.lost(table);
        if !lost.is_empty() {
            writeln!(out)?;
        }
        lost.iter().try_for_each(|line| writeln!(out, "{line}"))
    }

    /// The entries as rows.
    fn table(gradients: &Gradients) -> Table {
        let columns = ["record", "field", "param", "value"].map(String::from).to_vec();
        let rows = gradients
            .entries
            .iter()
            .map(|entry| vec![Self::record(entry), TableCell::Text(entry.field.clone()), TableCell::Text(entry.param.clone()), Self::value(entry)])
            .collect();
        Table::new(columns, rows)
    }

    /// The record of an entry, as a record line begins: `@<stamp> <instance> <stream>`.
    fn record(entry: &GradientEntry) -> TableCell {
        TableCell::Text(format!("@{} {} {}", entry.stamp(), entry.instance, entry.stream))
    }

    /// The derivative, or the diagnostic that stands in its place.
    fn value(entry: &GradientEntry) -> TableCell {
        match &entry.value {
            Ok(value) => TableCell::Real(*value),
            Err(missing) => TableCell::Text(missing.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_api::NoGradient;

    /// Entries of the render test and the lines they lay out as.
    struct SampleGradients;

    impl SampleGradients {
        fn entry(field: &str, value: Result<f64, NoGradient>) -> GradientEntry {
            GradientEntry { stream: "edge".into(), instance: "Top".into(), time: Some(6e-4), point: None, field: field.into(), param: "Top.c.vth".into(), value }
        }

        fn laid_out(gradients: &Gradients) -> String {
            let mut out = Vec::new();
            GradientTable::write(gradients, &mut out).expect("a vector takes writes");
            String::from_utf8(out).expect("text")
        }
    }

    #[test]
    fn a_diagnostic_stands_in_the_column_value() {
        // GRD-12 AC 2: the four columns; a number as a table writes it, a diagnostic with its code and its event
        let missing = NoGradient::EventAppears { event: "Top.d".into() };
        let entries = vec![SampleGradients::entry("t", Ok(1e-3)), SampleGradients::entry("u", Err(missing))];
        let text = SampleGradients::laid_out(&Gradients { entries, signal_columns: Vec::new(), signal_params: Vec::new() });
        let want = [
            "",
            "gradients",
            "record                 field  param      value",
            "@6.000000e-4 Top edge  t      Top.c.vth  1.000000e-3",
            "@6.000000e-4 Top edge  u      Top.c.vth  E0808: a small change of the param makes `Top.d` appear, disappear, change its order or commit another value",
            "",
        ];
        assert_eq!(text, want.join("\n"));
        assert_eq!(SampleGradients::laid_out(&Gradients::default()), "");
    }
}
