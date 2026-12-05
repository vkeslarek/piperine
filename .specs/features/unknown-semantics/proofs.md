# unknown-semantics proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 8 pass, 57 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run sourceunknowns / test an_unknown_initial_value_starts_every_level_unknown ... ok` | **fail** |
| C2 | `run sourceunknowns / test an_unknown_initial_value_fires_no_change_at_zero ... ok` | **fail** |
| C3 | `run sourceunknowns / test a_const_holding_unknown_reads_unknown_everywhere ... ok` | **fail** |
| C4 | `run elabunknowns / test unknown_deciding_structure_is_e0151 ... ok` | **fail** |
| C5 | `run sourceunknowns / test committing_unknown_makes_every_level_unknown ... ok` | **fail** |
| C6 | `run sourceunknowns / test level_reads_each_level_of_a_known_value ... ok` | **fail** |
| C7 | `run sourceunknowns / test level_with_a_known_index_is_known ... ok` | **fail** |
| C8 | `run elabunknowns_explicit / test explicit::width_is_the_level_count_of_each_repr_type ... ok` | pass |
| C9 | `run sourceunknowns / test level_out_of_range_is_a_panic_naming_k ... ok` | **fail** |
| C10 | `run sourceunknowns / test level_with_an_unknown_index_merges_every_level ... ok` | **fail** |
| C11 | `run sourceunknowns / test merge_of_equal_known_values_is_that_value ... ok` | **fail** |
| C12 | `run sourceunknowns / test merge_of_different_values_is_unknown_and_commutative ... ok` | **fail** |
| C13 | `run sourceunknowns / test same_compares_flags_and_values ... ok` | **fail** |
| C14 | `run sourceunknowns / test cast_keeps_each_level_and_its_flag ... ok` | **fail** |
| C15 | `run sourceunknowns / test cast_to_a_tag_with_no_variant_is_unknown ... ok` | **fail** |
| C16 | `run sourceunknowns / test logic_builds_known_and_unknown_values ... ok` | **fail** |
| C17 | `run sourceunknowns / test matches_bits_follows_its_table ... ok` | **fail** |
| C18 | `run typesunknowns / test cast_between_widths_is_e0701 ... ok` | **fail** |
| C19 | `run typesunknowns / test a_bad_pattern_is_e0702 ... ok` | **fail** |
| C20 | `run sourceunknowns / test an_unknown_if_runs_both_arms_without_a_fault ... ok` | **fail** |
| C21 | `run sourceunknowns / test both_arms_committing_commit_their_merge ... ok` | **fail** |
| C22 | `run sourceunknowns / test one_arm_committing_merges_with_the_value_then ... ok` | **fail** |
| C23 | `run sourceunknowns / test equal_known_commits_stay_known ... ok` | **fail** |
| C24 | `run sourceunknowns / test an_if_expression_and_an_if_statement_commit_the_same ... ok` | **fail** |
| C25 | `run sourceunknowns / test an_unknown_match_merges_every_arm ... ok` | **fail** |
| C26 | `run sourceunknowns / test a_panic_under_unknown_control_makes_the_merge_unknown ... ok` | **fail** |
| C27 | `run sourceunknowns / test short_circuit_operands_follow_the_merge ... ok` | **fail** |
| C28 | `run sourceunknowns / test an_unknown_guard_runs_the_reaction_as_a_maybe ... ok` | **fail** |
| C29 | `run sourceunknowns / test definitions_lets_and_functions_merge_alike ... ok` | **fail** |
| C30 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C31 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C32 | `run sourceunknowns / test an_unknown_delay_under_unknown_control_commits_unknown_next ... ok` | **fail** |
| C33 | `run sourceunknowns / test a_record_under_unknown_control_is_maybe ... ok` | **fail** |
| C34 | `run clirun / test a_maybe_record_prints_maybe_and_a_known_one_does_not ... ok` | **no test ran** |
| C35 | `run sourceunknowns / test a_maybe_finish_does_not_end_the_run ... ok` | **fail** |
| C36 | `run sourceunknowns / test a_maybe_check_is_judged_as_unknown ... ok` | **fail** |
| C37 | `run sourceunknowns / test a_record_field_keeps_its_flag ... ok` | **fail** |
| C38 | `run sourceunknowns / test a_math_function_of_an_unknown_value_is_unknown ... ok` | **fail** |
| C39 | `run sourceunknowns / test known_or_with_an_unknown_default_gives_that_default ... ok` | **fail** |
| C40 | `run elabunknowns / test analog_reading_a_maybe_unknown_value_is_e0150 ... ok` | **fail** |
| C41 | `run typesunknowns / test a_flag_total_function_may_take_a_carrier_in_analog ... ok` | **fail** |
| C42 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C43 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C44 | `run book / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C45 | `run sourceunknowns / test neither_arm_committing_commits_nothing ... ok` | **fail** |
| C46 | `run instant / test a_merge_commit_equal_to_the_value_fires_no_change ... ok` | **no test ran** |
| C47 | `run sourceunknowns / test merge_of_a_value_with_itself_is_that_value ... ok` | **fail** |
| C48 | `run sourceunknowns / test the_pfd3_reaction_keeps_state_unknown_until_a_known_commit ... ok` | **fail** |
| C49 | `run queue / test a_maybe_commit_converts_the_pending_it_would_remove ... ok` | **no test ran** |
| C50 | `run sourceunknowns / test delays_one_tick_apart_are_one_key ... ok` | **fail** |
| C51 | `run rt / test rt::control::tests::choose_runs_one_arm_or_merges_both ... ok` | **no test ran** |
| C52 | `run rt / test rt::commits::tests::a_join_merges_keys_by_carrier_and_due ... ok` | **no test ran** |
| C53 | `run reaction / test an_unknown_condition_merges_both_arms ... ok` | **no test ran** |
| C54 | `run abilayouts / test merge_keeps_equal_known_fields_and_clears_the_rest ... ok` | **no test ran** |
| C55 | `run abicaller / test a_host_without_commit_with_is_a_named_fault ... ok` | **no test ran** |
| C56 | `run irdigital / test the_unknown_nodes_type_print_and_check ... ok` | **no test ran** |
| C57 | `run interp / test the_unknown_nodes_are_refused_by_name ... ok` | **no test ran** |
| C58 | `run planshape / test every_record_layout_ends_with_maybe ... ok` | **no test ran** |
| C59 | `run records / test maybe_is_decoded_beside_the_fields ... ok` | **no test ran** |
| C60 | `run verdict / test verdict::tests::a_maybe_fatal_is_not_fatal ... ok` | **no test ran** |
| Run sourceunknowns | `cargo test -p piperine-parity --test source_unknowns` | **fail** - exit 101 |
| Run elabunknowns | `cargo test -p piperine-language --test elab_unknowns` | **fail** - exit 101 |
| Run typesunknowns | `cargo test -p piperine-language --test types_unknowns` | **fail** - exit 101 |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-solver -p piperine-ir -p piperine-interpret` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run sourceunknowns` - exit 101

```
    buck_control
    buck_dpwm
    buck_power
    buck_supervisor
    buck_whole
    harness
    parity
    source_behavior
    source_carriers
    source_execution
    source_host
    source_io
    source_stdlib
    source_structure
    source_values
