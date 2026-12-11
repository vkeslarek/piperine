# front-end-scaling proofs

**HEAD**: bb23d8987
**Tree**: clean
**Shell**: /bin/sh
**Result**: 64 pass, 8 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run api / test the_stages_of_an_open_sum_to_the_open ... ok` | pass |
| C2 | `run api / test a_cached_open_reports_no_compiler_run ... ok` | pass |
| C3 | `run compileunit / test a_compile_line_names_every_stage_and_size ... ok` | pass |
| C4 | `run compileunit / test a_pair_of_sizes_prints_one_gate_line_per_criterion ... ok` | pass |
| C5 | `run compileunit / test a_case_over_budget_is_skipped_and_not_passed ... ok` | pass |
| C6 | `run compileunit / test a_failed_gate_fails_the_target_under_the_gate_flag ... ok` | pass |
| C7 | `run cases / test the_compile_series_are_six_and_their_sizes_reach_a_million ... ok` | pass |
| C8 | `run compileheavy / GATE FS-P2.1 all worst of 18 PASS` | **fail** |
| C9 | `run language / test the_impl_index_answers_what_the_scan_answers ... ok` | pass |
| C10 | `run language / test the_declarations_are_visited_once_for_any_count_of_questions ... ok` | pass |
| C11 | `run language / test the_line_table_answers_what_the_count_answers_at_every_offset ... ok` | pass |
| C12 | `run language / test a_loop_through_a_one_driver_carrier_across_instances_is_e0339 ... ok` | pass |
| C13 | `run language / test a_chain_is_searched_in_linear_net_visits ... ok` | pass |
| C14 | `run language / test the_handed_carriers_are_visited_once_for_a_module ... ok` | pass |
| C15 | `run compileheavy / GATE FS-P2.1 genflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS` | pass |
| C16 | `run language / test the_printed_pom_is_the_same_before_and_after_the_indexes ... ok` | pass |
| C17 | `run language / test a_module_loaded_on_demand_is_in_the_index ... ok` | pass |
| C18 | `run compileheavy / GATE FS-P3.1 all worst of 18 PASS` | **fail** |
| C19 | `run transpile / test a_place_is_found_by_one_lookup_whatever_the_unit_size ... ok` | pass |
| C20 | `run transpile / test a_design_printed_twice_is_the_same_bytes ... ok` | pass |
| C21 | `run fusion / test the_fusion_report_of_the_bench_cases_is_pinned ... ok` | pass |
| C22 | `run transpile / test one_derive_plan_serves_the_print_the_load_and_the_bind ... ok` | pass |
| C23 | `run plan / test a_chain_of_a_hundred_thousand_definitions_is_ordered_without_recursion ... ok` | pass |
| C24 | `run transpile / test the_source_of_two_sizes_differs_by_at_most_sixteen_lines ... ok` | pass |
| C25 | `run transpile / test the_loaded_shape_of_every_golden_body_equals_its_plan ... ok` | pass |
| C26 | `run transpile / test a_fused_unit_reads_its_rows_from_the_table ... ok` | pass |
| C27 | `run transpile / test a_short_or_foreign_table_is_a_fault_that_names_the_section ... ok` | pass |
| C28 | `run transpile / test a_changed_table_is_another_cache_entry ... ok` | pass |
| C29 | `run compileheavy / GATE FS-P4.6 all worst of 6 PASS` | pass |
| C30 | `run fusion / test every_design_runs_the_same_fused_and_unfused ... ok` | pass |
| C31 | `run bench / GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 1.06 <= 1.5 PASS` | **fail** |
| C32 | `run compileheavy / GATE FS-P5.1 all worst of 12 PASS` | **fail** |
| C33 | `run compile / GATE FS-P5.2 all worst of 6 PASS` | pass |
| C34 | `run compileheavy / GATE FS-P5.3 all worst of 12 PASS` | pass |
| C35 | `run profileclosed / PROFILE CLOSED` | pass |
| C36 | `run benchheavy / NO BUDGET SKIP` | pass |
| C37 | `run compilemillion / GATE FS-P6.1 all worst of 4 PASS` | pass |
| C38 | `run compilemillion / GATE FS-P6.2 all worst of 2 PASS` | pass |
| C39 | `run compilemillion / GATE FS-P6.3 all worst of 4 PASS` | pass |
| C40 | `run compilemillion / GATE FS-P6.4 all worst of 2 PASS` | pass |
| C41 | `run compilemillion / GATE FS-P6.5 all worst of 2 PASS` | pass |
| C42 | `run workspace / WORKSPACE PASS` | pass |
| C43 | `run suite / test on_demand_targets_are_registered ... ok` | pass |
| C44 | `run compileheavy / GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops PASS` | pass |
| C45 | `run gaps / V19 CLOSED` | pass |
| C46 | `run benchheavy / GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 PASS` | pass |
| C47 | `run benchheavy / GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 PASS` | pass |
| C47 | `run benchheavy / GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 PASS` | pass |
| C47 | `run benchheavy / GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 PASS` | **no test ran** |
| C48 | `run compactmodel / GATE FS-P7.1 all stage marginal(1000,3000) <= 1.5 * marginal(300,1000) PASS` | pass |
| C49 | `run compactmodel / GATE FS-P7.2 rustc(3000) peak <= 6 GiB and processor <= 600 s PASS` | pass |
| C50 | `run compactmodel / GATE FS-P7.3 front(3000) processor <= 15 s and peak <= 512 MiB PASS` | pass |
| C51 | `run compactmodel / GATE FS-P7.4 all analysis(3000) <= 5 s PASS` | pass |
| C52 | `run compactmodel / GATE FS-P7.5 longest function(3000) <= 2000 lines PASS` | pass |
| C53 | `run source / test a_split_block_runs_bit_for_bit_as_the_unsplit_one ... ok` | pass |
| C54 | `run transpile / test the_golden_bodies_print_the_same_split_and_unsplit ... ok` | pass |
| C55 | `run language / test a_chain_of_body_lets_read_twice_elaborates_in_linear_expressions ... ok` | pass |
| C56 | `run source / test a_body_let_read_twice_runs_bit_for_bit_as_its_inlined_twin ... ok` | pass |
| C57 | `run source / test a_faulting_body_let_under_a_condition_faults_as_its_inlined_twin ... ok` | pass |
| C58 | `run transpile / test a_param_only_chain_adds_no_line_to_the_generic_function ... ok` | pass |
| C58 | `run source / test a_param_only_body_let_runs_bit_for_bit_as_its_inlined_twin ... ok` | pass |
| C59 | `run transpile / test the_names_of_the_locals_are_what_the_pairwise_rule_gives ... ok` | pass |
| C60 | `run transpile / test a_cold_open_prints_the_design_once ... ok` | pass |
| C61 | `run profilecompact / COMPACT PROFILE CLOSED` | pass |
| C62 | `run source / test without_the_variable_the_sized_run_is_skipped ... ok` | pass |
| C63 | `run gapscompact / COMPACT ROWS CLOSED` | pass |
| C64 | `run transpile / test a_body_of_real_params_prints_without_the_type_items ... ok` | pass |
| Run compileheavy | `COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1 cargo test --release -p piperine-api --test compile_bench -- --noca` | **fail** - exit 101 |
| Run bench | `DIGITAL_BENCH_GATE=1 cargo test --release -p piperine-api --test digital_bench -- --nocapture` | **fail** - exit 101 |
| Run compilemillion | `systemd-run --user --scope --quiet -p MemoryMax=13G -p MemorySwapMax=0 -p OOMPolicy=continue env COMPILE_BENCH` | **fail** - exit 101 |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite` | pass |

