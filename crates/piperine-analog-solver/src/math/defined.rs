//! The unknowns that only define themselves, taken out of the matrix that is factored.
//!
//! The row of a *defined unknown* `o` gives it from others: `d·x_o + Σ a_oj·x_j = b_o`, where `d` is 1 as the solver stamps
//! it. So `x_o = (b_o − Σ a_oj·x_j) / d`, and every row `i` that reads `o` with `g` takes `−(g / d)·a_oj` at `(i, j)` and
//! loses `(g / d)·b_o` of its right side. The system left is that of the other unknowns; each defined one is recovered from
//! its row after the solve. The order of elimination puts a defined unknown before those its row reads, so that a row is
//! never changed after its own unknown was taken out.

use std::collections::{BTreeMap, BTreeSet};

use crate::math::linear::{Stamp, Term};
use crate::math::number::NumberScalar;

/// One defined unknown as it is taken out.
#[derive(Debug, Clone)]
struct Elimination {
    /// The unknown, in the full system.
    unknown: usize,
    /// The place of its diagonal.
    diagonal: usize,
    /// The rows still in the system that read it, with the place of what each reads it by.
    readers: Vec<(usize, usize)>,
    /// The unknowns its row reads, with the place of each.
    reads: Vec<(usize, usize)>,
    /// Per reader and read, the place the product adds to, reader by reader.
    products: Vec<usize>,
}

/// Where the values of a system sit and what its eliminations do with them: a function of the positions of the matrix alone.
#[derive(Debug, Clone, Default)]
struct EliminationPlan {
    /// The place of each position of the matrix, those the eliminations fill included.
    places: BTreeMap<(usize, usize), usize>,
    /// In the order they are done.
    eliminations: Vec<Elimination>,
    /// The place, row and column of each entry of the reduced matrix, the last two in its numbering.
    kept: Vec<(usize, usize, usize)>,
    /// The unknown of the full system at each place of the reduced one.
    full_of: Vec<usize>,
}

/// The elimination of the defined unknowns of one system, with the values of its last stamping.
#[derive(Debug, Clone)]
pub(crate) struct DefinedUnknowns<E: NumberScalar> {
    /// The unknowns the system says it defines.
    defined: BTreeSet<usize>,
    plan: EliminationPlan,
    /// The matrix, by place.
    values: Vec<E>,
    /// The right side, by row of the full system, as the eliminations leave it.
    right: Vec<E>,
    /// Per term of the last stamping, its row, column and place: the next one mostly stamps the same in the same order.
    seen: Vec<(usize, usize, usize)>,
    /// The reduced system as stamps.
    stamps: Vec<Stamp<usize, E>>,
    /// How many times the plan was made again for positions the pattern had not.
    plans: usize,
}

impl<E: NumberScalar> DefinedUnknowns<E> {
    /// The elimination of `defined` from a system of order `size` whose matrix has `positions`.
    pub(crate) fn new(size: usize, positions: impl IntoIterator<Item = (usize, usize)>, defined: BTreeSet<usize>) -> Self {
        let plan = EliminationPlan::of(size, positions.into_iter().collect(), &defined);
        let values = vec![E::zero(); plan.places.len()];
        Self { defined, plan, values, right: vec![E::zero(); size], seen: Vec::new(), stamps: Vec::new(), plans: 0 }
    }

    /// The order of the reduced system.
    pub(crate) fn solved(&self) -> usize {
        self.plan.full_of.len()
    }

