# msl-polish proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 138 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C2 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C3 | `run spec_structure / test structure::error_code_rows_carry_a_code_and_a_replacement ... ok` | pass |
| C4 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C5 | `run spec_structure / test every_method_called_in_a_spec_fence_is_catalogued ... ok` | pass |
| C6 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C7 | `run spec_structure / test structure::appendix_methods_is_in_the_file_map_and_navigation ... ok` | pass |
| C8 | `run resolve / test catalogue_traits_and_types_resolve ... ok` | pass |
| C9 | `run resolve / test resolve::builtin_table_matches_appendix_methods ... ok` | pass |
| C10 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C11 | `run resolve / test str_is_a_builtin_type ... ok` | pass |
| C12 | `run classify / test nature_bound_is_builtin_and_classifies_the_port ... ok` | pass |
| C13 | `run resolve / test gnd_is_a_builtin_node ... ok` | pass |
| C14 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C15 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C15 | `run resolve / test resolve::multiplicity_and_dtemp_are_ordinary_names ... ok` | pass |
| C16 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C17 | `run resolve / test core_names_cannot_be_redeclared ... ok` | pass |
| C18 | `run resolve / test resolve::embedded_std_declares_no_core_name ... ok` | pass |
| C19 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C20 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C21 | `run resolve / test duplicate_item_is_e0162_and_both_are_kept ... ok` | pass |
| C22 | `run resolve / test import_colliding_with_an_item_is_e0162 ... ok` | pass |
| C23 | `run resolve / test ambiguous_glob_is_e0162_only_when_used ... ok` | pass |
| C24 | `run resolve / test two_globs_of_one_declaration_are_clean ... ok` | pass |
| C25 | `run resolve / test two_functions_of_one_name_stay_e0143 ... ok` | pass |
| C26 | `run resolve / test one_name_in_two_tables_is_clean ... ok` | pass |
| C27 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C28 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C29 | `run classify / test mismatched_behavior_names_bind_by_name ... ok` | pass |
| C30 | `run classify / test behavior_binds_across_namespaces_of_one_file ... ok` | pass |
| C31 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C32 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C33 | `run resolve / test identifier_pattern_naming_none_is_a_path ... ok` | pass |
| C34 | `run resolve / test identifier_pattern_naming_a_const_variant_or_unit_struct_is_a_path ... ok` | pass |
| C35 | `run resolve / test other_identifier_patterns_stay_bindings ... ok` | pass |
| C36 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C37 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C38 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C39 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C40 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C41 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C42 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C43 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C44 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C45 | `run spec_structure / test every_error_code_is_defined_exactly_once ... ok` | pass |
| C46 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C47 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C48 | `run parser / test negative_literal_is_a_const_generic_argument ... ok` | pass |
| C49 | `run parser / test commit_token_in_generic_arguments_is_still_an_error ... ok` | pass |
| C50 | `run parser / test function_pointer_types_parse ... ok` | pass |
| C51 | `run body / test function_pointer_type_round_trips ... ok` | pass |
| C52 | `run errors / test removed_rust_forms_report_targeted_messages ... ok` | pass |
| C53 | `run errors / test errors::every_error_code_row_has_a_fixture ... ok` | pass |
| C54 | `run errors / test body_let_annotation_has_its_own_message ... ok` | pass |
| C55 | `run lexer / test raw_identifier_of_an_added_keyword_is_an_identifier ... ok` | pass |
| C56 | `run errors / test raw_identifier_of_another_word_is_e0900 ... ok` | pass |
| C57 | `run print / test raw_identifiers_print_with_their_prefix ... ok` | pass |
| C58 | `run resolve / test raw_identifier_names_drop_the_prefix ... ok` | pass |
| C59 | `run parser / test param_block_and_template_shorthand_keep_their_form ... ok` | pass |
| C60 | `run print / test field_shorthand_prints_as_written ... ok` | pass |
| C61 | `run classify / test shorthand_field_binds_param_and_reads_the_local ... ok` | pass |
| C62 | `run parser / test parser::docs_and_attributes_attach_to_statements ... ok` | pass |
| C63 | `run errors / test dangling_doc_comment_has_its_own_message ... ok` | pass |
| C64 | `run parser / test parser::docs_and_attributes_attach_to_hardware_items ... ok` | pass |
| C65 | `run print / test statement_and_hardware_docs_round_trip ... ok` | pass |
| C66 | `run pomcorpus / test docs_at_every_position_round_trip ... ok` | pass |
| C67 | `run tree / test docs_reach_reactions_quantities_definitions_and_statements ... ok` | pass |
| C68 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C69 | `run lexer / test float_literal_out_of_range_is_e0909 ... ok` | pass |
| C70 | `run lexer / test integer_literal_out_of_range_is_e0909 ... ok` | pass |
| C71 | `run errors / test every_parse_phase_row_has_a_fixture ... ok` | pass |
| C72 | `run lexer / test invalid_string_escape_is_e0900 ... ok` | pass |
| C73 | `run print / test raw_strings_print_as_written ... ok` | pass |
| C74 | `run lexer / test literal_accessors_return_cooked_values ... ok` | pass |
| C75 | `run reflect / test float_literals_round_trip_through_json ... ok` | pass |
| C76 | `run reflect / test float_literal_is_serialized_from_its_text ... ok` | pass |
| C77 | `run errors / test commit_target_must_be_a_place ... ok` | pass |
| C78 | `run errors / test parenthesized_place_is_rejected_in_both_forms ... ok` | pass |
| C79 | `run errors / test signal_outside_a_module_body_is_e0404 ... ok` | pass |
| C80 | `run errors / test behavior_statements_in_a_module_body_are_e0404 ... ok` | pass |
| C81 | `run errors / test function_body_reports_e0121_only ... ok` | pass |
| C82 | `run errors / test pub_on_a_behavior_block_is_e0900 ... ok` | pass |
| C83 | `run errors / test forms_outside_the_grammar_are_parse_errors ... ok` | pass |
| C84 | `run resolve / test misplaced_signal_declares_nothing ... ok` | pass |
| C85 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C86 | `run errors / test flat_chains_up_to_4096_links_are_not_nesting ... ok` | pass |
| C87 | `run errors / test flat_chain_past_4096_links_is_e0910 ... ok` | pass |
| C88 | `run errors / test nesting_without_delimiters_is_also_bounded ... ok` | pass |
| C89 | `run errors / test bad_where_list_is_one_diagnostic ... ok` | pass |
| C90 | `run errors / test statement_errors_recover_inside_the_block ... ok` | pass |
| C91 | `run errors / test a_bad_port_keeps_the_module ... ok` | pass |
| C92 | `run resolve / test module_with_a_bad_port_still_resolves ... ok` | pass |
| C93 | `run resolve / test use_self_imports_the_namespace ... ok` | pass |
| C94 | `run resolve / test use_self_with_alias_and_nesting ... ok` | pass |
| C95 | `run resolve / test use_leaf_text_is_its_own_segments ... ok` | pass |
| C96 | `run resolve / test repr_members_resolve_through_a_bound ... ok` | pass |
| C97 | `run resolve / test unknown_repr_member_is_e0161 ... ok` | pass |
| C98 | `run resolve / test member_through_a_builtin_bound_is_deferred ... ok` | pass |
| C99 | `run classify / test param_block_errors_are_e0320 ... ok` | pass |
| C100 | `run classify / test named_argument_errors_are_e0140 ... ok` | pass |
| C101 | `run classify / test bundle_literal_field_errors_are_e0263 ... ok` | pass |
| C102 | `run classify / test unknown_struct_field_is_reported_in_literals_and_patterns ... ok` | pass |
| C103 | `run classify / test extern_module_shape_is_e0370 ... ok` | pass |
| C104 | `run classify / test function_body_rule_is_e0125 ... ok` | pass |
| C105 | `run classify / test nature_field_errors_are_e0201 ... ok` | pass |
| C106 | `run classify / test access_of_another_nature_is_e0206 ... ok` | pass |
| C107 | `run classify / test carrier_method_on_an_array_is_e0211 ... ok` | pass |
| C108 | `run reflect / test parent_drive_is_a_writer_of_the_child_carrier ... ok` | pass |
| C109 | `run reflect / test by_name_lookups_prefer_project_files ... ok` | pass |
| C110 | `run reflect / test collections_list_project_files_only ... ok` | pass |
| C111 | `run reflect / test design_has_a_collection_and_lookup_per_item_kind ... ok` | pass |
| C112 | `run body / test body::expression_children_and_parent_are_inverse ... ok` | pass |
| C113 | `run body / test body::declaration_expressions_is_preorder_over_the_body ... ok` | pass |
| C114 | `run body / test body::block_and_statement_handles_walk_a_body ... ok` | pass |
| C115 | `run classify / test classify::argument_and_field_handles_expose_name_value_target ... ok` | pass |
| C116 | `run classify / test classify::a_core_module_instance_names_its_std_declaration ... ok` | pass |
| C117 | `run reflect / test types_list_their_impls_and_methods ... ok` | pass |
| C118 | `run tree / test generation_if_items_cover_every_arm ... ok` | pass |
| C119 | `run reflect / test from_json_reads_back_a_valid_design ... ok` | pass |
| C120 | `run reflect / test from_json_rejects_a_corrupted_design ... ok` | pass |
| C121 | `run design / test member_tables_scale_subquadratically ... ok` | pass |
| C122 | `run design / test name_lookups_do_not_scan ... ok` | pass |
| C123 | `run docs / test docs::every_construct_is_mapped ... ok` | pass |
| C124 | `run docs / test place_has_no_parenthesized_form_in_the_docs ... ok` | pass |
| C125 | `run docs / test every_code_the_pom_reports_is_documented ... ok` | pass |
| C126 | `run docs / test every_builtin_row_is_documented ... ok` | pass |
| C127 | `run docs / test every_reflection_method_is_documented ... ok` | pass |
| C128 | `run mslcorpus / test every_valid_spec_block_parses_clean ... ok` | pass |
| C129 | `run pomcorpus / test every_spec_block_round_trips_to_its_ast ... ok` | pass |
| C130 | `run errors / test comparison_lists_are_not_nesting ... ok` | pass |
| C131 | `run errors / test flat_chains_survive_a_default_2_mib_thread ... ok` | pass |
| C132 | `run reflect / test from_json_never_panics_on_a_corrupted_field ... ok` | pass |
| C133 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C134 | `run errors / test reserved_keyword_help_is_true_and_a_doc_before_else_documents_nothing ... ok` | pass |
| C135 | `run resolve / test duplicate_items_in_a_block_are_e0162 ... ok` | pass |
| C136 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^warning')` | pass |

