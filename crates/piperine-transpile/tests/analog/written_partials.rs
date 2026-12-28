//! The written partials against the dual numbers, on generated devices of the twins (derivatives design 6.5): the
//! same design is compiled twice, once with `Transpiler::with_dual_partials`, and the `terms` and `signals` functions of
//! every body are called on the same reads. Asked with every partial and with none, the writes are the same bytes; the
//! partials are equal (`==`, two NaN counted equal), and those that differ in the sign of a zero are counted and printed.
//! Where the dual numbers give a number that is not finite or beyond `1e100`, any number of the written code is counted
//! and printed: a NaN out of a product with a zero tangent, which the written code never forms, and `finite_or_zero`
//! over an overflow, which the written code zeroes by every tangent (derivatives design 6.7) and the dual numbers by
//! those of their first group.
//!
//! The reads are drawn from a fixed generator and a table of values, so they cover branches no transient takes; a call
//! that faults does so with the same words from both. One test a family, so a run names the families it needs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::shape::frame_lengths::FrameLengths;
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::specification::Aspect;
use piperine_abi::shape::view::ShapeView;
use piperine_parity::project::ParityProject;
use piperine_plan::{GradientReads, Modules};
use piperine_ir::{BodyId, InstanceId, Ir};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_transpile::Transpiler;

/// The reads of the calls, drawn from a table of values by a fixed sequence.
struct Reads(u64);

impl Reads {
    /// The values a number of 8 bytes takes.
    const VALUES: [f64; 16] = [0.0, 1.0, -1.0, 0.5, -0.3, 1e-3, 2.5e-9, 1e-14, 3.0, 300.15, 0.7, 5.0, -5.0, 1e-7, 0.05, 2.0];

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn number(&mut self) -> f64 {
        Self::VALUES[(self.next() % Self::VALUES.len() as u64) as usize]
    }

    /// A cell of `length` bytes: a number, a flag, the block of prepared values as numbers, or zeros (the absent
    /// value of an option).
    fn cell(&mut self, length: usize) -> Vec<u8> {
        match length {
            1 => vec![(self.next() % 2) as u8],
            8 => self.number().to_le_bytes().to_vec(),
            long if long >= 64 => (0..long / 8).flat_map(|_| self.number().to_le_bytes()).chain(std::iter::repeat(0)).take(long).collect(),
            short => vec![0; short],
        }
    }
}

/// What one call gave.
struct Outcome {
    fault: Option<String>,
    writes: Vec<Vec<u8>>,
    /// Each declared partial's value, by its write and read and the byte of each.
    partials: BTreeMap<[u32; 4], f64>,
}

impl Outcome {
    fn of(handle: &DeviceHandle, function: u32, reads: &[Vec<u8>], write_lengths: &[usize], asked: bool, unasked: &[usize]) -> Outcome {
        let reads: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let mut cells: Vec<Vec<u8>> = write_lengths.iter().map(|length| vec![0u8; *length]).collect();
        let mut writes: Vec<&mut [u8]> = cells.iter_mut().map(Vec::as_mut_slice).collect();
        let declared = handle.shape().functions.get(function as usize).expect("the function").partials;
        let keys: Vec<[u32; 4]> = (0..declared.len()).filter_map(|p| declared.get(p)).map(|p| [p.write, p.write_offset, p.read, p.read_offset]).collect();
        let wanted: Vec<u8> = (0..declared.len()).filter_map(|p| declared.get(p)).map(|p| u8::from(asked && !unasked.contains(&(p.read as usize)))).collect();
        let mut values = vec![0.0; keys.len()];
        let fault = handle.evaluate(function, &reads, &mut writes, &wanted, &mut values).err().map(|error| error.to_string());
        Outcome { fault, writes: cells, partials: keys.into_iter().zip(values).collect() }
    }
}

/// What the comparison of one twin found.
#[derive(Default)]
struct Tally {
    functions: usize,
    calls: usize,
    faulted: usize,
    signs: usize,
    degenerate: usize,
    failures: Vec<String>,
}

