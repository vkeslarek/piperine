//! The presence probe (Part III §8.1.2): the variant tag of an `Option` (whether it is given) evaluated with what the probe does
//! not know as unknowns: a param left unbound, a value input no caller settles, a value only the run gives. One rule reads an
//! unknown: it is only carried (into the payload of `Some`, an argument of a call, a `let` or an assignment, the binder of a
//! pattern) and never read as a value. Every other read of one (what `fold` gives any other form, a comparison of parts, a
//! pattern that tests it) faults with the fault that made it, naming the param it stands for. A branch whose condition or
//! scrutinee faults so runs every arm it may take (`open_branches.rs`), and the params read as values on some path are the ones
//! that decide the tag. What only builds the payload of a given `Option` (the argument of `Some`, the result of the function
//! `map` applies, an argument of a call) is not needed for the tag, so a fault there makes an unknown payload and a read there
//! decides nothing. A local of an `analog` block, of a reaction or of a function holds what the flow that reaches the read left in
//! it (`flow_reads.rs`). A value input stands for its caller's argument, an `Option` of the tag and the payload the demand settled
//! for it (the argument map of the placements), and a parameter of a function expanded where it is called for the argument.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{AggregateId, TypeConstant};

use super::kept_region::KeptRegion;
use super::{Bindings, CompositeKind, ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::CheckedType;

/// The state of one probe: the unknown values made and the params read as values on some path.
#[derive(Debug, Default)]
pub(super) struct PresenceProbe {
    /// The value each `let` of a behaviour block read so far has (`flow_reads.rs`), with what its evaluation recorded.
    pub(super) lets: BTreeMap<DeclarationId, ProbedLet>,
    /// The fault each unknown value stands for, by the order it was made: the read of an unbound param, of the run, or of a
    /// form the probe does not follow.
    stands_for: Vec<ConstFault>,
    /// Whether the next `fold` carries its value (a payload, an argument, a `let`) rather than reads it.
    carry: bool,
    /// Each value input whose caller's argument the demand read first.
    inputs: BTreeMap<DeclarationId, GivenInput>,
    /// Each param read as a value where it decides which way the evaluation goes, in the order met.
    pub(super) deciding: Vec<DeclarationId>,
    /// How many branches the probe has explored past an unknown.
    pub(super) branches_opened: u32,
    /// How deep the calls nest where the probe follows the flow of a body to a read (`flow_reads.rs`); `None` elsewhere. There a
    /// branch decides only through the locals it leaves, so the params it reads wait beside the param that left it open.
    pub(super) flow: Option<usize>,
    /// The params that decide beside a param, for the branches the flow met: whoever reads what such a branch left reads them all.
    pub(super) beside: BTreeMap<DeclarationId, BTreeSet<DeclarationId>>,
    /// A param and every param that decides beside it, through `beside`, in the order a read of it records them; found once
    /// for each param until `beside` grows.
    recorded_with: BTreeMap<DeclarationId, std::rc::Rc<[DeclarationId]>>,
    /// The params that decide beside a read of the run, for the branches the flow met.
    pub(super) beside_the_run: Vec<DeclarationId>,
    /// Whether the evaluation names nodes (`nodes.rs`): it takes the one way a choice goes, past what it does not know and nothing reads.
    pub(super) names_nodes: bool,
    /// The type of the hardware asked for where the check gave the names of it the type a read of them has: an array of carriers given
    /// as a reference (§3.1.6).
    pub(super) reference: Option<CheckedType>,
}

/// The value of a `let` of a behaviour block over the bindings it was evaluated with.
#[derive(Debug)]
pub(super) struct ProbedLet {
    /// The bindings, the very tables of which a later read has when the value is its own.
    pub(super) bindings: Bindings,
    /// The value, an unknown of the probe among them.
    pub(super) value: TypeConstant,
    /// What the evaluation recorded.
    pub(super) recorded: ProbeRecord,
}

/// What an evaluation added to a probe.
#[derive(Debug, Clone)]
pub(super) struct ProbeRecord {
    /// The params it read where they decide.
    deciding: Vec<DeclarationId>,
    /// The params that decide beside a read of the run.
    beside_the_run: Vec<DeclarationId>,
    /// The branches it explored past an unknown.
    branches_opened: u32,
}

/// How much a probe had recorded at one moment.
#[derive(Clone, Copy)]
pub(super) struct ProbeMark {
    /// The length of `deciding`.
    deciding: usize,
    /// The length of `beside_the_run`.
    beside_the_run: usize,
    /// The branches opened.
    branches_opened: u32,
}

impl PresenceProbe {
    /// How much is recorded now.
    pub(super) fn mark(&self) -> ProbeMark {
        ProbeMark { deciding: self.deciding.len(), beside_the_run: self.beside_the_run.len(), branches_opened: self.branches_opened }
    }

    /// What was recorded since `mark`.
    pub(super) fn recorded_since(&self, mark: ProbeMark) -> ProbeRecord {
        ProbeRecord {
            deciding: self.deciding.get(mark.deciding..).unwrap_or_default().to_vec(),
            beside_the_run: self.beside_the_run.get(mark.beside_the_run..).unwrap_or_default().to_vec(),
            branches_opened: self.branches_opened - mark.branches_opened,
        }
    }

    /// Records `record` once more.
    pub(super) fn record_again(&mut self, record: &ProbeRecord) {
        self.deciding.extend_from_slice(&record.deciding);
        self.beside_the_run.extend_from_slice(&record.beside_the_run);
        self.branches_opened += record.branches_opened;
    }

    /// The index of the first unknown value: in the kept region, past every entry it holds, so no arena reads it as a
    /// composite and no scope reclaims it.
    const FIRST_UNKNOWN: u32 = KeptRegion::BIT | (1 << 30);

    /// Records a read of `param`: it and every param that decides beside it, or beside one of those, each once.
    pub(super) fn record_read(&mut self, param: DeclarationId) {
        let beside = &self.beside;
        let recorded = self.recorded_with.entry(param).or_insert_with(|| {
            let (mut pending, mut seen, mut reached) = (vec![param], BTreeSet::new(), Vec::new());
            while let Some(next) = pending.pop() {
                if seen.insert(next) {
                    reached.push(next);
                    pending.extend(beside.get(&next).into_iter().flatten().copied());
                }
            }
            reached.into()
        });
        self.deciding.extend_from_slice(recorded);
    }

    /// Puts the params `read` beside `param`: a read of `param` records them too from here on.
    pub(super) fn put_beside(&mut self, param: DeclarationId, read: Vec<DeclarationId>) {
        let beside = self.beside.entry(param).or_default();
        let before = beside.len();
        beside.extend(read);
        if beside.len() != before {
            self.recorded_with.clear();
        }
    }

    /// The probe of an evaluation that names nodes.
    pub(super) fn naming_nodes() -> PresenceProbe {
        PresenceProbe { names_nodes: true, ..PresenceProbe::default() }
    }
}

/// What one probe found: the tag, or why the evaluation could not settle it, and the params read as values on some path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedTag {
    /// `Ok(true)` for a given `Option`, `Ok(false)` for `None`, else the fault that left it unknown: a read of the run
    /// (`Dynamic`), of an unbound param, or a form no evaluation follows (`Refused`).
    pub tag: Result<bool, ConstFault>,
    /// The params read as values where they decide which way the evaluation goes, on some path.
    pub deciding: BTreeSet<DeclarationId>,
    /// The payload of a given `Option`: one scalar, or the fault it stands for when the probe does not know it; `None` when it is a
    /// composite, or there is none.
    pub payload: Option<Result<TypeConstant, ConstFault>>,
}

