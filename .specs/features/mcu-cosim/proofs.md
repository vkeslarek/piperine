# mcu-cosim proofs

**HEAD**: da4270944
**Tree**: clean
**Shell**: /bin/sh
**Result**: 83 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run lang-elab-structure / link_path_resolves_against_the_declaring_directory ... ok` | pass |
| C1 | `run ir-model / external_body_round_trips_through_print_and_parse ... ok` | pass |
| C1 | `run api-cosim / library_opens_when_the_session_opens ... ok` | pass |
| C2 | `run transpile-compile / single_device_type_binds_without_model ... ok` | pass |
| C3 | `run transpile-compile / model_names_the_device_type ... ok` | pass |
| C4 | `run transpile-compile / each_open_failure_is_e0372_with_path_and_cause ... ok` | pass |
| C4 | `run lang-elab-structure / missing_link_is_e0372 ... ok` | pass |
| C4 | `run api-cosim / open_failure_is_a_coded_failure_at_the_extern_line ... ok` | pass |
| C5 | `run plan-shape / mcu_io_interface_shape ... ok` | pass |
| C5 | `run transpile-compile / port_difference_is_e0373_naming_the_port ... ok` | pass |
| C5 | `run transpile-compile / direction_difference_is_e0373 ... ok` | pass |
| C6 | `run transpile-compile / listed_param_difference_is_e0373 ... ok` | pass |
| C7 | `run transpile-compile / reaction_without_irreversible_is_e0373 ... ok` | pass |
| C7 | `run transpile-compile / continuous_port_is_e0373 ... ok` | pass |
| C8 | `run lang-types-modules / port_kind_outside_the_abi_is_e0374 ... ok` | pass |
| C9 | `run lang-pom / unknown_abi_string_is_e0371 ... ok` | pass |
| C10 | `run lang-refusals / extern_osdi_module_is_refused_by_name ... ok` | pass |
| C11 | `run plan-circuit / every_listed_param_reaches_the_instance ... ok` | pass |
| C12 | `run transpile-compile / rebuilt_file_loads_anew ... ok` | pass |
| C13 | `run cli-commands / run_shows_the_records_of_a_cosim_design ... ok` | pass |
| C14 | `run plan-circuit / cosim_instance_is_never_fused ... ok` | pass |
| C15 | `run mcu / export_returns_one_device_type ... ok` | pass |
| C16 | `run api-mcu / firmware_library_binds_as_mcu_io ... ok` | pass |
| C17 | `run mcu / setup_once_then_loop_until_the_end ... ok` | pass |
| C17 | `run integrated / firmware_runs_through_session ... ok` | pass |
| C18 | `run mcu / handles_implement_the_embedded_hal_traits ... ok` | pass |
| C19 | `run mcu-nostd / Finished` | pass |
| C20 | `run guards-boundaries / piperine_mcu_without_simulator_depends_on_embedded_hal_alone ... ok` | pass |
| C21 | `run mcu / writeln_prints_one_line ... ok` | pass |
| C22 | `run mcu / taking_a_channel_twice_or_out_of_range_panics_naming_it ... ok` | pass |
| C23 | `run mcu / firmware_time_starts_at_zero_in_resolution_ticks ... ok` | pass |
| C24 | `run mcu / a_call_acts_at_t_and_returns_at_t_plus_call_cost ... ok` | pass |
| C25 | `run mcu / delay_returns_at_t_plus_d_rounded_up ... ok` | pass |
| C26 | `run mcu / next_loop_starts_at_loop_cost_after_return ... ok` | pass |
| C27 | `run mcu / cost_under_one_tick_faults_naming_param_and_resolution ... ok` | pass |
| C28 | `run mcu / an_output_lands_at_its_firmware_time_ahead_of_the_solver ... ok` | pass |
| C29 | `run mcu / digital_read_sees_the_level_of_its_microstep ... ok` | pass |
| C30 | `run api-mcu / adc_read_returns_the_code_of_the_accepted_solution ... ok` | pass |
| C31 | `run mcu / run_ahead_is_bounded_by_lookahead ... ok` | pass |
| C32 | `run mcu / firmware_runs_only_between_resume_and_yield ... ok` | pass |
| C33 | `run integrated / two_runs_are_bit_identical ... ok` | pass |
| C34 | `run mcu / each_transient_restarts_from_setup ... ok` | pass |
| C35 | `run mcu / non_transient_analysis_holds_initial_outputs ... ok` | pass |
| C36 | `run mcu / run_reaction_is_irreversible ... ok` | pass |
| C37 | `run mcu / stop_unwinds_and_joins_the_thread ... ok` | pass |
| C37 | `run mcu / a_new_analysis_or_the_end_of_the_session_stops_and_joins_the_earlier_thread ... ok` | pass |
| C38 | `run lang-std / generic_mcu_has_the_ports_and_firmware_param ... ok` | pass |
| C39 | `run lang-std / generic_mcu_params_and_where_clauses ... ok` | pass |
| C40 | `run api-mcu / driven_gpio_is_vdd_or_zero_behind_ron ... ok` | pass |
| C41 | `run api-mcu / released_gpio_draws_only_its_pull ... ok` | pass |
| C42 | `run api-mcu / pull_up_and_down_are_rpull_to_vdd_and_vss ... ok` | pass |
| C43 | `run api-mcu / gpio_read_thresholds_with_hysteresis_and_x_is_unknown ... ok` | pass |
| C43 | `run mcu / unknown_level_reads_as_pin_error_unknown ... ok` | pass |
| C44 | `run api-mcu / adc_code_follows_the_quantize_formula ... ok` | pass |
| C45 | `run api-mcu / dac_is_a_source_behind_rdac ... ok` | pass |
| C46 | `run mcu / dac_code_above_range_is_out_of_range_and_changes_nothing ... ok` | pass |
| C47 | `run mcu / edges_at_k_over_f_and_duty_until_next_write ... ok` | pass |
| C47 | `run mcu / pwm_edges_are_committed_up_to_the_next_wake ... ok` | pass |
| C48 | `run mcu / duty_zero_or_full_holds_a_level ... ok` | pass |
| C49 | `run api-mcu / flex_pin_switches_at_the_call_instant ... ok` | pass |
| C50 | `run api-records / serial_line_is_a_text_record_at_its_time ... ok` | pass |
| C51 | `run mcu / long_line_splits_into_256_byte_records_at_char_boundary ... ok` | pass |
| C52 | `run cli-commands / run_prints_serial_time_and_text ... ok` | pass |
| C53 | `run integrated / record_after_stop_time_is_not_delivered ... ok` | pass |
| C54 | `run api-cosim / firmware_panic_fails_with_path_time_and_message ... ok` | pass |
| C55 | `run api-cosim / spinning_firmware_trips_the_watchdog ... ok` | pass |
| C56 | `run api-cosim / abort_build_faults_at_create ... ok` | pass |
| C57 | `run api-cosim / stale_abi_revision_is_e0372_naming_both ... ok` | pass |
| C57 | `run abi-contract / revision_is_held_to_the_abi_sources ... ok` | pass |
| C58 | `run api-cosim / host_set_of_a_core_param_is_e0803 ... ok` | pass |
| C59 | `grep -Eq '^\/ L33 \/ .extern "osdi". modules' GAPS.md && ! grep -Eq '^\/ L33 \/.*cosim' GAPS.md` | pass |
| C60 | `grep -q 'IRREVERSIBLE' docs/spec/part_iii_structure.md && grep -q '22.14' docs/spec/part_vii_stdlib.md && grep` | pass |
| C61 | `grep -q 'TEXT' docs/abi/part_i_packaging.md && grep -q 'piperine-abi r' docs/abi/part_iv_conformance.md` | pass |
| C62 | `run guards-boundaries / piperine_mcu_depends_on_the_abi_and_embedded_hal_only ... ok` | pass |
| C62 | `run guards-boundaries / no_core_crate_depends_on_piperine_mcu ... ok` | pass |
| C63 | `run mcu / two_instances_run_their_own_threads ... ok` | pass |
| C64 | `run mcu / setup_without_hal_call_starts_loop_at_loop_cost ... ok` | pass |
| C65 | `run mcu / later_plain_write_wins_from_its_instant ... ok` | pass |
| C66 | `run api-mcu / adc_read_and_edge_at_one_instant_follow_the_microstep ... ok` | pass |
| C67 | `run mcu / non_finite_or_non_positive_param_faults_naming_it ... ok` | pass |
| C68 | `run mcu / a_resolution_with_no_exact_ratio_faults_naming_the_unit ... ok` | pass |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite` | pass |

