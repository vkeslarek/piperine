//! What a definition defers to each instantiation (Q1 (c), part I §3 rule 9, §3.8.9): the
//! `where` of a generic function, an array length built from const parameters meeting another
//! length, and a const expression over const parameters. The checker accepts a generic length
//! wherever a length is wanted and records the obligation under the item; the elaborator
//! discharges it when it instantiates the item, naming the item and its arguments in the
//! error. A call substitutes the arguments it infers and folds the lengths they decide.
//!
//! A length over a param of a module (`[f64; n]`, `Tail<{ n }>`) has its value in each body the module is lowered to (§8.1.2),
//! so it is owed there, generic module or not: under the module, or under the value a placement gives when the length is the one
//! the module placed declares ([`PlacedTerm`](super::placed_term::PlacedTerm)).

use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, Design, FileId};

use super::GenericsSolver;
use crate::types::carrier::nature_identity::NatureIdentity;
use crate::types::{CheckedType, ConstTerm, DeferredLength, Length, LengthMeasure, Substitution};

/// One check a generic item owes at each instantiation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obligation {
    /// The `where` of a generic function: false for an instantiation is `E0127`.
    Where {
        /// The function.
        item: DeclarationId,
        /// The condition, a `bool` const expression over its const parameters.
        condition: BodyExpressionId,
    },
    /// Two array lengths, or the widths of two numbers, the definition accepted because one is built from const parameters; they
    /// are compared by value for the instantiation.
    SameLength {
        /// Where the two lengths met.
        file: FileId,
        /// The span where they met.
        span: Span,
        /// The length that was wanted.
        expected: Length,
        /// The length that was found.
        found: Length,
        /// What the callee's const params stand for in the definition, when `expected` is a length of the module a generic module
        /// places (`Tri::<M>`): the callee's own params are not the definition's (`GenericsTables::length_under`).
        under: Vec<(DeclarationId, ConstTerm)>,
        /// Which rule compares them.
        meeting: LengthMeeting,
        /// What the two count.
        measure: LengthMeasure,
    },
    /// A const expression over const parameters (an array length `N + 1`), which must fold for the
    /// instantiation.
    Constant {
        /// The expression.
        expression: BodyExpressionId,
        /// Where the expression is written.
        file: FileId,
        /// The expression's span.
        span: Span,
        /// What the callee's const params stand for in the definition, when the expression is written in the module a generic module
        /// places (`Tri::<M>`).
        under: Vec<(DeclarationId, ConstTerm)>,
    },
}

/// The rule that compares two array lengths once they have their values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthMeeting {
    /// A value where a type is wanted: two that differ are `E0180`.
    Value,
    /// The initial value of an array of carriers or of nodes: two that differ are `E0210` (§5.1.5).
    InitialValue,
    /// What a carrier and the port it is connected to carry: two that differ are two discrete natures, `E0251` (§6.1.3, §8.1.10).
    Connection,
}

impl Obligation {
    /// The const terms the obligation folds; none for a `where`, which only a function owes.
    fn terms(&self) -> Vec<ConstTerm> {
        match self {
            Obligation::Where { .. } => Vec::new(),
            Obligation::SameLength { expected, found, .. } => [expected, found].into_iter().filter_map(Length::term).cloned().collect(),
            Obligation::Constant { expression, .. } => vec![ConstTerm::Expression(*expression)],
        }
    }

    /// Whether a length reads what the placement gives where it gives `value`.
    fn reads_the_placement_of(&self, value: BodyExpressionId) -> bool {
        self.terms().iter().flat_map(ConstTerm::placed_terms).any(|placed| placed.placement() == value)
    }

    /// The module that writes the const expression the obligation folds, whose bodies know it: the check of another module reads the
    /// types of its params too. `None` for a comparison, which belongs to the module where the two meet.
    fn written_in(&self, design: &Design) -> Option<DeclarationId> {
        let Obligation::Constant { expression, .. } = self else { return None };
        let owner = design.expression_node(*expression).owner;
        std::iter::successors(Some(owner), |declaration| design.declaration_data(*declaration).parent).find(|declaration| matches!(design.declaration_data(*declaration).kind, DeclarationKind::Module(_)))
    }

    /// Whether a term of it is known only in a body of the module being checked.
    fn is_known_in_a_body(&self, design: &Design) -> bool {
        self.terms().iter().any(|term| term.is_known_in_a_body(design))
    }
}

impl GenericsSolver<'_, '_> {
    /// Records `obligation` where it is discharged: under the value given to a placed module when it reads what that placement
    /// gives, under the module being checked when it reads a param of a module, else under the generic item being checked, when
    /// there is one.
    pub(in crate::types) fn defer(&mut self, mut obligation: Obligation) {
        let design = self.state.design;
        if obligation.is_known_in_a_body(design) {
            let given = self.state.generics.given().filter(|given| obligation.reads_the_placement_of(*given));
            let checked = self.state.generics.module();
            let module = obligation.written_in(design).or(checked);
            // what the module being checked gives is no part of what another writes
            if module != checked && let Obligation::Constant { under, .. } = &mut obligation {
                under.clear();
            }
            let list = match (given, module) {
                (Some(given), _) => self.state.result.given_obligations.entry(given).or_default(),
                (None, Some(module)) => self.state.result.body_obligations.entry(module).or_default(),
                (None, None) => return,
            };
            if !list.contains(&obligation) {
                list.push(obligation);
            }
            return;
        }
        if let Some(item) = self.state.generics.generic_item {
            let list = self.state.result.obligations.entry(item).or_default();
            if !list.contains(&obligation) {
                list.push(obligation);
            }
        }
    }

