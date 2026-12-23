//! What a name or an expression of a bundle type stands for (part II §7 rule 9, P2.8): the one path of a bundle bound by a `let`,
//! passed, returned or chosen.
//!
//! A bundle has no value, so nothing holds one: a name stands for the place of a port or a signal, resolved where the name is
//! bound. A choice elaboration makes folds to one place, as that of a node does (`analog/node_choice.rs`). One the run makes is
//! bound as a reference to a carrier is (`digital/references.rs`): its initializer is lowered once, in place, as the number of
//! the place it takes, and whatever reads a field through the name is lowered once for each place, with the name standing for it,
//! under the test of that number. Where the bundle makes structure (a connection, the target of a contribution) such a choice is
//! `E0133`.

use super::StructureLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, StatementId as LoweredStmt, Terminal, ValueType};

use crate::elaboration::digital::emitting_callables::InlinedArgument;
use crate::elaboration::digital::references::ReferenceSelection;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BundlePlace, DeclarationId, PomResolution};
use crate::refusal::forms::ValueForm;
use crate::types::CheckedType;

/// What names a bundle: a declared name, or a choice or a call read where it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) enum BundleName {
    /// A `let` or a parameter.
    Declared(DeclarationId),
    /// The choice or the call itself.
    Written(BodyExpressionId),
}

/// What a name of a bundle is bound to.
#[derive(Clone)]
pub(in crate::elaboration) enum BoundBundle {
    /// One bundle.
    Place(BundlePlace),
    /// The one the run chose where the name was bound.
    Chosen(ChosenBundle),
}

/// A bundle the run chooses.
#[derive(Clone)]
pub(in crate::elaboration) struct ChosenBundle {
    /// The expression that chooses it, read again by code that holds no local.
    initializer: BodyExpressionId,
    /// The local that holds the pair whose first part is the place chosen.
    selection: u32,
    /// The places it chooses among, in the order the pair counts them.
    places: Vec<BundlePlace>,
}

/// What an expression stands for as a bundle, or as a field of one.
pub(in crate::elaboration) enum BundleStart {
    /// One place.
    Place(BundlePlace),
    /// A place of the bundle the run chose under this name.
    Chosen(BundleName),
    /// No bundle.
    NoBundle,
}

