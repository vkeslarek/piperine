//! The generic `extern "C"` thunks over a Rust `Device`: the pointers of `module::<D>`
//! call the device, `destroy` drops it and releases its shape, a panic or a
//! `Fault` is a `FAULT` with its message in the note and no unwinding,
//! `cx.commit` reaches `Host.commit` once, `Flow::Finish` is `FINISH`, a value
//! for a non-param pin is refused, and `library` fills its header. The
//! raw-pointer calls here stand in for a solver.

use std::cell::{Cell as StdCell, RefCell};
use std::ffi::c_void;
use std::sync::{Arc, OnceLock, Weak};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{self, Bytes, CallModule, CallValue, Created, DeviceType, Host, List, MINOR, NOTE_TEXT, Note, RawShape, status};
use piperine_abi::shape::ShapeBuffer;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};
use piperine_abi::thunk::library;
use piperine_device_fixtures::examples::ShapeParts;

thread_local! {
    static EVALS: StdCell<usize> = const { StdCell::new(0) };
    static DROPS: StdCell<usize> = const { StdCell::new(0) };
    static LAST_SHAPE: RefCell<Weak<ShapeBuffer>> = const { RefCell::new(Weak::new()) };
}

const GAIN_DEFAULT: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 0x40];

struct Probe {
    gain: f64,
}

impl Drop for Probe {
    fn drop(&mut self) {
        DROPS.with(|d| d.set(d.get() + 1));
    }
}

impl DeviceImplementation for Probe {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ProbeCalls::probe_shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        let gain = values.real(DiscretePinIndex::at(0)).unwrap_or(2.0);
        if gain < 0.0 {
            panic!("negative gain {gain}");
        }
        let shape = ProbeCalls::probe_shape();
        LAST_SHAPE.with(|w| *w.borrow_mut() = Arc::downgrade(shape.present()));
        Ok((Probe { gain }, shape))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        EVALS.with(|n| n.set(n.get() + 1));
        match function.position() {
            0 => {
                let (x, g) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
                assert_eq!(g, self.gain, "the solver seeds the param net with the created value");
                frame.write(WritePosition::at(0), &(g * x))?;
                frame.partials(&[g, x])
            }
            1 => panic!("probe panicked on purpose"),
            _ => Err(Fault::new(77, ProbeCalls::long_message())),
        }
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        match reaction.position() {
            0 => {
                let level = if frame.read::<f64>(ReadPosition::at(0))? > 0.0 { HIGH } else { LOW };
                frame.commit_site(CommitSiteIndex::at(0)).commit(&level, 1e-9)?;
                Ok(ReactionOutcome::Continue)
            }
            1 => {
                frame.commit_site(CommitSiteIndex::at(0)).fire(0.0)?;
                Ok(ReactionOutcome::Continue)
            }
            _ => Ok(ReactionOutcome::Finish),
        }
    }
}

/// What the recording host saw: (statement, offset, len, bytes, after).
type Seen = Vec<(u32, u32, u32, Vec<u8>, f64)>;

struct Recorder {
    seen: Seen,
    answer: u32,
}

unsafe extern "C" fn record(data: *mut c_void, statement: u32, offset: u32, len: u32, bytes: *const u8, after: f64) -> u32 {
    // SAFETY: `data` is the `Recorder` passed as `host_data` by `react_with`.
    let rec = unsafe { &mut *data.cast::<Recorder>() };
    // SAFETY: ABI §2 entry 6: `bytes` holds `len` bytes.
    let b = if len == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(bytes, len as usize) }.to_vec() };
    rec.seen.push((statement, offset, len, b, after));
    rec.answer
}

unsafe extern "C" fn refuse_element(_: *mut c_void, _: u32, _: u64, _: u32, _: u32, _: *const u8, _: f64) -> u32 {
    status::FAULT
}

static GAIN_3: [u8; 8] = [0, 0, 0, 0, 0, 0, 0x08, 0x40]; // 3.0f64
static GAIN_NEG: [u8; 8] = [0, 0, 0, 0, 0, 0, 0xF0, 0xBF]; // -1.0f64

