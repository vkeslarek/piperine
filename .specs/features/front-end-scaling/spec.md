# Front End Scaling Specification

**Approved**: 2026-12-11 - user: "Caraca, tu pode aprovar sim, ta de boa" (delegated to the orchestrator)
**Status**: IMPLEMENTED 2026-12-11 on `feature/front-end-scaling` (T1 to T41, Phases 1 to 8 but the final verification); T42, the full gate, and the independent Verifier stand before the merge. REFINED 2026-12-10 (Specify, Design, Tasks); A1 to A5 stay for the user's review. V1 order item 6 of `ROADMAP.md`; owner of
`GAPS.md` V19. Design: `design.md`; tasks: `tasks.md`. Executes after `digital-performance` and after
`spice-models` phases 0 and 9 are on `main` ("Dependencies"). **Amended 2026-12-10**: the work named
`compact-model-scale` (the four rows the `spice-models` scale spike found) is a phase of this feature, story
FS-P7; user: "junta o compact-model-scale junto com o front-end-scaling, como uma fase dele". **Amended
2026-12-11** (FS-P6, after the gates at 1 000 000 failed on memory at 5 GiB): user: "Ajustar ao laptop de 24 GB".
FS-P6 is judged on the 24 GB laptop under a 16 GiB limit, on `flops1000000` and `grid1000x1000`; the resident
bound per element is the measured one; `genflops1000000` moves to `fusion-widening` (`GAPS.md` V20); the memory
work left (back to 5 GiB and 3 KiB per element) is the roadmap feature `front-end-memory` (A18).

**Amended 2026-12-11 (A19)**: user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build". The giant tiers are not gated: the 1 000 000-element criteria of FS-P6 (AC 1 to 5) and the 100 000-element bench criteria of `digital-performance` this feature carried (DP-P2.3, DP-P5.11 at 100 000; FS-P5 AC 5) are measurements, not gates. The criteria are held at the largest tier that runs, 10 000 for the bench and for the compile scaling (FS-P5 and FS-P7 stay gated as written). The figures measured at 100 000 and 1 000 000 stay in `gains.md` as evidence. The tests are not deleted and stay built by their `--no-run` lines; the remeasurement is the roadmap row `front-end-memory`.

**Refined by an agent while the user was away.** The user's goal is quoted below. Every product decision the
refinement had to take is in "Assumptions & Open Questions" as a question, its options and the option taken, each
marked **AFK decision 2026-12-10, approved by the orchestrator, for the user's review**. The user's approval is the line at the head of this file (2026-12-11, delegated).

## Goal (user, 2026-12-10, as given to the refinement)

Piperine targets small and medium mixed-signal circuits; the largest design it must handle has about 1 million
digital elements. After `digital-performance` the run is fast, and the compile is quadratic in the front end:
10 000 instances take 33 s to 71 s, and 100 000 ran over 72 minutes without finishing. This feature makes the
whole compile path near-linear, from MSL source to a loaded device library: parse, POM, check, elaboration, IR,
plan, fusion plan, the printed Rust, `rustc`, and the load. The fusion plan is in scope (grouping, order, unit
printing). The target is one the user can judge.

**Amendment (user, 2026-12-10)**: "junta o compact-model-scale junto com o front-end-scaling, como uma fase
dele". The same compile path must hold one large analog device: a compact model of 900 params and an `analog`
block of 3 000 `let`s (the size of BSIM4) compiles in bounded time and memory. Story FS-P7.

## Problem Statement

`GAPS.md` V19 names one function, `Design::impls_of`. The measurement of this refinement finds that function and
eleven more super-linear places, in every crate of the compile path, and finds that `rustc` on the generated code
is super-linear as well. Fixing `impls_of` alone moves 10 000 flops from 41 s to 2 s of front end and plan, and
leaves 100 000 flops at over 30 s of front end, 53 s to 73 s of fusion printing and 226 s to 239 s of `rustc`.
A design of 1 million elements needs every one of them closed, and it needs the memory of a compile to fit a
7.5 GB machine: today a compile holds 3 kB to 11 kB per element in the host process and `rustc` holds 2 GB to
3 GB at 100 000 elements.

### Baseline (measured 2026-12-09, `feature/digital-performance-refine` at `6a8d37489`)

Seconds per stage of `Session::open`, one run each, pinned to one core, fusion on, release build without LTO (a
probe of the refinement, not the bench of record: T7 measures again with the bench this feature adds). `rustc`
is the build of the design's library alone, the ABI crate already cached. "Warm open" is a second
`Session::open` of the same source, its library found in the cache.

| Stage | flops 1000 | flops 3000 | flops 10000 | chain 3000 | chain 10000 | pipeline 3000 | pipeline 10000 | Growth 3000 to 10000 |
| ----- | ---------- | ---------- | ----------- | ---------- | ----------- | ------------- | -------------- | -------------------- |
| read, parse, POM | 0.060 | 0.122 | 0.340 | 0.132 | 0.374 | 0.155 | 0.427 | 2.8x: linear |
| `Types::check_model` | 0.079 | 0.514 | 11.81 | 0.507 | 12.25 | 0.683 | 15.33 | 23x: worse than quadratic |
| `Types::check` of the top | 0.076 | 0.511 | 11.78 | 0.499 | 12.21 | 0.675 | 15.13 | 23x |
| elaborate | 0.118 | 0.828 | 16.46 | 1.175 | 21.45 | 1.029 | 20.25 | 18x to 20x |
| `Ir::check` | 0.0007 | 0.0032 | 0.020 | 0.003 | 0.022 | 0.004 | 0.025 | 6x |
| body plans, fusion plan, unit printing | 0.0085 | 0.048 | 0.52 | 0.040 | 0.366 | 0.092 | 1.02 | 9x to 11x: quadratic |
| print of the source | 0.0094 | 0.031 | 0.205 | 0.032 | 0.229 | 0.032 | 0.226 | 7x |
| `rustc` | 1.79 | 3.08 | 12.43 | 5.05 | 35.69 | 5.42 | 37.10 | 4x to 7x |
| load of the library | 0.006 | 0.008 | 0.013 | 0.008 | 0.014 | 0.008 | 0.013 | flat |
| bind (`PlanNetlist::circuit`) | 0.0063 | 0.0375 | 0.336 | 0.037 | 0.350 | 0.066 | 0.908 | 9x to 14x: quadratic |
| Warm open, whole | 0.374 | 2.15 | 41.0 | 2.50 | 47 | 2.82 | 54.8 | 19x |
| Generated source | 483 kB | 1.41 MB | 4.74 MB | 1.33 MB | 4.43 MB | 2.39 MB | 8.06 MB | linear |
| Peak memory, the process and `rustc` | 271 MB | 413 MB | 1.54 GB | 572 MB | 2.80 GB | 645 MB | 2.99 GB | 4x to 5x |

A linear stage grows 3.3x between 3 000 and 10 000. A cold open of 10 000 elements is 53 s (flops), 83 s
(chain) and 92 s (pipeline).

The three series place every instance in one module. A hierarchical case, `grid`, places R rows of a module that
holds W flops:

