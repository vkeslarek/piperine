# MCU co-simulation (`mcu-cosim`) verification

**Verdict**: PASS (seven findings, each closed by a commit; `proofs.md` green at the closing `HEAD`)
**Proofs**: `proofs.md` at `da4270944` (83 pass, 0 fail, tree clean)
**Verifier**: independent sub-agent (author != verifier): T51, an Opus agent that wrote no task of this feature
**Range**: `origin/feature/mcu-cosim` at `664108c02` (after T49 and its follow-ups), closed at `da4270944`

The three questions were asked of each check's test: would it fail if the claim were false; are there
examples nobody named; is any assertion looser than its criterion. The answers were tested, not argued:
each "would it fail" doubt was settled by a mutation of the code under test, run and reverted (never
committed), and each own example was run at `HEAD` as a throwaway test.

- **Mutations run.** Four, each against the code under test.
  - The stop filter of `ExternalDelivery` switched off: C53's test and the records test still passed (F1).
  - The device's `*run = None` at a new analysis replaced by a leak: C37's test still passed (F2).
  - `end_pwm` taken out of the PWM arm of the reaction: `pwm_edges_are_committed_up_to_the_next_wake` failed. It holds.
  - After the fixes, the F1 and F2 tests were run against their mutations: each fails.
- **Own examples.**
  - `vss` at 0.5 V for the ADC and the DAC. The code is right, but C44 and C45 did not hold it (F4).
  - The DAC 20 ns after a write (F3).
  - The `where` codes of `GenericMcu`: all `E0317`, but C39 accepted any code (F5).
  - An interface with a port fewer, and with two ports swapped: both refused correctly, but untested (F6).
  - The cost boundary of exactly one tick: accepted. It is held by the coarse run of `delay_returns_at_t_plus_d_rounded_up`.
