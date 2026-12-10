# digital-performance proofs

**HEAD**: a8d764f45
**Tree**: clean
**Shell**: /bin/sh
**Result**: 59 pass, 17 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run benchlong / GATE DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes with probe = cycles PAS` | pass |
| C2 | `run benchheap / GATE DP-P1.2 counter64 peak(20000000)-peak(2000000) = 0.0 MiB <= 16 MiB PASS` | pass |
| C3 | `run benchheap / GATE DP-P1.3 flops1000 peak(10000)-peak(1000) = 0.0 MiB <= 16 MiB PASS` | pass |
| C4 | `run solver / test a_digital_only_run_delivers_each_instant_before_the_next ... ok` | pass |
| C5 | `run engine / test a_digital_only_instant_leaves_no_journal_entry ... ok` | pass |
| C6 | `run solver / test a_mixed_run_keeps_its_checkpoint_and_rewind ... ok` | pass |
| C7 | `run api / test the_recorder_holds_one_change_per_column_and_pending_row ... ok` | pass |
| C8 | `run bench / GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 FAIL (3358 ns/flop against 1388 at flops100: 2.4` | **fail** |
| C9 | `run bench / GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS (2513 ns/stage against 1884 at pipeli` | **fail** |
| C10 | `run benchheavy / GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (front end: no first cycle after 7` | **fail** |
| C11 | `run engine / test only_the_reactions_that_read_horizon_are_called_again ... ok` | pass |
| C12 | `run engine / test a_push_visits_only_the_pending_commits_of_its_target ... ok` | pass |
| C13 | `run engine / test a_host_write_finds_its_net_and_layout_without_a_scan ... ok` | pass |
| C14 | `run engine / test an_observation_is_named_only_when_it_is_drained ... ok` | pass |
| C14 | `run engine / test the_order_by_rank_is_the_order_by_name ... ok` | pass |
| C15 | `run engine / test the_commits_due_at_a_microstep_settle_with_one_lookup_each ... ok` | pass |
| C16 | `run engine / test only_the_reactions_that_read_horizon_are_called_again ... ok` | pass |
| C17 | `run bench / PRINT DP-P3.1 counter64 ns/call=271 ns/cycle=1895 baseline_ns/cycle=5822 factor=3.07 (aim: not gat` | **fail** |
| C18 | `run bench / PRINT DP-P3.2 dpwm ns/call=386 (aim: not gated)` | **fail** |
| C19 | `run benchheap / GATE DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS` | pass |
| C19 | `run benchheap / GATE DP-P3.3 dpwm allocations/call = 0.0000 < 0.01 PASS` | pass |
| C20 | `run engine / test the_call_plan_is_built_once_at_bind ... ok` | pass |
| C21 | `run thunks / test an_unshared_handle_takes_no_lock_and_a_shared_one_one_per_instant ... ok` | pass |
| C22 | `run engine / test an_unwatched_net_builds_no_observation ... ok` | pass |
| C23 | `run callpath / test a_function_and_a_reaction_with_one_small_commit_allocate_nothing ... ok` | pass |
| C24 | `run bench / GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 FAIL` | **fail** |
| C25 | `run engine / test the_functions_of_a_microstep_come_from_the_dirty_order ... ok` | pass |
| C26 | `run engine / test the_reactions_of_a_microstep_come_from_the_fired_nets ... ok` | pass |
| C27 | `run engine / test the_changes_of_a_microstep_come_from_the_changed_nets ... ok` | pass |
| C28 | `run engine / test a_mark_and_a_due_test_cost_what_is_dirty ... ok` | pass |
| C29 | `run plan / test the_static_order_of_a_domain_is_stored_in_its_plan ... ok` | pass |
| C30 | `run transpile / test a_fused_pass_reads_the_snapshot_then_applies_every_commit ... ok` | pass |
| C31 | `run fusion / test a_closed_domain_runs_its_passes_in_one_call_and_lands_each_at_its_microstep ... ok` | pass |
| C31 | `run engine / test group_g_of_a_call_at_n_lands_at_n_plus_g ... ok` | pass |
| C32 | `run fusion / test a_fused_domain_at_the_bound_fails_as_the_event_engine ... ok` | pass |
| C33 | `run plan / test every_exclusion_leaves_its_instance_out_with_its_reason ... ok` | pass |
| C33 | `run plan / test a_reaction_that_emits_is_fused ... ok` | pass |
| C34 | `run transpile / test every_compiled_unit_has_the_shape_of_its_plan ... ok` | pass |
| C34 | `run plan / test a_unit_is_one_device_and_a_foreign_device_is_never_fused ... ok` | pass |
| C35 | `run fusion / test every_design_runs_the_same_fused_and_unfused ... ok` | pass |
| C35 | `run buckdpwm / test the_dpwm_runs_the_same_fused_and_unfused ... ok` | pass |
| C36 | `run plan / test with_fusion_off_every_device_is_a_member ... ok` | pass |
| C37 | `run fusion / test a_rejected_step_rewinds_the_fused_state ... ok` | pass |
| C38 | `run engine / test an_unwatched_slice_builds_no_observation ... ok` | pass |
| C39 | `run bench / GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.30 <= 1.5 PASS` | **fail** |
| C39 | `run bench / GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 0.31 <= 1.5 PASS` | **fail** |
| C39 | `run bench / GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.27 <= 1.5 PASS` | **fail** |
| C39 | `run benchheavy / GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 PASS` | **fail** |
| C39 | `run benchheavy / GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 PASS` | **fail** |
| C39 | `run benchheavy / GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 PASS` | **fail** |
| C40 | `run bench / PRINT DP-P5.12 counter64 ratio_to_verilator=68.00 (aim 2..3)` | **fail** |
| C41 | `run fusion / test a_fused_record_keeps_its_stream_site_instant_and_order_once ... ok` | pass |
| C41 | `run engine / test a_record_of_group_g_is_observed_at_n_plus_g_minus_one ... ok` | pass |
| C42 | `run fusion / test the_buck_fuses_its_dpwm_and_its_monitor ... ok` | pass |
| C42 | `run bench / GATE DP-P5.14 pipeline100_require fused 100/100 PASS` | pass |
| C43 | `run plan / test the_mode_of_a_domain_follows_the_rule_and_is_reported ... ok` | pass |
| C44 | `run api / test a_forced_mode_is_the_mode_every_domain_runs ... ok` | pass |
| C45 | `run fusion / test every_design_runs_the_same_in_the_three_modes ... ok` | pass |
| C46 | `run bench / GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS` | **fail** |
| C46 | `run bench / GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS` | pass |
| C46 | `run bench / GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS` | pass |
| C47 | `cargo test --workspace` | pass |
| C47 | `run boundaries / test state_records_the_digital_performance_decision ... ok` | pass |
| C48 | `test -z "$(git diff --name-only digital-performance-base HEAD -- crates/piperine-parity/src/contract.rs crates` | pass |
| C48 | `cargo test -p piperine-parity -- --nocapture` | pass |
| C48 | `cargo test -p piperine-transpile --test golden` | pass |
| C48 | `cargo test -p piperine-cli --test twins` | pass |
| C49 | `run transpile / test the_generated_digital_code_has_no_hidden_known_flag ... ok` | pass |
| C50 | `run bench / test a_report_prints_each_figure_its_gate_and_its_verdict ... ok` | pass |
| C51 | `run bench / test a_failed_gate_exits_non_zero_only_under_the_gate_variable ... ok` | pass |
| C52 | `run benchnoverilator / GATE DP-P5.11 SKIPPED (no verilator)` | **no test ran** |
| C52 | `run bench / test without_verilator_the_trend_lines_are_skipped_and_not_passed ... ok` | pass |
| Run bench | `DIGITAL_BENCH_GATE=1 cargo test --release -p piperine-api --test digital_bench -- --nocapture` | **fail** - exit 101 |
| Run benchheavy | `DIGITAL_BENCH_GATE=1 DIGITAL_BENCH_HEAVY=1 DIGITAL_BENCH=flops100000,pipeline100000,chain100000 cargo test --r` | **fail** - exit 143 |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite` | pass |

## Output

`Run benchlong` - exit 0

```
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100000 not selected)
GATE DP-P5.11 chain1000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain1000 not selected)
GATE DP-P5.11 chain10000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain10000 not selected)
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100000 not selected)
GATE DP-P5.14 dpwm fused Dpwm, Never SKIPPED (dpwm not selected)
GATE DP-P5.14 pipeline100_require fused 100/100 SKIPPED (pipeline100_require not selected)
GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (fsm not selected)
GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (pipeline100 not selected)
GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (flops1000 not selected)
test digital_throughput ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 91.11s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.30s
     Running tests/digital_bench/main.rs (/var/tmp/piperine-target-digperf/release/build/piperine-api/e36e80da0249790f/out/digital_bench-e36e80da0249790f)
