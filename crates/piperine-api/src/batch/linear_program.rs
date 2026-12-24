//! The linear program each step of the gradient search solves: a small dense one, every variable between two bounds.
//!
//! The simplex method in two phases over one table. Each variable is measured from its lower bound in units of its width and each
//! row in units of its largest coefficient, so one threshold says what is nothing whatever the size of the step asked; an upper
//! bound is a row. Bland's rule (the first column that helps, the first row of equals) keeps a degenerate corner from turning in a
//! circle.

/// The largest `objective` over the points of a box that meet every row.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LinearProgram {
    /// The coefficient of each variable in what is made largest.
    pub(crate) objective: Vec<f64>,
    /// Each constraint: its coefficients, and the bound their sum may not pass.
    pub(crate) rows: Vec<(Vec<f64>, f64)>,
    /// The lowest value of each variable, a finite number.
    pub(crate) low: Vec<f64>,
    /// The highest value of each variable, a finite number.
    pub(crate) high: Vec<f64>,
}

impl LinearProgram {
    /// What counts as nothing in the scaled table, whose coefficients are at most 1.
    const NOTHING: f64 = 1e-11;

    /// The point with the largest objective, a variable that ends on a bound being that bound exactly; `None` when no point of the
    /// box meets every row.
    pub(crate) fn solve(&self) -> Option<Vec<f64>> {
        let widths: Vec<f64> = self.low.iter().zip(&self.high).map(|(low, high)| high - low).collect();
        if widths.iter().any(|width| *width < 0.0) {
            return None;
        }
        let mut table = SimplexTable::of(self.scaled_rows(&widths)?, widths.len());
        if !table.reaches_a_corner() {
            return None;
        }
        table.climb_along(&LinearProgram::scaled(&self.objective, &widths).0);
        Some(self.placed(&widths, &table.point()))
    }

    /// Every row and every upper bound over the scaled variables, whose lower bound is 0. `None` when a row with no coefficient is
    /// not met, for then no point meets it.
    fn scaled_rows(&self, widths: &[f64]) -> Option<Vec<(Vec<f64>, f64)>> {
        let mut rows = Vec::with_capacity(self.rows.len() + widths.len());
        for (coefficients, bound) in &self.rows {
            let rest = bound - coefficients.iter().zip(&self.low).map(|(coefficient, low)| coefficient * low).sum::<f64>();
            let (scaled, unit) = LinearProgram::scaled(coefficients, widths);
            if unit > 0.0 {
                rows.push((scaled, rest / unit));
            } else if rest < 0.0 {
                return None;
            }
        }
        rows.extend((0..widths.len()).map(|variable| ((0..widths.len()).map(|other| if other == variable { 1.0 } else { 0.0 }).collect(), 1.0)));
        Some(rows)
    }

    /// `coefficients` over the scaled variables, in units of the largest of them, and that unit: 0 when each is 0.
    fn scaled(coefficients: &[f64], widths: &[f64]) -> (Vec<f64>, f64) {
        let whole: Vec<f64> = coefficients.iter().zip(widths).map(|(coefficient, width)| coefficient * width).collect();
        let unit = whole.iter().fold(0.0, |largest: f64, coefficient| largest.max(coefficient.abs()));
        if unit > 0.0 { (whole.iter().map(|coefficient| coefficient / unit).collect(), unit) } else { (whole, 0.0) }
    }

    /// The point whose scaled variables are `shares`.
    fn placed(&self, widths: &[f64], shares: &[f64]) -> Vec<f64> {
        let place = |((share, width), (low, high)): ((&f64, &f64), (&f64, &f64))| {
            if *share <= LinearProgram::NOTHING {
                *low
            } else if *share >= 1.0 - LinearProgram::NOTHING {
                *high
            } else {
                low + share * width
            }
        };
        shares.iter().zip(widths).zip(self.low.iter().zip(&self.high)).map(place).collect()
    }
}

/// The table of the simplex method: rows `coefficients = right side`, each solved for the variable of its basis. Its columns are the
/// variables, one slack for each row, the variable of the first phase (what every row is missed by) and the right side.
#[derive(Debug, Clone, PartialEq)]
struct SimplexTable {
    /// The rows.
    rows: Vec<Vec<f64>>,
    /// The variable each row is solved for.
    basis: Vec<usize>,
    /// How many variables the program has.
    variables: usize,
}

impl SimplexTable {
    /// How many pivots a climb may take for each row and column: far above any it needs, and a bound should rounding defeat
    /// Bland's rule. A climb it stops is at a corner of the program all the same, only not the best.
    const PIVOTS: usize = 100;