impl ProbedTag {
    /// What was found, as the value input a caller gives it to stands for it.
    pub fn as_given(self) -> GivenInput {
        GivenInput { tag: self.tag, payload: self.payload }
    }
}

/// What a caller gives a value input, or a parameter of a function expanded where it is called: an `Option` whose tag was read first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenInput {
    /// Whether it is given, or why that is not settled.
    pub tag: Result<bool, ConstFault>,
    /// Its payload, as [`ProbedTag::payload`].
    pub payload: Option<Result<TypeConstant, ConstFault>>,
}

impl GivenInput {
    /// The input a caller leaves out: `None`.
    pub fn left_out() -> GivenInput {
        GivenInput { tag: Ok(false), payload: None }
    }

    /// The input whose tag `fault` leaves unsettled.
    pub fn unsettled(fault: ConstFault) -> GivenInput {
        GivenInput { tag: Err(fault), payload: None }
    }
}

impl ConstEval<'_, '_> {
    /// The variant tag of the `Option` `expr` evaluated with the params of `bindings` bound and every other param unknown, each
    /// value input of `inputs` an `Option` of the tag given there (or unknown by the fault given there).
    pub fn probe_tag(&mut self, expr: BodyExpressionId, bindings: &Bindings, inputs: &BTreeMap<DeclarationId, GivenInput>) -> ProbedTag {
        let outer = self.probe.replace(PresenceProbe { inputs: inputs.clone(), ..PresenceProbe::default() });
        let outer_locals = std::mem::take(&mut self.locals);
        let (tag, payload) = self.option_of(expr, bindings);
        self.locals = outer_locals;
        let mut probe = std::mem::replace(&mut self.probe, outer).unwrap_or_default();
        if tag.is_err() {
            probe.deciding.append(&mut probe.beside_the_run);
        }
        ProbedTag { tag, deciding: probe.deciding.into_iter().collect(), payload }
    }