## Output

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run spec_structure` - exit 0

```
running 7 tests
test structure::error_code_rows_carry_a_code_and_a_replacement ... ok
test structure::construct_counts_58_constructs ... ok
test structure::appendix_methods_is_in_the_file_map_and_navigation ... ok
test structure::every_method_called_in_a_spec_fence_is_catalogued ... ok
test structure::the_revision_note_names_every_special_case_removed ... ok
test structure::every_error_code_is_defined_exactly_once ... ok
test structure::every_internal_link_of_the_specification_names_a_heading_that_exists ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.14s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
```

`Run resolve` - exit 0

```
test resolve::self_assoc_resolves_through_repr_supertrait ... ok
test resolve::two_visible_blankets_keep_declaration_order ... ok
test resolve::unknown_repr_member_is_e0161 ... ok
test resolve::a_blanket_trait_out_of_scope_never_links ... ok
test resolve::catalogue_traits_and_types_resolve ... ok
test resolve::boltzmann_constant_resolves_to_std_constants ... ok
test resolve::prelude_source_items_are_visible_everywhere ... ok
test resolve::self_assoc_missing_everywhere_is_e0161 ... ok
test resolve::embedded_std_builds_clean ... ok
test resolve::embedded_std_declares_no_core_name ... ok

test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 224 filtered out; finished in 0.93s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run classify` - exit 0

```
test classify::named_instance_with_connections_and_params ... ok
test classify::struct_expression_classes ... ok
test classify::self_placement_under_generation_if ... ok
test classify::param_block_errors_are_e0320 ... ok
test classify::self_referential_struct_bundle_check_ends ... ok
test classify::shorthand_field_binds_param_and_reads_the_local ... ok
test classify::struct_with_carrier_field_is_bundle ... ok
test classify::unknown_receiver_is_deferred_without_diagnostic ... ok
test classify::unknown_struct_field_is_reported_in_literals_and_patterns ... ok
test classify::unresolved_callee_is_plain_call ... ok

