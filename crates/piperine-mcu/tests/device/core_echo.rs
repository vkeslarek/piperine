//! What the bench wires to a core in place of the cells of `std::mcu`.
//!
//! `CoreEcho` is the converter: it answers a new number on `adc_convert[k]` in the same tick, one microstep later, with
//! `adc_code[k]` = the tick modulo 4096 and `adc_done[k]` = the number, as `McuAdcInput` answers from the accepted
//! solution. So the code a firmware reads names the instant its conversion was asked at.
//!
//! `PadLoop` ties pads in pairs, each pair one wire with a pull-up of the board: a change of `drive` is a change of both
//! `level`s one microstep later, and of the `edge` count of each pad of the two that is watched.

use std::sync::OnceLock;

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::layout::BYTE;
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, aspect, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
use piperine_mcu::link::{ADC_CHANNELS, PAD_COUNT};
use piperine_mcu::piperine_abi;

/// The channels of the converter.
const CHANNELS: usize = ADC_CHANNELS;

/// The fields of `WORD`.
static WORD_FIELDS: [ShapeField; 1] = [ShapeField { name: Str::from_static("v"), leaf: leaf::U32, offset: 0, count: 1 }];
/// `{ v: U32 }`: one element of the three ports.
static WORD: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&WORD_FIELDS) };

/// The positions the echo's code uses.
#[derive(Clone, Copy)]
struct EchoPins {
    /// The `CHANGED` aspect of each request.
    changed: [ReadPosition; CHANNELS],
    /// The fire of `go`.
    go: WritePosition,
    /// The requests, whole.
    requests: ReadPosition,
    /// The replies, whole.
    replies: ReadPosition,
    /// `TICK`.
    tick: ReadPosition,
    /// The site on `adc_done`.
    reply: CommitSiteIndex,
    /// The site on `adc_code`.
    code: CommitSiteIndex,
}

/// The converter: no state; its shape and positions are built once.
pub(crate) struct CoreEcho;

impl CoreEcho {
    /// The device type, built once.
    pub(crate) fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<CoreEcho>("core_echo"))
    }

    /// The shape and its positions, built once.
    fn built() -> &'static (SharedShape, EchoPins) {
        static SHAPE: OnceLock<(SharedShape, EchoPins)> = OnceLock::new();
        SHAPE.get_or_init(CoreEcho::build)
    }

    /// The ports `adc_convert` (in), `adc_done` and `adc_code` (out, initial 0), the event `go`, the function that
    /// fires it when a request changes and the reaction that answers.
    fn build() -> (SharedShape, EchoPins) {
        static ZERO: [u8; 4] = [0; 4];
        let mut builder = ShapeBuilder::new();
        let port = |builder: &mut ShapeBuilder, position: u32, name: &'static str, initial: Option<&'static [u8]>| {
            let mut pin = DiscretePinSpecification::new(name, &WORD, Linkage::port(position)).origin(name).element_count(CHANNELS as u64);
            if let Some(bytes) = initial {
                pin = pin.initial_value(bytes);
            }
            builder.discrete_pin(pin)
        };
        let request = port(&mut builder, 0, "adc_convert", None);
        let reply = port(&mut builder, 1, "adc_done", Some(&ZERO));
        let code = port(&mut builder, 2, "adc_code", Some(&ZERO));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()).origin("go"));
        let mut function = FunctionSpecification::new("request_changed").origin("request_changed");
        let changed = std::array::from_fn(|channel| function.read::<u8>(Read::discrete_pin_changed(request).element(channel as u64)));
        let go_write = function.write::<u8>(Write::event_pin_fired(go));
        builder.function(function);
        let mut answer = ReactionSpecification::new("answer").origin("answer");
        answer.triggered_by(go);
        let requests = answer.read_array(Read::discrete_pin_value(request).whole_array());
        let replies = answer.read_array(Read::discrete_pin_value(reply).whole_array());
        let tick = answer.read::<i64>(Read::tick());
        let reply_site = answer.commit_site(CommitSiteSpecification::discrete_pin(reply, 0, 4));
        let code_site = answer.commit_site(CommitSiteSpecification::discrete_pin(code, 0, 4));
        builder.reaction(answer);
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("the echo's shape freezes: {refused}"));
        (shape, EchoPins { changed, go: go_write, requests, replies, tick, reply: reply_site, code: code_site })
    }

    /// Element `element` of the whole-array read at `position`, as a `u32`.
    fn word(frame: &ReactionFrameLens<'_>, position: ReadPosition, element: usize) -> Result<u32, Fault> {
        let view = frame.array(position)?;
        let bytes = view.element(element as u64, aspect::DISCRETE_PIN_VALUE).ok_or_else(|| Fault::new(1, format!("no element {element}")))?;
        let word: [u8; 4] = bytes.try_into().map_err(|_| Fault::new(1, "an element is not four bytes".to_string()))?;
        Ok(u32::from_le_bytes(word))
    }
}

