//! The batch keys of a run table (`sweeps`, `mc`, `vary`, `optimize`, `jobs`) and the batch flags (`--sweeps`, `--mc`, `--vary`,
//! `--jobs`), typed into what a batch is asked with. A flag replaces its key, but `--mc` sets the entries it names
//! and keeps the table's others. Every fault is a `P0010` at the key or naming the
//! flag that has it, saying what that one accepts.

use piperine_language::msl::Span;
use toml::de::{DeTable, DeValue};

use super::run_table::{Key, Value};
use super::{Keys, RequestGiven, RequestSource, RunSpec};
use crate::batch::{Combine, Distribution, DrawScope, Method, MonteCarlo, Objective, Optimize, Spread, Sweep, SweepAxis, Vary};
use crate::failure::Failure;
use crate::host_value::HostValue;

/// The keys of one axis of `sweeps`.
const AXIS_KEYS: [&str; 7] = ["param", "from", "to", "step", "values", "points", "scale"];

/// The three shapes an axis of `sweeps` has.
const AXIS_SHAPES: &str =
    "an axis takes `param` and one of (`from`, `to`, `step`), `values`, or (`from`, `to`, `points`, `scale = \"log\"`)";

/// The keys of one entry of `vary`.
const VARY_KEYS: [&str; 7] = ["param", "dist", "rel", "sigma", "lo", "hi", "per"];

/// What the number of draws is.
const DRAWS_WANTED: &str = "`mc` takes the number of draws, at least 1";

/// The keys of the `mc` table.
const DRAW_KEYS: [&str; 3] = ["draws", "seed", "constraints"];

/// The keys of the `--mc` flag: `constraints` is a list, which only the table writes.
const DRAW_FLAG_KEYS: [&str; 2] = ["draws", "seed"];

/// What `--sweeps` accepts.
const SWEEP_FLAG_SHAPES: &str = "it takes `<path>=<from>:<to>:<step>` or `<path>=<v1>,<v2>,..`";

/// What `--vary` accepts.
const VARY_FLAG_SHAPE: &str = "it takes `<param>=<dist>,<key>=<value>,..`, the keys `rel`, `sigma`, `lo`, `hi` and `per`";

/// The keys of the `optimize` table.
const OPTIMIZE_KEYS: [&str; 7] = ["vary", "objectives", "constraints", "combine", "method", "objective", "max_iterations"];

/// The batch keys a run table wrote, typed, each with where it wrote it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct BatchKeys {
    sweeps: Option<RequestGiven<Vec<SweepAxis>>>,
    mc: Option<RequestGiven<BatchDraws>>,
    vary: Option<RequestGiven<Vec<Vary>>>,
    optimize: Option<RequestGiven<Optimize>>,
    jobs: Option<RequestGiven<usize>>,
}

/// The `mc` table: a Monte Carlo run without the params it draws, which `vary` names.
#[derive(Debug, Clone, PartialEq)]
struct BatchDraws {
    draws: u32,
    seed: u64,
    constraints: Vec<String>,
}

/// What a request asks of batches.
pub(super) struct BatchRequest {
    /// The sweep, when the request has one.
    pub(super) sweep: Option<Sweep>,
    /// The Monte Carlo run, when the request has one.
    pub(super) monte_carlo: Option<MonteCarlo>,
    /// The optimization, when the request has one.
    pub(super) optimize: Option<Optimize>,
    /// How many points run at once, when the request says.
    pub(super) jobs: Option<usize>,
}

/// The value of one field of a batch table.
enum EntryValue {
    /// A number; `whole` when it was written as a whole number.
    Number { real: f64, whole: Option<i128> },
    /// A text.
    Text(String),
    /// A flag.
    Flag(bool),
    /// An array.
    List(Vec<EntryValue>),
    /// A value of a kind no batch key takes, by the name of its type.
    Other(&'static str),
}

impl EntryValue {
    /// The value a run table wrote.
    fn of(value: &DeValue<'_>) -> EntryValue {
        if let Some(text) = value.as_str() {
            EntryValue::Text(text.to_string())
        } else if let Some(flag) = value.as_bool() {
            EntryValue::Flag(flag)
        } else if let Some(array) = value.as_array() {
            EntryValue::List(array.iter().map(|element| EntryValue::of(element.get_ref())).collect())
        } else {
            match Keys::number(value) {
                Some(real) => EntryValue::Number { real, whole: Keys::i64_of(value).map(i128::from) },
                None => EntryValue::Other(value.type_str()),
            }
        }
    }

