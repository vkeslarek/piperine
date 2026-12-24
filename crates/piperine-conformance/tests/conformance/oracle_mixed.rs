//! The mixed twins against ngspice with its digital code models (XSPICE), run live: a comparator, a flip-flop and a converter into an RC; the delta-sigma
//! modulator of section D.5; a counter-driven converter into an RC; a bus of two tri-state drivers, with a pull-up and without. A waveform is held under
//! `TRAN_VOLTAGE`; an edge lies within the default `ttol` of a crossing and one tick of XSPICE's, once the delay its deck declares for the net is taken off.
//! The decks of `oracle/xspice/` say where each delay comes from. There is no other judge of these designs, so nothing here is skipped.

use std::path::Path;
use std::process::Command;

use piperine_conformance::change_list::ChangeList;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::mixed_design::Seen;
use piperine_parity::ngspice::{Ngspice, NgspiceLookup};
use piperine_parity::probe::OutputProbe;
use piperine_parity::waveform::Waveform;

use crate::oracle_digital::TwinProgram;

/// What a deck gave: the change list of each digital net it printed, at XSPICE's own times, and the rows of its waveform.
struct XspiceRun {
    /// The first line of `ngspice --version`.
    version: String,
    /// The printed nets, each value as XSPICE writes it (`1s`, `Uz`).
    nets: Vec<(String, Vec<(f64, String)>)>,
    /// The time and the potential of each row of the export; empty for a deck that exports none.
    waveform: Vec<(f64, f64)>,
}

impl XspiceRun {
    /// The table `eprint` writes: one name a line, then one row a time with the state of every net.
    fn events(printed: &str) -> Result<Vec<(String, Vec<(f64, String)>)>, String> {
        let table = printed.split("Time or Step").nth(1).ok_or("ngspice printed no table of events")?;
        let table = table.split("****").next().unwrap_or_default();
        let lines: Vec<Vec<&str>> = table.lines().map(|line| line.split_whitespace().collect::<Vec<_>>()).filter(|words| !words.is_empty()).collect();
        let named = lines.iter().take_while(|words| words.len() == 1).count();
        let mut nets: Vec<(String, Vec<(f64, String)>)> = lines[..named].iter().map(|words| (words[0].to_string(), Vec::new())).collect();
        for words in &lines[named..] {
            let time: f64 = words[0].parse::<f64>().map_err(|error| format!("the row `{}` of the events: {error}", words.join(" ")))?;
            if words.len() != nets.len() + 1 {
                return Err(format!("the row `{}` of the events has not one state for each of {} nets", words.join(" "), nets.len()));
            }
            for ((_, states), state) in nets.iter_mut().zip(&words[1..]) {
                states.push((time, state.to_string()));
            }
        }
        Ok(nets)
    }

    /// The rows `time value` of the export at `path`; none when the deck wrote no such file.
    fn rows(path: &Path) -> Result<Vec<(f64, f64)>, String> {
        let Ok(text) = std::fs::read_to_string(path) else { return Ok(Vec::new()) };
        let row = |line: &str| match line.split_whitespace().map(str::parse::<f64>).collect::<Result<Vec<_>, _>>().as_deref() {
            Ok([time, value]) => Ok((*time, *value)),
            _ => Err(format!("{}: the row `{line}` is not a time and a value", path.display())),
        };
        text.lines().filter(|line| !line.trim().is_empty()).map(row).collect()
    }

    /// The states of `net`.
    fn states(&self, net: &str) -> &[(f64, String)] {
        self.nets.iter().find(|(name, _)| name == net).map(|(_, states)| states.as_slice()).unwrap_or_else(|| panic!("the deck prints no net `{net}`"))
    }
}

/// A deck of `oracle/xspice/`.
struct XspiceDeck {
    /// Its name, without the extension.
    name: &'static str,
}

impl XspiceDeck {
    /// Runs the deck on the ngspice of the environment, or on its installation without the code models when `libraries` names another directory for them.
    fn run(&self, libraries: Option<&Path>) -> Result<XspiceRun, String> {
        let lookup = Ngspice::locate(std::env::var("PIPERINE_NGSPICE").ok().as_deref(), std::env::var_os("PATH").as_deref())?;
        let NgspiceLookup::Binary(binary) = &lookup else {
            return Err("PIPERINE_NGSPICE=skip: ngspice is the only judge of the mixed twins, so they are not run without it".to_string());
        };
        let directory = tempfile::tempdir().map_err(|error| format!("a directory for ngspice: {error}"))?;
        let mut command = Command::new(binary);
        command.arg("-b").arg(TwinProgram::oracle(&format!("xspice/{}.cir", self.name))).current_dir(directory.path());
        if let Some(libraries) = libraries {
            command.env("SPICE_LIB_DIR", libraries);
        }
        let output = command.output().map_err(|error| format!("`{}` cannot be run: {error}", binary.display()))?;
        let (printed, complaint) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        if complaint.contains("unable to find definition of model") {
            return Err(format!("the deck `{}` needs ngspice's digital code models (`digital.cm`), and this ngspice did not load them:\n{complaint}", self.name));
        }
        if !output.status.success() {
            return Err(format!("the deck `{}`: ngspice exited with {}\n{printed}\n{complaint}", self.name, output.status));
        }
        let version = Ngspice::new(lookup.clone()).reported_version().unwrap_or_default();
        Ok(XspiceRun { version, nets: XspiceRun::events(&printed)?, waveform: XspiceRun::rows(&directory.path().join(format!("{}_out", self.name)))? })
    }

