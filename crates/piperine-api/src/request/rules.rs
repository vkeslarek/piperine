//! The rules over the keys of a run: which keys an analysis reads, the bounds
//! of the options, and one reader per analysis that types its keys into an [`RequestAnalysis`].

use piperine_language::msl::Span;
use piperine_digital_solver::tick::TickResolution;
use piperine_solver::prelude::TransientAnalysisOptions;

use super::{ABSOLUTE_ZERO, ANALYSIS_KEYS, FourierRequest, OutputDestination, PlotTarget, PointLimit, RawFormat, RequestAnalysis, RequestGiven, RequestGrid, Keys, OPTION_NAMES, RequestOptions, RunSpec, RequestSource};
use crate::failure::Failure;
use crate::fourier::Fourier;

/// The rules of one run: its keys, its name, and the manifest a fault points into.
struct Rules<'k> {
    keys: &'k Keys,
    name: &'k str,
    source: &'k Option<RequestSource>,
}

impl Keys {
    /// The span of a key, if the manifest wrote it.
    pub(super) fn at(&self, key: &str) -> Option<Span> {
        match key {
            "stop" => self.stop.as_ref().and_then(|g| g.at),
            "max_step" => self.max_step.as_ref().and_then(|g| g.at),
            "print_step" => self.print_step.as_ref().and_then(|g| g.at),
            "sweep" => self.sweep.as_ref().and_then(|g| g.at),
            "from" => self.from.as_ref().and_then(|g| g.at),
            "to" => self.to.as_ref().and_then(|g| g.at),
            "step" => self.step.as_ref().and_then(|g| g.at),
            "per_decade" => self.per_decade.as_ref().and_then(|g| g.at),
            "points" => self.points.as_ref().and_then(|g| g.at),
            "plot" => self.plot.as_ref().and_then(|g| g.at),
            "input" => self.input.as_ref().and_then(|g| g.at),
            "output" => self.output.as_ref().and_then(|g| g.at),
            "wrt" => self.with_respect_to.as_ref().and_then(|g| g.at),
            "period" => self.period.as_ref().and_then(|g| g.at),
            "tstab" => self.tstab.as_ref().and_then(|g| g.at),
            "ports" => self.ports.as_ref().and_then(|g| g.at),
            "z0" => self.z0.as_ref().and_then(|g| g.at),
            "gradients" => self.gradients.as_ref().and_then(|g| g.at),
            _ => None,
        }
    }

    /// Whether the key is given.
    pub(super) fn has(&self, key: &str) -> bool {
        match key {
            "stop" => self.stop.is_some(),
            "max_step" => self.max_step.is_some(),
            "print_step" => self.print_step.is_some(),
            "sweep" => self.sweep.is_some(),
            "from" => self.from.is_some(),
            "to" => self.to.is_some(),
            "step" => self.step.is_some(),
            "per_decade" => self.per_decade.is_some(),
            "points" => self.points.is_some(),
            "plot" => self.plot.is_some(),
            "input" => self.input.is_some(),
            "output" => self.output.is_some(),
            "wrt" => self.with_respect_to.is_some(),
            "period" => self.period.is_some(),
            "tstab" => self.tstab.is_some(),
            "ports" => self.ports.is_some(),
            "z0" => self.z0.is_some(),
            "gradients" => self.gradients.is_some(),
            _ => false,
        }
    }