```

`Run benchheap` - exit 0

```
PRINT DP-P1.2 counter64 cycles=2000000..20000000 peak_low_bytes=49258 peak_high_bytes=13964 bytes_per_cycle_and_element=0.0
GATE DP-P1.2 counter64 peak(20000000)-peak(2000000) = 0.0 MiB <= 16 MiB PASS
test digital_memory_and_allocations has been running for over 60 seconds
PRINT DP-P1.files counter64 cycles=2000000..20000000 peak_low_bytes=30364 peak_high_bytes=30364 growth_mib=0.0
GATE DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS
PRINT DP-P1.3 flops1000 cycles=1000..10000 peak_low_bytes=479488 peak_high_bytes=479488 bytes_per_cycle_and_element=0.0
GATE DP-P1.3 flops1000 peak(10000)-peak(1000) = 0.0 MiB <= 16 MiB PASS
GATE DP-P3.3 dpwm allocations/call = 0.0000 < 0.01 PASS
test digital_memory_and_allocations ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 108.71s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-api)
    Finished `release` profile [optimized + debuginfo] target(s) in 2m 41s
     Running tests/digital_bench_heap.rs (/var/tmp/piperine-target-digperf/release/build/piperine-api/4a3b9bc112a451c7/out/digital_bench_heap-4a3b9bc112a451c7)
