//! What the patterns of a `match`, `let` or `for` cover of the value they are matched against, and
//! the first value they leave out (§1.8.6). A `match` is exhaustive, and a pattern irrefutable
//! (§1.6.11), when nothing is left out.
//!
//! The judgement is the usual one over rows of patterns: the first column is split into the
//! constructors of its type (a variant, `true`/`false`, a run of integers, the one
//! constructor of a tuple, a struct or an array), each constructor keeps the rows that cover it,
//! and the columns it opens (its fields) are judged with the rest.

use crate::stack::Stack;
use crate::pom::{DeclarationId, DeclarationKind, Design};

use crate::types::value::aggregate::FieldType;
use crate::types::generics::generics::GenericSignature;
use crate::types::{CheckedType, Length, Nominal, Substitution, Types};

/// What one alternative of a pattern covers of its scrutinee.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::types) enum Covers {
    /// Every value: `_` and a binding.
    All,
    /// One variant of an enum, without fields.
    Variant(DeclarationId),
    /// One variant with fields, with what each field covers.
    Constructor(DeclarationId, Vec<Covers>),
    /// A tuple, a struct or an array, with what each field or element covers.
    Product(Vec<Covers>),
    Bool(bool),
    /// The integers from the first through the second, both included: a literal, or a range
    /// pattern with bounds the checker knows.
    Integers(i128, i128),
    /// A value the checker cannot list: a float, or a `const` it does not fold. It covers nothing
    /// that `missing` counts, so only `_` or a binding completes a `match` over such a type.
    Opaque,
}

/// The values of an integer type as the coverage lists them (§1.6.4, §1.6.5): its range within the `i128` the coverage cuts, a
/// type of any width included. A type whose range lies within `-2^126 ..= 2^126 - 1` is listed exactly; a wider one is listed over
/// that span, and a bound a pattern writes beyond it completes the coverage only when it is the very end of the type, so the
/// wide values past the span are never taken for covered.
pub(in crate::types) struct IntegerDomain {
    /// The first value the coverage cuts from.
    pub(in crate::types) low: i128,
    /// The last value the coverage cuts to.
    pub(in crate::types) high: i128,
    /// The least value of the type, when an `i128` holds it.
    least: Option<i128>,
    /// The greatest value of the type, when an `i128` holds it.
    greatest: Option<i128>,
}

impl IntegerDomain {
    /// The span of the listed values: `2^126` either side.
    const SPAN: i128 = 1 << 126;

    /// The domain of an integer type, `None` for any other type.
    pub(in crate::types) fn of(ty: &CheckedType) -> Option<IntegerDomain> {
        let (least, greatest) = match ty {
            CheckedType::UnsignedInteger(n) => (Some(0), 1u128.checked_shl(*n).and_then(|count| i128::try_from(count - 1).ok())),
            CheckedType::Integer(n) => {
                let magnitude = 1u128.checked_shl(n - 1);
                (magnitude.and_then(|half| 0i128.checked_sub_unsigned(half)), magnitude.and_then(|half| i128::try_from(half - 1).ok()))
            }
            _ => return None,
        };
        let signed = matches!(ty, CheckedType::Integer(_));
        let low = if signed { least.map_or(-Self::SPAN, |value| value.max(-Self::SPAN)) } else { 0 };
        let high = greatest.map_or(Self::SPAN - 1, |value| value.min(Self::SPAN - 1));
        Some(IntegerDomain { low, high, least, greatest })
    }

    /// The first value a range pattern covers, from the `written` low bound (`None` for none): `None` when it is beyond the span
    /// and is not the least value of the type, which the coverage cannot list.
    pub(in crate::types) fn first_of(&self, written: Option<i128>) -> Option<i128> {
        match written {
            None => Some(self.low),
            Some(value) if value >= self.low => Some(value),
            Some(value) if Some(value) == self.least => Some(self.low),
            Some(_) if self.least == Some(self.low) => Some(self.low),
            Some(_) => None,
        }
    }

    /// The last value a range pattern covers, from the `written` high bound (`None` for none): `None` when it is beyond the span
    /// and is not the greatest value of the type, which the coverage cannot list.
    pub(in crate::types) fn last_of(&self, written: Option<i128>) -> Option<i128> {
        match written {
            None => Some(self.high),
            Some(value) if value <= self.high => Some(value),
            Some(value) if Some(value) == self.greatest => Some(self.high),
            Some(_) if self.greatest == Some(self.high) => Some(self.high),
            Some(_) => None,
        }
    }
}

/// One row of the matrix: what one alternative covers in each column.
type Row = Vec<Covers>;

