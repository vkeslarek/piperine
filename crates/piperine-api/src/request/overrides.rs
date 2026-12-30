//! The settings the command line gives, and how they lie over the keys of a run table.

use std::collections::BTreeMap;
use std::path::PathBuf;

use piperine_language::msl::Span;

use super::Keys;
use crate::host_value::HostValue;

/// The settings the command line gives, one per key of a run table; `None` (or empty) leaves
/// the table's value. `params` are added after the table's, in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RequestOverrides {
    /// Bench source path overriding the run table.
    pub bench: Option<PathBuf>,
    /// Top design name overriding the run table.
    pub top: Option<String>,
    /// Analysis name overriding the run table.
    pub analysis: Option<String>,
    /// Transient stop time in seconds.
    pub stop: Option<f64>,
    /// Maximum transient or periodic shot step in seconds.
    pub max_step: Option<f64>,
    /// Output sampling interval in seconds.
    pub print_step: Option<f64>,
    /// Parameter path for a DC sweep.
    pub sweep: Option<String>,
    /// Sweep start, or earliest retained transient time.
    pub from: Option<f64>,
    /// Sweep limit or final frequency in hertz.
    pub to: Option<f64>,
    /// DC sweep increment.
    pub step: Option<f64>,
    /// Frequency points per decade for a logarithmic grid.
    pub per_decade: Option<u32>,
    /// Number of points in a linear frequency grid.
    pub points: Option<u32>,
    /// Signal entries replacing the run table's print list.
    pub print: Vec<String>,
    /// Record streams replacing the run table's stream list.
    pub streams: Vec<String>,
    /// Parameter assignments appended to the run table's assignments. A real is the number itself; any other value is read by
    /// the param's type (D24): `--param` gives each as the text it was written, an integer literal in a radix, a variant name,
    /// `None`.
    pub params: Vec<(String, HostValue)>,
    /// Destination for the result table as CSV.
    pub csv: Option<PathBuf>,
    /// Destination for emitted records.
    pub records: Option<PathBuf>,
    /// Destination for the plot.
    pub plot: Option<PathBuf>,
    /// `--raw`: destination for the result as an ngspice raw file.
    pub raw: Option<PathBuf>,
    /// `--raw-format`: `binary` or `ascii`.
    pub raw_format: Option<String>,
    /// `--all-checks`: print the passing `checks` records too.
    pub all_checks: Option<bool>,
    /// Relative tolerance of a Newton iterate and a step's error.
    pub reltol: Option<f64>,
    /// Absolute flow tolerance in amperes.
    pub abstol: Option<f64>,
    /// Absolute potential tolerance in volts.
    pub vntol: Option<f64>,
    /// Factor on the local truncation error accepted by a transient.
    pub trtol: Option<f64>,
    /// Run temperature in degrees Celsius.
    pub temp: Option<f64>,
    /// Session tick length in seconds.
    pub resolution: Option<f64>,
    /// Bound on operating-point rounds.
    pub maxrounds: Option<u32>,
    /// Bound on microsteps of an instant.
    pub maxmicro: Option<u32>,
    /// Budget of transient step attempts.
    pub max_steps: Option<u32>,
    /// How many threads evaluate the analog devices.
    pub threads: Option<u32>,
    /// Crossing time tolerance in seconds.
    pub ttol: Option<f64>,
    /// Smallest step of a transient in seconds.
    pub dt_min: Option<f64>,
    /// Whether a transient is fast; `true` without a `fast_step` takes the stop time divided by 1000.
    pub fast: Option<bool>,
    /// The fast step of a transient in seconds: the shortest time whose detail the run keeps.
    pub fast_step: Option<f64>,
    /// `--input`: the instance a `tf` or `pz` run excites: a source, or a two-terminal element such as a resistor.
    pub input: Option<String>,
    /// `--output`: the node a `tf` or `pz` run measures.
    pub output: Option<String>,
    /// `--wrt`, repeatable: the params a `sens` run differentiates by; a flag list replaces the key.
    pub with_respect_to: Vec<String>,
    /// `--period`: the period of a `pss` run.
    pub period: Option<f64>,
    /// `--tstab`: the length of the transient a `pss` run takes before its first shot.
    pub tstab: Option<f64>,
    /// `--nodeset <path>=<value>`: an entry replaces the table's entry of the same path.
    pub nodeset: Vec<(String, f64)>,
    /// `--simparam <name>=<value>`, repeatable: an entry replaces the table's entry of the same name.
    pub simparam: Vec<(String, f64)>,
    /// A file the run's table is written to as the run goes (`RequestOptions::table_file`): a host field, no run key and no flag.
    pub table_file: Option<PathBuf>,
    /// A file the run's records are appended to as they are delivered (`RequestOptions::record_file`): a host field, no run key and no flag.
    pub record_file: Option<PathBuf>,
    /// `--ports`, repeatable, each value split at `,`: the nodes that are the ports of an `sp` run.
    pub ports: Option<Vec<String>>,
    /// `--z0 50` or `--z0 50,75`: the reference impedance of every port, or of each.
    pub z0: Option<Vec<f64>>,
    /// `--fourier`: the fundamental frequency of the Fourier tables of a transient or a periodic run.
    pub fourier: Option<f64>,
    /// `--harmonics`: how many harmonics each Fourier table has.
    pub harmonics: Option<u32>,
    /// `--gradients`, repeatable: a param to differentiate by; a flag list replaces the key.
    pub gradients: Vec<String>,
    /// `--exclude-gradients`, repeatable: a param with no gradient in this session; a flag list replaces the key.
    pub exclude_gradients: Vec<String>,
    /// `--sweeps`, repeatable: one axis of a sweep, `<path>=<from>:<to>:<step>` or `<path>=<v1>,<v2>,..`; a flag list replaces the key.
    pub sweeps: Vec<String>,
    /// `--mc draws=<n>,seed=<s>`: the Monte Carlo run.
    pub mc: Option<String>,
    /// `--vary`, repeatable: a param drawn, `<param>=<dist>,<key>=<value>,..`; a flag list replaces the key.
    pub vary: Vec<String>,
    /// `--jobs <n>`: how many points of a batch run at once. Without it, one for each core, and one alone for a design that places
    /// an `extern "cosim"` device, whose firmware's mutable `static`s every session of the process shares (`BatchOptions::jobs`).
    pub jobs: Option<usize>,
}

