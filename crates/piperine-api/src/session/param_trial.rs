//! `ParamTrial`: whether a value can be given to a param, asked before any point of a batch runs. The request's own params are
//! read as a session reads them, over a circuit that never runs, and no `where` is judged: what the trial refuses (a text no
//! value of the param's type, a derived param, a param nothing holds) no `where` decides, so it is an error of the request and
//! not of a point.

use piperine_solver::prelude::CircuitInstance;

use super::{JointParams, ParamTarget, Session};
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::fusion::FusionDecision;
use crate::host_value::HostValue;
use crate::leaf_input::LeafInput;
use crate::param_text::ParamText;
use crate::params::Params;
use crate::pins::FittedPins;
use crate::request::RunSpec;

/// The params of a request, read and not written.
pub(crate) struct ParamTrial<'d> {
    /// The design.
    design: &'d CompiledDesign,
    /// A circuit of it, whose pins say what each param holds.
    circuit: CircuitInstance,
    /// The value of every param, the request's taken in.
    params: Params,
    /// The param the `dc` analysis of the request sweeps.
    swept: Option<ParamTarget>,
}

impl<'d> ParamTrial<'d> {
    /// The params of `spec` on `design`, which is its design. A name or a value of `spec` that cannot be read is the refusal the
    /// session of `spec` gives; a `where` its values make false is not, for a point may give the values that keep it.
    pub(crate) fn of(design: &'d CompiledDesign, spec: &RunSpec) -> Result<ParamTrial<'d>, Failure> {
        let request = design.resolved(spec)?;
        if let Some(swept) = &request.swept {
            swept.param.refuse_structural(design.ir(), design.compiled().external_structure())?;
        }
        let fusion = FusionDecision::of(&spec.options, design.ir()).with_gradients(!spec.differentiated().is_empty()).choice(&spec.options);
        let circuit = Session::circuit_of(design, &spec.options, fusion)?;
        let mut joint = JointParams::of(design.ir(), design.compiled());
        joint.request(&request)?;
        let params = joint.commit(design.compiled(), &mut FittedPins(&circuit))?;
        Ok(ParamTrial { design, circuit, params, swept: request.swept })
    }

    /// The value of every param of the design with those of the request.
    pub(crate) fn params(&self) -> &Params {
        &self.params
    }

    /// Whether a point may give `value` to the param at `path`: `E0801` for a path of no param, `E0802` for a value its type does
    /// not hold and for a param that is not written, `P0010` for the param the `dc` analysis sweeps, whose points would write
    /// over it.
    pub(crate) fn takes(&self, path: &str, value: &HostValue) -> Result<(), Failure> {
        let ir = self.design.ir();
        let target = match value {
            HostValue::Real(_) => ParamTarget::resolve(ir, ir.top().path(), path)?,
            _ => ParamTarget::resolve_text(ir, ir.top().path(), path)?,
        };
        // the value of a point is written over by a sweep of the same leaf, or of the whole param it is a part of
        if self.swept.as_ref().is_some_and(|swept| swept.covers(&target) || target.covers(swept)) {
            let message = format!("`{path}` names `{}`, the param the `dc` analysis itself sweeps: the analysis would write over the value of the point", target.param.label());
            return Err(Failure::Host { code: "P0010", message });
        }
        if target.param.fixes_design(ir) {
            return self.reads_structural(&target, value);
        }
        let mut joint = JointParams::over(ir, self.params.clone());
        joint.value(path, value)?;
        joint.commit(self.design.compiled(), &mut FittedPins(&self.circuit)).map(drop)
    }

    /// Whether `value` is one the param `target`, whose value the elaboration takes, reads: the elaborator takes it, and no pin.
    fn reads_structural(&self, target: &ParamTarget, value: &HostValue) -> Result<(), Failure> {
        Session::refuse_kind(self.design.ir(), &self.params, target, value)?;
        let (instance, param) = (target.param.instance.as_str(), target.param.param.as_str());
        match (&target.leaf, value) {
            (Some(leaf), HostValue::Real(real)) => self.params.leaf_change(instance, param, leaf, &LeafInput::Number(*real)).map(drop),
            (Some(leaf), other) => self.params.leaf_change(instance, param, leaf, &LeafInput::Text(other.shown())).map(drop),
            (None, HostValue::Real(real)) => target.param.refuse_unfit_number(self.design.ir(), &self.params, *real),
            (None, other) => ParamText::read(self.design.ir(), &target.param, &other.shown()).map(drop),
        }
    }
}
