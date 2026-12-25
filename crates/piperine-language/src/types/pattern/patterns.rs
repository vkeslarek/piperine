//! One pattern against a value of a known type (§1.6): what it covers, and the names it binds
//! with their types. Literal, range, path, `Some(p)`, binding, `name @ p` and or-patterns here;
//! tuple, struct, variant and array patterns in `aggregate_patterns.rs`.
//!
//! An identifier pattern that resolves to a unit variant or a constant is a path and binds
//! nothing (§1 rule 14); one that resolves to nothing binds, at any depth (§1.6.2).

use crate::refusal::RefusedForm;
use crate::msl::Span;
use crate::pom::{BlockNode, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, LiteralKind, Name, PatternId, BodyPatternKind, PomResolution, SyntaxUnaryOperator};

use super::PatternTyping;
use super::cover::{Coverage, Covers, IntegerDomain};
use crate::types::{Callee, CheckedType};

/// One name a pattern binds, with its type.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PatternBound {
    pub(super) name: String,
    pub(super) value_type: CheckedType,
}

impl PatternBound {
    /// The name `name` bound to a value of type `ty`.
    pub(super) fn new(name: String, ty: CheckedType) -> Self {
        PatternBound { name, value_type: ty }
    }
}

/// What matching one pattern against a value covers of it and binds.
#[derive(Debug, Clone)]
pub(in crate::types) struct Matched {
    pub(in crate::types) covers: Vec<Covers>,
    pub(super) bound: Vec<PatternBound>,
}

impl Matched {
    /// A pattern that binds nothing and covers `covers`.
    pub(super) fn covering(covers: Covers) -> Self {
        Matched { covers: vec![covers], bound: Vec::new() }
    }

    /// A pattern covering the alternatives `covers` and binding `bound`.
    pub(super) fn new(covers: Vec<Covers>, bound: Vec<PatternBound>) -> Self {
        Matched { covers, bound }
    }
}

/// The value of a literal bound of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
enum PatternNumber {
    Integer(i128),
    Float(f64),
}

impl PatternTyping<'_, '_> {
    /// What pattern `pat` covers of a scrutinee of type `scrut`, its bindings typed. `None` after
    /// a diagnostic, the names it would have bound then poisoned so that a read of one says nothing more.
    pub(in crate::types) fn pattern(&mut self, file: FileId, pat: PatternId, scrut: &CheckedType) -> Option<Matched> {
        let matched = self.part(file, pat, scrut)?;
        // a name a pattern binds is a local as a `let`'s is (§1.4.4): a float literal no alternative fixed has its default
        for bound in &matched.bound {
            self.state.literals.bound(&bound.value_type);
        }
        Some(matched)
    }

    /// [`PatternTyping::pattern`] of a pattern or a part of one, a float literal its names are bound to still open: the alternatives
    /// of an or-pattern around it may fix it (§1.6.8).
    pub(super) fn part(&mut self, file: FileId, pat: PatternId, scrut: &CheckedType) -> Option<Matched> {
        let matched = self.pattern_of(file, pat, scrut);
        if matched.is_none() {
            for binding in self.state.design.pattern_bindings(pat) {
                self.state.values.poison(binding);
            }
        }
        matched
    }

