//! The device shape of the core, built once with `ShapeBuilder`, and the positions its code reads and commits through.
//!
//! The ports come first, in the field order of `std::mcu::io::McuIo`: `drive`, `pull`, `sense`, `watch` (out) and `level`,
//! `edge` (in), one element per pad; `adc_sample`, `adc_convert` (out) and `adc_done`, `adc_code` (in), one per ADC channel;
//! `dac_code` (out), one per DAC channel, bit 31 set while the firmware has it; then the numbers of the electrical side, `pads`, `adc_channels`, `dac_channels`,
//! `adc_bits`, `dac_bits`, and `brown_out` (in). Then the params, all `STRUCTURAL` (a change re-creates the instance):
//! `lookahead` and `watchdog` in seconds, `isolated` and `enforce_limits`; the globals `transient` and `resolution`; the
//! record streams `serial`, `limits` and `reset`; the events `start`, `wake`, `crossed`, `converted` and `supplied`; the
//! digital function `inputs_changed`, which fires the last three when `edge`, `adc_done` and `brown_out` change (ABI §7.3
//! lets only a function see a change and turn it into an event); and the reaction `run`.
//!
//! `run` is `IRREVERSIBLE` (ABI §8.5): it drives a thread whose run cannot be undone, so the solver calls it once per
//! firing, never ahead of the accepted analog time. Its commit on `wake` replaces the pending one: the core keeps at
//! most one wake.

use std::sync::OnceLock;

use piperine_abi::layout::{BIT, BYTE, F64};
use piperine_abi::raw::{List, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, EventPinIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read,
    ReactionSpecification, Write,
};

use crate::limits::LIMIT_TEXT_BYTES;
use crate::link::{ADC_CHANNELS, DAC_CHANNELS, PAD_COUNT, RecordStream, Site};
use crate::reset::{CAUSE_BYTES, STATICS_BYTES};
use crate::serial::SERIAL_RECORD_BYTES;
use crate::tick::TimingParams;

/// The bytes of the `serial` record's text.
const SERIAL_CAPACITY: u32 = SERIAL_RECORD_BYTES as u32;

/// The bytes of each text of a `limits` record.
const LIMIT_CAPACITY: u32 = LIMIT_TEXT_BYTES as u32;

/// The bytes of a `limits` record: three counts and two texts.
const LIMITS_SIZE: u32 = 24 + 2 * LIMIT_CAPACITY;

/// The bytes of a `reset` record: two texts.
const RESET_SIZE: u32 = (CAUSE_BYTES + STATICS_BYTES) as u32;

/// The fields of `WORD`.
static WORD_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::U32, offset: 0, count: 1 }];
/// `{ v: U32 }`: one element of a port of counts or codes.
static WORD: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&WORD_FIELDS) };

/// The fields of `SERIAL`.
static SERIAL_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("text"), leaf: leaf::TEXT, offset: 0, count: SERIAL_CAPACITY }];
/// `{ text: TEXT × 256 }`: one line without its `\n`.
static SERIAL: ShapeLayout = ShapeLayout { size: SERIAL_CAPACITY, align: 1, fields: List::from_slice(&SERIAL_FIELDS) };

/// The fields of `LIMITS`.
static LIMITS_FIELDS: [ShapeField; 5] = [
    ShapeField { name: Str::from_static("host"), leaf: leaf::U64, offset: 0, count: 1 },
    ShapeField { name: Str::from_static("estimated"), leaf: leaf::U64, offset: 8, count: 1 },
    ShapeField { name: Str::from_static("limit"), leaf: leaf::U64, offset: 16, count: 1 },
    ShapeField { name: Str::from_static("resource"), leaf: leaf::TEXT, offset: 24, count: LIMIT_CAPACITY },
    ShapeField { name: Str::from_static("state"), leaf: leaf::TEXT, offset: 24 + LIMIT_CAPACITY, count: LIMIT_CAPACITY },
];
/// `{ host, estimated, limit: U64, resource, state: TEXT × 24 }`: one memory of the chip (`LimitRecord`).
static LIMITS: ShapeLayout = ShapeLayout { size: LIMITS_SIZE, align: 8, fields: List::from_slice(&LIMITS_FIELDS) };

