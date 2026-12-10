//! The function of an `ac_stim` site on the compiled bodies: `RE = mag·cos(phase)`
//! and `IM = mag·sin(phase)`, and exactly `RE = mag`, `IM = 0` when the site has no phase.

use piperine_ir::{Addend, BodyNode, BodySpec, Branch, BranchKind, Ir, IrBuilder, NodeRole, Operator, IrOrigin, QuantityRole, AnalogSite, Statement, Terminal};

use piperine_ir_fixtures::devices;
use crate::compiled_bodies;

use compiled_bodies::{CompiledBodies, Written};
use devices::{Devices, ExpressionBuilder};

/// `Phased`: `i(p, n) +> ac_stim(mag, phase)` over real constants.
struct StimulusLaboratory;

impl StimulusLaboratory {
    fn phased(mag: f64, phase: f64) -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let mut e = ExpressionBuilder::new(&mut b, "phased.msl", 2, 9);
        let (m, p) = (e.real(mag), e.real(phase));
        let stim = e.stimulus(0, m, Some(p));
        let contribute = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value: stim }],
        });
        let at = |line: u32| IrOrigin { file: "phased.msl".into(), line, column: 1 };
        let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at(1) };
        let body = b.body(BodySpec {
            name: "Phased".into(),
            origin: at(1),
            params: vec![],
            nodes: vec![port("p"), port("n")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![],
            stimuli: vec![AnalogSite { name: "ac".into(), origin: at(2), enabled: None }],
            locals: vec![],
            analog: Some(vec![contribute]),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "P", 1, vec![]);
        b.finish(top)
    }
}

#[test]
fn a_stimulus_writes_its_phasor() {
    // The Vsource's site has no phase: RE is `ac`, IM exactly 0.
    let bodies = CompiledBodies::five();
    let v = bodies.instance("Vsource");
    let site = v.shape().functions.iter().find(|f| f.name.as_str() == "stim:0").expect("the stimulus function");
    assert_eq!(site.reads.len(), 1, "the site reads `ac` alone: {:?}", site.reads.iter().collect::<Vec<_>>());
    for ac in [1.0_f64, 0.25, -3.0] {
        let out = Written::eval(&v, 0, &[ac.to_le_bytes().to_vec()], None).expect("stim");
        assert_eq!(out.reals(), [ac, 0.0]);
    }
    // A site with a phase of pi/2: RE within 1e-16 of 0, IM = mag.
    for (mag, phase) in [(2.0, std::f64::consts::FRAC_PI_2), (0.5, 0.3), (1.0, -1.1)] {
        let p = CompiledBodies::of(StimulusLaboratory::phased(mag, phase));
        let out = Written::eval(&p.instance("Phased"), 0, &[], None).expect("stim");
        assert_eq!(out.reals(), [mag * phase.cos(), mag * phase.sin()]);
    }
    let p = CompiledBodies::of(StimulusLaboratory::phased(2.0, std::f64::consts::FRAC_PI_2));
    let out = Written::eval(&p.instance("Phased"), 0, &[], None).expect("stim");
    let reals = out.reals();
    assert!(reals[0].abs() <= 1e-16 * 2.0 + 1e-16, "RE {}", reals[0]);
    assert_eq!(reals[1], 2.0);
}
