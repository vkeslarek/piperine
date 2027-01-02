//! The runtime source: the few types generated code needs and Rust lacks. Each file is a module
//! of this crate, so its unit tests run under `cargo test` with no `rustc` call, and is embedded
//! as text: written into every cache entry, `runtime.rs` and the files beside it, the same for
//! every design, and built once per cache as the `rlib` `piperine_runtime` every design links
//! (`Runtime::write_crate`).

pub mod array;
pub mod commits;
pub mod control;
pub mod float_width;
pub mod fused;
pub mod pin;
pub mod prepared;
pub mod integer;
pub mod real;
pub mod shape_table;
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
/// The text of `runtime/prepared.rs`, as generated code compiles it.
pub const PREPARED: &str = include_str!("runtime/prepared.rs");
/// The text of `runtime/table.rs`, as generated code compiles it.
pub const TABLE: &str = include_str!("runtime/table.rs");
/// The text of `runtime/tables.rs`, the readers of the library's table file, as every design compiles it: inline, as
/// the module `tables` of its root `runtime.rs`, so the files of an entry are what they were.
pub const TABLES: &str = include_str!("runtime/tables.rs");

/// The text of `runtime/shape_table.rs`, the reader of a shape's rows.
pub const SHAPE_TABLE: &str = include_str!("runtime/shape_table.rs");

/// The files of `piperine-numbers`, as `runtime/numbers/<file>.rs`: embedded verbatim, so a design's runtime holds the
/// one implementation of every operation that elaboration, the host and the generated code share.
pub const NUMBER_FILES: [(&str, &str); 15] = [
    ("runtime/numbers/arithmetic.rs", include_str!("../../piperine-numbers/src/arithmetic.rs")),
    ("runtime/numbers/constants.rs", include_str!("../../piperine-numbers/src/constants.rs")),
    ("runtime/numbers/convert.rs", include_str!("../../piperine-numbers/src/convert.rs")),
    ("runtime/numbers/decimal.rs", include_str!("../../piperine-numbers/src/decimal.rs")),
    ("runtime/numbers/elementary.rs", include_str!("../../piperine-numbers/src/elementary.rs")),
    ("runtime/numbers/format.rs", include_str!("../../piperine-numbers/src/format.rs")),
    ("runtime/numbers/half.rs", include_str!("../../piperine-numbers/src/half.rs")),
    ("runtime/numbers/interpolant.rs", include_str!("../../piperine-numbers/src/interpolant.rs")),
    ("runtime/numbers/limbs.rs", include_str!("../../piperine-numbers/src/limbs.rs")),
    ("runtime/numbers/power.rs", include_str!("../../piperine-numbers/src/power.rs")),
    ("runtime/numbers/precision.rs", include_str!("../../piperine-numbers/src/precision.rs")),
    ("runtime/numbers/quad.rs", include_str!("../../piperine-numbers/src/quad.rs")),
    ("runtime/numbers/reduction.rs", include_str!("../../piperine-numbers/src/reduction.rs")),
    ("runtime/numbers/wide.rs", include_str!("../../piperine-numbers/src/wide.rs")),
    ("runtime/numbers/ziv.rs", include_str!("../../piperine-numbers/src/ziv.rs")),
];
/// The text of `runtime/float_width.rs`, as generated code compiles it.
pub const FLOAT_WIDTH: &str = include_str!("runtime/float_width.rs");
/// The text of `runtime/widths.rs`, as generated code compiles it.
pub const WIDTHS: &str = include_str!("runtime/widths.rs");

/// The first lines of the root `runtime.rs`: the files as its modules, their names
/// re-exported, so generated code spells `runtime::RuntimeReal`, `runtime::UnsignedInteger`, `runtime::Carried` whatever file
/// each is in.
const ROOT: &str = "\
//! The runtime of every design: reals and their derivatives (real.rs), integers
//! that wrap at their width (integer.rs), the types a pin carries (pin.rs), raising a panic and the
//! bounds of a model's own values (control.rs), the values the params alone give (prepared.rs), the commits of a reaction (commits.rs), the
//! interpolant of a `table_model` (table.rs), the rows of a shape (shape_table.rs) and, inline below, the readers of the library's table file.

