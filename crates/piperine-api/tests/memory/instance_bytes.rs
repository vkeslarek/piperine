//! What one more instance of a device costs in live heap: a chain of MOS inverters at its operating point, the peak of a
//! session of 4 and of 20 transistors, and the difference shared by the sixteen more. A layer that keeps for each instance
//! what the shape declares raises the figure by the size of the shape.
#![cfg(unix)]

use piperine_api::{Advanced, Project, RequestOverrides, Session};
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

    /// A session of this design, at its operating point.
    fn session(&self, directory: &std::path::Path, cache: &std::path::Path) -> Session {
        let file = directory.join("inverters.msl");
        std::fs::write(&file, self.source()).expect("write the model");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Bench".into()), print: vec!["a1".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &Settings::new(None, cache.to_path_buf())).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The store entries of the circuit bound for this design.
    fn nets(&self, directory: &std::path::Path, cache: &std::path::Path) -> usize {
        let mut session = self.session(directory, cache);
        let circuit = Advanced::circuit(&mut session).expect("the bound circuit");
        circuit.bound().digital.plan().nets.len()
    }

    /// The store entries one more instance of `device` adds.
    fn nets_per_instance(device: (&'static str, &'static str)) -> usize {
        let (directory, cache) = (tempfile::tempdir().expect("tmp"), tempfile::tempdir().expect("tmp"));
        let few = InverterChain { device, pairs: 2 }.nets(directory.path(), cache.path());
        let more = InverterChain { device, pairs: 10 }.nets(directory.path(), cache.path());
        let each = (more - few) / 16;
        eprintln!("{}: {few} nets with 4 transistors, {more} with 20: {each} an instance", device.1);
        each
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

/// The params of an instance are one net, whatever their number: an instance adds its param net, the params that need
/// a net of their own and its other pins' nets, and no name is sorted at the bind for a param.
#[test]
fn an_instance_adds_no_net_for_a_param() {
    let _turn = HEAP.alone();
    let mos1 = InverterChain::nets_per_instance(("std::spice::mosfet", "Mos1"));
    let bsim4 = InverterChain::nets_per_instance(("std::spice::bsim", "Bsim4V7"));
    assert!(mos1 <= MOS1_NETS, "an instance of Mos1 adds {mos1} nets, more than {MOS1_NETS}");
    assert!(bsim4 <= BSIM4_NETS, "an instance of Bsim4V7 adds {bsim4} nets, more than {BSIM4_NETS}");
}

/// The most nets an instance of `Mos1` adds. Re-pinned from 12: a param whose presence selects the structure of a body keys
/// the body (MSL §8.1.2), and each instance holds one condition `variant of <param>` (ABI §9.3) for it, a check with a net of
/// its own: `icvds`, `icvgs` and `icvbs`. Sharing them needs one condition a body instead of one a param, which would still
/// cost a net, and none at all needs a check the ABI asks once a body: not built.
const MOS1_NETS: usize = 15;
/// The most nets an instance of `Bsim4V7` adds. Re-pinned from 36, as `Mos1`: six such params.
const BSIM4_NETS: usize = 42;

/// The most an instance of `Mos1` holds.
const MOS1_BOUND: usize = 300_000;
/// The most an instance of `Bsim4V7` holds.
const BSIM4_BOUND: usize = 1_200_000;
