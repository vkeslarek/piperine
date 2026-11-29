//! The types of the supported subset, as data.

use crate::pom::{BuiltinId, BuiltinRole, DeclarationId, Design, BodyExpressionId};

/// A type of the subset. There is no inference variable: what is outside the subset is refused by
/// the checker, never given a `Ty`. The one open type is [`Ty::Param`], a generic parameter of the
/// item being checked: a generic body is checked once at its definition with each parameter
/// opaque, so it may use only what the parameter's bounds give (Q1 (c), part I §3 rule 9). `Ty`
/// is ordered so that an instantiation, a list of types and values, can key a map.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ty {
    F64,
    /// `f32` (`Float<32>`): IEEE 754 binary32.
    F32,
    /// `f16` (`Float<16>`): IEEE 754 binary16.
    F16,
    /// `f128` (`Float<128>`): IEEE 754 binary128.
    F128,
    Bool,
    /// `()`.
    Unit,
    /// A node of the conservative nature declared by this `Nature` declaration.
    Node(DeclarationId),
    /// `gnd`: a node of any nature.
    AnyNode,
    /// `fn(A, B) -> R`.
    Fn(Vec<Ty>, Box<Ty>),
    /// A module, by its declaration and the generic arguments its template names (§8.4.3): `G<2>` is
    /// `Module(Nominal { decl: G, arguments: [2] })`; a module that is not generic has none.
    Module(Nominal),
    /// `UInt<N>` (`uN`), `N` in 1..=2^32 - 1.
    UInt(u32),
    /// `Int<N>` (`iN`), `N` in 1..=2^32 - 1.
    Int(u32),
    /// `UInt<N>` or `Int<N>` whose width names const parameters of the generic item being checked (`UInt<N>` in
    /// `impl<const N: usize> Logic<N>`): an integer of a width the instantiation gives. Substitution turns it into
    /// `UInt(n)` or `Int(n)` once the width is a number.
    GenericInteger { signed: bool, width: ConstTerm },
    /// `Float<N>` whose width names a const parameter of the generic item being checked (`Float<N>` in
    /// `impl<const N: usize> Float<N>`): a float of the width the instantiation gives, one of 16, 32, 64 and 128.
    /// Substitution turns it into `F16`, `F32`, `F64` or `F128` once the width is one of those numbers.
    GenericFloat { width: ConstTerm },
    /// An enum of unit variants deriving `Repr`, by its declaration.
    Enum(Nominal),
    /// `Option<T>`.
    Option(Box<Ty>),
    /// `(A, B, ..)` (§1.2.4), and `(A,)` of one field.
    Tuple(Vec<Ty>),
    /// A discrete carrier of the nature `Bit<value>` (a `signal` or a port). Reading one gives
    /// its `value`; the carrier type itself is what a declaration has.
    Carrier { nature: DeclarationId, value: Box<Ty> },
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
    Array(Box<Ty>, Length),
    /// The value of `a..b`, `a..=b`, `a..`, `..b` or `..=b` over one integer or float type (§1.5.11,
    /// H.6). It cannot be written. `iterable` is true for an integer range with both bounds: only
    /// that range is an iterator (H.6 rule 3).
    Range { element: Box<Ty>, iterable: bool },
    /// The iterator of `iter()`, a range or an adaptor (H.7). It cannot be written. `reversible`
    /// is true when `rev` applies (H.7 rule 3): `iter()` of an array, an integer range, and the
    /// `map`, `enumerate`, `zip` and `rev` of those.
    Iterator { element: Box<Ty>, reversible: bool },
    /// A type or nature parameter of the generic item being checked (`T` of `fn f<T: Repr>`),
    /// by its declaration: opaque, it offers what its bounds give and nothing else.
    Param(DeclarationId),
    /// The anonymous record type the fields of one call form (§3.2.13): what the named variadic's type parameter is at
    /// that call. It cannot be written.
    Record(RecordType),
}