impl DeviceImplementation for CoreEcho {
    fn default_shape() -> &'static SharedShape {
        &CoreEcho::built().0
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CoreEcho, CoreEcho::built().0.clone()))
    }

    /// `request_changed`: fires `go` when a request changed.
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() != 0 {
            return Err(Fault::unknown_function(function));
        }
        let pins = CoreEcho::built().1;
        let mut changed = false;
        for position in pins.changed {
            changed |= frame.read::<u8>(position)? != 0;
        }
        frame.write(pins.go, &u8::from(changed))
    }

    /// `answer`: each channel whose request differs from its reply gets its code, then its reply.
    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        if reaction.position() != 0 {
            return Err(Fault::unknown_reaction(reaction));
        }
        let pins = CoreEcho::built().1;
        let code = (frame.read::<i64>(pins.tick)? % 4096) as u32;
        for channel in 0..CHANNELS {
            let request = CoreEcho::word(frame, pins.requests, channel)?;
            if request != CoreEcho::word(frame, pins.replies, channel)? {
                frame.commit_site(pins.code).element(channel as u64).commit(&code, 0.0)?;
                frame.commit_site(pins.reply).element(channel as u64).commit(&request, 0.0)?;
            }
        }
        Ok(ReactionOutcome::Continue)
    }
}

/// The positions the code of the ties uses.
#[derive(Clone, Copy)]
struct TiePins {
    /// The param `count`.
    count: DiscretePinIndex,
    /// The param `offset`.
    offset: DiscretePinIndex,
    /// The `CHANGED` aspect of each element of `drive` and of `pull`.
    changed: [[ReadPosition; PAD_COUNT]; 2],
    /// The fire of `go`.
    go: WritePosition,
    /// `drive`, whole.
    drive: ReadPosition,
    /// `watch`, whole.
    watch: ReadPosition,
    /// `level`, whole.
    level: ReadPosition,
    /// `edge`, whole.
    edge: ReadPosition,
    /// The site on `level`.
    level_site: CommitSiteIndex,
    /// The site on `edge`.
    edge_site: CommitSiteIndex,
}

/// The ties of one core's pads: pad `k` with pad `k + offset`, for `k` under `count`.
pub(crate) struct PadLoop {
    /// How many pads are tied to another.
    count: usize,
    /// How far apart the two pads of a wire are.
    offset: usize,
}

