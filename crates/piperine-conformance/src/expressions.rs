//! Typed value expressions drawn from a fixed seed, and the model that computes each one twice.
//!
//! A `DrawRule` is one operator, conversion, method or form of control: what it takes, what it gives and how it is written. A type is chosen first, then a
//! rule that gives it, then the operands of that rule, down to the operands of the set. The model writes each expression once over constants, folded at
//! elaboration, and once over signals that hold the same values, computed in a reaction; both are committed, and the test compares their bytes.
//!
//! Every expression is a legal program that does not panic, by how the rules are written: a divisor has its lowest bit set, an index is taken modulo the
//! length, a bound of `clamp` is ordered, a shift by a signed amount is masked. The leaves are operands, never literals: Appendix C.2.4 lets a
//! method of a literal differ in its last bit, and it lets `powi`, which has no rule here.
//!
//! What this sees is a difference between the front end's evaluation and the generated code. An error both make is not seen.

use std::collections::BTreeSet;

/// A type an expression may have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrawnType {
    /// `bool`.
    Boolean,
    /// An unsigned integer of this width.
    Unsigned(u32),
    /// A signed integer of this width.
    Signed(u32),
    /// A float of this width.
    Float(u32),
    /// An `Option` of the type.
    Optional(Box<DrawnType>),
    /// A tuple of the type and a `bool`.
    Tuple(Box<DrawnType>),
    /// An array of the type, of this length.
    Array(Box<DrawnType>, usize),
    /// The struct `Held<T>` of the model.
    Held(Box<DrawnType>),
    /// The enum `Choice<T>` of the model.
    Choice(Box<DrawnType>),
    /// The enum `Mode` of the model, which has no field.
    Mode,
}

impl DrawnType {
    /// The types the operands of a set have.
    const SCALARS: [DrawnType; 24] = [
        DrawnType::Boolean, DrawnType::Unsigned(1), DrawnType::Unsigned(3), DrawnType::Unsigned(8), DrawnType::Unsigned(16), DrawnType::Unsigned(32),
        DrawnType::Unsigned(64), DrawnType::Unsigned(65), DrawnType::Unsigned(128), DrawnType::Unsigned(200), DrawnType::Unsigned(256), DrawnType::Signed(2),
        DrawnType::Signed(8), DrawnType::Signed(16), DrawnType::Signed(32), DrawnType::Signed(64), DrawnType::Signed(77), DrawnType::Signed(128),
        DrawnType::Signed(129), DrawnType::Signed(256), DrawnType::Float(16), DrawnType::Float(32), DrawnType::Float(64), DrawnType::Float(128),
    ];

    /// The type as a model writes it.
    pub fn text(&self) -> String {
        match self {
            DrawnType::Boolean => "bool".to_string(),
            DrawnType::Unsigned(width) if *width <= 128 => format!("u{width}"),
            DrawnType::Unsigned(width) => format!("UInt<{width}>"),
            DrawnType::Signed(width) if *width <= 128 => format!("i{width}"),
            DrawnType::Signed(width) => format!("Int<{width}>"),
            DrawnType::Float(width) => format!("f{width}"),
            DrawnType::Optional(part) => format!("Option<{}>", part.text()),
            DrawnType::Tuple(part) => format!("({}, bool)", part.text()),
            DrawnType::Array(part, length) => format!("[{}; {length}]", part.text()),
            DrawnType::Held(part) => format!("Held<{}>", part.text()),
            DrawnType::Choice(part) => format!("Choice<{}>", part.text()),
            DrawnType::Mode => "Mode".to_string(),
        }
    }

    /// Whether the type is one of those the operands have.
    fn is_scalar(&self) -> bool {
        DrawnType::SCALARS.contains(self)
    }

    /// The type this one is made from, itself for a type with no part.
    fn part(&self) -> &DrawnType {
        match self {
            DrawnType::Optional(part) | DrawnType::Tuple(part) | DrawnType::Array(part, _) | DrawnType::Held(part) | DrawnType::Choice(part) => part,
            _ => self,
        }
    }
}

/// The types the subject of a rule may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DrawFamily {
    /// Every integer type.
    Integer,
    /// The signed integer types.
    Signed,
    /// The float types.
    Float,
    /// The integers and the floats.
    Number,
    /// `bool`.
    Boolean,
    /// What `<` compares: a number, and an `Option` or an array of one.
    Ordered,
    /// Every type.
    Carried,
}

impl DrawFamily {
    /// Whether the family has the type.
    fn holds(self, of_type: &DrawnType) -> bool {
        let integer = matches!(of_type, DrawnType::Unsigned(_) | DrawnType::Signed(_));
        let float = matches!(of_type, DrawnType::Float(_));
        match self {
            DrawFamily::Integer => integer,
            DrawFamily::Signed => matches!(of_type, DrawnType::Signed(_)),
            DrawFamily::Float => float,
            DrawFamily::Number => integer || float,
            DrawFamily::Boolean => *of_type == DrawnType::Boolean,
            DrawFamily::Ordered => DrawFamily::Number.holds(of_type) || (matches!(of_type, DrawnType::Optional(_) | DrawnType::Array(_, _)) && DrawFamily::Number.holds(of_type.part())),
            DrawFamily::Carried => true,
        }
    }
}

/// A type written from the subject `S` of a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TypeSlot {
    /// `S`.
    Subject,
    /// `bool`.
    Boolean,
    /// `u8`.
    Byte,
    /// `i8`.
    SignedByte,
    /// `u32`, the type of a count of bits.
    Count,
    /// `usize`.
    Length,
    /// The unsigned type of the width of `S`.
    Magnitude,
    /// `Option<S>`.
    Optional,
    /// `Option<bool>`.
    OptionalBoolean,
    /// `(S, bool)`.
    Tuple,
    /// `[S; 3]`.
    Array,
    /// `[S; 2]`.
    ShortArray,
    /// `Held<S>`.
    Held,
    /// `Choice<S>`.
    Choice,
    /// `Mode`.
    Mode,
    /// An integer type that is not `S`, drawn anew.
    OtherInteger,
    /// A float type that is not `S`, drawn anew.
    OtherFloat,
}

/// One form of the value language: an operator, a conversion, a method, a form of control.
#[derive(Clone, Copy, Debug)]
pub struct DrawRule {
    /// The word the specification has for it.
    word: &'static str,
    /// What `S` may be.
    family: DrawFamily,
    /// The type of the result.
    gives: TypeSlot,
    /// The types of the operands.
    takes: &'static [TypeSlot],
    /// The text; `{0}` is the first operand and `{t}` the type `S`.
    written: &'static str,
}

impl DrawRule {
    /// A rule.
    const fn new(word: &'static str, family: DrawFamily, gives: TypeSlot, takes: &'static [TypeSlot], written: &'static str) -> DrawRule {
        DrawRule { word, family, gives, takes, written }
    }

