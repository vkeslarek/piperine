//! The width of an unsuffixed float literal is an inference variable (§1.4.2, §1.4.4): `1.5` has the type `Float<_>` until a
//! use fixes its width, every use of the literal or of a value made of it constraining the one variable. A use that
//! requires a float type settles it; two literals that meet (the operands of `+`, the branches of an `if`, the arguments
//! of one type parameter) share one variable; a `let` with no type and the end of the body give a variable nothing fixed
//! the default `f64`. A position that may take two float types for an open variable (two `Lift` impls, §3.2.3) is `E0181`:
//! nothing in the body chooses, and no order does.

use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyExpressionKind, FileId, PomResolution};

use super::ExpressionTyping;

use crate::types::{CheckedType, ConstTerm, GenericValue, Substitution};

/// The default width of a float literal no use fixes (§1.4.2).
const DEFAULT_WIDTH: u32 = 64;

/// The widths of the float types, in the order a reading lists them.
const FLOAT_WIDTHS: [u32; 4] = [16, 32, 64, 128];

/// What one variable is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FloatSlot {
    /// No use has fixed the width yet.
    Open,
    /// The variable was met with another and is that one.
    Same(u32),
    /// A use fixed the width, or the end of the body gave it its default.
    Settled(u32),
    /// A `let` with no type gave it the default `f64` (§1.4.2): the binding has its initializer's type, and a later use that
    /// requires another float type does not fix it (`E0181`, §1.4.4). It stays a variable so every value made from the
    /// binding carries that.
    Defaulted,
}

/// Why two types did not meet (`FloatVariables::meet`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum FloatConflict {
    /// A use fixed a width another use contradicts: a mismatch (`E0180`).
    Mismatch,
    /// A width a `let` gave its default meets another float type: fixed only by a later use (`E0181`, §1.4.4).
    FixedLater,
}

/// What a choice among `impl`s made of a type with a float literal's open width (`FloatVariables::choose`). The
/// alternatives are the `impl`s, never the float types: one generic `impl` that takes several widths is one alternative.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::types) enum WidthChoice {
    /// The one `impl` that takes the type: the widths it fixes are settled, those it leaves generic stay open, tied as its
    /// parameters tie them. The type as it now reads.
    Chosen(CheckedType),
    /// No `impl` takes the type: the type read with its default `f64` (§1.4.2), which nothing takes either, for the caller's
    /// refusal; never a lookup that would take an open width as any float.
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

/// An unsuffixed float literal typed by a variable: where it is written, its text, and the variable. Its range is judged
/// against the width the variable settles to (`E0909`, A.8 rule 8).
#[derive(Debug, Clone)]
pub(in crate::types) struct OpenLiteral {
    /// The file of the literal.
    pub(in crate::types) file: FileId,
    /// Where the literal is written.
    pub(in crate::types) span: Span,
    /// The literal as written.
    pub(in crate::types) raw: String,
    /// The variable its width is.
    variable: u32,
}

/// Where a declaration's variables and literals start: what its end settles and judges.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) struct FloatMark {
    /// The first variable of the declaration.
    variables: usize,
    /// The first literal of the declaration.
    literals: usize,
}

/// The float width variables of one check and the literals they type.
#[derive(Debug, Default, Clone)]
pub(in crate::types) struct FloatVariables {
    /// Each variable by its number.
    slots: Vec<FloatSlot>,
    /// The literals typed by a variable, in the order they were typed.
    literals: Vec<OpenLiteral>,
}

impl FloatVariables {
    /// A variable no use has fixed, typing the literal `raw` written at `span` of `file`: the literal's type `Float<_>`.
    pub(in crate::types) fn literal(&mut self, file: FileId, span: Span, raw: &str) -> CheckedType {
        let variable = self.slots.len() as u32;
        self.slots.push(FloatSlot::Open);
        self.literals.push(OpenLiteral { file, span, raw: raw.to_string(), variable });
        CheckedType::open_float(variable)
    }

