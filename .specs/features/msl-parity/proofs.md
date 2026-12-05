# msl-parity proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 42 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run twins / test the_corpus_holds_the_library_and_the_twins ... ok` | pass |
| C2 | `run twins / test every_twin_builds_without_diagnostics ... ok` | pass |
| C3 | `run twins / test twins::top_nodes_carry_the_circuit_names ... ok` | pass |
| C4 | `run twins / test twins::the_circuit_fixtures_are_byte_identical ... ok` | pass |
| C5 | `run bench / test a_twin_loads_into_a_bound_circuit ... ok` | pass |
| C6 | `run bench / test a_failing_stage_is_named_with_its_diagnostics ... ok` | pass |
| C7 | `run bench / test bench::nodes_and_sources_are_reached_by_circuit_names ... ok` | pass |
| C8 | `run harness / test ngspice_runs_in_batch_in_an_empty_scratch_directory ... ok` | pass |
| C9 | `run harness / test each_run_has_its_own_scratch_removed_on_drop ... ok` | pass |
| C10 | `run harness / test a_failed_run_or_missing_export_names_the_fixture ... ok` | pass |
| C11 | `run lib / test golden::tests::an_unparsable_row_names_file_and_row ... ok` | pass |
| C12 | `run lib / test golden::tests::an_export_is_found_with_or_without_data_suffix ... ok` | pass |
| C13 | `run lib / test contract::tests::a_rejection_names_the_ngspice_version ... ok` | pass |
| C14 | `run lib / test ngspice::tests::the_binary_comes_from_the_variable_or_the_path ... ok` | pass |
| C15 | `run lib / test ngspice::tests::a_missing_binary_fails_naming_the_exclusion ... ok` | pass |
| C16 | `run lib / test ngspice::tests::skip_passes_and_prints_one_line ... ok` | pass |
| C17 | `run bench / test a_skipped_reference_still_solves_the_msl_side ... ok` | pass |
| C18 | `run lib / test contract::tests::the_five_contracts_carry_bounds_and_rationale ... ok` | pass |
| C19 | `run lib / test contract::tests::holds_is_abstol_plus_reltol_of_the_larger ... ok` | pass |
| C20 | `run lib / test contract::tests::a_rejection_names_point_values_bound_and_rationale ... ok` | pass |
| C21 | `run lib / test contract::tests::phase_is_gated_on_the_magnitude_floor ... ok` | pass |
| C22 | `run corpus / test no_parity_target_compares_against_a_literal ... ok` | pass |
| C23 | `run op / test divider ... ok` | pass |
| C24 | `run op / test diode_series ... ok` | pass |
| C25 | `run dc / test dc::diode_iv ... ok` | pass |
| C26 | `run ac / test ac_rc ... ok` | pass |
| C27 | `run lib / test golden::tests::a_grid_mismatch_names_the_point ... ok` | pass |
| C28 | `run tran / test tran_rc ... ok` | pass |
| C29 | `run tran / test the_transient_step_cap_is_a_tenth_of_the_print_step ... ok` | pass |
| C30 | `run corpus / test corpus::every_twin_has_a_circuit_and_a_test ... ok` | pass |
| C31 | `run corpus / test a_literal_tolerance_in_a_parity_target_is_reported ... ok` | pass |
| C32 | `run corpus / test the_guards_report_planted_text ... ok` | pass |
| C33 | `run twins / test the_current_source_twin_exists ... ok` | pass |
| C34 | `run op / test op::isrc_r ... ok` | pass |
| C39 | `run dc / test dc::diode_rev ... ok` | pass |
| C35 | `run lib / test contract::tests::two_zeros_are_accepted ... ok` | pass |
| C36 | `run lib / test golden::tests::a_wrong_row_count_names_both_counts ... ok` | pass |
| C37 | `run lib / test waveform::tests::a_time_outside_the_result_is_none ... ok` | pass |
| C38 | `run harness / test parallel_runs_do_not_share_a_scratch_directory ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `test ! -d crates/piperine-parity // cargo build -p piperine-parity --all-targets 2>&1 / tee /dev/stderr / (! g` | pass |