    /// The type `slot` stands for over the subject; a slot that is drawn anew has none.
    fn type_of(slot: TypeSlot, subject: &DrawnType) -> Option<DrawnType> {
        let part = || Box::new(subject.clone());
        Some(match slot {
            TypeSlot::Subject => subject.clone(),
            TypeSlot::Boolean => DrawnType::Boolean,
            TypeSlot::Byte => DrawnType::Unsigned(8),
            TypeSlot::SignedByte => DrawnType::Signed(8),
            TypeSlot::Count => DrawnType::Unsigned(32),
            TypeSlot::Length => DrawnType::Unsigned(64),
            TypeSlot::Magnitude => match subject {
                DrawnType::Signed(width) => DrawnType::Unsigned(*width),
                _ => subject.clone(),
            },
            TypeSlot::Optional => DrawnType::Optional(part()),
            TypeSlot::OptionalBoolean => DrawnType::Optional(Box::new(DrawnType::Boolean)),
            TypeSlot::Tuple => DrawnType::Tuple(part()),
            TypeSlot::Array => DrawnType::Array(part(), 3),
            TypeSlot::ShortArray => DrawnType::Array(part(), 2),
            TypeSlot::Held => DrawnType::Held(part()),
            TypeSlot::Choice => DrawnType::Choice(part()),
            TypeSlot::Mode => DrawnType::Mode,
            TypeSlot::OtherInteger | TypeSlot::OtherFloat => return None,
        })
    }

    /// The forms that make a value with parts from its parts; the first that gives a type makes a value of it from operands alone.
    const CONSTRUCTORS: [DrawRule; 9] = {
        use DrawFamily::*;
        use TypeSlot::*;
        [
            DrawRule::new("Some", Carried, Optional, &[TypeSlot::Boolean, Subject], "if {0} { Some({1}) } else { None }"),
            DrawRule::new("tuple", Carried, Tuple, &[Subject, TypeSlot::Boolean], "({0}, {1})"),
            DrawRule::new("array", Carried, Array, &[Subject, Subject, Subject], "[{0}, {1}, {2}]"),
            DrawRule::new("array", Carried, ShortArray, &[Subject, Subject], "[{0}, {1}]"),
            DrawRule::new("struct", Carried, Held, &[Subject], "Held { value: {0}, spare: 3 }"),
            DrawRule::new("enum", Carried, Choice, &[TypeSlot::Boolean, Subject, Subject], "if {0} { Choice::One({1}) } else { Choice::Two { first: {2}, second: true } }"),
            DrawRule::new("enum", DrawFamily::Boolean, Mode, &[Subject], "if {0} { Mode::Slow } else { Mode::Fast }"),
            DrawRule::new("array", Carried, Array, &[Subject], "[{0}; 3]"),
            DrawRule::new("enum", Carried, Choice, &[TypeSlot::Boolean, Subject], "if {0} { Choice::Two { first: {1}, second: false } } else { Choice::Idle }"),
        ]
    };

    /// The operators of Part I §1.5, by the words of its table.
    const OPERATORS: [DrawRule; 48] = {
        use DrawFamily::*;
        use TypeSlot::*;
        [
            DrawRule::new("+", Number, Subject, &[Subject, Subject], "{0} + {1}"),
            DrawRule::new("-", Number, Subject, &[Subject, Subject], "{0} - {1}"),
            DrawRule::new("*", Number, Subject, &[Subject, Subject], "{0} * {1}"),
            DrawRule::new("/", Integer, Subject, &[Subject, Subject], "{0} / ({1} | 1)"),
            DrawRule::new("/", Float, Subject, &[Subject, Subject], "{0} / {1}"),
            DrawRule::new("%", Integer, Subject, &[Subject, Subject], "{0} % ({1} | 1)"),
            DrawRule::new("%", Float, Subject, &[Subject, Subject], "{0} % {1}"),
            DrawRule::new("prefix -", Number, Subject, &[Subject], "-{0}"),
            DrawRule::new("prefix !", Integer, Subject, &[Subject], "!{0}"),
            DrawRule::new("prefix !", DrawFamily::Boolean, Subject, &[Subject], "!{0}"),
            DrawRule::new("&", Integer, Subject, &[Subject, Subject], "{0} & {1}"),
            DrawRule::new("&", DrawFamily::Boolean, Subject, &[Subject, Subject], "{0} & {1}"),
            DrawRule::new("|", Integer, Subject, &[Subject, Subject], "{0} | {1}"),
            DrawRule::new("|", DrawFamily::Boolean, Subject, &[Subject, Subject], "{0} | {1}"),
            DrawRule::new("^", Integer, Subject, &[Subject, Subject], "{0} ^ {1}"),
            DrawRule::new("^", DrawFamily::Boolean, Subject, &[Subject, Subject], "{0} ^ {1}"),
            DrawRule::new("<<", Integer, Subject, &[Subject, Byte], "{0} << {1}"),
            DrawRule::new("<<", Integer, Subject, &[Subject, SignedByte], "{0} << ({1} & 15)"),
            DrawRule::new(">>", Integer, Subject, &[Subject, Byte], "{0} >> {1}"),
            DrawRule::new(">>", Integer, Subject, &[Subject, SignedByte], "{0} >> ({1} & 15)"),
            DrawRule::new("==", Carried, TypeSlot::Boolean, &[Subject, Subject], "{0} == {1}"),
            DrawRule::new("!=", Carried, TypeSlot::Boolean, &[Subject, Subject], "{0} != {1}"),
            DrawRule::new("<", Ordered, TypeSlot::Boolean, &[Subject, Subject], "{0} < {1}"),
            DrawRule::new("<=", Ordered, TypeSlot::Boolean, &[Subject, Subject], "{0} <= {1}"),
            DrawRule::new(">", Ordered, TypeSlot::Boolean, &[Subject, Subject], "{0} > {1}"),
            DrawRule::new(">=", Ordered, TypeSlot::Boolean, &[Subject, Subject], "{0} >= {1}"),
            DrawRule::new("&&", DrawFamily::Boolean, Subject, &[Subject, Subject], "{0} && {1}"),
            DrawRule::new("||", DrawFamily::Boolean, Subject, &[Subject, Subject], "{0} || {1}"),
            DrawRule::new("=", Carried, Subject, &[Subject, Subject, TypeSlot::Boolean], "{ let x = {0}; if {2} { x = {1}; } x }"),
            DrawRule::new("+=", Number, Subject, &[Subject, Subject], "{ let x = {0}; x += {1}; x }"),
            DrawRule::new("-=", Number, Subject, &[Subject, Subject], "{ let x = {0}; x -= {1}; x }"),
            DrawRule::new("*=", Number, Subject, &[Subject, Subject], "{ let x = {0}; x *= {1}; x }"),
            DrawRule::new("/=", Integer, Subject, &[Subject, Subject], "{ let x = {0}; x /= {1} | 1; x }"),
            DrawRule::new("%=", Integer, Subject, &[Subject, Subject], "{ let x = {0}; x %= {1} | 1; x }"),
            DrawRule::new("&=", Integer, Subject, &[Subject, Subject], "{ let x = {0}; x &= {1}; x }"),
            DrawRule::new("|=", Integer, Subject, &[Subject, Subject], "{ let x = {0}; x |= {1}; x }"),
            DrawRule::new("^=", Integer, Subject, &[Subject, Subject], "{ let x = {0}; x ^= {1}; x }"),
            DrawRule::new("<<=", Integer, Subject, &[Subject, Byte], "{ let x = {0}; x <<= {1}; x }"),
            DrawRule::new(">>=", Integer, Subject, &[Subject, Byte], "{ let x = {0}; x >>= {1}; x }"),
            DrawRule::new("..", Number, TypeSlot::Boolean, &[Subject, Subject, Subject], "({0}..{1}).contains({2})"),
            DrawRule::new("..=", Number, TypeSlot::Boolean, &[Subject, Subject, Subject], "({0}..={1}).contains({2})"),
            DrawRule::new("..", Carried, ShortArray, &[Array], "{ let held = {0}; held[1..3] }"),
            DrawRule::new("..=", Carried, ShortArray, &[Array], "{ let held = {0}; held[0..=1] }"),
            DrawRule::new("[index]", Carried, Subject, &[Array, Length], "{0}[{1} % 3]"),
            DrawRule::new(".0", Carried, Subject, &[Tuple], "{0}.0"),
            DrawRule::new(".name", Carried, Subject, &[Held], "{0}.value"),
            DrawRule::new(".name(args)", Carried, Subject, &[Held, Subject, TypeSlot::Boolean], "{0}.chosen({1}, {2})"),
            DrawRule::new("(args)", Carried, Subject, &[Subject, Subject, TypeSlot::Boolean], "picked({0}, {1}, {2})"),
        ]
    };

