//! Chains of `analog` `let`s read by the values that stand alone, a `ddx` value, a `ddt` state and a noise density
//! (Part IV §14): each name is evaluated once per value, and the value is the one written directly. `x0 = v(a)` and
//! `x{n} = (x{n-1} + x{n-1}) * 0.5` give `x40 = v(a)` exactly, and each partial along the chain is exactly 1.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The bench: a device that reads the last link of the chain in a `ddx` value, a `ddt` state and a noise density.
struct LetChains;

impl LetChains {
    /// The links of the chain.
    const LINKS: usize = 40;

    /// The design whose device reads `last` where the chain stands.
    fn source(last: &str) -> String {
        let links: Vec<String> = (1..=Self::LINKS).map(|link| format!("let x{link} = (x{previous} + x{previous}) * 0.5;", previous = link - 1)).collect();
        format!(
            "pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}
analog for Vsource {{ v(p, n) +> dc + ac_stim(1.0); }}
pub module M(a: Electrical, s: Electrical, t: Electrical, o: Electrical) {{ signal q: Charge; }}
analog for M {{
    let x0 = v(a);
    {}
    v(s) +> ddx({last} * {last}, v(a));
    charge(q) +> {last};
    v(t) +> ddt(q) * 1.0e-6;
    i(o) +> v(o) * 1.0e-3 + noise({last} * {last} * 1.0e-18, \"chain\");
}}
module Top() {{
    signal a: Electrical;
    signal s: Electrical;
    signal t: Electrical;
    signal o: Electrical;
    let v1 = Vsource(a, gnd) {{ dc: 2.0 }};
    let m = M(a, s, t, o);
}}
",
            links.join("\n    ")
        )
    }

    /// The table of a run of `source` under `overrides`, its top `Top`.
    fn table(source: &str, overrides: RequestOverrides) -> Table {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("chains.msl");
        std::fs::write(&file, source).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The three runs of `source`: the operating point of `s`, the response of `t` and the noise at `o`.
    fn runs(source: &str) -> [Table; 3] {
        let frequencies = RequestOverrides { from: Some(1.0), to: Some(1e3), per_decade: Some(1), ..RequestOverrides::default() };
        [
            Self::table(source, RequestOverrides { analysis: Some("op".into()), print: vec!["s".into()], ..RequestOverrides::default() }),
            Self::table(source, RequestOverrides { analysis: Some("ac".into()), print: vec!["t".into()], ..frequencies.clone() }),
            Self::table(source, RequestOverrides { analysis: Some("noise".into()), output: Some("o".into()), ..frequencies }),
        ]
    }
}

#[test]
fn a_chain_of_analog_lets_gives_ddx_ddt_and_noise_the_value_written_directly() {
    // T761: the slope of `x40²` at 2 V is 4, and the phasor of the `ddt` of a signal over `x40` and the density of `x40²` are those of `v(a)`
    let chain = LetChains::runs(&LetChains::source(&format!("x{}", LetChains::LINKS)));
    let direct = LetChains::runs(&LetChains::source("v(a)"));
    assert_eq!(chain[0].rows[0][1], TableCell::Real(4.0), "{:?}", chain[0]);
    for (chain, direct) in chain.iter().zip(&direct) {
        assert!(!chain.rows.is_empty());
        assert_eq!(chain.rows, direct.rows, "{:?}", chain.columns);
    }
}
