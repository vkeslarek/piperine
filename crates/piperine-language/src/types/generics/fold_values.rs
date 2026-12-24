//! What the generic parameters a const expression reads stand for while it is folded: the number of each const parameter and each
//! param of a module, and the type of each type parameter, whose constants the expression reads (`2 * T::COUNT`, §3.7.1).

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::elaboration::Bindings;
use crate::pom::DeclarationId;
use crate::types::{CheckedType, ConstTerm, GenericValue, Substitution};

/// The numbers and the types a const expression folds over, by parameter; `Self` of a trait stands by the trait.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldValues {
    /// The number of each const parameter and param, and the level count of each type parameter that has one (`T::WIDTH`, §2).
    numbers: BTreeMap<DeclarationId, u128>,
    /// The type each type parameter is given.
    types: BTreeMap<DeclarationId, CheckedType>,
    /// What the params of the body being lowered hold, of any type an evaluator of its own reads (`Bindings::self_contained`): an
    /// expression may compute its number from a float, a `bool`, a negative integer or a part of a composite value (`p as usize`).
    params: Rc<Bindings>,
}

impl FoldValues {
    /// Gives the const parameter or the param `parameter` the value `number`.
    pub fn bind_number(&mut self, parameter: DeclarationId, number: u128) {
        self.numbers.insert(parameter, number);
    }

    /// Gives the type parameter `parameter` the type `given`, of `levels` levels when that is known.
    pub fn bind_type(&mut self, parameter: DeclarationId, given: CheckedType, levels: Option<u32>) {
        self.numbers.extend(levels.map(|levels| (parameter, u128::from(levels))));
        self.types.insert(parameter, given);
    }

    /// Gives every param of the body being lowered the value `params` holds: an integer that is not negative its number too.
    pub(crate) fn bind_params(&mut self, params: &Bindings) {
        for (param, number) in params.integers() {
            u128::try_from(number).into_iter().for_each(|number| self.bind_number(param, number));
        }
        self.params = Rc::new(params.self_contained());
    }

    /// What the params of the body being lowered hold.
    pub(crate) fn params(&self) -> &Bindings {
        &self.params
    }

    /// Adds what `other` gives, which replaces what is given here to the same parameter.
    pub fn extend(&mut self, other: FoldValues) {
        self.numbers.extend(other.numbers);
        self.types.extend(other.types);
        if !other.params.is_empty() {
            self.params = other.params;
        }
    }

    /// The number `parameter` is given; the level count for a type parameter.
    pub fn number(&self, parameter: DeclarationId) -> Option<u128> {
        self.numbers.get(&parameter).copied()
    }

    /// Every number given, by parameter.
    pub fn numbers(&self) -> impl Iterator<Item = (DeclarationId, u128)> {
        self.numbers.iter().map(|(parameter, number)| (*parameter, *number))
    }

    /// What the parameters are replaced by: a type parameter by its type, not by the level count held beside it, any other by its number.
    pub fn substitution(&self) -> Substitution {
        let mut given = Substitution::new();
        for (parameter, ty) in &self.types {
            given.bind(*parameter, GenericValue::Type(ty.clone()));
        }
        for (parameter, number) in self.numbers.iter().filter(|(parameter, _)| !self.types.contains_key(parameter)) {
            i128::try_from(*number).into_iter().for_each(|number| given.bind(*parameter, GenericValue::Const(ConstTerm::Value(number))));
        }
        given
    }

    /// Every type given, by parameter.
    pub fn types(&self) -> impl Iterator<Item = (DeclarationId, &CheckedType)> {
        self.types.iter().map(|(parameter, given)| (*parameter, given))
    }
}
