//! `ResolvedRequest`: every name of a request resolved against a design, which costs no compile: a typo is refused before
//! `rustc` runs, whether the session is the first of its design or one of many.

use std::sync::Arc;

use piperine_ir::Ir;
use piperine_solver::prelude::NodeIdentifier;

use super::{ParamPath, ParamTarget, Session, Transfer};
use crate::failure::Failure;
use crate::gradients::{GradientParams, SignalNames};
use crate::noise::NoiseProbe;
use crate::probe::Probe;
use crate::record::Streams;
use crate::request::{RequestAnalysis, RunSpec};

/// What the names of a request stand for in a design.
pub(crate) struct ResolvedRequest<'r> {
    /// The columns of the result: the `print` entries, or the signals of the top the analysis can print.
    pub(super) probes: Vec<Probe>,
    /// The record streams the request keeps; every stream still, when the design links an extern device.
    pub(super) streams: Streams,
    /// The param a `dc` run sweeps.
    pub(super) swept: Option<ParamTarget>,
    /// The params given as numbers, in the order given.
    pub(super) params: Vec<(ParamTarget, f64)>,
    /// The params given as text, in the order given.
    pub(super) texts: Vec<(ParamTarget, &'r str)>,
    /// The nodes that seed an operating point, each with its value and its entry as given.
    pub(super) nodeset: Vec<(NodeIdentifier, f64, String)>,
    /// The source and the node of a `tf` or `pz` run.
    pub(super) transfer: Option<Transfer>,
    /// The params a `sens` run differentiates by.
    pub(super) with_respect_to: Vec<ParamPath>,
    /// What a `noise` run measures and refers to.
    pub(super) noise: Option<NoiseProbe>,
    /// The params the run differentiates by, each of which has a gradient.
    pub(crate) gradients: GradientParams,
}

impl<'r> ResolvedRequest<'r> {
    /// The names of `spec` in `ir`, whose `print` entries, or the signals of the top when it has none, are `probes` already
    /// (`Session::probes_of`).
    pub(crate) fn of(ir: &Arc<Ir>, spec: &'r RunSpec, probes: Vec<Probe>) -> Result<ResolvedRequest<'r>, Failure> {
        // the first: an analysis with no gradient is refused as such, whatever it names
        let gradients = GradientParams::of(ir, spec)?;
        let top = ir.top().path();
        let probes = if spec.print.is_empty() { Probe::printed_by_default(&spec.analysis, probes) } else { probes };
        SignalNames::refuse_long(ir, &probes, &gradients)?;
        let mut streams = Streams::of(ir.clone());
        // an extern device's streams are known once its library is open: `Session::bound` keeps the request's then
        if !streams.awaits_external() {
            streams.keep(&spec.streams)?;
        }
        let swept = Session::swept_of(ir, spec)?;
        let texts = spec.param_texts.iter().map(|(entry, text)| Ok((ParamTarget::resolve_text(ir, top, entry)?, text.as_str()))).collect::<Result<Vec<_>, Failure>>()?;
        let params = spec.params.iter().map(|(entry, value)| Ok((ParamTarget::resolve(ir, top, entry)?, *value))).collect::<Result<Vec<_>, Failure>>()?;
        let nodeset = Session::nodeset_of(ir, spec)?;
        let (transfer, with_respect_to) = Session::small_signal_of(ir, spec, &probes)?;
        let noise = match &spec.analysis {
            RequestAnalysis::Noise { output, input, .. } => Some(NoiseProbe::resolve(ir, top, output, input.as_deref())?),
            _ => None,
        };
        Ok(ResolvedRequest { probes, streams, swept, params, texts, nodeset, transfer, with_respect_to, noise, gradients })
    }
}
