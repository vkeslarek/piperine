//! The C entries over the authoring surface: `RawDeviceType::implemented_by::<D>` and `RawDeviceType::made_by` fill
//! a device type, and `DeviceHandle` creates, evaluates and reacts to the device through them. A parameter value
//! reaches the device by its discrete pin, a stimulus strength is one write of 16 bytes and the write after it the
//! next buffer, a commit site's one commit goes to the commit queue's one `commit` with element 0 for a single value
//! and the element named for an array (an element for a single value is refused by name), a site fires,
//! a panic in each entry is a `FAULT` with its text, and a request for another shape is a `RESHAPE` from
//! `evaluate` and a `FAULT` from `create` and `react`.

use std::sync::OnceLock;

use piperine_abi::caller::{RequestedCommit, DeviceHandle};
use piperine_abi::device::{DeviceFactory, DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE, F64, HIGH};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{MINOR, RawDeviceType, RawLibrary, status};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage,
    Read, ReactionSpecification, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, Write,
};
use piperine_abi::thunk::Thunk;

/// A device on the authoring surface: two parameters declared after a private discrete pin, so that a parameter's
/// present pin is not its row of the discrete table, a term, a stimulus, and reactions that commit and fire.
struct Tap {
    gain: f64,
    bias: f64,
}

impl Tap {
    /// The discrete pin of the parameter `gain`: the second row of its table.
    const GAIN: DiscretePinIndex = DiscretePinIndex::at(1);
    /// The discrete pin of the parameter `bias`: the third row of its table.
    const BIAS: DiscretePinIndex = DiscretePinIndex::at(2);
    /// The value of `gain` that makes `create` panic.
    const PANICKING_GAIN: f64 = 13.0;
    /// The value of `gain` for which `create` asks for another shape.
    const RESHAPING_GAIN: f64 = 14.0;

    /// The default of `gain`.
    const GAIN_DEFAULT: [u8; 8] = 3.0f64.to_le_bytes();
    /// The default of `bias`.
    const BIAS_DEFAULT: [u8; 8] = 1.0f64.to_le_bytes();

    /// The shape every tap shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::private()));
        builder.discrete_pin(DiscretePinSpecification::new("gain", &F64, Linkage::parameter()).initial_value(&Self::GAIN_DEFAULT));
        builder.discrete_pin(DiscretePinSpecification::new("bias", &F64, Linkage::parameter()).initial_value(&Self::BIAS_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let clock = builder.event_pin(EventPinSpecification::new("clock", Linkage::port(2)));
        let memory = builder.discrete_pin(DiscretePinSpecification::new("memory", &BYTE, Linkage::private()).element_count(4));
        let done = builder.event_pin(EventPinSpecification::new("done", Linkage::private()));
        let term = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)));
        let drive = builder.small_signal_source(SmallSignalSourceSpecification::new("drive", SmallSignalSourceKind::Stimulus));
        let mut current = FunctionSpecification::new("current");
        let read_p = current.read::<f64>(Read::continuous_pin_value(p));
        let read_n = current.read::<f64>(Read::continuous_pin_value(n));
        current.read::<f64>(Read::discrete_pin_value(Self::GAIN));
        current.write::<[f64; 2]>(Write::small_signal_source_strength(drive));
        let written = current.write::<f64>(Write::term_value(term));
        current.partial(written, read_p);
        current.partial(written, read_n);
        builder.function(current);
        builder.function(FunctionSpecification::new("broken"));
        let mut reshaping = FunctionSpecification::new("reshaping");
        reshaping.write::<u8>(Write::discrete_pin_value(q));
        builder.function(reshaping);
        let mut edge = ReactionSpecification::new("edge");
        edge.triggered_by(clock);
        edge.read::<u8>(Read::event_pin_fired(clock));
        edge.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        edge.commit_site(CommitSiteSpecification::event_pin(done));
        edge.commit_site(CommitSiteSpecification::discrete_pin(memory, 0, 1));
        builder.reaction(edge);
        for name in ["broken", "reshaping", "finishing"] {
            let mut reaction = ReactionSpecification::new(name);
            reaction.triggered_by(clock);
            builder.reaction(reaction);
        }
        let mut misrouted = ReactionSpecification::new("misrouted");
        misrouted.triggered_by(clock);
        misrouted.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        builder.reaction(misrouted);
        builder.freeze().expect("the tap's shape freezes")
    }

    /// The instance for these values, as both `create`s make it.
    fn of(values: &ParameterValues<'_>) -> Result<(Tap, SharedShape), Fault> {
        let gain = values.real(Self::GAIN).unwrap_or(3.0);
        if gain == Self::PANICKING_GAIN {
            panic!("gain {gain} panicked on purpose");
        }
        if gain == Self::RESHAPING_GAIN {
            return Err(Fault::needs_another_shape("gain 14 needs another shape"));
        }
        Ok((Tap { gain, bias: values.real(Self::BIAS).unwrap_or(1.0) }, Tap::default_shape().clone()))
    }

    /// Function `current`: the stimulus `[gain, bias]`, then `gain·(p − n)` and its two partials.
    fn current(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (p, n, gain) = (frame.read::<f64>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?, frame.read::<f64>(ReadPosition::at(2))?);
        assert_eq!(gain, self.gain, "the parameter net holds the created value");
        frame.write(WritePosition::at(0), &[self.gain, self.bias])?;
        frame.write(WritePosition::at(1), &(gain * (p - n)))?;
        frame.partials(&[gain, -gain])
    }

    /// Reaction `edge`: commits a high `q` a nanosecond later, fires `done`, and stores 9 in element 3 of `memory`.
    fn edge(frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        assert_eq!(frame.read::<u8>(ReadPosition::at(0))?, 1, "the clock fired");
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 1e-9)?;
        frame.commit_site(CommitSiteIndex::at(1)).fire(0.0)?;
        frame.commit_site(CommitSiteIndex::at(2)).element(3).commit(&9u8, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }

    /// The device type of `Tap`, built once.
    fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Tap>("tap"))
    }
}

