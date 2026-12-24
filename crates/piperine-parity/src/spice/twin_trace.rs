//! A twin run alone, with no oracle: its transient read as a waveform of one node, its small-signal response, the currents
//! of its sources at the operating point, or the output density of one noise source. The tests that hold a value of the
//! twin against an exact answer, where ngspice-47 is itself inaccurate (design §6.5), and the statistics tests read it.

use std::path::Path;

use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalysisContext, NodeIdentifier, NoiseAnalysisOptions, Reentry, TransientAnalysisOptions};

use crate::bench::Bench;
use crate::waveform::Waveform;

/// The transient of one twin file.
pub struct TwinTrace {
    bench: Bench,
}

/// One noise source of one instance, read at an output over a sweep: what [`TwinTrace::noise_density`] reads.
pub struct TwinNoiseProbe<'a> {
    /// The output node.
    pub output: &'a str,
    /// The input source of the sweep.
    pub input: &'a str,
    /// The instance whose source is read.
    pub instance: &'a str,
    /// The name of the noise source of the instance.
    pub source: &'a str,
    /// The logarithmic sweep: from and to [Hz], and its points.
    pub sweep: (f64, f64, usize),
}

impl TwinTrace {
    /// The twin at `path`, elaborated and compiled, labelled `label` in a failure.
    pub fn load(label: &str, path: impl AsRef<Path>) -> TwinTrace {
        TwinTrace { bench: Bench::load_file(label, path.as_ref()) }
    }

    /// The waveform of the node `node` of the top module over a transient to `stop` whose step is capped at `step`. No step but
    /// the last carries a re-entry state: the run is read once, so a long one holds its values and not a circuit state per step.
    pub fn waveform(&mut self, node: &str, stop: f64, step: f64) -> Waveform {
        self.waveforms(&[node.to_string()], stop, step).remove(0)
    }

    /// The waveforms of the nodes `nodes` of the top module over one transient, as [`waveform`](Self::waveform) runs it.
    pub fn waveforms(&mut self, nodes: &[String], stop: f64, step: f64) -> Vec<Waveform> {
        let mut options = TransientAnalysisOptions::new(stop, step / 4.0).with_reentry(Reentry::LastStep);
        options.max_time_step = step / 2.0;
        let result = self.bench.circuit().transient(options, AnalysisContext::default()).expect("transient").solve().expect("the transient of the twin solves");
        let times: Vec<f64> = result.iter().map(|moment| moment.time()).collect();
        nodes
            .iter()
            .map(|node| {
                let identifier = self.bench.node(node);
                let values: Vec<f64> = result.iter().map(|moment| moment.get_node(&identifier).expect("the node has a value in every step")).collect();
                Waveform::new(times.clone(), values)
            })
            .collect()
    }

    /// The small-signal response of the node `node` over a logarithmic sweep of `steps` points from `start` to `stop` hertz,
    /// as `(frequency, magnitude, phase)` with the phase in radians.
    pub fn response(&mut self, node: &str, start: f64, stop: f64, steps: usize) -> Vec<(f64, f64, f64)> {
        let options = AcSweepAnalysisOptions { start_frequency: start, stop_frequency: stop, steps, logarithmic: true };
        let sweep = self.bench.circuit().ac(AnalysisContext::default()).expect("ac").solve_sweep(options).expect("the sweep of the twin solves");
        let identifier = self.bench.node(node);
        sweep
            .iter()
            .map(|step| {
                let value = step.get_node(&identifier).expect("the node has a value at every frequency");
                (step.frequency, value.norm(), value.arg())
            })
            .collect()
    }

    /// Sets the param `param` of the instance `instance` of the top module, for the next run.
    pub fn set(&mut self, instance: &str, param: &str, value: f64) {
        self.bench.set(instance, param, value);
    }

    /// The potential of the node `node` of the top module at the operating point.
    pub fn node_voltage(&mut self, node: &str) -> f64 {
        let identifier = self.bench.node(node);
        let solved = self.bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point of the twin solves");
        solved.get_node(&identifier).expect("the node has a value")
    }

    /// The currents of the source instances `sources` of the top module at the operating point, in their order.
    pub fn source_currents(&mut self, sources: &[&str]) -> Vec<f64> {
        let solved = self.bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point of the twin solves");
        sources.iter().map(|source| solved.get_branch(self.bench.source(source)).expect("the source has a current")).collect()
    }

    /// The output power density of the noise source `probe.source` of the instance `probe.instance` at the node
    /// `probe.output`, over the logarithmic sweep `probe.sweep` whose input is the source `probe.input`, as
    /// `(frequency, density)` in V^2/Hz.
    pub fn noise_density(&mut self, probe: &TwinNoiseProbe<'_>) -> Vec<(f64, f64)> {
        let (start, stop, steps) = probe.sweep;
        let sweep_options = AcSweepAnalysisOptions { start_frequency: start, stop_frequency: stop, steps, logarithmic: true };
        let options = NoiseAnalysisOptions { sweep_options, output_node: self.bench.node(probe.output), reference_node: NodeIdentifier::Gnd, input_source_name: Some(self.bench.path(probe.input)), output_flow: None };
        let result = self.bench.circuit().noise(options, AnalysisContext::default()).expect("noise").solve().expect("the noise sweep of the twin solves");
        let element = self.bench.path(probe.instance);
        let contribution = result
            .contributions()
            .iter()
            .find(|contribution| contribution.element == element && contribution.source == probe.source)
            .unwrap_or_else(|| panic!("no noise source `{}` of `{element}`", probe.source));
        result.frequencies.iter().copied().zip(contribution.psd.iter().copied()).collect()
    }

    /// The values of `waveform` at `count` points `(index + offset) * step`.
    pub fn samples(waveform: &Waveform, step: f64, count: usize, offset: f64) -> Vec<f64> {
        (0..count).map(|index| waveform.at((index as f64 + offset) * step).expect("inside the run")).collect()
    }
}
