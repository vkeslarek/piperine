//! Enums (§1.3.5 to §1.3.7, part I §2 rule 5): unit variants and variants with positional or
//! named fields, `#[repr(uN)]` and explicit discriminants.
//!
//! A variant's fields are typed like a struct's (`ExpressionTyping::fields_of`), and a type that contains
//! itself through them is `E0186` (§1.3.8). A discriminant is allowed only where no variant has a
//! field, must fit the tag's levels, and is never repeated (`E0111`).

use crate::msl::Span;
use crate::pom::{AttributeArgumentNode, AttributeInputNode, BodyExpressionId, DeclarationId, DeclarationKind, DeclaredFieldsForm, FileId};

use super::aggregate::FieldType;
use super::ExpressionTyping;
use super::lengths::{EvaluatedInteger, WrittenNumber};
use crate::evaluation::ConstPosition;
use crate::types::CheckedType;

/// A discriminant as written: a value from `-2^127` to `2^128 - 1`, the range every `#[repr(uN)]` up to `u128` can hold (§2 rule 5).
/// It is its 128-bit two's complement pattern and its sign, so that `2^128 - 1` and `-1` are told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TagValue {
    /// The value modulo `2^128`.
    pattern: u128,
    /// Whether the value is below zero.
    negative: bool,
}

impl TagValue {
    /// The non-negative value `value`.
    fn unsigned(value: u128) -> TagValue {
        TagValue { pattern: value, negative: false }
    }

    /// The value `value`, of either sign.
    fn signed(value: i128) -> TagValue {
        TagValue { pattern: value as u128, negative: value < 0 }
    }

    /// The value one above this one; `None` for `2^128 - 1`, whose successor no tag holds.
    fn successor(self) -> Option<TagValue> {
        if self.negative {
            let pattern = self.pattern.wrapping_add(1);
            return Some(TagValue { pattern, negative: pattern != 0 });
        }
        self.pattern.checked_add(1).map(TagValue::unsigned)
    }

    /// The value as the decimal text a message reads.
    fn text(self) -> String {
        if self.negative { (self.pattern as i128).to_string() } else { self.pattern.to_string() }
    }
}

/// The width of a tag in levels, and what a discriminant is in it: a value of `N` levels is read modulo `2^N`, so a negative
/// discriminant is the two's complement pattern of its `N` levels (§1.3.7, §2 rule 5).
struct TagLevels(u32);

impl TagLevels {
    /// The pattern of `value` in the levels of the tag: its low `N` bits.
    fn pattern(&self, value: TagValue) -> u128 {
        if self.0 >= u128::BITS { value.pattern } else { value.pattern & ((1u128 << self.0) - 1) }
    }

    /// Whether `value` fits the levels: a non-negative one below `2^N`, a negative one from `-2^(N-1)`.
    fn holds(&self, value: TagValue) -> bool {
        match (self.0, value.negative) {
            (levels, false) => levels >= u128::BITS || value.pattern >> levels == 0,
            (0, true) => false,
            (levels, true) => (value.pattern as i128) >= i128::MIN >> (u128::BITS - levels),
        }
    }
}

/// The tag of a declared enum (§2 rule 5, §1.3.7): its width in levels and the discriminant of each
/// variant, in declaration order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumTag {
    /// The number of levels of the tag: `N` of `#[repr(uN)]`, else `ceil(log2 V)`, zero for one variant.
    pub tag_levels: u32,
    /// The discriminant of every variant, in declaration order, each as its 128-bit two's complement pattern read as an `i128`:
    /// the value itself up to 64 levels, and the pattern the tag keeps (its low `N` bits) above.
    pub discriminants: Vec<i128>,
}