#[test]
fn module_pointers_call_the_device() {
    assert_eq!(f64::from_le_bytes(GAIN_3), 3.0);
    let m = DeviceType::implemented_by::<Probe>("probe");
    assert_eq!(m.name().as_str(), "probe");
    assert_eq!(m.prototype_pointer(), Probe::default_shape().raw() as *const RawShape);
    assert!(m.data().is_null());

    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[ProbeCalls::gain_value(&GAIN_3)], &mut note);
    assert_eq!(inst.status, status::OK, "{}", ProbeCalls::note_text(&note));
    assert!(!inst.instance.is_null() && !inst.shape.is_null());
    // SAFETY: a created shape lives until the instance is destroyed.
    let shape = unsafe { &*inst.shape };
    assert_eq!(shape.functions.len(), 3);

    let before = EVALS.with(StdCell::get);
    let x = 2.0f64.to_le_bytes();
    let (s, out, jac) = ProbeCalls::eval_with(&m, &inst, 0, &[&x, &GAIN_3], &mut note);
    assert_eq!(s, status::OK);
    assert_eq!(f64::from_le_bytes(out), 6.0, "gain * x");
    assert_eq!(jac, [3.0, 2.0], "d/dx = gain, d/dgain = x");
    assert_eq!(EVALS.with(StdCell::get), before + 1, "one call reaches the device once");

    let drops = DROPS.with(StdCell::get);
    ProbeCalls::destroy(&m, &inst);
    assert_eq!(DROPS.with(StdCell::get), drops + 1);
}

#[test]
fn destroy_drops_the_device_and_releases_the_shape() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let drops = DROPS.with(StdCell::get);
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    assert_eq!(inst.status, status::OK);
    let shape = LAST_SHAPE.with(|w| w.borrow().clone());
    assert_eq!(shape.strong_count(), 1, "the instance holds its shape");
    assert_eq!(shape.upgrade().map(|s| s.as_raw()), Some(inst.shape));
    ProbeCalls::destroy(&m, &inst);
    assert_eq!(DROPS.with(StdCell::get), drops + 1, "destroy drops the device");
    assert_eq!(shape.strong_count(), 0, "and releases the shape");
    assert!(shape.upgrade().is_none());
}

#[test]
fn a_panic_is_a_fault_with_its_message() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let (s, _, _) = ProbeCalls::eval_with(&m, &inst, 1, &[], &mut note);
    assert_eq!(s, status::FAULT);
    assert!(ProbeCalls::note_text(&note).contains("probe panicked on purpose"), "{}", ProbeCalls::note_text(&note));

    // A panic in `create` is a FAULT too, with no instance.
    let mut note = ProbeCalls::empty_note();
    let failed = ProbeCalls::create_with(&m, &[ProbeCalls::gain_value(&GAIN_NEG)], &mut note);
    assert_eq!(failed.status, status::FAULT);
    assert!(failed.instance.is_null() && failed.shape.is_null());
    assert!(ProbeCalls::note_text(&note).contains("negative gain -1"), "{}", ProbeCalls::note_text(&note));
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn a_fault_carries_its_code_and_a_cut_message() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let msg = ProbeCalls::long_message();
    assert_eq!(msg.len(), 300);
    assert!(!msg.is_char_boundary(248), "the cut falls inside `é`");
    let (s, _, _) = ProbeCalls::eval_with(&m, &inst, 2, &[], &mut note);
    assert_eq!(s, status::FAULT);
    assert_eq!(note.code, 77);
    assert_eq!(note.len, 247, "cut back to the character boundary below 248");
    assert_eq!(ProbeCalls::note_text(&note), "a".repeat(247));
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn commit_reaches_the_host_once() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let x = 0.5f64.to_le_bytes();
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 0, &[&x], status::OK, &mut note);
    assert_eq!(s, status::OK);
    assert_eq!(seen, [(0, 0, 1, HIGH.to_vec(), 1e-9)], "statement 0, offset 0, one byte, after");
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn an_event_statement_commits_zero_bytes() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 1, &[], status::OK, &mut note);
    assert_eq!(s, status::OK);
    assert_eq!(seen, [(0, 0, 0, vec![], 0.0)]);
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn a_refused_commit_is_an_error() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let x = (-1.0f64).to_le_bytes();
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 0, &[&x], status::FAULT, &mut note);
    assert_eq!(seen.len(), 1, "the host was asked once");
    assert_eq!(s, status::FAULT, "the reaction propagated the refusal");
    assert_eq!(note.code, status::FAULT, "the note carries the host's status");
    assert!(ProbeCalls::note_text(&note).contains("statement 0"), "{}", ProbeCalls::note_text(&note));
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn finish_is_a_status() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 2, &[], status::OK, &mut note);
    assert_eq!(s, status::FINISH);
    assert!(seen.is_empty());
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn a_value_for_a_non_param_pin_is_refused() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    for pin in [1u32, 99] {
        let mut note = ProbeCalls::empty_note();
        let value = CallValue { pin, bytes: Bytes::from_static(&GAIN_3) };
        let created = ProbeCalls::create_with(&m, &[value], &mut note);
        assert_eq!(created.status, status::FAULT);
        assert!(created.instance.is_null());
        assert!(ProbeCalls::note_text(&note).contains(&format!("pin {pin}")), "{}", ProbeCalls::note_text(&note));
    }
}

