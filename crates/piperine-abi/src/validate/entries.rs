//! The entries of a shape of the specification, in table order, each knowing its table, name and origin, so that a
//! rule walks one sequence and names the entry it refuses.

use crate::raw::{
    RawLinkage, ShapeLayout, RawContinuousPin, RawCrossing, RawDiscretePin, RawEventPin, RawFunction, RawLimit, RawOperatingPointVariable, RawReaction,
    RawShape, RawSmallSignalSource, RawTerm, RawTrace,
};
use super::{AccessMode, ValidationRefusal, Rule};

/// One entry of one table of a shape.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Entry<'s> {
    /// A row of `continuous_pins`.
    Continuous(&'s RawContinuousPin<'s>),
    /// A row of `discrete_pins`.
    Discrete(&'s RawDiscretePin<'s>),
    /// A row of `event_pins`.
    Event(&'s RawEventPin<'s>),
    /// A row of `terms`.
    Term(&'s RawTerm<'s>),
    /// A row of `limits`.
    Limit(&'s RawLimit<'s>),
    /// A row of `small_signal_sources`.
    Source(&'s RawSmallSignalSource<'s>),
    /// A row of `crossings`.
    Crossing(&'s RawCrossing<'s>),
    /// A row of `operating_point_variables`.
    Variable(&'s RawOperatingPointVariable<'s>),
    /// A row of `traces`.
    Trace(&'s RawTrace<'s>),
    /// A row of `functions`.
    Function(&'s RawFunction<'s>),
    /// A row of `reactions`.
    Reaction(&'s RawReaction<'s>),
}

impl<'s> Entry<'s> {
    /// Every entry of `shape`, table by table, in the order of the tables of ABI §3.
    pub(crate) fn all(shape: &'s RawShape<'s>) -> Vec<Entry<'s>> {
        let mut all = Vec::new();
        all.extend(shape.continuous_pins.iter().map(Entry::Continuous));
        all.extend(shape.discrete_pins.iter().map(Entry::Discrete));
        all.extend(shape.event_pins.iter().map(Entry::Event));
        all.extend(shape.terms.iter().map(Entry::Term));
        all.extend(shape.limits.iter().map(Entry::Limit));
        all.extend(shape.small_signal_sources.iter().map(Entry::Source));
        all.extend(shape.crossings.iter().map(Entry::Crossing));
        all.extend(shape.operating_point_variables.iter().map(Entry::Variable));
        all.extend(shape.traces.iter().map(Entry::Trace));
        all.extend(shape.functions.iter().map(Entry::Function));
        all.extend(shape.reactions.iter().map(Entry::Reaction));
        all
    }

    /// The name of the table this entry is a row of.
    pub(crate) fn table(&self) -> &'static str {
        match self {
            Entry::Continuous(_) => "continuous_pins",
            Entry::Discrete(_) => "discrete_pins",
            Entry::Event(_) => "event_pins",
            Entry::Term(_) => "terms",
            Entry::Limit(_) => "limits",
            Entry::Source(_) => "small_signal_sources",
            Entry::Crossing(_) => "crossings",
            Entry::Variable(_) => "operating_point_variables",
            Entry::Trace(_) => "traces",
            Entry::Function(_) => "functions",
            Entry::Reaction(_) => "reactions",
        }
    }

    /// The entry's name.
    pub(crate) fn name(&self) -> &'s str {
        match self {
            Entry::Continuous(row) => row.name.as_str(),
            Entry::Discrete(row) => row.name.as_str(),
            Entry::Event(row) => row.name.as_str(),
            Entry::Term(row) => row.name.as_str(),
            Entry::Limit(row) => row.name.as_str(),
            Entry::Source(row) => row.name.as_str(),
            Entry::Crossing(row) => row.name.as_str(),
            Entry::Variable(row) => row.name.as_str(),
            Entry::Trace(row) => row.name.as_str(),
            Entry::Function(row) => row.name.as_str(),
            Entry::Reaction(row) => row.name.as_str(),
        }
    }

    /// The entry's origin.
    pub(crate) fn origin(&self) -> &'s str {
        match self {
            Entry::Continuous(row) => row.origin.as_str(),
            Entry::Discrete(row) => row.origin.as_str(),
            Entry::Event(row) => row.origin.as_str(),
            Entry::Term(row) => row.origin.as_str(),
            Entry::Limit(row) => row.origin.as_str(),
            Entry::Source(row) => row.origin.as_str(),
            Entry::Crossing(row) => row.origin.as_str(),
            Entry::Variable(row) => row.origin.as_str(),
            Entry::Trace(row) => row.origin.as_str(),
            Entry::Function(row) => row.origin.as_str(),
            Entry::Reaction(row) => row.origin.as_str(),
        }
    }

    /// The refusal of this entry under `rule`.
    pub(crate) fn refuse(&self, rule: Rule, detail: String) -> ValidationRefusal {
        ValidationRefusal { rule, table: self.table(), name: self.name().to_string(), origin: self.origin().to_string(), detail }
    }
}

