# MCU Toolkit Tasks

## Execution Protocol (MANDATORY - do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the per-task cycle, check_proofs, the Verifier and the gates, with the one change the user fixed (below): lanes write and type-check, and one lane builds and runs.

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/mcu-toolkit/design.md`. Its **§13 PARA REVISÃO** (R1 to R22) corrects the text above it for the trunk; where they differ, §13 wins.
**Spec**: `.specs/features/mcu-toolkit/spec.md`, approved by the user on 2026-12-23
**MSL**: `.specs/features/mcu-toolkit/msl-check-trunk/`, the corrected listings; they check and run on the trunk. `msl-check/` is the approved text and no longer checks.
**Status**: In progress. The coordinator accepted R1 to R22 and the defaults of U1 to U4 on 2026-12-24, under the delegation the user gave that day; all of them stay PARA REVISÃO until the user reads them. Phase 1 is being written.
**Base**: `all-join` af54bd8f7, the branch that becomes `main`
**Worktree**: `/home/keslarek/Git/piperine-plan-mcu`, branch `feature/mcu-toolkit`; a lane's is `/home/keslarek/Git/piperine-mcu-<lane>`, branch `mcu-toolkit/<lane>`. The machine's rules are in `/var/tmp/lanes/mcu-brief.md`.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run embedded**: `cargo test -p piperine-embedded --test contract`
**Run mculib**: `cargo test -p piperine-mcu --lib`
**Run device**: `cargo test -p piperine-mcu --test device`
**Run session**: `cargo test -p piperine-api --test session -- mcu_ cosim:: generic_mcu::`
**Run std**: `cargo test -p piperine-language --test std`
**Run embassy**: `cargo test -p piperine-mcu-embassy --test embassy`
**Run boundaries**: `cargo test -p piperine-repository-guards --test boundaries`
**Run book**: `cargo test -p piperine --test book`

## Execution model

- **74 tasks** (13 S, 41 M, 20 L; S is under 150 lines with its tests, M 150 to 400, L 400 to 900). **Sonnet implements, Opus the delicate tasks, Opus verifies.** After three failed verifications of one task, Opus takes it over. Fable writes the Book's chapter and nothing else.
- **Opus implements 16**: T5, T10, T11, T12, T13, T15, T18, T19, T26, T29, T32, T36, T45, T49, T50, T51. What they share: the firmware thread in lockstep, the reaction protocol, `unsafe` or exported symbols, or a fault that gives a wrong value and says nothing.
- **Phase 1 is one lane, serial commits, and type-checks once, at T9.** It owns every line two lanes would both edit: the manifests, the `mod` and `pub use` lines, the public types, the shape of the core, the headers of the MSL modules, the rows of the guards, and one skeleton per file. **A skeleton refuses by name**: `panic!("not built yet (mcu-toolkit T<n>): <what>")` in Rust (the run fails with it), `fatal(…)` in MSL.
- **Phase 2 is 8 lanes with disjoint files.** A lane replaces bodies in its own files and adds private items there. **A signature of T2 to T6 is not changed by a lane: a lane that needs another shape stops and reports.** A lane writes against the other lanes' signatures, not their code, so its session tests may first run at T66, and it says which.
- **A lane type-checks (`cargo check -p <crate> --tests`) and runs no test.** MSL is tried with `piperine check`, and with one `piperine run` at a time on a bench of its own; the trunk's binary embeds the trunk's `std`, so a module of `std/mcu` or `std/bus` is tried in a copy of `msl-check-trunk/`.
- **Phase 3 is the one merge and build lane.** Verifiers and fix rounds come after it. **The full gate runs once**, in T74.
- **A test says what the spec says, never what the code under it does.** An expected value is worked by hand in the test's comment. No free function, no macro, a doc comment on every item, no `unwrap` on a path the user's input reaches, no tolerance added, no new test target.

**The parts.** The user may still schedule a part alone: A is phase 1 with `kernel` (T10 to T17) and `pins`; B is `converters` and T29 to T33; C is T35 to T39 and `wires`; D is T49 to T54; E is T56 to T61; F is T62 and T63; G is T18, T19, T34, T40, T44 and T55; H is phase 5.

### The seams (T5; every lane is written on them)

```rust
impl FirmwareClock {
    /// The firmware time.
    pub fn now(&self) -> Tick;
    /// A HAL call of `kind`: acts at the instant returned, costs the kind's cost, delivers what is pending.
    pub fn call(&self, kind: CallKind) -> Tick;
    /// Blocks until `done` holds, `deadline` at the latest, waiting also for the pads of `pads` (design §3.3).
    pub fn block_until(&self, deadline: Option<Tick>, pads: PadMask, done: &mut dyn FnMut(Tick) -> bool);
    /// Adds a peripheral to the kernel and gives the handle its driver keeps.
    pub fn attach<P: Peripheral + 'static>(&self, peripheral: P) -> Rc<RefCell<P>>;
    /// Runs the peripherals at `now`, after a driver changed one.
    pub fn touch(&self);
    /// Wakes `waker` when `source` is next raised.
    pub fn wake_on(&self, source: InterruptSource, waker: Waker);
}
impl PeripheralBus<'_> {
    pub fn now(&self) -> Tick;
    pub fn window(&self) -> Tick;
    pub fn level(&self, pad: PadIndex) -> PadLevel;
    pub fn edges(&self, pad: PadIndex) -> u32;
    pub fn drive(&mut self, pad: PadIndex, code: DriveCode, at: Tick);
    pub fn pull(&mut self, pad: PadIndex, pull: Pull, at: Tick);
    pub fn sample(&mut self, channel: usize, closed: bool, at: Tick);
    pub fn convert(&mut self, channel: usize, at: Tick) -> u32;       // the number of the conversion
    pub fn converted(&self, channel: usize, number: u32) -> Option<u32>;
    pub fn record(&mut self, stream: RecordStream, bytes: Vec<u8>, at: Tick);
    pub fn raise(&mut self, source: InterruptSource);
    pub fn reset(&mut self, cause: ResetCause);
}
impl Simulated {
    pub fn clock(&self) -> &Rc<FirmwareClock>;
    pub fn claim(&mut self, what: Claim, user: &'static str) -> Result<(), ConfigError>;
}
```

A commit made for a later tick is replaced by a later one of the same site and element with an earlier or equal tick (ABI §9.2), which is what a duty, a break and a reset rely on. Every peripheral with a transaction has `start`, `is_done`, `take` and `source`: the blocking driver waits with `block_until(…, is_done)`, the polled one asks `is_done`, the async one registers with `wake_on(source)`.

### The fixture libraries (T7)

Those of `mcu-cosim`, by the same names, and: `mcu_buck` (modulators); `mcu_shared_bus`, `mcu_sensor` (buses); `mcu_sht4x`, `mcu_ina219`, `mcu_w25q32`, `mcu_ds18b20`, `mcu_pmsx003`, `mcu_legacy` (wires); `mcu_echo_interrupt`, `mcu_echo_polled`, `mcu_echo_async` (styles); `mcu_conformance` (chip); and `mcu_all`, `mcu_pins`, `mcu_converters`, one firmware per lane that chooses its case by the state of the pads at its start (kernel, pins, converters).

---

## Test Coverage Matrix

> From `CLAUDE.md` (zero warnings; a target lives in the crate it exercises; every target opens with `//!`; never weaken an assertion; a re-pin is exact), `crates/piperine-repository-guards/data/target_plan.tsv` (no new target in a crate that has a row) and the tests of `mcu-cosim`.

| Code layer | Required test type | Coverage expectation | Location pattern | Run command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| `piperine-embedded` | integration and refused builds | every type and accessor, both sides | `crates/piperine-embedded/tests/contract.rs` | `Run embedded` |
| Link, clock, limits, commands | unit, on `ScriptedSolver` | each step of the wait, each message, each refusal | inline in their files | `Run mculib` |
| Peripherals and drivers | integration on the digital engine | the edges by tick, against a waveform written by hand | `crates/piperine-mcu/tests/device/<lane>.rs` | `Run device` |
| MSL cells, targets, monitors; a firmware in its circuit | integration through `Session` | every electrical criterion against its formula, every listed edge case | `crates/piperine-api/tests/session/mcu_<lane>.rs` | `Run session` |
| `std::mcu`, `std::bus` as declarations | integration | ports, params, defaults, `where` | `crates/piperine-language/tests/std/{mcu,bus}.rs` | `Run std` |
| `piperine-embedded-esp32` | integration of the description half; the chip half is read as text | the pins against the MSL package | `crates/piperine-embedded-esp32/tests/description.rs` | `Run esp32` |
| `piperine-mcu-embassy` | integration | the clock and the executor | `crates/piperine-mcu-embassy/tests/embassy.rs` | `Run embassy` |
| The arrows of the crates | guard | each arrow | `crates/piperine-repository-guards/tests/boundaries/` | `Run boundaries` |
| Book | listing tests | each listing | `tests/book/mcu.rs` | `Run book` |
| Manifests, skeletons, specs, findings | none | the check, the build and the guards read them | - | the Build line |

## Gate Check Commands

| Gate | When | Commands |
| ---- | ---- | -------- |
| lane | each task of phase 2 | `cargo check -p <crate> --tests` with zero warnings in the lane's files; `piperine check` on what MSL it wrote; `check_commit.py --message` |
| phase | T1 to T9 (one type check, at T9), T65 to T73 | the Build line, then the Run lines of the targets the phase touched |
| full | T74, once | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace`; the buck stage of that README; `check_proofs.py mcu-toolkit`; `validate_verification.py mcu-toolkit` |

---

## Execution Plan

### Phase 1: The contract (one lane, serial commits, type-checks at T9)

```
T1 -> T2
T2 -> T3
T3 -> T4
T4 -> T5
T5 -> T6
T6 -> T7
T7 -> T8
T8 -> T9
```

### Phase 2: The lanes (8, parallel)

Each lane starts from T9's head; the tasks of one lane are written in number order.

```
T10 -> T11
T11 -> T12
T12 -> T13
T13 -> T14
T14 -> T15
T15 -> T16
T16 -> T17
T17 -> T18
T18 -> T19
T20 -> T21
T21 -> T22
T22 -> T23
T23 -> T24
T25 -> T26
T26 -> T27
T27 -> T28
T29 -> T30
T30 -> T31
T31 -> T32
T32 -> T33
T33 -> T34
T35 -> T36
T36 -> T37
T37 -> T38
T38 -> T39
T39 -> T40
T41 -> T42
T42 -> T43
T43 -> T44
T44 -> T45
T45 -> T46
T46 -> T47
T47 -> T48
T49 -> T50
T50 -> T51
T51 -> T52
T52 -> T53
T53 -> T54
T54 -> T55
T56 -> T57
T57 -> T58
T58 -> T59
T59 -> T60
T60 -> T61
T61 -> T62
T62 -> T63
T63 -> T64
```

| Lane | Tasks | For Opus | Files (only this lane edits them after T9) |
| ---- | ----- | -------- | ------------------------------------------ |
| kernel | T10 to T19 | T10, T11, T12, T13, T15, T18, T19 | `piperine-mcu/src/{link,link_messages,isolated_link,clock,reaction,device,shape,simulated,reset,description_check,sketch,firmware,serial,scripted,command/runner}.rs`, `tests/device/{kernel,lifecycle,timing,bench,core_echo}.rs`, `session/{mcu_kernel,cosim}.rs`, `piperine-mcu-fixtures/src/`, `examples/mcu_all.rs` and those of the proof of concept, and the tests outside named in T17 |
| pins | T20 to T24 | none | `std/mcu/{mod,io,pad,chip,logic,supervisor}.msl`, `piperine-mcu/src/{drivers/gpio,peripherals/edge_detector}.rs`, `tests/device/gpio.rs`, `session/{mcu_pins,generic_mcu}.rs`, `piperine-language/tests/std/mcu.rs`, `examples/mcu_pins.rs` |
| converters | T25 to T28 | T26 | `std/mcu/{adc,dac}.msl`, `piperine-mcu/src/{peripherals/adc_sequencer,drivers/adc,drivers/dac}.rs`, `tests/device/converters.rs`, `session/mcu_converters.rs`, `examples/mcu_converters.rs` |
| modulators | T29 to T34 | T29, T32 | `piperine-mcu/src/peripherals/{pwm_timer,countdown,input_capture,quadrature_decoder}.rs`, `src/drivers/{pwm,power_pwm,timer,capture,encoder}.rs`, `tests/device/modulators.rs`, `session/mcu_modulators.rs`, `examples/mcu_buck.rs` |
| buses | T35 to T40 | T36 | `piperine-mcu/src/peripherals/{i2c_controller,i2c_target_port,spi_controller,spi_target_port,can_controller}.rs`, `src/drivers/{i2c,spi,spi_device,can}.rs`, `tests/device/buses.rs`, `session/mcu_buses.rs`, `examples/{mcu_shared_bus,mcu_sensor}.rs` |
| wires | T41 to T48 | T45 | `std/bus/`, `piperine-mcu/src/{peripherals/uart_port,drivers/uart}.rs`, `tests/device/wires.rs`, `session/{mcu_wires,mcu_drivers}.rs`, `piperine-language/tests/std/bus.rs`, the six driver examples |
| styles | T49 to T55 | T49, T50, T51 | `piperine-mcu/src/{interrupts,critical_section,executor}.rs`, `src/drivers/{asynch,polled,watchdog,calendar,random}.rs`, `src/drivers/asynch/`, `src/peripherals/watchdog.rs`, `piperine-mcu-embassy/`, `tests/device/styles.rs`, `session/mcu_styles.rs`, the three echo examples |
| chip | T56 to T64 | none | `piperine-embedded/{src/conformance.rs,src/conformance/,tests/}`, `piperine-embedded-esp32/`, `std/mcu/esp32.msl`, `examples/bench_supply/`, `piperine-mcu/src/{limits,firmware_heap,bin/piperine-mcu,command/size,command/limits_table}.rs`, `tests/device/coverage.rs`, `session/mcu_chip.rs`, `piperine-mcu-fixtures/src/trait_table.rs`, `examples/mcu_conformance.rs` |

Each lane also owns `.specs/features/mcu-toolkit/findings/<lane>.md`: what it decided where the plan was open (under "PARA REVISÃO"), what it could not write or try, each fault it found with a minimal case. `piperine-mcu/src/` holds `lib.rs`, `peripheral.rs`, `peripherals.rs` and `drivers.rs`, which no lane edits: T5 and T6 wrote their `mod` lines.

If fewer agents than lanes are at hand, the order of worth is: kernel, pins, modulators, converters, wires, buses, chip, styles (the user's first design is a digital buck on an ESP32). Nothing runs without `kernel`.

### Phase 3: Merge, build, measure (one lane)

The first build and the first tests.

```
T65 -> T66
T66 -> T67
```

### Phase 4: Defects (after the build, at most three lanes)

Its size is known only after T66 and T67: its tasks are split there from `findings/build.md`, one per red test or group of one cause (T68 is the first number kept for it). An Opus verifier judges each lane of phase 2 here, against its criteria and with mutations, before the documents.

### Phase 5: Documents

```
T69 -> T70
T70 -> T71
T71 -> T72
```

### Phase 6: Verification and close

```
T73 -> T74
T74 -> T75
```

---

## Task Breakdown

### Phase 1: The contract

#### T1: The crates and their dependencies

**What**: The three new members (only `piperine-embedded` in `default-members`) and `exclude` for the two chip binaries (R14). Versions of design §9.1: `piperine-embedded` takes the six trait crates, `embedded-io` and `embedded-io-async` twice (0.7 under their names, 0.6 renamed `embedded-io-06`, `embedded-io-async-06`); `piperine-mcu` takes `piperine-embedded`, `piperine-abi`, `critical-section` and, for its binary, `object` and `rustc-demangle`; it loses `default-features = false`. The drivers of §9.5, `embedded-hal-bus` and `embedded-hal-compat` are dev-dependencies of `piperine-mcu-fixtures`. `cargo fetch` runs once, over the network, with nothing about the user or the project in any request (R13). `baseline.md`: the head, each new crate with its version and licence, and what did not resolve.

**Where**: `Cargo.toml`
**Also touches**: `Cargo.lock`, `crates/piperine-embedded/Cargo.toml`, `crates/piperine-embedded-esp32/Cargo.toml`, `crates/piperine-mcu-embassy/Cargo.toml`, `crates/piperine-mcu/Cargo.toml`, `crates/piperine-mcu-fixtures/Cargo.toml`, `.specs/features/mcu-toolkit/baseline.md`
**Depends on**: None
**Requirement**: EPI-01
**Lane**: contract
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `cargo metadata --offline` succeeds
- [ ] `critical-section` is locked without its feature `std` (its symbols would clash with ours)
- [ ] `baseline.md` lists each new crate of the lock with its licence

**Tests**: none: manifests
**Gate**: phase

**Commit**: `build(mcu): the crates of the toolkit and their dependencies`

---
#### T2: `piperine-embedded`: the traits and the configuration types

**What**: Design §2.1 to §2.3 complete, with the names of R10 and the bound of R11: these files have no body to fill later, so the suite of T60 is the only skeleton this task leaves. The six crates are re-exported as `hal`, `hal_async`, `hal_nb`, `io`, `io_async`, `can` (and `io_06`, `io_async_06`). Every configuration type is `#[non_exhaustive]` with `Default` and `with_…`, in real units. No macro, no dependency of the tree.

**Where**: `crates/piperine-embedded/src/lib.rs`
**Also touches**: `crates/piperine-embedded/src/{chip,asynch,adc,dac,power_pwm,timer,capture,encoder,watchdog,calendar,random,interrupt,bus,configuration,configuration_error}.rs`, `crates/piperine-embedded/src/conformance.rs` and `crates/piperine-embedded/src/conformance/*.rs` (skeletons for T60)
**Depends on**: T1
**Requirement**: EPI-01, EPI-02, EPI-03
**Lane**: contract
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every trait and type of design §2.1 to §2.3 is in the tree with its doc comment
- [ ] `#![no_std]`, and no `macro_rules!` nor macro call

**Tests**: unit: none of its own; T56 holds it
**Gate**: phase

**Commit**: `feat(embedded): the chip, its capabilities and their configuration`

---
#### T3: `piperine-embedded`: `ChipDescription`

**What**: Design §2.4 complete: the description, `ChipDescription::GENERIC` (64 pins, each function on each pin, 16 ADC and 4 DAC channels), the `const fn` accessors that panic in constant evaluation, `check`, `ChipLimits`, `CostTable` (each cost a `u32` of nanoseconds), `AdcLimits` with the reference the package wires (R8). `AdcPin`, `DacPin`, `TimerId`, `BusId`, `PortId` have private fields: only the accessors make them.

**Where**: `crates/piperine-embedded/src/description.rs`
**Also touches**: `crates/piperine-embedded/src/description/generic.rs`
**Depends on**: T2
**Requirement**: PIN-01, PIN-03, PIN-04
**Lane**: contract
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] a `const` built by each accessor type-checks
- [ ] an accessor of a pin without the function panics with the pin's number and the function's name

