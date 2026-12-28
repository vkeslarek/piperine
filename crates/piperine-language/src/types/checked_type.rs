//! The types of the supported subset, as data.

mod given_expression;
mod placed_term;

use std::cell::RefCell;

use crate::pom::{BodyExpressionId, CalleeMethod, DeclarationId, DeclarationKind, Design, NumberFamily, PrimitiveType, Reflect};
use super::{GivenExpression, PlacedTerm};

/// A type of the subset. There is no inference variable but the capture of a function type ([`Capture`]): what is outside
/// the subset is refused by the checker, never given a `CheckedType`. The one open type is [`CheckedType::Param`], a generic parameter of the
/// item being checked: a generic body is checked once at its definition with each parameter
/// opaque, so it may use only what the parameter's bounds give (Q1 (c), part I §3 rule 9). `CheckedType`
/// is ordered so that an instantiation, a list of types and values, can key a map.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckedType {
    /// `f64` (`Float<64>`): IEEE 754 binary64.
    F64,
    /// `f32` (`Float<32>`): IEEE 754 binary32.
    F32,
    /// `f16` (`Float<16>`): IEEE 754 binary16.
    F16,
    /// `f128` (`Float<128>`): IEEE 754 binary128.
    F128,
    /// `bool`.
    Bool,
    /// `()`.
    Unit,
    /// A node of the conservative nature declared by this `Nature` declaration.
    Node(DeclarationId),
    /// `gnd`: a node of any nature.
    AnyNode,
    /// `fn(A, B) -> R`, with whether a value of it may be a closure that captures (§1.2.10, §1.2.11).
    Fn(Vec<CheckedType>, Box<CheckedType>, Capture),
    /// A module, by its declaration and the generic arguments its template names (§8.4.3): `G<2>` is
    /// `Module(Nominal { decl: G, arguments: [2] })`; a module that is not generic has none.
    Module(Nominal),
    /// `UInt<N>` (`uN`), `N` in 1..=2^32 - 1.
    UnsignedInteger(u32),
    /// `Int<N>` (`iN`), `N` in 1..=2^32 - 1.
    Integer(u32),
    /// `UInt<N>` or `Int<N>` whose width names const parameters of the generic item being checked (`UInt<N>` in
    /// `impl<const N: usize> Logic<N>`): an integer of a width the instantiation gives. Substitution turns it into
    /// `UInt(n)` or `Int(n)` once the width is a number.
    GenericInteger {
        /// Whether the integer is signed.
        signed: bool,
        /// The width supplied by the instantiation.
        width: ConstTerm,
    },
    /// `Float<N>` whose width names a const parameter of the generic item being checked (`Float<N>` in
    /// `impl<const N: usize> Float<N>`): a float of the width the instantiation gives, one of 16, 32, 64 and 128.
    /// Substitution turns it into `F16`, `F32`, `F64` or `F128` once the width is one of those numbers.
    GenericFloat {
        /// The width supplied by the instantiation.
        width: ConstTerm,
    },
    /// The type of an unsuffixed integer literal whose sign and width no use has fixed yet (`{integer}`, §1.4.2, §1.4.4): the
    /// number is its inference variable. A use that fixes the sign alone makes it `Int<_>` or `UInt<_>` (a `GenericInteger`
    /// whose width is the same variable); one that fixes the type makes it that integer type; the end of the body gives it
    /// the default `i32`.
    OpenInteger(u32),
    /// An enum of unit variants deriving `Repr`, by its declaration.
    Enum(Nominal),
    /// `(A, B, ..)` (§1.2.4), and `(A,)` of one field.
    Tuple(Vec<CheckedType>),
    /// A discrete carrier of the nature `Bit<value>` (a `signal` or a port). Reading one gives
    /// its `value`; the carrier type itself is what a declaration has.
    Carrier {
        /// The carrier's nature declaration.
        nature: DeclarationId,
        /// The type obtained by reading the carrier.
        value: Box<CheckedType>,
    },
    /// `Event` (part IV §13): something that fires at instants. It has no `Repr`: it is never
    /// carried, committed or stored.
    Event,
    /// `str` (§1.2.9), the type of a string: a value type with no `Repr`, so it is never carried,
    /// committed or derived. A string is text known at elaboration, kept on the site that reads it.
    Str,
    /// The type of an expression that never completes: `return`, `break`, `continue` and a
    /// `loop` with no `break` (§1.5.16). It fits any required type.
    Never,
    /// A `struct` of named, positional or no fields, by its declaration (§1.3.1): a nominal type.
    Struct(Nominal),
    /// `[T; N]`: `N` values of one type (§1.2.5).
    Array(Box<CheckedType>, Length),
    /// The value of `a..b`, `a..=b`, `a..`, `..b` or `..=b` over one integer or float type (§1.5.11,
    /// H.6). It cannot be written. `iterable` is true for an integer range with both bounds: only
    /// that range is an iterator (H.6 rule 3).
    Range {
        /// The type of the range's bounds and elements.
        element: Box<CheckedType>,
        /// Whether the range is an iterator.
        iterable: bool,
    },
    /// The iterator of `iter()`, a range or an adaptor (H.7). It cannot be written. `reversible`
    /// is true when `rev` applies (H.7 rule 3): `iter()` of an array, an integer range, and the
    /// `map`, `enumerate`, `zip` and `rev` of those.
    Iterator {
        /// The type of the iterator's elements.
        element: Box<CheckedType>,
        /// Whether the iterator can run backwards.
        reversible: bool,
    },
    /// A type or nature parameter of the generic item being checked (`T` of `fn f<T: Repr>`),
    /// by its declaration: opaque, it offers what its bounds give and nothing else.
    Param(DeclarationId),
    /// The anonymous record type the fields of one call form (§3.2.13): what the named variadic's type parameter is at
    /// that call. It cannot be written.
    Record(RecordType),
}

/// Whether a value of a function type may be a closure that captures (§1.2.10, §1.2.11): only a closure that captures
/// nothing is a function pointer, so a value that may capture is refused where a written `fn(..) -> R` is wanted. The
/// capture is part of the function type, carried wherever the type goes (an element, a field, a generic argument, a binding
/// of a pattern), but it takes no part in equality, order or fit: two function types of one signature are one type for
/// unification, for an instance and for the generated code, which holds every function value the same way.
#[derive(Debug, Clone)]
pub enum Capture {
    /// A written function pointer `fn(..) -> R`: a parameter, an annotation, a field, a result. A value that may capture is
    /// refused where one is wanted; a value of it captures nothing.
    Pointer,
    /// The type of a function value found in a body: it captures when one of its sources does, and none is a closure that
    /// captures nothing (a named `fn`, a closure that captures nothing).
    Found(std::collections::BTreeSet<CaptureSource>),
}

/// Where the capture of a function type comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaptureSource {
    /// A closure that captures a name of its body, written there.
    Closure,
    /// The values that meet in one place: a local, the arms of an `if` or a `match`, the elements of an array, a generic
    /// argument a call or a constructor infers. Each value that meets there feeds it; it captures when one of them does.
    Variable(u32),
}

impl Capture {
    /// The capture of a function value that captures nothing and meets nothing: a named `fn`, a closure that captures
    /// nothing, the callable a bound by `Fn` gives.
    pub fn nothing() -> Capture {
        Capture::Found(std::collections::BTreeSet::new())
    }

    /// The capture of a closure, from whether it captures a name.
    pub fn of_closure(captures: bool) -> Capture {
        Capture::Found(if captures { std::collections::BTreeSet::from([CaptureSource::Closure]) } else { std::collections::BTreeSet::new() })
    }

    /// The sources of the capture: none for a function pointer.
    pub fn sources(&self) -> impl Iterator<Item = CaptureSource> + '_ {
        let sources = match self {
            Capture::Pointer => None,
            Capture::Found(sources) => Some(sources),
        };
        sources.into_iter().flatten().copied()
    }
}

/// A capture takes no part in the equality of types (see [`Capture`]).
impl PartialEq for Capture {
    fn eq(&self, _other: &Capture) -> bool {
        true
    }
}

/// A capture takes no part in the equality of types.
impl Eq for Capture {}