    /// The tag of the `Option` `expr`, or the fault that leaves it unsettled, and its payload (`known_payload`).
    fn option_of(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> (Result<bool, ConstFault>, Option<Result<TypeConstant, ConstFault>>) {
        match self.fold(expr, bindings) {
            Ok(value) => match self.composite_of(value).filter(|composite| matches!(composite.kind, CompositeKind::Variant(_))).map(|composite| composite.parts.first().copied()) {
                Some(part) => (Ok(part.is_some()), part.and_then(|part| self.known_payload(part))),
                None => (Err(ConstFault::internal(expr, "a presence probe of a value that is no `Option`")), None),
            },
            Err(fault) => {
                self.decided_by(&fault);
                (Err(fault), None)
            }
        }
    }

    /// The payload `part` of a given `Option` as one scalar, or the fault it stands for; `None` for a composite.
    fn known_payload(&self, part: TypeConstant) -> Option<Result<TypeConstant, ConstFault>> {
        match self.unknown_of(part) {
            Some(fault) => Some(Err(fault.clone())),
            None => (!matches!(part, TypeConstant::Aggregate(_) | TypeConstant::Wide(_))).then_some(Ok(part)),
        }
    }

    /// Whether a probe is running.
    pub(super) fn probing(&self) -> bool {
        self.probe.is_some()
    }

    /// Whether the evaluation names nodes.
    pub(super) fn names_nodes(&self) -> bool {
        self.probe.as_ref().is_some_and(|probe| probe.names_nodes)
    }

    /// A new unknown value standing for `fault`, the read the probe could not make; outside a probe the fault is the answer.
    pub(super) fn unknown_from(&mut self, fault: ConstFault) -> TypeConstant {
        let Some(probe) = self.probe.as_mut() else { return TypeConstant::Aggregate(AggregateId(PresenceProbe::FIRST_UNKNOWN)) };
        let index = PresenceProbe::FIRST_UNKNOWN + probe.stands_for.len() as u32;
        probe.stands_for.push(fault);
        TypeConstant::Aggregate(AggregateId(index))
    }

    /// The value the value input or the function parameter `decl` nothing bound stands for in a probe: an `Option` of the tag and the
    /// payload the demand settled for its caller's argument, or an unknown by the fault that left it unsettled.
    pub(super) fn unknown_input(&mut self, expr: BodyExpressionId, decl: DeclarationId) -> TypeConstant {
        let caller_gives = ConstFault::Dynamic { expression: expr, what: "the value a caller gives".to_string() };
        let Some(given) = self.probe.as_ref().and_then(|probe| probe.inputs.get(&decl).cloned()) else { return self.unknown_from(caller_gives) };
        match given.tag {
            Ok(true) => {
                let payload = match given.payload {
                    Some(Ok(known)) => known,
                    Some(Err(fault)) => self.unknown_from(fault),
                    None => self.unknown_from(caller_gives),
                };
                self.optional(Some(payload))
            }
            Ok(false) => self.optional(None),
            Err(fault) => self.unknown_from(fault),
        }
    }

    /// The fault `value` stands for when it is an unknown of the probe running.
    pub(super) fn unknown_of(&self, value: TypeConstant) -> Option<&ConstFault> {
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
}

#[cfg(test)]
mod tests {
    use super::PresenceProbe;
    use crate::pom::DeclarationId;

    /// What a read of a param records is found once, and again only when a param is put beside one it reaches.
    #[test]
    fn what_a_read_records_is_found_once_until_the_params_beside_it_grow() {
        let [first, second, third] = [1, 2, 3].map(DeclarationId);
        let mut probe = PresenceProbe::default();
        probe.put_beside(first, vec![second]);
        probe.record_read(first);
        let found = probe.recorded_with[&first].clone();
        probe.put_beside(first, vec![second]);
        probe.record_read(first);
        assert!(std::rc::Rc::ptr_eq(&found, &probe.recorded_with[&first]), "nothing new is beside it");
        probe.put_beside(second, vec![third]);
        probe.record_read(first);
        assert_eq!(probe.recorded_with[&first].to_vec(), [first, second, third]);
        assert_eq!(probe.deciding, [first, second, first, second, first, second, third]);
    }
}