impl Tally {
    /// Compares the two calls of `name`, the `at`th.
    fn compare(&mut self, name: &str, at: usize, dual: &Outcome, written: &Outcome) {
        let here = format!("{name} call {at}");
        if dual.fault != written.fault {
            self.failures.push(format!("{here}: {:?} against {:?}", dual.fault, written.fault));
            return;
        }
        if dual.fault.is_some() {
            self.faulted += 1;
            return;
        }
        self.calls += 1;
        for (write, (a, b)) in dual.writes.iter().zip(&written.writes).enumerate() {
            if a != b && Self::degenerate_bytes(a) {
                self.degenerate += 1;
            } else if a != b {
                self.failures.push(format!("{here}: write {write} is {a:02x?} against {b:02x?}"));
            }
        }
        if let Some(extra) = written.partials.keys().find(|key| !dual.partials.contains_key(*key)) {
            self.failures.push(format!("{here}: partial {extra:?} is declared by the written shape alone"));
        }
        // the written shape declares the partials of the structure: one it lacks is 0
        for (partial, a) in &dual.partials {
            let b = &written.partials.get(partial).copied().unwrap_or(0.0);
            if a != b && Self::degenerate(*a) {
                self.degenerate += usize::from(!(a.is_nan() && b.is_nan()));
            } else if a != b {
                self.failures.push(format!("{here}: partial {partial:?} is {a:e} against {b:e}"));
            } else if a.is_sign_negative() != b.is_sign_negative() && !a.is_nan() {
                self.signs += 1;
            }
        }
    }

    /// Whether `value`, of the dual numbers, is one no comparison holds: not finite, or out of an overflow's reach.
    fn degenerate(value: f64) -> bool {
        !value.is_finite() || value.abs() > 1e100
    }

    fn degenerate_bytes(bytes: &[u8]) -> bool {
        <[u8; 8]>::try_from(bytes).is_ok_and(|eight| Self::degenerate(f64::from_le_bytes(eight)))
    }
}

/// A twin of the parity suite, by its file and top module.
struct Twin {
    file: &'static str,
    top: &'static str,
}

impl Twin {
    /// The calls of each function.
    const CALLS: usize = 300;

    fn ir(&self) -> Arc<Ir> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-parity/tests/spice").join(self.file);
        Arc::new(ParityProject::new(&path).elaborate(self.top).unwrap_or_else(|rejection| panic!("{rejection}")))
    }

    /// Fails with what differs; the partials each `terms` function declares, of those it has declaring every one.
    fn compare(&self) -> Vec<(usize, usize)> {
        let (dual, written) = Built::both(self.ir());
        Built::compare(self.file, &dual, &written, &[])
    }

    /// Fails with what differs on calls that ask no noise analysis of a device written without its noise responses: the
    /// outputs of the terms named `responses` are read as 0 and no partial against them is wanted, which is where the written code of
    /// such a device answers in place of the dual numbers.
    fn compare_without_noise(&self, responses: &[&str]) {
        let (dual, written) = Built::both(self.ir());
        Built::compare(self.file, &dual, &written, responses);
    }
}

/// The devices of a design built one way, and the comparison of the two ways.
struct Built;