test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 256 filtered out; finished in 2.21s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run parser` - exit 0

```
test parser::struct_expression_field_shorthand ... ok
test parser::docs_and_attributes_attach_to_hardware_items ... ok
test parser::nested_tuple_index ... ok
test parser::function_pointer_types_parse ... ok
test parser::contribution_commit_at_any_depth ... ok
test parser::unknown_is_an_ordinary_name ... ok
test parser::inherited_rust_forms_parse_items ... ok
test parser::inherited_rust_forms_parse_expressions ... ok
test parser::inherited_rust_forms_parse ... ok
test parser::every_production_parses_with_span ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 97 filtered out; finished in 0.07s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run body` - exit 0

```
test body::check_reports_a_broken_parent_table ... ok
test body::error_nodes_are_kept ... ok
test body::declaration_expressions_is_preorder_over_the_body ... ok
test body::statement_pattern_and_type_forms_lower ... ok
test body::node_text_is_authored_text_and_enclosing_is_nearest_declaration ... ok
test body::expression_children_and_parent_are_inverse ... ok
test body::functions_constants_metas_and_generics_round_trip ... ok
test body::depth_256_builds_on_default_stack ... ok
test body::every_expression_form_has_its_kind ... ok
test body::value_bodies_round_trip ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 282 filtered out; finished in 0.24s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run errors` - exit 0

```
test errors::unexpected_token_names_found_and_expected ... ok
test errors::removed_rust_forms_report_targeted_messages ... ok
test errors::parse_phase_rows_report_their_codes ... ok
test errors::nesting_without_delimiters_is_also_bounded ... ok
test errors::depth_limit_fits_8mib_stack_in_debug ... ok
test errors::depth_over_256_is_diagnostic_not_overflow ... ok
test errors::flat_chain_past_4096_links_is_e0910 ... ok
test errors::comparison_lists_are_not_nesting ... ok
test errors::flat_chains_up_to_4096_links_are_not_nesting ... ok
test errors::flat_chains_survive_a_default_2_mib_thread ... ok

