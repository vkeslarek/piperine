//! What the host reads of an `alias` (§21 rules 11 and 12): the origin of every param of an instance, the list of
//! aliases with the instances placed through each (a generation `for` included), a `set` of an alias-bound param checked
//! against its `where` and moving the origin to the host, and a `dc` sweep and a `sens` of an alias-bound param equal to
//! those of the same design written out in full.

use piperine_api::{AliasInfo, ApiProject, Failure, Metadata, ParamSource, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;
use std::cell::RefCell;
use std::rc::Rc;

/// The devices every design of this module places.
const DEVICES: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; tc: f64 = 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n";

/// A two-level alias chain: `Kilo` binds `r` of the `Base` that binds `tc`.
const ALIASES: &str = "alias Base = Resistor { tc: 1m };\nalias Kilo = Base { r: 1k };\nalias Unused = Resistor { r: 5.0 };\n";

/// The divider with its resistors placed through the aliases.
const THROUGH_ALIASES: &str = "module Top() {\n    signal vin: Electrical;\n    signal mid: Electrical;\n    let v1 = Vsource(vin, gnd) { dc: 10.0 };\n    let r1 = Kilo(vin, mid);\n    let r2 = Kilo(mid, gnd) { r: 3k };\n    let r3 = Resistor(mid, gnd) { r: 1G };\n    for k in 0..2 { pub let loop_cell = Base(mid, gnd) { r: 1G }; }\n}\n";

/// The same divider with every param written out.
const WRITTEN_OUT: &str = "module Top() {\n    signal vin: Electrical;\n    signal mid: Electrical;\n    let v1 = Vsource(vin, gnd) { dc: 10.0 };\n    let r1 = Resistor(vin, mid) { r: 1k, tc: 1m };\n    let r2 = Resistor(mid, gnd) { r: 3k, tc: 1m };\n    let r3 = Resistor(mid, gnd) { r: 1G };\n    for k in 0..2 { pub let loop_cell = Resistor(mid, gnd) { r: 1G, tc: 1m }; }\n}\n";

/// A design opened on the compiled backend.
struct AliasSession;

impl AliasSession {
    fn design(items: &str, top: &str) -> String {
        format!("{DEVICES}{items}{top}")
    }

    fn open(text: &str, overrides: RequestOverrides) -> Session {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { backend: Some("rust".into()), top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    fn op() -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: vec!["mid".into()], ..RequestOverrides::default() }
    }

    fn run(text: &str, overrides: RequestOverrides) -> Table {
        AliasSession::open(text, overrides).run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The origin of `path` in `metadata`.
    fn origin(metadata: &Metadata, path: &str) -> String {
        metadata.params.iter().find(|p| p.path == path).unwrap_or_else(|| panic!("no param {path}")).origin.to_string()
    }

    fn alias<'a>(metadata: &'a Metadata, path: &str) -> &'a AliasInfo {
        metadata.aliases.iter().find(|a| a.path == path).unwrap_or_else(|| panic!("no alias {path} in {:?}", metadata.aliases))
    }

    /// The real in the cells of the last column of every row.
    fn column(table: &Table, at: usize) -> Vec<f64> {
        table
            .rows
            .iter()
            .map(|row| match &row[at] {
                TableCell::Real(v) => *v,
                other => panic!("a real, found {other:?}"),
            })
            .collect()
    }
}

#[test]
fn the_metadata_shows_the_origin_of_every_param_of_an_instance_placed_through_a_two_level_alias() {
    // SPM-51 AC 1: `r1` is bound by `Kilo` (r) and `Base` (tc); `r2` writes `r` itself; `r3` is placed by the module's name
    let session = AliasSession::open(&AliasSession::design(ALIASES, THROUGH_ALIASES), AliasSession::op());
    let metadata = session.metadata();
    assert_eq!(AliasSession::origin(&metadata, "Top.r1.r"), "alias Kilo");
    assert_eq!(AliasSession::origin(&metadata, "Top.r1.tc"), "alias Base");
    assert_eq!(AliasSession::origin(&metadata, "Top.r2.r"), "placement");
    assert_eq!(AliasSession::origin(&metadata, "Top.r2.tc"), "alias Base");
    assert_eq!(AliasSession::origin(&metadata, "Top.r3.r"), "placement");
    assert_eq!(AliasSession::origin(&metadata, "Top.r3.tc"), "default");
    assert_eq!(AliasSession::origin(&metadata, "Top.v1.dc"), "placement");
    // a value a placement restates is the placement's, whatever the default is
    let restated = AliasSession::open(&AliasSession::design("", "module Top() { signal vin: Electrical; signal mid: Electrical; let v1 = Vsource(vin, gnd) { dc: 1.0 }; let r0 = Resistor(vin, mid) { r: 1k }; let r1 = Resistor(mid, gnd) { r: 1k, tc: 0.0 }; }\n"), AliasSession::op());
    assert_eq!(AliasSession::origin(&restated.metadata(), "Top.v1.dc"), "placement");
    assert_eq!(AliasSession::origin(&restated.metadata(), "Top.r1.tc"), "placement");
    assert_eq!(ParamSource::Alias("Kilo".into()).to_string(), "alias Kilo");
}

