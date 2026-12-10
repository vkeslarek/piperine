# test-suite-speed proofs

**HEAD**: 23f996601
**Tree**: clean
**Shell**: /bin/sh
**Result**: 35 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run gatetext / GATE HAS THREE STAGES` | pass |
| C2 | `run gatetext / GATE HAS THREE STAGES` | pass |
| C3 | `run ngspice / MISSING NGSPICE FAILS` | pass |
| C4 | `grep -q '^\*\*Gate total (warm)\*\*: [0-9]* s (<= 1200)' .specs/features/test-suite-speed/tasks.md` | pass |
| C5 | `run harness / test harness::two_calls_of_the_shared_cache_give_one_generation_under_the_target_directory ... o` | pass |
| C6 | `run harness / test harness::a_generation_at_the_limit_is_used ... ok` | pass |
| C6 | `run harness / test harness::a_second_run_finds_the_generation_the_first_left ... ok` | pass |
| C7 | `run harness / test harness::a_generation_over_the_limit_is_left_for_the_next_one_and_removed ... ok` | pass |
| C8 | `run harness / test harness::an_earlier_generation_nothing_holds_is_removed ... ok` | pass |
| C8 | `run harness / test harness::an_entry_of_the_base_that_is_no_generation_is_removed ... ok` | pass |
| C9 | `run harness / test harness::a_generation_a_process_holds_stays_when_another_opens_a_new_one ... ok` | pass |
| C10 | `run benchlib / test bench_library::the_rust_bench_runs_loaded_modules ... ok` | pass |
| C11 | `run compile / test compile::a_hit_reports_the_warnings_of_the_build_that_made_the_entry ... ok` | pass |
| C12 | `run nouser / NO TEST SETTINGS FROM THE BARE ENVIRONMENT` | pass |
| C13 | `run profile / FRONT END IS OPTIMIZED` | pass |
| C14 | `run carriers / test carrier_arrays::a_transient_with_an_array_no_analog_function_reads_stays_sparse ... ok` | pass |
| C15 | `run suite / test suite_hygiene::the_on_demand_targets_are_compiled_by_a_documented_command ... ok` | pass |
| C16 | `run suite / test suite_hygiene::the_buck_readme_names_every_on_demand_target ... ok` | pass |
| C17 | `run fusion / test differential::every_design_runs_the_same_fused_and_unfused ... ok` | pass |
| C17 | `run fusion / test modes::every_design_runs_the_same_in_the_three_modes ... ok` | pass |
| C17 | `run floats / test half::binary_f16_operations_are_correctly_rounded ... ok` | pass |
| C18 | `run readme / DP-P6.4 HAS ITS COMMAND` | pass |
| C19 | `run coverage / COVERAGE LEDGER COMPLETE` | pass |
| C20 | `run floats / test transcendental::every_f16_transcendental_is_correctly_rounded_over_one_input_in_61 ... ok` | pass |
| C20 | `run heap / test tests::the_counter_counts_allocations_and_keeps_the_peak_of_live_bytes ... ok` | pass |
| C21 | `cargo test -p piperine-repository-guards` | pass |
| C22 | `run worklists / test every_unnamed_test_has_exactly_one_verdict ... ok` | pass |
| C23 | `run ledger / test every_proof_names_a_test_that_exists ... ok` | pass |
| C24 | `run frozen / NO TOLERANCE AND NO GOLDEN MOVED` | pass |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --te` | pass |
| Build | `cargo test -p piperine-api --test buck_long --test buck_accuracy --test digital_bench --test digital_bench_hea` | pass |
| Build | `cargo test -p piperine-cli --test buck --test book_buck --no-run` | pass |
| Build | `cargo test -p piperine --test buck_scenarios --test book_buck --no-run` | pass |
| Build | `cargo test -p piperine-numbers --test floats_exhaustive --no-run` | pass |

## Output

`Run gatetext` - exit 0

```
GATE HAS THREE STAGES
```

`Run ngspice` - exit 0

```
MISSING NGSPICE FAILS
```

