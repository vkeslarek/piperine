//! The one comparison of generic arguments (part I §3.7.6, §3.8.5, §3.8.7, §3.8.10): two lists of trait arguments, types
//! and constants, compared by position. A type compares as a type, a constant by its value once it folds and as the same
//! parameter or expression while it stays symbolic, and a type never meets a constant. A free parameter (an `impl`'s own
//! that its self type leaves open, a blanket `impl`'s) matches any argument its bounds admit and is bound to it, so it
//! stands for the same argument wherever it is written again. Every site that compares trait arguments asks this: a
//! direct bound, an `impl` met by a type, the supertrait walk, the overlap of two `impl`s and the elaborator's choice of
//! the `impl` a call through a bound runs.

use std::collections::BTreeSet;

use crate::pom::{DeclarationId, Design};

use super::generics::GenericSignature;
use super::inference::Inference;
use crate::types::{ConstTerm, GenericValue, Length, Nominal, Substitution, CheckedType};

/// Whether a free parameter admits an argument: the bounds it is declared with hold for it.
pub type ParameterAdmission<'a> = &'a mut dyn FnMut(DeclarationId, &GenericValue) -> bool;

/// One comparison of generic arguments, with the free parameters it may bind and what it has bound them to.
pub struct ArgumentMatch<'d, 'a> {
    /// The design the constants are folded in.
    design: &'d Design,
    /// The parameters that match any argument and are bound to it.
    free: BTreeSet<DeclarationId>,
    /// What the free parameters are bound to so far.
    bound: Substitution,
    /// Whether a free parameter admits an argument.
    admits: ParameterAdmission<'a>,
}

impl<'d, 'a> ArgumentMatch<'d, 'a> {
    /// A comparison in `design` whose free parameters are `free`, each admitting what `admits` says.
    pub fn new(design: &'d Design, free: impl IntoIterator<Item = DeclarationId>, admits: ParameterAdmission<'a>) -> Self {
        ArgumentMatch { design, free: free.into_iter().collect(), bound: Substitution::new(), admits }
    }

    /// Binds the free parameters the type `declared` is written with to what `given` has in their place: an `impl`'s self type
    /// read against the type it is met by (`impl<const N: usize> A<N> for W<N>` met by `W<2>` binds `N = 2`). The parameters
    /// are those of `signature`; a part that does not line up binds nothing.
    pub fn learn(&mut self, signature: &GenericSignature, declared: &CheckedType, given: &CheckedType) {
        let mut inference = Inference::new(signature);
        inference.unify(declared, given);
        for (parameter, value) in inference.found().entries() {
            if self.free.contains(&parameter) && self.bound.get(parameter).is_none() {
                self.bound.bind(parameter, value.clone());
            }
        }
    }

    /// What the free parameters are bound to so far: after a fit, the arguments an `impl` is instantiated with.
    pub fn found(&self) -> &Substitution {
        &self.bound
    }

    /// Whether an `impl`'s self type `declared` fits the type `given` it is met by (§3.7.6): two uses of one generic type by
    /// their arguments, a free parameter bound to the other's (`W<N>` meets `W<2>`, `W<2>` does not meet `W<3>`); any other
    /// pair is the `impl` table's to judge, by the type it is written for.
    pub fn self_types(&mut self, declared: &CheckedType, given: &CheckedType) -> bool {
        match (declared, given) {
            (CheckedType::Struct(_), CheckedType::Struct(_)) | (CheckedType::Enum(_), CheckedType::Enum(_)) | (CheckedType::Module(_), CheckedType::Module(_)) => self.types(declared, given),
            _ => true,
        }
    }

    /// Whether the arguments `given` fit the arguments `wanted`, every argument by position; none wanted fits any.
    pub fn arguments(&mut self, given: &[GenericValue], wanted: &[GenericValue]) -> bool {
        wanted.is_empty() || given.len() == wanted.len() && given.iter().zip(wanted).all(|(given, wanted)| self.value(given, wanted))
    }

    /// Whether the argument `given` fits the argument `wanted`: a type as a type, a constant as a constant; a type never fits a
    /// constant.
    pub fn value(&mut self, given: &GenericValue, wanted: &GenericValue) -> bool {
        match (given, wanted) {
            (GenericValue::Type(given), GenericValue::Type(wanted)) => self.types(given, wanted),
            (GenericValue::Const(given), GenericValue::Const(wanted)) => self.constants(given, wanted),
            (given, wanted) => given == wanted,
        }
    }

