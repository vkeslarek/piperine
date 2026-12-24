# Lane kernel: what it decided, and what it could not try

Branch `mcu/kernel`, T10 to T19, on 5244d8519. `cargo check` ends with no warning on `piperine-mcu` and `piperine-mcu-fixtures` (`--tests --examples`), on the program (`--features runner --bins`) and on the tests of `piperine-api`, `piperine-cli`, `piperine-transpile` and `piperine`. None of its tests has run. The rows of the tests that left are in `ported-tests.md`.

## Green only after the merge

- `mcu_kernel::two_runs_with_every_peripheral_are_bit_identical` and the second half of `mcu_kernel::isolation_changes_no_bit`: the case `EveryPeripheral` of `mcu_all` takes a peripheral of every lane.
- `timing::device_runs_are_identical` and `kernel::a_peripheral_of_the_test_runs_beside_the_stock_ones`: the PWM of `modulators`.
- `bench::a_tied_pad_and_a_level_of_the_test_read_the_same`, `integrated/mcu_cosim.rs` and `run_prints_serial_time_and_text` of the CLI: the pins and the ADC.
- Every test over `std::mcu::Mcu`: the MSL of `pins` and `converters`. The MSL text of `session/mcu_kernel.rs` was read by no tool.

## PARA REVISÃO

Records and wakes
1. A record due later than now is held by the core and committed at its instant, because a record is observed when it is made. The cost is one wake per line printed ahead.
2. While a pad is watched, the window of the peripherals is `now`, also for a PWM with no input. It is right for every case; a PWM could be let ahead, which is a possible gain.
3. A wait does not stop at the horizon by itself; `LONGEST_WAIT` (2^50 ticks) cuts the waits an `f64` of seconds does not hold to the tick.
4. The missed edge between arming and watching is found by the core, which compares the levels one microstep after it arms.
5. `attach` runs the peripheral once, so that it commits what it does at once.

Start and restart
6. The firmware's thread starts, and is resumed first, one microstep after the event `start`, when the levels of the pads are settled.
7. A restart is one microstep. A firmware that asks for one at every start passes the engine's limit of microsteps, which names the instant.
8. The record `reset` is written when the firmware starts again, not when it stops. A power-on held by the supply writes none.
9. `uptime_us` counts from the restart. The numbers of the conversions go on across restarts, so that a conversion of the run before answers nothing.
10. The firmware asks for a restart with a commit on the stream `reset`, which the core takes out: `Yield` has no field for it.

Costs and claims
11. A cost under a tick is one tick. T14 says it is a fault; KER-06 asks for at least one tick, and it wins.
12. `check` compares `adc_channels` with converters × channels, the width of the ports.

The isolated form (T19)
13. The loader is the feature `runner` of `piperine-mcu`, which its program requires; a firmware's library does not link `libloading`. Consequence: `cargo build --workspace` does not build the program. The user of `isolated` runs `cargo install --path crates/piperine-mcu --features runner`, or names a build by `PIPERINE_MCU_RUNNER`. The Book must say so, and the gate must build it once (the tests do: `McuRunnerProgram`).
14. `command/runner.rs` has four `unsafe` blocks and not two: to open, to find the symbol, to read the size and the minor version, and to read the descriptor once they are accepted. The checks are those of `Loaded::checked` of `piperine-transpile`, written again because a firmware's crate cannot depend on the transpiler; `piperine-abi` could own them.
15. `isolated` is refused by name off Linux, not only off Unix: a library finds its own file in `/proc/self/maps`, and the other way (`dladdr`) is an unsafe call.
16. The child is served by the library's own `create`, asked by the variable `PIPERINE_MCU_LINK` that the device sets for it alone. A second exported symbol would be one more line in each firmware.
17. The link is the child's standard input alone: its standard output stays the simulator's, so a firmware that prints there breaks nothing. The comment of `ProgramCommand::Runner` in `command.rs`, which is not of this lane, still says input and output.
18. At the end of a run the child is told to stop and has one watchdog to end, as a thread has; then it is killed. At a hang it is killed at once. T19 says killed at the stop too: this way a firmware's destructors run in both forms.
19. The child keeps the watchdog, for it alone knows the firmware time and the handler of a hang. The device waits 10 s more than the watchdog, which covers the start of the process and the load.
20. The message `Start` carries the whole `CoreSettings`: when T62 enforces the limits, the child has the param. `ServedFirmware::serve` gives it to `McuDevice::timing` alone, so the lane `chip` has to pass it on there.
21. The start of the child does not go through `SpawnGate` of `piperine-transpile`: a check of the cache's lock made in that moment may see an entry of this process as held, and keeps it one round longer.

## Agreed with the lane styles

- `FirmwareClock::deliver` is public: begin, handler, end, with no borrow held and an end that is also made by an unwind; nothing when released. It is called at the end of `call`, on entry to `block_until` and at each stop, never in `touch` or `on_bus`.
- `FirmwarePort::set_interrupt` names the handler that runs, and a hang says it: `inside the handler of the interrupt Pin(PinId(3), Falling)`.
- The one yield is `SectionLock::lent(|| …)`. This lane has a stub of `critical_section.rs` that only calls the closure; the file of `styles` wins at the merge.
- The order at one instant: the peripherals to a fixed point, the wakers, `pend`, the handlers, then `done`.

## For the merge

- Words for `data/glossary.tsv`, those of the names of this lane that neither it nor the dictionary has: `boots`, `coarser`, `converting`, `deadline`, `dozer`, `endian`, `hung`, `idler`, `isolation`, `launch`, `launcher`, `little`, `lockstep`, `rebooter`, `resets`, `restarter`, `restarting`, `serve`, `served`, `sleeper`, `spender`, `stock`, `toggler`, `waker`, `wakes`, `watcher`, `watching`, `woken`.
- `CLAUDE.md`, `ARCHITECTURE.md` and the boundary guard: the feature `runner` and the dependency `libloading`.
- `GAPS.md`: `isolated` off Linux.
