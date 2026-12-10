//! Scope: every `f16` transcendental of `piperine-numbers` is correctly rounded over all 65 536 inputs, `powi` with
//! exponents -4 to 4 over all of them, and `atan2` and `powf` over every pair of special values and `2^20` random
//! pairs, against the `f128` library rounded to `f16`. On demand (`test = false`): it takes 27 minutes of processor
//! time, so it runs by name in a task that edits `crates/piperine-numbers` and at the close of such a feature; the
//! default run checks one input in 61 with the same oracle (`floats`, `transcendental`).

use piperine_numbers_fixtures::half_oracle::HalfOracle;

#[test]
fn every_f16_transcendental_is_correctly_rounded_over_all_inputs() {
    HalfOracle::over_all_inputs().check_every_function();
}