```

`Run elabunknowns` - exit 101

```
    elab_structure
    elab_values
    msl
    named_variadics
    pom
    refusals
    spec_structure
    std
    std_declarations
    types_analog
    types_carriers
    types_generics
    types_modules
    types_patterns
    types_values
```

`Run elabunknowns_explicit` - exit 0

```
running 5 tests
test explicit::known_values_fold_by_the_level_rules ... ok
test explicit::analog_has_no_refusal_of_a_flag ... ok
test explicit::width_is_the_level_count_of_each_repr_type ... ok
test explicit::unknown_decides_no_structure_because_it_is_no_value ... ok
test explicit::a_known_real_goes_through_each_analog_form ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 0.98s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run typesunknowns` - exit 101

```
    elab_structure
    elab_values
    msl
    named_variadics
    pom
    refusals
    spec_structure
    std
    std_declarations
    types_analog
    types_carriers
    types_generics
    types_modules
    types_patterns
    types_values
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.24s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run clirun` - exit 0

```
test run::run_prints_header_records_blank_line_and_table ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 14.53s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run book` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_clipper_runs_as_the_book_prints ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 35.80s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run instant` - exit 0

```
test instant::an_instant_reports_boundary_fired_and_final ... ok
test instant::previous_is_the_value_before_the_microstep ... ok
test instant::settle_records_carry_the_last_microstep_index ... ok
test instant::start_at_commits_initial_value_at_its_tick ... ok
test instant::a_reopened_instant_settles_at_its_last_microstep ... ok
test instant::the_last_plain_commit_of_a_microstep_is_the_value ... ok
test instant::start_commits_initializers_and_fires_start ... ok
test instant::two_commits_to_one_net_settle_to_one_write ... ok
test instant::the_traced_instant_of_section_15_1 ... ok
test instant::an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run queue` - exit 0

```
test queue::a_commit_of_another_net_is_not_transported ... ok
test queue::a_host_commit_is_never_transported ... ok
test queue::a_plain_commit_removes_the_pending_it_transports ... ok
test queue::a_queue_rewind_restores_its_pending_commits ... ok
test queue::next_due_is_the_earliest_instant ... ok
test queue::replace_removes_every_pending_commit_of_the_statement ... ok
test queue::a_rewind_restores_a_removal ... ok
test queue::disjoint_byte_ranges_of_one_statement_do_not_remove_each_other ... ok
test queue::commits_apply_in_made_statement_call_order ... ok
test queue::transport_removes_later_commits_of_the_same_statement_only ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 108 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run rt` - exit 0

