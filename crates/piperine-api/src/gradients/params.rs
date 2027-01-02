//! `GradientParams`: the keys `gradients` and `exclude_gradients` of a request, resolved against a design before anything
//! compiles.

use piperine_ir::{InstanceId, Ir};
use piperine_plan::{GradientReach, GradientReads};

use super::{GradientAvailability, NoGradientReason};
use crate::failure::Failure;
use crate::request::{RequestAnalysis, RunSpec};
use crate::session::{ParamPath, ParamTarget};

/// The params a request differentiates by, those of `gradients` or of the `wrt` of a `sens` run, and those it gives no gradient.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct GradientParams {
    /// The params of the key, in its order; each has a gradient.
    asked: Vec<ParamPath>,
    /// The params of `exclude_gradients`, which the metadata of the session says have none.
    excluded: Vec<ParamPath>,
}

impl GradientParams {
    /// Why a run with gradients takes no `set` after its start.
    pub(crate) const TWO_VALUES: &'static str = "a param with two values in one run has no single derivative";

    /// Why a run with gradients takes no force and no release.
    pub(crate) const CUT_OFF: &'static str = "a force cuts what it holds from the params";

    /// The keys of `spec` in `ir`: `E0801` for an entry of either that names no param, `E0809` with the reason for a param of
    /// `gradients` that has no gradient, `P0010` for `gradients` on an analysis that has none.
    pub(crate) fn of(ir: &Ir, spec: &RunSpec) -> Result<GradientParams, Failure> {
        let excluded = GradientParams::excluded(ir, spec)?;
        GradientParams::refuse_analysis(spec)?;
        // the walk of the design is for a request alone: a run with no gradient takes none
        if spec.differentiated().is_empty() {
            return Ok(GradientParams { asked: Vec::new(), excluded });
        }
        let reach = GradientReach::of(ir);
        let asked = spec.differentiated().iter().map(|entry| GradientParams::asked(ir, &reach, &excluded, entry)).collect::<Result<Vec<_>, Failure>>()?;
        GradientParams::refuse_repeated(spec, &asked)?;
        Ok(GradientParams { asked, excluded })
    }

    /// `P0010` for a param the key names twice, however each entry is written: its column would come twice under one name.
    fn refuse_repeated(spec: &RunSpec, asked: &[ParamPath]) -> Result<(), Failure> {
        let Some((_, path)) = asked.iter().enumerate().find(|(at, path)| asked[..*at].contains(path)) else { return Ok(()) };
        let key = match spec.analysis {
            RequestAnalysis::Sensitivity { .. } => "wrt",
            _ => "gradients",
        };
        let message = format!("run `{}`: `{key}` names `{}` twice; name each param once", spec.name, path.label());
        Err(Failure::Host { code: "P0010", message })
    }

    /// The params `exclude_gradients` names: `E0801` for an entry that names none. A param of an instance of a module with a
    /// result is fixed at elaboration and has no gradient to exclude.
    pub(crate) fn excluded(ir: &Ir, spec: &RunSpec) -> Result<Vec<ParamPath>, Failure> {
        let named = spec.exclude_gradients.iter().filter_map(|entry| GradientParams::named(ir, entry).transpose());
        named.collect()
    }

    /// The param `entry` names, whole or by one of its leaves; `None` for one that is fixed at elaboration.
    fn named(ir: &Ir, entry: &str) -> Result<Option<ParamPath>, Failure> {
        match ParamTarget::resolve(ir, ir.top().path(), entry, None) {
            Ok(target) => Ok(Some(target.param)),
            Err(Failure::Host { code: "E0803", .. }) => Ok(None),
            Err(refusal) => Err(refusal),
        }
    }

    /// The param of the entry `entry` of `gradients`, which has a gradient.
    fn asked(ir: &Ir, reach: &GradientReach, excluded: &[ParamPath], entry: &str) -> Result<ParamPath, Failure> {
        let Some(path) = GradientParams::named(ir, entry)? else {
            return Err(GradientParams::refusal(entry, NoGradientReason::Structural, ""));
        };
        let reason = match GradientParams::place(ir, &path) {
            _ if excluded.contains(&path) => GradientAvailability::None(NoGradientReason::Excluded),
            Some((instance, param)) => reach.param(instance, param).into(),
            None => return Err(Failure::Backend(format!("`{}` was resolved and is no param of the design", path.label()))),
        };
        match reason {
            GradientAvailability::Available => Ok(path),
            GradientAvailability::None(reason) => Err(GradientParams::refusal(&path.label(), reason, &path.instance)),
        }
    }

    /// `E0809` for the param `label` of `instance`.
    fn refusal(label: &str, reason: NoGradientReason, instance: &str) -> Failure {
        Failure::Host { code: "E0809", message: format!("`{label}` has no gradient: {}", reason.why(instance)) }
    }

    /// `P0010` for an analysis that computes no gradient. The rules of the keys refuse it first in a request read from a manifest
    /// or a command line; a host may write its request itself.
    fn refuse_analysis(spec: &RunSpec) -> Result<(), Failure> {
        if spec.gradients.is_empty() || spec.analysis.gives_gradients() {
            return Ok(());
        }
        let message = format!("run `{}`: `gradients` is not read by a `{}` run: `op`, `dc` and `transient` give gradients", spec.name, spec.analysis.name());
        Err(Failure::Host { code: "P0010", message })
    }

    /// The instance and the index in its body of the param at `path`.
    pub(crate) fn place(ir: &Ir, path: &ParamPath) -> Option<(InstanceId, u32)> {
        let instance = ir.instance_at(&path.instance)?;
        let index = instance.body().params().iter().position(|param| param.name == path.param)?;
        Some((instance.id(), index as u32))
    }

    /// What a build of `ir` differentiates against for these params: nothing for a request with none, whose build is that of a
    /// run without the key.
    pub(crate) fn reads(&self, ir: &Ir) -> GradientReads {
        if self.is_empty() {
            return GradientReads::default();
        }
        let places: Vec<(InstanceId, u32)> = self.asked.iter().filter_map(|path| GradientParams::place(ir, path)).collect();
        GradientReads::of(ir, &places)
    }

    /// Whether the run was asked for no gradient.
    pub(crate) fn is_empty(&self) -> bool {
        self.asked.is_empty()
    }

    /// The params the request gives no gradient.
    pub(crate) fn without(&self) -> &[ParamPath] {
        &self.excluded
    }

    /// The params, in the order of the key.
    pub(crate) fn paths(&self) -> &[ParamPath] {
        &self.asked
    }

    /// The full path of each param, in the order of the key.
    pub(crate) fn labels(&self) -> Vec<String> {
        self.asked.iter().map(ParamPath::label).collect()
    }

    /// `P0010` for `action`, which a run with gradients does not take, and `why`; nothing for a run without them.
    pub(crate) fn refuse(&self, action: &str, why: &str) -> Result<(), Failure> {
        if self.is_empty() {
            return Ok(());
        }
        Err(Failure::Host { code: "P0010", message: format!("{action} is refused in a run with `gradients`: {why}") })
    }
}