    /// The value a flag wrote as `text`: a number where it reads as a finite one, else the text.
    fn flagged(text: &str) -> EntryValue {
        if let Ok(whole) = text.parse::<i128>() {
            return EntryValue::Number { real: whole as f64, whole: Some(whole) };
        }
        match text.parse::<f64>() {
            Ok(real) if real.is_finite() => EntryValue::Number { real, whole: None },
            _ => EntryValue::Text(text.to_string()),
        }
    }

    /// The value the flag of an axis wrote as `text`: a number is a real, `true` and `false` are flags, anything else is the
    /// text the param's type reads. So is a whole number no `f64` is: its digits are the value.
    fn flagged_value(text: &str) -> HostValue {
        match (text.parse::<f64>(), text.parse::<bool>()) {
            (Ok(real), _) if !HostValue::holds_digits(text, real) => HostValue::Text(text.to_string()),
            (Ok(real), _) if real.is_finite() => HostValue::Real(real),
            (_, Ok(flag)) => HostValue::Bool(flag),
            _ => HostValue::Text(text.to_string()),
        }
    }

    /// The value as a fault shows it.
    fn shown(&self) -> String {
        match self {
            EntryValue::Number { whole: Some(whole), .. } => whole.to_string(),
            EntryValue::Number { real, .. } => format!("{real:?}"),
            EntryValue::Text(text) => format!("\"{text}\""),
            EntryValue::Flag(flag) => flag.to_string(),
            EntryValue::List(_) => "an array".to_string(),
            EntryValue::Other(kind) => format!("a {kind}"),
        }
    }

    /// The value of an axis of `values`; `None` for an array or a value of no kind a param reads.
    fn host_value(&self) -> Option<HostValue> {
        match self {
            EntryValue::Number { whole: Some(whole), .. } => Some(HostValue::Integer(*whole)),
            EntryValue::Number { real, .. } => Some(HostValue::Real(*real)),
            EntryValue::Text(text) => Some(HostValue::Text(text.clone())),
            EntryValue::Flag(flag) => Some(HostValue::Bool(*flag)),
            EntryValue::List(_) | EntryValue::Other(_) => None,
        }
    }
}

/// One `name = value` of a batch table.
struct EntryField {
    name: String,
    value: EntryValue,
    at: Option<Span>,
}

/// One table of a batch key: an `mc`, an `optimize`, or one entry of `sweeps` or `vary`.
struct BatchEntry<'a> {
    /// The manifest a fault points into.
    source: Option<&'a RequestSource>,
    /// The key, as a fault names it.
    what: &'static str,
    /// Where the whole entry was written.
    at: Option<Span>,
    fields: Vec<EntryField>,
}

