//! The runtime source: the few types generated code needs and Rust lacks. Each file is a module
//! of this crate, so its unit tests run under `cargo test` with no `rustc` call, and is embedded
//! as text to be written into every cache entry as `runtime.rs` (and, for a design with digital
//! forms, the files beside it).

pub mod array;
pub mod commits;
pub mod control;
pub mod fused;
pub mod pin;
pub mod integer;
pub mod real;
pub mod numbers;
pub mod table;
pub mod tables;
pub mod widths;
#[cfg(test)]
mod panic_text;

/// The text of `runtime/real.rs`, as generated code compiles it.
pub const REAL: &str = include_str!("runtime/real.rs");
/// The text of `runtime/integer.rs`, as generated code compiles it.
pub const INT: &str = include_str!("runtime/integer.rs");
/// The text of `runtime/array.rs`, as generated code compiles it.
pub const ARRAY: &str = include_str!("runtime/array.rs");
/// The text of `runtime/commits.rs`, as generated code compiles it.
pub const COMMITS: &str = include_str!("runtime/commits.rs");
/// The text of `runtime/fused.rs`, as the generated code of a fused unit compiles it.
pub const FUSED: &str = include_str!("runtime/fused.rs");
/// The text of `runtime/control.rs`, as generated code compiles it.
pub const CONTROL: &str = include_str!("runtime/control.rs");
/// The text of `runtime/pin.rs`, as generated code compiles it.
pub const PIN: &str = include_str!("runtime/pin.rs");
/// The text of `runtime/table.rs`, as generated code compiles it.
pub const TABLE: &str = include_str!("runtime/table.rs");
/// The text of `runtime/tables.rs`, the readers of the library's table file, as every design compiles it: inline, as
/// the module `tables` of its root `runtime.rs`, so the files of an entry are what they were.
pub const TABLES: &str = include_str!("runtime/tables.rs");

/// The files of `piperine-numbers`, as `runtime/numbers/<file>.rs`: embedded verbatim, so a design's runtime holds the
/// one implementation of every operation that elaboration, the host and the generated code share.
pub const NUMBER_FILES: [(&str, &str); 14] = [
    ("runtime/numbers/arithmetic.rs", include_str!("../../piperine-numbers/src/arithmetic.rs")),
    ("runtime/numbers/constants.rs", include_str!("../../piperine-numbers/src/constants.rs")),
    ("runtime/numbers/convert.rs", include_str!("../../piperine-numbers/src/convert.rs")),
    ("runtime/numbers/decimal.rs", include_str!("../../piperine-numbers/src/decimal.rs")),
    ("runtime/numbers/elementary.rs", include_str!("../../piperine-numbers/src/elementary.rs")),
    ("runtime/numbers/format.rs", include_str!("../../piperine-numbers/src/format.rs")),
    ("runtime/numbers/half.rs", include_str!("../../piperine-numbers/src/half.rs")),
    ("runtime/numbers/limbs.rs", include_str!("../../piperine-numbers/src/limbs.rs")),
    ("runtime/numbers/power.rs", include_str!("../../piperine-numbers/src/power.rs")),
    ("runtime/numbers/precision.rs", include_str!("../../piperine-numbers/src/precision.rs")),
    ("runtime/numbers/quad.rs", include_str!("../../piperine-numbers/src/quad.rs")),
    ("runtime/numbers/reduction.rs", include_str!("../../piperine-numbers/src/reduction.rs")),
    ("runtime/numbers/wide.rs", include_str!("../../piperine-numbers/src/wide.rs")),
    ("runtime/numbers/ziv.rs", include_str!("../../piperine-numbers/src/ziv.rs")),
];
/// The text of `runtime/widths.rs`, as generated code compiles it.
pub const WIDTHS: &str = include_str!("runtime/widths.rs");

/// The `runtime.rs` of a design with digital forms: the files as its modules, their names
/// re-exported, so generated code spells `runtime::RuntimeReal`, `runtime::UnsignedInteger`, `runtime::Carried` whatever file
/// each is in.
const ROOT: &str = "\
//! The runtime of a design with digital forms: reals and their derivatives (real.rs), integers
//! that wrap at their width (integer.rs), the types a pin carries (pin.rs), raising a panic and the
//! bounds of a model's own values (control.rs), the commits of a reaction (commits.rs), the
//! interpolant of a `table_model` (table.rs) and, inline below, the readers of the library's table file.

pub mod array;
pub mod commits;
pub mod control;
pub mod pin;
pub mod integer;
pub mod real;
pub mod table;

pub use array::{CarrierArray, ElementIndex};
pub use commits::Commits;
pub use control::{ControlDepth, ControlIndex, Panic, Trips};
pub use pin::{Carried, LevelWords};
pub use integer::{Integer, UnsignedInteger, Unwrap};
pub use real::{RealDual, RuntimeReal};
pub use table::TableModel;
";

/// The lines the root `runtime.rs` gains when the design uses a number width.
const NUMBERS_FORMS: &str = "\
pub mod numbers;
pub mod widths;

