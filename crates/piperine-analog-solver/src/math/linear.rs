//! Linear-system vocabulary: the `Stamp` (matrix/rhs entry) currency
//! devices pay, and the type of the linear system the Newton solver builds (`faer.rs`).
use crate::math::number::NumberScalar;

/// Maps a circuit reference to its linear-system unknown, when one exists.
pub trait AsIndex {
    /// Returns the unknown index, or `None` for an unmapped reference.
    fn as_index(&self) -> Option<usize>;
}

impl AsIndex for usize {
    fn as_index(&self) -> Option<usize> {
        Some(*self)
    }
}

/// A stamp that adds something, by the indices of its unknowns: what the sums over one assembly walk, without the zeros and
/// the references the stamps carry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Term<E> {
    /// The row it adds to.
    pub row: usize,
    /// The unknown a matrix entry multiplies; `None` for a right-hand side.
    pub column: Option<usize>,
    pub value: E,
    /// The contribution the term is part of, one number for the stamps of one flow in one assembly;
    /// [`Term::ALONE`] for a stamp that is one by itself.
    pub contribution: u32,
}

impl<E> Term<E> {
    /// The contribution of a stamp that is part of none.
    pub(crate) const ALONE: u32 = u32::MAX;
}

/// One contribution to a linear system's matrix or right-hand side.
#[derive(Debug, Clone)]
pub enum Stamp<A: AsIndex, E: NumberScalar> {
    /// A matrix contribution at a row and column.
    Matrix(A, A, E),
    /// A right-hand-side contribution at a row.
    RightHandSide(A, E),
}

/// Where the stamps of a table add, one place per value in the order they are written. The places of an assembly's terms are
/// the same at every one of its stampings, so they are settled at the first and each later one writes values alone.
#[derive(Debug, Clone)]
pub(crate) struct StampTable<A> {
    /// The assembly whose places these are; `None` while nothing, or only a part, is recorded.
    key: Option<u64>,
    /// Per value, the references it was stamped at: what a list of stamps is made from.
    references: Vec<(A, Option<A>)>,
    /// Per value, its row and the unknown it multiplies.
    places: Vec<TablePlace>,
    /// The matrix entries: which value, at which row and column.
    pub(crate) matrix: Vec<(usize, usize, usize)>,
    /// The right-side entries: which value, at which row.
    pub(crate) right: Vec<(usize, usize)>,
}

/// The row one value of a table adds to, and the unknown a matrix entry multiplies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TablePlace {
    pub row: usize,
    /// `None` for a right-hand side.
    pub column: Option<usize>,
    /// The contribution of the value ([`Term::contribution`]), settled with the place.
    pub contribution: u32,
}

impl<A> StampTable<A> {
    /// The row and column of each value.
    pub(crate) fn places(&self) -> &[TablePlace] {
        &self.places
    }
}

impl<A: AsIndex + Clone> StampTable<A> {
    /// Gives the next value the place `row` and `column`, each with an unknown.
    fn record(&mut self, row: &A, column: Option<&A>, contribution: u32) {
        let at = self.places.len();
        let place = TablePlace { row: row.as_index().unwrap_or(0), column: column.and_then(AsIndex::as_index), contribution };
        match place.column {
            Some(unknown) => self.matrix.push((at, place.row, unknown)),
            None => self.right.push((at, place.row)),
        }
        self.places.push(place);
        self.references.push((row.clone(), column.cloned()));
    }

    /// Lets go of every place.
    fn forget(&mut self) {
        self.key = None;
        self.references.clear();
        self.places.clear();
        self.matrix.clear();
        self.right.clear();
    }
}

/// What a stamp given to a [`StampList`] is written to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writing {
    /// The list of stamps.
    Listed,
    /// The values of a table, whose places it records with them.
    Recording(u64),
    /// The values of a table whose places are recorded.
    RecordedTable,
    /// The values of one part of a table, whose places are those of the list it is added to.
    Part,
}

