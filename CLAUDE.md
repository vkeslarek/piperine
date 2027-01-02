# Piperine — Claude Code Instructions

Piperine is a mixed-signal language (MSL) and its simulator. Source in MSL is parsed, checked and
elaborated into an IR; the IR is printed as Rust and built into a device library that speaks one
device ABI; a native solver (an owner over an analog and a digital sub-solver) runs it. Rust
workspace, edition 2024. `docs/spec/` is the only grammar and semantics source.

## Pipeline

```
MSL source (.msl) + embedded std (crates/piperine-language/std/*.msl)
  │ piperine-language   msl/ parse ─► pom/ Design (the source, resolved) ─► types/ check ─► elaboration/ elaborate
  ▼
Ir                  piperine-ir     arenas + typed ids, check, printer
  │                 piperine-plan   BodyPlan (ABI shape + function table), FusionPlan (which instances run as one fused unit), Netlist::circuit
  ▼
device library      piperine-transpile  IR ─► Rust ─► rustc ─► cdylib exporting piperine_abi_1 (cached)
  ▼
piperine-abi        the device ABI (#[repr(C)] contract, DeviceImplementation trait) — the only device contract,
                    specified in docs/abi/ and cited ABI §n.m; piperine-abi-macros writes a device's bookkeeping
  ▼
piperine-solver     owner: analyses + owner protocol ─┬─ piperine-analog-solver  (MNA, Newton, TR-BDF2)
                                                     └─ piperine-digital-solver (byte nets, events)
  ▼
piperine-api        Project, Session, params, probes, records ◄── piperine-cli (`piperine`)
```

The owner type of each step (`ARCHITECTURE.md` has the table): `File` (the `.msl` syntax tree), `Design` (the POM), `Types`
(the check), `Elaborator`, `Ir`, `BodyPlan`, `Transpiler`, the ABI's `DeviceImplementation`, the solver's `Protocol`,
`Session` in the api and `Cli`.

Dependency arrows are part of the design — breaking one is a regression:
- `piperine-abi`, `piperine-ir` and `piperine-numbers` are leaf crates (no in-tree dependency).
- The sub-solvers depend only on `piperine-abi` and never on each other or on the owner; analog
  and digital meet only through events at an instant, run by the owner protocol.
- Generated device code links only `piperine-abi` and the embedded runtime (`runtime/`, which embeds
  `piperine-numbers` as source).

## UNBREAKABLE RULE — the POM mirrors the source

The POM (`piperine-language/src/pom/`) is what the author wrote, every name resolved. Resolution and
elaboration only *add* links or *validate*; they never rewrite authored structure. The elaborator
reads the POM and never writes it. Anything collapsed, flattened, hoisted or monomorphized lives
in the IR or in a separate side table, never in the authored module/instance tree. An `alias` is
stored as written (its own bindings); the chain to its module is a derived walk, never stored.

## Crates

