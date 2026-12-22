//! The generic `extern "C"` entries over the authoring surface (ABI §8): `RawDeviceType::implemented_by::<D>`
//! over a `DeviceImplementation` and `RawDeviceType::made_by` over a `&'static` `DeviceFactory` (the factory then
//! being the device type's data) fill a device type with entries that lend the frame to the lens as a window, call
//! the device inside `catch_unwind`, and turn its result into a status and a failure message. No function unwinds
//! across the boundary.
//!
//! A parameter value reaches the device by its discrete pin; a read and a write by their positions, each one buffer
//! of the length the shape gives its aspect (a stimulus strength is one write of 16 bytes); a commit goes through
//! its commit site to the commit queue's one `commit` entry. A panic is a `FAULT`, and a device's request for another
//! shape is a `RESHAPE` only from `evaluate`.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::device::{DeviceFactory, DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use crate::lens::{CommitTargets, FunctionFrameLens, ReactionFrameLens};
use crate::raw::{
    List, RawCommitQueue, RawCreated, RawDeviceType, RawDiscretePin, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue, RawReactionFrame,
    RawShape, Str, linkage_kind, status,
};
use crate::shape::builder::SharedShape;
use crate::shape::frame_lengths::FrameLengths;
use crate::shape::index::{DiscretePinIndex, FunctionIndex, ReactionIndex};
use crate::shape::view::ShapeView;
use crate::validate::Validator;

/// The buffers of one call's frame as the raw frame holds them (ABI §8.1.3): the pointer list of the reads and of the
/// writes, and the length the shape gives each position. A lens cuts one buffer per access, so nothing is collected.
#[derive(Debug)]
pub(crate) struct FrameWindow<'a> {
    reads: *const *const u8,
    read_lengths: &'a [usize],
    writes: *const *mut u8,
    write_lengths: &'a [usize],
    lent: PhantomData<&'a mut [u8]>,
}

impl<'a> FrameWindow<'a> {
    /// The window over a frame's pointer lists, cut by `read_lengths` and `write_lengths`.
    ///
    /// # Safety
    ///
    /// `reads` points to `read_lengths.len()` pointers, each to `read_lengths[i]` bytes valid for `'a`; `writes` points
    /// to `write_lengths.len()` pointers, each to `write_lengths[i]` writable bytes valid for `'a`, no write buffer
    /// overlapping another buffer of the frame (ABI §8.1.3).
    unsafe fn new(reads: *const *const u8, read_lengths: &'a [usize], writes: *const *mut u8, write_lengths: &'a [usize]) -> FrameWindow<'a> {
        FrameWindow { reads, read_lengths, writes, write_lengths, lent: PhantomData }
    }

    /// The number of reads.
    pub(crate) fn read_count(&self) -> usize {
        self.read_lengths.len()
    }

    /// The number of writes.
    pub(crate) fn write_count(&self) -> usize {
        self.write_lengths.len()
    }

    /// The buffer of the read at `position`; `None` past the frame.
    pub(crate) fn read(&self, position: usize) -> Option<&'a [u8]> {
        let length = *self.read_lengths.get(position)?;
        if length == 0 {
            return Some(&[]);
        }
        // SAFETY: `new`'s contract: `position` is below the read count, so the pointer list holds it, and it points to
        // `length` bytes valid for `'a`.
        Some(unsafe { core::slice::from_raw_parts(*self.reads.add(position), length) })
    }

    /// The buffer of the write at `position`, lent while the window is borrowed; `None` past the frame.
    pub(crate) fn write(&mut self, position: usize) -> Option<&mut [u8]> {
        let length = *self.write_lengths.get(position)?;
        if length == 0 {
            return Some(&mut []);
        }
        // SAFETY: `new`'s contract: the pointer list holds `position`, its buffer is `length` writable bytes that no
        // other buffer overlaps, and `&mut self` lends one write buffer at a time.
        Some(unsafe { core::slice::from_raw_parts_mut(*self.writes.add(position), length) })
    }
}

/// An instance as the thunks see it: the device, the hold on its shape, the buffer lengths of its frames, and the
/// targets of the commit sites of each of its reactions, by which a commit is given its element; all taken once from
/// the shape it was created with.
struct ThunkInstance<T> {
    device: T,
    shape: SharedShape,
    lengths: FrameLengths,
    targets: Vec<CommitTargets>,
}

