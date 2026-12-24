//! The link as bytes, for a firmware in a process of its own: what the device sends (how to start, `Resume`, a stop) and what
//! the firmware's process answers (`Yield`, a panic, a hang) in a fixed little-endian layout.
//!
//! A message is the length of its body (`u32`), the revision of the layout (`u32`) and the body: a byte that says which
//! message it is, then its fields in the order they are declared. An enum is a byte, a text or a list its length (`u32`) and
//! its elements, an `Option` a byte 0 or 1 and its value. A body with a byte too few or too many is no message.

use std::fmt;
use std::io::{self, ErrorKind, Read, Write};

use piperine_embedded::description::PinId;

use crate::device::CoreSettings;
use crate::link::{Cause, Commit, PAD_COUNT, RecordStream, Resume, Site, SiteBytes, Wake, Yield};
use crate::peripheral::{PadIndex, PadMask};
use crate::tick::{Tick, TimingParams};

/// One message of the link.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkMessage {
    /// To the firmware's process, once and first: what the core was created with.
    Start {
        /// The core's params.
        settings: CoreSettings,
        /// The seconds of a tick.
        resolution: f64,
    },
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
    /// From the firmware's process: the firmware answered nothing within the watchdog.
    Hung {
        /// The last firmware time.
        at: Tick,
        /// The interrupt whose handler was running, as the text of its source.
        interrupt: Option<String>,
    },
}

/// Why a message was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageError {
    /// The other end closed, or the system refused.
    Closed(String),
    /// Nothing came within the time the stream waits.
    Late,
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
            MessageError::Late => write!(formatter, "the firmware's process sent nothing in time"),
            MessageError::Revision { found } => write!(formatter, "the firmware's process speaks revision {found} of the link, not {}", LinkMessage::REVISION),
            MessageError::Malformed(reason) => write!(formatter, "the firmware's process sent bytes that are no message: {reason}"),
        }
    }
}

impl std::error::Error for MessageError {}

impl MessageError {
    /// The error of a stream that refused a read or a write.
    fn of_stream(error: &io::Error) -> MessageError {
        match error.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => MessageError::Late,
            ErrorKind::UnexpectedEof => MessageError::Closed("it ended before a message".to_string()),
            _ => MessageError::Closed(error.to_string()),
        }
    }
}

impl LinkMessage {
    /// The revision of the layout: a change of `Resume` or `Yield` raises it.
    pub const REVISION: u32 = 1;

    /// The bytes before a body: its length and the revision.
    const HEADER_BYTES: usize = 8;

    /// Writes the message to `stream`.
    pub fn send(&self, stream: &mut impl Write) -> Result<(), MessageError> {
        let mut writer = MessageWriter(Vec::new());
        writer.message(self);
        let length = u32::try_from(writer.0.len()).map_err(|_| MessageError::Malformed(format!("a message of {} bytes", writer.0.len())))?;
        let mut bytes = Vec::with_capacity(LinkMessage::HEADER_BYTES + writer.0.len());
        bytes.extend(length.to_le_bytes());
        bytes.extend(LinkMessage::REVISION.to_le_bytes());
        bytes.append(&mut writer.0);
        stream.write_all(&bytes).and_then(|()| stream.flush()).map_err(|error| MessageError::of_stream(&error))
    }

    /// Reads the next message from `stream`.
    pub fn receive(stream: &mut impl Read) -> Result<LinkMessage, MessageError> {
        let mut header = [0; LinkMessage::HEADER_BYTES];
        stream.read_exact(&mut header).map_err(|error| MessageError::of_stream(&error))?;
        let mut header = MessageReader(&header);
        let (length, found) = (header.word()?, header.word()?);
        if found != LinkMessage::REVISION {
            return Err(MessageError::Revision { found });
        }
        let mut body = Vec::new();
        let read = stream.take(u64::from(length)).read_to_end(&mut body).map_err(|error| MessageError::of_stream(&error))?;
        if read != length as usize {
            return Err(MessageError::Closed(format!("it ended after {read} of the {length} bytes of a message")));
        }
        let mut reader = MessageReader(&body);
        let message = reader.message()?;
        match reader.0.len() {
            0 => Ok(message),
            left => Err(MessageError::Malformed(format!("{left} bytes after the end of the message"))),
        }
    }
}

/// The sites, each at its code.
const SITES: [Site; 10] = [
    Site::Drive,
    Site::Pull,
    Site::Sense,
    Site::Watch,
    Site::AdcSample,
    Site::AdcConvert,
    Site::DacCode,
    Site::Record(RecordStream::Serial),
    Site::Record(RecordStream::Limits),
    Site::Record(RecordStream::Reset),
];

