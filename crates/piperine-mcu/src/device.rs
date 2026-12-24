//! The core as a device of the ABI: `McuDevice<F>` runs the firmware `F`.
//!
//! `create` reads the params (`STRUCTURAL`, so a change re-creates the instance) and refuses a library built with
//! `panic = "abort"`. The reaction `run` starts the firmware at `start`: outside a transient it commits nothing, so the
//! ports keep their initial values (every pad released, no pull, every DAC code 0); in a transient it drops the run of an
//! earlier analysis, which stops and joins its thread, holds the chip in MSL against the firmware's description, converts
//! the params and costs into ticks of the resolution and starts a new thread whose first act is `F::run`. Dropping the
//! instance (`destroy`) drops the run the same way.
//!
//! With `isolated: true` the thread is one of a process of its own (`crate::isolated_link`), whose `create` is this one too:
//! asked for the link, it runs the firmware and makes no device.

use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::builder::SharedShape;
use piperine_abi::shape::index::{DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition};

use crate::clock::FirmwareClock;
use crate::firmware::SimulatedFirmware;
#[cfg(target_os = "linux")]
use crate::isolated_link::ServedFirmware;
use crate::isolated_link::IsolatedLink;
use crate::limits::LimitMarks;
use crate::link::{FirmwareLink, FirmwarePort, LockstepLink, Resume};
use crate::reaction::{CoreRun, FirmwareLauncher, McuFault, RunInputs};
use crate::shape::{DEFAULT_TIMING, McuShape};
use crate::simulated::Simulated;
use crate::tick::{FirmwareTiming, TickLength, TimingError, TimingParams};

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

/// The params of one instance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreSettings {
    /// The timing params, in seconds.
    pub timing: TimingParams,
    /// Whether the firmware runs in a process of its own.
    pub isolated: bool,
    /// Whether an estimate over its limit fails the run.
    pub enforce_limits: bool,
}

impl CoreSettings {
    /// The params of `values`, each one not given at its default.
    pub fn of(values: &ParameterValues<'_>) -> CoreSettings {
        let pins = McuShape::get().pins.params;
        let given = |pin: DiscretePinIndex| values.get(pin).is_some_and(|bytes| bytes.first().is_some_and(|byte| *byte != 0));
        CoreSettings {
            timing: TimingParams {
                lookahead: values.real(pins.lookahead).unwrap_or(DEFAULT_TIMING.lookahead),
                watchdog: values.real(pins.watchdog).unwrap_or(DEFAULT_TIMING.watchdog),
            },
            isolated: given(pins.isolated),
            enforce_limits: given(pins.enforce_limits),
        }
    }

    /// `Ok` when an instance can run with these params: each timing param finite and positive.
    pub fn check(&self) -> Result<(), Fault> {
        self.timing.check().map_err(|refused| Fault::new(McuFault::TIMING, refused.to_string()))?;
        if self.isolated {
            IsolatedLink::check_system()?;
        }
        Ok(())
    }
}

/// One instance of the core running the firmware `F`.
pub struct McuDevice<F> {
    /// The params, as `create` read them.
    settings: CoreSettings,
    /// The run of the present transient; `None` outside one.
    run: Mutex<Option<CoreRun>>,
    /// The firmware type; `fn() -> F` keeps the device `Send` whatever `F` is (a firmware is never sent).
    firmware: PhantomData<fn() -> F>,
}

