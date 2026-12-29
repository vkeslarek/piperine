//! The generic `extern "C"` thunks over a `DeviceImplementation`: the entries of `RawDeviceType::implemented_by::<D>`
//! call the device, `destroy` drops it and releases its shape, a panic or a
//! `Fault` is a `FAULT` with its message in the failure message and no unwinding,
//! a commit reaches `CommitQueue.commit` once, `ReactionOutcome::Finish` is `FINISH`, a value
//! for a non-parameter pin is refused, and `RawLibrary::of` fills its header. The
//! raw-pointer calls here stand in for a solver.

use std::cell::{Cell as StdCell, RefCell};
use std::ffi::c_void;
use std::sync::OnceLock;
use std::thread::ThreadId;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{
    self, Bytes, List, MINOR, RawCommitQueue, RawCreated, RawDeviceType, RawFailureMessage, RawLibrary, RawParameterValue, RawShape, status,
};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};
use piperine_device_fixtures::examples::ShapeParts;

thread_local! {
    static EVALS: StdCell<usize> = const { StdCell::new(0) };
    static DROPS: StdCell<usize> = const { StdCell::new(0) };
    static LAST_SHAPE: RefCell<Option<SharedShape>> = const { RefCell::new(None) };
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
        LAST_SHAPE.with(|w| *w.borrow_mut() = Some(shape.clone()));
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

/// What the recording commit queue saw: (commit site, offset, length, bytes, after).
type Seen = Vec<(u32, u32, u32, Vec<u8>, f64)>;

struct Recorder {
    seen: Seen,
    answer: u32,
}

unsafe extern "C" fn record(data: *mut c_void, commit_site: u32, element: u64, offset: u32, len: u32, bytes: *const u8, after: f64) -> u32 {
    // SAFETY: `data` is the `Recorder` passed as `commit_queue_context` by `react_with`.
    let rec = unsafe { &mut *data.cast::<Recorder>() };
    if element != 0 {
        // Every target of the probe is a single value or an event pin, whose element is 0 (ABI §8.6).
        return status::FAULT;
    }
    // SAFETY: ABI §8.6: `bytes` holds `len` bytes.
    let b = if len == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(bytes, len as usize) }.to_vec() };
    rec.seen.push((commit_site, offset, len, b, after));
    rec.answer
}

static GAIN_3: [u8; 8] = [0, 0, 0, 0, 0, 0, 0x08, 0x40]; // 3.0f64
static GAIN_NEG: [u8; 8] = [0, 0, 0, 0, 0, 0, 0xF0, 0xBF]; // -1.0f64

#[test]
fn module_pointers_call_the_device() {
    assert_eq!(f64::from_le_bytes(GAIN_3), 3.0);
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    assert_eq!(m.name().as_str(), "probe");
    assert_eq!(m.default_shape_pointer(), Probe::default_shape().raw() as *const RawShape);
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
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let drops = DROPS.with(StdCell::get);
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    assert_eq!(inst.status, status::OK);
    let shape = LAST_SHAPE.with(|w| w.borrow_mut().take()).expect("the probe kept its shape");
    assert_eq!(shape.holders(), 2, "the instance holds its shape, and so does the test");
    assert_eq!(shape.as_raw(), inst.shape);
    ProbeCalls::destroy(&m, &inst);
    assert_eq!(DROPS.with(StdCell::get), drops + 1, "destroy drops the device");
    assert_eq!(shape.holders(), 1, "and releases the shape: only the test holds it");
}