    /// The conversions, by the first two cells of the table of §1.4.5, and the forms of control of §1.8 with `?`.
    const CONVERSIONS_AND_CONTROL: [DrawRule; 15] = {
        use DrawFamily::*;
        use TypeSlot::*;
        [
            DrawRule::new("an integer type | an integer type of `N` bits", Integer, Subject, &[OtherInteger], "{0} as {t}"),
            DrawRule::new("an integer type | a float type", Float, Subject, &[OtherInteger], "{0} as {t}"),
            DrawRule::new("a float type | an integer type", Integer, Subject, &[OtherFloat], "{0} as {t}"),
            DrawRule::new("a float type | a float type", Float, Subject, &[OtherFloat], "{0} as {t}"),
            DrawRule::new("`bool` | an integer type", Integer, Subject, &[TypeSlot::Boolean], "{0} as {t}"),
            DrawRule::new("an enum without fields | an integer type", Integer, Subject, &[Mode], "{0} as {t}"),
            DrawRule::new("?", Carried, Optional, &[Optional], "(|| -> Option<{t}> { let held = {0}?; Some(held) })()"),
            DrawRule::new("if", Carried, Subject, &[TypeSlot::Boolean, Subject, Subject], "if {0} { {1} } else { {2} }"),
            DrawRule::new("if let", Carried, Subject, &[Optional, Subject], "if let Some(held) = {0} { held } else { {1} }"),
            DrawRule::new("match", Carried, Subject, &[Byte, Subject, Subject, Subject], "match {0} { 0..=63 => {1}, 64 | 65..=200 => {2}, _ => {3} }"),
            DrawRule::new("match", Carried, Subject, &[Choice, Subject], "{ let other = {1}; match {0} { Choice::Idle => other, Choice::One(one) => one, Choice::Two { first, second } => if second { first } else { other } } }"),
            DrawRule::new("match", Carried, Subject, &[Tuple, Array], "match ({0}, {1}) { ((_, true), [first, ..]) => first, ((held, false), _) => held }"),
            DrawRule::new("for", Number, Subject, &[Subject, Subject], "{ let total = {0}; for k in 0..3 { total = total + {1}; } total }"),
            DrawRule::new("while", Number, Subject, &[Subject, Subject], "{ let k = 0u8; let total = {0}; while k < 3 { total = total * {1}; k += 1; } total }"),
            DrawRule::new("loop", Number, Subject, &[Subject, Subject], "{ let k = 0u8; let total = {0}; loop { k += 1; if k > 2 { break total; } total = total - {1}; } }"),
        ]
    };