impl<'a> BatchEntry<'a> {
    /// The entry a run table wrote as `table`.
    fn written(source: &'a RequestSource, what: &'static str, at: Span, table: &DeTable<'_>) -> BatchEntry<'a> {
        let fields = Keys::entries(table)
            .into_iter()
            .map(|(key, value)| EntryField {
                name: key.get_ref().to_string(),
                value: EntryValue::of(value.get_ref()),
                at: Some(BatchKeys::whole(key, value)),
            })
            .collect();
        BatchEntry { source: Some(source), what, at: Some(at), fields }
    }

    /// An entry of the flag `what`, with no field yet.
    fn flag(what: &'static str) -> BatchEntry<'static> {
        BatchEntry { source: None, what, at: None, fields: Vec::new() }
    }

    /// Adds the `key=value` texts `pairs` of a flag; `shape` says what the flag accepts.
    fn pairs<'t>(&mut self, pairs: impl Iterator<Item = &'t str>, shape: &str) -> Result<(), Failure> {
        for pair in pairs {
            let Some((name, value)) = pair.split_once('=') else {
                return Err(self.fault(None, format!("`{pair}` is not `<key>=<value>`: {shape}")));
            };
            self.fields.push(EntryField { name: name.to_string(), value: EntryValue::flagged(value), at: None });
        }
        Ok(())
    }

    /// The axis one `--sweeps` writes.
    fn axis_flag(text: &str) -> Result<SweepAxis, Failure> {
        let entry = BatchEntry::flag("`--sweeps`");
        let wrong = || entry.fault(None, format!("`{text}` is not an axis: {SWEEP_FLAG_SHAPES}"));
        let (param, rest) = text.split_once('=').filter(|(param, _)| !param.is_empty()).ok_or_else(wrong)?;
        if rest.contains(':') {
            let read = |number| HostValue::number(number).transpose().map(|number| number.filter(|n| n.is_finite()));
            let numbers: Option<Vec<f64>> = rest.split(':').map(read).collect::<Result<Vec<_>, _>>()?.into_iter().collect();
            return match numbers.as_deref() {
                Some(&[from, to, step]) => Ok(SweepAxis::Linear { param: param.to_string(), from, to, step }),
                _ => Err(wrong()),
            };
        }
        let values = rest
            .split(',')
            .map(|value| if value.is_empty() { Err(wrong()) } else { Ok(EntryValue::flagged_value(value)) })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SweepAxis::Values { param: param.to_string(), values })
    }

    /// The entries the `--mc` flag names.
    fn draws_flag(text: &str) -> Result<(Option<u32>, Option<u64>), Failure> {
        let mut entry = BatchEntry::flag("`--mc`");
        entry.pairs(text.split(','), "it takes `draws=<n>,seed=<s>`")?;
        entry.named_draws(&DRAW_FLAG_KEYS)
    }

    /// The entry of `vary` one `--vary` writes.
    fn vary_flag(text: &str) -> Result<Vary, Failure> {
        let mut entry = BatchEntry::flag("`--vary`");
        let split = text.split_once('=').map(|(param, rest)| {
            let mut parts = rest.split(',');
            (param, parts.next().unwrap_or_default(), parts)
        });
        let Some((param, dist, rest)) = split.filter(|(_, dist, _)| !dist.contains('=')) else {
            return Err(entry.fault(None, format!("`{text}` names no distribution: {VARY_FLAG_SHAPE}")));
        };
        for (name, value) in [("param", param), ("dist", dist)] {
            entry.fields.push(EntryField { name: name.to_string(), value: EntryValue::Text(value.to_string()), at: None });
        }
        entry.pairs(rest, VARY_FLAG_SHAPE)?;
        entry.vary()
    }

    /// A `P0010` naming this entry's key, at `at` or else at the entry.
    fn fault(&self, at: Option<Span>, message: String) -> Failure {
        RequestSource::fault_in(self.source, at.or(self.at), format!("{}: {message}", self.what), "a batch key")
    }

    /// Refuses a field that is not of `accepted`, and a field given twice.
    fn only(&self, accepted: &[&str]) -> Result<(), Failure> {
        for (index, field) in self.fields.iter().enumerate() {
            let listed = accepted.iter().map(|key| format!("`{key}`")).collect::<Vec<_>>().join(", ");
            if !accepted.contains(&field.name.as_str()) {
                return Err(self.fault(field.at, format!("unknown key `{}`: it takes {listed}", field.name)));
            }
            if self.fields[..index].iter().any(|earlier| earlier.name == field.name) {
                return Err(self.fault(field.at, format!("`{}` is given twice", field.name)));
            }
        }
        Ok(())
    }

    /// The field `name`, if given.
    fn field(&self, name: &str) -> Option<&EntryField> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// The fault of the field `field`, which is not what `wants` says.
    fn wrong(&self, field: &EntryField, wants: &str) -> Failure {
        self.fault(field.at, format!("`{}` must be {wants}, found {}", field.name, field.value.shown()))
    }

    /// The fault of the field `name`, which the entry needs and does not have.
    fn missing(&self, name: &str, wants: &str) -> Failure {
        self.fault(None, format!("`{name}` is needed: {wants}"))
    }