/// The anonymous record type of the fields of one call (§3.2.13): the fields in the order written, then, for a call that
/// forwards a named variadic of the function it stands in (`..fields`, §3.2.15), that variadic's type parameter, whose
/// fields an instantiation appends.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordType {
    /// The fields written at the call, each with the type of its value.
    pub fields: Vec<RecordField>,
    /// The type parameter of the named variadic the call forwards, `None` for a call that forwards none.
    pub forward: Option<DeclarationId>,
}

/// One field of an anonymous record type: its name and the type of its value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordField {
    /// The field's name, as written (`level` of `level: 1`).
    pub name: String,
    /// The type of the field's value.
    pub value_type: Ty,
}

impl RecordType {
    /// The record as a model author would read it, for messages: `{ level: i32, msg: str, ..F }`.
    pub fn name(&self, design: &Design) -> String {
        let mut parts: Vec<String> = self.fields.iter().map(|field| format!("{}: {}", field.name, field.value_type.name(design))).collect();
        if let Some(given) = self.forward {
            parts.push(format!("..{}", Ty::Param(given).name(design)));
        }
        format!("{{ {} }}", parts.join(", "))
    }
}

/// A struct or an enum by its declaration and the generic arguments it is written with: `Pair<f64>`
/// is `Nominal { decl: Pair, arguments: [f64] }`. The arguments of a type that is not generic are
/// empty, and two uses are one type exactly when their `Nominal`s are equal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Nominal {
    /// The declaration of the struct or enum.
    pub decl: DeclarationId,
    /// The arguments for its generic parameters, in order; one for each parameter once the type
    /// is written out in full.
    pub arguments: Vec<GenericValue>,
}

impl Nominal {
    /// The generic arguments as written, `<f64, 4>`, or nothing for a type that has none.
    pub fn arguments_name(&self, design: &Design) -> String {
        if self.arguments.is_empty() {
            return String::new();
        }
        let names: Vec<String> = self.arguments.iter().map(|argument| argument.name(design)).collect();
        format!("<{}>", names.join(", "))
    }

    /// The type `decl` names with no generic argument.
    pub fn plain(decl: DeclarationId) -> Nominal {
        Nominal { decl, arguments: Vec::new() }
    }
}

impl Ty {
    /// Whether a value of this type may stand where `expected` is wanted: equal types, where an array
    /// length built from const parameters agrees with any other length until the item is instantiated
    /// ([`Length::fits`]); the arguments of a generic type are compared the same way.
    pub fn fits(&self, expected: &Ty) -> bool {
        match (self, expected) {
            (Ty::Array(found, found_length), Ty::Array(wanted, wanted_length)) => found.fits(wanted) && found_length.fits(wanted_length),
            (Ty::Option(found), Ty::Option(wanted)) => found.fits(wanted),
            // `gnd` is a node of every continuous nature (§6 rule 1): it stands where a node of a nature is wanted, and one such
            // node where any node is (the arms of a node chosen at elaboration, §1.4.7)
            (Ty::AnyNode, Ty::Node(_)) | (Ty::Node(_), Ty::AnyNode) => true,
            (Ty::GenericInteger { signed: found, width: found_width }, Ty::GenericInteger { signed: wanted, width: wanted_width }) => found == wanted && Length::Generic(found_width.clone()).fits(&Length::Generic(wanted_width.clone())),
            (Ty::GenericInteger { signed, .. }, Ty::UInt(_)) | (Ty::UInt(_), Ty::GenericInteger { signed, .. }) if !signed => true,
            (Ty::GenericInteger { signed, .. }, Ty::Int(_)) | (Ty::Int(_), Ty::GenericInteger { signed, .. }) if *signed => true,
            (Ty::GenericFloat { width: found }, Ty::GenericFloat { width: wanted }) => Length::Generic(found.clone()).fits(&Length::Generic(wanted.clone())),
            // a width an instantiation has not given yet agrees with every float; a number that is no float width with none
            (Ty::GenericFloat { width }, other) | (other, Ty::GenericFloat { width }) if !matches!(width, ConstTerm::Value(_)) => other.is_float(),
            (Ty::Tuple(found), Ty::Tuple(wanted)) => found.len() == wanted.len() && found.iter().zip(wanted).all(|(found, wanted)| found.fits(wanted)),
            (Ty::Fn(found, found_result), Ty::Fn(wanted, wanted_result)) => found.len() == wanted.len() && found.iter().zip(wanted).all(|(found, wanted)| found.fits(wanted)) && found_result.fits(wanted_result),
            (Ty::Struct(found), Ty::Struct(wanted)) | (Ty::Enum(found), Ty::Enum(wanted)) | (Ty::Module(found), Ty::Module(wanted)) => {
                found.decl == wanted.decl
                    && found.arguments.len() == wanted.arguments.len()
                    && found.arguments.iter().zip(&wanted.arguments).all(|pair| match pair {
                        (GenericValue::Type(found), GenericValue::Type(wanted)) => found.fits(wanted),
                        (found, wanted) => found == wanted,
                    })
            }
            _ => self == expected,
        }
    }