    /// The methods of the integers and the floats (Appendix H.1, H.2); a float takes the ones both have under its own bounds.
    const NUMBER_METHODS: [DrawRule; 64] = {
        use DrawFamily::*;
        use TypeSlot::*;
        [
            DrawRule::new("abs", Signed, Subject, &[Subject], "{0}.abs()"),
            DrawRule::new("signum", Signed, Subject, &[Subject], "{0}.signum()"),
            DrawRule::new("min", Number, Subject, &[Subject, Subject], "{0}.min({1})"),
            DrawRule::new("max", Number, Subject, &[Subject, Subject], "{0}.max({1})"),
            DrawRule::new("clamp", Integer, Subject, &[Subject, Subject, Subject], "{ let low = {1}; let high = {2}; {0}.clamp(low.min(high), low.max(high)) }"),
            DrawRule::new("pow", Integer, Subject, &[Subject, Count], "{0}.pow({1} % 17)"),
            DrawRule::new("rem_euclid", Integer, Subject, &[Subject, Subject], "{0}.rem_euclid({1} | 1)"),
            DrawRule::new("div_euclid", Integer, Subject, &[Subject, Subject], "{0}.div_euclid({1} | 1)"),
            DrawRule::new("checked_add", Integer, Optional, &[Subject, Subject], "{0}.checked_add({1})"),
            DrawRule::new("checked_sub", Integer, Optional, &[Subject, Subject], "{0}.checked_sub({1})"),
            DrawRule::new("checked_mul", Integer, Optional, &[Subject, Subject], "{0}.checked_mul({1})"),
            DrawRule::new("saturating_add", Integer, Subject, &[Subject, Subject], "{0}.saturating_add({1})"),
            DrawRule::new("saturating_sub", Integer, Subject, &[Subject, Subject], "{0}.saturating_sub({1})"),
            DrawRule::new("saturating_mul", Integer, Subject, &[Subject, Subject], "{0}.saturating_mul({1})"),
            DrawRule::new("abs_diff", Integer, Magnitude, &[Subject, Subject], "{0}.abs_diff({1})"),
            DrawRule::new("wrapping_add", Integer, Subject, &[Subject, Subject], "{0}.wrapping_add({1})"),
            DrawRule::new("wrapping_sub", Integer, Subject, &[Subject, Subject], "{0}.wrapping_sub({1})"),
            DrawRule::new("wrapping_mul", Integer, Subject, &[Subject, Subject], "{0}.wrapping_mul({1})"),
            DrawRule::new("leading_zeros", Integer, Count, &[Subject], "{0}.leading_zeros()"),
            DrawRule::new("trailing_zeros", Integer, Count, &[Subject], "{0}.trailing_zeros()"),
            DrawRule::new("count_ones", Integer, Count, &[Subject], "{0}.count_ones()"),
            DrawRule::new("rotate_left", Integer, Subject, &[Subject, Count], "{0}.rotate_left({1})"),
            DrawRule::new("rotate_right", Integer, Subject, &[Subject, Count], "{0}.rotate_right({1})"),
            DrawRule::new("abs", Float, Subject, &[Subject], "{0}.abs()"),
            DrawRule::new("signum", Float, Subject, &[Subject], "{0}.signum()"),
            DrawRule::new("clamp", Float, Subject, &[Subject, Subject], "{ let bound = {1}; let high = if bound.is_nan() { 1.5 } else { bound.abs() }; {0}.clamp(-high, high) }"),
            DrawRule::new("rem_euclid", Float, Subject, &[Subject, Subject], "{0}.rem_euclid({1})"),
            DrawRule::new("div_euclid", Float, Subject, &[Subject, Subject], "{0}.div_euclid({1})"),
            DrawRule::new("sqrt", Float, Subject, &[Subject], "{0}.sqrt()"),
            DrawRule::new("powf", Float, Subject, &[Subject, Subject], "{0}.powf({1})"),
            DrawRule::new("exp", Float, Subject, &[Subject], "{0}.exp()"),
            DrawRule::new("ln", Float, Subject, &[Subject], "{0}.ln()"),
            DrawRule::new("log10", Float, Subject, &[Subject], "{0}.log10()"),
            DrawRule::new("log2", Float, Subject, &[Subject], "{0}.log2()"),
            DrawRule::new("sin", Float, Subject, &[Subject], "{0}.sin()"),
            DrawRule::new("cos", Float, Subject, &[Subject], "{0}.cos()"),
            DrawRule::new("tan", Float, Subject, &[Subject], "{0}.tan()"),
            DrawRule::new("asin", Float, Subject, &[Subject], "{0}.asin()"),
            DrawRule::new("acos", Float, Subject, &[Subject], "{0}.acos()"),
            DrawRule::new("atan", Float, Subject, &[Subject], "{0}.atan()"),
            DrawRule::new("atan2", Float, Subject, &[Subject, Subject], "{0}.atan2({1})"),
            DrawRule::new("sinh", Float, Subject, &[Subject], "{0}.sinh()"),
            DrawRule::new("cosh", Float, Subject, &[Subject], "{0}.cosh()"),
            DrawRule::new("tanh", Float, Subject, &[Subject], "{0}.tanh()"),
            DrawRule::new("floor", Float, Subject, &[Subject], "{0}.floor()"),
            DrawRule::new("ceil", Float, Subject, &[Subject], "{0}.ceil()"),
            DrawRule::new("round", Float, Subject, &[Subject], "{0}.round()"),
            DrawRule::new("trunc", Float, Subject, &[Subject], "{0}.trunc()"),
            DrawRule::new("fract", Float, Subject, &[Subject], "{0}.fract()"),
            DrawRule::new("hypot", Float, Subject, &[Subject, Subject], "{0}.hypot({1})"),
            DrawRule::new("copysign", Float, Subject, &[Subject, Subject], "{0}.copysign({1})"),
            DrawRule::new("mul_add", Float, Subject, &[Subject, Subject, Subject], "{0}.mul_add({1}, {2})"),
            DrawRule::new("to_degrees", Float, Subject, &[Subject], "{0}.to_degrees()"),
            DrawRule::new("to_radians", Float, Subject, &[Subject], "{0}.to_radians()"),
            DrawRule::new("cbrt", Float, Subject, &[Subject], "{0}.cbrt()"),
            DrawRule::new("exp_m1", Float, Subject, &[Subject], "{0}.exp_m1()"),
            DrawRule::new("ln_1p", Float, Subject, &[Subject], "{0}.ln_1p()"),
            DrawRule::new("is_nan", Float, TypeSlot::Boolean, &[Subject], "{0}.is_nan()"),
            DrawRule::new("is_finite", Float, TypeSlot::Boolean, &[Subject], "{0}.is_finite()"),
            DrawRule::new("is_infinite", Float, TypeSlot::Boolean, &[Subject], "{0}.is_infinite()"),
            DrawRule::new("then", Carried, Optional, &[TypeSlot::Boolean, Subject], "{0}.then(|| {1})"),
            DrawRule::new("then_some", Carried, Optional, &[TypeSlot::Boolean, Subject], "{0}.then_some({1})"),
            DrawRule::new("sum", Number, Subject, &[Array], "{0}.iter().sum()"),
            DrawRule::new("fold", Carried, Subject, &[Array, Subject], "{0}.iter().fold({1}, |last: {t}, item: {t}| if item == last { last } else { item })"),
        ]
    };

    /// The methods of `Option` and of the arrays (Appendix H.4, H.5).
    const PART_METHODS: [DrawRule; 15] = {
        use DrawFamily::*;
        use TypeSlot::*;
        [
            DrawRule::new("is_some", Carried, TypeSlot::Boolean, &[Optional], "{0}.is_some()"),
            DrawRule::new("is_none", Carried, TypeSlot::Boolean, &[Optional], "{0}.is_none()"),
            DrawRule::new("unwrap", Carried, Subject, &[Optional, Subject], "{ let held = {0}; if held.is_some() { held.unwrap() } else { {1} } }"),
            DrawRule::new("unwrap_or", Carried, Subject, &[Optional, Subject], "{0}.unwrap_or({1})"),
            DrawRule::new("unwrap_or_else", Carried, Subject, &[Optional, Subject], "{0}.unwrap_or_else(|| {1})"),
            DrawRule::new("map", Carried, OptionalBoolean, &[Optional, Subject], "{0}.map(|held: {t}| held == {1})"),
            DrawRule::new("and_then", Carried, Optional, &[Optional, TypeSlot::Boolean], "{0}.and_then(|held: {t}| if {1} { Some(held) } else { None })"),
            DrawRule::new("or", Carried, Optional, &[Optional, Optional], "{0}.or({1})"),
            DrawRule::new("len", Carried, Length, &[Array], "{0}.len()"),
            DrawRule::new("is_empty", Carried, TypeSlot::Boolean, &[Array], "{0}.is_empty()"),
            DrawRule::new("iter", Carried, TypeSlot::Boolean, &[Array, Subject], "{0}.iter().any(|item: {t}| item == {1})"),
            DrawRule::new("contains", Carried, TypeSlot::Boolean, &[Array, Subject], "{0}.contains({1})"),
            DrawRule::new("first", Carried, Optional, &[Array], "{0}.first()"),
            DrawRule::new("last", Carried, Optional, &[Array], "{0}.last()"),
            DrawRule::new("get", Carried, Optional, &[Array, Length], "{0}.get({1} % 5)"),
        ]
    };

    /// Every rule.
    fn all() -> Vec<&'static DrawRule> {
        const OPERATORS: &[DrawRule] = &DrawRule::OPERATORS;
        const CONVERSIONS_AND_CONTROL: &[DrawRule] = &DrawRule::CONVERSIONS_AND_CONTROL;
        const NUMBER_METHODS: &[DrawRule] = &DrawRule::NUMBER_METHODS;
        const PART_METHODS: &[DrawRule] = &DrawRule::PART_METHODS;
        const CONSTRUCTORS: &[DrawRule] = &DrawRule::CONSTRUCTORS;
        [OPERATORS, CONVERSIONS_AND_CONTROL, NUMBER_METHODS, PART_METHODS, CONSTRUCTORS].into_iter().flatten().collect()
    }
}