```

`Run solver` - exit 0

```
test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.12s; merged doctests compilation took 0.11s
   Compiling piperine-solver v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-solver)
   Compiling piperine-device-fixtures v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-device-fixtures)
    Finished `test` profile [unoptimized] target(s) in 27.13s
     Running unittests src/lib.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/1bf425ea7d876ae6/out/piperine_solver-1bf425ea7d876ae6)
     Running tests/abi_devices/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
     Running tests/analyses/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/47af3454c89e5e47/out/analyses-47af3454c89e5e47)
     Running tests/context_init.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/d683e3b3e9fac8b4/out/context_init-d683e3b3e9fac8b4)
     Running tests/host/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/6b69bbc5a853fd45/out/host-6b69bbc5a853fd45)
     Running tests/parity_baseline.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
     Running tests/protocol/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
     Running tests/transient/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
   Doc-tests piperine_solver
```

`Run engine` - exit 0

```
test fused::a_unit_table_that_does_not_fit_its_shape_is_refused ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running unittests src/lib.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-digital-solver/a509ef8afa57066e/out/piperine_digital_solver-a509ef8afa57066e)
     Running tests/boundary/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-digital-solver/66fca9e1178759e0/out/boundary-66fca9e1178759e0)
     Running tests/engine/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
     Running tests/plan/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-digital-solver/92c39f3cce80eb19/out/plan-92c39f3cce80eb19)
   Doc-tests piperine_digital_solver
