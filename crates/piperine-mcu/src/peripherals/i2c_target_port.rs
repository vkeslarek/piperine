//! The target side of I2C in Rust: a simulated chip that is a sensor.
//!
//! It watches both lines and follows the controller's edges. It samples SDA when SCL rises and changes SDA when SCL falls.
//! When a byte is to be read and it has none, it holds SCL low until the firmware replies, then sets SDA and lets SCL go
//! half a low time later (the low time of the clock it last saw).

use std::collections::VecDeque;

use piperine_embedded::bus::I2cPins;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::description::{BusId, PinFunction};
use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::DriverHandle;
use crate::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use crate::peripherals::i2c_controller::PadSchedule;
use crate::simulated::{Claim, Simulated};
use crate::tick::Tick;

/// What a controller asked of the target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetRequest {
    /// It wrote these bytes and ended the transaction, or turned it round.
    Written(Vec<u8>),
    /// It wants to read: the target holds the clock until `I2cTargetPort::reply`.
    Read,
}

/// Where the target is in a transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetPhase {
    /// Not addressed: only a start matters.
    Idle,
    /// Taking the address byte.
    Address,
    /// Taking a byte the controller writes.
    Receive,
    /// Holding its acknowledge; then it reads or writes.
    Acknowledging {
        /// Whether the controller reads.
        read: bool,
    },
    /// Holding the clock low until the firmware replies.
    AwaitReply,
    /// Sending a byte, this many of its bits already on the line.
    Send(u8),
    /// Waiting for the controller's acknowledge of the byte sent; `true` once it gave it.
    AwaitAcknowledge(bool),
}

/// The levels last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lines {
    /// SDA.
    sda: bool,
    /// SCL.
    scl: bool,
}

/// A target at one address.
pub struct I2cTargetPort {
    /// The data pad.
    sda: PadIndex,
    /// The clock pad.
    scl: PadIndex,
    /// The interrupt of the bus.
    source: InterruptSource,
    /// The seven-bit address.
    address: u8,
    /// The lines at the last run; `None` before the first.
    lines: Option<Lines>,
    /// Where it is.
    phase: TargetPhase,
    /// The bits of the byte taken, and how many.
    shift: (u8, u8),
    /// The bytes written to it in this transaction.
    written: Vec<u8>,
    /// The bytes not yet sent.
    reply: VecDeque<u8>,
    /// The byte being sent.
    sending: u8,
    /// What the firmware has not taken.
    requests: VecDeque<TargetRequest>,
    /// The instant SCL last fell, and how long it stayed low.
    low: (Tick, Tick),
    /// The drives ahead.
    schedule: PadSchedule,
}

impl I2cTargetPort {
    /// Takes, of `chip`, the bus and the two open-drain pins of `pins` as the target of the seven-bit `address`.
    pub(crate) fn taken(chip: &mut Simulated, pins: I2cPins, address: u8) -> Result<DriverHandle<I2cTargetPort>, ConfigError> {
        chip.claim(Claim::Bus(pins.bus), "an I2C target")?;
        chip.claim(Claim::Pin(pins.sda, PinFunction::OpenDrain), "the data line of an I2C target")?;
        chip.claim(Claim::Pin(pins.scl, PinFunction::OpenDrain), "the clock line of an I2C target")?;
        let target = I2cTargetPort::new(pins.bus, PadIndex::of(pins.sda), PadIndex::of(pins.scl), address);
        let peripheral = chip.clock().attach(target);
        let handle = DriverHandle::new(chip.clock(), peripheral);
        handle.change(|_| ());
        Ok(handle)
    }

    /// The target of `address` on the pads `sda` and `scl`.
    pub fn new(bus: BusId, sda: PadIndex, scl: PadIndex, address: u8) -> I2cTargetPort {
        assert!(address <= 0x7F, "an I2C address of seven bits is at most 0x7F, not {address:#X}");
        I2cTargetPort {
            sda,
            scl,
            source: InterruptSource::Bus(bus),
            address,
            lines: None,
            phase: TargetPhase::Idle,
            shift: (0, 0),
            written: Vec::new(),
            reply: VecDeque::new(),
            sending: 0,
            requests: VecDeque::new(),
            low: (Tick::ZERO, Tick(1)),
            schedule: PadSchedule::default(),
        }
    }

    /// Gives the bytes of a read, and lets the clock go. It is a panic when no read waits, and when `bytes` is empty.
    pub fn reply(&mut self, bytes: Vec<u8>) {
        assert!(self.phase == TargetPhase::AwaitReply, "an I2C target replied with no read waiting");
        assert!(!bytes.is_empty(), "the reply of an I2C target to a read is empty");
        self.reply = bytes.into();
    }

    /// Whether a request waits.
    pub fn is_done(&self) -> bool {
        !self.requests.is_empty()
    }

    /// Takes the oldest request.
    pub fn take(&mut self) -> Option<TargetRequest> {
        self.requests.pop_front()
    }

    /// The interrupt raised at each request.
    pub fn source(&self) -> InterruptSource {
        self.source
    }

    /// Keeps `request` for the firmware and raises the interrupt.
    fn ask(&mut self, bus: &mut PeripheralBus<'_>, request: TargetRequest) {
        self.requests.push_back(request);
        bus.raise(self.source);
    }

