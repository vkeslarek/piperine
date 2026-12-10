//! The two streams a host reads by meaning (§19 rule 4): the run's end and the checks.

/// A reserved record stream: one of the two a host reads instead of passing on. The language names the writers
/// (`finish` for [`ReservedStream::Simulation`], `check` for [`ReservedStream::Checks`]); this is the one file that
/// spells the streams' names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReservedStream {
    /// The stream `finish` writes: the end of the run and whether it failed.
    Simulation,
    /// The stream `check` writes: one record per `require`, `cover` or `target`.
    Checks,
}

impl ReservedStream {
    /// Both reserved streams.
    pub const ALL: [ReservedStream; 2] = [ReservedStream::Simulation, ReservedStream::Checks];

    /// The name a record of this stream carries.
    pub fn name(self) -> &'static str {
        match self {
            ReservedStream::Simulation => "sim",
            ReservedStream::Checks => "checks",
        }
    }

    /// The reserved stream called `name`, `None` for any other stream.
    pub fn named(name: &str) -> Option<ReservedStream> {
        ReservedStream::ALL.into_iter().find(|stream| stream.name() == name)
    }

    /// Whether `name` is this stream's name.
    pub fn is(self, name: &str) -> bool {
        self.name() == name
    }
}

/// A field of a reserved stream a host or the transpiler reads by meaning: the one place the field names are spelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReservedField {
    /// `finish` of the `sim` stream: the analysis ends at this record.
    Finish,
    /// `failed` of the `sim` stream: the run ended in failure.
    Failed,
    /// `pass` of the `checks` stream: whether the check held.
    Pass,
    /// `margin` of the `checks` stream: how far a `target` is above its limit.
    Margin,
}

impl ReservedField {
    /// The name the field carries on a record.
    pub fn name(self) -> &'static str {
        match self {
            ReservedField::Finish => "finish",
            ReservedField::Failed => "failed",
            ReservedField::Pass => "pass",
            ReservedField::Margin => "margin",
        }
    }

    /// Whether `name` is this field's name.
    pub fn is(self, name: &str) -> bool {
        self.name() == name
    }
}