/// The judgement of coverage over one design.
pub(in crate::types) struct Coverage<'t, 'd> {
    design: &'d Design,
    /// What the check knows: the typed fields of each struct and variant, and the values of their const arguments.
    types: &'t Types<'d>,
}

impl<'t, 'd> Coverage<'t, 'd> {
    /// The coverage over the design `types` checks.
    pub(in crate::types) fn new(types: &'t Types<'d>) -> Self {
        Coverage { design: types.design, types }
    }

    /// The first value of `scrut` that `covered` leaves out, written as the pattern that would
    /// cover it; `None` when every value is covered.
    pub(in crate::types) fn missing(&self, scrut: &CheckedType, covered: &[Covers]) -> Option<String> {
        let rows: Vec<Row> = covered.iter().map(|c| vec![c.clone()]).collect();
        self.missing_rows(std::slice::from_ref(scrut), &rows).and_then(|found| found.into_iter().next())
    }

    /// The first combination of values of the column types `tys` that no row covers, one pattern
    /// per column; `None` when the rows cover them all, which a row of wildcards does alone. Each column is one step deeper, and a
    /// struct of a device's parameters has hundreds.
    fn missing_rows(&self, tys: &[CheckedType], rows: &[Row]) -> Option<Vec<String>> {
        if rows.iter().any(|row| row.iter().all(|cell| matches!(cell, Covers::All))) {
            return None;
        }
        Stack::deep(|| self.missing_in_columns(tys, rows))
    }

    /// [`Coverage::missing_rows`], one column at a time.
    fn missing_in_columns(&self, tys: &[CheckedType], rows: &[Row]) -> Option<Vec<String>> {
        let Some((first, rest)) = tys.split_first() else {
            return rows.is_empty().then(Vec::new);
        };
        match first {
            CheckedType::Bool => [false, true].into_iter().find_map(|value| {
                let sub = Self::specialize(rows, |c| match c {
                    Covers::All => vec![vec![]],
                    Covers::Bool(b) if *b == value => vec![vec![]],
                    _ => vec![],
                });
                self.missing_rows(rest, &sub).map(|w| Self::prefixed(value.to_string(), w))
            }),
            CheckedType::Enum(nominal) => self.missing_variant(nominal, rest, rows),
            CheckedType::Struct(nominal @ Nominal { declaration: decl, .. }) => {
                let fields = self.instance_fields(*decl, nominal);
                let types: Vec<CheckedType> = fields.iter().map(|f| f.value_type.clone()).collect();
                let name = self.design.declaration_data(*decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                self.missing_product(&types, rest, rows, |parts| Self::spell_fields(&name, &fields, parts))
            }
            CheckedType::Tuple(items) => self.missing_product(items, rest, rows, |parts| format!("({})", parts.join(", "))),
            CheckedType::Array(element, Length::Fixed(length)) if *length <= 256 => {
                let items = vec![(**element).clone(); *length as usize];
                self.missing_product(&items, rest, rows, |parts| format!("[{}]", parts.join(", ")))
            }
            CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) => {
                let domain = IntegerDomain::of(first).expect("an integer type has a domain");
                self.missing_integers(domain.low, domain.high, rest, rows)
            }
            _ => {
                let sub = Self::specialize(rows, |c| match c {
                    Covers::All => vec![vec![]],
                    _ => vec![],
                });
                self.missing_rows(rest, &sub).map(|w| Self::prefixed("_".to_string(), w))
            }
        }
    }

    /// The rows left after one constructor: each row whose first cell `cells` maps to
    /// replacement cells (none: the row does not cover the constructor) is rewritten with them in
    /// front of its other cells.
    fn specialize(rows: &[Row], cells: impl Fn(&Covers) -> Vec<Vec<Covers>>) -> Vec<Row> {
        rows.iter()
            .flat_map(|row| {
                let (first, tail) = row.split_first().map_or((Covers::Opaque, &[][..]), |(f, t)| (f.clone(), t));
                cells(&first).into_iter().map(|mut replacement| {
                    replacement.extend_from_slice(tail);
                    replacement
                })
            })
            .collect()
    }

    /// `first` in front of the witnesses `rest`.
    fn prefixed(first: String, rest: Vec<String>) -> Vec<String> {
        std::iter::once(first).chain(rest).collect()
    }

