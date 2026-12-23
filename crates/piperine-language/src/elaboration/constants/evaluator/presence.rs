//! The presence probe (Part III §8.1.2): the variant tag of an `Option` (whether it is given) evaluated with what the probe does
//! not know as unknowns: a param left unbound, a value input no caller settles, a value only the run gives. One rule reads an
//! unknown: it is only carried (into the payload of `Some`, an argument of a call, a `let` or an assignment, the binder of a
//! pattern) and never read as a value. Every other read of one (what `fold` gives any other form, a comparison of parts, a
//! pattern that tests it) faults with the fault that made it, naming the param it stands for. A branch whose condition or
//! scrutinee faults so runs every arm it may take (`open_branches.rs`), and the params read as values on some path are the ones
//! that decide the tag. What only builds the payload of a given `Option` (the argument of `Some`, the result of the function
//! `map` applies, an argument of a call) is not needed for the tag, so a fault there makes an unknown payload and a read there
//! decides nothing. A `let` of an `analog` block or of a reaction, bound by name or by a pattern, is read through its value and
//! the values assigned to it: the tag is known when they all have the same one; a local whose values differ by the flow is a
//! form the probe does not follow yet, refused by name (GAPS L111). A value input stands for its caller's argument, an
//! `Option` of the tag the demand settled for it (the argument map of the placements).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{AggregateId, TypeConstant};

use super::kept_region::KeptRegion;
use super::{Bindings, CompositeKind, ConstEval, ConstFault};
use crate::refusal::forms::ValueForm;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyStatementId, BodyStatementKind, DeclarationId, PatternId, PomResolution};

/// The state of one probe: the unknown values made and the params read as values on some path.
#[derive(Debug, Default)]
pub(super) struct PresenceProbe {
    /// The fault each unknown value stands for, by the order it was made: the read of an unbound param, of the run, or of a
    /// form the probe does not follow.
    stands_for: Vec<ConstFault>,
    /// Whether the next `fold` carries its value (a payload, an argument, a `let`) rather than reads it.
    carry: bool,
    /// The tag of each value input whose caller's argument the demand read first, or why it is not settled.
    inputs: BTreeMap<DeclarationId, Result<bool, ConstFault>>,
    /// Each param read as a value where it decides which way the evaluation goes, in the order met.
    pub(super) deciding: Vec<DeclarationId>,
    /// How many branches the probe has explored past an unknown.
    pub(super) branches_opened: u32,
}

impl PresenceProbe {
    /// The index of the first unknown value: in the kept region, past every entry it holds, so no arena reads it as a
    /// composite and no scope reclaims it.
    const FIRST_UNKNOWN: u32 = KeptRegion::BIT | (1 << 30);
}

/// What one probe found: the tag, or why the evaluation could not settle it, and the params read as values on some path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedTag {
    /// `Ok(true)` for a given `Option`, `Ok(false)` for `None`, else the fault that left it unknown: a read of the run
    /// (`Dynamic`), of an unbound param, or a form the probe does not follow (`Refused`).
    pub tag: Result<bool, ConstFault>,
    /// The params read as values where they decide which way the evaluation goes, on some path.
    pub deciding: BTreeSet<DeclarationId>,
    /// The payload of a given `Option` when the evaluation knows it as one real number (no unknown, no aggregate).
    pub payload: Option<TypeConstant>,
}

impl ConstEval<'_, '_> {
    /// The variant tag of the `Option` `expr` evaluated with the params of `bindings` bound and every other param unknown, each
    /// value input of `inputs` an `Option` of the tag given there (or unknown by the fault given there).
    pub fn probe_tag(&mut self, expr: BodyExpressionId, bindings: &Bindings, inputs: &BTreeMap<DeclarationId, Result<bool, ConstFault>>) -> ProbedTag {
        // a value the check made the `Some` of its `Option` parameter (§3.2.3) is given, whatever it holds
        if self.types.implicit_some(expr) {
            return ProbedTag { tag: Ok(true), deciding: BTreeSet::new(), payload: None };
        }
        let outer = self.probe.replace(PresenceProbe { inputs: inputs.clone(), ..PresenceProbe::default() });
        let outer_locals = std::mem::take(&mut self.locals);
        let (tag, payload) = match self.fold(expr, bindings) {
            Ok(value) => match self.composite_of(value).filter(|composite| composite.kind == CompositeKind::Option).map(|composite| composite.parts.first().copied()) {
                Some(part) => (Ok(part.is_some()), part.filter(|part| matches!(part, TypeConstant::Real(_)))),
                None => (Err(ConstFault::internal(expr, "a presence probe of a value that is no `Option`")), None),
            },
            Err(fault) => {
                self.decided_by(&fault);
                (Err(fault), None)
            }
        };
        self.locals = outer_locals;
        let probe = std::mem::replace(&mut self.probe, outer).unwrap_or_default();
        ProbedTag { tag, deciding: probe.deciding.into_iter().collect(), payload }
    }

