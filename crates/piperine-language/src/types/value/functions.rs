//! Functions and constants of the reachable set: the declared signature of a function, its body against its result, and
//! the initializer of a `const`.

use crate::refusal::forms::ValueForm;
use crate::pom::{BlockNode, DeclarationData, DeclarationId, DeclarationKind, FileId, FnParamData, LanguageItem};

use super::ExpressionTyping;
use super::flow::ExitFrame;
use crate::types::check::TypeCheckContext;
use crate::types::stage::FunctionBodyPositions;
use crate::types::{Obligation, CheckedType};
use crate::types::generics::tables::GenericsTables;

/// The parts of a function signature, each typed on its own.
pub(in crate::types) struct SignatureParts {
    params: Vec<(DeclarationId, Option<CheckedType>)>,
    return_type: Option<CheckedType>,
    ok: bool,
}

impl ExpressionTyping<'_, '_> {
    /// `const NAME: T = value;`: typed by its declared type, its initializer checked once.
    pub(in crate::types) fn constant(&mut self, decl: DeclarationId) {
        let DeclarationKind::Const(data) = self.state.design.declaration_data(decl).kind.clone() else { return };
        let Some(ty) = self.lower_type(data.value_type) else { return };
        match data.value {
            Some(value) => {
                self.state.positions.note(value, 1, "the initializer of a `const`");
                self.within(TypeCheckContext::Const, |this| this.expressions().check(value, &ty))
            }
            None => {
                let d = self.state.design.declaration_data(decl);
                let (file, span) = (d.file, d.span);
                let name = d.name.as_ref().map_or_else(String::new, |name| name.text.clone());
                // §3.7.1: a trait's `const` may have no value, each `impl` gives it; §3.9.2: any other `const` has a value.
                let in_trait = d.parent.is_some_and(|parent| matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Trait(_)));
                if !in_trait {
                    self.coded(file, "E0188", span, format!("the `const` `{name}` has no value"), "a `const` outside a trait has a value");
                }
            }
        }
    }

    /// The declared parameter types and result of a function, or `None` after a `P0001`.
    pub(in crate::types) fn signature(&mut self, decl: DeclarationId) -> Option<(Vec<CheckedType>, CheckedType)> {
        let data = self.state.design.declaration_data(decl);
        if data.generics_span.is_some() {
            // a use of a generic function binds its arguments after inference (T20, T21): until then
            // a call or a function value of one is outside the subset
            let (file, span) = (data.file, data.span);
            self.refuse(file, span, ValueForm::GenericFunction);
            return None;
        }
        let parts = self.signature_parts(decl)?;
        let params: Option<Vec<CheckedType>> = parts.params.iter().map(|(_, ty)| ty.clone()).collect();
        match (parts.ok, params, parts.return_type) {
            (true, Some(params), Some(ret)) => Some((params, ret)),
            _ => None,
        }
    }

    /// The declared parameter types and result of a function whatever its generics: a generic
    /// function's mention its type parameters as `CheckedType::Param`. `None` after a refusal.
    pub(in crate::types) fn declared_signature(&mut self, decl: DeclarationId) -> Option<(Vec<CheckedType>, CheckedType)> {
        let parts = self.signature_parts(decl)?;
        let params: Option<Vec<CheckedType>> = parts.params.iter().map(|(_, ty)| ty.clone()).collect();
        match (parts.ok, params, parts.return_type) {
            (true, Some(params), Some(ret)) => Some((params, ret)),
            _ => None,
        }
    }

    /// The signature piece by piece: each parameter with its type if it has one, the result if
    /// it has one, and whether the signature as a whole is inside the subset. A refused piece
    /// does not stop the others from being typed, so the body can still be checked.
    pub(in crate::types) fn signature_parts(&mut self, decl: DeclarationId) -> Option<SignatureParts> {
        // what the types of a generic signature defer (`[T; N + 1]`) is recorded under the function
        let generic_item = GenericsTables::scope_of(self.state.design, decl);
        let outer = self.state.generics.replace_generic_item(generic_item);
        let parts = self.signature_parts_of(decl);
        self.state.generics.replace_generic_item(outer);
        parts
    }

    /// [`ExpressionTyping::signature_parts`] with the generic item set.
    fn signature_parts_of(&mut self, decl: DeclarationId) -> Option<SignatureParts> {
        let data: DeclarationData = self.state.design.declaration_data(decl).clone();
        let DeclarationKind::Fn(f) = &data.kind else { return None };
        let mut ok = true;
        if data.generics_span.is_some() {
            // the list is held to §3.8; the parameters below are typed with `CheckedType::Param`, so the body
            // is checked once at its definition (Q1 (c))
            self.generics().generic_signature(decl);
        }
        // a generic `extern "intrinsic"` function (the library's `logic`, `matches_bits`, `parse_table`) is typed through
        // the generic path like any generic function; a core function of `std/core.msl` (§14) by its declared signature;
        // `finish`, `check` and `include_str`, which the engine runs, are typed as any function (§19 rule 4, §20), and so is
        // an `extern "intrinsic"` function of a trait `impl` in `std`, whose body the engine gives; the
        // other `extern` functions keep their refusal
        let typed_as_declared = self.state.design.language_items().item(decl).is_some_and(LanguageItem::is_typed_as_declared);
        let intrinsic_of_std = f.is_intrinsic() && self.state.design.is_function_of_a_trait_impl_in_std(decl);
        if f.abi.is_some() && data.generics_span.is_none() && !typed_as_declared && !intrinsic_of_std && !self.state.design.is_core_primitive(decl) {
            self.refuse(data.file, data.span, ValueForm::ExternFunction);
            ok = false;
        }
        let mut params = Vec::new();
        for child in data.children.iter().copied() {
            let DeclarationKind::FnParam(p) = &self.state.design.declaration_data(child).kind else { continue };
            let ty = match p {
                FnParamData::Named { value_type: ty } => self.lower_type(*ty),
                FnParamData::SelfValue => self.self_parameter(decl, child),
                FnParamData::Variadic { value_type: ty } => {
                    let written = self.lower_type(*ty);
                    self.named_variadic_type(decl, child, written)
                }
                FnParamData::Error => {
                    let d = self.state.design.declaration_data(child);
                    self.refuse(d.file, d.span, ValueForm::SelfParameter);
                    None
                }
            };
            ok &= ty.is_some();
            params.push((child, ty));
        }
        let ret = match f.return_type {
            Some(r) => self.lower_type(r),
            None => Some(CheckedType::Unit),
        };
        ok &= ret.is_some();
        Some(SignatureParts { params, return_type: ret, ok })
    }

    /// A function of the reachable set: its `where`, then its body against its declared result.
    /// A call to it is typed from the signature alone, so a recursive function never loops. A
    /// signature outside the subset is refused once and the body is still checked, with the
    /// parameters that could not be typed silent.
    pub(in crate::types) fn function(&mut self, decl: DeclarationId) {
        let generic_item = GenericsTables::scope_of(self.state.design, decl);
        let outer = self.state.generics.replace_generic_item(generic_item);
        self.function_of(decl);
        self.state.generics.replace_generic_item(outer);
    }

    /// [`ExpressionTyping::function`] with the generic item set.
    fn function_of(&mut self, decl: DeclarationId) {
        let Some(parts) = self.signature_parts(decl) else { return };
        let data = self.state.design.declaration_data(decl).clone();
        let DeclarationKind::Fn(f) = &data.kind else { return };
        // §3 rule 8: the `where` ranges over const generics and associated consts, which the
        // subset has none of. Checked before the parameters are typed, a read of a value
        // parameter in it is refused (`P0001`) and the specification gives a non-`bool`
        // condition no code of its own, so that is the plain mismatch.
        if let Some(cond) = f.where_ {
            if self.state.generics.generic_item() == Some(decl) {
                self.generics().defer(Obligation::Where { item: decl, condition: cond });
            }
            self.state.values.set_fn_where(true);
            self.state.positions.note(cond, 1, "the `where` of a `fn`");
            self.within(TypeCheckContext::Const, |this| this.expressions().check(cond, &CheckedType::Bool));
            self.state.values.set_fn_where(false);
        }
        for (param, ty) in parts.params {
            match ty {
                // QC3: §3 rule 7 makes a nature parameter a handle and says nothing of an array of them
                Some(array @ CheckedType::Array(..)) if array.is_carrier_element() => {
                    let (file, span) = (self.state.design.declaration_data(param).file, self.state.design.declaration_data(param).span);
                    self.refuse(file, span, ValueForm::ArrayOfCarriersAsFunctionParameter);
                    self.state.values.poison(param);
                }
                Some(ty) => {
                    self.modules().note_handle(param, &ty);
                    let ty = self.read_in_the_body(ty);
                    self.state.result.locals.insert(param, ty);
                }
                None => {
                    self.state.values.poison(param);
                }
            }
        }
        // before the body: a handle kept is `E0133`, not the mismatch the same span would also report
        self.modules().check_handle_uses(decl, parts.return_type.as_ref());
        self.state.values.begin_function(ExitFrame::new(parts.return_type.clone(), false));
        if let Some(body) = &f.body {
            let design = self.state.design;
            FunctionBodyPositions::note_block(&mut self.state.positions, design, body);
        }
        match (&f.body, parts.return_type) {
            (Some(body), Some(ret)) => self.function_body(body, &ret, data.file),
            (Some(body), None) => {
                self.statements(&body.statements, None);
            }
            // a function a trait declares has no body; its implementations do
            (None, _) if data.parent.is_some_and(|parent| matches!(self.state.design.declaration_data(parent).kind, DeclarationKind::Trait(_))) => {}
            // an `extern` function is implemented outside the language: its signature is all there is to check
            (None, _) if f.abi.is_some() => {}
            (None, _) => self.refuse(data.file, data.span, ValueForm::FunctionWithoutBody),
        }
        self.state.values.set_context(TypeCheckContext::Module);
    }

    /// The statements of a body against the declared result. A missing result is reported
    /// whatever else the body got wrong, since it is its own mistake.
    fn function_body(&mut self, body: &BlockNode, ret: &CheckedType, file: FileId) {
        if let Some(found) = self.statements(&body.statements, Some(ret))
            && !self.generics().compatible_at(file, body.span, &found, ret)
            && found != CheckedType::Never
        {
            self.mismatch(file, body.span, ret, &found);
        }
    }
}
