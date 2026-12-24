//! The hand-built IR bodies the test suites of the IR's consumers share, one type per design. A dev-only
//! crate: no product crate depends on it, and no body is built twice (`repeated_type_names` holds this crate
//! too). Every body is made through `IrBuilder`, with the types its MSL source gives it written out at each
//! node: the fixture states the types, `Ir::check` judges them.
//!
//! - `devices`: the five device bodies of `tests/e2e/twins/devices.msl`, the functions they call and the
//!   divider design, with `ExpressionBuilder` (the expression builder whose types follow the operator).
//! - `digital`: the digital and mixed bodies of the buck slice (`Buck`), with `DigitalExpressionBuilder` (the
//!   expression builder whose every node takes its type from the caller) and `ValueAliases` (the value types of
//!   the source, by their aliases).
//! - `mixed_design`: `TopDesign`, the top instance a hand-built mixed design is placed under.
//! - `single_body`: `Alone`, a body (or the builder's bodies) placed under an empty `Top`, checked.
//! - `circuits`: the M1 circuits over the device bodies (the divider, a diode behind a source, two RC low-passes).
//! - `sources`: `RustSources`, the source text of a crate under test, for the static checks over it.
//! - `operators`: the body `Op(a)` of the analog-operator tests (`Operators`); `structure`: the bodies of the
//!   analog-structure tests (`Switching`, `ParamEvents`).
//! - `live_defaults`: the bodies whose defaults read params no elaboration fixes (`LiveDefaults`).
//! - `live_starts`: a body whose carriers start at values its params hold (`LiveStarts`).
//!
//! Data path: `IrBuilder` (the body written with its types) → `Alone` (placed under an empty top and checked) → `Ir`.

#![deny(missing_docs)]

pub mod single_body;
pub mod circuits;
pub mod devices;
pub mod digital;
pub mod live_defaults;
pub mod live_starts;
pub mod mixed_design;
pub mod operators;
pub mod sources;
pub mod structure;
