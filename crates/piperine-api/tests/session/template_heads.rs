//! A call whose head has the type of a module places that module, whatever expression gives the head (§8.4.1, §8.4.4).

use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The items the placements read.
const ITEMS: &str = "module Resistor(a: Electrical, b: Electrical) { r: f64 = 1k; } analog for Resistor { i(a, b) +> v(a, b) / r; }
module Source(a: Electrical) {} analog for Source { i(a) +> -1m; }
fn same<T>(x: T) -> T { x }
struct Holder { template: Resistor }
impl Holder { fn pick(self) -> Resistor { self.template } }
";

/// The node of a design with one source and one placement.
struct PlacedResistor;

impl PlacedResistor {
    /// The potential of `a`, with `placement` between it and `gnd`.
    fn potential(placement: &str) -> TableCell {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, format!("{ITEMS}module Top() {{ signal a: Electrical; let s = Source(a); {placement} }}")).expect("write the design");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["a".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{placement}\n{failure}"));
        session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}")).rows[0][1].clone()
    }
}

#[test]
fn a_template_places_whatever_expression_gives_it() {
    // §8.4.1, §8.4.4: 1 mA into 1 kOhm
    for placement in [
        "let r = Resistor { r: 1k }(a, gnd);",
        "let (one, two) = (Resistor { r: 1k }, Resistor { r: 2k }); let r = one(a, gnd);",
        "let one = same(Resistor { r: 1k }); let r = one(a, gnd);",
        "let r = same(Resistor { r: 1k })(a, gnd);",
        "let holder = Holder { template: Resistor { r: 1k } }; let one = holder.pick(); let r = one(a, gnd);",
        "let one = Some(Resistor { r: 1k }).unwrap(); let r = one(a, gnd);",
        "let Holder { template } = Holder { template: Resistor { r: 1k } }; let r = template(a, gnd);",
        // a param block binds the template again (P5.5), and generation places through it
        "let (one, two) = (Resistor { r: 2k }, Resistor { r: 2k }); let r = one(a, gnd) { r: 1k };",
        "let (one, two) = (Resistor { r: 2k }, Resistor { r: 2k }); for k in 0..2 { let r = one(a, gnd); }",
        // the same block applies to the value wherever it came from
        "let (one, two) = (Resistor { r: 2k }, Resistor { r: 2k }); let t = one { r: 1k }; let r = t(a, gnd);",
        "let (one, two) = (Resistor { r: 2k }, Resistor { r: 2k }); let r = (one { r: 1k })(a, gnd);",
        "let (one, two) = (Resistor { r: 2k }, Resistor { r: 2k }); let t = one { }; let u = t { r: 1k }; let r = u(a, gnd);",
        "let one = same(Resistor { r: 2k }); let t = one { r: 1k }; let r = t(a, gnd);",
        "let holder = Holder { template: Resistor { r: 2k } }; let one = holder.pick(); let t = one { r: 1k }; let r = t(a, gnd);",
    ] {
        let TableCell::Real(potential) = PlacedResistor::potential(placement) else { panic!("a number: {placement}") };
        assert!((potential - 1.0).abs() < 1e-9, "{placement}: {potential}");
    }
}