/// The fields of `RESET`.
static RESET_FIELDS: [ShapeField; 2] = [
    ShapeField { name: Str::from_static("cause"), leaf: leaf::TEXT, offset: 0, count: CAUSE_BYTES as u32 },
    ShapeField { name: Str::from_static("statics"), leaf: leaf::TEXT, offset: CAUSE_BYTES as u32, count: STATICS_BYTES as u32 },
];
/// `{ cause: TEXT × 16, statics: TEXT × 8 }`: one restart of the firmware (`ResetRecord`).
static RESET: ShapeLayout = ShapeLayout { size: RESET_SIZE, align: 1, fields: List::from_slice(&RESET_FIELDS) };

/// The defaults of the timing params: `lookahead` 1 ms, `watchdog` 10 s.
pub const DEFAULT_TIMING: TimingParams = TimingParams { lookahead: 1e-3, watchdog: 10.0 };

/// The discrete pins of the params, read by `create`.
#[derive(Clone, Copy, Debug)]
pub struct CoreParams {
    /// `lookahead`, in seconds.
    pub lookahead: DiscretePinIndex,
    /// `watchdog`, in seconds of wall time.
    pub watchdog: DiscretePinIndex,
    /// `isolated`: whether the firmware runs in a process of its own.
    pub isolated: DiscretePinIndex,
    /// `enforce_limits`: whether an estimate over its limit fails the run.
    pub enforce_limits: DiscretePinIndex,
}

/// The reads of the numbers of the electrical side.
#[derive(Clone, Copy, Debug)]
pub struct ElectricalSideReads {
    /// `pads`.
    pub pads: ReadPosition,
    /// `adc_channels`.
    pub adc_channels: ReadPosition,
    /// `dac_channels`.
    pub dac_channels: ReadPosition,
    /// `adc_bits`.
    pub adc_bits: ReadPosition,
    /// `dac_bits`.
    pub dac_bits: ReadPosition,
}

/// The reads of the reaction `run`, in its frame.
#[derive(Clone, Copy, Debug)]
pub struct RunReads {
    /// `transient`: 1 while a transient runs.
    pub transient: ReadPosition,
    /// `resolution`: the session's seconds per tick.
    pub resolution: ReadPosition,
    /// `TICK`: the last tick not after the instant (ABI §7.2).
    pub tick: ReadPosition,
    /// Whether `start` fired in this microstep.
    pub start: ReadPosition,
    /// Whether `wake` fired in this microstep.
    pub wake: ReadPosition,
    /// Whether `crossed` fired in this microstep.
    pub crossed: ReadPosition,
    /// Whether `converted` fired in this microstep.
    pub converted: ReadPosition,
    /// Whether `supplied` fired in this microstep.
    pub supplied: ReadPosition,
    /// `level`, the whole array.
    pub level: ReadPosition,
    /// `edge`, the whole array.
    pub edge: ReadPosition,
    /// `adc_done`, the whole array.
    pub adc_done: ReadPosition,
    /// `adc_code`, the whole array.
    pub adc_code: ReadPosition,
    /// The numbers of the electrical side.
    pub electrical: ElectricalSideReads,
    /// `brown_out`.
    pub brown_out: ReadPosition,
}

