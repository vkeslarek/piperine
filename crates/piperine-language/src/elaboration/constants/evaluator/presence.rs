//! The presence probe (Part III §8.1.2): the variant tag of an `Option` (whether it is given) evaluated with the params left
//! unbound as unknowns. A param read while unbound gives an unknown value, which no form reads as a value: a condition, an
//! operator or a pattern that needs it faults, and the probe reports the params it read unbound, so the demand that runs it
//! (`evaluation/presence.rs`) binds them and runs it again. What only builds the payload of a given `Option` (the argument of
//! `Some`, the result of the function `map` applies, an argument of a call) is not needed for the tag, so a fault there makes an
//! unknown payload instead of ending the probe. A `let` of an `analog` block or of a reaction is read through its value and
//! the values assigned to it: the tag is known when they all have the same one.

use std::collections::BTreeSet;

use piperine_ir::{AggregateId, TypeConstant};

use super::kept_region::KeptRegion;
use super::{Bindings, CompositeKind, ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, PomResolution};

/// The state of one probe: the params read while unbound and the unknown values made.
#[derive(Debug, Default)]
pub(super) struct PresenceProbe {
    /// Each param read while unbound, once.
    read: BTreeSet<DeclarationId>,
    /// How many unknown values the probe has made.
    made: u32,
}

impl PresenceProbe {
    /// The index of the first unknown value: in the kept region, past every entry it holds, so no arena reads it as a
    /// composite and no scope reclaims it.
    const FIRST_UNKNOWN: u32 = KeptRegion::BIT | (1 << 30);
}

/// What one probe found: the tag, when the evaluation settled it, and the params it read while unbound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedTag {
    /// `Some(true)` for a given `Option`, `Some(false)` for `None`, `None` when the evaluation could not settle which.
    pub tag: Option<bool>,
    /// The params the evaluation read while they were unbound.
    pub unbound_reads: BTreeSet<DeclarationId>,
}