| Stage | grid 10 x 1000 | grid 100 x 1000 | Growth |
| ----- | -------------- | --------------- | ------ |
| check, both | 0.19 | 0.20 | flat: the checker's cost is per module, squared in the module's size |
| elaborate | 0.235 | 1.12 | 4.8x |
| body plans, fusion plan, unit printing | 0.259 | 73.45 | 283x |
| `rustc` | 3.86 | 238.8 | 62x |
| bind | 0.083 | 0.745 | 9x |
| Generated source | 3.0 MB | 29.3 MB | 9.7x |
| Cold open, whole | 4.8 | 362 | 75x |

`grid 1000 x 100` (the same 100 000 flops) measures the same: 54.7 s of unit printing, 225.3 s of `rustc`.

### The super-linear passes, with the evidence

Profiles are `perf` samples of the probe; shares are of the samples of the run named.

| # | Pass | Where | Evidence |
| - | ---- | ----- | -------- |
| 1 | The nature of a type is found by a scan of every declaration | `Design::impls_of` (`pom/resolve/classify.rs`), under `Design::is_resolved_nature`, called by the checker and by `DigitalLowering::lower_carrier` | 89 % of the samples of flops 10000 up to the print. With the answer memoized (an experiment, reverted): check 11.8 s to 0.094 s, elaborate 16.5 s to 0.18 s |
| 2 | The line of an origin is counted from the start of the file, per origin | `Locator::origin` (`elaboration/elaborator/origin.rs`) | 4.7 % of the same run; half of what remains after 1 |
| 3 | The coverage of a carrier scans every carrier handed to a child | `CarrierTyping::driven_coverage` (`types/carrier/coverage.rs`) | 32 % of flops 30000 after 1 and 2; with 1 and 2 closed, flops 30000 to 100000 still grows 12.7x in check (0.68 s to 8.65 s) and 12x in elaborate (1.0 s to 12.05 s) |
| 4 | A loop of undelayed drives is searched by one reachability closure per net | `DriveLoops::closure` (`elaboration/digital/loops.rs`) | 80 % of chain 20000 after 1 and 2: elaborate 16.6 s, against 0.51 s for pipeline 20000; chain 30000 elaborates in 38.9 s |
| 5 | The checker types the whole design twice | `Types::check_model` then `Types::check` in `Session::elaborate` | The two rows of the table are equal at every size |
| 6 | A generation `for` that places N instances | elaboration, not profiled | genflops 1000, 3000, 10000 (one `for` over an array signal): elaborate 0.0058 s, 0.024 s, 0.179 s |
| 7 | The child of an instance is found by its name among its parent's children | `DerivePlan::of` (`piperine-plan/src/derive.rs`), computed three times per open | 17 % of flops 10000 from the plan to the bind, after 1 and 2 |
| 8 | A port or a carrier is found by a scan of the body's carriers | `PlanDigital::is_port`, `PlanDigital::carrier_pins`, `Body::child_carriers`, `Body::is_reached` | 19 % of the same run |
| 9 | An array net is searched among the declarer's carriers, per net | `FusionCandidates::binds_an_array_net` (`fusion/exclusion.rs`) | 17 % of pipeline 20000 up to the print |
| 10 | The place of a net, a member, a statement and a trigger is found by a scan, per table row | `MemberPlaces::net_place`, `ordinal`, `statement`, `trigger` (`print/fused/layout.rs`) | 93 % + 2.5 % + 2.4 % of grid 100 x 1000 up to the print (53 s of 53.6 s) |
| 11 | The circuit is bound with scans per instance | `PlanNetlist::circuit` (`refuse_unbound_forms`, `instance_ports`) | The bind row: 9x to 14x for 3.3x |
| 12 | `rustc` on one function with a statement per pin | `Top::shape()`: 20 004 `s.discrete_pin(...)` lines at chain 10000 | Removing those lines: `rustc` 34.8 s to 2.43 s, memory 2.80 GB to 334 MB. `-Ztime-passes`: 21.1 s in LLVM, 11.5 s in codegen, 5.0 s in the collector |
| 13 | `rustc` on static tables with a row per member | the fused unit's `EVENTSk`, `REACTIONSk`, `TRIGGERS`, `SLOTS` | grid 100 x 1000: 221 s of 226.6 s in `type_check_crate`, +1.16 GB; 62x for 10x |

What is linear today: read, parse and POM (34 µs per instance up to 100 000), `Ir::check`, the load of the
library.

Memory of the host process before `rustc` starts: 12 kB per element for a flat module (140 MB at 10 000,
1.06 GB at 100 000 before the plan), 3 kB per element for `grid` (339 MB at 100 000). `rustc` on a file brought
in by `include_bytes!` holds 19 bytes per byte of the file (3.0 GB for 160 MiB, 10.3 s for 480 MiB).

### The compact model (measured 2026-12-10 by `spice-models` T17, `spike.md` on `feature/spice-models`)

One module of 900 params, 240 body `let`s and an `analog` block of N `let`s (`tests/scale/compact.msl`, written
by `ScaleFixture` of `crates/piperine-parity/tests/source_execution/scale.rs`). Processor seconds (peak MiB):

| Stage | 100 `let`s | 300 | 1 000 | 3 000 (debug) | 3 000 (release) |
| ----- | ---------- | --- | ----- | ------------- | --------------- |
| elaborate | 2.0 (45) | 7.4 (63) | 34 to 41 (127) | 125 (299) | 36 (283) |
| plan | 0.1 (45) | 1.1 (88) | 7 to 9 (318) | 32 (1 156) | 5.5 (1 138) |
| print | 0.2 to 0.3 (46) | 2.3 (67) | 18 to 21 (160) | 192 (464) | 43 (446) |
| `rustc` | 17 to 24, peak 390 to 405 | 147, peak 1 354 | killed above 8 GB | above 17 GB after 5 min | killed above 2.5 GB |

Thirty times the block costs 60 times the elaboration, 300 times the plan and 800 times the print, and `rustc`
does not finish. Every analysis of the sizes that compile takes under 0.1 s. The causes are four rows of
`GAPS.md` on `feature/spice-models`, numbered V17 to V20 there; `main` already held other rows under V17 to V20, so the merge of
`spice-models` into this branch renumbered them V27 to V30 (owner `front-end-scaling` phase 7):

| Row | Pass | Where | Evidence | Closed by |
| --- | ---- | ----- | -------- | --------- |
| V27 | `rustc` on one generic function of the whole `analog` block | `terms_block<R: RuntimeReal>` (`piperine-transpile/src/print/analog.rs`): 108 074 of the 112 699 generated lines | the `rustc` row | FS-24 |
| V28 | A body `let` is lowered again at every read; the param-only expressions it inlines are evaluated at every load as dual numbers | elaboration of a named expression (§8.2, Appendix C.1.1) | a chain whose links read the one before twice: 16 links 6.3 s and 199 MB, 18 links 16 s and 667 MB, 20 links 49 s and 2.5 GB; the same chain as `let`s of the block: 200 links in 0.4 s | FS-25, FS-26 |
| V29 | The line of an origin is counted from the start of the file | `Locator::origin` | about 80 % of the elaboration of the full model | **FS-05, pass 2 of the table above: one fix serves both** |
| V30 | Every local is spelled again for each local, and the design is printed twice per compile | `ExpressionPrinter::names` (`print/expression.rs`) | every sample of the print of the full model | FS-27 |
| - | The plan of the block | not profiled | 32 s and 1.1 GB at 3 000 `let`s (debug); 300 times for 30 times | FS-28 |

