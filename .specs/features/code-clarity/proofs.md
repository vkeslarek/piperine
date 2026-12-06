# code-clarity proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 63 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run structure / test every_crate_states_its_purpose_and_module_map ... ok` | pass |
| C2 | `run structure / test no_module_is_named_for_no_concern ... ok` | pass |
| C2 | `run structure / test no_file_is_named_mod_rs ... ok` | pass |
| C3 | `run boundaries / test the_dependency_graph_is_the_documented_one ... ok` | pass |
| C3 | `run boundaries / test no_type_of_the_inventory_is_defined_in_two_crates ... ok` | pass |
| C4 | `run ownership / test no_free_function_outside_the_language_exceptions ... ok` | pass |
| C5 | `run ownership / test every_owner_of_the_design_exists_and_has_its_methods ... ok` | pass |
| C6 | `run naming / test every_declared_name_is_words_or_glossary ... ok` | pass |
| C7 | `run ownership / test an_inherent_impl_lives_with_its_type ... ok` | pass |
| C7 | `run naming / test no_bare_type_name_is_declared_twice ... ok` | pass |
| C8 | `run worklists / test every_long_function_of_the_inventory_has_a_verdict ... ok` | pass |
| C8 | `run ownership / test no_allow_hides_a_design_problem ... ok` | pass |
| C9 | `run worklists / test every_single_implementor_trait_is_removed_or_justified ... ok` | pass |
| C9 | `run refusals / test p0001_is_worded_in_one_place ... ok` | pass |
| C9 | `run refusals / test every_refused_form_has_a_row ... ok` | pass |
| C9 | `run refusals / test the_unswept_count_only_shrinks ... ok` | pass |
| C10 | `run structure / test every_crate_states_its_data_path_with_existing_types ... ok` | pass |
| C11 | `run structure / test the_architecture_document_names_every_step_and_owner ... ok` | pass |
| C12 | `run twins / test the_two_backends_print_the_same_bytes ... ok` | pass |
| C12 | `run golden / test the_five_core_bodies_print_as_the_golden_files ... ok` | pass |
| C12 | `run book / test every_block_of_the_book_has_one_row ... ok` | pass |
| C12 | `cargo test -p piperine-parity --test parity` | pass |
| C13 | `run book / test every_row_names_an_existing_test ... ok` | pass |
| C13 | `cargo test -p piperine --test book` | pass |
| C14 | `run documentation / test every_item_is_documented ... ok` | pass |
| C15 | `run documentation / test every_crate_denies_missing_docs ... ok` | pass |
| C16 | `run documentation / test no_feature_or_task_id_in_a_doc_comment ... ok` | pass |
| C17 | `run naming / test no_renamed_name_survives_in_a_comment ... ok` | pass |
| C18 | `run refusals / test p0001_does_not_name_a_milestone ... ok` | pass |
| C19 | `run variadics / test a_user_function_declares_and_calls_a_named_variadic ... ok` | pass |
| C19 | `run variadics / test a_user_wrapper_forwards_its_fields ... ok` | pass |
| C19 | `run variadics / test a_bang_form_is_a_parse_error ... ok` | pass |
| C19 | `run stddecl / test option_range_and_iterator_are_std_declarations ... ok` | pass |
| C19 | `run stddecl / test every_kept_special_case_has_its_written_reason ... ok` | pass |
| C19 | `run stddecl / test an_analysis_kind_is_written_with_its_enum ... ok` | pass |
| C19 | `run variadics / test an_optional_parameter_wins_over_a_field_of_its_name ... ok` | pass |
| C20 | `run stddecl / test every_builtin_is_declared_in_std ... ok` | pass |
| C20 | `run stddecl / test no_std_item_is_found_by_its_spelling ... ok` | pass |
| C20 | `run stddecl / test every_method_of_the_appendix_catalogue_is_declared_in_std ... ok` | pass |
| C20 | `run stddecl / test include_str_is_a_std_function ... ok` | pass |
| C21 | `run specstructure / test the_revision_note_names_every_special_case_removed ... ok` | pass |
| C21 | `run book / test every_row_names_an_existing_test ... ok` | pass |
| C22 | `run srcio / test emit_writes_the_records_it_wrote_before ... ok` | pass |
| C22 | `run srcio / test finish_and_check_are_the_writers_of_the_reserved_streams ... ok` | pass |
| C22 | `run srcio / test a_user_wrapper_over_emit_writes_the_record ... ok` | pass |
| C23 | `grep -q '^## 3. The test suite (CC-12)' .specs/features/code-clarity/findings.md` | pass |
| C24 | `run worklists / test every_duplicate_of_the_inventory_has_a_verdict ... ok` | pass |
| C24 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C25 | `run suite / test no_crate_has_more_targets_than_its_plan ... ok` | pass |
| C25 | `run suite / test every_integration_target_declares_its_scope ... ok` | pass |
| C26 | `run ownership / test no_free_helper_function_in_test_code ... ok` | pass |
| C26 | `run suite / test no_test_support_is_shared_by_path ... ok` | pass |
| C26 | `run suite / test no_allow_in_test_code ... ok` | pass |
| C27 | `run ledger / test every_proof_names_a_test_that_exists ... ok` | pass |
| C27 | `run ledger / test every_inventory_row_names_a_test_that_exists ... ok` | pass |
| C27 | `run ledger / test the_parity_oracles_are_not_reduced ... ok` | pass |
| C28 | `run suite / test the_suite_report_has_before_and_after ... ok` | pass |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite` | pass |
| Build | `cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --te` | pass |
| Build | `cargo test -p piperine-api --test buck_long --no-run 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-cli --test buck --test book_buck --no-run 2>&1 / tee /dev/stderr / (! grep -qE '^(warni` | pass |
| Build | `cargo test -p piperine --test buck_scenarios --test book_buck --no-run 2>&1 / tee /dev/stderr / (! grep -qE '^` | pass |

## Output

`Run structure` - exit 0

```
running 5 tests
test no_file_is_named_mod_rs ... ok
test every_crate_states_its_purpose_and_module_map ... ok
test the_architecture_document_names_every_step_and_owner ... ok
test no_module_is_named_for_no_concern ... ok
test every_crate_states_its_data_path_with_existing_types ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.77s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/structure.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/c463134007b3c030/out/structure-c463134007b3c030)
```

`Run boundaries` - exit 0

```
test workspace_shape::default_members_are_the_green_crates ... ok
test workspace_shape::instructions_list_the_kept_crates ... ok
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test workspace_shape::examples_hold_only_package_sources ... ok
test dependency_graph::the_dependency_graph_is_the_documented_one ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok
test crate_boundaries::digital_sources_name_no_analog_type ... ok
test crate_boundaries::analog_sources_name_no_digital_type ... ok
test inventory_types::no_type_of_the_inventory_is_defined_in_two_crates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.04s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/boundaries/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`Run ownership` - exit 0

```
running 5 tests
test no_allow_hides_a_design_problem ... ok
test no_free_function_outside_the_language_exceptions ... ok
test an_inherent_impl_lives_with_its_type ... ok
test no_free_helper_function_in_test_code ... ok
test every_owner_of_the_design_exists_and_has_its_methods ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.97s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/ownership.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/3001d25728aaff22/out/ownership-3001d25728aaff22)
```

`Run naming` - exit 0

```
running 5 tests
test no_bare_type_name_is_declared_twice ... ok
test the_rename_map_is_complete_and_collision_free ... ok
test every_declared_name_is_words_or_glossary ... ok
test every_member_path_of_a_comment_names_a_member_of_its_type ... ok
test no_renamed_name_survives_in_a_comment ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.91s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/naming.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/834fc487cee64957/out/naming-834fc487cee64957)
```

`Run worklists` - exit 0

```
running 5 tests
test every_single_implementor_trait_is_removed_or_justified ... ok
test every_long_function_of_the_inventory_has_a_verdict ... ok
test every_duplicate_of_the_inventory_has_a_verdict ... ok
test every_unnamed_test_has_exactly_one_verdict ... ok
test every_test_only_item_has_a_verdict ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.63s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/worklists.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/e90c51662b219382/out/worklists-e90c51662b219382)
```

`Run refusals` - exit 0

```
test the_catch_all_refusal_files_are_gone ... ok
test each_form_words_live_in_one_row ... ok
test the_unswept_count_only_shrinks ... ok
test every_refused_form_has_a_row ... ok
test every_gap_owner_names_a_gaps_row ... ok
test p0001_does_not_name_a_milestone ... ok
test p0001_is_worded_in_one_place ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-plan v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-plan)
   Compiling piperine-transpile v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-transpile)
   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 2.73s
     Running tests/refusals.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/17e61087fe518d54/out/refusals-17e61087fe518d54)
