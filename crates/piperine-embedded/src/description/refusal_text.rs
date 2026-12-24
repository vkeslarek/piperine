//! The text of a refusal while a constant is evaluated, where a message cannot be formatted: `pin 34 cannot be an output`.

/// A text of at most 64 bytes, built in a constant.
#[derive(Clone, Copy)]
pub(super) struct RefusalText {
    /// The bytes; those from `length` on are not text.
    bytes: [u8; 64],
    /// How many are text.
    length: usize,
}

impl RefusalText {
    /// `pin <pin> cannot be <function>`.
    pub(super) const fn pin_cannot(pin: u8, function: &str) -> RefusalText {
        RefusalText::empty().with("pin ").with_number(pin).with(" cannot be ").with(function)
    }

    /// `the chip has no <thing> <index>`.
    pub(super) const fn no_such(thing: &str, index: u8) -> RefusalText {
        RefusalText::empty().with("the chip has no ").with(thing).with(" ").with_number(index)
    }

    /// The text.
    pub(super) const fn as_str(&self) -> &str {
        match core::str::from_utf8(self.bytes.split_at(self.length).0) {
            Ok(text) => text,
            Err(_) => "the chip cannot do this",
        }
    }

    /// No text.
    const fn empty() -> RefusalText {
        RefusalText { bytes: [0; 64], length: 0 }
    }

    /// This text followed by `text`, cut at 64 bytes.
    const fn with(mut self, text: &str) -> RefusalText {
        let added = text.as_bytes();
        let mut at = 0;
        while at < added.len() && self.length < self.bytes.len() {
            self.bytes[self.length] = added[at];
            self.length += 1;
            at += 1;
        }
        self
    }

    /// This text followed by `number` in decimal.
    const fn with_number(self, number: u8) -> RefusalText {
        let text = if number >= 100 { self.with_digit(number / 100) } else { self };
        let text = if number >= 10 { text.with_digit(number / 10 % 10) } else { text };
        text.with_digit(number % 10)
    }

    /// This text followed by the digit `digit`.
    const fn with_digit(mut self, digit: u8) -> RefusalText {
        if self.length < self.bytes.len() {
            self.bytes[self.length] = b'0' + digit;
            self.length += 1;
        }
        self
    }
}
