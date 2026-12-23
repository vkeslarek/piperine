//! The MCU core as a device of the ABI: `McuDevice<F>` runs the firmware `F` (design §3.4 step 1, §3.5).
//!
//! `create` reads the four timing params (`STRUCTURAL`, so a change re-creates the instance) and refuses a library
//! built with `panic = "abort"`. The reaction `run` starts the firmware at `start`: outside a transient it commits
//! nothing, so the ports keep their initial values (every pad released, no pull, every DAC code 0); in a transient it
//! drops the run of an earlier analysis, which stops and joins its thread, converts the params into ticks of the
//! resolution and starts a new thread whose first act is `F::setup`. Dropping the instance (`destroy`) drops the run
//! the same way.

use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::builder::SharedShape;
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex};

use crate::clock::FirmwareClock;
use crate::firmware::Firmware;
use crate::link::{FirmwareLink, FirmwarePort, Resume};
use crate::mcu::Mcu;
use crate::reaction::{RunInputs, CoreRun, McuFault};
use crate::shape::{DEFAULT_TIMING, McuShape};
use crate::tick::{FirmwareTiming, TickLength, TimingParams};

/// How the library that holds the core unwinds a panic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanicStrategy {
    /// A panic unwinds: a firmware panic becomes a run fault.
    Unwind,
    /// A panic aborts the process: a firmware panic would abort the simulator.
    Abort,
}

impl PanicStrategy {
    /// The strategy this build was compiled with.
    pub const fn of_this_build() -> PanicStrategy {
        if cfg!(panic = "abort") { PanicStrategy::Abort } else { PanicStrategy::Unwind }
    }

    /// `Ok` for `Unwind`; for `Abort`, the fault `create` returns.
    pub fn check(self) -> Result<(), Fault> {
        match self {
            PanicStrategy::Unwind => Ok(()),
            PanicStrategy::Abort => Err(Fault::new(
                McuFault::BUILD,
                "the firmware library was built with panic = \"abort\": a firmware panic would abort the simulator; build the cdylib with panic = \"unwind\"",
            )),
        }
    }
}

/// One instance of the MCU core running the firmware `F`.
pub struct McuDevice<F> {
    /// The timing params, in seconds, as `create` read them.
    timing: TimingParams,
    /// The run of the present transient; `None` outside one.
    run: Mutex<Option<CoreRun>>,
    /// The firmware type; `fn() -> F` keeps the device `Send` whatever `F` is (a firmware is never sent).
    firmware: PhantomData<fn() -> F>,
}

impl<F: Firmware> McuDevice<F> {
    /// The timing params of `values`, each one not given at its default.
    fn timing_of(values: &ParameterValues<'_>) -> TimingParams {
        let pins = McuShape::get().pins.timing;
        TimingParams {
            call_cost: values.real(pins.call_cost).unwrap_or(DEFAULT_TIMING.call_cost),
            loop_cost: values.real(pins.loop_cost).unwrap_or(DEFAULT_TIMING.loop_cost),
            lookahead: values.real(pins.lookahead).unwrap_or(DEFAULT_TIMING.lookahead),
            watchdog: values.real(pins.watchdog).unwrap_or(DEFAULT_TIMING.watchdog),
        }
    }

    /// The run of a transient that starts at the instant `inputs` reads: the params in ticks of the resolution
    /// (a cost under one tick is the fault, naming the param and the resolution), and a new firmware thread.
    fn start(&self, inputs: &RunInputs) -> Result<CoreRun, Fault> {
        let timing = TickLength::new(inputs.resolution)
            .and_then(|resolution| FirmwareTiming::of(resolution, self.timing))
            .map_err(|refused| Fault::new(McuFault::TIMING, format!("the firmware cannot start: {refused}")))?;
        let name = std::any::type_name::<F>();
        let link = FirmwareLink::spawn(name, timing.watchdog, move |port, first| McuDevice::<F>::firmware_thread(port, timing, first))
            .map_err(|error| Fault::new(McuFault::FIRMWARE, format!("the firmware thread of `{name}` cannot start: {error}")))?;
        Ok(CoreRun::new(link, timing, inputs.tick))
    }

    /// The body of the firmware thread: `setup`, then `loop_once` for ever, `loop_cost` before each pass. It ends
    /// only by the unwind of a stop, or by a panic, which the thread reports.
    fn firmware_thread(port: Rc<FirmwarePort>, timing: FirmwareTiming, first: Resume) {
        let clock = FirmwareClock::start(port, timing, first);
        let mut mcu = Mcu::new(Rc::clone(&clock));
        let mut firmware = F::setup(&mut mcu);
        loop {
            clock.end_loop();
            firmware.loop_once(&mut mcu);
        }
    }
}

impl<F: Firmware> DeviceImplementation for McuDevice<F> {
    fn default_shape() -> &'static SharedShape {
        &McuShape::get().shape
    }

    /// Refuses a `panic = "abort"` build and a timing param that is not finite or not positive, naming it.
    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        PanicStrategy::of_this_build().check()?;
        let timing = McuDevice::<F>::timing_of(values);
        timing.check().map_err(|refused| Fault::new(McuFault::TIMING, refused.to_string()))?;
        let device = McuDevice { timing, run: Mutex::new(None), firmware: PhantomData };
        Ok((device, McuShape::get().shape.clone()))
    }

    /// `adc_reply_changed`: fires `adc_ready` when an element of `adc_reply` changed in this microstep.
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() != 0 {
            return Err(Fault::unknown_function(function));
        }
        let pins = McuShape::get().pins.reply_changed;
        let mut changed = false;
        for position in pins.changed {
            changed |= frame.read::<u8>(position)? != 0;
        }
        frame.write(pins.adc_ready, &u8::from(changed))
    }

    /// `run`: at `start`, ends the run of an earlier analysis and, in a transient, starts a new one; then lets the
    /// run of this transient react.
    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        if reaction.position() != 0 {
            return Err(Fault::unknown_reaction(reaction));
        }
        let pins = McuShape::get().pins;
        let inputs = RunInputs::read(frame, &pins.reads)?;
        let mut run = self.run.lock().unwrap_or_else(PoisonError::into_inner);
        if inputs.start {
            // Dropping the run stops its thread and joins it, at most one watchdog later.
            *run = None;
            if inputs.transient {
                *run = Some(self.start(&inputs)?);
            }
        }
        if let Some(run) = run.as_mut() {
            run.react(&inputs, frame, &pins.sites)?;
        }
        Ok(ReactionOutcome::Continue)
    }
}