- **Not a finding.** The detached busy threads of `mcu_spin` until the test binary exits are recorded under A7.
- **Not judged.** The PARA REVISÃO marks stay by the user's ruling: T50 moved to `mcu-toolkit`.

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `extern_cosim::link_path_resolves_against_the_declaring_directory`; `external_body::external_body_round_trips_through_print_and_parse`; `cosim::library_opens_when_the_session_opens` | yes - relative, absolute and `..` paths pinned exactly; the open itself is held by C4's session test (a missing file fails `open`, not `run`) |
| C2 | `external_library::single_device_type_binds_without_model` | yes - the one device type `mcu_io` and the content-addressed copy, by hash and mode |
| C3 | `external_library::model_names_the_device_type` | yes - `layout_differs` picked out of 11 |
| C4 | `external_library::each_open_failure_is_e0372_with_path_and_cause`; `extern_cosim::missing_link_is_e0372`; `cosim::open_failure_is_a_coded_failure_at_the_extern_line` | yes - every cause of EXT-04, each with module, origin line and resolved path asserted in `LinkedDesign::cause` |
| C5 | `descriptor_check::port_difference_is_e0373_naming_the_port`; `direction_difference_is_e0373`; `shape::interface::mcu_io_interface_shape` | yes after F6 - was fewer-ports only, no order case |
| C6 | `descriptor_check::listed_param_difference_is_e0373` | yes - name and layout, exact text (run since F7) |
| C7 | `descriptor_check::reaction_without_irreversible_is_e0373`; `continuous_port_is_e0373` | yes - exact text (run since F7) |
| C8 | `types_modules::extern_cosim::port_kind_outside_the_abi_is_e0374` | yes - node, resolved carrier, bundle leaf, nested array; undirected is E0310 by §8.1.5 |
| C9 | `pom::extern_abi::unknown_abi_string_is_e0371` | yes - span exact, `"Cosim"` (case) refused, `"osdi"`/`"cosim"` not |
| C10 | `refusals::extern_osdi_module_is_refused_by_name` | yes - message, ledger owner, and only the osdi module refused |
| C11 | `circuit::external::every_listed_param_reaches_the_instance` | yes - exact `given` list: bound value and default both passed, nothing else |
| C12 | `external_library::rebuilt_file_loads_anew` | yes - new bytes, new copy, new device list; the first library unchanged |
| C13 | `commands::cosim::run_shows_the_records_of_a_cosim_design` | yes - exact CLI lines |
| C14 | `circuit::external::cosim_instance_is_never_fused` | yes - left out as `External` with and without a plan; neighbours fuse |
| C15 | `firmware::tests::export_returns_one_device_type` | yes |
| C16 | `generic_mcu::firmware_library_binds_as_mcu_io` | yes - drive changes at exact ticks through `GenericMcu` |
| C17 | `timing::setup_once_then_loop_until_the_end`; `mcu_cosim::firmware_runs_through_session` | yes - one `setup` line then every pass at its tick to the end |
| C18 | `mcu::tests::handles_implement_the_embedded_hal_traits` | yes - the handles go through functions generic over the traits; every effect pinned |
| C19 | `cargo build -p piperine-mcu --no-default-features` | yes - the crate is `no_std` without `std` (asserted by C20's guard) and builds |
| C20 | `crate_boundaries::piperine_mcu_without_simulator_depends_on_embedded_hal_alone` | yes - with planted manifests proving the reader |
| C21 | `serial::tests::writeln_prints_one_line` | yes - partial writes, two handles, empty line, unended text |
| C22 | `mcu::tests::taking_a_channel_twice_or_out_of_range_panics_naming_it` | yes - ten cases, exact messages |
| C23 | `timing::firmware_time_starts_at_zero_in_resolution_ticks` | yes |
| C24 | `timing::a_call_acts_at_t_and_returns_at_t_plus_call_cost` | yes |
| C25 | `timing::delay_returns_at_t_plus_d_rounded_up` | yes - also a 4 ns tick where both round up |
| C26 | `timing::next_loop_starts_at_loop_cost_after_return` | yes |
| C27 | `lifecycle::cost_under_one_tick_faults_naming_param_and_resolution` | yes - both params; exactly one tick is accepted (C25's coarse run) |
| C28 | `timing::an_output_lands_at_its_firmware_time_ahead_of_the_solver` | yes - a commit made at 0 due at 36 |
| C29 | `timing::digital_read_sees_the_level_of_its_microstep` | yes - an edge at the read's own instant |
| C30 | `generic_mcu::adc_read_returns_the_code_of_the_accepted_solution` | yes - an RC moving between reads, each code against the table row at the read |
| C31 | `timing::run_ahead_is_bounded_by_lookahead` | yes - with no bound the firmware runs to the end in one reaction and the bound fails |
| C32 | `link::tests::firmware_runs_only_between_resume_and_yield` | yes |
| C33 | `mcu_cosim::two_runs_are_bit_identical` | yes - every cell by `Debug` (round-trip exact) and the records |
| C34 | `lifecycle::each_transient_restarts_from_setup` | yes |
| C35 | `lifecycle::non_transient_analysis_holds_initial_outputs` | yes - before and after a transient |
| C36 | `shape::tests::run_reaction_is_irreversible` | yes |
| C37 | `link::tests::stop_unwinds_and_joins_the_thread`; `lifecycle::a_new_analysis_or_the_end_of_the_session_stops_and_joins_the_earlier_thread` | yes after F2 - was the link's drop alone |
| C38 | `std::mcu::generic_mcu_has_the_ports_and_firmware_param` | yes |
| C39 | `std::mcu::generic_mcu_params_and_where_clauses` | yes after F5 - was "any diagnostic" |
| C40 | `generic_mcu::driven_gpio_is_vdd_or_zero_behind_ron` | yes - both levels to 1e-9 against the node formula |
| C41 | `generic_mcu::released_gpio_draws_only_its_pull` | yes - a pulled pad and a never-taken pad |
| C42 | `generic_mcu::pull_up_and_down_are_rpull_to_vdd_and_vss` | yes - `vss` at 0.5 V separates `vss` from ground |
| C43 | `generic_mcu::gpio_read_thresholds_with_hysteresis_and_x_is_unknown`; `mcu::tests::unknown_level_reads_as_pin_error_unknown` | yes - both thresholds to 1 ns; X and Z code 2, read as `PinError::Unknown` |
| C44 | `generic_mcu::adc_code_follows_the_quantize_formula` | yes after F4 - `vss` was 0 V only |
| C45 | `generic_mcu::dac_is_a_source_behind_rdac` | yes after F3 and F4 - `tr` was "below at the write", `vss` 0 V only |
| C46 | `channels::tests::dac_code_above_range_is_out_of_range_and_changes_nothing` | yes - no effect and no time (the next call at 10) |
| C47 | `pwm::tests::edges_at_k_over_f_and_duty_until_next_write`; `timing::pwm_edges_are_committed_up_to_the_next_wake` | yes - a non-integer period; the device test fails when `end_pwm` is removed |
| C48 | `pwm::tests::duty_zero_or_full_holds_a_level` | yes |
| C49 | `generic_mcu::flex_pin_switches_at_the_call_instant` | yes |
| C50 | `extern_records::serial_line_is_a_text_record_at_its_time` | yes |
| C51 | `serial::tests::long_line_splits_into_256_byte_records_at_char_boundary` | yes - a two-byte character across byte 256 |
| C52 | `commands::cosim::run_prints_serial_time_and_text` | yes |
| C53 | `mcu_cosim::record_after_stop_time_is_not_delivered` | yes after F1 - passed with the stop filter switched off |
| C54 | `cosim::firmware_panic_fails_with_path_time_and_message` | yes |
| C55 | `cosim::spinning_firmware_trips_the_watchdog` | yes - source, numeric and text request values; elapsed under 10 s |
| C56 | `cosim::abort_build_faults_at_create` | yes |
| C57 | `cosim::stale_abi_revision_is_e0372_naming_both`; `revision::revision_is_held_to_the_abi_sources` | yes |
| C58 | `cosim::host_set_of_a_core_param_is_e0803` | yes - before the run and at 1 ms |
| C59 | `grep` L33 in `GAPS.md` | yes |
| C60 | `grep` in `docs/spec/` | yes - a text check, judged with the PARA REVISÃO marks the user kept (T50 moved) |
| C61 | `grep` in `docs/abi/` | yes - as C60 |
| C62 | `crate_boundaries::piperine_mcu_depends_on_the_abi_and_embedded_hal_only`; `no_core_crate_depends_on_piperine_mcu` | yes |
| C63 | `lifecycle::two_instances_run_their_own_threads` | yes - thread ids differ, counts independent |
| C64 | `timing::setup_without_hal_call_starts_loop_at_loop_cost` | yes |
| C65 | `pwm::tests::later_plain_write_wins_from_its_instant` | yes - at the generator; from the HAL, a PWM pad takes no plain write (FW-08), and the duty rewrite path is held by C47's device test |
| C66 | `generic_mcu::adc_read_and_edge_at_one_instant_follow_the_microstep` | yes - same tick, the read keeps the old code, two runs agree |
| C67 | `lifecycle::non_finite_or_non_positive_param_faults_naming_it` | yes - 4 params × 5 values |
| C68 | `lifecycle::a_resolution_with_no_exact_ratio_faults_naming_the_unit` | yes |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F1. C53's test passes with the stop filter off | With `ExternalDelivery::record`'s `due > stop` test switched off, `record_after_stop_time_is_not_delivered` and `serial_line_is_a_text_record_at_its_time` both pass. The reader makes each line only 1 µs before it is due, and no line falls on both sides of the 10 ms stop | A second run stops half-way between pass 9's ADC read, where its line is made, and the line's due instant. It expects 9 lines. Against the mutation it fails with 10 | `2a1647be0` - C53 |
| F2. C37's new-analysis half had no test that fails | With `*run = None` at `start` replaced by a leak, `stop_unwinds_and_joins_the_thread` (a `FirmwareLink` drop) and `each_transient_restarts_from_setup` both pass | A device test counts the drops of a firmware value across transient, op, transient and the bench's drop: 0, 1, 1, 2. Against the mutation it fails at 1 | `46aba0f23` - C37 (new proof line) |
| F3. C45 held "moving in `tr`" as "below its final value at the write" | `generic_mcu.rs` `at_write < wanted`: a DAC slewing over 100 µs passes | The pin is also asserted at the formula 20 ns after each write | `7898944f7` - C45 |
| F4. C44 and C45 ran with `vss` at 0 V only | PIN-07 fixes `v(adc[k], vss)` and PIN-08 a source relative to `vss`, so a converter against ground passes. The own example at `vss` = 0.5 V gives 911, not 1531, so the code is right | Each test adds a run with `vss` at 0.5 V | `79eeff8e5` - C44, C45 |
| F5. C39 accepted any diagnostic as "refused by the `where` clause" | `assert!(!codes.is_empty())`. A probe shows each of the eight cases is `["E0317"]` | Assert `["E0317"]`; also accept `dac_bits: 1` | `299a8351a` - C39 |
| F6. C5 held "number" on one side and "order" not at all | Only `PortCount` (a port fewer on the device) was tested | Interface with a port fewer: "has port 8 `dac_bits` that the interface lacks". `level` before `pull`: "commits port 1 `io.level`, an `in` port". Both pinned | `f69273e56` - C5 |
| F7. The Run line of C5 to C7 selected none of their tests | The first `check_proofs.py` run at `79eeff8e5` said "no test ran" for five proofs. `--test compile external` filters out every `descriptor_check::` test | The run passes the two filters `external` and `descriptor_check` | `da4270944` - C5, C6, C7 |

## Observations (not findings)

- **Suite census re-pinned (`c25ba4418`).** The fixes add test lines and one `piperine-mcu` test. The suite guard holds
  the after table of `.specs/features/code-clarity/suite-report.md` to the census, so the rows were re-pinned exactly.

- **Untested branch in `DescriptorCheck`.** No test reaches the "has no port at position k" branch (a gap in the
  descriptor's port positions) or the event-pin branch. To reach them, the fixture needs a new device. The branches
  read right.
- **C1's session test.** It holds the link and a run, not the moment of the open. The moment of the open is held by
  C4's session test.