impl Built {
    /// The devices of `ir` built both ways, the dual numbers first. The two libraries are built side by side: each is one
    /// `rustc` of its own, and the larger of the two is what a test waits for.
    fn both(ir: Arc<Ir>) -> (Vec<(String, DeviceHandle)>, Vec<(String, DeviceHandle)>) {
        let transpiled = |dual: bool| {
            let transpiler = Transpiler::new(ir.clone()).expect("transpiles");
            if dual { transpiler.with_dual_partials() } else { transpiler }
        };
        let (dual, written) = (transpiled(true), transpiled(false));
        std::thread::scope(|scope| {
            let built = scope.spawn(|| Self::devices(&ir, dual));
            let written = Self::devices(&ir, written);
            (built.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)), written)
        })
    }

    /// The device of each body of `ir` that `transpiler` builds.
    fn devices(ir: &Ir, transpiler: Transpiler) -> Vec<(String, DeviceHandle)> {
        let compiled = transpiler.compile(&piperine_parity::compile_cache::CompileCache::shared().settings()).unwrap_or_else(|error| panic!("{error}"));
        ir.bodies()
            .filter_map(|body| Modules::module(&compiled, body.id()).map(|module| (format!("{}", body.id().0), module)))
            .filter_map(|(name, module)| DeviceHandle::create(module, &[]).ok().map(|handle| (name, handle)))
            .collect()
    }

    /// Calls `terms` and `signals` of every device built both ways on the same reads; fails with what differs.
    fn compare(of: &str, dual: &[(String, DeviceHandle)], written: &[(String, DeviceHandle)], responses: &[&str]) -> Vec<(usize, usize)> {
        assert_eq!(dual.len(), written.len(), "{of}: the devices");
        let mut tally = Tally::default();
        let mut declared = Vec::new();
        let mut responses_held = 0;
        for ((body, dual), (_, written)) in dual.iter().zip(written) {
            let shape = written.shape();
            let view = ShapeView::of(shape).expect("a readable shape");
            let frames = FrameLengths::of(&view);
            for k in 0..shape.functions.len() {
                let Some(function) = shape.functions.get(k) else { continue };
                let name = function.name.as_str();
                if name != "terms" && name != "signals" {
                    continue;
                }
                let at = FunctionIndex::at(k as u32);
                let read_lengths = frames.read_lengths_of(at).expect("read lengths").to_vec();
                let write_lengths = frames.write_lengths_of(at).expect("write lengths").to_vec();
                let partials = function.partials.len();
                let every = dual.shape().functions.get(k).map_or(0, |function| function.partials.len());
                if name == "terms" {
                    declared.push((partials, every));
                }
                // the reads of the values of the noise responses
                let held_at_zero: Vec<usize> = view
                    .functions()
                    .nth(k)
                    .into_iter()
                    .flat_map(|(_, specification)| specification.reads.iter().enumerate())
                    .filter(|(_, row)| {
                        let index = row.read.index() as usize;
                        let term = view.terms().nth(index).map(|(_, term)| term.name);
                        row.read.aspect() == Aspect::TermOutput && term.is_some_and(|name| responses.contains(&name))
                    })
                    .map(|(position, _)| position)
                    .collect();
                responses_held += held_at_zero.len() * usize::from(name == "terms");
                let mut reads = Reads(0x9e37_79b9_7f4a_7c15);
                let before = tally.calls;
                for call in 0..Twin::CALLS {
                    let mut cells: Vec<Vec<u8>> = read_lengths.iter().map(|length| reads.cell(*length)).collect();
                    for position in &held_at_zero {
                        cells[*position].fill(0);
                    }
                    for asked in [true, false] {
                        let oracle = Outcome::of(dual, k as u32, &cells, &write_lengths, asked, &held_at_zero);
                        let held = Outcome::of(written, k as u32, &cells, &write_lengths, asked, &held_at_zero);
                        tally.compare(&format!("body {body} {name}{}", if asked { "" } else { " (values alone)" }), call, &oracle, &held);
                    }
                }
                tally.functions += 1;
                println!("{of}: body {body} {name}: {} of {} calls compared, {partials} partials of {every}", tally.calls - before, 2 * Twin::CALLS);
            }
        }
        println!("{of}: {} functions, {} calls compared, {} faulted alike, {} zeros of another sign, {} numbers beside a degenerate one", tally.functions, tally.calls, tally.faulted, tally.signs, tally.degenerate);
        assert!(tally.calls > 0, "{of}: no call compared");
        assert_eq!(responses_held, responses.len(), "{of}: the responses the terms read");
        let first: Vec<&String> = tally.failures.iter().take(20).collect();
        assert!(tally.failures.is_empty(), "{of}: {} differences, the first: {first:#?}", tally.failures.len());
        declared
    }
}

#[test]
fn mos1() {
    Twin { file: "mosfet/mos1/body_bias_forward.msl", top: "BodyBiasForward" }.compare();
}

#[test]
fn mos2() {
    Twin { file: "mosfet/mos2/inverter.msl", top: "Inverter" }.compare();
}

#[test]
fn mos3() {
    Twin { file: "mosfet/mos3/derived_nmos.msl", top: "DerivedNmos" }.compare();
}

#[test]
fn mos6() {
    Twin { file: "mosfet/mos6/body_nmos.msl", top: "BodyNmos" }.compare();
}

