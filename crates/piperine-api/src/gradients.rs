//! The gradients of a run as a host reads them: what a run asked for them gives ([`Gradients`]), why one is missing
//! ([`NoGradient`]), and which params have one ([`GradientAvailability`]).

mod casts;
mod columns;
mod entries;
mod float_leaves;
mod params;
mod seeds;

use piperine_solver::prelude::Seconds;
use std::fmt;

use piperine_plan::GradientObstacle;
use piperine_solver::prelude::MissingGradient;

use crate::record::{Record, SweptPoint};
use crate::table::{Table, TableCell};

pub(crate) use casts::DesignCasts;
pub(crate) use columns::{GradientColumns, GradientRows, NetTangent, RowPlace, SignalNames};
pub(crate) use entries::{RealField, SharedEntries};
pub(crate) use float_leaves::FloatLeaf;
pub(crate) use params::GradientParams;
pub(crate) use seeds::GradientSeeds;

/// The derivatives of a run with the key `gradients`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gradients {
    /// One for each real field of each record and each param asked, in the order the run gives its records, then of the fields, then
    /// of the key: a host pairs them with the records by position. A field that holds no number (a `None`) has no entry; one
    /// whose derivative is not carried has an entry that says so.
    pub entries: Vec<GradientEntry>,
    /// The names of the columns `d(<signal>)/d(<param>)` the run adds to its table, in order.
    pub signal_columns: Vec<String>,
    /// The param of each of `signal_columns`, by its full path.
    pub signal_params: Vec<String>,
}

impl Gradients {
    /// One line for each param by which nothing the run was asked for has a derivative, neither a field of a record nor a signal of
    /// `table`, the run's own, with the first reason: a host prints them, so that a table of codes is not read as a result.
    pub fn lost(&self, table: &Table) -> Vec<String> {
        let mut params: Vec<&str> = Vec::new();
        let columns = self.signal_params.iter().map(String::as_str);
        for param in self.entries.iter().map(|entry| entry.param.as_str()).chain(columns) {
            if !params.contains(&param) {
                params.push(param);
            }
        }
        params.into_iter().filter_map(|param| self.lost_by(param, table)).collect()
    }

    /// The line of `param`; `None` when something has a derivative by it, or when nothing was there to have one.
    fn lost_by(&self, param: &str, table: &Table) -> Option<String> {
        let entries: Vec<&Result<f64, NoGradient>> = self.entries.iter().filter(|entry| entry.param == param).map(|entry| &entry.value).collect();
        let by_param = |column: &String| self.signal_columns.iter().zip(&self.signal_params).any(|(name, by)| name == column && by == param);
        let named: Vec<bool> = table.columns.iter().map(by_param).collect();
        let cells: Vec<&TableCell> = table.rows.iter().flat_map(|row| row.iter().zip(&named).filter(|(_, named)| **named).map(|(cell, _)| cell)).collect();
        if entries.iter().any(|value| value.is_ok()) || cells.iter().any(|cell| matches!(cell, TableCell::Real(_))) {
            return None;
        }
        let of_an_entry = entries.iter().find_map(|value| value.as_ref().err()).map(NoGradient::to_string);
        let code = cells.iter().find_map(|cell| if let TableCell::Text(code) = cell { Some(format!("{code} in the place of every number")) } else { None });
        Some(format!("nothing asked for has a derivative by `{param}`: {}", of_an_entry.or(code)?))
    }
}

/// The derivative of one field of one record with respect to one param.
#[derive(Debug, Clone, PartialEq)]
pub struct GradientEntry {
    /// The stream of the record.
    pub stream: String,
    /// The path of the instance that emitted it.
    pub instance: String,
    /// The time of the record, seconds; `None` at a point of a `dc` sweep, which has no time.
    pub time: Option<f64>,
    /// The point of the `dc` sweep that wrote the record; `None` for a record of any other analysis.
    pub point: Option<SweptPoint>,
    /// The field, a part of a composite by its path: `at.x`.
    pub field: String,
    /// The param, by its full path.
    pub param: String,
    /// The derivative, or why there is none.
    pub value: Result<f64, NoGradient>,
}

impl GradientEntry {
    /// Where the run was when the record was written, as [`Record::stamp`] prints it.
    pub fn stamp(&self) -> String {
        Record::stamp_of(self.time, self.point.as_ref())
    }
}

