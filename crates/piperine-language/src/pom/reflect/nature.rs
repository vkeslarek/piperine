//! Handles over natures and their quantities.

use super::{Declaration, ReflectedExpression, Reflect, ReflectedType};
use crate::pom::body::QuantityRole;
use crate::pom::declaration::{
    DeclarationKind, DeclaredNatureData, NatureFieldNode, QuantityData,
};
use crate::pom::resolution::NatureKind;



/// `nature Name { potential: .., flow: .., value: .. }`
#[derive(Clone, Copy)]
pub struct ReflectedNature<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedNature<'d> {
    /// The stored payload of this nature declaration.
    fn data(self) -> &'d DeclaredNatureData {
        match self.declaration.kind() {
            DeclarationKind::Nature(n) => n,
            _ => unreachable!("Nature handle over a non-nature declaration"),
        }
    }

    /// `Conservative`, `SignalFlow`, `Discrete` or `Invalid`, by the fields declared, or for a nature with no body by the impls of
    /// `Discrete`, `Potential` and `Flow` it has.
    pub fn kind(self) -> NatureKind {
        self.declaration.design().nature_kind(self.declaration.id())
    }

    /// The nature's generic parameters in declaration order.
    pub fn generics(self) -> Vec<super::ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The quantities in source order, repeated ones included.
    pub fn quantities(self) -> Vec<ReflectedQuantity<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_quantity()).collect()
    }

    /// The first `potential` quantity.
    pub fn potential(self) -> Option<ReflectedQuantity<'d>> {
        self.quantities().into_iter().find(|q| q.role() == QuantityRole::Potential)
    }

    /// The first `flow` quantity.
    pub fn flow(self) -> Option<ReflectedQuantity<'d>> {
        self.quantities().into_iter().find(|q| q.role() == QuantityRole::Flow)
    }

    /// The `impl` blocks written for this nature, in source order.
    pub fn impls(self) -> Vec<super::Impl<'d>> {
        let design = self.declaration.design();
        design.impls_of(self.declaration.id()).into_iter().filter_map(|i| Declaration::new(design, i).as_impl()).collect()
    }

    /// The type of the first `value: T` field.
    pub fn value_type(self) -> Option<ReflectedType<'d>> {
        self.data().fields.iter().find_map(|f| match f {
            NatureFieldNode::Value { value_type: ty, .. } => Some(self.declaration.design().value_type(*ty)),
            _ => None,
        })
    }
}


/// `potential: Voltage { access: v, units: "V", abstol: 1u }`
#[derive(Clone, Copy)]
pub struct ReflectedQuantity<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedQuantity<'d> {
    /// The stored payload of this quantity declaration.
    fn data(self) -> &'d QuantityData {
        match self.declaration.kind() {
            DeclarationKind::Quantity(q) => q,
            _ => unreachable!("Quantity handle over a non-quantity declaration"),
        }
    }

    /// Whether this quantity is the potential or flow field.
    pub fn role(self) -> QuantityRole {
        self.data().role
    }

    /// The value of the attribute `name`, as written.
    fn attribute_value(self, name: &str) -> Option<ReflectedExpression<'d>> {
        let init = self.data().attributes.iter().find(|a| a.name.text == name)?;
        Some(self.declaration.design().expression(init.value))
    }

    /// The `access: v` attribute: the name of the access function.
    pub fn access(self) -> Option<ReflectedExpression<'d>> {
        self.attribute_value("access")
    }

    /// The first `units` attribute's expression, if written.
    pub fn units(self) -> Option<ReflectedExpression<'d>> {
        self.attribute_value("units")
    }

    /// The first `abstol` attribute's expression, if written.
    pub fn abstol(self) -> Option<ReflectedExpression<'d>> {
        self.attribute_value("abstol")
    }
}


impl<'d> Reflect<'d> for ReflectedNature<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedNature<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedNature<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Nature({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for ReflectedQuantity<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedQuantity<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedQuantity<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Quantity({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// View this declaration as a nature, or return `None` for another kind.
    pub fn as_nature(self) -> Option<ReflectedNature<'d>> {
        matches!(self.kind(), DeclarationKind::Nature(_)).then_some(ReflectedNature { declaration: self })
    }

    /// View this declaration as a quantity, or return `None` for another kind.
    pub fn as_quantity(self) -> Option<ReflectedQuantity<'d>> {
        matches!(self.kind(), DeclarationKind::Quantity(_)).then_some(ReflectedQuantity { declaration: self })
    }
}