    /// The table of `rows` over `variables` variables, solved for the slacks.
    fn of(rows: Vec<(Vec<f64>, f64)>, variables: usize) -> SimplexTable {
        let slacks = rows.len();
        let table_row = |(row, (mut coefficients, bound)): (usize, (Vec<f64>, f64))| {
            coefficients.extend((0..slacks).map(|slack| if slack == row { 1.0 } else { 0.0 }));
            coefficients.extend([-1.0, bound]);
            coefficients
        };
        let rows = rows.into_iter().enumerate().map(table_row).collect();
        SimplexTable { rows, basis: (variables..variables + slacks).collect(), variables }
    }

    /// The column of the first phase's variable.
    fn missed(&self) -> usize {
        self.variables + self.rows.len()
    }

    /// The first phase: moves to a corner that meets every row, and drops the variable they were missed by. False when there is none.
    fn reaches_a_corner(&mut self) -> bool {
        let missed = self.missed();
        let right_side = |row: &[f64]| row[missed + 1];
        let furthest = (0..self.rows.len()).min_by(|one, other| right_side(&self.rows[*one]).total_cmp(&right_side(&self.rows[*other])));
        if let Some(row) = furthest.filter(|row| right_side(&self.rows[*row]) < 0.0) {
            // the row missed by the most, solved for what it is missed by, leaves every right side at 0 or above
            let mut score = vec![0.0; missed + 2];
            score[missed] = -1.0;
            self.pivot(row, missed, &mut score);
            self.climb(&mut score, missed + 1);
            // the last entry of a score is the opposite of its value: here, how much is still missed
            if score[missed + 1] > LinearProgram::NOTHING {
                return false;
            }
            self.free(missed);
        }
        for row in &mut self.rows {
            row[missed] = 0.0;
        }
        true
    }

    /// Solves the row of the variable `leaving`, which is 0, for another one, if one is in it.
    fn free(&mut self, leaving: usize) {
        let Some(row) = self.basis.iter().position(|variable| *variable == leaving) else { return };
        if let Some(column) = (0..leaving).find(|column| self.rows[row][*column].abs() > LinearProgram::NOTHING) {
            self.pivot(row, column, &mut []);
        }
    }

    /// The second phase: climbs from the corner the table is at to the highest along `objective`.
    fn climb_along(&mut self, objective: &[f64]) {
        let missed = self.missed();
        let mut score = objective.to_vec();
        score.resize(missed + 2, 0.0);
        for (row, variable) in self.rows.iter().zip(&self.basis) {
            SimplexTable::clear(&mut score, *variable, row);
        }
        self.climb(&mut score, missed);
    }

    /// Pivots while one of the first `columns` columns raises `score`, by Bland's rule.
    fn climb(&mut self, score: &mut [f64], columns: usize) {
        for _ in 0..SimplexTable::PIVOTS * (self.rows.len() + columns) {
            let Some(column) = (0..columns).find(|column| score[*column] > LinearProgram::NOTHING) else { return };
            let Some(row) = self.tightest(column) else { return };
            self.pivot(row, column, score);
        }
    }

    /// The row that stops `column` first as it grows; of equals, the one whose variable is first.
    fn tightest(&self, column: usize) -> Option<usize> {
        let right = self.missed() + 1;
        let stops = self.rows.iter().zip(&self.basis).enumerate().filter(|(_, (row, _))| row[column] > LinearProgram::NOTHING);
        let stops = stops.map(|(index, (row, variable))| (row[right] / row[column], *variable, index));
        stops.min_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1))).map(|(_, _, index)| index)
    }

    /// Solves `row` for `column` and takes the column out of every other row and of `score`.
    fn pivot(&mut self, row: usize, column: usize, score: &mut [f64]) {
        let divisor = self.rows[row][column];
        let mut solved: Vec<f64> = self.rows[row].iter().map(|coefficient| coefficient / divisor).collect();
        solved[column] = 1.0;
        for (_, other) in self.rows.iter_mut().enumerate().filter(|(index, _)| *index != row) {
            SimplexTable::clear(other, column, &solved);
        }
        SimplexTable::clear(score, column, &solved);
        self.rows[row] = solved;
        self.basis[row] = column;
    }

    /// Takes `column` out of `target` with `solved`, the row solved for it.
    fn clear(target: &mut [f64], column: usize, solved: &[f64]) {
        let Some(factor) = target.get(column).copied().filter(|factor| *factor != 0.0) else { return };
        for (entry, coefficient) in target.iter_mut().zip(solved) {
            *entry -= factor * coefficient;
        }
        target[column] = 0.0;
    }

    /// The value of each variable of the program at the corner the table is at.
    fn point(&self) -> Vec<f64> {
        let mut point = vec![0.0; self.variables];
        for (row, variable) in self.rows.iter().zip(&self.basis) {
            if let Some(value) = point.get_mut(*variable) {
                *value = row[self.missed() + 1];
            }
        }
        point
    }
}