**Tests**: unit: none of its own; T56 holds it
**Gate**: phase

**Commit**: `feat(embedded): a chip described by constant data`

---
#### T4: `std::mcu` and `std::bus`

**What**: `std/mcu.msl` becomes the directory (R9), `std/bus/` is new and also outside the prelude. The text is that of `msl-check-trunk/src/`, split by file, which already checks and runs: `io` has `McuIo` and `McuCode`; `pad`, `adc`, `dac`, `supervisor` a cell each; `chip` has `Mcu` with **its final header** (the port `reference` and every param of R8, `timax` of R3); `logic` is the module of `benches/logic.msl` over `McuIo`. A module the listings lack (the SPI and UART monitors) is a header whose body is `fatal("… not built yet (mcu-toolkit T43)")`. §22.15 keeps its rules and loses its fences, with a line that T69 rewrites it; the Sources table names the directories. The tests of `GenericMcu` in `tests/std/mcu.rs` are listed in `findings/ported-tests.md` for T24.

**Where**: `crates/piperine-language/src/pom/standard_library.rs`
**Also touches**: `crates/piperine-language/std/{lib,mcu}.msl`, `crates/piperine-language/std/mcu/{mod,io,pad,adc,dac,supervisor,chip,logic,esp32}.msl`, `crates/piperine-language/std/bus/{mod,line,i2c,spi,uart,can,monitor}.msl`, `crates/piperine-language/tests/std/{main,library,mcu,bus}.rs`, `docs/spec/part_vii_stdlib.md`
**Depends on**: T3
**Requirement**: PAD, ADC, TGT (their MSL)
**Lane**: contract
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `msl-check-trunk/benches/` with `kit::` replaced by `std::` pass `piperine check` with `std` given from the tree, or are recorded as unchecked with the reason (the trunk binary embeds its own `std`)
- [ ] `McuIo` has the fields of design §3.6 in that order

**Tests**: none here: `tests/std/` is ported by T24 and T41
**Gate**: phase

**Commit**: `feat(std): the namespaces std::mcu and std::bus`

---
#### T5: The seams of the simulator

**What**: The types of design §3.1 and §3.2 complete (`Site`, `Commit`, `Wake`, `Yield`, `Resume`, `Cause`, `PadMask`, `Peripheral`, `Attention`, `PeripheralBus`), the shape's pins in `McuIo`'s order with the record streams `serial`, `limits` and `reset`, and the core's params (`lookahead`, `watchdog`, `isolated`, `enforce_limits`). The signatures below, each body `panic!("not built yet (mcu-toolkit T<n>): <what>")`, which fails a run by name. The proof of concept's `mcu.rs`, `analog.rs`, `channels.rs`, `digital.rs`, `pwm.rs` leave with this commit; `ported-tests.md` lists each of their tests, and those of `tests/device/`, with the task that ports it: no assertion is lost.

**Where**: `crates/piperine-mcu/src/peripheral.rs`
**Also touches**: `crates/piperine-mcu/src/{lib,link,clock,reaction,device,shape,firmware,simulated,interrupts,critical_section,executor,limits,firmware_heap,scripted,reset,description_check,link_messages,isolated_link,sketch,serial}.rs`, `.specs/features/mcu-toolkit/findings/ported-tests.md`
**Depends on**: T4
**Requirement**: KER, OOP, INT (their seams)
**Lane**: contract
**Size**: L
**Executor**: **Opus implements** (the ABI-facing seam: every lane is written on these signatures); another Opus verifies

**Done when**:
- [ ] the signatures of "The seams" above are in the tree with their doc comments
- [ ] `ported-tests.md` has a row for each `#[test]` removed, with its assertion in one line and its new owner
- [ ] no `unsafe` outside the two ABI exports

**Tests**: none here: the kernel's tests are T10 to T19
**Gate**: phase

**Commit**: `feat(mcu): the seams between the kernel and its peripherals`

---
#### T6: One skeleton per peripheral and per driver

**What**: Each peripheral: its struct, its constructor, the calls its driver makes (`start`, `is_done`, `take`, `source`) and `impl Peripheral`. Each driver: its struct and `impl ProvidesX for Simulated` in the driver's own file, so that no two lanes edit `simulated.rs`. Every body refuses by name as in T5. `drivers/asynch/` and `drivers/polled.rs` belong to the lane `styles` and use only `start`, `is_done`, `take` and `source` of the peripherals.

**Where**: `crates/piperine-mcu/src/peripherals.rs`
**Also touches**: `crates/piperine-mcu/src/peripherals/{edge_detector,adc_sequencer,pwm_timer,i2c_controller,i2c_target_port,spi_controller,spi_target_port,uart_port,can_controller,countdown,input_capture,quadrature_decoder,watchdog}.rs`, `crates/piperine-mcu/src/drivers.rs`, `crates/piperine-mcu/src/drivers/{gpio,adc,dac,pwm,power_pwm,timer,capture,encoder,i2c,spi,spi_device,can,uart,watchdog,calendar,random,polled}.rs`, `crates/piperine-mcu/src/drivers/asynch/{gpio,delay,i2c,spi,uart,adc}.rs`, `crates/piperine-mcu/src/bin/piperine-mcu.rs`, `crates/piperine-mcu/src/command/{runner,size,limits_table}.rs`
**Depends on**: T5
**Requirement**: EPI-06
**Lane**: contract
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `Simulated` implements every capability of `piperine-embedded` (the bodies refuse)
- [ ] `grep -rn 'not built yet (mcu-toolkit' crates/piperine-mcu/src` names a task of phase 2 on every line

**Tests**: none here: each lane's tests
**Gate**: phase

**Commit**: `feat(mcu): a skeleton for each peripheral and driver`

---
#### T7: The files the tests live in

**What**: The `[[example]]` rows and the constants of `McuFixtureLibrary` for every library the lanes need (table "The fixture libraries"), each example a file with its `//!` line and the export. `mcu_io_shape.rs` follows the new `McuIo`. The modules `mcu_{kernel,pins,converters,modulators,buses,wires,drivers,styles,chip}` of the target `session`, and `{kernel,gpio,converters,modulators,buses,wires,styles,coverage}` of the target `device`, each file with its `//!` line only. `Bench` gives the arrays their new counts; `core_echo.rs` answers conversions and can loop a pad to a pad.

**Where**: `crates/piperine-mcu-fixtures/Cargo.toml`
**Also touches**: `crates/piperine-mcu-fixtures/src/{lib,firmwares,fixture_library,bench_designs,heartbeat,mcu_io_shape,trait_table}.rs`, `crates/piperine-mcu-fixtures/examples/*.rs`, `crates/piperine-mcu/tests/device/{main,bench,core_echo}.rs` and a module per lane, `crates/piperine-api/tests/session/main.rs` and its nine `mcu_*.rs`
**Depends on**: T6
**Requirement**: all (the tests' files)
**Lane**: contract
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no `main.rs` and no `Cargo.toml` of a test crate needs an edit in phase 2
- [ ] no new test target (`data/target_plan.tsv`)

**Tests**: none: skeletons of tests
**Gate**: phase

**Commit**: `test(mcu): the modules and libraries of the toolkit's tests`

---
#### T8: The support crates and the guards' tables

**What**: Skeletons of the two crates and of the example (`firmware/`, `sim/`, `esp32/`, `board/`, the tree of the artifact's listing `duo_layout.txt`; `firmware` and `sim` are members, `esp32` is excluded). The arrows: `piperine-embedded` none; `piperine-mcu` on `piperine-embedded` and `piperine-abi`; the support crate on `piperine-embedded`; no core crate on any of them; no chip HAL outside the feature `chip`. The two guards that pin the old features of `piperine-mcu` are rewritten to the new arrows, exactly. The glossary gains the words of the names of T2 to T6 (`sda`, `scl`, `sck`, `mosi`, `miso`, `uart`, `spi`, `gpio`, …); each capability trait gets its row in the worklist. `target_plan.tsv` gains the rows of the new crates (one target each). `KEPT_CRATES` is not touched (R20).

**Where**: `crates/piperine-repository-guards/tests/boundaries/dependency_graph.rs`
**Also touches**: `crates/piperine-repository-guards/tests/boundaries/{crate_boundaries,workspace_shape}.rs`, `crates/piperine-repository-guards/data/{glossary,target_plan}.tsv`, `crates/piperine-repository-guards/worklists/{single_implementor_traits,test_only_items}.tsv`, `crates/piperine-embedded-esp32/src/{lib,description,chip,adc,power_pwm,taken}.rs`, `crates/piperine-mcu-embassy/src/{lib,executor,time_driver}.rs`, `examples/bench_supply/`
**Depends on**: T7
**Requirement**: EPI-07
**Lane**: contract
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] `examples/` keeps to `examples_hold_only_package_sources`
- [ ] each new word of a declared name has its row

**Tests**: `Run boundaries`: `crate_boundaries::the_embedded_crates_define_and_call_no_macro`
**Gate**: phase

**Commit**: `test(guards): the arrows and words of the toolkit`

---
#### T9: The contract type-checks

**What**: The one cargo run of phase 1: `cargo check --workspace --all-targets --offline`, zero warnings, under the machine rules. No test runs. Users of the old API outside `piperine-mcu` (`tests/integrated/mcu_cosim.rs`, `crates/piperine-api/tests/session/{cosim,generic_mcu}.rs`, `crates/piperine-api/tests/host/{sequencing,batch_engine}.rs`, `crates/piperine-cli/tests/commands/cosim.rs`, `crates/piperine-transpile/tests/compile/descriptor_check.rs`) must still type-check: they build MSL text and libraries by name, so a library keeps its name and its firmware. The Handoff gets the head the lanes cut from.

**Where**: `.specs/features/mcu-toolkit/tasks.md`
**Also touches**: what the check needs in the files of T1 to T8
**Depends on**: T8
**Requirement**: all (the contract)
**Lane**: contract
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] zero warnings
- [ ] the signatures the check forced to change are listed in the Handoff, with why

**Tests**: none: a type check
**Gate**: phase

**Commit**: `build(mcu): the contract of the toolkit type-checks`

---
### Phase 2: The lanes

#### Lane `kernel`

#### T10: The link carries one shape

**What**: `FirmwareLink` over the `Yield` and `Resume` of design §3.1: the thread, the stop that unwinds once, the watchdog, the detached threads, all as `mcu-cosim` proved them. The inline tests of the old `link.rs` are ported with their assertions.

**Where**: `crates/piperine-mcu/src/link.rs`
**Also touches**: `crates/piperine-mcu/src/scripted.rs`
**Depends on**: T9
**Requirement**: KER-11
**Lane**: kernel
**Size**: M
**Executor**: **Opus implements** (the firmware thread in lockstep); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] every row of `ported-tests.md` given to T10 is a test here

**Tests**: `Run mculib`: `link::tests::no_yield_within_watchdog_is_reported`
**Gate**: lane

**Commit**: `feat(mcu): the link carries commits and one wake`

---
#### T11: The one wait

**What**: `FirmwareClock::block_until` in the four steps of design §3.3, `call`, `attach`, `touch`; the horizon is `now` while a pad edge is armed. A resume earlier than the firmware's need (a pad changed) goes round the loop. The base of the `edge` counts is that of the first resume (R6).

**Where**: `crates/piperine-mcu/src/clock.rs`
**Also touches**: `crates/piperine-mcu/tests/device/kernel.rs`
**Depends on**: T10
**Requirement**: KER-02, KER-06
**Lane**: kernel
**Size**: L
**Executor**: **Opus implements** (every wait of every peripheral goes through it); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] no other method of the crate yields: `grep` finds one call of the port's yield
- [ ] a condition true at `now` still yields when it asks for the level of this microstep

