//! The noise request: the keys of `analysis = "noise"`, their faults
//! (`P0010`) and the flags that win over them. The run itself is covered by the targets that
//! follow in this file's later sections.

use piperine_api::request::{RequestAnalysis, RequestOverrides, RunSpec};

/// A manifest with the one run `[run.n]`, a noise run.
struct NoiseManifest;

impl NoiseManifest {
    /// The run `[run.n]` of a manifest holding `keys`, or the faults of reading it.
    fn spec(keys: &str) -> Result<RunSpec, String> {
        let text = format!("[run.n]\nbench = \"b.msl\"\nanalysis = \"noise\"\n{keys}");
        let runs = RunSpec::read(&text, std::path::Path::new("Piperine.toml")).map_err(|failures| failures.iter().map(|failure| format!("{failure:?}")).collect::<Vec<_>>().join("\n"))?;
        Ok(runs.into_iter().next().expect("one run"))
    }
}

#[test]
fn a_noise_run_without_output_or_sweep_is_p0010() {
    // AO-05 AC 4 and 6: `output` and the sweep (`from`, `to`, one grid) are required, and the
    // report names the one that is missing.
    let cases = [
        ("from = 1.0\nto = 1e3\nper_decade = 5\n", "needs `output`"),
        ("output = \"o\"\nto = 1e3\nper_decade = 5\n", "needs `from`"),
        ("output = \"o\"\nfrom = 1.0\nper_decade = 5\n", "needs `to`"),
        ("output = \"o\"\nfrom = 1.0\nto = 1e3\n", "exactly one of `per_decade` and `points`"),
    ];
    for (keys, naming) in cases {
        let message = NoiseManifest::spec(keys).expect_err(keys);
        assert!(message.contains("P0010"), "{keys}: {message}");
        assert!(message.contains(naming), "{keys}: the report names the missing key ({naming}): {message}");
    }
    let ok = NoiseManifest::spec("output = \"o\"\nfrom = 1.0\nto = 1e3\nper_decade = 5\n").expect("a complete noise run");
    assert!(matches!(ok.analysis, RequestAnalysis::Noise { ref output, input: None, .. } if output == "o"));
}

#[test]
fn a_key_of_another_analysis_is_p0010_in_a_noise_run() {
    // AO-05 AC 6: `stop` belongs to `transient`, `sweep` to `dc`, `wrt` to `sens`: none is read by `noise`.
    for key in ["stop = 1e-3\n", "sweep = \"r.r\"\n", "wrt = [\"r.r\"]\n", "period = 1e-3\n"] {
        let keys = format!("output = \"o\"\nfrom = 1.0\nto = 1e3\nper_decade = 5\n{key}");
        let message = NoiseManifest::spec(&keys).expect_err(key);
        assert!(message.contains("P0010"), "{key}: {message}");
        assert!(message.contains("not read by a `noise` run"), "{key}: {message}");
    }
}

#[test]
fn the_output_and_input_flags_win_over_the_keys() {
    // AO-05 AC 3: `--output` and `--input` replace the table's `output` and `input`.
    let table = NoiseManifest::spec("output = \"a\"\ninput = \"vin\"\nfrom = 1.0\nto = 1e3\nper_decade = 5\n").expect("run");
    let flags = RequestOverrides { output: Some("b".into()), input: Some("v2".into()), ..RequestOverrides::default() };
    let merged = table.merged(&flags).expect("merge");
    assert!(matches!(merged.analysis, RequestAnalysis::Noise { ref output, input: Some(ref input), .. } if output == "b" && input == "v2"));
}

pub mod resolution {
    //! The output and input of a noise run, resolved when the session opens (before anything
    //! compiles), against the AC RC twin.
    use std::path::{Path, PathBuf};

    use piperine_api::{Failure, RequestOverrides, Project, Session};
    use piperine_parity::compile_cache::CompileCache;
    use piperine_parity::sinks::Ignore;

    /// The AC RC twin, opened for noise runs.
    pub struct Twin;

    impl Twin {
        /// Opens a noise run of the AC RC twin with `output` and `input`.
        pub fn open(output: &str, input: Option<&str>) -> Result<Session, Failure> {
            Twin::open_file("../../tests/e2e/twins/ac_rc.msl", output, input)
        }

        /// Opens a noise run of the design in `file` (relative to this crate) with `output` and `input`.
        pub fn open_file(file: &str, output: &str, input: Option<&str>) -> Result<Session, Failure> {
            let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
            let project = Project::file(&path).unwrap_or_else(|f| panic!("{f}"));
            let overrides = RequestOverrides {
                analysis: Some("noise".into()),
                output: Some(output.into()),
                input: input.map(str::to_string),
                from: Some(1.0),
                to: Some(1e6),
                per_decade: Some(5),
                ..RequestOverrides::default()
            };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            Session::open(&project, &spec, &CompileCache::shared().settings())
        }
    }

