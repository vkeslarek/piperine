//! The type of an unsuffixed literal is an inference variable (§1.4.2, §1.4.4). A float literal `1.5` has the type `Float<_>`
//! until a use fixes its width; an integer literal `7` has the type `{integer}` until a use fixes its sign (`Int<_>`,
//! `UInt<_>`) and its width. Every use of the literal or of a value made of it constrains the one variable: a use that
//! requires a type settles it; two literals that meet (the operands of `+`, the branches of an `if`, the arguments of one
//! type parameter) share one variable. A `let` with no type gives a float width nothing fixed the default `f64`; an integer
//! literal stays open through it and a later use fixes it (§1.4.4). The end of the body gives what nothing fixed its
//! default, `f64` and `i32`. A choice among `impl`s weighs each candidate against the open type (§1.4.2): an integer literal
//! is taken by an `impl` whose integer type holds every value it is written with; two that take it leave the choice to the
//! default `i32` when exactly one of them takes that, and are otherwise `E0181`, as two that take a float literal are.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, FileId, PomResolution};

use super::ExpressionTyping;

use crate::types::generics::substitution::ClosedLiterals;
use crate::types::{CheckedType, ConstTerm, GenericValue, Substitution};

/// The default width of a float literal no use fixes (§1.4.2).
const DEFAULT_WIDTH: u32 = 64;

/// The default width of an integer literal no use fixes, the width of `i32` (§1.4.2).
const DEFAULT_INTEGER_WIDTH: u32 = 32;

/// The widths of the float types, in the order a reading lists them.
const FLOAT_WIDTHS: [u32; 4] = [16, 32, 64, 128];

/// The widths of the integer types a reading of an open integer lists, signed first.
const INTEGER_WIDTHS: [u32; 5] = [8, 16, 32, 64, 128];

/// The values the integer literals of one variable are written with: an integer type is the variable's only when it holds
/// them all (A.8 rule 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WrittenValues {
    /// The largest value written, `0` when none is positive.
    largest: u128,
    /// The magnitude of the most negative value written (`3` for `-3`), `0` when none is negative.
    most_negative: u128,
}

impl WrittenValues {
    /// The value `value` of one literal, the operand of a unary `-` when `negated`.
    fn of(value: u128, negated: bool) -> WrittenValues {
        if negated { WrittenValues { largest: 0, most_negative: value } } else { WrittenValues { largest: value, most_negative: 0 } }
    }

    /// The values of two variables met into one.
    fn with(self, other: WrittenValues) -> WrittenValues {
        WrittenValues { largest: self.largest.max(other.largest), most_negative: self.most_negative.max(other.most_negative) }
    }

    /// Whether the integer type of sign `signed` and width `width` holds every value.
    fn held_by(self, signed: bool, width: u32) -> bool {
        let ty = if signed { CheckedType::Integer(width) } else { CheckedType::UnsignedInteger(width) };
        let positive = ty.literal_max(false).is_some_and(|max| self.largest <= max);
        let negative = self.most_negative == 0 || (signed && ty.literal_max(true).is_some_and(|max| self.most_negative <= max));
        positive && negative
    }
}

/// What is known of an integer literal's variable: its sign and width once a use fixes them, and its literals' values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IntegerSlot {
    /// Whether it is signed, once a use fixes that.
    signed: Option<bool>,
    /// Its width, once a use fixes that (the sign is then fixed too).
    width: Option<u32>,
    /// The const parameter of the enclosing generic item its width is (`N` of a caller's `UInt<N>`), once a use ties it to one: the
    /// literal shares that width, whatever it is in each instance (§1.4.9). A width of its own and such a parameter exclude each other.
    caller: Option<DeclarationId>,
    /// The values its literals are written with.
    values: WrittenValues,
}

impl IntegerSlot {
    /// The slot once a use fixes its sign to `signed` and, when `width` is given, its width: a sign or a width it already has
    /// otherwise is a mismatch.
    fn fixed(self, signed: bool, width: Option<u32>) -> Result<IntegerSlot, LiteralConflict> {
        if self.signed.is_some_and(|own| own != signed) || matches!((self.width, width), (Some(own), Some(other)) if own != other) || (self.caller.is_some() && width.is_some()) {
            return Err(LiteralConflict::Mismatch);
        }
        Ok(IntegerSlot { signed: Some(signed), width: width.or(self.width), ..self })
    }

    /// The slot of two variables met into one: what either fixed, the values of both.
    fn joined(self, other: IntegerSlot) -> Result<IntegerSlot, LiteralConflict> {
        let caller = self.with_caller(other.caller)?.caller;
        let with_values = IntegerSlot { values: self.values.with(other.values), caller, ..self };
        match other.signed {
            Some(signed) => with_values.fixed(signed, other.width),
            None => Ok(with_values),
        }
    }

    /// Whether the slot may still be the integer type of sign `signed` and, when given, width `width`: neither contradicts what a
    /// use fixed, and that type holds every value its literals are written with, unless `values_skipped` (a choice that weighs
    /// the types alone).
    fn may_be(self, signed: bool, width: Option<u32>, values_skipped: bool) -> bool {
        self.fixed(signed, width).is_ok_and(|fixed| values_skipped || fixed.holds_its_values())
    }

    /// Whether what the slot is known to be holds its values: a sign alone holds them unless it is unsigned and one is negative.
    fn holds_its_values(self) -> bool {
        match (self.signed, self.width) {
            (Some(signed), Some(width)) => self.values.held_by(signed, width),
            (Some(false), None) => self.values.most_negative == 0,
            _ => true,
        }
    }

    /// The slot with what nothing fixed given its default (§1.4.2): the sign and width of `i32`. A width tied to a caller's
    /// const parameter is no default's: it stays that parameter.
    fn defaulted(self) -> IntegerSlot {
        let width = if self.caller.is_some() { None } else { Some(self.width.unwrap_or(DEFAULT_INTEGER_WIDTH)) };
        IntegerSlot { signed: Some(self.signed.unwrap_or(true)), width, ..self }
    }

    /// The slot whose width is also tied to the caller's const parameter `caller`, when one is given: a width of its own, or
    /// another parameter, is a mismatch.
    fn with_caller(self, caller: Option<DeclarationId>) -> Result<IntegerSlot, LiteralConflict> {
        match (self.caller, caller) {
            (_, None) => Ok(self),
            (Some(own), Some(other)) if own != other => Err(LiteralConflict::Mismatch),
            _ if self.width.is_some() => Err(LiteralConflict::Mismatch),
            _ => Ok(IntegerSlot { caller, ..self }),
        }
    }

    /// The type the slot, whose variable is `root` and whose width is the width variable `width_root`, is known to be:
    /// `{integer}`, `Int<_>` or `UInt<_>`, or an integer type.
    fn known_type(self, root: u32, width_root: u32) -> CheckedType {
        match (self.signed, self.width) {
            (Some(true), Some(width)) => CheckedType::Integer(width),
            (Some(false), Some(width)) => CheckedType::UnsignedInteger(width),
            (Some(signed), None) => CheckedType::GenericInteger { signed, width: self.caller.map_or(ConstTerm::Inferred(width_root), ConstTerm::Param) },
            (None, _) => CheckedType::OpenInteger(root),
        }
    }

    /// The slot as the integer type `Int<_>` or `UInt<_>` of sign `signed` reads it, whose width is the slot's: its own values
    /// when it has that sign, none otherwise (a type of the other sign that shares the width holds no literal of this one).
    fn read_with_sign(self, signed: bool) -> IntegerSlot {
        let values = if self.signed == Some(signed) { self.values } else { WrittenValues { largest: 0, most_negative: 0 } };
        IntegerSlot { signed: Some(signed), values, ..self }
    }
}

/// What one variable is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VariableSlot {
    /// A float literal's width no use has fixed yet.
    Open,
    /// The variable was met with another and is that one.
    Same(u32),
    /// A use fixed a float width, or the end of the body gave it its default.
    Settled(u32),
    /// A `let` with no type gave a float width the default `f64` (§1.4.2): the binding has its initializer's type, and a later
    /// use that requires another float type does not fix it (`E0181`, §1.4.4). It stays a variable so every value made from
    /// the binding carries that.
    Defaulted,
    /// An integer literal's type: what a use fixed of it, and the values it is written with.
    Integer(IntegerSlot),
}

