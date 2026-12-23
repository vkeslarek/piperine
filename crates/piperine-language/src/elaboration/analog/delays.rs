//! `delay(a, td, max, order, b)` (Part IV §14.6, design mechanism 2): one site per
//! call and branch, whose output is the private pin `delay<k>.value`; every read of the call is
//! `Expr::Delay(k)`, so `0.5 * delay(src, 1u)` needs no rule of its own. A call written in a function or a closure is a site at
//! each expansion, since the `td` it is given may differ.
//!
//! The potential of the branch, `td` and `max` are lowered *standalone*, as a derivative state is (§14 rule 9): they are
//! evaluated at every accepted solution whatever control flow surrounds the call. Without `max`, `td` must be constant during an analysis (`E0452`, §14.6.2), and a `max` is fixed once per analysis
//! too: the checker judges both as row 15 of T1 (`types/stage/rows/delay_row.rs`), through a value input at the caller's
//! argument (`types/stage/input_positions.rs`), so any value it let stand is lowered here; with `max`, `td` is free. Whether
//! the `max` is given is decided here, per instance (§8.1.2): one no fold settles before the run is `E0452` at the `td`. The
//! `order` is `#[stage(const)]` and folds onto the site.

use super::AnalogLowering;
use super::histories::HistoryBranch;
use crate::elaboration::constants::{CompositeKind, ConstTree};
use crate::elaboration::value::compound::EnumLayout;
use crate::elaboration::value::optional_inputs::{OptionalInput, OptionalInputRead};
use piperine_ir::{HistoryInterpolation, DelaySite, Expression, ExpressionId as LoweredExpr, IrOrigin, TypeConstant, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, LanguageItem};

