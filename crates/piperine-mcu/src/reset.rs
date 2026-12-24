//! The restarts of the firmware: their causes and their records.
//!
//! A restart stops the firmware's thread, releases every pad, replaces every output still to come, writes a record on
//! `reset`, and runs the firmware again from its entry; while the supply is under its brown-out level it waits first. The
//! `static` values of the firmware start again as on a chip, for each start runs in a copy of the library of its own; only a
//! firmware linked into the running program keeps them (`crate::firmware_copy`). The record says which.

use piperine_abi::layout::TextLeaf;

use crate::link::{ADC_CHANNELS, Commit, DAC_CHANNELS, PAD_COUNT, RecordStream, Site, SiteBytes};
use crate::peripheral::DriveCode;
use crate::tick::Tick;

/// The bytes of the text `cause` of a record of `reset`.
pub const CAUSE_BYTES: usize = 16;

/// The bytes of the text `statics` of a record of `reset`.
pub const STATICS_BYTES: usize = 8;

/// Why the firmware was started again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetCause {
    /// The watchdog was not fed.
    Watchdog,
    /// The supply came back from under its brown-out level.
    BrownOut,
}

impl ResetCause {
    /// Every cause.
    const ALL: [ResetCause; 2] = [ResetCause::Watchdog, ResetCause::BrownOut];

    /// The word of the record.
    pub fn name(self) -> &'static str {
        match self {
            ResetCause::Watchdog => "watchdog",
            ResetCause::BrownOut => "brown-out",
        }
    }
}

/// One record of the stream `reset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResetRecord {
    /// The cause.
    pub cause: ResetCause,
    /// Whether the `static` values of the firmware were initialised again.
    pub cleared: bool,
}

impl ResetRecord {
    /// The record's bytes: `cause`, then `statics` (`kept` or `cleared`).
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = TextLeaf::written(self.cause.name(), CAUSE_BYTES);
        bytes.extend(TextLeaf::written(if self.cleared { "cleared" } else { "kept" }, STATICS_BYTES));
        bytes
    }

    /// The commit by which a firmware asks to start again at `at`: a record of its own stream, which the core takes out of
    /// the yield and writes when the firmware has started again.
    pub fn request(cause: ResetCause, at: Tick) -> Commit {
        Commit { site: Site::Record(RecordStream::Reset), element: 0, bytes: SiteBytes::Record(ResetRecord { cause, cleared: false }.bytes()), at }
    }

    /// Takes the requests out of `commits`; the cause of the first.
    pub fn taken_from(commits: &mut Vec<Commit>) -> Option<ResetCause> {
        let mut found = None;
        commits.retain(|commit| {
            let cause = ResetCause::ALL.into_iter().find(|cause| *commit == ResetRecord::request(*cause, commit.at));
            found = found.or(cause);
            cause.is_none()
        });
        found
    }
}

/// The chip at a restart: every element of every output as `McuIo` gives it before a firmware runs.
pub struct ChipRelease;

impl ChipRelease {
    /// The commits at `at`. Each replaces those of its element that were still to come (ABI §9.2). The conversion asked for
    /// is 0, which converts nothing.
    pub fn commits(at: Tick) -> Vec<Commit> {
        let pads: [(Site, u8); 4] = [(Site::Drive, DriveCode::Released.byte()), (Site::Pull, 0), (Site::Sense, 1), (Site::Watch, 0)];
        let bytes = pads.into_iter().map(|(site, byte)| (site, PAD_COUNT, SiteBytes::Byte(byte)));
        let sampling = std::iter::once((Site::AdcSample, ADC_CHANNELS, SiteBytes::Byte(0)));
        let words = [(Site::AdcConvert, ADC_CHANNELS), (Site::DacCode, DAC_CHANNELS)].map(|(site, count)| (site, count, SiteBytes::Word(0)));
        let every = bytes.chain(sampling).chain(words);
        every.flat_map(|(site, count, bytes)| (0..count).map(move |element| Commit { site, element: element as u16, bytes: bytes.clone(), at })).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{ChipRelease, ResetCause, ResetRecord};
    use crate::link::{Commit, Site, SiteBytes};
    use crate::tick::Tick;

    #[test]
    fn a_request_is_taken_out_of_the_commits_with_its_cause() {
        let drive = Commit { site: Site::Drive, element: 4, bytes: SiteBytes::Byte(1), at: Tick(3) };
        for cause in ResetCause::ALL {
            let mut commits = vec![drive.clone(), ResetRecord::request(cause, Tick(7))];
            assert_eq!(ResetRecord::taken_from(&mut commits), Some(cause));
            assert_eq!(commits, [drive.clone()]);
            assert_eq!(ResetRecord::taken_from(&mut commits), None);
        }
    }

    #[test]
    fn a_release_writes_every_output_of_the_core() {
        let commits = ChipRelease::commits(Tick(9));
        // Four bytes for each of 64 pads, two sites of 16 ADC channels and 4 DAC channels.
        assert_eq!(commits.len(), 4 * 64 + 2 * 16 + 4);
        assert!(commits.iter().all(|commit| commit.at == Tick(9)));
        let last = Commit { site: Site::Drive, element: 63, bytes: SiteBytes::Byte(2), at: Tick(9) };
        assert!(commits.contains(&last), "a released pad is 2");
        assert!(commits.contains(&Commit { site: Site::Sense, element: 0, bytes: SiteBytes::Byte(1), at: Tick(9) }), "an input is enabled at a reset");
    }
}