| Crate | Role |
|---|---|
| `piperine-language` | Front end: `msl/` (lexer, parser, printer, formatter), `pom/` (the object model + reflection), `types/` (checker), `elaboration/` (POM → `Ir`), `std/` (the standard library, in MSL; a namespace such as `std::spice` is read only when a path reaches it). |
| `piperine-ir` | The IR object model, builder, `Ir::check`, and the printer (the text is for reading: there is no parser). |
| `piperine-plan` | What the transpiler reads: a body's ABI shape and function table; the fusion plan (the domains of a design that run as one unit, a side table beside the `Ir`); the design's circuit. |
| `piperine-transpile` | IR printed as Rust, built by `rustc`, cached by hash, loaded. |
| `piperine-abi` | Device ABI: raw layout, shapes, `DeviceImplementation` and `DeviceFactory` traits, thunks, `caller::DeviceHandle`, partials verification. `unsafe` only in `raw.rs`, `thunk.rs`, `caller.rs`. |
| `piperine-abi-macros` | The device-authoring attributes (`shape_tables`, `device_code`, `function`, `reaction`): the one crate that may define macros; a proc-macro crate, used only by its own tests and the Book's listings. |
| `piperine-abi-conformance` | The checks a device library is held to from outside, one line per check (`LibraryConformance`); for whoever writes a library by hand or generates one. |
| `piperine-numbers` | Integers of any width, exact `f16`, correctly rounded `f128`; also embedded as runtime source. |
| `piperine-solver` | Owner: analyses (op/dc/ac/tran/noise/…), owner protocol, device binding, `CircuitNet` naming. |
| `piperine-analog-solver` | MNA + linear algebra, `ConvergencePlan` (gmin/source stepping, Newton), `TrBdf2` + LTE, device assembly. |
| `piperine-digital-solver` | Byte-net event engine: commit queue, levelized order, instants, time advance. |
| `piperine-python` | The Python host (`piperine` on PyPI-style wheels): PyO3/maturin abi3-py311 extension plus a pure-Python facade over `piperine-api`; outside `default-members`, built by `maturin` with the `python` feature. Tested by installed-package `pytest`; held to the Rust host by `host_surface.tsv`. |
| `piperine-api` | The host library: `Project`, `Session`, `Params`, `Probe`, `Record`, `Verdict`, `Failure`. Every rule of what a run prints or judges lives here. Root package `piperine` re-exports it. |
| `piperine-cli` | The `piperine` binary, a thin shell over `piperine-api`. |
| `piperine-mcu` | The generic MCU (feature `mcu-cosim`): `Firmware`, `Mcu` and its `embedded-hal` handles, the firmware thread run in lockstep with its reaction, the PWM generator. Depends on `piperine-abi` (feature `simulator`, the default) and `embedded-hal`; with `default-features = false` it is `no_std` and holds the analog traits alone. No core crate depends on it. |
| `piperine-project` | `Piperine.toml`, dependencies, lockfile. |
| `piperine-parity` | Test-only: ngspice parity of the MSL twins under one `ToleranceContract`, runs MSL from source, the buck targets. |
| `piperine-conformance` | Test-only: the conformance suite of the MSL specification: the ledger of its rules (`ledger/`), its cases in MSL (`cases/`) and its oracles. |
| `piperine-device-fixtures` | Test-only: the hand-written ABI devices the back-end test suites share, one type per device, `PartialsCheck`, and `View` (an ABI shape read as plain values). Depends on the ABI and the sub-solvers. |
| `piperine-numbers-fixtures` | Test-only: `ExactRational`/`ExactOracle` (the exact oracle) and `ShiftGenerator` (the deterministic operand generator) the number tests of `piperine-numbers` and `piperine-parity` share. Depends on `piperine-numbers` alone. |
| `piperine-heap-fixtures` | Test-only: `HeapCounter`, the counting allocator the two memory-bound `piperine-api` targets share. No in-tree dependency. |
| `piperine-mcu-fixtures` | Test-only: the cosim device libraries the loader, descriptor-check and records tests open as files: each an `[[example]]` built as a `cdylib` once per process by `McuFixtureLibrary::path`; the hand-written device of `McuIo`'s shape and one mismatch device per `E0373` cause. Depends on `piperine-abi` alone. |
| `piperine-ir-fixtures` | Test-only: the hand-built IR bodies the tests of ir, plan, transpile and parity share (`Buck`, `Devices`, the expression builders, `TopDesign`). Depends on `piperine-ir` alone. |
| `piperine-language-fixtures` | Test-only: the source texts, designs and readers the tests of `piperine-language` share (`PomSource`, `CheckedSource`, `LoweringCodes`, `SourceElaboration`, `ElaborationForms`, `IrReading`, `BuckSource`, `GenericSources`, `SpecCorpus`, `SpecTables`). Depends on `piperine-language` and `piperine-ir`. |
| `piperine-repository-guards` | Test-only: the guards over the repository itself (workspace boundaries, suite hygiene, the proof ledger) and the source scan they share. |

## Build and test

```sh
cargo build                                   # default members; zero warnings is the bar
cargo test -p <crate>                         # the crates you touched
cargo test -p <crate> --test <target>         # one target
cargo test -p piperine --test integrated      # small mixed-signal designs end to end (~30 s)
```

- The whole workspace builds: `cargo build --workspace --all-targets`. The full test run is
  `cargo test --workspace`, once per feature (gate policy below).
- **Gate policy:** per task and per batch, build + the touched crates/targets only. The full gate
  runs **once per feature**, at final verification before merge, and has three stages, none run twice:
  the Build line (with the `--no-run` lines), `cargo test --workspace` once, and the buck stage of
  `examples/buck/README.md`. `cargo test --workspace` runs every parity target and the twins against
  ngspice, which must be on `PATH` (a missing ngspice fails them); there is no separate parity stage.
- The designs the tests compile are kept in `<target dir>/piperine-compile-cache` between runs (bounded,
  keyed by the hash of the generated source, the runtime, the ABI and the compiler); remove it for a cold run.
- The buck targets are `test = false`; run them by name (`buck_*`, `book_buck`, `buck_scenarios`)
  as listed in `examples/buck/README.md`. So are `floats_exhaustive` of `piperine-numbers` (every `f16` transcendental
  over all inputs; run when that crate changes) and the two bench targets of `digital-performance`, `digital_bench` and
  `digital_bench_heap` (`cargo test --release -p piperine-api --test digital_bench -- --nocapture`, alone on the machine, one
  `DIGITAL_BENCH` group per process, pinned with `taskset -c 2`); the benches print `GATE` lines and are never part of a gate run. `--all-targets` does not build them, so the Build line also
  runs that README's `--no-run` lines (compile only); a guard requires every `test = false`
  target to be named on one.