/// Why a derivative does not exist (§23.3).
#[derive(Debug, Clone, PartialEq)]
pub enum NoGradient {
    /// The value only touches the level of a crossing the field depends on (`E0807`).
    Grazing {
        /// The crossing, by the path of its instance.
        cross: String,
        /// Its time, seconds.
        time: f64,
    },
    /// An arbitrarily small change of the param makes an event appear, disappear or change its order (`E0808`).
    EventAppears {
        /// The event, by the path of its instance.
        event: String,
    },
    /// Whether a small change of the param makes an event appear cannot be told: in the first step after a jump, or of a run, the crossed
    /// value comes nearer its level than the step resolves, or rises through it with a slope the step does not resolve (`E0808`).
    EventUndecided {
        /// The event, by the path of its instance.
        event: String,
    },
    /// The run does not carry the derivative of this value: the field of a trace, which no reaction commits (`P0010`). It is not 0.
    NotCarried {
        /// The value, as the run names it.
        what: String,
    },
    /// A value that moves with the param reaches another through a cast to `f16`, `f32` or `f128`, which carries no derivative (`P0010`).
    Rounded {
        /// What is read, in words.
        read: String,
        /// What is written from it, in words.
        written: String,
    },
    /// The code that computes the value gives no derivative where the param is: it jumps or turns a corner there, or cannot be called
    /// again to be differenced (`P0010`).
    NoDerivative {
        /// Why, in words, with the path of the instance or the net.
        why: String,
    },
}

impl NoGradient {
    /// The code of the diagnostic: `E0807`, `E0808`, or `P0010` for a derivative the run does not carry.
    pub fn code(&self) -> &'static str {
        match self {
            NoGradient::Grazing { .. } => "E0807",
            NoGradient::EventAppears { .. } | NoGradient::EventUndecided { .. } => "E0808",
            NoGradient::NotCarried { .. } | NoGradient::Rounded { .. } | NoGradient::NoDerivative { .. } => "P0010",
        }
    }
}

impl From<&MissingGradient> for NoGradient {
    fn from(missing: &MissingGradient) -> NoGradient {
        match missing {
            MissingGradient::Grazing { cross, time } => NoGradient::Grazing { cross: cross.clone(), time: *time },
            MissingGradient::EventAppears { event } => NoGradient::EventAppears { event: event.clone() },
            MissingGradient::EventUndecided { event } => NoGradient::EventUndecided { event: event.clone() },
            MissingGradient::Rounded { read, written } => NoGradient::Rounded { read: read.clone(), written: written.clone() },
            MissingGradient::NoDerivative { why } => NoGradient::NoDerivative { why: why.clone() },
        }
    }
}

impl NoGradient {
    /// Why there is no derivative, without the code.
    pub(crate) fn reason(&self) -> String {
        match self {
            NoGradient::Grazing { cross, time } => format!("`{cross}` only touches its level at {time}, so its time has no derivative", time = Seconds(*time)),
            NoGradient::EventAppears { event } => format!("a small change of the param makes `{event}` appear, disappear, change its order or commit another value"),
            NoGradient::EventUndecided { event } => format!("whether a small change of the param makes `{event}` appear cannot be told: in the first step after a jump, or of the run, the step does not resolve where its value meets the level"),
            NoGradient::NotCarried { what } => format!("the run does not carry the derivative of `{what}`"),
            NoGradient::Rounded { read, written } => format!("{read} moves with the param and reaches {written} through a cast to `f16`, `f32` or `f128`, which carries no derivative"),
            NoGradient::NoDerivative { why } => format!("{why}"),
        }
    }
}

impl fmt::Display for NoGradient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.reason())
    }
}

/// Whether a param has a gradient (§21 rule 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientAvailability {
    /// A run may ask for derivatives with respect to it.
    Available,
    /// It has none, and a request for it is `E0809`.
    None(NoGradientReason),
}

/// Why a param has no gradient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoGradientReason {
    /// It only selects: a `match`, an `if`, a generation.
    Selects,
    /// It reaches only discrete values that are not real, a `where` or nothing.
    DiscreteOnly,
    /// A write of it makes the instance again.
    Structural,
    /// An initial value reads it, and the run does not carry how what it starts from moves.
    InitialValue,
    /// It is no `f64`.
    NotFloat,
    /// The request excludes it (`exclude_gradients`).
    Excluded,
    /// It is of an instance whose device is a foreign library.
    Foreign,
}

