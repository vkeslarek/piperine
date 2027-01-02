//! A Fourier table as rows: one row per harmonic, and the three distortion measures beside them.

use crate::fourier::FourierTable;
use crate::table::{Table, TableCell};

impl Table {
    /// The rows of `table`: the columns `harmonic`, `freq`, `mag`, `phase`, `norm_mag` and `norm_phase`, one row per
    /// harmonic, the phases in degrees.
    pub fn fourier(table: &FourierTable) -> Table {
        let columns = ["harmonic", "freq", "mag", "phase", "norm_mag", "norm_phase"].map(str::to_string).to_vec();
        let rows = table
            .harmonics
            .iter()
            .map(|harmonic| {
                vec![
                    TableCell::Integer(i128::from(harmonic.index)),
                    TableCell::Real(harmonic.frequency),
                    TableCell::Real(harmonic.magnitude),
                    TableCell::Real(harmonic.phase),
                    TableCell::Real(harmonic.normalized_magnitude),
                    TableCell::Real(harmonic.normalized_phase),
                ]
            })
            .collect();
        Table::new(columns, rows)
    }

    /// The summary lines of `table`: `thd`, `hd2` and `hd3`, each as a name and a value in percent.
    pub fn distortion(table: &FourierTable) -> Vec<(String, f64)> {
        [("thd", table.thd), ("hd2", table.hd2), ("hd3", table.hd3)].into_iter().map(|(name, value)| (name.to_string(), value)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fourier::Harmonic;

    /// A Fourier table of rows 0 to 2.
    struct SampleHarmonics;

    impl SampleHarmonics {
        /// The row `index` of magnitude `magnitude` and phase `phase` of a 1 kHz fundamental.
        fn row(index: u32, magnitude: f64, phase: f64) -> Harmonic {
            Harmonic { index, frequency: f64::from(index) * 1e3, magnitude, phase, normalized_magnitude: magnitude / 2.0, normalized_phase: phase }
        }
    }

    #[test]
    fn a_fourier_table_has_a_row_per_harmonic_and_three_measures() {
        let table = FourierTable { signal: "out".into(), harmonics: vec![SampleHarmonics::row(0, 0.5, 0.0), SampleHarmonics::row(1, 2.0, 30.0), SampleHarmonics::row(2, 1.0, 60.0)], thd: 50.0, hd2: 40.0, hd3: 30.0, beside_component: None };
        let rows = Table::fourier(&table);
        assert_eq!(rows.columns, ["harmonic", "freq", "mag", "phase", "norm_mag", "norm_phase"]);
        assert_eq!(rows.rows.len(), 3);
        assert!(rows.rows.iter().all(|row| row.len() == 6), "{rows:?}");
        assert_eq!(rows.rows[2], [TableCell::Integer(2), TableCell::Real(2e3), TableCell::Real(1.0), TableCell::Real(60.0), TableCell::Real(0.5), TableCell::Real(60.0)]);
        assert_eq!(Table::distortion(&table), [("thd".to_string(), 50.0), ("hd2".to_string(), 40.0), ("hd3".to_string(), 30.0)]);
    }
}
