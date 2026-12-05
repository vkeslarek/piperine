# solver-hygiene proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 83 pass, 1 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run deviationlib / test deviation::tests::the_worst_ratio_is_the_largest_difference_over_its_bound ... ok` | pass |
| C2 | `run deviationlib / test deviation::tests::a_pair_at_the_bound_has_ratio_one ... ok` | pass |
| C3 | `run deviation / test the_table_covers_every_twin ... ok` | pass |
| C4 | `run analogddt / test a_nonlinear_charge_through_a_limit_keeps_the_operating_point ... ok` | pass |
| C5 | `run analogddt / test the_ddt_history_holds_the_charge_at_the_solution ... ok` | pass |
| C6 | `run deviation_tran / test tran::tran_dq ... ok` | pass |
| C7 | `run deviation_corpus / test corpus::every_twin_has_a_circuit_and_a_test ... ok` | pass |
| C8 | `run analoglib / test convergence::tests::the_pi_controller_resumes_its_memory ... ok` | pass |
| C9 | `run reentry / test a_reentry_from_every_recorded_step_continues_bit_for_bit ... ok` | pass |
| C10 | `run reentry / test a_reentry_after_a_jump_takes_the_same_restart ... ok` | pass |
| C11 | `run reentry / test the_reentry_state_holds_the_newton_history_and_the_controller ... ok` | pass |
| C12 | `run reentry / test reentry_last_step_attaches_state_to_the_last_step_only ... ok` | pass |
| C13 | `run reentry / test the_default_reentry_keeps_every_step_state ... ok` | pass |
| C14 | `run analoglib / test error::tests::a_run_error_displays_its_code_time_and_names ... ok` | pass |
| C15 | `run analoglib / test error::tests::a_run_error_without_names_shows_its_unknowns ... ok` | pass |
| C16 | `run analoglib / test singular::tests::a_loop_of_two_potential_sources_is_singular_in_both_flows ... ok` | pass |
| C17 | `run analoglib / test singular::tests::a_node_reached_only_through_capacitors_is_singular_at_dc ... ok` | pass |
| C18 | `run analoglib / test singular::tests::a_singular_system_above_the_dense_bound_says_it_skipped ... ok` | pass |
| C19 | `run analoglib / test newton_raphson::tests::a_non_finite_solution_of_finite_stamps_is_e0503 ... ok` | pass |
| C20 | `run analoglib / test newton_raphson::tests::exhaustion_names_the_unknowns_that_failed ... ok` | pass |
| C21 | `run failure / test a_singular_solve_names_the_pins_of_its_node ... ok` | pass |
| C22 | `run failure / test a_loop_of_sources_names_both_instances ... ok` | pass |
| C23 | `run failure / test a_non_finite_contribution_is_e0507_and_names_the_instance ... ok` | pass |
| C24 | `run analoglib / test stamp_validation::tests::a_non_finite_stamp_is_e0507_with_its_row ... ok` | pass |
| C25 | `run failure / test an_equilibrium_that_never_converges_is_e0505_with_its_unknowns ... ok` | pass |
| C26 | `run failure / test a_step_that_fails_newton_at_the_floor_is_e0508_with_its_time ... ok` | pass |
| C27 | `run failure / test a_jump_step_that_fails_at_the_floor_is_e0504_naming_the_carrier ... ok` | pass |
| C28 | `run runerrors / test run_errors::a_loop_of_two_voltage_sources_from_source_is_e0503 ... ok` | pass |
| C29 | `run runerrors / test a_floating_node_from_source_is_e0503 ... ok` | pass |
| C30 | `run runerrors / test a_nan_contribution_from_source_is_e0507 ... ok` | pass |
| C31 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C32 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C33 | `run analoglib / test integration::tests::the_state_estimate_reads_chgtol ... ok` | pass |
| C34 | `run analoglib / test integration::tests::the_state_estimate_is_zero_for_a_linear_charge ... ok` | pass |
| C35 | `run analoglib / test integration::tests::a_rise_from_flat_is_measured_and_rejected ... ok` | pass |
| C36 | `run analogddt / test the_assembly_reports_each_ddt_state_after_a_step ... ok` | pass |
| C37 | `run truncation / test a_source_driven_nonlinear_capacitor_meets_the_current_tolerance ... ok` | pass |
| C38 | `run truncation / test a_larger_chgtol_takes_fewer_steps ... ok` | pass |
| C39 | `run parity / test tran_rc ... ok` | pass |
| C40 | `run truncation / test an_unannounced_corner_is_accepted_at_the_floor_and_counted ... ok` | pass |
| C41 | `run truncation / test a_failed_step_that_falls_to_the_floor_is_retaken_there_once ... ok` | pass |
| C42 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok` | pass |
| C43 | `run analoglib / test convergence::tests::node_damping_follows_ngspice ... ok` | pass |
| C44 | `run analoglib / test convergence::tests::no_damping_leaves_the_update ... ok` | pass |
| C45 | `run abidc / test the_dc_driver_iterates_with_the_plans_strategy ... ok` | pass |
| C46 | `run abitran / test the_transient_driver_iterates_with_the_plans_strategy ... ok` | pass |
| C47 | `run deviation_dc / test dc::diode_iv ... ok` | pass |
| C48 | `run protocol / test the_proposal_sees_the_next_due_time ... ok` | pass |
| C49 | `! grep -nE '^\/ V(1/2/3/4/5/6/7/8/9/10/11/14/15) \/' GAPS.md && grep -cE '^\/ V1[236] \/' GAPS.md / grep -qx 3` | **fail** |
| C50 | `grep -q '^### MD-68' .specs/STATE.md` | pass |
| C51 | `run abitran / test the_step_after_a_jump_is_capped_at_a_tenth_of_the_last ... ok` | pass |
| C52 | `run boundary / test a_carrier_change_is_a_time_point_and_starts_the_response ... ok` | pass |
| C53 | `run hostset / test a_scheduled_host_write_lands_and_restarts_small ... ok` | pass |
| C54 | `run instant / test instant::start_at_commits_initial_value_at_its_tick ... ok` | pass |
| C55 | `run reentry / test a_late_start_solves_the_operating_point_at_its_start ... ok` | pass |
| C56 | `run reentry / test a_late_start_runs_no_instant_before_it ... ok` | pass |
| C57 | `run reentry / test a_start_that_is_not_finite_fails_before_the_operating_point ... ok` | pass |
| C58 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C59 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C60 | `run partials / test every_device_of_the_crate_is_in_the_list ... ok` | pass |
| C61 | `run partials / test a_check_of_another_module_does_not_count ... ok` | pass |
| C62 | `run digital / test a_rewind_equals_the_checkpoint_taken_at_the_mark ... ok` | pass |
| C63 | `run digital / test nested_marks_rewind_in_order ... ok` | pass |
| C64 | `run digital / test a_mark_journals_only_the_nets_that_changed ... ok` | pass |
| C65 | `git log --format=%B --grep='the truncation test measures the ddt states' / grep -c 'tran_rc' / grep -qE '^[2-9` | pass |
| C66 | `run reentry / test a_reentry_with_another_stop_lands_on_the_old_stop ... ok` | pass |
| C67 | `run reentry / test a_middle_step_under_last_step_cannot_be_reentered ... ok` | pass |
| C68 | `run failure / test an_instance_is_named_once_in_a_singular_report ... ok` | pass |
| C69 | `run truncation / test a_corner_at_the_stop_time_is_accepted_at_the_floor ... ok` | pass |
| C70 | `run abitran / test two_jumps_in_one_restart_step_restart_from_the_later ... ok` | pass |
| C71 | `run parity / test tran_jump ... ok` | pass |
| C72 | `run parity / test tran_corner ... ok` | pass |
| C73 | `run parity / test tran_floor ... ok` | pass |
| C74 | `run truncation / test a_failure_at_an_attempt_already_at_the_floor_is_not_retried ... ok` | pass |
| C75 | `run truncation / test a_proposal_that_lands_on_the_floor_is_accepted_not_failed ... ok` | pass |
| C76 | `run truncation / test the_default_floor_takes_the_same_corner_too ... ok` | pass |
| C77 | `run abitran / test a_step_that_would_end_one_tick_short_of_the_stop_ends_at_the_stop ... ok` | pass |
| C78 | `run abitran / test the_cap_still_bounds_a_step_the_stop_snap_would_stretch ... ok` | pass |
| C79 | `run protocolreal / test the_default_run_copies_the_digital_state_once_per_accepted_step ... ok` | pass |
| C80 | `run failure / test a_singular_transient_step_is_e0503_naming_both_sources ... ok` | pass |
| C81 | `run failure / test a_singular_ac_point_is_e0503_naming_the_node ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-analog-solver -p piperine-digital-solver -p piperine-solver -p piperin` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run deviationlib` - exit 0

```
running 4 tests
test deviation::tests::a_pair_at_the_bound_has_ratio_one ... ok
test deviation::tests::the_worst_ratio_is_the_largest_difference_over_its_bound ... ok
test deviation::tests::the_table_has_one_line_per_deviation ... ok
test scenario::trace::tests::deviation_is_the_largest_absolute_difference_with_its_time ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 45 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
```

`Run deviation` - exit 0

```
tran_corner on rust: free-running steps 90 against ngspice's 20 points
tran_dq on rust: steps accepted 1046, rejected 0, dt_min floor hits 0
tran_dq on rust: free-running steps 237 against ngspice's 100 points
tran_jump on rust: steps accepted 273, rejected 15, dt_min floor hits 2
tran_jump on rust: free-running steps 94 against ngspice's 20 points
tran_rc on rust: steps accepted 1000, rejected 0, dt_min floor hits 0
tran_rc on rust: free-running steps 111 against ngspice's 100 points
uic_rc on rust: steps accepted 1000, rejected 0, dt_min floor hits 0
uic_rc on rust: free-running steps 104 against ngspice's 100 points
test deviation::the_table_covers_every_twin ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 56 filtered out; finished in 36.61s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run analogddt` - exit 0

```
running 7 tests
test assembly_ddt::the_assembly_reports_each_ddt_state_after_a_step ... ok
test assembly_ddt::a_restore_returns_histories_and_limit_state ... ok
test assembly_ddt::a_ddt_term_stamps_the_capacitor_companion ... ok
test assembly_ddt::a_ddt_term_is_silent_in_an_equilibrium_solve ... ok
test assembly_ddt::the_ddt_history_holds_the_charge_at_the_solution ... ok
test assembly_ddt::a_nonlinear_charge_through_a_limit_keeps_the_operating_point ... ok
test assembly_ddt::an_rc_step_reads_one_minus_exp ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/assembly/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/231e2a4c72d92ef4/out/assembly-231e2a4c72d92ef4)
```

`Run deviation_tran` - exit 0

```
test tran::tran_corner ... ok
test tran::tran_jump ... ok
test tran::tran_floor ... ok
test tran::delay_tline ... ok
test tran::uic_rc ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_clipper ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::tran_dq ... ok
test tran::tran_rc ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 6.82s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run deviation_corpus` - exit 0

```
running 8 tests
test corpus::tests_ngspice_holds_no_twin ... ok
test corpus::the_guards_report_planted_text ... ok
test corpus::a_literal_tolerance_in_a_parity_target_is_reported ... ok
test corpus::the_layout_guards_report_planted_trees ... ok
test corpus::no_parity_target_compares_against_a_literal ... ok
test corpus::every_twin_has_its_files_in_one_scenario_directory ... ok
test corpus::a_scenario_with_benches_holds_a_manifest ... ok
test corpus::every_twin_has_a_circuit_and_a_test ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run analoglib` - exit 0

```
test math::singular::tests::a_singular_system_above_the_dense_bound_says_it_skipped ... ok
test math::faer::tests::real_transpose_solve_matches_a_hand_computed_lambda ... ok
test math::faer::tests::singular_system_fails_loud_through_the_existing_error_family ... ok
test math::faer::tests::one_symbolic_factorization_serves_both_forward_and_transpose_solves ... ok
test math::newton_raphson::tests::with_timing_a_solve_reports_both_totals ... ok
test math::newton_raphson::tests::exhaustion_names_the_unknowns_that_failed ... ok
test math::singular::tests::a_node_reached_only_through_capacitors_is_singular_at_dc ... ok
test math::newton_raphson::tests::a_non_finite_solution_of_finite_stamps_is_e0503 ... ok
test math::singular::tests::a_loop_of_two_potential_sources_is_singular_in_both_flows ... ok
test math::newton_raphson::tests::without_timing_a_solve_reads_no_clock ... ok

