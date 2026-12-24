//! The floats a value of the design holds, by path and place: which of them a derivative is carried for.

use piperine_abi::raw::leaf;
use piperine_ir::{Ir, ValueType};
use piperine_plan::CompositeLayout;

use crate::composite::CellShape;

/// One float of a value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FloatLeaf {
    /// Its path in a composite value, as `CompositeCell::leaves` names it; empty for a value that is itself the float.
    pub(crate) name: String,
    /// Where it is in the bytes of the value; `None` for one that is no `f64`, whose derivative no run carries.
    pub(crate) offset: Option<u32>,
}

impl FloatLeaf {
    /// Every float a value of type `ty` can hold, in the order of its layout.
    pub(crate) fn of(ir: &Ir, ty: &ValueType) -> Vec<FloatLeaf> {
        if FloatLeaf::is_float(ty) {
            return vec![FloatLeaf { name: String::new(), offset: (*ty == ValueType::F64).then_some(0) }];
        }
        let (Some(layout), Some(shape)) = (CompositeLayout::of(ir, ty), CellShape::of(ir, ty)) else { return Vec::new() };
        let floats = layout.leaves().iter().filter(|held| shape.leaf_type(&held.name).is_some_and(|ty| FloatLeaf::is_float(&ty)));
        floats.map(|held| FloatLeaf { name: held.name.clone(), offset: (held.leaf == leaf::F64).then_some(held.offset) }).collect()
    }

    /// Whether `ty` is a float of any width.
    fn is_float(ty: &ValueType) -> bool {
        matches!(ty, ValueType::F64 | ValueType::F16 | ValueType::F32 | ValueType::F128)
    }
}
