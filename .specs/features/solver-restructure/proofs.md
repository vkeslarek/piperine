# solver-restructure proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 36 pass, 10 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run boundaries / test workspace_shape::solver_manifest_has_no_in_tree_development_dependency ... ok` | pass |
| C2 | `cargo test -p piperine-solver` | pass |
| C3 | `cargo test -p piperine-solver --test analyses --test transient 2>&1 / grep -cE '^test (divider_sensitivities_m` | **fail** |
| C4 | `run solver / test divider_reads_the_analytic_ratio ... ok` | pass |
| C5 | `run solver / test rc_step_reads_one_minus_exp ... ok` | pass |
| C6 | `run solver / test diode_satisfies_its_own_equation ... ok` | pass |
| C7 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C8 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C9 | `cargo metadata --no-deps --format-version 1 > /dev/null` | pass |
| C10 | `run boundaries / test workspace_shape::root_tests_hold_no_end_to_end_target ... ok` | pass |
| C11 | `run boundaries / test workspace_shape::examples_hold_only_package_sources ... ok` | pass |
| C12 | `run boundaries / test workspace_shape::default_members_are_the_green_crates ... ok` | pass |
| C13 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C14 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C15 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C16 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C17 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C18 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C19 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C20 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C21 | `run boundaries / test crate_boundaries::the_three_solver_crates_exist ... ok` | pass |
| C22 | `run solver / test sub_solvers_depend_on_no_workspace_crate ... ok` | **no test ran** |
| C23 | `run solver / test owner_depends_on_both_sub_solvers_only ... ok` | **no test ran** |
| C24 | `run boundaries / test crate_boundaries::analog_sources_name_no_digital_type ... ok` | pass |
| C25 | `run boundaries / test crate_boundaries::digital_sources_name_no_analog_type ... ok` | pass |
| C26 | `run boundaries / test crate_boundaries::each_sub_solver_holds_its_modules ... ok` | pass |
| C27 | `run analog / test singular_system_fails_loud_through_the_existing_error_family ... ok` | pass |
| C28 | `run digital / test external_model_emits_through_the_sink ... ok` | **no test ran** |
| C29 | `run solver / test same_time_events_order_by_seq ... ok` | **no test ran** |
| C30 | `git diff --quiet e129b869 -- crates/piperine-solver/tests/abi_surface.rs crates/piperine-solver/tests/prelude_` | **fail** |
| C31 | `git diff --quiet e129b869 -- crates/piperine-solver/tests/parity_baseline.rs && cargo test -p piperine-solver ` | **fail** |
| C32 | `now=$(mktemp); cargo test -p piperine-solver -p piperine-analog-solver -p piperine-digital-solver 2>&1 / grep ` | **fail** |
| C33 | `! cargo build -p piperine-language -p piperine-solver -p piperine-analog-solver -p piperine-digital-solver --a` | pass |
| C34 | `run boundaries / test workspace_shape::instructions_list_the_kept_crates ... ok` | pass |
| C35 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C36 | `run boundaries / test workspace_shape::state_records_the_solver_structure_decision ... ok` | pass |
| C37 | `! git diff --diff-filter=M e129b869 -- crates/piperine-solver/tests ':(exclude)crates/piperine-solver/tests/se` | **fail** |
| C38 | `a=$(mktemp); git grep -h -A2 -e '#\[test\]' e129b869 -- crates/piperine-solver / grep -oE 'fn [A-Za-z_0-9]+' /` | pass |
| C39 | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| C40 | `a=$(mktemp); b=$(mktemp); git show e129b869:tests/suite_hygiene.rs / grep -A1 '^#\[test\]' / grep -oE '^fn [a-` | **fail** |
| C41 | `! grep -nE 'crates/piperine-(codegen/ir/python/plugin/plugin-macros)/' crates/piperine-language/tests/suite_hy` | pass |
| C42 | `run hygiene / test the_walk_covers_the_three_solver_crates ... ok` | pass |
| C43 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C44 | `run hygiene / test the_detectors_recognise_what_they_forbid ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-solver 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run boundaries` - exit 0

```
test workspace_shape::instructions_list_the_kept_crates ... ok
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test workspace_shape::examples_hold_only_package_sources ... ok
test workspace_shape::solver_manifest_has_no_in_tree_development_dependency ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test dependency_graph::the_dependency_graph_is_the_documented_one ... ok
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok
test crate_boundaries::digital_sources_name_no_analog_type ... ok
test crate_boundaries::analog_sources_name_no_digital_type ... ok
test inventory_types::no_type_of_the_inventory_is_defined_in_two_crates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.96s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/boundaries/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`Run solver` - exit 0

```
test crates/piperine-solver/src/prelude.rs - prelude (line 7) ... ignored

