# The tests that left with the proof of concept

T5 removed `mcu.rs`, `analog.rs`, `channels.rs`, `digital.rs` and `pwm.rs` of `crates/piperine-mcu/src`, rewrote `clock.rs`, `reaction.rs` and `firmware.rs`, and T7 emptied `tests/device/{lifecycle,timing}.rs`. This table has one row for each `#[test]` that left, its assertion and the task that writes it again on the new API. The old text is at commit `e8c2d3b22`:

```sh
git show e8c2d3b22:crates/piperine-mcu/src/clock.rs
```

A test is ported with its assertion. Where the new design changes a number (a cost, a threshold, the phase of a PWM) the new number is computed by hand, and the reason goes in the last column.

## Removed, with their new owner

| Old file | Test | What it asserts | New owner | Re-pin and why |
| --- | --- | --- | --- | --- |
| `src/analog.rs` | `out_of_range_names_the_code_and_the_range` | the error of a DAC code names the code and the range | T28 | |
| `src/channels.rs` | `dac_code_above_range_is_out_of_range_and_changes_nothing` | a code over `max_code` is the error, and no commit is made | T28 | |
| `src/channels.rs` | `pwm_period_past_the_tick_range_panics_naming_it` | a period over the range of ticks is refused by name | T30 | now a `ConfigError::OutOfRange`: the frequency is in the configuration |
| `src/channels.rs` | `pwm_period_under_two_ticks_panics_naming_it` | a period under two ticks is refused by name | T30 | now a `ConfigError::OutOfRange` |
| `src/clock.rs` | `a_call_acts_at_its_instant_and_returns_after_call_cost` | the output is at `t`, the next call at `t` plus the cost of the kind | T11 | |
| `src/clock.rs` | `delay_returns_after_its_span_with_no_other_cost` | a delay of `d` returns at `t + d` | T11 | |
| `src/clock.rs` | `each_pass_of_the_loop_costs_loop_cost` | the loop's cost is between two passes | T11 | |
| `src/clock.rs` | `a_firmware_with_no_call_passes_its_horizon_by_loop_costs` | an empty loop yields past the horizon | T11 | |
| `src/clock.rs` | `outputs_never_stop_the_firmware_until_it_passes_its_horizon` | the outputs of a window are in one yield, in order | T11 | |
| `src/clock.rs` | `an_adc_read_waits_for_the_code_of_its_channel` | a read ends at its own conversion | T26 | the handshake is now the number of the conversion |
| `src/clock.rs` | `a_resume_with_another_channel_or_at_another_instant_panics_the_firmware` | a wrong answer of the device is a panic that names both | T11 (the instant), T26 (the number) | a resume earlier than the instant waited for is now legal: a watched pad changed |
| `src/clock.rs` | `the_same_script_gives_the_same_yields_bit_for_bit` | two runs of one script are equal | T13 | |
| `src/mcu.rs` | `handles_implement_the_embedded_hal_traits` | each handle, called through a generic function per trait | T64 | |
| `src/mcu.rs` | `taking_a_channel_twice_or_out_of_range_panics_naming_it` | a pad or channel taken twice, or that is not there, is refused by name | T14 | out of range is now a `ConfigError` |
| `src/mcu.rs` | `unknown_level_reads_as_pin_error_unknown` | a pad that never decided is the pin's error | T22 | |
| `src/mcu.rs` | `a_hal_call_in_a_destructor_during_the_stop_neither_blocks_nor_aborts` | a destructor's calls after the stop return at once | T11 | |
| `src/mcu.rs` | `a_panic_keeps_its_tick_when_destructors_call_the_hal` | the panic is reported at its own tick | T11 | |
| `src/mcu.rs` | `delay_ms_then_millis_reads_the_delay_back_at_an_odd_resolution` | the time read after a delay of `n` ms is `n` ms, at a resolution of 1127 fs | T14 | read with `uptime_us` |
| `src/mcu.rs` | `a_wrong_answer_to_a_read_while_a_panic_unwinds_releases_the_port` | a second panic never aborts the process | T11 | |
| `src/mcu.rs` | `a_stop_while_a_panic_unwinds_releases_the_port_without_aborting` | the stop during a panic does not unwind again | T11 | |
| `src/mcu.rs` | `a_panic_the_firmware_catches_leaves_its_calls_real` | the calls after a caught panic still reach the circuit | T11 | |
| `src/mcu.rs` | `flex_pin_modes_map_to_drive_and_pull_codes` | each mode of the flexible pin gives its `drive` and `pull` bytes | T22 | |
| `src/pwm.rs` | `edges_at_k_over_f_and_duty_until_next_write` | the edges are at `round(k·T)` and `round((k + d)·T)` | T29 | a write no longer restarts the wave: it takes effect at the update point |
| `src/pwm.rs` | `duty_zero_or_full_holds_a_level` | duty 0 and full have no edge | T29 | |
| `src/pwm.rs` | `a_wave_ends_at_the_end_of_the_tick_range` | no edge past the range of ticks | T29 | |
| `src/pwm.rs` | `a_wave_from_zero_ends_where_its_offset_leaves_the_tick_range` | the same, for a wave that starts at 0 | T29 | |
| `src/pwm.rs` | `later_plain_write_wins_from_its_instant` | an output on the pad replaces the edges still to come | T29 | the pad belongs to the PWM: the case is `disable_outputs` and a duty |
| `src/pwm.rs` | `a_pulse_shorter_than_half_a_tick_is_no_pulse` | a pulse that rounds to nothing makes no edge | T29 | |
| `src/reaction.rs` | `the_sequence_wraps_past_zero_and_the_reply_before_it_still_checks` | the number after `u32::MAX` is 1, and an echo of another number is a fault | T26 | the wrap is `PeripheralBus::convert`, written in T5 |
| `src/tick.rs` | `a_cost_under_one_tick_names_the_param_and_the_resolution` | a cost under one tick is refused | rewritten in T5 | `a_cost_under_one_tick_is_one_tick`: KER-06 asks for at least one tick, and a cost is the chip's, not a param |
| `tests/device/lifecycle.rs` | `cost_under_one_tick_faults_naming_param_and_resolution` | the same, through the device | T17 | `a_call_takes_one_tick_at_a_resolution_coarser_than_its_cost`: KER-06 asks for at least one tick |
| `tests/device/lifecycle.rs` | `a_resolution_with_no_exact_ratio_faults_naming_the_unit` | such a resolution fails the run by name | T17 | |
| `tests/device/lifecycle.rs` | `each_transient_restarts_from_setup` | each transient starts the firmware again, with new state | T17 | |
| `tests/device/lifecycle.rs` | `a_new_analysis_or_the_end_of_the_session_stops_and_joins_the_earlier_thread` | the thread is unwound and joined | T17 | |
| `tests/device/lifecycle.rs` | `non_transient_analysis_holds_initial_outputs` | outside a transient nothing is committed | T17 | 64 pads and 4 DAC channels, and the two new outputs `sense` and `watch` |
| `tests/device/lifecycle.rs` | `abort_build_check_faults_at_create` | a library built with `panic = "abort"` is refused | T17 | |
| `tests/device/lifecycle.rs` | `non_finite_or_non_positive_param_faults_naming_it` | each timing param is refused by name | T17 | `lookahead` and `watchdog` are the two left |
| `tests/device/lifecycle.rs` | `two_instances_run_their_own_threads` | two cores have their own state, thread and time | T17 | |
| `tests/device/timing.rs` | `setup_once_then_loop_until_the_end` | `setup` runs once, the loop until the end | T17 | |
| `tests/device/timing.rs` | `firmware_time_starts_at_zero_in_resolution_ticks` | the first call is at tick 0 | T17 | `uptime_us`; the first question is a call too, and the line stays at 5020 |
| `tests/device/timing.rs` | `a_call_acts_at_t_and_returns_at_t_plus_call_cost` | the instants of a row of calls | T17 | the cost of the kind |
| `tests/device/timing.rs` | `delay_returns_at_t_plus_d_rounded_up` | the instant after a delay | T17 | the same numbers: the cost of a pass at 4 ns a tick is one tick of itself, and is no param |
| `tests/device/timing.rs` | `next_loop_starts_at_loop_cost_after_return` | the instant of the next pass | T17 | |
| `tests/device/timing.rs` | `an_output_lands_at_its_firmware_time_ahead_of_the_solver` | an output is due at its own tick | T17 | |
| `tests/device/timing.rs` | `digital_read_sees_the_level_of_its_microstep` | a read gives the level of the wake's microstep | T12 | `kernel::a_level_is_that_of_the_microstep_of_the_wake` |
| `tests/device/timing.rs` | `adc_reply_answers_the_pending_read` | the code is that of the read's instant | T26 | one conversion time later than before |
| `tests/device/timing.rs` | `run_ahead_is_bounded_by_lookahead` | no output is due more than `lookahead` ahead | T12 | |
| `tests/device/timing.rs` | `pwm_edges_are_committed_up_to_the_next_wake` | the edges are committed in windows | T29 | |
| `tests/device/timing.rs` | `setup_without_hal_call_starts_loop_at_loop_cost` | the first pass is at the loop's cost | T17 | |
| `tests/device/timing.rs` | `device_runs_are_identical` | two runs give the same observations | T13 | |
| `tests/device/timing.rs` | `a_firmware_panic_faults_naming_the_instance_and_the_time_in_seconds` | the fault of a panic | T17 | |

