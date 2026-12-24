//! The `psd` of a `noise` is an expression like any (Part IV §14.8.1): a call of a `fn`, a
//! `let` that calls one, an `Option` bound by `if let` and `multiplicity()` give the density the same expression
//! gives written inline. Each bench is written in `tests/structure/noise_density.msl`: a current noise source of
//! `3e-18` A^2/Hz into a 1 kohm load, so the output density is `r * sqrt(3e-18)` at every frequency.
#![cfg(unix)]

use std::path::{Path, PathBuf};

use piperine_api::{Project, Failure, Record, RunSink, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};

/// A sink that keeps nothing: these tests read the report.
struct Ignore;

impl RunSink for Ignore {
    fn record(&mut self, _: &Record) {}
}

/// The benches of `tests/structure/noise_density.msl` and the noise run the tests make of them.
struct DensityBenches;

impl DensityBenches {
    /// The four frequencies of every run, one per decade.
    const POINTS: usize = 4;

    fn path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/structure/noise_density.msl")
    }

    /// The output density at each sweep frequency of the noise run of `top`, or the failure.
    fn density(top: &str) -> Result<Vec<f64>, Failure> {
        Self::density_at_multiplicity(top, None)
    }

    /// The output density at each sweep frequency of the noise run of `top`, with the session parameter `multiplicity` set to `multiplicity`
    /// when it is given.
    fn density_at_multiplicity(top: &str, multiplicity: Option<f64>) -> Result<Vec<f64>, Failure> {
        let project = Project::file(&Self::path())?;
        let overrides = RequestOverrides { top: Some(top.into()), analysis: Some("noise".into()), output: Some("o".into()), from: Some(1e3), to: Some(1e6), per_decade: Some(1), simparam: multiplicity.map(|m| vec![("multiplicity".to_string(), m)]).unwrap_or_default(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)?;
        Ok(session.outcome().noise.as_ref().expect("a report").output.clone())
    }

    /// Asserts the density of `top` is the closed form `1 kohm * sqrt(3e-18 * m)` at every frequency, `m` the multiplicity the run sets (1 when
    /// it sets none).
    fn assert_matches_the_inline_density(top: &str) {
        Self::assert_density_at_multiplicity(top, None, 1.0);
    }

    /// Asserts the density of `top` run with `multiplicity` is the closed form for `scale` times `3e-18` at every frequency.
    fn assert_density_at_multiplicity(top: &str, multiplicity: Option<f64>, scale: f64) {
        let wanted = 1e3 * (3e-18_f64 * scale).sqrt();
        let got = Self::density_at_multiplicity(top, multiplicity).unwrap_or_else(|failure| panic!("{top}: {failure}"));
        assert_eq!(got.len(), Self::POINTS, "{top}");
        for (index, density) in got.iter().enumerate() {
            ToleranceContract::NOISE_CLOSED_FORM.assert(&Point::new(top, "output density", Coordinate::Frequency(1e3 * 10f64.powi(index as i32))), wanted, *density);
        }
    }
}

#[test]
fn a_density_that_calls_a_fn_equals_the_inline_density() {
    // SM-01 AC 1: `noise(scaled(3.0), "hiss")` with `scaled` a `fn` that binds a local gives the density of
    // `noise(3.0 * 1e-18, "hiss")`.
    DensityBenches::assert_matches_the_inline_density("InlineBench");
    DensityBenches::assert_matches_the_inline_density("CallBench");
}

#[test]
fn sm01_ac1_psd_noise_calls_fn_reads_let_calls() {
    // SM-01 AC 1: a call of a `fn`, a `let` that calls a `fn`, an `Option` bound by `if let` and `multiplicity()` in the `psd` of a
    // `noise` each give the density the inline expression gives.
    for top in ["CallBench", "LetBench", "OptionBench", "MultiplicityBench"] {
        DensityBenches::assert_matches_the_inline_density(top);
    }
}

#[test]
fn a_density_that_reads_the_multiplicity_scales_with_it() {
    // SM-01 AC 1: `multiplicity()` in the `psd` is read, not dropped: at m = 2 the density is that of `2 * 3e-18`, at m = 4 of `4 * 3e-18`
    DensityBenches::assert_density_at_multiplicity("MultiplicityBench", Some(2.0), 2.0);
    DensityBenches::assert_density_at_multiplicity("MultiplicityBench", Some(4.0), 4.0);
}

#[test]
fn sm01_ac2_compile_design_ac_1_without_rustc_error() {
    // SM-01 AC 2: every design of AC 1 compiles with no `rustc` error and no `P0001`: a failure of the run would
    // name either.
    for top in ["CallBench", "LetBench", "OptionBench", "MultiplicityBench"] {
        if let Err(failure) = DensityBenches::density(top) {
            let message = failure.to_string();
            assert!(!message.contains("rustc") && !message.contains("P0001"), "{top}: {message}");
            panic!("{top}: the run failed: {message}");
        }
    }
}

#[test]
fn each_copy_of_a_noise_in_an_unrolled_for_is_a_source_of_its_own() {
    // §11 rule 12 and §14.8.2: a `noise` in a `for` with a constant trip count is one instance per copy, and correlation is instance
    // identity, so the copies add in power: two copies of `3e-18` give `6e-18` (one source read twice would give `12e-18`), three give
    // `9e-18`, two under an `if` that holds `6e-18`, and densities `1e-18` and `2e-18` read through the loop variable `3e-18`
    DensityBenches::assert_density_at_multiplicity("LoopBench", None, 2.0);
    DensityBenches::assert_density_at_multiplicity("ThreeCopyBench", None, 3.0);
    DensityBenches::assert_density_at_multiplicity("GuardedLoopBench", None, 2.0);
    DensityBenches::assert_density_at_multiplicity("LoopVariableBench", None, 1.0);
}

#[test]
fn a_contribution_beside_an_assignment_is_no_code_of_a_density() {
    // ABI §6.6 rule 4: `terms` alone writes the contributions. The densities and the operating-point variable `k` read a local assigned under
    // an `if` that also contributes noise: their functions hold the assignment and not the contributions, whose inputs they do not read,
    // so the design compiles, and the three sources of `1e-18` add to `3e-18`
    DensityBenches::assert_matches_the_inline_density("AssignedBench");
}
