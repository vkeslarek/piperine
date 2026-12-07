//! Why a shape of the specification was refused (ABI §10): the rule, the table and the entry.

use core::fmt;

/// One rule of ABI §10, in the order the rules are checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RawRule {
    /// V1: a list's stride is under the element's size, breaks its alignment, or its pointer is misaligned.
    UnreadableList,
    /// V2: a constant is outside the group its field allows, or a flag or presence bit is not defined.
    UnrecognizedConstant,
    /// V3: an index is past the end of a table, of the elements of an array, or of the bytes of a layout.
    IndexOutOfRange,
    /// V4: something is set where the listing says it MUST be zero.
    NotApplicable,
    /// V5: a linkage kind is used in a table that ABI §5 does not give it.
    LinkageNotAllowed,
    /// V6: the port positions are not the integers from 0, each once, or two parameters have one name.
    LinkageRepeated,
    /// V7: bytes do not have the form their use requires.
    ValueNotAsRequired,
    /// V8: a read, a write or a commit target is outside the access table of ABI §7.3, or a function writes both a
    /// pin and an analog table.
    AccessNotAllowed,
    /// V9: a function writes a limit and a term without `OWNS_LIMIT_CORRECTION`, or with it and a partial against
    /// that limit.
    LimitCorrection,
}

impl RawRule {
    /// Every rule, V1 to V9.
    pub const ALL: [RawRule; 9] = [
        RawRule::UnreadableList,
        RawRule::UnrecognizedConstant,
        RawRule::IndexOutOfRange,
        RawRule::NotApplicable,
        RawRule::LinkageNotAllowed,
        RawRule::LinkageRepeated,
        RawRule::ValueNotAsRequired,
        RawRule::AccessNotAllowed,
        RawRule::LimitCorrection,
    ];

    /// The rule's number in ABI §10, such as `V3`.
    pub fn number(self) -> &'static str {
        match self {
            RawRule::UnreadableList => "V1",
            RawRule::UnrecognizedConstant => "V2",
            RawRule::IndexOutOfRange => "V3",
            RawRule::NotApplicable => "V4",
            RawRule::LinkageNotAllowed => "V5",
            RawRule::LinkageRepeated => "V6",
            RawRule::ValueNotAsRequired => "V7",
            RawRule::AccessNotAllowed => "V8",
            RawRule::LimitCorrection => "V9",
        }
    }
}

impl fmt::Display for RawRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {:?}", self.number(), self)
    }
}

/// A shape refused: which rule, in which table, at which entry, and what is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawRefusal {
    /// The rule broken.
    pub rule: RawRule,
    /// The table of the entry, such as `discrete_pins`; `shape` for a list of the shape itself.
    pub table: &'static str,
    /// The entry's name; for a list of the shape itself, the list's.
    pub name: String,
    /// The entry's origin; empty for a list of the shape itself.
    pub origin: String,
    /// What exactly is wrong, for the reader.
    pub detail: String,
}

impl fmt::Display for RawRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {} `{}` ({}): {}", self.origin, self.table, self.name, self.rule, self.detail)
    }
}

impl std::error::Error for RawRefusal {}