/// A capture takes no part in the order of types, which keys an instantiation.
impl PartialOrd for Capture {
    fn partial_cmp(&self, other: &Capture) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// A capture takes no part in the order of types.
impl Ord for Capture {
    fn cmp(&self, _other: &Capture) -> std::cmp::Ordering {
        std::cmp::Ordering::Equal
    }
}

/// The anonymous record type of the fields of one call (§3.2.13): the fields in the order written, then, for a call that
/// forwards a named variadic of the function it stands in (`..fields`, §3.2.15), that variadic's type parameter, whose
/// fields an instantiation appends.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordType {
    /// The fields written at the call, each with the type of its value.
    pub fields: Vec<RecordTypeField>,
    /// The type parameter of the named variadic the call forwards, `None` for a call that forwards none.
    pub forward: Option<DeclarationId>,
}

/// One field of an anonymous record type: its name and the type of its value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordTypeField {
    /// The field's name, as written (`level` of `level: 1`).
    pub name: String,
    /// The type of the field's value.
    pub value_type: CheckedType,
}

/// How a type spells the declaration of a struct, an enum or a module: as its author writes it in a message, or by its path, which tells
/// two declarations of one name in two modules apart (the names the elaborator gives what it lowers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeSpelling {
    /// The bare name, for a message.
    Message,
    /// The path of the declaration, `std::` first for one the library declares.
    Path,
}

impl TypeSpelling {
    /// The name of the declaration `declaration`, `None` for one that has no name.
    pub fn declaration(self, design: &Design, declaration: DeclarationId) -> Option<String> {
        let data = design.declaration_data(declaration);
        let name = data.name.as_ref()?;
        match self {
            TypeSpelling::Message => Some(name.text.clone()),
            TypeSpelling::Path => Some(self.qualified(design, declaration)),
        }
    }

    /// The path of `declaration`, one with no name of its own (a block of behavior) included: `std::` first for one the library
    /// declares, and `crate$name::` first where another crate holds an item of the same path, so `fir::gain` of the root and of a
    /// dependency are two names. No name of a source holds a `$`.
    pub fn qualified(self, design: &Design, declaration: DeclarationId) -> String {
        let declared = design.declaration(declaration);
        let qualified = declared.qualified_name();
        let owner = declared.owning_crate();
        if owner.is_std() {
            format!("std::{qualified}")
        } else if Self::is_held_by_another_crate(design, declaration) {
            format!("crate${}::{qualified}", owner.name())
        } else {
            qualified
        }
    }

    /// Whether a crate other than that of `declaration`, the library apart, holds an item at the path of the item of a
    /// namespace that is or holds `declaration`.
    fn is_held_by_another_crate(design: &Design, declaration: DeclarationId) -> bool {
        let owner = design.declaration(declaration).owning_crate();
        let mut others = design.crates().into_iter().filter(|other| *other != owner && !other.is_std()).peekable();
        if others.peek().is_none() {
            return false;
        }
        let mut path = Vec::new();
        let mut at = Some(design.declaration(declaration));
        while let Some(declared) = at {
            // what is below an item of a namespace is in it: the path starts at that item
            if matches!(declared.declared_in().map(|holder| holder.kind()), Some(DeclarationKind::Namespace(_))) {
                path.push(declared);
            }
            at = declared.declared_in();
        }
        others.any(|other| {
            let found = path.iter().rev().try_fold(other.root().declaration(), |holder, declared| holder.children().into_iter().find(|child| child.name().is_some() && child.name() == declared.name()));
            found.is_some() && !path.is_empty()
        })
    }
}

impl RecordType {
    /// The record as a model author would read it, for messages: `{ level: i32, msg: str, ..F }`.
    pub fn name(&self, design: &Design) -> String {
        self.spell(design, TypeSpelling::Message)
    }

    /// The record with its field types spelled as `spelling` says.
    pub fn spell(&self, design: &Design, spelling: TypeSpelling) -> String {
        let mut parts: Vec<String> = self.fields.iter().map(|field| format!("{}: {}", field.name, field.value_type.spell(design, spelling))).collect();
        if let Some(given) = self.forward {
            parts.push(format!("..{}", CheckedType::Param(given).spell(design, spelling)));
        }
        format!("{{ {} }}", parts.join(", "))
    }
}

/// Instances of generic structs and enums, each once, in the order met. A check meets an instance at every expression
/// of its type, so whether one is held is asked of an index.
#[derive(Default)]
pub struct GenericInstances {
    /// The instances in the order met.
    ordered: Vec<Nominal>,
    /// The same instances, by their order as values.
    held: std::collections::BTreeSet<Nominal>,
}

impl GenericInstances {
    /// Whether `nominal` is one of them.
    pub fn holds(&self, nominal: &Nominal) -> bool {
        self.held.contains(nominal)
    }

    /// Adds `nominal` after the ones held, when it is none of them.
    pub fn push(&mut self, nominal: Nominal) {
        if self.held.insert(nominal.clone()) {
            self.ordered.push(nominal);
        }
    }

    /// The instance met after `position` others.
    pub fn at(&self, position: usize) -> Option<&Nominal> {
        self.ordered.get(position)
    }

    /// Keeps the instances `keeps` accepts, in their order.
    pub fn keep(&mut self, mut keeps: impl FnMut(&Nominal) -> bool) {
        self.ordered.retain(|nominal| keeps(nominal));
        self.held.retain(|nominal| keeps(nominal));
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.ordered.is_empty()
    }

    /// The instances in the order met.
    pub fn into_ordered(self) -> Vec<Nominal> {
        self.ordered
    }
}

/// A struct or an enum by its declaration and the generic arguments it is written with: `Pair<f64>`
/// is `Nominal { decl: Pair, arguments: [f64] }`. The arguments of a type that is not generic are
/// empty, and two uses are one type exactly when their `Nominal`s are equal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Nominal {
    /// The declaration of the struct or enum.
    pub declaration: DeclarationId,
    /// The arguments for its generic parameters, in order; one for each parameter once the type
    /// is written out in full.
    pub arguments: Vec<GenericValue>,
}

impl Nominal {
    /// The generic arguments, `<f64, 4>`, each spelled as `spelling` says, or nothing for a type that has none.
    pub fn arguments_spelled(&self, design: &Design, spelling: TypeSpelling) -> String {
        if self.arguments.is_empty() {
            return String::new();
        }
        let names: Vec<String> = self.arguments.iter().map(|argument| argument.spell(design, spelling)).collect();
        format!("<{}>", names.join(", "))
    }

    /// The use with the const terms its arguments are or hold replaced by what `replace` gives for them
    /// ([`CheckedType::replacing_terms`]).
    pub fn replacing_terms(&self, replace: &dyn Fn(&ConstTerm) -> Option<ConstTerm>) -> Nominal {
        Nominal { declaration: self.declaration, arguments: self.arguments.iter().map(|argument| argument.replacing_terms(replace)).collect() }
    }

    /// The type `decl` names with no generic argument.
    pub fn plain(decl: DeclarationId) -> Nominal {
        Nominal { declaration: decl, arguments: Vec::new() }
    }
}

/// What a const term of a type counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthMeasure {
    /// The elements of an array, or a const argument of a generic type.
    Elements,
    /// The bits of a number (`UInt<{ n }>`, `Float<{ n * 16 }>`).
    Bits,
}

/// Two lengths, or two widths, that a definition can only accept: they are compared by value where they have one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredLength {
    /// The one found.
    pub found: Length,
    /// The one wanted.
    pub expected: Length,
    /// What the two count.
    pub measure: LengthMeasure,
}

impl CheckedType {
    /// What a message calls the type of an expression that never gives a value (§1.5.16).
    pub(in crate::types) const NEVER_NAME: &'static str = "!";

    /// Whether a value of this type is one of the elaboration alone, which no carrier holds (§1 rule 9, §13 rule 8): a
    /// text, a range, an iterator, a module template or an `Event`.
    pub fn is_elaboration_value(&self) -> bool {
        matches!(self, CheckedType::Str | CheckedType::Range { .. } | CheckedType::Iterator { .. } | CheckedType::Module(_) | CheckedType::Event)
    }

    /// Whether a value of this type may stand where `expected` is wanted: equal types, where an array
    /// length built from const parameters agrees with any other length until the item is instantiated
    /// ([`Length::fits`]); the arguments of a generic type are compared the same way.
    pub fn fits(&self, expected: &CheckedType) -> bool {
        self.fits_by(expected, &|_| false)
    }