    /// Whether a probe is running.
    pub(super) fn probing(&self) -> bool {
        self.probe.is_some()
    }

    /// A new unknown value standing for `fault`, the read the probe could not make; outside a probe the fault is the answer.
    pub(super) fn unknown_from(&mut self, fault: ConstFault) -> TypeConstant {
        let Some(probe) = self.probe.as_mut() else { return TypeConstant::Aggregate(AggregateId(PresenceProbe::FIRST_UNKNOWN)) };
        let index = PresenceProbe::FIRST_UNKNOWN + probe.stands_for.len() as u32;
        probe.stands_for.push(fault);
        TypeConstant::Aggregate(AggregateId(index))
    }

    /// The value the value input `decl` no caller bound stands for in a probe: an `Option` of the tag the demand settled for
    /// its caller's argument, its payload a value the probe does not follow, or an unknown by the fault that left it unsettled.
    pub(super) fn unknown_input(&mut self, expr: BodyExpressionId, decl: DeclarationId) -> TypeConstant {
        let given = self.probe.as_ref().and_then(|probe| probe.inputs.get(&decl).cloned());
        match given {
            Some(Ok(true)) => {
                let payload = self.unknown_from(Self::not_followed(expr, "the value a caller gives a value input"));
                self.make(CompositeKind::Option, vec![payload])
            }
            Some(Ok(false)) => self.make(CompositeKind::Option, Vec::new()),
            Some(Err(fault)) => self.unknown_from(fault),
            None => self.unknown_from(Self::not_followed(expr, "a value input no caller settles")),
        }
    }

    /// The refusal of a form the probe does not follow yet, `what` naming it (GAPS L111).
    pub(super) fn not_followed(expr: BodyExpressionId, what: &str) -> ConstFault {
        ConstFault::refused_with(expr, ValueForm::PresenceReadThroughFormProbeDoesNotFollow, [what.to_string()])
    }

    /// The fault `value` stands for when it is an unknown of the probe running.
    fn unknown_of(&self, value: TypeConstant) -> Option<&ConstFault> {
        let probe = self.probe.as_ref()?;
        let TypeConstant::Aggregate(id) = value else { return None };
        let index = id.0.checked_sub(PresenceProbe::FIRST_UNKNOWN)?;
        probe.stands_for.get(index as usize)
    }

    /// The one rule of the probe: `value`, read as a value at `expr`, is no unknown; reading one faults with the fault it
    /// stands for, a read of a param naming it at `expr`. Outside a probe every value is read.
    pub(super) fn read_known(&self, expr: BodyExpressionId, value: TypeConstant) -> Result<(), ConstFault> {
        match self.unknown_of(value) {
            None => Ok(()),
            Some(ConstFault::UnboundParam { param, .. }) => Err(ConstFault::UnboundParam { expression: expr, param: *param }),
            Some(fault) => Err(fault.clone()),
        }
    }

    /// `expr` folded as a value that is carried, not read (a payload, an argument, a `let`): an unknown passes.
    pub(super) fn carried(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if let Some(probe) = self.probe.as_mut() {
            probe.carry = true;
        }
        self.fold(expr, bindings)
    }

    /// Whether the `fold` being opened carries its value; the next one reads again.
    pub(super) fn take_carry(&mut self) -> bool {
        self.probe.as_mut().is_some_and(|probe| std::mem::take(&mut probe.carry))
    }