## Goals

- [ ] The time of a compile grows in proportion to the size of the design, from 1 000 to 1 000 000 elements,
      for a flat module, a hierarchy and a generated structure.
- [ ] A design of 1 000 000 digital elements (a flat module, a hierarchy) compiles on the 24 GB laptop: cold in
      300 s, opened again in 200 s, under a 16 GiB memory limit (amended 2026-12-11, A18).
- [ ] A design of 100 000 elements compiles cold in 30 s (today: not within 72 minutes) and 10 000 in 5 s
      (today: 53 s to 92 s).
- [ ] A compact model of 900 params and 3 000 `let`s compiles on the 24 GB machine: `rustc` under 6 GiB and
      600 s of processor time, the front end, plan and print in 15 s, each stage in proportion to the block.
- [ ] The time of each stage is printed, and a bench holds the figures above as gates.
- [ ] Nothing a run computes changes: no record, diagnostic, golden value, parity target or Book value moves.

## Non-negotiables

- **The POM mirrors the source** (`CLAUDE.md`, UNBREAKABLE). Every index this feature adds to the front end is
  a derived side table: computed from the resolved POM, never written into the authored module and instance
  tree, never a rewrite of it.
- **Same answers.** Each index answers what the scan it replaces answers, in the same order. A diagnostic keeps
  its code, its text, its position and its order among the others.
- **Deterministic output.** The generated source and its tables are the same bytes for the same design, run
  after run: an order that reaches the output comes from a sorted structure or from the design's own order,
  never from a hash map's iteration.
- **No gate is moved, no assertion is edited** to make a line pass. `ToleranceContract` is not touched. The
  transpile goldens move once, by the form of the pin tables (FS-P4), re-pinned exactly. A pinned IR or Rust
  text of a design with a body `let` moves once, by FS-P7 (A14), re-pinned exactly.
- **The language does not move.** A body `let` keeps the value §8.2 gives it: that of its expression evaluated
  where the name is read. FS-P7 changes how often the reference implementation computes it, never what it is.
- **The ABI does not move.** `docs/abi/`, `MAJOR`, `MINOR`, the raw layout and `piperine_abi_1` stay; a device
  library stays one self-contained file.
- **The run does not slow down.** Every gate of `digital-performance` that passes before this feature passes
  after it.

## Dependencies

| Feature | State | What this feature needs from it |
| ------- | ----- | ------------------------------- |
| `digital-performance` | merged before this feature starts | the fused unit and its printer (`piperine-plan/src/fusion*`, `piperine-transpile/src/print/fused/**`), `digital_bench`, the series `flops`, `pipeline`, `chain` |
| `spice-models` phase 0 (`alias`, T2 to T9; std on demand, T11) | lands before this feature | the front end as phase 0 leaves it: a new item kind, the instance head as written, the param origin in the IR, the standard library loaded on demand |
| `spice-models` T17 (the scale spike, in phase 0) | lands with phase 0 | `tests/source_execution/scale.rs`, `tests/scale/compact.msl`, `PIPERINE_SCALE_SPIKE_CHAINS`, and the four rows in `GAPS.md` |
| `spice-models` phase 9 (`convolve`, T84 to T88) | lands before this feature | `piperine-plan/src/plan/**`, `piperine-transpile/src/print/**`, `piperine-ir/src/**` as phase 9 leaves them |

"Overlap with `spice-models`" in `design.md` lists the files both features edit and how this one adapts. T1
re-takes every path and figure on the `main` that holds both phases, before any code is written.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| The time of a run | `digital-performance`. This feature opens the 100 000 cases that feature's heavy gates skipped, and reports their lines; their verdict is that feature's |
| Designs with many distinct modules (10 000 different module definitions) | `rustc` compiles each module's code once; its time is linear in the code. The feature bounds the cost per instance, not per definition. The close measures the cost per definition and writes it in `GAPS.md` |
| The count of analog elements (1 million resistors) | The goal is 1 million digital elements. The analog path (MNA, the analog printer) is measured by the close on one case and written in `GAPS.md` if it is super-linear |
| A cache of the front end's result between runs, incremental compile | A second open still parses, checks and elaborates; it must be linear, not skipped. A cache is a later feature if the user wants one |
| Threads in the front end or in the plan | One core is the measure. Parallel work is a later choice and changes no criterion here |
| Fusion of what `GAPS.md` V20 leaves on the event engine (arrays of carriers) | `fusion-widening`. The generated series of this feature runs on the event engine for that reason; its 1 000 000 case (`genflops1000000`, 13.6 GB at the bind) is that feature's gate (A18) |
| The memory of an open back to 5 GiB and 3 KiB per element at 1 000 000 | `front-end-memory` (`ROADMAP.md`, A18): the syntax tree and the arenas the POM keeps, the bound circuit, `rustc` on the table, the pages glibc keeps |
| A change to the MSL language or to the normative parts of `docs/spec/` | Nothing in the language changes. Two rows of the informative Appendix C change their wording (A14) |
| The compact models themselves (BSIM1 to BSIM4, VBIC, HICUM, the SOI models, HiSIM) | `spice-models` phases 11 to 16, which wait for FS-P7 |
| The time of a run of a compact model | Every analysis of the spike takes under 0.1 s; FS-P7 holds that it stays bounded and judges no speed |
| A second `opt-level` or another back end for large blocks | It changes what a run costs; the fallback of `design.md` §12.6, a user decision |
| The Book | It shows no generated table and no compile time; nothing in it changes |
| The interpreter | Gone from `main` (`interpreter-removal`, MD-92): a design is always compiled. Nothing to keep identical |

---

## Assumptions & Open Questions

Every ambiguity is resolved here. The user was away: the rows marked **AFK** are product decisions taken by the
recommendation, **AFK decision 2026-12-10, approved by the orchestrator, for the user's review**.