/// The body of a message being written.
struct MessageWriter(Vec<u8>);

impl MessageWriter {
    /// A message: its code and its fields.
    fn message(&mut self, message: &LinkMessage) {
        match message {
            LinkMessage::Start { settings, resolution } => {
                self.byte(0);
                self.settings(settings);
                self.real(*resolution);
            }
            LinkMessage::Resume(resume) => {
                self.byte(1);
                self.resume(resume);
            }
            LinkMessage::Stop => self.byte(2),
            LinkMessage::Yield(answer) => {
                self.byte(3);
                self.answer(answer);
            }
            LinkMessage::Panicked { message, at } => {
                self.byte(4);
                self.text(message);
                self.tick(*at);
            }
            LinkMessage::Hung { at, interrupt } => {
                self.byte(5);
                self.tick(*at);
                self.flag(interrupt.is_some());
                if let Some(interrupt) = interrupt {
                    self.text(interrupt);
                }
            }
        }
    }

    /// The params of a core.
    fn settings(&mut self, settings: &CoreSettings) {
        self.real(settings.timing.lookahead);
        self.real(settings.timing.watchdog);
        self.flag(settings.isolated);
        self.flag(settings.enforce_limits);
    }

    /// A resume.
    fn resume(&mut self, resume: &Resume) {
        self.tick(resume.now);
        let Cause { start, wake, edge, converted, supply } = resume.cause;
        for flag in [start, wake, edge, converted, supply] {
            self.flag(flag);
        }
        self.0.extend(resume.levels);
        for word in resume.edges.iter().chain(&resume.done).chain(&resume.codes) {
            self.word(*word);
        }
        self.tick(resume.horizon);
    }

    /// A yield.
    fn answer(&mut self, answer: &Yield) {
        self.length(answer.commits.len());
        for commit in &answer.commits {
            self.byte(MessageWriter::site_code(commit.site));
            self.0.extend(commit.element.to_le_bytes());
            match &commit.bytes {
                SiteBytes::Byte(byte) => self.0.extend([0, *byte]),
                SiteBytes::Word(word) => {
                    self.byte(1);
                    self.word(*word);
                }
                SiteBytes::Record(record) => {
                    self.byte(2);
                    self.length(record.len());
                    self.0.extend(record);
                }
            }
            self.tick(commit.at);
        }
        self.flag(answer.wake.at.is_some());
        if let Some(at) = answer.wake.at {
            self.tick(at);
        }
        let pads = answer.wake.pads.pads().fold(0_u64, |bits, pad| bits | 1 << pad.index());
        self.0.extend(pads.to_le_bytes());
        self.flag(answer.wake.conversions);
    }

    /// The place of `site` in `SITES`.
    fn site_code(site: Site) -> u8 {
        match site {
            Site::Drive => 0,
            Site::Pull => 1,
            Site::Sense => 2,
            Site::Watch => 3,
            Site::AdcSample => 4,
            Site::AdcConvert => 5,
            Site::DacCode => 6,
            Site::Record(RecordStream::Serial) => 7,
            Site::Record(RecordStream::Limits) => 8,
            Site::Record(RecordStream::Reset) => 9,
        }
    }

    /// One byte.
    fn byte(&mut self, byte: u8) {
        self.0.push(byte);
    }

    /// A flag.
    fn flag(&mut self, flag: bool) {
        self.byte(u8::from(flag));
    }

    /// A word.
    fn word(&mut self, word: u32) {
        self.0.extend(word.to_le_bytes());
    }

    /// The length of a list. One past a word is past the length of a message too, which `LinkMessage::send` refuses.
    fn length(&mut self, length: usize) {
        self.word(length as u32);
    }

    /// An instant.
    fn tick(&mut self, tick: Tick) {
        self.0.extend(tick.0.to_le_bytes());
    }

    /// A real number, to the last bit.
    fn real(&mut self, real: f64) {
        self.0.extend(real.to_le_bytes());
    }

    /// A text.
    fn text(&mut self, text: &str) {
        self.length(text.len());
        self.0.extend(text.as_bytes());
    }
}

/// What is left to read of the body of a message.
struct MessageReader<'b>(&'b [u8]);

