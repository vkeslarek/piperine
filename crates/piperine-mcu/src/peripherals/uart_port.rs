//! The serial port: its frames sent ahead, and each bit received sampled at its centre.
//!
//! Every instant of a frame is counted from its start, so a rate that is no whole number of ticks a bit is never off by more
//! than half a tick: the errors do not add.

use std::collections::VecDeque;

use piperine_embedded::bus::{Parity, StopBits, UartConfig};
use piperine_embedded::description::PortId;
use piperine_embedded::hal_nb::serial::ErrorKind;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use crate::tick::{Tick, TickLength, TimeUnit};

/// The form of a frame: its bits and their times.
#[derive(Clone, Copy, Debug)]
struct FrameShape {
    /// The bits per second.
    baud: u32,
    /// The ticks of a second.
    second: Tick,
    /// The data bits.
    data_bits: u8,
    /// The parity.
    parity: Parity,
    /// The stop bits.
    stop_bits: u8,
}

impl FrameShape {
    /// The frame of `config`, in ticks of `resolution`.
    fn of(config: &UartConfig, resolution: TickLength) -> FrameShape {
        let Some(second) = resolution.units_up(1_000, TimeUnit::Millisecond) else {
            panic!("a second is more than {} ticks", u64::MAX);
        };
        let stop_bits = match config.stop_bits {
            StopBits::One => 1,
            StopBits::Two => 2,
        };
        FrameShape { baud: config.baud, second, data_bits: config.data_bits, parity: config.parity, stop_bits }
    }

    /// The nearest tick to `half_bits` halves of a bit after `start`.
    fn instant(self, start: Tick, half_bits: u32) -> Tick {
        let halves = 2 * u128::from(self.baud);
        let ticks = (u128::from(half_bits) * u128::from(self.second.0) + halves / 2) / halves;
        match u64::try_from(ticks) {
            Ok(ticks) => start.after(Tick(ticks)),
            Err(_) => panic!("{half_bits} halves of a bit at {} baud are more than {} ticks", self.baud, u64::MAX),
        }
    }

    /// The bits of a frame before its stop bits.
    fn bits_before_stop(self) -> u32 {
        1 + u32::from(self.data_bits) + u32::from(self.parity != Parity::None)
    }

    /// The parity bit of `byte`; `None` in a frame without one.
    fn parity_bit(self, byte: u8) -> Option<bool> {
        let is_odd = byte.count_ones() % 2 == 1;
        match self.parity {
            Parity::None => None,
            Parity::Even => Some(is_odd),
            Parity::Odd => Some(!is_odd),
        }
    }

    /// The bits of the data of `byte`: those above the frame's are dropped, as the hardware does.
    fn data(self, byte: u8) -> u8 {
        byte & (u8::MAX >> (8 - self.data_bits))
    }

    /// The levels of the frame of `byte`, a bit each, the stop bits as one.
    fn levels(self, byte: u8) -> Vec<bool> {
        let data = self.data(byte);
        let mut levels = vec![false];
        levels.extend((0..self.data_bits).map(|bit| data >> bit & 1 == 1));
        levels.extend(self.parity_bit(data));
        levels.push(true);
        levels
    }
}

/// The half of the port that sends.
#[derive(Debug)]
struct FrameSender {
    /// The pad.
    pad: PadIndex,
    /// The bytes whose frame has no instant yet.
    waiting: VecDeque<u8>,
    /// The changes of the pad not committed yet.
    changes: VecDeque<(Tick, bool)>,
    /// The level after the last change; `None` before the pad has its idle level.
    level: Option<bool>,
    /// The end of the last frame while the port sends; `None` at rest.
    ends: Option<Tick>,
}

impl FrameSender {
    /// The change of the pad to `level` at `at`, when it is one.
    fn change(&mut self, level: bool, at: Tick) {
        if self.level != Some(level) {
            self.level = Some(level);
            self.changes.push_back((at, level));
        }
    }

    /// Gives each byte that waits its frame: at `now`, or at the tick the frame before it ends.
    fn place(&mut self, shape: FrameShape, now: Tick) {
        self.change(true, now);
        while let Some(byte) = self.waiting.pop_front() {
            let start = self.ends.map_or(now, |ends| ends.max(now));
            for (bit, level) in (0..).zip(shape.levels(byte)) {
                self.change(level, shape.instant(start, 2 * bit));
            }
            self.ends = Some(shape.instant(start, 2 * (shape.bits_before_stop() + u32::from(shape.stop_bits))));
        }
    }