impl fmt::Display for GradientAvailability {
    /// `yes`, or the reason in the words of the metadata.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GradientAvailability::Available => f.write_str("yes"),
            GradientAvailability::None(reason) => reason.fmt(f),
        }
    }
}

impl fmt::Display for NoGradientReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NoGradientReason::Selects => "selects",
            NoGradientReason::DiscreteOnly => "discrete only",
            NoGradientReason::Structural => "structural",
            NoGradientReason::InitialValue => "initial value",
            NoGradientReason::NotFloat => "not f64",
            NoGradientReason::Excluded => "excluded",
            NoGradientReason::Foreign => "foreign",
        })
    }
}

impl NoGradientReason {
    /// The reason as the refusal of a param of `instance` says it, after the name of the param.
    pub(crate) fn why(self, instance: &str) -> String {
        match self {
            NoGradientReason::Selects => "it only selects (a `match`, an `if`, a generation), and no value moves with it".to_string(),
            NoGradientReason::DiscreteOnly => "it reaches only discrete values that are not real, a `where` or nothing".to_string(),
            NoGradientReason::Structural => "it is structural: another value of it makes the instance again".to_string(),
            NoGradientReason::InitialValue => "an initial value reads it, and the run does not carry the derivative of what it starts from".to_string(),
            NoGradientReason::NotFloat => "it is no `f64`".to_string(),
            NoGradientReason::Excluded => "the request excludes it (`exclude_gradients`)".to_string(),
            NoGradientReason::Foreign => format!("the device of its instance `{instance}` is a foreign library, which declares no derivative with respect to its params"),
        }
    }
}

impl From<Result<(), GradientObstacle>> for GradientAvailability {
    fn from(reach: Result<(), GradientObstacle>) -> GradientAvailability {
        GradientAvailability::None(match reach {
            Ok(()) => return GradientAvailability::Available,
            Err(GradientObstacle::Selects) => NoGradientReason::Selects,
            Err(GradientObstacle::DiscreteOnly) => NoGradientReason::DiscreteOnly,
            Err(GradientObstacle::Structural) => NoGradientReason::Structural,
            Err(GradientObstacle::InitialValue) => NoGradientReason::InitialValue,
            Err(GradientObstacle::NotFloat) => NoGradientReason::NotFloat,
            Err(GradientObstacle::Foreign) => NoGradientReason::Foreign,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run by two params, `Top.a` and `Top.b`.
    struct TwoParams;

    impl TwoParams {
        /// The derivative `value` of the one field of its one record by `param`.
        fn entry(param: &str, value: Result<f64, NoGradient>) -> GradientEntry {
            GradientEntry { stream: "seen".into(), instance: "Top".into(), time: Some(1e-6), point: None, field: "x".into(), param: param.into(), value }
        }

        /// The gradients of `entries`, with a column of the signal `v` by each param.
        fn gradients(entries: Vec<GradientEntry>) -> Gradients {
            Gradients { entries, signal_columns: vec!["d(v)/d(Top.a)".into(), "d(v)/d(Top.b)".into()], signal_params: vec!["Top.a".into(), "Top.b".into()] }
        }

        /// The table whose one row has `a` and `b` in the columns of the two.
        fn table(a: TableCell, b: TableCell) -> Table {
            Table::new(vec!["v".into(), "d(v)/d(Top.a)".into(), "d(v)/d(Top.b)".into()], vec![vec![TableCell::Real(1.0), a, b]].into())
        }
    }

    #[test]
    fn a_param_by_which_nothing_has_a_derivative_is_told_with_its_reason() {
        let touches = || NoGradient::EventAppears { event: "Top.d".into() };
        let code = || TableCell::Text("E0808".into());
        // by `Top.a` nothing is left, by `Top.b` the signal is
        let both = TwoParams::gradients(vec![TwoParams::entry("Top.a", Err(touches())), TwoParams::entry("Top.b", Err(touches()))]);
        assert_eq!(both.lost(&TwoParams::table(code(), TableCell::Real(0.0))), [format!("nothing asked for has a derivative by `Top.a`: {}", touches())]);
        // a run with no record says it of its signals, with the code its cells have
        let signals = TwoParams::gradients(Vec::new());
        assert_eq!(signals.lost(&TwoParams::table(TableCell::Real(2.0), code())), ["nothing asked for has a derivative by `Top.b`: E0808 in the place of every number"]);
        // where there is no value, none is missing
        assert!(signals.lost(&TwoParams::table(TableCell::Absent, TableCell::Absent)).is_empty());
    }
}
