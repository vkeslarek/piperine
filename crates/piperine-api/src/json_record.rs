//! `JsonRecord`: an `emit` record as one JSON object, one line of a JSON Lines file. Written by hand: five value kinds and one string escape need no JSON crate.

use std::io::{self, Write};

use crate::record::{RecordField, Record};
use crate::table::TableCell;

/// A record laid out for a file a script reads.
pub struct JsonRecord;

impl JsonRecord {
    /// `{"time":..,"microstep":..,"instance":"..","stream":"..","analysis":"..","fields":{..}}` and a line break: the analysis is
    /// `op` or `transient`, and a record of an `analog` block has its Newton iteration after it, `"iteration":3`, which tells
    /// the traces of one step apart (§19 rule 1). A record of a point of a `dc`
    /// sweep has no time: its line starts with `"point":{"<swept param>":<value>}` in its place. A real is a
    /// JSON number in Rust's shortest form that reads back as the same `f64` (a real JSON cannot
    /// hold, NaN or an infinity, is the string `"NaN"`, `"inf"` or `"-inf"`), a `bool` a JSON
    /// boolean, an integer a JSON number, a text a JSON string and an absent `Option` value `null`.
    pub fn write(record: &Record, out: &mut dyn Write) -> io::Result<()> {
        if let Some(point) = &record.point {
            write!(out, "{{\"point\":{{{}:{}}}", JsonRecord::string(&point.name), JsonRecord::real(point.value))?;
        } else {
            write!(out, "{{\"time\":{}", record.time.map_or_else(|| "null".to_string(), JsonRecord::real))?;
        }
        let microstep = record.microstep;
        write!(out, ",\"microstep\":{microstep},\"instance\":{},\"stream\":{}", JsonRecord::string(&record.instance), JsonRecord::string(&record.stream))?;
        if let Some(analysis) = record.analysis_name() {
            write!(out, ",\"analysis\":{}", JsonRecord::string(analysis))?;
        }
        if let Some(iteration) = record.iteration {
            write!(out, ",\"iteration\":{iteration}")?;
        }
        write!(out, ",\"fields\":{{")?;
        for (i, (name, field)) in record.fields.iter().enumerate() {
            if i > 0 {
                write!(out, ",")?;
            }
            let value = match field {
                RecordField::Real(v) => JsonRecord::real(*v),
                RecordField::Bool(v) => v.to_string(),
                RecordField::Integer(v) => v.to_string(),
                RecordField::Float(v) => JsonRecord::float(v),
                RecordField::Wide(v) => v.text(),
                RecordField::Text(v) | RecordField::Variant(v) => JsonRecord::string(v),
                RecordField::Composite(v) => v.json(&JsonRecord::scalar, &JsonRecord::string),
            };
            write!(out, "{}:{value}", JsonRecord::string(name))?;
        }
        writeln!(out, "}}}}")
    }

    /// A scalar part of a composite value as JSON: a number, a boolean, a string or `null`.
    fn scalar(cell: &TableCell) -> String {
        match cell {
            TableCell::Real(v) => JsonRecord::real(*v),
            TableCell::Bool(v) => v.to_string(),
            TableCell::Integer(v) => v.to_string(),
            TableCell::Float(v) => JsonRecord::float(v),
            TableCell::Wide(v) => v.text(),
            TableCell::Text(v) | TableCell::Logic(v) => JsonRecord::string(v),
            TableCell::Composite(_) | TableCell::Absent => "null".to_string(),
        }
    }

    /// An `f16`, `f32` or `f128` as a JSON number in its shortest form that reads back as the same value (a NaN or an infinity
    /// is the string `"NaN"`, `"inf"` or `"-inf"`, as a real is).
    fn float(value: &crate::number_cell::FloatCell) -> String {
        if value.is_finite() {
            return value.text();
        }
        let nearest = value.nearest_f64();
        JsonRecord::real(nearest)
    }

    /// Encodes a real as a JSON number, or a string for a non-finite value.
    fn real(value: f64) -> String {
        if value.is_nan() {
            "\"NaN\"".into()
        } else if value.is_infinite() {
            if value > 0.0 { "\"inf\"".into() } else { "\"-inf\"".into() }
        } else {
            format!("{value:?}")
        }
    }

    /// A JSON string: `"`, `\` and the control characters escaped.
    fn string(text: &str) -> String {
        let mut quoted = String::with_capacity(text.len() + 2);
        quoted.push('"');
        for c in text.chars() {
            match c {
                '"' => quoted.push_str("\\\""),
                '\\' => quoted.push_str("\\\\"),
                '\n' => quoted.push_str("\\n"),
                '\r' => quoted.push_str("\\r"),
                '\t' => quoted.push_str("\\t"),
                c if (c as u32) < 0x20 => quoted.push_str(&format!("\\u{:04x}", c as u32)),
                c => quoted.push(c),
            }
        }
        quoted.push('"');
        quoted
    }
}

#[cfg(test)]
mod tests {
    use piperine_solver::protocol::SideAnalysisKind;

    use super::*;
    use crate::composite::CompositeCell;

    /// A record as the JSON line a script reads.
    struct RecordedLine;

