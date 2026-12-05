# solver-crossings proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 30 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run digital / test two_commits_to_one_net_settle_to_one_write ... ok` | pass |
| C2 | `run digital / test a_commit_undone_in_its_microstep_is_no_change ... ok` | pass |
| C3 | `run digital / test a_settled_change_is_one_observation ... ok` | pass |
| C25 | `run digital / test previous_is_the_value_before_the_microstep ... ok` | pass |
| C26 | `run solver / test a_curved_crossing_converges_from_both_sides ... ok` | pass |
| C27 | `run solver / test a_landing_costs_a_few_steps_not_a_regrowth ... ok` | pass |
| C28 | `run solver / test steps_of_a_few_ticks_grow_back ... ok` | pass |
| C29 | `run solverenv / test analog_and_reactions_read_one_gmin_at_the_transient_start ... ok` | pass |
| C4 | `run solverenv_settled_value / test settled_value::unknown_changed_does_not_fire_when_the_settled_value_is_unch` | pass |
| C5 | `run solver / test a_ramp_lands_within_ttol_plus_one_tick ... ok` | pass |
| C6 | `run solver / test a_sine_crossing_is_located ... ok` | pass |
| C7 | `run solver / test an_rc_charge_trips_at_its_threshold ... ok` | pass |
| C8 | `run solver / test a_fired_crossing_is_a_commit_at_the_landing ... ok` | pass |
| C9 | `run solver / test the_earliest_of_several_crossings_lands_first ... ok` | pass |
| C10 | `run solver / test crossings_on_one_tick_fire_together ... ok` | pass |
| C11 | `run solver / test the_session_ttol_applies_to_a_watch_without_a_ttol_pin ... ok` | pass |
| C12 | `run solver / test a_watch_without_an_etol_pin_takes_the_potential_abstol ... ok` | pass |
| C13 | `run solver / test a_crossing_in_the_step_after_a_jump_is_not_located ... ok` | pass |
| C14 | `run solver / test a_crossing_between_operating_point_rounds_fires_in_the_later_round ... ok` | pass |
| C15 | `run solver / test a_crossing_between_two_operating_points_fires_at_the_later ... ok` | pass |
| C16 | `run solver / test an_invalid_ttol_or_etol_fails_the_analysis_with_e0510 ... ok` | pass |
| C17 | `run solver / test an_invalid_step_cap_fails_the_analysis_with_e0509 ... ok` | pass |
| C18 | `run parity / test parity_rc_transient ... ok` | pass |
| C19 | `run analog / test rising_reports_a_sign_change_without_accepting ... ok` | pass |
| C20 | `run abi / test a_reaction_may_read_gmin_and_source_scale ... ok` | pass |
| C21 | `run env / test reactions_and_functions_read_the_continuation_values ... ok` | pass |
| C22 | `run solverenv / test a_reaction_reads_temperature_gmin_and_source_scale ... ok` | pass |
| C23 | `run solverenv / test a_discrete_function_reads_gmin_and_source_scale ... ok` | pass |
| C24 | `run parity / test parity_rc_transient ... ok` | pass |
| Build | `cargo build --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run digital` - exit 0

```
test instant::a_pulse_of_an_element_of_an_array_net_is_passing_as_its_windows ... ok
test instant::settle_records_carry_the_last_microstep_index ... ok
test instant::previous_is_the_value_before_the_microstep ... ok
test instant::a_settled_change_is_one_observation ... ok
test instant::start_at_commits_initial_value_at_its_tick ... ok
test instant::start_commits_initializers_and_fires_start ... ok
test instant::the_last_plain_commit_of_a_microstep_is_the_value ... ok
test instant::two_commits_to_one_net_settle_to_one_write ... ok
test instant::the_traced_instant_of_section_15_1 ... ok
test instant::an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run solver` - exit 0

