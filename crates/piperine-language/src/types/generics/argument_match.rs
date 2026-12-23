//! The one comparison of generic arguments (part I §3.7.6, §3.8.5, §3.8.7, §3.8.10): two lists of trait arguments, types
//! and constants, compared by position. A type compares as a type, a constant by its value once it folds and as the same
//! parameter or expression while it stays symbolic, and a type never meets a constant. A free parameter (an `impl`'s own
//! that its self type leaves open, a blanket `impl`'s) matches any argument its bounds admit and is bound to it, so it
//! stands for the same argument wherever it is written again. Every site that compares trait arguments asks this: a
//! direct bound, an `impl` met by a type, the supertrait walk, the overlap of two `impl`s and the elaborator's choice of
//! the `impl` a call through a bound runs.

use std::collections::BTreeSet;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, DeclarationId, PomResolution};

use super::generics::GenericSignature;
use super::inference::Inference;
use crate::types::{ConstTerm, GenericValue, Length, Nominal, Substitution, CheckedType, Types};

/// What a comparison asks of where it is made.
pub trait MatchContext {
    /// What is known of the design: the constants are evaluated over it.
    fn types(&self) -> &Types<'_>;

    /// Whether the free parameter `parameter` admits `argument`: the bounds it is declared with hold for it.
    fn admits(&mut self, parameter: DeclarationId, argument: &GenericValue) -> bool;
}

/// The context of a comparison whose free parameters admit any argument.
pub struct AnyArgument<'t, 'd> {
    /// What is known of the design.
    types: &'t Types<'d>,
}

impl<'t, 'd> AnyArgument<'t, 'd> {
    /// The context over `types`.
    pub fn over(types: &'t Types<'d>) -> Self {
        AnyArgument { types }
    }
}

impl MatchContext for AnyArgument<'_, '_> {
    /// The types it is made over.
    fn types(&self) -> &Types<'_> {
        self.types
    }

    /// Always: no bound is asked.
    fn admits(&mut self, _parameter: DeclarationId, _argument: &GenericValue) -> bool {
        true
    }
}

/// What a comparison concludes once every free parameter it could bind is bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchVerdict {
    /// Every argument fits.
    Fits,
    /// No argument was found to differ, but a constant still reads a free parameter no argument gives a value: some value of
    /// it may make the two equal. Coherence counts it as an overlap; a choice is never made on it.
    Pending,
    /// Some argument differs.
    Differs,
}

impl MatchVerdict {
    /// Whether the arguments surely fit: what a bound is met by and what a call is chosen by.
    pub fn fits(self) -> bool {
        self == MatchVerdict::Fits
    }

    /// Whether the arguments may fit: what two `impl`s overlap by (§3.7.6).
    pub fn may_fit(self) -> bool {
        self != MatchVerdict::Differs
    }
}

/// One comparison of generic arguments, with the free parameters it may bind and what it has bound them to.
pub struct ArgumentMatch<'a> {
    /// Where the comparison is made.
    context: &'a mut dyn MatchContext,
    /// The parameters that match any argument and are bound to it.
    free: BTreeSet<DeclarationId>,
    /// What the free parameters are bound to so far.
    bound: Substitution,
    /// The pairs of constants compared while a free parameter they read had no value yet, judged once every one is bound.
    pending: Vec<(ConstTerm, ConstTerm)>,
    /// The free parameters bound to another free parameter, whose bounds are judged against what that one is bound to.
    joined: Vec<DeclarationId>,
    /// Whether some argument was found to differ.
    differs: bool,
}