**Tests**: `Run mculib`: `clock::tests::every_wait_yields_the_earliest_instant_and_the_union_of_the_pads`, `clock::tests::every_kind_of_call_costs_at_least_one_tick`
**Gate**: lane

**Commit**: `feat(mcu): every wait of the firmware is one wait`

---
#### T12: The reaction commits what it is given

**What**: `CoreRun::react`: check the cause, resume, commit each `Commit` at its tick (in increasing instants, so the order of one site holds), commit the wake. The functions that see a change of `edge`, `adc_done` and `brown_out` and fire the events (ABI §7.3). The core knows no PWM, no ADC. A commit past the horizon is a protocol fault.

**Where**: `crates/piperine-mcu/src/reaction.rs`
**Also touches**: `crates/piperine-mcu/src/{shape,device}.rs`, `crates/piperine-mcu/tests/device/kernel.rs`
**Depends on**: T11
**Requirement**: KER-01, KER-03, KER-04
**Lane**: kernel
**Size**: L
**Executor**: **Opus implements** (the reaction protocol of the ABI); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] `grep -nE 'pwm|uart|i2c|spi' reaction.rs device.rs shape.rs` is empty

**Tests**: `Run device`: `kernel::a_peripheral_of_the_test_runs_beside_the_stock_ones`, `kernel::a_level_is_that_of_the_microstep_of_the_wake`, `kernel::a_known_wave_is_committed_ahead_and_wakes_for_nothing`
**Gate**: lane

**Commit**: `feat(mcu): the core commits bytes and knows no peripheral`

---
#### T13: Order and idleness

**What**: The order of an edge and a timed wake of one tick; no wake when nothing is pending; two runs equal bit for bit with a peripheral of each lane taken (that test is green only after the merge, and says so).

**Where**: `crates/piperine-mcu/tests/device/kernel.rs`
**Also touches**: `crates/piperine-mcu/src/clock.rs`, `crates/piperine-mcu-fixtures/examples/mcu_all.rs`, `crates/piperine-api/tests/session/mcu_kernel.rs`
**Depends on**: T12
**Requirement**: KER-05, KER-07, KER-12
**Lane**: kernel
**Size**: M
**Executor**: **Opus implements** (an order that differs between runs is silent); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the idle test counts the reaction's firings, by value

**Tests**: `Run device`: `kernel::an_idle_core_schedules_no_wake_of_its_own`, `kernel::an_edge_and_a_wake_of_one_tick_follow_the_microstep`; `Run session`: `mcu_kernel::two_runs_with_every_peripheral_are_bit_identical`
**Gate**: lane

**Commit**: `feat(mcu): one order at one tick, and silence when idle`

---
#### T14: Claims and costs

**What**: `Simulated::claim`: a pad, a channel, an instance is taken once and by one user, checked against the description. The capability methods return `ConfigError` for what the description lacks; a pad given to two users is the firmware's panic naming both. `CostTable` by `CallKind`, `spend_us`, `uptime_us`.

**Where**: `crates/piperine-mcu/src/simulated.rs`
**Also touches**: `crates/piperine-mcu/tests/device/kernel.rs`, `crates/piperine-api/tests/session/mcu_kernel.rs`
**Depends on**: T13
**Requirement**: KER-08, KER-09, KER-10
**Lane**: kernel
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a cost under one tick of the resolution faults at the start, naming the kind and the resolution

**Tests**: `Run device`: `kernel::a_pad_given_to_two_peripherals_names_the_pad_and_both`, `kernel::a_call_costs_what_its_kind_costs`, `kernel::spend_us_advances_the_firmware_time_and_nothing_else`
**Gate**: lane

**Commit**: `feat(mcu): what is taken is taken once, and a call has its cost`

---
#### T15: Reset and brown-out

**What**: `PeripheralBus::reset(cause)` and the `brown_out` flag: the thread is stopped and joined, every pad released, every pending commit of the old run replaced, a record on `reset` with the cause and `statics: kept` (R18), and the firmware started again from its entry; under brown-out it is held until the supply returns.

**Where**: `crates/piperine-mcu/src/reset.rs`
**Also touches**: `crates/piperine-mcu/src/reaction.rs`, `crates/piperine-api/tests/session/mcu_kernel.rs`
**Depends on**: T14
**Requirement**: CHIP-04
**Lane**: kernel
**Size**: M
**Executor**: **Opus implements** (stops and restarts the thread inside a transient); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] no commit of the old run lands after the reset
- [ ] a reset while a transaction is in flight leaves no pad driven

**Tests**: `Run session`: `mcu_kernel::a_brown_out_holds_the_firmware_and_its_return_starts_it_again`
**Gate**: lane

**Commit**: `feat(mcu): a reset releases the pads and starts the firmware again`

---
#### T16: The description against the MSL chip

**What**: At `start`, `io.pads`, `adc_channels`, `dac_channels`, `adc_bits`, `dac_bits` against `F::DESCRIPTION`; the first difference refuses the run before any step, naming the field and both values.

**Where**: `crates/piperine-mcu/src/description_check.rs`
**Also touches**: `crates/piperine-api/tests/session/mcu_kernel.rs`
**Depends on**: T15
**Requirement**: PIN-06
**Lane**: kernel
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] one case per field, each naming its field

**Tests**: `Run session`: `mcu_kernel::a_chip_that_differs_from_the_description_is_refused_by_name`
**Gate**: lane

**Commit**: `feat(mcu): a chip that is not the one described is refused`

---
#### T17: The firmwares of the proof of concept on the new kernel

**What**: `Sketch` (the `setup` and `loop_once` pair) over `SimulatedFirmware`, `Simulated::console`, and each old firmware and test on the new API. A re-pin is exact and has its reason in `ported-tests.md`: the pads' thresholds, the PWM's phase and the costs change some instants, and nothing else may.

**Where**: `crates/piperine-mcu/src/sketch.rs`
**Also touches**: `crates/piperine-mcu/src/{firmware,serial}.rs`, `crates/piperine-mcu-fixtures/src/{firmwares,heartbeat,bench_designs}.rs`, `crates/piperine-mcu/tests/device/{lifecycle,timing}.rs`, `crates/piperine-api/tests/session/cosim.rs`, `tests/integrated/mcu_cosim.rs`, `crates/piperine-api/tests/{host/sequencing,host/batch_engine,records/extern_records}.rs`, `crates/piperine-cli/tests/commands/cosim.rs`, `crates/piperine-transpile/tests/compile/descriptor_check.rs`
**Depends on**: T16
**Requirement**: KER-13, KER-14
**Lane**: kernel
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] every row of `ported-tests.md` given to T17 is a test here
- [ ] no assertion is looser than before

**Tests**: `Run session`: `mcu_kernel::a_transaction_in_flight_at_the_stop_leaves_no_record_after_it`, `cosim::stale_abi_revision_is_e0372_naming_both`
**Gate**: lane

**Commit**: `feat(mcu): the first firmwares run on the new kernel`

---
#### T18: The messages of the isolated form

**What**: `Yield`, `Resume`, the panic and the stop in a fixed little-endian layout with a length and a revision; a message cut short, too long or of another revision is an error, never a guess.

**Where**: `crates/piperine-mcu/src/link_messages.rs`
**Also touches**: nothing else
**Depends on**: T17
**Requirement**: OOP-01, OOP-03
**Lane**: kernel
**Size**: M
**Executor**: **Opus implements** (bytes that both sides must read alike); another Opus verifies

**Done when**:
- [ ] every field of both messages has a case with a value that is not symmetric in its bytes

**Tests**: unit: `link_messages::tests`, each message there and back; OOP-01 to OOP-03 are proved in T19
**Gate**: lane

**Commit**: `feat(mcu): the link's messages as bytes`

---
#### T19: The firmware in a process of its own

**What**: `isolated: true`: `piperine-mcu runner <library>` (found as R17 says) loads the library and runs the firmware thread; a socket pair carries T18's messages. At the watchdog, at the stop and at the drop the child is killed by its own process id and waited for. Off Unix the param is refused by name.

**Where**: `crates/piperine-mcu/src/isolated_link.rs`
**Also touches**: `crates/piperine-mcu/src/command/runner.rs`, `crates/piperine-api/tests/session/mcu_kernel.rs`
**Depends on**: T18
**Requirement**: OOP-01, OOP-02, OOP-03
**Lane**: kernel
**Size**: L
**Executor**: **Opus implements** (a child process in lockstep, and its end); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] only the child this link started is ever signalled
- [ ] a child that dies by itself is a fault with its exit status

**Tests**: `Run session`: `mcu_kernel::an_isolated_firmware_runs_in_a_child_process`, `mcu_kernel::an_isolated_spinner_is_killed_and_leaves_no_process`, `mcu_kernel::isolation_changes_no_bit`
**Gate**: lane

**Commit**: `feat(mcu): a firmware that hangs can be killed`

---
#### Lane `pins`

#### T20: The pad's driver and pulls

**What**: `McuPadCell` of `msl-check-trunk` completed: driver and pulls against the chip's own `vdd` and `vss`, the leak, `McuPinLeak`. The benches place `McuPadCell` alone, with no firmware, so they judge the cell and not the kernel.

**Where**: `crates/piperine-language/std/mcu/pad.msl`
**Also touches**: `crates/piperine-api/tests/session/mcu_pins.rs`
**Depends on**: T9
**Requirement**: PAD-01, PAD-02, PAD-03, PAD-09
**Lane**: pins
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a bench with `vss` at 1 V: every level is relative to it

**Tests**: `Run session`: `mcu_pins::a_push_pull_pad_is_a_supply_behind_ron_over_its_own_vss`, `mcu_pins::an_open_drain_pad_rises_with_the_rc_of_its_pull_up`, `mcu_pins::a_pull_is_rpull_to_its_rail`, `mcu_pins::an_unconnected_pin_is_no_floating_node`
**Gate**: lane

**Commit**: `feat(std): the pad of the generic chip`

---
#### T21: Thresholds, analog mode and contention

**What**: The thresholds as fractions of the supply, `sense` off, the watched count, and the current check of R2 and R3 (`require` and `overcurrent` after `timax`).

**Where**: `crates/piperine-language/std/mcu/pad.msl`
**Also touches**: `crates/piperine-api/tests/session/mcu_pins.rs`
**Depends on**: T20
**Requirement**: PAD-04, PAD-05, PAD-06
**Lane**: pins
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] an I2C falling edge of 100 pF raises no record; a contention held for 2 µs raises one per pad
- [ ] a released pad raises none, whatever its net does

**Tests**: `Run session`: `mcu_pins::the_thresholds_follow_the_supply`, `mcu_pins::an_analog_pad_has_no_digital_input`, `mcu_pins::two_pads_that_fight_are_a_divider_and_a_record_each`
**Gate**: lane

**Commit**: `feat(std): a pad's thresholds and its current limit`

---
#### T22: GPIO

**What**: `Input`, `Output`, `OpenDrain` over `embedded-hal`, the pin that changes its mode, and `EdgeDetector` (arms `watch`, reports a rising, falling or any edge at the tick of its resume). `is_set_high` reads the handle, not the pad.

**Where**: `crates/piperine-mcu/src/drivers/gpio.rs`
**Also touches**: `crates/piperine-mcu/src/peripherals/edge_detector.rs`, `crates/piperine-mcu/tests/device/gpio.rs`
**Depends on**: T21
**Requirement**: PAD-08, HAL-01
**Lane**: pins
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] every row of `ported-tests.md` given to T22 is a test here
- [ ] an edge that came and went between two resumes is seen by its count

**Tests**: `Run device`: `gpio::a_level_never_decided_is_the_error_unknown`
**Gate**: lane

**Commit**: `feat(mcu): the digital pins of a chip`

---
#### T23: The chip with digital pins

**What**: `McuLogic` over `McuIo` with `pin: [McuPad; N]`, an array of resolved nets, which the trunk runs (R7; `msl-check-trunk/benches/logic.msl`); pulls are weak drives. An electrical pad is placed on one pin with `Bidir`.

**Where**: `crates/piperine-language/std/mcu/logic.msl`
**Also touches**: `crates/piperine-api/tests/session/mcu_pins.rs`
**Depends on**: T22
**Requirement**: PAD-07
**Lane**: pins
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a pull-up against a released pin reads 1, against a strong low 0

**Tests**: `Run session`: `mcu_pins::two_logic_chips_on_one_net_that_fight_read_unknown`
**Gate**: lane

**Commit**: `feat(std): a chip whose pins are digital nets`

---
#### T24: The generic chip and its package

**What**: `Mcu` passes every param of R8 to its cells; `McuSupervisor` with its hysteresis, over its carriers of R1; the package of the generic chip (a struct of 64 nets by name, a module that ties each to its pad). The tests of `generic_mcu.rs` and `tests/std/mcu.rs` move to `Mcu` by `ported-tests.md`: a formula that changed (thresholds, the ADC's settling) is re-pinned from the formula.

**Where**: `crates/piperine-language/std/mcu/chip.msl`
**Also touches**: `crates/piperine-language/std/mcu/supervisor.msl`, `crates/piperine-mcu-fixtures/examples/mcu_pins.rs`, `crates/piperine-api/tests/session/generic_mcu.rs`, `crates/piperine-language/tests/std/mcu.rs`
**Depends on**: T23
**Requirement**: PIN-05, CHIP-01, CHIP-03
**Lane**: pins
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the generic package's fields are the names of `ChipDescription::GENERIC`

**Tests**: `Run std`: `mcu::the_fields_of_a_package_are_the_pins_of_its_description`; `Run session`: `mcu_pins::one_blink_on_two_chips_has_the_levels_and_edges_of_each`, `mcu_pins::a_pad_past_the_description_fails_by_name`
**Gate**: lane

**Commit**: `feat(std): the generic chip takes any number of pads`

---
#### Lane `converters`

#### T25: The ADC's input

**What**: `McuAdcInput` of `msl-check-trunk` (the capacitor starts empty, R4) with offset, gain, the INL table and the seeded noise, over the `reference` node; a reference of 0 V or less is `fatal`, naming the converter and the volts. The benches drive `sample` and `convert` by hand.

**Where**: `crates/piperine-language/std/mcu/adc.msl`
**Also touches**: `crates/piperine-api/tests/session/mcu_converters.rs`
**Depends on**: T9
**Requirement**: ADC-01, ADC-02, ADC-03, ADC-09
**Lane**: converters
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the expected codes are computed by hand in the test's comment, not read from a run

**Tests**: `Run session`: `mcu_converters::a_high_impedance_source_reads_low_by_its_settling_error`, `mcu_converters::the_code_follows_the_formula_over_each_reference`, `mcu_converters::the_noise_is_the_seeds_and_each_channels_own`, `mcu_converters::a_reference_of_zero_volts_fails_the_run_by_name`
**Gate**: lane

**Commit**: `feat(std): an ADC input that has to settle`

---
#### T26: The sequencer

**What**: One queue per converter. A conversion: the switch closes for the channel's sample time, opens, the number of the conversion is committed, and the code is taken only when `adc_done` echoes that number, one conversion time later. A trigger puts its conversion in the queue at the tick of the event. A stream converts at its rate into a ring; a full ring is `Overrun`.

**Where**: `crates/piperine-mcu/src/peripherals/adc_sequencer.rs`
**Also touches**: `crates/piperine-mcu/tests/device/converters.rs`
**Depends on**: T25
**Requirement**: ADC-06, ADC-07
**Lane**: converters
**Size**: L
**Executor**: **Opus implements** (a code given to the wrong conversion is a silent wrong value); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the number wraps past 0, as `mcu-cosim` had it
- [ ] an echo of another number is a protocol fault

**Tests**: `Run device`: `converters::a_channels_sample_time_is_its_own`, `converters::conversions_run_in_the_order_asked`
**Gate**: lane

**Commit**: `feat(mcu): one queue of conversions per converter`

---
#### T27: The four ways to read an ADC

**What**: `OneShot`, `Sequence`, `Triggered`, `SampleStream` over the sequencer, their `ConfigError`s (bits, rate, sample time, a reference the package does not wire), and a resolution under the converter's by dropping low bits.

**Where**: `crates/piperine-mcu/src/drivers/adc.rs`
**Also touches**: `crates/piperine-mcu-fixtures/examples/mcu_converters.rs`, `crates/piperine-mcu/tests/device/converters.rs`, `crates/piperine-api/tests/session/mcu_converters.rs`
**Depends on**: T26
**Requirement**: ADC-04, ADC-05
**Lane**: converters
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] `latest` never waits; `next` blocks to the next triggered conversion and never gives one twice

