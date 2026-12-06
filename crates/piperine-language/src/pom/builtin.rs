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
    /// A primitive type or type family.
    Type,
    /// A built-in trait bound.
    Trait,
    /// A built-in carrier method.
    Method,
    /// A reference node of the language: `gnd`.
    Node,
}

/// What a row of [`BUILTINS`] is to the checker and the elaborator: the one place a primitive, a family, a bound, `gnd` or a
/// carrier method is told from another, so that no reader of the table asks for a spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinRole {
    /// `uN`: the unsigned integer of each width 1 to 128.
    SizedUnsigned,
    /// `iN`: the signed integer of each width 1 to 128.
    SizedSigned,
    /// `fN`: the float of width 16, 32, 64 or 128.
    SizedFloat,
    /// `bool`.
    Bool,
    /// `usize`, `UInt<64>` (§1 Resolution).
    Usize,
    /// `isize`, `Int<64>` (§1 Resolution).
    Isize,
    /// `UInt`, written with its width: `UInt<N>`.
    UnsignedFamily,
    /// `Int`, written with its width: `Int<N>`.
    SignedFamily,
    /// `Float`, written with its width: `Float<N>`.
    FloatFamily,
    /// `Event` (§13).
    Event,
    /// `str` (§1.2.9).
    Str,
    /// The bound `Nature` (§4).
    NatureBound,
    /// The bound `Fn` (§3).
    FnBound,
    /// `gnd` (§6).
    Ground,
    /// A method of a carrier.
    Carrier(CarrierMethod),
}

/// One row of [`BUILTINS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinInfo {
    /// The spelling; `uN`, `iN` and `fN` stand for every width of the family.
    pub name: &'static str,
    /// The category of built-in name.
    pub kind: BuiltinKind,
    /// What the row is, which the readers of the table match instead of the spelling.
    pub role: BuiltinRole,
    /// The spec section that defines it.
    pub section: &'static str,
}

impl BuiltinInfo {
    /// Builds a table entry linking a builtin spelling and role to its specification section.
    const fn new(name: &'static str, kind: BuiltinKind, role: BuiltinRole, section: &'static str) -> BuiltinInfo {
        BuiltinInfo { name, kind, role, section }
    }
}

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
        let role = match self {
            NumberFamily::Unsigned => BuiltinRole::UnsignedFamily,
            NumberFamily::Signed => BuiltinRole::SignedFamily,
            NumberFamily::Float => BuiltinRole::FloatFamily,
        };
        BuiltinRole::row(role).name
    }
}

impl BuiltinRole {
    /// The table index of the row with this role.
    fn index(self) -> usize {
        BUILTINS.iter().position(|info| info.role == self).unwrap_or_else(|| unreachable!("every role has a row in `BUILTINS`: {self:?}"))
    }

    /// The row with this role.
    fn row(self) -> &'static BuiltinInfo {
        &BUILTINS[self.index()]
    }
}