/// The commit sites of the reaction `run`.
#[derive(Clone, Copy, Debug)]
pub struct RunSites {
    /// `drive`, one element.
    pub drive: CommitSiteIndex,
    /// `pull`, one element.
    pub pull: CommitSiteIndex,
    /// `sense`, one element.
    pub sense: CommitSiteIndex,
    /// `watch`, one element.
    pub watch: CommitSiteIndex,
    /// `adc_sample`, one element.
    pub adc_sample: CommitSiteIndex,
    /// `adc_convert`, one element.
    pub adc_convert: CommitSiteIndex,
    /// `dac_code`, one element.
    pub dac_code: CommitSiteIndex,
    /// `serial`, one record.
    pub serial: CommitSiteIndex,
    /// `limits`, one record.
    pub limits: CommitSiteIndex,
    /// `reset`, one record.
    pub reset: CommitSiteIndex,
    /// `wake`, each commit replacing the pending one.
    pub wake: CommitSiteIndex,
}

impl RunSites {
    /// The commit site of a site of the link.
    pub fn of(&self, site: Site) -> CommitSiteIndex {
        match site {
            Site::Drive => self.drive,
            Site::Pull => self.pull,
            Site::Sense => self.sense,
            Site::Watch => self.watch,
            Site::AdcSample => self.adc_sample,
            Site::AdcConvert => self.adc_convert,
            Site::DacCode => self.dac_code,
            Site::Record(RecordStream::Serial) => self.serial,
            Site::Record(RecordStream::Limits) => self.limits,
            Site::Record(RecordStream::Reset) => self.reset,
        }
    }
}

/// The frame of the function `inputs_changed`.
#[derive(Clone, Copy, Debug)]
pub struct InputsChangedFrame {
    /// The `CHANGED` aspect of each element of `edge` (a whole-array read of `CHANGED` is not a read a function may make:
    /// its type would be the array view, the aspect one byte).
    pub edge: [ReadPosition; PAD_COUNT],
    /// The `CHANGED` aspect of each element of `adc_done`.
    pub adc_done: [ReadPosition; ADC_CHANNELS],
    /// The `CHANGED` aspect of `brown_out`.
    pub brown_out: ReadPosition,
    /// The fire of `crossed`.
    pub crossed: WritePosition,
    /// The fire of `converted`.
    pub converted: WritePosition,
    /// The fire of `supplied`.
    pub supplied: WritePosition,
}

/// Where the device's code reads and commits, by role.
#[derive(Clone, Copy, Debug)]
pub struct McuPins {
    /// The params.
    pub params: CoreParams,
    /// The reads of `run`.
    pub reads: RunReads,
    /// The commit sites of `run`.
    pub sites: RunSites,
    /// The frame of `inputs_changed`.
    pub inputs_changed: InputsChangedFrame,
}

/// The shape of the core, the same for every firmware and every chip, and its positions.
pub struct McuShape {
    /// The frozen shape.
    pub shape: SharedShape,
    /// The positions the device's code uses.
    pub pins: McuPins,
}

/// The ports, in the order of `McuIo`.
struct DeclaredPorts {
    /// `drive`.
    drive: DiscretePinIndex,
    /// `pull`.
    pull: DiscretePinIndex,
    /// `sense`.
    sense: DiscretePinIndex,
    /// `watch`.
    watch: DiscretePinIndex,
    /// `level`.
    level: DiscretePinIndex,
    /// `edge`.
    edge: DiscretePinIndex,
    /// `adc_sample`.
    adc_sample: DiscretePinIndex,
    /// `adc_convert`.
    adc_convert: DiscretePinIndex,
    /// `adc_done`.
    adc_done: DiscretePinIndex,
    /// `adc_code`.
    adc_code: DiscretePinIndex,
    /// `dac_code`.
    dac_code: DiscretePinIndex,
    /// `pads`, `adc_channels`, `dac_channels`, `adc_bits` and `dac_bits`.
    electrical: [DiscretePinIndex; 5],
    /// `brown_out`.
    brown_out: DiscretePinIndex,
}

