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
| `crates/piperine-abi/tests/thunks/factory.rs::create_goes_through_the_factory_and_validates` | T409 | 10b | a factory with an invalid default shape is refused at load; the created-shape case now declares a valid default shape and the default one has its own assertion |
| the unit tests of `crates/piperine-api/src/request.rs` that pin `RUN_KEYS.len()`, and `crates/piperine-cli/src/cli.rs::every_run_key_has_its_flag` | T407 | 10b | two run keys more: `ttol`, `dt_min` |
| `crates/piperine-language/tests/pom/design.rs` (the `mod.msl` cycle test) | T408 | 10b | the stem `mod` no longer reports `E0171` |
| `crates/piperine-language/tests/pom/crates.rs::a_reserved_root_file_stem_is_reported_and_never_names_std` | T408 | 10b | the same: no `E0171`, the crate is `<stem>_` |
| `crates/piperine-solver/tests/transient/operating_point.rs::a_mixed_loop_settles_at_its_operating_point`, `::operating_point_rounds_beyond_the_bound_are_e0506`, `tests/host/session_bounds.rs`, `tests/host/host_surface.rs::the_sink_receives_everything_in_instant_order` | T399 | 10a | the loop relied on a `cross` from the unsettled state (CD-5); its comparator now takes its level at `START` too (§16 O1, `ThresholdComparator`); two rounds where it took three |
| `crates/piperine-solver/tests/protocol/protocol_real.rs::a_clock_nothing_analog_reads_adds_no_step` | T401 | 10a | a step on whose tick an instant is due lands on the tick itself (§15 T7): a time may move by a rounding onto its own tick |
| `crates/piperine-solver/tests/protocol/protocol_epoch.rs::past_2_52_ticks_the_analog_side_is_told_small_times_since_the_epoch` | T403 | 10a | the stop is its own tick (T2), where flooring with slack rounded it one tick past the stop past 2^52 ticks |
| `crates/piperine-transpile/tests/compile/circuits.rs::a_held_node_starts_the_transient` | T403 | 10a | an off-grid stop (RC) ends at its tick |
| `crates/piperine-parity/tests/source_behavior/waveform_templates.rs::sm20_ac3_waveform_pulse_template_equals_main_sample_sample` | T401 | 10a | the step at the pulse corner (1 ns) lands on its tick exactly; later times move by at most 5e-25 s and `v(a)` at the corner is `1.0` (was one rounding short) |
| `tests/book/analog.rs::e0507_a_non_finite_contribution_is_a_run_error_naming_it` | T414 | 10b | the fixture's node `b` had no DC path, which the structural-rank check now reports first as `E0503`; `b` is given one and the assertion stays |
| `tests/book/modules.rs::the_memory_bank_of_bundle_cells_runs` | T402 | 10a | the word line was raised on `at(0n)` in an `op`, which arms nothing now; raised on `init()` |
| `tests/book/mixed_design.rs::the_buck_starts_from_the_operating_point_with_the_first_tick_applied`, `crates/piperine-cli/tests/book.rs::every_cli_listing_of_the_book_is_what_the_binary_prints` | T399 | 10a | the first solve reads the settled low-side switch, so the tick at time 0 samples vout 5.910447e-7 (was 3.959974e-5) and the buck listing's values move by at most 3.5e-4 V; with the settle before the first solve switched off the run prints the old listing |
| `crates/piperine-cli/tests/commands/cosim.rs::run_shows_the_records_of_a_cosim_design`, `::run_prints_serial_time_and_text` | T385 | 9c | the printed record carries its microstep, `+0` in each line |

## Programs the phase changes that no older test held, with the test that pins each

The two cells of the ledger that were open, `refused-after 10b` and `behaves-otherwise 10a`, name one of these tests each.

| What changes | Ledger row | Pinned by |
| --- | --- | --- |
| A hand-written device: `WHOLE_ARRAY` on `DISCRETE_PIN_CHANGED`, a second writer of a facet, a wrong `size`, an invalid default shape | `refused-after 10b` | `crates/piperine-abi/tests/contract/validate.rs::core04_ac1_device_declares_whole_array_discrete_pin_changed` |
| Commits of two reactions to one signal at one instant (CD-4) | `behaves-otherwise 10a` | `crates/piperine-transpile/tests/digital/reaction.rs::core01_ac1_two_reactions_commit_one_signal_one_instant` |
| The definitions settle before the first solve (CD-5) | the same | `crates/piperine-solver/tests/protocol/protocol_operating_point.rs::core01_ac2_operating_point_computed_definitions_settle_before_first` |
| A `dc` sweep starts the discrete side once (CD-6) | the same | `crates/piperine-solver/tests/protocol/protocol_operating_point.rs::core01_ac3_dc_sweep_runs_discrete_side_start_once` |
| The rounds and the settle phase of an operating point number their microsteps in one sequence | the same | `crates/piperine-api/tests/records/operating_points.rs::a_settle_record_of_an_operating_point_carries_its_last_microstep`, `::the_rounds_of_an_operating_point_number_their_microsteps_in_one_sequence` |
| A `finish` in an operating point lets the point complete, and no sweep follows it | the same | `crates/piperine-api/tests/records/operating_points.rs::a_finish_in_an_operating_point_lets_the_point_complete`, `::a_finish_in_an_operating_point_performs_no_sweep` |
| What the settle phase commits stays out of the linearized state | the same | `crates/piperine-api/tests/records/operating_points.rs::a_small_signal_sweep_does_not_read_a_settle_commit` |
| A step lands on the tick of a scheduled reaction (CD-8), and a stop is rounded to its nearest tick (CD-89) | the same | `crates/piperine-solver/tests/transient/landing_rule.rs::core01_ac4_step_clamp_acts_scheduled_reaction_solver_land`, `::core01_ac6_stop_time_lies_between_two_ticks_round` |
| `at` arms nothing in an analysis without time (CD-9) | the same | `crates/piperine-transpile/tests/digital/amended.rs::core01_ac5_analysis_has_no_time_op_dc_operating` |
| A `cover` that is never hit is no failure (CD-10) | the same | `crates/piperine-api/tests/records/records.rs::core02_ac1_cover_never_hit_test_not_fail_verdict` |
| `clamp` of a NaN is a NaN (CD-12) | the same | `crates/piperine-transpile/tests/digital/environment.rs::core02_ac2_clamp_applied_nan_result_nan` |
| The default `etol` of a crossing is the `ABSTOL` of the nature it crosses (CD-104) | the same | `crates/piperine-solver/tests/transient/crossing_rules.rs::core05_ac1_cross_e_has_no_etol_default_abstol` |
| A single root file named by a keyword | `behaves-otherwise 10b` | `crates/piperine-project/tests/project/project.rs::core03_ac4_single_root_file_has_stem_keyword_std` |

The refusal ledger gives phase 10 no row, so the phase leaves `unswept_count.txt` as it found it.

## Tests whose numbers stay and whose path changes

| Test | Task | What changes |
| --- | --- | --- |
| `crates/piperine-api/tests/params/options.rs::resolution_rounds_an_at_to_its_tick` | T401 | with a resolution of 1 us the steps land on the ticks; the record time stays |

## Not a change

No other test of the head was found to change in 10a: no test outside `maxrounds_bounds_the_operating_point` arms `at` in an
analysis without time (`session/bindings.rs` runs `on at(0.0)` in a transient), and no listing of the Book does.
