//! The directions a poll of the search steps along: the axes of the coordinates, and orthogonal bases turned a new way each time.
//!
//! The idea is that of mesh adaptive direct search: the turned bases become dense over the polls, so a way up between two
//! coordinates, as along the edge of a constraint, is met with enough of them. Nothing is drawn at random: a basis is the
//! reflection of the axes through a point of the Halton sequence, so a search repeats itself bit for bit.
//! `reference/nelder_mead.py` of the feature `sweeps-montecarlo-optimization` takes the same bases.

/// The sequence of the bases of one search.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PollDirections {
    /// How many coordinates the search has.
    coordinates: usize,
    /// The number of the next point of the Halton sequence.
    next: u32,
}

impl PollDirections {
    /// The first point taken: point 1 is on an axis in two coordinates, where its basis would be the axes again.
    const FIRST: u32 = 2;

    /// The bases of a search over `coordinates`, none taken yet.
    pub(crate) fn new(coordinates: usize) -> PollDirections {
        PollDirections { coordinates, next: PollDirections::FIRST }
    }

    /// The axes, one direction for each coordinate.
    pub(crate) fn axes(&self) -> Vec<Vec<f64>> {
        (0..self.coordinates).map(|j| (0..self.coordinates).map(|k| PollDirections::identity(j, k)).collect()).collect()
    }

    /// The next turned basis: the axes reflected through the unit vector `v` of the next point, `I - 2 v v^T`. `None` for one
    /// coordinate, which has no direction but its axis.
    pub(crate) fn turned(&mut self) -> Option<Vec<Vec<f64>>> {
        if self.coordinates < 2 {
            return None;
        }
        let v: Vec<f64> = (0..self.coordinates).map(|k| 2.0 * PollDirections::radical_inverse(self.next, PollDirections::prime(k)) - 1.0).collect();
        self.next = self.next.saturating_add(1);
        // never 0: only a digit sequence in base 2 gives the middle of the range, and the other coordinates have odd bases
        let squared: f64 = v.iter().map(|x| x * x).sum();
        let entry = |j: usize, k: usize| PollDirections::identity(j, k) - 2.0 * v[j] * v[k] / squared;
        Some((0..self.coordinates).map(|j| (0..self.coordinates).map(|k| entry(j, k)).collect()).collect())
    }

    /// The entry of the identity at row `j` and column `k`.
    fn identity(j: usize, k: usize) -> f64 {
        if j == k { 1.0 } else { 0.0 }
    }

    /// The prime numbered `k` from 0.
    fn prime(k: usize) -> u32 {
        let mut found: Vec<u32> = Vec::new();
        let mut number = 2;
        while found.len() <= k {
            if found.iter().all(|prime| number % prime != 0) {
                found.push(number);
            }
            number += 1;
        }
        found[k]
    }

    /// The digits of `index` in `base`, mirrored behind the point: a number in (0, 1) for an index above 0.
    fn radical_inverse(mut index: u32, base: u32) -> f64 {
        let (mut share, mut value) = (1.0, 0.0);
        while index > 0 {
            share /= f64::from(base);
            value += share * f64::from(index % base);
            index /= base;
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::PollDirections;

    #[test]
    fn the_sequence_is_the_radical_inverse_in_the_first_primes() {
        assert_eq!([0, 1, 2, 3, 4, 11].map(PollDirections::prime), [2, 3, 5, 7, 11, 37]);
        // 6 is 110 in base 2
        assert_eq!([1, 2, 3, 6].map(|index| PollDirections::radical_inverse(index, 2)), [0.5, 0.25, 0.75, 0.375]);
    }

    #[test]
    fn a_turned_basis_is_orthogonal_and_each_is_new() {
        let mut directions = PollDirections::new(3);
        let dot = |one: &[f64], other: &[f64]| one.iter().zip(other).map(|(a, b)| a * b).sum::<f64>();
        let bases: Vec<Vec<Vec<f64>>> = (0..8).filter_map(|_| directions.turned()).collect();
        assert_eq!(bases.len(), 8);
        for basis in &bases {
            for (j, one) in basis.iter().enumerate() {
                for (k, other) in basis.iter().enumerate() {
                    // the rounding of three products of numbers at most 1
                    assert!((dot(one, other) - PollDirections::identity(j, k)).abs() <= 8.0 * f64::EPSILON, "{basis:?}");
                }
            }
        }
        assert!(bases.iter().enumerate().all(|(at, basis)| !bases[..at].contains(basis) && *basis != directions.axes()), "{bases:?}");
    }

    #[test]
    fn one_coordinate_has_its_axis_alone() {
        let mut directions = PollDirections::new(1);
        assert_eq!(directions.axes(), [[1.0]]);
        assert_eq!(directions.turned(), None);
    }
}