    /// Whether a value of this type is a receiver of a method whose `self` has the type `own`: [`Ty::fits`], except that a
    /// range or an iterator is the receiver of the methods of its type whatever its iterability or its reversibility, the
    /// two flags the contracts of those methods read (H.6 rule 3, H.7 rule 3).
    pub fn is_receiver_of(&self, own: &Ty) -> bool {
        match (self, own) {
            (Ty::Range { element: found, .. }, Ty::Range { element: wanted, .. }) | (Ty::Iterator { element: found, .. }, Ty::Iterator { element: wanted, .. }) => found.fits(wanted),
            _ => self.fits(own),
        }
    }

    /// The iterator an integer range with both bounds is (H.6 rule 3), reversible (H.7 rule 3); `None` for any other type.
    pub fn range_iterator(&self) -> Option<Ty> {
        match self {
            Ty::Range { element, iterable: true } => Some(Ty::Iterator { element: element.clone(), reversible: true }),
            _ => None,
        }
    }

    /// The pairs of lengths [`Ty::fits`] accepted without deciding them: where `self` and `expected`
    /// have arrays whose lengths are not the same number and not the same parameter, because one is
    /// built from const parameters. The instantiation compares each pair by value.
    pub fn deferred_lengths(&self, expected: &Ty) -> Vec<(Length, Length)> {
        match (self, expected) {
            (Ty::Array(found, found_length), Ty::Array(wanted, wanted_length)) => {
                let mut pairs = found.deferred_lengths(wanted);
                if found_length != wanted_length {
                    pairs.push((found_length.clone(), wanted_length.clone()));
                }
                pairs
            }
            (Ty::Option(found), Ty::Option(wanted)) => found.deferred_lengths(wanted),
            (Ty::Tuple(found), Ty::Tuple(wanted)) => found.iter().zip(wanted).flat_map(|(found, wanted)| found.deferred_lengths(wanted)).collect(),
            _ => Vec::new(),
        }
    }

    /// Every instance of a generic struct or enum the type holds, each with all its arguments given (no parameter in
    /// them), an instance's own arguments before it: what the elaborator gives an arena entry (GN-06).
    pub fn generic_instances(&self, out: &mut Vec<Nominal>) {
        match self {
            Ty::Struct(nominal) | Ty::Enum(nominal) => {
                nominal.arguments.iter().for_each(|argument| {
                    if let GenericValue::Type(ty) = argument {
                        ty.generic_instances(out);
                    }
                });
                if !nominal.arguments.is_empty() && !self.has_param() && !out.contains(nominal) {
                    out.push(nominal.clone());
                }
            }
            Ty::Option(inner) | Ty::Array(inner, _) => inner.generic_instances(out),
            Ty::Tuple(items) => items.iter().for_each(|item| item.generic_instances(out)),
            Ty::Fn(params, ret) => {
                params.iter().for_each(|param| param.generic_instances(out));
                ret.generic_instances(out);
            }
            _ => {}
        }
    }

