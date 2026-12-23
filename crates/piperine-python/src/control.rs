//! The arguments and the answers of a run in pieces, between their Python spelling and the Rust types: a value a host gives,
//! the time an action takes effect, what a run waits for, where a call ended and where the session is.

use piperine_api::{At, CrossDirection, HostValue, SessionState, Stop, StopReason, Wait};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyString};

use crate::record::NativeRecord;

/// The Python form of one wait: its kind, the path, stream or probe it names, the value of `equals`, the time or the level,
/// and the direction of a crossing.
type WaitArguments<'py> = (String, String, Bound<'py, PyAny>, f64, String);

/// A `Stop` as the facade reads it: time, microstep, reason, the wait's index and the record.
pub(crate) type StopSections = (f64, u32, &'static str, Option<usize>, Option<Py<NativeRecord>>);

/// A `SessionState` as the facade reads it: its name and, when it has one, its instant.
pub(crate) type StateSections = (&'static str, Option<(f64, u32)>);

/// What a `str` given for a value is in Rust.
#[derive(Clone, Copy)]
pub(crate) enum TextValue {
    /// A four-state pattern, as `drive` takes it.
    Pattern,
    /// A text the type of what is written reads.
    Text,
}

/// The reader of the Python arguments of a run in pieces.
pub(crate) struct ControlArguments;

impl ControlArguments {
    /// The `HostValue` a Python value spells: a bool, an integer, a real or a `str`, which is `text`. A NumPy scalar is the
    /// Python scalar it is, so a cell read from a table is a value. `call` names the method in a refusal.
    pub(crate) fn value(value: &Bound<'_, PyAny>, text: TextValue, call: &str) -> PyResult<HostValue> {
        let refused = || PyTypeError::new_err(format!("{call}() takes a bool, an integer, a real or a str"));
        let numpy_bool = value.get_type().name().is_ok_and(|name| name == "bool_" || name == "bool");
        if value.is_instance_of::<PyBool>() || numpy_bool {
            return value.is_truthy().map(HostValue::Bool);
        }
        if value.is_instance_of::<PyString>() {
            let given: String = value.extract()?;
            return Ok(match text {
                TextValue::Pattern => HostValue::Pattern(given),
                TextValue::Text => HostValue::Text(given),
            });
        }
        if value.hasattr("__index__")? {
            let index = value.call_method0("__index__")?;
            let integer = index.extract().map_err(|_| PyTypeError::new_err(format!("{call}() takes an integer of at most 128 bits")))?;
            return Ok(HostValue::Integer(integer));
        }
        if value.hasattr("__float__")? {
            return value.extract().map(HostValue::Real);
        }
        Err(refused())
    }

    /// The `At` of the facade's `"start"`, `"now"` or a number of seconds.
    pub(crate) fn at(at: &Bound<'_, PyAny>) -> PyResult<At> {
        if at.is_instance_of::<PyString>() {
            return match at.extract::<String>()?.as_str() {
                "start" => Ok(At::Start),
                "now" => Ok(At::Now),
                other => Err(PyValueError::new_err(format!("`{other}` is no time"))),
            };
        }
        at.extract().map(At::Time)
    }

    /// The waits of `run_until`, in the order given.
    pub(crate) fn waits(waits: &Bound<'_, PyAny>) -> PyResult<Vec<Wait>> {
        waits.extract::<Vec<WaitArguments<'_>>>()?.into_iter().map(ControlArguments::wait).collect()
    }

    /// One wait.
    fn wait((kind, name, value, number, direction): WaitArguments<'_>) -> PyResult<Wait> {
        Ok(match kind.as_str() {
            "change" => Wait::Change(name),
            "rise" => Wait::Rise(name),
            "fall" => Wait::Fall(name),
            "equals" => Wait::Equals(name, ControlArguments::value(&value, TextValue::Text, "Wait.equals")?),
            "record" => Wait::Record(name),
            "time" => Wait::Time(number),
            "cross" => Wait::Cross { probe: name, level: number, direction: ControlArguments::direction(&direction)? },
            other => return Err(PyValueError::new_err(format!("`{other}` is no kind of wait"))),
        })
    }

    /// The direction of a crossing.
    fn direction(direction: &str) -> PyResult<CrossDirection> {
        match direction {
            "rising" => Ok(CrossDirection::Rising),
            "falling" => Ok(CrossDirection::Falling),
            "either" => Ok(CrossDirection::Either),
            other => Err(PyValueError::new_err(format!("`{other}` is no direction: `rising`, `falling` or `either`"))),
        }
    }
}

/// The answers of a run in pieces as the facade reads them.
pub(crate) struct ControlSections;

impl ControlSections {
    /// Where a `run_until` ended and why.
    pub(crate) fn stop(py: Python<'_>, stop: Stop) -> PyResult<StopSections> {
        let (reason, index, record) = match stop.reason {
            StopReason::Wait { index, record } => ("wait", Some(index), record),
            StopReason::StopTime => ("stop", None, None),
            StopReason::Finished { record } => ("finish", None, Some(record)),
            StopReason::Cancelled => ("cancelled", None, None),
        };
        let record = record.map(|record| Py::new(py, NativeRecord { record })).transpose()?;
        Ok((stop.at.time, stop.at.microstep, reason, index, record))
    }

    /// Where the session is.
    pub(crate) fn state(state: SessionState) -> StateSections {
        match state {
            SessionState::Ready => ("ready", None),
            SessionState::Suspended(at) => ("suspended", Some((at.time, at.microstep))),
            SessionState::Finished(at) => ("finished", Some((at.time, at.microstep))),
            SessionState::Failed => ("failed", None),
        }
    }
}
