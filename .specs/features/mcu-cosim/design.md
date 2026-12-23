# MCU co-simulation (`mcu-cosim`) Design

**Spec**: `.specs/features/mcu-cosim/spec.md`
**Status**: Approved with the spec by the user, 2026-12-21 (D1 to D9 as recommended); written on `feature/mcu-cosim` from
`origin/sc-5-5e`. The tasks are `tasks.md`; its "Planning decisions" settle the two points this design left to the plan
(one fixture library per firmware, R8 as one merge task).

---

## Architecture Overview

Two halves meet at the device ABI. The **host half** makes `extern "cosim"` run: the language lowers it into an
`Ir` body that carries a link, the plan gives it an interface shape and prints no code, the transpiler opens the
user's library and checks its descriptor against that interface, and the netlist binds its instances like any
other module. The **firmware half** is the new crate `piperine-mcu`: a device written in Rust (by hand with
`ShapeBuilder`, no attributes, MD-90) that runs a `Firmware` on a thread of its own, in lockstep with its
reaction. The MSL module `std::mcu::GenericMcu` joins the two: it places the firmware through a template param
and turns the core's byte ports into electrical pins with `Bidir`, a switched pull, an ADC handshake and a DAC
source.

```mermaid
flowchart LR
    subgraph user[User]
        FW["firmware crate (cdylib)<br/>impl Firmware for Blink<br/>piperine_abi_1 = Blink::export()"]
        MSL["design.msl<br/>#[link(..)] extern cosim module Blink(io: McuIo) {}<br/>GenericMcu(gpio, adc, dac, vdd, vss) { firmware: Blink }"]
    end
    FW -- depends --> MCU[piperine-mcu]
    MCU -- feature simulator --> ABI[piperine-abi]
    MCU --> EH[embedded-hal 1.0]
    MSL --> LANG[piperine-language<br/>lowers extern cosim, E0371/E0374]
    LANG --> IR["Ir: BodyData.external = ExternalBody"]
    IR --> PLAN["piperine-plan: BodyPlan::interface<br/>fusion excludes it"]
    PLAN --> TR["piperine-transpile:<br/>ExternalLibrary + DescriptorCheck (E0372/E0373)<br/>Compiled::bind"]
    TR -- dlopen copy --> FW
    TR --> SOLVER[piperine-solver] --> API["piperine-api Session<br/>extern records decoded by layout"] --> CLI[piperine-cli]
```

Running, at one wake:

```mermaid
sequenceDiagram
    participant S as digital engine
    participant D as McuDevice.react (solver thread)
    participant T as firmware thread
    S->>D: wake fires at tick n (IRREVERSIBLE: an analog landing)
    D->>T: Resume { now: n, levels, adc reply?, horizon: n + lookahead }
    T->>T: runs setup / loop_once; writes buffer Effects at their ticks
    T-->>D: Yield { effects, wait: Digital(m) | Analog(k, m) | Time(m) }
    D->>S: commit each effect with after = (tick - n) * resolution
    D->>S: commit PWM edges up to the next wake
    D->>S: commit wake with after = (m - n) * resolution (replaces pending)
    Note over S,D: at m the wake fires; a digital read takes the snapshot of that microstep
    Note over S,D: an ADC read commits adc_request[k] (after 0); GenericMcu answers two microsteps later; adc_ready fires the reaction
```

---

## 1. Crates and dependency arrows (settles item 1)

| Crate | New or touched | What changes | Depends on (in-tree) |
| --- | --- | --- | --- |
| `piperine-mcu` | **new**, workspace member, in `default-members` (it builds fast and has no system dependency) | `Firmware`, `Mcu` and the handles, `McuDevice<F>`, the link to the firmware thread, the PWM generator, the analog traits | `piperine-abi` (optional, feature `simulator`, on by default); external: `embedded-hal = "1"` |
| `piperine-mcu-fixtures` | **new**, test-only, `crate-type = ["cdylib", "rlib"]`, `publish = false` | the test firmwares (blink, reader, PWM, serial, panic, spin) and the hand-written cosim devices that the loader tests use | `piperine-mcu`, `piperine-abi` |
| `piperine-ir` | touched | `BodyData.external: Option<ExternalBody>`; `Ir::check` rules for it | none (stays a leaf) |
| `piperine-language` | touched | lowering of `extern "cosim"`; `E0371`, `E0374`; link resolution; `std/mcu.msl` | `piperine-ir` (unchanged) |
| `piperine-plan` | touched | `BodyPlan::interface`; `FusionExclusion::External`; the netlist passes every listed param of an external body | unchanged |
| `piperine-transpile` | touched | `ExternalLibrary`, `DescriptorCheck`, `ExternalLibraries`; `Compiled::bind` takes external modules; print skips external bodies | unchanged |
| `piperine-api` | touched | coded failure for `E0372`/`E0373`; `ExternalRecords`, the decoding of an extern device's records by its layout | unchanged |
| `piperine-abi` | touched only under D6/D7 | `leaf::TEXT` (D6); `raw::REVISION` and its test (D7) | none (stays a leaf) |
| `piperine-cli` | touched by tests only | a CLI test over a cosim design | unchanged |
| `piperine-repository-guards` | touched | boundary rows: `piperine-mcu` → {`piperine-abi`}; nothing in the core → `piperine-mcu`; `piperine-mcu-fixtures` is test-only | — |

Arrows stay legal. `piperine-abi`, `piperine-ir` and `piperine-numbers` keep no in-tree dependency. `piperine-mcu`
sits beside the generated code: it links `piperine-abi` alone, as generated device code does. No core crate
depends on `piperine-mcu`. The tests that load a firmware live in `piperine-transpile` (loader), `piperine-api` and
root `tests/integrated/` (end to end); they reach the fixture **as a file**, never as a Rust dependency (section 8).