    /// Ends the transaction under way, at a start or a stop: what was written is a request.
    fn close(&mut self, bus: &mut PeripheralBus<'_>) {
        if !self.written.is_empty() {
            let written = std::mem::take(&mut self.written);
            self.ask(bus, TargetRequest::Written(written));
        }
        self.reply.clear();
        self.shift = (0, 0);
    }

    /// The first bit of the next byte of the reply goes on SDA now.
    fn send_byte(&mut self, bus: &mut PeripheralBus<'_>, byte: u8) {
        self.sending = byte;
        self.send_bit(bus, 0);
        self.phase = TargetPhase::Send(1);
    }

    /// Puts bit `index` of the byte being sent, the most significant first, on SDA now.
    fn send_bit(&self, bus: &mut PeripheralBus<'_>, index: u8) {
        let code = if self.sending >> (7 - index) & 1 == 1 { DriveCode::Released } else { DriveCode::Low };
        bus.drive(self.sda, code, bus.now());
    }

    /// The next byte of the reply, or the clock held until the firmware has one.
    fn next_byte(&mut self, bus: &mut PeripheralBus<'_>) {
        match self.reply.pop_front() {
            Some(byte) => self.send_byte(bus, byte),
            None => {
                self.phase = TargetPhase::AwaitReply;
                bus.drive(self.scl, DriveCode::Low, bus.now());
                self.ask(bus, TargetRequest::Read);
            }
        }
    }

    /// SCL rose: a bit is on SDA.
    fn rose(&mut self, sda: bool) {
        match self.phase {
            TargetPhase::Address | TargetPhase::Receive if self.shift.1 < 8 => {
                self.shift = (self.shift.0 << 1 | u8::from(sda), self.shift.1 + 1);
            }
            TargetPhase::AwaitAcknowledge(_) => self.phase = TargetPhase::AwaitAcknowledge(!sda),
            _ => {}
        }
    }

    /// SCL fell: what this target puts on SDA for the next clock.
    fn fell(&mut self, bus: &mut PeripheralBus<'_>) {
        match self.phase {
            TargetPhase::Address if self.shift.1 == 8 => {
                if self.shift.0 >> 1 == self.address {
                    bus.drive(self.sda, DriveCode::Low, bus.now());
                    self.phase = TargetPhase::Acknowledging { read: self.shift.0 & 1 == 1 };
                } else {
                    self.phase = TargetPhase::Idle;
                }
            }
            TargetPhase::Receive if self.shift.1 == 8 => {
                self.written.push(self.shift.0);
                bus.drive(self.sda, DriveCode::Low, bus.now());
                self.phase = TargetPhase::Acknowledging { read: false };
            }
            TargetPhase::Acknowledging { read } => {
                bus.drive(self.sda, DriveCode::Released, bus.now());
                self.shift = (0, 0);
                if read {
                    self.next_byte(bus);
                } else {
                    self.phase = TargetPhase::Receive;
                }
            }
            TargetPhase::Send(sent) if sent < 8 => {
                self.send_bit(bus, sent);
                self.phase = TargetPhase::Send(sent + 1);
            }
            TargetPhase::Send(_) => {
                bus.drive(self.sda, DriveCode::Released, bus.now());
                self.phase = TargetPhase::AwaitAcknowledge(false);
            }
            TargetPhase::AwaitAcknowledge(true) => self.next_byte(bus),
            TargetPhase::AwaitAcknowledge(false) => self.phase = TargetPhase::Idle,
            TargetPhase::Idle | TargetPhase::Address | TargetPhase::Receive | TargetPhase::AwaitReply => {}
        }
    }

    /// Follows the change of the lines from `last` to `lines`.
    fn follow(&mut self, bus: &mut PeripheralBus<'_>, last: Lines, lines: Lines) {
        if last.scl && lines.scl && last.sda != lines.sda {
            // SDA moving while SCL is high: a start when it falls, a stop when it rises.
            self.close(bus);
            bus.drive(self.sda, DriveCode::Released, bus.now());
            self.phase = if lines.sda { TargetPhase::Idle } else { TargetPhase::Address };
        } else if lines.scl && !last.scl {
            self.low.1 = bus.now().since(self.low.0).max(Tick(1));
            self.rose(lines.sda);
        } else if last.scl && !lines.scl {
            self.low.0 = bus.now();
            self.fell(bus);
        }
    }
}

impl Peripheral for I2cTargetPort {
    /// Follows the lines, acknowledges its address and gives or takes the bits.
    /// Latency 0: what it drives next follows the very edge.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let level = |pad: PadIndex, last: bool| match bus.level(pad) {
            PadLevel::High => true,
            PadLevel::Low => false,
            PadLevel::Unknown => last,
        };
        let last = self.lines;
        let held = last.unwrap_or(Lines { sda: true, scl: true });
        let lines = Lines { sda: level(self.sda, held.sda), scl: level(self.scl, held.scl) };
        self.lines = Some(lines);
        if let Some(last) = last {
            self.follow(bus, last, lines);
        }
        if self.phase == TargetPhase::AwaitReply
            && let Some(byte) = self.reply.pop_front()
        {
            self.send_byte(bus, byte);
            self.schedule.push(bus.now().after(Tick((self.low.1.0 / 2).max(1))), self.scl, DriveCode::Released);
        }
        self.schedule.commit(bus);
        Attention { at: self.schedule.next(), pads: PadMask::of(self.sda).union(PadMask::of(self.scl)), ..Attention::IDLE }
    }
}
