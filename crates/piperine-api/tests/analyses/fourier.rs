//! `Fourier::of` over tables the test builds: the harmonics of signals whose sums are known in closed form, the
//! distortion measures and every refusal.

use std::f64::consts::PI;

use piperine_api::{Failure, Fourier, FourierRequest, FourierTable, Table, TableCell};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

/// The tables of the synthesized signals, at a fundamental of 1 kHz.
struct Synthesized;

impl Synthesized {
    /// The fundamental of every table, in hertz.
    const FUNDAMENTAL: f64 = 1e3;

    /// `0.5 + sin(wt) + 0.3 sin(2wt + 30 degrees) + 0.1 cos(3wt)`.
    fn three_tones(time: f64) -> f64 {
        let omega = 2.0 * PI * Self::FUNDAMENTAL;
        0.5 + (omega * time).sin() + 0.3 * (2.0 * omega * time + 30f64.to_radians()).sin() + 0.1 * (3.0 * omega * time).cos()
    }

    /// `(sin(3wt) + sin(4wt))^2`.
    fn two_tones_squared(time: f64) -> f64 {
        let omega = 2.0 * PI * Self::FUNDAMENTAL;
        ((3.0 * omega * time).sin() + (4.0 * omega * time).sin()).powi(2)
    }

    /// The columns `time` and `v` of `signal` at `times`.
    fn over(times: &[f64], signal: impl Fn(f64) -> f64) -> Table {
        Table {
            columns: vec!["time".into(), "v".into()],
            rows: times.iter().map(|time| vec![TableCell::Real(*time), TableCell::Real(signal(*time))]).collect(),
        }
    }

    /// The times `i / (200 f)` of `periods` periods, both ends included: the grid points themselves.
    fn grid_times(periods: usize) -> Vec<f64> {
        (0..=periods * Fourier::GRID).map(|i| i as f64 / (Fourier::GRID as f64 * Self::FUNDAMENTAL)).collect()
    }

    /// 1000 times over one period, both ends included, each inner one moved by a fixed fraction of the step.
    fn uneven_times() -> Vec<f64> {
        let step = 1.0 / (999.0 * Self::FUNDAMENTAL);
        (0..1000)
            .map(|i| match i {
                0 => 0.0,
                999 => 1.0 / Self::FUNDAMENTAL,
                _ => (i as f64 + 0.4 * (1.7 * i as f64).sin()) * step,
            })
            .collect()
    }

    /// The Fourier table of `v` of `table` with `harmonics` harmonics.
    fn transform(table: &Table, harmonics: u32) -> FourierTable {
        let request = FourierRequest { harmonics, ..FourierRequest::new(Self::FUNDAMENTAL) };
        Fourier::of(table, "v", &request).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The code and the message of the refusal of `signal` of `table`.
    fn refusal(table: &Table, signal: &str) -> (&'static str, String) {
        match Fourier::of(table, signal, &FourierRequest::new(Self::FUNDAMENTAL)) {
            Err(Failure::Host { code, message }) => (code, message),
            other => panic!("a refusal, found {other:?}"),
        }
    }
}

/// The comparisons of the tests.
struct Expected;

impl Expected {
    /// Holds `actual` to `wanted` under `contract`.
    fn holds(contract: ToleranceContract, quantity: &str, wanted: f64, actual: f64) {
        contract.assert(&Point::new("fourier", quantity, Coordinate::OperatingPoint), wanted, actual);
    }