impl DeviceImplementation for Tap {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Tap::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Tap, SharedShape), Fault> {
        Tap::of(values)
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => self.current(frame),
            1 => panic!("function broken of gain {} panicked on purpose", self.gain),
            _ => Err(Fault::needs_another_shape("function reshaping needs another shape")),
        }
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        match reaction.position() {
            0 => Tap::edge(frame),
            1 => panic!("reaction broken of gain {} panicked on purpose", self.gain),
            2 => Err(Fault::needs_another_shape("reaction reshaping needs another shape")),
            3 => Ok(ReactionOutcome::Finish),
            _ => {
                frame.commit_site(CommitSiteIndex::at(0)).element(1).commit(&HIGH, 0.0)?;
                Ok(ReactionOutcome::Continue)
            }
        }
    }
}

/// A factory of taps: one type, its data the scale of `bias`.
struct TapFactory {
    scale: f64,
}

impl DeviceFactory for TapFactory {
    type Instance = Tap;

    fn default_shape(&self) -> &SharedShape {
        Tap::default_shape()
    }

    fn create(&self, values: &ParameterValues<'_>) -> Result<(Tap, SharedShape), Fault> {
        let (tap, shape) = Tap::of(values)?;
        Ok((Tap { bias: tap.bias * self.scale, ..tap }, shape))
    }

    fn evaluate(instance: &Tap, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        instance.evaluate(function, frame)
    }

    fn react(instance: &Tap, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        DeviceImplementation::react(instance, reaction, frame)
    }
}

/// The calls the tests make through `DeviceHandle`.
struct TapCalls;

impl TapCalls {
    /// Evaluates `current` at `p` and `n` with the parameter net at `gain`: the three written reals (the two of the
    /// strength, then the term's) and the partials.
    fn current(handle: &DeviceHandle, p: f64, n: f64, gain: f64) -> ([f64; 3], [f64; 2]) {
        let (p, n, gain) = (p.to_le_bytes(), n.to_le_bytes(), gain.to_le_bytes());
        let (mut strength, mut term) = ([0u8; 16], [0u8; 8]);
        let mut jacobian = [0.0; 2];
        handle.evaluate(0, &[&p, &n, &gain], &mut [&mut strength, &mut term], &[1, 1], &mut jacobian).expect("current evaluates");
        let (real, imaginary) = strength.split_at(8);
        let real = f64::from_le_bytes(real.try_into().expect("8 bytes"));
        let imaginary = f64::from_le_bytes(imaginary.try_into().expect("8 bytes"));
        ([real, imaginary, f64::from_le_bytes(term)], jacobian)
    }

    /// The written term of `current` called over `frame`, which holds `p`, `n` and the parameter net already.
    fn term_over(handle: &DeviceHandle, frame: &piperine_abi::caller::ReadFrame) -> Result<f64, piperine_abi::caller::CallError> {
        let mut writes = vec![vec![0u8; 16], vec![0u8; 8]];
        handle.evaluate_frame(frame, &mut writes, &[1, 1], &mut [0.0; 2])?;
        Ok(f64::from_le_bytes(writes[1][..8].try_into().expect("8 bytes")))
    }

