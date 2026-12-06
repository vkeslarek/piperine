# analog-structure proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 97 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run sswitch / test a_flow_contribution_under_an_if_on_a_probe_gives_one_volt ... ok` | pass |
| C2 | `run sswitch / test a_match_on_a_carrier_adds_only_the_selected_arm ... ok` | pass |
| C3 | `run elabstruct / test a_contribution_in_a_nested_block_lowers_as_at_the_top ... ok` | pass |
| C4 | `run sswitch / test an_untaken_contribution_leaves_the_branch_with_zero_flow ... ok` | pass |
| C5 | `run sswitch / test a_bound_step_under_an_if_caps_only_the_steps_that_executed_it ... ok` | pass |
| C5 | `run watch / test a_cap_of_infinity_caps_nothing ... ok` | pass |
| C6 | `run elabstruct / test a_contribution_in_a_closure_is_refused_at_parse ... ok` | pass |
| C7 | `run elabstruct / test a_probe_in_the_selector_of_a_potential_capable_branch_is_e0414 ... ok` | pass |
| C8 | `run elabstruct / test a_selector_through_a_value_input_is_judged_per_placement ... ok` | pass |
| C9 | `run elabstruct / test params_only_selectors_fix_the_kind_and_mark_the_params_structural ... ok` | pass |
| C10 | `run elabstruct / test a_fixed_zero_potential_branch_merges_its_nodes ... ok` | pass |
| C10 | `run parop / test op::diode_series_resistance_with_series_resistance_zero_merges_and_matches_resistor_and_diode` | pass |
| C11 | `run elabstruct / test params_only_selectors_enabling_both_kinds_are_e0415 ... ok` | pass |
| C12 | `run elabstruct / test a_selector_on_a_carrier_or_the_environment_keeps_the_flow_unknown ... ok` | pass |
| C13 | `run sswitch / test the_switch_shorts_at_one_microsecond ... ok` | pass |
| C14 | `run sswitch / test a_switch_changes_kind_at_the_step_after_the_instant ... ok` | pass |
| C15 | `run sswitch / test both_kinds_enabled_in_one_solve_fail_with_e0418 ... ok` | pass |
| C15 | `run tstruct / test both_kinds_enabled_return_e0418_naming_the_branch ... ok` | pass |
| C16 | `run sswitch / test an_ac_sweep_takes_the_switch_kind_with_static_false ... ok` | pass |
| C17 | `run partran / test uic_rc ... ok` | pass |
| C18 | `run sswitch / test switch::capacitor_with_initial_condition_has_the_admittance_of_a_capacitor_in_ac ... ok` | pass |
| C19 | `run sderiv / test bounded_holds_its_state_at_the_bound ... ok` | pass |
| C20 | `run smodules / test modules::integrator_holds_initial_condition_while_reset_then_integrates ... ok` | pass |
| C21 | `run smodules / test modules::integrator_is_one_over_imaginary_unit_omega_in_ac ... ok` | pass |
| C22 | `run smodules / test modules::integrator_holds_its_result_at_initial_condition_at_the_operating_point ... ok` | pass |
| C23 | `run elabstruct / test structure::the_standard_library_idt_is_the_generic_module_at_its_default_nature ... ok` | pass |
| C24 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C25 | `run elabstruct / test the_section_18_diode_type_checks_with_its_option_param ... ok` | pass |
| C25 | `run parop / test op::diode_rs ... ok` | pass |
| C26 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C27 | `run sswitch / test a_limit_under_an_untaken_branch_neither_vetoes_nor_moves ... ok` | pass |
| C28 | `run sswitch / test switch::a_junction_enabled_after_the_operating_point_reaches_the_resistor_and_diode_solutio` | pass |
| C29 | `run sswitch / test a_limit_reads_a_carrier_through_known_or ... ok` | pass |
| C30 | `run sswitch / test an_ac_stim_under_an_if_drives_only_when_enabled ... ok` | pass |
| C31 | `run sswitch / test an_ac_stim_reads_its_magnitude_from_a_carrier ... ok` | pass |
| C32 | `run partran / test tran_rc_with_a_scaled_derivative ... ok` | pass |
| C32 | `run parac / test ac_rc_with_a_scaled_derivative ... ok` | pass |
| C33 | `run sderiv / test derivative::a_derivative_times_a_probe_is_gain_voltage_derivative_over_time ... ok` | pass |
| C34 | `run elabstruct / test a_body_let_of_ddt_read_as_an_addend_gives_the_inline_rows ... ok` | pass |
| C35 | `run sderiv / test an_event_reads_the_derivative_of_the_step ... ok` | pass |
| C36 | `run plan / test a_derivative_abstol_names_its_pin ... ok` | pass |
| C36 | `run sderiv / test a_looser_derivative_abstol_takes_fewer_steps ... ok` | pass |
| C37 | `run smodules / test a_value_input_of_a_module_without_a_result_drives_its_contribution ... ok` | pass |
| C38 | `run smodules / test a_value_input_is_differentiated_in_ac ... ok` | pass |
| C39 | `run smodules / test a_value_input_reads_the_callers_carrier_from_its_change ... ok` | pass |
| C40 | `run typestruct / test a_continuous_argument_read_by_a_callee_definition_is_e0336 ... ok` | pass |
| C41 | `run smodules / test a_value_input_read_in_a_reaction_is_the_callers_value_at_that_instant ... ok` | pass |
| C42 | `run smodules / test lag_follows_one_minus_exp ... ok` | pass |
| C43 | `run smodules / test lag_is_a_first_order_low_pass_in_ac ... ok` | pass |
| C44 | `run elabstruct / test two_placements_with_equal_arguments_are_two_instances ... ok` | pass |
| C45 | `run smodules / test a_lag_under_an_untaken_branch_keeps_integrating ... ok` | pass |
| C46 | `run smodules / test a_named_lag_is_one_instance_for_analog_and_its_event ... ok` | pass |
| C47 | `run smodules / test slew_bounds_the_rate_and_tracks_at_the_operating_point ... ok` | pass |
| C48 | `run smodules / test modules::feedback_through_the_integrator_decays_exponentially ... ok` | pass |
| C49 | `run typestruct / test a_cycle_with_a_direct_dependence_at_every_result_is_e0353 ... ok` | pass |
| C50 | `run typestruct / test feedback_through_an_unknown_of_a_module_is_accepted ... ok` | pass |
| C51 | `run sreach / test the_parent_probes_a_pub_node_of_its_child ... ok` | pass |
| C52 | `run sreach / test the_parent_loads_a_pub_node_of_its_child ... ok` | pass |
| C53 | `run sreach / test the_parent_reads_a_pub_carrier_of_its_child ... ok` | pass |
| C54 | `run sreach / test the_parent_reads_a_pub_param_and_a_pub_let_of_its_child ... ok` | pass |
| C55 | `run typestruct / test structure::instance_name_of_an_item_that_is_not_pub_is_e0343 ... ok` | pass |
| C56 | `run typestruct / test a_commit_to_a_childs_carrier_is_e0222 ... ok` | pass |
| C57 | `run sparams / test a_body_let_as_a_param_value_sets_the_corner ... ok` | pass |
| C58 | `run elabstruct / test a_param_value_let_may_read_another_let ... ok` | pass |
| C59 | `run elabstruct / test a_param_value_let_that_reads_a_probe_is_e0321 ... ok` | pass |
| C60 | `run apibind / test bindings::a_binding_of_count_recomputes_the_scale_a_body_let_derives ... ok` | pass |
| C61 | `run sreach / test inflow_sums_the_flows_of_the_modules_branches_at_the_port ... ok` | pass |
| C62 | `run sreach / test inflow_includes_a_childs_branch_on_the_port ... ok` | pass |
| C63 | `run sreach / test inflow_is_differentiated_in_ac ... ok` | pass |
| C64 | `run typestruct / test inflow_of_a_node_that_is_not_a_port_is_e0243 ... ok` | pass |
| C65 | `run typestruct / test inflow_on_the_left_of_a_contribution_is_e0410 ... ok` | pass |
| C66 | `run apibind / test a_timed_set_fires_changed_once_at_its_time ... ok` | pass |
| C67 | `run apibind / test prev_of_a_param_reads_its_own_value_then_the_value_before_a_set ... ok` | pass |
| C68 | `run apibind / test a_binding_before_the_run_fires_no_changed ... ok` | pass |
| C69 | `run apibind / test an_initial_value_over_a_param_follows_its_binding ... ok` | pass |
| C70 | `run sparams / test a_node_initial_value_over_a_param_holds_the_operating_point ... ok` | pass |
| C71 | `run typestruct / test an_initial_value_that_reads_a_carrier_is_e0210 ... ok` | pass |
| C72 | `run elabstruct / test a_childs_own_signal_is_bound_to_own_in_the_authored_child ... ok` | pass |
| C73 | `run irstruct / test an_own_terminal_prints_and_round_trips ... ok` | pass |
| C74 | `run elabstruct / test a_design_with_own_terminals_passes_check ... ok` | pass |
| C75 | `run frozen / test the_interpreter_refuses_each_analog_structure_form_by_name ... ok` | pass |
| C76 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok` | pass |
| C76 | `run twins / test the_two_backends_print_the_same_bytes ... ok` | pass |
| C76 | `run tgolden / test the_five_core_bodies_print_as_the_golden_files ... ok` | pass |
| C77 | `run partran / test tran_rc ... ok` | pass |
| C77 | `run parac / test ac_rc ... ok` | pass |
| C77 | `run parop / test divider ... ok` | pass |
| C77 | `run pardc / test dc::diode_iv ... ok` | pass |
| C77 | `run corpus / test corpus::every_twin_has_a_circuit_and_a_test ... ok` | pass |
| C77 | `git diff --exit-code origin/main -- crates/piperine-parity/src/contract.rs` | pass |
| C78 | `run partran / test uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok` | pass |
| C78 | `run parop / test op::diode_series_resistance_runs_and_prints_the_skip_line_without_ngspice ... ok` | pass |
| C79 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C79 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| Build | `cargo build -p piperine-language -p piperine-ir -p piperine-plan -p piperine-transpile -p piperine-interpreter` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run sswitch` - exit 0

