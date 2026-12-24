//! Rule V8 (ABI §10): who may use an aspect, as the table of ABI §7.3 held as data, its six conditions, the
//! sentence of §7.2 that a function writes pins or analog tables and not both, and that of §5.2 that nothing but the host
//! writes a parameter.

use super::aspect_facts::{AspectFacts, AspectTable};
use super::entries::{AspectUse, Entry};
use super::{ValidationRefusal, Rule, Validator};
use crate::raw::{GROUND, RawFunction, RawShape, RawWrite, aspect, discrete_pin_flag, linkage_kind, small_signal_source_kind, term_operator};

/// Who uses an aspect: the three columns of the table of ABI §7.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessUser {
    /// A function that writes an analog table or a step bound, or only reads.
    AnalogFunction,
    /// A function that writes a pin.
    DigitalFunction,
    /// A reaction.
    Reaction,
}

/// How an aspect is used: the three kinds of cell of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessMode {
    /// A read.
    Read,
    /// A write of a function.
    Write,
    /// The target of a commit site of a reaction.
    CommitTarget,
}

/// What one user may do with one aspect: one cell of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessCell {
    /// The user may read the aspect.
    pub read: bool,
    /// The user may write the aspect.
    pub write: bool,
    /// The user may name the aspect as the target of a commit site.
    pub commit_target: bool,
}

impl AccessCell {
    /// The cell `—`.
    pub const NONE: AccessCell = AccessCell { read: false, write: false, commit_target: false };
    /// The cell `read`.
    pub const READ: AccessCell = AccessCell { read: true, write: false, commit_target: false };
    /// The cell `write`.
    pub const WRITE: AccessCell = AccessCell { read: false, write: true, commit_target: false };
    /// The cell `read, write`.
    pub const READ_WRITE: AccessCell = AccessCell { read: true, write: true, commit_target: false };
    /// The cell `read; commit target`.
    pub const READ_COMMIT: AccessCell = AccessCell { read: true, write: false, commit_target: true };

    /// Whether the cell allows `mode`.
    pub fn allows(self, mode: AccessMode) -> bool {
        match mode {
            AccessMode::Read => self.read,
            AccessMode::Write => self.write,
            AccessMode::CommitTarget => self.commit_target,
        }
    }
}

/// One row of the table of ABI §7.3: the aspects it covers and the cell of each user.
#[derive(Clone, Copy, Debug)]
pub struct AccessRow {
    /// The numbers of the aspects of the row.
    pub aspect_numbers: &'static [u32],
    /// The cell of an analog function.
    pub analog_function: AccessCell,
    /// The cell of a digital function.
    pub digital_function: AccessCell,
    /// The cell of a reaction.
    pub reaction: AccessCell,
}

/// The table of ABI §7.3 as data: sixteen rows.
#[derive(Debug)]
pub struct AccessTable;

