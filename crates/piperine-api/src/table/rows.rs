//! `TableRows`: the rows of a table, in chunks every clone of it shares. A run's rows are held once by the session and by the
//! tables it returned; a run that goes on writes chunks of its own, and copies at most the last one when a table a host kept
//! holds it too, so that table never changes and a stop costs the same early and late in a run.

use std::fmt;
use std::ops::{Index, IndexMut, Range};
use std::sync::Arc;

use super::TableCell;

/// The rows of a [`Table`](super::Table), read by place and in order. A clone shares them; a write copies the one chunk it
/// falls in, and only when another table holds that chunk.
#[derive(Clone, Default)]
pub struct TableRows {
    /// The rows in order; every chunk but the last holds [`TableRows::CHUNK`] of them, and none is empty.
    chunks: Vec<Arc<Vec<Vec<TableCell>>>>,
}

impl TableRows {
    /// How many rows a chunk holds.
    const CHUNK: usize = 1024;

    /// How many rows there are.
    pub fn len(&self) -> usize {
        self.chunks.last().map_or(0, |last| (self.chunks.len() - 1) * TableRows::CHUNK + last.len())
    }

    /// Whether there is no row.
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// The row at `place`; `None` past the last.
    pub fn get(&self, place: usize) -> Option<&Vec<TableCell>> {
        self.chunks.get(place / TableRows::CHUNK)?.get(place % TableRows::CHUNK)
    }

    /// The first row.
    pub fn first(&self) -> Option<&Vec<TableCell>> {
        self.get(0)
    }

    /// The last row.
    pub fn last(&self) -> Option<&Vec<TableCell>> {
        self.chunks.last()?.last()
    }

    /// The rows in order.
    pub fn iter(&self) -> TableRowsIterator<'_> {
        self.range(0..self.len())
    }

    /// The rows at the places `places`, in order; a place past the last has none.
    pub fn range(&self, places: Range<usize>) -> TableRowsIterator<'_> {
        TableRowsIterator { rows: self, places: places.start..places.end.min(self.len()) }
    }

    /// The rows in order, to write.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Vec<TableCell>> {
        self.chunks.iter_mut().flat_map(|chunk| Arc::make_mut(chunk).iter_mut())
    }

    /// A copy of the rows as one `Vec`.
    pub fn to_vec(&self) -> Vec<Vec<TableCell>> {
        self.iter().cloned().collect()
    }

    /// Adds `row` after the last.
    pub fn push(&mut self, row: Vec<TableCell>) {
        match self.chunks.last_mut() {
            Some(last) if last.len() < TableRows::CHUNK => Arc::make_mut(last).push(row),
            _ => self.chunks.push(Arc::new(vec![row])),
        }
    }

    /// Takes the first `count` rows away; the rest move to the front.
    pub(crate) fn drop_first(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        if count >= self.len() {
            self.chunks.clear();
            return;
        }
        match self.chunks.as_mut_slice() {
            [only] => {
                Arc::make_mut(only).drain(..count);
            }
            _ => *self = std::mem::take(self).into_iter().skip(count).collect(),
        }
    }
}

impl Index<usize> for TableRows {
    type Output = Vec<TableCell>;

    /// The row at `place`, which there is.
    fn index(&self, place: usize) -> &Vec<TableCell> {
        &self.chunks[place / TableRows::CHUNK][place % TableRows::CHUNK]
    }
}

impl IndexMut<usize> for TableRows {
    /// The row at `place`, which there is, to write.
    fn index_mut(&mut self, place: usize) -> &mut Vec<TableCell> {
        &mut Arc::make_mut(&mut self.chunks[place / TableRows::CHUNK])[place % TableRows::CHUNK]
    }
}

/// The rows of a table by reference, from either end.
#[derive(Clone)]
pub struct TableRowsIterator<'r> {
    /// The rows.
    rows: &'r TableRows,
    /// The places still to come.
    places: Range<usize>,
}

impl<'r> Iterator for TableRowsIterator<'r> {
    type Item = &'r Vec<TableCell>;

    /// The next row.
    fn next(&mut self) -> Option<&'r Vec<TableCell>> {
        self.places.next().map(|place| &self.rows[place])
    }

    /// How many rows are still to come.
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.places.size_hint()
    }

    /// The row `count` after the next, those before it passed over.
    fn nth(&mut self, count: usize) -> Option<&'r Vec<TableCell>> {
        self.places.nth(count).map(|place| &self.rows[place])
    }
}

impl DoubleEndedIterator for TableRowsIterator<'_> {
    /// The last row still to come.
    fn next_back(&mut self) -> Option<Self::Item> {
        self.places.next_back().map(|place| &self.rows[place])
    }
}

impl ExactSizeIterator for TableRowsIterator<'_> {}

impl fmt::Debug for TableRows {
    /// The rows as a list.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self).finish()
    }
}

