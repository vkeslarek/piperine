//! A branch of the presence probe past an unknown (Part III §8.1.2, `presence.rs`): where the condition of an `if`, the
//! scrutinee or an arm's test of a `match`, or the left operand of `&&` or `||` reads what the probe does not know, the probe
//! does not pick an arm by a guess. It records the param that read names, as one that decides which way the evaluation goes,
//! and runs every arm the branch may take, each from the same locals; their values and their locals are joined: one value
//! where every arm gives it, an `Option` of the tag where every arm gives that tag, else an unknown standing for the read that
//! left the branch open. A param is so recorded when it is read as a value on some path, never only on the path a default
//! picks.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::TypeConstant;

use super::{Bindings, CompositeKind, ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, DeclarationId, PatternId};

/// One arm of a branch the probe explores: what it runs, from the locals the branch opened with.
pub(super) type OpenArm<'a, 'd, 't> = Box<dyn FnOnce(&mut ConstEval<'d, 't>) -> Result<Option<TypeConstant>, ConstFault> + 'a>;

/// What one arm of an explored branch ended with: its result and the locals it left.
pub(super) type ArmOutcome = (Result<Option<TypeConstant>, ConstFault>, BTreeMap<DeclarationId, TypeConstant>);

impl<'d, 't> ConstEval<'d, 't> {
    /// How many branches one probe explores past an unknown before a fault at a branch ends it as any fault does.
    const MOST_BRANCHES_OPENED: u32 = 1 << 12;

    /// Whether `fault`, met at a branch, is a read the probe explores past: of an unbound param, of the run, or of a form the
    /// probe does not follow, while the probe has branches left to explore.
    pub(super) fn opens_branch(&self, fault: &ConstFault) -> bool {
        let reads_unknown = matches!(fault, ConstFault::UnboundParam { .. } | ConstFault::Dynamic { .. } | ConstFault::Internal { .. });
        reads_unknown && self.probe.as_ref().is_some_and(|probe| !probe.names_nodes && probe.branches_opened < Self::MOST_BRANCHES_OPENED)
    }

    /// Records the param `fault` reads, when it is a read of one, and the params that decide beside it: they decide which way the
    /// evaluation goes.
    pub(super) fn decided_by(&mut self, fault: &ConstFault) {
        let (ConstFault::UnboundParam { param, .. }, Some(probe)) = (fault, self.probe.as_mut()) else { return };
        probe.record_read(*param);
    }

    /// How many reads of a param were recorded so far: where a branch opens.
    pub(super) fn params_read(&self) -> usize {
        self.probe.as_ref().map_or(0, |probe| probe.deciding.len())
    }

    /// In the flow of a body, takes the params recorded from `opened` on, those of a branch `cause` left open, and keeps them beside
    /// `cause`: they decide when what the branch leaves is read, and nothing when no read of it follows. Elsewhere they stay recorded.
    pub(super) fn decide_beside(&mut self, opened: usize, cause: &ConstFault) {
        let Some(probe) = self.probe.as_mut().filter(|probe| probe.flow.is_some()) else { return };
        let read = probe.deciding.split_off(opened.min(probe.deciding.len()));
        match cause {
            ConstFault::UnboundParam { param, .. } => probe.put_beside(*param, read),
            _ => probe.beside_the_run.extend(read),
        }
    }

    /// Reads `expr` as a value beside an operand the probe does not know, only to record the param a read of it names.
    pub(super) fn read_as_well(&mut self, expr: BodyExpressionId, bindings: &Bindings) {
        if let Err(fault) = self.fold(expr, bindings)
            && self.opens_branch(&fault)
        {
            self.decided_by(&fault);
        }
    }

    /// Binds every name `pattern` binds to an unknown standing for `cause`: the arm it opens is run without knowing the value.
    pub(super) fn bind_unknowns(&mut self, pattern: PatternId, cause: &ConstFault) {
        for binding in self.design.pattern_bindings(pattern) {
            let unknown = self.unknown_from(cause.clone());
            self.locals.insert(binding, unknown);
        }
    }

