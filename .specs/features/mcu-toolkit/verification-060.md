# Verification of `v060/mcu-toolkit` joined with 0.5.1

Judged at bd8657273, by an agent that wrote none of it. Nothing was repaired. Machine: 12 threads shared with three lanes, each command held to 3 cores; times are of that machine under load.

| # | Item | Verdict |
| --- | --- | --- |
| 1 | What merged without a conflict | **FAIL**: the conformance suite of 0.5.1 is red (5 tests), and a GAPS number names two entries. Nothing of 0.5.0 or 0.5.1 came back older or was lost |
| 2 | The numbers that moved | **PASS**: step placing, moved by the solver of 0.5.0, not by the edge rule of 0.5.1. The new values are the nearer ones |
| 3 | Live runs, cancel, two chips, panic, spin | **PASS** |
| 4 | Time | **FAIL**: 30 ms of the bench supply take minutes in a release build too |
| 5 | No vendor, no dependency | **PASS** |
| 6 | Done against claimed | 109 of 119 criteria proven, 7 in part, 3 not |
| | The order of records (§19) | The new order is right |

## 1. What merged without a conflict

Against `main` (b064c8bd1), outside the toolkit's own paths:

- No source of `piperine-api`, `-cli`, `-solver`, `-analog-solver`, `-digital-solver`, `-transpile`, `-abi`, `-ir`, `-plan`, `-project` or `-python` differs. In `piperine-language/src`: a type renamed in `parse.rs` and the table of `std` files.
- `content.html` and `inventory.tsv` only gain lines; Part VII differs in §22.15, §22.16 and the lines that name them; no test of `main` outside the old MCU is gone.
- No file equals the merge base where `main` had changed it. Two took the branch's whole text, `firmwares.rs` and `lifecycle.rs`; both for a stated reason.

**F1. The conformance suite is red: 5 tests.** The suite came with 0.5.0, after the branch left, so git saw no conflict, and `join.md` does not speak of it.
`cargo test -p piperine-conformance --no-fail-fast`:

| Test | Why |
| --- | --- |
| `cases::library_2_hold` | `mcu_tr_22_15.msl` and `mcu_vref_22_15.msl` place `GenericMcu`, which is gone: `E0161` where `E0317` is expected |
| `ledger::every_item_of_the_specification_has_a_row` | 49 faults: 9 rows of the old §22.15 whose rules are gone, 40 new rules with no row (§8.5.18, §22.15.1 to §22.15.7, §22.16.1 to §22.16.6) |
| `ledger::every_row_is_fresh_and_proven` | rules 1, 6 and 7 of §22 reworded; row `22.15/2` cites two tests that are gone |
| `abi_ledger::every_paragraph_of_the_abi_is_accounted_for` | ABI §12.7 reworded |
| `inventory::tests::the_specification_holds_the_counted_items` | Part III has 131 items, 130 expected |

**F2. L126 names two gaps.** On `main` it is the write of a param another placement reads (GAPS §4, line 113); the branch's L126 is the Book's Part 5 (line 346), and the rows of `inventory.tsv` point at it. `join.md` says that no L number clashed.

Smaller:

- The changelog of 0.6.0 does not say that `std::mcu::GenericMcu` and the traits `Firmware` and `AnalogInput` of 0.5 are gone: a design or a firmware written for 0.5 stops compiling. The user allowed the change; its reader is not told.
- The comment at `Cargo.toml:68` still names `GenericMcu`.

## 2. The numbers that moved

`i2c_100k` of Book chapter 42, rebuilt from its listings: 1.794689 V and 2.894561e-4 s on the branch before the join (b63ed4b70), 1.794389 V and 2.894566e-4 s after it. Both reproduced.

**Cause.** v0.5.0 with the toolkit's `std` prints the values of the join, and its steps are those of the join: 4646 steps to 0.3 ms, no row different in 7 digits. So 0.5.1 moved nothing. The branch's solver takes 4689. The two agree to step 132 and part at the next, which is 0.478 ns long in one and 0.486 ns in the other: the step is sized differently. Which commit between the branch's base and 0.5.0 did it was not searched.

