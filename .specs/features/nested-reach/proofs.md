# nested-reach proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 41 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run elabnested / test a_node_is_reached_three_and_four_levels_below_the_reader ... ok` | pass |
| C2 | `run sourcenested / test a_cell_three_and_four_levels_down_through_templates_reads_its_node_lets_carrier_and_pa` | pass |
| C3 | `run sourcenested / test a_cell_of_a_generation_three_and_four_levels_down_reads_the_iteration_its_index_names ` | pass |
| C4 | `run elabnested / test a_reach_is_the_same_wherever_the_models_and_the_top_are_written ... ok` | pass |
| C5 | `run elabnested / test a_param_and_a_let_over_the_params_read_the_value_the_placement_gives_three_and_four_leve` | pass |
| C6 | `run elabnested / test a_let_over_the_solve_reaches_the_node_it_reads_three_and_four_levels_below_the_reader ..` | pass |
| C7 | `run elabnested / test a_carrier_is_reached_three_and_four_levels_below_the_reader ... ok` | pass |
| C8 | `run sourcenested / test a_cell_three_and_four_levels_down_by_name_reads_its_node_lets_carrier_and_params ... o` | pass |
| C9 | `run elabnested / test a_cycle_of_node_connections_three_and_four_levels_deep_binds_each_port ... ok` | pass |
| C10 | `run sourcenested / test a_cycle_of_node_connections_three_and_four_levels_deep_runs_as_hardware ... ok` | pass |
| C11 | `run sourcenested / test a_cycle_of_node_connections_through_a_generation_four_levels_deep_runs_as_hardware ...` | pass |
| C12 | `run typesnested / test every_kind_of_item_types_three_and_four_levels_below_the_reader ... ok` | pass |
| C13 | `run typesnested / test a_cycle_of_node_connections_three_and_four_levels_deep_types_as_hardware ... ok` | pass |
| C14 | `run typesnested / test an_item_that_is_not_pub_is_refused_three_and_four_levels_below_the_reader ... ok` | pass |
| C15 | `run elabnested / test a_missing_or_private_item_is_e0343_three_and_four_levels_below_the_reader ... ok` | pass |
| C16 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C17 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C18 | `run elabhandles / test a_cycle_of_node_connections_through_any_depth_of_reach_binds_each_port ... ok` | pass |
| C19 | `run elabtemplates / test a_non_node_item_through_a_template_reads_the_concrete_module ... ok` | pass |
| C20 | `run elabnested / test a_drive_of_a_resolved_carrier_of_a_cell_three_levels_down_is_held_beside_the_cells_own .` | pass |
| C21 | `run sourcenested / test a_parent_drives_a_resolved_carrier_of_a_cell_three_levels_down ... ok` | pass |
| C22 | `run sourcenested / test a_cell_through_generic_templates_three_and_four_levels_down_reads_its_node_lets_carrie` | pass |
| C23 | `run elabnested / test a_reach_refused_for_its_cause_reports_that_cause_once ... ok` | pass |
| C24 | `run elabnested / test a_let_over_the_solve_three_and_four_levels_below_the_reader_is_elaborated_in_one_pass ..` | pass |
| C25 | `run elabnested / test every_read_whose_hops_the_text_names_is_elaborated_in_one_pass ... ok` | pass |
| C26 | `run elabnested / test a_refusal_of_another_cause_hides_no_refusal_of_a_read ... ok` | pass |
| C27 | `run elabnested / test a_let_over_the_solve_and_a_param_reads_the_value_the_placement_gives_one_three_and_four_` | pass |
| C28 | `run typesnested / test a_let_over_a_param_and_the_solve_types_one_three_and_four_levels_below_the_reader ... o` | pass |
| C29 | `run sourcenested / test a_let_over_a_param_and_the_solve_one_three_and_four_levels_down_reads_the_placements_p` | pass |
| C30 | `run elabnested / test a_given_value_over_a_param_of_the_reader_is_read_in_place_one_and_three_levels_below ...` | pass |
| C31 | `run sourcenested / test a_given_value_over_a_param_of_the_reader_one_and_three_levels_down_reads_the_cell_it_s` | pass |
| C32 | `run elabnested / test a_placement_with_a_false_where_or_a_missing_param_is_reported_once_through_a_reach ... o` | pass |
| C33 | `run elabnested / test a_placement_in_generation_reads_a_param_of_its_module_and_the_loop_variable ... ok` | pass |
| C34 | `run sourcenested / test a_cell_in_generation_whose_param_reads_a_param_and_the_loop_variable_runs_at_each_iter` | pass |
| C35 | `run elabnested / test a_param_in_generation_over_a_param_and_the_loop_variable_reads_through_three_levels ... ` | pass |
| C36 | `run sourcenested / test the_params_of_a_cell_in_generation_over_a_param_and_the_loop_variable_read_three_level` | pass |
| C37 | `run elabnested / test a_body_reads_the_param_of_its_own_generated_child_over_a_param_and_the_loop_variable ...` | pass |
| C38 | `run elabnested / test a_condition_over_the_param_of_an_own_generated_child_reads_the_iterations_value ... ok` | pass |
| C39 | `run sourcenested / test a_body_reads_the_params_of_its_own_cells_in_generation_one_level_down ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-analog-solver -p piperine-solver -p piperin` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run elabnested` - exit 0

```
test nested_reach::a_let_over_the_solve_reaches_the_node_it_reads_three_and_four_levels_below_the_reader ... ok
test nested_reach::a_let_over_the_solve_three_and_four_levels_below_the_reader_is_elaborated_in_one_pass ... ok
test nested_reach::a_carrier_is_reached_three_and_four_levels_below_the_reader ... ok
test nested_reach::a_node_is_reached_three_and_four_levels_below_the_reader ... ok
test nested_reach::a_param_and_a_let_over_the_params_read_the_value_the_placement_gives_three_and_four_levels_below ... ok
test nested_reach::a_cycle_of_node_connections_three_and_four_levels_deep_binds_each_port ... ok
test nested_reach::a_let_over_the_solve_and_a_param_reads_the_value_the_placement_gives_one_three_and_four_levels_below ... ok
test nested_reach::a_missing_or_private_item_is_e0343_three_and_four_levels_below_the_reader ... ok
test nested_reach::a_reach_is_the_same_wherever_the_models_and_the_top_are_written ... ok
test nested_reach::every_read_whose_hops_the_text_names_is_elaborated_in_one_pass ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 174 filtered out; finished in 21.75s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run sourcenested` - exit 0

```
test nested_reach::a_cycle_of_node_connections_through_a_generation_four_levels_deep_runs_as_hardware ... ok
test nested_reach::a_body_reads_the_params_of_its_own_cells_in_generation_one_level_down ... ok
test nested_reach::a_cell_three_and_four_levels_down_by_name_reads_its_node_lets_carrier_and_params ... ok
test nested_reach::a_cell_three_and_four_levels_down_through_templates_reads_its_node_lets_carrier_and_params ... ok
test nested_reach::a_given_value_over_a_param_of_the_reader_one_and_three_levels_down_reads_the_cell_it_sets ... ok
test nested_reach::a_cycle_of_node_connections_three_and_four_levels_deep_runs_as_hardware ... ok
test nested_reach::a_cell_through_generic_templates_three_and_four_levels_down_reads_its_node_lets_carrier_and_params ... ok
test nested_reach::a_cell_of_a_generation_three_and_four_levels_down_reads_the_iteration_its_index_names ... ok
test nested_reach::a_let_over_a_param_and_the_solve_one_three_and_four_levels_down_reads_the_placements_params ... ok
test nested_reach::a_parent_drives_a_resolved_carrier_of_a_cell_three_levels_down ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 103 filtered out; finished in 4.99s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run typesnested` - exit 0

```
running 4 tests
test nested_reach::a_cycle_of_node_connections_three_and_four_levels_deep_types_as_hardware ... ok
test nested_reach::every_kind_of_item_types_three_and_four_levels_below_the_reader ... ok
test nested_reach::an_item_that_is_not_pub_is_refused_three_and_four_levels_below_the_reader ... ok
test nested_reach::a_let_over_a_param_and_the_solve_types_one_three_and_four_levels_below_the_reader ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 68 filtered out; finished in 3.43s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.24s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run elabhandles` - exit 0

```
test handles::a_contribution_through_a_let_bound_to_a_node_is_the_nodes ... ok
test handles::an_access_a_let_bound_nodes_nature_lacks_is_e0206 ... ok
test handles::a_node_of_a_child_connects_to_another_placement ... ok
test handles::a_placement_binds_the_node_of_a_child_written_after_it ... ok
test handles::a_cycle_of_node_connections_through_any_depth_of_reach_binds_each_port ... ok
test handles::parentheses_around_a_node_argument_lower_to_the_node ... ok
test handles::a_cycle_of_node_connections_binds_each_port_to_the_node_it_names ... ok
test handles::a_node_chosen_through_lets_and_arm_statements_folds_to_the_node ... ok
test handles::a_choice_whose_condition_assigns_folds_and_ends ... ok
test handles::a_let_assigned_only_values_of_elaboration_folds_to_the_node_it_holds_there ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 174 filtered out; finished in 3.36s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run elabtemplates` - exit 0

```
test templates::the_trait_of_a_combined_bound_dispatches_to_the_template_modules_impl ... ok
test templates::two_templates_of_one_generic_module_with_different_arguments_are_two_values ... ok
test templates::a_template_carrying_composite_params_places_with_and_without_a_result ... ok
test templates::templates_fold_from_constants_functions_and_two_levels_of_params ... ok
test templates::a_template_placement_is_identical_to_the_written_placement ... ok
test templates::two_templates_with_equal_composite_params_are_one_value ... ok
test templates::a_param_declared_as_an_array_of_templates_runs_by_default_and_by_override ... ok
test templates::a_bare_module_name_used_as_a_value_places_its_template_with_every_default ... ok
test templates::an_array_of_templates_written_as_a_repeat_is_that_many_equal_templates ... ok
test templates::every_callee_form_elaborates_to_what_it_names ... ok

test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 158 filtered out; finished in 7.56s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```
