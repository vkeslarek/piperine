//! The gradients of a session: which params have one, what a request refuses, the entries of the records and the columns of the table.

use std::path::PathBuf;

use piperine_api::{Failure, GradientAvailability, Metadata, NoGradientReason, Project, RequestOverrides, RunSpec, Session};
use piperine_transpile::Settings;

/// A param for each reason a param has no gradient: `r` has one; `mode` only selects; `rating` is read by its `where` alone; `size` is
/// structural; `copies` is no `f64`; `watchdog` is of a foreign library, which is not there, so that a design that opened it
/// would fail; `spare.r` is the one a request excludes.
const REASONS: &str = "\
struct Pins {
    out drive: Bit = false,
}
#[link(\"/nonexistent/libnothing.so\", model = \"core\")]
extern \"cosim\" module Core(io: Pins) { watchdog: f64 = 10.0; }
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; }
module Load(p: Electrical) {
    r: f64 = 1k where r > 0.0;
    mode: f64 = 1.0;
    rating: f64 = 5.0 where rating > 0.0;
    copies: u32 = 1;
}
analog for Load {
    if mode > 0.5 { i(p, gnd) +> v(p) * (copies as f64) / r; } else { i(p, gnd) +> v(p) / 2k; }
}
module Bank(p: Electrical) {
    size: u32 = 2;
    for k in 0..size { let load = Load(p); }
}
module Top() {
    signal a: Electrical;
    signal io: Pins;
    let source = Vdc(a);
    let load = Load(a);
    let spare = Load(a);
    let bank = Bank(a);
    let core = Core(io);
}
";

/// A design written to a directory of its own, and a request of it.
struct WrittenDesign {
    /// The directory, removed when the test ends.
    _directory: tempfile::TempDir,
    /// The project of the file.
    project: Project,
}

impl WrittenDesign {
    /// The design `text`, whose top is `Top`.
    fn of(text: &str) -> WrittenDesign {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        WrittenDesign { _directory: directory, project }
    }

    /// The request `overrides` of `Top`.
    fn spec(&self, overrides: RequestOverrides) -> RunSpec {
        self.project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The operating point of `Top` with `gradients` and `excluded`.
    fn point(&self, gradients: &[&str], excluded: &[&str]) -> RunSpec {
        self.spec(RequestOverrides { analysis: Some("op".into()), gradients: Written::list(gradients), exclude_gradients: Written::list(excluded), ..RequestOverrides::default() })
    }

    /// The metadata of the design for `spec`, for which nothing may compile.
    fn metadata(&self, spec: &RunSpec) -> Result<Metadata, Failure> {
        Session::describe(&self.project, spec, &|| panic!("nothing compiles")).map(|(_, metadata)| metadata)
    }

    /// The refusal of `spec`, which comes before anything compiles: the compiler named is not there.
    fn refusal(&self, spec: &RunSpec) -> (String, String) {
        let settings = Settings::new(Some(PathBuf::from("/nonexistent/bin/rustc")), PathBuf::from("/nonexistent/cache"));
        Written::coded(Session::open(&self.project, spec, &settings).map(|_| "a session"))
    }
}

/// What the tests write by hand.
struct Written;

impl Written {
    /// `entries` as a request holds them.
    fn list(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|entry| entry.to_string()).collect()
    }

    /// The code and the message of the refusal `found` is.
    fn coded<T>(found: Result<T, Failure>) -> (String, String) {
        match found {
            Err(Failure::Host { code, message }) => (code.to_string(), message),
            Err(other) => panic!("a refusal of the host, found {other}"),
            Ok(_) => panic!("a refusal, found a result"),
        }
    }
}

#[test]
fn each_param_says_whether_it_has_a_gradient_and_why_not() {
    // GRD-02: one param per reason, and the words a host prints; nothing compiles for it
    let design = WrittenDesign::of(REASONS);
    let metadata = design.metadata(&design.point(&[], &["spare.r"])).unwrap_or_else(|f| panic!("{f}"));
    let none = GradientAvailability::None;
    let want = [
        ("Top.load.r", GradientAvailability::Available, "yes"),
        ("Top.load.mode", none(NoGradientReason::Selects), "selects"),
        ("Top.load.rating", none(NoGradientReason::DiscreteOnly), "discrete only"),
        ("Top.bank.size", none(NoGradientReason::Structural), "structural"),
        ("Top.load.copies", none(NoGradientReason::NotFloat), "not f64"),
        ("Top.spare.r", none(NoGradientReason::Excluded), "excluded"),
        ("Top.core.watchdog", none(NoGradientReason::Foreign), "foreign"),
    ];
    for (path, gradient, words) in want {
        let found = metadata.params.iter().find(|param| param.path == path).unwrap_or_else(|| panic!("no param `{path}`"));
        assert_eq!(found.gradient, gradient, "{path}");
        assert_eq!(found.gradient.to_string(), words, "{path}");
    }
}

#[test]
fn an_excluded_param_has_no_gradient() {
    // GRD-03 AC 1: the exclusion is of the param named alone, in the metadata, and a request for it is refused with that reason
    let design = WrittenDesign::of(REASONS);
    let metadata = design.metadata(&design.point(&[], &["load.r"])).unwrap_or_else(|f| panic!("{f}"));
    let gradient = |path: &str| metadata.params.iter().find(|param| param.path == path).expect("the param").gradient;
    assert_eq!(gradient("Top.load.r"), GradientAvailability::None(NoGradientReason::Excluded));
    assert_eq!(gradient("Top.spare.r"), GradientAvailability::Available, "the same param of another instance keeps its own");
    let (code, message) = design.refusal(&design.point(&["load.r"], &["Top.load.r"]));
    assert_eq!(code, "E0809");
    assert!(message.contains("`Top.load.r`") && message.contains("`exclude_gradients`"), "{message}");
}

#[test]
fn an_exclusion_that_names_no_param_is_e0801() {
    // GRD-03 AC 2: in the listing as in the run
    let design = WrittenDesign::of(REASONS);
    let spec = design.point(&[], &["load.ohms"]);
    let (code, message) = Written::coded(design.metadata(&spec));
    assert_eq!(code, "E0801");
    assert!(message.contains("load.ohms"), "{message}");
    let (code, message) = design.refusal(&spec);
    assert_eq!(code, "E0801");
    assert!(message.contains("load.ohms"), "{message}");
    // a path of `gradients` that names no param is the same mistake
    assert_eq!(design.refusal(&design.point(&["load.ohms"], &[])).0, "E0801");
}

#[test]
fn a_param_with_no_gradient_is_e0809_with_its_reason() {
    // GRD-10: the param by its full path and the reason in words, before anything compiles
    let design = WrittenDesign::of(REASONS);
    for (entry, path, reason) in [
        ("load.mode", "`Top.load.mode`", "only selects"),
        ("load.rating", "`Top.load.rating`", "only discrete values"),
        ("bank.size", "`Top.bank.size`", "structural"),
        ("load.copies", "`Top.load.copies`", "no `f64`"),
        ("core.watchdog", "`Top.core.watchdog`", "instance `Top.core` is a foreign library"),
    ] {
        // a param before it that has one does not hide it
        let spec = design.point(&["load.r", entry], &[]);
        let (code, message) = design.refusal(&spec);
        assert_eq!(code, "E0809", "{entry}: {message}");
        assert!(message.contains(path) && message.contains(reason), "{entry}: {message}");
    }
}
