//! `MethodSignature`: the checks of a method's signature that `rustc` cannot make for `#[function]` and
//! `#[reaction]`: a plain `&self` method (E9) that returns what its kind returns (E8).

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::{GenericArgument, ImplItemFn, PathArguments, ReturnType, Type};

use crate::authoring_error::{AuthoringError, ReturnKind};

/// The checks of a method's signature that `rustc` cannot make for the attribute.
pub struct MethodSignature;

impl MethodSignature {
    /// A plain method (E9) that returns what a method of `kind` returns (E8).
    pub fn check(item: &ImplItemFn, kind: ReturnKind) -> syn::Result<()> {
        Self::plain(item)?;
        Self::returns(&item.sig.output, item.sig.paren_token.span.close(), kind)
    }

    /// No `async`, no `unsafe`, no generic and a `&self` receiver: else E9, at the offending token.
    fn plain(item: &ImplItemFn) -> syn::Result<()> {
        let signature = &item.sig;
        let refused = |span: Span| AuthoringError::NotAPlainMethod { span }.to_parse_error();
        if let Some(token) = &signature.asyncness {
            return Err(refused(token.span));
        }
        if let Some(token) = &signature.unsafety {
            return Err(refused(token.span));
        }
        if !signature.generics.params.is_empty() || signature.generics.where_clause.is_some() {
            return Err(refused(signature.generics.span()));
        }
        match signature.receiver() {
            Some(receiver) if receiver.reference.is_some() && receiver.mutability.is_none() && receiver.colon_token.is_none() => Ok(()),
            Some(receiver) => Err(refused(receiver.span())),
            None => Err(refused(signature.ident.span())),
        }
    }

    /// The return type of the kind, written with any path to its two parts: else E8, at the return type (or, when
    /// none is written, just after the parameters).
    fn returns(output: &ReturnType, after_parameters: Span, kind: ReturnKind) -> syn::Result<()> {
        let refused = |span: Span| AuthoringError::WrongReturnType { kind, span }.to_parse_error();
        let ReturnType::Type(_, written) = output else {
            return Err(refused(after_parameters));
        };
        match Self::result_arguments(written) {
            Some([success, fault]) if kind.is_success(&success) && Self::last_segment_is(&fault, "Fault") => Ok(()),
            _ => Err(refused(written.span())),
        }
    }

    /// The two type arguments of a `Result<A, B>`, if `written` is one.
    fn result_arguments(written: &Type) -> Option<[Type; 2]> {
        let Type::Path(path) = written else { return None };
        let last = path.path.segments.last()?;
        let PathArguments::AngleBracketed(arguments) = &last.arguments else { return None };
        let types: Vec<Type> = arguments
            .args
            .iter()
            .filter_map(|argument| match argument {
                GenericArgument::Type(value) => Some(value.clone()),
                _ => None,
            })
            .collect();
        (last.ident == "Result").then_some(())?;
        types.try_into().ok()
    }

    /// Whether `written` is a path whose last segment is `name`.
    pub fn last_segment_is(written: &Type, name: &str) -> bool {
        matches!(written, Type::Path(path) if path.path.segments.last().is_some_and(|segment| segment.ident == name))
    }
}
