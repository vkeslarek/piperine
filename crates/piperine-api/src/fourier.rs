//! `Fourier`: the harmonics of one column of a table over its last period, with the grid, the interpolation, the sums
//! and the phase convention of ngspice's `fourier` (`CKTfour`): a sine has phase 0.

use piperine_solver::prelude::Seconds;
use crate::failure::Failure;
use crate::request::FourierRequest;
use crate::table::{Table, TableCell};

/// The harmonics of one signal and its distortion measures.
#[derive(Debug, Clone, PartialEq)]
pub struct FourierTable {
    /// The column the table is of.
    pub signal: String,
    /// Row 0 (the mean), then one row per harmonic from the fundamental up.
    pub harmonics: Vec<Harmonic>,
    /// Total harmonic distortion in percent of the fundamental; `NaN` without a fundamental, and when the table has no
    /// harmonic above it.
    pub thd: f64,
    /// The second harmonic in percent of the fundamental; `NaN` when it has no value.
    pub hd2: f64,
    /// The third harmonic in percent of the fundamental; `NaN` when it has no value.
    pub hd3: f64,
    /// In a table of an orbit, the largest component of the orbit that is no multiple of the fundamental and stands above
    /// the run's `reltol` of the largest one: no row holds it and `thd` does not count it.
    pub beside_component: Option<BesideComponent>,
}

/// A component of an orbit that the harmonics of a fundamental do not hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BesideComponent {
    /// Its frequency, in hertz.
    pub frequency: f64,
    /// Its amplitude.
    pub magnitude: f64,
    /// The frequency of the orbit, which as the fundamental counts every component.
    pub orbit_frequency: f64,
}

impl FourierTable {
    /// What is to be said of the component the table does not count; `None` when there is none.
    pub fn warning(&self) -> Option<String> {
        let beside = self.beside_component?;
        let fundamental = self.harmonics.get(1).map_or(f64::NAN, |row| row.frequency);
        Some(format!(
            "the orbit, of {} Hz, holds {:e} of `{}` at {} Hz, no multiple of the {fundamental} Hz of `fourier`, and the THD does not count it: {} Hz as `fourier` counts every component",
            beside.orbit_frequency, beside.magnitude, self.signal, beside.frequency, beside.orbit_frequency
        ))
    }
}

/// One row of a Fourier table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Harmonic {
    /// 0 for the mean, `k` for the `k`th harmonic.
    pub index: u32,
    /// `index` times the fundamental, in hertz.
    pub frequency: f64,
    /// The amplitude; in row 0 the signed mean.
    pub magnitude: f64,
    /// The phase against a sine, in degrees.
    pub phase: f64,
    /// The magnitude over that of the fundamental.
    pub normalized_magnitude: f64,
    /// The phase less that of the fundamental, in `(-180, 180]` degrees.
    pub normalized_phase: f64,
}

/// The Fourier computation.
pub struct Fourier;

impl Fourier {
    /// The points of the grid over one period.
    pub const GRID: usize = 200;
    /// A fundamental at or under this fraction of the largest sample has no magnitude to normalize by.
    pub const ROUNDING_FLOOR: f64 = 1e-12;
    /// The rounding of `end - 1/fundamental`, as a fraction of the period, by which a table may start late.
    pub(crate) const SPAN_SLACK: f64 = 1e-9;

    /// The Fourier table of the column `signal` of `table`, whose first column is the time, over the last period of
    /// `request.fundamental`.
    pub fn of(table: &Table, signal: &str, request: &FourierRequest) -> Result<FourierTable, Failure> {
        Fourier::accept(request)?;
        let (times, values) = Fourier::signal_of(table, signal)?;
        let samples = Fourier::grid(&times, &values, 1.0 / request.fundamental, Fourier::GRID)?;
        let harmonics = Fourier::rows(&samples, request, 1);
        Ok(Fourier::measured(signal, harmonics, &samples))
    }

    /// The Fourier table of the column `signal` of `table`, the orbit of `period` seconds, for a fundamental that is a whole
    /// multiple `n` of the orbit's frequency ([`Fourier::refuse_beside_orbit`]): the sums run over the whole orbit, so harmonic
    /// `k` is harmonic `n k` of the orbit whatever the signal does in it. `reltol` is what a component beside them must stand
    /// above, as a share of the largest, to be told.
    pub(crate) fn of_orbit(table: &Table, signal: &str, request: &FourierRequest, period: f64, reltol: f64) -> Result<FourierTable, Failure> {
        Fourier::accept(request)?;
        let (times, values) = Fourier::signal_of(table, signal)?;
        // a whole number of at least 1, as the fundamental was accepted beside the orbit
        let cycles = (request.fundamental * period).round().max(1.0) as usize;
        let samples = Fourier::grid(&times, &values, period, Fourier::GRID * cycles)?;
        let harmonics = Fourier::rows(&samples, request, cycles);
        let mut found = Fourier::measured(signal, harmonics, &samples);
        found.beside_component = Fourier::beside_component(&samples, &found.harmonics, cycles, reltol).map(|(cycle, magnitude)| BesideComponent {
            frequency: cycle as f64 / period,
            magnitude,
            orbit_frequency: 1.0 / period,
        });
        Ok(found)
    }

