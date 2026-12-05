# unknown-semantics-events proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 70 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run sourceevents / test an_event_read_as_a_bool_says_whether_it_fired ... ok` | pass |
| C2 | `run sourceevents / test two_events_in_one_microstep_run_the_reaction_once_both_true ... ok` | pass |
| C3 | `run sourceevents / test pfd3_rising_together_leaves_state_unchanged ... ok` | pass |
| C4 | `run sourceevents / test a_settle_reaction_reads_an_event_as_true_only_when_settle_fires_it ... ok` | pass |
| C5 | `run sourceevents / test events::a_guard_reading_events_fires_only_when_data_changed_with_enable_high_and_still` | pass |
| C6 | `run sourceevents / test a_guard_reads_what_the_reaction_would_read ... ok` | pass |
| C7 | `run typesevents / test negating_an_event_outside_a_guard_or_body_is_e0440 ... ok` | pass |
| C8 | `run typesevents / test a_bool_and_an_event_in_an_event_position_is_e0440 ... ok` | pass |
| C9 | `run typesevents / test an_event_where_another_type_is_expected_is_e0441 ... ok` | pass |
| C10 | `run sourceevents / test a_committed_event_read_commits_whether_it_fired ... ok` | pass |
| C11 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C12 | `run sourceevents / test settle_runs_once_per_accepted_time_point ... ok` | pass |
| C13 | `run sourceevents / test settle_does_not_run_at_an_event_time_that_is_not_a_time_point ... ok` | pass |
| C14 | `run sourceevents / test a_settle_commit_is_read_at_the_next_time_point ... ok` | pass |
| C14 | `run prototran / test a_settle_commit_lands_at_the_next_time_point ... ok` | pass |
| C15 | `run prototran / test the_step_after_a_settle_commit_is_a_landing_and_restarts ... ok` | pass |
| C16 | `run prototran / test an_event_time_before_the_next_time_point_reads_the_old_value ... ok` | pass |
| C17 | `run instant / test a_settle_commit_with_an_advancing_delay_is_an_ordinary_commit ... ok` | pass |
| C17 | `run sourceevents / test a_delayed_settle_commit_is_ordinary ... ok` | pass |
| C18 | `run prototran / test a_rejected_step_moves_the_settle_commit ... ok` | pass |
| C18 | `run checkpoint / test a_restore_brings_back_the_held_settle_commits ... ok` | pass |
| C19 | `run prototran / test a_settle_commit_at_the_stop_time_is_dropped ... ok` | pass |
| C19 | `run sourceevents / test a_settle_commit_at_the_stop_time_is_dropped_from_source ... ok` | pass |
| C20 | `run instant / test settle_records_carry_the_last_microstep_index ... ok` | pass |
| C20 | `run sourceevents / test settle_records_follow_every_microstep_of_their_time_point ... ok` | pass |
| C21 | `run sourceevents / test settle_runs_at_the_operating_point_each_dc_point_and_the_last_instant ... ok` | pass |
| C21 | `run protoop / test a_settle_commit_of_a_dc_point_lands_at_the_next_point ... ok` | pass |
| C22 | `run sourceevents / test settle_combined_with_an_event_fires_by_rule_1 ... ok` | pass |
| C22 | `run instant / test a_reaction_in_the_settle_phase_is_on_settle_whatever_its_head ... ok` | pass |
| C23 | `run typesevents / test a_function_returning_event_is_accepted_in_every_event_position ... ok` | pass |
| C23 | `run sourceevents / test an_event_function_in_every_event_position ... ok` | pass |
| C24 | `run sourceevents / test events::handshake_fires_when_request_rises_with_acknowledge_high ... ok` | pass |
| C25 | `run sourceevents / test an_event_function_read_as_a_bool_says_whether_it_fired ... ok` | pass |
| C26 | `run typesevents / test a_function_returning_event_outside_an_event_position_is_e0441 ... ok` | pass |
| C27 | `run typesanalog / test limexp_checks_with_its_closure_bindings ... ok` | pass |
| C27 | `run sourcelimexp_limited_exponential / test limited_exponential::limexp_elaborates_from_the_standard_library_w` | pass |
| C28 | `run sourcelimexp_limited_exponential / test limited_exponential::limexp_and_pnjlim_diodes_agree_at_the_operati` | pass |
| C29 | `run sourcelimexp_limited_exponential / test limited_exponential::limexp_moves_its_argument_at_most_one_per_ite` | pass |
| C30 | `run sourcelimexp_limited_exponential / test limited_exponential::the_derivative_of_limexp_is_limexp ... ok` | pass |
| C31 | `run sourcelimexp_limited_exponential / test limited_exponential::the_limexp_diode_series_twin_agrees_with_ngsp` | pass |
| C32 | `run bookanalog / test the_clipper_prints_one_clip_record_per_period_near_0_72_volts ... ok` | pass |
| C33 | `run bookmixed_mixed_design / test mixed_design::the_buck_control_loop_regulates_at_3_3_volts_with_a_duty_of_0_` | pass |
| C34 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C34 | `run clibook / test the_clipper_runs_as_the_book_prints ... ok` | pass |
| C35 | `run paritytran / test tran_clipper ... ok` | pass |
| C36 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C36 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C37 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C38 | `run sourceevents / test a_time_point_with_no_settle_reaction_adds_no_microstep_and_no_record ... ok` | pass |
| C39 | `run sourceevents / test settle_runs_once_per_time_point_across_a_jump ... ok` | pass |
| C40 | `run sourceevents / test an_event_function_calling_another_fires_under_the_outer_guard ... ok` | pass |
| C41 | `run sourceevents / test a_probing_settle_reaction_reads_the_time_point_solution ... ok` | pass |
| C42 | `run sourceevents / test settle_in_a_design_with_nothing_analog_runs_at_the_operating_point_and_the_stop ... ok` | pass |
| C43 | `run sourceevents / test an_event_not_in_the_head_reads_whether_it_fired ... ok` | pass |
| C44 | `run irdigital / test a_settle_event_is_built_checked_and_printed ... ok` | pass |
| C44 | `run interp / test a_settle_event_is_refused_by_name ... ok` | pass |
| C44 | `run planshape / test a_settle_event_reads_the_global_settle_pin ... ok` | pass |
| C44 | `run reaction / test a_settle_event_function_fires_on_the_settle_pin_and_its_guard ... ok` | pass |
| C44 | `run typesevents / test settle_is_an_event_in_every_event_position ... ok` | pass |
| C44 | `run elabdigital / test settle_lowers_to_the_settle_event_source ... ok` | pass |
| C45 | `run elabdigital / test an_event_read_as_a_bool_in_a_body_lowers_to_fired ... ok` | pass |
| C45 | `run planshape / test an_event_function_reading_another_event_runs_after_it ... ok` | pass |
| C45 | `run elabdigital / test an_event_function_call_lowers_to_its_body_event ... ok` | pass |
| C46 | `run bookdigital / test the_phase_detector_runs_assignment_and_events_read_as_bools ... ok` | pass |
| C46 | `run bookvalues / test a_function_has_the_class_its_body_gives ... ok` | pass |
| C46 | `run bookmixed_mixed_design / test mixed_design::the_comparator_without_hysteresis_reads_its_event_as_a_bool ..` | pass |
| C46 | `run bookinventory / test every_block_of_the_book_has_one_row ... ok` | pass |
| C46 | `run bookinventory / test refused_rows_and_gaps_section_11_agree ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-solver -p piperine-ir -p piperine-interpret` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run sourceevents` - exit 0

```
test events::settle_does_not_run_at_an_event_time_that_is_not_a_time_point ... ok
test events::handshake_fires_when_request_rises_with_acknowledge_high ... ok
test events::settle_in_a_design_with_nothing_analog_runs_at_the_operating_point_and_the_stop ... ok
test events::settle_combined_with_an_event_fires_by_rule_1 ... ok
test events::a_time_point_with_no_settle_reaction_adds_no_microstep_and_no_record ... ok
test events::two_events_in_one_microstep_run_the_reaction_once_both_true ... ok
test events::settle_runs_once_per_accepted_time_point ... ok
test events::settle_records_follow_every_microstep_of_their_time_point ... ok
test events::settle_runs_once_per_time_point_across_a_jump ... ok
test events::settle_runs_at_the_operating_point_each_dc_point_and_the_last_instant ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 24.82s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_execution/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/81febdf344ae1639/out/source_execution-81febdf344ae1639)
```

`Run typesevents` - exit 0

```
test events::emit_is_typed_in_a_reaction ... ok
test events::settle_is_an_event_in_every_event_position ... ok
test events::an_event_outside_an_event_position_is_e0441 ... ok
test events::settle_outside_an_event_position_is_e0441 ... ok
test events::an_event_reads_as_a_bool_in_a_reaction_body ... ok
test events::cross_or_at_outside_an_event_position_is_e0443 ... ok
test events::an_operand_of_another_type_in_a_commit_is_e0432 ... ok
test events::event_expressions_are_typed ... ok
test events::emit_where_it_is_not_allowed_is_e0601 ... ok
test events::cross_takes_ttol_and_etol_by_position_and_by_name ... ok

