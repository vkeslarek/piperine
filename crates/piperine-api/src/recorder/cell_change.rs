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
    /// These elements of the array the cell holds take these values, the others stay.
    Elements(BTreeMap<usize, CompositeCell>),
}

impl CellChange {
    /// What the change of a net to `bytes` does to `column`, one of the net's columns: the net's own bytes, or the bytes of
    /// `element` of an array net. `None` when the column shows nothing of what changed.
    pub(super) fn of(column: &Column, element: Option<usize>, bytes: &[u8]) -> Result<Option<CellChange>, Failure> {
        let cell = match (column, element) {
            (Column::Net { value_type, .. }, None) => TableCell::decode(value_type, bytes)?,
            (Column::Param { value_type, .. }, None) => TableCell::decode_param(value_type, bytes)?,
            (Column::Shaped { shape, leaf, .. } | Column::Array { shape, leaf, .. }, None) => Probe::shown(shape, leaf.as_deref(), bytes)?,
            (Column::Array { shape: CellShape::Array(part, _), leaf, .. }, Some(element)) => return CellChange::of_element(part, leaf.as_deref(), element, bytes),
            _ => return Ok(None),
        };
        Ok(Some(CellChange::Whole(cell)))
    }

    /// What the change of `element`, a value of shape `part`, does to a column that shows the whole array, or its one `leaf`
    /// (`[2]`, `[2].n`).
    fn of_element(part: &CellShape, leaf: Option<&str>, element: usize, bytes: &[u8]) -> Result<Option<CellChange>, Failure> {
        let Some(leaf) = leaf else {
            return Ok(Some(CellChange::Elements(BTreeMap::from([(element, part.decode_part(bytes)?)]))));
        };
        let Some(within) = CellChange::leaf_within(leaf, element) else { return Ok(None) };
        // a leaf the element's value does not hold (the payload of another variant) is the absent cell, as `Probe::shown` reads it
        let cell = part.decode_part(bytes)?.leaf(within).unwrap_or(TableCell::Absent);
        Ok(Some(CellChange::Whole(cell)))
    }

    /// The path from `element` to `leaf`, a leaf of the array: `n` for `[2].n` and element 2, empty for `[2]`. `None` when the
    /// leaf lies in another element.
    fn leaf_within(leaf: &str, element: usize) -> Option<&str> {
        let (index, within) = leaf.strip_prefix('[')?.split_once(']')?;
        (index.parse::<usize>().ok() == Some(element)).then(|| within.strip_prefix('.').unwrap_or(within))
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
                let CompositeCell::Array(held) = whole.as_mut() else { return };
                for (element, part) in parts {
                    if let Some(place) = held.get_mut(element) {
                        *place = part;
                    }
                }
            }
        }
    }
}