    #[test]
    fn the_noise_of_a_current_that_is_a_charge_is_the_current_of_the_branch() {
        // §15.3: `i(c1)` is the current through the capacitor, whose only term is its charge: its density is that of
        // the node across it times `2 pi f C`
        let report = |output: &str| {
            let mut session = Twin::open(output, Some("v1")).unwrap_or_else(|failure| panic!("{output}: {failure}"));
            session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{output}: {failure}"));
            session.outcome().noise.clone().expect("a noise report")
        };
        let (voltage, current) = (report("out"), report("i(c1)"));
        assert_eq!(voltage.frequencies, current.frequencies);
        for ((frequency, volts), amperes) in voltage.frequencies.iter().zip(&voltage.output).zip(&current.output) {
            let want = 2.0 * std::f64::consts::PI * frequency * 1.5915494309189535e-9 * volts;
            assert!((amperes - want).abs() <= 1e-9 * want, "at {frequency} Hz: {amperes} A, want {want} A");
        }
    }

    #[test]
    fn an_output_or_input_that_names_nothing_is_e0801() {
        // AO-05 AC 5: an output node, a `v(a, b)` leg, an `i(..)` instance and an input that
        // match nothing, and an input with no `ac_stim` (the resistor), are each E0801.
        let probe = Twin::open("out", Some("v1")).expect("the output node and the source");
        assert_eq!(probe.noise_probe().and_then(|p| p.input.as_deref()), Some("AcRc.v1"));
        for (output, input) in [("nowhere", None), ("v(out, nowhere)", None), ("i(nobody)", None), ("out", Some("nobody")), ("out", Some("r1"))] {
            match Twin::open(output, input) {
                Err(Failure::Host { code, .. }) => assert_eq!(code, "E0801", "{output} {input:?}"),
                Err(other) => panic!("{output} {input:?}: {other}"),
                Ok(_) => panic!("{output} {input:?} opened"),
            }
        }
    }
}

mod ground_spellings {
    //! `gnd` is the only core name (S21): `GND`, `vss` and `VSS` are ordinary identifiers, refused as an output only
    //! when the design declares nothing under them.
    use piperine_api::noise::NoiseOutput;
    use piperine_api::{Failure, Session};
    use piperine_solver::prelude::NodeIdentifier;

    use super::resolution::Twin;

    #[test]
    fn a_node_named_like_a_ground_alias_is_an_output() {
        let open = |output: &str| Twin::open_file("tests/fixtures/noise_vss.msl", output, None).unwrap_or_else(|f| panic!("{f}"));
        let measured = |session: &Session| match session.noise_probe().map(|probe| &probe.output) {
            Some(NoiseOutput::Potential { plus, minus }) => (plus.clone(), minus.clone()),
            other => panic!("a potential, found {other:?}"),
        };
        let (vss, vin) = (measured(&open("vss")), measured(&open("vin")));
        assert!(vss.0 != NodeIdentifier::Gnd && vss.1 == NodeIdentifier::Gnd, "`vss` is a node against `gnd`: {vss:?}");
        assert_ne!(vss.0, vin.0, "`vss` is its own node");
    }

    #[test]
    fn a_ground_alias_naming_nothing_is_e0801_naming_gnd() {
        match Twin::open("GND", None) {
            Err(Failure::Host { code, message }) => {
                assert_eq!(code, "E0801");
                assert!(message.contains("spelled `gnd`"), "{message}");
            }
            Err(other) => panic!("{other}"),
            Ok(_) => panic!("`GND` opened"),
        }
    }
}

mod run {
    //! A noise run through the session, on the resistor and capacitor of the AC RC twin (neither
    //! models a noise source, so every density is 0): the shape of the table, the summary and the
    //! report.
    use std::path::{Path, PathBuf};

    use piperine_api::{TableCell, RequestOverrides, Project, Session, Table};
    use piperine_parity::compile_cache::CompileCache;
    use piperine_parity::sinks::Ignore;

    /// A finished noise run of the AC RC twin.
    struct NoiseRun;

    impl NoiseRun {
        /// The finished session of a noise run of the AC RC twin from 1 kHz to 1 MHz, 1 point per
        /// decade (`round(1 * 3) + 1 = 4` frequencies), and its table.
        fn run(input: Option<&str>) -> (Session, Table) {
            let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/ac_rc.msl");
            let project = Project::file(&path).unwrap_or_else(|f| panic!("{f}"));
            let overrides = RequestOverrides {
                analysis: Some("noise".into()),
                output: Some("out".into()),
                input: input.map(str::to_string),
                from: Some(1e3),
                to: Some(1e6),
                per_decade: Some(1),
                ..RequestOverrides::default()
            };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
            let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
            (session, table)
        }
    }