    /// The rules over these keys; the request when they hold.
    pub(super) fn spec(self, name: String, source: Option<RequestSource>) -> Result<RunSpec, Failure> {
        let rules = Rules { keys: &self, name: &name, source: &source };
        let analysis = rules.analysis()?;
        let reads = rules.reads(analysis)?;
        rules.refuse_foreign_keys(analysis, reads)?;
        rules.check_options()?;
        rules.check_plot()?;
        rules.check_standard_output()?;
        let raw_format = rules.raw_format(analysis)?;
        let parsed = match analysis.value.as_str() {
            "op" => RequestAnalysis::Op,
            "dc" => rules.sweep()?,
            "ac" | "noise" => rules.frequency(analysis)?,
            "tf" | "pz" => rules.transfer(analysis)?,
            "sens" => rules.sensitivity()?,
            "pss" => rules.periodic()?,
            "sp" => rules.scattering(analysis)?,
            _ => rules.transient()?,
        };
        let fourier = rules.fourier(&parsed)?;
        let options = rules.options();
        let batch = self.batch_request(&name, &source)?;
        Ok(RunSpec {
            name,
            bench: self.bench.as_ref().map(|g| g.value.clone()),
            top: self.top.as_ref().map(|g| g.value.clone()),
            analysis: parsed,
            print: self.print.clone(),
            streams: self.streams.clone(),
            params: self.params.clone(),
            param_texts: self.param_texts.clone(),
            csv: self.csv.as_ref().map(|g| g.value.clone()),
            records: self.records.as_ref().map(|g| g.value.clone()),
            plot: self.plot.as_ref().map(|g| g.value.clone()),
            raw: self.raw.as_ref().map(|g| g.value.clone()),
            raw_format,
            all_checks: self.all_checks.as_ref().is_some_and(|g| g.value),
            gradients: self.gradients.as_ref().map(|g| g.value.clone()).unwrap_or_default(),
            exclude_gradients: self.exclude_gradients.as_ref().map(|g| g.value.clone()).unwrap_or_default(),
            options,
            fourier,
            sweep: batch.sweep,
            monte_carlo: batch.monte_carlo,
            optimize: batch.optimize,
            jobs: batch.jobs,
            keys: self,
            source,
        })
    }
}