/// Why two types did not meet (`LiteralVariables::meet`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum LiteralConflict {
    /// A use fixed a type another use contradicts: a mismatch (`E0180`).
    Mismatch,
    /// A width a `let` gave its default meets another float type: fixed only by a later use (`E0181`, §1.4.4).
    FixedLater,
    /// An integer literal met an integer type that does not hold its value: the type is taken, and the literal judged in it at
    /// the end of the body (`E0909`).
    OutOfRange,
}

/// What a choice among impls made of a type with a literal's open type (`LiteralVariables::choose`). The alternatives are the
/// `impl`s, never the types: one generic `impl` that takes several widths is one alternative.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::types) enum WidthChoice {
    /// The one `impl` that takes the type: what it fixes is settled, what it leaves generic stays open, tied as its parameters
    /// tie it. The type as it now reads.
    Chosen(CheckedType),
    /// No `impl` takes the type: the type read with its defaults `f64` and `i32` (§1.4.2), which nothing takes either, for the
    /// caller's refusal; never a lookup that would take an open type as any type.
    Untaken(CheckedType),
    /// Two or more `impl`s take the type, each the type its self type reads: the type is ambiguous (`E0181`, §1.4.4).
    Several(Vec<CheckedType>),
}

impl WidthChoice {
    /// The types the `impl`s `Several` lists are written for, each in backquotes, in one order whatever the order of the
    /// `impl`s, for the `E0181` that refuses them.
    pub(in crate::types) fn names(types: &[CheckedType], design: &crate::pom::Design) -> String {
        let mut names: Vec<String> = types.iter().map(|ty| format!("`{}`", ty.source_name(design))).collect();
        names.sort();
        names.dedup();
        names.join(", ")
    }
}

/// An unsuffixed literal typed by a variable: where it is written, its text, and the variable. Its range is judged against
/// the type the variable settles to (`E0909`, A.8 rule 8).
#[derive(Debug, Clone)]
pub(in crate::types) struct OpenLiteral {
    /// The file of the literal.
    pub(in crate::types) file: FileId,
    /// Where the literal is written.
    pub(in crate::types) span: Span,
    /// The literal as written.
    pub(in crate::types) raw: String,
    /// The variable its type is.
    variable: u32,
    /// For an integer literal, whether it is the operand of a unary `-`; `None` for a float literal.
    pub(in crate::types) negated: Option<bool>,
}

/// Where a declaration's variables and literals start: what its end settles and judges.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) struct LiteralMark {
    /// The first variable of the declaration.
    variables: usize,
    /// The first literal of the declaration.
    literals: usize,
}

/// What the variables of the declarations being checked were before a `meet` that may be undone (`LiteralVariables::restore`).
struct HeldVariables {
    /// Each such variable, by its number, and what it was.
    slots: Vec<(u32, VariableSlot)>,
    /// The width ties there were.
    width_links: HashMap<u32, u32>,
}

/// The literal variables of one check and the literals they type.
#[derive(Debug, Default, Clone)]
pub(in crate::types) struct LiteralVariables {
    /// Each variable by its number.
    slots: Vec<VariableSlot>,
    /// The variables of the declarations being checked.
    open: BTreeSet<u32>,
    /// What each variable of the declarations whose end was reached is.
    closed: Rc<RefCell<ClosedLiterals>>,
    /// The literals typed by a variable, in the order they were typed.
    literals: Vec<OpenLiteral>,
    /// The variable of each integer literal typed with no type expected, by where it is written: a literal typed again (an
    /// argument weighed before its call is checked) is the one variable.
    integer_literals: HashMap<(FileId, Span), u32>,
    /// Whether a choice weighs the open integer literals by their types alone: a literal whose values no candidate's type holds
    /// is skipped, never a veto of every candidate (§1.4.9).
    values_skipped: bool,
    /// The width ties between integer literal variables: a const parameter given two literals (`Int<M>` and `UInt<M>`) ties
    /// their widths and never their signs (§1.4.9). Each variable that was tied to another names it; the width of a group is
    /// held by the variable at its end, the width root.
    width_links: HashMap<u32, u32>,
    /// The generic parameters of the declaration being checked, its `impl`'s among them: a literal's width given one of these
    /// (`N` of the caller's own `UInt<N>`) shares it (§1.4.9); a parameter of another item (an `impl` being weighed) is no width
    /// of this body.
    caller_parameters: Vec<DeclarationId>,
}

/// What holds the one table of literal variables a choice among `impl`s reads and writes: the checker, the views over it, and
/// the table itself. The rules every choice shares (`LiteralVariables::weighed_by_type_when_untaken`,
/// `LiteralVariables::by_the_integer_default`) run over any of them.
pub(in crate::types) trait HoldsLiterals {
    /// The table.
    fn literals(&mut self) -> &mut LiteralVariables;
}

impl HoldsLiterals for LiteralVariables {
    /// The table is itself.
    fn literals(&mut self) -> &mut LiteralVariables {
        self
    }
}

impl HoldsLiterals for crate::types::check::Checker<'_> {
    /// The checker's table.
    fn literals(&mut self) -> &mut LiteralVariables {
        &mut self.state.literals
    }
}

impl HoldsLiterals for ExpressionTyping<'_, '_> {
    /// The table of the checker the view types through.
    fn literals(&mut self) -> &mut LiteralVariables {
        &mut self.state.literals
    }
}

impl HoldsLiterals for crate::types::generics::GenericsSolver<'_, '_> {
    /// The table of the checker the solver works for.
    fn literals(&mut self) -> &mut LiteralVariables {
        &mut self.state.literals
    }
}

impl LiteralVariables {
    /// A variable no use has fixed, typing the float literal `raw` written at `span` of `file`: the literal's type `Float<_>`.
    pub(in crate::types) fn float_literal(&mut self, file: FileId, span: Span, raw: &str) -> CheckedType {
        let variable = self.slots.len() as u32;
        self.slots.push(VariableSlot::Open);
        self.open.insert(variable);
        self.literals.push(OpenLiteral { file, span, raw: raw.to_string(), variable, negated: None });
        CheckedType::open_float(variable)
    }

    /// The type of the unsuffixed integer literal `raw` of value `value`, written at `span` of `file`, the operand of a unary
    /// `-` when `negated`, where no type is expected of it: `{integer}`, a variable no use has fixed, or what the variable it
    /// was given before is now.
    pub(in crate::types) fn integer_literal(&mut self, file: FileId, span: Span, raw: &str, (value, negated): (u128, bool)) -> CheckedType {
        if let Some(variable) = self.integer_literals.get(&(file, span)) {
            return self.resolved(&CheckedType::OpenInteger(*variable));
        }
        let variable = self.slots.len() as u32;
        self.slots.push(VariableSlot::Integer(IntegerSlot { signed: None, width: None, caller: None, values: WrittenValues::of(value, negated) }));
        self.open.insert(variable);
        self.literals.push(OpenLiteral { file, span, raw: raw.to_string(), variable, negated: Some(negated) });
        self.integer_literals.insert((file, span), variable);
        CheckedType::OpenInteger(variable)
    }

    /// The unsuffixed integer literal at `span` of `file`, checked where the integer type `expected` is required, which judges
    /// its range there: when it was typed before with no type expected (an argument weighed ahead of its call), its variable
    /// takes `expected`, so the values made of it read that, and the end of the body does not judge it again.
    pub(in crate::types) fn integer_literal_takes(&mut self, file: FileId, span: Span, expected: &CheckedType) {
        let Some(variable) = self.integer_literals.remove(&(file, span)) else { return };
        let _taken = self.meet(&CheckedType::OpenInteger(variable), expected);
        self.literals.retain(|literal| !(literal.file == file && literal.span == span));
    }