    /// Commits the changes up to the window. When to run next: at the first change past it, or at the end of the last frame.
    fn commit(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        while let Some((at, level)) = self.changes.pop_front_if(|(at, _)| *at <= bus.window()) {
            bus.drive(self.pad, if level { DriveCode::High } else { DriveCode::Low }, at);
        }
        let next = self.changes.front().map(|(at, _)| *at);
        next.or(self.ends).map_or(Attention::IDLE, Attention::at)
    }

    /// Whether the last frame has just ended; the port is then at rest.
    fn has_ended(&mut self, now: Tick) -> bool {
        self.waiting.is_empty() && self.ends.take_if(|ends| *ends <= now).is_some()
    }
}

/// A frame being received.
#[derive(Clone, Copy, Debug)]
struct FrameReception {
    /// The instant of its start edge.
    start: Tick,
    /// The bits sampled so far, the start bit too.
    sampled: u32,
    /// The bits after the start bit, the first the lowest: the data, the parity and the stop bit.
    bits: u32,
    /// Whether a bit was at neither level.
    is_noisy: bool,
}

impl FrameReception {
    /// The instant of the centre of the next bit.
    fn centre(&self, shape: FrameShape) -> Tick {
        shape.instant(self.start, 2 * self.sampled + 1)
    }

    /// Takes `level` as the next bit; false when it is a start bit that is not low at its centre: the edge was a glitch.
    fn sample(&mut self, level: PadLevel) -> bool {
        if self.sampled == 0 && level != PadLevel::Low {
            return false;
        }
        self.is_noisy |= level == PadLevel::Unknown;
        if level == PadLevel::High {
            self.bits |= 1 << (self.sampled - 1);
        }
        self.sampled += 1;
        true
    }

    /// The byte, or what is wrong with the frame, once its first stop bit is sampled; `None` before.
    fn result(&self, shape: FrameShape) -> Option<Result<u8, ErrorKind>> {
        let before_stop = shape.bits_before_stop();
        if self.sampled <= before_stop {
            return None;
        }
        let bit = |place: u32| self.bits >> (place - 1) & 1 == 1;
        let data = shape.data(self.bits as u8);
        Some(if self.is_noisy {
            Err(ErrorKind::Noise)
        } else if !bit(before_stop) {
            Err(ErrorKind::FrameFormat)
        } else if shape.parity_bit(data).is_some_and(|parity| parity != bit(before_stop - 1)) {
            Err(ErrorKind::Parity)
        } else {
            Ok(data)
        })
    }
}

/// What was received and not taken, in order: the bytes up to the first fault in one piece, which `peek` lends.
#[derive(Debug)]
struct ReceiveBuffer {
    /// The bytes it holds before one more is an overrun.
    depth: usize,
    /// The bytes before the first fault.
    clean: Vec<u8>,
    /// The first fault and what came after it.
    rest: VecDeque<Result<u8, ErrorKind>>,
}

impl ReceiveBuffer {
    /// What it holds.
    fn len(&self) -> usize {
        self.clean.len() + self.rest.len()
    }

    /// Keeps `item`. When it is full, what comes is lost, and an overrun stands in its place, one for all lost in a row.
    /// Whether something was kept.
    fn push(&mut self, item: Result<u8, ErrorKind>) -> bool {
        let is_full = self.len() >= self.depth;
        if is_full && matches!(self.rest.back(), Some(Err(ErrorKind::Overrun))) {
            return false;
        }
        let item = if is_full { Err(ErrorKind::Overrun) } else { item };
        match item {
            Ok(byte) if self.rest.is_empty() => self.clean.push(byte),
            item => self.rest.push_back(item),
        }
        true
    }

    /// Takes the oldest.
    fn take(&mut self) -> Option<Result<u8, ErrorKind>> {
        if !self.clean.is_empty() {
            return Some(Ok(self.clean.remove(0)));
        }
        let fault = self.rest.pop_front()?;
        while let Some(Ok(byte)) = self.rest.pop_front_if(|item| item.is_ok()) {
            self.clean.push(byte);
        }
        Some(fault)
    }
}

/// The half of the port that receives.
#[derive(Debug)]
struct FrameReceiver {
    /// The pad.
    pad: PadIndex,
    /// The instant of the first run: the level of that instant is the line's as the port was made, and no edge.
    made: Option<Tick>,
    /// Whether the line was last seen high: a start edge is a fall from there.
    is_high: bool,
    /// The frame under way.
    frame: Option<FrameReception>,
    /// What was received.
    buffer: ReceiveBuffer,
}

