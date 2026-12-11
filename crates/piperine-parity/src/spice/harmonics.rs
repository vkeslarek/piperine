//! The two comparisons of design §6.1 and §6.5 that are not a point against a point. The harmonics of a transient: both
//! sides are measured by the same Fourier sum (ngspice's `fourier` command of the oracle, the same sum over the twin's
//! waveform here), over the same window, and compared harmonic by harmonic. A random source: the mean, the variance and
//! the spectrum of the two waveforms, never their samples, since two generators give two sequences.

use crate::contract::{Coordinate, Point, ToleranceContract};
use crate::waveform::Waveform;

/// The magnitudes of the harmonics of one waveform: index 0 is the DC component, index `k` the `k`th harmonic.
#[derive(Clone, Debug, PartialEq)]
pub struct HarmonicTable {
    magnitudes: Vec<f64>,
}

impl HarmonicTable {
    /// Points of the grid per period: ngspice's `fourgridsize` default.
    pub const GRID: usize = 200;

    /// The table of `waveform` over its last period of `fundamental` hertz, `count` entries (DC included), by the sum of
    /// ngspice's `CKTfour`: a grid of [`GRID`](Self::GRID) points over the last period, the waveform read linearly between its steps.
    pub fn measure(waveform: &Waveform, fundamental: f64, count: usize) -> Result<HarmonicTable, String> {
        let (first, last) = waveform.span();
        let period = 1.0 / fundamental;
        if last - first < period {
            return Err(format!("the waveform spans {:e} s, shorter than one period of {fundamental:e} Hz", last - first));
        }
        let start = last - period;
        let samples: Result<Vec<f64>, String> = (0..Self::GRID).map(|index| waveform.at(start + period * index as f64 / Self::GRID as f64).ok_or_else(|| "the waveform has no value inside its own span".to_string())).collect();
        Ok(HarmonicTable { magnitudes: Self::sums(&samples?, count) })
    }

    /// The magnitudes `CKTfour` computes from `samples` taken over one period.
    fn sums(samples: &[f64], count: usize) -> Vec<f64> {
        let length = samples.len() as f64;
        (0..count)
            .map(|harmonic| {
                let (sine, cosine) = samples.iter().enumerate().fold((0.0, 0.0), |(sine, cosine), (index, value)| {
                    let angle = harmonic as f64 * 2.0 * std::f64::consts::PI * index as f64 / length;
                    (sine + value * angle.sin(), cosine + value * angle.cos())
                });
                if harmonic == 0 { cosine / length } else { (sine * 2.0 / length).hypot(cosine * 2.0 / length) }
            })
            .collect()
    }

    /// The table ngspice printed for the vector `vector` in `stdout`: the rows after `Fourier analysis for <vector>:`.
    pub fn printed(stdout: &str, vector: &str) -> Result<HarmonicTable, String> {
        let heading = format!("Fourier analysis for {vector}:");
        let mut lines = stdout.lines().skip_while(|line| !line.trim().eq_ignore_ascii_case(&heading));
        lines.next().ok_or_else(|| format!("ngspice printed no `{heading}`"))?;
        let rows: Vec<f64> = lines.skip_while(|line| !line.starts_with("-----")).skip(1).take_while(|line| !line.trim().is_empty()).filter_map(|line| line.split_whitespace().nth(2).and_then(|text| text.parse().ok())).collect();
        if rows.is_empty() {
            return Err(format!("the table of `{vector}` holds no row"));
        }
        Ok(HarmonicTable { magnitudes: rows })
    }

    /// The magnitude of the `harmonic`th entry (0 is the DC component).
    pub fn magnitude(&self, harmonic: usize) -> Option<f64> {
        self.magnitudes.get(harmonic).copied()
    }

    /// How many entries the table holds.
    pub fn len(&self) -> usize {
        self.magnitudes.len()
    }

    /// Whether the table holds no entry.
    pub fn is_empty(&self) -> bool {
        self.magnitudes.is_empty()
    }