    /// The literal `raw` at `span` of `file` checked where the open type `ty` is required: it is typed by `ty`'s variable.
    pub(in crate::types) fn literal_of(&mut self, file: FileId, span: Span, raw: &str, ty: &CheckedType) {
        if let CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) } = ty {
            self.literals.push(OpenLiteral { file, span, raw: raw.to_string(), variable: *variable });
        }
    }

    /// Where the variables and literals made from now on start.
    pub(in crate::types) fn mark(&self) -> FloatMark {
        FloatMark { variables: self.slots.len(), literals: self.literals.len() }
    }

    /// The variable `variable` stands for: itself, or the one it was met with.
    fn root(&self, variable: u32) -> u32 {
        let mut at = variable;
        while let Some(FloatSlot::Same(next)) = self.slots.get(at as usize) {
            at = *next;
        }
        at
    }

    /// The width `variable` has: the one a use fixed, or the default a `let` or the end of the body gave it.
    fn width(&self, variable: u32) -> Option<u32> {
        match self.slots.get(self.root(variable) as usize) {
            Some(FloatSlot::Settled(width)) => Some(*width),
            Some(FloatSlot::Defaulted) => Some(DEFAULT_WIDTH),
            _ => None,
        }
    }

    /// The width a use fixed `variable` to, if one has: a default is not such a width.
    fn fixed_width(&self, variable: u32) -> Option<u32> {
        match self.slots.get(self.root(variable) as usize) {
            Some(FloatSlot::Settled(width)) => Some(*width),
            _ => None,
        }
    }

    /// Fixes `variable` to `width` by a use.
    fn settle(&mut self, variable: u32, width: u32) -> Result<(), FloatConflict> {
        let root = self.root(variable);
        match self.slots[root as usize] {
            FloatSlot::Settled(own) if own == width => Ok(()),
            FloatSlot::Settled(_) => Err(FloatConflict::Mismatch),
            FloatSlot::Defaulted if width == DEFAULT_WIDTH => Ok(()),
            FloatSlot::Defaulted => Err(FloatConflict::FixedLater),
            _ => {
                self.slots[root as usize] = FloatSlot::Settled(width);
                Ok(())
            }
        }
    }

    /// Makes `first` and `second` one variable, which keeps what either is.
    fn join(&mut self, first: u32, second: u32) -> Result<(), FloatConflict> {
        let (first, second) = (self.root(first), self.root(second));
        if first == second {
            return Ok(());
        }
        match (self.slots[first as usize], self.slots[second as usize]) {
            (FloatSlot::Open, _) => {
                self.slots[first as usize] = FloatSlot::Same(second);
                Ok(())
            }
            (_, FloatSlot::Open) => {
                self.slots[second as usize] = FloatSlot::Same(first);
                Ok(())
            }
            (FloatSlot::Settled(one), FloatSlot::Settled(other)) if one != other => Err(FloatConflict::Mismatch),
            // two widths a use fixed alike are one
            (FloatSlot::Settled(_), FloatSlot::Settled(_)) => {
                self.slots[second as usize] = FloatSlot::Same(first);
                Ok(())
            }
            (FloatSlot::Settled(width), _) | (_, FloatSlot::Settled(width)) if width != DEFAULT_WIDTH => Err(FloatConflict::FixedLater),
            // a width a use fixed stays fixed: the defaulted one joins it
            (FloatSlot::Settled(_), _) => {
                self.slots[second as usize] = FloatSlot::Same(first);
                Ok(())
            }
            _ => {
                self.slots[first as usize] = FloatSlot::Same(second);
                Ok(())
            }
        }
    }

    /// A value of type `found` takes the type `wanted`: each open width of either meets the float type at the same place in
    /// the other, so a use fixes the literal it carries. The first conflict, when the widths do not agree.
    pub(in crate::types) fn meet(&mut self, found: &CheckedType, wanted: &CheckedType) -> Result<(), FloatConflict> {
        match (found, wanted) {
            (CheckedType::GenericFloat { width: ConstTerm::Inferred(first) }, CheckedType::GenericFloat { width: ConstTerm::Inferred(second) }) => self.join(*first, *second),
            (CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) }, other) | (other, CheckedType::GenericFloat { width: ConstTerm::Inferred(variable) }) => other.float_width().map_or(Ok(()), |width| self.settle(*variable, width)),
            (CheckedType::Array(found, _), CheckedType::Array(wanted, _)) => self.meet(found, wanted),
            (CheckedType::Range { element: found, .. }, CheckedType::Range { element: wanted, .. }) | (CheckedType::Iterator { element: found, .. }, CheckedType::Iterator { element: wanted, .. }) => self.meet(found, wanted),
            (CheckedType::Tuple(found), CheckedType::Tuple(wanted)) if found.len() == wanted.len() => Self::first_conflict(found.iter().zip(wanted).map(|(found, wanted)| self.meet(found, wanted)).collect()),
            (CheckedType::Fn(found, found_result, _), CheckedType::Fn(wanted, wanted_result, _)) if found.len() == wanted.len() => {
                let mut met: Vec<Result<(), FloatConflict>> = found.iter().zip(wanted).map(|(found, wanted)| self.meet(found, wanted)).collect();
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
    fn first_conflict(met: Vec<Result<(), FloatConflict>>) -> Result<(), FloatConflict> {
        met.into_iter().collect()
    }

    /// [`FloatVariables::meet`] of two generic arguments: a type with a type, an open width with a width.
    fn meet_argument(&mut self, pair: (&GenericValue, &GenericValue)) -> Result<(), FloatConflict> {
        match pair {
            (GenericValue::Type(found), GenericValue::Type(wanted)) => self.meet(found, wanted),
            (GenericValue::Const(ConstTerm::Inferred(first)), GenericValue::Const(ConstTerm::Inferred(second))) => self.join(*first, *second),
            (GenericValue::Const(ConstTerm::Inferred(variable)), GenericValue::Const(ConstTerm::Value(width))) | (GenericValue::Const(ConstTerm::Value(width)), GenericValue::Const(ConstTerm::Inferred(variable))) => u32::try_from(*width).map_or(Ok(()), |width| self.settle(*variable, width)),
            _ => Ok(()),
        }
    }

    /// Gives every open variable of `ty` the default width `f64` (§1.4.2): a `let` with no type takes its initializer's type,
    /// a later use does not fix it (§1.4.4), and a rule that needs the type reads it. Whether `ty` had one.
    pub(in crate::types) fn default_in(&mut self, ty: &CheckedType) -> bool {
        let open: Vec<u32> = ty.inferred_widths().into_iter().map(|variable| self.root(variable)).filter(|root| self.slots[*root as usize] == FloatSlot::Open).collect();
        for root in &open {
            self.slots[*root as usize] = FloatSlot::Defaulted;
        }
        !open.is_empty()
    }

    /// The variables as they would be had no `let` defaulted a width of `ty`: each such width open again. What a refusal asks
    /// to tell a later use that needs another float type (`E0181`, §1.4.4) from a use nothing could fix. `None` when `ty`
    /// holds no defaulted width.
    pub(in crate::types) fn reopened(&self, ty: &CheckedType) -> Option<Self> {
        let defaulted: Vec<u32> = ty.inferred_widths().into_iter().map(|variable| self.root(variable)).filter(|root| self.slots[*root as usize] == FloatSlot::Defaulted).collect();
        if defaulted.is_empty() {
            return None;
        }
        let mut reopened = self.clone();
        for root in defaulted {
            reopened.slots[root as usize] = FloatSlot::Open;
        }
        Some(reopened)
    }

    /// The type a binding takes from `ty`, the type of the value it is bound to (a `let`, or a name a pattern binds): what
    /// is known of it, each float literal's width nothing fixed given its default `f64` (§1.4.2). A later use that needs
    /// another float type is `E0181` (§1.4.4).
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

    /// Whether a value of type `found` is of the type `wanted`, which a rule requires: equal, once each float literal's open
    /// width in either meets the float type at the same place in the other (§1.4.4). The one test of a type against a
    /// required one, so an open width is met, never compared.
    pub(in crate::types) fn takes(&mut self, found: &CheckedType, wanted: &CheckedType) -> bool {
        found == wanted || (self.meet(found, wanted).is_ok() && self.with_widths(found) == self.with_widths(wanted))
    }

    /// Gives every variable made since `mark` that no use fixed the default width `f64` (§1.4.2): the end of the body, where
    /// inference stops (§1.4.4). The literals typed since `mark`, each with the float type it settled to.
    pub(in crate::types) fn close(&mut self, mark: FloatMark) -> Vec<(OpenLiteral, CheckedType)> {
        for variable in mark.variables..self.slots.len() {
            let root = self.root(variable as u32) as usize;
            if self.slots[root] == FloatSlot::Open {
                self.slots[root] = FloatSlot::Settled(DEFAULT_WIDTH);
            }
        }
        let literals = self.literals.split_off(mark.literals.min(self.literals.len()));
        literals.into_iter().filter_map(|literal| {
            let ty = self.width(literal.variable).and_then(CheckedType::float)?;
            Some((literal, ty))
        }).collect()
    }

    /// `ty` with every variable a use fixed replaced by its float type and every other by the variable it stands for: what is
    /// known of it now. A width a `let` defaulted stays a variable, so a later use that needs another is told (`E0181`).
    pub(in crate::types) fn resolved(&self, ty: &CheckedType) -> CheckedType {
        let variables = ty.inferred_widths();
        if variables.is_empty() {
            return ty.clone();
        }
        let mut substitution = Substitution::new();
        for variable in variables {
            let term = self.fixed_width(variable).map_or(ConstTerm::Inferred(self.root(variable)), |width| ConstTerm::Value(i128::from(width)));
            substitution.bind_width(variable, term);
        }
        substitution.apply(ty)
    }

    /// `ty` as a choice among alternatives reads it (two `Lift` impls, the parts that narrow them, the impls of an operator, of
    /// a method or of a bound): a width a use fixed, or a `let` or a pattern gave its default `f64` (§1.4.2), is that float
    /// type; a literal's width nothing fixed stays open, and fits every float type.
    pub(in crate::types) fn read_for_choice(&self, ty: &CheckedType) -> CheckedType {
        self.with_widths(ty)
    }

    /// The types an `impl` that takes `ty` may be found by (`ty` as a choice reads it, then with every open width one float
    /// type): what gathers the candidate `impl`s of a choice, never what decides it (`takes_as`, `choose`). `None` when nothing
    /// in `ty` is open: there is nothing to choose.
    pub(in crate::types) fn lookups(&self, ty: &CheckedType) -> Option<Vec<CheckedType>> {
        self.lookup_readings(ty).map(|readings| readings.into_iter().map(|(reading, _)| reading).collect())
    }

    /// `lookups`, each type with the substitution that reads `ty` as it (none for `ty` as a choice reads it, then one float
    /// type for every open width): what else the choice reads under the same widths, the arguments a bound asks of the trait
    /// (`T: PartialEq` asks `PartialEq<T>`), is read by it too.
    pub(in crate::types) fn lookup_readings(&self, ty: &CheckedType) -> Option<Vec<(CheckedType, Substitution)>> {
        let read = self.read_for_choice(ty);
        let open = read.inferred_widths();
        if open.is_empty() {
            return None;
        }
        let uniform = FLOAT_WIDTHS.iter().map(|width| {
            let mut substitution = Substitution::new();
            for variable in &open {
                substitution.bind_width(*variable, ConstTerm::Value(i128::from(*width)));
            }
            (substitution.apply(&read), substitution)
        });
        Some(std::iter::once((read.clone(), Substitution::new())).chain(uniform).collect())
    }

    /// Whether an `impl` whose self type, its parameters learned from `ty`, is `own` takes `ty`: the open widths of `ty`
    /// unified with `own` as inference variables, in a copy of the table (a width `own` writes fixes one, a parameter `own`
    /// writes twice ties two), and the two types then equal. Linear in the type; nothing is written.
    pub(in crate::types) fn takes_as(&self, ty: &CheckedType, own: &CheckedType) -> bool {
        let read = self.read_for_choice(ty);
        let mut trial = self.clone();
        trial.meet(&read, own).is_ok() && trial.with_widths(&read).fits(&trial.with_widths(own))
    }

    /// `ty` read with every width still open given the default `f64` (§1.4.2): what a choice no `impl` takes names.
    fn default_reading(&self, ty: &CheckedType) -> CheckedType {
        let read = self.read_for_choice(ty);
        let mut substitution = Substitution::new();
        for variable in read.inferred_widths() {
            substitution.bind_width(variable, ConstTerm::Value(i128::from(DEFAULT_WIDTH)));
        }
        substitution.apply(&read)
    }

    /// The one choice of a float width among `impl`s (of a method, of a bound, of a trait called by its path): `taking` holds,
    /// for each `impl` that takes `ty` (`takes_as`), the self type it reads `ty` as. One `impl` is the type: `ty` meets its self
    /// type here, the one write of a choice, so the widths it fixes are settled and those it leaves generic stay open, tied as
    /// its parameters tie them; the literal, the values made of it and the elaboration all read that. None leaves the default
    /// `f64` for the caller's refusal. Two are `E0181` (§1.4.4), never the first or the default.
    pub(in crate::types) fn choose(&mut self, ty: &CheckedType, mut taking: Vec<CheckedType>) -> WidthChoice {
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

    /// `ty` with every variable that has a width, its default included, replaced by its float type: what a rule that reads
    /// the type sees.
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
            None => ConstTerm::Inferred(self.root(variable)),
        }
    }

    /// The substitution that replaces each of `variables` by what it is known to be.
    fn substitution_of(&self, variables: Vec<u32>) -> Substitution {
        let mut substitution = Substitution::new();
        for variable in variables {
            substitution.bind_width(variable, self.term(variable));
        }
        substitution
    }

    /// The substitution that replaces every variable of the check by the width it settled to: what the result keeps once the
    /// check is done, no variable left.
    pub(in crate::types) fn settled(&self) -> Substitution {
        self.substitution_of((0..self.slots.len() as u32).collect())
    }
}

