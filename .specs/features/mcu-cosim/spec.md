# MCU co-simulation (`mcu-cosim`) Specification

**Approved**: 2026-12-21 - user: "Ok, o MCU cosim pode quebrar em tasks e colocar para desenvolver" (relayed by the coordinator; the user approved the feature with the recommendation of every open decision, D1 to D9)

**Amendments approved**: the spec, ABI and Part III §8.5.11 amendments of design §6.1 are approved for this feature by the
user, 2026-12-21. They keep their **PARA REVISÃO** marks until the Spec and ABI artifacts are republished and the user has
reviewed them (`tasks.md`, T50).

The design is `design.md` beside this file. The feature brings forward the minimal core of `device-plugins`
(`.specs/features/device-plugins/idea.md`, gap 1) and applies the synchronisation direction of
`.specs/features/arduino-simulator/discussion.md` ("run to the next I/O point", 2026-12-07) to native firmware
instead of an emulated core ("software-in-the-loop as an additional mode", same file).

## Problem Statement

The user is building an adjustable bench supply as a proof of concept. The circuit goes on a breadboard and an
MCU (an ESP32) runs its control loop. The user wants to simulate the circuit and the control firmware together
before buying parts, and to prove the logic, not the chip's timing. Piperine cannot do this today: an
`extern "cosim"` module parses and reflects but nothing lowers, loads or runs it (GAPS L33), and there is no
MCU model. The user paused `spec-closure` for this ("Pausar a spec-closure", 2026-12-21).

## Goals

- [ ] A firmware written in Rust in the `setup`/`loop`/`delay` style, against `embedded-hal` 1.0 traits, runs
      inside a Piperine transient through `Session` and the CLI, with no Piperine source change per firmware.
- [ ] A design places the MCU with two declarations: one `#[link] extern "cosim" module` line naming the built
      firmware library, and one `GenericMcu` placement wiring its electrical pins.
- [ ] The run is deterministic: the same firmware, design and settings give the same waveforms and records, bit
      for bit, on every run.
- [ ] Every failure of the firmware or of the library (a panic, a hang, a missing library, a port mismatch, a
      library built against another ABI) stops the run with a message that names it. Nothing fails silently.
