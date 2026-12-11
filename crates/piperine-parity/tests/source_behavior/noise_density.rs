//! The `psd` of a `noise` is an expression like any (spec-closure SM-01, Part IV §14.8.1): a call of a `fn`, a
//! `let` that calls one, an `Option` bound by `if let` and `multiplicity()` give the density the same expression
//! gives written inline. Each bench is written in `tests/structure/noise_density.msl`: a current noise source of
//! `3e-18` A^2/Hz into a 1 kohm load, so the output density is `r * sqrt(3e-18)` at every frequency.
#![cfg(unix)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, Record, RecordSink, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;

/// A sink that keeps nothing: these tests read the report.
struct Ignore;

impl RecordSink for Ignore {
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
        let project = ApiProject::file(&Self::path())?;
        let overrides = RequestOverrides { top: Some(top.into()), analysis: Some("noise".into()), output: Some("o".into()), from: Some(1e3), to: Some(1e6), per_decade: Some(1), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(Rc::new(RefCell::new(Ignore)))?;
        Ok(session.noise_report().expect("a report").output.clone())
    }

    /// Asserts the density of `top` is the closed form `1 kohm * sqrt(3e-18)` at every frequency.
    fn assert_matches_the_inline_density(top: &str) {
        let wanted = 1e3 * (3e-18_f64).sqrt();
        let got = Self::density(top).unwrap_or_else(|failure| panic!("{top}: {failure}"));
        assert_eq!(got.len(), Self::POINTS, "{top}");
        for (index, density) in got.iter().enumerate() {
            assert!((density - wanted).abs() <= 1e-9 * wanted, "{top} at point {index}: {density:e}, inline {wanted:e}");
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
    // SM-01 AC 1: a `let` that calls a `fn`, an `Option` bound by `if let` and `multiplicity()` in the `psd` of a
    // `noise` each give the density the inline expression gives.
    for top in ["LetBench", "OptionBench", "MultiplicityBench"] {
        DensityBenches::assert_matches_the_inline_density(top);
    }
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
