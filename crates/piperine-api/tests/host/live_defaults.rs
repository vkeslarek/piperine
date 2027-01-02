//! Live param defaults (§8.1.16, §8.1.23; feature `live-param-defaults`): a host write of a param recomputes the params
//! that hold a default reading it, never one the author or the host bound, and every case the new value cannot reach is
//! refused by name. Each expected value is a closed form of the design (1 A pushed into the node `x`, so its voltage is
//! one over the total conductance) or a cold run with the same values.
#![cfg(unix)]

use std::path::Path;

use piperine_api::{
    At, BatchOptions, CompiledDesign, Failure, HostValue, Project, RequestAnalysis, RequestOverrides, Session, Sweep, SweepAxis, Table, TableCell, Unwatched,
};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;
use piperine_transpile::Settings;

/// The designs, each as the spec writes it.
struct LiveDesigns;

impl LiveDesigns {
    /// A chain of defaults, `g = 1 / r` (below 10) and `g2 = 2 g`, the conductance being `g2`: `fed` takes `r` from the top's
    /// `k = 4`, `own` binds `g`, `both` binds nothing. Elaborated: `fed.g2 = own.g2 = 0.5`, `both.g2 = 1`, so `x` is at 0.5.
    const CHAIN: &'static str = "module R(a: Electrical) {\n    r: f64 = 2.0 where r > 0.0;\n    g: f64 = 1.0 / r where g < 10.0;\n    g2: f64 = 2.0 * g;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g2; }\n\nmodule Top() {\n    k: f64 = 4.0;\n    signal x: Electrical;\n    let fed = R(x) { r: k };\n    let own = R(x) { g: 0.25 };\n    let both = R(x);\n}\nanalog for Top { i(x, gnd) +> -1.0; }\n";

    /// `g` bound by a placement block, by an alias and by a `const` template: three conductances of 0.25, so `x` is at 4/3.
    const BOUND: &'static str = "module R(a: Electrical) {\n    r: f64 = 2.0;\n    g: f64 = 1.0 / r;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g; }\n\nalias Quarter = R { g: 0.25 };\nconst HELD: R = R { g: 0.25 };\n\nmodule Top() {\n    signal x: Electrical;\n    let own = R(x) { g: 0.25 };\n    let named = Quarter(x);\n    let held = HELD(x);\n}\nanalog for Top { i(x, gnd) +> -1.0; }\n";

    /// A default chooses a structure: `n` is an array length, so `n` and `k` are fixed.
    const BANK: &'static str = "module Bank(a: Electrical) {\n    k: i32 = 2;\n    n: i32 = 2 * k;\n    signal taps: [Electrical; n];\n}\nanalog for Bank { i(a, gnd) +> v(a, gnd); }\n\nmodule Top() {\n    signal x: Electrical;\n    let b = Bank(x);\n}\nanalog for Top { i(x, gnd) +> -1.0; }\n";

    /// `Top` takes `u.g`, a default over `u.r`, at its value at elaboration.
    const READ: &'static str = "module R(a: Electrical) {\n    pub r: f64 = 2.0;\n    pub g: f64 = 1.0 / r;\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * g; }\n\nmodule Top() {\n    signal x: Electrical;\n    let u = R(x);\n}\nanalog for Top { i(x, gnd) +> -1.0 * u.g; }\n";

    /// A default of an enum type and one over it: `r = 2` is `Fast` with a gain of `2 / r = 1`.
    const STAGE: &'static str = "enum Mode { Fast, Slow }\nmodule Stage(a: Electrical) {\n    r: f64 = 2.0;\n    label: str = \"stage\";\n    mode: Mode = if r > 1.0 { Mode::Fast } else { Mode::Slow };\n    gain: f64 = match mode { Mode::Fast => 2.0 / r, Mode::Slow => 1.0 / r };\n}\nanalog for Stage { i(a, gnd) +> v(a, gnd) * gain; }\nmodule Top() { signal x: Electrical; let s = Stage(x); }\nanalog for Top { i(x, gnd) +> -1.0; }\n";