    /// What the deck declares each net's edge late by, in ticks of one femtosecond: its lines `* delay <net> <picoseconds>`.
    fn delays(&self) -> Vec<(String, i64)> {
        let path = TwinProgram::oracle(&format!("xspice/{}.cir", self.name));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let delay = |line: &str| {
            let (net, picoseconds) = line.split_once(' ').unwrap_or_else(|| panic!("`* delay {line}` is not a net and a time"));
            let picoseconds: f64 = picoseconds.trim().parse::<f64>().unwrap_or_else(|error| panic!("`* delay {line}`: {error}"));
            (net.to_string(), (picoseconds * 1e3).round() as i64)
        };
        text.lines().filter_map(|line| line.strip_prefix("* delay ")).map(delay).collect()
    }
}

/// A design and the deck it is held to.
struct MixedTwin {
    /// The deck.
    deck: XspiceDeck,
    /// The program.
    program: TwinProgram,
    /// The end of the run in seconds, the deck's own.
    stop: f64,
    /// The node of the MSL side whose potential the deck exports, and the rows of the export.
    node: Option<(&'static str, usize)>,
    /// The width in bits of every compared net.
    width: usize,
    /// The digits the MSL twin shows for a state of XSPICE.
    digits: fn(&str) -> String,
}

impl MixedTwin {
    /// The default time tolerance of a crossing, 1 ps (section 17.3), in ticks.
    const CROSSING_TOLERANCE: i64 = 1_000;
    /// The largest step of a run.
    const STEP: f64 = 1e-11;

    /// Runs both sides and holds the nets and the waveform.
    fn hold(&self) {
        let reference = self.deck.run(None).unwrap_or_else(|fault| panic!("{fault}"));
        let built = self.program.built();
        let node = self.node.map(|(name, _)| OutputProbe::node(&built.ir, TwinProgram::TOP, name));
        let (seen, result) = built.run_with(self.stop, MixedTwin::STEP);
        self.hold_nets(&reference, &seen);
        let Some((name, rows)) = self.node else { return };
        let points: Vec<(f64, f64)> = result.iter().map(|step| (step.time(), node.as_ref().and_then(|node| step.get_node(node)).expect("the node's potential"))).collect();
        let (times, values): (Vec<f64>, Vec<f64>) = points.into_iter().unzip();
        self.hold_waveform(&reference, name, rows, &Waveform::new(times, values));
    }

    /// Holds every net the deck prints to the design, all the faults reported at once.
    fn hold_nets(&self, reference: &XspiceRun, seen: &Seen) {
        let delays = self.deck.delays();
        let known = |net: &str| delays.iter().any(|(name, _)| name == net);
        assert!(reference.nets.iter().all(|(net, _)| known(net)), "a printed net of the deck `{}` has no line `* delay`", self.deck.name);
        let faults: Vec<String> = delays
            .iter()
            .filter_map(|(net, delay)| {
                let wanted = self.declared(net, reference.states(net), *delay);
                let given = ChangeList::of_run(seen, &format!("{}.{net}", TwinProgram::TOP), net, self.width);
                MixedTwin::fault(&given, &wanted)
            })
            .collect();
        assert!(faults.is_empty(), "`{}` differs from XSPICE:\n{}", self.deck.name, faults.join("\n"));
    }

    /// The states of `net` as the list the MSL twin is to show: its digits, with the declared `delay` taken off every edge.
    fn declared(&self, net: &str, states: &[(f64, String)], delay: i64) -> ChangeList {
        let tick = |time: f64| if time == 0.0 { 0 } else { (time * 1e15).round() as i64 - delay };
        ChangeList::new(net, states.iter().map(|(time, state)| (tick(*time), (self.digits)(state))))
    }

    /// What of `given` is not in `wanted`: another sequence of values, or an edge further away than the tolerance of a crossing and one tick.
    fn fault(given: &ChangeList, wanted: &ChangeList) -> Option<String> {
        if !given.changes.iter().map(|(_, value)| value).eq(wanted.changes.iter().map(|(_, value)| value)) {
            return given.difference_from(wanted, ("the design", "XSPICE")).map(|difference| format!("{difference}; the values are not the same sequence"));
        }
        let bound = MixedTwin::CROSSING_TOLERANCE + 1;
        let far = given.changes.iter().zip(&wanted.changes).find(|((given, _), (wanted, _))| (given - wanted).abs() > bound)?;
        let ((given_tick, value), (wanted_tick, _)) = far;
        Some(format!("net `{}`: it becomes `{value}` at tick {given_tick}, in XSPICE at tick {wanted_tick}, further than {bound} ticks", given.net))
    }