impl ConstEval<'_, '_> {
    /// The variant tag of the `Option` `expr` evaluated with the params of `bindings` bound and every other param unknown.
    pub fn probe_tag(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> ProbedTag {
        // a value the check made the `Some` of its `Option` parameter (§3.2.3) is given, whatever it holds
        if self.types.implicit_some(expr) {
            return ProbedTag { tag: Some(true), unbound_reads: BTreeSet::new() };
        }
        let outer = self.probe.replace(PresenceProbe::default());
        let outer_locals = std::mem::take(&mut self.locals);
        let value = self.fold(expr, bindings);
        let tag = value.ok().and_then(|value| self.composite_of(value)).filter(|composite| composite.kind == CompositeKind::Option).map(|composite| !composite.parts.is_empty());
        self.locals = outer_locals;
        let probe = std::mem::replace(&mut self.probe, outer).unwrap_or_default();
        ProbedTag { tag, unbound_reads: probe.read }
    }

    /// Binds `param` in `bindings` to the value its default has over them: the value a param holds where no placement binds
    /// it, an earlier param its default reads bound first the same way. Whether it has one (a param with no default, or one
    /// whose default reads the run, has none).
    pub fn bind_default(&mut self, param: DeclarationId, bindings: &mut Bindings) -> bool {
        let crate::pom::DeclarationKind::Param(data) = &self.design.declaration_data(param).kind else { return false };
        let Some(default) = data.default else { return false };
        loop {
            match self.tree(default, bindings) {
                Ok(super::ConstTree::Scalar(value)) => bindings.bind(param, value),
                // a composite param is read through its tree (`names.rs`); the handle beside it names no entry of the IR's arena
                Ok(tree) => bindings.bind_composite(param, TypeConstant::Aggregate(AggregateId(0)), tree),
                // an earlier param the default reads (§8.1.16): bound first, then the default again
                Err(ConstFault::UnboundParam { param: read, .. }) if read != param && bindings.get(read).is_none() && self.bind_default(read, bindings) => continue,
                Err(_) => return false,
            }
            return true;
        }
    }

    /// Whether a probe is running.
    pub(super) fn probing(&self) -> bool {
        self.probe.is_some()
    }

    /// A new unknown value, standing for the param `param` when it is the read of one.
    pub(super) fn unknown(&mut self, param: Option<DeclarationId>) -> TypeConstant {
        let Some(probe) = self.probe.as_mut() else { return TypeConstant::Aggregate(AggregateId(PresenceProbe::FIRST_UNKNOWN)) };
        probe.read.extend(param);
        let index = PresenceProbe::FIRST_UNKNOWN + probe.made;
        probe.made += 1;
        TypeConstant::Aggregate(AggregateId(index))
    }

    /// `result`, the payload of a given `Option` or an argument of a call: during a probe a fault there (one that does not leave
    /// the function) is an unknown value, since the tag does not read it; outside a probe it is `result`.
    pub(super) fn payload(&mut self, result: Result<TypeConstant, ConstFault>) -> Result<TypeConstant, ConstFault> {
        match result {
            Err(fault) if self.probing() && !matches!(fault, ConstFault::Leaves { .. }) => Ok(self.unknown(None)),
            other => other,
        }
    }

    /// The `let` `decl` of an `analog` block or a reaction read at `expr` during a probe: its value when nothing assigns it,
    /// an `Option` of the tag every value it takes has when they agree, a fault otherwise.
    pub(super) fn probed_local(&mut self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let dynamic = |what: &str| ConstFault::Dynamic { expression: expr, what: what.to_string() };
        let Some(values) = self.local_values(decl) else { return Err(dynamic("a local whose value is not one expression")) };
        if self.open_lets.contains(&decl) {
            return Err(dynamic("a local that reads itself"));
        }
        self.open_lets.push(decl);
        let outer = std::mem::take(&mut self.locals);
        let folded: Vec<Result<TypeConstant, ConstFault>> = values.iter().map(|value| self.fold(*value, bindings)).collect();
        self.locals = outer;
        self.open_lets.pop();
        let folded = folded.into_iter().collect::<Result<Vec<_>, _>>()?;
        if let [only] = folded.as_slice() {
            return Ok(*only);
        }
        let tags: BTreeSet<Option<bool>> = folded.iter().map(|value| self.composite_of(*value).filter(|composite| composite.kind == CompositeKind::Option).map(|composite| !composite.parts.is_empty())).collect();
        match tags.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(true)] => {
                let payload = self.unknown(None);
                Ok(self.make(CompositeKind::Option, vec![payload]))
            }
            [Some(false)] => Ok(self.make(CompositeKind::Option, Vec::new())),
            _ => Err(dynamic("a local whose values differ by the flow")),
        }
    }

    /// The values the local `decl` takes: the value of the `let` that binds it by name, then the value of each plain
    /// assignment to it. `None` for a local bound by a pattern, with no value, or changed by a compound assignment.
    fn local_values(&self, decl: DeclarationId) -> Option<Vec<BodyExpressionId>> {
        let initial = (0..self.design.statement_count()).map(|index| BodyStatementId(index as u32)).find_map(|statement| match &self.design.statement_node(statement).kind {
            BodyStatementKind::Let { pattern, initial_value, .. } if matches!(&self.design.pattern_node(*pattern).kind, BodyPatternKind::Identifier { binding, sub: None, .. } if *binding == decl) => Some(*initial_value),
            _ => None,
        })??;
        let mut values = vec![initial];
        for index in 0..self.design.expression_count() {
            let BodyExpressionKind::Assign { op, left, right } = &self.design.expression_node(BodyExpressionId(index as u32)).kind else { continue };
            let target = self.design.same_value(*left);
            let BodyExpressionKind::Path(path) = &self.design.expression_node(target).kind else { continue };
            if self.design.path_node(*path).segments.last().map(|segment| segment.resolution) != Some(PomResolution::Declaration(decl)) {
                continue;
            }
            if op.is_some() {
                return None;
            }
            values.push(*right);
        }
        Some(values)
    }
}
