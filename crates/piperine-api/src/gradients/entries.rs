//! `GradientEntries`: the derivatives of the records of a run, collected as the solver delivers them.
//!
//! A record brings its derivatives one by one, right after itself. Each is put in the place of its field and its param among the
//! entries the record opened, so the entries are in the order of the records, then of the fields, then of the params, whatever
//! order the solver gives them in: a host pairs them with the records by position. An entry nothing fills says so
//! ([`NoGradient::NotCarried`]).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use piperine_solver::protocol::RecordGradient;

use super::{GradientEntry, GradientParams, NoGradient};
use crate::record::Record;

/// One real field of a record.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RealField {
    /// The field, a part of a composite by its path: `at.x`.
    pub(crate) name: String,
    /// Where it is in the bytes of the record; `None` for one whose derivative no run carries.
    pub(crate) leaf: Option<u32>,
}

/// The entries of the records of a run, shared by the session and what delivers the records of each call of the host. They are the ones
/// of the session wherever the session goes, another thread included.
#[derive(Clone)]
pub(crate) struct SharedEntries(Arc<Mutex<GradientEntries>>);

impl SharedEntries {
    /// No entry yet, of a run by `params`.
    pub(crate) fn new(params: &GradientParams) -> SharedEntries {
        SharedEntries(Arc::new(Mutex::new(GradientEntries::new(params))))
    }

    /// The entries, for one call.
    pub(crate) fn lent(&self) -> MutexGuard<'_, GradientEntries> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The entries of the records of a run.
pub(crate) struct GradientEntries {
    /// The full path of each param, in the order of the key.
    params: Vec<String>,
    /// The entries of the records so far, until the session takes them.
    entries: Vec<GradientEntry>,
    /// Where each real field of the last record is in its bytes; its entries are the last ones.
    open: Vec<Option<u32>>,
}

impl GradientEntries {
    /// No entry yet, of a run by `params`.
    fn new(params: &GradientParams) -> GradientEntries {
        GradientEntries { params: params.labels(), entries: Vec::new(), open: Vec::new() }
    }

    /// The host is given `record`, whose real fields are `fields`, in order: the entries of each are made, to be filled by the
    /// derivatives that follow it.
    pub(crate) fn open(&mut self, record: &Record, fields: Vec<RealField>) {
        for field in &fields {
            for param in &self.params {
                let what = format!("{}.{}.{}", record.instance, record.stream, field.name);
                self.entries.push(GradientEntry {
                    stream: record.stream.clone(),
                    instance: record.instance.clone(),
                    time: record.time,
                    point: record.point.clone(),
                    field: field.name.clone(),
                    param: param.clone(),
                    value: Err(NoGradient::NotCarried { what }),
                });
            }
        }
        self.open = fields.into_iter().map(|field| field.leaf).collect();
    }

    /// No record is open: what the solver gives now belongs to one the host is not given.
    pub(crate) fn close(&mut self) {
        self.open.clear();
    }

    /// Takes one derivative of the open record. One of a real the record's site leaves out has no entry: the record has no such
    /// field.
    pub(crate) fn fill(&mut self, gradient: RecordGradient<'_>) {
        let first = self.entries.len() - self.open.len() * self.params.len();
        let Some(field) = self.open.iter().position(|leaf| *leaf == Some(gradient.leaf)) else { return };
        if gradient.param < self.params.len() {
            self.entries[first + field * self.params.len() + gradient.param].value = gradient.value.map_err(NoGradient::from);
        }
    }

    /// The entries so far, which leave the collector.
    pub(crate) fn take(&mut self) -> Vec<GradientEntry> {
        self.close();
        std::mem::take(&mut self.entries)
    }
}

#[cfg(test)]
mod tests {
    use piperine_solver::prelude::MissingGradient;

    use super::*;

    /// Records and derivatives written by hand.
    struct Written;

    impl Written {
        /// The collector of a run by `Top.a` and `Top.b`.
        fn collector() -> GradientEntries {
            GradientEntries { params: vec!["Top.a".into(), "Top.b".into()], entries: Vec::new(), open: Vec::new() }
        }

        /// A record of `stream` at `time`.
        fn record(stream: &str, time: f64) -> Record {
            Record { time: Some(time), instance: "Top".into(), stream: stream.into(), ..Record::empty() }
        }

        /// The fields `names`, eight bytes each from 0 on.
        fn fields(names: &[&str]) -> Vec<RealField> {
            names.iter().enumerate().map(|(at, name)| RealField { name: name.to_string(), leaf: Some(8 * at as u32) }).collect()
        }
    }

    #[test]
    fn each_derivative_goes_to_its_field_and_param_in_the_order_of_the_records() {
        let mut collector = Written::collector();
        collector.open(&Written::record("first", 1.0), Written::fields(&["x", "y"]));
        // the solver goes param by param: the entries go field by field
        for (param, leaf, value) in [(0, 0, 1.0), (0, 8, 2.0), (1, 0, 3.0), (1, 8, 4.0)] {
            collector.fill(RecordGradient { param, leaf, value: Ok(value) });
        }
        collector.open(&Written::record("second", 2.0), Written::fields(&["z"]));
        let grazing = MissingGradient::Grazing { cross: "Top.c".into(), time: 2.0 };
        collector.fill(RecordGradient { param: 1, leaf: 0, value: Err(&grazing) });
        let found: Vec<_> = collector.take().into_iter().map(|entry| (entry.stream, entry.field, entry.param, entry.value)).collect();
        let entry = |stream: &str, field: &str, param: &str, value| (stream.to_string(), field.to_string(), param.to_string(), value);
        let want = vec![
            entry("first", "x", "Top.a", Ok(1.0)),
            entry("first", "x", "Top.b", Ok(3.0)),
            entry("first", "y", "Top.a", Ok(2.0)),
            entry("first", "y", "Top.b", Ok(4.0)),
            entry("second", "z", "Top.a", Err(NoGradient::NotCarried { what: "Top.second.z".into() })),
            entry("second", "z", "Top.b", Err(NoGradient::Grazing { cross: "Top.c".into(), time: 2.0 })),
        ];
        assert_eq!(found, want);
        assert!(collector.take().is_empty(), "they left the collector");
    }

    #[test]
    fn a_derivative_of_a_record_the_host_is_not_given_reaches_no_other() {
        let mut collector = Written::collector();
        collector.open(&Written::record("first", 1.0), Written::fields(&["x"]));
        collector.close();
        collector.fill(RecordGradient { param: 0, leaf: 0, value: Ok(9.0) });
        assert!(collector.take().iter().all(|entry| matches!(entry.value, Err(NoGradient::NotCarried { .. }))));
    }
}