    /// [`CheckedType::fits`] where a const argument `is_open` says has its value only in a body may be any other: the two are
    /// compared there ([`CheckedType::deferred_lengths`]).
    pub(in crate::types) fn fits_by(&self, expected: &CheckedType, is_open: &dyn Fn(&ConstTerm) -> bool) -> bool {
        let all_fit = |found: &[CheckedType], wanted: &[CheckedType]| found.len() == wanted.len() && found.iter().zip(wanted).all(|(found, wanted)| found.fits_by(wanted, is_open));
        match (self, expected) {
            (CheckedType::Array(found, found_length), CheckedType::Array(wanted, wanted_length)) => found.fits_by(wanted, is_open) && found_length.fits(wanted_length),
            // one discrete nature is of one value type (§6.1.3)
            (CheckedType::Carrier { nature: found, value: found_value }, CheckedType::Carrier { nature: wanted, value: wanted_value }) => found == wanted && found_value.fits_by(wanted_value, is_open),
            // `gnd` is a node of every continuous nature (§6 rule 1): it stands where a node of a nature is wanted, and one such
            // node where any node is (the arms of a node chosen at elaboration, §1.4.7)
            (CheckedType::AnyNode, CheckedType::Node(_)) | (CheckedType::Node(_), CheckedType::AnyNode) => true,
            (CheckedType::GenericInteger { signed: found, width: found_width }, CheckedType::GenericInteger { signed: wanted, width: wanted_width }) => found == wanted && Length::Generic(found_width.clone()).fits(&Length::Generic(wanted_width.clone())),
            (CheckedType::GenericInteger { signed, .. }, CheckedType::UnsignedInteger(_)) | (CheckedType::UnsignedInteger(_), CheckedType::GenericInteger { signed, .. }) if !signed => true,
            (CheckedType::GenericInteger { signed, .. }, CheckedType::Integer(_)) | (CheckedType::Integer(_), CheckedType::GenericInteger { signed, .. }) if *signed => true,
            (CheckedType::GenericFloat { width: found }, CheckedType::GenericFloat { width: wanted }) => Length::Generic(found.clone()).fits(&Length::Generic(wanted.clone())),
            // an integer literal's open type agrees with every integer type: the variables' table judges its sign and values
            (CheckedType::OpenInteger(_), other) | (other, CheckedType::OpenInteger(_)) => other.is_integer(),
            // a width an instantiation has not given yet agrees with every float; a number that is no float width with none
            (CheckedType::GenericFloat { width }, other) | (other, CheckedType::GenericFloat { width }) if !matches!(width, ConstTerm::Value(_)) => other.is_float(),
            (CheckedType::Tuple(found), CheckedType::Tuple(wanted)) => all_fit(found, wanted),
            // a range fits by its elements, whichever bounds it has: they are one type (H.9), and an iteration over one with
            // no end stops the run; an iterator fits by its elements where it runs backwards when that is wanted
            (CheckedType::Range { element: found, .. }, CheckedType::Range { element: wanted, .. }) => found.fits_by(wanted, is_open),
            (CheckedType::Iterator { element: found, reversible: found_reversible }, CheckedType::Iterator { element: wanted, reversible: wanted_reversible }) => (*found_reversible || !*wanted_reversible) && found.fits_by(wanted, is_open),
            (CheckedType::Fn(found, found_result, _), CheckedType::Fn(wanted, wanted_result, _)) => all_fit(found, wanted) && found_result.fits_by(wanted_result, is_open),
            (CheckedType::Struct(found), CheckedType::Struct(wanted)) | (CheckedType::Enum(found), CheckedType::Enum(wanted)) | (CheckedType::Module(found), CheckedType::Module(wanted)) => {
                found.declaration == wanted.declaration
                    && found.arguments.len() == wanted.arguments.len()
                    && found.arguments.iter().zip(&wanted.arguments).all(|pair| match pair {
                        (GenericValue::Type(found), GenericValue::Type(wanted)) => found.fits_by(wanted, is_open),
                        // an argument of a placed module has its value where the module is placed
                        (GenericValue::Const(found), GenericValue::Const(wanted)) => found == wanted || [found, wanted].into_iter().any(|term| !term.placed_terms().is_empty() || is_open(term)),
                        (found, wanted) => found == wanted,
                    })
            }
            _ => self == expected,
        }
    }

    /// Whether a value of this type, standing where `expected` is wanted, makes an integer width that is a const parameter
    /// `opaque` says is opaque here the fixed width of the other (`UInt<N>` of the item being checked where `u8` is wanted):
    /// such a parameter is a name in the body of its item, never a number (§3 rule 9). A parameter of an item being weighed
    /// or instantiated is no such name. Elements, components and type arguments are compared the same way.
    pub fn fixes_an_opaque_width(&self, expected: &CheckedType, opaque: &dyn Fn(DeclarationId) -> bool) -> bool {
        match (self, expected) {
            (CheckedType::GenericInteger { width: ConstTerm::Param(parameter), .. }, CheckedType::Integer(_) | CheckedType::UnsignedInteger(_)) | (CheckedType::Integer(_) | CheckedType::UnsignedInteger(_), CheckedType::GenericInteger { width: ConstTerm::Param(parameter), .. }) => opaque(*parameter),
            (CheckedType::Array(found, _), CheckedType::Array(wanted, _)) | (CheckedType::Range { element: found, .. }, CheckedType::Range { element: wanted, .. }) | (CheckedType::Iterator { element: found, .. }, CheckedType::Iterator { element: wanted, .. }) | (CheckedType::Carrier { value: found, .. }, CheckedType::Carrier { value: wanted, .. }) => found.fixes_an_opaque_width(wanted, opaque),
            (CheckedType::Tuple(found), CheckedType::Tuple(wanted)) => found.iter().zip(wanted).any(|(found, wanted)| found.fixes_an_opaque_width(wanted, opaque)),
            (CheckedType::Struct(found), CheckedType::Struct(wanted)) | (CheckedType::Enum(found), CheckedType::Enum(wanted)) => found.arguments.iter().zip(&wanted.arguments).any(|pair| match pair {
                (GenericValue::Type(found), GenericValue::Type(wanted)) => found.fixes_an_opaque_width(wanted, opaque),
                _ => false,
            }),
            _ => false,
        }
    }

    /// Whether a value of this type is a receiver of a method whose `self` has the type `own`: [`CheckedType::fits`], except that a
    /// range or an iterator is the receiver of the methods of its type whatever its iterability or its reversibility, the
    /// two flags the contracts of those methods read (H.6 rule 3, H.7 rule 3).
    pub fn is_receiver_of(&self, own: &CheckedType) -> bool {
        match (self, own) {
            (CheckedType::Range { element: found, .. }, CheckedType::Range { element: wanted, .. }) | (CheckedType::Iterator { element: found, .. }, CheckedType::Iterator { element: wanted, .. }) => found.fits(wanted),
            _ => self.fits(own),
        }
    }

    /// The width of a number type as a const term, `None` for a literal's open width and for a type that is no number of a width.
    pub(in crate::types) fn written_width(&self) -> Option<ConstTerm> {
        match self {
            CheckedType::GenericInteger { width: ConstTerm::Inferred(_), .. } | CheckedType::GenericFloat { width: ConstTerm::Inferred(_) } => None,
            CheckedType::GenericInteger { width, .. } | CheckedType::GenericFloat { width } => Some(width.clone()),
            number => number.integer_shape().map(|(width, _)| width).or_else(|| number.float_width()).map(|width| ConstTerm::Value(i128::from(width))),
        }
    }