/// Entry `create` of `RawDeviceType::implemented_by::<D>`: makes an instance of `D` from the given values.
unsafe extern "C" fn create_implemented<D: DeviceImplementation>(
    device_type: *const RawDeviceType,
    values: List<RawParameterValue>,
    message: *mut RawFailureMessage,
) -> RawCreated {
    // SAFETY: ABI §2.1 "The library, its device types and their default shapes MUST stay valid": `device_type` and
    // its default shape are valid.
    unsafe { Thunk::<D>::create_from(device_type, values, message, |values| D::create(values)) }
}

/// Entry `create` of `RawDeviceType::made_by::<F>`: makes an instance through the device type's factory.
unsafe extern "C" fn create_made<F: DeviceFactory>(
    device_type: *const RawDeviceType,
    values: List<RawParameterValue>,
    message: *mut RawFailureMessage,
) -> RawCreated {
    // SAFETY: ABI §2.1: `device_type` is valid, and `made::<F>` set its `data` to a `&'static F`.
    let factory: &'static F = unsafe { &*(*device_type).data.cast::<F>() };
    // SAFETY: as above, `device_type` and its default shape are valid.
    unsafe { Thunk::<F::Instance>::create_from(device_type, values, message, |values| factory.create(values)) }
}

/// Entry `destroy` of a device type of the authoring surface: frees an instance holding a `T`.
unsafe extern "C" fn destroy_authored<T>(instance: *mut RawInstance) {
    // SAFETY: ABI §8.3: `instance` came from `create_implemented` or `create_made`, a `ThunkInstance<T>`, and is
    // destroyed once.
    unsafe { Thunk::<T>::destroy_instance(instance) }
}

/// Entry `evaluate` of `RawDeviceType::implemented_by::<D>`: runs function `index` of an instance of `D`.
unsafe extern "C" fn evaluate_implemented<D: DeviceImplementation>(instance: *mut RawInstance, index: u32, frame: *const RawFunctionFrame) -> u32 {
    // SAFETY: ABI §8.1 and §12: `instance` is a live `ThunkInstance<D>` from `create_implemented`, with no other call
    // on it in flight, and `frame` is one valid frame.
    unsafe { Thunk::<D>::evaluate_on(instance, index, frame, |device, function, lens| D::evaluate(device, function, lens)) }
}

/// Entry `evaluate` of `RawDeviceType::made_by::<F>`: runs function `index` of a factory's instance.
unsafe extern "C" fn evaluate_made<F: DeviceFactory>(instance: *mut RawInstance, index: u32, frame: *const RawFunctionFrame) -> u32 {
    // SAFETY: as in `evaluate_implemented`; `instance` is a live `ThunkInstance<F::Instance>` from `create_made`.
    unsafe { Thunk::<F::Instance>::evaluate_on(instance, index, frame, |device, function, lens| F::evaluate(device, function, lens)) }
}

/// Entry `react` of `RawDeviceType::implemented_by::<D>`: runs reaction `index` of an instance of `D`.
unsafe extern "C" fn react_implemented<D: DeviceImplementation>(instance: *mut RawInstance, index: u32, frame: *const RawReactionFrame) -> u32 {
    // SAFETY: as in `evaluate_implemented`; `frame` is one valid reaction frame.
    unsafe { Thunk::<D>::react_on(instance, index, frame, |device, reaction, lens| D::react(device, reaction, lens)) }
}

/// Entry `react` of `RawDeviceType::made_by::<F>`: runs reaction `index` of a factory's instance.
unsafe extern "C" fn react_made<F: DeviceFactory>(instance: *mut RawInstance, index: u32, frame: *const RawReactionFrame) -> u32 {
    // SAFETY: as in `evaluate_made`; `frame` is one valid reaction frame.
    unsafe { Thunk::<F::Instance>::react_on(instance, index, frame, |device, reaction, lens| F::react(device, reaction, lens)) }
}

/// The bodies of the `extern "C"` entries over `T`: a device, a factory, or the instance either makes. Each body runs
/// inside `guarded`, so no call unwinds into C; the entries themselves stay free functions, because their addresses
/// fill the device type's table.
pub struct Thunk<T>(PhantomData<T>);

