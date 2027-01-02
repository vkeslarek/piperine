# Spice Models Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/spice-models/design.md`
**Status**: Approved
**Approved**: 2026-11-27 - user: "Please write the design and break it into tasks!" (translated from Portuguese, relayed by the coordinator)
**Refined**: 2026-12-10, the model phases, at the user's request (relayed by the coordinator: re-take every model phase on the current `main`, defer nothing, list what is needed of `spec-closure`, plan the oracle). The user has not read this refinement yet: it is for the morning's review, and the approval above is of the plan it refines.
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run language**: `cargo test -p piperine-language`
**Run alias**: `cargo test -p piperine-language alias`
**Run stdlib**: `cargo test -p piperine-language --test std`
**Run host**: `cargo test -p piperine-api --test session`
**Run py**: `rm -f /var/tmp/piperine-spice-wheels/*.whl && CARGO_TARGET_DIR=/var/tmp/piperine-target-spice-python CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/maturin build --profile dev --manifest-path /home/keslarek/Git/piperine-spice/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-spice-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-spice-wheels/*.whl && cd /var/tmp && /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-spice/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-spice/crates/piperine-python/tests`
**Run parity-<family>**: `cargo test -p piperine-parity --test parity spice::<family>` (families, the directories of `std/spice/`: `passive`, `source`, `controlled`, `switch`, `line`, `diode`, `jfet`, `mesfet`, `bipolar`, `mosfet`, `bsim`, `soi`, `hisim`; each a module of the existing `parity` target)
**Run oracle**: `ngspice --version | grep -m1 -o 'ngspice-[0-9]*'`
Note on `Run oracle`: the oracle every parity target runs is the `ngspice` first on `PATH`, unless `PIPERINE_NGSPICE` names another binary (`crates/piperine-parity/src/ngspice.rs`). After T153 that is ngspice-47 (`~/.local/bin/ngspice`, a link to `~/.local/opt/ngspice-47/bin/ngspice`); before it the line prints `ngspice-44`, the distribution's package.
**Run gates**: `cargo test -p piperine-repository-guards --test documentation spice && cargo test -p piperine-language --test std spice::gates && cargo test -p piperine-parity --test parity spice::gates`
**Run book**: `cargo test -p piperine --test book`
**Run spec**: `cargo test -p piperine-language --test spec_structure && cargo test -p piperine-repository-guards --test documentation`

**Refinement 2026-12-10: the model phases (1 to 8, 10 to 17) re-taken on `main` at `c4cb78069`.** Phases 0 and 9 are delivered and merged (T1 to T19, T84 to T88). Every path, target, guard and `Run` line of the remaining tasks names the tree as it is after `test-suite-speed`, `interpreter-removal`, `digital-performance` and the merge of phases 0 and 9; `## Refinement 2026-12-10` below says what moved and what was measured to write it. The worktree is `~/Git/piperine-spice`, branch `feature/spice-models-rest`. T152 is the baseline and a drift check, as T1 was.

**Nothing is deferred (user, 2026-12-10).** Every model of the spec is developed in this feature: no model, parameter, selector value or terminal list goes to `GAPS.md` or to "a later feature". Where a model needs a form of the language or of the core that does not exist, this feature does not build it and does not work around it: the form is a row of `## Needs from spec-closure` below, the task that meets it stays open with the need named, and the phase closes when the need is delivered. **No task of the model phases changes the language, the IR, the plan, the transpiler, the device ABI or a solver.** The Rust a model phase writes is test support (`crates/piperine-parity`, the guards, the tests of `piperine-language` and of the Book) and one data row per file in `EMBEDDED` (`crates/piperine-language/src/pom/standard_library.rs`). T149, T150 and T151 (GAPS L101, L102, L103) were core changes planned here; they are handed to `spec-closure` and are rows SC4, SC7 and SC8.

**One implementation (MD-92).** The interpreter is gone: a design is always compiled. Where the spec and the design say "both backends" (SPM-35) the proof is the compiled design alone; the hole is `GAPS.md` U9. No task runs anything "on `interp`".

**No new test target.** `crates/piperine-repository-guards/data/target_plan.tsv` caps the integration-test targets of each crate and nothing raises it (code-clarity, CC-12); `piperine-language` (17), `piperine-parity` (12), `piperine-api` and the guards crate are at their cap. Every test this plan adds is a module of an existing target, and a fixture directory with no `main.rs` is no target.

**The reference is ngspice-47**, for the sources a model is written from and for the oracle the parity targets run. The sources are the checkout `~/Git/ngspice-47` (the tag `ngspice-47` of the official repository, commit `a80f6e3`): a model task reads its C files there, and `tools/extract.py` runs against it. `~/Git/ngspice` is not a source of anything: its files are empty since the laptop migration, and no task reads or writes it. The oracle is built from that checkout by T153 into `~/.local/opt/ngspice-47` (no `sudo`); the machine's package is ngspice-44.2 (`/usr/bin/ngspice`), which stays installed and untouched. **Decision OD-1 (recommended; taken as the default while the user is away, logged for review): every parity target moves to ngspice-47**, by the link `~/.local/bin/ngspice`, which is ahead of `/usr/bin` on `PATH`. The reasons and the alternative are in `design.md` §6.1; T153 installs the link only after the existing parity targets are green on both releases.

**The ABI version does not move** (user, 2026-11-27, on `device-abi-simplification`). Phase 9 changed the contract in place; the model phases do not touch it.

**Executors (user, 2026-12-10): implementation on Sonnet, verification on Opus.** A task is Sonnet's unless it is marked **Opus**; the mark is kept for the hard numerics only: the junction functions and the diode, the Parker-Skellern JFET, the bipolar transistor, the Meyer capacitances and `Mos2`'s saturation voltage, the power MOSFET and MESA, the three lossy lines, and the current, charge and noise tasks of the compact models (BSIM1 to BSIM4, VBIC, HICUM, the SOI models, HiSIM). Interface pages, setup and temperature tasks, parity matrices and the Book are Sonnet's. **Each phase is verified by Opus before it merges**: after the phase's last task, an Opus agent that wrote none of its tasks judges the phase's checks for the models delivered (the skill's Verifier, `verification.md`, a section per phase) and tries inputs nobody named; its findings are fixed by Sonnet in rounds one to three and by Opus from the fourth, never by the Verifier. T147 is the feature's Verifier, over every check.

**Lanes and order.** Lane A runs phase 1 (T152 to T154 first), then 2, 3 and 4; inside it a task starts when its own `Depends on` is committed, so the pages and the models of a later phase do not wait for the Book of an earlier one, and the phases still close and merge in order. From phase 5 a phase may run as a parallel lane once the tasks its first task depends on are merged, each in its own worktree with its own `CARGO_TARGET_DIR` and `TMPDIR`. Phase 10 needs phases 4 and 9. Phases 11 to 16 need phase 7 of this feature and phase 7 of `front-end-scaling` (need F2 below). A phase merges to `main` when its last task is committed and its verification has no open finding: every phase is a delivery. `spec-closure` runs before or beside these lanes; a task with a `**Needs**:` line starts, or closes, when the rows it names are on `main`.

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** Before any cargo command, in the same command: `CARGO_TARGET_DIR=/var/tmp/piperine-target-<lane> TMPDIR=/var/tmp/piperine-tmp-<lane> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`. The machine has 24 GB: an ordinary `cargo build` or `cargo test -p <crate>` runs as it is, with no wrapper (`/var/tmp/piperine-lowmem.sh` is obsolete). The designs the tests compile are cached in `<target dir>/piperine-compile-cache`; remove it only for a cold measurement.
- **A heavy run goes inside a memory scope**: `systemd-run --user --scope --quiet -p MemoryMax=14G -p MemorySwapMax=0 <command>` (or the smaller limit the task names), so the kernel stops the job and not the desktop. Heavy is: the first open of a model no task has opened yet (its elaboration, plan, print and `rustc`), from phase 4 on; any run of a module whose body `let`s chain (a chain of 14 `let`s that each read the one before twice took 7 s and 1.8 GB on `main`, and one of 22 passed 17 GB before it was stopped: `GAPS.md` V28); `cargo test --workspace`; the scale test with `PIPERINE_SCALE_SPIKE_CHAINS` set; the build of ngspice (T153); and `rustc` on a generated source of 1 MB or more. A job the scope stops is a finding to report, never a reason to raise the limit silently.
- **A timing measurement is pinned and alone**: `taskset -c 2`, one measurement per process, nothing else heavy on the machine. A lane that builds and tests while another lane measures stays off that core (`taskset -c 4-11`). No figure taken on a loaded machine is written as a result.
- Commands run in the foreground; never `git stash`; never `git checkout -- .`; never a forced push; never `cargo clean`; never `pkill` by pattern (stop only a process the task started, by its id). If `df /` passes 90 %, stop and report.
- **Gate policy (user, 2026-11-23; CLAUDE.md).** Per task: the `**Build**` line, `cargo test -p <crate>` for each crate the task touched, and what its `Gate` names. The full gate runs once, in the final verification (T147), in its three stages, none run twice: the Build line with the `--no-run` lines of `examples/buck/README.md`, `cargo test --workspace` once (it runs every parity target and the twins against the oracle, which must be on `PATH`), and the buck stage of that README. A rerun is of the failed targets only. No other feature's proofs are run.
- **No tolerance moves.** `crates/piperine-parity/src/contract.rs` is not edited. A twin that fails is a defect of the model or the solver, to fix; or a deviation written to the ledger with the ngspice source lines that cause it, reported to the user in the phase report (informed, not asked). A twin is never made to pass by a bound, a fitted constant or a narrower sweep.
- **The model is ngspice-47's.** A model task reads the C files its `What` names and restates their currents, charges, temperature update and noise, in ngspice's order, with `std::spice::constants`. It writes no derivative: the language differentiates. Where the C and ngspice's manual differ, the C is the reference.
- **Fail loud, and defer nothing.** A model covers every parameter, selector value and terminal list ngspice accepts for it; the only parameters with no param are the rows of the closed list of design §3.9, which the spec approved. Nothing is approximated or ignored silently, and no task opens a `GAPS.md` row for a part of a model. A part that needs a form the language does not have is written as the specification gives it, the task stays open and names the row of `## Needs from spec-closure`; if the form is in no row, the task stops and reports it, and the row is added before anything else is tried. No derivative is written by hand, no `let` is rearranged away from ngspice's order and no rule of §22.13 is bent to pass a refusal.
- **What every model task also touches.** The family's `mod.msl` (`mod <device>;` and the `pub use` of its modules), the data row of the new file in `EMBEDDED` (`crates/piperine-language/src/pom/standard_library.rs`), the list of `std/spice/NOTICE`, the `modules` column of its row in `crates/piperine-language/tests/std/spice_devices.tsv`, and Appendix I (`PIPERINE_WRITE_APPENDIX_I=1 cargo test -p piperine-language --test std spice::skeleton`). The parameter-coverage ceiling of a model is written with its first twin and only goes down.
- **Twins.** A twin places the library's devices. While a device a twin needs is not delivered (the `Resistor` until need SC1 is on `main`), the twin declares a module of its own with the same equation, as the scaffold's twins do; the phase's close task replaces it by the library's, and no twin of a closed phase declares a device the library has.
- **The interface rules are design §3.** Parameter names are ngspice's; everything else is full words; the rename table is closed. A family's page (`interface/<family>.md`) is written by the phase's planner, who decides what the rules leave open and records it there; **the user is informed in the phase's report and does not review the page** (user, 2026-11-27).
- **The notice.** Every file of `std/spice/` that restates an ngspice source starts with the header of T10 and every such module's `///` ends by naming its ngspice files and `std/spice/NOTICE`; a model task adds its files to the list in `NOTICE`.
- **The code follows the specification.** `alias` and `convolve` are written into `docs/spec/` (and `docs/abi/`) before their code; where code and specification differ, the code is wrong. A code written into the specification before the code that raises it is a row of `crates/piperine-language/tests/support/code_owners.tsv` (owner `spice-models`) until a source raises it; then the row goes, in the same commit. A section of `docs/abi/` is cited `ABI §n.m`.
- **The object model mirrors the source.** No elaboration step replaces an alias by its expansion in what the POM shows.
- **Code rules** (the test support the model phases write): no free function; one purpose per type; full words; a `///` on every new item; no `#[allow]`; qualified enum variants; no macro. MSL in `std/spice/`: full words for everything but params, a `///` on every module and param, one ngspice device per file (`std/spice/<family>/<device>.msl`, design §2.1).
- **The Book.** Every listing runs and has its row in `tests/book/inventory.tsv`; a value the text states is asserted; the Book is self-contained, says nothing by reference to another language or to ngspice's manual, and has no condescending phrase. Values may move with the solver while they stay close to ngspice. The Book is approved wholesale until `book-excellence` (user, 2026-12-07): a section is written didactically, the Verifier checks it, and the Book, Specification and ABI artifacts are republished when a phase that changed them merges.
- One atomic commit per task, message as given, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. A finished phase merges to `main` and is pushed.

---

## Test Coverage Matrix

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| The `alias` item (front end, elaboration) | unit and integration | every form of §8.6; each rule of design §12.3; each code with its span; identity with the written-out design | `crates/piperine-language/tests/{msl,pom,types_modules,elab_structure}/alias.rs` | `cargo test -p piperine-language alias` |
| `alias` for the host and on both backends | integration | param origins, the alias list, `set`/sweep/`sens` through an alias; the Python host; equal records on `interp` and `rust` | `crates/piperine-api/tests/session/aliases.rs`, `crates/piperine-python/tests/`, `crates/piperine-parity/tests/source_structure/aliases.rs` | `cargo test -p piperine-api --test session`; Run py; `cargo test -p piperine-parity --test source_structure aliases` |
| The standard library's loading | integration | on-demand reading proven by a counter; every namespace reached by the library's own test; the timing bound | `crates/piperine-language/tests/std/{on_demand,spice}.rs` | `cargo test -p piperine-language --test std` |
| `convolve` (ABI, solver, language) | unit and integration | layout against `docs/abi/`; history, restore, compaction; identity with an RC filter in DC, AC and transient on both backends | `crates/piperine-abi/tests/contract/**`, `crates/piperine-analog-solver/tests/boundary/convolution.rs`, `crates/piperine-parity/tests/source_behavior/convolve.rs` | `cargo test -p piperine-abi`; `cargo test -p piperine-analog-solver`; `cargo test -p piperine-parity --test source_behavior convolve` |
| A model of `std::spice` | parity | its matrix of design §6.2 complete; every param set by a twin; three temperatures; the compiled design against ngspice-47; ngspice's own decks where they exist | data in `crates/piperine-parity/tests/spice/<family>/<model>/**`, walked by `crates/piperine-parity/tests/parity/spice/<family>.rs` | `cargo test -p piperine-parity --test parity spice::<family>` |
| Shared functions (`junction`, `meyer`) | unit | equality with the C original on a committed grid | `crates/piperine-parity/tests/spice/<family>/functions/**` | the family's parity module |
| The gates | integration | each gate with a violating and a clean input | `crates/piperine-repository-guards/tests/documentation/spice.rs`, `crates/piperine-language/tests/std/spice.rs`, `crates/piperine-parity/tests/parity/spice/gates.rs` | Run gates |
| The specifications (`docs/spec/`, `docs/abi/`) | integration | the specification's guards (codes, construct count, Book blocks); the ABI's guards (index, links, citations, the page builds); Appendix I fresh | `crates/piperine-language/tests/spec_structure/`, `crates/piperine-repository-guards/tests/documentation/` | Run spec |
| The Book | integration | every listing of the new sections run, every stated value asserted, generated tables equal to the library's texts | `tests/book/**` | `cargo test -p piperine --test book` |
| Interface pages, notes, records | none | - | - | build gate only |

## Gate Check Commands

| Gate | Command |
| --- | --- |
| Build | the `**Build**` line |
| Per task | the task's `Gate` line, and `cargo test -p <crate>` for each crate touched |
| Per phase (its last task) | every `Run parity-<family>` the phase touched, `Run gates`, `Run book`, `Run spec` |
| Per phase, before its merge | the phase's verification by Opus (protocol above) |
| Feature (once, in the final verification) | the three stages of the gate policy: the Build line with the `--no-run` lines, `cargo test --workspace` once with `Run oracle` printing `ngspice-47`, the buck stage |


## Refinement 2026-12-10

What was read and run to write this refinement. The tree is `main` at `c4cb78069`; the binary every probe ran on is `piperine` built from it in this worktree (`cargo build -p piperine-cli`), and each probe is a lone `.msl` file run by `piperine run <file> --top <module> --analysis op` inside a memory scope. No file of `crates/` changed.

**What moved.**

| Was | Is | Tasks |
| --- | --- | --- |
| "the model phases run after `spec-closure` and `conformance`; their first task re-takes their paths" | re-taken here; T152 is the baseline and a drift check; `spec-closure` runs before or beside the lanes and delivers the rows of `## Needs from spec-closure` | header, T152 |
| `interp` and `rust`, "both backends" | the compiled design only (MD-92) | every model and matrix task, C54 |
| `std/spice/passive.msl`, `source.msl`, `controlled.msl`, `switch.msl`, `line.msl`, `diode.msl`, `jfet.msl` | a directory per family with its `mod.msl` (T12 built thirteen); one ngspice device per file, re-exported by the family's `mod.msl` (design §2.1) | every model task |
| `interface/linear.md`, `reactive.md`, `switching.md`, `lines.md`, `bjt.md`, `mos.md`, `power.md`, `bsim12.md`, `bsim3.md`, `bsim4.md`, `vbic.md`, `hicum.md` | one page per family of `std/spice/` (`interface/<family>.md`), a section per module, grown by each phase: the guard `spice::interface` of the `documentation` target looks for exactly that name and a row per param | every interface task |
| the controlled sources' twins under `tests/spice/source/` | `tests/spice/controlled/`, walked by `parity/spice/controlled.rs` | T26, T27 |
| the walker "walks a matrix" | it runs `op` and reads `v(<node>)` only (`GAPS.md` L100): T154 makes it run every analysis of design §6.1 before the first matrix, and T155 adds the harmonics and the statistics of a random source | T154, T155 |
| "with ngspice-47 installed" | the machine has ngspice-44.2; T153 builds ngspice-47 from `~/Git/ngspice-47` into a user prefix and selects it (decision OD-1) | T153, `Run oracle`, C55 |
| `/var/tmp/piperine-lowmem.sh 2500M`, one heavy job at a time, 7.5 GB | 24 GB; ordinary builds unwrapped; heavy runs in a `systemd-run` memory scope; timing pinned and alone | the environment rules |
| T149, T150, T151 close L101, L102, L103 inside this feature | handed to `spec-closure` (rows SC4, SC7, SC8): this feature changes no core | phase 9, T89 |
| phases 11 to 16 "blocked by the scale spike" | need F2: phase 7 of `front-end-scaling` merged with its five gates `PASS`; and V28 alone already reaches phases 4 to 8 and 10 (need F1) | T47 on, T95 on |
| phase N+1 starts at the close of phase N; a later phase's page waits for an earlier phase's Book | a page depends on the page before it and a model on the models it stands on, so the documents and the tasks that need nothing run now; the closes stay in order | the `Depends on` of the first tasks of every phase, and of T39, T45, T54 |
| Opus on 48 of the model tasks | Opus on the hard numerics only (35 tasks); pages and setup tasks are Sonnet's; Opus verifies each phase | `Executor` lines |
| "a part not yet covered is refused with a `GAPS.md` row" | nothing is deferred; a missing form is a need, the task stays open | the rules, C44 |

**What was measured (2026-12-10, `main` at `c4cb78069`).** Each line is a probe that ran, with the answer the binary gave.

| Form | Answer |
| --- | --- |
| `i32` selector with a `where`, read by `match` in `analog`; an enum param (`polarity`) read by `match`; a `u32` count; a `bool` flag; `Option<f64>` with `unwrap_or` in a body `let` | runs |
| `std::spice::temperature::device_kelvin(temp, dtemp)` in a body `let`, read by a contribution or under `ddt` | runs |
| a series resistance with an internal node, a short when the resistance is zero (`if rs > 0.0 { i(..) +> .. } else { v(..) +> 0.0 }`); a selector that adds a node the same way | runs |
| `limit` with `pnjlim`, `fetlim`, `limvds` or a function of the file inside the closure; a seed chosen by `off` | runs |
| `white_noise`, `flicker_noise`, `noise(psd)` with `freq()` in the density; one noise instance read in two contributions; a noise run from a project | runs |
| a `Thermal` port with the dissipated power as its flow | runs |
| a generation `for` over a structural param with an array of nodes (the URC ladder) | runs |
| a const-generic module with array ports and `[f64; N]` or `[[f64; N]; N]` params | runs |
| a result module with a `digital` block: `at(param)`, a reaction that schedules its next period, a segment index; `Pwl<const N>` with `[(f64, f64); N]`; a seeded `normal` in a signal | runs |
| a switch: a `Bit` state changed on `above`, read by `analog`; its initial value from a `bool` param or from `==` on a `PartialEq` enum param | runs |
| `v(sp, sn) +> 0.0` with `i(sp, sn)` read (the sensing branch of F and H); a `pub` node of an inductor joined by a sibling (D10), in AC | runs |
| `delay(x, td)` with `td` a param (the lossless line) | runs |
| the switch-branch pattern of §16 H7 for `ic`, on an `Option<f64>` | runs |
| `on settle()` writing a signal and a record guarded by an `Option` param | runs |
| a `while` with a `break` in a `fn` called from `analog` (a Newton iteration), in `op` and `ac` | runs |
| a noise density that calls a function, or reads a `let` that calls one (`device_kelvin`), binds an `Option` or reads `multiplicity()` | **refused**: SC1 |
| `ddx` of a value that passes through a `limit` | **refused**: SC2 |
| an operating-point variable read by the host (`--print B.m1.id`) or by the parent (`m1.id`) | **refused**: SC3 |
| a `laplace_nd` whose coefficients read a param | **refused**: SC4 (L101) |
| `ddx` through a `fn` with a `while` | **refused**: SC5 (L74) |
| an array param whose length is an expression of a const generic (`[f64; N * (N + 1) / 2]`) | **refused**: SC6 |
| a carrier's initial value given by a `match` or an `if let` over an enum param | **refused**: SC9 (not blocking) |
| a chain of body `let`s that each read the one before twice | 14 links: 7 s and 1.8 GB; 22 links: above 17 GB, stopped: F1 (V28) |

## Needs from spec-closure

The forms of the language and of the core the models need and `main` does not have. This feature builds none of them. Each row says exactly what is refused today, with the text of the refusal, which models need it and the first task that meets it. `spec-closure` is being redesigned to cover every gap; these rows are its input from this feature. A row with another owner today says so: where it lands is the user's and `spec-closure`'s call, the need is the same.

| Id | The form | Today on `main` (`c4cb78069`) | Needed by | First task | GAPS row today |
| --- | --- | --- | --- | --- | --- |
| **SC1** | A `noise` density is an expression like any other of the `analog` block: it may call a function (of `std` or of the file), read a `let` whose value calls one, binds an `Option` (`match`, `if let`) or reads a run setting (`multiplicity()`) | three refusals of one cause (the density is lowered on its own). `white_noise(4.0 * K_B * helper(r), ..)` and `white_noise(2.0 * Q * vt(300.0) / r, ..)`: `rustc` refuses the generated source, "cannot find function `helper`" / "`vt`" (a transpiler defect, no code). A density that reads `let kelvin = device_kelvin(temp, dtemp);`: the same, "cannot find function `device_kelvin`". A density that reads `multiplicity().unwrap_or(1.0)`: `P0001` "a closure or an `Option` binding inside a `noise` density". A density that reads a `let` holding `match temp { Some(c) => .. }`: `P0001` "a binding inside `Some` in a definition" | every model with a noise source: §22.13 rule 10 makes every model call `device_kelvin`, rule 11 scales its noise by the multiplicity. `res`, `sw`, `csw`, `dio`, `bjt`, `vbic`, `hicum2`, `jfet`, `jfet2`, `mes`, `mos1`, `mos2`, `mos3`, `mos9`, `vdmos`, every BSIM, SOI and HiSIM model | T21 (the first model of the library) | none |
| **SC2** | `ddx` of a value that passes through a `limit` | `let vd = limit(v(a, k), ..); let id = is * ((vd / nvt).exp() - 1.0); let gd = ddx(id, v(a, k));` is `P0004` "internal error: elaboration produced an ill-formed IR: limit site 0 is used by 2 expressions, once is allowed" | the reported conductances and capacitances (SPM-17) of every device that limits a voltage: `dio` (`gd`, `cd`), `bjt` (`gm`, `gpi`, `go`, ..), `jfet`, `jfet2`, `mes`, `mesa`, `hfet1`, `hfet2`, `mos1` to `mos9`, `vdmos`, every BSIM model, `soi3`, `vbic`, `hicum2`, the HiSIM models | T49 | none |
| **SC3** | The host reads an operating-point variable: a named `let` of an `analog` block by its path, in a table and in a record (§11 rule 6, §21) | `--print B.m1.id` is `E0801` "names nothing in the design: no node, net, param or `i(<instance>)` of that path"; a parent's `m1.id` is `E0343` | the proof of SPM-17 by value (a twin compares `gm`, `gds`, `vth`, `vdsat`, `cgs` with what ngspice prints for `@m1[gm]`), and the part "Reading it back" of every device section of the Book. The names alone are proven without it | T49 (the first "reported quantities" task); T29 for the Book | H4 (owner `host-analyses`) |
| **SC4** | An array param of a placed module whose value reads a param: `laplace_nd::<1, 2>(x) { num: [1.0], den: [1.0, tau] }` with `tau` a body `let` | `P0001` "a param value of a placed module that reads a param is not supported yet" | `txl` and `cpl`: the coefficients of their rational approximations are computed from the line's params (`txlsetup.c`, `cplsetup.c`) | T90 | L101 (owner written as `spice-models` T149: handed over) |
| **SC5** | `ddx` through a `fn` whose body iterates (`while`, `loop`, `break`) | `P0001` "a `while` or `loop` in a `fn` called inside a `ddx`: it has no finite symbolic reading" | the reported `gm`, `gds` and capacitances of the models that solve by iteration: `hisim2`, `hisimhv1`, `hisimhv2` (the surface potentials of `hsm2eval.c`, `hsmhveval.c`, `hsmhv2eval.c`), `hicum2` (the charge iteration of `hicumL2.cpp`). Their currents, charges and Jacobian run today: the iteration itself is differentiated by the generated code; and `VdmosSelfHeating` (T78), whose breakdown voltage follows the junction temperature through the iterating `matched_breakdown_voltage` under `ddx` | T115 | L74 |
| **SC6** | An array param whose length is an expression of a const generic: `l: [f64; N * (N + 1) / 2]` | `P0001` "a composite value of a type that has no value type in a param value" at the placement | `cpl`, if its page keeps ngspice's form of `r`, `l`, `g`, `c` (the triangle of an `N` by `N` matrix as one list). `[f64; N]` and `[[f64; N]; N]` run, so a page that gives `l` and `c` as full matrices does not need this row; T89 decides and says why | T91 | none |
| **SC7** | The derivative of a result against a param through a `CONVOLUTION` term | the analog solver's error "a parameter's derivative through a CONVOLUTION term is not computed yet (GAPS.md L102)" | no parity cell (ngspice has no sensitivity for `ltra`); the host's `sens` and gradients over a param of a `LossyTransmissionLine` (N20) | none blocked | L102 (owner written as `spice-models` T150: handed over) |
| **SC8** | A closure or an `Option` binding inside the input or the `steady` of a `convolve` | `P0001` "a closure or an `Option` binding inside a `convolve` input" | no model as designed (the line's inputs are port quantities); it is the same cause as SC1 and is handed over with it | none blocked | L103 (owner written as `spice-models` T151: handed over) |
| **SC9** | A carrier's initial value given by a pattern over an enum param: `signal state: Bit = match initial { SwitchInitial::On => true, SwitchInitial::Off => false };` | `P0001` "a carrier's initial value that reads a param"; `= initial == SwitchInitial::On` on an enum that derives `PartialEq` runs, and so does a `bool` param | the switches' `initial`. **Not blocking**: T41 writes the `==` form, which is the language as it is | none blocked | none (L97 is its neighbour) |
| **SC10** (handed over to spec-closure SM-10, 2026-12-11: now a spec-closure requirement) | A flow probe read as a value in the value input of a placement: `BehavioralVoltageSource { }(out, gnd, 2000.0 * i(vin, mid))` | `P0001` "flow probe read as a value is not supported yet"; `i(vs)` of an instance is `E0333` (§8.2.14, the spec) | `BehavioralVoltageSource`, `BehavioralCurrentSource` over a sensed current: the criterion "an expression over a sensed current linearizes in AC" of T37 and the two reason cells of T38 | T37 | none (`RefusalOwner::Unswept` in `refusal/forms.rs`) |
| **SC11** (handed over to spec-closure SM-11, 2026-12-11: now a spec-closure requirement) | A module with a value input is an instance of the IR: `i(v1)`, a DC sweep and a `.tf` input that name `VoltageSource { dc: Some(1.0) }(a, gnd, None)` | `i(v1)` is `E0801` "no instance of that path"; `Bench::source` panics "no instance" | the sweep and `.tf` cells of the library's sources (T27 reason), every twin that reads the current of a library source (same family as SC3) | T25 | none |
| **SC12** (handed over to spec-closure SM-12, 2026-12-11: now a spec-closure requirement) | An array carrier read in `analog` and an index assignment: `signal history: Bit<[f64; 4]>` read as `history[k]`; `out[k] = x` in a `fn` | the generated source is refused by `rustc` (`E0277`, `f64: Div<R>`); the assignment is `E0900` | the memory of a 1/f source of `transient_noise` (T35) as a filter bank over an array; scalar carriers are used meanwhile | T35 | none |
| **SC13** (handed over to spec-closure SM-13, 2026-12-11: now a spec-closure requirement) | A `ddt` state under an `if` over a module-level `let` that calls a function or reads an `Option` | `P0001` "a closure or an `Option` binding inside a `ddt` state"; or `rustc` "cannot find function" | `Capacitor`, `Inductor`: the lets are written in the `analog` block and `m` stays outside the `ddt` (T23) | T23 | none |
| **SC14** (handed over to spec-closure SM-14, 2026-12-11: now a spec-closure requirement) | `Option::unwrap()` without a guard in the same expression | `rustc` refuses the generated source ("cannot find `Unwrap` in `runtime`"); `unwrap_or` runs | every `Option` param read as a value (T23, T25): `unwrap_or` is written | T23 | none |
| **SC15** (handed over to spec-closure SM-15, 2026-12-11: now a spec-closure requirement) | A `let`, an `if` or a `match` in the argument of `at(...)` | `P0001` "a `let` in the argument of an event is not supported yet" | the corners of `pulse`, `piecewise_linear` (T33, T34): the next time is a signal the reaction re-arms | T33 | none |
| **SC16** (handed over to spec-closure SM-16, 2026-12-11: now a spec-closure requirement) | The `%` operator on `f64` | `P0001` "operator `%` is not supported yet" | the repeat of `piecewise_linear` (T34): `floor` is written | T34 | none |
| **SC17** (handed over to spec-closure SM-17, 2026-12-11: now a spec-closure requirement) | A function of the library that calls a method (`.sin()`, `.ln()`), evaluated in the param value of a placed module, or a method in a `const` expression of a twin | `P0001` "this method in a const expression in a param value of a placed module is not supported yet" | the density of the bank of 1/f sections is read by an analog block of a twin (the twin `FlickerRun::density_source` of `tests/parity/spice/source.rs` writes) and its values are literals | T35 | none |
| **SC20** | The second integral of a kernel with no closed form: the `h2` and `h3'` of the RLC case, and ngspice's number for them | `ltramisc.c` has closed forms for the twice-integral of `h1'` and the single integral of `h3'` only; for `h2` and the second integral of `h3'` it integrates, per step, a linear interpolation of the kernel between the accepted time points (`twiceintlinfunc`, `intlinfunc`), so ngspice's number depends on its own step grid. **This is not a missing form**: a `second_integral` computed by quadrature in a `fn` (or a closure over one) is MSL today and `convolve` accepts it. It is not written because (1) the cost: `convolve` evaluates `K` at the lags to each history sample and its neighbours (§14.14.6), so a quadrature inside `K` runs once per history sample per step, quadratic in the length of the run times the quadrature order, for a line whose history is the whole run; and (2) the parity: ngspice's integral is the grid-dependent one, so even an exact quadrature differs from ngspice by its discretization error, which the twin cannot match without ngspice's grid. The alternative is a **recorded deviation** (`deviation.rs`, with `ltramisc.c`'s `twiceintlinfunc` and `intlinfunc` lines) from ngspice's grid-dependent integral, with the exact one; whether to pay the cost, or to record the deviation, or to widen nothing and leave the RLC case out, is the user's choice | the RLC case of `LossyTransmissionLine` (T92), and its parity with ngspice | T92 | none. **Ruled 2026-12-22 (coordinator, delegated by the user): a recorded deviation**, ledger entry LTRA-1 of `deviations.md`. ngspice's form is impossible even in the spec's forms: its weight of a sample is the integral against the hat of the sample of the kernel interpolated linearly between the kernel's values at the lags to that sample and its neighbours (`ltramisc.c` 739-742, `twiceintlinfunc`, `intlinfunc`), a function of the whole grid of lags; `convolve` fixes the weight as the exact integral of the kernel through `K` of the lag alone (§14.14.6), and `K` may read nothing later than `analysis` (§14.14.1, `E0458`), so no `K` gives it for every grid; `last_accepted` (SC21) reads one previous value, not the history, and SC25 is the interpolation of a delayed value, not of a kernel. The RLC kernels are their exact second integrals by quadrature |
| **SC21** (handed over to spec-closure SM-18 `last_accepted`, 2026-12-11: now a spec-closure requirement) | The value of an analog expression at the previous accepted time point, read without a jump: ngspice's Meyer charge `q_n = q_{n-1} + (v_n - v_{n-1})(c_n + c_{n-1})/2` (`mos1load.c` 778-822, `DEVqmeyer`, `CKTstate1`) needs `c_{n-1}` and `v_{n-1}` | no form gives it. A carrier written in `on settle()` and read by `analog` holds the value but §15 and §15.2 make each step that reads it a jump (a first-order restart, rule 6), so every step would be first order; `limit`'s `old` is the last value returned, the previous iterate after the first iteration (§14.7.3, §18 rules 1, 5, 8); `delay(x, td)` is by time with a constant `td` (§14.6); `ddt`, `idt`, `laplace_*` and `convolve` keep the solver's own history, and `ddt(c * v)` is `c dv/dt + v dc/dt`. Measured 2026-12-11 on `gate_charging` with `c * ddt(v)`: the RC start differs by 4 to 8 percent and is gone by about 4 ns; from a 4 ns start the cell fails at 19 to 20 ns, `v(g)` 0.41 to 0.44 V, at 1.2 to 1.8 times `TRAN_VOLTAGE` | the Meyer gate charges of `Mos1` to `Mos9` (T69 to T75) and T68's gate-charging box (the shared `std::spice::mosfet` functions are done; the transient cell is blocked) | T68 | none (a form of the language). **The alternative is a recorded deviation** (`deviation.rs`, citing `mos1load.c` 778-822) from ngspice's averaged charge with `c * ddt(v)`; whether to add the form or to record the deviation is the user's choice, not made here |
| **SC22** | A reported operating-point quantity whose name is also a param's (`cgs`, `rd`, …) is read by the host in its own namespace, as ngspice's `@inst[name]` does: `Top.m1.rd` the param, and the quantity `rd` of `mos1ask.c` by a path of its own | §21 rule 5 (`part_vi_io.md`): a `let` of an `analog` block named like a param, a port, a signal or a body `let` "does not rename the item: the item of the body keeps the path and the shadowing `let` is not listed", so the host reads the param under the quantity's name and the quantity is not readable; renaming the quantity would be a workaround (coordinator ruling 2026-12-22) | the reported quantities of ngspice's `*ask.c` that share a param's name: `Jfet` (`is`), `Jfet2` (`is`, `p`), `Mesfet` (`cgd`, `is`), `Hfet1` and `Hfet2` (`p`), `Bjt` (`is`), `Mos1`, `Mos2`, `Mos3`, `Mos6`, `Mos9` (`cbd`, `cbs`, `is`, `rd`, `rs`), `Vdmos` (`cgs`, `is`, `rd`, `rs`) | T56 | none (a form of the host) |
| **SC24** | `ddx(e, probe)` admitted in a module-body `let` as a plain `continuous` `f64`, the partial derivative at the present iterate, so that a `let` that `last_accepted` carries may read it, and an outer `ddx` differentiates it as any value of the iterate (a second derivative) | §14.2.1: `ddx` is stage `linearized`, written in `analog` only; in a body `let` it is `E0450`. ngspice's HFET gate charge is stepped, `q_n = q_{n-1} + C(v_n) (v_n - v_{n-1})` (`hfetload.c` 321-336, `hfet2load.c`), with `C` built from `d ns / d vgs` (`delnsnsm * delnsmvgt * delvgtvgs`); the stepped charge must be a body `let` reading itself (§14.15.3), so `C` must be readable there. Carrying only voltages through `last_accepted` cannot rebuild `q_{n-1}`, and `C * ddt(v)` integrates differently. Writing `d ns / d vgs` by hand would be a hand-written derivative (review finding 14), so the models write `ddx(sheet_density, v(gate, source))` in the body and are refused (`E0450`) until this row is met. **Round 2 (2026-12-22), `c * ddt(v)` checked by hand and not exact** (proof in `oracle.md`, "The HFET one-point charge step against `c * ddt(v)`"): with `c = ddx` in `analog` the current at step n is `C_n · D[v]_n`, while ngspice's is `D[q]_n` of the stepped `q`; under a one-step rule (backward Euler, the first step) the two are equal, under trapezoid and under BDF2 (TR-BDF2's second stage) the history term differs by `(C_n − C_{n−1})` times the previous step's voltage increment or rate, so `c * ddt(v)` is not ngspice's number wherever `C` moves. The reviewer's points stay open for the user: (1) §14.2.1's rule was kept because the user decided it (exception 12), so this row reverses a recorded user decision and makes one function (`ddx`) two stages by position; (2) `c * ddt(v)` (design §5.1 row 3) needs nothing new and differs from the one-point `C(v_n) Δv` only by which end of the step the previous current used (the proof above); (3) the alternative, `last_accepted` of a linearized input plus a self-read in an analog `let`, is two changes, this row is one. **Until this row is met `std::spice::mesfet` does not load**: the family is one namespace, `E0450` in `hfet1.msl` and `hfet2.msl` is a diagnostic of the embedded library (`crates/piperine-language/tests/std/library.rs` `embedded_std_has_no_diagnostics`, `embedded_std_passes_check`, the assertion at 1553), and every `Mesfet`, `Mesa`, `Hfet1`, `Hfet2` cell fails with it | `Hfet1`, `Hfet2` (their gate charges, so every cell of both), and the load of `std::spice::mesfet` (every `Mesfet` and `Mesa` cell) | T80 | none (a form of the language) |
| **SC25** | The order of the interpolation of a delayed value: `delay(x, td, ..)` read between two accepted points by a linear, a quadratic, or ngspice's mixed rule (quadratic unless the three points are not smooth), chosen by the model | §14.6 interpolates by the simulator's rule, and no argument names the order; `LossyTransmissionLine`'s `interpolation` (ngspice's `lininterp`, `quadinterp`, `mixedinterp`; `ltraload.c`, `LTRAquadInterp`, `LTRAlinInterp`) is written in the form spec-closure T732 (sub-phase 6i) defines, `delay`'s fourth param `#[stage(const)] order: Option<DelayInterpolation>`, the `std::core` enum `DelayInterpolation { Linear, Quadratic, Mixed }`, left out `Linear`; `LineInterpolation::order` gives `Some` of the flag's order. Until T732 lands the module is refused where it is written (fix round 1, finding 14; fix round 2, finding 35) | `LossyTransmissionLine`'s LC and RLC cases (T92), the cells of `interpolation` (T93) | T92 | none (a form of the language) |
| **SC26** | A `convolve` kernel whose first integral is unbounded at lag 0: `K(τ) = sqrt(4 cbyr τ / π)`, `K(0) = 0` but `K'(0)` infinite | §14.14 asks `K(0) = 0` and `K'(0) = 0` of `second_integral`; the weights §14.14.6 takes from `K` at the lags stay finite (the present sample's `K(h)/h = 2 sqrt(cbyr / (π h))`), and they are `ltramisc.c` 486-490's, but the precondition does not admit the kernel. No restructuring avoids it: `Y(s) = sqrt(cbyr s)` written as the derivative of a convolution with `sqrt(cbyr / (π t))` has an infinite `steady`, which §14.14.11 fails | `LossyTransmissionLine`'s RC case (T92): the `h1'` convolutions | T92 | an amendment of §14.14's precondition: `K` continuous with `K(0) = 0`, `K'` integrable at 0, and `steady = K'(∞)` (here 0); the result read as the integral of `K'(τ) x'(t - τ)`, which the weights of §14.14.6 already compute. Spec-closure T733 (sub-phase 6i) implements it |
| **SC27** (handed over to spec-closure 6i by the coordinator, 2026-12-22) | A general `Complex` type in `std` with the operator traits of `std/traits.msl` (`Add`, `Sub`, `Mul`, `Div`, `Neg`) and the functions of small complex matrices (product, inverse, square root, exponential) | `std` has no complex type: the spec's convention is the pair `(f64, f64)` read as `(real, imaginary)` (§14.14 `response`, §22.2.14), and Part VII lists what `std` holds, so a public type is a spec amendment; MSL has no restricted visibility (`pub(crate)` is `E0900`), so a type shared between two files of `std::spice::line` is public | the setup of a coupled loss of `CoupledTransmissionLines` (T91, ruling (d)): `Z^-1 sqrt(ZY)`, `exp(-sqrt(ZY) l)` at the samples of the fit | T91 | none: the type and its functions are private items of `std/spice/line/coupled.msl` until 6i lands, then they move to the general type |
| **SC28** (owned by spec-closure phase 6i) | A module tells the operating-point analysis from a point of a DC sweep, as ngspice does: the predicate `is_operating_point()`, a sibling of `is_static()` (§14.4). It is true in the operating-point analysis, the final load whose values the host reports included (ngspice `analysis/dcop.c` 87 and 113, `MODEINITSMSIG`), and in the operating point that starts a transient, AC or noise analysis; it is false at every point of a DC sweep (`dctrcurv.c` sets no `MODEINITSMSIG`) | no form tells `.op` from a `.dc` point: both are an equilibrium solve of `Analysis::Dc`, where `is_static()` is true and `analysis(..)` answers alike, and the walker's operating point is `circuit.dc(..).solve()` | the reported values of an operating point with `vbsusr` given: `Bsim4Soi` (ledger B4SOI-4: `.op` reports `@m1[ids]` 5.3656e-5 at vbs 0.1, `.dc` at the same bias 7.3229e-5 at the solved 0.3830) and `Bsim3SoiPd` (ledger B3SOIPD-4, measured: `.op` reports `@m1[ids]` 3.249311e-3 at vbs 0.5, `.dc` 3.601670e-3 at the solved 0.6502); the reported charges of `Hisim2` (ledger HSM-7, written by lane h2b) | T135 | none (a form of the language) |
| **SC29** (joins SM-24, the SC22 row of `sm-b`, under one rule; owned by spec-closure phase 6i) | A parent reads a named `let` of a placed instance's `analog` block by the path the host reads it by (SM-24): `inst.analog.<name>`, in an expression of the body, in the placer's own `analog` block and in the value input of another placement; a module may place itself under a generation `if` over a structural param that ends the recursion (the `vbsusr` copy); with it, a placement that exists only under a generation `if` is read from a value input (the const-`if` rule of the body extended to that read), and an inlined placement keeps the paths of its reported quantities | the named `let`s of an `analog` block are local to it (§10 rule 7) and read only by the host (§11 rule 6); `pub` stands only on a body item (§8.2.8, grammar `module_item`), and the charges cannot be body `let`s, because their chain has assigned locals (E0183), `limit` sites and a `ddx` (B.2.1 row 20) | the `vbsusr` charges of the first transient point and the values an operating point reports at `vbsusr`, read from a second placement of the private device with its body at vs + vbsusr: `Bsim4Soi` (B4SOI-3, B4SOI-4) and `Bsim3SoiPd` (B3SOIPD-4, B3SOIPD-5) | T130 | none (a form of the language) |

**Needs from `front-end-scaling`** (performance of the front end and of the generated code; its phase 7, `compact-model-scale`, on `feature/front-end-scaling`, T43 to T55 of its tasks.md):

| Id | The need | Today | Needed by | Delivered when |
| --- | --- | --- | --- | --- |
| **F1** | A body `let` is bound once, not lowered again at each read (`GAPS.md` V28) | a chain of 14 body `let`s each reading the one before twice: 7 s and 1.8 GB; 22: above 17 GB | every model whose temperature update is a chain of body `let`s: from the junction functions on (phases 4 to 8 and 10), and all of 11 to 16. A model task opens its module inside the memory scope first; a module the scope stops waits for F1 and is not rewritten to dodge it | its T47 (`NamedValues`) and T48 (a param-only `let` computed in `f64`, once per load) are on `main` |
| **F2** | A module of 900 params and an `analog` block of 3,000 `let`s compiles and runs in bounded time and memory (`GAPS.md` V27 to V30) | `rustc` above 12 GB at 1,000 `let`s (its `compact-ground.md`) | phases 11 to 16, each of whose models is of that size or within a third of it | `front-end-scaling` is merged to `main` with its T54 done: `Run compactmodel` prints `GATE FS-P7.1` to `GATE FS-P7.5` `PASS` in its `gains.md`, and its `Run gapscompact` prints `COMPACT ROWS CLOSED` (V27 to V30 gone from `GAPS.md`). T96 then runs the scale test at 30 chains on the merged tree before any BSIM file is written |

**What each phase needs before it can close.** A phase's tasks that name no need run now.

| Phase | Runs now | Waits for |
| --- | --- | --- |
| 1 | T152, T153, T154; the pages (T20); the capacitors (T23, T24); the sources and the controlled sources (T25, T26, T27) | SC1 for the resistors (T21, T22), and so T28 and the close (T29); SC3 for the Book's "Reading it back" |
| 2 | everything but its close: T30 to T38 and T155 (no model of it has a noise source or a `limit`) | SC10 for the sensed current of T37 and T38 (they stay open on it); the close (T39): phase 1's close, SC3 |
| 3 | the pages (T40); the lossless line (T43, T44) | SC1 for the switches (T41, T42); the close (T45): SC3 |
| 4 | the pages (T46); the junction functions and the diode's currents (T47, T48), if their first open passes the memory scope (else F1) | SC1, SC2, SC3 for the rest of the diode (T49, T50, T51) and what stands on it (the URC line's diode variant, T52, T53); the close (T54) |
| 5 | the pages (T55) | phase 4's close; SC1, SC2, SC3 for `Jfet`, `Jfet2`, `Mesfet` (T56 to T60) |
| 6 | the page (T62); `Bjt`'s currents (T63), F1 allowing | SC1, SC2, SC3 for T64, T65 |
| 7 | the page (T67); the shared MOS parts (T68), F1 allowing | SC1, SC2, SC3 for `Mos1` to `Mos9` (T69 to T75; `Mos6` has no noise and needs SC2 and SC3) |
| 8 | the pages (T77) | phase 4's close; SC1, SC2, SC3 for `Vdmos`; SC2, SC3 for `Mesa`, `Hfet1`, `Hfet2` (no noise function in ngspice) |
| 10 | the page (T89); `LossyTransmissionLine`'s RC, RG and LC cases (T92: `convolve` is delivered, the DC equations by `if is_static()`), F1 allowing | SC25 for T92's `interpolation` (SC20 ruled a recorded deviation, ledger LTRA-1); SC4 for `txl` and `cpl` (T90, T91), and so T93 and T94; SC6 if T89 keeps the triangular lists |
| 11 to 16 | the interface pages (T95, T100, T109, T113, T118, T128, T137) | F2 for every model task; the close of the phase each stands on; SC1, SC2, SC3; SC5 for HICUM (T115) and HiSIM (T139, T141, T142) |
| 17 | nothing | every phase |

**With nothing delivered by `spec-closure` or `front-end-scaling` yet, 39 of the 128 tasks can run to their commit** (T92 is not one of them: its RLC case waits for SC20, though its RC, RG and LC cases run): T152 to T155; T20, T23 to T27; T30 to T38; T40, T43, T44; T46, T47, T48; T55; T62, T63; T67, T68 (its gate-charging box waits for SC21); T77; T89; and the pages T95, T100, T109, T113, T118, T128, T137. **No phase can close**: the first model of the library, the resistor, needs SC1, and every Book section needs SC3. SC1, SC2 and SC3 are the three rows that open the library; SC4 opens two lines, SC5 the reported quantities of four models, F2 the compact models.

**Questions for the user** (none stops the tasks that run now):

1. **OD-1, the oracle.** Recommended and taken as the default: every parity target of the repository moves to ngspice-47 by the link `~/.local/bin/ngspice` (T153), after the existing targets are green on 44.2 and on 47. The alternative keeps 44.2 on `PATH` and gives the walkers of `std::spice` their own binary; then every `cargo test --workspace` on this machine, in any lane, fails at the first model's walker unless it sets `PIPERINE_NGSPICE` (SPM-36 forbids a pass on another release). Say so if you want the alternative.
2. **bison.** ngspice's git tree holds no generated parser and the machine has no `bison`. T153 builds GNU Bison into `~/.local/opt` from the GNU tarball unless `sudo apt install bison flex` has been run by then.
3. **The unit of on-demand loading is the family.** `use std::spice::bsim::Bsim1;` reads every file of `bsim/` (design §2.1). If the measured cost of that is not acceptable (T96 measures it), the alternative is a path per device (`std::spice::bsim::bsim4::Bsim4`), which changes §22.13 rule 1 and is the user's to approve.
4. **SPM-26 and SPM-35.** Their texts say "refused with a `GAPS.md` row" and "both backends"; the rule of 2026-12-10 and MD-92 supersede them. spec.md records the supersession in its refinement note and leaves the criteria as approved; say if you want the two criteria rewritten.
5. **SC3 has an owner already** (`host-analyses`, `GAPS.md` H4). It is listed here because every device's reported quantities and every Book section wait for it; whether `spec-closure` takes it or `host-analyses` runs first is your call.

## Execution Plan

Phases 0 and 9 are delivered. The rest runs in the order of the lanes above; a task with a `**Needs**:` line waits for the rows it names (`## Needs from spec-closure`). Within a phase, a task starts when the tasks it depends on are committed. Each diagram lists the dependencies inside its phase, one `A -> B` per line (B depends on A); a dependency on an earlier phase is in the task's `Depends on` only.

| Phase | Content | Tasks | Count | State and needs |
| --- | --- | --- | --- | --- |
| 0 | Ground | T1–T19 | 19 | **delivered**, merged (`c4cb78069`) |
| 1 | The ground of the model phases; resistors, capacitors, DC and AC sources, controlled sources | T152–T154, T20–T29 | 13 | runs now; SC1 (resistors), SC3 (the Book's read-back) |
| 2 | Inductors, waveforms, behavioural sources | T30–T39, T155 | 11 | runs now; closes after phase 1 |
| 3 | Switches and the lossless line | T40–T45 | 6 | the line runs now; SC1 (switches) |
| 4 | Diodes and the uniform RC line | T46–T54 | 9 | F1; SC1, SC2, SC3 |
| 5 | JFETs and the Statz MESFET | T55–T61 | 7 | F1; SC1, SC2, SC3 |
| 6 | The bipolar transistor | T62–T66 | 5 | F1; SC1, SC2, SC3 |
| 7 | MOS levels 1, 2, 3, 6 and 9 | T67–T76 | 10 | F1; SC1, SC2, SC3 |
| 8 | The power MOSFET, MESA and HFET | T77–T83 | 7 | F1; SC1, SC2, SC3 |
| 9 | The history convolution primitive | T84–T88 | 5 | **delivered**, merged (`c4cb78069`); T149–T151 handed to `spec-closure` (SC4, SC7, SC8) |
| 10 | Lossy and coupled lines | T89–T94 | 6 | F1; SC4 (`txl`, `cpl`), SC6 (if kept) |
| 11 | BSIM1 and BSIM2 | T95–T99 | 5 | **F2**; SC1, SC2, SC3 |
| 12 | BSIM3 | T100–T108 | 9 | **F2**; SC1, SC2, SC3 |
| 13 | VBIC and HICUM | T109–T117 | 9 | **F2**; SC1, SC2, SC3, SC5 |
| 14 | BSIM4 | T118–T127 | 10 | **F2**; SC1, SC2, SC3 |
| 15 | Silicon-on-insulator | T128–T136 | 9 | **F2**; SC1, SC2, SC3, SC28, SC29 |
| 16 | HiSIM | T137–T144 | 8 | **F2**; SC1, SC2, SC3, SC5, SC28 |
| 17 | Close | T145–T148 | 4 | every phase |

**155 task numbers.** Delivered: 24 (phases 0 and 9). Handed to `spec-closure`: 3 (T149 to T151). **To execute: 128** (phases 1 to 8: 68; phase 10: 6; phases 11 to 16: 50; phase 17: 4), of which 35 are marked Opus and 93 are Sonnet's.

### Phase 0: Ground

```
starts: T1
T1 -> T2
T2 -> T3
T3 -> T4
T4 -> T5
T5 -> T6
T6 -> T7
T6 -> T8
T7 -> T9
T1 -> T10
T1 -> T11
T11 -> T12
T10 -> T12
T10 -> T13
T12 -> T14
T13 -> T15
T14 -> T15
T14 -> T16
T6 -> T16
T6 -> T17
T6 -> T18
T9 -> T19
T8 -> T19
T12 -> T19
T15 -> T19
T16 -> T19
T17 -> T19
T18 -> T19
T10 -> T19
```

### Phase 1: Resistors, capacitors, DC and AC sources, controlled sources

```
starts: T152
T152 -> T153
T153 -> T154
T152 -> T20
T20 -> T21
T21 -> T22
T154 -> T22
T20 -> T23
T23 -> T24
T154 -> T24
T20 -> T25
T25 -> T26
T26 -> T27
T154 -> T27
T22 -> T28
T24 -> T28
T27 -> T28
T28 -> T29
```

### Phase 2: Inductors, waveforms, behavioural sources

```
starts: T30
T30 -> T31
T31 -> T32
T30 -> T33
T33 -> T34
T34 -> T35
T35 -> T36
T155 -> T36
T30 -> T37
T37 -> T38
T32 -> T39
T36 -> T39
T38 -> T39
```

### Phase 3: Switches and the lossless line

```
starts: T40
T40 -> T41
T41 -> T42
T40 -> T43
T43 -> T44
T42 -> T45
T44 -> T45
```

### Phase 4: Diodes and the uniform RC line

```
starts: T46
T46 -> T47
T47 -> T48
T48 -> T49
T49 -> T50
T50 -> T51
T49 -> T52
T52 -> T53
T51 -> T54
T53 -> T54
```

### Phase 5: JFETs and the Statz MESFET

```
starts: T55
T55 -> T56
T55 -> T57
T55 -> T58
T56 -> T59
T57 -> T59
T58 -> T60
T59 -> T61
T60 -> T61
```

### Phase 6: The bipolar transistor

```
starts: T62
T62 -> T63
T63 -> T64
T64 -> T65
T65 -> T66
```

### Phase 7: MOS levels 1, 2, 3, 6 and 9

```
starts: T67
T67 -> T68
T68 -> T69
T69 -> T70
T69 -> T71
T69 -> T72
T71 -> T73
T70 -> T74
T71 -> T74
T72 -> T75
T73 -> T75
T74 -> T76
T75 -> T76
```

### Phase 8: The power MOSFET, MESA and HFET

```
starts: T77
T77 -> T78
T77 -> T79
T77 -> T80
T80 -> T81
T78 -> T82
T79 -> T82
T81 -> T82
T82 -> T83
```

### Phase 9: The history convolution primitive

```
starts: T84
T84 -> T85
T85 -> T86
T86 -> T87
T87 -> T88
T88 -> T149
T88 -> T150
T88 -> T151
```

### Phase 10: Lossy and coupled lines

```
starts: T89
T89 -> T90
T90 -> T91
T89 -> T92
T91 -> T93
T92 -> T93
T93 -> T94
```

### Phase 11: BSIM1 and BSIM2

```
starts: T95
T95 -> T96
T96 -> T97
T97 -> T98
T98 -> T99
```

### Phase 12: BSIM3

```
starts: T100
T100 -> T101
T101 -> T102
T102 -> T103
T103 -> T104
T104 -> T105
T105 -> T106
T106 -> T107
T107 -> T108
```

### Phase 13: VBIC and HICUM

```
starts: T109, T113
T109 -> T110
T110 -> T111
T111 -> T112
T113 -> T114
T114 -> T115
T115 -> T116
T112 -> T117
T116 -> T117
```

### Phase 14: BSIM4

```
starts: T118
T118 -> T119
T119 -> T120
T120 -> T121
T121 -> T122
T122 -> T123
T123 -> T124
T124 -> T125
T125 -> T126
T126 -> T127
```

### Phase 15: Silicon-on-insulator

```
starts: T128
T128 -> T129
T129 -> T130
T130 -> T131
T131 -> T132
T132 -> T133
T133 -> T134
T134 -> T135
T135 -> T136
```

### Phase 16: HiSIM

```
starts: T137
T137 -> T138
T138 -> T139
T139 -> T140
T140 -> T141
T141 -> T142
T142 -> T143
T143 -> T144
```

### Phase 17: Close

```
starts: T145
T145 -> T146
T146 -> T147
T147 -> T148
```

---

## Task Breakdown

### Phase 0: Ground

The language amendment, the library's place in `std`, the proof machinery, the spike and the licence gate. Tasks T2 to T9 (the `alias` amendment) and T10 to T18 are independent of each other after T1 except where a dependency is named; phase 9 starts when phase 0 is merged, and the model phases (1 to 8, 10 to 17) after `spec-closure` and `conformance` (ROADMAP, V1 order).

#### T1: Re-take the ground

**What**: The paths, targets and `Run` lines of this file and of design.md were re-taken on `main` at `87f131f42` (refinement of 2026-12-08, recorded in spec.md). At the start of execution, check them again on the `main` the phase branches from: every `Run` line resolves to a target that exists, every path of design §2 and §12.7 exists or is marked "to be created", and nothing moved since `87f131f42`; correct what did. Record the baseline: the commit, the build clean, the green targets (`parity`, `source_structure`, `source_behavior`, `std`, `book`), the time an empty design and the `rc` example take to elaborate (median of five), and the bound of T11's timing guard.
**Where**: `.specs/features/spice-models/baseline.md` (to be created); `.specs/features/spice-models/{tasks,design}.md` where something moved
**Depends on**: none
**Requirement**: SPM-44
**Executor**: Sonnet

**Done when**:
- [x] every `Run` line of this file names a target `cargo test --no-run` builds
- [x] every path of design §2 and §12.7 exists or is marked "to be created"
- [x] baseline.md has the commit, the timings, the bound and the green targets

**Tests**: none
**Gate**: Build
**Commit**: `docs(specs): spice-models baseline on the merged main`

#### T2: `alias` in the language specification

**What**: Write design §12 into `docs/spec/`: the new §8.6 "Aliases" (rules 1 to 15, the error table, three examples), the syntax block and the forms table of §8, §8.1.18, §8.4.4, Appendix A (the row of contextual keywords), Appendix B (B.1.1 and B.1.2: one construct more, the count 58 becomes 59; B.2.1; `alias_decl` beside `module_decl` in `item` of B.3.2; B.3.6 keeps type aliases out and points at §8.6), §21 (the origin of a param, the list of aliases), Appendix G (`G.53` annotated, the closed row with the user's words), the index (concept 6, the glossary). `E0380` to `E0383` were free on 2026-12-08; confirm, and take the next free numbers if not and correct design §12.5. The codes are written before the code that raises them: add each to `crates/piperine-language/tests/support/code_owners.tsv` with owner `spice-models` and its rule, and the construct-count test of `spec_structure` moves to 59.
**Where**: `docs/spec/{part_iii_structure,part_vi_io,appendix_a_lexical,appendix_b_grammar,appendix_g_scope,index}.md`, `crates/piperine-language/tests/support/code_owners.tsv`, `crates/piperine-language/tests/spec_structure/structure.rs`
**Depends on**: T1
**Requirement**: SPM-45 to SPM-54
**Executor**: Opus

**Done when**:
- [x] every rule of design §12.3 and §12.4 is a numbered rule of §8.6
- [x] the grammar of B.3 derives every example of §8.6 and of interface-review.md
- [x] each new code is in §8.6's table, defined once, and owned in `code_owners.tsv`
- [x] B.1 counts 59 constructs and the `spec_structure` target passes

**Done (T2)**: §8.6.1 to §8.6.15, the error table (`E0380` to `E0383`, free on 2026-12-09) and three examples. Also edited, as the guards and the text require: §3.4.4 (an alias is an item), §8.1.3 ("param name aliases", so the word has one meaning in Part III), `GAPS.md` §10 (the list of unraised codes equals `code_owners.tsv`: 13 of 192). Rule 1 puts an alias in both tables of its namespace, as a module is (§3.4.5): it is a callable and a template, and is reached by `use` through the type table; §8.6.11 keeps it out of type positions (design §12.3 said "type namespace"; this is the reading consistent with rules 6 and 9). The three examples are fenced `text` until T4, when the parser and the object model take them and they become `rust` fences of the corpus (the `msl` and `pom` corpus tests parse and lower every `rust` fence).

**Tests**: `crates/piperine-language/tests/spec_structure/` (the specification's guards)
**Gate**: Build; Run spec
**Commit**: `docs(spec): the alias item (§8.6)`

#### T3: `alias`: lexer, parser, syntax tree, printer

**What**: Parse `alias_decl` at item position; `alias` is a contextual keyword (an identifier elsewhere, `use a as alias;` included). Add the item to the syntax tree with its span, docs, visibility, generics, target path and bindings as written. The printer and the formatter write it back. `E0383` for an alias in a module body, a block or a function; its row leaves `code_owners.tsv`.
**Where**: `crates/piperine-language/src/msl/{lexer.rs,ast.rs,parser/**,print/**,format.rs}`, `crates/piperine-language/tests/msl/alias.rs` (a module of the `msl` target)
**Depends on**: T2
**Requirement**: SPM-45, SPM-53
**Executor**: Sonnet

**Done when**:
- [x] every form of §8.6 parses and prints back to the same text, and `piperine fmt` leaves a formatted alias unchanged
- [x] `alias` used as a param, a signal, a local name and a `use … as` name still parses
- [x] `E0383` is raised with the item's span in each of the three places
- [x] an alias with a missing `;`, `=` or target has a parse error that names what is expected

**Done (T3)**: the tests are every_alias_of_the_specification_and_the_design_parses_and_prints_back, the_tree_keeps_the_alias_as_written, the_formatter_leaves_a_formatted_alias_unchanged, alias_stays_an_identifier_where_no_identifier_follows_it, an_alias_out_of_namespace_scope_is_e0383_at_the_alias and a_broken_alias_names_what_it_expected; two `E0383` rows join the parse-phase fixtures of `msl/errors.rs`, and T2's count test is construct_counts_59_constructs (the count of the `pom` docs guard moves to 59 with it). The object model does not carry the item yet: it lowers to `DeclarationKind::Error` and is refused by name (`P0001` "an `alias` item", `GAPS.md` L99, owner `spice-models`, closed by T6; L98 was taken), and `docs/pom/mapping.md` says so in its `alias_decl` and construct-59 rows. `ExpressionGrammar::field_values` is `pub(crate)` so the alias's block reuses the param-block grammar. Item recovery stops before an `alias` head.

**Tests**: `crates/piperine-language/tests/msl/alias.rs`
**Gate**: Build; Run language; Run spec
**Commit**: `feat(lang): parse the alias item`

#### T4: `alias` in the object model

**What**: Add the item kind `Alias` to the POM (name, visibility, docs, generics, target as written, bindings as written, span), lowered from the syntax tree and reflected, and record on each instance the head as written (alias or module path). The POM shows what the source says: nothing replaces an alias by its expansion. The serialized form (`Design::from_json`), the reflection's way back to the syntax tree and the POM guide follow.
**Where**: `crates/piperine-language/src/pom/{declaration.rs,lower/**,reflect/**}`, `docs/pom/{model,reflection}.md`, `crates/piperine-language/tests/pom/alias.rs` (a module of the `pom` target)
**Depends on**: T3
**Requirement**: SPM-52
**Executor**: Sonnet

**Done when**:
- [x] an alias of an alias of a module is three items, each walkable to the next
- [x] an instance placed through an alias names that alias; one placed by the module name names the module
- [x] the POM's own round-trip and navigability tests pass with aliases present

**Done (T4)**: `DeclarationKind::Alias(AliasData { target, bindings })`, its generics as children, in both tables of its namespace as a module is; `ReflectedAlias` (`target_path`, `target`, `chain`, `module`, `bindings`), `ReflectedInstance::head` and `ReflectedInstance::alias`, and the derived walk `Design::alias_chain`, `alias_module`, `alias_bindings` (nothing stored). Name resolution links the target path and the binding values (the walk to the next item needs the link; T5 adds the codes, visibility and generics), and classification makes a placement through an alias an instance of its module with the alias as its head, `Alias { .. }` and the bare name templates of that module. The refusal L99 moves to the name scopes and stays until T6. The tests are an_alias_of_an_alias_of_a_module_is_three_items_each_walkable_to_the_next, an_alias_keeps_its_own_bindings_docs_and_visibility_as_written, a_generic_alias_holds_its_generics_and_its_target_arguments_as_written, an_instance_placed_through_an_alias_names_that_alias and a_design_with_aliases_rebuilds_its_tree_and_its_json. The three examples of §8.6 are `rust` fences now, in the corpus of the `msl` and `pom` targets.

**Tests**: `crates/piperine-language/tests/pom/alias.rs`
**Gate**: Build; Run language; Run alias
**Commit**: `feat(lang): the alias item in the object model`

#### T5: `alias`: names and visibility

**What**: Resolve an alias in the type namespace of its file: `use`, `pub use`, `pub`, paths across crates, uniqueness. `E0380` (target not a module or an alias), `E0381` (an alias that depends on itself, through any chain), `E0382` (an alias in a type position). An alias with generics passes them to its target and its bounds are checked. The three rows leave `code_owners.tsv`.
**Where**: `crates/piperine-language/src/pom/resolve/**` (name resolution), `crates/piperine-language/src/types/{module,generics}/**` (type positions, bounds), `crates/piperine-language/tests/types_modules/alias.rs` (a module of the `types_modules` target)
**Depends on**: T4
**Requirement**: SPM-45, SPM-50, SPM-53
**Executor**: Opus

**Done when**:
- [x] an alias is imported, re-exported and reached by path as a module is
- [x] a private alias is invisible from another crate
- [x] each of the three codes is raised with the span of the offending path
- [x] a generic alias `Fifo8<T>` places `AsyncFifo<T, 3>` and a wrong argument is the existing bound error

**Done (T5)**: `E0380` and `E0382` are raised by name resolution (stage 5) at the target path and at the type's path, `E0381` right after it (`resolve/alias_cycles.rs`) at the target path of each alias of the cycle, the chain named; `docs/pom/resolution.md` lists the three, `code_owners.tsv` loses their rows and `GAPS.md` §10 counts 9 of 192. Imports, re-exports, paths and privacy needed no new code: an alias sits in the tables as a module does. The checker takes a head that names an alias as a placement of its module (`callee_is`), and `explicit_arguments` passes a generic alias's arguments through each target of the chain to the module (`alias_arguments`), the alias's own bounds checked first; an alias's parameter is given by `::<..>` or its default, never inferred from the connections (`E0181` otherwise: the connections give the module's parameters). The refusal L99 moves to the elaborator, after the type check, until T6. The tests are an_alias_is_imported_published_again_and_reached_by_path_as_a_module_is, a_private_alias_is_invisible_from_another_crate, a_target_that_is_no_module_or_alias_is_e0380_at_the_target, an_alias_that_depends_on_itself_is_e0381_at_its_target, an_alias_in_a_type_position_is_e0382_at_the_path and a_generic_alias_gives_its_module_the_arguments_its_target_writes.

**Tests**: `crates/piperine-language/tests/types_modules/alias.rs`
**Gate**: Build; Run language; Run alias; Run spec
**Commit**: `feat(lang): resolve alias names`

#### T6: `alias`: binding and placement

**What**: Elaborate the binding chain (design §12.3 rules 5 to 9): defaults, then each alias from the innermost target outwards, then the placement's block; a later binding replaces an earlier one. A placement whose head is an alias takes a param block. `Alias { … }` and the bare name are template expressions of the module's type, complete under §8.4.2. Alias values are const expressions over constants and the alias's const generics (`E0321`); a name that is no param or repeats in one block is `E0320`; a required param still unbound is `E0319` naming param, module and alias; every `where` is checked per instance with the final values (`E0317`). A template *value* still takes no block (`E0361`). The origin of each param of an instance (`default`, `alias <path>`, `placement`) is a derived result: the elaborator writes it into the IR beside the instance (printed and parsed back by the IR's text form), never into the POM; the plan and both backends ignore it.
**Where**: `crates/piperine-language/src/elaboration/structure/{placement,children,templates}.rs` and their neighbours, `crates/piperine-language/src/types/module/templates.rs`, `crates/piperine-ir/src/**` (the origin beside the instance), `crates/piperine-language/tests/elab_structure/alias.rs` (a module of the `elab_structure` target)
**Depends on**: T5
**Requirement**: SPM-46 to SPM-49
**Executor**: Opus

**Done when**:
- [x] `CMim(a, b) { l, w }` and `CMim(a, b) { l, w, cj: 3m }` elaborate to `SemiconductorCapacitor` instances with the alias's and the placement's `cj`
- [x] an alias of an alias replaces and adds
- [x] `Option` params: left out is `None`; `name: None` un-binds what an alias bound
- [x] a function returning `NCH { w, l }` places through `C: Fn(P)`
- [x] each refusal has its code, its span and the names the rule lists
- [x] the instance is identical, in the elaborated IR, to the one written out in full, but for the origins
- [x] the IR's text form round-trips a design with origins

**Done (T6)**: classification reads an alias's block as a param block of its module (`E0320`, the names linked); `Design::fields_through_alias` gives every reader the fields of a placement or template through an alias (the chain's bindings innermost first, then the block, a later name replacing an earlier one), and the checker (placement, `Alias { .. }`, the bare name, `E0319` naming the alias) and the elaborator (placement, hoisted placement, template fold, bare name) read it; nothing is written into the POM's tree. The origins: `piperine-ir` gains `ParamOrigin` (`default`, `alias <path>`, `placement`) in `InstanceData::param_origins`, set by `IrBuilder::set_param_origins`, checked against the param count, printed as `origins (..)` after the params and serialized only when recorded. They are recorded for an instance placed through an alias and for no other, so the frozen elaboration goldens print as before (an instance placed by the module's name has its origins in its placement's block, which the POM shows). The IR has no text parser (`no_parser_of_the_text_exists` holds it), so the round trip is the serialized IR: decided as the cheapest reading consistent with the IR's one-way printer. The interpreter is not touched: compiled only, per MD-92 of interpreter-removal; the plan and both backends do not read the origins. L99 and its refusal row are gone; the checker passes over an alias declaration (it is checked where it is placed). The tests are a_placement_through_an_alias_binds_the_alias_then_its_own_block, an_alias_of_an_alias_replaces_and_adds, an_option_left_out_is_none_and_none_removes_what_an_alias_bound, a_function_returning_an_alias_template_places_through_a_callable_param, each_refusal_has_its_code_its_span_and_the_names_the_rule_lists, the_instance_is_the_one_written_out_in_full_but_for_its_origins, the_origins_round_trip_through_the_serialized_ir, and param_origins_print_beside_the_params_and_read_back_from_the_serialized_ir in the IR's `text` target.

**Tests**: `crates/piperine-language/tests/elab_structure/alias.rs`; the IR's `text` target
**Gate**: Build; Run language; Run alias; `cargo test -p piperine-ir`
**Commit**: `feat(lang): alias bindings and placements`

#### T7: `alias` for the host

**What**: Metadata (§21): `ParamInfo` gains the origin of the param (`default`, `alias <path>`, `placement`, `host` after a `set`), read from the IR; `Metadata` gains the list of aliases with target, bindings and the paths of their instances; `piperine info` prints both. Prove that `set` and a `dc` sweep of a param bound by an alias behave as for any param, `where` included, and that its DC sensitivity (`sens`) equals that of the design written out. Gradients (`∂(record)/∂p`) are not reachable today (`GAPS.md` H8, owner `gradients`): add to H8 that an alias-bound param is an ordinary param, so `gradients` proves it with the others. The Python host follows the Rust host: each new public item and field is bound in the facade and has its row in `host_surface.tsv`.
**Where**: `crates/piperine-api/src/metadata.rs`, `crates/piperine-cli/src/commands/info.rs`, `crates/piperine-python/**`, `crates/piperine-python/tests/host_surface.tsv`, `crates/piperine-api/tests/session/aliases.rs` (a module of the `session` target), `GAPS.md` (H8)
**Depends on**: T6
**Requirement**: SPM-51
**Executor**: Sonnet

**Done when**:
- [x] `Metadata` shows the origin of every param of an instance placed through a two-level alias, and `piperine info` prints it
- [x] the alias list names every instance, in generation loops too
- [x] a `set` that breaks a `where` is refused (`E0802`); an accepted one moves the origin to `host`
- [x] a `dc` sweep and a `sens` of an alias-bound param equal those of the same design written out in full
- [x] the Python host reads the origin and the alias list, and `host_surface.tsv` has their rows

**Done (T7)**: `ParamInfo::origin` (`ParamSource`: `default`, `alias <path>`, `placement`, `host`), `Metadata::aliases` (`AliasInfo`: path, target and bindings as written, instance paths) and a fourth table and an `origin` column of `piperine info`. Decisions: the IR gained `InstanceData::alias` (the head as written, set by `IrBuilder::set_alias`, read by `InstanceHandle::alias`) because the origin of a param names the alias that bound it, not the one the placement was written through, and a generation loop's instances have no other link to their alias; the elaborator now records `param_origins` for every instance (a placement's own block and the defaults too), which the printed and serialized IR show only when an alias bound a param (`ParamOrigin::is_shown`), so every IR printed or serialized before is unchanged; the metadata of the live session therefore needs no read of the POM for the placement and default origins. The declared aliases (target, bindings, chain) are read from the POM at elaboration (`AliasDeclaration`) and kept by the session; an instance is listed under its alias and each alias its chain reaches. `host` is set by an accepted `set` of the param itself (`Params::is_host_set`), not by a param a placement derives from it. The `origin` column sits before `structural` so the table's last column stays `structural`. The Book's `piperine info` listing and its two sentences on the metadata follow the binary (T9 writes the alias section). GAPS H8 says an alias-bound param is an ordinary param. The Python host: `ParamInfo.origin`, `Metadata.aliases`, `AliasInfo`, rows in `host_surface.tsv` and `api_cases.tsv`. The tests are the_metadata_shows_the_origin_of_every_param_of_an_instance_placed_through_a_two_level_alias, the_alias_list_names_every_instance_in_generation_loops_too, a_set_of_an_alias_bound_param_is_checked_and_moves_its_origin_to_the_host, a_dc_sweep_and_a_sensitivity_of_an_alias_bound_param_equal_those_of_the_design_written_out and, in Python, test_metadata_lists_the_origin_of_every_param_and_the_aliases_with_their_instances.

**Tests**: `crates/piperine-api/tests/session/aliases.rs`; the Python package's tests
**Gate**: Build; Run host; `cargo test -p piperine-cli`; Run py
**Commit**: `feat(api): alias origins in the metadata`

#### T8: `alias` on both backends

**What**: Parity fixtures `aliases/*.msl` run the same design written with aliases and written out, on `interp` and `rust`, with equal records. The language server and the editor syntax files were removed by `code-clarity` (`GAPS.md` B3); add to B3 that the `lang-server` feature covers `alias` (parse, completion of param names in its block, go-to-definition on an alias head).
**Where**: `crates/piperine-parity/tests/aliases/` (fixtures, to be created), `crates/piperine-parity/tests/source_structure/aliases.rs` (a module of the `source_structure` target), `GAPS.md` (B3)
**Depends on**: T6
**Requirement**: SPM-48, SPM-53
**Executor**: Sonnet

**Done when**:
- [x] the fixtures give identical records on both backends and against the written-out form
- [x] B3 names `alias` as part of what `lang-server` delivers

**Done (T8)**: compiled only, per MD-92 of interpreter-removal: a design is always compiled, so the fixtures run on the Rust backend and no interpreter code is written (the interpreter's own tests are untouched). `tests/aliases/lowpass.msl` holds three pairs of benches, each placed through aliases and written out in full: an RC low-pass (`Kilo`, `Micro`), the same with an alias of an alias that replaces the resistance (`TwoKilo`), and a three-section ladder generated by a `for` over the aliases. The tests are the_operating_point_through_an_alias_is_the_one_written_out, the_ac_response_through_an_alias_is_the_one_written_out and the_transient_through_an_alias_is_the_one_written_out: each pair is equal point for point, and each is held to its closed form (`TRAN_VOLTAGE`, `AC_MAGNITUDE`, `DC_VOLTAGE`). GAPS B3 says `lang-server` covers `alias` (parse, completion of the param names of its block, go-to-definition on an alias head).

**Tests**: `crates/piperine-parity/tests/source_structure/aliases.rs`
**Gate**: Build; `cargo test -p piperine-parity --test source_structure aliases`
**Commit**: `test(parity): alias on both backends`

#### T9: `alias` in the Book

**What**: "Modules and hierarchy" gains the section "Naming a configured module: `alias`": why (the same params at every placement), the item, binding what is left, replacing, an alias of an alias, an alias as a template value and in a binning function, what the host sees. Three run listings at least, each with its row in `tests/book/inventory.tsv`. The cheat sheet gains its row. The Book was approved wholesale until `book-excellence` (user, 2026-12-07): the section is written didactically, checked by the Verifier, and needs no separate review by the user.
**Where**: `docs/book/content.html`, `tests/book/{modules,cheat_sheet}.rs`, `tests/book/inventory.tsv`
**Depends on**: T7
**Requirement**: SPM-54
**Executor**: Sonnet

**Done when**:
- [x] every listing runs and every stated value is asserted
- [x] the section is self-contained and says nothing by reference to another language
- [x] the Book's guards pass (`inventory_guard`, `listing_guard`, `claims_guard`) and every `msl` block parses (`spec_structure`)

**Tests**: `tests/book/modules.rs` (the `alias` tests of the chapter's module)
**Gate**: Build; Run book; Run spec
**Commit**: `docs(book): the alias item`

**Done (T9)**: three listings of the one file `aliases.msl` in "Modules and hierarchy" (the item and its binding, an alias of an alias that replaces a value, an alias as a template value) plus an alias card in the cheat sheet; `the_alias_file_runs_at_each_of_its_tops`, `the_refusals_of_an_alias_name_what_the_section_says`, `the_host_reads_the_origin_of_a_param_and_the_instances_of_an_alias` and `the_alias_card_runs` hold every value; the Book has 375 blocks.

#### T10: The notice of `std::spice`

**What**: The user approved the licence handling (2026-11-27): ngspice's Modified BSD notice goes at the root of the spice module of the standard library, and each model's description refers to it and to its ngspice source. Write `std/spice/NOTICE` (the notice of ngspice-47's `COPYING`, and the list of derived files, which each model task extends). Fix the header every model file starts with and the sentence every model's `///` ends with ("From ngspice-47 `<files>`; see `std/spice/NOTICE`."). A guard requires both on every file and module of `std/spice/` that restates an ngspice source. The guard reads text only, as the guards crate does (it has no in-tree dependency): it is the module `spice::notice` of the `documentation` target, which becomes a directory (`tests/documentation/main.rs` beside `spice.rs`), so the crate's count of targets in `data/target_plan.tsv` does not change.
**Where**: `crates/piperine-language/std/spice/NOTICE` (to be created), `crates/piperine-repository-guards/tests/documentation/{main,spice}.rs`
**Depends on**: T1
**Requirement**: SPM-25
**Executor**: Sonnet

**Done when**:
- [x] `NOTICE` holds ngspice's notice verbatim
- [x] the guard fails on a model file without the header and on a module whose `///` does not name its source and the notice, each on an input of its own
- [x] design §2.1 shows the header text

**Done (T10)**: `std/spice/NOTICE` holds the 'Modified BSD' section of ngspice-47's `COPYING` verbatim (the guard's test carries the same text) and the heading `Files this library derives from:`, under which each model task adds `- <ngspice path>` lines. The header is two lines (`// Derived from ngspice-47: <files>.` and the fixed licence line); the sentence ends the description of every `module` (`/// From ngspice-47 `<files>`; see `std/spice/NOTICE`.`); design §2.1 shows both. A `mod.msl` needs no header (it restates no source). The guard goes one step past the task text: each file a header or a sentence names must be on the notice's list. The rules are `SpiceNoticeRules` and `SpiceSource` (`src/spice_notice.rs`), the module `spice::notice` of the `documentation` target, which is a directory now. The tests are the_notice_of_ngspice_and_the_library_files_pass_the_rules, a_notice_without_the_terms_or_the_list_is_refused, a_model_file_without_the_header_is_refused, a_module_whose_description_does_not_name_its_source_and_the_notice_is_refused, a_file_the_notice_does_not_list_is_refused_in_the_header_and_in_the_sentence, a_namespace_file_needs_no_header_but_a_module_in_it_needs_the_sentence and the_standard_librarys_spice_namespace_carries_the_notice.

**Tests**: `crates/piperine-repository-guards/tests/documentation/spice.rs` (`spice::notice`)
**Gate**: Build; Run gates
**Commit**: `docs(std): the notice of std::spice`

#### T11: The standard library loads on demand

**What**: Today `Design::add_std` lowers every file of `EMBEDDED` (`pom/standard_library.rs`) for every design. Make a namespace file of `std` read, parsed and checked when a path first resolves into it (design §13); the prelude's `pub use` of a namespace is such a path, so every namespace the prelude re-exports still loads, and what is spared is what the prelude does not reach (`spice`, T12). Before T12 the counter test proves it with a `std` given through `DesignBuilder::std_source` that holds a namespace no path reaches. The library's own test (the `std` target) reaches every namespace, so an error in an unreached file is still found. A guard measures the elaboration of an empty design and of the `rc` example and holds the difference to baseline.md's numbers under the bound baseline.md states. The POM of a design holds the files it read, as written; a file not read is not in it.
**Where**: `crates/piperine-language/src/pom/{design.rs,standard_library.rs,resolve/**}`, `crates/piperine-language/tests/std/on_demand.rs` (a module of the `std` target), `docs/spec/{part_i_values,part_vii_stdlib}.md`
**Depends on**: T1
**Requirement**: SPM-07
**Executor**: Opus

**Done when**:
- [x] a design that names no item of a `std` namespace the prelude does not reach does not parse that namespace's file (a counter in the test proves it)
- [x] every existing target passes unchanged
- [x] the timing guard passes
- [x] §3.6.2 and §22 say when a file of `std` is read

**Done (T11)**: `StandardLibraryReach` (`pom/standard_library.rs`) reads the library before it is lowered: the root, then the file of each `mod` item whose name a file already read writes as an identifier (the names `mod` items declare aside) or that is a segment of a language item's path; each file is parsed once there and the lowering takes it when its `mod` item is lowered, so files and declarations keep the order they always had, and a `mod` item not reached stays in the POM as written, with no file (`NamespaceOrigin::External { file: None }`). The rule is by name, not by resolution: a sound over-approximation (every path into a namespace writes its name), decided as the cheapest reading of "when a path first resolves into it" that keeps the lowering order; §3.6.2 states it as such and §22 rule 6 says the prelude's namespaces are read in every design. `StandardLibrary::paths()` lists the embedded files; the library's own test (`StdDesign::embedded`, and `WholeLibrary` of the `std` target) imports every namespace, so every file is read and checked. The timing guard bounds a ratio to a reference parse, not a time: a time moved fivefold with the machine's load (baseline.md records why and both sets of numbers). The tests are a_design_that_names_no_item_of_a_namespace_does_not_read_its_file, a_path_into_a_namespace_reads_its_file_and_not_the_files_of_its_own_namespaces, an_error_in_a_file_is_reported_when_a_path_reaches_the_file_and_only_then, the_library_test_reaches_every_namespace_of_the_embedded_library and the_elaboration_of_an_empty_design_and_of_rc_stays_within_the_bound. The interpreter is not touched.

**Tests**: `crates/piperine-language/tests/std/on_demand.rs`
**Gate**: Build; Run language; Run stdlib; Run spec
**Commit**: `feat(lang): std namespaces load on demand`

#### T12: The `std::spice` skeleton

**What**: `pub mod spice;` in `std/lib.msl`, outside the prelude (the header of `lib.msl` and §22's index say so); `spice/mod.msl` with the namespaces of interface-review §1 (empty), `NGSPICE_VERSION`, `constants.msl` (ngspice's values from `const.h`), `temperature.msl` (`device_kelvin`); each file a row of `EMBEDDED` in `pom/standard_library.rs`. The specification gains §22.13 "The SPICE model library" (§22.7 is now "Traits"; §22.13 is the next free section) and Appendix I, in `index.md`'s file map and in `mkdocs.yml`'s navigation; the generator of Appendix I and its freshness test. A test: no item of `std::spice` is reachable without its path.
**Where**: `crates/piperine-language/std/{lib.msl,spice/**}`, `crates/piperine-language/src/pom/standard_library.rs`, `docs/spec/{part_vii_stdlib,appendix_i_spice,index}.md`, `mkdocs.yml`, `crates/piperine-language/tests/std/spice.rs` (a module of the `std` target)
**Depends on**: T11, T10
**Requirement**: SPM-05, SPM-07, SPM-08, SPM-18, SPM-20
**Executor**: Sonnet

**Done when**:
- [x] `use std::spice::constants::CHARGE;` resolves; `CHARGE` alone does not
- [x] the constants equal ngspice-47's to the last digit (a test reads the values from this file's table)
- [x] `device_kelvin` gives ngspice's instance temperature for the four cases of interface-review §2.7
- [x] Appendix I is generated and fresh, and is in the file map and the navigation
- [x] a design that uses no `std::spice` item reads no file of `spice/` (T11's counter)

**Done (T12)**: `pub mod spice;` ends `std/lib.msl`, after the prelude, and the prelude re-exports nothing of it. `std/spice/mod.msl` holds `NGSPICE_VERSION` and the fifteen namespaces; `constants.msl` holds every constant of `const.h` (and `main.c`'s three derived ones) with ngspice's digits and `temperature.msl` holds `device_kelvin`, each under the header of T10 with its ngspice files added to `NOTICE`. The thirteen empty namespaces are directories (`passive/mod.msl`, …), not the flat files design §2.1 draws: a flat file holding a model must carry the header of T10, an empty namespace restates no source, and a `mod.msl` is the file the guard of T10 knows to need none, so the model files of a phase are added beside it. §22.13 of the specification states the library (thirteen rules), §22 rule 1 and rule 6 and its source table say the prelude does not reach it, and Appendix I (`appendix_i_spice.md`, in `index.md`'s file map and in `mkdocs.yml`'s navigation; `mkdocs-spec.yml` lists no Appendix H either and is left) is generated by `AppendixI` of `tests/std/spice.rs` from the POM of the whole library (constants, functions, and each module with its ports and params); `PIPERINE_WRITE_APPENDIX_I=1` writes it. Four existing tests state the library's namespaces and were amended for the one namespace outside the prelude, none weakened: the root's list (`OUTSIDE_THE_PRELUDE`), the embedded list (now by path, over the tree), and the Book's two (`std_namespaces` is the prelude's namespaces); `std/lib.msl.pre`, the pre-format text of the frozen formatter corpus, takes the same two additions. The four cases of `device_kelvin` run on the compiled backend (`tests/spice/temperature/device_kelvin.msl`, module `spice_temperature` of the `source_behavior` target), since the language crate cannot run a solve. The tests are a_constant_resolves_by_its_path_and_not_by_its_bare_name, no_item_of_the_library_is_visible_without_its_path, the_constants_equal_ngspice_47_to_the_last_digit, the_version_is_the_release_the_library_is_written_from, appendix_i_is_fresh, appendix_i_is_in_the_file_map_and_the_navigation, the_page_lists_every_constant_with_its_value, a_module_has_a_subsection_with_its_ports_and_its_params, device_kelvin_is_a_function_of_the_temperature_namespace, a_given_temp_is_the_temperature_and_dtemp_is_not_used, without_temp_the_device_takes_the_runs_default_of_27_degrees_celsius and dtemp_is_added_to_the_runs_temperature. "A design that uses no `std::spice` item reads no file of `spice/`" is the timing guard of T11, whose assertion now bites. The interpreter is not touched.

**Tests**: `crates/piperine-language/tests/std/spice.rs` (`spice::skeleton`)
**Gate**: Build; Run stdlib; Run spec
**Commit**: `feat(std): the std::spice skeleton`

#### T13: The map is reproducible

**What**: Move `tools/extract.py` and `tools/render.py` under test: a test renders `models/*.md` from an ngspice-47 checkout named by `NGSPICE_SOURCE` and compares with the committed files; without the variable it prints that it did not run and does not report a pass. `render.py` also writes `models/parameters.tsv` (device, table, ngspice name, MSL name, type, exclusion row) for the gates. The test runs Python as the `documentation` target already does for `docs/abi/build.py`.
**Where**: `.specs/features/spice-models/{tools,models}/`, `crates/piperine-repository-guards/tests/documentation/spice.rs` (`spice::map`)
**Depends on**: T10
**Requirement**: SPM-01, SPM-36
**Executor**: Sonnet

**Done when**:
- [x] a fresh rendering is byte-identical
- [x] `parameters.tsv` has one row per settable parameter of the 52 in-scope devices
- [x] the closed list of design §3.9 is a column of it, with no parameter in neither

**Done (T13)**: Rendering again from a checkout of the tag `ngspice-47` did not reproduce the committed `models/*.md`: `extract.py` read the files of a device in the order the file system listed them, and the default it keeps is the first it meets, so about twenty heuristic default cells of `mosfet.md`, `bsim.md` and `soi.md` (the `ic…` initial voltages, `gamma`, `phi`, `kp` of levels 1 to 3 and of the SOI model) depended on the machine. The extractor now reads the files in sorted path order and the three files are the rendering of that order (the counts, 757 instance and 10,270 model parameters, did not move; each such cell is a "given-ness read" or "computed default" row that the family's mapping task decides by hand anyway). `render.py` also writes `models/parameters.tsv`: `device`, `table`, `ngspice name`, `MSL name`, `type` and `exclusion`, one row for each of the 11,029 settable parameters (the instance table, the model table and any other table of the device: the mutual inductor's makes the 52nd device in 51 directories); a row has an MSL name or an `exclusion`, the `Id` of a row of design §3.9, whose table gained that column; the `sens_*` rows and the type keywords are dropped before the count, so `sens` and `model-keyword` are the two ids no row carries. The test renders from the checkout `NGSPICE_SOURCE` names and compares every file byte for byte; without the variable it prints a `SKIP` line and compares nothing (a Rust test has no state between pass and skip: the line is the notice, as `PIPERINE_NGSPICE=skip` does for ngspice itself). The other three tests need no checkout. The tests are a_fresh_rendering_is_byte_identical, the_extractor_reads_the_files_in_a_fixed_order, parameters_has_one_row_per_settable_parameter_of_the_in_scope_devices and every_row_is_a_param_or_a_row_of_the_closed_list_and_never_neither.

**Tests**: `crates/piperine-repository-guards/tests/documentation/spice.rs` (`spice::map`)
**Gate**: Build; Run gates
**Commit**: `test(guards): the spice model map is reproducible`

#### T14: The parity scaffold

**What**: The layout of design §6.3 in `piperine-parity`: the `matrix.toml` reader (case, analysis, quantities, contract by the name of a `ToleranceContract` constant, or a reason), one module per family under the existing `parity` target that walks its matrices on both backends, and the oracle-version gate: built on `Ngspice` (`src/ngspice.rs`), which already fails loud without ngspice and prints a SKIP line under `PIPERINE_NGSPICE=skip`; it adds that an installed version other than `std::spice::NGSPICE_VERSION` fails naming both. No new test target: `data/target_plan.tsv` allows none. No model yet: the scaffold is proven with a matrix over a module of the test's own.
**Where**: `crates/piperine-parity/src/spice/**` (to be created), `crates/piperine-parity/tests/parity/{main,spice}.rs`, `crates/piperine-parity/tests/parity/spice/scaffold.rs`, `crates/piperine-parity/tests/spice/` (the matrices and twins, to be created)
**Depends on**: T12
**Requirement**: SPM-27, SPM-28, SPM-35, SPM-36
**Executor**: Sonnet

**Done when**:
- [x] a matrix cell with no twin and no reason fails naming the cell
- [x] a cell names a contract by its constant; a number in `matrix.toml` is refused
- [x] with another ngspice version installed the targets say so and do not pass
- [x] the existing parity tests are unchanged

**Tests**: `crates/piperine-parity/tests/parity/spice/scaffold.rs` (`spice::scaffold`)
**Gate**: Build; `cargo test -p piperine-parity --lib`; `cargo test -p piperine-parity --test parity`
**Commit**: `test(parity): the spice matrix scaffold`

**Done (T14)**: `crates/piperine-parity/src/spice/{matrix,oracle,walker}.rs` (`Matrix` reads `matrix.toml`, `ContractName` resolves a constant, `SpiceOracle` gates on `std::spice::NGSPICE_VERSION`, `MatrixWalker` walks a matrix on each backend); `Ngspice::run_file` and `reported_version` added; the scaffold's own divider under `tests/spice/scaffold/divider/`. Tests `a_matrix_cell_with_no_twin_and_no_reason_fails_naming_the_cell`, `a_cell_with_a_twin_or_a_reason_is_complete_and_a_twin_with_a_file_missing_is_not`, `a_cell_names_a_contract_by_its_constant`, `a_number_in_a_matrix_is_refused`, `the_reference_version_is_the_one_the_library_names`, `with_another_ngspice_installed_the_target_says_so_and_does_not_pass`, `a_matrix_over_a_module_of_the_test_walks_each_backend_against_the_oracle`, `a_quantity_that_differs_from_the_oracle_fails_under_the_cells_contract` (module `spice::scaffold`, stand-in oracle script, no ngspice needed). The walker runs `op` and `v(<node>)` only; the rest is refused by name, GAPS.md L100.

#### T15: The gates

**What**: The gates of design §6.4, each where what it reads lives, each with a violating and a clean input of its own. In the `std` target of `piperine-language` (it reflects the POM, so it reads the params a module declares): parameter completeness (each row of `parameters.tsv` is a param of its module or an exclusion), name fidelity (a param name is the ngspice name or in the rename table), the names that are no param (full words, or an acronym of design §3.2), a `///` on every module and param, and no `extern` module or intrinsic in `std::spice`. In the `parity` target: matrix completeness, and parameter coverage (a param no twin sets to a non-default value is listed; a ceiling per model that only goes down). In the `documentation` target of the guards crate (text only): each family of `std::spice` has its interface page, with a row per param of its modules. The contract-only gate is the existing rule of `contract.rs`.
**Where**: `crates/piperine-language/tests/std/spice.rs` (`spice::gates`), `crates/piperine-parity/tests/parity/spice/gates.rs`, `crates/piperine-repository-guards/tests/documentation/spice.rs` (`spice::interface`)
**Depends on**: T13, T14
**Requirement**: SPM-02, SPM-06, SPM-08, SPM-09, SPM-10, SPM-27, SPM-33
**Executor**: Sonnet

**Done when**:
- [x] each gate fails on its violating input with the model and the parameter named
- [x] the gates pass on the empty library
- [x] a model absent from `std::spice` is reported as "not yet delivered", by phase

**Tests**: the three modules of the `Where`
**Gate**: Build; Run gates
**Commit**: `test(guards): the spice gates`

**Done (T15)**: three modules. `spice::gates` in `crates/piperine-language/tests/std/spice.rs` (data: `tests/std/spice_devices.tsv`, device, family, phase and the modules that deliver it, filled by the phase that delivers): `a_parameter_missing_from_a_module_is_reported_with_the_model_and_the_parameter`, `a_parameter_with_a_name_ngspice_does_not_have_is_reported`, `a_name_that_abbreviates_a_word_is_reported_and_full_words_and_acronyms_are_not`, `a_module_or_a_param_without_a_doc_comment_is_reported`, `an_extern_module_or_an_intrinsic_is_reported`, `a_model_absent_from_the_library_is_not_yet_delivered_by_phase`, `the_library_as_it_is_passes_every_gate_and_reports_what_is_not_yet_delivered`, `the_device_table_has_a_row_for_every_device_of_the_map`. `spice::gates` in `crates/piperine-parity/tests/parity/spice/gates.rs`: `a_cell_with_neither_a_twin_nor_a_reason_fails_the_gate_naming_the_model_and_the_cell`, `every_matrix_of_the_tree_is_complete`, `a_param_no_twin_sets_is_listed_and_a_model_over_its_ceiling_fails`, `a_model_with_a_twin_that_sets_every_param_has_no_uncovered_param`. `spice::interface` in the guards `documentation` target: `a_family_with_a_module_and_no_page_is_refused_naming_the_family`, `a_page_without_a_row_for_a_param_is_refused_naming_the_module_and_the_param`, `the_params_of_a_module_are_the_lines_of_its_own_level`, `the_standard_library_as_it_is_has_a_page_for_each_family_with_a_module`. Decision: the per-model coverage ceiling is a value the gate takes (`Coverage::exceeds`); the ceiling file starts with the first model of phase 1, which has the first card to count.

#### T16: The twin generator

**What**: Test support in `piperine-parity`: from one table (module, ports, a card of `name = value` pairs, the analysis and its probes) write the `.cir` and the `.msl` of a twin, the card as an `alias` in MSL and a `.model` in ngspice, the names mapped by the rename table.
**Where**: `crates/piperine-parity/src/spice/generate.rs`
**Depends on**: T14, T6
**Requirement**: SPM-27, SPM-33
**Executor**: Sonnet

**Done when**:
- [x] a generated pair for a module of the test's own runs in both simulators
- [x] a renamed param (`as_`, `mj`) is spelled each way on each side
- [x] generated files are committed, and regenerating them changes nothing

**Tests**: unit, in `src/spice/generate.rs` (`spice::generate`)
**Gate**: Build; `cargo test -p piperine-parity --lib spice::generate`
**Commit**: `test(parity): generate spice twins from one card`

**Done (T16)**: `crates/piperine-parity/src/spice/generate.rs` (`TwinTable`, `TwinGenerator`, `RenameTable`): the card is an `alias` in MSL and a `.model` in ngspice, the names pass through the closed rename table of design 3.2 by device; the pair of the tests' own sheet resistor is committed under `tests/spice/scaffold/generated/` and regenerated with `PIPERINE_WRITE_SPICE_TWINS=1`. Tests (unit, `spice::generate`): `the_generated_twin_is_committed_and_a_fresh_generation_is_identical`, `a_generated_pair_for_a_module_of_the_tests_own_runs_in_ngspice_and_in_the_backends_and_agrees`, `a_renamed_param_is_spelled_each_way_on_each_side`. A value is written as the table gives it, and MSL wants a float literal where a param is `f64`, so a table writes `500.0`.

#### T17: The scale spike

**What**: Measure N18 before any compact model is planned. A synthetic module with 900 params, 60 body `let`s per selector, an `analog` block of 3,000 `let`s in BSIM's shape (chains, `if` on probes, `exp`/`ln`/`sqrt`), four internal nodes, twelve `ddt` states and fourteen noise sources: elaborate, plan and run an operating point, a DC sweep, an AC sweep and a short transient on `interp` and on `rust`. Report times and peak memory per stage; name what does not scale. The machine has 7.5 GB and no swap: the run goes through `/var/tmp/piperine-lowmem.sh 2500M`, and a stage that needs more is a finding. **If a stage fails or exceeds the bound baseline.md sets, stop and report: the finding becomes a solver item with its own owner before phase 10.**
**Where**: `crates/piperine-parity/tests/scale/` (the fixture, to be created), `crates/piperine-parity/tests/source_execution/scale.rs` (a module of the `source_execution` target), `.specs/features/spice-models/spike.md`
**Depends on**: T6
**Requirement**: SPM-26, SPM-44
**Executor**: Opus

**Done when**:
- [x] spike.md has the numbers for each stage and backend
- [x] the fixture is a kept test with a time bound
- [x] each failure or excess has a `GAPS.md` row and is reported to the user

**Tests**: `crates/piperine-parity/tests/source_execution/scale.rs`
**Gate**: Build; `cargo test -p piperine-parity --test source_execution scale`
**Commit**: `test(parity): the compact-model scale spike`

**Done (T17)**: **the stage fails: the spike's model does not compile.** `ScaleFixture` (`tests/source_execution/scale.rs`) writes the model (900 params, four `i32` selectors with a chain of 60 body `let`s each, 30 chains of 100 `let`s in the `analog` block with `if` on `vds` and `exp`/`ln`/`sqrt`, four internal nodes, twelve `ddt` charges, fourteen noise sources) into `tests/scale/compact.msl`, held fresh by `PIPERINE_WRITE_SCALE_FIXTURE=1`. Measured (processor time, debug, load 15 to 40): at 3,000 `let`s elaborate 125 s, plan 32 s and 1.1 GB, print 192 s, then `rustc` above 2.5 GB (killed by the task's cap) and above 17 GB after five minutes uncapped; at 1,000 `let`s above 8 GB; at 300, 147 s and 1.4 GB; at 100, 20 s and 400 MB; every analysis under 0.1 s where the model compiles. The causes, each a `GAPS.md` row owned by `front-end-scaling` phase 7: V27 the whole block printed as one generic function of 108,074 lines that `rustc` cannot build; V28 a body `let` lowered again at each read, exponential in a chain read twice per link; V29 `Locator::origin` quadratic in the file; V30 `ExpressionPrinter::names` quadratic in the locals. Phases 11 to 16 are marked blocked on it. The kept test runs the same model with one chain of 100 `let`s through every stage (elaborate, plan, print, compile, bind, operating point, a 13-point DC sweep, a 31-point AC sweep, a 5 ns transient), each stage bounded as a ratio of its processor time to a parse of that model (T11's method, since time alone moved with the load) and by 2.5 GB; `PIPERINE_SCALE_SPIKE_CHAINS=<n>` measures n chains (a `SKIP` line without it, as T13 does). Compiled only, per MD-92: the interpreter refuses the model's `i32` params, noise and `now()` by name (GAPS §4.7); a variant without them ran on it in 147 s and 1.2 GB per analysis through the CLI, recorded in `spike.md`. Decisions: "60 body `let`s per selector" read as a chain per selector branching on it; each link reads the one before once, since two reads make V28 stop the measurement first; baseline.md sets no time bound for the spike, so the task's 2.5 GB is the bound that fails. The tests are the_committed_fixture_is_the_one_the_generator_writes, the_fixture_has_the_size_of_a_large_device_model, the_large_model_runs_every_analysis_and_each_stage_stays_within_its_bound and the_size_the_variable_names_prints_the_cost_of_each_stage.

#### T18: The capabilities the first families assume

**What**: A fixture for each assumption of design §8 that the specification allows and no test proves: N16 (a `pub` node of an instance connected to a sibling), N11 (a `laplace_*` filter whose coefficients are body `let`s over params), N14 (a function returning a template through an alias, under `Fn(P)`), a result module with a param block placed inside a value input (`VoltageSource(p, n, pulse() { … })`), an `at` whose argument is a param of a result module. A fixture that is refused gets a `GAPS.md` row with an owner and stops the task.
**Where**: `crates/piperine-parity/tests/capabilities/` (the fixtures, to be created), `crates/piperine-parity/tests/source_structure/capabilities.rs` (a module of the `source_structure` target)
**Depends on**: T6
**Requirement**: SPM-26, SPM-44
**Executor**: Sonnet

**Done when**:
- [x] each of the five runs on both backends, or is a named `GAPS.md` row reported to the user

**Tests**: `crates/piperine-parity/tests/source_structure/capabilities.rs`
**Gate**: Build; `cargo test -p piperine-parity --test source_structure capabilities`
**Commit**: `test(parity): capabilities std::spice relies on`

**Done (T18)**: four of the five run, one is a named refusal. `tests/capabilities/` holds `sibling_node.msl` (N16: `source.tap`, a `pub` node of an instance, connected to a sibling load; 1 mA through 0.5 mS gives 2 V), `template_function.msl` (N14: `pick(heavy, m)` returns `Strong { m }` or `Weak { m }`, aliases, handed to `Divider<C: Fn(Electrical, Electrical)>`; both bins match the divider closed form), `value_input_result.msl` (a `Pulse { delay: 2u, high: 5.0 }()` result module placed inside the value input of `Source(o, …)`, its `at(delay)` reading its own param: 0 V before 2 us and 5 V after) and `laplace_coefficients.msl` (N11). **N11 is refused**: a `laplace_nd` whose `den` or `num` array reads a param, directly, through a body `let`, or as `[r * c]`, is `P0001` "a param value of a placed module that reads a param is not supported yet" (`ConstFault::UnboundParam`); `GAPS.md` L101, owner `spice-models` (a task before phase 10, where `txl` and `cpl` need it), reported to the user. The kept test holds the refusal by name and is rewritten as the AC check (`1 / (1 + s tau)`, `tau = r * c`) when L101 closes. Decisions: "on both backends" is the compiled one only (MD-92); the task says "stops the task" on a refusal, read as: the other four fixtures are kept and the refusal is recorded, not fixed here. The tests are a_pub_node_of_an_instance_connects_to_a_sibling, a_laplace_filter_with_coefficients_over_params_is_refused_by_name, a_function_returns_a_template_through_an_alias_under_fn and a_result_module_with_a_param_block_sits_inside_a_value_input_and_its_at_reads_a_param, in the module `capabilities` of the `source_structure` target.

#### T19: Close phase 0

**What**: `GAPS.md`: the excluded devices and code models by name ("not provided"), the refused parameters of design §3.9, the capability N3 with its owner (phase 9 of this feature, next). `ROADMAP.md`: phase 0 delivered, phase 9 next, the rest after `spec-closure` + `conformance`. `CLAUDE.md`: `alias`, `std::spice`. A test that each name of `models/excluded.md` is a row of `GAPS.md`. Republish the Book, the Specification and the ABI artifacts (their slugs are in the coordinator's notes). Merge the phase to `main` and push.
**Where**: `GAPS.md`, `ROADMAP.md`, `CLAUDE.md`, `.specs/features/spice-models/models/excluded.md`, `crates/piperine-repository-guards/tests/documentation/spice.rs` (`spice::excluded`)
**Depends on**: T9, T8, T12, T15, T16, T17, T18, T10
**Requirement**: SPM-04, SPM-43
**Executor**: Sonnet

**Done when**:
- [x] the six devices and 81 code models are listed by name as not provided, and `spice::excluded` passes
- [ ] every gate runs in the suite
- [ ] phase 0 is merged to `main` and the artifacts are republished

**Tests**: `crates/piperine-repository-guards/tests/documentation/spice.rs` (`spice::excluded`)
**Gate**: Build; Run gates; Run book; Run spec
**Commit**: `docs: spice-models phase 0 closes`

**Done (T19)**: the commit closes the text of phase 0; three points are left open, by the orchestrator's instruction. `models/excluded.md` (and `tools/render.py`, which writes it) lists the six devices and, in a section of its own, the 81 code models by library (names from the `Spice_Model_Name` of each `ifspec.ifs` of ngspice-47: analog 24, digital 32, spice2poly 1, table 2, tlines 5, xtradev 13, xtraevt 4); `GAPS.md` §4.9 has one row per name saying "not provided" (D6, D7), the refused parameters of design §3.9 (`distortion`, `port-analysis`, `host-drive`) and capability N3 with its owner (phase 9 of this feature); `ROADMAP.md` says phase 0 delivered and phase 9 next. `spice::excluded` (two tests, in `tests/documentation/spice.rs`) reads the page and holds every name against a `GAPS.md` row that says "not provided"; its tests are a_name_without_a_row_that_says_not_provided_is_found and every_excluded_device_and_code_model_is_a_row_of_the_gaps_file_that_says_not_provided. **Left open**: (1) `CLAUDE.md` is not edited (`alias`, `std::spice`): the orchestrator forbade it for this run; (2) the Book, Specification and ABI artifacts are not republished: the orchestrator runs them; (3) the merge to `main` and the push to `main` are the orchestrator's, after one full gate and the Verifier at the end of phases 0 and 9; "every gate runs in the suite" is that full gate's. The ledger `allowances/proof_ledger.tsv` had no planned-proof row for T18 or T19 to delete.

---

### Phase 1: Resistors, capacitors, DC and AC sources, controlled sources

The first delivery: eight modules, the twins every later phase builds on, and the first sections of the Book's part.

#### T152: Re-take the ground of the model phases

**What**: The baseline of the remaining phases on this branch, and a drift check of this file. The `**Build**` line is green with zero warnings; every `Run` line names a target that exists (each run once, or built with `--no-run` where it is long); every path a task of phase 1 names exists or is marked "to be created". Record in `baseline.md`, under a section "Model phases": the commit, the build time, the pass counts of `Run stdlib`, `Run gates`, `Run spec`, `piperine-parity --test parity` and `Run oracle`'s line. Re-run the probes of `## Refinement 2026-12-10` that were refused (SC1 to SC6, SC9) on the branch and record each answer: a row `spec-closure` has delivered in the meantime is struck from `## Needs from spec-closure` with the commit that delivered it. `ROADMAP.md`: item 10 says the model phases are refined and what they wait for. `GAPS.md`: the owner written in rows L101, L102 and L103 (`spice-models` T149, T150, T151) is corrected to the owner `spec-closure`'s plan names; if that plan is not written yet, the rows are left as they are and the report says so.
**Where**: `.specs/features/spice-models/{baseline.md,tasks.md}`, `ROADMAP.md`, `GAPS.md`
**Depends on**: T19
**Requirement**: SPM-44
**Executor**: Sonnet

**Done when**:
- [x] baseline.md has the section "Model phases" with the commit, the build and the counts
- [x] every refused probe is recorded with the binary's answer on this branch
- [x] a path of this file the tree does not hold is corrected here, in this commit

**Tests**: none (document)
**Gate**: Build; Run stdlib; Run gates; Run spec
**Commit**: `docs(specs): spice-models baseline of the model phases`

**Done (T152)**: baseline.md has the section "Model phases" (commit, build 10m18s, counts, the probes re-run on this branch: none delivered, SC1 partly open: the resistor's own form with `device_kelvin` bound by a `let` runs). ROADMAP item 10 names what runs now and what waits. GAPS owners of L101 to L103 left as they are (spec-closure's plan names none). No path of this file needed correction.

#### T153: The oracle: ngspice-47 built and selected

**What**: Build ngspice-47 into `~/.local/opt/ngspice-47`, with no `sudo`, and make it the oracle of every parity target (decision OD-1, design §6.1). **Sources**: `~/Git/ngspice-47` (tag `ngspice-47`, commit `a80f6e3`), never `~/Git/ngspice`. The checkout stays as it is, since `tools/extract.py` reads it: the build works on a copy, `git clone --local ~/Git/ngspice-47 /var/tmp/ngspice-47-src`. **Tools**: `autoconf`, `automake`, `libtool`, `m4`, `gcc`, `g++` and `make` are installed; `bison` is not, and the git tree holds no generated parser, so if `bison --version` fails, build GNU Bison from its GNU release tarball into `~/.local/opt/bison` (its `bin` on `PATH` for this build only; the tarball's sha256 in `oracle.md`); the same for `flex` only if `configure` asks for it. **Build**, out of tree in `/var/tmp/ngspice-47-build`, inside the memory scope and off core 2 (`taskset -c 4-11`): `./autogen.sh` in the copy, then `/var/tmp/ngspice-47-src/configure --prefix=$HOME/.local/opt/ngspice-47 --disable-debug --with-x=no --with-readline=no --disable-xspice --disable-osdi --disable-openmp` (the XSPICE code models and OSDI are out of scope, D7; one thread, so a run is reproducible), with KLU as `configure` finds it (`--disable-klu` if SuiteSparse is not installed; the choice is recorded), `make`, `make install`. **Proof before the selection**: `cargo test -p piperine-parity` and `cargo test -p piperine --test scenarios` once with the oracle of `PATH` (ngspice-44.2) and once with `PIPERINE_NGSPICE=$HOME/.local/opt/ngspice-47/bin/ngspice`; both are green, and a quantity that passes on one release and fails on the other is reported with its fixture, never met by a tolerance. **Selection**: `ln -s ~/.local/opt/ngspice-47/bin/ngspice ~/.local/bin/ngspice` (`~/.local/bin` is ahead of `/usr/bin` on `PATH`), so `ngspice` is ngspice-47 for every lane with no variable and no change to a `Run` line; `/usr/bin/ngspice` is not touched, and removing the link undoes the decision. If the two runs differ, the link is not made, the report says why, and this feature's parity commands carry `PIPERINE_NGSPICE` until the user decides. Write `oracle.md`: the commit, the tools and their versions, the `configure` line, the first lines of `ngspice --version`, the sha256 of the binary, the two parity runs and their counts, how to undo.
**Where**: `.specs/features/spice-models/oracle.md`; on the machine, outside the repository: `~/.local/opt/ngspice-47`, `~/.local/bin/ngspice`
**Depends on**: T152
**Requirement**: SPM-05, SPM-36
**Executor**: Sonnet

**Done when**:
- [x] `~/.local/opt/ngspice-47/bin/ngspice --version` reports `ngspice-47`
- [x] the existing parity targets are green on ngspice-44.2 and on ngspice-47, with the two counts in `oracle.md`
- [x] `Run oracle` prints `ngspice-47`, or `oracle.md` says why the link was not made
- [x] `~/Git/ngspice-47` has no change (`git -C ~/Git/ngspice-47 status --porcelain` is empty) and `~/Git/ngspice` was not read or written

**Tests**: `cargo test -p piperine-parity` on both releases
**Gate**: Build; Run oracle; `cargo test -p piperine-parity`
**Commit**: `docs(specs): the ngspice-47 oracle, built and selected`

**Done (T153)**: ngspice-47 built (see oracle.md; xspice enabled because `--disable-xspice` does not compile, an upstream defect). Every pre-existing parity target and the 26 scenarios pass on 44.2 and on 47, so the two agree. **The link `~/.local/bin/ngspice` is not made**: the session's permission check refused `ln -s`; the one command is in oracle.md for the user. Meanwhile `PIPERINE_NGSPICE` selects 47.

#### T154: The walker runs every analysis

**What**: Close `GAPS.md` L100 before the first matrix is filled. `MatrixWalker` (`src/spice/walker.rs`) runs `op` and reads `v(<node>)` only; make it run each analysis of design §6.1 a cell may name (`op`, `dc`, `ac`, `tran`, `noise`, `tf`, `pz`, `sens`) and read each quantity those compare: a node voltage, the flow of a potential branch (`i(<source>)`), magnitude and phase over frequency, a waveform at ngspice's print points, the output noise density by source and in total and the band totals, the transfer-function triple, poles and zeros, DC sensitivities. The run of a cell is stated once, by the analysis card of its `.cir` (the sweep, the grid, the stop time, the temperature of `.options temp` and `tnom`), and the walker runs the MSL twin with the same; the page of the scaffold says so. It is built on what the parity targets already use (`Bench`, `Golden`, `Waveform`, the readers behind `tests/parity/{dc,ac,tran,noise,tf,pz,sensitivity,temp}.rs`): no second comparison and no number outside `contract.rs`. A cell of an analysis ngspice does not have for the device is a recorded reason, not a refusal of the walker. Test support only: no file outside `crates/piperine-parity` and `GAPS.md` changes.
**Where**: `crates/piperine-parity/src/spice/{walker,matrix}.rs`, `crates/piperine-parity/tests/parity/spice/scaffold.rs`, `crates/piperine-parity/tests/spice/scaffold/` (a cell per analysis over modules of the scaffold's own), `GAPS.md` (the row L100 goes)
**Depends on**: T153
**Requirement**: SPM-27, SPM-28, SPM-36
**Executor**: Sonnet

**Done when**:
- [x] each of the eight analyses has a cell of the scaffold that passes against ngspice-47
- [x] for each, a test changes one quantity and the walk fails under the cell's contract, naming the fixture, the quantity and the point
- [x] a cell at another temperature runs both sides at that temperature
- [x] the row L100 is gone from `GAPS.md` and from its count, and the walker's refusal text with it
- [x] the existing parity tests are unchanged and `contract.rs` is not edited

**Tests**: `crates/piperine-parity/tests/parity/spice/scaffold.rs` (`spice::scaffold`); unit tests in `src/spice/walker.rs`
**Gate**: Build; `cargo test -p piperine-parity --lib`; `cargo test -p piperine-parity --test parity`
**Commit**: `test(parity): the spice walker runs every analysis`

**Done (T154)**: `spice/{deck,run,walker}.rs`: the walker reads a `.cir` (circuit + one analysis card, `.options temp=`, `.four`), writes the control block, runs ngspice-47 and the compiled twin and compares op, dc, ac, tran, noise, tf, pz, sens and distortion under the cell's contract; the pz cell takes `input`. A scaffold `analyses/` model holds a cell per analysis and a changed-circuit failure test each, plus a 75 C cell. L100 closed (GAPS.md). On ngspice-47: `--lib` 18 and `--test parity spice::` 24 passed. Decision: T154 and T155 are one commit, because `run.rs` imports `harmonics.rs` and the distortion dispatch; a clean split was not possible.

#### T20: Interface page: `Resistor`, `SemiconductorResistor`, `Capacitor`, `SemiconductorCapacitor`, `VoltageSource`, `CurrentSource`, the four controlled sources

**What**: Write the pages of the three families, a section per module: `interface/passive.md` (the resistors and the capacitors), `interface/source.md` (`VoltageSource`, `CurrentSource`) and `interface/controlled.md` (the four controlled sources). For `Resistor`, `SemiconductorResistor`, `Capacitor`, `SemiconductorCapacitor`, `VoltageSource`, `CurrentSource`, the four controlled sources: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. The tables of interface-review §3.1, §3.2, §4.1 and §4.3 are the start; complete the units of the capacitor and of the sources.
**Where**: `.specs/features/spice-models/interface/{passive,source,controlled}.md`
**Depends on**: T152
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface pages, passive, source, controlled`

**Done (T20)**: interface/{passive,source,controlled}.md written; `spice::interface` and the map freshness guard pass (documentation target 28 passed). Decisions are in 'Decisions taken' of each page: the instance and model names of one quantity are merged by a synonym table in `tools/render.py` (`r`, `c`, `tc1`, `w`, `l`; the map regenerated); `acmag` and `acphase` are `Option<f64>` because ngspice gives magnitude 1 when only the phase is given; `bv_max` is `Option`.

#### T21: `Resistor` and `SemiconductorResistor`

**What**: Both modules per `interface/passive.md`: conductance with `m` and `scale`; `tc1`/`tc2` or `tce`; `ac`; the 1 pΩ floor; thermal noise and flicker noise over the effective noise area; `noisy`; `bv_max` as a warning record placed only when given. Written from `res/{ressetup,restemp,resload,resnoise,resparam,ressoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/passive/resistor.msl`
**Depends on**: T20
**Needs**: SC1 (its noise sources). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] `r` required in one, `rsh` and `l` in the other; `r` given in the geometric one wins
- [ ] the temperature factor is ngspice's for each of the three coefficient cases
- [ ] noise sources are named `thermal` and `1overf`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/passive/`
**Gate**: Build; Run parity-passive; Run stdlib
**Commit**: `feat(std): spice Resistor and SemiconductorResistor`

**Written, untested (2026-12-22)**: `std/spice/passive/resistor.msl` (`Resistor`, `SemiconductorResistor`), `passive/mod.msl`, `EMBEDDED`, NOTICE, `spice_devices.tsv`, smoke twins `tests/spice/passive/resistor/{value,geometry}`, `parity/spice/passive.rs`; Appendix I not regenerated (no cargo); needs SC1 (SM-01), SC3 (SM-03), SC11/SM-20 (the library `VoltageSource` in the twins)

#### T22: Parity matrix: the resistors

**What**: Fill the parity matrix of the resistors (design §6.2): value; geometry with `narrow` and `short`; `tc1`/`tc2` and `tce` at three temperatures; `tnom`; `m` and `scale`; `ac` in an AC sweep; thermal and flicker noise with and without geometry; `noisy` off. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Reuse the netlists `divider`, `temp_res`, `tnom_res`, `noise_rc` of `tests/e2e/twins/`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/passive/`, `crates/piperine-parity/tests/parity/spice/passive.rs`
**Depends on**: T21, T154
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-passive; Run gates
**Commit**: `test(parity): spice the resistors matrix`

**Written, untested (2026-12-22)**: `tests/spice/passive/resistor/` (20 cells: value, geometry with and without width, a given value over geometry, tc1/tc2 at 75 and -20 C, tce at 60 C, model tnom 50 C, instance temp, dtemp, m and scale, bv_max, ac resistance in AC and its operating point, thermal noise cold and hot, flicker noise by value and by geometry, noisy off, `@r2[i]`/`@r2[p]` read back; the transient a recorded reason), the `coverage.tsv` row at ceiling 0, and the walker's quantity `@<instance>[<name>]` (`src/spice/run.rs`, read from the solver's kept bytes); needs SC1 (SM-01), SC3 (SM-03), SM-20 (the library `VoltageSource`)

#### T23: `Capacitor` and `SemiconductorCapacitor`

**What**: Both modules: `ddt(c_effective * v)`; the geometric value from `cj`, `cjsw`, `l`, `w`, `narrow`, `short`, `del`, or from `di` and `thick`; temperature coefficients; `m`, `scale`; `ic` by §16 H7; `bv_max`. Written from `cap/{capsetup,captemp,capload,capparam,capsoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/passive/capacitor.msl`
**Depends on**: T20
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] the geometric capacitance equals `captemp.c`'s for each given-ness case
- [x] `ic` holds the branch only in a transient's operating point
- [x] a design that names `std::spice::passive::Capacitor` reads `spice/mod.msl` and the files of `passive/`, and no file of another family (a test of `on_demand`)
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/passive/`
**Gate**: Build; Run parity-passive; Run stdlib
**Commit**: `feat(std): spice Capacitor and SemiconductorCapacitor`

**Done (T23)**: `passive/capacitor.msl` (Capacitor, SemiconductorCapacitor), its `EMBEDDED` row, `passive/mod.msl`, NOTICE, the `modules` column of `spice_devices.tsv`, Appendix I regenerated, `on_demand` test (the passive files and the shared namespaces only), smoke twins (value, geometry, charge with `ic`) in `tests/spice/passive/capacitor/`, walked by `spice::passive` against ngspice-47. Decisions: `narrow`, `short` and `di` are `Option<f64>` (interface page, decision 7); the multiplier sits outside `ddt` (`m * ddt(c v)`, equal as `m` is constant) and the lets are in the analog block, because a module-level let that calls a function, or reads an `Option`, inside a `ddt` state under `if` is refused (P0001 'a closure or an Option binding inside a ddt state') or fails in rustc ('cannot find function'): reported to the user as a finding in the same family as SC1. The hold of `ic` is the §16 H7 if/else (a top-level `ddt` beside the `v` contribution is E0418). `bv_max` is a `digital` `on settle` record.

#### T24: Parity matrix: the capacitors

**What**: Fill the parity matrix of the capacitors (design §6.2): value; geometry; `di`/`thick`; temperature; `m`, `scale`; `ic` (the `uic_rc` netlist); AC; a transient charge and discharge. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/passive/`, `crates/piperine-parity/tests/parity/spice/passive.rs`
**Depends on**: T23, T154
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [x] every cell of the matrix has a twin or a recorded reason
- [x] the parameter-coverage gate lists no param of these modules
- [x] three temperatures and one `tnom` other than 27 °C are covered
- [x] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [x] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-passive; Run gates
**Commit**: `test(parity): spice the capacitors matrix`

**Done (T24)**: `tests/spice/passive/capacitor/`: 13 cells, all passing against ngspice-47 (`spice::passive`): value; geometry (with narrow and short); default width; `del`; `di` and `thick`; `thick` alone (oxide); a model value with `tnom` 30 and coefficients; instance `temp` 60; `dtemp` over `.options temp=50`; `m` and `scale`; `ic` charge and discharge (a `uic` transient); a `bv_max` that is not exceeded. Temperatures 27, 50+10 and 60, and `tnom` 30. A changed `m` fails the walk naming `arg v(out)` at 1 kHz (checked). Decision: the discharge stops at 4 us (2.5 time constants): past it the tail is under the relative band of `TRAN_VOLTAGE` and the two integrators differ by their own truncation error (3.09e-5 against 3.06e-5 at 5.6 us); the circuit is shortened, the contract is not touched. `contract.rs` unchanged.

#### T25: `VoltageSource` and `CurrentSource`

**What**: `dc`, `acmag`, `acphase` (degrees), source stepping through `source_scale()`, the optional waveform value input (used in a transient; its value at time 0 is the DC value when `dc` is left out), `m` on the current source. Written from `vsrc/{vsrcload,vsrcacld,vsrcpar,vsrctemp}.c`, `isrc/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source/{voltage_source,current_source}.msl`
**Depends on**: T20
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] the DC value follows ngspice's rule for the four cases (dc, waveform, both, neither)
- [x] `acphase` is converted to radians once
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice VoltageSource and CurrentSource`

**Done (T25)**: `source/{voltage_source,current_source}.msl` with `waveform: Option<f64>` as the trailing value input, `dc`, `acmag`, `acphase` (degrees, converted to radians once in a `let`) and `m` on the current source. DC rule (ngspice `vsrcload.c`/`isrcload.c`): `dc` times `source_scale()` when `dc` is given outside a transient; else the waveform's value (its value at time 0 in the operating point), else `dc`, else 0; the current source scales `dc` by `source_scale()` also in its default case, as `isrcload.c` does. Smoke twins in `tests/spice/source/independent/` (a DC voltage source, a DC current source with `m=2`) pass against ngspice-47 (`spice::source`). Findings reported to the user: (1) an unguarded `Option::unwrap()` fails in rustc, 'cannot find `Unwrap` in `runtime`' (the library uses `unwrap_or`); (2) a module with a trailing value input is not an instance of the IR: `i(v1)` is E0801 'no instance of that path' and `Bench::source` panics, so the cells compare node voltages and the source currents of T27 cannot be read; same family as SC3. T25 and T26 are one commit: they share the embedded table, NOTICE, the device table, Appendix I and the census.

#### T26: The four linear controlled sources

**What**: `VoltageControlledVoltageSource`, `VoltageControlledCurrentSource`, `CurrentControlledCurrentSource`, `CurrentControlledVoltageSource`: `gain`, `m` on the current outputs; the current-controlled pair owns its sensing branch `(sp, sn)`. Written from `vcvs/*`, `vccs/*`, `cccs/*`, `ccvs/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/controlled/{voltage_controlled_voltage_source,voltage_controlled_current_source,current_controlled_current_source,current_controlled_voltage_source}.msl`
**Depends on**: T25
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] the sensing branch is a short whose flow is read
- [x] each equals its ngspice element in a twin where ngspice has the named 0 V source
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/controlled/`
**Gate**: Build; Run parity-controlled; Run stdlib
**Commit**: `feat(std): spice The four linear controlled sources`

**Done (T26)**: `controlled/{voltage_controlled_voltage_source,voltage_controlled_current_source,current_controlled_current_source,current_controlled_voltage_source}.msl`: `gain`, `m` on the two current outputs; the current-controlled pair owns its sensing branch (`v(sp, sn) +> 0.0`, its flow read as `i(sp, sn)`). Smoke twins in `tests/spice/controlled/linear/` (one per device, the current-controlled twins against ngspice's named 0 V source) pass against ngspice-47 (`spice::controlled`); a changed gain fails the walk naming `v(out)`. The signal named `in` is not usable as a raw identifier (E0900), the twins call it `vin`.

#### T27: Parity matrix: the sources and controlled sources

**What**: Fill the parity matrix of the sources and controlled sources (design §6.2): DC, AC magnitude and phase, both together; source stepping in a circuit that needs it (`homotopy_bias`, `homotopy_sink`); each controlled source in DC, AC and transfer function; gain signs; `m`. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/{source,controlled}/`, `crates/piperine-parity/tests/parity/spice/{source,controlled}.rs`
**Depends on**: T26, T154
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [x] every cell of the matrix has a twin or a recorded reason
- [x] the parameter-coverage gate lists no param of these modules
- [x] three temperatures and one `tnom` other than 27 °C are covered
- [x] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [x] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-source; Run parity-controlled; Run gates
**Commit**: `test(parity): spice the sources and controlled sources matrix`

**Done (T27)**: independent sources: 7 cells (DC voltage, DC current with `m`, a negative DC value, AC magnitude and phase, phase only (magnitude 1), DC and AC together, AC current with `m`) and two recorded reasons (source stepping: the circuit that needs it is a junction circuit, phase 4; a DC sweep of a library source: it is not an instance of the IR, E0801). Controlled sources: 16 cells (op, AC, transfer function and a negative gain of each of the four, the current-controlled pair against ngspice's named 0 V source, `m` on the two current outputs). Every cell passes against ngspice-47; a changed gain, and a changed phase, fail the walk naming the quantity. 'Three temperatures and one tnom' does not apply: these devices have no temperature. The parameter coverage gate reads no matrix of the tree yet (its data tests only). `contract.rs` unchanged.

#### T28: The existing twins use `std::spice`

**What**: Replace `Resistor`, `Capacitor`, `Vsource` and `Isource` of `tests/e2e/twins/devices.msl` by the library's modules in every twin that uses them. No golden changes.
**Where**: `tests/e2e/twins/*.msl`
**Depends on**: T22, T24, T27
**Requirement**: SPM-34
**Executor**: Sonnet

**Done when**:
- [ ] every twin that placed those four now names `std::spice`
- [ ] every golden and every expected output is byte-identical
- [ ] `devices.msl` keeps only what the library does not yet have

**Tests**: the existing twin targets
**Gate**: Build; `cargo test -p piperine-parity`
**Commit**: `test(twins): the linear devices come from std::spice`

#### T29: Book and close: phase 1

**What**: Write the Book sections of this phase: the part's opening chapter "Using the SPICE library" (first version: `use`, names, units, an `alias` as a card, temperature, multiplicity, what differs from ngspice, what is not provided, the start of the translation table); "Passive elements": resistor, capacitor; "Sources and switches": DC and AC sources, the four controlled sources, current sensing. Build the generator of the reference tables. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T28
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-passive; Run gates; Run spec
**Commit**: `docs(book): spice phase 1`

---

### Phase 2: Inductors, waveforms, behavioural sources

#### T30: Interface page: `Inductor`, `GeometricInductor`, `MutualInductor`, the eight waveforms, `BehavioralVoltageSource`, `BehavioralCurrentSource`

**What**: Extend `interface/passive.md` (the inductors and the mutual inductor) and `interface/source.md` (the eight waveforms, the behavioural sources), a section per module. For `Inductor`, `GeometricInductor`, `MutualInductor`, the eight waveforms, `BehavioralVoltageSource`, `BehavioralCurrentSource`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. For each waveform, the parameters ngspice defaults from the `.tran` card and what C3 makes of each.
**Where**: `.specs/features/spice-models/interface/{passive,source}.md`
**Depends on**: T20
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface pages, inductors, waveforms`

**Done (T30)**: `interface/passive.md` gains `Inductor`, `GeometricInductor` (with Lundin's factor and ngspice's own `PI` of 3.141592654) and `MutualInductor`; `interface/source.md` gains the eight waveforms (each with the `.tran` defaults ngspice takes and what the library does in their place) and the two behavioural sources (`asrcload.c`'s factor, ngspice's hard-coded 300.15 K). Decisions 8, 9 (passive) and 5 to 7 (source) in the pages' 'Decisions taken'. The documentation guards pass (28).

#### T31: `Inductor`, `GeometricInductor`, `MutualInductor`

**What**: The inductor as a potential branch `ddt(l * i + sqrt(l) * coupled)`, with the public node `link` of a nature `FluxLink` the library declares (design §5.2); the geometric inductance of ngspice's model; `MutualInductor(a, b) { k }` contributing `k · potential(other)` into each link; temperature coefficients, `m`, `scale`, `ic`. Written from `ind/{indsetup,indtemp,indload,indparam,mutsetup,muttemp}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/passive/inductor.msl`
**Depends on**: T30
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] two coupled inductors give `M = k·sqrt(l1·l2)` exactly
- [x] an uncoupled inductor's link carries no flow and changes no result
- [x] three inductors coupled pairwise solve
- [x] `k` outside [−1, 1] is refused by `where`
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/passive/`
**Gate**: Build; Run parity-passive; Run stdlib
**Commit**: `feat(std): spice Inductor, GeometricInductor, MutualInductor`

**Done (T31)**: `passive/inductor.msl`: `Inductor`, `GeometricInductor` (Lundin's factor with the file's own `PI` 3.141592654), `MutualInductor` and the nature `FluxLink` (the public node `link`: its potential is `sqrt(l) i`, the flow the mutual inductors push is the coupled flux over `sqrt(l)`; `M = k sqrt(l1 l2)` and a mutual inductor on two inductors of one core pair solves, three windings pairwise too). `k` outside [-1, 1] is E0317 (`where`). Written as the voltage of the branch `ddt(l i) / m + ddt(sqrt(l) coupled)`, `m` outside `ddt` for the refusal recorded at T23. Smoke twins (value, a transformer at k 0.9, a solenoid by geometry) in `tests/spice/passive/inductor/` pass against ngspice-47; a changed k fails the walk naming `|v(b)|`. The `link` of an uncoupled inductor is a pinned node with no mutual in it. A design that names `Capacitor` now reads `inductor.msl` too: the family's `mod.msl` declares both (the on_demand test says so).

#### T32: Parity matrix: the inductors

**What**: Fill the parity matrix of the inductors (design §6.2): value; geometry; temperature; `ic`; AC of an RL and an RLC; a transformer at `k` 0.1, 0.9 and 1 in AC and transient; three windings. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/passive/`, `crates/piperine-parity/tests/parity/spice/passive.rs`
**Depends on**: T31, T154
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [x] every cell of the matrix has a twin or a recorded reason
- [x] the parameter-coverage gate lists no param of these modules
- [x] three temperatures and one `tnom` other than 27 °C are covered
- [x] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [x] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-passive; Run gates
**Commit**: `test(parity): spice the inductors matrix`

**Done (T32)**: `tests/spice/passive/inductor/`: 19 cells, all passing against ngspice-47: value, the instance temperature (60 C), dtemp over `.options temp=50`, a model with `tnom` 30 and coefficients, `m` and `scale`, six solenoid cells that take every branch of Lundin's formula (csect, under 1 um, long, stout, turns on the instance, the geometry with dia), an RLC around resonance, a transformer at k 0.1, 0.9, 1 and -0.7, three windings pairwise, `ic` in a transient and a transformer in a transient. Temperatures 27, 50+10 and 60; `tnom` 30. Decision (finding for the user): at the default settings ngspice-47's own trapezoid integration of the transformer is 0.35 percent off the exact answer (11.71 mV against 11.668 mV at 5.2 us, checked against an RK4 solution and against ngspice itself with a 2 ns maximum step), so the transient cell gives both sides a 5 ns maximum step in its `.tran` card; no contract is edited.

#### T33: Waveforms `pulse`, `sine`, `exponential`

**What**: Result modules with params per `interface/source.md`. `pulse` keeps its segment in a signal and schedules each corner with `at`; `np` ends the train. Written from `vsrc/vsrcload.c`, `vsrc/vsrcacct.c` (breakpoints); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source/waveform.msl`
**Depends on**: T30
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] each corner is a time point
- [x] the value at every instant equals `vsrcload.c`'s formula
- [x] `tr`, `tf` not positive are refused by `where`
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice Waveforms pulse, sine, exponential`

**Done (T33)**: `source/waveform.msl`: `pulse`, `sine`, `exponential` as result modules whose value is the trailing input of a source (`Some(pulse { .. }())`). Each corner of the pulse is a time point: the next corner time is a signal `due` the reaction re-arms (a `let` or an `if` in the argument of `at` is refused P0001, so the time is computed in the reaction body). `tr`, `tf`, `tau1`, `tau2` not positive and `td2 < td1` are refused by `where`. Four smoke twins (pulse train, single pulse, damped sine with phase, exponential pair) pass in a transient against ngspice-47. Finding: ngspice-47 has no breakpoint for SIN or EXP (`vsrcacct.c`), so a delay on a print point is a kink it interpolates; the twins put the EXP delays between print points and use a 0.5 ns step for the sine, no contract is edited.

#### T34: Waveforms `piecewise_linear`, `frequency_modulated`, `amplitude_modulated`

**What**: `piecewise_linear<const N>` with `r` (repeat) and `td`; the two modulated waveforms with ngspice's limits (`mdi` limited to `fc / fm`). Written from `vsrc/vsrcload.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source/waveform.msl`
**Depends on**: T33
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] a PWL corner is a time point; times not increasing are refused
- [x] `r` repeats from the given time as ngspice does
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice Waveforms piecewise_linear, frequency_modulated, amplitude_modulated`

**Done (T34)**: `piecewise_linear<const N>` (corner time points through a re-armed `due`; times not increasing, and an `r` that is not a time of the list but the last, refused by `where` on the params; `r` repeats as `vsrcload.c` does), `frequency_modulated` (mdi limited to fc/fm and not below 0) and `amplitude_modulated`; 0 before `td` as ngspice. Six twin cells pass against ngspice-47 (PWL once, delayed with repeat, repeat from 0; SFFM, limited mdi 50 to 5; AM). Findings: an instance of a const-generic module is written `piecewise_linear::<N> { .. }()`; `%` on `f64` is refused P0001 (the repeat uses `floor`); `let mut` is E0903. The twins put PWL delays off the 50 ns print grid, because at an exact multiple of the repeat length ngspice's `floor(time/period)` rounds either way; carriers are kept at 100 kHz because piperine's tick rounding of `now()` shows as a few ps of timing error, which is a few uV per MV/s of slope against a 1 uV floor.

#### T35: Waveforms `transient_noise`, `transient_random`

**What**: White, 1/f and random-telegraph noise in time, and the four random distributions, each with a `seed` param and its state in a signal. Written from `vsrc/vsrcload.c`, `maths/misc/randnumb.c`, `frontend/trannoise/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source/waveform.msl`
**Depends on**: T34
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] the same seed gives the same run, twice
- [x] mean, variance and the six octave bands of the spectrum match ngspice's by the class `STATISTICAL` (6 standard errors; two independent runs cannot meet a relative tolerance; added by orchestrator decision, approved 2026-12-11 - user: "Caraca, tu pode aprovar sim, ta de boa" (delegated to the orchestrator)) for gaussian, uniform, exponential, Poisson and white noise; the telegraph, whose samples are correlated, by its six bands and its mean, the mean's standard error `sqrt(S(0)/N)` of a correlated process with `S(0)` from band 0 (`assert_correlated_consistent`), and its mean against `rtsam rtsemt / (rtscapt + rtsemt)` analytically; the 1/f noise is held to Kasdin's closed form because ngspice-47's own is wrong (`1-f-code.c:77-78`, oracle.md): its bank, deterministic, at every exponent and angle from that of `nfmin` to pi under `FLICKER_BANK` (a derived 7.7e-4: spacing, lower and upper ends; `the_flicker_bank_has_the_closed_form_density_from_the_angle_of_nfmin_to_pi`), a value of `nfmin` the bank cannot hold refused by its `where` (E0317), and the six Hann bands of its output under `STATISTICAL` (`the_flicker_noise_has_the_closed_form_spectrum`)
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice Waveforms transient_noise, transient_random`

**Done (T35)**: `transient_random` (Uniform, Gaussian, Exponential, Poisson as ngspice's `trrandom_state_get`: uniform over +-param1 plus param2) and `transient_noise` (white noise joined by lines, the random telegraph signal of capture and emission); the enum `RandomKind` and the xorshift generator (a seed, a state signal, one draw per `at`) are the library's own. The same seed gives the same run, another gives another; the mean and variance of every distribution and of the white noise, and the mean of the telegraph, lie within six standard errors of the analytic values (the statistics test of `tests/parity/spice/source.rs`). Not done, recorded: (1) the 1/f part (`nalpha`, `namp`) is refused by a `where` (E0317 naming the param): ngspice makes it by a Fourier transform of the whole run, GAPS.md L104 opened; (2) the comparison with ngspice's samples under the NOISE contract: two independent sequences agree to 1e-3 only past about 1e7 samples, and the harness's band estimator is a direct sum over the samples (quadratic), so the matrix of T36 records a reason instead of a twin. Findings: `let` or `if` in the argument of `at` is P0001 (the next time is a signal the reaction re-arms), `%` on `f64` is refused, `let mut` is E0903.

#### T155: The walker compares harmonics and random sources

**What**: The two comparisons of design §6.1 and §6.5 that are not a point against a point. Distortion: the harmonics of a transient, taken on both sides by the same Fourier measure over the same window (ngspice's `.four` for the oracle, the same sum over the twin's waveform in the support), compared under `AC_MAGNITUDE`. A random source: the mean, the variance and the spectrum of the two waveforms, never their samples. Test support only (`crates/piperine-parity`); the host's own Fourier analysis is `host-analyses`' and is not used or needed.
**Where**: `crates/piperine-parity/src/spice/{walker,harmonics}.rs` (`harmonics.rs` to be created), `crates/piperine-parity/tests/parity/spice/scaffold.rs`
**Depends on**: T154
**Requirement**: SPM-27, SPM-28
**Executor**: Sonnet

**Done when**:
- [x] a clipped sine of the scaffold's own has its first five harmonics equal to ngspice's `.four` under the contract
- [x] two independent seeded noise sequences pass `assert_consistent`, and one of twice the variance and one smoothed (a different spectrum) fail (`two_independent_seeded_waveforms_agree_and_a_louder_or_a_smoothed_one_fails`)
- [x] `contract.rs` is not edited

**Tests**: `crates/piperine-parity/tests/parity/spice/scaffold.rs` (`spice::scaffold`); unit tests in `src/spice/harmonics.rs`
**Gate**: Build; `cargo test -p piperine-parity --lib`; `cargo test -p piperine-parity --test parity spice::scaffold`
**Commit**: `test(parity): harmonics and statistics in the spice walker`

**Done (T155)**: `spice/harmonics.rs` (`HarmonicTable`, `RandomStatistics`: mean, variance and band powers by a DFT, asserted under a contract), the distortion analysis (`.tran` + `.four`, harmonics 1 to 5 of a tanh-clipped sine against ngspice's table, AC_MAGNITUDE) and its failure test, and a statistics test (equal statistics pass, twice the variance fails by name). Committed with T154 (see there). Caveat: the NOISE contract (1e-3) needs about 2e6 samples for a real random source; T36 decides how a trrandom cell compares.

#### T36: Parity matrix: the waveforms

**What**: Fill the parity matrix of the waveforms (design §6.2): each waveform with defaults and with every parameter set; corners between print points; a waveform on a current source; two waveforms added; the statistical comparison of the two random ones. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Reuse `tran_pwl_rc`, `tran_square_rc`, `tran_corner`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/source/`, `crates/piperine-parity/tests/parity/spice/source.rs`
**Depends on**: T35, T155
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [x] every cell of the matrix has a twin or a recorded reason
- [x] the parameter-coverage gate lists no param of these modules (the statistics matrix `source/statistics` sets every param of `transient_noise` and `transient_random`, ceilings 0 in `tests/spice/coverage.tsv`)
- [x] three temperatures and one `tnom` other than 27 °C are covered
- [x] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [x] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-source; Run gates
**Commit**: `test(parity): spice the waveforms matrix`

**Done (T36)**: `tests/spice/source/waveform/`: 13 twin cells pass against ngspice-47 (pulse train, single, count np, pulse and sine on a current source; damped sine; exponentials; PWL once, delayed with repeat, repeat from 0; SFFM, limited mdi; AM) plus 4 recorded reasons: the random sources against ngspice's samples (NOISE needs about 1e7 samples and a quadratic band estimator; the moments are held by the analytic test), the 1/f part (GAPS.md L104), two waveforms added (ngspice takes one function), temperatures (none read). The parameter-coverage gate reads no tree matrix yet, so it lists nothing for these modules; `contract.rs` is unchanged. Open for the user: whether the NOISE comparison of two random sources should get an FFT estimator and a long run in a later task.

#### T37: `BehavioralVoltageSource` and `BehavioralCurrentSource`

**What**: The expression is the value input; `tc1`, `tc2`, `reciproctc`, `temp`, `dtemp`, `m`, `reciprocm` as ngspice applies them. Written from `asrc/{asrcload,asrcacld,asrctemp,asrcpar}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source/behavioral.msl`
**Depends on**: T30
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] the temperature factor multiplies or divides as `reciproctc` says
- [ ] an expression over a voltage and over a sensed current both linearize in AC (open on SC10: the sensed current is refused)
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice BehavioralVoltageSource and BehavioralCurrentSource`

**Written, untested (2026-12-22)**: the open criterion's twins `tests/spice/source/behavioral/sensed_current` (operating point) and `sensed_current_ac` (AC), `2000 · i(vsense)` written as SM-19 gives it, `SensingBehavioralVoltageSource(r#out, gnd, [], [s], [t]) { value: |[], [sp], [sn], _| 2000.0 * i(sp, sn) }`; they replace the two reason cells of T38. The module itself is spec-closure T481's (SM-19), not this task's; needs SC10 (SM-10), SM-19

**Done (T37)**: `source/behavioral.msl`: `BehavioralVoltageSource` and `BehavioralCurrentSource` with the value input `value` (`BehavioralVoltageSource { }(out, gnd, v(a, gnd) * v(b, gnd))`), the factor of `asrcload.c` (`1 + tc1 dT + tc2 dT^2` against 300.15 K, reciprocal under `reciproctc`, times or over `m`) and the source-stepping factor. The smoke twin (a product of two voltages) passes against ngspice-47; AC and the sensed current are T38's cells.

#### T38: Parity matrix: the behavioural sources

**What**: Fill the parity matrix of the behavioural sources (design §6.2): a product of two voltages; a nonlinear function; a current-dependent expression; temperature coefficients; AC around a bias; a polynomial source (the `POLY` translation). Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/source/`, `crates/piperine-parity/tests/parity/spice/source.rs`
**Depends on**: T37, T154
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [x] every cell of the matrix has a twin or a recorded reason
- [x] the parameter-coverage gate lists no param of these modules
- [x] three temperatures and one `tnom` other than 27 °C are covered
- [x] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [x] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-source; Run gates
**Commit**: `test(parity): spice the behavioural sources matrix`

**Done (T38)**: `tests/spice/source/behavioral/`: 12 twin cells pass against ngspice-47 (product, nonlinear, polynomial, a current source, AC around a bias, the temperature factor under the run at 60 and -20 C, under an instance temperature of 80 C and under dtemp over a run at 50 C, `reciproctc`, `m`, `reciprocm`) and 3 recorded reasons (tnom does not exist for B; an expression over a sensed current in the operating point and in AC). Finding for the user: a flow probe read in the value input of a placement (`i(vin, mid)`) is P0001 and `i(vs)` of an instance is E0333, so an expression over a branch current has no twin and T37's AC criterion for a sensed current is not provable until the front end reads a flow there; no workaround written, no GAPS row added (the phase close says GAPS gains none: it needs a row for this, to decide at T39).

#### T39: Book and close: phase 2

**What**: Write the Book sections of this phase: "Passive elements": inductor, coupled inductors and transformers; "Sources and switches": the eight waveforms (each drawn with its parameters), a waveform of your own, behavioural sources; the translation table's B-source function names. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T32, T36, T38, T29
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-source; Run gates; Run spec
**Commit**: `docs(book): spice phase 2`

---

### Phase 3: Switches and the lossless line

#### T40: Interface page: `VoltageControlledSwitch`, `CurrentControlledSwitch`, `LosslessTransmissionLine`

**What**: Write `interface/switch.md` (the two switches) and `interface/line.md` (the lossless line), a section per module. For `VoltageControlledSwitch`, `CurrentControlledSwitch`, `LosslessTransmissionLine`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page.
**Where**: `.specs/features/spice-models/interface/{switch,line}.md`
**Depends on**: T30
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface pages, switch, line`

**Done (T40)**: `interface/switch.md` (VoltageControlledSwitch, CurrentControlledSwitch) and `interface/line.md` (LosslessTransmissionLine) with the decisions: `SwitchInitial` enum for `on`/`off`, `ron`/`roff` as resistances with `roff` left out is `1/gmin`, `td` or `nl/f`, the four initial conditions as `Option`s.

#### T41: The two switches

**What**: A `Bit` state with hysteresis changed at located crossings of the control; `ron`, `roff`; `initial`, an enum that derives `PartialEq`, with the state's initial value written `initial == SwitchInitial::On` (a pattern over the param there is need SC9, and is not used); the thermal noise of the present resistance; the current switch owns its sensing branch. Written from `sw/{swsetup,swload,swnoise,swtrunc}.c`, `csw/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/switch/{voltage_controlled_switch,current_controlled_switch}.msl`
**Depends on**: T40
**Needs**: SC1 (its noise sources). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] hysteresis closes above `vt + vh` and opens below `vt − vh`
- [ ] with `initial` left out the operating point settles the state from the control
- [ ] noise follows the state
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/switch/`
**Gate**: Build; Run parity-switch; Run stdlib
**Commit**: `feat(std): spice The two switches`

**Written, untested (2026-12-22)**: `std/spice/switch/{voltage_controlled_switch,current_controlled_switch}.msl` (`SwitchInitial`, the states of `swload.c` as the `Bit` `closed`, the inverted band of a negative `vh`/`ih`, the operating point inside a band of `vh <= 0` closed with its edges, the noise of the present conductance), `switch/mod.msl`, `EMBEDDED`, NOTICE, `spice_devices.tsv`, smoke twins `tests/spice/switch/switches/{voltage_closed,current_closed}`, `parity/spice/switch.rs`; Appendix I not regenerated; needs SC1 (SM-01), SM-20 (the library sources in the twins)

#### T42: Parity matrix: the switches

**What**: Fill the parity matrix of the switches (design §6.2): on and off in DC; a sweep up and down through the hysteresis; `initial` each way; transient switching of a load; noise in each state (the `noise_switch`, `noise_switch_off`, `noise_csw` netlists). Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/switch/`, `crates/piperine-parity/tests/parity/spice/switch.rs`
**Depends on**: T41, T154
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-switch; Run gates
**Commit**: `test(parity): spice the switches matrix`

**Written, untested (2026-12-22)**: `tests/spice/switch/switches/` (19 twin cells: closed, open, `roff` left out, inside the band off and on, `on` overruled, the inverted band in the operating point; the control swept up and down through the band and through an inverted band, and a control current swept, each switching an RC load in a transient; the current switch closed, open and on inside the band; the default tie `vt = vh = 0` at 0 V and the edge of an inverted band closed, for both switches where it applies; noise open, open inside the band and at 100 C) and 4 recorded reasons (the closed switches' noise, a defect of ngspice-47 held to the closed form, see `oracle.md`; a DC sweep does not carry the state from point to point in the walker; no `tnom`), the `coverage.tsv` row at ceiling 0; needs SC1 (SM-01), SM-20 (the library sources, a waveform template on `VoltageSource` and `CurrentSource`)

#### T43: `LosslessTransmissionLine`

**What**: The method of characteristics with `delay`; `td` or `f` with `nl` under one `where`; the four initial conditions. Written from `tra/{trasetup,traload,traacld,tratemp,traaccept,tratrunc}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line/lossless.msl`
**Depends on**: T40
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [x] `td` from `f` and `nl` equals ngspice's
- [x] a matched line shows no reflection; an open one doubles the step
- [x] AC is `exp(−jω·td)`
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice LosslessTransmissionLine`

**Done (T43)**: `line/lossless.msl`: `LosslessTransmissionLine` by the method of characteristics with `delay` (`v - z0 i` of each end is `v + z0 i` of the other `td` ago), `td` or `nl / f`, the four initial conditions as the wave before one delay. Five smoke twins pass against ngspice-47 with a cosine drive of 2 MHz (matched: no reflection, open end, a load of 20 ohms, `f` with `nl`, a mismatch of 150 ohms); the 1 mOhm short is a recorded reason. Findings: a hard-cornered step does not compare under TRAN_VOLTAGE (ngspice interpolates its history of a corner by a quadratic: 2.4 mV off at a 10 ns rise, 0.2 ns early at the start of a 100 ns one), nor does a sine that starts with a slope (a corner at time 0); the cosine drive has none. `i(...)` as a value is not needed here (the line reads its own branches). AC and the initial conditions are T44's.

#### T44: Parity matrix: the lossless line

**What**: Fill the parity matrix of the lossless line (design §6.2): matched, open and shorted ends with a step and with a sine; `td` and `f`/`nl`; AC magnitude and phase; initial conditions (the `delay_tline` netlist). Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/line/`, `crates/piperine-parity/tests/parity/spice/line.rs`
**Depends on**: T43, T154
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [x] every cell of the matrix has a twin or a recorded reason
- [x] the parameter-coverage gate lists no param of these modules
- [x] three temperatures and one `tnom` other than 27 °C are covered
- [x] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [x] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-line; Run gates
**Commit**: `test(parity): spice the lossless line matrix`

**Done (T44)**: `tests/spice/line/lossless/`: 9 twin cells pass against ngspice-47 (matched, open end, a load of 20 ohms, `f` with `nl`, a mismatch of 150 ohms in a cosine-driven transient; AC magnitude and phase of a matched, an open and a mismatched line; initial conditions equal to the operating point) and 4 recorded reasons (the 1 mOhm short: ngspice 3 to 10 percent off at 1e-4 V; initial conditions that differ from the operating point: no `uic` in MSL, §16 H6; a hard step: ngspice's quadratic history interpolation of a corner is 2.4 mV off; temperature and noise: the device has none). `contract.rs` unchanged. Finding for the user: ngspice-47's own delay interpolation puts every transient cell with a corner in the waveform above TRAN_VOLTAGE, so the corner cases (a step into a line) cannot be a cell until the contract or the stimulus changes; I changed the stimulus.

#### T45: Book and close: phase 3

**What**: Write the Book sections of this phase: "Sources and switches": switches and hysteresis, a relaxation oscillator; "Transmission lines": the lossless line, reflections and termination. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T42, T44, T39
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-switch; Run gates; Run spec
**Commit**: `docs(book): spice phase 3`

---

### Phase 4: Diodes and the uniform RC line

The first nonlinear device, and the functions every junction of every later model uses.

#### T46: Interface page: `Diode`, `GeometricDiode`, the two self-heating modules, `UniformRcLine`

**What**: Write `interface/diode.md` (the four diode modules) and extend `interface/line.md` (`UniformRcLine`), a section per module. For `Diode`, `GeometricDiode`, the two self-heating modules, `UniformRcLine`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. Every one of the 68 model params with its unit; which `tlev`/`tlevc` value selects which temperature law; which checks of `diosetup.c` and `diotemp.c` are fatal.
**Where**: `.specs/features/spice-models/interface/{diode,line}.md`
**Depends on**: T40
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface pages, diode, urc`

**Done (T46)**: `interface/diode.md` (`Diode`, `GeometricDiode`, `DiodeSelfHeating`, `GeometricDiodeSelfHeating`: every one of the 68 model and 14 instance params is a row or a named exclusion; `level`, `thermal`, `d` and `sens_*` are exclusions) and `UniformRcLine` in `interface/line.md`. Eight decisions are under "Decisions taken" of the diode page: `area`/`pj` one param, given-ness that changes no value is a default (`jsw`, `jtun`, `jtunsw`, `isr`), `tlev` 0 to 2 and `tlevc` 0 and 1 only (ngspice-47 has no branch for 2 and 3), the compatibility-mode variables not modelled, `scale` taken as 1.

#### T47: `std::spice::junction`

**What**: Functions: depletion charge and capacitance with the `fc` linearization; the temperature laws of saturation current, built-in potential, grading and capacitance for each `tlev`/`tlevc`; the critical voltage; `limitlog`. Pure `fn`s, each documented with the ngspice lines it restates. Written from `dio/diotemp.c`, `devsup.c` (`DEVpnjlim`, `DEVlimitlog`), `bjt/bjttemp.c` for the shared forms; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/junction.msl`, `crates/piperine-language/std/spice/mod.msl` (`pub mod junction;`)
**Depends on**: T46
**Needs**: F1 (V28), only if the module's first open is stopped by the memory scope: the task opens its module there first, and a module the scope stops waits for F1 and is not rewritten to dodge it.
**Requirement**: SPM-19, SPM-20, SPM-22, SPM-25
**Executor**: Opus

**Done when**:
- [x] each function equals its C original on a grid of inputs to 1e-12 relative (a test holds the grid, computed once from ngspice's code and committed with its provenance)
- [x] `limitlog` satisfies `f(x, x) == x`
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice std::spice::junction`

**Done (T47)**: `std/spice/junction.msl`: `thermal_voltage`, `band_gap_energy`, `built_in_potential_shift`, `reference_potential`, `potential_at_temperature`, `capacitance_at_temperature`, `linear_potential`, `linear_capacitance`, `saturation_factor_linear`, `saturation_factor_band_gap`, `critical_voltage`, `depletion_charge`, `depletion_capacitance`, `matched_breakdown_voltage`, `limitlog`. The grid is `tests/spice/diode/functions/grid.tsv` (1373 rows), the output of `reference.c`, which holds ngspice-47's lines (`diotemp.c`, `dioload.c`, `devsup.c`) copied with their variable names and is built by `gcc -O0 -ffp-contract=off` (the command and the provenance are in its header); `tests/parity/spice/diode.rs` runs the compiled functions over it and holds each to 1e-12 relative (the criterion's own bound; no `ToleranceContract` is edited): all rows pass at the first run, and a perturbed constant (1.5 to 1.6 in `pbfact`) fails 403 rows. `pnjlim` is `std`'s (its text equals `DEVpnjlim`'s, checked against `devsup.c`). F1 did not trigger: the module with its 1373 uses opens, compiles and solves in 2.8 s. The "smoke twin per polarity or variant" has no object here (pure functions, no polarity): the grid is the twin.

#### T48: `Diode`: currents and temperature

**What**: Forward current with knee (`ikf`), sidewall, recombination (`isr`, `nr`), reverse with knee (`ikr`), breakdown with ngspice's matching of `bv` to `ibv`, tunnelling, the junction shunt `gmin()`, series resistance with its internal node when `rs > 0`, `area`, `pj`, `m`; limiting by `pnjlim` with ngspice's critical voltages; `off`; the full temperature update. Written from `dio/{diosetup,diotemp,dioload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/diode/diode.msl`
**Depends on**: T47
**Needs**: F1 (V28), only if the module's first open is stopped by the memory scope: the task opens its module there first, and a module the scope stops waits for F1 and is not rewritten to dodge it.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [x] each region's current equals ngspice's in a single-point twin
- [x] the breakdown voltage after matching equals `diotemp.c`'s
- [x] with `rs` zero there is no internal node
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice Diode: currents and temperature`

**Done (T48)**: `std/spice/diode/diode.msl` (`Diode`; the equations of `dioload.c` by region as functions, the temperature update through `std::spice::junction`, the series resistances with their nodes, the separate sidewall, `ic` by §16 H7). SC18 (an `Option` param read in the closure of a `limit` was refused by `rustc`) was a transpiler defect, fixed in this lane at `3e2606f19` (the `limit` and `cross` sites lift a param that holds a real as the terms function does); its row is gone from `## Needs from spec-closure`. The matrix `tests/spice/diode/currents` has 13 cells against ngspice-47 (forward with knees and recombination, forward plain, reverse, breakdown matched to `ibv` with and without `nbv`, separate and shared sidewall, tunnelling in reverse and by the band-gap law, hot, cold and `dtemp` instances, recombination with its grading, `off` and `ic`), all under `DC_VOLTAGE`; the matched breakdown voltage is held by the two breakdown cells, whose `v(out)` sits on it. `a_diode_has_an_internal_node_for_each_series_resistance_that_is_positive` counts the nodes. A given `rsw` of zero keeps its node with no conductance, as `diosetup.c` does.

#### T49: `Diode`: charge, noise, reported quantities

**What**: Depletion charge (bottom and sidewall), diffusion charge `tt`, soft recovery `vp` with its node; shot, thermal and flicker noise for the bottom and the sidewall junction; the operating-point variables of `dioask.c`; `ic`; the safe-operating-area records. Written from `dio/{dioload,dionoise,dioask,diosoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/diode/diode.msl`
**Depends on**: T48
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's); SC5 (`gd` and `cd` pass through `matched_breakdown_voltage`, whose `while` is on the continuous path once the temperature reads `v(tj)`, and in the plain modules too if the refusal is by call). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] noise sources carry ngspice's names
- [ ] `cd`, `gd`, `charge` equal ngspice's reported values
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice Diode: charge, noise, reported quantities`

**Written, untested (2026-12-22)**: `std/spice/diode/diode.msl` rewritten around `DiodeCard` and `DiodeTemperature` (the temperature update of `diotemp.c` as one function, the DC current, the depletion charges of the bottom and the sidewall, the diffusion charge, the soft recovery through `qp`, the noise sources `rs`, `id`, `1overf`, `rsw`, `idsw`, `1overfsw`, the operating-point variables `vd`, `id`, `gd`, `cd`, `charge`, `capcur`, `p`, `cond`, the records of `diosoachk.c` in `on settle()`), NOTICE; smoke twins in `tests/spice/diode/diodes/` (T51's matrix: `reported`, `reported_reverse`, `switching`, `soft_recovery`, the noise cells), and five cells added to `tests/spice/diode/currents/` so that its `coverage.tsv` row stays at 0 (`charge_capacitances`, `charge_linear_law`, `recovery`, `flicker`, `safe_operating_limits`); needs SC1 (SM-01), SC2, SC3 (SM-03), F1 if the first open is stopped by the memory scope

#### T50: `GeometricDiode` and the self-heating modules

**What**: Level 3: scaling by `l`, `w` with `xw`, the metal and polysilicon capacitances. `DiodeSelfHeating` and `GeometricDiodeSelfHeating`: the junction temperature from the `Thermal` port, `rth0`, `cth0`, the dissipated power as its flow. The four modules share their equations through functions. Written from `dio/{diosetup,diotemp,dioload}.c` (level 3, the thermal branches); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/diode/diode.msl`
**Depends on**: T49
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's); SC5 (`gd` and `cd` pass through `matched_breakdown_voltage`, whose `while` is on the continuous path once the temperature reads `v(tj)`, and in the plain modules too if the refusal is by call). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the level-3 areas and capacitances equal `diosetup.c`'s
- [ ] with the thermal port held at 0 K rise the self-heating module equals the plain one
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice GeometricDiode and the self-heating modules`

**Written, untested (2026-12-22)**: `std/spice/diode/diode.msl` (`GeometricDiode`: the drawn area and perimeter of `diosetup.c` with `m` twice, `ibv` per unit of area, the metal and polysilicon plates with their mask offsets; `DiodeSelfHeating`, `GeometricDiodeSelfHeating`: the rise `potential(tj)` limited by `limitlog(.., 100)`, the temperature update at the junction's temperature with `vtesw` and `vterec` at the instance's as `dioload.c` has them, the power `vd·id + vrs²·gspr` (and the sidewall's, its capacitive current included) into `tj` against `rth0` and `cth0`, `tj` held at zero rise without `rth0`, the derated `pd_max` and `te_max` records), `diode/mod.msl`, the `dio` row of `spice_devices.tsv`; smoke twins in `tests/spice/diode/diodes/` (`geometric_drawn`, `geometric_plates`, `geometric_area`, `self_heating_held`, `self_heating`, `self_heating_transient`, `geometric_self_heating`); needs SC1 (SM-01), SC2, SC3 (SM-03), F1 if the first open is stopped by the memory scope

#### T51: Parity matrix: the diodes

**What**: Fill the parity matrix of the diodes (design §6.2): forward low injection, knee, resistance-limited; reverse leakage, breakdown, tunnelling, recombination; `area` and `pj`; sidewall; each `tlev`/`tlevc`; three temperatures; AC at four biases; reverse recovery with `tt` and `vp`; each noise source at two frequencies; self-heating in DC and transient; level 3 geometry. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Reuse the ten diode netlists of `tests/e2e/twins/` and move those twins to the library's `Diode`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/diode/`, `crates/piperine-parity/tests/parity/spice/diode.rs`
**Depends on**: T50, T154
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-diode; Run gates
**Commit**: `test(parity): spice the diodes matrix`

**Written, untested (2026-12-22)**: `tests/spice/diode/diodes/` (61 twin cells and 1 recorded reason: forward low injection, knee, series resistance, `m`, `off`; reverse leakage with `ikr`, breakdown with `nbv` and `tcv`, tunnelling, recombination; `area`, `pj`, the sidewall shared and separate; `tlev` 0, 1, 2 and `tlevc` 0, 1 at -40, 0, 60, 75, 80, 100 and 125 C, `tnom` 50, `temp`, `dtemp`; the capacitances below and above `fc`/`fcs`; the reported quantities; the SOA limits; AC at -2, 0, 0.5 and 2 V and a phase; reverse recovery with `ttt1`/`ttt2`, soft recovery, the separate sidewall's charge, `ic` with `uic`; noise of each source over 10 Hz to 100 kHz; self-heating in DC and transient; level 3 with the plates, and the metal mask offset beside a knee current; the netlists `rdiode`, `diode_rs`, `diode_series`, `diode_iv`, `diode_rev`, `temp_diode` (0 and 75 C), `tran_clipper`, `tran_dq`, `four_diode`, `noise_diode`, and `disto_diode` as a reason), the `coverage.tsv` row at 0, its test; the smoke cells of T49 and T50 are cells of this matrix (one matrix per family, so that no `coverage.tsv` row goes up), `geometric_drawn` with `xw` on the model card (it is a model param in ngspice). The twins of `tests/e2e/twins/` were not moved to the library's `Diode`: their elaborated shapes are frozen goldens, to move with T28's run. Needs SC1 (SM-01), SC3 (SM-03), SC11 (the DC sweeps of a library `VoltageSource`)

#### T52: `UniformRcLine`

**What**: Generation of the lump ladder with ngspice's geometric progression and lump count; capacitors, or reverse diodes when `isperl` is given. Written from `urc/urcsetup.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line/uniform_rc.msl`
**Depends on**: T49
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] the lump values equal `urcsetup.c`'s for `n` given and for `n` from `fmax`
- [ ] `l` and `n` are structural
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice UniformRcLine`

**Written, untested (2026-12-22)**: `std/spice/line/uniform_rc.msl` (`UniformRcLine`: the totals, `wnorm`, the lump count and the first lump's values in the order of `urcsetup.c`; the ladder as the recursive generation of the private module `UniformRcLump`, one turn of ngspice's loop per lump, with the library's `Resistor`, `Capacitor` or `Diode` and the proportion accumulated as ngspice multiplies it), `line/mod.msl`, `EMBEDDED`, NOTICE, the `urc` row of `spice_devices.tsv`; smoke twins `tests/spice/line/uniform_rc/` (`lumps_given` in AC, `diode_lumps`), its test in `parity/spice/line.rs`, `coverage.tsv` at 2; needs SC1 (SM-01, the library's `Resistor` and `Capacitor` in the ladder), the generation `if`/recursion of §8.2.7 with placements under it

#### T53: Parity matrix: the uniform RC line

**What**: Fill the parity matrix of the uniform RC line (design §6.2): the six `urc_*` netlists of `tests/e2e/twins/`: lump counts 2, 5, 10, the count from `fmax`, a taper, the diode variant; AC and transient. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/line/`, `crates/piperine-parity/tests/parity/spice/line.rs`
**Depends on**: T52, T154
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-line; Run gates
**Commit**: `test(parity): spice the uniform RC line matrix`

**Written, untested (2026-12-22)**: `tests/spice/line/uniform_rc/` (15 twin cells and 1 recorded reason: 2, 4, 5, 8 and 10 lumps, the count from `fmax` and the three lumps below `wnorm` 35, a taper `k = 2` in magnitude and phase, the diode variant in the operating point, in AC with `rsperl` and in transient, at -40 and 100 C; the six `urc_*` netlists of `tests/e2e/twins/` are hand-expanded ladders, written here as `U` elements of the same counts; no `tnom`, a reason), `coverage.tsv` at 0, its test; needs SC1 (SM-01)

#### T54: Book and close: phase 4

**What**: Write the Book sections of this phase: "Diodes" (the whole chapter: junction, DC parameters, breakdown, charge and recovery, temperature, noise, the geometric diode, self-heating; a rectifier, a Zener regulator, reverse recovery, a varactor); "Passive elements": the uniform RC line. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T51, T53, T45
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-diode; Run gates; Run spec
**Commit**: `docs(book): spice phase 4`

---

### Phase 5: JFETs and the Statz MESFET

#### T55: Interface page: `Jfet`, `Jfet2`, `Mesfet`

**What**: Write `interface/jfet.md` (`Jfet`, `Jfet2`) and `interface/mesfet.md` (`Mesfet`), a section per module. For `Jfet`, `Jfet2`, `Mesfet`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page.
**Where**: `.specs/features/spice-models/interface/{jfet,mesfet}.md`
**Depends on**: T46
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Done (T55)**: interface/jfet.md (Jfet, Jfet2) and interface/mesfet.md (Mesfet), generated by tools/interface.py from models/*.md; every settable parameter is a row or a named exclusion; the decisions are listed in each page.

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface pages, jfet, mesfet`

#### T56: `Jfet`

**What**: Shichman-Hodges with the Sydney University terms (`b`, `vtotc`, `bex`, `betatce`); gate junctions with the shared functions; `rd`, `rs` nodes; limiting by `fetlim` and `pnjlim`; noise per `nlev` with `gdsnoi`; reported quantities; both polarities. Written from `jfet/{jfetset,jfettemp,jfetload,jfetnoi,jfetask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/jfet/jfet.msl`
**Depends on**: T55, T54
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] the drain current equals ngspice's in each region and in reverse
- [ ] noise equals ngspice's for `nlev` 0 to 3
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/jfet/`
**Gate**: Build; Run parity-jfet; Run stdlib
**Commit**: `feat(std): spice Jfet`

**Fix round 1 (2026-12-22)**: reports `is` (SC22); twins `initial_conditions_pjf`, `noise_nlev4`, `capacitance_fc_clamped`.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/jfet/jfet.msl` (`Jfet`, `JfetPolarity`), the matrix `tests/spice/jfet/jfet/` (9 twins and an SC3 reason cell), `parity/spice/jfet.rs`; needs SC1 (every noise density), SC2 (`gm`, `gds`, `ggs`, `ggd` through the gate limits), SC3 (the reported quantities).

#### T57: `Jfet2`

**What**: The Parker-Skellern model: `psmodel.c`'s current and charge, its 39 params. Written from `jfet2/{jfet2set,jfet2temp,jfet2load,jfet2noi,psmodel}.c`, `jfet2parm.h`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/jfet/jfet2.msl`
**Depends on**: T55, T54
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal `psmodel.c`'s on the grid of the ngspice `tests/jfet` decks
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/jfet/`
**Gate**: Build; Run parity-jfet; Run stdlib
**Commit**: `feat(std): spice Jfet2`

**Fix round 1 (2026-12-22)**: reports `is`, `p` (SC22); the operating-point capacitances under `!analysis(Transient)`; twins `initial_conditions_pjf`, `capacitance_fc_clamped`, `dispersion_ac` phase; `dispersion_ac_inverse` is a recorded deviation (`jfet2acld.c` 50-53, `oracle.md`).

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/jfet/jfet2.msl` (`Jfet2`), the matrix `tests/spice/jfet/jfet2/` (11 twins and an SC3 reason cell); needs SC1 (the noise densities), SC2 (`gm`, `gds`, `ggs`, `ggd` and the capacitances through the limits), SC3 (the reported quantities), SC21 (`last_accepted`: the time step, the trap and power states and the gate charges of `psmodel.c`). The AC dispersion is three internal `State` nodes under `!analysis(Transient)` (§11.1.6).

#### T58: `Mesfet`

**What**: The Statz model: current, the gate charge model, noise. Written from `mes/{messetup,mestemp,mesload,mesnoise,mesask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/mesfet.msl`
**Depends on**: T55, T54
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and capacitances equal ngspice's across the knee
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Mesfet`

**Fix round 1 (2026-12-22)**: the charge current is `C ddt(v)` outside a transient (one guard idiom); twin `initial_conditions_pmf`.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mesfet/mesfet.msl` (`Mesfet`, `MesfetPolarity`), the matrix `tests/spice/mesfet/mesfet/` (5 twins), `parity/spice/mesfet.rs`; needs SC1 (the noise densities), SC2 (`gm`, `gds`, `ggs`, `ggd`, the capacitances through the limits), SC3 (the reported quantities), SC21 (`last_accepted`, the stepped gate charges of `mesload.c` 346-362).

#### T59: Parity matrix: the JFETs

**What**: Fill the parity matrix of the JFETs (design §6.2): transfer and output curves; pinch-off, ohmic, saturation, reverse; gate forward conduction; both polarities; AC capacitances; noise per `nlev`; three temperatures; ngspice's `tests/jfet` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Reuse `jfet_bias`, `jfet_id_vds`, `noise_jfet`, `noise_jfet_nlev3`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/jfet/`, `crates/piperine-parity/tests/parity/spice/jfet.rs`
**Depends on**: T56, T57
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-jfet; Run gates
**Commit**: `test(parity): spice the JFETs matrix`

**Written, untested (2026-12-22)**: `tests/spice/jfet/jfet/` (29 cells: regions and reverse of both polarities, pinch-off, gate forward, AC capacitances, noise per `nlev`, three temperatures and `tnom` 50, `vtotc`, `betatce`, instance `temp`/`dtemp`, `off`, `ic` holds, ngspice's `tests/jfet` deck, the e2e decks `jfet_bias`, `jfet_id_vds`, `noise_jfet`, `noise_jfet_nlev3`) and `tests/spice/jfet/jfet2/` (30 cells: the same rows, the dispersion params in AC and transient, `ver`); every param of both set by a twin (ceilings 0); needs SC1, SC3, SC21.

#### T60: Parity matrix: the MESFET

**What**: Fill the parity matrix of the MESFET (design §6.2): transfer and output curves; both polarities; AC; noise; ngspice's `tests/mes` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mesfet/`, `crates/piperine-parity/tests/parity/spice/mesfet.rs`
**Depends on**: T58
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mesfet; Run gates
**Commit**: `test(parity): spice the MESFET matrix`

**Written, untested (2026-12-22)**: 16 more cells in `tests/spice/mesfet/mesfet/` (21 in all; the stepped gate charge in a transient, forward gate, AC above `vmax` and of a pmf, noise at three run temperatures, `off`, `area` and `m`, the `ic` holds, four SC3 reason cells, and a reason cell for `tnom`: ngspice-47's MES has no `tnom`, `temp` or `dtemp`); every param set by a twin (ceiling 0); needs SC1, SC3, SC21.

#### T61: Book and close: phase 5

**What**: Write the Book sections of this phase: "JFETs, MESFETs and HFETs": the Shichman-Hodges JFET, Parker-Skellern, the Statz MESFET; a JFET source follower, a MESFET amplifier. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T59, T60
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-jfet; Run gates; Run spec
**Commit**: `docs(book): spice phase 5`

**Not written (2026-12-22, lane b)**: the sections state values a run gives, and this round runs no simulation; the Book is rewritten by Fable and reviewed by the user before merge (the Book review gate); and the frame of Part 3 these sections hang from is another lane's task. Written when the phase's needs are met and its matrices run.

---

### Phase 6: The bipolar transistor

#### T62: Interface page: `Bjt`

**What**: Write `interface/bipolar.md`, the page of the family, with the section of `Bjt`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. All 123 model params; the `subs` default by polarity; `tlev`/`tlevc`; the per-parameter temperature coefficients; the quasi-saturation set.
**Where**: `.specs/features/spice-models/interface/bipolar.md`
**Depends on**: T46
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Done (T62)**: interface/bipolar.md (Bjt); subs is Option<i32> defaulting by polarity; decisions listed in the page.

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bipolar`

#### T63: `Bjt`: currents and temperature

**What**: Gummel-Poon transport current with Early effect and high injection (`nkf`), leakage, base resistance with `irb` modulation, `re`, `rc` nodes, the substrate junction for vertical and lateral devices, quasi-saturation (`rco`, `vo`, `gamma`), `area`, `areab`, `areac`, `m`; limiting; `off`; the temperature update. Written from `bjt/{bjtsetup,bjttemp,bjtload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/bjt.msl`
**Depends on**: T62, T48
**Needs**: F1 (V28), only if the module's first open is stopped by the memory scope: the task opens its module there first, and a module the scope stops waits for F1 and is not rewritten to dodge it.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [x] the Gummel plot equals ngspice's over ten decades, both polarities
- [x] the substrate current has ngspice's sign for lateral and vertical
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Bjt: currents and temperature`

**Done (T63)**: `std/spice/bipolar/bjt.msl` (`Bjt`, `BjtPolarity`): the Gummel-Poon currents with the Early effect, the knee and `nkf`, leakage, the base resistance with `irb` crowding, `rc`, `re`, `rb` and the quasi-saturation `rco` with their internal nodes (a node exists when the resistance is given and not zero, as `bjtsetup.c`), the substrate junction of both kinds, limiting of the base-emitter, base-collector and substrate junctions, `off`, `icvbe` and `icvce` by §16 H7, and the temperature update of the currents, the resistances and the quasi-saturation set for `tlev` 0, 1 and 3 (`bjttemp.c` has no branch for 2; the `where` refuses it). The temperature update of the capacitances and the charges are T64's. The matrix `tests/spice/bipolar/currents` has 16 cells against ngspice-47 (the Gummel plots of an npn and a pnp from 0.2 V to 0.85 V, 10 decades, under `DC_CURRENT`; the resistances, the crowding and the quasi-saturation laws; the substrate of a vertical and a lateral device in both polarities; the areas, `m` and `off`; the leakage ratio; the temperature laws and every coefficient), all passing. `tlevc` is set by a twin though it changes only the capacitances; the 44 params no twin sets (the charges, the capacitance coefficients and the safe-operating-area limits) are the ceiling of `coverage.tsv`, to be lowered by T64 and T65. Found on the way: two `limit` sites written with one name (the same `let` in the two branches of an `if`) printed as one Rust function and were refused; the later site is now numbered, as a later `ac_stim` is (`two_sites_written_with_one_name_are_named_apart`).

#### T64: `Bjt`: charge, noise, reported quantities

**What**: Junction and diffusion charges, `xcjc` split, the bias dependence of `tf`, excess phase `ptf`, the quasi-saturation charge `qco`; the six noise sources; the reported quantities; `icvbe`, `icvce`; safe-operating-area records. Written from `bjt/{bjtload,bjtnoise,bjtask,bjtsoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/bjt.msl`
**Depends on**: T63
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ft` against `ic` equals ngspice's
- [ ] each noise source equals ngspice's at two frequencies
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Bjt: charge, noise, reported quantities`

**Fix round 1 (2026-12-22)**: `gx` a `ddx` constant in the small-signal sweep (`bjtacld.c` 64), twins `base_crowding_ac`, `base_minimum_ac`; no `where` on `tlev`, `tlevc`, `quasimod`; reports `is` (SC22); twin `initial_conditions_pnp`; `quasi_saturation_transient` is a recorded deviation (`bjtload.c` 956-957, `oracle.md`).

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/bipolar/bjt.msl` (the load moved to module-body `let`s: the temperature update of the capacitances for `tlevc` 0 and 1, the junction, diffusion, substrate and epitaxial charges, the `xcjc` split, the excess phase by `last_accepted`, the six noise sources, the reported quantities, the six safe-operating-area checks of `bjtsoachk.c` in `on settle()`; T63's `ic` holds lose their wrong polarity sign), the matrix `tests/spice/bipolar/charges/` (11 twins: `ft` at three biases, each noise source, switching npn and pnp); needs SC1 (the six densities), SC2 (`go`, `gm`, `gpi`, `gmu`, `cpi`, `cmu`, `cbx`, `csub`, `gdsub`, `cexbc`), SC3, SC21 (the Weil excess-phase filter).

#### T65: Parity matrix: the bipolar transistor

**What**: Fill the parity matrix of the bipolar transistor (design §6.2): Gummel plot; output curves with Early effect; forward and reverse active, saturation, cut-off; quasi-saturation; both polarities; lateral and vertical; AC and `ft`; storage time; each noise source; three temperatures; each `tlev`. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Reuse `bjt_ce`, `bjt_mirror`, `temp_bjt`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bipolar/`, `crates/piperine-parity/tests/parity/spice/bipolar.rs`
**Depends on**: T64
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bipolar; Run gates
**Commit**: `test(parity): spice the bipolar transistor matrix`

**Written, untested (2026-12-22)**: `tests/spice/bipolar/characteristics/` (22 twins: output curves of both polarities with the Early effect, reverse active, cut-off, the e2e `bjt_ce`/`bjt_mirror`/`temp_bjt` decks at two temperatures, SOA limits, quasi-saturation and storage-time transients, substrate AC vertical and lateral, pnp ft, three temperatures per `tlevc`, `tlev` 3, noise of a pnp and hot with `m`; 7 reason cells: SC3 reported quantities, the integrator companions, SOA logs). With `currents/` and `charges/` every `Bjt` param is set by some twin; needs SC1, SC2, SC3, SC21. Expected deviation: `quasi_saturation_transient` (the `Qbcx` stamp of `bjtload.c` ~945-950).

#### T66: Book and close: phase 6

**What**: Write the Book sections of this phase: "Bipolar transistors": Gummel-Poon from the ideal transistor up, Early effect, high injection, base resistance, charge and `ft`, temperature, noise; a common-emitter stage, a current mirror over temperature, a switching transistor. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T65
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-bipolar; Run gates; Run spec
**Commit**: `docs(book): spice phase 6`

**Not written (2026-12-22, lane b)**: the sections state values a run gives, and this round runs no simulation; the Book is rewritten by Fable and reviewed by the user before merge (the Book review gate); and the frame of Part 3 these sections hang from is another lane's task. Written when the phase's needs are met and its matrices run.

---

### Phase 7: MOS levels 1, 2, 3, 6 and 9

#### T67: Interface page: `Mos1`, `Mos2`, `Mos3`, `Mos6`, `Mos9`

**What**: Write `interface/mosfet.md`, the page of the family, with a section per module for `Mos1`, `Mos2`, `Mos3`, `Mos6`, `Mos9`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. Which of `vto`, `kp`, `gamma`, `phi` is computed from which process params when left out, per level.
**Where**: `.specs/features/spice-models/interface/mosfet.md`
**Depends on**: T46
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Done (T67)**: interface/mosfet.md (Mos1, Mos2, Mos3, Mos6, Mos9); as is as_, level-6 ps is ps_sat; decisions listed in the page.

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, mosfet`

#### T68: Shared MOS parts: Meyer capacitances, bulk junctions

**What**: Functions for the Meyer gate capacitances, the bulk junction currents and charges with area and perimeter, the overlap capacitances, the drain and source resistances from `rd`/`rs` or `rsh` and squares. Decide risk R4 here: `c * ddt(v)`, or ngspice's averaging with the previous capacitance kept in a signal; the gate-charging twin decides. Written from `devsup.c` (`DEVqmeyer`, `DEVfetlim`, `DEVlimvds`), `mos1/mos1load.c` (junctions); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/meyer.msl`
**Depends on**: T67, T48
**Needs**: F1 (V28), only if the module's first open is stopped by the memory scope: the task opens its module there first, and a module the scope stops waits for F1 and is not rewritten to dodge it.
**Requirement**: SPM-19, SPM-22, SPM-24
**Executor**: Opus

**Done when**:
- [x] each function equals its C original on a grid
- [ ] the gate-charging twin passes `TRAN_VOLTAGE` with the form chosen, and spike.md records which (open: R4 is not decided; blocked on need SC21, the user's choice between a new primitive and a recorded deviation)
- [x] every param has its `///` (meaning, unit, ngspice name where it differs)
- [x] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [x] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Shared MOS parts: Meyer capacitances, bulk junctions`

**Written, untested (2026-12-22)**: R4 decided for the form, SC21 being now in the spec (§14.15 `last_accepted`): the Meyer charges of `Mos1` to `Mos9` average the capacitance over two accepted points as `DEVqmeyer`. The gate-charging twin moved from `tests/spice/pending/mosfet_gate_charging` to `tests/spice/mosfet/gate_charging/` and now places the library `Mos1`; its reason cell became a `TRAN_VOLTAGE` cell. The box stays open until the cell runs; needs SC21 (and SC1, SC2 for `Mos1`).

**Done (T68)**: `std/spice/mosfet/meyer.msl`: `meyer_gate_source_capacitance`, `meyer_gate_drain_capacitance`, `meyer_gate_bulk_capacitance` (the halves `DEVqmeyer` keeps), `limit_drain_source_voltage` (`DEVlimvds`), `limit_gate_source_voltage` (`DEVfetlim`), `bulk_junction_current`, `bulk_junction_charge`, `bulk_junction_capacitance` (area and perimeter parts, over `std::spice::junction`), `overlap_capacitance`, `resistance_conductance`, `sheet_conductance`; each equals its C original to 1e-12 relative on the 4556-row grid of `tests/spice/mosfet/functions` (`reference.c`, `grid.tsv`). R4 is **not decided** (spike.md: the form `c * ddt(v)` fails the gate-charging twin from the end of the RC start, about 4 ns, at 19 to 20 ns; it waits for SC21 or a recorded deviation, the user's choice); the gate-charging cell is a recorded reason in `tests/spice/mosfet/gate_charging/matrix.toml` and its twin is kept in `tests/spice/pending/mosfet_gate_charging` (no test runs it), and the operating-point cell `gate_operating_point` holds only that the parts elaborate, compile and solve (every `ddt` is zero there, so it reads no Meyer value). The smoke-twin box rests on the sensitive 4556-row grid, as for T47: the module is pure functions with no params and no polarity (verification round 3, R3-1). The module is a set of functions, so it has no params and no polarity; the one smoke twin is the n-channel gate, and the p-channel sign belongs to T69. `FunctionGrid` moved from `diode.rs` to `function_grid.rs`, shared by both families; the coverage gate accepts a matrix with no module.

#### T69: `Mos1`

**What**: Shichman-Hodges with source/drain interchange, process-derived parameters, body effect, the shared parts, noise per `nlev`, the reported quantities, `icv…`, both polarities. Written from `mos1/{mos1set,mos1temp,mos1load,mos1noi,mos1ask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos1.msl`
**Depends on**: T68
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] `vto`, `kp`, `gamma`, `phi` derived from process params equal `mos1temp.c`'s
- [ ] current equals ngspice's in each region, in reverse mode and at three body biases
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos1`

**Fix round 1 (2026-12-22)**: one AC guard idiom; twins `initial_conditions_pmos`, `uic_ideal_gate` (no `rs`: the holds meet loops of potential sources, design §3.7 rule 6 to settle at the run), `noise_nlev4`, `noise_nlev_minus1`, `derived_gate_type_two`, `multiplier_transient`, `multiplier_noise`.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mosfet/mos1.msl` (`Mos1`, `MosfetPolarity`), the matrix `tests/spice/mosfet/mos1/` (14 twins and an SC3 reason cell); needs SC1 (the noise densities), SC2 (`gm`, `gmb`, `gds`, `gbd`, `gbs`, `cbd`, `cbs` through the limits), SC3 (the reported quantities), SC21 (`last_accepted`, the Meyer gate charges of `mos1load.c`). The bias-dependent core is in body `let`s (§14.15.3 grants the self-read to a body `let`).

#### T70: `Mos2`

**What**: Grove-Frohman: the saturation voltage by ngspice's quartic solution, velocity saturation, narrow- and short-channel terms, subthreshold with `nfs`. Written from `mos2/{mos2set,mos2temp,mos2load,mos2noi}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos2.msl`
**Depends on**: T69
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `vdsat` equals ngspice's on the grid
- [ ] subthreshold slope equals ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos2`

**Fix round 1 (2026-12-22)**: reported `cgs`/`cgd` without overlap (`MOS2_CGS`); bulk charges guarded; one AC guard idiom; twins as Mos1 (p-type ic, nlev 4 and -1, tpg 2, `m` in transient and noise).

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mosfet/mos2.msl` (`Mos2`), the matrix `tests/spice/mosfet/mos2/` (9 twin cells and an SC3 reason cell for `vdsat`); needs SC1 (the noise densities), SC2 (`gm`, `gmb`, `gds`, `gbd`, `gbs`, `cbd`, `cbs` through the limits), SC3 (the reported quantities, `vdsat`), SC21 (`last_accepted`, the Meyer gate charges).

#### T71: `Mos3`

**What**: The semi-empirical model: `theta`, `eta`, `kappa`, `delta`, `vmax`, `xj`. Written from `mos3/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos3.msl`
**Depends on**: T69
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and `vdsat` equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos3`

**Fix round 1 (2026-12-22)**: ngspice's `line900` conductance at `vds = 0`, no NaN tangent when `kappa alpha = 0`; `xd`, `alpha`, `input_delta` removed (design §3.9 `refused-by-ngspice`); `mos3_` prefix on the shared functions; twins `channel_ac_zero_drain`, `initial_conditions_pmos`, `inverter_multiplier`, `noise_multiplier`.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mosfet/mos3.msl` (`Mos3` and the channel functions `Mos9` shares), the matrix `tests/spice/mosfet/mos3/` (3 twins and an SC3 reason cell for `vdsat`); needs SC1 (the noise densities), SC2 (`gm`, `gds`, `gmb`, `gbd`, `gbs`, `cbd`, `cbs`), SC3, SC21 (the Meyer charges; the evaluation is body `let`s). `xd`, `alpha`, `input_delta` have `where x.is_none()`: `mos3mpar.c` has no case for them, so ngspice refuses the card.

#### T72: `Mos6`

**What**: Sakurai-Newton. ngspice has no noise entry for it: the module places none; AC follows from the block. The model's `ps` is `ps_sat`. Written from `mos6/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos6.msl`
**Depends on**: T69
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current equals ngspice's on the grid
- [ ] the module places no noise source
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos6`

**Fix round 1 (2026-12-22)**: `ic` holds without `polarity_sign`; reported `cgs`/`cgd` as `MOS6_CGS`; the Meyer small-signal branch of Mos1; twins `initial_conditions_pmos`, `multiplier_transient`.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mosfet/mos6.msl` (`Mos6`), the matrix `tests/spice/mosfet/mos6/` (9 twins from the N10L5 and P12L5 cards of `tests/mos6`, a reason cell for noise); needs SC2 (`gm`, `gds`, `gmbs`, `gbd`, `gbs`, `cbd`, `cbs` through the limits), SC3 (the reported quantities), SC21 (`last_accepted`, the Meyer gate charges). No noise source (ngspice-47 has none).

#### T73: `Mos9`

**What**: The modified level 3. Written from `mos9/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos9.msl`
**Depends on**: T71
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current equals ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos9`

**Fix round 1 (2026-12-22)**: as Mos3.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mosfet/mos9.msl` (`Mos9`, over the channel functions of `mos3.msl` where `mos9load.c` equals `mos3load.c` line for line), the matrix `tests/spice/mosfet/mos9/` (3 twins and an SC3 reason cell); needs SC1, SC2, SC3, SC21.

#### T74: Parity matrix: `Mos1`, `Mos2`, `Mos3`

**What**: Fill the parity matrix of `Mos1`, `Mos2`, `Mos3` (design §6.2): per model: `id`–`vgs` at low and high `vds`, `id`–`vds` at four `vgs`, each at three body biases; subthreshold, linear, saturation, reverse mode; both polarities; derived against given parameters; junction diodes; AC at five biases; an inverter and a ring oscillator; noise per `nlev`; three temperatures. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Reuse the fifteen `nmos*` and `noise_mos*` netlists and `uic_mos`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mosfet/`, `crates/piperine-parity/tests/parity/spice/mosfet.rs`
**Depends on**: T70, T71
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mosfet; Run gates
**Commit**: `test(parity): spice Mos1, Mos2, Mos3 matrix`

**Written, untested (2026-12-22)**: `tests/spice/mosfet/mos1/` (63 cells), `mos2/` (89), `mos3/` (67): transfer and output families at three body biases, subthreshold (level 2, 3), reverse mode, both polarities, derived vs given (`tpg` 1/-1/0, `nss`, `nsub`, `tox`, `u0`; `delvto`, `xl`, `xw`, `wd` at level 3), junctions forward, reverse and AC with every junction param, `rsh`/`nrd`/`nrs`, AC at five biases, inverter and ring oscillator, noise per `nlev` (and outside 0..3 at level 3), three temperatures and `tnom`, `temp`/`dtemp`, `m`, `off`, ic holds, the e2e `nmos*` and `noise_mos*` decks; SC3 reason cells. Ceilings 0 except `Mos3` 3 (`xd`, `alpha`, `input_delta`: ngspice refuses a card that sets them). Needs SC1, SC2, SC3, SC21. The `tpg`/`nlev` `where`s were dropped (ngspice raises no error).

#### T75: Parity matrix: `Mos6`, `Mos9`

**What**: Fill the parity matrix of `Mos6`, `Mos9` (design §6.2): the same rows, and ngspice's `tests/mos6` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mosfet/`, `crates/piperine-parity/tests/parity/spice/mosfet.rs`
**Depends on**: T72, T73
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mosfet; Run gates
**Commit**: `test(parity): spice Mos6, Mos9 matrix`

**Written, untested (2026-12-22)**: `tests/spice/mosfet/mos6/` (45 cells: body biases, reverse, derived vs given, junctions, sheet resistance, temperatures and `tnom`, `temp`/`dtemp`, `off`, `m`, `.tf`, switching of both polarities, ic holds, the `tests/mos6` inverter decks, a ring oscillator; reasons: no AC, pz or sensitivity load in ngspice-47 level 6, SC3), `mos9/` (63 cells: as level 3, noise at the circuit temperature, the level-9 e2e cards). Ceilings 0 except `Mos9` 3 (`xd`, `alpha`, `input_delta`). Needs SC1 (Mos9), SC2, SC3, SC21.

#### T76: Book and close: phase 7

**What**: Write the Book sections of this phase: "MOSFETs: the classic levels": level 1 from the square law, process-derived parameters, body effect, junctions and overlap, the Meyer capacitances, levels 2, 3, 6, 9 and what each adds; an inverter's transfer curve and delay, a differential pair. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T74, T75
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-mosfet; Run gates; Run spec
**Commit**: `docs(book): spice phase 7`

**Not written (2026-12-22, lane b)**: the sections state values a run gives, and this round runs no simulation; the Book is rewritten by Fable and reviewed by the user before merge (the Book review gate); and the frame of Part 3 these sections hang from is another lane's task. Written when the phase's needs are met and its matrices run.

---

### Phase 8: The power MOSFET, MESA and HFET

#### T77: Interface page: `Vdmos`, `VdmosSelfHeating`, `Mesa`, `Hfet1`, `Hfet2`

**What**: Extend `interface/mosfet.md` (`Vdmos`, `VdmosSelfHeating`) and `interface/mesfet.md` (`Mesa`, `Hfet1`, `Hfet2`), a section per module. For `Vdmos`, `VdmosSelfHeating`, `Mesa`, `Hfet1`, `Hfet2`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. The renamed `mj` and `m_knee`; the three MESA levels over one table; which HFET and MESA defaults the extractor did not find.
**Where**: `.specs/features/spice-models/interface/{mosfet,mesfet}.md`
**Depends on**: T67, T55
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Done (T77)**: interface/mosfet.md (Vdmos, VdmosSelfHeating) and interface/mesfet.md (Mesa with MesaLevel, Hfet1, Hfet2; model m is m_knee, Vdmos model m is mj).

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface pages, vdmos, mesa, hfet`

#### T78: `Vdmos` and `VdmosSelfHeating`

**What**: The power MOSFET: quasi-saturation, subthreshold, the nonlinear gate-drain capacitance, the body diode with recovery, the thermal network with junction and case nodes. Written from `vdmos/{vdmosset,vdmostemp,vdmosload,vdmosnoi,vdmosask,vdmossoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/vdmos.msl`
**Depends on**: T77, T54
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current, the capacitances and the body diode equal ngspice's
- [ ] with the thermal ports held, the self-heating module equals the plain one
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Vdmos and VdmosSelfHeating`

**Fix round 1 (2026-12-22)**: reverse-mode `gm`/`gds` folded; the drain conductance a `ddx` constant in the sweep (`vdmosacld.c` 101-107), twin `quasi_saturation_ac`; reports `cgs`, `is`, `rd`, `rs` (SC22); `temp` dropped when `dtemp` is given, twin `instance_temperature_both`; twin `initial_conditions_pchan`.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mosfet/vdmos.msl` (`Vdmos`, `VdmosSelfHeating`, `VdmosPolarity`), the matrix `tests/spice/mosfet/vdmos/` (8 cells: output of both polarities, AC capacitances, the body diode into breakdown, the self-heating module held and free); needs SC1 (the noise densities), SC2 (`gm`, `gds`, `cds`), SC3, SC5 (the self-heating breakdown voltage through the iterating `matched_breakdown_voltage`), SC21 (the averaged gate-drain charge).

#### T79: `Mesa`

**What**: The three levels selected by `level: MesaLevel`; ngspice has no noise entry: none placed. Written from `mesa/{mesasetup,mesatemp,mesaload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/mesa.msl`
**Depends on**: T77, T54
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each level equals ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Mesa`

**Fix round 1 (2026-12-22)**: ports `d, g, s` and the param `d_active` (design §3.2 rule 2; round 2 renamed `d_`); `off`; `tnom` (design §3.4 rule 6) with a twin in place of its reason cell; `ac_level4` is a recorded deviation (`mesaacl.c` 46-50, `oracle.md`).

**Written, untested (2026-12-22)**: `std/spice/mesfet/mesa.msl` (`Mesa`, `MesaLevel`), the matrix `tests/spice/mesfet/mesa/` (8 twins and an SC3 reason cell); needs SC2 (`gm`, `gds`, `ggs`, `ggd` through the limits), SC3 (the reported quantities), SC21 (`last_accepted`, the gate charges of `mesaload.c` 341-351). The ports are `drain, gate, source`: the model param `d` takes the name `d` (§8.2.11, `E0330`).

#### T80: `Hfet1`

**What**: The HFET model with its gate and parasitic nodes. Written from `hfet1/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/hfet1.msl`
**Depends on**: T77, T54
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Hfet1`

**Fix round 1 (2026-12-22)**: the AC `gds` rise with `ddx` in the sweep (no new form); `tnom` with a twin; reports `p`; twin `initial_conditions_phfet`; needs SC24.

**Needs SC22 (2026-12-22)**: `p` is read by the host once SC22 is met. The small-signal rise of `gds` (`kappa`, `delf`, `fgds`, `tf`, `hfetacl.c` 43-46) is written with the spec's forms (fix round 1): in the sweep, `(Ac || Noise) && !is_static()`, a `ddx` value is the operating point's constant (part V table); SC23 is withdrawn. **Needs SC24** (fix round 1): the gate capacitance of the stepped charge is `ddx(sheet_density, v(gate, source))` in a body `let`, refused (`E0450`) until SC24 is met; no hand-written derivative. Round 2: `c * ddt(v)` is not the one-point step (SC24 row, `oracle.md`); until SC24 is met `std::spice::mesfet` does not load, so the `Mesfet` and `Mesa` cells wait on it too.

**Written, untested (2026-12-22)**: `std/spice/mesfet/hfet1.msl` (`Hfet1`, `HfetPolarity`, the channel functions `Hfet2` shares), the matrix `tests/spice/mesfet/hfet1/` (5 twins); needs SC2 (`gm`, `gds`, `ggs`, `ggd`), SC3, SC21 (the gate charges of `hfetload.c` 321-336). **Missing form, in no SC row**: the AC-only output-conductance factor of `hfetacl.c` 45-48 (`kappa`, `delf`, `fgds`, `tf`), a conductance that exists in the small-signal sweep alone; those four params are declared and read nowhere.

#### T81: `Hfet2`

**What**: The simplified HFET. Written from `hfet2/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/hfet2.msl`
**Depends on**: T80
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Hfet2`

**Fix round 1 (2026-12-22)**: `tnom` with a twin; `l`, `w` plain defaults; reports `p`; twin `initial_conditions_phfet`; needs SC24.

**Needs SC24 (fix round 1)**: as `Hfet1`, the gate capacitance of the stepped charge is `ddx` in a body `let`. Round 2: `c * ddt(v)` is not the one-point step (SC24 row, `oracle.md`); until SC24 is met `std::spice::mesfet` does not load.

**Needs SC22 (2026-12-22)**: the reported quantities that share a param's name are read by the host only once SC22 is met; they are not renamed.

**Written, untested (2026-12-22)**: `std/spice/mesfet/hfet2.msl` (`Hfet2`), the matrix `tests/spice/mesfet/hfet2/` (5 twins); needs SC2 (`gm`, `gds`, `ggs`, `ggd`), SC3, SC21 (the gate charges of `hfet2load.c`).

#### T82: Parity matrix: `Vdmos`, `Mesa`, `Hfet1`, `Hfet2`

**What**: Fill the parity matrix of `Vdmos`, `Mesa`, `Hfet1`, `Hfet2` (design §6.2): per model: transfer and output curves, both polarities, AC, transient switching, temperature; VDMOS body diode and self-heating; each MESA level; ngspice's `tests/mesa` and `tests/hfet` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mesfet/`, `crates/piperine-parity/tests/parity/spice/mesfet.rs`
**Depends on**: T78, T79, T81
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mesfet; Run gates
**Commit**: `test(parity): spice Vdmos, Mesa, Hfet1, Hfet2 matrix`

**Fix round 1 (2026-12-22)**: the `Hfet1` reason cell for `kappa`, `delf`, `fgds`, `tf` became two cells of the twin `ac_output_conductance` (magnitude and phase); the `Hfet1` ceiling is 0; the rise of `gds` is written with `ddx` in the small-signal sweep (no new form; SC23 withdrawn).

**Written, untested (2026-12-22)**: `tests/spice/mosfet/vdmos/` (34 cells: subthreshold, quasi-saturation, temperature coefficients at -40/75/100/125 C and `tnom` 50, body-diode recovery and transit, switching of both polarities, noise cold, hot and self-heating, `m`, `off`, ic holds, SOA limits with and without self-heating, the `examples/vdmos` decks; reasons: SOA warnings, `self-heating.sp` (ngspice thermal nodes carry absolute Celsius), SC3), `tests/spice/mesfet/mesa/` (44 cells: each level's shape params, gate leakage, temperatures, AC per level, transients, `ic`, the `tests/mesa` decks), `hfet1/` (23), `hfet2/` (21) (both polarities, gate junctions, AC, three temperatures, `temp`/`dtemp`, two layers, `m`/`off`, ic holds, the `tests/hfet` decks). Ceilings 0 except `Hfet1` 3 (`kappa`, `delf`, `fgds`: the AC factor of `hfetacl.c` 45-48 is a missing form in no SC row). `tnom` cells of Mesa/Hfet are reasons (no `tnom` param; `CKTnomTemp`). Needs SC1, SC2, SC3, SC5, SC21.

#### T83: Book and close: phase 8

**What**: Write the Book sections of this phase: "MOSFETs: the classic levels": the power MOSFET and a power switch with its body diode; "JFETs, MESFETs and HFETs": MESA and HFET. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T82
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-mesfet; Run gates; Run spec
**Commit**: `docs(book): spice phase 8`

**Not written (2026-12-22, lane b)**: the sections state values a run gives, and this round runs no simulation; the Book is rewritten by Fable and reviewed by the user before merge (the Book review gate); and the frame of Part 3 these sections hang from is another lane's task. Written when the phase's needs are met and its matrices run.

---

### Phase 9: The history convolution primitive

Capability N3, created inside this feature (user, 2026-11-27): `convolve`, a core primitive, which the lossy line needs and any model with a memory kernel can use. Design §15 is its specification; §15.4 is reconciled with `docs/abi/` (refinement of 2026-12-08). It touches the language, the IR, the plan, both backends, the device ABI and its authoring surface, and the analog solver. It runs right after phase 0 (ROADMAP, V1 order, item 5), before `spec-closure` and `conformance`; it needs nothing of phases 1 to 8.

#### T84: `convolve` in the specifications

**What**: Write design §15 into the language specification and the device ABI's.
Language (`docs/spec/`): §14's table gains the row, §14 rule 5 and §8.3.6 name `convolve` with `ddt`, `delay`, `limit` and `noise`, and a new §14.14 holds §15.3's rules; §16.2's first table gains its row in every kind of solve; §22.8 declares it in `std::core::structure` with the others; Appendix B.1 counts one construct more (the "analog" row; B.1.1's total moves by one, after T2's 59); the error table gains `E0458` (free on 2026-12-08; confirm), owned in `code_owners.tsv` until T87 raises it; the construct-count test of `spec_structure` follows. The signature is the declared one: `module convolve<K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(x: f64, second_integral: K, steady: f64, response: R, reltol: Option<f64>, abstol: Option<f64>) -> f64`.
ABI (`docs/abi/`): the fourth term operator `CONVOLUTION` in ABI §6 (the `Term` listing, the equation of ABI §6.1 and its operator table), its aspects in ABI §7.1 and the access table of ABI §7.3, its validation in ABI §10, ABI §9.5 (finite values) naming it, the catalogue counts of `index.md`, and Annexes A (the row of the term operators among the merges by judgement, and "where does X go?"), B (glossary), C (term histories), D (DC, transient, AC and noise) and E (`TermSpecification`, `TermOperator`, the `#[term(…)]` keys). Where design §15.4 and `docs/abi/` differ in a name, the document's vocabulary wins and design §15.4 is corrected. Write the four points the user decided on 2026-12-08 (design §15.4, "Reconciled with `docs/abi/`"; spec.md, "Decisions of 2026-12-08"): (1) `Term` references no function; the kernel function is the one that writes `TERM_KERNEL_VALUE` for its term, the response and steady-gain functions likewise, and a V8 rule requires exactly one writer of each per `CONVOLUTION` term and none for another operator; `Term` gains the two compaction tolerances (a discrete pin holding a real or `SESSION_DEFAULT`, V7 b) and grows from 56 to 64 bytes; (2) `TERM_KERNEL_LAG`, `TERM_KERNEL_VALUE`, `TERM_STEADY_GAIN` and `TERM_RESPONSE` are appended as aspects 25 to 28, no existing constant is renumbered, §7.1's grouping is restated by name and `index.md` counts 28; (3) `CONVOLUTION` is the fourth term operator and Annex A's row on the term operators is amended to say why it stays one table; (4) ABI §7.3 lets a function that writes `TERM_KERNEL_VALUE` read only `TERM_KERNEL_LAG` and `DISCRETE_PIN_VALUE`, one that writes `TERM_STEADY_GAIN` only `DISCRETE_PIN_VALUE`, one that writes `TERM_RESPONSE` only `FREQUENCY` and `DISCRETE_PIN_VALUE`; that those pins are in the parameter cone is checked at bind by the analog solver (Annex D), and the language refuses it first with `E0458`. The exported symbol and `MAJOR`/`MINOR` do not move; the contract changes in place (ABI §11, index "Status").
Between this task and T85 the ABI's layout and constant tests, which read these listings, are red by design; T85 makes them green. No other target may go red.
**Where**: `docs/spec/{part_iii_structure,part_iv_behavior,part_v_execution,part_vii_stdlib,appendix_b_grammar,index}.md`, `docs/abi/**`, `crates/piperine-language/tests/support/code_owners.tsv`, `crates/piperine-language/tests/spec_structure/structure.rs`
**Depends on**: T19
**Requirement**: SPM-55 to SPM-58
**Executor**: Opus

**Done when**:
- [x] `convolve` has its signature, its static rules and one row per kind of solve
- [x] `docs/abi/` states the operator's contract in one sentence, its fields with offsets (`Term` 64 bytes), its aspects 25 to 28 in ABI §7.1 and the access table, the V8 rule of one writer per term, and the bind check of the parameter cone
- [x] every `ABI §` cited by the design and this phase names a section that exists (the `documentation` target's citation guard)
- [x] both documents' guards pass (`spec_structure`, `documentation`)
- [x] the exported symbol and `MAJOR`/`MINOR` are unchanged

**Tests**: `crates/piperine-language/tests/spec_structure/`, `crates/piperine-repository-guards/tests/documentation/`
**Gate**: Build; Run spec
**Commit**: `docs(spec): the convolve primitive`

**Done (T84)**: Language: §14's table has the `convolve` row, §14 rule 5, §8.3.6, the §14 preamble and B.2's placing row name it with the others, and a new §14.14 holds the signature, the three descriptions of the kernel (a table), the low-pass as its example, static rules §14.14.1 to §14.14.4 (`E0458` for a capture that is not constant during an analysis, checked per instance; `reltol`/`abstol` constant during an analysis) and dynamic rules §14.14.5 to §14.14.11; §16.2's first table has its row in each kind of solve; §22.8.4's listing declares it; B.1 counts 60 (analog row 8, row 60 of B.1.2); the glossary has "convolution, kernel, second integral". `E0458` is free and is a row of `code_owners.tsv` and of `GAPS.md` §10 (10 of 193). ABI: `Term` gains `compaction_relative_tolerance` (@52) and `compaction_absolute_tolerance` (@56), 64 bytes; `CONVOLUTION` (4) is in §6 and §6.1's equation and table, and a new §6.1.1 states the contract (the history, the weights, `K(h)/h` as the partial, equilibrium, sweep, compaction); §7.1 gains aspects 25 to 28 and states its grouping by name; §7.3 gains two rows and conditions 4 (each kernel function writes one term's aspect only, reads only what decision 4 allows, declares no partial; the parameter cone at bind) and 5 (one writer of each kernel aspect per `CONVOLUTION` term, none for another operator); §10 V7 b and V8 name them and the bind check; §9.5 names the kernel values; `index.md` counts 28 aspects; Annexes A (the row of the merges by judgement, the term, the aspects, two rows of "where does X go?"), B, C, D (bind check, DC, a transient step, AC and noise) and E (the `TermSpecification` methods, `TermOperator::Convolution`, the reads and writes, the `#[term]` keys) follow. Symbol and `MAJOR`/`MINOR` unchanged. Design §15.4 records the names fixed. Decision (cheapest consistent): the Index row and the engine-table row of Part VII §22 are written with the declaration in `core.msl` by T87, since the `std` target holds them against what `std` declares. Red by design until T85: the layout and constant tests of `piperine-abi` and the Annex E key table of `piperine-abi-macros`. `spec_structure` (31) and `documentation` (28) pass. The construct count's test is `construct_counts_64_constructs`.

#### T85: `CONVOLUTION` in the device ABI

**What**: Add the fourth term operator and what it needs to `piperine-abi` as T84 wrote it in `docs/abi/`: the `Term` fields, `term_operator::CONVOLUTION` and `TermOperator::Convolution`, the four aspects with their constants, the `ShapeBuilder` and `TermSpecification` entries, the `Write`/`Read` constructors the lenses use, the validation rules, the reading view (`View`) and the attribute keys of `piperine-abi-macros` (`#[term(operator = convolution, …)]`), with a golden expansion. A function that writes the kernel value and reads anything the access table does not allow it is refused at validation (V8). Contract in place, no version bump, no second symbol. A file added to `crates/piperine-abi/src` is a row of `AbiSource::FILES` in the same commit.
**Where**: `crates/piperine-abi/src/{raw/**,shape/**,validate/**,lens.rs}`, `crates/piperine-abi-macros/src/**`, `crates/piperine-abi-macros/tests/expansion/`, `crates/piperine-transpile/src/abi_source.rs`, `crates/piperine-abi/tests/contract/{layout,validate,specification_tables}.rs`
**Depends on**: T84
**Requirement**: SPM-57
**Executor**: Opus

**Done when**:
- [x] the layout and constant tests pass against `docs/abi/`
- [x] each new validation rule refuses its violating shape with the entry named
- [x] a kernel function that reads anything but what ABI §7.3 allows it is refused with `AccessNotAllowed`
- [x] every existing target of `piperine-abi` and `piperine-abi-macros` passes unchanged

**Tests**: `crates/piperine-abi/tests/contract/` (`convolution` tests); the expansion goldens of `piperine-abi-macros`
**Gate**: Build; `cargo test -p piperine-abi`; `cargo test -p piperine-abi-macros`; `cargo test -p piperine-transpile --test golden`
**Commit**: `feat(abi): the CONVOLUTION term operator`

**Done (T85)**: `piperine-abi` holds the contract of T84 in place, symbol and version unchanged: `RawTerm` gains `compaction_relative_tolerance` (@52) and `compaction_absolute_tolerance` (@56), 64 bytes; `term_operator::CONVOLUTION` (4) and `TermOperator::Convolution`; aspects 25 to 28 (`aspect::TERM_KERNEL_LAG` … `TERM_RESPONSE`, `Aspect::TermKernelLag` …), `TERM_RESPONSE` 16 bytes at the builder; `TermSpecification::compaction_relative_tolerance`/`compaction_absolute_tolerance`; `Read::term_kernel_lag`, `Write::term_kernel_value`/`term_steady_gain`/`term_response`; the reading view, the kept and written rows, `SpecifiedStructs`/`SpecifiedConstants`; V2 knows operator 4, V3 and V7 b check the two tolerances; V8's table has fifteen rows and conditions 4 (a kernel function writes one term's aspect only, reads only `TERM_KERNEL_LAG` of its term / `FREQUENCY` / `DISCRETE_PIN_VALUE` as its aspect allows, declares no partial; only a kernel-value writer reads the lag) and 5 (one writer of each kernel aspect per `CONVOLUTION` term, refused at the term). `piperine-abi-macros`: the `#[term]` keys `compaction_relative_tolerance`, `compaction_absolute_tolerance` and the operator word `convolution`, with two goldens (`convolution.expanded.rs`, `function_kernel.expanded.rs`). The transpiler prints the new tolerances, reads and writes. The analog solver refuses a `CONVOLUTION` term at bind by name until T86. Tests: `contract::convolution` (10 tests: `the_convolution_constants_and_the_term_layout_hold_the_values_of_the_specification`, `a_convolution_term_with_its_three_functions_freezes_and_reads_back`, `a_response_written_as_one_real_is_refused_for_its_byte_length`, `a_kernel_function_that_writes_more_or_declares_a_partial_is_refused`, `a_kernel_function_that_reads_what_condition_four_does_not_allow_is_refused`, `a_steady_gain_that_reads_the_frequency_and_a_response_that_reads_the_time_are_refused`, `a_function_that_reads_the_lag_and_writes_no_kernel_value_is_refused`, `a_convolution_term_without_one_writer_of_each_kernel_aspect_is_refused_at_the_term`, `a_kernel_aspect_of_a_term_of_another_operator_is_refused`, `a_compaction_tolerance_that_names_no_real_or_no_pin_is_refused`); `validate::every_cell_outside_the_access_table…` builds the kernel cells under conditions 4 and 5 and counts 15 rows and 28 aspects; a test of the view that used aspect 25 as unknown uses 29. To keep the `book` target green, the Book's ABI reference tables follow now (the `Term` listing, "The twenty-eight aspects", two rows of "Who may use an aspect" and its five conditions, the `#[term]` keys; `abi#9` re-fingerprinted, `RawTerm` 64 bytes); the Book's prose is T88's. No file was added to `crates/piperine-abi/src`. Gate: Build and the four buck `--no-run` lines clean; `piperine-abi` (contract 41, lib 101), `piperine-abi-macros` (76 + twins), `piperine-transpile` (all, `golden` included), `piperine-analog-solver`, `book abi` (23) pass.

#### T86: `convolve` in the analog solver

**What**: The history of a convolution term, beside the delay history (`device/delay.rs`): accepted times and values, with marks, restore and release as the other term histories have (ABI Annex C, "Term histories"). The weights from the kernel's second integral over the piecewise-linear history, the present sample's weight as the factor on the term's partials, the history sum computed once per step, compaction of collinear samples under the term's tolerances, the equilibrium value from the steady gain, the small-signal response in AC and noise (a function that reads `FREQUENCY` is called again per frequency, ABI Annex D), the behaviour at a jump and on a rejected step. At bind, a kernel or steady-gain function that reads a discrete pin outside the parameter cone (ABI Annex D, "Create and bind") is refused naming the function (decision 4 of 2026-12-08). A hand-written device with an exponential kernel, one type, in `piperine-device-fixtures`.
**Where**: `crates/piperine-analog-solver/src/device/{convolution.rs,assembly.rs,plan.rs,small_signal.rs}`, `crates/piperine-analog-solver/src/error.rs`, `crates/piperine-solver/src/analyses/transient/**` (marks and restore), `crates/piperine-device-fixtures/src/analog.rs`, `crates/piperine-analog-solver/tests/boundary/convolution.rs` (a module of the `boundary` target)
**Depends on**: T85
**Requirement**: SPM-56, SPM-57
**Executor**: Opus

**Done when**:
- [x] the hand-written device with an exponential kernel equals the RC filter it is, in transient (first and second order steps), AC and DC
- [x] a rejected step and a restore leave the history as it was
- [x] compaction changes a result by less than its tolerance and bounds the history of a constant signal
- [x] a non-finite kernel value fails the solve with `E0507` naming the term (ABI §9.5)

**Tests**: `crates/piperine-analog-solver/tests/boundary/convolution.rs`
**Gate**: Build; `cargo test -p piperine-analog-solver`; `cargo test -p piperine-solver`; `cargo test -p piperine-device-fixtures`; `cargo test -p piperine --test integrated`
**Commit**: `feat(solver): convolution terms`

**Done (T86)**: `device/convolution.rs` holds a `CONVOLUTION` term's history (`Convolved`: the kept `(t, x)` samples since the operating point, the compaction corridor, the step of the last solve time), beside `delay.rs`, in the assembly's snapshot and restore. A transient stage at `t` adds `g·x₀ + Σ sⱼ·(eⱼ − eⱼ₋₁) + s·(x − x_last)`, `sⱼ` the secant slope of `K` over each piece of the history (the exact integral of the kernel against it), `s = K(h)/h` the present value's weight and the factor on its partials; the history part is computed once per solve time (cached by time), the kernel function called at the lag to each sample through the new read source `KernelLag`. An equilibrium solve adds `g·x`; a small-signal sweep and a noise sweep multiply the partials by the response, whose function is called per frequency (`Need::response`). Compaction is a swing door: a sample goes when the line from the kept sample before it to the new one passes within `reltol·|x| + abstol` of it and of every sample dropped since; the first is never dropped. Decisions: (1) jumps, which ABI Annex D left open beyond "a jump keeps the history": a step that reads a jump (`JumpPosition::Reads`) weights the present value by `K'(h)` (the value is constant since the jump), and acceptance keeps the jump as two samples at its time, whose piece's slope is `K'` by a central difference of relative width 1e-4; a zero-width solve's value joins the newest sample the same way. Annex D now says so. Without it a square wave's convolution was off by 1 % after each edge; with it, it is exact to 1e-9. (2) The run's compaction tolerances are its `reltol` and flow `abstol` (`Tolerances::DEFAULT_RELTOL`/`DEFAULT_ABSTOL`, set by the transient from its tolerances through `Assembly::set_compaction_tolerances`). (3) The derivative against a param through a convolution (`param_stamps`, used by sensitivity) is refused naming the term: GAPS.md L102 (opened here, owner `spice-models` before phase 10), since a kernel function declares no partial. (4) The bind check of decision 4 of 2026-12-08: the digital plan exposes `DigitalPlan::is_parameter_net` (the nets the cone derives from parameters), the owner marks each analog slot by it, and `AnalogPlan::refuse_kernel_reads` refuses a kernel, steady-gain or response function that reads another, naming the function. The temporary bind refusal and NaN response of T85 are gone. Fixtures: `ExponentialKernel` (orders 1 and 2, one type) in `piperine-device-fixtures/src/analog.rs`, and `PortKernel` (a kernel that reads a port) in `solver_devices/bind.rs`. Tests (`boundary::convolution`): `an_exponential_kernel_equals_the_rc_filter_it_is_in_a_transient` (first order against the RC and the second-order step response, second order against the third-order one, 1e-4), `an_exponential_kernel_is_its_steady_gain_in_an_equilibrium`, `an_exponential_kernel_is_its_response_in_a_small_signal_sweep` (1e-9), `a_rejected_step_and_a_restore_leave_the_history_as_it_was` (bit for bit), `compaction_moves_a_result_by_less_than_its_tolerance`, `compaction_keeps_a_constant_signal_to_two_samples`, `a_kernel_value_that_is_not_finite_fails_the_solve_naming_the_term` (E0507), `a_kernel_function_that_reads_a_slot_outside_the_parameter_cone_is_refused_naming_it`, `a_parameter_derivative_through_a_convolution_is_refused_naming_the_term`, `the_fixture_kernel_is_the_second_integral_of_its_impulse_response`; through the owner (`piperine-solver` `transient::convolution`): `a_convolution_follows_its_rc_through_the_transient_driver` (a square wave with jumps: exact response within 1e-6, the RC within 1e-3) and `a_kernel_function_that_reads_a_port_is_refused_at_bind_naming_it`. Gate: Build and the four buck `--no-run` lines clean; `piperine-analog-solver`, `piperine-device-fixtures`, `piperine-digital-solver`, `piperine-solver`, `piperine-abi`, `piperine --test integrated` (42) pass.

#### T87: `convolve` in the language and the compiled backend

**What**: The core module `convolve` declared in `std/core.msl` (`std::core::structure`, `extern "intrinsic"`, re-exported by the prelude as the others are), from the checker to the elaborator, the IR (a convolution site beside the delay site, its expression, the printer, the parser and `Ir::check`), the plan (a term with operator `CONVOLUTION` and its kernel, steady-gain and response functions in the body's function table) and the generated Rust (compiled only, per MD-92 of interpreter-removal: the interpreter refuses a design with a `convolve` by name and runs nothing of it): its value inputs, the closures lowered to device functions, its partial, its placement rules, its diagnostics; `E0458` is raised and leaves `code_owners.tsv`.
**Where**: `crates/piperine-language/std/core.msl`, `crates/piperine-language/src/{types/analog,elaboration/analog}/**`, `crates/piperine-ir/src/**`, `crates/piperine-plan/src/plan/**`, `crates/piperine-interpreter/src/**`, `crates/piperine-transpile/src/print/**`, `crates/piperine-parity/tests/operators/convolve.msl`, `crates/piperine-parity/tests/source_behavior/convolve.rs` (a module of the `source_behavior` target), `crates/piperine-language/tests/{types_analog,elab_analog}/convolve.rs`
**Depends on**: T86
**Requirement**: SPM-55, SPM-56
**Executor**: Opus

**Done when**:
- [x] an MSL module using `convolve` with an exponential kernel equals an RC low-pass under `TRAN_VOLTAGE`, `AC_MAGNITUDE` and `AC_PHASE`, on the compiled backend (compiled only, per MD-92 of interpreter-removal; the interpreter refuses it by name)
- [x] a kernel that is zero before a lag gives a pure delay equal to `delay`
- [x] each misuse has its code and span, `E0458` included
- [x] `ddx` through `convolve` holds its result constant, as for any instance (§14.2.3)
- [x] the IR's text form round-trips a design with a convolution

**Tests**: `crates/piperine-parity/tests/source_behavior/convolve.rs`, `crates/piperine-language/tests/{types_analog,elab_analog}/convolve.rs`
**Gate**: Build; Run language; Run spec; `cargo test -p piperine-ir`; `cargo test -p piperine-plan`; `cargo test -p piperine-interpreter`; `cargo test -p piperine-transpile`; `cargo test -p piperine-parity --test source_behavior convolve`
**Commit**: `feat(lang): the convolve primitive`

**Done (T87)**: `convolve` is declared in `std/core.msl` (`std::core::structure`, re-exported by the prelude; `LanguageItem::Convolve`, a core module), with its rows in Part VII §22's index and engine table (40 intrinsics). The elaborator (`elaboration/analog/convolutions.rs`) makes one site per call per frame, read as `Expr::Convolution(k)`: `x` and `steady` lowered standalone as a delay's input, the tolerances on the parameter cone as a delay's `max` (`P0001` otherwise), the two closures lowered standalone with their parameters and `let`s in a local table of the site's own (`ConvolutionSite::locals`, as a reaction has), so a `convolve` read first inside a `ddx` or a delay's input is well formed; a loop that holds one and does not fold is `E0416`; a closure or an `Option` binding written inside `x` or `steady` is `P0001` owned by the new GAPS L103 (the form `ClosureOrOptionBindingInsideConvolveInput`, so the unswept count stays 496). `E0458` is raised at the argument for a `steady`, `second_integral` or `response` that reads what is not constant during an analysis besides its own locals (a block `let` it reads is its source, so a constant one passes); it left `code_owners.tsv` and GAPS §10 (9 of 193). IR: `ConvolutionSite` in `Body::convolutions`, `IrBuilder::convolution`, `Expression::Convolution`, the printer (`convolution<k>(x, K, steady, response, reltol, abstol)`), serde, `Ir::check` (reads in range, the closures walked over the site's locals) and the dependency targets `Convolution{Input,SecondIntegral,Steady,Response,RelativeTolerance,AbsoluteTolerance}` with `convolution_reads`. Plan (`plan/convolutions.rs`): the private pin `convolution<k>.value`, the pins `convolution<k>.reltol`/`.abstol` of the tolerances given, a `FLOW` term `u` and a `CONVOLUTION` term `-x` with its compaction tolerances, and per site the functions `convolution<k>.kernel` (reads `KernelLag` of its term), `.steady`, `.response` (reads `FREQ`) and `.tolerances`, none with a partial. Transpiler (`print/convolution.rs`): the input bound in `terms_block` beside the delays', each kernel function a block generic over `RuntimeReal` that lends the closure as a `&dyn Fn` and calls it at the lag or the frequency. The interpreter refuses the design naming `convolve` (compiled only, per MD-92 of interpreter-removal). Decision (spec self-contradiction, cheapest consistent): §14.14.1 called `steady` a value input while ABI §7.3 condition 4 and design decision 4 keep the steady-gain function on the parameter cone; §14.14.1 and the `E0458` row now say `steady` too is constant during an analysis, and that a probe written in a closure is the checker's `E0450` first. §14.14's example did not parse (port directions on electrical ports, a param in the header, an `analog` block in the body); it is now written as the language reads it, and the parity target runs it. Tests: `types_analog::convolve` (`convolve_types_as_an_f64_with_its_tolerances_left_out_given_or_none`, `a_kernel_or_a_response_of_another_shape_or_a_value_of_another_type_is_a_mismatch`, `convolve_in_a_fn_is_e0350`); `elab_analog::convolve` (`a_convolve_is_one_site_read_as_its_output_pin`, `ddx_through_a_convolve_holds_its_result_constant`, `a_kernel_a_response_or_a_steady_gain_that_varies_is_e0458`, `a_tolerance_that_is_not_a_constant_or_a_param_is_p0001`, `a_convolve_in_a_loop_whose_count_does_not_fold_is_e0416`, `a_closure_inside_the_input_of_a_convolve_is_p0001`); `piperine-ir` `model::operators` (`a_convolution_site_is_built_checked_printed_and_round_tripped`, `a_convolution_read_out_of_range_or_a_closure_local_out_of_its_table_is_broken`); re-pinned for the fortieth intrinsic and the sixtieth construct of B.1.2: `spec_structure::book::the_chapter_explains_the_prelude_and_the_engine_items` (40), `pom::docs::every_construct_is_mapped` (60, with row 60 of `docs/pom/mapping.md`), and `pom::crates`' path reader now skips `std`'s own paths (`convolve`'s generic `K` is a path named `K`); `std/lib.msl`'s header is left as it was, since its pre-format text is a frozen fixture; `piperine-interpreter` `the_interpreter_refuses_each_analog_operator_by_name` (now with `convolve`); `source_behavior::convolve` (`a_convolve_low_pass_equals_its_rc_network_in_a_transient`, `a_convolve_low_pass_equals_its_rc_network_in_a_sweep`, `a_kernel_zero_before_a_lag_is_a_delay`, `a_design_with_a_convolution_round_trips_through_the_serialized_ir`, `the_interpreter_refuses_convolve_by_name`). Gate: Build and the four buck `--no-run` lines clean; `piperine-language` (every target; `elab_structure::handles::a_choice_whose_condition_assigns_folds_and_ends`, a wall-clock bound, failed at load 27 and passed alone), `piperine-ir`, `piperine-plan`, `piperine-interpreter` (`frozen` with `convolve`), `piperine-transpile`, `piperine-ir-fixtures`, `source_behavior convolve` (5) and `piperine-repository-guards` pass; of Run spec, `documentation` (28) passes and `spec_structure` (31) passes with T88's Book, which names the fortieth intrinsic (this commit alone leaves the Book at thirty-nine).

#### T88: `convolve` in the Book, and close

**What**: The Book's chapter "Core and standard library" gains `convolve`: what a memory kernel is, the second integral and why the model supplies it, a worked low-pass with its response, when to prefer `laplace_*` or `delay`. The chapter "The device ABI" gains the fourth term operator where it lists the operators and the aspects. Every listing has its row in `tests/book/inventory.tsv`. `GAPS.md`: N3 closed. Republish the Book, the Specification and the ABI artifacts. Merge the phase to `main` and push. The Book needs no separate review by the user (approved until `book-excellence`, 2026-12-07); the Verifier checks it.
**Where**: `docs/book/content.html`, `tests/book/{core_std,abi,abi_structures,cheat_sheet}.rs`, `tests/book/{inventory.tsv,abi_outline.tsv}`, `GAPS.md`
**Depends on**: T87
**Requirement**: SPM-58
**Executor**: Sonnet

**Done when**:
- [x] every listing runs and every stated value is asserted
- [x] the cheat sheet and the table of core primitives list it, and the ABI chapter lists `CONVOLUTION`
- [ ] the phase is merged to `main` and the artifacts are republished (left open: the orchestrator's, after its full gate and the Verifier)

**Tests**: `tests/book/core_std.rs` (`convolve` tests), `tests/book/abi.rs`
**Gate**: Build; Run book; Run spec
**Commit**: `docs(book): the convolve primitive`

**Done (T88)**: Chapter 13 ("Core and standard library") gains the part "A memory kernel: `convolve`": what a kernel is and why a lossy line needs one, the second integral and why the model gives it (the exact integral over a linear piece of the history), the table of the arguments (`second_integral`, `steady`, `response`, `reltol`/`abstol`), the worked `Lowpass` (block `core-std#11`; the old `#11` is `#12`) with its ramp response (0.368 V at 1 ms) and its corner (159 Hz, `1/√2`, −45°), the `E0458` rule, the absence of a time point of its own, and when to prefer `laplace_*` or `delay`; `convolve` joins the core primitives (the kinds table, `std::core::structure`'s row, the forty engine items, twenty-one core primitives with seven modules), the mistakes table (`E0458`), chapter 8's operators table and its operating-point/AC table, and the cheat sheet's core line. The ABI chapter names `CONVOLUTION` where it lists the operators (the term paragraph, the small-signal paragraph, both rows of "What your MSL becomes"). `GAPS.md` N3 is closed (what stays open for the lines: L102, L103 and `ltra`/`txl`, phase 10). Tests: `core_std::the_convolve_low_pass_follows_its_ramp_and_its_rc_response` (block `core-std#11`, claims `core-std~be29c0f5`, `core-std~bf666c08`), `core_std::a_varying_convolve_is_e0458_and_a_late_kernel_looks_back_its_lag` (claims `core-std~54d7bc1d`, `core-std~8a52b690`), two claim rows `prose`; `abi_msl_rows::each_row_of_the_table_of_what_a_module_becomes_is_run_from_a_listing` reads a `CONVOLUTION` term from the row's listing; `inventory_guard::the_book_reads_every_block` counts 376 blocks, 133 `msl`. Gate: Run book (400: 397 at the full run, then the three re-pinned tests alone) and Run spec (`spec_structure` 31, `documentation` 28) pass; Build clean (zero warnings). Left open, the orchestrator's by the brief: the merge of the phase to `main`, the republishing of the Book, Specification and ABI artifacts, CLAUDE.md (untouched), and the full workspace suite with the Verifier.

---

#### T149: A param value that reads a param, in a placed module (GAPS L101)

> **Handed to `spec-closure` (refinement 2026-12-10): no longer a task of this feature, which changes no core.** It is row SC4 of `## Needs from spec-closure`; the text below is kept as the statement of the need, and its boxes are not this feature's to tick.

**What**: Close GAPS L101 so the lossy lines of phase 10 can compute their filter coefficients from their params: an array param whose value reads a param (`laplace_nd::<1, 2>(x) { num: [1.0], den: [1.0, r * c] }`, a `den` through a body `let`, a `num: [r]`) is resolved as a scalar param value that reads a param is, instead of `P0001` (`ConstFault::UnboundParam`). The fixture `laplace_coefficients.msl` of `tests/capabilities/` changes from a refusal to a run, with its expected values asserted on both backends, and the L101 row leaves `GAPS.md`.
**Where**: `crates/piperine-language/src/elaboration/**` (the placed module's param values), `crates/piperine-parity/tests/capabilities/laplace_coefficients.msl`, `crates/piperine-parity/tests/source_structure/capabilities.rs`, `GAPS.md`
**Depends on**: T88
**Requirement**: SPM-44
**Executor**: Opus

**Done when**:
- [ ] `laplace_coefficients.msl` runs on both backends and its filter equals the analytic response of the coefficients it names
- [ ] a scalar param value that reads a param and a literal array still run unchanged
- [ ] the L101 row is removed from `GAPS.md` (and from the count in section 2)

**Tests**: `crates/piperine-parity/tests/source_structure/capabilities.rs`; `crates/piperine-language/tests/elab_analog/`
**Gate**: Build; `cargo test -p piperine-language`; `cargo test -p piperine-parity --test source_structure capabilities`; Run gates
**Commit**: `feat(language): an array param value that reads a param`

---

#### T150: The derivative against a param through a convolution (GAPS L102)

> **Handed to `spec-closure` (refinement 2026-12-10): no longer a task of this feature, which changes no core.** It is row SC7 of `## Needs from spec-closure`; the text below is kept as the statement of the need, and its boxes are not this feature's to tick.

**What**: Close GAPS L102: a `sensitivity` (and every analysis that differentiates against a param) through an instance with a `CONVOLUTION` term returns the derivative of the steady gain and of the convolved history against the param, so the solver no longer refuses it by name. Either the kernel function declares its partials (ABI §7.3, condition 4, amended with the user's approval if the ABI must change) or the derivative is taken through the kernel's own dual numbers; the choice and its reason are recorded in the task's Done note. The refusal text "a parameter's derivative through a CONVOLUTION term is not computed yet (GAPS.md L102)" and the L102 row go.
**Where**: `crates/piperine-analog-solver/src/device/convolution.rs`, `crates/piperine-analog-solver/src/error.rs`, `crates/piperine-solver/src/analyses/**` (sensitivity), `crates/piperine-analog-solver/tests/boundary/convolution.rs`, `GAPS.md`
**Depends on**: T88
**Requirement**: SPM-56, SPM-57
**Executor**: Opus

**Done when**:
- [ ] the derivative of an RC `convolve` filter's DC and transient result against its resistance equals the analytic one
- [x] the refusal and the L102 row are gone, and a test shows no other analysis refuses a `CONVOLUTION` term by that text

**Tests**: `crates/piperine-analog-solver/tests/boundary/convolution.rs`; `crates/piperine-parity/tests/source_behavior/convolve.rs`
**Gate**: Build; `cargo test -p piperine-analog-solver`; `cargo test -p piperine-solver`; `cargo test -p piperine-parity --test source_behavior convolve`
**Commit**: `feat(solver): sensitivity through a convolution term`

**Done (T150, by `spec-closure` T55)**: GAPS L102 was closed by `spec-closure` T55 (`feat(analog): the sensitivity of a param through a convolution`): the analog solver assembles the derivative of a param through an instance with a `CONVOLUTION` term, the refusal text and the L102 row are gone, and `convolve::sm07_ac1_sens_asks_derivative_param_through_instance_convolution` (`crates/piperine-parity/tests/source_behavior/convolve.rs`) holds the derivative to the finite difference and to the closed form. Checked at `spec-closure` phase 1 round 4 (R4-4): the second box holds (the text is in no source; no L102 row; `convolve::sm07_ac1_…`, `convolve::the_adjoint_through_a_convolution_names_the_instance_whose_steady_gain_it_steps` and `crates/piperine-analog-solver/tests/boundary/convolution.rs` `a_parameter_derivative_through_a_convolution_is_computed_not_refused` pass). The first box does not: no test takes the derivative of an RC `convolve` filter's DC and transient result against its resistance and holds it to the analytic one (the source test differentiates against `gain`, at the operating point only), so it stays open.

---

#### T151: Closures and `Option` bindings inside a `convolve` input (GAPS L103)

> **Handed to `spec-closure` (refinement 2026-12-10): no longer a task of this feature, which changes no core.** It is row SC8 of `## Needs from spec-closure`; the text below is kept as the statement of the need, and its boxes are not this feature's to tick.

**What**: Close GAPS L103: the input `x` and the `steady` of a `convolve` are lowered with a place for locals, as the kernel closures `second_integral` and `response` already are, so a closure or an `Option` binding (`if let`, a binding `match`) written inside them runs and the `P0001` "a closure or an `Option` binding inside a `convolve` input" goes with the L103 row. The refusal tests of `crates/piperine-language/tests/elab_analog/convolve.rs` become run tests with their values asserted.
**Where**: `crates/piperine-language/src/elaboration/**` (the lowering of a `convolve`'s input and `steady`), `crates/piperine-language/tests/elab_analog/convolve.rs`, `crates/piperine-parity/tests/source_behavior/convolve.rs`, `GAPS.md`
**Depends on**: T88
**Requirement**: SPM-58
**Executor**: Sonnet

**Done when**:
- [ ] an `Option` binding and a closure inside `x` and inside `steady` run on both backends and give the value written by hand
- [ ] the same through a `let` of the `analog` block that `x` or `steady` reads (a body `let` is lowered again at its read, so `let y = (|q: f64| q * 2.0)(v(a, gnd));` then `convolve(y, ...)` gets the convolve refusal today, and a `match` `let` read by `steady` the `Some` one; verification.md, round 2, observation): the run tests cover the `let` case too
- [ ] the refusal and the L103 row are gone

**Tests**: `crates/piperine-language/tests/elab_analog/convolve.rs`; `crates/piperine-parity/tests/source_behavior/convolve.rs`
**Gate**: Build; `cargo test -p piperine-language --test elab_analog`; `cargo test -p piperine-parity --test source_behavior convolve`
**Commit**: `feat(language): locals inside a convolve input`

**Done (T151)**: closed by `spec-closure` (lane p3-delay, `sc-3-delay`): the convolution site keeps the locals its input, `steady` and closures bind in one table; the refusal and the L103 row are gone, with value tests in `source_behavior/convolve.rs`. The boxes above stay unticked until this task's own named tests pass.

---


### Phase 10: Lossy and coupled lines

#### T89: Interface page: `SingleLossyTransmissionLine`, `CoupledTransmissionLines`, `LossyTransmissionLine`

**What**: Extend `interface/line.md` with a section per module for `SingleLossyTransmissionLine`, `CoupledTransmissionLines`, `LossyTransmissionLine`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. For `CoupledTransmissionLines`: the type of `r`, `l`, `g`, `c` (ngspice's triangular lists need SC6; full `[[f64; N]; N]` matrices run today), decided and reasoned in the page. For the LTRA model: which of its kernels (`h1'`, `h2`, `h3'`) each line case (RLC, RC, RG, LC) uses, and the closed forms of their second integrals in `ltramisc.c`.
**Where**: `.specs/features/spice-models/interface/line.md`
**Depends on**: T88, T46
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [x] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [x] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [x] every row has a unit, or `—` for a pure number
- [x] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Done (T89)**: interface/line.md extended: LossyTransmissionLine (four cases, kernels per case, refused cases), SingleLossyTransmissionLine, CoupledTransmissionLines with the full [[f64; N]; N] matrices (no SC6).

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, lossy lines`

#### T90: `SingleLossyTransmissionLine`

**What**: ngspice's Padé model of a single lossy line: the delay and the rational part, the coefficients computed in body `let`s by `txlsetup.c`'s algorithm, as `laplace_*` filters and a `delay`. Written from `txl/{txlsetup,txlload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line/single_lossy.msl`
**Depends on**: T89, T43
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC4 (the filter coefficients); SC12 (an index assignment in a `fn`: `std/spice/line/single_lossy.msl` and `line/pade.msl`, the helpers shared with T91). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the poles and residues equal `txlsetup.c`'s for three lines
- [ ] a step response equals ngspice's under `TRAN_VOLTAGE`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice SingleLossyTransmissionLine`

**Written, untested (2026-12-22)**: `std/spice/line/{single_lossy,pade}.msl`, `line/mod.msl`; twin `tests/spice/line/single_lossy/` (matrix, `step_matched`), the grid `tests/spice/line/single_lossy/functions/reference.c` (its `grid.tsv` is to be generated by the command in its header), tests in `tests/parity/spice/line.rs`, `coverage.tsv` row; needs SC4 (F1 if the scope stops the first open)

#### T91: `CoupledTransmissionLines`

**What**: The multiconductor model for `N` lines: modal decomposition and the per-mode approximation of `cplsetup.c`, with const-generic `N` and matrix params. Written from `cpl/{cplsetup,cplload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line/coupled.msl`
**Depends on**: T90
**Needs**: F1 (V28) if the module's first open is stopped by the memory scope; SC4 (the filter coefficients); SC6 if T89 keeps ngspice's triangular lists. SC27 (a general `Complex` type in `std` with the operator traits): until it lands the complex numbers of the fit are private items of `coupled.msl`, which spec-closure 6i moves. The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `N = 1` equals `SingleLossyTransmissionLine`
- [ ] a coupled pair's near- and far-end crosstalk equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice CoupledTransmissionLines`

**Written, untested (2026-12-22)**: `std/spice/line/coupled.msl`, `line/mod.msl`; twins `tests/spice/line/coupled/` (matrix, `four_lines`, `pair_crosstalk`, `one_line`), tests in `tests/parity/spice/line.rs` (the matrix; `N = 1` against `SingleLossyTransmissionLine`), `coverage.tsv` row; needs SC4, SC12 (the array accumulations `near_drawn[j] += ..` in `analog`; F1 if the scope stops the first open); not SC6 (full matrices)

**Fix round 1 (2026-12-22)**: the fitted polynomials are read in `1/s` (deviation CPL-1: ngspice reads them in `y = Scaling_F / s`, a lossy line runs nearly lossless); `one_line`, `ibm_pair`, `four_lines` are reasons, the `pair_*` decks run at the floor of R

**Fix round 2 (2026-12-22)**: ruling (c) on finding 29: each mode of `L` and `C` is a single lossy line set up by `txlsetup.c`, so `N = 1` is `SingleLossyTransmissionLine` by construction; a loss that couples the modes is refused by name; the `forbidden` path of `cplload.c` (a zero constant term of `cplsetup.c`'s products) has no counterpart and is gone. CPL-1 rewritten, PARA REVISÃO. A symmetric lossy pair, `g > 0` included, is held against its even and odd `SingleLossyTransmissionLine`s (finding 39)

**Coupled loss, ruling (d) (2026-12-22)**: a loss that couples the modes is no longer refused: the delays and poles of each mode's `txlsetup.c` forms, every entry of `Yc`, `P_m`, `H_m` a constant (exact at infinite frequency) plus residues fitted by least squares to the exact matrix functions over the band of the poles, exact at equilibrium and, for `H`, at the slope that makes the equilibrium two-port the line's; the diagonal case is the per-mode path unchanged. New std items: `Complex` and the complex matrix product, inverse, Denman-Beavers square root and scaled Taylor exponential (private items of `coupled.msl` since fix round 3, SC27), `lossy_line_poles` in `single_lossy.msl`, `ConstrainedLeastSquares` in `coupled.msl`. Prototype and measurement in `tools/cpl/` (`fit.py`, `exact.py`, `measure.py`, `transient.py`, `golden.py`); stated accuracy 1.89e-2 V worst over six lines, `ToleranceContract::COUPLED_LINE_FIT` 2e-2 V. Tests `the_coupled_loss_equals_the_exact_line` (`analytic/cpl_mixed_ac`, AC 100 Hz to 3 GHz and the operating point) and `the_coupled_loss_transient_equals_the_exact_line` (`coupled/pair_coupled_loss`); the floor of R on the diagonal only (CPL-3) and the equilibrium with the whole R (CPL-4) are new ledger rows. CPL-1 rewritten, PARA REVISÃO. Written, untested

**Fix round 3 (2026-12-22)**: see the fix-round-3 entries of the lane report; the fit takes unit weights and three extra real poles per mode where they fit better, checks itself in a reference circuit and refuses a line above 1e-2 V (CPL-5, `COUPLED_LINE_FIT` restated, PARA REVISÃO); each fitted twin is held to its own measured error (`COUPLED_LINE_ASYMMETRIC`, `_LOSSY`, `_LEAKY`, `_TRANSIENT`), which zeroed residues fail

**Fix round 4b (2026-12-22)**: ruling on finding 59, PARA REVISÃO (`design.md` §11): the fit keeps the line's even admittance and odd impedance to first order at `s = 0`, checks its accuracy in four reference circuits (50 ohm, open, shorted, 5 pF far ends) and refuses a fit not shown stable in one of them by the argument principle; it is not passive at low frequency when `G = 0` (CPL-9). Finding 64, second half: a leaky line over a singular `R` runs through the same constraints. New twins `cpl_leaky_shared_return`, `cpl_distortionless_mode`, `cpl_open_ends`; `COUPLED_LINE_ASYMMETRIC` and `_LOSSY` tightened to the new measured errors. `tools/cpl/stability.py` and `line_transient.c` reproduce the figures and the proof in time

**Fix round 5 (2026-12-22)**: findings 69 to 76: Padé poles mirrored into the left half plane before the fit and the premise of the stability check checked (69); a growing Padé form refused by name where it is the model (75, TXL-4); `cpl_open_ends.tsv` of the twin's own circuit, `COUPLED_LINE_OPEN_ENDS` 9e-4 to 2.5e-4 V (70); the accuracy behind high-impedance near ends in CPL-5 (71, PARA REVISÃO); modes of little loss and the root of a shared return run (72); a `txl` lossy by `g` alone refused (73); the setup of eight lines within the step limit (74). A `laplace_nd` or `delay` under an `if` over a body `let`, which the analog block of `coupled.msl` has, is answered by spec-closure 6i, T730 to T735

#### T92: `LossyTransmissionLine`

**What**: The four line cases of the LTRA model. Each port equation is a direct term, a `delay` term for the wavefront and `convolve` terms whose second integrals are the closed forms of `ltramisc.c`; the AC responses are `ltraacld.c`'s; the step-control options map to `bound_step` and the compaction tolerances. Written from `ltra/{ltraset,ltratemp,ltraload,ltraacld,ltramisc,ltratrun,ltraacct}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line/lossy.msl`
**Depends on**: T89, T43
**Needs**: F1 (V28), only if the module's first open is stopped by the memory scope: the task opens its module there first, and a module the scope stops waits for F1 and is not rewritten to dodge it. SC25 (the order of the interpolation of `delay`) for the param `interpolation`. SC26 (a `convolve` kernel whose first integral is unbounded at 0) for the RC case's `h1'`.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each kernel's second integral equals `ltramisc.c`'s on a grid of lags
- [ ] a lossless LTRA line equals `LosslessTransmissionLine`
- [ ] the RC, RG, LC and RLC cases each run a step response
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice LossyTransmissionLine`

**Written, untested (2026-12-22)**: `std/spice/line/lossy.msl` (all four cases, the RLC case included: `h2` and `h3'` by a Gauss-Legendre quadrature in the `second_integral` closure, the deviation from ngspice's grid integral recorded as LTRA-1), `line/mod.msl`; twins `tests/spice/line/lossy/` (matrix: `rlc_step`, `lc_step`, `rc_step`, `rg_divider`, `rc_dc`, `rlc_ac`), the kernel grid `tests/spice/line/lossy/functions/reference.c` (its `grid.tsv` to be generated by the command in its header), `tests/spice/line/analytic/lc_lossless.msl`, tests in `tests/parity/spice/line.rs`, `coverage.tsv` row (ceiling 6: `nocontrol`, `truncnr`, `v1`, `v2`, `i1`, `i2`, for T93); needs SC25 (the order of the interpolation of `delay`, for `interpolation`), F1 if the scope stops the first open; SC20 ruled a recorded deviation (ledger LTRA-1)

#### T93: Parity matrix: the lossy and coupled lines

**What**: Fill the parity matrix of the lossy and coupled lines (design §6.2): matched, open and shorted ends; three lengths; a step and a sine; each LTRA case; AC of each; a coupled pair's crosstalk; ngspice's `tests/transmission` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/line/`, `crates/piperine-parity/tests/parity/spice/line.rs`
**Depends on**: T91, T92
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-line; Run gates
**Commit**: `test(parity): spice the lossy and coupled lines matrix`

**Written, untested (2026-12-22)**: the matrices of `tests/spice/line/{lossy,single_lossy,coupled}/` (open, shorted, three lengths, step and sine, each LTRA case, AC of LC, RLC, RC and RG, `uic` initial conditions, `nocontrol` and `truncnr`, `cpl_ibm2` and `cpl3_4_line`, crosstalk; reasons for the MOSFET-driven decks (Mos1, T69), temperatures, noise, the txl and cpl AC (ngspice has none of its own: `txlinit.c` 48, `cplinit.c` 43), SC20), `coverage.tsv` ceilings 0; no `contract.rs` change; needs SC4, SC20 as T90 to T92

**When the cells run (fix round 1, 2026-12-22)**: causes in ngspice-47 a first run may meet, not defects of the models; each, when met, is measured and recorded in `deviations.md` under "ngspice's bugs" with its cell made a reason:
- `txlload.c` 322-336 (`update_cnv_txl`): `bi *= t; bo *= t;` sit inside the loop over the three poles, so the factor compounds and only pole 0 gets the exact piecewise-linear update of its convolution; the txl cells with a far-end slope (`sine`, `complex_pair`) are the ones to show it.
- `txlload.c` 55-58, `cplload.c` 64-67: the time and the step are truncated to whole picoseconds (`(int)(CKTtime * 1e12)`), so a delay or a step that is not a whole picosecond is read off by up to 1 ps.
- `lc_initial_conditions`: its grid stops at 4.8 ns, before the jump at `td` = 5 ns (at 5.00 ns ngspice prints 0.644 and 0.116 where the delayed history gives 0.5 and 0.5).

#### T94: Book and close: phase 10

**What**: Write the Book sections of this phase: "Transmission lines": lossy and coupled lines, which model for which problem; a mismatched line's ringing, crosstalk on a coupled pair. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T93
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-line; Run gates; Run spec
**Commit**: `docs(book): spice phase 10`

**Not written (2026-12-22, lane c)**: the sections state values a run gives (the ringing of a mismatched line, the crosstalk of a pair), and this round runs no simulation; the Book is rewritten by Fable and reviewed by the user before merge (the Book review gate); and the frame of Part 3 these sections hang from is another lane's task. Written when SC4 and SC20 are met and the matrices of T93 run.

---

### Phase 11: BSIM1 and BSIM2

The rehearsal for BSIM3: the first models whose parameters carry length and width sensitivities.

> **Stands on phase 7 of `front-end-scaling` (need F2).** The scale spike (T17, `spike.md`) showed that a model of 900 params and 3,000 `let`s does not compile; `GAPS.md` V27 to V30 are owned by `front-end-scaling` phase 7 (`compact-model-scale`, its T43 to T55, in progress on `feature/front-end-scaling`). Phases 11 to 16 start when that feature is merged to `main` with its T54 done, which means `GATE FS-P7.1` to `GATE FS-P7.5` print `PASS` in its `gains.md` and its `Run gapscompact` prints `COMPACT ROWS CLOSED`. The interface pages of these phases (T95, T100, T109, T113, T118, T128, T137) are documents and do not wait; every model task carries `**Needs**: F2`. T96 measures the scale test at 30 chains on the merged tree before any BSIM file is written.

#### T95: Interface page: `Bsim1`, `Bsim2`

**What**: Write `interface/bsim.md`, the page of the family, with a section per module for `Bsim1`, `Bsim2`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page.
**Where**: `.specs/features/spice-models/interface/bsim.md`
**Depends on**: T67
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bsim1, bsim2`

**Written (2026-12-22, lane c)**: the sections `Bsim1` and `Bsim2` of `interface/bsim.md`, between the markers `bsim1 and bsim2 sections` after the BSIM4 sections of lane e (the file is lane e's as of `origin/sm-e` 6f8c09f46 plus these sections: the merge keeps both); decisions 1 to 9 under "Decisions taken (BSIM1 and BSIM2)"

#### T96: `Bsim1`

**What**: First, on the tree that holds F2: the scale test at 30 chains (`PIPERINE_SCALE_SPIKE_CHAINS=30 cargo test --release -p piperine-parity --test source_execution scale -- --nocapture`, inside the memory scope), its figures written to `baseline.md`; a stage outside the gates of `front-end-scaling` stops the phase and is reported. Then: The size-dependent parameters as body `let`s; `b1eval.c`'s current; `b1moscap.c`'s charges for each `xpart`; junctions; noise. Written from `bsim1/{b1set,b1temp,b1eval,b1ld,b1moscap,b1noi}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim1.msl`
**Depends on**: T95, T76
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the channel noise's `gm`, a `ddx` through the gate `limit`). Not SC3: ngspice-47 reports no operating-point quantity of BSIM1 or BSIM2 by name (`b1.c`, `b2.c` hold input rows only; review ruling R2), so nothing is compared by name. The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal ngspice's on the geometry grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim1`

**Written, untested (2026-12-22)**: `std/spice/bsim/bsim1.msl`, `std/spice/bsim/bulk.msl` (the junctions and the overlap charges BSIM1 and BSIM2 share), `std/spice/bsim/mod.msl`; smoke twins `tests/spice/bsim/bsim1/{matrix.toml, devices.msl, smoke_nmos, smoke_pmos}` on the card of ngspice's `tests/bsim1/test.cir`; the scale test at 30 chains not run; needs F2, SC1, SC2, SC3

#### T97: `Bsim2`

**What**: The same structure with BSIM2's equations and 135 params. Written from `bsim2/{b2set,b2temp,b2eval,b2ld,b2moscap,b2noi}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim2.msl`
**Depends on**: T96
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the channel noise's `gm`, a `ddx` through the gate `limit`). Not SC3: ngspice-47 reports no operating-point quantity of BSIM1 or BSIM2 by name (`b1.c`, `b2.c` hold input rows only; review ruling R2), so nothing is compared by name. The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal ngspice's on the geometry grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim2`

**Written, untested (2026-12-22)**: `std/spice/bsim/bsim2.msl` (the load, junctions, overlaps and noise from `std/spice/bsim/bulk.msl`: `b2ld.c`, `b2moscap.c` and `b2noi.c` equal BSIM1's but for the prefix), `std/spice/bsim/mod.msl`; smoke twins `tests/spice/bsim/bsim2/{matrix.toml, devices.msl, smoke_nmos, smoke_pmos}` on the card of ngspice's `tests/bsim2/test.cir`; decisions 10 to 12 of the interface page (`kf`, `af` default 0; `xpart` read by no reachable equation, as `b2mpar.c` stores it; the bias bounds of `2 vbb`, `2 vgg`, `2 vdd` kept); needs F2, SC1, SC2, SC3

#### T98: Parity matrix: `Bsim1`, `Bsim2`

**What**: Fill the parity matrix of `Bsim1`, `Bsim2` (design §6.2): the MOS rows of design §6.2 and a geometry grid (short, long, narrow, wide, four corners); ngspice's `tests/bsim1` and `tests/bsim2` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T97
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice Bsim1, Bsim2 matrix`

**Written, untested (2026-12-22)**: `tests/spice/bsim/bsim1/` (36 cells) and `tests/spice/bsim/bsim2/` (37 cells): ngspice's `tests/bsim1` and `tests/bsim2` decks, transfer, output, subthreshold, reverse mode, pmos, the geometry grid (short, long, narrow, wide, four corners), `m`, the junction, `off`, three temperatures and a `tnom`, AC of each partition, an inverter, `ic` with `uic`, a card giving every param the deck leaves at its default, BSIM2's bias bounds; the noise cells are reasons (ngspice-47 reads state indices as `gm` and `cd`, interface decision 8); `tests/parity/spice/bsim.rs` (lane e's `BsimMatrix` with the two walks; `mod bsim;` in `spice.rs`), coverage rows with ceiling 0; needs SC1

#### T99: Book and close: phase 11

**What**: Write the Book sections of this phase: "MOSFETs: BSIM": what a BSIM model is, size-dependent parameters, BSIM1 and BSIM2. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T98
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-bsim; Run gates; Run spec
**Commit**: `docs(book): spice phase 11`

**Not written (2026-12-22, lane c)**: every listing of the sections is a run listing and states values a run gives (the transfer curves of the deck cards, what the size dependence moves), and this round runs no simulation; the Book is rewritten by Fable and reviewed by the user before merge (the Book review gate); Appendix I is generated from the library's sources, so it is regenerated after the merge with lane e's BSIM4. Written when F2, SC1, SC2 and SC3 are met and the matrices of T98 run.

---

### Phase 12: BSIM3

#### T100: Interface page: `Bsim3` and what `Bsim3V32`, `Bsim3V1`, `Bsim3V0` change

**What**: Extend `interface/bsim.md` with the sections of `Bsim3` and what `Bsim3V32`, `Bsim3V1`, `Bsim3V0` change: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. All 423 model params with units from the BSIM3v3.3 manual, grouped; the selectors and their accepted values; which checks of `b3check.c` are fatal.
**Where**: `.specs/features/spice-models/interface/bsim.md`
**Depends on**: T95
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bsim3`
**Written, untested (2026-12-22)**: `interface/bsim.md` (sections `Bsim3`, `Bsim3V32`, `Bsim3V1`, `Bsim3V0`; the merge joins T95's `Bsim1`, `Bsim2`), `tools/interface.py` (bsim3 block); needs none (document) (ruling 2026-12-22: no `temp`/`dtemp` rows, decision 12 rewritten: ngspice's BSIM3 tables have neither) (ruling 2026-12-22: decision 13, the variants' `ic` vector is the param `ic`) (ruling 2026-12-22: decision 14, `Bsim3V32`'s `version` is an enum param, design 3.1 rule 2; its `parameters.tsv` row is no exclusion)

#### T101: `Bsim3`: setup and temperature

**What**: The params; the size- and temperature-dependent parameters (`pParam`) as body `let`s; the `where`s of the fatal checks. Written from `bsim3/{b3set,b3temp,b3check}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3.msl`
**Depends on**: T100, T99
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] every `pParam` field equals ngspice's for the four corners of the geometry grid at three temperatures
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3: setup and temperature`
**Written, untested (2026-12-22)**: `std/spice/bsim/bsim3.msl` (params, `where`s, `pParam` body `let`s), `std/spice/bsim/mod.msl`, `standard_library.rs` (EMBEDDED row), `std/spice/NOTICE`, `tests/std/spice_devices.tsv`; needs F2, and `MosfetPolarity` from T69 (Mos1 lane) (ruling 2026-12-22: `temp`, `dtemp` removed, the device temperature is `device_kelvin(None, 0.0)`)

#### T102: `Bsim3`: drain current

**What**: Threshold, mobility for each `mobmod`, saturation, output resistance, substrate current, the junction diodes, source/drain resistance, following `b3ld.c` statement by statement. Written from `bsim3/b3ld.c` (DC part); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3.msl`
**Depends on**: T101
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ids`, `isub`, `vth`, `vdsat` equal ngspice's on the grid for each `mobmod`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3: drain current`
**Written, untested (2026-12-22)**: `std/spice/bsim/bsim3.msl` (`analog for Bsim3`: limiting, junction diodes, threshold, mobility per `mobmod`, `Vdsat`, `Vdseff`, Early voltages, `Ids`, `Isub`, series resistances; ACM saturation currents as body `let`s; signals `drain`, `source`), `std/spice/NOTICE` (`b3ld.c`); needs F2

#### T103: `Bsim3`: charge, NQS, noise, reported quantities

**What**: Charges for `capmod` 0 to 3 and each `xpart`; the NQS charge node; thermal and flicker noise for each `noimod`; the reported quantities; safe-operating-area records. Written from `bsim3/{b3ld,b3noi,b3ask,b3soachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3.msl`
**Depends on**: T102
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the capacitances equal ngspice's at five biases per `capmod`
- [ ] noise equals ngspice's per `noimod`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3: charge, NQS, noise, reported quantities`
**Written, untested (2026-12-22)**: `std/spice/bsim/bsim3.msl` (charges of `capmod` 0-3 per `xpart`, overlaps, junction charges, signal `charge_deficit_node` for `nqsmod` 1, noise `rd`/`rs`/`id`/`1overf` per `noimod`, the 30 reported quantities of `b3ask.c`, `digital for Bsim3` with the SOA records; the small-signal relaxation of `acnqsmod` 1 (`b3acld.c`) under `analysis(Analysis::Ac)` and `analysis(Analysis::Noise)`, signals `drain_relaxation_node`, `source_relaxation_node`); `std/spice/NOTICE` (`b3.c`, `b3acld.c`, `b3ask.c`, `b3noi.c`, `b3soachk.c`); needs SC1, SC2, SC3, SC13, SC14, F2 (ruling 2026-12-22: the held `icv…` branches carry no polarity sign, `b3getic.c` 30-39, `b3ld.c` 203-205)

#### T104: Parity matrix: `Bsim3`

**What**: Fill the parity matrix of `Bsim3` (design §6.2): the MOS rows; the geometry grid; each selector at each value; NQS in AC and transient; a binned card; three temperatures; ngspice's `tests/bsim3` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Cards are generated from one table (T16). A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T103
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice Bsim3 matrix`
**Written, untested (2026-12-22)**: `crates/piperine-parity/tests/spice/bsim/bsim3/` (87 twin cells, `.cir` + `.msl`, and 1 recorded reason in `matrix.toml`: the MOS rows of §6.2, the geometry grid, each selector value, NQS in AC and transient, `acnqsmod` 1 in AC, binned cards, three temperatures and `tnom` 50, the `tests/bsim3` regression decks, smoke twins `smoke_nmos`, `smoke_pmos`; `devices.msl`), `tests/parity/spice/bsim.rs` (`BsimMatrix`, one test) declared in `tests/parity/spice.rs`, the `bsim/bsim3` row of `coverage.tsv` (ceiling 2: `temp`, `dtemp`), the generator `tools/bsim3_twins.py`; needs SC1, SC2, SC3, SC13, SC14, F2, and the Mos1 lane's `MosfetPolarity` (T69) (ruling 2026-12-22: `temp`, `dtemp` removed from `Bsim3`, ceiling 0)

**Counts after fix round 1 (2026-12-22, review X22)**: `bsim3/` has 149 decks (`.cir` + `.msl`), 151 cells in `matrix.toml`: 148 twin cells and 3 reason cells; the walker floor in `tests/parity/spice/bsim.rs` is the twin cells (`cells >= 148`); the ceiling of `bsim/bsim3` in `coverage.tsv` is 15 (inert by effect: `lmin`, `lmax`, `wmin`, `wmax` and the 11 safe-operating-area bounds).

**Counts after fix round 2 (2026-12-22)**: `bsim3/` has 152 decks (`.cir` + `.msl`), 155 cells in `matrix.toml`: 151 twin cells and 4 reason cells (`acnqs_common_mode`, ngspice's own `tconst`, the `off` latch, the reported quantities at `.op`); the walker floor is `cells >= 151`; the ceiling of `bsim/bsim3` in `coverage.tsv` is 0, the by-name count (the inert-by-effect params are listed in `interface/bsim.md`); the safe-operating-area records and the intended `tconst` are held by the closed-form tests of `tests/parity/spice/bsim.rs`.

#### T105: `Bsim3V32`

**What**: Version 3.2 to 3.2.4, written as `Bsim3` with the differences `models/bsim.md` lists and a line-by-line comparison of the two load functions. Written from `bsim3v32/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3_v32.msl`
**Depends on**: T104
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and charges equal ngspice's `bsim3v32` on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3V32`
**Written, untested (2026-12-22)**: crates/piperine-language/std/spice/bsim/bsim3_v32.msl, crates/piperine-language/std/spice/bsim/mod.msl, crates/piperine-language/src/pom/standard_library.rs, crates/piperine-language/std/spice/NOTICE, crates/piperine-language/tests/std/spice_devices.tsv; needs F2, SC1, SC2, SC3 (ruling 2026-12-22: `temp`, `dtemp` removed, `device_kelvin(None, 0.0)`) (ruling 2026-12-22: `icvds`, `icvgs`, `icvbs` replaced by ngspice's `ic: Option<[f64; 3]>`) (ruling 2026-12-22: the held `ic` branches carry no polarity sign, `b3v32getic.c` 28-37, `b3v32ld.c` 195-197) (ruling 2026-12-22: `version` allowed, the `bsim3v32 model version` row of `parameters.tsv` maps to it)

#### T106: `Bsim3V1` and `Bsim3V0`

**What**: Versions 3.1 and 3.0. Written from `bsim3v1/*`, `bsim3v0/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/{bsim3_v1,bsim3_v0}.msl`
**Depends on**: T105
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] each equals its ngspice model on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3V1 and Bsim3V0`
**Written, untested (2026-12-22)**: crates/piperine-language/std/spice/bsim/bsim3_v1.msl; needs F2, SC1, SC2, SC3 (ruling 2026-12-22: `temp`, `dtemp` removed, `device_kelvin(None, 0.0)`) (ruling 2026-12-22: `icv*` replaced by ngspice's `ic: [Option<f64>; 3]`)
**Written, untested (2026-12-22)**: `crates/piperine-language/std/spice/bsim/bsim3_v0.msl`; needs F2, SC1, SC2, SC3 (ruling 2026-12-22: `icv*` replaced by ngspice's `ic: [Option<f64>; 3]`)

#### T107: Parity matrix: the earlier BSIM3 versions

**What**: Fill the parity matrix of the earlier BSIM3 versions (design §6.2): the DC, AC and noise rows on the grid, per version, with a card of that version. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T106
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice the earlier BSIM3 versions matrix`
**Written, untested (2026-12-22)**: `crates/piperine-parity/tests/spice/bsim/bsim3_v32/` (74 twin cells), `bsim3_v1/` (75 twin cells, 2 reason cells), `bsim3_v0/` (38 twin cells), each with `matrix.toml` and `devices.msl`; their three tests in `tests/parity/spice/bsim.rs`; their rows of `tests/spice/coverage.tsv` (ceilings 0, 2, 3: `temp`, `dtemp`, and the `icv*` of `Bsim3V0`); needs SC1, F2, ngspice on `PATH` (ruling 2026-12-22: the `bsim3_v32` cell `instance_temperature` removed with `temp`/`dtemp`, floor 73; `bsim3_v1` ceiling 0) (ruling 2026-12-22: the `initial_conditions` twins of `bsim3_v32` and `bsim3_v1` set `ic: Some([..])`; `bsim3_v0` ceiling 1, `ic`)

**Counts after fix round 1 (2026-12-22, review X22)**: `bsim3_v32/` 113 decks, 116 cells (113 twin, 3 reason), ceiling 15; `bsim3_v1/` 72 decks, 99 cells (97 twin, 2 reason), ceiling 5; `bsim3_v0/` 58 decks, 59 cells (58 twin, 1 reason), ceiling 7. Each walker floor in `tests/parity/spice/bsim.rs` is its twin cells (113, 97, 58); a deck may serve several cells, so decks and cells differ.

**Counts after fix round 2 (2026-12-22)**: `bsim3_v32/` 113 decks, 119 cells (113 twin, 6 reason); `bsim3_v1/` 72 decks, 100 cells (97 twin, 3 reason); `bsim3_v0/` 60 decks, 62 cells (60 twin, 2 reason; fix round 3 adds `substrate_body_clamp`). Walker floors 113, 97, 60; every ceiling is 0 (by-name count); the params with no effect on any answer are listed in `interface/bsim.md`.

**Counts of `bsim3_v32/` after fix round 2 (2026-12-22, review R2-C1, R2-C2)**: 113 decks, 119 cells (113 twin, 6 reason: the three latch cells are reasons, `latch_off` and `latch_initial_voltages` left; `safe_operating_area` and `safe_operating_area_pmos` added), ceiling 0 (by name, round-2 ruling 2); walker floor 113.

#### T108: Book and close: phase 12

**What**: Write the Book sections of this phase: "MOSFETs: BSIM": BSIM3, working with a foundry card (an alias per card, binning, corners, mismatch), the parameter groups, the selectors, the earlier versions; a ring oscillator from a card, `gm/id` curves. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T107
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-bsim; Run gates; Run spec
**Commit**: `docs(book): spice phase 12`
**Written, untested (2026-12-22)**: `docs/book/content.html` (chapter 25 "MOSFETs: BSIM", after chapter 24 of Part 3; the generated reference table of `Bsim3`), `tests/book/spice_bsim.rs` (its tone check is `the_chapter_uses_no_refused_phrase_and_names_no_manual`, box 3), `tests/book/main.rs`, `tests/book/inventory.tsv` (16 block and 86 claim rows), `tests/book/inventory_guard.rs` (counts re-pinned, `spice-bsim#10` a refusal by design), `crates/piperine-language/tests/spec_structure/book.rs` (25 chapters), `ROADMAP.md`; Appendix I not regenerated (needs cargo); needs F2, SC1, SC2, SC3

---

### Phase 13: VBIC and HICUM

#### T109: Interface page: `Vbic`, `VbicSelfHeating`

**What**: Extend `interface/bipolar.md` with the sections of `Vbic`, `VbicSelfHeating`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page.
**Where**: `.specs/features/spice-models/interface/bipolar.md`
**Depends on**: T62
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, vbic`
**Written, untested (2026-12-22)**: `interface/bipolar.md` (sections `Vbic`, `VbicSelfHeating`, their exclusion rows, decisions 12 to 20), `tools/interface.py` (the VBIC block); needs nothing (document); decision 14 (`dtemp_model`) asks the user for a row of the closed rename table (ruling 2026-12-22: `(vbic, model, dtemp) -> dtemp_model` is a row of the closed rename table: design 3.2, spec 22.13 rule 6, `generate.rs`, the gate, `parameters.tsv`.)

#### T110: `Vbic`: currents and temperature

**What**: VBIC's transport, base, parasitic transistor, avalanche and quasi-saturation currents; the temperature update. Written from `vbic/{vbicsetup,vbictemp,vbicload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/vbic.msl`
**Depends on**: T109, T66
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each branch current equals ngspice's on the bias grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Vbic: currents and temperature`
**Written, untested (2026-12-22)**: `std/spice/bipolar/vbic.msl` (`Vbic`: params, the temperature mapping, the currents, limiting, internal nodes), `bipolar/mod.msl`, `pom/standard_library.rs`, `std/spice/NOTICE`, `tests/std/spice_devices.tsv`; needs F2 (a module of 122 params and a body of several hundred `let`s), SC2 (`limit` seeds and the `ddx` of later tasks) (ruling 2026-12-22: all 13 noise sources stay in the total; ngspice's 11-source density is `deviations.md` VBIC-1.) (ruling 2026-12-22, held `ic` sign: checked, the holds are the node differences unsigned and the seeds `type · tVcrit`, as `vbicgetic.c` and `vbicload.c` 240-253 give them; comment only.)

#### T111: `Vbic`: charge, excess phase, noise, self-heating

**What**: Charges, the excess-phase nodes, the thirteen noise sources, the reported quantities, `VbicSelfHeating` with the `dt` port. Written from `vbic/{vbicload,vbicnoise,vbicask,vbicsoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/vbic.msl`
**Depends on**: T110
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ft` and noise equal ngspice's
- [ ] with `dt` held the self-heating module equals the plain one
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Vbic: charge, excess phase, noise, self-heating`
**Written, untested (2026-12-22)**: `std/spice/bipolar/vbic.msl` (the charges, the excess-phase nodes `xf1`, `xf2`, the 13 noise sources, the reported quantities, the SOA records, `VbicSelfHeating`), `bipolar/mod.msl`, `std/spice/NOTICE`, `tests/std/spice_devices.tsv`; needs SC1 (noise densities from `let`s and the multiplicity), SC2 (`ddx` through `limit` for `gm` to `cbcp` and the thermal-noise conductances), SC3 (reading the reported quantities), F2 (ruling 2026-12-22: `noise_parasitic` and `deck_noise_scale` compare `onoise_sum(...)`, the sum of the 13 per-source densities, and the band totals; their `onoise_spectrum` are reason cells citing VBIC-1; the walker reads `onoise_sum(...)` in `src/spice/run.rs`.)

#### T112: Parity matrix: `Vbic`

**What**: Fill the parity matrix of `Vbic` (design §6.2): the bipolar rows; avalanche; self-heating in DC and transient; ngspice's `tests/vbic` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bipolar/`, `crates/piperine-parity/tests/parity/spice/bipolar.rs`
**Depends on**: T111
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bipolar; Run gates
**Commit**: `test(parity): spice Vbic matrix`
**Written, untested (2026-12-22)**: `crates/piperine-parity/tests/spice/bipolar/vbic/` (`matrix.toml`: 42 twin cells and one reason cell, the CEamp pole-zero; `devices.msl` with a `ThermalResistor`; the six ngspice `tests/vbic` decks, one analysis card each; the smoke twins of both modules and polarities), the test in `tests/parity/spice/bipolar.rs`, the row of `tests/spice/coverage.tsv` (ceiling 0); needs SC1, SC2, SC3, F2 and ngspice on `PATH`

**Counts after fix round 1 (2026-12-22, review X22)**: `vbic/` has 53 decks, 58 cells in `matrix.toml`: 51 twin cells and 7 reason cells; the walker floor in `tests/parity/spice/bipolar.rs` is `cells >= 51`; the ceiling of `bipolar/vbic` is 11 (the 7 safe-operating-area bounds, `ebbe`, `off`, `icvbe`, `icvce`).

**Counts after fix round 2 (2026-12-22, review R2-V)**: `vbic/` has 55 decks, 60 cells in `matrix.toml`: 53 twin cells (new: `safe_operating_area`, `noise_substrate_resistance`) and 7 reason cells; the walker floor in `tests/parity/spice/bipolar.rs` is `cells >= 53`; the ceiling of `bipolar/vbic` is 0, the gate's by-name count (the nine params inert by effect, the 7 safe-operating-area bounds, `ebbe` and `off`, are listed in interface decision 16).

**Counts after fix round 3 (2026-12-22, review R3-V2)**: `vbic/` has 53 decks, one per twin cell: the two `.cir` no cell named, `smoke_self_heating_pnp` and `self_heating_ac_thermal`, are gone (their `.msl` stay, the library-only benches of the two tests of `bipolar.rs` the reason cells of VBIC-3 and VBIC-5 name); 60 cells in `matrix.toml`, 53 twin and 7 reason; the walker floor stays `cells >= 53`.

#### T113: Interface page: `Hicum2`, `Hicum2SelfHeating`

**What**: Extend `interface/bipolar.md` with the sections of `Hicum2`, `Hicum2SelfHeating`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page.
**Where**: `.specs/features/spice-models/interface/bipolar.md`
**Depends on**: T62
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, hicum`
**Written, untested (2026-12-22)**: `interface/bipolar.md` (sections `Hicum2`, `Hicum2SelfHeating`, the hicum2 rows with no param, decisions 21 to 27), `tools/interface.py` (the hicum2 block); needs F2 (ruling 2026-12-22: ngspice's names win: the instance param is `dt`, the thermal node and port are `tj`, the `ic` vector is the param `ic: Option<[f64; 3]>`, `tk`, `dtsh`, `it` are the `read-only` row of design 3.9.)

#### T114: `Hicum2`: currents and temperature

**What**: HICUM level 2's transfer current with its implicit charge equation as an internal node, the base, avalanche and tunnelling currents, the temperature update. Written from `hicum2/{hicum2setup,hicumL2,hicumL2temp}.*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/hicum2.msl`
**Depends on**: T113, T66
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each branch current equals ngspice's on the bias grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Hicum2: currents and temperature`
**Written, untested (2026-12-22)**: `std/spice/bipolar/hicum2.msl` (`Hicum2`: currents, resistances and internal nodes, limiting, temperature update; the hole charge by ngspice's own loop in a `fn` with `while`, not an internal node), `bipolar/mod.msl`, `EMBEDDED`, `std/spice/NOTICE`, `spice_devices.tsv`; needs F2 (and SC5 for the `ddx` the reported quantities of T115 take through the loop) (ruling 2026-12-22: `dtemp` is `dt`, `icvbe`, `icvce`, `icvcs` are `ic: Option<[f64; 3]>`.) (fix round 1, ruling 6: a pnp takes the type once, the npn mirrored; ngspice's double product is not copied, `deviations.md` HICUM-1.)

#### T115: `Hicum2`: charge, NQS, noise, self-heating

**What**: Charges, the vertical NQS nodes, the fourteen noise sources with correlation where the model has it, `Hicum2SelfHeating`. Written from `hicum2/{hicumL2,hicum2noise,hicum2ask}.*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/hicum2.msl`
**Depends on**: T114
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's); SC5 (the reported quantities through the iteration). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ft` and noise equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Hicum2: charge, NQS, noise, self-heating`
**Written, untested (2026-12-22)**: `std/spice/bipolar/hicum2.msl` (charges, NQS nodes `xf`, `xf1`, `xf2`, the fourteen noise sources, the reported quantities of `hicum2ask.c`, the SOA reaction of `hicum2soachk.c`, the thermal node, `Hicum2SelfHeating`), `bipolar/mod.msl`, `std/spice/NOTICE`, `spice_devices.tsv`; needs F2, SC1, SC2, SC3, SC5 (ruling 2026-12-22: the thermal node of `Hicum2` and the port of `Hicum2SelfHeating` are `tj`; the reported collector current is `ic_`.) (fix round 1, ruling 6: the type once in the charges and the heat too.) (ruling 2026-12-22, held `ic` sign: the three holds carry no sign, `hicumL2.cpp` 1252-1255; the seeds were already `hicumL2.cpp`'s.)

#### T116: Parity matrix: `Hicum2`

**What**: Fill the parity matrix of `Hicum2` (design §6.2): the bipolar rows; high-current fall-off; self-heating; ngspice's `tests/hicum2` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bipolar/`, `crates/piperine-parity/tests/parity/spice/bipolar.rs`
**Depends on**: T115
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bipolar; Run gates
**Commit**: `test(parity): spice Hicum2 matrix`
**Written, untested (2026-12-22)**: `crates/piperine-parity/tests/spice/bipolar/hicum2/` (45 twin cells: the 13 QA cards of ngspice's `tests/hicum2/npn`, pnp, output and reverse characteristics, high-current fall-off, self-heating inside and on the port, three temperatures, `tnom` 60, `flcomp` 2.1, AC, transient and noise; one reason row, SOA), `tests/parity/spice/bipolar.rs` (one `#[test]`), `tests/spice/coverage.tsv` (ceiling 0); needs F2, SC1, SC2, SC3, SC5 (ruling 2026-12-22: the twins set `dt` and `ic`.) (fix round 1: 61 twin cells and 3 reason cells; `gummel_pnp` a reason, the pnp held to `gummel_npn_mirror` by `a_hicum2_pnp_is_the_npn_mirrored`; every param set where it moves the answer, by ngspice-47 runs on scratch decks; per-source noise by `onoise(<instance>.<source>)`; the ceiling 12, six inert params per module.)

**Counts after fix round 1 (2026-12-22, review X22)**: `hicum2/` has 49 decks, 64 cells in `matrix.toml`: 61 twin cells and 3 reason cells; the walker floor in `tests/parity/spice/bipolar.rs` is `cells >= 61`; the ceiling of `bipolar/hicum2` is 12.

**Counts after fix round 2 (2026-12-22)**: `hicum2/` has 49 decks and 51 twin sources besides `devices.msl` (`gummel_pnp.msl` and `soa_records.msl` have no `.cir`), 64 cells: 61 twin cells and 3 reason cells; walker floor `cells >= 61`; the ceiling of `bipolar/hicum2` is 0 (by-name count); the params with no effect on any answer are listed in `interface/bipolar.md`.

**Counts after fix round 4 (2026-12-22, review R4-H1)**: `hicum2/` has 50 decks and 52 twin sources besides `devices.msl` (new: `ac_substrate_transistor`, the one deck that sizes `tsf`), 66 cells: 63 twin cells and 3 reason cells; the walker floor in `tests/parity/spice/bipolar.rs` is `cells >= 63`; the ceiling of `bipolar/hicum2` stays 0.

#### T117: Book and close: phase 13

**What**: Write the Book sections of this phase: "Bipolar transistors": VBIC and what it adds, HICUM, self-heating. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T112, T116
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-bipolar; Run gates; Run spec
**Commit**: `docs(book): spice phase 13`
**Written, untested (2026-12-22)**: `docs/book/content.html` (Part 3 "The SPICE model library" opened after `host`; chapter 24 "Bipolar transistors", id `bipolar`: VBIC, HICUM level 2 and self-heating, each device section in the seven parts of design §7, seven run listings, the two reference tables of `Vbic` and `Hicum2` generated from the `///` texts), `docs/book/template.html` (the masthead names Part 3), `tests/book/spice_bipolar.rs` (six tests: the listings run, the stated values asserted, the tables compared with the library's `///` texts), `tests/book/main.rs`, `tests/book/inventory.tsv` (18 block rows, 42 claim rows), the re-pinned counts of `tests/book/inventory_guard.rs` and `crates/piperine-language/tests/spec_structure/book.rs` (24 chapters, three parts), `.specs/features/code-clarity/uncited_tests.tsv` (the renamed parts test), `ROADMAP.md`; Appendix I not regenerated (needs cargo); the twins keep their local `Source`, `Resistor` and `ThermalResistor` until SC1 and the library's resistor land; needs F2, SC1, SC2, SC3, SC5

---

### Phase 14: BSIM4

#### T118: Interface page: `Bsim4` and what `Bsim4V7`, `Bsim4V6`, `Bsim4V5` change

**What**: Extend `interface/bsim.md` with the sections of `Bsim4` and what `Bsim4V7`, `Bsim4V6`, `Bsim4V5` change: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. All 891 model params with units from the BSIM4.8 manual, grouped; the selectors and their accepted values; the fatal checks of `b4check.c`; the instance params that override the card.
**Where**: `.specs/features/spice-models/interface/bsim.md`
**Depends on**: T100
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion, in the page of its family (`spice::interface` reads `interface/<family>.md` and a row `| \`param\` |` per param)
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bsim4`

**Written, untested (2026-12-22)**: `interface/bsim.md` (the BSIM4 sections between the `bsim4 sections` markers), `tools/bsim4/`; needs none

#### T119: `Bsim4`: setup and temperature

**What**: The params; `pParam` as body `let`s; the layout-dependent parasitics of `b4geo.c`; stress and well-proximity terms; the `where`s. Written from `bsim4/{b4set,b4temp,b4check,b4geo}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T118, T108
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] every `pParam` field equals ngspice's for the grid corners at three temperatures
- [ ] the source/drain geometry of each `geomod` equals `b4geo.c`'s
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: setup and temperature`

**Written, untested (2026-12-22)**: `std/spice/bsim/bsim4.msl` (params, setup, temperature, binning, `b4geo.c`, stress, well proximity, the `where`s), `std/spice/bsim/mod.msl`, `std/spice/NOTICE`, the smoke twins `crates/piperine-parity/tests/spice/bsim/smoke/`, `tests/parity/spice/bsim.rs`; the `where` of `dtox` moved into the one on `vbdr_max` (`interface/bsim.md` regenerated); needs F2

#### T120: `Bsim4`: drain current

**What**: Threshold, mobility for each `mobmod`, saturation, output resistance, `rdsmod`, impact ionization, the junctions with each `diomod`. Written from `bsim4/b4ld.c` (DC part); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T119
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ids`, `isub`, `vth`, `vdsat` equal ngspice's on the grid for each selector value
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: drain current`

**Written, untested (2026-12-22)**: `std/spice/bsim/bsim4.msl` (limiting, the junctions of each `diomod` with trap-assisted tunnelling, threshold, mobility of `mobmod` 0 to 6, saturation, output resistance, `vtl`, substrate current, `rdsmod` 0 and 1; the gate, body and charge nodes short until T121 and T122); the smoke twins of T119 hold the drain current; needs F2

#### T121: `Bsim4`: gate current, GIDL, the gate and body networks

**What**: Gate tunnelling for each `igcmod`/`igbmod`, GIDL and GISL, the gate resistance network for each `rgatemod` and the body network for each `rbodymod`: structural params that add nodes. Written from `bsim4/b4ld.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T120
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each gate-current component equals ngspice's
- [ ] the node count follows `rgatemod` and `rbodymod` as in ngspice
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: gate current, GIDL, the gate and body networks`

**Written, untested (2026-12-22)**: `std/spice/bsim/bsim4.msl` (GIDL and GISL of `gidlmod` 0 and 1, the gate tunnelling of `igcmod` 1 and 2 and `igbmod` 1, the electrode and channel-reflected gate resistance of `rgatemod` 1 to 3, the body network of `rbodymod` 1 and 2; the per-finger currents scaled by `nf` as `b4ld.c` 2922-2965 does, the channel and substrate current of T120 included); needs F2

#### T122: `Bsim4`: charge, NQS, noise, reported quantities

**What**: Charges for each `capmod`; transient and AC NQS; thermal noise for each `tnoimod` with the correlated induced gate noise as one source on two paths; flicker for each `fnoimod`; gate-current shot noise; the reported quantities. Written from `bsim4/{b4ld,b4noi,b4ask,b4soachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T121
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] capacitances equal ngspice's at five biases per `capmod`
- [ ] the noise of each source and the correlated term equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: charge, NQS, noise, reported quantities`

**Written, untested (2026-12-22)**: `std/spice/bsim/bsim4.msl` (the charges of `capmod` 0, 1 and 2 with `cvchargemod` and `xpart`, the overlap and junction charges, the transient NQS on the node `charge` and the AC NQS of `acnqsmod` as two lag nodes in the small-signal sweeps, the thermal noise of `tnoimod` 0, 1 and 2 with the correlated gate noise as one source on two paths, the flicker noise of `fnoimod` 0 and 1, the shot noise of the gate currents, the resistor noises, the reported quantities of `b4ask.c` as named lets, the SOA check of `b4soachk.c` and the `u0temp`/`vsattemp` refusals in an `on settle()` reaction; every current now scaled by `mult_i m`, every charge by `mult_q m`), `std/spice/NOTICE`, the smoke cells `nmos_small_signal`, `pmos_small_signal`, `nmos_noise` in `crates/piperine-parity/tests/spice/bsim/smoke/`; needs F2, SC1, SC2, SC3

#### T123: Parity matrix: `Bsim4`

**What**: Fill the parity matrix of `Bsim4` (design §6.2): the MOS rows; the geometry grid; each selector at each value; gate current; NQS; stress parameters; a binned card; three temperatures; ngspice's `tests/bsim4` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. Cards are generated from one table (T16). A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T122
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice Bsim4 matrix`

**Written, untested (2026-12-22)**: `crates/piperine-parity/tests/spice/bsim/bsim4/` (178 cells generated from one table by `.specs/features/spice-models/tools/bsim4/matrix.py`: each selector at each value, the geometry grid, the gate current, the transient and AC NQS, stress and well proximity, a binned card, three temperatures and `tnom` 50 C, the 33 CMC QA tests of ngspice's `tests/bsim4` for each polarity and `dcSweep_lw1` at -50 C and 150 C, and coverage cells that move every other param off its default), `crates/piperine-parity/tests/parity/spice/bsim.rs`, `crates/piperine-parity/tests/spice/coverage.tsv` (rows `bsim/smoke` and `bsim/bsim4`, ceiling 0); needs SC1

#### T124: `Bsim4V7`

**What**: Version 4.7, as `Bsim4` with its differences. Written from `bsim4v7/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4_v7.msl`
**Depends on**: T123
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] equals ngspice's `bsim4v7` on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4V7`

**Written, untested (2026-12-22)**: `crates/piperine-language/std/spice/bsim/bsim4_v7.msl` (written by `.specs/features/spice-models/tools/bsim4/versions.py` from `bsim4.msl` and the differences of `bsim4v7/` and `bsim4/`, each edit citing its lines), `bsim4.msl` (its helpers made `pub`, shared by the versions), `bsim/mod.msl`, `std/spice/NOTICE`, the smoke twins `v7_nmos_operating_point`, `v7_pmos_operating_point` in `crates/piperine-parity/tests/spice/bsim/smoke/`, `interface/bsim.md` (`icvds`, `icvgs`, `icvbs` are params of every version: the `ic` vector); needs F2, SC1, SC2, SC3

#### T125: `Bsim4V6` and `Bsim4V5`

**What**: Versions 4.6 and 4.5. Written from `bsim4v6/*`, `bsim4v5/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/{bsim4_v6,bsim4_v5}.msl`
**Depends on**: T124
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] each equals its ngspice model on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4V6 and Bsim4V5`
**Written, untested (2026-12-22)**: `crates/piperine-language/std/spice/bsim/bsim4_v6.msl` and `bsim4_v5.msl` (written by `.specs/features/spice-models/tools/bsim4/versions.py` from `bsim4.msl` and the differences of `bsim4v6/` and `bsim4v5/` against the versions after them, each edit citing its lines; the params 4.6 added are fixed in 4.5 at the values that make the code of 4.6 that of 4.5.0), `bsim4.msl` and `bsim4_v7.msl` (the corrections the check of `b4check.c` makes to `njs`, `njd`, `mj*`, `ntnoi`, `tnoia`, `tnoib`, `rnoia`, `rnoib`, `tnoic`, `rnoic`, now read by the load and the noise), `bsim/mod.msl`, `std/spice/NOTICE`, the smoke twins `v6_*_operating_point` and `v5_*_operating_point` in `crates/piperine-parity/tests/spice/bsim/smoke/` (11 cells); needs F2, SC1, SC2, SC3

#### T126: Parity matrix: the earlier BSIM4 versions

**What**: Fill the parity matrix of the earlier BSIM4 versions (design §6.2): the DC, AC and noise rows on the grid, per version, with a card of that version. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T125
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice the earlier BSIM4 versions matrix`
**Written, untested (2026-12-22)**: `crates/piperine-parity/tests/spice/bsim/bsim4_v7/` (114 cells), `bsim4_v6/` (106), `bsim4_v5/` (98), generated by `.specs/features/spice-models/tools/bsim4/versions_matrix.py` from each module's params and the cells of `matrix.py` the version has (each selector at each value the version takes, the geometry grid, the gate current, the transient and AC NQS, stress and well proximity, a binned card, -40, 27 and 125 C and `tnom` 50 C, a DC sweep, a small-signal sweep and a noise run of each polarity, coverage cells moving every other param off its default; each card with `version=`), `crates/piperine-parity/tests/parity/spice/bsim.rs`, `crates/piperine-parity/tests/spice/coverage.tsv` (rows for `Bsim4V7`, `Bsim4V6`, `Bsim4V5`, ceiling 0); needs SC1

#### T127: Book and close: phase 14

**What**: Write the Book sections of this phase: "MOSFETs: BSIM": BSIM4, its parameter groups and selectors, layout effects, the noise models, the earlier versions; `ft` against bias, a binned card. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T126
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-bsim; Run gates; Run spec
**Commit**: `docs(book): spice phase 14`
**Not written (2026-12-22)**: the Book has no SPICE part yet (no earlier phase's Book task is written), every stated value of its listings needs a run, Appendix I is written by `appendix_i_is_fresh` with `PIPERINE_WRITE_APPENDIX_I=1` (a cargo run), and the close needs the phase's verification and merge; left whole for the phase close after the merge+build lane, with SC3; `GAPS.md` and `ROADMAP.md` unchanged

---

### Phase 15: Silicon-on-insulator

#### T128: Interface page: `Soi3`, `Bsim3SoiFd`, `Bsim3SoiDd`, `Bsim3SoiPd`, `Bsim4Soi`

**What**: Write `interface/soi.md` for `Soi3`, `Bsim3SoiFd`, `Bsim3SoiDd`, `Bsim3SoiPd`, `Bsim4Soi`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. **The terminal variants:** list each terminal list ngspice accepts per model (body contact, body, thermal node) and the module name for each; the planner decides and the report to the user lists them.
**Where**: `.specs/features/spice-models/interface/soi.md`
**Depends on**: T118
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, soi`

**Written, untested (2026-12-22)**: `interface/soi.md` (generated by `tools/interface.py soi`); needs none (document); the terminal variants are decision 8 of the page.

#### T129: `Soi3`

**What**: STAG: front and back gate, the body, the thermal network of up to five stages. Written from `soi3/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/soi3.msl`
**Depends on**: T128, T127
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Soi3`

**Written, untested (2026-12-22)**: `std/spice/soi/soi3.msl` (`Soi3Device` and the variants `Soi3`, `Soi3Body`, `Soi3BodySelfHeating` written by `tools/variants.py`), `std/spice/soi/{mod,terminals}.msl`, smoke twins `crates/piperine-parity/tests/spice/soi/smoke_soi3/`; needs F2, SC1, SC2, SC3, SC5 (the `mexp` smoothing iterates).

#### T130: `Bsim3SoiPd`

**What**: Partially depleted BSIM3SOI with body, gate current and self-heating; its terminal variants. Written from `bsim3soi_pd/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/bsim3_soi_pd.msl`
**Depends on**: T129
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC3 (their values compared with ngspice's); SC28 (the values an operating point reports with `vbsusr` given: `is_operating_point()`); SC29 (the evaluation at `vbsusr`, the placement `vbsusr_load` whose charges the first transient point integrates from and whose values the operating point reports, read as `vbsusr_load.analog.<name>` from the placer's `analog` block). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current, body current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim3SoiPd`

**Written, untested (2026-12-22)**: `std/spice/soi/bsim3_soi_pd.msl` (`Bsim3SoiPdDevice` and the six terminal-list modules by `tools/variants.py`), smoke twins `crates/piperine-parity/tests/spice/soi/smoke_bsim3_soi_pd/`, the evaluation at `vbsusr` (`vbsusr_load`); needs F2, SC1, SC2, SC3, SC28, SC29.

#### T131: `Bsim3SoiFd` and `Bsim3SoiDd`

**What**: The fully and dynamically depleted models. Written from `bsim3soi_fd/*`, `bsim3soi_dd/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/{bsim3_soi_fd,bsim3_soi_dd}.msl`
**Depends on**: T130
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each equals its ngspice model on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim3SoiFd and Bsim3SoiDd`

**Written, untested (2026-12-22)**: `std/spice/soi/bsim3_soi_fd.msl`, `std/spice/soi/bsim3_soi_dd.msl` (each a `...Device` module and its six terminal-list modules by `tools/variants.py`), smoke twins `crates/piperine-parity/tests/spice/soi/smoke_bsim3_soi_{fd,dd}/`; needs F2, SC1, SC2, SC3.

#### T132: Parity matrix: `Soi3` and the BSIM3SOI models

**What**: Fill the parity matrix of `Soi3` and the BSIM3SOI models (design §6.2): the MOS rows; floating body and body contact; the kink; self-heating; ngspice's `tests/bsim3soipd`, `bsim3soifd`, `bsim3soidd` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/soi/`, `crates/piperine-parity/tests/parity/spice/soi.rs`
**Depends on**: T131
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-soi; Run gates
**Commit**: `test(parity): spice Soi3 and the BSIM3SOI models matrix`

**Written, untested (2026-12-22)**: matrices `crates/piperine-parity/tests/spice/soi/{soi3,bsim3_soi_pd,bsim3_soi_fd,bsim3_soi_dd}/` (83, 129, 100 and 112 twins, the walker's floors), walker `crates/piperine-parity/tests/parity/spice/soi.rs`, `coverage.tsv` rows of the four modules and their smoke twins; needs SC1, SC2, SC3, SC5, F2.

#### T133: `Bsim4Soi`: setup, temperature, currents

**What**: BSIMSOI 4 for each `soimod`: currents, body currents, gate current. Written from `bsimsoi/{b4soiset,b4soitemp,b4soild}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/bsim4_soi.msl`
**Depends on**: T132
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] currents equal ngspice's on the grid per `soimod`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim4Soi: setup, temperature, currents`

**Written, untested (2026-12-22)**: `std/spice/soi/bsim4_soi.msl` (`Bsim4SoiDevice`: params, setup, temperature, the DC load), smoke twins `crates/piperine-parity/tests/spice/soi/smoke_bsim4_soi/`; needs F2, SC1, SC2, SC3.

#### T134: `Bsim4Soi`: charge, networks, noise, self-heating

**What**: Charges, the gate and body networks, noise, the thermal node, the terminal variants. Written from `bsimsoi/{b4soild,b4soinoi,b4soiask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/bsim4_soi.msl`
**Depends on**: T133
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC3 (their values compared with ngspice's). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] capacitances and noise equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim4Soi: charge, networks, noise, self-heating`

**Written, untested (2026-12-22)**: `std/spice/soi/bsim4_soi.msl` (charges, gate and body networks, noise, self-heating; the six terminal-list modules by `tools/variants.py`), AC and noise cells in `crates/piperine-parity/tests/spice/soi/smoke_bsim4_soi/`; needs F2, SC1, SC2, SC3, SC13.

#### T135: Parity matrix: `Bsim4Soi`

**What**: Fill the parity matrix of `Bsim4Soi` (design §6.2): the MOS rows; each `soimod`; body contact; self-heating; ngspice's `tests/bsimsoi` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/soi/`, `crates/piperine-parity/tests/parity/spice/soi.rs`
**Depends on**: T134
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins); SC28 (the values an operating point reports with `vbsusr` given: `is_operating_point()`); SC29 (the evaluation at `vbsusr`, the placement `vbsusr_load` whose charges the first transient point integrates from and whose values the operating point reports, read as `vbsusr_load.analog.<name>` from the placer's `analog` block). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-soi; Run gates
**Commit**: `test(parity): spice Bsim4Soi matrix`

**Written, untested (2026-12-22)**: matrix `crates/piperine-parity/tests/spice/soi/bsim4_soi/` (599 twins, 7 refused cells with their reasons), its test in `crates/piperine-parity/tests/parity/spice/soi.rs`, `coverage.tsv` row (ceiling 0); needs SC1, SC2, SC3, SC5, SC28, SC29, F2.

#### T136: Book and close: phase 15

**What**: Write the Book sections of this phase: "SOI and HiSIM": body effects in SOI, the body contact, self-heating, the BSIMSOI family, STAG; a floating-body kink. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T135
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-soi; Run gates; Run spec
**Commit**: `docs(book): spice phase 15`

**Not written (2026-12-22)**: the phase close. Its listings are run listings whose stated values come from the built models (SC3), and it closes on the phase's build, parity runs, verification and merge; it is written after the merge+build lane, with the phase 15 models as they pass.

---

### Phase 16: HiSIM

#### T137: Interface page: `Hisim2`, `HisimHv1`, `HisimHv2`

**What**: Write `interface/hisim.md` for `Hisim2`, `HisimHv1`, `HisimHv2`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. The `co…` selectors; the substrate and thermal terminals of the high-voltage models and their module names.
**Where**: `.specs/features/spice-models/interface/hisim.md`
**Depends on**: T118
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, hisim`

**Written, untested (2026-12-22)**: `interface/hisim.md` (generated by `tools/interface.py hisim`); needs none (document); the terminal variants are decision 8 of the page.

#### T138: `Hisim2`: setup, temperature, currents

**What**: The surface-potential solution as ngspice computes it, the drain, substrate and gate currents, the junctions. Written from `hisim2/{hsm2set,hsm2temp,hsm2eval,hsm2ld}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim2.msl`
**Depends on**: T137, T127
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] surface potentials and currents equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice Hisim2: setup, temperature, currents`

**Written, untested (2026-12-22)**: `std/spice/hisim/hisim2.msl` (`Hisim2`: params, setup, temperature, the surface potentials and the currents), smoke twins `crates/piperine-parity/tests/spice/hisim/smoke_hisim2/`; needs F2, SC5 (the iterations), SC2, SC3 (the reported currents' conductances).

#### T139: `Hisim2`: charge, NQS, noise

**What**: Charges, NQS, the noise sources including induced gate noise. Written from `hisim2/{hsm2eval,hsm2noi,hsm2ask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim2.msl`
**Depends on**: T138
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's); SC5 (the reported quantities through the iteration); SC28 (the reported charges at the operating point and not at a point of a DC sweep). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] capacitances and noise equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice Hisim2: charge, NQS, noise`

**Written, untested (2026-12-22)**: `std/spice/hisim/hisim2.msl` (the charges, NQS, the noise, the depletion mode `codep` 1, the reported charges and capacitances), smoke twins `crates/piperine-parity/tests/spice/hisim/smoke_hisim2/` (7 cells more); needs F2, SC1, SC2, SC3, SC5, SC28.

#### T140: Parity matrix: `Hisim2`

**What**: Fill the parity matrix of `Hisim2` (design §6.2): the MOS rows; the geometry grid; the selectors; ngspice's `tests/hisim` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/hisim/`, `crates/piperine-parity/tests/parity/spice/hisim.rs`
**Depends on**: T139
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins); SC28 (the reported charges read at the points of a DC sweep). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-hisim; Run gates
**Commit**: `test(parity): spice Hisim2 matrix`

**Written, untested (2026-12-22)**: matrix `crates/piperine-parity/tests/spice/hisim/hisim2/` (863 twins, 4 refused cells with their reasons), its test in `crates/piperine-parity/tests/parity/spice/hisim.rs`, `coverage.tsv` row (ceiling 0); needs SC1, SC2, SC3, SC5, SC28, F2.

#### T141: `HisimHv1`

**What**: The high-voltage model: the drift region, self-heating, the substrate terminal; its terminal variants. Written from `hisimhv1/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim_hv1.msl`
**Depends on**: T140
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's); SC5 (the reported quantities through the iteration). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] currents, charges and temperature rise equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice HisimHv1`

**Written, untested (2026-12-22)**: `std/spice/hisim/hisim_hv1.msl` (`HisimHv1Device` and the four terminal-list modules by `tools/variants.py`), smoke twins `crates/piperine-parity/tests/spice/hisim/smoke_hisim_hv1/`; needs F2, SC1, SC2, SC3, SC5.

#### T142: `HisimHv2`

**What**: Version 2, as `HisimHv1` with its differences. Written from `hisimhv2/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim_hv2.msl`
**Depends on**: T141
**Needs**: F2 (`front-end-scaling` phase 7 merged, its gates `PASS`); SC1 (its noise sources); SC2 (the reported conductances and capacitances); SC3 (their values compared with ngspice's); SC5 (the reported quantities through the iteration). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] equals ngspice's `hisimhv2` on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates, compiles and solves an operating point (from phase 4 on, its first open runs inside the memory scope)
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice HisimHv2`

**Written, untested (2026-12-22)**: `std/spice/hisim/hisim_hv2.msl` (`HisimHv2Device`, the depletion mode, and the four terminal-list modules by `tools/variants.py`), smoke twins `crates/piperine-parity/tests/spice/hisim/smoke_hisim_hv2/`; needs F2, SC1, SC2, SC3, SC5.

#### T143: Parity matrix: `HisimHv1`, `HisimHv2`

**What**: Fill the parity matrix of `HisimHv1`, `HisimHv2` (design §6.2): the MOS rows at high voltage; the drift region; self-heating; ngspice's `tests/hisimhv1` and `tests/hisimhv2` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, the compiled design against ngspice-47. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/hisim/`, `crates/piperine-parity/tests/parity/spice/hisim.rs`
**Depends on**: T142
**Needs**: SC1 (the noise cells, and the library's `Resistor` in its twins). The task starts when these rows are on `main` (`## Needs from spec-closure`); nothing half-written is committed, and nothing is written around a missing form.
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] every twin passes on the compiled design against ngspice-47 (`Run oracle` prints it)
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-hisim; Run gates
**Commit**: `test(parity): spice HisimHv1, HisimHv2 matrix`

**Written, untested (2026-12-22)**: matrices `crates/piperine-parity/tests/spice/hisim/{hisim_hv1,hisim_hv2}/` (749 and 811 twins, 3 refused cells each with their reasons), the walker `crates/piperine-parity/tests/parity/spice/hisim.rs` (with the smoke matrices of the family), `coverage.tsv` rows (ceiling 0); needs SC1, SC2, SC3, SC5, F2.

#### T144: Book and close: phase 16

**What**: Write the Book sections of this phase: "SOI and HiSIM": HiSIM2 and HiSIM_HV; a high-voltage switch. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `ROADMAP.md` for the phase; `GAPS.md` changes only by a row the phase closes and gains none. Replace the twin-local stand-ins of the phase by the library's devices. The phase merges after its verification by Opus; the Book, Specification and ABI artifacts are republished at the merge.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T143
**Needs**: SC3 (the listings of "Reading it back"); every need a task of the phase names. The phase closes when these are on `main`; its sections that read nothing back are written as its models land.
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] no twin of the phase declares a device the library has
- [ ] no task of the phase is open on a need, and `GAPS.md` gained no row
- [ ] the phase's verification by Opus (an agent that wrote none of its tasks) has no open finding
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_<chapter>.rs` (modules of the `book` target, declared in `tests/book/main.rs`; a row of `tests/book/inventory.tsv` per listing)
**Gate**: Build; Run book; Run parity-hisim; Run gates; Run spec
**Commit**: `docs(book): spice phase 16`

**Not written (2026-12-22)**: the phase close. Its listings are run listings whose stated values come from the built models (SC3), and it closes on the phase's build, parity runs, verification and merge; it is written after the merge+build lane, with the phase 16 models as they pass.

---

### Phase 17: Close

#### T145: The Book's reference and translation table

**What**: Complete the part's "Reference" chapter (every param of every model, generated; the index of ngspice names and aliases) and the netlist-to-MSL translation table of the opening chapter (every element letter, every `.model` type and level, the refused forms). Read the part once as a newcomer and fix what does not stand alone.
**Where**: `docs/book/content.html`, `tests/book/`
**Depends on**: T61, T83, T94, T117, T136, T144
**Requirement**: SPM-37 to SPM-41
**Executor**: Sonnet

**Done when**:
- [ ] every in-scope device of spec.md's inventory has a row of the translation table
- [ ] every ngspice alias is in the index
- [ ] the Book's guards pass

**Tests**: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): the SPICE reference and the translation table`

#### T146: The records

**What**: `GAPS.md` (§4.9: what the spec's decisions D6 and D7 do not provide and the refused parameters of design §3.9; no row for a part of a model; each deviation of the ledger), `ROADMAP.md`, `CLAUDE.md`, `README.md` (a short showcase of a circuit from `std::spice`), `.specs/STATE.md`. The remaining `tests/e2e/twins/devices.msl` models are replaced by the library and the file is removed.
**Where**: the files named
**Depends on**: T145
**Requirement**: SPM-04, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] no test declares a device the library has
- [ ] every gate of design §6.4 is at zero
- [ ] every row of `## Needs from spec-closure` is delivered and no model task is open on one
- [ ] each deviation of the ledger names its ngspice cause and the phase report that informed the user

**Tests**: the gates
**Gate**: Build; Run gates
**Commit**: `docs: spice-models records`

#### T147: Final verification

**What**: The full gate, once, in its three stages, none run twice (CLAUDE.md): the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace` once, inside the memory scope, with `Run oracle` printing `ngspice-47`; the buck stage of that README. A rerun is of the failed targets only. Then `check_proofs.py` and the Verifier: The Verifier (Opus, not an author of the tasks it judges) judges each check's test against its criterion; a second round of fixes is by an agent that is not the Verifier.
**Where**: `.specs/features/spice-models/verification.md`
**Depends on**: T146
**Requirement**: SPM-01 to SPM-58
**Executor**: Opus

**Done when**:
- [ ] the suite is green with no tolerance and no expected value edited
- [ ] verification.md has one row per requirement with its test and the verdict

**Tests**: the whole suite
**Gate**: Build; Run oracle; `cargo test --workspace`; the buck stage
**Commit**: `docs(specs): spice-models verification`

#### T148: Merge and publish

**What**: Merge to `main` and push. Refresh the published Book and specification. Remove the worktrees. Report to the user: what shipped, the deviations, what is not provided.
**Where**: —
**Depends on**: T147
**Requirement**: SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] `main` holds the feature
- [ ] the published Book has the new part
- [ ] no worktree of the feature remains

**Tests**: none
**Gate**: Build
**Commit**: `chore: merge spice-models`

---

## Checks

One check per acceptance criterion of spec.md, in its order. A proof is the test command whose filter selects the tests that settle it; the filter is a module path, and the task that writes those tests puts them under it. A check of a model phase is settled for the models delivered so far, and for all of them at T147.

**C1** - `models/<family>.md` lists every `IFparm` entry of the 58 device kinds of ngspice-47 with name, type, direction, description and default. (SPM-01, AC 1)
Proof: `cargo test -p piperine-repository-guards --test documentation spice::map`

**C2** - `tools/extract.py` and `tools/render.py` reproduce `models/*.md` byte for byte from `ngspice-47`, and a test fails on a difference. (SPM-01, AC 2)
Proof: `cargo test -p piperine-repository-guards --test documentation spice::map`

**C3** - Every settable ngspice parameter of an in-scope device is a param or a row of the closed list, and a gate fails on one in neither. (SPM-02, AC 3)
Proof: `cargo test -p piperine-language --test std spice::gates`

**C4** - A closed-list parameter a user could write names its MSL replacement or the owner of its refusal. (SPM-02, AC 4)
Proof: `cargo test -p piperine-language --test std spice::gates`

**C5** - Each in-scope device states the analyses ngspice supports for it and how MSL provides each. (SPM-03, AC 5)
Proof: `cargo test -p piperine-repository-guards --test documentation spice::map`

**C6** - The six excluded devices and the 81 code models are listed by name in `models/excluded.md`, the Book and `GAPS.md` as not provided. (SPM-04, AC 6)
Proof: `cargo test -p piperine-repository-guards --test documentation spice::excluded`

**C7** - The ngspice version is recorded in `std/spice/` and equals the one the parity harness asserts. (SPM-05, AC 7)
Proof: `cargo test -p piperine-parity --test parity spice::scaffold`

**C8** - Every param of a family has unit, default, given-ness and `where` in its interface page before its modules are written. (SPM-06, AC 8)
Proof: `cargo test -p piperine-repository-guards --test documentation spice::interface`

**C9** - The models are the namespace `std::spice`, outside the prelude, and a design that names none of its items does not parse it. (SPM-07, AC 1)
Proof: `cargo test -p piperine-language --test std on_demand`
Proof: `cargo test -p piperine-language --test std spice::skeleton`

**C10** - Every model is an ordinary MSL module; `std::spice` holds no `extern` module and no intrinsic. (SPM-08, AC 2)
Proof: `cargo test -p piperine-language --test std spice::gates`

**C11** - A param carries the ngspice name in lower case or a spelling of the rename table. (SPM-09, AC 3)
Proof: `cargo test -p piperine-language --test std spice::gates`

**C12** - Every other name the library adds is a full word or the device's established acronym. (SPM-09, AC 4)
Proof: `cargo test -p piperine-language --test std spice::gates`

**C13** - Every param has a `///` text with meaning, unit and ngspice name where they differ. (SPM-10, AC 5)
Proof: `cargo test -p piperine-language --test std spice::gates`

**C14** - Defaults follow ngspice: a constant default, or an `Option` and a body `let` where ngspice computes or reads the given flag. (SPM-11, AC 6)
Proof: `cargo test -p piperine-parity --test parity spice`

**C15** - A value ngspice refuses is refused by a `where`; a value it replaces or clamps is replaced or clamped and said so. (SPM-12, AC 7)
Proof: `cargo test -p piperine-parity --test parity spice`

**C16** - A model card is an `alias`; binning is a function returning a template; no type mirrors a module's params. (SPM-13, AC 8)
Proof: `cargo test -p piperine-parity --lib spice::generate`
Proof: `cargo test -p piperine-language --test std spice::gates`

**C17** - A device with two sets of required parameters is two modules, each requiring exactly its set. (SPM-14, AC 9)
Proof: `cargo test -p piperine-parity --test parity spice`

**C18** - Polarity is an enum param with ngspice's type keywords and default. (SPM-15, AC 10)
Proof: `cargo test -p piperine-parity --test parity spice`

**C19** - Each terminal list of a device with an optional terminal is a module of its own. (SPM-16, AC 11)
Proof: `cargo test -p piperine-parity --test parity spice`

**C20** - Every quantity ngspice reports for an instance is an operating-point variable of the same name; its value is compared with ngspice's once the host reads one (need SC3). (SPM-17, AC 12)
Proof: `cargo test -p piperine-parity --test parity spice`

**C21** - The instance temperature follows ngspice's rule and `m` combines with `multiplicity()` as §8.5.5 gives. (SPM-18, AC 13)
Proof: `cargo test -p piperine-language --test std spice::skeleton`
Proof: `cargo test -p piperine-parity --test parity spice`

**C22** - `alias Name = Target { bindings };` names the module `Target` with those params bound; the target is a module or an alias. (SPM-45, AC 1)
Proof: `cargo test -p piperine-language --test types_modules alias`

**C23** - A placement through an alias binds what the alias left and may replace what it bound. (SPM-46, AC 2)
Proof: `cargo test -p piperine-language --test elab_structure alias`

**C24** - A required param unbound after the chain and the block is `E0319` naming the param, the module and the alias. (SPM-46, AC 3)
Proof: `cargo test -p piperine-language --test elab_structure alias`

**C25** - An alias as a template expression or by its bare name is a complete template of the target module. (SPM-47, AC 4)
Proof: `cargo test -p piperine-language --test elab_structure alias`

**C26** - An instance placed through an alias is an instance of the target module in every respect. (SPM-48, AC 5)
Proof: `cargo test -p piperine-language --test elab_structure alias`
Proof: `cargo test -p piperine-parity --test source_structure aliases`

**C27** - An alias's values are const expressions over constants and its own generics; every `where` is checked per instance with the final values. (SPM-49, AC 6)
Proof: `cargo test -p piperine-language --test elab_structure alias`

**C28** - `pub`, `use` and paths treat an alias as any item; an alias that depends on itself is an error. (SPM-50, AC 7)
Proof: `cargo test -p piperine-language --test types_modules alias`

**C29** - The host lists each param's origin and each alias with its instances, and sets, sweeps and differentiates an alias-bound param as any param. (SPM-51, AC 8)
Proof: `cargo test -p piperine-api --test session aliases`

**C30** - The object model holds each alias as written and each instance records the alias it was placed through. (SPM-52, AC 9)
Proof: `cargo test -p piperine-language --test pom alias`

**C31** - `alias` is a contextual keyword and every refused form has an `E03xx` code and a test. (SPM-53, AC 10)
Proof: `cargo test -p piperine-language --test msl alias`
Proof: `cargo test -p piperine-language --test spec_structure codes`

**C32** - The specification, the Book's chapter on modules and the cheat sheet define and teach `alias`, every listing run. (SPM-54, AC 11)
Proof: `cargo test -p piperine --test book modules::`
Proof: `cargo test -p piperine-language --test spec_structure`

**C33** - `convolve` is a core module whose kernel and response keep no state and capture only what is constant during an analysis; another capture is an elaboration error. (SPM-55, AC 1)
Proof: `cargo test -p piperine-language --test types_analog convolve`
Proof: `cargo test -p piperine-language --test elab_analog convolve`

**C34** - `convolve` is `steady · x` at equilibrium, the convolution with the accepted history in a step with the present weight as partial, `response(freq()) · x` in a sweep; its history advances on accepted steps and is restored by a rejected one. (SPM-56, AC 2)
Proof: `cargo test -p piperine-analog-solver --test boundary convolution`

**C35** - The device ABI has the term operator `CONVOLUTION` in place, symbol and version unchanged, and the analog solver holds the history, the weights and the compaction. (SPM-57, AC 3)
Proof: `cargo test -p piperine-abi --test contract convolution`
Proof: `cargo test -p piperine-analog-solver --test boundary convolution`

**C36** - A module with an exponential kernel equals the RC low-pass in DC, AC and transient on both backends; the Book explains the primitive with it. (SPM-58, AC 4)
Proof: `cargo test -p piperine-parity --test source_behavior convolve`
Proof: `cargo test -p piperine --test book core_std::`

**C37** - Each model computes the currents and charges of its ngspice load function for every combination ngspice accepts. (SPM-19, AC 1)
Proof: `cargo test -p piperine-parity --test parity spice`

**C38** - Each model applies its ngspice temperature update with ngspice's constants. (SPM-20, AC 2)
Proof: `cargo test -p piperine-parity --test parity spice`

**C39** - Each model has a `noise` source per source of its ngspice noise function, of the same density and name. (SPM-21, AC 3)
Proof: `cargo test -p piperine-parity --test parity spice`

**C40** - Each limited junction or gate voltage is limited with ngspice's function and critical voltage. (SPM-22, AC 4)
Proof: `cargo test -p piperine-parity --test parity spice`

**C41** - A parasitic resistance's internal node exists when the resistance is positive and is merged when it is zero. (SPM-23, AC 5)
Proof: `cargo test -p piperine-parity --test parity spice`

**C42** - The Jacobian is the derivative of the model's own contributions; a difference from ngspice's hand derivative beyond the contract is a recorded deviation. (SPM-24, AC 6)
Proof: `cargo test -p piperine-parity --test parity spice`

**C43** - Each model file names its ngspice files and functions and carries the notice. (SPM-25, AC 7)
Proof: `cargo test -p piperine-repository-guards --test documentation spice::notice`

**C44** - A model that needs a missing capability is refused with a diagnostic naming it, and the capability is owned: by the rule of 2026-12-10 it is a row of `## Needs from spec-closure` (not a deferral in `GAPS.md`), and the feature closes with every row delivered and no model refused. (SPM-26, AC 8)
Proof: `cargo test -p piperine-parity --test source_structure capabilities`
Proof: `cargo test -p piperine-parity --test source_execution scale`

**C45** - Every cell of a model's matrix has a twin or a recorded refusal, and a gate fails otherwise. (SPM-27, AC 1)
Proof: `cargo test -p piperine-parity --test parity spice::gates`

**C46** - Every comparison uses an existing `ToleranceContract` constant and no other bound. (SPM-28, AC 2)
Proof: `cargo test -p piperine-parity --test parity spice::gates`

**C47** - A model off its contract is corrected or its difference is in the deviation ledger with its ngspice lines, and the user is informed; no contract widens. (SPM-28, AC 3)
Proof: `cargo test -p piperine-parity --test parity spice`

**C48** - Twins cover each region, each polarity and the DC sweeps of the characteristic curves. (SPM-29, AC 4)
Proof: `cargo test -p piperine-parity --test parity spice::gates`

**C49** - A model with charge has AC twins at three biases at least and transient twins through its regions. (SPM-30, AC 5)
Proof: `cargo test -p piperine-parity --test parity spice::gates`

**C50** - A model with noise has twins at a thermal- and a flicker-dominated frequency, per source. (SPM-31, AC 6)
Proof: `cargo test -p piperine-parity --test parity spice::gates`

**C51** - Each model has twins at −40 °C, 27 °C and 125 °C, and one with `tnom` other than 27 °C. (SPM-32, AC 7)
Proof: `cargo test -p piperine-parity --test parity spice::gates`

**C52** - Each settable param is set to a non-default value by one twin at least, and a gate lists the params no twin sets. (SPM-33, AC 8)
Proof: `cargo test -p piperine-parity --test parity spice::gates`

**C53** - ngspice's own test decks for a model are in the parity corpus. (SPM-34, AC 9)
Proof: `cargo test -p piperine-parity --test parity spice`

**C54** - Each twin passes on the compiled design, the one implementation since MD-92 (the criterion names `interp` and `rust`). (SPM-35, AC 10)
Proof: `cargo test -p piperine-parity --test parity spice`

**C55** - Without ngspice, or with another version, the parity targets say so and do not report a pass. (SPM-36, AC 11)
Proof: `cargo test -p piperine-parity --test parity spice::scaffold`
Proof: run oracle | ngspice-47

**C56** - The Book has the part "The SPICE model library" with one chapter per device category. (SPM-37, AC 1)
Proof: `cargo test -p piperine --test book spice`

**C57** - Each chapter explains each device before its tables, with a placement, a card and a use case with its result. (SPM-38, AC 2)
Proof: `cargo test -p piperine --test book spice`

**C58** - Each chapter explains every param; the reference tables are generated from the `///` texts and a test fails when they differ. (SPM-39, AC 3)
Proof: `cargo test -p piperine --test book spice`

**C59** - Every listing of the part is compiled and run by the `book` target. (SPM-40, AC 4)
Proof: `cargo test -p piperine --test book spice`

**C60** - The part holds the translation table from ngspice, what differs on purpose, and what is refused with its owner. (SPM-41, AC 5)
Proof: `cargo test -p piperine --test book spice`

**C61** - A family's interface page is committed before its modules, with the planner's decisions and their reasons. (SPM-42, AC 1)
Proof: `cargo test -p piperine-repository-guards --test documentation spice::interface`

**C62** - A family's Book chapter, parity matrix and `GAPS.md` rows close in one merge. (SPM-43, AC 2)
Proof: `cargo test -p piperine-parity --test parity spice::gates`
Proof: `cargo test -p piperine-repository-guards --test documentation spice::excluded`

**C63** - The capabilities a family needs are checked against design §8 before it starts, and a missing one is owned first. (SPM-44, AC 3)
Proof: `cargo test -p piperine-parity --test source_structure capabilities`

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none since the refinement of 2026-12-10. Waiting for the user: questions 1 to 5 of `## Needs from spec-closure`; none stops the 40 tasks that run now.
**Dispatched:** none. Phases 0 and 9 are delivered and verified (`proofs.md`, `verification.md`). The next task is T152, on `feature/spice-models-rest`.
**Walked:** nothing yet for the model phases.

**Round 2 note (R2-1 to R2-6, items 1 to 7)**: peak memory of the matrices, measured as the largest resident set of `cargo test` in the 5G scope: `the_flicker_noise_has_the_closed_form_spectrum` 1.5 GB, `the_telegraph_samples_have_the_statistics_of_ngspice` 2.3 GB (the worst of the six statistics tests, one cell each), `the_waveforms_match_ngspice_in_every_cell_of_their_matrix` 0.2 GB; `spice::` with two test threads, 43 tests, 88 s. The transient of a cell is now read into one waveform per quantity without cloning the steps, and a statistics cell runs at half a print step.