test result: ok. 45 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/e1d6486236bf838f/out/piperine_analog_solver-e1d6486236bf838f)
```

`Run reentry` - exit 0

```
test transient_reentry::reentry_from_captured_state_matches_continuous_run ... ok
test transient_reentry::a_late_start_runs_no_instant_before_it ... ok
test transient_reentry::every_step_carries_the_digital_net_values ... ok
test transient_reentry::a_reentry_with_another_stop_lands_on_the_old_stop ... ok
test transient_reentry::reentry_last_step_attaches_state_to_the_last_step_only ... ok
test transient_reentry::a_reentry_after_a_jump_takes_the_same_restart ... ok
test transient_reentry::the_reentry_state_holds_the_newton_history_and_the_controller ... ok
test transient_reentry::reentry_from_any_captured_step_matches_the_continuous_run ... ok
test transient_reentry::a_reentry_from_every_recorded_step_continues_bit_for_bit ... ok
test transient_reentry::the_default_reentry_keeps_every_step_state ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 97 filtered out; finished in 0.37s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run failure` - exit 0

```
test failure_rules::a_singular_ac_point_is_e0503_naming_the_node ... ok
test failure_rules::a_loop_of_sources_names_both_instances ... ok
test failure_rules::section_15_a_non_finite_stamp_is_a_convergence_failure ... ok
test failure_rules::section_18_a_negative_pre_roll_is_an_analysis_error ... ok
test failure_rules::an_instance_is_named_once_in_a_singular_report ... ok
test failure_rules::section_18_a_non_positive_period_is_an_analysis_error ... ok
test failure_rules::a_step_that_fails_newton_at_the_floor_is_e0508_with_its_time ... ok
test failure_rules::a_jump_step_that_fails_at_the_floor_is_e0504_naming_the_carrier ... ok
test failure_rules::an_equilibrium_that_never_converges_is_e0505_with_its_unknowns ... ok
test failure_rules::section_9_exhausting_every_dc_strategy_is_a_convergence_failure ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 99 filtered out; finished in 0.03s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run runerrors` - exit 0

```
running 5 tests
test run_errors::a_floating_node_from_source_is_e0503 ... ok
test run_errors::a_loop_of_two_voltage_sources_from_source_is_e0503 ... ok
test run_errors::a_nan_contribution_from_source_is_e0507 ... ok
test run_errors::a_division_by_zero_under_known_control_fails_the_run_with_e0105 ... ok
test run_errors::an_unwrap_of_none_under_known_control_fails_the_run_with_e0105 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 3.49s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/022cd56611a29f21/out/boundary-022cd56611a29f21)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.30s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run truncation` - exit 0

```
running 8 tests
test truncation::a_failure_at_an_attempt_already_at_the_floor_is_not_retried ... ok
test truncation::a_failed_step_that_falls_to_the_floor_is_retaken_there_once ... ok
test truncation::a_corner_at_the_stop_time_is_accepted_at_the_floor ... ok
test truncation::a_larger_chgtol_takes_fewer_steps ... ok
test truncation::an_unannounced_corner_is_accepted_at_the_floor_and_counted ... ok
test truncation::a_proposal_that_lands_on_the_floor_is_accepted_not_failed ... ok
test truncation::the_default_floor_takes_the_same_corner_too ... ok
test truncation::a_source_driven_nonlinear_capacitor_meets_the_current_tolerance ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 106 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run parity` - exit 0

```
test tran::tran_clipper ... ok
test tran::tran_floor ... ok
test tran::tran_jump ... ok
test tran::tran_dq ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::uic_rc ... ok
test tran::tran_rc ... ok
test deviation::the_table_covers_every_twin has been running for over 60 seconds
test deviation::the_table_covers_every_twin ... ok