/// A sequence of numbers that a seed fixes (xorshift, 64 bits).
#[derive(Clone, Debug)]
struct SeededDraw {
    state: u64,
}

impl SeededDraw {
    /// The sequence of `seed`.
    fn new(seed: u64) -> SeededDraw {
        // a state of zero would stay zero
        let mut draw = SeededDraw { state: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1 };
        (0..8).for_each(|_| {
            draw.bits();
        });
        draw
    }

    /// The next 64 bits.
    fn bits(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }

    /// The next 128 bits.
    fn wide_bits(&mut self) -> u128 {
        u128::from(self.bits()) << 64 | u128::from(self.bits())
    }

    /// A place below `length`.
    fn below(&mut self, length: usize) -> usize {
        (self.bits() >> 16) as usize % length
    }

    /// One of `choices`.
    fn one_of<'a, T>(&mut self, choices: &'a [T]) -> &'a T {
        &choices[self.below(choices.len())]
    }
}

/// A value the expressions of a set are made from.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DrawnOperand {
    /// Its type.
    of_type: DrawnType,
    /// Its value, as an expression of literals and associated constants.
    value: String,
}

impl DrawnOperand {
    /// How many operands each type has: an ordinary value, one at an end of the type, and a small one.
    const EACH: usize = 3;

    /// The operands of every type, drawn from `draw`.
    fn all(draw: &mut SeededDraw) -> Vec<DrawnOperand> {
        let kinds = DrawnType::SCALARS.iter().flat_map(|of_type| (0..DrawnOperand::EACH).map(move |kind| (of_type, kind)));
        kinds.map(|(of_type, kind)| DrawnOperand { of_type: of_type.clone(), value: DrawnOperand::value(of_type, kind, draw) }).collect()
    }

    /// A value of the type, of one of the three kinds.
    fn value(of_type: &DrawnType, kind: usize, draw: &mut SeededDraw) -> String {
        match of_type {
            DrawnType::Unsigned(width) => DrawnOperand::integer(*width, "UInt", kind, draw),
            DrawnType::Signed(width) => DrawnOperand::integer(*width, "Int", kind, draw),
            DrawnType::Float(width) => DrawnOperand::float(*width, kind, draw),
            _ => (if kind == 0 { draw.bits() & 4 == 0 } else { kind == 1 }).to_string(),
        }
    }

    /// An integer of the family `family`.
    fn integer(width: u32, family: &str, kind: usize, draw: &mut SeededDraw) -> String {
        match kind {
            0 if width > 128 => {
                let (high, low) = (draw.wide_bits(), draw.wide_bits());
                format!("({high}u128 as {family}<{width}>) << {}u32 ^ ({low}u128 as {family}<{width}>)", width - 128)
            }
            0 if family == "UInt" => (draw.wide_bits() >> (128 - width)).to_string(),
            0 => (draw.wide_bits() as i128 >> (128 - width)).to_string(),
            1 => format!("{family}::<{width}>::{}", draw.one_of(&["MIN", "MAX"])),
            // one bit holds 0 and 1, two signed ones -2 to 1
            _ => (draw.below(if width < 4 { 2 } else { 8 })).to_string(),
        }
    }

    /// A float.
    fn float(width: u32, kind: usize, draw: &mut SeededDraw) -> String {
        let unit = (draw.bits() >> 11) as f64 / (1u64 << 53) as f64;
        match kind {
            0 => format!("{:?}", unit * 8.0 - 4.0),
            1 => match draw.below(6) {
                0 => format!("f{width}::INFINITY"),
                1 => format!("f{width}::MAX"),
                2 => format!("f{width}::MIN_POSITIVE"),
                3 => "-0.0".to_string(),
                _ => format!("{:?}", unit * 1000.0),
            },
            _ => format!("{:?}", unit),
        }
    }
}

/// An expression: an operand of its set, or a rule over expressions.
#[derive(Clone, Debug)]
pub enum DrawnExpression {
    /// The operand at this place.
    Operand(usize),
    /// A rule and what it is applied to.
    Applied {
        /// The rule.
        rule: &'static DrawRule,
        /// The subject of the rule.
        subject: DrawnType,
        /// The type of the result.
        gives: DrawnType,
        /// The operands, one per slot of the rule.
        operands: Vec<DrawnExpression>,
    },
}

impl DrawnExpression {
    /// The expression as a model writes it, over the operands named `X0`, `X1`, … (constants) or `x0`, `x1`, … (signals).
    fn text(&self, operand: char) -> String {
        match self {
            DrawnExpression::Operand(place) => format!("{operand}{place}"),
            DrawnExpression::Applied { rule, subject, operands, .. } => {
                let mut text = String::new();
                let mut rest = rule.written;
                // only the places of the rule's own text are filled: an operand's text has braces too
                while let Some(start) = rest.find('{') {
                    text.push_str(&rest[..start]);
                    let place = rest[start..].strip_prefix('{').and_then(|after| after.split_once('}')).map(|(place, _)| place);
                    match place.and_then(|place| if place == "t" { Some(subject.text()) } else { operands.get(place.parse::<usize>().ok()?).map(|inner| inner.enclosed(operand)) }) {
                        Some(filled) => {
                            text.push_str(&filled);
                            rest = &rest[start + 3..];
                        }
                        None => {
                            text.push('{');
                            rest = &rest[start + 1..];
                        }
                    }
                }
                text + rest
            }
        }
    }

    /// The text as an operand of another expression.
    fn enclosed(&self, operand: char) -> String {
        match self {
            DrawnExpression::Operand(_) => self.text(operand),
            DrawnExpression::Applied { .. } => format!("({})", self.text(operand)),
        }
    }

    /// The words of the rules in the expression.
    fn words(&self) -> Vec<&'static str> {
        self.applied().into_iter().filter_map(|part| if let DrawnExpression::Applied { rule, .. } = part { Some(rule.word) } else { None }).collect()
    }

    /// The places of the operands in the expression, each once.
    fn places(&self) -> BTreeSet<usize> {
        match self {
            DrawnExpression::Operand(place) => BTreeSet::from([*place]),
            DrawnExpression::Applied { operands, .. } => operands.iter().flat_map(DrawnExpression::places).collect(),
        }
    }

    /// Every applied rule in the expression, an operand before what is made from it; the expression itself is the last.
    fn applied(&self) -> Vec<&DrawnExpression> {
        match self {
            DrawnExpression::Operand(_) => Vec::new(),
            DrawnExpression::Applied { operands, .. } => operands.iter().flat_map(DrawnExpression::applied).chain([self]).collect(),
        }
    }
}

/// The drawn expressions of one design.
#[derive(Clone, Debug)]
pub struct ExpressionSet {
    seed: u64,
    operands: Vec<DrawnOperand>,
    /// The expressions with their types.
    expressions: Vec<(DrawnExpression, DrawnType)>,
}