/// Builtin names, roles and specification references used during resolution.
pub const BUILTINS: &[BuiltinInfo] = &[
    BuiltinInfo::new("uN", BuiltinKind::Type, BuiltinRole::SizedUnsigned, "§1"),
    BuiltinInfo::new("iN", BuiltinKind::Type, BuiltinRole::SizedSigned, "§1"),
    BuiltinInfo::new("fN", BuiltinKind::Type, BuiltinRole::SizedFloat, "§1"),
    BuiltinInfo::new("bool", BuiltinKind::Type, BuiltinRole::Bool, "§1"),
    BuiltinInfo::new("usize", BuiltinKind::Type, BuiltinRole::Usize, "§1"),
    BuiltinInfo::new("isize", BuiltinKind::Type, BuiltinRole::Isize, "§1"),
    BuiltinInfo::new("UInt", BuiltinKind::Type, BuiltinRole::UnsignedFamily, "§1"),
    BuiltinInfo::new("Int", BuiltinKind::Type, BuiltinRole::SignedFamily, "§1"),
    BuiltinInfo::new("Float", BuiltinKind::Type, BuiltinRole::FloatFamily, "§1"),
    BuiltinInfo::new("Event", BuiltinKind::Type, BuiltinRole::Event, "§13"),
    BuiltinInfo::new("Nature", BuiltinKind::Trait, BuiltinRole::NatureBound, "§4"),
    BuiltinInfo::new("Fn", BuiltinKind::Trait, BuiltinRole::FnBound, "§3"),
    BuiltinInfo::new("str", BuiltinKind::Type, BuiltinRole::Str, "§1"),
    BuiltinInfo::new("gnd", BuiltinKind::Node, BuiltinRole::Ground, "§6"),
    // The four carrier methods stay rows, for the reason in design.md "Decisions of T108" and "Decisions of T112": a
    // method is found by the type of its receiver's value (§3.7.8), and these four are methods of what the receiver is
    // declared as, not of its type: `changed` and `prev` of a carrier of any nature, of a param and of an element of an
    // array of carriers (a local of the same type has neither), `inflow` of a node port and `others` of a resolved
    // carrier. No bound or `impl` of the language ranges over the kinds of declaration, so `std` cannot declare them;
    // the rows are listed for the user's review at T155.
    BuiltinInfo::new("changed", BuiltinKind::Method, BuiltinRole::Carrier(CarrierMethod::Changed), "§14.9"),
    BuiltinInfo::new("prev", BuiltinKind::Method, BuiltinRole::Carrier(CarrierMethod::Previous), "§14.12"),
    BuiltinInfo::new("others", BuiltinKind::Method, BuiltinRole::Carrier(CarrierMethod::Others), "§14.12"),
    BuiltinInfo::new("inflow", BuiltinKind::Method, BuiltinRole::Carrier(CarrierMethod::Inflow), "§14.1"),
];

/// An entry of the built-in table. The low byte is the row of [`BUILTINS`];
/// the high byte is the width of a `uN`, `iN` or `fN` type (0 otherwise).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BuiltinId(pub u16);

impl BuiltinId {
    /// Packs a table row and optional sized-type width into an identifier.
    fn new(row: usize, width: u8) -> BuiltinId {
        BuiltinId(row as u16 | (u16::from(width) << 8))
    }

    /// The table row; for a sized type, the row of its family.
    pub fn info(self) -> &'static BuiltinInfo {
        &BUILTINS[usize::from(self.0 & 0xff).min(BUILTINS.len() - 1)]
    }

    /// What the entry is: its row's role.
    pub fn role(self) -> BuiltinRole {
        self.info().role
    }

    /// The family this entry is when it is `UInt`, `Int` or `Float`, the names written with a width argument.
    pub fn number_family(self) -> Option<NumberFamily> {
        match self.role() {
            BuiltinRole::UnsignedFamily => Some(NumberFamily::Unsigned),
            BuiltinRole::SignedFamily => Some(NumberFamily::Signed),
            BuiltinRole::FloatFamily => Some(NumberFamily::Float),
            _ => None,
        }
    }

    /// The carrier method this entry is when it is one of the four method rows.
    pub fn carrier_method(self) -> Option<CarrierMethod> {
        match self.role() {
            BuiltinRole::Carrier(method) => Some(method),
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

impl BuiltinId {
    /// The entry named `name`, if any. Method rows are not names: they are
    /// reached only as members (`method_named`).
    pub fn named(name: &str) -> Option<BuiltinId> {
        if let Some(id) = Self::sized(name) {
            return Some(id);
        }
        let row = BUILTINS.iter().position(|b| b.name == name && b.kind != BuiltinKind::Method)?;
        // The family rows `uN`, `iN`, `fN` are spellings of no name.
        if matches!(BUILTINS[row].role, BuiltinRole::SizedUnsigned | BuiltinRole::SizedSigned | BuiltinRole::SizedFloat) {
            return None;
        }
        Some(BuiltinId::new(row, 0))
    }

    /// The method row named `name` (`prev`, `others`, `inflow`, `changed`).
    pub fn method_named(name: &str) -> Option<BuiltinId> {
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
            b'u' if (1..=128).contains(&width) => Some(BuiltinId::new(BuiltinRole::SizedUnsigned.index(), width as u8)),
            b'i' if (1..=128).contains(&width) => Some(BuiltinId::new(BuiltinRole::SizedSigned.index(), width as u8)),
            b'f' if [16, 32, 64, 128].contains(&width) => Some(BuiltinId::new(BuiltinRole::SizedFloat.index(), width as u8)),
            _ => None,
        }
    }
}
