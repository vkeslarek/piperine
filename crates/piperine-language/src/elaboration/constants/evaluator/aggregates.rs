//! The aggregates of a const expression: tuples, arrays, structs and enum variants made and read by field and index (§3.2).

use piperine_ir::{TypeConstant, IrReal};
use crate::elaboration::value::compound::EnumLayout;
use super::{CompositeKind, Bindings, ConstEval, ConstFault};
use crate::refusal::forms::{ConstantForm, StructureForm, ValueForm};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, LanguageItem, PomResolution};
use crate::types::{Length, Nominal, CheckedType};

impl ConstEval<'_, '_> {
    /// `(a, b, ..)`: its operands evaluated in the order written.
    pub(super) fn tuple_value(&mut self, items: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let parts = items.iter().map(|item| self.fold(*item, bindings)).collect::<Result<Vec<_>, _>>()?;
        Ok(self.make(CompositeKind::Tuple, parts))
    }

    /// `[a, b, ..]`.
    pub(super) fn array_value(&mut self, items: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let parts = items.iter().map(|item| self.fold(*item, bindings)).collect::<Result<Vec<_>, _>>()?;
        Ok(self.make(CompositeKind::Array, parts))
    }

    /// `[x; N]`: `x` evaluated once, `N` copies of it.
    pub(super) fn repeat_value(&mut self, expr: BodyExpressionId, element: BodyExpressionId, length: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let count = match self.integer(length) {
            Some(count) => count as usize,
            None => match self.fold(length, bindings)? {
                TypeConstant::Integer(count) if count >= 0 => count as usize,
                _ => return Err(ConstFault::refused(expr, ConstantForm::ArrayLengthThatIsNotNonNegative)),
            },
        };
        let value = self.fold(element, bindings)?;
        Ok(self.make(CompositeKind::Array, vec![value; count]))
    }

