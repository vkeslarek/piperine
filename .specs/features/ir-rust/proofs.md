# ir-rust proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 117 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run compile / test compile::the_core_design_compiles_with_no_error_and_no_warning ... ok` | pass |
| C2 | `run golden / test each_function_is_a_generic_fn_and_each_body_a_device_mod ... ok` | pass |
| C3 | `run golden / test transpiling_twice_gives_the_same_bytes ... ok` | pass |
| C4 | `run lib / test print::expression::tests::an_unsupported_form_is_named_with_path_and_origin ... ok` | pass |
| C5 | `run reject / test an_ir_that_fails_check_gives_no_source ... ok` | pass |
| C6 | `run golden / test every_item_sits_under_its_path_and_origin ... ok` | pass |
| C7 | `run lib / test print::text::tests::keywords_become_raw_identifiers ... ok` | pass |
| C8 | `run lib / test print::text::tests::reals_round_trip_in_the_shortest_form ... ok` | pass |
| C8 | `run lib / test print::text::tests::lines_are_indented_by_four_one_statement_each ... ok` | pass |
| C9 | `run compile / test the_source_is_kept_beside_the_library_and_reported ... ok` | pass |
| C10 | `run golden / test the_five_core_bodies_print_as_the_golden_files ... ok` | pass |
| C11 | `run lib / test settings::tests::the_compiler_is_the_variable_then_the_path ... ok` | pass |
| C12 | `run rustc / test the_compiler_is_run_directly_and_cargo_never ... ok` | pass |
| C13 | `run rustc / test a_missing_compiler_is_named_and_the_interpreter_is_offered ... ok` | pass |
| C14 | `run compile / test a_compile_error_keeps_the_source_and_shows_stderr ... ok` | pass |
| C15 | `run rustc / test a_compiler_below_1_85_is_refused_with_both_versions ... ok` | pass |
| C16 | `run compile / test a_second_build_runs_no_compiler ... ok` | pass |
| C17 | `run compile / test a_changed_ir_is_another_entry ... ok` | pass |
| C18 | `run compile / test another_compiler_version_is_another_entry ... ok` | pass |
| C19 | `run cache / test two_racing_builds_leave_one_entry_and_no_staging ... ok` | pass |
| C20 | `run load / test a_library_whose_bytes_changed_is_not_loaded ... ok` | pass |
| C21 | `run compile / test a_corrupted_library_is_rebuilt ... ok` | pass |
| C22 | `run session / test no_analysis_runs_the_compiler ... ok` | pass |
| C23 | `run session / test a_set_between_analyses_runs_no_compiler_and_applies ... ok` | pass |
| C24 | `run cache / test an_unwritable_directory_is_named ... ok` | pass |
| C25 | `run lib / test settings::tests::the_cache_directory_follows_the_four_rules ... ok` | pass |
| C26 | `run compiled / test modules_come_through_the_symbol_and_bind_like_the_interpreter ... ok` | pass |
| C27 | `run compiled / test loaded_shapes_equal_the_plans_entry_by_entry ... ok` | pass |
| C28 | `run plan / test the_interpreter_and_the_plan_crate_share_one_body_plan ... ok` | pass |
| C29 | `run load / test a_file_that_is_no_library_is_named ... ok` | pass |
| C30 | `run load / test a_library_without_the_symbol_is_named ... ok` | pass |
| C31 | `run load / test a_library_of_a_newer_minor_is_refused ... ok` | pass |
| C31 | `run load / test a_library_smaller_than_the_host_reads_is_refused ... ok` | pass |
| C32 | `run load / test unsafe_lives_in_load_only ... ok` | pass |
| C33 | `run differential / test differential::every_core_function_gives_the_interpreters_bytes ... ok` | pass |
| C34 | `run lib / test runtime::real::tests::dual_gives_the_interpreters_values_and_tangents ... ok` | pass |
| C35 | `run differential / test every_compiled_function_passes_verify_partials ... ok` | pass |
| C36 | `run residue / test the_compiled_resistor_matches_the_hand_written_products_bit_for_bit ... ok` | pass |
| C37 | `run lib / test print::analog::tests::an_affine_term_is_printed_as_constant_plus_fold ... ok` | pass |
| C38 | `run residue / test a_compiled_affine_constant_leaves_at_most_one_ulp ... ok` | pass |
| C39 | `run backends / test backends::both_backends_agree_on_the_core_circuits ... ok` | pass |
| C40 | `run reaction / test a_panic_in_compiled_code_is_a_fault_and_the_instance_survives ... ok` | pass |
| C41 | `run differential / test a_non_finite_value_is_written_as_is ... ok` | pass |
| C42 | `run parity / test divider ... ok` | pass |
| C43 | `run parity / test diode_series ... ok` | pass |
| C44 | `run backend_op / test op::isrc_r ... ok` | pass |
| C45 | `run backend_dc / test dc::diode_iv ... ok` | pass |
| C46 | `run backend_dc / test dc::diode_rev ... ok` | pass |
| C47 | `run parity / test ac_rc ... ok` | pass |
| C48 | `run parity / test tran_rc ... ok` | pass |
| C49 | `run backend / test a_rejection_names_the_backend ... ok` | pass |
| C50 | `run backend / test the_rust_bench_runs_loaded_modules ... ok` | pass |
| C51 | `run contract / test contract::tests::the_five_contracts_carry_bounds_and_rationale ... ok` | pass |
| C52 | `run backend / test the_variable_selects_one_backend ... ok` | pass |
| C53 | `run backend / test an_unknown_backend_is_refused_naming_both ... ok` | pass |
| C54 | `run compile / test a_build_reports_its_cost ... ok` | pass |
| C55 | `run irdigital / test integers_and_their_operators_print ... ok` | pass |
| C56 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C57 | `run irdigital / test carriers_and_drives_print ... ok` | pass |
| C58 | `run irdigital / test events_and_reactions_print ... ok` | pass |
| C59 | `run irdigital / test a_defective_digital_body_gives_one_entry_per_defect ... ok` | pass |
| C60 | `run irdigital / test digital::the_core_prints_are_unchanged ... ok` | pass |
| C61 | `run irdigital / test the_buck_slice_bodies_pass_check_and_print_as_their_golden_texts ... ok` | pass |
| C62 | `run frozen / test a_digital_body_is_rejected_by_name ... ok` | pass |
| C63 | `run lib / test runtime::integer::tests::arithmetic_wraps_at_every_width ... ok` | pass |
| C64 | `run lib / test runtime::integer::tests::casts_truncate_and_extend_by_the_source_sign ... ok` | pass |
| C65 | `run lib / test runtime::integer::tests::a_float_cast_saturates_and_nan_is_zero ... ok` | pass |
| C66 | `run lib / test runtime::integer::tests::a_shift_by_the_width_or_more_is_the_truncated_result ... ok` | pass |
| C67 | `run lib / test print::expression::tests::a_type_rust_lacks_is_refused_by_name ... ok` | pass |
| C68 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C69 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C70 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C71 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C72 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C73 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C74 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C75 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C76 | `run planshape / test a_drive_is_a_discrete_function ... ok` | pass |
| C77 | `run planshape / test an_event_is_an_event_pin_and_its_function ... ok` | pass |
| C78 | `run planshape / test a_reaction_lists_its_events_reads_and_statements ... ok` | pass |
| C78 | `run planshape / test an_if_lists_its_then_statement_before_its_else ... ok` | pass |
| C79 | `run planshape / test a_literal_positive_delay_and_a_delay_of_params_are_promised ... ok` | pass |
| C80 | `run planshape / test a_delayed_drive_is_a_pin_an_event_and_a_reaction ... ok` | pass |
| C81 | `run planshape / test a_cross_event_is_a_watch_with_partials ... ok` | pass |
| C82 | `run planshape / test an_analog_read_of_a_carrier_is_a_read_of_terms ... ok` | pass |
| C83 | `run planshape / test a_probing_reaction_reads_the_continuous_pin ... ok` | pass |
| C84 | `run planshape / test every_buck_slice_shape_validates ... ok` | pass |
| C85 | `run dpwm / test the_oscillator_toggles_every_half_period ... ok` | pass |
| C86 | `run source_execution / test commits::two_commits_exchange_two_carriers ... ok` | pass |
| C87 | `run source_execution / test commits::the_later_statement_wins ... ok` | pass |
| C88 | `run source_execution / test commits::two_statements_make_a_pulse ... ok` | pass |
| C89 | `run source_execution / test commits::an_unchanged_commit_fires_nothing ... ok` | pass |
| C90 | `run dpwm / test the_dpwm_dithers_keeps_dead_time_and_never_overlaps ... ok` | pass |
| C91 | `run pid / test the_ramp_and_the_pid_follow_their_difference_equations ... ok` | pass |
| C92 | `run boundary / test boundary::the_adc_commits_the_rounded_code_after_conversion_time ... ok` | pass |
| C93 | `run boundary / test the_comparator_trips_at_its_thresholds ... ok` | pass |
| C94 | `run boundary / test a_carrier_change_is_a_time_point_and_starts_the_response ... ok` | pass |
| C95 | `run dpwm / test two_runs_give_the_same_changes ... ok` | pass |
| C96 | `run abisrc / test the_embedded_sources_are_the_abi_crate ... ok` | pass |
| C97 | `run abisrc / test the_abi_builds_with_rustc_alone ... ok` | pass |
| C98 | `run nets / test carrier_ports_bind_to_design_nets ... ok` | pass |
| C99 | `run nets / test every_buck_slice_body_compiles_with_no_warning ... ok` | pass |
| C100 | `run golden / test a_design_with_nothing_to_run_has_no_module ... ok` | pass |
| C101 | `run golden / test a_body_without_analog_prints_no_terms_function ... ok` | pass |
| C102 | `run cache / test two_racing_builds_leave_one_entry_and_no_staging ... ok` | pass |
| C103 | `run golden / test a_keyword_identifier_is_raw_and_the_abi_name_is_not ... ok` | pass |
| C104 | `run differential / test msl_names_that_equal_generated_names_give_the_interpreters_bytes ... ok` | pass |
| C105 | `run compiled / test a_panic_in_compiled_code_is_a_fault_and_the_instance_survives ... ok` | pass |
| C106 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C107 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C108 | `run irdigital / test a_carrier_initial_value_outside_its_type_is_an_entry ... ok` | pass |
| C109 | `run reaction / test reactions_and_drives_read_the_environment_as_analog_code_does ... ok` | pass |
| C111 | `run environment / test a_compiled_reaction_and_drive_read_the_hosts_temperature_gmin_and_source_scale ... ok` | pass |
| C110 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| Build | `cargo build -p piperine-ir -p piperine-interpreter -p piperine-parity --all-targets 2>&1 / tee /dev/stderr / (` | pass |
| Build | `test ! -d crates/piperine-plan // cargo build -p piperine-plan --all-targets 2>&1 / tee /dev/stderr / (! grep ` | pass |
| Build | `test ! -d crates/piperine-transpile // cargo build -p piperine-transpile --all-targets 2>&1 / tee /dev/stderr ` | pass |

