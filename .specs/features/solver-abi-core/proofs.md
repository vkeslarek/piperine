# solver-abi-core proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 54 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run abi / test struct_layouts_match_the_abi ... ok` | pass |
| C2 | `run abi / test list_reads_by_the_producers_stride ... ok` | pass |
| C3 | `run abi / test crate_declares_no_dependency ... ok` | pass |
| C4 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C5 | `run abi / test layout_equality_ignores_names ... ok` | pass |
| C6 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C7 | `run abi / test resistor_shape_reads_back_through_raw_pointers ... ok` | pass |
| C8 | `run abi / test every_shape_local_rule_is_enforced ... ok` | pass |
| C9 | `run abi / test module_pointers_call_the_device ... ok` | pass |
| C10 | `run abi / test destroy_drops_the_device_and_releases_the_shape ... ok` | pass |
| C11 | `run abi / test a_panic_is_a_fault_with_its_message ... ok` | pass |
| C12 | `run abi / test a_fault_carries_its_code_and_a_cut_message ... ok` | pass |
| C13 | `run abi / test typed_access_that_does_not_fit_is_none ... ok` | pass |
| C14 | `run abi / test commit_reaches_the_host_once ... ok` | pass |
| C15 | `run abi / test finish_is_a_status ... ok` | pass |
| C16 | `run abi / test handle_builds_the_frames_and_returns_results ... ok` | pass |
| C17 | `run abi / test exact_partials_verify ... ok` | pass |
| C18 | `run abi / test a_wrong_partial_is_reported_with_its_index ... ok` | pass |
| C19 | `run abi / test a_point_where_the_limit_is_active_is_skipped ... ok` | pass |
| C20 | `run abi / test worked_examples_produce_their_stated_values ... ok` | pass |
| C21 | `run abi / test worked_examples_pass_validation ... ok` | pass |
| C22 | `run guards / test sub_solvers_depend_on_the_abi_crate_only ... ok` | pass |
| C23 | `run guards / test abi_crate_is_a_leaf ... ok` | pass |
| C24 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C25 | `run owner / test the_protocol_module_names_no_sub_solver_item ... ok` | pass |
| C26 | `run owner / test no_landing_means_one_attempt_to_the_proposed_time ... ok` | pass |
| C27 | `run owner / test a_landing_is_solved_on_the_left_value_then_its_instant_runs ... ok` | pass |
| C28 | `run owner / test a_rejected_attempt_restores_both_sides_and_replays ... ok` | pass |
| C29 | `run owner / test acceptance_fires_crossings_runs_the_instant_and_asks_for_restart ... ok` | pass |
| C30 | `run owner / test a_host_param_write_asks_for_the_small_restart ... ok` | pass |
| C31 | `run owner / test an_irreversible_landing_runs_once_after_acceptance_and_does_not_settle ... ok` | pass |
| C32 | `run owner / test finish_ends_after_its_instant_and_is_dropped_on_an_earlier_landing ... ok` | pass |
| C33 | `run owner / test no_unknowns_means_no_attempt ... ok` | pass |
| C34 | `run owner / test the_operating_point_follows_the_call_sequence ... ok` | pass |
| C35 | `run owner / test rounds_beyond_the_bound_are_e0506_naming_the_nets ... ok` | pass |
| C36 | `run owner / test observations_reach_the_sink_after_acceptance_in_instant_order ... ok` | pass |
| C37 | `run owner / test an_undone_instant_delivers_nothing ... ok` | pass |
| C38 | `run owner / test a_host_waiter_runs_once_and_its_writes_are_due_next_microstep ... ok` | pass |
| C39 | `run owner / test a_write_is_committed_only_after_the_shadow_accepts ... ok` | pass |
| C40 | `run abi / test a_non_finite_partial_is_a_mismatch ... ok` | pass |
| C41 | `run abi / test a_list_whose_stride_is_below_its_element_is_refused ... ok` | pass |
| C42 | `run abi / test raw_views_have_no_public_pointer_field ... ok` | pass |
| C43 | `run abi / test no_unsafe_outside_raw_thunk_and_caller ... ok` | pass |
| C44 | `run owner / test a_landing_is_solved_on_the_left_value_then_its_instant_runs ... ok` | pass |
| C45 | `run owner / test an_off_grid_step_lands_on_the_tick_grid ... ok` | pass |
| C46 | `run owner / test finish_at_the_operating_point_ends_the_run ... ok` | pass |
| C47 | `run owner / test consecutive_rejections_beyond_the_cap_fail_loud ... ok` | pass |
| C48 | `run owner / test irreversible_reactions_are_bounded_by_the_current_instant ... ok` | pass |
| C49 | `run owner / test traces_reach_the_sink_in_time_order ... ok` | pass |
| C50 | `run abi / test an_unreadable_value_list_is_a_fault ... ok` | pass |
| C51 | `run owner / test a_crossing_within_half_a_tick_of_the_target_does_not_loop ... ok` | pass |
| C52 | `run abi / from_slice (line - compile fail ... ok` | pass |
| Build | `cargo build -p piperine-abi --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run abi` - exit 0

```
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 2 tests
test crates/piperine-abi/src/raw/views.rs - raw::views::List<'a,T>::from_slice (line 248) - compile fail ... ok
test crates/piperine-abi/src/shape.rs - shape::ShapeBuffer::shape (line 397) - compile fail ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

   Compiling piperine-abi v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-abi)
    Finished `test` profile [unoptimized] target(s) in 3.65s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/00ea9101e19fc00f/out/piperine_abi-00ea9101e19fc00f)
     Running tests/contract/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
     Running tests/thunks/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/d3f533be0428f3f8/out/thunks-d3f533be0428f3f8)
   Doc-tests piperine_abi
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.30s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run guards` - exit 0

```
test workspace_shape::solver_manifest_has_no_in_tree_development_dependency ... ok
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test workspace_shape::examples_hold_only_package_sources ... ok
test workspace_shape::instructions_list_the_kept_crates ... ok
test dependency_graph::the_dependency_graph_is_the_documented_one ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok
test crate_boundaries::analog_sources_name_no_digital_type ... ok
test crate_boundaries::digital_sources_name_no_analog_type ... ok
test inventory_types::no_type_of_the_inventory_is_defined_in_two_crates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.58s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/boundaries/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`Run owner` - exit 0

```
test crates/piperine-solver/src/prelude.rs - prelude (line 7) ... ignored

test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.13s; merged doctests compilation took 0.13s
    Finished `test` profile [unoptimized] target(s) in 0.14s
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