impl<D: DeviceImplementation> Thunk<D> {
    /// The device type of `D`: its default shape and the entries over its lenses.
    pub fn implemented(name: &'static str) -> RawDeviceType {
        RawDeviceType {
            name: Str::from_static(name),
            default_shape: D::default_shape().as_raw(),
            data: core::ptr::null(),
            create: create_implemented::<D>,
            destroy: destroy_authored::<D>,
            evaluate: evaluate_implemented::<D>,
            react: react_implemented::<D>,
        }
    }
}

impl<F: DeviceFactory> Thunk<F> {
    /// The device type of a `&'static` factory: its default shape, the factory as the data, and the entries over its
    /// lenses.
    pub fn made(name: &'static str, factory: &'static F) -> RawDeviceType {
        RawDeviceType {
            name: Str::from_static(name),
            default_shape: factory.default_shape().as_raw(),
            data: (factory as *const F).cast::<c_void>(),
            create: create_made::<F>,
            destroy: destroy_authored::<F::Instance>,
            evaluate: evaluate_made::<F>,
            react: react_made::<F>,
        }
    }
}

impl<T> Thunk<T> {
    /// Writes `fault` into `message`, the text cut to the capacity at a character boundary.
    fn write_message(message: *mut RawFailureMessage, fault: &Fault) {
        if !message.is_null() {
            // SAFETY: ABI §8.1.4: a non-null `message` is one writable failure message for this call.
            unsafe { message.write(RawFailureMessage::of(fault.code, &fault.message)) };
        }
    }

    /// A request for another shape from an entry other than `evaluate`, made a fault: only `evaluate` returns
    /// `RESHAPE` (ABI §8.2, §8.5).
    fn without_reshape(fault: Fault, entry: &str) -> Fault {
        if !fault.reshape {
            return fault;
        }
        Fault::new(fault.code, format!("{entry} asked for another shape, which only evaluate may: {}", fault.message))
    }

