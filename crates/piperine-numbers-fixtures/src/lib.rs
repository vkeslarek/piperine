//! What the number tests of `piperine-numbers` and `piperine-parity` check against, apart from the devices: an exact
//! oracle and a generator of operands. A dev-only crate: no product crate depends on it.
//!
//! - `exact`: `ExactRational`, rational arithmetic the numeric oracles compare against; `oracle`: `ExactOracle` over it.
//! - `pi`: `PiMultiples`, `180 / pi` and `pi / 180` rounded to a format.
//! - `random`: `ShiftGenerator`, the deterministic generator of the numeric tests.
//! - `half_oracle`: `HalfOracle`, the `f16` transcendentals against the `f128` library, over all inputs or a sample.
//!
//! Data path: `ExactRational` → `ExactOracle` (the value a test compares with), beside the operands of a `ShiftGenerator`.

#![deny(missing_docs)]

pub mod exact;
pub mod half_oracle;
pub mod oracle;
pub mod pi;
pub mod random;