## Kept in their files

| File | Tests | State after phase 1 |
| --- | --- | --- |
| `src/tick.rs` | the other ten | kept; `call_cost` and `loop_cost` left the params, so the two tests that swept them sweep the two params left |
| `src/link.rs` | the eight | kept, over the new `Yield` and `Resume`; T10 holds them |
| `src/shape.rs` | the three | kept, over the new ports, params, events and streams; T12 holds them |
| `src/firmware.rs` | the two | kept, over `SimulatedFirmware` and `Sketch` |
| `src/serial.rs` | the three | kept, over `Console`; **red until T11** gives the clock its wait |

## Tests of other crates that run a firmware

They build MSL text and libraries by name, so they compile; they are red until their owner ports them.

The label of the ADC in the line of `mcu_reader` is now `adc2` (channel 2, on GPIO 2: channel k is on pin k, and GPIO 0 is the output), and its `BenchDesigns::reader` places `Mcu` with 18 pads, 4 ADC and 2 DAC channels. The fixture devices of `McuIo`'s shape, `descriptor_check.rs` and `external_library.rs` follow the new `McuIo` since T7.

| File | Owner |
| --- | --- |
| `crates/piperine-language/tests/std/mcu.rs`, `crates/piperine-api/tests/session/generic_mcu.rs` (`GenericMcu`: ports, params, `where`, and the formulas of the pins) | T24 |
| `tests/integrated/mcu_cosim.rs`, `crates/piperine-api/tests/session/cosim.rs`, `crates/piperine-api/tests/host/{sequencing,batch_engine}.rs`, `crates/piperine-api/tests/records/extern_records.rs`, `crates/piperine-cli/tests/commands/cosim.rs` | T17 |