test result: ok. 51 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 2.88s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run lexer` - exit 0

```
test lexer::inherited_lexical_forms_tokenize ... ok
test lexer::integer_literal_out_of_range_is_e0909 ... ok
test lexer::float_literal_out_of_range_is_e0909 ... ok
test lexer::keywords_reserved_versus_contextual ... ok
test lexer::raw_identifier_of_an_added_keyword_is_an_identifier ... ok
test lexer::unterminated_comment_and_string_one_diagnostic ... ok
test lexer::malformed_si_literal_reports_e0902 ... ok
test lexer::si_literal_scaled_value_and_raw_text ... ok
test lexer::non_utf8_one_diagnostic ... ok
test lexer::literal_accessors_return_cooked_values ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 100 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run print` - exit 0

```
test print::block_doc_comments_are_kept ... ok
test print::field_shorthand_prints_as_written ... ok
test print::string_literals_are_printed_verbatim ... ok
test print::statement_and_hardware_docs_round_trip ... ok
test print::raw_strings_print_as_written ... ok
test print::the_printer_and_the_object_model_hold_no_removed_form ... ok
test print::print_is_idempotent_over_corpus ... ok
test print::printer_preserves_docs_and_attributes ... ok
test print::roundtrip_ast_equal_over_corpus ... ok
test print::long_chains_print_without_overflow ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out; finished in 1.36s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run pomcorpus` - exit 0

```
running 6 tests
test corpus::docs_at_every_position_round_trip ... ok
test corpus::a_loaded_file_rebuilds_to_its_own_tree ... ok
test corpus::every_item_kind_round_trips_when_written_by_hand ... ok
test corpus::check_reports_every_kind_of_broken_link ... ok
test corpus::every_spec_block_round_trips_to_its_ast ... ok
test corpus::every_spec_block_builds_with_consistent_invariants ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 289 filtered out; finished in 39.13s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run tree` - exit 0

```
test tree::reaction_in_digital_generation ... ok
test tree::use_tree_flattens_to_imports ... ok
test tree::reactions_and_deep_commits ... ok
test tree::signal_is_declared_in_its_module_only ... ok
test tree::nested_contribution_is_listed ... ok
test tree::signal_pub_type_initial_value ... ok
test tree::module_result_and_result_type ... ok
test tree::several_analog_blocks_in_order ... ok
test tree::root_children_mirror_items_in_source_order ... ok
test tree::params_type_default_where_required ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 264 filtered out; finished in 0.08s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run reflect` - exit 0

```
test reflect::json_is_deterministic ... ok
test reflect::references_navigate_to_declarations ... ok
test reflect::types_list_their_impls_and_methods ... ok
test reflect::sar_adc_instances_name_their_modules ... ok
test reflect::writers_are_definitions_and_commits ... ok
test reflect::from_json_reads_back_a_valid_design ... ok
test reflect::from_json_rejects_a_corrupted_design ... ok
test reflect::from_json_never_panics_on_a_corrupted_field ... ok
test reflect::gallery_signals_are_declared_in_their_module ... ok
test reflect::resolution_creates_no_node ... ok

