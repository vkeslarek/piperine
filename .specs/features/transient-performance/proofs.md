# transient-performance proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 59 pass, 2 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run solver / test the_protocol_counts_one_landing_of_each_cause ... ok` | pass |
| C2 | `run solver / test the_analog_side_reports_rejections_by_cause_and_jump_steps ... ok` | pass |
| C3 | `run protocol / test the_ends_sum_to_the_accepted_steps ... ok` | pass |
| C4 | `run apistats / test a_session_returns_the_statistics_of_its_last_transient ... ok` | pass |
| C5 | `run bucklong / test the_statistics_of_the_whole_start_are_reported ... ok` | pass |
| C6 | `run digital / test a_falling_clock_heard_only_by_a_rising_edge_reaction_makes_no_landing ... ok` | pass |
| C7 | `run digital / test a_commit_that_changes_a_carrier_the_analog_side_reads_lands_in_both_rules ... ok` | pass |
| C8 | `run digital / test a_reaction_that_reads_a_continuous_pin_lands_in_both_rules ... ok` | pass |
| C9 | `run digital / test a_net_no_reaction_that_reaches_the_analog_side_reads_makes_no_landing_in_both_rules ... ok` | pass |
| C10 | `run digital / test a_write_to_a_reaching_net_that_changes_nothing_lands_only_under_the_declared_rule ... ok` | pass |
| C11 | `run digital / test a_reaction_on_settle_keeps_every_declared_landing ... ok` | pass |
| C12 | `run digital / test a_host_waiter_keeps_every_declared_landing ... ok` | pass |
| C13 | `run digital / test a_change_found_at_a_later_microstep_rewinds_the_instant_and_leaves_no_record ... ok` | pass |
| C14 | `run digital / test a_commit_delayed_by_an_expression_makes_no_landing_at_its_making ... ok` | pass |
| C15 | `run buckacc / test the_first_100_microseconds_land_at_most_1000_times ... ok` | pass |
| C16 | `run solver / test a_landing_step_over_the_tolerance_is_rejected_and_retaken_smaller ... ok` | pass |
| C17 | `run solver / test the_instants_run_ahead_of_a_rejected_step_leave_no_record ... ok` | pass |
| C18 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C18 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C19 | `run integration / test the_jump_estimate_of_a_quadratic_state_is_backward_eulers_error ... ok` | pass |
| C20 | `run solver / test a_jump_step_over_the_tolerance_is_retaken_smaller ... ok` | pass |
| C21 | `run solver / test a_jump_step_at_the_floor_is_accepted_and_counted ... ok` | pass |
| C22 | `run solver / test jump_step::an_ideal_step_is_read_by_an_rc_to_one_minus_euler_to_the_minus_one ... ok` | pass |
| C23 | `run buckacc / test buck_accuracy::the_first_100_microseconds_match_the_fine_reference_within_0_104_millivolts ` | pass |
| C24 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C25 | `run bucklong / test the_whole_start_takes_at_most_300000_steps ... ok` | pass |
| C26 | `run bucklong / test the_overshoot_is_within_15_millivolts ... ok` | pass |
| C27 | `run bucklong / test the_start_ends_in_regulation_with_power_good ... ok` | pass |
| C28 | `run solver / test the_declared_rule_lands_on_every_clock_edge_and_the_observable_rule_on_the_input_changes ...` | pass |
| C29 | `run bucklong / test the_wall_time_and_the_peak_are_reported ... ok` | pass |
| C30 | `run scenarios / test the_package_declares_the_five_scenario_runs ... ok` | pass |
| C31 | `run abialloc / test the_second_eval_of_a_function_allocates_nothing ... ok` | pass |
| C32 | `run alloc / test the_second_stamping_of_each_stage_into_a_kept_buffer_allocates_nothing ... ok` | pass |
| C33 | `run newton / test without_timing_a_solve_reads_no_clock ... ok` | pass |
| C34 | `run newton / test with_timing_a_solve_reports_both_totals ... ok` | pass |
| C35 | `run solver / test a_pure_analog_circuit_runs_no_instant ... ok` | pass |
| C36 | `run buckacc / test the_first_100_microseconds_run_an_instant_only_where_something_is_due ... ok` | pass |
| C37 | `run solver / test the_open_loop_fixture_gives_the_same_observations_in_both_rules ... ok` | pass |
| C38 | `run solver / test the_instants_run_ahead_of_a_rejected_step_leave_no_record ... ok` | pass |
| C39 | `run solver / test the_observations_of_both_rules_come_in_time_order ... ok` | pass |
| C40 | `run parity / test tran_rc ... ok` | pass |
| C41 | `env PATH=/usr/bin/nonexistent:$HOME/.cargo/bin:/bin cargo test -p piperine-parity --test parity tran:: -- --no` | pass |
| C42 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C43 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C44 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C45 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C45 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C46 | `run twins / test the_two_backends_print_the_same_bytes ... ok` | pass |
| C47 | `run grid / test parity_rc_transient ... ok` | pass |
| C48 | `git diff --quiet $(git merge-base origin/main HEAD) -- crates/piperine-parity/tests crates/piperine-parity/src` | **fail** |
| C49 | `run bucklong / test the_statistics_of_the_whole_start_are_reported ... ok` | pass |
| C50 | `run epoch / test past_2_52_ticks_the_analog_side_is_told_small_times_since_the_epoch ... ok` | pass |
| C51 | `run epoch / test a_step_of_one_tick_is_one_tick_long_past_2_52_ticks ... ok` | pass |
| C52 | `run epoch / test a_run_under_2_52_ticks_never_moves_its_epoch ... ok` | pass |
| C53 | `run options / test an_hour_long_transient_runs_at_the_default_resolution ... ok` | pass |
| C54 | `run hostset / test a_scheduled_host_write_lands_and_restarts_small ... ok` | pass |
| C55 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_move ... ok` | pass |
| Run parity | `cargo test -p piperine-parity` | **fail** - exit 101 |
| Build | `cargo build -p piperine -p piperine-abi -p piperine-analog-solver -p piperine-digital-solver -p piperine-solve` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries workspace_shape::` | pass |

