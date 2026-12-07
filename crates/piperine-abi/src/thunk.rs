//! The generic `extern "C"` entry points over a `Device` (abi.md §2, §7):
//! `module::<D>(name)` (and `Thunk::module_with(name, factory)` for a `Factory`, the
//! factory then being the module's `data`) fills a `Module` with thunks that
//! cut the frame into the lenses' slices, call the device inside `catch_unwind`, and turn its
//! result into a status and a note. No function unwinds across the boundary.
//!
//! The same entries serve the authoring surface (ABI §8): `DeviceType::implemented_by::<D>` over a
//! `DeviceImplementation` and `DeviceType::made_by` over a `DeviceFactory` fill today's `Module`. A parameter
//! value reaches the device by its discrete pin, a write by its authored position (a stimulus strength spans the
//! cells `RE` and `IM`), a commit through its commit site; a panic is a `FAULT`, and a device's request for
//! another shape is a `RESHAPE` only from `evaluate`.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::device::{
    Device, DeviceEval, DeviceFactory, DeviceImplementation, Factory, DeviceFlow, Fault, DeviceReact, DeviceValues, ReactionOutcome,
};
use crate::lens::{CommitTargets, FunctionFrameLens, ReactionFrameLens, WriteStarts};
use crate::raw::{self, Created, CallInstance, Library, List, CallModule, NOTE_TEXT, Note, RawShape, Str, CallValue, linkage_kind, status};
use crate::shape::builder::SharedShape;
use crate::shape::index::{FunctionIndex, ReactionIndex};
use crate::shape::present_frames::PresentFrameMap;
use crate::shape::view::ShapeView;
use crate::validate::Validator;

/// An instance as the thunks see it: the device, the hold on its shape, and the present cells of its frames.
struct ThunkInstance<D> {
    device: D,
    shape: SharedShape,
    frames: PresentFrameMap,
}

/// The `Module` of device `D`: its prototype and its four entry points.
///
/// A plain `fn`, not `const fn`: it calls `D::prototype()`. It stays a free function, as
/// `library` does, because generated code spells `piperine_abi::thunk::{library, module}`
/// and the transpile goldens pin that text.
pub fn module<D: Device>(name: &'static str) -> CallModule {
    CallModule {
        name: Str::from_static(name),
        prototype: D::prototype().as_raw(),
        data: core::ptr::null(),
        create: create::<D>,
        destroy: destroy::<D>,
        eval: eval::<D>,
        react: react::<D>,
    }
}

/// The value `piperine_abi_1()` returns, over modules built once (for example
/// behind a `OnceLock`).
pub fn library(name: &'static str, build: &'static str, modules: &'static [CallModule]) -> Library {
    Library::of(name, build, modules)
}

/// Entry `create` of `module::<D>`: makes an instance of `D` from the given values.
unsafe extern "C" fn create<D: Device>(module: *const CallModule, values: List<CallValue>, note: *mut Note) -> Created {
    // SAFETY: abi.md §12 "The library and its prototypes live until the
    // process ends": `module` and its prototype are valid.
    unsafe { Thunk::<D>::create_from(module, values, note, D::create) }
}

/// Entry `create` of `Thunk::<F>::module_with`: makes an instance through the module's factory.
unsafe extern "C" fn create_with<F: Factory>(module: *const CallModule, values: List<CallValue>, note: *mut Note) -> Created {
    // SAFETY: abi.md §12 "The library and its prototypes live until the
    // process ends": `module` is valid, and `module_with::<F>` set its `data`
    // to a `&'static F`.
    let factory: &'static F = unsafe { &*(*module).data.cast::<F>() };
    // SAFETY: as above, `module` and its prototype are valid.
    unsafe { Thunk::<F::Instance>::create_from(module, values, note, |v| factory.create(v)) }
}

/// Entry `destroy` of `module::<D>`: frees an instance of `D`.
unsafe extern "C" fn destroy<D: Device>(instance: *mut CallInstance) {
    // SAFETY: abi.md §2 "destroy(instance) frees the instance": `instance`
    // came from `create::<D>`, a `ThunkInstance<D>`, and is destroyed once.
    unsafe { Thunk::<D>::destroy_instance(instance) }
}

