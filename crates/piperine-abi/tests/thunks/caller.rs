//! The solver-side caller: `DeviceHandle`
//! builds the frames of ABI §3, passes them to the module's pointers and
//! returns the status as a `Result`; `FAULT` and `RESHAPE` are errors with
//! code and message; dropping a handle destroys its instance; `DeviceHandle` is
//! `Send`.

use std::cell::Cell as StdCell;
use std::ffi::c_void;
use std::sync::OnceLock;

use piperine_abi::caller::{CallStatus, RequestedCommit, DeviceHandle};
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64, HIGH};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{
    List, RawCreated, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue, RawReactionFrame, Str, status,
};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};
use piperine_device_fixtures::examples::ShapeParts;

thread_local! {
    static DROPS: StdCell<usize> = const { StdCell::new(0) };
}

struct Amplifier;

impl Drop for Amplifier {
    fn drop(&mut self) {
        DROPS.with(|d| d.set(d.get() + 1));
    }
}

impl DeviceImplementation for Amplifier {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AmplifierDevice::amplifier_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Amplifier, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => {
                let (x, g) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
                frame.write(WritePosition::at(0), &(g * x))?;
                if frame.wanted(0) {
                    frame.partial(0, g)?;
                }
                if frame.wanted(1) {
                    frame.partial(1, x)?;
                }
                Ok(())
            }
            1 => Err(Fault::reshape("needs another shape")),
            _ => Err(Fault::new(41, "out of range")),
        }
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        if reaction.position() == 1 {
            return Ok(ReactionOutcome::Finish);
        }
        if frame.read::<f64>(ReadPosition::at(0))? > 0.0 {
            frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 2e-9)?;
        }
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn handle_builds_the_frames_and_returns_results() {
    let g = 4.0f64.to_le_bytes();
    let mut h = DeviceHandle::create(AmplifierDevice::amplifier_module(), &[(0, &g)]).expect("create");
    assert_eq!(h.shape().functions.len(), 3);
    assert_eq!(h.device_type().name().as_str(), "amp");

    let x = 1.5f64.to_le_bytes();
    let mut out = [0u8; 8];
    let mut jac = [0.0; 2];
    h.evaluate(0, &[&x, &g], &mut [&mut out], &[1, 0], &mut jac).expect("eval");
    assert_eq!(f64::from_le_bytes(out), 6.0);
    assert_eq!(jac, [4.0, 0.0], "only the seeded partial is written");

    let mut seen: Vec<(u32, u32, Vec<u8>, f64)> = Vec::new();
    let mut sink = |c: RequestedCommit<'_>| {
        seen.push((c.commit_site, c.offset, c.bytes.to_vec(), c.after));
        status::OK
    };
    assert_eq!(h.react(0, &[&x], &mut sink), Ok(ReactionOutcome::Continue));
    assert_eq!(h.react(1, &[], &mut sink), Ok(ReactionOutcome::Finish));
    assert_eq!(seen, [(0, 0, HIGH.to_vec(), 2e-9)]);

    // A frame that does not match the function is refused before any call.
    let err = h.evaluate(0, &[&x], &mut [&mut out], &[1, 1], &mut jac).expect_err("one read missing");
    assert_eq!(err.status, status::FAULT);
    let short = [0u8; 4];
    assert!(h.evaluate(0, &[&short, &g], &mut [&mut out], &[1, 1], &mut jac).is_err(), "a read shorter than its cell");
    assert!(h.evaluate(9, &[], &mut [], &[], &mut []).is_err(), "no function 9");
}

#[test]
fn handle_reports_fault_and_reshape_as_errors() {
    let h = DeviceHandle::create(AmplifierDevice::amplifier_module(), &[]).expect("create");
    let reshape = h.evaluate(1, &[], &mut [&mut [0u8]], &[], &mut []).expect_err("RESHAPE");
    assert_eq!(reshape.status, status::RESHAPE);
    assert_eq!(reshape.message, "needs another shape");
    let fault = h.evaluate(2, &[], &mut [], &[], &mut []).expect_err("FAULT");
    assert_eq!((fault.status, fault.code, fault.message.as_str()), (status::FAULT, 41, "out of range"));
    assert_eq!((reshape.call_status(), fault.call_status()), (Some(CallStatus::Reshape), Some(CallStatus::Fault)));

    let err = DeviceHandle::create(AmplifierDevice::amplifier_module(), &[(1, &[0u8; 8])]).expect_err("a value for a port");
    assert_eq!(err.status, status::FAULT);
    assert!(err.message.contains("pin 1"), "{}", err.message);
}