impl ExpressionSet {
    /// How many designs the gate compiles for them; counted with the run cases against the suite's bound.
    pub const DESIGNS: usize = 8;

    /// How many expressions one design holds.
    pub const EXPRESSIONS: usize = 200;

    /// The variable that asks for another number of expressions.
    pub const ASKED: &'static str = "CONFORMANCE_EXPRESSIONS";

    /// How many rules an expression has at most from its root to an operand.
    const DEPTH: usize = 3;

    /// `count` expressions of the design `seed`. The root of each is the next of the rules, taken in turn from design to design, so the sets of the
    /// gate hold every one.
    pub fn drawn(seed: u64, count: usize) -> ExpressionSet {
        let mut draw = SeededDraw::new(seed);
        let mut set = ExpressionSet { seed, operands: DrawnOperand::all(&mut draw), expressions: Vec::new() };
        let rules = DrawRule::all();
        for number in 0..count {
            let rule = rules[(seed as usize).wrapping_mul(count).wrapping_add(number) % rules.len()];
            let subject = ExpressionSet::subject(rule.family, &mut draw);
            let expression = set.applied(rule, subject, ExpressionSet::DEPTH - 1, &mut draw);
            let gives = set.type_of(&expression);
            set.expressions.push((expression, gives));
        }
        set
    }

    /// The sets of a run: the eight of the gate, or as many as hold the number of expressions `asked` for.
    pub fn sets(asked: Option<&str>) -> Result<Vec<ExpressionSet>, String> {
        let designs = match asked {
            None => ExpressionSet::DESIGNS,
            Some(text) => {
                let count: usize = text.trim().parse().ok().filter(|count| *count > 0).ok_or_else(|| format!("{}={text} is no number of expressions", ExpressionSet::ASKED))?;
                count.div_ceil(ExpressionSet::EXPRESSIONS)
            }
        };
        Ok((0..designs as u64).map(|seed| ExpressionSet::drawn(seed, ExpressionSet::EXPRESSIONS)).collect())
    }

    /// How many expressions the set holds.
    pub fn len(&self) -> usize {
        self.expressions.len()
    }

    /// Whether the set holds none.
    pub fn is_empty(&self) -> bool {
        self.expressions.is_empty()
    }

    /// The words of every rule in the set.
    pub fn words(&self) -> BTreeSet<&'static str> {
        self.expressions.iter().flat_map(|(expression, _)| expression.words()).collect()
    }

    /// The nets of the expression at `case`: the one that holds what elaboration folded, and the one that holds what the run computed.
    pub fn nets(case: usize) -> (String, String) {
        (format!("Bench.k{case}"), format!("Bench.c{case}"))
    }

    /// The model: each operand as a constant and as a signal, each expression as a constant and in a reaction. A net holds an `Option` of its
    /// expression's type, `None` until the reaction commits both.
    pub fn model(&self) -> String {
        let mut text = ExpressionSet::ITEMS.to_string();
        for (place, operand) in self.operands.iter().enumerate() {
            text.push_str(&format!("const X{place}: {} = {};\n", operand.of_type.text(), operand.value));
        }
        for (case, (expression, of_type)) in self.expressions.iter().enumerate() {
            text.push_str(&format!("const K{case}: {} = {};\n", of_type.text(), expression.text('X')));
        }
        text.push_str("module Bench() {\n    signal clk: Bit;\n    let osc = Osc(clk) { f: 200M };\n");
        for (place, operand) in self.operands.iter().enumerate() {
            text.push_str(&format!("    signal x{place}: Bit<{}> = {};\n", operand.of_type.text(), operand.value));
        }
        for (case, (_, of_type)) in self.expressions.iter().enumerate() {
            text.push_str(&format!("    signal k{case}: Bit<Option<{0}>>;\n    signal c{case}: Bit<Option<{0}>>;\n", of_type.text()));
        }
        text.push_str("}\ndigital for Bench {\n    on clk.rise() {\n");
        for (case, (expression, _)) in self.expressions.iter().enumerate() {
            text.push_str(&format!("        k{case} <- Some(K{case});\n        c{case} <- Some({});\n", expression.text('x')));
        }
        text.push_str("    }\n}\n");
        text
    }

    /// The items of every model: a clock, and the types and functions the rules name.
    const ITEMS: &'static str = "#[derive(Repr, PartialEq)] struct Held<T> { value: T, spare: u5 }\n\
        impl<T> Held<T> { fn chosen(self, other: T, first: bool) -> T { if first { self.value } else { other } } }\n\
        #[derive(Repr, PartialEq)] enum Choice<T> { Idle, One(T), Two { first: T, second: bool } }\n\
        #[derive(Repr, PartialEq)] #[repr(u8)] enum Mode { Off = 3, Slow = 7, Fast = 200 }\n\
        fn picked<T>(first: T, second: T, choice: bool) -> T { if choice { first } else { second } }\n\
        pub module Osc(out clk: Bit = false) { f: f64 = 200M where f > 0.0; }\n\
        digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n";

    /// The parts of the expression at `case` as a set of their own, over the same operands: each part comes after the parts it is made from, and the
    /// last is the expression.
    fn parts(&self, case: usize) -> ExpressionSet {
        let parts = self.expressions[case].0.applied();
        let expressions = parts.into_iter().map(|part| (part.clone(), self.type_of(part))).collect();
        ExpressionSet { seed: self.seed, operands: self.operands.clone(), expressions }
    }

    /// The report of the expression at `case`, reduced: `differs` says of each expression of a set whether its two values differ, as the text of both. The
    /// smallest part that differs is the first one of the parts' order, for every part it is made from agrees.
    pub fn smallest_difference(&self, case: usize, differs: impl FnOnce(&ExpressionSet) -> Vec<Option<String>>) -> String {
        let parts = self.parts(case);
        let found = differs(&parts).into_iter().enumerate().find_map(|(part, difference)| difference.map(|difference| (part, difference)));
        match found {
            Some((part, difference)) => format!("{}\n  the smallest part of `{}`", parts.report(part, &difference), self.expressions[case].0.text('x')),
            None => self.report(case, "a difference that none of its parts shows alone"),
        }
    }

    /// The report of the expression at `case`: its text, its two values, its operands and the seed.
    fn report(&self, case: usize, difference: &str) -> String {
        let (expression, of_type) = &self.expressions[case];
        let operand = |place: usize| format!("\n  x{place}: {} = {}", self.operands[place].of_type.text(), self.operands[place].value);
        let operands: String = expression.places().into_iter().map(operand).collect();
        format!("`{}` of type `{}`: {difference}{operands}\n  seed {}", expression.text('x'), of_type.text(), self.seed)
    }

    /// The type of an expression.
    fn type_of(&self, expression: &DrawnExpression) -> DrawnType {
        match expression {
            DrawnExpression::Operand(place) => self.operands[*place].of_type.clone(),
            DrawnExpression::Applied { gives, .. } => gives.clone(),
        }
    }

    /// A type of the family: a scalar, or one time in four a type made from one.
    fn subject(family: DrawFamily, draw: &mut SeededDraw) -> DrawnType {
        let scalars: Vec<DrawnType> = DrawnType::SCALARS.into_iter().filter(|scalar| family.holds(scalar)).collect();
        let scalar = draw.one_of(&scalars).clone();
        if draw.below(4) > 0 {
            return scalar;
        }
        let slot = *draw.one_of(&[TypeSlot::Optional, TypeSlot::Tuple, TypeSlot::Array, TypeSlot::Held, TypeSlot::Choice]);
        DrawRule::type_of(slot, &scalar).filter(|made| family.holds(made)).unwrap_or(scalar)
    }

    /// The rule over a subject, its operands drawn with at most `depth` rules in each.
    fn applied(&self, rule: &'static DrawRule, subject: DrawnType, depth: usize, draw: &mut SeededDraw) -> DrawnExpression {
        let operands = rule.takes.iter().map(|slot| {
            let of_type = DrawRule::type_of(*slot, &subject).unwrap_or_else(|| ExpressionSet::other_than(&subject, *slot, draw));
            self.expression(&of_type, depth, draw)
        });
        let operands = operands.collect();
        let gives = DrawRule::type_of(rule.gives, &subject).unwrap_or_else(|| subject.clone());
        DrawnExpression::Applied { rule, subject, gives, operands }
    }

    /// A type of the slot's family that is not the subject: a conversion of a type to itself is a warning (§1.4.5).
    fn other_than(subject: &DrawnType, slot: TypeSlot, draw: &mut SeededDraw) -> DrawnType {
        let family = if slot == TypeSlot::OtherFloat { DrawFamily::Float } else { DrawFamily::Integer };
        let others: Vec<DrawnType> = DrawnType::SCALARS.into_iter().filter(|scalar| family.holds(scalar) && scalar != subject).collect();
        draw.one_of(&others).clone()
    }

    /// An expression of a type, with at most `depth` rules from its root to an operand and those a value with parts needs.
    fn expression(&self, of_type: &DrawnType, depth: usize, draw: &mut SeededDraw) -> DrawnExpression {
        if depth == 0 || draw.below(4) == 0 {
            return self.shallow(of_type, draw);
        }
        let fitting: Vec<(&'static DrawRule, DrawnType)> = DrawRule::all().into_iter().filter_map(|rule| ExpressionSet::fitted(rule, of_type, draw).map(|subject| (rule, subject))).collect();
        if fitting.is_empty() {
            return self.shallow(of_type, draw);
        }
        let (rule, subject) = draw.one_of(&fitting).clone();
        self.applied(rule, subject, depth - 1, draw)
    }

    /// An operand of the type, or a value of it made from operands.
    fn shallow(&self, of_type: &DrawnType, draw: &mut SeededDraw) -> DrawnExpression {
        if of_type.is_scalar() {
            let places: Vec<usize> = (0..self.operands.len()).filter(|place| self.operands[*place].of_type == *of_type).collect();
            return DrawnExpression::Operand(*draw.one_of(&places));
        }
        let subject = if *of_type == DrawnType::Mode { DrawnType::Boolean } else { of_type.part().clone() };
        let constructors = DrawRule::all().into_iter().rev().filter(|rule| rule.family.holds(&subject) && DrawRule::type_of(rule.gives, &subject).as_ref() == Some(of_type));
        // every type with parts has a constructor, and the constructors are the last of the rules
        let makers: Vec<&'static DrawRule> = constructors.take_while(|rule| DrawRule::CONSTRUCTORS.iter().any(|constructor| constructor.written == rule.written)).collect();
        let maker: &'static DrawRule = *draw.one_of(&makers);
        self.applied(maker, subject, 0, draw)
    }

    /// The subject with which the rule gives `wanted`, drawn when the result does not fix it; `None` when it never gives it.
    fn fitted(rule: &DrawRule, wanted: &DrawnType, draw: &mut SeededDraw) -> Option<DrawnType> {
        let subject = match rule.gives {
            TypeSlot::Subject => wanted.clone(),
            TypeSlot::Magnitude => match wanted {
                DrawnType::Unsigned(width) if DrawnType::Signed(*width).is_scalar() => DrawnType::Signed(*width),
                _ => wanted.clone(),
            },
            TypeSlot::Optional | TypeSlot::Tuple | TypeSlot::Array | TypeSlot::ShortArray | TypeSlot::Held | TypeSlot::Choice => wanted.part().clone(),
            _ => ExpressionSet::subject(rule.family, draw),
        };
        (rule.family.holds(&subject) && DrawRule::type_of(rule.gives, &subject).as_ref() == Some(wanted)).then_some(subject)
    }
}

