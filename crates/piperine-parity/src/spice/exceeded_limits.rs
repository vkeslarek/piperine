//! The limits of the safe operating area an instance exceeds at an operating point: what ngspice prints as warnings, and what
//! the reactions of the library's module write as records.

use piperine_api::{ApiRecordField, Record};

/// One limit an instance exceeds: the magnitude the model checks and the limit it is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExceededLimit {
    /// The value checked, a voltage, a current, a power or a temperature.
    pub measured: f64,
    /// The limit it is over.
    pub limit: f64,
}

impl ExceededLimit {
    /// The text between the value and the limit in every such warning of ngspice.
    const VERB: &'static str = " has exceeded ";

    /// The limits ngspice's warnings in `output` name for `instance`, by limit: the lines
    /// `Instance: <instance> Model: <card> <name>=<value> [<unit>] [at …] has exceeded <limit name>=<limit>`, which
    /// `.options warn=1` asks for. A warning with no number on either side is refused, with its text.
    pub fn printed(output: &str, instance: &str) -> Result<Vec<ExceededLimit>, String> {
        let prefix = format!("Instance: {} ", instance.to_ascii_lowercase());
        let warnings = output.lines().filter_map(|line| line.strip_prefix(&prefix)?.split_once(Self::VERB));
        let limits: Result<Vec<ExceededLimit>, String> = warnings
            .map(|(left, right)| match (Self::first_number(left), Self::first_number(right)) {
                (Some(measured), Some(limit)) => Ok(ExceededLimit { measured, limit }),
                _ => Err(format!("ngspice's warning of `{instance}` states no value and limit: `{left}{}{right}`", Self::VERB)),
            })
            .collect();
        limits.map(Self::ordered)
    }

    /// The limits the records of the instance at `path` name, by limit: of each record with a field `limit` or `maximum`, that
    /// field and its first real field, the value checked. A record without the two is no check of a limit.
    pub fn recorded(records: &[Record], path: &str) -> Vec<ExceededLimit> {
        let checks = records.iter().filter(|record| record.instance == path).filter_map(|record| {
            let limit = ["limit", "maximum"].into_iter().find_map(|name| Self::real(record, |field| field == name))?;
            Some(ExceededLimit { measured: Self::real(record, |_| true)?, limit })
        });
        Self::ordered(checks.collect())
    }

    /// The first real field of `record` whose name `wanted` accepts.
    fn real(record: &Record, wanted: impl Fn(&str) -> bool) -> Option<f64> {
        record.fields.iter().find_map(|(name, value)| match value {
            ApiRecordField::Real(value) if wanted(name) => Some(*value),
            _ => None,
        })
    }

    /// The number after the first `=` of `text`, up to the next blank.
    fn first_number(text: &str) -> Option<f64> {
        text.split_once('=')?.1.split_whitespace().next()?.parse().ok()
    }

    /// `limits` in the order of the limit, then of the value.
    fn ordered(mut limits: Vec<ExceededLimit>) -> Vec<ExceededLimit> {
        limits.sort_by(|one, other| one.limit.total_cmp(&other.limit).then(one.measured.total_cmp(&other.measured)));
        limits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_gives_the_value_and_the_limit_of_its_own_instance() {
        let output = "Instance: q1 Model: n |Vbe|=0.75 has exceeded Vbe_max=0.7\nInstance: q1 Model: n Ic=0.003919 A at Vce=5 V has exceeded Ic_max=0.001 A\nInstance: q12 Model: n |Vce|=5 has exceeded Vce_max=4.5\n        at Vce=5 V, Ib=3.919e-05 A, and Ic=0.003919 A\n";
        assert_eq!(ExceededLimit::printed(output, "Q1"), Ok(vec![ExceededLimit { measured: 0.003919, limit: 0.001 }, ExceededLimit { measured: 0.75, limit: 0.7 }]));
        assert_eq!(ExceededLimit::printed(output, "q3"), Ok(vec![]));
    }

    #[test]
    fn a_warning_with_no_value_is_refused_with_its_text() {
        let refusal = ExceededLimit::printed("Instance: q1 Model: n substrate juntion is forward biased has exceeded Vsub_max=0.3\n", "q1");
        assert!(refusal.expect_err("no value").contains("forward biased"));
    }

    #[test]
    fn a_record_gives_its_first_real_field_and_its_limit() {
        let record = |instance: &str, fields: &[(&str, f64)]| Record {
            time: Some(0.0),
            point: None,
            microstep: 0,
            instance: instance.to_string(),
            stream: "check".to_string(),
            fields: fields.iter().map(|(name, value)| (name.to_string(), ApiRecordField::Real(*value))).collect(),
            iteration: None,
            analysis: None,
        };
        let records = [record("Top.m1", &[("current", 3.0), ("voltage", 9.0), ("limit", 2.0)]), record("Top.m1", &[("value", 0.7), ("maximum", 0.6)]), record("Top.m2", &[("value", 5.0), ("limit", 1.0)]), record("Top.m1", &[("value", 5.0)])];
        assert_eq!(ExceededLimit::recorded(&records, "Top.m1"), [ExceededLimit { measured: 0.7, limit: 0.6 }, ExceededLimit { measured: 3.0, limit: 2.0 }]);
    }
}