    /// The text of `name`, if given.
    fn text(&self, name: &str) -> Result<Option<&str>, Failure> {
        match self.field(name) {
            None => Ok(None),
            Some(EntryField { value: EntryValue::Text(text), .. }) => Ok(Some(text)),
            Some(field) => Err(self.wrong(field, "a string")),
        }
    }

    /// The finite number of `name`, if given.
    fn real(&self, name: &str) -> Result<Option<f64>, Failure> {
        match self.field(name) {
            None => Ok(None),
            Some(EntryField { value: EntryValue::Number { whole: Some(whole), .. }, .. }) => HostValue::number(&whole.to_string()).transpose(),
            Some(EntryField { value: EntryValue::Number { real, .. }, .. }) if real.is_finite() => Ok(Some(*real)),
            Some(field) => Err(self.wrong(field, "a finite number")),
        }
    }

    /// The whole number of `name`, from `least` to `most`, if given.
    fn whole(&self, name: &str, least: i128, most: i128) -> Result<Option<i128>, Failure> {
        match self.field(name) {
            None => Ok(None),
            Some(EntryField { value: EntryValue::Number { whole: Some(whole), .. }, .. }) if (least..=most).contains(whole) => {
                Ok(Some(*whole))
            }
            Some(field) => Err(self.wrong(field, &format!("a whole number from {least} to {most}"))),
        }
    }

    /// The strings of `name`; none when it is not given.
    fn strings(&self, name: &str) -> Result<Vec<String>, Failure> {
        let Some(field) = self.field(name) else { return Ok(Vec::new()) };
        let EntryValue::List(values) = &field.value else { return Err(self.wrong(field, "an array of strings")) };
        values
            .iter()
            .map(|value| match value {
                EntryValue::Text(text) => Ok(text.clone()),
                _ => Err(self.wrong(field, "an array of strings")),
            })
            .collect()
    }

    /// The choice the text of `name` makes among `choices`; the first when `name` is not given.
    fn choice<T: Copy>(&self, name: &str, choices: &[(&str, T)]) -> Result<T, Failure> {
        let text = self.text(name)?;
        let chosen = match text {
            None => choices.first(),
            Some(text) => choices.iter().find(|(word, _)| *word == text),
        };
        chosen.map(|(_, choice)| *choice).ok_or_else(|| {
            let listed = choices.iter().map(|(word, _)| format!("\"{word}\"")).collect::<Vec<_>>().join(" or ");
            let found = text.unwrap_or_default();
            self.fault(self.field(name).and_then(|field| field.at), format!("`{name}` must be {listed}, found \"{found}\""))
        })
    }

    /// The `param` of an entry of `sweeps` or `vary`.
    fn param(&self) -> Result<String, Failure> {
        match self.text("param")? {
            Some(param) if !param.is_empty() => Ok(param.to_string()),
            _ => Err(self.missing("param", "the path of the param")),
        }
    }

    /// One axis of `sweeps`. Its values, and what they may be, are the sweep's own to check.
    fn axis(&self) -> Result<SweepAxis, Failure> {
        self.only(&AXIS_KEYS)?;
        let param = self.param()?;
        let given = |name: &str| self.field(name).is_some();
        if let Some(field) = self.field("values") {
            if let Some(other) = ["from", "to", "step", "points", "scale"].into_iter().find(|name| given(name)) {
                return Err(self.fault(self.field(other).and_then(|f| f.at), format!("`{other}` beside `values`: {AXIS_SHAPES}")));
            }
            let EntryValue::List(listed) = &field.value else { return Err(self.wrong(field, "an array")) };
            let values = listed
                .iter()
                .map(|value| value.host_value().ok_or_else(|| self.wrong(field, "an array of numbers, booleans and strings")))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(SweepAxis::Values { param, values });
        }
        let bound = |name: &str| -> Result<f64, Failure> { self.real(name)?.ok_or_else(|| self.missing(name, AXIS_SHAPES)) };
        if given("points") || given("scale") {
            if let Some(step) = self.field("step") {
                return Err(self.fault(step.at, format!("`step` beside `points`: {AXIS_SHAPES}")));
            }
            if self.text("scale")? != Some("log") {
                return Err(self.fault(self.field("scale").and_then(|f| f.at), format!("`scale` must be \"log\": {AXIS_SHAPES}")));
            }
            let points = self.whole("points", 0, i128::from(u32::MAX))?.ok_or_else(|| self.missing("points", AXIS_SHAPES))?;
            let points = u32::try_from(points).map_err(|_| self.missing("points", AXIS_SHAPES))?;
            return Ok(SweepAxis::Log { param, from: bound("from")?, to: bound("to")?, points });
        }
        Ok(SweepAxis::Linear { param, from: bound("from")?, to: bound("to")?, step: bound("step")? })
    }