#[cfg(test)]
mod tests {
    use piperine_language_fixtures::spec_tables::SpecTables;

    use super::*;

    /// The words of the specification the drawn set is held to.
    struct SpecWords;

    impl SpecWords {
        /// The section of a file of `docs/spec/` that starts with `heading`.
        fn section(file: &str, heading: &str) -> String {
            let path = format!("{}/../../docs/spec/{file}", env!("CARGO_MANIFEST_DIR"));
            SpecTables::section(&std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}")), heading)
        }

        /// The operators of the table of §1.5, levels 2 to 15, a prefix operator named as one; `as` is the conversions'.
        fn operators() -> Vec<String> {
            // the bar of an operator is escaped in a table
            let text = SpecWords::section("part_i_values.md", "### 1.5 ").replace("\\|", "¦");
            let levels = SpecTables::table_rows(&text).into_iter().filter(|cells| cells[0].parse::<u32>().is_ok_and(|level| (2..=15).contains(&level)));
            let words = levels.flat_map(|cells| {
                let prefix = if cells[1].starts_with("prefix") { "prefix " } else { "" };
                cells[1].split('`').skip(1).step_by(2).map(|word| format!("{prefix}{}", word.replace('¦', "|"))).collect::<Vec<_>>()
            });
            words.filter(|word| word != "as").collect()
        }

        /// The conversions of the table of §1.4.5, but the last row, a type to itself, which is a definition.
        fn conversions() -> Vec<String> {
            let rows = SpecTables::table_rows(&SpecWords::section("part_i_values.md", "### 1.4 "));
            rows.into_iter().filter(|cells| !cells[0].starts_with("`E") && !cells[0].starts_with("`W") && cells[1] != "the same type").map(|cells| format!("{} | {}", cells[0], cells[1])).collect()
        }

        /// The methods of Appendix H.1 to H.5.
        fn methods() -> Vec<String> {
            let sections = ["## H.1 ", "## H.2 ", "## H.3 ", "## H.4 ", "## H.5 "];
            let rows = sections.iter().flat_map(|heading| SpecTables::table_rows(&SpecWords::section("appendix_h_library.md", heading)));
            rows.filter(|cells| cells[1].starts_with("`fn ")).map(|cells| cells[0].trim_matches('`').to_string()).collect()
        }