/// Entry `destroy` of `Thunk::<F>::module_with`: frees an instance the factory made.
unsafe extern "C" fn destroy_with<F: Factory>(instance: *mut CallInstance) {
    // SAFETY: abi.md §2 "destroy(instance) frees the instance": `instance`
    // came from `create_with::<F>`, a `ThunkInstance<F::Instance>`, destroyed once.
    unsafe { Thunk::<F::Instance>::destroy_instance(instance) }
}

/// Entry `eval` of `module::<D>`: runs function `k` of an instance of `D` on a frame.
unsafe extern "C" fn eval<D: Device>(instance: *mut CallInstance, k: u32, frame: *const raw::CallEval) -> u32 {
    // SAFETY: abi.md §3 "Every pointer is non-null" and §12 "No two calls on
    // one instance overlap": `instance` is a live `ThunkInstance<D>` from `create::<D>`.
    unsafe { Thunk::<D>::eval_on(instance, k, frame, |device, k, mut cx| D::eval(device, k, &mut cx)) }
}

/// Entry `eval` of `Thunk::<F>::module_with`: runs function `k` of a factory's instance.
unsafe extern "C" fn eval_with<F: Factory>(instance: *mut CallInstance, k: u32, frame: *const raw::CallEval) -> u32 {
    // SAFETY: as in `eval::<D>`; `instance` is a live `ThunkInstance<F::Instance>` from
    // `create_with::<F>`.
    unsafe { Thunk::<F::Instance>::eval_on(instance, k, frame, |device, k, mut cx| F::eval(device, k, &mut cx)) }
}

/// Entry `react` of `module::<D>`: runs reaction `k` of an instance of `D` on a frame.
unsafe extern "C" fn react<D: Device>(instance: *mut CallInstance, k: u32, frame: *const raw::CallReact) -> u32 {
    // SAFETY: abi.md §3 "Every pointer is non-null" and §12 "No two calls on
    // one instance overlap": `instance` is a live `ThunkInstance<D>` from `create::<D>`.
    unsafe { Thunk::<D>::react_on(instance, k, frame, |device, k, mut cx| D::react(device, k, &mut cx)) }
}

/// Entry `react` of `Thunk::<F>::module_with`: runs reaction `k` of a factory's instance.
unsafe extern "C" fn react_with<F: Factory>(instance: *mut CallInstance, k: u32, frame: *const raw::CallReact) -> u32 {
    // SAFETY: as in `react::<D>`; `instance` is a live `ThunkInstance<F::Instance>`
    // from `create_with::<F>`.
    unsafe { Thunk::<F::Instance>::react_on(instance, k, frame, |device, k, mut cx| F::react(device, k, &mut cx)) }
}

/// Entry `create` of `DeviceType::implemented_by::<D>`: makes an instance of `D` from the given values.
unsafe extern "C" fn create_implemented<D: DeviceImplementation>(module: *const CallModule, values: List<CallValue>, note: *mut Note) -> Created {
    // SAFETY: abi.md §12 "The library and its prototypes live until the
    // process ends": `module` and its prototype are valid.
    unsafe { Thunk::<AuthoredInstance<D>>::create_from(module, values, note, |values| Thunk::<D>::create_instance(values)) }
}

/// Entry `create` of `DeviceType::made_by::<F>`: makes an instance through the device type's factory.
unsafe extern "C" fn create_made<F: DeviceFactory>(module: *const CallModule, values: List<CallValue>, note: *mut Note) -> Created {
    // SAFETY: abi.md §12 "The library and its prototypes live until the
    // process ends": `module` is valid, and `made::<F>` set its `data` to a `&'static F`.
    let factory: &'static F = unsafe { &*(*module).data.cast::<F>() };
    // SAFETY: as above, `module` and its prototype are valid.
    unsafe { Thunk::<AuthoredInstance<F::Instance>>::create_from(module, values, note, |values| Thunk::<F>::make_instance(factory, values)) }
}

