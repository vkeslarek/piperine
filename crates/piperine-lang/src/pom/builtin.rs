//! The closed table of names the language provides without a declaration:
//! primitive types, the bounds `Nature` and `Fn`, `gnd` and the four carrier methods (`changed`, `prev`, `others`,
//! `inflow`; `rise` and `fall` are `std` methods). Each row's reason is a `Kept S<n>` doc comment in `std/lib.msl`
//! (S10, S13, S17), which says where its rules are. The library traits are declared in `std/traits.msl`, the core
//! functions, modules and `settle` in `std/core.msl`, the methods in `std/numbers.msl`, `std/option.msl` and
//! `std/sequences.msl`. Plain rows and plain functions; no macro.

use serde::{Deserialize, Serialize};

/// What a built-in is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuiltinKind {
    Type,
    Trait,
    Method,
    /// A reference node of the language: `gnd`.
    Node,
}

/// One row of [`BUILTINS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinInfo {
    /// The spelling; `uN`, `iN` and `fN` stand for every width of the family.
    pub name: &'static str,
    pub kind: BuiltinKind,
    /// The spec section that defines it.
    pub section: &'static str,
}

const fn row(name: &'static str, kind: BuiltinKind, section: &'static str) -> BuiltinInfo {
    BuiltinInfo { name, kind, section }
}

/// Index of the `uN`, `iN` and `fN` family rows in [`BUILTINS`].
const UINT_ROW: usize = 0;
const INT_ROW: usize = 1;
const FLOAT_ROW: usize = 2;

/// Index of the `UInt`, `Int` and `Float` rows in [`BUILTINS`]: the families written with their width as an argument.
const UINT_FAMILY_ROW: usize = 6;
const INT_FAMILY_ROW: usize = 7;
const FLOAT_FAMILY_ROW: usize = 8;

/// The four methods of a carrier that stay rows of [`BUILTINS`] (the reason is written at the rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierMethod {
    /// `changed`, §14.9.
    Changed,
    /// `prev`, §14.12.
    Previous,
    /// `others`, §14.12.
    Others,
    /// `inflow`, §14.1.
    Inflow,
}

/// Index of the four carrier method rows in [`BUILTINS`].
const CHANGED_ROW: usize = 14;
const PREVIOUS_ROW: usize = 15;
const OTHERS_ROW: usize = 16;
const INFLOW_ROW: usize = 17;

/// A family of number types written with its width as a generic argument (§1): `UInt<N>`, `Int<N>` or `Float<N>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberFamily {
    /// `UInt<N>`, the unsigned integers.
    Unsigned,
    /// `Int<N>`, the signed integers.
    Signed,
    /// `Float<N>`, the IEEE 754 floats.
    Float,
}

impl NumberFamily {
    /// The family's name as a model writes it.
    pub fn name(self) -> &'static str {
        match self {
            NumberFamily::Unsigned => BUILTINS[UINT_FAMILY_ROW].name,
            NumberFamily::Signed => BUILTINS[INT_FAMILY_ROW].name,
            NumberFamily::Float => BUILTINS[FLOAT_FAMILY_ROW].name,
        }
    }
}

pub const BUILTINS: &[BuiltinInfo] = &[
    row("uN", BuiltinKind::Type, "§1"),
    row("iN", BuiltinKind::Type, "§1"),
    row("fN", BuiltinKind::Type, "§1"),
    row("bool", BuiltinKind::Type, "§1"),
    row("usize", BuiltinKind::Type, "§1"),
    row("isize", BuiltinKind::Type, "§1"),
    row("UInt", BuiltinKind::Type, "§1"),
    row("Int", BuiltinKind::Type, "§1"),
    row("Float", BuiltinKind::Type, "§1"),
    row("Event", BuiltinKind::Type, "§13"),
    row("Nature", BuiltinKind::Trait, "§4"),
    row("Fn", BuiltinKind::Trait, "§3"),
    row("str", BuiltinKind::Type, "§1"),
    row("gnd", BuiltinKind::Node, "§6"),
    // The four carrier methods stay rows, for the reason in design.md "Decisions of T108" and "Decisions of T112": a
    // method is found by the type of its receiver's value (§3.7.8), and these four are methods of what the receiver is
    // declared as, not of its type: `changed` and `prev` of a carrier of any nature, of a param and of an element of an
    // array of carriers (a local of the same type has neither), `inflow` of a node port and `others` of a resolved
    // carrier. No bound or `impl` of the language ranges over the kinds of declaration, so `std` cannot declare them;
    // the rows are listed for the user's review at T155.
    row("changed", BuiltinKind::Method, "§14.9"),
    row("prev", BuiltinKind::Method, "§14.12"),
    row("others", BuiltinKind::Method, "§14.12"),
    row("inflow", BuiltinKind::Method, "§14.1"),
];