    /// Holds each of the first `count` harmonics (1 to `count`) of `actual` to `self` under `contract`; the number compared.
    pub fn assert_against(&self, actual: &HarmonicTable, count: usize, contract: ToleranceContract, fixture: &str, version: &str) -> usize {
        for harmonic in 1..=count {
            let (wanted, got) = (self.magnitude(harmonic).expect("the oracle's table holds the harmonic"), actual.magnitude(harmonic).expect("the twin's table holds the harmonic"));
            let name = format!("harmonic {harmonic}");
            contract.assert(&Point::new(fixture, &name, Coordinate::OperatingPoint).with_ngspice(version), wanted, got);
        }
        count
    }
}

/// The statistics of a random source over one run: its mean, its variance and the power in octave bands of its spectrum.
#[derive(Clone, Debug, PartialEq)]
pub struct RandomStatistics {
    mean: f64,
    variance: f64,
    bands: Vec<f64>,
}

impl RandomStatistics {
    /// Octave bands of the spectrum, from the lowest bin up.
    pub const BANDS: usize = 6;

    /// The statistics of `samples`, taken at equal steps; at least `2^BANDS` samples are needed for the bands.
    pub fn of(samples: &[f64]) -> Result<RandomStatistics, String> {
        let length = 1usize << (usize::BITS - 1 - samples.len().max(1).leading_zeros());
        if length < (1 << Self::BANDS) {
            return Err(format!("{} samples are too few for a spectrum of {} octave bands", samples.len(), Self::BANDS));
        }
        let count = samples.len() as f64;
        let mean = samples.iter().sum::<f64>() / count;
        let variance = samples.iter().map(|value| (value - mean) * (value - mean)).sum::<f64>() / count;
        let centred: Vec<f64> = samples[..length].iter().map(|value| value - mean).collect();
        Ok(RandomStatistics { mean, variance, bands: Self::band_powers(&centred) })
    }

    /// The power of the one-sided periodogram of `samples` (a power-of-two count) in octave bands ending at Nyquist.
    fn band_powers(samples: &[f64]) -> Vec<f64> {
        let length = samples.len();
        let powers: Vec<f64> = (1..=length / 2).map(|bin| Self::bin_power(samples, bin)).collect();
        (0..Self::BANDS)
            .map(|band| {
                let upper = length / 2 >> (Self::BANDS - 1 - band);
                let lower = if band == 0 { 0 } else { upper / 2 };
                powers[lower..upper].iter().sum::<f64>() / length as f64
            })
            .collect()
    }

    /// The squared magnitude of the transform of `samples` at `bin`.
    fn bin_power(samples: &[f64], bin: usize) -> f64 {
        let length = samples.len() as f64;
        let (real, imaginary) = samples.iter().enumerate().fold((0.0, 0.0), |(real, imaginary), (index, value)| {
            let angle = 2.0 * std::f64::consts::PI * (bin * index) as f64 / length;
            (real + value * angle.cos(), imaginary - value * angle.sin())
        });
        real * real + imaginary * imaginary
    }

