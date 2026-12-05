# composite-values proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 102 pass, 7 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run srcctl / test let_mut_and_every_compound_operator_give_rusts_values ... ok` | pass |
| C2 | `run typesctl / test assigning_a_non_place_is_e0183_naming_the_target ... ok` | pass |
| C3 | `run errors / test let_mut_in_a_module_body_is_e0903 ... ok` | pass |
| C4 | `run srcctl / test every_loop_form_gives_rusts_values ... ok` | pass |
| C5 | `run elabctl / test an_analog_loop_that_contributes_or_places_is_unrolled ... ok` | pass |
| C6 | `run elabctl / test a_contributing_analog_loop_without_a_constant_trip_count_is_e0416 ... ok` | pass |
| C7 | `run srcctl / test an_analog_loop_without_contribution_is_differentiated_through ... ok` | pass |
| C8 | `run srcctl / test a_commit_in_a_reaction_loop_is_one_statement_last_write_winning ... ok` | pass |
| C9 | `run srcctl / test an_early_return_gives_the_caller_its_value ... ok` | pass |
| C10 | `run srcctl / test the_question_mark_on_none_returns_none ... ok` | pass |
| C11 | `run typesctl / test return_outside_a_function_is_e0185 ... ok` | pass |
| C12 | `run srcctl / test a_match_guard_takes_the_arm_only_when_true ... ok` | pass |
| C13 | `run srcctl / test range_patterns_match_as_rust ... ok` | pass |
| C14 | `run typesctl / test an_integer_match_covered_by_ranges_is_exhaustive ... ok` | pass |
| C15 | `run srcctl / test or_patterns_and_at_bindings_bind_as_rust ... ok` | pass |
| C16 | `run typesctl / test alternatives_binding_differently_are_e0184 ... ok` | pass |
| C17 | `run srcctl / test refutable_patterns_run_in_if_let_while_let_and_let_else ... ok` | pass |
| C18 | `run typesctl / test a_non_exhaustive_match_or_refutable_let_is_e0184 ... ok` | pass |
| C19 | `run srcctl / test closures_run_and_capture_by_value ... ok` | pass |
| C20 | `run typesctl / test a_closure_called_outside_its_class_is_e0122 ... ok` | pass |
| C21 | `run srcctl / test a_closure_in_analog_is_differentiated_through ... ok` | pass |
| C22 | `run typesctl / test a_closure_with_an_excluded_form_in_a_fn_is_e0121 ... ok` | pass |
| C23 | `run srcctl / test a_function_value_calls_the_named_function ... ok` | pass |
| C24 | `run typesctl / test a_non_capturing_closure_is_a_function_pointer ... ok` | pass |
| C25 | `run typesctl / test a_capturing_closure_is_not_a_function_pointer ... ok` | pass |
| C26 | `run typesctl / test a_function_value_is_not_carried_e0112 ... ok` | pass |
| C27 | `run srcctl / test recursion_from_a_reaction_runs ... ok` | pass |
| C28 | `run elabctl / test a_recursion_reached_from_analog_is_unrolled ... ok` | pass |
| C29 | `run elabctl / test an_unfoldable_recursion_from_analog_is_e0126 ... ok` | pass |
| C30 | `run srcctl / test runaway_loops_and_recursions_fail_the_analysis_by_name ... ok` | pass |
| C31 | `run rt / test runtime::control::tests::trips_panic_past_two_to_the_twenty_four ... ok` | pass |
| C32 | `run rt / test runtime::control::tests::depth_panics_past_one_thousand_twenty_four ... ok` | pass |
| C33 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C34 | `run tctl / test unknown_decisions_merge_written_locals_and_loop_exits ... ok` | **no test ran** |
| C35 | `run rt / test rt::control::tests::unrolled_cuts_at_sixty_four ... ok` | **no test ran** |
| C36 | `run tctl / test a_reaction_loop_committing_after_an_unknown_decision_commits_maybe ... ok` | **no test ran** |
| C37 | `run typesagg / test every_struct_form_is_a_value_type ... ok` | pass |
| C38 | `run srcagg / test struct_expressions_give_rusts_values ... ok` | pass |
| C39 | `run typesagg / test struct_update_syntax_is_a_parse_error ... ok` | pass |
| C40 | `run srcagg / test field_reads_give_the_fields ... ok` | pass |
| C41 | `run typesagg / test a_bad_struct_expression_is_e0186_naming_the_field ... ok` | pass |
| C42 | `run srcagg / test assigning_a_field_changes_that_field_only ... ok` | pass |
| C43 | `run srcagg / test tuples_give_rusts_values ... ok` | pass |
| C44 | `run srcagg / test tuple_patterns_bind_each_component ... ok` | pass |
| C45 | `run srcagg / test payload_variants_build_and_match ... ok` | pass |
| C46 | `run srcagg / test discriminants_are_the_tag_and_the_cast ... ok` | pass |
| C47 | `run typesagg / test a_discriminant_that_does_not_fit_or_repeats_is_e0111 ... ok` | pass |
| C48 | `run plancomp / test a_one_variant_enum_lays_out_its_payload_only ... ok` | pass |
| C49 | `run srcagg / test options_of_aggregates_behave_as_enums ... ok` | pass |
| C50 | `run srcagg / test derived_comparisons_and_defaults_give_rusts_results ... ok` | pass |
| C51 | `run typesagg / test an_enum_deriving_default_is_refused ... ok` | pass |
| C52 | `run typesagg / test comparing_without_the_trait_is_refused_naming_it ... ok` | pass |
| C53 | `run typesagg / test debug_and_hash_derives_are_accepted ... ok` | pass |
| C54 | `run srcvs / test a_value_is_read_twice ... ok` | pass |
| C55 | `run srcagg / test arrays_give_rusts_values ... ok` | pass |
| C56 | `run srcagg / test a_range_index_gives_the_array_of_its_elements ... ok` | pass |
| C57 | `run srcagg / test an_index_out_of_range_panics_at_run_time ... ok` | pass |
| C58 | `run elabagg / test an_index_out_of_range_in_a_const_is_e0104 ... ok` | pass |
| C59 | `run typesvs / test a_range_index_out_of_the_array_is_refused ... ok` | pass |
| C60 | `run typesagg / test a_non_constant_array_length_is_refused_naming_it ... ok` | pass |
| C61 | `run srcagg / test an_unknown_index_reads_and_writes_by_merge ... ok` | **no test ran** |
| C65 | `run srcagg / test aggregates::every_row_of_the_methods_appendix_sections_5_to_7_gives_rusts_result ... ok` | pass |
| C66 | `run srcagg / test for_visits_elements_in_rusts_order ... ok` | pass |
| C67 | `run typesagg / test aggregates::a_method_outside_appendix_methods_is_e0161 ... ok` | pass |
| C68 | `run srcagg / test an_empty_array_has_length_zero_and_no_first ... ok` | pass |
| C69 | `run srcagg / test the_zi_nd_reaction_value_code_runs_as_a_function ... ok` | pass |
| C70 | `run srcagg / test normal_matches_the_spec_text_bit_for_bit ... ok` | pass |
| C71 | `run srcagg / test normal_with_zero_sigma_returns_the_mean ... ok` | pass |
| C72 | `run srcagg / test the_jitter_clock_repeats_with_its_seed ... ok` | pass |
| C73 | `run srcagg / test derived_repr_layout_and_width_follow_section_2 ... ok` | pass |
| C74 | `run typesagg / test deriving_repr_with_a_field_without_repr_is_e0110 ... ok` | pass |
| C75 | `run srcagg / test composite_carriers_initialize_define_commit_and_change ... ok` | pass |
| C76 | `run srcagg / test committing_an_equal_composite_fires_no_change ... ok` | pass |
| C77 | `run srcagg / test a_tag_naming_no_variant_reads_unknown ... ok` | **no test ran** |
| C78 | `run tagg / test narrow_payloads_pad_with_false_levels ... ok` | pass |
| C79 | `run srcagg / test composite_params_bind_and_read_everywhere ... ok` | pass |
| C80 | `run apicomp / test a_host_sets_a_composite_param_by_leaf_and_checks_its_where ... ok` | pass |
| C81 | `run srcagg / test a_record_carries_a_composite_field_and_its_type ... ok` | pass |
| C82 | `run typesagg / test two_sites_giving_a_field_two_composite_types_is_e0605 ... ok` | pass |
| C83 | `run iragg / test ir_check_types_every_aggregate_expression ... ok` | pass |
| C84 | `run tagg / test every_composite_value_crosses_the_abi_unchanged ... ok` | pass |
| C85 | `run plancomp / test two_pins_of_a_composite_net_have_equal_layouts ... ok` | pass |
| C86 | `run tagg / test each_source_type_prints_as_one_rust_item_naming_its_path ... ok` | pass |
| C87 | `run clirun / test composites_print_in_each_output_format ... ok` | pass |
| C88 | `run clirun / test a_leaf_path_prints_that_leaf_alone ... ok` | pass |
| C89 | `run apicomp / test a_carried_enum_reads_as_its_variant_name ... ok` | pass |
| C90 | `run apicomp / test enum_names_live_in_the_ir_not_in_the_net_bytes ... ok` | pass |
| C91 | `run interp / test each_composite_values_form_is_refused_by_name ... ok` | pass |
| C92 | `run typesagg / test phase_c_and_d_forms_stay_p0001_by_name ... ok` | **no test ran** |
| C93 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_move ... ok` | pass |
| C94 | `cargo build -p piperine-ir -p piperine-interpreter -p piperine-plan -p piperine-transpile -p piperine-language` | pass |
| C95 | `run elabctl / test phase_a_forms_fold_in_const_contexts ... ok` | pass |
| C96 | `run elabagg / test aggregates_fold_in_const_contexts ... ok` | pass |
| C97 | `run elabctl / test a_panic_in_a_const_evaluation_names_the_expression ... ok` | pass |
| C98 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C99 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C100 | `run galleries / test the_fences_composite_values_lifted_are_checked ... ok` | pass |
| C101 | `run srcctl / test an_empty_range_runs_zero_times_in_analog_too ... ok` | pass |
| C102 | `run plancomp / test an_empty_struct_is_carried_with_zero_levels ... ok` | pass |
| C103 | `run irctl / test recursion_reached_from_analog_is_refused ... ok` | pass |
| C104 | `run irctl / test a_loop_reaching_a_probe_on_a_later_iteration_reads_it ... ok` | pass |
| C105 | `run typesagg / test an_enum_without_repr_is_a_value_but_not_a_carried_type ... ok` | pass |
| C106 | `run booktypes / test an_enum_without_repr_runs_as_a_value ... ok` | pass |
| C107 | `run srcctl / test option_arms_take_rusts_patterns ... ok` | pass |
| C108 | `run srcagg / test an_unknown_composite_is_refused_by_name ... ok` | **no test ran** |
| C109 | `run typesagg / test generic_arguments_on_a_plain_type_are_refused ... ok` | pass |
| C110 | `run srcctl / test a_match_or_if_let_yielding_an_option_runs_as_rust ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-solver -p piperine-ir -p piperine-interpret` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run srcctl` - exit 0

