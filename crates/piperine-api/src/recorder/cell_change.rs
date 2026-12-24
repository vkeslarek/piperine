//! `CellChange`: what one change of a net does to the cell of a column that shows it. The change of a net of one carrier
//! gives the whole cell. The change of an array of carriers is of one element: it gives that element of the whole array's
//! cell, or the whole cell of a column that shows a leaf of that element, or nothing for a column of another element.

use std::collections::BTreeMap;

use crate::composite::{CellShape, CompositeCell};
use crate::failure::Failure;
use crate::probe::{Column, Probe};
use crate::table::TableCell;

/// A change of a column's cell.
#[derive(Debug, Clone)]
pub(super) enum CellChange {
    /// The cell takes this value.
    Whole(TableCell),
    /// The elements of the array the cell holds at these places (one subscript per level of the array) take these values, the
    /// others stay.
    Elements(BTreeMap<Vec<usize>, CompositeCell>),
}

impl CellChange {
    /// What the change of a net to `bytes` does to `column`, one of the net's columns: the net's own bytes, or the bytes of
    /// `element` of an array net. `None` when the column shows nothing of what changed.
    pub(super) fn of(column: &Column, element: Option<usize>, bytes: &[u8]) -> Result<Option<CellChange>, Failure> {
        let cell = match (column, element) {
            (Column::Net { value_type, .. }, None) => TableCell::decode(value_type, bytes)?,
            (Column::Param { path, value_type, .. }, None) => TableCell::of_param(path, value_type, bytes)?,
            (Column::Shaped { shape, leaf, .. } | Column::Array { shape, leaf, .. }, None) => Probe::shown(shape, leaf.as_deref(), bytes)?,
            (Column::Array { shape, leaf, .. }, Some(element)) => return CellChange::of_element(shape, leaf.as_deref(), element, bytes),
            _ => return Ok(None),
        };
        Ok(Some(CellChange::Whole(cell)))
    }

    /// What the change of `element` of an array net of shape `shape` to `bytes` does to a column that shows the whole array, or its
    /// one `leaf` (`[2]`, `[2].n`).
    fn of_element(shape: &CellShape, leaf: Option<&str>, element: usize, bytes: &[u8]) -> Result<Option<CellChange>, Failure> {
        let (place, part) = CellChange::place(shape, element, bytes.len())
            .ok_or_else(|| Failure::Backend(format!("a change of element {element} of an array net has {} bytes, which no element of its value has", bytes.len())))?;
        let Some(leaf) = leaf else {
            return Ok(Some(CellChange::Elements(BTreeMap::from([(place, part.decode_part(bytes)?)]))));
        };
        let Some(within) = CellChange::leaf_within(leaf, &place) else { return Ok(None) };
        // a leaf the element's value does not hold (the payload of another variant) is the absent cell, as `Probe::shown` reads it
        let cell = part.decode_part(bytes)?.leaf(within).unwrap_or(TableCell::Absent);
        Ok(Some(CellChange::Whole(cell)))
    }

    /// The subscripts of `element` in a value of shape `shape`, and the element's own shape. The net counts its elements, of
    /// `width` bytes each, in one run: an array of arrays of carriers has as many subscripts as it has levels, and element 5 of a
    /// 2 by 3 one stands at `[1][2]`.
    fn place(shape: &CellShape, element: usize, width: usize) -> Option<(Vec<usize>, &CellShape)> {
        let CellShape::Array(part, _) = shape else { return None };
        let part: &CellShape = part;
        let held = part.width().checked_div(width)?;
        if held <= 1 {
            return Some((vec![element], part));
        }
        let (inner, own) = CellChange::place(part, element % held, width)?;
        Some((std::iter::once(element / held).chain(inner).collect(), own))
    }

    /// The path from the element at `place` to `leaf`, a leaf of the array: `n` for `[2].n` and the place `[2]`, empty for `[2]`.
    /// `None` when the leaf lies in another element.
    fn leaf_within<'l>(leaf: &'l str, place: &[usize]) -> Option<&'l str> {
        let mut within = leaf;
        for index in place {
            let (subscript, rest) = within.strip_prefix('[')?.split_once(']')?;
            if subscript.parse::<usize>().ok()? != *index {
                return None;
            }
            within = rest;
        }
        Some(within.strip_prefix('.').unwrap_or(within))
    }

    /// Folds `later`, a later change of the same column, into this one.
    pub(super) fn join(&mut self, later: CellChange) {
        match self {
            CellChange::Whole(cell) => later.apply(cell),
            CellChange::Elements(parts) => match later {
                CellChange::Elements(later) => parts.extend(later),
                whole => *self = whole,
            },
        }
    }

    /// Makes the change to `cell`. An element the cell has no place for is left out, and the recorder's comparison with what
    /// the solver reads at the end of the step then fails the run.
    pub(super) fn apply(self, cell: &mut TableCell) {
        match self {
            CellChange::Whole(value) => *cell = value,
            CellChange::Elements(parts) => {
                let TableCell::Composite(whole) = cell else { return };
                for (place, part) in parts {
                    if let Some(held) = CellChange::element_at(whole, &place) {
                        *held = part;
                    }
                }
            }
        }
    }

    /// The element of the array `whole` at `place`, if it has one.
    fn element_at<'c>(whole: &'c mut CompositeCell, place: &[usize]) -> Option<&'c mut CompositeCell> {
        place.iter().try_fold(whole, |held, index| match held {
            CompositeCell::Array(parts) => parts.get_mut(*index),
            _ => None,
        })
    }
}