impl<'b> MessageReader<'b> {
    /// A message: its code and its fields.
    fn message(&mut self) -> Result<LinkMessage, MessageError> {
        match self.byte()? {
            0 => Ok(LinkMessage::Start { settings: self.settings()?, resolution: self.real()? }),
            1 => Ok(LinkMessage::Resume(self.resume()?)),
            2 => Ok(LinkMessage::Stop),
            3 => Ok(LinkMessage::Yield(self.answer()?)),
            4 => Ok(LinkMessage::Panicked { message: self.text()?, at: self.tick()? }),
            5 => {
                let at = self.tick()?;
                let interrupt = if self.flag()? { Some(self.text()?) } else { None };
                Ok(LinkMessage::Hung { at, interrupt })
            }
            code => Err(MessageReader::unknown("message", code)),
        }
    }

    /// The params of a core.
    fn settings(&mut self) -> Result<CoreSettings, MessageError> {
        let timing = TimingParams { lookahead: self.real()?, watchdog: self.real()? };
        Ok(CoreSettings { timing, isolated: self.flag()?, enforce_limits: self.flag()? })
    }

    /// A resume. The fields of a struct expression are read in the order they are written.
    fn resume(&mut self) -> Result<Resume, MessageError> {
        Ok(Resume {
            now: self.tick()?,
            cause: Cause { start: self.flag()?, wake: self.flag()?, edge: self.flag()?, converted: self.flag()?, supply: self.flag()? },
            levels: self.array()?,
            edges: self.words()?,
            done: self.words()?,
            codes: self.words()?,
            horizon: self.tick()?,
        })
    }

    /// A yield.
    fn answer(&mut self) -> Result<Yield, MessageError> {
        let count = self.word()?;
        let mut commits = Vec::new();
        for _ in 0..count {
            commits.push(self.commit()?);
        }
        let at = if self.flag()? { Some(self.tick()?) } else { None };
        Ok(Yield { commits, wake: Wake { at, pads: self.pads()?, conversions: self.flag()? } })
    }

    /// A set of pads: a bit of eight bytes for each, pad 0 the lowest.
    fn pads(&mut self) -> Result<PadMask, MessageError> {
        let bits = u64::from_le_bytes(self.array()?);
        let held = (0..PAD_COUNT as u8).filter(|pad| bits >> pad & 1 == 1);
        Ok(held.map(|pad| PadMask::of(PadIndex::of(PinId(pad)))).fold(PadMask::NONE, PadMask::union))
    }

    /// A commit.
    fn commit(&mut self) -> Result<Commit, MessageError> {
        let code = self.byte()?;
        let site = SITES.get(usize::from(code)).copied().ok_or_else(|| MessageReader::unknown("site", code))?;
        let element = u16::from_le_bytes(self.array()?);
        let bytes = match self.byte()? {
            0 => SiteBytes::Byte(self.byte()?),
            1 => SiteBytes::Word(self.word()?),
            2 => SiteBytes::Record(self.list()?.to_vec()),
            code => return Err(MessageReader::unknown("kind of value", code)),
        };
        Ok(Commit { site, element, bytes, at: self.tick()? })
    }

    /// The error of a code that stands for no `what`.
    fn unknown(what: &str, code: u8) -> MessageError {
        MessageError::Malformed(format!("{code} is no {what}"))
    }