## Output

`Run lang-elab-structure` - exit 0

```
running 4 tests
test extern_cosim::link_path_resolves_against_the_declaring_directory ... ok
test extern_cosim::listed_params_are_lowered_with_their_defaults ... ok
test extern_cosim::bundle_port_flattens_in_field_order ... ok
test extern_cosim::missing_link_is_e0372 ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 227 filtered out; finished in 0.76s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/elab_structure/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-language/82db16e25dc8fa57/out/elab_structure-82db16e25dc8fa57)
```

`Run ir-model` - exit 0

```
running 2 tests
test external_body::check_refuses_an_external_body_with_behavior_nodes_or_children ... ok
test external_body::external_body_round_trips_through_print_and_parse ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 178 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/model/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-ir/2f9e3f7ae4a9b174/out/model-2f9e3f7ae4a9b174)
```

`Run api-cosim` - exit 0

```
test cosim::stale_abi_revision_is_e0372_naming_both ... ok
test cosim::open_failure_is_a_coded_failure_at_the_extern_line ... ok
test cosim::spinning_firmware_trips_the_watchdog ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 199 filtered out; finished in 2.61s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/session/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-api/3b7f39435b770648/out/session-3b7f39435b770648)

thread 'mcu:piperine_mcu_fixtures::firmwares::PanicAtPass' (3511553) panicked at crates/piperine-mcu-fixtures/src/firmwares.rs:185:13:
the fixture firmware panics in pass 2
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
piperine-mcu: the firmware thread `mcu:piperine_mcu_fixtures::firmwares::Spinner` made no HAL call within the watchdog; it is detached and runs until the process exits
piperine-mcu: the firmware thread `mcu:piperine_mcu_fixtures::firmwares::Spinner` made no HAL call within the watchdog; it is detached and runs until the process exits
piperine-mcu: the firmware thread `mcu:piperine_mcu_fixtures::firmwares::Spinner` made no HAL call within the watchdog; it is detached and runs until the process exits
```

