//! The sequencer of an ADC: one queue of conversions for the four ways to ask for one.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use piperine_embedded::description::AdcPin;
use piperine_embedded::interrupt::InterruptSource;
use piperine_embedded::power_pwm::PwmEvent;

use crate::peripheral::{Attention, EventListener, Peripheral, PeripheralBus};
use crate::tick::Tick;

/// An input to convert, and its times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampledInput {
    /// The input.
    pub pin: AdcPin,
    /// Its place in the `adc` arrays of `McuIo` (`ChipDescription::adc_input`).
    pub channel: usize,
    /// How long the switch is closed.
    pub sample: Tick,
    /// From the end of the sample to the code.
    pub conversion: Tick,
}

/// A request of the sequencer, for the driver that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConversionRequest(pub u32);

/// A stream lost conversions: its buffer was full when one ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamOverrun;

/// The start of a conversion by an event of a PWM: what `PwmTimer::subscribe` takes.
pub struct AdcTrigger {
    /// The sequencer.
    pub sequencer: Rc<RefCell<AdcSequencer>>,
    /// The request that waits for the event (`AdcSequencer::arm`).
    pub request: ConversionRequest,
}

impl EventListener for AdcTrigger {
    /// Puts the conversion in the queue at the instant of the event.
    fn on_event(&mut self, _event: PwmEvent, at: Tick) {
        self.sequencer.borrow_mut().trigger(self.request, at);
    }
}

/// A conversion that waits for the converter.
#[derive(Clone, Copy, Debug)]
struct QueuedConversion {
    /// The request it is of.
    request: ConversionRequest,
    /// The input.
    input: SampledInput,
}

/// The conversion under way.
#[derive(Clone, Copy, Debug)]
struct ActiveConversion {
    /// What is converted, and for whom.
    queued: QueuedConversion,
    /// The instant the switch opens and the conversion is asked.
    opens: Tick,
    /// The number it was asked with; `None` until it is.
    number: Option<u32>,
}

/// What puts the conversions of a request in the queue.
#[derive(Debug)]
enum RequestKind {
    /// The call that made it, once.
    Once,
    /// `trigger`, one of the input each time.
    Triggered(SampledInput),
    /// The time: a round of the inputs each period.
    Periodic {
        /// The inputs of a round.
        inputs: Vec<SampledInput>,
        /// From the start of a round to that of the next.
        period: Tick,
        /// The start of the next round; `None` before the first run of the peripheral, which starts one.
        next: Option<Tick>,
        /// The codes that may wait.
        depth: usize,
    },
}

/// One request, and its codes.
#[derive(Debug)]
struct SequencerRequest {
    /// Its number.
    number: ConversionRequest,
    /// What asks for its conversions.
    kind: RequestKind,
    /// The inputs of a round.
    width: usize,
    /// The codes of the round under way.
    partial: Vec<u32>,
    /// The rounds that ended and were not taken, and the losses among them.
    rounds: VecDeque<Result<Vec<u32>, StreamOverrun>>,
    /// The last code.
    latest: Option<u32>,
}

impl SequencerRequest {
    /// A request with no code yet.
    fn new(number: ConversionRequest, kind: RequestKind, width: usize) -> SequencerRequest {
        SequencerRequest { number, kind, width, partial: Vec::new(), rounds: VecDeque::new(), latest: None }
    }

    /// Keeps the code of a conversion that ended, and the round when it was its last. A stream with no room for the round
    /// loses it whole, which a `take` says in its place. A triggered request keeps the last round alone.
    fn keep(&mut self, code: u32) {
        self.latest = Some(code);
        self.partial.push(code);
        if self.partial.len() < self.width {
            return;
        }
        let round = std::mem::take(&mut self.partial);
        let held: usize = self.rounds.iter().flatten().map(Vec::len).sum();
        match &self.kind {
            RequestKind::Periodic { depth, .. } if held + round.len() > *depth => self.lose(),
            RequestKind::Triggered(_) => self.rounds = VecDeque::from([Ok(round)]),
            _ => self.rounds.push_back(Ok(round)),
        }
    }

    /// Notes a loss after the rounds kept; losses in a row are one.
    fn lose(&mut self) {
        if !matches!(self.rounds.back(), Some(Err(StreamOverrun))) {
            self.rounds.push_back(Err(StreamOverrun));
        }
    }
}