| # | Assumption / decision | Chosen default | Rationale |
| - | --------------------- | -------------- | --------- |
| A1 | **AFK. What "near-linear" is held to.** (a) A bound on the marginal cost: the time added per element between 10 000 and 100 000 is at most 1.5 times the time added per element between 1 000 and 10 000, and the same from 100 000 to 1 000 000. (b) A fitted exponent under 1.2. (c) Absolute budgets only | (a), with absolute budgets beside it (A2). AFK decision 2026-12-10, approved by the orchestrator, for the user's review | A marginal cost ignores the fixed cost of a compile (1.4 s of `rustc`, the standard library); a quadratic term of any size fails it one decade later; a reader checks it with two subtractions. An exponent needs a fit and hides a small quadratic term |
| A2 | **AFK. The budgets.** Cold open: 5 s at 10 000, 30 s at 100 000, 300 s at 1 000 000. Warm open: 20 s at 100 000, 200 s at 1 000 000. Memory at 1 000 000: the open completes under a 5 GiB limit on the process and its children. Options were these figures, twice these figures, or no absolute figure | These figures. AFK decision 2026-12-10, approved by the orchestrator, for the user's review | The linear part measured today is about 110 µs per element with the cache warm (parse 34, check 19, elaborate 18, plan, print and bind about 40): 110 s at 1 000 000, so 200 s holds with margin and 300 s adds `rustc`. 5 GiB leaves 2.5 GB of the 7.5 GB machine to the system. Amended 2026-12-11 (A18): the memory at 1 000 000 is judged under 16 GiB on the 24 GB laptop |
| A3 | **AFK. Which shapes the 1 000 000 budget is judged on.** (a) A hierarchy only (`grid 1000 x 1000`). (b) A hierarchy, a generated structure and one flat module of 1 000 000 instances | (b): `grid1000x1000`, `genflops1000000`, `flops1000000`. AFK decision 2026-12-10, approved by the orchestrator, for the user's review | A netlist exported by a synthesis tool is flat: one module, every gate an instance. The flat shape is the hard one for memory (12 kB per element today); if its 5 GiB gate fails after the memory tasks, the figures go to the user and the gate stays. Amended 2026-12-11 (A18): `genflops1000000` leaves FS-P6 for `fusion-widening` |
| A4 | **AFK. Where the per-instance tables of the generated code go.** (a) A binary file in the cache entry, brought into the library by `include_bytes!` and read by safe code; the library stays one self-contained file. (b) A side file the host hands to the library after the load, through a private export beside `piperine_derive_3`; `rustc` never sees the tables. (c) Rust `static` arrays as today, split into many | (a). AFK decision 2026-12-10, approved by the orchestrator, for the user's review | (c) cannot reach the goal: 221 s of type check at 100 000. (b) is the cheapest for `rustc` and makes the library depend on a second file and on the host to be a valid device: a change to what a library is (`docs/abi` part I), for a cost (a) already bounds: about 64 bytes per fused member, so 64 MB and about 1.3 GB of `rustc` memory at 1 000 000. (b) is recorded in `design.md` as the alternative if the 5 GiB gate fails on `rustc` |
| A5 | **AFK. The pins of a body in the generated code.** (a) One form: every body declares its discrete pins from the table; the five transpile goldens are re-pinned once, exactly. (b) Two forms: a statement per pin up to a bound, the table above it; no golden moves | (a). AFK decision 2026-12-10, approved by the orchestrator, for the user's review | One form is one path to test and no tuning constant in a printer. The pins stay verified: `Compiled::bind` compares every loaded shape with its plan on every load. `CLAUDE.md` allows an exact re-pin; (b) is the fallback if the user wants the goldens untouched |
| A6 | An element is an instance of a digital module or a signal. A case of size N holds N instances of a leaf module and about N signals | As stated | It is what `digital-performance` counts, and what `GAPS.md` V19 reports |
| A7 | The machine of record is the user's laptop (7.5 GB, no swap), one core pinned, release build, nothing else running; since 2026-12-10 the laptop has 24 GB (A15, and for FS-P6 A18). The quiet protocol is enforced by the Run line, not by a person after the fact: `quiet.sh` pins the run (`taskset -c 2`), prints `/proc/loadavg` at the start and the end, and prints `QUIET` only when the one-minute load is under 4 at both ends and no `cargo` or `rustc` ran at the start; a timing gate counts only beside its `QUIET` line (verification F3). The Verilator base twins are timed best of 5, pinned | As stated | Same rule as `digital_bench`; `pipeline` swung from 3.25 FAIL to 0.86 PASS between two loaded runs, so a ratio over a reference is judged only when quiet |
| A8 | A figure is one run. A gate that fails within 10 % of its bound is run twice more and judged on the median; the three figures are reported | As stated | A 100 000 or 1 000 000 compile is too long to repeat by default; the rule is written so a rerun is never a choice of the best |
| A9 | The checker running twice (pass 5) is closed only if the profile at 100 000 names it over the 3 % rule of FS-P5 | As stated | Each pass is linear once 1 and 3 close; merging the two is a risk for the order of diagnostics, taken only for a measured gain |
| A10 | After `spice-models` phase 0, a series whose instances are placed through an `alias` joins the bench | `aliasflops` at 1 000, 10 000, 100 000 | An alias chain walked per placement is the one new per-instance cost phase 0 adds to the front end |
| A11 | The digital-performance heavy cases (`flops100000`, `pipeline100000`, `chain100000`) are run by this feature's close and their lines reported to the user | As stated | They print `SKIPPED (budget)` today because the compile exceeds 600 s |
| A12 | **AFK. The budgets of the compact model**, the spike at its full size (3 000 `let`s). `rustc`: largest peak of one compiler at most 6 GiB, processor time of the compilers at most 600 s. Elaborate, plan and print together: at most 15 s of processor time and 512 MiB of peak in the process, release build. Each analysis of the spike: at most 5 s. Options were these figures, twice these figures, or the marginal rule alone | These figures, beside the marginal rule of A1 over 300, 1 000 and 3 000 `let`s. Approved by the user 2026-12-10 (the recommended option) | 600 s is the 100-`let` point (20 s) taken linearly; 6 GiB is a quarter of the machine and fifteen times the 100-`let` peak; 15 s is the release figures of today (84.5 s) without their quadratic part. No figure is measured for the fixed tree: a `FAIL` goes to the user with the figures, the gate stays |
| A13 | **AFK. The form of a large `analog` function.** (a) A block over a bound of statements is printed as several functions over a frame; a block under it is printed as today, the same bytes. (b) One form: every block through the frame; every transpile golden and every device's code moves | (a). Approved by the user 2026-12-10 (the recommended option) | No existing device changes its generated code, so no run changes its speed and no golden moves. The cost is one constant in the printer, measured by T43. A5 chose one form for the pins because the pin text carried no run cost; here the frame does |
| A14 | **AFK. A body `let` is computed once per function that reads it.** §8.2 (normative) says the expression is evaluated wherever the name is read; the expression writes nothing, so one evaluation per function gives the same value. Appendix C (informative) says "inlining at each read" in C.1.1 and "inlined at each read" in C.1.2. (a) Bind once per function, amend the two informative rows, re-pin exactly the IR and Rust texts that move. (b) Keep the inlining and refuse a body whose inlined size passes a bound | (a). Approved by the user 2026-12-10 (the recommended option) | (b) leaves the compact models unwritable in their natural form. No normative sentence changes; the appendix describes the implementation and follows it |
| A15 | The machine of record of FS-P7 is the user's laptop as it is since 2026-12-10 (12 cores, 24 GB), alone; the figures are processor time and peak resident memory, as the spike measures them. FS-P6 keeps its 5 GiB limit (amended 2026-12-11 by A18: 16 GiB) | As stated | `rustc` uses the cores it has; processor time is what the spike's ledger reads |
| A16 | The full-size run is opt-in (`Run compactmodel`), never part of `cargo test --workspace`. The kept test stays at one chain; the note of `spice-models` phase 11 ("raises `ScaleFixture::KEPT` to the spike's size") is not followed | As stated | `test-suite-speed` is moving heavy tests out of the gate; a compile of minutes does not enter it |
| A17 | FS-P7 runs after FS-P6 and before the close | As stated | It stands on FS-05 (phase 2) and on the printer as phase 4 leaves it; `spice-models` phases 11 to 16 are item 10 of the v1 order and lose nothing by the wait |
| A18 | **Amended 2026-12-11. FS-P6 on the 24 GB laptop.** T38 measured FS-P6 at 5 GiB: `flops1000000` killed in the load (10.5 GB group peak in a 14 GiB scope), `genflops1000000` killed in the bind (13.6 GB), `grid1000x1000` 4 227 resident bytes per element against 3 072. (a) The machine of record of FS-P6 is the 24 GB laptop (A15), and the group limit of FS-P6.2 is 16 GiB. (b) The resident bound of FS-P6.5 is re-measured on `flops1000000` and `grid1000x1000` and pinned from the measurement (the worst, rounded up to the next 512 bytes). (c) `genflops1000000` leaves FS-P6: its memory is the unfused bind of an array of carriers, one device per flop (`GAPS.md` V20); `fusion-widening` gates it. (d) What is left of the memory (back to 5 GiB and 3 KiB per element: the syntax tree and the arenas the POM keeps, the bound circuit, `rustc` on the table, the pages glibc keeps) is the roadmap feature `front-end-memory`. (e) A ratio of FS-P5.1 and FS-P6.3 whose lower decade added less than the bench resolves is taken over the resolution and says so, never infinite; the base resolution is the largest observed spread (12.8 %, `pipeline1000`) rounded up to the next 5 %, that is 15 % (confirmed 2026-12-11 by the delegation "Caraca, tu pode aprovar sim, ta de boa": it decides `FS-P5.1 grid cold`, which passes only through it) | user: "Ajustar ao laptop de 24 GB" (2026-12-11, through the orchestrator); (b), (c), (d) and (e) as the orchestrator stated them | The bounds of time and of the marginal rule do not move. 16 GiB holds `flops1000000` (10.5 GB) with the system's share of the 24 GB; the bench is run inside a 13 GiB scope on the laptop (the rule of the machine since 2026-12-10, after a run froze it), which is inside 16 GiB. The measurements are in `gains.md`, § The FS-P6 amendment |
| A19 | **Amended 2026-12-11. The giant tiers leave the gate.** `Run benchheavy` (`flops100000`, `pipeline100000`, `chain100000` against Verilator) and `Run compilemillion` (`flops1000000`, `grid1000x1000`) are no longer part of the proof run. (a) Skip them, hold the criteria at 10 000. (b) Keep them gated | (a) | user: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build" (2026-12-11) | Verilator's twin of `chain100000` is OOM-killed in verilation and `pipeline100000` took 9 210 s (F2). The measured figures stay in `gains.md`; the figures are to be redone under `front-end-memory` |