    /// [`PatternTyping::part`] without the poisoning.
    fn pattern_of(&mut self, file: FileId, pat: PatternId, scrut: &CheckedType) -> Option<Matched> {
        let node = self.state.design.pattern_node(pat).clone();
        match &node.kind {
            BodyPatternKind::Wild => Some(Matched::covering(Covers::All)),
            BodyPatternKind::Identifier { name, sub, binding, resolution: PomResolution::Unresolved, .. } => self.binder(file, node.span, name, *binding, *sub, scrut),
            BodyPatternKind::Identifier { sub: None, resolution: res @ (PomResolution::Declaration(_) | PomResolution::PreludeFamily { .. } | PomResolution::Ground), .. } => self.path_pattern(file, node.span, *res, scrut),
            BodyPatternKind::Path(path) => {
                let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
                self.path_pattern(file, node.span, res, scrut)
            }
            BodyPatternKind::Literal(expr) => self.literal_pattern(file, node.span, *expr, scrut),
            BodyPatternKind::Range { low: lo, high: hi, inclusive } => self.range_pattern(file, node.span, *lo, *hi, *inclusive, scrut),
            BodyPatternKind::Or(alternatives) => self.or_pattern(file, node.span, alternatives, scrut),
            BodyPatternKind::Tuple(pats) => self.tuple_pattern(file, node.span, pats, scrut),
            BodyPatternKind::TupleStruct { path, patterns: pats } => self.constructor_pattern(file, node.owner, node.span, *path, pats, scrut),
            BodyPatternKind::Struct { path, fields, rest } => self.struct_pattern(file, node.owner, node.span, *path, fields, *rest, scrut),
            BodyPatternKind::Array(pats) => self.array_pattern(file, node.span, pats, scrut),
            other => {
                // `..` stands in an array, a tuple or a struct pattern, and `@` binds a name no item has
                let what = if matches!(other, BodyPatternKind::Rest) { "`..` outside an array, a tuple or a struct pattern" } else { "`@` after a name an item already has" };
                let expected = scrut.name(self.state.design);
                self.coded(file, "E0180", node.span, format!("mismatched types: expected `{expected}`, found {what}"), "not a pattern of this type");
                None
            }
        }
    }

    /// `pat` where §1.6.11 requires an irrefutable pattern (`what` names the place: a `let`, a
    /// `for`, a closure parameter): the pattern against a value of type `ty`, or `E0184` naming a
    /// value it does not match.
    pub(in crate::types) fn irrefutable_pattern(&mut self, file: FileId, pat: PatternId, ty: &CheckedType, what: &str) -> Option<Matched> {
        let matched = self.pattern(file, pat, ty)?;
        let missing = Coverage::new(&self.state.result).missing(ty, &matched.covers);
        if let Some(missing) = missing {
            let span = self.state.design.pattern_node(pat).span;
            let message = format!("{what} takes an irrefutable pattern: this one does not match `{missing}` (§1.6.11)");
            self.coded(file, "E0184", span, message, "refutable pattern");
            return None;
        }
        Some(matched)
    }

    /// `let pat = init;` and `let pat = init else { .. };` for a pattern that is not a plain name
    /// (§1.7.3, §1.7.6): without `else` the pattern is irrefutable (`E0184`); with it the pattern
    /// may be refutable and the `else` block must not complete (`E0185`).
    pub(in crate::types) fn let_pattern(&mut self, file: FileId, pat: PatternId, ty: Option<crate::pom::BodyTypeId>, init: Option<BodyExpressionId>, else_: Option<&BlockNode>) {
        let span = self.state.design.pattern_node(pat).span;
        let Some(init) = init else {
            self.coded(file, "E0183", span, "a `let` of a pattern takes a value: only a name is declared without one (§1.7.5)".to_string(), "no value to match");
            return;
        };
        let annotated = ty.map(|t| self.expressions().lower_type(t));
        let taken = if annotated.is_none() && else_.is_none() { self.modules().take_tuple_apart(pat, init) } else { Vec::new() };
        let value = match annotated {
            Some(Some(t)) => {
                self.expressions().check(init, &t);
                Some(t)
            }
            Some(None) => {
                self.expressions().infer(init);
                None
            }
            // each name the pattern binds is a place where the values assigned to it meet (§1.2.11)
            None => self.expressions().infer_let_value(init).map(|found| self.expressions().opened(&found)),
        };
        let Some(value) = value else { return };
        if self.names_a_placement(file, pat, init) {
            return;
        }
        match else_ {
            None => {
                self.irrefutable_pattern(file, pat, &value, "a `let` without `else`");
                for (name, component) in taken {
                    self.modules().wait_for_template_use(name, component);
                }
            }
            Some(block) => {
                self.pattern(file, pat, &value);
                self.diverging_block(file, block);
            }
        }
    }

    /// Whether `init`, the value of a `let` of the pattern `pat`, is the placement of a module, which the `let` names: `E0180` at a
    /// pattern that is no name (§8.2.14), whose names stand for nothing after it.
    fn names_a_placement(&mut self, file: FileId, pat: PatternId, init: BodyExpressionId) -> bool {
        let design = self.state.design;
        let is_name = matches!(design.pattern_node(pat).kind, BodyPatternKind::Identifier { sub: None, resolution: PomResolution::Unresolved, .. });
        let module = match self.state.result.callees.get(&design.inside_parentheses(init)) {
            Some(Callee::Module(module)) if !is_name => *module,
            _ => return false,
        };
        let message = self.name_the_instance_first(file, (pat, init), module);
        self.coded(file, "E0180", design.pattern_node(pat).span, message, "not the name of the instance");
        design.pattern_bindings(pat).into_iter().for_each(|binding| self.state.values.poison(binding));
        true
    }