/// The conversions of one ADC, one after another. The codes are those of the converter, not yet of the resolution asked.
///
/// A conversion closes the switch of its channel for the input's sample time, asks for the code under a new number as the
/// switch opens, and takes the code once the conversion time has passed, when the channel says it ended that number. Any other
/// answer is a panic of the firmware: a code is never given to another conversion.
pub struct AdcSequencer {
    /// The converter, for a message.
    converter: u8,
    /// The requests alive.
    requests: Vec<SequencerRequest>,
    /// The number of the last request.
    last: u32,
    /// The conversions that wait, in the order they were asked.
    queue: VecDeque<QueuedConversion>,
    /// The conversion under way.
    active: Option<ActiveConversion>,
    /// The channels whose switch a cancel left closed.
    left_closed: Vec<usize>,
}

impl AdcSequencer {
    /// The sequencer of converter `converter`, its queue empty.
    pub fn new(converter: u8) -> AdcSequencer {
        AdcSequencer { converter, requests: Vec::new(), last: 0, queue: VecDeque::new(), active: None, left_closed: Vec::new() }
    }

    /// Puts one conversion of each input in the queue, in order.
    pub fn start(&mut self, inputs: &[SampledInput]) -> ConversionRequest {
        let request = self.open(RequestKind::Once, inputs.len());
        self.queue.extend(inputs.iter().map(|input| QueuedConversion { request, input: *input }));
        request
    }

    /// A request whose conversions `trigger` starts, one each time. The code of the last one alone waits to be taken.
    pub fn arm(&mut self, input: SampledInput) -> ConversionRequest {
        self.open(RequestKind::Triggered(input), 1)
    }

    /// Puts the conversion of `request` in the queue at `at`, the instant the peripherals run at. An event of a request that was
    /// cancelled does nothing. An event that comes before the conversion of the last one has started is a panic of the
    /// firmware: the converter does not keep the pace, and the queue would grow for ever.
    pub fn trigger(&mut self, request: ConversionRequest, at: Tick) {
        let Some(held) = self.request(request) else { return };
        let RequestKind::Triggered(input) = held.kind else { panic!("{request:?} is not one a trigger starts") };
        assert!(
            !self.queue.iter().any(|queued| queued.request == request),
            "ADC {} was triggered at tick {} for pin {}, whose last triggered conversion has not started: the converter is too slow for its events",
            self.converter,
            at.0,
            input.pin.pin().0
        );
        self.queue.push_back(QueuedConversion { request, input });
    }

    /// A request that converts `inputs` again and again, a round each `period`, into a buffer of `depth` codes. The first round
    /// starts at once.
    pub fn stream(&mut self, inputs: &[SampledInput], period: Tick, depth: usize) -> ConversionRequest {
        assert!(period > Tick::ZERO, "a stream of ADC {} has a period of no tick", self.converter);
        self.open(RequestKind::Periodic { inputs: inputs.to_vec(), period, next: None, depth }, inputs.len())
    }

    /// Whether `request` has a round of codes, or a loss, not taken yet.
    pub fn is_done(&self, request: ConversionRequest) -> bool {
        self.request(request).is_some_and(|held| !held.rounds.is_empty())
    }

    /// Takes the oldest round of codes of `request`, one per input; `None` when there is none. A stream gives a loss in the
    /// place of the rounds lost, then goes on.
    pub fn take(&mut self, request: ConversionRequest) -> Option<Result<Vec<u32>, StreamOverrun>> {
        self.request_mut(request)?.rounds.pop_front()
    }

    /// The code of the last conversion of `request` that ended, taken or not.
    pub fn latest(&self, request: ConversionRequest) -> Option<u32> {
        self.request(request)?.latest
    }

    /// Ends `request`: a conversion under way is dropped. One that already ended, or was cancelled, is none.
    pub fn cancel(&mut self, request: ConversionRequest) {
        self.requests.retain(|held| held.number != request);
        self.queue.retain(|queued| queued.request != request);
        if let Some(active) = self.active.take_if(|active| active.queued.request == request) {
            self.left_closed.push(active.queued.input.channel);
        }
    }

    /// The interrupt raised at the end of each conversion of `pin`.
    pub fn source(pin: AdcPin) -> InterruptSource {
        InterruptSource::Adc(pin)
    }

    /// Makes a request of `kind`, `width` inputs a round. No input is a panic: it would never be done.
    fn open(&mut self, kind: RequestKind, width: usize) -> ConversionRequest {
        assert!(width > 0, "a request of ADC {} has no input", self.converter);
        self.last = self.last.wrapping_add(1);
        let number = ConversionRequest(self.last);
        self.requests.push(SequencerRequest::new(number, kind, width));
        number
    }