/// Entry `destroy` of a device type of the authoring surface: frees an instance holding a `T`.
unsafe extern "C" fn destroy_authored<T>(instance: *mut CallInstance) {
    // SAFETY: abi.md §2 "destroy(instance) frees the instance": `instance` came from
    // `create_implemented` or `create_made`, a `ThunkInstance<AuthoredInstance<T>>`, destroyed once.
    unsafe { Thunk::<AuthoredInstance<T>>::destroy_instance(instance) }
}

/// Entry `eval` of `DeviceType::implemented_by::<D>`: runs function `k` of an instance of `D` through its lens.
unsafe extern "C" fn evaluate_implemented<D: DeviceImplementation>(instance: *mut CallInstance, k: u32, frame: *const raw::CallEval) -> u32 {
    // SAFETY: as in `eval::<D>`; `instance` is a live `ThunkInstance<AuthoredInstance<D>>` from `create_implemented`.
    unsafe { Thunk::<AuthoredInstance<D>>::eval_on(instance, k, frame, |authored, k, cx| authored.evaluate(k, cx, D::evaluate)) }
}

/// Entry `eval` of `DeviceType::made_by::<F>`: runs function `k` of a factory's instance through its lens.
unsafe extern "C" fn evaluate_made<F: DeviceFactory>(instance: *mut CallInstance, k: u32, frame: *const raw::CallEval) -> u32 {
    // SAFETY: as in `eval::<D>`; `instance` is a live `ThunkInstance<AuthoredInstance<F::Instance>>` from `create_made`.
    unsafe { Thunk::<AuthoredInstance<F::Instance>>::eval_on(instance, k, frame, |authored, k, cx| authored.evaluate(k, cx, F::evaluate)) }
}

/// Entry `react` of `DeviceType::implemented_by::<D>`: runs reaction `k` of an instance of `D` through its lens.
unsafe extern "C" fn react_implemented<D: DeviceImplementation>(instance: *mut CallInstance, k: u32, frame: *const raw::CallReact) -> u32 {
    // SAFETY: as in `react::<D>`; `instance` is a live `ThunkInstance<AuthoredInstance<D>>` from `create_implemented`.
    unsafe { Thunk::<AuthoredInstance<D>>::react_on(instance, k, frame, |authored, k, cx| authored.react(k, cx, D::react)) }
}

/// Entry `react` of `DeviceType::made_by::<F>`: runs reaction `k` of a factory's instance through its lens.
unsafe extern "C" fn react_made<F: DeviceFactory>(instance: *mut CallInstance, k: u32, frame: *const raw::CallReact) -> u32 {
    // SAFETY: as in `react::<D>`; `instance` is a live `ThunkInstance<AuthoredInstance<F::Instance>>` from `create_made`.
    unsafe { Thunk::<AuthoredInstance<F::Instance>>::react_on(instance, k, frame, |authored, k, cx| authored.react(k, cx, F::react)) }
}

/// A device of the authoring surface as the thunks hold it: the device, where the writes of each of its functions
/// start among the cells of the present frame, and the targets of the commit sites of each of its reactions, by which
/// a commit is routed to the host's `commit` or `commit_element`; both taken once from the shape it was created with.
struct AuthoredInstance<T> {
    device: T,
    starts: Vec<WriteStarts>,
    targets: Vec<CommitTargets>,
}

impl<T> AuthoredInstance<T> {
    /// The device created with `shape`.
    fn of(device: T, shape: &SharedShape) -> Self {
        let raw = shape.raw();
        let targets = raw.reactions.iter().map(|reaction| CommitTargets::of(raw, reaction)).collect();
        let frames = ShapeView::of(raw).map(|view| PresentFrameMap::of(&view)).unwrap_or_default();
        let starts = (0..raw.functions.len() as u32).filter_map(|function| frames.write_starts(FunctionIndex::at(function))).map(WriteStarts::of).collect();
        Self { device, starts, targets }
    }

    /// Runs function `k` through a lens over `frame`.
    fn evaluate(
        &self,
        k: u32,
        frame: DeviceEval<'_>,
        run: impl FnOnce(&T, FunctionIndex, &mut FunctionFrameLens<'_>) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let Some(starts) = self.starts.get(k as usize) else {
            return Err(Fault::new(0, format!("function {k} does not exist")));
        };
        run(&self.device, FunctionIndex::at(k), &mut FunctionFrameLens::new(frame, starts))
    }

