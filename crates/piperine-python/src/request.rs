//! Python keyword overrides to the Rust request: the same keys, values and validation as a
//! `RequestOverrides`, with `time_resolution` as the documented alias of `resolution`. An unknown
//! key or a value of the wrong shape is the host's `P0010`, raised as `RequestError` before any
//! analysis starts.

use std::path::PathBuf;

use piperine_api::{CancelToken, Failure, HostValue, Project, RequestAnalysis, RequestOverrides, RunSpec};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyInt};

use crate::design::NativeCancelToken;
use crate::failure::FailureMap;

/// One value of the numeric `params` map: a real the Rust request holds, or an integer no `f64`
/// holds exactly, which the Rust param-text path reads in its exact decimal form.
enum ParamReading {
    /// A real, as the Rust numeric request holds it.
    Number(f64),
    /// An exact integer, as the text the Rust param-text path reads.
    Text(String),
}

/// What reading a request keeps besides the overrides themselves.
#[derive(Default)]
struct KeywordState {
    /// The exact integers of `params`, as parameter texts.
    exact: Vec<(String, String)>,
    /// Whether `resolution` was given.
    resolution: bool,
    /// Whether its alias `time_resolution` was given.
    alias: bool,
}

/// The keys a Python request may give, in the order the Rust host lists them.
const KEYS: [&str; 48] = [
    "bench", "top", "analysis", "stop", "max_step", "print_step", "sweep", "from", "to", "step", "per_decade", "points", "print", "streams",
    "params", "param_texts", "reltol", "abstol", "vntol", "trtol", "temp", "resolution",
    "time_resolution", "maxrounds", "maxmicro", "max_steps", "ttol", "dt_min", "input", "output", "wrt", "period", "tstab", "nodeset", "simparam",
    "ports", "z0", "fourier", "harmonics", "table_file", "record_file", "sweeps", "mc", "vary", "jobs", "cancel", "gradients", "exclude_gradients",
];

/// The keys `analyze_here` takes: the analysis and what `dc`, `ac` and `noise` read.
const ANALYSIS_KEYS: [&str; 9] = ["analysis", "sweep", "from", "to", "step", "per_decade", "points", "output", "input"];

/// The request a Python keyword mapping describes.
pub(crate) struct KeywordOverrides {
    /// The overrides the keywords name.
    pub(crate) overrides: RequestOverrides,
    /// The token `cancel` names: a host option, which no run key and no flag gives.
    pub(crate) cancel: Option<CancelToken>,
}

impl KeywordOverrides {
    /// Reads `keywords` into the Rust request, refusing an unknown key, a wrong shape or the two
    /// names of the resolution.
    pub(crate) fn read(py: Python<'_>, keywords: &Bound<'_, PyDict>) -> PyResult<KeywordOverrides> {
        let mut request = RequestOverrides::default();
        let mut state = KeywordState::default();
        let mut cancel = None;
        for (key, value) in keywords.iter() {
            let key: String = key.extract().map_err(|_| KeywordOverrides::unknown(py, "<key>"))?;
            if key == "cancel" {
                cancel = Some(KeywordOverrides::token(py, &value)?);
                continue;
            }
            KeywordOverrides::assign(py, &mut request, &mut state, &key, &value)?;
        }
        if !state.exact.is_empty() {
            state.exact.append(&mut request.param_texts);
            request.param_texts = state.exact;
        }
        Ok(KeywordOverrides { overrides: request, cancel })
    }

    /// The request of the run `run` of `project` these keywords make; a refusal is the facade's `RequestError`.
    pub(crate) fn requested(self, py: Python<'_>, project: &Project, run: Option<&str>) -> PyResult<RunSpec> {
        let mut spec = project.request(run, &self.overrides).map_err(|failure| FailureMap::keyword(py, &failure))?;
        spec.options.cancel = self.cancel;
        Ok(spec)
    }

    /// The analysis `analyze_here` runs, of these keywords alone: its name and the keys that analysis reads. Any other key is
    /// `P0010` naming it, since the run it joins keeps its own.
    pub(crate) fn analysis(self, py: Python<'_>) -> PyResult<RequestAnalysis> {
        let spec = RunSpec::from_flags("analyze_here", &self.overrides).map_err(|failure| FailureMap::keyword(py, &failure))?;
        Ok(spec.analysis)
    }