```
test landing_rule::the_open_loop_fixture_gives_the_same_observations_in_both_rules ... ok
test transient_reentry::the_reentry_state_holds_the_newton_history_and_the_controller ... ok
test landing_rule::the_declared_rule_lands_on_every_clock_edge_and_the_observable_rule_on_the_input_changes ... ok
test landing_rule::the_observations_of_both_rules_come_in_time_order ... ok
test transient_reentry::reentry_from_any_captured_step_matches_the_continuous_run ... ok
test jump_step::a_jump_step_within_the_tolerance_is_not_retaken ... ok
test transient_reentry::a_reentry_from_every_recorded_step_continues_bit_for_bit ... ok
test jump_retake::a_retaken_step_is_never_rejected_by_the_jump_estimate_whatever_the_time_constant ... ok
test transient_reentry::the_default_reentry_keeps_every_step_state ... ok

test result: ok. 114 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.57s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run solverenv` - exit 0

```
running 6 tests
test environment::an_ac_operating_point_carries_the_ac_flag ... ok
test environment::a_noise_operating_point_carries_the_noise_flag ... ok
test environment::a_transient_operating_point_carries_the_tran_flag ... ok
test environment::a_reaction_reads_temperature_gmin_and_source_scale ... ok
test environment::analog_and_reactions_read_one_gmin_at_the_transient_start ... ok
test environment::a_discrete_function_reads_gmin_and_source_scale ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 108 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run solverenv_settled_value` - exit 0

```
running 1 test
test settled_value::unknown_changed_does_not_fire_when_the_settled_value_is_unchanged ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 113 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run parity` - exit 0

```
running 6 tests
test parity_divider_op_dc ... ok
test parity_digital_scheduler_snapshot ... ok
test parity_mixed_signal_dc_settle ... ok
test parity_diode_dc_point ... ok
test parity_rlc_ac_resonant_peak ... ok
test parity_rc_transient ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/parity_baseline.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
```

`Run analog` - exit 0

```
test assembly_watch::a_var_watch_is_readable_at_an_accepted_solution ... ok
test assembly_watch::a_cap_of_minus_infinity_or_nan_is_e0509 ... ok
test assembly_watch::accept_fails_with_e0510_on_an_invalid_tolerance ... ok
test assembly_watch::a_trace_record_survives_a_rejected_step ... ok
test assembly_watch::a_cross_watch_fires_on_a_rising_sign_change ... ok
test assembly_watch::accept_reports_the_smallest_cap ... ok
test assembly_watch::an_infinite_cross_watch_fails_the_solve ... ok
test assembly_watch::rising_reports_a_sign_change_without_accepting ... ok
test assembly_watch::an_instance_lists_its_terms_and_var_watches_and_reads_a_term ... ok
test assembly_watch::samples_are_the_continuous_pins_reactions_read ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/assembly/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/231e2a4c72d92ef4/out/assembly-231e2a4c72d92ef4)
```

`Run abi` - exit 0

```
running 6 tests
test validate::a_reaction_may_read_gmin_and_source_scale ... ok
test validate::a_shape_with_an_unreadable_list_is_refused ... ok
test validate::a_zeroed_shape_entry_is_an_unknown_constant ... ok
test validate::an_index_is_checked_before_it_is_followed ... ok
test validate::the_valid_fixtures_pass ... ok
test validate::every_shape_local_rule_is_enforced ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 17 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/contract/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
```

`Run env` - exit 0

```
test functions::an_absent_optional_pin_reads_zero_bytes ... ok
test functions::a_function_fault_carries_code_tick_and_instance ... ok
test functions::a_moving_loop_is_e0511_not_a_value_made_up ... ok
test functions::functions_run_after_every_writer_of_their_reads ... ok
test functions::a_counter_that_always_moves_is_e0511 ... ok
test functions::reactions_and_functions_read_the_continuation_values ... ok
test functions::a_relax_group_settles_within_its_bound ... ok
test functions::a_function_runs_when_a_read_net_changed ... ok
test functions::changed_is_zero_one_microstep_later ... ok
test functions::a_function_with_unchanged_inputs_is_not_called ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 107 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```
