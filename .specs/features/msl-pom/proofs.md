# msl-pom proofs

**HEAD**: a8e9bdbb7
**Tree**: dirty - crates/piperine-repository-guards/allowances/proof_ledger.tsv
**Shell**: /bin/sh
**Result**: 104 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run design / test build_retains_name_text_and_ast ... ok` | pass |
| C2 | `run design / test parse_diagnostics_pass_through_with_file ... ok` | pass |
| C3 | `run design / test two_builds_dump_identical ... ok` | pass |
| C4 | `run design / test design_is_send_and_sync ... ok` | pass |
| C5 | `run design / test mod_loads_sibling_file_or_mod_file ... ok` | pass |
| C6 | `run design / test mod_without_file_is_empty_namespace_e0161 ... ok` | pass |
| C7 | `run tree / test root_children_mirror_items_in_source_order ... ok` | pass |
| C8 | `run tree / test signal_is_declared_in_its_module_only ... ok` | pass |
| C9 | `run tree / test generation_for_holds_its_signal_once ... ok` | pass |
| C10 | `run tree / test generation_if_chain_exposes_three_arms ... ok` | pass |
| C11 | `run tree / test inline_mod_is_a_namespace ... ok` | pass |
| C12 | `run tree / test item_in_fn_body_is_declared_in_the_fn ... ok` | pass |
| C13 | `run tree / test ports_in_order_with_direction_type_default ... ok` | pass |
| C14 | `run tree / test params_type_default_where_required ... ok` | pass |
| C15 | `run tree / test tree::signal_pub_type_initial_value ... ok` | pass |
| C16 | `run tree / test body_let_pattern_names_each_component ... ok` | pass |
| C17 | `run tree / test definition_place_value_after ... ok` | pass |
| C18 | `run tree / test extern_module_abi ... ok` | pass |
| C19 | `run tree / test module_result_and_result_type ... ok` | pass |
| C20 | `run tree / test module_generics_and_where ... ok` | pass |
| C21 | `run tree / test nature_quantities_and_kind ... ok` | pass |
| C22 | `run tree / test struct_fields_and_enum_variants ... ok` | pass |
| C23 | `run tree / test tree::fn_abi_params_return_type_body ... ok` | pass |
| C24 | `run tree / test impl_and_trait_parts ... ok` | pass |
| C25 | `run tree / test use_tree_flattens_to_imports ... ok` | pass |
| C26 | `run tree / test const_type_and_value ... ok` | pass |
| C27 | `run tree / test analog_block_is_file_item_linked_to_module ... ok` | pass |
| C28 | `run tree / test nested_contribution_is_listed ... ok` | pass |
| C29 | `run tree / test reactions_and_deep_commits ... ok` | pass |
| C30 | `run tree / test reaction_in_digital_generation ... ok` | pass |
| C31 | `run tree / test behavior_generic_names ... ok` | pass |
| C32 | `run corpus / test every_spec_block_round_trips_to_its_ast ... ok` | pass |
| C33 | `run body / test body::node_text_is_authored_text_and_enclosing_is_nearest_declaration ... ok` | pass |
| C34 | `run body / test every_expression_form_has_its_kind ... ok` | pass |
| C35 | `run tree / test doc_comments_reach_docs ... ok` | pass |
| C36 | `run tree / test attribute_arguments_are_exposed ... ok` | pass |
| C37 | `run resolve / test block_reads_resolve_to_module_members ... ok` | pass |
| C38 | `run resolve / test body_names_are_order_independent ... ok` | pass |
| C39 | `run resolve / test shadowed_local_resolves_to_previous_binding ... ok` | pass |
| C40 | `run resolve / test binders_scope_their_names ... ok` | pass |
| C41 | `run resolve / test type_paths_resolve_to_declarations ... ok` | pass |
| C42 | `run resolve / test builtin_names_resolve_to_table_entries ... ok` | pass |
| C43 | `run resolve / test use_and_qualified_paths_resolve ... ok` | pass |
| C44 | `run resolve / test prelude_source_items_are_visible_everywhere ... ok` | pass |
| C45 | `run resolve / test unresolved_path_is_one_e0161 ... ok` | pass |
| C46 | `run resolve / test private_item_links_and_reports_e0161 ... ok` | pass |
| C47 | `run resolve / test associated_paths_resolve_to_variant_const_fn ... ok` | pass |
| C48 | `run resolve / test self_type_resolves ... ok` | pass |
| C49 | `run resolve / test resolve::a_model_item_named_like_a_core_primitive_of_std_shadows_it ... ok` | pass |
| C50 | `run resolve / test duplicate_member_name_is_e0330 ... ok` | pass |
| C51 | `run resolve / test diagnostics_are_ordered ... ok` | pass |
| C52 | `run classify / test port_kinds ... ok` | pass |
| C53 | `run classify / test struct_with_carrier_field_is_bundle ... ok` | pass |
| C54 | `run classify / test named_instance_with_connections_and_params ... ok` | pass |
| C55 | `run classify / test anonymous_instance_in_analog_and_plain_call ... ok` | pass |
| C56 | `run classify / test struct_expression_classes ... ok` | pass |
| C57 | `run classify / test instance_through_template_value ... ok` | pass |
| C58 | `run classify / test behavior_without_module_is_e0401 ... ok` | pass |
| C59 | `run classify / test behavior_for_extern_module_is_e0402 ... ok` | pass |
| C60 | `run classify / test behavior_names_mismatch_is_e0403 ... ok` | pass |
| C61 | `run classify / test access_alias_resolves_by_first_argument ... ok` | pass |
| C62 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C63 | `run classify / test instance_pub_member_resolves ... ok` | pass |
| C64 | `run classify / test instance_private_member_is_e0343 ... ok` | pass |
| C65 | `run classify / test bundle_field_resolves ... ok` | pass |
| C66 | `run classify / test methods_resolve_to_impl_fn_or_builtin ... ok` | pass |
| C67 | `run classify / test unknown_receiver_is_deferred_without_diagnostic ... ok` | pass |
| C68 | `run reflect / test lookups_by_name_and_path ... ok` | pass |
| C69 | `run reflect / test qualified_names ... ok` | pass |
| C70 | `run reflect / test casts_match_kind_only ... ok` | pass |
| C71 | `run reflect / test carrier_nature_through_array_and_flip ... ok` | pass |
| C72 | `run reflect / test instance_connection_by_port ... ok` | pass |
| C73 | `run reflect / test handle_equality ... ok` | pass |
| C74 | `run reflect / test references_in_source_order ... ok` | pass |
| C75 | `run reflect / test writers_are_definitions_and_commits ... ok` | pass |
| C76 | `run reflect / test instantiated_by_lists_instances ... ok` | pass |
| C77 | `run classify / test generation_body_is_not_unrolled ... ok` | pass |
| C78 | `run classify / test self_placement_under_generation_if ... ok` | pass |
| C79 | `run reflect / test resolution_creates_no_node ... ok` | pass |
| C80 | `run docs / test every_public_pom_type_has_a_heading ... ok` | pass |
| C81 | `run docs / test every_reflection_method_is_documented ... ok` | pass |
| C82 | `run docs / test docs::every_production_is_mapped ... ok` | pass |
| C83 | `run docs / test msl_fences_parse_clean ... ok` | pass |
| C84 | `cargo test -p piperine-language --doc pom::guide 2>&1 / tee /dev/stderr / grep -qE 'test result: ok\. [1-9][0-` | pass |
| C85 | `run docs / test docs::mkdocs_navigation_lists_every_pom_page ... ok` | pass |
| C86 | `run corpus / test every_spec_block_builds_with_consistent_invariants ... ok` | pass |
| C87 | `run body / test error_nodes_are_kept ... ok` | pass |
| C88 | `run body / test depth_256_builds_on_default_stack ... ok` | pass |
| C89 | `run design / test mod_with_two_candidates_is_e0161 ... ok` | pass |
| C90 | `run design / test nested_mod_files_follow_rust_layout ... ok` | pass |
| C91 | `run design / test mod_cycle_is_e0161_and_not_reloaded ... ok` | pass |
| C92 | `cargo test -p piperine-language --test pom design:: 2>&1 / tee /dev/stderr / grep -cE 'test design::(load_from` | pass |
| C93 | `run reflect / test design_and_storage_types_implement_serde ... ok` | pass |
| C94 | `run reflect / test gallery_design_round_trips_through_json ... ok` | pass |
| C95 | `run reflect / test json_is_deterministic ... ok` | pass |
| C96 | `run design / test docs_keep_kind_and_file_across_mod_files ... ok` | pass |
| C97 | `run resolve / test use_in_a_block_resolves_with_block_scope ... ok` | pass |
| C98 | `run reflect / test references_navigate_to_declarations ... ok` | pass |
| C99 | `run classify / test generic_carrier_follows_the_resolved_bound ... ok` | pass |
| C100 | `run reflect / test qualified_names_are_unambiguous_and_findable ... ok` | pass |
| C101 | `run classify / test classify::named_binding_without_a_target_reports_the_spec_code ... ok` | pass |
| C102 | `run classify / test missing_instance_member_is_e0343 ... ok` | pass |
| C103 | `run resolve / test access_name_resolves_to_its_quantity ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^warning')` | pass |