    /// The request called `number`, while it lives.
    fn request(&self, number: ConversionRequest) -> Option<&SequencerRequest> {
        self.requests.iter().find(|held| held.number == number)
    }

    /// The request called `number`, while it lives.
    fn request_mut(&mut self, number: ConversionRequest) -> Option<&mut SequencerRequest> {
        self.requests.iter_mut().find(|held| held.number == number)
    }

    /// Puts the rounds due at `now` in the queue. A round whose stream still has one waiting is a loss: other requests keep the
    /// converter.
    fn queue_rounds(&mut self, now: Tick) {
        for held in &mut self.requests {
            let request = held.number;
            let RequestKind::Periodic { inputs, period, next, .. } = &mut held.kind else { continue };
            if next.is_some_and(|next| next > now) {
                continue;
            }
            *next = Some(next.unwrap_or(now).after(*period));
            if self.queue.iter().any(|queued| queued.request == request) {
                held.lose();
            } else {
                self.queue.extend(inputs.iter().map(|input| QueuedConversion { request, input: *input }));
            }
        }
    }

    /// The conversion under way, or the next in the queue, whose switch closes now.
    fn current(&mut self, bus: &mut PeripheralBus<'_>) -> Option<ActiveConversion> {
        self.active.take().or_else(|| {
            let queued = self.queue.pop_front()?;
            bus.sample(queued.input.channel, true, bus.now());
            Some(ActiveConversion { queued, opens: bus.now().after(queued.input.sample), number: None })
        })
    }

    /// Opens the switch of `active` and asks for its conversion, ahead when its instant is within the window.
    fn ask(active: &mut ActiveConversion, bus: &mut PeripheralBus<'_>) {
        if active.number.is_none() && active.opens <= bus.window() {
            let channel = active.queued.input.channel;
            bus.sample(channel, false, active.opens);
            active.number = Some(AdcSequencer::fresh_number(channel, active.opens, bus));
        }
    }

    /// Asks for a conversion of `channel` at `at` under a number the channel does not answer already: one that a run of the
    /// firmware before a restart left there would pass for the new code.
    fn fresh_number(channel: usize, at: Tick, bus: &mut PeripheralBus<'_>) -> u32 {
        loop {
            let number = bus.convert(channel, at);
            if bus.converted(channel, number).is_none() {
                return number;
            }
        }
    }

    /// Gives the code of `active`, asked under `number`, to its request once its time has passed; when to look again until then.
    fn finish(&mut self, active: &ActiveConversion, number: u32, bus: &mut PeripheralBus<'_>) -> Option<Attention> {
        let input = active.queued.input;
        let ends = active.opens.after(input.conversion);
        if bus.now() < ends {
            return Some(Attention::at(ends));
        }
        let Some(code) = bus.converted(input.channel, number) else {
            // The answer to a conversion of no time comes later in the tick it is asked at.
            assert!(
                bus.now() <= active.opens,
                "conversion {number} of ADC channel {}, asked at tick {}, had no answer of that number at tick {}",
                input.channel,
                active.opens.0,
                bus.now().0
            );
            return Some(Attention { conversions: true, ..Attention::at(active.opens.after(Tick(1))) });
        };
        if let Some(held) = self.request_mut(active.queued.request) {
            held.keep(code);
        }
        bus.raise(AdcSequencer::source(input.pin));
        None
    }

    /// The starts of the next rounds of the streams.
    fn attention_of_streams(&self) -> Attention {
        self.requests.iter().fold(Attention::IDLE, |all, held| match held.kind {
            RequestKind::Periodic { next: Some(next), .. } => all.union(Attention::at(next)),
            _ => all,
        })
    }
}

impl Peripheral for AdcSequencer {
    /// Closes and opens the switch, asks for the conversion and takes the code that echoes its number.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        for channel in std::mem::take(&mut self.left_closed) {
            bus.sample(channel, false, bus.now());
        }
        self.queue_rounds(bus.now());
        while let Some(mut active) = self.current(bus) {
            AdcSequencer::ask(&mut active, bus);
            let waits = match active.number {
                Some(number) => self.finish(&active, number, bus),
                None => Some(Attention::at(active.opens)),
            };
            if let Some(attention) = waits {
                self.active = Some(active);
                return attention.union(self.attention_of_streams());
            }
        }
        self.attention_of_streams()
    }
}