    /// Holds the computed value `actual` to `wanted`, to rounding. A value expected to be 0 is held as `1 + 0`, so the
    /// relative bound of `FUNCTION_GRID` reads as an absolute one.
    fn exact(quantity: &str, wanted: f64, actual: f64) {
        let shift = if wanted == 0.0 { 1.0 } else { 0.0 };
        Self::holds(ToleranceContract::FUNCTION_GRID, quantity, wanted + shift, actual + shift);
    }
}

#[test]
fn three_tones_on_the_grid_give_their_magnitudes_and_phases() {
    let table = Synthesized::transform(&Synthesized::over(&Synthesized::grid_times(1), Synthesized::three_tones), 9);
    assert_eq!(table.signal, "v");
    assert_eq!(table.harmonics.len(), 10);
    Expected::exact("mean", 0.5, table.harmonics[0].magnitude);
    for (row, magnitude, phase) in [(1, 1.0, 0.0), (2, 0.3, 30.0), (3, 0.1, 90.0)] {
        let harmonic = table.harmonics[row];
        assert_eq!(harmonic.frequency, row as f64 * Synthesized::FUNDAMENTAL);
        Expected::exact("magnitude", magnitude, harmonic.magnitude);
        Expected::exact("phase", phase, harmonic.phase);
        Expected::exact("normalized magnitude", magnitude, harmonic.normalized_magnitude);
        Expected::exact("normalized phase", phase, harmonic.normalized_phase);
    }
    for harmonic in &table.harmonics[4..] {
        Expected::exact("absent harmonic", 0.0, harmonic.magnitude);
    }
    Expected::exact("thd", 31.622776601683793, table.thd);
}

#[test]
fn uneven_samples_are_interpolated_onto_the_grid() {
    let table = Synthesized::transform(&Synthesized::over(&Synthesized::uneven_times(), Synthesized::three_tones), 9);
    let contract = ToleranceContract::AC_MAGNITUDE;
    Expected::holds(contract, "mean", 0.5, table.harmonics[0].magnitude);
    for (row, magnitude) in [(1, 1.0), (2, 0.3), (3, 0.1)] {
        Expected::holds(contract, "magnitude", magnitude, table.harmonics[row].magnitude);
    }
    for (row, phase) in [(2, 30.0), (3, 90.0)] {
        Expected::holds(contract, "phase", phase, table.harmonics[row].phase);
    }
    // the phase 0 of the fundamental has no relative bound: held as 1 + 0
    Expected::holds(contract, "phase of the fundamental", 1.0, 1.0 + table.harmonics[1].phase);
    Expected::holds(contract, "thd", 31.622776601683793, table.thd);
}

#[test]
fn a_signal_that_is_no_column_is_e0801() {
    let table = Synthesized::over(&Synthesized::grid_times(1), Synthesized::three_tones);
    let (code, message) = Synthesized::refusal(&table, "out");
    assert_eq!(code, "E0801");
    assert!(message.contains("`out`"), "{message}");
}

#[test]
fn a_column_that_is_not_real_or_a_short_table_is_p0010() {
    let mut discrete = Synthesized::over(&Synthesized::grid_times(1), Synthesized::three_tones);
    discrete.rows.iter_mut().for_each(|row| row[1] = TableCell::Bool(true));
    let (code, message) = Synthesized::refusal(&discrete, "v");
    assert_eq!(code, "P0010");
    assert!(message.contains("`v`"), "{message}");

    // the first 181 rows: 0.9 periods
    let mut short = Synthesized::over(&Synthesized::grid_times(1), Synthesized::three_tones);
    short.rows = short.rows.into_iter().take(181).collect();
    let (code, message) = Synthesized::refusal(&short, "v");
    assert_eq!(code, "P0010");
    assert!(message.contains("9e-4 s") && message.contains("1e-3 s"), "{message}");
}

#[test]
fn hd2_and_hd3_are_the_second_and_third_harmonics_in_percent() {
    let table = Synthesized::transform(&Synthesized::over(&Synthesized::grid_times(1), Synthesized::three_tones), 9);
    Expected::exact("hd2", 30.0, table.hd2);
    Expected::exact("hd3", 10.0, table.hd3);
}

#[test]
fn hd3_and_hd2_are_nan_when_their_rows_do_not_exist() {
    let signal = Synthesized::over(&Synthesized::grid_times(1), Synthesized::three_tones);
    let two = Synthesized::transform(&signal, 2);
    assert!(two.hd3.is_nan(), "{two:?}");
    Expected::exact("hd2", 30.0, two.hd2);
    let one = Synthesized::transform(&signal, 1);
    // Part VIII §23: with `harmonics = 1` no harmonic above the fundamental was measured, so `thd` has no value either:
    // the 0 of an empty sum would read as a clean signal, and this one has 30 % of second harmonic
    assert!(one.thd.is_nan() && one.hd2.is_nan() && one.hd3.is_nan(), "{one:?}");
}

#[test]
fn intermodulation_products_fall_on_their_rows() {
    let table = Synthesized::transform(&Synthesized::over(&Synthesized::grid_times(1), Synthesized::two_tones_squared), 9);
    for (row, magnitude) in [(0, 1.0), (1, 1.0), (6, 0.5), (7, 1.0), (8, 0.5)] {
        Expected::exact("magnitude", magnitude, table.harmonics[row].magnitude);
    }
    for row in [2, 3, 4, 5, 9] {
        Expected::exact("absent product", 0.0, table.harmonics[row].magnitude);
    }
    for (row, phase) in [(1, 90.0), (6, -90.0), (7, -90.0), (8, -90.0)] {
        Expected::exact("phase", phase, table.harmonics[row].phase);
    }
}

#[test]
fn a_constant_signal_has_no_fundamental() {
    let table = Synthesized::transform(&Synthesized::over(&Synthesized::grid_times(1), |_| 2.5), 9);
    Expected::exact("mean", 2.5, table.harmonics[0].magnitude);
    assert!(table.thd.is_nan() && table.hd2.is_nan() && table.hd3.is_nan(), "{table:?}");
    for harmonic in &table.harmonics[1..] {
        assert!(harmonic.normalized_magnitude.is_nan() && harmonic.normalized_phase.is_nan(), "{harmonic:?}");
    }
}

#[test]
fn a_table_longer_than_a_period_uses_its_last_period() {
    // three periods; the first two hold an amplitude of 3, the last of 1
    let period = 1.0 / Synthesized::FUNDAMENTAL;
    let signal = |time: f64| if time < 2.0 * period { 3.0 } else { 1.0 } * (2.0 * PI * Synthesized::FUNDAMENTAL * time).sin();
    let table = Synthesized::transform(&Synthesized::over(&Synthesized::grid_times(3), signal), 9);
    Expected::exact("magnitude", 1.0, table.harmonics[1].magnitude);
    Expected::exact("phase", 0.0, table.harmonics[1].phase);
}
