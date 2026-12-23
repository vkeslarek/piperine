//! A `count` of an `InstanceMultiplicity` that is no number of copies ends the analysis (Part III §8.5.6, INST-01 AC 6).

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: 1 mA into `r1`, a 1 kOhm resistor of `1 / share` copies.
const SOURCE: &str = "module Drive(p: Electrical) {}\nanalog for Drive { i(p, gnd) +> -1m; }\n\
    module R(p: Electrical) { share: f64 = 1.0; }\nimpl InstanceMultiplicity for R { fn count(self) -> f64 { 1.0 / self.share } }\nanalog for R { i(p, gnd) +> v(p, gnd) / 1k; }\n\
    module Top() {\n    signal a: Electrical;\n    let d1 = Drive(a);\n    let r1 = R(a);\n}\n";

/// A run of `SOURCE`.
struct CountRun;

impl CountRun {
    /// The outcome of the operating point with `r1.share` set to `share`.
    fn outcome(share: f64) -> Result<(), Failure> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("count.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = ApiProject::file(&file)?;
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["a".into()], params: vec![("r1.share".into(), share)], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides)?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(Rc::new(RefCell::new(Ignore))).map(|_| ())
    }
}

#[test]
fn inst01_ac6_count_not_finite_positive_run_e0105() {
    CountRun::outcome(0.5).unwrap_or_else(|f| panic!("two copies: {f}"));
    // -1 copies, and 1 / 0 of them
    for share in [-1.0, 0.0] {
        let failure = CountRun::outcome(share).expect_err("the run must fail");
        let text = failure.to_string();
        assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "share {share}: {text}");
        assert!(text.contains("Top.r1"), "the instance: {text}");
        assert!(text.contains("InstanceMultiplicity"), "the cause: {text}");
    }
}