## Output

`Run solver` - exit 0

```
test landing_rule::the_counter_counts_every_edge_in_both_rules ... ok
test landing_rule::the_open_loop_fixture_gives_the_same_observations_in_both_rules ... ok
test landing_rule::the_declared_rule_lands_on_every_clock_edge_and_the_observable_rule_on_the_input_changes ... ok
test transient_reentry::the_reentry_state_holds_the_newton_history_and_the_controller ... ok
test transient_reentry::reentry_from_any_captured_step_matches_the_continuous_run ... ok
test landing_rule::the_observations_of_both_rules_come_in_time_order ... ok
test jump_step::a_jump_step_within_the_tolerance_is_not_retaken ... ok
test transient_reentry::a_reentry_from_every_recorded_step_continues_bit_for_bit ... ok
test transient_reentry::the_default_reentry_keeps_every_step_state ... ok
test jump_retake::a_retaken_step_is_never_rejected_by_the_jump_estimate_whatever_the_time_constant ... ok

test result: ok. 114 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.50s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run protocol` - exit 0

```
running 4 tests
test protocol::statistics::tests::instants_and_retakes_are_counted_apart_from_ends ... ok
test protocol::statistics::tests::landings_read_the_landing_ends ... ok
test protocol::statistics::tests::the_sampling_share_is_continuous_read_landings_over_accepted_steps ... ok
test protocol::statistics::tests::the_ends_sum_to_the_accepted_steps ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/1bf425ea7d876ae6/out/piperine_solver-1bf425ea7d876ae6)
```

`Run apistats` - exit 0

```
test session::a_structural_enum_passed_through_a_wrapper_selects_the_variant ... ok
test session::a_structural_param_overrides_before_the_run_and_is_refused_during_it ... ok
test session::a_structural_params_text_selects_its_variant ... ok
test session::an_option_param_set_to_a_value_or_none ... ok
test session::an_undriven_top_port_without_default_refuses_the_analysis ... ok
test session::an_unknown_variant_is_e0802_listing_the_variants ... ok
test session::an_integer_above_2_pow_53_is_set_exactly ... ok
test session::params_passed_through_a_wrappers_placement_run ... ok
test session::a_run_compiles_once_and_never_during_an_analysis ... ok
test session::a_structural_params_bad_text_is_e0802 ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 49.89s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run bucklong` - exit 0