impl AccessTable {
    /// The sixteen rows, in the order of the specification.
    pub const ROWS: [AccessRow; 16] = [
        Self::row(&[aspect::CONTINUOUS_PIN_VALUE], AccessCell::READ, AccessCell::NONE, AccessCell::READ),
        Self::row(&[aspect::DISCRETE_PIN_VALUE], AccessCell::READ, AccessCell::READ_WRITE, AccessCell::READ_COMMIT),
        Self::row(&[aspect::DISCRETE_PIN_PREVIOUS], AccessCell::READ, AccessCell::READ, AccessCell::READ),
        Self::row(&[aspect::DISCRETE_PIN_CHANGED], AccessCell::NONE, AccessCell::READ, AccessCell::READ),
        Self::row(&[aspect::EVENT_PIN_FIRED], AccessCell::NONE, AccessCell::READ_WRITE, AccessCell::READ_COMMIT),
        Self::row(
            &[
                aspect::TERM_VALUE,
                aspect::LIMIT_PROPOSED,
                aspect::SMALL_SIGNAL_SOURCE_STRENGTH,
                aspect::CROSSING_VALUE,
                aspect::OPERATING_POINT_VARIABLE_VALUE,
                aspect::TRACE_RECORD,
                aspect::STEP_BOUND,
            ],
            AccessCell::WRITE,
            AccessCell::NONE,
            AccessCell::NONE,
        ),
        Self::row(&[aspect::TERM_DELAY], AccessCell::WRITE, AccessCell::NONE, AccessCell::NONE),
        Self::row(&[aspect::TERM_KERNEL_LAG], AccessCell::READ, AccessCell::NONE, AccessCell::NONE),
        Self::row(&[aspect::TERM_KERNEL_VALUE, aspect::TERM_STEADY_GAIN, aspect::TERM_RESPONSE], AccessCell::WRITE, AccessCell::NONE, AccessCell::NONE),
        Self::row(&[aspect::TERM_OUTPUT], AccessCell::READ, AccessCell::NONE, AccessCell::NONE),
        Self::row(&[aspect::LIMIT_VALUE], AccessCell::READ_WRITE, AccessCell::NONE, AccessCell::NONE),
        Self::row(&[aspect::LIMIT_PREVIOUS, aspect::LIMIT_AGE, aspect::SMALL_SIGNAL_SOURCE_VALUE], AccessCell::READ, AccessCell::NONE, AccessCell::NONE),
        Self::row(&[aspect::TIME, aspect::EQUILIBRIUM], AccessCell::READ, AccessCell::NONE, AccessCell::READ),
        Self::row(&[aspect::FREQUENCY], AccessCell::READ, AccessCell::NONE, AccessCell::NONE),
        Self::row(&[aspect::MINIMUM_CONDUCTANCE, aspect::SOURCE_SCALE], AccessCell::READ, AccessCell::READ, AccessCell::READ),
        Self::row(&[aspect::TICK, aspect::HORIZON], AccessCell::NONE, AccessCell::NONE, AccessCell::READ),
    ];

    /// One row.
    const fn row(aspect_numbers: &'static [u32], analog_function: AccessCell, digital_function: AccessCell, reaction: AccessCell) -> AccessRow {
        AccessRow { aspect_numbers, analog_function, digital_function, reaction }
    }

    /// The cell of `user` for `aspect`; no cell, for a number that is no aspect.
    pub fn cell(user: AccessUser, aspect: u32) -> AccessCell {
        let Some(row) = Self::ROWS.iter().find(|row| row.aspect_numbers.contains(&aspect)) else { return AccessCell::NONE };
        match user {
            AccessUser::AnalogFunction => row.analog_function,
            AccessUser::DigitalFunction => row.digital_function,
            AccessUser::Reaction => row.reaction,
        }
    }

    /// Whether the table lets `user` use `aspect` as `mode`, before any condition.
    pub fn allows(user: AccessUser, aspect: u32, mode: AccessMode) -> bool {
        Self::cell(user, aspect).allows(mode)
    }
}

/// How a function writes: pins, analog tables, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WriteSort {
    /// Only pins: a digital function.
    Pins,
    /// No pin: an analog function, which writes analog tables, step bounds, aspects nothing may write, or nothing.
    Analog,
    /// Pins and something else (ABI §7.2).
    Both,
}

impl WriteSort {
    /// The sort of the writes of `function`.
    fn of(function: &RawFunction<'_>) -> WriteSort {
        let pins = function.writes.iter().any(|write| matches!(write.aspect, aspect::DISCRETE_PIN_VALUE | aspect::EVENT_PIN_FIRED));
        let others = function.writes.iter().any(|write| !matches!(write.aspect, aspect::DISCRETE_PIN_VALUE | aspect::EVENT_PIN_FIRED));
        match (pins, others) {
            (true, false) => WriteSort::Pins,
            (false, _) => WriteSort::Analog,
            (true, true) => WriteSort::Both,
        }
    }
}

/// The pass of rule V8 over one shape.
#[derive(Debug)]
pub(super) struct AccessCheck<'s> {
    /// The shape every check reads.
    shape: &'s RawShape<'s>,
}