impl From<Vec<Vec<TableCell>>> for TableRows {
    /// The rows of a `Vec`, none copied.
    fn from(rows: Vec<Vec<TableCell>>) -> TableRows {
        rows.into_iter().collect()
    }
}

impl FromIterator<Vec<TableCell>> for TableRows {
    /// The rows an iterator gives, in its order.
    fn from_iter<I: IntoIterator<Item = Vec<TableCell>>>(rows: I) -> TableRows {
        let mut collected = TableRows::default();
        rows.into_iter().for_each(|row| collected.push(row));
        collected
    }
}

impl IntoIterator for TableRows {
    type Item = Vec<TableCell>;
    type IntoIter = std::vec::IntoIter<Vec<TableCell>>;

    /// The rows by value; a chunk another table holds is copied.
    fn into_iter(self) -> Self::IntoIter {
        self.chunks.into_iter().flat_map(Arc::unwrap_or_clone).collect::<Vec<_>>().into_iter()
    }
}

impl<'r> IntoIterator for &'r TableRows {
    type Item = &'r Vec<TableCell>;
    type IntoIter = TableRowsIterator<'r>;

    /// The rows by reference.
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl PartialEq for TableRows {
    /// Whether the rows are equal, one by one.
    fn eq(&self, other: &TableRows) -> bool {
        self.chunks == other.chunks
    }
}

impl PartialEq<Vec<Vec<TableCell>>> for TableRows {
    /// Whether the rows are those of a `Vec`.
    fn eq(&self, other: &Vec<Vec<TableCell>>) -> bool {
        self.iter().eq(other)
    }
}

impl PartialEq<TableRows> for Vec<Vec<TableCell>> {
    /// Whether the rows of a `Vec` are these.
    fn eq(&self, other: &TableRows) -> bool {
        *other == *self
    }
}

impl<const COUNT: usize> PartialEq<[Vec<TableCell>; COUNT]> for TableRows {
    /// Whether the rows are those of an array.
    fn eq(&self, other: &[Vec<TableCell>; COUNT]) -> bool {
        self.iter().eq(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows these tests write.
    struct Counted;

    impl Counted {
        /// `count` rows, each of its place.
        fn rows(count: usize) -> Vec<Vec<TableCell>> {
            (0..count).map(Counted::row).collect()
        }

        /// The row of `place`.
        fn row(place: usize) -> Vec<TableCell> {
            vec![TableCell::Real(place as f64)]
        }

        /// How many chunks of `one` are those of `other` themselves.
        fn shared(one: &TableRows, other: &TableRows) -> usize {
            one.chunks.iter().zip(&other.chunks).filter(|(one, other)| Arc::ptr_eq(one, other)).count()
        }
    }

    #[test]
    fn rows_over_many_chunks_read_as_one_list() {
        for count in [0, 1, TableRows::CHUNK - 1, TableRows::CHUNK, TableRows::CHUNK + 1, 3 * TableRows::CHUNK + 7] {
            let list = Counted::rows(count);
            let rows = TableRows::from(list.clone());
            assert_eq!((rows.len(), rows.is_empty(), rows.iter().len()), (count, count == 0, count));
            assert_eq!(rows, list);
            assert_eq!(rows.to_vec(), list);
            assert!(rows.iter().rev().eq(list.iter().rev()));
            assert_eq!((rows.first(), rows.last(), rows.get(count)), (list.first(), list.last(), None));
            assert_eq!(rows.into_iter().collect::<Vec<_>>(), list);
        }
    }

    #[test]
    fn a_write_after_a_kept_table_copies_one_chunk_at_most() {
        // a host that keeps the table of every stop: whatever the length of the run, a stop shares all but the last chunk
        let mut run = TableRows::from(Counted::rows(5 * TableRows::CHUNK + 3));
        let kept = run.clone();
        assert_eq!(Counted::shared(&run, &kept), 6, "a clone copies no row");
        run.push(Counted::row(kept.len()));
        assert_eq!(Counted::shared(&run, &kept), 5);
        run[2 * TableRows::CHUNK] = Counted::row(9);
        assert_eq!(Counted::shared(&run, &kept), 4, "the chunk a late change falls in");
        assert_eq!(kept, Counted::rows(5 * TableRows::CHUNK + 3), "the kept table is as it was");
        assert_eq!((run.len(), &run[2 * TableRows::CHUNK]), (kept.len() + 1, &Counted::row(9)));
    }

    #[test]
    fn the_first_rows_go_and_the_rest_keep_their_order() {
        let count = 2 * TableRows::CHUNK + 5;
        for gone in [0, 3, TableRows::CHUNK, TableRows::CHUNK + 2, count - 1, count] {
            let mut rows = TableRows::from(Counted::rows(count));
            rows.drop_first(gone);
            assert_eq!(rows, Counted::rows(count)[gone..].to_vec());
            rows.push(Counted::row(count));
            assert_eq!(rows.last(), Some(&Counted::row(count)));
        }
    }
}