#[cfg(test)]
mod tests {
    use super::LinearProgram;

    /// Programs with a solution known by hand.
    struct ByHand;

    impl ByHand {
        /// The program of `objective` under `rows`, each variable between 0 and its entry of `high`.
        fn program(objective: &[f64], rows: &[(&[f64], f64)], high: &[f64]) -> LinearProgram {
            LinearProgram {
                objective: objective.to_vec(),
                rows: rows.iter().map(|(coefficients, bound)| (coefficients.to_vec(), *bound)).collect(),
                low: vec![0.0; high.len()],
                high: high.to_vec(),
            }
        }

        /// Asserts that `program` ends at `expected`, up to the rounding of its few pivots.
        fn ends_at(program: &LinearProgram, expected: &[f64]) {
            let found = program.solve().unwrap_or_else(|| panic!("{program:?} has a solution"));
            assert!(found.len() == expected.len() && found.iter().zip(expected).all(|(one, other)| (one - other).abs() <= 1e-12), "{found:?}, not {expected:?}");
        }
    }

    #[test]
    fn five_programs_by_hand() {
        // the corner of `2 y = 12` and `3 x + 2 y = 18`
        ByHand::ends_at(&ByHand::program(&[3.0, 5.0], &[(&[1.0, 0.0], 4.0), (&[0.0, 2.0], 12.0), (&[3.0, 2.0], 18.0)], &[10.0, 10.0]), &[2.0, 6.0]);
        // a box around 0: `x` goes to its bound, and `x + 2 y = 2` stops `y`
        let around = LinearProgram { low: vec![-1.0; 2], ..ByHand::program(&[1.0, 1.0], &[(&[1.0, 2.0], 2.0)], &[1.0, 1.0]) };
        ByHand::ends_at(&around, &[1.0, 0.5]);
        // the lower corner is outside `x + y >= 1`: the cheap variable goes to its bound, and the other gives the rest
        ByHand::ends_at(&ByHand::program(&[-1.0, -2.0], &[(&[-1.0, -1.0], -1.0)], &[0.75, 1.0]), &[0.75, 0.25]);
        // no point of the unit square has `x + y >= 3`
        assert_eq!(ByHand::program(&[1.0, 1.0], &[(&[-1.0, -1.0], -3.0)], &[1.0, 1.0]).solve(), None);
        // Beale's program, which goes round in a circle when the steepest column enters; its best is 1/20
        let beale: [(&[f64], f64); 2] = [(&[0.25, -60.0, -1.0 / 25.0, 9.0], 0.0), (&[0.5, -90.0, -1.0 / 50.0, 3.0], 0.0)];
        ByHand::ends_at(&ByHand::program(&[0.75, -150.0, 0.02, -6.0], &beale, &[1.0; 4]), &[0.04, 0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_variable_that_ends_on_a_bound_is_that_bound() {
        // 0.2 + (0.9 - 0.2) is not 0.9 in floating point
        let program = LinearProgram { objective: vec![1.0, -1.0], rows: Vec::new(), low: vec![0.2, 0.2], high: vec![0.9, 0.9] };
        assert_eq!(program.solve(), Some(vec![0.9, 0.2]));
    }

    #[test]
    fn a_program_of_any_size_has_the_same_solution() {
        // the third program by hand in a box a million times smaller, with a row a million times steeper
        let small = ByHand::program(&[-1.0, -2.0], &[(&[-1e6, -1e6], -1.0)], &[0.75e-6, 1e-6]);
        let found = small.solve().unwrap_or_else(|| panic!("{small:?} has a solution"));
        assert_eq!(found[0], 0.75e-6);
        assert!((found[1] - 0.25e-6).abs() <= 1e-18, "{found:?}");
    }

    #[test]
    fn a_row_with_no_coefficient_and_a_box_of_one_point_are_read() {
        assert_eq!(ByHand::program(&[1.0], &[(&[0.0], -1.0)], &[1.0]).solve(), None);
        assert_eq!(ByHand::program(&[1.0], &[(&[0.0], 0.0)], &[1.0]).solve(), Some(vec![1.0]));
        let fixed = LinearProgram { objective: vec![1.0], rows: Vec::new(), low: vec![2.0], high: vec![2.0] };
        assert_eq!(fixed.solve(), Some(vec![2.0]));
        // a bound below the other holds no point
        assert_eq!(LinearProgram { low: vec![3.0], ..fixed }.solve(), None);
    }
}