```
buck statistics: steps ended at crossing: 0
buck statistics: steps ended at max_step: 56809
buck statistics: steps ended at cap: 0
buck statistics: steps ended at stop: 1
buck statistics: steps ended at proposal: 150711
buck statistics: rejected by truncation 2468
buck statistics: rejected by Newton 0
buck statistics: steps retaken toward a crossing 0
buck statistics: jump steps 2367, jump retakes 891
buck statistics: steps at max_step 56809
buck statistics: instants run 2918
buck statistics: sampling share 0.001427
settling: buck.vout inside 0.8 V +- 10 mV from 2.6287e-4 s (window 207.5 to 307.5 us)
ripple: 1.494120 mV peak to peak over 4001 rows of the last 40 us (limit 10 mV)
overshoot: largest buck.vout 0.807500 V at 2.8444e-4 s (limit 0.815 V)
```

`Run digital` - exit 0

```
test advance::the_landing_test_names_the_first_cause_that_holds ... ok
test advance::tick_is_the_instants_tick ... ok
test advance::advance_stops_before_the_first_time_point_and_leaves_it_untouched ... ok
test advance::an_instant_due_at_the_stop_is_left_for_the_step_that_lands_on_it ... ok
test advance::times_that_round_to_one_tick_are_one_instant ... ok
test advance::an_irreversible_reaction_lands_in_both_rules ... ok
test advance::a_write_to_a_reaching_net_that_changes_nothing_lands_only_under_the_declared_rule ... ok
test advance::each_clause_of_the_time_point_test_stops_advance ... ok
test advance::two_commits_on_one_tick_land_once ... ok
test advance::a_free_running_clock_does_not_stop_advance ... ok

test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run buckacc` - exit 0

```
running 4 tests
test buck_accuracy::the_digital_columns_equal_the_fine_reference_row_for_row ... ok
test buck_accuracy::the_first_100_microseconds_land_at_most_1000_times ... ok
test buck_accuracy::the_first_100_microseconds_run_an_instant_only_where_something_is_due ... ok
test buck_accuracy::the_first_100_microseconds_match_the_fine_reference_within_0_104_millivolts ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 45.63s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/analyses/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/32ac21a814f871cd/out/analyses-32ac21a814f871cd)
buck accuracy: 31264 accepted steps (417 landings, 0 instants run for crossings, 668 scheduled) at max_step 1e-8, 1012195 at 1e-10
buck accuracy: 442 rejected by truncation, 0 by Newton, 0 retaken toward a crossing, 21320 ended on the controller's proposal, 9526 at max_step, 367 jump steps
buck landings: 417 in the first 100 us (limit 1000)
buck instants: 668 run in the first 100 us for 31264 accepted steps (0 for crossings, 668 scheduled, 417 landings; limit 1000)
buck accuracy: largest buck.vout difference 0.000136 mV at 9.999999999999999e-5 s (limit 0.104 mV)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.23s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run integration` - exit 0

```
test math::integration::tests::trapezoid_degenerate_inputs_integrate_to_zero ... ok
test math::integration::tests::the_state_estimate_is_zero_for_a_linear_charge ... ok
test math::integration::tests::trbdf2_bdf2_phase_coefficients_hand_computed ... ok
test math::integration::tests::trbdf2_trapezoidal_phase_coefficients_match_formula ... ok
test math::integration::tests::trbdf2_bdf2_phase_coefficients_match_nonuniform_formula ... ok
test math::integration::tests::trapezoid_uniform_grid ... ok
test math::integration::tests::trapezoid_non_uniform_grid ... ok
test math::integration::tests::trbdf2_gamma_is_two_minus_sqrt2 ... ok
test math::integration::tests::trbdf2_stage_coefficients_degrade_to_backward_euler_on_restart ... ok
test math::integration::tests::trbdf2_stage_coefficients_pass_through_with_history ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/e1d6486236bf838f/out/piperine_analog_solver-e1d6486236bf838f)
```

`Run scenarios` - exit 0

```
test scenario_5_hiccup_with_over_current_26_5_to_30_5_microseconds_after_the_step ... ok
test scenario_5_both_switches_stay_off_in_hiccup ... ok
test setpoint_regulates_at_3_3_volts_with_pgood_before_its_first_stimulus ... ok
test scenario_5_retry_without_the_overload_regulates_and_clears_the_fault ... ok
test scenario_5_retry_comes_2_milliseconds_after_the_hiccup_with_the_overload_on ... ok
test scenario_9_dc_error_within_section_4_3_at_every_corner ... ok
test scenario_9_no_idle_tone_above_1_code_at_every_corner ... ok
test scenario_9_ripple_at_most_10_millivolts_at_every_corner ... ok
test scenario_9_every_corner_is_settled ... ok
test the_scenario_package_checks_with_no_diagnostic ... ok

test result: ok. 61 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 247.08s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/buck_scenarios.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f10f1e6093a3ba21/out/buck_scenarios-f10f1e6093a3ba21)
```

