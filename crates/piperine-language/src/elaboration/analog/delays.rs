//! `delay(x, td, max, order)` (Part IV §14.6, design mechanism 2): one site per
//! call per frame, whose output is the private pin `delay<k>.value`; every read of the call is
//! `Expr::Delay(k)`, so `0.5 * delay(v(src), 1u)` needs no rule of its own.
//!
//! `x`, `td` and `max` are lowered *standalone*, as a derivative state is (§14 rule 9): a core
//! module's inputs are evaluated at every accepted solution whatever control flow surrounds the
//! call. Without `max`, `td` must be constant during an analysis (`E0452`, §14.6.2), and a `max` is fixed once per analysis
//! too: the checker judges both as row 15 of T1 (`types/stage/rows/delay_row.rs`), through a value input at the caller's
//! argument (`types/stage/input_positions.rs`), so any value it let stand is lowered here; with `max`, `td` is free. The
//! `order` is `#[stage(const)]` and folds onto the site.

use super::AnalogLowering;
use crate::elaboration::constants::{CompositeKind, ConstFault, ConstTree};
use crate::elaboration::value::compound::EnumLayout;
use crate::elaboration::value::optional_inputs::OptionalInputRead;
use piperine_ir::{HistoryInterpolation, DelaySite, Expression, ExpressionId as LoweredExpr, IrOrigin, TypeConstant, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, LanguageItem};
use crate::refusal::ConstantForm;

impl AnalogLowering<'_, '_, '_> {
    /// A `delay` call read as a value: `Expr::Delay(k)`. The site is made the first time the call
    /// is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_delay(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].delays.get(&call).copied() {
            return Some(self.emit(Expression::Delay(site), ValueType::F64, origin));
        }
        let [input, time, rest @ ..] = args else { return None };
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.values().lower_expression(&mut standalone, *input)?;
        let time = self.values().lower_expression(&mut standalone, *time)?;
        let maximum = self.values().optional_input(&mut standalone, rest.first().copied(), OptionalInputRead::Expression)?;
        scope.adopt_standalone(&mut standalone);
        let interpolation = self.delay_interpolation(scope, rest.get(1).copied())?;
        // what the three bind is kept with the site: a `Local` read in them indexes its table
        let locals = std::mem::take(&mut standalone.values.locals);
        let site = self.state.digital.structure.delays.len() as u32;
        self.state.digital.structure.delays.push(DelaySite { name: format!("delay{site}"), input, time, maximum, locals, interpolation, origin: origin.clone() });
        self.state.structure.frames[scope.values.frame].delays.insert(call, site);
        Some(self.emit(Expression::Delay(site), ValueType::F64, origin))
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
        let tag = match self.state.constants.tree(order, &bindings) {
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
            self.const_fault(&ConstFault::refused(order, ConstantForm::FormInConstExpression), "the order of a `delay`");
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
