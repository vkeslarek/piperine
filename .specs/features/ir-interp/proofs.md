# ir-interp proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 51 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run circuit / test one_module_per_body_with_behaviour_or_a_held_node ... ok` | pass |
| C2 | `run circuit / test a_circuit_binds_instances_nodes_and_params ... ok` | pass |
| C3 | `run circuit / test an_ir_that_fails_check_is_rejected ... ok` | pass |
| C4 | `run circuit / test the_crate_spawns_nothing_and_reads_no_file ... ok` | pass |
| C5 | `run shape / test shape::a_held_node_gives_has_initial_value ... ok` | pass |
| C6 | `run factory / test module_with_carries_the_factory ... ok` | pass |
| C7 | `run factory / test create_goes_through_the_factory_and_validates ... ok` | pass |
| C8 | `run factory / test eval_and_react_run_the_created_instance ... ok` | pass |
| C9 | `cargo test -p piperine-abi && cargo test -p piperine-solver` | pass |
| C10 | `run shape / test pins_come_in_the_declared_order ... ok` | pass |
| C11 | `run shape / test a_flow_branch_declares_flow_and_ddt_terms ... ok` | pass |
| C12 | `run shape / test a_potential_branch_declares_its_pin_and_two_terms ... ok` | pass |
| C13 | `run shape / test shape::sites_declare_limit_and_stimulus_inputs ... ok` | pass |
| C14 | `run shape / test one_function_per_site_and_one_for_terms ... ok` | pass |
| C15 | `run shape / test reads_and_partials_are_the_dependency_sets ... ok` | pass |
| C16 | `run shape / test every_entry_carries_its_origin ... ok` | pass |
| C17 | `run shape / test shape::every_core_shape_validates ... ok` | pass |
| C18 | `run lib / test walk::tests::f64_arithmetic_and_methods_match_rust ... ok` | pass |
| C19 | `run lib / test walk::tests::division_by_zero_is_ieee ... ok` | pass |
| C20 | `run lib / test walk::tests::short_circuit_and_if_evaluate_one_side ... ok` | pass |
| C21 | `run lib / test walk::tests::calls_bind_parameters_and_closures_see_locals ... ok` | pass |
| C22 | `run terms / test evaluating_twice_writes_the_same_bytes ... ok` | pass |
| C23 | `run terms / test the_terms_function_sums_addends_with_signs ... ok` | pass |
| C24 | `run terms / test seeded_partials_are_the_dual_derivatives ... ok` | pass |
| C25 | `run terms / test environment_reads_come_from_pin_and_ambients ... ok` | pass |
| C26 | `run partials / test partials::every_core_function_passes_verify_partials ... ok` | pass |
| C27 | `run lib / test dual::tests::abs_has_the_derivative_of_sign ... ok` | pass |
| C28 | `run terms / test an_affine_term_is_constant_plus_folded_products ... ok` | pass |
| C29 | `run terms / test the_resistor_matches_the_hand_written_products_bit_for_bit ... ok` | pass |
| C30 | `run limit / test a_limit_writes_proposed_and_limited ... ok` | pass |
| C31 | `run limit / test old_is_seed_or_last_by_age_and_static ... ok` | pass |
| C32 | `run limit / test the_seed_is_kept_when_the_limited_value_falls_below ... ok` | pass |
| C33 | `run terms / test the_terms_function_reads_the_limit_value_untouched ... ok` | pass |
| C34 | `run shape / test no_function_writes_a_limit_and_a_term ... ok` | pass |
| C35 | `run stim / test stimulus::a_stimulus_writes_its_phasor ... ok` | pass |
| C36 | `run terms / test terms::the_terms_function_reads_the_stimulus_value ... ok` | pass |
| C37 | `run shape / test a_value_of_the_wrong_layout_faults_naming_the_param ... ok` | pass |
| C38 | `run lib / test walk::tests::an_unexecuted_form_faults_with_its_origin ... ok` | pass |
| C39 | `run shape / test a_where_declares_a_check_pin_and_function ... ok` | pass |
| C40 | `run circuit / test a_set_that_breaks_a_where_is_refused ... ok` | pass |
| C41 | `run shape / test a_block_without_contributions_gives_no_term ... ok` | pass |
| C42 | `run shape / test a_held_node_without_analog_is_ports_only ... ok` | pass |
| C43 | `run circuit / test an_unset_param_keeps_its_default ... ok` | pass |
| C44 | `run terms / test a_non_finite_value_is_written_as_is ... ok` | pass |
| C45 | `run terms / test an_undeclared_read_never_steers_the_walk ... ok` | pass |
| C46 | `run lib / test walk::tests::an_unread_value_steers_nothing ... ok` | pass |
| C47 | `run circuit / test a_held_node_starts_the_transient ... ok` | pass |
| C48 | `run terms / test an_affine_constant_leaves_at_most_one_ulp_on_the_right_side ... ok` | pass |
| Build | `cargo build -p piperine-abi --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `test ! -d crates/piperine-interpreter // cargo build -p piperine-interpreter --all-targets 2>&1 / tee /dev/std` | pass |