    /// The pairs of lengths and of widths [`CheckedType::fits`] accepted without deciding them: where `self` and `expected`
    /// have arrays whose lengths, or numbers whose widths, are not the same number and not the same parameter, because one is
    /// built from const parameters. The instantiation compares each pair by value.
    pub fn deferred_lengths(&self, expected: &CheckedType) -> Vec<DeferredLength> {
        match (self, expected) {
            (CheckedType::Array(found, found_length), CheckedType::Array(wanted, wanted_length)) => {
                let mut pairs = found.deferred_lengths(wanted);
                if found_length != wanted_length {
                    pairs.push(DeferredLength { found: found_length.clone(), expected: wanted_length.clone(), measure: LengthMeasure::Elements });
                }
                pairs
            }
            (CheckedType::Tuple(found), CheckedType::Tuple(wanted)) => found.iter().zip(wanted).flat_map(|(found, wanted)| found.deferred_lengths(wanted)).collect(),
            (CheckedType::Range { element: found, .. }, CheckedType::Range { element: wanted, .. }) | (CheckedType::Iterator { element: found, .. }, CheckedType::Iterator { element: wanted, .. }) | (CheckedType::Carrier { value: found, .. }, CheckedType::Carrier { value: wanted, .. }) => found.deferred_lengths(wanted),
            (CheckedType::Fn(found, found_result, _), CheckedType::Fn(wanted, wanted_result, _)) => found.iter().zip(wanted).flat_map(|(found, wanted)| found.deferred_lengths(wanted)).chain(found_result.deferred_lengths(wanted_result)).collect(),
            // the type arguments of one generic item: `Option<[f64; N]>` where `Option<[f64; 2]>` is wanted
            (CheckedType::Struct(found), CheckedType::Struct(wanted)) | (CheckedType::Enum(found), CheckedType::Enum(wanted)) | (CheckedType::Module(found), CheckedType::Module(wanted)) => {
                found.arguments.iter().zip(&wanted.arguments).flat_map(|pair| match pair {
                    (GenericValue::Type(found), GenericValue::Type(wanted)) => found.deferred_lengths(wanted),
                    (GenericValue::Const(found), GenericValue::Const(wanted)) if found != wanted => vec![DeferredLength { found: Length::Generic(found.clone()), expected: Length::Generic(wanted.clone()), measure: LengthMeasure::Elements }],
                    _ => Vec::new(),
                }).collect()
            }
            (found, wanted) => match (found.written_width(), wanted.written_width()) {
                (Some(found), Some(wanted)) if found != wanted => vec![DeferredLength { found: Length::Generic(found), expected: Length::Generic(wanted), measure: LengthMeasure::Bits }],
                _ => Vec::new(),
            },
        }
    }

    /// Every instance of a generic struct or enum the type holds, each with all its arguments given (no parameter in
    /// them), an instance's own arguments before it: what the elaborator gives an arena entry.
    pub fn generic_instances(&self, out: &mut GenericInstances) {
        match self {
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => {
                nominal.arguments.iter().for_each(|argument| {
                    if let GenericValue::Type(ty) = argument {
                        ty.generic_instances(out);
                    }
                });
                if !nominal.arguments.is_empty() && !out.holds(nominal) && !self.has_param() {
                    out.push(nominal.clone());
                }
            }
            CheckedType::Array(inner, _) => inner.generic_instances(out),
            CheckedType::Tuple(items) => items.iter().for_each(|item| item.generic_instances(out)),
            CheckedType::Fn(params, ret, _) => {
                params.iter().for_each(|param| param.generic_instances(out));
                ret.generic_instances(out);
            }
            _ => {}
        }
    }

    /// The literal variables (§1.4.4) the type holds, in the order met: the open widths of float literals and the open types of
    /// integer literals.
    pub fn inferred_widths(&self) -> Vec<u32> {
        let mut found = Vec::new();
        self.collect_inferred_widths(&mut found);
        found
    }

    /// Adds the literal variables of the type to `found`.
    fn collect_inferred_widths(&self, found: &mut Vec<u32>) {
        match self {
            CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) } | CheckedType::GenericInteger { width: ConstTerm::Inferred(variable), .. } | CheckedType::OpenInteger(variable) => found.push(*variable),
            CheckedType::Fn(params, ret, _) => {
                params.iter().for_each(|param| param.collect_inferred_widths(found));
                ret.collect_inferred_widths(found);
            }
            CheckedType::Array(inner, _) | CheckedType::Range { element: inner, .. } | CheckedType::Iterator { element: inner, .. } | CheckedType::Carrier { value: inner, .. } => inner.collect_inferred_widths(found),
            CheckedType::Tuple(items) => items.iter().for_each(|item| item.collect_inferred_widths(found)),
            CheckedType::Record(record) => record.fields.iter().for_each(|field| field.value_type.collect_inferred_widths(found)),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) | CheckedType::Module(nominal) => nominal.arguments.iter().for_each(|argument| match argument {
                GenericValue::Type(ty) => ty.collect_inferred_widths(found),
                GenericValue::Const(ConstTerm::Inferred(variable)) => found.push(*variable),
                _ => {}
            }),
            _ => {}
        }
    }

    /// The type with each const term it holds, the length of an array, the width of a number or a const argument of a struct or an enum at any
    /// depth, in what a carrier carries too, replaced by the number `read` gives for it; one `read` gives nothing for stays as it is.
    pub fn reading_terms(&self, read: &dyn Fn(&ConstTerm) -> Option<i128>) -> CheckedType {
        self.replacing_terms(&|term| read(term).map(ConstTerm::Value))
    }

    /// The type with each const term it holds, at the places [`CheckedType::reading_terms`] names, replaced by the term
    /// `replace` gives for it; one `replace` gives nothing for stays as it is.
    pub fn replacing_terms(&self, replace: &dyn Fn(&ConstTerm) -> Option<ConstTerm>) -> CheckedType {
        let within = |ty: &CheckedType| Box::new(ty.replacing_terms(replace));
        match self {
            CheckedType::Array(element, length) => CheckedType::Array(within(element), length.replacing_terms(replace)),
            CheckedType::Struct(nominal) => CheckedType::Struct(nominal.replacing_terms(replace)),
            CheckedType::Enum(nominal) => CheckedType::Enum(nominal.replacing_terms(replace)),
            CheckedType::Tuple(items) => CheckedType::Tuple(items.iter().map(|item| item.replacing_terms(replace)).collect()),
            CheckedType::Fn(params, ret, capture) => CheckedType::Fn(params.iter().map(|param| param.replacing_terms(replace)).collect(), within(ret), capture.clone()),
            CheckedType::Carrier { nature, value } => CheckedType::Carrier { nature: *nature, value: within(value) },
            CheckedType::Range { element, iterable } => CheckedType::Range { element: within(element), iterable: *iterable },
            CheckedType::Iterator { element, reversible } => CheckedType::Iterator { element: within(element), reversible: *reversible },
            CheckedType::GenericInteger { signed, width } => match replace(width) {
                Some(ConstTerm::Value(bits)) => match u32::try_from(bits).ok().filter(|bits| *bits > 0) {
                    Some(bits) if *signed => CheckedType::Integer(bits),
                    Some(bits) => CheckedType::UnsignedInteger(bits),
                    None => self.clone(),
                },
                Some(replaced) => CheckedType::GenericInteger { signed: *signed, width: replaced },
                None => self.clone(),
            },
            CheckedType::GenericFloat { width } => match replace(width) {
                Some(ConstTerm::Value(bits)) => u32::try_from(bits).ok().and_then(CheckedType::float).unwrap_or_else(|| self.clone()),
                Some(replaced) => CheckedType::GenericFloat { width: replaced },
                None => self.clone(),
            },
            other => other.clone(),
        }
    }

    /// Every const term the type holds, at the places [`CheckedType::reading_terms`] names.
    pub fn const_terms(&self) -> Vec<ConstTerm> {
        let found = RefCell::new(Vec::new());
        self.replacing_terms(&|term| {
            found.borrow_mut().push(term.clone());
            None
        });
        found.into_inner()
    }

    /// Whether a type parameter is mentioned anywhere in the type, an argument and a length included.
    pub fn has_param(&self) -> bool {
        match self {
            // the open width of a literal is an inference variable, not a parameter
            CheckedType::GenericFloat { width: ConstTerm::Inferred(_) } | CheckedType::GenericInteger { width: ConstTerm::Inferred(_), .. } | CheckedType::OpenInteger(_) => false,
            CheckedType::Param(_) | CheckedType::GenericInteger { .. } | CheckedType::GenericFloat { .. } => true,
            CheckedType::Fn(params, ret, _) => params.iter().any(CheckedType::has_param) || ret.has_param(),
            CheckedType::Range { element: inner, .. } | CheckedType::Iterator { element: inner, .. } | CheckedType::Carrier { value: inner, .. } => inner.has_param(),
            CheckedType::Tuple(items) => items.iter().any(CheckedType::has_param),
            CheckedType::Record(record) => record.forward.is_some() || record.fields.iter().any(|field| field.value_type.has_param()),
            CheckedType::Array(element, length) => element.has_param() || matches!(length, Length::Generic(_)),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) | CheckedType::Module(nominal) => nominal.arguments.iter().any(GenericValue::has_param),
            _ => false,
        }
    }

    /// The module `decl` with no generic argument: a module that is not generic, or one whose arguments are not named here.
    pub fn module(decl: DeclarationId) -> CheckedType {
        CheckedType::Module(Nominal::plain(decl))
    }

    /// The struct `decl`, not generic.
    pub fn structure(decl: DeclarationId) -> CheckedType {
        CheckedType::Struct(Nominal::plain(decl))
    }

    /// Whether the iterator the row `row` yields from a receiver of this type can run backwards, which `Iterator<T>` does not
    /// write (H.7 rule 3, H.9 names one type): `iter` of an array and `rev` give one that can, `map` and `enumerate` keep the
    /// receiver's, `filter` gives one that cannot. `None` for a row that yields no iterator, and for `zip`, whose result also depends on its argument.
    pub fn iterator_result_can_run_backward(&self, row: CalleeMethod) -> Option<bool> {
        match row {
            CalleeMethod::ArrayIter | CalleeMethod::IteratorRev => Some(true),
            CalleeMethod::IteratorMap | CalleeMethod::IteratorEnumerate => Some(self.is_reversible_source()),
            CalleeMethod::IteratorFilter => Some(false),
            _ => None,
        }
    }

    /// Whether the engine's row `row` applies to this receiver: `rev` to a reversible source alone (H.7 rule 3), and no method of an
    /// iterator to a range without both bounds (H.6 rule 3). `Iterator<T>` and `Range<T>` do not write either condition.
    pub fn admits_row(&self, row: CalleeMethod) -> bool {
        match self {
            CheckedType::Iterator { reversible, .. } => *reversible || row != CalleeMethod::IteratorRev,
            CheckedType::Range { iterable, .. } => *iterable || !row.is_iterator_row(),
            _ => true,
        }
    }

    /// Whether this is a source `rev` applies to (H.7 rule 3): an iterator known to be reversible, or an integer range with both bounds.
    pub fn is_reversible_source(&self) -> bool {
        matches!(self, CheckedType::Iterator { reversible: true, .. } | CheckedType::Range { iterable: true, .. })
    }

    /// The type of a choice whose first value has this type: an iterator a choice gives is no source H.7 rule 3 lists, so it
    /// cannot run backwards, whichever its values could; any other type is itself.
    pub fn of_a_choice(self) -> CheckedType {
        match self {
            CheckedType::Iterator { element, .. } => CheckedType::Iterator { element, reversible: false },
            other => other,
        }
    }

    /// The payload type when this is the optional enum `std` declares (`T?`); `None` for any other type.
    pub fn optional_payload(&self, design: &Design) -> Option<&CheckedType> {
        let CheckedType::Enum(nominal) = self else { return None };
        if design.language_items().optional_type_declaration() != Some(nominal.declaration) {
            return None;
        }
        match nominal.arguments.as_slice() {
            [GenericValue::Type(held)] => Some(held),
            _ => None,
        }
    }

    /// Whether this is the optional enum `std` declares (`T?`).
    pub fn is_optional(&self, design: &Design) -> bool {
        self.optional_payload(design).is_some()
    }

    /// The type `held?` (§3.3): the enum the form stands for, applied to `held`; `None` when `std` declares no such enum.
    pub fn optional(design: &Design, held: CheckedType) -> Option<CheckedType> {
        let declaration = design.language_items().optional_type_declaration()?;
        Some(CheckedType::Enum(Nominal { declaration, arguments: vec![GenericValue::Type(held)] }))
    }

    /// The enum `decl`, not generic.
    pub fn enumeration(decl: DeclarationId) -> CheckedType {
        CheckedType::Enum(Nominal::plain(decl))
    }
}