    /// The message of `let pattern = placement;` in `file`, a placement of `module`: it writes the `let` that names the instance and,
    /// when the module has a result to take apart, the one that does.
    fn name_the_instance_first(&self, file: FileId, (pattern, placement): (PatternId, BodyExpressionId), module: crate::pom::DeclarationId) -> String {
        let design = self.state.design;
        let written = |span: Span| design.file_data(file).text.get(span.range()).unwrap_or("..").split_whitespace().collect::<Vec<_>>().join(" ");
        let named = format!("`let taken = {};`", written(design.expression_node(placement).span));
        let then = match design.declares_result(module) {
            true => format!(", then take its result apart: `let {} = taken;`", written(design.pattern_node(pattern).span)),
            false => String::new(),
        };
        format!("a `let` of the placement of a module names the instance, so its pattern is a name (§8.2.14): name the instance first, {named}{then}")
    }

    /// The `else` block of a `let … else` (§1.7.6): it ends in `return`, `break`, `continue` or a
    /// `loop` without `break`, so it never completes; otherwise `E0185`. What it assigns is
    /// not assigned after the `let`.
    fn diverging_block(&mut self, file: FileId, block: &BlockNode) {
        let before = self.state.values.assigned();
        let found = self.expressions().statements(&block.statements, None);
        self.state.values.restore_assigned(before);
        if found.is_some_and(|t| t != CheckedType::Never) {
            let message = "the `else` block of a `let … else` can complete: it must end in `return`, `break`, `continue` or a `loop` without `break` (§1.7.6)".to_string();
            self.coded(file, "E0185", block.span, message, "the block completes");
        }
    }

    /// A name or `name @ sub` (§1.6.2): it matches every value the sub-pattern does
    /// (every value without one) and binds the whole value. A name already bound in the pattern
    /// is `E0184` (§1.6.10).
    fn binder(&mut self, file: FileId, span: Span, name: &Name, binding: crate::pom::DeclarationId, sub: Option<PatternId>, scrut: &CheckedType) -> Option<Matched> {
        let mut matched = match sub {
            Some(sub) => self.part(file, sub, scrut)?,
            None => Matched::covering(Covers::All),
        };
        if matched.bound.iter().any(|b| b.name == name.text) {
            self.coded(file, "E0184", span, format!("the name `{}` is bound twice in one pattern (§1.6.10)", name.text), "bound twice");
            return None;
        }
        let bound = self.state.literals.resolved(scrut);
        self.state.result.locals.insert(binding, bound.clone());
        matched.bound.push(PatternBound { name: name.text.clone(), value_type: bound });
        Some(matched)
    }

    /// `p | q`: matches when one alternative does, and every alternative binds the same names with
    /// the same types (§1.6.8), else `E0184`. The types the alternatives give a name are made one, so a literal takes the type of
    /// the others (`let ((one, _) | (_, one)) = (g, 7.0);` with an `f64` `g`).
    fn or_pattern(&mut self, file: FileId, span: Span, alternatives: &[PatternId], scrut: &CheckedType) -> Option<Matched> {
        let mut covers = Vec::new();
        let mut first: Option<Vec<PatternBound>> = None;
        for alternative in alternatives {
            let matched = self.part(file, *alternative, scrut)?;
            covers.extend(matched.covers);
            let mut names = matched.bound;
            names.sort_by(|a, b| a.name.cmp(&b.name));
            match &first {
                None => first = Some(names),
                Some(expected) if !self.binds_alike(&names, expected) => {
                    let message = "the alternatives of an or-pattern bind different names or types: each binds the same names with the same types (§1.6.8)".to_string();
                    self.coded(file, "E0184", span, message, "alternatives bind differently");
                    return None;
                }
                Some(_) => {}
            }
        }
        Some(Matched { covers, bound: first.unwrap_or_default() })
    }