/// A field of [`RequestOverrides`] that a flag replaces whole.
trait FlagValue: Clone {
    /// Whether the flag was given.
    fn is_given(&self) -> bool;
}

impl<T: Clone> FlagValue for Option<T> {
    fn is_given(&self) -> bool {
        self.is_some()
    }
}

impl<T: Clone> FlagValue for Vec<T> {
    fn is_given(&self) -> bool {
        !self.is_empty()
    }
}

/// The keys given, as `Keys::given` holds them.
struct GivenKeys<'k>(&'k mut BTreeMap<&'static str, Option<Span>>);

impl GivenKeys<'_> {
    /// `value` replaced by the flag's when the flag is given, and `key` recorded as given by a flag.
    fn flag<V: FlagValue>(&mut self, key: &'static str, value: &mut V, flag: &V) {
        if flag.is_given() {
            value.clone_from(flag);
            self.0.insert(key, None);
        }
    }

    /// `value` as if the table had not given `key`.
    fn drop<T>(&mut self, key: &'static str, value: &mut Option<T>) {
        *value = None;
        self.0.remove(key);
    }
}

impl Keys {
    /// These keys with each flag of `o` over the key it shares; `params` appended, and an entry of `nodeset` or `simparam`
    /// replacing the one of its name.
    pub(super) fn with(mut self, o: &RequestOverrides) -> Keys {
        let (values, mut given) = (&mut self.values, GivenKeys(&mut self.given));
        given.flag("bench", &mut values.bench, &o.bench);
        given.flag("top", &mut values.top, &o.top);
        given.flag("analysis", &mut values.analysis, &o.analysis);
        given.flag("stop", &mut values.stop, &o.stop);
        given.flag("max_step", &mut values.max_step, &o.max_step);
        given.flag("print_step", &mut values.print_step, &o.print_step);
        given.flag("sweep", &mut values.sweep, &o.sweep);
        given.flag("from", &mut values.from, &o.from);
        given.flag("to", &mut values.to, &o.to);
        given.flag("step", &mut values.step, &o.step);
        given.flag("per_decade", &mut values.per_decade, &o.per_decade);
        given.flag("points", &mut values.points, &o.points);
        given.flag("print", &mut values.print, &o.print);
        given.flag("streams", &mut values.streams, &o.streams);
        given.flag("csv", &mut values.csv, &o.csv);
        given.flag("records", &mut values.records, &o.records);
        given.flag("plot", &mut values.plot, &o.plot);
        given.flag("raw", &mut values.raw, &o.raw);
        given.flag("raw_format", &mut values.raw_format, &o.raw_format);
        given.flag("all_checks", &mut values.all_checks, &o.all_checks);
        given.flag("reltol", &mut values.reltol, &o.reltol);
        given.flag("abstol", &mut values.abstol, &o.abstol);
        given.flag("vntol", &mut values.vntol, &o.vntol);
        given.flag("trtol", &mut values.trtol, &o.trtol);
        given.flag("temp", &mut values.temp, &o.temp);
        given.flag("resolution", &mut values.resolution, &o.resolution);
        given.flag("maxrounds", &mut values.maxrounds, &o.maxrounds);
        given.flag("maxmicro", &mut values.maxmicro, &o.maxmicro);
        given.flag("max_steps", &mut values.max_steps, &o.max_steps);
        given.flag("threads", &mut values.threads, &o.threads);
        given.flag("ttol", &mut values.ttol, &o.ttol);
        given.flag("dt_min", &mut values.dt_min, &o.dt_min);
        // the two keys say one thing, so a flag of one that contradicts the table's other replaces that one too
        if o.fast == Some(false) {
            given.drop("fast_step", &mut values.fast_step);
        }
        if o.fast_step.is_some() && values.fast == Some(false) {
            given.drop("fast", &mut values.fast);
        }
        given.flag("fast", &mut values.fast, &o.fast);
        given.flag("fast_step", &mut values.fast_step, &o.fast_step);
        given.flag("input", &mut values.input, &o.input);
        given.flag("output", &mut values.output, &o.output);
        given.flag("period", &mut values.period, &o.period);
        given.flag("tstab", &mut values.tstab, &o.tstab);
        given.flag("ports", &mut values.ports, &o.ports);
        given.flag("z0", &mut values.z0, &o.z0);
        given.flag("fourier", &mut values.fourier, &o.fourier);
        given.flag("harmonics", &mut values.harmonics, &o.harmonics);
        given.flag("gradients", &mut values.gradients, &o.gradients);
        given.flag("exclude_gradients", &mut values.exclude_gradients, &o.exclude_gradients);
        given.flag("table_file", &mut values.table_file, &o.table_file);
        given.flag("record_file", &mut values.record_file, &o.record_file);
        given.flag("sweeps", &mut values.sweeps, &o.sweeps);
        given.flag("mc", &mut values.mc, &o.mc);
        given.flag("vary", &mut values.vary, &o.vary);
        given.flag("jobs", &mut values.jobs, &o.jobs);
        given.flag("wrt", &mut values.with_respect_to, &o.with_respect_to);
        for (held, flags) in [(&mut values.nodeset, &o.nodeset), (&mut values.simparam, &o.simparam)] {
            for (name, value) in flags {
                match held.iter_mut().find(|(entry, _)| entry == name) {
                    Some(entry) => entry.1 = *value,
                    None => held.push((name.clone(), *value)),
                }
            }
        }
        values.params.extend(o.params.iter().cloned());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::RunSpec;

    #[test]
    fn a_request_without_a_batch_flag_has_no_batch() {
        let none = RequestOverrides::default();
        assert!(none.sweeps.is_empty() && none.mc.is_none() && none.vary.is_empty() && none.jobs.is_none());
        let spec = RunSpec::from_flags("a", &RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(spec.merged(&none).unwrap_or_else(|f| panic!("{f}")), spec);
    }

    #[test]
    fn a_batch_flag_replaces_the_one_given_before() {
        let first = RequestOverrides { sweeps: vec!["r=1,2".into()], mc: Some("draws=5".into()), vary: vec!["r=normal,rel=0.1".into()], jobs: Some(2), ..RequestOverrides::default() };
        let second = RequestOverrides { sweeps: vec!["c=1,2".into()], jobs: Some(4), ..RequestOverrides::default() };
        let keys = Keys::default().with(&first).with(&second);
        assert_eq!((keys.values.sweeps, keys.values.jobs), (vec!["c=1,2".to_string()], Some(4)));
        assert_eq!((keys.values.mc, keys.values.vary), (Some("draws=5".to_string()), vec!["r=normal,rel=0.1".to_string()]));
    }
}
