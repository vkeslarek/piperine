//! `RecordLine`: an `emit` record as one line.

use std::io::{self, Write};

use piperine_api::{TableCell, ApiRecordField, Record, RenderNumber};


/// A record laid out for a terminal.
pub struct RecordLine;

impl RecordLine {
    /// `@<time>+<microstep> <instance> <stream> <field>=<value> ...` (`@<swept param>=<value>+<microstep> ..` at a point of a `dc` sweep), one space between fields; a text in
    /// double quotes, an absent `Option` value as `None`.
    pub fn write(record: &Record, out: &mut dyn Write) -> io::Result<()> {
        write!(out, "@{}+{} {} {}", record.stamp(), record.microstep, record.instance, record.stream)?;
        for (name, field) in &record.fields {
            let value = match field {
                ApiRecordField::Real(v) => RenderNumber::text(&TableCell::Real(*v)),
                ApiRecordField::Bool(v) => RenderNumber::text(&TableCell::Bool(*v)),
                ApiRecordField::Integer(v) => RenderNumber::text(&TableCell::Integer(*v)),
                ApiRecordField::Float(v) => RenderNumber::text(&TableCell::Float(*v)),
                ApiRecordField::Wide(v) => RenderNumber::text(&TableCell::Wide(v.clone())),
                ApiRecordField::Text(v) => format!("\"{v}\""),
                ApiRecordField::Variant(v) => v.clone(),
                ApiRecordField::Composite(v) => RenderNumber::text(&TableCell::Composite(v.clone())),
            };
            write!(out, " {name}={value}")?;
        }
        writeln!(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_api::CompositeCell;

    /// A record of the render tests and the terminal line it lays out as.
    struct SampleRecord;

    impl SampleRecord {
        fn record(time: f64, instance: &str, stream: &str, fields: Vec<(&str, ApiRecordField)>) -> Record {
            Record { time: Some(time), point: None, microstep: 0, instance: instance.into(), stream: stream.into(), fields: fields.into_iter().map(|(n, f)| (n.to_string(), f)).collect(), iteration: None, analysis: None }
        }

        fn line(record: &Record) -> String {
            let mut out = Vec::new();
            RecordLine::write(record, &mut out).expect("a vector takes writes");
            String::from_utf8(out).expect("text")
        }
    }

    #[test]
    fn a_record_is_one_line() {
        // CLI-06 AC 2: `@<time>+<microstep> <instance path> <stream> <field>=<value> ...`; the lines are the
        // Book's (chapter 13): a real, a text in double quotes (AC 4), a bool, an integer, an
        // an absent `Option` as `None` (AC 5), and a record with no field
        let trip = SampleRecord::record(6.931472e-7, "Step.mon", "trip", vec![("v", ApiRecordField::Real(0.5))]);
        assert_eq!(SampleRecord::line(&trip), "@6.931472e-7+0 Step.mon trip v=5.000000e-1\n");
        let check = SampleRecord::record(
            6.931472e-7,
            "Step.mon",
            "checks",
            vec![("kind", ApiRecordField::Text("require".into())), ("name", ApiRecordField::Text("crossed_upward".into())), ("pass", ApiRecordField::Bool(true))],
        );
        assert_eq!(SampleRecord::line(&check), "@6.931472e-7+0 Step.mon checks kind=\"require\" name=\"crossed_upward\" pass=true\n");
        let absent = ApiRecordField::Composite(Box::new(CompositeCell::Option(None)));
        let lost = SampleRecord::record(5e-7, "AdderTop.add", "lost", vec![("t", ApiRecordField::Real(5e-7)), ("a", ApiRecordField::Integer(3)), ("b", absent)]);
        assert_eq!(SampleRecord::line(&lost), "@5.000000e-7+0 AdderTop.add lost t=5.000000e-7 a=3 b=None\n");
        assert_eq!(SampleRecord::line(&SampleRecord::record(0.0, "Top", "tick", vec![])), "@0.000000e0+0 Top tick\n");
    }
}