/// The stamps of one assembly in a buffer its owner keeps: first the values of a table, whose places are settled once, then the
/// stamps added beside it, each with its references. An assembly mostly stamps the entries of the one before it, in their
/// order: such a stamp writes its value over the kept one, and its references are copied only where the entry has changed.
///
/// A stamp whose row or column has no unknown adds nothing, and a table has no place for it.
#[derive(Debug, Clone)]
pub struct StampList<A: AsIndex, E: NumberScalar> {
    table: StampTable<A>,
    /// The values of the table, by place.
    values: Vec<E>,
    writing: Writing,
    /// The stamps written beside the table since the last [`clear`](Self::clear), then those of an earlier assembly not
    /// written over yet.
    stamps: Vec<Stamp<A, E>>,
    /// How many of `stamps` were written since the last clear.
    written: usize,
    /// Whether a value that is not finite may be among them.
    may_be_non_finite: bool,
    /// The contribution being stamped, [`Term::ALONE`] between two.
    contribution: u32,
    /// How many contributions were begun since the last clear.
    contributions: u32,
}

/// How far a [`StampList`] was written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StampMark {
    values: usize,
    written: usize,
}

impl<A: AsIndex, E: NumberScalar> Default for StampList<A, E> {
    fn default() -> Self {
        let table = StampTable { key: None, references: Vec::new(), places: Vec::new(), matrix: Vec::new(), right: Vec::new() };
        Self { table, values: Vec::new(), writing: Writing::Listed, stamps: Vec::new(), written: 0, may_be_non_finite: false, contribution: Term::<E>::ALONE, contributions: 0 }
    }
}

impl<A: AsIndex + Clone, E: NumberScalar> StampList<A, E> {
    /// Starts an assembly: the list is empty, and what it held is kept to be written over.
    pub fn clear(&mut self) {
        self.values.clear();
        self.writing = Writing::Listed;
        self.written = 0;
        self.may_be_non_finite = false;
        self.contribution = Term::<E>::ALONE;
        self.contributions = 0;
    }

    /// Writes the stamps `stamps` makes as those of one contribution: the residual test reads what they add to a row as
    /// one term of it (§17.1 rule 2). A table keeps the contribution of each place; a stamp listed beside it is one by itself.
    pub(crate) fn contribution(&mut self, stamps: impl FnOnce(&mut Self)) {
        self.contribution = self.contributions;
        self.contributions += 1;
        stamps(self);
        self.contribution = Term::<E>::ALONE;
    }

    /// Writes the stamps from here to [`end_table`](Self::end_table) to the table of `key`, at the start of an assembly: the
    /// same key stamps the same places in the same order.
    pub(crate) fn begin_table(&mut self, key: u64) {
        debug_assert!(self.values.is_empty() && self.written == 0, "a table comes first");
        if self.table.key == Some(key) {
            self.writing = Writing::RecordedTable;
        } else {
            self.table.forget();
            self.writing = Writing::Recording(key);
        }
    }

    /// Ends the table: later stamps are listed. `false` when the stamps were not one for each place.
    pub(crate) fn end_table(&mut self) -> bool {
        if let Writing::Recording(key) = self.writing {
            self.table.key = Some(key);
        }
        self.writing = Writing::Listed;
        let whole = self.values.len() == self.table.places.len();
        if !whole {
            self.table.key = None;
        }
        whole
    }

    /// Whether the places of the table are recorded, so that a stamping writes values alone.
    pub(crate) fn has_recorded_places(&self) -> bool {
        self.writing == Writing::RecordedTable
    }

    /// Starts one part of a table: each stamp whose row and column have an unknown writes its value alone, to be added
    /// to the table with [`add_part`](Self::add_part). The parts of a table are added in the order of its places.
    pub(crate) fn begin_part(&mut self) {
        self.clear();
        self.writing = Writing::Part;
    }

    /// The next values of the table: those of `part`.
    pub(crate) fn add_part(&mut self, part: &Self) {
        self.values.extend_from_slice(&part.values);
        self.may_be_non_finite |= part.may_be_non_finite;
    }

    /// Whether every stamp written is finite, told without a walk over them: `false` also after [`replace`](Self::replace),
    /// whose stamps were not looked at. A value changed through [`for_each_mut`](Self::for_each_mut) is its changer's.
    pub fn all_finite(&self) -> bool {
        !self.may_be_non_finite
    }