    /// Runs reaction `k` through a lens over `frame`; a request for another shape is a fault here.
    fn react<'call>(
        &'call self,
        k: u32,
        frame: DeviceReact<'call>,
        run: impl FnOnce(&T, ReactionIndex, &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault>,
    ) -> Result<DeviceFlow, Fault> {
        let Some(targets) = self.targets.get(k as usize) else {
            return Err(Fault::new(0, format!("reaction {k} does not exist")));
        };
        let outcome = run(&self.device, ReactionIndex::at(k), &mut ReactionFrameLens::new(frame, targets));
        match outcome.map_err(|fault| Thunk::<T>::without_reshape(fault, "react"))? {
            ReactionOutcome::Continue => Ok(DeviceFlow::Continue),
            ReactionOutcome::Finish => Ok(DeviceFlow::Finish),
        }
    }
}

/// The bodies of the `extern "C"` entry points over `T`: a device, a factory, or the instance either
/// makes. Each body runs inside `guarded`, so no call unwinds into C; the entry points themselves
/// stay free functions, because their addresses fill the `Module`'s table.
pub struct Thunk<T>(PhantomData<T>);

impl<F: Factory> Thunk<F> {
    /// The `Module` of a `&'static` factory: its prototype, the factory as the
    /// module's `data`, and four entry points that read the factory (`create`) or
    /// run the instance it made (`eval`, `react`, `destroy`) with the same checks
    /// and the same `catch_unwind` as `module::<D>`.
    pub fn module_with(name: &'static str, factory: &'static F) -> CallModule {
        CallModule {
            name: Str::from_static(name),
            prototype: factory.prototype().as_raw(),
            data: (factory as *const F).cast::<c_void>(),
            create: create_with::<F>,
            destroy: destroy_with::<F>,
            eval: eval_with::<F>,
            react: react_with::<F>,
        }
    }
}

impl<D: DeviceImplementation> Thunk<D> {
    /// The device type of `D`: its default shape as the prototype, and the entries over its lenses.
    pub fn implemented(name: &'static str) -> CallModule {
        CallModule {
            name: Str::from_static(name),
            prototype: D::default_shape().as_raw(),
            data: core::ptr::null(),
            create: create_implemented::<D>,
            destroy: destroy_authored::<D>,
            eval: evaluate_implemented::<D>,
            react: react_implemented::<D>,
        }
    }

    /// The body of `create_implemented`: the values by discrete pin, the device, and where its writes start.
    fn create_instance(values: &DeviceValues<'_>) -> Result<(AuthoredInstance<D>, SharedShape), Fault> {
        let parameters = values.by_discrete_pin(D::default_shape())?;
        let (device, shape) = D::create(&parameters).map_err(|fault| Self::without_reshape(fault, "create"))?;
        Ok((AuthoredInstance::of(device, &shape), shape))
    }
}

impl<F: DeviceFactory> Thunk<F> {
    /// The device type of a `&'static` factory: its default shape as the prototype, the factory as the data, and
    /// the entries over its lenses.
    pub fn made(name: &'static str, factory: &'static F) -> CallModule {
        CallModule {
            name: Str::from_static(name),
            prototype: factory.default_shape().as_raw(),
            data: (factory as *const F).cast::<c_void>(),
            create: create_made::<F>,
            destroy: destroy_authored::<F::Instance>,
            eval: evaluate_made::<F>,
            react: react_made::<F>,
        }
    }

    /// The body of `create_made`: the values by discrete pin, the instance the factory makes, and where its
    /// writes start.
    fn make_instance(factory: &F, values: &DeviceValues<'_>) -> Result<(AuthoredInstance<F::Instance>, SharedShape), Fault> {
        let parameters = values.by_discrete_pin(factory.default_shape())?;
        let (instance, shape) = factory.create(&parameters).map_err(|fault| Self::without_reshape(fault, "create"))?;
        Ok((AuthoredInstance::of(instance, &shape), shape))
    }
}

