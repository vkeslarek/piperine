//! The worked examples of abi.md §11.1 to §11.6 as fixtures: each device, called through
//! `RawDeviceType::implemented_by::<D>` and `caller::DeviceHandle`, produces the values and partials its
//! text states at one hand-computed point, the flip-flop and the comparator
//! commit what they state, every shape passes the validator, and every function
//! with a partial passes the finite-difference verifier.

use std::sync::OnceLock;

use piperine_device_fixtures::circuit::{Capacitor, Resistor};
use piperine_device_fixtures::digital::DataFlipFlop;
use piperine_device_fixtures::examples::{DigitalToAnalog, LimitingDiode, ShapeParts};
use piperine_device_fixtures::mixed_design::Comparator;
use piperine_abi::caller::{RequestedCommit, DeviceHandle};
use piperine_abi::device::ReactionOutcome;
use piperine_abi::layout::{HIGH, LOW};
use piperine_abi::raw::{RawDeviceType, status};
use piperine_abi::shape::frame_lengths::FrameLengths;
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::view::ShapeView;
use piperine_abi::validate::Validator;
use piperine_abi::verify::VerifyVerdict;

static M_RESISTOR: OnceLock<RawDeviceType> = OnceLock::new();
static M_DIODE: OnceLock<RawDeviceType> = OnceLock::new();
static M_CAPACITOR: OnceLock<RawDeviceType> = OnceLock::new();
static M_FLIP_FLOP: OnceLock<RawDeviceType> = OnceLock::new();
static M_COMPARATOR: OnceLock<RawDeviceType> = OnceLock::new();
static M_DAC: OnceLock<RawDeviceType> = OnceLock::new();

/// The commits a reaction made: (commit site, offset, bytes, after).
type Commits = Vec<(u32, u32, Vec<u8>, f64)>;

// Diode point: is = 1e-14, n = 1, cj0 = 1e-12, T = 300 K, so nvt = 0.025851999786435535 V
// and vcrit = 0.7299118350988295 V (computed by hand from K_B, Q).
const IS: f64 = 1e-14;
const CJ: f64 = 1e-12;
const T: f64 = 300.0;
const NVT: f64 = 0.025851999786435535;

