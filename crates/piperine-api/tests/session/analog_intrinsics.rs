//! The analog intrinsics wherever a run-time value of the module is computed (Part IV §14.2.1, user-approved 2026-12-22):
//! a `ddx` in a module-body `let` is the partial derivative at the present iterate, read by the `analog` block, by a `let` that
//! `last_accepted` carries and by an outer `ddx` (the second derivative), and a `fn` that calls `ddx` gives the value the call
//! written inline gives. The device `D` draws `i = v(a)³ / 2` from the node `a` a source holds at 2 V, so every partial is a
//! small integer computed exactly: `3 v² / 2 = 6`, `3 v = 6`, and `carried = rate · v`, which `last_accepted` carries, holds
//! `6 · 2 = 12` while `v` does not move.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `D` and a source of 2 V on its node. The body of `D` binds the current, its first and second partials, the partial through a
/// `fn`, the charge `rate · v` and that charge as `last_accepted` carries it (its value at the last accepted point, the charge
/// itself at the operating point); the `analog` block binds the same first partial written there.
const SOURCE: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
fn cube_rate(a: Electrical) -> f64 { ddx(0.5 * v(a) * v(a) * v(a), v(a)) }
pub module D(a: Electrical) {
    let current = 0.5 * v(a) * v(a) * v(a);
    let rate = ddx(current, v(a));
    let curvature = ddx(rate, v(a));
    let through = cube_rate(a);
    let carried = rate * v(a);
    let charge = match last_accepted(carried) {
        Some(previous) => previous,
        None => carried,
    };
}
analog for D {
    let inline = ddx(current, v(a));
    i(a) +> current + ddt(charge);
}
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 2.0 };
    let d = D(a);
}
";

/// The runs of `SOURCE`.
struct IntrinsicRun;

impl IntrinsicRun {
    /// The table of a run of `SOURCE` under `overrides`, its top `Top`.
    fn table(overrides: RequestOverrides) -> Table {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("intrinsics.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The values `op` gives the operating-point variables `names` of `Top.d`, in order.
    fn operating_point(names: &[&str]) -> Vec<TableCell> {
        let print = names.iter().map(|name| format!("Top.d.{name}")).collect();
        let table = IntrinsicRun::table(RequestOverrides { analysis: Some("op".into()), print, ..RequestOverrides::default() });
        table.rows.iter().map(|row| row[1].clone()).collect()
    }
}

#[test]
fn sm23_ac1_ddx_in_body_let_is_the_partial_at_the_iterate() {
    // SM-23 AC 1: `rate = ddx(current, v(a))` of the body is `3 v² / 2` at 2 V, 6, the value of the same `ddx` written in the
    // `analog` block
    assert_eq!(IntrinsicRun::operating_point(&["rate", "inline"]), [TableCell::Real(6.0), TableCell::Real(6.0)]);
}

#[test]
fn sm23_ac2_last_accepted_let_reads_ddx_outer_ddx_is_second() {
    // SM-23 AC 2: `curvature = ddx(rate, v(a))` is the second partial `3 v`, 6; `last_accepted` carries `carried`, which reads
    // `rate`, and the `analog` block integrates it (`ddt(charge)`): the design elaborates and runs, and `carried` is `rate · v`
    // = 12 at the operating point and at every step of a transient where `v` holds. `charge` itself reads the site of
    // `last_accepted`, so the host does not list it (L105)
    assert_eq!(IntrinsicRun::operating_point(&["curvature", "carried"]), [TableCell::Real(6.0), TableCell::Real(12.0)]);
    let print = vec!["Top.d.carried".to_string(), "Top.d.curvature".to_string()];
    let table = IntrinsicRun::table(RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print, ..RequestOverrides::default() });
    assert_eq!(table.columns, ["time", "Top.d.carried", "Top.d.curvature"]);
    assert!(table.rows.len() > 1, "{table:?}");
    for row in &table.rows {
        assert_eq!((&row[1], &row[2]), (&TableCell::Real(12.0), &TableCell::Real(6.0)), "{row:?}");
    }
}

#[test]
fn sm23_ac3_fn_that_calls_ddx_gives_the_inline_value() {
    // SM-23 AC 3: `cube_rate(a)` calls `ddx` against a probe of the carrier it receives; read from a body `let` it is the
    // partial written inline, 6
    assert_eq!(IntrinsicRun::operating_point(&["through", "rate"]), [TableCell::Real(6.0), TableCell::Real(6.0)]);
}