## Output

`Run design` - exit 0

```
test design::mod_with_two_candidates_is_e0161 ... ok
test design::unreadable_root_is_an_empty_root_with_e0161 ... ok
test design::mod_without_file_is_empty_namespace_e0161 ... ok
test design::non_utf8_file_is_a_parse_diagnostic ... ok
test design::mod_loads_sibling_file_or_mod_file ... ok
test design::load_from_disk_equals_in_memory_build ... ok
test design::name_lookups_do_not_scan ... ok
test design::member_tables_scale_subquadratically ... ok
test design::nested_mod_files_follow_rust_layout ... ok
test design::docs_keep_kind_and_file_across_mod_files ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 278 filtered out; finished in 2.02s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run tree` - exit 0

```
test tree::reactions_and_deep_commits ... ok
test tree::signal_is_declared_in_its_module_only ... ok
test tree::struct_fields_and_enum_variants ... ok
test tree::generation_if_items_cover_every_arm ... ok
test tree::use_tree_flattens_to_imports ... ok
test tree::nested_contribution_is_listed ... ok
test tree::ports_in_order_with_direction_type_default ... ok
test tree::root_children_mirror_items_in_source_order ... ok
test tree::several_analog_blocks_in_order ... ok
test tree::params_type_default_where_required ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 264 filtered out; finished in 0.06s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run corpus` - exit 0