    /// The float literal `raw` at `span` of `file` checked where the open type `ty` is required: it is typed by `ty`'s variable.
    pub(in crate::types) fn literal_of(&mut self, file: FileId, span: Span, raw: &str, ty: &CheckedType) {
        if let CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) } = ty {
            self.literals.push(OpenLiteral { file, span, raw: raw.to_string(), variable: *variable, negated: None });
        }
    }

    /// Where the variables and literals made from now on start.
    pub(in crate::types) fn mark(&self) -> LiteralMark {
        LiteralMark { variables: self.slots.len(), literals: self.literals.len() }
    }

    /// The variable `variable` stands for: itself, or the one it was met with.
    fn root(&self, variable: u32) -> u32 {
        let mut at = variable;
        while let Some(VariableSlot::Same(next)) = self.slots.get(at as usize) {
            at = *next;
        }
        at
    }

    /// The variable that holds the width of the integer literal variable `variable`: the end of the width ties from its root.
    fn width_root(&self, variable: u32) -> u32 {
        let mut at = self.root(variable);
        while let Some(next) = self.width_links.get(&at) {
            at = self.root(*next);
        }
        at
    }

    /// What is known of the integer literal variable `variable`, its width read from its width root; `None` when it is a
    /// float width.
    fn integer_slot(&self, variable: u32) -> Option<IntegerSlot> {
        let VariableSlot::Integer(slot) = self.slots.get(self.root(variable) as usize)? else { return None };
        match self.slots.get(self.width_root(variable) as usize) {
            Some(VariableSlot::Integer(width)) => Some(IntegerSlot { width: width.width, caller: width.caller, ..*slot }),
            _ => Some(*slot),
        }
    }

    /// Writes what is known of the integer literal variable `variable`: its sign and values at its root, its width at its
    /// width root.
    fn store_integer(&mut self, variable: u32, slot: IntegerSlot) {
        let (root, width_root) = (self.root(variable), self.width_root(variable));
        self.slots[root as usize] = VariableSlot::Integer(slot);
        if let Some(VariableSlot::Integer(held)) = self.slots.get_mut(width_root as usize) {
            held.width = slot.width;
            held.caller = slot.caller;
        }
    }

    /// Whether every integer literal variable whose width is that of `variable` holds its values in what it is known to be.
    fn width_group_holds(&self, variable: u32) -> bool {
        if self.width_links.is_empty() {
            return self.integer_slot(variable).is_none_or(IntegerSlot::holds_its_values);
        }
        let width_root = self.width_root(variable);
        (0..self.slots.len() as u32).filter(|other| matches!(self.slots[*other as usize], VariableSlot::Integer(_)) && self.width_root(*other) == width_root).all(|other| self.integer_slot(other).is_none_or(IntegerSlot::holds_its_values))
    }

    /// The width variable a type names for the variable `variable` while nothing fixes it: the width root of an integer
    /// literal's, the variable itself for a float width.
    fn width_term(&self, variable: u32) -> ConstTerm {
        match self.integer_slot(variable) {
            Some(slot) => slot.caller.map_or_else(|| ConstTerm::Inferred(self.width_root(variable)), ConstTerm::Param),
            None => ConstTerm::Inferred(self.root(variable)),
        }
    }

    /// The float width `variable` has: the one a use fixed, or the default a `let` or the end of the body gave it.
    fn width(&self, variable: u32) -> Option<u32> {
        match self.slots.get(self.root(variable) as usize) {
            Some(VariableSlot::Settled(width)) => Some(*width),
            Some(VariableSlot::Defaulted) => Some(DEFAULT_WIDTH),
            Some(VariableSlot::Integer(_)) => self.integer_slot(variable).and_then(|slot| slot.width),
            _ => None,
        }
    }

    /// The width a use fixed `variable` to, if one has: a default is not such a width.
    fn fixed_width(&self, variable: u32) -> Option<u32> {
        match self.slots.get(self.root(variable) as usize) {
            Some(VariableSlot::Settled(width)) => Some(*width),
            Some(VariableSlot::Integer(_)) => self.integer_slot(variable).and_then(|slot| slot.width),
            _ => None,
        }
    }

    /// Fixes the float width `variable` to `width` by a use.
    fn settle(&mut self, variable: u32, width: u32) -> Result<(), LiteralConflict> {
        let root = self.root(variable);
        match self.slots[root as usize] {
            VariableSlot::Settled(own) if own == width => Ok(()),
            VariableSlot::Settled(_) | VariableSlot::Integer(_) => Err(LiteralConflict::Mismatch),
            VariableSlot::Defaulted if width == DEFAULT_WIDTH => Ok(()),
            VariableSlot::Defaulted => Err(LiteralConflict::FixedLater),
            _ => {
                self.slots[root as usize] = VariableSlot::Settled(width);
                Ok(())
            }
        }
    }

    /// Fixes the integer literal variable `variable` to the integer type `ty` by a use: its sign, and its width when `ty`
    /// writes one. A type that is no integer type is the caller's mismatch; one that does not hold the literal's values is
    /// taken all the same, for the end of the body to judge (`OutOfRange`).
    fn settle_integer(&mut self, variable: u32, ty: &CheckedType) -> Result<(), LiteralConflict> {
        match ty {
            CheckedType::Integer(width) => self.fix_integer(variable, true, Some(*width)),
            CheckedType::UnsignedInteger(width) => self.fix_integer(variable, false, Some(*width)),
            CheckedType::GenericInteger { signed, width: ConstTerm::Value(width) } => self.fix_integer(variable, *signed, u32::try_from(*width).ok()),
            // `Int<_>` whose width is another literal's width (two literals given to one `Int<M>`, or to `Int<M>` and
            // `UInt<M>`): the sign of this position, then the width both share; each literal keeps its own sign (§1.4.9)
            CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(other) } if self.integer_slot(*other).is_some() => {
                self.fix_integer(variable, *signed, None)?;
                self.join_widths(variable, *other)
            }
            // `Int<N>` of a caller's const parameter: the literal's width is that term in every instance (§1.4.9)
            CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(_) } => self.fix_integer(variable, *signed, None),
            CheckedType::GenericInteger { signed, width } => {
                self.fix_integer(variable, *signed, None)?;
                self.join_caller_width(variable, width)
            }
            CheckedType::OpenInteger(other) => self.join(variable, *other),
            _ => Ok(()),
        }
    }

    /// Fixes the sign of the integer literal variable `variable` to `signed` and, when given, its width to `width`: a sign or
    /// a width it already has otherwise is a mismatch, and a type that does not hold its values is `OutOfRange`.
    fn fix_integer(&mut self, variable: u32, signed: bool, width: Option<u32>) -> Result<(), LiteralConflict> {
        let Some(slot) = self.integer_slot(variable) else { return Err(LiteralConflict::Mismatch) };
        let fixed = slot.fixed(signed, width)?;
        self.store_integer(variable, fixed);
        if self.width_group_holds(variable) { Ok(()) } else { Err(LiteralConflict::OutOfRange) }
    }

    /// The integer type `Int<_>` or `UInt<_>` of sign `signed`, whose width is that of the integer literal variable
    /// `variable`, takes the type `other`: a literal of `other` takes it, an integer type of the same sign fixes the width, an
    /// `Int<_>` of the same sign ties the two widths. The literal `variable` keeps its own sign: the type shares only its width
    /// (§1.4.9). A type of the other sign is a mismatch; any other type is the caller's to compare.
    fn meet_integer_type(&mut self, variable: u32, signed: bool, other: &CheckedType) -> Result<(), LiteralConflict> {
        match other {
            CheckedType::OpenInteger(literal) if self.integer_slot(*literal).is_some() => self.settle_integer(*literal, &CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(variable) }),
            CheckedType::GenericInteger { signed: other_signed, width: ConstTerm::Inferred(other) } if self.integer_slot(*other).is_some() => {
                if *other_signed != signed {
                    return Err(LiteralConflict::Mismatch);
                }
                self.join_widths(variable, *other)
            }
            CheckedType::GenericInteger { signed: other_signed, width } => match width {
                _ if *other_signed != signed => Err(LiteralConflict::Mismatch),
                ConstTerm::Value(width) => u32::try_from(*width).map_or(Ok(()), |width| self.fix_width(variable, width)),
                ConstTerm::Inferred(_) => Ok(()),
                term => self.join_caller_width(variable, term),
            },
            other => match other.integer_shape() {
                Some((_, other_signed)) if other_signed != signed => Err(LiteralConflict::Mismatch),
                Some((width, _)) => self.fix_width(variable, width),
                None => Ok(()),
            },
        }
    }

    /// Fixes the width of the integer literal variable `variable`, and of every variable whose width is tied to it, to
    /// `width`: another width already fixed, or a caller's const term the width is joined to (`N` is no number in the body of
    /// its item, §3 rule 9), is a mismatch; a type that does not hold a literal's values `OutOfRange`.
    fn fix_width(&mut self, variable: u32, width: u32) -> Result<(), LiteralConflict> {
        let Some(slot) = self.integer_slot(variable) else { return Err(LiteralConflict::Mismatch) };
        if slot.width.is_some_and(|own| own != width) || slot.caller.is_some() {
            return Err(LiteralConflict::Mismatch);
        }
        self.store_integer(variable, IntegerSlot { width: Some(width), ..slot });
        if self.width_group_holds(variable) { Ok(()) } else { Err(LiteralConflict::OutOfRange) }
    }

    /// The generic parameters of the declaration checked from now on, `parameters`; what they replace comes back, for the end
    /// of that declaration to restore.
    pub(in crate::types) fn enter_declaration(&mut self, parameters: Vec<DeclarationId>) -> Vec<DeclarationId> {
        std::mem::replace(&mut self.caller_parameters, parameters)
    }

    /// Restores the generic parameters `parameters` of the declaration around the one whose check ended.
    pub(in crate::types) fn leave_declaration(&mut self, parameters: Vec<DeclarationId>) {
        self.caller_parameters = parameters;
    }

    /// Whether `parameter` is a generic parameter of the declaration being checked, its `impl`'s among them: a name in that body,
    /// opaque there (§3 rule 9).
    pub(in crate::types) fn is_caller_parameter(&self, parameter: DeclarationId) -> bool {
        self.caller_parameters.contains(&parameter)
    }

    /// The const parameter of the declaration being checked `term` is (`N` of its own `UInt<N>`): a width a literal may share in
    /// every instance (§1.4.9). `None` for any other term, a parameter of an `impl` being weighed among them.
    fn caller_parameter(&self, term: &ConstTerm) -> Option<DeclarationId> {
        match term {
            ConstTerm::Param(parameter) if self.is_caller_parameter(*parameter) => Some(*parameter),
            _ => None,
        }
    }

    /// Ties the width of the integer literal variable `variable`, and of every variable whose width is tied to it, to the const
    /// term `caller` when it is a parameter of the declaration being checked (`N` of a caller's `UInt<N>`): the literal has that
    /// width in every instance, and is judged in it there (§1.4.9). A width already fixed, or another parameter, is a mismatch;
    /// a term of another item is the caller's to compare.
    fn join_caller_width(&mut self, variable: u32, caller: &ConstTerm) -> Result<(), LiteralConflict> {
        let Some(slot) = self.integer_slot(variable) else { return Err(LiteralConflict::Mismatch) };
        let Some(caller) = self.caller_parameter(caller) else { return Ok(()) };
        let tied = slot.with_caller(Some(caller))?;
        self.store_integer(variable, tied);
        Ok(())
    }

    /// Ties the widths of the integer literal variables `first` and `second`, each keeping its own sign (§1.4.9): one width
    /// from now on, the one either had; two different widths are a mismatch.
    fn join_widths(&mut self, first: u32, second: u32) -> Result<(), LiteralConflict> {
        let (first_root, second_root) = (self.width_root(first), self.width_root(second));
        if first_root == second_root {
            return Ok(());
        }
        let (Some(one), Some(other)) = (self.integer_slot(first), self.integer_slot(second)) else { return Err(LiteralConflict::Mismatch) };
        if matches!((one.width, other.width), (Some(own), Some(theirs)) if own != theirs) {
            return Err(LiteralConflict::Mismatch);
        }
        let widened = IntegerSlot { width: one.width.or(other.width), caller: None, ..one };
        let tied = widened.with_caller(one.caller)?.with_caller(other.caller)?;
        self.width_links.insert(second_root, first_root);
        self.store_integer(first, tied);
        if self.width_group_holds(first) { Ok(()) } else { Err(LiteralConflict::OutOfRange) }
    }

    /// Makes `first` and `second` one variable, which keeps what either is.
    fn join(&mut self, first: u32, second: u32) -> Result<(), LiteralConflict> {
        let (first, second) = (self.root(first), self.root(second));
        if first == second {
            return Ok(());
        }
        match (self.slots[first as usize], self.slots[second as usize]) {
            (VariableSlot::Integer(_), VariableSlot::Integer(_)) => {
                let (Some(one), Some(other)) = (self.integer_slot(first), self.integer_slot(second)) else { return Err(LiteralConflict::Mismatch) };
                let joined = one.joined(other)?;
                let (first_width, second_width) = (self.width_root(first), self.width_root(second));
                if first_width != second_width {
                    self.width_links.insert(second_width, first_width);
                }
                self.slots[second as usize] = VariableSlot::Same(first);
                self.store_integer(first, joined);
                if self.width_group_holds(first) { Ok(()) } else { Err(LiteralConflict::OutOfRange) }
            }
            // an integer literal is no float (§1.4.3)
            (VariableSlot::Integer(_), _) | (_, VariableSlot::Integer(_)) => Err(LiteralConflict::Mismatch),
            (VariableSlot::Open, _) => {
                self.slots[first as usize] = VariableSlot::Same(second);
                Ok(())
            }
            (_, VariableSlot::Open) => {
                self.slots[second as usize] = VariableSlot::Same(first);
                Ok(())
            }
            (VariableSlot::Settled(one), VariableSlot::Settled(other)) if one != other => Err(LiteralConflict::Mismatch),
            // two widths a use fixed alike are one
            (VariableSlot::Settled(_), VariableSlot::Settled(_)) => {
                self.slots[second as usize] = VariableSlot::Same(first);
                Ok(())
            }
            (VariableSlot::Settled(width), _) | (_, VariableSlot::Settled(width)) if width != DEFAULT_WIDTH => Err(LiteralConflict::FixedLater),
            // a width a use fixed stays fixed: the defaulted one joins it
            (VariableSlot::Settled(_), _) => {
                self.slots[second as usize] = VariableSlot::Same(first);
                Ok(())
            }
            _ => {
                self.slots[first as usize] = VariableSlot::Same(second);
                Ok(())
            }
        }
    }

    /// A value of type `found` takes the type `wanted`: each open literal type of either meets the type at the same place in the
    /// other, so a use fixes the literal it carries. The first conflict, when they do not agree.
    pub(in crate::types) fn meet(&mut self, found: &CheckedType, wanted: &CheckedType) -> Result<(), LiteralConflict> {
        match (found, wanted) {
            (CheckedType::OpenInteger(variable), other) | (other, CheckedType::OpenInteger(variable)) if self.integer_slot(*variable).is_some() => self.settle_integer(*variable, other),
            (CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(variable) }, other) | (other, CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(variable) }) if self.integer_slot(*variable).is_some() => self.meet_integer_type(*variable, *signed, other),
            (CheckedType::GenericFloat { width: ConstTerm::Inferred(first) }, CheckedType::GenericFloat { width: ConstTerm::Inferred(second) }) => self.join(*first, *second),
            (CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) }, other) | (other, CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) }) => other.float_width().map_or(Ok(()), |width| self.settle(*variable, width)),
            (CheckedType::Array(found, _), CheckedType::Array(wanted, _)) => self.meet(found, wanted),
            (CheckedType::Range { element: found, .. }, CheckedType::Range { element: wanted, .. }) | (CheckedType::Iterator { element: found, .. }, CheckedType::Iterator { element: wanted, .. }) => self.meet(found, wanted),
            (CheckedType::Tuple(found), CheckedType::Tuple(wanted)) if found.len() == wanted.len() => Self::first_conflict(found.iter().zip(wanted).map(|(found, wanted)| self.meet(found, wanted)).collect()),
            (CheckedType::Fn(found, found_result, _), CheckedType::Fn(wanted, wanted_result, _)) if found.len() == wanted.len() => {
                let mut met: Vec<Result<(), LiteralConflict>> = found.iter().zip(wanted).map(|(found, wanted)| self.meet(found, wanted)).collect();
                met.push(self.meet(found_result, wanted_result));
                Self::first_conflict(met)
            }
            (CheckedType::Struct(found), CheckedType::Struct(wanted)) | (CheckedType::Enum(found), CheckedType::Enum(wanted)) if found.declaration == wanted.declaration => {
                Self::first_conflict(found.arguments.iter().zip(&wanted.arguments).map(|pair| self.meet_argument(pair)).collect())
            }
            _ => Ok(()),
        }
    }

    /// The first conflict of the parts met, each part met whatever the others gave.
    fn first_conflict(met: Vec<Result<(), LiteralConflict>>) -> Result<(), LiteralConflict> {
        met.into_iter().collect()
    }

    /// Whether `met` agrees: no conflict, or only an integer literal's value that its type does not hold, which the end of the
    /// body judges (`E0909`).
    fn agrees(met: Result<(), LiteralConflict>) -> bool {
        matches!(met, Ok(()) | Err(LiteralConflict::OutOfRange))
    }

    /// [`LiteralVariables::meet`] of two generic arguments: a type with a type, an open width with a width.
    fn meet_argument(&mut self, pair: (&GenericValue, &GenericValue)) -> Result<(), LiteralConflict> {
        match pair {
            (GenericValue::Type(found), GenericValue::Type(wanted)) => self.meet(found, wanted),
            // a width that is an integer literal's ties the width alone, never the sign (§1.4.9)
            (GenericValue::Const(ConstTerm::Inferred(first)), GenericValue::Const(ConstTerm::Inferred(second))) if self.integer_slot(*first).is_some() && self.integer_slot(*second).is_some() => self.join_widths(*first, *second),
            (GenericValue::Const(ConstTerm::Inferred(first)), GenericValue::Const(ConstTerm::Inferred(second))) => self.join(*first, *second),
            (GenericValue::Const(ConstTerm::Inferred(variable)), GenericValue::Const(ConstTerm::Value(width))) | (GenericValue::Const(ConstTerm::Value(width)), GenericValue::Const(ConstTerm::Inferred(variable))) if self.integer_slot(*variable).is_some() => u32::try_from(*width).map_or(Ok(()), |width| self.fix_width(*variable, width)),
            (GenericValue::Const(ConstTerm::Inferred(variable)), GenericValue::Const(ConstTerm::Value(width))) | (GenericValue::Const(ConstTerm::Value(width)), GenericValue::Const(ConstTerm::Inferred(variable))) => u32::try_from(*width).map_or(Ok(()), |width| self.settle(*variable, width)),
            // a literal's width given a caller's const term shares it (§1.4.9)
            (GenericValue::Const(ConstTerm::Inferred(variable)), GenericValue::Const(term @ (ConstTerm::Param(_) | ConstTerm::Expression(_) | ConstTerm::Placed(_) | ConstTerm::Width(_)))) | (GenericValue::Const(term @ (ConstTerm::Param(_) | ConstTerm::Expression(_) | ConstTerm::Placed(_) | ConstTerm::Width(_))), GenericValue::Const(ConstTerm::Inferred(variable))) if self.integer_slot(*variable).is_some() => self.join_caller_width(*variable, term),
            _ => Ok(()),
        }
    }

    /// Whether a value of type `given`, read as a choice reads it, may be of the type `wanted` once the open integer types in it
    /// are fixed: each meets the integer type at the same place in `wanted` without contradicting what a use fixed, and that
    /// type holds the values its literals are written with (§1.4.2). Nothing is written; the rest of the two types is the
    /// caller's to compare.
    pub(in crate::types) fn admits(&self, given: &CheckedType, wanted: &CheckedType) -> bool {
        match (given, wanted) {
            (CheckedType::OpenInteger(variable), other) => self.integer_slot(*variable).is_none_or(|slot| self.slot_admits(slot, other)),
            (CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(variable) }, other) => self.integer_slot(*variable).is_none_or(|slot| self.slot_admits(slot.read_with_sign(*signed), other)),
            (CheckedType::Array(given, _), CheckedType::Array(wanted, _)) | (CheckedType::Range { element: given, .. }, CheckedType::Range { element: wanted, .. }) | (CheckedType::Iterator { element: given, .. }, CheckedType::Iterator { element: wanted, .. }) => self.admits(given, wanted),
            (CheckedType::Tuple(given), CheckedType::Tuple(wanted)) => given.iter().zip(wanted).all(|(given, wanted)| self.admits(given, wanted)),
            (CheckedType::Struct(given), CheckedType::Struct(wanted)) | (CheckedType::Enum(given), CheckedType::Enum(wanted)) if given.declaration == wanted.declaration => given.arguments.iter().zip(&wanted.arguments).all(|pair| match pair {
                (GenericValue::Type(given), GenericValue::Type(wanted)) => self.admits(given, wanted),
                _ => true,
            }),
            _ => true,
        }
    }

    /// Whether `slot` met with the integer variable `other` agrees and holds the values of both (any values while a choice skips
    /// them); a variable that is no integer's is the caller's to judge.
    fn joins_holding(&self, slot: IntegerSlot, other: u32) -> bool {
        self.integer_slot(other).is_none_or(|other| slot.joined(other).is_ok_and(|joined| self.values_skipped || joined.holds_its_values()))
    }

    /// The one rule of a literal whose values no candidate holds (§1.4.9): `weigh` run as the literals' values weigh now, and
    /// when `taken` says it took nothing, `found` holds an open integer literal and no choice around it is already skipping, run
    /// again with the values skipped: the literal is weighed by its type alone, never a veto of every candidate.
    pub(in crate::types) fn weighed_by_type_when_untaken<C: HoldsLiterals, R>(context: &mut C, found: &[CheckedType], mut weigh: impl FnMut(&mut C) -> R, taken: impl Fn(&R) -> bool) -> R {
        let weighed = weigh(context);
        let literals = context.literals();
        if taken(&weighed) || literals.values_skipped || !found.iter().any(|ty| literals.holds_open_integer(ty)) {
            return weighed;
        }
        context.literals().values_skipped = true;
        let by_type = weigh(context);
        context.literals().values_skipped = false;
        by_type
    }

    /// The one tie-break of the integer default (§1.4.2): of the alternatives `taking` that each take values of the types
    /// `found`, the one `takes` takes with every open integer literal of `found` read as the default `i32`, when two or more
    /// take them and exactly one takes that; `taking` itself otherwise.
    pub(in crate::types) fn by_the_integer_default<C: HoldsLiterals, T: Clone>(context: &mut C, found: &[CheckedType], taking: Vec<T>, mut takes: impl FnMut(&mut C, &[CheckedType], &T) -> bool) -> Vec<T> {
        if taking.len() < 2 {
            return taking;
        }
        let literals = context.literals();
        let read: Vec<Option<CheckedType>> = found.iter().map(|ty| literals.integers_at_default(ty)).collect();
        if read.iter().all(Option::is_none) {
            return taking;
        }
        let defaulted: Vec<CheckedType> = read.into_iter().zip(found).map(|(read, ty)| read.unwrap_or_else(|| literals.read_for_choice(ty))).collect();
        let by_default: Vec<T> = taking.iter().filter(|alternative| takes(context, &defaulted, alternative)).cloned().collect();
        if by_default.len() == 1 { by_default } else { taking }
    }

    /// Whether `ty` holds an open integer type: what a choice that no candidate takes weighs again, its literals skipped.
    pub(in crate::types) fn holds_open_integer(&self, ty: &CheckedType) -> bool {
        self.read_for_choice(ty).inferred_widths().into_iter().any(|variable| self.integer_slot(variable).is_some())
    }

    /// Whether an integer literal variable known as `slot` may be of the type `other` (`admits`).
    fn slot_admits(&self, slot: IntegerSlot, other: &CheckedType) -> bool {
        match other {
            CheckedType::Integer(width) => slot.may_be(true, Some(*width), self.values_skipped),
            CheckedType::UnsignedInteger(width) => slot.may_be(false, Some(*width), self.values_skipped),
            CheckedType::GenericInteger { signed, width: ConstTerm::Value(width) } => slot.may_be(*signed, u32::try_from(*width).ok(), self.values_skipped),
            // a width another literal holds is shared, never its sign (§1.4.9)
            CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(other) } if self.integer_slot(*other).is_some() => {
                let shared = self.integer_slot(*other).and_then(|other| other.width);
                slot.width.zip(shared).is_none_or(|(own, theirs)| own == theirs) && slot.may_be(*signed, shared.or(slot.width), self.values_skipped)
            }
            CheckedType::GenericInteger { signed, width: ConstTerm::Inferred(_) } => slot.may_be(*signed, None, self.values_skipped),
            // a caller's const term: the literal may share it unless a width of its own or another term is fixed (§1.4.9)
            CheckedType::GenericInteger { signed, width } => self.caller_parameter(width).is_none_or(|caller| slot.with_caller(Some(caller)).is_ok()) && slot.may_be(*signed, None, self.values_skipped),
            CheckedType::OpenInteger(other) => self.joins_holding(slot, *other),
            _ => true,
        }
    }

    /// Gives every open float width of `ty` the default width `f64` (§1.4.2): a `let` with no type takes its initializer's type,
    /// a later use does not fix it (§1.4.4), and a rule that needs the type reads it. An integer literal's type stays open: a
    /// later use fixes it (§1.4.4). Whether `ty` had such a width.
    pub(in crate::types) fn default_in(&mut self, ty: &CheckedType) -> bool {
        let open: Vec<u32> = ty.inferred_widths().into_iter().map(|variable| self.root(variable)).filter(|root| self.slots[*root as usize] == VariableSlot::Open).collect();
        for root in &open {
            self.slots[*root as usize] = VariableSlot::Defaulted;
        }
        !open.is_empty()
    }

    /// The variables as they would be had no `let` defaulted a width of `ty`: each such width open again. What a refusal asks
    /// to tell a later use that needs another float type (`E0181`, §1.4.4) from a use nothing could fix. `None` when `ty`
    /// holds no defaulted width.
    pub(in crate::types) fn reopened(&self, ty: &CheckedType) -> Option<Self> {
        let defaulted: Vec<u32> = ty.inferred_widths().into_iter().map(|variable| self.root(variable)).filter(|root| self.slots[*root as usize] == VariableSlot::Defaulted).collect();
        if defaulted.is_empty() {
            return None;
        }
        let mut reopened = self.clone();
        for root in defaulted {
            reopened.slots[root as usize] = VariableSlot::Open;
        }
        Some(reopened)
    }

    /// The type a binding takes from `ty`, the type of the value it is bound to (a `let`, or a name a pattern binds): what
    /// is known of it, each float literal's width nothing fixed given its default `f64` (§1.4.2); an integer literal's type stays
    /// open. A later use that needs another float type is `E0181`; a later use fixes the integer literal (§1.4.4).
    pub(in crate::types) fn bound(&mut self, ty: &CheckedType) -> CheckedType {
        let ty = self.resolved(ty);
        self.default_in(&ty);
        ty
    }

    /// `ty` where a rule reads its type and nothing fixed a float literal's width in it: each such width has its default
    /// `f64` (§1.4.2).
    pub(in crate::types) fn defaulted(&mut self, ty: &CheckedType) -> CheckedType {
        self.default_in(ty);
        self.with_widths(ty)
    }

    /// Whether a value of type `found` is of the type `wanted`, which a rule requires: equal, once each literal's open type in
    /// either meets the type at the same place in the other (§1.4.4). The one test of a type against a required one, so an open
    /// type is met, never compared. A refusal fixes nothing: a part that met before another one was refused is open again.
    pub(in crate::types) fn takes(&mut self, found: &CheckedType, wanted: &CheckedType) -> bool {
        if found == wanted {
            return true;
        }
        let before = self.held_variables();
        let taken = Self::agrees(self.meet(found, wanted)) && self.with_widths(found) == self.with_widths(wanted);
        if !taken {
            self.restore(before);
        }
        taken
    }

    /// What a `meet` may write, as it is now. An open type is of a variable of a declaration being checked, and so is each
    /// variable tied to it.
    fn held_variables(&self) -> HeldVariables {
        HeldVariables { slots: self.open.iter().map(|variable| (*variable, self.slots[*variable as usize])).collect(), width_links: self.width_links.clone() }
    }

    /// Undoes every `meet` made since `held` was read.
    fn restore(&mut self, held: HeldVariables) {
        for (variable, slot) in held.slots {
            self.slots[variable as usize] = slot;
        }
        self.width_links = held.width_links;
    }

    /// Gives every variable made since `mark` that no use fixed its default, `f64` or `i32` (§1.4.2): the end of the body, where
    /// inference stops (§1.4.4). The literals typed since `mark`, each with the type it settled to.
    pub(in crate::types) fn close(&mut self, mark: LiteralMark) -> Vec<(OpenLiteral, CheckedType)> {
        for variable in mark.variables..self.slots.len() {
            let root = self.root(variable as u32) as usize;
            match self.slots[root] {
                VariableSlot::Open => self.slots[root] = VariableSlot::Settled(DEFAULT_WIDTH),
                VariableSlot::Integer(_) => {
                    if let Some(slot) = self.integer_slot(root as u32) {
                        self.store_integer(root as u32, slot.defaulted());
                    }
                }
                _ => {}
            }
        }
        for variable in self.open.split_off(&(mark.variables as u32)) {
            let (width, integer) = self.settled_variable(variable);
            self.closed.borrow_mut().hold(variable, width, integer);
        }
        let literals = self.literals.split_off(mark.literals.min(self.literals.len()));
        for literal in &literals {
            self.integer_literals.remove(&(literal.file, literal.span));
        }
        literals.into_iter().filter_map(|literal| {
            let ty = match self.integer_slot(literal.variable) {
                Some(slot) => slot.known_type(self.root(literal.variable), self.width_root(literal.variable)),
                None => self.width(literal.variable).and_then(CheckedType::float)?,
            };
            Some((literal, ty))
        }).collect()
    }

    /// `ty` with every variable a use fixed replaced by what it is and every other by the variable it stands for: what is
    /// known of it now. A width a `let` defaulted stays a variable, so a later use that needs another is told (`E0181`).
    pub(in crate::types) fn resolved(&self, ty: &CheckedType) -> CheckedType {
        let variables = ty.inferred_widths();
        if variables.is_empty() {
            return ty.clone();
        }
        let mut substitution = Substitution::new();
        for variable in variables {
            let term = self.fixed_width(variable).map_or_else(|| self.width_term(variable), |width| ConstTerm::Value(i128::from(width)));
            substitution.bind_width(variable, term);
            if let Some(slot) = self.integer_slot(variable) {
                substitution.bind_integer(variable, slot.known_type(self.root(variable), self.width_root(variable)));
            }
        }
        substitution.apply(ty)
    }

    /// `ty` as a choice among alternatives reads it (two `Lift` impls, the parts that narrow them, the impls of an operator, of
    /// a method or of a bound): a width a use fixed, or a `let` or a pattern gave its default `f64` (§1.4.2), is that float
    /// type; a literal's open type nothing fixed stays open, and fits every type of its kind its values fit.
    pub(in crate::types) fn read_for_choice(&self, ty: &CheckedType) -> CheckedType {
        self.with_widths(ty)
    }

    /// `ty` as a choice reads it, each integer literal's open type read as its default `i32` (§1.4.2): the reading by which two
    /// `impl`s that both take the literal are told apart. `None` when `ty` holds no open integer type.
    pub(in crate::types) fn integers_at_default(&self, ty: &CheckedType) -> Option<CheckedType> {
        let read = self.read_for_choice(ty);
        let open: Vec<u32> = read.inferred_widths().into_iter().filter(|variable| self.integer_slot(*variable).is_some()).collect();
        if open.is_empty() {
            return None;
        }
        let mut substitution = Substitution::new();
        for variable in open {
            let Some(slot) = self.integer_slot(variable) else { continue };
            let defaulted = slot.defaulted();
            substitution.bind_width(variable, ConstTerm::Value(i128::from(defaulted.width.unwrap_or(DEFAULT_INTEGER_WIDTH))));
            substitution.bind_integer(variable, defaulted.known_type(variable, variable));
        }
        Some(substitution.apply(&read))
    }

    /// The types an `impl` that takes `ty` may be found by (`ty` as a choice reads it, then with its open types each one type of
    /// their kind): what gathers the candidate `impl`s of a choice, never what decides it (`takes_as`, `choose`). `None` when
    /// nothing in `ty` is open: there is nothing to choose.
    pub(in crate::types) fn lookups(&self, ty: &CheckedType) -> Option<Vec<CheckedType>> {
        self.lookup_readings(ty).map(|readings| readings.into_iter().map(|(reading, _)| reading).collect())
    }

    /// `lookups`, each type with the substitution that reads `ty` as it (none for `ty` as a choice reads it, then one float
    /// type for every open float width, then one integer type for every open integer type that may be it): what else the
    /// choice reads under the same types, the arguments a bound asks of the trait (`T: PartialEq` asks `PartialEq<T>`), is
    /// read by it too.
    pub(in crate::types) fn lookup_readings(&self, ty: &CheckedType) -> Option<Vec<(CheckedType, Substitution)>> {
        let read = self.read_for_choice(ty);
        let open = read.inferred_widths();
        if open.is_empty() {
            return None;
        }
        let (integers, floats): (Vec<u32>, Vec<u32>) = open.into_iter().partition(|variable| self.integer_slot(*variable).is_some());
        let float_readings = FLOAT_WIDTHS.iter().filter(|_| !floats.is_empty()).map(|width| {
            let mut substitution = Substitution::new();
            for variable in &floats {
                substitution.bind_width(*variable, ConstTerm::Value(i128::from(*width)));
            }
            substitution
        });
        let integer_types = [true, false].into_iter().flat_map(|signed| INTEGER_WIDTHS.into_iter().map(move |width| (signed, width)));
        let integer_readings = integer_types.filter_map(|(signed, width)| {
            let mut substitution = Substitution::new();
            for variable in &integers {
                if self.integer_slot(*variable).is_some_and(|slot| slot.may_be(signed, Some(width), self.values_skipped)) {
                    substitution.bind_width(*variable, ConstTerm::Value(i128::from(width)));
                    substitution.bind_integer(*variable, if signed { CheckedType::Integer(width) } else { CheckedType::UnsignedInteger(width) });
                }
            }
            (substitution != Substitution::new()).then_some(substitution)
        });
        let readings = float_readings.chain(integer_readings).map(|substitution| (substitution.apply(&read), substitution));
        Some(std::iter::once((read.clone(), Substitution::new())).chain(readings).collect())
    }

    /// Whether an `impl` whose self type, its parameters learned from `ty`, is `own` takes `ty`: the open types of `ty` unified
    /// with `own` as inference variables, in a copy of the table (a width `own` writes fixes one, a parameter `own` writes twice
    /// ties two, an integer type must hold the literal's values), and the two types then equal. Linear in the type; nothing is
    /// written.
    pub(in crate::types) fn takes_as(&self, ty: &CheckedType, own: &CheckedType) -> bool {
        let read = self.read_for_choice(ty);
        // with no literal open on either side a meet writes nothing and conflicts with nothing: no copy of the table is needed
        if read.inferred_widths().is_empty() && own.inferred_widths().is_empty() {
            return read.fits(own);
        }
        #[cfg(test)]
        TrialCopies::add();
        let mut trial = self.clone();
        let met = trial.meet(&read, own);
        let agreed = met.is_ok() || (self.values_skipped && matches!(met, Err(LiteralConflict::OutOfRange)));
        agreed && trial.with_widths(&read).fits(&trial.with_widths(own))
    }

    /// `ty` read with every open type given its default, `f64` or `i32` (§1.4.2): what a choice no `impl` takes names.
    fn default_reading(&self, ty: &CheckedType) -> CheckedType {
        let read = self.integers_at_default(ty).unwrap_or_else(|| self.read_for_choice(ty));
        let mut substitution = Substitution::new();
        for variable in read.inferred_widths() {
            substitution.bind_width(variable, ConstTerm::Value(i128::from(DEFAULT_WIDTH)));
        }
        substitution.apply(&read)
    }

    /// The one choice among `impl`s of a literal's open type (of a method, of a bound, of a trait called by its path): `taking`
    /// holds, for each `impl` that takes `ty` (`takes_as`), the self type it reads `ty` as. One `impl` is the type: `ty` meets
    /// its self type here, the one write of a choice, so what it fixes is settled and what it leaves generic stays open, tied
    /// as its parameters tie it; the literal, the values made of it and the elaboration all read that. Two that take an open
    /// integer type are told apart by its default `i32`, when exactly one of them takes that (§1.4.2). None leaves the
    /// defaults for the caller's refusal. Two left are `E0181` (§1.4.4), never the first or the default.
    pub(in crate::types) fn choose(&mut self, ty: &CheckedType, taking: Vec<CheckedType>) -> WidthChoice {
        let mut taking = Self::by_the_integer_default(self, std::slice::from_ref(ty), taking, |literals, defaulted, own| literals.takes_as(&defaulted[0], own));
        match taking.len() {
            0 => WidthChoice::Untaken(self.default_reading(ty)),
            1 => {
                let own = taking.remove(0);
                let read = self.read_for_choice(ty);
                // `takes_as` met the two in a copy without a conflict: the same meet here cannot conflict
                let _agreed = self.meet(&read, &own);
                WidthChoice::Chosen(self.with_widths(&read))
            }
            _ => WidthChoice::Several(taking.iter().map(|own| self.with_widths(own)).collect()),
        }
    }

    /// `ty` with every variable that is known, a float width's default included, replaced by what it is: what a rule that
    /// reads the type sees.
    pub(in crate::types) fn with_widths(&self, ty: &CheckedType) -> CheckedType {
        let variables = ty.inferred_widths();
        if variables.is_empty() {
            return ty.clone();
        }
        self.substitution_of(variables).apply(ty)
    }

    /// The width `variable` is known to be: its number, or the variable it stands for.
    fn term(&self, variable: u32) -> ConstTerm {
        match self.width(variable) {
            Some(width) => ConstTerm::Value(i128::from(width)),
            None => self.width_term(variable),
        }
    }

    /// The substitution that replaces each of `variables` by what it is known to be.
    fn substitution_of(&self, variables: Vec<u32>) -> Substitution {
        let mut substitution = Substitution::new();
        for variable in variables {
            substitution.bind_width(variable, self.term(variable));
            if let Some(slot) = self.integer_slot(variable) {
                substitution.bind_integer(variable, slot.known_type(self.root(variable), self.width_root(variable)));
            }
        }
        substitution
    }

    /// [`LiteralVariables::settled`] as it would be had `open` taken the type `wanted`; nothing is written.
    pub(in crate::types) fn settled_with(&mut self, open: &CheckedType, wanted: &CheckedType) -> Substitution {
        let before = self.held_variables();
        let _met = self.meet(open, wanted);
        let settled = self.settled();
        self.restore(before);
        settled
    }

    /// The substitution that replaces every variable of the check by the type it settled to, or by its default (§1.4.2) when
    /// no declaration's end reached it: what the result keeps once the check is done, no variable left.
    pub(in crate::types) fn settled(&self) -> Substitution {
        let mut substitution = Substitution::over_closed(&self.closed);
        for variable in &self.open {
            let (width, integer) = self.settled_variable(*variable);
            substitution.bind_width(*variable, width);
            if let Some(ty) = integer {
                substitution.bind_integer(*variable, ty);
            }
        }
        substitution
    }

    /// The width `variable` settled to, or its default, and, for that of an integer literal, its type.
    fn settled_variable(&self, variable: u32) -> (ConstTerm, Option<CheckedType>) {
        match self.integer_slot(variable) {
            Some(slot) => {
                let defaulted = slot.defaulted();
                let width = defaulted.caller.map_or_else(|| ConstTerm::Value(i128::from(defaulted.width.unwrap_or(DEFAULT_INTEGER_WIDTH))), ConstTerm::Param);
                (width, Some(defaulted.known_type(variable, variable)))
            }
            None => (ConstTerm::Value(i128::from(self.width(variable).unwrap_or(DEFAULT_WIDTH))), None),
        }
    }
}