    /// Adds `value` at `row` and `column` of the matrix.
    pub fn matrix(&mut self, row: &A, column: &A, value: E) {
        self.may_be_non_finite |= !value.is_finite();
        if self.writing != Writing::Listed {
            if row.as_index().is_some() && column.as_index().is_some() {
                self.table_value(row, Some(column), value);
            }
            return;
        }
        match self.stamps.get_mut(self.written) {
            Some(Stamp::Matrix(kept_row, kept_column, kept)) if kept_row.as_index() == row.as_index() && kept_column.as_index() == column.as_index() => *kept = value,
            _ => self.place(Stamp::Matrix(row.clone(), column.clone(), value)),
        }
        self.written += 1;
    }

    /// Adds `value` at `row` of the right side.
    pub fn right_hand_side(&mut self, row: &A, value: E) {
        self.may_be_non_finite |= !value.is_finite();
        if self.writing != Writing::Listed {
            if row.as_index().is_some() {
                self.table_value(row, None, value);
            }
            return;
        }
        match self.stamps.get_mut(self.written) {
            Some(Stamp::RightHandSide(kept_row, kept)) if kept_row.as_index() == row.as_index() => *kept = value,
            _ => self.place(Stamp::RightHandSide(row.clone(), value)),
        }
        self.written += 1;
    }

    /// The next value of the table, at `row` and `column`.
    fn table_value(&mut self, row: &A, column: Option<&A>, value: E) {
        if matches!(self.writing, Writing::Recording(_)) {
            self.table.record(row, column, self.contribution);
        }
        debug_assert!(
            self.writing == Writing::Part
                || self.table.places.get(self.values.len()).map(|place| (place.row, place.column)) == row.as_index().map(|row| (row, column.and_then(AsIndex::as_index))),
            "a stamping of a table takes its places in their order",
        );
        self.values.push(value);
    }

    /// Puts `stamp` at the place of the next one.
    fn place(&mut self, stamp: Stamp<A, E>) {
        match self.stamps.get_mut(self.written) {
            Some(kept) => *kept = stamp,
            None => self.stamps.push(stamp),
        }
    }

    /// Holds the stamps of `stamps` and no other.
    pub fn replace(&mut self, stamps: Vec<Stamp<A, E>>) {
        self.clear();
        self.written = stamps.len();
        self.stamps = stamps;
        self.may_be_non_finite = true;
    }

    /// Where the next stamp goes.
    pub(crate) fn mark(&self) -> StampMark {
        StampMark { values: self.values.len(), written: self.written }
    }

    /// Makes zero the value of each stamp written since `mark`.
    pub(crate) fn zero_since(&mut self, mark: StampMark) {
        self.values[mark.values..].fill(E::zero());
        for stamp in &mut self.stamps[mark.written..self.written] {
            match stamp {
                Stamp::Matrix(_, _, value) | Stamp::RightHandSide(_, value) => *value = E::zero(),
            }
        }
    }

    /// The assembly whose table holds values, the places and the values.
    pub(crate) fn recorded_table(&self) -> Option<(u64, &StampTable<A>, &[E])> {
        let key = self.table.key.filter(|_| !self.values.is_empty())?;
        Some((key, &self.table, &self.values))
    }

    /// The stamps beside the table.
    pub(crate) fn listed(&self) -> &[Stamp<A, E>] {
        &self.stamps[..self.written]
    }

    /// Gives `each` the row, the column of a matrix entry, and the value of every stamp that adds something, to be changed: those
    /// of the table, then the listed ones.
    pub fn for_each_mut(&mut self, mut each: impl FnMut(usize, Option<usize>, &mut E)) {
        for (place, value) in self.table.places.iter().zip(&mut self.values) {
            each(place.row, place.column, value);
        }
        for stamp in &mut self.stamps[..self.written] {
            match stamp {
                Stamp::Matrix(row, column, value) => {
                    if let (Some(row), Some(column)) = (row.as_index(), column.as_index()) {
                        each(row, Some(column), value);
                    }
                }
                Stamp::RightHandSide(row, value) => {
                    if let Some(row) = row.as_index() {
                        each(row, None, value);
                    }
                }
            }
        }
    }