```
running 6 tests
test corpus::docs_at_every_position_round_trip ... ok
test corpus::every_item_kind_round_trips_when_written_by_hand ... ok
test corpus::a_loaded_file_rebuilds_to_its_own_tree ... ok
test corpus::check_reports_every_kind_of_broken_link ... ok
test corpus::every_spec_block_round_trips_to_its_ast ... ok
test corpus::every_spec_block_builds_with_consistent_invariants ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 289 filtered out; finished in 29.24s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run body` - exit 0

```
test body::block_and_statement_handles_walk_a_body ... ok
test body::statement_pattern_and_type_forms_lower ... ok
test body::declaration_expressions_is_preorder_over_the_body ... ok
test body::node_text_is_authored_text_and_enclosing_is_nearest_declaration ... ok
test body::error_nodes_are_kept ... ok
test body::expression_children_and_parent_are_inverse ... ok
test body::every_expression_form_has_its_kind ... ok
test body::functions_constants_metas_and_generics_round_trip ... ok
test body::depth_256_builds_on_default_stack ... ok
test body::value_bodies_round_trip ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 282 filtered out; finished in 0.15s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run resolve` - exit 0

```
test resolve::embedded_std_builds_clean ... ok
test resolve::misplaced_signal_declares_nothing ... ok
test resolve::a_blanket_trait_out_of_scope_never_links ... ok
test resolve::two_visible_blankets_keep_declaration_order ... ok
test resolve::unknown_repr_member_is_e0161 ... ok
test resolve::embedded_std_declares_no_core_name ... ok
test resolve::boltzmann_constant_resolves_to_std_constants ... ok
test resolve::catalogue_traits_and_types_resolve ... ok
test resolve::self_assoc_missing_everywhere_is_e0161 ... ok
test resolve::prelude_source_items_are_visible_everywhere ... ok

test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 224 filtered out; finished in 0.74s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run classify` - exit 0

