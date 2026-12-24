//! The pattern of `logic` and `matches_bits` (§22.1.4): one character per level, highest level first, each of `0`, `1`,
//! `x` and `z`. One function judges it (`LogicPattern::judged`): the checker asks it of a literal pattern, the evaluator and the
//! lowering of a body of a pattern whose text or whose `N` only the elaboration knows. The elaborator reads the planes of the
//! value it names and the masks a match compares. The host reads the same pattern of a text it is given ([`LogicPattern::parse_with_width`]) and
//! lays it out as the bytes of a pin ([`LogicPattern::bytes`]).

use crate::types::{CheckedType, ConstTerm, GenericValue};

/// What one character of a pattern names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PatternLevel {
    /// `0`.
    Zero,
    /// `1`.
    One,
    /// `x`: the state X in `logic`, any state in `matches_bits`.
    Unknown,
    /// `z`.
    HighImpedance,
}

/// A parsed pattern: its levels, highest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicPattern {
    levels: Vec<PatternLevel>,
}

/// Why a text is no pattern of a given width (§22.1.4 rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternFault {
    /// The first character that is none of `0`, `1`, `x` and `z`.
    Character(char),
    /// The pattern names this many levels, and the value has another count.
    Length(usize),
}

/// What `E0702` says of a text that is no pattern of its `Logic<N>` (§22.1.4 rule 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PatternRefusal {
    /// The message.
    pub(crate) message: String,
    /// The label at the pattern.
    pub(crate) label: &'static str,
}

/// What `matches_bits` compares: `binary & binary_mask == binary_wanted && value & value_mask == value_wanted`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PatternMasks {
    /// The levels of `binary` the pattern constrains.
    pub(crate) binary_mask: u128,
    /// What those levels of `binary` must hold.
    pub(crate) binary_wanted: u128,
    /// The levels of `value` the pattern constrains.
    pub(crate) value_mask: u128,
    /// What those levels of `value` must hold.
    pub(crate) value_wanted: u128,
}

impl LogicPattern {
    /// The pattern `text`; the first character that is none of `0`, `1`, `x` and `z` is the error.
    pub fn parse(text: &str) -> Result<LogicPattern, char> {
        let levels = text
            .chars()
            .map(|character| match character {
                '0' => Ok(PatternLevel::Zero),
                '1' => Ok(PatternLevel::One),
                'x' => Ok(PatternLevel::Unknown),
                'z' => Ok(PatternLevel::HighImpedance),
                other => Err(other),
            })
            .collect::<Result<Vec<_>, char>>()?;
        Ok(LogicPattern { levels })
    }

    /// The pattern `text` of a call of `logic` or `matches_bits` over a `Logic<N>` of `width` levels, `None` where `N` is not known
    /// yet, or why it is `E0702` (§22.1.4 rule 2).
    pub(crate) fn judged(text: &str, width: Option<u64>) -> Result<LogicPattern, PatternRefusal> {
        let pattern = LogicPattern::parse(text).map_err(|character| PatternRefusal {
            message: format!("the pattern `{text}` holds `{character}`, which is none of `0`, `1`, `x` and `z` (§22.1.4 rule 2)"),
            label: "not a level of a pattern",
        })?;
        match width {
            Some(width) if width != pattern.width() as u64 => Err(PatternRefusal {
                message: format!("the pattern `{text}` has {} characters, and a `Logic<{width}>` has {width} levels (§22.1.4 rule 2)", pattern.width()),
                label: "one character per level",
            }),
            _ => Ok(pattern),
        }
    }

    /// The levels `N` of a type `Logic<N>`, `None` where `N` is not known yet. The caller knows `ty` is the `Logic` of `std`.
    pub(crate) fn levels_of(ty: &CheckedType) -> Option<u64> {
        let CheckedType::Struct(nominal) = ty else { return None };
        match nominal.arguments.first() {
            Some(GenericValue::Const(ConstTerm::Value(width))) => u64::try_from(*width).ok(),
            _ => None,
        }
    }

    /// The text of a host, trimmed, as a pattern of exactly `width` levels: the character that is no level, then the length that is
    /// not `width`, is the fault.
    pub fn parse_with_width(text: &str, width: u32) -> Result<LogicPattern, PatternFault> {
        let pattern = LogicPattern::parse(text.trim()).map_err(PatternFault::Character)?;
        if pattern.width() != width as usize {
            return Err(PatternFault::Length(pattern.width()));
        }
        Ok(pattern)
    }

    /// The bytes of a `Logic<N>` pin holding this pattern, whose two planes are `plane` bytes each: `binary` then `value`, level
    /// `k` at bit `k` of its plane, little-endian.
    pub fn bytes(&self, plane: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; 2 * plane];
        for (position, level) in self.levels.iter().rev().enumerate() {
            let (binary, value) = match level {
                PatternLevel::Zero => (true, false),
                PatternLevel::One => (true, true),
                PatternLevel::HighImpedance => (false, true),
                PatternLevel::Unknown => (false, false),
            };
            let (byte, bit) = (position / 8, position % 8);
            bytes[byte] |= u8::from(binary) << bit;
            bytes[plane + byte] |= u8::from(value) << bit;
        }
        bytes
    }

    /// How many levels the pattern names.
    pub fn width(&self) -> usize {
        self.levels.len()
    }

    /// The bit of level `k` (0 is the lowest) as a mask, with the level's character: the pattern lists the highest first.
    fn levels_from_lowest(&self) -> impl Iterator<Item = (u32, PatternLevel)> + '_ {
        self.levels.iter().rev().enumerate().map(|(k, level)| (k as u32, *level))
    }

    /// The planes `(binary, value)` of the `Logic` the pattern names (§22.1.1): `0` is `(1, 0)`, `1` is `(1, 1)`, X is
    /// `(0, 0)` and Z is `(0, 1)`.
    pub(crate) fn planes(&self) -> (u128, u128) {
        let (mut binary, mut value) = (0u128, 0u128);
        for (k, level) in self.levels_from_lowest() {
            let (b, v) = match level {
                PatternLevel::Zero => (1, 0),
                PatternLevel::One => (1, 1),
                PatternLevel::Unknown => (0, 0),
                PatternLevel::HighImpedance => (0, 1),
            };
            binary |= b << k;
            value |= v << k;
        }
        (binary, value)
    }

    /// The masks `matches_bits` compares: `0`, `1` and `z` name one state each, `x` matches any.
    pub(crate) fn masks(&self) -> PatternMasks {
        let mut masks = PatternMasks { binary_mask: 0, binary_wanted: 0, value_mask: 0, value_wanted: 0 };
        for (k, level) in self.levels_from_lowest() {
            let Some((b, v)) = (match level {
                PatternLevel::Zero => Some((1u128, 0u128)),
                PatternLevel::One => Some((1, 1)),
                PatternLevel::HighImpedance => Some((0, 1)),
                PatternLevel::Unknown => None,
            }) else {
                continue;
            };
            masks.binary_mask |= 1 << k;
            masks.value_mask |= 1 << k;
            masks.binary_wanted |= b << k;
            masks.value_wanted |= v << k;
        }
        masks
    }
}