```

`Run twins` - exit 0

```
running 6 tests
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.14s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run golden` - exit 0

```
running 7 tests
test a_keyword_identifier_is_raw_and_the_abi_name_is_not ... ok
test a_body_without_analog_prints_no_terms_function ... ok
test each_function_is_a_generic_fn_and_each_body_a_device_mod ... ok
test every_item_sits_under_its_path_and_origin ... ok
test the_five_core_bodies_print_as_the_golden_files ... ok
test transpiling_twice_gives_the_same_bytes ... ok
test a_design_with_nothing_to_run_has_no_module ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.82s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/golden.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/f541f6c57ca46f75/out/golden-f541f6c57ca46f75)
```

`Run book` - exit 0

```
test inventory_guard::a_model_across_blocks_names_one_test ... ok
test inventory_guard::a_verdict_fits_its_block ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::refused_rows_and_gaps_section_11_agree ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_reads_every_block ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.12s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run documentation` - exit 0

```
running 3 tests
test no_feature_or_task_id_in_a_doc_comment ... ok
test every_item_is_documented ... ok
test every_crate_denies_missing_docs ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.68s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/documentation.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
```

`Run variadics` - exit 0

```
test a_named_variadic_parameter_and_its_arguments_parse_and_print ... ok
test the_object_model_keeps_the_variadic_parameters ... ok
test an_optional_parameter_wins_over_a_field_of_its_name ... ok
test a_repeated_field_is_refused ... ok
test a_user_wrapper_forwards_its_fields ... ok
test a_field_type_must_implement_record_value ... ok
test a_user_function_declares_and_calls_a_named_variadic ... ok
test a_named_variadic_must_be_last_and_bounded_by_record_fields ... ok
test a_bare_identifier_is_a_field_of_its_own_name ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.56s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.35s
     Running tests/named_variadics.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d9e53d3f48fc0bf8/out/named_variadics-d9e53d3f48fc0bf8)
