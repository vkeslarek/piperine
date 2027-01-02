//! `Bench`, the digital engine around one or more cores, each with a `CoreEcho` on its converter ports and, where asked, a
//! `PadLoop` that ties its pads in pairs: the analyses start and run as the solver runs them (every `IRREVERSIBLE` instant lands and runs whole), and what the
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
use piperine_embedded::description::{ChipDescription, CostTable};
use piperine_mcu::firmware::{McuLibraries, SimulatedFirmware};
use piperine_mcu::piperine_abi;
use piperine_mcu::reset::CAUSE_BYTES;
use piperine_mcu::shape::McuShape;

use std::fmt::Write;

use piperine_embedded::adc::{AdcConfig, OneShot};
use piperine_embedded::chip::{ProvidesAdc, ProvidesGpio};
use piperine_embedded::configuration::{Level, Pull};
use piperine_embedded::description::PinId;
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::{InputPin, OutputPin};
use piperine_mcu::simulated::Simulated;

use crate::core_echo::{CoreEcho, PadLoop};

/// The seconds per tick of every bench: 1 ns.
pub(crate) const RESOLUTION: f64 = 1e-9;

/// The chip of the bench's firmwares: the generic one, a call of 10 ticks and a pass of the loop of 3.
pub(crate) const CHIP: ChipDescription = ChipDescription { costs: CostTable { loop_pass: 3, ..CostTable::uniform(10) }, ..ChipDescription::GENERIC };

/// The params of the bench's cores, in seconds: `lookahead` 100 ticks, `watchdog` 10 s.
pub(crate) const PARAMS: [(&str, f64); 2] = [("lookahead", 100e-9), ("watchdog", 10.0)];

/// The array ports of a core and their element counts: the bench gives their nets the count.
const ARRAYS: [(&str, u64); 11] = [
    ("drive", 64),
    ("pull", 64),
    ("sense", 64),
    ("watch", 64),
    ("level", 64),
    ("edge", 64),
    ("adc_sample", 16),
    ("adc_convert", 16),
    ("adc_done", 16),
    ("adc_code", 16),
    ("dac_code", 4),
];

/// One core to place: its path and its live instance.
pub(crate) struct Core {
    /// The instance path.
    path: String,
    /// The instance.
    handle: DeviceHandle,
    /// The chip of its firmware.
    description: &'static ChipDescription,
    /// The pads tied in pairs: how many, and how far apart; `None` leaves the levels to the test.
    tied: Option<(u32, u32)>,
}

impl Core {
    /// An instance of the core running `F` at `path`, with the bench's params changed by `params`; a flag is 1.
    pub(crate) fn of<F: SimulatedFirmware>(path: &str, params: &[(&str, f64)]) -> Result<Core, CallError> {
        let known = McuShape::get().pins.params;
        let mut values: Vec<(u32, Vec<u8>)> = Vec::new();
        for (name, value) in PARAMS.iter().filter(|(name, _)| !params.iter().any(|(given, _)| given == name)).chain(params) {
            let (pin, bytes) = match *name {
                "lookahead" => (known.lookahead, value.to_le_bytes().to_vec()),
                "watchdog" => (known.watchdog, value.to_le_bytes().to_vec()),
                "enforce_limits" => (known.enforce_limits, vec![u8::from(*value != 0.0)]),
                other => panic!("the bench gives no param `{other}`"),
            };
            values.push((pin.position(), bytes));
        }
        let values: Vec<(u32, &[u8])> = values.iter().map(|(pin, bytes)| (*pin, bytes.as_slice())).collect();
        let handle = DeviceHandle::create(Core::device_type::<F>(), &values)?;
        Ok(Core { path: path.to_string(), handle, description: F::DESCRIPTION, tied: None })
    }

    /// This core with its pads `0..count` tied each to the pad `offset` above it.
    pub(crate) fn tied(mut self, count: u32, offset: u32) -> Core {
        self.tied = Some((count, offset));
        self
    }

    /// The device type of the core running `F`: the one of the library `Simulated::export` returns for it.
    fn device_type<F: SimulatedFirmware>() -> &'static RawDeviceType {
        McuLibraries::of::<F>().device_types.iter().next().expect("the library of a firmware holds the device type mcu")
    }
}

/// The engine around the cores, and what it observed in the present analysis.
pub(crate) struct Bench {
    /// The engine.
    engine: EngineDigital,
    /// The observations of the present analysis.
    observed: Vec<ObserveObservation>,
    /// What the circuit gives at the start of every analysis: a net, its element in an array net, and the byte.
    held: Vec<(DigitalNetId, Option<u64>, u8)>,
}

impl Bench {
    /// One core `top.mcu` running `F` with the bench's params.
    pub(crate) fn of<F: SimulatedFirmware>() -> Bench {
        Bench::with(vec![Core::of::<F>("top.mcu", &[]).expect("the core creates")])
    }