## Output

`Run compile` - exit 0

```
running 8 tests
test compile::a_compile_error_keeps_the_source_and_shows_stderr ... ok
test compile::the_source_is_kept_beside_the_library_and_reported ... ok
test compile::a_build_reports_its_cost ... ok
test compile::a_corrupted_library_is_rebuilt ... ok
test compile::the_core_design_compiles_with_no_error_and_no_warning ... ok
test compile::another_compiler_version_is_another_entry ... ok
test compile::a_changed_ir_is_another_entry ... ok
test compile::a_second_build_runs_no_compiler ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 8.18s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run golden` - exit 0

```
running 7 tests
test a_keyword_identifier_is_raw_and_the_abi_name_is_not ... ok
test a_body_without_analog_prints_no_terms_function ... ok
test every_item_sits_under_its_path_and_origin ... ok
test the_five_core_bodies_print_as_the_golden_files ... ok
test each_function_is_a_generic_fn_and_each_body_a_device_mod ... ok
test transpiling_twice_gives_the_same_bytes ... ok
test a_design_with_nothing_to_run_has_no_module ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.84s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/golden.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/f541f6c57ca46f75/out/golden-f541f6c57ca46f75)
```

`Run lib` - exit 0

```
test toolchain::unpack::tests::a_path_that_climbs_out_is_refused ... ok
test runtime::real::tests::dual_gives_the_interpreters_values_and_tangents ... ok
test settings::tests::the_cache_directory_follows_the_four_rules ... ok
test settings::tests::the_compiler_is_the_variable_then_the_path ... ok
test toolchain::fetch::tests::a_missing_source_names_the_url ... ok
test toolchain::fetch::tests::a_file_of_another_hash_is_a_named_error_and_is_removed ... ok
test toolchain::unpack::tests::components_merge_into_one_directory_without_the_installer ... ok
test runtime::real::tests::each_row_has_the_value_of_rusts_method ... ok
test runtime::integer::tests::arithmetic_wraps_at_every_width ... ok
test runtime::control::tests::trips_panic_past_two_to_the_twenty_four ... ok

test result: ok. 62 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/42bcb540dd9e7f82/out/piperine_transpile-42bcb540dd9e7f82)
```

