//! Patterns over aggregates (§1.6.5 to §1.6.7): tuple, tuple-struct and variant, struct and array
//! patterns. Each types its names and says what it covers; the fields of a struct, a
//! variant or a tuple are columns of the coverage judgement (`cover.rs`).

use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, FieldPatternNode, FileId, PatternId, BodyPatternKind, PathId, PomResolution};

use crate::types::value::visibility::MemberVisibility;
use super::PatternTyping;
use super::cover::Covers;
use super::patterns::{PatternBound, Matched};
use crate::types::{Length, CheckedType};

/// How the covers of one pattern's fields make the cover of the whole: a tuple, a struct and an
/// array are a product of their fields, a variant is a constructor over its own.
#[derive(Clone, Copy)]
enum AggregatePatternShape {
    Fields,
    Variant(DeclarationId),
}

impl AggregatePatternShape {
    /// The cover of the pattern whose fields cover `cells`.
    fn cover(self, cells: Vec<Covers>) -> Covers {
        match self {
            AggregatePatternShape::Fields => Covers::Product(cells),
            AggregatePatternShape::Variant(variant) => Covers::Constructor(variant, cells),
        }
    }
}

/// The most rows one pattern of alternatives expands into before the coverage gives up listing
/// them (`Covers::Opaque`): an or-pattern in every field multiplies.
const MOST_ROWS: usize = 512;

impl PatternTyping<'_, '_> {
    /// `(a, b)`, `(a, .., z)` (§1.6.5): one pattern per field of a tuple, `..` standing for the
    /// fields between.
    pub(super) fn tuple_pattern(&mut self, file: FileId, span: Span, pats: &[PatternId], scrut: &CheckedType) -> Option<Matched> {
        // `()` is the tuple of no part, and has one value (§1.2.4)
        if pats.is_empty() && *scrut == CheckedType::Unit {
            return Some(Matched::covering(Covers::All));
        }
        let CheckedType::Tuple(items) = scrut else {
            self.checker.mismatch_text(file, span, &scrut.name(self.checker.state.design), "a tuple pattern");
            return None;
        };
        let columns = self.positions(file, span, pats, items.len())?;
        let (parts, bound) = self.fields_matched(file, span, &columns, items)?;
        Some(Matched::new(Self::product(&parts, AggregatePatternShape::Fields), bound))
    }

    /// `P(a, b)` and `Tx::Data(a)` (§1.6.5): a tuple struct or a variant with positional fields.
    pub(super) fn constructor_pattern(&mut self, file: FileId, user: DeclarationId, span: Span, path: PathId, pats: &[PatternId], scrut: &CheckedType) -> Option<Matched> {
        let (owner, shape) = self.constructor_of(file, span, path, scrut)?;
        let layout = self.generics().instance_layout(owner, scrut)?;
        if layout.iter().any(|f| f.name.is_some()) {
            self.mismatch_text(file, span, "a pattern with the fields' names", "a positional pattern");
            return None;
        }
        let columns = self.positions(file, span, pats, layout.len())?;
        // a pattern uses every field it writes a sub-pattern for, `_` included; the fields a `..` stands for are not used (§3.4.13)
        for (field, column) in layout.iter().zip(&columns) {
            if let Some(pat) = column {
                let at = self.state.design.pattern_node(*pat).span;
                MemberVisibility::require(self, field.declaration, user, file, at);
            }
        }
        let types: Vec<CheckedType> = layout.iter().map(|f| f.value_type.clone()).collect();
        let (parts, bound) = self.fields_matched(file, span, &columns, &types)?;
        Some(Matched::new(Self::product(&parts, shape), bound))
    }

    /// `P { x, y: py, .. }` and `Tx::Data { n }` (§1.6.6): each field named once; a field left out
    /// needs `..`, else `E0184`.
    pub(super) fn struct_pattern(&mut self, file: FileId, user: DeclarationId, span: Span, path: PathId, fields: &[FieldPatternNode], rest: bool, scrut: &CheckedType) -> Option<Matched> {
        let (owner, shape) = self.constructor_of(file, span, path, scrut)?;
        let layout = self.generics().instance_layout(owner, scrut)?;
        let mut columns: Vec<Option<&FieldPatternNode>> = vec![None; layout.len()];
        for field in fields {
            let at = match field.resolution {
                PomResolution::Declaration(decl) => layout.iter().position(|f| f.declaration == decl),
                _ => layout.iter().position(|f| f.name.as_deref() == Some(field.name.text.as_str())),
            };
            match at {
                Some(i) if columns[i].is_none() => {
                    MemberVisibility::require(self, layout[i].declaration, user, file, field.span);
                    columns[i] = Some(field);
                }
                Some(_) => {
                    self.coded(file, "E0184", field.span, format!("the field `{}` is named twice in one pattern (§1.6.6)", field.name.text), "named twice");
                    return None;
                }
                None => {
                    let of = scrut.name(self.state.design);
                    self.coded(file, "E0186", field.span, format!("{of} has no field `{}` (§1.6.6)", field.name.text), "no such field");
                    return None;
                }
            }
        }
        let left_out: Vec<String> = layout.iter().zip(&columns).filter(|(_, c)| c.is_none()).filter_map(|(f, _)| f.name.as_deref()).map(|n| format!("`{n}`")).collect();
        if !rest && !left_out.is_empty() {
            self.coded(file, "E0184", span, format!("this pattern leaves out the field {}: name it, or end the pattern with `..` (§1.6.6)", left_out.join(", ")), "field left out");
            return None;
        }
        let mut parts = Vec::new();
        let mut matched = Vec::new();
        for (field, column) in layout.iter().zip(&columns) {
            let part = match column {
                None => Matched::covering(Covers::All),
                Some(node) => match (node.pattern, node.binding) {
                    (Some(pat), _) => self.pattern(file, pat, &field.value_type)?,
                    (None, Some(binding)) => {
                        let bound = self.state.literals.bound(&field.value_type);
                        self.state.result.locals.insert(binding, bound.clone());
                        Matched::new(vec![Covers::All], vec![PatternBound::new(node.name.text.clone(), bound)])
                    }
                    (None, None) => Matched::covering(Covers::All),
                },
            };
            parts.push(part.covers.clone());
            matched.push(part);
        }
        let bound = self.merge_bound(file, span, matched)?;
        Some(Matched::new(Self::product(&parts, shape), bound))
    }

