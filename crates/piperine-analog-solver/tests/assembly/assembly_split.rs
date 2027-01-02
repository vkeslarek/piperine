//! Instances evaluated on several threads: the same stamps bit for bit, the failure one thread gives, and a small circuit
//! that stays on the calling thread.

use std::num::NonZeroUsize;
use std::time::Duration;

use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{AnalogPlan, Assembly, DdtStage, JumpPosition, Workers};
use piperine_analog_solver::math::integration::TrBdf2Phase;
use piperine_analog_solver::math::linear::StampList;
use piperine_device_fixtures::analog::{FixtureModules, VT};
use piperine_device_fixtures::assembly::{AssemblySolves, Circuits};
use piperine_device_fixtures::examples::{K_B, Q};

/// A ladder of limited diodes with a resistor before each, over `rungs + 1` nodes.
struct Ladder;

impl Ladder {
    fn assembly(rungs: usize) -> Assembly {
        let modules = FixtureModules::all();
        let (mut net, nodes) = Circuits::netlist(rungs + 1, &[]);
        let mut instances = Vec::new();
        for rung in 0..rungs {
            let ends = vec![Circuits::at(&nodes[rung]), Circuits::at(&nodes[rung + 1])];
            instances.push(Circuits::instance(&format!("r{rung}"), modules.resistor, ends, vec![Discrete(0)]));
            let diode = vec![Circuits::at(&nodes[rung + 1]), Ground];
            instances.push(Circuits::instance(&format!("d{rung}"), modules.diode, diode, vec![Discrete(1), Discrete(2), Discrete(3), Discrete(4)]));
        }
        let mut assembly = Assembly::new(AnalogPlan::bind(instances, &mut net).expect("bind"));
        for (slot, value) in [1.0e3, 1.0e-14, 1.0, 1.0e-12, VT * Q / K_B].into_iter().enumerate() {
            assembly.set_discrete(slot as u32, &Circuits::real_bytes(value));
        }
        assembly
    }

    fn workers(threads: usize) -> Workers {
        Workers::of(NonZeroUsize::new(threads).expect("a thread")).split_from_passes_of(Duration::ZERO)
    }

    /// The bits of the matrix and right side of three iterations of an equilibrium and of two transient stages.
    fn stamped(threads: usize) -> Vec<u64> {
        const RUNGS: usize = 300;
        let mut assembly = Self::assembly(RUNGS);
        assembly.set_workers(Self::workers(threads));
        let mut bits = Vec::new();
        let mut out = StampList::default();
        let mut keep = |out: &StampList<_, f64>| {
            let (matrix, right) = AssemblySolves::dense(&out.to_vec(), RUNGS + 1);
            bits.extend(matrix.iter().flatten().chain(&right).map(|value| value.to_bits()));
        };
        let at = |iteration: usize| (0..=RUNGS).map(|node| 0.7 * (-0.01 * node as f64).exp() + 0.01 * iteration as f64).collect::<Vec<_>>();
        for iteration in 0..3 {
            assembly.assemble_dc_into(&at(iteration), AssemblySolves::at_rest(), &mut out).expect("assemble");
            keep(&out);
            assembly.end_iteration();
        }
        assembly.push_stage(&at(2), AssemblySolves::at_time(0.0)).expect("push");
        for (step, phase) in [TrBdf2Phase::Trapezoidal, TrBdf2Phase::Bdf2].into_iter().enumerate() {
            let stage = DdtStage { phase, time_step: 1e-9, prev_time_step: 1e-9, jump: JumpPosition::None };
            assembly.assemble_tran_into(&at(step + 3), AssemblySolves::at_time(1e-9 * (step + 1) as f64), stage, &mut out).expect("assemble");
            keep(&out);
            assembly.push_stage(&at(step + 3), AssemblySolves::at_time(1e-9 * (step + 1) as f64)).expect("push");
        }
        assert_eq!(assembly.forks() > 0, threads > 1, "{threads} threads");
        bits
    }
}

#[test]
fn any_number_of_threads_gives_the_same_bits() {
    let alone = Ladder::stamped(1);
    assert!(alone.iter().any(|bits| *bits != 0));
    for threads in [2, 3, 8] {
        assert!(Ladder::stamped(threads) == alone, "{threads} threads");
    }
}

#[test]
fn a_small_circuit_stays_on_the_calling_thread() {
    let mut assembly = Ladder::assembly(4);
    assembly.set_workers(Workers::of(NonZeroUsize::new(8).expect("a thread")));
    for iteration in 0..4 {
        assembly.assemble_dc(&[0.1 * iteration as f64; 5], AssemblySolves::at_rest()).expect("assemble");
    }
    assert_eq!(assembly.forks(), 0);
}

#[test]
fn the_failure_is_that_of_the_first_instance_in_circuit_order() {
    let modules = FixtureModules::all();
    for threads in [1, 8] {
        let (mut net, nodes) = Circuits::netlist(2, &[]);
        let instances = (0..200)
            .map(|index| {
                let ends = vec![Circuits::at(&nodes[0]), Circuits::at(&nodes[1])];
                let mode = u32::from(index == 57 || index == 140);
                Circuits::instance(&format!("x{index}"), modules.faulty, ends, vec![Discrete(mode)])
            })
            .collect();
        let mut assembly = Assembly::new(AnalogPlan::bind(instances, &mut net).expect("bind"));
        assembly.set_workers(Ladder::workers(threads));
        assembly.set_discrete(0, &Circuits::real_bytes(0.0));
        assembly.set_discrete(1, &Circuits::real_bytes(0.0));
        let mut out = StampList::default();
        // once to record the places of the stamps, so that the solve with the fault is the split one
        assembly.assemble_dc_into(&[1.0, 0.0], AssemblySolves::at_rest(), &mut out).expect("no fault yet");
        assembly.set_discrete(1, &Circuits::real_bytes(4.0));
        for _ in 0..2 {
            let refused = assembly.assemble_dc_into(&[1.0, 0.0], AssemblySolves::at_rest(), &mut out).expect_err("a fault").to_string();
            assert!(refused.contains("`x57`"), "{threads} threads: {refused}");
        }
    }
}