    #[test]
    fn a_noise_run_prints_frequency_onoise_and_the_total() {
        // AO-05 AC 1: columns `freq`, `onoise`; one row per frequency, 1e3 to 1e6 at one point
        // per decade is 4 rows; the summary is `onoise_total` alone.
        let (session, table) = NoiseRun::run(None);
        assert_eq!(table.columns, ["freq", "onoise"]);
        let frequencies: Vec<f64> = table.rows.iter().map(|row| match row[0] { TableCell::Real(f) => f, _ => panic!("a frequency") }).collect();
        assert_eq!(frequencies.len(), 4);
        let want = [1e3, 1e4, 1e5, 1e6];
        for (got, want) in frequencies.iter().zip(want) {
            assert!((got - want).abs() <= 1e-9 * want, "{got} vs {want}");
        }
        let report = session.outcome().noise.as_ref().expect("a report");
        assert_eq!(Table::summary(report), [("onoise_total".to_string(), 0.0)]);
    }

    #[test]
    fn an_input_adds_inoise_and_its_total() {
        // AO-05 AC 2: with `input = v1` the table gains `inoise`, the summary `inoise_total`.
        // A noiseless circuit refers 0 to the input: 0 / |H|^2 = 0.
        let (session, table) = NoiseRun::run(Some("v1"));
        assert_eq!(table.columns, ["freq", "onoise", "inoise"]);
        let report = session.outcome().noise.as_ref().expect("a report");
        let names: Vec<String> = Table::summary(report).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["onoise_total", "inoise_total"]);
    }

    #[test]
    fn the_library_returns_rows_totals_and_group_densities() {
        // AO-05 AC 8: the report carries the rows, the totals, the unit and the groups (none: no
        // device of the design has a noise source).
        let (session, _) = NoiseRun::run(Some("v1"));
        let report = session.outcome().noise.as_ref().expect("a report");
        assert_eq!(report.frequencies.len(), 4);
        assert_eq!(report.output.len(), 4);
        assert_eq!(report.unit, "V/sqrt(Hz)");
        assert!(report.groups.is_empty(), "{:?}", report.groups);
        assert_eq!(report.output_total, 0.0);
    }

    #[test]
    fn a_design_with_no_noise_source_prints_zero_and_succeeds() {
        // AO-05 edge case: no source means a density of 0 at every frequency, not a failure.
        let (_, table) = NoiseRun::run(None);
        assert!(table.rows.iter().all(|row| row[1] == TableCell::Real(0.0)), "{:?}", table.rows);
    }
}

mod report {
    //! `NoiseReport::of` on a result built by hand, so every density is nonzero and the grouping,
    //! the roots and the totals can each be wrong.
    use piperine_api::noise::NoiseReport;
    use piperine_solver::prelude::{NoiseAnalysisResult, NoiseContribution};

    /// The contributions of a hand-built noise result.
    struct Contributions;

    impl Contributions {
        /// One contribution of `element`, named `source` (empty: unnamed), with the power density `psd`.
        fn contribution(element: &str, source: &str, psd: &[f64]) -> NoiseContribution {
            NoiseContribution { element: element.into(), source: source.into(), integrated_squared: 0.0, psd: psd.to_vec() }
        }
    }

    #[test]
    fn the_report_takes_roots_groups_by_name_else_instance_and_carries_the_totals() {
        // AO-05 AC 8: densities are the roots of the solver's powers; contributions sharing a
        // source name are one group whose power is the sum; an unnamed one is grouped by its
        // instance path; groups keep their first-seen order; the totals are carried unchanged.
        let result = NoiseAnalysisResult {
            frequencies: vec![1.0, 10.0],
            out_noise_squared: vec![25.0, 36.0],
            integrated_noise: 0.0,
            output_total: 7.5,
            input_noise_squared: Some(vec![4.0, 9.0]),
            input_total: Some(2.5),
            contributions: vec![
                Contributions::contribution("top.r1", "thermal", &[9.0, 16.0]),
                Contributions::contribution("top.m1", "", &[4.0, 4.0]),
                Contributions::contribution("top.r2", "thermal", &[7.0, 9.0]),
            ],
        };
        let report = NoiseReport::of(&result, "V/sqrt(Hz)");
        assert_eq!(report.frequencies, [1.0, 10.0]);
        assert_eq!(report.output, [5.0, 6.0]);
        assert_eq!(report.input, Some(vec![2.0, 3.0]));
        assert_eq!((report.output_total, report.input_total), (7.5, Some(2.5)));
        assert_eq!(report.unit, "V/sqrt(Hz)");
        // thermal: sqrt(9 + 7) = 4 and sqrt(16 + 9) = 5, a sum of powers, not of amplitudes
        assert_eq!(report.groups, [("thermal".to_string(), vec![4.0, 5.0]), ("top.m1".to_string(), vec![2.0, 2.0])]);
    }
}
