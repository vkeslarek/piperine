//! `_` in a written type (§1.2.12, §1.4.4): in the annotation of a `let`, of a closure parameter or of a closure result it
//! asks for the type to be inferred, as if the annotation were left out, or for the part of it that `_` stands for. The
//! part is the one of the type the initializer or the position gives that stands where `_` is written: `let a: [_; 2] = [x, x]`
//! pairs the `_` with the element type of the array found, and the written type is then lowered as any other, the type of each
//! `_` being what it was paired with. A `_` nothing gives a type is `E0181` where it is lowered (`lowering.rs`).

use crate::pom::{BodyTypeId, BodyTypeKind, FileId};

use super::ExpressionTyping;
use crate::types::{CheckedType, GenericValue};

impl ExpressionTyping<'_, '_> {
    /// Whether type node `ty` is a `_`, or holds one.
    pub(super) fn has_placeholder(&self, ty: BodyTypeId) -> bool {
        matches!(self.state.design.type_node(ty).kind, BodyTypeKind::Infer) || self.types_inside(ty).into_iter().any(|inner| self.has_placeholder(inner))
    }

    /// Whether type node `ty` is a bare `_`: the annotation of a parameter or a result that asks to be inferred as if left out.
    pub(super) fn is_bare_placeholder(&self, ty: BodyTypeId) -> bool {
        matches!(self.state.design.type_node(ty).kind, BodyTypeKind::Infer)
    }

    /// Pairs each `_` written in type node `ty` with the part of `found` standing where it is written, so that lowering `ty`
    /// gives that part for it. A written shape that holds a `_` and that `found` does not have (`[_; 2]` against a float) is
    /// a mismatch of types, `E0180` at it: the `_` cannot be filled by a value that is not of the shape written, which is no
    /// unfilled placeholder. Whether `ty` was filled.
    pub(super) fn fill_checked(&mut self, file: FileId, ty: BodyTypeId, found: &CheckedType) -> bool {
        let Some(unfilled) = self.fill_placeholders(ty, found) else { return true };
        let span = self.state.design.type_node(unfilled).span;
        let shape = BodyTypeShape::of(&self.state.design.type_node(unfilled).kind);
        let found = found.name(self.state.design);
        self.mismatch_text(file, span, shape.written(), &found);
        false
    }

    /// Pairs each `_` of `ty` with the part of `found` standing where it is written; the first written node that holds a `_` and
    /// whose shape `found` does not have, `None` when every one is paired.
    fn fill_placeholders(&mut self, ty: BodyTypeId, found: &CheckedType) -> Option<BodyTypeId> {
        let kind = self.state.design.type_node(ty).kind.clone();
        match (&kind, found) {
            (BodyTypeKind::Infer, _) => {
                self.state.values.fills.insert(ty, found.clone());
                None
            }
            (BodyTypeKind::Optional(inner), CheckedType::Enum(nominal)) if self.state.design.language_items().optional_type_declaration() == Some(nominal.declaration) => match nominal.arguments.as_slice() {
                [GenericValue::Type(payload)] => self.fill_placeholders(*inner, payload),
                _ => self.has_placeholder(ty).then_some(ty),
            },
            (BodyTypeKind::Array { element, .. }, CheckedType::Array(payload, _)) => self.fill_placeholders(*element, payload),
            (BodyTypeKind::Tuple(items), CheckedType::Tuple(parts)) if items.len() == parts.len() => items.iter().zip(parts).filter_map(|(item, part)| self.fill_placeholders(*item, part)).next(),
            (BodyTypeKind::FnPointer { params, return_type }, CheckedType::Fn(parts, result, _)) if params.len() == parts.len() => {
                let unfilled = params.iter().zip(parts).filter_map(|(param, part)| self.fill_placeholders(*param, part)).next();
                unfilled.or_else(|| return_type.and_then(|written| self.fill_placeholders(written, result)))
            }
            (BodyTypeKind::Path(_), CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) => {
                let arguments = nominal.arguments.iter().filter_map(|argument| if let GenericValue::Type(ty) = argument { Some(ty) } else { None });
                self.types_inside(ty).into_iter().zip(arguments).filter_map(|(written, part)| self.fill_placeholders(written, part)).next()
            }
            _ => self.has_placeholder(ty).then_some(ty),
        }
    }

    /// The type the annotation of a closure parameter or result writes, with the node that writes it. A bare `_` is the annotation
    /// left out, and one that holds a `_` is filled by `known`, the type the position gives; with none known it waits for
    /// [`Self::settle_open_annotation`].
    pub(super) fn written_closure_type(&mut self, annotation: Option<BodyTypeId>, known: Option<&CheckedType>) -> Option<(BodyTypeId, CheckedType)> {
        let annotation = annotation.filter(|annotation| !self.is_bare_placeholder(*annotation))?;
        match (self.has_placeholder(annotation), known) {
            (true, None) => None,
            (true, Some(known)) => {
                let file = self.state.design.declaration_data(self.state.design.type_node(annotation).owner).file;
                self.fill_checked(file, annotation, known).then(|| self.lower_type(annotation).map(|ty| (annotation, ty))).flatten()
            }
            (false, _) => self.lower_type(annotation).map(|ty| (annotation, ty)),
        }
    }

    /// The annotation of a closure result that holds a `_` and had no type known before the body: filled by the type `found` of
    /// the body, then held to the shape it writes (a mismatch where the two differ).
    pub(super) fn settle_open_annotation(&mut self, file: FileId, annotation: Option<BodyTypeId>, known: Option<&CheckedType>, found: &CheckedType) {
        let Some(annotation) = annotation.filter(|annotation| known.is_none() && !self.is_bare_placeholder(*annotation) && self.has_placeholder(*annotation)) else { return };
        if !self.fill_checked(file, annotation, found) {
            return;
        }
        if let Some(written) = self.lower_type(annotation).filter(|written| written != found) {
            let span = self.state.design.type_node(annotation).span;
            self.mismatch(file, span, &written, found);
        }
    }
}

/// What a written type node is, said in a mismatch of types: the shape that a `_` inside it cannot be filled across.
enum BodyTypeShape {
    /// `[T; N]`.
    Array,
    /// `T?`.
    Optional,
    /// `(A, B)`.
    Tuple,
    /// `fn(A) -> R`.
    Function,
    /// A named type with arguments, `Pair<_>`.
    Named,
}

impl BodyTypeShape {
    /// The shape of a written type of `kind`.
    fn of(kind: &BodyTypeKind) -> BodyTypeShape {
        match kind {
            BodyTypeKind::Array { .. } => BodyTypeShape::Array,
            BodyTypeKind::Optional(_) => BodyTypeShape::Optional,
            BodyTypeKind::Tuple(_) => BodyTypeShape::Tuple,
            BodyTypeKind::FnPointer { .. } => BodyTypeShape::Function,
            _ => BodyTypeShape::Named,
        }
    }

    /// How a mismatch says what was written: `[_; N]` for an array, and so on.
    fn written(&self) -> &'static str {
        match self {
            BodyTypeShape::Array => "[_; N]",
            BodyTypeShape::Optional => "_?",
            BodyTypeShape::Tuple => "(_, ..)",
            BodyTypeShape::Function => "fn(_) -> _",
            BodyTypeShape::Named => "a type with a `_` argument",
        }
    }
}