impl ExpressionTyping<'_, '_> {
    /// The type of the enum `decl` named at `span` of `file`: [`CheckedType::Enum`] when its variants and
    /// their fields are typed, else a diagnostic and `None` (a generic enum is outside the subset; a
    /// carrier needs `#[derive(Repr)]`, checked where a carrier takes it; a duplicate variant or field and a self-containing
    /// type are `E0186`; a discriminant that does not fit or repeats is `E0111`).
    pub(in crate::types) fn enum_type(&mut self, decl: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        if self.state.values.broken.contains(&decl) {
            return None;
        }
        if self.state.values.declared.contains(&decl) {
            return Some(CheckedType::enumeration(decl));
        }
        if self.state.values.declaring.contains(&decl) {
            return self.cyclic_type(decl, file, span);
        }
        self.state.values.declaring.insert(decl);
        let declared = self.declare_enum(decl, file, span) && self.declares_within_parts(decl, CheckedType::enumeration(decl));
        self.state.values.declaring.remove(&decl);
        if declared {
            self.state.values.declared.insert(decl);
            Some(CheckedType::enumeration(decl))
        } else {
            self.state.values.broken.insert(decl);
            None
        }
    }

    /// The levels of the tag the declaration of the enum `decl` settles (§2 rules 2 and 5): `#[repr(uN)]` gives `N`, else its
    /// largest discriminant does. The enum is declared first when nothing has read it yet, so every reader of its width, the
    /// `[bool; Self::WIDTH]` of `decode` included, reads this one tag. `None` while it is being declared and for an enum whose
    /// tag is refused.
    pub(in crate::types) fn settled_tag_levels(&mut self, decl: DeclarationId) -> Option<u32> {
        if self.state.result.enum_tag(decl).is_none() && !self.state.values.declaring.contains(&decl) {
            let data = self.state.design.declaration_data(decl);
            let (file, span) = (data.file, data.span);
            self.enum_type(decl, file, span);
        }
        self.state.result.enum_tag(decl).map(|tag| tag.tag_levels)
    }