```

`Run api` - exit 0

```

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 3.85s
     Running unittests src/lib.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-api/70504ba1e17960f1/out/piperine_api-70504ba1e17960f1)
     Running tests/analyses/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-api/32ac21a814f871cd/out/analyses-32ac21a814f871cd)
     Running tests/host/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-api/f2e8c353f6cafc30/out/host-f2e8c353f6cafc30)
     Running tests/memory/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-api/379e838520bc8109/out/memory-379e838520bc8109)
     Running tests/params/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-api/16afcd1c7955be25/out/params-16afcd1c7955be25)
     Running tests/records/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
     Running tests/session/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
   Doc-tests piperine_api
```

`Run bench` - exit 101

```

failures:

failures:
    digital_throughput

test result: FAILED. 16 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1796.23s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.40s
     Running tests/digital_bench/main.rs (/var/tmp/piperine-target-digperf/release/build/piperine-api/e36e80da0249790f/out/digital_bench-e36e80da0249790f)

thread 'digital_throughput' (940307) panicked at crates/piperine-api/tests/digital_bench/main.rs:92:5:
a gate failed under DIGITAL_BENCH_GATE=1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p piperine-api --test digital_bench`
```

`Run benchheavy` - exit 143

```
test verilator::tests::the_slope_of_a_linear_series_is_one ... ok
test report::tests::the_fused_gate_counts_the_fused_members_of_the_case_and_a_report_lists_them ... ok
test measure::tests::the_costs_are_the_wall_shared_over_cycles_calls_and_elements ... ok
test report::tests::a_case_over_budget_is_skipped_and_not_passed ... ok
test report::tests::a_printed_figure_never_reaches_the_exit_code ... ok
test measure::tests::a_case_over_budget_is_refused_with_its_estimate ... ok
test verilator::tests::without_verilator_the_trend_lines_are_skipped_and_not_passed ... ok
test report::tests::the_mode_gate_holds_the_chosen_mode_to_the_faster_forced_one ... ok
test report::tests::a_report_prints_the_setup_and_the_teardown_of_a_case_beside_its_cost_per_cycle ... ok
test verilator::tests::a_ratio_past_one_and_a_half_times_the_ratio_at_100_fails ... ok
test every_case_names_its_probe_and_its_calls_per_cycle ... ok
test digital_throughput has been running for over 60 seconds
    Finished `release` profile [optimized + debuginfo] target(s) in 0.48s
     Running tests/digital_bench/main.rs (/var/tmp/piperine-target-digperf/release/build/piperine-api/e36e80da0249790f/out/digital_bench-e36e80da0249790f)
Terminated
```

`Run thunks` - exit 0

```
test thunks::library_fills_its_header ... ok
test thunks::an_event_statement_commits_zero_bytes ... ok
test thunks::finish_is_a_status ... ok
test thunks::destroy_drops_the_device_and_releases_the_shape ... ok
test verify::a_non_finite_partial_is_a_mismatch ... ok
test thunks::module_pointers_call_the_device ... ok
test verify::a_point_where_the_limit_is_active_is_skipped ... ok
test verify::a_wrong_partial_is_reported_with_its_index ... ok
test verify::exact_partials_verify ... ok

test result: ok. 48 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-abi v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-abi)
    Finished `test` profile [unoptimized] target(s) in 3.27s
     Running tests/thunks/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-abi/d3f533be0428f3f8/out/thunks-d3f533be0428f3f8)
```

`Run callpath` - exit 0

```
running 1 test
test a_function_and_a_reaction_with_one_small_commit_allocate_nothing ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-transpile v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-transpile)
    Finished `test` profile [unoptimized] target(s) in 0.68s
     Running tests/call_path.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/b5e3357b6d641a7e/out/call_path-b5e3357b6d641a7e)
```

`Run plan` - exit 0