impl<T> Thunk<T> {
    /// Writes `fault` into `note`, the message cut to the note's capacity at a
    /// character boundary.
    fn write_note(note: *mut Note, fault: &Fault) {
        let text = fault.message.as_str();
        let mut cut = text.len().min(NOTE_TEXT);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let mut filled = Note { code: fault.code, len: cut as u32, text: [0; NOTE_TEXT] };
        filled.text[..cut].copy_from_slice(&text.as_bytes()[..cut]);
        if !note.is_null() {
            // SAFETY: abi.md §3 "Every pointer is non-null and has the length the
            // shape says": a non-null `note` is one writable `Note` for this call.
            unsafe { note.write(filled) };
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
        if let Some(s) = payload.downcast_ref::<&str>() {
            format!("panic: {s}")
        } else if let Some(s) = payload.downcast_ref::<String>() {
            format!("panic: {s}")
        } else {
            "panic with a non-text payload".to_string()
        }
    }

    /// Runs `body` with no unwinding: a panic becomes a `FAULT` with its message.
    fn guarded(note: *mut Note, body: impl FnOnce() -> Result<u32, Fault>) -> u32 {
        let fault = match catch_unwind(AssertUnwindSafe(body)) {
            Ok(Ok(s)) => return s,
            Ok(Err(f)) => f,
            Err(payload) => Fault::new(0, Self::panic_message(payload.as_ref())),
        };
        Self::write_note(note, &fault);
        if fault.reshape { status::RESHAPE } else { status::FAULT }
    }

    /// `count` slices of `lens[i]` bytes from an array of pointers.
    ///
    /// # Safety
    ///
    /// `ptrs` points to `lens.len()` pointers, each to `lens[i]` bytes valid for `'a`.
    unsafe fn cut<'a>(ptrs: *const *const u8, lens: &[usize]) -> Vec<&'a [u8]> {
        if lens.is_empty() {
            return Vec::new();
        }
        // SAFETY: abi.md §3 Eval/React: `input` is `[reads.len]` pointers, each to
        // the bytes of its read cell (the caller's contract above).
        let ptrs = unsafe { core::slice::from_raw_parts(ptrs, lens.len()) };
        ptrs.iter()
            .zip(lens)
            .map(|(p, n)| {
                if *n == 0 {
                    &[][..]
                } else {
                    // SAFETY: abi.md §3 Eval: "the bytes of each read cell", `n` of them.
                    unsafe { core::slice::from_raw_parts(*p, *n) }
                }
            })
            .collect()
    }

    /// As `cut`, for the mutable output buffers.
    ///
    /// # Safety
    ///
    /// `ptrs` points to `lens.len()` pointers, each to `lens[i]` writable bytes
    /// valid for `'a`, no two overlapping.
    unsafe fn cut_mut<'a>(ptrs: *const *mut u8, lens: &[usize]) -> Vec<&'a mut [u8]> {
        if lens.is_empty() {
            return Vec::new();
        }
        // SAFETY: abi.md §3 Eval: `output` is `[writes.len]` pointers.
        let ptrs = unsafe { core::slice::from_raw_parts(ptrs, lens.len()) };
        ptrs.iter()
            .zip(lens)
            .map(|(p, n)| {
                if *n == 0 {
                    &mut [][..]
                } else {
                    // SAFETY: abi.md §3 Eval: "a buffer per written cell", one per
                    // write, so no two alias.
                    unsafe { core::slice::from_raw_parts_mut(*p, *n) }
                }
            })
            .collect()
    }

    /// The body of every `create`: checks each value against the prototype's
    /// `PARAM` pins, calls `make`, validates the shape it returns and boxes the
    /// instance as a `ThunkInstance<T>`.
    ///
    /// # Safety
    ///
    /// `module` points to a live `Module` whose prototype is valid (abi.md §12).
    unsafe fn create_from(
        module: *const CallModule,
        values: List<CallValue>,
        note: *mut Note,
        make: impl FnOnce(&DeviceValues<'_>) -> Result<(T, SharedShape), Fault>,
    ) -> Created {
        let failed = Created { status: status::FAULT, instance: core::ptr::null_mut(), shape: core::ptr::null() };
        let mut made = None;
        let s = Self::guarded(note, || {
            // SAFETY: abi.md §12 "The library and its prototypes live until the
            // process ends": `module` and its prototype are valid.
            let proto: &RawShape = unsafe { &*(*module).prototype };
            if !values.is_readable() {
                return Err(Fault::new(0, format!(
                    "the value list is unreadable: stride {} for an element of {} bytes",
                    values.stride(),
                    size_of::<CallValue>()
                )));
            }
            let mut given = Vec::with_capacity(values.len());
            for v in values.iter() {
                let pin = proto.discrete_pins.get(v.pin as usize).filter(|p| p.linkage.linkage_kind == linkage_kind::PARAMETER);
                let Some(pin) = pin else {
                    return Err(Fault::new(0, format!("value for pin {}, which is not a PARAMETER discrete pin of the prototype", v.pin)));
                };
                let bytes = v.bytes.as_slice();
                if bytes.len() != pin.layout.size as usize {
                    return Err(Fault::new(0, format!(
                        "value for pin {} ({}) has {} bytes, its layout {}",
                        v.pin,
                        pin.name.as_str(),
                        bytes.len(),
                        pin.layout.size
                    )));
                }
                given.push((v.pin, bytes));
            }
            let (device, shape) = make(&DeviceValues::new(given))?;
            Validator::check(shape.raw()).map_err(|e| Fault::new(0, format!("the created shape is invalid: {e}")))?;
            let view = ShapeView::of(shape.raw()).map_err(|e| Fault::new(0, format!("the created shape is unreadable: {e}")))?;
            let frames = PresentFrameMap::of(&view);
            made = Some(Box::new(ThunkInstance { device, shape, frames }));
            Ok(status::OK)
        });
        match made {
            Some(inst) if s == status::OK => {
                let shape = inst.shape.as_raw();
                Created { status: status::OK, instance: Box::into_raw(inst).cast::<CallInstance>(), shape }
            }
            _ => Created { status: s, ..failed },
        }
    }

    /// Drops a `ThunkInstance<T>`; a panicking `Drop` does not unwind into C.
    ///
    /// # Safety
    ///
    /// `instance` is null or came from `Box::into_raw` of a `ThunkInstance<T>` in
    /// `create_from`, and is destroyed once.
    unsafe fn destroy_instance(instance: *mut CallInstance) {
        if instance.is_null() {
            return;
        }
        // SAFETY: abi.md §2 "destroy(instance) frees the instance": the caller's
        // contract above.
        let inst = unsafe { Box::from_raw(instance.cast::<ThunkInstance<T>>()) };
        // A panicking Drop must not unwind into C; the instance is gone either way.
        let _ = catch_unwind(AssertUnwindSafe(move || drop(inst)));
    }

    /// The body of every `eval`: cuts the frame into the lens's slices and runs
    /// `run` on the instance inside `guarded`.
    ///
    /// # Safety
    ///
    /// `frame` is one valid `raw::CallEval` (abi.md §3) and `instance` a live
    /// `ThunkInstance<T>` from `create_from`, with no other call on it in flight (§12).
    unsafe fn eval_on(
        instance: *mut CallInstance,
        k: u32,
        frame: *const raw::CallEval,
        run: impl FnOnce(&T, u32, DeviceEval<'_>) -> Result<(), Fault>,
    ) -> u32 {
        // SAFETY: abi.md §3 "Every pointer is non-null": `frame` is one `raw::CallEval`.
        let note = unsafe { (*frame).note };
        Self::guarded(note, || {
            // SAFETY: abi.md §12 "No two calls on one instance overlap": `instance`
            // is a live `ThunkInstance<T>` from `create_from`, shared for this call only.
            let inst = unsafe { &*instance.cast::<ThunkInstance<T>>() };
            // SAFETY: as above, `frame` is one valid `raw::CallEval`.
            let frame = unsafe { &*frame };
            let shape = inst.shape.raw();
            let Some(f) = shape.functions.get(k as usize) else {
                return Err(Fault::new(0, format!("function {k} does not exist")));
            };
            let function = FunctionIndex::at(k);
            let (Some(reads), Some(writes)) = (inst.frames.read_lengths(function), inst.frames.write_lengths(function)) else {
                return Err(Fault::new(0, format!("function {k} names a cell its shape does not have")));
            };
            let n = f.partials.len();
            // SAFETY: abi.md §3 Eval: `input`/`output` hold one pointer per read
            // and write cell, each with the cell's length (computed from the shape).
            let (input, output) = unsafe { (Self::cut(frame.input, reads), Self::cut_mut(frame.output, writes)) };
            let (seed, jac): (&[u8], &mut [f64]) = if n == 0 {
                (&[], &mut [])
            } else {
                // SAFETY: abi.md §3 Eval: `seed` and `jac` hold `[partials.len]`.
                unsafe { (core::slice::from_raw_parts(frame.seed, n), core::slice::from_raw_parts_mut(frame.jacobian, n)) }
            };
            run(&inst.device, k, DeviceEval::new(input, output, seed, jac))?;
            Ok(status::OK)
        })
    }

    /// The body of every `react`: cuts the frame, routes commits to the host and
    /// runs `run` on the instance inside `guarded`.
    ///
    /// # Safety
    ///
    /// `frame` is one valid `raw::CallReact` (abi.md §3) and `instance` a live
    /// `ThunkInstance<T>` from `create_from`, with no other call on it in flight (§12).
    unsafe fn react_on(
        instance: *mut CallInstance,
        k: u32,
        frame: *const raw::CallReact,
        run: impl for<'call> FnOnce(&'call T, u32, DeviceReact<'call>) -> Result<DeviceFlow, Fault>,
    ) -> u32 {
        // SAFETY: abi.md §3 "Every pointer is non-null": `frame` is one `raw::CallReact`.
        let note = unsafe { (*frame).note };
        Self::guarded(note, || {
            // SAFETY: as in `eval_on`.
            let inst = unsafe { &*instance.cast::<ThunkInstance<T>>() };
            // SAFETY: `frame` is one valid `raw::CallReact`.
            let frame = unsafe { &*frame };
            let shape = inst.shape.raw();
            let Some(r) = shape.reactions.get(k as usize) else {
                return Err(Fault::new(0, format!("reaction {k} does not exist")));
            };
            let Some(reads) = inst.frames.reaction_read_lengths(ReactionIndex::at(k)) else {
                return Err(Fault::new(0, format!("reaction {k} names a cell its shape does not have")));
            };
            // SAFETY: abi.md §3 React: `input` holds one pointer per read cell.
            let input = unsafe { Self::cut(frame.input, reads) };
            // SAFETY: abi.md §3 React: `host` is the solver's `Host` for this call.
            let commit = unsafe { (*frame.host).commit };
            // SAFETY: as above; a host whose `size` reaches `commit_element` has it (abi.md §3, `Host.size`).
            let commit_element = unsafe {
                let host = &*frame.host;
                (host.size as usize >= size_of::<raw::Host>()).then_some(host.commit_element)
            };
            let host_data = frame.host_data;
            let statements = r.commit_sites;
            let mut sink = |statement: u32, offset: u32, bytes: &[u8], after: f64| -> u32 {
                let Some(declared) = statements.get(statement as usize) else { return status::FAULT };
                if offset as u64 + bytes.len() as u64 > declared.length as u64 {
                    return status::FAULT;
                }
                // SAFETY: abi.md §2 entry 6 and §12 "`commit` is called only inside
                // the `react` that received the `Host`": this is that call.
                unsafe { commit(host_data, statement, declared.offset + offset, bytes.len() as u32, bytes.as_ptr(), after) }
            };
            let mut element_sink = |statement: u32, element: u64, offset: u32, bytes: &[u8], after: f64| -> u32 {
                let Some(declared) = statements.get(statement as usize) else { return status::FAULT };
                let Some(commit_element) = commit_element else { return status::FAULT };
                if offset as u64 + bytes.len() as u64 > declared.length as u64 {
                    return status::FAULT;
                }
                // SAFETY: as for `commit` above.
                unsafe {
                    commit_element(host_data, statement, element, declared.offset + offset, bytes.len() as u32, bytes.as_ptr(), after)
                }
            };
            let cx = DeviceReact::with_elements(input, &mut sink, &mut element_sink);
            Ok(match run(&inst.device, k, cx)? {
                DeviceFlow::Continue => status::OK,
                DeviceFlow::Finish => status::FINISH,
            })
        })
    }
}