/// The number of elements of an array type (§1.2.5): a number, or a const parameter or expression of
/// the generic item being checked, which the elaborator folds per instantiation (§3.8.3). A
/// generic length is legal only inside a generic item (D14).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Length {
    /// A length known now.
    Fixed(u64),
    /// A length that names const parameters.
    Generic(ConstTerm),
}

impl Length {
    /// The most elements an array holds (Appendix C.2.1): 2^32.
    pub const LIMIT: u64 = 1 << 32;

    /// Why an array of `count` elements is refused (`E0104`), `None` for a count within [`Length::LIMIT`].
    pub fn past_limit(count: u128) -> Option<String> {
        (count > u128::from(Self::LIMIT)).then(|| format!("an array of {count} elements is longer than the limit of 2^32 ({}) elements (Appendix C.2.1)", Self::LIMIT))
    }

    /// Whether some length is both `self` and `other`, a length built from const parameters standing for any number.
    pub fn overlaps(&self, other: &Length) -> bool {
        match (self, other) {
            (Length::Fixed(first), Length::Fixed(second)) => first == second,
            (Length::Fixed(fixed), Length::Generic(term)) | (Length::Generic(term), Length::Fixed(fixed)) => term.overlaps(&ConstTerm::Value(i128::from(*fixed))),
            (Length::Generic(first), Length::Generic(second)) => first.overlaps(second),
        }
    }

    /// Whether a value of length `self` may stand where one of length `expected` is wanted. Two
    /// numbers agree when equal and a parameter with itself; every other pair involves a length
    /// built from const parameters, which is compared by value when the item is instantiated (Q1 (c), §3.8.9), so
    /// the definition accepts it, except two lengths of the definition itself that are not the same expression
    /// token for token (`GenericsSolver::compatible_at`, §1.2.3).
    pub fn fits(&self, expected: &Length) -> bool {
        match (self, expected) {
            (Length::Fixed(found), Length::Fixed(wanted)) => found == wanted,
            (Length::Generic(ConstTerm::Param(found)), Length::Generic(ConstTerm::Param(wanted))) => found == wanted,
            _ => true,
        }
    }

    /// The length with the term it is replaced by what `replace` gives for it; a number no length is leaves it as it is.
    pub fn replacing_terms(&self, replace: &dyn Fn(&ConstTerm) -> Option<ConstTerm>) -> Length {
        let Length::Generic(term) = self else { return self.clone() };
        match replace(term) {
            Some(ConstTerm::Value(count)) => u64::try_from(count).map_or_else(|_| self.clone(), Length::Fixed),
            Some(replaced) => Length::Generic(replaced),
            None => self.clone(),
        }
    }

    /// The const term of a length built from const parameters, `None` for a number.
    pub fn term(&self) -> Option<&ConstTerm> {
        match self {
            Length::Fixed(_) => None,
            Length::Generic(term) => Some(term),
        }
    }

    /// The length as a const term: a number is its value.
    pub fn into_term(self) -> ConstTerm {
        match self {
            Length::Fixed(count) => ConstTerm::Value(i128::from(count)),
            Length::Generic(term) => term,
        }
    }

    /// The length as a number, `None` for a generic one.
    pub fn fixed(&self) -> Option<u64> {
        match self {
            Length::Fixed(n) => Some(*n),
            Length::Generic(_) => None,
        }
    }

    /// The length as a model author writes it, for messages.
    pub fn name(&self, design: &Design) -> String {
        match self {
            Length::Fixed(n) => n.to_string(),
            Length::Generic(ConstTerm::Value(n)) => n.to_string(),
            Length::Generic(ConstTerm::Bool(b)) => b.to_string(),
            Length::Generic(ConstTerm::Param(param)) => design.declaration_data(*param).name.as_ref().map_or_else(|| "N".to_string(), |n| n.text.clone()),
            Length::Generic(ConstTerm::Expression(expr)) => format!("{{{}}}", design.expression(*expr).text()),
            Length::Generic(ConstTerm::Given(given)) => format!("{{{}}}", given.name(design)),
            Length::Generic(ConstTerm::Placed(placed)) => Length::Generic(placed.term().clone()).name(design),
            Length::Generic(ConstTerm::Width(ty)) => match &**ty {
                CheckedType::Param(param) => format!("{}::WIDTH", design.declaration_data(*param).name.as_ref().map_or("T", |n| n.text.as_str())),
                open => format!("{}::WIDTH", open.source_name(design)),
            },
            Length::Generic(ConstTerm::Inferred(_)) => "_".to_string(),
        }
    }
}