#[test]
fn the_alias_list_names_every_instance_in_generation_loops_too() {
    // SPM-51 AC 2: an instance is listed under its alias and under each alias its target chain reaches; an alias nothing
    // places is listed with none
    let session = AliasSession::open(&AliasSession::design(ALIASES, THROUGH_ALIASES), AliasSession::op());
    let metadata = session.metadata();
    let kilo = AliasSession::alias(&metadata, "Kilo");
    assert_eq!((kilo.target.as_str(), kilo.bindings.clone()), ("Base", vec![("r".to_string(), "1k".to_string())]));
    assert_eq!(kilo.instances, ["Top.r1", "Top.r2"]);
    let base = AliasSession::alias(&metadata, "Base");
    assert_eq!(base.target, "Resistor");
    assert_eq!(base.bindings, [("tc".to_string(), "1m".to_string())]);
    assert_eq!(base.instances.len(), 4, "{:?}", base.instances);
    assert_eq!(&base.instances[..2], ["Top.r1", "Top.r2"]);
    assert!(base.instances[2..].iter().all(|path| path.starts_with("Top.") && path.contains("loop_cell")), "both unrolled placements of the loop: {:?}", base.instances);
    assert_ne!(base.instances[2], base.instances[3]);
    assert!(AliasSession::alias(&metadata, "Unused").instances.is_empty());
}

#[test]
fn a_set_of_an_alias_bound_param_is_checked_and_moves_its_origin_to_the_host() {
    // SPM-51 AC 3: `set` addresses the param by the instance's path, its `where` holds (E0802), an accepted one is `host`
    let mut session = AliasSession::open(&AliasSession::design(ALIASES, THROUGH_ALIASES), AliasSession::op());
    let Err(Failure::Host { code, message }) = session.set_at("r1.r", -1.0, 0.0) else { panic!("a negative resistance is refused") };
    assert_eq!(code, "E0802", "{message}");
    assert_eq!(AliasSession::origin(&session.metadata(), "Top.r1.r"), "alias Kilo", "a refused set changes nothing");
    session.set_at("r1.r", 2000.0, 0.0).unwrap_or_else(|f| panic!("{f}"));
    let metadata = session.metadata();
    assert_eq!(AliasSession::origin(&metadata, "Top.r1.r"), "host");
    assert_eq!(AliasSession::origin(&metadata, "Top.r1.tc"), "alias Base", "the other params of the instance keep theirs");
    assert_eq!(AliasSession::origin(&metadata, "Top.r2.r"), "placement", "the other instances of the alias are untouched");
}

#[test]
fn a_dc_sweep_and_a_sensitivity_of_an_alias_bound_param_equal_those_of_the_design_written_out() {
    // SPM-51 AC 4: a param bound by an alias is an ordinary param of its instance
    let (through, written) = (AliasSession::design(ALIASES, THROUGH_ALIASES), AliasSession::design("", WRITTEN_OUT));
    let sweep = || RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.r1.r".into()), from: Some(1000.0), to: Some(3000.0), step: Some(1000.0), print: vec!["mid".into()], ..RequestOverrides::default() };
    let (a, b) = (AliasSession::run(&through, sweep()), AliasSession::run(&written, sweep()));
    assert_eq!(a.columns, b.columns);
    assert_eq!(AliasSession::column(&a, 1), AliasSession::column(&b, 1));
    assert_eq!(a.rows.len(), 3);
    let sens = || RequestOverrides { analysis: Some("sens".into()), with_respect_to: vec!["Top.r1.r".into(), "Top.r2.r".into()], print: vec!["mid".into()], ..RequestOverrides::default() };
    let (a, b) = (AliasSession::run(&through, sens()), AliasSession::run(&written, sens()));
    assert_eq!(a.rows, b.rows);
    assert_eq!(a.rows.len(), 2, "{a:?}");
    assert!(AliasSession::column(&a, 1).iter().all(|v| *v != 0.0), "a divider's output depends on both resistors: {a:?}");
}
