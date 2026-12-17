//! The forms that take their type from their position (§1.4.2, §1.4.4): an integer or float literal with no suffix, `None`,
//! `Some` of such a form and a call of a generic function whose result is what such forms give its type parameter. An argument of a generic call written so teaches the call nothing on its own: the call learns
//! from its other arguments first, then from the type its position gives, and the form takes what they found.

use crate::pom::{BodyArgument, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};

use super::ExpressionTyping;
use crate::types::CheckedType;

/// A form whose type its position gives, by what it may become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::types) enum WaitingForm {
    /// An integer literal with no suffix: any integer type.
    Integer,
    /// A float literal with no suffix: any float type.
    Float,
    /// `None`: any `Option`.
    Nothing,
    /// `Some(e)`: an `Option` whose payload `e` may become.
    Something(Box<WaitingForm>),
}

impl WaitingForm {
    /// Whether the form is a float literal with no suffix, or `Some` of one: it has the type `Float<_>` (or `Float<_>?`) of
    /// its own, whose width is an inference variable (§1.4.4), so only an `Option`'s choice waits in it.
    pub(in crate::types) fn is_float_literal(&self) -> bool {
        match self {
            WaitingForm::Float => true,
            WaitingForm::Something(payload) => payload.is_float_literal(),
            WaitingForm::Integer | WaitingForm::Nothing => false,
        }
    }

    /// Whether the form may become a value of `ty`; a type parameter still open may be anything.
    pub(in crate::types) fn fits(&self, ty: &CheckedType) -> bool {
        match (self, ty) {
            (_, CheckedType::Param(_)) => true,
            (WaitingForm::Integer, ty) => ty.is_integer(),
            (WaitingForm::Float, ty) => ty.is_float() || matches!(ty, CheckedType::GenericFloat { .. }),
            (WaitingForm::Nothing, CheckedType::Option(_)) => true,
            (WaitingForm::Something(payload), CheckedType::Option(inner)) => payload.fits(inner),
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
            BodyExpressionKind::Literal(_) if self.integer_literal_waits(expr) => Some(WaitingForm::Integer),
            BodyExpressionKind::Literal(_) if self.bare_float_literal(expr) => Some(WaitingForm::Float),
            BodyExpressionKind::Path(_) if self.is_none_literal(expr) => Some(WaitingForm::Nothing),
            BodyExpressionKind::Call { callee, arguments, .. } if arguments.len() == 1 && self.callee_resolution(callee).is_some_and(|resolution| self.state.design.language_items().names(resolution, LanguageItem::OptionSome)) => {
                self.waiting_form(arguments[0].value).map(|payload| WaitingForm::Something(Box::new(payload)))
            }
            BodyExpressionKind::Call { callee, arguments, .. } => self.generic_call_form(callee, &arguments),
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
                CheckedType::Option(inner) if **inner == own => match self.waiting_form(argument.value)? {
                    WaitingForm::Something(payload) => *payload,
                    WaitingForm::Nothing => continue,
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