    /// Holds the mean, the variance and each band of `actual` to `self` under `contract`; the number compared.
    pub fn assert_against(&self, actual: &RandomStatistics, contract: ToleranceContract, fixture: &str, version: &str) -> usize {
        let held = |name: &str, wanted: f64, got: f64| contract.assert(&Point::new(fixture, name, Coordinate::OperatingPoint).with_ngspice(version), wanted, got);
        held("mean", self.mean, actual.mean);
        held("variance", self.variance, actual.variance);
        for (band, (wanted, got)) in self.bands.iter().zip(&actual.bands).enumerate() {
            held(&format!("spectrum band {band}"), *wanted, *got);
        }
        2 + self.bands.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The waveforms and sample sequences the tests of this file measure.
    struct TestSignals;

    impl TestSignals {
    /// A waveform of a sine of `amplitude` at `frequency` hertz, clipped at `clip`, over `periods` periods in `steps` steps.
    pub fn clipped_sine(amplitude: f64, clip: f64, frequency: f64, periods: usize, steps: usize) -> Waveform {
        let times: Vec<f64> = (0..=steps * periods).map(|index| index as f64 / (frequency * steps as f64)).collect();
        let values = times.iter().map(|time| (amplitude * (2.0 * std::f64::consts::PI * frequency * time).sin()).clamp(-clip, clip)).collect();
        Waveform::new(times, values)
    }

    /// A deterministic sequence of `count` values spread over [-1, 1) by a linear congruence.
    pub fn sequence(count: usize, scale: f64) -> Vec<f64> {
        let mut state: u64 = 12345;
        (0..count)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) * scale
            })
            .collect()
    }
    }

    #[test]
    fn the_harmonics_of_a_pure_sine_are_its_fundamental_alone() {
        let table = HarmonicTable::measure(&TestSignals::clipped_sine(2.0, 10.0, 1e3, 3, 400), 1e3, 6).expect("a table");
        assert!((table.magnitude(1).expect("fundamental") - 2.0).abs() < 1e-3);
        assert!((2..6).all(|harmonic| table.magnitude(harmonic).expect("harmonic") < 1e-3));
    }

    #[test]
    fn a_clipped_sine_has_odd_harmonics_and_the_same_measure_on_both_sides_agrees() {
        let table = HarmonicTable::measure(&TestSignals::clipped_sine(2.0, 1.0, 1e3, 3, 400), 1e3, 6).expect("a table");
        assert!(table.magnitude(3).expect("third") > 0.05 && table.magnitude(2).expect("second") < 1e-3);
        assert_eq!(table.assert_against(&table, 5, ToleranceContract::AC_MAGNITUDE, "clip", "ngspice-47"), 5);
    }

    #[test]
    fn a_waveform_shorter_than_a_period_is_refused() {
        let short = TestSignals::clipped_sine(1.0, 1.0, 1e3, 1, 100);
        assert!(HarmonicTable::measure(&short, 1e2, 3).expect_err("short").contains("shorter than one period"));
    }

    #[test]
    fn the_table_ngspice_prints_is_read_by_its_vector_name() {
        let text = "Fourier analysis for v(out):\n  No. Harmonics: 3, THD: 1 %, Gridsize: 200, Interpolation Degree: 1, No. Periods: 1\n\nHarmonic Frequency Magnitude Phase Norm. Mag Norm. Phase\n-------- --------- --------- ----- --------- -----------\n 0    0 1.5 0 0 0\n 1    1000 2.5 -90 1 0\n 2    2000 0.25 10 0.1 100\n\n";
        let table = HarmonicTable::printed(text, "v(out)").expect("a table");
        assert_eq!((table.len(), table.magnitude(1), table.magnitude(2)), (3, Some(2.5), Some(0.25)));
        assert!(HarmonicTable::printed(text, "v(in)").is_err());
    }

    #[test]
    fn two_sequences_of_equal_statistics_pass_and_one_of_twice_the_variance_fails() {
        let samples = TestSignals::sequence(4096, 1.0);
        let mut reordered = samples.clone();
        reordered.reverse();
        let wanted = RandomStatistics::of(&samples).expect("statistics");
        let same = RandomStatistics::of(&reordered).expect("statistics");
        assert_eq!(wanted.assert_against(&wanted, ToleranceContract::NOISE, "equal", "ngspice-47"), 2 + RandomStatistics::BANDS);
        // a reversed sequence is another sequence with the mean, the variance and the power spectrum of the first
        assert_eq!(wanted.assert_against(&same, ToleranceContract::NOISE, "reversed", "ngspice-47"), 2 + RandomStatistics::BANDS);
        let louder = RandomStatistics::of(&TestSignals::sequence(4096, 2f64.sqrt())).expect("statistics");
        let failed = std::panic::catch_unwind(|| wanted.assert_against(&louder, ToleranceContract::NOISE, "louder", "ngspice-47"));
        assert!(failed.is_err(), "twice the variance fails under the contract");
    }

    #[test]
    fn too_few_samples_for_the_frequency_bands_are_refused() {
        assert!(RandomStatistics::of(&TestSignals::sequence(32, 1.0)).expect_err("few").contains("too few"));
    }
}
