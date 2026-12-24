//! References (part I §3.1.5, §3.1.6, P2.8): the one path of every name that stands for a carrier or a node.
//!
//! IR functions are pure values (MD-64) and a reference is hardware, so a function with a parameter of a nature type is no IR
//! function. Each call is inlined where it stands, as the functions that emit are (`records.rs`): its value parameters bound to
//! locals holding the arguments, and each reference parameter bound in `DigitalScope::handles` to the caller's argument, the name
//! of a port or a signal of the frame the call is written in. A probe of the reference lowers to the terminals of that node, a
//! read of a discrete one to a read of that carrier (its value), and a carrier method on it to the method on that carrier.
//!
//! A `let` of a reference type whose initializer names one carrier is bound the same way. One whose carrier the run chooses (an
//! `if`, a `match`, a `loop`, an element at an index the run computes, a function that returns one of several) is bound in
//! `DigitalScope::references`, and so is a reference parameter given such a choice. Its initializer is lowered as any value is, in
//! place, once ([`ReferenceSelection`]): each expression that names a carrier gives the pair `(which, element)`, the place it is
//! among those the choice can name and the element the run computed, so a guard, a `let`, an early `return` and a loop on the way
//! run as they do for a value. A read or a commit through the name dispatches on the pair.
//!
//! A name of an array of carriers stands for the array its initializer names. An index the run computes on the way (`let r: [Bit; 2] =
//! w[n];`) is evaluated once, where the name is bound, and `r[k]` is then `w[n][k]` at that index (`held_array_reference`).

use std::collections::BTreeSet;

use super::DigitalLowering;
use super::drive_overlaps::DriveWay;
use super::element_commits::{ElementCommitStep, PlaceTarget};
use super::elements::{ArrayBase, ElementLookup, ElementRef};
use super::emitting_callables::InlinedArgument;
use super::signal_where::SignalCommit;
use piperine_ir::{BinaryOp, EventSource, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::bundle_references::BundleStart;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyWalk, BundlePlace, DeclarationId, DeclarationKind, Design, PomResolution};
use crate::types::{Callee, CheckedType};

/// The element of an array of carriers a place is.
#[derive(Clone, Copy)]
enum PlaceElement {
    /// An element fixed at elaboration.
    Fixed(u64),
    /// The one the run computed where the reference was bound: the second part of the pair.
    Selected,
}

/// One place a reference the run chooses may stand for.
#[derive(Clone)]
enum ReferencePlace {
    /// A carrier.
    Carrier {
        /// The carrier.
        carrier: u32,
        /// The element of it, when it is an array of carriers.
        element: Option<PlaceElement>,
    },
    /// A param of the body, whose history alone is read (§5.3.1).
    Param {
        /// The index among the params of the body.
        param: u32,
        /// The type of its value.
        value_type: ValueType,
    },
}

/// What names a carrier the run chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) enum ReferenceName {
    /// A `let` or a parameter.
    Declared(DeclarationId),
    /// An element of an array of carriers written in place (`written_arrays.rs`).
    Element(BodyExpressionId),
}

/// What an expression given where a reference is wanted names.
pub(super) enum GivenReference {
    /// One carrier, which this expression names.
    Named(BodyExpressionId),
    /// The one of several the run chose, evaluated where the expression stands.
    Chosen(BoundReference),
}

/// What a name bound to a carrier the run chooses stands for.
#[derive(Clone)]
pub(in crate::elaboration) struct BoundReference {
    /// The local that holds the pair `(which, element)`, evaluated where the reference was bound.
    selection: u32,
    /// The places it chooses among, in the order `which` counts them.
    places: Vec<ReferencePlace>,
}

/// A reference being bound: the expressions that give it, each lowered as the pair of the place it names, and the places met.
#[derive(Clone, Default)]
pub(in crate::elaboration) struct ReferenceSelection {
    /// The expressions of the choice that give the reference: the choices, and the names their arms end in.
    positions: BTreeSet<BodyExpressionId>,
    /// The places named so far.
    places: Vec<ReferencePlace>,
    /// The bundles named so far, where what is bound is a bundle (`structure/bundle_references.rs`).
    bundles: Option<Vec<BundlePlace>>,
}

impl ReferenceSelection {
    /// Whether `expr` gives the reference; a condition, an index or an argument on the way does not.
    pub(in crate::elaboration) fn selects(&self, expr: BodyExpressionId) -> bool {
        self.positions.contains(&expr)
    }