`Run reject` - exit 0

```
running 2 tests
test reject::an_ir_that_fails_check_gives_no_source ... ok
test reject::a_limit_or_stimulus_function_reading_a_carrier_lowers ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 36 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run rustc` - exit 0

```
running 3 tests
test rustc::a_missing_compiler_is_named_and_the_interpreter_is_offered ... ok
test rustc::the_compiler_is_run_directly_and_cargo_never ... ok
test rustc::a_compiler_below_1_85_is_refused_with_both_versions ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 0.07s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run cache` - exit 0

```
running 6 tests
test cache::the_key_changes_with_any_part ... ok
test cache::an_unwritable_directory_is_named ... ok
test cache::a_directory_is_created_private ... ok
test cache::concurrent_opens_of_one_directory_both_succeed ... ok
test cache::an_entry_of_the_earlier_contract_is_rebuilt ... ok
test cache::two_racing_builds_leave_one_entry_and_no_staging ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out; finished in 4.75s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run load` - exit 0

```
running 6 tests
test load::unsafe_lives_in_load_only ... ok
test load::a_library_without_the_symbol_is_named ... ok
test load::a_file_that_is_no_library_is_named ... ok
test load::a_library_whose_bytes_changed_is_not_loaded ... ok
test load::a_library_of_a_newer_minor_is_refused ... ok
test load::a_library_smaller_than_the_host_reads_is_refused ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out; finished in 2.18s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run session` - exit 0

