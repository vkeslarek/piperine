//! Who reads a signal that may be an explicit node (Part II §6 rule 19), and what moves its value.
//!
//! The solve gives an expression of node potentials the same value wherever it is evaluated, but not one that a discrete carrier or
//! the time moves alone: code outside `analog` reads the potential as the last solution left it (§17.2, the left value), not with the
//! carrier of its own microstep, and the change of the carrier is a time point because the solve reads it. An expression that names
//! no unknown leaves the run nothing to step over. Such a signal keeps its unknown unless the solve reads its expression in its place.
//!
//! A host `set` of a param is a commit at microstep 0 of its instant (§15.2), which a reaction of that instant reads and the solution at
//! it does not. A signal whose value reads a param the host may set in a run keeps its unknown when code outside the solve reads it.

use std::collections::BTreeSet;

use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, LanguageItem, PomResolution};

/// What the value of a candidate reads, through every `let` and every candidate it names.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct PotentialSources {
    /// A discrete carrier, or an item of an instance that may be one.
    pub(super) carrier: bool,
    /// An unknown of the solve.
    pub(super) unknown: bool,
    /// A param the host may set in a run.
    pub(super) param: bool,
}

impl PotentialSources {
    /// Whether the value moves where no unknown of the solve does.
    pub(super) fn moves_alone(self) -> bool {
        self.carrier || !self.unknown
    }

    /// Whether an instant leaves a reader outside the solve the value of the last solution, whoever reads it.
    pub(super) fn hold_the_left_value(self) -> bool {
        !self.moves_alone() && !self.param
    }

    /// These sources with `others`.
    pub(super) fn with(self, others: PotentialSources) -> PotentialSources {
        PotentialSources { carrier: self.carrier || others.carrier, unknown: self.unknown || others.unknown, param: self.param || others.param }
    }
}

/// The code that reads a signal.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SignalReaders {
    /// An `analog` block or a `cross`: the solve, or the crossing located in it.
    analog: bool,
    /// Any other code.
    other: bool,
}

impl SignalReaders {
    /// Whether the solve stands in for the unknown: it reads the signal, and nothing else does.
    fn are_the_solve_alone(self) -> bool {
        self.analog && !self.other
    }

    /// Whether these readers cannot tell the expression of a signal that reads `sources` from its unknown.
    pub(super) fn cannot_tell(self, sources: PotentialSources) -> bool {
        if sources.moves_alone() { self.are_the_solve_alone() } else { !self.other }
    }
}

impl Elaboration<'_, '_> {
    /// Who evaluates the expressions `reads` of `module`, each through the `let`s of the module's body that hold it.
    pub(super) fn readers_of(&self, module: DeclarationId, reads: impl IntoIterator<Item = BodyExpressionId>) -> SignalReaders {
        let mut readers = SignalReaders::default();
        let mut followed = BTreeSet::new();
        let mut open: Vec<BodyExpressionId> = reads.into_iter().collect();
        while let Some(read) = open.pop() {
            if self.is_read_by_the_solve(read) {
                readers.analog = true;
                continue;
            }
            match self.body_let_around(read) {
                Some(item) => {
                    if followed.insert(item) {
                        open.extend(self.reads_of_a_let(module, item));
                    }
                }
                None => readers.other = true,
            }
        }
        readers
    }

    /// Whether `read` stands in an `analog` block or in the argument of a `cross`.
    fn is_read_by_the_solve(&self, read: BodyExpressionId) -> bool {
        let design = self.state.design;
        let owner = design.expression_node(read).owner;
        if matches!(&design.declaration_data(owner).kind, DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog) {
            return true;
        }
        std::iter::successors(design.parent_expression(read), |around| design.parent_expression(*around)).any(|around| self.state.types.core_item(around) == Some(LanguageItem::Cross))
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
    pub(super) fn sources_of_a_name(&self, declaration: DeclarationId) -> PotentialSources {
        if !self.is_port_or_signal(declaration) {
            let is_param = matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Param(_));
            return PotentialSources { param: is_param && !self.state.types.is_structural_param(declaration), ..PotentialSources::default() };
        }
        let carrier = self.state.types.carrier(declaration).is_some() && self.state.types.node_array(declaration).is_none();
        PotentialSources { carrier, unknown: !carrier, param: false }
    }

    /// Whether `expression` reads an item of an instance, which may be a carrier: an instance has no type of its own.
    pub(super) fn reads_an_item_of_an_instance(&self, expression: BodyExpressionId) -> bool {
        let BodyExpressionKind::Field { expression: receiver, resolution, .. } = &self.state.design.expression_node(expression).kind else { return false };
        matches!(resolution, PomResolution::Declaration(_)) || self.state.types.value_type(*receiver).is_none()
    }

    /// Whether `named` is a node or a carrier of a module.
    fn is_port_or_signal(&self, named: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_))
    }
}