```
test runtime::real::tests::f64_is_a_real ... ok
test runtime::widths::tests::the_runtime_raises_msl_panics_and_carries_every_width ... ok
test runtime::real::tests::the_differentiable_rows_agree_with_finite_differences ... ok
test runtime::pin::tests::a_pin_holds_the_value_and_nothing_else ... ok
test runtime::real::tests::dual_gives_the_interpreters_values_and_tangents ... ok
test runtime::integer::tests::integer_rows_wrap_saturate_and_test_overflow ... ok
test runtime::integer::tests::a_shift_by_the_width_or_more_is_the_truncated_result ... ok
test runtime::real::tests::each_row_has_the_value_of_rusts_method ... ok
test runtime::integer::tests::arithmetic_wraps_at_every_width ... ok
test runtime::control::tests::trips_panic_past_two_to_the_twenty_four ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.08s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/42bcb540dd9e7f82/out/piperine_transpile-42bcb540dd9e7f82)
```

`Run reaction` - exit 0

```
running 7 tests
test reaction::reactions_and_drives_read_the_environment_as_analog_code_does ... ok
test reaction::a_commit_is_made_after_the_delay_it_names ... ok
test reaction::same_cast_and_math_compute_their_tables ... ok
test reaction::an_if_commits_through_the_arm_it_takes ... ok
test reaction::a_panic_in_compiled_code_is_a_fault_and_the_instance_survives ... ok
test reaction::a_settle_event_function_fires_on_the_settle_pin_and_its_guard ... ok
test reaction::a_reaction_commits_in_source_order ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 22 filtered out; finished in 1.98s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```

`Run abilayouts` - exit 0

```
running 4 tests
test layouts::a_logic_pin_is_two_planes ... ok
test layouts::an_option_pin_is_presence_then_payload ... ok
test layouts::the_shipped_layouts_hold_the_value_only ... ok
test layouts::layout_equality_ignores_names ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/contract/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
```

`Run abicaller` - exit 0

```
running 6 tests
test caller::a_shared_handle_is_one_instance_destroyed_with_its_last_share ... ok
test caller::handle_reports_fault_and_reshape_as_errors ... ok
test caller::a_commit_reaches_the_owner ... ok
test caller::dropping_a_handle_destroys_the_instance ... ok
test caller::handle_builds_the_frames_and_returns_results ... ok
test caller::handle_is_send ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/thunks/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/d3f533be0428f3f8/out/thunks-d3f533be0428f3f8)
```

`Run irdigital` - exit 0

```
test digital::a_settle_event_is_built_checked_and_printed ... ok
test digital::same_and_cast_type_print_and_check ... ok
test digital::a_defective_digital_body_gives_one_entry_per_defect ... ok
test digital::no_value_type_is_flagged ... ok
test digital::integer_and_bit_functions_print ... ok
test digital::events_and_reactions_print ... ok
test digital::carriers_and_drives_print ... ok
test digital::the_core_prints_are_unchanged ... ok
test digital::integers_and_their_operators_print ... ok
test digital::the_buck_slice_bodies_pass_check_and_print_as_their_golden_texts ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 138 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run interp` - exit 0

```
test frozen::a_param_of_another_type_is_refused_naming_the_transpiled_backend ... ok
test frozen::a_table_expression_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run planshape` - exit 0

```
test digital_shape::a_guard_or_a_decision_adds_no_read_and_no_resolution_pin ... ok
test digital_shape::an_if_lists_its_then_statement_before_its_else ... ok
test digital_shape::an_event_is_an_event_pin_and_its_function ... ok
test digital_shape::a_drive_is_a_discrete_function ... ok
test digital_shape::carriers_are_discrete_pins_that_hold_the_value_only ... ok
test digital_shape::a_reaction_lists_its_events_reads_and_statements ... ok
test digital_shape::every_record_layout_holds_its_declared_fields_only ... ok
test digital_shape::the_drive_layout_appends_a_plain_driving_byte ... ok
test digital_shape::only_a_literal_positive_delay_is_later ... ok
test digital_shape::every_buck_slice_shape_validates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run records` - exit 0

```
test records::a_text_field_is_the_sources_literal ... ok
test records::a_failed_require_is_one_checks_record_with_pass_false ... ok
test records::a_record_holds_its_declared_fields_only ... ok
test records::a_stream_named_like_a_signal_of_the_same_record_size_keeps_the_signals_changes ... ok
test records::a_fatal_record_ends_the_run ... ok
test records::a_require_is_a_pass_or_a_fail ... ok
test records::a_run_ended_by_finish_gives_its_rows_to_the_instant ... ok
test records::an_emit_gives_one_record_with_time_instance_stream_and_fields ... ok
test records::records_arrive_in_time_order ... ok
test records::keep_matches_a_stream_name_or_its_full_path ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 10.38s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/records/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run verdict` - exit 0

```
running 7 tests
test verdict::tests::a_record_of_another_stream_never_decides ... ok
test verdict::tests::a_finish_record_does_not_fail_the_verdict ... ok
test verdict::tests::only_a_false_pass_fails_a_check ... ok
test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok
test verdict::tests::a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive ... ok
test verdict::tests::a_fatal_record_fails_the_verdict_with_its_message ... ok
test verdict::tests::a_negative_margin_does_not_fail ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/70504ba1e17960f1/out/piperine_api-70504ba1e17960f1)
```