    /// Marks the lengths of `value` that a param gives as those of an initial value: one that differs is `E0210` (§5.1.5).
    pub(in crate::types) fn meet_as_initial_value(&mut self, value: BodyExpressionId) {
        let at = (self.file_of_expression(value), self.state.design.expression_node(value).span);
        let (module, item) = (self.state.generics.module(), self.state.generics.generic_item());
        let result = &mut self.state.result;
        let of_the_bodies = module.and_then(|module| result.body_obligations.get_mut(&module));
        let of_the_instances = item.and_then(|item| result.obligations.get_mut(&item));
        for obligation in of_the_bodies.into_iter().chain(of_the_instances).flatten() {
            if let Obligation::SameLength { file, span, meeting, .. } = obligation
                && (*file, *span) == at
            {
                *meeting = LengthMeeting::InitialValue;
            }
        }
    }

    /// Whether a value of type `found` may stand where `expected` is wanted ([`CheckedType::fits`]); each pair
    /// of lengths the definition could only accept, not decide, is recorded as an obligation at `at`.
    pub(in crate::types) fn compatible(&mut self, at: BodyExpressionId, found: &CheckedType, expected: &CheckedType) -> bool {
        let (file, span) = (self.file_of_expression(at), self.state.design.expression_node(at).span);
        self.compatible_at(file, span, found, expected)
    }

    /// [`GenericsSolver::compatible`] where the two meet at `span` of `file`, which no expression is.
    pub(in crate::types) fn compatible_at(&mut self, file: FileId, span: Span, found: &CheckedType, expected: &CheckedType) -> bool {
        self.meet((file, span), found, expected, LengthMeeting::Value)
    }

    /// Whether the carrier of type `found`, or the element of an array of them, that the connection `at` gives a port of type `wanted` is
    /// one of the port's nature (§8.1.10): nodes of compatible natures, or carriers of one discrete nature, whose value types are
    /// compared by value in the body where a width, a length or an argument of one reads a param.
    pub(in crate::types) fn carriers_meet(&mut self, at: BodyExpressionId, found: &CheckedType, wanted: &CheckedType) -> bool {
        match (found, wanted) {
            (CheckedType::Node(found), CheckedType::Node(wanted)) => NatureIdentity::compatible(self.state.design, *wanted, *found),
            (CheckedType::Carrier { .. }, CheckedType::Carrier { .. }) => self.types_meet_at_a_connection(at, found, wanted),
            _ => found == wanted,
        }
    }

    /// Whether `found`, the type of what the connection `at` gives, or a bundle of it, is the type `wanted`, each pair of const terms only
    /// a body gives values to compared there: two that differ are `E0251`.
    pub(in crate::types) fn types_meet_at_a_connection(&mut self, at: BodyExpressionId, found: &CheckedType, wanted: &CheckedType) -> bool {
        let at = (self.file_of_expression(at), self.state.design.expression_node(at).span);
        self.meet(at, found, wanted, LengthMeeting::Connection)
    }

    /// Whether `found` may stand where `expected` is wanted, the pairs the definition could not decide recorded at `span` of `file` as
    /// ones the rule `meeting` compares.
    fn meet(&mut self, (file, span): (FileId, Span), found: &CheckedType, expected: &CheckedType, meeting: LengthMeeting) -> bool {
        let design = self.state.design;
        if !found.fits_by(expected, &|term| term.is_known_in_a_body(design)) || found.fixes_an_opaque_width(expected, &|parameter| self.state.literals.is_caller_parameter(parameter)) {
            return false;
        }
        let deferred = found.deferred_lengths(expected);
        // the token for token rule is that of an array length (§1.2.3): two widths are compared where they have their values
        if deferred.iter().any(|pair| pair.measure == LengthMeasure::Elements && self.lengths_of_the_definition_differ(&pair.found, &pair.expected)) {
            return false;
        }
        for DeferredLength { found, expected, measure } in deferred {
            let under = self.state.generics.length_under.clone();
            self.defer(Obligation::SameLength { file, span, expected, found, under, meeting, measure });
        }
        true
    }

    /// Records the const expression `expr` over const parameters under the generic function being
    /// checked: it must fold for each instantiation.
    pub(in crate::types) fn defer_constant(&mut self, expr: BodyExpressionId) {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let under = self.state.generics.length_under.clone();
        self.defer(Obligation::Constant { expression: expr, file, span, under });
    }

    /// `ty` with the arguments of `substitution` replaced, and each const term that is an expression over const parameters
    /// folded now that their values are known ([`Substitution::instantiate`]).
    pub(in crate::types) fn substitute(&self, substitution: &Substitution, ty: &CheckedType) -> CheckedType {
        substitution.instantiate(&self.state.result, ty)
    }
}
