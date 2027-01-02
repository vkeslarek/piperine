//! The parts a type is made of (Appendix C.2): the type itself, each of its type and const arguments and the types of its fields, an
//! array counting its element once. A type written with a few names can stand for one with more parts than a machine holds
//! (`let b = (a, a); let c = (b, b);` and so on), so a count goes no further than the limit it is asked about.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::pom::DeclarationId;
use crate::stack::Stack;
use super::{CheckedType, GenericSignature, GenericValue, Nominal, Substitution, Types};

/// What the counts made so far found.
#[derive(Debug, Clone, Default)]
pub(super) struct CountedParts {
    /// The parts of the fields of each struct and enum counted, at its arguments.
    fields: RefCell<BTreeMap<Nominal, usize>>,
    /// The parts of the largest type each item gives something in its code, a parameter of the item one part.
    pub(in crate::types) largest: RefCell<BTreeMap<DeclarationId, usize>>,
}

/// One count: the parts it may still take.
pub(in crate::types) struct PartsCount<'t, 'd> {
    /// The table that knows the fields.
    pub(in crate::types) types: &'t Types<'d>,
    /// The parts left.
    pub(in crate::types) left: usize,
    /// Whether the fields of a type met are not known, so what holds it is counted again when it is asked again.
    pub(in crate::types) partial: bool,
}

impl PartsCount<'_, '_> {
    /// Takes `count` parts; `false` when fewer are left, which ends the count.
    pub(in crate::types) fn take_count(&mut self, count: usize) -> bool {
        let left = self.left.checked_sub(count);
        self.left = left.unwrap_or(0);
        left.is_some()
    }

    /// Takes the parts of `ty`, its parameters replaced as `under` says; `false` once there are more than were left.
    pub(in crate::types) fn take(&mut self, ty: &CheckedType, under: &Substitution) -> bool {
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
    pub(in crate::types) fn take_arguments(&mut self, nominal: &Nominal, under: &Substitution) -> bool {
        nominal.arguments.iter().all(|argument| self.take_argument(argument, under))
    }

    /// Takes the parts of one generic argument: those of a type, one for any other.
    pub(in crate::types) fn take_argument(&mut self, argument: &GenericValue, under: &Substitution) -> bool {
        match argument {
            GenericValue::Type(held) => self.take(held, under),
            GenericValue::Const(_) | GenericValue::Function(_) | GenericValue::Closure(_) => self.take_count(1),
        }
    }

    /// Takes the parts of the fields of the struct or the enum `nominal`, those of every variant for an enum, counted once.
    pub(in crate::types) fn take_fields(&mut self, nominal: &Nominal) -> bool {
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
    pub(in crate::types) fn take_fields_of(&mut self, owner: DeclarationId, under: &Substitution) -> bool {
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
