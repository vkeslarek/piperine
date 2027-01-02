//! The CAN controller, on the two lines of a transceiver: TXD low drives the bus dominant, RXD low reads it dominant.
//!
//! Frames are those of CAN 2.0 (ISO 11898-1): a start of frame, the arbitration field, the control field, the data, a
//! CRC of 15 bits, stuffed from the start of frame to the CRC, and then, unstuffed, the CRC delimiter, the acknowledge
//! slot, its delimiter and seven recessive bits of end of frame; three more are the intermission. Each bit is sampled at
//! the sample point. A controller that sends and reads dominant where it sent recessive in the arbitration field goes on
//! as a receiver and sends its frame once the bus is free. A receiver that has the frame right drives the acknowledge
//! slot dominant. A fault (a bit error, a stuff, form or CRC error, no acknowledge) ends what this controller drives;
//! it waits for eleven recessive bits and sends what it has again. No error frame is sent, and there is no
//! resynchronisation inside a frame: the controllers of one bus count the same ticks from the same start of frame.

use std::collections::VecDeque;

use piperine_embedded::bus::CanConfig;
use piperine_embedded::can::{ErrorKind, ExtendedId, Frame, Id, StandardId};
use piperine_embedded::description::PortId;
use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::can::CanFrame;
use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use crate::peripherals::i2c_controller::{BusPeriod, PadSchedule};
use crate::peripherals::spi_controller::SpiShape;
use crate::tick::{Tick, TickLength};

/// The bits of a frame as they are numbered before stuffing.
struct FrameLayout;

impl FrameLayout {
    /// The bits of the CRC.
    const CRC: usize = 15;
    /// The position of IDE, which says which of the two layouts follows.
    const IDE: usize = 13;
    /// The bits before the data of a standard frame and of an extended one.
    const HEADERS: (usize, usize) = (19, 39);
    /// The recessive bits after the CRC: delimiter, acknowledge slot, delimiter, end of frame.
    const TAIL: u8 = 10;
    /// The acknowledge slot's place in the tail.
    const ACKNOWLEDGE: u8 = 1;
    /// The bits of the intermission.
    const INTERMISSION: u64 = 3;
    /// The recessive bits after a fault before the bus is free.
    const RECOVERY: u8 = 11;

    /// The low `width` bits of `value`, the most significant first.
    fn push(bits: &mut Vec<bool>, value: u32, width: usize) {
        bits.extend((0..width).rev().map(|bit| value >> bit & 1 == 1));
    }

    /// The CRC of CAN over `bits`: the polynomial `0x4599`, the register from 0.
    fn crc(bits: &[bool]) -> u32 {
        bits.iter().fold(0u32, |register, &bit| {
            let feedback = bit != (register >> 14 & 1 == 1);
            let shifted = register << 1 & 0x7FFF;
            if feedback { shifted ^ 0x4599 } else { shifted }
        })
    }

    /// The bits of `frame` from the start of frame to the CRC, not stuffed.
    fn unstuffed(frame: &CanFrame) -> Vec<bool> {
        let mut bits = vec![false];
        match frame.id() {
            Id::Standard(id) => {
                FrameLayout::push(&mut bits, u32::from(id.as_raw()), 11);
                bits.extend([frame.is_remote_frame(), false, false]);
            }
            Id::Extended(id) => {
                FrameLayout::push(&mut bits, id.as_raw() >> 18, 11);
                bits.extend([true, true]);
                FrameLayout::push(&mut bits, id.as_raw() & 0x3_FFFF, 18);
                bits.extend([frame.is_remote_frame(), false, false]);
            }
        }
        FrameLayout::push(&mut bits, frame.dlc() as u32, 4);
        for byte in frame.data() {
            FrameLayout::push(&mut bits, u32::from(*byte), 8);
        }
        let crc = FrameLayout::crc(&bits);
        FrameLayout::push(&mut bits, crc, FrameLayout::CRC);
        bits
    }