    /// `Name { field: value, .. }` of a struct or an enum variant: its fields in declaration order,
    /// evaluated in the order written (§1.3.11).
    pub(super) fn struct_value(&mut self, expr: BodyExpressionId, path: crate::pom::PathId, inits: &[BodyFieldInitializer], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let owner = match self.typed(expr) {
            Some(CheckedType::Struct(Nominal { declaration: decl, .. })) => decl,
            _ => match self.design.path_node(path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(variant)) if matches!(self.design.declaration_data(variant).kind, DeclarationKind::Variant(_)) => variant,
                _ => return Err(ConstFault::refused(expr, ValueForm::StructExpressionThatNamesNeitherStructNor)),
            },
        };
        let layout: Vec<DeclarationId> = self.types.fields(owner).map(|fields| fields.iter().map(|f| f.declaration).collect()).unwrap_or_default();
        let mut parts: Vec<Option<TypeConstant>> = vec![None; layout.len()];
        for init in inits {
            let at = match init.resolution {
                PomResolution::Declaration(field) => layout.iter().position(|f| *f == field),
                _ => None,
            };
            let Some(at) = at else {
                return Err(ConstFault::refused(expr, ConstantForm::FieldStructDoesNotHave));
            };
            parts[at] = Some(self.fold(init.value, bindings)?);
        }
        let Some(parts) = parts.into_iter().collect::<Option<Vec<_>>>() else {
            return Err(ConstFault::refused(expr, ConstantForm::StructExpressionThatLeavesFieldOut));
        };
        self.owned(expr, owner, parts)
    }

    /// `Name(a, b)` of a tuple struct or a variant with positional fields.
    pub(super) fn constructor_value(&mut self, expr: BodyExpressionId, owner: DeclarationId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let parts = args.iter().map(|arg| self.fold(*arg, bindings)).collect::<Result<Vec<_>, _>>()?;
        self.owned(expr, owner, parts)
    }

    /// The value of the struct or variant `owner` with `parts`.
    pub(super) fn owned(&mut self, expr: BodyExpressionId, owner: DeclarationId, parts: Vec<TypeConstant>) -> Result<TypeConstant, ConstFault> {
        match self.design.declaration_data(owner).kind {
            DeclarationKind::Struct(_) => Ok(self.make(CompositeKind::Struct, parts)),
            DeclarationKind::Variant(_) => match EnumLayout::variant_tag(self.design, owner) {
                Some(position) => Ok(self.make(CompositeKind::Variant(position as u32), parts)),
                None => Err(ConstFault::refused(expr, ValueForm::VariantOutsideItsEnum)),
            },
            _ => Err(ConstFault::refused(expr, ConstantForm::ValueBuiltFromNameThatIsNeither)),
        }
    }

    /// The declaration a callee names when the call builds a struct or a variant.
    pub(super) fn constructed(&self, callee: BodyExpressionId) -> Option<DeclarationId> {
        let mut callee = callee;
        while let BodyExpressionKind::Parenthesized(inner) = &self.design.expression_node(callee).kind {
            callee = *inner;
        }
        let BodyExpressionKind::Path(path) = &self.design.expression_node(callee).kind else { return None };
        match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(d)) if matches!(self.design.declaration_data(d).kind, DeclarationKind::Struct(_) | DeclarationKind::Variant(_)) => Some(d),
            _ => None,
        }
    }

    /// Whether any variant of the enum that has `variant` has a field: then its values are
    /// variants held with their parts, not tags.
    pub(super) fn enum_has_fields(&self, variant: DeclarationId) -> bool {
        let Some(parent) = self.design.declaration_data(variant).parent else { return false };
        self.design.declaration_data(parent).children.iter().any(|v| self.types.fields(*v).is_some_and(|fields| !fields.is_empty()))
    }

    /// A unit struct or a unit variant of an enum with fields named as a value; `None` for any other
    /// name.
    pub(super) fn unit_value(&mut self, decl: DeclarationId) -> Option<TypeConstant> {
        match self.design.declaration_data(decl).kind {
            DeclarationKind::Struct(_) => Some(self.make(CompositeKind::Struct, Vec::new())),
            DeclarationKind::Variant(_) if self.enum_has_fields(decl) => {
                let position = EnumLayout::variant_tag(self.design, decl)?;
                Some(self.make(CompositeKind::Variant(position as u32), Vec::new()))
            }
            _ => None,
        }
    }

    /// Whether a path resolves to the declaration of the language item `item`.
    pub(super) fn names_item(&self, path: crate::pom::PathId, item: LanguageItem) -> bool {
        self.design.path_node(path).segments.last().is_some_and(|segment| self.design.language_items().names(segment.resolution, item))
    }

    /// Whether a callee expression names the language item `item`, through parentheses.
    pub(super) fn callee_names_item(&self, callee: BodyExpressionId, item: LanguageItem) -> bool {
        match &self.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.names_item(*path, item),
            BodyExpressionKind::Parenthesized(inner) => self.callee_names_item(*inner, item),
            _ => false,
        }
    }

    /// `lo..hi`, `lo..=hi`, `lo..`, `..hi`: a range value.
    pub(super) fn range_value(&mut self, lo: Option<BodyExpressionId>, hi: Option<BodyExpressionId>, inclusive: bool, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let mut parts = Vec::new();
        for bound in lo.iter().chain(hi.iter()) {
            parts.push(self.fold(*bound, bindings)?);
        }
        Ok(self.make(CompositeKind::Range { low: lo.is_some(), high: hi.is_some(), inclusive }, parts))
    }

    /// `logic("10xx")` (§22.1.4) written in a constant context: the `Logic<N>` struct whose two planes the literal pattern
    /// names. A pattern that is no literal is a fault (it needs the text known where it is read).
    pub(super) fn logic_literal(&mut self, expr: BodyExpressionId, args: &[BodyExpressionId]) -> Result<TypeConstant, ConstFault> {
        let text = match args.first().map(|arg| &self.design.expression_node(*arg).kind) {
            Some(BodyExpressionKind::Literal(lit)) => lit.str_value(),
            _ => None,
        };
        let Some(text) = text else { return Err(ConstFault::refused(expr, ConstantForm::LogicPatternThatIsNoLiteral)) };
        let pattern = crate::types::LogicPattern::parse(&text).map_err(|_| ConstFault::refused(expr, ConstantForm::LogicPatternWithCharacterThatNamesNo))?;
        let (binary, value) = pattern.planes();
        Ok(self.make(CompositeKind::Struct, vec![TypeConstant::Integer(binary as i128), TypeConstant::Integer(value as i128)]))
    }

    /// `T::default()` (H.8 rule 4): `false`, zero, `None`, and the tuple, array or struct of defaults.
    pub(super) fn default_value(&mut self, expr: BodyExpressionId, ty: &CheckedType) -> Result<TypeConstant, ConstFault> {
        match ty {
            CheckedType::F64 => Ok(TypeConstant::Real(IrReal::new(0.0))),
            CheckedType::Bool => Ok(TypeConstant::Bool(false)),
            CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) => Ok(TypeConstant::Integer(0)),
            CheckedType::Option(_) => Ok(self.make(CompositeKind::Option, Vec::new())),
            CheckedType::Tuple(items) => {
                let parts = items.iter().map(|item| self.default_value(expr, item)).collect::<Result<Vec<_>, _>>()?;
                Ok(self.make(CompositeKind::Tuple, parts))
            }
            CheckedType::Array(element, Length::Fixed(count)) => {
                let part = self.default_value(expr, element)?;
                Ok(self.make(CompositeKind::Array, vec![part; *count as usize]))
            }
            CheckedType::Struct(Nominal { declaration: decl, .. }) => {
                let fields: Vec<CheckedType> = self.types.fields(*decl).map(|fields| fields.iter().map(|f| f.value_type.clone()).collect()).unwrap_or_default();
                let parts = fields.iter().map(|field| self.default_value(expr, field)).collect::<Result<Vec<_>, _>>()?;
                Ok(self.make(CompositeKind::Struct, parts))
            }
            _ => Err(ConstFault::refused(expr, ConstantForm::DefaultOfThisType)),
        }
    }

    /// `e.name` and `e.0` over a tuple or a struct.
    pub(super) fn field_value(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, name: &str, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let whole = self.fold(recv, bindings)?;
        // `self.vth0` of a template: the param it binds, else the module's default (`templates.rs`)
        if matches!(self.typed(recv), Some(CheckedType::Module(_))) {
            return self.template_param(expr, whole, name);
        }
        let (_, parts) = self.parts_of(expr, whole, "a field read of a value")?;
        let at = self.field_position(recv, name).ok_or(ConstFault::refused(expr, ConstantForm::FieldValueDoesNotHave))?;
        parts.get(at).copied().ok_or(ConstFault::refused(expr, ConstantForm::FieldOutOfRange))
    }

    /// The position of the field `name` of the tuple or struct `recv` is.
    pub(super) fn field_position(&self, recv: BodyExpressionId, name: &str) -> Option<usize> {
        match self.typed(recv)? {
            CheckedType::Tuple(_) => name.parse().ok(),
            CheckedType::Struct(Nominal { declaration: decl, .. }) => {
                let fields = self.types.fields(decl)?;
                match name.parse::<usize>() {
                    Ok(position) if fields.iter().all(|f| f.name.is_none()) => Some(position),
                    _ => fields.iter().position(|f| f.name.as_deref() == Some(name)),
                }
            }
            _ => None,
        }
    }

    /// `a[i]` and `a[i..j]` over an array: an index out of range is a panic naming the expression
    /// (§1 rule 11, §1.5.25);
    pub(super) fn index_value(&mut self, expr: BodyExpressionId, base: BodyExpressionId, index: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let whole = self.fold(base, bindings)?;
        let (_, elements) = self.parts_of(expr, whole, "an index into a value")?;
        let index_node = self.design.expression_node(index).kind.clone();
        if let BodyExpressionKind::Range { low: lo, high: hi, inclusive } = index_node {
            return self.slice_value(expr, &elements, (lo, hi, inclusive), bindings);
        }
        match self.fold(index, bindings)? {
            TypeConstant::Integer(at) => match usize::try_from(at).ok().and_then(|at| elements.get(at)) {
                Some(element) => Ok(*element),
                None => Err(ConstFault::Panic { expression: expr, what: format!("the index {at} is out of range for an array of {} elements (§1.5.25)", elements.len()) }),
            },
            _ => Err(ConstFault::refused(expr, StructureForm::IndexThatIsNotInteger)),
        }
    }

    /// `a[i..j]`: the array of the elements `i` to `j - 1`; a missing bound is the array's end.
    pub(super) fn slice_value(&mut self, expr: BodyExpressionId, elements: &[TypeConstant], (lo, hi, inclusive): (Option<BodyExpressionId>, Option<BodyExpressionId>, bool), bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let bound = |this: &mut Self, bound: Option<BodyExpressionId>, default: usize| -> Result<usize, ConstFault> {
            match bound {
                None => Ok(default),
                // a bound written as a literal or a const name has no type of its own (§1.2.5, as an array length)
                Some(bound) if let Some(at) = this.integer(bound) => Ok(at as usize),
                Some(bound) => match this.fold(bound, bindings)? {
                    TypeConstant::Integer(at) if at >= 0 => Ok(at as usize),
                    _ => Err(ConstFault::refused(expr, ConstantForm::RangeIndexBoundThatIsNotNon)),
                },
            }
        };
        let start = bound(self, lo, 0)?;
        let end = bound(self, hi, elements.len())? + usize::from(inclusive && hi.is_some());
        if start > end || end > elements.len() {
            return Err(ConstFault::Panic { expression: expr, what: format!("the range {start}..{end} is out of range for an array of {} elements (§1.5.25)", elements.len()) });
        }
        Ok(self.make(CompositeKind::Array, elements[start..end].to_vec()))
    }
}