test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 39 filtered out; finished in 7.98s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/05d0cfe41110113e/out/types_analog-05d0cfe41110113e)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.25s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run prototran` - exit 0

```
test protocol_transient::an_off_grid_step_lands_on_the_tick_grid ... ok
test protocol_transient::no_unknowns_means_no_attempt ... ok
test protocol_transient::no_landing_means_one_attempt_to_the_proposed_time ... ok
test protocol_transient::crossing_retries_count_toward_the_rejection_cap ... ok
test protocol_transient::the_step_after_a_settle_commit_is_a_landing_and_restarts ... ok
test protocol_transient::settle_runs_at_time_points_and_at_the_stop_time_only ... ok
test protocol_transient::a_resume_off_the_grid_steps_on_from_its_tick ... ok
test protocol_transient::the_proposal_sees_the_next_due_time ... ok
test protocol_transient::consecutive_rejections_beyond_the_cap_fail_loud ... ok
test protocol_transient::an_unsettled_loop_is_e0511_naming_its_drives ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
```

`Run instant` - exit 0

```
test instant::a_settled_change_is_one_observation ... ok
test instant::an_instant_reports_boundary_fired_and_final ... ok
test instant::previous_is_the_value_before_the_microstep ... ok
test instant::start_at_commits_initial_value_at_its_tick ... ok
test instant::start_commits_initializers_and_fires_start ... ok
test instant::the_last_plain_commit_of_a_microstep_is_the_value ... ok
test instant::two_commits_to_one_net_settle_to_one_write ... ok
test instant::settle_records_carry_the_last_microstep_index ... ok
test instant::the_traced_instant_of_section_15_1 ... ok
test instant::an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run checkpoint` - exit 0

```
running 9 tests
test checkpoint::a_restore_takes_back_a_landing ... ok
test checkpoint::a_restore_brings_back_the_held_settle_commits ... ok
test checkpoint::nested_marks_rewind_in_order ... ok
test checkpoint::observations_after_a_checkpoint_are_gone_after_restore ... ok
test checkpoint::two_runs_give_identical_observations ... ok
test checkpoint::restore_returns_store_queue_and_observations_byte_for_byte ... ok
test checkpoint::every_change_commit_and_record_is_observed_in_order ... ok
test checkpoint::a_mark_journals_only_the_nets_that_changed ... ok
test checkpoint::a_rewind_equals_the_checkpoint_taken_at_the_mark ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 109 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run protoop` - exit 0

```
running 6 tests
test protocol_operating_point::an_operating_point_without_unknowns_runs_the_instant_only ... ok
test protocol_operating_point::a_settle_commit_of_the_last_point_is_dropped ... ok
test protocol_operating_point::a_settle_commit_of_a_dc_point_lands_at_the_next_point ... ok
test protocol_operating_point::finish_at_the_operating_point_ends_the_run ... ok
test protocol_operating_point::the_operating_point_follows_the_call_sequence ... ok
test protocol_operating_point::rounds_beyond_the_bound_are_e0506_naming_the_nets ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 68 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
```

`Run typesanalog` - exit 0

```
test analog::a_contribution_that_is_not_f64_is_e0417 ... ok
test analog::potential_probes_are_f64 ... ok
test analog::a_core_primitive_in_a_fn_is_e0450 ... ok
test analog::a_contribution_target_that_is_no_probe_is_e0410 ... ok
test analog::the_std_vt_checks_clean ... ok
test analog::limit_checks_its_input_function_and_seed ... ok
test analog::limexp_checks_with_its_closure_bindings ... ok
test analog::ddt_ac_stim_and_environment_are_f64 ... ok
test analog::bound_step_out_of_analog_is_refused_by_its_class_e0450 ... ok
test analog::frequency_analysis_kinds_and_bound_step_type ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 60 filtered out; finished in 0.84s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/05d0cfe41110113e/out/types_analog-05d0cfe41110113e)
```

`Run sourcelimexp_limited_exponential` - exit 0

```
running 5 tests
test limited_exponential::the_derivative_of_limexp_is_limexp ... ok
test limited_exponential::limexp_moves_its_argument_at_most_one_per_iteration ... ok
test limited_exponential::limexp_elaborates_from_the_standard_library_with_its_closure ... ok
test limited_exponential::the_limexp_diode_series_twin_agrees_with_ngspice ... ok
test limited_exponential::limexp_and_pnjlim_diodes_agree_at_the_operating_point ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 3.33s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```

`Run bookanalog` - exit 0

```
test analog::the_clipper_prints_one_clip_record_per_period_near_0_72_volts ... ok
test analog::the_diode_with_a_trace_runs ... ok
test analog::a_source_with_ac_stim_is_its_dc_value_and_a_one_volt_phasor_in_the_sweep ... ok
test analog::the_clipper_clips_near_the_forward_voltage_and_the_clip_record_confirms_the_hand_calculation ... ok
test analog::e0417_a_contribution_is_an_f64_and_the_fix_runs ... ok
test analog::the_thermal_voltage_is_about_25_9_millivolts_at_the_default_temperature ... ok
test analog::the_temperature_listings_run_with_the_ambient_fallback ... ok
test analog::the_sampling_time_constant_of_a_switch_is_a_tenth_of_a_nanosecond ... ok
test analog::the_nullor_drives_its_output_to_a_virtual_short_and_coupled_inductors_couple ... ok
test analog::the_switch_shorts_its_nodes_while_its_control_is_high ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 10.88s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookmixed_mixed_design` - exit 0

```
test mixed_design::the_digital_to_analog_converter_drives_the_supply_or_ground ... ok
test mixed_design::the_delta_sigma_modulator_averages_its_input_and_starts_held_at_zero ... ok
test mixed_design::the_cycle_counter_counts_the_located_crossings_of_the_sine ... ok
test mixed_design::a_faster_integral_gain_makes_the_buck_loop_swing ... ok
test mixed_design::the_comparator_without_hysteresis_reads_its_event_as_a_bool ... ok
test mixed_design::the_sar_adc_runs_with_its_comparator_and_its_field_access ... ok
test mixed_design::the_math_methods_and_the_settle_event_run ... ok
test mixed_design::a_bit_control_in_a_division_is_read_as_its_value ... ok
test mixed_design::the_buck_control_loop_regulates_at_3_3_volts_with_a_duty_of_0_28 ... ok
test mixed_design::the_buck_starts_from_the_operating_point_with_the_first_tick_applied ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 11.24s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_chapter_shows_the_session_options ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.06s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run paritytran` - exit 0

```
test tran::uic_rc ... ok
test tran::tran_floor ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_jump ... ok
test tran::tran_clipper ... ok
test tran::delay_tline ... ok
test tran::tran_corner ... ok
test tran::tran_rc ... ok
test tran::tran_dq ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 6.92s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run irdigital` - exit 0

```
test digital::same_and_cast_type_print_and_check ... ok
test digital::a_settle_event_is_built_checked_and_printed ... ok
test digital::a_defective_digital_body_gives_one_entry_per_defect ... ok
test digital::integer_and_bit_functions_print ... ok
test digital::carriers_and_drives_print ... ok
test digital::no_value_type_is_flagged ... ok
test digital::integers_and_their_operators_print ... ok
test digital::events_and_reactions_print ... ok
test digital::the_core_prints_are_unchanged ... ok
test digital::the_buck_slice_bodies_pass_check_and_print_as_their_golden_texts ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 138 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run interp` - exit 0

```
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::a_body_with_an_amended_form_is_rejected_by_name ... ok
test frozen::a_digital_body_is_rejected_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run planshape` - exit 0

```
test digital_shape::an_event_function_reading_another_event_runs_after_it ... ok
test digital_shape::a_guard_or_a_decision_adds_no_read_and_no_resolution_pin ... ok
test digital_shape::an_event_is_an_event_pin_and_its_function ... ok
test digital_shape::an_option_carrier_pin_is_presence_then_payload ... ok
test digital_shape::the_drive_layout_appends_a_plain_driving_byte ... ok
test digital_shape::only_a_literal_positive_delay_is_later ... ok
test digital_shape::carriers_are_discrete_pins_that_hold_the_value_only ... ok
test digital_shape::a_drive_is_a_discrete_function ... ok
test digital_shape::a_reaction_lists_its_events_reads_and_statements ... ok
test digital_shape::every_buck_slice_shape_validates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run reaction` - exit 0

```
running 7 tests
test reaction::reactions_and_drives_read_the_environment_as_analog_code_does ... ok
test reaction::a_commit_is_made_after_the_delay_it_names ... ok
test reaction::an_if_commits_through_the_arm_it_takes ... ok
test reaction::a_reaction_commits_in_source_order ... ok
test reaction::a_settle_event_function_fires_on_the_settle_pin_and_its_guard ... ok
test reaction::same_cast_and_math_compute_their_tables ... ok
test reaction::a_panic_in_compiled_code_is_a_fault_and_the_instance_survives ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 22 filtered out; finished in 2.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```

`Run elabdigital` - exit 0

```
test digital::an_event_method_runs_the_function_its_impl_gives ... ok
test digital::every_signal_carrier_is_a_design_net ... ok
test digital::carriers_follow_ports_then_signals ... ok
test digital::an_event_function_binds_its_arguments_as_a_call_does ... ok
test digital::the_core_goldens_are_unchanged ... ok
test digital::an_event_function_chooses_between_events_by_a_value_decided_at_the_instant ... ok
test digital::an_event_function_call_lowers_to_its_body_event ... ok
test digital::every_ir_passes_check ... ok
test digital::the_design_is_not_written ... ok
test digital::elaborating_twice_gives_the_same_print ... ok

