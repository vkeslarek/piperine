//! The elaboration's walk from a signal to what reads it (`analog/explicit_readers.rs`).

use std::collections::BTreeSet;
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BehaviorKind, BinaryOperator, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, LanguageItem, PomResolution};
use crate::types::{Builtin, Callee};
use crate::elaboration::analog::explicit_readers::*;

impl Elaboration<'_, '_> {
    /// Who evaluates the expressions `reads` of `module`, each through the `let`s of the module's body that hold it and the operators it
    /// is given to.
    pub(in crate::elaboration) fn readers_of(&self, module: DeclarationId, reads: impl IntoIterator<Item = BodyExpressionId>) -> SignalReaders {
        let mut readers = SignalReaders::default();
        let mut followed = BTreeSet::new();
        let mut open: Vec<SignalRead> = reads.into_iter().map(|expression| SignalRead { module, expression, is_named: false, is_inside: false }).collect();
        while let Some(read) = open.pop() {
            let places = self.places_of(read.expression);
            readers.analog |= places.solve && !read.is_inside;
            if !places.code {
                continue;
            }
            let given = self.port_given(read.expression);
            if let Some((operator, port)) = given.filter(|(_, port)| followed.insert(*port)) {
                open.extend(self.names_of(operator, port).map(|expression| SignalRead { module: operator, expression, is_inside: true, ..read }));
            }
            match self.body_let_around(read.expression) {
                Some(item) => {
                    if followed.insert(item) {
                        let held = self.reads_of_a_let(read.module, item);
                        open.extend(held.into_iter().map(|expression| SignalRead { expression, is_named: true, ..read }));
                    }
                }
                None => {
                    readers.other |= !read.is_inside;
                    readers.direct |= given.is_none() && !read.is_named && !self.is_read_at_the_start(read.expression);
                }
            }
        }
        readers
    }

    /// Who evaluates `read`: the solve, or else the code it stands in, unless it is the argument of a function written in MSL, whose body
    /// says it, through every function the parameter is given to in turn.
    fn places_of(&self, read: BodyExpressionId) -> ReadPlaces {
        let mut places = ReadPlaces::default();
        let mut followed = BTreeSet::new();
        let mut open = vec![read];
        while let Some(read) = open.pop() {
            if self.is_read_by_the_solve(read) {
                places.solve = true;
            } else if let Some((function, parameter)) = self.parameter_given(read) {
                if followed.insert(parameter) {
                    open.extend(self.names_of(function, parameter));
                }
            } else {
                places.code = true;
            }
        }
        places
    }

