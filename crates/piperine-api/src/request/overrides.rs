//! The settings the command line gives, and how they lie over the keys of a run table.

use std::path::PathBuf;

use super::{RequestGiven, Keys};

/// The settings the command line gives, one per key of a run table; `None` (or empty) leaves
/// the table's value. `params` are added after the table's, in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RequestOverrides {
    pub bench: Option<PathBuf>,
    pub top: Option<String>,
    pub analysis: Option<String>,
    pub stop: Option<f64>,
    pub max_step: Option<f64>,
    pub print_step: Option<f64>,
    pub sweep: Option<String>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub step: Option<f64>,
    pub per_decade: Option<u32>,
    pub points: Option<u32>,
    pub print: Vec<String>,
    pub streams: Vec<String>,
    pub params: Vec<(String, f64)>,
    /// `--param` values given as text, read by the param's type (PI-01 to PI-03, D24): an integer
    /// literal in a radix, a variant name, `None`. Applied after `params`.
    pub param_texts: Vec<(String, String)>,
    pub backend: Option<String>,
    pub csv: Option<PathBuf>,
    pub records: Option<PathBuf>,
    pub plot: Option<PathBuf>,
    /// `--all-checks`: print the passing `checks` records too.
    pub all_checks: Option<bool>,
    pub reltol: Option<f64>,
    pub abstol: Option<f64>,
    pub vntol: Option<f64>,
    pub trtol: Option<f64>,
    pub temp: Option<f64>,
    pub resolution: Option<f64>,
    pub maxrounds: Option<u32>,
    pub maxmicro: Option<u32>,
    pub max_steps: Option<u32>,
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
        RequestGiven::over(&mut self.backend, &o.backend);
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
