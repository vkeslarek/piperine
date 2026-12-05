# solver-abi-integration proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 42 pass, 3 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run solver / test pins_bind_by_role ... ok` | pass |
| C2 | `run solver / test ports_on_one_net_share_one_unknown ... ok` | pass |
| C3 | `run abi_devices / test abi_tran::a_continuous_initial_value_starts_newton_and_is_held_through_the_operating_po` | pass |
| C4 | `run solver / test a_pin_abstol_tightens_its_node ... ok` | pass |
| C5 | `run solver / test a_clock_nothing_analog_reads_adds_no_step ... ok` | pass |
| C6 | `run solver / test a_boundary_change_is_delivered_after_the_landing_and_restarts_the_next ... ok` | pass |
| C7 | `run solver / test a_rejected_step_leaves_no_trace ... ok` | pass |
| C8 | `run solver / test an_irreversible_reaction_runs_once_at_an_accepted_time ... ok` | pass |
| C9 | `run solver / test finish_ends_the_analysis_at_an_accepted_time ... ok` | pass |
| C10 | `run solver / test a_design_without_analog_runs_every_instant_with_no_solve ... ok` | pass |
| C11 | `grep -q 'test transient_takes_the_same_steps_on_both_contracts ... ok' .specs/features/solver-abi-integration/` | **fail** |
| C12 | `run solver / test a_mixed_loop_settles_at_its_operating_point ... ok` | pass |
| C13 | `run solver / test operating_point_rounds_beyond_the_bound_are_e0506 ... ok` | pass |
| C14 | `run solver / test the_sink_receives_everything_in_instant_order ... ok` | pass |
| C15 | `run solver / test records_of_an_undone_instant_do_not_reach_the_sink ... ok` | pass |
| C16 | `run solver / test a_false_check_refuses_a_set ... ok` | pass |
| C17 | `run solver / test reshape_is_refused_in_a_transient_and_rebinds_between_analyses ... ok` | pass |
| C18 | `run solver / test a_scheduled_host_write_lands_and_restarts_small ... ok` | pass |
| C19 | `run solver / test globals_hold_the_session_values ... ok` | pass |
| C20 | `run solver / test sensitivity_uses_declared_partials_and_falls_back_to_a_finite_difference ... ok` | pass |
| C21 | `run drivers / test divider_reads_the_analytic_ratio_on_devices ... ok` | pass |
| C21 | `run drivers / test rc_step_reads_one_minus_exp_on_devices ... ok` | pass |
| C21 | `run drivers / test an_rlc_peak_matches_the_baseline_on_devices ... ok` | pass |
| C21 | `run drivers / test a_resistor_divider_has_its_thermal_noise_on_devices ... ok` | pass |
| C21 | `run drivers / test active_limiter_vetoes_newton_convergence ... ok` | pass |
| C21 | `run drivers / test gmin_stepping_reaches_a_device_through_the_ambient_input ... ok` | pass |
| C21 | `run drivers / test source_stepping_scales_sources_through_the_ambient_input ... ok` | pass |
| C22 | `run crossings / test a_cap_watch_bounds_the_next_step ... ok` | pass |
| C22 | `run crossings / test a_fired_crossing_is_a_commit_at_the_landing ... ok` | pass |
| C23 | `a=$(mktemp); b=$(mktemp); git show 98b30ad6:crates/piperine-solver/tests/parity_baseline.rs / grep -E 'abs\(\)` | **fail** |
| C24 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C25 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C26 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C27 | `run solver / test every_device_function_passes_the_partials_verifier ... ok` | pass |
| C27 | `run partials / test its_devices_pass_the_partials_verifier ... ok` | pass |
| C27 | `run partials / test every_device_of_the_crate_is_in_the_list ... ok` | pass |
| C27 | `run partials / test its_devices_pass_the_partials_verifier ... ok` | pass |
| C27 | `o=$(cargo test -p piperine-solver 2>&1); n=$(printf '%s\n' "$o" / grep -cE '^test ([A-Za-z0-9_]+::)*its_device` | **fail** |
| C28 | `run guards / test analog_sources_name_no_digital_type ... ok` | pass |
| C29 | `run guards / test digital_sources_name_no_analog_type ... ok` | pass |
| C30 | `cargo test -p piperine-abi -p piperine-analog-solver -p piperine-digital-solver -p piperine-solver` | pass |
| Build | `cargo build -p piperine-abi --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-analog-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-digital-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo build -p piperine-solver --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run solver` - exit 0

