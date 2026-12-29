//! The forms that take their type from their position (§1.4.2, §1.4.4): an integer or float literal with no suffix, a variant
//! of a generic enum whose type argument nothing in it gives (`None`), a one-field variant of such an enum over such a form
//! (`Some(3)`) and a call of a generic function whose result is what such forms give its type parameter. An argument of a generic call written so teaches the call nothing on its own: the call learns
//! from its other arguments first, then from the type its position gives, and the form takes what they found.

use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, PomResolution};

use super::ExpressionTyping;
use crate::types::{CheckedType, GenericValue};

/// The kind of a number literal with no suffix, whose type is an inference variable (§1.4.2, §1.4.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum OpenLiteralKind {
    /// `1.5`: `Float<_>`, any float type.
    Float,
    /// `7`: `{integer}`, any integer type.
    Integer,
}

impl OpenLiteralKind {
    /// Whether the variable of such a literal may be `ty`.
    fn fits(self, ty: &CheckedType) -> bool {
        match self {
            OpenLiteralKind::Float => ty.is_float() || matches!(ty, CheckedType::GenericFloat { .. }),
            OpenLiteralKind::Integer => ty.is_integer(),
        }
    }
}

/// A form whose type its position gives, by what it may become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::types) enum WaitingForm {
    /// A number literal with no suffix: any type its kind takes.
    Literal(OpenLiteralKind),
    /// A variant of the generic enum `enumeration` whose type arguments its own fields leave open (`None`), or whose one field
    /// is of the argument at position `payload.0` and is itself a form that waits (`Some(3)`): any instance of the enum
    /// whose argument that form may become.
    Variant {
        /// The generic enum the variant belongs to.
        enumeration: DeclarationId,
        /// The position of the type argument the one field is of, and the form of the field's value; none for a unit variant.
        payload: Option<(usize, Box<WaitingForm>)>,
    },
    /// A tuple written with a part that waits (`(4, false)`): any tuple whose part at that position the part's form may become;
    /// a part with a type of its own has none.
    Tuple(Vec<Option<WaitingForm>>),
    /// An array written with an item that waits (`[1, 2]`), or with no item (`[]`, which waits whole): any array whose item
    /// type every item's form may become.
    Array(Vec<Option<WaitingForm>>),
}

impl WaitingForm {
    /// Whether the form has no type to weigh an `impl` by until its expected type gives one: a variant whose type arguments
    /// its fields leave open (`None`), or a tuple or an array with such a part. A literal has its own forms to weigh.
    pub(in crate::types) fn needs_its_expected_type(&self) -> bool {
        match self {
            WaitingForm::Literal(_) => false,
            WaitingForm::Variant { payload: None, .. } => true,
            WaitingForm::Variant { payload: Some((_, form)), .. } => form.needs_its_expected_type(),
            // `[]` has no element to give its type: it waits for the type its position gives (§1.4.4)
            WaitingForm::Array(parts) if parts.is_empty() => true,
            WaitingForm::Tuple(parts) | WaitingForm::Array(parts) => parts.iter().flatten().any(WaitingForm::needs_its_expected_type),
        }
    }

    /// Whether the form is a literal with no suffix, or a variant holding one (`Some(1.5)`, `Some(3)`): it has a type of its
    /// own, `Float<_>` or `{integer}` (or the enum over it), an inference variable (§1.4.4), so only the enum's choice waits in it.
    pub(in crate::types) fn is_literal(&self) -> bool {
        match self {
            WaitingForm::Literal(_) => true,
            WaitingForm::Variant { payload: Some((_, form)), .. } => form.is_literal(),
            WaitingForm::Variant { payload: None, .. } | WaitingForm::Tuple(_) | WaitingForm::Array(_) => false,
        }
    }