/// An entry of the built-in table. The low byte is the row of [`BUILTINS`];
/// the high byte is the width of a `uN`, `iN` or `fN` type (0 otherwise).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BuiltinId(pub u16);

impl BuiltinId {
    fn new(row: usize, width: u8) -> BuiltinId {
        BuiltinId(row as u16 | (u16::from(width) << 8))
    }

    /// The table row; for a sized type, the row of its family.
    pub fn info(self) -> &'static BuiltinInfo {
        &BUILTINS[usize::from(self.0 & 0xff).min(BUILTINS.len() - 1)]
    }

    /// The family this entry is when it is `UInt`, `Int` or `Float`, the names written with a width argument.
    pub fn number_family(self) -> Option<NumberFamily> {
        match usize::from(self.0) {
            UINT_FAMILY_ROW => Some(NumberFamily::Unsigned),
            INT_FAMILY_ROW => Some(NumberFamily::Signed),
            FLOAT_FAMILY_ROW => Some(NumberFamily::Float),
            _ => None,
        }
    }

    /// The carrier method this entry is when it is one of the four method rows.
    pub fn carrier_method(self) -> Option<CarrierMethod> {
        match usize::from(self.0) {
            CHANGED_ROW => Some(CarrierMethod::Changed),
            PREVIOUS_ROW => Some(CarrierMethod::Previous),
            OTHERS_ROW => Some(CarrierMethod::Others),
            INFLOW_ROW => Some(CarrierMethod::Inflow),
            _ => None,
        }
    }

    /// The width of a `uN`, `iN` or `fN` entry.
    pub fn width(self) -> Option<u8> {
        match self.0 >> 8 {
            0 => None,
            w => Some(w as u8),
        }
    }

    /// The exact spelling: `u8` for the entry the family row `uN` gives width 8.
    pub fn name(self) -> String {
        let info = self.info();
        match self.width() {
            Some(w) => format!("{}{w}", &info.name[..1]),
            None => info.name.to_string(),
        }
    }
}

/// The entry named `name`, if any. Method rows are not names: they are
/// reached only as members (`builtin_method`).
pub fn builtin(name: &str) -> Option<BuiltinId> {
    if let Some(id) = sized(name) {
        return Some(id);
    }
    let row = BUILTINS.iter().position(|b| b.name == name && b.kind != BuiltinKind::Method)?;
    // The family rows `uN`, `iN`, `fN` are spellings of no name.
    if row <= FLOAT_ROW {
        return None;
    }
    Some(BuiltinId::new(row, 0))
}

/// The method row named `name` (`prev`, `others`, `level`, `inflow`, `changed`).
pub fn builtin_method(name: &str) -> Option<BuiltinId> {
    let row = BUILTINS.iter().position(|b| b.name == name && b.kind == BuiltinKind::Method)?;
    Some(BuiltinId::new(row, 0))
}

/// `u1`..`u128`, `i1`..`i128`, `f16`/`f32`/`f64`/`f128`.
fn sized(name: &str) -> Option<BuiltinId> {
    let digits = name.get(1..)?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let width: u16 = digits.parse().ok()?;
    match name.as_bytes()[0] {
        b'u' if (1..=128).contains(&width) => Some(BuiltinId::new(UINT_ROW, width as u8)),
        b'i' if (1..=128).contains(&width) => Some(BuiltinId::new(INT_ROW, width as u8)),
        b'f' if [16, 32, 64, 128].contains(&width) => Some(BuiltinId::new(FLOAT_ROW, width as u8)),
        _ => None,
    }
}
