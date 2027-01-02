//! `Bench`, the digital engine around one or more MCU cores, each with an `AdcEcho` on its converter ports: the
//! analyses start and run as the solver runs them (every `IRREVERSIBLE` instant lands and runs whole), and what the
//! cores commit is read back from the engine's observations.

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::layout::TextLeaf;
use piperine_abi::raw::RawDeviceType;
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_digital_solver::advance::DigitalAdvance;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};
use piperine_mcu::firmware::{Firmware, McuLibraries};
use piperine_mcu::piperine_abi;
use piperine_mcu::shape::McuShape;

use crate::adc_echo::AdcEcho;

/// The seconds per tick of every bench: 1 ns.
pub(crate) const RESOLUTION: f64 = 1e-9;

/// The params of the bench's cores, in seconds: `call_cost` 10 ticks, `loop_cost` 3, `lookahead` 100, `watchdog`
/// 10 s.
pub(crate) const PARAMS: [(&str, f64); 4] = [("call_cost", 10e-9), ("loop_cost", 3e-9), ("lookahead", 100e-9), ("watchdog", 10.0)];

/// The array ports of a core and their element counts: the bench gives their nets the count.
const ARRAYS: [(&str, u64); 7] = [("drive", 16), ("pull", 16), ("level", 16), ("adc_request", 4), ("adc_reply", 4), ("adc_code", 4), ("dac_code", 2)];

/// One core to place: its path and its live instance.
pub(crate) struct Core {
    /// The instance path.
    path: String,
    /// The instance.
    handle: DeviceHandle,
}

impl Core {
    /// An instance of the core running `F` at `path`, with the bench's params changed by `params`.
    pub(crate) fn of<F: Firmware>(path: &str, params: &[(&str, f64)]) -> Result<Core, CallError> {
        let timing = McuShape::get().pins.timing;
        let mut values: Vec<(u32, Vec<u8>)> = Vec::new();
        for (name, value) in PARAMS.iter().filter(|(name, _)| !params.iter().any(|(given, _)| given == name)).chain(params) {
            let pin = match *name {
                "call_cost" => timing.call_cost,
                "loop_cost" => timing.loop_cost,
                "lookahead" => timing.lookahead,
                "watchdog" => timing.watchdog,
                other => panic!("no timing param `{other}`"),
            };
            values.push((pin.position(), value.to_le_bytes().to_vec()));
        }
        let values: Vec<(u32, &[u8])> = values.iter().map(|(pin, bytes)| (*pin, bytes.as_slice())).collect();
        let handle = DeviceHandle::create(Core::device_type::<F>(), &values)?;
        Ok(Core { path: path.to_string(), handle })
    }

    /// The device type of the core running `F`: the one of the library `F::export()` returns.
    fn device_type<F: Firmware>() -> &'static RawDeviceType {
        McuLibraries::of::<F>().device_types.iter().next().expect("the library of a firmware holds the device type mcu")
    }
}

/// The engine around the cores, and what it observed in the present analysis.
pub(crate) struct Bench {
    /// The engine.
    engine: EngineDigital,
    /// The observations of the present analysis.
    observed: Vec<ObserveObservation>,
}

impl Bench {
    /// One core `top.mcu` running `F` with the bench's params.
    pub(crate) fn of<F: Firmware>() -> Bench {
        Bench::with(vec![Core::of::<F>("top.mcu", &[]).expect("the core creates")])
    }

    /// The engine around `cores`, each with an echo `<path>.echo` on its converter ports, at 1 ns per tick.
    pub(crate) fn with(cores: Vec<Core>) -> Bench {
        Bench::at(RESOLUTION, cores)
    }