```

test result: ok. 61 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-plan v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-plan)
   Compiling piperine-interpreter v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-interpreter)
    Finished `test` profile [unoptimized] target(s) in 3.60s
     Running unittests src/lib.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-plan/5c162493d18a496f/out/piperine_plan-5c162493d18a496f)
     Running tests/circuit/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-plan/ec5511b64942c737/out/circuit-ec5511b64942c737)
     Running tests/shape/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-plan/04359f63f2b39026/out/shape-04359f63f2b39026)
   Doc-tests piperine_plan
```

`Run transpile` - exit 0

```
     Running unittests src/lib.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/42b8b2f3ef37e4b2/out/piperine_transpile-42b8b2f3ef37e4b2)
     Running tests/analog/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/17e52374dff7740f/out/analog-17e52374dff7740f)
     Running tests/call_path.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/b5e3357b6d641a7e/out/call_path-b5e3357b6d641a7e)
     Running tests/compile/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/dfaf2caf674683e8/out/compile-dfaf2caf674683e8)

thread '<unnamed>' (1594627) panicked at /var/tmp/piperine-tmp-digperf/.tmpYHpmjo/cache/rust/.staging-cbc6584d0d8767783981b0aca459e054-1593892-446/mutated.rs:69:75:
boom at 200
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (1594627) panicked at /var/tmp/piperine-tmp-digperf/.tmpYHpmjo/cache/rust/.staging-cbc6584d0d8767783981b0aca459e054-1593892-446/mutated.rs:69:75:
boom at 300
     Running tests/digital/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/1154cd455d0eb06d/out/digital-1154cd455d0eb06d)
     Running tests/golden.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/c73900e29df7bb33/out/golden-c73900e29df7bb33)
     Running tests/print/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/c3cddd832e584c86/out/print-c3cddd832e584c86)
   Doc-tests piperine_transpile
```

`Run fusion` - exit 0

```
test report::the_buck_fuses_its_dpwm_and_its_monitor ... ok
test differential::a_derived_clock_runs_the_same_fused_and_unfused ... ok
test modes::every_design_runs_the_same_in_the_three_modes has been running for over 60 seconds
test report::each_exclusion_a_source_can_state_has_a_design_that_is_left_out_for_it has been running for over 60 seconds
test report::every_exclusion_design_runs_the_same_fused_and_unfused has been running for over 60 seconds
test report::each_exclusion_a_source_can_state_has_a_design_that_is_left_out_for_it ... ok
test report::every_exclusion_design_runs_the_same_fused_and_unfused ... ok
test differential::every_design_runs_the_same_fused_and_unfused ... ok
test modes::every_design_runs_the_same_in_the_three_modes ... ok

test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1397.02s

   Compiling piperine-parity v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-parity)
    Finished `test` profile [unoptimized] target(s) in 1.28s
     Running tests/fusion/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-parity/4761a6580cdbf8b8/out/fusion-4761a6580cdbf8b8)
```

`Run buckdpwm` - exit 0

```
running 4 tests
test the_oscillator_toggles_every_half_period ... ok
test the_dpwm_dithers_keeps_dead_time_and_never_overlaps ... ok
test the_dpwm_runs_the_same_fused_and_unfused ... ok
test two_runs_give_the_same_changes ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 13.10s

    Finished `test` profile [unoptimized] target(s) in 0.66s
     Running tests/buck_dpwm.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-parity/dcc045e226aa78c0/out/buck_dpwm-dcc045e226aa78c0)
```

`Run boundaries` - exit 0