**Which is nearer.** At 10 ms the wire is on its rise, 0.15 V/us, after hundreds of clock edges that each wait for their own rise, so the error of each edge adds up. Runs to 10 ms:

| Run | SCL at 10 ms | End of the first write |
| --- | --- | --- |
| before the join, default | 1.794882 V | 2.894561e-4 s |
| the join, default | 1.794572 V | 2.894566e-4 s |
| the join, `--reltol 1e-5` | 1.775449 V | 2.894942e-4 s |
| the join, `--max-step` 100, 50, 25 ns | 1.775722, 1.775352, 1.775193 V | 2.894937e-4, 2.894944e-4, 2.894947e-4 s |
| before the join, `--max-step` 50 ns | 1.775354 V | 2.894944e-4 s |

Both solvers go to the same value, near 1.775 V and 2.89495e-4 s. The join is nearer in both, by 0.3 mV of an error of 19 mV and 0.5 ns of 38 ns. The Book prints seven digits of which two are right; the prose ("at 1.8 V", "289 us") stands.

## 3. Live runs and their ends

A host over `piperine-api`, a firmware that blinks a pin with an RC and counts in a `static`, 5 ms. It writes every row, record and count of the solver with all digits.

| Case | Result |
| --- | --- |
| the same run three times in one process | the same bytes; the `static` starts at 0 each time |
| a pause at each record of the serial port | rows, records and solver counts the same |
| a pause every 0.33 ms; a stop at 2 ms, then `continue_to` 5 ms | the same records; 30 and 6 rows more, the steps landing on the pauses. Two such runs are the same |
| cancel from another thread, then go on | rows and records the same |
| cancel, then drop the session | stops within 1 ms |
| two chips of one library | both blink alike, each with its own `static` |
| `isolated: true`, whole, in pieces, cancelled | the same rows and records as in the process; the child is gone |
| a panic at 301 us | fails by name, with the instance and the time |
| a loop with no call | fails at its watchdog by name; isolated, its process is killed |
| Ctrl-C of the program (one chip, two, isolated) | prints what it has, code 130, in 0.04 s |
| Ctrl-C while the firmware spins | ends at the watchdog (10 s by default); a second Ctrl-C ends at once |

After each drop no thread, no child and no copy of the library is left, but for the spinner that is not isolated, whose thread is left as the spec says.

Not new, and worth a decision: the firmware runs up to 1 ms (`lookahead`) ahead of the circuit. A panic at 301 us therefore fails the run at tick 0, and the line the firmware printed at 1 us is never shown, nor any row. 0.5.1 has the same default. For someone looking for a fault it hides the last clue.

`isolated` needs the program `piperine-mcu`, which is built only with its feature `runner`; no release workflow ships it.

## 4. Time

30 ms of the bench supply on the generic chip: **447 s in a release build** (LTO off). The debug build is not the cause: the workspace builds the solver optimized in both profiles, and a debug firmware in the place of a release one takes 1 ms from 12.7 s to 16.5 s (one run each), the rows the same.

- **Not the lockstep.** Of the first 105 s of processor time, the firmware's thread has 1.5 s.
- **The steps are many but have a reason**: 20 577 in the first millisecond, about 100 in each period of 5 us, and 55 749 Newton iterations; 147 rejected.
- **The cost of each step is the fault**: about 0.7 ms. Of 29 samples of the stack 22 are in the analog attempt and 14 in the evaluation of devices. The chip has 64 pads, 16 ADC inputs and 4 DACs, and all are evaluated at each iteration. The supply uses 8 pads.

The same board and firmware on a chip of 24 pads, 5 ADC inputs and 1 DAC (`ChipDescription::generic(24, 5, 1)`), with 20 559 steps and the output the same to 8 digits:

| Chip | 1 ms | 30 ms |
| --- | --- | --- |
| 64 pads | 16.4 s | 447 s |
| 24 pads | 7.1 s | 234 s |

So more than half of the time goes to pads that nothing is wired to, and the rest is still minutes. The branch before the join took 26 s for 1 ms: it is not a regression.

