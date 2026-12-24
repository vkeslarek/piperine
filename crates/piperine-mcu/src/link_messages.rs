//! The link as bytes, for a firmware in a process of its own: what the device sends (`Resume`, a stop) and what the
//! firmware answers (`Yield`, a panic) in a fixed little-endian layout, with a length and a revision before each.

use std::fmt;
use std::io::{Read, Write};

use crate::link::{Resume, Yield};
use crate::tick::Tick;

/// One message of the link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkMessage {
    /// To the firmware: run until the next yield.
    Resume(Resume),
    /// To the firmware: unwind and end.
    Stop,
    /// From the firmware: it waits.
    Yield(Yield),
    /// From the firmware: it panicked, and its thread has ended.
    Panicked {
        /// The panic's message.
        message: String,
        /// The firmware time of the panic.
        at: Tick,
    },
}

/// Why a message was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageError {
    /// The other end closed, or the system refused.
    Closed(String),
    /// The other end was built with another layout.
    Revision {
        /// The revision read.
        found: u32,
    },
    /// The bytes are no message: too short, too long, or a code that means nothing.
    Malformed(String),
}

impl fmt::Display for MessageError {
    /// Says what was read.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MessageError::Closed(reason) => write!(formatter, "the firmware's process closed its link: {reason}"),
            MessageError::Revision { found } => write!(formatter, "the firmware's process speaks revision {found} of the link, not {}", LinkMessage::REVISION),
            MessageError::Malformed(reason) => write!(formatter, "the firmware's process sent bytes that are no message: {reason}"),
        }
    }
}

impl std::error::Error for MessageError {}

impl LinkMessage {
    /// The revision of the layout: a change of `Resume` or `Yield` raises it.
    pub const REVISION: u32 = 1;

    /// Writes the message to `stream`.
    pub fn send(&self, _stream: &mut impl Write) -> Result<(), MessageError> {
        panic!("not built yet (mcu-toolkit T18): a message of the isolated link")
    }

    /// Reads the next message from `stream`.
    pub fn receive(_stream: &mut impl Read) -> Result<LinkMessage, MessageError> {
        panic!("not built yet (mcu-toolkit T18): a message of the isolated link")
    }
}
