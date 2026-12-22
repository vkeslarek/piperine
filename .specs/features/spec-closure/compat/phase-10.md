# Phase 10 census (T394, COMPAT-01)

Phase 10 (10a T394 to T403, 10b T404 to T416) delivers CORE-01 to CORE-05. The ledger
(`crates/piperine-language/tests/support/compat_ledger.tsv`) has three rows of this phase: `behaves-otherwise 10a` (the
results that move because a defect is fixed), `refused-after 10b` (hand-written devices) and `behaves-otherwise 10b` (a single
root file named by a keyword). The census reads the tasks against the tests of the branch the phase started from (`4cad4106e`).

## Tests whose outcome changes, with their row

| Test | Task | Row | What changes |
| --- | --- | --- | --- |
| `crates/piperine-solver/tests/protocol/protocol_operating_point.rs::a_settle_commit_of_a_dc_point_lands_at_the_next_point` | T400 | 10a | the second point of the sweep continues the discrete side where it called `start` again |
| `crates/piperine-api/tests/params/options.rs::maxrounds_bounds_the_operating_point` | T402 | 10a | its driver is `on at(0.0)` in an `op`, which arms nothing now; re-pinned on `on init()` with the same two rounds (`maxmicro_bounds_an_instant` moves its `at(0.0)` to `init()` the same way) |
| `crates/piperine-plan/tests/shape/amended_shape.rs::an_at_event_is_a_pin_an_arming_reaction_and_a_replace_statement` | T402 | 10a | the arming reaction also reads the `analysis:tran` pin |
| `crates/piperine-digital-solver/tests/engine/queue.rs::commits_apply_in_made_statement_call_order`, `::transport_removes_later_commits_of_the_same_statement_only` | T398 | 10a | at one instant the writing reaction orders before the statement index |
| `crates/piperine-solver/tests/transient/transient_reentry.rs::an_off_grid_reentry_reaches_a_stop_within_the_next_tick_once` | T403 | 10a | the last time is the stop rounded to the nearest tick, not the stop |
| `crates/piperine-solver/tests/protocol/protocol_transient.rs::a_resume_off_the_grid_steps_on_from_its_tick` | T403 | 10a | the third case's stop rounds to the next tick; re-pinned on a stop that rounds back |
| `crates/piperine-solver/tests/transient/transient_reentry.rs::the_reentry_fixture_rc_captured_at_tau` (helper of the two re-entry tests) | T403 | 10a | the capture run ends at tick 1591549431, the stop rounded, not at tau |
| `crates/piperine-solver/tests/abi_devices/abi_tran.rs::a_stop_off_the_tick_grid_is_reached_once_by_an_integrating_step`, `::the_cap_still_bounds_a_step_the_stop_snap_would_stretch`, `::the_stop_is_reached_bit_exactly_and_recorded_once` | T403 | 10a | an off-grid stop ends at the nearest tick |
| `crates/piperine-api/tests/session/session.rs::a_refused_text_is_named_as_the_user_wrote_it` | T406 | 10b | a `set` of a param no pin holds is accepted (the name is kept for the proofs that cite it) |
| `crates/piperine-cli/tests/commands/commands.rs::a_dc_run_of_a_design_with_records_is_refused_never_passed` and `tests/book/cli.rs::a_dc_run_of_a_design_that_writes_records_is_p0010` | T415 | 10b | a `dc` sweep delivers its records (CORE-05 AC 3); the names are kept, the proofs cite them; the fixture `dc_require` requires on `settle`, since `at` is not armed in a timeless analysis (CD-9), which T402 left unadjusted |
| `crates/piperine-abi/tests/thunks/thunks.rs::a_device_that_only_evaluates_reacts_and_continues` | T411 | 10b | the default `react` answers `FAULT`; the name is kept, the proofs cite it |
| the unit tests of `crates/piperine-api/src/request.rs` that pin `RUN_KEYS.len()`, and `crates/piperine-cli/src/cli.rs::every_run_key_has_its_flag` | T407 | 10b | two run keys more: `ttol`, `dt_min` |
| `crates/piperine-language/tests/pom/design.rs` (the `mod.msl` cycle test) | T408 | 10b | the stem `mod` no longer reports `E0171` |
| `crates/piperine-language/tests/pom/crates.rs::a_reserved_root_file_stem_is_reported_and_never_names_std` | T408 | 10b | the same: no `E0171`, the crate is `<stem>_` |

## Tests whose numbers stay and whose path changes

| Test | Task | What changes |
| --- | --- | --- |
| `crates/piperine-solver/tests/transient/operating_point.rs` (the mixed loop) | T399 | `code = not q` is a definition, settled before the first solve: the loop takes two rounds where it took three; every asserted value and count stays |
| `crates/piperine-solver/tests/host/session_bounds.rs::an_operating_point_past_max_rounds_fails_naming_the_bound` | T399 | the same loop: two rounds, so `max_rounds = 1` still fails |
| `crates/piperine-api/tests/params/options.rs::resolution_rounds_an_at_to_its_tick` | T401 | with a resolution of 1 us the steps land on the ticks; the record time stays |

## Not a change

No other test of the head was found to change in 10a: no test outside `maxrounds_bounds_the_operating_point` arms `at` in an
analysis without time (`session/bindings.rs` runs `on at(0.0)` in a transient), and no listing of the Book does.