```
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test workspace_shape::the_python_binding_library_stays_optional_behind_the_python_feature ... ok
test workspace_shape::instructions_list_the_kept_crates ... ok
test workspace_shape::examples_hold_only_package_sources ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok
test crate_boundaries::analog_sources_name_no_digital_type ... ok
test crate_boundaries::digital_sources_name_no_analog_type ... ok
test crate_boundaries::the_function_kind_is_decided_in_the_abi_crate ... ok
test inventory_types::no_type_of_the_inventory_is_defined_in_two_crates ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.98s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/boundaries/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`Run benchnoverilator` - exit 0

```
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100000 not selected)
GATE DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.12 <= 1.5 PASS
GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.05 <= 1.5 PASS
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100000 not selected)
GATE DP-P5.14 dpwm fused Dpwm, Never SKIPPED (dpwm not selected)
GATE DP-P5.14 pipeline100_require fused 100/100 SKIPPED (pipeline100_require not selected)
GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (fsm not selected)
GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (pipeline100 not selected)
GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (flops1000 not selected)
test digital_throughput ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 566.08s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.67s
     Running tests/digital_bench/main.rs (/var/tmp/piperine-target-digperf/release/build/piperine-api/e36e80da0249790f/out/digital_bench-e36e80da0249790f)
```

`cargo test --workspace` - exit 0

```
   Doc-tests piperine_digital_solver
   Doc-tests piperine_heap_fixtures
   Doc-tests piperine_interpreter
   Doc-tests piperine_ir
   Doc-tests piperine_ir_fixtures
   Doc-tests piperine_language
   Doc-tests piperine_language_fixtures
   Doc-tests piperine_numbers
   Doc-tests piperine_numbers_fixtures
   Doc-tests piperine_parity
   Doc-tests piperine_plan
   Doc-tests piperine_project
   Doc-tests piperine_repository_guards
   Doc-tests piperine_solver
   Doc-tests piperine_transpile
```

`test -z "$(git diff --name-only digital-performance-base HEAD -- crates/piperine-parity/src/contract.rs crates` - exit 0

```
fatal: bad revision 'digital-performance-base'
```

`cargo test -p piperine-parity -- --nocapture` - exit 0

```

thread '<unnamed>' (2390182) panicked at /var/tmp/piperine-target-digperf/tmp/catalogue/cache/rust/.staging-35ff0470d3bf384150ae44d03b6a0965-530382-32/runtime.rs:354:13:
`clamp` with a lower bound 2.0 above the upper bound 1.0, or a NaN bound
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (2390182) panicked at /var/tmp/piperine-target-digperf/tmp/catalogue/cache/rust/.staging-2a880db10ccc341eebd0c1b031f1f869-530382-37/runtime.rs:354:13:
`clamp` with a lower bound NaN above the upper bound 1.0, or a NaN bound
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (2390182) panicked at /var/tmp/piperine-target-digperf/tmp/catalogue/cache/rust/.staging-b8360fb570b0198500dae79be1c15f73-530382-59/runtime.rs:354:13:
`clamp` with a lower bound 0.0 above the upper bound NaN, or a NaN bound
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
     Running tests/source_structure/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
     Running tests/source_values/main.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-parity/ba73699157965daf/out/source_values-ba73699157965daf)
   Doc-tests piperine_parity
```

`cargo test -p piperine-transpile --test golden` - exit 0

```
running 7 tests
test a_keyword_identifier_is_raw_and_the_abi_name_is_not ... ok
test a_body_without_analog_prints_no_terms_function ... ok
test each_function_is_a_generic_fn_and_each_body_a_device_mod ... ok
test every_item_sits_under_its_path_and_origin ... ok
test the_five_core_bodies_print_as_the_golden_files ... ok
test transpiling_twice_gives_the_same_bytes ... ok
test a_design_with_nothing_to_run_has_no_module ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.88s

    Finished `test` profile [unoptimized] target(s) in 1.15s
     Running tests/golden.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-transpile/c73900e29df7bb33/out/golden-c73900e29df7bb33)
```

`cargo test -p piperine-cli --test twins` - exit 0

```
running 6 tests
test the_three_op_twins_run_on_both_backends ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 53.99s

   Compiling piperine-cli v0.4.0 (/home/keslarek/Git/piperine-digperf/crates/piperine-cli)
    Finished `test` profile [unoptimized] target(s) in 2.66s
     Running tests/twins.rs (/var/tmp/piperine-target-digperf/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```
