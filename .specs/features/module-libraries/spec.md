# Module Libraries Specification

**Approved**: 2026-12-24 by the user, with every recommendation of Q1 to Q8, phase 2 included ("Ok, aceito as
recomendações do module-libraries, com a fase 2"). Q1 (a), Q2 (a) behind its speed gate, Q3 (a), Q4 (a), Q5 (a),
Q6 (a), Q7 (a), Q8 (a).
**Status**: SPECIFIED and DESIGNED 2026-12-24 (Fable) on `plan-module-libraries`, read against
`origin/all-join-round-4` at `2e9c801a9`. No code is written. Design: `design.md`, which also holds the first
cut of the tasks. Executes after `spec-closure` is on `main` ("Dependencies").

## Goal (user, 2026-12-24)

"a otimização de compilar uma vez cada module, independente do placement, com cache, é necessário né! Coloca
depois do spec closure? Refina com o Fable". Shortly before: "Estou pensando em shippar os models pré
compilados...".

A module is compiled once and reused by every design that places it, on one machine, whatever the design, the
instance, the model card or the hierarchy around it. Shipping the standard library's models already compiled
with a release is the step after it: this feature makes that step a small one and specifies it as a second
phase, apart, for the user to accept or not.

## Problem Statement

A design is one Rust crate and one `cdylib` today: `LibraryPrinter` prints every body that runs into one
`design.rs`, `Transpiler::cache_keys` hashes that whole text, and `Cache::build` keeps one entry per design.
A change of values or of instances of modules already there leaves that text as it was and is found
(checked on the baseline's design). A module that was not there, or a module of the user's that changed, is a
new text and a new key, so `rustc` builds every module again. With one `Bsim4` in the design that is two
minutes and 1 GB for a change that touched no line of the transistor.

### Baseline (measured 2026-12-24)

One run each, on the machine while 16 lanes were running (load 26 to 36 on 12 cores), so the figures are
processor seconds, not wall time. The binary is `all-join` at `7d89d69d7`, a `dev` build whose front end is
at `opt-level=2` (`Cargo.toml`, `profile.dev.package.piperine-language`). T1 takes them again, alone, with a
release binary, and that table is the one of record. **The release figure of the front end was not obtained**:
a release build of `piperine-cli` under the lane's limits (130 % of one core) did not finish inside the ten
minutes a command of the refinement may run, four times. Since the front end of the measured binary is
already optimized, the release figure is expected near the 8.9 s below; that is an expectation, not a
measurement.

The design is one `Bsim4`, two voltage sources and a top (`/var/tmp/b4time/bsim4.msl`):

| What | Processor time | Peak memory | Source |
| ---- | -------------- | ----------- | ------ |
| First run, nothing cached | 129.4 s | 1 006 MB | `/var/tmp/b4time/run.log` |
| `rustc` on that `design.rs` alone | 104.7 s | 1 008 MB | `exp_o2again.log` |
| The same with the fault text made lazy (`sc-lazy-faults`, an experiment) | 53.2 s | 756 MB | `exp_o2lazy.log` |
| Second run, the library cached | 11.6 s | | `run.log` |
| `piperine check` of the same file (front end only) | 8.9 s | 165 MB | this refinement |
| From source to the printed `design.rs` (front end, plan, print), the second design below | 10.8 s | 167 MB | this refinement |

The generated `design.rs` is 3 371 051 bytes, of which the module `bsim4` is 3 217 214 (95.4 %).

**The module's text does not depend on the placement.** The same `Bsim4` was printed from a second design: a
card as an `alias` (`rgatemod: 3`, another `toxe` and `l`), placed four times, two levels down, beside a
resistor, in a file of another name. The two texts of the module `bsim4` have the same 3 217 214 bytes and
differ in two lines, the position of the body in the design's table file (`library_tables_().pins(1)` against
`pins(3)`). The options of a SPICE model are ordinary params: they are among the 953 discrete pins of the
shape, read from the frame at run time. One build of a model serves every card.

What does differ between the two designs, outside the module: the header (the top's name and position), the
set and the order of the functions printed before the modules (those the whole design reaches, in arena
order), and the types (every type of the design, reached or not).

**The fixed cost of a library**, with `rustc` 1.98 at the flags of `Rustc::FLAGS`:

| Crate | Processor time | Peak | Library |
| ----- | -------------- | ---- | ------- |
| A `cdylib` with one empty export | 0.06 s | 71 MB | 4.46 MB (0.41 MB without debug information) |
| The runtime alone (`pub mod runtime;`, 525 kB of source, nothing used) | 1.82 s | 209 MB | 4.46 MB |
| A resistor and a voltage source (66 kB of source), as today | 4.90 s | 262 MB | 8.51 MB (0.86 MB without) |
| The same, the runtime linked as a library built once | 2.54 s | 175 MB | |
| `Bsim4` | 104.7 s | 1 008 MB | 14.87 MB (3.37 MB without; 0.66 MB compressed) |

The runtime as a library of its own costs 11.9 s once. Of a small library's 8.5 MB, 7.6 MB is the debug
information of Rust's standard library.

## Goals

- [ ] A change of a top that touches no line of a module does not compile that module again: with `Bsim4`
      cached, a changed top runs `rustc` zero times for it (today: 105 s).
- [ ] A module is compiled once on a machine for every design that places it with the same generic arguments
      and the same values of its key params.
- [ ] A first build is not slower: the processor time of a cold compile is within 10 % of today's for the
      design with `Bsim4`, and its wall time falls when a design has several modules to build.
- [ ] Nothing a run computes changes: every record, golden, parity target and Book value is the same bit.
- [ ] The run is not slower: the buck and the digital bench are within their gates of today.
- [ ] The compiles of one design run in parallel inside a stated memory bound, and two processes never build
      the same module at once.
- [ ] Phase 2, if accepted: a release ships the standard library's models compiled; a design made of them
      and of a top without behavior needs no compiler on the user's machine.

## Non-negotiables

- **The POM mirrors the source** (`CLAUDE.md`, UNBREAKABLE). What groups the code of a design into
  libraries is a side table over the `Ir` and the body plans, as the fusion plan is. Nothing is written into
  the POM or the `Ir`.
- **Same answers.** The Rust text of a module's functions is the text printed today, apart from what names
  the design (ML-P2 AC 6). No tolerance is touched, no assertion is weakened; a pinned generated text moves
  once, re-pinned exactly.
- **Correct before fast.** A library is found by the hash of everything it was built from. A dependence on
  the placement that this feature does not remove costs a build and never a wrong library.
- **Nothing in silence.** A module that is built again says why it was not found; a library that fails its
  hash or its shape is refused by name; a build that cannot start because of the memory bound waits and says
  so.
- **The ABI layout does not move.** `piperine_abi_1`, `Library`, `DeviceType` and `Shape` stay as they are.
  A compiled module is a device library like the one an `extern` module links; the solver cannot tell them
  apart.
- **The dependency arrows stay.** Generated code links `piperine-abi` and the embedded runtime, nothing
  else. No sub-solver learns that a design has more than one library.
- **One rule.** Which code is in which library is one rule with no list of modules and no size threshold
  (Q1).

## Dependencies

| Feature | State | What this feature needs from it |
| ------- | ----- | ------------------------------- |
| `spec-closure` | in closing | the front end, the IR and the printers as it leaves them; this feature starts on the `main` that holds it |
| `sc-lazy-faults` (a lane of `spec-closure`) | in flight | the printer of the fault text (`print/analog/**`); it halves the cost of one module and changes the same files. T0 re-takes every path after it lands |
| `front-end-scaling` | merged | `tables.bin`, `TableWriter`, `compile_bench`, `CompileTiming`, `quiet.sh` |
| `digital-performance` | merged | the fused unit and `digital_bench`, whose gates this feature must keep |
| `spice-models` | phases 0 to 9 merged, the rest queued | the models of `std::spice` are the modules this feature is measured on; it needs nothing from this feature and gains from it at every parity run |

## Out of Scope

| What | Why |
| ---- | --- |
| A cache of the front end's result (the parsed, checked and lowered module) | A cached library still needs the body's plan to bind and to check its shape, so a second open still parses, checks and elaborates: 8.9 s for the design with `Bsim4`. That time is measured here (ML-P1) and is not this feature's to remove (Q5) |
| Fusing more, or fusing across libraries | The fused unit stays what `digital-performance` made it. This feature decides only which library holds it |
| Another back end, another `opt-level`, link-time optimization across modules | Each changes what a run costs or computes |
| A change of the language or of the normative parts of `docs/spec/` | Nothing a program means changes |
| The cost of one module's build | `sc-lazy-faults` and `front-end-memory` own it. This feature pays it once per module, not once per design |
| Unloading a library | ABI §2.1: a library stays valid until the process ends |

---

## Assumptions & Open Questions

The questions are for the user. Each has the option the documents below assume, so the feature is complete
as written if every recommendation is taken.

| # | Question | Options | Recommendation and why |
| - | -------- | ------- | ---------------------- |
| Q1 | **Which code gets a library of its own.** | (a) Every device type the circuit binds: the body of each instance that runs as its own device, and each fused domain. No threshold. (b) (a) for a body whose printed text is over a bound, the rest joined in one library of the design. (c) One library per source file | **(a)**. It is the device boundary the solver already has, so it adds no rule. The fixed cost of a library is 1.9 s of the runtime's source and 0.06 s of everything else; ML-P7 removes the 1.9 s. (b) needs a constant and rebuilds every small module when one changes. (c) cannot work: what is built is a module with its arguments and key values, and a file holds an open set of them |
| Q2 | **The runtime built once.** The 525 kB of runtime source are compiled again inside every library today. | (a) Build it once as a Rust library beside the ABI's, if the run-time gates hold with it. (b) Keep it as source in every library | **(a)**, behind its gate. Measured: 4.90 s to 2.54 s for a small library. The risk is speed (a call across crates that was inlined), so the task measures the buck and the digital bench first; if a gate fails the runtime stays as source and the feature still stands, at 1.9 s more per first build of a module |
| Q3 | **Debug information in a library.** `Rustc::FLAGS` keeps line tables (`debuginfo=1`) so a backtrace names the generated source; 7.6 MB of every library is the standard library's own. | (a) No debug information by default; a setting (`PIPERINE_DEBUG_INFO=1`) keeps it. (b) Keep it | **(a)**. A small library falls from 8.5 MB to 0.9 MB, `Bsim4` from 14.9 MB to 3.4 MB, and the build of `Bsim4` from 104.7 s to 96.1 s. With one library per module the cache holds ten times more libraries; at 8.5 MB each a thousand of them pass the 8 GiB bound. A fault of a run already names the MSL position without it |
| Q4 | **A `str` value is a place in a table of the whole design**, so a module that writes a text literal as a value holds a number that depends on the design. `Bsim4` holds none. | (a) Leave it: such a module is found again only in a design that gives its texts the same places; the report names the cause; a test holds every module of `std::spice` free of it. (b) The texts of the standard library take fixed places at the head of every design's table. (c) A module reads the places of its texts from its frame, as a param | **(a)**. The modules that cost minutes are compact models and name no text; the modules that name texts are cheap to build. (b) and (c) are each a mechanism with corners (a default value that is a text, a host that sets a new text) for a cost not yet measured. T8 counts the modules affected; if the count is not zero in `std::spice`, (b) is taken before the feature closes |
| Q5 | **The front end on a cached design.** A second open of the design with `Bsim4` spends 8.9 s in parse, check and elaboration. After this feature that is nearly all a changed top costs. | (a) Measure it by stage here, and open it as a feature of its own if the user wants it lower. (b) Add a phase here that caches the lowered body by the hash of its source | **(a)**. A cache of lowered bodies is a second cache with its own key and its own staleness, and the 8.9 s may be one slow pass (2 ms per source line is far from the 70 µs per element the front end takes on digital designs). Profile first |
| Q6 | **Phase 2: ship the models compiled?** | (a) Yes, fetched on first use, each file checked against a hash the binary holds. (b) Yes, inside the package. (c) No | **(a)** if the user wants phase 2. About 60 models at 0.4 to 0.7 MB compressed is 25 to 40 MB per platform: too much for every wheel, small as a download of the one model a design uses. The trust is the one the pinned toolchain already has (`toolchain.rs`): a SHA-256 written in the binary |
| Q7 | **Phase 2: who can make a bundle.** | (a) A command `piperine bundle` any package can run, the standard library being one package. (b) A script of the release alone | **(a)**. A foundry kit or a user's model library is shipped compiled by the same rule; no special case for `std` |
| Q8 | **Where in the queue.** | (a) Right after `spec-closure`, before the rest of `spice-models`. (b) After `spice-models` | **(a)**. Every parity run of a compact model pays its build once per design today; `spice-models` phases 11 to 16 are the heaviest user of what this feature saves |

**Assumptions** (no decision needed):

| # | Assumption | Rationale |
| - | ---------- | --------- |
| A1 | The machine of record is the user's laptop (12 cores, 24 GB), alone, under `quiet.sh`; a figure is processor time unless it says wall | Same rule as `front-end-scaling` A7 and A15 |
| A2 | A gate that fails within 10 % of its bound is run twice more and judged on the median; the three figures are reported | `front-end-scaling` A8 |
| A3 | A **unit** is what one library holds: one body, or one fused domain. A **key param** is a param whose value selects the body (`structural.rs`: structural params, and params an initial value reads) | The words of the code today |
| A4 | The compile announce line (`compiling run ... with rustc`) keeps its text and is printed once when at least one unit is built | Four Book listings show it; the detail per unit goes to `Session::compile_timing` |
| A5 | The memory a build needs is estimated from the size of its source: 256 MiB plus 256 bytes per byte of source | The two measured points: 262 MB at 66 kB, 1 008 MB at 3.37 MB (247 MB plus 226 per byte), rounded up |
| A6 | Phase 2 is specified here and gets its own approval. No task of phase 1 depends on it | The user said "estou pensando" |

---

## User Stories

### P1: The cost is measured before and after (ML-P1) ⭐ MVP

**User Story**: As the user, I want the time of a compile with a compact model measured the same way before
and after, so that the gain is a number.

**Why P1**: Every gate below is a ratio to this baseline.

**Acceptance Criteria**:

1. WHEN `compile_bench` runs the series `models` THEN it SHALL print one `COMPILE` line for each of
   `bsim4top` (the design of the baseline), `bsim4card` (the second design of the baseline), `primitives10`
   (ten distinct modules of `std::spice`, one instance each) and `distinct100` (100 analog modules of the
   user, each defined once and placed once), with the cold open, the warm open, the number of compiler
   runs, the processor time of the compilers, the largest peak of one compiler and the peak of the group.
2. WHEN the series runs the case `bsim4top` THEN it SHALL also print the line `EDIT` for each of three edits
   of the top opened after it: a param value changed, an instance of a module already built added, an
   instance of a module not yet built added.
3. WHEN the baseline is taken THEN `baseline.md` SHALL hold the lines of AC 1 and 2, the per-stage times of
   `Session::compile_timing` for `bsim4top` warm, the run lines of the buck (`buck_closed_loop`,
   `buck_long`) and the `GATE` lines of `digital_bench`, all from the commit this feature starts on, under
   `quiet.sh`, with a release build.
4. WHEN a figure of this specification's baseline differs from T1's by more than 20 % THEN the difference
   SHALL be written in `baseline.md` with both figures, and the gates SHALL be judged on T1's.

**Independent Test**: `COMPILE_BENCH=models` prints the lines; the file exists with a `QUIET` line beside
each timing.

---

### P1: The text of a unit does not depend on the design around it (ML-P2)

**User Story**: As the author of a top, I want the code of a module I did not touch to be the same bytes
whatever I place beside it, so that it can be found again.

**Why P1**: A library is found by the hash of its text. Every byte of the design in that text is a module
built again for nothing.

**Acceptance Criteria**:

1. WHEN a body is printed as a unit THEN the text SHALL hold the types and the functions the body reaches,
   the body's module, the functions that derive the params of its children (ML-P4), the unit's table file
   and `piperine_abi_1`, and nothing of another body.
2. WHEN one module, with equal generic arguments and equal values of its key params, is reached from two
   designs THEN the source and the table file of its unit SHALL be the same bytes, whatever differs of: the
   top's name, the file and the position of the top, the other modules of the design and their order, the
   values of the module's other params, an `alias` it is placed through, the depth of the hierarchy, the
   number and the names of its instances.
3. WHEN the corpus test runs THEN it SHALL hold AC 2 for every module of `std::spice` that can be placed
   with its default params, each printed from two tops that differ in every way AC 2 lists, and SHALL name
   each module whose texts differ with the first line that differs.
4. WHEN a unit is printed twice from the same `Ir` THEN the two texts SHALL be the same bytes.
5. WHEN the items of a unit are ordered or named THEN the order and the names SHALL be a function of the
   unit's own closure: the order in which the body's own code first reaches each item, and a clash of two
   names resolved among the items of that unit alone.
6. WHEN the module of `Bsim4` is printed as a unit THEN the text of its module SHALL differ from the text
   `LibraryPrinter` prints for it today only in the lines that name the design's table file; a test SHALL
   hold the difference to those lines.
7. IF two items of one unit print with the same Rust name THEN the print SHALL fail with
   `TranspileError::Unsupported` naming both, as it does for a design today.
8. WHEN a unit's text holds a position of a table of the whole design (a `str` value, Q4) THEN the unit's
   row of the compile report SHALL say so by name.

**Independent Test**: the corpus test of AC 3 passes; the diff test of AC 6 passes.

---

### P1: One library per unit, found by its hash, bound into one circuit (ML-P3)

**User Story**: As the author of a design with a compact model, I want a changed top to build only what
changed, so that I wait seconds and not minutes.

**Why P1**: It is the feature.

**Acceptance Criteria**:

1. WHEN a design is compiled THEN each of its units SHALL be looked up in the cache by its own key, the
   compiler SHALL run once for each unit that is absent and SHALL NOT run for a unit that is present.
2. WHEN `bsim4top` has been compiled and its top is opened again with a param value changed, or with one
   more instance of a module already built THEN the compiler SHALL run zero times.
3. WHEN `bsim4top` has been compiled and its top is opened again with an instance of a module not yet built
   THEN the compiler SHALL run once, for that module's unit.
4. WHEN `bsim4card` is compiled after `bsim4top` THEN the unit of `Bsim4` SHALL be found, not built.
5. WHEN the key of a unit is made THEN it SHALL be the SHA-256 of the unit's source, its table file, the
   runtime source, the sources of `piperine-abi`, the output of `rustc -vV` and the flags.
6. WHEN a unit's library is opened THEN its bytes SHALL be hashed and compared with its manifest first; IF
   they differ THEN the entry SHALL be removed and built once more, and a second failure SHALL be
   `TranspileError::Load` naming the unit and the file.
7. WHEN a unit's library is bound THEN the default shape of each of its device types SHALL be compared with
   the plan's, entry by entry, and a difference SHALL be `TranspileError::ShapeMismatch` naming the unit.
8. WHEN a design has been compiled THEN `CompiledReport` SHALL hold one row per unit, in the order of the
   design's bodies and then of its domains: the unit's name, its key, whether it was found or built, the
   time of its build and the bytes of its library; `cache_hit` SHALL be true when no unit was built.
9. IF the compiler refuses the source of one unit THEN the error SHALL be `TranspileError::CompileFailed`
   naming that unit's source file, and every other unit built by the same compile SHALL stay in the cache.
10. WHEN a design places an `extern` module THEN its library SHALL be opened and checked as today (Part III
    §8.5.9, `E0372`, `E0373`).
11. WHEN `piperine check` runs THEN no unit SHALL be built or loaded.
12. WHEN several designs of one process share a unit THEN the unit's library SHALL be mapped once.

**Independent Test**: a test opens `bsim4top` with a stand-in compiler that counts its runs, then the three
edits and `bsim4card`, and asserts the counts of AC 2 to 4.

---

### P1: A fused domain, a derived param and a gradient keep working (ML-P4)

**User Story**: As the author of a mixed design, I want fusion, derived params and gradients to behave as
they do, so that separate libraries are invisible.

**Why P1**: These are the three places where the code of a design crosses the border of a module today.

**Acceptance Criteria**:

1. WHEN the fusion plan fuses a domain THEN the domain SHALL be one unit: the kernels of its member bodies,
   its schedule tables and its two device types in one library, as `digital-performance` printed them.
2. WHEN every instance of a body is a member of a fused domain THEN no unit SHALL be built for that body.
3. WHEN an instance is left out of fusion THEN it SHALL be bound to the unit of its body, and the fusion
   report SHALL print the same line for it as today.
4. WHEN a placement gives a child's param an expression over the placer's params THEN the function that
   computes it SHALL be in the unit of the placer's body, and a host `set` of the placer's param SHALL give
   the child the same bytes as today.
5. WHEN a body does not run and derives a param of a child THEN it SHALL have a unit that holds its derive
   functions and no device type.
6. WHEN a run asks for a gradient THEN only the units of the bodies whose reads the request names SHALL
   have another key than in a run with no gradient; in `bsim4top`, a gradient by a param of a voltage source
   SHALL NOT build `Bsim4`.
7. WHEN a run asks for no gradient THEN every unit SHALL be the bytes of ML-P2.

**Independent Test**: `digital_bench` prints the same fusion report; the derive and gradient tests of
`piperine-api` pass unchanged; a counting test holds AC 2 and AC 6.

---

### P1: The builds of a design run in parallel, in bounded memory, once (ML-P5)

**User Story**: As a user with twelve cores and 24 GB, I want the modules of a first build compiled at once
without the machine running out of memory, and two runs of mine not compiling the same model twice.

**Why P1**: Several compilers of 1 GB each is how this feature could freeze the machine; a test suite of
many processes that all need `Resistor` at once is how it could be slower than today.

**Acceptance Criteria**:

1. WHEN a design has several units to build THEN they SHALL be built at the same time, at most
   `PIPERINE_BUILD_JOBS` at once (default: the cores the process may use).
2. WHEN a build is about to start THEN the sum of the memory estimates (A5) of the builds running in the
   process plus its own SHALL be at most `PIPERINE_BUILD_MEMORY` (default: half of the machine's memory),
   unless no build is running, in which case it SHALL start.
3. WHEN units wait to be built THEN the one with the largest source SHALL start first.
4. WHEN two processes need the same absent unit THEN one SHALL build it and the other SHALL wait and load
   the built entry: across both, the compiler runs once for that unit.
5. IF the process that builds a unit ends before it places the entry THEN a process that waits SHALL build
   it.
6. IF a build fails THEN no further build of that compile SHALL start, the builds running SHALL finish and
   their entries SHALL be kept, and the error reported SHALL be that of the first failing unit in the order
   of ML-P3 AC 8.
7. WHEN the entries of the cache pass `PIPERINE_CACHE_LIMIT` THEN the least recently used units no process
   holds SHALL be removed until they fit; a unit a running process has loaded or is building SHALL NOT be
   removed. A design holds every unit it bound for as long as it lives.
8. WHEN a value of `PIPERINE_BUILD_JOBS` or `PIPERINE_BUILD_MEMORY` is not a positive number (with the
   suffixes `PIPERINE_CACHE_LIMIT` takes) THEN the compile SHALL fail with `TranspileError::Setting` naming
   it.

**Independent Test**: unit tests of the admission rule on given estimates; a test with two processes and a
slow stand-in compiler holds AC 4 and AC 5.

---

### P1: Same numbers, same speed (ML-P6)

**User Story**: As a user, I want my results and my run times unchanged.

**Why P1**: A compile optimization that moves a result or slows a run is a regression.

**Acceptance Criteria**:

1. WHEN the full suite runs THEN every assertion SHALL pass as written; the only edits allowed are exact
   re-pins of pinned generated Rust text and of pinned cache layouts.
2. WHEN the twins run against ngspice THEN every compared value SHALL be the same bits as on the baseline
   commit (a test compares the raw records of three twins, one with `Bsim4`, before and after).
3. WHEN `buck_closed_loop` and `buck_long` run THEN their run time SHALL be at most 1.03 times the
   baseline's.
4. WHEN `digital_bench` runs THEN every gate that passes on the baseline SHALL pass.
5. WHEN `bsim4top` is compiled cold THEN the processor time of the compilers SHALL be at most 1.10 times
   the baseline's, and the largest peak of one compiler at most the baseline's.
6. WHEN `primitives10` is compiled cold THEN the processor time of the compilers SHALL be at most 1.25
   times the baseline's and the wall time at most the baseline's.
7. WHEN `distinct100` is compiled cold THEN the processor time of the compilers SHALL be at most 1.5 times
   the baseline's and the wall time at most the baseline's; IF either fails THEN the figures go to the user
   with Q1 (b) as the remedy, and the gate stays.
8. WHEN the edit "a param value changed" of `bsim4top` is opened THEN its wall time SHALL be at most 1.10
   times the warm open of the baseline.
9. WHEN `cargo test -p piperine --test integrated` runs on an empty cache THEN its number of compiler runs
   and its wall time SHALL be reported beside the baseline's (a measurement, no gate).

**Independent Test**: `COMPILE_BENCH=models COMPILE_BENCH_GATE=1` prints `PASS` on every `GATE` line; the
record comparison of AC 2 passes.

---

### P2: The fixed cost and the size of a library (ML-P7)

**User Story**: As a user whose cache holds hundreds of modules, I want each library small and its build to
pay only for its own code.

**Why P2**: Phase 1 stands without it; with it a first build of ten small modules costs what it costs today
and the cache holds ten times more.

**Acceptance Criteria**:

1. WHEN a unit is built THEN the runtime SHALL be linked from a library built once per compiler, flags and
   runtime text, an entry of the cache like the ABI's, and the unit's build SHALL NOT compile the runtime's
   source (Q2).
2. IF the gates of ML-P6 AC 3 or AC 4 fail with AC 1 in place THEN AC 1 SHALL be withdrawn, the runtime
   SHALL stay as source in each unit, and the measurement SHALL be written in `gains.md`.
3. WHEN a unit is built with the default settings THEN its library SHALL hold no debug information; WHEN
   `PIPERINE_DEBUG_INFO=1` THEN it SHALL hold line tables, and the setting SHALL be part of the key (Q3).
4. WHEN the unit of a resistor is built THEN its library SHALL be at most 1 MiB; WHEN the unit of `Bsim4` is
   built THEN at most 4 MiB.
5. WHEN an entry is stored THEN it SHALL hold the unit's source, its table file, its library, its manifest
   and its warnings, and no copy of the runtime's source.

**Independent Test**: the sizes of AC 4 asserted on the two entries; the count of compiler runs for the
runtime is one across two units.

---

### P3: A release ships the standard library's models compiled (ML-P8, phase 2, approved 2026-12-24)

**User Story**: As a new user, I want to simulate a circuit of standard models without installing a
compiler or waiting two minutes for the first transistor.

**Why P3**: The user is thinking about it; phase 1 makes it a lookup in a second place.

**Acceptance Criteria**:

1. WHEN a unit is looked up THEN the order SHALL be: the local cache by the key of ML-P3 AC 5; the shipped
   units, by the hash of the unit's source, table file, runtime, ABI sources and flags, and the host's
   target; the compiler.
2. WHEN `piperine bundle` runs on a package THEN it SHALL build the unit of every module of the package
   that can be placed with its default params, and of each value of a key param whose type has at most 16
   values, and SHALL write the libraries and a manifest: per unit and target, the hash of AC 1, the SHA-256
   of the library, the compiler that built it, and the licence notices of the package's sources.
3. WHEN a shipped unit is fetched THEN its bytes SHALL be compared with the SHA-256 the binary holds for it
   before it is placed in the cache; IF they differ THEN the file SHALL be removed, a warning SHALL name it
   and both hashes, and the unit SHALL be built by the compiler.
4. WHEN a run is `--offline` THEN nothing SHALL be fetched.
5. WHEN every unit of a design is found in the cache or shipped THEN no compiler SHALL be looked for: the
   design runs on a machine without `rustc` and without the pinned toolchain.
6. IF a unit is neither cached nor shipped THEN the compiler SHALL build it as in phase 1, and on a machine
   without one the pinned toolchain SHALL be provisioned as today.
7. WHEN a bundle of `std::spice` is published THEN it SHALL hold `std/spice/NOTICE` verbatim, and
   `piperine info` of a design that uses a shipped unit SHALL name the notice.
8. WHEN the parity twins run on shipped units THEN every compared value SHALL be the same bits as on units
   built on the machine by the release's pinned compiler.
9. WHEN a release is made THEN a guard SHALL fail if the manifest lacks a unit AC 2 lists for a supported
   target: those of `Toolchain::PINNED` (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`,
   `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-gnu`).

**Independent Test**: a test serves a bundle from a local directory as the mirror, runs `bsim4top` with
`PIPERINE_RUSTC` pointing at a program that fails, and gets the baseline's result.

---

### Cross-cutting: nothing else moves (ML-NN)

1. WHEN the feature is merged THEN `docs/abi/` SHALL differ only in the sentences `design.md` §11 lists,
   and no struct, offset, constant or rule of validation SHALL differ.
2. WHEN the feature is merged THEN no normative part of `docs/spec/` SHALL differ; Appendix C.2.4 item 2
   SHALL say what the key of a library is.
3. WHEN the repository guards run THEN they SHALL pass with no new allowance.
4. WHEN a crate's dependencies are read THEN no arrow SHALL be new.

---

## Edge Cases

- A module the user edits is a new unit; the old one stays in the cache until the bound removes it.
- A line added above a module in its file moves the positions the module's code prints (`file:line:column`
  of each pin and each fault), so the module is a new unit. A module in a file of its own is not touched by
  an edit of the top. The standard library's files do not move between two designs.
- Two modules of the same name in two files: two units; the name is in the report, the key decides.
- The same module at two values of a key param, or at two sets of generic arguments: two units.
- A body made for one instance (`~at=path`, a host value read as a constant below it): a unit like any
  other; it is found again when its text is the same.
- A function or a closure given as a param selects the body by a number of the design
  (`callables.rs`). A unit whose text holds that number is found only where the number is the same; the
  report names it (ML-P2 AC 8 covers it with the texts).
- A design with no body that runs and no derived param: no unit, no library, no compiler; the circuit is
  bound from nothing, as an empty library is today.
- A top that has behavior of its own is a unit and is built again when it changes: its code changed.
- The compiler changes (`rustc -vV`): every key changes, every unit is built at its first use. Phase 2's
  shipped units do not depend on the user's compiler.
- The cache directory is not writable: `TranspileError::Cache` naming it, as today.
- One unit larger than `PIPERINE_BUILD_MEMORY`: it is built alone (ML-P5 AC 2) and the report says the
  bound was passed.
- A process is killed during a build: its staging directory is swept by the next process, as today; its
  build lock is released by the system.

## Requirement Traceability

| Requirement | Story | Design |
| ----------- | ----- | ------ |
| ML-01 the series `models`, the edits, `baseline.md` | ML-P1 | §9 |
| ML-02 `UnitClosure`: what a body reaches, in its own order | ML-P2 AC 1, 5 | §3.2 |
| ML-03 `UnitPrinter`: a body as a closed crate, no design index | ML-P2 AC 2, 4, 6, 7 | §3.3 |
| ML-04 the corpus test over `std::spice` | ML-P2 AC 3, 8 | §3.5 |
| ML-05 `LibraryPlan`: the units of a design | ML-P3 AC 1, ML-P4 AC 1 to 3, 5 | §3.1 |
| ML-06 the cache entry of a unit, its key and manifest | ML-P3 AC 5, 6, 9 | §4 |
| ML-07 `Compiled` over many loaded units; bind; report | ML-P3 AC 2 to 4, 7, 8, 10 to 12 | §6 |
| ML-08 the fused domain as a unit | ML-P4 AC 1 to 3 | §5.1 |
| ML-09 derive functions in the placer's unit | ML-P4 AC 4, 5 | §5.2 |
| ML-10 gradients per unit | ML-P4 AC 6, 7 | §5.3 |
| ML-11 `BuildPool` and `BuildBudget` | ML-P5 AC 1 to 3, 6, 8 | §7.1 |
| ML-12 `BuildLock`: one builder per key | ML-P5 AC 4, 5 | §7.2 |
| ML-13 eviction by unit | ML-P5 AC 7 | §7.3 |
| ML-14 the gates and `gains.md` | ML-P6 | §9 |
| ML-15 the runtime as a library built once | ML-P7 AC 1, 2, 5 | §8.1 |
| ML-16 no debug information by default | ML-P7 AC 3, 4 | §8.2 |
| ML-17 the documents | ML-NN | §11 |
| ML-18 to ML-23 phase 2 | ML-P8 | §10 |

## Success Criteria

- [ ] `COMPILE_BENCH=models COMPILE_BENCH_GATE=1` prints `PASS` for every gate of ML-P6.
- [ ] The edit of a top of `bsim4top` runs the compiler zero times and opens within 10 % of a warm open.
- [ ] The corpus test holds every module of `std::spice` to one text from two tops.
- [ ] The full suite passes once, at the end, with no assertion edited beyond ML-P6 AC 1.
- [ ] `gains.md` reports, per task that lands, the figure it moved.