impl<F: SimulatedFirmware> McuDevice<F> {
    /// The run of a transient that starts at the instant `inputs` reads: the chip checked, the params and costs in ticks
    /// of the resolution, and what starts a thread of the firmware.
    fn start(&self, inputs: &RunInputs) -> Result<CoreRun, Fault> {
        inputs.electrical.check(F::DESCRIPTION)?;
        let timing = McuDevice::<F>::timing(&self.settings, inputs.resolution).map_err(|refused| Fault::new(McuFault::TIMING, format!("the firmware cannot start: {refused}")))?;
        let launcher: FirmwareLauncher = if self.settings.isolated {
            // Any function of this library is an address in it.
            let address = McuDevice::<F>::thread as fn(FirmwareTiming) -> Result<FirmwareLink, String> as *const () as usize;
            IsolatedLink::launcher(address, self.settings, inputs.resolution, timing.watchdog)?
        } else {
            Box::new(move || match McuDevice::<F>::thread(timing) {
                Ok(link) => Ok(Box::new(link) as Box<dyn LockstepLink>),
                Err(reason) => Err(Fault::new(McuFault::FIRMWARE, reason)),
            })
        };
        // A new process has the `static` values of the library as a chip has them after a reset.
        Ok(CoreRun::new(launcher, timing, inputs.tick, &self.settings))
    }

    /// The params of a core and the costs of the firmware's chip, in ticks of `resolution` seconds.
    fn timing(settings: &CoreSettings, resolution: f64) -> Result<FirmwareTiming, TimingError> {
        FirmwareTiming::of(TickLength::new(resolution)?, settings.timing, &F::DESCRIPTION.costs)
    }

    /// A thread for the firmware, parked before its first resume; the error names the firmware.
    fn thread(timing: FirmwareTiming) -> Result<FirmwareLink, String> {
        // Before the thread's first resume, whose answer the watchdog times.
        LimitMarks::measure_library();
        let name = std::any::type_name::<F>();
        FirmwareLink::spawn(name, timing.watchdog, move |port, first| McuDevice::<F>::firmware_thread(port, timing, first))
            .map_err(|error| format!("the firmware thread of `{name}` cannot start: {error}"))
    }

    /// The body of the firmware thread: the firmware on a new chip. It ends only by the unwind of a stop, or by a panic,
    /// which the thread reports.
    pub fn firmware_thread(port: Rc<FirmwarePort>, timing: FirmwareTiming, first: Resume) {
        let clock = FirmwareClock::start(port, timing, first);
        clock.watch_limits(F::DESCRIPTION);
        F::run(Simulated::new(clock, F::DESCRIPTION))
    }
}

impl<F: SimulatedFirmware> DeviceImplementation for McuDevice<F> {
    fn default_shape() -> &'static SharedShape {
        &McuShape::get().shape
    }

    /// Refuses a `panic = "abort"` build and a timing param that is not finite or not positive, naming it.
    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        PanicStrategy::of_this_build().check()?;
        // In the process of `piperine-mcu runner` this call is the firmware's whole run.
        #[cfg(target_os = "linux")]
        if ServedFirmware::is_asked() {
            ServedFirmware::serve(|settings, resolution| McuDevice::<F>::timing(&settings, resolution).map_err(|refused| refused.to_string()).and_then(McuDevice::<F>::thread));
        }
        let settings = CoreSettings::of(values);
        settings.check()?;
        let device = McuDevice { settings, run: Mutex::new(None), firmware: PhantomData };
        Ok((device, McuShape::get().shape.clone()))
    }

    /// `inputs_changed`: fires `crossed`, `converted` and `supplied` when an element of `edge`, an element of `adc_done` and
    /// `brown_out` changed in this microstep.
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() != 0 {
            return Err(Fault::unknown_function(function));
        }
        let pins = McuShape::get().pins.inputs_changed;
        let changed = |positions: &[ReadPosition]| -> Result<u8, Fault> {
            let mut any = false;
            for position in positions {
                any |= frame.read::<u8>(*position)? != 0;
            }
            Ok(u8::from(any))
        };
        let (crossed, converted, supplied) = (changed(&pins.edge)?, changed(&pins.adc_done)?, changed(&[pins.brown_out])?);
        frame.write(pins.crossed, &crossed)?;
        frame.write(pins.converted, &converted)?;
        frame.write(pins.supplied, &supplied)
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
        if inputs.cause.start {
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