In the suite: `mcu_chip::the_bench_supply_regulates_and_reports` takes **292 s alone**, `the_suite_passes_and_a_missing_jumper_is_named` 52 s, `a_pull_up_too_large_is_the_drivers_error` 40 s, `two_runs_with_every_peripheral_are_bit_identical` 40 s. By the user's rule the first is a bug.

## 5. Vendors and dependencies

- No name of a maker or of a part in `std`, in the sources of the crates or in the examples. What is left is not support for a part: `Architecture::Xtensa`, an instruction set beside four others; the section names `iram` and `rwtext` in `command/size.rs`, which are one maker's linker scripts; and the prose of the Book, known. `GAPS.md` and `ROADMAP.md` name parts as plans.
- `cargo tree -e normal,build`: `piperine`, `-cli`, `-api` and `-transpile` reach no MCU crate. Each has `piperine-mcu-fixtures` as a dev dependency, as in 0.5.1. Only the fixtures, `piperine-mcu-embassy` and the example depend on `piperine-mcu`; `piperine-embedded` has no in-tree dependency. The guards hold this and pass.
- `CLAUDE.md` still describes the `no_std` form of `piperine-mcu` (T72, open and said).

## 6. Done against claimed

69 of 74 tasks is right as a count of tasks. By the 119 criteria of `spec.md`: **109 proven, 7 in part, 3 not**. Every test named in a row marked yes was run here and passed; that each test would fail without its feature was not tried.

`join.md` says that every check names a test in the tree. Five do not: C87, C88, C89, C92 and C107. The allowances of the proof ledger say so.

Three of the spec's success criteria are open: the binary for a real chip, the estimate in the table of limits (the host's bytes are printed, the estimate is 0 for every chip), and the marks. The changelog promises "an estimate of the memory the firmware takes": on the one chip that ships every line has `estimated=0 limit=0`.

**The Book** (`cargo test -p piperine --test book -- mcu inventory`): 38 pass, 4 fail, the four that were told: two by the order of records (`mcu-measure#4`, `mcu-time#9`), one by the digits of item 2 (`mcu-buses#6`), and `no_block_row_is_pending` with seven rows, `mcu-time#10`, `#11` and `mcu-targets#2`, `#4`, `#5`, `#6`, `#9`. The run of `mcu-targets` takes more than 5 minutes, for the reason of item 4.

