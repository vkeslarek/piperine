//! A const term of a placed module, read where the module is placed (§8.1.2, §8.2.8): the length `n` of `t: [f64; n]` in `c.t` is the
//! `n` of the instance `c`, and the one of `C { n: 3, t: value }` is the `n` this placement gives. Neither is a param of the module
//! that writes the read, not even when that module places itself, so each keeps the placement it is read through.

use crate::pom::{BodyExpressionId, DeclarationId, Design};
use crate::types::{CheckedType, ConstTerm, GenericValue};

/// A const term over the params and the generic arguments of a placed module, with the placement that gives them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlacedTerm {
    /// The expression that names the instance (`c` of `c.t`), or the value the placement gives a param or a port.
    placement: BodyExpressionId,
    /// The term, as the placed module writes it.
    term: ConstTerm,
}

impl PlacedTerm {
    /// The expression that names the instance, or the value given.
    pub fn placement(&self) -> BodyExpressionId {
        self.placement
    }

    /// The term as the placed module writes it.
    pub fn term(&self) -> &ConstTerm {
        &self.term
    }

    /// The same placement with `term` in the place of its term.
    pub(super) fn with_term(&self, term: ConstTerm) -> PlacedTerm {
        PlacedTerm { placement: self.placement, term }
    }
}

impl ConstTerm {
    /// The terms of placed modules the term reads: itself, or those of the arguments it is given.
    pub fn placed_terms(&self) -> Vec<PlacedTerm> {
        match self {
            ConstTerm::Placed(placed) => vec![(**placed).clone()],
            ConstTerm::Given(given) => given.arguments().flat_map(|argument| match argument {
                GenericValue::Const(term) => term.placed_terms(),
                _ => Vec::new(),
            }).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the value of the term is known only in a body: it reads a param, a `let` or a generation index of the module being
    /// checked, or an item of one it places.
    pub(in crate::types) fn is_known_in_a_body(&self, design: &Design) -> bool {
        !self.placed_terms().is_empty() || self.reads_a_name_of_a_module(design)
    }
}

impl CheckedType {
    /// The terms of placed modules the type reads.
    pub(in crate::types) fn placed_terms(&self) -> Vec<PlacedTerm> {
        let found = std::cell::RefCell::new(Vec::new());
        self.replacing_terms(&|term| {
            found.borrow_mut().extend(term.placed_terms());
            None
        });
        found.into_inner()
    }

    /// Whether a length, a width or a const argument of the type is an expression whose value an instance gives.
    pub(in crate::types) fn has_a_term_of_the_instance(&self) -> bool {
        let found = std::cell::Cell::new(false);
        self.replacing_terms(&|term| {
            found.set(found.get() || matches!(term, ConstTerm::Expression(_) | ConstTerm::Given(_) | ConstTerm::Placed(_)));
            None
        });
        found.into_inner()
    }

    /// The params of modules the lengths, the widths and the const arguments of the type read.
    pub(crate) fn module_params(&self, design: &Design) -> Vec<DeclarationId> {
        let found = std::cell::RefCell::new(Vec::new());
        self.replacing_terms(&|term| {
            found.borrow_mut().extend(term.module_params(design));
            None
        });
        found.into_inner()
    }

    /// The first constant the type is written over, an array length or a const argument, that is an expression with no value yet.
    pub(crate) fn constant_left_open(&self) -> Option<BodyExpressionId> {
        match self {
            CheckedType::Array(element, length) => match length.term() {
                Some(ConstTerm::Expression(expression)) => Some(*expression),
                _ => element.constant_left_open(),
            },
            CheckedType::Tuple(items) => items.iter().find_map(CheckedType::constant_left_open),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => nominal.arguments.iter().find_map(|argument| match argument {
                GenericValue::Type(ty) => ty.constant_left_open(),
                GenericValue::Const(ConstTerm::Expression(expression)) => Some(*expression),
                _ => None,
            }),
            _ => None,
        }
    }

    /// The type of an item of the instance `placement` names: each const term but a number is read through it.
    pub(in crate::types) fn read_through(&self, placement: BodyExpressionId) -> CheckedType {
        // an array of instances is no value: its length is the trips of its generation
        if matches!(self.innermost(), CheckedType::Module(_)) {
            return self.clone();
        }
        self.replacing_terms(&|term| match term {
            ConstTerm::Value(_) | ConstTerm::Bool(_) | ConstTerm::Inferred(_) => None,
            term => Some(ConstTerm::Placed(Box::new(PlacedTerm { placement, term: term.clone() }))),
        })
    }

    /// The type the placed module declares for the param or the port `value` is given to, its generic arguments in place already:
    /// each const term that reads a param or a `let` of that module is read through the placement.
    pub(in crate::types) fn wanted_of(&self, design: &Design, value: BodyExpressionId) -> CheckedType {
        self.replacing_terms(&|term| term.reads_a_name_of_a_module(design).then(|| ConstTerm::Placed(Box::new(PlacedTerm { placement: value, term: term.clone() }))))
    }

    /// This type, the one wanted, with each length and each width read through a placement replaced by the one `found` has at the same place: a
    /// value has the length and the width it is written with, and the placement compares the two (`Obligation::SameLength`).
    pub(in crate::types) fn with_the_lengths_of(&self, found: &CheckedType) -> CheckedType {
        let arguments = |wanted: &[GenericValue], held: &[GenericValue]| wanted.iter().enumerate().map(|(index, value)| match (value, held.get(index)) {
            (GenericValue::Type(wanted), Some(GenericValue::Type(held))) => GenericValue::Type(wanted.with_the_lengths_of(held)),
            (GenericValue::Const(term), Some(GenericValue::Const(held))) if !term.placed_terms().is_empty() => GenericValue::Const(held.clone()),
            _ => value.clone(),
        }).collect::<Vec<_>>();
        match (self, found) {
            (CheckedType::Array(wanted, length), CheckedType::Array(held, held_length)) => {
                let is_placed = length.term().is_some_and(|term| !term.placed_terms().is_empty());
                CheckedType::Array(Box::new(wanted.with_the_lengths_of(held)), if is_placed { held_length.clone() } else { length.clone() })
            }
            (CheckedType::Tuple(wanted), CheckedType::Tuple(held)) if wanted.len() == held.len() => CheckedType::Tuple(wanted.iter().zip(held).map(|(wanted, held)| wanted.with_the_lengths_of(held)).collect()),
            (CheckedType::Struct(wanted), CheckedType::Struct(held)) if wanted.declaration == held.declaration => CheckedType::Struct(crate::types::Nominal { declaration: wanted.declaration, arguments: arguments(&wanted.arguments, &held.arguments) }),
            (CheckedType::Enum(wanted), CheckedType::Enum(held)) if wanted.declaration == held.declaration => CheckedType::Enum(crate::types::Nominal { declaration: wanted.declaration, arguments: arguments(&wanted.arguments, &held.arguments) }),
            (wanted, held) => match (wanted.written_width(), held.written_width()) {
                (Some(width), Some(_)) if !width.placed_terms().is_empty() => held.clone(),
                _ => wanted.clone(),
            },
        }
    }
}