test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 62 filtered out; finished in 9.09s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/69f123a7339089c6/out/elab_digital-69f123a7339089c6)
```

`Run bookdigital` - exit 0

```
test digital::the_library_declares_the_monitors_and_never_runs ... ok
test digital::the_phase_detector_runs_assignment_and_events_read_as_bools ... ok
test digital::without_its_delay_the_book_latch_is_a_loop_e0339 ... ok
test digital::a_pipeline_in_one_reaction_reads_every_register_before_the_edge ... ok
test digital::the_set_reset_latch_needs_no_reaction ... ok
test digital::the_pwm_latches_its_duty_word_at_the_wrap ... ok
test digital::the_irq_line_runs_on_its_resolved_nature ... ok
test digital::the_debouncer_pwm_and_pwm_check_print_their_records ... ok
test digital::the_emit_prints_the_same_first_in_the_middle_or_last ... ok
test digital::the_four_worked_nets_give_the_tables_of_function_4 ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 332 filtered out; finished in 17.39s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookvalues` - exit 0

```
test values::e0601_an_emit_in_a_module_body_is_misplaced_output ... ok
test values::a_message_with_values_is_a_record_with_a_text_field ... ok
test values::a_function_has_the_class_its_body_gives ... ok
test values::analog_reads_a_digital_carrier_directly ... ok
test values::e0187_a_signal_with_no_first_value_and_no_default_is_refused ... ok
test values::after_schedules_the_new_value_a_delay_later_and_each_toggle_fires_the_reaction_again ... ok
test values::blinky_counts_three_rising_edges_in_three_microseconds ... ok
test values::an_undriven_top_level_in_port_with_no_default_is_refused ... ok
test values::a_param_has_a_default_a_check_and_a_binding_but_no_assignment ... ok
test values::the_monitor_file_runs_its_window_monitor_its_adder_and_its_logic_peek ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 341 filtered out; finished in 9.07s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookinventory` - exit 0

```
test inventory_guard::a_model_across_blocks_names_one_test ... ok
test inventory_guard::the_gaps_guard_names_a_missing_and_an_extra_row ... ok
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::disputed_rows_are_listed_for_the_user ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_reads_every_block ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.11s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```