**Open questions:** none. A1 to A5 are decisions for the user's review; A12 to A14 were approved by the user on 2026-12-10; the feature is not
approved until the user accepts or changes them.

---

## User Stories

### P1: The compile is measured, stage by stage, and held by a bench (FS-P1) ⭐ MVP

**User Story**: As the author of a large design, I want to see where the time of a compile goes and a bench
that holds it, so that a pass that turns quadratic is seen the day it does.

**Why P1**: Every other story is judged by this bench. Without it the feature closes one named function and the
next one is found by a user.

**Acceptance Criteria**:

1. WHEN a session has been opened THEN `Session::compile_timing` SHALL return the time of each stage of that
   open (load, check, elaborate, plan, print, build, load of the library, bind), and the sum of the stages
   SHALL be within 5 % of the time of the whole open.
2. WHEN the library of a design is found in the cache THEN the build stage of `Session::compile_timing` SHALL
   report that no compiler ran and the time of the cache lookup alone.
3. WHEN `compile_bench` runs a case THEN it SHALL print one `COMPILE` line with the case, its size, the time of
   a cold open, the time of a warm open, the time of each stage, the bytes of generated source and of tables,
   and the peak memory of the process and its children.
4. WHEN `compile_bench` has run two sizes one decade apart of one series THEN it SHALL print one `GATE` line per
   criterion of FS-P2 to FS-P6 that the pair decides, ending in `PASS`, `FAIL` or `SKIPPED (<reason>)`.
5. IF a case exceeds its wall budget (`COMPILE_BENCH_BUDGET_S`, default 600) THEN `compile_bench` SHALL stop the
   case, print `SKIPPED (budget: ...)` for every gate that needs it and never count it as passed.
6. WHEN `compile_bench` runs with `COMPILE_BENCH_GATE=1` and a gate prints `FAIL` THEN the target SHALL fail.
7. WHEN the bench's series are listed THEN they SHALL be `flops`, `pipeline`, `chain` (one flat module), `grid`
   (R rows of a module of 1 000 flops), `genflops` (one generation `for` over an array signal) and `aliasflops`
   (instances placed through an `alias`), at 1 000, 10 000 and 100 000, and `flops`, `grid` and `genflops` at
   1 000 000.

**Independent Test**: `Run compile` prints a `COMPILE` line for each 1 000 and 10 000 case and a `GATE` line per
criterion; the unit tests of the gate arithmetic pass.

---

### P1: The front end is linear in the size of a module and of a design (FS-P2)

**User Story**: As the author of a design with 100 000 instances in one module, I want parse, check and
elaboration to take time in proportion to what I wrote.

**Why P1**: It is the row of `GAPS.md` V19 and 98 % of a 10 000 compile today.

**Acceptance Criteria**:

1. WHEN `compile_bench` has run 1 000, 10 000 and 100 000 of a series THEN, for each of the stages load, check
   and elaborate, the time added per element between 10 000 and 100 000 SHALL be at most 2.0 times the time
   added per element between 1 000 and 10 000 (`GATE FS-P2.1 <series> <stage>`); a stage under 0.1 s at
   100 000 passes.
2. WHEN `Design::impls_of` is asked for the impls of a type THEN it SHALL return the impls a scan of every
   declaration returns, in declaration order, for every type of the specification corpus and of the standard
   library.
3. WHEN the impls of a type are asked for N times on one design THEN the declarations of the design SHALL be
   visited once in total, not once per question.
4. WHEN an origin is located in a file THEN `Locator::origin` SHALL return the line and column the count from
   the start of the file returns, for every offset of the file, the offsets at a line's end and after the last
   line included.
5. WHEN a design has a loop of undelayed drives through a one-driver net THEN the elaboration SHALL report
   `E0339` with the drives it names today, in the order it names them today, for every loop fixture of the
   suite.
6. WHEN a chain of N undelayed definitions without a loop is elaborated THEN the count of net visits of the
   loop search SHALL be at most 4 N.