    /// Evaluates a function that reads and writes nothing.
    fn call(handle: &DeviceHandle, function: u32) -> Result<(), piperine_abi::caller::CallError> {
        handle.evaluate(function, &[], &mut [], &[], &mut [])
    }
}

#[test]
fn a_device_on_the_new_traits_is_created_evaluated_and_runs_its_reactions_through_the_handle() {
    let device_type = Tap::device_type();
    assert_eq!(device_type.name().as_str(), "tap");
    let prototype = device_type.default_shape();
    let continuous: Vec<&str> = prototype.continuous_pins.iter().map(|pin| pin.name.as_str()).collect();
    let discrete: Vec<&str> = prototype.discrete_pins.iter().map(|pin| pin.name.as_str()).collect();
    let event: Vec<&str> = prototype.event_pins.iter().map(|pin| pin.name.as_str()).collect();
    assert_eq!((continuous, discrete, event), (vec!["p", "n"], vec!["q", "gain", "bias", "memory"], vec!["clock", "done"]), "each table in call order");
    let handle = DeviceHandle::create(device_type, &[(1, &5.0f64.to_le_bytes()), (2, &7.0f64.to_le_bytes())]).expect("the tap is created");
    let (written, partials) = TapCalls::current(&handle, 2.0, 0.5, 5.0);
    assert_eq!(written, [5.0, 7.0, 7.5], "the real and imaginary parts of the one strength write, then the term");
    assert_eq!(partials, [5.0, -5.0]);
    let mut handle = handle;
    let mut seen = Vec::new();
    let flow = handle
        .react(0, &[&[1]], &mut |commit: RequestedCommit<'_>| {
            seen.push((commit.commit_site, commit.element, commit.bytes.to_vec(), commit.after));
            status::OK
        })
        .expect("edge reacts");
    assert_eq!(flow, piperine_abi::device::ReactionOutcome::Continue);
    assert_eq!(seen, [(0, 0, HIGH.to_vec(), 1e-9), (1, 0, vec![], 0.0), (2, 3, vec![9], 0.0)], "a single value and an event at element 0, an array at its element");
    let finished = handle.react(3, &[], &mut |_: RequestedCommit<'_>| status::OK).expect("finishing reacts");
    assert_eq!(finished, piperine_abi::device::ReactionOutcome::Finish);
}

#[test]
fn a_parameter_left_out_keeps_its_default_and_a_value_for_no_discrete_pin_is_refused() {
    let handle = DeviceHandle::create(Tap::device_type(), &[]).expect("the tap is created at defaults");
    assert_eq!(TapCalls::current(&handle, 1.0, 0.0, 3.0).0, [3.0, 1.0, 3.0]);
    let refused = DeviceHandle::create(Tap::device_type(), &[(0, &1.0f64.to_le_bytes())]).err().expect("the discrete pin 0, q, is no parameter");
    assert_eq!(refused.status, status::FAULT);
}