    /// The engine around `cores`, each with an echo `<path>.echo` on its converter ports, at `resolution` seconds
    /// per tick.
    pub(crate) fn at(resolution: f64, cores: Vec<Core>) -> Bench {
        let paths: Vec<String> = cores.iter().map(|core| core.path.clone()).collect();
        let echo_paths: Vec<String> = paths.iter().map(|path| format!("{path}.echo")).collect();
        let wires: Vec<Vec<(String, String)>> =
            paths.iter().map(|path| ["adc_request", "adc_reply", "adc_code"].iter().map(|port| (port.to_string(), format!("{path}.{port}"))).collect()).collect();
        let mut placed: Vec<Placed<'_>> = Vec::new();
        for (core, (echo_path, wires)) in cores.into_iter().zip(echo_paths.iter().zip(&wires)) {
            let echo = DeviceHandle::create(AdcEcho::device_type(), &[]).expect("the echo creates");
            let wired: Vec<(&str, &str)> = wires.iter().map(|(pin, net)| (pin.as_str(), net.as_str())).collect();
            placed.push((echo_path.as_str(), echo, wired));
            placed.push((Box::leak(core.path.into_boxed_str()), core.handle, Vec::new()));
        }
        let plan = PlanBinding::bind_by_name_with(placed, TickResolution { seconds_per_tick: resolution, discrete_alone: false }, |nets| Bench::adjust(nets, &paths, resolution))
            .expect("the bench binds");
        Bench { engine: EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default()), observed: Vec::new() }
    }

    /// Gives the array nets of each core their count, its converters 12 and 8 bits, and the resolution net its value.
    fn adjust(nets: &mut [DigitalNetSpec], paths: &[String], resolution: f64) {
        for net in nets.iter_mut() {
            for path in paths {
                if let Some((_, count)) = ARRAYS.iter().find(|(port, _)| net.name == format!("{path}.{port}")) {
                    net.count = *count;
                }
                if net.name == format!("{path}.adc_bits") {
                    net.initial_value = vec![12];
                }
                if net.name == format!("{path}.dac_bits") {
                    net.initial_value = vec![8];
                }
            }
            if net.name == "global:6" {
                net.initial_value = resolution.to_le_bytes().to_vec();
            }
        }
    }

    /// Starts an analysis at tick 0 (a transient when `transient`) and runs its first instant. The observations
    /// of the analysis before are dropped.
    pub(crate) fn start(&mut self, transient: bool) -> Result<(), DigitalError> {
        self.observed.clear();
        self.engine.start()?;
        let flag = self.net("global:8");
        self.engine.host_commit(flag, 0, &[u8::from(transient)], DigitalTick(0))?;
        self.engine.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(0)), EngineMode::default())?;
        self.observed.extend(self.engine.drain_observations());
        Ok(())
    }

    /// Runs every instant up to `end` inclusive; an instant that lands runs whole, as the solver runs it.
    pub(crate) fn run_until(&mut self, end: u64) -> Result<(), DigitalError> {
        let target = DigitalTick(end as i64 + 1);
        loop {
            let landing = match self.engine.advance(target)? {
                DigitalAdvance::Reached => break,
                DigitalAdvance::Landing { tick, .. } | DigitalAdvance::Final(tick) => tick,
            };
            self.engine.run_instant(landing, &[], EngineHorizon::uniform(landing), EngineMode::default())?;
            self.observed.extend(self.engine.drain_observations());
        }
        self.observed.extend(self.engine.drain_observations());
        Ok(())
    }

    /// Sets the level of pad `pin` of the core at `path` to `level` from tick `at`, as the circuit would.
    pub(crate) fn set_level(&mut self, path: &str, pin: u64, level: u8, at: u64) {
        let net = self.net(&format!("{path}.level"));
        self.engine.host_commit_element(net, pin, 0, &[level], DigitalTick(at as i64)).expect("the level is an element of `level`");
    }

    /// The net called `name`.
    fn net(&self, name: &str) -> DigitalNetId {
        PlanBinding::net_named(self.engine.plan(), name)
    }

    /// The bytes of element `element` of the array net `name` now.
    pub(crate) fn element(&self, name: &str, element: u64) -> Vec<u8> {
        self.engine.read_element(self.net(name), element).to_vec()
    }

    /// The changes of `name` (`net[element]` for an element) in this analysis: tick, microstep and bytes.
    pub(crate) fn changes(&self, name: &str) -> Vec<(u64, u32, Vec<u8>)> {
        self.observed
            .iter()
            .filter_map(|observation| match observation {
                ObserveObservation::Change { net, at, bytes } if net == name => Some((at.0.0 as u64, at.1, bytes.clone())),
                _ => None,
            })
            .collect()
    }

    /// The level changes of pad `pin` of the core at `path`: tick and drive code.
    pub(crate) fn drive(&self, path: &str, pin: u64) -> Vec<(u64, u8)> {
        self.changes(&format!("{path}.drive[{pin}]")).into_iter().map(|(tick, _, bytes)| (tick, bytes[0])).collect()
    }

    /// The serial lines of the core at `path`: the tick each is due at and its text. The engine observes a record
    /// when the reaction makes it; its due tick is that of the commit through the same site, observed with it, in
    /// the same order.
    pub(crate) fn lines(&self, path: &str) -> Vec<(u64, String)> {
        let stream = format!("{path}.serial");
        let site = McuShape::get().pins.sites.serial.position();
        let records = self.observed.iter().filter_map(|observation| match observation {
            ObserveObservation::Record { stream: name, bytes, .. } if *name == stream => Some(bytes),
            _ => None,
        });
        let dues = self.observed.iter().filter_map(|observation| match observation {
            ObserveObservation::Commit { instance, statement, due, .. } if instance == path && *statement == site => Some(due.map_or(u64::MAX, |due| due.0.0 as u64)),
            _ => None,
        });
        records.zip(dues).map(|(bytes, due)| (due, TextLeaf::of(bytes).text().expect("a record is UTF-8").to_string())).collect()
    }

    /// The commits of the instance at `path`: the tick each was made at and the tick it is due at (`None` for
    /// one that never comes due).
    pub(crate) fn commits(&self, path: &str) -> Vec<(u64, Option<u64>)> {
        self.observed
            .iter()
            .filter_map(|observation| match observation {
                ObserveObservation::Commit { instance, made, due, .. } if instance == path => Some((made.0.0 as u64, due.map(|due| due.0.0 as u64))),
                _ => None,
            })
            .collect()
    }

    /// The commits of the instance at `path` through its commit site `site`: made and due ticks.
    pub(crate) fn commits_through(&self, path: &str, site: u32) -> Vec<(u64, u64)> {
        self.observed
            .iter()
            .filter_map(|observation| match observation {
                ObserveObservation::Commit { instance, statement, made, due: Some(due), .. } if instance == path && *statement == site => {
                    Some((made.0.0 as u64, due.0.0 as u64))
                }
                _ => None,
            })
            .collect()
    }

    /// Every observation of the analysis, for a test that compares two runs whole.
    pub(crate) fn observed(&self) -> &[ObserveObservation] {
        &self.observed
    }
}