    /// The type of the pair `(which, element)`.
    pub(in crate::elaboration) fn value_type() -> ValueType {
        ValueType::Tuple(vec![ValueType::UnsignedInteger(64), ValueType::UnsignedInteger(64)])
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// The argument a call of `expr` returns when the function's body is one name of its own parameter, followed through such
    /// calls; `None` for any other expression.
    pub(in crate::elaboration) fn returned_argument(&mut self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let mut found = None;
        let mut at = self.state.design.inside_parentheses(expr);
        for _ in 0..Design::DEEPEST_REFERENCE {
            let BodyExpressionKind::Call { .. } = self.state.design.expression_node(at).kind else { break };
            let Some(Callee::Function(function)) = self.state.types.callee(at) else { break };
            let Some(position) = self.returned_parameter(function) else { break };
            let slots = self.values().call_slots(at);
            let Some(Some(argument)) = slots.get(position).copied() else { break };
            at = self.state.design.inside_parentheses(argument);
            found = Some(at);
        }
        found
    }

    /// The position of the reference parameter the body of `function` is the name of, if it is one.
    fn returned_parameter(&self, function: DeclarationId) -> Option<usize> {
        let data = self.state.design.declaration_data(function);
        let DeclarationKind::Fn(written) = &data.kind else { return None };
        let body = written.body.as_ref()?;
        let [statement] = body.statements.as_slice() else { return None };
        let BodyStatementKind::Expression { expression, semi: false } = self.state.design.statement_node(*statement).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.state.design.inside_parentheses(expression)).kind else { return None };
        let Some(PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        let position = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).position(|child| child == named)?;
        self.state.types.handle(named).then_some(position)
    }