impl ExpressionTyping<'_, '_> {
    /// `ty` as far as the check knows it now: each literal variable a use settled replaced by its type.
    pub(in crate::types) fn resolved(&self, ty: &CheckedType) -> CheckedType {
        self.state.literals.resolved(ty)
    }

    /// Whether the choice among the `taken` alternatives that all take arguments of the types `found` turns on a width nothing
    /// fixes: some reading of the open widths with one float type is taken by some of them and not all (`takes` counts those
    /// that take a reading). Two `impl`s that each take `1.5`, one as `f32` and one as `f64`, are open (`E0181`, §1.4.4); two that differ
    /// only by what the arguments do not reach take every reading alike (`E0164`, §3.7.8).
    pub(in crate::types) fn turns_on_open_widths(&mut self, found: &[CheckedType], taken: usize, mut takes: impl FnMut(&mut Self, &[CheckedType]) -> usize) -> bool {
        LiteralVariables::weighed_by_type_when_untaken(self, found, |this| this.turns_on_readings(found, taken, &mut takes), |turns| *turns)
    }

    /// `turns_on_open_widths` by the readings of `found` the literal table gives as it weighs values now.
    fn turns_on_readings(&mut self, found: &[CheckedType], taken: usize, takes: &mut impl FnMut(&mut Self, &[CheckedType]) -> usize) -> bool {
        let Some(readings) = self.state.literals.lookups(&CheckedType::Tuple(found.to_vec())) else { return false };
        readings.into_iter().skip(1).any(|reading| match reading {
            CheckedType::Tuple(items) => (1..taken).contains(&takes(self, &items)),
            _ => false,
        })
    }

