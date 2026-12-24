//! The `Elaboration` methods of `elaboration::analog::explicit_readers`.

use crate::elaboration::analog::explicit_readers::SignalReaders;
use crate::elaboration::analog::explicit_readers::PotentialSources;
use std::collections::BTreeSet;
use crate::elaboration::elaborator::Elaboration;
use crate::pom::{BehaviorKind, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, LanguageItem, PomResolution};

impl Elaboration<'_, '_> {
    /// Who evaluates the expressions `reads` of `module`, each through the `let`s of the module's body that hold it.
    pub(in crate::elaboration) fn readers_of(&self, module: DeclarationId, reads: impl IntoIterator<Item = BodyExpressionId>) -> SignalReaders {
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
    pub(in crate::elaboration) fn is_read_by_the_solve(&self, read: BodyExpressionId) -> bool {
        let design = self.state.design;
        let owner = design.expression_node(read).owner;
        if matches!(&design.declaration_data(owner).kind, DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog) {
            return true;
        }
        std::iter::successors(design.parent_expression(read), |around| design.parent_expression(*around)).any(|around| self.state.types.core_item(around) == Some(LanguageItem::Cross))
    }

    /// The `let` of the module's body whose value holds `read`; `None` for a read anywhere else.
    pub(in crate::elaboration) fn body_let_around(&self, read: BodyExpressionId) -> Option<DeclarationId> {
        let design = self.state.design;
        let owner = design.expression_node(read).owner;
        let whole = std::iter::successors(Some(read), |inside| design.parent_expression(*inside)).last()?;
        std::iter::once(owner).chain(design.declaration_data(owner).children.iter().copied()).find(|item| matches!(&design.declaration_data(*item).kind, DeclarationKind::Let(bound) if bound.value == whole))
    }

    /// Every expression of `module` that names what the `let` `item` binds.
    pub(in crate::elaboration) fn reads_of_a_let(&self, module: DeclarationId, item: DeclarationId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        let bound = &design.declaration_data(item).children;
        self.module_expressions(module).into_iter().filter(|expression| design.path_declaration(*expression).is_some_and(|named| bound.contains(&named))).collect()
    }

    /// What naming `declaration` reads: of a port or a signal a carrier, or else a node, whose potential is an unknown; of a param one
    /// the host may set in a run, unless it is structural (§8.1.2); of any other name nothing that moves.
    pub(in crate::elaboration) fn sources_of_a_name(&self, declaration: DeclarationId) -> PotentialSources {
        if !self.is_port_or_signal(declaration) {
            let is_param = matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Param(_));
            return PotentialSources { param: is_param && !self.state.types.is_structural_param(declaration), ..PotentialSources::default() };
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
    pub(in crate::elaboration) fn is_port_or_signal(&self, named: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(named).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_))
    }
}