    /// The `draws` and the `seed` an `mc` table or flag names, its keys being of `accepted`.
    fn named_draws(&self, accepted: &[&str]) -> Result<(Option<u32>, Option<u64>), Failure> {
        self.only(accepted)?;
        let draws = self.whole("draws", 1, i128::from(u32::MAX))?.and_then(|draws| u32::try_from(draws).ok());
        let seed = self.whole("seed", 0, i128::from(u64::MAX))?.and_then(|seed| u64::try_from(seed).ok());
        Ok((draws, seed))
    }

    /// The `mc` table, which has its number of draws.
    fn draws(&self) -> Result<BatchDraws, Failure> {
        let (draws, seed) = self.named_draws(&DRAW_KEYS)?;
        let draws = draws.ok_or_else(|| self.missing("draws", DRAWS_WANTED))?;
        Ok(BatchDraws { draws, seed: seed.unwrap_or(MonteCarlo::DEFAULT_SEED), constraints: self.strings("constraints")? })
    }

    /// One entry of `vary`.
    fn vary(&self) -> Result<Vary, Failure> {
        self.only(&VARY_KEYS)?;
        let param = self.param()?;
        if self.text("dist")?.is_none() {
            return Err(self.missing("dist", "\"normal\" or \"uniform\""));
        }
        let uniform = self.choice("dist", &[("normal", false), ("uniform", true)])?;
        if let Some(per) = self.field("per")
            && !param.contains("::")
        {
            return Err(self.fault(per.at, format!("`per` is read only with `Module::param`, and `{param}` is one param")));
        }
        let per = self.choice("per", &[("instance", DrawScope::Instance), ("global", DrawScope::Global)])?;
        Ok(Vary { distribution: self.distribution(uniform)?, param, per })
    }

    /// The distribution of an entry of `vary`, uniform or normal.
    fn distribution(&self, uniform: bool) -> Result<Distribution, Failure> {
        let (rel, sigma, lo, hi) = (self.real("rel")?, self.real("sigma")?, self.real("lo")?, self.real("hi")?);
        for (name, spread) in [("rel", rel), ("sigma", sigma)] {
            if let (Some(field), Some(spread)) = (self.field(name), spread)
                && spread < 0.0
            {
                return Err(self.wrong(field, "at least 0"));
            }
        }
        let shapes = if uniform {
            "a `uniform` entry takes one of `rel`, `sigma`, or `lo` with `hi`"
        } else {
            "a `normal` entry takes one of `rel` or `sigma`"
        };
        match (rel, sigma, lo, hi) {
            (Some(rel), None, None, None) if uniform => Ok(Distribution::UniformAround { spread: Spread::Relative(rel) }),
            (None, Some(sigma), None, None) if uniform => Ok(Distribution::UniformAround { spread: Spread::Absolute(sigma) }),
            (Some(rel), None, None, None) => Ok(Distribution::Normal { spread: Spread::Relative(rel) }),
            (None, Some(sigma), None, None) => Ok(Distribution::Normal { spread: Spread::Absolute(sigma) }),
            (None, None, Some(lo), Some(hi)) if uniform => {
                if lo > hi {
                    let at = self.field("hi").and_then(|field| field.at);
                    return Err(self.fault(at, format!("`lo` ({lo}) is greater than `hi` ({hi})")));
                }
                Ok(Distribution::Uniform { lo, hi })
            }
            _ => Err(self.fault(None, shapes.to_string())),
        }
    }