```
test control::let_mut_and_every_compound_operator_give_rusts_values ... ok
test control::option_arms_take_rusts_patterns ... ok
test control::or_patterns_and_at_bindings_bind_as_rust ... ok
test control::range_patterns_match_as_rust ... ok
test control::an_option_function_that_logs_or_takes_a_str_runs_its_body_once ... ok
test control::the_question_mark_on_none_returns_none ... ok
test control::recursion_from_a_reaction_runs ... ok
test control::refutable_patterns_run_in_if_let_while_let_and_let_else ... ok
test control::a_match_guard_takes_the_arm_only_when_true ... ok
test control::runaway_loops_and_recursions_fail_the_analysis_by_name ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 94 filtered out; finished in 20.36s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/source_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/ba73699157965daf/out/source_values-ba73699157965daf)
```

`Run typesctl` - exit 0

```
test control::break_or_continue_outside_a_loop_is_e0185 ... ok
test control::refutable_patterns_type_check_in_if_let_while_let_and_let_else ... ok
test control::return_outside_a_function_is_e0185 ... ok
test control::let_mut_and_every_compound_operator_type_check ... ok
test control::closures_type_check_where_rust_allows_them ... ok
test control::assigning_a_non_place_is_e0183_naming_the_target ... ok
test control::a_non_exhaustive_match_or_refutable_let_is_e0184 ... ok
test control::return_and_question_mark_type_check ... ok
test control::every_loop_form_type_checks ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 39 filtered out; finished in 2.35s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 1.34s
     Running tests/types_patterns/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9aa65b31ba50b6d5/out/types_patterns-9aa65b31ba50b6d5)
```