    /// What a sender puts on the bus for `frame`: the stuffed frame and the recessive tail.
    fn sent(frame: &CanFrame) -> Vec<bool> {
        let mut wire = Vec::new();
        let mut run = (false, 0u8);
        for bit in FrameLayout::unstuffed(frame) {
            wire.push(bit);
            run = if run.1 > 0 && run.0 == bit { (bit, run.1 + 1) } else { (bit, 1) };
            if run.1 == 5 {
                wire.push(!bit);
                run = (!bit, 1);
            }
        }
        wire.extend(std::iter::repeat_n(true, usize::from(FrameLayout::TAIL)));
        wire
    }

    /// The arbitration field of `frame`, as it lies on the bus: of two, the one that is lower wins.
    fn priority(frame: &CanFrame) -> Vec<bool> {
        let end = FrameLayout::arbitration_end(frame);
        FrameLayout::unstuffed(frame)[1..=end].to_vec()
    }

    /// The position of the last bit of the arbitration field: IDE of a standard frame, RTR of an extended one.
    fn arbitration_end(frame: &CanFrame) -> usize {
        if frame.is_extended() { 32 } else { FrameLayout::IDE }
    }

    /// The bits from the start of frame to the CRC, once enough of them say how many there are.
    fn length(bits: &[bool]) -> Option<usize> {
        let extended = *bits.get(FrameLayout::IDE)?;
        let header = if extended { FrameLayout::HEADERS.1 } else { FrameLayout::HEADERS.0 };
        if bits.len() < header {
            return None;
        }
        let remote = bits[if extended { 32 } else { 12 }];
        let code = FrameLayout::value(&bits[header - 4..header]);
        let data = if remote { 0 } else { code.min(8) as usize };
        Some(header + 8 * data + FrameLayout::CRC)
    }

    /// The number `bits` spell, the most significant first.
    fn value(bits: &[bool]) -> u32 {
        bits.iter().fold(0, |value, &bit| value << 1 | u32::from(bit))
    }

    /// The frame of the bits from the start of frame to the CRC; a data length code over 8 is 8 bytes.
    fn decode(bits: &[bool]) -> Option<CanFrame> {
        let extended = *bits.get(FrameLayout::IDE)?;
        let header = if extended { FrameLayout::HEADERS.1 } else { FrameLayout::HEADERS.0 };
        let base = FrameLayout::value(&bits[1..12]);
        let id = if extended {
            Id::Extended(ExtendedId::new(base << 18 | FrameLayout::value(&bits[14..32]))?)
        } else {
            Id::Standard(StandardId::new(u16::try_from(base).ok()?)?)
        };
        let remote = bits[if extended { 32 } else { 12 }];
        let code = FrameLayout::value(&bits[header - 4..header]).min(8) as usize;
        if remote {
            return CanFrame::new_remote(id, code);
        }
        let data: Vec<u8> = bits[header..header + 8 * code].chunks(8).map(|byte| FrameLayout::value(byte) as u8).collect();
        CanFrame::new(id, &data)
    }
}

/// The bits of the frame on the bus, without its stuffing.
#[derive(Debug, Default)]
struct Destuffer {
    /// The bits kept.
    bits: Vec<bool>,
    /// The last bit on the bus and how many of it in a row.
    run: (bool, u8),
}

impl Destuffer {
    /// Takes a bit of the bus: a sixth equal one is a stuff error.
    fn push(&mut self, bit: bool) -> Result<(), ErrorKind> {
        if self.run.1 == 5 {
            if bit == self.run.0 {
                return Err(ErrorKind::Stuff);
            }
            self.run = (bit, 1);
            return Ok(());
        }
        self.run = if self.run.1 > 0 && self.run.0 == bit { (bit, self.run.1 + 1) } else { (bit, 1) };
        self.bits.push(bit);
        Ok(())
    }

    /// Whether the CRC is in and no stuff bit is due after it.
    fn complete(&self) -> bool {
        self.run.1 < 5 && FrameLayout::length(&self.bits) == Some(self.bits.len())
    }
}