**Tests**: `Run device`: `converters::a_triggered_conversion_starts_at_the_tick_of_its_event`; `Run session`: `mcu_converters::the_four_traits_share_one_queue`
**Gate**: lane

**Commit**: `feat(mcu): the ADC read once, in sequence, triggered and as a stream`

---
#### T28: The DAC

**What**: `McuDacOutput` over the chip's reference and `dac::AnalogOutput`; a code over the range is an error and changes nothing.

**Where**: `crates/piperine-language/std/mcu/dac.msl`
**Also touches**: `crates/piperine-mcu/src/drivers/dac.rs`, `crates/piperine-api/tests/session/mcu_converters.rs`
**Depends on**: T27
**Requirement**: ADC-08
**Lane**: converters
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the DAC looped to an ADC channel through its `rdac` reads back within the two quantisers

**Tests**: `Run session`: `mcu_converters::the_dac_is_a_level_behind_its_resistance`
**Gate**: lane

**Commit**: `feat(mcu): the DAC through its portable trait`

---
#### Lane `modulators`

#### T29: `PwmTimer`

**What**: A counter with a frequency, an alignment and compare values, edges committed in windows up to the horizon, each rounded to its tick on its own (`mcu-cosim` A2: no drift). A duty is latched at the update point; its commits past that point are replaced, those before it stand. The events (start, centre, compare) are given to whoever subscribed, at their ticks.

**Where**: `crates/piperine-mcu/src/peripherals/pwm_timer.rs`
**Also touches**: `crates/piperine-mcu/tests/device/modulators.rs`
**Depends on**: T9
**Requirement**: PWM-03
**Lane**: modulators
**Size**: L
**Executor**: **Opus implements** (edges committed ahead: a wrong phase or a lost edge is silent); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the old generator's inline tests are ported
- [ ] a duty written one tick before the boundary, on it and one after, three cases by value

**Tests**: `Run device`: `modulators::a_duty_of_zero_or_full_schedules_no_edge`
**Gate**: lane

**Commit**: `feat(mcu): a PWM timer that keeps its phase`

---
#### T30: PWM channels

**What**: `SetDutyCycle` on a channel, two channels of one timer in phase, the complementary output of a timer that has one, and the refusals of what the resolution cannot give.

**Where**: `crates/piperine-mcu/src/drivers/pwm.rs`
**Also touches**: `crates/piperine-mcu/tests/device/modulators.rs`
**Depends on**: T29
**Requirement**: PWM-01, PWM-02
**Lane**: modulators
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the period of `examples` 1 kHz, 200 kHz and one that is not a whole number of ticks

**Tests**: `Run device`: `modulators::a_duty_lands_at_the_boundary_and_the_phase_stays`, `modulators::a_complementary_output_has_its_dead_time_on_each_edge`
**Gate**: lane

**Commit**: `feat(mcu): the PWM channels over embedded-hal`

---
#### T31: The power PWM

**What**: `PowerPwm` over the timer: legs, dead time per edge, edge and centre alignment, the three update points, `period_counts`, idle levels, `enable_outputs`.

**Where**: `crates/piperine-mcu/src/drivers/power_pwm.rs`
**Also touches**: `crates/piperine-mcu/tests/device/modulators.rs`
**Depends on**: T30
**Requirement**: PPW-01, PPW-02, PPW-03, PPW-06
**Lane**: modulators
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] 200 kHz on an 80 MHz timer has 400 counts, edge-aligned

**Tests**: `Run device`: `modulators::a_leg_is_a_pair_with_its_dead_time_in_both_alignments`, `modulators::the_duty_is_quantised_to_the_counts_of_the_period`, `modulators::a_duty_waits_for_its_update_point`, `modulators::a_power_pwm_that_cannot_be_made_names_the_value`
**Gate**: lane

**Commit**: `feat(mcu): the power PWM and its legs`

---
#### T32: The break input

**What**: A watched pad of the timer: at its edge every edge still pending is replaced by the idle levels at that tick, and the legs stay there until `clear`. While it is enabled the horizon is `now`. The filter needs the level held for `filter_ns`.

**Where**: `crates/piperine-mcu/src/peripherals/pwm_timer.rs`
**Also touches**: `crates/piperine-mcu/src/drivers/power_pwm.rs`, `crates/piperine-mcu/tests/device/modulators.rs`
**Depends on**: T31
**Requirement**: PPW-04
**Lane**: modulators
**Size**: M
**Executor**: **Opus implements** (it must act with no firmware call, against edges already committed); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a trip in the dead time, one in the on-time and one on the tick of an edge
- [ ] a break already active when it is enabled trips at once

**Tests**: `Run device`: `modulators::a_break_stops_every_leg_at_its_tick_until_cleared`
**Gate**: lane

**Commit**: `feat(mcu): a break stops the legs without the firmware`

---
#### T33: A converter's loop

**What**: The synchronous buck stage of `msl-check-trunk/src/power.msl` driven by one leg: shoot-through with and without dead time, a comparator on the inductor current to the break pad, and the loop closed by an ADC triggered at the centre.

**Where**: `crates/piperine-api/tests/session/mcu_modulators.rs`
**Also touches**: `crates/piperine-mcu-fixtures/examples/mcu_buck.rs`
**Depends on**: T32
**Requirement**: PPW-05
**Lane**: modulators
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the set point is held within the ADC's step and the ripple, both computed in the test

**Tests**: `Run session`: `mcu_modulators::a_buck_sampled_at_the_centre_holds_its_set_point`
**Gate**: lane

**Commit**: `test(mcu): a digital buck closes its loop`

---
#### T34: Timers, capture and encoder

**What**: `timer::Periodic`, `capture::EdgeCapture` (prescale, period and high counts), `encoder::Quadrature` (four counts a cycle, a filter; an illegal jump counts nothing and is reported).

**Where**: `crates/piperine-mcu/src/peripherals/countdown.rs`
**Also touches**: `crates/piperine-mcu/src/peripherals/{input_capture,quadrature_decoder}.rs`, `crates/piperine-mcu/src/drivers/{timer,capture,encoder}.rs`, `crates/piperine-mcu/tests/device/modulators.rs`
**Depends on**: T33
**Requirement**: EPI-09
**Lane**: modulators
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a capture of the kit's own PWM gives its period in counts exactly

**Tests**: `Run device`: `modulators::a_capture_latches_its_tick_and_an_encoder_follows_the_order`
**Gate**: lane

**Commit**: `feat(mcu): timers, capture and the encoder`

---
#### Lane `buses`

#### T35: I2C: the transaction

**What**: The controller as a state machine over open-drain pads, bit by bit, by the sentences of design §9.2; `I2c<SevenBitAddress>` and `<TenBitAddress>`; an empty operation and adjacent operations of one direction.

**Where**: `crates/piperine-mcu/src/peripherals/i2c_controller.rs`
**Also touches**: `crates/piperine-mcu/src/drivers/i2c.rs`, `crates/piperine-mcu/tests/device/buses.rs`
**Depends on**: T9
**Requirement**: I2C-01, I2C-02, I2C-03, HAL-01
**Lane**: buses
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the pads' waveform of write-then-read is checked bit by bit against one written by hand

**Tests**: `Run device`: `buses::an_i2c_transaction_is_the_waveform_of_its_contract`, `buses::a_ten_bit_address_is_two_bytes`, `buses::a_missing_acknowledge_names_the_address_or_the_data`
**Gate**: lane

**Commit**: `feat(mcu): the I2C controller`

---
#### T36: I2C: stretching, arbitration, timeout

**What**: The high time counts from the instant SCL reads high, by an armed edge; SDA read low where it was released is a lost arbitration, and the bus is let go at once; a line held past the timeout is `Bus`.

**Where**: `crates/piperine-mcu/src/peripherals/i2c_controller.rs`
**Also touches**: `crates/piperine-mcu/tests/device/buses.rs`, `crates/piperine-api/tests/session/mcu_buses.rs`
**Depends on**: T35
**Requirement**: I2C-04, I2C-05, I2C-06
**Lane**: buses
**Size**: M
**Executor**: **Opus implements** (what the controller reads back decides who owns the bus); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] two controllers of one bus: the lower address goes through untouched

**Tests**: `Run device`: `buses::the_loser_of_an_arbitration_lets_the_bus_go`, `buses::a_stretched_clock_is_waited_for_and_not_polled`, `buses::a_clock_held_low_is_a_bus_error`
**Gate**: lane

**Commit**: `feat(mcu): an I2C bus with more than one opinion`

---
#### T37: SPI

**What**: The four modes, both bit orders, words of 8 and 16 bits, `read`, `write`, `transfer`, `transfer_in_place`, `flush`; a write commits its edges ahead and samples nothing.

**Where**: `crates/piperine-mcu/src/peripherals/spi_controller.rs`
**Also touches**: `crates/piperine-mcu/src/drivers/spi.rs`, `crates/piperine-mcu/tests/device/buses.rs`
**Depends on**: T36
**Requirement**: SPI-01, SPI-02, HAL-02, HAL-01
**Lane**: buses
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] one table of expected edges per mode, written by hand

**Tests**: `Run device`: `buses::each_spi_mode_clocks_and_samples_at_its_edges`, `buses::a_write_wakes_for_nothing`, `buses::a_bus_that_cannot_be_made_names_value_and_resolution`
**Gate**: lane

**Commit**: `feat(mcu): the SPI controller`

---
#### T38: SPI devices, and `embedded-hal-bus`

**What**: The kit's `SpiDevice` over bus, chip select and delay (R12), and the wrappers of `embedded-hal-bus` over the kit's bus, pins and delay.

**Where**: `crates/piperine-mcu/src/drivers/spi_device.rs`
**Also touches**: `crates/piperine-mcu-fixtures/examples/mcu_shared_bus.rs`, `crates/piperine-api/tests/session/mcu_buses.rs`
**Depends on**: T37
**Requirement**: SPI-03, BUS-01
**Lane**: buses
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] an operation that fails still flushes and lets the chip select go

**Tests**: `Run device`: `buses::a_device_transaction_deselects_also_after_a_failure`; `Run session`: `mcu_buses::the_wrappers_of_embedded_hal_bus_move_the_same_pads`
**Gate**: lane

**Commit**: `feat(mcu): devices on a shared bus`

---
#### T39: The target side in Rust

**What**: `I2cTargetPort` (address, stretching while the firmware prepares its bytes) and `SpiTargetPort`, on inherent methods of `Simulated`: no portable trait exists.

**Where**: `crates/piperine-mcu/src/peripherals/i2c_target_port.rs`
**Also touches**: `crates/piperine-mcu/src/peripherals/spi_target_port.rs`, `crates/piperine-mcu-fixtures/examples/mcu_sensor.rs`, `crates/piperine-api/tests/session/mcu_buses.rs`
**Depends on**: T38
**Requirement**: TGT-05
**Lane**: buses
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the target's firmware is an ordinary `SimulatedFirmware`

**Tests**: `Run session`: `mcu_buses::a_sensor_that_is_a_firmware_answers_over_both_buses`
**Gate**: lane

**Commit**: `feat(mcu): a part written as a firmware`

---
#### T40: CAN

**What**: Frames of both identifiers, data and remote, bit stuffing, CRC-15, the acknowledge slot, arbitration, automatic retry; `embedded_can::{nb, blocking}::Can` and the type `CanFrame`.

**Where**: `crates/piperine-mcu/src/peripherals/can_controller.rs`
**Also touches**: `crates/piperine-mcu/src/drivers/can.rs`, `crates/piperine-api/tests/session/mcu_buses.rs`
**Depends on**: T39
**Requirement**: CAN-01, CAN-02, CAN-03
**Lane**: buses
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the stuffed bits and the CRC of one frame are compared with one worked by hand from ISO 11898-1

**Tests**: `Run device`: `buses::a_can_frame_of_each_kind_goes_through`, `buses::a_frame_alone_on_the_bus_is_not_acknowledged`; `Run session`: `mcu_buses::the_lower_identifier_wins_and_the_other_retries`
**Gate**: lane

**Commit**: `feat(mcu): the CAN controller`

---
#### Lane `wires`

#### T41: The I2C target in MSL

**What**: `I2cTarget` with reads of many bytes, the ten-bit address, a configured stretch and the controller's NACK, from the sketch of design §5.2. The benches drive it with the hand-made controller of `msl-check-trunk/benches/i2c.msl`.

**Where**: `crates/piperine-language/std/bus/i2c.msl`
**Also touches**: `crates/piperine-language/std/bus/line.msl`, `crates/piperine-language/tests/std/bus.rs`, `crates/piperine-api/tests/session/mcu_wires.rs`
**Depends on**: T9
**Requirement**: TGT-02
**Lane**: wires
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a target whose address is not on the bus never drives SDA

**Tests**: `Run session`: `mcu_wires::a_target_acknowledges_its_address_and_stretches_the_clock`
**Gate**: lane

**Commit**: `feat(std): an I2C target`

---
#### T42: The SPI target and the UART end in MSL

**What**: `SpiTarget` in the four modes; `UartEnd` with its data bits, parity and stop bits, one record per byte, and the byte the host drives into `host_tx` (the same byte twice is two frames: a count beside the value).

**Where**: `crates/piperine-language/std/bus/spi.msl`
**Also touches**: `crates/piperine-language/std/bus/uart.msl`, `crates/piperine-api/tests/session/mcu_wires.rs`
**Depends on**: T41
**Requirement**: TGT-01, TGT-04
**Lane**: wires
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a deselected SPI target leaves MISO free

**Tests**: `Run session`: `mcu_wires::each_far_end_gives_and_takes_its_bytes`, `mcu_wires::a_byte_of_the_host_is_a_frame_on_the_line`
**Gate**: lane

**Commit**: `feat(std): an SPI target and the end of a serial line`

---
#### T43: The monitors

**What**: `I2cMonitor` (a record per transaction: address, direction, bytes, acknowledges), `SpiMonitor`, `UartMonitor`; nothing is emitted before the first settling (R6).

