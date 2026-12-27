//! What one more instance of a device costs in live heap: a chain of MOS inverters at its operating point, the peak of a
//! session of 4 and of 20 transistors, and the difference shared by the sixteen more. A layer that keeps for each instance
//! what the shape declares raises the figure by the size of the shape.
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session};
use piperine_parity::sinks::Ignore;
use piperine_transpile::Settings;

use crate::HEAP;

/// A chain of inverters of one MOS model: `pairs` of an N and a P device.
struct InverterChain {
    /// The module of the device, with its `use` path.
    device: (&'static str, &'static str),
    /// How many pairs the chain has.
    pairs: u32,
}

impl InverterChain {
    /// The MSL source of the chain.
    fn source(&self) -> String {
        let (path, module) = self.device;
        let mut text = format!("use {path}::{{{module}}};\nuse std::spice::mosfet::MosfetPolarity;\nuse std::spice::source::VoltageSource;\nmodule Bench() {{\n    signal vdd: Electrical;\n");
        for node in 0..=self.pairs {
            text.push_str(&format!("    signal a{node}: Electrical;\n"));
        }
        text.push_str("    let supply = VoltageSource(vdd, gnd) { dc: Some(1.2) };\n    let drive = VoltageSource(a0, gnd) { dc: Some(0.4) };\n");
        for pair in 0..self.pairs {
            let next = pair + 1;
            text.push_str(&format!("    let mn{pair} = {module} {{ polarity: MosfetPolarity::Nmos }}(a{next}, a{pair}, gnd, gnd);\n"));
            text.push_str(&format!("    let mp{pair} = {module} {{ polarity: MosfetPolarity::Pmos }}(a{next}, a{pair}, vdd, vdd);\n"));
        }
        text.push_str("}\n");
        text
    }

    /// The most bytes live, more than before the session of this design was opened, in the run of its operating point.
    fn held(&self, directory: &std::path::Path, cache: &std::path::Path) -> usize {
        let file = directory.join("inverters.msl");
        std::fs::write(&file, self.source()).expect("write the model");
        let before = HEAP.begin();
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Bench".into()), print: vec!["a1".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &Settings::new(None, cache.to_path_buf())).unwrap_or_else(|f| panic!("{f}"));
        // the circuit is bound and solved in the run, which drops it: its peak is what the instances take
        let opened = HEAP.begin();
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        opened.saturating_sub(before) + HEAP.peak_since(opened)
    }

    /// The bytes one more instance of `device` costs.
    fn bytes_per_instance(device: (&'static str, &'static str)) -> usize {
        let (directory, cache) = (tempfile::tempdir().expect("tmp"), tempfile::tempdir().expect("tmp"));
        // the first session builds the device library and fills what is made once a process
        InverterChain { device, pairs: 2 }.held(directory.path(), cache.path());
        let few = InverterChain { device, pairs: 2 }.held(directory.path(), cache.path());
        let more = InverterChain { device, pairs: 10 }.held(directory.path(), cache.path());
        let each = more.saturating_sub(few) / 16;
        eprintln!("{}: {few} B at most with 4 transistors, {more} B with 20: {each} B an instance", device.1);
        each
    }
}

/// An instance of `Mos1` costs its values and nets, not the tables of its shape.
#[test]
fn a_mos1_instance_holds_no_more_than_its_bound() {
    let _turn = HEAP.alone();
    let each = InverterChain::bytes_per_instance(("std::spice::mosfet", "Mos1"));
    assert!(each <= MOS1_BOUND, "an instance of Mos1 holds {each} B, more than {MOS1_BOUND}");
}

/// An instance of `Bsim4V7`, whose shape declares hundreds of reads, costs no table of them.
#[test]
fn a_bsim4_instance_holds_no_more_than_its_bound() {
    let _turn = HEAP.alone();
    let each = InverterChain::bytes_per_instance(("std::spice::bsim", "Bsim4V7"));
    assert!(each <= BSIM4_BOUND, "an instance of Bsim4V7 holds {each} B, more than {BSIM4_BOUND}");
}

/// The most an instance of `Mos1` holds.
const MOS1_BOUND: usize = 345_000;
/// The most an instance of `Bsim4V7` holds.
const BSIM4_BOUND: usize = 2_180_000;
