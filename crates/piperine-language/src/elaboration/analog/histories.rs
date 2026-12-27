//! The functions over a carrier (Part IV §14 rule 3a): `ddt`, `delay`, `convolve` and `last_accepted` read the past of the potential
//! of a branch, named as the nodes of a probe are. The past is the carrier's, so the sites of `ddt` and `last_accepted` are those of
//! the body, one for each branch however many calls read it and wherever they stand (§5.3.12); a `delay` and a `convolve` have
//! arguments of their own, so each call is a site over the branch.
//!
//! What a site keeps the past of is the potential the branch reads as anywhere: a probe, or for an explicit node its
//! expression (`explicit_nodes.rs`). It is evaluated at every accepted solution whatever control flow surrounds the call (§14 rule 9),
//! so it is a value of the top of the block, never one of the arm or of the loop the call stands in. Of a node chosen at run time each
//! arm reads the past of its own node (`node_choice.rs`).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, HistoryOperator, IrOrigin, IrReal, NatureId, Terminal, ValueType};

use super::AnalogLowering;
use super::explicit_nodes::ExplicitNode;
use super::node_choice::{NodeOperand, NodeProbe, ProbePurpose};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationKind, LanguageItem};
use crate::types::CheckedType;

/// The branch whose potential a function over a carrier reads: its two ends, the second the reference for one carrier.
pub(in crate::elaboration) type HistoryBranch = (Terminal, Terminal);

/// The sites of a body that the carrier's branch alone names.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct CarrierHistories {
    /// The derivative site of each branch read by a `ddt` that is no whole addend.
    pub(in crate::elaboration) derivatives: BTreeMap<HistoryBranch, u32>,
    /// The derivative site of each branch whose rate the host reads. It is no site of the model: a solve reads none of them, so what is
    /// printed keeps no state of the model awake (`idle_sites.rs`).
    pub(in crate::elaboration) observed_derivatives: BTreeMap<HistoryBranch, u32>,
    /// Whether what is lowered now is what the host observes.
    pub(in crate::elaboration) is_observed: bool,
    /// The sites with an input that code outside the `analog` blocks reads (`idle_sites.rs`).
    pub(in crate::elaboration) sites_read_outside: BTreeSet<(HistoryOperator, u32)>,
    /// The last-accepted site of each branch read by a `last_accepted`.
    pub(in crate::elaboration) last_accepted: BTreeMap<HistoryBranch, u32>,
}