    /// Of `alternatives` (the `Lift` impls of a position, the `impl`s of an operator or of a method), those that `fits` takes
    /// for values of the types `found`. A width a `let` or a pattern gave its default `f64` (§1.4.2) is that `f64` here, so
    /// only an `f64` alternative fits it; when none does, the open width is weighed, and the one alternative that fits it
    /// is a later use that fixes it (`E0181`, §1.4.4).
    pub(in crate::types) fn fitting<T: Clone>(&mut self, found: &[CheckedType], alternatives: &[T], mut fits: impl FnMut(&mut Self, &[CheckedType], &T) -> bool) -> Vec<T> {
        let taking = LiteralVariables::weighed_by_type_when_untaken(self, found, |this| this.taking_by_values(found, alternatives, &mut fits), |taking| !taking.is_empty());
        LiteralVariables::by_the_integer_default(self, found, taking, |this, defaulted, alternative| fits(this, defaulted, alternative))
    }

    /// The alternatives that take `found`: a width a `let` or a pattern defaulted read as its `f64` first.
    fn taking_by_values<T: Clone>(&mut self, found: &[CheckedType], alternatives: &[T], fits: &mut impl FnMut(&mut Self, &[CheckedType], &T) -> bool) -> Vec<T> {
        let defaulted: Vec<CheckedType> = found.iter().map(|ty| self.state.literals.read_for_choice(ty)).collect();
        if defaulted != found {
            let taking: Vec<T> = alternatives.iter().filter(|alternative| fits(self, &defaulted, alternative)).cloned().collect();
            if !taking.is_empty() {
                return taking;
            }
        }
        alternatives.iter().filter(|alternative| fits(self, found, alternative)).cloned().collect()
    }