    /// Holds the potential of the node `name` to every one of the `rows` rows of the export.
    fn hold_waveform(&self, reference: &XspiceRun, name: &str, rows: usize, waveform: &Waveform) {
        assert_eq!(reference.waveform.len(), rows, "the rows of the export of `{}`", self.deck.name);
        let (first, last) = waveform.span();
        assert!(first == 0.0 && (last - self.stop).abs() < 1e-15, "the run spans {first:e} to {last:e} s");
        for (time, wanted) in &reference.waveform {
            // the last printed time and the last tick are one instant, written in two ways
            let given = waveform.at(time.clamp(first, last)).expect("a time inside the run");
            ToleranceContract::TRAN_VOLTAGE.assert(&Point::new(self.deck.name, name, Coordinate::Time(*time)).with_ngspice(&reference.version), *wanted, given);
        }
    }

    /// The bit of a net whose drivers are all strong.
    fn level(state: &str) -> String {
        match state {
            "0s" => "0".to_string(),
            "1s" => "1".to_string(),
            other => panic!("the state `{other}` of XSPICE is no level of a `Bit`"),
        }
    }

    /// The five bits `tri_state_bus.msl` shows for a state: the strength (0 high impedance, 2 pull, 3 strong) above the level (0, 1, 2 unknown, 3 high
    /// impedance). A node at high impedance is one value of the bus whatever state XSPICE keeps for it.
    fn driven(state: &str) -> String {
        let (level, strength) = state.split_at(1);
        let strength = match strength {
            "z" => return "00011".to_string(),
            "r" => "010",
            "s" => "011",
            other => panic!("the strength `{other}` of XSPICE is of no driver of the deck"),
        };
        let level = match level {
            "0" => "00",
            "1" => "01",
            "U" => "10",
            other => panic!("the state `{other}` of XSPICE is no level"),
        };
        format!("{strength}{level}")
    }
}

#[test]
fn comparator_chain_agrees_with_xspice() {
    // a sine through 0.5 V, sampled at six rising edges, into 100 ohm and 5 pF
    MixedTwin {
        deck: XspiceDeck { name: "comparator_chain" },
        program: TwinProgram { harness: "xspice/comparator_chain.msl", fences: &[("appendix_e_gallery_digital.md", "module Dff<")], fixtures: &[] },
        stop: 58e-9,
        node: Some(("output", 581)),
        width: 1,
        digits: MixedTwin::level,
    }
    .hold();
}

#[test]
fn delta_sigma_agrees_with_xspice() {
    // 0.3 V at the input: ten samples of the integrator, whose sign the flip-flop feeds back
    MixedTwin {
        deck: XspiceDeck { name: "delta_sigma" },
        program: TwinProgram { harness: "xspice/delta_sigma.msl", fences: &[("appendix_d_gallery_analog.md", "module DeltaSigma1(")], fixtures: &[] },
        stop: 98e-9,
        node: Some(("modulator.x", 981)),
        width: 1,
        digits: MixedTwin::level,
    }
    .hold();
}

#[test]
fn counter_converter_agrees_with_xspice() {
    // ten edges: every code of three bits and the wrap, each step a ramp of 20 ps into 1 kohm and 2 pF
    MixedTwin {
        deck: XspiceDeck { name: "counter_converter" },
        program: TwinProgram {
            harness: "xspice/counter_converter.msl",
            fences: &[("part_iv_behavior.md", "module Counter("), ("appendix_d_gallery_analog.md", "module DacRamp(")],
            fixtures: &[],
        },
        stop: 98e-9,
        node: Some(("output", 981)),
        width: 1,
        digits: MixedTwin::level,
    }
    .hold();
}

#[test]
fn tri_state_bus_agrees_with_xspice() {
    // each driver alone, both agreeing, both in conflict, neither, and one instant in which the bus passes from one to the other
    MixedTwin {
        deck: XspiceDeck { name: "tri_state_bus" },
        program: TwinProgram { harness: "xspice/tri_state_bus.msl", fences: &[], fixtures: &[] },
        stop: 11e-9,
        node: None,
        width: 5,
        digits: MixedTwin::driven,
    }
    .hold();
}

#[test]
fn missing_code_models_fail_by_name() {
    // the same ngspice, told to look for its code models in a directory that has none
    let empty = tempfile::tempdir().expect("a directory");
    let Err(fault) = (XspiceDeck { name: "tri_state_bus" }).run(Some(empty.path())) else { panic!("a run without the code models gives no result") };
    assert!(fault.starts_with("the deck `tri_state_bus` needs ngspice's digital code models (`digital.cm`), and this ngspice did not load them:\n"), "{fault}");
}