    /// Appends to `terms` the stamps written since the last clear that are not 0, by the indices of their unknowns, those of
    /// the table first.
    pub(crate) fn gather(&self, terms: &mut Vec<Term<E>>) {
        let recorded_table = self.table.places.iter().zip(&self.values);
        terms.extend(recorded_table.filter(|(_, value)| **value != E::zero()).map(|(place, &value)| Term { row: place.row, column: place.column, value, contribution: place.contribution }));
        let listed = self.listed().iter().filter_map(|stamp| match stamp {
            Stamp::Matrix(row, column, value) => Some(Term { row: row.as_index()?, column: Some(column.as_index()?), value: *value, contribution: Term::<E>::ALONE }),
            Stamp::RightHandSide(row, value) => Some(Term { row: row.as_index()?, column: None, value: *value, contribution: Term::<E>::ALONE }),
        });
        terms.extend(listed.filter(|term| term.value != E::zero()));
    }

    /// How many stamps were written since the last clear.
    pub fn len(&self) -> usize {
        self.values.len() + self.written
    }

    /// Whether no stamp was written since the last clear.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The stamps written since the last clear as a list of their own.
    pub fn to_vec(&self) -> Vec<Stamp<A, E>> {
        let recorded_table = self.table.references.iter().zip(&self.values).map(|((row, column), value)| match column {
            Some(column) => Stamp::Matrix(row.clone(), column.clone(), *value),
            None => Stamp::RightHandSide(row.clone(), *value),
        });
        recorded_table.chain(self.listed().iter().cloned()).collect()
    }

    /// The stamps written since the last clear, the buffer given up.
    pub fn into_vec(self) -> Vec<Stamp<A, E>> {
        self.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list after an assembly that stamped `first` and another that stamped `second`.
    struct AssemblyPair;

    impl AssemblyPair {
        fn of(first: &[(usize, usize, f64)], second: &[(usize, usize, f64)]) -> Vec<(usize, usize, f64)> {
            let mut list = StampList::default();
            for assembly in [first, second] {
                list.clear();
                assembly.iter().for_each(|(row, column, value)| list.matrix(row, column, *value));
            }
            let read = |stamp: &Stamp<usize, f64>| match stamp {
                Stamp::Matrix(row, column, value) => (*row, *column, *value),
                Stamp::RightHandSide(..) => panic!("only the matrix is stamped"),
            };
            list.to_vec().iter().map(read).collect()
        }
    }

    #[test]
    fn a_list_holds_the_stamps_of_its_last_assembly_alone() {
        let first = [(0, 0, 1.0), (0, 1, 2.0), (1, 1, 3.0)];
        for second in [&[(0, 0, 4.0), (0, 1, 5.0), (1, 1, 6.0)][..], &[(1, 0, 4.0), (0, 1, 5.0)], &[], &[(0, 0, 4.0), (1, 1, 5.0), (1, 1, 6.0), (1, 0, 7.0)]] {
            assert_eq!(AssemblyPair::of(&first, second), second);
        }
    }

    #[test]
    fn a_table_holds_the_places_of_its_first_stamping_and_each_later_one_writes_values() {
        let mut list: StampList<usize, f64> = StampList::default();
        for scale in [1.0, 2.0] {
            list.clear();
            list.begin_table(7);
            list.matrix(&0, &1, scale);
            list.right_hand_side(&1, 3.0 * scale);
            assert!(list.end_table());
            list.matrix(&1, &1, 5.0);
        }
        let read: Vec<_> = list.to_vec().into_iter().map(|stamp| match stamp {
            Stamp::Matrix(row, column, value) => (row, Some(column), value),
            Stamp::RightHandSide(row, value) => (row, None, value),
        }).collect();
        assert_eq!(read, [(0, Some(1), 2.0), (1, None, 6.0), (1, Some(1), 5.0)]);
        list.clear();
        list.begin_table(7);
        list.matrix(&0, &1, 1.0);
        assert!(!list.end_table(), "a stamping short of its table is told");
    }

    #[test]
    fn a_right_side_takes_the_place_of_a_matrix_entry() {
        let mut list: StampList<usize, f64> = StampList::default();
        list.matrix(&0, &0, 1.0);
        list.clear();
        list.right_hand_side(&0, 2.0);
        assert!(matches!(list.to_vec().as_slice(), [Stamp::RightHandSide(0, value)] if *value == 2.0));
    }
}