    /// What `build` gives as the payload of a given `Option` or an argument of a call: during a probe the tag does not read it,
    /// so a fault there (one that does not leave the function) is an unknown value standing for it, and a param read while it
    /// is built decides nothing; outside a probe it is what `build` gives.
    pub(super) fn payload_of(&mut self, build: impl FnOnce(&mut Self) -> Result<TypeConstant, ConstFault>) -> Result<TypeConstant, ConstFault> {
        let mark = self.probe.as_ref().map(|probe| probe.deciding.len());
        let result = build(self);
        let Some(mark) = mark else { return result };
        if let Some(probe) = self.probe.as_mut() {
            probe.deciding.truncate(mark);
        }
        match result {
            Err(fault) if !matches!(fault, ConstFault::Leaves { .. }) => Ok(self.unknown_from(fault)),
            other => other,
        }
    }

    /// The `let` `decl` of an `analog` block or a reaction read at `expr` during a probe: its value when nothing assigns it,
    /// the value every value it takes has when they are one, an `Option` of their tag when they agree on it; a form the probe
    /// does not follow otherwise.
    pub(super) fn probed_local(&mut self, expr: BodyExpressionId, decl: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let Some(values) = self.local_values(decl) else { return Err(Self::not_followed(expr, "a local with no value, or changed by a compound assignment")) };
        if self.open_lets.contains(&decl) {
            return Err(Self::not_followed(expr, "a local that reads itself"));
        }
        self.open_lets.push(decl);
        let outer = std::mem::take(&mut self.locals);
        let folded: Vec<Result<TypeConstant, ConstFault>> = values.iter().map(|(pattern, value)| self.local_value(decl, *pattern, *value, bindings)).collect();
        self.locals = outer;
        self.open_lets.pop();
        let folded = folded.into_iter().collect::<Result<Vec<_>, _>>()?;
        if folded.iter().all(|value| *value == folded[0]) {
            return Ok(folded[0]);
        }
        let tags: BTreeSet<Option<bool>> = folded.iter().map(|value| self.composite_of(*value).filter(|composite| composite.kind == CompositeKind::Option).map(|composite| !composite.parts.is_empty())).collect();
        let differs = Self::not_followed(expr, "a local whose values differ by the flow");
        match tags.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(true)] => {
                let payload = self.unknown_from(differs);
                Ok(self.make(CompositeKind::Option, vec![payload]))
            }
            [Some(false)] => Ok(self.make(CompositeKind::Option, Vec::new())),
            _ => Err(differs),
        }
    }

    /// The value `value` gives the local `decl`: itself, or, under the `let` pattern `pattern`, the part the pattern binds to
    /// `decl` (a tuple or a struct destructured).
    fn local_value(&mut self, decl: DeclarationId, pattern: Option<PatternId>, value: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let folded = self.carried(value, bindings)?;
        let Some(pattern) = pattern else { return Ok(folded) };
        self.taken_part(decl, pattern, folded, value, bindings)
    }

    /// The part of `folded`, the value of `value`, that `pattern` binds to `decl`.
    pub(super) fn taken_part(&mut self, decl: DeclarationId, pattern: PatternId, folded: TypeConstant, value: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if !self.matches(pattern, folded, value, bindings)? {
            return Err(ConstFault::panicked(value, "a `let` whose pattern does not match its value"));
        }
        self.locals.get(&decl).copied().ok_or_else(|| ConstFault::internal(value, "a `let` pattern that does not bind the local it names"))
    }

    /// The values the local `decl` takes: the value of the `let` that binds it (by name, or by a pattern, which is kept to take
    /// its part), then the value of each plain assignment to it. `None` for a local with no value, or changed by a compound
    /// assignment.
    fn local_values(&self, decl: DeclarationId) -> Option<Vec<(Option<PatternId>, BodyExpressionId)>> {
        let initial = (0..self.design.statement_count()).map(|index| BodyStatementId(index as u32)).find_map(|statement| match &self.design.statement_node(statement).kind {
            BodyStatementKind::Let { pattern, initial_value, .. } if self.design.pattern_bindings(*pattern).contains(&decl) => {
                let by_name = matches!(&self.design.pattern_node(*pattern).kind, BodyPatternKind::Identifier { binding, sub: None, .. } if *binding == decl);
                Some(initial_value.map(|value| ((!by_name).then_some(*pattern), value)))
            }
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
            values.push((None, *right));
        }
        Some(values)
    }
}