test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 65.94s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run twins` - exit 0

```
running 6 tests
test the_three_op_twins_run_on_both_backends ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.79s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run abidc` - exit 0

```
running 5 tests
test abi_dc::source_stepping_scales_sources_through_the_ambient_input ... ok
test abi_dc::gmin_stepping_reaches_a_device_through_the_ambient_input ... ok
test abi_dc::divider_reads_the_analytic_ratio_on_devices ... ok
test abi_dc::the_dc_driver_iterates_with_the_plans_strategy ... ok
test abi_dc::diode_satisfies_its_own_equation_on_devices ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 22 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/abi_devices/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
```

`Run abitran` - exit 0

```
test abi_tran::the_cap_still_bounds_a_step_the_stop_snap_would_stretch ... ok
test abi_tran::rc_step_reads_one_minus_exp_on_devices ... ok
test abi_tran::the_step_after_a_jump_is_capped_at_a_tenth_of_the_last ... ok
test abi_tran::a_stop_off_the_tick_grid_is_reached_once_by_an_integrating_step ... ok
test abi_tran::a_continuous_initial_value_starts_newton_and_is_held_through_the_operating_point ... ok
test abi_tran::a_rejected_stage_restores_the_term_history ... ok
test abi_tran::the_transient_driver_iterates_with_the_plans_strategy ... ok
test abi_tran::a_stop_on_the_tick_grid_ends_on_its_own_step ... ok
test abi_tran::two_jumps_in_one_restart_step_restart_from_the_later ... ok
test abi_tran::the_stop_is_reached_bit_exactly_and_recorded_once ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.03s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/abi_devices/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
```

`Run deviation_dc` - exit 0

```
running 2 tests
test dc::diode_rev ... ok
test dc::diode_iv ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 55 filtered out; finished in 1.97s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run protocol` - exit 0

```
test protocol_transient::an_earlier_landing_restores_and_replays ... ok
test protocol_transient::an_off_grid_step_lands_on_the_tick_grid ... ok
test protocol_transient::no_landing_means_one_attempt_to_the_proposed_time ... ok
test protocol_transient::crossing_retries_count_toward_the_rejection_cap ... ok
test protocol_transient::no_unknowns_means_no_attempt ... ok
test protocol_transient::settle_runs_at_time_points_and_at_the_stop_time_only ... ok
test protocol_transient::the_proposal_sees_the_next_due_time ... ok
test protocol_transient::the_step_after_a_settle_commit_is_a_landing_and_restarts ... ok
test protocol_transient::consecutive_rejections_beyond_the_cap_fail_loud ... ok
test protocol_transient::an_unsettled_loop_is_e0511_naming_its_drives ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
```

`Run boundary` - exit 0

```
running 3 tests
test boundary::the_adc_commits_the_rounded_code_after_conversion_time ... ok
test boundary::a_carrier_change_is_a_time_point_and_starts_the_response ... ok
test boundary::the_comparator_trips_at_its_thresholds ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 2.59s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/022cd56611a29f21/out/boundary-022cd56611a29f21)
```

`Run hostset` - exit 0

```
running 4 tests
test host_set::a_structural_set_during_a_run_is_refused ... ok
test host_set::a_false_check_refuses_a_set ... ok
test host_set::reshape_is_refused_in_a_transient_and_rebinds_between_analyses ... ok
test host_set::a_scheduled_host_write_lands_and_restarts_small ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 47 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6b69bbc5a853fd45/out/host-6b69bbc5a853fd45)
```

`Run instant` - exit 0

```
test instant::previous_is_the_value_before_the_microstep ... ok
test instant::settle_records_carry_the_last_microstep_index ... ok
test instant::an_instant_reports_boundary_fired_and_final ... ok
test instant::start_at_commits_initial_value_at_its_tick ... ok
test instant::start_commits_initializers_and_fires_start ... ok
test instant::the_last_plain_commit_of_a_microstep_is_the_value ... ok
test instant::two_commits_to_one_net_settle_to_one_write ... ok
test instant::the_traced_instant_of_section_15_1 ... ok
test instant::a_record_from_the_settle_phase_is_stamped_with_the_last_microstep ... ok
test instant::an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run partials` - exit 0

```
running 4 tests
test a_row_takes_its_label_from_its_type ... ok
test a_check_of_another_module_does_not_count - should panic ... ok
test every_device_of_the_crate_is_in_the_list ... ok
test its_devices_pass_the_partials_verifier ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/partials.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-device-fixtures/3bde08dab589f177/out/partials-3bde08dab589f177)
```

`Run digital` - exit 0

```
running 9 tests
test checkpoint::a_restore_brings_back_the_held_settle_commits ... ok
test checkpoint::a_restore_takes_back_a_landing ... ok
test checkpoint::every_change_commit_and_record_is_observed_in_order ... ok
test checkpoint::observations_after_a_checkpoint_are_gone_after_restore ... ok
test checkpoint::nested_marks_rewind_in_order ... ok
test checkpoint::restore_returns_store_queue_and_observations_byte_for_byte ... ok
test checkpoint::a_mark_journals_only_the_nets_that_changed ... ok
test checkpoint::two_runs_give_identical_observations ... ok
test checkpoint::a_rewind_equals_the_checkpoint_taken_at_the_mark ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 109 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run protocolreal` - exit 0

```
running 7 tests
test protocol_real::a_design_without_analog_runs_every_instant_with_no_solve ... ok
test protocol_real::settle_fires_at_the_stop_time ... ok
test protocol_real::a_commit_due_after_the_stop_time_stays_pending ... ok
test protocol_real::a_boundary_change_is_delivered_after_the_landing_and_restarts_the_next ... ok
test protocol_real::a_clock_nothing_analog_reads_adds_no_step ... ok
test protocol_real::the_default_run_copies_the_digital_state_once_per_accepted_step ... ok
test protocol_real::a_rejected_step_leaves_no_trace ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 67 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
```

`! grep -nE '^\/ V(1/2/3/4/5/6/7/8/9/10/11/14/15) \/' GAPS.md && grep -cE '^\/ V1[236] \/' GAPS.md / grep -qx 3` - exit 1

```
(no output)
```

`grep -q '^### MD-68' .specs/STATE.md` - exit 0

```
(no output)
```

`git log --format=%B --grep='the truncation test measures the ddt states' / grep -c 'tran_rc' / grep -qE '^[2-9` - exit 0

```
(no output)
```
