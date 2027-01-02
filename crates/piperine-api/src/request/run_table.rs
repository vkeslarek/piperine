//! The run table of a manifest: its `[run.<name>]` tables read, key by key, into the keys of a run.

use std::path::PathBuf;

use piperine_language::msl::{Diagnostic, Span};
use toml::Spanned;
use toml::de::{DeString, DeTable, DeValue};

use super::{Keys, RUN_KEYS, RunSpec, RequestSource};
use crate::failure::Failure;
use crate::host_value::HostValue;

pub(super) type Key<'i> = Spanned<DeString<'i>>;
pub(super) type Value<'i> = Spanned<DeValue<'i>>;

impl RequestSource {
    /// A `P0010` at `at` in this manifest.
    pub(super) fn fault(&self, at: Option<Span>, message: String, label: &str) -> Failure {
        RequestSource::fault_in(Some(self), at, message, label)
    }

    /// A `P0010` at `at` in `source`, or with no span when there is no manifest or no span.
    pub(super) fn fault_in(source: Option<&RequestSource>, at: Option<Span>, message: String, label: &str) -> Failure {
        match (source, at) {
            (Some(s), Some(span)) => {
                Failure::Request { diagnostic: Diagnostic::new("P0010", message, span, label), file: s.file.clone(), text: s.text.clone() }
            }
            _ => Failure::Host { code: "P0010", message },
        }
    }

    /// One `[run.<name>]`: its keys typed, then the rules of its analysis.
    pub(super) fn run(&self, name: &Key<'_>, value: &Value<'_>) -> Result<RunSpec, Vec<Failure>> {
        let name_at = Keys::span(name.span());
        let text = name.get_ref().to_string();
        if !Keys::is_identifier(&text) {
            let message = format!("`{text}` is not a run name: a run is named by an identifier");
            return Err(vec![self.fault(Some(name_at), message, "not an identifier")]);
        }
        let Some(table) = value.get_ref().as_table() else {
            return Err(vec![self.fault(Some(Keys::span_of(value)), format!("run `{text}` must be a table"), "expected a table")]);
        };
        let mut keys = Keys { name_at: Some(name_at), ..Keys::default() };
        let mut faults = Vec::new();
        for (key, value) in Keys::entries(table) {
            if let Err(f) = self.key(&mut keys, key, value) {
                faults.push(f);
            }
        }
        if !faults.is_empty() {
            return Err(faults);
        }
        keys.spec(text, Some(self.clone())).map_err(|f| vec![f])
    }

