# solver-abi-analog proofs

**HEAD**: a8e9bdbb7
**Tree**: dirty - crates/piperine-repository-guards/allowances/proof_ledger.tsv
**Shell**: /bin/sh
**Result**: 25 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run analog / test device_modules_name_no_digital_or_owner_item ... ok` | pass |
| C2 | `run analog / test a_flow_term_stamps_its_norton_form ... ok` | pass |
| C3 | `run analog / test a_ddt_term_is_silent_in_an_equilibrium_solve ... ok` | pass |
| C4 | `run analog / test a_ddt_term_stamps_the_capacitor_companion ... ok` | pass |
| C5 | `run analog / test a_restore_returns_histories_and_limit_state ... ok` | pass |
| C6 | `run analog / test a_limit_reader_is_linearized_at_the_held_iterate ... ok` | pass |
| C7 | `run analog / test an_active_limit_vetoes_convergence ... ok` | pass |
| C8 | `run analog / test owns_correction_gets_no_correction_and_keeps_the_veto ... ok` | pass |
| C9 | `run assembly / test assembly_delay::a_delay_term_reads_its_history_at_time_minus_delay ... ok` | pass |
| C10 | `run analog / test a_delay_beyond_its_max_fails_naming_the_term ... ok` | pass |
| C11 | `run analog / test a_clean_function_is_not_called ... ok` | pass |
| C12 | `run analog / test a_non_finite_value_names_instance_cell_and_origin ... ok` | pass |
| C13 | `run analog / test the_pattern_is_terms_times_partials ... ok` | pass |
| C14 | `run analog / test small_signal_weights_each_operator ... ok` | pass |
| C15 | `run analog / test one_noise_input_on_two_terms_is_correlated ... ok` | pass |
| C16 | `run analog / test a_var_watch_is_readable_at_an_accepted_solution ... ok` | pass |
| C17 | `run analog / test a_cross_watch_fires_on_a_rising_sign_change ... ok` | pass |
| C18 | `run analog / test accept_reports_the_smallest_cap ... ok` | pass |
| C19 | `run analog / test a_trace_record_survives_a_rejected_step ... ok` | pass |
| C20 | `run analog / test ambient_inputs_carry_the_solve_coordinates ... ok` | pass |
| C21 | `run analog / test setting_a_discrete_slot_makes_its_readers_dirty ... ok` | pass |
| C22 | `run analog / test the_facade_offers_what_an_analog_side_needs ... ok` | pass |
| C23 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| Build | `cargo build -p piperine-analog-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run analog` - exit 0

```
test noise_numerics::the_power_law_integral_tracks_a_two_pole_sum_against_a_fine_trapezoid ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/e1d6486236bf838f/out/piperine_analog_solver-e1d6486236bf838f)
     Running tests/assembly/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/231e2a4c72d92ef4/out/assembly-231e2a4c72d92ef4)
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/3c711cd354e91113/out/boundary-3c711cd354e91113)
     Running tests/numerics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/a0aadc5853ea4d94/out/numerics-a0aadc5853ea4d94)
   Doc-tests piperine_analog_solver
```

`Run assembly` - exit 0

```
test assembly_watch::accept_fails_with_e0509_on_an_invalid_cap ... ok
test assembly_watch::an_instance_lists_its_terms_and_var_watches_and_reads_a_term ... ok
test assembly_watch::an_infinite_cross_watch_fails_the_solve ... ok
test assembly_watch::samples_are_the_continuous_pins_reactions_read ... ok
test assembly_watch::rising_reports_a_sign_change_without_accepting ... ok
test assembly_watch::accept_reports_the_smallest_cap ... ok
test assembly_flow::a_diode_satisfies_its_own_equation ... ok
test assembly_ddt::a_nonlinear_charge_through_a_limit_keeps_the_operating_point ... ok
test assembly_limit::a_limited_diode_reaches_the_unlimited_operating_point ... ok
test assembly_ddt::an_rc_step_reads_one_minus_exp ... ok

test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/assembly/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/231e2a4c72d92ef4/out/assembly-231e2a4c72d92ef4)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.34s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```
