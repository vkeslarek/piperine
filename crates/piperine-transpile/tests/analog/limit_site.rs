//! The function of a `limit` site on the compiled bodies: `PROPOSED` is the
//! site's input `x` with its partials against the pins, `LIMITED` is `f(x, old)`; `old` is the
//! seed (or `x` with no seed) when `AGE` is 0 or `STATIC` and `AGE` is 1, else `LAST` (ABI
//! §6.2); starting from the seed, a limited value below it is raised to it (§18 rule 2).

use piperine_abi::raw::RawShape;
use piperine_ir_fixtures::circuits::HandCircuits;
use piperine_language_fixtures::elaboration::SourceElaboration;

use crate::compiled_bodies;

use compiled_bodies::{CompiledBodies, Written};

/// The physical constants `vt()` folds (`std/analog.msl`).
const K_B: f64 = 1.380649e-23;
const Q: f64 = 1.602176634e-19;

/// The diode's numbers, written as `devices.rs` builds them.
struct Junction {
    is: f64,
    emission_coefficient: f64,
    temperature: f64,
}

impl Junction {
    fn nvt(&self) -> f64 {
        self.emission_coefficient * (K_B * self.temperature / Q)
    }

    fn vcrit(&self) -> f64 {
        let nvt = self.nvt();
        nvt * (nvt / (2.0_f64.sqrt() * self.is)).ln()
    }

    /// `pnjlim` of `std/analog.msl`, in plain Rust.
    fn pnjlim(&self, new: f64, old: f64) -> f64 {
        let (nvt, vcrit) = (self.nvt(), self.vcrit());
        if new > vcrit && (new - old).abs() > 2.0 * nvt {
            if old > 0.0 {
                let arg = (new - old) / nvt;
                if arg > 0.0 { old + nvt * (2.0 + (arg - 2.0).ln()) } else { old - nvt * (2.0 + (2.0 - arg).ln()) }
            } else {
                nvt * (new / nvt).ln()
            }
        } else if new < 0.0 {
            let arg = if old > 0.0 { -old - 1.0 } else { 2.0 * old - 1.0 };
            if new < arg { arg } else { new }
        } else {
            new
        }
    }

    /// `limit:vd` reads `[a, k, is, n, temperature, temperature given, LAST, AGE, STATIC]`, and the
    /// prepared pin `Written::eval` computes; the run set its temperature.
    fn reads(&self, va: f64, vk: f64, last: f64, age: u8, is_static: bool) -> Vec<Vec<u8>> {
        vec![
            Reads::real(va),
            Reads::real(vk),
            Reads::real(self.is),
            Reads::real(self.emission_coefficient),
            Reads::real(self.temperature),
            vec![1],
            Reads::real(last),
            vec![age],
            vec![u8::from(is_static)],
        ]
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
    }
}

/// The bytes of a read cell.
struct Reads;

impl Reads {
    /// A known `f64`.
    fn real(value: f64) -> Vec<u8> {
        value.to_le_bytes().to_vec()
    }
}

/// The index of a function of a compiled shape.
struct LimitFunctions;

impl LimitFunctions {
    /// The index of function `name` of `shape`.
    fn index(shape: &RawShape<'_>, name: &str) -> u32 {
        shape.functions.iter().position(|f| f.name.as_str() == name).unwrap_or_else(|| panic!("no function {name}")) as u32
    }
}

#[test]
fn a_limit_writes_proposed_and_limited() {
    let bodies = CompiledBodies::five();
    let d = bodies.instance("Diode");
    let k = LimitFunctions::index(d.shape(), "limit:vd");
    let j = Junction { is: 1e-14, emission_coefficient: 1.0, temperature: 300.0 };
    // A step past the knee from LAST = 0.7: pnjlim bounds it. A small step is left as it is.
    for (va, vk, last) in [(0.95, 0.05, 0.7), (0.4, 0.1, 0.29), (1.5, 0.2, 0.75), (0.1, 0.6, 0.2)] {
        let out = Written::eval(&d, k, &j.reads(va, vk, last, 2, false), None).expect("limit");
        assert_eq!(out.real(0), va - vk, "PROPOSED is v(a, k)");
        let expected = j.pnjlim(va - vk, last);
        assert!(Junction::close(out.real(1), expected), "LIMITED at {}: {} vs {expected}", va - vk, out.real(1));
        assert_eq!(out.jacobian, [1.0, -1.0], "PROPOSED against a and k");
    }
    // the first case is limited: LIMITED differs from PROPOSED
    let out = Written::eval(&d, k, &j.reads(0.95, 0.05, 0.7, 2, false), None).expect("limit");
    assert!(out.real(1) < 0.9 - 0.05, "{}", out.real(1));
}

#[test]
fn old_is_seed_or_last_by_age_and_static() {
    // Hold's closure returns `old`, so LIMITED is the `old` the site took.
    let (x, last, seed) = (0.9 - 0.3, -0.4, 0.25);
    let reads = |age: u8, is_static: bool| vec![Reads::real(0.9), Reads::real(0.3), Reads::real(last), vec![age], vec![u8::from(is_static)]];
    let seeded = CompiledBodies::of(HandCircuits::hold(Some(seed)));
    let h = seeded.instance("Hold");
    let no_seed = CompiledBodies::of(HandCircuits::hold(None));
    let g = no_seed.instance("Hold");
    for (age, is_static, from_seed) in
        [(0, false, true), (0, true, true), (1, true, true), (1, false, false), (2, false, false), (2, true, false)]
    {
        let out = Written::eval(&h, 0, &reads(age, is_static), None).expect("limit");
        assert_eq!(out.real(0), 0.9 - 0.3);
        let want = if from_seed { seed } else { last };
        assert_eq!(out.real(1), want, "AGE {age}, STATIC {is_static}, seeded");
        let out = Written::eval(&g, 0, &reads(age, is_static), None).expect("limit");
        let want = if from_seed { x } else { last };
        assert_eq!(out.real(1), want, "AGE {age}, STATIC {is_static}, no seed: x");
    }
}