- **The large tiers are opt-in measurements, outside every feature's gate** (user, 2026-12-11: "retira os testes
  grandes do gate"). The 100 000-element cases of `digital_bench` and `compile_bench` (`DIGITAL_BENCH_HEAVY=1`,
  `COMPILE_BENCH_HEAVY=1`), the 1 000 000-element ones (`COMPILE_BENCH_MILLION=1`), their Verilator twin builds and
  the sized runs of the scale spike (`PIPERINE_SCALE_SPIKE_CHAINS`) are off by default, live only in `test = false`
  targets, are still built by the `--no-run` lines, and are never a stage of the gate or of a proof run.
- Never retune a tolerance. ngspice parity first; `ToleranceContract` is the only place a
  numeric tolerance is written.
- Build hygiene: set `CARGO_TARGET_DIR` per worktree (never share one between concurrent builds),
  `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` keep the target dir small. Watch disk space.

## Code rules (binding)

1. **Code follows the spec.** A divergence from `docs/spec/` or the Book is a defect to fix, or
   a spec amendment the user approves — never an accepted documented state.
2. **Fail loud.** A form not supported yet is refused by name (`P0001`, or `Unsupported` in the
   transpiler), with an owner in `GAPS.md`. Never a silent `0.0`, no-op or fallback.
3. **No free functions** (tests included): every function is a method of a type or trait that
   owns it. Exceptions only where the language requires one (`main`, `#[test]`, ABI exports).
4. **Names say what things do:** full words, no abbreviations, object-oriented naming; one
   purpose per type; files named for their system role (never `utils.rs`).
5. **No god methods;** small methods, flat control flow. No file-scope lint suppression,
   no `#[allow]` to hide a design problem (`too_many_arguments` → a parameter object).
   Only where there is truly no other way, an item-scoped `#[expect(lint, reason = "…")]`
   is allowed: the reason says why no design avoids it, and the guard lists each one.
6. **Doc comments on every item.**
7. **No macros** (`macro_rules!`, proc-macro codegen): data tables and methods instead. One exception (MD-90):
   the crate `piperine-abi-macros` defines the device-authoring attributes; they are used only in its own
   tests and in the Book's listings, never in generated code, the solvers or the fixtures.
8. **No language special cases:** builtins follow the same rules as user items and are
   declared in the MSL prelude (`std/`); no hidden peephole for one spelling.
9. **No `unwrap`/`expect` on user-input paths.**

## Tests

- No hand-kept list. Enumerate with `ls crates/*/tests/*.rs tests/` or the `Running` lines of
  `cargo test`; every target opens with a `//!` scope header.
- A target lives in the crate it exercises. Root `tests/` holds only the integrated tests:
  `tests/book/` (the target `book`, one module per Book chapter, + `inventory.tsv`), `tests/integrated/`,
  `tests/scenarios.rs`, `tests/buck_scenarios.rs`, fixtures in `tests/e2e/`.
- `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs` guards the suite: no switched-off code, no
  `#[ignore]`, no target without `//!`, no file-scope lint suppression, no dead identifiers.
- `crates/piperine-repository-guards` holds the other guards (`boundaries`, `documentation`, `naming`, `ownership`,
  `proof_ledger`, `structure`, `worklists`), each a ratchet over `allowances/`; the suite before and after is
  `.specs/features/code-clarity/suite-report.md`.
- Never weaken an assertion to make a test pass. Re-pins are exact.
- Frozen corpora: `tests/fixtures*`, the twin goldens. Book/golden numbers may move after a
  solver change only while they stay within ngspice/analytic tolerance.

## Documentation and tracking

- `docs/spec/` — the MSL specification (Parts I–VIII, appendices A–H; `index.md` is the map).
- `docs/abi/` — the device ABI specification, the one document of record of the device contract (cited
  `ABI §n.m`; chapters 1–13 and Annexes A–F; `index.md` is the map).
- `docs/book/` — the Book (`content.html`, built by `build.py`). Every listing is held by a test
  in `tests/book/` and a row in `tests/book/inventory.tsv` (runs / holds / refused + owner).
- `GAPS.md` — what is refused or wrong today (L-numbers, each with an owner).
- `ROADMAP.md` — what is planned, in order.
- `.specs/STATE.md` (decision log, MD-numbers) + `.specs/features/<name>/` (spec, design, tasks,
  verification, proofs) — the spec-driven workflow: an author never verifies their own work.
- `docs/pom/` — the POM guide for tool authors.
- `CHANGELOG.md` — the release notes, one section per version, for users (user, 2027-01-02). **Every release has notes**:
  a change a user can see adds its line to the section of the coming version in the same branch, in plain words, under
  New, Changed, Fixed or Known limits, a breaking change first with what to write instead. The body of the GitHub release
  is that section: `release.yml` takes it from the file and refuses a version without one.

## Git

- Commits: conventional type (`feat|fix|docs|test|refactor|…`; `merge` is not a type), one task
  per commit, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Never `git stash`. Work in a worktree per lane; remove it when done (push the branch first).