    /// The `optimize` table. What it names, and that it names something, is the search's own to check.
    fn optimize(&self) -> Result<Optimize, Failure> {
        self.only(&OPTIMIZE_KEYS)?;
        let vary = self.strings("vary")?;
        let max_iterations = match self.whole("max_iterations", 1, i128::from(u32::MAX))? {
            Some(given) => u32::try_from(given).unwrap_or(u32::MAX),
            None => Optimize::default_iterations(vary.len()),
        };
        Ok(Optimize {
            vary,
            objectives: self.strings("objectives")?,
            constraints: self.strings("constraints")?,
            combine: self.choice("combine", &[("worst", Combine::WorstMargin), ("sum", Combine::Sum)])?,
            method: self.choice("method", &[("nelder-mead", Method::NelderMead), ("gradient", Method::Gradient)])?,
            objective: self.choice("objective", &[("targets", Objective::Targets), ("yield", Objective::Yield)])?,
            max_iterations,
        })
    }
}

impl BatchKeys {
    /// The span of a key and its value.
    fn whole(key: &Key<'_>, value: &Value<'_>) -> Span {
        let (key, value) = (key.span(), value.span());
        Span::new(key.start.min(value.start), key.end.max(value.end))
    }

    /// Types the batch key `key` of a run table into these keys.
    pub(super) fn read(&mut self, source: &RequestSource, key: &Key<'_>, value: &Value<'_>) -> Result<(), Failure> {
        let name = key.get_ref().as_ref();
        let at = BatchKeys::whole(key, value);
        match name {
            "sweeps" => {
                let axes = BatchKeys::entries(source, "`sweeps`", at, value)?;
                self.sweeps =
                    Some(RequestGiven { value: axes.iter().map(BatchEntry::axis).collect::<Result<_, _>>()?, at: Some(at) });
            }
            "vary" => {
                let entries = BatchKeys::entries(source, "`vary`", at, value)?;
                self.vary =
                    Some(RequestGiven { value: entries.iter().map(BatchEntry::vary).collect::<Result<_, _>>()?, at: Some(at) });
            }
            "mc" => {
                let entry = BatchKeys::table(source, "`mc`", at, value)?;
                self.mc = Some(RequestGiven { value: entry.draws()?, at: Some(at) });
            }
            "optimize" => {
                let entry = BatchKeys::table(source, "`optimize`", at, value)?;
                self.optimize = Some(RequestGiven { value: entry.optimize()?, at: Some(at) });
            }
            _ => {
                let jobs = Keys::i64_of(value.get_ref()).and_then(|jobs| usize::try_from(jobs).ok()).filter(|jobs| *jobs > 0);
                let Some(jobs) = jobs else {
                    let found = EntryValue::of(value.get_ref()).shown();
                    let message = format!("`{name}` must be a whole number of at least 1, found {found}");
                    return Err(source.fault(Some(at), message, "not a count of points"));
                };
                self.jobs = Some(RequestGiven { value: jobs, at: Some(at) });
            }
        }
        Ok(())
    }

    /// The one table `value` of the key `what`.
    fn table<'a>(source: &'a RequestSource, what: &'static str, at: Span, value: &Value<'_>) -> Result<BatchEntry<'a>, Failure> {
        match value.get_ref().as_table() {
            Some(table) => Ok(BatchEntry::written(source, what, at, table)),
            None => Err(source.fault(Some(at), format!("{what} must be a table"), "expected a table")),
        }
    }

    /// The tables of the array `value` of the key `what`, at least one.
    fn entries<'a>(
        source: &'a RequestSource,
        what: &'static str,
        at: Span,
        value: &Value<'_>,
    ) -> Result<Vec<BatchEntry<'a>>, Failure> {
        let wrong = || source.fault(Some(at), format!("{what} must be an array of at least one table"), "expected tables");
        let array = value.get_ref().as_array().filter(|array| !array.is_empty()).ok_or_else(wrong)?;
        array
            .iter()
            .map(|element| {
                let table = element.get_ref().as_table().ok_or_else(wrong)?;
                Ok(BatchEntry::written(source, what, Keys::span_of(element), table))
            })
            .collect()
    }
}