```
test classify::named_instance_with_connections_and_params ... ok
test classify::port_kinds ... ok
test classify::self_placement_under_generation_if ... ok
test classify::shorthand_field_binds_param_and_reads_the_local ... ok
test classify::param_block_errors_are_e0320 ... ok
test classify::unknown_struct_field_is_reported_in_literals_and_patterns ... ok
test classify::struct_expression_classes ... ok
test classify::struct_with_carrier_field_is_bundle ... ok
test classify::unknown_receiver_is_deferred_without_diagnostic ... ok
test classify::unresolved_callee_is_plain_call ... ok

test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 256 filtered out; finished in 1.92s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.37s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run reflect` - exit 0

```
test reflect::types_list_their_impls_and_methods ... ok
test reflect::sar_adc_instances_name_their_modules ... ok
test reflect::references_in_source_order ... ok
test reflect::references_navigate_to_declarations ... ok
test reflect::writers_are_definitions_and_commits ... ok
test reflect::json_is_deterministic ... ok
test reflect::from_json_rejects_a_corrupted_design ... ok
test reflect::from_json_never_panics_on_a_corrupted_field ... ok
test reflect::gallery_signals_are_declared_in_their_module ... ok
test reflect::resolution_creates_no_node ... ok

test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 262 filtered out; finished in 10.56s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run docs` - exit 0

```
test docs::resolution_doc_describes_the_supertrait_rule ... ok
test docs::docs_describe_crates_and_no_prelude_sources ... ok
test docs::the_builtin_table_doc_has_no_const_row ... ok
test docs::every_code_the_pom_reports_is_documented ... ok
test docs::every_production_is_mapped ... ok
test docs::every_public_pom_type_has_a_heading ... ok
test docs::every_construct_is_mapped ... ok
test docs::msl_fences_parse_clean ... ok
test docs::every_reflection_method_is_documented ... ok
test docs::every_rust_looking_name_of_the_docs_is_declared ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 278 filtered out; finished in 0.34s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`cargo test -p piperine-language --doc pom::guide 2>&1 / tee /dev/stderr / grep -qE 'test result: ok\. [1-9][0-` - exit 0

```
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 800) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 832) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 856) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 891) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 931) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 93) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 958) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 286) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 230) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 111) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 179) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 393) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 368) ... ok

test result: ok. 54 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 3.89s
```

`cargo test -p piperine-language --test pom design:: 2>&1 / tee /dev/stderr / grep -cE 'test design::(load_from` - exit 0

```
test design::parse_diagnostics_pass_through_with_file ... ok
test design::two_builds_dump_identical ... ok
test design::mod_without_file_is_empty_namespace_e0161 ... ok
test design::mod_cycle_is_e0161_and_not_reloaded ... ok
test design::non_utf8_file_is_a_parse_diagnostic ... ok
test design::mod_with_two_candidates_is_e0161 ... ok
test design::mod_loads_sibling_file_or_mod_file ... ok
test design::unreadable_root_is_an_empty_root_with_e0161 ... ok
test design::name_lookups_do_not_scan ... ok
test design::member_tables_scale_subquadratically ... ok
test design::nested_mod_files_follow_rust_layout ... ok
test design::load_from_disk_equals_in_memory_build ... ok
test design::docs_keep_kind_and_file_across_mod_files ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 278 filtered out; finished in 1.81s
```
