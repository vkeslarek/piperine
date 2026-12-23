//! The device shape of the MCU core, built once with `ShapeBuilder`, and the positions its code reads and commits
//! through.
//!
//! The ports come first, in the field order of `std::mcu::McuIo`: `drive` (`U8` × 16, out, initial 2: released),
//! `pull` (`U8` × 16, out, initial 0: none), `level` (`U8` × 16, in), `adc_request` (`U32` × 4, out, initial 0),
//! `adc_reply` (`U32` × 4, in), `adc_code` (`U32` × 4, in), `dac_code` (`U32` × 2, out, initial 0), `adc_bits` and
//! `dac_bits` (`U8`, in). Then the four timing params (`F64`, `STRUCTURAL`: a change re-creates the instance), the
//! globals `transient` and `resolution`, the private record stream `serial` of `{ text: TEXT × 256 }`, the events
//! `start`, `wake` and `adc_ready`, the digital function `adc_reply_changed` (it fires `adc_ready` when a reply
//! changes: ABI §7.3 lets only a function see a change and turn it into an event) and the reaction `run`.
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

use crate::link::{ADC_CHANNELS, DAC_CHANNELS, PIN_COUNT};
use crate::serial::SERIAL_RECORD_BYTES;
use crate::tick::TimingParams;

/// The bytes of the `serial` record's text.
const SERIAL_CAPACITY: u32 = SERIAL_RECORD_BYTES as u32;

/// The fields of `WORD`.
static WORD_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::U32, offset: 0, count: 1 }];
/// `{ v: U32 }`: one element of the ADC and DAC ports.
static WORD: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&WORD_FIELDS) };

/// The fields of `SERIAL`.
static SERIAL_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("text"), leaf: leaf::TEXT, offset: 0, count: SERIAL_CAPACITY }];
/// `{ text: TEXT × 256 }`: one serial record, a line without its `\n`.
static SERIAL: ShapeLayout = ShapeLayout { size: SERIAL_CAPACITY, align: 1, fields: List::from_slice(&SERIAL_FIELDS) };

/// The timing params' defaults (spec D5): `call_cost` 1 µs, `loop_cost` 1 µs, `lookahead` 1 ms, `watchdog` 10 s.
pub const DEFAULT_TIMING: TimingParams = TimingParams { call_cost: 1e-6, loop_cost: 1e-6, lookahead: 1e-3, watchdog: 10.0 };

/// The discrete pins of the four timing params, read by `create`.
#[derive(Clone, Copy, Debug)]
pub struct TimingPins {
    /// `call_cost`.
    pub call_cost: DiscretePinIndex,
    /// `loop_cost`.
    pub loop_cost: DiscretePinIndex,
    /// `lookahead`.
    pub lookahead: DiscretePinIndex,
    /// `watchdog`.
    pub watchdog: DiscretePinIndex,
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
    /// Whether `adc_ready` fired in this microstep.
    pub adc_ready: ReadPosition,
    /// `level`, the whole array.
    pub level: ReadPosition,
    /// `adc_reply`, the whole array.
    pub adc_reply: ReadPosition,
    /// `adc_code`, the whole array.
    pub adc_code: ReadPosition,
    /// `adc_bits`.
    pub adc_bits: ReadPosition,
    /// `dac_bits`.
    pub dac_bits: ReadPosition,
}

/// The commit sites of the reaction `run`.
#[derive(Clone, Copy, Debug)]
pub struct RunSites {
    /// `drive`, one element.
    pub drive: CommitSiteIndex,
    /// `pull`, one element.
    pub pull: CommitSiteIndex,
    /// `adc_request`, one element.
    pub adc_request: CommitSiteIndex,
    /// `dac_code`, one element.
    pub dac_code: CommitSiteIndex,
    /// `serial`, one record.
    pub serial: CommitSiteIndex,
    /// `wake`, each commit replacing the pending one.
    pub wake: CommitSiteIndex,
}

