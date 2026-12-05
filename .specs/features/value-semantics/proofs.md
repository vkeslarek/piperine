# value-semantics proofs

**HEAD**: a8e9bdbb7
**Tree**: dirty - crates/piperine-repository-guards/allowances/proof_ledger.tsv
**Shell**: /bin/sh
**Result**: 41 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run errors / test every_reference_form_is_e0101_once ... ok` | pass |
| C2 | `run errors / test a_lifetime_is_e0905_static_included ... ok` | pass |
| C3 | `run errors / test a_slice_type_does_not_parse ... ok` | pass |
| C4 | `run errors / test binary_ampersand_and_star_still_parse ... ok` | pass |
| C5 | `run errors / test the_markers_are_reserved_words_with_a_help_each ... ok` | pass |
| C6 | `run errors / test let_mut_in_a_module_body_is_e0903 ... ok` | pass |
| C7 | `run errors / test e0102_and_e0331_are_raised_nowhere ... ok` | pass |
| C8 | `run srcvs / test a_let_without_mut_runs_in_a_function_a_reaction_and_analog ... ok` | pass |
| C9 | `run typesvs / test a_parameter_a_capture_and_a_body_let_are_not_places ... ok` | pass |
| C10 | `run srcvs / test an_assigned_loop_variable_does_not_change_the_loop ... ok` | pass |
| C11 | `run typesvs / test a_deferred_let_is_assigned_twice_and_never_read_first ... ok` | pass |
| C12 | `run srcvs / test a_closure_keeps_the_value_it_captured ... ok` | pass |
| C13 | `run srcvs / test a_callee_cannot_change_the_callers_local ... ok` | pass |
| C14 | `run srcvs / test a_value_is_read_twice ... ok` | pass |
| C15 | `run typesvs / test clone_and_copy_are_e0161_with_a_help ... ok` | pass |
| C16 | `run srcvs / test an_enum_without_copy_is_carried_and_compared ... ok` | pass |
| C17 | `run typesvs / test clone_as_a_method_is_e0161 ... ok` | pass |
| C18 | `run typesvs / test a_range_index_is_an_array_of_the_folded_length ... ok` | pass |
| C19 | `run typesvs / test a_range_bound_that_is_not_const_is_e0188 ... ok` | pass |
| C20 | `run typesvs / test a_range_index_out_of_the_array_is_refused ... ok` | pass |
| C21 | `run typesvs / test an_array_rest_pattern_binds_an_array ... ok` | pass |
| C22 | `run typesvs / test an_array_is_passed_as_itself ... ok` | pass |
| C23 | `run typesvs / test str_is_a_value_type_in_every_position ... ok` | pass |
| C24 | `run srcvs / test the_reporting_functions_emit_the_same_records ... ok` | pass |
| C25 | `run stdlib / test std_holds_no_removed_form ... ok` | pass |
| C26 | `run excerpts / test excerpts::every_part_seven_fence_is_in_its_file ... ok` | pass |
| C27 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C28 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C29 | `run hygiene / test no_msl_file_uses_a_removed_form ... ok` | pass |
| C30 | `run buckcli / test startup_prints_the_whole_start_on_its_grid ... ok` | pass |
| C31 | `run print / test the_printer_and_the_object_model_hold_no_removed_form ... ok` | pass |
| C32 | `run resolve / test resolve::builtin_table_matches_appendix_methods ... ok` | pass |
| C33 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C34 | `run booklang / test e0903_mut_is_not_a_word_of_the_language ... ok` | pass |
| C35 | `run booktypes / test e0101_nothing_is_lent ... ok` | pass |
| C36 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_move ... ok` | pass |
| C37 | `run goldens / test the_five_core_bodies_print_as_the_golden_files ... ok` | pass |
| C38 | `run iragg / test the_ir_holds_no_slice ... ok` | pass |
| C39 | `run iragg / test a_local_is_assignable_exactly_when_its_body_assigns_it ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-solver -p piperine-ir -p piperine-interpret` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run errors` - exit 0

```
test errors::statements_of_the_wrong_block_kind_report_e0404 ... ok
test errors::parse_phase_rows_report_their_codes ... ok
test errors::removed_rust_forms_report_targeted_messages ... ok
test errors::nesting_without_delimiters_is_also_bounded ... ok
test errors::depth_over_256_is_diagnostic_not_overflow ... ok
test errors::depth_limit_fits_8mib_stack_in_debug ... ok
test errors::flat_chain_past_4096_links_is_e0910 ... ok
test errors::comparison_lists_are_not_nesting ... ok
test errors::flat_chains_up_to_4096_links_are_not_nesting ... ok
test errors::flat_chains_survive_a_default_2_mib_thread ... ok