    /// The times of `table` and the values of its column `signal`.
    fn signal_of(table: &Table, signal: &str) -> Result<(Vec<f64>, Vec<f64>), Failure> {
        let column = table.columns.iter().position(|name| name == signal).ok_or_else(|| Failure::Host {
            code: "E0801",
            message: format!("`{signal}` is no column of the table"),
        })?;
        Ok((Fourier::real_column(table, 0)?, Fourier::real_column(table, column)?))
    }

    /// The largest component of `samples`, an orbit that holds `cycles` periods of the fundamental, that is no multiple of the
    /// fundamental and stands above `reltol` of the largest component: its number of periods in the orbit and its amplitude.
    /// It is looked for up to the highest harmonic of `rows`, past which no row counts anything.
    fn beside_component(samples: &[f64], rows: &[Harmonic], cycles: usize, reltol: f64) -> Option<(usize, f64)> {
        if cycles < 2 {
            return None;
        }
        // what is left of the samples without the part that repeats with the fundamental: every component beside it
        let mut repeating = vec![0.0; Fourier::GRID];
        for (point, value) in samples.iter().enumerate() {
            repeating[point % Fourier::GRID] += value / cycles as f64;
        }
        let beside: Vec<f64> = samples.iter().enumerate().map(|(point, value)| value - repeating[point % Fourier::GRID]).collect();
        let peak = samples.iter().fold(0.0_f64, |peak, value| peak.max(value.abs()));
        let counted = rows.iter().skip(1).fold(0.0_f64, |largest, row| largest.max(row.magnitude));
        let floor = (reltol * counted).max(Fourier::ROUNDING_FLOOR.sqrt() * peak);
        if beside.iter().fold(0.0_f64, |most, value| most.max(value.abs())) <= floor {
            return None;
        }
        let highest = ((rows.len() - 1) * cycles).min(samples.len() / 2);
        (1..=highest)
            .filter(|cycle| cycle % cycles != 0)
            .map(|cycle| {
                let (sine, cosine) = Fourier::component(&beside, cycle);
                (cycle, sine.hypot(cosine))
            })
            .filter(|(_, magnitude)| *magnitude > floor && *magnitude > reltol * counted)
            .max_by(|(_, one), (_, other)| one.total_cmp(other))
    }

    /// The sine and the cosine amplitude of the component of `samples` that has `cycle` periods over them.
    fn component(samples: &[f64], cycle: usize) -> (f64, f64) {
        let count = samples.len() as f64;
        let (mut sine, mut cosine) = (0.0, 0.0);
        for (point, value) in samples.iter().enumerate() {
            let angle = 2.0 * std::f64::consts::PI * cycle as f64 * point as f64 / count;
            sine += value * angle.sin();
            cosine += value * angle.cos();
        }
        (2.0 / count * sine, 2.0 / count * cosine)
    }

    /// Refuses a fundamental that is no positive number and a count of harmonics outside 1 to the most.
    fn accept(request: &FourierRequest) -> Result<(), Failure> {
        if !(request.fundamental.is_finite() && request.fundamental > 0.0) {
            return Err(Fourier::refused(format!("`fourier` is a frequency above 0, not {}", request.fundamental)));
        }
        if !(1..=FourierRequest::MOST_HARMONICS).contains(&request.harmonics) {
            return Err(Fourier::refused(format!("`harmonics` is a whole number from 1 to {}, not {}", FourierRequest::MOST_HARMONICS, request.harmonics)));
        }
        Ok(())
    }

    /// `P0010` for a fundamental that is no whole multiple of the frequency of an orbit of `period` seconds, within `reltol`,
    /// the relative tolerance the orbit is found to: one period of it would be no whole part of the signal's.
    pub(crate) fn refuse_beside_orbit(request: &FourierRequest, period: f64, reltol: f64) -> Result<(), Failure> {
        let multiple = request.fundamental * period;
        let whole = multiple.round().max(1.0);
        if (multiple - whole).abs() <= reltol * whole {
            return Ok(());
        }
        Err(Fourier::refused(format!(
            "the frequency of the orbit, {} Hz (`period` {}), is what a `pss` run takes as `fourier`, or a whole multiple of it: {} Hz is none, and one period of it would hold no whole part of the orbit",
            1.0 / period,
            Seconds(period),
            request.fundamental
        )))
    }

