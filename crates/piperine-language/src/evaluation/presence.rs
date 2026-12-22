//! Whether an `Option` is given, evaluated with the params it does not know as unknowns (Part III §8.1.2, the residual mode
//! asked for a tag only). Elaboration knows every structural param of the instance: the tag is settled by one probe, or not
//! settled before the run. The checker knows no instance: it binds a param only when the probe read it to reach the tag, to
//! the value the param holds by default, until the tag is known, and then drops each param the tag does not need. What is
//! left are the params the tag depends on, which are structural; a payload (`Some(k * w)`, the function `map` applies) is
//! never needed for the tag, so the params only it reads are not. A value input read in the expression stands for its
//! caller's argument: the demand settles that argument's tag first and gives it in `inputs` (the argument map).

use std::collections::{BTreeMap, BTreeSet};

use crate::elaboration::{Bindings, ConstEval};
use crate::pom::{BodyExpressionId, DeclarationId};

/// The presence of one `Option` expression, read by the evaluator's engine.
pub struct Presence<'e, 'd, 't> {
    /// The engine the probes run on.
    engine: &'e mut ConstEval<'d, 't>,
}

impl<'e, 'd, 't> Presence<'e, 'd, 't> {
    /// The reads of presence that run on `engine`.
    pub fn over(engine: &'e mut ConstEval<'d, 't>) -> Self {
        Presence { engine }
    }

    /// Whether `expression` is given where `bindings` holds the params known and `inputs` the tag of each value input whose
    /// caller's argument is settled: `None` when the tag reads what they do not give.
    pub fn settled(&mut self, expression: BodyExpressionId, bindings: &Bindings, inputs: &BTreeMap<DeclarationId, bool>) -> Option<bool> {
        self.engine.probe_tag(expression, bindings, inputs).tag
    }

    /// The params the tag of `expression` depends on, each bound when the probe needs it to the value `value_of` gives it
    /// over the params bound so far, each value input of `inputs` an `Option` of the tag given there. `None` when no such
    /// binding settles the tag (it reads the run, or a param `value_of` has no value for).
    pub fn depends_on(&mut self, expression: BodyExpressionId, inputs: &BTreeMap<DeclarationId, bool>, value_of: &mut dyn FnMut(&mut ConstEval<'d, 't>, DeclarationId, &mut Bindings) -> bool) -> Option<BTreeSet<DeclarationId>> {
        let (_, bindings, bound) = self.bound_until_settled(expression, inputs, value_of)?;
        Some(self.needed(expression, inputs, bindings, bound))
    }

    /// The tag of `expression` once the params it reads are bound as `depends_on` binds them; `None` when no such binding
    /// settles it.
    pub fn tag_by(&mut self, expression: BodyExpressionId, inputs: &BTreeMap<DeclarationId, bool>, value_of: &mut dyn FnMut(&mut ConstEval<'d, 't>, DeclarationId, &mut Bindings) -> bool) -> Option<bool> {
        self.bound_until_settled(expression, inputs, value_of).map(|(tag, _, _)| tag)
    }

    /// The tag of `expression`, the bindings that settle it and the params bound there: each param the probe read unbound is
    /// bound by `value_of` and the probe runs again, until the tag is known. `None` when a probe reads no new param and the
    /// tag is still unknown, or `value_of` has no value for one.
    fn bound_until_settled(&mut self, expression: BodyExpressionId, inputs: &BTreeMap<DeclarationId, bool>, value_of: &mut dyn FnMut(&mut ConstEval<'d, 't>, DeclarationId, &mut Bindings) -> bool) -> Option<(bool, Bindings, BTreeSet<DeclarationId>)> {
        let mut bindings = Bindings::new();
        let mut bound: BTreeSet<DeclarationId> = BTreeSet::new();
        loop {
            let probed = self.engine.probe_tag(expression, &bindings, inputs);
            if let Some(tag) = probed.tag {
                return Some((tag, bindings, bound));
            }
            let needed: Vec<DeclarationId> = probed.unbound_reads.difference(&bound).copied().collect();
            if needed.is_empty() {
                return None;
            }
            for param in needed {
                if !value_of(self.engine, param, &mut bindings) {
                    return None;
                }
                bound.insert(param);
            }
        }
    }

    /// Of `bound`, the params the tag still needs: each is unbound in turn, and kept only when the tag is no longer settled.
    fn needed(&mut self, expression: BodyExpressionId, inputs: &BTreeMap<DeclarationId, bool>, mut bindings: Bindings, bound: BTreeSet<DeclarationId>) -> BTreeSet<DeclarationId> {
        let mut needed = BTreeSet::new();
        for param in bound {
            let mut trial = bindings.clone();
            trial.unbind(param);
            if self.engine.probe_tag(expression, &trial, inputs).tag.is_some() {
                bindings = trial;
            } else {
                needed.insert(param);
            }
        }
        needed
    }
}