pub mod array;
pub mod commits;
pub mod control;
pub mod pin;
pub mod prepared;
pub mod integer;
pub mod real;
pub mod shape_table;
pub mod table;

pub use array::{CarrierArray, ElementIndex};
pub use commits::{Commits, SharedCommits, TimerClock};
pub use control::{ControlDepth, ControlIndex, Panic, Trips};
pub use pin::{Carried, LevelWords};
pub use prepared::{Attempt, HeldReads, PreparedFaults, PreparedPin, PreparedStop};
pub use integer::{Integer, UnsignedInteger};
pub use real::{RealDual, RuntimeReal};
pub use table::TableModel;
";

/// The lines of the root `runtime.rs` that re-export the number widths.
const NUMBERS_FORMS: &str = "\
pub mod float_width;
pub mod numbers;
pub mod widths;

pub use float_width::{FloatFunction, FloatOperation, PlainFloat, WidthDual, WidthReal};
pub use numbers::half::Float16;
pub use numbers::quad::Float128;
pub use numbers::wide::{WideInteger, WideUnsignedInteger};
pub use widths::{Convert, FloatRepr, IndexPosition, IntegerRepr};
";

/// The lines of the root `runtime.rs` that re-export the fused units' state.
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
pub mod interpolant;
pub mod limbs;
pub mod power;
pub mod precision;
pub mod quad;
pub mod reduction;
pub mod wide;
pub mod ziv;
";

/// The files a design's cache entry holds as its runtime.
#[derive(Debug)]
pub struct Runtime;

impl Runtime {
    /// The runtime files of every design, `(path under the entry, text)`, the root `runtime.rs` first: the whole runtime,
    /// whatever forms the design holds, so no printed form can name a part of it the design was not given (an enum payload's
    /// `runtime::Panic`). The same files for every design, so they cost one cache key.
    pub fn files() -> Vec<(&'static str, &'static str)> {
        let mut files = vec![("runtime.rs", Self::root())];
        files.extend([("runtime/real.rs", REAL), ("runtime/integer.rs", INT), ("runtime/pin.rs", PIN), ("runtime/control.rs", CONTROL), ("runtime/commits.rs", COMMITS), ("runtime/array.rs", ARRAY), ("runtime/table.rs", TABLE), ("runtime/prepared.rs", PREPARED), ("runtime/shape_table.rs", SHAPE_TABLE)]);
        files.push(("runtime/numbers.rs", NUMBERS_ROOT));
        files.extend(NUMBER_FILES);
        files.push(("runtime/widths.rs", WIDTHS));
        files.push(("runtime/float_width.rs", FLOAT_WIDTH));
        files.push(("runtime/fused.rs", FUSED));
        files
    }

    /// The crate root of the runtime's `rlib` under the directory [`Runtime::write_crate`] writes.
    pub const CRATE_ROOT: &'static str = "runtime/mod.rs";

    /// Writes the runtime as the crate `piperine_runtime` into `dir`: every file of [`Runtime::files`], the root at
    /// [`Runtime::CRATE_ROOT`] with the module `tuples`, whose text is `tuples`.
    pub fn write_crate(dir: &std::path::Path, tuples: &str) -> std::io::Result<()> {
        for (path, text) in Self::files().into_iter().skip(1) {
            let file = dir.join(path);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(file, text)?;
        }
        std::fs::write(dir.join(Self::CRATE_ROOT), format!("{}\npub mod tuples;\n", Self::root()))?;
        std::fs::write(dir.join(Self::TUPLES), tuples)
    }

    /// The path of the module `tuples`, one design's own part of the runtime.
    pub const TUPLES: &'static str = "runtime/tuples.rs";

    /// The root `runtime.rs`: `ROOT`, then the lines of `NUMBERS_FORMS` and of `FUSED_FORMS`, then the module of the table
    /// file's readers.
    fn root() -> &'static str {
        static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| format!("{ROOT}\n{NUMBERS_FORMS}\n{FUSED_FORMS}{}", Self::tables_module()))
    }

    /// The module `tables` (`runtime/tables.rs`) inline, and the name the library opens its table file with.
    fn tables_module() -> &'static str {
        static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| format!("\n/// The readers of the library's table file (`tables.bin`).\npub mod tables {{\n{TABLES}}}\n\npub use tables::{{LibraryTables, UnitRows}};\n"))
    }
}