```

`Run stddecl` - exit 0

```
test every_method_of_the_appendix_catalogue_is_declared_in_std ... ok
test a_trait_bound_the_compiler_satisfies_checks_and_refuses_by_e0187 ... ok
test a_model_may_declare_its_own_ddt ... ok
test every_language_item_is_found_in_the_embedded_std ... ok
test an_analysis_kind_is_written_with_its_enum ... ok
test include_str_is_a_std_function ... ok
test no_std_item_is_found_by_its_spelling ... ok
test option_range_and_iterator_are_std_declarations ... ok
test section_19_rule_11_field_types_are_repr_types_or_str ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.96s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.48s
     Running tests/std_declarations.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/cf37868257358433/out/std_declarations-cf37868257358433)
```

`Run specstructure` - exit 0

```
test codes::no_owned_code_is_raised ... ok
test structure::the_revision_note_names_every_special_case_removed ... ok
test structure::every_internal_link_of_the_specification_names_a_heading_that_exists ... ok
test codes::this_features_codes_are_all_raised ... ok
test book::the_chapter_has_a_part_per_namespace ... ok
test book::the_chapter_names_every_core_name ... ok
test book::packages_and_cheatsheet_name_std ... ok
test book::the_chapter_names_every_prelude_export ... ok
test book::chapter_blocks_build_against_std ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.28s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.42s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
```

`Run srcio` - exit 0

```
test tables::linear_table_model_is_the_interpolation_at_op_and_dc_sweep ... ok
test records::emit_writes_the_records_it_wrote_before ... ok
test traces::a_trace_writes_one_record_per_evaluation_with_path_analysis_instant_and_iteration ... ok
test traces::traces_are_recorded_only_for_a_named_stream ... ok
test traces::a_trace_under_an_if_writes_only_when_executed ... ok
test traces::traces_of_a_rejected_step_stay ... ok
test session::simparam_runs_in_a_definition_and_a_selector_with_one_value ... ok
test traces::an_ac_or_noise_sweep_writes_no_trace_beyond_its_operating_point ... ok
test traces::a_trace_changes_no_solution ... ok
test traces::a_trace_written_through_a_fn_is_the_trace_of_its_call ... ok

test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 17.51s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_io/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/af5aee2ccab53838/out/source_io-af5aee2ccab53838)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.32s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run suite` - exit 0

```
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::no_disabled_test_code ... ok
test test_code::no_test_support_is_shared_by_path ... ok
test test_code::no_allow_in_test_code ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok
test target_plan::no_crate_has_more_targets_than_its_plan ... ok
test suite_report::the_suite_report_has_before_and_after ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.05s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`cargo test -p piperine-parity --test parity` - exit 0

```
test tran::tran_floor ... ok
test tran::tran_dq ... ok
test backends::both_backends_agree_on_the_core_circuits ... ok
test tran::tran_jump ... ok
test tran::uic_rc ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::tran_rc ... ok
test deviation::the_table_covers_every_twin has been running for over 60 seconds
test deviation::the_table_covers_every_twin ... ok

test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 65.78s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`cargo test -p piperine --test book` - exit 0

```
test values::a_param_has_a_default_a_check_and_a_binding_but_no_assignment ... ok
test welcome::the_rc_project_holds_its_operating_point_and_its_netlist ... ok
test welcome::a_monitor_that_checks_every_edge_writes_one_record_per_edge ... ok
test welcome::the_rc_step_charges_as_the_book_says ... ok
test welcome::si_suffixes_are_f64_and_a_plain_number_is_an_integer ... ok
test welcome::the_inverter_drives_its_output_a_propagation_delay_after_its_input ... ok
test welcome::adding_or_removing_an_emit_gives_the_same_waveforms ... ok
test welcome::the_delayed_bench_steps_at_one_microsecond ... ok
test values::the_monitor_file_runs_its_window_monitor_its_adder_and_its_logic_peek ... ok
test welcome::the_status_paragraph_lists_what_is_still_refused_and_one_item_runs ... ok

test result: ok. 358 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 98.90s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`grep -q '^## 3. The test suite (CC-12)' .specs/features/code-clarity/findings.md` - exit 0

```
(no output)
```