#[test]
fn the_seed_is_kept_when_the_limited_value_falls_below() {
    let bodies = CompiledBodies::five();
    let d = bodies.instance("Diode");
    let k = LimitFunctions::index(d.shape(), "limit:vd");
    let j = Junction { is: 1e-14, emission_coefficient: 1.0, temperature: 300.15 };
    let vcrit = j.vcrit();
    assert!(vcrit > 0.6 && vcrit < 0.8, "vcrit {vcrit}");
    // x below vcrit on the first iteration: pnjlim(x, vcrit) is x, below the seed: LIMITED is vcrit.
    for x in [0.3, 0.0, -0.5] {
        assert!(j.pnjlim(x, vcrit) < vcrit);
        for (age, is_static) in [(0, false), (1, true)] {
            let out = Written::eval(&d, k, &j.reads(x, 0.0, 0.0, age, is_static), None).expect("limit");
            assert!(Junction::close(out.real(1), vcrit), "x {x}, AGE {age}: {} vs vcrit {vcrit}", out.real(1));
        }
        // from LAST the seed is not read, nothing is raised
        let out = Written::eval(&d, k, &j.reads(x, 0.0, 0.31, 2, false), None).expect("limit");
        assert_eq!(out.real(1), j.pnjlim(x, 0.31), "x {x} from LAST");
    }
    // a limited value at or above the seed is kept as it is
    let out = Written::eval(&d, k, &j.reads(1.2, 0.0, 0.0, 0, false), None).expect("limit");
    let expected = j.pnjlim(1.2, vcrit);
    assert!(expected > vcrit);
    assert!(Junction::close(out.real(1), expected));
}

/// A module whose `limit` closure reads an `Option` param (SC18): the closure's captures are generic over the real, and the
/// block is called at `RealDual` and at `f64`.
struct OptionCapture;

impl OptionCapture {
    /// `Capped`: `LIMITED = new + cap`, `cap` an `Option<f64>` param read directly in the closure.
    const SOURCE: &'static str = "\
module Capped(a: Electrical, k: Electrical) { cap: Option<f64>; }
analog for Capped {
    let bonus = cap.unwrap_or(10.0);
    let vd = limit(a, |new, old| new + bonus, b: k);
    i(a, k) +> vd * 1.0e-3;
}
module Top() { signal x: Electrical; let c = Capped { cap: 2.5 }(x, gnd); }
";
}

#[test]
fn an_option_param_read_in_the_closure_of_a_limit_is_read_at_both_reals() {
    let bodies = CompiledBodies::of(SourceElaboration::ir(OptionCapture::SOURCE, "Top"));
    let d = bodies.instance("Capped");
    let k = LimitFunctions::index(d.shape(), "limit:vd");
    let option = |value: Option<f64>| value.map_or_else(|| vec![0u8; 9], |v| [vec![1u8], v.to_le_bytes().to_vec()].concat());
    // the reads are a, k, cap, LAST, AGE, STATIC, and the prepared pin `eval` computes; the derivative of PROPOSED is not touched by `cap`
    for (cap, bonus) in [(Some(2.5), 2.5), (None, 10.0)] {
        let reads = vec![Reads::real(0.9), Reads::real(0.3), option(cap), Reads::real(0.1), vec![2], vec![0]];
        let out = Written::eval(&d, k, &reads, None).expect("limit");
        assert_eq!(out.real(0), 0.9 - 0.3, "PROPOSED is v(a, k)");
        assert_eq!(out.real(1), 0.9 - 0.3 + bonus, "LIMITED reads cap {cap:?}");
        assert_eq!(out.jacobian, [1.0, -1.0], "PROPOSED against a and k");
    }
}

/// A module whose `cross` watch reads an `Option` param (SC18): the watch's block is generic over the real and is called at
/// `RealDual`, like the closure of a `limit`.
struct OptionWatch;

impl OptionWatch {
    /// `Watch`: the crossed expression is `v(a) - level`, `level` an `Option<f64>` param read through `unwrap_or`.
    const SOURCE: &'static str = "\
module Watch(a: Electrical) { level: Option<f64>; signal over: Tracked; }
analog for Watch { potential(over) +> v(a) - level.unwrap_or(0.5); }
digital for Watch {
    on cross(over) { emit(\"trip\", v: v(a)); }
}
module Top() { signal x: Electrical; let w = Watch { level: 0.25 }(x); }
";
}

#[test]
fn an_option_param_read_by_a_cross_watch_is_read_at_both_reals() {
    let bodies = CompiledBodies::of(SourceElaboration::ir(OptionWatch::SOURCE, "Top"));
    let d = bodies.instance("Watch");
    let k = LimitFunctions::index(d.shape(), "cross:0");
    let option = |value: Option<f64>| value.map_or_else(|| vec![0u8; 9], |v| [vec![1u8], v.to_le_bytes().to_vec()].concat());
    for (level, taken) in [(Some(0.25), 0.25), (None, 0.5)] {
        let out = Written::eval(&d, k, &[Reads::real(0.75), option(level)], None).expect("cross");
        assert_eq!(out.real(0), 0.75 - taken, "the watch reads level {level:?}");
        assert_eq!(out.jacobian, [1.0], "the watch against a");
    }
}