#[test]
fn dropping_a_handle_destroys_the_instance() {
    let before = DROPS.with(StdCell::get);
    let h = DeviceHandle::create(AmplifierDevice::amplifier_module(), &[]).expect("create");
    assert_eq!(DROPS.with(StdCell::get), before);
    drop(h);
    assert_eq!(DROPS.with(StdCell::get), before + 1);
}

#[test]
fn handle_is_send() {
    AmplifierDevice::assert_send::<DeviceHandle>();
    let h = DeviceHandle::create(AmplifierDevice::amplifier_module(), &[]).expect("create");
    let functions = std::thread::spawn(move || h.shape().functions.len()).join().unwrap();
    assert_eq!(functions, 3);
}

#[test]
fn a_shared_handle_is_one_instance_destroyed_with_its_last_share() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CREATES: AtomicUsize = AtomicUsize::new(0);
    static DESTROYS: AtomicUsize = AtomicUsize::new(0);
    struct Counted;
    impl DeviceImplementation for Counted {
        fn default_shape() -> &'static SharedShape {
            static SHAPE: OnceLock<SharedShape> = OnceLock::new();
            ShapeParts::shape_of(&SHAPE, || ShapeBuilder::new().freeze().expect("an empty shape freezes"))
        }
        fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
            CREATES.fetch_add(1, Ordering::SeqCst);
            Ok((Counted, Self::default_shape().clone()))
        }
        fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
            Ok(())
        }
    }
    impl Drop for Counted {
        fn drop(&mut self) {
            DESTROYS.fetch_add(1, Ordering::SeqCst);
        }
    }
    static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
    let module = ShapeParts::module_of::<Counted>(&MODULE, "counted");
    let a = DeviceHandle::create(module, &[]).expect("create");
    let b = a.share();
    assert_eq!(CREATES.load(Ordering::SeqCst), 1, "sharing creates nothing");
    drop(a);
    assert_eq!(DESTROYS.load(Ordering::SeqCst), 0, "a share keeps the instance alive");
    drop(b);
    assert_eq!(DESTROYS.load(Ordering::SeqCst), 1);
}

#[test]
fn a_commit_reaches_the_owner() {
    // ABI §2 entry 6: `commit` reaches the owner's closure with the statement, the bytes and
    // the delay; it is the host's one entry
    let mut h = DeviceHandle::create(AmplifierDevice::amplifier_module(), &[]).expect("create");
    let x = 1.5f64.to_le_bytes();
    let mut seen: Vec<(u32, Vec<u8>, f64)> = Vec::new();
    let mut sink = |c: RequestedCommit<'_>| {
        seen.push((c.commit_site, c.bytes.to_vec(), c.after));
        status::OK
    };
    assert_eq!(h.react(0, &[&x], &mut sink), Ok(ReactionOutcome::Continue));
    assert_eq!(seen, [(0, HIGH.to_vec(), 2e-9)]);
}

/// The amplifier device the caller tests drive.
pub struct AmplifierDevice;

impl AmplifierDevice {
    /// pins: g=0 (PARAM F64), x=1 (PORT continuous), q=2 (PORT BIT), e=3 (PRIVATE event)
    /// term T0 FLOW {x, GROUND}
    /// fn 0 "out": reads [x, g] writes [T0] partials (0←0) (0←1)
    /// fn 1 "reshape": a digital function (it writes q) that returns RESHAPE.  fn 2 "fault": returns a Fault with code 41.
    /// reaction 0 "drive": on [e] reads [x] writes [S0 {q}]: commits HIGH after 2 ns
    /// reaction 1 "stop": on [e] returns Finish
    fn amplifier_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = builder.discrete_pin(DiscretePinSpecification::new("g", &F64, Linkage::parameter()));
        let x = builder.continuous_pin(ContinuousPinSpecification::new("x", Linkage::port(0)));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)));
        let e = builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        let out = builder.term(TermSpecification::new("out", TermOperator::Direct, TermEnd::Pin(x), TermEnd::Ground));
        let mut code = FunctionSpecification::new("out");
        let read_x = code.read::<f64>(Read::continuous_pin_value(x));
        let read_g = code.read::<f64>(Read::discrete_pin_value(g));
        let write = code.write::<f64>(Write::term_value(out));
        code.partial(write, read_x);
        code.partial(write, read_g);
        builder.function(code);
        let mut reshape = FunctionSpecification::new("reshape");
        reshape.write::<u8>(Write::discrete_pin_value(q));
        builder.function(reshape);
        builder.function(FunctionSpecification::new("fault"));
        let mut drive = ReactionSpecification::new("drive");
        drive.triggered_by(e);
        drive.read::<f64>(Read::continuous_pin_value(x));
        drive.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        builder.reaction(drive);
        let mut stop = ReactionSpecification::new("stop");
        stop.triggered_by(e);
        builder.reaction(stop);
        builder.freeze().expect("the amplifier freezes")
    }

    /// The amp module helper `amp_module`.
    fn amplifier_module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<Amplifier>(&MODULE, "amp")
    }

    /// The assert send helper `assert_send`.
    fn assert_send<T: Send>() {}
}