/// The globals, the record streams and the events.
struct DeclaredState {
    /// `transient`.
    transient: DiscretePinIndex,
    /// `resolution`.
    resolution: DiscretePinIndex,
    /// `serial`.
    serial: DiscretePinIndex,
    /// `limits`.
    limits: DiscretePinIndex,
    /// `reset`.
    reset: DiscretePinIndex,
    /// `start`.
    start: EventPinIndex,
    /// `wake`.
    wake: EventPinIndex,
    /// `crossed`.
    crossed: EventPinIndex,
    /// `converted`.
    converted: EventPinIndex,
    /// `supplied`.
    supplied: EventPinIndex,
}

/// The ports of a shape, declared one after another.
struct PortList<'a> {
    /// The shape.
    builder: &'a mut ShapeBuilder,
    /// The position of the next port.
    position: u32,
}

impl PortList<'_> {
    /// The next port; an element count of 0 is a single value.
    fn port(&mut self, name: &'static str, layout: &'static ShapeLayout<'static>, element_count: usize, initial: Option<&'static [u8]>) -> DiscretePinIndex {
        let mut pin = DiscretePinSpecification::new(name, layout, Linkage::port(self.position)).origin(name);
        self.position += 1;
        if element_count > 0 {
            pin = pin.element_count(element_count as u64);
        }
        if let Some(bytes) = initial {
            pin = pin.initial_value(bytes);
        }
        self.builder.discrete_pin(pin)
    }
}