    /// A module with a result whose `g` defaults over the `r` its placer gives: `a` is at `r = k`.
    const RESULT: &'static str = "module Scale(x: f64) -> f64 {\n    r: f64 = 2.0;\n    g: f64 = 1.0 / r;\n    x * g\n}\nmodule Top() {\n    k: f64 = 4.0;\n    signal a: Electrical;\n    let y = Scale(v(a, gnd)) { r: k };\n}\nanalog for Top { i(a, gnd) +> y - 1.0; }\n";

    /// A live default of the top itself: `x` is at `1 / g = r`.
    const OF_TOP: &'static str = "module Top() {\n    r: f64 = 2.0;\n    g: f64 = 1.0 / r;\n    signal x: Electrical;\n}\nanalog for Top { i(x, gnd) +> v(x, gnd) * g - 1.0; }\n";

    /// A composite default: the conductance is `1 / r + 2 / r`, so `x` is at `r / 3`.
    const TAPS: &'static str = "module R(a: Electrical) {\n    r: f64 = 2.0;\n    taps: [f64; 2] = [1.0 / r, 2.0 / r];\n}\nanalog for R { i(a, gnd) +> v(a, gnd) * (taps[0] + taps[1]); }\nmodule Top() { signal x: Electrical; let u = R(x); }\nanalog for Top { i(x, gnd) +> -1.0; }\n";
}

/// A design written to a directory of its own and opened as `Top`.
struct LiveSession;

impl LiveSession {
    fn project(text: &str) -> (tempfile::TempDir, Project) {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(Path::new(&file)).unwrap_or_else(|f| panic!("{f}"));
        (dir, project)
    }

    fn attempt(text: &str, overrides: RequestOverrides, settings: &Settings) -> Result<Session, Failure> {
        let (_dir, project) = LiveSession::project(text);
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, settings)
    }

    fn open(text: &str, overrides: RequestOverrides) -> Session {
        LiveSession::attempt(text, overrides, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// An operating point printing `print`.
    fn op(print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: print.iter().map(|entry| entry.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// An operating point of the chain printing `x` and what `both` holds.
    fn chain_op() -> RequestOverrides {
        LiveSession::op(&["x", "Top.both.r", "Top.both.g", "Top.both.g2"])
    }

    /// An operating point of the chain with the request params `params`.
    fn chain_with(params: &[(&str, f64)]) -> RequestOverrides {
        RequestOverrides { params: params.iter().map(|(path, value)| (path.to_string(), HostValue::Real(*value))).collect(), ..LiveSession::chain_op() }
    }

    /// A transient to 3 us with a row each microsecond, printing `print`.
    fn transient(print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), stop: Some(3e-6), max_step: Some(1e-7), print_step: Some(1e-6), print: print.iter().map(|entry| entry.to_string()).collect(), ..RequestOverrides::default() }
    }

    fn run(session: &mut Session) -> Table {
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    fn set(session: &mut Session, path: &str, value: f64) {
        session.set(path, HostValue::Real(value), At::Start).unwrap_or_else(|f| panic!("{f}"));
    }
}

/// What the tests read of a table, of the metadata and of a refusal.
struct LiveReading;

impl LiveReading {
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// The value of the signal `signal` of an operating-point table.
    fn signal(table: &Table, signal: &str) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text(signal.into())).unwrap_or_else(|| panic!("no {signal} in {table:?}"));
        LiveReading::real(&row[1])
    }

    /// The column `at` of a table.
    fn column(table: &Table, at: usize) -> Vec<f64> {
        table.rows.iter().map(|row| LiveReading::real(&row[at])).collect()
    }

    /// A node voltage against its closed form.
    fn volts(got: f64, expected: f64, what: &str) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("live default", what, Coordinate::OperatingPoint), expected, got);
    }

    /// The value of the param `path` as the metadata lists it.
    fn param(session: &Session, path: &str) -> TableCell {
        let params = session.metadata().params;
        params.iter().find(|param| param.path == path).unwrap_or_else(|| panic!("no {path} in {params:?}")).value.clone()
    }

    /// The text of the refusal of `result`, which carries `code`.
    fn refusal<T: std::fmt::Debug>(result: Result<T, Failure>, code: &str) -> String {
        match result {
            Err(Failure::Host { code: found, message }) if found == code => message,
            other => panic!("{code}, found {other:?}"),
        }
    }

    /// Asserts the chain's `op` table: `x`, then `both`'s `r`, `g` and `g2`.
    fn chain(table: &Table, x: f64, r: f64, g: f64, g2: f64) {
        LiveReading::volts(LiveReading::signal(table, "Top.x"), x, "v(x)");
        assert_eq!((LiveReading::signal(table, "Top.both.r"), LiveReading::signal(table, "Top.both.g"), LiveReading::signal(table, "Top.both.g2")), (r, g, g2), "{table:?}");
    }
}