#[test]
fn each_call_status_is_its_constant_and_no_other_value_is_a_status() {
    let pairs = [(CallStatus::Ok, status::OK), (CallStatus::Fault, status::FAULT), (CallStatus::Reshape, status::RESHAPE), (CallStatus::Finish, status::FINISH)];
    for (call_status, constant) in pairs {
        assert_eq!((call_status.value(), CallStatus::of(constant)), (constant, Some(call_status)));
    }
    assert_eq!((CallStatus::of(0), CallStatus::of(5)), (None, None));
}

thread_local! {
    /// Which of its parts the next `Divergent::create` leaves out or changes in the shape it returns.
    static DIVERGENCE: StdCell<Divergence> = const { StdCell::new(Divergence::None) };
    /// The status the next entry of a `StatusDevice` returns.
    static RETURNED: StdCell<u32> = const { StdCell::new(status::OK) };
}

/// How a created shape differs from the default shape of `Divergent`.
#[derive(Clone, Copy, Debug)]
enum Divergence {
    /// It does not.
    None,
    /// The parameter `g` is missing.
    Missing,
    /// A parameter `extra` is added.
    Extra,
    /// The parameter `g` has the layout of a bit.
    Layout,
    /// The parameter `g` is an array of two reals.
    Count,
}

/// A device whose created shape diverges from its default shape as `DIVERGENCE` says.
struct Divergent;

impl Divergent {
    /// A shape with the parameter `g` (a real, unless `retyped`) unless `without_g`, and one parameter `extra` if asked.
    fn shape(without_g: bool, retyped: bool, extra: bool) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        if !without_g {
            builder.discrete_pin(DiscretePinSpecification::new("g", if retyped { &BIT } else { &F64 }, Linkage::parameter()));
        }
        if extra {
            builder.discrete_pin(DiscretePinSpecification::new("extra", &F64, Linkage::parameter()));
        }
        builder.freeze().expect("a shape of parameters freezes")
    }

    /// A shape whose parameter `g` has two elements.
    fn array_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("g", &F64, Linkage::parameter()).element_count(2));
        builder.freeze().expect("a shape of one array parameter freezes")
    }
}

impl DeviceImplementation for Divergent {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || Divergent::shape(false, false, false))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        let shape = match DIVERGENCE.with(StdCell::get) {
            Divergence::None => Self::default_shape().clone(),
            Divergence::Missing => Divergent::shape(true, false, false),
            Divergence::Extra => Divergent::shape(false, false, true),
            Divergence::Layout => Divergent::shape(false, true, false),
            Divergence::Count => Divergent::array_shape(),
        };
        Ok((Divergent, shape))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

#[test]
fn a_created_shape_is_validated_and_checked_against_the_default_shape() {
    static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
    let module = ShapeParts::module_of::<Divergent>(&MODULE, "divergent");
    DIVERGENCE.with(|divergence| divergence.set(Divergence::None));
    assert!(DeviceHandle::create(module, &[]).is_ok(), "a shape of the default parameters is accepted");
    let cases = [
        (Divergence::Missing, "lacks the parameter `g`"),
        (Divergence::Extra, "has the parameter `extra`"),
        (Divergence::Layout, "`g` has another layout"),
        (Divergence::Count, "`g` has element count Some(2)"),
    ];
    for (divergence, wanted) in cases {
        DIVERGENCE.with(|cell| cell.set(divergence));
        let error = DeviceHandle::create(module, &[]).expect_err("a shape that differs from the default shape");
        assert_eq!(error.status, status::FAULT, "{divergence:?}");
        assert!(error.message.contains(wanted) && error.message.contains("`divergent`"), "{divergence:?}: {}", error.message);
    }
    DIVERGENCE.with(|divergence| divergence.set(Divergence::None));
}

/// A device type written against the raw contract whose entries return `RETURNED`.
struct StatusDevice;

impl StatusDevice {
    /// `create`: the instance is a marker, the shape the amplifier's; `RETURNED` is the status, a failure unless `OK`.
    unsafe extern "C" fn create(_: *const RawDeviceType, _: List<'_, RawParameterValue<'_>>, _: *mut RawFailureMessage) -> RawCreated {
        match RETURNED.with(StdCell::get) {
            status::OK => RawCreated {
                status: status::OK,
                instance: std::ptr::NonNull::<RawInstance>::dangling().as_ptr(),
                shape: AmplifierDevice::amplifier_module().default_shape(),
            },
            other => RawCreated::failed(other),
        }
    }