    /// The value `expr`, found of type `found`, takes the type `wanted`: each open float width of either is fixed by the other
    /// (§1.4.4). A width a use already fixed otherwise is the mismatch `E0180`; a width a `let` defaulted is fixed only by
    /// this later use (`E0181`).
    pub(in crate::types) fn meet_literals(&mut self, expr: BodyExpressionId, found: &CheckedType, wanted: &CheckedType) {
        let Err(conflict) = self.state.literals.meet(found, wanted) else { return };
        let (found, wanted) = (self.state.literals.with_widths(found), self.state.literals.with_widths(wanted));
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        match conflict {
            LiteralConflict::Mismatch => self.mismatch(file, span, &wanted, &found),
            LiteralConflict::FixedLater => self.fixed_by_a_later_use(expr, &wanted),
            // the literal is judged in the type it took at the end of the body (`E0909`)
            LiteralConflict::OutOfRange => {}
        }
    }

    /// `E0181` at `expr`, of type `ty`, when a width a `let` defaulted in `ty` is what keeps `taken` from finding the type a use
    /// needs: `taken` read with that width open finds it (an `impl` for `G<f32>` takes a `G` whose field the `let` gave
    /// `f64`). The operator, the method and the bound each refuse so, naming the local (§1.4.2, §1.4.4). Whether it did.
    pub(in crate::types) fn refused_by_a_let_default(&mut self, expr: BodyExpressionId, ty: &CheckedType, taken: impl FnOnce(&mut Self) -> Option<CheckedType>) -> bool {
        let Some(reopened) = self.state.literals.reopened(ty) else { return false };
        let kept = std::mem::replace(&mut self.state.literals, reopened);
        let wanted = taken(self);
        self.state.literals = kept;
        let Some(wanted) = wanted else { return false };
        self.fixed_by_a_later_use(expr, &wanted);
        true
    }