/// Every file under a directory.
struct CacheWalk;

impl CacheWalk {
    fn files(dir: &Path) -> Vec<std::path::PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).expect("a readable cache").flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(CacheWalk::files(&path));
            } else {
                found.push(path);
            }
        }
        found.sort();
        found
    }
}

#[test]
fn a_set_recomputes_a_chain_of_defaults() {
    // LPD-03 AC 6: `r = 4` gives `g = 1/4` and `g2 = 2 g = 1/2`; the conductances are fed 0.5 + own 0.5 + both 0.5 = 1.5
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::chain_op());
    LiveSession::set(&mut session, "Top.both.r", 4.0);
    LiveReading::chain(&LiveSession::run(&mut session), 1.0 / 1.5, 4.0, 0.25, 0.5);
}

#[test]
fn a_set_of_a_parent_param_reaches_the_defaults_of_the_child() {
    // LPD-03 AC 7: `k = 8` is `fed.r = 8`, `fed.g = 0.125`, `fed.g2 = 0.25`: 0.25 + own 0.5 + both 1.0 = 1.75
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::op(&["x", "Top.fed.r", "Top.fed.g", "Top.fed.g2"]));
    LiveSession::set(&mut session, "Top.k", 8.0);
    let table = LiveSession::run(&mut session);
    LiveReading::volts(LiveReading::signal(&table, "Top.x"), 1.0 / 1.75, "v(x)");
    assert_eq!((LiveReading::signal(&table, "Top.fed.r"), LiveReading::signal(&table, "Top.fed.g"), LiveReading::signal(&table, "Top.fed.g2")), (8.0, 0.125, 0.25), "{table:?}");
}

#[test]
fn a_set_gives_the_operating_point_of_a_cold_run() {
    // LPD-04 AC 8: every printed signal of the set session is that of a session opened with `both.r = 4`
    let mut set = LiveSession::open(LiveDesigns::CHAIN, LiveSession::chain_op());
    LiveSession::set(&mut set, "Top.both.r", 4.0);
    let set = LiveSession::run(&mut set);
    let cold = LiveSession::run(&mut LiveSession::open(LiveDesigns::CHAIN, LiveSession::chain_with(&[("Top.both.r", 4.0)])));
    assert_eq!(set.columns, cold.columns);
    assert_eq!(set.rows.len(), cold.rows.len());
    for signal in ["Top.x", "Top.both.r", "Top.both.g", "Top.both.g2"] {
        LiveReading::volts(LiveReading::signal(&set, signal), LiveReading::signal(&cold, signal), signal);
    }
    LiveReading::chain(&cold, 1.0 / 1.5, 4.0, 0.25, 0.5);
}