```
test crates/piperine-solver/src/prelude.rs - prelude (line 7) ... ignored

test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.10s; merged doctests compilation took 0.10s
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

`Run abi_devices` - exit 0

```
test abi_devices::every_hand_written_device_lives_in_the_fixtures_crate ... ok
test abi_tran::a_rejected_stage_restores_the_term_history ... ok
test abi_tran::a_stop_on_the_tick_grid_ends_on_its_own_step ... ok
test abi_tran::a_continuous_initial_value_starts_newton_and_is_held_through_the_operating_point ... ok
test abi_tran::a_stop_off_the_tick_grid_is_reached_once_by_an_integrating_step ... ok
test abi_tran::rc_step_reads_one_minus_exp_on_devices ... ok
test abi_tran::the_step_after_a_jump_is_capped_at_a_tenth_of_the_last ... ok
test abi_tran::the_transient_driver_iterates_with_the_plans_strategy ... ok
test abi_tran::two_jumps_in_one_restart_step_restart_from_the_later ... ok
test abi_tran::the_stop_is_reached_bit_exactly_and_recorded_once ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/abi_devices/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
```

`Run drivers` - exit 0

```
test landing_rule::the_declared_rule_lands_on_every_clock_edge_and_the_observable_rule_on_the_input_changes ... ok
test transient_reentry::the_reentry_state_holds_the_newton_history_and_the_controller ... ok
test landing_rule::the_open_loop_fixture_gives_the_same_observations_in_both_rules ... ok
test landing_rule::the_counter_counts_every_edge_in_both_rules ... ok
test transient_reentry::reentry_from_any_captured_step_matches_the_continuous_run ... ok
test jump_step::a_jump_step_within_the_tolerance_is_not_retaken ... ok
test jump_retake::a_retaken_step_is_never_rejected_by_the_jump_estimate_whatever_the_time_constant ... ok
test transient_reentry::a_reentry_from_every_recorded_step_continues_bit_for_bit ... ok
test transient_reentry::the_default_reentry_keeps_every_step_state ... ok

test result: ok. 114 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.56s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/abi_devices/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run crossings` - exit 0

```
test protocol_crossings::a_reaction_reads_the_accepted_solution ... ok
test protocol_crossings::a_ramp_lands_within_ttol_plus_one_tick ... ok
test protocol_crossings::the_session_ttol_applies_to_a_watch_without_a_ttol_pin ... ok
test protocol_crossings::crossings_on_one_tick_fire_together ... ok
test protocol_crossings::a_sine_crossing_is_located ... ok
test protocol_crossings::a_fired_crossing_is_a_commit_at_the_landing ... ok
test protocol_crossings::steps_of_a_few_ticks_grow_back ... ok
test protocol_crossings::a_watch_without_an_etol_pin_takes_the_potential_abstol ... ok
test protocol_crossings::a_cap_watch_bounds_the_next_step ... ok
test protocol_crossings::a_landing_costs_a_few_steps_not_a_regrowth ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 60 filtered out; finished in 0.08s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.29s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run partials` - exit 0

```
running 4 tests
test a_row_takes_its_label_from_its_type ... ok
test a_check_of_another_module_does_not_count - should panic ... ok
test every_device_of_the_crate_is_in_the_list ... ok
test its_devices_pass_the_partials_verifier ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/partials.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-device-fixtures/3bde08dab589f177/out/partials-3bde08dab589f177)
```

`Run guards` - exit 0

```
running 8 tests
test crate_boundaries::abi_crate_is_a_leaf ... ok
test crate_boundaries::the_manifest_scan_reads_table_form_dependencies ... ok
test crate_boundaries::the_three_solver_crates_exist ... ok
test crate_boundaries::owner_depends_on_the_abi_and_both_sub_solvers_only ... ok
test crate_boundaries::sub_solvers_depend_on_the_abi_crate_only ... ok
test crate_boundaries::each_sub_solver_holds_its_modules ... ok
test crate_boundaries::analog_sources_name_no_digital_type ... ok
test crate_boundaries::digital_sources_name_no_analog_type ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/boundaries/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`grep -q 'test transient_takes_the_same_steps_on_both_contracts ... ok' .specs/features/solver-abi-integration/` - exit 1

```
(no output)
```

`a=$(mktemp); b=$(mktemp); git show 98b30ad6:crates/piperine-solver/tests/parity_baseline.rs / grep -E 'abs\(\)` - exit 1

```
2c2
<     assert!((vd - 0.629_146_879_798_922_5).abs() < 1e-12, "vd = {vd}");
---
>     assert!((vd - 0.629_146_859_019_214_7).abs() < 1e-12, "vd = {vd}");
4,5c4,5
<     assert!((v_last - (-0.450_485_695_268_389)).abs() < 1e-9, "v_last = {v_last}");
<     assert_eq!(res.len(), 161, "step count = {}", res.len());
---
>     assert!((v_last - (-0.450_486_166_452_110_26)).abs() < 1e-9, "v_last = {v_last}");
>     assert_eq!(res.len(), 259, "step count = {}", res.len());
```

`o=$(cargo test -p piperine-solver 2>&1); n=$(printf '%s\n' "$o" / grep -cE '^test ([A-Za-z0-9_]+::)*its_device` - exit 1

```
0 of 0 declarations
```

`cargo test -p piperine-abi -p piperine-analog-solver -p piperine-digital-solver -p piperine-solver` - exit 0

```
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/484e61a6a9367b1d/out/boundary-484e61a6a9367b1d)
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/f54932f3f1128e8b/out/engine-f54932f3f1128e8b)
     Running tests/plan/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/2edb6d7f193a872a/out/plan-2edb6d7f193a872a)
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/1bf425ea7d876ae6/out/piperine_solver-1bf425ea7d876ae6)
     Running tests/abi_devices/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
     Running tests/analyses/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/47af3454c89e5e47/out/analyses-47af3454c89e5e47)
     Running tests/context_init.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/d683e3b3e9fac8b4/out/context_init-d683e3b3e9fac8b4)
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6b69bbc5a853fd45/out/host-6b69bbc5a853fd45)
     Running tests/parity_baseline.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
   Doc-tests piperine_abi
   Doc-tests piperine_analog_solver
   Doc-tests piperine_digital_solver
   Doc-tests piperine_solver
```