impl<'a> ArgumentMatch<'a> {
    /// A comparison made in `context` whose free parameters are `free`.
    pub fn new(free: impl IntoIterator<Item = DeclarationId>, context: &'a mut dyn MatchContext) -> Self {
        ArgumentMatch { context, free: free.into_iter().collect(), bound: Substitution::new(), pending: Vec::new(), joined: Vec::new(), differs: false }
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
    /// their arguments, two tuples or arrays by their items, a free parameter bound to the other's (`W<N>` meets `W<2>`, `W<2>`
    /// does not meet `W<3>`); any other
    /// pair is the `impl` table's to judge, by the type it is written for.
    pub fn self_types(&mut self, declared: &CheckedType, given: &CheckedType) -> bool {
        let fits = match (declared, given) {
            // a tuple and an array by their item types, as a generic type by its arguments (`(f64, f64)` does not meet `(u8, u8)`)
            (CheckedType::Struct(_), CheckedType::Struct(_)) | (CheckedType::Enum(_), CheckedType::Enum(_)) | (CheckedType::Module(_), CheckedType::Module(_)) | (CheckedType::Tuple(_), CheckedType::Tuple(_)) | (CheckedType::Array(..), CheckedType::Array(..)) => self.types(declared, given),
            // `impl Float<16>` is not written for `f64`, nor `impl<const N: usize> UInt<N>` for `i8`: the family and the width both count
            (declared, given) if given.is_number_width_type() && declared.is_number_type() => {
                let settled = self.bound.apply(declared);
                settled.has_param() || settled == *given
            }
            _ => true,
        };
        self.differs |= !fits;
        fits
    }

    /// Whether the arguments `given` fit the arguments `wanted`, every argument by position; none wanted fits any. A constant
    /// that reads a free parameter not bound yet is judged by [`ArgumentMatch::verdict`].
    pub fn arguments(&mut self, given: &[GenericValue], wanted: &[GenericValue]) -> bool {
        let fits = wanted.is_empty() || given.len() == wanted.len() && given.iter().zip(wanted).all(|(given, wanted)| self.value(given, wanted));
        self.differs |= !fits;
        fits
    }

    /// What the comparison concludes once every argument is compared: the constants put aside while a free parameter they read
    /// had no value are folded with every parameter bound and compared, and a free parameter bound to another is judged by the
    /// bounds of both against what that one is bound to; the result does not depend on the order the parameters were bound in.
    pub fn verdict(&mut self) -> MatchVerdict {
        if self.differs {
            return MatchVerdict::Differs;
        }
        let mut open = false;
        for (given, wanted) in std::mem::take(&mut self.pending) {
            let (given, wanted) = (self.bound.folded_term(self.context.types(), &given), self.bound.folded_term(self.context.types(), &wanted));
            if self.reads_open(&given) || self.reads_open(&wanted) {
                open = true;
            } else if !self.constants(&given, &wanted) {
                return MatchVerdict::Differs;
            }
        }
        if !self.joined_admitted() {
            return MatchVerdict::Differs;
        }
        if open { MatchVerdict::Pending } else { MatchVerdict::Fits }
    }

    /// Whether every free parameter bound to another free parameter admits what the chain of bindings ends at, when it ends at
    /// an argument; two that end at a parameter no argument gives may still meet a type that has the bounds of both.
    fn joined_admitted(&mut self) -> bool {
        for parameter in std::mem::take(&mut self.joined) {
            let end = self.end_of(parameter);
            let open = matches!(&end, Some(GenericValue::Type(CheckedType::Param(other)) | GenericValue::Const(ConstTerm::Param(other))) if self.free.contains(other));
            if let Some(end) = end.filter(|_| !open)
                && !self.context.admits(parameter, &end)
            {
                return false;
            }
        }
        true
    }

    /// What the free parameter `parameter` is bound to at the end of its chain of bindings, one free parameter to the next.
    fn end_of(&self, parameter: DeclarationId) -> Option<GenericValue> {
        let mut value = self.bound.get(parameter)?.clone();
        for _ in 0..=self.free.len() {
            let next = match &value {
                GenericValue::Type(CheckedType::Param(other)) | GenericValue::Const(ConstTerm::Param(other)) if self.free.contains(other) => self.bound.get(*other).cloned(),
                _ => None,
            };
            match next {
                Some(next) => value = next,
                None => break,
            }
        }
        Some(value)
    }

    /// Whether the constant `term` is an expression that reads a free parameter bound to no value yet, one it is given among
    /// them: some value of it may make the expression equal to anything.
    fn reads_open(&self, term: &ConstTerm) -> bool {
        match term {
            ConstTerm::Expression(expression) => self.expression_reads_open(*expression),
            ConstTerm::Given(given) => given.arguments().any(|argument| match argument {
                GenericValue::Const(ConstTerm::Param(parameter)) => self.is_open(*parameter),
                GenericValue::Const(held) => self.reads_open(held),
                _ => false,
            }),
            ConstTerm::Placed(placed) => self.reads_open(placed.term()),
            _ => false,
        }
    }

    /// Whether `parameter` is a free parameter bound to no value.
    fn is_open(&self, parameter: DeclarationId) -> bool {
        self.free.contains(&parameter) && !matches!(self.bound.folded_term(self.context.types(), &ConstTerm::Param(parameter)), ConstTerm::Value(_) | ConstTerm::Bool(_))
    }

    /// Whether the const expression `expression` names a free parameter bound to no value anywhere in it.
    fn expression_reads_open(&self, expression: BodyExpressionId) -> bool {
        let design = self.context.types().design;
        match &design.expression_node(expression).kind {
            BodyExpressionKind::Path(path) => match design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(parameter)) => self.is_open(parameter),
                _ => false,
            },
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Unary { expression: inner, .. } | BodyExpressionKind::Cast { expression: inner, .. } => self.expression_reads_open(*inner),
            BodyExpressionKind::Binary { left, right, .. } => self.expression_reads_open(*left) || self.expression_reads_open(*right),
            BodyExpressionKind::Block(block) => block.statements.iter().any(|statement| match &design.statement_node(*statement).kind {
                BodyStatementKind::Expression { expression, .. } => self.expression_reads_open(*expression),
                _ => false,
            }),
            _ => false,
        }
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
            (CheckedType::Tuple(given), CheckedType::Tuple(wanted)) => given.len() == wanted.len() && given.iter().zip(wanted).all(|(given, wanted)| self.types(given, wanted)),
            (CheckedType::Struct(given), CheckedType::Struct(wanted)) | (CheckedType::Enum(given), CheckedType::Enum(wanted)) | (CheckedType::Module(given), CheckedType::Module(wanted)) => self.named_types(given, wanted),
            (CheckedType::GenericInteger { signed, width: ConstTerm::Param(parameter) }, other) | (other, CheckedType::GenericInteger { signed, width: ConstTerm::Param(parameter) }) if self.free.contains(parameter) => match Self::integer_width(other, *signed) {
                Some(width) => self.constants(&ConstTerm::Param(*parameter), &width),
                None => false,
            },
            (CheckedType::GenericFloat { width: ConstTerm::Param(parameter) }, other) | (other, CheckedType::GenericFloat { width: ConstTerm::Param(parameter) }) if self.free.contains(parameter) => match other {
                CheckedType::GenericFloat { width } => self.constants(&ConstTerm::Param(*parameter), width),
                other => other.float_width().is_some_and(|width| self.constants(&ConstTerm::Param(*parameter), &ConstTerm::Value(i128::from(width)))),
            },
            (given, wanted) => given.fits(wanted),
        }
    }

    /// The width an integer type of sign `signed` written with a free width (`Int<M>`) reads from `other`: `16` from `i16`, `N`
    /// from `Int<N>`, the literal's own width variable from an integer literal no use fixed yet, whose sign the choice among
    /// `impl`s weighs (§1.4.9); `None` when `other` is no integer type of that sign.
    fn integer_width(other: &CheckedType, signed: bool) -> Option<ConstTerm> {
        match other {
            CheckedType::GenericInteger { signed: other_signed, width } if *other_signed == signed => Some(width.clone()),
            CheckedType::OpenInteger(variable) => Some(ConstTerm::Inferred(*variable)),
            other => other.integer_shape().filter(|(_, other_signed)| *other_signed == signed).map(|(width, _)| ConstTerm::Value(i128::from(width))),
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
    /// by value, two symbolic constants when they are the same parameter or expression. An expression that reads a free
    /// parameter not bound yet is put aside for [`ArgumentMatch::verdict`], whatever order the arguments come in.
    fn constants(&mut self, given: &ConstTerm, wanted: &ConstTerm) -> bool {
        let (given, wanted) = (self.bound.folded_term(self.context.types(), given), self.bound.folded_term(self.context.types(), wanted));
        match (&given, &wanted) {
            (ConstTerm::Param(parameter), other) | (other, ConstTerm::Param(parameter)) if self.free.contains(parameter) && self.bound.get(*parameter).is_none() => self.settle(*parameter, GenericValue::Const(other.clone())),
            (given, wanted) if given != wanted && (self.reads_open(given) || self.reads_open(wanted)) => {
                self.pending.push((given.clone(), wanted.clone()));
                true
            }
            (given, wanted) => given == wanted,
        }
    }

    /// Binds the free parameter `parameter` to `value` when its bounds admit it, or when `value` is another free parameter,
    /// whose argument its bounds are judged against by [`ArgumentMatch::verdict`]; one bound already fits only what it is bound to.
    fn settle(&mut self, parameter: DeclarationId, value: GenericValue) -> bool {
        if let Some(earlier) = self.bound.get(parameter).cloned() {
            return match (&earlier, &value) {
                (GenericValue::Type(earlier), GenericValue::Type(value)) if earlier == &CheckedType::Param(parameter) => value == earlier,
                (earlier, value) => self.value(earlier, value),
            };
        }
        // two free parameters meet: some argument may stand for both, so the bounds are judged where it is given, not here
        let open = matches!(&value, GenericValue::Type(CheckedType::Param(other)) | GenericValue::Const(ConstTerm::Param(other)) if self.free.contains(other));
        if open {
            self.joined.push(parameter);
        } else if !self.context.admits(parameter, &value) {
            return false;
        }
        self.bound.bind(parameter, value);
        true
    }
}