#[test]
fn a_panic_is_a_fault_with_its_message() {
    let m = RawDeviceType::implemented_by::<Probe>("probe");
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
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let msg = ProbeCalls::long_message();
    assert_eq!(msg.len(), 300);
    assert!(!msg.is_char_boundary(248), "the cut falls inside `é`");
    let (s, _, _) = ProbeCalls::eval_with(&m, &inst, 2, &[], &mut note);
    assert_eq!(s, status::FAULT);
    assert_eq!(note.code, 77);
    assert_eq!(note.length, 247, "cut back to the character boundary below 248");
    assert_eq!(ProbeCalls::note_text(&note), "a".repeat(247));
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn commit_reaches_the_host_once() {
    let m = RawDeviceType::implemented_by::<Probe>("probe");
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
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 1, &[], status::OK, &mut note);
    assert_eq!(s, status::OK);
    assert_eq!(seen, [(0, 0, 0, vec![], 0.0)]);
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn a_refused_commit_is_an_error() {
    let m = RawDeviceType::implemented_by::<Probe>("probe");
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
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 2, &[], status::OK, &mut note);
    assert_eq!(s, status::FINISH);
    assert!(seen.is_empty());
    ProbeCalls::destroy(&m, &inst);
}

#[test]
fn a_value_for_a_non_param_pin_is_refused() {
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    for pin in [1u32, 99] {
        let mut note = ProbeCalls::empty_note();
        let value = RawParameterValue { discrete_pin: pin, bytes: Bytes::from_static(&GAIN_3) };
        let created = ProbeCalls::create_with(&m, &[value], &mut note);
        assert_eq!(created.status, status::FAULT);
        assert!(created.instance.is_null());
        assert!(ProbeCalls::note_text(&note).contains(&format!("pin {pin}")), "{}", ProbeCalls::note_text(&note));
    }
}

#[test]
fn library_fills_its_header() {
    static DEVICE_TYPES: OnceLock<[RawDeviceType; 1]> = OnceLock::new();
    let modules = DEVICE_TYPES.get_or_init(|| [RawDeviceType::implemented_by::<Probe>("probe")]);
    let lib = RawLibrary::of("probes", "test", modules);
    assert_eq!(lib.size as usize, size_of::<RawLibrary>());
    assert_eq!(lib.minor, MINOR);
    assert_eq!((lib.name.as_str(), lib.build.as_str()), ("probes", "test"));
    assert_eq!(lib.device_types.iter().map(|m| m.name().as_str()).collect::<Vec<_>>(), ["probe"]);
}

#[test]
fn an_unreadable_value_list_is_a_fault() {
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    let values = [ProbeCalls::gain_value(&GAIN_3)];
    // An older host compiled `ParameterValue` smaller: its stride is below this one's.
    // SAFETY: the pointer is live for the call; the list is refused, never read.
    let short = unsafe { List::from_raw_parts(values.as_ptr(), 1, 8) };
    let mut note = ProbeCalls::empty_note();
    // SAFETY: `m` comes from `implemented_by::<Probe>`; `note` lives for the call.
    let created = unsafe { (m.create())(&m, short, &mut note) };
    assert_eq!(created.status, status::FAULT, "never created on its defaults with OK");
    assert!(created.instance.is_null());
    assert!(ProbeCalls::note_text(&note).contains("value list"), "{}", ProbeCalls::note_text(&note));
}

