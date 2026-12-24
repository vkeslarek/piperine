//! Row 15 of T1 (Appendix B.2.1), the positions of `delay` that admit `analysis`: the `td` when `max` is left out, and the
//! `max` when it is given (`E0452`, §14.6.2). The delay line is sized once for the analysis, so a `td` or a `max` that reaches
//! a probe, a carrier or the environment of the solve, written there or through a function or a `let`, is reported by the
//! judge; any expression constant during the analysis stands there, a function's result and `temperature()` included. With
//! a `max`, `td` is any expression of stage at most `continuous` and is no position of this row.

use std::collections::{BTreeMap, BTreeSet};

use crate::types::{Callee, CheckedType};
use crate::pom::{BodyExpressionId, BodyExpressionKind, Design, PomResolution};

use super::super::judge::PositionSites;
use super::super::{BindingValues, OptionalValue, OptionalValues, Stage, StageTable};
use super::RowRule;

/// The rule of the row that admits `analysis` for the `td` of a `delay`.
pub(super) struct DelayRow;

impl RowRule for DelayRow {
    /// Row 15.
    fn rows(&self) -> &'static [u8] {
        &[15]
    }

    /// The judge reports a `td` written in the call: the lowering of `delay` no longer says it.
    fn judges_written(&self) -> bool {
        true
    }
}

/// The arguments of a `delay` call, recorded once the call is bound.
pub(in crate::types) struct DelayArguments;

impl DelayArguments {
    /// Record, from `slots` (`a`, `td`, `max`), `td` as a position of row 15 when `max` is `None` in every reading (left out, or `None` by its
    /// value however it is passed on; one the check cannot settle is judged per instance by elaboration), and `max` when it may be given: the delay line is sized once by whichever bounds it
    /// (§14.6.2). A `max` that is a value input of the enclosing module leaves `td` a position only where the caller gives that
    /// input `None`, so `td` is recorded as conditional on it.
    pub(in crate::types) fn note(positions: &mut PositionSites, design: &Design, bindings: &BindingValues, (types, calls): (&[Option<CheckedType>], &BTreeMap<BodyExpressionId, Callee>), slots: &[Option<BodyExpressionId>]) {
        let time = slots.get(1).copied().flatten();
        let maximum = slots.get(2).copied().flatten();
        let value = maximum.map_or(OptionalValue::Absent, |maximum| OptionalValues::new(design, bindings, types, calls).of(maximum));
        if let Some(maximum) = maximum.filter(|_| value != OptionalValue::Absent) {
            positions.note_sized_with(Self::value_written(design, maximum), 15, "the `max` of a `delay`", time);
        }
        match (time, value) {
            (Some(time), OptionalValue::Input(input)) => positions.note_conditional(time, 15, "the `td` of a `delay` with no `max`", input),
            (Some(time), value) if value.is_absent() => positions.note(time, 15, "the `td` of a `delay` with no `max`"),
            _ => {}
        }
    }

    /// The value a `max` written as a variant applied to it holds (`Some(lt)` gives `lt`), where the position is judged and
    /// reported; `maximum` itself for any other form. The only variant of the optional enum that takes a value holds it.
    fn value_written(design: &Design, maximum: BodyExpressionId) -> BodyExpressionId {
        let optional = design.language_items().optional_type_declaration();
        let BodyExpressionKind::Call { callee, arguments, .. } = &design.expression_node(maximum).kind else { return maximum };
        let BodyExpressionKind::Path(path) = design.expression_node(*callee).kind else { return maximum };
        let Some(PomResolution::Declaration(variant)) = design.path_node(path).segments.last().map(|segment| segment.resolution) else { return maximum };
        match arguments.as_slice() {
            [held] if optional.is_some() && design.declaration_data(variant).parent == optional => held.value,
            _ => maximum,
        }
    }
}

/// What decides whether the `max` of a `delay` is given, read against the stage the decision may have (§8.1.2).
pub(in crate::types::stage) struct DelayPresence<'s> {
    /// The design the `max` is written in.
    design: &'s Design,
    /// The value a `let` stands for.
    bindings: &'s BindingValues,
    /// What each optional expression holds.
    values: OptionalValues<'s>,
    /// The stage of each expression.
    table: &'s StageTable,
    /// The latest stage a decision may have.
    limit: Stage,
}

impl<'s> DelayPresence<'s> {
    /// A reader over `design`, with the types and the callees the check found.
    pub(in crate::types::stage) fn new(design: &'s Design, bindings: &'s BindingValues, (types, calls): (&'s [Option<CheckedType>], &'s BTreeMap<BodyExpressionId, Callee>), (table, limit): (&'s StageTable, Stage)) -> Self {
        DelayPresence { design, bindings, values: OptionalValues::new(design, bindings, types, calls), table, limit }
    }

    /// The first expression later than the limit that decides whether `maximum` is `Some` or `None`: a condition, a scrutinee or a
    /// guard on the way to its value, or a call whose result is either. `None` when no later one decides it, one that is `Some` or
    /// `None` in every reading included.
    pub(in crate::types::stage) fn later_deciding_expression(&self, maximum: BodyExpressionId) -> Option<BodyExpressionId> {
        let mut pending = vec![maximum];
        let mut visited = BTreeSet::new();
        while let Some(part) = pending.pop() {
            let at = self.design.same_value(part);
            if !visited.insert(at) || self.values.of(at) != OptionalValue::Either {
                continue;
            }
            let kind = &self.design.expression_node(at).kind;
            if let Some(decider) = self.deciding_expressions(at, kind).into_iter().find(|decider| self.is_later(*decider)) {
                return Some(decider);
            }
            pending.extend(self.sources(at, kind));
        }
        None
    }

    /// What decides which source the value of `at`, of the form `kind`, comes from.
    fn deciding_expressions(&self, at: BodyExpressionId, kind: &BodyExpressionKind) -> Vec<BodyExpressionId> {
        match kind {
            BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } => kind.conditions(),
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } => vec![at],
            _ => Vec::new(),
        }
    }

    /// The expressions the value of `at`, of the form `kind`, may be.
    fn sources(&self, at: BodyExpressionId, kind: &BodyExpressionKind) -> Vec<BodyExpressionId> {
        match kind {
            BodyExpressionKind::If { then, else_, .. } => self.design.block_tail(then).into_iter().chain(*else_).collect(),
            BodyExpressionKind::Match { arms, .. } => arms.iter().map(|arm| arm.body).collect(),
            BodyExpressionKind::Block(block) => self.design.block_tail(block).into_iter().collect(),
            BodyExpressionKind::Path(_) => self.design.path_declaration(at).and_then(|name| self.bindings.value_of(name)).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// Whether `expression` is later than the limit.
    fn is_later(&self, expression: BodyExpressionId) -> bool {
        self.table.stage(expression).is_some_and(|stage| stage > self.limit)
    }
}
