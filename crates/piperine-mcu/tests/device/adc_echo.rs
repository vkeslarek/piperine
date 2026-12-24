//! `AdcEcho`, the converter the bench wires to each core: it answers a request on `adc_request[k]` in the same
//! tick, one microstep later, with `adc_code[k]` = the tick modulo 4096 and `adc_reply[k]` = the request, as
//! `GenericMcu` answers from the accepted solution. So the code a firmware reads names the instant it was read at.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, aspect, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
use piperine_mcu::piperine_abi;

/// The channels of the converter.
const CHANNELS: usize = 4;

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
    /// The site on `adc_reply`.
    reply: CommitSiteIndex,
    /// The site on `adc_code`.
    code: CommitSiteIndex,
}

/// The converter: no state; its shape and positions are built once.
pub(crate) struct AdcEcho;

impl AdcEcho {
    /// The device type, built once.
    pub(crate) fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<AdcEcho>("adc_echo"))
    }

    /// The shape and its positions, built once.
    fn built() -> &'static (SharedShape, EchoPins) {
        static SHAPE: OnceLock<(SharedShape, EchoPins)> = OnceLock::new();
        SHAPE.get_or_init(AdcEcho::build)
    }

    /// The ports `adc_request` (in), `adc_reply` and `adc_code` (out, initial 0), the event `go`, the function that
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
        let request = port(&mut builder, 0, "adc_request", None);
        let reply = port(&mut builder, 1, "adc_reply", Some(&ZERO));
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

impl DeviceImplementation for AdcEcho {
    fn default_shape() -> &'static SharedShape {
        &AdcEcho::built().0
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AdcEcho, AdcEcho::built().0.clone()))
    }

    /// `request_changed`: fires `go` when a request changed.
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() != 0 {
            return Err(Fault::unknown_function(function));
        }
        let pins = AdcEcho::built().1;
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
        let pins = AdcEcho::built().1;
        let code = (frame.read::<i64>(pins.tick)? % 4096) as u32;
        for channel in 0..CHANNELS {
            let request = AdcEcho::word(frame, pins.requests, channel)?;
            if request != AdcEcho::word(frame, pins.replies, channel)? {
                frame.commit_site(pins.code).element(channel as u64).commit(&code, 0.0)?;
                frame.commit_site(pins.reply).element(channel as u64).commit(&request, 0.0)?;
            }
        }
        Ok(ReactionOutcome::Continue)
    }
}
