//! `TableRows`: the rows of a table, one storage shared by every clone of it. A run's rows are held once by the session and by the
//! table it returned; a table that is written while another holds the same rows takes a copy of them first, so a table a host
//! already has never changes.

use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use super::TableCell;

/// The rows of a [`Table`](super::Table), read and written as the `Vec` they are. A clone shares the storage; the first write to
/// rows that are shared copies them.
#[derive(Clone, Default, PartialEq)]
pub struct TableRows(Arc<Vec<Vec<TableCell>>>);

impl Deref for TableRows {
    type Target = Vec<Vec<TableCell>>;

    /// The rows, to read.
    fn deref(&self) -> &Vec<Vec<TableCell>> {
        &self.0
    }
}

impl DerefMut for TableRows {
    /// The rows, to write: the storage itself when nothing else holds it, a copy of it otherwise.
    fn deref_mut(&mut self) -> &mut Vec<Vec<TableCell>> {
        Arc::make_mut(&mut self.0)
    }
}

impl fmt::Debug for TableRows {
    /// The rows as a list.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl From<Vec<Vec<TableCell>>> for TableRows {
    /// The rows of a `Vec`, not copied.
    fn from(rows: Vec<Vec<TableCell>>) -> TableRows {
        TableRows(Arc::new(rows))
    }
}

impl FromIterator<Vec<TableCell>> for TableRows {
    /// The rows an iterator gives, in its order.
    fn from_iter<I: IntoIterator<Item = Vec<TableCell>>>(rows: I) -> TableRows {
        TableRows::from(rows.into_iter().collect::<Vec<_>>())
    }
}

impl IntoIterator for TableRows {
    type Item = Vec<TableCell>;
    type IntoIter = std::vec::IntoIter<Vec<TableCell>>;

    /// The rows by value, copied only when something else holds them.
    fn into_iter(self) -> Self::IntoIter {
        Arc::unwrap_or_clone(self.0).into_iter()
    }
}

impl<'r> IntoIterator for &'r TableRows {
    type Item = &'r Vec<TableCell>;
    type IntoIter = std::slice::Iter<'r, Vec<TableCell>>;

    /// The rows by reference.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl PartialEq<Vec<Vec<TableCell>>> for TableRows {
    /// Whether the rows are those of a `Vec`.
    fn eq(&self, other: &Vec<Vec<TableCell>>) -> bool {
        *self.0 == *other
    }
}

impl PartialEq<TableRows> for Vec<Vec<TableCell>> {
    /// Whether the rows of a `Vec` are these.
    fn eq(&self, other: &TableRows) -> bool {
        *self == *other.0
    }
}

impl<const COUNT: usize> PartialEq<[Vec<TableCell>; COUNT]> for TableRows {
    /// Whether the rows are those of an array.
    fn eq(&self, other: &[Vec<TableCell>; COUNT]) -> bool {
        self.0.as_slice() == other.as_slice()
    }
}
