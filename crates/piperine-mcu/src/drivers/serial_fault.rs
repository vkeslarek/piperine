//! The error of a serial port in `embedded-io` 0.7 and 0.6. Their kind has no name for a fault of the line, so it is `Other`
//! for each, and the error itself names the fault.

use std::fmt;

use piperine_embedded::{hal_nb::serial, io, io_06};

/// What a read or a flush of a serial port met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerialFault {
    /// The fault of the frame in the place of the byte.
    Line(serial::ErrorKind),
    /// The run ended before the awaited work.
    RunEnded,
}

impl fmt::Display for SerialFault {
    /// The fault by the name `embedded-hal-nb` gives it, and what it is.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SerialFault::Line(fault) => write!(formatter, "{fault:?} on the serial line: {fault}"),
            SerialFault::RunEnded => write!(formatter, "the run ended before the serial port was done"),
        }
    }
}

impl std::error::Error for SerialFault {}

impl io::Error for SerialFault {
    /// `Other`: no other kind of `embedded-io` is a fault of a line.
    fn kind(&self) -> io::ErrorKind {
        io::ErrorKind::Other
    }
}

impl io_06::Error for SerialFault {
    /// `Other`, as in 0.7.
    fn kind(&self) -> io_06::ErrorKind {
        io_06::ErrorKind::Other
    }
}

#[cfg(test)]
mod tests {
    use super::SerialFault;
    use piperine_embedded::{hal_nb::serial, io, io_06};

    #[test]
    fn a_fault_of_the_line_is_other_and_says_its_name() {
        for (kind, name) in [(serial::ErrorKind::FrameFormat, "FrameFormat"), (serial::ErrorKind::Parity, "Parity"), (serial::ErrorKind::Overrun, "Overrun")] {
            let fault = SerialFault::Line(kind);
            assert_eq!(io::Error::kind(&fault), io::ErrorKind::Other);
            assert_eq!(io_06::Error::kind(&fault), io_06::ErrorKind::Other);
            assert_eq!(format!("{fault:?}"), format!("Line({name})"));
            assert!(fault.to_string().starts_with(&format!("{name} on the serial line: ")), "{fault}");
        }
    }
}