impl<'s> AccessCheck<'s> {
    /// The pass over `shape`.
    pub(super) fn over(shape: &'s RawShape<'s>) -> AccessCheck<'s> {
        AccessCheck { shape }
    }

    /// V8: every read, write and commit target is in the table of ABI §7.3 and meets its five conditions, no
    /// function writes both a pin and an analog table, and none writes or commits to a parameter.
    pub(super) fn run(&self) -> Result<(), ValidationRefusal> {
        for entry in Entry::all(self.shape) {
            let detail = match entry {
                Entry::Function(function) => self.function_access_wrong(function, &entry),
                Entry::Reaction(_) => self.reaction_access_wrong(&entry),
                Entry::Term(term) => self.kernel_writers_wrong(term),
                _ => None,
            };
            if let Some(detail) = detail {
                return Err(entry.refuse(Rule::AccessNotAllowed, detail));
            }
        }
        Ok(())
    }

    /// The first way `function` uses what it may not.
    fn function_access_wrong(&self, function: &RawFunction<'_>, entry: &Entry<'s>) -> Option<String> {
        let user = match WriteSort::of(function) {
            WriteSort::Both => return Some("writes both a pin and an analog table".into()),
            WriteSort::Pins => AccessUser::DigitalFunction,
            WriteSort::Analog => AccessUser::AnalogFunction,
        };
        let uses = entry.uses();
        Self::cell_refused(user, &uses)
            .or_else(|| self.parameter_written(&uses))
            .or_else(|| Self::condition_one(user, function, &uses))
            .or_else(|| self.untracked_read(user, &uses))
            .or_else(|| self.array_read_by_analog(user, &uses))
            .or_else(|| self.delay_of_term_without_delay(&uses))
            .or_else(|| self.kernel_function_wrong(function, &uses))
            .or_else(|| Self::lag_read_without_kernel(function, &uses))
            .or_else(|| self.output_read_by_a_solve(function, &uses))
    }

    /// Condition 6: `TERM_OUTPUT` is read of a term that names no pin and keeps a history, by a function no solve needs.
    fn output_read_by_a_solve(&self, function: &RawFunction<'_>, uses: &[AspectUse]) -> Option<String> {
        let output = uses.iter().find(|used| used.mode == AccessMode::Read && used.aspect == aspect::TERM_OUTPUT)?;
        let kept = |index: u32| self.shape.terms.get(index as usize).is_some_and(|term| term.positive == GROUND && term.negative == GROUND);
        let keeps_history = self.shape.terms.get(output.index as usize).is_some_and(|term| term.operator != term_operator::DIRECT);
        if !kept(output.index) || !keeps_history {
            return Some(format!("{} reads TERM_OUTPUT of a term that names a pin or keeps no history (condition 6)", output.what));
        }
        let is_read_after = |write: &RawWrite| match write.aspect {
            aspect::OPERATING_POINT_VARIABLE_VALUE => true,
            aspect::SMALL_SIGNAL_SOURCE_STRENGTH => self.shape.small_signal_sources.get(write.index as usize).is_some_and(|source| source.small_signal_source_kind == small_signal_source_kind::NOISE),
            aspect::TERM_VALUE | aspect::TERM_DELAY => kept(write.index),
            _ => false,
        };
        let written = function.writes.iter().any(|write| !is_read_after(write));
        (written || function.writes.is_empty()).then(|| format!("{} reads TERM_OUTPUT and writes what a solve needs (condition 6)", output.what))
    }

    /// Condition 4: only a function that writes `TERM_KERNEL_VALUE` reads `TERM_KERNEL_LAG`.
    fn lag_read_without_kernel(function: &RawFunction<'_>, uses: &[AspectUse]) -> Option<String> {
        let writes_kernel = function.writes.iter().any(|write| write.aspect == aspect::TERM_KERNEL_VALUE);
        let lag = uses.iter().find(|used| used.mode == AccessMode::Read && used.aspect == aspect::TERM_KERNEL_LAG)?;
        (!writes_kernel).then(|| format!("{} reads TERM_KERNEL_LAG and writes no TERM_KERNEL_VALUE (condition 4)", lag.what))
    }

    /// The first use that the table gives `user` no cell for.
    fn cell_refused(user: AccessUser, uses: &[AspectUse]) -> Option<String> {
        uses.iter().find(|used| !AccessTable::allows(user, used.aspect, used.mode)).map(|used| format!("{} of aspect {} is not allowed to {user:?}", used.what, used.aspect))
    }

    /// The write or the commit target that is a parameter, which only the host writes (ABI §5.2).
    fn parameter_written(&self, uses: &[AspectUse]) -> Option<String> {
        uses.iter().filter(|used| used.mode != AccessMode::Read && AspectFacts::table(used.aspect) == Some(AspectTable::DiscretePins)).find_map(|used| {
            let pin = self.shape.discrete_pins.get(used.index as usize)?;
            (pin.linkage.linkage_kind == linkage_kind::PARAMETER).then(|| format!("{} is the parameter {}, which only the host writes (5.2)", used.what, pin.name.as_str()))
        })
    }

    /// Condition 1: a digital function that reads a change or a firing writes nothing but firings.
    fn condition_one(user: AccessUser, function: &RawFunction<'_>, uses: &[AspectUse]) -> Option<String> {
        let reads_occurrence = uses.iter().any(|used| used.mode == AccessMode::Read && matches!(used.aspect, aspect::DISCRETE_PIN_CHANGED | aspect::EVENT_PIN_FIRED));
        let writes_value = function.writes.iter().any(|write| write.aspect != aspect::EVENT_PIN_FIRED);
        (user == AccessUser::DigitalFunction && reads_occurrence && writes_value).then(|| "reads a change or a firing and writes more than firings (condition 1)".into())
    }

    /// Condition 2: no function reads an aspect of an untracked pin, and a reaction reads only its value.
    fn untracked_read(&self, user: AccessUser, uses: &[AspectUse]) -> Option<String> {
        uses.iter().filter(|used| used.mode == AccessMode::Read && AspectFacts::table(used.aspect) == Some(AspectTable::DiscretePins)).find_map(|used| {
            let pin = self.shape.discrete_pins.get(used.index as usize)?;
            let untracked = pin.flags & (discrete_pin_flag::UNTRACKED | discrete_pin_flag::RECORD_STREAM) != 0;
            let value_by_reaction = user == AccessUser::Reaction && used.aspect == aspect::DISCRETE_PIN_VALUE;
            (untracked && !value_by_reaction).then(|| format!("{} reads an aspect of the untracked pin {} (condition 2)", used.what, pin.name.as_str()))
        })
    }

    /// Condition 3: an analog function reads no discrete pin that is an array.
    fn array_read_by_analog(&self, user: AccessUser, uses: &[AspectUse]) -> Option<String> {
        if user != AccessUser::AnalogFunction {
            return None;
        }
        uses.iter().filter(|used| used.mode == AccessMode::Read && AspectFacts::table(used.aspect) == Some(AspectTable::DiscretePins)).find_map(|used| {
            let pin = self.shape.discrete_pins.get(used.index as usize)?;
            Validator::element_count(pin).map(|_| format!("{} reads the array pin {} in analog code (condition 3)", used.what, pin.name.as_str()))
        })
    }

    /// The write of a delay on a term whose operator is not `DELAY`.
    fn delay_of_term_without_delay(&self, uses: &[AspectUse]) -> Option<String> {
        uses.iter().filter(|used| used.mode == AccessMode::Write && used.aspect == aspect::TERM_DELAY).find_map(|used| {
            let term = self.shape.terms.get(used.index as usize)?;
            (term.operator != term_operator::DELAY).then(|| format!("{} writes the delay of the term {}, whose operator is not DELAY", used.what, term.name.as_str()))
        })
    }

    /// Condition 4: a function that writes a kernel aspect of a term writes that aspect of one `CONVOLUTION` term and
    /// nothing else, reads only what the aspect allows, and declares no partial.
    fn kernel_function_wrong(&self, function: &RawFunction<'_>, uses: &[AspectUse]) -> Option<String> {
        let kernel = function.writes.iter().find(|write| KernelAspect::of(write.aspect).is_some())?;
        let sort = KernelAspect::of(kernel.aspect)?;
        let term = self.shape.terms.get(kernel.index as usize)?;
        if term.operator != term_operator::CONVOLUTION {
            return Some(format!("writes {} of the term {}, whose operator is not CONVOLUTION (condition 4)", sort.name(), term.name.as_str()));
        }
        if function.writes.iter().any(|write| write.aspect != kernel.aspect || write.index != kernel.index) {
            return Some(format!("writes {} of the term {} and something else (condition 4)", sort.name(), term.name.as_str()));
        }
        if !function.partials.is_empty() {
            return Some(format!("writes {} of the term {} and declares a partial (condition 4)", sort.name(), term.name.as_str()));
        }
        uses.iter().filter(|used| used.mode == AccessMode::Read).find(|used| !sort.may_read(used.aspect, used.index, kernel.index)).map(|used| {
            format!("{} of aspect {} is not allowed to a function that writes {} (condition 4)", used.what, used.aspect, sort.name())
        })
    }

    /// Condition 5: a `CONVOLUTION` term has exactly one writer of each kernel aspect. A writer of a term of another
    /// operator is refused by condition 4, on the function.
    fn kernel_writers_wrong(&self, term: &crate::raw::RawTerm<'_>) -> Option<String> {
        if term.operator != term_operator::CONVOLUTION {
            return None;
        }
        let index = self.shape.terms.iter().position(|row| std::ptr::eq(row, term))? as u32;
        KernelAspect::ALL.into_iter().find_map(|sort| {
            let writers = self.shape.functions.iter().filter(|function| function.writes.iter().any(|write| write.aspect == sort.aspect() && write.index == index)).count();
            (writers != 1).then(|| format!("has {writers} functions that write its {}, not one (condition 5)", sort.name()))
        })
    }

    /// The first way `reaction` uses what it may not.
    fn reaction_access_wrong(&self, entry: &Entry<'s>) -> Option<String> {
        let uses = entry.uses();
        Self::cell_refused(AccessUser::Reaction, &uses).or_else(|| self.parameter_written(&uses)).or_else(|| self.untracked_read(AccessUser::Reaction, &uses))
    }
}