        /// The words of every rule the sets of the gate hold.
        fn drawn() -> BTreeSet<&'static str> {
            ExpressionSet::sets(None).expect("the sets of the gate").iter().flat_map(ExpressionSet::words).collect()
        }
    }

    /// Expressions built by hand.
    struct Planted;

    impl Planted {
        /// The rule `word` for a float, over operands.
        fn float(word: &str, operands: Vec<DrawnExpression>) -> DrawnExpression {
            let rule = DrawRule::all().into_iter().find(|rule| rule.word == word && rule.family.holds(&DrawnType::Float(64))).expect("a rule");
            DrawnExpression::Applied { rule, subject: DrawnType::Float(64), gives: DrawnType::Float(64), operands }
        }

        /// The set of one expression over two operands, `x0` and `x1`.
        fn set(expression: DrawnExpression) -> ExpressionSet {
            let operand = |value: &str| DrawnOperand { of_type: DrawnType::Float(64), value: value.to_string() };
            ExpressionSet { seed: 7, operands: vec![operand("0.5"), operand("2.0")], expressions: vec![(expression, DrawnType::Float(64))] }
        }

        /// The expression `(x0.sin()).atan2(x1) + (x0.cos())`.
        fn sum() -> DrawnExpression {
            let (first, second) = (DrawnExpression::Operand(0), DrawnExpression::Operand(1));
            let angle = Planted::float("atan2", vec![Planted::float("sin", vec![first.clone()]), second]);
            Planted::float("+", vec![angle, Planted::float("cos", vec![first])])
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_text() {
        assert_eq!(ExpressionSet::drawn(3, 40).model(), ExpressionSet::drawn(3, 40).model());
        assert_ne!(ExpressionSet::drawn(3, 40).model(), ExpressionSet::drawn(4, 40).model());
    }

    #[test]
    fn the_default_set_is_eight_designs() {
        let counted = |asked: Option<&str>| ExpressionSet::sets(asked).map(|sets| sets.iter().map(ExpressionSet::len).collect::<Vec<_>>());
        assert_eq!(counted(None), Ok(vec![200; 8]));
        assert_eq!(ExpressionSet::DESIGNS, 8);
        assert_eq!(counted(Some("401")), Ok(vec![200; 3]));
        assert_eq!(counted(Some("0")), Err("CONFORMANCE_EXPRESSIONS=0 is no number of expressions".to_string()));
        assert_eq!(counted(Some("many")), Err("CONFORMANCE_EXPRESSIONS=many is no number of expressions".to_string()));
    }

    #[test]
    fn every_operator_conversion_and_method_is_drawn() {
        let drawn = SpecWords::drawn();
        let (operators, conversions, methods) = (SpecWords::operators(), SpecWords::conversions(), SpecWords::methods());
        assert!(operators.len() > 30 && conversions.len() == 6 && methods.len() > 70, "{operators:?} {conversions:?} {methods:?}");
        let missing: Vec<&String> = operators.iter().chain(&conversions).chain(&methods).filter(|word| *word != "powi" && !drawn.contains(word.as_str())).collect();
        assert!(missing.is_empty(), "not drawn: {missing:?}");
        // and every rule is the root of some expression, whatever the draw made of the operands
        let never: Vec<&str> = DrawRule::all().into_iter().map(|rule| rule.word).filter(|word| !drawn.contains(word)).collect();
        assert!(never.is_empty(), "rules never drawn: {never:?}");
    }

    #[test]
    fn only_the_forms_of_c_2_4_are_left_out() {
        let exposures = SpecWords::section("appendix_c_implementation.md", "### C.2.4 ");
        let named: Vec<&str> = exposures.lines().filter_map(|line| line.split_once(". **").and_then(|(_, rest)| rest.split_once("**")).map(|(form, _)| form)).collect();
        assert_eq!(named, ["`powi`", "A cached device library reused under another `libm`", "The compiler folding a literal argument"]);
        // the first: the one method with no rule
        let drawn = SpecWords::drawn();
        let left_out: Vec<String> = SpecWords::methods().into_iter().filter(|method| !drawn.contains(method.as_str())).collect();
        assert_eq!(left_out, ["powi"]);
        // the second is of a machine and not of a form. The third: a float method takes operands of the set, never a literal; the bound of `clamp`,
        // which is exact (H.2 rule 1), is the one literal beside them
        let is_literal = |written: &str| ["{0}", "{1}", "{2}"].iter().fold(written.to_string(), |text, place| text.replace(place, "")).contains(|letter: char| letter.is_ascii_digit());
        let float_methods = DrawRule::NUMBER_METHODS.iter().filter(|rule| rule.family == DrawFamily::Float);
        // the digits of `atan2`, `log10`, `log2`, `ln_1p` and `exp_m1` are of their names
        let literal: Vec<&str> = float_methods.filter(|rule| is_literal(&rule.written.replace(rule.word, ""))).map(|rule| rule.word).collect();
        assert_eq!(literal, ["clamp"]);
    }

    #[test]
    fn an_expression_is_written_over_constants_and_over_signals() {
        assert_eq!(Planted::sum().text('X'), "((X0.sin()).atan2(X1)) + (X0.cos())");
        let set = Planted::set(Planted::sum());
        let model = set.model();
        for line in ["const X1: f64 = 2.0;\n", "const K0: f64 = ((X0.sin()).atan2(X1)) + (X0.cos());\n", "signal x1: Bit<f64> = 2.0;\n", "k0 <- Some(K0);\n", "c0 <- Some(((x0.sin()).atan2(x1)) + (x0.cos()));\n"] {
            assert!(model.contains(line), "{line}{model}");
        }
        // the braces of a rule's own text are not places
        let chosen = DrawRule::all().into_iter().find(|rule| rule.word == "if").expect("a rule");
        let operands = vec![DrawnExpression::Operand(2), DrawnExpression::Operand(0), DrawnExpression::Operand(1)];
        let chosen = DrawnExpression::Applied { rule: chosen, subject: DrawnType::Float(64), gives: DrawnType::Float(64), operands };
        assert_eq!(chosen.text('x'), "if x2 { x0 } else { x1 }");
    }

    #[test]
    fn a_difference_is_reduced() {
        let set = Planted::set(Planted::sum());
        // a planted fault of `atan2`: what holds it differs, the whole expression too
        let faulty = |parts: &ExpressionSet| parts.expressions.iter().map(|(part, _)| part.words().contains(&"atan2").then(|| "01 against 02".to_string())).collect();
        let report = set.smallest_difference(0, faulty);
        let wanted = "`(x0.sin()).atan2(x1)` of type `f64`: 01 against 02\n  x0: f64 = 0.5\n  x1: f64 = 2.0\n  seed 7\n  the smallest part of `((x0.sin()).atan2(x1)) + (x0.cos())`";
        assert_eq!(report, wanted);
        // a difference no part shows alone is reported whole
        let report = set.smallest_difference(0, |parts| vec![None; parts.len()]);
        assert!(report.starts_with("`((x0.sin()).atan2(x1)) + (x0.cos())` of type `f64`: a difference that none of its parts shows alone\n"), "{report}");
    }
}