`Run errors` - exit 0

```
test errors::parse_phase_rows_report_their_codes ... ok
test errors::nesting_without_delimiters_is_also_bounded ... ok
test errors::removed_rust_forms_report_targeted_messages ... ok
test errors::depth_limit_fits_8mib_stack_in_debug ... ok
test errors::depth_over_256_is_diagnostic_not_overflow ... ok
test errors::flat_chain_past_4096_links_is_e0910 ... ok
test errors::comparison_lists_are_not_nesting ... ok
test errors::flat_chains_up_to_4096_links_are_not_nesting ... ok
test errors::flat_chains_survive_a_default_2_mib_thread ... ok

test result: ok. 51 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 5.46s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 1.79s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run elabctl` - exit 0

```
test control::a_function_returning_an_option_is_two_ir_functions ... ok
test control::loops_lower_to_the_loops_of_the_ir ... ok
test control::an_unfoldable_recursion_from_analog_is_e0126 ... ok
test control::a_recursion_reached_from_analog_is_unrolled ... ok
test control::let_mut_lowers_to_mutable_locals_and_assignments ... ok
test control::phase_a_forms_fold_in_const_contexts ... ok
test control::an_analog_loop_that_contributes_or_places_is_unrolled ... ok
test control::a_contributing_analog_loop_without_a_constant_trip_count_is_e0416 ... ok
test control::a_panic_in_a_const_evaluation_names_the_expression ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 68 filtered out; finished in 31.73s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 1.66s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run rt` - exit 0