```
test switch::an_ac_sweep_takes_the_switch_kind_with_static_false ... ok
test switch::a_flow_ac_stim_under_a_statement_if_drives_only_when_enabled ... ok
test switch::a_limit_under_an_untaken_branch_neither_vetoes_nor_moves ... ok
test switch::an_untaken_contribution_leaves_the_branch_with_zero_flow ... ok
test switch::capacitor_with_initial_condition_has_the_admittance_of_a_capacitor_in_ac ... ok
test switch::two_enabled_flow_arms_sum ... ok
test switch::a_bound_step_under_an_if_caps_only_the_steps_that_executed_it ... ok
test switch::a_switch_changes_kind_at_the_step_after_the_instant ... ok
test switch::a_junction_enabled_after_the_operating_point_reaches_the_resistor_and_diode_solution ... ok
test switch::the_switch_shorts_at_one_microsecond ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 53 filtered out; finished in 6.90s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```

`Run elabstruct` - exit 0

```
test structure::a_selector_through_a_value_input_is_judged_per_placement ... ok
test structure::params_only_selectors_fix_the_kind_and_mark_the_params_structural ... ok
test structure::a_contribution_in_a_nested_block_lowers_as_at_the_top ... ok
test structure::the_water_model_places_idt_and_waits_for_the_flow_probe ... ok
test structure::two_instances_with_different_key_values_get_two_bodies ... ok
test structure::two_placements_with_equal_arguments_are_two_instances ... ok
test structure::a_param_value_let_that_reads_a_probe_is_e0321 ... ok
test structure::a_probe_in_the_selector_of_a_potential_capable_branch_is_e0414 ... ok
test structure::a_selector_on_a_carrier_or_the_environment_keeps_the_flow_unknown ... ok

test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 158 filtered out; finished in 3.67s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.94s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run watch` - exit 0