`piperine-mcu` with `default-features = false` is `#![no_std]`: it is `analog::{AnalogInput, AnalogOutput,
AnalogChannelError}` only (not `AnalogError`: the analog solver declares that name, and the naming guard keeps one
declaration per type name), so the ESP32 firmware may depend on it for these two traits (FW-05, FW-06). Everything else
is behind `simulator` (which turns on `std`).

## 2. From `extern "cosim"` to a bound instance (settles item 2)

### 2.1 Language

The POM already holds `ModuleData.abi` and the `#[link]` attribute as written; nothing is added to it (the
UNBREAKABLE RULE). Elaboration reads them:

1. **`E0371`** in `pom/resolve/shape.rs` beside `E0370`: an ABI string other than `"osdi"`, `"cosim"` (and
   `"intrinsic"` in `std`).
2. **`E0374`** in `types/module/body.rs`, where `ValueForm::ExternModule` is refused today: a `"cosim"` port that
   is not a one-driver discrete carrier with a direction, an array of them, or (D9) a bundle all of whose leaves
   are such. The refusal of `ValueForm::ExternModule` stays for `"osdi"` only (EXT-10), its row owned by
   `foreign-models`; the placement path in `types/value/call.rs` admits a `"cosim"` module as an ordinary module.
3. **`#[link]`** must be present (`E0372` "`#[link]` missing" at elaboration, the one case of `E0372` the
   language can see). `LinkTarget` (new, `elaboration/value/link.rs`) resolves the path as `IncludedFiles` does
   (`elaboration/value/files.rs`): relative to the directory of the declaring source, absolute as is, `E0372`
   with `NoDirectory` for a source with no directory. It does **not** open the file: the language never sees a
   library.
4. The body is lowered as a body with its carriers (ports, a bundle port flattened into its leaves in field order
   as §7 rule 14 already does for bundle ports) and its listed params, no behavior, and
   `ExternalBody { abi: ExternalAbi::Cosim, library: PathBuf /* resolved */, model: Option<String>, origin }`.

### 2.2 IR

`ExternalBody` is a new record of `piperine-ir` (`model/body.rs`), serialized with the body. `Ir::check` adds:
an external body has no `analog`, no reactions, events, drives, children, streams or nodes; every carrier is a
port. `IrBuilder::external(body, ExternalBody)` writes it.

### 2.3 Plan

- `BodyPlan::interface(body)` (new, `plan/interface.rs`) builds the **interface shape** of an external body
  from the same `PinLayout` rules every body uses: one `PORT` discrete pin per carrier port, in port order, with
  its layout, `element_count` and initial value; one `PARAMETER` pin per listed param. It has no functions and no
  reactions, and the plan records each port's direction beside it (`InterfacePort { position, direction }`),
  since the ABI has no direction field.
- `FusionPlan::of` excludes every instance of an external body with `FusionExclusion::External` (EXT-14).
- `PlanNetlist` passes **every** listed param of an external body's instance, the default included (EXT-11).
  Today it skips a param that holds its body's default, which would leave the descriptor's default in place of
  the MSL one.

### 2.4 Transpile: opening and checking

