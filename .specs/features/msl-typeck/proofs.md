# msl-typeck proofs

**HEAD**: a8e9bdbb7
**Tree**: dirty - crates/piperine-repository-guards/allowances/proof_ledger.tsv
**Shell**: /bin/sh
**Result**: 44 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run entry_entry_points / test entry_points::the_reachable_set_of_a_twin_is_typed ... ok` | pass |
| C2 | `run entry_entry_points / test entry_points::the_design_is_unchanged_by_the_check ... ok` | pass |
| C3 | `run values / test a_deferred_method_is_resolved ... ok` | pass |
| C4 | `run entry_entry_points / test entry_points::checking_twice_gives_equal_tables ... ok` | pass |
| C5 | `run values / test literals_are_f64_or_bool ... ok` | pass |
| C6 | `run values / test operators_type_as_rust_types_them ... ok` | pass |
| C7 | `run values / test if_and_block_take_their_value_type ... ok` | pass |
| C8 | `run values / test a_let_takes_its_initializer_type ... ok` | pass |
| C9 | `run values / test a_call_takes_its_declared_result ... ok` | pass |
| C10 | `run values / test catalogue_methods_on_f64_are_f64 ... ok` | pass |
| C11 | `run values / test a_closure_takes_its_types_from_the_parameter ... ok` | pass |
| C12 | `run values / test a_mismatch_names_both_types ... ok` | pass |
| C13 | `run modules / test params_are_f64_or_bool ... ok` | pass |
| C14 | `run modules / test a_default_of_the_wrong_type_is_rejected ... ok` | pass |
| C15 | `run modules / test a_where_that_is_not_bool_is_e0318 ... ok` | pass |
| C16 | `run modules / test ports_and_signals_are_nodes_and_gnd_fits_any ... ok` | pass |
| C17 | `run modules / test modules::a_node_initial_value_that_is_not_f64_is_e0210 ... ok` | pass |
| C18 | `run modules / test a_placement_checks_nodes_count_and_params ... ok` | pass |
| C19 | `run modules / test a_node_of_another_nature_is_e0251 ... ok` | pass |
| C20 | `run analog / test potential_probes_are_f64 ... ok` | pass |
| C21 | `run analog / test probe_nodes_of_two_natures_are_e0240 ... ok` | pass |
| C22 | `run analog / test a_contribution_target_that_is_no_probe_is_e0410 ... ok` | pass |
| C23 | `run analog / test a_contribution_that_is_not_f64_is_e0417 ... ok` | pass |
| C24 | `run analog / test ddt_ac_stim_and_environment_are_f64 ... ok` | pass |
| C25 | `run analog / test limit_checks_its_input_function_and_seed ... ok` | pass |
| C26 | `run analog / test a_core_primitive_in_a_fn_is_e0450 ... ok` | pass |
| C27 | `run subset / test a_construct_outside_the_subset_is_p0001 ... ok` | pass |
| C28 | `run subset / test p0001_names_the_construct ... ok` | pass |
| C29 | `run subset / test unreached_items_are_not_reported ... ok` | pass |
| C30 | `run entry_entry_points / test entry_points::a_design_with_diagnostics_gives_them_back ... ok` | pass |
| C31 | `run entry_entry_points / test entry_points::an_unknown_top_is_one_diagnostic ... ok` | pass |
| C32 | `run values / test diagnostics_come_in_source_order_one_per_expression ... ok` | pass |
| C33 | `run entry_entry_points / test entry_points::every_diagnostic_has_a_span_and_a_code ... ok` | pass |
| C34 | `run values / test a_recursive_function_is_typed_from_its_signature ... ok` | pass |
| C35 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C36 | `run entry_entry_points / test entry_points::a_const_is_typed_once_by_its_declared_type ... ok` | pass |
| C37 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C38 | `run modules / test a_where_on_a_module_or_fn_is_bool ... ok` | pass |
| C39 | `run modules / test a_core_primitive_is_checked_where_it_is_written ... ok` | pass |
| C40 | `run modules / test an_environment_function_in_a_const_context_is_e0323 ... ok` | pass |
| C41 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C42 | `run values / test an_unsupported_form_does_not_hide_an_independent_error ... ok` | pass |
| C43 | `run subset / test std_types_outside_the_subset_are_p0001 ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run entry_entry_points` - exit 0

```
running 7 tests
test entry_points::checking_twice_gives_equal_tables ... ok
test entry_points::an_unknown_top_is_one_diagnostic ... ok
test entry_points::a_design_with_diagnostics_gives_them_back ... ok
test entry_points::a_const_is_typed_once_by_its_declared_type ... ok
test entry_points::every_diagnostic_has_a_span_and_a_code ... ok
test entry_points::the_design_is_unchanged_by_the_check ... ok
test entry_points::the_reachable_set_of_a_twin_is_typed ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 65 filtered out; finished in 1.50s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run values` - exit 0

```
test values::every_value_method_row_types_with_its_signature ... ok
test values::diagnostics_come_in_source_order_one_per_expression ... ok
test values::a_call_takes_its_declared_result ... ok
test values::literals_are_f64_or_bool ... ok
test values::the_std_pnjlim_checks_clean ... ok
test values::comparing_an_enum_without_partial_ord_is_e0180 ... ok
test values::operators_type_as_rust_types_them ... ok
test values::include_str_in_a_const_is_a_str ... ok
test values::a_named_emitting_fn_where_emit_is_not_allowed_is_e0122 ... ok
test values::include_str_outside_a_const_is_e0610 ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 57 filtered out; finished in 1.74s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run modules` - exit 0

```
test modules::a_named_connection_that_is_no_trailing_option_input_is_e0140 ... ok
test modules::integer_enum_and_option_params_type_check ... ok
test modules::a_trailing_option_value_input_passed_by_name_binds_it ... ok
test modules::a_placement_checks_nodes_count_and_params ... ok
test modules::a_where_on_a_module_or_fn_is_bool ... ok
test modules::an_expression_on_a_carrier_port_that_is_not_in_is_e0315 ... ok
test modules::an_environment_function_in_a_const_context_is_e0323 ... ok
test modules::params_are_f64_or_bool ... ok
test modules::ports_and_signals_are_nodes_and_gnd_fits_any ... ok
test modules::a_core_primitive_is_checked_where_it_is_written ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 51 filtered out; finished in 0.76s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run analog` - exit 0

```
test analog::a_contribution_that_is_not_f64_is_e0417 ... ok
test analog::a_contribution_target_that_is_no_probe_is_e0410 ... ok
test analog::potential_probes_are_f64 ... ok
test analog::a_core_primitive_in_a_fn_is_e0450 ... ok
test analog::limexp_checks_with_its_closure_bindings ... ok
test analog::the_std_vt_checks_clean ... ok
test analog::limit_checks_its_input_function_and_seed ... ok
test analog::bound_step_out_of_analog_is_refused_by_its_class_e0450 ... ok
test analog::ddt_ac_stim_and_environment_are_f64 ... ok
test analog::frequency_analysis_kinds_and_bound_step_type ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 60 filtered out; finished in 1.03s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/types_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/05d0cfe41110113e/out/types_analog-05d0cfe41110113e)
```

`Run subset` - exit 0

```
running 4 tests
test subset::unreached_items_are_not_reported ... ok
test subset::std_types_outside_the_subset_are_p0001 ... ok
test subset::a_construct_outside_the_subset_is_p0001 ... ok
test subset::p0001_names_the_construct ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 68 filtered out; finished in 0.24s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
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
