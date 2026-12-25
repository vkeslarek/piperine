//! `delay(a, td, order, b)` and `delay_within(a, td, max, order, b)` (Part IV §14.6, design mechanism 2): one site per
//! call and branch, whose output is the private pin `delay<k>.value`; every read of the call is
//! `Expr::Delay(k)`, so `0.5 * delay(src, 1u)` needs no rule of its own. A call written in a function or a closure is a site at
//! each expansion, since the `td` it is given may differ.
//!
//! The potential of the branch is computed at the top of the block (`histories.rs`), `td` and `max` where the call stands, as the
//! inputs of every site are (§14 rule 9): all three are evaluated at every accepted solution whatever control flow surrounds the
//! call. The `td` of a `delay` and the `max` of a `delay_within` are `#[stage(analysis)]`, which the checker judges as any staged
//! argument; the `order` is `#[stage(const)]` and folds onto the site.

use super::AnalogLowering;
use super::histories::HistoryBranch;
use super::site_shadow::MarkedSite;
use crate::elaboration::constants::{CompositeKind, ConstTree};
use crate::elaboration::value::compound::EnumLayout;
use piperine_ir::{HistoryInterpolation, DelaySite, Expression, ExpressionId as LoweredExpr, IrOrigin, TypeConstant, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, LanguageItem};

impl AnalogLowering<'_, '_, '_> {
    /// A `delay` or `delay_within` call over the branch `branch` read as a value: `Expr::Delay(k)`. The site is made the first time
    /// the call is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_delay(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, slots: &[Option<BodyExpressionId>], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].delays.get(&(call, branch)).copied() {
            return Some(self.emit(Expression::Delay(site), ValueType::F64, origin));
        }
        // one slot per parameter: `a`, `td`, the `max` of a `delay_within`, `order`, `b`
        let (time, maximum, order) = match *slots {
            [_, Some(time), order, _] => (time, None, order),
            [_, Some(time), Some(maximum), order, _] => (time, Some(maximum), order),
            _ => {
                self.internal_error("a `delay` was not bound parameter by parameter");
                return None;
            }
        };
        let (input, time, maximum) = self.lower_site_inputs(scope, |this, scope| {
            let input = this.carrier_potential(scope, call, branch, origin.clone())?;
            let time = this.lower_site_value(scope, time)?;
            let maximum = match maximum {
                Some(maximum) => Some(this.lower_site_value(scope, maximum)?),
                None => None,
            };
            Some((input, time, maximum))
        })?;
        let interpolation = self.delay_interpolation(scope, order)?;
        let site = self.state.digital.structure.delays.len() as u32;
        self.state.digital.structure.delays.push(DelaySite { name: format!("delay{site}"), input, time, maximum, locals: Vec::new(), interpolation, origin: origin.clone() });
        if !self.is_written_in_a_function(call) {
            self.state.structure.frames[scope.values.frame].delays.insert((call, branch), site);
        }
        let inputs = [input, time].into_iter().chain(maximum).collect();
        Some(self.site_call(scope, (call, MarkedSite::Delay(site)), inputs, Expression::Delay(site), origin))
    }

    /// The order `order` of a `delay` folds to (§14.6): `Linear` when it is left out or `None`,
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
            Ok(variant) if self.state.types.implicit_some(order) => Ok(ConstTree::optional(Some(variant))),
            other => other,
        };
        let tag = match written {
            Ok(ConstTree::Composite { kind: CompositeKind::Variant(_), parts }) => match parts.first() {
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
