//! `RecordLine`: an `emit` record as one line.

use std::io::{self, Write};

use piperine_api::{TableCell, RecordField, Record, RenderNumber};


/// A record laid out for a terminal.
pub struct RecordLine;

impl RecordLine {
    /// `@<time> <instance> <stream> <field>=<value> ...` (`@<swept param>=<value> ..` at a point of a `dc` sweep, §19 rule 1), one space between fields; a text in
    /// double quotes and escaped as a literal of the language is, an absent `Option` value as `None`.
    pub fn write(record: &Record, out: &mut dyn Write) -> io::Result<()> {
        write!(out, "@{} {} {}", record.stamp(), record.instance, record.stream)?;
        for (name, field) in &record.fields {
            let value = match field {
                RecordField::Real(v) => RenderNumber::text(&TableCell::Real(*v)),
                RecordField::Bool(v) => RenderNumber::text(&TableCell::Bool(*v)),
                RecordField::Integer(v) => RenderNumber::text(&TableCell::Integer(*v)),
                RecordField::Float(v) => RenderNumber::text(&TableCell::Float(*v)),
                RecordField::Wide(v) => RenderNumber::text(&TableCell::Wide(v.clone())),
                RecordField::Text(v) => format!("{v:?}"),
                RecordField::Variant(v) => v.clone(),
                RecordField::Composite(v) => RenderNumber::text(&TableCell::Composite(v.clone())),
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
        fn record(time: f64, instance: &str, stream: &str, fields: Vec<(&str, RecordField)>) -> Record {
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
        // CLI-06 AC 2: `@<time> <instance path> <stream> <field>=<value> ...`; the lines are the
        // Book's (chapter 13): a real, a text in double quotes (AC 4), a bool, an integer, an
        // an absent `Option` as `None` (AC 5), and a record with no field
        let trip = SampleRecord::record(6.931472e-7, "Step.mon", "trip", vec![("v", RecordField::Real(0.5))]);
        assert_eq!(SampleRecord::line(&trip), "@6.931472e-7 Step.mon trip v=5.000000e-1\n");
        let check = SampleRecord::record(
            6.931472e-7,
            "Step.mon",
            "checks",
            vec![("kind", RecordField::Text("require".into())), ("name", RecordField::Text("crossed_upward".into())), ("pass", RecordField::Bool(true))],
        );
        assert_eq!(SampleRecord::line(&check), "@6.931472e-7 Step.mon checks kind=\"require\" name=\"crossed_upward\" pass=true\n");
        let absent = RecordField::Composite(Box::new(CompositeCell::Variant { enum_name: "Option".into(), variant: "None".into(), form: piperine_api::TypeFieldsForm::Unit, optional: true, fields: vec![] }));
        let lost = SampleRecord::record(5e-7, "AdderTop.add", "lost", vec![("t", RecordField::Real(5e-7)), ("a", RecordField::Integer(3)), ("b", absent)]);
        assert_eq!(SampleRecord::line(&lost), "@5.000000e-7 AdderTop.add lost t=5.000000e-7 a=3 b=None\n");
        assert_eq!(SampleRecord::line(&SampleRecord::record(0.0, "Top", "tick", vec![])), "@0.000000e0 Top tick\n");
    }

    #[test]
    fn a_text_field_is_written_as_a_literal() {
        // a quote and a newline of a `str` do not end the field or the line
        let record = Record { time: Some(0.0), point: None, microstep: 0, instance: "Top".into(), stream: "s".into(), fields: vec![("m".into(), RecordField::Text("a \"b\"\nc".into()))], iteration: None, analysis: None };
        let mut out = Vec::new();
        RecordLine::write(&record, &mut out).expect("writing to memory");
        let line = String::from_utf8(out).expect("UTF-8");
        assert!(line.ends_with(" m=\"a \\\"b\\\"\\nc\"\n") && line.lines().count() == 1, "{line:?}");
    }
}
