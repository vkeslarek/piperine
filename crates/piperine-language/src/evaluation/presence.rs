//! Whether an `Option` is given, evaluated with what the evaluator does not know as unknowns (Part III §8.1.2, the residual
//! mode asked for a tag only). Elaboration knows every structural param of the instance: the tag is settled by one probe, or
//! the probe says why not (it reads the run, or a form it does not follow). The checker knows no instance: the params that
//! decide the tag are the ones the probe reads as values on some path, every branch past an unknown explored; a payload
//! (`Some(k * w)`, the function `map` applies) is never needed for the tag, so the params only it reads are not. A value input
//! read in the expression stands for its caller's argument: the demand reads that argument's tag first and gives it in
//! `inputs` (the argument map).

use std::collections::{BTreeMap, BTreeSet};

use crate::elaboration::{Bindings, ConstEval, ConstFault, ProbedTag};
use crate::pom::{BodyExpressionId, DeclarationId};

/// The tag of each value input whose caller's argument was read first, or why it is not settled.
pub type InputTags = BTreeMap<DeclarationId, Result<bool, ConstFault>>;

/// The presence of one `Option` expression, read by the evaluator's engine.
pub struct Presence<'e, 'd, 't> {
    /// The engine the probes run on.
    engine: &'e mut ConstEval<'d, 't>,
}

/// What decides whether one `Option` is given, as the checker reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deciding {
    /// The params read as values where they decide which way the evaluation goes, on some path.
    pub params: BTreeSet<DeclarationId>,
    /// Whether the probe met a form it does not apply, so other params may decide as well.
    pub refused: bool,
}

impl<'e, 'd, 't> Presence<'e, 'd, 't> {
    /// The reads of presence that run on `engine`.
    pub fn over(engine: &'e mut ConstEval<'d, 't>) -> Self {
        Presence { engine }
    }

    /// Whether `expression` is given where `bindings` holds the params known and `inputs` the tag of each value input read in
    /// it (the fault that left it unsettled otherwise), with its payload when the probe knows it as one scalar.
    pub fn settled(&mut self, expression: BodyExpressionId, bindings: &Bindings, inputs: &InputTags) -> ProbedTag {
        self.engine.probe_tag(expression, bindings, inputs)
    }

    /// The params that decide whether `expression` is given, every param unknown and each value input of `inputs` as given.
    pub fn deciding(&mut self, expression: BodyExpressionId, inputs: &InputTags) -> Deciding {
        let probed = self.engine.probe_tag(expression, &Bindings::new(), inputs);
        Deciding { params: probed.deciding, refused: matches!(probed.tag, Err(ConstFault::Refused { .. })) }
    }
}
