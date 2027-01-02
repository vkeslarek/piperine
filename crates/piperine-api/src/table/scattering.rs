//! The scattering matrix of an `sp` run as rows: one row per frequency, the magnitude and the phase of each entry.

use piperine_solver::prelude::{ScatteringMatrix, SpResult};

use crate::table::{TableColumn, TableRows, Table, TableCell};

impl Table {
    /// The rows of `result`: the column `freq`, then `mag(S<i><j>)` and `phase(S<i><j>)` for `i` and `j` over the ports in
    /// row-major order, `S<i>_<j>` with more than 9 ports, where two digits would not tell `i` from `j`. The magnitude is
    /// `|S|` and the phase `arg(S)` in degrees.
    pub fn scattering(result: &SpResult) -> Table {
        let mut table = Table::scattering_columns(result.port_count);
        table.rows = result.frequencies.iter().zip(&result.scattering).map(|(frequency, matrix)| Table::scattering_row(*frequency, matrix)).collect();
        table
    }

    /// The columns of [`Table::scattering`] over `ports` ports, with no row.
    pub(crate) fn scattering_columns(ports: usize) -> Table {
        let separator = if ports > 9 { "_" } else { "" };
        let mut columns = vec![TableColumn::from("freq")];
        for i in 1..=ports {
            for j in 1..=ports {
                let entry = format!("S{i}{separator}{j}");
                columns.push(TableColumn::magnitude(entry.clone(), None));
                columns.push(TableColumn::phase(entry, None));
            }
        }
        Table::of(columns, TableRows::default())
    }

    /// The row of [`Table::scattering`] at `frequency`, from the scattering matrix there.
    pub(crate) fn scattering_row(frequency: f64, matrix: &ScatteringMatrix) -> Vec<TableCell> {
        let mut row = vec![TableCell::Real(frequency)];
        for i in 0..matrix.nrows() {
            for j in 0..matrix.ncols() {
                let entry = matrix[[i, j]];
                row.push(TableCell::Real(entry.norm()));
                row.push(TableCell::Real(entry.arg().to_degrees()));
            }
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndarray::{Array2, arr2};
    use num_complex::Complex64;

    /// A result of one frequency.
    struct SampleScattering;

    impl SampleScattering {
        /// The matrix `matrix` at 1 MHz, every port referenced to 50 ohms.
        fn at_one_megahertz(matrix: Array2<Complex64>) -> SpResult {
            let ports = matrix.nrows();
            SpResult { frequencies: vec![1e6], scattering: vec![matrix], reference_impedance: vec![50.0; ports], port_count: ports }
        }
    }

    #[test]
    fn two_ports_give_their_eight_columns_in_row_major_order() {
        let matrix = arr2(&[[Complex64::new(0.5, 0.0), Complex64::new(0.0, 0.5)], [Complex64::new(-0.25, 0.0), Complex64::new(1.0, 0.0)]]);
        let table = Table::scattering(&SampleScattering::at_one_megahertz(matrix));
        assert_eq!(table.columns, ["freq", "mag(S11)", "phase(S11)", "mag(S12)", "phase(S12)", "mag(S21)", "phase(S21)", "mag(S22)", "phase(S22)"]);
        let expected = [1e6, 0.5, 0.0, 0.5, 90.0, 0.25, 180.0, 1.0, 0.0].map(TableCell::Real).to_vec();
        assert_eq!(table.rows, [expected]);
    }

    #[test]
    fn ten_ports_name_each_entry_with_an_underscore() {
        let table = Table::scattering(&SampleScattering::at_one_megahertz(Array2::zeros((10, 10))));
        assert_eq!(table.columns.len(), 201);
        assert_eq!(table.columns[1], "mag(S1_1)");
        assert_eq!(table.columns[200], "phase(S10_10)");
        assert!(table.rows.iter().all(|row| row.len() == 201), "{table:?}");
    }
}