#[test]
fn a_default_of_an_enum_follows_and_feeds_the_next() {
    // LPD-03 AC 9: `r = 0.5` is not above 1, so `mode = Slow` and `gain = 1 / 0.5 = 2`: `x` is at 1/2 (1.0 before)
    let mut session = LiveSession::open(LiveDesigns::STAGE, LiveSession::op(&["x"]));
    LiveSession::set(&mut session, "Top.s.r", 0.5);
    assert_eq!(LiveReading::param(&session, "Top.s.gain"), TableCell::Real(2.0));
    let mode = format!("{:?}", LiveReading::param(&session, "Top.s.mode"));
    assert!(mode.contains("Slow"), "{mode}");
    LiveReading::volts(LiveReading::signal(&LiveSession::run(&mut session), "Top.x"), 0.5, "v(x)");
}

#[test]
fn a_param_the_author_bound_is_not_recomputed() {
    // LPD-07 AC 1: the placement, the alias and the template each wrote `g = 0.25`; `r = 4` moves none of them
    let mut session = LiveSession::open(LiveDesigns::BOUND, LiveSession::op(&["x", "Top.own.g", "Top.named.g", "Top.held.g"]));
    for path in ["Top.own.r", "Top.named.r", "Top.held.r"] {
        LiveSession::set(&mut session, path, 4.0);
    }
    let table = LiveSession::run(&mut session);
    for path in ["Top.own.g", "Top.named.g", "Top.held.g"] {
        assert_eq!(LiveReading::signal(&table, path), 0.25, "{path}");
    }
    LiveReading::volts(LiveReading::signal(&table, "Top.x"), 1.0 / 0.75, "v(x)");
}

#[test]
fn a_param_the_host_set_is_not_recomputed() {
    // LPD-07 AC 2: `g = 1` is the host's, so `r = 4` leaves it, and `g2 = 2 g = 2` stands: 0.5 + 0.5 + 2 = 3
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::chain_op());
    LiveSession::set(&mut session, "Top.both.g", 1.0);
    LiveSession::set(&mut session, "Top.both.r", 4.0);
    LiveReading::chain(&LiveSession::run(&mut session), 1.0 / 3.0, 4.0, 1.0, 2.0);
}

#[test]
fn a_request_param_is_host_given_for_the_session() {
    // LPD-07 AC 4: `g = 1` given before `open` stays through a `set` of `r`
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::chain_with(&[("Top.both.g", 1.0)]));
    LiveSession::set(&mut session, "Top.both.r", 4.0);
    LiveReading::chain(&LiveSession::run(&mut session), 1.0 / 3.0, 4.0, 1.0, 2.0);
}

#[test]
fn a_where_the_recomputed_default_breaks_refuses_the_set() {
    // LPD-09 AC 1: `r = 0.05` gives `g = 20`, and `g < 10` is false: nothing is written
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::chain_op());
    let message = LiveReading::refusal(session.set("Top.both.r", HostValue::Real(0.05), At::Start), "E0802");
    assert!(message.contains("Top.both.r") && message.contains("0.05") && message.contains("where condition Top.both.g is false"), "{message}");
    LiveReading::chain(&LiveSession::run(&mut session), 0.5, 2.0, 0.5, 1.0);
}

#[test]
fn a_timed_set_that_breaks_a_where_is_refused_when_scheduled() {
    // LPD-09 AC 2: the same write at 1 us is refused before the run, which then holds 0.5 at every row
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::transient(&["x", "Top.both.g"]));
    let message = LiveReading::refusal(session.set("Top.both.r", HostValue::Real(0.05), At::Time(1e-6)), "E0802");
    assert!(message.contains("Top.both.r") && message.contains("0.05") && message.contains("Top.both.g"), "{message}");
    let table = LiveSession::run(&mut session);
    assert_eq!(LiveReading::column(&table, 2), [0.5; 4]);
    for x in LiveReading::column(&table, 1) {
        LiveReading::volts(x, 0.5, "v(x)");
    }
}