- [ ] GAPS L33 is closed for `"cosim"`; `"osdi"` stays refused by name.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Cycle or instruction timing, a specific chip (ESP32, AVR) | The user: "aqui eh so para testar a logica"; a call costs a configured time instead (MCU-SYNC). The emulators stay with `arduino-simulator` and `esp32-simulator`. |
| Interrupts (pin change, timer callbacks), RTOS tasks, async (`embedded-hal-async`) | Not asked. Pull-on-read needs no rollback only while no input interrupt is armed (discussion.md, 2026-12-07 rule 4); interrupts need a snapshot or a validity window. |
| I2C, SPI, UART input, `embedded-io` | Not asked. Serial is output only, as records. |
| `HORIZON` run-ahead, an input validity window, cheap wakes, snapshot/restore (device-plugins gaps 2, 3, 5 and assessment items 1 to 3) | Performance and rewind items of `device-plugins`; the PoC is exact without them (design, "ABI gaps"). |
| A text param (device-plugins gap 4) | The firmware path is the `#[link]` path; no param carries it. |
| Plugin packaging: manifest, fetching, versions, trust (device-plugins gap 2, item 8) | `device-plugins`. A library is a file the user built. |
| `extern "osdi"` | Stays refused by name, owner `foreign-models` (L33 keeps that half). |
| An example design, a Book chapter | The user: "Não precisa fazer o exemplo." |
| Building the firmware (`cargo` from Piperine) | The user builds the `cdylib`; Piperine loads the file. |
| Python host surface | The Python host binds `Session` unchanged; a coded failure it already maps. No new method. |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| The port the brief calls `gnd` | named `vss` | `gnd` is a contextual keyword; a port named `gnd` is `E0457` (Part II §6 rule 1) | y - a language fact |
| How firmware params reach the core | the `extern` module lists them (`call_cost`, `loop_cost`, `lookahead`, `watchdog`) and the user binds them on the template, `firmware: Blink { call_cost: 2u }` | §8.5.10 lets the body list a subset of the descriptor's params; a placement through a template takes connections only (§8.4.4), so `GenericMcu` cannot pass them | y - follows the spec |
| How electrical params reach the firmware | `GenericMcu` drives the bundle's `adc_bits` and `dac_bits` inputs; the HAL reads them | the firmware needs the code range; `GenericMcu` owns every electrical param | y - follows from the row above |
| Firmware time unit | integer ticks of the session's time resolution | exact, deterministic, and every commit lands on a tick anyway (ABI §8.6) | y - technical |
| Library reloaded after a rebuild in one process | the loader copies the file to a content-addressed path before opening it | `dlopen` of the same path returns the old mapping; the copy makes new bytes a new library | y - technical |
| A digital read and an input edge at the same instant | the read sees the inputs of the microstep its wake fires in | the order is defined by the microstep, so it is deterministic | y - technical |
| A call's time | a call made at firmware time `t` acts at `t` and returns at `t + call_cost`; `delay(d)` returns at `t + d` exactly | one rule for every call | y - technical |
| What is a HAL call (each costs `call_cost`) | taking a GPIO, ADC or DAC channel (`output` drives low, `input` releases and sets its pull, `pwm` writes duty 0, `flex`, `adc`, `dac` write nothing); every pin write and read; a DAC write in range; a duty write; each finished serial line (at its `\n`; text before it costs nothing); `millis`, `micros`, `now_seconds`. Not calls: `serial()`, `delay()`, `is_set_high`/`is_set_low` (the handle's own state), `max_code()`, a refused DAC write; a delay costs its span alone | one rule: a call touches the core's ports or reads its time; every read yields, also at the instant it was resumed | y - technical (written from the code, 2026-12-21) |
| The name of the analog error | `AnalogChannelError` | the analog solver already declares `AnalogError`, and the repository's naming guard keeps one declaration per type name | y - technical (2026-12-21) |
| A serial line longer than the record | split into records of 256 bytes | the record has a fixed layout (ABI §4.2) | y - technical |
| D1 to D9 | the recommendation of each, see "Decisions" | resolved as recommended by the user, 2026-12-21 | y - the user, 2026-12-21 |

**Open questions:** none - D1 to D9 below are resolved as recommended, by the user, 2026-12-21; the criteria are
written with the recommended options.

### Decisions (resolved by the user, 2026-12-21)

| # | Decision | Options | Recommendation | Resolution |
| - | -------- | ------- | -------------- | ---------- |
| D1 | Pin counts of `GenericMcu` | (a) fixed 16 GPIO, 4 ADC, 2 DAC; (b) const generics `GenericMcu<F, const G, const A, const D>` | (a). A descriptor's ports are fixed (ABI §3.3), so (b) needs a library per count. 16/4/2 covers a bench supply (set point, feedback, enable, buttons, a display) and stays small. | as recommended (user, 2026-12-21) |
| D2 | Where `GenericMcu` lives | (a) `std::mcu`, read only when a path names it, as `std::spice` (§22 rule 6); (b) a package outside the repository | (a). One `use std::mcu::GenericMcu;`, tested with the language, no packaging work (that is `device-plugins`). | as recommended (user, 2026-12-21) |
| D3 | Analyses the firmware runs in | (a) transient only; in `op`, `dc`, `ac`, `noise` the pins hold their initial values (released, no pull, DAC 0); (b) also `op`, running `setup` in zero time | (a). Firmware without time has no `delay`; (b) would make every `delay` in `setup` an error. A transient's own operating point also sees the initial values. | as recommended (user, 2026-12-21) |
| D4 | A firmware that spins without any HAL call | (a) a wall-clock watchdog, param `watchdog` (default 10 s), faults the run naming the instance and the last firmware time; (b) no guard: the run hangs | (a). It is the only way to fail loud on `loop {}`. It never changes a run that succeeds, so determinism holds. The spinning thread itself cannot be stopped in-process: it is detached and holds one core until the process exits, which the fault states (A7, **PARA REVISÃO**). | as recommended (user, 2026-12-21) |
| D5 | Default costs | `call_cost` = 1 µs, `loop_cost` = 1 µs, `lookahead` = 1 ms | As listed. A loop that polls a pin without `delay` lands the analog solver once per read (design, risk R1); 1 µs keeps that at 10⁶ landings per simulated second, slow but correct. A larger cost is a faster, coarser run. | as recommended (user, 2026-12-21) |
| D6 | How serial text reaches the user | (a) a new ABI leaf `TEXT` (UTF-8, zero-padded) and the host decodes extern records from the descriptor's layout, printing text as text; (b) bytes only: a record of 256 integers | (a). (b) is unreadable in the CLI. (a) is an ABI §1.6 amendment and is general: any extern device may emit text. | as recommended (user, 2026-12-21) |
| D7 | Guard against a library built against another ABI revision | (a) `piperine-abi` gains a `REVISION` number, held to its sources by a test; a Rust producer writes `piperine-abi r<N>` into `Library.build`; the loader refuses another revision (`E0372`); (b) only `size` and `minor` (ABI §11.3) | (a). The ABI is unreleased and changes in place with minor 0 (ABI §11.1), so (b) loads a stale firmware library and reads garbage. Libraries of other producers keep (b). ABI §11 amendment. | as recommended (user, 2026-12-21) |
| D8 | The ADC reference | (a) a param `vref` (default 3.3 V), as a chip's internal reference; (b) ratiometric to `v(vdd, vss)` | (a). The bench supply's feedback should not move with the MCU's own supply. | as recommended (user, 2026-12-21) |
| D9 | `"cosim"` ports as a bundle | (a) amend §8.5.11: a bundle port whose every field is a one-driver discrete carrier, or an array of them, with a direction, flattened in field order; (b) list the ~11 port arrays one by one in every user's `extern` line | (a). It is what makes the user's `extern` declaration one line (`extern "cosim" module Blink(io: McuIo) {}`). | as recommended (user, 2026-12-21) |

### Amendments (orchestrator rulings, feature text, 2026-12-21)

| # | Amendment | Why | Ruled by |
| - | --------- | --- | -------- |
| A1 | The analog error is `AnalogChannelError` (was `AnalogError`) in FW-05, PIN-09, the design and the tasks | the analog solver already declares `AnalogError`, and the naming guard keeps one declaration per type name | the orchestrator, after T21 (F3) |
| A2 | A PWM effect carries the period in ticks **unrounded** and the duty as a fraction; each edge is rounded to its tick on its own, as PIN-10 writes it (design §3.2, §4.4 and T20 had an integer `{ period, high }`) | an integer period drifts from `k/f` when `1/f` is no whole number of ticks | the orchestrator, after T21 (F4) |
| A3 | `Firmware` is `Sized + 'static`, not `Send` (design §5.1) | its handles share an `Rc` clock and it never leaves its thread | the orchestrator, after T21 |
| A4 | SYNC-15: the firmware thread is stopped and joined at the device's next `start` (a new analysis) or at its `destroy` (the session dropped), not when an analysis ends; between analyses it stays parked at its last wait | a device sees no "analysis ended" event (design §3.4 step 1, §3.5), and a parked thread blocks on its channel and costs no CPU | the orchestrator, after T26 (F9) |
| A5 | SYNC-16 (new, a sibling of SYNC-05): every conversion of firmware time is exact integer arithmetic over the resolution read as its shortest round-trip decimal; a resolution with no exact 64-bit ratio for ms, µs or ns is a TIMING fault at the start (design §3.3) | float conversions miscounted `millis()` at resolutions that do not divide a millisecond (T26 F8, F10) | the orchestrator, after T26 (F10, N8) |
| A6 | PIN-02, PIN-04: `GenericMcu` has the param `rleak` (1 TΩ, `where rleak > 0`), the leakage of each GPIO pad and ADC input to `vss`; a released pad draws its pull and that leakage | an unconnected released pad or ADC input is a node with no conductance: the transient's Jacobian is singular (`E0503`), so a design would have to tie every unused pin | lane B, T41; for the orchestrator's ruling |
| A7 | SYNC-15, D4 (**PARA REVISÃO**): a firmware that never calls the HAL after the stop (a spin found by the watchdog, or one that catches the stop and goes on) cannot be stopped in-process: Rust has no way to end a thread from outside. It is detached after the watchdog and keeps its core until the process exits. The fault of the hang ends with "its thread is detached and holds one core until the process exits (N detached in this firmware library)"; the count is the firmware library's, since each library is a `cdylib` with its own copy of `piperine-mcu`. No other channel reports it (orchestrator ruling (C): the hang already fails the run through `Failure`). Running the firmware out of process, so a host can kill a hung core, is a ROADMAP item | the T49 verification (F1) measured one busy core per hang after the session's drop | the orchestrator, after T49 |

---

## User Stories

### P1: An `extern "cosim"` module runs ⭐ MVP

**User Story**: As a designer, I want to place an `extern "cosim"` module whose `#[link]` names a library I
built, so that a device written outside MSL runs in my design through `Session` and the CLI.

**Why P1**: Nothing else of the feature runs without it (GAPS L33).

**Acceptance Criteria**:

1. WHEN a design places `#[link("lib/libx.so")] extern "cosim" module X(...) {...}` THEN the system SHALL resolve the path against the directory of the source file that declares `X` (§8.5.9) and open that library when the session opens.  <!-- EXT-01 -->
2. WHEN the library exports `piperine_abi_1` with one device type and `#[link]` names no `model` THEN the system SHALL bind every instance of `X` to that device type.  <!-- EXT-02 -->
3. WHEN `#[link]` names `model = "m"` THEN the system SHALL bind the device type named `m` of the library.  <!-- EXT-03 -->
4. IF the file does not exist, cannot be opened, has no `piperine_abi_1`, holds several device types and no `model` is named, names a `model` the library lacks, or fails the checks of ABI §11.3 THEN the system SHALL refuse the open with `E0372` naming the module, its source position, the resolved path and the cause.  <!-- EXT-04 -->
5. IF the ports of `X` differ from the descriptor's ports in number, order, layout, element count, or direction (an `out` port the device never commits, an `in` port it commits) THEN the system SHALL refuse the open with `E0373` naming the first port that differs and how.  <!-- EXT-05 -->
6. IF a param listed in `X`'s body is not a parameter of the descriptor, or has another layout THEN the system SHALL refuse the open with `E0373` naming the param.  <!-- EXT-06 -->
7. IF a reaction of the descriptor of a `"cosim"` module lacks the `IRREVERSIBLE` flag, or the descriptor has a continuous port THEN the system SHALL refuse the open with `E0373` naming the reaction or the port.  <!-- EXT-07 -->
8. IF a port of a `"cosim"` module is not a one-driver discrete carrier with a direction (or a bundle of them, D9) THEN the system SHALL report `E0374` at the port during elaboration.  <!-- EXT-08 -->
9. IF an extern module names an ABI string other than `"osdi"` or `"cosim"` THEN the system SHALL report `E0371` at the string.  <!-- EXT-09 -->
10. WHEN a design places an `extern "osdi"` module THEN the system SHALL refuse it with `P0001` naming the form `extern "osdi" module`, owner `foreign-models`.  <!-- EXT-10 -->
11. WHEN a param of `X` is listed with a default in the MSL body THEN the system SHALL pass that value to the device on every instance, whether or not the placement binds it, and a descriptor param the body does not list SHALL keep the descriptor's default.  <!-- EXT-11 -->
12. WHEN the library file changes on disk between two session opens in one process THEN the second open SHALL run the new library's code.  <!-- EXT-12 -->
13. WHEN `piperine run` (the CLI) runs a design with a `"cosim"` module THEN the system SHALL run it as `Session` does and show its records.  <!-- EXT-13 -->
14. The system SHALL never place a `"cosim"` instance in a fused unit.  <!-- EXT-14 -->

**Independent Test**: a hand-written ABI device built as a `cdylib`, placed through `extern "cosim"` in a small
design, runs a transient through `Session`; each refusal is pinned by a design that triggers it.

---

### P1: A firmware author writes Rust against `embedded-hal` ⭐ MVP

**User Story**: As a firmware author, I want to write `setup` and a loop body in Rust against `embedded-hal`
1.0, and export it with one line, so that the same logic compiles for the ESP32 and runs in the simulator.

**Why P1**: It is the user's way of programming the MCU.

**Acceptance Criteria**:

1. The crate `piperine-mcu` SHALL provide a trait `Firmware` with `setup(mcu: &mut Mcu) -> Self` and `loop_once(&mut self, mcu: &mut Mcu)`, and a provided method `Firmware::export()` that returns the library `piperine_abi_1` must return.  <!-- FW-01 -->
2. WHEN a `cdylib` defines `#[unsafe(no_mangle)] pub extern "C" fn piperine_abi_1() -> *const RawLibrary { Blink::export() }` THEN the system SHALL load it as a library of one device type whose ports are those of `std::mcu::McuIo`.  <!-- FW-02 -->
3. WHEN the core starts THEN the system SHALL call `setup` once and then `loop_once` repeatedly until the analysis ends.  <!-- FW-03 -->
4. The pin handles of `Mcu` SHALL implement `embedded_hal::digital::{InputPin, OutputPin, StatefulOutputPin}`; the delay handle SHALL implement `embedded_hal::delay::DelayNs`; the PWM handle SHALL implement `embedded_hal::pwm::SetDutyCycle`.  <!-- FW-04 -->
5. The crate SHALL provide traits `AnalogInput` (`read() -> Result<u16, AnalogChannelError>`, `max_code()`) and `AnalogOutput` (`write(code) -> Result<(), AnalogChannelError>`, `max_code()`) that compile with `default-features = false` in a `no_std` crate with no dependency on `piperine-abi`.  <!-- FW-05 -->
6. WHERE the feature `simulator` is off THEN `piperine-mcu` SHALL depend on `embedded-hal` alone.  <!-- FW-06 -->
7. The serial handle SHALL implement `core::fmt::Write`, so `writeln!(serial, ...)` prints a line.  <!-- FW-07 -->
8. IF the firmware takes a pin, an ADC or a DAC channel that does not exist, or one already taken THEN the system SHALL panic in the firmware with a message naming the channel (a run fault under FAIL-01).  <!-- FW-08 -->

**Independent Test**: a test firmware generic over `embedded-hal` traits compiles both against `piperine-mcu`'s
handles and against a mock of the traits; built as a `cdylib`, it loads and its descriptor passes `E0373`.

---

### P1: Firmware time follows simulated time ⭐ MVP

**User Story**: As a firmware author, I want each HAL call to happen at a simulated instant, a read to see the
circuit at that instant, and `delay` to wait simulated time, so that the loop sees what the circuit does.

**Why P1**: It is the co-simulation.

**Acceptance Criteria**:

1. The system SHALL keep each core's firmware time in integer ticks of the session's resolution, starting at 0 when the transient starts.  <!-- SYNC-01 -->
2. WHEN the firmware makes a HAL call at firmware time `t` THEN the call SHALL act at `t` and return at `t + call_cost`, `call_cost` rounded up to whole ticks.  <!-- SYNC-02 -->
3. WHEN the firmware calls `delay` for `d` seconds at firmware time `t` THEN it SHALL return at `t + d`, rounded up to whole ticks, with no other cost.  <!-- SYNC-03 -->
4. WHEN `loop_once` returns at firmware time `t` THEN the next `loop_once` SHALL start at `t + loop_cost`.  <!-- SYNC-04 -->
5. IF `call_cost` or `loop_cost` is under one tick of the session's resolution THEN the system SHALL fault the run at the transient's start naming the param and the resolution.  <!-- SYNC-05 -->
6. WHEN the firmware writes an output (a pin level or mode, a pull, a DAC code, a PWM setting) at firmware time `t` THEN the circuit SHALL see the change at `t`, even when the solver has not reached `t` yet.  <!-- SYNC-06 -->
7. WHEN the firmware reads a digital input at firmware time `t` THEN the read SHALL return the pad's level at `t`, after the solver has reached `t`.  <!-- SYNC-07 -->
8. WHEN the firmware reads an ADC channel at firmware time `t` THEN the read SHALL return the code of the channel's voltage in the accepted solution at `t`.  <!-- SYNC-08 -->
9. WHILE the firmware makes no read THE system SHALL let it run ahead of the solver by at most `lookahead` before it waits for the solver.  <!-- SYNC-09 -->
10. The firmware SHALL run only while the solver is inside a reaction of its core, so the firmware thread and the solver never run at the same time.  <!-- SYNC-10 -->
11. WHEN the same design, firmware library and settings run twice THEN the system SHALL produce the same waveforms and records, bit for bit.  <!-- SYNC-11 -->
12. WHEN a transient starts THEN the system SHALL start the firmware from `setup` with a new state, even after an earlier analysis of the same session.  <!-- SYNC-12 -->
13. WHILE an analysis other than a transient runs THE core SHALL hold its initial outputs: every pin released, no pull, every DAC code 0 (D3).  <!-- SYNC-13 -->
14. The core's reaction SHALL carry `IRREVERSIBLE`, so it is never run in a step that can be rejected (§8.5, contract table).  <!-- SYNC-14 -->
15. WHEN a new analysis starts on the core or the session is dropped THEN the system SHALL stop the firmware thread of the earlier run and join it; between the end of an analysis and that moment the thread SHALL stay parked at its last wait, using no CPU (A4). The one exception (A7, **PARA REVISÃO**): a thread that makes no HAL call after the stop cannot be stopped in-process; it is detached after the watchdog and keeps its core until the process exits, and the fault of its hang says so: "its thread is detached and holds one core until the process exits (N detached in this firmware library)".  <!-- SYNC-15 -->
16. IF the session's resolution, read as its shortest round-trip decimal, gives a ratio of ticks per ms, µs or ns that does not reduce to two 64-bit integers THEN the system SHALL fault the run at the transient's start (TIMING) naming the unit and the resolution, and SHALL NOT approximate it; every conversion between ticks and those units SHALL otherwise be exact (A5).  <!-- SYNC-16 -->

**Independent Test**: a firmware that toggles a pin every 1 ms by `delay` and reads a second pin fed by a
known source shows edges at exact ticks and reads the expected levels; two runs compare equal.

---

### P1: `GenericMcu` gives electrical pins ⭐ MVP

**User Story**: As a designer, I want to place one `GenericMcu` with electrical GPIO, ADC, DAC, supply and
reference pins, so that the firmware drives and senses my breadboard circuit.

**Why P1**: It is how the MCU meets the circuit.

**Acceptance Criteria**:

1. The module `std::mcu::GenericMcu<F: Fn(McuIo)>` SHALL have the ports `gpio: [Electrical; 16]`, `adc: [Electrical; 4]`, `dac: [Electrical; 2]`, `vdd: Electrical`, `vss: Electrical` (D1) and the param `firmware: F`.  <!-- PIN-01 -->
2. `GenericMcu` SHALL have the params `ron` (default 25 Ω), `rpull` (45 kΩ), `vth` (1.65 V), `hyst` (0.33 V), `tr` (10 ns), `vref` (3.3 V, D8), `adc_bits` (12), `dac_bits` (8), `rdac` (1 kΩ) and `rleak` (1 TΩ, A6), with `where` clauses refusing bits outside 1 to 16 and non-positive resistances.  <!-- PIN-02 -->
3. WHILE a GPIO is an output driving high THE pin SHALL be `v(vdd)` behind `ron`; driving low, `0` behind `ron`; through `Bidir` (§22.4.3).  <!-- PIN-03 -->
4. WHILE a GPIO is released (an input, or an open-drain output at high) THE pin SHALL draw no current except its pull and its leakage, `rleak` (default 1 TΩ) to `vss`, which every GPIO pad and ADC input has so that an unconnected pin is never a floating node (A6).  <!-- PIN-04 -->
5. WHILE a GPIO's pull is up (down) THE pin SHALL have `rpull` to `vdd` (`vss`).  <!-- PIN-05 -->
6. WHEN the firmware reads a GPIO THEN the level SHALL be the pad thresholded with `vth` and `hyst` as `Bidir` does, or the level it drives while it drives; IF the pad's resolved level is X or Z THEN the read SHALL return the error `PinError::Unknown`.  <!-- PIN-06 -->
7. WHEN the firmware reads ADC channel `k` THEN the code SHALL be `round(clamp(v(adc[k], vss) / vref, 0, 1) · (2^adc_bits − 1))`.  <!-- PIN-07 -->
8. WHEN the firmware writes DAC code `c` to channel `k` THEN `dac[k]` SHALL be a source of `c / (2^dac_bits − 1) · vref` (relative to `vss`) behind `rdac`, moving in `tr`.  <!-- PIN-08 -->
9. IF the firmware writes a DAC code above `2^dac_bits − 1` THEN the write SHALL return `AnalogChannelError::OutOfRange` and change nothing (no output, no firmware time).  <!-- PIN-09 -->
10. WHEN the firmware sets a PWM channel on GPIO `n` with frequency `f` and duty `u / max_duty_cycle()` at firmware time `t` THEN pin `n` SHALL go high at `t + k/f` and low at `t + (k + u/max)/f`, for `k = 0, 1, …`, each instant rounded to the nearest tick, until the next write to pin `n`.  <!-- PIN-10 -->
11. WHEN the duty is 0 or `max_duty_cycle()` THEN the PWM pin SHALL hold low or high with no edges.  <!-- PIN-11 -->
12. WHEN a `FlexPin` switches between output, input and released THEN the pin SHALL change at the call's instant (SYNC-06).  <!-- PIN-12 -->

**Independent Test**: one `GenericMcu` with a test firmware drives an RC from a PWM pin, reads the RC through an
ADC channel, writes a DAC and reads a pull-up input; the waveforms and codes match the formulas above.

---

### P1: Serial output is a record ⭐ MVP

**User Story**: As a firmware author, I want `writeln!(serial, ...)` to appear as a timed record, so that I see
my debug prints next to the waveforms.

**Why P1**: It is how the user sees what the logic decided.

**Acceptance Criteria**:

1. WHEN the firmware writes a line ending in `\n` at firmware time `t` THEN the system SHALL deliver one record at `t` on the stream `<core instance path>.serial` whose field `text` is the line without its `\n` (D6).  <!-- SER-01 -->
2. WHEN a line exceeds 256 bytes THEN the system SHALL deliver it as consecutive records of 256 bytes at the same `t`, in order, split at a character boundary.  <!-- SER-02 -->
3. WHEN the CLI runs the design THEN it SHALL print each serial record as its time and its text.  <!-- SER-03 -->
4. IF a record's time is after the analysis's stop time THEN the system SHALL not deliver it.  <!-- SER-04 -->

**Independent Test**: a firmware prints `tick 1`, `tick 2` with a `delay` between; the session's records hold
both lines at the expected instants.

---

### P1: The firmware fails loud ⭐ MVP

**User Story**: As a firmware author, I want any failure of my firmware to stop the run with a clear message,
so that I never read results of a run that went wrong.

**Why P1**: Code rule 2, fail loud.

**Acceptance Criteria**:

1. IF the firmware panics THEN the system SHALL fail the analysis with the instance path, the firmware time and the panic's message.  <!-- FAIL-01 -->
2. IF a reaction waits for the firmware longer than `watchdog` seconds of wall time THEN the system SHALL fail the analysis naming the instance and the firmware time of its last call (D4).  <!-- FAIL-02 -->
3. IF the firmware library was built with `panic = "abort"` THEN `create` SHALL fault with a message saying a firmware panic would abort the simulator.  <!-- FAIL-03 -->
4. IF the library was built against another revision of `piperine-abi` THEN the open SHALL be refused with `E0372` naming both revisions (D7).  <!-- FAIL-04 -->
5. IF a host `set` targets a param of the core during a run THEN the system SHALL refuse it as a structural param (`E0803`).  <!-- FAIL-05 -->

**Independent Test**: one test firmware per failure (panic in `loop_once`, `loop {}`, an `abort` build) and a
library from a stale ABI; each run stops with the named message.

---

### P2: The documents say what runs

**User Story**: As the user, I want the spec, the ABI document and `GAPS.md` to state what this feature makes
run, so that the documents of record stay true.

**Why P2**: Code rule 1; the code follows the spec.

**Acceptance Criteria**:

1. WHEN the feature merges THEN `GAPS.md` L33 SHALL name only `"osdi"`, with owner `foreign-models`.  <!-- DOC-01 -->
2. WHEN the feature merges THEN `docs/spec/` SHALL hold the amendments of the design's "Spec amendments" section, each approved by the user.  <!-- DOC-02 -->
3. WHERE D6 or D7 is chosen as recommended THEN `docs/abi/` SHALL state the `TEXT` leaf (§1.6) or the revision rule (§11).  <!-- DOC-03 -->
4. The repository guards SHALL hold `piperine-mcu` to depend only on `piperine-abi` and `embedded-hal`, and no core crate to depend on it.  <!-- DOC-04 -->

**Independent Test**: the guards and the spec corpus tests pass; a reader finds `"cosim"` described as it runs.

---

## Edge Cases

- WHEN two `GenericMcu` instances use one firmware library THEN each SHALL run its own thread and its own `Firmware` value.
- WHEN the firmware ends `setup` without any HAL call THEN `loop_once` SHALL start at `loop_cost`.
- WHEN a PWM channel and a plain write target one pin THEN the later call SHALL win from its instant on.
- WHEN an ADC read and a digital edge fall at one instant THEN each SHALL be ordered by microstep (SYNC-07).
- IF `call_cost`, `loop_cost`, `lookahead` or `watchdog` is not finite or not positive THEN `create` SHALL fault naming the param.

---

## Requirement Traceability

| Requirement ID | Story | Tasks | Status |
| -------------- | ----- | ----- | ------ |
| EXT-01 | P1: An `extern "cosim"` module runs | T4, T5, T30, T32, T34 | Planned |
| EXT-02 | P1: An `extern "cosim"` module runs | T30, T32 | Planned |
| EXT-03 | P1: An `extern "cosim"` module runs | T30 | Planned |
| EXT-04 | P1: An `extern "cosim"` module runs | T4, T30, T34 | Planned |
| EXT-05 | P1: An `extern "cosim"` module runs | T27, T31 | Planned |
| EXT-06 | P1: An `extern "cosim"` module runs | T31 | Planned |
| EXT-07 | P1: An `extern "cosim"` module runs | T31 | Planned |
| EXT-08 | P1: An `extern "cosim"` module runs | T3 | Planned |
| EXT-09 | P1: An `extern "cosim"` module runs | T2 | Planned |
| EXT-10 | P1: An `extern "cosim"` module runs | T3 | Planned |
| EXT-11 | P1: An `extern "cosim"` module runs | T5, T29 | Planned |
| EXT-12 | P1: An `extern "cosim"` module runs | T30 | Planned |
| EXT-13 | P1: An `extern "cosim"` module runs | T36, T47 | Planned |
| EXT-14 | P1: An `extern "cosim"` module runs | T28 | Planned |
| FW-01 | P1: A firmware author writes Rust | T25 | Planned |
| FW-02 | P1: A firmware author writes Rust | T25, T41 | Planned |
| FW-03 | P1: A firmware author writes Rust | T24 | Planned |
| FW-04 | P1: A firmware author writes Rust | T17, T18, T19 | Planned |
| FW-05 | P1: A firmware author writes Rust | T13 | Planned |
| FW-06 | P1: A firmware author writes Rust | T13, T48 | Planned |
| FW-07 | P1: A firmware author writes Rust | T19 | Planned |
| FW-08 | P1: A firmware author writes Rust | T17, T18 | Planned |
| SYNC-01 | P1: Firmware time follows simulated time | T14, T24 | Planned |
| SYNC-02 | P1: Firmware time follows simulated time | T16, T24 | Planned |
| SYNC-03 | P1: Firmware time follows simulated time | T16, T19 | Planned |
| SYNC-04 | P1: Firmware time follows simulated time | T16, T24 | Planned |
| SYNC-05 | P1: Firmware time follows simulated time | T14, T23 | Planned |
| SYNC-06 | P1: Firmware time follows simulated time | T16, T24 | Planned |
| SYNC-07 | P1: Firmware time follows simulated time | T24 | Planned |
| SYNC-08 | P1: Firmware time follows simulated time | T24, T42 | Planned |
| SYNC-09 | P1: Firmware time follows simulated time | T16, T24 | Planned |
| SYNC-10 | P1: Firmware time follows simulated time | T15 | Planned |
| SYNC-11 | P1: Firmware time follows simulated time | T24, T46 | Planned |
| SYNC-12 | P1: Firmware time follows simulated time | T23 | Planned |
| SYNC-13 | P1: Firmware time follows simulated time | T23 | Planned |
| SYNC-14 | P1: Firmware time follows simulated time | T22 | Planned |
| SYNC-15 | P1: Firmware time follows simulated time | T15, T23 | Planned |
| SYNC-16 | P1: Firmware time follows simulated time | T14, T23 | Planned |
| PIN-01 | P1: `GenericMcu` gives electrical pins | T41 | Planned |
| PIN-02 | P1: `GenericMcu` gives electrical pins | T41 | Planned |
| PIN-03 | P1: `GenericMcu` gives electrical pins | T41 | Planned |
| PIN-04 | P1: `GenericMcu` gives electrical pins | T41 | Planned |
| PIN-05 | P1: `GenericMcu` gives electrical pins | T41 | Planned |
| PIN-06 | P1: `GenericMcu` gives electrical pins | T17, T41 | Planned |
| PIN-07 | P1: `GenericMcu` gives electrical pins | T42 | Planned |
| PIN-08 | P1: `GenericMcu` gives electrical pins | T42 | Planned |
| PIN-09 | P1: `GenericMcu` gives electrical pins | T18 | Planned |
| PIN-10 | P1: `GenericMcu` gives electrical pins | T18, T20, T24 | Planned |
| PIN-11 | P1: `GenericMcu` gives electrical pins | T20 | Planned |
| PIN-12 | P1: `GenericMcu` gives electrical pins | T17, T41 | Planned |
| SER-01 | P1: Serial output is a record | T22, T35 | Planned |
| SER-02 | P1: Serial output is a record | T19 | Planned |
| SER-03 | P1: Serial output is a record | T36, T47 | Planned |
| SER-04 | P1: Serial output is a record | T46 | Planned |
| FAIL-01 | P1: The firmware fails loud | T15, T45 | Planned |
| FAIL-02 | P1: The firmware fails loud | T15, T45 | Planned |
| FAIL-03 | P1: The firmware fails loud | T23, T45 | Planned |
| FAIL-04 | P1: The firmware fails loud | T9, T30, T45 | Planned |
| FAIL-05 | P1: The firmware fails loud | T22, T45 | Planned |
| DOC-01 | P2: The documents say what runs | T38 | Planned |
| DOC-02 | P2: The documents say what runs | T6, T37, T43, T50 | Planned |
| DOC-03 | P2: The documents say what runs | T10 | Planned |
| DOC-04 | P2: The documents say what runs | T11, T13, T48 | Planned |

**Coverage:** 62 total, 62 mapped to tasks (`tasks.md`, 2026-12-21), 0 unmapped. Each has a check in `tasks.md` `## Checks`.

---

## Sources

- The user's request and answers, 2026-12-21: Rust firmware; `setup()`/`loop()` with `delay()`; ESP32 on the
  breadboard but "não se preocupa com isso, aqui eh so para testar a logica"; "Pausar a spec-closure"; "Não
  precisa fazer o exemplo. Lança a spec e design".
- `docs/spec/part_iii_structure.md` §8.5.7 to §8.5.16: extern modules, the `"cosim"` contract, `E0370` to `E0374`.
- `docs/spec/part_vii_stdlib.md` §22.4: `D2A`, `A2D`, `Bidir`.
- `docs/abi/`: ABI §4.2 (record streams, arrays), §7.5 and §8.6 (commit sites, delays), §8.5 (`IRREVERSIBLE`),
  §11 (versioning), §12 (threading), Annex E (Rust authoring).
- `.specs/features/device-plugins/idea.md`; `.specs/features/arduino-simulator/discussion.md` (the PoC's
  gaps; pull-on-read; run to the next I/O point).

## Success Criteria

- [ ] The end-to-end test runs a test firmware in a transient through `Session` and through the CLI, and its
      edges, codes and records match the criteria above.
- [ ] Every refusal and failure of the spec has a test that triggers it and reads its message.
- [ ] Two runs of the end-to-end design compare equal byte for byte.
