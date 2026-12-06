# msl-elab proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 43 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run entry_entry_points / test entry_points::a_twin_elaborates_to_a_checked_ir ... ok` | pass |
| C2 | `run entry_entry_points / test entry_points::the_design_is_unchanged_by_elaboration ... ok` | pass |
| C3 | `run entry_entry_points / test entry_points::front_end_diagnostics_are_returned_without_an_ir ... ok` | pass |
| C4 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C4 | `run entry_entry_points / test entry_points::an_unknown_top_is_one_diagnostic ... ok` | pass |
| C5 | `run entry_entry_points / test entry_points::elaborating_twice_prints_the_same_text ... ok` | pass |
| C6 | `run params / test an_unset_param_takes_its_default ... ok` | pass |
| C7 | `run params / test a_required_param_left_out_is_e0319 ... ok` | pass |
| C8 | `run params / test a_false_where_is_e0317_with_the_path ... ok` | pass |
| C9 | `run params / test a_bound_value_that_is_not_constant_is_refused ... ok` | pass |
| C10 | `run params / test a_const_read_is_folded_once ... ok` | pass |
| C11 | `run params / test a_param_read_is_never_folded ... ok` | pass |
| C12 | `run params / test a_where_is_recorded_over_the_body_params ... ok` | pass |
| C13 | `run instances / test one_body_per_module_one_instance_per_placement ... ok` | pass |
| C14 | `run instances / test instances_come_in_pre_order ... ok` | pass |
| C15 | `run instances / test paths_start_at_the_top_module ... ok` | pass |
| C16 | `run instances / test signals_are_nodes_and_ports_bind_the_parents ... ok` | pass |
| C17 | `run instances / test instances::a_node_initial_value_is_recorded_on_body_and_design ... ok` | pass |
| C18 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C19 | `run instances / test instances::an_unnamed_placement_is_module_hash_index ... ok` | pass |
| C20 | `run instances / test a_module_that_places_itself_is_e0341 ... ok` | pass |
| C20 | `run instances / test a_module_that_places_itself_through_another_is_e0341 ... ok` | pass |
| C21 | `run analog / test value_code_lowers_to_the_same_forms_and_functions_once ... ok` | pass |
| C22 | `run analog / test probes_and_environment_lower_to_their_nodes ... ok` | pass |
| C23 | `run analog / test a_branch_is_one_unordered_pair_with_its_kind ... ok` | pass |
| C24 | `run analog / test a_sum_splits_into_direct_and_ddt_addends ... ok` | pass |
| C25 | `run analog / test a_reversed_pair_negates_its_addends ... ok` | pass |
| C26 | `run analog / test sites_are_numbered_in_source_order_and_named ... ok` | pass |
| C27 | `run analog / test a_branch_from_a_node_to_itself_is_e0241 ... ok` | pass |
| C28 | `run analog / test potential_and_flow_on_one_branch_is_e0415 ... ok` | pass |
| C29 | `run unlowered_refused_placements / test refused_placements::a_site_or_contribution_under_if_is_p0001 ... ok` | pass |
| C30 | `run unlowered_refused_placements / test refused_placements::ddt_off_the_top_of_a_flow_contribution_is_p0001 ..` | pass |
| C31 | `run unlowered_refused_placements / test refused_placements::multiplicity_or_dtemp_at_a_placement_is_e0320 ... ` | pass |
| C32 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C33 | `run unlowered_refused_placements / test refused_placements::a_diagnostic_means_no_ir ... ok` | pass |
| C34 | `run entry_entry_points / test entry_points::every_diagnostic_has_code_span_and_path ... ok` | pass |
| C35 | `run entry_entry_points / test entry_points::the_twins_elaborate_without_diagnostics ... ok` | pass |
| C36 | `run instances / test an_empty_module_is_an_empty_body ... ok` | pass |
| C37 | `run instances / test a_module_under_two_parents_is_one_body ... ok` | pass |
| C38 | `run instances / test an_unconnected_node_stays_in_the_table ... ok` | pass |
| C39 | `run analog / test a_single_addend_is_one_direct_addend ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `test ! -d crates/piperine-ir // cargo build -p piperine-ir --all-targets 2>&1 / tee /dev/stderr / (! grep -qE ` | pass |

## Output

`Run entry_entry_points` - exit 0

