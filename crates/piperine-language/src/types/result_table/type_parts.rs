//! The count of the parts a type has, as `Types` judges it (`type_parts.rs`).

use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind};
use crate::types::{CheckedType, GenericValue, Substitution, Types};
use crate::types::type_parts::*;

impl<'d> Types<'d> {
    /// Whether `ty`, its parameters replaced as `under` says, has more than `limit` parts.
    pub(crate) fn has_more_parts_than(&self, limit: usize, ty: &CheckedType, under: &Substitution) -> bool {
        !PartsCount { types: self, left: limit, partial: false }.take(ty, under)
    }

    /// Whether the generic argument `argument`, its parameters replaced as `under` says, has more than `limit` parts.
    pub(in crate::types) fn argument_has_more_parts_than(&self, limit: usize, argument: &GenericValue, under: &Substitution) -> bool {
        !PartsCount { types: self, left: limit, partial: false }.take_argument(argument, under)
    }

    /// Whether an argument `under` gives, or a type the code of `item` then has, has more than `limit` parts. What the code of an item
    /// with no argument has was judged where the check made it.
    pub(crate) fn instance_has_more_parts_than(&self, limit: usize, item: DeclarationId, under: &Substitution) -> bool {
        let mut largest = 1;
        for (_, argument) in under.entries() {
            let mut count = PartsCount { types: self, left: limit, partial: false };
            if !count.take_argument(argument, &Substitution::new()) {
                return true;
            }
            largest = largest.max(limit - count.left);
        }
        // a type grows no more than each of its parts by the largest argument, so most instances are judged by that alone
        largest > 1 && self.largest_type_in(item, limit).saturating_mul(largest) > limit && self.types_in(item).into_iter().any(|ty| self.has_more_parts_than(limit, ty, under))
    }

    /// The parts of the largest type in the code of `item`, each of which the check held to `limit`.
    fn largest_type_in(&self, item: DeclarationId, limit: usize) -> usize {
        if let Some(known) = self.counted_parts.largest.borrow().get(&item) {
            return *known;
        }
        let mut largest = 1;
        for ty in self.types_in(item) {
            let mut count = PartsCount { types: self, left: limit, partial: false };
            count.take(ty, &Substitution::new());
            largest = largest.max(limit - count.left);
        }
        self.counted_parts.largest.borrow_mut().insert(item, largest);
        largest
    }

    /// The types of the parameters and the expressions of the function `item`; for a module, of every name and expression in it and in its blocks.
    fn types_in(&self, item: DeclarationId) -> Vec<&CheckedType> {
        let data = self.design().declaration_data(item);
        if let DeclarationKind::Fn(function) = &data.kind {
            let walk = BodyWalk::new(self.design());
            let mut inside = Vec::new();
            for expression in function.body.iter().flat_map(|body| walk.block_expressions(body)) {
                walk.descendants_depth_first(expression, &mut inside);
            }
            let given = data.children.iter().filter_map(|child| self.locals.get(child));
            return given.chain(inside.into_iter().filter_map(|expression| self.expressions[expression.index()].as_ref())).collect();
        }
        let named = self.locals.iter().filter(|(local, _)| self.is_code_of(**local, item)).map(|(_, ty)| ty);
        let typed = self.expressions.iter().enumerate().filter_map(|(index, ty)| Some((BodyExpressionId(index as u32), ty.as_ref()?)));
        named.chain(typed.filter(|(expression, _)| self.is_code_of(self.design().expression_node(*expression).owner, item)).map(|(_, ty)| ty)).collect()
    }

    /// Whether `declaration` stands in the module `module` or in a block written for it.
    fn is_code_of(&self, declaration: DeclarationId, module: DeclarationId) -> bool {
        std::iter::successors(Some(declaration), |at| self.design().declaration_data(*at).parent).any(|at| at == module || matches!(&self.design().declaration_data(at).kind, DeclarationKind::Behavior(block) if block.module == Some(module)))
    }

    /// The declarations that hold the fields of the struct or the enum `declaration`: itself, or each variant with fields.
    pub(in crate::types) fn field_owners(&self, declaration: DeclarationId) -> Vec<DeclarationId> {
        let children = |at: DeclarationId| self.design().declaration_data(at).children.iter().copied();
        let has_a_field = |variant: &DeclarationId| children(*variant).any(|child| matches!(self.design().declaration_data(child).kind, DeclarationKind::Field(_)));
        match self.design().declaration_data(declaration).kind {
            DeclarationKind::Enum(_) => children(declaration).filter(|child| matches!(self.design().declaration_data(*child).kind, DeclarationKind::Variant(_))).filter(has_a_field).collect(),
            _ => vec![declaration],
        }
    }
}