#[test]
fn mos9() {
    Twin { file: "mosfet/mos9/derived_nmos.msl", top: "DerivedNmos" }.compare();
}

#[test]
fn vdmos() {
    Twin { file: "mosfet/vdmos/body_diode_recovery.msl", top: "BodyDiodeRecovery" }.compare();
}

#[test]
fn bjt() {
    Twin { file: "bipolar/characteristics/bjt_ce.msl", top: "BjtCe" }.compare();
}

#[test]
fn vbic() {
    let declared = Twin { file: "bipolar/vbic/deck_diffamp_tran.msl", top: "DeckDiffampTran" }.compare();
    // the structure of the model has a fifth of the partials of what its terms read. The rate of each of its 8 `ddt` is
    // the output of its term, so no term defines a rate by a pin of its own, with the partial 1 against that pin. The deck gives
    // neither `icvbe` nor `icvce`, and whether a param is given selects the body (MSL §8.1.2), so `(b, e)` and `(c, e)` are flow
    // branches and not switch ones: each has no equation row (4 and 3 partials) and no flow unknown its flow row reads (1 each), and
    // the flow row of `(b, e)` reads the rate of its overlap charge, which its equation row read before: 8 fewer of each count
    assert!(declared.contains(&(72, 418)) && declared.contains(&(64, 395)), "{declared:?}");
}

#[test]
fn hicum2() {
    Twin { file: "bipolar/hicum2/ac_full.msl", top: "AcFull" }.compare();
}

#[test]
fn diode() {
    Twin { file: "diode/diodes/ac_forward.msl", top: "AcForward" }.compare();
}

#[test]
fn jfet() {
    Twin { file: "jfet/jfet/gate_forward.msl", top: "GateForward" }.compare();
}

#[test]
fn mesfet() {
    Twin { file: "mesfet/mesfet/capacitance_forward.msl", top: "CapacitanceForward" }.compare();
}

#[test]
fn hfet1() {
    Twin { file: "mesfet/hfet1/ac_nhfet.msl", top: "AcNhfet" }.compare();
}

#[test]
fn hfet2() {
    Twin { file: "mesfet/hfet2/charges_switching.msl", top: "ChargesSwitching" }.compare();
}

#[test]
fn mesa() {
    Twin { file: "mesfet/mesa/ac_level2.msl", top: "AcLevel2" }.compare();
}

#[test]
fn bsim1() {
    Twin { file: "bsim/bsim1/body_forward.msl", top: "BodyForward" }.compare();
}

#[test]
fn bsim2() {
    Twin { file: "bsim/bsim2/body_forward.msl", top: "BodyForward" }.compare();
}

#[test]
fn bsim3() {
    Twin { file: "bsim/bsim3/acm11.msl", top: "Acm11" }.compare();
}

#[test]
fn bsim3_v32() {
    Twin { file: "bsim/bsim3_v32/amplifier_accumulation.msl", top: "AmplifierAccumulation" }.compare();
}

#[test]
fn bsim4() {
    Twin { file: "bsim/bsim4_v7/binned_card.msl", top: "BinnedCard" }.compare();
}

#[test]
fn hisim2() {
    let twin = Twin { file: "hisim/smoke_hisim2/nmos_depletion.msl", top: "NmosDepletion" };
    twin.compare();
    twin.compare_without_noise(&["d2.rate", "d3.rate"]);
}

#[test]
fn hisim2_evaluates_its_channel_once_for_its_terms() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-parity/tests/spice/hisim/smoke_hisim2/nmos_depletion.msl");
    let ir = Arc::new(ParityProject::new(&path).elaborate("NmosDepletion").unwrap_or_else(|rejection| panic!("{rejection}")));
    let source = Transpiler::new(ir).expect("transpiles").source().expect("printed");
    let at = |text: &str| source.find(text).unwrap_or_else(|| panic!("no `{text}` in the source"));
    // the device written without its noise responses is the one that has a function for a noise analysis
    let written = &source[at("fn noise_terms(cx_")..];
    let written = &written[written.find("fn terms_partials_block").expect("the written block")..];
    let written = &written[..written.find("fn terms(cx_").expect("the function after the blocks")];
    let calls: Vec<&str> = written.split("hisim2_u3a_u3aevaluate").skip(1).map(|rest| rest.split('(').next().unwrap_or_default()).collect();
    assert_eq!(calls, ["_spartials0"], "the channel with its partials, once");
}