- **`ExternalLibrary::open(body, cache)`** (new, `load/external.rs`, beside `Loaded`; the `unsafe` blocks follow
  `load.rs`'s pattern and its comments). It reads the file the external body `body` links, hashes it, copies it
  through `Cache::external` to the cache entry `<cache>/rust/external-<sha256>/<sha256>.<ext>` (in the cache's
  private directory, held while the library is, counted toward the cache's bound, owned by `Cache::owns` and its
  staging swept like every entry's), opens the copy and leaks the
  handle (ABI §2.1), then checks `Library.size` and `minor` (ABI §11.3) and, under D7, the revision in
  `Library.build`. The copy settles EXT-12: new bytes are a new path, so `dlopen` maps them anew, and a file the
  user rebuilds while it is loaded changes nothing in the running session. Each failure is
  `TranspileError::External { code: "E0372", module, origin, path, cause }`.
- **`ExternalLibraries`** (also in `load/external.rs`) opens each distinct resolved path once per
  `Transpiler::compile`.
- **Model choice** (EXT-02, EXT-03): `model` named → the device type of that name; none named → the library must
  hold exactly one device type; else `E0372` listing the names.
- **`DescriptorCheck::first_difference(interface, descriptor)`** (new, `descriptor_check.rs`) returns the first
  difference between the interface plan (its shape and the directions beside it) and the device's default shape,
  as `E0373` text, in this order:
  1. the descriptor's `PORT` pins over the three tables, by position, against the interface's ports: count;
     table (a continuous or event port is a difference, EXT-07); layout (size, alignment, and each field's leaf,
     offset and count; field names are not compared, they are each language's own); `element_count`;
     initial value, where both give one;
  2. direction: an `out` port must be the target of a commit site of some reaction; an `in` port must be the
     target of none (EXT-05);
  3. each listed param: a `PARAMETER` pin of the same name, equal layout and element count (EXT-06);
  4. every reaction carries `IRREVERSIBLE` (EXT-07; the §8.5 contract "never rolled back").
  It is not `ShapeCheck`: that one compares a whole generated shape entry by entry; this one compares an
  interface with a foreign descriptor that has private pins and code of its own.
- **`Compiled::bind`** takes, for a body with `external`, the module from `ExternalLibraries` after
  `DescriptorCheck`, and skips the library of the design for it. The printer skips external bodies (they have
  no code). The cache key needs nothing new: it hashes the generated source, the tables, the runtime, the ABI and
  the compiler, and the generated source omits external bodies, so a library is never part of a compiled entry.
  The external libraries are therefore opened again (read, hashed, copied when new, checked) on every compile,
  a cached one included, which is what picks up a library the user rebuilt.

### 2.5 Session and CLI

`Session::bind` maps `TranspileError::External` to the coded failure the language's diagnostics use (code,
message, source position), not to `Failure::Backend`, so `E0372`/`E0373` print like any elaboration error
(spec §8.5 lists them at elaboration; from the user's side opening a session is elaborating it). The CLI needs no
new flag (EXT-13).

## 3. The thread and its synchronisation (settles item 3)

### 3.1 The device shape (`McuShape`, built once with `ShapeBuilder`)

| Entry | Kind, linkage | Layout | Role |
| --- | --- | --- | --- |
| `drive` | discrete, `PORT`, 16 elements | `U8`: 0 low, 1 high, 2 released | out: each pad's driver |
| `pull` | discrete, `PORT`, 16 | `U8`: 0 none, 1 up, 2 down | out |
| `level` | discrete, `PORT`, 16 | `U8`: 0, 1, 2 unknown (X or Z) | in: the resolved pad |
| `adc_request` | discrete, `PORT`, 4 | `U32` sequence | out |
| `adc_reply` | discrete, `PORT`, 4 | `U32` echo of the sequence | in |
| `adc_code` | discrete, `PORT`, 4 | `U32` | in |
| `dac_code` | discrete, `PORT`, 2 | `U32` | out |
| `adc_bits`, `dac_bits` | discrete, `PORT` | `U8` | in, constant |
| `call_cost`, `loop_cost`, `lookahead`, `watchdog` | discrete, `PARAMETER`, `STRUCTURAL` (FAIL-05) | `F64` | params |
| `transient` | discrete, `ANALYSIS_TRANSIENT` | `BOOL` | D3 |
| `resolution` | discrete, `RESOLUTION` | `F64` | SYNC-01, SYNC-05 |
| `serial` | discrete, `PRIVATE`, `RECORD_STREAM` | `{ text: TEXT × 256 }` (D6) | SER-01 |
| `start`, `wake`, `adc_ready` | event: `START`, `PRIVATE`, `PRIVATE` | — | triggers |
| `adc_reply_changed` | digital function: reads `adc_reply` `CHANGED`, one read per element (a whole-array read of `CHANGED` is refused at freeze: its view does not fit the aspect's one byte), writes `adc_ready` | — | condition 1 of ABI §7.3 |
| `run` | reaction, `IRREVERSIBLE`, triggered by `start`, `wake`, `adc_ready`; reads `transient`, `resolution`, `TICK`, whether each of its three events fired, `level`, `adc_reply`, `adc_code` (whole arrays) and the bits; the params are read once, by `create` (they are `STRUCTURAL`: a change re-creates the instance); commit sites on `drive`, `pull`, `adc_request`, `dac_code`, `serial`, `wake` (`REPLACES_PENDING`) | — | everything else |

Integer ports avoid tying the Rust side to the layout of an MSL enum or of `Logic`; `GenericMcu` maps them
(section 4). The port order is the field order of `McuIo` (D9); `DescriptorCheck` holds the two together at
every open, and a test pins it (section 8).

### 3.2 The link

`FirmwareLink` (one per instance, `link.rs`) is a pair of `std::sync::mpsc` channels between the solver thread
and one firmware thread (`std::thread::Builder`, 8 MiB stack, named `mcu:<firmware type>`: a device never learns its
instance path, which the solver adds to every fault it reports, ABI §13).

- Device → thread: `Resume { now: Tick, levels: [u8; 16], adc: Option<(channel, code)>, settings, horizon: Tick }`
  or `Stop`.
- Thread → device: `Yield { effects: Vec<Effect>, wait: Wait }`, `Panicked { message, at: Tick }`.
- `Effect` = `Drive { pin, mode, at }`, `Pull { pin, pull, at }`, `Pwm { pin, period, duty, at }` (the period in
  ticks, not rounded, and the duty as a fraction, section 4.4),
  `Dac { channel, code, at }`, `Line { text, at }`, in firmware order, so `at` never decreases.
- `Wait` = `Digital { at }` (a read of `level`), `Analog { channel, at }`, `Time { at }` (lookahead or the end
  of a `delay` past the horizon).

The thread runs **only** between a `Resume` and its `Yield`; the device blocks on the channel meanwhile
(`recv_timeout(watchdog)`). So the firmware is a coroutine on its own stack: the solver and the firmware never
run at once (SYNC-10), and ABI §12.3 holds because every `commit` is made on the reaction's thread from the
`Effect`s. The firmware's `Mcu` and its handles share one `Rc<FirmwareClock>` (thread-local: they never leave
the firmware thread), which holds the time, the effect buffer and the sender.

### 3.3 Time

- Time is `Tick(u64)`, ticks of the session's `RESOLUTION` (SYNC-01). `call_cost`, `loop_cost` and `lookahead`
  are converted once at `start`, rounded **up**; under one tick is a fault (SYNC-05).
- **Every conversion of time is exact integer arithmetic.** At `start` the resolution `f64` is read once as its
  shortest round-trip decimal (`3e-15`, `1.127e-12`), an exact `a/10^k`; the units the HAL counts or waits in
  are exact decimals (ms = 1/10^3, µs = 1/10^6, ns = 1/10^9; no conversion uses seconds, so none gets a ratio) and
  so are the timing params. Each ratio of ticks per unit is reduced by its
  gcd once and stored (`TickRatio`); a count (`millis`, `micros`) is `floor(tick · units / ticks)` and a span
  (`delay_*`, a param) is `ceil(count · ticks / units)`, each a `u64 × u64 → u128` mul-div. A resolution whose
  reduced ratio of one of these units does not fit two `u64` is a TIMING fault at `start` naming the unit; nothing is
  approximated. So `delay_ms(n)` then `millis()` reads `n` back at any resolution of at least a tick per ms.
- A call at `t` acts at `t` and advances the clock to `t + call_cost` (SYNC-02); `delay(d)` advances by `d`
  rounded up and costs nothing else (SYNC-03); `millis()`/`micros()` are calls and cost `call_cost` (that also
  makes a busy-wait on `millis()` advance time). After `loop_once` returns, the clock advances by `loop_cost`
  (SYNC-04). Since both costs are at least one tick, firmware time strictly increases at each call and each
  loop: **this is the zero-time loop guard**, and no loop that calls the HAL can spin at one instant.
- **What is a call.** Taking a GPIO, ADC or DAC channel is a call: `output` drives low, `input` releases the pad
  and sets its pull, `pwm` writes duty 0 (the pad goes low); `flex`, `adc` and `dac` write nothing. Every pin
  write and read, a DAC write in range and a duty write are calls; a serial line is one call when its `\n`
  arrives (the text before it costs nothing), whatever the number of records it makes. `serial()`, `delay()`,
  `is_set_high`/`is_set_low` (the handle's own state), `max_code()` and a refused DAC write are not calls and
  cost nothing. Every read yields, also a read at the very instant of the resume (the device then commits `wake`
  with `after = 0`, one microstep later).
- **Outputs** are buffered and never stop the firmware (SYNC-06). **Reads** stop it: the thread yields
  `Digital`/`Analog` and waits for `Resume`. **Run-ahead**: after any call whose new time passes `horizon`, the
  thread yields `Time { at }` (SYNC-09); this bounds the pending commits and stops a firmware that only writes
  from running forever inside one reaction.

### 3.4 The reaction `run`, step by step

1. **At `start`**: if `transient` is false, commit nothing (D3, SYNC-13; the ports' initial values hold). Else
   stop a thread left from an earlier analysis (`Stop`, join), check the params, spawn a new thread whose first
   act is `F::setup` (SYNC-12), and continue at 3 with `now = 0`.
2. **At `wake` or `adc_ready`**: `now` = `TICK`. The pending `Wait` is answered: `Digital` with the `level`
   snapshot of this microstep (SYNC-07: the snapshot is taken before any reaction of the microstep, ABI §8.5,
   so the order against an edge at the same instant is the microstep's); `Analog` only at `adc_ready` whose
   `adc_reply[k]` equals the sequence sent, with `adc_code[k]` (SYNC-08). An `adc_ready` for another sequence
   is a fault (it cannot happen while the wrapper is `GenericMcu`).
3. Send `Resume`; receive `Yield` (or fault, section 3.6).
4. Commit each `Effect` with `after = (at − now) × resolution` on its site; same-site commits are made in
   increasing `at`, so ABI §9.2 removes only the pending commits **after** a new one, which is exactly "the
   later write wins from its instant on" (a plain write after a PWM, PIN-10).
5. Commit PWM edges (section 4.4) up to the next wake.
6. For `Wait::Digital { at }` / `Time { at }`: commit `wake` with `after = (at − now) × resolution`. For
   `Wait::Analog { channel, at }`: if `at > now`, commit `wake` at `at` and keep the request for then; if
   `at == now`, commit `adc_request[channel] = sequence + 1` with `after = 0`.
7. Return `Continue`. The reaction never returns `FINISH`.

### 3.5 Shutdown

`McuDevice` is dropped by `destroy` (ABI §8.3), when the session drops the circuit. It sends `Stop`; the thread,
parked in a HAL call, receives it and unwinds with `std::panic::resume_unwind(Box::new(Stopped))`, which the
thread's top `catch_unwind` recognises as an orderly stop; the device joins it (SYNC-15). A thread that is not
parked (it spins, D4) cannot be stopped: the device has already faulted by the watchdog, and on drop it detaches
that thread and says so in the log; the process keeps one spinning thread until it exits. This is the one
non-clean outcome, and it follows a run that already failed loud. The drop never waits longer than the watchdog
(D4): after the `Stop` it waits for the thread's end of the channel to close at most one watchdog of wall time,
and a thread still running then (a firmware that catches the `Stopped` unwind itself and calls the HAL no more)
is detached the same way, the log naming its `mcu:<firmware type>` thread. From the stop on, a HAL call neither
blocks nor unwinds again (the port is released): a destructor that writes a pin during the stop's unwind would
otherwise abort the process. A panic alone does not release the port: a destructor's calls while a panic unwinds,
and every call after a panic the firmware catches, still reach the circuit and read it; a `Stop` that arrives
while a panic unwinds releases the port instead of unwinding again. A panic keeps its own tick: the port records
the firmware time when the unwind began, before any call a destructor makes. The port sees an unwind only through
its calls (the first call made while unwinding records the time before it; a call made outside an unwind clears it),
so one case is not exact: after a panic the firmware catches, a second panic **with no HAL call between the catch
and it** reports the start of the first unwind (50, where the destructors of the first had moved the time to 60).
This touches only the time in the text of the FIRMWARE fault; the effects and the run are exact. Making it exact
would take a process-global panic hook (to see each panic begin on the thread), which a host library must not
install, so the limit is kept and recorded here.

### 3.6 Failures (FAIL-01 to FAIL-04)

| Failure | Detected by | Outcome |
| --- | --- | --- |
| Firmware panic | the thread's `catch_unwind` → `Panicked { message, at }` | `Fault` "firmware of `<path>` panicked at t = … s: <message>" (ABI §13 adds the tick and path) |
| No `Yield` within `watchdog` wall seconds | `recv_timeout` | `Fault` "firmware of `<path>` made no HAL call for 10 s of wall time after t = … s (a loop with no HAL call?)" |
| Library built with `panic = "abort"` | `cfg!(panic = "abort")` in `McuDevice::create` | `create` faults: "built with panic = \"abort\": a firmware panic would abort the simulator; build the cdylib with panic = \"unwind\"" |
| Another ABI revision (D7) | `ExternalLibrary::open` | `E0372` naming both revisions |
| A pin or channel out of range or taken twice | the `Mcu` method | a panic in the firmware, so row 1 (FW-08) |
| A HAL method's runtime error (unknown level, DAC out of range) | the handle | the `Result` the trait returns; a firmware that `unwrap`s it panics, row 1 |

### 3.7 Determinism (SYNC-11)

The firmware runs at fixed points of the solver's order; its time is integer ticks; the reaction is called
once per firing (ABI §8.5 `IRREVERSIBLE`); every value it receives is a snapshot of a microstep. Nothing reads
the wall clock except the watchdog, which only faults. A firmware that reads its own wall clock, randomness or
global state that another instance shares is the author's non-determinism, stated in the `Firmware` docs.
Statics of a library are shared by every instance that uses it (ABI §12.2 forbids mutable global state to the
library; `piperine-mcu` has none but the write-once export registry, 5.1).

## 4. Ports, bytes and `GenericMcu` (settles item 4)

### 4.1 `std::mcu` (D2: new file `crates/piperine-language/std/mcu.msl`, read only when a path names it)

```rust
/// The one-driver bundle between a firmware core and `GenericMcu`, seen from the core.
pub struct McuIo {
    out drive: [Bit<u8>; 16] = [2; 16],      // 0 low, 1 high, 2 released
    out pull: [Bit<u8>; 16] = [0; 16],       // 0 none, 1 up, 2 down
    in level: [Bit<u8>; 16],                 // 0, 1, 2 unknown
    out adc_request: [Bit<u32>; 4] = [0; 4],
    in adc_reply: [Bit<u32>; 4],
    in adc_code: [Bit<u32>; 4],
    out dac_code: [Bit<u32>; 2] = [0; 2],
    in adc_bits: Bit<u8>,
    in dac_bits: Bit<u8>,
}

nature McuPad;                               // private: one resolved net per pad
impl Resolve<Driven> for McuPad { /* Driven::strongest, as a design's own nets do (MD-83) */ }

pub module GenericMcu<F: Fn(McuIo)>(gpio: [Electrical; 16], adc: [Electrical; 4], dac: [Electrical; 2],
                                    vdd: Electrical, vss: Electrical) {
    firmware: F;
    ron: f64 = 25.0; rpull: f64 = 45k; vth: f64 = 1.65; hyst: f64 = 0.33; tr: f64 = 10n;
    vref: f64 = 3.3; adc_bits: u8 = 12; dac_bits: u8 = 8; rdac: f64 = 1k;
    signal io: McuIo;
    pub let core = firmware(io);             // the firmware instance: records at `<path>.core.serial`
    signal pad: [McuPad; 16];
    for k in 0..16 {
        pad[k] = McuDrive::driven(io.drive[k]);
        let pin = Bidir(pad[k], gpio[k], vdd) { rout: ron, vth: vth, hyst: hyst, tr: tr };
        io.level[k] = McuDrive::level(pad[k]);
    }
    io.adc_bits = adc_bits;
    io.dac_bits = dac_bits;
}
// analog: the switched pull of each pad and the DAC sources; digital: the ADC handshake (4.3)
```

The text above is a sketch: names are final, the spelling of each line is the implementer's, held to the spec
by the tests. As written (T41, risk R5): an array of resolved nets is refused (`P0001`), so each channel is a module
of its own, placed by a generation `for` with the elements of `io`: `McuGpio` (the `McuPad` net, `Bidir`, the level
and the switched pull), `McuAdc` (the handshake of 4.3) and `McuDac` (the source of 4.3). Each GPIO pad and ADC input
also leaks `rleak` (1 TΩ) to `vss` (A6), so an unconnected pin is not a floating node. `McuDrive` (a type of `std::mcu` with two functions) maps the byte codes: `driven(0) = strong(false)`,
`driven(1) = strong(true)`, `driven(2) = Driven::Z`; `level` gives 0 or 1 for a resolved 0 or 1 and 2 for X or Z.

### 4.2 GPIO, direction and pulls

`Bidir` (§22.4.3) is the pad, unchanged: while the core drives, the node follows `v(vdd)` or 0 behind `ron`
(PIN-03); while the core releases, `Bidir` makes no contribution and drives the net with what it sees (PIN-04),
so `level` reads the pad thresholded with `vth ± hyst/2` (PIN-06). Direction is the drive code alone:

| Firmware handle state | `drive[k]` | `pull[k]` |
| --- | --- | --- |
| `OutputPin` low / high | 0 / 1 | as set |
| `InputPin` (floating, up, down) | 2 | 0 / 1 / 2 |
| `FlexPin` released, open-drain high | 2 | as set |
| `FlexPin` open-drain low | 0 | as set |

The pull is electrical, in `GenericMcu`'s `analog` block: `if io.pull[k] == 1 { i(gpio[k], vdd) +> v(gpio[k],
vdd) / rpull; }` and the same to `vss` for 2 (PIN-05). A change of `pull` is a jump, as `Bidir`'s `driving` is.
`Bidir` and `D2A` reference the global ground; `vss` is the reference of the ADC, the DAC and the pull-down.
A `vss` that is not at ground shifts the output levels by `v(vss)` (risk R4).

### 4.3 ADC and DAC

ADC, the handshake of 3.4 step 6 on the MSL side:

```rust
digital<F> for GenericMcu<F> {
    for k in 0..4 {
        on io.adc_request[k].changed() {
            io.adc_code[k] <- quantize(v(adc[k], vss), vref, adc_bits);   // PIN-07, the accepted solution at the instant
            io.adc_reply[k] <- io.adc_request[k];                         // the echo makes a change even for an equal code
        }
    }
}
```

The read is at the instant the request is committed: `adc_request` changes at microstep n+1, the reaction above
reads the accepted solution (a `ContinuousRead` landing) and commits for n+2, where `adc_ready` fires the
core. DAC: `analog` contributes `i(dac[k], vss) +> (v(dac[k], vss) − transition(level, 0, tr, tr)) / rdac` with
`level = io.dac_code[k] / (2^dac_bits − 1) · vref` (PIN-08). The range check of PIN-09 is in the HAL, which knows
`dac_bits` from its input.

### 4.4 PWM as a timed digital output

PWM is a mode of a GPIO, run by the device, not by the firmware thread. `pwm(n, f)` keeps the period in ticks
**unrounded**, `period = 1 / (f · resolution)`; under 2 ticks (or `f` not finite and positive) the call panics
naming the frequency and the resolution. `SetDutyCycle::max_duty_cycle()` is `u16::MAX`, and a duty write is
`Effect::Pwm { pin, period, duty: u / max, at }`.

`PwmGenerator` (one per pin, in the device) holds `{ start: Tick, period: f64, duty: f64 }` from that effect.
Its wave goes high at `start + round(k · period)` and low at `start + round((k + duty) · period)`, `k = 0, 1, …`,
**each instant rounded on its own** to the nearest tick, as PIN-10 writes it (an integer period would drift from
`k/f` when `1/f` is not a whole number of ticks). `edges_until(next_wake)` gives the edges after its last window
up to `next_wake`, in increasing order; its first window starts at `start` inclusive, and the edge at `start` is
the wave's first level, so the device commits a PWM effect through its generator alone and no edge twice. Two
edges that round to one tick leave the later one (a pulse under half a tick is no pulse), and an edge that does
not change the level is not given. Duty 0 or full is one level at `start` and no edges (PIN-11). At each
reaction, after the firmware's effects, the device commits the generator's edges on `drive[k]` (3.4 step 5);
while any PWM runs, the next wake is at most `now + lookahead`, so edges are committed in windows. A later write
to the pin at `t` removes, by ABI §9.2, the edges committed for after `t`, and `end_at(t)` drops every edge of
the generator at or after `t` (PIN-10).

## 5. The firmware author's API (settles item 5)

### 5.1 `Firmware` and the export

```rust
/// A program for the generic MCU: `setup` once, then `loop_once` until the analysis ends.
pub trait Firmware: Sized + 'static {
    /// Takes the pins and channels the program uses and returns its state.
    fn setup(mcu: &mut Mcu) -> Self;
    /// One pass of the main loop.
    fn loop_once(&mut self, mcu: &mut Mcu);
    /// The library `piperine_abi_1` returns: one device type, `mcu`, running this firmware.
    fn export() -> *const RawLibrary { McuLibraries::of::<Self>() }
}
```

`Firmware` is not `Send`. The handles share the firmware's `Rc<FirmwareClock>` (3.2), so they are not `Send`,
and a firmware that keeps its handles in its state, as every one does, could not be `Send`. Nothing needs it:
the `Firmware` value is made by `setup` on the firmware thread and never leaves it; the closure sent to the thread
holds no value of `F`, only the type.

`McuLibraries` is a write-once registry keyed by `TypeId` (a `OnceLock<Mutex<Vec<(TypeId, &'static
RawLibrary)>>>`): generic statics do not exist in Rust, and each entry, once written, is immutable and lives to
the end of the process (ABI §2.1). The user's crate writes the one exported symbol, which only a library can
own (code rule 3 allows ABI exports):

```rust
#[unsafe(no_mangle)]
pub extern "C" fn piperine_abi_1() -> *const piperine_abi::raw::RawLibrary { Blink::export() }
```

`McuDevice<F>` implements `DeviceImplementation` (Annex E.3); `Thunk::implemented::<McuDevice<F>>("mcu")` is
the device type. The shape is the same for every `F` and is built once by `McuShape`.

### 5.2 `Mcu` and the handles

| `Mcu` method | Returns | Traits |
| --- | --- | --- |
| `output(n)` | `OutputPin` | `embedded_hal::digital::{ErrorType, OutputPin, StatefulOutputPin}` |
| `input(n, Pull)` | `InputPin` | `embedded_hal::digital::{ErrorType, InputPin}` |
| `flex(n)` | `FlexPin` (`set_as_output`, `set_as_input(Pull)`, `set_as_open_drain`, `release`) | all three digital traits |
| `pwm(n, frequency_hz)` | `PwmPin` | `embedded_hal::pwm::{ErrorType, SetDutyCycle}` |
| `adc(k)` | `AdcChannel` | `piperine_mcu::analog::AnalogInput` |
| `dac(k)` | `DacChannel` | `piperine_mcu::analog::AnalogOutput` |
| `serial()` | `Serial` | `core::fmt::Write` |
| `delay()` | `McuDelay` | `embedded_hal::delay::DelayNs` |
| `delay_ms`, `delay_us`, `millis`, `micros`, `now_seconds` | — | `Mcu` also implements `DelayNs` |

Every handle is owned (no borrow of `Mcu`), so it can be moved into an `embedded-hal` driver. A channel is taken
once (FW-08). `PinError` is `Unknown` (X or Z, PIN-06) and implements `embedded_hal::digital::Error`
(`ErrorKind::Other`). Not covered, by the Out of Scope: `digital::Wait`, I2C, SPI, `embedded-io`, interrupts.

## 6. What the spec, the ABI text and `GAPS.md` gain or lose (settles item 6)

### 6.1 Spec amendments, **PARA REVISÃO**

| Where | Amendment |
| --- | --- |
| Part III §8.5.11 | (D9) A `"cosim"` port may be a bundle whose every leaf is a one-driver discrete carrier, or an array of them, with a direction; the bundle stands for its leaves in field order, and the producer view is the module's. |
| Part III §8.5.9 | With no `model`, the artifact must hold one model; several are `E0372` naming them. (A precision of "when the artifact holds several".) |
| Part III §8.5.10 | What "match" means for `"cosim"`: by position, the descriptor's port has the port's layout, element count and initial value; an `out` port is committed by a reaction of the descriptor and an `in` port by none; a listed param has a descriptor param of its name and layout. A listed param's default is passed to the descriptor. |
| Part III §8.5, `"cosim"` row | The descriptor's every reaction carries `IRREVERSIBLE` (ABI §8.5); one that does not is `E0373`. |
| Part III §8.5 errors table | `E0372`, `E0373` are reported when the host opens the design, at the extern module's position (the phase column reads "elaboration (when the host opens the design)"). |
| Part VII, new §22.14 | `std::mcu`: `McuIo`, `GenericMcu`, its params and the formulas of PIN-03 to PIN-11; outside the prelude, read when a path names it (§22 rule 6). |
| ABI §1.6 | (D6) The leaf `TEXT` 12: UTF-8 bytes, `count` the capacity, zero-padded; a reader stops at the first zero. |
| ABI §11 | (D7) `piperine-abi` has a revision number; a Rust producer writes `piperine-abi r<N>` in `Library.build`; a loader refuses a library whose build names another revision. A build string of another form is checked by §11.3 alone. |

### 6.2 `GAPS.md`

L33 changes from "`extern` modules: `"osdi"`, `"cosim"`, `#[link]`" to "`extern "osdi"` modules", owner
`foreign-models`; the coverage line of Part III §8.4–§8.5 and the "Foreign models" row are updated. No new row:
nothing this feature makes is refused (interrupts, I2C and the rest are product scope, not language forms).
`refusal/forms.rs`: the `ExternModule` row becomes `extern "osdi" module`, owner `foreign-models`.

## 7. ABI gaps of `device-plugins` (settles item 7)

| Gap (idea.md) | Needed here? | Why |
| --- | --- | --- |
| 1. MSL `extern "cosim"` → load and bind through `Session`/CLI | **Yes**, the core of this feature | section 2 |
| `HORIZON` run-ahead (gap 4, assessment 1) | No | the core reads no `HORIZON`; it wakes at its next read (discussion.md, 2026-12-07: "`HORIZON` is a hint") and `IRREVERSIBLE` gives it an exact instant |
| Validity window of an input (assessment 2) | No | only speed: a polling loop wakes once per read (R1) |
| Snapshot / restore (gap 5, assessment 3) | No | the core is `IRREVERSIBLE`; no input interrupt means nothing to roll back |
| A text param (gap 3, assessment 4) | No | the path is the `#[link]` path |
| Cheap wakes (assessment 5) | No | each wake is an analog landing (R1); correct, slower |
| Sink filtering, own event time (gap 6) | No | `wake` is a private event pin and no probe reads it; records carry their own tick because they are commits due at it |
| Packaging and trust (gap 2, item 8) | No | the user's own file |
| Exported stock devices (gap 7) | No | the circuit is MSL |
| A text leaf for records | **Yes under D6** | SER-01 |
| An ABI revision guard | **Yes under D7** | FAIL-04 |

## 8. Verification plan (settles item 8)

| Layer | Target (crate, file) | What it proves |
| --- | --- | --- |
| IR | `piperine-ir` tests: `external_body.rs` | `Ir::check` refuses an external body with behavior, nodes or children; serialization round trip |
| Language | `piperine-language` tests: `elab_extern_cosim.rs` | `E0371`, `E0374` (an `Electrical` port, a port with no direction), `#[link]` missing, path resolution (relative, absolute, no directory), bundle flattening order, `"osdi"` stays `P0001` |
| Plan | `piperine-plan` tests: `interface_shape.rs` | the interface shape of `McuIo` (positions, layouts, element counts, initial values, directions); fusion exclusion; every listed param passed |
| Transpile | `piperine-transpile` tests: `external_library.rs`, `descriptor_check.rs` | each `E0372` cause and each `E0373` difference, with hand-written devices of `piperine-mcu-fixtures`; the content-addressed copy (rebuilt bytes load anew, EXT-12) |
| `piperine-mcu` | unit tests of `Tick` arithmetic, `PwmGenerator`, `FirmwareClock`; `tests/device.rs` runs `McuDevice<F>` in-process through `piperine-device-fixtures` and the digital solver, with the scripted inputs of `scripted.rs` | SYNC-01 to SYNC-10, SYNC-12, SYNC-13, SYNC-15, SYNC-16, FAIL-01 to FAIL-03, FW-03, FW-08, PIN-10, PIN-11 without a library |
| `piperine-mcu` no_std | `cargo build -p piperine-mcu --no-default-features` on the Build line | FW-05, FW-06 |
| `std::mcu` | `piperine-api` tests: `generic_mcu.rs`, with a test firmware | PIN-01 to PIN-09, PIN-12 against the formulas |
| Records | `piperine-api` tests: `extern_records.rs` | SER-01 to SER-04 |
| End to end | root `tests/integrated/mcu_cosim.rs`, and one CLI case in `piperine-cli` | a trivial firmware (toggle a pin every 1 ms, read a pin fed by a pulse source, read an ADC on a divider, print the reads) in a 10 ms transient through `Session` and through `piperine run`; two runs compare equal (SYNC-11); EXT-13 |
| Guards | `piperine-repository-guards` | DOC-04, docs and naming of the new crate |

**How a test reaches the fixture library.** A cdylib cannot be a Rust dependency of a test on stable cargo.
`McuFixtureLibrary` (in `piperine-mcu-fixtures`'s `rlib` half, used by the tests) builds the fixture once per
test process with `cargo build -p piperine-mcu-fixtures --target-dir <CARGO_TARGET_DIR>/mcu-fixtures --offline`,
in its own target directory (no lock shared with the running `cargo test`), and returns the path. The Build line
also builds the crate, so a compile error shows there first. The `PIPERINE_CACHE_DIR` of the tests is under
the target directory, as elsewhere.

The end-to-end firmware is a test fixture, not the user's example (out of scope).

---

## Code Reuse Analysis

| Component | Location | How to use |
| --- | --- | --- |
| `Loaded::open` | `crates/piperine-transpile/src/load.rs` | the pattern and the checks of `ExternalLibrary::open` (size, minor, leaked handle) |
| `ShapeCheck` | `crates/piperine-transpile/src/shape_check.rs` | the layout comparison helpers of `DescriptorCheck` |
| `IncludedFiles` | `crates/piperine-language/src/elaboration/value/files.rs` | the resolution rule of `LinkTarget` |
| `PinLayout`, `ArrayPin` | `crates/piperine-plan/src/pin.rs`, `array.rs` | the interface shape's layouts and array pins |
| `Bidir`, `Driven`, `transition` | `std/convert.msl`, `std/nets.msl` | the pad, unchanged |
| `ShapeBuilder`, `DeviceImplementation`, `Thunk`, `RawLibrary::of` | `piperine-abi` | `McuShape`, `McuDevice`, the export |
| `piperine-device-fixtures` (`scripted.rs`, `binding.rs`) | `crates/piperine-device-fixtures/src` | the in-process tests of `McuDevice` |
| `IRREVERSIBLE` landing | `crates/piperine-digital-solver/src/landing.rs` | already exact; nothing to change |

## Error Handling Strategy

| Error scenario | Handling | User impact |
| --- | --- | --- |
| Library missing or unloadable | `E0372` at open | elaboration-style error at the `extern` line |
| Descriptor mismatch | `E0373` at open | names the first port or param that differs |
| Firmware panic, hang | reaction `Fault` | the analysis fails with path, time and message |
| `panic = "abort"` build | `create` `Fault` | the circuit fails to build, with the fix |
| HAL misuse | panic in the firmware | as a firmware panic |

## Risks & Concerns

| # | Concern | Location | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R1 | Every wake of an `IRREVERSIBLE` reaction is an analog landing | `crates/piperine-digital-solver/src/landing.rs:77` | a loop that polls without `delay` costs one landing per read (10⁶/s at 1 µs) | D5 defaults; `call_cost` is a param; the validity window and cheap wakes stay `device-plugins` items |
| R2 | `PlanNetlist` skips a param that holds its body's default | `crates/piperine-plan/src/netlist.rs:265` | the descriptor's default would win over the MSL one | external bodies pass every listed param (2.3) |
| R3 | `dlopen` returns the old mapping for a rebuilt file | `crates/piperine-transpile/src/load.rs:94` | a stale firmware in the Python host or a long process | content-addressed copy (2.4) |
| R4 | `Bidir`/`D2A` reference the global ground, not `vss` | `std/convert.msl` | wrong levels if `vss` is not at ground | documented on `GenericMcu`; `vss` is the reference of everything the module writes itself |
| R5 | `GenericMcu` needs generation `for` over arrays of nodes, resolved nets, `if` on discrete arrays in `analog` | GAPS L76 and neighbours | a form may be refused when writing it | a refusal found is a task of this feature (fix the form, or unroll the sixteen pads); no deferral |
| R6 | An unreleased ABI changes in place under a built firmware | ABI §11.1 | reading garbage | D7 |
| R7 | A spinning firmware thread cannot be killed | 3.5 | one leaked thread after a failed run | the watchdog fails loud first; documented |
| R8 | `spec-closure` phase 5 still changes elaboration on `sc-5-5e` | `types/`, `elaboration/` | merge conflicts | no rebase before the tasks (user plan, 2026-12-21): the feature merges after spec-closure phase 5 closes, through the one merge task at the end of `tasks.md` (T52) |
| R9 | Nested `cargo` in tests | section 8 | slow first run, offline needs a filled registry | own target dir, `--offline`, built once per process |

## Tech Decisions

| Decision | Choice | Rationale |
| --- | --- | --- |
| Firmware execution | a thread per instance in lockstep (coroutine) | stable Rust has no stackful coroutines; the lockstep keeps determinism |
| Cosim byte types | integers (`U8`, `U32`) | no dependence on MSL enum or `Logic` layouts |
| Where the ADC quantizes | in `GenericMcu` (MSL) | the electrical params live there; the formula is visible and tested |
| Descriptor check | new `DescriptorCheck`, not `ShapeCheck` | it compares an interface with a foreign shape |
| Device authoring | `ShapeBuilder` by hand | MD-90 keeps the attributes out of non-test crates |
| Firmware method name | `loop_once` | `loop` is a Rust keyword |

## Estimate

About 28 tasks in 7 phases: IR and language (5), plan and transpile with Session (6), `piperine-mcu` (8),
`std::mcu` (2), records and the ABI items D6/D7 (3), the fixture crate and the end-to-end tests (2), documents,
guards and `GAPS.md` (2).