    /// Whether the type `given` fits the type `wanted`: a free parameter on either side is bound to the other side, part by
    /// part through the composite types; any other pair as [`CheckedType::fits`] says.
    fn types(&mut self, given: &CheckedType, wanted: &CheckedType) -> bool {
        match (given, wanted) {
            (CheckedType::Param(parameter), other) | (other, CheckedType::Param(parameter)) if self.free.contains(parameter) => self.settle(*parameter, GenericValue::Type(other.clone())),
            (CheckedType::Array(given, given_length), CheckedType::Array(wanted, wanted_length)) => self.types(given, wanted) && self.lengths(given_length, wanted_length),
            (CheckedType::Option(given), CheckedType::Option(wanted)) => self.types(given, wanted),
            (CheckedType::Tuple(given), CheckedType::Tuple(wanted)) => given.len() == wanted.len() && given.iter().zip(wanted).all(|(given, wanted)| self.types(given, wanted)),
            (CheckedType::Struct(given), CheckedType::Struct(wanted)) | (CheckedType::Enum(given), CheckedType::Enum(wanted)) | (CheckedType::Module(given), CheckedType::Module(wanted)) => self.named_types(given, wanted),
            (given, wanted) => given.fits(wanted),
        }
    }

    /// Whether two uses of a generic type fit: the same declaration, with arguments that fit by position.
    fn named_types(&mut self, given: &Nominal, wanted: &Nominal) -> bool {
        given.declaration == wanted.declaration && given.arguments.len() == wanted.arguments.len() && given.arguments.iter().zip(&wanted.arguments).all(|(given, wanted)| self.value(given, wanted))
    }

    /// Whether two array lengths fit: a length that is a free parameter is bound to the other, any other pair as
    /// [`Length::fits`] says.
    fn lengths(&mut self, given: &Length, wanted: &Length) -> bool {
        let term = |length: &Length| match length {
            Length::Fixed(n) => ConstTerm::Value(i128::from(*n)),
            Length::Generic(term) => term.clone(),
        };
        match (given, wanted) {
            (Length::Generic(ConstTerm::Param(parameter)), other) | (other, Length::Generic(ConstTerm::Param(parameter))) if self.free.contains(parameter) => self.constants(&ConstTerm::Param(*parameter), &term(other)),
            (given, wanted) => given.fits(wanted),
        }
    }

    /// Whether the constant `given` fits the constant `wanted` (§3.8.10): each read with the free parameters bound so far and
    /// folded once every parameter it reads has a value; a free parameter still open is bound to the other; two values compare
    /// by value, two symbolic constants when they are the same parameter or expression.
    fn constants(&mut self, given: &ConstTerm, wanted: &ConstTerm) -> bool {
        let (given, wanted) = (self.bound.folded_term(self.design, given), self.bound.folded_term(self.design, wanted));
        match (&given, &wanted) {
            (ConstTerm::Param(parameter), other) | (other, ConstTerm::Param(parameter)) if self.free.contains(parameter) && self.bound.get(*parameter).is_none() => self.settle(*parameter, GenericValue::Const(other.clone())),
            (given, wanted) => given == wanted,
        }
    }

    /// Binds the free parameter `parameter` to `value` when its bounds admit it, or when `value` is another free parameter; one
    /// bound already fits only what it is bound to.
    fn settle(&mut self, parameter: DeclarationId, value: GenericValue) -> bool {
        if let Some(earlier) = self.bound.get(parameter).cloned() {
            return match (&earlier, &value) {
                (GenericValue::Type(earlier), GenericValue::Type(value)) if earlier == &CheckedType::Param(parameter) => value == earlier,
                (earlier, value) => self.value(earlier, value),
            };
        }
        // two free parameters meet: some argument may stand for both, so the bounds are judged where it is given, not here
        let open = matches!(&value, GenericValue::Type(CheckedType::Param(other)) | GenericValue::Const(ConstTerm::Param(other)) if self.free.contains(other));
        if !open && !(self.admits)(parameter, &value) {
            return false;
        }
        self.bound.bind(parameter, value);
        true
    }
}