**Where**: `crates/piperine-language/std/bus/monitor.msl`
**Also touches**: `crates/piperine-api/tests/session/mcu_wires.rs`
**Depends on**: T42
**Requirement**: TGT-03
**Lane**: wires
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the first record of an idle bus is that of its first real start

**Tests**: `Run session`: `mcu_wires::each_monitor_records_what_went_by`
**Gate**: lane

**Commit**: `feat(std): a monitor for each bus`

---
#### T44: The CAN transceiver

**What**: `CanTransceiver` with the hysteresis of its receiver.

**Where**: `crates/piperine-language/std/bus/can.msl`
**Also touches**: `crates/piperine-api/tests/session/mcu_wires.rs`
**Depends on**: T43
**Requirement**: CAN-04
**Lane**: wires
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a pair with one terminator has a slower recessive edge, by its RC

**Tests**: `Run session`: `mcu_wires::a_can_pair_is_dominant_or_recessive`
**Gate**: lane

**Commit**: `feat(std): a CAN transceiver`

---
#### T45: The UART

**What**: The transmitter commits its frames ahead. The receiver arms the start edge, samples each bit at its centre, checks the start bit again at its own centre, and pushes to a buffer of the configured depth; a fault stays with the byte it belongs to and is given by the read that reaches it.

**Where**: `crates/piperine-mcu/src/peripherals/uart_port.rs`
**Also touches**: `crates/piperine-mcu/tests/device/wires.rs`
**Depends on**: T44
**Requirement**: IO-02, IO-03, IO-04, IO-05
**Lane**: wires
**Size**: M
**Executor**: **Opus implements** (a byte sampled at the wrong instant is a plausible wrong byte); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] bytes 0x00, 0xFF, 0x55 and 0xA3 back to back, with each parity
- [ ] a frame that starts at the tick the previous stop bit ends

**Tests**: `Run device`: `wires::a_byte_is_sampled_at_the_centre_of_its_bits`, `wires::each_fault_of_a_frame_is_the_error_of_the_next_read`, `wires::an_idle_line_schedules_no_wake`, `wires::ends_of_two_baud_rates_report_their_frames`
**Gate**: lane

**Commit**: `feat(mcu): the UART's transmitter and receiver`

---
#### T46: The UART's traits

**What**: `embedded-io` 0.6 and 0.7 (`Read`, `BufRead`, `Write`, `ReadReady`, `WriteReady`), `embedded_hal_nb::serial::{Read, Write}`, the two halves.

**Where**: `crates/piperine-mcu/src/drivers/uart.rs`
**Also touches**: `crates/piperine-mcu/tests/device/wires.rs`
**Depends on**: T45
**Requirement**: IO-01
**Lane**: wires
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] one generic function per trait and version, called on the handle

**Tests**: `Run device`: `wires::the_uart_speaks_every_serial_trait`
**Gate**: lane

**Commit**: `feat(mcu): the UART through embedded-io`

---
#### T47: Unmodified drivers: I2C and SPI

**What**: `sht4x` against `Sht4xModel`, `ina219` and `w25q32jv` against models of the test over `std::bus`; each asserts a value the driver decoded from the target's registers. The pull-up of 100 kΩ at 400 kHz turns the first into its error.

**Where**: `crates/piperine-api/tests/session/mcu_drivers.rs`
**Also touches**: `crates/piperine-mcu-fixtures/examples/{mcu_sht4x,mcu_ina219,mcu_w25q32}.rs`
**Depends on**: T46
**Requirement**: DRV-01
**Lane**: wires
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the driver crates are those of crates.io, with no patch
- [ ] the rise time from 30 % to 70 % is 0.8473·R·C within the transient's tolerance

**Tests**: `Run session`: `mcu_drivers::a_pull_up_too_large_is_the_drivers_error`, `mcu_drivers::a_large_pull_up_is_a_bus_fault`, `mcu_drivers::the_current_monitor_and_the_flash_drivers_read_their_models`
**Gate**: lane

**Commit**: `test(mcu): drivers of crates.io over I2C and SPI`

---
#### T48: Unmodified drivers: 1-Wire, serial and the 0.2 line

**What**: `one-wire-bus` with `ds18b20` on one open-drain pin, `pmsx003` over `embedded-io` 0.6, and a 0.2-only driver through `embedded-hal-compat`.

**Where**: `crates/piperine-api/tests/session/mcu_drivers.rs`
**Also touches**: `crates/piperine-mcu-fixtures/examples/{mcu_ds18b20,mcu_pmsx003,mcu_legacy}.rs`
**Depends on**: T47
**Requirement**: LEG-01, DRV-01
**Lane**: wires
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the 0.2 driver chosen depends on `embedded-hal` 0.2 alone, and the test's comment says which and why

**Tests**: `Run session`: `mcu_drivers::a_driver_of_the_old_line_runs_through_compat`, `mcu_drivers::the_one_wire_and_the_serial_drivers_read_their_models`
**Gate**: lane

**Commit**: `test(mcu): drivers over one wire, a serial line and compat`

---
#### Lane `styles`

#### T49: Interrupts

**What**: `InterruptDispatch`: sources, handlers (a plain `fn`, or a closure through `Simulated`), pending ones in the order of their causes, delivered at a call's end or inside the wait at the instant of the cause; a handler does not interrupt a handler. Enabling a pad's edge arms it.

**Where**: `crates/piperine-mcu/src/interrupts.rs`
**Also touches**: `crates/piperine-mcu/tests/device/styles.rs`
**Depends on**: T9
**Requirement**: INT-01, INT-02, INT-04, INT-05
**Lane**: styles
**Size**: L
**Executor**: **Opus implements** (a handler run early, late or twice is silent); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a cause raised twice before its delivery runs the handler once, as a chip's pending flag does
- [ ] a source disabled while pending does not run

**Tests**: `Run device`: `styles::a_handler_runs_at_the_boundary_or_inside_the_wait`, `styles::an_armed_edge_makes_every_call_a_meeting_point`; `Run session`: `mcu_styles::a_panic_in_a_handler_or_a_task_is_the_firmwares`, `mcu_styles::a_handler_that_never_returns_names_its_interrupt`
**Gate**: lane

**Commit**: `feat(mcu): interrupts at the instant of their cause`

---
#### T50: The critical section

**What**: `_critical_section_1_0_acquire` and `_release` by hand, nested, on the firmware's own thread; called off a firmware thread (a unit test of a driver) they are a plain lock. Each `unsafe` has its reason.

**Where**: `crates/piperine-mcu/src/critical_section.rs`
**Also touches**: `crates/piperine-mcu/tests/device/styles.rs`
**Depends on**: T49
**Requirement**: INT-03
**Lane**: styles
**Size**: S
**Executor**: **Opus implements** (exported symbols, and `unsafe`); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the two symbols are defined once in a library that links every driver of T47 and T48

**Tests**: `Run device`: `styles::a_critical_section_holds_the_handlers_back_in_order`
**Gate**: lane

**Commit**: `feat(mcu): the critical section of the firmware's thread`

---
#### T51: The executor

**What**: `Simulated::block_on` and `TaskSet` over `std::task::Wake`, tasks polled in order, a poll costing its call; with every task pending the thread is in the one wait. A wake that fires during a poll is not lost.

**Where**: `crates/piperine-mcu/src/executor.rs`
**Also touches**: `crates/piperine-mcu/tests/device/styles.rs`
**Depends on**: T50
**Requirement**: ASY-02, ASY-04
**Lane**: styles
**Size**: M
**Executor**: **Opus implements** (a lost wake is a hang or a late task); another Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a waker cloned and kept by a peripheral after its task ended wakes nobody

**Tests**: `Run device`: `styles::an_idle_executor_is_in_the_one_wait`, `styles::two_tasks_run_side_by_side`
**Gate**: lane

**Commit**: `feat(mcu): an executor that sleeps with the solver`

---
#### T52: The async forms

**What**: Every trait of `embedded-hal-async` and of `embedded-io-async` 0.6 and 0.7 on the same handles, and `AsyncOneShot`. A future dropped in the middle of a transaction leaves the bus released.

**Where**: `crates/piperine-mcu/src/drivers/asynch.rs`
**Also touches**: `crates/piperine-mcu/src/drivers/asynch/{gpio,delay,i2c,spi,uart,adc}.rs`, `crates/piperine-api/tests/session/mcu_styles.rs`, `crates/piperine-mcu-fixtures/examples/mcu_echo_async.rs`
**Depends on**: T51
**Requirement**: ASY-01, ASY-03
**Lane**: styles
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the async I2C moves the same pads at the same ticks as the blocking one, the polls' cost aside

**Tests**: `Run device`: `styles::every_async_trait_runs_on_the_same_handles`; `Run session`: `mcu_styles::an_awaited_edge_wakes_at_its_crossing`
**Gate**: lane

**Commit**: `feat(mcu): the async traits on the same peripherals`

---
#### T53: The polled forms

**What**: `embedded_hal_nb::spi::FullDuplex`, and the UART echo of the story written in the three styles.

**Where**: `crates/piperine-mcu/src/drivers/polled.rs`
**Also touches**: `crates/piperine-mcu-fixtures/examples/{mcu_echo_polled,mcu_echo_interrupt}.rs`, `crates/piperine-api/tests/session/mcu_styles.rs`
**Depends on**: T52
**Requirement**: NB-01
**Lane**: styles
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the three echoes give the same bytes

**Tests**: `Run device`: `styles::a_polled_call_would_block_and_costs_a_poll`
**Gate**: lane

**Commit**: `feat(mcu): the polled SPI, and one echo in three styles`

---
#### T54: Embassy

**What**: `Executor::run` over the raw executor, `__pender`, `_embassy_time_now`, `_embassy_time_schedule_wake` by hand. No macro of Embassy is called: the test's tasks use `TaskStorage`. No feature that turns on `critical-section/std`.

**Where**: `crates/piperine-mcu-embassy/src/executor.rs`
**Also touches**: `crates/piperine-mcu-embassy/src/{lib,time_driver}.rs`, `crates/piperine-mcu-embassy/tests/embassy.rs`
**Depends on**: T53
**Requirement**: ASY-05
**Lane**: styles
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] `Timer::after_millis(10)` ends 10 ms of simulated time later, by the tick

**Tests**: `Run embassy`: `an_embassy_task_waits_in_simulated_time`
**Gate**: lane

**Commit**: `feat(mcu-embassy): run Embassy on the simulated clock`

---
#### T55: Watchdog, calendar and random

**What**: `Watchdog` calls `PeripheralBus::reset` at its timeout; the calendar counts simulated seconds with an alarm; the random source is seeded by the core, the same at every run.

**Where**: `crates/piperine-mcu/src/peripherals/watchdog.rs`
**Also touches**: `crates/piperine-mcu/src/drivers/{watchdog,calendar,random}.rs`, `crates/piperine-api/tests/session/mcu_styles.rs`
**Depends on**: T54
**Requirement**: EPI-08
**Lane**: styles
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a watchdog fed on its last tick does not reset

**Tests**: `Run session`: `mcu_styles::a_watchdog_not_fed_starts_the_firmware_again`
**Gate**: lane

**Commit**: `feat(mcu): the watchdog, the calendar and the random source`

---
#### Lane `chip`

#### T56: The contract of `piperine-embedded`, held

**What**: A second chip type of the tests that is not `Simulated`; generic functions over each trait; builds that must fail, compiled by `cargo check` on a small crate in its own target directory as `McuFixtureLibrary` does, their messages pinned by the lines that name the chip, the trait or the pin.

**Where**: `crates/piperine-embedded/tests/contract.rs`
**Also touches**: `crates/piperine-embedded/tests/{second_chip,refused_build}.rs` as its modules, `crates/piperine-embedded/tests/refused/*.rs`
**Depends on**: T9
**Requirement**: EPI-01, EPI-02, EPI-03, EPI-04, EPI-05, PIN-01, PIN-03, PIN-04
**Lane**: chip
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] each refused build also has its accepted twin, so that it fails for the reason it says

**Tests**: `Run embedded`: `a_type_of_the_original_crates_meets_the_re_exports`, `a_second_chip_implements_every_capability`, `every_configuration_has_a_default_in_real_units`, `refused_build::a_missing_capability_names_the_chip_and_the_trait`, `the_escape_hatch_gives_the_native_peripherals`, `the_generic_description_is_a_constant`, `refused_build::a_pin_without_the_function_stops_the_build_at_its_line`, `what_the_description_lacks_is_an_error_naming_it`
**Gate**: lane

**Commit**: `test(embedded): the contract of the base crate`

---
#### T57: The ESP32-WROOM-32E described

**What**: The constant and the MSL package with a field per pin of the module, its strapping pins and `en` with `McuPinLeak`, the input-only pins 34 to 39, the ADC and DAC channels on their pads, the limits. Each number is read from Espressif's datasheet, named with its revision in both files; a number the datasheet does not give is marked as an estimate where it stands.

**Where**: `crates/piperine-embedded-esp32/src/description.rs`
**Also touches**: `crates/piperine-language/std/mcu/esp32.msl`, `crates/piperine-embedded-esp32/tests/description.rs`, `crates/piperine-api/tests/session/mcu_chip.rs`
**Depends on**: T56
**Requirement**: PIN-02, CHIP-02
**Lane**: chip
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the channel-to-pad table of the MSL and that of the constant are compared by a test
- [ ] no number is written from memory

**Tests**: `Run esp32`: `the_module_names_its_datasheet_and_its_pins`; `Run session`: `mcu_chip::both_packages_run_the_same_blink`
**Gate**: lane

**Commit**: `feat(embedded-esp32): the ESP32-WROOM-32E as data`

---
#### T58: The support crate's chip half

**What**: `Esp32` behind the feature `chip`: GPIO, I2C, UART, the one-shot ADC and the power PWM over `esp-hal` 1.3.0, by the artifact's listings `support_chip.rs` and `support_orphan.rs`. It is written from the crate's published source, and **no machine of this repository compiles it** (R14): each `esp-hal` item used is cited in a comment of `findings/chip.md` with the file it was read in.

**Where**: `crates/piperine-embedded-esp32/src/chip.rs`
**Also touches**: `crates/piperine-embedded-esp32/src/{lib,taken,adc,power_pwm}.rs`, `crates/piperine-embedded-esp32/tests/description.rs`
**Depends on**: T57
**Requirement**: DUO-02, DUO-03
**Lane**: chip
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the host build of the crate without `chip` has no `esp-hal` in `cargo tree`
- [ ] `findings/chip.md` says the half is not compiled

**Tests**: `Run esp32`: `the_chip_half_implements_the_five_capabilities`, `the_description_half_has_no_chip_hal_in_its_graph`
**Gate**: lane

**Commit**: `feat(embedded-esp32): the ESP32 as a chip`

---
#### T59: One firmware, two targets

**What**: The bench supply of the artifact's listings `duo_*`: a `no_std` library generic over the chip, the simulator's `cdylib`, the ESP32 binary, and its board in MSL. No `cfg`, feature or chip name in the library.

**Where**: `examples/bench_supply/firmware/src/lib.rs`
**Also touches**: `examples/bench_supply/firmware/src/{boards,control}.rs`, `examples/bench_supply/{sim,esp32,board}/`, `crates/piperine-api/tests/session/mcu_chip.rs`
**Depends on**: T58
**Requirement**: DUO-01, DUO-05
**Lane**: chip
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the two binaries are a few lines each and call the same function