impl Rules<'_> {
    /// The reference impedance of a port of a run that gives no `z0`, in ohms.
    const REFERENCE_IMPEDANCE: f64 = 50.0;

    /// A `P0010` at `at` in the manifest, or with no span when a flag gave the key.
    fn fault(&self, at: Option<Span>, message: String, label: &str) -> Failure {
        RequestSource::fault_in(self.source.as_ref(), at, message, label)
    }

    /// The fault of a key the `analysis` run needs and does not have.
    fn missing(&self, key: &str, analysis: &str) -> Failure {
        self.fault(self.keys.name_at, format!("run `{}`: a `{analysis}` run needs `{key}`", self.name), &format!("no `{key}`"))
    }

    /// `key` must be a finite number: an end of a sweep.
    fn finite(&self, key: &str, given: &RequestGiven<f64>) -> Result<(), Failure> {
        if given.value.is_finite() {
            return Ok(());
        }
        Err(self.fault(given.at, format!("run `{}`: `{key}` must be a finite number, found {}", self.name, given.value), "not finite"))
    }

    /// `key`, when given, must be greater than 0 and finite: no option gives infinity a meaning, a key left out is what bounds nothing.
    fn positive(&self, key: &str, given: &Option<RequestGiven<f64>>) -> Result<(), Failure> {
        match given {
            Some(RequestGiven { value, at }) if !(value.is_finite() && *value > 0.0) => {
                Err(self.fault(*at, format!("run `{}`: `{key}` must be greater than 0, found {value}", self.name), "not greater than 0"))
            }
            _ => Ok(()),
        }
    }

    /// A positive number that is finite, naming `key` otherwise.
    fn finite_positive(&self, key: &str, given: &Option<RequestGiven<f64>>) -> Result<(), Failure> {
        match given {
            Some(RequestGiven { value, at }) if !(value.is_finite() && *value > 0.0) => {
                Err(self.fault(*at, format!("run `{}`: `{key}` must be a finite number greater than 0, found {value}", self.name), "not finite and positive"))
            }
            _ => Ok(()),
        }
    }

    /// The tick of the run: its `resolution`, else the smallest.
    fn tick(&self) -> f64 {
        self.keys.resolution.as_ref().map_or(TransientAnalysisOptions::SMALLEST_STEP, |given| given.value)
    }

    /// `key`, when written, may not round to zero ticks of the resolution (§15 T2).
    fn a_tick_or_more(&self, key: &str, given: &Option<RequestGiven<f64>>) -> Result<(), Failure> {
        let tick = self.tick();
        if let Some(step) = given
            && (TickResolution { seconds_per_tick: tick }).tick_of(step.value).is_ok_and(|ticks| ticks.0 < 1)
        {
            let message = format!("run `{}`: `{key}` is {:e} s, zero ticks of {tick:e} s", self.name, step.value);
            return Err(self.fault(step.at, message, "zero ticks"));
        }
        Ok(())
    }

    /// A print grid over `span` seconds may not have more rows than the limit.
    fn rows_within_limit(&self, span: f64) -> Result<(), Failure> {
        let Some(step) = &self.keys.print_step else { return Ok(()) };
        match PointLimit::rows(&self.name, step.value, span) {
            Some(message) => Err(self.fault(step.at, message, "too many rows")),
            None => Ok(()),
        }
    }

    /// A written `max_step` may not round to zero ticks of the resolution (§15 T2), and the smallest step, `dt_min`,
    /// may not lie above the largest: `max_step`, else the stop time over 100, on the tick grid and never under one
    /// tick (Appendix C.2.1).
    fn floor_under_ceiling(&self) -> Result<(), Failure> {
        let keys = self.keys;
        self.positive("max_step", &keys.max_step)?;
        self.a_tick_or_more("max_step", &keys.max_step)?;
        let tick = self.tick();
        let (Some(floor), Some(stop)) = (&keys.dt_min, &keys.stop) else { return Ok(()) };
        let largest = keys.max_step.as_ref().map_or(stop.value / 100.0, |step| step.value);
        let ceiling = TransientAnalysisOptions::grid_time(largest, tick).max(tick);
        if floor.value > ceiling {
            let message = format!("run `{}`: `dt_min` is {:e} s, above the largest step of the transient, {ceiling:e} s", self.name, floor.value);
            return Err(self.fault(floor.at, message, "above the largest step"));
        }
        Ok(())
    }

    /// The `analysis` key of the run, which every run needs.
    fn analysis(&self) -> Result<&RequestGiven<String>, Failure> {
        match &self.keys.analysis {
            Some(analysis) => Ok(analysis),
            None => {
                let message = format!("run `{}` has no `analysis`: it is one of {}", self.name, RequestAnalysis::listed());
                Err(self.fault(self.keys.name_at, message, "no `analysis`"))
            }
        }
    }

    /// The keys whose meaning belongs to `analysis`; an analysis that is none is refused.
    fn reads(&self, analysis: &RequestGiven<String>) -> Result<&'static [&'static str], Failure> {
        Ok(match analysis.value.as_str() {
            "op" => &["gradients"],
            "dc" => &["sweep", "from", "to", "step", "plot", "gradients"],
            "ac" => &["from", "to", "per_decade", "points", "plot"],
            "noise" => &["output", "input", "from", "to", "per_decade", "points"],
            "transient" => &["stop", "max_step", "print_step", "from", "plot", "gradients"],
            "tf" | "pz" => &["input", "output"],
            "sens" => &["wrt"],
            "pss" => &["period", "tstab", "max_step", "print_step", "plot"],
            "sp" => &["ports", "z0", "from", "to", "per_decade", "points"],
            "disto" => {
                let message = "`disto` is not an analysis: distortion is the `fourier` key on a `pss` or a `transient` run (hd2, hd3, thd)".to_string();
                return Err(self.fault(analysis.at, message, "not an analysis"));
            }
            other => {
                let message = format!("unknown analysis `{other}`: the analyses are {}", RequestAnalysis::listed());
                return Err(self.fault(analysis.at, message, "not an analysis"));
            }
        })
    }

    /// A key of another analysis than `analysis` is refused.
    fn refuse_foreign_keys(&self, analysis: &RequestGiven<String>, reads: &[&str]) -> Result<(), Failure> {
        if let Some(key) = ANALYSIS_KEYS.iter().find(|k| self.keys.has(k) && !reads.contains(k)) {
            let nothing = if *key == "plot" && analysis.value == "op" { ": an operating point has nothing to plot" } else { "" };
            let message = format!("run `{}`: `{key}` is not read by a `{}` run{nothing}", self.name, analysis.value);
            return Err(self.fault(self.keys.at(key), message, &format!("not a key of `{}`", analysis.value)));
        }
        Ok(())
    }

    /// A `plot`, which the analysis was found to take, must name a format a plot is written in.
    fn check_plot(&self) -> Result<(), Failure> {
        let Some(plot) = &self.keys.plot else { return Ok(()) };
        match PlotTarget::read(&plot.value) {
            Ok(_) => Ok(()),
            Err(why) => Err(self.fault(plot.at, format!("run `{}`: {why}", self.name), "not a plot's path")),
        }
    }

    /// One key at most may be `-`: standard output holds one output.
    fn check_standard_output(&self) -> Result<(), Failure> {
        let keys = self.keys;
        let mut dashed = [("raw", &keys.raw), ("csv", &keys.csv), ("records", &keys.records), ("plot", &keys.plot)]
            .into_iter()
            .filter_map(|(key, given)| given.as_ref().filter(|given| OutputDestination::read(&given.value) == OutputDestination::StandardOutput).map(|given| (key, given.at)));
        let (Some((first, _)), Some((second, at))) = (dashed.next(), dashed.next()) else { return Ok(()) };
        let message = format!("run `{}`: `{first}` and `{second}` cannot both be `-`: standard output holds one of them", self.name);
        Err(self.fault(at, message, &format!("standard output is `{first}`'s")))
    }

    /// The form of the raw file of the run: `raw` belongs to the analyses whose result is a vector over a scale, and
    /// `raw_format` to a run that gives `raw`.
    fn raw_format(&self, analysis: &RequestGiven<String>) -> Result<RawFormat, Failure> {
        let keys = self.keys;
        if let Some(raw) = &keys.raw
            && matches!(analysis.value.as_str(), "tf" | "pz" | "sens" | "sp")
        {
            let message = format!("run `{}`: `raw` is not read by a `{}` run: its result is no vector over a scale", self.name, analysis.value);
            return Err(self.fault(raw.at, message, &format!("not a key of `{}`", analysis.value)));
        }
        let Some(given) = &keys.raw_format else { return Ok(RawFormat::default()) };
        if keys.raw.is_none() {
            return Err(self.fault(given.at, format!("run `{}`: `raw_format` needs `raw`", self.name), "no `raw`"));
        }
        RawFormat::read(&given.value).map_err(|why| self.fault(given.at, format!("run `{}`: {why}", self.name), "not a raw format"))
    }

    /// The bounds of the session options: tolerances above 0, a temperature above absolute zero,
    /// whole bounds of at least 1, and no `simparam` that shadows an option.
    fn check_options(&self) -> Result<(), Failure> {
        let keys = self.keys;
        for (key, given) in [("reltol", &keys.reltol), ("abstol", &keys.abstol), ("vntol", &keys.vntol), ("trtol", &keys.trtol), ("resolution", &keys.resolution)] {
            self.positive(key, given)?;
        }
        if let Some(RequestGiven { value, at }) = &keys.temp {
            if !(value.is_finite() && *value > ABSOLUTE_ZERO) {
                let message = format!("run `{}`: `temp` must be greater than {ABSOLUTE_ZERO} (degrees Celsius), found {value}", self.name);
                return Err(self.fault(*at, message, "not above absolute zero"));
            }
        }
        for (key, given) in [("ttol", &keys.ttol), ("dt_min", &keys.dt_min)] {
            self.finite_positive(key, given)?;
        }
        self.floor_under_ceiling()?;
        for (key, given) in [("maxrounds", &keys.maxrounds), ("maxmicro", &keys.maxmicro), ("max_steps", &keys.max_steps)] {
            if let Some(RequestGiven { value: 0, at }) = given {
                return Err(self.fault(*at, format!("run `{}`: `{key}` must be a whole number of at least 1, found 0", self.name), "less than 1"));
            }
        }
        if let Some((entry, _)) = keys.simparam.iter().find(|(entry, _)| OPTION_NAMES.contains(&entry.as_str())) {
            let message = format!("run `{}`: `simparam` may not set `{entry}`: it has its own key and flag", self.name);
            return Err(self.fault(keys.name_at, message, "an option's name"));
        }
        Ok(())
    }

    /// The session options the run gives.
    fn options(&self) -> RequestOptions {
        let keys = self.keys;
        RequestOptions {
            reltol: keys.reltol.as_ref().map(|g| g.value),
            abstol: keys.abstol.as_ref().map(|g| g.value),
            vntol: keys.vntol.as_ref().map(|g| g.value),
            trtol: keys.trtol.as_ref().map(|g| g.value),
            temp: keys.temp.as_ref().map(|g| g.value),
            resolution: keys.resolution.as_ref().map(|g| g.value),
            maxrounds: keys.maxrounds.as_ref().map(|g| g.value),
            maxmicro: keys.maxmicro.as_ref().map(|g| g.value),
            max_steps: keys.max_steps.as_ref().map(|g| g.value),
            ttol: keys.ttol.as_ref().map(|g| g.value),
            dt_min: keys.dt_min.as_ref().map(|g| g.value),
            nodeset: keys.nodeset.clone(),
            session_parameters: keys.simparam.clone(),
            time_point_rule: None,
            fusion: None,
            fusion_mode: None,
            table_file: keys.table_file.clone(),
            record_file: keys.record_file.clone(),
            cancel: None,
        }
    }

    /// The `dc` sweep: its four keys, with a step that is not 0 and points toward `to`.
    fn sweep(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let sweep = keys.sweep.as_ref().ok_or_else(|| self.missing("sweep", "dc"))?;
        let from = keys.from.as_ref().ok_or_else(|| self.missing("from", "dc"))?;
        let to = keys.to.as_ref().ok_or_else(|| self.missing("to", "dc"))?;
        let step = keys.step.as_ref().ok_or_else(|| self.missing("step", "dc"))?;
        self.finite("from", from)?;
        self.finite("to", to)?;
        if step.value == 0.0 || !step.value.is_finite() {
            return Err(self.fault(step.at, format!("run `{}`: `step` must not be 0", self.name), "a step of 0"));
        }
        if (to.value - from.value) * step.value < 0.0 {
            let message = format!("run `{}`: `step` {} points away from `to` ({} to {})", self.name, step.value, from.value, to.value);
            return Err(self.fault(step.at, message, "points away from `to`"));
        }
        if PointLimit::sweep(from.value, to.value, step.value).is_none() {
            let message = format!("run `{}`: `step` {:e} from {} to {} gives more than {} points", self.name, step.value, from.value, to.value, PointLimit::MOST);
            return Err(self.fault(step.at, message, "too many points"));
        }
        Ok(RequestAnalysis::Dc { sweep: sweep.value.clone(), from: from.value, to: to.value, step: step.value })
    }

    /// The frequency grid of an `ac`, a `noise` or an `sp` run: exactly one of `per_decade` and `points`.
    fn grid(&self, analysis: &RequestGiven<String>) -> Result<RequestGrid, Failure> {
        let keys = self.keys;
        // The article the analysis name takes in a message: "an `ac` run", "a `noise` run", "an `sp` run".
        let article = if matches!(analysis.value.as_str(), "ac" | "sp") { "an" } else { "a" };
        match (&keys.per_decade, &keys.points) {
            (Some(n), None) if n.value > 0 => Ok(RequestGrid::PerDecade(n.value)),
            (None, Some(n)) if n.value > 0 => Ok(RequestGrid::Points(n.value)),
            (Some(n), None) | (None, Some(n)) => {
                Err(self.fault(n.at, format!("run `{}`: `per_decade` or `points` must be greater than 0", self.name), "not greater than 0"))
            }
            (Some(_), Some(p)) => {
                let message = format!("run `{}`: {article} `{}` run gives exactly one of `per_decade` and `points`, not both", self.name, analysis.value);
                Err(self.fault(p.at.or(keys.name_at), message, "both grids"))
            }
            (None, None) => {
                let message = format!("run `{}`: {article} `{}` run gives exactly one of `per_decade` and `points`", self.name, analysis.value);
                Err(self.fault(keys.name_at, message, "no grid"))
            }
        }
    }

    /// The range of a sweep over frequency, `from` and `to`: from above 0 up.
    fn frequency_range(&self, analysis: &RequestGiven<String>) -> Result<(f64, f64), Failure> {
        let keys = self.keys;
        let from = keys.from.as_ref().ok_or_else(|| self.missing("from", &analysis.value))?;
        let to = keys.to.as_ref().ok_or_else(|| self.missing("to", &analysis.value))?;
        self.finite("to", to)?;
        if !(from.value.is_finite() && from.value > 0.0) {
            return Err(self.fault(from.at, format!("run `{}`: `from` must be greater than 0, found {}", self.name, from.value), "not greater than 0"));
        }
        if to.value < from.value {
            let message = format!("run `{}`: `to` ({}) is less than `from` ({})", self.name, to.value, from.value);
            return Err(self.fault(to.at, message, "less than `from`"));
        }
        Ok((from.value, to.value))
    }

    /// The grid of the run may not give more frequencies from `from` to `to` than the limit.
    fn counted(&self, grid: RequestGrid, from: f64, to: f64) -> Result<(), Failure> {
        if PointLimit::frequencies(grid, from, to).is_some() {
            return Ok(());
        }
        let (key, n, at) = match grid {
            RequestGrid::PerDecade(n) => ("per_decade", n, self.keys.per_decade.as_ref().and_then(|g| g.at)),
            RequestGrid::Points(n) => ("points", n, self.keys.points.as_ref().and_then(|g| g.at)),
        };
        let message = format!("run `{}`: `{key}` {n} from {from} to {to} hertz gives more than {} frequencies", self.name, PointLimit::MOST);
        Err(self.fault(at, message, "too many frequencies"))
    }

    /// An `ac` or a `noise` run: a grid and a range.
    fn frequency(&self, analysis: &RequestGiven<String>) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let grid = self.grid(analysis)?;
        let (from, to) = self.frequency_range(analysis)?;
        self.counted(grid, from, to)?;
        if analysis.value == "ac" {
            return Ok(RequestAnalysis::Ac { from, to, grid });
        }
        let output = keys.output.as_ref().ok_or_else(|| self.missing("output", "noise"))?;
        Ok(RequestAnalysis::Noise { output: output.value.clone(), input: keys.input.as_ref().map(|g| g.value.clone()), from, to, grid })
    }

    /// An `sp` run: at least one port, a reference impedance above 0 for each, a grid and a range.
    fn scattering(&self, analysis: &RequestGiven<String>) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let ports = keys.ports.as_ref().ok_or_else(|| self.missing("ports", "sp"))?;
        if ports.value.is_empty() {
            return Err(self.fault(ports.at.or(keys.name_at), format!("run `{}`: `ports` of an `sp` run must name at least one node", self.name), "empty"));
        }
        let z0 = self.impedances(ports.value.len())?;
        let grid = self.grid(analysis)?;
        let (from, to) = self.frequency_range(analysis)?;
        self.counted(grid, from, to)?;
        Ok(RequestAnalysis::Sp { ports: ports.value.clone(), z0, from, to, grid })
    }

    /// The reference impedance of each of `count` ports: the one given for all, one for each, or 50 ohms.
    fn impedances(&self, count: usize) -> Result<Vec<f64>, Failure> {
        let Some(given) = &self.keys.z0 else { return Ok(vec![Rules::REFERENCE_IMPEDANCE; count]) };
        if let Some(value) = given.value.iter().find(|value| !(value.is_finite() && **value > 0.0)) {
            let message = format!("run `{}`: `z0` must be a finite number greater than 0, found {value}", self.name);
            return Err(self.fault(given.at, message, "not finite and positive"));
        }
        match given.value.as_slice() {
            [one] => Ok(vec![*one; count]),
            each if each.len() == count => Ok(each.to_vec()),
            each => {
                let message = format!("run `{}`: `z0` gives {} impedances for {count} ports: give one for all, or one for each", self.name, each.len());
                Err(self.fault(given.at, message, "not one for each port"))
            }
        }
    }

    /// The Fourier table the run asks of `analysis`: a transient or a periodic run that spans one period of the fundamental,
    /// and a count of harmonics in range.
    fn fourier(&self, analysis: &RequestAnalysis) -> Result<Option<FourierRequest>, Failure> {
        let keys = self.keys;
        let Some(fundamental) = &keys.fourier else {
            return match &keys.harmonics {
                Some(given) => {
                    let message = format!("run `{}`: `harmonics` counts the harmonics of `fourier`, which the run does not give", self.name);
                    Err(self.fault(given.at, message, "no `fourier`"))
                }
                None => Ok(None),
            };
        };
        let (span, spanning) = match analysis {
            RequestAnalysis::Transient { stop, from, .. } => (stop - from.unwrap_or(0.0), "`stop` less `from`"),
            RequestAnalysis::Pss { period, .. } => (*period, "`period`"),
            other => {
                let message = format!("run `{}`: `fourier` is not read by a `{}` run", self.name, other.name());
                return Err(self.fault(fundamental.at, message, &format!("not a key of `{}`", other.name())));
            }
        };
        self.finite_positive("fourier", &keys.fourier)?;
        let harmonics = self.harmonics()?;
        let period = 1.0 / fundamental.value;
        if span + Fourier::SPAN_SLACK * period < period {
            let message = format!("run `{}`: one period of `fourier` is {period:e} s, and {spanning} is only {span:e} s", self.name);
            return Err(self.fault(fundamental.at, message, "a period longer than the run"));
        }
        Ok(Some(FourierRequest { fundamental: fundamental.value, harmonics }))
    }

    /// The harmonics of a Fourier table: 9 when not given, else a whole number from 1 to 99.
    fn harmonics(&self) -> Result<u32, Failure> {
        let most = FourierRequest::MOST_HARMONICS;
        match &self.keys.harmonics {
            None => Ok(FourierRequest::DEFAULT_HARMONICS),
            Some(given) if (1..=most).contains(&given.value) => Ok(given.value),
            Some(given) => {
                let message = format!("run `{}`: `harmonics` must be a whole number from 1 to {most}, found {}", self.name, given.value);
                Err(self.fault(given.at, message, "out of range"))
            }
        }
    }

    /// A `tf` or a `pz` run: the source and the node.
    fn transfer(&self, analysis: &RequestGiven<String>) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let input = keys.input.as_ref().ok_or_else(|| self.missing("input", &analysis.value))?;
        let output = keys.output.as_ref().ok_or_else(|| self.missing("output", &analysis.value))?;
        let (input, output) = (input.value.clone(), output.value.clone());
        Ok(if analysis.value == "tf" { RequestAnalysis::Tf { input, output } } else { RequestAnalysis::Pz { input, output } })
    }

    /// A `sens` run: at least one param to differentiate by.
    fn sensitivity(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let wrt = keys.with_respect_to.as_ref().ok_or_else(|| self.missing("wrt", "sens"))?;
        if wrt.value.is_empty() {
            return Err(self.fault(wrt.at.or(keys.name_at), format!("run `{}`: `wrt` must name at least one param", self.name), "empty"));
        }
        Ok(RequestAnalysis::Sensitivity { with_respect_to: wrt.value.clone() })
    }

    /// A `pss` run: a positive period and steps, and a `tstab` of at least 0.
    fn periodic(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let period = keys.period.as_ref().ok_or_else(|| self.missing("period", "pss"))?;
        self.positive("period", &keys.period)?;
        self.positive("max_step", &keys.max_step)?;
        self.positive("print_step", &keys.print_step)?;
        self.a_tick_or_more("print_step", &keys.print_step)?;
        self.rows_within_limit(period.value)?;
        if let Some(RequestGiven { value, at }) = &keys.tstab {
            if !(value.is_finite() && *value >= 0.0) {
                return Err(self.fault(*at, format!("run `{}`: `tstab` must be at least 0, found {value}", self.name), "negative"));
            }
        }
        Ok(RequestAnalysis::Pss {
            period: period.value,
            tstab: keys.tstab.as_ref().map_or(0.0, |g| g.value),
            max_step: keys.max_step.as_ref().map(|g| g.value),
            print_step: keys.print_step.as_ref().map(|g| g.value),
        })
    }

    /// A `transient` run: a positive `stop`, and a `from` inside `[0, stop)`.
    fn transient(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let stop = keys.stop.as_ref().ok_or_else(|| self.missing("stop", "transient"))?;
        self.positive("stop", &keys.stop)?;
        self.positive("max_step", &keys.max_step)?;
        self.positive("print_step", &keys.print_step)?;
        self.a_tick_or_more("print_step", &keys.print_step)?;
        if let Some(from) = &keys.from {
            if !(from.value >= 0.0 && from.value < stop.value) {
                let message = format!("run `{}`: `from` must be at least 0 and less than `stop` ({}), found {}", self.name, stop.value, from.value);
                return Err(self.fault(from.at, message, "outside [0, stop)"));
            }
        }
        // with a table file the rows leave as they settle
        if keys.table_file.is_none() {
            self.rows_within_limit(stop.value - keys.from.as_ref().map_or(0.0, |from| from.value))?;
        }
        Ok(RequestAnalysis::Transient {
            stop: stop.value,
            max_step: keys.max_step.as_ref().map(|g| g.value),
            print_step: keys.print_step.as_ref().map(|g| g.value),
            from: keys.from.as_ref().map(|g| g.value),
        })
    }
}