## Output

`Run circuit` - exit 0

```
test circuit::an_ir_that_fails_check_is_rejected ... ok
test circuit::one_module_per_body_with_behaviour_or_a_held_node ... ok
test circuit::a_checked_ir_is_accepted ... ok
test circuit::the_divider_reads_seven_and_a_half_volts ... ok
test circuit::an_rc_low_pass_is_at_minus_three_db_at_its_corner ... ok
test circuit::a_diode_converges_to_the_shockley_point ... ok
test circuit::a_circuit_binds_instances_nodes_and_params ... ok
test circuit::a_set_that_breaks_a_where_is_refused ... ok
test circuit::an_unset_param_keeps_its_default ... ok
test circuit::a_held_node_starts_the_transient ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 45 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run shape` - exit 0

```
test shape::a_value_of_the_wrong_layout_faults_naming_the_param ... ok
test shape::one_function_per_site_and_one_for_terms ... ok
test shape::every_entry_carries_its_origin ... ok
test shape::no_function_writes_a_limit_and_a_term ... ok
test shape::every_core_shape_validates ... ok
test shape::reads_and_partials_are_the_dependency_sets ... ok
test shape::pins_come_in_the_declared_order ... ok
test shape::a_flow_branch_declares_flow_and_ddt_terms ... ok
test shape::a_where_declares_a_check_pin_and_function ... ok
test shape::sites_declare_limit_and_stimulus_inputs ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 43 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run factory` - exit 0

```
running 3 tests
test factory::module_with_carries_the_factory ... ok
test factory::create_goes_through_the_factory_and_validates ... ok
test factory::eval_and_react_run_the_created_instance ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/thunks/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/d3f533be0428f3f8/out/thunks-d3f533be0428f3f8)
```

`Run lib` - exit 0

```
test dual::tests::mul_follows_the_product_rule ... ok
test dual::tests::constants_allocate_no_tangent ... ok
test dual::tests::neg_flips_value_and_tangent ... ok
test dual::tests::the_chain_rule_composes ... ok
test walk::tests::an_unexecuted_form_faults_with_its_origin ... ok
test walk::tests::an_unread_value_steers_nothing ... ok
test walk::tests::short_circuit_and_if_evaluate_one_side ... ok
test walk::tests::f64_arithmetic_and_methods_match_rust ... ok
test walk::tests::calls_bind_parameters_and_closures_see_locals ... ok
test walk::tests::division_by_zero_is_ieee ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/25b32a224e644a6d/out/piperine_interpreter-25b32a224e644a6d)
```

`Run terms` - exit 0

```
test terms::the_terms_function_reads_the_stimulus_value ... ok
test terms::evaluating_twice_writes_the_same_bytes ... ok
test terms::environment_reads_come_from_pin_and_ambients ... ok
test terms::the_terms_function_sums_addends_with_signs ... ok
test terms::the_terms_function_reads_the_limit_value_untouched ... ok
test terms::a_non_finite_value_is_written_as_is ... ok
test terms::seeded_partials_are_the_dual_derivatives ... ok
test terms::an_affine_term_is_constant_plus_folded_products ... ok
test terms::the_resistor_matches_the_hand_written_products_bit_for_bit ... ok
test terms::an_affine_constant_leaves_at_most_one_ulp_on_the_right_side ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.05s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run partials` - exit 0

```
running 1 test
test partials::every_core_function_passes_verify_partials ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 56 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run limit` - exit 0

```
running 3 tests
test limit::old_is_seed_or_last_by_age_and_static ... ok
test limit::the_seed_is_kept_when_the_limited_value_falls_below ... ok
test limit::a_limit_writes_proposed_and_limited ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run stim` - exit 0

```
running 1 test
test stimulus::a_stimulus_writes_its_phasor ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 56 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`cargo test -p piperine-abi && cargo test -p piperine-solver` - exit 0

```
    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/00ea9101e19fc00f/out/piperine_abi-00ea9101e19fc00f)
     Running tests/contract/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
     Running tests/thunks/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/d3f533be0428f3f8/out/thunks-d3f533be0428f3f8)
   Doc-tests piperine_abi
    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/1bf425ea7d876ae6/out/piperine_solver-1bf425ea7d876ae6)
     Running tests/abi_devices/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
     Running tests/analyses/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/47af3454c89e5e47/out/analyses-47af3454c89e5e47)
     Running tests/context_init.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/d683e3b3e9fac8b4/out/context_init-d683e3b3e9fac8b4)
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6b69bbc5a853fd45/out/host-6b69bbc5a853fd45)
     Running tests/parity_baseline.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
   Doc-tests piperine_solver
```