/// The frame of the function `adc_reply_changed`.
#[derive(Clone, Copy, Debug)]
pub struct ReplyChangedFrame {
    /// The `CHANGED` aspect of each element of `adc_reply` (a whole-array read of `CHANGED` is not a read a
    /// function may make: its type would be the array view, the aspect one byte).
    pub changed: [ReadPosition; ADC_CHANNELS],
    /// The fire of `adc_ready`.
    pub adc_ready: WritePosition,
}

/// Where the device's code reads and commits, by role.
#[derive(Clone, Copy, Debug)]
pub struct McuPins {
    /// The timing params.
    pub timing: TimingPins,
    /// The reads of `run`.
    pub reads: RunReads,
    /// The commit sites of `run`.
    pub sites: RunSites,
    /// The frame of `adc_reply_changed`.
    pub reply_changed: ReplyChangedFrame,
}

/// The shape of the MCU core, the same for every firmware, and its positions.
pub struct McuShape {
    /// The frozen shape.
    pub shape: SharedShape,
    /// The positions the device's code uses.
    pub pins: McuPins,
}

/// The ports, params, globals and events as the builder declared them.
struct DeclaredPins {
    /// The `out` ports, in port order: `drive`, `pull`, `adc_request`, `dac_code`.
    drive: DiscretePinIndex,
    /// `pull`.
    pull: DiscretePinIndex,
    /// `level`.
    level: DiscretePinIndex,
    /// `adc_request`.
    adc_request: DiscretePinIndex,
    /// `adc_reply`.
    adc_reply: DiscretePinIndex,
    /// `adc_code`.
    adc_code: DiscretePinIndex,
    /// `dac_code`.
    dac_code: DiscretePinIndex,
    /// `adc_bits`.
    adc_bits: DiscretePinIndex,
    /// `dac_bits`.
    dac_bits: DiscretePinIndex,
    /// The timing params.
    timing: TimingPins,
    /// `transient`.
    transient: DiscretePinIndex,
    /// `resolution`.
    resolution: DiscretePinIndex,
    /// `serial`.
    serial: DiscretePinIndex,
    /// `start`.
    start: EventPinIndex,
    /// `wake`.
    wake: EventPinIndex,
    /// `adc_ready`.
    adc_ready: EventPinIndex,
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
        let declared = McuShape::declare(&mut builder);
        let reply_changed = McuShape::reply_changed(&mut builder, &declared);
        let (reads, sites) = McuShape::run(&mut builder, &declared);
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("the shape of the mcu core freezes: {refused}"));
        McuShape { shape, pins: McuPins { timing: declared.timing, reads, sites, reply_changed } }
    }

    /// The ports, the params, the globals, the record stream and the events.
    fn declare(builder: &mut ShapeBuilder) -> DeclaredPins {
        static RELEASED: [u8; 1] = [2];
        static NO_PULL: [u8; 1] = [0];
        static ZERO_CODE: [u8; 4] = [0; 4];
        let pins = PIN_COUNT as u64;
        let drive = McuShape::port(builder, 0, "drive", &BYTE, pins, Some(&RELEASED));
        let pull = McuShape::port(builder, 1, "pull", &BYTE, pins, Some(&NO_PULL));
        let level = McuShape::port(builder, 2, "level", &BYTE, pins, None);
        let adc_request = McuShape::port(builder, 3, "adc_request", &WORD, ADC_CHANNELS as u64, Some(&ZERO_CODE));
        let adc_reply = McuShape::port(builder, 4, "adc_reply", &WORD, ADC_CHANNELS as u64, None);
        let adc_code = McuShape::port(builder, 5, "adc_code", &WORD, ADC_CHANNELS as u64, None);
        let dac_code = McuShape::port(builder, 6, "dac_code", &WORD, DAC_CHANNELS as u64, Some(&ZERO_CODE));
        let adc_bits = McuShape::port(builder, 7, "adc_bits", &BYTE, 0, None);
        let dac_bits = McuShape::port(builder, 8, "dac_bits", &BYTE, 0, None);
        let timing = McuShape::timing(builder);
        let transient = builder.discrete_pin(DiscretePinSpecification::new("transient", &BIT, Linkage::analysis_transient()).origin("transient"));
        let resolution = builder.discrete_pin(DiscretePinSpecification::new("resolution", &F64, Linkage::resolution()).origin("resolution"));
        let serial = builder
            .discrete_pin(DiscretePinSpecification::new("serial", &SERIAL, Linkage::private()).origin("serial").flag(DiscretePinFlag::RecordStream));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()).origin("start"));
        let wake = builder.event_pin(EventPinSpecification::new("wake", Linkage::private()).origin("wake"));
        let adc_ready = builder.event_pin(EventPinSpecification::new("adc_ready", Linkage::private()).origin("adc_ready"));
        DeclaredPins {
            drive,
            pull,
            level,
            adc_request,
            adc_reply,
            adc_code,
            dac_code,
            adc_bits,
            dac_bits,
            timing,
            transient,
            resolution,
            serial,
            start,
            wake,
            adc_ready,
        }
    }

    /// A port at `position`; an element count of 0 is a single value.
    fn port(
        builder: &mut ShapeBuilder,
        position: u32,
        name: &'static str,
        layout: &'static ShapeLayout<'static>,
        element_count: u64,
        initial: Option<&'static [u8]>,
    ) -> DiscretePinIndex {
        let mut pin = DiscretePinSpecification::new(name, layout, Linkage::port(position)).origin(name);
        if element_count > 0 {
            pin = pin.element_count(element_count);
        }
        if let Some(bytes) = initial {
            pin = pin.initial_value(bytes);
        }
        builder.discrete_pin(pin)
    }

    /// The four timing params, `STRUCTURAL`, with the defaults of `DEFAULT_TIMING`.
    fn timing(builder: &mut ShapeBuilder) -> TimingPins {
        static CALL_COST: [u8; 8] = DEFAULT_TIMING.call_cost.to_le_bytes();
        static LOOP_COST: [u8; 8] = DEFAULT_TIMING.loop_cost.to_le_bytes();
        static LOOKAHEAD: [u8; 8] = DEFAULT_TIMING.lookahead.to_le_bytes();
        static WATCHDOG: [u8; 8] = DEFAULT_TIMING.watchdog.to_le_bytes();
        let mut param = |name: &'static str, default: &'static [u8]| {
            builder.discrete_pin(
                DiscretePinSpecification::new(name, &F64, Linkage::parameter()).origin(name).flag(DiscretePinFlag::Structural).initial_value(default),
            )
        };
        TimingPins {
            call_cost: param("call_cost", &CALL_COST),
            loop_cost: param("loop_cost", &LOOP_COST),
            lookahead: param("lookahead", &LOOKAHEAD),
            watchdog: param("watchdog", &WATCHDOG),
        }
    }

    /// The digital function `adc_reply_changed`: reads whether each element of `adc_reply` changed in the microstep
    /// and fires `adc_ready` if one did.
    fn reply_changed(builder: &mut ShapeBuilder, declared: &DeclaredPins) -> ReplyChangedFrame {
        let mut function = FunctionSpecification::new("adc_reply_changed").origin("adc_reply_changed");
        let changed = std::array::from_fn(|channel| function.read::<u8>(Read::discrete_pin_changed(declared.adc_reply).element(channel as u64)));
        let adc_ready = function.write::<u8>(Write::event_pin_fired(declared.adc_ready));
        builder.function(function);
        ReplyChangedFrame { changed, adc_ready }
    }

    /// The reaction `run`: triggered by the three events, `IRREVERSIBLE`, its reads and its commit sites.
    fn run(builder: &mut ShapeBuilder, declared: &DeclaredPins) -> (RunReads, RunSites) {
        let mut run = ReactionSpecification::new("run").origin("run");
        for event in [declared.start, declared.wake, declared.adc_ready] {
            run.triggered_by(event);
        }
        run.irreversible();
        let reads = RunReads {
            transient: run.read::<u8>(Read::discrete_pin_value(declared.transient)),
            resolution: run.read::<f64>(Read::discrete_pin_value(declared.resolution)),
            tick: run.read::<i64>(Read::tick()),
            start: run.read::<u8>(Read::event_pin_fired(declared.start)),
            wake: run.read::<u8>(Read::event_pin_fired(declared.wake)),
            adc_ready: run.read::<u8>(Read::event_pin_fired(declared.adc_ready)),
            level: run.read_array(Read::discrete_pin_value(declared.level).whole_array()),
            adc_reply: run.read_array(Read::discrete_pin_value(declared.adc_reply).whole_array()),
            adc_code: run.read_array(Read::discrete_pin_value(declared.adc_code).whole_array()),
            adc_bits: run.read::<u8>(Read::discrete_pin_value(declared.adc_bits)),
            dac_bits: run.read::<u8>(Read::discrete_pin_value(declared.dac_bits)),
        };
        let sites = RunSites {
            drive: run.commit_site(CommitSiteSpecification::discrete_pin(declared.drive, 0, 1)),
            pull: run.commit_site(CommitSiteSpecification::discrete_pin(declared.pull, 0, 1)),
            adc_request: run.commit_site(CommitSiteSpecification::discrete_pin(declared.adc_request, 0, 4)),
            dac_code: run.commit_site(CommitSiteSpecification::discrete_pin(declared.dac_code, 0, 4)),
            serial: run.commit_site(CommitSiteSpecification::discrete_pin(declared.serial, 0, SERIAL_CAPACITY)),
            wake: run.commit_site(CommitSiteSpecification::event_pin(declared.wake).replaces_pending()),
        };
        builder.reaction(run);
        (reads, sites)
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
        assert_eq!(triggers, ["start", "wake", "adc_ready"]);
        let wake = run.commit_sites.iter().last().expect("the wake site");
        assert_ne!(wake.flags & commit_site_flag::REPLACES_PENDING, 0, "the wake site replaces the pending wake");
    }

    #[test]
    fn params_are_structural() {
        for (name, default) in [
            ("call_cost", DEFAULT_TIMING.call_cost),
            ("loop_cost", DEFAULT_TIMING.loop_cost),
            ("lookahead", DEFAULT_TIMING.lookahead),
            ("watchdog", DEFAULT_TIMING.watchdog),
        ] {
            let pin = RawTables::discrete(name);
            assert_eq!(pin.linkage.linkage_kind, linkage_kind::PARAMETER, "{name} is a param");
            assert_ne!(pin.flags & discrete_pin_flag::STRUCTURAL, 0, "{name} is STRUCTURAL");
            assert_eq!(pin.layout.fields.iter().next().map(|field| field.leaf), Some(leaf::F64), "{name} is F64");
            assert_eq!(pin.initial_value.as_slice(), default.to_le_bytes(), "{name} defaults to {default} s");
        }
    }

    #[test]
    fn ports_follow_the_mcu_io_field_order() {
        // (name, leaf, element count, initial value) of each port of `McuIo`, in field order.
        let expected: [(&str, u32, u64, &[u8]); 9] = [
            ("drive", leaf::U8, 16, &[2]),
            ("pull", leaf::U8, 16, &[0]),
            ("level", leaf::U8, 16, &[]),
            ("adc_request", leaf::U32, 4, &[0, 0, 0, 0]),
            ("adc_reply", leaf::U32, 4, &[]),
            ("adc_code", leaf::U32, 4, &[]),
            ("dac_code", leaf::U32, 2, &[0, 0, 0, 0]),
            ("adc_bits", leaf::U8, 0, &[]),
            ("dac_bits", leaf::U8, 0, &[]),
        ];
        let raw = RawTables::of();
        let ports: Vec<_> = raw.discrete_pins.iter().filter(|pin| pin.linkage.linkage_kind == linkage_kind::PORT).collect();
        assert_eq!(ports.len(), expected.len(), "nine ports and no other");
        assert!(raw.continuous_pins.is_empty(), "no continuous pin: GenericMcu does the analog side");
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
    }
}