#[test]
fn hisim_hv1() {
    Twin { file: "hisim/smoke_hisim_hv1/nmos_plain.msl", top: "NmosPlain" }.compare();
}

#[test]
fn coupled_lines() {
    Twin { file: "line/coupled/ibm_pair.msl", top: "IbmPair" }.compare();
}

#[test]
fn lossy_line() {
    Twin { file: "line/lossy/inverter_one_line.msl", top: "InverterOneLine" }.compare();
}

#[test]
fn uniform_rc() {
    Twin { file: "line/uniform_rc/diode_hot.msl", top: "DiodeHot" }.compare();
}

#[test]
fn bsim3_soi_pd() {
    Twin { file: "soi/smoke_bsim3_soi_pd/nmos_body_contact.msl", top: "NmosBodyContact" }.compare();
}

#[test]
fn bsim4_soi() {
    Twin { file: "soi/smoke_bsim4_soi/nmos_ac_capmod2.msl", top: "NmosAcCapmod2" }.compare();
}

#[test]
fn soi3() {
    Twin { file: "soi/smoke_soi3/nsoi_body.msl", top: "NsoiBody" }.compare();
}

#[test]
fn switch() {
    Twin { file: "switch/switches/current_closed.msl", top: "CurrentClosed" }.compare();
}

#[test]
fn resistor() {
    Twin { file: "passive/resistor/coefficients_hot.msl", top: "CoefficientsHot" }.compare();
}

#[test]
fn capacitor() {
    Twin { file: "passive/capacitor/charge.msl", top: "Charge" }.compare();
}

#[test]
fn inductor() {
    Twin { file: "passive/inductor/diode_recovery.msl", top: "DiodeRecovery" }.compare();
}

#[test]
fn waveform_source() {
    Twin { file: "source/waveform/amplitude_modulated.msl", top: "AmplitudeModulated" }.compare();
}

#[test]
fn behavioral_source() {
    Twin { file: "source/behavioral/multiplier.msl", top: "Multiplier" }.compare();
}

#[test]
fn controlled_source() {
    Twin { file: "controlled/linear/cccs.msl", top: "Cccs" }.compare();
}

/// `x^e` at `x = 0` is 0 for every `e > 0`, and `x^e ln x` goes to 0 with it where `0 * ln 0` is NaN: the power of base 0
/// by a moving exponent, and by both, has the slope of its base alone. A NaN would zero every partial of the sum.
#[test]
fn a_power_of_base_zero_has_no_tangent_by_its_exponent() {
    let source = "module M(a: Electrical, b: Electrical) { } analog for M { let zero = v(a, b) * 0.0; i(a, b) +> zero.powf(v(a, b) + 2.2) + v(a, b).powf(v(a, b) + 1.0); } module Top() { signal s: Electrical; signal t: Electrical; let m = M { }(s, t); }";
    let ir = Arc::new(SourceElaboration::ir(source, "Top"));
    for dual in [true, false] {
        let transpiler = Transpiler::new(ir.clone()).expect("transpiles");
        let transpiler = if dual { transpiler.with_dual_partials() } else { transpiler };
        let compiled = transpiler.compile(&piperine_parity::compile_cache::CompileCache::shared().settings()).unwrap_or_else(|error| panic!("{error}"));
        let body = ir.bodies().find(|body| body.name() == "M").expect("the body M").id();
        let handle = DeviceHandle::create(Modules::module(&compiled, body).expect("M has a module"), &[]).unwrap_or_else(|error| panic!("{error}"));
        let shape = handle.shape();
        let view = ShapeView::of(shape).expect("a readable shape");
        let k = (0..shape.functions.len()).find(|k| shape.functions.get(*k).is_some_and(|function| function.name.as_str() == "terms")).expect("terms");
        let frames = FrameLengths::of(&view);
        let at = FunctionIndex::at(k as u32);
        let reads: Vec<Vec<u8>> = frames.read_lengths_of(at).expect("read lengths").iter().map(|length| vec![0u8; *length]).collect();
        let write_lengths = frames.write_lengths_of(at).expect("write lengths").to_vec();
        let outcome = Outcome::of(&handle, k as u32, &reads, &write_lengths, true, &[]);
        assert_eq!(outcome.fault, None, "dual {dual}");
        let slopes: Vec<f64> = outcome.partials.into_values().filter(|partial| *partial != 0.0).collect();
        assert!(!slopes.is_empty() && slopes.iter().all(|slope| slope.abs() == 1.0), "dual {dual}: {slopes:?}");
    }
}

