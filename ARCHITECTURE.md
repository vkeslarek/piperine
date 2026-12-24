# Architecture

Piperine turns text into numbers along one path, and each step has one owner type that builds the next step's input. No crate knows about the ones above it: the solver never sees MSL, and the language never sees a solver.

```
MSL source (.msl) → POM → types → elaboration → IR → plan → transpile → ABI → solver → api → cli
```

## The path

| Step | Owner | Crate | What it does |
| --- | --- | --- | --- |
| .msl | `File` | `piperine-language` | The syntax tree the parser returns (`msl::ast::File`) for each source file; the std library is embedded `.msl`. |
| POM | `Design` | `piperine-language` | The object model: the source as written, every name resolved, read through reflection handles. |
| types | `Types` | `piperine-language` | The type check of the supported subset, a side table over POM ids. |
| elaboration | `Elaborator` | `piperine-language` | Checks, then lowers a `Design` and a top module to an `Ir`. |
| IR | `Ir` | `piperine-ir` | The elaborated design: bodies, the flat instance table, nets; written only by `IrBuilder`, judged by `Ir::check`. |
| plan | `BodyPlan` | `piperine-plan` | The ABI shape of one body and what each function computes; `FusionPlan` groups the instances that run as one fused unit; `PlanNetlist` builds the design's circuit. |
| transpile | `Transpiler` | `piperine-transpile` | Prints each planned body as Rust, builds a `cdylib` with `rustc`, caches it and loads it. |
| ABI | `DeviceImplementation` | `piperine-abi` | The only device contract: `#[repr(C)]` shapes, the `DeviceImplementation` and `DeviceFactory` traits and their thunks. Its specification is `docs/abi/`, cited `ABI §n.m`. |
| solver | `Protocol` | `piperine-solver` | Owns time and events: analyses over a `CircuitInstance`, alternating the analog and digital sides. |
| api | `Session` | `piperine-api` | One run request from source to a bound circuit and its results, with every rule of what a run shows. |
| cli | `Cli` | `piperine-cli` | The `piperine` command: parses arguments, calls the api, lays out text, returns an exit code. |

The owner of `.msl` is the syntax tree of one file; of the POM, the `Design`. `Elaborator::run` calls the stages of the language in this order: it checks the `Design` into `Types`, then elaborates to an `Ir`. `plan` reads the `Ir` once per body, and the transpiler prints what the plan holds. The compiled library meets the solver through `DeviceImplementation`, the only door into it. Inside the solver, the analog and digital sides never call each other: everything that crosses is an event the owner of time carries.

## The compile path at scale

Every step of the path is linear in the size of the design, from 1 000 to 1 000 000 elements (`front-end-scaling`, MD-93). Where a step used to scan, it reads a side table built once, which answers what the scan answered in the same order and is never written into the POM or the `Ir`:

| Step | Side table | What it answers |
| --- | --- | --- |
| POM | `ImplementationIndex` (`pom/index.rs`) | the `impl`s of a type, in declaration order, built after the last load of the standard library |
| elaboration | `LineTable` | the line and column of a byte offset of a file |
| types | `HandedCarriers` | the carriers a module hands to its children, visited once per module |
| elaboration | the components of `DriveLoops` | the loops of undelayed drives, searched in linear net visits |
| elaboration | `NamedValues` | a body `let`, lowered once and bound once per function that reads it (MD-94) |
| plan | `DerivePlan` | the derive plan the print, the load and the bind share |
| digital solver | `NameRanks` | the order of the names of a fused bind |
| transpile | `PlaceIndex`, `FusedUnits` | a place of a fused unit, found by one lookup |