    /// The `P0010` of `message`.
    fn refused(message: String) -> Failure {
        Failure::Host { code: "P0010", message }
    }

    /// The cells of the column at `column`, every one a real number.
    fn real_column(table: &Table, column: usize) -> Result<Vec<f64>, Failure> {
        table
            .rows
            .iter()
            .map(|row| match row.get(column) {
                Some(TableCell::Real(value)) => Ok(*value),
                _ => {
                    let name = table.columns.get(column).map_or("", String::as_str);
                    Err(Fourier::refused(format!("the column `{name}` holds a cell that is not a real number: it has no Fourier table")))
                }
            })
            .collect()
    }

    /// `points` samples of the last `span` seconds, read linearly between the rows; a time before the first row takes it.
    fn grid(times: &[f64], values: &[f64], period: f64, points: usize) -> Result<Vec<f64>, Failure> {
        let (Some(&first), Some(&end)) = (times.first(), times.last()) else {
            return Err(Fourier::refused(format!("an empty table spans no period of {period}", period = Seconds(period))));
        };
        if times.windows(2).any(|pair| pair[1] < pair[0]) {
            return Err(Fourier::refused("the times of the table go backwards: it has no Fourier table".to_string()));
        }
        let start = end - period;
        // false for a time that is not a number, which is refused with the short table
        let reaches = first <= start + Fourier::SPAN_SLACK * period;
        if !reaches {
            let [span, period] = Seconds::apart(end - first, period);
            return Err(Fourier::refused(format!("the table spans {span}, shorter than the period of {period}")));
        }
        Ok((0..points).map(|index| Fourier::sample(times, values, start + index as f64 * period / points as f64)).collect())
    }

    /// The value at `at` of the rows `times`, `values`, which are of one length and not empty.
    fn sample(times: &[f64], values: &[f64], at: f64) -> f64 {
        let above = times.partition_point(|time| *time <= at);
        if above == 0 {
            return values[0];
        }
        let below = above - 1;
        if above == times.len() {
            return values[below];
        }
        values[below] + (values[above] - values[below]) * (at - times[below]) / (times[above] - times[below])
    }

    /// Row 0 and the harmonics of `samples`, which hold `cycles` periods of the fundamental, not yet normalized.
    fn rows(samples: &[f64], request: &FourierRequest, cycles: usize) -> Vec<Harmonic> {
        let count = samples.len() as f64;
        let mean = samples.iter().sum::<f64>() / count;
        let mut rows = vec![Harmonic { index: 0, frequency: 0.0, magnitude: mean, phase: 0.0, normalized_magnitude: 0.0, normalized_phase: 0.0 }];
        for index in 1..=request.harmonics {
            let (sine, cosine) = Fourier::component(samples, index as usize * cycles);
            rows.push(Harmonic {
                index,
                frequency: f64::from(index) * request.fundamental,
                magnitude: sine.hypot(cosine),
                phase: cosine.atan2(sine).to_degrees(),
                normalized_magnitude: f64::NAN,
                normalized_phase: f64::NAN,
            });
        }
        rows
    }

    /// The table of `rows`, normalized by the fundamental when `samples` have one above the rounding floor.
    fn measured(signal: &str, mut rows: Vec<Harmonic>, samples: &[f64]) -> FourierTable {
        let peak = samples.iter().fold(0.0_f64, |peak, value| peak.max(value.abs()));
        let (fundamental, reference) = rows.get(1).map_or((0.0, 0.0), |row| (row.magnitude, row.phase));
        let absent = peak == 0.0 || fundamental <= Fourier::ROUNDING_FLOOR * peak;
        if !absent {
            for row in rows.iter_mut().skip(1) {
                row.normalized_magnitude = row.magnitude / fundamental;
                row.normalized_phase = Fourier::wrapped(row.phase - reference);
            }
        }
        // with no row above the fundamental nothing was measured: `NaN`, as `hd2` is, not the 0 of an empty sum
        let thd = if absent || rows.len() < 3 { f64::NAN } else { 100.0 * rows.iter().skip(2).map(|row| row.normalized_magnitude * row.normalized_magnitude).sum::<f64>().sqrt() };
        let percent = |index: usize| rows.get(index).map_or(f64::NAN, |row| 100.0 * row.normalized_magnitude);
        let (hd2, hd3) = (percent(2), percent(3));
        FourierTable { signal: signal.to_string(), harmonics: rows, thd, hd2, hd3, beside_component: None }
    }

    /// The angle `degrees` in `(-180, 180]`.
    fn wrapped(degrees: f64) -> f64 {
        // a difference of two angles of `(-180, 180]` is under one turn from the range
        if degrees > 180.0 {
            degrees - 360.0
        } else if degrees <= -180.0 {
            degrees + 360.0
        } else {
            degrees
        }
    }
}