    /// Every arm of `arms`, the branch `cause` left open, run from the same locals, and their values and locals joined. A leave
    /// (`return`, `break`, `?`) in an arm goes on as the first one met; a fault the probe does not explore past ends the branch.
    pub(super) fn run_every_arm(&mut self, cause: ConstFault, arms: Vec<OpenArm<'_, 'd, 't>>) -> Result<Option<TypeConstant>, ConstFault> {
        if let Some(probe) = self.probe.as_mut() {
            probe.branches_opened += 1;
        }
        let before = self.locals.clone();
        let mut outcomes: Vec<ArmOutcome> = Vec::new();
        for arm in arms {
            self.locals = before.clone();
            let result = arm(self);
            outcomes.push((result, std::mem::take(&mut self.locals)));
        }
        self.leave_out_returns(&mut outcomes);
        if let Some(at) = outcomes.iter().position(|(result, _)| matches!(result, Err(ConstFault::Leaves { .. }))) {
            // only the run says whether the exit is taken: neither what it carries nor what follows is the value
            if matches!(cause, ConstFault::Dynamic { .. }) && outcomes.iter().any(|(result, _)| !matches!(result, Err(ConstFault::Leaves { .. }))) {
                self.leaving = None;
                return Err(cause);
            }
            let (result, locals) = outcomes.swap_remove(at);
            self.locals = locals;
            return result;
        }
        let opened = self.params_read();
        let (arms_run, mut values) = (outcomes.len(), Vec::new());
        for (result, _) in &outcomes {
            match result {
                Ok(value) => values.push(*value),
                Err(fault) if self.opens_branch(fault) => self.decided_by(fault),
                Err(fault) => return Err(fault.clone()),
            }
        }
        self.decide_beside(opened, &cause);
        self.locals = self.joined_locals(&cause, outcomes.into_iter().map(|(_, locals)| locals).collect());
        // an arm that read what the probe does not know has no value: the branch's value is unknown
        if values.len() < arms_run || values.is_empty() {
            return Ok(Some(self.unknown_from(cause)));
        }
        Ok(self.joined_value(&cause, &values))
    }

    /// The locals after a branch: each is the value the arms left it with, joined as the value of the branch is.
    fn joined_locals(&mut self, cause: &ConstFault, arms: Vec<BTreeMap<DeclarationId, TypeConstant>>) -> BTreeMap<DeclarationId, TypeConstant> {
        let mut arms = arms.into_iter();
        // the first arm's locals are kept and only what the arms left differently is written: a branch of a large body
        // opens with thousands of locals and changes few
        let Some(mut joined) = arms.next() else { return BTreeMap::new() };
        let others: Vec<BTreeMap<DeclarationId, TypeConstant>> = arms.collect();
        for name in Self::left_differently(&joined, &others) {
            let held: Vec<Option<TypeConstant>> = std::iter::once(&joined).chain(&others).map(|locals| locals.get(&name).copied()).collect();
            let value = match self.joined_value(cause, &held) {
                Some(value) => value,
                None => self.unknown_from(cause.clone()),
            };
            joined.insert(name, value);
        }
        joined
    }

    /// The locals `others` do not all leave as `first` does: those of `first` in its order, then those it does not hold, in
    /// the order of the arms that do.
    fn left_differently(first: &BTreeMap<DeclarationId, TypeConstant>, others: &[BTreeMap<DeclarationId, TypeConstant>]) -> Vec<DeclarationId> {
        let mut walked: Vec<_> = others.iter().map(|locals| locals.iter().peekable()).collect();
        let mut names = Vec::new();
        for (name, value) in first {
            let same = walked.iter_mut().all(|locals| {
                while locals.next_if(|(held, _)| *held < name).is_some() {}
                locals.peek().is_some_and(|(held, other)| *held == name && *other == value)
            });
            if !same {
                names.push(*name);
            }
        }
        let mut added = BTreeSet::new();
        names.extend(others.iter().flat_map(BTreeMap::keys).copied().filter(|name| !first.contains_key(name) && added.insert(*name)));
        names
    }

    /// In the flow of a body, keeps beside `cause` the params the unknowns among `values`, joined under it, stand for.
    fn join_deciding(&mut self, cause: &ConstFault, values: &[Option<TypeConstant>]) {
        if self.probe.as_ref().is_none_or(|probe| probe.flow.is_none()) {
            return;
        }
        let opened = self.params_read();
        for value in values.iter().flatten() {
            if let Some(fault) = self.unknown_of(*value).cloned() {
                self.decided_by(&fault);
            }
        }
        self.decide_beside(opened, cause);
    }

    /// The value of a branch whose arms gave `values`: the one value they all give, the variant they all give with its payload
    /// standing for `cause`, else an unknown standing for `cause`.
    fn joined_value(&mut self, cause: &ConstFault, values: &[Option<TypeConstant>]) -> Option<TypeConstant> {
        let first = values[0];
        if values.iter().all(|value| *value == first) {
            return first;
        }
        let variants: Vec<Option<(CompositeKind, usize)>> = values.iter().map(|value| value.and_then(|value| self.composite_of(value)).filter(|composite| matches!(composite.kind, CompositeKind::Variant(_))).map(|composite| (composite.kind, composite.parts.len()))).collect();
        Some(match variants[0] {
            Some((variant, count)) if variants.iter().all(|other| *other == Some((variant, count))) => {
                let parts = (0..count).map(|_| self.unknown_from(cause.clone())).collect();
                self.make(variant, parts)
            }
            _ => {
                self.join_deciding(cause, values);
                self.unknown_from(cause.clone())
            }
        })
    }
}