| Criterion | Proven | By |
| --- | --- | --- |
| KER-01 | yes | `kernel::a_peripheral_of_the_test_runs_beside_the_stock_ones` |
| KER-02 | yes | `clock::tests::every_wait_yields_the_earliest_instant_and_the_union_of_the_pads` |
| KER-03 | yes | `kernel::a_level_is_that_of_the_microstep_of_the_wake` |
| KER-04 | yes | `kernel::a_known_wave_is_committed_ahead_and_wakes_for_nothing` |
| KER-05 | yes | `kernel::an_idle_core_schedules_no_wake_of_its_own` |
| KER-06 | yes | `clock::tests::every_kind_of_call_costs_at_least_one_tick` |
| KER-07 | yes | `mcu_kernel::two_runs_with_every_peripheral_are_bit_identical` |
| KER-08 | yes | `kernel::a_pad_given_to_two_peripherals_names_the_pad_and_both` |
| KER-09 | yes | `kernel::a_call_costs_what_its_kind_costs` |
| KER-10 | yes | `kernel::spend_us_advances_the_firmware_time_and_nothing_else` |
| KER-11 | yes | `link::tests::no_yield_within_watchdog_is_reported` |
| KER-12 | yes | `kernel::an_edge_and_a_wake_of_one_tick_follow_the_microstep` |
| KER-13 | yes | `mcu_kernel::a_transaction_in_flight_at_the_stop_leaves_no_record_after_it` |
| KER-14 | yes | `cosim::stale_abi_revision_is_e0372_naming_both` |
| PAD-01 | yes | `mcu_pins::a_push_pull_pad_is_a_supply_behind_ron_over_its_own_vss` |
| PAD-02 | yes | `mcu_pins::an_open_drain_pad_rises_with_the_rc_of_its_pull_up` |
| PAD-03 | yes | `mcu_pins::a_pull_is_rpull_to_its_rail` |
| PAD-04 | yes | `mcu_pins::the_thresholds_follow_the_supply` |
| PAD-05 | yes | `mcu_pins::an_analog_pad_has_no_digital_input` |
| PAD-06 | yes | `mcu_pins::two_pads_that_fight_are_a_divider_and_a_record_each` |
| PAD-07 | yes | `mcu_pins::two_logic_chips_on_one_net_that_fight_read_unknown` |
| PAD-08 | yes | `gpio::a_level_never_decided_is_the_error_unknown` |
| PAD-09 | yes | `mcu_pins::an_unconnected_pin_is_no_floating_node` |
| HAL-01 | yes | `coverage::every_trait_has_a_handle_and_a_contract_test` |
| HAL-02 | yes | `buses::a_bus_that_cannot_be_made_names_value_and_resolution` |
| I2C-01 | yes | `buses::an_i2c_transaction_is_the_waveform_of_its_contract` |
| I2C-02 | yes | `buses::a_ten_bit_address_is_two_bytes` |
| I2C-03 | yes | `buses::a_missing_acknowledge_names_the_address_or_the_data` |
| I2C-04 | yes | `buses::the_loser_of_an_arbitration_lets_the_bus_go` |
| I2C-05 | yes | `buses::a_stretched_clock_is_waited_for_and_not_polled` |
| I2C-06 | yes | `buses::a_clock_held_low_is_a_bus_error` |
| SPI-01 | yes | `buses::each_spi_mode_clocks_and_samples_at_its_edges` |
| SPI-02 | yes | `buses::a_write_wakes_for_nothing` |
| SPI-03 | yes | `buses::a_device_transaction_deselects_also_after_a_failure` |
| BUS-01 | yes | `mcu_buses::the_wrappers_of_embedded_hal_bus_move_the_same_pads` |
| PWM-01 | yes | `modulators::a_duty_lands_at_the_boundary_and_the_phase_stays` |
| PWM-02 | yes | `modulators::a_complementary_output_has_its_dead_time_on_each_edge` |
| PWM-03 | yes | `modulators::a_duty_of_zero_or_full_schedules_no_edge` |
| ADC-01 | yes | `mcu_converters::a_high_impedance_source_reads_low_by_its_settling_error` |
| ADC-02 | yes | `mcu_converters::the_code_follows_the_formula_over_each_reference` |
| ADC-03 | yes | `mcu_converters::the_noise_is_the_seeds_and_each_channels_own` |
| ADC-04 | yes | `converters::a_triggered_conversion_starts_at_the_tick_of_its_event` |
| ADC-05 | yes | `mcu_converters::the_four_traits_share_one_queue` |
| ADC-06 | yes | `converters::a_channels_sample_time_is_its_own` |
| ADC-07 | yes | `converters::conversions_run_in_the_order_asked` |
| ADC-08 | yes | `mcu_converters::the_dac_is_a_level_behind_its_resistance` |
| ADC-09 | yes | `mcu_converters::a_reference_of_zero_volts_fails_the_run_by_name` |
| IO-01 | yes | `wires::the_uart_speaks_every_serial_trait` |
| IO-02 | yes | `wires::a_byte_is_sampled_at_the_centre_of_its_bits` |
| IO-03 | yes | `wires::each_fault_of_a_frame_is_the_error_of_the_next_read` |
| IO-04 | yes | `wires::an_idle_line_schedules_no_wake` |
| IO-05 | yes | `wires::ends_of_two_baud_rates_report_their_frames` |
| TGT-01 | yes | `mcu_wires::each_far_end_gives_and_takes_its_bytes` |
| TGT-02 | yes | `mcu_wires::a_target_acknowledges_its_address_and_stretches_the_clock` |
| TGT-03 | yes | `mcu_wires::each_monitor_records_what_went_by` |
| TGT-04 | yes | `mcu_wires::a_byte_of_the_host_is_a_frame_on_the_line` |
| TGT-05 | yes | `mcu_buses::a_sensor_that_is_a_firmware_answers_over_both_buses` |
| DRV-01 | yes | `mcu_drivers::a_pull_up_too_large_is_the_drivers_error` |
| INT-01 | yes | `styles::a_handler_runs_at_the_boundary_or_inside_the_wait` |
| INT-02 | yes | `styles::an_armed_edge_makes_every_call_a_meeting_point` |
| INT-03 | yes | `styles::a_critical_section_holds_the_handlers_back_in_order` |
| INT-04 | yes | `mcu_styles::a_panic_in_a_handler_or_a_task_is_the_firmwares` |
| INT-05 | yes | `mcu_styles::a_handler_that_never_returns_names_its_interrupt` |
| ASY-01 | yes | `styles::every_async_trait_runs_on_the_same_handles` |
| ASY-02 | yes | `styles::an_idle_executor_is_in_the_one_wait` |
| ASY-03 | yes | `mcu_styles::an_awaited_edge_wakes_at_its_crossing` |
| ASY-04 | yes | `styles::two_tasks_run_side_by_side` |
| ASY-05 | yes | `an_embassy_task_waits_in_simulated_time` |
| NB-01 | yes | `styles::a_polled_call_would_block_and_costs_a_poll` |
| EPI-01 | yes | `a_type_of_the_original_crates_meets_the_re_exports` |
| EPI-02 | yes | `a_second_chip_implements_every_capability` |
| EPI-03 | yes | `every_configuration_has_a_default_in_real_units` |
| EPI-04 | yes | `refused_build::a_missing_capability_names_the_chip_and_the_trait` |
| EPI-05 | yes | `the_escape_hatch_gives_the_native_peripherals` |
| EPI-06 | yes | `coverage::the_simulated_chip_has_every_capability` |
| EPI-07 | yes | `crate_boundaries::the_embedded_crates_define_and_call_no_macro` |
| EPI-08 | yes | `mcu_styles::a_watchdog_not_fed_starts_the_firmware_again` |
| EPI-09 | yes | `modulators::a_capture_latches_its_tick_and_an_encoder_follows_the_order` |
| LEG-01 | yes | `mcu_drivers::a_driver_of_the_old_line_runs_through_compat` |
| PPW-01 | yes | `modulators::a_leg_is_a_pair_with_its_dead_time_in_both_alignments` |
| PPW-02 | yes | `modulators::the_duty_is_quantised_to_the_counts_of_the_period` |
| PPW-03 | yes | `modulators::a_duty_waits_for_its_update_point` |
| PPW-04 | yes | `modulators::a_break_stops_every_leg_at_its_tick_until_cleared` |
| PPW-05 | yes | `mcu_modulators::a_buck_sampled_at_the_centre_holds_its_set_point` |
| PPW-06 | yes | `modulators::a_power_pwm_that_cannot_be_made_names_the_value` |
| DUO-01 | PARTLY | `mcu_chip::the_bench_supply_regulates_and_reports`; the simulator target alone. The second binary, for a real chip, left |
| DUO-02 | NO | no support crate in the repository (the user's ruling); its test left with it |
| DUO-03 | PARTLY | `mcu_chip::the_bench_supply_builds_for_a_second_chip` (no simulator in its graph) and the conformance fixture, which runs with a description of its own; no support crate has its description half built alone |
| DUO-04 | NO | the test `the_two_command_lines_are_in_the_chapter` left; the chip's line was never tried |
| DUO-05 | yes | `mcu_chip::the_bench_supply_builds_for_a_second_chip` |
| PIN-01 | yes | `the_generic_description_is_a_constant` |
| PIN-02 | PARTLY | the generic half: `the_generic_description_is_a_constant`. No real module |
| PIN-03 | yes | `refused_build::a_pin_without_the_function_stops_the_build_at_its_line` |
| PIN-04 | yes | `what_the_description_lacks_is_an_error_naming_it` |
| PIN-05 | yes | `mcu::the_fields_of_a_package_are_the_pins_of_its_description` |
| PIN-06 | yes | `mcu_kernel::a_chip_that_differs_from_the_description_is_refused_by_name` |
| LIM-01 | yes | `mcu_chip::the_table_of_limits_marks_each_estimate` |
| LIM-02 | PARTLY | `mcu_chip::a_constant_of_one_mebibyte_is_in_the_flash_estimate` holds the host's bytes. `CALIBRATIONS` is empty, so `estimated` is 0 for every architecture: no estimate is made |
| LIM-03 | yes | `mcu_chip::over_the_limit_warns_or_fails_as_asked` |
| LIM-04 | yes | `limits::tests::an_architecture_without_a_factor_is_not_calibrated` |
| LIM-05 | yes | `command::size::tests::the_sections_of_an_elf_are_held_to_the_limits` |
| LIM-06 | yes | `mcu_chip::a_count_or_a_rate_the_chip_lacks_is_refused` |
| CNF-01 | yes | `the_suite_reports_a_line_per_check` |
| CNF-02 | yes | `mcu_chip::the_suite_passes_and_a_missing_jumper_is_named` |
| CNF-03 | yes | `every_jumper_of_the_jig_is_documented` |
| CHIP-01 | yes | `mcu_pins::one_blink_on_two_chips_has_the_levels_and_edges_of_each` |
| CHIP-02 | PARTLY | the generic package: `mcu_chip::the_bench_supply_regulates_and_reports`, `std::mcu::the_fields_of_a_package_are_the_pins_of_its_description`. No real module; the test named left |
| CHIP-03 | yes | `mcu_pins::a_pad_past_the_description_fails_by_name` |
| CHIP-04 | yes | `mcu_kernel::a_brown_out_holds_the_firmware_and_its_return_starts_it_again` |
| CAN-01 | yes | `buses::a_can_frame_of_each_kind_goes_through` |
| CAN-02 | yes | `mcu_buses::the_lower_identifier_wins_and_the_other_retries` |
| CAN-03 | yes | `buses::a_frame_alone_on_the_bus_is_not_acknowledged` |
| CAN-04 | yes | `mcu_wires::a_can_pair_is_dominant_or_recessive` |
| OOP-01 | yes | `mcu_kernel::an_isolated_firmware_runs_in_a_child_process` |
| OOP-02 | yes | `mcu_kernel::an_isolated_spinner_is_killed_and_leaves_no_process` |
| OOP-03 | yes | `mcu_kernel::isolation_changes_no_bit` |
| DOC-01 | NO | no mark is left in `docs/`, but the join took them out; the user answered 2 of the rows of `review.md` (7a, 8a). C117 looks for `pending user`, which no text has: it passes whatever the marks say |
| DOC-02 | PARTLY | every block has a row (`inventory_guard`); GAPS names the listings with no run behind them, and some tests are red (below) |
| DOC-03 | PARTLY | Part VII §22.15 and §22.16 are written and held to the library (`std::excerpts`); their 39 rules have no row in the conformance ledger; the artifacts are not republished |

## The order of records

Rule 8 of §19: within one microstep, by instance path and then in the order written, whatever the streams. `serial`, `reset` and `limits` are written by one instance, the core. Before the join the streams came in the order of their names (ba3ea32df, in 0.5.0, repaired it), so `limits` stood before `reset`. The core writes the reset, then starts the firmware again, whose limits follow; and it takes the limits after the firmware's own output. **Serial and reset before limits is the order written, and is right.** The Book has to follow it.

## To reproduce

- F1: `cargo test -p piperine-conformance --no-fail-fast`. F2: `grep -n L126 GAPS.md`.
- Item 2: listings 1 to 4 of chapter 42 with pull-ups of 100k; `piperine run i2c_100k.msl --top Board --analysis transient --stop 1e-2 --print chip.gpio22 --print-step 5e-3`, then with `--max-step 50e-9`. For v0.5.0, its tree with `std/` and `standard_library.rs` of this branch.
- Item 4: `cargo build --release -p piperine-cli -p bench-supply-sim`, the `#[link]` of `board.msl` turned to the release library, `piperine run board --stop 30e-3 --print vout`. For 24 pads, `Mcu(pad, [pad[0], .., pad[4]], [pad[16]], v3, v3, gnd)` and the description above.
- Item 5: `cargo tree --workspace -e normal,build -i piperine-mcu`.