impl CheckedType {
    /// The array of `length` elements of `element`.
    pub fn array(element: CheckedType, length: u64) -> CheckedType {
        CheckedType::Array(Box::new(element), Length::Fixed(length))
    }
}

/// What a generic parameter is given at a use or an instantiation (§3.8): a type for a type or
/// nature parameter, a const for a const parameter, a function name or a closure for a parameter
/// bounded by `Fn(A) -> R`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum GenericValue {
    /// A type, or a nature as the type of a node.
    Type(CheckedType),
    /// A value of a const parameter.
    Const(ConstTerm),
    /// A function named for an `Fn` bound.
    Function(DeclarationId),
    /// A closure written for an `Fn` bound, by its expression; every closure is its own type.
    Closure(BodyExpressionId),
}

impl GenericValue {
    /// Whether a parameter is mentioned anywhere in the argument, one the use of it has still to give.
    pub fn has_param(&self) -> bool {
        match self {
            GenericValue::Type(ty) => ty.has_param(),
            GenericValue::Const(ConstTerm::Param(_) | ConstTerm::Width(_) | ConstTerm::Expression(_) | ConstTerm::Given(_) | ConstTerm::Placed(_)) => true,
            _ => false,
        }
    }

    /// The argument with the const terms it is or holds replaced by what `replace` gives for them
    /// ([`CheckedType::replacing_terms`]).
    pub fn replacing_terms(&self, replace: &dyn Fn(&ConstTerm) -> Option<ConstTerm>) -> GenericValue {
        match self {
            GenericValue::Type(held) => GenericValue::Type(held.replacing_terms(replace)),
            GenericValue::Const(term) => GenericValue::Const(replace(term).unwrap_or_else(|| term.clone())),
            GenericValue::Function(_) | GenericValue::Closure(_) => self.clone(),
        }
    }

    /// The argument as a model author writes it, for messages.
    pub fn name(&self, design: &Design) -> String {
        self.spell(design, TypeSpelling::Message)
    }

    /// The argument with the types in it spelled as `spelling` says.
    pub fn spell(&self, design: &Design, spelling: TypeSpelling) -> String {
        match self {
            GenericValue::Type(ty) => ty.spell_source(design, spelling),
            GenericValue::Const(term) => Length::Generic(term.clone()).name(design),
            GenericValue::Function(function) => design.declaration_data(*function).name.as_ref().map_or_else(|| "fn".to_string(), |n| n.text.clone()),
            GenericValue::Closure(_) => "closure".to_string(),
        }
    }
}

/// A const generic argument as the checker knows it: folded where it can be, else a name or an
/// expression the elaborator folds per instantiation (§3.8.3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConstTerm {
    /// An integer value.
    Value(i128),
    /// A `bool` value.
    Bool(bool),
    /// A const parameter of the enclosing generic item, by its declaration.
    Param(DeclarationId),
    /// An expression over const parameters, folded when the item is instantiated.
    Expression(BodyExpressionId),
    /// An expression over the const parameters of another generic item, with what the use of that item gives them: the length
    /// `N + 1` of a field of `Tail<N>` read from a `Tail<M>`. Folded as an expression is, over its arguments' values.
    Given(Box<GivenExpression>),
    /// A term of a placed module read through the placement: the `n` of `t: [f64; n]` in `c.t`. It has the value the params of that
    /// instance give it, in the body that places it.
    Placed(Box<PlacedTerm>),
    /// The `WIDTH` of the `Repr` of a type (§2) that reads a parameter, `T::WIDTH` or `Option::<T>::WIDTH`: the number of levels the
    /// type has once its parameters are instantiated.
    Width(Box<CheckedType>),
    /// The width of the float type of an unsuffixed float literal (§1.4.2), by its number: an inference variable of the
    /// body (§1.4.4) that the first use that fixes it settles, `64` when nothing does. `Float<_>` with this width is the type
    /// of such a literal while it is open.
    Inferred(u32),
}