#[test]
fn library_fills_its_header() {
    static MODULES: OnceLock<[CallModule; 1]> = OnceLock::new();
    let modules = MODULES.get_or_init(|| [DeviceType::implemented_by::<Probe>("probe")]);
    let lib = library("probes", "test", modules);
    assert_eq!(lib.size as usize, size_of::<piperine_abi::raw::Library>());
    assert_eq!(lib.minor, MINOR);
    assert_eq!((lib.name.as_str(), lib.build.as_str()), ("probes", "test"));
    assert_eq!(lib.modules.iter().map(|m| m.name().as_str()).collect::<Vec<_>>(), ["probe"]);
}

#[test]
fn an_unreadable_value_list_is_a_fault() {
    let m = DeviceType::implemented_by::<Probe>("probe");
    let values = [ProbeCalls::gain_value(&GAIN_3)];
    // An older host compiled `Value` smaller: its stride is below this one's.
    // SAFETY: the pointer is live for the call; the list is refused, never read.
    let short = unsafe { List::from_raw_parts(values.as_ptr(), 1, 8) };
    let mut note = ProbeCalls::empty_note();
    // SAFETY: `m` comes from `module::<Probe>`; `note` lives for the call.
    let created = unsafe { (m.create())(&m, short, &mut note) };
    assert_eq!(created.status, status::FAULT, "never created on its defaults with OK");
    assert!(created.instance.is_null());
    assert!(ProbeCalls::note_text(&note).contains("value list"), "{}", ProbeCalls::note_text(&note));
}

/// A device that only evaluates: it writes no `react`, so the trait's default answers for it.
struct EvalOnly;

impl EvalOnly {
    /// The shape of a device with one reaction, on one event pin, that its code never writes.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let event = builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        let mut reaction = ReactionSpecification::new("react");
        reaction.triggered_by(event);
        builder.reaction(reaction);
        builder.freeze().expect("the eval-only shape freezes")
    }
}