```
test assembly_watch::a_cap_of_minus_infinity_or_nan_is_e0509 ... ok
test assembly_watch::accept_reports_the_smallest_cap ... ok
test assembly_watch::accept_fails_with_e0510_on_an_invalid_tolerance ... ok
test assembly_watch::an_infinite_cross_watch_fails_the_solve ... ok
test assembly_watch::rising_reports_a_sign_change_without_accepting ... ok
test assembly_watch::an_instance_lists_its_terms_and_var_watches_and_reads_a_term ... ok
test assembly_watch::samples_are_the_continuous_pins_reactions_read ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 0.00s

   Compiling piperine-analog-solver v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-analog-solver)
   Compiling piperine-solver v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-solver)
   Compiling piperine-device-fixtures v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-device-fixtures)
    Finished `test` profile [unoptimized] target(s) in 15.84s
     Running tests/assembly/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/231e2a4c72d92ef4/out/assembly-231e2a4c72d92ef4)
```

`Run parop` - exit 0

```
running 7 tests
test op::diode_rs ... ok
test op::divider ... ok
test op::diode_series ... ok
test op::diode_series_resistance_runs_and_prints_the_skip_line_without_ngspice ... ok
test op::isrc_r ... ok
test op::tnom_res ... ok
test op::diode_series_resistance_with_series_resistance_zero_merges_and_matches_resistor_and_diode ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 50 filtered out; finished in 5.84s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run tstruct` - exit 0