`Run transpile-compile` - exit 0

```
test descriptor_check::direction_difference_is_e0373 ... ok
test descriptor_check::reaction_without_irreversible_is_e0373 ... ok
test descriptor_check::listed_param_difference_is_e0373 ... ok
test external_library::external_instance_binds_to_the_library_device ... ok
test external_library::model_names_the_device_type ... ok
test descriptor_check::port_difference_is_e0373_naming_the_port ... ok
test external_library::each_open_failure_is_e0372_with_path_and_cause ... ok
test external_library::one_library_opens_once_for_two_instances ... ok
test external_library::rebuilt_file_loads_anew ... ok
test external_library::single_device_type_binds_without_model ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 65 filtered out; finished in 1.91s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/compile/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-transpile/63d71ade9295cae9/out/compile-63d71ade9295cae9)
```

`Run plan-shape` - exit 0

```
running 1 test
test interface::mcu_io_interface_shape ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 79 filtered out; finished in 0.13s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/shape/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-plan/b615fed0fc1f2e50/out/shape-b615fed0fc1f2e50)
```

`Run lang-types-modules` - exit 0

```
running 2 tests
test extern_cosim::bundle_of_directed_discrete_leaves_is_accepted ... ok
test extern_cosim::port_kind_outside_the_abi_is_e0374 ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 97 filtered out; finished in 0.56s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/types_modules/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-language/9dd8ab32378f5e17/out/types_modules-9dd8ab32378f5e17)
```

`Run lang-pom` - exit 0

```
running 2 tests
test resolve::extern_abi_fn_is_not_intrinsic ... ok
test extern_abi::unknown_abi_string_is_e0371 ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 314 filtered out; finished in 0.22s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/pom/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-language/f9687b0b73e47d87/out/pom-f9687b0b73e47d87)
```

`Run lang-refusals` - exit 0

```
running 1 test
test extern_osdi_module_is_refused_by_name ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.11s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/refusals.rs (/var/tmp/target-mcu-t51/debug/build/piperine-language/93818444bb1404b5/out/refusals-93818444bb1404b5)
```

`Run plan-circuit` - exit 0

```
running 2 tests
test external::cosim_instance_is_never_fused ... ok
test external::every_listed_param_reaches_the_instance ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.23s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/circuit/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-plan/502df47f4f76f83f/out/circuit-502df47f4f76f83f)
```

`Run cli-commands` - exit 0

```
running 3 tests
test cosim::run_shows_the_records_of_a_cosim_design ... ok
test cosim::run_prints_serial_time_and_text ... ok
test cosim::a_request_param_reaches_the_core ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 122 filtered out; finished in 0.81s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/commands/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-cli/df0f4297a562150b/out/commands-df0f4297a562150b)
```

`Run mcu` - exit 0