/// The forms a person may write in an `analog` block, one body each, over `v(a, b)`: loops (by a range, by an iterator, a
/// `while`, with a `break`, nested), iterator adaptors, closures, arrays, structs and `match`, with statements of a loop
/// that move with the probes and ones that do not.
const USER_FORMS: [&str; 26] = [
    "i(a, b) +> add([v(a, b), v(a, b) * 2.0].iter());",
    "i(a, b) +> [v(a, b), 1.0].iter().rev().map(|x: f64| x * v(a, b)).sum();",
    "i(a, b) +> total(0u32..4u32, v(a, b)) + (add([1.0, 2.0].iter()) + [1.0, 2.0].iter().sum()) * v(a, b);",
    "let s = 0.0; for k in 0..4u32 { s += 1.0; } i(a, b) +> s * v(a, b);",
    "let s = 0.0; for k in (0..4u32).map(|j: u32| j + 1) { s += v(a, b) * (k as f64); } i(a, b) +> s;",
    "let s = 0.0; let t = 0.0; for k in 0..4u32 { s += 1.0; t += v(a, b) * s; } i(a, b) +> s * v(a, b) + t;",
    "let s = 0.0; for x in [v(a, b), v(a, b) * 3.0] { s += x * x; } i(a, b) +> s;",
    "let s = 0.0; for x in [1.0, 2.0] { s += x; } i(a, b) +> s * v(a, b);",
    "let s = 0.0; for (k, x) in [1.0, 2.0].iter().enumerate() { s += x * (k as f64); } i(a, b) +> s * v(a, b) + v(a, b);",
    "let s = 0.0; for (x, y) in [v(a, b), 2.0].iter().zip([3.0, v(a, b)].iter()) { s += x * y; } i(a, b) +> s;",
    "i(a, b) +> (0..3u32).map(|k: u32| v(a, b) * (k as f64)).fold(0.0, |acc: f64, x: f64| acc + x);",
    "i(a, b) +> [v(a, b), 4.0].iter().filter(|x: f64| x > 0.0).map(|x: f64| x * x).sum();",
    "let f = |x: f64| x * v(a, b); i(a, b) +> f(2.0) + f(v(a, b));",
    "let c = |x: f64| { let s = 0.0; for k in 0..3u32 { s += x; } s }; i(a, b) +> c(1.0) * v(a, b) + c(v(a, b));",
    "let t = [v(a, b), 2.0 * v(a, b)]; t[1] = t[0] * t[1]; i(a, b) +> t[0] + t[1];",
    "let s = [0.0; 3]; for k in 0..3u32 { s[k] = k as f64; } i(a, b) +> (s[0] + s[2]) * v(a, b);",
    "let p = P { g: v(a, b), h: 2.0 }; p.g = p.g * p.h; i(a, b) +> p.g;",
    "let p = P { g: 0.0, h: 1.0 }; for k in 0..3u32 { p.g += 2.0; } i(a, b) +> p.g * v(a, b);",
    "let m = match v(a, b) > 0.0 { true => v(a, b) * 2.0, false => 0.0 }; i(a, b) +> m;",
    "let s = match 2u32 { 2u32 => { let q = 0.0; for k in 0..3u32 { q += 1.0; } q }, _ => 0.0 }; i(a, b) +> s * v(a, b);",
    "let s = 0.0; let k = 0u32; while k < 3u32 { s += v(a, b) + 1.0; k += 1u32; } i(a, b) +> s;",
    "let s = 0.0; for k in 0..4u32 { if k > 1u32 { break; } s += 1.0; } i(a, b) +> s * v(a, b);",
    "let s = 0.0; if v(a, b) > 0.0 { for k in 0..4u32 { s += 1.0; } } i(a, b) +> s * v(a, b);",
    "let y = { let s = 0.0; for k in 0..4u32 { s += 1.0; } s }; i(a, b) +> y * v(a, b);",
    "let s = 0.0; for k in 0..3u32 { for j in 0..2u32 { s += 1.0; } } i(a, b) +> s * v(a, b);",
    "let s = 0.0; for k in 0..4u32 { if v(a, b) * (k as f64) > 1.0 { break; } s += v(a, b); } i(a, b) +> s;",
];