impl FrameReceiver {
    /// Samples the bit whose centre is now, or looks for a start edge. Whether something was received.
    fn run(&mut self, shape: FrameShape, bus: &PeripheralBus<'_>) -> bool {
        let level = bus.level(self.pad);
        let received = match self.frame.take() {
            Some(frame) if frame.centre(shape) > bus.now() => {
                self.frame = Some(frame);
                return false;
            }
            Some(frame) => self.sample(frame, level, shape),
            None => {
                self.find_start(level, bus.now());
                false
            }
        };
        if level != PadLevel::Unknown {
            self.is_high = level == PadLevel::High;
        }
        received
    }

    /// Takes `level` as the next bit of `frame`, which goes on, ends or was none.
    fn sample(&mut self, mut frame: FrameReception, level: PadLevel, shape: FrameShape) -> bool {
        if !frame.sample(level) {
            return false;
        }
        match frame.result(shape) {
            Some(result) => self.buffer.push(result),
            None => {
                self.frame = Some(frame);
                false
            }
        }
    }

    /// Starts a frame at `now` when the line fell there.
    fn find_start(&mut self, level: PadLevel, now: Tick) {
        let made = *self.made.get_or_insert(now);
        if self.is_high && level == PadLevel::Low && now > made {
            self.frame = Some(FrameReception { start: now, sampled: 0, bits: 0, is_noisy: false });
        }
    }

    /// When to run next: at the centre of the next bit, or at a crossing of the idle line.
    fn attention(&self, shape: FrameShape) -> Attention {
        match &self.frame {
            Some(frame) => Attention::at(frame.centre(shape)),
            // A start edge needs nothing of the port until the centre of its start bit, half a bit later.
            None => Attention::pads(PadMask::of(self.pad)).with_latency(shape.instant(Tick::ZERO, 1)),
        }
    }
}

/// A port: a transmitter and a receiver that work at once.
///
/// The receiver waits for a fall of the line, samples each bit at its centre, and is free again from the centre of the first
/// stop bit: the next frame may start at the tick the stop bit ends. After a frame whose stop bit is low it waits for the line
/// to be high first.
#[derive(Debug)]
pub struct UartPort {
    /// The port.
    port: PortId,
    /// The frame.
    shape: FrameShape,
    /// The transmitter.
    sender: FrameSender,
    /// The receiver.
    receiver: FrameReceiver,
}

impl UartPort {
    /// The port `port` on the pads `tx`, at its idle level, and `rx`.
    pub fn new(port: PortId, tx: PadIndex, rx: PadIndex, config: &UartConfig, resolution: TickLength) -> UartPort {
        let buffer = ReceiveBuffer { depth: config.receive_buffer, clean: Vec::new(), rest: VecDeque::new() };
        UartPort {
            port,
            shape: FrameShape::of(config, resolution),
            sender: FrameSender { pad: tx, waiting: VecDeque::new(), changes: VecDeque::new(), level: None, ends: None },
            receiver: FrameReceiver { pad: rx, made: None, is_high: false, frame: None, buffer },
        }
    }

    /// Sends `bytes` after those already given.
    pub fn start(&mut self, bytes: &[u8]) {
        self.sender.waiting.extend(bytes);
    }

    /// Whether all the bytes given are sent, their stop bits too.
    pub fn is_done(&self) -> bool {
        self.sender.waiting.is_empty() && self.sender.ends.is_none()
    }

    /// The bytes, or faults, received and not taken.
    pub fn received(&self) -> usize {
        self.receiver.buffer.len()
    }

    /// The bytes received and not taken, up to the first fault, without taking them.
    pub fn peek(&self) -> &[u8] {
        &self.receiver.buffer.clean
    }

    /// Takes the oldest byte received, or the fault in its place; `None` when there is none.
    pub fn take(&mut self) -> Option<Result<u8, ErrorKind>> {
        self.receiver.buffer.take()
    }

    /// The interrupt raised at each byte or fault received.
    pub fn source(&self) -> InterruptSource {
        InterruptSource::Received(self.port)
    }

    /// The interrupt raised when all is sent.
    pub fn source_of_sent(&self) -> InterruptSource {
        InterruptSource::Sent(self.port)
    }
}

impl Peripheral for UartPort {
    /// Commits the frames up to the window, and samples the bits of the one being received.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if self.sender.has_ended(bus.now()) {
            bus.raise(self.source_of_sent());
        }
        self.sender.place(self.shape, bus.now());
        let sending = self.sender.commit(bus);
        if self.receiver.run(self.shape, bus) {
            bus.raise(self.source());
        }
        sending.union(self.receiver.attention(self.shape))
    }
}
