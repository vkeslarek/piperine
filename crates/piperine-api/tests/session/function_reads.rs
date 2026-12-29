//! What a function of a device reads when nothing else of its module reads it: the time of an `at` (§13 rule 12) over the temperature,
//! over whether the run set it and over the analysis, and a record of the `analog` block (§19 rule 3) over what the other drives of a net
//! resolve to (§5.2.11). Each value has a pin of its own in the shape, made because that function alone reads it.
#![cfg(unix)]

use piperine_api::{Project, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// The runs of the designs.
struct FunctionReads;

impl FunctionReads {
    /// The field `x` of each record of the stream `read` in a transient of 10 ns of `source`, whose top is `Top` and holds the node `a`.
    fn records(source: &str) -> Vec<f64> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("function_reads.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(1e-8), print: vec!["a".into()], streams: vec!["read".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut kept = Kept(Vec::new());
        session.run(&mut kept).unwrap_or_else(|f| panic!("{source}: {f}"));
        let real = |record: &piperine_api::Record| match record.fields.iter().find(|(name, _)| name == "x") {
            Some((_, RecordField::Real(value))) => *value,
            other => panic!("a real `x`, found {other:?}"),
        };
        kept.0.iter().filter(|record| record.stream == "read").map(real).collect()
    }
}

#[test]
fn the_time_of_an_at_alone_reads_the_temperature_and_the_analysis() {
    // the run gives no temperature, so 3 is taken; `is_some()` is false and no `ac` runs, so 2 is
    for (time, wanted) in [
        ("temperature().unwrap_or(3.0)", 3e-9),
        ("(if temperature().is_some() { 1.0 } else { 2.0 })", 2e-9),
        ("(if analysis(Analysis::Ac) { 1.0 } else { 2.0 })", 2e-9),
    ] {
        let source = format!(
            "module Clock() {{ }}\ndigital for Clock {{ on at(1n * {time}) {{ emit(\"read\", x: now()); }} }}\n\
             module Top() {{ signal a: Electrical; let clock = Clock(); }}\nanalog for Top {{ v(a) +> 1.0; }}\n"
        );
        let found = FunctionReads::records(&source);
        assert!(matches!(found[..], [at] if (at - wanted).abs() < 1e-15), "{time}: {found:?}, not {wanted}");
    }
}

#[test]
fn a_record_of_the_analog_block_alone_reads_the_other_drives_of_a_net() {
    // the net holds 1 + 10; without the 1 of the module that reads it, 10
    let design = |statement: &str| {
        format!(
            "nature Total; impl Discrete<f64> for Total {{}}\n\
             impl Resolve<f64> for Total {{ fn resolve<const N: usize>(d: [f64; N]) -> f64 {{ d.iter().sum() }} }}\n\
             module Ten(bus: Total) {{ bus = 10.0; }}\n\
             module Reader(bus: Total, p: Electrical) {{ bus = 1.0; }}\nanalog for Reader {{ {statement} }}\n\
             module Top() {{ signal a: Electrical; signal bus: Total; let ten = Ten(bus); let reader = Reader(bus, a); }}\n\
             analog for Top {{ v(a) +> 1.0; }}\n"
        )
    };
    for statement in ["emit(\"read\", x: bus.others());", "if bus.others() > 5.0 { emit(\"read\", x: 10.0); }"] {
        let found = FunctionReads::records(&design(statement));
        // an evaluation before the drives are resolved may read the empty net
        assert!(found.last() == Some(&10.0), "{statement}: {found:?}");
    }
}