#[test]
fn a_default_that_reaches_structure_is_e0803() {
    // LPD-10 AC 3: `n = 2 k` is an array length, so `k` is structural
    let mut session = LiveSession::open(LiveDesigns::BANK, LiveSession::op(&["x"]));
    let message = LiveReading::refusal(session.set("Top.b.k", HostValue::Integer(3), At::Start), "E0803");
    assert!(message.contains("Top.b.k"), "{message}");
}

#[test]
fn a_param_read_by_a_frozen_default_is_e0803_naming_the_reader() {
    // LPD-11 AC 4: `Top` took `u.g` at elaboration, so a write of `u.r`, which its default reads, would not reach `Top`
    let mut session = LiveSession::open(LiveDesigns::READ, LiveSession::op(&["x"]));
    for path in ["Top.u.r", "Top.u.g"] {
        let message = LiveReading::refusal(session.set(path, HostValue::Real(4.0), At::Start), "E0803");
        assert!(message.contains(path) && message.contains("read by `Top`"), "{message}");
    }
}

#[test]
fn a_request_param_reaches_the_read_of_the_default_it_feeds() {
    // LPD-11: `Top` feeds `u.g` into `x`, whose conductance is `u.g`, so `x` is at 1 V whatever `u.r` is: with `u.r = 4` of the run
    // `Top` reads the `1/4` the child holds (it read the `1/2` of the default `r`, which put `x` at 2 V)
    let overrides = RequestOverrides { params: vec![("u.r".into(), HostValue::Real(4.0))], ..LiveSession::op(&["x", "Top.u.g"]) };
    let table = LiveSession::run(&mut LiveSession::open(LiveDesigns::READ, overrides));
    assert_eq!(LiveReading::signal(&table, "Top.u.g"), 0.25);
    LiveReading::volts(LiveReading::signal(&table, "Top.x"), 1.0, "v(x)");
}

#[test]
fn sens_refuses_a_param_a_default_reads() {
    // LPD-12 AC 5: the finite difference writes `r` alone, and `g` and `g2` hold defaults that read it
    let sens = RequestOverrides { with_respect_to: vec!["both.r".into()], analysis: Some("sens".into()), print: vec!["x".into()], ..RequestOverrides::default() };
    let refused = LiveSession::attempt(LiveDesigns::CHAIN, sens, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore));
    let message = LiveReading::refusal(refused, "P0010");
    assert!(message.contains("Top.both.r") && message.contains("g (its default), g2 (its default)"), "{message}");
}

#[test]
fn a_sweep_point_is_a_cold_run_of_its_value() {
    // LPD-15 AC 1: `r` = 1, 2, 3, 4 gives `g = 1/r`, `g2 = 2/r`, and the total conductance is 1 + `g2`
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.both.r".into()), from: Some(1.0), to: Some(4.0), step: Some(1.0), ..LiveSession::chain_op() };
    let table = LiveSession::run(&mut LiveSession::open(LiveDesigns::CHAIN, sweep));
    assert_eq!(table.rows.len(), 4, "{table:?}");
    for (row, r) in table.rows.iter().zip([1.0, 2.0, 3.0, 4.0]) {
        let cold = LiveSession::run(&mut LiveSession::open(LiveDesigns::CHAIN, LiveSession::chain_with(&[("Top.both.r", r)])));
        LiveReading::chain(&cold, 1.0 / (1.0 + 2.0 / r), r, 1.0 / r, 2.0 / r);
        for (at, signal) in [(1, "Top.x"), (2, "Top.both.r"), (3, "Top.both.g"), (4, "Top.both.g2")] {
            LiveReading::volts(LiveReading::real(&row[at]), LiveReading::signal(&cold, signal), signal);
        }
    }
}