    /// The function written in MSL a call gives `expression` to, whole, and the parameter that takes it.
    fn parameter_given(&self, expression: BodyExpressionId) -> Option<(DeclarationId, DeclarationId)> {
        let design = self.state.design;
        let (call, slot) = self.argument_slot(expression)?;
        let Some(Callee::Function(function)) = self.state.types.callee(call) else { return None };
        if !matches!(&design.declaration_data(function).kind, DeclarationKind::Fn(declared) if declared.body.is_some()) {
            return None;
        }
        let mut parameters = design.declaration_data(function).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::FnParam(_)));
        Some((function, *parameters.nth(slot)?))
    }

    /// The operator a placement gives `expression` to, whole, and the port that takes it.
    fn port_given(&self, expression: BodyExpressionId) -> Option<(DeclarationId, DeclarationId)> {
        let design = self.state.design;
        let (call, slot) = self.argument_slot(expression)?;
        let Some(Callee::Module(operator)) = self.state.types.callee(call) else { return None };
        let mut ports = design.declaration_data(operator).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::Port(_)));
        Some((operator, *ports.nth(slot)?))
    }

    /// The call `expression` is a whole argument of, in parentheses or not, and the parameter or port, by its place, that takes it.
    fn argument_slot(&self, expression: BodyExpressionId) -> Option<(BodyExpressionId, usize)> {
        let design = self.state.design;
        let call = std::iter::successors(design.parent_expression(expression), |around| design.parent_expression(*around))
            .find(|around| design.inside_parentheses(*around) != expression)?;
        let slot = self.state.types.binding(call)?.iter().position(|argument| argument.is_some_and(|given| design.inside_parentheses(given) == expression))?;
        Some((call, slot))
    }

    /// Every expression of `owner`, a module or a function, that names `declaration`.
    fn names_of(&self, owner: DeclarationId, declaration: DeclarationId) -> impl Iterator<Item = BodyExpressionId> {
        let expressions = match &self.state.design.declaration_data(owner).kind {
            DeclarationKind::Fn(declared) => declared.body.as_ref().map(|body| self.body_expressions(body)).unwrap_or_default(),
            _ => self.module_expressions(owner),
        };
        expressions.into_iter().filter(move |expression| self.state.design.path_declaration(*expression) == Some(declaration))
    }

    /// Whether `read` is evaluated only where an event that fires at the start alone did: it is guarded by one (`init() && potential(a) >
    /// 0.0`). A `set` before the run binds the param, so no change of one shares that instant.
    fn is_read_at_the_start(&self, read: BodyExpressionId) -> bool {
        let design = self.state.design;
        let mut inside = read;
        while let Some(around) = design.parent_expression(inside) {
            if let BodyExpressionKind::Binary { op: BinaryOperator::And, left, right } = &design.expression_node(around).kind
                && *right == inside
                && self.fires_at_the_start_alone(*left)
            {
                return true;
            }
            inside = around;
        }
        false
    }

    /// Whether `event` is the change of a carrier that nothing writes, itself or as the result of an operator (`init()`): its one change is
    /// the initial value.
    fn fires_at_the_start_alone(&self, event: BodyExpressionId) -> bool {
        let design = self.state.design;
        let event = self.event_of_operators(event);
        let BodyExpressionKind::MethodCall { receiver, .. } = &design.expression_node(event).kind else { return false };
        self.state.types.builtin(event) == Some(Builtin::Changed)
            && design.path_declaration(*receiver).is_some_and(|signal| matches!(design.declaration_data(signal).kind, DeclarationKind::Signal(_)) && !design.is_written(signal))
    }

    /// `event`, or the result of the operator it places, through every operator placed as a result in turn; the placement itself where an
    /// operator places itself.
    fn event_of_operators(&self, event: BodyExpressionId) -> BodyExpressionId {
        let design = self.state.design;
        let mut event = design.inside_parentheses(event);
        let mut followed = BTreeSet::new();
        while let Some(Callee::Module(operator)) = self.state.types.callee(event) {
            let DeclarationKind::Module(data) = &design.declaration_data(operator).kind else { break };
            let Some(result) = data.result.filter(|_| followed.insert(operator)) else { break };
            event = design.inside_parentheses(result);
        }
        event
    }

    /// Whether `read` stands in an `analog` block or in the argument of a function over a carrier.
    fn is_read_by_the_solve(&self, read: BodyExpressionId) -> bool {
        let design = self.state.design;
        let owner = design.expression_node(read).owner;
        if matches!(&design.declaration_data(owner).kind, DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog) {
            return true;
        }
        std::iter::successors(design.parent_expression(read), |around| design.parent_expression(*around)).any(|around| self.state.types.core_item(around).is_some_and(LanguageItem::reads_a_carrier))
    }

    /// The `let` of the module's body whose value holds `read`; `None` for a read anywhere else.
    fn body_let_around(&self, read: BodyExpressionId) -> Option<DeclarationId> {
        let design = self.state.design;
        let owner = design.expression_node(read).owner;
        let whole = std::iter::successors(Some(read), |inside| design.parent_expression(*inside)).last()?;
        std::iter::once(owner).chain(design.declaration_data(owner).children.iter().copied()).find(|item| matches!(&design.declaration_data(*item).kind, DeclarationKind::Let(bound) if bound.value == whole))
    }

    /// Every expression of `module` that names what the `let` `item` binds.
    fn reads_of_a_let(&self, module: DeclarationId, item: DeclarationId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        let bound = &design.declaration_data(item).children;
        self.module_expressions(module).into_iter().filter(|expression| design.path_declaration(*expression).is_some_and(|named| bound.contains(&named))).collect()
    }

    /// What naming `declaration` reads: of a port or a signal a carrier, or else a node, whose potential is an unknown; of a param one
    /// the host may set in a run, unless it is structural (§8.1.2); of any other name nothing that moves.
    pub(in crate::elaboration) fn sources_of_a_name(&self, declaration: DeclarationId) -> PotentialSources {
        if !self.is_port_or_signal(declaration) {
            let is_param = matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Param(_));
            let whole = self.state.types.is_structural_param(declaration) && !self.state.types.is_variant_structural_param(declaration);
            return PotentialSources { param: is_param && !whole, ..PotentialSources::default() };
        }
        let carrier = self.state.types.carrier(declaration).is_some() && self.state.types.node_array(declaration).is_none();
        PotentialSources { carrier, unknown: !carrier, param: false }
    }

    /// Whether `expression` reads an item of an instance, which may be a carrier: an instance has no type of its own.
    pub(in crate::elaboration) fn reads_an_item_of_an_instance(&self, expression: BodyExpressionId) -> bool {
        let BodyExpressionKind::Field { expression: receiver, resolution, .. } = &self.state.design.expression_node(expression).kind else { return false };
        matches!(resolution, PomResolution::Declaration(_)) || self.state.types.value_type(*receiver).is_none()
    }

    /// Whether `named` is a node or a carrier of a module.
    fn is_port_or_signal(&self, named: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_))
    }
}