**Tests**: `Run session`: `mcu_targets::the_chapter_bench_supply_run_prints_its_table`, `mcu_chip::the_bench_supply_builds_for_a_second_chip`, `mcu_chip::the_bench_supply_reads_its_sensor_and_reports`
**Gate**: lane

**Commit**: `feat(examples): a bench supply for the simulator and the ESP32`

---
#### T60: The conformance suite

**What**: `Suite::run(chip, &jig)`: a check per capability behaviour, `PASS name` or `FAIL name: detail` on a serial port, each with its stated tolerance; `Jig` names the jumpers; its doc is the table of jumpers a user builds.

**Where**: `crates/piperine-embedded/src/conformance.rs`
**Also touches**: `crates/piperine-embedded/src/conformance/{gpio,converters,modulators,buses,report}.rs`, `crates/piperine-embedded-esp32/binaries/conformance/`
**Depends on**: T59
**Requirement**: CNF-01, CNF-03
**Lane**: chip
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a check whose jumper is absent fails naming the jumper, and the suite goes on

**Tests**: `Run embedded`: `the_suite_reports_a_line_per_check`, `every_jumper_of_the_jig_is_documented`
**Gate**: lane

**Commit**: `feat(embedded): a conformance suite for any chip`

---
#### T61: The suite on the simulated chip

**What**: The jig as an MSL board with the ESP32's package; then the same with one jumper removed.

**Where**: `crates/piperine-api/tests/session/mcu_chip.rs`
**Also touches**: `crates/piperine-mcu-fixtures/examples/mcu_conformance.rs`
**Depends on**: T60
**Requirement**: CNF-02
**Lane**: chip
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the pass is read line by line: every check of the suite is there

**Tests**: `Run session`: `mcu_chip::the_suite_passes_on_the_jig`, `mcu_chip::a_missing_jumper_is_named_and_the_suite_goes_on`
**Gate**: lane

**Commit**: `test(mcu): the conformance suite passes in the simulator`

---
#### T62: The estimate of the limits

**What**: Flash from the symbols of the loaded library by crate name (without `std`, the backend and the ABI), static RAM, the deepest stack mark at HAL calls, the peak of `FirmwareHeap`, times a factor per architecture, as records on `limits` (R15, R16). No factor is known, so every architecture says `not calibrated` with the host's raw numbers; the table where a factor goes holds the firmwares it was fitted on and its spread.

**Where**: `crates/piperine-mcu/src/limits.rs`
**Also touches**: `crates/piperine-mcu/src/{firmware_heap,command/limits_table}.rs`, `crates/piperine-api/tests/session/mcu_chip.rs`
**Depends on**: T61
**Requirement**: LIM-01, LIM-02, LIM-03, LIM-04, LIM-06
**Lane**: chip
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] every estimate is marked as one, and says whether the library was built with optimisation
- [ ] a library with no symbols says so and gives no number

**Tests**: `Run session`: `mcu_chip::the_table_of_limits_holds_the_hosts_bytes_to_each_limit`, `mcu_chip::a_constant_of_one_mebibyte_is_in_the_flash_bytes`, `mcu_chip::over_the_limit_warns_or_fails_as_asked`, `mcu_chip::a_count_or_a_rate_the_chip_lacks_is_refused`; `Run mculib`: `limits::tests::an_architecture_without_a_factor_is_not_calibrated`
**Gate**: lane

**Commit**: `feat(mcu): a rough idea of whether the firmware fits`

---
#### T63: The exact size of a real build

**What**: `piperine-mcu size <elf> --chip <name>`: the sections of an ELF against the same limits; an unknown chip lists the known ones.

**Where**: `crates/piperine-mcu/src/command/size.rs`
**Also touches**: `crates/piperine-mcu/src/bin/piperine-mcu.rs`
**Depends on**: T62
**Requirement**: LIM-05
**Lane**: chip
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] the test writes its own small 32-bit ELF with `object`

**Tests**: `Run mculib`: `command::size::tests::the_sections_of_an_elf_are_held_to_the_limits`
**Gate**: lane

**Commit**: `feat(mcu): the sections of a real build against the limits`

---
#### T64: The list of traits, held

**What**: The table of design §9: each trait of the six crates, its version, its handle and its contract test, held against `Cargo.lock` and against the traits the locked sources declare; `Seek` with its reason. A generic function per trait and per capability, called with the kit's handle.

**Where**: `crates/piperine-mcu/tests/device/coverage.rs`
**Also touches**: `crates/piperine-mcu-fixtures/src/trait_table.rs`
**Depends on**: T63
**Requirement**: HAL-01, EPI-06
**Lane**: chip
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] a trait added to a crate's source, a version moved or a test renamed fails it, each tried on planted text

**Tests**: `Run device`: `coverage::every_trait_has_a_handle_and_a_contract_test`, `coverage::the_simulated_chip_has_every_capability`
**Gate**: lane

**Commit**: `test(mcu): the coverage of embedded-hal is a table`

---
### Phase 3: Merge, build, measure

#### T65: Merge the lanes

**What**: The eight branches into `feature/mcu-toolkit` with `git merge --no-ff`, in any order. A conflict is a lane that left its list: reported, not resolved by hand.

**Where**: `.specs/features/mcu-toolkit/findings/merge.md`
**Also touches**: whatever a merge needs; no lane file by hand
**Depends on**: T19, T24, T28, T34, T40, T48, T55, T64
**Requirement**: all
**Lane**: merge
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] eight merges, each with its head
- [ ] `git diff --stat` from T9 touches only files of the lanes table

**Tests**: none: the build is T66
**Gate**: phase

**Commit**: `docs(specs): the lanes of the toolkit merged`

---
#### T66: The joint build and the first run of the tests

**What**: The Build line, then each Run line once. A compile error is fixed where it is, each fix a commit; a red test is a row of `build.md` with its message and goes to phase 4. No assertion is weakened.

**Where**: `.specs/features/mcu-toolkit/findings/build.md`
**Also touches**: the files the compile errors name
**Depends on**: T65
**Requirement**: all
**Lane**: merge
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] zero warnings
- [ ] `grep -rn 'not built yet (mcu-toolkit' crates/` is empty
- [ ] each Run line ran once

**Tests**: every Run line of the header
**Gate**: phase

**Commit**: `docs(specs): the first build of the toolkit`

---
#### T67: The cost of a meeting point, and of silence

**What**: The measure design §11 asks for (R21): the time of one meeting point and of one edge on the reader bench, and of the 64 pads' threshold unknowns (R1), recorded with the machine's load. The success criterion on idle buses as a test: 1 s with UART, I2C and SPI taken and idle takes no more accepted steps than without them.

**Where**: `crates/piperine-api/tests/session/mcu_kernel.rs`
**Also touches**: `.specs/features/mcu-toolkit/findings/speed.md`
**Depends on**: T66
**Requirement**: success criterion "idle buses"; KER-05
**Lane**: merge
**Size**: M
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `speed.md` has the numbers with their command lines
- [ ] the idle test compares two counts of steps

**Tests**: integration: `mcu_kernel::three_idle_buses_add_no_accepted_step`
**Gate**: phase

**Commit**: `test(mcu): idle buses cost no step`

---
### Phase 5: Documents

#### T69: Part VII: `std::mcu` and `std::bus`

**What**: §22.15 rewritten and §22.16 new, each rule with its number and each fence verbatim from the file; the excerpt guard reads the two directories, forward and in reverse. The mark of `mcu-cosim` on §22.15 stays until T70.

**Where**: `docs/spec/part_vii_stdlib.md`
**Also touches**: `docs/spec/{index,appendix_h_library}.md`, `crates/piperine-language/tests/std/excerpts.rs`
**Depends on**: T67
**Requirement**: DOC-03
**Lane**: documents
**Size**: L
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] every item of `std/mcu/` and `std/bus/` is in a fence, held by the guard

**Tests**: `Run std`: `excerpts::every_item_of_the_mcu_and_bus_directories_is_in_a_fence`
**Gate**: phase

**Commit**: `docs(spec): the MCU toolkit and the buses in Part VII`

---
#### T70: The marks of `mcu-cosim`

**What**: `review.md`: each PARA REVISÃO of `mcu-cosim` (Part III §8.5.9 to §8.5.11, Part VII §22.15, ABI §1.6 and §11.5, A1 to A7) with its text, what the code does and a proposal, in one page for the user. A mark is removed only by the user's answer, written there in their words. A mark of another feature in the same file stays.

**Where**: `docs/spec/part_iii_structure.md`
**Also touches**: `docs/abi/{part_i_packaging,part_iv_conformance}.md`, `.specs/features/mcu-toolkit/review.md`
**Depends on**: T69
**Requirement**: DOC-01
**Lane**: documents
**Size**: S
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] no mark removed without an answer

**Tests**: the command of its check
**Gate**: phase

**Commit**: `docs(spec): the marks of mcu-cosim are answered`

---
#### T71: The Book's chapter

**What**: A chapter that goes from a blink to the bench supply on both targets: pins as nets, a sensor on a bus, the ADC and the power PWM, the three styles, limits as an estimate, and the two command lines. It says what the simulator does not claim: cycle times, statics after a reset (R18), the first chip untested here. The versions of the chip's tools are those the user tried; until then the text says they were not.

**Where**: `docs/book/content.html`
**Also touches**: `tests/book/{main,mcu}.rs`, `tests/book/inventory.tsv`
**Depends on**: T70
**Requirement**: DOC-02, DUO-04
**Lane**: documents
**Size**: L
**Executor**: Fable writes (the user's rule: the Book is Fable's); Opus verifies

**Done when**:
- [ ] the tests below are written, each failing when its claim is broken
- [ ] each listing is a test of `tests/book/` and a row of the inventory
- [ ] examples are spread through the text, not listed at its end

**Tests**: `Run book`: `mcu::every_listing_of_the_chapter_is_run`, `mcu::the_two_command_lines_are_in_the_chapter`
**Gate**: phase

**Commit**: `docs(book): a firmware in the circuit`

---
#### T72: The records of the repository

**What**: The rows of the three crates in `CLAUDE.md` and `KEPT_CRATES` together (R20), `piperine-mcu`'s row without its `no_std` form, `ARCHITECTURE.md`; in `GAPS.md` what stays refused (`isolated` off Unix, factors not calibrated, the chip half not built here).

**Where**: `CLAUDE.md`
**Also touches**: `ARCHITECTURE.md`, `GAPS.md`, `crates/piperine-repository-guards/tests/boundaries/workspace_shape.rs`
**Depends on**: T71
**Requirement**: DOC-03
**Lane**: documents
**Size**: S
**Executor**: the orchestrator (no lane edits `CLAUDE.md`)

**Done when**:
- [ ] the crate table and `KEPT_CRATES` are equal

**Tests**: the target `boundaries`
**Gate**: phase

**Commit**: `docs: the crates of the MCU toolkit`

---
### Phase 6: Verification and close

#### T73: Verification

**What**: `check_proofs.py mcu-toolkit`; then for each check whether its test would fail if the claim were false, by five mutations a lane, each run; and examples nobody named: two chips on one bus of each kind, a break on the tick of an update, a UART byte across a stop, a critical section inside a handler, `isolated` under a reset.

**Where**: `.specs/features/mcu-toolkit/verification.md`
**Also touches**: `.specs/features/mcu-toolkit/proofs.md`, the files the findings name
**Depends on**: T72
**Requirement**: all
**Lane**: verification
**Size**: L
**Executor**: **Opus verifies** (never an author of T1 to T72)

**Done when**:
- [ ] a row per check
- [ ] at least 40 mutations, each with the test that failed
- [ ] every finding closed by a commit

**Tests**: `check_proofs.py mcu-toolkit`
**Gate**: phase

**Commit**: `docs(specs): the verification of the toolkit`

---
#### T74: The full gate