/// A device that writes no `react` for the reaction its shape declares, so the trait's default answers for it.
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
    // the name is what the proofs cite; CORE-04 AC 3: the default is now a `FAULT`
    let m = RawDeviceType::implemented_by::<EvalOnly>("eval_only");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    assert_eq!(inst.status, status::OK, "{}", ProbeCalls::note_text(&note));
    let (s, seen) = ProbeCalls::react_with(&m, &inst, 0, &[], status::OK, &mut note);
    assert_eq!(s, status::FAULT, "the default reaction is a fault");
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
    fn empty_note() -> RawFailureMessage {
        RawFailureMessage::EMPTY
    }

    /// The note text helper `note_text`.
    fn note_text(note: &RawFailureMessage) -> &str {
        std::str::from_utf8(&note.text[..note.length as usize]).expect("the note is UTF-8")
    }

    /// The create with helper `create_with`.
    fn create_with(m: &RawDeviceType, values: &[RawParameterValue], note: &mut RawFailureMessage) -> RawCreated {
        // SAFETY: `m` comes from `implemented_by::<Probe>`, `values` and `note` live for the call.
        unsafe { (m.create())(m, List::from_slice(values), note) }
    }

    /// Calls function `k` with the given reads; returns (status, output, jac).
    fn eval_with(m: &RawDeviceType, inst: &RawCreated, k: u32, reads: &[&[u8]], note: &mut RawFailureMessage) -> (u32, [u8; 8], [f64; 2]) {
        let input: Vec<*const u8> = reads.iter().map(|r| r.as_ptr()).collect();
        let mut out = [0u8; 8];
        let output = [out.as_mut_ptr()];
        let seed = [1u8, 1];
        let mut jac = [0.0f64; 2];
        let frame = raw::RawFunctionFrame {
            size: size_of::<raw::RawFunctionFrame>() as u32,
            reads: input.as_ptr(),
            writes: output.as_ptr(),
            wanted: seed.as_ptr(),
            partials: jac.as_mut_ptr(),
            message: note,
        };
        // SAFETY: the frame holds one pointer per read and write of function `k`, each to a buffer of its length.
        let s = unsafe { (m.evaluate())(inst.instance, k, &frame) };
        (s, out, jac)
    }

    /// The react with helper `react_with`.
    fn react_with(m: &RawDeviceType, inst: &RawCreated, k: u32, reads: &[&[u8]], answer: u32, note: &mut RawFailureMessage) -> (u32, Seen) {
        let input: Vec<*const u8> = reads.iter().map(|r| r.as_ptr()).collect();
        let queue = RawCommitQueue { size: size_of::<RawCommitQueue>() as u32, commit: record };
        let mut rec = Recorder { seen: Vec::new(), answer };
        let frame = raw::RawReactionFrame {
            size: size_of::<raw::RawReactionFrame>() as u32,
            reads: input.as_ptr(),
            commit_queue: &queue,
            commit_queue_context: (&mut rec as *mut Recorder).cast::<c_void>(),
            message: note,
        };
        // SAFETY: the frame holds one pointer per read of reaction `k`; `queue` and `rec` outlive the call.
        let s = unsafe { (m.react())(inst.instance, k, &frame) };
        (s, rec.seen)
    }

    /// The destroy helper `destroy`.
    fn destroy(m: &RawDeviceType, inst: &RawCreated) {
        // SAFETY: `inst` came from `m.create` and is destroyed once.
        unsafe { (m.destroy())(inst.instance) }
    }

    /// The gain value helper `gain_value`.
    fn gain_value(bytes: &'static [u8; 8]) -> RawParameterValue<'static> {
        RawParameterValue { discrete_pin: 0, bytes: Bytes::from_static(bytes) }
    }
}

/// A device with one array parameter of three reals, which keeps the bytes `create` gave it.
struct Weights;

thread_local! {
    static GIVEN_WEIGHTS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

impl Weights {
    /// One `PARAMETER` pin `w` of three reals.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("w", &F64, Linkage::parameter()).element_count(3));
        builder.freeze().expect("the weights shape freezes")
    }
}