    /// Refuses a key of `keywords` that no analysis at the last instant reads.
    pub(crate) fn analysis_keys(py: Python<'_>, keywords: &Bound<'_, PyDict>) -> PyResult<()> {
        for key in keywords.keys() {
            let key: String = key.extract().map_err(|_| KeywordOverrides::unknown(py, "<key>"))?;
            if !ANALYSIS_KEYS.contains(&key.as_str()) {
                let message = format!("`analyze_here` takes the keys of its analysis ({}), not `{key}`", ANALYSIS_KEYS[1..].join(", "));
                return Err(FailureMap::keyword(py, &Failure::Host { code: "P0010", message }));
            }
        }
        Ok(())
    }

    /// `spec` with these keywords over it; it keeps its own token when they name none.
    pub(crate) fn merged(self, py: Python<'_>, spec: &RunSpec) -> PyResult<RunSpec> {
        let mut merged = spec.merged(&self.overrides).map_err(|failure| FailureMap::keyword(py, &failure))?;
        merged.options.cancel = self.cancel.or_else(|| spec.options.cancel.clone());
        Ok(merged)
    }

    /// The token of a `piperine.CancelToken`.
    fn token(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<CancelToken> {
        let native = value.getattr("_native").map_err(|_| KeywordOverrides::wrong(py, "cancel", "a piperine.CancelToken"))?;
        let held = native.downcast::<NativeCancelToken>().map_err(|_| KeywordOverrides::wrong(py, "cancel", "a piperine.CancelToken"))?;
        let token = held.borrow().token.clone();
        Ok(token)
    }

    /// Stores the keyword `key` into `request` (or `state`), refusing an unknown key or a wrong shape.
    fn assign(py: Python<'_>, request: &mut RequestOverrides, state: &mut KeywordState, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        match key {
            "bench" => request.bench = Some(KeywordOverrides::path(py, key, value)?),
            "top" => request.top = Some(KeywordOverrides::string(py, key, value)?),
            "analysis" => request.analysis = Some(KeywordOverrides::string(py, key, value)?),
            "sweep" => request.sweep = Some(KeywordOverrides::string(py, key, value)?),
            "print" => request.print = KeywordOverrides::strings(py, key, value)?,
            "streams" => request.streams = KeywordOverrides::strings(py, key, value)?,
            "wrt" => request.with_respect_to = KeywordOverrides::strings(py, key, value)?,
            "gradients" => request.gradients = KeywordOverrides::strings(py, key, value)?,
            "exclude_gradients" => request.exclude_gradients = KeywordOverrides::strings(py, key, value)?,
            "input" => request.input = Some(KeywordOverrides::string(py, key, value)?),
            "output" => request.output = Some(KeywordOverrides::string(py, key, value)?),
            "ports" => request.ports = Some(KeywordOverrides::strings(py, key, value)?),
            "z0" => request.z0 = Some(KeywordOverrides::one_or_more(py, key, value)?),
            "params" => {
                let (numbers, texts) = KeywordOverrides::params(py, key, value)?;
                request.params = numbers;
                state.exact.extend(texts);
            }
            "param_texts" => request.param_texts = KeywordOverrides::texts(py, key, value)?,
            "nodeset" => request.nodeset = KeywordOverrides::numbers(py, key, value)?,
            "simparam" => request.simparam = KeywordOverrides::numbers(py, key, value)?,
            "table_file" => request.table_file = Some(KeywordOverrides::path(py, key, value)?),
            "record_file" => request.record_file = Some(KeywordOverrides::path(py, key, value)?),
            "csv" | "records" | "plot" | "raw" | "raw_format" | "all_checks" => return Err(KeywordOverrides::command_line_only(py, key)),
            "resolution" | "time_resolution" => KeywordOverrides::resolution(py, request, state, key, value)?,
            // the batch flags; `optimize` has no flag, so it is a key of a run table and the arguments of `Project.optimize`
            "sweeps" => request.sweeps = KeywordOverrides::strings(py, key, value)?,
            "mc" => request.mc = Some(KeywordOverrides::string(py, key, value)?),
            "vary" => request.vary = KeywordOverrides::strings(py, key, value)?,
            "jobs" => request.jobs = Some(KeywordOverrides::integer(py, key, value)? as usize),
            other => KeywordOverrides::quantity(py, request, other, value)?,
        }
        Ok(())
    }