```
test runtime::real::tests::f64_is_a_real ... ok
test runtime::pin::tests::a_pin_holds_the_value_and_nothing_else ... ok
test runtime::widths::tests::the_runtime_raises_msl_panics_and_carries_every_width ... ok
test runtime::real::tests::dual_gives_the_interpreters_values_and_tangents ... ok
test runtime::real::tests::the_differentiable_rows_agree_with_finite_differences ... ok
test runtime::integer::tests::a_shift_by_the_width_or_more_is_the_truncated_result ... ok
test runtime::integer::tests::integer_rows_wrap_saturate_and_test_overflow ... ok
test runtime::real::tests::each_row_has_the_value_of_rusts_method ... ok
test runtime::integer::tests::arithmetic_wraps_at_every_width ... ok
test runtime::control::tests::trips_panic_past_two_to_the_twenty_four ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.13s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/42bcb540dd9e7f82/out/piperine_transpile-42bcb540dd9e7f82)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.90s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run tctl` - exit 0

```
running 6 tests
test control::function_values_and_recursion_compile_and_run ... ok
test control::known_control_prints_plain_rust_and_runs ... ok
test control::a_function_value_returned_by_a_function_compiles_and_runs ... ok
test control::a_known_loop_past_the_bound_panics_naming_it ... ok
test control::a_recursion_past_the_depth_bound_faults_by_name ... ok
test control::a_reaction_loop_commits_on_every_iteration_it_runs ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 2.14s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/print/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/02ae0cac36d6a80f/out/print-02ae0cac36d6a80f)
```

`Run typesagg` - exit 0

```
test aggregates::composite_params_and_record_fields_type_check ... ok
test aggregates::two_sites_giving_a_field_two_composite_types_is_e0605 ... ok
test aggregates::derived_traits_give_comparison_and_default ... ok
test aggregates::a_carried_type_without_repr_is_e0112 ... ok
test aggregates::payload_enums_build_and_match ... ok
test aggregates::every_struct_form_is_a_value_type ... ok
test aggregates::struct_expressions_and_field_reads_type_check ... ok
test aggregates::tuples_and_tuple_patterns_type_check ... ok
test aggregates::composite_carriers_type_check ... ok
test aggregates::the_array_iterator_and_range_rows_type_check ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 33 filtered out; finished in 5.08s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/types_patterns/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9aa65b31ba50b6d5/out/types_patterns-9aa65b31ba50b6d5)
```

`Run srcagg` - exit 0