test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 262 filtered out; finished in 12.47s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run design` - exit 0

```
test design::non_utf8_file_is_a_parse_diagnostic ... ok
test design::mod_without_file_is_empty_namespace_e0161 ... ok
test design::mod_cycle_is_e0161_and_not_reloaded ... ok
test design::unreadable_root_is_an_empty_root_with_e0161 ... ok
test design::mod_loads_sibling_file_or_mod_file ... ok
test design::load_from_disk_equals_in_memory_build ... ok
test design::name_lookups_do_not_scan ... ok
test design::member_tables_scale_subquadratically ... ok
test design::nested_mod_files_follow_rust_layout ... ok
test design::docs_keep_kind_and_file_across_mod_files ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 278 filtered out; finished in 2.26s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run docs` - exit 0

```
test docs::docs_describe_crates_and_no_prelude_sources ... ok
test docs::every_code_the_pom_reports_is_documented ... ok
test docs::the_builtin_table_doc_has_no_const_row ... ok
test docs::place_has_no_parenthesized_form_in_the_docs ... ok
test docs::every_production_is_mapped ... ok
test docs::every_public_pom_type_has_a_heading ... ok
test docs::every_construct_is_mapped ... ok
test docs::msl_fences_parse_clean ... ok
test docs::every_reflection_method_is_documented ... ok
test docs::every_rust_looking_name_of_the_docs_is_declared ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 278 filtered out; finished in 0.44s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run mslcorpus` - exit 0

```
running 2 tests
test corpus::every_compile_fail_block_diagnoses ... ok
test corpus::every_valid_spec_block_parses_clean ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 112 filtered out; finished in 0.27s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```
