# interpreter-removal proofs

**HEAD**: a9f47e220
**Tree**: clean
**Shell**: /bin/sh
**Result**: 37 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run boundaries / test workspace_shape::default_members_are_the_green_crates ... ok` | pass |
| C2 | `run gone / INTERPRETER CRATE GONE` | pass |
| C3 | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| C4 | `cargo test -p piperine-repository-guards` | pass |
| C5 | `run surface / NO BACKEND SURFACE` | pass |
| C6 | `run cli / test run::run_prints_header_records_blank_line_and_table ... ok` | pass |
| C7 | `run cli / test info::info_prints_params_ports_and_streams ... ok` | pass |
| C8 | `run cli / test run::the_backend_flag_is_an_unknown_argument ... ok` | pass |
| C9 | `run apilib / test request::tests::a_run_key_named_backend_is_an_unknown_key ... ok` | pass |
| C10 | `run py / test_session.py::test_the_backend_keyword_is_an_unknown_keyword PASSED` | pass |
| C11 | `run cli / test run::the_backend_variable_changes_nothing ... ok` | pass |
| C12 | `run pysurface / NO PYTHON BACKEND` | pass |
| C13 | `run cli / test commands::build_prints_one_line_per_run ... ok` | pass |
| C14 | `run compile / test rustc::a_missing_compiler_is_named_with_how_to_provide_one ... ok` | pass |
| C15 | `run apisession / test fusion::each_reason_a_run_is_not_fused_is_named ... ok` | pass |
| C16 | `run apisession / test session::describing_a_request_shows_the_values_a_run_derives_of_every_param_type ... ok` | pass |
| C17 | `run apisession / test session::describing_a_request_that_sets_no_param_builds_nothing ... ok` | pass |
| C18 | `run surface / NO BACKEND SURFACE` | pass |
| C19 | `run apilib / test params::tests::a_derive_of_a_design_that_was_not_compiled_is_e0802 ... ok` | pass |
| C20 | `run apihost / test derived::a_method_call_placement_derives_through_a_param_flag ... ok` | pass |
| C21 | `run coverage / COVERAGE LEDGER COMPLETE` | pass |
| C22 | `run plan / test body_shape::pins_come_in_the_declared_order ... ok` | pass |
| C23 | `run transpile / test limit_site::old_is_seed_or_last_by_age_and_static ... ok` | pass |
| C24 | `run twins / TWINS AGREE WITH NGSPICE` | pass |
| C25 | `run ledger / test the_parity_oracles_are_not_reduced ... ok` | pass |
| C26 | `run ledger / test every_proof_names_a_test_that_exists ... ok` | pass |
| C27 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C28 | `run docs / DOCUMENTS HAVE ONE PATH` | pass |
| C29 | `run booktext / BOOK HAS ONE PATH` | pass |
| C30 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C31 | `run book / test inventory_guard::every_block_of_the_book_has_one_row ... ok` | pass |
| C32 | `run book / test claims_guard::every_claim_row_is_a_sentence_of_its_chapter ... ok` | pass |
| C33 | `run structure / test the_architecture_document_names_every_step_and_owner ... ok` | pass |
| C34 | `run docs / DOCUMENTS HAVE ONE PATH` | pass |
| C35 | `walk - the Handoff of T42 names the artifact version and the user's review` | pass (Walked) |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite` | pass |

## Output

`Run boundaries` - exit 0

