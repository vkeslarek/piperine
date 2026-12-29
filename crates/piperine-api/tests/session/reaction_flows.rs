//! The flow of a branch read by a reaction or a guard, run (§14.1.5, §11 rule 1): of a potential branch, of one with flow
//! contributions alone and of a switch branch, in the direction the read names it, whatever other branches the module has.
#![cfg(unix)]


use piperine_api::{Project, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A divider of two unit resistors under a source: `v(p)` rises 2 V/ms, so `v(q)`, the flow of `(p, q)` and that of `(q, gnd)` are 1
/// at 1 ms.
struct ReadFlow;

impl ReadFlow {
    /// [`Self::watched`] with nothing to watch.
    fn records(contribution: &str, reactions: &str) -> Vec<f64> {
        Self::watched(contribution, "0.0", reactions)
    }

    /// The field `c` of each record of the stream `read` over 1 ms, with the contribution of `(q, gnd)`, what the carrier `watched` holds
    /// and the reactions given.
    fn watched(contribution: &str, watched: &str, reactions: &str) -> Vec<f64> {
        let source = format!(
            "module Load(r: Electrical) {{}}\nanalog for Load {{ i(r) +> v(r); }}\n\
             module Divider(p: Electrical) {{ ic: f64? = None; signal q: Electrical; signal r: Electrical; signal watched: Tracked; let load = Load(r); }}\n\
             analog for Divider {{ i(p, q) +> v(p, q); v(r) +> 3.0; {contribution} potential(watched) +> {watched}; }}\n\
             digital for Divider {{ {reactions} }}\n\
             module Top() {{ signal p: Electrical; let d = Divider(p); }}\nanalog for Top {{ v(p) +> 2000.0 * now(); }}\n"
        );
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("reaction_flows.msl");
        std::fs::write(&file, &source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{source}: {f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(1.1e-3), max_step: Some(1e-5), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{source}: {f}"));
        let mut kept = Kept(Vec::new());
        session.run(&mut kept).unwrap_or_else(|f| panic!("{source}: {f}"));
        let records = kept.0.clone();
        records
            .iter()
            .filter(|record| record.stream == "read")
            .filter_map(|record| match record.fields.iter().find(|(name, _)| name == "c") {
                Some((_, RecordField::Real(value))) => Some(*value),
                _ => None,
            })
            .collect()
    }

    /// Asserts that `flow`, read at 1 ms, is `wanted` with the contribution of `(q, gnd)` given.
    fn assert_reads(contribution: &str, flow: &str, wanted: f64) {
        let found = Self::records(contribution, &format!("on at(1m) {{ emit(\"read\", c: {flow}); }}"));
        assert!(matches!(found[..], [value] if (value - wanted).abs() < 1e-6), "{contribution} {flow}: {found:?}, not {wanted}");
    }
}

#[test]
fn a_reaction_reads_the_flow_of_a_potential_branch() {
    // 3 V over the unit load: the source gives -3 from `r` to ground
    ReadFlow::assert_reads("i(q) +> v(q);", "i(r)", -3.0);
    let found = ReadFlow::records("i(q) +> v(q);", "on settle() { let c = i(r, gnd); if now() == 0.0 { emit(\"read\", c: c); } }");
    assert!(matches!(found[..], [value] if (value + 3.0).abs() < 1e-6), "{found:?}");
}

#[test]
fn a_guard_reads_the_flow_of_a_branch() {
    // `i(q) = v(p) / 2` passes 0.5 at 0.5 ms; into a source of 500 t at `q` flow `v(p) - v(q)`, 1500 t, which passes 0.75 there
    // a watch takes a carrier (§13), so the flow is what one is defined by
    for (contribution, guard) in [("i(q) +> v(q);", "i(q) - 0.5"), ("v(q) +> 500.0 * now();", "i(q) - 0.75")] {
        let found = ReadFlow::watched(contribution, guard, "on above(watched) { emit(\"read\", c: now()); }");
        assert!(matches!(found[..], [at] if (at - 0.5e-3).abs() < 1e-6), "{contribution} {guard}: {found:?}");
    }
}

#[test]
fn a_condition_of_an_event_reads_the_flow_of_a_branch() {
    // §13 rule 9: a probe stands beside an event in the head; at 1 ms `i(q)` is 1 through the unit resistor and 1.5 into the source of 500 t
    for (contribution, below, above) in [("i(q) +> v(q);", 0.5, 1.5), ("v(q) +> 500.0 * now();", 1.25, 1.75)] {
        let reaction = |limit: f64| format!("on at(1m) && i(q) > {limit:?} {{ emit(\"read\", c: now()); }}");
        let fired = ReadFlow::records(contribution, &reaction(below));
        assert!(matches!(fired[..], [at] if (at - 1e-3).abs() < 1e-9), "{contribution} {below}: {fired:?}");
        assert_eq!(ReadFlow::records(contribution, &reaction(above)), Vec::<f64>::new(), "{contribution} {above}");
    }
}

#[test]
fn a_reaction_reads_the_flow_of_a_branch_that_flows_alone_contribute_to() {
    ReadFlow::assert_reads("i(q) +> v(q);", "i(q)", 1.0);
    ReadFlow::assert_reads("i(q) +> v(q);", "i(p, q)", 1.0);
    ReadFlow::assert_reads("i(q) +> v(q);", "i(q, p)", -1.0);
    ReadFlow::assert_reads("i(q) +> 0.25 * v(q); i(q) +> 0.75 * v(q);", "i(q)", 1.0);
    // a charge beside the resistor: the slope of `v(q)`, 1000 V/s, over 0.1 mF adds 0.1 A to what `(p, q)` gives
    ReadFlow::assert_reads("v(q) +> 1000.0 * now(); i(p, q) +> 1.0e-4 * ddt(p, q);", "i(p, q)", 1.1);
    // a probe chooses the contribution of a flow branch
    ReadFlow::assert_reads("if v(q) > 0.5 { i(q) +> v(q); } else { i(q) +> 2.0 * v(q); }", "i(q)", 1.0);
    // no contribution reaches `(p, gnd)`
    ReadFlow::assert_reads("i(q) +> v(q);", "i(p)", 0.0);
}

#[test]
fn a_reaction_reads_the_flow_of_a_switch_branch() {
    ReadFlow::assert_reads("if ic.is_some() && is_static() { v(q) +> ic.unwrap(); } else { i(q) +> v(q); }", "i(q)", 1.0);
    ReadFlow::assert_reads("if is_static() { v(q) +> 0.0; } else { i(q) +> v(q); }", "i(q)", 1.0);
}