```
running 2 tests
test session::no_analysis_runs_the_compiler ... ok
test session::a_set_between_analyses_runs_no_compiler_and_applies ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 36 filtered out; finished in 4.32s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run compiled` - exit 0

```
test compiled::a_shape_that_differs_from_its_plan_is_refused ... ok
test compiled::the_compiled_divider_solves ... ok
test compiled::modules_come_through_the_symbol_and_bind_like_the_interpreter ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 33 filtered out; finished in 6.02s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)

thread '<unnamed>' (3155857) panicked at /var/tmp/pc-tmp/.tmpoI3SQE/cache/rust/.staging-d6cab78830458e53fc94642211438966-3155856-5/mutated.rs:79:48:
boom at 200
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (3155857) panicked at /var/tmp/pc-tmp/.tmpoI3SQE/cache/rust/.staging-d6cab78830458e53fc94642211438966-3155856-5/mutated.rs:79:48:
boom at 300
```

`Run plan` - exit 0

```
running 2 tests
test shared::the_netlist_binds_whatever_supplies_the_modules ... ok
test shared::the_interpreter_and_the_plan_crate_share_one_body_plan ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-plan v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-plan)
    Finished `test` profile [unoptimized] target(s) in 0.61s
     Running tests/circuit/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/d784bfbb02074e05/out/circuit-d784bfbb02074e05)
```

`Run differential` - exit 0

```
running 4 tests
test differential::msl_names_that_equal_generated_names_give_the_interpreters_bytes ... ok
test differential::a_non_finite_value_is_written_as_is ... ok
test differential::every_core_function_gives_the_interpreters_bytes ... ok
test differential::every_compiled_function_passes_verify_partials ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 21 filtered out; finished in 2.91s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/da0fc60832f01751/out/analog-da0fc60832f01751)
```

