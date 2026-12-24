# The join: the lanes of the toolkit in one branch

Branch `mcu/join`, from `mcu/kernel` 5a920eec3, still on the base 5244d8519: `all-join` is not in it.

## The merges

| Lane | Heads merged, in order |
| --- | --- |
| `kernel` | 5a920eec3 (the branch starts there) |
| `modulators` | 07c8189d3 |
| `buses` | f422b3f75, 16129fe38 (T36) |
| `converters` | fc14d9723, f89050bd0 (T26), 9613826a9 (the leak and the charge of an ADC input, a DAC nobody took) |
| `styles` | 1d8b24e31, d5575a95d |
| `pins` | 9d2b9d383 |
| `wires` | 86374ff8b, 21b9f1bd2 (T45) |
| `chip` | 55aa7bc40, a8b7d012d, 7b0e603c6 |

One merge went wrong without a conflict: `critical_section.rs` held the `SectionLock` of `kernel` (a stub) and of `styles`
both, so the merges from `styles` on did not compile until cd1d39019, which takes the file of `styles` whole.

## What the join wrote

- **One wait.** `FirmwareClock::catch_up` replaces the two waits of `kernel` and `pins` for the circuit to reach the firmware time.
  Every caller of `EdgeDetector::start` through a handle waits first.
- **`SerialFault`**, the error of the UART through `embedded_io`: kind `Other`, its text names the fault. The contract said that
  the error is `embedded_io::ErrorKind`; it is corrected.
- **The simulator's own items** in `simulated/simulator_only.rs`, each `impl` with its type, one `IsolatedLink`.
- **The limits are wired** (T62). `FirmwareClock::watch_limits` starts the marks on the firmware's thread, and each call of the
  chip records those that rose. The core judges the records it is given (`LimitVerdict`): a warning on the standard error, once
  for each memory in a run, or with `enforce_limits` the fault `McuFault::LIMITS`. An isolated firmware needs nothing more,
  since its records come through the link.
- **Rows and words**: the glossary, the boundary guard (`libloading` behind `runner` alone), the data paths, `ARCHITECTURE.md`,
  two development dependencies. The guards take a `#[panic_handler]` as a free function the language requires, and
  `format_args!` as a macro of the standard library.

## Faults the first run of the device tests found

Two were of the code:

- A PWM made after tick 0 committed its first edges at tick 0, not at its first run (`PwmSide::commit`).
- The awaited buses did not compile once their helpers became methods of the handle.

The others were of the tests, each corrected exactly, with the reason beside it:

| Test | What was wrong |
| --- | --- |
| `buses::a_write_wakes_for_nothing` | it counted the wake of the start |
| `buses::a_can_frame_of_each_kind_goes_through` | the line printed after each frame costs 10 ticks; a level put on RXD was no crossing, so the idle controller never saw a start of frame |
| `gpio::a_level_never_decided_is_the_error_unknown` | the start of the analysis dropped the level the test set before it |
| `kernel::a_pad_given_to_two_peripherals_names_the_pad_and_both` | the fault is already of the first instant |
| `kernel::a_wait_longer_than_seconds_resolve_ends_at_its_tick` | 2000 s written for 2·10^6 s |
| `kernel::an_idle_core_schedules_no_wake_of_its_own` | the initial values of the array inputs are a firing |
| two of `wires` | the polled read prints the fault by its name, not inside `Other` |

## PARA REVISÃO

1. A record of `limits` is written at the last meeting with the solver, not at the firmware time of the call. A memory has no
   instant of its own, and a record ahead of the solver would wake the core for nothing else.
2. The fault of an enforced limit has a code of its own, 5.
3. The symbols of a library are read once in a process, before the firmware's thread starts, so that the watchdog does not time
   them.
4. The peak of the heap includes what the simulator's drivers and these records allocate on the firmware's thread.
5. The gains of the bench supply: the approved (6, 1, >>4) oscillate in a hand model even at one update a period, (8, 1, >>9)
   settle to 6.40 V by 10 ms. T66 simulates both and decides.