    /// The engine around `cores`, each with an echo `<path>.echo` on its converter ports, at 1 ns per tick.
    pub(crate) fn with(cores: Vec<Core>) -> Bench {
        Bench::at(RESOLUTION, cores)
    }

    /// The engine around `cores`, each with an echo `<path>.echo` on its converter ports, and `<path>.ties` on its pads
    /// where they are tied, at `resolution` seconds per tick.
    pub(crate) fn at(resolution: f64, cores: Vec<Core>) -> Bench {
        let chips: Vec<(String, &'static ChipDescription)> = cores.iter().map(|core| (core.path.clone(), core.description)).collect();
        let mut placed: Vec<Placed<'_>> = Vec::new();
        for core in cores {
            let path: &'static str = Box::leak(core.path.into_boxed_str());
            let echo = DeviceHandle::create(CoreEcho::device_type(), &[]).expect("the echo creates");
            placed.push(Bench::beside(path, "echo", echo, &["adc_convert", "adc_done", "adc_code"]));
            if let Some((count, offset)) = core.tied {
                let ties = PadLoop::tying(count, offset).expect("the ties create");
                placed.push(Bench::beside(path, "ties", ties, &["drive", "pull", "watch", "level", "edge"]));
            }
            placed.push((path, core.handle, Vec::new()));
        }
        let plan = PlanBinding::bind_by_name_with(placed, TickResolution { seconds_per_tick: resolution, discrete_alone: false }, |nets| Bench::adjust(nets, &chips, resolution))
            .expect("the bench binds");
        Bench { engine: EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default()), observed: Vec::new(), held: Vec::new() }
    }