    /// `E0181` at `expr`, whose float type a `let` gave the default `f64` and a later use would fix as the float type in
    /// `wanted` (§1.4.4): named by the local `expr` reads, when it reads one.
    fn fixed_by_a_later_use(&mut self, expr: BodyExpressionId, wanted: &CheckedType) {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let wanted = wanted.source_name(self.state.design);
        let message = match self.local_named(expr) {
            Some(name) => format!("the type of `{name}` is fixed only by a later use, as `{wanted}`: a float literal has its default type `f64` (write the literal where `{wanted}` is required, or type `{name}`, §1.4.4)"),
            None => format!("the type of this value is fixed only by a later use, as `{wanted}`: a float literal its `let` bound has its default type `f64` (write the literal where `{wanted}` is required, or type the `let`, §1.4.4)"),
        };
        self.coded(file, "E0181", span, message, "type fixed only by a later use");
    }

    /// The name of the local `expr` reads, through parentheses.
    fn local_named(&self, expr: BodyExpressionId) -> Option<String> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.local_named(*inner),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(local)) if self.state.result.locals.contains_key(&local) => self.state.design.declaration_data(local).name.as_ref().map(|name| name.text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    /// The end of a declaration's body, where inference stops (§1.4.4): every literal variable made since `mark` that no
    /// use fixed takes its default, `f64` or `i32` (§1.4.2), and each literal it types is judged in the type it settled to (`E0909`).
    pub(in crate::types) fn close_literals(&mut self, mark: LiteralMark) {
        for (literal, ty) in self.state.literals.close(mark) {
            match literal.negated {
                Some(negated) => self.check_integer_literal_range(literal.file, literal.span, &literal.raw, &ty, negated),
                None => self.check_float_literal(literal.file, literal.span, &literal.raw, &ty),
            }
        }
    }
}

