//! The two comparisons of design §6.1 and §6.5 that are not a point against a point. The harmonics of a transient: both
//! sides are measured by the same Fourier sum (ngspice's `fourier` command of the oracle, the same sum over the twin's
//! waveform here), over the same window, and compared harmonic by harmonic. A random source: the mean, the variance and
//! the spectrum of the two waveforms, never their samples, since two generators give two sequences.

use crate::contract::{Coordinate, Point, ToleranceContract};
use crate::waveform::Waveform;

/// The magnitudes of the harmonics of one waveform: index 0 is the DC component, index `k` the `k`th harmonic. A table
/// ngspice printed also holds their phases and its total harmonic distortion.
#[derive(Clone, Debug, PartialEq)]
pub struct HarmonicTable {
    magnitudes: Vec<f64>,
    phases: Vec<f64>,
    distortion: Option<f64>,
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
        Ok(HarmonicTable { magnitudes: Self::sums(&samples?, count), phases: Vec::new(), distortion: None })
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
        let mut lines = lines.peekable();
        let mut distortion = None;
        while let Some(line) = lines.next_if(|line| !line.starts_with("-----")) {
            if let Some((_, after)) = line.split_once("THD:") {
                distortion = after.split_whitespace().next().and_then(|text| text.parse().ok());
            }
        }
        // the columns of a row: harmonic, frequency, magnitude, phase, normalized magnitude and phase
        let mut magnitudes = Vec::new();
        let mut phases = Vec::new();
        for line in lines.skip(1).take_while(|line| !line.trim().is_empty()) {
            let mut cells = line.split_whitespace().skip(2).map(str::parse::<f64>);
            let (Some(Ok(magnitude)), Some(Ok(phase))) = (cells.next(), cells.next()) else {
                return Err(format!("the table of `{vector}` holds a row without a magnitude and a phase: {line:?}"));
            };
            magnitudes.push(magnitude);
            phases.push(phase);
        }
        if magnitudes.is_empty() {
            return Err(format!("the table of `{vector}` holds no row"));
        }
        Ok(HarmonicTable { magnitudes, phases, distortion })
    }

    /// The magnitude of the `harmonic`th entry (0 is the DC component).
    pub fn magnitude(&self, harmonic: usize) -> Option<f64> {
        self.magnitudes.get(harmonic).copied()
    }

    /// The phase of the `harmonic`th entry in degrees, of a table ngspice printed; none of a measured one.
    pub fn phase(&self, harmonic: usize) -> Option<f64> {
        self.phases.get(harmonic).copied()
    }

    /// The total harmonic distortion ngspice printed, in percent; none of a measured table.
    pub fn distortion(&self) -> Option<f64> {
        self.distortion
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

/// The statistics of a random source over one run: its mean, its variance and the power in octave bands of its spectrum,
/// the periodogram taken through a Hann window after the mean is removed (a steep spectrum leaks through a rectangular one
/// into every bin, which biases the bands and ties their bins together).
#[derive(Clone, Debug, PartialEq)]
pub struct RandomStatistics {
    mean: f64,
    variance: f64,
    bands: Vec<f64>,
    band_squares: Vec<f64>,
    count: usize,
    length: usize,
    tail_weight: f64,
}

impl RandomStatistics {
    /// Octave bands of the spectrum, from the lowest bin up: band 0 is the bins 1 to `length / 64`, band `b > 0` the bins
    /// over `length / 2^(7 - b)` up to `length / 2^(6 - b)`.
    pub const BANDS: usize = 6;

    /// The variance of a band of the Hann periodogram over the sum of the squares of its bins' expectations. Through a Hann
    /// window the transform at bin `k` is `X_k / 2 - (X_(k-1) + X_(k+1)) / 4` of the rectangular ones, so for a spectrum that
    /// is locally flat neighbouring bins correlate by `-2/3` and bins two apart by `1/6`; the variance of a sum of bins is
    /// the sum of the squared correlations times the products of the expectations, at most `(1 + 2 (2/3)^2 + 2 (1/6)^2)`
    /// times the sum of the squared expectations (Cauchy-Schwarz): `35 / 18`. So the standard error of a band is
    /// `sqrt(35/18 sum E_k^2)`, which is `sum E_k / sqrt(m)` times `sqrt(35/18)` only where its `m` bins carry equal power.
    pub const HANN_CORRELATION: f64 = 35.0 / 18.0;

    /// The statistics of `samples`, taken at equal steps; at least `2^BANDS` samples are needed for the bands.
    pub fn of(samples: &[f64]) -> Result<RandomStatistics, String> {
        let length = 1usize << (usize::BITS - 1 - samples.len().max(1).leading_zeros());
        if length < (1 << Self::BANDS) {
            return Err(format!("{} samples are too few for a spectrum of {} octave bands", samples.len(), Self::BANDS));
        }
        let count = samples.len() as f64;
        let mean = samples.iter().sum::<f64>() / count;
        let variance = samples.iter().map(|value| (value - mean) * (value - mean)).sum::<f64>() / count;
        let head_mean = samples[..length].iter().sum::<f64>() / length as f64;
        let windowed: Vec<f64> = samples[..length].iter().enumerate().map(|(index, value)| (value - head_mean) * Self::hann(index, length)).collect();
        let fourth = samples.iter().map(|value| (value - mean).powi(4)).sum::<f64>() / count;
        let tail_weight = (fourth / (variance * variance) - 1.0).max(2.0);
        let window_power: f64 = (0..length).map(|index| Self::hann(index, length).powi(2)).sum();
        let bins: Vec<f64> = Self::periodogram(&windowed).into_iter().map(|power| power / window_power).collect();
        let (bands, band_squares) = (Self::band_sums(&bins, 1), Self::band_sums(&bins, 2));
        Ok(RandomStatistics { mean, variance, bands, band_squares, count: samples.len(), length, tail_weight })
    }

    /// The periodic Hann window at `index` of `length`: `(1 - cos(2 pi index / length)) / 2`.
    fn hann(index: usize, length: usize) -> f64 {
        0.5 - 0.5 * (2.0 * std::f64::consts::PI * index as f64 / length as f64).cos()
    }

    /// The sum over each octave band of `bins` (bins 1 to half the length, index 0 being bin 1) raised to `power`.
    fn band_sums(bins: &[f64], power: i32) -> Vec<f64> {
        let half = bins.len();
        (0..Self::BANDS)
            .map(|band| {
                let upper = half >> (Self::BANDS - 1 - band);
                let lower = if band == 0 { 0 } else { upper / 2 };
                bins[lower..upper].iter().map(|value| value.powi(power)).sum::<f64>()
            })
            .collect()
    }

    /// The standard error of band `band` of this run, from its own bins: `sqrt(HANN_CORRELATION sum E_k^2)`, the sum of
    /// `E_k^2` estimated as half the sum of the squared bins (a bin of a Gaussian process is exponential, `E[P^2] = 2 E[P]^2`).
    fn band_error(&self, band: usize) -> f64 {
        (Self::HANN_CORRELATION * self.band_squares[band] / 2.0).sqrt()
    }

    /// The squared magnitude of the transform of `samples` (a power-of-two count) at bins 1 to half the count, by an in-place
    /// radix-2 transform.
    fn periodogram(samples: &[f64]) -> Vec<f64> {
        let length = samples.len();
        let mut real = samples.to_vec();
        let mut imaginary = vec![0.0; length];
        Self::reverse_bits(&mut real, &mut imaginary);
        let mut span = 2;
        while span <= length {
            Self::butterflies(&mut real, &mut imaginary, span);
            span *= 2;
        }
        (1..=length / 2).map(|bin| real[bin % length] * real[bin % length] + imaginary[bin % length] * imaginary[bin % length]).collect()
    }

    /// Puts the two arrays in bit-reversed index order.
    fn reverse_bits(real: &mut [f64], imaginary: &mut [f64]) {
        let length = real.len();
        let mut target = 0;
        for index in 1..length {
            let mut bit = length >> 1;
            while target & bit != 0 {
                target ^= bit;
                bit >>= 1;
            }
            target |= bit;
            if index < target {
                real.swap(index, target);
                imaginary.swap(index, target);
            }
        }
    }

    /// One stage of the transform: butterflies over blocks of `span` points.
    fn butterflies(real: &mut [f64], imaginary: &mut [f64], span: usize) {
        let half = span / 2;
        let step = -2.0 * std::f64::consts::PI / span as f64;
        for start in (0..real.len()).step_by(span) {
            for offset in 0..half {
                let (sine, cosine) = (step * offset as f64).sin_cos();
                let (upper, lower) = (start + offset, start + offset + half);
                let product_real = real[lower] * cosine - imaginary[lower] * sine;
                let product_imaginary = real[lower] * sine + imaginary[lower] * cosine;
                real[lower] = real[upper] - product_real;
                imaginary[lower] = imaginary[upper] - product_imaginary;
                real[upper] += product_real;
                imaginary[upper] += product_imaginary;
            }
        }
    }

    /// Holds each band of `actual` to `self` as two runs of one correlated process: the mean and the variance of such a process
    /// have no error of independent samples, the bands do. Each band may differ by `STATISTICAL_STANDARD_ERRORS` standard
    /// errors of the difference, each run's error from its own bins (`band_error`). The number compared.
    pub fn assert_spectrum_consistent(&self, actual: &RandomStatistics, fixture: &str) -> usize {
        for band in 0..self.bands.len() {
            let error = self.band_error(band).hypot(actual.band_error(band));
            Self::hold_band(band, self.bands[band], actual.bands[band], error, fixture);
        }
        self.bands.len()
    }

    /// Holds the mean and each band of `actual` to `self` as two runs of one correlated process. The mean of `N` samples of
    /// a stationary process has the variance `S(0) / N` for `N` far over its correlation time, `S(0)` its density per sample
    /// at zero frequency, which each run estimates as the mean bin of its band 0 (a density flat under the band's top, as a
    /// telegraph's is under its corner); the mean may differ by `STATISTICAL_STANDARD_ERRORS` standard errors of the
    /// difference. The number compared.
    pub fn assert_correlated_consistent(&self, actual: &RandomStatistics, fixture: &str) -> usize {
        let error = (self.zero_density() / self.count as f64 + actual.zero_density() / actual.count as f64).sqrt();
        let bound = ToleranceContract::STATISTICAL_STANDARD_ERRORS * error;
        assert!((self.mean - actual.mean).abs() <= bound, "parity failure: {fixture} / mean: {} against {}, difference over {bound} (correlated)", self.mean, actual.mean);
        1 + self.assert_spectrum_consistent(actual, fixture)
    }

    /// The density per sample at zero frequency, estimated as the mean bin of band 0 (bins 1 to `length / 64`).
    fn zero_density(&self) -> f64 {
        self.bands[0] / (self.length >> Self::BANDS) as f64
    }

    /// Holds one band within `STATISTICAL_STANDARD_ERRORS` times `error`, the standard error of the difference.
    fn hold_band(band: usize, wanted: f64, got: f64, error: f64, fixture: &str) {
        let bound = ToleranceContract::STATISTICAL_STANDARD_ERRORS * error;
        assert!((wanted - got).abs() <= bound, "parity failure: {fixture} / spectrum band {band}: {wanted} against {got}, difference over {bound}");
    }

    /// What the Hann periodogram of a run of `length` samples of Kasdin's closed form `amplitude^2 / |2 sin(w/2)|^exponent`
    /// expects at bins 1 to `length / 2`: `2/3 S_k + 1/6 (S_(k-1) + S_(k+1))` of the density `S_k` at the bins' angles, the
    /// window's kernel over a locally smooth density; bin 0 is removed with the mean, and `S` is even about `length / 2`.
    pub fn closed_form_bins(amplitude: f64, exponent: f64, length: usize) -> Vec<f64> {
        let half = length / 2;
        let density = |bin: usize| match bin {
            0 => 0.0,
            _ if bin > half => amplitude * amplitude * (2.0 * (std::f64::consts::PI * (length - bin) as f64 / length as f64).sin()).powf(-exponent),
            _ => amplitude * amplitude * (2.0 * (std::f64::consts::PI * bin as f64 / length as f64).sin()).powf(-exponent),
        };
        (1..=half).map(|bin| 2.0 / 3.0 * density(bin) + (density(bin - 1) + density(bin + 1)) / 6.0).collect()
    }

    /// Holds every band of `self` to the closed form of a 1/f noise of `amplitude` and `exponent` within
    /// `STATISTICAL_STANDARD_ERRORS` standard errors of the band, `sqrt(HANN_CORRELATION sum E_k^2)` of the bins' expectations:
    /// under a steep density a few low bins carry a band, and the error is theirs. The number compared.
    pub fn assert_closed_form(&self, amplitude: f64, exponent: f64, fixture: &str) -> usize {
        let expected = Self::closed_form_bins(amplitude, exponent, self.length);
        let (wanted, squares) = (Self::band_sums(&expected, 1), Self::band_sums(&expected, 2));
        for band in 0..self.bands.len() {
            Self::hold_band(band, wanted[band], self.bands[band], (Self::HANN_CORRELATION * squares[band]).sqrt(), fixture);
        }
        self.bands.len()
    }

    /// Holds the mean, the variance and each band of `actual` to `self` as two runs of one distribution: each may differ by
    /// `ToleranceContract::STATISTICAL_STANDARD_ERRORS` standard errors of the difference, the errors the estimators have at the
    /// length of the runs (a band's from its own bins, `band_error`). The number compared.
    pub fn assert_consistent(&self, actual: &RandomStatistics, fixture: &str) -> usize {
        let count = self.count.min(actual.count) as f64;
        let held = |name: &str, wanted: f64, got: f64, error: f64| {
            let bound = ToleranceContract::STATISTICAL_STANDARD_ERRORS * error;
            assert!((wanted - got).abs() <= bound, "parity failure: {fixture} / {name}: {wanted} against {got}, difference over {bound}");
        };
        held("mean", self.mean, actual.mean, (self.variance.max(actual.variance) * 2.0 / count).sqrt());
        held("variance", self.variance, actual.variance, self.variance.max(actual.variance) * (2.0 * self.tail_weight.max(actual.tail_weight) / count).sqrt());
        2 + self.assert_spectrum_consistent(actual, fixture)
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
        assert_eq!((table.phase(1), table.phase(2), table.distortion()), (Some(-90.0), Some(10.0), Some(1.0)));
        assert!(HarmonicTable::printed(text, "v(in)").is_err());
    }

    #[test]
    fn the_transform_of_a_sine_peaks_at_its_frequency() {
        let samples: Vec<f64> = (0..256).map(|index| (2.0 * std::f64::consts::PI * 8.0 * index as f64 / 256.0).sin()).collect();
        let powers = RandomStatistics::periodogram(&samples);
        let peak = powers.iter().enumerate().max_by(|left, right| left.1.total_cmp(right.1)).map(|(index, _)| index + 1);
        assert_eq!(peak, Some(8));
        assert!((powers[7] - 128.0 * 128.0).abs() < 1e-6, "{}", powers[7]);
    }

    #[test]
    fn the_bands_of_the_closed_form_count_every_bin_of_their_band() {
        let white = RandomStatistics::band_sums(&RandomStatistics::closed_form_bins(1.0, 0.0, 1 << 15), 1);
        assert_eq!(white, vec![511.0 + 5.0 / 6.0, 512.0, 1024.0, 2048.0, 4096.0, 8192.0], "band 0 is the bins 1 to 512, bin 1 without its neighbour at 0");
    }

    #[test]
    fn a_steep_band_has_the_error_of_its_few_strong_bins() {
        let relative = |exponent: f64| {
            let bins = RandomStatistics::closed_form_bins(1.0, exponent, 1 << 15);
            let (sums, squares) = (RandomStatistics::band_sums(&bins, 1), RandomStatistics::band_sums(&bins, 2));
            (RandomStatistics::HANN_CORRELATION * squares[0]).sqrt() / sums[0]
        };
        assert!((relative(0.0) - (RandomStatistics::HANN_CORRELATION / 512.0).sqrt()).abs() < 1e-3, "a flat band: sqrt(35/18 / 512)");
        assert!(relative(1.5) > 0.4, "at exponent 1.5 the first bins carry band 0: {}", relative(1.5));
    }

    #[test]
    fn too_few_samples_for_the_frequency_bands_are_refused() {
        assert!(RandomStatistics::of(&TestSignals::sequence(32, 1.0)).expect_err("few").contains("too few"));
    }
}