`Run residue` - exit 0

```
running 2 tests
test residue::the_compiled_resistor_matches_the_hand_written_products_bit_for_bit ... ok
test residue::a_compiled_affine_constant_leaves_at_most_one_ulp ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 23 filtered out; finished in 1.90s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/da0fc60832f01751/out/analog-da0fc60832f01751)
```

`Run backends` - exit 0

```
running 1 test
test backends::both_backends_agree_on_the_core_circuits ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 56 filtered out; finished in 6.46s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run reaction` - exit 0

```
running 7 tests
test reaction::reactions_and_drives_read_the_environment_as_analog_code_does ... ok
test reaction::same_cast_and_math_compute_their_tables ... ok
test reaction::a_commit_is_made_after_the_delay_it_names ... ok
test reaction::an_if_commits_through_the_arm_it_takes ... ok
test reaction::a_panic_in_compiled_code_is_a_fault_and_the_instance_survives ... ok
test reaction::a_settle_event_function_fires_on_the_settle_pin_and_its_guard ... ok
test reaction::a_reaction_commits_in_source_order ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 22 filtered out; finished in 2.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```

`Run parity` - exit 0

```
test tran::tran_clipper ... ok
test tran::tran_floor ... ok
test tran::tran_dq ... ok
test tran::tran_jump ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::uic_rc ... ok
test tran::tran_rc ... ok
test deviation::the_table_covers_every_twin has been running for over 60 seconds
test deviation::the_table_covers_every_twin ... ok

test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 68.67s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run backend_op` - exit 0

```
running 7 tests
test op::isrc_r ... ok
test op::diode_series ... ok
test op::diode_rs ... ok
test op::tnom_res ... ok
test op::diode_series_resistance_runs_and_prints_the_skip_line_without_ngspice ... ok
test op::divider ... ok
test op::diode_series_resistance_with_series_resistance_zero_merges_and_matches_resistor_and_diode ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 50 filtered out; finished in 13.12s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run backend_dc` - exit 0

```
running 2 tests
test dc::diode_rev ... ok
test dc::diode_iv ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 55 filtered out; finished in 8.75s

    Finished `test` profile [unoptimized] target(s) in 0.34s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run backend` - exit 0

```
running 4 tests
test backend::an_unknown_backend_is_refused_naming_both ... ok
test backend::a_rejection_names_the_backend ... ok
test backend::the_variable_selects_one_backend ... ok
test backend::the_rust_bench_runs_loaded_modules ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 53 filtered out; finished in 7.60s

    Finished `test` profile [unoptimized] target(s) in 0.29s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run contract` - exit 0

```
test scenario::trace::tests::deviation_is_the_largest_absolute_difference_with_its_time ... ok
test scenario::trace::tests::largest_rise_is_the_biggest_step_up_and_negative_on_a_decay ... ok
test scenario::trace::tests::between_keeps_half_open_windows_and_an_empty_window_panics_naming_it ... ok
test scenario::trace::tests::settled_into_is_the_first_row_from_which_every_row_stays_inside ... ok
test waveform::tests::a_time_outside_the_result_is_none ... ok
test scenario::stimulus::tests::a_stimulus_is_applied_to_the_session_and_its_drives_and_sets_land ... ok
test scenario::stimulus::tests::a_refused_action_is_returned_naming_it ... ok
test scenario::run::tests::a_completed_run_keeps_every_record_in_delivery_order ... ok
test scenario::run::tests::each_run_builds_in_its_own_directory ... ok
test scenario::run::tests::a_failed_run_is_kept_as_its_message_and_the_others_still_run ... ok

test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.67s

    Finished `test` profile [unoptimized] target(s) in 0.26s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
```

`Run irdigital` - exit 0

```
test digital::same_and_cast_type_print_and_check ... ok
test digital::integer_and_bit_functions_print ... ok
test digital::a_settle_event_is_built_checked_and_printed ... ok
test digital::carriers_and_drives_print ... ok
test digital::a_defective_digital_body_gives_one_entry_per_defect ... ok
test digital::no_value_type_is_flagged ... ok
test digital::events_and_reactions_print ... ok
test digital::integers_and_their_operators_print ... ok
test digital::the_core_prints_are_unchanged ... ok
test digital::the_buck_slice_bodies_pass_check_and_print_as_their_golden_texts ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 138 filtered out; finished in 0.04s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.77s

    Finished `test` profile [unoptimized] target(s) in 0.16s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run frozen` - exit 0