    /// Whether `found` and `expected`, what two alternatives bind in the order of the names, are the same names with the same types.
    fn binds_alike(&mut self, found: &[PatternBound], expected: &[PatternBound]) -> bool {
        found.len() == expected.len() && found.iter().zip(expected).all(|(found, expected)| found.name == expected.name && self.state.literals.takes(&found.value_type, &expected.value_type))
    }

    /// A literal pattern: a `bool`, an integer, a float or a `str` matched against its own type.
    fn literal_pattern(&mut self, file: FileId, span: Span, expr: BodyExpressionId, scrut: &CheckedType) -> Option<Matched> {
        match scrut {
            // a float of any width, a float literal's open one included: the pattern's literal meets it (§1.4.4)
            float if float.is_float() => self.expressions().check(expr, scrut),
            CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::Str => self.expressions().check(expr, scrut),
            // an integer literal's open type: the pattern's literal meets it (§1.4.9)
            open if open.is_open_integer() => self.expressions().check(expr, scrut),
            other => {
                let found = self.expressions().infer(expr)?;
                self.mismatch(file, span, other, &found);
                return None;
            }
        }
        Some(Matched::covering(self.literal_covers(expr)))
    }

    /// `lo..=hi`, `lo..hi`, `lo..` and `..=hi` over an integer or a float (§1.6.4): the bounds are
    /// of the scrutinee's type, and the range is not empty (`E0184`). Any other scrutinee is a
    /// plain mismatch.
    fn range_pattern(&mut self, file: FileId, span: Span, lo: Option<BodyExpressionId>, hi: Option<BodyExpressionId>, inclusive: bool, scrut: &CheckedType) -> Option<Matched> {
        // a range pattern meets the scrutinee's float width as a literal pattern does, a float literal's open one included (§1.4.2)
        if !(scrut.is_integer() || scrut.is_float()) {
            self.checker.mismatch_text(file, span, &scrut.name(self.checker.state.design), "a range pattern");
            return None;
        }
        let scrut = &self.state.literals.resolved(scrut);
        for bound in lo.iter().chain(hi.iter()) {
            self.expressions().check(*bound, scrut);
        }
        let (low, high) = (lo.map(|e| self.literal_number(e)), hi.map(|e| self.literal_number(e)));
        if let (Some(Some(low)), Some(Some(high))) = (low, high)
            && (low > high || (!inclusive && low == high))
        {
            self.coded(file, "E0184", span, "an empty range pattern matches no value (§1.6.4)".to_string(), "empty range");
            return None;
        }
        Some(Matched::covering(Self::range_covers(scrut, low, high, inclusive)))
    }

    /// What a range pattern covers: the integers it holds, when every written bound is known;
    /// nothing the checker can list otherwise, and for a float.
    fn range_covers(scrut: &CheckedType, low: Option<Option<PatternNumber>>, high: Option<Option<PatternNumber>>, inclusive: bool) -> Covers {
        // the checker lists the values of an integer of any width (`IntegerDomain`); a float is opaque (a wildcard covers it)
        let Some(domain) = IntegerDomain::of(scrut) else { return Covers::Opaque };
        let first = match low {
            None => domain.first_of(None),
            Some(Some(PatternNumber::Integer(v))) => domain.first_of(Some(v)),
            Some(_) => None,
        };
        let last = match (high, inclusive) {
            (None, _) => domain.last_of(None),
            (Some(Some(PatternNumber::Integer(v))), true) => domain.last_of(Some(v)),
            (Some(Some(PatternNumber::Integer(v))), false) => domain.last_of(v.checked_sub(1)),
            (Some(_), _) => None,
        };
        match (first, last) {
            (Some(first), Some(last)) => Covers::Integers(first, last),
            _ => Covers::Opaque,
        }
    }