## Output

`Run twins` - exit 0

```
running 5 tests
test twins::the_corpus_holds_the_library_and_the_twins ... ok
test twins::the_current_source_twin_exists ... ok
test twins::the_circuit_fixtures_are_byte_identical ... ok
test twins::every_twin_builds_without_diagnostics ... ok
test twins::top_nodes_carry_the_circuit_names ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out; finished in 1.11s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/harness/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/b316993caee76e50/out/harness-b316993caee76e50)
```

`Run bench` - exit 0

```
running 4 tests
test bench::nodes_and_sources_are_reached_by_circuit_names ... ok
test bench::a_twin_loads_into_a_bound_circuit ... ok
test bench::a_skipped_reference_still_solves_the_msl_side ... ok
test bench::a_failing_stage_is_named_with_its_diagnostics ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.63s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/harness/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/b316993caee76e50/out/harness-b316993caee76e50)
```

`Run harness` - exit 0

```
test harness::a_process_that_writes_the_cache ... ok
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 1.62s

ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 1.68s

test harness::two_processes_share_one_cache ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 1.69s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/harness/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/b316993caee76e50/out/harness-b316993caee76e50)
```

`Run lib` - exit 0

```
test scenario::trace::tests::scaled_multiplies_every_value ... ok
test scenario::trace::tests::settled_into_is_the_first_row_from_which_every_row_stays_inside ... ok
test scenario::column::tests::two_matching_labels_panic_naming_both ... ok
test scenario::column::tests::a_missing_column_panics_naming_the_name_and_the_columns ... ok
test waveform::tests::a_time_outside_the_result_is_none ... ok
test scenario::run::tests::a_completed_run_keeps_every_record_in_delivery_order ... ok
test scenario::run::tests::a_failed_run_is_kept_as_its_message_and_the_others_still_run ... ok
test scenario::run::tests::each_run_builds_in_its_own_directory ... ok
test scenario::stimulus::tests::a_stimulus_is_applied_to_the_session_and_its_drives_and_sets_land ... ok
test scenario::stimulus::tests::a_refused_action_is_returned_naming_it ... ok

test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.89s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
```

`Run corpus` - exit 0

```
running 8 tests
test corpus::tests_ngspice_holds_no_twin ... ok
test corpus::the_guards_report_planted_text ... ok
test corpus::a_literal_tolerance_in_a_parity_target_is_reported ... ok
test corpus::the_layout_guards_report_planted_trees ... ok
test corpus::every_twin_has_its_files_in_one_scenario_directory ... ok
test corpus::no_parity_target_compares_against_a_literal ... ok
test corpus::a_scenario_with_benches_holds_a_manifest ... ok
test corpus::every_twin_has_a_circuit_and_a_test ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run op` - exit 0

```
running 7 tests
test op::diode_series_resistance_runs_and_prints_the_skip_line_without_ngspice ... ok
test op::tnom_res ... ok
test op::diode_rs ... ok
test op::diode_series ... ok
test op::isrc_r ... ok
test op::divider ... ok
test op::diode_series_resistance_with_series_resistance_zero_merges_and_matches_resistor_and_diode ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 50 filtered out; finished in 6.21s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run dc` - exit 0

```
running 2 tests
test dc::diode_iv ... ok
test dc::diode_rev ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 55 filtered out; finished in 2.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run ac` - exit 0

```
running 3 tests
test ac::delay_transmission_line_ac ... ok
test ac::ac_rc_with_a_scaled_derivative ... ok
test ac::ac_rc ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 2.41s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run tran` - exit 0

```
test tran::tran_corner ... ok
test tran::delay_tline ... ok
test tran::uic_rc ... ok
test tran::tran_floor ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_clipper ... ok
test tran::tran_jump ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::tran_rc ... ok
test tran::tran_dq ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 6.97s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```