#[test]
fn a_panic_in_each_entry_returns_fault_with_its_text() {
    let refused = DeviceHandle::create(Tap::device_type(), &[(1, &Tap::PANICKING_GAIN.to_le_bytes())]).err().expect("create panics");
    assert_eq!(refused.status, status::FAULT);
    assert!(refused.message.contains("gain 13 panicked on purpose"), "{}", refused.message);
    let mut handle = DeviceHandle::create(Tap::device_type(), &[]).expect("the tap is created");
    let evaluated = TapCalls::call(&handle, 1).expect_err("evaluate panics");
    assert_eq!(evaluated.status, status::FAULT);
    assert!(evaluated.message.contains("function broken of gain 3 panicked on purpose"), "{}", evaluated.message);
    let reacted = handle.react(1, &[], &mut |_: RequestedCommit<'_>| status::OK).expect_err("react panics");
    assert_eq!(reacted.status, status::FAULT);
    assert!(reacted.message.contains("reaction broken of gain 3 panicked on purpose"), "{}", reacted.message);
}

#[test]
fn another_shape_is_reshape_from_evaluate_only() {
    let mut handle = DeviceHandle::create(Tap::device_type(), &[]).expect("the tap is created");
    let evaluated = handle.evaluate(2, &[], &mut [&mut [0u8]], &[], &mut []).expect_err("a digital function asks for another shape");
    assert_eq!((evaluated.status, evaluated.message.as_str()), (status::RESHAPE, "function reshaping needs another shape"));
    let reacted = handle.react(2, &[], &mut |_: RequestedCommit<'_>| status::OK).expect_err("react asks for another shape");
    assert_eq!(reacted.status, status::FAULT);
    assert!(reacted.message.contains("react asked for another shape, which only evaluate may"), "{}", reacted.message);
    let created = DeviceHandle::create(Tap::device_type(), &[(1, &Tap::RESHAPING_GAIN.to_le_bytes())]).err().expect("create asks for another shape");
    assert_eq!(created.status, status::FAULT);
    assert!(created.message.contains("create asked for another shape, which only evaluate may"), "{}", created.message);
}

#[test]
fn made_by_carries_the_factory_as_the_data_of_its_device_type() {
    static FACTORY: TapFactory = TapFactory { scale: 10.0 };
    let device_type: &'static RawDeviceType = Box::leak(Box::new(RawDeviceType::made_by("scaled tap", &FACTORY)));
    assert_eq!(device_type.data(), (&FACTORY as *const TapFactory).cast());
    let handle = DeviceHandle::create(device_type, &[(2, &2.0f64.to_le_bytes())]).expect("the factory makes a tap");
    assert_eq!(TapCalls::current(&handle, 1.0, 0.0, 3.0).0, [3.0, 20.0, 3.0], "bias 2 scaled by the factory's 10");
    assert_eq!(TapCalls::call(&handle, 1).expect_err("evaluate panics").status, status::FAULT);
}

#[test]
fn library_of_fills_its_header_over_device_types() {
    static DEVICE_TYPES: OnceLock<[RawDeviceType; 1]> = OnceLock::new();
    let device_types = DEVICE_TYPES.get_or_init(|| [Thunk::<Tap>::implemented("tap")]);
    let library = RawLibrary::of("taps", "build 1", device_types);
    assert_eq!((library.size as usize, library.minor), (size_of::<RawLibrary>(), MINOR));
    assert_eq!((library.name.as_str(), library.build.as_str(), library.device_types.len()), ("taps", "build 1", 1));
}

#[test]
fn an_element_given_for_a_single_value_is_refused_by_name_and_reaches_no_commit_queue() {
    let mut handle = DeviceHandle::create(Tap::device_type(), &[]).expect("the tap is created");
    let mut seen = 0;
    let refused = handle
        .react(4, &[], &mut |_: RequestedCommit<'_>| {
            seen += 1;
            status::OK
        })
        .expect_err("the misrouted commit is refused");
    assert_eq!((refused.status, refused.message.as_str()), (status::FAULT, "commit site 0 targets a single value, and element 1 was given"));
    assert_eq!(seen, 0, "the commit queue was not called");
}

/// A device that declares a reaction and writes no `react`.
struct Unwritten;

impl Unwritten {
    /// One reaction, on one event pin.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let event = builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        let mut reaction = ReactionSpecification::new("edge");
        reaction.triggered_by(event);
        builder.reaction(reaction);
        builder.freeze().expect("the shape freezes")
    }

    /// The device type.
    fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Unwritten>("unwritten"))
    }
}

impl DeviceImplementation for Unwritten {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Unwritten::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Unwritten, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

#[test]
fn core04_ac3_device_has_no_reactions_default_react_trait() {
    // CORE-04 AC 3: the default `react` of the trait returns `FAULT`, naming the position
    let mut handle = DeviceHandle::create(Unwritten::device_type(), &[]).expect("created");
    let refused = handle.react(0, &[], &mut |_: RequestedCommit<'_>| status::OK).expect_err("the default faults");
    assert_eq!(refused.status, status::FAULT);
    assert!(refused.message.contains("the device has no reaction at position 0"), "{}", refused.message);
}

#[test]
fn a_frame_of_reads_laid_down_once_is_called_with_the_values_written_into_it() {
    let parameters: [(u32, &[u8]); 2] = [(1, &5.0f64.to_le_bytes()), (2, &7.0f64.to_le_bytes())];
    let handle = DeviceHandle::create(Tap::device_type(), &parameters).expect("the tap is created");
    let mut frame = handle.read_frame(0);
    for (cell, value) in frame.bytes_mut().chunks_mut(8).zip([2.0f64, 0.5, 5.0]) {
        cell.copy_from_slice(&value.to_le_bytes());
    }
    assert_eq!(TapCalls::term_over(&handle, &frame).expect("the call runs"), 7.5);
    let copy = frame.clone();
    frame.bytes_mut()[..8].copy_from_slice(&4.0f64.to_le_bytes());
    assert_eq!(TapCalls::term_over(&handle, &frame).expect("a second call reads the new value"), 17.5);
    assert_eq!(TapCalls::term_over(&handle, &copy).expect("a copy has cells of its own"), 7.5);
    let other = DeviceHandle::create(Tap::device_type(), &parameters).expect("another tap");
    let refused = TapCalls::term_over(&other, &frame).expect_err("a frame of another instance");
    assert!(refused.to_string().contains("another instance"), "{refused}");
}