test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.09s; merged doctests compilation took 0.09s
    Finished `test` profile [unoptimized] target(s) in 0.04s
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

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.29s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run analog` - exit 0

```
test noise_numerics::the_power_law_integral_tracks_a_two_pole_sum_against_a_fine_trapezoid ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/e1d6486236bf838f/out/piperine_analog_solver-e1d6486236bf838f)
     Running tests/assembly/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/231e2a4c72d92ef4/out/assembly-231e2a4c72d92ef4)
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/3c711cd354e91113/out/boundary-3c711cd354e91113)
     Running tests/numerics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/a0aadc5853ea4d94/out/numerics-a0aadc5853ea4d94)
   Doc-tests piperine_analog_solver
```

`Run digital` - exit 0

```
test dag::the_order_is_stable_across_runs ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/a509ef8afa57066e/out/piperine_digital_solver-a509ef8afa57066e)
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/66fca9e1178759e0/out/boundary-66fca9e1178759e0)
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
     Running tests/plan/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/92c39f3cce80eb19/out/plan-92c39f3cce80eb19)
   Doc-tests piperine_digital_solver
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

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.22s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`cargo test -p piperine-solver` - exit 0

```
test crates/piperine-solver/src/prelude.rs - prelude (line 7) ... ignored

test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.09s; merged doctests compilation took 0.09s
    Finished `test` profile [unoptimized] target(s) in 0.04s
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

`cargo test -p piperine-solver --test analyses --test transient 2>&1 / grep -cE '^test (divider_sensitivities_m` - exit 1

```
(no output)
```

`cargo metadata --no-deps --format-version 1 > /dev/null` - exit 0

```
(no output)
```

`git diff --quiet e129b869 -- crates/piperine-solver/tests/abi_surface.rs crates/piperine-solver/tests/prelude_` - exit 1

```
(no output)
```

`git diff --quiet e129b869 -- crates/piperine-solver/tests/parity_baseline.rs && cargo test -p piperine-solver ` - exit 1

```
(no output)
```

`now=$(mktemp); cargo test -p piperine-solver -p piperine-analog-solver -p piperine-digital-solver 2>&1 / grep ` - exit 1

```
test_topology_linear_chain
test_topology_ring_has_back_edge
test_topology_single_device
test_zero_delay_chain_propagates_in_one_pass
the_fallback_does_not_re_solve_the_operating_point
the_mechanism_adds_no_new_eventkind_variant
tran_hook_ordering_matches_chart
trbdf2_bdf2_phase_coeffs_hand_computed
trbdf2_bdf2_phase_coeffs_match_nonuniform_formula
trbdf2_stage_coeffs_degrade_to_backward_euler_on_restart
trbdf2_stage_coeffs_pass_through_with_history
trbdf2_trapezoidal_phase_coeffs_match_formula
two_distinct_drivers_contend_per_table_7_3
undriven_net_resolves_to_x_highz
unified_queue_reads_earliest_across_all_sources
```

`! cargo build -p piperine-language -p piperine-solver -p piperine-analog-solver -p piperine-digital-solver --a` - exit 0

```
(no output)
```

`! git diff --diff-filter=M e129b869 -- crates/piperine-solver/tests ':(exclude)crates/piperine-solver/tests/se` - exit 1

```
+    assert!((vd - 0.629_146_859_019_214_7).abs() < 1e-12, "vd = {vd}");
+    assert!((v_last - (-0.450_486_166_452_110_26)).abs() < 1e-9, "v_last = {v_last}");
+    assert_eq!(res.len(), 259, "step count = {}", res.len());
+    assert_eq!(bound.digital.read(bound.names.nets["net:ctrl"]), HIGH, "ctrl latched");
+    assert_eq!(nets(0), HIGH, "net0");
+    assert_eq!(nets(1), LOW, "net1");
+    assert_eq!(nets(2), HIGH, "net2");
+    assert_eq!(nets(3), LOW, "net3");
```

`a=$(mktemp); git grep -h -A2 -e '#\[test\]' e129b869 -- crates/piperine-solver / grep -oE 'fn [A-Za-z_0-9]+' /` - exit 0

```
(no output)
```

`cargo test -p piperine-repository-guards --test suite suite_hygiene::` - exit 0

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

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.22s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`a=$(mktemp); b=$(mktemp); git show e129b869:tests/suite_hygiene.rs / grep -A1 '^#\[test\]' / grep -oE '^fn [a-` - exit 1

```
grep: crates/piperine-language/tests/suite_hygiene.rs: Arquivo ou diretório inexistente
```

`! grep -nE 'crates/piperine-(codegen/ir/python/plugin/plugin-macros)/' crates/piperine-language/tests/suite_hy` - exit 0

```
grep: crates/piperine-language/tests/suite_hygiene.rs: Arquivo ou diretório inexistente
```