impl McuShape {
    /// The shape, built and frozen at the first use. A shape that does not freeze is a defect of this crate, not of
    /// a firmware: the panic names the refusal.
    pub fn get() -> &'static McuShape {
        static SHAPE: OnceLock<McuShape> = OnceLock::new();
        SHAPE.get_or_init(McuShape::build)
    }

    /// Declares every entry and freezes the shape.
    fn build() -> McuShape {
        let mut builder = ShapeBuilder::new();
        let ports = McuShape::ports(&mut builder);
        let params = McuShape::params(&mut builder);
        let state = McuShape::state(&mut builder);
        let inputs_changed = McuShape::inputs_changed(&mut builder, &ports, &state);
        let mut run = ReactionSpecification::new("run").origin("run");
        for event in [state.start, state.wake, state.crossed, state.converted, state.supplied] {
            run.triggered_by(event);
        }
        run.irreversible();
        let reads = McuShape::reads(&mut run, &ports, &state);
        let sites = McuShape::sites(&mut run, &ports, &state);
        builder.reaction(run);
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("the shape of the mcu core freezes: {refused}"));
        McuShape { shape, pins: McuPins { params, reads, sites, inputs_changed } }
    }

    /// The ports: the initial values are those of `McuIo`.
    fn ports(builder: &mut ShapeBuilder) -> DeclaredPorts {
        static RELEASED: [u8; 1] = [2];
        static OFF: [u8; 1] = [0];
        static ON: [u8; 1] = [1];
        static ZERO: [u8; 4] = [0; 4];
        let mut ports = PortList { builder, position: 0 };
        DeclaredPorts {
            drive: ports.port("drive", &BYTE, PAD_COUNT, Some(&RELEASED)),
            pull: ports.port("pull", &BYTE, PAD_COUNT, Some(&OFF)),
            sense: ports.port("sense", &BYTE, PAD_COUNT, Some(&ON)),
            watch: ports.port("watch", &BYTE, PAD_COUNT, Some(&OFF)),
            level: ports.port("level", &BYTE, PAD_COUNT, None),
            edge: ports.port("edge", &WORD, PAD_COUNT, None),
            adc_sample: ports.port("adc_sample", &BYTE, ADC_CHANNELS, Some(&OFF)),
            adc_convert: ports.port("adc_convert", &WORD, ADC_CHANNELS, Some(&ZERO)),
            adc_done: ports.port("adc_done", &WORD, ADC_CHANNELS, None),
            adc_code: ports.port("adc_code", &WORD, ADC_CHANNELS, None),
            dac_code: ports.port("dac_code", &WORD, DAC_CHANNELS, Some(&ZERO)),
            electrical: ["pads", "adc_channels", "dac_channels", "adc_bits", "dac_bits"].map(|name| ports.port(name, &BYTE, 0, None)),
            brown_out: ports.port("brown_out", &BYTE, 0, None),
        }
    }

    /// The params, `STRUCTURAL`, with their defaults.
    fn params(builder: &mut ShapeBuilder) -> CoreParams {
        static LOOKAHEAD: [u8; 8] = DEFAULT_TIMING.lookahead.to_le_bytes();
        static WATCHDOG: [u8; 8] = DEFAULT_TIMING.watchdog.to_le_bytes();
        static NO: [u8; 1] = [0];
        let mut param = |name: &'static str, layout: &'static ShapeLayout<'static>, default: &'static [u8]| {
            builder.discrete_pin(
                DiscretePinSpecification::new(name, layout, Linkage::parameter()).origin(name).flag(DiscretePinFlag::Structural).initial_value(default),
            )
        };
        CoreParams {
            lookahead: param("lookahead", &F64, &LOOKAHEAD),
            watchdog: param("watchdog", &F64, &WATCHDOG),
            isolated: param("isolated", &BIT, &NO),
            enforce_limits: param("enforce_limits", &BIT, &NO),
        }
    }

    /// The globals, the record streams and the events.
    fn state(builder: &mut ShapeBuilder) -> DeclaredState {
        let transient = builder.discrete_pin(DiscretePinSpecification::new("transient", &BIT, Linkage::analysis_transient()).origin("transient"));
        let resolution = builder.discrete_pin(DiscretePinSpecification::new("resolution", &F64, Linkage::resolution()).origin("resolution"));
        let mut stream = |name: &'static str, layout: &'static ShapeLayout<'static>| {
            builder.discrete_pin(DiscretePinSpecification::new(name, layout, Linkage::private()).origin(name).flag(DiscretePinFlag::RecordStream))
        };
        let (serial, limits, reset) = (stream("serial", &SERIAL), stream("limits", &LIMITS), stream("reset", &RESET));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()).origin("start"));
        let [wake, crossed, converted, supplied] =
            ["wake", "crossed", "converted", "supplied"].map(|name| builder.event_pin(EventPinSpecification::new(name, Linkage::private()).origin(name)));
        DeclaredState { transient, resolution, serial, limits, reset, start, wake, crossed, converted, supplied }
    }

    /// The digital function `inputs_changed`: reads whether each element of `edge` and `adc_done`, and `brown_out`,
    /// changed in the microstep, and fires the event of each that did.
    fn inputs_changed(builder: &mut ShapeBuilder, ports: &DeclaredPorts, state: &DeclaredState) -> InputsChangedFrame {
        let mut function = FunctionSpecification::new("inputs_changed").origin("inputs_changed");
        let edge = std::array::from_fn(|pad| function.read::<u8>(Read::discrete_pin_changed(ports.edge).element(pad as u64)));
        let adc_done = std::array::from_fn(|channel| function.read::<u8>(Read::discrete_pin_changed(ports.adc_done).element(channel as u64)));
        let brown_out = function.read::<u8>(Read::discrete_pin_changed(ports.brown_out));
        let crossed = function.write::<u8>(Write::event_pin_fired(state.crossed));
        let converted = function.write::<u8>(Write::event_pin_fired(state.converted));
        let supplied = function.write::<u8>(Write::event_pin_fired(state.supplied));
        builder.function(function);
        InputsChangedFrame { edge, adc_done, brown_out, crossed, converted, supplied }
    }

    /// The reads of the reaction `run`.
    fn reads(run: &mut ReactionSpecification, ports: &DeclaredPorts, state: &DeclaredState) -> RunReads {
        let [pads, adc_channels, dac_channels, adc_bits, dac_bits] = ports.electrical.map(|port| run.read::<u8>(Read::discrete_pin_value(port)));
        RunReads {
            transient: run.read::<u8>(Read::discrete_pin_value(state.transient)),
            resolution: run.read::<f64>(Read::discrete_pin_value(state.resolution)),
            tick: run.read::<i64>(Read::tick()),
            start: run.read::<u8>(Read::event_pin_fired(state.start)),
            wake: run.read::<u8>(Read::event_pin_fired(state.wake)),
            crossed: run.read::<u8>(Read::event_pin_fired(state.crossed)),
            converted: run.read::<u8>(Read::event_pin_fired(state.converted)),
            supplied: run.read::<u8>(Read::event_pin_fired(state.supplied)),
            level: run.read_array(Read::discrete_pin_value(ports.level).whole_array()),
            edge: run.read_array(Read::discrete_pin_value(ports.edge).whole_array()),
            adc_done: run.read_array(Read::discrete_pin_value(ports.adc_done).whole_array()),
            adc_code: run.read_array(Read::discrete_pin_value(ports.adc_code).whole_array()),
            electrical: ElectricalSideReads { pads, adc_channels, dac_channels, adc_bits, dac_bits },
            brown_out: run.read::<u8>(Read::discrete_pin_value(ports.brown_out)),
        }
    }

    /// The commit sites of the reaction `run`.
    fn sites(run: &mut ReactionSpecification, ports: &DeclaredPorts, state: &DeclaredState) -> RunSites {
        let mut site = |pin: DiscretePinIndex, size: u32| run.commit_site(CommitSiteSpecification::discrete_pin(pin, 0, size));
        RunSites {
            drive: site(ports.drive, 1),
            pull: site(ports.pull, 1),
            sense: site(ports.sense, 1),
            watch: site(ports.watch, 1),
            adc_sample: site(ports.adc_sample, 1),
            adc_convert: site(ports.adc_convert, 4),
            dac_code: site(ports.dac_code, 4),
            serial: site(state.serial, SERIAL_CAPACITY),
            limits: site(state.limits, LIMITS_SIZE),
            reset: site(state.reset, RESET_SIZE),
            wake: run.commit_site(CommitSiteSpecification::event_pin(state.wake).replaces_pending()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_TIMING, McuShape};
    use piperine_abi::raw::{RawDiscretePin, RawShape, commit_site_flag, discrete_pin_flag, leaf, linkage_kind, reaction_flag};

    /// The shape's raw tables, as the solver reads them.
    struct RawTables;

    impl RawTables {
        /// The frozen shape's raw form.
        fn of() -> &'static RawShape<'static> {
            McuShape::get().shape.raw()
        }

        /// The discrete pin named `name`.
        fn discrete(name: &str) -> &'static RawDiscretePin<'static> {
            RawTables::of().discrete_pins.iter().find(|pin| pin.name.as_str() == name).unwrap_or_else(|| panic!("no discrete pin `{name}`"))
        }
    }

    #[test]
    fn run_reaction_is_irreversible() {
        let raw = RawTables::of();
        let names: Vec<&str> = raw.reactions.iter().map(|reaction| reaction.name.as_str()).collect();
        assert_eq!(names, ["run"], "one reaction");
        let run = raw.reactions.iter().next().expect("the reaction run");
        assert_ne!(run.flags & reaction_flag::IRREVERSIBLE, 0, "run carries IRREVERSIBLE");
        let triggers: Vec<&str> =
            run.triggering_events.iter().map(|event| raw.event_pins.get(*event as usize).expect("a declared event").name.as_str()).collect();
        assert_eq!(triggers, ["start", "wake", "crossed", "converted", "supplied"]);
        let wake = run.commit_sites.iter().last().expect("the wake site");
        assert_ne!(wake.flags & commit_site_flag::REPLACES_PENDING, 0, "the wake site replaces the pending wake");
    }

    #[test]
    fn params_are_structural() {
        let (lookahead, watchdog) = (DEFAULT_TIMING.lookahead.to_le_bytes(), DEFAULT_TIMING.watchdog.to_le_bytes());
        let params: [(&str, u32, &[u8]); 4] =
            [("lookahead", leaf::F64, &lookahead), ("watchdog", leaf::F64, &watchdog), ("isolated", leaf::BOOL, &[0]), ("enforce_limits", leaf::BOOL, &[0])];
        for (name, leaf, default) in params {
            let pin = RawTables::discrete(name);
            assert_eq!(pin.linkage.linkage_kind, linkage_kind::PARAMETER, "{name} is a param");
            assert_ne!(pin.flags & discrete_pin_flag::STRUCTURAL, 0, "{name} is STRUCTURAL");
            assert_eq!(pin.layout.fields.iter().next().map(|field| field.leaf), Some(leaf), "{name}'s leaf");
            assert_eq!(pin.initial_value.as_slice(), default, "{name}'s default");
        }
    }

    #[test]
    fn ports_follow_the_mcu_io_field_order() {
        // (name, leaf, element count, initial value) of each port of `McuIo`, in field order.
        let expected: [(&str, u32, u64, &[u8]); 17] = [
            ("drive", leaf::U8, 64, &[2]),
            ("pull", leaf::U8, 64, &[0]),
            ("sense", leaf::U8, 64, &[1]),
            ("watch", leaf::U8, 64, &[0]),
            ("level", leaf::U8, 64, &[]),
            ("edge", leaf::U32, 64, &[]),
            ("adc_sample", leaf::U8, 16, &[0]),
            ("adc_convert", leaf::U32, 16, &[0, 0, 0, 0]),
            ("adc_done", leaf::U32, 16, &[]),
            ("adc_code", leaf::U32, 16, &[]),
            ("dac_code", leaf::U32, 4, &[0, 0, 0, 0]),
            ("pads", leaf::U8, 0, &[]),
            ("adc_channels", leaf::U8, 0, &[]),
            ("dac_channels", leaf::U8, 0, &[]),
            ("adc_bits", leaf::U8, 0, &[]),
            ("dac_bits", leaf::U8, 0, &[]),
            ("brown_out", leaf::U8, 0, &[]),
        ];
        let raw = RawTables::of();
        let ports: Vec<_> = raw.discrete_pins.iter().filter(|pin| pin.linkage.linkage_kind == linkage_kind::PORT).collect();
        assert_eq!(ports.len(), expected.len(), "seventeen ports and no other");
        assert!(raw.continuous_pins.is_empty(), "no continuous pin: the cells of `std::mcu` do the analog side");
        for (position, (pin, (name, leaf, count, initial))) in ports.iter().zip(expected).enumerate() {
            assert_eq!(pin.name.as_str(), name, "port {position}");
            assert_eq!(pin.linkage.port_position, position as u32, "{name}'s position");
            assert_eq!(pin.layout.fields.iter().next().map(|field| field.leaf), Some(leaf), "{name}'s leaf");
            assert_eq!(pin.element_count, count, "{name}'s element count");
            assert_eq!(pin.initial_value.as_slice(), initial, "{name}'s initial value");
        }
        let serial = RawTables::discrete("serial");
        assert_ne!(serial.flags & discrete_pin_flag::RECORD_STREAM, 0, "serial is a record stream");
        assert_eq!(serial.layout.fields.iter().next().map(|field| (field.leaf, field.count)), Some((leaf::TEXT, 256)), "{{ text: TEXT × 256 }}");
        for (stream, size) in [("limits", 72), ("reset", 24)] {
            let pin = RawTables::discrete(stream);
            assert_ne!(pin.flags & discrete_pin_flag::RECORD_STREAM, 0, "{stream} is a record stream");
            assert_eq!(pin.layout.size, size, "{stream}'s record");
        }
    }
}