impl DeviceImplementation for Weights {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Weights::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        GIVEN_WEIGHTS.with(|given| *given.borrow_mut() = values.get(DiscretePinIndex::at(0)).map_or_else(Vec::new, <[u8]>::to_vec));
        Ok((Weights, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

#[test]
fn core04_ac2_device_gives_array_parameter_one_value_per() {
    // CORE-04 AC 2, ABI §2.5: an array parameter takes one element's bytes or every element's, and nothing else
    let m = RawDeviceType::implemented_by::<Weights>("weights");
    let every: Vec<u8> = [1.0f64, 2.0, 3.0].iter().flat_map(|weight| weight.to_le_bytes()).collect();
    for bytes in [&every[..8], &every[..]] {
        let mut note = ProbeCalls::empty_note();
        let value = RawParameterValue { discrete_pin: 0, bytes: Bytes::from_slice(bytes) };
        let created = ProbeCalls::create_with(&m, &[value], &mut note);
        assert_eq!(created.status, status::OK, "{}", ProbeCalls::note_text(&note));
        assert_eq!(GIVEN_WEIGHTS.with(|given| given.borrow().clone()), bytes, "the device receives the bytes as given");
        ProbeCalls::destroy(&m, &created);
    }
    let mut note = ProbeCalls::empty_note();
    let value = RawParameterValue { discrete_pin: 0, bytes: Bytes::from_slice(&every[..16]) };
    let created = ProbeCalls::create_with(&m, &[value], &mut note);
    assert_eq!(created.status, status::FAULT, "two elements' bytes are neither form");
    let text = ProbeCalls::note_text(&note);
    assert!(text.contains("(w) has 16 bytes, its layout 8 or, for every element, 24"), "{text}");
}

#[test]
fn a_device_type_with_no_function_and_no_reaction_answers_a_fault_from_both_entries() {
    // ABI §2.3: the entries are not null, and they point at code that returns FAULT
    let m = RawDeviceType::implemented_by::<Weights>("weights");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    assert_eq!(inst.status, status::OK, "{}", ProbeCalls::note_text(&note));
    let (evaluated, written, _) = ProbeCalls::eval_with(&m, &inst, 0, &[], &mut note);
    assert_eq!((evaluated, written), (status::FAULT, [0; 8]), "no function has the index 0");
    let (reacted, seen) = ProbeCalls::react_with(&m, &inst, 0, &[], status::OK, &mut note);
    assert_eq!((reacted, seen), (status::FAULT, vec![]), "no reaction has the index 0");
    ProbeCalls::destroy(&m, &inst);
}

/// A commit queue that knows whether the `react` call it was made for is still running, and on which thread.
struct CallWindow {
    open: bool,
    thread: ThreadId,
    /// For each commit: whether it came while the call ran, and on its thread.
    commits: Vec<(bool, bool)>,
}

impl CallWindow {
    /// Notes where a commit came from; the fields of the commit itself are not looked at.
    unsafe extern "C" fn note(context: *mut c_void, _: u32, _: u64, _: u32, _: u32, _: *const u8, _: f64) -> u32 {
        // SAFETY: `context` is the `CallWindow` given to the call as `commit_queue_context`; nothing else holds it while the call runs.
        let window = unsafe { &mut *context.cast::<CallWindow>() };
        window.commits.push((window.open, std::thread::current().id() == window.thread));
        status::OK
    }
}

#[test]
fn a_commit_comes_inside_the_call_that_received_the_queue_and_on_its_thread() {
    // ABI §12.3
    let m = RawDeviceType::implemented_by::<Probe>("probe");
    let mut note = ProbeCalls::empty_note();
    let inst = ProbeCalls::create_with(&m, &[], &mut note);
    let queue = RawCommitQueue { size: size_of::<RawCommitQueue>() as u32, commit: CallWindow::note };
    let window: *mut CallWindow = Box::into_raw(Box::new(CallWindow { open: true, thread: std::thread::current().id(), commits: Vec::new() }));
    let frame = raw::RawReactionFrame {
        size: size_of::<raw::RawReactionFrame>() as u32,
        reads: std::ptr::NonNull::dangling().as_ptr(),
        commit_queue: &queue,
        commit_queue_context: window.cast::<c_void>(),
        message: &mut note,
    };
    // SAFETY: the reaction `tick` reads nothing; `queue`, `note` and the window outlive the call.
    let answered = unsafe { (m.react())(inst.instance, 1, &frame) };
    // SAFETY: the call returned, and the window came from `Box::into_raw`; a commit made from here on finds it closed.
    unsafe { (*window).open = false };
    ProbeCalls::destroy(&m, &inst);
    // SAFETY: no call holds the window any more, and it is taken back once.
    let window = unsafe { Box::from_raw(window) };
    assert_eq!(answered, status::OK);
    assert_eq!(window.commits, [(true, true)], "one commit, while the call ran and on its thread");
}
