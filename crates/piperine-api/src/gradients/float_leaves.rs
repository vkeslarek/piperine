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
        // the layout names every leaf, which an array with no float need not
        let Some(shape) = CellShape::of(ir, ty).filter(CellShape::holds_float) else { return Vec::new() };
        let Some(layout) = CompositeLayout::of(ir, ty) else { return Vec::new() };
        let floats = layout.leaves().iter().filter(|held| shape.leaf_type(&held.name).is_some_and(|ty| FloatLeaf::is_float(&ty)));
        floats.map(|held| FloatLeaf { name: held.name.clone(), offset: (held.leaf == leaf::F64).then_some(held.offset) }).collect()
    }

    /// The float `path` names in a value of type `ty`; `None` for a path of no float. Of an array only the element the path
    /// subscripts is read, whatever the length (§5.1.8).
    pub(crate) fn named(ir: &Ir, ty: &ValueType, path: &str) -> Option<FloatLeaf> {
        let ValueType::Array(element, length) = ty else {
            let path = path.strip_prefix('.').unwrap_or(path);
            return FloatLeaf::of(ir, ty).into_iter().find(|float| float.name == path);
        };
        let (index, rest) = CellShape::subscript(path)?;
        if u64::try_from(index).ok()? >= *length {
            return None;
        }
        let within = FloatLeaf::named(ir, element, rest)?;
        let start = CellShape::of(ir, element).and_then(|shape| index.checked_mul(shape.width())).and_then(|start| u32::try_from(start).ok());
        let offset = within.offset.zip(start).and_then(|(offset, start)| start.checked_add(offset));
        Some(FloatLeaf { name: path.to_string(), offset })
    }

    /// Whether `ty` is a float of any width.
    fn is_float(ty: &ValueType) -> bool {
        matches!(ty, ValueType::F64 | ValueType::F16 | ValueType::F32 | ValueType::F128)
    }
}