impl AnalogLowering<'_, '_, '_> {
    /// The call `call` of the function over a carrier `item`, read as a value of type `ty`. `None` after a diagnostic.
    pub(super) fn lower_history(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, item: LanguageItem, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let operands = self.carriers_of(call).into_iter().map(NodeOperand::Written).collect();
        self.lower_node_probe(scope, NodeProbe { probe: call, operands, purpose: ProbePurpose::History { item }, value_type: ty, origin })
    }

    /// The history of the branch `terminals` name, as the call `call` of `item` reads it. `None` after a diagnostic.
    pub(super) fn history_read(&mut self, scope: &mut ElaboratorScope, (call, item): (BodyExpressionId, LanguageItem), terminals: &[Terminal], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let branch = match *terminals {
            [plus] => (plus, Terminal::Ground),
            [plus, minus] => (plus, minus),
            _ => {
                self.internal_error("a function over a carrier was given more than two nodes");
                return None;
            }
        };
        let slots = self.values().call_slots(call);
        match item {
            LanguageItem::Ddt => self.lower_derivative(scope, call, branch, origin),
            LanguageItem::LastAccepted => self.lower_last_accepted_option(scope, call, branch, ty, origin),
            LanguageItem::Delay | LanguageItem::DelayWithin => self.lower_delay(scope, call, branch, &slots, origin),
            LanguageItem::Convolve => {
                let arguments = super::convolutions::ConvolveArguments::of(&slots)?;
                self.lower_convolve(scope, call, branch, &arguments, origin)
            }
            _ => {
                self.internal_error("a call that is no function over a carrier was lowered as one");
                None
            }
        }
    }

    /// The potential of the branch the call `call` of a function over a carrier names, as a probe of it written in the place of the
    /// call reads it: what a `cross` watches and a `limit` bounds. `None` after a diagnostic.
    pub(in crate::elaboration) fn called_branch_potential(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<LoweredExpr> {
        let operands = self.carriers_of(call).into_iter().map(NodeOperand::Written).collect();
        let origin = self.expression_origin(call);
        self.lower_node_probe(scope, NodeProbe { probe: call, operands, purpose: ProbePurpose::Read { flow: false }, value_type: ValueType::F64, origin })
    }

    /// The arguments of the call `call` of a function over a carrier that name its branch, in the order of their parameters.
    pub(super) fn carriers_of(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        let slots = self.state.types.binding(call).unwrap_or_default();
        let function = self.state.types.core_item(call).and_then(|item| design.language_items().declaration(item));
        function.map_or_else(Vec::new, |function| design.carrier_parameters(function)).into_iter().filter_map(|slot| slots.get(slot).copied().flatten()).collect()
    }

    /// The potential of `branch`, the quantity the call `call` reads the past of, for the table of its site. In an `analog` block it is
    /// a value of the top of the block, a probe or the local that holds an explicit node, whatever arm or loop the call stands in: the
    /// past is the carrier's. Outside one it is a value of its own (`lower_site_inputs`). `None` after a diagnostic.
    pub(super) fn carrier_potential(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, (plus, minus): HistoryBranch, origin: IrOrigin) -> Option<LoweredExpr> {
        if !scope.analog.in_analog_block {
            return self.lower_differentiated_root(scope, |values, scope| values.analog().probe_read(scope, call, &[plus, minus], false, ValueType::F64, origin));
        }
        let inner = scope.values.named.leave_to_the_top();
        let potential = self.probe_read(scope, call, &[plus, minus], false, ValueType::F64, origin);
        scope.values.named.return_into(inner);
        potential
    }

    /// The nature of the signal the explicit node `node` is.
    pub(super) fn nature_of_explicit_node(&mut self, node: &ExplicitNode) -> Option<NatureId> {
        let declaration = node.signal.declaration;
        let elements = self.state.constants.typed_node_array(declaration).map(|array| array.innermost().clone());
        let nature = match (elements, &self.state.design.declaration_data(declaration).kind) {
            (Some(CheckedType::Node(nature)), _) => nature,
            (None, DeclarationKind::Signal(signal)) => self.state.design.nature_of(signal.value_type)?,
            _ => return None,
        };
        self.nature(nature)
    }

    /// The tolerance of the state that is the potential of `branch` (§14.5.2): the `ABSTOL` of the nature of its carrier. `None` for the
    /// session's `chgtol`, where the nature declares its default.
    pub(super) fn state_tolerance(&mut self, (plus, minus): HistoryBranch) -> Option<IrReal> {
        let end = if plus == Terminal::Ground { minus } else { plus };
        let nature = match (self.state.digital.structure.explicit_nodes.at(end).cloned(), end) {
            (Some(node), _) => self.nature_of_explicit_node(&node)?,
            (None, Terminal::Node(number)) => self.state.digital.structure.nodes.get(number as usize)?.nature,
            // an own terminal stands in a child's node slot only, never in a branch
            (None, Terminal::Ground | Terminal::Own(_)) => return None,
        };
        self.state.builder.potential_tolerance(nature).filter(|tolerance| tolerance.get() > 0.0 && tolerance.get() != Self::SESSION_CHARGE_TOLERANCE)
    }

    /// The `etol` of the `cross` `call` that is given none (§17.3 rule 2): the `ABSTOL` of the potential of the nature its nodes
    /// share, whichever of them the run chooses. `None` for the session's `vntol`, where the nature declares its default.
    pub(in crate::elaboration) fn crossing_tolerance(&mut self, call: BodyExpressionId) -> Option<LoweredExpr> {
        let nature = self.carriers_of(call).into_iter().find_map(|carrier| match self.typed(carrier) {
            Some(CheckedType::Node(nature)) => Some(nature),
            _ => None,
        })?;
        let nature = self.nature(nature)?;
        let tolerance = self.state.builder.potential_tolerance(nature).filter(|tolerance| tolerance.get() > 0.0 && tolerance.get() != Self::SESSION_POTENTIAL_TOLERANCE)?;
        let origin = self.expression_origin(call);
        Some(self.tolerance_constant(tolerance, origin))
    }

    /// The default of the session's `vntol` (§17.1), which a nature that declares it leaves to the option.
    const SESSION_POTENTIAL_TOLERANCE: f64 = 1e-6;

    /// The default of the session's `chgtol` (§17.2.1), which a nature that declares it leaves to the option.
    const SESSION_CHARGE_TOLERANCE: f64 = 1e-14;

    /// Whether the call `call` is written in the body of a function or of a closure: one call there stands for as many reads as
    /// the function has calls, each with arguments of its own.
    pub(super) fn is_written_in_a_function(&self, call: BodyExpressionId) -> bool {
        let design = self.state.design;
        let is_function = matches!(design.declaration_data(design.expression_node(call).owner).kind, DeclarationKind::Fn(_));
        let mut at = design.parent_expression(call);
        while let Some(around) = at {
            if matches!(design.expression_node(around).kind, BodyExpressionKind::Closure { .. }) {
                return true;
            }
            at = design.parent_expression(around);
        }
        is_function
    }

    /// Whether the `ddt` call `call` reads a node the run chooses: it is the history of whichever node is taken, no charge of one
    /// carrier.
    pub(super) fn reads_a_chosen_carrier(&mut self, scope: &ElaboratorScope, call: BodyExpressionId) -> bool {
        self.carriers_of(call).into_iter().any(|carrier| self.run_time_choice(scope, carrier).is_some())
    }

    /// The value of the whole addend `call`, a `ddt`: the potential of its carrier, with the tolerance of that state. `None` after a
    /// diagnostic.
    pub(super) fn whole_addend_state(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<(LoweredExpr, Option<IrReal>)> {
        let mut ends = Vec::new();
        for carrier in self.carriers_of(call) {
            ends.push(self.lower_terminal(scope, carrier)?);
        }
        let branch = (*ends.first()?, ends.get(1).copied().unwrap_or(Terminal::Ground));
        let origin = self.expression_origin(call);
        let value = self.probe_read(scope, call, &[branch.0, branch.1], false, ValueType::F64, origin)?;
        Some((value, self.state_tolerance(branch)))
    }

    /// The constant a site keeps for the tolerance `tolerance`.
    pub(super) fn tolerance_constant(&mut self, tolerance: IrReal, origin: IrOrigin) -> LoweredExpr {
        self.emit(Expression::Real(tolerance), ValueType::F64, origin)
    }
}
