//! The two shape tests that evaluate: a value of the wrong layout refused naming the param, and the `where` of a
//! param, which declares a private `BIT` check pin, flagged a where condition, and a function that writes it; and the
//! binding of a body that contributes nothing.

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::{RawWrite, aspect, discrete_pin_flag, linkage_kind};
use piperine_device_fixtures::shapes::View;

use crate::models;
use models::Models;

/// Reads and writes written short.
struct Cells;

impl Cells {
    /// The value of a discrete pin.
    fn discrete(i: u32) -> piperine_abi::raw::RawRead {
        piperine_abi::raw::RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: i, element: 0 }
    }

    /// A write of aspect `aspect` at `index`.
    fn write(aspect: u32, index: u32) -> RawWrite {
        RawWrite { aspect, index }
    }
}

#[test]
fn a_value_of_the_wrong_layout_faults_naming_the_param() {
    let m = Models::all();
    let err = DeviceHandle::create(m.module("Resistor"), &[(0, &[0u8; 4][..])]).expect_err("4 bytes for an F64 param");
    assert!(err.message.contains("(r)"), "the fault names the param: {}", err.message);
    let err = DeviceHandle::create(m.module("Diode"), &[(2, &[0u8; 4][..])]).expect_err("4 bytes for an F64 param");
    assert!(err.message.contains("(cj0)"), "the fault names the param: {}", err.message);
    // the right layout binds
    assert!(DeviceHandle::create(m.module("Resistor"), &[(0, &1e3f64.to_le_bytes()[..])]).is_ok());
}

#[test]
fn a_block_without_contributions_binds() {
    let quiet = Models::quiet();
    assert!(DeviceHandle::create(quiet.module("Quiet"), &[]).is_ok(), "the instance binds");
}

#[test]
fn a_where_declares_a_check_pin_and_function() {
    let m = Models::all();
    let resistor = m.module("Resistor").default_shape();
    let view = View { shape: resistor };
    assert_eq!((view.continuous_pin_names(), view.discrete_pin_names()), (vec!["p", "n"], vec!["r", "check:r"]));
    let r = resistor.discrete_pins.get(0).copied().unwrap();
    assert_eq!(r.flags & discrete_pin_flag::WHERE_CONDITION, 0, "the param is no where condition");
    let check = resistor.discrete_pins.get(1).copied().unwrap();
    assert_eq!((check.linkage.linkage_kind, check.layout.size), (linkage_kind::PRIVATE, 1), "a private BIT");
    // the check pin is a where condition
    assert_eq!(check.flags & discrete_pin_flag::WHERE_CONDITION, discrete_pin_flag::WHERE_CONDITION, "the check pin is a where condition");
    // `check:r` reads the param alone and writes the check pin
    let (reads, writes, partials) = view.function("check:r");
    assert_eq!(reads, [Cells::discrete(0)]);
    assert_eq!(writes, [Cells::write(aspect::DISCRETE_PIN_VALUE, 1)]);
    assert!(partials.is_empty());
    // a param with no `where` has neither
    let vsource = m.module("Vsource").default_shape();
    assert!(vsource.discrete_pins.iter().all(|p| p.flags & discrete_pin_flag::WHERE_CONDITION == 0));
    assert!(View { shape: vsource }.function_names().iter().all(|n| !n.starts_with("check:")));
    // the diode's three
    let diode = View { shape: m.module("Diode").default_shape() };
    for p in ["is", "n", "cj0"] {
        let (reads, writes, _) = diode.function(&format!("check:{p}"));
        assert_eq!(reads, [Cells::discrete(diode.discrete_pin_index(p))]);
        assert_eq!(writes, [Cells::write(aspect::DISCRETE_PIN_VALUE, diode.discrete_pin_index(&format!("check:{p}")))]);
    }
    // the function writes the bit: r > 0 is true, r <= 0 false
    let h = m.instance("Resistor");
    let k = Check::index(&m);
    for (r, want) in [(1000.0, [1u8]), (-1.0, [0]), (0.0, [0])] {
        let bytes = Check::bytes(r);
        let mut out = [0u8; 1];
        h.evaluate(k, &[&bytes[..]], &mut [&mut out[..]], &[], &mut []).expect("check");
        assert_eq!(out, want, "r = {r}");
    }
}

/// Small readers for the check function's call.
struct Check;

impl Check {
    fn bytes(v: f64) -> [u8; 8] {
        v.to_le_bytes()
    }

    /// The index of `check:r` among the resistor's functions.
    fn index(m: &Models) -> u32 {
        let names: Vec<String> = View { shape: m.module("Resistor").default_shape() }.function_names().iter().map(|s| s.to_string()).collect();
        names.iter().position(|n| n == "check:r").expect("check:r") as u32
    }
}