    /// `let name: R = init;` of a discrete reference type `R`: the name stands for the carrier `init` names, or for the one of those it
    /// chooses between. `false` after a diagnostic.
    pub(in crate::elaboration) fn lower_reference_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, init: BodyExpressionId) -> bool {
        let Some(named) = self.named_reference(scope, out, binding, init) else { return false };
        named.bind(scope);
        true
    }

    /// What the name `binding` of a discrete reference type, a `let` or a parameter, stands for when it is given `init`; it is not bound
    /// yet. The choice the run makes is held by a local whose `let` is appended to `out`. `None` after a diagnostic.
    pub(super) fn named_reference(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, init: BodyExpressionId) -> Option<InlinedArgument> {
        Some(match self.given_reference(scope, out, init)? {
            GivenReference::Named(target) => InlinedArgument::Handle { parameter: binding, target },
            GivenReference::Chosen(reference) => InlinedArgument::Reference { parameter: binding, reference },
        })
    }

    /// What `init`, written where a discrete reference is wanted, names. The choice the run makes is held by a local whose `let` is
    /// appended to `out`. `None` after a diagnostic.
    pub(super) fn given_reference(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, init: BodyExpressionId) -> Option<GivenReference> {
        let init = self.written_element(scope, init);
        let init = self.returned_argument(init).unwrap_or(init);
        if let Some(reference) = self.chosen_reference(scope, init) {
            return Some(GivenReference::Chosen(reference));
        }
        if self.names_one_carrier(scope, init, 0) {
            return Some(GivenReference::Named(init));
        }
        self.bound_reference(scope, out, init).map(GivenReference::Chosen)
    }

    /// `let name: [R; N] = init;` of an array of carriers or of nodes, or the parameter `name` of that type given `init`: the name
    /// stands for the array `init` names. `false` after a diagnostic.
    pub(in crate::elaboration) fn lower_array_reference(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, init: BodyExpressionId) -> bool {
        let Some(array) = self.array_reference(scope, init) else { return false };
        scope.digital.handles.insert(binding, array);
        true
    }

    /// [`Self::lower_array_reference`] of a `let`: what the run chooses in `init` is evaluated there (`held_array_reference`). `false`
    /// after a diagnostic.
    pub(in crate::elaboration) fn lower_array_reference_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, init: BodyExpressionId) -> bool {
        let Some(array) = self.held_array_reference(scope, out, init) else { return false };
        scope.digital.handles.insert(binding, array);
        true
    }

    /// The array of carriers or of nodes `init` names, the one a choice made at elaboration takes. `None` after a diagnostic: an
    /// array of carriers has no value that says which one it is, so a choice the run makes is `E0133` (P2.4), and an index on the
    /// way that neither folds nor is held already `E0188`.
    pub(in crate::elaboration) fn array_reference(&mut self, scope: &ElaboratorScope, init: BodyExpressionId) -> Option<BodyExpressionId> {
        let named = self.chosen_array(scope, init)?;
        self.indexes_fold(scope, named).then(|| self.array_of_name(scope, named))
    }

    /// [`Self::array_reference`] where code runs: an index the run computes on the way (`w[n]`) and the elements the run chooses of an
    /// array written in `init` are evaluated once, there, each held by a local whose `let` is appended to `out`. An array of nodes is
    /// hardware, so its index folds.
    pub(super) fn held_array_reference(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, init: BodyExpressionId) -> Option<BodyExpressionId> {
        let named = self.chosen_array(scope, init)?;
        if self.typed(init).is_some_and(|ty| matches!(ty.innermost(), CheckedType::Node(_) | CheckedType::AnyNode)) {
            if !self.indexes_fold(scope, named) {
                return None;
            }
        } else {
            self.hold_indexes(scope, out, named)?;
        }
        let array = self.array_of_name(scope, named);
        // what the run chose in an array a name stands for was evaluated where that name was bound
        if !self.starts_at_a_name(scope, init) && !self.starts_at_a_name(scope, named) {
            self.hold_chosen_elements(scope, out, array)?;
        }
        Some(array)
    }

    /// Whether `expr` is a name, or an element of one at any depth.
    fn starts_at_a_name(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let mut at = self.named_place(scope, expr);
        while let BodyExpressionKind::Index { expression, .. } = self.state.design.expression_node(at).kind {
            at = self.named_place(scope, expression);
        }
        matches!(self.state.design.expression_node(at).kind, BodyExpressionKind::Path(_))
    }

    /// The array `init` names once the choices in it are made at elaboration. `None` after `E0133` for one the run makes.
    fn chosen_array(&mut self, scope: &ElaboratorScope, init: BodyExpressionId) -> Option<BodyExpressionId> {
        let peeled = self.written_element(scope, init);
        match self.analog().folded_node(scope, peeled) {
            None => Some(peeled),
            Some(Some(array)) => Some(array.expression),
            Some(None) => {
                let span = self.state.design.expression_node(init).span;
                let message = "a reference to an array of carriers chooses its array by a condition that does not fold at elaboration: an array of carriers is hardware, chosen at elaboration or named (§1.4.7)".to_string();
                self.report(scope.values.file, Diagnostic::new("E0133", message, span, "an array of carriers chosen at run time"));
                None
            }
        }
    }

    /// The array `named` is: the one it stands for when it is the name of a `let` or a parameter.
    fn array_of_name(&self, scope: &ElaboratorScope, named: BodyExpressionId) -> BodyExpressionId {
        self.state.design.inside_parentheses(self.referenced_array(scope, named).unwrap_or(named))
    }

    /// The indexes of `named` (`g[r][c]`) that do not fold at elaboration, the innermost level first.
    fn indexes_of_the_run(&mut self, scope: &ElaboratorScope, named: BodyExpressionId) -> Vec<BodyExpressionId> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let (mut found, mut at) = (Vec::new(), named);
        while let BodyExpressionKind::Index { expression, index } = self.state.design.expression_node(at).kind {
            if self.state.constants.value(index, &bindings).is_err() {
                found.push(index);
            }
            at = self.named_place(scope, expression);
        }
        found
    }

    /// Whether every index of `named` (`g[k]`) folds at elaboration or is held already; one that does not is `E0188` naming it.
    fn indexes_fold(&mut self, scope: &ElaboratorScope, named: BodyExpressionId) -> bool {
        let unknown = self.indexes_of_the_run(scope, named).into_iter().find(|index| !scope.digital.array_indexes.contains_key(index));
        if let Some(index) = unknown {
            let span = self.state.design.expression_node(index).span;
            self.not_folded(scope, span, "the element of a reference to an array of carriers");
        }
        unknown.is_none()
    }

    /// Evaluates each index of `named` that does not fold, the outermost level first, and holds it by a local whose `let` is appended to
    /// `out`: every read of the index through the name bound to `named`, and by the commit to it, is that value. `None` after a
    /// diagnostic, which a range is: the carriers it names are known at elaboration.
    pub(super) fn hold_indexes(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, named: BodyExpressionId) -> Option<()> {
        for index in self.indexes_of_the_run(scope, named).into_iter().rev() {
            if matches!(self.state.design.expression_node(index).kind, BodyExpressionKind::Range { .. }) {
                let span = self.state.design.expression_node(index).span;
                self.not_folded(scope, span, "the element of a reference to an array of carriers");
                return None;
            }
            // what the index was where the name was bound before, in the iteration before of an unrolled loop, is gone
            scope.digital.array_indexes.remove(&index);
            let value = self.values().lower_before_its_lift(scope, index)?;
            let origin = self.expression_origin(index);
            let read = self.held(scope, out, "reference.index", value, &origin);
            self.state.values.expression_continuous[read.index()] = self.continuous(value);
            scope.digital.array_indexes.insert(index, read);
        }
        Some(())
    }

    /// The array the name `name`, a `let` or a parameter of an array of carriers or of nodes, stands for.
    pub(super) fn referenced_array(&self, scope: &ElaboratorScope, name: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(name).kind else { return None };
        let PomResolution::Declaration(binding) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        let array = self.named_hardware(scope, binding)?;
        matches!(self.typed_local(binding), Some(CheckedType::Array(..))).then_some(array)
    }

    /// Whether `argument`, given to a reference parameter, is a choice or a call and no name: the parameter is then bound to the
    /// place it gives, where the call stands.
    pub(in crate::elaboration) fn gives_a_reference(&self, argument: BodyExpressionId) -> bool {
        matches!(self.state.design.expression_node(self.state.design.inside_parentheses(argument)).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. })
    }

    /// Whether `expr` names one carrier that no value of the run chooses: a name, a field, or an element at indexes fixed at
    /// elaboration.
    pub(super) fn names_one_carrier(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, depth: usize) -> bool {
        if depth > Design::DEEPEST_REFERENCE {
            return false;
        }
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.names_one_carrier(scope, inner, depth + 1),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return false };
                if scope.digital.references.contains_key(&ReferenceName::Declared(decl)) {
                    return false;
                }
                match scope.digital.handles.get(&decl).copied() {
                    Some(bound) if bound != expr => self.names_one_carrier(scope, bound, depth + 1),
                    _ => true,
                }
            }
            BodyExpressionKind::Field { .. } => true,
            BodyExpressionKind::Index { expression: base, index } => {
                let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
                self.state.constants.value(index, &bindings).is_ok() && self.names_one_carrier(scope, base, depth + 1)
            }
            _ => false,
        }
    }

    /// What `init` stands for: its value lowered as a pair, held by a local whose `let` is appended to `out`. `None` after a
    /// diagnostic.
    pub(super) fn bound_reference(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, init: BodyExpressionId) -> Option<BoundReference> {
        let outer = scope.values.reference_selection.replace(ReferenceSelection::default());
        self.note_reference_positions(scope, init);
        let lowered = self.values().lower_expression(scope, init);
        let selection = std::mem::replace(&mut scope.values.reference_selection, outer);
        let selected = self.store_local(scope, out, "reference".to_string(), lowered?);
        Some(BoundReference { selection: selected, places: selection?.places })
    }

    /// The value of `init`, which names a bundle the run chooses, lowered as a pair whose first part numbers the bundle it takes, and
    /// the bundles it chooses among. `None` after a diagnostic.
    pub(in crate::elaboration) fn selected_bundles(&mut self, scope: &mut ElaboratorScope, init: BodyExpressionId) -> Option<(LoweredExpr, Vec<BundlePlace>)> {
        let outer = scope.values.reference_selection.replace(ReferenceSelection { bundles: Some(Vec::new()), ..ReferenceSelection::default() });
        self.note_reference_positions(scope, init);
        let lowered = self.values().lower_expression(scope, init);
        let selection = std::mem::replace(&mut scope.values.reference_selection, outer);
        Some((lowered?, selection?.bundles?))
    }

    /// The pair that numbers the bundle `expr` names among those of the bundle being bound. `None` after a diagnostic.
    fn lower_selected_bundle(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        let place = match self.structure().bundle_start(scope, expr) {
            BundleStart::Place(place) => place,
            // a bundle the run chose before, or a group of one: its places are numbered after those met so far
            BundleStart::Chosen(name) => return self.structure().lower_over_bundle(scope, name, |structure, scope| structure.digital().lower_selected_bundle(scope, expr)),
            BundleStart::NoBundle => {
                self.unknown_reference(scope, expr);
                return None;
            }
        };
        let bundles = scope.values.reference_selection.as_mut()?.bundles.as_mut()?;
        let which = bundles.len() as u64;
        bundles.push(place);
        let origin = self.expression_origin(expr);
        let (which, element) = (self.wide_integer(which, &origin), self.wide_integer(0, &origin));
        Some(self.emit(Expression::Tuple(vec![which, element]), ReferenceSelection::value_type(), origin))
    }

    /// Records `root`, an expression that gives the reference being bound, and every source of its value.
    fn note_reference_positions(&self, scope: &mut ElaboratorScope, root: BodyExpressionId) {
        let Some(selection) = scope.values.reference_selection.as_mut() else { return };
        let mut open = vec![root];
        while let Some(at) = open.pop() {
            // an arm that returns gives the choice no value: what it returns is a position of its own (`note_returned_references`)
            if matches!(self.state.design.expression_node(at).kind, BodyExpressionKind::Return(_)) || !selection.positions.insert(at) {
                continue;
            }
            open.extend(BodyWalk::new(self.state.design).value_sources(at));
        }
    }

    /// Makes the values the body of the function `call` runs gives, its last expression and that of each `return`, positions of
    /// the reference being bound: the call is then inlined as any function that takes a reference is, and gives the pair. `false`
    /// after a diagnostic.
    pub(in crate::elaboration) fn note_returned_references(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> bool {
        let (callee, operands) = (self.state.types.callee(call), self.functions().method_operands(call));
        let function = match (callee, operands) {
            (Some(Callee::Function(function) | Callee::Method(function)), _) => Some(function),
            (Some(Callee::Bound { item }), Some((receiver, _))) => match self.typed(receiver) {
                Some(held) => self.values().bound_implementation(call, item, &held),
                None => None,
            },
            _ => None,
        };
        let body = function.and_then(|function| match &self.state.design.declaration_data(function).kind {
            DeclarationKind::Fn(written) => written.body.clone(),
            _ => None,
        });
        let Some(body) = body else {
            self.unknown_reference(scope, call);
            return false;
        };
        let returned = self.body_expressions(&body).into_iter().filter_map(|inside| match self.state.design.expression_node(inside).kind {
            BodyExpressionKind::Return(value) => value,
            _ => None,
        });
        for given in self.state.design.block_tail(&body).into_iter().chain(returned).collect::<Vec<_>>() {
            self.note_reference_positions(scope, given);
        }
        true
    }

    /// The pair `(which, element)` of the carrier `expr`, a name or an element that gives the reference being bound. `None`
    /// after a diagnostic.
    pub(in crate::elaboration) fn lower_selected_place(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<LoweredExpr> {
        if scope.values.reference_selection.as_ref().is_some_and(|selection| selection.bundles.is_some()) {
            return self.lower_selected_bundle(scope, expr);
        }
        // a field of a bundle the run chose is that field of each
        if let Some(name) = self.structure().run_chosen_bundle(scope, expr) {
            return self.structure().lower_over_bundle(scope, name, |structure, scope| structure.digital().lower_selected_place(scope, expr));
        }
        let origin = self.expression_origin(expr);
        let element = self.written_element(scope, expr);
        if element != self.named_place(scope, expr) {
            return self.lower_reference_given(scope, element, &origin);
        }
        if let Some(reference) = self.chosen_reference(scope, expr) {
            return self.selected_again(scope, &reference, &origin);
        }
        if let Some(bound) = self.bound_name(scope, expr) {
            return self.lower_reference_given(scope, bound, &origin);
        }
        if !matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Path(_) | BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. }) {
            self.unknown_reference(scope, expr);
            return None;
        }
        let (array, indexes) = self.indexed_name(scope, expr);
        if !indexes.is_empty() && self.is_written_array(array) {
            return self.lower_picked_element(scope, (array, &indexes), &origin);
        }
        let named = self.element_at(scope, expr, (array, indexes));
        self.lower_looked_up_place(scope, expr, named, &origin)
    }

    /// The pair of the carrier `expr` gives the reference being bound, in a position of its own: a choice made before, or `expr`
    /// lowered as what gives the reference. `None` after a diagnostic.
    pub(super) fn lower_reference_given(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, origin: &IrOrigin) -> Option<LoweredExpr> {
        if let Some(reference) = self.chosen_reference(scope, expr) {
            return self.selected_again(scope, &reference, origin);
        }
        self.note_reference_positions(scope, expr);
        self.values().lower_expression(scope, expr)
    }

    /// The pair of the carrier `expr` names, which is the element `named` where it is one of an array of carriers. `None` after a
    /// diagnostic.
    pub(super) fn lower_looked_up_place(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, named: ElementLookup, origin: &IrOrigin) -> Option<LoweredExpr> {
        let (place, element) = match named {
            // an element of an array of resolved carriers is a carrier of its own; the run chooses it among them all
            ElementLookup::Found(ElementRef { carrier, constant: Some(at), separate: Some(_), .. }) => (ReferencePlace::Carrier { carrier: carrier + at as u32, element: None }, None),
            ElementLookup::Found(ElementRef { carrier, index, separate: Some(count), .. }) => return self.selected_carrier(scope, (carrier, count), index, origin),
            ElementLookup::Found(ElementRef { carrier, constant: Some(at), .. }) => (ReferencePlace::Carrier { carrier, element: Some(PlaceElement::Fixed(at)) }, None),
            ElementLookup::Found(ElementRef { carrier, index, .. }) => (ReferencePlace::Carrier { carrier, element: Some(PlaceElement::Selected) }, Some(index)),
            ElementLookup::Failed => return None,
            ElementLookup::Part(_) => {
                self.unknown_reference(scope, expr);
                return None;
            }
            ElementLookup::No if let Some(param) = self.param_of(scope, expr) => {
                let value_type = self.typed(expr).and_then(|held| self.value_type(&held))?;
                (ReferencePlace::Param { param, value_type }, None)
            }
            ElementLookup::No => {
                let carrier = self.carrier_of(scope, expr)?;
                if self.state.digital.structure.carriers[carrier as usize].count.is_some() {
                    self.unknown_reference(scope, expr);
                    return None;
                }
                (ReferencePlace::Carrier { carrier, element: None }, None)
            }
        };
        let selection = scope.values.reference_selection.as_mut()?;
        let which = selection.places.len() as u64;
        selection.places.push(place);
        let which = self.wide_integer(which, origin);
        let element = match element {
            Some(index) => self.emit(Expression::Cast { expression: index, to: ValueType::UnsignedInteger(64) }, ValueType::UnsignedInteger(64), origin.clone()),
            None => self.wide_integer(0, origin),
        };
        Some(self.emit(Expression::Tuple(vec![which, element]), ReferenceSelection::value_type(), origin.clone()))
    }

    /// The pair of the carrier the position `index` chooses among the `count` from `first` on, each a place of the reference being bound.
    fn selected_carrier(&mut self, scope: &mut ElaboratorScope, (first, count): (u32, u64), index: LoweredExpr, origin: &IrOrigin) -> Option<LoweredExpr> {
        let selection = scope.values.reference_selection.as_mut()?;
        let met = selection.places.len() as u64;
        selection.places.extend((0..count).map(|at| ReferencePlace::Carrier { carrier: first + at as u32, element: None }));
        let (position, met, element) = (self.checked_position(index, count, origin), self.wide_integer(met, origin), self.wide_integer(0, origin));
        let which = self.emit(Expression::Binary { operator: BinaryOp::Add, left: position, right: met }, ValueType::UnsignedInteger(64), origin.clone());
        Some(self.emit(Expression::Tuple(vec![which, element]), ReferenceSelection::value_type(), origin.clone()))
    }

    /// The pair of `reference`, one bound before, among the places of the one being bound: its places follow those met so far.
    fn selected_again(&mut self, scope: &mut ElaboratorScope, reference: &BoundReference, origin: &IrOrigin) -> Option<LoweredExpr> {
        let selection = scope.values.reference_selection.as_mut()?;
        let first = selection.places.len() as u64;
        selection.places.extend(reference.places.iter().cloned());
        let (which, element) = (self.selected_part(reference, 0, origin), self.selected_part(reference, 1, origin));
        let first = self.wide_integer(first, origin);
        let which = self.emit(Expression::Binary { operator: BinaryOp::Add, left: which, right: first }, ValueType::UnsignedInteger(64), origin.clone());
        Some(self.emit(Expression::Tuple(vec![which, element]), ReferenceSelection::value_type(), origin.clone()))
    }

    /// The expression the reference name `expr` was bound to, when it is one.
    pub(super) fn bound_name(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return None };
        let PomResolution::Declaration(name) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
        scope.digital.handles.get(&name).copied().filter(|bound| *bound != expr)
    }

    /// `E0133` for a reference bound to what names no carrier or bundle and chooses none by its form.
    pub(in crate::elaboration) fn unknown_reference(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) {
        let span = self.state.design.expression_node(expr).span;
        let message = "a reference whose carrier is computed: a carrier is named, or chosen by an `if`, a `match`, a `loop` or a function that gives it with no recursion (§1.4.7, §3.1.5)".to_string();
        self.report(scope.values.file, Diagnostic::new("E0133", message, span, "no carrier named"));
    }

    /// The part `index` of the pair `reference` holds: 0 for `which`, 1 for `element`.
    fn selected_part(&mut self, reference: &BoundReference, index: u32, origin: &IrOrigin) -> LoweredExpr {
        let pair = self.emit(Expression::Local(reference.selection), ReferenceSelection::value_type(), origin.clone());
        self.emit(Expression::Field { expression: pair, index }, ValueType::UnsignedInteger(64), origin.clone())
    }

    /// Whether `reference` chose its place `which`.
    fn selects_place(&mut self, reference: &BoundReference, which: usize, origin: &IrOrigin) -> LoweredExpr {
        let (chosen, wanted) = (self.selected_part(reference, 0, origin), self.wide_integer(which as u64, origin));
        self.emit(Expression::Binary { operator: BinaryOp::Eq, left: chosen, right: wanted }, ValueType::Bool, origin.clone())
    }

    /// The element of the array of carriers `carrier` that `element` is; `None` for a carrier that is no array.
    fn element_of_place(&mut self, reference: &BoundReference, (carrier, element): (u32, Option<PlaceElement>), origin: &IrOrigin) -> Option<ElementRef> {
        let (index, constant) = match element? {
            PlaceElement::Fixed(at) => (self.wide_integer(at, origin), Some(at)),
            PlaceElement::Selected => (self.selected_part(reference, 1, origin), None),
        };
        Some(ArrayBase::of_carrier(carrier).element(index, constant))
    }

    /// The value `read` gives for the place `reference` chose: a chain of tests of the places before the last.
    fn dispatched(&mut self, scope: &ElaboratorScope, reference: &BoundReference, origin: &IrOrigin, mut read: impl FnMut(&mut Self, &ElaboratorScope, &ReferencePlace) -> LoweredExpr) -> Option<LoweredExpr> {
        let mut chosen: Option<LoweredExpr> = None;
        for (which, place) in reference.places.iter().enumerate().rev() {
            let value = read(self, scope, place);
            chosen = Some(match chosen {
                None => value,
                Some(otherwise) => {
                    let condition = self.selects_place(reference, which, origin);
                    let ty = self.type_of(value);
                    self.emit(Expression::If { condition, then: value, otherwise }, ty, origin.clone())
                }
            });
        }
        chosen
    }

    /// A read of a new local named `name` holding `value`, its `let` appended to `out`.
    pub(super) fn held(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, name: &str, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let ty = self.type_of(value);
        let local = self.store_local(scope, out, name.to_string(), value);
        self.emit(Expression::Local(local), ty, origin.clone())
    }

    /// A read of the reference `reference`: the value of the carrier it stands for. `None` for one that names no place, which
    /// every path that would bind it left before.
    pub(in crate::elaboration) fn read_reference(&mut self, scope: &ElaboratorScope, reference: &BoundReference, origin: IrOrigin) -> Option<LoweredExpr> {
        self.dispatched(scope, reference, &origin, |this, scope, place| match place {
            ReferencePlace::Param { param, value_type } => this.emit(Expression::Param(*param), value_type.clone(), origin.clone()),
            ReferencePlace::Carrier { carrier, element } => match this.element_of_place(reference, (*carrier, *element), &origin) {
                Some(element) => this.carrier_element_read(scope, element, origin.clone()),
                None => this.carrier_read(*carrier, origin.clone()),
            },
        })
    }

    /// What the name `expr` stands for when it is bound to a carrier the run chooses, itself or through the name it was bound to.
    pub(super) fn chosen_reference(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BoundReference> {
        let expr = self.named_place(scope, expr);
        if let Some(reference) = scope.digital.references.get(&ReferenceName::Element(expr)) {
            return Some(reference.clone());
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return None };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        match (scope.digital.references.get(&ReferenceName::Declared(decl)), scope.digital.handles.get(&decl)) {
            (Some(reference), _) => Some(reference.clone()),
            (None, Some(bound)) if *bound != expr => self.chosen_reference(scope, *bound),
            _ => None,
        }
    }

    /// `prev()` through the reference `reference`: that of the carrier it stands for.
    pub(super) fn previous_of_reference(&mut self, scope: &ElaboratorScope, reference: &BoundReference, origin: IrOrigin) -> Option<LoweredExpr> {
        self.dispatched(scope, reference, &origin, |this, scope, place| match place {
            ReferencePlace::Param { param, value_type } => this.emit(Expression::ParamPrevious(*param), value_type.clone(), origin.clone()),
            ReferencePlace::Carrier { carrier, element } => match this.element_of_place(reference, (*carrier, *element), &origin) {
                Some(element) => this.element_previous(scope, element, origin.clone()),
                None => this.previous(*carrier, origin.clone()),
            },
        })
    }

    /// `changed()` through the reference `reference`, read in a reaction body: whether the carrier it stands for changed in this
    /// microstep (§13 rule 2). A choice the run makes there has no place in a guard, so each carrier's own event is read.
    pub(super) fn change_of_reference(&mut self, scope: &ElaboratorScope, reference: &BoundReference, origin: IrOrigin) -> Option<LoweredExpr> {
        self.dispatched(scope, reference, &origin, |this, scope, place| {
            let source = match place {
                ReferencePlace::Param { param, .. } => EventSource::ParamChanged(*param),
                ReferencePlace::Carrier { carrier, element } => match this.element_of_place(reference, (*carrier, *element), &origin) {
                    Some(element) => return this.element_changed(scope, element, origin.clone()),
                    None => EventSource::Changed(*carrier),
                },
            };
            let event = this.read_event(&source, &[], &origin);
            this.emit(Expression::Fired(event), ValueType::Bool, origin.clone())
        })
    }

    /// The reference a commit at `place` writes through: the name of a `let` of a reference type, followed to what it stands
    /// for. A name bound to one carrier gives that expression, one bound to a choice gives it.
    pub(super) fn committed_reference(&self, scope: &ElaboratorScope, place: BodyExpressionId) -> Option<(Option<BodyExpressionId>, Option<BoundReference>)> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.state.design.inside_parentheses(place)).kind else { return None };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        if !self.state.types.handle(decl) || !matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Binding(_)) {
            return None;
        }
        Some((scope.digital.handles.get(&decl).copied(), scope.digital.references.get(&ReferenceName::Declared(decl)).cloned()))
    }

    /// The statement that commits `value` after `after` to the place `reference` chose, or to the part of its value the steps `below`
    /// name: one commit of each place, under the test of it. `None` after a diagnostic.
    pub(super) fn commit_statement(&mut self, scope: &mut ElaboratorScope, reference: &BoundReference, (span, origin): (crate::msl::Span, &IrOrigin), below: &[ElementCommitStep], (value, after): (LoweredExpr, Option<LoweredExpr>)) -> Option<LoweredStmt> {
        let mut chosen: Option<LoweredStmt> = None;
        for (which, place) in reference.places.iter().enumerate().rev() {
            let ReferencePlace::Carrier { carrier, element } = place else {
                self.internal_error("a commit to a param, which the checker refuses");
                return None;
            };
            let element = self.element_of_place(reference, (*carrier, *element), origin);
            let path = self.path_into(scope, *carrier, below)?;
            let target = PlaceTarget { path, element: element.as_ref().map(|element| element.index), constant: element.and_then(|element| element.constant), ..PlaceTarget::of_carrier(*carrier) };
            self.record_drive_site(&target, DriveWay::Commit, scope.values.file, span);
            self.state.digital.structure.committed.insert(target.carrier);
            let commit = self.guarded_commit(scope, SignalCommit { carrier: target.carrier, value, after, target: target.commit_target() }, (span, origin))?;
            chosen = Some(match chosen {
                None => commit,
                Some(otherwise) => {
                    let condition = self.selects_place(reference, which, origin);
                    let [then, otherwise] = [commit, otherwise].map(|statement| self.emit(Expression::Block { statements: vec![statement], value: None }, ValueType::Unit, origin.clone()));
                    let dispatched = self.emit(Expression::If { condition, then, otherwise }, ValueType::Unit, origin.clone());
                    self.statement(Statement::Expression(dispatched))
                }
            });
        }
        chosen
    }
}