`Run abialloc` - exit 0

```
running 2 tests
test eval_allocation::a_buffer_shorter_than_its_cell_is_refused_with_the_text_it_always_had ... ok
test eval_allocation::the_second_eval_of_a_function_allocates_nothing ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/thunks/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/d3f533be0428f3f8/out/thunks-d3f533be0428f3f8)
```

`Run alloc` - exit 0

```
running 2 tests
test allocation::the_second_evaluation_at_a_changed_iterate_allocates_nothing ... ok
test allocation::the_second_stamping_of_each_stage_into_a_kept_buffer_allocates_nothing ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/numerics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/a0aadc5853ea4d94/out/numerics-a0aadc5853ea4d94)
```

`Run newton` - exit 0

```
running 4 tests
test math::newton_raphson::tests::with_timing_a_solve_reports_both_totals ... ok
test math::newton_raphson::tests::a_non_finite_solution_of_finite_stamps_is_e0503 ... ok
test math::newton_raphson::tests::exhaustion_names_the_unknowns_that_failed ... ok
test math::newton_raphson::tests::without_timing_a_solve_reads_no_clock ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/e1d6486236bf838f/out/piperine_analog_solver-e1d6486236bf838f)
```

`Run parity` - exit 101

```
    resolved::others_of_a_module_without_a_drive_is_the_value
    resolved::resolve_receives_the_drives_in_instance_path_order
    resolved::resolved_nets_run_at_the_microsteps_of_each_sweep_point_and_hold_in_ac
    resolved::three_summing_drivers_give_their_sum_in_the_microstep_any_changes

test result: FAILED. 65 passed; 19 failed; 0 ignored; 0 measured; 0 filtered out; finished in 93.04s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/022cd56611a29f21/out/boundary-022cd56611a29f21)
     Running tests/harness/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/b316993caee76e50/out/harness-b316993caee76e50)
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
     Running tests/source_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/a3df2ad65c29f96c/out/source_carriers-a3df2ad65c29f96c)
error: test failed, to rerun pass `-p piperine-parity --test source_carriers`
```

`Run twins` - exit 0

```
running 6 tests
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_three_op_twins_run_on_both_backends ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.73s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run grid` - exit 0

```
running 6 tests
test parity_divider_op_dc ... ok
test parity_mixed_signal_dc_settle ... ok
test parity_diode_dc_point ... ok
test parity_digital_scheduler_snapshot ... ok
test parity_rlc_ac_resonant_peak ... ok
test parity_rc_transient ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/parity_baseline.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
```

`Run epoch` - exit 0

```
running 3 tests
test protocol_epoch::a_run_under_2_52_ticks_never_moves_its_epoch ... ok
test protocol_epoch::a_step_of_one_tick_is_one_tick_long_past_2_52_ticks ... ok
test protocol_epoch::past_2_52_ticks_the_analog_side_is_told_small_times_since_the_epoch ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 71 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
```

`Run options` - exit 0

```
running 1 test
test options::an_hour_long_transient_runs_at_the_default_resolution ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 38 filtered out; finished in 8.37s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/params/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/16afcd1c7955be25/out/params-16afcd1c7955be25)
```

`Run hostset` - exit 0

```
running 4 tests
test host_set::a_structural_set_during_a_run_is_refused ... ok
test host_set::a_false_check_refuses_a_set ... ok
test host_set::reshape_is_refused_in_a_transient_and_rebinds_between_analyses ... ok
test host_set::a_scheduled_host_write_lands_and_restarts_small ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 47 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6b69bbc5a853fd45/out/host-6b69bbc5a853fd45)
```

`env PATH=/usr/bin/nonexistent:$HOME/.cargo/bin:/bin cargo test -p piperine-parity --test parity tran:: -- --no` - exit 0

```
test tran::tran_corner ... ok
test tran::tran_floor ... ok
test tran::tran_jump ... ok
test tran::delay_tline ... ok
test tran::uic_rc ... ok
test tran::tran_clipper ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::tran_rc ... ok
test tran::tran_dq ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 6.84s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`git diff --quiet $(git merge-base origin/main HEAD) -- crates/piperine-parity/tests crates/piperine-parity/src` - exit 1

```
(no output)
```