```
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test workspace_shape::the_python_binding_library_stays_optional_behind_the_python_feature ... ok
test workspace_shape::state_records_the_digital_performance_decision ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test workspace_shape::state_records_the_device_abi_decision ... ok
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok
test crate_boundaries::analog_sources_name_no_digital_type ... ok
test crate_boundaries::digital_sources_name_no_analog_type ... ok
test crate_boundaries::the_function_kind_is_decided_in_the_abi_crate ... ok
test inventory_types::no_type_of_the_inventory_is_defined_in_two_crates ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.69s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/boundaries/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`Run gone` - exit 0

```
INTERPRETER CRATE GONE
```

`Run surface` - exit 0

```
NO BACKEND SURFACE
```

`Run cli` - exit 0

```
test run::run_prints_header_records_blank_line_and_table ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::an_option_cell_prints_none_or_the_value ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::a_first_compile_is_announced_on_stderr ... ok
test run::the_backend_variable_changes_nothing ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 119 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 60.80s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/commands/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-cli/da86b0a80f78443d/out/commands-da86b0a80f78443d)
```

`Run apilib` - exit 0

```
test verdict::tests::only_a_false_pass_fails_a_check ... ok
test verdict::tests::a_negative_margin_does_not_fail ... ok
test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok
test request::tests::option_keys_are_read_for_every_analysis ... ok
test request::tests::tolerance_keys_must_be_positive ... ok
test table::tests::a_sensitivity_table_has_a_row_per_with_respect_to ... ok
test settings::tests::a_settings_failure_is_the_hosts_backend_failure ... ok
test settings::tests::a_named_compiler_and_the_cache_are_kept_in_the_settings ... ok
test failure::report::tests::a_language_diagnostic_has_its_code_file_line_excerpt_and_stage ... ok
test session::tests::set_at_refuses_a_structural_param_after_the_start_before_the_run ... ok

test result: ok. 92 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.09s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running unittests src/lib.rs (/var/tmp/piperine-target-interp/debug/build/piperine-api/b650e71e59e337ad/out/piperine_api-b650e71e59e337ad)
```

`Run py` - exit 0

```
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_table.py::test_empty_missing_and_ambiguous_columns PASSED [ 95%]
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_verdict.py::test_a_passing_run_reports_its_checks PASSED [ 96%]
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_verdict.py::test_a_failing_check_is_reported_verbatim PASSED [ 96%]
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_verdict.py::test_a_model_fatal_is_a_verdict_not_an_exception PASSED [ 97%]
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_verdict.py::test_targets_keep_the_last_margin_and_never_fail_a_run PASSED [ 98%]
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_verdict.py::test_a_negative_target_does_not_fail_a_passing_require PASSED [ 98%]
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_verdict.py::test_a_verdict_before_a_completed_run_refuses PASSED [ 99%]
../../home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_verdict.py::test_a_failed_run_has_no_verdict PASSED [100%]

============================= 155 passed in 53.37s =============================
🍹 Building a mixed python/rust project
🐍 Found CPython 3.13 at /usr/bin/python3
🔗 Found pyo3 bindings with abi3-py3.11 support
    Finished `dev` profile [unoptimized] target(s) in 0.10s
📦 Built wheel for abi3 Python ≥ 3.11 to /var/tmp/piperine-interp-wheels/piperine-0.4.0-cp311-abi3-manylinux_2_39_x86_64.whl
```

`Run pysurface` - exit 0

```
NO PYTHON BACKEND
```

`Run compile` - exit 0

```
test compiled::the_compiled_divider_solves ... ok
test compiled::the_netlist_binds_whatever_supplies_the_modules ... ok
test circuits::one_module_per_body_with_behaviour_or_a_held_node ... ok

test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 78.20s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/compile/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-transpile/974fb322b86ca93e/out/compile-974fb322b86ca93e)

thread '<unnamed>' (2518520) panicked at /var/tmp/piperine-tmp-interp/.tmpP6d2xK/cache/rust/.staging-af6141310c61991355b9c980a49da4bb-2516187-533/mutated.rs:69:75:
boom at 200
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (2518520) panicked at /var/tmp/piperine-tmp-interp/.tmpP6d2xK/cache/rust/.staging-af6141310c61991355b9c980a49da4bb-2516187-533/mutated.rs:69:75:
boom at 300
```

`Run apisession` - exit 0

```
test session::a_run_compiles_once_and_never_during_an_analysis ... ok
test session::a_session_returns_the_statistics_of_its_last_transient ... ok
test session::an_integer_param_set_by_text_in_range ... ok
test session::an_integer_above_2_pow_53_is_set_exactly has been running for over 60 seconds
test session::an_option_param_set_to_a_value_or_none ... ok
test session::an_undriven_top_port_without_default_refuses_the_analysis ... ok
test session::an_unknown_variant_is_e0802_listing_the_variants ... ok
test session::a_structural_params_bad_text_is_e0802 ... ok
test session::params_passed_through_a_wrappers_placement_run ... ok
test session::an_integer_above_2_pow_53_is_set_exactly ... ok

