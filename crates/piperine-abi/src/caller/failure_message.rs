//! What a caller reads of a failure message beside its text (ABI §8.1.4): the bytes in use, whether a device wrote it, and how it breaks the rule.
//! It lies outside `raw`, whose sources the ABI revision is held to: nothing here is part of the contract's layout.

use std::fmt;

use crate::raw::RawFailureMessage;

/// What a caller reads of the message a call left.
pub trait FailureMessageReading {
    /// The bytes of `text` in use; a length past the capacity gives the whole capacity.
    fn bytes(&self) -> &[u8];

    /// How the text breaks ABI §8.1.4; `None` when it does not. A length past the capacity is told alone: the bytes it cuts may end inside a character.
    fn defect(&self) -> Option<FailureMessageDefect>;

    /// Whether a device left anything in the message of a call that began with [`RawFailureMessage::EMPTY`]'s code and length (ABI §8.1.4).
    fn is_written(&self) -> bool;
}

impl FailureMessageReading for RawFailureMessage {
    fn bytes(&self) -> &[u8] {
        &self.text[..(self.length as usize).min(Self::TEXT_CAPACITY)]
    }

    fn defect(&self) -> Option<FailureMessageDefect> {
        if self.length as usize > Self::TEXT_CAPACITY {
            return Some(FailureMessageDefect::Cut { length: self.length });
        }
        std::str::from_utf8(self.bytes()).err().map(|error| FailureMessageDefect::NotUtf8 { valid: error.valid_up_to() })
    }

    fn is_written(&self) -> bool {
        self.code != 0 || self.length != 0
    }
}

/// How the text of a failure message breaks ABI §8.1.4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureMessageDefect {
    /// `length` is past the capacity of `text`, so a reader has the first bytes alone.
    Cut {
        /// The length the device wrote.
        length: u32,
    },
    /// The bytes in use are not UTF-8.
    NotUtf8 {
        /// How many of them, from the first, are.
        valid: usize,
    },
}

impl fmt::Display for FailureMessageDefect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FailureMessageDefect::Cut { length } => {
                write!(f, "the message was cut: its `length` is {length}, over the {} bytes of `text`", RawFailureMessage::TEXT_CAPACITY)
            }
            FailureMessageDefect::NotUtf8 { valid } => write!(f, "the message is not UTF-8 from byte {valid} on"),
        }
    }
}
