//! The parts a type is made of (Appendix C.2): the type itself, each of its type and const arguments and the types of its fields, an
//! array counting its element once. A type written with a few names can stand for one with more parts than a machine holds
//! (`let b = (a, a); let c = (b, b);` and so on), so a count goes no further than the limit it is asked about.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind};
use crate::stack::Stack;
use super::{CheckedType, GenericSignature, GenericValue, Nominal, Substitution, Types};

/// What the counts made so far found.
#[derive(Debug, Clone, Default)]
pub(super) struct CountedParts {
    /// The parts of the fields of each struct and enum counted, at its arguments.
    fields: RefCell<BTreeMap<Nominal, usize>>,
    /// The parts of the largest type each item gives something in its code, a parameter of the item one part.
    largest: RefCell<BTreeMap<DeclarationId, usize>>,
}

/// One count: the parts it may still take.
struct PartsCount<'t, 'd> {
    /// The table that knows the fields.
    types: &'t Types<'d>,
    /// The parts left.
    left: usize,
    /// Whether the fields of a type met are not known, so what holds it is counted again when it is asked again.
    partial: bool,
}

impl PartsCount<'_, '_> {
    /// Takes `count` parts; `false` when fewer are left, which ends the count.
    fn take_count(&mut self, count: usize) -> bool {
        let left = self.left.checked_sub(count);
        self.left = left.unwrap_or(0);
        left.is_some()
    }

    /// Takes the parts of `ty`, its parameters replaced as `under` says; `false` once there are more than were left.
    fn take(&mut self, ty: &CheckedType, under: &Substitution) -> bool {
        Stack::deep(|| {
            if let CheckedType::Param(parameter) = ty
                && let Some(GenericValue::Type(given)) = under.get(*parameter)
            {
                return self.take(given, &Substitution::new());
            }
            self.take_count(1)
                && match ty {
                    CheckedType::Fn(params, result, _) => params.iter().all(|param| self.take(param, under)) && self.take(result, under),
                    CheckedType::Tuple(items) => items.iter().all(|item| self.take(item, under)),
                    CheckedType::Record(record) => {
                        let forwarded = record.forward.and_then(|parameter| under.get(parameter));
                        record.fields.iter().all(|field| self.take(&field.value_type, under)) && forwarded.is_none_or(|given| self.take_argument(given, &Substitution::new()))
                    }
                    CheckedType::Array(inner, _) | CheckedType::Range { element: inner, .. } | CheckedType::Iterator { element: inner, .. } | CheckedType::Carrier { value: inner, .. } => self.take(inner, under),
                    CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => self.take_arguments(nominal, under) && self.take_fields(&under.apply_nominal(nominal)),
                    CheckedType::Module(nominal) => self.take_arguments(nominal, under),
                    _ => true,
                }
        })
    }

    /// Takes the parts of the arguments of `nominal`: counted before they are put in place, so what is put in place is within the limit.
    fn take_arguments(&mut self, nominal: &Nominal, under: &Substitution) -> bool {
        nominal.arguments.iter().all(|argument| self.take_argument(argument, under))
    }

    /// Takes the parts of one generic argument: those of a type, one for any other.
    fn take_argument(&mut self, argument: &GenericValue, under: &Substitution) -> bool {
        match argument {
            GenericValue::Type(held) => self.take(held, under),
            GenericValue::Const(_) | GenericValue::Function(_) | GenericValue::Closure(_) => self.take_count(1),
        }
    }

    /// Takes the parts of the fields of the struct or the enum `nominal`, those of every variant for an enum, counted once.
    fn take_fields(&mut self, nominal: &Nominal) -> bool {
        let known = self.types.counted_parts.fields.borrow().get(nominal).copied();
        if let Some(count) = known {
            return self.take_count(count);
        }
        let (before, outer) = (self.left, std::mem::replace(&mut self.partial, false));
        let under = Substitution::of(&GenericSignature::of(self.types.design(), nominal.declaration), &nominal.arguments);
        if !self.types.field_owners(nominal.declaration).into_iter().all(|owner| self.take_fields_of(owner, &under)) {
            return false;
        }
        if !self.partial {
            self.types.counted_parts.fields.borrow_mut().insert(nominal.clone(), before - self.left);
        }
        self.partial |= outer;
        true
    }

    /// Takes the parts of the types of the fields the struct or the variant `owner` declares. A bundle has none to count: no value
    /// holds it, so it has no layout.
    fn take_fields_of(&mut self, owner: DeclarationId, under: &Substitution) -> bool {
        let types = self.types;
        match types.fields(owner) {
            Some(fields) => fields.iter().all(|field| self.take(&field.value_type, under)),
            None => {
                self.partial = true;
                true
            }
        }
    }
}

impl<'d> Types<'d> {
    /// Whether `ty`, its parameters replaced as `under` says, has more than `limit` parts.
    pub(crate) fn has_more_parts_than(&self, limit: usize, ty: &CheckedType, under: &Substitution) -> bool {
        !PartsCount { types: self, left: limit, partial: false }.take(ty, under)
    }

    /// Whether the generic argument `argument`, its parameters replaced as `under` says, has more than `limit` parts.
    pub(super) fn argument_has_more_parts_than(&self, limit: usize, argument: &GenericValue, under: &Substitution) -> bool {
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
    fn field_owners(&self, declaration: DeclarationId) -> Vec<DeclarationId> {
        let children = |at: DeclarationId| self.design().declaration_data(at).children.iter().copied();
        let has_a_field = |variant: &DeclarationId| children(*variant).any(|child| matches!(self.design().declaration_data(child).kind, DeclarationKind::Field(_)));
        match self.design().declaration_data(declaration).kind {
            DeclarationKind::Enum(_) => children(declaration).filter(|child| matches!(self.design().declaration_data(*child).kind, DeclarationKind::Variant(_))).filter(has_a_field).collect(),
            _ => vec![declaration],
        }
    }
}