```
test entry_points::an_unknown_top_is_one_diagnostic ... ok
test entry_points::an_empty_top_is_one_body_and_one_instance ... ok
test entry_points::the_pom_keeps_a_top_with_node_ports_as_written ... ok
test entry_points::a_top_node_port_gets_one_host_source_instance ... ok
test entry_points::front_end_diagnostics_are_returned_without_an_ir ... ok
test entry_points::every_diagnostic_has_code_span_and_path ... ok
test entry_points::elaborating_twice_prints_the_same_text ... ok
test entry_points::a_twin_elaborates_to_a_checked_ir ... ok
test entry_points::the_design_is_unchanged_by_elaboration ... ok
test entry_points::the_twins_elaborate_without_diagnostics ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 65 filtered out; finished in 5.60s

    Finished `test` profile [unoptimized] target(s) in 0.27s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.23s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run params` - exit 0

```
test params::a_default_that_reads_itself_or_a_later_param_is_e0321 ... ok
test params::count_as_f64_reaches_the_contribution ... ok
test params::an_unset_param_takes_its_default ... ok
test params::a_false_where_is_e0317_with_the_path ... ok
test params::functions_methods_and_logic_fold ... ok
test params::division_by_zero_is_infinity_not_an_error ... ok
test params::option_param_methods_read_the_bound_case ... ok
test params::an_option_param_bound_over_the_parents_param_reads_some_of_it ... ok
test params::an_option_param_bound_to_a_value_is_some ... ok
test params::an_integer_param_is_bound_and_read ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 2.97s

    Finished `test` profile [unoptimized] target(s) in 0.19s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run instances` - exit 0

```
test instances::a_node_initial_value_that_reads_a_param_is_folded_per_variant ... ok
test instances::electrical_is_lowered_once_with_its_tolerances ... ok
test instances::one_body_per_module_one_instance_per_placement ... ok
test instances::instances_come_in_pre_order ... ok
test instances::the_pom_keeps_the_placement_through_the_param_and_the_ir_the_module ... ok
test instances::an_unnamed_placement_is_module_hash_index ... ok
test instances::a_placement_through_a_module_param_places_its_template ... ok
test instances::signals_are_nodes_and_ports_bind_the_parents ... ok
test instances::a_parent_binding_replaces_the_template ... ok
test instances::paths_start_at_the_top_module ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 174 filtered out; finished in 2.05s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run analog` - exit 0

```
test analog::probes_and_environment_lower_to_their_nodes ... ok
test analog::a_non_positive_abstol_is_e0204 ... ok
test analog::the_device_bodies_equal_the_structural_goldens ... ok
test analog::two_analog_blocks_keep_their_locals_apart ... ok
test analog::sites_are_numbered_in_source_order_and_named ... ok
test analog::a_branch_from_a_node_to_itself_is_e0241 ... ok
test analog::value_code_lowers_to_the_same_forms_and_functions_once ... ok
test analog::bound_step_under_an_if_is_p0001 ... ok
test analog::a_ddt_off_the_top_of_a_flow_contribution_is_refused ... ok
test analog::a_quantity_attribute_outside_the_three_is_e0204 ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 4.08s

    Finished `test` profile [unoptimized] target(s) in 0.21s
     Running tests/elab_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2bc09a24bfc47a27/out/elab_analog-2bc09a24bfc47a27)
```

`Run unlowered_refused_placements` - exit 0

```
test refused_placements::a_value_input_of_a_module_without_a_result_lowers_hoisted ... ok
test refused_placements::an_option_arm_with_a_block_body_is_refused_once ... ok
test refused_placements::a_diagnostic_means_no_ir ... ok
test refused_placements::a_for_loop_in_a_digital_block_lowers ... ok
test refused_placements::a_match_arm_guard_lowers ... ok
test refused_placements::a_site_on_the_left_of_a_short_circuit_still_lowers ... ok
test refused_placements::multiplicity_or_dtemp_at_a_placement_is_e0320 ... ok
test refused_placements::a_contribution_under_control_flow_lowers_where_it_was_written ... ok
test refused_placements::ddt_off_the_top_of_a_flow_contribution_is_p0001 ... ok
test refused_placements::a_site_or_contribution_under_if_is_p0001 ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 182 filtered out; finished in 3.76s

    Finished `test` profile [unoptimized] target(s) in 0.31s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```