## Output

`Run api` - exit 0

```

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine-fes/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 48.40s
     Running unittests src/lib.rs (/var/tmp/piperine-target-fes/debug/build/piperine-api/5cac3e1c76f3c4b3/out/piperine_api-5cac3e1c76f3c4b3)
     Running tests/analyses/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-api/0372974b4f1a38a5/out/analyses-0372974b4f1a38a5)
     Running tests/host/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-api/a82cd742ab09d5a1/out/host-a82cd742ab09d5a1)
     Running tests/memory/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-api/5424291ac0261ddb/out/memory-5424291ac0261ddb)
     Running tests/params/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-api/f28120740a0511b1/out/params-f28120740a0511b1)
     Running tests/records/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-api/84f6f730e8bd639c/out/records-84f6f730e8bd639c)
     Running tests/session/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-api/549001a0bb667b24/out/session-549001a0bb667b24)
   Doc-tests piperine_api
```

`Run compileunit` - exit 0

```
running 8 tests
test report::tests::a_compile_line_names_every_stage_and_size ... ok
test gate::tests::the_stage_gates_have_a_floor_and_the_open_gates_have_none ... ok
test gate::tests::a_failed_gate_fails_the_target_under_the_gate_flag ... ok
test gate::tests::the_measured_only_cases_print_and_gate_nothing ... ok
test gate::tests::a_pair_of_sizes_prints_one_gate_line_per_criterion ... ok
test gate::tests::outside_a_limited_group_the_memory_gate_is_skipped ... ok
test outcome::tests::a_case_that_ends_without_its_line_fails ... ok
test outcome::tests::a_case_over_budget_is_skipped_and_not_passed ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.30s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.24s
     Running tests/compile_bench/main.rs (/var/tmp/piperine-target-fes/release/build/piperine-api/05b5ee7bb11a9709/out/compile_bench-05b5ee7bb11a9709)
```