#[test]
fn the_forms_a_person_writes_build_with_written_partials_that_are_the_dual_ones() {
    let modules: String = USER_FORMS.iter().enumerate().map(|(k, body)| format!("module M{k}(a: Electrical, b: Electrical) {{ }}\nanalog for M{k} {{ {body} }}\n")).collect();
    let instances: String = (0..USER_FORMS.len()).map(|k| format!("    signal s{k}: Electrical;\n    let m{k} = M{k} {{ }}(s{k}, gnd);\n")).collect();
    let items = "struct P { g: f64, h: f64 }\nfn add(i: Iterator<f64>) -> f64 { i.sum() }\nfn total(r: Range<u32>, x: f64) -> f64 { let n = 0.0; for i in r { n += x * (i as f64); } n }\n";
    let source = format!("{items}{modules}module Top() {{\n{instances}}}\n");
    let ir = Arc::new(SourceElaboration::ir(&source, "Top"));
    let (dual, written) = Built::both(ir);
    Built::compare("the forms", &dual, &written, &[]);
}

/// One form for a kind of read a block can be differentiated by: the module it is, and the path the partials go through.
struct ReadKind {
    name: &'static str,
    ports: &'static str,
    body: &'static str,
    analog: &'static str,
}

impl ReadKind {
    /// Every kind: a net, a branch flow, a limited value, the output of a term, an explicit node, a history, a switch
    /// branch, a noise response, an AC stimulus and a param of a build with gradients. Each value is a product, so no
    /// partial of it is a constant two sides could agree on by chance.
    const ALL: [ReadKind; 10] = [
        ReadKind { name: "net", ports: "a: Electrical, b: Electrical", body: "", analog: "i(a, b) +> v(a, b) * v(a, b);" },
        ReadKind { name: "branch_flow", ports: "a: Electrical, b: Electrical", body: "", analog: "v(a, b) +> 2.0 * i(a, b) * i(a, b) + 1.0;" },
        ReadKind { name: "limited_value", ports: "a: Electrical, b: Electrical", body: "", analog: "let u = limit(a, |new, old| new, 0.5); i(a, b) +> u * u;" },
        ReadKind { name: "term_output", ports: "a: Electrical, b: Electrical", body: "signal q: Charge;", analog: "charge(q) +> v(a, b) * v(a, b); let w = ddt(q); i(a, b) +> w * w;" },
        ReadKind { name: "explicit_node", ports: "a: Electrical, b: Electrical", body: "signal q: VSignal;", analog: "v(q) +> v(a, b) * v(a, b); i(a, b) +> v(q) * v(q);" },
        ReadKind { name: "history", ports: "a: Electrical, b: Electrical", body: "signal p: Tracked;", analog: "potential(p) +> v(a, b) * v(a, b); let s = idt(v(a, b) * v(a, b), 0.0); let d = delay(p, 1.0e-9); i(a, b) +> s * s * v(a, b) + d * d;" },
        ReadKind { name: "switch_branch", ports: "a: Electrical, b: Electrical, c: Electrical", body: "held: bool = true;", analog: "if held { v(a, b) +> 2.0 * i(a, b) * i(a, b) + v(c, b) * v(c, b); } else { i(a, b) +> v(a, b) * v(a, b); }" },
        ReadKind { name: "noise_response", ports: "a: Electrical, b: Electrical", body: "", analog: "i(a, b) +> v(a, b) * v(a, b) * (1.0 + white_noise(1.0e-18));" },
        ReadKind { name: "stimulus", ports: "a: Electrical, b: Electrical", body: "", analog: "i(a, b) +> v(a, b) * v(a, b) * (1.0 + ac_stim(1.0));" },
        ReadKind { name: "param", ports: "a: Electrical, b: Electrical", body: "g: f64 = 2.0;", analog: "i(a, b) +> g * g * v(a, b) * v(a, b);" },
    ];