impl DeviceImplementation for EvalOnly {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, EvalOnly::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((EvalOnly, EvalOnly::shape()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

#[test]
fn a_device_that_only_evaluates_reacts_and_continues() {
    let m = DeviceType::implemented_by::<EvalOnly>("eval_only");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    assert_eq!(inst.status, status::OK, "{}", ProbeCalls::note_text(&note));
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 0, &[], status::OK, &mut note);
    assert_eq!(s, status::OK, "the default reaction is Continue");
    assert!(seen.is_empty(), "and commits nothing");
    ProbeCalls::destroy(&m, &inst);
}

/// The raw calls the thunk tests make on the probe device.
pub struct ProbeCalls;

impl ProbeCalls {
    /// pins: gain=0 (PARAM F64), x=1 (PORT continuous), q=2 (PORT BIT), e=3 (PRIVATE event)
    /// term T0 FLOW {x, GROUND}
    /// fn 0 "out": reads [x, gain] writes [T0] partials (0←0) (0←1)
    /// fn 1 "boom": panics.   fn 2 "fault": returns a Fault with code 77.
    /// reaction 0 "drive": on [e] reads [x] writes [S0 {q}]
    /// reaction 1 "tick":  on [e] writes [S0 {e}] (an event statement)
    /// reaction 2 "stop":  on [e] returns Finish
    fn probe_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let gain = builder.discrete_pin(DiscretePinSpecification::new("gain", &F64, Linkage::parameter()).initial_value(&GAIN_DEFAULT).origin("probe:1:1"));
        let x = builder.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(0)).origin("probe:2:1"));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)).origin("probe:3:1"));
        let e = builder.event_pin(EventPinSpecification::new("e", Linkage::private()).origin("probe:4:1"));
        let out = builder.term(TermSpecification::new("out", TermOperator::Direct, TermEnd::Pin(x), TermEnd::Ground).origin("probe:5:1"));
        let mut code = FunctionSpecification::new("out").origin("probe:5:1");
        let read_x = code.read::<f64>(Read::continuous_pin_value(x));
        let read_gain = code.read::<f64>(Read::discrete_pin_value(gain));
        let write = code.write::<f64>(Write::term_value(out));
        code.partial(write, read_x);
        code.partial(write, read_gain);
        builder.function(code);
        for name in ["boom", "fault"] {
            builder.function(FunctionSpecification::new(name).origin("probe:6:1"));
        }
        let mut drive = ReactionSpecification::new("drive").origin("probe:7:1");
        drive.triggered_by(e);
        drive.read::<f64>(Read::continuous_pin_value(x));
        drive.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        builder.reaction(drive);
        let mut tick = ReactionSpecification::new("tick").origin("probe:8:1");
        tick.triggered_by(e);
        tick.commit_site(CommitSiteSpecification::event_pin(e));
        builder.reaction(tick);
        let mut stop = ReactionSpecification::new("stop").origin("probe:9:1");
        stop.triggered_by(e);
        builder.reaction(stop);
        builder.freeze().expect("the probe freezes")
    }

    /// A message of 300 bytes whose 2-byte `é` straddles byte 248.
    fn long_message() -> String {
        format!("{}é{}", "a".repeat(247), "b".repeat(51))
    }

    /// The empty note helper `empty_note`.
    fn empty_note() -> Note {
        Note { code: 0, len: 0, text: [0; NOTE_TEXT] }
    }

    /// The note text helper `note_text`.
    fn note_text(note: &Note) -> &str {
        std::str::from_utf8(&note.text[..note.len as usize]).expect("the note is UTF-8")
    }

    /// The create with helper `create_with`.
    fn create_with(m: &CallModule, values: &[CallValue], note: &mut Note) -> Created {
        // SAFETY: `m` comes from `module::<Probe>`, `values` and `note` live for the call.
        unsafe { (m.create())(m, List::from_slice(values), note) }
    }

    /// Calls function `k` with the given reads; returns (status, output, jac).
    fn eval_with(m: &CallModule, inst: &Created, k: u32, reads: &[&[u8]], note: &mut Note) -> (u32, [u8; 8], [f64; 2]) {
        let input: Vec<*const u8> = reads.iter().map(|r| r.as_ptr()).collect();
        let mut out = [0u8; 8];
        let output = [out.as_mut_ptr()];
        let seed = [1u8, 1];
        let mut jac = [0.0f64; 2];
        let frame = raw::CallEval {
            size: size_of::<raw::CallEval>() as u32,
            input: input.as_ptr(),
            output: output.as_ptr(),
            seed: seed.as_ptr(),
            jacobian: jac.as_mut_ptr(),
            note,
        };
        // SAFETY: the frame holds one pointer per read and write of function `k`, each to its cell's bytes.
        let s = unsafe { (m.eval())(inst.instance, k, &frame) };
        (s, out, jac)
    }

    /// The react with helper `react_with`.
    fn react_with(m: &CallModule, inst: &Created, k: u32, reads: &[&[u8]], answer: u32, note: &mut Note) -> (u32, Seen) {
        let input: Vec<*const u8> = reads.iter().map(|r| r.as_ptr()).collect();
        let host = Host { size: size_of::<Host>() as u32, commit: record, commit_element: refuse_element };
        let mut rec = Recorder { seen: Vec::new(), answer };
        let frame = raw::CallReact {
            size: size_of::<raw::CallReact>() as u32,
            input: input.as_ptr(),
            host: &host,
            host_data: (&mut rec as *mut Recorder).cast::<c_void>(),
            note,
        };
        // SAFETY: the frame holds one pointer per read of reaction `k`; `host` and `rec` outlive the call.
        let s = unsafe { (m.react())(inst.instance, k, &frame) };
        (s, rec.seen)
    }

    /// The destroy helper `destroy`.
    fn destroy(m: &CallModule, inst: &Created) {
        // SAFETY: `inst` came from `m.create` and is destroyed once.
        unsafe { (m.destroy())(inst.instance) }
    }

    /// The gain value helper `gain_value`.
    fn gain_value(bytes: &'static [u8; 8]) -> CallValue<'static> {
        CallValue { pin: 0, bytes: Bytes::from_static(bytes) }
    }
}