    /// The unknowns taken out.
    pub(crate) fn eliminated(&self) -> impl Iterator<Item = usize> + '_ {
        self.plan.eliminations.iter().map(|elimination| elimination.unknown)
    }

    /// The matrix of the last [`reduce`](Self::reduce) as a failed solve is diagnosed, by the unknowns of the full system: the
    /// reduced one, and 1 at each unknown taken out, which its row always determines.
    pub(crate) fn diagnosis(&self) -> Vec<Stamp<usize, E>> {
        let kept = self.plan.kept.iter().map(|&(place, row, column)| Stamp::Matrix(self.plan.full_of[row], self.plan.full_of[column], self.values[place]));
        kept.chain(self.eliminated().map(|unknown| Stamp::Matrix(unknown, unknown, E::one()))).collect()
    }

    /// The positions of the reduced matrix, a zero at each.
    pub(crate) fn pattern(&self) -> Vec<Stamp<usize, E>> {
        self.plan.kept.iter().map(|&(_, row, column)| Stamp::Matrix(row, column, E::zero())).collect()
    }

    /// Takes the defined unknowns out of the system `terms` stamp and gives the stamps of the reduced one, at the same places at
    /// every call. A term at a position the pattern had not makes the places again with it.
    pub(crate) fn reduce(&mut self, terms: &[Term<E>]) {
        self.gather(terms);
        for elimination in &self.plan.eliminations {
            let pivot = self.values[elimination.diagonal];
            let held = self.right[elimination.unknown];
            for (at, &(row, place)) in elimination.readers.iter().enumerate() {
                let factor = self.values[place] / pivot;
                self.values[place] = factor;
                if factor == E::zero() {
                    continue;
                }
                self.right[row] += -(factor * held);
                let products = &elimination.products[at * elimination.reads.len()..][..elimination.reads.len()];
                for (&(_, read), &product) in elimination.reads.iter().zip(products) {
                    let value = self.values[read];
                    self.values[product] += -(factor * value);
                }
            }
        }
        self.stamps.clear();
        self.stamps.extend(self.plan.kept.iter().map(|&(place, row, column)| Stamp::Matrix(row, column, self.values[place])));
        let right = self.plan.full_of.iter().enumerate().map(|(row, &full)| Stamp::RightHandSide(row, self.right[full]));
        self.stamps.extend(right);
    }

    /// The reduced system of the last [`reduce`](Self::reduce).
    pub(crate) fn stamps(&self) -> &[Stamp<usize, E>] {
        &self.stamps
    }

    /// Sums `terms` at their places.
    fn gather(&mut self, terms: &[Term<E>]) {
        self.values.fill(E::zero());
        self.right.fill(E::zero());
        let mut at = 0;
        for term in terms {
            let Some(column) = term.column else {
                self.right[term.row] += term.value;
                continue;
            };
            let place = match self.seen.get(at) {
                Some(&(row, held, place)) if row == term.row && held == column => Some(place),
                _ => self.plan.places.get(&(term.row, column)).copied(),
            };
            let Some(place) = place else {
                self.widen(terms);
                return self.gather(terms);
            };
            match self.seen.get_mut(at) {
                Some(seen) => *seen = (term.row, column, place),
                None => self.seen.push((term.row, column, place)),
            }
            at += 1;
            self.values[place] += term.value;
        }
    }

    /// Makes the places again with every position of `terms` the pattern had not, all at once: a plan is made in the size of the
    /// system, and a stamping may bring a new position for each unknown.
    fn widen(&mut self, terms: &[Term<E>]) {
        let mut positions: BTreeSet<(usize, usize)> = self.plan.places.keys().copied().collect();
        positions.extend(terms.iter().filter_map(|term| Some((term.row, term.column?))));
        self.plan = EliminationPlan::of(self.right.len(), positions, &self.defined);
        self.values = vec![E::zero(); self.plan.places.len()];
        self.seen.clear();
        self.plans += 1;
    }

    /// Takes the defined unknowns out of a right side given by row of the full system, in place, with the matrix of the last
    /// [`reduce`](Self::reduce), and writes that of the reduced one to `reduced`.
    pub(crate) fn reduce_right(&self, right: &mut [E], reduced: &mut [E]) {
        for elimination in &self.plan.eliminations {
            let held = right[elimination.unknown];
            for &(row, place) in &elimination.readers {
                right[row] += -(self.values[place] * held);
            }
        }
        reduced.iter_mut().zip(&self.plan.full_of).for_each(|(reduced, &full)| *reduced = right[full]);
    }

    /// Writes to `full` the solution of the full system whose reduced part is `reduced`, for the right side of the last
    /// [`reduce`](Self::reduce).
    pub(crate) fn recover(&self, reduced: &[E], full: &mut [E]) {
        self.recover_of(reduced, &self.right, full);
    }

    /// Writes to `full` the solution of the full system whose reduced part is `reduced`, for a right side the eliminations
    /// went over ([`reduce_right`](Self::reduce_right)).
    pub(crate) fn recover_of(&self, reduced: &[E], right: &[E], full: &mut [E]) {
        for (&value, &unknown) in reduced.iter().zip(&self.plan.full_of) {
            full[unknown] = value;
        }
        for elimination in self.plan.eliminations.iter().rev() {
            let mut left = right[elimination.unknown];
            for &(column, place) in &elimination.reads {
                left += -(self.values[place] * full[column]);
            }
            full[elimination.unknown] = left / self.values[elimination.diagonal];
        }
    }
}