What grows with the design leaves the Rust text: the per-instance tables (the pins of a body, the rows of a fused unit's schedule) are written as bytes, `tables.bin`, by `TableWriter`, and the cache entry holds it beside `design.rs`, the library and the manifest; the hash of the table bytes joins the cache key. `rustc` brings the file into the library by `include_bytes!`, so the loaded library is still one self-contained file, and the runtime's readers decode it once; a short or foreign table is a fault naming its section. A large `analog` block is printed as functions over a frame of bounded length (`BlockChunks`), and a block under the bound is printed as before. `Session::compile_timing` gives the seconds of each stage of an open, and `compile_bench` holds the figures (`examples/buck/README.md`).

## A fused unit

A digital-only domain of a design may run as one device instead of one device per instance. `FusionPlan::of` (in `piperine-plan`) reads the `Ir` and the body plans and writes a side table: which instances are fused, in which domain, and, for each instance left out, a `FusionExclusion` with its reason. The POM and the `Ir` are never written. `piperine-transpile` prints each domain as one generated unit (one kernel per module body plus a schedule table per instance), and the netlist places the unit as one device, `FusedDevice`, under the same device ABI: the raw layout does not move, and a foreign device never sees a unit. A domain's mode, `Full` or `Tracked`, is chosen by a static rule (`ModeRule`) or forced by the host.

**The rule of pass groups.** A unit's `react` call computes more than the one microstep it was called at. Pass 1 is what the event engine does for the members at microstep n, reading the store. While the domain is closed (nothing outside it writes its internal nets), the call runs the whole static order again over its private copy and appends one group per pass: pass k is what the engine would do at microstep n + k - 1. Each group opens with a commit through statement 0 (the registers: the whole block when the pass committed a register, a zero-length commit when it committed none) followed by the boundary commits and the records, in the order the engine would have applied them. The engine lands group g at microstep n + g by a side table of the plan, and a pass that commits no register keeps no microstep alive, exactly as unfused. The passes stop when no trigger is set, when the domain is not closed (later passes then run at their own microsteps through the engine), when a pass faults or finishes the run (it is dropped and runs again as pass 1 of a new call), or at `pass_limit` passes, the session's microstep bound. A fused run is therefore byte for byte the unfused run; the event engine is its oracle. The decision is recorded in `.specs/STATE.md` (MD-91) and nowhere in `docs/abi`.

## The crates

| Crate | Purpose |
| --- | --- |
| `piperine` | Root package: re-exports `piperine-api` unchanged. |
| `piperine-abi` | The device ABI; a leaf crate. |
| `piperine-abi-conformance` | The checks a device library is held to from outside, over a library a loader opened. |
| `piperine-abi-macros` | The attributes that write the bookkeeping of a device; the one crate that may define macros. |
| `piperine-analog-solver` | The continuous side: MNA, Newton, TR-BDF2, crossings. |
| `piperine-api` | The host library; every rule of what a run prints or judges. |
| `piperine-cli` | The `piperine` binary, a shell over the api. |
| `piperine-conformance` | Test-only: the conformance suite of the specification: the ledger of its rules, the cases and the oracles. |
| `piperine-device-fixtures` | Test-only: the hand-written ABI devices the back-end suites share. |
| `piperine-digital-solver` | The discrete side: byte nets, commit queue, instants, microsteps. |
| `piperine-embedded` | What a firmware depends on, on every chip: the `embedded-hal` family re-exported, the capability traits and chip descriptions; a leaf crate, `no_std`. |
| `piperine-embedded-esp32` | The ESP32 for `piperine-embedded`: its description on any host, and the chip itself behind the feature `chip`. |
| `piperine-heap-fixtures` | Test-only: the counting allocator that bounds a run's memory. |
| `piperine-ir` | The IR object model; a leaf crate. |
| `piperine-ir-fixtures` | Test-only: hand-built IR bodies the IR's consumers share. |
| `piperine-language` | The front end: `msl/`, `pom/`, `types/`, `elaboration/` and the embedded `std/`. |
| `piperine-language-fixtures` | Test-only: source texts, designs and readers for the language tests. |
| `piperine-mcu` | The simulated chip: a firmware against `piperine-embedded` run in lockstep with a transient; links `piperine-abi`, as generated device code does. |
| `piperine-mcu-embassy` | Embassy on the simulated chip: its executor and its time driver over the firmware's clock. |
| `piperine-mcu-fixtures` | Test-only: the cosim device libraries the loader and records tests open as files, each built once per process. |
| `piperine-numbers` | Numbers of any width, also embedded as runtime source; a leaf crate. |
| `piperine-numbers-fixtures` | Test-only: the exact oracle and the operand generator of the number tests. |
| `piperine-parity` | Test-only: ngspice parity of the MSL twins and the harness the integration targets share. |
| `piperine-plan` | What the transpiler reads: the plan of a body, the fusion plan and the design's circuit. |
| `piperine-project` | `Piperine.toml`, dependencies, the lockfile. |
| `piperine-python` | The private native extension of the Python host: the PyO3 boundary over `piperine-api`, outside the default build. |
| `piperine-repository-guards` | Test-only: the guards over the repository itself and the scan they share. |
| `piperine-solver` | The owner of time: analyses, the owner protocol, device binding. |
| `piperine-transpile` | IR printed as Rust, built, cached, loaded. |

Every crate's `lib.rs` opens with its purpose, its module map and its data path (input type → stages → output type); a guard holds the data path to types that exist.

## The guards

`crates/piperine-repository-guards` reads the repository and fails on what drifts: a crate without its purpose, module map and data path (`structure`); a name outside the glossary or a free function outside the language's exceptions (`naming`, `ownership`); an item without a doc comment or a comment that cites a feature id (`documentation`); a dependency arrow that breaks the layers (`boundaries`); a proof that names no test (`proof_ledger`); a test with no verdict (`worklists`). Allowance files under `allowances/<crate>/` list what is wrong today; a guard fails on a violation they do not list and on a row that no longer exists, so they only shrink.