impl ConstTerm {
    /// The expressions the term folds: its own, and those of the arguments it is given.
    pub fn expressions(&self) -> Vec<BodyExpressionId> {
        match self {
            ConstTerm::Expression(expression) => vec![*expression],
            ConstTerm::Given(given) => std::iter::once(given.expression()).chain(given.arguments().flat_map(|argument| match argument {
                GenericValue::Const(term) => term.expressions(),
                _ => Vec::new(),
            })).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether some value is both `self` and `other`: a term built from const parameters stands for any value, a value for
    /// itself alone.
    pub fn overlaps(&self, other: &ConstTerm) -> bool {
        let known = |term: &ConstTerm| matches!(term, ConstTerm::Value(_) | ConstTerm::Bool(_));
        !(known(self) && known(other)) || self == other
    }
}

impl CheckedType {
    /// This type with each type parameter in it replaced by the type `found` holds at the same place, where `found` has the
    /// same shape there: a parameter a call has not given yet stands for a fresh variable that takes what the argument gives
    /// (`P2<G<_>, U>` against `P2<G<f32>, f64>` is `P2<G<_>, f64>`). A part of another shape is kept as it is.
    pub fn with_open_parameters_from(&self, found: &CheckedType) -> CheckedType {
        let types = |wanted: &[GenericValue], found: &[GenericValue]| -> Vec<GenericValue> {
            wanted.iter().enumerate().map(|(index, value)| match (value, found.get(index)) {
                (GenericValue::Type(wanted), Some(GenericValue::Type(found))) => GenericValue::Type(wanted.with_open_parameters_from(found)),
                _ => value.clone(),
            }).collect()
        };
        match (self, found) {
            (CheckedType::Param(_), _) => found.clone(),
            (CheckedType::Struct(wanted), CheckedType::Struct(held)) if wanted.declaration == held.declaration => CheckedType::Struct(Nominal { declaration: wanted.declaration, arguments: types(&wanted.arguments, &held.arguments) }),
            (CheckedType::Enum(wanted), CheckedType::Enum(held)) if wanted.declaration == held.declaration => CheckedType::Enum(Nominal { declaration: wanted.declaration, arguments: types(&wanted.arguments, &held.arguments) }),
            (CheckedType::Tuple(wanted), CheckedType::Tuple(held)) if wanted.len() == held.len() => CheckedType::Tuple(wanted.iter().zip(held).map(|(wanted, held)| wanted.with_open_parameters_from(held)).collect()),
            (CheckedType::Array(wanted, length), CheckedType::Array(held, _)) => CheckedType::Array(Box::new(wanted.with_open_parameters_from(held)), length.clone()),
            _ => self.clone(),
        }
    }

    /// Whether this is an array whose length is a number or a const param where `expected` is an array whose
    /// length is an expression over the const params of another item (`Tri::<M> { c: [1.0, 2.0, 3.0] }` against `[f64; N + 1]`): the
    /// expression has the length it is written with, which an instantiation can fold, not the callee's expression, which it cannot
    /// (`Obligation::SameLength` compares the two there).
    pub fn has_a_length_the_expected_expression_hides(&self, expected: &CheckedType) -> bool {
        matches!((self, expected), (CheckedType::Array(_, found), CheckedType::Array(_, wanted @ Length::Generic(ConstTerm::Expression(_) | ConstTerm::Given(_)))) if found != wanted && !matches!(found, Length::Generic(ConstTerm::Expression(_) | ConstTerm::Given(_) | ConstTerm::Width(_))))
    }

    /// Whether this is a carrier, a node, or an array of them: what an array of carriers is made of.
    pub fn is_carrier_element(&self) -> bool {
        match self {
            CheckedType::Carrier { .. } | CheckedType::Node(_) => true,
            CheckedType::Array(element, _) => element.is_carrier_element(),
            _ => false,
        }
    }

    /// Why the first array this type holds that is past [`Length::LIMIT`] is refused (`E0104`), itself or through its
    /// elements, its items or its type arguments; `None` when each is within the limit.
    pub fn array_past_limit(&self) -> Option<String> {
        match self {
            CheckedType::Array(element, length) => length.fixed().and_then(|count| Length::past_limit(u128::from(count))).or_else(|| element.array_past_limit()),
            CheckedType::Tuple(items) => items.iter().find_map(CheckedType::array_past_limit),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => nominal.arguments.iter().find_map(|argument| match argument {
                GenericValue::Type(held) => held.array_past_limit(),
                _ => None,
            }),
            _ => None,
        }
    }

    /// Whether this is an array one of whose levels has the fixed length 0: it holds no element.
    pub fn has_fixed_zero_length(&self) -> bool {
        match self {
            CheckedType::Array(element, length) => length.fixed() == Some(0) || element.has_fixed_zero_length(),
            _ => false,
        }
    }

    /// The type an array of arrays of `T` is made of: `T`; any other type is itself.
    pub fn innermost(&self) -> &CheckedType {
        match self {
            CheckedType::Array(element, _) => element.innermost(),
            other => other,
        }
    }

    /// The number of array levels around the innermost element: 2 for `[[Bit; 4]; 2]`.
    pub fn array_levels(&self) -> usize {
        match self {
            CheckedType::Array(element, _) => 1 + element.array_levels(),
            _ => 0,
        }
    }

    /// This type with what its first `levels` array levels hold replaced by `element`: the array of drives of an array of
    /// resolved carriers.
    pub fn with_element(&self, levels: usize, element: &CheckedType) -> CheckedType {
        match self {
            CheckedType::Array(inner, length) if levels > 0 => CheckedType::Array(Box::new(inner.with_element(levels - 1, element)), length.clone()),
            _ => element.clone(),
        }
    }

    /// The type `levels` array levels inside this one (`levels` 0 is itself): the element of an array of carriers a field of
    /// an element of an array of bundles is (`tx[k].a` of the leaf `tx.a: [Bit; N]`). `None` when it has fewer levels.
    pub fn element_at(&self, levels: usize) -> Option<CheckedType> {
        let mut at = self;
        for _ in 0..levels {
            let CheckedType::Array(element, _) = at else { return None };
            at = element;
        }
        Some(at.clone())
    }

    /// The value type a read of this carrier type gives: a carrier's value, an array of carriers' array of values, a node
    /// array's itself; any other type is its own read.
    pub fn read_value(&self) -> CheckedType {
        match self {
            CheckedType::Carrier { value, .. } => (**value).clone(),
            CheckedType::Array(element, length) if matches!(**element, CheckedType::Carrier { .. }) || matches!(**element, CheckedType::Array(..)) && element.is_carrier_element() => {
                CheckedType::Array(Box::new(element.read_value()), length.clone())
            }
            other => other.clone(),
        }
    }

    /// What a parameter of this type holds when the call leaves it out: of a reference to a carrier that may be left out, the
    /// optional of the value the carrier reads (§3.2.8); of any other type, the type.
    pub(crate) fn optional_read(&self, design: &Design) -> CheckedType {
        match self.optional_payload(design) {
            Some(carrier @ CheckedType::Carrier { .. }) => Self::optional(design, carrier.read_value()).unwrap_or_else(|| self.clone()),
            _ => self.clone(),
        }
    }

    /// Whether this is `UInt<N>` or `Int<N>`.
    pub fn is_integer(&self) -> bool {
        matches!(self, CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::GenericInteger { .. } | CheckedType::OpenInteger(_))
    }

    /// Whether this is the type of an unsuffixed integer literal whose sign or width no use has fixed yet (`{integer}`,
    /// `Int<_>`, `UInt<_>`, §1.4.4).
    pub fn is_open_integer(&self) -> bool {
        matches!(self, CheckedType::OpenInteger(_) | CheckedType::GenericInteger { width: ConstTerm::Inferred(_), .. })
    }

    /// The float type of `width` bits, `None` unless `width` is 16, 32, 64 or 128.
    pub fn float(width: u32) -> Option<CheckedType> {
        match width {
            16 => Some(CheckedType::F16),
            32 => Some(CheckedType::F32),
            64 => Some(CheckedType::F64),
            128 => Some(CheckedType::F128),
            _ => None,
        }
    }

    /// The type a primitive is, read from the intrinsic struct of `std::core` a name resolved to: a sized integer or float
    /// (`u8`, `f64`, `usize`), `bool`, `str` and `Event`. `None` for a family written with its width argument (`UInt<N>`),
    /// which the lowering of its arguments gives. The one place a primitive becomes a type.
    pub fn primitive(primitive: PrimitiveType) -> Option<CheckedType> {
        match primitive {
            PrimitiveType::Bool => Some(CheckedType::Bool),
            PrimitiveType::Str => Some(CheckedType::Str),
            PrimitiveType::Event => Some(CheckedType::Event),
            PrimitiveType::Number { family, width: Some(width) } => match family {
                NumberFamily::Float => CheckedType::float(u32::from(width)),
                NumberFamily::Unsigned => Some(CheckedType::UnsignedInteger(u32::from(width))),
                NumberFamily::Signed => Some(CheckedType::Integer(u32::from(width))),
            },
            PrimitiveType::Number { width: None, .. } => None,
        }
    }

    /// The width of this float type (`f32` is 32), `None` for any other type.
    pub fn float_width(&self) -> Option<u32> {
        match self {
            CheckedType::F16 => Some(16),
            CheckedType::F32 => Some(32),
            CheckedType::F64 => Some(64),
            CheckedType::F128 => Some(128),
            _ => None,
        }
    }

    /// The width and sign of this integer type (`UInt<N>` is `(N, false)`, `Int<N>` is `(N, true)`), `None` for any other type.
    pub fn integer_shape(&self) -> Option<(u32, bool)> {
        match self {
            CheckedType::UnsignedInteger(width) => Some((*width, false)),
            CheckedType::Integer(width) => Some((*width, true)),
            _ => None,
        }
    }

    /// Whether this is an integer wider than 64 bits.
    pub fn is_wide_integer(&self) -> bool {
        self.integer_shape().is_some_and(|(width, _)| width > 64)
    }

    /// Whether this is a float of a width other than `f64` or an integer wider than 64 bits: the types the number-width evaluator folds.
    pub fn is_number_width(&self) -> bool {
        self.is_other_float() || self.is_wide_integer()
    }

    /// Whether this is a float of any width: `f64`, `f32`, `f16` or `f128`.
    pub fn is_float(&self) -> bool {
        matches!(self, CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128) || self.is_open_float()
    }

    /// Whether this is the type of an unsuffixed float literal whose width no use has fixed yet (`Float<_>`, §1.4.4).
    pub fn is_open_float(&self) -> bool {
        matches!(self, CheckedType::GenericFloat { width: ConstTerm::Inferred(_) })
    }

    /// The type of an unsuffixed float literal whose width is the inference variable `variable` (§1.4.4).
    pub fn open_float(variable: u32) -> CheckedType {
        CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) }
    }

    /// Whether this is a float of a width other than `f64`.
    pub fn is_other_float(&self) -> bool {
        matches!(self, CheckedType::F32 | CheckedType::F16 | CheckedType::F128)
    }

    /// Whether this is a float of any width or an integer type: what `as` converts among (§1.4.5).
    pub fn is_numeric(&self) -> bool {
        self.is_float() || self.is_integer()
    }

    /// Whether this is a type made of parts: a struct, an enum, a tuple or an array.
    pub fn is_composite(&self) -> bool {
        matches!(self, CheckedType::Struct(_) | CheckedType::Enum(_) | CheckedType::Tuple(_) | CheckedType::Array(..))
    }

    /// Whether this type is an integer or a float, of a width or of a width a parameter names.
    pub fn is_number_type(&self) -> bool {
        self.is_number_width_type() || matches!(self, CheckedType::GenericInteger { .. } | CheckedType::OpenInteger(_) | CheckedType::GenericFloat { .. })
    }