```
test structure::a_derivative_state_is_written_outside_every_condition ... ok
test structure::a_conditional_flow_contribution_adds_only_when_its_arm_runs ... ok
test structure::a_switch_with_neither_kind_has_zero_flow ... ok
test structure::a_param_previous_decodes_its_previous_bytes ... ok
test structure::a_derivative_read_is_its_rate_pin ... ok
test structure::a_derivative_abstol_function_writes_its_pin ... ok
test structure::a_disabled_cap_writes_infinity ... ok
test structure::a_switch_equation_follows_its_enabled_kind ... ok
test structure::both_kinds_enabled_return_e0418_naming_the_branch ... ok
test structure::an_executed_cap_that_is_not_finite_and_positive_is_e0509 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out; finished in 9.89s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/da0fc60832f01751/out/analog-da0fc60832f01751)
```

`Run partran` - exit 0

```
test tran::delay_tline ... ok
test tran::tran_floor ... ok
test tran::tran_jump ... ok
test tran::tran_corner ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::uic_rc ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_clipper ... ok
test tran::tran_rc ... ok
test tran::tran_dq ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 6.77s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run sderiv` - exit 0

```
running 4 tests
test derivative::bounded_holds_its_state_at_the_bound ... ok
test derivative::a_derivative_times_a_probe_is_gain_voltage_derivative_over_time ... ok
test derivative::a_looser_derivative_abstol_takes_fewer_steps ... ok
test derivative::an_event_reads_the_derivative_of_the_step ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 65 filtered out; finished in 5.02s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```

`Run smodules` - exit 0