#[test]
fn a_sweep_of_a_param_a_default_reads_compiles_once() {
    // LPD-15 AC 2: the cache holds after the run what it held after the open
    let private = tempfile::tempdir().expect("tmp");
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.both.r".into()), from: Some(1.0), to: Some(4.0), step: Some(1.0), ..LiveSession::chain_op() };
    let mut session = LiveSession::attempt(LiveDesigns::CHAIN, sweep, &Settings::new(None, private.path().to_path_buf())).unwrap_or_else(|f| panic!("{f}"));
    let built = CacheWalk::files(private.path());
    assert!(!built.is_empty(), "the open compiled the design");
    assert_eq!(LiveSession::run(&mut session).rows.len(), 4);
    assert_eq!(CacheWalk::files(private.path()), built);
}

#[test]
fn a_batch_point_starts_from_the_elaborated_values() {
    // LPD-16 AC 3: on one compiled design, a sweep whose point gives `both.g = 1`, then one whose point gives only
    // `both.r = 4`: its `g` is `1/4`, not the 1 of the earlier point
    let (_dir, project) = LiveSession::project(LiveDesigns::CHAIN);
    let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..LiveSession::op(&["Top.both.g"]) }).unwrap_or_else(|f| panic!("{f}"));
    let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let point = |param: &str, value: f64| {
        let sweep = Sweep { axes: vec![SweepAxis::Values { param: param.into(), values: vec![HostValue::Real(value)] }] };
        let table = sweep.run(&design, &spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(table.rows.len(), 1, "{table:?}");
        LiveReading::real(&table.rows[0][2])
    };
    assert_eq!(point("Top.both.g", 1.0), 1.0);
    assert_eq!(point("Top.both.r", 4.0), 0.25);
}

#[test]
fn a_timed_set_of_a_default_param_ends_its_following() {
    // LPD-17 AC 4: `r = 4` at 0.5 us (`g` follows to 1/4), `g = 1` at 1 us, `r = 5` at 1.5 us (`g` stays 1). A row holds what
    // stood before the set due at its time, so the rows at 0, 1, 2 and 3 us read r = 2, 4, 5, 5 and g = 0.5, 0.25, 1, 1
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::transient(&["Top.both.r", "Top.both.g"]));
    for (path, value, at) in [("Top.both.r", 4.0, 5e-7), ("Top.both.g", 1.0, 1e-6), ("Top.both.r", 5.0, 1.5e-6)] {
        session.set(path, HostValue::Real(value), At::Time(at)).unwrap_or_else(|f| panic!("{f}"));
    }
    let table = LiveSession::run(&mut session);
    assert_eq!(LiveReading::column(&table, 1), [2.0, 4.0, 5.0, 5.0]);
    assert_eq!(LiveReading::column(&table, 2), [0.5, 0.25, 1.0, 1.0]);
}