    /// Stores the real or whole-number keyword `key` (times, tolerances, counts) into `request`.
    fn quantity(py: Python<'_>, request: &mut RequestOverrides, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        match key {
            "stop" => request.stop = Some(KeywordOverrides::number(py, key, value)?),
            "max_step" => request.max_step = Some(KeywordOverrides::number(py, key, value)?),
            "print_step" => request.print_step = Some(KeywordOverrides::number(py, key, value)?),
            "from" => request.from = Some(KeywordOverrides::number(py, key, value)?),
            "to" => request.to = Some(KeywordOverrides::number(py, key, value)?),
            "step" => request.step = Some(KeywordOverrides::number(py, key, value)?),
            "per_decade" => request.per_decade = Some(KeywordOverrides::integer(py, key, value)?),
            "points" => request.points = Some(KeywordOverrides::integer(py, key, value)?),
            "reltol" => request.reltol = Some(KeywordOverrides::number(py, key, value)?),
            "abstol" => request.abstol = Some(KeywordOverrides::number(py, key, value)?),
            "vntol" => request.vntol = Some(KeywordOverrides::number(py, key, value)?),
            "trtol" => request.trtol = Some(KeywordOverrides::number(py, key, value)?),
            "temp" => request.temp = Some(KeywordOverrides::number(py, key, value)?),
            "ttol" => request.ttol = Some(KeywordOverrides::number(py, key, value)?),
            "dt_min" => request.dt_min = Some(KeywordOverrides::number(py, key, value)?),
            "maxrounds" => request.maxrounds = Some(KeywordOverrides::integer(py, key, value)?),
            "maxmicro" => request.maxmicro = Some(KeywordOverrides::integer(py, key, value)?),
            "max_steps" => request.max_steps = Some(KeywordOverrides::integer(py, key, value)?),
            "period" => request.period = Some(KeywordOverrides::number(py, key, value)?),
            "tstab" => request.tstab = Some(KeywordOverrides::number(py, key, value)?),
            "fourier" => request.fourier = Some(KeywordOverrides::number(py, key, value)?),
            "harmonics" => request.harmonics = Some(KeywordOverrides::integer(py, key, value)?),
            other => return Err(KeywordOverrides::unknown(py, other)),
        }
        Ok(())
    }

    /// Stores `resolution` or its alias `time_resolution`, refusing both.
    fn resolution(py: Python<'_>, request: &mut RequestOverrides, state: &mut KeywordState, key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let (own, other) = if key == "resolution" { (&mut state.resolution, state.alias) } else { (&mut state.alias, state.resolution) };
        if other {
            return Err(KeywordOverrides::ambiguous(py));
        }
        *own = true;
        request.resolution = Some(KeywordOverrides::number(py, key, value)?);
        Ok(())
    }

    /// The `RequestError(P0010)` for an unknown request key.
    fn unknown(py: Python<'_>, key: &str) -> PyErr {
        let message = format!("unknown request key `{key}`: the keys are {}", KEYS.join(", "));
        FailureMap::keyword(py, &Failure::Host { code: "P0010", message })
    }

    /// The `RequestError(P0010)` for an output key only the command line has: a Python host writes
    /// its table itself (`Table.to_csv`, `Table.plot`) and reads its own checks (`Session.verdict`).
    fn command_line_only(py: Python<'_>, key: &str) -> PyErr {
        let message = format!("the request key `{key}` belongs to the command line: a Python host writes the table with `Table.to_csv`/`Table.plot` and judges with `Session.verdict`");
        FailureMap::keyword(py, &Failure::Host { code: "P0010", message })
    }

    /// The `RequestError(P0010)` for both names of the session resolution.
    fn ambiguous(py: Python<'_>) -> PyErr {
        FailureMap::keyword(py, &Failure::Host { code: "P0010", message: "`time_resolution` and `resolution` name the same request key: give one".into() })
    }

    /// The `RequestError(P0010)` for a value of the wrong shape.
    fn wrong(py: Python<'_>, key: &str, wanted: &str) -> PyErr {
        FailureMap::keyword(py, &Failure::Host { code: "P0010", message: format!("the request key `{key}` needs {wanted}") })
    }

    /// One string value.
    fn string(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<String> {
        value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a string"))
    }

    /// One path value, from a string or an object the standard library's `os.fspath` accepts.
    fn path(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<PathBuf> {
        value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a path"))
    }

    /// One real value.
    fn number(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<f64> {
        let number = value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a number"))?;
        KeywordOverrides::refuse_rounded(value)?;
        Ok(number)
    }

    /// Raises the `E0802` of an integer no `f64` is, where it is read as one.
    pub(crate) fn refuse_rounded(value: &Bound<'_, PyAny>) -> PyResult<()> {
        if !value.hasattr("__index__")? {
            return Ok(());
        }
        let digits = value.call_method0("__index__")?.str()?.to_string();
        match HostValue::number(&digits) {
            Some(Err(refusal)) => Err(FailureMap::keyword(value.py(), &refusal)),
            _ => Ok(()),
        }
    }

    /// One real value, or a sequence of them.
    fn one_or_more(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<Vec<f64>> {
        if let Ok(one) = value.extract::<f64>() {
            return Ok(vec![one]);
        }
        value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a number or a list of numbers"))
    }

    /// One whole-number value.
    fn integer(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<u32> {
        value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a non-negative whole number"))
    }

    /// A list of strings.
    fn strings(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<Vec<String>> {
        value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a list of strings"))
    }

    /// Ordered name and number entries, from a mapping or a sequence of pairs.
    fn numbers(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<Vec<(String, f64)>> {
        if let Ok(mapping) = value.downcast::<PyDict>() {
            let mut entries = Vec::with_capacity(mapping.len());
            for (name, number) in mapping.iter() {
                let name: String = name.extract().map_err(|_| KeywordOverrides::wrong(py, key, "names as strings"))?;
                let number: f64 = number.extract().map_err(|_| KeywordOverrides::wrong(py, key, "values as numbers"))?;
                entries.push((name, number));
            }
            return Ok(entries);
        }
        value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a mapping or a sequence of name and number pairs"))
    }

    /// Ordered name and value entries, from a mapping or a sequence of pairs. An integer no
    /// `f64` holds exactly is returned as its exact decimal text, for the Rust param-text path;
    /// every other value stays a real of the Rust numeric request.
    fn params(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<(Vec<(String, f64)>, Vec<(String, String)>)> {
        let mut numbers = Vec::new();
        let mut texts = Vec::new();
        if let Ok(mapping) = value.downcast::<PyDict>() {
            for (name, number) in mapping.iter() {
                let name: String = name.extract().map_err(|_| KeywordOverrides::wrong(py, key, "names as strings"))?;
                KeywordOverrides::push_param(py, key, name, &number, &mut numbers, &mut texts)?;
            }
            return Ok((numbers, texts));
        }
        let entries: Vec<(String, Py<PyAny>)> = value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a mapping or a sequence of name and number pairs"))?;
        for (name, number) in entries {
            KeywordOverrides::push_param(py, key, name, number.bind(py), &mut numbers, &mut texts)?;
        }
        Ok((numbers, texts))
    }

    /// Adds one `params` entry to the numeric values or the exact texts.
    fn push_param(
        py: Python<'_>,
        key: &str,
        name: String,
        value: &Bound<'_, PyAny>,
        numbers: &mut Vec<(String, f64)>,
        texts: &mut Vec<(String, String)>,
    ) -> PyResult<()> {
        match KeywordOverrides::param_reading(py, key, value)? {
            ParamReading::Number(number) => numbers.push((name, number)),
            ParamReading::Text(text) => texts.push((name, text)),
        }
        Ok(())
    }

    /// One `params` value: `None` and a `bool` as their text, a real, or an integer whose `f64` rounding is not the integer itself.
    fn param_reading(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<ParamReading> {
        if let Ok(flag) = value.downcast::<PyBool>() {
            // a `bool` is no number: it is the text `true` or `false`, which the Rust param-text path reads by the param's type (as `--param name=true` does)
            return Ok(ParamReading::Text(if flag.is_true() { "true" } else { "false" }.to_string()));
        }
        if value.is_none() {
            // the `none` of an `Option` param, the text its type reads
            return Ok(ParamReading::Text("None".to_string()));
        }
        if value.is_instance_of::<PyInt>() && !value.is_instance_of::<PyBool>() {
            if let Ok(integer) = value.extract::<i128>() {
                let number = integer as f64;
                if number as i128 == integer {
                    return Ok(ParamReading::Number(number));
                }
            }
            let text = value.str().map_err(|_| KeywordOverrides::wrong(py, key, "a whole number"))?.to_string_lossy().into_owned();
            return Ok(ParamReading::Text(text));
        }
        Ok(ParamReading::Number(value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "values as numbers"))?))
    }

    /// Ordered name and text entries, from a mapping or a sequence of pairs.
    fn texts(py: Python<'_>, key: &str, value: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String)>> {
        if let Ok(mapping) = value.downcast::<PyDict>() {
            let mut entries = Vec::with_capacity(mapping.len());
            for (name, text) in mapping.iter() {
                let name: String = name.extract().map_err(|_| KeywordOverrides::wrong(py, key, "names as strings"))?;
                let text: String = text.extract().map_err(|_| KeywordOverrides::wrong(py, key, "values as strings"))?;
                entries.push((name, text));
            }
            return Ok(entries);
        }
        value.extract().map_err(|_| KeywordOverrides::wrong(py, key, "a mapping or a sequence of name and text pairs"))
    }
}