impl PadLoop {
    /// An instance that ties the pads `0..count` to those `offset` above them.
    pub(crate) fn tying(count: u32, offset: u32) -> Result<DeviceHandle, CallError> {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        let pins = PadLoop::built().1;
        let values = [(pins.count.position(), count.to_le_bytes()), (pins.offset.position(), offset.to_le_bytes())];
        let values: Vec<(u32, &[u8])> = values.iter().map(|(pin, bytes)| (*pin, bytes.as_slice())).collect();
        DeviceHandle::create(DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<PadLoop>("pad_loop")), &values)
    }

    /// The shape and its positions, built once.
    fn built() -> &'static (SharedShape, TiePins) {
        static SHAPE: OnceLock<(SharedShape, TiePins)> = OnceLock::new();
        SHAPE.get_or_init(PadLoop::build)
    }

    /// The ports `drive`, `pull`, `watch` (in), `level` (out, initial 1) and `edge` (out, initial 0), the two params, the
    /// event `go`, the function that fires it when a drive or a pull changes, and the reaction that moves the wires.
    fn build() -> (SharedShape, TiePins) {
        static HIGH: [u8; 1] = [1];
        static ZERO: [u8; 4] = [0; 4];
        let mut builder = ShapeBuilder::new();
        let mut port = |position: u32, name: &'static str, layout: &'static ShapeLayout<'static>, initial: Option<&'static [u8]>| {
            let mut pin = DiscretePinSpecification::new(name, layout, Linkage::port(position)).origin(name).element_count(PAD_COUNT as u64);
            if let Some(bytes) = initial {
                pin = pin.initial_value(bytes);
            }
            builder.discrete_pin(pin)
        };
        let (drive, pull) = (port(0, "drive", &BYTE, None), port(1, "pull", &BYTE, None));
        let watch = port(2, "watch", &BYTE, None);
        let (level, edge) = (port(3, "level", &BYTE, Some(&HIGH)), port(4, "edge", &WORD, Some(&ZERO)));
        let [count, offset] = ["count", "offset"].map(|name| {
            builder.discrete_pin(DiscretePinSpecification::new(name, &WORD, Linkage::parameter()).origin(name).flag(DiscretePinFlag::Structural).initial_value(&ZERO))
        });
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()).origin("go"));
        let mut function = FunctionSpecification::new("pads_changed").origin("pads_changed");
        let changed = [drive, pull].map(|pin| std::array::from_fn(|pad| function.read::<u8>(Read::discrete_pin_changed(pin).element(pad as u64))));
        let go_write = function.write::<u8>(Write::event_pin_fired(go));
        builder.function(function);
        let mut tie = ReactionSpecification::new("tie").origin("tie");
        tie.triggered_by(go);
        let [drive, watch, level_read, edge_read] = [drive, watch, level, edge].map(|pin| tie.read_array(Read::discrete_pin_value(pin).whole_array()));
        let level_site = tie.commit_site(CommitSiteSpecification::discrete_pin(level, 0, 1));
        let edge_site = tie.commit_site(CommitSiteSpecification::discrete_pin(edge, 0, 4));
        builder.reaction(tie);
        let shape = builder.freeze().unwrap_or_else(|refused| panic!("the shape of the ties freezes: {refused}"));
        (shape, TiePins { count, offset, changed, go: go_write, drive, watch, level: level_read, edge: edge_read, level_site, edge_site })
    }

    /// Element `pad` of the whole-array read of bytes at `position`.
    fn byte(frame: &ReactionFrameLens<'_>, position: ReadPosition, pad: usize) -> Result<u8, Fault> {
        let view = frame.array(position)?;
        let bytes = view.element(pad as u64, aspect::DISCRETE_PIN_VALUE).ok_or_else(|| Fault::new(1, format!("no pad {pad}")))?;
        bytes.first().copied().ok_or_else(|| Fault::new(1, "an element has no byte"))
    }

    /// Puts `level` on `pad`, and counts the edge when the pad is watched and it is one.
    fn put(frame: &mut ReactionFrameLens<'_>, pad: usize, level: u8) -> Result<(), Fault> {
        let pins = PadLoop::built().1;
        if PadLoop::byte(frame, pins.level, pad)? == level {
            return Ok(());
        }
        if PadLoop::byte(frame, pins.watch, pad)? != 0 {
            let edges = CoreEcho::word(frame, pins.edge, pad)?.wrapping_add(1);
            frame.commit_site(pins.edge_site).element(pad as u64).commit(&edges, 0.0)?;
        }
        frame.commit_site(pins.level_site).element(pad as u64).commit(&level, 0.0)
    }
}

impl DeviceImplementation for PadLoop {
    fn default_shape() -> &'static SharedShape {
        &PadLoop::built().0
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        let (shape, pins) = PadLoop::built();
        let word = |pin: DiscretePinIndex| values.get(pin).and_then(|bytes| bytes.try_into().ok()).map_or(0, |bytes| u32::from_le_bytes(bytes) as usize);
        let ties = PadLoop { count: word(pins.count), offset: word(pins.offset) };
        if ties.count > ties.offset || ties.count + ties.offset > PAD_COUNT {
            return Err(Fault::new(1, format!("{} pads cannot be tied {} apart", ties.count, ties.offset)));
        }
        Ok((ties, shape.clone()))
    }

    /// `pads_changed`: fires `go` when a drive or a pull changed.
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() != 0 {
            return Err(Fault::unknown_function(function));
        }
        let pins = PadLoop::built().1;
        let mut changed = false;
        for position in pins.changed.iter().flatten() {
            changed |= frame.read::<u8>(*position)? != 0;
        }
        frame.write(pins.go, &u8::from(changed))
    }

    /// `tie`: each wire is low while one of its two pads drives low, and high otherwise.
    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        if reaction.position() != 0 {
            return Err(Fault::unknown_reaction(reaction));
        }
        let pins = PadLoop::built().1;
        for pad in 0..self.count {
            let low = PadLoop::byte(frame, pins.drive, pad)? == 0 || PadLoop::byte(frame, pins.drive, pad + self.offset)? == 0;
            PadLoop::put(frame, pad, u8::from(!low))?;
            PadLoop::put(frame, pad + self.offset, u8::from(!low))?;
        }
        Ok(ReactionOutcome::Continue)
    }
}