    /// `destroy` of the marker instance: nothing to free.
    unsafe extern "C" fn destroy(_: *mut RawInstance) {}

    /// `evaluate` that returns `RETURNED`.
    unsafe extern "C" fn evaluate(_: *mut RawInstance, _: u32, _: *const RawFunctionFrame) -> u32 {
        RETURNED.with(StdCell::get)
    }

    /// `react` that returns `RETURNED`.
    unsafe extern "C" fn react(_: *mut RawInstance, _: u32, _: *const RawReactionFrame) -> u32 {
        RETURNED.with(StdCell::get)
    }

    /// The device type.
    fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| {
            // SAFETY: the default shape is the amplifier's static shape; the instance is a marker no entry opens.
            unsafe {
                RawDeviceType::from_raw_parts(
                    Str::from_static("status_device"),
                    AmplifierDevice::amplifier_module().default_shape(),
                    std::ptr::null::<c_void>(),
                    Self::create,
                    Self::destroy,
                    Self::evaluate,
                    Self::react,
                )
            }
        })
    }
}

#[test]
fn a_status_the_entry_does_not_allow_is_a_fault_naming_instance_entry_and_status() {
    let refused = |status_returned: u32| {
        RETURNED.with(|cell| cell.set(status_returned));
        DeviceHandle::create(StatusDevice::device_type(), &[]).err()
    };
    let error = refused(status::RESHAPE).expect("create never returns RESHAPE");
    assert_eq!(error.status, status::FAULT);
    for named in ["`status_device`", "create", "RESHAPE"] {
        assert!(error.message.contains(named), "{named}: {}", error.message);
    }
    assert!(refused(status::FINISH).expect("create never returns FINISH").message.contains("FINISH"));
    assert!(refused(77).expect("no status 77").message.contains("77, which is no status"));
    assert_eq!(refused(status::FAULT).expect("FAULT is an error").code, 0, "a FAULT stays the device's own");

    RETURNED.with(|cell| cell.set(status::OK));
    let mut handle = DeviceHandle::create(StatusDevice::device_type(), &[]).expect("create");
    let g = 1.0f64.to_le_bytes();
    let x = 1.0f64.to_le_bytes();
    let mut out = [0u8; 8];
    let mut jac = [0.0; 2];
    RETURNED.with(|cell| cell.set(status::RESHAPE));
    let error = handle.evaluate(0, &[&x, &g], &mut [&mut out], &[0, 0], &mut jac).expect_err("an analog function never answers RESHAPE");
    assert_eq!(error.status, status::FAULT);
    for named in ["`status_device`", "evaluate of function 0", "RESHAPE"] {
        assert!(error.message.contains(named), "{named}: {}", error.message);
    }
    let error = handle.react(0, &[&x], &mut |_| status::OK).expect_err("a reaction never answers RESHAPE");
    for named in ["`status_device`", "react of reaction 0", "RESHAPE"] {
        assert!(error.message.contains(named), "{named}: {}", error.message);
    }
    RETURNED.with(|cell| cell.set(status::FINISH));
    let error = handle.evaluate(0, &[&x, &g], &mut [&mut out], &[0, 0], &mut jac).expect_err("evaluate never answers FINISH");
    assert!(error.message.contains("FINISH"), "{}", error.message);
    assert_eq!(handle.react(0, &[&x], &mut |_| status::OK), Ok(ReactionOutcome::Finish), "a reaction may finish");
    RETURNED.with(|cell| cell.set(status::OK));
}

#[test]
fn a_value_of_a_size_the_parameter_does_not_accept_is_refused_before_create() {
    // ABI §2.5, §8.2: the caller checks the size, so a device written against the raw contract never receives such a value;
    // this one answers FINISH to every call, which would be the error if it were called
    RETURNED.with(|cell| cell.set(status::FINISH));
    let refused = |bytes: &[u8]| DeviceHandle::create(StatusDevice::device_type(), &[(0, bytes)]).err().expect("refused");
    for length in [0, 4, 9, 16] {
        let error = refused(&vec![0u8; length]);
        assert_eq!(error.status, status::FAULT, "{length} bytes");
        let wanted = format!("`status_device`: value for discrete pin 0 (g) has {length} bytes, its layout 8");
        assert!(error.message.contains(&wanted), "{}", error.message);
    }
    assert!(refused(&[0u8; 8]).message.contains("FINISH"), "a value of the size of the layout reaches the device");
}