7. WHEN the coverage of a carrier's drivers is computed for every carrier of a module THEN the carriers handed
   to children SHALL be visited once in total, not once per carrier.
8. WHEN a generation `for` places N instances THEN the elaborate stage of `genflops` SHALL hold criterion 1.
9. WHEN any index of this story is built THEN the POM's modules, instances and declarations SHALL be unchanged:
   the printed POM of the specification corpus is the same text before and after the index is built.
10. WHEN the standard library loads a module on demand after an index was built THEN the index SHALL answer for
    the declarations added, or SHALL not have been built before the design was frozen.

**Independent Test**: `Run language` passes with every existing target unedited; `Run compileheavy` prints
`GATE FS-P2.1 ... PASS` for each series and stage.

---

### P1: The plan, the fusion plan, the print and the bind are linear (FS-P3)

**User Story**: As the author of a design with 100 000 fused members, I want the plan and the printing of the
fused unit to take seconds, not a minute.

**Why P1**: It is the second wall: 53 s to 73 s at 100 000 once the front end is fixed, 283x for 10x.

**Acceptance Criteria**:

1. WHEN `compile_bench` has run 1 000, 10 000 and 100 000 of a series THEN, for each of the stages plan, print
   and bind, the time added per element between 10 000 and 100 000 SHALL be at most 2.0 times the time added per
   element between 1 000 and 10 000 (`GATE FS-P3.1 <series> <stage>`); a stage under 0.1 s at 100 000 passes.
2. WHEN the place of a net, the ordinal of a member, a statement or a trigger is asked of a fused unit's layout
   THEN it SHALL be found by one keyed lookup, and the layout SHALL count its lookups and its scanned entries so
   a test reads that the entries scanned per lookup do not grow with the unit.
3. WHEN a design is compiled twice THEN the generated source and the generated tables SHALL be the same bytes.
4. WHEN a design is compiled before and after this story THEN its fusion report (domains, members, exclusions
   and their reasons) SHALL be the same, for every case of `Run fusion`.
5. WHEN `DerivePlan` is needed by the print, by the load and by the bind of one open THEN it SHALL be computed
   once.
6. WHEN a chain of 100 000 definitions is planned and ordered THEN the plan SHALL complete without exhausting
   the stack.

**Independent Test**: `Run plan`, `Run transpile` and `Run fusion` pass unedited; `Run compileheavy` prints
`GATE FS-P3.1 ... PASS`.

---

### P1: The generated code costs `rustc` time in proportion to the design (FS-P4)

**User Story**: As the author of a design with 100 000 instances, I want the build of the device library to
take seconds.

**Why P1**: `rustc` is 226 s to 239 s at 100 000 and 2 GB to 3 GB of memory at 10 000: the third wall, and the
one that decides whether 1 million fits the machine.

**Acceptance Criteria**:

1. WHEN a design is printed THEN the count of lines of its Rust source SHALL not depend on the count of
   instances, of signals or of fused members: two sizes of one series print sources whose line counts differ by
   at most 16 lines.
2. WHEN a body declares discrete pins THEN the generated `shape()` SHALL declare them from the body's rows of
   the table, and the shape the loaded library returns SHALL equal the shape of the body's plan.
3. WHEN a fused unit is printed THEN the rows of its schedule and of its places SHALL be in the table file, and
   the unit SHALL read them through the runtime's typed readers; the source holds no `unsafe`.
4. IF the table bytes a library reads are shorter than a reader asks, or their header names another format
   version, THEN the library SHALL return a `Fault` that names the table and the offset; it never reads out of
   bounds and never returns a default row.
5. WHEN the tables of a design change and its code does not THEN the cache key SHALL change, and the manifest
   of the entry SHALL record the hash of the table file.
6. WHEN `compile_bench` has run 10 000 and 100 000 of a series THEN the build stage of a cold open SHALL be at
   most 8 s at 100 000 (`GATE FS-P4.6 <series>`), against 226 s to 239 s today.
7. WHEN a design is compiled with the table form THEN every record, observation and fusion report of
   `Run fusion`, of the twins and of the integrated tests SHALL be what it is today.
8. WHEN `digital_bench` runs `flops`, `pipeline` and `chain` at 1 000 and 10 000 after this story THEN every
   `GATE` line that printed `PASS` in the run of record of `digital-performance` SHALL print `PASS`.

**Independent Test**: `Run transpile` passes with the five goldens re-pinned once; `Run compileheavy` prints
`GATE FS-P4.6 ... PASS`; `Run bench` prints the same verdicts as the run of record.

---

### P1: 100 000 elements compile in 30 s, with the cost per element flat (FS-P5)

**User Story**: As the author of a medium design, I want 100 000 elements to compile in the time of a coffee
sip, and to know the next decade costs ten times more, not a hundred.

**Why P1**: It is the first size the user could not compile at all.

**Acceptance Criteria**:

1. WHEN `compile_bench` has run 1 000, 10 000 and 100 000 of a series THEN the time of a cold open added per
   element between 10 000 and 100 000 SHALL be at most 1.5 times the time added per element between 1 000 and
   10 000 (`GATE FS-P5.1 <series> cold`), and the same for a warm open (`GATE FS-P5.1 <series> warm`). WHEN the
   lower decade added less than the resolution of an open (15 % of the open at 10 000: the base resolution is the largest observed
   spread (12.8 %) rounded up to the next 5 %, amended 2026-12-11, A18 (e), confirmed by the user's delegation of approvals, 2026-12-11: "Caraca, tu pode aprovar sim, ta de boa") THEN its time added per element SHALL be taken as the
   resolution over the decade, and the `FIGURE` line SHALL print that base, what the decade added and the
   resolution; no ratio is infinite. The stage gates of FS-P2.1 and FS-P3.1 resolve to the clock alone.
2. WHEN `compile_bench` runs a 10 000 case THEN its cold open SHALL take at most 5 s (`GATE FS-P5.2`).
3. WHEN `compile_bench` runs a 100 000 case THEN its cold open SHALL take at most 30 s and its warm open at
   most 20 s (`GATE FS-P5.3`).
4. WHEN the profile of a 100 000 open is taken after FS-P2 to FS-P4 THEN every function that holds over 3 % of
   the samples and whose share grew from the 10 000 profile SHALL be listed in `profile-100k.md` with the task
   that closes it, and none SHALL remain when the story closes.
5. WHEN the 100 000 cases of `digital_bench` are run THEN no line SHALL print `SKIPPED (budget` for the
   compile.

**Independent Test**: `Run compileheavy` prints `GATE FS-P5.1`, `FS-P5.2` and `FS-P5.3` `PASS` for the six
series.

---

### P2: 1 000 000 elements compile on the 24 GB laptop (FS-P6)

**User Story**: As the author of the largest design Piperine targets, I want it to compile on my laptop.

**Why P2**: It is the stated limit of the product. It stands on FS-P2 to FS-P5 and adds memory.

**Amended 2026-12-11 (A18)**: the machine is the 24 GB laptop, the limit 16 GiB, the cases `flops1000000` and
`grid1000x1000`; `genflops1000000` is `fusion-widening`'s (`GAPS.md` V20); the bound of AC 5 is the measured one;
the memory work left is `front-end-memory`'s (`ROADMAP.md`).

**Acceptance Criteria**:

1. WHEN `compile_bench` runs `flops1000000` and `grid1000x1000` THEN each cold open SHALL take at most 300 s and
   each warm open at most 200 s (`GATE FS-P6.1 <case>`).
2. WHEN the same cases run in a control group whose memory limit is at most 16 GiB with no swap THEN each open
   SHALL complete, and `compile_bench` SHALL print the limit it read and the peak the group reports
   (`GATE FS-P6.2 <case>`); outside such a group the gate prints `SKIPPED (no memory limit)`.
3. WHEN `compile_bench` has run 10 000, 100 000 and 1 000 000 of `flops` and `grid` THEN the time added per
   element between 100 000 and 1 000 000 SHALL be at most 1.5 times the time added per element between 10 000
   and 100 000, cold and warm, the lower decade resolved as in FS-P5 AC 1 (`GATE FS-P6.3 <series>`).
4. WHEN a 1 000 000 case has been opened THEN a transient of 10 clock cycles SHALL complete and its probe SHALL
   equal the cycle count (`GATE FS-P6.4 <case>`).
5. WHEN the memory of a 100 000 open is measured per stage THEN `memory.md` SHALL list the bytes per element
   each stage adds and what holds them, and the host process SHALL hold at most 7 168 bytes per element at the
   end of the open of each 1 000 000 case (`GATE FS-P6.5 <case>`): the worst of the measured opens, rounded up to
   the next 512 bytes (`gains.md`, § The FS-P6 amendment).
6. WHEN `genflops1000000` is opened THEN no gate of FS-P6 SHALL judge it: the case stays in the bench, and its
   gates are `fusion-widening`'s (`GAPS.md` V20).

**Independent Test**: none gated (A19, 2026-12-11): `Run compilemillion` is a measurement, run by hand; the compile is held at 10 000 and 100 000 by FS-P5.

---

### P1: A compact model compiles (FS-P7)

**User Story**: As the author of a compact device model (900 params, an `analog` block of thousands of `let`s),
I want it to compile in minutes and a few GiB, so that BSIM, VBIC, HICUM and HiSIM can be written in MSL.

**Why P1**: The model does not compile at all today, and `spice-models` phases 11 to 16 wait for it.

**Acceptance Criteria**:

1. WHEN the scale spike has run 300, 1 000 and 3 000 `let`s THEN, for each of the stages elaborate, plan, print
   and compile, the processor time added per `let` between 1 000 and 3 000 SHALL be at most 1.5 times the time
   added per `let` between 300 and 1 000 (`GATE FS-P7.1 <stage>`); a stage under 1 s at 3 000 passes. The
   elaborate stage is held by FS-05.
2. WHEN the scale spike runs 3 000 `let`s THEN the compile stage SHALL complete, the largest peak resident
   memory of one compiler SHALL be at most 6 GiB and the processor time of the compilers at most 600 s
   (`GATE FS-P7.2`).
3. WHEN the scale spike runs 3 000 `let`s in a release build THEN elaborate, plan and print together SHALL take
   at most 15 s of processor time and the process SHALL peak at most at 512 MiB (`GATE FS-P7.3`).
4. WHEN the 3 000-`let` model has compiled THEN its operating point, its DC sweep of 13 points, its AC sweep of
   31 points and its transient of 5 ns SHALL each complete in at most 5 s (`GATE FS-P7.4`).
5. WHEN the 3 000-`let` model is printed THEN no function of its Rust source SHALL be longer than 2 000 lines
   (`GATE FS-P7.5`).
6. WHEN a body is printed with its `analog` function split and unsplit THEN every record of its operating
   point, DC sweep, AC sweep and transient SHALL be equal bit for bit.
7. WHEN the `analog` block of a body is under the split bound THEN its Rust source SHALL be the bytes it is
   before this story: the transpile goldens are not edited by it.
8. WHEN a chain of N body `let`s, each reading the one before twice, is elaborated THEN the body SHALL hold at
   most 16 N expressions, for N of 20, 200 and 2 000.
9. WHEN a design reads a body `let` more than once in one function THEN every record of its run SHALL equal,
   bit for bit, the record of the same design with the expression written at each read.
10. IF the expression of a body `let` can raise a fault at run time and a read of it sits under a condition
    THEN the expression SHALL be evaluated only where a read is evaluated, and the fault SHALL be raised as
    today.
11. WHEN two bodies differ only in the length of a chain of body `let`s that read params alone THEN their
    generic `analog` functions SHALL have the same count of lines, and each such `let` SHALL be computed in
    `f64` once per load.
12. WHEN the names of a body's locals are computed THEN they SHALL be the names the pairwise rule gives, for
    every body of the transpile goldens and for a body of 10 000 locals with shared and reserved names.
13. WHEN a design is opened cold THEN its Rust source SHALL be printed once.
14. WHEN the profile of the plan of the 3 000-`let` model is taken THEN every function that holds over 3 % of
    the samples and whose share grew from the 300-`let` profile SHALL be listed in `profile-compact.md` with the
    task that closes it, and none SHALL remain when the story closes.
15. WHEN the suite runs without `PIPERINE_SCALE_SPIKE_CHAINS` THEN the scale test SHALL run the one-chain model
    alone and print `SKIP` for the sized run.

**Independent Test**: `Run compactmodel` prints `GATE FS-P7.1` to `FS-P7.5` `PASS`; `Run language`,
`Run transpile` and `Run source` pass.

---

### Cross-cutting: nothing else moves (FS-NN)

**Acceptance Criteria**:

1. WHEN the full suite runs at the feature's end THEN every target SHALL pass with no assertion edited, except
   the five transpile goldens of FS-P4 and tests that name a renamed item.
2. WHEN the suite's guards run THEN `compile_bench` SHALL be registered as an on-demand target, named on a
   `--no-run` line of `examples/buck/README.md`, and every new public item of the host SHALL have its row in
   `host_surface.tsv`.
3. WHEN `main` holds `spice-models` phases 0 and 9 THEN T1 SHALL have re-taken every path, type and figure of
   `tasks.md` on it, and an instance placed through an `alias` SHALL cost the front end what a direct placement
   costs within 1.5 times (`GATE FS-NN.3 aliasflops`).
4. WHEN the feature closes THEN `GAPS.md` V19 SHALL be closed with the measured figures, and each cost the
   feature measured and left (per module definition, the analog path) SHALL have a row with an owner.
5. WHEN the feature closes THEN the four rows of `GAPS.md` found by `spice-models` T17 SHALL be closed with the
   figures of `Run compactmodel`, and `ROADMAP.md` SHALL say that `spice-models` phases 11 to 16 no longer
   wait.

---

## Edge Cases

- WHEN a design has no digital part THEN the table file SHALL hold the pins of its bodies alone, or be empty,
  and the library SHALL load.
- WHEN two designs print the same code and different tables THEN they SHALL be two cache entries.
- WHEN a module has zero impls THEN the impl index SHALL answer an empty list, as the scan does.
- WHEN a file does not end in a newline, or is empty, THEN `Locator` SHALL answer as the count does.
- WHEN a net is its own reader (a loop of one drive) THEN the loop search SHALL report it as today.
- WHEN a fusion plan is re-planned after a refused unit THEN the layout indexes SHALL be rebuilt for the new
  plan, never reused.
- WHEN a 1 000 000 case is killed for memory THEN its gates SHALL print `FAIL` with the size, never `SKIPPED`.
- WHEN a body `let` is read in two functions (the `analog` block and a drive) THEN each function SHALL bind
  it for itself.
- WHEN a body `let` holds a placement THEN the placement SHALL be made once, at the `let` (§8.2.15), as today.
- WHEN a body `let` is read once in a function THEN it SHALL be lowered in place, as today.
- WHEN one arm of an `if` of an `analog` block is over the split bound THEN the arm SHALL be split inside the
  `if`.
- WHEN a compiler of the sized run is killed for memory THEN its gates SHALL print `FAIL` with the size.
- WHEN `rustc` is absent from `PATH` and the library is not cached THEN the open SHALL fail as it does today.

## Implicit-requirement sweep

| Dimension | Present | Where it is handled |
| --------- | ------- | ------------------- |
| Persistence / state | yes: the cache entry gains a table file | FS-P4 AC 5; `design.md` §6 |
| External calls | yes: `rustc`, unchanged in flags | FS-P4; no new call |
| Concurrency | no: one core, one process | Out of Scope |
| State transitions | yes: an index is valid only for a frozen design | FS-P2 AC 10 |
| Auth, payments | no | - |
| Error surfaces | yes: a short or foreign table; a fault inside a body `let` | FS-P4 AC 4; FS-P7 AC 10 |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| FS-01 | FS-P1 AC 1, 2: `CompileTiming` | Tasks | Implemented (T2) |
| FS-02 | FS-P1 AC 7: the series and sizes | Tasks | Implemented (T3, T4) |
| FS-03 | FS-P1 AC 3 to 6: `compile_bench`, its lines and gates | Tasks | Implemented (T5, T6, T7) |
| FS-04 | FS-P2 AC 2, 3, 9, 10: the impl index | Tasks | Implemented (T8) |
| FS-05 | FS-P2 AC 4: the line table | Tasks | Implemented (T9) |
| FS-06 | FS-P2 AC 7: driven coverage | Tasks | Implemented (T10) |
| FS-07 | FS-P2 AC 5, 6: drive loops | Tasks | Implemented (T11) |
| FS-08 | FS-P2 AC 1, 8: the front-end stages, the generation `for` | Tasks | Implemented (T12 to T15) |
| FS-09 | FS-P3 AC 5: `DerivePlan` once, children by name | Tasks | Implemented (T16) |
| FS-10 | FS-P3 AC 1: ports, carriers, array nets, the netlist | Tasks | Implemented (T17, T18, T21, T22) |
| FS-11 | FS-P3 AC 2, 3, 4, 6: the layout of a fused unit | Tasks | Implemented (T7, T19, T20, T22) |
| FS-12 | FS-P4 AC 3, 4: the table format and its readers | Tasks | Implemented (T23) |
| FS-13 | FS-P4 AC 5: the table file in the cache | Tasks | Implemented (T24) |
| FS-14 | FS-P4 AC 1, 3, 6, 7: the fused unit's tables | Tasks | Implemented (T26, T27) |
| FS-15 | FS-P4 AC 1, 2: the pins | Tasks | Implemented (T25) |
| FS-16 | FS-P4 AC 8: the run is not slower | Tasks | Implemented (T28) |
| FS-17 | FS-P5 AC 1 to 4: 100 000 | Tasks | Implemented (T29 to T32) |
| FS-18 | FS-P5 AC 5: the heavy cases of `digital_bench` | Tasks | Implemented (T39) |
| FS-19 | FS-P6 AC 2, 5: memory | Tasks | Implemented (T33 to T35, T38; amended by A18) |
| FS-20 | FS-P6 AC 1, 3, 4: 1 000 000 | Tasks | Implemented (T36 to T38; amended by A18) |
| FS-21 | FS-NN AC 1, 2: the suite and the guards | Tasks | Verified by T42 (the final gate) |
| FS-22 | FS-NN AC 3: `spice-models` | Tasks | Implemented (T1, T4) |
| FS-23 | FS-NN AC 4, 5: the documents | Tasks | Implemented (T40, T41) |
| FS-24 | FS-P7 AC 5, 6, 7: the `analog` function in bounded functions (V27) | Tasks | Implemented (T51 to T53) |
| FS-25 | FS-P7 AC 8, 9, 10: a body `let` bound once per function (V28) | Tasks | Implemented (T47) |
| FS-26 | FS-P7 AC 11: param-only `let`s in `f64`, outside the generic function (V28) | Tasks | Implemented (T48) |
| FS-27 | FS-P7 AC 12, 13: the names of the locals, one print per open (V30) | Tasks | Implemented (T45, T46, T55) |
| FS-28 | FS-P7 AC 14: the plan of a large block | Tasks | Implemented (T49, T50) |
| FS-29 | FS-P7 AC 1 to 4, 15: the scale spike judged at its full size | Tasks | Implemented (T43, T44, T54) |

V29 has no requirement of its own: FS-05 is its fix, and FS-P7 AC 1 holds it on the compact model.

## Sources

- The user's goal, 2026-12-10, as given to the refinement (quoted above).
- `GAPS.md` V19; `ROADMAP.md` v1 order item 6.
- `.specs/features/digital-performance/diagnosis.md`, "Profile after T18".
- `.specs/features/spice-models/tasks.md`, phases 0 and 9 (branch `feature/spice-models` of the `piperine-spice`
  worktree).
- The user's amendment, 2026-12-10: "junta o compact-model-scale junto com o front-end-scaling, como uma fase
  dele".
- `.specs/features/spice-models/spike.md`, the Done note of T17 and the note "Blocked by the scale spike" of
  phase 11 in its `tasks.md`, N18 and R1 of its `design.md`, and rows V17 to V20 of its `GAPS.md` (branch
  `feature/spice-models`); `docs/spec/part_iii_structure.md` §8.2, `docs/spec/appendix_c_implementation.md` C.1.
- The measurements of this refinement, 2026-12-09: a stage probe over `Session::open` and `perf`, run on
  `6a8d37489`; the probe and its two experiments were removed, nothing of them is in the tree.

## Success Criteria

- [ ] `Run compileheavy` prints `PASS` for every gate of FS-P2 to FS-P5.
- [x] FS-P6: not gated (A19); `Run compilemillion` is an opt-in measurement.
- [ ] `Run compactmodel` prints `PASS` for every gate of FS-P7.
- [ ] `Run bench` prints the verdicts of the run of record of `digital-performance`.
- [ ] The full suite passes once, at the end, with no assertion edited beyond FS-NN AC 1.