impl ExpressionTyping<'_, '_> {
    /// `ty` as far as the check knows it now: each float width variable a use settled replaced by its float type.
    pub(in crate::types) fn resolved(&self, ty: &CheckedType) -> CheckedType {
        self.state.floats.resolved(ty)
    }

    /// Whether the choice among the `taken` alternatives that all take arguments of the types `found` turns on a width nothing
    /// fixes: some reading of the open widths with one float type is taken by some of them and not all (`takes` counts those
    /// that take a reading). Two `impl`s that each take `1.5`, one as `f32` and one as `f64`, are open (`E0181`, §1.4.4); two that differ
    /// only by what the arguments do not reach take every reading alike (`E0164`, §3.7.8).
    pub(in crate::types) fn turns_on_open_widths(&mut self, found: &[CheckedType], taken: usize, mut takes: impl FnMut(&mut Self, &[CheckedType]) -> usize) -> bool {
        let Some(readings) = self.state.floats.lookups(&CheckedType::Tuple(found.to_vec())) else { return false };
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
        let defaulted: Vec<CheckedType> = found.iter().map(|ty| self.state.floats.read_for_choice(ty)).collect();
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
    pub(in crate::types) fn meet_floats(&mut self, expr: BodyExpressionId, found: &CheckedType, wanted: &CheckedType) {
        let Err(conflict) = self.state.floats.meet(found, wanted) else { return };
        let (found, wanted) = (self.state.floats.with_widths(found), self.state.floats.with_widths(wanted));
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        match conflict {
            FloatConflict::Mismatch => self.mismatch(file, span, &wanted, &found),
            FloatConflict::FixedLater => self.fixed_by_a_later_use(expr, &wanted),
        }
    }

    /// `E0181` at `expr`, of type `ty`, when a width a `let` defaulted in `ty` is what keeps `taken` from finding the type a use
    /// needs: `taken` read with that width open finds it (an `impl` for `G<f32>` takes a `G` whose field the `let` gave
    /// `f64`). The operator, the method and the bound each refuse so, naming the local (§1.4.2, §1.4.4). Whether it did.
    pub(in crate::types) fn refused_by_a_let_default(&mut self, expr: BodyExpressionId, ty: &CheckedType, taken: impl FnOnce(&mut Self) -> Option<CheckedType>) -> bool {
        let Some(reopened) = self.state.floats.reopened(ty) else { return false };
        let kept = std::mem::replace(&mut self.state.floats, reopened);
        let wanted = taken(self);
        self.state.floats = kept;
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

    /// The end of a declaration's body, where inference stops (§1.4.4): every float width variable made since `mark` that no
    /// use fixed takes the default `f64` (§1.4.2), and each literal it types is judged in the width it settled to (`E0909`).
    pub(in crate::types) fn close_float_literals(&mut self, mark: FloatMark) {
        for (literal, ty) in self.state.floats.close(mark) {
            self.check_float_literal(literal.file, literal.span, &literal.raw, &ty);
        }
    }
}