```
test aggregates::arrays_give_rusts_values ... ok
test aggregates::two_sites_giving_a_field_different_composite_types_are_refused ... ok
test aggregates::derived_repr_layout_and_width_follow_section_2 ... ok
test aggregates::struct_expressions_give_rusts_values ... ok
test aggregates::payload_variants_build_and_match ... ok
test aggregates::tuple_patterns_bind_each_component ... ok
test aggregates::tuples_give_rusts_values ... ok
test aggregates::the_zi_nd_reaction_value_code_runs_as_a_function ... ok
test aggregates::options_of_aggregates_behave_as_enums ... ok
test aggregates::the_jitter_clock_repeats_with_its_seed ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 27.55s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/source_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/ba73699157965daf/out/source_values-ba73699157965daf)
```

`Run plancomp` - exit 0

```
running 6 tests
test composite_shape::an_empty_struct_is_carried_with_zero_levels ... ok
test composite_shape::a_one_variant_enum_lays_out_its_payload_only ... ok
test composite_shape::two_pins_of_a_composite_net_have_equal_layouts ... ok
test composite_shape::composite_layouts_list_their_leaves ... ok
test composite_shape::a_hand_written_repr_is_one_leaf_of_its_width ... ok
test composite_shape::a_constant_is_the_bytes_the_layout_names ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.16s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run srcvs` - exit 0

```
running 8 tests
test value_semantics::an_enum_without_copy_is_carried_and_compared ... ok
test value_semantics::a_string_is_passed_and_compared_by_value ... ok
test value_semantics::the_reporting_functions_emit_the_same_records ... ok
test value_semantics::an_assigned_loop_variable_does_not_change_the_loop ... ok
test value_semantics::a_callee_cannot_change_the_callers_local ... ok
test value_semantics::a_closure_keeps_the_value_it_captured ... ok
test value_semantics::a_value_is_read_twice ... ok
test value_semantics::a_let_without_mut_runs_in_a_function_a_reaction_and_analog ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 106 filtered out; finished in 7.56s

    Finished `test` profile [unoptimized] target(s) in 0.16s
     Running tests/source_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/ba73699157965daf/out/source_values-ba73699157965daf)
```

`Run elabagg` - exit 0

```
running 8 tests
test aggregates::aggregates_fold_in_const_contexts ... ok
test aggregates::the_standard_library_polynomial_helpers_fold ... ok
test aggregates::a_folded_composite_becomes_an_aggregate_constant ... ok
test aggregates::struct_fields_are_evaluated_in_written_order ... ok
test aggregates::every_reached_struct_and_enum_is_one_arena_type ... ok
test aggregates::a_function_over_an_array_of_options_reads_each_element_as_a_pair ... ok
test aggregates::a_composite_const_read_in_value_code_is_written_out ... ok
test aggregates::an_index_out_of_range_in_a_const_is_e0104 ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 69 filtered out; finished in 1.50s

    Finished `test` profile [unoptimized] target(s) in 0.15s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run typesvs` - exit 0

```
test value_semantics::an_array_rest_pattern_binds_an_array ... ok
test value_semantics::clone_as_a_method_is_e0161 ... ok
test value_semantics::a_range_index_out_of_the_array_is_refused ... ok
test value_semantics::a_pattern_bound_name_is_a_place ... ok
test value_semantics::a_let_without_mut_is_assigned_with_every_operator ... ok
test value_semantics::clone_and_copy_are_e0161_with_a_help ... ok
test value_semantics::a_deferred_let_is_assigned_twice_and_never_read_first ... ok
test value_semantics::str_is_a_value_type_in_every_position ... ok
test value_semantics::a_parameter_a_capture_and_a_body_let_are_not_places ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 76 filtered out; finished in 1.50s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 1.24s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run tagg` - exit 0

```
running 4 tests
test aggregates::aggregate_expressions_compile_and_run ... ok
test aggregates::each_source_type_prints_as_one_rust_item_naming_its_path ... ok
test aggregates::narrow_payloads_pad_with_false_levels ... ok
test aggregates::every_composite_value_crosses_the_abi_unchanged ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 0.70s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/print/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/02ae0cac36d6a80f/out/print-02ae0cac36d6a80f)
```

`Run apicomp` - exit 0