#[test]
fn a_warm_session_recomputes_like_a_new_one() {
    // LPD-17 AC 5: suspended at 1 us after running on the elaborated values, a `set` of `r = 4` gives `g = 1/4`: the last
    // row is that of a cold run with `r = 4`, the first still that of `r = 2`
    let print = ["x", "Top.both.r", "Top.both.g"];
    let mut warm = LiveSession::open(LiveDesigns::CHAIN, LiveSession::transient(&print));
    warm.run_until(&[], Some(1e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    warm.set("Top.both.r", HostValue::Real(4.0), At::Now).unwrap_or_else(|f| panic!("{f}"));
    warm.run_until(&[], None, &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let warm = warm.table().clone();
    let cold_params = RequestOverrides { params: vec![("Top.both.r".into(), HostValue::Real(4.0))], ..LiveSession::transient(&print) };
    let cold = LiveSession::run(&mut LiveSession::open(LiveDesigns::CHAIN, cold_params));
    for (at, signal) in [(1, "Top.x"), (2, "Top.both.r"), (3, "Top.both.g")] {
        let (warm, cold) = (LiveReading::column(&warm, at), LiveReading::column(&cold, at));
        LiveReading::volts(*warm.last().expect("rows"), *cold.last().expect("rows"), signal);
    }
    assert_eq!((LiveReading::column(&warm, 3).first(), LiveReading::column(&warm, 3).last()), (Some(&0.5), Some(&0.25)));
}

#[test]
fn an_analysis_at_the_last_instant_restores_the_defaults() {
    // LPD-18 AC 6: a `dc` sweep of `r` over 1 and 2 at the last instant reads `g = 1` then 0.5, `g2 = 2` then 1; after it
    // the params are what they were before: r = 2, g = 0.5, g2 = 1
    let print = ["x", "Top.both.g", "Top.both.g2"];
    let mut session = LiveSession::open(LiveDesigns::CHAIN, LiveSession::transient(&print));
    LiveSession::run(&mut session);
    let sweep = RequestAnalysis::Dc { sweep: "both.r".into(), from: 1.0, to: 2.0, step: 1.0 };
    let table = session.analyze_here(sweep, &[], &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(LiveReading::column(&table, 2), [1.0, 0.5], "{table:?}");
    assert_eq!(LiveReading::column(&table, 3), [2.0, 1.0], "{table:?}");
    LiveReading::volts(LiveReading::real(&table.rows[0][1]), 1.0 / 3.0, "v(x) at r = 1");
    assert_eq!(LiveReading::param(&session, "Top.both.r"), TableCell::Real(2.0));
    assert_eq!(LiveReading::param(&session, "Top.both.g"), TableCell::Real(0.5));
    assert_eq!(LiveReading::param(&session, "Top.both.g2"), TableCell::Real(1.0));
}

#[test]
fn a_default_of_a_module_with_a_result_follows_the_placer() {
    // LPD-19 AC 7: `a * g = 1` with `g = 1 / k`, so `a` is at `k`: 8 with `k = 8`, `g = 0.125`
    let overrides = RequestOverrides { params: vec![("k".into(), HostValue::Real(8.0))], ..LiveSession::op(&["a"]) };
    let table = LiveSession::run(&mut LiveSession::open(LiveDesigns::RESULT, overrides));
    LiveReading::volts(LiveReading::signal(&table, "Top.a"), 8.0, "v(a)");
}

#[test]
fn a_request_param_recomputes_a_default_of_the_top() {
    // LPD-04: `r = 4` of the run gives `g = 1/4`, and `x` is at `1 / g = 4`
    let overrides = RequestOverrides { params: vec![("r".into(), HostValue::Real(4.0))], ..LiveSession::op(&["x", "Top.g"]) };
    let table = LiveSession::run(&mut LiveSession::open(LiveDesigns::OF_TOP, overrides));
    assert_eq!(LiveReading::signal(&table, "Top.g"), 0.25);
    LiveReading::volts(LiveReading::signal(&table, "Top.x"), 4.0, "v(x)");
}

#[test]
fn a_composite_default_is_recomputed_whole() {
    // LPD-03: `r = 4` gives `taps = [1/4, 1/2]`, a conductance of 3/4, `x` at 4/3; the value is the cold run's whole array
    let mut set = LiveSession::open(LiveDesigns::TAPS, LiveSession::op(&["x"]));
    LiveSession::set(&mut set, "Top.u.r", 4.0);
    let cold_params = RequestOverrides { params: vec![("u.r".into(), HostValue::Real(4.0))], ..LiveSession::op(&["x"]) };
    let cold = LiveSession::open(LiveDesigns::TAPS, cold_params);
    let elaborated = LiveSession::open(LiveDesigns::TAPS, LiveSession::op(&["x"]));
    assert_eq!(LiveReading::param(&set, "Top.u.taps"), LiveReading::param(&cold, "Top.u.taps"));
    assert_ne!(LiveReading::param(&set, "Top.u.taps"), LiveReading::param(&elaborated, "Top.u.taps"));
    LiveReading::volts(LiveReading::signal(&LiveSession::run(&mut set), "Top.x"), 4.0 / 3.0, "v(x)");
}
