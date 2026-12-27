//! A selector the params decide is fixed at elaboration (§11 rule 3): `p && s` with `p` false and `p || s` with `p` true,
//! `p` on either side, through `!` and `let`, so the branch takes no unknown for the arm that never runs. An operand that reads
//! an optional param decides nothing, so each MOS transistor keeps the flow of its `ic` holds whether or not they are given.
#![cfg(unix)]

use std::collections::BTreeSet;

use piperine_parity::project::ParityProject;

/// One design and the unknowns it solves for.
struct Design {
    /// What the case is.
    name: &'static str,
    /// The source.
    source: String,
}

impl Design {
    /// A two-terminal device whose potential branch is taken where `selector` holds, placed between a resistor from a source
    /// and ground; `given` writes its params, the optional `held_at` or the flag `gate`.
    fn switched(name: &'static str, selector: &str, given: &str) -> Design {
        let source = format!(
            "module Drive(p: Electrical) {{}}\nanalog for Drive {{ v(p, gnd) +> 1.0; }}\n\
             module Series(p: Electrical, n: Electrical) {{}}\nanalog for Series {{ i(p, n) +> v(p, n) / 1k; }}\n\
             module Device(p: Electrical, n: Electrical) {{ held_at: Option<f64>; gate: f64 = 0.0; }}\n\
             analog for Device {{ let solving = analysis(Analysis::Transient) && is_static(); let both = gate != 0.0 && solving; if {selector} {{ v(p, n) +> held_at.unwrap_or(0.25); }} else {{ i(p, n) +> v(p, n) / 1k; }} }}\n\
             module Top() {{ signal s: Electrical; signal a: Electrical; let drive = Drive(s); let series = Series(s, a); let device = Device {{ {given} }}(a, gnd); }}\n"
        );
        Design { name, source }
    }

    /// One transistor of the module `module` of `std::spice::mosfet` under a resistive load, with `params` given.
    fn transistor(path: &str, module: &'static str, terminals: &str, params: &str) -> Design {
        let source = format!(
            "use std::spice::{path}::{module};\n\
             module Drive(p: Electrical) {{}}\nanalog for Drive {{ v(p, gnd) +> 1.0; }}\n\
             module Series(p: Electrical, n: Electrical) {{}}\nanalog for Series {{ i(p, n) +> v(p, n) / 1k; }}\n\
             module Top() {{ signal s: Electrical; signal d: Electrical; let drive = Drive(s); let load = Series(s, d); let device = {module} {{ {params} }}({terminals}); }}\n"
        );
        Design { name: module, source }
    }

    /// How many unknowns the design solves for.
    fn unknowns(&self) -> usize {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("selectors.msl");
        std::fs::write(&file, &self.source).expect("write");
        let running = ParityProject::new(&file).compile("Top").unwrap_or_else(|refused| panic!("{}: {refused}\n{}", self.name, self.source));
        let unknowns: BTreeSet<usize> = running.circuit.netlist().all_references().into_iter().filter_map(|reference| reference.index()).collect();
        unknowns.len()
    }
}

#[test]
fn a_selector_the_params_decide_takes_no_unknown() {
    // `s` and `a` alone, or with the flow of the branch that may hold a potential
    let decided = [
        Design::switched("p && s, p false", "gate != 0.0 && solving", ""),
        Design::switched("s && p, p false", "solving && gate != 0.0", ""),
        Design::switched("!p || s, !p false, then the other way", "!(gate == 0.0 || solving)", ""),
        Design::switched("through a let", "both", ""),
    ];
    let solve = Design::switched("p && s, p true", "gate != 0.0 && solving", "gate: 1.0");
    let flow = solve.unknowns();
    for design in decided {
        assert_eq!(design.unknowns() + 1, flow, "{}", design.name);
    }
    // an optional param decides nothing, given or not: it would be a body for each value and no `set` of it
    for given in ["", "held_at: Some(0.25)"] {
        let design = Design::switched("an optional param decides nothing", "held_at.is_some() && solving", given);
        assert_eq!(design.unknowns(), flow, "{}: `{given}`", design.name);
    }
}

#[test]
fn a_transistor_keeps_the_flow_of_its_holds_whether_or_not_ic_is_given() {
    let mut found = Vec::new();
    for (path, module) in [("mosfet", "Mos1"), ("mosfet", "Mos2"), ("mosfet", "Mos3"), ("mosfet", "Mos6"), ("mosfet", "Mos9"), ("mosfet", "Vdmos"), ("bsim", "Bsim3"), ("bsim", "Bsim4")] {
        let terminals = if module == "Vdmos" { "d, s, gnd" } else { "d, s, gnd, gnd" };
        let without = Design::transistor(path, module, terminals, "").unknowns();
        let one = Design::transistor(path, module, terminals, "icvds: Some(1.0)").unknowns();
        let (holds, params) = if module == "Vdmos" { (2, "icvds: Some(1.0), icvgs: Some(1.0)") } else { (3, "icvds: Some(1.0), icvgs: Some(1.0), icvbs: Some(1.0)") };
        let all = Design::transistor(path, module, terminals, params).unknowns();
        found.push((module, holds, without, one, all));
    }
    eprintln!("GATE unknowns (module, holds, without ic, with icvds, with every ic): {found:?}");
    // the presence of an `ic` is no key of the body until it can be one without its value: one body, one set of unknowns
    assert!(found.iter().all(|(_, _, without, one, all)| without == one && without == all), "{found:?}");
}