    /// The variants of the enum `decl`, in declaration order.
    pub(in crate::types) fn variants_of(&self, decl: DeclarationId) -> Vec<DeclarationId> {
        self.state.design.declaration_data(decl).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Variant(_))).collect()
    }

    /// Whether some variant of the enum `decl` has fields: a payload enum.
    pub(in crate::types) fn has_payload(&self, decl: DeclarationId) -> bool {
        self.variants_of(decl).into_iter().any(|v| matches!(&self.state.design.declaration_data(v).kind, DeclarationKind::Variant(vd) if vd.form != DeclaredFieldsForm::Unit))
    }

    /// Types every variant, then judges the tag: duplicate names (§1.3.2), the discriminants and
    /// `#[repr(uN)]` (§1.3.7, §2 rule 5).
    fn declare_enum(&mut self, decl: DeclarationId, file: FileId, span: Span) -> bool {
        let variants = self.variants_of(decl);
        let mut ok = true;
        let mut names: Vec<String> = Vec::new();
        let mut typed_fields: Vec<FieldType> = Vec::new();
        for variant in &variants {
            let data = self.state.design.declaration_data(*variant).clone();
            let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
            if names.contains(&name) {
                self.coded(data.file, "E0186", data.span, format!("the variant `{name}` is declared twice (§1.3.2)"), "declared twice");
                ok = false;
            }
            names.push(name);
            match self.fields_of(*variant) {
                Some(fields) => typed_fields.extend(fields),
                None => ok = false,
            }
        }
        ok && self.judge_tag(decl, &variants, file, span) & self.trait_typing().judge_repr(decl, file, &typed_fields) & self.trait_typing().judge_derives(decl, file, span, &typed_fields)
    }

    /// The tag of the enum `decl` (§2 rules 2 and 5): `#[repr(uN)]` gives `N` levels, else as many as its largest discriminant
    /// needs (`ceil(log2(V))` when none is written). A discriminant on an enum with a field is `E0186`; one that does not fit
    /// the levels of `#[repr(uN)]`, repeats, or is sparse or negative with no `#[repr(uN)]` is `E0111`.
    fn judge_tag(&mut self, decl: DeclarationId, variants: &[DeclarationId], file: FileId, span: Span) -> bool {
        let Some(taken) = self.discriminants(decl, variants) else { return false };
        let largest = taken.iter().filter(|(value, _)| !value.negative).map(|(value, _)| value.pattern).max().unwrap_or(0);
        let written = self.repr_width(decl).is_some();
        let Some(levels) = self.tag_levels(decl, largest, file, span) else { return false };
        let tag = TagLevels(levels);
        let mut ok = true;
        for (index, (value, variant)) in taken.iter().enumerate() {
            let data = self.state.design.declaration_data(*variant).clone();
            let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
            let text = value.text();
            if !written && (value.negative || value.pattern >= taken.len() as u128) {
                let kind = if value.negative { "negative" } else { "sparse" };
                self.coded(data.file, "E0111", data.span, format!("the discriminant {text} of `{name}` is {kind}, and without `#[repr(uN)]` the discriminants are 0 to {} (§1.3.7)", taken.len() - 1), "needs #[repr(uN)]");
                ok = false;
            } else if !tag.holds(*value) {
                self.coded(data.file, "E0111", data.span, format!("the discriminant {text} of `{name}` does not fit the {levels} levels of the tag (§2 rule 5)"), "does not fit the tag");
                ok = false;
            } else if let Some((_, first)) = taken[..index].iter().find(|(earlier, _)| if written { tag.pattern(*earlier) == tag.pattern(*value) } else { earlier.pattern == value.pattern }) {
                let first = self.state.design.declaration_data(*first).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                self.coded(data.file, "E0111", data.span, format!("`{name}` has the discriminant {text}, which `{first}` has too (§1.3.7)"), "repeated discriminant");
                ok = false;
            }
        }
        if ok {
            let discriminants = taken.iter().map(|(value, _)| value.pattern as i128).collect();
            self.state.result.enum_tags.insert(decl, EnumTag { tag_levels: levels, discriminants });
        }
        ok
    }

    /// The discriminant of each variant of `decl` in declaration order (§1.3.7): the one written, else the one before plus one,
    /// the first 0. A discriminant on an enum with a field is `E0186`, one the fold does not reach `E0180`; `None` then.
    fn discriminants(&mut self, decl: DeclarationId, variants: &[DeclarationId]) -> Option<Vec<(TagValue, DeclarationId)>> {
        let payload = self.has_payload(decl);
        let mut ok = true;
        let mut taken: Vec<(TagValue, DeclarationId)> = Vec::new();
        let mut next = Some(TagValue::unsigned(0));
        for variant in variants {
            let data = self.state.design.declaration_data(*variant).clone();
            let DeclarationKind::Variant(vd) = &data.kind else { continue };
            let value = match vd.discriminant {
                Some(_) if payload => {
                    let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
                    self.coded(data.file, "E0186", data.span, format!("the variant `{name}` has a discriminant, and an enum with a variant that has fields has none (§1.3.7)"), "discriminant on an enum with fields");
                    ok = false;
                    continue;
                }
                Some(expr) => match self.discriminant_value(data.file, expr) {
                    Some(value) => value,
                    None => {
                        ok = false;
                        continue;
                    }
                },
                None => match next {
                    Some(value) => value,
                    None => {
                        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
                        self.coded(data.file, "E0111", data.span, format!("the discriminant of `{name}` would be `2^128`, one above the one before it, which no tag holds (§1.3.7)"), "does not fit the tag");
                        ok = false;
                        continue;
                    }
                },
            };
            next = value.successor();
            taken.push((value, *variant));
        }
        ok.then_some(taken)
    }

    /// The value of the discriminant `expr`: folded off the expression, else evaluated in demand order (P3.2); `None` once a
    /// diagnostic said why it has none.
    fn discriminant_value(&mut self, file: FileId, expr: BodyExpressionId) -> Option<TagValue> {
        if let Some(value) = WrittenNumber::of(self.state.design, expr) {
            return Some(TagValue::unsigned(value));
        }
        match self.evaluated_integer(file, expr, ConstPosition::Discriminant) {
            EvaluatedInteger::Value(value) => Some(TagValue::unsigned(value)),
            EvaluatedInteger::Negative(value) => Some(TagValue::signed(value)),
            EvaluatedInteger::Reported => None,
            EvaluatedInteger::Beyond => {
                let span = self.state.design.expression_node(expr).span;
                self.coded(file, "E0111", span, "this discriminant is outside `-2^127` to `2^128 - 1`, which no tag holds (§2 rule 5)".to_string(), "does not fit the tag");
                None
            }
            EvaluatedInteger::NotOne | EvaluatedInteger::Truth(_) => {
                self.discriminant_not_folded(file, expr);
                None
            }
        }
    }

    /// A discriminant the fold does not reach (§1.3.7, D6, Appendix B.2.1 row 1): `E0188` for an integer that is no const
    /// expression the checker folds, `E0180` for what is no integer.
    fn discriminant_not_folded(&mut self, file: FileId, discriminant: BodyExpressionId) {
        let (span, what) = (self.state.design.expression_node(discriminant).span, self.expression_name(discriminant));
        if self.infer(discriminant).is_some_and(|found| found.is_integer()) {
            self.state.positions.note(discriminant, 1, "a discriminant");
            self.checker.does_not_fold(file, "E0188", discriminant, format!("a discriminant is a const expression, and {what} is not one the checker folds (§1.3.7)"), "not a constant");
        } else {
            self.mismatch_text(file, span, "a constant integer discriminant", &what);
        }
    }

    /// The levels of the tag of the enum `decl` whose largest discriminant is `largest`: `N` of `#[repr(uN)]`, else the
    /// levels `largest` needs (§2 rules 2 and 5).
    fn tag_levels(&mut self, decl: DeclarationId, largest: u128, file: FileId, span: Span) -> Option<u32> {
        match self.repr_width(decl) {
            None => Some(u128::BITS - largest.leading_zeros()),
            Some(Some(width)) => Some(width),
            // a `repr` with no parentheses is reported for its form by the attribute check
            Some(None) if !self.repr_attribute(decl).is_some_and(|attr| matches!(attr.input, AttributeInputNode::List(_))) => None,
            Some(None) => {
                let message = "`#[repr(..)]` takes `uN` with `N` from 1 to 128 (A.1, §2): this argument is not a listed form of the attribute".to_string();
                self.coded(file, "E0904", span, message, "an attribute form A.1 does not list");
                None
            }
        }
    }

    /// The `#[repr]` attribute of `decl`, whatever its input.
    fn repr_attribute(&self, decl: DeclarationId) -> Option<&crate::pom::AttributeNode> {
        self.state.design.declaration_data(decl).meta.attributes.iter().find(|a| matches!(self.state.design.path_node(a.path).segments.as_slice(), [only] if only.name.text == crate::msl::words::AttributeWord::REPR))
    }

    /// The `N` of `#[repr(uN)]` on `decl`: `None` without the attribute, `Some(None)` for another
    /// argument.
    pub(in crate::types) fn repr_width(&self, decl: DeclarationId) -> Option<Option<u32>> {
        let attr = self.repr_attribute(decl)?;
        let AttributeInputNode::List(args) = &attr.input else { return Some(None) };
        let [AttributeArgumentNode::Path(path)] = args.as_slice() else { return Some(None) };
        let word = self.state.design.path_node(*path).segments.last().map(|s| s.name.text.clone()).unwrap_or_default();
        let width = word.strip_prefix('u').and_then(|digits| digits.parse::<u32>().ok()).filter(|w| (1..=128).contains(w));
        Some(width)
    }
}