pub use numbers::half::Float16;
pub use numbers::quad::Float128;
pub use numbers::wide::{WideInteger, WideUnsignedInteger};
pub use widths::{Convert, FloatRepr, IntegerRepr};
";

/// The lines the root `runtime.rs` gains when the library holds a fused unit.
const FUSED_FORMS: &str = "\
pub mod fused;

pub use fused::{BlockPlace, ChangeMemo, ChangePlace, DefinitionReplay, FlatState, FusedGuard, FusedScratch, LaterPass, LaterPlaces, MemberCommits, OutputPlace, PassGroups, RegisterSlot, TrackedRange, TriggerPlace, UnitPlaces};
";

/// The generated `runtime/numbers.rs`: the library's files as its modules.
const NUMBERS_ROOT: &str = "\
//! The numeric library (`piperine-numbers`), embedded verbatim: integers of any width, `f16` and `f128`.

pub mod arithmetic;
pub mod constants;
pub mod convert;
pub mod decimal;
pub mod elementary;
pub mod format;
pub mod half;
pub mod limbs;
pub mod power;
pub mod precision;
pub mod quad;
pub mod reduction;
pub mod wide;
pub mod ziv;
";

/// The forms of a design that decide which runtime files it gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuntimeForms {
    /// A digital form, a loop, a carried param, a table or a derive: the files of `runtime` and not `real.rs` alone.
    pub digital: bool,
    /// A number width (`f32`, `f16`, `f128` or an integer wider than 64 bits): `runtime/numbers/*.rs` and `runtime/widths.rs` are added.
    pub numbers: bool,
    /// A fused unit in the library: `runtime/fused.rs` is added.
    pub fused: bool,
}

/// The files a design's cache entry holds as its runtime.
#[derive(Debug)]
pub struct Runtime;

impl Runtime {
    /// The runtime files of a design, `(path under the entry, text)`, the root `runtime.rs` first. A
    /// design with no digital form gets `real.rs` and the readers of the table file as `runtime.rs`, one file.
    pub fn files(digital: bool) -> Vec<(&'static str, &'static str)> {
        Self::files_for(RuntimeForms { digital, numbers: false, fused: false })
    }

    /// The root `runtime.rs` of a design with digital forms: `ROOT`, then the lines of `NUMBERS_FORMS` with a number
    /// width and those of `FUSED_FORMS` with a fused unit, then the module of the table file's readers.
    fn root(numbers: bool, fused: bool) -> &'static str {
        static TEXTS: std::sync::OnceLock<[String; 4]> = std::sync::OnceLock::new();
        let tables = Self::tables_module();
        let texts = TEXTS.get_or_init(|| {
            [format!("{ROOT}{tables}"), format!("{ROOT}\n{NUMBERS_FORMS}{tables}"), format!("{ROOT}\n{FUSED_FORMS}{tables}"), format!("{ROOT}\n{NUMBERS_FORMS}\n{FUSED_FORMS}{tables}")]
        });
        match (numbers, fused) {
            (false, false) => &texts[0],
            (true, false) => &texts[1],
            (false, true) => &texts[2],
            (true, true) => &texts[3],
        }
    }

    /// The `runtime.rs` of an analog-only design: `real.rs`, then the module of the table file's readers.
    fn analog_root() -> &'static str {
        static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| format!("{REAL}{}", Self::tables_module()))
    }

    /// The module `tables` (`runtime/tables.rs`) inline, and the name the library opens its table file with.
    fn tables_module() -> &'static str {
        static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| format!("\n/// The readers of the library's table file (`tables.bin`).\npub mod tables {{\n{TABLES}}}\n\npub use tables::{{LibraryTables, UnitRows}};\n"))
    }

    /// The runtime files of a design with the forms `forms`. A design with a number width gets the
    /// files of a digital design plus `runtime/numbers.rs`, `runtime/numbers/*.rs` and `runtime/widths.rs`, a library with
    /// a fused unit `runtime/fused.rs`, each with a root that re-exports them; every root holds the readers of the table
    /// file inline.
    pub fn files_for(forms: RuntimeForms) -> Vec<(&'static str, &'static str)> {
        if !(forms.digital || forms.numbers || forms.fused) {
            return vec![("runtime.rs", Self::analog_root())];
        }
        let mut files = vec![("runtime.rs", Self::root(forms.numbers, forms.fused))];
        files.extend([("runtime/real.rs", REAL), ("runtime/integer.rs", INT), ("runtime/pin.rs", PIN), ("runtime/control.rs", CONTROL), ("runtime/commits.rs", COMMITS), ("runtime/array.rs", ARRAY), ("runtime/table.rs", TABLE)]);
        if forms.numbers {
            files.push(("runtime/numbers.rs", NUMBERS_ROOT));
            files.extend(NUMBER_FILES);
            files.push(("runtime/widths.rs", WIDTHS));
        }
        if forms.fused {
            files.push(("runtime/fused.rs", FUSED));
        }
        files
    }
}