/// One frame on the bus.
#[derive(Debug)]
struct Passage {
    /// The instant of its start of frame.
    origin: Tick,
    /// The bit of the bus now, from 0.
    bit: u64,
    /// What this controller sends, while it is still the sender.
    sending: Option<Vec<bool>>,
    /// The frame as read.
    read: Destuffer,
    /// The place in the tail, once the CRC is in.
    tail: Option<u8>,
    /// Whether the CRC read is that of the bits read.
    sound: bool,
}

/// What the controller does with the bus.
#[derive(Debug)]
enum CanBusState {
    /// Free from `from`; a start of frame may come.
    Free {
        /// The first instant this controller may start one.
        from: Tick,
    },
    /// A frame passes.
    Frame(Box<Passage>),
    /// After a fault: the recessive bits seen, and the instant of the next one.
    Recovering {
        /// Consecutive recessive bits.
        recessive: u8,
        /// The sample of the next bit.
        sample: Tick,
    },
}

/// A controller: it sends one frame at a time, again until one is acknowledged, and receives all the others.
pub struct CanController {
    /// The line to the transceiver.
    tx: PadIndex,
    /// The line from it.
    rx: PadIndex,
    /// The interrupts.
    sources: (InterruptSource, InterruptSource),
    /// A bit.
    period: BusPeriod,
    /// Where in a bit it is sampled.
    sample: Tick,
    /// Whether TXD is still to be driven recessive.
    set_up: bool,
    /// The bus.
    bus: CanBusState,
    /// The frame waiting to be sent, or on the bus.
    pending: Option<CanFrame>,
    /// The fault of the last attempt to send it.
    send_fault: Option<ErrorKind>,
    /// Frames and faults received.
    received: VecDeque<Result<CanFrame, ErrorKind>>,
    /// The drives ahead.
    schedule: PadSchedule,
}

impl CanController {
    /// The controller `port` on the pads `tx`, recessive, and `rx`.
    pub fn new(port: PortId, tx: PadIndex, rx: PadIndex, config: &CanConfig, resolution: TickLength) -> CanController {
        let period = BusPeriod::of("the CAN controller", port.index(), config.bit_rate, resolution);
        let sample = (u128::from(period.whole().0) * u128::from(config.sample_point_percent) / 100) as u64;
        CanController {
            tx,
            rx,
            sources: (InterruptSource::Received(port), InterruptSource::Sent(port)),
            period,
            sample: Tick(sample.clamp(1, period.whole().0 - 1)),
            set_up: true,
            bus: CanBusState::Free { from: Tick::ZERO },
            pending: None,
            send_fault: None,
            received: VecDeque::new(),
            schedule: PadSchedule::default(),
        }
    }

    /// Whether `frame` can be given now: no frame waits, or the one that waits is not on the bus and has a lower priority.
    pub fn accepts(&self, frame: &CanFrame) -> bool {
        let on_bus = matches!(&self.bus, CanBusState::Frame(passage) if passage.sending.is_some());
        self.pending.as_ref().is_none_or(|pending| !on_bus && FrameLayout::priority(frame) < FrameLayout::priority(pending))
    }

    /// Sends `frame` once the bus is free. The frame it replaces, when one still waits with a lower priority, comes back.
    /// A frame that is not accepted (`accepts`) is a panic.
    pub fn start(&mut self, frame: CanFrame) -> Option<CanFrame> {
        assert!(self.accepts(&frame), "a CAN frame was given while one of no lower priority waits");
        self.send_fault = None;
        self.pending.replace(frame)
    }

    /// Whether no frame waits to be sent.
    pub fn is_done(&self) -> bool {
        self.pending.is_none()
    }

    /// The fault of the last attempt to send the frame that waits.
    pub fn send_fault(&self) -> Option<ErrorKind> {
        self.send_fault
    }