    /// The message of a panic payload.
    fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
        if let Some(text) = payload.downcast_ref::<&str>() {
            format!("panic: {text}")
        } else if let Some(text) = payload.downcast_ref::<String>() {
            format!("panic: {text}")
        } else {
            "panic with a non-text payload".to_string()
        }
    }

    /// Runs `body` with no unwinding: a panic becomes a `FAULT` with its message.
    fn guarded(message: *mut RawFailureMessage, body: impl FnOnce() -> Result<u32, Fault>) -> u32 {
        let fault = match catch_unwind(AssertUnwindSafe(body)) {
            Ok(Ok(returned)) => return returned,
            Ok(Err(fault)) => fault,
            Err(payload) => Fault::new(0, Self::panic_message(payload.as_ref())),
        };
        Self::write_message(message, &fault);
        if fault.reshape { status::RESHAPE } else { status::FAULT }
    }

    /// The values `create` received, each checked against the parameters of the default shape: a value names a
    /// `PARAMETER` discrete pin and has a length ABI §2.5 allows (ABI §8.2).
    fn parameter_values<'v>(default_shape: &RawShape<'_>, values: List<'v, RawParameterValue<'v>>) -> Result<ParameterValues<'v>, Fault> {
        if !values.is_readable() {
            return Err(Fault::new(0, format!(
                "the value list is unreadable: stride {} for an element of {} bytes",
                values.stride(),
                size_of::<RawParameterValue>()
            )));
        }
        let mut given = Vec::with_capacity(values.len());
        for value in values.iter() {
            let pin = default_shape.discrete_pins.get(value.discrete_pin as usize).filter(|pin| pin.linkage.linkage_kind == linkage_kind::PARAMETER);
            let Some(pin) = pin else {
                return Err(Fault::new(0, format!("value for discrete pin {}, which is not a PARAMETER discrete pin of the default shape", value.discrete_pin)));
            };
            let bytes = value.bytes.as_slice();
            Self::check_length(value.discrete_pin, pin, bytes.len())?;
            given.push((DiscretePinIndex::at(value.discrete_pin), bytes));
        }
        Ok(ParameterValues::new(given))
    }

    /// A value of `length` bytes for `pin` has the size of its layout, or, on an array parameter, of every element
    /// in turn: the long form (ABI §2.5).
    fn check_length(index: u32, pin: &RawDiscretePin<'_>, length: usize) -> Result<(), Fault> {
        let element = pin.layout.size as usize;
        let every = (pin.present & 2 != 0).then(|| element.saturating_mul(pin.element_count as usize));
        if length == element || every == Some(length) {
            return Ok(());
        }
        let long = every.map_or_else(String::new, |every| format!(" or, for every element, {every}"));
        Err(Fault::new(0, format!("value for discrete pin {index} ({}) has {length} bytes, its layout {element}{long}", pin.name.as_str())))
    }

    /// The instance of `device`, created with `shape`: the shape validated, and the lengths and commit targets of its
    /// frames taken from it.
    fn instance_of(device: T, shape: SharedShape) -> Result<ThunkInstance<T>, Fault> {
        Validator::check(shape.raw()).map_err(|error| Fault::new(0, format!("the created shape is invalid: {error}")))?;
        let view = ShapeView::of(shape.raw()).map_err(|error| Fault::new(0, format!("the created shape is unreadable: {error}")))?;
        let lengths = FrameLengths::of(&view);
        let raw = shape.raw();
        let targets = raw.reactions.iter().map(|reaction| CommitTargets::of(raw, reaction)).collect();
        Ok(ThunkInstance { device, shape, lengths, targets })
    }

    /// The body of every `create`: checks each value against the default shape, calls `make`, validates the shape it
    /// returns and boxes the instance as a `ThunkInstance<T>`.
    ///
    /// # Safety
    ///
    /// `device_type` points to a live device type whose default shape is valid (ABI §2.1).
    unsafe fn create_from(
        device_type: *const RawDeviceType,
        values: List<RawParameterValue>,
        message: *mut RawFailureMessage,
        make: impl FnOnce(&ParameterValues<'_>) -> Result<(T, SharedShape), Fault>,
    ) -> RawCreated {
        let mut made = None;
        let returned = Self::guarded(message, || {
            // SAFETY: ABI §2.1: `device_type` and its default shape are valid.
            let default_shape: &RawShape = unsafe { &*(*device_type).default_shape };
            let values = Self::parameter_values(default_shape, values)?;
            let (device, shape) = make(&values).map_err(|fault| Self::without_reshape(fault, "create"))?;
            made = Some(Box::new(Self::instance_of(device, shape)?));
            Ok(status::OK)
        });
        match made {
            Some(instance) if returned == status::OK => {
                let shape = instance.shape.as_raw();
                RawCreated { status: status::OK, instance: Box::into_raw(instance).cast::<RawInstance>(), shape }
            }
            _ => RawCreated::failed(returned),
        }
    }

    /// Drops a `ThunkInstance<T>`; a panicking `Drop` does not unwind into C.
    ///
    /// # Safety
    ///
    /// `instance` is null or came from `Box::into_raw` of a `ThunkInstance<T>` in `create_from`, and is destroyed once.
    unsafe fn destroy_instance(instance: *mut RawInstance) {
        if instance.is_null() {
            return;
        }
        // SAFETY: ABI §8.3: the caller's contract above.
        let instance = unsafe { Box::from_raw(instance.cast::<ThunkInstance<T>>()) };
        // A panicking Drop must not unwind into C; the instance is gone either way.
        let _ = catch_unwind(AssertUnwindSafe(move || drop(instance)));
    }

    /// The body of every `evaluate`: makes the frame the lens's window and runs `run` on the instance inside
    /// `guarded`.
    ///
    /// # Safety
    ///
    /// `frame` is one valid function frame (ABI §8.4) and `instance` a live `ThunkInstance<T>` from `create_from`,
    /// with no other call on it in flight (ABI §12).
    unsafe fn evaluate_on(
        instance: *mut RawInstance,
        index: u32,
        frame: *const RawFunctionFrame,
        run: impl FnOnce(&T, FunctionIndex, &mut FunctionFrameLens<'_>) -> Result<(), Fault>,
    ) -> u32 {
        // SAFETY: ABI §8.1.2: `frame` is one function frame, whose first field is its size.
        if (unsafe { (*frame).size } as usize) < size_of::<RawFunctionFrame>() {
            // A frame this short may not reach `message`: the status alone says so (ABI §10).
            return status::FAULT;
        }
        // SAFETY: ABI §8.1.2: `frame` is one function frame.
        let message = unsafe { (*frame).message };
        Self::guarded(message, || {
            // SAFETY: ABI §12 "no two calls on one instance overlap": `instance` is a live `ThunkInstance<T>` from
            // `create_from`, shared for this call only.
            let instance = unsafe { &*instance.cast::<ThunkInstance<T>>() };
            // SAFETY: as above, `frame` is one valid function frame.
            let frame = unsafe { &*frame };
            let function = FunctionIndex::at(index);
            let lengths = &instance.lengths;
            let (Some(reads), Some(writes), Some(partials)) =
                (lengths.read_lengths_of(function), lengths.write_lengths_of(function), lengths.partials_of(function))
            else {
                return Err(Fault::new(0, format!("function {index} does not exist")));
            };
            // SAFETY: ABI §8.4: `reads` and `writes` hold one pointer per read and per write, each to a buffer of the
            // length the shape gives its aspect, and no write buffer overlaps another buffer.
            let window = unsafe { FrameWindow::new(frame.reads, reads, frame.writes, writes) };
            let (wanted, values): (&[u8], &mut [f64]) = if partials == 0 {
                (&[], &mut [])
            } else {
                // SAFETY: ABI §8.4: `wanted` and `partials` hold one entry per partial.
                unsafe { (core::slice::from_raw_parts(frame.wanted, partials), core::slice::from_raw_parts_mut(frame.partials, partials)) }
            };
            run(&instance.device, function, &mut FunctionFrameLens::over(window, wanted, values))?;
            Ok(status::OK)
        })
    }

    /// The body of every `react`: makes the frame the lens's window, sends each commit to the commit queue and runs `run` on the
    /// instance inside `guarded`; a request for another shape is a fault here.
    ///
    /// # Safety
    ///
    /// `frame` is one valid reaction frame (ABI §8.5) and `instance` a live `ThunkInstance<T>` from `create_from`,
    /// with no other call on it in flight (ABI §12).
    unsafe fn react_on(
        instance: *mut RawInstance,
        index: u32,
        frame: *const RawReactionFrame,
        run: impl FnOnce(&T, ReactionIndex, &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault>,
    ) -> u32 {
        // SAFETY: ABI §8.1.2: `frame` is one reaction frame, whose first field is its size.
        if (unsafe { (*frame).size } as usize) < size_of::<RawReactionFrame>() {
            // As for a short function frame: the status alone says so (ABI §10).
            return status::FAULT;
        }
        // SAFETY: ABI §8.1.2: `frame` is one reaction frame.
        let message = unsafe { (*frame).message };
        Self::guarded(message, || {
            // SAFETY: as in `evaluate_on`.
            let instance = unsafe { &*instance.cast::<ThunkInstance<T>>() };
            // SAFETY: `frame` is one valid reaction frame.
            let frame = unsafe { &*frame };
            let reaction = ReactionIndex::at(index);
            let (Some(entry), Some(reads), Some(targets)) = (
                instance.shape.raw().reactions.get(index as usize),
                instance.lengths.reaction_read_lengths_of(reaction),
                instance.targets.get(index as usize),
            ) else {
                return Err(Fault::new(0, format!("reaction {index} does not exist")));
            };
            // SAFETY: ABI §8.5: `reads` holds one pointer per read, each to a buffer of the length the shape gives its
            // aspect; a reaction has no write.
            let window = unsafe { FrameWindow::new(frame.reads, reads, core::ptr::null(), &[]) };
            // SAFETY: ABI §8.5: `commit_queue` is the caller's queue, valid for this call.
            let queue: &RawCommitQueue = unsafe { &*frame.commit_queue };
            if (queue.size as usize) < size_of::<RawCommitQueue>() {
                return Err(Fault::new(status::FAULT, format!("the commit queue's size {} does not reach its commit entry", queue.size)));
            }
            let context = frame.commit_queue_context;
            let sites = entry.commit_sites;
            let mut send = |site: u32, element: u64, offset: u32, bytes: &[u8], after: f64| -> u32 {
                let Some(declared) = sites.get(site as usize) else { return status::FAULT };
                if offset as u64 + bytes.len() as u64 > declared.length as u64 {
                    return status::FAULT;
                }
                // SAFETY: ABI §8.6 "It is called inside the `react` call that received this queue": this is that
                // call, and `bytes` lives for it.
                unsafe { (queue.commit)(context, site, element, declared.offset + offset, bytes.len() as u32, bytes.as_ptr(), after) }
            };
            let outcome = run(&instance.device, reaction, &mut ReactionFrameLens::over(window, &mut send, targets));
            Ok(match outcome.map_err(|fault| Self::without_reshape(fault, "react"))? {
                ReactionOutcome::Continue => status::OK,
                ReactionOutcome::Finish => status::FINISH,
            })
        })
    }
}