    /// The next `count` bytes.
    fn bytes(&mut self, count: usize) -> Result<&'b [u8], MessageError> {
        let left = self.0.len();
        let (taken, rest) = self.0.split_at_checked(count).ok_or_else(|| MessageError::Malformed(format!("{count} bytes wanted and {left} left")))?;
        self.0 = rest;
        Ok(taken)
    }

    /// The next `N` bytes.
    fn array<const N: usize>(&mut self) -> Result<[u8; N], MessageError> {
        let mut array = [0; N];
        array.copy_from_slice(self.bytes(N)?);
        Ok(array)
    }

    /// The next `N` words.
    fn words<const N: usize>(&mut self) -> Result<[u32; N], MessageError> {
        let mut words = [0; N];
        for word in &mut words {
            *word = self.word()?;
        }
        Ok(words)
    }

    /// One byte.
    fn byte(&mut self) -> Result<u8, MessageError> {
        self.array::<1>().map(|[byte]| byte)
    }

    /// A flag: 0 or 1.
    fn flag(&mut self) -> Result<bool, MessageError> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            code => Err(MessageReader::unknown("flag", code)),
        }
    }

    /// A word.
    fn word(&mut self) -> Result<u32, MessageError> {
        self.array().map(u32::from_le_bytes)
    }

    /// An instant.
    fn tick(&mut self) -> Result<Tick, MessageError> {
        self.array().map(|bytes| Tick(u64::from_le_bytes(bytes)))
    }

    /// A real number, to the last bit.
    fn real(&mut self) -> Result<f64, MessageError> {
        self.array().map(f64::from_le_bytes)
    }

    /// The bytes of a list, after its length.
    fn list(&mut self) -> Result<&'b [u8], MessageError> {
        let length = self.word()? as usize;
        self.bytes(length)
    }

    /// A text.
    fn text(&mut self) -> Result<String, MessageError> {
        String::from_utf8(self.list()?.to_vec()).map_err(|error| MessageError::Malformed(format!("a text that is not UTF-8: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use super::{LinkMessage, MessageError, SITES};
    use crate::device::CoreSettings;
    use crate::link::{ADC_CHANNELS, Cause, Commit, PAD_COUNT, Resume, SiteBytes, Wake, Yield};
    use crate::peripheral::{PadIndex, PadMask};
    use crate::tick::{Tick, TimingParams};
    use piperine_embedded::description::PinId;

    /// The messages of the tests, every field with a value whose bytes differ and that no other field has.
    struct Sample;

    impl Sample {
        /// A resume whose cause is `cause`.
        fn resume(cause: Cause) -> Resume {
            Resume {
                now: Tick(0x0102_0304_0506_0708),
                cause,
                levels: std::array::from_fn::<u8, PAD_COUNT, _>(|pad| pad as u8 + 3),
                edges: std::array::from_fn::<u32, PAD_COUNT, _>(|pad| 0x1122_3300 + pad as u32),
                done: std::array::from_fn::<u32, ADC_CHANNELS, _>(|channel| 0x4455_6600 + channel as u32),
                codes: std::array::from_fn::<u32, ADC_CHANNELS, _>(|channel| 0x7788_9900 + channel as u32),
                horizon: Tick(0x1112_1314_1516_1718),
            }
        }

        /// A yield with a commit of every site and of every kind of value.
        fn answer() -> Yield {
            let values = [SiteBytes::Byte(0xa7), SiteBytes::Word(0x2122_2324), SiteBytes::Record(vec![9, 0, 8, 255])];
            let commits = SITES.iter().enumerate().map(|(place, site)| Commit {
                site: *site,
                element: 0x3100 + place as u16,
                bytes: values[place % values.len()].clone(),
                at: Tick(0x4142_4344_4546_4700 + place as u64),
            });
            let pads = [1, 8, 63].map(|pin| PadMask::of(PadIndex::of(PinId(pin)))).into_iter().fold(PadMask::NONE, PadMask::union);
            Yield { commits: commits.collect(), wake: Wake { at: Some(Tick(0x5152_5354_5556_5758)), pads, conversions: true } }
        }

        /// Every message.
        fn all() -> Vec<LinkMessage> {
            let settings = CoreSettings { timing: TimingParams { lookahead: 1.25e-3, watchdog: 0.1 }, isolated: true, enforce_limits: false };
            let causes = [
                Cause { start: true, ..Cause::default() },
                Cause { wake: true, ..Cause::default() },
                Cause { edge: true, ..Cause::default() },
                Cause { converted: true, ..Cause::default() },
                Cause { supply: true, ..Cause::default() },
            ];
            let mut messages = vec![
                LinkMessage::Start { settings, resolution: 1.1e-15 },
                LinkMessage::Start { settings: CoreSettings { isolated: false, enforce_limits: true, ..settings }, resolution: 1e-9 },
                LinkMessage::Stop,
                LinkMessage::Yield(Sample::answer()),
                LinkMessage::Yield(Yield { commits: Vec::new(), wake: Wake::default() }),
                LinkMessage::Panicked { message: "o pino é de outro".to_string(), at: Tick(0x7172_7374_7576_7778) },
                LinkMessage::Hung { at: Tick(0x0807_0605_0403_0201), interrupt: Some("Alarm".to_string()) },
                LinkMessage::Hung { at: Tick(3), interrupt: None },
            ];
            messages.extend(causes.map(|cause| LinkMessage::Resume(Sample::resume(cause))));
            messages
        }

        /// The bytes of `message`.
        fn bytes(message: &LinkMessage) -> Vec<u8> {
            let mut bytes = Vec::new();
            message.send(&mut bytes).expect("a buffer takes every byte");
            bytes
        }
    }

    #[test]
    fn every_message_goes_there_and_back() {
        let messages = Sample::all();
        let stream: Vec<u8> = messages.iter().flat_map(Sample::bytes).collect();
        let mut reading = stream.as_slice();
        for message in &messages {
            assert_eq!(LinkMessage::receive(&mut reading).as_ref(), Ok(message));
        }
        assert_eq!(LinkMessage::receive(&mut reading), Err(MessageError::Closed("it ended before a message".to_string())), "nothing is left");
    }

    #[test]
    fn the_layout_is_little_endian_after_a_length_and_a_revision() {
        // The body, 17 bytes: the code 5 of a hang, the tick in 8, the 1 of a text that is there, its length in 4, 3 letters.
        let hung = LinkMessage::Hung { at: Tick(0x0102_0304_0506_0708), interrupt: Some("Pin".to_string()) };
        let expected = [17, 0, 0, 0, 1, 0, 0, 0, 5, 8, 7, 6, 5, 4, 3, 2, 1, 1, 3, 0, 0, 0, b'P', b'i', b'n'];
        assert_eq!(Sample::bytes(&hung), expected);
        // A resume: its code, 8 bytes of `now`, 5 flags, 64 levels, 64 + 16 + 16 words, 8 bytes of the horizon.
        let resume = Sample::bytes(&LinkMessage::Resume(Sample::resume(Cause::default())));
        assert_eq!(resume.len(), 8 + 1 + 8 + 5 + 64 + 4 * 96 + 8);
        assert_eq!(resume[resume.len() - 8..], [0x18, 0x17, 0x16, 0x15, 0x14, 0x13, 0x12, 0x11], "the horizon is last");
        // A yield ends with its pads, 1, 8 and 63, a bit each, and the flag of the conversions.
        let answer = Sample::bytes(&LinkMessage::Yield(Sample::answer()));
        assert_eq!(answer[answer.len() - 9..], [0b10, 1, 0, 0, 0, 0, 0, 0x80, 1]);
    }

    #[test]
    fn a_message_cut_short_or_too_long_is_an_error() {
        for message in Sample::all() {
            let bytes = Sample::bytes(&message);
            for end in 0..bytes.len() {
                let cut = LinkMessage::receive(&mut &bytes[..end]);
                assert!(matches!(cut, Err(MessageError::Closed(_))), "{end} of {} bytes of {message:?}: {cut:?}", bytes.len());
            }
            // The length says less, or more, than the message has.
            let body = (bytes.len() - 8) as u32;
            let mut short = bytes.clone();
            short[..4].copy_from_slice(&(body - 1).to_le_bytes());
            assert!(matches!(LinkMessage::receive(&mut short.as_slice()), Err(MessageError::Malformed(_))), "one byte less: {message:?}");
            let mut long = bytes.clone();
            long[..4].copy_from_slice(&(body + 1).to_le_bytes());
            long.push(0);
            let refused = LinkMessage::receive(&mut long.as_slice());
            assert_eq!(refused, Err(MessageError::Malformed("1 bytes after the end of the message".to_string())), "one byte more: {message:?}");
        }
    }

    #[test]
    fn another_revision_and_a_code_of_nothing_are_errors() {
        let mut other = Sample::bytes(&LinkMessage::Stop);
        other[4..8].copy_from_slice(&0x0a0b_0c0d_u32.to_le_bytes());
        let refused = LinkMessage::receive(&mut other.as_slice()).expect_err("another revision");
        assert_eq!(refused, MessageError::Revision { found: 0x0a0b_0c0d });
        assert_eq!(refused.to_string(), "the firmware's process speaks revision 168496141 of the link, not 1");
        let malformed = |bytes: &[u8], reason: &str| {
            assert_eq!(LinkMessage::receive(&mut &*bytes), Err(MessageError::Malformed(reason.to_string())));
        };
        let mut unknown = Sample::bytes(&LinkMessage::Stop);
        unknown[8] = 6;
        malformed(&unknown, "6 is no message");
        // The first commit starts after the header, the code and the count: its site at 13, two bytes of the element, the kind
        // of its value at 16.
        let answer = Sample::bytes(&LinkMessage::Yield(Sample::answer()));
        for (place, reason) in [(13, "10 is no site"), (16, "10 is no kind of value")] {
            let mut broken = answer.clone();
            broken[place] = 10;
            malformed(&broken, reason);
        }
        // The last byte of a yield is the flag of the conversions.
        let mut flag = answer;
        *flag.last_mut().expect("a yield has bytes") = 2;
        malformed(&flag, "2 is no flag");
    }
}