**What**: Once: the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace`; the buck stage. Only a target that failed runs again.

**Where**: `.specs/features/mcu-toolkit/proofs.md`
**Also touches**: `.specs/features/mcu-toolkit/{spec,tasks}.md` (the marks)
**Depends on**: T73
**Requirement**: all
**Lane**: verification
**Size**: S
**Executor**: **Opus runs it**

**Done when**:
- [ ] the three stages green
- [ ] `validate_verification.py mcu-toolkit` exits 0

**Tests**: the full gate
**Gate**: full

**Commit**: `docs(specs): the gate of the toolkit`

---
#### T75: The user's review and bench

**What**: The Spec, ABI and Book artifacts republished; the user reads the chapter before the merge, answers the PARA REVISÃO of design §13, and, when they wish, builds and flashes the ESP32 binary and the conformance suite: what they see goes to `findings/chip.md` and to the Book's versions.

**Where**: `.specs/features/mcu-toolkit/tasks.md`
**Also touches**: nothing else
**Depends on**: T74
**Requirement**: DOC-01, DOC-03, DUO-04
**Lane**: verification
**Size**: S
**Executor**: the orchestrator

**Done when**:
- [ ] the artifacts' versions and the user's words are in the Handoff

**Tests**: none: a review
**Gate**: full

**Commit**: `docs(specs): the review of the toolkit`

---

## Checks

One claim per criterion of `spec.md`, 119 in all, in the order of its traceability table. A proof `run <name>` reads one line of the output of the `Run <name>` line of the header; a proof in backticks is a command that exits 0. The test names are the ones the tasks must use.

**C1** - A pulse counter written in the test runs beside the stock peripherals, and the core names none. (KER-01; T12)
Proof: run device | test kernel::a_peripheral_of_the_test_runs_beside_the_stock_ones ... ok

**C2** - A delay, a bus call and an idle executor yield from one method, with the earliest instant and the union of the pads. (KER-02; T11)
Proof: run mculib | test clock::tests::every_wait_yields_the_earliest_instant_and_the_union_of_the_pads ... ok

**C3** - A peripheral that wakes at an instant sees the pad's level of that microstep. (KER-03; T12)
Proof: run device | test kernel::a_level_is_that_of_the_microstep_of_the_wake ... ok

**C4** - A wave known ahead is committed at its exact ticks with no wake between. (KER-04; T12)
Proof: run device | test kernel::a_known_wave_is_committed_ahead_and_wakes_for_nothing ... ok

**C5** - With every peripheral idle and no pad armed, the wakes are the firmware's own. (KER-05; T13)
Proof: run device | test kernel::an_idle_core_schedules_no_wake_of_its_own ... ok

**C6** - A HAL call, a poll and a pass each advance the time by a tick or more. (KER-06; T11)
Proof: run mculib | test clock::tests::every_kind_of_call_costs_at_least_one_tick ... ok

**C7** - Two runs with every peripheral in use are bit-identical in waveforms and records. (KER-07; T13)
Proof: run session | test mcu_kernel::two_runs_with_every_peripheral_are_bit_identical ... ok

**C8** - A pad taken twice fails the run naming the pad and its two users. (KER-08; T14)
Proof: run device | test kernel::a_pad_given_to_two_peripherals_names_the_pad_and_both ... ok

**C9** - A listed cost is the advance of its kind of call, and the default that of another. (KER-09; T14)
Proof: run device | test kernel::a_call_costs_what_its_kind_costs ... ok

**C10** - `spend_us(n)` advances the firmware time by n microseconds in the simulator and does nothing by default. (KER-10; T14)
Proof: run device | test kernel::spend_us_advances_the_firmware_time_and_nothing_else ... ok

**C11** - A firmware that loops with no HAL call fails at the watchdog, naming the instance and its last time. (KER-11; T10)
Proof: run mculib | test link::tests::no_yield_within_watchdog_is_reported ... ok

**C12** - An edge and a timed wake on one tick are ordered by the microstep. (KER-12; T13)
Proof: run device | test kernel::an_edge_and_a_wake_of_one_tick_follow_the_microstep ... ok

**C13** - A transaction in flight at the stop delivers no record after it and the firmware ends as before. (KER-13; T17)
Proof: run session | test mcu_kernel::a_transaction_in_flight_at_the_stop_leaves_no_record_after_it ... ok

**C14** - A library of another revision or shape is refused with E0372 or E0373. (KER-14; T17)
Proof: run session | test cosim::stale_abi_revision_is_e0372_naming_both ... ok

**C15** - A push-pull pad is `vdd` or `vss` behind `ron`, moving in `tr`, relative to the chip's `vss`. (PAD-01; T20)
Proof: run session | test mcu_pins::a_push_pull_pad_is_a_supply_behind_ron_over_its_own_vss ... ok

**C16** - An open-drain pad pulls low through `ron` and lets go at high: 4.7 kΩ and 100 pF reach 70 % after 1.204·R·C. (PAD-02; T20)
Proof: run session | test mcu_pins::an_open_drain_pad_rises_with_the_rc_of_its_pull_up ... ok

**C17** - A pull is `rpull` to `vdd` or to `vss`. (PAD-03; T20)
Proof: run session | test mcu_pins::a_pull_is_rpull_to_its_rail ... ok

**C18** - The level changes at the instant of the crossing of `vih` or `vil` times the supply, at 3.3 V and at 5 V. (PAD-04; T21)
Proof: run session | test mcu_pins::the_thresholds_follow_the_supply ... ok

**C19** - An analog pad reads unknown and its crossings count nothing. (PAD-05; T21)
Proof: run session | test mcu_pins::an_analog_pad_has_no_digital_input ... ok

**C20** - Two pads that fight sit at the divider of their `ron` and each raises a `require` record with its path. (PAD-06; T21)
Proof: run session | test mcu_pins::two_pads_that_fight_are_a_divider_and_a_record_each ... ok

**C21** - In the digital form two strong drives that disagree read unknown on both chips, and one strong drive wins over a pull. (PAD-07; T23)
Proof: run session | test mcu_pins::two_logic_chips_on_one_net_that_fight_read_unknown ... ok

**C22** - A pad that never crossed a threshold reads `Unknown`, of kind `Other`. (PAD-08; T22)
Proof: run device | test gpio::a_level_never_decided_is_the_error_unknown ... ok

**C23** - An unconnected pad, analog input or package pin settles at `vss` through `rleak`. (PAD-09; T20)
Proof: run session | test mcu_pins::an_unconnected_pin_is_no_floating_node ... ok

**C24** - Every trait of `embedded-hal` 1.0 compiles against its handle and has its contract test. (HAL-01; T64)
Proof: run device | test coverage::every_trait_has_a_handle_and_a_contract_test ... ok

**C25** - A frequency under two ticks a period, or a word the bus lacks, names the peripheral, the value and the resolution. (HAL-02; T37)
Proof: run device | test buses::a_bus_that_cannot_be_made_names_value_and_resolution ... ok

**C26** - A transaction is a start, address, bytes with their acknowledges, a repeated start at a change of direction, a NACK after the last read and a stop, at the frequency. (I2C-01; T35)
Proof: run device | test buses::an_i2c_transaction_is_the_waveform_of_its_contract ... ok

**C27** - A ten-bit address is `11110xx` and the low byte. (I2C-02; T35)
Proof: run device | test buses::a_ten_bit_address_is_two_bytes ... ok

**C28** - No acknowledge ends in a stop and `NoAcknowledge` of the address or of the data. (I2C-03; T35)
Proof: run device | test buses::a_missing_acknowledge_names_the_address_or_the_data ... ok

**C29** - A controller that reads low where it released loses the arbitration and lets the bus go. (I2C-04; T36)
Proof: run device | test buses::the_loser_of_an_arbitration_lets_the_bus_go ... ok

**C30** - A stretched clock is waited for by an edge, and the high time counts from it. (I2C-05; T36)
Proof: run device | test buses::a_stretched_clock_is_waited_for_and_not_polled ... ok

**C31** - A clock held past the timeout is the error `Bus`. (I2C-06; T36)
Proof: run device | test buses::a_clock_held_low_is_a_bus_error ... ok

**C32** - Each mode clocks and samples at its own edges, the most significant bit first unless told otherwise. (SPI-01; T37)
Proof: run device | test buses::each_spi_mode_clocks_and_samples_at_its_edges ... ok

**C33** - A write samples no MISO and wakes for none. (SPI-02; T37)
Proof: run device | test buses::a_write_wakes_for_nothing ... ok

**C34** - A device transaction selects, runs its operations in order, flushes and deselects, also after a failure. (SPI-03; T38)
Proof: run device | test buses::a_device_transaction_deselects_also_after_a_failure ... ok

**C35** - `ExclusiveDevice` and both `RefCellDevice` give the pad activity of the kit's own handles. (BUS-01; T38)
Proof: run session | test mcu_buses::the_wrappers_of_embedded_hal_bus_move_the_same_pads ... ok

**C36** - A duty lands at the next period boundary and the phase never moves. (PWM-01; T30)
Proof: run device | test modulators::a_duty_lands_at_the_boundary_and_the_phase_stays ... ok

**C37** - A complementary output is the inverse with its dead time on each edge. (PWM-02; T30)
Proof: run device | test modulators::a_complementary_output_has_its_dead_time_on_each_edge ... ok

**C38** - A duty of 0 or full holds the level and schedules no edge. (PWM-03; T29)
Proof: run device | test modulators::a_duty_of_zero_or_full_schedules_no_edge ... ok

**C39** - 100 kΩ over 100 kΩ with 10 pF and 1 µs reads code 1765, and with 100 nF at the pin the divider's 2048 or 2047. (ADC-01; T25)
Proof: run session | test mcu_converters::a_high_impedance_source_reads_low_by_its_settling_error ... ok

**C40** - The code is `round(clamp(v/vref, 0, 1)·(2^bits−1))` after offset, gain and INL, over each kind of reference. (ADC-02; T25)
Proof: run session | test mcu_converters::the_code_follows_the_formula_over_each_reference ... ok

**C41** - The noise repeats bit for bit with its seed, and two channels draw different values. (ADC-03; T25)
Proof: run session | test mcu_converters::the_noise_is_the_seeds_and_each_channels_own ... ok

**C42** - A conversion triggered by a PWM event starts at the tick of the event, with no firmware call between. (ADC-04; T27)
Proof: run device | test converters::a_triggered_conversion_starts_at_the_tick_of_its_event ... ok

**C43** - The four traits read one converter through its one queue, and the async one-shot gives the blocking one's code. (ADC-05; T27)
Proof: run session | test mcu_converters::the_four_traits_share_one_queue ... ok

**C44** - The sample time set on a channel is the time its switch is closed. (ADC-06; T26)
Proof: run device | test converters::a_channels_sample_time_is_its_own ... ok

**C45** - A conversion asked while one runs waits its turn, in the order asked. (ADC-07; T26)
Proof: run device | test converters::conversions_run_in_the_order_asked ... ok

**C46** - The DAC is `code/(2^bits−1)·vref` behind `rdac`, moving in `tr`, through `dac::AnalogOutput`. (ADC-08; T28)
Proof: run session | test mcu_converters::the_dac_is_a_level_behind_its_resistance ... ok

**C47** - A reference at 0 V fails the run naming the converter and the voltage. (ADC-09; T25)
Proof: run session | test mcu_converters::a_reference_of_zero_volts_fails_the_run_by_name ... ok

**C48** - The UART reads and writes through each trait of both versions of `embedded-io` and through `embedded-hal-nb`. (IO-01; T46)
Proof: run device | test wires::the_uart_speaks_every_serial_trait ... ok

**C49** - Each bit is sampled at its centre and the byte goes to a buffer of the configured depth. (IO-02; T45)
Proof: run device | test wires::a_byte_is_sampled_at_the_centre_of_its_bits ... ok

**C50** - A wrong stop bit, a wrong parity and a full buffer are each the error of the next read. (IO-03; T45)
Proof: run device | test wires::each_fault_of_a_frame_is_the_error_of_the_next_read ... ok

**C51** - An idle line is one armed edge and no wake. (IO-04; T45)
Proof: run device | test wires::an_idle_line_schedules_no_wake ... ok

**C52** - Two ends at different baud rates give errors where the stop bit is wrong, never a clean wrong byte there. (IO-05; T45)
Proof: run device | test wires::ends_of_two_baud_rates_report_their_frames ... ok

**C53** - An I2C target, an SPI target and a UART end hand their bytes to the module that places them and take from it what they send. (TGT-01; T42)
Proof: run session | test mcu_wires::each_far_end_gives_and_takes_its_bytes ... ok

**C54** - A target acknowledges its address by pulling SDA through its `ron` and stretches SCL for its time. (TGT-02; T41)
Proof: run session | test mcu_wires::a_target_acknowledges_its_address_and_stretches_the_clock ... ok

**C55** - Each bus's monitor writes a record per transaction or byte with its fields and instant. (TGT-03; T43)
Proof: run session | test mcu_wires::each_monitor_records_what_went_by ... ok

**C56** - A byte the host drives is a frame on the line at the baud rate. (TGT-04; T42)
Proof: run session | test mcu_wires::a_byte_of_the_host_is_a_frame_on_the_line ... ok

**C57** - A sensor written in Rust on its own chip answers a controller over the same nets, over I2C and SPI. (TGT-05; T39)
Proof: run session | test mcu_buses::a_sensor_that_is_a_firmware_answers_over_both_buses ... ok

**C58** - The five driver crates of design §9.5 read their targets' values, and a pull-up too large makes the I2C one fail. (DRV-01; T47)
Proof: run session | test mcu_drivers::a_large_pull_up_is_a_bus_fault ... ok

**C59** - A handler runs at the first call boundary after its cause, or inside the wait at its instant. (INT-01; T49)
Proof: run device | test styles::a_handler_runs_at_the_boundary_or_inside_the_wait ... ok

**C60** - While an edge is armed no call runs ahead of the circuit. (INT-02; T49)
Proof: run device | test styles::an_armed_edge_makes_every_call_a_meeting_point ... ok

**C61** - Inside a critical section no handler runs, and at its end the pending ones run in the order of their causes. (INT-03; T50)
Proof: run device | test styles::a_critical_section_holds_the_handlers_back_in_order ... ok

**C62** - A panic in a handler or a task fails the run with its message and time. (INT-04; T49)
Proof: run session | test mcu_styles::a_panic_in_a_handler_or_a_task_is_the_firmwares ... ok

**C63** - A handler that never returns fails at the watchdog, naming the interrupt. (INT-05; T49)
Proof: run session | test mcu_styles::a_handler_that_never_returns_names_its_interrupt ... ok

**C64** - Every trait of both async crates runs on the handles and peripherals of the blocking ones. (ASY-01; T52)
Proof: run device | test styles::every_async_trait_runs_on_the_same_handles ... ok

**C65** - With every task pending the firmware blocks in the one wait until a waker fires. (ASY-02; T51)
Proof: run device | test styles::an_idle_executor_is_in_the_one_wait ... ok

**C66** - A task that awaits an edge wakes at the instant of the crossing. (ASY-03; T52)
Proof: run session | test mcu_styles::an_awaited_edge_wakes_at_its_crossing ... ok

**C67** - `block_on` and `TaskSet` run two tasks side by side with no macro. (ASY-04; T51)
Proof: run device | test styles::two_tasks_run_side_by_side ... ok

**C68** - An Embassy executor and `embassy-time` run on the simulated clock with the tasks unchanged. (ASY-05; T54)
Proof: run embassy | test an_embassy_task_waits_in_simulated_time ... ok

**C69** - A polled call is `WouldBlock` while the hardware is busy and each poll costs a call. (NB-01; T53)
Proof: run device | test styles::a_polled_call_would_block_and_costs_a_poll ... ok

**C70** - The crate is `no_std`, has no in-tree dependency, and its re-exports are the original traits. (EPI-01; T56)
Proof: run embedded | test a_type_of_the_original_crates_meets_the_re_exports ... ok

**C71** - `Chip` and each capability of design §2 are traits with a driver type and one fallible method. (EPI-02; T56)
Proof: run embedded | test a_second_chip_implements_every_capability ... ok

**C72** - Every configuration is a plain struct in real units with a default. (EPI-03; T56)
Proof: run embedded | test every_configuration_has_a_default_in_real_units ... ok

**C73** - A firmware that names a capability its chip lacks does not build, naming both. (EPI-04; T56)
Proof: run embedded | test refused_build::a_missing_capability_names_the_chip_and_the_trait ... ok

**C74** - `native` gives what the crate has not taken and each wrapper its inner value. (EPI-05; T56)
Proof: run embedded | test the_escape_hatch_gives_the_native_peripherals ... ok

**C75** - `Simulated` implements `Chip` and every capability. (EPI-06; T64)
Proof: run device | test coverage::the_simulated_chip_has_every_capability ... ok

**C76** - `piperine-embedded` and `piperine-mcu` define no macro and call none of another crate's. (EPI-07; T8)
Proof: run boundaries | test crate_boundaries::the_embedded_crates_define_and_call_no_macro ... ok

**C77** - A watchdog not fed resets the firmware: pads released, peripherals stopped, the entry again, a record. (EPI-08; T55)
Proof: run session | test mcu_styles::a_watchdog_not_fed_starts_the_firmware_again ... ok

**C78** - A capture latches the count at the tick of its edge, and an encoder counts up or down by the order of its edges. (EPI-09; T34)
Proof: run device | test modulators::a_capture_latches_its_tick_and_an_encoder_follows_the_order ... ok

**C79** - A driver of `embedded-hal` 0.2 runs through `embedded-hal-compat` against a target in the circuit. (LEG-01; T48)
Proof: run session | test mcu_drivers::a_driver_of_the_old_line_runs_through_compat ... ok

**C80** - A leg's two pads are never active together, the dead time apart, in both alignments. (PPW-01; T31)
Proof: run device | test modulators::a_leg_is_a_pair_with_its_dead_time_in_both_alignments ... ok

**C81** - `period_counts` is the timer clock over the frequency and a duty is one of those counts. (PPW-02; T31)
Proof: run device | test modulators::the_duty_is_quantised_to_the_counts_of_the_period ... ok

**C82** - A duty takes effect at the configured update point and not before. (PPW-03; T31)
Proof: run device | test modulators::a_duty_waits_for_its_update_point ... ok

**C83** - A break puts every leg to its idle levels at its tick with no firmware call, until it is cleared. (PPW-04; T32)
Proof: run device | test modulators::a_break_stops_every_leg_at_its_tick_until_cleared ... ok

**C84** - The triggered conversion of a power PWM starts at its event, and the buck's reading carries no ripple. (PPW-05; T33)
Proof: run session | test mcu_modulators::a_buck_sampled_at_the_centre_holds_its_set_point ... ok

**C85** - Under two counts, or a dead time over half a period, is a `ConfigError` naming the value. (PPW-06; T31)
Proof: run device | test modulators::a_power_pwm_that_cannot_be_made_names_the_value ... ok

**C86** - One unchanged library runs behind the simulator's binary and type-checks against another chip. The ESP32 half left the repository (user, 2026-12-25). (DUO-01; T59)
Proof: run book | test mcu_targets::the_chapter_bench_supply_run_prints_its_table ... ok

**C87** - A chip other than the simulated one implements every capability trait on types of its own. The ESP32 half left the repository (user, 2026-12-25). (DUO-02; T58)
Proof: run embedded | test a_second_chip_implements_every_capability ... ok

**C88** - The crate that holds a chip's description depends on the `embedded-hal` family alone: no chip HAL is in its graph. The ESP32 half left the repository (user, 2026-12-25). (DUO-03; T58)
Proof: run boundaries | test crate_boundaries::piperine_embedded_depends_on_the_embedded_hal_family_only ... ok

**C89** - The Book gives the simulator's command lines of the example. The ESP32 half left the repository (user, 2026-12-25). (DUO-04; T71)
Proof: run book | test mcu_targets::the_command_lines_of_the_example_are_in_the_chapter ... ok

**C90** - The same library type-checks against a second chip type that is not `Simulated`. (DUO-05; T59)
Proof: run session | test mcu_chip::the_bench_supply_builds_for_a_second_chip ... ok

**C91** - A chip is one constant: pins with bank and functions, counts, clocks, limits, costs. (PIN-01; T56)
Proof: run embedded | test the_generic_description_is_a_constant ... ok

**C92** - The generic description is a constant a firmware reads. The ESP32 half left the repository (user, 2026-12-25). (PIN-02; T57)
Proof: run embedded | test the_generic_description_is_a_constant ... ok

**C93** - A wiring constant whose pin lacks the function stops the build at its line. (PIN-03; T56)
Proof: run embedded | test refused_build::a_pin_without_the_function_stops_the_build_at_its_line ... ok

**C94** - A pin, an instance or a rate outside the description is a `ConfigError` naming it. (PIN-04; T56)
Proof: run embedded | test what_the_description_lacks_is_an_error_naming_it ... ok

**C95** - A package is a struct with a net per pin, named as the description names it, tied to its pad. (PIN-05; T24)
Proof: run std | test mcu::the_fields_of_a_package_are_the_pins_of_its_description ... ok

**C96** - Each count or width that differs from the description refuses the run before its first step, by name. (PIN-06; T16)
Proof: run session | test mcu_kernel::a_chip_that_differs_from_the_description_is_refused_by_name ... ok

**C97** - After a run the host prints, for each memory the chip limits, the host's bytes, the limit and the margin. No estimate is made: no factor was ever fitted (2027-01-02). (LIM-01; T62)
Proof: run session | test mcu_chip::the_table_of_limits_holds_the_hosts_bytes_to_each_limit ... ok

**C98** - Flash counts the firmware's own code and constants and RAM its statics, stack mark and heap peak. (LIM-02; T62)
Proof: run session | test mcu_chip::a_constant_of_one_mebibyte_is_in_the_flash_bytes ... ok

**C99** - Over the limit is a warning, and with `enforce_limits` a failure. (LIM-03; T62)
Proof: run session | test mcu_chip::over_the_limit_warns_or_fails_as_asked ... ok

**C100** - A record is written for a memory the chip limits and for no other, and says that its bytes are the host's. (LIM-04; T62)
Proof: run mculib | test limits::tests::a_record_is_the_hosts_bytes_against_a_limit_the_chip_gives ... ok

**C101** - The section sizes of the real target's ELF are compared with the chip's limits. (LIM-05; T63)
Proof: run mculib | test command::size::tests::the_sections_of_an_elf_are_held_to_the_limits ... ok

**C102** - An instance, a channel, a resolution or a rate the chip lacks is refused exactly. (LIM-06; T62)
Proof: run session | test mcu_chip::a_count_or_a_rate_the_chip_lacks_is_refused ... ok

**C103** - The suite is generic over the chip and reports a line per check. (CNF-01; T60)
Proof: run embedded | test the_suite_reports_a_line_per_check ... ok

**C104** - The suite passes on `Simulated` over the MSL jig, and without a jumper the check that needs it fails by name. (CNF-02; T61)
Proof: run session | test mcu_chip::a_missing_jumper_is_named_and_the_suite_goes_on ... ok

**C105** - The jig's jumpers are documented, one row per jumper a check needs. (CNF-03; T60)
Proof: run embedded | test every_jumper_of_the_jig_is_documented ... ok

**C106** - A chip's electrical side is one MSL module over `Mcu`: two of them give one blink two high levels and two rise times. (CHIP-01; T24)
Proof: run session | test mcu_pins::one_blink_on_two_chips_has_the_levels_and_edges_of_each ... ok

**C107** - Two sets of pads of the generic package run one blink. The ESP32 half left the repository (user, 2026-12-25). (CHIP-02; T57)
Proof: run session | test mcu_chip::two_sets_of_pads_run_the_same_blink ... ok

**C108** - A firmware that uses more pads than the description has fails naming the pad. (CHIP-03; T24)
Proof: run session | test mcu_pins::a_pad_past_the_description_fails_by_name ... ok

**C109** - Under the brown-out level the pads are released and the firmware held; above it plus the hysteresis it starts from its entry. (CHIP-04; T15)
Proof: run session | test mcu_kernel::a_brown_out_holds_the_firmware_and_its_return_starts_it_again ... ok

**C110** - Both `Can` traits carry standard and extended, data and remote frames. (CAN-01; T40)
Proof: run device | test buses::a_can_frame_of_each_kind_goes_through ... ok

**C111** - Of two frames started together the lower identifier goes through and the other is sent after it. (CAN-02; T40)
Proof: run session | test mcu_buses::the_lower_identifier_wins_and_the_other_retries ... ok

**C112** - A frame no node acknowledges is the error `Acknowledge`. (CAN-03; T40)
Proof: run device | test buses::a_frame_alone_on_the_bus_is_not_acknowledged ... ok

**C113** - A transceiver drives the pair dominant or lets it go, and RXD follows the differential voltage. (CAN-04; T44)
Proof: run session | test mcu_wires::a_can_pair_is_dominant_or_recessive ... ok

**C114** - An isolated firmware runs in a child process with the same yields and resumes. (OOP-01; T19)
Proof: run session | test mcu_kernel::an_isolated_firmware_runs_in_a_child_process ... ok

**C115** - An isolated firmware that spins is killed at the watchdog and leaves no process. (OOP-02; T19)
Proof: run session | test mcu_kernel::an_isolated_spinner_is_killed_and_leaves_no_process ... ok

**C116** - Isolated or not, the waveforms and the records are the same bits. (OOP-03; T19)
Proof: run session | test mcu_kernel::isolation_changes_no_bit ... ok

**C117** - No PARA REVISÃO of `mcu-cosim` is left, each approved or amended by the user. (DOC-01; T70)
Proof: `! { sed -n '/§8\.5\.9\*\*/,/§8\.5\.12\*\*/p' docs/spec/part_iii_structure.md; sed -n '/^#.*22\.15/,/^#.*22\.16/p' docs/spec/part_vii_stdlib.md; cat docs/abi/part_i_packaging.md docs/abi/part_iv_conformance.md; } | grep -q 'pending user'`

**C118** - The chapter's every listing is a test and a row of the inventory. (DOC-02; T71)
Proof: run book | test inventory_guard::every_block_of_the_book_has_one_row ... ok

**C119** - Part VII specifies `std::mcu` and `std::bus`, each item verbatim (the artifacts are republished in T75). (DOC-03; T69)
Proof: run std | test excerpts::every_item_of_the_mcu_and_bus_directories_is_in_a_fence ... ok

**C120** - A peripheral gives the latency of the pads it watches, 0 unless it says otherwise. (KER-15; quiet waits T2)
Proof: run mculib | test peripheral::tests::only_an_idle_serial_port_and_an_idle_can_controller_let_the_firmware_run_ahead ... ok

**C121** - Polls run ahead of a watched pad by its latency, and a crossing behind them runs the peripherals at its own instant. (KER-16, KER-17; quiet waits T3)
Proof: run mculib | test clock::tests::polls_run_ahead_by_the_latency_and_a_crossing_behind_them_runs_at_its_own_instant ... ok

**C122** - A peripheral that needs or writes something the firmware has passed fails the run. (KER-18; quiet waits T3)
Proof: run mculib | test clock::tests::a_peripheral_that_needs_less_than_its_latency_fails_the_run ... ok

**C123** - Run ahead or in step, a listening serial port gives the same records and pad changes. (KER-19; quiet waits T4)
Proof: run session | test mcu_quiet::a_serial_port_that_listens_lets_the_firmware_run_ahead_and_changes_nothing_it_does ... ok

---

## For the user (PARA REVISÃO)

Each has a default the plan runs on. The rest of design §13 is mechanical.

- **U1** (R3, PAD-06): a pad's overcurrent is a `require`, which fails the run, only after it has lasted `timax`; default 1 µs. Without it every open-drain edge of an ordinary bus fails.
- **U2** (R18, EPI-08, CHIP-04): after a watchdog or brown-out reset in process, the firmware's `static` values keep what they held; `isolated: true` clears them. Default: said in the record and in the Book.
- **U3** (R16, LIM-01): the table of limits is a record stream, updated as a mark rises, and `piperine-mcu limits` prints it. Default: `piperine run` itself is not changed.
- **U4** (R14, DUO-02, DUO-04): the ESP32 half is written and not compiled by the repository. Default: it is merged marked as untested, until the user's bench.

## Handoff

**Settled mid-build:** R1 to R22 and U1 to U4 are accepted under the delegation of 2026-12-24; all stay marked PARA REVISÃO.
**Dispatched:** phase 1, T1 to T9, written on `feature/mcu-toolkit` (T1 to T3 also resolved and locked the crates).
**Lane head:** the commit of T9, `build(mcu): the contract of the toolkit type-checks`.
**Next step:** the verification of phase 1 by another author, and the lanes of phase 2, cut from the lane head.
**Proved, and not:** `cargo check --workspace --all-targets --offline` passes with no warning. **Nothing was built or run**: no test, no guard. The MSL of `std/mcu`, `std/bus` and `examples/bench_supply/board` passes `piperine check` of the trunk's binary as a copy in a package, and not yet as `std`. The feature `chip` of `piperine-embedded-esp32` and `examples/bench_supply/esp32` were not compiled by anything.
**Red on purpose** until the lanes merge: `findings/ported-tests.md` says which test waits for which task. The guards that will ask for a lane's change are listed at the end of this section.

### Signatures that are not those of the design or of "The seams"

| Where | What it is now | Why |
| --- | --- | --- |
| `clock::FirmwareClock` | also `on_bus`, `ticks`, `timing`, `interrupts`, `is_released`, `current`, `wake_at` | `on_bus` reads and writes the pads at the firmware time with no peripheral (a plain pin, a DAC, the console); `current` serves the exports with no handle (critical section, Embassy); `wake_at` serves an awaited delay |
| `clock::FirmwareClock::block_until` | asks `done` first, and stops at each instant a peripheral asks for, a watched crossing, the end of a conversion, the horizon, and a `deadline` of now; a `deadline` ahead with none before it costs no yield | the level of this microstep is `block_until(Some(now), …)` with a `done` that says no the first time |
| `peripheral::PeripheralBus` | also `sense` and `output` (a DAC code); `reset` takes a `ResetCause` | an ADC input turns the pad's receiver off; the DAC goes the same way as the pads |
| `peripheral::Attention` | also `conversions` | a sequencer waits for a conversion, not for a pad |
| `peripheral::EventListener` | `on_event(event, at)`, given to `PwmTimer::subscribe` | the trigger of the ADC, with no arrow from the timer to the sequencer |
| `link::{Yield, Resume, Commit}` | `Yield { commits, wake }`, `Wake { at, pads, conversions }`; `Resume` has `edges`, `done`, `codes` and `cause` of five flags | what the ports of `McuIo` carry; the core commits `watch` from `Wake::pads` |
| `tick::CallCosts::cost` | at least one tick; no refusal | KER-06; the refusal `UnderOneTick` left |
| `drivers::DriverHandle<P>` | `ask`, `change` (then `touch`), `wait`; each driver has `handle()` | the async and the polled forms are written by another lane on the same handle |
| `simulated::Simulated` | `shared_peripheral::<P>(index, make)`, `claim(Claim, user)`, `flex`, `i2c_target`, `spi_target`, `console`, `block_on`, `run_tasks` | several channels share one timer, several inputs one sequencer |
| `drivers::power_pwm::SimulatedPowerPwm::add_leg` | the second leg and the third | `ProvidesPowerPwm` takes leg 0 alone |
| `piperine_embedded::asynch` | the same method names as `chip` | a firmware names one of the two; a file that names both calls `ProvidesI2c::i2c(&mut chip, …)` |
| `configuration_error::ConfigError` | `NoSuchPin`, `PinCannot`, `NoSuchInstance`, `AlreadyTaken`, `OutOfRange`, `ReferenceCannot`, `Native` | R10 |
| `adc::TriggeredAdc`, `encoder::QuadratureEncoder`, `timer::PeriodicTimer` | the names of the traits | the guard of duplicate type names |
| `std::mcu::Mcu` | `Mcu(pad, adc, dac, reference, vdd, vss)`; the ADC and DAC nodes are lists the package ties to pads | an index of a node array must fold at elaboration |
| `std::mcu`, `std::bus` | their items are re-exported by name (`use std::mcu::{Mcu, McuIo}`), those of `esp32` not | the paths of the approved artifact and of the designs written before |
| `ChipDescription::generic(pads, adc, dac)` | ADC input `k` on pin `k`, DAC output `k` on pin `16 + k` | a channel is one node |

### For every lane

- A skeleton's struct has no field, so that nothing is dead: give it its fields, and keep its methods' names and types.
- Replace the whole of a file of your row; the files of phase 1 (`peripheral.rs`, `peripherals.rs`, `drivers.rs`, the `lib.rs`, the manifests, each `main.rs`) need nothing.
- The capability `impl`s of `Simulated` are in the driver's file. `Simulated::claim` (T14) is what they call first.
- `tests/device/bench.rs`: `bench::CHIP`'s costs are 10 ticks a call and 3 a pass; `Core::tied(count, offset)` ties pad `k` to pad `k + offset` as an open-drain wire with a pull-up; without it the test sets the levels.
- `use object as _;` and its like in `piperine-mcu/src/limits.rs` and `piperine-mcu-embassy/src/time_driver.rs` only hold the dependency until the task that uses it.

### What the guards will ask

- `worklists/single_implementor_traits.tsv` has a row for each capability, whose implementor is `Simulated` alone. The second chip of T56 makes most of them stale: T65 deletes them after the merge.
- The proofs of `mcu-cosim` name tests that left (`findings/ported-tests.md`), so the guards `proof_ledger` and `worklists` (the unnamed tests) are red until those names are back or re-pointed: T65 to T67.
- A type name is unique in the workspace's product code and fixtures; a new word of a name needs its row in `data/glossary.tsv`: a lane writes the words it needs in its findings, and T65 adds them.
- **Note:** `spec.md` is approved; this breakdown runs on the delegation, and no `**Approved**` line is written here: `validate_tasks.py --execute` will ask for one.
