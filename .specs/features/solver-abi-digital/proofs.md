# solver-abi-digital proofs

**HEAD**: a8e9bdbb7
**Tree**: dirty - crates/piperine-repository-guards/allowances/proof_ledger.tsv
**Shell**: /bin/sh
**Result**: 47 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run digital / test a_delay_is_due_at_the_nearest_tick ... ok` | pass |
| C2 | `run digital / test a_time_outside_the_tick_range_is_e0502 ... ok` | pass |
| C3 | `run digital / test a_nan_delay_is_e0435 ... ok` | pass |
| C4 | `run digital / test an_infinite_delay_never_comes_due ... ok` | pass |
| C5 | `run digital / test a_net_starts_as_zero_bytes ... ok` | pass |
| C6 | `run digital / test a_change_keeps_the_previous_bytes ... ok` | pass |
| C7 | `run digital / test changed_reads_one_for_exactly_one_microstep ... ok` | pass |
| C8 | `run digital / test two_writers_of_one_net_are_refused_naming_both ... ok` | pass |
| C9 | `run digital / test unequal_layouts_on_one_net_are_refused ... ok` | pass |
| C10 | `run digital / test a_cycle_through_no_relax_net_is_refused_naming_its_functions ... ok` | pass |
| C11 | `run digital / test a_function_runs_when_a_read_net_changed ... ok` | pass |
| C12 | `run digital / test a_function_with_unchanged_inputs_is_not_called ... ok` | pass |
| C13 | `run digital / test commits_apply_in_made_statement_call_order ... ok` | pass |
| C14 | `run digital / test transport_removes_later_commits_of_the_same_statement_only ... ok` | pass |
| C15 | `run digital / test replace_removes_every_pending_commit_of_the_statement ... ok` | pass |
| C16 | `run digital / test a_relax_group_settles_within_its_bound ... ok` | pass |
| C17 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C18 | `run digital / test later_is_dropped_when_its_bound_is_under_one_tick ... ok` | pass |
| C19 | `run digital / test a_reaction_runs_once_when_its_event_fired ... ok` | pass |
| C20 | `run digital / test reactions_of_one_microstep_read_one_snapshot ... ok` | pass |
| C21 | `run digital / test a_zero_delay_commit_applies_at_the_next_microstep ... ok` | pass |
| C22 | `run digital / test a_commit_outside_its_statement_range_is_a_fault ... ok` | pass |
| C23 | `run digital / test the_traced_instant_of_section_15_1 ... ok` | pass |
| C24 | `run digital / test an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok` | pass |
| C25 | `run digital / test a_function_fault_carries_code_tick_and_instance ... ok` | pass |
| C26 | `run digital / test finish_marks_the_instant_final ... ok` | pass |
| C27 | `run digital / test a_quiet_commit_does_not_start_a_microstep ... ok` | pass |
| C28 | `run engine / test instant::start_commits_initializers_and_fires_start ... ok` | pass |
| C29 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C30 | `run digital / test restore_returns_store_queue_and_observations_byte_for_byte ... ok` | pass |
| C31 | `run digital / test two_runs_give_identical_observations ... ok` | pass |
| C32 | `run digital / test advance_stops_before_the_first_time_point_and_leaves_it_untouched ... ok` | pass |
| C33 | `run digital / test an_instant_reports_boundary_fired_and_final ... ok` | pass |
| C34 | `run digital / test each_clause_of_the_time_point_test_stops_advance ... ok` | pass |
| C35 | `run digital / test horizon_is_before_the_earliest_pending_commit_and_the_limit ... ok` | pass |
| C36 | `run digital / test a_commit_due_after_the_target_stays_pending ... ok` | pass |
| C37 | `run digital / test every_change_commit_and_record_is_observed_in_order ... ok` | pass |
| C38 | `run digital / test observations_after_a_checkpoint_are_gone_after_restore ... ok` | pass |
| C39 | `run digital / test a_host_write_is_a_commit_at_microstep_zero ... ok` | pass |
| C40 | `run digital / test a_structural_param_write_during_a_run_is_refused ... ok` | pass |
| C41 | `run digital / test a_false_check_refuses_the_write_and_changes_nothing ... ok` | pass |
| C42 | `run digital / test reshape_on_the_shadow_names_the_instance_and_changes_nothing ... ok` | pass |
| C44 | `run digital / test abi_modules_name_no_analog_or_owner_item ... ok` | pass |
| C45 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C46 | `run digital / test horizon_counts_the_commits_other_reactions_make_in_the_same_microstep ... ok` | pass |
| Build | `cargo build -p piperine-digital-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run digital` - exit 0

```
test array_nets::a_sparse_array_stores_only_written_elements_and_rewinds ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/a509ef8afa57066e/out/piperine_digital_solver-a509ef8afa57066e)
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/66fca9e1178759e0/out/boundary-66fca9e1178759e0)
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
     Running tests/plan/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/92c39f3cce80eb19/out/plan-92c39f3cce80eb19)
   Doc-tests piperine_digital_solver
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.22s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run engine` - exit 0

```
test relax::a_drive_pin_ends_with_a_plain_driving_byte ... ok
test round1::a_host_write_outside_its_net_fails_loud_and_changes_nothing ... ok
test relax::an_unsettled_loop_is_e0511_naming_its_drives ... ok
test round1::a_settled_relax_group_leaves_nothing_due_after_its_instant ... ok
test relax::an_absent_drive_is_left_out_and_a_present_one_is_passed_whatever_its_value ... ok
test round1::replace_with_an_infinite_delay_removes_the_pending_commits ... ok
test round1::horizon_counts_the_commits_other_reactions_make_in_the_same_microstep ... ok
test checkpoint::a_rewind_equals_the_checkpoint_taken_at_the_mark ... ok
test advance::a_free_running_clock_does_not_stop_advance ... ok
test instant::an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok

test result: ok. 118 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```
