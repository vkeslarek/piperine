//! The settings the command line gives, and how they lie over the keys of a run table.

use std::path::PathBuf;

use super::{RequestGiven, Keys};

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
    /// Numeric parameter assignments appended to the run table's assignments.
    pub params: Vec<(String, f64)>,
    /// `--param` values given as text, read by the param's type (D24): an integer
    /// literal in a radix, a variant name, `None`. Applied after `params`.
    pub param_texts: Vec<(String, String)>,
    /// Destination for the result table as CSV.
    pub csv: Option<PathBuf>,
    /// Destination for emitted records.
    pub records: Option<PathBuf>,
    /// Destination for the plot.
    pub plot: Option<PathBuf>,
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
    /// Crossing time tolerance in seconds.
    pub ttol: Option<f64>,
    /// Smallest step of a transient in seconds.
    pub dt_min: Option<f64>,
    /// `--input`: the voltage source a `tf` or `pz` run excites.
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
}

impl<T: Clone> RequestGiven<T> {
    /// `key` replaced by the flag's value when the flag is given.
    fn over(key: &mut Option<RequestGiven<T>>, flag: &Option<T>) {
        if let Some(v) = flag {
            *key = Some(RequestGiven::flag(v.clone()));
        }
    }
}

impl Keys {
    /// The two host files of `o`, each over the key it shares when given.
    fn host_files(&mut self, o: &RequestOverrides) {
        if o.table_file.is_some() {
            self.table_file = o.table_file.clone();
        }
        if o.record_file.is_some() {
            self.record_file = o.record_file.clone();
        }
    }

    /// These keys with each flag of `o` over the key it shares; `params` appended.
    pub(super) fn with(mut self, o: &RequestOverrides) -> Keys {
        RequestGiven::over(&mut self.bench, &o.bench);
        RequestGiven::over(&mut self.top, &o.top);
        RequestGiven::over(&mut self.analysis, &o.analysis);
        RequestGiven::over(&mut self.stop, &o.stop);
        RequestGiven::over(&mut self.max_step, &o.max_step);
        RequestGiven::over(&mut self.print_step, &o.print_step);
        RequestGiven::over(&mut self.sweep, &o.sweep);
        RequestGiven::over(&mut self.from, &o.from);
        RequestGiven::over(&mut self.to, &o.to);
        RequestGiven::over(&mut self.step, &o.step);
        RequestGiven::over(&mut self.per_decade, &o.per_decade);
        RequestGiven::over(&mut self.points, &o.points);
        RequestGiven::over(&mut self.csv, &o.csv);
        RequestGiven::over(&mut self.records, &o.records);
        RequestGiven::over(&mut self.plot, &o.plot);
        RequestGiven::over(&mut self.all_checks, &o.all_checks);
        RequestGiven::over(&mut self.reltol, &o.reltol);
        RequestGiven::over(&mut self.abstol, &o.abstol);
        RequestGiven::over(&mut self.vntol, &o.vntol);
        RequestGiven::over(&mut self.trtol, &o.trtol);
        RequestGiven::over(&mut self.temp, &o.temp);
        RequestGiven::over(&mut self.resolution, &o.resolution);
        RequestGiven::over(&mut self.maxrounds, &o.maxrounds);
        RequestGiven::over(&mut self.maxmicro, &o.maxmicro);
        RequestGiven::over(&mut self.max_steps, &o.max_steps);
        RequestGiven::over(&mut self.ttol, &o.ttol);
        RequestGiven::over(&mut self.dt_min, &o.dt_min);
        RequestGiven::over(&mut self.input, &o.input);
        RequestGiven::over(&mut self.output, &o.output);
        RequestGiven::over(&mut self.period, &o.period);
        RequestGiven::over(&mut self.tstab, &o.tstab);
        if !o.with_respect_to.is_empty() {
            self.with_respect_to = Some(RequestGiven::flag(o.with_respect_to.clone()));
        }
        for (path, value) in &o.nodeset {
            match self.nodeset.iter_mut().find(|(p, _)| p == path) {
                Some(entry) => entry.1 = *value,
                None => self.nodeset.push((path.clone(), *value)),
            }
        }
        if !o.print.is_empty() {
            self.print = o.print.clone();
        }
        if !o.streams.is_empty() {
            self.streams = o.streams.clone();
        }
        self.host_files(o);
        for (entry, value) in &o.simparam {
            match self.simparam.iter_mut().find(|(n, _)| n == entry) {
                Some(found) => found.1 = *value,
                None => self.simparam.push((entry.clone(), *value)),
            }
        }
        self.params.extend(o.params.iter().cloned());
        self.param_texts.extend(o.param_texts.iter().cloned());
        self
    }
}