    /// A type with one constructor of the field types `types`: tuple, struct or array. `spell`
    /// writes the witnesses of the fields as one pattern.
    fn missing_product(&self, types: &[CheckedType], rest: &[CheckedType], rows: &[Row], spell: impl Fn(&[String]) -> String) -> Option<Vec<String>> {
        let arity = types.len();
        let sub = Self::specialize(rows, |c| match c {
            Covers::All => vec![vec![Covers::All; arity]],
            Covers::Product(cells) if cells.len() == arity => vec![cells.clone()],
            _ => vec![],
        });
        let columns: Vec<CheckedType> = types.iter().chain(rest).cloned().collect();
        self.missing_rows(&columns, &sub).map(|mut found| {
            let tail = found.split_off(arity);
            Self::prefixed(spell(&found), tail)
        })
    }

    /// `Name { x: _, y: 1 }` over the witnesses of the fields; a positional struct writes `Name(..)`.
    fn spell_fields(name: &str, fields: &[FieldType], parts: &[String]) -> String {
        if fields.is_empty() {
            return name.to_string();
        }
        if fields.iter().all(|f| f.name.is_none()) {
            return format!("{name}({})", parts.join(", "));
        }
        let named: Vec<String> = fields.iter().zip(parts).map(|(f, p)| format!("{}: {p}", f.name.as_deref().unwrap_or("_"))).collect();
        format!("{name} {{ {} }}", named.join(", "))
    }

    /// The typed fields of the struct or variant `owner` as the instance `nominal` has them: the declared field types with
    /// the arguments of `nominal` in the place of the type parameters.
    fn instance_fields(&self, owner: DeclarationId, nominal: &Nominal) -> Vec<FieldType> {
        let declared = self.types.layouts.get(&owner).cloned().unwrap_or_default();
        if nominal.arguments.is_empty() {
            return declared;
        }
        let substitution = Substitution::of(&GenericSignature::of(self.design, nominal.declaration), &nominal.arguments);
        declared.into_iter().map(|field| FieldType { value_type: substitution.instantiate(self.types, &field.value_type), ..field }).collect()
    }

    /// An enum: each variant is a constructor opening its fields as columns.
    fn missing_variant(&self, nominal: &Nominal, rest: &[CheckedType], rows: &[Row]) -> Option<Vec<String>> {
        let data = self.design.declaration_data(nominal.declaration);
        let enum_name = data.name.as_ref().map_or("", |n| n.text.as_str());
        for variant in data.children.iter().copied().filter(|v| matches!(self.design.declaration_data(*v).kind, DeclarationKind::Variant(_))) {
            let fields = self.instance_fields(variant, nominal);
            let arity = fields.len();
            let sub = Self::specialize(rows, |c| match c {
                Covers::All => vec![vec![Covers::All; arity]],
                Covers::Variant(v) if *v == variant => vec![vec![]],
                Covers::Constructor(v, cells) if *v == variant && cells.len() == arity => vec![cells.clone()],
                _ => vec![],
            });
            let columns: Vec<CheckedType> = fields.iter().map(|f| f.value_type.clone()).chain(rest.iter().cloned()).collect();
            if let Some(mut found) = self.missing_rows(&columns, &sub) {
                let tail = found.split_off(arity);
                let name = self.design.declaration_data(variant).name.as_ref().map_or("", |n| n.text.as_str());
                let spelled = if arity == 0 { format!("{enum_name}::{name}") } else { format!("{enum_name}::{}", Self::spell_fields(name, &fields, &found)) };
                return Some(Self::prefixed(spelled, tail));
            }
        }
        None
    }

    /// An integer column over `lo..=hi`: the range is cut where a row's interval starts or ends,
    /// and each piece keeps the rows that hold all of it.
    fn missing_integers(&self, lo: i128, hi: i128, rest: &[CheckedType], rows: &[Row]) -> Option<Vec<String>> {
        let mut cuts: Vec<i128> = vec![lo];
        for row in rows {
            if let Some(Covers::Integers(a, b)) = row.first() {
                cuts.extend([(*a).clamp(lo, hi + 1), (*b + 1).clamp(lo, hi + 1)]);
            }
        }
        cuts.push(hi + 1);
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (from, to) = (pair[0], pair[1] - 1);
            let sub = Self::specialize(rows, |c| match c {
                Covers::All => vec![vec![]],
                Covers::Integers(a, b) if *a <= from && to <= *b => vec![vec![]],
                _ => vec![],
            });
            if let Some(found) = self.missing_rows(rest, &sub) {
                return Some(Self::prefixed(Self::run(from, to), found));
            }
        }
        None
    }

    /// `first` alone, or `first..=last`.
    fn run(first: i128, last: i128) -> String {
        if first == last { first.to_string() } else { format!("{first}..={last}") }
    }
}
