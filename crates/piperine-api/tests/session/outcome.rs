//! What a run gives beside its table: one `RunOutcome` with a section for each report, which holds the fusion report alone before
//! the run and the sections of its analysis after it.

use piperine_api::{Project, RequestOverrides, RunOutcome, Session, Table};
use piperine_parity::bench::Bench;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The sessions of the twins this module runs.
struct TwinSession;

impl TwinSession {
    /// A session of the twin `name` for `overrides`.
    fn open(name: &str, overrides: &RequestOverrides) -> Session {
        let project = Project::file(&Bench::twin_path(name)).unwrap_or_else(|f| panic!("{name}: {f}"));
        let spec = project.request(None, overrides).unwrap_or_else(|f| panic!("{name}: {f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{name}: {f}"))
    }

    /// The noise run of `noise_rc.command`.
    fn noise() -> Session {
        let overrides = RequestOverrides {
            analysis: Some("noise".into()),
            output: Some("out".into()),
            input: Some("v1".into()),
            from: Some(1e3),
            to: Some(1e6),
            per_decade: Some(100),
            temp: Some(27.0),
            ..RequestOverrides::default()
        };
        TwinSession::open("noise_rc", &overrides)
    }

    /// The step response of `tran_rc`.
    fn transient() -> Session {
        TwinSession::open("tran_rc", &RequestOverrides { analysis: Some("transient".into()), stop: Some(10e-6), print: vec!["out".into()], ..RequestOverrides::default() })
    }
}

#[test]
fn a_session_gives_one_outcome_with_its_five_sections() {
    let mut session = TwinSession::transient();
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    // every section by name, the five, `gradients` and `fast`: another, or one gone, does not compile
    let RunOutcome { noise, fourier, statistics, timing, fusion, gradients, fast } = session.outcome().clone();
    assert!(noise.is_none() && fourier.is_empty(), "a transient without `fourier` has neither");
    assert!(gradients.is_none(), "a run without `gradients` has none");
    assert!(fast.is_none(), "a normal run has no fast report");
    assert!(statistics.is_some() && timing.is_some());
    assert_eq!(fusion, session.outcome().fusion);
    assert!(session.outcome().fourier_of("TranRc.out").is_none());
}

#[test]
fn before_a_run_the_outcome_holds_only_the_fusion_report() {
    let mut session = TwinSession::transient();
    let opened = session.outcome().clone();
    assert!(opened.noise.is_none() && opened.statistics.is_none() && opened.timing.is_none() && opened.fourier.is_empty());
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.outcome().fusion, opened.fusion, "the report is the one of the open");
}

#[test]
fn a_noise_run_and_a_transient_fill_their_sections() {
    let mut noise = TwinSession::noise();
    noise.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let report = noise.outcome().noise.as_ref().expect("a noise run leaves its report");
    let input_total = report.input_total.expect("the run has an input");
    assert_eq!(Table::summary(report), [("onoise_total".to_string(), report.output_total), ("inoise_total".to_string(), input_total)]);
    assert!(report.output_total > 0.0 && input_total > report.output_total, "{} {input_total}", report.output_total);
    assert!(noise.outcome().statistics.is_none() && noise.outcome().timing.is_none(), "a noise run takes no step");

    let mut transient = TwinSession::transient();
    transient.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let statistics = transient.outcome().statistics.as_ref().expect("a transient leaves its statistics");
    assert!(statistics.steps().accepted() > 0);
    assert!(transient.outcome().timing.is_some());
    assert!(transient.outcome().noise.is_none());
}