/// One read, one write or one commit target of a function or a reaction, as the aspect it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AspectUse {
    /// How the entry names the use, such as `read 2`.
    pub what: String,
    /// The aspect.
    pub aspect: u32,
    /// The index into the aspect's table.
    pub index: u32,
    /// The element of an array; 0 where the use has none.
    pub element: u64,
    /// Whether the use reads, writes or commits.
    pub mode: AccessMode,
}

impl AspectUse {
    /// The use that read `position` of an entry makes.
    fn read(position: usize, read: &crate::raw::RawRead) -> AspectUse {
        AspectUse { what: format!("read {position}"), aspect: read.aspect, index: read.index, element: read.element, mode: AccessMode::Read }
    }

    /// The use that write `position` of a function makes.
    fn write(position: usize, write: &crate::raw::RawWrite) -> AspectUse {
        AspectUse { what: format!("write {position}"), aspect: write.aspect, index: write.index, element: 0, mode: AccessMode::Write }
    }

    /// The use that the target of commit site `position` makes.
    fn commit_target(position: usize, write: &crate::raw::RawWrite) -> AspectUse {
        AspectUse { what: format!("commit site {position}"), aspect: write.aspect, index: write.index, element: 0, mode: AccessMode::CommitTarget }
    }
}

impl<'s> Entry<'s> {
    /// The linkage of a pin; none for an entry that is not one.
    pub(crate) fn linkage(&self) -> Option<&'s RawLinkage> {
        match self {
            Entry::Continuous(row) => Some(&row.linkage),
            Entry::Discrete(row) => Some(&row.linkage),
            Entry::Event(row) => Some(&row.linkage),
            _ => None,
        }
    }

    /// The layout of a discrete pin, an operating-point variable or a trace; none for any other entry.
    pub(crate) fn layout(&self) -> Option<&'s ShapeLayout<'s>> {
        match self {
            Entry::Discrete(row) => Some(&row.layout),
            Entry::Variable(row) => Some(&row.layout),
            Entry::Trace(row) => Some(&row.layout),
            _ => None,
        }
    }

    /// Every read, write and commit target of a function or a reaction, in that order; none for any other entry.
    pub(crate) fn uses(&self) -> Vec<AspectUse> {
        match self {
            Entry::Function(row) => {
                let reads = row.reads.iter().enumerate().map(|(at, read)| AspectUse::read(at, read));
                reads.chain(row.writes.iter().enumerate().map(|(at, write)| AspectUse::write(at, write))).collect()
            }
            Entry::Reaction(row) => {
                let reads = row.reads.iter().enumerate().map(|(at, read)| AspectUse::read(at, read));
                reads.chain(row.commit_sites.iter().enumerate().map(|(at, site)| AspectUse::commit_target(at, &site.target))).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Whether every list this entry holds can be read, and the name of the first that cannot.
    pub(crate) fn unreadable_list(&self) -> Option<&'static str> {
        let lists: Vec<(&'static str, bool)> = match self {
            Entry::Function(row) => vec![("reads", row.reads.is_readable()), ("writes", row.writes.is_readable()), ("partials", row.partials.is_readable())],
            Entry::Reaction(row) => vec![
                ("triggering_events", row.triggering_events.is_readable()),
                ("reads", row.reads.is_readable()),
                ("commit_sites", row.commit_sites.is_readable()),
            ],
            _ => self.layout().map(|layout| vec![("layout.fields", layout.fields.is_readable())]).unwrap_or_default(),
        };
        lists.into_iter().find(|(_, readable)| !readable).map(|(name, _)| name)
    }
}