What T17 pinned again in them, each worked by hand at the default cost of 1 µs a call and a pass:

| Test | Old | New | Why |
| --- | --- | --- | --- |
| `mcu_cosim.rs` (all) and `cosim.rs` of the CLI, `run_prints_serial_time_and_text`: the toggle of pass `n` | 4 µs + 1005 µs · n | 3 µs + 1005.5 µs · n | taking the ADC costs no call (three calls of `setup` became two), and a read takes the 1 µs sample and the 0.5 µs conversion of the chip instead of one call |
| the same: the line of a pass, after its toggle | 3 µs | 3.5 µs | the same conversion |
| the same: what the code holds | `adc` at the read | `adc` at the end of the sample, 3 µs after the toggle | the pin has a switch and a capacitor |
| the same: the ADC in the line | `adc0`, `Top.adc[0]` | `adc2`, `Top.adc[2]` | channel k is on pin k, and GPIO 0 is the output |
| `mcu_cosim.rs`: the first change of `drive[0]` | the initial value | the low of `setup`, at 0 | an output drives its level when it is taken |
| `session/cosim.rs`, `open_failure_is_a_coded_failure_at_the_extern_line` | line 12 | line 20 | the bundle `McuIo` has eight fields more |
| `records/extern_records.rs`, `host/{sequencing,batch_engine}.rs`, the serial and spin tests | | the same numbers | their bundle is `BenchDesigns::INTERFACE`, the one text of the new `McuIo` with the fixture chip's numbers |

`crates/piperine-mcu/tests/device/bench.rs` has one test of the bench itself, `a_tied_pad_and_a_level_of_the_test_read_the_same`: it is red until the kernel (T12), the pins (T22) and the ADC (T27) are merged.