    /// Whether a type parameter is mentioned anywhere in the type, an argument and a length included.
    pub fn has_param(&self) -> bool {
        match self {
            Ty::Param(_) | Ty::GenericInteger { .. } | Ty::GenericFloat { .. } => true,
            Ty::Fn(params, ret) => params.iter().any(Ty::has_param) || ret.has_param(),
            Ty::Option(inner) | Ty::Range { element: inner, .. } | Ty::Iterator { element: inner, .. } | Ty::Carrier { value: inner, .. } => inner.has_param(),
            Ty::Tuple(items) => items.iter().any(Ty::has_param),
            Ty::Record(record) => record.forward.is_some() || record.fields.iter().any(|field| field.value_type.has_param()),
            Ty::Array(element, length) => element.has_param() || matches!(length, Length::Generic(_)),
            Ty::Struct(nominal) | Ty::Enum(nominal) | Ty::Module(nominal) => nominal.arguments.iter().any(|argument| match argument {
                GenericValue::Type(ty) => ty.has_param(),
                GenericValue::Const(ConstTerm::Param(_) | ConstTerm::Width(_) | ConstTerm::Expr(_)) => true,
                _ => false,
            }),
            _ => false,
        }
    }

    /// The module `decl` with no generic argument: a module that is not generic, or one whose arguments are not named here.
    pub fn module(decl: DeclarationId) -> Ty {
        Ty::Module(Nominal::plain(decl))
    }

    /// The struct `decl`, not generic.
    pub fn structure(decl: DeclarationId) -> Ty {
        Ty::Struct(Nominal::plain(decl))
    }

    /// The enum `decl`, not generic.
    pub fn enumeration(decl: DeclarationId) -> Ty {
        Ty::Enum(Nominal::plain(decl))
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
    /// Whether a value of length `self` may stand where one of length `expected` is wanted. Two
    /// numbers agree when equal and a parameter with itself; every other pair involves a length
    /// built from const parameters, which is compared by value when the item is instantiated
    /// (Q1 (c), §3.8.9), so the definition accepts it.
    pub fn fits(&self, expected: &Length) -> bool {
        match (self, expected) {
            (Length::Fixed(found), Length::Fixed(wanted)) => found == wanted,
            (Length::Generic(ConstTerm::Param(found)), Length::Generic(ConstTerm::Param(wanted))) => found == wanted,
            _ => true,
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
            Length::Generic(ConstTerm::Expr(_)) => "{..}".to_string(),
            Length::Generic(ConstTerm::Width(param)) => format!("{}::WIDTH", design.declaration_data(*param).name.as_ref().map_or("T", |n| n.text.as_str())),
        }
    }
}

impl Ty {
    /// Whether the methods of the type are a closed set (Appendix H rule 1): a name no `impl` of `std` gives such a type is
    /// `E0161`, and on any other type the subset has not closed yet it is `P0001`.
    pub fn has_closed_methods(&self) -> bool {
        matches!(self, Ty::F64 | Ty::F32 | Ty::F16 | Ty::F128 | Ty::GenericFloat { .. } | Ty::UInt(_) | Ty::Int(_) | Ty::GenericInteger { .. } | Ty::Bool | Ty::Option(_) | Ty::Array(..) | Ty::Range { .. } | Ty::Iterator { .. })
    }

    /// The array of `length` elements of `element`.
    pub fn array(element: Ty, length: u64) -> Ty {
        Ty::Array(Box::new(element), Length::Fixed(length))
    }
}

/// What a generic parameter is given at a use or an instantiation (§3.8): a type for a type or
/// nature parameter, a const for a const parameter, a function name or a closure for a parameter
/// bounded by `Fn(A) -> R`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum GenericValue {
    /// A type, or a nature as the type of a node.
    Type(Ty),
    /// A value of a const parameter.
    Const(ConstTerm),
    /// A function named for an `Fn` bound.
    Function(DeclarationId),
    /// A closure written for an `Fn` bound, by its expression; every closure is its own type.
    Closure(BodyExpressionId),
}