```
running 5 tests
test composites::only_the_librarys_logic_prints_as_a_pattern ... ok
test composites::enum_names_live_in_the_ir_not_in_the_net_bytes ... ok
test composites::a_timed_write_of_a_leaf_is_refused_by_name ... ok
test composites::a_host_sets_a_composite_param_by_leaf_and_checks_its_where ... ok
test composites::a_carried_enum_reads_as_its_variant_name ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 56 filtered out; finished in 3.98s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/f2e8c353f6cafc30/out/host-f2e8c353f6cafc30)
```

`Run iragg` - exit 0

```
test aggregates::a_type_that_contains_itself_is_refused ... ok
test aggregates::aggregate_forms_the_derives_do_not_allow_are_refused ... ok
test aggregates::ill_typed_aggregate_expressions_are_refused ... ok
test aggregates::the_type_arena_builds_checks_and_prints ... ok
test aggregates::a_malformed_aggregate_type_is_refused ... ok
test aggregates::an_enum_tag_holds_its_discriminants ... ok
test aggregates::a_local_is_assignable_exactly_when_its_body_assigns_it ... ok
test aggregates::variant_tests_option_packs_and_comparisons_check ... ok
test aggregates::ir_check_types_every_aggregate_expression ... ok
test aggregates::composite_constants_check_print_and_round_trip ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 137 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run clirun` - exit 0

```
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::composites_print_in_each_output_format ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 19.09s

    Finished `test` profile [unoptimized] target(s) in 0.13s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run interp` - exit 0

```
test frozen::a_host_source_body_is_rejected_by_name ... ok
test frozen::a_param_of_another_type_is_refused_naming_the_transpiled_backend ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.03s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run twins` - exit 0

```
running 6 tests
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 54.39s

    Finished `test` profile [unoptimized] target(s) in 0.19s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run galleries` - exit 0

```
test galleries::a_dirty_gallery_is_reported_by_fence ... ok
test galleries::the_fences_composite_values_lifted_are_checked ... ok
test galleries::the_fences_generics_lifted_are_checked ... ok
test galleries::the_generic_module_fences_are_checked ... ok
test galleries::every_gallery_references_its_std_items ... ok
test galleries::every_gallery_passes_check ... ok
test galleries::the_gate_builds_20_fences ... ok
test galleries::no_gallery_has_an_unresolved_member ... ok
test galleries::every_gallery_builds_with_no_diagnostics ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 5.51s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 30.94s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run irctl` - exit 0

```
test control::a_return_outside_a_function_is_refused ... ok
test control::an_assignment_to_an_immutable_local_is_refused ... ok
test control::break_outside_a_loop_is_refused ... ok
test control::an_assignment_is_typed_by_its_target ... ok
test control::a_return_checks_against_the_result_type ... ok
test control::recursion_reached_from_analog_is_refused ... ok
test control::loops_check_type_and_print ... ok
test control::an_assignment_joins_what_it_reads_into_the_local ... ok
test control::recursion_is_accepted_outside_analog ... ok
test control::a_function_value_is_called_through_its_reference ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 135 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run booktypes` - exit 0

```
test types::a_match_that_misses_a_variant_stops_the_build ... ok
test types::a_table_const_runs_where_a_top_reaches_it ... ok
test types::optional_arguments_may_be_left_out_or_named ... ok
test types::e0161_copying_is_not_a_trait ... ok
test types::an_enum_is_matched_compared_and_printed_by_the_name_of_its_variant ... ok
test types::the_forms_still_on_the_way_are_refused_where_the_solver_reaches_them ... ok
test types::the_listings_still_on_the_way_are_refused_where_a_top_reaches_them ... ok
test types::tuples_and_structs_run_where_a_top_reaches_them ... ok
test types::an_option_is_read_with_its_methods_a_match_and_an_if_let ... ok
test types::an_impl_gives_a_type_its_constants_and_functions ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 10.24s

    Finished `test` profile [unoptimized] target(s) in 0.25s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`cargo build -p piperine-ir -p piperine-interpreter -p piperine-plan -p piperine-transpile -p piperine-language` - exit 0

```
test suite_hygiene::no_source_uses_a_removed_unknown_form ... ok
test suite_hygiene::every_integration_target_declares_its_scope ... ok
test suite_hygiene::the_walk_covers_the_three_solver_crates ... ok
test suite_hygiene::root_targets_match_the_naming_rule ... ok
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.84s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```
