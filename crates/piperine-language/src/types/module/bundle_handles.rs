//! Functions on a bundle (feature `resolved-nets-bundles`, BN-05; spec part II §7 rule 13): in `impl Diff { fn vd(self) -> f64 }`
//! `self` is a read-only handle to the bundle the caller names. Its type is the bundle's `struct` ([`CheckedType::Struct`], the one
//! place a bundle is named as a type: it is no value), and a field of it (`self.p`) is the carrier or node the field
//! declares, read through the handle: read, probed and passed on, never written (`E0133`, §3.1.5).

use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution, BodyTypeId, BodyTypeKind};

use super::ModuleTyping;
use crate::types::CheckedType;

impl ModuleTyping<'_, '_> {
    /// The type of the bundle a type written as `Stream<u8>` or `flip Stream` names: its `struct`, with the arguments it is
    /// written with; of an array of bundles the array of it. `None` after a diagnostic.
    pub(in crate::types) fn bundle_type(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let node = self.state.design.type_node(ty).clone();
        match node.kind {
            BodyTypeKind::Flip(inner) => self.bundle_type(inner),
            // an array of bundles (`[flip Stream<T>; N]`): the array of the element's bundle type, its length as any array's
            BodyTypeKind::Array { element: elem, len } => {
                let element = self.bundle_type(elem)?;
                let file = self.state.design.declaration_data(node.owner).file;
                let length = self.expressions().array_length(file, node.span, len)?;
                Some(CheckedType::Array(Box::new(element), length))
            }
            _ => {
                let outer = std::mem::replace(&mut self.state.modules.naming_bundle, true);
                let lowered = self.expressions().lower_type(ty);
                self.state.modules.naming_bundle = outer;
                lowered
            }
        }
    }

    /// Whether `ty` is the type of a bundle handle: the `struct` of a bundle.
    pub(in crate::types) fn is_bundle_type(&self, ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Struct(nominal) if matches!(&self.state.design.declaration_data(nominal.declaration).kind, DeclarationKind::Struct(data) if data.bundle == Some(true)))
    }

    /// The bundle a name stands for, as a receiver or the base of a field: a bundle port or signal of the module, a handle `self`,
    /// a nested bundle field of either, an element of an array of bundles. `None` for any other expression.
    pub(in crate::types) fn bundle_named_type(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.bundle_named_type(inner),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return None };
                if self.state.design.is_bundle_owner(decl) || self.state.design.is_bundle_group(decl) {
                    return self.declared_bundle_type(decl);
                }
                self.handle_type(decl).filter(|ty| self.is_bundle_type(ty))
            }
            // a nested group, or an element of an array of bundles (`lanes[k]`): the bundle type of the element
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } if let Some(place) = self.state.design.bundle_named(expr) => {
                self.element_indexes(&place);
                self.declared_bundle_type(place.declaration)?.element_at(place.elements.len())
            }
            BodyExpressionKind::Field { .. } if self.state.design.bundle_field(expr).is_some() => None,
            BodyExpressionKind::Field { .. } => match self.bundle_handle_field(expr) {
                Some((_, ty)) if self.is_bundle_type(&ty) => Some(ty),
                _ => None,
            },
            _ => None,
        }
    }

    /// The bundle type a port, signal or group `decl` is declared with.
    fn declared_bundle_type(&mut self, decl: DeclarationId) -> Option<CheckedType> {
        let ty = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(port) => port.value_type,
            DeclarationKind::Signal(signal) => signal.value_type,
            _ => return None,
        };
        self.bundle_type(ty)
    }

    /// The field `expr` (`self.valid`, `self.inner.x`) of a bundle handle, and its type: the carrier or node the field
    /// declares with the arguments of the handle's type substituted, or a bundle type for a nested bundle. `None` when `expr`
    /// is no field of a bundle handle, or after a diagnostic.
    pub(in crate::types) fn bundle_handle_field(&mut self, expr: BodyExpressionId) -> Option<(DeclarationId, CheckedType)> {
        let BodyExpressionKind::Field { expression: receiver, name, .. } = self.state.design.expression_node(expr).kind.clone() else { return None };
        let Some(CheckedType::Struct(nominal)) = self.bundle_named_type(receiver).filter(|ty| self.is_bundle_type(ty)) else { return None };
        let field = self.state.design.declaration_data(nominal.declaration).children.iter().copied().find(|child| self.state.design.declaration_data(*child).name.as_ref().is_some_and(|n| n.text == name.text))?;
        let DeclarationKind::Field(written) = self.state.design.declaration_data(field).kind.clone() else { return None };
        let substitution = self.generics().nominal_substitution(&nominal);
        let ty = if self.state.design.bundle_struct_of_type(written.value_type).is_some() { self.bundle_type(written.value_type)? } else { self.carriers().port_type(written.value_type)? };
        Some((field, substitution.apply(&ty)))
    }

    /// The handle `self` a field chain `self.inner.x` starts at, when it starts at a bundle handle.
    pub(in crate::types) fn bundle_handle_root(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.bundle_handle_root(inner),
            BodyExpressionKind::Field { expression: receiver, .. } => self.bundle_handle_root(receiver),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(decl)) if self.handle_type(decl).is_some_and(|ty| self.is_bundle_type(&ty)) => Some(decl),
                _ => None,
            },
            _ => None,
        }
    }

    /// The text of the field chain `expr` (`self.inner.x`), for a diagnostic.
    pub(super) fn field_chain_text(&self, expr: BodyExpressionId) -> String {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.field_chain_text(*inner),
            BodyExpressionKind::Field { expression: receiver, name, .. } => format!("{}.{}", self.field_chain_text(*receiver), name.text),
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().map(|segment| segment.name.text.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }
}