#[test]
fn worked_examples_produce_their_stated_values() {
    let [m_r, m_d, m_c, m_ff, m_cmp, m_dac] = ExampleChecks::modules();

    // 11.1: i = v / r at v = 1.5 V, r = 1 kΩ.
    let r = DeviceHandle::create(m_r, &[]).unwrap();
    let (out, jac) = ExampleChecks::eval(&r, 0, &[ExampleChecks::real_bytes(1.2), ExampleChecks::real_bytes(-0.3), ExampleChecks::real_bytes(1e3)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 1.5e-3, "resistor i");
    assert_eq!(jac, [1e-3, -1e-3, -1.5e-6]);

    // 11.2 fn 0: v = 0.8 above vcrit, LAST = 0.6 held (AGE 1, not STATIC): limited to
    // 0.6 + nvt·ln(1 + 0.2/nvt) = 0.6560340016200957.
    let d = DeviceHandle::create(m_d, &[]).unwrap();
    let (out, jac) = ExampleChecks::eval(&d, 0, &[ExampleChecks::real_bytes(0.8), ExampleChecks::real_bytes(0.0), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(T), ExampleChecks::real_bytes(0.6), vec![1], vec![0]]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 0.8, "diode PROPOSED");
    ExampleChecks::close(ExampleChecks::as_real(&out[1]), 0.6560340016200957, "diode LIMITED");
    assert_eq!(jac, [1.0, -1.0]);
    // AGE 0: the seed is vcrit, and 0.8 is limited from it.
    let (out, _) = ExampleChecks::eval(&d, 0, &[ExampleChecks::real_bytes(0.8), ExampleChecks::real_bytes(0.0), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(T), ExampleChecks::real_bytes(0.6), vec![0], vec![0]]);
    let from_vcrit = 0.7299118350988295 + NVT * (1.0 + (0.8 - 0.7299118350988295) / NVT).ln();
    ExampleChecks::close(ExampleChecks::as_real(&out[1]), from_vcrit, "diode LIMITED from the seed");
    // fn 1 at vd = 0.65: id = 8.308438347670988e-4, qj = cj·vd.
    let (out, jac) = ExampleChecks::eval(&d, 1, &[ExampleChecks::real_bytes(0.65), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(CJ), ExampleChecks::real_bytes(T), ExampleChecks::real_bytes(0.0), ExampleChecks::real_bytes(0.0)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 8.308438347670988e-4, "diode id");
    ExampleChecks::close(ExampleChecks::as_real(&out[1]), 0.65e-12, "diode qj");
    ExampleChecks::close(jac[0], 0.03213847445616335, "diode gd");
    assert_eq!(&jac[1..], [CJ, 1.0, 1.0]);
    // fn 2 shot, fn 3 flicker at 1 kHz, fn 4 the watch gd.
    let (out, _) = ExampleChecks::eval(&d, 2, &[ExampleChecks::real_bytes(0.65), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(T)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 2.662317157133605e-22, "diode shot PSD");
    let (out, _) = ExampleChecks::eval(&d, 3, &[ExampleChecks::real_bytes(0.65), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(T), ExampleChecks::real_bytes(1e3)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 8.308438347670988e-23, "diode flicker PSD");
    let (out, _) = ExampleChecks::eval(&d, 4, &[ExampleChecks::real_bytes(0.65), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(T)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 0.03213847445616335, "diode W0 gd");

    // 11.3: q = c·v at c = 2 nF, v = 0.6 V.
    let c = DeviceHandle::create(m_c, &[]).unwrap();
    let (out, jac) = ExampleChecks::eval(&c, 0, &[ExampleChecks::real_bytes(0.7), ExampleChecks::real_bytes(0.1), ExampleChecks::real_bytes(2e-9)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 1.2e-9, "capacitor q");
    ExampleChecks::close(jac[2], 0.6, "capacitor dq/dc");
    assert_eq!(&jac[..2], [2e-9, -2e-9]);

    // 11.4: a rising, changed clock fires `rise`; anything else does not.
    let mut ff = DeviceHandle::create(m_ff, &[]).unwrap();
    let (out, _) = ExampleChecks::eval(&ff, 0, &[HIGH.to_vec(), LOW.to_vec(), vec![1]]);
    assert_eq!(out[0], [1]);
    for (now, prev, changed) in [(HIGH, LOW, 0u8), (LOW, HIGH, 1), (HIGH, HIGH, 1)] {
        let (out, _) = ExampleChecks::eval(&ff, 0, &[now.to_vec(), prev.to_vec(), vec![changed]]);
        assert_eq!(out[0], [0], "{now:?} after {prev:?}, changed {changed}");
    }
    // q <- d at the next microstep.
    assert_eq!(ExampleChecks::react(&mut ff, 0, &[HIGH.to_vec()]), (ReactionOutcome::Continue, vec![(0, 0, HIGH.to_vec(), 0.0)]));
    assert_eq!(ExampleChecks::react(&mut ff, 0, &[LOW.to_vec()]), (ReactionOutcome::Continue, vec![(0, 0, LOW.to_vec(), 0.0)]));

    // 11.5: W0 = inp − inn, W1 = −W0; `up` commits HIGH, `down` LOW.
    let mut cmp = DeviceHandle::create(m_cmp, &[]).unwrap();
    let (out, jac) = ExampleChecks::eval(&cmp, 0, &[ExampleChecks::real_bytes(0.3), ExampleChecks::real_bytes(0.1)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 0.2, "comparator W0");
    ExampleChecks::close(ExampleChecks::as_real(&out[1]), -0.2, "comparator W1");
    assert_eq!(jac, [1.0, -1.0, -1.0, 1.0]);
    assert_eq!(ExampleChecks::react(&mut cmp, 0, &[]), (ReactionOutcome::Continue, vec![(0, 0, HIGH.to_vec(), 0.0)]));
    assert_eq!(ExampleChecks::react(&mut cmp, 1, &[]), (ReactionOutcome::Continue, vec![(0, 0, LOW.to_vec(), 0.0)]));

    // 11.6: code 128 of 255 against vref 2 V: T0 = f, T1 = v(out) − k·vref.
    let dac = DeviceHandle::create(m_dac, &[]).unwrap();
    let k = 128.0 / 255.0;
    let (out, jac) = ExampleChecks::eval(&dac, 0, &[vec![128], ExampleChecks::real_bytes(0.4), ExampleChecks::real_bytes(1e-3), ExampleChecks::real_bytes(2.0)]);
    ExampleChecks::close(ExampleChecks::as_real(&out[0]), 1e-3, "dac T0");
    ExampleChecks::close(ExampleChecks::as_real(&out[1]), -0.6039215686274509, "dac T1");
    assert_eq!(jac, [1.0, 1.0, -k]);
}

#[test]
fn worked_examples_pass_validation() {
    for m in ExampleChecks::modules() {
        let proto = m.default_shape();
        assert_eq!(Validator::check(proto), Ok(()), "prototype of {}", m.name().as_str());
        let h = DeviceHandle::create(m, &[]).unwrap_or_else(|e| panic!("create {}: {e}", m.name().as_str()));
        assert_eq!(Validator::check(h.shape()), Ok(()), "shape of {}", m.name().as_str());
    }
}

#[test]
fn worked_examples_pass_the_partials_verifier() {
    let [m_r, m_d, m_c, _, m_cmp, m_dac] = ExampleChecks::modules();
    let cases: [(&'static RawDeviceType, u32, Vec<Vec<u8>>); 6] = [
        (m_r, 0, vec![ExampleChecks::real_bytes(1.2), ExampleChecks::real_bytes(-0.3), ExampleChecks::real_bytes(1e3)]),
        // fn 0 where no limit is active: 0.62 against LAST 0.6 is within 2·nvt.
        (m_d, 0, vec![ExampleChecks::real_bytes(0.62), ExampleChecks::real_bytes(0.0), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(T), ExampleChecks::real_bytes(0.6), vec![1], vec![0]]),
        (m_d, 1, vec![ExampleChecks::real_bytes(0.65), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(CJ), ExampleChecks::real_bytes(T), ExampleChecks::real_bytes(0.0), ExampleChecks::real_bytes(0.0)]),
        (m_c, 0, vec![ExampleChecks::real_bytes(0.7), ExampleChecks::real_bytes(0.1), ExampleChecks::real_bytes(2e-9)]),
        (m_cmp, 0, vec![ExampleChecks::real_bytes(0.3), ExampleChecks::real_bytes(0.1)]),
        (m_dac, 0, vec![vec![128], ExampleChecks::real_bytes(0.4), ExampleChecks::real_bytes(1e-3), ExampleChecks::real_bytes(2.0)]),
    ];
    for (m, k, point) in cases {
        let h = DeviceHandle::create(m, &[]).unwrap();
        assert_eq!(VerifyVerdict::of_partials(&h, k, &point, 1e-6), Ok(VerifyVerdict::Exact), "{} fn {k}", m.name().as_str());
    }
    // The diode's limiter at an active point is skipped, not compared.
    let d = DeviceHandle::create(m_d, &[]).unwrap();
    let active = vec![ExampleChecks::real_bytes(0.8), ExampleChecks::real_bytes(0.0), ExampleChecks::real_bytes(IS), ExampleChecks::real_bytes(1.0), ExampleChecks::real_bytes(T), ExampleChecks::real_bytes(0.6), vec![1], vec![0]];
    assert_eq!(VerifyVerdict::of_partials(&d, 0, &active, 1e-6), Ok(VerifyVerdict::Skipped { limit: 0 }));
}

/// The checks over the worked examples.
pub struct ExampleChecks;

impl ExampleChecks {
    /// The modules helper `modules`.
    fn modules() -> [&'static RawDeviceType; 6] {
        [
            ShapeParts::module_of::<Resistor>(&M_RESISTOR, "Resistor"),
            ShapeParts::module_of::<LimitingDiode>(&M_DIODE, "Diode"),
            ShapeParts::module_of::<Capacitor>(&M_CAPACITOR, "Capacitor"),
            ShapeParts::module_of::<DataFlipFlop>(&M_FLIP_FLOP, "FlipFlop"),
            ShapeParts::module_of::<Comparator>(&M_COMPARATOR, "Comparator"),
            ShapeParts::module_of::<DigitalToAnalog>(&M_DAC, "Dac"),
        ]
    }

    /// The bytes of one read.
    fn real_bytes(v: f64) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }

    /// Calls function `k` with every partial seeded; returns each write's bytes and `jac`.
    fn eval(h: &DeviceHandle, k: u32, reads: &[Vec<u8>]) -> (Vec<Vec<u8>>, Vec<f64>) {
        let func = *h.shape().functions.get(k as usize).expect("the function exists");
        let view = ShapeView::of(h.shape()).expect("the view reads the shape");
        let lengths = FrameLengths::of(&view);
        let lens = lengths.write_lengths_of(FunctionIndex::at(k)).expect("the function has writes");
        let mut out: Vec<Vec<u8>> = lens.iter().map(|n| vec![0u8; *n]).collect();
        let n = func.partials.len();
        let mut jac = vec![0.0; n];
        let input: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let mut outs: Vec<&mut [u8]> = out.iter_mut().map(Vec::as_mut_slice).collect();
        h.evaluate(k, &input, &mut outs, &vec![1; n], &mut jac).expect("eval");
        (out, jac)
    }

    /// The as f64 helper `as_f64`.
    fn as_real(b: &[u8]) -> f64 {
        f64::from_le_bytes(b[..8].try_into().unwrap())
    }

    /// `got` equals `want` to 1e-12 relative.
    fn close(got: f64, want: f64, what: &str) {
        assert!((got - want).abs() <= 1e-12 * want.abs().max(f64::MIN_POSITIVE), "{what}: {got} != {want}");
    }

    /// Runs reaction `k`; returns its flow and its commits.
    fn react(h: &mut DeviceHandle, k: u32, reads: &[Vec<u8>]) -> (ReactionOutcome, Commits) {
        let mut seen = Vec::new();
        let mut sink = |c: RequestedCommit<'_>| {
            seen.push((c.commit_site, c.offset, c.bytes.to_vec(), c.after));
            status::OK
        };
        let input: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let flow = h.react(k, &input, &mut sink).expect("react");
        (flow, seen)
    }
}