```
test modules::a_lag_under_an_untaken_branch_keeps_integrating ... ok
test generic_modules::a_generic_module_takes_a_whole_array_and_a_window_of_one_at_a_port_of_length_rows ... ok
test modules::a_value_input_reads_the_callers_carrier_from_its_change ... ok
test modules::a_value_input_read_in_a_reaction_is_the_callers_value_at_that_instant ... ok
test generic_modules::generic_modules_run_with_explicit_and_inferred_arguments ... ok
test modules::feedback_through_the_integrator_decays_exponentially ... ok
test modules::integrator_holds_initial_condition_while_reset_then_integrates ... ok
test modules::a_named_lag_is_one_instance_for_analog_and_its_event ... ok
test modules::lag_follows_one_minus_exp ... ok
test modules::slew_bounds_the_rate_and_tracks_at_the_operating_point ... ok

test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 91 filtered out; finished in 10.39s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.27s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run parac` - exit 0

```
running 3 tests
test ac::delay_transmission_line_ac ... ok
test ac::ac_rc_with_a_scaled_derivative ... ok
test ac::ac_rc ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 2.37s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run plan` - exit 0

```
test structure_shape::a_param_changed_event_reads_the_params_changed_byte ... ok
test structure_shape::a_switch_branch_has_a_flow_pin_and_an_equation_term ... ok
test structure_shape::a_derivative_site_has_a_rate_pin_and_two_terms ... ok
test structure_shape::a_derivative_read_is_a_differentiable_pin_read ... ok
test structure_shape::a_param_previous_reads_its_previous_part ... ok
test structure_shape::a_derivative_abstol_names_its_pin ... ok
test structure_shape::unchecked_body::an_own_terminal_on_a_branch_is_a_plan_error_not_a_panic ... ok
test structure_shape::a_switch_equation_is_not_affine ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 47 filtered out; finished in 0.00s

   Compiling piperine-plan v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-plan)
   Compiling piperine-interpreter v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-interpreter)
    Finished `test` profile [unoptimized] target(s) in 1.53s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run typestruct` - exit 0

```
test structure::instance_name_of_an_item_that_is_not_pub_is_e0343 ... ok
test structure::a_continuous_argument_read_by_a_callee_definition_is_e0336 ... ok
test structure::instance_name_types_as_the_pub_item ... ok
test structure::feedback_through_an_unknown_of_a_module_is_accepted ... ok
test structure::a_listed_attribute_on_the_wrong_item_is_e0904 ... ok
test structure::an_attribute_a1_does_not_list_is_e0904 ... ok
test structure::a_cycle_with_a_direct_dependence_at_every_result_is_e0353 ... ok
test structure::a_discrete_argument_read_by_a_callee_definition_is_accepted ... ok
test structure::an_initial_value_that_reads_a_carrier_is_e0210 ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 58 filtered out; finished in 1.84s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.50s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run sreach` - exit 0

```
test nested_reach::a_cell_through_generic_templates_three_and_four_levels_down_reads_its_node_lets_carrier_and_params ... ok
test nested_reach::a_given_value_over_a_param_of_the_reader_one_and_three_levels_down_reads_the_cell_it_sets ... ok
test reach::the_parent_loads_a_pub_node_of_its_child ... ok
test reach::the_parent_probes_a_pub_node_of_its_child ... ok
test reach::the_parent_reads_a_pub_param_and_a_pub_let_of_its_child ... ok
test nested_reach::a_cell_of_a_generation_three_and_four_levels_down_reads_the_iteration_its_index_names ... ok
test nested_reach::a_let_over_a_param_and_the_solve_one_three_and_four_levels_down_reads_the_placements_params ... ok
test reach::the_parent_reads_a_pub_carrier_of_its_child_in_a_reaction_and_a_definition ... ok
test reach::the_parent_reads_a_pub_carrier_of_its_child ... ok
test nested_reach::a_parent_drives_a_resolved_carrier_of_a_cell_three_levels_down ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 94 filtered out; finished in 6.96s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run sparams` - exit 0