```
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::a_settle_event_is_refused_by_name ... ok
test frozen::resolved_forms_are_refused_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.08s

    Finished `test` profile [unoptimized] target(s) in 0.56s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run planshape` - exit 0

```
test digital_shape::a_settle_event_reads_the_global_settle_pin ... ok
test digital_shape::only_a_literal_positive_delay_is_later ... ok
test digital_shape::the_drive_layout_appends_a_plain_driving_byte ... ok
test digital_shape::a_reaction_lists_its_events_reads_and_statements ... ok
test digital_shape::an_event_is_an_event_pin_and_its_function ... ok
test digital_shape::an_if_lists_its_then_statement_before_its_else ... ok
test digital_shape::an_option_carrier_pin_is_presence_then_payload ... ok
test digital_shape::carriers_are_discrete_pins_that_hold_the_value_only ... ok
test digital_shape::a_probing_reaction_reads_the_continuous_pin ... ok
test digital_shape::every_buck_slice_shape_validates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 0.06s

    Finished `test` profile [unoptimized] target(s) in 0.22s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run dpwm` - exit 0

```
running 3 tests
test dpwm::the_oscillator_toggles_every_half_period ... ok
test dpwm::the_dpwm_dithers_keeps_dead_time_and_never_overlaps ... ok
test dpwm::two_runs_give_the_same_changes ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 6.86s

    Finished `test` profile [unoptimized] target(s) in 0.57s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```

`Run source_execution` - exit 0

```
test records::never_reports_each_rising_edge ... ok
test events::a_time_point_with_no_settle_reaction_adds_no_microstep_and_no_record ... ok
test records::log_carries_its_severity_and_its_text ... ok
test events::settle_runs_once_per_time_point_across_a_jump ... ok
test records::records_of_two_reactions_are_told_apart ... ok
test time::a_reaction_reads_now_and_static_from_source ... ok
test time::every_from_the_standard_library_fires_once_per_period ... ok
test events::settle_runs_at_the_operating_point_each_dc_point_and_the_last_instant ... ok
test time::rise_and_fall_fire_on_transitions ... ok
test records::records_of_two_reactions_at_different_statements_keep_their_texts ... ok

test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 54.14s

    Finished `test` profile [unoptimized] target(s) in 0.39s
     Running tests/source_execution/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/81febdf344ae1639/out/source_execution-81febdf344ae1639)
```

`Run pid` - exit 0

```
running 1 test
test pid::the_ramp_and_the_pid_follow_their_difference_equations ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 20.77s

    Finished `test` profile [unoptimized] target(s) in 0.24s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```

`Run boundary` - exit 0

```
running 3 tests
test boundary::the_comparator_trips_at_its_thresholds ... ok
test boundary::the_adc_commits_the_rounded_code_after_conversion_time ... ok
test boundary::a_carrier_change_is_a_time_point_and_starts_the_response ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 25.36s

    Finished `test` profile [unoptimized] target(s) in 0.80s
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/022cd56611a29f21/out/boundary-022cd56611a29f21)
```

`Run abisrc` - exit 0

```
running 2 tests
test abi_source::the_embedded_sources_are_the_abi_crate ... ok
test abi_source::the_abi_builds_with_rustc_alone ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 36 filtered out; finished in 0.74s

    Finished `test` profile [unoptimized] target(s) in 1.70s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run nets` - exit 0

```
running 4 tests
test digital_circuit::every_buck_slice_body_compiles_with_no_warning ... ok
test digital_circuit::carrier_ports_bind_to_design_nets ... ok
test digital_circuit::a_parent_signal_reaches_its_childrens_ports ... ok
test digital_circuit::a_net_starts_at_its_own_initial_value ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out; finished in 5.49s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```

`Run environment` - exit 0

```
running 1 test
test environment::a_compiled_reaction_and_drive_read_the_hosts_temperature_gmin_and_source_scale ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 1.48s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```