impl EliminationPlan {
    /// The plan that takes `defined` out of a matrix of order `size` with `positions`.
    fn of(size: usize, positions: BTreeSet<(usize, usize)>, defined: &BTreeSet<usize>) -> Self {
        let mut rows = vec![BTreeSet::new(); size];
        let mut columns = vec![BTreeSet::new(); size];
        let mut places = BTreeMap::new();
        for (row, column) in positions {
            rows[row].insert(column);
            columns[column].insert(row);
            let next = places.len();
            places.entry((row, column)).or_insert(next);
        }
        for &unknown in defined {
            rows[unknown].insert(unknown);
            columns[unknown].insert(unknown);
            let next = places.len();
            places.entry((unknown, unknown)).or_insert(next);
        }
        let order = Self::order(&rows, defined);
        let mut eliminations = Vec::new();
        let mut taken = vec![false; size];
        for unknown in order {
            let readers: Vec<usize> = columns[unknown].iter().copied().filter(|&row| row != unknown && !taken[row]).collect();
            let reads: Vec<usize> = rows[unknown].iter().copied().filter(|&column| column != unknown).collect();
            let mut products = Vec::with_capacity(readers.len() * reads.len());
            for &row in &readers {
                for &column in &reads {
                    rows[row].insert(column);
                    columns[column].insert(row);
                    let next = places.len();
                    products.push(*places.entry((row, column)).or_insert(next));
                }
            }
            taken[unknown] = true;
            eliminations.push(Elimination {
                unknown,
                diagonal: places[&(unknown, unknown)],
                readers: readers.iter().map(|&row| (row, places[&(row, unknown)])).collect(),
                reads: reads.iter().map(|&column| (column, places[&(unknown, column)])).collect(),
                products,
            });
        }
        let full_of: Vec<usize> = (0..size).filter(|&unknown| !taken[unknown]).collect();
        // the place of each unknown of the full system in the reduced one; none for one taken out
        let mut reduced_of = vec![None; size];
        full_of.iter().enumerate().for_each(|(reduced, &full)| reduced_of[full] = Some(reduced));
        let kept = places.iter().filter_map(|(&(row, column), &place)| Some((place, reduced_of[row]?, reduced_of[column]?))).collect();
        Self { places, eliminations, kept, full_of }
    }

    /// The defined unknowns in an order in which each comes before those its row reads. One in a circle of reads has no such
    /// place and stays in the system.
    fn order(rows: &[BTreeSet<usize>], defined: &BTreeSet<usize>) -> Vec<usize> {
        let reads = |unknown: usize| rows[unknown].iter().copied().filter(move |&column| column != unknown && defined.contains(&column));
        let mut readers: BTreeMap<usize, usize> = defined.iter().map(|&unknown| (unknown, 0)).collect();
        for &unknown in defined {
            for column in reads(unknown) {
                *readers.entry(column).or_default() += 1;
            }
        }
        let mut order: Vec<usize> = readers.iter().filter(|(_, count)| **count == 0).map(|(&unknown, _)| unknown).collect();
        let mut at = 0;
        while let Some(&unknown) = order.get(at) {
            for column in reads(unknown) {
                if let Some(count) = readers.get_mut(&column) {
                    *count -= 1;
                    if *count == 0 {
                        order.push(column);
                    }
                }
            }
            at += 1;
        }
        order
    }
}

