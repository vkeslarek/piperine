# python-host proofs

**HEAD**: 87749463e
**Tree**: clean
**Shell**: /bin/sh
**Result**: 169 pass, 1 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run py / test_import.py::test_the_facade_imports_the_native_extension PASSED` | pass |
| C1 | `run py / test_import.py::test_the_wheel_carries_the_stable_abi_tag_of_the_floor PASSED` | pass |
| C1 | `run py / test_import.py::test_the_package_is_imported_from_the_installation_not_the_checkout PASSED` | pass |
| C1 | `run setup / test_setup.py::test_init_creates_the_environment_and_the_test PASSED` | pass |
| C2 | `run guards / default_members_are_the_green_crates ... ok` | pass |
| C2 | `run guards / the_python_binding_library_stays_optional_behind_the_python_feature ... ok` | pass |
| C2 | `run guards / only_the_python_crate_manifest_names_the_python_library ... ok` | pass |
| C3 | `run py / test_project.py::test_a_package_opens_and_lists_its_runs_in_manifest_order PASSED` | pass |
| C3 | `run py / test_project.py::test_a_lone_file_opens_with_no_run_table PASSED` | pass |
| C3 | `run py / test_project.py::test_a_file_under_the_package_src_is_refused PASSED` | pass |
| C4 | `run py / test_session.py::test_a_named_run_is_selected PASSED` | pass |
| C4 | `run py / test_session.py::test_the_sole_run_is_selected_without_a_name PASSED` | pass |
| C4 | `run py / test_session.py::test_no_name_with_several_runs_is_no_run_error PASSED` | pass |
| C4 | `run py / test_session.py::test_an_unknown_run_name_is_no_run_error PASSED` | pass |
| C4 | `run py / test_session.py::test_a_lone_file_needs_an_analysis PASSED` | pass |
| C4 | `run py / test_session.py::test_session_path_is_the_project_session_alias PASSED` | pass |
| C5 | `run py / test_session.py::test_an_unknown_keyword_is_request_error_p0010 PASSED` | pass |
| C5 | `run py / test_session.py::test_a_bad_keyword_value_is_request_error_p0010 PASSED` | pass |
| C5 | `run py / test_session.py::test_time_resolution_is_the_resolution_alias PASSED` | pass |
| C5 | `run py / test_session.py::test_the_backend_keyword_then_environment_then_key_then_rust PASSED` | pass |
| C5 | `run py / test_session.py::test_a_bad_backend_keyword_and_a_bad_environment_value_are_p0010 PASSED` | pass |
| C5 | `run py / test_python_edges.py::test_an_unknown_backend_name_is_the_request_error_p0010 PASSED` | pass |
| C5 | `run py / test_python_edges.py::test_a_command_line_output_key_is_refused_not_ignored PASSED` | pass |
| C5 | `run py / test_book.py::test_a_keyword_the_library_refuses_is_a_request_error PASSED` | pass |
| C5 | `run api / the_selected_backend_is_the_flag_then_the_variable_then_the_key_then_rust ... ok` | pass |
| C5 | `run py / test_request_keys.py::test_a_tolerance_reaches_the_design[reltol-0.0001] PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_a_tolerance_reaches_the_design[abstol-1e-13] PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_a_tolerance_reaches_the_design[vntol-2e-06] PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_a_tolerance_reaches_the_design[trtol-5.0] PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_a_tolerance_changes_the_transient PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_simparam_entries_are_read_by_name PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_a_nodeset_selects_the_operating_point_of_a_bistable_node PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_a_round_count_is_a_positive_whole_number[maxrounds] PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_a_round_count_is_a_positive_whole_number[maxmicro] PASSED` | pass |
| C5 | `run py / test_request_keys.py::test_streams_replace_the_streams_the_run_records PASSED` | pass |
| C5 | `run py / test_metadata.py::test_a_bool_is_no_number_for_a_real_param PASSED` | pass |
| C6 | `run py / test_run.py::test_manifest_output_destinations_create_no_files PASSED` | pass |
| C6 | `run py / test_run.py::test_a_second_run_is_the_rust_refusal PASSED` | pass |
| C6 | `run py / test_errors.py::test_the_library_prints_nothing PASSED` | pass |
| C6 | `run py / test_book.py::test_a_second_run_is_a_backend_error_and_a_refused_keyword_is_a_request_error_of_the_ho` | pass |
| C7 | `run py / test_host_surface.py::test_the_checked_in_table_covers_the_installed_host_surface PASSED` | pass |
| C7 | `run py / test_host_surface.py::test_a_changed_signature_fails_the_gate PASSED` | pass |
| C7 | `run py / test_host_surface.py::test_a_changed_default_or_shape_fails_the_gate PASSED` | pass |
| C7 | `run py / test_host_surface.py::test_a_reordered_parameter_list_fails_the_gate PASSED` | pass |
| C7 | `run py / test_host_surface.py::test_a_default_that_is_not_none_fails_the_gate_unless_reviewed PASSED` | pass |
| C8 | `run py / test_host_surface.py::test_every_signature_adaptation_names_a_bound_row PASSED` | pass |
| C9 | `run py / test_host_surface.py::test_a_missing_binding_and_an_unbound_rust_member_each_fail PASSED` | pass |
| C9 | `run py / test_host_surface.py::test_a_removed_native_binding_fails_the_gate PASSED` | pass |
| C9 | `run py / test_request_keys.py::test_every_rust_request_key_is_a_python_keyword_or_a_reviewed_exception PASSED` | pass |
| C10 | `run py / test_host_surface.py::test_a_stale_row_a_wildcard_and_a_changed_member_each_fail PASSED` | pass |
| C11 | `run py / test_host_surface.py::test_a_stale_row_a_wildcard_and_a_changed_member_each_fail PASSED` | pass |
| C11 | `run py / test_host_surface.py::test_every_signature_adaptation_names_a_bound_row PASSED` | pass |
| C12 | `run py / test_table.py::test_columns_preserve_names_and_order PASSED` | pass |
| C12 | `run py / test_table.py::test_arrays_are_read_only_snapshots PASSED` | pass |
| C12 | `run py / test_table.py::test_empty_missing_and_ambiguous_columns PASSED` | pass |
| C12 | `run py / test_table.py::test_the_table_and_its_arrays_outlive_close PASSED` | pass |
| C12 | `run py / test_table.py::test_each_value_contract_row_has_its_exact_value_and_dtype PASSED` | pass |
| C12 | `run py / test_table.py::test_the_remaining_value_contract_rows_have_their_exact_dtype PASSED` | pass |
| C12 | `run py / test_python_edges.py::test_a_negative_column_index_counts_from_the_last_column PASSED` | pass |
| C13 | `run py / test_csv.py::test_csv_expands_composites_keeps_types_and_never_reruns PASSED` | pass |
| C13 | `run py / test_csv.py::test_a_write_failure_is_io_error_naming_the_path PASSED` | pass |
| C14 | `run py / test_dataframes.py::test_pandas_preserves_column_order_dtypes_and_typed_objects PASSED` | pass |
| C14 | `run py / test_dataframes.py::test_polars_preserves_column_order_dtypes_and_typed_objects PASSED` | pass |
| C14 | `run py / test_dataframes.py::test_pandas_keeps_duplicate_names_and_polars_refuses_them PASSED` | pass |
| C14 | `run py / test_dataframes.py::test_a_missing_dataframe_dependency_is_import_error PASSED` | pass |
| C14 | `run py / test_dataframes.py::test_neither_conversion_mutates_the_table PASSED` | pass |
| C15 | `run py / test_run.py::test_records_keep_delivery_order_and_source_fields PASSED` | pass |
| C15 | `run py / test_run.py::test_record_fields_use_the_value_contract PASSED` | pass |
| C15 | `run py / test_run.py::test_a_record_snapshot_never_consumes_the_records PASSED` | pass |
| C15 | `run py / test_run.py::test_a_failed_run_keeps_the_delivered_prefix_and_returns_no_table PASSED` | pass |
| C15 | `run py / test_run.py::test_records_remain_after_close PASSED` | pass |
| C16 | `run py / test_verdict.py::test_a_passing_run_reports_its_checks PASSED` | pass |
| C16 | `run py / test_verdict.py::test_a_failing_check_is_reported_verbatim PASSED` | pass |
| C16 | `run py / test_verdict.py::test_a_model_fatal_is_a_verdict_not_an_exception PASSED` | pass |
| C16 | `run py / test_verdict.py::test_targets_keep_the_last_margin_and_never_fail_a_run PASSED` | pass |
| C16 | `run py / test_verdict.py::test_a_negative_target_does_not_fail_a_passing_require PASSED` | pass |
| C16 | `run py / test_verdict.py::test_a_verdict_before_a_completed_run_refuses PASSED` | pass |
| C16 | `run py / test_verdict.py::test_a_failed_run_has_no_verdict PASSED` | pass |
| C17 | `run py / test_errors.py::test_every_failure_variant_has_its_exception PASSED` | pass |
| C17 | `run py / test_project.py::test_one_check_failure_raises_its_mapped_exception PASSED` | pass |
| C17 | `run py / test_project.py::test_several_check_failures_are_one_exception_group PASSED` | pass |
| C18 | `run py / test_errors.py::test_the_cli_report_is_the_exception_text PASSED` | pass |
| C18 | `run api / a_language_diagnostic_has_its_code_file_line_excerpt_and_stage ... ok` | pass |
| C18 | `run cli / check_writes_the_host_report_byte_for_byte ... ok` | pass |
| C18 | `run py / test_errors.py::test_a_diagnostics_error_carries_the_structured_diagnostics_in_order PASSED` | pass |
| C19 | `run py / test_host_surface.py::test_the_checked_in_table_covers_the_installed_host_surface PASSED` | pass |
| C19 | `run py / test_host_surface.py::test_the_gate_inspects_the_installed_module_not_only_the_stub PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_a_twin_matches_the_rust_host_values[divider] PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_a_twin_matches_the_rust_host_values[isrc_r] PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_a_twin_matches_the_rust_host_values[diode_series] PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_a_twin_matches_the_rust_host_values[diode_iv] PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_a_twin_matches_the_rust_host_values[diode_rev] PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_a_twin_matches_the_rust_host_values[ac_rc] PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_a_twin_matches_the_rust_host_values[tran_rc] PASSED` | pass |
| C20 | `run py / test_seven_twins.py::test_the_oracle_resolves_the_reverse_currents_a_loose_tolerance_would_hide PASSE` | pass |
| C21 | `run py / test_api_matrix.py::test_every_bound_operation_has_a_matrix_row_and_a_real_test PASSED` | pass |
| C21 | `run py / test_api_matrix.py::test_a_row_whose_test_does_not_call_the_member_fails_the_matrix PASSED` | pass |
| C22 | `run py / test_api_matrix.py::test_removing_a_row_or_a_test_fails_the_matrix PASSED` | pass |
| C22 | `run py / test_api_matrix.py::test_a_stale_row_and_an_uncovered_bound_operation_fail PASSED` | pass |
| C23 | `run py / test_api_matrix.py::test_the_matrix_uses_the_surface_keys_and_registers_the_seven_twins PASSED` | pass |
| C23 | `run py / test_api_matrix.py::test_the_matrix_runs_from_the_installed_package PASSED` | pass |
| C24 | `run py / test_metadata.py::test_a_structural_param_text_selects_its_shape_before_elaboration PASSED` | pass |
| C24 | `run py / test_metadata.py::test_an_exact_integer_and_a_wide_integer_keep_their_digits PASSED` | pass |
| C24 | `run py / test_metadata.py::test_an_out_of_range_param_text_is_the_rust_e0802 PASSED` | pass |
| C25 | `run py / test_metadata.py::test_metadata_keeps_parameter_order_where_text_and_structural_flags PASSED` | pass |
| C25 | `run py / test_metadata.py::test_metadata_lists_ports_and_streams PASSED` | pass |
| C25 | `run py / test_metadata.py::test_metadata_runs_no_analysis_and_the_run_still_works PASSED` | pass |
| C25 | `run py / test_source.py::test_a_dc_source_sets_the_operating_point PASSED` | pass |
| C25 | `run py / test_source.py::test_an_ac_source_sets_the_stimulus PASSED` | pass |
| C25 | `run py / test_source.py::test_a_pwl_source_lands_on_every_corner PASSED` | pass |
| C25 | `run py / test_source.py::test_an_undriven_node_port_is_e0810_and_there_is_no_implicit_source PASSED` | pass |
| C26 | `run py / test_analyses.py::test_op_returns_signal_and_value_in_print_order PASSED` | pass |
| C26 | `run py / test_analyses.py::test_dc_puts_the_swept_axis_first PASSED` | pass |
| C26 | `run py / test_analyses.py::test_ac_returns_frequency_magnitude_and_phase PASSED` | pass |
| C26 | `run py / test_analyses.py::test_transient_returns_time_then_the_printed_signals PASSED` | pass |
| C26 | `run py / test_analyses.py::test_noise_has_its_table_and_the_rust_report PASSED` | pass |
| C26 | `run py / test_analyses.py::test_tf_returns_quantity_and_value PASSED` | pass |
| C26 | `run py / test_analyses.py::test_pz_lists_poles_then_zeros PASSED` | pass |
| C26 | `run py / test_analyses.py::test_sens_has_one_row_per_with_respect_to PASSED` | pass |
| C26 | `run py / test_analyses.py::test_pss_returns_one_period_from_tstab PASSED` | pass |
| C27 | `run cli / py_init_creates_the_venv_and_the_test ... ok` | pass |
| C27 | `run setup / test_setup.py::test_init_creates_the_environment_and_the_test PASSED` | pass |
| C27 | `run setup / test_setup.py::test_init_leaves_the_manifest_unchanged PASSED` | pass |
| C28 | `run cli / py_init_names_the_failing_step ... ok` | pass |
| C28 | `run cli / py_init_flags_parse ... ok` | pass |
| C28 | `run cli / an_invalid_py_flag_is_a_usage_error ... ok` | pass |
| C29 | `run cli / py_init_run_writes_a_test_that_runs_it ... ok` | pass |
| C29 | `run cli / py_init_a_second_run_keeps_the_venv_and_the_test_until_forced ... ok` | pass |
| C29 | `run cli / py_alone_prints_its_help ... ok` | pass |
| C29 | `run setup / test_setup.py::test_the_generated_test_passes_in_that_environment PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_a_drive_and_a_set_at_at_zero_mix_before_the_analysis PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_a_later_drive_fires_the_reaction_at_its_time PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_a_timed_set_applies_after_the_step_to_its_time PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_drive_pattern_drives_a_four_state_port PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_set_text_writes_a_logic_param PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_every_drive_and_set_refusal_is_the_rust_code PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_subscribe_narrows_the_streams PASSED` | pass |
| C30 | `run py / test_host_actions.py::test_force_release_waits_read_and_run_until_are_absent PASSED` | pass |
| C30 | `run py / test_source.py::test_source_refusals_leave_the_session_as_it_was PASSED` | pass |
| C30 | `run py / test_source.py::test_a_timed_source_change_is_a_jump PASSED` | pass |
| C31 | `run py / test_runtime.py::test_other_python_threads_run_while_a_native_run_works PASSED` | pass |
| C31 | `run py / test_runtime.py::test_a_second_in_flight_operation_is_refused PASSED` | pass |
| C31 | `run py / test_runtime.py::test_a_closed_session_is_refused PASSED` | pass |
| C31 | `run py / test_runtime.py::test_no_user_callback_or_cancellation_is_exposed PASSED` | pass |
| C32 | `run py / test_backend.py::test_an_invalid_compiler_is_backend_error_with_its_cause_and_no_fallback PASSED` | pass |
| C32 | `run py / test_backend.py::test_an_unusable_cache_is_backend_error_naming_it PASSED` | pass |
| C32 | `run py / test_backend.py::test_built_reports_the_compiled_source PASSED` | pass |
| C32 | `run py / test_backend.py::test_backend_names_parse_and_session_type PASSED` | pass |
| C32 | `run cli / a_named_compiler_that_cannot_run_is_a_backend_error ... ok` | pass |
| C33 | `run py / test_plot.py::test_the_rc_transient_plot_has_the_expected_labels_and_values PASSED` | pass |
| C33 | `run py / test_plot.py::test_a_missing_plot_extra_is_import_error_naming_it PASSED` | pass |
| C33 | `run py / test_plot.py::test_an_unplottable_table_is_value_error PASSED` | pass |
| C33 | `run py / test_extras.py::test_the_extras_the_error_messages_name_are_declared PASSED` | pass |
| C33 | `run py / test_plot.py::test_a_plot_is_the_axes_of_every_numeric_column_against_the_first PASSED` | pass |
| C34 | `run py / test_book.py::test_every_python_listing_of_the_book_has_its_output PASSED` | pass |
| C34 | `run py / test_book.py::test_the_listing_prints_what_the_book_shows[ PASSED` | pass |
| C34 | `run book / the_python_listings_are_the_ones_the_installed_package_tests_run ... ok` | pass |
| C34 | `run py / test_book.py::test_the_buck_readme_sketch_is_marked_as_deferred_to_host_iii PASSED` | pass |
| C35 | `run clibook / every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C35 | `run book / the_rust_listings_build_and_print_what_the_book_shows ... ok` | pass |
| C35 | `run book / every_host_listing_selects_lines_inside_its_block ... ok` | pass |
| C35 | `run book / the_library_refuses_and_fails_as_the_chapter_says ... ok` | pass |
| C35 | `run book / the_python_only_claims_are_held_by_the_installed_package_test ... ok` | pass |
| C35 | `run book / the_python_outcome_claims_are_held_by_the_installed_package_test ... ok` | pass |
| Run guards | `cargo test -p piperine-repository-guards` | **fail** - exit 101 |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --te` | pass |
| Build | `cargo test -p piperine-api --test buck_long --no-run 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-cli --test buck --test book_buck --no-run 2>&1 / tee /dev/stderr / (! grep -qE '^(warni` | pass |
| Build | `cargo test -p piperine --test buck_scenarios --test book_buck --no-run 2>&1 / tee /dev/stderr / (! grep -qE '^` | pass |

## Output

`Run py` - exit 0

```
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_table.py::test_empty_missing_and_ambiguous_columns PASSED [ 95%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_verdict.py::test_a_passing_run_reports_its_checks PASSED [ 96%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_verdict.py::test_a_failing_check_is_reported_verbatim PASSED [ 96%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_verdict.py::test_a_model_fatal_is_a_verdict_not_an_exception PASSED [ 97%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_verdict.py::test_targets_keep_the_last_margin_and_never_fail_a_run PASSED [ 98%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_verdict.py::test_a_negative_target_does_not_fail_a_passing_require PASSED [ 98%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_verdict.py::test_a_verdict_before_a_completed_run_refuses PASSED [ 99%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_verdict.py::test_a_failed_run_has_no_verdict PASSED [100%]

============================= 158 passed in 42.67s =============================
🍹 Building a mixed python/rust project
🐍 Found CPython 3.13 at /var/tmp/piperine-python-venv/bin/python3
🔗 Found pyo3 bindings with abi3-py3.11 support
    Finished `dev` profile [unoptimized] target(s) in 0.09s
📦 Built wheel for abi3 Python ≥ 3.11 to /var/tmp/piperine-python-host-wheels/piperine-0.4.0-cp311-abi3-manylinux_2_39_x86_64.whl
```

`Run setup` - exit 0

```
============================= test session starts ==============================
platform linux -- Python 3.13.5, pytest-9.2.0, pluggy-1.7.0 -- /var/tmp/piperine-python-venv/bin/python3
rootdir: /home/keslarek/Git/piperine-python-host/crates/piperine-python
configfile: pyproject.toml
collecting ... collected 3 items

../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_setup.py::test_init_creates_the_environment_and_the_test PASSED [ 33%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_setup.py::test_the_generated_test_passes_in_that_environment PASSED [ 66%]
../../home/keslarek/Git/piperine-python-host/crates/piperine-python/tests/test_setup.py::test_init_leaves_the_manifest_unchanged PASSED [100%]

======================== 3 passed in 255.24s (0:04:15) =========================
```

`Run guards` - exit 101

```

test result: FAILED. 4 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.53s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running unittests src/lib.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/3bf5115dffcd88e1/out/piperine_repository_guards-3bf5115dffcd88e1)
     Running unittests src/bin/repoint.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/34027a16528d0fd4/out/repoint-34027a16528d0fd4)
     Running tests/boundaries/main.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
     Running tests/documentation.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
     Running tests/naming.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/834fc487cee64957/out/naming-834fc487cee64957)
     Running tests/ownership.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/3001d25728aaff22/out/ownership-3001d25728aaff22)
     Running tests/proof_ledger.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
     Running tests/structure.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/c463134007b3c030/out/structure-c463134007b3c030)
     Running tests/suite/main.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
     Running tests/worklists.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-repository-guards/e90c51662b219382/out/worklists-e90c51662b219382)
error: test failed, to rerun pass `-p piperine-repository-guards --test worklists`
```

`Run api` - exit 0

```
test verdict::tests::a_negative_margin_does_not_fail ... ok
test request::tests::tf_and_pz_need_input_and_output ... ok
test verdict::tests::a_record_of_another_stream_never_decides ... ok
test verdict::tests::a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive ... ok
test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok
test verdict::tests::only_a_false_pass_fails_a_check ... ok
test request::tests::tolerance_keys_must_be_positive ... ok
test request::tests::option_keys_are_read_for_every_analysis ... ok
test failure::report::tests::a_language_diagnostic_has_its_code_file_line_excerpt_and_stage ... ok
test session::tests::set_at_refuses_a_structural_param_after_the_start_before_the_run ... ok

test result: ok. 88 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s

    Finished `test` profile [unoptimized] target(s) in 0.31s
     Running unittests src/lib.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-api/70504ba1e17960f1/out/piperine_api-70504ba1e17960f1)
```

`Run cli` - exit 0

```
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::a_first_compile_is_announced_on_stderr ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::an_option_cell_prints_none_or_the_value ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test integrated::piperine_test_passes_pi_loop_and_threshold ... ok
test integrated::pi_loop_prints_no_failed_check_and_records_every_passing_one ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 118 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 34.03s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/commands/main.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run book` - exit 0

```
running 6 tests
test host::the_python_only_claims_are_held_by_the_installed_package_test ... ok
test host::the_python_outcome_claims_are_held_by_the_installed_package_test ... ok
test host::the_python_listings_are_the_ones_the_installed_package_tests_run ... ok
test host::every_host_listing_selects_lines_inside_its_block ... ok
test host::the_library_refuses_and_fails_as_the_chapter_says ... ok
test host::the_rust_listings_build_and_print_what_the_book_shows ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 359 filtered out; finished in 21.05s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-python-host-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test the_clipper_runs_as_the_book_prints ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.14s

    Finished `test` profile [unoptimized] target(s) in 0.22s
     Running tests/book.rs (/var/tmp/piperine-python-host-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```