    /// The value of a literal bound, through parentheses and a minus; `None` for anything else (a
    /// `const` is not folded).
    fn literal_number(&self, expr: BodyExpressionId) -> Option<PatternNumber> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.literal_number(*inner),
            BodyExpressionKind::Literal(lit) => match &lit.kind {
                LiteralKind::Integer(text) => crate::msl::lexer::NumberLiteral::new(text).integer_value().and_then(|v| i128::try_from(v).ok()).map(PatternNumber::Integer),
                LiteralKind::Float { value, .. } => Some(PatternNumber::Float(*value)),
                _ => None,
            },
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: expr } => match self.literal_number(*expr)? {
                PatternNumber::Integer(v) => Some(PatternNumber::Integer(-v)),
                PatternNumber::Float(v) => Some(PatternNumber::Float(-v)),
            },
            _ => None,
        }
    }

    /// A path pattern: a unit variant of the scrutinee's enum, a constant of its type, or `None`.
    fn path_pattern(&mut self, file: FileId, span: Span, res: PomResolution, scrut: &CheckedType) -> Option<Matched> {
        match res {
            PomResolution::Declaration(d) => match self.state.design.declaration_data(d).kind.clone() {
                DeclarationKind::Variant(_) => {
                    let parent = self.state.design.declaration_data(d).parent?;
                    let found = self.expressions().enum_type(parent, file, span)?;
                    // a generic enum's variant is of its declaration, whatever arguments the scrutinee has
                    let same = matches!((&found, scrut), (CheckedType::Enum(open), CheckedType::Enum(given)) if open.declaration == given.declaration) || found == *scrut;
                    if !same {
                        self.mismatch(file, span, scrut, &found);
                        return None;
                    }
                    Some(Matched::covering(Covers::Variant(d)))
                }
                DeclarationKind::Const(c) => {
                    self.reach(d);
                    let found = self.expressions().lower_type(c.value_type)?;
                    if found.is_float() {
                        return self.float_constant_pattern(file, span, d);
                    }
                    if found != *scrut {
                        self.mismatch(file, span, scrut, &found);
                        return None;
                    }
                    Some(Matched::covering(Covers::Opaque))
                }
                DeclarationKind::Struct(_) => self.unit_struct_pattern(file, span, d, scrut),
                other => {
                    let expected = scrut.name(self.state.design);
                    let what = RefusedForm::declaration_name(&other);
                    self.coded(file, "E0180", span, format!("mismatched types: expected `{expected}`, found the name of a {what}"), "not a pattern of this type");
                    None
                }
            },
            _ => {
                let expected = scrut.name(self.state.design);
                self.coded(file, "E0180", span, format!("mismatched types: expected `{expected}`, found a built-in name"), "not a pattern of this type");
                None
            }
        }
    }

    /// `E0180` for the float constant `constant` as a pattern (§1.6.2): the name is the constant wherever it is in scope, so it binds
    /// no new name, and a float constant is no pattern. The message says which constant the name is, `inf` of the prelude among them.
    fn float_constant_pattern(&mut self, file: FileId, span: Span, constant: crate::pom::DeclarationId) -> Option<Matched> {
        let name = self.state.design.declaration_data(constant).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let message = format!("mismatched types: `{name}` names a constant in scope, so it is that constant and no new name, and a float constant is not a pattern (§1.6.2)");
        let diagnostic = crate::msl::Diagnostic::new("E0180", message, span, "a float constant, not a new name").with_help("to bind the value, write another name; to compare with the constant, write `==`");
        self.report(file, diagnostic);
        None
    }

    /// The name of the unit struct `declaration` as a pattern (§1.6.6): it matches the one value of that struct.
    fn unit_struct_pattern(&mut self, file: FileId, span: Span, declaration: crate::pom::DeclarationId, scrut: &CheckedType) -> Option<Matched> {
        if matches!(scrut, CheckedType::Struct(nominal) if nominal.declaration == declaration) && self.generics().instance_layout(declaration, scrut)?.is_empty() {
            return Some(Matched::covering(Covers::All));
        }
        let written = self.state.design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let expected = scrut.name(self.state.design);
        self.coded(file, "E0180", span, format!("mismatched types: expected `{expected}`, found the unit struct pattern `{written}`"), "no unit struct of this type");
        None
    }

    /// What a literal pattern covers: a `bool`, or an integer by its value; a float covers nothing
    /// the checker can list.
    fn literal_covers(&self, expr: BodyExpressionId) -> Covers {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Literal(lit) if matches!(lit.kind, LiteralKind::Bool(_)) => match lit.kind {
                LiteralKind::Bool(b) => Covers::Bool(b),
                _ => Covers::Opaque,
            },
            _ => match self.literal_number(expr) {
                Some(PatternNumber::Integer(v)) => Covers::Integers(v, v),
                _ => Covers::Opaque,
            },
        }
    }
}
