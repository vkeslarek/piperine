# msl-ir proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 46 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run model / test ids_are_u32_newtypes_one_per_arena ... ok` | pass |
| C2 | `run model / test a_finished_ir_has_no_mutating_operation ... ok` | pass |
| C3 | `run model / test equal_builder_sequences_give_equal_irs ... ok` | pass |
| C4 | `run model / test ir_is_send_and_sync ... ok` | pass |
| C5 | `run model / test handles_are_copy ... ok` | pass |
| C6 | `run model / test contained_items_come_in_declaration_order ... ok` | pass |
| C7 | `run model / test an_instance_reaches_its_parent_and_body ... ok` | pass |
| C8 | `run model / test path_lookup_finds_instances_and_nodes ... ok` | pass |
| C9 | `run model / test value_code_of_the_subset_is_representable ... ok` | pass |
| C10 | `run model / test a_body_holds_params_nodes_branches_and_sites ... ok` | pass |
| C11 | `run model / test a_probe_spans_two_terminals ... ok` | pass |
| C12 | `run model / test environment_reads_are_nodes ... ok` | pass |
| C13 | `run model / test model::limit_and_stimulus_sites_are_indexed ... ok` | pass |
| C14 | `run model / test a_contribution_is_addends_direct_or_ddt ... ok` | pass |
| C15 | `run model / test a_nature_carries_abstol_and_units ... ok` | pass |
| C16 | `run model / test every_expression_records_its_type ... ok` | pass |
| C17 | `run model / test one_body_serves_every_instance_of_it ... ok` | pass |
| C18 | `run model / test instances_are_stored_in_pre_order ... ok` | pass |
| C19 | `run model / test model::the_node_table_names_nature_declarer_and_initial_value ... ok` | pass |
| C20 | `run model / test the_authored_tree_is_walkable ... ok` | pass |
| C21 | `run serde / test storage_types_implement_serde ... ok` | pass |
| C22 | `run serde / test json_round_trip_gives_an_equal_ir ... ok` | pass |
| C23 | `run serde / test text_that_is_no_ir_fails_to_deserialize ... ok` | pass |
| C24 | `run print / test printed_text_shows_every_item ... ok` | pass |
| C25 | `run print / test printing_twice_is_byte_identical ... ok` | pass |
| C26 | `run print / test no_parser_of_the_text_exists ... ok` | pass |
| C27 | `run print / test unequal_irs_print_different_texts ... ok` | pass |
| C28 | `run check / test a_built_ir_checks_clean ... ok` | pass |
| C29 | `run check / test an_out_of_range_id_is_named ... ok` | pass |
| C30 | `run check / test an_instance_with_wrong_arity_is_named ... ok` | pass |
| C31 | `run check / test a_misplaced_or_duplicated_site_is_named ... ok` | pass |
| C32 | `run check / test a_wrong_type_in_an_analog_position_is_named ... ok` | pass |
| C33 | `run deps / test dependencies_follow_locals_and_calls ... ok` | pass |
| C34 | `run deps / test dependency_sets_have_a_fixed_order ... ok` | pass |
| C35 | `run deps / test affine_means_probes_meet_only_linear_operators ... ok` | pass |
| C36 | `run check / test a_top_alone_prints_and_checks ... ok` | pass |
| C37 | `run model / test a_body_without_analog_has_no_branches ... ok` | pass |
| C38 | `run check / test a_duplicated_path_is_named ... ok` | pass |
| C39 | `run deps / test a_limit_read_and_a_constant_if_keep_the_class ... ok` | pass |
| C40 | `run print / test structural_text_is_the_tree_with_types ... ok` | pass |
| C41 | `run print / test structural_text_ignores_origins_and_arena_order ... ok` | pass |
| C42 | `run print / test structural_text_shows_forms_and_types ... ok` | pass |
| C43 | `run print / test display_stays_the_full_form ... ok` | pass |
| Build | `cargo build -p piperine-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `test ! -d crates/piperine-ir // cargo build -p piperine-ir --all-targets 2>&1 / tee /dev/stderr / (! grep -qE ` | pass |

## Output

`Run model` - exit 0

```
test model::ir_is_send_and_sync ... ok
test model::one_body_serves_every_instance_of_it ... ok
test model::limit_and_stimulus_sites_are_indexed ... ok
test model::the_authored_tree_is_walkable ... ok
test model::handles_are_copy ... ok
test model::instances_are_stored_in_pre_order ... ok
test model::the_node_table_names_nature_declarer_and_initial_value ... ok
test model::path_lookup_finds_instances_and_nodes ... ok
test model::value_code_of_the_subset_is_representable ... ok
test model::a_finished_ir_has_no_mutating_operation ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 128 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run serde` - exit 0

```
running 4 tests
test serialization::storage_types_implement_serde ... ok
test serialization::text_that_is_no_ir_fails_to_deserialize ... ok
test serialization::reals_survive_bit_for_bit ... ok
test serialization::json_round_trip_gives_an_equal_ir ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/text/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/52b2b2913cc56572/out/text-52b2b2913cc56572)
```

`Run print` - exit 0

```
running 9 tests
test print::no_parser_of_the_text_exists ... ok
test print::printed_text_shows_every_item ... ok
test print::structural_text_shows_forms_and_types ... ok
test print::printing_twice_is_byte_identical ... ok
test print::structural_text_is_the_tree_with_types ... ok
test print::display_stays_the_full_form ... ok
test print::unequal_irs_print_different_texts ... ok
test print::structural_text_ignores_origins_and_arena_order ... ok
test print::a_cyclic_deep_or_shared_ir_prints ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.05s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/text/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/52b2b2913cc56572/out/text-52b2b2913cc56572)
```

`Run check` - exit 0

```
test check::a_top_alone_prints_and_checks ... ok
test check::a_table_expression_is_built_checked_and_printed ... ok
test check::a_recursive_call_or_an_unbound_local_is_named ... ok
test check::a_cyclic_expression_is_named_without_hanging ... ok
test check::an_instance_with_wrong_arity_is_named ... ok
test check::a_duplicated_path_is_named ... ok
test check::a_wrong_type_in_an_analog_position_is_named ... ok
test check::an_out_of_range_id_is_named ... ok
test check::a_misplaced_or_duplicated_site_is_named ... ok
test check::a_built_ir_checks_clean ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 139 filtered out; finished in 0.05s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run deps` - exit 0

```
running 7 tests
test dependencies::dependency_sets_have_a_fixed_order ... ok
test dependencies::a_limit_read_and_a_constant_if_keep_the_class ... ok
test dependencies::a_shared_expression_is_walked_once ... ok
test dependencies::dependencies_follow_locals_and_calls ... ok
test dependencies::a_doubling_call_chain_is_walked_once_per_signature ... ok
test dependencies::affine_means_probes_meet_only_linear_operators ... ok
test dependencies::a_deep_expression_is_walked_without_native_stack ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 142 filtered out; finished in 0.05s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```