    fn source() -> String {
        let modules: String = Self::ALL.iter().map(|kind| format!("module {0}({1}) {{ {2} }}\nanalog for {0} {{ {3} }}\n", kind.name, kind.ports, kind.body, kind.analog)).collect();
        let instances: String = Self::ALL
            .iter()
            .map(|kind| {
                let pins = kind.ports.split(',').count();
                let nodes: Vec<String> = (0..pins).map(|pin| format!("{}_{pin}", kind.name)).collect();
                let signals: String = nodes.iter().map(|node| format!("    signal {node}: Electrical;\n")).collect();
                format!("{signals}    let m_{0} = {0} {{ }}({1});\n", kind.name, nodes.join(", "))
            })
            .collect();
        format!("{modules}module Top() {{\n{instances}}}\n")
    }

    /// The aspects of the reads some partial of `terms` or `signals` of `handle` is not 0 against, on drawn reads.
    fn moving(handle: &DeviceHandle) -> BTreeSet<String> {
        let shape = handle.shape();
        let view = ShapeView::of(shape).expect("a readable shape");
        let frames = FrameLengths::of(&view);
        let mut aspects = BTreeSet::new();
        for (k, (_, specification)) in view.functions().enumerate() {
            if specification.name != "terms" && specification.name != "signals" {
                continue;
            }
            let at = FunctionIndex::at(k as u32);
            let read_lengths = frames.read_lengths_of(at).expect("read lengths").to_vec();
            let write_lengths = frames.write_lengths_of(at).expect("write lengths").to_vec();
            let mut reads = Reads(0x9e37_79b9_7f4a_7c15);
            for _ in 0..Twin::CALLS {
                let cells: Vec<Vec<u8>> = read_lengths.iter().map(|length| reads.cell(*length)).collect();
                let outcome = Outcome::of(handle, k as u32, &cells, &write_lengths, true, &[]);
                for (partial, _) in outcome.partials.iter().filter(|(_, value)| value.is_finite() && **value != 0.0) {
                    let aspect = specification.reads[partial[2] as usize].read.aspect();
                    aspects.insert(format!("{} {aspect:?}", specification.name));
                }
            }
        }
        aspects
    }
}

#[test]
fn each_kind_of_read_has_partials_that_are_the_dual_ones_and_not_all_0() {
    // the host reads every `let` and explicit node: the function of the readouts exists, with its partials
    let read = SourceElaboration::ir(&ReadKind::source(), "Top");
    let every: Vec<(BodyId, usize)> = read.bodies().flat_map(|body| (0..body.observables().len()).map(move |at| (body.id(), at))).collect();
    let ir = Arc::new(read.with_observed(&every));
    let params: Vec<(InstanceId, u32)> = vec![(ir.instance_at("Top.m_param").expect("the instance of the param form").id(), 0)];
    let build = |dual: bool| {
        let transpiler = Transpiler::differentiated(ir.clone(), GradientReads::of(&ir, &params)).expect("transpiles");
        let transpiler = if dual { transpiler.with_dual_partials() } else { transpiler };
        Built::devices(&ir, transpiler)
    };
    let (dual, written) = (build(true), build(false));
    Built::compare("the kinds of read", &dual, &written, &[]);
    for (body, handle) in &written {
        let name = ir.bodies().find(|b| format!("{}", b.id().0) == *body).expect("the body").name().to_string();
        let moving = ReadKind::moving(handle);
        println!("{name}: {moving:?}");
        assert!(moving.iter().any(|aspect| aspect.starts_with("terms ")), "{name}: every partial of the terms is 0");
        assert!(name != "explicit_node" || moving.iter().any(|aspect| aspect.starts_with("signals ")), "{name}: every partial of the explicit node is 0");
    }
}