test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 155.68s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/session/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-api/ada7eb04138ad3e1/out/session-ada7eb04138ad3e1)
```

`Run apihost` - exit 0

```
test host_sources::a_node_port_tied_to_gnd_inside_is_still_refused_undriven ... ok
test host_actions::subscribe_before_the_run_narrows_the_streams ... ok
test host_patterns::a_logic_param_is_set_by_its_pattern ... ok
test host_patterns::a_logic_param_of_any_width_is_set_exactly_by_its_pattern ... ok
test host_sources::an_undriven_node_port_is_e0810 ... ok
test host_sources::corners_that_do_not_increase_are_e0802_and_need_a_transient ... ok
test host_sources::a_timed_source_change_is_a_jump ... ok
test host_patterns::a_logic_param_of_any_width_is_set_exactly_by_its_leaves ... ok
test number_widths::a_param_of_each_width_shows_its_default_and_is_set_by_text_in_its_own_format ... ok
test twins::every_twin_table_is_the_typed_oracle_the_python_host_is_held_to ... ok

test result: ok. 61 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 49.36s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/host/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-api/5c4e44524aa090e3/out/host-5c4e44524aa090e3)
```

`Run coverage` - exit 0

```
COVERAGE LEDGER COMPLETE
```

`Run plan` - exit 0

```
test structure_shape::a_guarded_cap_reads_its_when_sources ... ok
test structure_shape::a_derivative_site_has_a_rate_pin_and_two_terms ... ok
test structure_shape::a_param_changed_event_reads_the_params_changed_byte ... ok
test structure_shape::a_switch_branch_has_a_flow_pin_and_an_equation_term ... ok
test structure_shape::a_reached_carrier_is_a_port_pin ... ok
test structure_shape::a_guarded_limit_reads_its_enabled_sources ... ok
test structure_shape::a_param_previous_reads_its_previous_part ... ok
test structure_shape::unchecked_body::an_own_terminal_on_a_branch_is_a_plan_error_not_a_panic ... ok
test structure_shape::a_switch_equation_is_not_affine ... ok
test digital_shape::every_buck_slice_shape_validates ... ok

test result: ok. 73 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/shape/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-plan/135435a1431f5d2d/out/shape-135435a1431f5d2d)
```

`Run transpile` - exit 0

```
test terms_function::evaluating_twice_writes_the_same_bytes ... ok
test terms_function::environment_reads_come_from_pin_and_ambients ... ok
test terms_function::seeded_partials_are_the_dual_derivatives ... ok
test terms_function::the_terms_function_reads_the_stimulus_value ... ok
test terms_function::an_affine_term_is_constant_plus_folded_products ... ok
test terms_function::the_terms_function_reads_the_limit_value_untouched ... ok
test structure::an_executed_cap_that_is_not_finite_and_positive_is_e0509 has been running for over 60 seconds
test terms_function::the_terms_function_sums_addends_with_signs ... ok
test stimulus_site::a_stimulus_writes_its_phasor ... ok
test structure::an_executed_cap_that_is_not_finite_and_positive_is_e0509 ... ok

