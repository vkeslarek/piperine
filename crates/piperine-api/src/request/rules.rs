//! The rules over the keys of a run: which keys an analysis reads, the bounds
//! of the options, and one reader per analysis that types its keys into an [`RequestAnalysis`].

use piperine_solver::prelude::Seconds;
use piperine_language::msl::Span;
use piperine_digital_solver::tick::TickResolution;
use piperine_solver::prelude::TransientAnalysisOptions;

use super::{ABSOLUTE_ZERO, ANALYSIS_KEYS, FourierRequest, OutputDestination, PlotTarget, PointLimit, RawFormat, RequestAnalysis, RequestGrid, Keys, OPTION_NAMES, RequestOptions, RunSpec, RequestSource};
use crate::failure::Failure;
use crate::fourier::Fourier;

/// The rules of one run: its keys, its name, and the manifest a fault points into.
struct Rules<'k> {
    keys: &'k Keys,
    name: &'k str,
    source: &'k Option<RequestSource>,
}

impl Keys {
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
        let parsed = match analysis {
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
            bench: self.values.bench.clone(),
            top: self.values.top.clone(),
            analysis: parsed,
            print: self.values.print.clone(),
            streams: self.values.streams.clone(),
            params: self.values.params.clone(),
            csv: self.values.csv.clone(),
            records: self.values.records.clone(),
            plot: self.values.plot.clone(),
            raw: self.values.raw.clone(),
            raw_format,
            all_checks: self.values.all_checks.unwrap_or(false),
            gradients: self.values.gradients.clone(),
            exclude_gradients: self.values.exclude_gradients.clone(),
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

    /// The value of the key `key`, which the `analysis` run needs.
    fn needed<'v, T>(&self, key: &str, value: &'v Option<T>, analysis: &str) -> Result<&'v T, Failure> {
        value.as_ref().ok_or_else(|| self.missing(key, analysis))
    }

    /// `analysis`, whose ends of a sweep a run takes ([`RequestAnalysis::checked`]); a refusal is placed at the key at fault.
    fn in_range(&self, analysis: RequestAnalysis) -> Result<RequestAnalysis, Failure> {
        match analysis.checked() {
            Ok(()) => Ok(analysis),
            Err(fault) => Err(self.fault(self.keys.at(fault.key), format!("run `{}`: {}", self.name, fault.message), fault.label)),
        }
    }

    /// `key`, when given, must be greater than 0 and finite: no option gives infinity a meaning, a key left out is what bounds nothing.
    fn positive(&self, key: &str, given: Option<f64>) -> Result<(), Failure> {
        match given {
            Some(value) if !(value.is_finite() && value > 0.0) => {
                Err(self.fault(self.keys.at(key), format!("run `{}`: `{key}` must be greater than 0, found {value}", self.name), "not greater than 0"))
            }
            _ => Ok(()),
        }
    }

    /// A positive number that is finite, naming `key` otherwise.
    fn finite_positive(&self, key: &str, given: Option<f64>) -> Result<(), Failure> {
        match given {
            Some(value) if !(value.is_finite() && value > 0.0) => {
                Err(self.fault(self.keys.at(key), format!("run `{}`: `{key}` must be a finite number greater than 0, found {value}", self.name), "not finite and positive"))
            }
            _ => Ok(()),
        }
    }

    /// The tick of the run: its `resolution`, else the smallest.
    fn tick(&self) -> f64 {
        self.keys.values.resolution.unwrap_or(TransientAnalysisOptions::SMALLEST_STEP)
    }

    /// `key`, when written, may not round to zero ticks of the resolution (§15 T2).
    fn a_tick_or_more(&self, key: &str, given: Option<f64>) -> Result<(), Failure> {
        let tick = self.tick();
        if let Some(step) = given
            && (TickResolution { seconds_per_tick: tick }).tick_of(step).is_ok_and(|ticks| ticks.0 < 1)
        {
            let message = format!("run `{}`: `{key}` is {step}, zero ticks of {tick}", self.name, step = Seconds(step), tick = Seconds(tick));
            return Err(self.fault(self.keys.at(key), message, "zero ticks"));
        }
        Ok(())
    }

    /// A print grid over `span` seconds may not have more rows than the limit.
    fn rows_within_limit(&self, span: f64) -> Result<(), Failure> {
        let Some(step) = self.keys.values.print_step else { return Ok(()) };
        match PointLimit::rows(&self.name, step, span) {
            Some(message) => Err(self.fault(self.keys.at("print_step"), message, "too many rows")),
            None => Ok(()),
        }
    }

    /// A written `max_step` may not round to zero ticks of the resolution (§15 T2), and the smallest step, `dt_min`,
    /// may not lie above the largest: `max_step`, else the stop time over 100, on the tick grid and never under one
    /// tick (Appendix C.2.1).
    fn floor_under_ceiling(&self) -> Result<(), Failure> {
        let keys = self.keys;
        self.positive("max_step", keys.values.max_step)?;
        self.a_tick_or_more("max_step", keys.values.max_step)?;
        let tick = self.tick();
        let (Some(floor), Some(stop)) = (keys.values.dt_min, keys.values.stop) else { return Ok(()) };
        let largest = keys.values.max_step.unwrap_or(stop / 100.0);
        let ceiling = TransientAnalysisOptions::grid_time(largest, tick).max(tick);
        if floor > ceiling {
            let [floor, ceiling] = Seconds::apart(floor, ceiling);
            let message = format!("run `{}`: `dt_min` is {floor}, above the largest step of the transient, {ceiling}", self.name);
            return Err(self.fault(keys.at("dt_min"), message, "above the largest step"));
        }
        Ok(())
    }

    /// A fast transient: `fast = false` and a `fast_step` say opposite things; the fast step, given or the stop time over
    /// 1000, lies between the smallest step (`dt_min`) and the largest (`max_step`, else the stop time over 100); and a
    /// run with `gradients` is not fast (§17.2).
    fn fast_step_within_steps(&self) -> Result<(), Failure> {
        let keys = self.keys;
        let values = &keys.values;
        let key = match (values.fast, values.fast_step) {
            (Some(false), Some(_)) => {
                let message = format!("run `{}`: `fast` is false and `fast_step` asks for a fast run: leave one out", self.name);
                return Err(self.fault(keys.at("fast"), message, "beside `fast_step`"));
            }
            (_, Some(_)) => "fast_step",
            (Some(true), None) => "fast",
            _ => return Ok(()),
        };
        if !values.gradients.is_empty() {
            let message = format!("run `{}`: `{key}` does not go with `gradients`", self.name);
            return Err(self.fault(keys.at(key), message, "not with `gradients`"));
        }
        let Some(stop) = values.stop else { return Ok(()) };
        let Some(step) = self.options().fast_step_for(stop) else { return Ok(()) };
        let smallest = values.dt_min.unwrap_or(TransientAnalysisOptions::SMALLEST_STEP);
        let written = values.max_step.unwrap_or(stop / 100.0);
        let largest = TransientAnalysisOptions::grid_time(written, self.tick()).max(written);
        // half a tick apart, two steps are one
        let same = self.tick() / 2.0;
        let wrong = if step + same < smallest {
            format!("under the smallest step of the transient, {smallest:e} s")
        } else if step > largest + same {
            format!("above the largest step of the transient, {largest:e} s")
        } else {
            return Ok(());
        };
        let message = format!("run `{}`: the fast step of `{key}` is {step:e} s, {wrong}", self.name);
        Err(self.fault(keys.at(key), message, "outside the steps"))
    }

    /// The `analysis` key of the run, which every run needs.
    fn analysis(&self) -> Result<&str, Failure> {
        match &self.keys.values.analysis {
            Some(analysis) => Ok(analysis),
            None => {
                let message = format!("run `{}` has no `analysis`: it is one of {}", self.name, RequestAnalysis::listed());
                Err(self.fault(self.keys.name_at, message, "no `analysis`"))
            }
        }
    }

    /// The keys whose meaning belongs to `analysis`; an analysis that is none is refused.
    fn reads(&self, analysis: &str) -> Result<&'static [&'static str], Failure> {
        Ok(match analysis {
            "op" => &[],
            "dc" => &["sweep", "from", "to", "step", "plot"],
            "ac" => &["from", "to", "per_decade", "points", "plot"],
            "noise" => &["output", "input", "from", "to", "per_decade", "points", "plot"],
            "transient" => &["stop", "max_step", "print_step", "from", "plot", "fast", "fast_step"],
            "tf" | "pz" => &["input", "output"],
            "sens" => &["wrt"],
            "pss" => &["period", "tstab", "max_step", "print_step", "plot"],
            "sp" => &["ports", "z0", "from", "to", "per_decade", "points"],
            "disto" => {
                let message = "`disto` is not an analysis: distortion is the `fourier` key on a `pss` or a `transient` run (hd2, hd3, thd)".to_string();
                return Err(self.fault(self.keys.at("analysis"), message, "not an analysis"));
            }
            other => {
                let message = format!("unknown analysis `{other}`: the analyses are {}", RequestAnalysis::listed());
                return Err(self.fault(self.keys.at("analysis"), message, "not an analysis"));
            }
        })
    }

    /// A key of another analysis than `analysis` is refused.
    fn refuse_foreign_keys(&self, analysis: &str, reads: &[&str]) -> Result<(), Failure> {
        let given = |key: &str| reads.contains(&key) || (key == "gradients" && RequestAnalysis::GIVE_GRADIENTS.contains(&analysis));
        if let Some(key) = ANALYSIS_KEYS.iter().find(|k| self.keys.has(k) && !given(k)) {
            let nothing = if *key == "plot" && analysis == "op" { ": an operating point has nothing to plot" } else { "" };
            let message = format!("run `{}`: `{key}` is not read by a `{analysis}` run{nothing}", self.name);
            return Err(self.fault(self.keys.at(key), message, &format!("not a key of `{analysis}`")));
        }
        Ok(())
    }

    /// A `plot`, which the analysis was found to take, must name a format a plot is written in.
    fn check_plot(&self) -> Result<(), Failure> {
        let Some(plot) = &self.keys.values.plot else { return Ok(()) };
        match PlotTarget::read(plot) {
            Ok(_) => Ok(()),
            Err(why) => Err(self.fault(self.keys.at("plot"), format!("run `{}`: {why}", self.name), "not a plot's path")),
        }
    }

    /// One key at most may be `-`: standard output holds one output.
    fn check_standard_output(&self) -> Result<(), Failure> {
        let values = &self.keys.values;
        let mut dashed = [("raw", &values.raw), ("csv", &values.csv), ("records", &values.records), ("plot", &values.plot)]
            .into_iter()
            .filter(|(_, path)| path.as_ref().is_some_and(|path| OutputDestination::read(path) == OutputDestination::StandardOutput))
            .map(|(key, _)| key);
        let (Some(first), Some(second)) = (dashed.next(), dashed.next()) else { return Ok(()) };
        let message = format!("run `{}`: `{first}` and `{second}` cannot both be `-`: standard output holds one of them", self.name);
        Err(self.fault(self.keys.at(second), message, &format!("standard output is `{first}`'s")))
    }

    /// The form of the raw file of the run: `raw` belongs to the analyses whose result is a vector over a scale, and
    /// `raw_format` to a run that gives `raw`.
    fn raw_format(&self, analysis: &str) -> Result<RawFormat, Failure> {
        let keys = self.keys;
        if keys.has("raw") && matches!(analysis, "tf" | "pz" | "sens" | "sp") {
            let message = format!("run `{}`: `raw` is not read by a `{analysis}` run: its result is no vector over a scale", self.name);
            return Err(self.fault(keys.at("raw"), message, &format!("not a key of `{analysis}`")));
        }
        let Some(format) = &keys.values.raw_format else { return Ok(RawFormat::default()) };
        let at = keys.at("raw_format");
        if !keys.has("raw") {
            return Err(self.fault(at, format!("run `{}`: `raw_format` needs `raw`", self.name), "no `raw`"));
        }
        RawFormat::read(format).map_err(|why| self.fault(at, format!("run `{}`: {why}", self.name), "not a raw format"))
    }

    /// The bounds of the session options: tolerances above 0, a temperature above absolute zero,
    /// whole bounds of at least 1, and no `simparam` that shadows an option.
    fn check_options(&self) -> Result<(), Failure> {
        let keys = self.keys;
        let values = &keys.values;
        for (key, given) in [("reltol", values.reltol), ("abstol", values.abstol), ("vntol", values.vntol), ("trtol", values.trtol), ("resolution", values.resolution)] {
            self.positive(key, given)?;
        }
        if let Some(value) = values.temp
            && !(value.is_finite() && value > ABSOLUTE_ZERO)
        {
            let message = format!("run `{}`: `temp` must be greater than {ABSOLUTE_ZERO} (degrees Celsius), found {value}", self.name);
            return Err(self.fault(keys.at("temp"), message, "not above absolute zero"));
        }
        for (key, given) in [("ttol", values.ttol), ("dt_min", values.dt_min), ("fast_step", values.fast_step)] {
            self.finite_positive(key, given)?;
        }
        self.floor_under_ceiling()?;
        self.fast_step_within_steps()?;
        for (key, given) in [("maxrounds", values.maxrounds), ("maxmicro", values.maxmicro), ("max_steps", values.max_steps), ("threads", values.threads)] {
            if given == Some(0) {
                return Err(self.fault(keys.at(key), format!("run `{}`: `{key}` must be a whole number of at least 1, found 0", self.name), "less than 1"));
            }
        }
        if let Some((entry, _)) = values.simparam.iter().find(|(entry, _)| OPTION_NAMES.contains(&entry.as_str())) {
            let message = format!("run `{}`: `simparam` may not set `{entry}`: it has its own key and flag", self.name);
            return Err(self.fault(keys.name_at, message, "an option's name"));
        }
        Ok(())
    }

    /// The session options the run gives.
    fn options(&self) -> RequestOptions {
        let keys = self.keys;
        RequestOptions {
            reltol: keys.values.reltol,
            abstol: keys.values.abstol,
            vntol: keys.values.vntol,
            trtol: keys.values.trtol,
            temp: keys.values.temp,
            resolution: keys.values.resolution,
            maxrounds: keys.values.maxrounds,
            maxmicro: keys.values.maxmicro,
            max_steps: keys.values.max_steps,
            threads: keys.values.threads,
            ttol: keys.values.ttol,
            dt_min: keys.values.dt_min,
            fast: keys.values.fast,
            fast_step: keys.values.fast_step,
            nodeset: keys.values.nodeset.clone(),
            session_parameters: keys.values.simparam.clone(),
            time_point_rule: None,
            fusion: None,
            fusion_mode: None,
            table_file: keys.values.table_file.clone(),
            record_file: keys.values.record_file.clone(),
            cancel: None,
        }
    }

    /// The `dc` sweep: its four keys, with a step that is not 0 and points toward `to`.
    fn sweep(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let sweep = self.needed("sweep", &keys.values.sweep, "dc")?;
        let from = *self.needed("from", &keys.values.from, "dc")?;
        let to = *self.needed("to", &keys.values.to, "dc")?;
        let step = *self.needed("step", &keys.values.step, "dc")?;
        self.in_range(RequestAnalysis::Dc { sweep: sweep.clone(), from, to, step })
    }

    /// The frequency grid of an `ac`, a `noise` or an `sp` run: exactly one of `per_decade` and `points`.
    fn grid(&self, analysis: &str) -> Result<RequestGrid, Failure> {
        let keys = self.keys;
        // The article the analysis name takes in a message: "an `ac` run", "a `noise` run", "an `sp` run".
        let article = if matches!(analysis, "ac" | "sp") { "an" } else { "a" };
        match (keys.values.per_decade, keys.values.points) {
            (Some(n), None) if n > 0 => Ok(RequestGrid::PerDecade(n)),
            (None, Some(n)) if n > 0 => Ok(RequestGrid::Points(n)),
            (Some(_), None) | (None, Some(_)) => {
                let at = keys.at("per_decade").or(keys.at("points"));
                Err(self.fault(at, format!("run `{}`: `per_decade` or `points` must be greater than 0", self.name), "not greater than 0"))
            }
            (Some(_), Some(_)) => {
                let message = format!("run `{}`: {article} `{analysis}` run gives exactly one of `per_decade` and `points`, not both", self.name);
                Err(self.fault(keys.at("points").or(keys.name_at), message, "both grids"))
            }
            (None, None) => {
                let message = format!("run `{}`: {article} `{analysis}` run gives exactly one of `per_decade` and `points`", self.name);
                Err(self.fault(keys.name_at, message, "no grid"))
            }
        }
    }

    /// An `ac` or a `noise` run: a grid and a range.
    fn frequency(&self, analysis: &str) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let grid = self.grid(analysis)?;
        let from = *self.needed("from", &keys.values.from, analysis)?;
        let to = *self.needed("to", &keys.values.to, analysis)?;
        if analysis == "ac" {
            return self.in_range(RequestAnalysis::Ac { from, to, grid });
        }
        // the range is judged before `output` is asked for
        let noise = |output: String| RequestAnalysis::Noise { output, input: keys.values.input.clone(), from, to, grid };
        self.in_range(noise(String::new()))?;
        Ok(noise(self.needed("output", &keys.values.output, "noise")?.clone()))
    }

    /// An `sp` run: at least one port, a reference impedance above 0 for each, a grid and a range.
    fn scattering(&self, analysis: &str) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let ports = self.needed("ports", &keys.values.ports, "sp")?;
        if ports.is_empty() {
            return Err(self.fault(keys.at("ports").or(keys.name_at), format!("run `{}`: `ports` of an `sp` run must name at least one node", self.name), "empty"));
        }
        let z0 = self.impedances(ports.len())?;
        let grid = self.grid(analysis)?;
        let from = *self.needed("from", &self.keys.values.from, analysis)?;
        let to = *self.needed("to", &self.keys.values.to, analysis)?;
        self.in_range(RequestAnalysis::Sp { ports: ports.clone(), z0, from, to, grid })
    }

    /// The reference impedance of each of `count` ports: the one given for all, one for each, or 50 ohms.
    fn impedances(&self, count: usize) -> Result<Vec<f64>, Failure> {
        let Some(given) = &self.keys.values.z0 else { return Ok(vec![Rules::REFERENCE_IMPEDANCE; count]) };
        let at = self.keys.at("z0");
        if let Some(value) = given.iter().find(|value| !(value.is_finite() && **value > 0.0)) {
            let message = format!("run `{}`: `z0` must be a finite number greater than 0, found {value}", self.name);
            return Err(self.fault(at, message, "not finite and positive"));
        }
        match given.as_slice() {
            [one] => Ok(vec![*one; count]),
            each if each.len() == count => Ok(each.to_vec()),
            each => {
                let message = format!("run `{}`: `z0` gives {} impedances for {count} ports: give one for all, or one for each", self.name, each.len());
                Err(self.fault(at, message, "not one for each port"))
            }
        }
    }

    /// The Fourier table the run asks of `analysis`: a transient or a periodic run that spans one period of the fundamental,
    /// and a count of harmonics in range.
    fn fourier(&self, analysis: &RequestAnalysis) -> Result<Option<FourierRequest>, Failure> {
        let keys = self.keys;
        let Some(fundamental) = keys.values.fourier else {
            if keys.has("harmonics") {
                let message = format!("run `{}`: `harmonics` counts the harmonics of `fourier`, which the run does not give", self.name);
                return Err(self.fault(keys.at("harmonics"), message, "no `fourier`"));
            }
            return Ok(None);
        };
        let (span, spanning) = match analysis {
            RequestAnalysis::Transient { stop, from, .. } => (stop - from.unwrap_or(0.0), "`stop` less `from`"),
            RequestAnalysis::Pss { period, .. } => (*period, "`period`"),
            other => {
                let message = format!("run `{}`: `fourier` is not read by a `{}` run", self.name, other.name());
                return Err(self.fault(keys.at("fourier"), message, &format!("not a key of `{}`", other.name())));
            }
        };
        self.finite_positive("fourier", keys.values.fourier)?;
        let harmonics = self.harmonics()?;
        let period = 1.0 / fundamental;
        if span + Fourier::SPAN_SLACK * period < period {
            let [period, span] = Seconds::apart(period, span);
            let message = format!("run `{}`: one period of `fourier` is {period}, and {spanning} is only {span}", self.name);
            return Err(self.fault(keys.at("fourier"), message, "a period longer than the run"));
        }
        Ok(Some(FourierRequest { fundamental, harmonics }))
    }

    /// The harmonics of a Fourier table: 9 when not given, else a whole number from 1 to 99.
    fn harmonics(&self) -> Result<u32, Failure> {
        let most = FourierRequest::MOST_HARMONICS;
        match self.keys.values.harmonics {
            None => Ok(FourierRequest::DEFAULT_HARMONICS),
            Some(given) if (1..=most).contains(&given) => Ok(given),
            Some(given) => {
                let message = format!("run `{}`: `harmonics` must be a whole number from 1 to {most}, found {given}", self.name);
                Err(self.fault(self.keys.at("harmonics"), message, "out of range"))
            }
        }
    }

    /// A `tf` or a `pz` run: the source and the node.
    fn transfer(&self, analysis: &str) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let input = self.needed("input", &keys.values.input, analysis)?.clone();
        let output = self.needed("output", &keys.values.output, analysis)?.clone();
        Ok(if analysis == "tf" { RequestAnalysis::Tf { input, output } } else { RequestAnalysis::Pz { input, output } })
    }

    /// A `sens` run: at least one param to differentiate by.
    fn sensitivity(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        if !keys.has("wrt") {
            return Err(self.missing("wrt", "sens"));
        }
        let wrt = &keys.values.with_respect_to;
        if wrt.is_empty() {
            return Err(self.fault(keys.at("wrt").or(keys.name_at), format!("run `{}`: `wrt` must name at least one param", self.name), "empty"));
        }
        Ok(RequestAnalysis::Sensitivity { with_respect_to: wrt.clone() })
    }

    /// A `pss` run: a positive period and steps, and a `tstab` of at least 0.
    fn periodic(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let values = &keys.values;
        let period = *self.needed("period", &values.period, "pss")?;
        self.positive("period", values.period)?;
        self.positive("max_step", values.max_step)?;
        self.positive("print_step", values.print_step)?;
        self.a_tick_or_more("print_step", values.print_step)?;
        self.rows_within_limit(period)?;
        if let Some(value) = values.tstab
            && !(value.is_finite() && value >= 0.0)
        {
            return Err(self.fault(keys.at("tstab"), format!("run `{}`: `tstab` must be at least 0, found {value}", self.name), "negative"));
        }
        Ok(RequestAnalysis::Pss { period, tstab: values.tstab.unwrap_or(0.0), max_step: values.max_step, print_step: values.print_step })
    }

    /// A `transient` run: a positive `stop`, and a `from` inside `[0, stop)`.
    fn transient(&self) -> Result<RequestAnalysis, Failure> {
        let keys = self.keys;
        let values = &keys.values;
        let stop = *self.needed("stop", &values.stop, "transient")?;
        self.positive("stop", values.stop)?;
        self.positive("max_step", values.max_step)?;
        self.positive("print_step", values.print_step)?;
        self.a_tick_or_more("print_step", values.print_step)?;
        if let Some(from) = values.from
            && !(from >= 0.0 && from < stop)
        {
            let message = format!("run `{}`: `from` must be at least 0 and less than `stop` ({stop}), found {from}", self.name);
            return Err(self.fault(keys.at("from"), message, "outside [0, stop)"));
        }
        // with a table file the rows leave as they settle
        if values.table_file.is_none() {
            self.rows_within_limit(stop - values.from.unwrap_or(0.0))?;
        }
        Ok(RequestAnalysis::Transient { stop, max_step: values.max_step, print_step: values.print_step, from: values.from })
    }
}