#[cfg(test)]
mod tests {
    use num_complex::Complex;

    use super::*;
    use crate::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix};

    /// A sparse system whose last unknowns are defined, in chains, with values drawn from a seed.
    struct DrawnSystem<E: NumberScalar> {
        size: usize,
        defined: BTreeSet<usize>,
        terms: Vec<Term<E>>,
        state: u64,
    }

    impl<E: NumberScalar> DrawnSystem<E> {
        /// `solved` unknowns, then `chains` chains of `depth` defined ones, each defined from the next of its chain and two
        /// solved ones, and each solved one reading the head and another link of a chain.
        fn drawn(seed: u64, solved: usize, chains: usize, depth: usize, value: fn(f64, f64) -> E) -> Self {
            let size = solved + chains * depth;
            let mut system = Self { size, defined: (solved..size).collect(), terms: Vec::new(), state: seed };
            for row in 0..solved {
                let diagonal = value(8.0 + system.draw(), system.draw());
                system.add(row, Some(row), diagonal);
                for column in [system.pick(solved), solved + system.pick(chains) * depth, solved + system.pick(chains * depth)] {
                    let entry = value(system.draw(), system.draw());
                    system.add(row, Some(column), entry);
                }
                let right = value(system.draw(), system.draw());
                system.add(row, None, right);
            }
            for chain in 0..chains {
                for link in 0..depth {
                    let row = solved + chain * depth + link;
                    system.add(row, Some(row), E::one());
                    let mut columns = vec![system.pick(solved), system.pick(solved)];
                    columns.extend((link + 1 < depth).then_some(row + 1));
                    for column in columns {
                        let entry = value(system.draw(), system.draw());
                        system.add(row, Some(column), entry);
                    }
                    let right = value(system.draw(), system.draw());
                    system.add(row, None, right);
                }
            }
            system
        }

        /// A value of -1 to 1.
        fn draw(&mut self) -> f64 {
            self.state = self.state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.state >> 33) as f64 / (1u64 << 30) as f64 - 1.0
        }

        /// A number below `bound`.
        fn pick(&mut self, bound: usize) -> usize {
            (((self.draw() + 1.0) * 0.5 * bound as f64) as usize).min(bound - 1)
        }

        fn add(&mut self, row: usize, column: Option<usize>, value: E) {
            self.terms.push(Term { row, column, value, contribution: Term::<E>::ALONE });
        }

        fn stamps(&self) -> Vec<Stamp<usize, E>> {
            let stamp = |term: &Term<E>| term.column.map_or(Stamp::RightHandSide(term.row, term.value), |column| Stamp::Matrix(term.row, column, term.value));
            self.terms.iter().map(stamp).collect()
        }

        /// The solution of the whole matrix.
        fn whole(&self) -> Vec<E> {
            let symbolic = FaerSymbolicMatrix::new(self.size, self.stamps()).expect("a regular pattern");
            let mut system = FaerSparseLinearSystem::new(self.size);
            system.apply_stamps(self.stamps());
            system.solve_with_backend(&symbolic).expect("the whole system solves").to_vec()
        }

        /// The solution through the reduced matrix, from the positions `known` of the pattern.
        fn reduced(&self, known: impl Iterator<Item = (usize, usize)>) -> (usize, Vec<E>) {
            let mut defined = DefinedUnknowns::new(self.size, known, self.defined.clone());
            defined.reduce(&self.terms);
            let solved = defined.solved();
            let symbolic = FaerSymbolicMatrix::new(solved, defined.pattern()).expect("a regular pattern");
            let mut system = FaerSparseLinearSystem::new(solved);
            system.apply_stamps_from(defined.stamps());
            let reduced = system.solve_with_backend(&symbolic).expect("the reduced system solves").to_vec();
            let mut full = vec![E::zero(); self.size];
            defined.recover(&reduced, &mut full);
            (solved, full)
        }

        /// The positions of the matrix.
        fn positions(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
            self.terms.iter().filter_map(|term| Some((term.row, term.column?)))
        }

        /// Asserts that the reduced system gives the solution of the whole one to 1e-12 relative.
        fn agrees(&self, solved: usize, what: &str) {
            let whole = self.whole();
            let (order, reduced) = self.reduced(self.positions());
            assert_eq!(order, solved, "{what}: every defined unknown is out of the matrix");
            let largest = whole.iter().map(|value| NumberScalar::abs(*value)).fold(0.0, f64::max);
            for (unknown, (whole, reduced)) in whole.iter().zip(&reduced).enumerate() {
                let difference = NumberScalar::abs(*whole - *reduced);
                assert!(difference <= 1e-12 * largest, "{what}: unknown {unknown} differs by {difference} of {largest}");
            }
        }
    }

    #[test]
    fn a_reduced_real_system_gives_the_solution_of_the_whole_one() {
        for depth in 1..=4 {
            for seed in 1..=20 {
                DrawnSystem::drawn(seed, 30, 6, depth, |real, _| real).agrees(30, &format!("depth {depth} seed {seed}"));
            }
        }
    }

    #[test]
    fn a_reduced_complex_system_gives_the_solution_of_the_whole_one() {
        for depth in 1..=4 {
            for seed in 1..=20 {
                DrawnSystem::drawn(seed, 30, 6, depth, Complex::new).agrees(30, &format!("depth {depth} seed {seed}"));
            }
        }
    }

    #[test]
    fn a_position_the_pattern_had_not_is_taken_in_at_the_stamping() {
        let system = DrawnSystem::drawn(3, 30, 6, 3, |real, _| real);
        let (_, told) = system.reduced(system.positions());
        let (_, untold) = system.reduced(system.positions().filter(|&(row, column)| row == column));
        assert_eq!(told.len(), untold.len());
        let largest = told.iter().map(|value| value.abs()).fold(0.0, f64::max);
        assert!(told.iter().zip(&untold).all(|(a, b)| (a - b).abs() <= 1e-12 * largest));
    }

    #[test]
    fn a_stamping_with_many_new_positions_makes_the_plan_once() {
        let per_chain = [10, 100].map(|chains| {
            let system = DrawnSystem::drawn(5, 5 * chains, chains, 2, |real, _| real);
            let mut defined = DefinedUnknowns::new(system.size, system.positions().filter(|&(row, column)| row == column), system.defined.clone());
            defined.reduce(&system.terms);
            defined.reduce(&system.terms);
            assert_eq!(defined.plans, 1, "{chains} chains");
            let work: usize = defined.plan.eliminations.iter().map(|elimination| elimination.products.len()).sum();
            work / chains
        });
        // the work of the plan grows with the system and no faster
        assert!(per_chain[1] <= per_chain[0] * 5 / 4, "{per_chain:?}");
    }

    #[test]
    fn defined_unknowns_that_read_each_other_stay_in_the_matrix() {
        let terms: Vec<Term<f64>> = [(0, 0, 2.0), (0, 1, 1.0), (1, 1, 1.0), (1, 2, 0.5), (2, 2, 1.0), (2, 1, 0.5)].map(|(row, column, value)| Term { row, column: Some(column), value, contribution: Term::<f64>::ALONE }).to_vec();
        let defined = DefinedUnknowns::<f64>::new(3, terms.iter().filter_map(|term| Some((term.row, term.column?))), [1, 2].into());
        assert_eq!(defined.solved(), 3);
    }
}