    /// `[a, b]`, `[first, .., last]` and `[head, rest @ ..]` (§1.6.7): over an array, with `..`
    /// standing for the elements between.
    pub(super) fn array_pattern(&mut self, file: FileId, span: Span, pats: &[PatternId], scrut: &CheckedType) -> Option<Matched> {
        let CheckedType::Array(element, Length::Fixed(length)) = scrut else { return self.not_an_array(file, span, scrut) };
        let element = (**element).clone();
        let arity = usize::try_from(*length).ok()?;
        let rest_at = pats.iter().position(|p| self.is_rest_pattern(*p));
        if pats.iter().filter(|p| self.is_rest_pattern(**p)).count() > 1 {
            self.coded(file, "E0184", span, "`..` appears once in a pattern (§1.6.7)".to_string(), "more than one `..`");
            return None;
        }
        let fixed = pats.len() - usize::from(rest_at.is_some());
        let mut matched = Vec::new();
        let mut columns: Vec<Option<PatternId>> = Vec::new();
        match rest_at {
            None => columns.extend(pats.iter().map(|p| Some(*p))),
            Some(i) => {
                if fixed > arity {
                    self.coded(file, "E0180", span, format!("mismatched types: a pattern of at most {arity} elements, found {fixed} (§1.6.7)"), "more sub-patterns than elements");
                    return None;
                }
                columns.extend(pats[..i].iter().map(|p| Some(*p)));
                columns.extend(std::iter::repeat_n(None, arity - fixed));
                columns.extend(pats[i + 1..].iter().map(|p| Some(*p)));
                matched.extend(self.rest_binding(pats[i], &CheckedType::array(element.clone(), (arity - fixed) as u64)));
            }
        }
        if columns.len() != arity {
            self.coded(file, "E0180", span, format!("mismatched types: a pattern of {arity} elements, found {} (§1.6.7)", columns.len()), "wrong number of sub-patterns");
            return None;
        }
        let items = vec![element; arity];
        let (parts, bound) = self.fields_matched(file, span, &columns, &items)?;
        let all = self.merge_bound(file, span, matched.into_iter().chain(std::iter::once(Matched::new(vec![Covers::All], bound))).collect())?;
        Some(Matched::new(Self::product(&parts, AggregatePatternShape::Fields), all))
    }

    // ---- helpers ---------------------------------------------------------------------------

    /// `E0184`-free mismatch for an array pattern over a value that is no array.
    fn not_an_array(&mut self, file: FileId, span: Span, scrut: &CheckedType) -> Option<Matched> {
        self.checker.mismatch_text(file, span, &scrut.name(self.checker.state.design), "an array pattern");
        None
    }

    /// Whether `pat` is `..` or `name @ ..` (the rest of an array pattern).
    fn is_rest_pattern(&self, pat: PatternId) -> bool {
        match &self.state.design.pattern_node(pat).kind {
            BodyPatternKind::Rest => true,
            BodyPatternKind::Identifier { sub: Some(sub), .. } => matches!(self.state.design.pattern_node(*sub).kind, BodyPatternKind::Rest),
            _ => false,
        }
    }

    /// The binding of `name @ ..` typed as `ty`; nothing for a bare `..`.
    fn rest_binding(&mut self, pat: PatternId, ty: &CheckedType) -> Option<Matched> {
        let BodyPatternKind::Identifier { name, binding, .. } = &self.state.design.pattern_node(pat).kind.clone() else { return None };
        let bound = self.state.literals.bound(ty);
        self.state.result.locals.insert(*binding, bound.clone());
        Some(Matched::new(vec![Covers::All], vec![PatternBound::new(name.text.clone(), bound)]))
    }