test result: ok. 51 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 2.39s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run srcvs` - exit 0

```
running 8 tests
test value_semantics::an_assigned_loop_variable_does_not_change_the_loop ... ok
test value_semantics::a_string_is_passed_and_compared_by_value ... ok
test value_semantics::an_enum_without_copy_is_carried_and_compared ... ok
test value_semantics::the_reporting_functions_emit_the_same_records ... ok
test value_semantics::a_callee_cannot_change_the_callers_local ... ok
test value_semantics::a_value_is_read_twice ... ok
test value_semantics::a_closure_keeps_the_value_it_captured ... ok
test value_semantics::a_let_without_mut_runs_in_a_function_a_reaction_and_analog ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 106 filtered out; finished in 6.11s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/source_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/ba73699157965daf/out/source_values-ba73699157965daf)
```

`Run typesvs` - exit 0

```
test value_semantics::a_range_index_is_an_array_of_the_folded_length ... ok
test value_semantics::a_range_index_out_of_the_array_is_refused ... ok
test value_semantics::an_array_rest_pattern_binds_an_array ... ok
test value_semantics::a_pattern_bound_name_is_a_place ... ok
test value_semantics::clone_as_a_method_is_e0161 ... ok
test value_semantics::a_let_without_mut_is_assigned_with_every_operator ... ok
test value_semantics::a_deferred_let_is_assigned_twice_and_never_read_first ... ok
test value_semantics::clone_and_copy_are_e0161_with_a_help ... ok
test value_semantics::str_is_a_value_type_in_every_position ... ok
test value_semantics::a_parameter_a_capture_and_a_body_let_are_not_places ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 76 filtered out; finished in 0.79s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run stdlib` - exit 0

```
test library::std_root_comment_names_the_namespaces ... ok
test library::std_has_no_unresolved_member ... ok
test library::prelude_reexports_every_namespace ... ok
test library::prelude_exports_equal_the_index ... ok
test library::std_root_declares_its_namespaces ... ok
test library::std_declares_no_core_name ... ok
test library::tgate_places_two_tran ... ok
test library::the_index_lists_stay_honest ... ok
test library::transient_is_the_kind_and_tran_the_module ... ok
test library::no_generics_group_item_is_refused_because_generic ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 5.20s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run excerpts` - exit 0

```
test excerpts::part_seven_examples_are_fragments ... ok
test excerpts::a_missing_item_is_named ... ok
test excerpts::the_reverse_guard_counts_only_valid_fences_by_whole_line ... ok
test excerpts::the_forward_guard_covers_part_seven ... ok
test excerpts::every_part_seven_fence_is_in_its_file ... ok
test excerpts::prelude_items_outside_part_seven_are_shown_pub ... ok
test excerpts::every_std_behavior_block_is_in_a_fence ... ok
test excerpts::the_reverse_guard_covers_std ... ok
test excerpts::every_std_item_is_in_a_fence ... ok
test excerpts::the_ahead_lists_hold_only_what_still_differs ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 59 filtered out; finished in 0.18s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.21s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run hygiene` - exit 0

```
test suite_hygiene::the_walk_covers_the_three_solver_crates ... ok
test suite_hygiene::root_targets_match_the_naming_rule ... ok
test suite_hygiene::every_integration_target_declares_its_scope ... ok
test suite_hygiene::no_msl_file_uses_a_removed_form ... ok
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.10s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run buckcli` - exit 0

```
running 8 tests
test the_buck_has_its_bench_and_two_runs ... ok
test idle_keeps_the_mode_off ... ok
test the_buck_runs_print_at_most_16_lines ... ok
test startup_prints_the_whole_start_on_its_grid ... ok
test startup_ends_within_3_millivolts_of_0_8_volts ... ok
test startup_ends_with_the_reference_at_128 ... ok
test piperine_test_passes_on_the_buck ... ok
test startup_prints_no_failed_check ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 37.45s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/1d93f3f99a4995bc/out/buck-1d93f3f99a4995bc)
```

`Run print` - exit 0

```
test print::raw_identifiers_print_with_their_prefix ... ok
test print::statement_and_hardware_docs_round_trip ... ok
test print::string_literals_are_printed_verbatim ... ok
test print::raw_strings_print_as_written ... ok
test print::field_shorthand_prints_as_written ... ok
test print::printer_preserves_docs_and_attributes ... ok
test print::the_printer_and_the_object_model_hold_no_removed_form ... ok
test print::roundtrip_ast_equal_over_corpus ... ok
test print::print_is_idempotent_over_corpus ... ok
test print::long_chains_print_without_overflow ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out; finished in 1.05s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run resolve` - exit 0

```
test resolve::boltzmann_constant_resolves_to_std_constants ... ok
test resolve::self_assoc_resolves_through_repr_supertrait ... ok
test resolve::embedded_std_builds_clean ... ok
test resolve::a_blanket_trait_out_of_scope_never_links ... ok
test resolve::unknown_repr_member_is_e0161 ... ok
test resolve::two_visible_blankets_keep_declaration_order ... ok
test resolve::self_assoc_missing_everywhere_is_e0161 ... ok
test resolve::embedded_std_declares_no_core_name ... ok
test resolve::prelude_source_items_are_visible_everywhere ... ok
test resolve::catalogue_traits_and_types_resolve ... ok