`Run cases` - exit 0

```
test digital_cases::tests::the_cases_of_digital_bench_are_what_they_were ... ok
test digital_cases::tests::a_generated_case_places_its_flops_by_one_loop_and_parses ... ok
test digital_cases::tests::an_aliased_case_places_every_flop_through_an_alias_and_parses ... ok
test digital_cases::tests::a_grid_case_holds_rows_of_a_thousand_flops_and_parses ... ok
test scenario::stimulus::tests::a_refused_action_is_returned_naming_it ... ok
test spice::generate::tests::a_generated_pair_for_a_module_of_the_tests_own_runs_in_ngspice_and_compiled_and_agrees ... ok
test scenario::stimulus::tests::a_stimulus_is_applied_to_the_session_and_its_drives_and_sets_land ... ok
test scenario::run::tests::each_run_builds_in_its_own_directory ... ok
test scenario::run::tests::a_failed_run_is_kept_as_its_message_and_the_others_still_run ... ok
test scenario::run::tests::a_completed_run_keeps_every_record_in_delivery_order ... ok

test result: ok. 61 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.95s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running unittests src/lib.rs (/var/tmp/piperine-target-fes/debug/build/piperine-parity/e242a3047192fe1b/out/piperine_parity-e242a3047192fe1b)
```

`Run compileheavy` - exit 101

```

failures:

failures:
    the_compile_bench

test result: FAILED. 9 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 161.15s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.14s
     Running tests/compile_bench/main.rs (/var/tmp/piperine-target-fes/release/build/piperine-api/05b5ee7bb11a9709/out/compile_bench-05b5ee7bb11a9709)

thread 'the_compile_bench' (831220) panicked at crates/piperine-api/tests/compile_bench/main.rs:76:5:
a gate failed under COMPILE_BENCH_GATE=1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p piperine-api --test compile_bench`
```

`Run language` - exit 0

```
     Running tests/elab_values/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/7a944e8599d0b12a/out/elab_values-7a944e8599d0b12a)
     Running tests/msl/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/6cc98e478fcd819b/out/msl-6cc98e478fcd819b)
     Running tests/named_variadics.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/4769189413aeef30/out/named_variadics-4769189413aeef30)
     Running tests/pom/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/f9687b0b73e47d87/out/pom-f9687b0b73e47d87)
     Running tests/refusals.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/93818444bb1404b5/out/refusals-93818444bb1404b5)
     Running tests/spec_structure/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/c5f99832f4e867ee/out/spec_structure-c5f99832f4e867ee)
     Running tests/std/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/53517a2bbbf30dc8/out/std-53517a2bbbf30dc8)
     Running tests/std_declarations.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/612d6fa391006af3/out/std_declarations-612d6fa391006af3)
     Running tests/types_analog/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/42df6ae6467eef78/out/types_analog-42df6ae6467eef78)
     Running tests/types_carriers/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/e9ccd307427397de/out/types_carriers-e9ccd307427397de)
     Running tests/types_generics/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/a4032944d398cd51/out/types_generics-a4032944d398cd51)
     Running tests/types_modules/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/9dd8ab32378f5e17/out/types_modules-9dd8ab32378f5e17)
     Running tests/types_patterns/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/cbbca31b8a6e22c7/out/types_patterns-cbbca31b8a6e22c7)
     Running tests/types_values/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-language/70f111c14912a33f/out/types_values-70f111c14912a33f)
   Doc-tests piperine_language
```

`Run transpile` - exit 0

```
     Running unittests src/lib.rs (/var/tmp/piperine-target-fes/debug/build/piperine-transpile/1fea03ec7e2febe8/out/piperine_transpile-1fea03ec7e2febe8)
     Running tests/analog/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-transpile/c1d51543aa545f11/out/analog-c1d51543aa545f11)
     Running tests/call_path.rs (/var/tmp/piperine-target-fes/debug/build/piperine-transpile/52ae1fde58b4358f/out/call_path-52ae1fde58b4358f)
     Running tests/compile/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-transpile/09a4bd001765f13c/out/compile-09a4bd001765f13c)