    impl RecordedLine {
        fn line(record: &Record) -> String {
            let mut out = Vec::new();
            JsonRecord::write(record, &mut out).expect("a vector takes writes");
            String::from_utf8(out).expect("text")
        }
    }

    #[test]
    fn the_absent_cell_is_null() {
        // part VIII: a leaf a value does not hold (the payload of a `None`) is `null` in JSON, as an empty field in
        // text and CSV: the same cell, three spellings, never a value in its place
        assert_eq!(JsonRecord::scalar(&TableCell::Absent), "null");
    }

    #[test]
    fn a_line_has_the_analysis_and_the_iteration_of_a_trace() {
        // §19 rule 1: two iterations of one step are two lines a script tells apart, and a record of a reaction has none
        let record = |iteration, analysis| Record { time: Some(1e-6), point: None, microstep: 0, instance: "T".into(), stream: "s".into(), fields: vec![], iteration, analysis: Some(analysis) };
        let start = "{\"time\":1e-6,\"microstep\":0,\"instance\":\"T\",\"stream\":\"s\",";
        assert_eq!(RecordedLine::line(&record(Some(1), SideAnalysisKind::Transient)), format!("{start}\"analysis\":\"transient\",\"iteration\":1,\"fields\":{{}}}}\n"));
        assert_eq!(RecordedLine::line(&record(Some(2), SideAnalysisKind::Transient)), format!("{start}\"analysis\":\"transient\",\"iteration\":2,\"fields\":{{}}}}\n"));
        assert_eq!(RecordedLine::line(&record(None, SideAnalysisKind::OperatingPoint)), format!("{start}\"analysis\":\"op\",\"fields\":{{}}}}\n"));
    }

    #[test]
    fn each_value_kind_has_its_json() {
        // CLI-12 AC 5: a real is a JSON number, a bool a boolean, an integer a number, a text a
        // string and an unknown `null`; AC 3: the keys are time, microstep, instance, stream and fields
        let record = Record {
            time: Some(1e-6),
            point: None,
            microstep: 2,
            instance: "Step.mon".into(),
            stream: "trip".into(),
            fields: vec![
                ("v".into(), RecordField::Real(0.5)),
                ("ok".into(), RecordField::Bool(true)),
                ("n".into(), RecordField::Integer(-7)),
                ("big".into(), RecordField::Integer(u64::MAX as i128)),
                ("kind".into(), RecordField::Text("require".into())),
                ("absent".into(), RecordField::Composite(Box::new(CompositeCell::Variant { enum_name: "Option".into(), variant: "None".into(), form: piperine_ir::TypeFieldsForm::Unit, optional: true, fields: vec![] }))),
            ],
            iteration: None,
            analysis: None,
        };
        assert_eq!(
            RecordedLine::line(&record),
            "{\"time\":1e-6,\"microstep\":2,\"instance\":\"Step.mon\",\"stream\":\"trip\",\"fields\":{\"v\":0.5,\"ok\":true,\"n\":-7,\"big\":18446744073709551615,\"kind\":\"require\",\"absent\":null}}\n"
        );
        // a record with no field has an empty object
        let bare = Record { time: Some(0.0), point: None, microstep: 0, instance: "T".into(), stream: "s".into(), fields: vec![], iteration: None, analysis: None };
        assert_eq!(RecordedLine::line(&bare), "{\"time\":0.0,\"microstep\":0,\"instance\":\"T\",\"stream\":\"s\",\"fields\":{}}\n");
        // string escaping: a quote, a backslash, a line break and a control character
        let text = Record { time: Some(0.0), point: None, microstep: 0, instance: "T".into(), stream: "s".into(), fields: vec![("m".into(), RecordField::Text("a\"b\\c\nd\u{1}".into()))], iteration: None, analysis: None };
        assert_eq!(RecordedLine::line(&text), "{\"time\":0.0,\"microstep\":0,\"instance\":\"T\",\"stream\":\"s\",\"fields\":{\"m\":\"a\\\"b\\\\c\\nd\\u0001\"}}\n");
        // a real reads back as the same f64: the shortest form is exact
        for v in [0.1, 6.931075e-7, 1.0 / 3.0, 1e300, -2.5e-300, f64::MIN_POSITIVE] {
            let record = Record { time: Some(v), point: None, microstep: 0, instance: "T".into(), stream: "s".into(), fields: vec![], iteration: None, analysis: None };
            let text = RecordedLine::line(&record);
            let number = text.strip_prefix("{\"time\":").and_then(|t| t.split(',').next()).expect("a time");
            assert_eq!(number.parse::<f64>().expect("a number"), v, "{text}");
        }
        // a value JSON has no number for is a string, never a bare `NaN`
        let nan = Record { time: Some(0.0), point: None, microstep: 0, instance: "T".into(), stream: "s".into(), fields: vec![("x".into(), RecordField::Real(f64::NAN)), ("y".into(), RecordField::Real(f64::NEG_INFINITY))], iteration: None, analysis: None };
        assert!(RecordedLine::line(&nan).contains("\"x\":\"NaN\",\"y\":\"-inf\""), "{}", RecordedLine::line(&nan));
    }
}
