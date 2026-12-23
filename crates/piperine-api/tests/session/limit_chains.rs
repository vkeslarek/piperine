//! A `limit` whose carrier has a value that reads another `limit` (Part V §18 rule 3, ABI §6.2): the derivative goes through both, so the operating
//! point and the small-signal response are those of the device with no limit. The device draws
//! `i(d) = 100u · v(g) + 1m · (v(g) - v(g, d))` against 1 kΩ, so `v(d)` moves with `v(g)` by exactly `-0.05`: a slope that
//! lost its way through the first limit would give 0.45.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The runs of a common-source stage whose device reads the controls its text binds.
struct LimitChains;

impl LimitChains {
    /// The magnitude (or, at an operating point, the value) of `v(d)` where the device binds `vgs` and `vds` by `controls`.
    fn drain(controls: &str, analysis: &str) -> f64 {
        // a limit reads a carrier: what the next one limits is the value of a signal
        let signals: String = ["first", "second"].into_iter().filter(|name| controls.contains(&format!("potential({name})"))).map(|name| format!("signal {name}: Tracked; ")).collect();
        let source = format!(
            "fn half(new: f64, old: f64) -> f64 {{ if new > old + 0.5 {{ old + 0.5 }} else {{ new }} }}
module Src(p: Electrical, n: Electrical) {{ dc: f64 = 0.0; ac: f64 = 0.0; }}
analog for Src {{ v(p, n) +> dc + ac_stim(ac, 0.0); }}
module Load(p: Electrical, n: Electrical) {{}}
analog for Load {{ i(p, n) +> v(p, n) / 1000.0; }}
module T(d: Electrical, g: Electrical, s: Electrical) {{ {signals} }}
analog for T {{ {controls} i(d, s) +> 1e-4 * vgs + 1e-3 * vds; }}
module Top() {{ signal d: Electrical; signal g: Electrical; signal vdd: Electrical;
    let vd = Src {{ dc: 3.0 }}(vdd, gnd); let r = Load(vdd, d); let vg = Src {{ dc: 1.0, ac: 1.0 }}(g, gnd); let t = T(d, g, gnd); }}
"
        );
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("limit_chains.msl");
        std::fs::write(&file, &source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let frequencies = if analysis == "ac" { Some(10.0) } else { None };
        let overrides =
            RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), print: vec!["d".into()], from: frequencies, to: frequencies, per_decade: frequencies.map(|_| 1), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{source}: {f}"));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("{other:?} in {:?}", table.columns),
        }
    }
}

#[test]
fn a_limit_that_reads_another_keeps_the_slope_through_both() {
    let chains = [
        "let vgs = v(g, s); let vds = vgs - v(g, d);",
        "let vgs = limit(g, half, 1.0, b: s); potential(first) +> vgs - v(g, d); let vds = limit(first, half, 0.1);",
        "let vgs = limit(g, half, 1.0, b: s); let vgd = limit(g, half, 0.1, b: d); potential(first) +> vgs - vgd; let vds = limit(first, half, 0.1);",
        "potential(first) +> limit(g, half, 1.0, b: s); let vgs = limit(first, half, 0.2); potential(second) +> vgs - v(g, d); let vds = limit(second, half, 0.1);",
    ];
    for controls in chains {
        let (gain, point) = (LimitChains::drain(controls, "ac"), LimitChains::drain(controls, "op"));
        assert!((gain - 0.05).abs() < 1e-12, "{controls}: the gain is {gain}");
        assert!((point - 1.45).abs() < 1e-5, "{controls}: the operating point is {point}");
    }
}