    /// Drops the frame that waits, and the fault of its last attempt with its place among what was received.
    pub fn withdraw(&mut self) {
        self.pending = None;
        if let Some(fault) = self.send_fault.take()
            && self.received.back() == Some(&Err(fault))
        {
            self.received.pop_back();
        }
    }

    /// Whether a frame or a fault waits to be taken.
    pub fn has_received(&self) -> bool {
        !self.received.is_empty()
    }

    /// Takes the oldest frame, or fault, received.
    pub fn take(&mut self) -> Option<Result<CanFrame, ErrorKind>> {
        self.received.pop_front()
    }

    /// The interrupt raised at each frame or fault received.
    pub fn source(&self) -> InterruptSource {
        self.sources.0
    }

    /// The interrupt raised when a frame is acknowledged.
    pub fn source_of_sent(&self) -> InterruptSource {
        self.sources.1
    }

    /// Keeps `fault` for the firmware, once while it stays the last thing kept: a sender alone on a bus faults at every
    /// attempt.
    fn report(&mut self, bus: &mut PeripheralBus<'_>, fault: ErrorKind) {
        if self.received.back() != Some(&Err(fault)) {
            self.received.push_back(Err(fault));
            bus.raise(self.sources.0);
        }
    }

    /// The instant the bit `bit` of a frame that started at `origin` begins.
    fn bit_start(&self, origin: Tick, bit: u64) -> Tick {
        origin.after(Tick(bit * self.period.whole().0))
    }

    /// Begins a frame at `now`: a start of frame of this controller's, or one seen on the bus. A frame that waits is sent
    /// with it.
    fn begin(&mut self, now: Tick) {
        let sending = self.pending.as_ref().map(FrameLayout::sent);
        if sending.is_some() {
            self.schedule.push(now, self.tx, DriveCode::Low);
        }
        self.bus = CanBusState::Frame(Box::new(Passage { origin: now, bit: 0, sending, read: Destuffer::default(), tail: None, sound: false }));
    }

    /// The fault a passage meets when it samples `bit`, and whether it carries on as a receiver.
    fn read_bit(&self, passage: &mut Passage, bit: bool) -> Result<(), ErrorKind> {
        if let Some(wire) = &passage.sending {
            let sent = wire.get(passage.bit as usize).copied().unwrap_or(true);
            let acknowledge = passage.tail == Some(FrameLayout::ACKNOWLEDGE);
            let lost = sent && !bit && passage.tail.is_none() && self.pending.as_ref().is_some_and(|frame| {
                (1..=FrameLayout::arbitration_end(frame)).contains(&passage.read.bits.len())
            });
            if lost {
                passage.sending = None;
            } else if acknowledge && bit {
                return Err(ErrorKind::Acknowledge);
            } else if sent != bit && !acknowledge {
                return Err(ErrorKind::Bit);
            }
        }
        match passage.tail {
            None => {
                passage.read.push(bit)?;
                if passage.read.complete() {
                    let (body, crc) = passage.read.bits.split_at(passage.read.bits.len() - FrameLayout::CRC);
                    passage.sound = FrameLayout::crc(body) == FrameLayout::value(crc);
                    passage.tail = Some(0);
                }
            }
            Some(place) => {
                if place != FrameLayout::ACKNOWLEDGE && !bit {
                    return Err(ErrorKind::Form);
                }
                passage.tail = Some(place + 1);
            }
        }
        Ok(())
    }