    /// Types one key of a run into `keys`.
    fn key(&self, keys: &mut Keys, key: &Key<'_>, value: &Value<'_>) -> Result<(), Failure> {
        let name = key.get_ref().as_ref();
        let whole = Span::new(key.span().start, value.span().end);
        let at = Some(Keys::span_of(value));
        let wrong = |wants: &str| {
            let message = format!("`{name}` must be {wants}, found {}", value.get_ref().type_str());
            self.fault(Some(whole), message, &format!("expected {wants}"))
        };
        let v = value.get_ref();
        let text = || v.as_str().map(str::to_string).ok_or_else(|| wrong("a string"));
        let path = || v.as_str().map(PathBuf::from).ok_or_else(|| wrong("a string"));
        let flag = || v.as_bool().ok_or_else(|| wrong("a boolean"));
        let real = || {
            Keys::refuse_rounded(v)?;
            Keys::number(v).ok_or_else(|| wrong("a number"))
        };
        let count = || Keys::i64_of(v).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| wrong("a whole number"));
        let strings = || {
            let array = v.as_array().ok_or_else(|| wrong("an array of strings"))?;
            array.iter().map(|e| e.get_ref().as_str().map(str::to_string)).collect::<Option<Vec<_>>>().ok_or_else(|| wrong("an array of strings"))
        };
        let values = &mut keys.values;
        match name {
            "bench" => values.bench = Some(path()?),
            "top" => values.top = Some(text()?),
            "analysis" => values.analysis = Some(text()?),
            "stop" => values.stop = Some(real()?),
            "max_step" => values.max_step = Some(real()?),
            "print_step" => values.print_step = Some(real()?),
            "sweep" => values.sweep = Some(text()?),
            "from" => values.from = Some(real()?),
            "to" => values.to = Some(real()?),
            "step" => values.step = Some(real()?),
            "per_decade" => values.per_decade = Some(count()?),
            "points" => values.points = Some(count()?),
            "print" => values.print = strings()?,
            "streams" => values.streams = strings()?,
            "params" => values.params.extend(self.numbers(v, "a table of param paths and numbers", &wrong)?.into_iter().map(|(path, number)| (path, HostValue::Real(number)))),
            "csv" => values.csv = Some(path()?),
            "records" => values.records = Some(path()?),
            "plot" => values.plot = Some(path()?),
            "raw" => values.raw = Some(path()?),
            "raw_format" => values.raw_format = Some(text()?),
            "all_checks" => values.all_checks = Some(flag()?),
            "reltol" => values.reltol = Some(real()?),
            "abstol" => values.abstol = Some(real()?),
            "vntol" => values.vntol = Some(real()?),
            "trtol" => values.trtol = Some(real()?),
            "temp" => values.temp = Some(real()?),
            "resolution" => values.resolution = Some(real()?),
            "maxrounds" => values.maxrounds = Some(count()?),
            "maxmicro" => values.maxmicro = Some(count()?),
            "max_steps" => values.max_steps = Some(count()?),
            "threads" => values.threads = Some(count()?),
            "ttol" => values.ttol = Some(real()?),
            "dt_min" => values.dt_min = Some(real()?),
            "fast" => values.fast = Some(flag()?),
            "fast_step" => values.fast_step = Some(real()?),
            "input" => values.input = Some(text()?),
            "output" => values.output = Some(text()?),
            "wrt" => values.with_respect_to = strings()?,
            "period" => values.period = Some(real()?),
            "tstab" => values.tstab = Some(real()?),
            "ports" => values.ports = Some(strings()?),
            "z0" => values.z0 = Some(Keys::numbers_of(v).ok_or_else(|| wrong("a number or an array of numbers"))?),
            "gradients" => values.gradients = strings()?,
            "exclude_gradients" => values.exclude_gradients = strings()?,
            "fourier" => values.fourier = Some(real()?),
            "harmonics" => values.harmonics = Some(count()?),
            "nodeset" => values.nodeset.extend(self.numbers(v, "a table of node paths and numbers", &wrong)?),
            "simparam" => values.simparam.extend(self.simparam_table(v, &wrong)?),
            "sweeps" | "mc" | "vary" | "optimize" | "jobs" => keys.batch.read(self, key, value)?,
            _ => return Err(self.unknown_key(key)),
        }
        keys.given.extend(RUN_KEYS.iter().find(|known| **known == name).map(|known| (*known, at)));
        Ok(())
    }

    /// The fault of a key no run takes.
    fn unknown_key(&self, key: &Key<'_>) -> Failure {
        let message = format!("unknown key `{}` in a run: a run takes {}", key.get_ref(), RUN_KEYS.join(", "));
        self.fault(Some(Keys::span(key.span())), message, "not a key of a run")
    }

    /// The `path = number` entries of the table `v`; a fault named by `wants` when it is no such table.
    fn numbers(&self, v: &DeValue<'_>, wants: &str, wrong: &dyn Fn(&str) -> Failure) -> Result<Vec<(String, f64)>, Failure> {
        let table = v.as_table().ok_or_else(|| wrong(wants))?;
        table.iter().try_for_each(|(_, number)| Keys::refuse_rounded(number.get_ref()))?;
        Keys::entries(table).into_iter().map(|(path, n)| Keys::number(n.get_ref()).map(|n| (path.get_ref().to_string(), n)).ok_or_else(|| wrong(wants))).collect()
    }

    /// The `name = number` entries of the `simparam` table `v`; a fault at the first entry that is no number.
    fn simparam_table(&self, v: &DeValue<'_>, wrong: &dyn Fn(&str) -> Failure) -> Result<Vec<(String, f64)>, Failure> {
        let table = v.as_table().ok_or_else(|| wrong("a table of names and numbers"))?;
        let mut entries = Vec::new();
        for (entry, n) in Keys::entries(table) {
            let Some(number) = Keys::number(n.get_ref()) else {
                let message = format!("`simparam` entry `{}` must be a number, found {}", entry.get_ref(), n.get_ref().type_str());
                return Err(self.fault(Some(Keys::span(entry.span())), message, "not a number"));
            };
            entries.push((entry.get_ref().to_string(), number));
        }
        Ok(entries)
    }
}

impl Keys {
    /// The entries of a table in source order (the table itself keeps them sorted by key).
    pub(super) fn entries<'a, 'i>(table: &'a DeTable<'i>) -> Vec<(&'a Key<'i>, &'a Value<'i>)> {
        let mut all: Vec<_> = table.iter().collect();
        all.sort_by_key(|(k, _)| k.span().start);
        all
    }

    /// The span of a byte range.
    pub(super) fn span(range: std::ops::Range<usize>) -> Span {
        Span::new(range.start, range.end)
    }

    /// The span of a spanned value.
    pub(super) fn span_of(value: &Value<'_>) -> Span {
        Keys::span(value.span())
    }

    /// A TOML integer or float as `f64`.
    pub(super) fn number(v: &DeValue<'_>) -> Option<f64> {
        if let Some(f) = v.as_float() {
            return f.as_str().replace('_', "").parse::<f64>().ok();
        }
        Keys::i64_of(v).map(|n| n as f64)
    }

    /// `E0802` for a TOML integer no `f64` is, in a key that is read as one.
    fn refuse_rounded(v: &DeValue<'_>) -> Result<(), Failure> {
        let rounded = Keys::i64_of(v).and_then(|whole| HostValue::number(&whole.to_string()));
        rounded.transpose().map(drop)
    }

    /// One number, or an array of them.
    fn numbers_of(v: &DeValue<'_>) -> Option<Vec<f64>> {
        match v.as_array() {
            Some(array) => array.iter().map(|entry| Keys::number(entry.get_ref())).collect(),
            None => Keys::number(v).map(|number| vec![number]),
        }
    }

    /// A TOML integer, in any of its radixes.
    pub(super) fn i64_of(v: &DeValue<'_>) -> Option<i64> {
        let i = v.as_integer()?;
        let digits = i.as_str().replace('_', "");
        i64::from_str_radix(&digits, i.radix()).ok()
    }

    /// `[A-Za-z_][A-Za-z0-9_]*`.
    pub(super) fn is_identifier(text: &str) -> bool {
        let mut chars = text.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    }
}
