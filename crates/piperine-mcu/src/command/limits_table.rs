//! `piperine-mcu limits`: the table of the stream `limits` of a run.
//!
//! The file is what `piperine run --records` writes, one JSON object a line; the other streams are passed over.

use std::path::Path;

/// The last record of one memory of one firmware.
struct LimitsRow {
    /// The instance that wrote it.
    instance: String,
    /// The memory.
    resource: String,
    /// The bytes on the host.
    host: u64,
    /// The estimate.
    estimated: u64,
    /// The limit; 0 when the chip gives none.
    limit: u64,
    /// How far the numbers can be trusted.
    state: String,
}

impl LimitsRow {
    /// The row of a line of the file, when it is a record of `limits`; a record that lacks a field is an error.
    fn of(line: &str) -> Result<Option<LimitsRow>, String> {
        if LimitsRow::text(line, "stream") != Some("limits") {
            return Ok(None);
        }
        let lacking = |field: &str| format!("a record of `limits` without `{field}`: {line}");
        let text = |field: &str| LimitsRow::text(line, field).map(str::to_string).ok_or_else(|| lacking(field));
        let number = |field: &str| LimitsRow::number(line, field).ok_or_else(|| lacking(field));
        Ok(Some(LimitsRow {
            instance: text("instance")?,
            resource: text("resource")?,
            host: number("host")?,
            estimated: number("estimated")?,
            limit: number("limit")?,
            state: text("state")?,
        }))
    }

    /// What follows `"field":` in `line`.
    fn after<'line>(line: &'line str, field: &str) -> Option<&'line str> {
        let key = format!("\"{field}\":");
        line.find(&key).map(|from| line[from + key.len()..].trim_start())
    }

    /// The text of `field`; the texts of these records hold no escape.
    fn text<'line>(line: &'line str, field: &str) -> Option<&'line str> {
        LimitsRow::after(line, field)?.strip_prefix('"')?.split('"').next()
    }

    /// The number of `field`.
    fn number(line: &str, field: &str) -> Option<u64> {
        let rest = LimitsRow::after(line, field)?;
        rest[..rest.find(|letter: char| !letter.is_ascii_digit()).unwrap_or(rest.len())].parse().ok()
    }

    /// The row as a line: each number is the host's or an estimate, and the margin is what the limit leaves of the one
    /// judged.
    fn line(&self) -> String {
        let judged = if self.estimated > 0 { self.estimated } else { self.host };
        let estimate = if self.estimated > 0 { self.estimated.to_string() } else { "-".to_string() };
        let (limit, margin) = if self.limit == 0 {
            ("-".to_string(), "-".to_string())
        } else {
            (self.limit.to_string(), (i128::from(self.limit) - i128::from(judged)).to_string())
        };
        format!(
            "{:<20} {:<10} {:>10} {:>10} {:>10} {:>11}  {}\n",
            self.instance, self.resource, self.host, estimate, limit, margin, self.state
        )
    }
}

/// The last record of each memory, as a row that says it is an estimate.
pub struct LimitsTable;

impl LimitsTable {
    /// The table of the records in the file `records`.
    pub fn of_records(records: &Path) -> Result<String, String> {
        let text = std::fs::read_to_string(records).map_err(|error| format!("cannot read {}: {error}", records.display()))?;
        LimitsTable::of_text(&text)
    }

    /// The table of the records `text`, the last of each memory of each instance in the order they first came.
    fn of_text(text: &str) -> Result<String, String> {
        let mut rows: Vec<LimitsRow> = Vec::new();
        for line in text.lines() {
            let Some(row) = LimitsRow::of(line)? else { continue };
            match rows.iter_mut().find(|kept| kept.instance == row.instance && kept.resource == row.resource) {
                Some(kept) => *kept = row,
                None => rows.push(row),
            }
        }
        if rows.is_empty() {
            return Err("no record of the stream `limits` in the file".to_string());
        }
        let mut table = String::from("Estimates from the host's build of the firmware, not measurements of the chip. Bytes.\n");
        table += &format!(
            "{:<20} {:<10} {:>10} {:>10} {:>10} {:>11}  {}\n",
            "instance", "memory", "host", "estimate", "limit", "margin", "state"
        );
        for row in &rows {
            table += &row.line();
        }
        Ok(table)
    }
}