    /// Whether this type is an integer or a float of a width, the types an `impl` of the family (`impl Float<16>`) is written for.
    pub fn is_number_width_type(&self) -> bool {
        matches!(self, CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_))
    }

    /// Whether a value of this type can be bound, stored and passed (§1.2): a type a carrier, a
    /// node, a module or an event is not.
    pub fn is_value(&self) -> bool {
        match self {
            CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::Unit | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::GenericInteger { .. } | CheckedType::OpenInteger(_) | CheckedType::GenericFloat { .. } | CheckedType::Enum(_) | CheckedType::Struct(_) | CheckedType::Str => true,
            CheckedType::Array(inner, _) => inner.is_value(),
            CheckedType::Range { element, .. } | CheckedType::Iterator { element, .. } => element.is_value(),
            CheckedType::Tuple(items) => items.iter().all(CheckedType::is_value),
            CheckedType::Fn(..) | CheckedType::Param(_) => true,
            CheckedType::Node(_) | CheckedType::AnyNode | CheckedType::Module(_) | CheckedType::Carrier { .. } | CheckedType::Event | CheckedType::Never => false,
            // a record is passed whole to another named variadic, never bound or stored (§3.2.15)
            CheckedType::Record(_) => false,
        }
    }

    /// Whether a value of this type may be held by a field of a struct, a tuple or an array: a value, an `Event` (§13 rule 8) or a
    /// template (§8.4.1), which are elaboration values that may be stored like any other.
    pub fn may_be_held(&self) -> bool {
        match self {
            CheckedType::Event | CheckedType::Module(_) => true,
            CheckedType::Array(element, _) | CheckedType::Range { element, .. } | CheckedType::Iterator { element, .. } => element.may_be_held(),
            CheckedType::Tuple(items) => items.iter().all(CheckedType::may_be_held),
            other => other.is_value(),
        }
    }

    /// The largest magnitude an integer literal of this type may have; with `negated`, the
    /// literal is the operand of a unary `-` (`-128` is an `i8`). `None` for a type that is not
    /// an integer type.
    pub fn literal_max(&self, negated: bool) -> Option<u128> {
        match *self {
            // a literal's value is a `u128`: a type wider than 128 bits holds every literal
            CheckedType::UnsignedInteger(n) => Some(u128::MAX >> (128 - n.min(128))),
            CheckedType::Integer(n) if n > 128 => Some(u128::MAX),
            CheckedType::Integer(n) if negated => Some(1u128 << (n - 1)),
            CheckedType::Integer(n) => Some((1u128 << (n - 1)) - 1),
            _ => None,
        }
    }

    /// The number of levels of a scalar's `Repr` (§2): 0 for `()`, 1 for `bool`, `N` for `uN` and `iN`, 64
    /// for `f64`. `None` for any other type: an enum's tag is the one its declaration settles
    /// (`ExpressionTyping::settled_tag_levels`, §2 rule 5).
    pub fn levels(&self) -> Option<u32> {
        match self {
            // `()` occupies no level (§2 table)
            CheckedType::Unit => Some(0),
            CheckedType::Bool => Some(1),
            CheckedType::F64 => Some(64),
            CheckedType::F32 => Some(32),
            CheckedType::F16 => Some(16),
            CheckedType::F128 => Some(128),
            CheckedType::UnsignedInteger(n) | CheckedType::Integer(n) => Some(*n),
            _ => None,
        }
    }

    /// The type as a path is written where it is an argument: a struct or an enum bare, with its
    /// own arguments (`Pair<f64>`); any other type as [`CheckedType::name`] gives it.
    pub fn source_name(&self, design: &Design) -> String {
        self.spell_source(design, TypeSpelling::Message)
    }

    /// The type as a path is written where it is an argument, by the path of each declaration in it: `a::S` and `b::S` are two
    /// names. What the elaborator names a lowered item by.
    pub fn path_name(&self, design: &Design) -> String {
        self.spell_source(design, TypeSpelling::Path)
    }

    /// [`CheckedType::source_name`] with the declarations in the type spelled as `spelling` says.
    fn spell_source(&self, design: &Design, spelling: TypeSpelling) -> String {
        match self {
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => match spelling.declaration(design, nominal.declaration) {
                Some(name) => format!("{name}{}", nominal.arguments_spelled(design, spelling)),
                None => self.spell(design, spelling),
            },
            // a nature argument is spelled as written, `Electrical`
            CheckedType::Node(nature) => design.declaration_data(*nature).name.as_ref().map_or_else(|| self.spell(design, spelling), |n| n.text.clone()),
            other => other.spell(design, spelling),
        }
    }

    /// The name of a number of a family (`Int<N>`, `UInt<N>`, `Float<N>`) or of an open literal's type, which is named by the type
    /// it has when nothing fixes it (§1.4.2, §1.4.9): `i32` (`u32` once only its sign is fixed) and `f64`.
    fn number_family_name(&self, design: &Design) -> String {
        match self {
            CheckedType::OpenInteger(_) | CheckedType::GenericInteger { signed: true, width: ConstTerm::Inferred(_) } => "i32".to_string(),
            CheckedType::GenericInteger { signed: false, width: ConstTerm::Inferred(_) } => "u32".to_string(),
            CheckedType::GenericInteger { signed, width } => format!("{}<{}>", if *signed { "Int" } else { "UInt" }, Length::Generic(width.clone()).name(design)),
            CheckedType::GenericFloat { width: ConstTerm::Inferred(_) } => "f64".to_string(),
            CheckedType::GenericFloat { width } => format!("Float<{}>", Length::Generic(width.clone()).name(design)),
            other => other.name(design),
        }
    }

    /// The type as a model author writes it, for messages.
    pub fn name(&self, design: &Design) -> String {
        self.spell(design, TypeSpelling::Message)
    }

    /// [`CheckedType::name`] as a message quotes it: between backticks, the word that says what a name is (`struct`, `module`)
    /// left outside them, so that no quote stands inside another.
    pub fn quoted(&self, design: &Design) -> String {
        let name = self.name(design);
        match self {
            CheckedType::Struct(_) | CheckedType::Module(_) if name.ends_with('`') => name,
            _ => format!("`{}`", name.replace('`', "")),
        }
    }

    /// The type with the declarations in it spelled as `spelling` says.
    pub fn spell(&self, design: &Design, spelling: TypeSpelling) -> String {
        match self {
            CheckedType::F64 => "f64".to_string(),
            CheckedType::F32 => "f32".to_string(),
            CheckedType::F16 => "f16".to_string(),
            CheckedType::F128 => "f128".to_string(),
            CheckedType::Bool => "bool".to_string(),
            CheckedType::Unit => "()".to_string(),
            CheckedType::Node(nature) => match &design.declaration_data(*nature).name {
                Some(n) => format!("node of nature {}", n.text),
                None => "node".to_string(),
            },
            CheckedType::AnyNode => "node".to_string(),
            CheckedType::Fn(params, ret, _) => {
                let params: Vec<String> = params.iter().map(|p| p.spell(design, spelling)).collect();
                format!("fn({}) -> {}", params.join(", "), ret.spell(design, spelling))
            }
            CheckedType::UnsignedInteger(n) => format!("u{n}"),
            CheckedType::Integer(n) => format!("i{n}"),
            CheckedType::OpenInteger(_) | CheckedType::GenericInteger { .. } | CheckedType::GenericFloat { .. } => self.number_family_name(design),
            CheckedType::Enum(_) => self.spell_source(design, spelling),
            CheckedType::Tuple(items) => {
                let names: Vec<String> = items.iter().map(|t| t.spell(design, spelling)).collect();
                if items.len() == 1 { format!("({},)", names[0]) } else { format!("({})", names.join(", ")) }
            }
            CheckedType::Carrier { nature, value } => {
                let data = design.declaration_data(*nature);
                let nature = data.name.as_ref().map_or("Bit", |n| n.text.as_str());
                // A nature that takes no type argument is written bare, as its author wrote it.
                match data.generics_span {
                    Some(_) => format!("{nature}<{}>", value.spell(design, spelling)),
                    None => nature.to_string(),
                }
            }
            CheckedType::Event => "Event".to_string(),
            CheckedType::Str => "str".to_string(),
            CheckedType::Never => Self::NEVER_NAME.to_string(),
            CheckedType::Struct(nominal) => match &design.declaration_data(nominal.declaration).name {
                Some(_) => format!("struct `{}`", self.spell_source(design, spelling)),
                None => "struct".to_string(),
            },
            CheckedType::Array(element, length) => format!("[{}; {}]", element.spell(design, spelling), length.name(design)),
            CheckedType::Range { element, .. } => format!("Range<{}>", element.spell(design, spelling)),
            CheckedType::Iterator { element, .. } => format!("Iterator<{}>", element.spell(design, spelling)),
            CheckedType::Module(module) => match &design.declaration_data(module.declaration).name {
                Some(n) => format!("module `{}{}`", n.text, module.arguments_spelled(design, spelling)),
                None => "module".to_string(),
            },
            CheckedType::Param(param) => match &design.declaration_data(*param).name {
                Some(n) => n.text.clone(),
                None => "type parameter".to_string(),
            },
            CheckedType::Record(record) => record.spell(design, spelling),
        }
    }
}