impl AnalogLowering<'_, '_, '_> {
    /// A `delay` call over the branch `branch` read as a value: `Expr::Delay(k)`. The site is made the first time the call
    /// is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_delay(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, slots: &[Option<BodyExpressionId>], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].delays.get(&(call, branch)).copied() {
            return Some(self.emit(Expression::Delay(site), ValueType::F64, origin));
        }
        // one slot per parameter: `a`, `td`, `max`, `order`, `b`
        let [_, Some(time), maximum, order, _] = slots else {
            self.internal_error("a `delay` was not bound parameter by parameter");
            return None;
        };
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.carrier_potential(&mut standalone, call, branch, origin.clone())?;
        let time_expression = time;
        let time = self.values().lower_expression(&mut standalone, *time)?;
        let maximum = match self.values().optional_presence(&mut standalone, *maximum, OptionalInputRead::Expression)? {
            OptionalInput::Left => None,
            OptionalInput::Given(value) => Some(value),
            OptionalInput::Unsettled(max) => return self.refuse_unsettled_max(scope, *time_expression, max),
            // a form the evaluator does not follow is refused by its name, never said to read the run
            OptionalInput::Refused(_, fault) => {
                self.const_fault(&fault, "whether the `max` of this `delay` is given");
                return None;
            }
        };
        scope.adopt_standalone(&mut standalone);
        if maximum.is_none() {
            self.refuse_late_time(scope, *time_expression)?;
        }
        let interpolation = self.delay_interpolation(scope, *order)?;
        // what the three bind is kept with the site: a `Local` read in them indexes its table
        let locals = std::mem::take(&mut standalone.values.locals);
        let site = self.state.digital.structure.delays.len() as u32;
        self.state.digital.structure.delays.push(DelaySite { name: format!("delay{site}"), input, time, maximum, locals, interpolation, origin: origin.clone() });
        if !self.is_written_in_a_function(call) {
            self.state.structure.frames[scope.values.frame].delays.insert((call, branch), site);
        }
        Some(self.emit(Expression::Delay(site), ValueType::F64, origin))
    }

    /// `E0452` at the `td` of a `delay` whose `max`, the expression `max`, is not settled before the run: whether it is given is a
    /// choice of structure decided at elaboration (§8.1.2), and this one reads what only the run gives (`temperature()`, a
    /// probe), so no fold decides it. Always `None`.
    fn refuse_unsettled_max(&mut self, scope: &mut ElaboratorScope, time: BodyExpressionId, max: BodyExpressionId) -> Option<LoweredExpr> {
        let design = self.state.design;
        let read = self.state.types.stage_chain(max).into_iter().find_map(|link| match link {
            crate::types::StageLink::Leaf { declaration, .. } => design.declaration_data(declaration).name.as_ref().map(|name| format!(": it reads `{}`", name.text)),
            crate::types::StageLink::Through(_) => None,
        });
        let message = format!(
            "whether the `max` of this `delay` is given is not settled before the run{}; whether a `max` is given is decided at elaboration (§8.1.2, §14.6.2; Appendix B.2.1, row 15)",
            read.unwrap_or_default()
        );
        self.report_at_time(scope, time, message);
        None
    }

    /// Report `E0452` with `message` at the `td` `time`, or, when `time` forwards a value input, at the argument its caller gave
    /// it, as every position of the `td` is said. Always `None`.
    fn report_at_time(&mut self, scope: &mut ElaboratorScope, time: BodyExpressionId, message: String) -> Option<()> {
        if let Some(input) = self.state.design.input_it_forwards(time)
            && let Some(Some(given)) = self.structure().input_of(scope, input)
        {
            return self.structure().in_caller(scope, |this, scope| this.analog().report_at_time(scope, given, message));
        }
        let span = self.state.design.expression_node(time).span;
        self.report(scope.values.file, Diagnostic::new("E0452", message, span, "whether the `max` is given is not settled before the run"));
        None
    }

    /// `E0452` when the `td` of a `delay` the instance gives no `max` (the check could not settle it, and elaboration folded it to
    /// `None`) is later than `analysis` (§14.6.2, Appendix B.2.1 row 15): the delay line is sized once for the analysis. A value
    /// input the `td` reads is judged by the argument the caller gave it. `None` after the diagnostic.
    fn refuse_late_time(&mut self, scope: &mut ElaboratorScope, time: BodyExpressionId) -> Option<()> {
        let design = self.state.design;
        let mut pending = vec![time];
        while let Some(at) = pending.pop() {
            let node = design.expression_node(at);
            if let Some(input) = design.input_it_forwards(at) {
                if let Some(Some(given)) = self.structure().input_of(scope, input) {
                    self.structure().in_caller(scope, |this, scope| this.analog().refuse_late_time(scope, given))?;
                }
                continue;
            }
            if let Some(stage) = self.state.types.stage(at).filter(|stage| *stage > crate::types::Stage::Analysis) {
                let leaf = self.state.types.stage_chain(at).into_iter().find_map(|link| match link {
                    crate::types::StageLink::Leaf { declaration, .. } => design.declaration_data(declaration).name.as_ref().map(|name| name.text.clone()),
                    crate::types::StageLink::Through(_) => None,
                });
                let read = leaf.map_or_else(String::new, |name| format!(": it reads `{name}`"));
                let message = format!("the `td` of a `delay` with no `max` admits at most `analysis`, and this expression is `{}`{read} (Appendix B.2.1, row 15)", stage.spelling());
                self.report(scope.values.file, Diagnostic::new("E0452", message, node.span, "later than its position admits"));
                return None;
            }
            pending.extend(crate::pom::BodyWalk::new(design).expression_children(&node.kind));
        }
        Some(())
    }

    /// The order `order`, the fourth argument of a `delay`, folds to (§14.6): `Linear` when it is left out or `None`,
    /// else the variant of `DelayInterpolation` it names. The argument is `#[stage(const)]`, so the checker let it stand only
    /// over constants and params, and a param it reads is structural (§8.1.2): it folds over the frame's key params and, beneath
    /// a placement, over the values the placement gives. `None` after a diagnostic.
    fn delay_interpolation(&mut self, scope: &ElaboratorScope, order: Option<BodyExpressionId>) -> Option<HistoryInterpolation> {
        let Some(order) = order else { return Some(HistoryInterpolation::Linear) };
        let chain = self.structure().placement_chain(scope.values.frame);
        let keys = scope.values.keys.clone();
        let bindings = match self.structure().fold_bindings(&keys, &chain, order) {
            Some(bindings) => bindings,
            None => self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled),
        };
        let written = self.state.constants.tree(order, &bindings);
        // a plain variant given to the `Option` port is its `Some` (§3.2.3)
        let written = match written {
            Ok(variant) if self.state.types.implicit_some(order) => Ok(ConstTree::Composite { kind: CompositeKind::Option, parts: vec![variant] }),
            other => other,
        };
        let tag = match written {
            Ok(ConstTree::Composite { kind: CompositeKind::Option, parts }) => match parts.first() {
                None => return Some(HistoryInterpolation::Linear),
                Some(ConstTree::Scalar(TypeConstant::Integer(tag))) => Some(*tag),
                Some(_) => None,
            },
            Ok(_) => None,
            Err(fault) => {
                self.const_fault(&fault, "the order of a `delay`");
                return None;
            }
        };
        let named = tag.and_then(|tag| self.interpolation_of_tag(tag));
        if named.is_none() {
            self.internal_error("the order of a `delay` folded to no variant of `DelayInterpolation`");
        }
        named
    }

    /// The variant of `DelayInterpolation` whose tag is `tag`: the one of the three variants the prelude declares (§14.6).
    fn interpolation_of_tag(&self, tag: i128) -> Option<HistoryInterpolation> {
        let items = self.state.design.language_items();
        [
            (LanguageItem::DelayInterpolationLinear, HistoryInterpolation::Linear),
            (LanguageItem::DelayInterpolationQuadratic, HistoryInterpolation::Quadratic),
            (LanguageItem::DelayInterpolationMixed, HistoryInterpolation::Mixed),
        ]
        .into_iter()
        .find(|(item, _)| items.declaration(*item).and_then(|variant| EnumLayout::variant_tag(self.state.design, variant)) == Some(tag))
        .map(|(_, interpolation)| interpolation)
    }
}