test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 103.87s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/analog/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-transpile/7f9a7c372fad2903/out/analog-7f9a7c372fad2903)
```

`Run twins` - exit 0

```
pss_rc: steps accepted 4000, rejected 0, dt_min floor hits 0
pss_rc: free-running steps 110 against ngspice's 101 points
tran_corner: steps accepted 252, rejected 1, dt_min floor hits 0
tran_corner: free-running steps 90 against ngspice's 20 points
tran_dq: steps accepted 1046, rejected 0, dt_min floor hits 0
tran_dq: free-running steps 237 against ngspice's 100 points
tran_jump: steps accepted 273, rejected 15, dt_min floor hits 2
tran_jump: free-running steps 94 against ngspice's 20 points
tran_rc: steps accepted 1000, rejected 0, dt_min floor hits 0
tran_rc: free-running steps 111 against ngspice's 100 points
uic_rc: steps accepted 1000, rejected 0, dt_min floor hits 0
uic_rc: free-running steps 104 against ngspice's 100 points
test deviation::the_table_covers_every_twin ... ok

test result: ok. 53 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 195.08s
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.07s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/proof_ledger.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run docs` - exit 0

```
DOCUMENTS HAVE ONE PATH
```

`Run booktext` - exit 0

```
BOOK HAS ONE PATH
```

`Run clibook` - exit 0

```
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_chapter_runs_each_new_analysis ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints has been running for over 60 seconds
test the_rc_output_blocks_are_what_the_binary_prints has been running for over 60 seconds
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 64.48s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/book.rs (/var/tmp/piperine-target-interp/debug/build/piperine-cli/c25dc52cf442aaad/out/book-c25dc52cf442aaad)
```

`Run book` - exit 0

```
test values::an_undriven_top_level_in_port_with_no_default_is_refused ... ok
test welcome::the_rc_step_charges_as_the_book_says ... ok
test values::a_param_has_a_default_a_check_and_a_binding_but_no_assignment ... ok
test welcome::si_suffixes_are_f64_and_a_plain_number_is_an_integer ... ok
test welcome::a_monitor_that_checks_every_edge_writes_one_record_per_edge ... ok
test welcome::the_inverter_drives_its_output_a_propagation_delay_after_its_input ... ok
test welcome::the_delayed_bench_steps_at_one_microsecond ... ok
test welcome::adding_or_removing_an_emit_gives_the_same_waveforms ... ok
test values::the_monitor_file_runs_its_window_monitor_its_adder_and_its_logic_peek ... ok
test welcome::the_status_paragraph_lists_what_is_still_refused_and_one_item_runs ... ok

test result: ok. 394 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 218.27s

    Finished `test` profile [unoptimized] target(s) in 0.25s
     Running tests/book/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine/ca69c2524026a4d0/out/book-ca69c2524026a4d0)
```

`Run structure` - exit 0

```
running 5 tests
test every_crate_states_its_purpose_and_module_map ... ok
test no_file_is_named_mod_rs ... ok
test every_crate_states_its_data_path_with_existing_types ... ok
test the_architecture_document_names_every_step_and_owner ... ok
test no_module_is_named_for_no_concern ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.76s

    Finished `test` profile [unoptimized] target(s) in 0.18s
     Running tests/structure.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/c463134007b3c030/out/structure-c463134007b3c030)
```

`cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` - exit 0

```
Finished `dev` profile [unoptimized] target(s) in 0.61s
```

`cargo test -p piperine-repository-guards` - exit 0

```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.28s
     Running unittests src/lib.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/3bf5115dffcd88e1/out/piperine_repository_guards-3bf5115dffcd88e1)
     Running unittests src/bin/repoint.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/34027a16528d0fd4/out/repoint-34027a16528d0fd4)
     Running tests/authoring.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/468cd494bb245ec4/out/authoring-468cd494bb245ec4)
     Running tests/boundaries/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
     Running tests/documentation.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
     Running tests/naming.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/834fc487cee64957/out/naming-834fc487cee64957)
     Running tests/ownership.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/3001d25728aaff22/out/ownership-3001d25728aaff22)
     Running tests/proof_ledger.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
     Running tests/structure.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/c463134007b3c030/out/structure-c463134007b3c030)
     Running tests/suite/main.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
     Running tests/worklists.rs (/var/tmp/piperine-target-interp/debug/build/piperine-repository-guards/e90c51662b219382/out/worklists-e90c51662b219382)
   Doc-tests piperine_repository_guards
```