`Run harness` - exit 0

```
test harness::a_process_that_writes_the_cache ... ok
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 22 filtered out; finished in 5.01s

ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 22 filtered out; finished in 5.04s

test harness::two_processes_share_one_cache ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.06s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/harness/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-parity/afcd1687e86b2f02/out/harness-afcd1687e86b2f02)
```

`Run benchlib` - exit 0

```
running 1 test
test bench_library::the_rust_bench_runs_loaded_modules ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 52 filtered out; finished in 0.64s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/parity/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-parity/cd4a1e66e17b4d19/out/parity-cd4a1e66e17b4d19)
```

`Run compile` - exit 0

```
test session::a_set_between_analyses_runs_no_compiler_and_applies ... ok
test session::no_analysis_runs_the_compiler ... ok
test compile::another_compiler_version_is_another_entry ... ok

test result: ok. 53 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 47.22s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/compile/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-transpile/90acce72376d12e6/out/compile-90acce72376d12e6)

thread '<unnamed>' (3462766) panicked at /var/tmp/piperine-tmp-tests/.tmp40BRpO/cache/rust/.staging-af6141310c61991355b9c980a49da4bb-3461065-479/mutated.rs:69:75:
boom at 200
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (3462766) panicked at /var/tmp/piperine-tmp-tests/.tmp40BRpO/cache/rust/.staging-af6141310c61991355b9c980a49da4bb-3461065-479/mutated.rs:69:75:
boom at 300
```

`Run nouser` - exit 0

```
NO TEST SETTINGS FROM THE BARE ENVIRONMENT
```

`Run profile` - exit 0

```
FRONT END IS OPTIMIZED
```

`Run carriers` - exit 0

```
test resolved::an_initial_value_is_the_declaring_modules_first_drive ... ok
test resolved::others_is_resolve_of_every_drive_but_the_readers ... ok
test nets::two_parallel_trans_carry_a_strong_level_and_stay_two_carriers ... ok
test resolved::others_of_a_module_without_a_drive_is_the_value ... ok
test nets::strongest_gives_the_table_of_22_3_2 ... ok
test resolved::three_summing_drivers_give_their_sum_in_the_microstep_any_changes ... ok
test nets::tribuf_drives_strong_or_high_impedance ... ok
test resolved::resolve_receives_the_drives_in_instance_path_order ... ok
test resolved::resolved_nets_run_at_the_microsteps_of_each_sweep_point_and_hold_in_ac ... ok
test nets::a_pull_wins_only_while_every_stronger_drive_is_released ... ok

test result: ok. 84 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.11s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_carriers/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-parity/eea6f7241f6b061d/out/source_carriers-eea6f7241f6b061d)
```

`Run suite` - exit 0

```
test previous_contract::no_identifier_of_the_previous_contract_survives ... ok
test macro_exception::the_attributes_are_used_only_where_allowed ... ok
test seam::the_seam_passes_no_bare_integer ... ok
test macro_exception::only_the_abi_authoring_crate_defines_a_macro ... ok
test test_code::no_test_support_is_shared_by_path ... ok
test seam::the_seam_uses_its_final_names ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok
test test_code::no_allow_in_test_code ... ok
test suite_report::the_suite_report_has_before_and_after ... ok
test target_plan::no_crate_has_more_targets_than_its_plan ... ok

test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.12s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/suite/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run fusion` - exit 0

```
test report::the_buck_fuses_its_dpwm_and_its_monitor ... ok
test report::a_sink_that_reads_everything_is_refused_on_a_fused_circuit_by_name ... ok
test mixed::a_rejected_step_rewinds_the_fused_state ... ok
test mixed::a_landing_on_a_fused_output_lands_where_the_unfused_run_lands ... ok
test report::the_bench_fuses_its_dpwm_and_every_stage_of_the_monitor_case_is_fused ... ok
test differential::a_derived_clock_runs_the_same_fused_and_unfused ... ok
test report::every_stage_of_the_monitor_case_is_fused ... ok
test report::each_exclusion_a_source_can_state_has_a_design_that_is_left_out_for_it ... ok
test differential::every_design_runs_the_same_fused_and_unfused ... ok
test modes::every_design_runs_the_same_in_the_three_modes ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 15.44s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/fusion/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-parity/90ec4a51cd020f9d/out/fusion-90ec4a51cd020f9d)
```

