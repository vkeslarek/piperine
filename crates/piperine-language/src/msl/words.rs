//! The words of the text front end that are syntax and not items of `std`: the heads a path may start with, the attribute
//! names the parser reads, the name of the crate `std`, the file that owns a directory and the spellings a literal's
//! text may take. A reader of the design asks these types and never writes the spelling itself (P16-3).

/// The words a path may start with besides a name (`crate::a`, `self::a`, `super::a`, `Self`).
pub struct PathWord;

impl PathWord {
    /// The head that names the root of the crate.
    pub const CRATE: &'static str = "crate";
    /// The head that names the namespace the path is written in, and the receiver of a method.
    pub const SELF_VALUE: &'static str = "self";
    /// The head that names the parent namespace.
    pub const SUPER: &'static str = "super";
    /// The head that names the implementing type.
    pub const SELF_TYPE: &'static str = "Self";

    /// Whether `name` is a head that is relative to the crate or to the namespace (`crate`, `self`, `super`), never a dependency.
    pub fn is_relative_head(name: &str) -> bool {
        matches!(name, Self::CRATE | Self::SELF_VALUE | Self::SUPER)
    }
}

/// The attributes whose arguments the front end reads.
pub struct AttributeWord;

impl AttributeWord {
    /// `#[derive(..)]`.
    pub const DERIVE: &'static str = "derive";
    /// `#[repr(uN)]`.
    pub const REPR: &'static str = "repr";
    /// `#[stage(S)]`, on an item of `std` or a parameter of one.
    pub const STAGE: &'static str = "stage";
    /// `#[on_demand]`, on a `mod` item of `std` (§3.6.2).
    pub const ON_DEMAND: &'static str = "on_demand";
}

/// The names of the files and crates the source tree gives meaning to.
pub struct SourceWord;

impl SourceWord {
    /// The name of the standard library crate.
    pub const STD_CRATE: &'static str = "std";
    /// The file that owns the directory it is in.
    pub const MODULE_FILE: &'static str = "mod.msl";
    /// The path component that goes to the parent directory.
    pub const PARENT_DIRECTORY: &'static str = "..";
}

/// The spellings of the text of a literal, as a parameter override writes it.
pub struct LiteralWord;

impl LiteralWord {
    /// The radix a `0x` or `0b` prefix of `text` gives, with the digits after it; radix 10 and all of `text` without one.
    pub fn radix_prefix(text: &str) -> (u32, &str) {
        match (text.strip_prefix("0x"), text.strip_prefix("0b")) {
            (Some(rest), _) => (16, rest),
            (_, Some(rest)) => (2, rest),
            _ => (10, text),
        }
    }

    /// Whether `text`, with its sign and any case, spells an infinity.
    pub fn is_infinity(text: &str) -> bool {
        matches!(text.trim_start_matches(['+', '-']).to_ascii_lowercase().as_str(), "inf" | "infinity")
    }

    /// The `bool` the text `true` or `false` spells.
    pub fn boolean(text: &str) -> Option<bool> {
        match text {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    /// The `bool` a host's text spells: `true` or `false`, and `1` or `0` as a command line writes a flag.
    pub fn flag(text: &str) -> Option<bool> {
        match text {
            "0" => Some(false),
            "1" => Some(true),
            _ => Self::boolean(text),
        }
    }

    /// Whether `text` spells the absent value of an `Option`.
    pub fn is_none(text: &str) -> bool {
        text == "None"
    }

    /// The payload of the text `Some(payload)`.
    pub fn some_payload(text: &str) -> Option<&str> {
        text.strip_prefix("Some(").and_then(|rest| rest.strip_suffix(')'))
    }
}