impl GenericValue {
    /// The argument as a model author writes it, for messages.
    pub fn name(&self, design: &Design) -> String {
        match self {
            GenericValue::Type(ty) => ty.source_name(design),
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
    Expr(BodyExpressionId),
    /// `T::WIDTH` of a type parameter bound by `Repr` (§2): the number of levels of whatever `T` is
    /// instantiated with.
    Width(DeclarationId),
}

impl Ty {
    /// Whether this is a carrier, a node, or an array of them: what an array of carriers is made of (CV-23).
    pub fn is_carrier_element(&self) -> bool {
        match self {
            Ty::Carrier { .. } | Ty::Node(_) => true,
            Ty::Array(element, _) => element.is_carrier_element(),
            _ => false,
        }
    }

    /// Whether this is an array one of whose levels has the fixed length 0: it holds no element.
    pub fn has_fixed_zero_length(&self) -> bool {
        match self {
            Ty::Array(element, length) => length.fixed() == Some(0) || element.has_fixed_zero_length(),
            _ => false,
        }
    }

    /// The type an array of arrays of `T` is made of: `T`; any other type is itself.
    pub fn innermost(&self) -> &Ty {
        match self {
            Ty::Array(element, _) => element.innermost(),
            other => other,
        }
    }

    /// The type `levels` array levels inside this one (`levels` 0 is itself): the element of an array of carriers a field of
    /// an element of an array of bundles is (`tx[k].a` of the leaf `tx.a: [Bit; N]`). `None` when it has fewer levels.
    pub fn element_at(&self, levels: usize) -> Option<Ty> {
        let mut at = self;
        for _ in 0..levels {
            let Ty::Array(element, _) = at else { return None };
            at = element;
        }
        Some(at.clone())
    }

    /// The value type a read of this carrier type gives: a carrier's value, an array of carriers' array of values, a node
    /// array's itself; any other type is its own read.
    pub fn read_value(&self) -> Ty {
        match self {
            Ty::Carrier { value, .. } => (**value).clone(),
            Ty::Array(element, length) if matches!(**element, Ty::Carrier { .. }) || matches!(**element, Ty::Array(..)) && element.is_carrier_element() => {
                Ty::Array(Box::new(element.read_value()), length.clone())
            }
            other => other.clone(),
        }
    }

    /// Whether this is `UInt<N>` or `Int<N>`.
    pub fn is_integer(&self) -> bool {
        matches!(self, Ty::UInt(_) | Ty::Int(_) | Ty::GenericInteger { .. })
    }

    /// The float type of `width` bits, `None` unless `width` is 16, 32, 64 or 128.
    pub fn float(width: u32) -> Option<Ty> {
        match width {
            16 => Some(Ty::F16),
            32 => Some(Ty::F32),
            64 => Some(Ty::F64),
            128 => Some(Ty::F128),
            _ => None,
        }
    }

    /// The type a primitive entry of the built-in table is, by its row's role (not its spelling): a sized integer or float,
    /// `bool`, `str`, `usize`, `isize` and `Event`. `None` for the families written with their width (`UInt<N>`), the bounds,
    /// `gnd` and the carrier methods. The one place the primitive rows become types.
    pub fn primitive(id: BuiltinId) -> Option<Ty> {
        match (id.role(), id.width()) {
            (BuiltinRole::SizedFloat, Some(width)) => Ty::float(u32::from(width)),
            (BuiltinRole::SizedUnsigned, Some(width)) => Some(Ty::UInt(u32::from(width))),
            (BuiltinRole::SizedSigned, Some(width)) => Some(Ty::Int(u32::from(width))),
            (BuiltinRole::Bool, _) => Some(Ty::Bool),
            (BuiltinRole::Str, _) => Some(Ty::Str),
            (BuiltinRole::Usize, _) => Some(Ty::UInt(64)),
            (BuiltinRole::Isize, _) => Some(Ty::Int(64)),
            (BuiltinRole::Event, _) => Some(Ty::Event),
            _ => None,
        }
    }

    /// The width of this float type (`f32` is 32), `None` for any other type.
    pub fn float_width(&self) -> Option<u32> {
        match self {
            Ty::F16 => Some(16),
            Ty::F32 => Some(32),
            Ty::F64 => Some(64),
            Ty::F128 => Some(128),
            _ => None,
        }
    }

    /// The width and sign of this integer type (`UInt<N>` is `(N, false)`, `Int<N>` is `(N, true)`), `None` for any other type.
    pub fn integer_shape(&self) -> Option<(u32, bool)> {
        match self {
            Ty::UInt(width) => Some((*width, false)),
            Ty::Int(width) => Some((*width, true)),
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
        matches!(self, Ty::F64 | Ty::F32 | Ty::F16 | Ty::F128)
    }

    /// Whether this is a float of a width other than `f64`.
    pub fn is_other_float(&self) -> bool {
        matches!(self, Ty::F32 | Ty::F16 | Ty::F128)
    }

    /// Whether this is a float of any width or an integer type: what `as` converts among (§1.4.5).
    pub fn is_numeric(&self) -> bool {
        self.is_float() || self.is_integer()
    }

    /// Whether this is a type made of parts: a struct, an enum, a tuple, an array or an `Option`.
    pub fn is_composite(&self) -> bool {
        matches!(self, Ty::Struct(_) | Ty::Enum(_) | Ty::Tuple(_) | Ty::Array(..) | Ty::Option(_))
    }

    /// Whether a value of this type can be bound, stored and passed (§1.2): a type a carrier, a
    /// node, a module or an event is not.
    pub fn is_value(&self) -> bool {
        match self {
            Ty::F64 | Ty::F32 | Ty::F16 | Ty::F128 | Ty::Bool | Ty::Unit | Ty::UInt(_) | Ty::Int(_) | Ty::GenericInteger { .. } | Ty::GenericFloat { .. } | Ty::Enum(_) | Ty::Struct(_) | Ty::Str => true,
            Ty::Option(inner) | Ty::Array(inner, _) => inner.is_value(),
            Ty::Range { element, .. } | Ty::Iterator { element, .. } => element.is_value(),
            Ty::Tuple(items) => items.iter().all(Ty::is_value),
            Ty::Fn(..) | Ty::Param(_) => true,
            Ty::Node(_) | Ty::AnyNode | Ty::Module(_) | Ty::Carrier { .. } | Ty::Event | Ty::Never => false,
            // a record is passed whole to another named variadic, never bound or stored (§3.2.15)
            Ty::Record(_) => false,
        }
    }

    /// The largest magnitude an integer literal of this type may have; with `negated`, the
    /// literal is the operand of a unary `-` (`-128` is an `i8`). `None` for a type that is not
    /// an integer type.
    pub fn literal_max(&self, negated: bool) -> Option<u128> {
        match *self {
            // a literal's value is a `u128`: a type wider than 128 bits holds every literal
            Ty::UInt(n) => Some(u128::MAX >> (128 - n.min(128))),
            Ty::Int(n) if n > 128 => Some(u128::MAX),
            Ty::Int(n) if negated => Some(1u128 << (n - 1)),
            Ty::Int(n) => Some((1u128 << (n - 1)) - 1),
            _ => None,
        }
    }

    /// The number of levels of the type's `Repr` (§2): 1 for `bool`, `N` for `uN` and `iN`, 64
    /// for `f64`, the tag width `ceil(log2(V))` for an enum of `V` unit variants (§2 rule 5).
    /// `None` for a type without `Repr`.
    pub fn levels(&self, design: &Design) -> Option<u32> {
        match self {
            Ty::Bool => Some(1),
            Ty::F64 => Some(64),
            Ty::F32 => Some(32),
            Ty::F16 => Some(16),
            Ty::F128 => Some(128),
            Ty::UInt(n) | Ty::Int(n) => Some(*n),
            Ty::Enum(Nominal { decl, .. }) => {
                let variants = design.declaration_data(*decl).children.iter().filter(|c| matches!(design.declaration_data(**c).kind, crate::pom::DeclarationKind::Variant(_))).count();
                Some(usize::BITS - variants.saturating_sub(1).leading_zeros())
            }
            _ => None,
        }
    }

    /// The type as a path is written where it is an argument: a struct or an enum bare, with its
    /// own arguments (`Pair<f64>`); any other type as [`Ty::name`] gives it.
    pub fn source_name(&self, design: &Design) -> String {
        match self {
            Ty::Struct(nominal) | Ty::Enum(nominal) => match &design.declaration_data(nominal.decl).name {
                Some(n) => format!("{}{}", n.text, nominal.arguments_name(design)),
                None => self.name(design),
            },
            // a nature argument is spelled as written, `Electrical`
            Ty::Node(nature) => design.declaration_data(*nature).name.as_ref().map_or_else(|| self.name(design), |n| n.text.clone()),
            other => other.name(design),
        }
    }

    /// The type as a model author writes it, for messages.
    pub fn name(&self, design: &Design) -> String {
        match self {
            Ty::F64 => "f64".to_string(),
            Ty::F32 => "f32".to_string(),
            Ty::F16 => "f16".to_string(),
            Ty::F128 => "f128".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Unit => "()".to_string(),
            Ty::Node(nature) => match &design.declaration_data(*nature).name {
                Some(n) => format!("node of nature {}", n.text),
                None => "node".to_string(),
            },
            Ty::AnyNode => "node".to_string(),
            Ty::Fn(params, ret) => {
                let params: Vec<String> = params.iter().map(|p| p.name(design)).collect();
                format!("fn({}) -> {}", params.join(", "), ret.name(design))
            }
            Ty::UInt(n) => format!("u{n}"),
            Ty::Int(n) => format!("i{n}"),
            Ty::GenericInteger { signed, width } => format!("{}<{}>", if *signed { "Int" } else { "UInt" }, Length::Generic(width.clone()).name(design)),
            Ty::GenericFloat { width } => format!("Float<{}>", Length::Generic(width.clone()).name(design)),
            Ty::Enum(_) => self.source_name(design),
            Ty::Option(inner) => format!("Option<{}>", inner.name(design)),
            Ty::Tuple(items) => {
                let names: Vec<String> = items.iter().map(|t| t.name(design)).collect();
                if items.len() == 1 { format!("({},)", names[0]) } else { format!("({})", names.join(", ")) }
            }
            Ty::Carrier { nature, value } => {
                let data = design.declaration_data(*nature);
                let nature = data.name.as_ref().map_or("Bit", |n| n.text.as_str());
                // A nature that takes no type argument is written bare, as its author wrote it.
                match data.generics_span {
                    Some(_) => format!("{nature}<{}>", value.name(design)),
                    None => nature.to_string(),
                }
            }
            Ty::Event => "Event".to_string(),
            Ty::Str => "str".to_string(),
            Ty::Never => "!".to_string(),
            Ty::Struct(nominal) => match &design.declaration_data(nominal.decl).name {
                Some(_) => format!("struct `{}`", self.source_name(design)),
                None => "struct".to_string(),
            },
            Ty::Array(element, length) => format!("[{}; {}]", element.name(design), length.name(design)),
            Ty::Range { element, .. } => format!("Range<{}>", element.name(design)),
            Ty::Iterator { element, .. } => format!("Iterator<{}>", element.name(design)),
            Ty::Module(module) => match &design.declaration_data(module.decl).name {
                Some(n) => format!("module `{}{}`", n.text, module.arguments_name(design)),
                None => "module".to_string(),
            },
            Ty::Param(param) => match &design.declaration_data(*param).name {
                Some(n) => n.text.clone(),
                None => "type parameter".to_string(),
            },
            Ty::Record(record) => record.name(design),
        }
    }
}