```
test params::a_body_let_as_a_param_value_sets_the_corner ... ok
test params::a_composite_param_needs_no_repr_and_no_read_by_analog ... ok
test params::a_unit_enum_with_no_derive_is_a_param ... ok
test params::an_integer_param_runs_with_its_value ... ok
test params::an_enum_param_runs_its_arm ... ok
test params::a_payload_enum_param_runs_its_variant ... ok
test params::a_node_initial_value_over_a_param_starts_newton_in_an_operating_point ... ok
test params::an_option_param_runs_its_case ... ok
test params::a_node_initial_value_over_a_param_holds_the_operating_point ... ok
test params::every_read_of_an_option_param_gives_the_bound_case ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 105 filtered out; finished in 2.90s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run apibind` - exit 0

```
running 8 tests
test bindings::prev_of_a_param_reads_its_own_value_then_the_value_before_a_set ... ok
test bindings::a_binding_before_the_run_fires_no_changed ... ok
test bindings::a_before_run_binding_of_a_plain_param_is_still_the_hosts_write ... ok
test bindings::a_timed_set_fires_changed_once_at_its_time ... ok
test bindings::a_binding_of_count_recomputes_the_scale_a_body_let_derives ... ok
test bindings::a_write_of_a_structural_param_after_open_is_e0803 ... ok
test bindings::a_before_run_binding_of_a_structural_param_selects_its_variant ... ok
test bindings::an_initial_value_over_a_param_follows_its_binding ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 7.42s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run irstruct` - exit 0

```
test structure::an_own_terminal_outside_a_child_is_broken ... ok
test structure::an_own_terminal_that_names_a_port_is_broken ... ok
test structure::merging_two_nodes_leaves_one_and_rewrites_every_instance ... ok
test structure::merging_a_node_into_ground_removes_it ... ok
test structure::an_instance_that_binds_a_merge_to_two_nodes_is_broken ... ok
test structure::contributions_lists_each_with_its_enclosing_conditions ... ok
test structure::an_own_terminal_prints_and_round_trips ... ok
test structure::the_structure_records_print_and_round_trip ... ok
test structure::a_param_changed_event_prints_and_round_trips ... ok
test structure::a_derivative_site_prints_and_round_trips ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 123 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run frozen` - exit 0

```
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::a_body_with_an_amended_form_is_rejected_by_name ... ok
test frozen::a_digital_body_is_rejected_by_name ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.01s

   Compiling piperine-interpreter v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-interpreter)
    Finished `test` profile [unoptimized] target(s) in 0.75s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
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

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.69s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run tgolden` - exit 0

```
running 7 tests
test a_keyword_identifier_is_raw_and_the_abi_name_is_not ... ok
test a_body_without_analog_prints_no_terms_function ... ok
test each_function_is_a_generic_fn_and_each_body_a_device_mod ... ok
test every_item_sits_under_its_path_and_origin ... ok
test the_five_core_bodies_print_as_the_golden_files ... ok
test transpiling_twice_gives_the_same_bytes ... ok
test a_design_with_nothing_to_run_has_no_module ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.83s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/golden.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/f541f6c57ca46f75/out/golden-f541f6c57ca46f75)
```

`Run pardc` - exit 0

```
running 2 tests
test dc::diode_rev ... ok
test dc::diode_iv ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 55 filtered out; finished in 1.98s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run corpus` - exit 0

```
running 8 tests
test corpus::tests_ngspice_holds_no_twin ... ok
test corpus::the_guards_report_planted_text ... ok
test corpus::a_literal_tolerance_in_a_parity_target_is_reported ... ok
test corpus::no_parity_target_compares_against_a_literal ... ok
test corpus::every_twin_has_its_files_in_one_scenario_directory ... ok
test corpus::a_scenario_with_benches_holds_a_manifest ... ok
test corpus::the_layout_guards_report_planted_trees ... ok
test corpus::every_twin_has_a_circuit_and_a_test ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.13s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`git diff --exit-code origin/main -- crates/piperine-parity/src/contract.rs` - exit 0

```
(no output)
```