    /// The sample of the bit of a passage, now.
    fn sample_passage(&mut self, bus: &mut PeripheralBus<'_>, mut passage: Box<Passage>, bit: bool) {
        let crc_was_due = passage.tail.is_none();
        let next = self.bit_start(passage.origin, passage.bit + 1);
        let sender = passage.sending.is_some();
        if let Err(fault) = self.read_bit(&mut passage, bit) {
            self.schedule.push(next, self.tx, DriveCode::High);
            if sender {
                self.send_fault = Some(fault);
            }
            self.report(bus, fault);
            self.bus = CanBusState::Recovering { recessive: 0, sample: next.after(self.sample) };
            return;
        }
        if crc_was_due && passage.tail.is_some() && !passage.sound {
            self.report(bus, ErrorKind::Crc);
        }
        passage.bit += 1;
        if passage.tail == Some(FrameLayout::TAIL) {
            match (&passage.sending, passage.sound) {
                (Some(_), _) => {
                    self.pending = None;
                    bus.raise(self.sources.1);
                }
                (None, true) => {
                    if let Some(frame) = FrameLayout::decode(&passage.read.bits) {
                        self.received.push_back(Ok(frame));
                        bus.raise(self.sources.0);
                    }
                }
                (None, false) => {}
            }
            let from = next.after(Tick(FrameLayout::INTERMISSION * self.period.whole().0));
            self.bus = CanBusState::Free { from };
            return;
        }
        let code = match &passage.sending {
            Some(wire) => SpiShape::code(wire.get(passage.bit as usize).copied().unwrap_or(true)),
            None => SpiShape::code(!(passage.sound && passage.tail == Some(FrameLayout::ACKNOWLEDGE))),
        };
        self.schedule.push(next, self.tx, code);
        self.bus = CanBusState::Frame(passage);
    }

    /// Runs the bus at `bus.now()`.
    fn run(&mut self, bus: &mut PeripheralBus<'_>) {
        let now = bus.now();
        let level = bus.level(self.rx);
        match std::mem::replace(&mut self.bus, CanBusState::Free { from: Tick::ZERO }) {
            CanBusState::Free { from } => {
                if level == PadLevel::Low {
                    self.begin(now);
                } else if self.pending.is_some() && now >= from {
                    self.begin(now);
                } else {
                    self.bus = CanBusState::Free { from };
                }
            }
            CanBusState::Frame(passage) => {
                if now < self.bit_start(passage.origin, passage.bit).after(self.sample) {
                    self.bus = CanBusState::Frame(passage);
                    return;
                }
                match level {
                    PadLevel::Unknown => {
                        self.report(bus, ErrorKind::Other);
                        self.bus = CanBusState::Free { from: now };
                    }
                    level => self.sample_passage(bus, passage, level == PadLevel::High),
                }
            }
            CanBusState::Recovering { recessive, sample } => {
                if now < sample {
                    self.bus = CanBusState::Recovering { recessive, sample };
                    return;
                }
                let recessive = if level == PadLevel::Low { 0 } else { recessive + 1 };
                let next = sample.after(self.period.whole());
                self.bus = if recessive >= FrameLayout::RECOVERY {
                    CanBusState::Free { from: next.since(self.sample) }
                } else {
                    CanBusState::Recovering { recessive, sample: next }
                };
            }
        }
    }
}

impl Peripheral for CanController {
    /// Drives and samples the bus bit by bit.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if std::mem::take(&mut self.set_up) {
            bus.drive(self.tx, DriveCode::High, bus.now());
        }
        self.run(bus);
        self.schedule.commit(bus);
        let next = self.schedule.next();
        match &self.bus {
            CanBusState::Free { from } => {
                let start = (self.pending.is_some() && *from > bus.now()).then_some(*from);
                // A start of frame on the bus needs nothing of this controller until the sample of its bit. A frame that waits
                // is sent with it, at the edge itself.
                let latency = if self.pending.is_none() { self.sample } else { Tick::ZERO };
                Attention { at: start.into_iter().chain(next).min(), ..Attention::pads(PadMask::of(self.rx)).with_latency(latency) }
            }
            CanBusState::Frame(passage) => {
                let sample = self.bit_start(passage.origin, passage.bit).after(self.sample);
                Attention { at: next.into_iter().chain([sample]).min(), ..Attention::IDLE }
            }
            CanBusState::Recovering { sample, .. } => Attention { at: next.into_iter().chain([*sample]).min(), ..Attention::IDLE },
        }
    }
}