thread '<unnamed>' (842114) panicked at /var/tmp/piperine-tmp-fes/.tmpPZ9eAG/cache/rust/.staging-e4ad2e348f204b52736b80344f53c1dd-840067-487/mutated.rs:67:75:
boom at 200
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (842114) panicked at /var/tmp/piperine-tmp-fes/.tmpPZ9eAG/cache/rust/.staging-e4ad2e348f204b52736b80344f53c1dd-840067-487/mutated.rs:67:75:
boom at 300
     Running tests/digital/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-transpile/60a176de9ef8b77f/out/digital-60a176de9ef8b77f)
     Running tests/golden.rs (/var/tmp/piperine-target-fes/debug/build/piperine-transpile/d7b95695206736ed/out/golden-d7b95695206736ed)
     Running tests/print/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-transpile/7c9b2d9eb0e3f225/out/print-7c9b2d9eb0e3f225)
   Doc-tests piperine_transpile
```

`Run fusion` - exit 0

```
test report::the_buck_fuses_its_dpwm_and_its_monitor ... ok
test report::every_stage_of_the_monitor_case_is_fused ... ok
test report::each_exclusion_a_source_can_state_has_a_design_that_is_left_out_for_it ... ok
test differential::every_design_runs_the_same_fused_and_unfused has been running for over 60 seconds
test modes::every_design_runs_the_same_in_the_three_modes has been running for over 60 seconds
test pinned_circuit::the_circuit_of_a_design_is_what_it_was has been running for over 60 seconds
test pinned_circuit::the_circuit_of_a_design_is_what_it_was ... ok
test differential::every_design_runs_the_same_fused_and_unfused ... ok
test modes::every_design_runs_the_same_in_the_three_modes ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 120.55s

   Compiling piperine-parity v0.4.0 (/home/keslarek/Git/piperine-fes/crates/piperine-parity)
    Finished `test` profile [unoptimized] target(s) in 0.56s
     Running tests/fusion/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-parity/c7304dd25bb13eac/out/fusion-c7304dd25bb13eac)
```

`Run plan` - exit 0

```
test carrier_ports::a_reached_body_is_answered_from_one_pass_over_the_bodies ... ok
test carrier_ports::the_ports_and_pins_of_a_body_are_what_the_scan_answers ... ok

test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running unittests src/lib.rs (/var/tmp/piperine-target-fes/debug/build/piperine-plan/d6a9c9bf5cacfb4e/out/piperine_plan-d6a9c9bf5cacfb4e)
     Running tests/circuit/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-plan/502df47f4f76f83f/out/circuit-502df47f4f76f83f)
     Running tests/shape/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-plan/b615fed0fc1f2e50/out/shape-b615fed0fc1f2e50)
   Doc-tests piperine_plan
```

`Run bench` - exit 101

```

failures:

failures:
    digital_throughput

test result: FAILED. 16 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 102.87s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.09s
     Running tests/digital_bench/main.rs (/var/tmp/piperine-target-fes/release/build/piperine-api/28d248da90e54193/out/digital_bench-28d248da90e54193)

thread 'digital_throughput' (857035) panicked at crates/piperine-api/tests/digital_bench/main.rs:92:5:
a gate failed under DIGITAL_BENCH_GATE=1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p piperine-api --test digital_bench`
```

`Run compile` - exit 0

```
GATE FS-P6.4 all worst of 2 SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.5 flops1000000 no flops1000000 in this run
GATE FS-P6.5 flops1000000 resident bytes per element <= 7168 SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.5 grid1000000 no grid1000000 in this run
GATE FS-P6.5 grid1000000 resident bytes per element <= 7168 SKIPPED (no grid1000000 in this run)
GATE FS-P6.5 all worst of 2 SKIPPED (no flops1000000 in this run)
FIGURE FS-NN.3 aliasflops no aliasflops100000 in this run
GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops SKIPPED (no aliasflops100000 in this run)
GATE FS-NN.3 all worst of 1 SKIPPED (no aliasflops100000 in this run)
test the_compile_bench ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.85s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.07s
     Running tests/compile_bench/main.rs (/var/tmp/piperine-target-fes/release/build/piperine-api/05b5ee7bb11a9709/out/compile_bench-05b5ee7bb11a9709)
```

`Run profileclosed` - exit 0

```
PROFILE CLOSED
```

`Run benchheavy` - exit 0

```
GATE DP-P5.11 flops100000 ratio(N)/ratio(100) = 0.79 <= 1.5 PASS
GATE DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.73 <= 1.5 PASS
GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 1.13 <= 1.5 PASS
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) = 0.86 <= 1.5 PASS
GATE DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.23 <= 1.5 PASS
GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.15 <= 1.5 PASS
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (no twin figure for chain100000)
GATE DP-P5.14 dpwm fused Dpwm, Never SKIPPED (dpwm not selected)
GATE DP-P5.14 pipeline100_require fused 100/100 PASS
GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (fsm not selected)
GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) FAIL
test digital_throughput ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2058.24s
```