    /// Whether the form may become a value of `ty`; a type parameter still open may be anything.
    pub(in crate::types) fn fits(&self, ty: &CheckedType) -> bool {
        match (self, ty) {
            (_, CheckedType::Param(_)) => true,
            (WaitingForm::Literal(kind), ty) => kind.fits(ty),
            (WaitingForm::Variant { enumeration, payload }, CheckedType::Enum(nominal)) if nominal.declaration == *enumeration => payload.as_ref().is_none_or(|(position, form)| match nominal.arguments.get(*position) {
                Some(GenericValue::Type(held)) => form.fits(held),
                _ => true,
            }),
            (WaitingForm::Array(forms), CheckedType::Array(item, _)) => forms.iter().all(|form| form.as_ref().is_none_or(|form| form.fits(item))),
            (WaitingForm::Tuple(forms), CheckedType::Tuple(items)) => forms.len() == items.len() && forms.iter().zip(items).all(|(form, item)| form.as_ref().is_none_or(|form| form.fits(item))),
            _ => false,
        }
    }
}

impl ExpressionTyping<'_, '_> {
    /// The form `expr` is when its type is the one its position gives, through parentheses; `None` for an expression with a
    /// type of its own (a suffixed literal among them).
    pub(in crate::types) fn waiting_form(&mut self, expr: BodyExpressionId) -> Option<WaitingForm> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.waiting_form(inner),
            BodyExpressionKind::Literal(_) => self.open_literal(expr).map(WaitingForm::Literal),
            BodyExpressionKind::Path(_) => match self.open_variant(expr)? {
                (enumeration, None) => Some(WaitingForm::Variant { enumeration, payload: None }),
                (_, Some(_)) => None,
            },
            BodyExpressionKind::Call { callee, arguments, .. } if arguments.len() == 1 && self.open_variant(callee).is_some_and(|(_, payload)| payload.is_some()) => {
                let (enumeration, position) = self.open_variant(callee)?;
                let payload = self.waiting_form(arguments[0].value)?;
                Some(WaitingForm::Variant { enumeration, payload: Some((position?, Box::new(payload))) })
            }
            BodyExpressionKind::Call { callee, arguments, .. } => self.generic_call_form(callee, &arguments),
            BodyExpressionKind::Tuple(parts) => self.parts_form(&parts).map(WaitingForm::Tuple),
            BodyExpressionKind::Array(parts) if parts.is_empty() => Some(WaitingForm::Array(Vec::new())),
            BodyExpressionKind::Array(parts) => self.parts_form(&parts).map(WaitingForm::Array),
            BodyExpressionKind::ArrayRepeat { element, .. } => self.parts_form(&[element]).map(WaitingForm::Array),
            _ => None,
        }
    }

    /// Whether `expr` needs the type its position gives before it can be typed: a form that waits other than a literal
    /// (`None`, `[]`, a generic call whose result only its position gives) and a closure, whose parameters
    /// of no written type take theirs from the type expected of it (§1.5.14). Such an argument is typed only against its
    /// parameter, never ahead of it with no type expected.
    pub(in crate::types) fn waits_for_its_type(&mut self, expr: BodyExpressionId) -> bool {
        self.closure_expression(expr).is_some() || self.waiting_form(expr).is_some_and(|form| !form.is_literal())
    }

    /// The form of each of `parts`, a tuple's or an array's; `None` when no part waits, for then the whole has a type of its own.
    fn parts_form(&mut self, parts: &[BodyExpressionId]) -> Option<Vec<Option<WaitingForm>>> {
        let forms: Vec<Option<WaitingForm>> = parts.iter().map(|part| self.waiting_form(*part)).collect();
        forms.iter().any(Option::is_some).then_some(forms)
    }

    /// Whether `expr` is a unit variant of a generic enum, through parentheses (`None`): a value that takes the type of its position.
    pub(super) fn is_open_unit_variant(&mut self, expr: BodyExpressionId) -> bool {
        matches!(self.waiting_form(expr), Some(WaitingForm::Variant { payload: None, .. }))
    }

    /// The generic enum the path `expr` names a variant of, when the variant leaves the enum's type arguments open: a unit
    /// variant (`None`), or one with one field of one of the enum's own type parameters, with the position of that parameter
    /// (`Some`). `None` for any other path, a variant of a type that is not generic among them, and a path that writes the
    /// enum's arguments (`None::<f64>`, `Option::<f64>::None`, §3.8.5).
    pub(in crate::types) fn open_variant(&mut self, expr: BodyExpressionId) -> Option<(DeclarationId, Option<usize>)> {
        let Some(PomResolution::Declaration(variant)) = self.callee_resolution(expr) else { return None };
        if let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind
            && self.state.design.path_node(*path).segments.iter().rev().take(2).any(|segment| segment.arguments.is_some())
        {
            return None;
        }
        if !matches!(self.state.design.declaration_data(variant).kind, DeclarationKind::Variant(_)) {
            return None;
        }
        let enumeration = self.state.design.declaration_data(variant).parent?;
        self.state.design.declaration_data(enumeration).generics_span?;
        let fields = self.fields_of(variant)?;
        match fields.as_slice() {
            [] => Some((enumeration, None)),
            [field] => {
                let CheckedType::Param(parameter) = field.value_type else { return None };
                let position = self.generics().generic_signature(enumeration).parameters().iter().position(|candidate| candidate.declaration == parameter)?;
                Some((enumeration, Some(position)))
            }
            _ => None,
        }
    }

    /// The form of a call of a generic function, its arguments not written in `<..>`, whose result is its type parameter `T`
    /// and whose arguments for `T` (or `T?`) all wait in one form (`idt(3)`, §1.4.4): `T`, so the call, is then the type its
    /// position gives. `None` when an argument for a parameter that names a type parameter otherwise has a type of its own.
    fn generic_call_form(&mut self, callee: BodyExpressionId, arguments: &[BodyArgument]) -> Option<WaitingForm> {
        let Some(PomResolution::Declaration(function)) = self.callee_resolution(callee) else { return None };
        let written = match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().is_some_and(|segment| segment.arguments.is_some()),
            _ => true,
        };
        if written || self.state.design.declaration_data(function).generics_span.is_none() || arguments.iter().any(|argument| argument.name.is_some() || argument.forward) {
            return None;
        }
        let (params, CheckedType::Param(parameter)) = self.declared_signature(function)? else { return None };
        if params.len() != arguments.len() {
            return None;
        }
        let own = CheckedType::Param(parameter);
        let mut found: Option<WaitingForm> = None;
        for (declared, argument) in params.iter().zip(arguments) {
            let form = match declared {
                declared if *declared == own => self.waiting_form(argument.value)?,
                CheckedType::Enum(nominal) if nominal.arguments == [GenericValue::Type(own.clone())] => match self.waiting_form(argument.value)? {
                    WaitingForm::Variant { enumeration, payload: Some((_, payload)) } if enumeration == nominal.declaration => *payload,
                    WaitingForm::Variant { enumeration, payload: None } if enumeration == nominal.declaration => continue,
                    form => form,
                },
                declared if declared.has_param() => return None,
                _ => continue,
            };
            if found.as_ref().is_some_and(|before| *before != form) {
                return None;
            }
            found = Some(form);
        }
        found
    }

    /// Whether a value of `form`, given for a parameter declared `declared` and read `ty` with what is found so far, may
    /// become a `ty`: as it is, or, where `declared` is a `Lift` position (`T?`, §3.2.3), as a type a `Lift` impl of `ty`
    /// accepts, one step. A bare type parameter lifts nothing (`lifts_into`).
    pub(in crate::types) fn takes_form(&mut self, declared: &CheckedType, ty: &CheckedType, form: &WaitingForm) -> bool {
        form.fits(ty) || (!matches!(declared, CheckedType::Param(_)) && self.lift_sources(ty).iter().any(|source| form.fits(source)))
    }

    /// Whether a value of type `given`, at a parameter declared `declared` and read `ty` with what is found so far, may be a
    /// `ty`: a type still open takes anything; else `given` fits `ty` or, where `declared` is a `Lift` position (§3.2.3), a
    /// type a `Lift` impl of `ty` accepts, one step.
    pub(in crate::types) fn takes_type(&mut self, declared: &CheckedType, ty: &CheckedType, given: &CheckedType) -> bool {
        ty.has_param() || given.fits(ty) || (!matches!(declared, CheckedType::Param(_)) && self.lift_sources(ty).iter().any(|source| given.fits(source)))
    }
}