    /// The pattern of each of `arity` fields, `..` standing for those between the patterns before
    /// it and after it; `None` marks a field a `..` skips.
    fn positions(&mut self, file: FileId, span: Span, pats: &[PatternId], arity: usize) -> Option<Vec<Option<PatternId>>> {
        let rests: Vec<usize> = pats.iter().enumerate().filter(|(_, p)| matches!(self.state.design.pattern_node(**p).kind, BodyPatternKind::Rest)).map(|(i, _)| i).collect();
        match rests.as_slice() {
            [] if pats.len() == arity => Some(pats.iter().map(|p| Some(*p)).collect()),
            [] => {
                self.mismatch_text(file, span, &format!("a pattern of {arity} fields"), &format!("{} patterns", pats.len()));
                None
            }
            [at] if pats.len() - 1 <= arity => {
                let mut columns: Vec<Option<PatternId>> = pats[..*at].iter().map(|p| Some(*p)).collect();
                columns.extend(std::iter::repeat_n(None, arity - (pats.len() - 1)));
                columns.extend(pats[*at + 1..].iter().map(|p| Some(*p)));
                Some(columns)
            }
            [_] => {
                self.mismatch_text(file, span, &format!("a pattern of at most {arity} fields"), &format!("{} patterns", pats.len() - 1));
                None
            }
            _ => {
                self.coded(file, "E0184", span, "`..` appears once in a pattern (§1.6.5)".to_string(), "more than one `..`");
                None
            }
        }
    }

    /// Each column's pattern against its type (a skipped column matches everything): what each
    /// covers and the names they bind together.
    fn fields_matched(&mut self, file: FileId, span: Span, columns: &[Option<PatternId>], types: &[CheckedType]) -> Option<(Vec<Vec<Covers>>, Vec<PatternBound>)> {
        let mut parts = Vec::new();
        let mut matched = Vec::new();
        for (column, ty) in columns.iter().zip(types) {
            let part = match column {
                Some(pat) => self.pattern(file, *pat, ty)?,
                None => Matched::covering(Covers::All),
            };
            parts.push(part.covers.clone());
            matched.push(part);
        }
        Some((parts, self.merge_bound(file, span, matched)?))
    }

    /// The names the parts of one pattern bind; one bound twice is `E0184` (§1.6.10).
    fn merge_bound(&mut self, file: FileId, span: Span, parts: Vec<Matched>) -> Option<Vec<PatternBound>> {
        let mut all: Vec<PatternBound> = Vec::new();
        for part in parts {
            for bound in part.bound {
                if all.iter().any(|b| b.name == bound.name) {
                    self.coded(file, "E0184", span, format!("the name `{}` is bound twice in one pattern (§1.6.10)", bound.name), "bound twice");
                    return None;
                }
                all.push(bound);
            }
        }
        Some(all)
    }

    /// Every combination of the alternatives of each column, each as one `Covers` made by `wrap`;
    /// past [`MOST_ROWS`] combinations the coverage is not listed.
    fn product(columns: &[Vec<Covers>], shape: AggregatePatternShape) -> Vec<Covers> {
        let mut rows: Vec<Vec<Covers>> = vec![Vec::new()];
        for alternatives in columns {
            if rows.len().saturating_mul(alternatives.len().max(1)) > MOST_ROWS {
                return vec![Covers::Opaque];
            }
            rows = rows.iter().flat_map(|row| alternatives.iter().map(move |a| row.iter().cloned().chain(std::iter::once(a.clone())).collect())).collect();
        }
        rows.into_iter().map(|cells| shape.cover(cells)).collect()
    }

    /// The declaration owning the fields a struct or variant pattern names, and how its coverage is
    /// made: the struct's `Product`, a variant's `Constructor`. The scrutinee must be the type.
    fn constructor_of(&mut self, file: FileId, span: Span, path: PathId, scrut: &CheckedType) -> Option<(DeclarationId, AggregatePatternShape)> {
        let Some(PomResolution::Declaration(target)) = self.state.design.path_node(path).segments.last().map(|s| s.resolution) else {
            let expected = scrut.name(self.state.design);
            self.coded(file, "E0180", span, format!("mismatched types: expected `{expected}`, found a pattern naming no struct or variant"), "not a pattern of this type");
            return None;
        };
        let (ty, owner) = self.expressions().constructed_type(target, file, span)?;
        // a generic type's pattern is of its declaration, whatever arguments the scrutinee has
        let same_type = match (&ty, scrut) {
            (CheckedType::Struct(open), CheckedType::Struct(given)) | (CheckedType::Enum(open), CheckedType::Enum(given)) => open.declaration == given.declaration,
            _ => ty == *scrut,
        };
        if !same_type {
            self.mismatch(file, span, scrut, &ty);
            return None;
        }
        match self.state.design.declaration_data(target).kind {
            DeclarationKind::Struct(_) => Some((owner, AggregatePatternShape::Fields)),
            _ => Some((owner, AggregatePatternShape::Variant(owner))),
        }
    }
}