test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 224 filtered out; finished in 0.84s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run booklang` - exit 0

```
test language::nothing_converts_by_itself_and_a_condition_is_a_bool ... ok
test language::e0909_e0905_and_e0903_a_literal_too_large_a_character_and_a_keyword_as_a_name ... ok
test language::the_sum_below_listing_runs_with_the_literal_typed_by_its_use ... ok
test language::e0903_mut_is_not_a_word_of_the_language ... ok
test language::the_literal_forms_have_the_values_their_comments_give ... ok
test language::blocks_ifs_and_matches_are_expressions_with_one_value ... ok
test language::constants_and_functions_compute_before_and_during_the_run ... ok
test language::a_fault_ends_the_analysis_or_the_build_and_a_non_finite_value_ends_the_solve ... ok
test language::floats_of_every_width_and_wide_integers_run ... ok
test language::arithmetic_keeps_the_low_bits_and_as_converts_without_failing ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 345 filtered out; finished in 9.77s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run booktypes` - exit 0

```
test types::a_table_const_runs_where_a_top_reaches_it ... ok
test types::a_form_not_run_yet_is_stopped_before_the_run_with_p0001_naming_it ... ok
test types::optional_arguments_may_be_left_out_or_named ... ok
test types::e0161_copying_is_not_a_trait ... ok
test types::an_enum_is_matched_compared_and_printed_by_the_name_of_its_variant ... ok
test types::the_listings_still_on_the_way_are_refused_where_a_top_reaches_them ... ok
test types::an_option_is_read_with_its_methods_a_match_and_an_if_let ... ok
test types::tuples_and_structs_run_where_a_top_reaches_them ... ok
test types::the_forms_still_on_the_way_are_refused_where_the_solver_reaches_them ... ok
test types::an_impl_gives_a_type_its_constants_and_functions ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 9.19s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run twins` - exit 0

```
running 6 tests
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.80s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run goldens` - exit 0

```
running 7 tests
test a_keyword_identifier_is_raw_and_the_abi_name_is_not ... ok
test a_body_without_analog_prints_no_terms_function ... ok
test each_function_is_a_generic_fn_and_each_body_a_device_mod ... ok
test the_five_core_bodies_print_as_the_golden_files ... ok
test every_item_sits_under_its_path_and_origin ... ok
test transpiling_twice_gives_the_same_bytes ... ok
test a_design_with_nothing_to_run_has_no_module ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.86s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/golden.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/f541f6c57ca46f75/out/golden-f541f6c57ca46f75)
```

`Run iragg` - exit 0

```
test aggregates::a_type_that_contains_itself_is_refused ... ok
test aggregates::ill_typed_aggregate_expressions_are_refused ... ok
test aggregates::aggregate_forms_the_derives_do_not_allow_are_refused ... ok
test aggregates::the_type_arena_builds_checks_and_prints ... ok
test aggregates::ir_check_types_every_aggregate_expression ... ok
test aggregates::a_local_is_assignable_exactly_when_its_body_assigns_it ... ok
test aggregates::a_malformed_aggregate_type_is_refused ... ok
test aggregates::an_enum_tag_holds_its_discriminants ... ok
test aggregates::variant_tests_option_packs_and_comparisons_check ... ok
test aggregates::composite_constants_check_print_and_round_trip ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 137 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```