impl StructureLowering<'_, '_, '_> {
    /// What `expr` stands for in `scope`: a name through what it is bound to, a field or an element from what its chain starts at,
    /// a choice or a call through the fold of it. A name of no bundle gives its own declaration, which no chain of a bundle starts at.
    pub(in crate::elaboration) fn bundle_start(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> BundleStart {
        let expr = self.peel_parentheses(expr);
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(named)) => self.named_start(scope, expr, named),
                _ => BundleStart::NoBundle,
            },
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } => {
                let start = self.state.design.bundle_chain_start(expr);
                match self.bundle_start(scope, start) {
                    BundleStart::Place(place) => self.state.design.bundle_place_through(expr, place).map_or(BundleStart::NoBundle, BundleStart::Place),
                    other => other,
                }
            }
            BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } if self.is_bundle(self.typed(expr).as_ref()) => self.chosen_start(scope, expr),
            _ => BundleStart::NoBundle,
        }
    }

    /// What the name `named`, written at `expr`, stands for.
    fn named_start(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, named: DeclarationId) -> BundleStart {
        let name = BundleName::Declared(named);
        match scope.digital.bundles.get(&name) {
            Some(BoundBundle::Place(place)) => return BundleStart::Place(place.clone()),
            Some(BoundBundle::Chosen(_)) => return BundleStart::Chosen(name),
            None => {}
        }
        let bound = match scope.digital.handles.get(&named).copied() {
            Some(bound) => Some(bound),
            // a `let` of a module body stands for its value, wherever it is read
            None if self.is_bundle(self.typed_local(named).as_ref()) => self.body_let_value(named),
            None => None,
        };
        match bound.filter(|bound| *bound != expr) {
            Some(bound) => self.bundle_start(scope, bound),
            None => BundleStart::Place(BundlePlace { declaration: named, elements: Vec::new() }),
        }
    }

    /// What the choice or the call `expr` of a bundle stands for: the place it folds to, else the choice itself.
    fn chosen_start(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> BundleStart {
        let name = BundleName::Written(expr);
        if let Some(BoundBundle::Place(place)) = scope.digital.bundles.get(&name) {
            return BundleStart::Place(place.clone());
        }
        match self.analog().folded_node(scope, expr) {
            Some(Some(folded)) => match folded.place {
                Some(place) => BundleStart::Place(place),
                None if folded.expression != expr => self.bundle_start(scope, folded.expression),
                None => BundleStart::NoBundle,
            },
            Some(None) => BundleStart::Chosen(name),
            None => BundleStart::NoBundle,
        }
    }

    /// The name of the bundle the run chose that `expr`, or the chain of fields it is, is read of.
    pub(in crate::elaboration) fn run_chosen_bundle(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BundleName> {
        match self.bundle_start(scope, expr) {
            BundleStart::Chosen(name) => Some(name),
            BundleStart::Place(_) | BundleStart::NoBundle => None,
        }
    }

    /// The bundle the run chose that the value `expr` reads a field of: a field, an element of one, and a carrier method or an
    /// event of one, which are read whole for each place.
    pub(in crate::elaboration) fn bundle_read_by(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BundleName> {
        let read = match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } => expr,
            BodyExpressionKind::MethodCall { receiver, .. } if self.state.types.builtin(expr).is_some() || self.state.types.event_read(expr) || self.typed(expr) == Some(CheckedType::Event) => *receiver,
            _ => return None,
        };
        self.run_chosen_bundle(scope, read)
    }

    /// What a name bound to `init` stands for, when that is known with nothing lowered: one place, or what another name of a bundle
    /// does. `None` for a choice the run makes in `init` itself, for a field of a bundle it chose, and for what is no bundle.
    pub(in crate::elaboration) fn bound_bundle(&mut self, scope: &ElaboratorScope, init: BodyExpressionId) -> Option<BoundBundle> {
        if !self.is_bundle(self.typed(init).as_ref()) {
            return None;
        }
        match self.bundle_start(scope, init) {
            BundleStart::Place(place) => Some(BoundBundle::Place(place)),
            BundleStart::Chosen(name) if matches!(self.state.design.expression_node(self.peel_parentheses(init)).kind, BodyExpressionKind::Path(_)) => scope.digital.bundles.get(&name).cloned(),
            BundleStart::Chosen(_) | BundleStart::NoBundle => None,
        }
    }

    /// Binds `binding`, a `let` of a bundle type, to what `init` names. The indexes of an element of an array of bundles are read where
    /// a field is: one that reads a local assigned later is `E0188`. `false` after a diagnostic.
    pub(in crate::elaboration) fn bind_bundle(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, init: BodyExpressionId) -> bool {
        let Some(named) = self.bundle_argument(scope, out, binding, init) else { return false };
        if let InlinedArgument::Bundle { bundle, .. } = &named
            && !self.indexes_stay(scope, bundle)
        {
            return false;
        }
        named.bind(scope);
        true
    }

    /// What the name `binding` of a bundle type, a `let` or a parameter, stands for when it is given `init`; it is not bound yet. The
    /// choice the run makes is held by a local whose `let` is appended to `out`. `None` after a diagnostic.
    pub(in crate::elaboration) fn bundle_argument(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, init: BodyExpressionId) -> Option<InlinedArgument> {
        let known = self.bound_bundle(scope, init);
        let bundle = match (known, self.bundle_start(scope, init)) {
            (Some(bound), _) => bound,
            (None, BundleStart::Place(place)) => BoundBundle::Place(place),
            // code that holds no local reads the choice where a field is read
            (None, BundleStart::Chosen(_)) if scope.values.inline_lets || scope.digital.no_locals => return Some(InlinedArgument::Handle { parameter: binding, target: init }),
            (None, BundleStart::Chosen(_)) => {
                let (pair, places) = self.digital().selected_bundles(scope, init)?;
                let selection = self.digital().store_local(scope, out, "bundle".to_string(), pair);
                BoundBundle::Chosen(ChosenBundle { initializer: init, selection, places })
            }
            (None, BundleStart::NoBundle) => {
                self.unknown_bundle(scope, init);
                return None;
            }
        };
        Some(InlinedArgument::Bundle { parameter: binding, bundle })
    }

    /// Whether every index of the places of `bound` reads the same wherever a field is read; one that does not is `E0188`.
    fn indexes_stay(&mut self, scope: &ElaboratorScope, bound: &BoundBundle) -> bool {
        let places = match bound {
            BoundBundle::Place(place) => std::slice::from_ref(place),
            BoundBundle::Chosen(chosen) => chosen.places.as_slice(),
        };
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        for index in places.iter().flat_map(|place| place.elements.iter().copied()) {
            if self.state.constants.value(index, &bindings).is_err() && !self.analog().chooses_as_bound(index) {
                let span = self.state.design.expression_node(index).span;
                self.digital().not_folded(scope, span, "the element of an array of bundles a `let` names, whose index is assigned after it,");
                return false;
            }
        }
        true
    }

    /// The refusal of a bundle not known where it is named.
    fn unknown_bundle(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) {
        let span = self.state.design.expression_node(expr).span;
        self.refuse(scope.values.file, span, ValueForm::ReferenceOfUnknownCarriers);
    }

    /// `E0133`: the bundle `expr` names makes structure, and the run chooses it.
    pub(in crate::elaboration) fn refuse_run_chosen_bundle(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) {
        let span = self.state.design.expression_node(expr).span;
        let message = "a bundle chosen by a condition that does not fold at elaboration chooses hardware at run time: a bundle is hardware, chosen at elaboration or named (§1.4.7)".to_string();
        self.report(scope.values.file, Diagnostic::new("E0133", message, span, "a bundle chosen at run time"));
    }

    /// What `lower` gives for the place the run chose under `name`: lowered once for each, with the name standing for it, under the
    /// test of the number of the place. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_over_bundle(&mut self, scope: &mut ElaboratorScope, name: BundleName, mut lower: impl FnMut(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let origin = match name {
            BundleName::Declared(named) => self.state.locator.declaration(named),
            BundleName::Written(written) => self.expression_origin(written),
        };
        let (statements, pair, places) = self.bundle_choice(scope, name, &origin)?;
        let outer = scope.digital.bundles.get(&name).cloned();
        let mut chosen: Option<LoweredExpr> = None;
        for (which, place) in places.into_iter().enumerate().rev() {
            scope.digital.bundles.insert(name, BoundBundle::Place(place));
            let Some(value) = lower(self, scope) else {
                chosen = None;
                break;
            };
            chosen = Some(match chosen {
                None => value,
                Some(otherwise) => self.where_chosen((pair, which), value, otherwise, &origin),
            });
        }
        match outer {
            Some(outer) => scope.digital.bundles.insert(name, outer),
            None => scope.digital.bundles.remove(&name),
        };
        let value = chosen?;
        if statements.is_empty() {
            return Some(value);
        }
        let ty = self.type_of(value);
        Some(self.emit(Expression::Block { statements, value: Some(value) }, ty, origin))
    }

    /// `value` where the pair `pair` numbers the place `which`, else `otherwise`.
    fn where_chosen(&mut self, (pair, which): (LoweredExpr, usize), value: LoweredExpr, otherwise: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let count = ValueType::UnsignedInteger(64);
        let chosen = self.emit(Expression::Field { expression: pair, index: 0 }, count.clone(), origin.clone());
        let wanted = self.emit(Expression::Integer(which as i128), count, origin.clone());
        let condition = self.emit(Expression::Binary { operator: BinaryOp::Eq, left: chosen, right: wanted }, ValueType::Bool, origin.clone());
        let ty = self.type_of(value);
        self.emit(Expression::If { condition, then: value, otherwise }, ty, origin.clone())
    }

    /// The pair that numbers the place the run chose under `name`, the statements that hold it and the places it chooses among.
    /// `None` after a diagnostic.
    fn bundle_choice(&mut self, scope: &mut ElaboratorScope, name: BundleName, origin: &IrOrigin) -> Option<(Vec<LoweredStmt>, LoweredExpr, Vec<BundlePlace>)> {
        let initializer = match (scope.digital.bundles.get(&name), name) {
            (Some(BoundBundle::Chosen(chosen)), _) if !scope.reads_lets_as_values() => {
                let (selection, places) = (chosen.selection, chosen.places.clone());
                let pair = self.emit(Expression::Local(selection), ReferenceSelection::value_type(), origin.clone());
                return Some((Vec::new(), pair, places));
            }
            (Some(BoundBundle::Chosen(chosen)), _) => chosen.initializer,
            (_, BundleName::Written(written)) => written,
            (_, BundleName::Declared(_)) => return None,
        };
        let (pair, places) = self.digital().selected_bundles(scope, initializer)?;
        if scope.digital.no_locals {
            return Some((Vec::new(), pair, places));
        }
        let mut statements = Vec::new();
        let selection = self.digital().store_local(scope, &mut statements, "bundle".to_string(), pair);
        let pair = self.emit(Expression::Local(selection), ReferenceSelection::value_type(), origin.clone());
        Some((statements, pair, places))
    }

    /// Every place the field `expr` may name: its own, or that of each bundle the run may choose. `None` when it is no field of a
    /// bundle the run chooses.
    pub(in crate::elaboration) fn run_chosen_places(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Vec<BundlePlace>> {
        self.run_chosen_bundle(scope, expr)?;
        let places = self.places_of(scope, expr);
        Some(places)
    }

    /// Every place `expr` may stand for in `scope`, through the names and the choices on the way.
    fn places_of(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Vec<BundlePlace> {
        let expr = self.peel_parentheses(expr);
        let name = match self.bundle_start(scope, expr) {
            BundleStart::Place(place) => return vec![place],
            BundleStart::NoBundle => return Vec::new(),
            BundleStart::Chosen(name) => name,
        };
        if matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. }) {
            let start = self.state.design.bundle_chain_start(expr);
            return self.places_of(scope, start).into_iter().filter_map(|place| self.state.design.bundle_place_through(expr, place)).collect();
        }
        if let Some(BoundBundle::Chosen(chosen)) = scope.digital.bundles.get(&name) {
            return chosen.places.clone();
        }
        match name {
            // a name bound to a choice elsewhere: the places of what it is bound to
            BundleName::Written(written) if written != expr => self.places_of(scope, written),
            BundleName::Written(written) => self.analog().leaves_of_choice(scope, written).into_iter().filter(|leaf| *leaf != written).flat_map(|leaf| self.places_of(scope, leaf)).collect(),
            BundleName::Declared(_) => Vec::new(),
        }
    }

    /// The node the leaf `place` of a bundle is. `None` after a diagnostic.
    pub(in crate::elaboration) fn bundle_terminal(&mut self, scope: &ElaboratorScope, place: &BundlePlace) -> Option<Terminal> {
        self.leaf_node_run(scope, place).and_then(|nodes| nodes.first().copied())
    }
}