/// The three kernel aspects of a `CONVOLUTION` term that a function writes (ABI §6.1.1), and what a function that
/// writes one may read (ABI §7.3, condition 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KernelAspect {
    /// `TERM_KERNEL_VALUE`: reads the term's lag and discrete pin values.
    KernelValue,
    /// `TERM_STEADY_GAIN`: reads discrete pin values.
    SteadyGain,
    /// `TERM_RESPONSE`: reads the frequency and discrete pin values.
    Response,
}

impl KernelAspect {
    /// The three, in the order of their constants.
    const ALL: [KernelAspect; 3] = [KernelAspect::KernelValue, KernelAspect::SteadyGain, KernelAspect::Response];

    /// The kernel aspect whose constant is `aspect`; `None` for any other aspect.
    fn of(aspect: u32) -> Option<KernelAspect> {
        Self::ALL.into_iter().find(|sort| sort.aspect() == aspect)
    }

    /// The aspect's constant.
    fn aspect(self) -> u32 {
        match self {
            KernelAspect::KernelValue => aspect::TERM_KERNEL_VALUE,
            KernelAspect::SteadyGain => aspect::TERM_STEADY_GAIN,
            KernelAspect::Response => aspect::TERM_RESPONSE,
        }
    }

    /// The aspect's name in the specification.
    fn name(self) -> &'static str {
        match self {
            KernelAspect::KernelValue => "TERM_KERNEL_VALUE",
            KernelAspect::SteadyGain => "TERM_STEADY_GAIN",
            KernelAspect::Response => "TERM_RESPONSE",
        }
    }

    /// Whether a function that writes this aspect of the term `term` may read aspect `read` at index `index`.
    fn may_read(self, read: u32, index: u32, term: u32) -> bool {
        match (self, read) {
            (_, aspect::DISCRETE_PIN_VALUE) => true,
            (KernelAspect::KernelValue, aspect::TERM_KERNEL_LAG) => index == term,
            (KernelAspect::Response, aspect::FREQUENCY) => true,
            _ => false,
        }
    }
}