impl Keys {
    /// The sweep these keys ask: the flags of `--sweeps` where one is given, else the table's.
    fn asked_sweep(&self) -> Result<Option<Sweep>, Failure> {
        if self.values.sweeps.is_empty() {
            return Ok(self.batch.sweeps.as_ref().map(|given| Sweep { axes: given.value.clone() }));
        }
        let axes = self.values.sweeps.iter().map(|text| BatchEntry::axis_flag(text)).collect::<Result<_, _>>()?;
        Ok(Some(Sweep { axes }))
    }

    /// The `mc` these keys ask: the table's, with each entry `--mc` names set over it.
    fn asked_draws(&self) -> Result<Option<RequestGiven<BatchDraws>>, Failure> {
        let table = self.batch.mc.clone();
        let Some(text) = &self.values.mc else { return Ok(table) };
        let (draws, seed) = BatchEntry::draws_flag(text)?;
        if let Some(mut given) = table {
            given.value.draws = draws.unwrap_or(given.value.draws);
            given.value.seed = seed.unwrap_or(given.value.seed);
            return Ok(Some(given));
        }
        let draws = draws.ok_or_else(|| BatchEntry::flag("`--mc`").missing("draws", DRAWS_WANTED))?;
        Ok(Some(RequestGiven::flag(BatchDraws { draws, seed: seed.unwrap_or(MonteCarlo::DEFAULT_SEED), constraints: Vec::new() })))
    }

    /// The Monte Carlo run these keys ask: `mc`, and `vary` from its flags where one is given, else from the table. `vary`
    /// without `mc` is refused here. `mc` without `vary` gives a run that draws no param, which `RunSpec::with_whole_batch`
    /// refuses once the flags that could complete it are merged.
    fn asked_monte_carlo(&self, name: &str, source: &Option<RequestSource>) -> Result<Option<MonteCarlo>, Failure> {
        let mc = self.asked_draws()?;
        let vary = if self.values.vary.is_empty() {
            self.batch.vary.clone()
        } else {
            Some(RequestGiven::flag(self.values.vary.iter().map(|text| BatchEntry::vary_flag(text)).collect::<Result<_, _>>()?))
        };
        match (mc, vary) {
            (Some(mc), vary) => {
                let BatchDraws { draws, seed, constraints } = mc.value;
                let vary = vary.map(|given| given.value).unwrap_or_default();
                Ok(Some(MonteCarlo { draws, seed, vary, constraints }))
            }
            (None, Some(vary)) => {
                let message = format!("run `{name}`: `vary` needs `mc`: a Monte Carlo run has both");
                Err(RequestSource::fault_in(source.as_ref(), vary.at, message, "no `mc`"))
            }
            (None, None) => Ok(None),
        }
    }

    /// How many points run at once: `--jobs` where given, else the table's `jobs`.
    fn asked_jobs(&self) -> Result<Option<usize>, Failure> {
        match self.values.jobs {
            Some(0) => {
                Err(BatchEntry::flag("`--jobs`").fault(None, "it takes a whole number of at least 1, found 0".to_string()))
            }
            Some(jobs) => Ok(Some(jobs)),
            None => Ok(self.batch.jobs.as_ref().map(|given| given.value)),
        }
    }

    /// The batch these keys ask.
    pub(super) fn batch_request(&self, name: &str, source: &Option<RequestSource>) -> Result<BatchRequest, Failure> {
        Ok(BatchRequest {
            sweep: self.asked_sweep()?,
            monte_carlo: self.asked_monte_carlo(name, source)?,
            optimize: self.batch.optimize.as_ref().map(|given| given.value.clone()),
            jobs: self.asked_jobs()?,
        })
    }
}

impl RunSpec {
    /// This request, refused when its `mc` has no `vary`: said once every flag is merged, so that `--vary` can complete it.
    pub(super) fn with_whole_batch(self) -> Result<RunSpec, Failure> {
        if self.monte_carlo.as_ref().is_some_and(|monte_carlo| monte_carlo.vary.is_empty()) {
            let at = self.keys.batch.mc.as_ref().and_then(|given| given.at);
            let message = format!("run `{}`: `mc` needs `vary`: a Monte Carlo run has both", self.name);
            return Err(self.fault(at, message, "no `vary`"));
        }
        Ok(self)
    }
}