    /// The device `handle` at `<path>.<name>`, its `ports` on the nets of the core at `path`.
    fn beside(path: &'static str, name: &str, handle: DeviceHandle, ports: &[&'static str]) -> Placed<'static> {
        let instance: &'static str = Box::leak(format!("{path}.{name}").into_boxed_str());
        let wired = ports
            .iter()
            .map(|port| {
                let net: &'static str = Box::leak(format!("{path}.{port}").into_boxed_str());
                (*port, net)
            })
            .collect();
        (instance, handle, wired)
    }

    /// Gives the array nets of each core their count, what its electrical side is from its chip, and the resolution net
    /// its value.
    fn adjust(nets: &mut [DigitalNetSpec], chips: &[(String, &'static ChipDescription)], resolution: f64) {
        for net in nets.iter_mut() {
            for (path, chip) in chips {
                let Some(port) = net.name.strip_prefix(path.as_str()).and_then(|rest| rest.strip_prefix('.')) else { continue };
                if let Some((_, count)) = ARRAYS.iter().find(|(name, _)| *name == port) {
                    net.count = *count;
                }
                match port {
                    "pads" => net.initial_value = vec![chip.pads],
                    "adc_channels" => net.initial_value = vec![chip.peripherals.adc_converters * chip.peripherals.adc_channels],
                    "dac_channels" => net.initial_value = vec![chip.peripherals.dac_channels],
                    "adc_bits" => net.initial_value = vec![chip.adc.bits],
                    "dac_bits" => net.initial_value = vec![chip.dac.bits],
                    _ => {}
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
        for (net, element, byte) in &self.held {
            match element {
                Some(element) => self.engine.host_commit_element(*net, *element, 0, &[*byte], DigitalTick(0))?,
                None => self.engine.host_commit(*net, 0, &[*byte], DigitalTick(0))?,
            }
        }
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

    /// Holds pad `pin` of the core at `path` at `level` from the start of every analysis on.
    pub(crate) fn hold_level(&mut self, path: &str, pin: u64, level: u8) {
        let net = self.net(&format!("{path}.level"));
        self.held.push((net, Some(pin), level));
    }

    /// Holds the supply of the core at `path` under its brown-out level from the start of every analysis on.
    pub(crate) fn hold_supply_down(&mut self, path: &str) {
        let net = self.net(&format!("{path}.brown_out"));
        self.held.push((net, None, 1));
    }

    /// Takes the supply of the core at `path` under its brown-out level, or back over it, at tick `at`.
    pub(crate) fn set_supply_down(&mut self, path: &str, down: bool, at: u64) {
        let net = self.net(&format!("{path}.brown_out"));
        self.engine.host_commit(net, 0, &[u8::from(down)], DigitalTick(at as i64)).expect("the flag is one byte");
    }

    /// The records of the core at `path` on `reset`: the tick of each, its cause and what became of the `static` values.
    pub(crate) fn resets(&self, path: &str) -> Vec<(u64, String, String)> {
        let stream = format!("{path}.reset");
        let text = |bytes: &[u8]| TextLeaf::of(bytes).text().expect("a record is UTF-8").to_string();
        self.observed
            .iter()
            .filter_map(|observation| match observation {
                ObserveObservation::Record { stream: name, at, bytes, .. } if *name == stream => {
                    let (cause, statics) = bytes.split_at(CAUSE_BYTES);
                    Some((at.0.0 as u64, text(cause), text(statics)))
                }
                _ => None,
            })
            .collect()
    }

    /// Sets the level of pad `pin` of the core at `path` to `level` from tick `at` of the present analysis, as the circuit
    /// would.
    pub(crate) fn set_level(&mut self, path: &str, pin: u64, level: u8, at: u64) {
        let net = self.net(&format!("{path}.level"));
        self.engine.host_commit_element(net, pin, 0, &[level], DigitalTick(at as i64)).expect("the level is an element of `level`");
    }

    /// Sets the count of the crossings of pad `pin` of the core at `path` to `count` from tick `at`, as the circuit would.
    pub(crate) fn set_edge(&mut self, path: &str, pin: u64, count: u32, at: u64) {
        let net = self.net(&format!("{path}.edge"));
        self.engine.host_commit_element(net, pin, 0, &count.to_le_bytes(), DigitalTick(at as i64)).expect("the count is an element of `edge`");
    }

    /// The wakes the core at `path` asked for: made and due ticks.
    pub(crate) fn wakes(&self, path: &str) -> Vec<(u64, u64)> {
        self.commits_through(path, McuShape::get().pins.sites.wake.position())
    }

    /// The instants the reaction of the core at `path` ran at after its start, each with the names of the events that ran
    /// it: tick, microstep and names in alphabetical order.
    pub(crate) fn firings(&self, path: &str) -> Vec<(u64, u32, Vec<String>)> {
        let mut firings: Vec<(u64, u32, Vec<String>)> = Vec::new();
        for observation in &self.observed {
            let ObserveObservation::Fire { net, at } = observation else { continue };
            let Some(event) = net.strip_prefix(path).and_then(|rest| rest.strip_prefix('.')) else { continue };
            if !["wake", "crossed", "converted", "supplied"].contains(&event) {
                continue;
            }
            let (tick, microstep) = (at.0.0 as u64, at.1);
            match firings.last_mut().filter(|last| (last.0, last.1) == (tick, microstep)) {
                Some((_, _, events)) => events.push(event.to_string()),
                None => firings.push((tick, microstep, vec![event.to_string()])),
            }
        }
        for (_, _, events) in &mut firings {
            events.sort_unstable();
        }
        firings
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

/// A firmware that drives pad 0 high, prints the level of pad 1 and one code of the ADC, and idles.
struct PadPrinter;

impl SimulatedFirmware for PadPrinter {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut output = chip.output(PinId(0), Level::Low).expect("pad 0 is an output");
        let mut input = chip.input(PinId(1), Pull::None).expect("pad 1 is an input");
        let mut adc = chip.adc(CHIP.adc_pin(2), &AdcConfig::default()).expect("pad 2 is an ADC input");
        output.set_high().expect("a write cannot fail");
        let high = input.is_high().expect("the level is known");
        let converted = adc.read().is_ok();
        writeln!(chip.console(), "high={high} converted={converted}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_tied_pad_and_a_level_of_the_test_read_the_same() {
    let tied = Core::of::<PadPrinter>("top.tied", &[]).expect("the core creates").tied(1, 1);
    let alone = Core::of::<PadPrinter>("top.alone", &[("lookahead", 50e-9)]).expect("the core creates");
    let mut bench = Bench::with(vec![tied, alone]);
    bench.hold_level("top.alone", 1, 1);
    bench.start(true).expect("the transient starts");
    bench.run_until(100_000).expect("the cores run");
    let wake = McuShape::get().pins.sites.wake.position();
    for path in ["top.tied", "top.alone"] {
        let lines: Vec<String> = bench.lines(path).into_iter().map(|(_, text)| text).collect();
        assert_eq!(lines, ["high=true converted=true"], "{path}");
        assert_eq!(bench.drive(path, 0).last().map(|(_, code)| *code), Some(1), "{path} drives pad 0 high");
        assert_eq!(bench.element(&format!("{path}.drive"), 0), [1], "{path} holds pad 0 high");
        assert!(bench.commits(path).iter().all(|(made, due)| due.is_none_or(|due| due >= *made)), "{path} commits nothing in its past");
        assert!(!bench.commits_through(path, wake).is_empty(), "{path} asks for its wakes");
    }
    let first = bench.observed().to_vec();
    let mut again = Bench::of::<PadPrinter>();
    again.start(false).expect("the operating point starts");
    again.run_until(100).expect("nothing runs");
    assert!(again.commits("top.mcu").is_empty(), "outside a transient nothing is committed");
    assert!(!first.is_empty(), "the bench observes the cores");
}