/// The copies of the table [`LiteralVariables::takes_as`] made on this thread, which its tests count.
#[cfg(test)]
struct TrialCopies;

#[cfg(test)]
impl TrialCopies {
    thread_local!(static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

    /// One more copy is made.
    fn add() {
        Self::COUNT.with(|count| count.set(count.get() + 1));
    }

    /// The copies made so far.
    fn count() -> usize {
        Self::COUNT.with(std::cell::Cell::get)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_over_closed_types_copies_no_table() {
        let TwoLiterals { literals, integer, .. } = TwoLiterals::open();
        let before = TrialCopies::count();
        assert!(literals.takes_as(&CheckedType::Bool, &CheckedType::Bool));
        assert!(!literals.takes_as(&CheckedType::Bool, &CheckedType::Str));
        assert_eq!(TrialCopies::count(), before, "nothing is open, nothing is copied");
        assert!(literals.takes_as(&integer, &CheckedType::UnsignedInteger(8)));
        assert_eq!(TrialCopies::count(), before + 1);
    }

    /// A table with one float literal and one integer literal typed in it.
    struct TwoLiterals {
        /// The table.
        literals: LiteralVariables,
        /// The type of the float literal.
        float: CheckedType,
        /// The type of the integer literal.
        integer: CheckedType,
    }

    impl TwoLiterals {
        /// The table of `1.5` and `7`, nothing fixed.
        fn open() -> Self {
            let mut literals = LiteralVariables::default();
            let float = literals.float_literal(FileId(0), Span::new(0, 3), "1.5");
            let integer = literals.integer_literal(FileId(0), Span::new(5, 6), "7", (7, false));
            TwoLiterals { literals, float, integer }
        }
    }

    #[test]
    fn a_refused_takes_leaves_every_width_open() {
        let TwoLiterals { mut literals, float, integer } = TwoLiterals::open();
        let found = CheckedType::Tuple(vec![float.clone(), integer.clone(), CheckedType::Bool]);
        let wanted = CheckedType::Tuple(vec![CheckedType::F32, CheckedType::UnsignedInteger(8), CheckedType::Str]);
        assert!(!literals.takes(&found, &wanted), "a `bool` is no `str`");
        assert_eq!(literals.resolved(&float), float, "the float width is open");
        assert_eq!(literals.resolved(&integer), integer, "the integer type is open");
    }

    #[test]
    fn a_takes_that_agrees_fixes_the_width() {
        let TwoLiterals { mut literals, float, integer } = TwoLiterals::open();
        assert!(literals.takes(&float, &CheckedType::F32));
        assert!(literals.takes(&integer, &CheckedType::UnsignedInteger(8)));
        assert_eq!(literals.resolved(&float), CheckedType::F32);
        assert_eq!(literals.resolved(&integer), CheckedType::UnsignedInteger(8));
        assert!(!literals.takes(&float, &CheckedType::F64), "a use fixed it");
        assert_eq!(literals.resolved(&float), CheckedType::F32);
    }
}