```
test timing::run_ahead_is_bounded_by_lookahead ... ok
test timing::setup_without_hal_call_starts_loop_at_loop_cost ... ok
test timing::device_runs_are_identical ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running unittests src/lib.rs (/var/tmp/target-mcu-t51/debug/build/piperine-mcu/2f9cc0c3903d4aaa/out/piperine_mcu-2f9cc0c3903d4aaa)
     Running tests/device/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-mcu/881a150ff9e04da6/out/device-881a150ff9e04da6)
   Doc-tests piperine_mcu
```

`Run api-mcu` - exit 0

```
test generic_mcu::adc_read_returns_the_code_of_the_accepted_solution ... ok
test generic_mcu::adc_read_and_edge_at_one_instant_follow_the_microstep ... ok
test generic_mcu::driven_gpio_is_vdd_or_zero_behind_ron ... ok
test generic_mcu::dac_is_a_source_behind_rdac ... ok
test generic_mcu::adc_code_follows_the_quantize_formula ... ok
test generic_mcu::firmware_library_binds_as_mcu_io ... ok
test generic_mcu::gpio_read_thresholds_with_hysteresis_and_x_is_unknown ... ok
test generic_mcu::flex_pin_switches_at_the_call_instant ... ok
test generic_mcu::released_gpio_draws_only_its_pull ... ok
test generic_mcu::pull_up_and_down_are_rpull_to_vdd_and_vss ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 198 filtered out; finished in 2.88s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/session/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-api/3b7f39435b770648/out/session-3b7f39435b770648)
```

`Run integrated` - exit 0

```
running 3 tests
test mcu_cosim::firmware_runs_through_session ... ok
test mcu_cosim::two_runs_are_bit_identical ... ok
test mcu_cosim::record_after_stop_time_is_not_delivered ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 1.22s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/integrated/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine/53e52699132139e1/out/integrated-53e52699132139e1)
```

`Run mcu-nostd` - exit 0

```
Finished `dev` profile [unoptimized] target(s) in 0.05s
```

`Run guards-boundaries` - exit 0

```
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok
test workspace_shape::solver_manifest_has_no_in_tree_development_dependency ... ok
test workspace_shape::state_records_the_device_abi_decision ... ok
test workspace_shape::state_records_the_digital_performance_decision ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test workspace_shape::the_device_abi_guard_refuses_a_state_file_without_the_record ... ok
test workspace_shape::the_python_binding_library_stays_optional_behind_the_python_feature ... ok
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test crate_boundaries::the_function_kind_is_decided_in_the_abi_crate ... ok
test inventory_types::no_type_of_the_inventory_is_defined_in_two_crates ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.82s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/boundaries/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`Run lang-std` - exit 0

```
running 2 tests
test mcu::generic_mcu_has_the_ports_and_firmware_param ... ok
test mcu::generic_mcu_params_and_where_clauses ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 123 filtered out; finished in 1.45s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/std/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-language/53517a2bbbf30dc8/out/std-53517a2bbbf30dc8)
```

`Run api-records` - exit 0

```
running 1 test
test extern_records::serial_line_is_a_text_record_at_its_time ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out; finished in 1.12s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/records/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-api/410a396307465f59/out/records-410a396307465f59)
```

`Run abi-contract` - exit 0

```
test validate::an_analog_function_that_reads_an_array_is_refused ... ok
test validate::an_element_on_a_read_that_takes_none_is_refused ... ok
test validate::an_empty_shape_and_the_empty_layout_are_valid ... ok
test validate::the_conditions_of_the_access_table_and_the_two_kinds_of_function_are_enforced ... ok
test validate::the_first_rule_broken_is_the_one_reported ... ok
test validate::two_parameters_of_one_name_are_refused ... ok
test validate::every_case_of_every_rule_is_refused_with_its_rule_entry_and_origin ... ok
test view::the_view_of_each_worked_example_lists_what_its_builder_was_given ... ok
test view::the_frame_lengths_give_one_buffer_per_read_and_write_of_every_fixture_shape ... ok
test validate::every_cell_outside_the_access_table_of_the_specification_is_refused ... ok

test result: ok. 47 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/contract/main.rs (/var/tmp/target-mcu-t51/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
```

`grep -Eq '^\/ L33 \/ .extern "osdi". modules' GAPS.md && ! grep -Eq '^\/ L33 \/.*cosim' GAPS.md` - exit 0

```
(no output)
```

`grep -q 'IRREVERSIBLE' docs/spec/part_iii_structure.md && grep -q '22.14' docs/spec/part_vii_stdlib.md && grep` - exit 0

```
(no output)
```

`grep -q 'TEXT' docs/abi/part_i_packaging.md && grep -q 'piperine-abi r' docs/abi/part_iv_conformance.md` - exit 0

```
(no output)
```