`Run compilemillion` - exit 101

```

failures:

failures:
    the_compile_bench

test result: FAILED. 9 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 325.42s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.08s
     Running tests/compile_bench/main.rs (/var/tmp/piperine-target-fes/release/build/piperine-api/05b5ee7bb11a9709/out/compile_bench-05b5ee7bb11a9709)

thread 'the_compile_bench' (897273) panicked at crates/piperine-api/tests/compile_bench/main.rs:76:5:
a gate failed under COMPILE_BENCH_GATE=1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p piperine-api --test compile_bench`
```

`Run workspace` - exit 0

```
   Doc-tests piperine_solver

running 3 tests
test crates/piperine-solver/src/analyses/ac.rs - analyses::ac::AcSweepAnalysisOptions::generate_frequencies (line 47) ... ignored
test crates/piperine-solver/src/circuit/builder.rs - circuit::builder::CircuitBuilder (line 28) ... ignored
test crates/piperine-solver/src/prelude.rs - prelude (line 7) ... ignored

test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.09s; merged doctests compilation took 0.09s
   Doc-tests piperine_transpile

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`Run suite` - exit 0

```
test previous_contract::no_identifier_of_the_previous_contract_survives ... ok
test macro_exception::only_the_abi_authoring_crate_defines_a_macro ... ok
test macro_exception::the_attributes_are_used_only_where_allowed ... ok
test seam::the_seam_passes_no_bare_integer ... ok
test test_code::no_test_support_is_shared_by_path ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok
test test_code::no_allow_in_test_code ... ok
test seam::the_seam_uses_its_final_names ... ok
test suite_report::the_suite_report_has_before_and_after ... ok
test target_plan::no_crate_has_more_targets_than_its_plan ... ok

test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.97s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/suite/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run gaps` - exit 0

```
V19 CLOSED
```

`Run compactmodel` - exit 0

```
GATE FS-P7.4 dc sweep analysis(3000) <= 5 s PASS
FIGURE FS-P7.4 ac sweep lets=3000 seconds=0.002
GATE FS-P7.4 ac sweep analysis(3000) <= 5 s PASS
FIGURE FS-P7.4 transient lets=3000 seconds=0.072
GATE FS-P7.4 transient analysis(3000) <= 5 s PASS
FIGURE FS-P7.4 all failed=[]
GATE FS-P7.4 all analysis(3000) <= 5 s PASS
FIGURE FS-P7.5 longest longest_function=1196
GATE FS-P7.5 longest function(3000) <= 2000 lines PASS
test scale::the_size_the_variable_names_prints_the_cost_of_each_stage ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 51 filtered out; finished in 42.42s

    Finished `release` profile [optimized + debuginfo] target(s) in 0.18s
     Running tests/source_execution/main.rs (/var/tmp/piperine-target-fes/release/build/piperine-parity/7be0d198dc358483/out/source_execution-7be0d198dc358483)
```

`Run source` - exit 0

```
test events::settle_runs_at_the_operating_point_each_dc_point_and_the_last_instant ... ok
test time::every_from_the_standard_library_fires_once_per_period ... ok
test named_values::a_body_let_read_twice_runs_bit_for_bit_as_its_inlined_twin ... ok
test time::rise_and_fall_fire_on_transitions ... ok
test records::records_of_two_reactions_at_different_statements_keep_their_texts ... ok
test named_values::a_param_only_body_let_runs_bit_for_bit_as_its_inlined_twin ... ok
test named_values::a_faulting_body_let_under_a_condition_faults_as_its_inlined_twin ... ok
test scale::a_split_block_runs_bit_for_bit_as_the_unsplit_one ... ok
test scale::the_large_model_runs_every_analysis_and_each_stage_stays_within_its_bound ... ok

test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.76s

   Compiling piperine-parity v0.4.0 (/home/keslarek/Git/piperine-fes/crates/piperine-parity)
    Finished `test` profile [unoptimized] target(s) in 1.05s
     Running tests/source_execution/main.rs (/var/tmp/piperine-target-fes/debug/build/piperine-parity/14b4d29d485d25a7/out/source_execution-14b4d29d485d25a7)
```

`Run profilecompact` - exit 0

```
COMPACT PROFILE CLOSED
```

`Run gapscompact` - exit 0

```
COMPACT ROWS CLOSED
```