`Run floats` - exit 0

```
test transcendental::the_reference_vectors_are_complete_and_well_formed ... ok
test transcendental::inverse_circular_functions_match_the_reference_vectors_bit_for_bit ... ok
test transcendental::every_f16_transcendental_is_correctly_rounded_over_one_input_in_61 ... ok
test precision::reduction_keeps_full_precision_for_every_finite_argument ... ok
test transcendental::powers_match_the_reference_vectors_bit_for_bit ... ok
test quad::f128_arithmetic_and_square_root_are_correctly_rounded ... ok
test formats::rounding_to_every_format_is_nearest_ties_to_even ... ok
test half::binary_f16_operations_are_correctly_rounded ... ok
test transcendental::circular_functions_match_the_reference_vectors_bit_for_bit ... ok
test formats::decimal_text_reads_to_the_nearest_value_and_prints_the_shortest ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.53s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/floats/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-numbers/2ce2a9099f708c43/out/floats-2ce2a9099f708c43)
```

`Run readme` - exit 0

```
DP-P6.4 HAS ITS COMMAND
```

`Run coverage` - exit 0

```
COVERAGE LEDGER COMPLETE
```

`Run heap` - exit 0

```
running 1 test
test tests::the_counter_counts_allocations_and_keeps_the_peak_of_live_bytes ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running unittests src/lib.rs (/var/tmp/piperine-target-tests/debug/build/piperine-heap-fixtures/18672e0d566c1c6c/out/piperine_heap_fixtures-18672e0d566c1c6c)
```

`Run worklists` - exit 0

```
running 9 tests
test a_ledger_whose_unimplemented_row_names_no_gap_is_refused ... ok
test the_unimplemented_capability_names_its_gap ... ok
test a_ledger_that_misses_a_row_or_a_test_is_refused_and_a_complete_one_is_clean ... ok
test every_capability_of_the_ledger_names_a_test_that_exists ... ok
test every_long_function_of_the_inventory_has_a_verdict ... ok
test every_single_implementor_trait_is_removed_or_justified ... ok
test every_duplicate_of_the_inventory_has_a_verdict ... ok
test every_unnamed_test_has_exactly_one_verdict ... ok
test every_test_only_item_has_a_verdict ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.32s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/worklists.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/e90c51662b219382/out/worklists-e90c51662b219382)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.50s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/proof_ledger.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run frozen` - exit 0

```
NO TOLERANCE AND NO GOLDEN MOVED
```

`grep -q '^\*\*Gate total (warm)\*\*: [0-9]* s (<= 1200)' .specs/features/test-suite-speed/tasks.md` - exit 0

```
(no output)
```

`cargo test -p piperine-repository-guards` - exit 0

```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running unittests src/lib.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/3bf5115dffcd88e1/out/piperine_repository_guards-3bf5115dffcd88e1)
     Running unittests src/bin/repoint.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/34027a16528d0fd4/out/repoint-34027a16528d0fd4)
     Running tests/authoring.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/468cd494bb245ec4/out/authoring-468cd494bb245ec4)
     Running tests/boundaries/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
     Running tests/documentation.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
     Running tests/naming.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/834fc487cee64957/out/naming-834fc487cee64957)
     Running tests/ownership.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/3001d25728aaff22/out/ownership-3001d25728aaff22)
     Running tests/proof_ledger.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
     Running tests/structure.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/c463134007b3c030/out/structure-c463134007b3c030)
     Running tests/suite/main.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
     Running tests/worklists.rs (/var/tmp/piperine-target-tests/debug/build/piperine-repository-guards/e90c51662b219382/out/worklists-e90c51662b219382)
   Doc-tests piperine_repository_guards
```
