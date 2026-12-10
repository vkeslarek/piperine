# Spice Models Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/spice-models/design.md`
**Status**: Approved
**Approved**: 2026-11-27 - user (translated, relayed by the coordinator): "Please write the design and break it into tasks!"
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run language**: `cargo test -p piperine-language`
**Run alias**: `cargo test -p piperine-language alias`
**Run stdlib**: `cargo test -p piperine-language --test std`
**Run host**: `cargo test -p piperine-api --test session`
**Run py**: `rm -f /var/tmp/piperine-spice-wheels/*.whl && CARGO_TARGET_DIR=/var/tmp/piperine-target-spice-python CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/maturin build --manifest-path /home/keslarek/Git/piperine-spice/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-spice-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-spice-wheels/*.whl && cd /var/tmp && /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-spice/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-spice/crates/piperine-python/tests`
**Run parity-<family>**: `cargo test -p piperine-parity --test parity spice::<family>` (families: `passive`, `source`, `switch`, `line`, `diode`, `jfet`, `mesfet`, `bipolar`, `mosfet`, `bsim`, `soi`, `hisim`; each a module of the existing `parity` target)
**Run gates**: `cargo test -p piperine-repository-guards --test documentation spice && cargo test -p piperine-language --test std spice::gates && cargo test -p piperine-parity --test parity spice::gates`
**Run book**: `cargo test -p piperine --test book`
**Run spec**: `cargo test -p piperine-language --test spec_structure && cargo test -p piperine-repository-guards --test documentation`

**This feature executes after `code-clarity` and `device-abi-simplification`, both merged to `main`** (`87f131f42`). Phases 0 and 9 were re-taken against that tree on 2026-12-08 (spec.md, "Refinement 2026-12-08"): every path, target and `Run` line of those two phases names the tree as it is. The model phases (1 to 8, 10 to 17) run later, after `spec-closure` and `conformance` (ROADMAP, V1 order, items 5 and 8): their first task re-takes their own paths the way T1 does.

**No new test target.** `crates/piperine-repository-guards/data/target_plan.tsv` caps the integration-test targets of each crate and nothing raises it (code-clarity, CC-12); `piperine-language`, `piperine-parity`, `piperine-api` and the guards crate are at their cap. Every test this plan adds is a module of an existing target, and a fixture directory with no `main.rs` is no target.

**The reference is ngspice-47**, for the sources a model is written from and for the oracle the parity targets run. A checkout of the tag is needed by the tasks that write a model (`git clone --depth 1 --branch ngspice-47 https://git.code.sf.net/p/ngspice/ngspice` into the scratch directory); `~/Git/ngspice` is ngspice-26 and is not the reference.

**The ABI version does not move** (user, 2026-11-27, on `device-abi-simplification`). Phase 9 changes the contract in place.

Executors: Sonnet, except the tasks marked **Opus**: the language core (`alias` resolution and binding, on-demand loading, `convolve`), the solver and ABI core, and the numerically delicate models (the junction functions, the diode, the transistors' currents and charges, the lines, the compact models). Opus verifies the feature; an author never verifies their own work. Fix rounds one to three are Sonnet's; from the fourth, Opus, by an agent that is not the Verifier.

**Lanes.** Phase 0, then phase 9, run in order in one lane (V1 order, item 5) and each merges to `main`. Phases 1 to 4 then run in order in one lane. From phase 5 a phase may run as a parallel lane once the phases it depends on are merged (the `Depends on` of its first task says which), each in its own worktree with its own `CARGO_TARGET_DIR` and `TMPDIR`. A phase merges to `main` when its last task is committed: every phase is a delivery.

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** Before any cargo command, in the same command: `CARGO_TARGET_DIR=/var/tmp/piperine-target-<lane> TMPDIR=/var/tmp/piperine-tmp-<lane> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`. The machine has 7.5 GB and no swap: a build or test runs under `/var/tmp/piperine-lowmem.sh 2500M`, one heavy job at a time. Commands run in the foreground; never `git stash`; never `cargo clean`; never `pkill` by pattern. If `df /` passes 90 %, stop and report.
- **Gate policy (user, 2026-11-23).** Per task: the `**Build**` line, `cargo test -p <crate>` for each crate the task touched, and what its `Gate` names. The full suite runs once, in the final verification.
- **No tolerance moves.** `crates/piperine-parity/src/contract.rs` is not edited. A twin that fails is a defect of the model or the solver, to fix; or a deviation written to the ledger with the ngspice source lines that cause it, reported to the user in the phase report (informed, not asked). A twin is never made to pass by a bound, a fitted constant or a narrower sweep.
- **The model is ngspice-47's.** A model task reads the C files its `What` names and restates their currents, charges, temperature update and noise, in ngspice's order, with `std::spice::constants`. It writes no derivative: the language differentiates. Where the C and ngspice's manual differ, the C is the reference.
- **Fail loud.** A parameter, a selector value or a terminal list the model does not yet cover is refused with a diagnostic that names it and has a `GAPS.md` row; nothing is approximated or ignored silently.
- **The interface rules are design §3.** Parameter names are ngspice's; everything else is full words; the rename table is closed. A family's page (`interface/<family>.md`) is written by the phase's planner, who decides what the rules leave open and records it there; **the user is informed in the phase's report and does not review the page** (user, 2026-11-27).
- **The notice.** Every file of `std/spice/` that restates an ngspice source starts with the header of T10 and every such module's `///` ends by naming its ngspice files and `std/spice/NOTICE`; a model task adds its files to the list in `NOTICE`.
- **The code follows the specification.** `alias` and `convolve` are written into `docs/spec/` (and `docs/abi/`) before their code; where code and specification differ, the code is wrong. A code written into the specification before the code that raises it is a row of `crates/piperine-language/tests/support/code_owners.tsv` (owner `spice-models`) until a source raises it; then the row goes, in the same commit. A section of `docs/abi/` is cited `ABI §n.m`.
- **The object model mirrors the source.** No elaboration step replaces an alias by its expansion in what the POM shows.
- **Code rules** (Rust touched by phases 0 and 9, and test support): no free function; one purpose per type; full words; a `///` on every new item; no `#[allow]`; qualified enum variants; no macro. MSL in `std/spice/`: full words for everything but params, a `///` on every module and param, one device per file.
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
| A model of `std::spice` | parity | its matrix of design §6.2 complete; every param set by a twin; three temperatures; both backends; ngspice's own decks where they exist | data in `crates/piperine-parity/tests/spice/<family>/<model>/**`, walked by `crates/piperine-parity/tests/parity/spice/<family>.rs` | `cargo test -p piperine-parity --test parity spice::<family>` |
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
| Feature (once, in the final verification) | `cargo test --workspace` with ngspice-47 installed |


## Execution Plan

Phases run in the order of the lanes above: 0, then 9 (V1 order, item 5); the rest after `spec-closure` and `conformance` (item 8), 1 to 4 in one lane and the later ones as their first task's `Depends on` allows. Within a phase, a task starts when the tasks it depends on are committed. Each diagram lists the dependencies inside its phase, one `A -> B` per line (B depends on A); a dependency on an earlier phase is in the task's `Depends on` only.

| Phase | Content | Tasks | Count | Runs |
| --- | --- | --- | --- | --- |
| 0 | Ground | T1–T19 | 19 | first (V1 item 5) |
| 1 | Resistors, capacitors, DC and AC sources, controlled sources | T20–T29 | 10 | after `spec-closure` + `conformance` (V1 item 8) |
| 2 | Inductors, waveforms, behavioural sources | T30–T39 | 10 | after `spec-closure` + `conformance` (V1 item 8) |
| 3 | Switches and the lossless line | T40–T45 | 6 | after `spec-closure` + `conformance` (V1 item 8) |
| 4 | Diodes and the uniform RC line | T46–T54 | 9 | after `spec-closure` + `conformance` (V1 item 8) |
| 5 | JFETs and the Statz MESFET | T55–T61 | 7 | after `spec-closure` + `conformance` (V1 item 8) |
| 6 | The bipolar transistor | T62–T66 | 5 | after `spec-closure` + `conformance` (V1 item 8) |
| 7 | MOS levels 1, 2, 3, 6 and 9 | T67–T76 | 10 | after `spec-closure` + `conformance` (V1 item 8) |
| 8 | The power MOSFET, MESA and HFET | T77–T83 | 7 | after `spec-closure` + `conformance` (V1 item 8) |
| 9 | The history convolution primitive | T84–T88 | 5 | after phase 0 (V1 item 5) |
| 10 | Lossy and coupled lines | T89–T94 | 6 | after `spec-closure` + `conformance` (V1 item 8) |
| 11 | BSIM1 and BSIM2 | T95–T99 | 5 | after `spec-closure` + `conformance` (V1 item 8) |
| 12 | BSIM3 | T100–T108 | 9 | after `spec-closure` + `conformance` (V1 item 8) |
| 13 | VBIC and HICUM | T109–T117 | 9 | after `spec-closure` + `conformance` (V1 item 8) |
| 14 | BSIM4 | T118–T127 | 10 | after `spec-closure` + `conformance` (V1 item 8) |
| 15 | Silicon-on-insulator | T128–T136 | 9 | after `spec-closure` + `conformance` (V1 item 8) |
| 16 | HiSIM | T137–T144 | 8 | after `spec-closure` + `conformance` (V1 item 8) |
| 17 | Close | T145–T148 | 4 | after `spec-closure` + `conformance` (V1 item 8) |

**148 tasks.**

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
starts: T20
T20 -> T21
T21 -> T22
T20 -> T23
T23 -> T24
T20 -> T25
T25 -> T26
T26 -> T27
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

**Done (T13)**: Rendering again from a checkout of the tag `ngspice-47` did not reproduce the committed `models/*.md`: `extract.py` read the files of a device in the order the file system listed them, and the default it keeps is the first it meets, so about twenty heuristic default cells of `mosfet.md`, `bsim.md` and `soi.md` (the `ic…` initial voltages, `gamma`, `phi`, `kp` of levels 1 to 3 and of the SOI model) depended on the machine. The extractor now reads the files in sorted path order and the three files are the rendering of that order (the counts, 757 instance and 10,270 model parameters, did not move; each such cell is a "given-ness read" or "computed default" row that the family's mapping task decides by hand anyway). `render.py` also writes `models/parameters.tsv`: `device`, `table`, `ngspice name`, `MSL name`, `type` and `exclusion`, one row for each of the 11,027 settable parameters (the instance table, the model table and any other table of the device: the mutual inductor's makes the 52nd device in 51 directories); a row has an MSL name or an `exclusion`, the `Id` of a row of design §3.9, whose table gained that column; the `sens_*` rows and the type keywords are dropped before the count, so `sens` and `model-keyword` are the two ids no row carries. The test renders from the checkout `NGSPICE_SOURCE` names and compares every file byte for byte; without the variable it prints a `SKIP` line and compares nothing (a Rust test has no state between pass and skip: the line is the notice, as `PIPERINE_NGSPICE=skip` does for ngspice itself). The other three tests need no checkout. The tests are a_fresh_rendering_is_byte_identical, the_extractor_reads_the_files_in_a_fixed_order, parameters_has_one_row_per_settable_parameter_of_the_in_scope_devices and every_row_is_a_param_or_a_row_of_the_closed_list_and_never_neither.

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

**Done (T17)**: **the stage fails: the spike's model does not compile.** `ScaleFixture` (`tests/source_execution/scale.rs`) writes the model (900 params, four `i32` selectors with a chain of 60 body `let`s each, 30 chains of 100 `let`s in the `analog` block with `if` on `vds` and `exp`/`ln`/`sqrt`, four internal nodes, twelve `ddt` charges, fourteen noise sources) into `tests/scale/compact.msl`, held fresh by `PIPERINE_WRITE_SCALE_FIXTURE=1`. Measured (processor time, debug, load 15 to 40): at 3,000 `let`s elaborate 125 s, plan 32 s and 1.1 GB, print 192 s, then `rustc` above 2.5 GB (killed by the task's cap) and above 17 GB after five minutes uncapped; at 1,000 `let`s above 8 GB; at 300, 147 s and 1.4 GB; at 100, 20 s and 400 MB; every analysis under 0.1 s where the model compiles. The causes, each a `GAPS.md` row owned by `compact-model-scale` (a new feature in `ROADMAP.md` for the user to place, before phase 10): V17 the whole block printed as one generic function of 108,074 lines that `rustc` cannot build; V18 a body `let` lowered again at each read, exponential in a chain read twice per link; V19 `Locator::origin` quadratic in the file; V20 `ExpressionPrinter::names` quadratic in the locals. Phases 11 to 16 are marked blocked on it. The kept test runs the same model with one chain of 100 `let`s through every stage (elaborate, plan, print, compile, bind, operating point, a 13-point DC sweep, a 31-point AC sweep, a 5 ns transient), each stage bounded as a ratio of its processor time to a parse of that model (T11's method, since time alone moved with the load) and by 2.5 GB; `PIPERINE_SCALE_SPIKE_CHAINS=<n>` measures n chains (a `SKIP` line without it, as T13 does). Compiled only, per MD-92: the interpreter refuses the model's `i32` params, noise and `now()` by name (GAPS §4.7); a variant without them ran on it in 147 s and 1.2 GB per analysis through the CLI, recorded in `spike.md`. Decisions: "60 body `let`s per selector" read as a chain per selector branching on it; each link reads the one before once, since two reads make V18 stop the measurement first; baseline.md sets no time bound for the spike, so the task's 2.5 GB is the bound that fails. The tests are the_committed_fixture_is_the_one_the_generator_writes, the_fixture_has_the_size_of_a_large_device_model, the_large_model_runs_every_analysis_and_each_stage_stays_within_its_bound and the_size_the_variable_names_prints_the_cost_of_each_stage.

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



**Done (T19)**: the commit closes the text of phase 0; three points are left open, by the orchestrator's instruction. `models/excluded.md` (and `tools/render.py`, which writes it) lists the six devices and, in a section of its own, the 81 code models by library (names from the `Spice_Model_Name` of each `ifspec.ifs` of ngspice-47: analog 24, digital 32, spice2poly 1, table 2, tlines 5, xtradev 13, xtraevt 4); `GAPS.md` §4.9 has one row per name saying "not provided" (D6, D7), the refused parameters of design §3.9 (`distortion`, `port-analysis`, `host-drive`) and capability N3 with its owner (phase 9 of this feature); `ROADMAP.md` says phase 0 delivered and phase 9 next. `spice::excluded` (two tests, in `tests/documentation/spice.rs`) reads the page and holds every name against a `GAPS.md` row that says "not provided"; its tests are a_name_without_a_row_that_says_not_provided_is_found and every_excluded_device_and_code_model_is_a_row_of_the_gaps_file_that_says_not_provided. **Left open**: (1) `CLAUDE.md` is not edited (`alias`, `std::spice`): the orchestrator forbade it for this run; (2) the Book, Specification and ABI artifacts are not republished: the orchestrator runs them; (3) the merge to `main` and the push to `main` are the orchestrator's, after one full gate and the Verifier at the end of phases 0 and 9; "every gate runs in the suite" is that full gate's. The ledger `allowances/proof_ledger.tsv` had no planned-proof row for T18 or T19 to delete.

### Phase 1: Resistors, capacitors, DC and AC sources, controlled sources

```
starts: T20
T20 -> T21
T21 -> T22
T20 -> T23
T23 -> T24
T20 -> T25
T25 -> T26
T26 -> T27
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

**Done (T13)**: Rendering again from a checkout of the tag `ngspice-47` did not reproduce the committed `models/*.md`: `extract.py` read the files of a device in the order the file system listed them, and the default it keeps is the first it meets, so about twenty heuristic default cells of `mosfet.md`, `bsim.md` and `soi.md` (the `ic…` initial voltages, `gamma`, `phi`, `kp` of levels 1 to 3 and of the SOI model) depended on the machine. The extractor now reads the files in sorted path order and the three files are the rendering of that order (the counts, 757 instance and 10,270 model parameters, did not move; each such cell is a "given-ness read" or "computed default" row that the family's mapping task decides by hand anyway). `render.py` also writes `models/parameters.tsv`: `device`, `table`, `ngspice name`, `MSL name`, `type` and `exclusion`, one row for each of the 11,027 settable parameters (the instance table, the model table and any other table of the device: the mutual inductor's makes the 52nd device in 51 directories); a row has an MSL name or an `exclusion`, the `Id` of a row of design §3.9, whose table gained that column; the `sens_*` rows and the type keywords are dropped before the count, so `sens` and `model-keyword` are the two ids no row carries. The test renders from the checkout `NGSPICE_SOURCE` names and compares every file byte for byte; without the variable it prints a `SKIP` line and compares nothing (a Rust test has no state between pass and skip: the line is the notice, as `PIPERINE_NGSPICE=skip` does for ngspice itself). The other three tests need no checkout. The tests are a_fresh_rendering_is_byte_identical, the_extractor_reads_the_files_in_a_fixed_order, parameters_has_one_row_per_settable_parameter_of_the_in_scope_devices and every_row_is_a_param_or_a_row_of_the_closed_list_and_never_neither.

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

**Done (T17)**: **the stage fails: the spike's model does not compile.** `ScaleFixture` (`tests/source_execution/scale.rs`) writes the model (900 params, four `i32` selectors with a chain of 60 body `let`s each, 30 chains of 100 `let`s in the `analog` block with `if` on `vds` and `exp`/`ln`/`sqrt`, four internal nodes, twelve `ddt` charges, fourteen noise sources) into `tests/scale/compact.msl`, held fresh by `PIPERINE_WRITE_SCALE_FIXTURE=1`. Measured (processor time, debug, load 15 to 40): at 3,000 `let`s elaborate 125 s, plan 32 s and 1.1 GB, print 192 s, then `rustc` above 2.5 GB (killed by the task's cap) and above 17 GB after five minutes uncapped; at 1,000 `let`s above 8 GB; at 300, 147 s and 1.4 GB; at 100, 20 s and 400 MB; every analysis under 0.1 s where the model compiles. The causes, each a `GAPS.md` row owned by `compact-model-scale` (a new feature in `ROADMAP.md` for the user to place, before phase 10): V17 the whole block printed as one generic function of 108,074 lines that `rustc` cannot build; V18 a body `let` lowered again at each read, exponential in a chain read twice per link; V19 `Locator::origin` quadratic in the file; V20 `ExpressionPrinter::names` quadratic in the locals. Phases 11 to 16 are marked blocked on it. The kept test runs the same model with one chain of 100 `let`s through every stage (elaborate, plan, print, compile, bind, operating point, a 13-point DC sweep, a 31-point AC sweep, a 5 ns transient), each stage bounded as a ratio of its processor time to a parse of that model (T11's method, since time alone moved with the load) and by 2.5 GB; `PIPERINE_SCALE_SPIKE_CHAINS=<n>` measures n chains (a `SKIP` line without it, as T13 does). Compiled only, per MD-92: the interpreter refuses the model's `i32` params, noise and `now()` by name (GAPS §4.7); a variant without them ran on it in 147 s and 1.2 GB per analysis through the CLI, recorded in `spike.md`. Decisions: "60 body `let`s per selector" read as a chain per selector branching on it; each link reads the one before once, since two reads make V18 stop the measurement first; baseline.md sets no time bound for the spike, so the task's 2.5 GB is the bound that fails. The tests are the_committed_fixture_is_the_one_the_generator_writes, the_fixture_has_the_size_of_a_large_device_model, the_large_model_runs_every_analysis_and_each_stage_stays_within_its_bound and the_size_the_variable_names_prints_the_cost_of_each_stage.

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
- [ ] the six devices and 81 code models are listed by name as not provided, and `spice::excluded` passes
- [ ] every gate runs in the suite
- [ ] phase 0 is merged to `main` and the artifacts are republished

**Tests**: `crates/piperine-repository-guards/tests/documentation/spice.rs` (`spice::excluded`)
**Gate**: Build; Run gates; Run book; Run spec
**Commit**: `docs: spice-models phase 0 closes`

---

### Phase 1: Resistors, capacitors, DC and AC sources, controlled sources

The first delivery: eight modules, the twins every later phase builds on, and the first sections of the Book's part.

#### T20: Interface page: `Resistor`, `SemiconductorResistor`, `Capacitor`, `SemiconductorCapacitor`, `VoltageSource`, `CurrentSource`, the four controlled sources

**What**: Write `interface/linear.md` for `Resistor`, `SemiconductorResistor`, `Capacitor`, `SemiconductorCapacitor`, `VoltageSource`, `CurrentSource`, the four controlled sources: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. The tables of interface-review §3.1, §3.2, §4.1 and §4.3 are the start; complete the units of the capacitor and of the sources.
**Where**: `.specs/features/spice-models/interface/linear.md`
**Depends on**: T19
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, linear`

#### T21: `Resistor` and `SemiconductorResistor`

**What**: Both modules per `interface/linear.md`: conductance with `m` and `scale`; `tc1`/`tc2` or `tce`; `ac`; the 1 pΩ floor; thermal noise and flicker noise over the effective noise area; `noisy`; `bv_max` as a warning record placed only when given. Written from `res/{ressetup,restemp,resload,resnoise,resparam,ressoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/passive.msl`
**Depends on**: T20
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] `r` required in one, `rsh` and `l` in the other; `r` given in the geometric one wins
- [ ] the temperature factor is ngspice's for each of the three coefficient cases
- [ ] noise sources are named `thermal` and `1overf`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/passive/`
**Gate**: Build; Run parity-passive; Run stdlib
**Commit**: `feat(std): spice Resistor and SemiconductorResistor`

#### T22: Parity matrix: the resistors

**What**: Fill the parity matrix of the resistors (design §6.2): value; geometry with `narrow` and `short`; `tc1`/`tc2` and `tce` at three temperatures; `tnom`; `m` and `scale`; `ac` in an AC sweep; thermal and flicker noise with and without geometry; `noisy` off. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Reuse the netlists `divider`, `temp_res`, `tnom_res`, `noise_rc` of `tests/e2e/twins/`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/passive/`, `crates/piperine-parity/tests/parity/spice/passive.rs`
**Depends on**: T21
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-passive; Run gates
**Commit**: `test(parity): spice the resistors matrix`

#### T23: `Capacitor` and `SemiconductorCapacitor`

**What**: Both modules: `ddt(c_effective * v)`; the geometric value from `cj`, `cjsw`, `l`, `w`, `narrow`, `short`, `del`, or from `di` and `thick`; temperature coefficients; `m`, `scale`; `ic` by §16 H7; `bv_max`. Written from `cap/{capsetup,captemp,capload,capparam,capsoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/passive.msl`
**Depends on**: T20
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] the geometric capacitance equals `captemp.c`'s for each given-ness case
- [ ] `ic` holds the branch only in a transient's operating point
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/passive/`
**Gate**: Build; Run parity-passive; Run stdlib
**Commit**: `feat(std): spice Capacitor and SemiconductorCapacitor`

#### T24: Parity matrix: the capacitors

**What**: Fill the parity matrix of the capacitors (design §6.2): value; geometry; `di`/`thick`; temperature; `m`, `scale`; `ic` (the `uic_rc` netlist); AC; a transient charge and discharge. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/passive/`, `crates/piperine-parity/tests/parity/spice/passive.rs`
**Depends on**: T23
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-passive; Run gates
**Commit**: `test(parity): spice the capacitors matrix`

#### T25: `VoltageSource` and `CurrentSource`

**What**: `dc`, `acmag`, `acphase` (degrees), source stepping through `source_scale()`, the optional waveform value input (used in a transient; its value at time 0 is the DC value when `dc` is left out), `m` on the current source. Written from `vsrc/{vsrcload,vsrcacld,vsrcpar,vsrctemp}.c`, `isrc/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source.msl`
**Depends on**: T20
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] the DC value follows ngspice's rule for the four cases (dc, waveform, both, neither)
- [ ] `acphase` is converted to radians once
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice VoltageSource and CurrentSource`

#### T26: The four linear controlled sources

**What**: `VoltageControlledVoltageSource`, `VoltageControlledCurrentSource`, `CurrentControlledCurrentSource`, `CurrentControlledVoltageSource`: `gain`, `m` on the current outputs; the current-controlled pair owns its sensing branch `(sp, sn)`. Written from `vcvs/*`, `vccs/*`, `cccs/*`, `ccvs/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/controlled.msl`
**Depends on**: T25
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] the sensing branch is a short whose flow is read
- [ ] each equals its ngspice element in a twin where ngspice has the named 0 V source
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice The four linear controlled sources`

#### T27: Parity matrix: the sources and controlled sources

**What**: Fill the parity matrix of the sources and controlled sources (design §6.2): DC, AC magnitude and phase, both together; source stepping in a circuit that needs it (`homotopy_bias`, `homotopy_sink`); each controlled source in DC, AC and transfer function; gain signs; `m`. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/source/`, `crates/piperine-parity/tests/parity/spice/source.rs`
**Depends on**: T26
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-source; Run gates
**Commit**: `test(parity): spice the sources and controlled sources matrix`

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

**What**: Write the Book sections of this phase: the part's opening chapter "Using the SPICE library" (first version: `use`, names, units, an `alias` as a card, temperature, multiplicity, what differs from ngspice, what is not provided, the start of the translation table); "Passive elements": resistor, capacitor; "Sources and switches": DC and AC sources, the four controlled sources, current sensing. Build the generator of the reference tables. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T28
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-passive; Run gates; Run spec
**Commit**: `docs(book): spice phase 1`

---

### Phase 2: Inductors, waveforms, behavioural sources

#### T30: Interface page: `Inductor`, `GeometricInductor`, `MutualInductor`, the eight waveforms, `BehavioralVoltageSource`, `BehavioralCurrentSource`

**What**: Write `interface/reactive.md` for `Inductor`, `GeometricInductor`, `MutualInductor`, the eight waveforms, `BehavioralVoltageSource`, `BehavioralCurrentSource`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. For each waveform, the parameters ngspice defaults from the `.tran` card and what C3 makes of each.
**Where**: `.specs/features/spice-models/interface/reactive.md`
**Depends on**: T29
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, reactive`

#### T31: `Inductor`, `GeometricInductor`, `MutualInductor`

**What**: The inductor as a potential branch `ddt(l * i + sqrt(l) * coupled)`, with the public node `link` of a nature `FluxLink` the library declares (design §5.2); the geometric inductance of ngspice's model; `MutualInductor(a, b) { k }` contributing `k · potential(other)` into each link; temperature coefficients, `m`, `scale`, `ic`. Written from `ind/{indsetup,indtemp,indload,indparam,mutsetup,muttemp}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/passive.msl`
**Depends on**: T30
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] two coupled inductors give `M = k·sqrt(l1·l2)` exactly
- [ ] an uncoupled inductor's link carries no flow and changes no result
- [ ] three inductors coupled pairwise solve
- [ ] `k` outside [−1, 1] is refused by `where`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/passive/`
**Gate**: Build; Run parity-passive; Run stdlib
**Commit**: `feat(std): spice Inductor, GeometricInductor, MutualInductor`

#### T32: Parity matrix: the inductors

**What**: Fill the parity matrix of the inductors (design §6.2): value; geometry; temperature; `ic`; AC of an RL and an RLC; a transformer at `k` 0.1, 0.9 and 1 in AC and transient; three windings. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/passive/`, `crates/piperine-parity/tests/parity/spice/passive.rs`
**Depends on**: T31
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-passive; Run gates
**Commit**: `test(parity): spice the inductors matrix`

#### T33: Waveforms `pulse`, `sine`, `exponential`

**What**: Result modules with params per `interface/reactive.md`. `pulse` keeps its segment in a signal and schedules each corner with `at`; `np` ends the train. Written from `vsrc/vsrcload.c`, `vsrc/vsrcacct.c` (breakpoints); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source.msl`
**Depends on**: T30
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] each corner is a time point
- [ ] the value at every instant equals `vsrcload.c`'s formula
- [ ] `tr`, `tf` not positive are refused by `where`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice Waveforms pulse, sine, exponential`

#### T34: Waveforms `piecewise_linear`, `frequency_modulated`, `amplitude_modulated`

**What**: `piecewise_linear<const N>` with `r` (repeat) and `td`; the two modulated waveforms with ngspice's limits (`mdi` limited to `fc / fm`). Written from `vsrc/vsrcload.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source.msl`
**Depends on**: T33
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] a PWL corner is a time point; times not increasing are refused
- [ ] `r` repeats from the given time as ngspice does
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice Waveforms piecewise_linear, frequency_modulated, amplitude_modulated`

#### T35: Waveforms `transient_noise`, `transient_random`

**What**: White, 1/f and random-telegraph noise in time, and the four random distributions, each with a `seed` param and its state in a signal. Written from `vsrc/vsrcload.c`, `maths/misc/randnumb.c`, `frontend/trannoise/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source.msl`
**Depends on**: T34
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the same seed gives the same run on both backends
- [ ] mean, variance and spectrum slope match ngspice's within the `NOISE` contract over a long run
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice Waveforms transient_noise, transient_random`

#### T36: Parity matrix: the waveforms

**What**: Fill the parity matrix of the waveforms (design §6.2): each waveform with defaults and with every parameter set; corners between print points; a waveform on a current source; two waveforms added; the statistical comparison of the two random ones. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Reuse `tran_pwl_rc`, `tran_square_rc`, `tran_corner`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/source/`, `crates/piperine-parity/tests/parity/spice/source.rs`
**Depends on**: T35
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-source; Run gates
**Commit**: `test(parity): spice the waveforms matrix`

#### T37: `BehavioralVoltageSource` and `BehavioralCurrentSource`

**What**: The expression is the value input; `tc1`, `tc2`, `reciproctc`, `temp`, `dtemp`, `m`, `reciprocm` as ngspice applies them. Written from `asrc/{asrcload,asrcacld,asrctemp,asrcpar}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/source.msl`
**Depends on**: T30
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] the temperature factor multiplies or divides as `reciproctc` says
- [ ] an expression over a voltage and over a sensed current both linearize in AC
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/source/`
**Gate**: Build; Run parity-source; Run stdlib
**Commit**: `feat(std): spice BehavioralVoltageSource and BehavioralCurrentSource`

#### T38: Parity matrix: the behavioural sources

**What**: Fill the parity matrix of the behavioural sources (design §6.2): a product of two voltages; a nonlinear function; a current-dependent expression; temperature coefficients; AC around a bias; a polynomial source (the `POLY` translation). Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/source/`, `crates/piperine-parity/tests/parity/spice/source.rs`
**Depends on**: T37
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-source; Run gates
**Commit**: `test(parity): spice the behavioural sources matrix`

#### T39: Book and close: phase 2

**What**: Write the Book sections of this phase: "Passive elements": inductor, coupled inductors and transformers; "Sources and switches": the eight waveforms (each drawn with its parameters), a waveform of your own, behavioural sources; the translation table's B-source function names. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T32, T36, T38
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-source; Run gates; Run spec
**Commit**: `docs(book): spice phase 2`

---

### Phase 3: Switches and the lossless line

#### T40: Interface page: `VoltageControlledSwitch`, `CurrentControlledSwitch`, `LosslessTransmissionLine`

**What**: Write `interface/switching.md` for `VoltageControlledSwitch`, `CurrentControlledSwitch`, `LosslessTransmissionLine`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. 
**Where**: `.specs/features/spice-models/interface/switching.md`
**Depends on**: T39
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, switching`

#### T41: The two switches

**What**: A `Bit` state with hysteresis changed at located crossings of the control; `ron`, `roff`; `initial`; the thermal noise of the present resistance; the current switch owns its sensing branch. Written from `sw/{swsetup,swload,swnoise,swtrunc}.c`, `csw/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/switch.msl`
**Depends on**: T40
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] hysteresis closes above `vt + vh` and opens below `vt − vh`
- [ ] with `initial` left out the operating point settles the state from the control
- [ ] noise follows the state
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/switch/`
**Gate**: Build; Run parity-switch; Run stdlib
**Commit**: `feat(std): spice The two switches`

#### T42: Parity matrix: the switches

**What**: Fill the parity matrix of the switches (design §6.2): on and off in DC; a sweep up and down through the hysteresis; `initial` each way; transient switching of a load; noise in each state (the `noise_switch`, `noise_switch_off`, `noise_csw` netlists). Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/switch/`, `crates/piperine-parity/tests/parity/spice/switch.rs`
**Depends on**: T41
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-switch; Run gates
**Commit**: `test(parity): spice the switches matrix`

#### T43: `LosslessTransmissionLine`

**What**: The method of characteristics with `delay`; `td` or `f` with `nl` under one `where`; the four initial conditions. Written from `tra/{trasetup,traload,traacld,tratemp,traaccept,tratrunc}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line.msl`
**Depends on**: T40
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] `td` from `f` and `nl` equals ngspice's
- [ ] a matched line shows no reflection; an open one doubles the step
- [ ] AC is `exp(−jω·td)`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice LosslessTransmissionLine`

#### T44: Parity matrix: the lossless line

**What**: Fill the parity matrix of the lossless line (design §6.2): matched, open and shorted ends with a step and with a sine; `td` and `f`/`nl`; AC magnitude and phase; initial conditions (the `delay_tline` netlist). Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/line/`, `crates/piperine-parity/tests/parity/spice/line.rs`
**Depends on**: T43
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-line; Run gates
**Commit**: `test(parity): spice the lossless line matrix`

#### T45: Book and close: phase 3

**What**: Write the Book sections of this phase: "Sources and switches": switches and hysteresis, a relaxation oscillator; "Transmission lines": the lossless line, reflections and termination. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T42, T44
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-switch; Run gates; Run spec
**Commit**: `docs(book): spice phase 3`

---

### Phase 4: Diodes and the uniform RC line

The first nonlinear device, and the functions every junction of every later model uses.

#### T46: Interface page: `Diode`, `GeometricDiode`, the two self-heating modules, `UniformRcLine`

**What**: Write `interface/diode.md` for `Diode`, `GeometricDiode`, the two self-heating modules, `UniformRcLine`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. Every one of the 68 model params with its unit; which `tlev`/`tlevc` value selects which temperature law; which checks of `diosetup.c` and `diotemp.c` are fatal.
**Where**: `.specs/features/spice-models/interface/diode.md`
**Depends on**: T45
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, diode`

#### T47: `std::spice::junction`

**What**: Functions: depletion charge and capacitance with the `fc` linearization; the temperature laws of saturation current, built-in potential, grading and capacitance for each `tlev`/`tlevc`; the critical voltage; `limitlog`. Pure `fn`s, each documented with the ngspice lines it restates. Written from `dio/diotemp.c`, `devsup.c` (`DEVpnjlim`, `DEVlimitlog`), `bjt/bjttemp.c` for the shared forms; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/junction.msl`
**Depends on**: T46
**Requirement**: SPM-19, SPM-20, SPM-22, SPM-25
**Executor**: Opus

**Done when**:
- [ ] each function equals its C original on a grid of inputs to 1e-12 relative (a test holds the grid, computed once from ngspice's code and committed with its provenance)
- [ ] `limitlog` satisfies `f(x, x) == x`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice std::spice::junction`

#### T48: `Diode`: currents and temperature

**What**: Forward current with knee (`ikf`), sidewall, recombination (`isr`, `nr`), reverse with knee (`ikr`), breakdown with ngspice's matching of `bv` to `ibv`, tunnelling, the junction shunt `gmin()`, series resistance with its internal node when `rs > 0`, `area`, `pj`, `m`; limiting by `pnjlim` with ngspice's critical voltages; `off`; the full temperature update. Written from `dio/{diosetup,diotemp,dioload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/diode.msl`
**Depends on**: T47
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each region's current equals ngspice's in a single-point twin
- [ ] the breakdown voltage after matching equals `diotemp.c`'s
- [ ] with `rs` zero there is no internal node
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice Diode: currents and temperature`

#### T49: `Diode`: charge, noise, reported quantities

**What**: Depletion charge (bottom and sidewall), diffusion charge `tt`, soft recovery `vp` with its node; shot, thermal and flicker noise for the bottom and the sidewall junction; the operating-point variables of `dioask.c`; `ic`; the safe-operating-area records. Written from `dio/{dioload,dionoise,dioask,diosoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/diode.msl`
**Depends on**: T48
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] noise sources carry ngspice's names
- [ ] `cd`, `gd`, `charge` equal ngspice's reported values
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice Diode: charge, noise, reported quantities`

#### T50: `GeometricDiode` and the self-heating modules

**What**: Level 3: scaling by `l`, `w` with `xw`, the metal and polysilicon capacitances. `DiodeSelfHeating` and `GeometricDiodeSelfHeating`: the junction temperature from the `Thermal` port, `rth0`, `cth0`, the dissipated power as its flow. The four modules share their equations through functions. Written from `dio/{diosetup,diotemp,dioload}.c` (level 3, the thermal branches); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/diode.msl`
**Depends on**: T49
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the level-3 areas and capacitances equal `diosetup.c`'s
- [ ] with the thermal port held at 0 K rise the self-heating module equals the plain one
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/diode/`
**Gate**: Build; Run parity-diode; Run stdlib
**Commit**: `feat(std): spice GeometricDiode and the self-heating modules`

#### T51: Parity matrix: the diodes

**What**: Fill the parity matrix of the diodes (design §6.2): forward low injection, knee, resistance-limited; reverse leakage, breakdown, tunnelling, recombination; `area` and `pj`; sidewall; each `tlev`/`tlevc`; three temperatures; AC at four biases; reverse recovery with `tt` and `vp`; each noise source at two frequencies; self-heating in DC and transient; level 3 geometry. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Reuse the ten diode netlists of `tests/e2e/twins/` and move those twins to the library's `Diode`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/diode/`, `crates/piperine-parity/tests/parity/spice/diode.rs`
**Depends on**: T50
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-diode; Run gates
**Commit**: `test(parity): spice the diodes matrix`

#### T52: `UniformRcLine`

**What**: Generation of the lump ladder with ngspice's geometric progression and lump count; capacitors, or reverse diodes when `isperl` is given. Written from `urc/urcsetup.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line.msl`
**Depends on**: T49
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] the lump values equal `urcsetup.c`'s for `n` given and for `n` from `fmax`
- [ ] `l` and `n` are structural
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice UniformRcLine`

#### T53: Parity matrix: the uniform RC line

**What**: Fill the parity matrix of the uniform RC line (design §6.2): the six `urc_*` netlists of `tests/e2e/twins/`: lump counts 2, 5, 10, the count from `fmax`, a taper, the diode variant; AC and transient. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/line/`, `crates/piperine-parity/tests/parity/spice/line.rs`
**Depends on**: T52
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-line; Run gates
**Commit**: `test(parity): spice the uniform RC line matrix`

#### T54: Book and close: phase 4

**What**: Write the Book sections of this phase: "Diodes" (the whole chapter: junction, DC parameters, breakdown, charge and recovery, temperature, noise, the geometric diode, self-heating; a rectifier, a Zener regulator, reverse recovery, a varactor); "Passive elements": the uniform RC line. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T51, T53
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-diode; Run gates; Run spec
**Commit**: `docs(book): spice phase 4`

---

### Phase 5: JFETs and the Statz MESFET

#### T55: Interface page: `Jfet`, `Jfet2`, `Mesfet`

**What**: Write `interface/jfet.md` for `Jfet`, `Jfet2`, `Mesfet`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. 
**Where**: `.specs/features/spice-models/interface/jfet.md`
**Depends on**: T54
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, jfet`

#### T56: `Jfet`

**What**: Shichman-Hodges with the Sydney University terms (`b`, `vtotc`, `bex`, `betatce`); gate junctions with the shared functions; `rd`, `rs` nodes; limiting by `fetlim` and `pnjlim`; noise per `nlev` with `gdsnoi`; reported quantities; both polarities. Written from `jfet/{jfetset,jfettemp,jfetload,jfetnoi,jfetask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/jfet.msl`
**Depends on**: T55
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the drain current equals ngspice's in each region and in reverse
- [ ] noise equals ngspice's for `nlev` 0 to 3
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/jfet/`
**Gate**: Build; Run parity-jfet; Run stdlib
**Commit**: `feat(std): spice Jfet`

#### T57: `Jfet2`

**What**: The Parker-Skellern model: `psmodel.c`'s current and charge, its 39 params. Written from `jfet2/{jfet2set,jfet2temp,jfet2load,jfet2noi,psmodel}.c`, `jfet2parm.h`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/jfet.msl`
**Depends on**: T55
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal `psmodel.c`'s on the grid of the ngspice `tests/jfet` decks
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/jfet/`
**Gate**: Build; Run parity-jfet; Run stdlib
**Commit**: `feat(std): spice Jfet2`

#### T58: `Mesfet`

**What**: The Statz model: current, the gate charge model, noise. Written from `mes/{messetup,mestemp,mesload,mesnoise,mesask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/mesfet.msl`
**Depends on**: T55
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and capacitances equal ngspice's across the knee
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Mesfet`

#### T59: Parity matrix: the JFETs

**What**: Fill the parity matrix of the JFETs (design §6.2): transfer and output curves; pinch-off, ohmic, saturation, reverse; gate forward conduction; both polarities; AC capacitances; noise per `nlev`; three temperatures; ngspice's `tests/jfet` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Reuse `jfet_bias`, `jfet_id_vds`, `noise_jfet`, `noise_jfet_nlev3`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/jfet/`, `crates/piperine-parity/tests/parity/spice/jfet.rs`
**Depends on**: T56, T57
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-jfet; Run gates
**Commit**: `test(parity): spice the JFETs matrix`

#### T60: Parity matrix: the MESFET

**What**: Fill the parity matrix of the MESFET (design §6.2): transfer and output curves; both polarities; AC; noise; ngspice's `tests/mes` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mesfet/`, `crates/piperine-parity/tests/parity/spice/mesfet.rs`
**Depends on**: T58
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mesfet; Run gates
**Commit**: `test(parity): spice the MESFET matrix`

#### T61: Book and close: phase 5

**What**: Write the Book sections of this phase: "JFETs, MESFETs and HFETs": the Shichman-Hodges JFET, Parker-Skellern, the Statz MESFET; a JFET source follower, a MESFET amplifier. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T59, T60
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-jfet; Run gates; Run spec
**Commit**: `docs(book): spice phase 5`

---

### Phase 6: The bipolar transistor

#### T62: Interface page: `Bjt`

**What**: Write `interface/bjt.md` for `Bjt`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. All 123 model params; the `subs` default by polarity; `tlev`/`tlevc`; the per-parameter temperature coefficients; the quasi-saturation set.
**Where**: `.specs/features/spice-models/interface/bjt.md`
**Depends on**: T54
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bjt`

#### T63: `Bjt`: currents and temperature

**What**: Gummel-Poon transport current with Early effect and high injection (`nkf`), leakage, base resistance with `irb` modulation, `re`, `rc` nodes, the substrate junction for vertical and lateral devices, quasi-saturation (`rco`, `vo`, `gamma`), `area`, `areab`, `areac`, `m`; limiting; `off`; the temperature update. Written from `bjt/{bjtsetup,bjttemp,bjtload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/bjt.msl`
**Depends on**: T62
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the Gummel plot equals ngspice's over ten decades, both polarities
- [ ] the substrate current has ngspice's sign for lateral and vertical
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Bjt: currents and temperature`

#### T64: `Bjt`: charge, noise, reported quantities

**What**: Junction and diffusion charges, `xcjc` split, the bias dependence of `tf`, excess phase `ptf`, the quasi-saturation charge `qco`; the six noise sources; the reported quantities; `icvbe`, `icvce`; safe-operating-area records. Written from `bjt/{bjtload,bjtnoise,bjtask,bjtsoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/bjt.msl`
**Depends on**: T63
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ft` against `ic` equals ngspice's
- [ ] each noise source equals ngspice's at two frequencies
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Bjt: charge, noise, reported quantities`

#### T65: Parity matrix: the bipolar transistor

**What**: Fill the parity matrix of the bipolar transistor (design §6.2): Gummel plot; output curves with Early effect; forward and reverse active, saturation, cut-off; quasi-saturation; both polarities; lateral and vertical; AC and `ft`; storage time; each noise source; three temperatures; each `tlev`. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Reuse `bjt_ce`, `bjt_mirror`, `temp_bjt`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bipolar/`, `crates/piperine-parity/tests/parity/spice/bipolar.rs`
**Depends on**: T64
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bipolar; Run gates
**Commit**: `test(parity): spice the bipolar transistor matrix`

#### T66: Book and close: phase 6

**What**: Write the Book sections of this phase: "Bipolar transistors": Gummel-Poon from the ideal transistor up, Early effect, high injection, base resistance, charge and `ft`, temperature, noise; a common-emitter stage, a current mirror over temperature, a switching transistor. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T65
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-bipolar; Run gates; Run spec
**Commit**: `docs(book): spice phase 6`

---

### Phase 7: MOS levels 1, 2, 3, 6 and 9

#### T67: Interface page: `Mos1`, `Mos2`, `Mos3`, `Mos6`, `Mos9`

**What**: Write `interface/mos.md` for `Mos1`, `Mos2`, `Mos3`, `Mos6`, `Mos9`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. Which of `vto`, `kp`, `gamma`, `phi` is computed from which process params when left out, per level.
**Where**: `.specs/features/spice-models/interface/mos.md`
**Depends on**: T54
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, mos`

#### T68: Shared MOS parts: Meyer capacitances, bulk junctions

**What**: Functions for the Meyer gate capacitances, the bulk junction currents and charges with area and perimeter, the overlap capacitances, the drain and source resistances from `rd`/`rs` or `rsh` and squares. Decide risk R4 here: `c * ddt(v)`, or ngspice's averaging with the previous capacitance kept in a signal; the gate-charging twin decides. Written from `devsup.c` (`DEVqmeyer`, `DEVfetlim`, `DEVlimvds`), `mos1/mos1load.c` (junctions); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/meyer.msl`
**Depends on**: T67
**Requirement**: SPM-19, SPM-22, SPM-24
**Executor**: Opus

**Done when**:
- [ ] each function equals its C original on a grid
- [ ] the gate-charging twin passes `TRAN_VOLTAGE` with the form chosen, and spike.md records which
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Shared MOS parts: Meyer capacitances, bulk junctions`

#### T69: `Mos1`

**What**: Shichman-Hodges with source/drain interchange, process-derived parameters, body effect, the shared parts, noise per `nlev`, the reported quantities, `icv…`, both polarities. Written from `mos1/{mos1set,mos1temp,mos1load,mos1noi,mos1ask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos1.msl`
**Depends on**: T68
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `vto`, `kp`, `gamma`, `phi` derived from process params equal `mos1temp.c`'s
- [ ] current equals ngspice's in each region, in reverse mode and at three body biases
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos1`

#### T70: `Mos2`

**What**: Grove-Frohman: the saturation voltage by ngspice's quartic solution, velocity saturation, narrow- and short-channel terms, subthreshold with `nfs`. Written from `mos2/{mos2set,mos2temp,mos2load,mos2noi}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos2.msl`
**Depends on**: T69
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `vdsat` equals ngspice's on the grid
- [ ] subthreshold slope equals ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos2`

#### T71: `Mos3`

**What**: The semi-empirical model: `theta`, `eta`, `kappa`, `delta`, `vmax`, `xj`. Written from `mos3/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos3.msl`
**Depends on**: T69
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and `vdsat` equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos3`

#### T72: `Mos6`

**What**: Sakurai-Newton. ngspice has no noise entry for it: the module places none; AC follows from the block. The model's `ps` is `ps_sat`. Written from `mos6/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos6.msl`
**Depends on**: T69
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current equals ngspice's on the grid
- [ ] the module places no noise source
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos6`

#### T73: `Mos9`

**What**: The modified level 3. Written from `mos9/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/mos9.msl`
**Depends on**: T71
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current equals ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Mos9`

#### T74: Parity matrix: `Mos1`, `Mos2`, `Mos3`

**What**: Fill the parity matrix of `Mos1`, `Mos2`, `Mos3` (design §6.2): per model: `id`–`vgs` at low and high `vds`, `id`–`vds` at four `vgs`, each at three body biases; subthreshold, linear, saturation, reverse mode; both polarities; derived against given parameters; junction diodes; AC at five biases; an inverter and a ring oscillator; noise per `nlev`; three temperatures. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Reuse the fifteen `nmos*` and `noise_mos*` netlists and `uic_mos`. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mosfet/`, `crates/piperine-parity/tests/parity/spice/mosfet.rs`
**Depends on**: T70, T71
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mosfet; Run gates
**Commit**: `test(parity): spice Mos1, Mos2, Mos3 matrix`

#### T75: Parity matrix: `Mos6`, `Mos9`

**What**: Fill the parity matrix of `Mos6`, `Mos9` (design §6.2): the same rows, and ngspice's `tests/mos6` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mosfet/`, `crates/piperine-parity/tests/parity/spice/mosfet.rs`
**Depends on**: T72, T73
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mosfet; Run gates
**Commit**: `test(parity): spice Mos6, Mos9 matrix`

#### T76: Book and close: phase 7

**What**: Write the Book sections of this phase: "MOSFETs: the classic levels": level 1 from the square law, process-derived parameters, body effect, junctions and overlap, the Meyer capacitances, levels 2, 3, 6, 9 and what each adds; an inverter's transfer curve and delay, a differential pair. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T74, T75
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-mosfet; Run gates; Run spec
**Commit**: `docs(book): spice phase 7`

---

### Phase 8: The power MOSFET, MESA and HFET

#### T77: Interface page: `Vdmos`, `VdmosSelfHeating`, `Mesa`, `Hfet1`, `Hfet2`

**What**: Write `interface/power.md` for `Vdmos`, `VdmosSelfHeating`, `Mesa`, `Hfet1`, `Hfet2`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. The renamed `mj` and `m_knee`; the three MESA levels over one table; which HFET and MESA defaults the extractor did not find.
**Where**: `.specs/features/spice-models/interface/power.md`
**Depends on**: T54
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, power`

#### T78: `Vdmos` and `VdmosSelfHeating`

**What**: The power MOSFET: quasi-saturation, subthreshold, the nonlinear gate-drain capacitance, the body diode with recovery, the thermal network with junction and case nodes. Written from `vdmos/{vdmosset,vdmostemp,vdmosload,vdmosnoi,vdmosask,vdmossoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mosfet/vdmos.msl`
**Depends on**: T77
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current, the capacitances and the body diode equal ngspice's
- [ ] with the thermal ports held, the self-heating module equals the plain one
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mosfet/`
**Gate**: Build; Run parity-mosfet; Run stdlib
**Commit**: `feat(std): spice Vdmos and VdmosSelfHeating`

#### T79: `Mesa`

**What**: The three levels selected by `level: MesaLevel`; ngspice has no noise entry: none placed. Written from `mesa/{mesasetup,mesatemp,mesaload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/mesa.msl`
**Depends on**: T77
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each level equals ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Mesa`

#### T80: `Hfet1`

**What**: The HFET model with its gate and parasitic nodes. Written from `hfet1/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/hfet1.msl`
**Depends on**: T77
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Hfet1`

#### T81: `Hfet2`

**What**: The simplified HFET. Written from `hfet2/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/mesfet/hfet2.msl`
**Depends on**: T80
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/mesfet/`
**Gate**: Build; Run parity-mesfet; Run stdlib
**Commit**: `feat(std): spice Hfet2`

#### T82: Parity matrix: `Vdmos`, `Mesa`, `Hfet1`, `Hfet2`

**What**: Fill the parity matrix of `Vdmos`, `Mesa`, `Hfet1`, `Hfet2` (design §6.2): per model: transfer and output curves, both polarities, AC, transient switching, temperature; VDMOS body diode and self-heating; each MESA level; ngspice's `tests/mesa` and `tests/hfet` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/mesfet/`, `crates/piperine-parity/tests/parity/spice/mesfet.rs`
**Depends on**: T78, T79, T81
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-mesfet; Run gates
**Commit**: `test(parity): spice Vdmos, Mesa, Hfet1, Hfet2 matrix`

#### T83: Book and close: phase 8

**What**: Write the Book sections of this phase: "MOSFETs: the classic levels": the power MOSFET and a power switch with its body diode; "JFETs, MESFETs and HFETs": MESA and HFET. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T82
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-mesfet; Run gates; Run spec
**Commit**: `docs(book): spice phase 8`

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

**Done (T84)**: Language: §14's table has the `convolve` row, §14 rule 5, §8.3.6, the §14 preamble and B.2's placing row name it with the others, and a new §14.14 holds the signature, the three descriptions of the kernel (a table), the low-pass as its example, static rules §14.14.1 to §14.14.4 (`E0458` for a capture that is not constant during an analysis, checked per instance; `reltol`/`abstol` constant during an analysis) and dynamic rules §14.14.5 to §14.14.11; §16.2's first table has its row in each kind of solve; §22.8.4's listing declares it; B.1 counts 60 (analog row 8, row 60 of B.1.2); the glossary has "convolution, kernel, second integral". `E0458` is free and is a row of `code_owners.tsv` and of `GAPS.md` §10 (10 of 193). ABI: `Term` gains `compaction_relative_tolerance` (@52) and `compaction_absolute_tolerance` (@56), 64 bytes; `CONVOLUTION` (4) is in §6 and §6.1's equation and table, and a new §6.1.1 states the contract (the history, the weights, `K(h)/h` as the partial, equilibrium, sweep, compaction); §7.1 gains aspects 25 to 28 and states its grouping by name; §7.3 gains two rows and conditions 4 (each kernel function writes one term's aspect only, reads only what decision 4 allows, declares no partial; the parameter cone at bind) and 5 (one writer of each kernel aspect per `CONVOLUTION` term, none for another operator); §10 V7 b and V8 name them and the bind check; §9.5 names the kernel values; `index.md` counts 28 aspects; Annexes A (the row of the merges by judgement, the term, the aspects, two rows of "where does X go?"), B, C, D (bind check, DC, a transient step, AC and noise) and E (the `TermSpecification` methods, `TermOperator::Convolution`, the reads and writes, the `#[term]` keys) follow. Symbol and `MAJOR`/`MINOR` unchanged. Design §15.4 records the names fixed. Decision (cheapest consistent): the Index row and the engine-table row of Part VII §22 are written with the declaration in `core.msl` by T87, since the `std` target holds them against what `std` declares. Red by design until T85: the layout and constant tests of `piperine-abi` and the Annex E key table of `piperine-abi-macros`. `spec_structure` (31) and `documentation` (28) pass. The construct count's test is `construct_counts_60_constructs`.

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

### Phase 10: Lossy and coupled lines

#### T89: Interface page: `SingleLossyTransmissionLine`, `CoupledTransmissionLines`, `LossyTransmissionLine`

**What**: Write `interface/lines.md` for `SingleLossyTransmissionLine`, `CoupledTransmissionLines`, `LossyTransmissionLine`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. For the LTRA model: which of its kernels (`h1'`, `h2`, `h3'`) each line case (RLC, RC, RG, LC) uses, and the closed forms of their second integrals in `ltramisc.c`.
**Where**: `.specs/features/spice-models/interface/lines.md`
**Depends on**: T88, T54
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Opus

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, lines`

#### T90: `SingleLossyTransmissionLine`

**What**: ngspice's Padé model of a single lossy line: the delay and the rational part, the coefficients computed in body `let`s by `txlsetup.c`'s algorithm, as `laplace_*` filters and a `delay`. Written from `txl/{txlsetup,txlload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line.msl`
**Depends on**: T89
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the poles and residues equal `txlsetup.c`'s for three lines
- [ ] a step response equals ngspice's under `TRAN_VOLTAGE`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice SingleLossyTransmissionLine`

#### T91: `CoupledTransmissionLines`

**What**: The multiconductor model for `N` lines: modal decomposition and the per-mode approximation of `cplsetup.c`, with const-generic `N` and matrix params. Written from `cpl/{cplsetup,cplload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line.msl`
**Depends on**: T90
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `N = 1` equals `SingleLossyTransmissionLine`
- [ ] a coupled pair's near- and far-end crosstalk equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice CoupledTransmissionLines`

#### T92: `LossyTransmissionLine`

**What**: The four line cases of the LTRA model. Each port equation is a direct term, a `delay` term for the wavefront and `convolve` terms whose second integrals are the closed forms of `ltramisc.c`; the AC responses are `ltraacld.c`'s; the step-control options map to `bound_step` and the compaction tolerances. Written from `ltra/{ltraset,ltratemp,ltraload,ltraacld,ltramisc,ltratrun,ltraacct}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/line.msl`
**Depends on**: T89
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each kernel's second integral equals `ltramisc.c`'s on a grid of lags
- [ ] a lossless LTRA line equals `LosslessTransmissionLine`
- [ ] the RC, RG, LC and RLC cases each run a step response
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/line/`
**Gate**: Build; Run parity-line; Run stdlib
**Commit**: `feat(std): spice LossyTransmissionLine`

#### T93: Parity matrix: the lossy and coupled lines

**What**: Fill the parity matrix of the lossy and coupled lines (design §6.2): matched, open and shorted ends; three lengths; a step and a sine; each LTRA case; AC of each; a coupled pair's crosstalk; ngspice's `tests/transmission` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/line/`, `crates/piperine-parity/tests/parity/spice/line.rs`
**Depends on**: T91, T92
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-line; Run gates
**Commit**: `test(parity): spice the lossy and coupled lines matrix`

#### T94: Book and close: phase 10

**What**: Write the Book sections of this phase: "Transmission lines": lossy and coupled lines, which model for which problem; a mismatched line's ringing, crosstalk on a coupled pair. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T93
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-line; Run gates; Run spec
**Commit**: `docs(book): spice phase 10`

---

### Phase 11: BSIM1 and BSIM2

The rehearsal for BSIM3: the first models whose parameters carry length and width sensitivities.

> **Blocked by the scale spike (T17, 2026-12-10).** A synthetic model of 900 params and 3,000 `let`s does not compile (`rustc` above 17 GB) and its elaboration, plan and print grow quadratically or worse (`spike.md`; `GAPS.md` V17 to V20). Phases 11 to 16 start when `compact-model-scale`, which owns those rows, is merged; it is planned before phase 10. Its first task measures again with `PIPERINE_SCALE_SPIKE_CHAINS=30` and raises `ScaleFixture::KEPT` of `tests/source_execution/scale.rs` to the spike's size.

#### T95: Interface page: `Bsim1`, `Bsim2`

**What**: Write `interface/bsim12.md` for `Bsim1`, `Bsim2`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. 
**Where**: `.specs/features/spice-models/interface/bsim12.md`
**Depends on**: T76, T17
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Sonnet

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bsim12`

#### T96: `Bsim1`

**What**: The size-dependent parameters as body `let`s; `b1eval.c`'s current; `b1moscap.c`'s charges for each `xpart`; junctions; noise. Written from `bsim1/{b1set,b1temp,b1eval,b1ld,b1moscap,b1noi}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim1.msl`
**Depends on**: T95
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal ngspice's on the geometry grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim1`

#### T97: `Bsim2`

**What**: The same structure with BSIM2's equations and 135 params. Written from `bsim2/{b2set,b2temp,b2eval,b2ld,b2moscap,b2noi}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim2.msl`
**Depends on**: T96
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal ngspice's on the geometry grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim2`

#### T98: Parity matrix: `Bsim1`, `Bsim2`

**What**: Fill the parity matrix of `Bsim1`, `Bsim2` (design §6.2): the MOS rows of design §6.2 and a geometry grid (short, long, narrow, wide, four corners); ngspice's `tests/bsim1` and `tests/bsim2` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T97
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice Bsim1, Bsim2 matrix`

#### T99: Book and close: phase 11

**What**: Write the Book sections of this phase: "MOSFETs: BSIM": what a BSIM model is, size-dependent parameters, BSIM1 and BSIM2. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T98
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-bsim; Run gates; Run spec
**Commit**: `docs(book): spice phase 11`

---

### Phase 12: BSIM3

#### T100: Interface page: `Bsim3` and what `Bsim3V32`, `Bsim3V1`, `Bsim3V0` change

**What**: Write `interface/bsim3.md` for `Bsim3` and what `Bsim3V32`, `Bsim3V1`, `Bsim3V0` change: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. All 423 model params with units from the BSIM3v3.3 manual, grouped; the selectors and their accepted values; which checks of `b3check.c` are fatal.
**Where**: `.specs/features/spice-models/interface/bsim3.md`
**Depends on**: T99
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Opus

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bsim3`

#### T101: `Bsim3`: setup and temperature

**What**: The params; the size- and temperature-dependent parameters (`pParam`) as body `let`s; the `where`s of the fatal checks. Written from `bsim3/{b3set,b3temp,b3check}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3.msl`
**Depends on**: T100
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] every `pParam` field equals ngspice's for the four corners of the geometry grid at three temperatures
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3: setup and temperature`

#### T102: `Bsim3`: drain current

**What**: Threshold, mobility for each `mobmod`, saturation, output resistance, substrate current, the junction diodes, source/drain resistance, following `b3ld.c` statement by statement. Written from `bsim3/b3ld.c` (DC part); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3.msl`
**Depends on**: T101
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ids`, `isub`, `vth`, `vdsat` equal ngspice's on the grid for each `mobmod`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3: drain current`

#### T103: `Bsim3`: charge, NQS, noise, reported quantities

**What**: Charges for `capmod` 0 to 3 and each `xpart`; the NQS charge node; thermal and flicker noise for each `noimod`; the reported quantities; safe-operating-area records. Written from `bsim3/{b3ld,b3noi,b3ask,b3soachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3.msl`
**Depends on**: T102
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] the capacitances equal ngspice's at five biases per `capmod`
- [ ] noise equals ngspice's per `noimod`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3: charge, NQS, noise, reported quantities`

#### T104: Parity matrix: `Bsim3`

**What**: Fill the parity matrix of `Bsim3` (design §6.2): the MOS rows; the geometry grid; each selector at each value; NQS in AC and transient; a binned card; three temperatures; ngspice's `tests/bsim3` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Cards are generated from one table (T16). A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T103
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice Bsim3 matrix`

#### T105: `Bsim3V32`

**What**: Version 3.2 to 3.2.4, written as `Bsim3` with the differences `models/bsim.md` lists and a line-by-line comparison of the two load functions. Written from `bsim3v32/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim3_v32.msl`
**Depends on**: T104
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] current and charges equal ngspice's `bsim3v32` on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3V32`

#### T106: `Bsim3V1` and `Bsim3V0`

**What**: Versions 3.1 and 3.0. Written from `bsim3v1/*`, `bsim3v0/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/{bsim3_v1,bsim3_v0}.msl`
**Depends on**: T105
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] each equals its ngspice model on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim3V1 and Bsim3V0`

#### T107: Parity matrix: the earlier BSIM3 versions

**What**: Fill the parity matrix of the earlier BSIM3 versions (design §6.2): the DC, AC and noise rows on the grid, per version, with a card of that version. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T106
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice the earlier BSIM3 versions matrix`

#### T108: Book and close: phase 12

**What**: Write the Book sections of this phase: "MOSFETs: BSIM": BSIM3, working with a foundry card (an alias per card, binning, corners, mismatch), the parameter groups, the selectors, the earlier versions; a ring oscillator from a card, `gm/id` curves. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T107
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-bsim; Run gates; Run spec
**Commit**: `docs(book): spice phase 12`

---

### Phase 13: VBIC and HICUM

#### T109: Interface page: `Vbic`, `VbicSelfHeating`

**What**: Write `interface/vbic.md` for `Vbic`, `VbicSelfHeating`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. 
**Where**: `.specs/features/spice-models/interface/vbic.md`
**Depends on**: T66
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Opus

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, vbic`

#### T110: `Vbic`: currents and temperature

**What**: VBIC's transport, base, parasitic transistor, avalanche and quasi-saturation currents; the temperature update. Written from `vbic/{vbicsetup,vbictemp,vbicload}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/vbic.msl`
**Depends on**: T109
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each branch current equals ngspice's on the bias grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Vbic: currents and temperature`

#### T111: `Vbic`: charge, excess phase, noise, self-heating

**What**: Charges, the excess-phase nodes, the thirteen noise sources, the reported quantities, `VbicSelfHeating` with the `dt` port. Written from `vbic/{vbicload,vbicnoise,vbicask,vbicsoachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/vbic.msl`
**Depends on**: T110
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ft` and noise equal ngspice's
- [ ] with `dt` held the self-heating module equals the plain one
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Vbic: charge, excess phase, noise, self-heating`

#### T112: Parity matrix: `Vbic`

**What**: Fill the parity matrix of `Vbic` (design §6.2): the bipolar rows; avalanche; self-heating in DC and transient; ngspice's `tests/vbic` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bipolar/`, `crates/piperine-parity/tests/parity/spice/bipolar.rs`
**Depends on**: T111
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bipolar; Run gates
**Commit**: `test(parity): spice Vbic matrix`

#### T113: Interface page: `Hicum2`, `Hicum2SelfHeating`

**What**: Write `interface/hicum.md` for `Hicum2`, `Hicum2SelfHeating`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. 
**Where**: `.specs/features/spice-models/interface/hicum.md`
**Depends on**: T66
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Opus

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, hicum`

#### T114: `Hicum2`: currents and temperature

**What**: HICUM level 2's transfer current with its implicit charge equation as an internal node, the base, avalanche and tunnelling currents, the temperature update. Written from `hicum2/{hicum2setup,hicumL2,hicumL2temp}.*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/hicum2.msl`
**Depends on**: T113
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each branch current equals ngspice's on the bias grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Hicum2: currents and temperature`

#### T115: `Hicum2`: charge, NQS, noise, self-heating

**What**: Charges, the vertical NQS nodes, the fourteen noise sources with correlation where the model has it, `Hicum2SelfHeating`. Written from `hicum2/{hicumL2,hicum2noise,hicum2ask}.*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bipolar/hicum2.msl`
**Depends on**: T114
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ft` and noise equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bipolar/`
**Gate**: Build; Run parity-bipolar; Run stdlib
**Commit**: `feat(std): spice Hicum2: charge, NQS, noise, self-heating`

#### T116: Parity matrix: `Hicum2`

**What**: Fill the parity matrix of `Hicum2` (design §6.2): the bipolar rows; high-current fall-off; self-heating; ngspice's `tests/hicum2` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bipolar/`, `crates/piperine-parity/tests/parity/spice/bipolar.rs`
**Depends on**: T115
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bipolar; Run gates
**Commit**: `test(parity): spice Hicum2 matrix`

#### T117: Book and close: phase 13

**What**: Write the Book sections of this phase: "Bipolar transistors": VBIC and what it adds, HICUM, self-heating. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T112, T116
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-bipolar; Run gates; Run spec
**Commit**: `docs(book): spice phase 13`

---

### Phase 14: BSIM4

#### T118: Interface page: `Bsim4` and what `Bsim4V7`, `Bsim4V6`, `Bsim4V5` change

**What**: Write `interface/bsim4.md` for `Bsim4` and what `Bsim4V7`, `Bsim4V6`, `Bsim4V5` change: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. All 891 model params with units from the BSIM4.8 manual, grouped; the selectors and their accepted values; the fatal checks of `b4check.c`; the instance params that override the card.
**Where**: `.specs/features/spice-models/interface/bsim4.md`
**Depends on**: T108
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Opus

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, bsim4`

#### T119: `Bsim4`: setup and temperature

**What**: The params; `pParam` as body `let`s; the layout-dependent parasitics of `b4geo.c`; stress and well-proximity terms; the `where`s. Written from `bsim4/{b4set,b4temp,b4check,b4geo}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T118
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] every `pParam` field equals ngspice's for the grid corners at three temperatures
- [ ] the source/drain geometry of each `geomod` equals `b4geo.c`'s
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: setup and temperature`

#### T120: `Bsim4`: drain current

**What**: Threshold, mobility for each `mobmod`, saturation, output resistance, `rdsmod`, impact ionization, the junctions with each `diomod`. Written from `bsim4/b4ld.c` (DC part); the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T119
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] `ids`, `isub`, `vth`, `vdsat` equal ngspice's on the grid for each selector value
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: drain current`

#### T121: `Bsim4`: gate current, GIDL, the gate and body networks

**What**: Gate tunnelling for each `igcmod`/`igbmod`, GIDL and GISL, the gate resistance network for each `rgatemod` and the body network for each `rbodymod`: structural params that add nodes. Written from `bsim4/b4ld.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T120
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each gate-current component equals ngspice's
- [ ] the node count follows `rgatemod` and `rbodymod` as in ngspice
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: gate current, GIDL, the gate and body networks`

#### T122: `Bsim4`: charge, NQS, noise, reported quantities

**What**: Charges for each `capmod`; transient and AC NQS; thermal noise for each `tnoimod` with the correlated induced gate noise as one source on two paths; flicker for each `fnoimod`; gate-current shot noise; the reported quantities. Written from `bsim4/{b4ld,b4noi,b4ask,b4soachk}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4.msl`
**Depends on**: T121
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] capacitances equal ngspice's at five biases per `capmod`
- [ ] the noise of each source and the correlated term equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4: charge, NQS, noise, reported quantities`

#### T123: Parity matrix: `Bsim4`

**What**: Fill the parity matrix of `Bsim4` (design §6.2): the MOS rows; the geometry grid; each selector at each value; gate current; NQS; stress parameters; a binned card; three temperatures; ngspice's `tests/bsim4` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. Cards are generated from one table (T16). A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T122
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice Bsim4 matrix`

#### T124: `Bsim4V7`

**What**: Version 4.7, as `Bsim4` with its differences. Written from `bsim4v7/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/bsim4_v7.msl`
**Depends on**: T123
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] equals ngspice's `bsim4v7` on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4V7`

#### T125: `Bsim4V6` and `Bsim4V5`

**What**: Versions 4.6 and 4.5. Written from `bsim4v6/*`, `bsim4v5/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/bsim/{bsim4_v6,bsim4_v5}.msl`
**Depends on**: T124
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Sonnet

**Done when**:
- [ ] each equals its ngspice model on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/bsim/`
**Gate**: Build; Run parity-bsim; Run stdlib
**Commit**: `feat(std): spice Bsim4V6 and Bsim4V5`

#### T126: Parity matrix: the earlier BSIM4 versions

**What**: Fill the parity matrix of the earlier BSIM4 versions (design §6.2): the DC, AC and noise rows on the grid, per version, with a card of that version. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/bsim/`, `crates/piperine-parity/tests/parity/spice/bsim.rs`
**Depends on**: T125
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-bsim; Run gates
**Commit**: `test(parity): spice the earlier BSIM4 versions matrix`

#### T127: Book and close: phase 14

**What**: Write the Book sections of this phase: "MOSFETs: BSIM": BSIM4, its parameter groups and selectors, layout effects, the noise models, the earlier versions; `ft` against bias, a binned card. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T126
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-bsim; Run gates; Run spec
**Commit**: `docs(book): spice phase 14`

---

### Phase 15: Silicon-on-insulator

#### T128: Interface page: `Soi3`, `Bsim3SoiFd`, `Bsim3SoiDd`, `Bsim3SoiPd`, `Bsim4Soi`

**What**: Write `interface/soi.md` for `Soi3`, `Bsim3SoiFd`, `Bsim3SoiDd`, `Bsim3SoiPd`, `Bsim4Soi`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. **The terminal variants:** list each terminal list ngspice accepts per model (body contact, body, thermal node) and the module name for each; the planner decides and the report to the user lists them.
**Where**: `.specs/features/spice-models/interface/soi.md`
**Depends on**: T127
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Opus

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, soi`

#### T129: `Soi3`

**What**: STAG: front and back gate, the body, the thermal network of up to five stages. Written from `soi3/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/soi3.msl`
**Depends on**: T128
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Soi3`

#### T130: `Bsim3SoiPd`

**What**: Partially depleted BSIM3SOI with body, gate current and self-heating; its terminal variants. Written from `bsim3soi_pd/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/bsim3_soi_pd.msl`
**Depends on**: T129
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] current, body current and charges equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim3SoiPd`

#### T131: `Bsim3SoiFd` and `Bsim3SoiDd`

**What**: The fully and dynamically depleted models. Written from `bsim3soi_fd/*`, `bsim3soi_dd/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/{bsim3_soi_fd,bsim3_soi_dd}.msl`
**Depends on**: T130
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] each equals its ngspice model on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim3SoiFd and Bsim3SoiDd`

#### T132: Parity matrix: `Soi3` and the BSIM3SOI models

**What**: Fill the parity matrix of `Soi3` and the BSIM3SOI models (design §6.2): the MOS rows; floating body and body contact; the kink; self-heating; ngspice's `tests/bsim3soipd`, `bsim3soifd`, `bsim3soidd` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/soi/`, `crates/piperine-parity/tests/parity/spice/soi.rs`
**Depends on**: T131
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-soi; Run gates
**Commit**: `test(parity): spice Soi3 and the BSIM3SOI models matrix`

#### T133: `Bsim4Soi`: setup, temperature, currents

**What**: BSIMSOI 4 for each `soimod`: currents, body currents, gate current. Written from `bsimsoi/{b4soiset,b4soitemp,b4soild}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/bsim4_soi.msl`
**Depends on**: T132
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] currents equal ngspice's on the grid per `soimod`
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim4Soi: setup, temperature, currents`

#### T134: `Bsim4Soi`: charge, networks, noise, self-heating

**What**: Charges, the gate and body networks, noise, the thermal node, the terminal variants. Written from `bsimsoi/{b4soild,b4soinoi,b4soiask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/soi/bsim4_soi.msl`
**Depends on**: T133
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] capacitances and noise equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/soi/`
**Gate**: Build; Run parity-soi; Run stdlib
**Commit**: `feat(std): spice Bsim4Soi: charge, networks, noise, self-heating`

#### T135: Parity matrix: `Bsim4Soi`

**What**: Fill the parity matrix of `Bsim4Soi` (design §6.2): the MOS rows; each `soimod`; body contact; self-heating; ngspice's `tests/bsimsoi` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/soi/`, `crates/piperine-parity/tests/parity/spice/soi.rs`
**Depends on**: T134
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-soi; Run gates
**Commit**: `test(parity): spice Bsim4Soi matrix`

#### T136: Book and close: phase 15

**What**: Write the Book sections of this phase: "SOI and HiSIM": body effects in SOI, the body contact, self-heating, the BSIMSOI family, STAG; a floating-body kink. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T135
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-soi; Run gates; Run spec
**Commit**: `docs(book): spice phase 15`

---

### Phase 16: HiSIM

#### T137: Interface page: `Hisim2`, `HisimHv1`, `HisimHv2`

**What**: Write `interface/hisim.md` for `Hisim2`, `HisimHv1`, `HisimHv2`: per module the ports and one row per param (MSL name, ngspice name, type, default, unit, meaning, given-ness rule, `where`), from `models/*.md`, the ngspice-47 setup, check and parameter files and the model's reference manual; the usage rules; the list of ngspice parameters with no param and the row of design §3.9 each falls under. Apply design §3 as written. The planner of the phase decides what the rules leave open and records it in the page; the user does not review the page. The `co…` selectors; the substrate and thermal terminals of the high-voltage models and their module names.
**Where**: `.specs/features/spice-models/interface/hisim.md`
**Depends on**: T127
**Requirement**: SPM-06, SPM-11, SPM-12, SPM-42
**Executor**: Opus

**Done when**:
- [ ] every settable ngspice parameter of these devices is a row or a named exclusion
- [ ] every `unresolved` and `given-ness read` row of the map has a decided declaration
- [ ] every row has a unit, or `—` for a pure number
- [ ] a point design §3 does not decide is decided here by the phase's planner, written under "Decisions taken" with its reason, and listed in the phase's report to the user (the user is informed, not asked)

**Tests**: none (document)
**Gate**: Build
**Commit**: `docs(specs): spice-models interface page, hisim`

#### T138: `Hisim2`: setup, temperature, currents

**What**: The surface-potential solution as ngspice computes it, the drain, substrate and gate currents, the junctions. Written from `hisim2/{hsm2set,hsm2temp,hsm2eval,hsm2ld}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim2.msl`
**Depends on**: T137
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] surface potentials and currents equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice Hisim2: setup, temperature, currents`

#### T139: `Hisim2`: charge, NQS, noise

**What**: Charges, NQS, the noise sources including induced gate noise. Written from `hisim2/{hsm2eval,hsm2noi,hsm2ask}.c`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim2.msl`
**Depends on**: T138
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] capacitances and noise equal ngspice's
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice Hisim2: charge, NQS, noise`

#### T140: Parity matrix: `Hisim2`

**What**: Fill the parity matrix of `Hisim2` (design §6.2): the MOS rows; the geometry grid; the selectors; ngspice's `tests/hisim` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/hisim/`, `crates/piperine-parity/tests/parity/spice/hisim.rs`
**Depends on**: T139
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-hisim; Run gates
**Commit**: `test(parity): spice Hisim2 matrix`

#### T141: `HisimHv1`

**What**: The high-voltage model: the drift region, self-heating, the substrate terminal; its terminal variants. Written from `hisimhv1/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim_hv1.msl`
**Depends on**: T140
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] currents, charges and temperature rise equal ngspice's on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice HisimHv1`

#### T142: `HisimHv2`

**What**: Version 2, as `HisimHv1` with its differences. Written from `hisimhv2/*`; the file's header names those files and carries the notice reference.
**Where**: `crates/piperine-language/std/spice/hisim/hisim_hv2.msl`
**Depends on**: T141
**Requirement**: SPM-08 to SPM-12, SPM-15 to SPM-26
**Executor**: Opus

**Done when**:
- [ ] equals ngspice's `hisimhv2` on the grid
- [ ] every param has its `///` (meaning, unit, ngspice name where it differs)
- [ ] the module elaborates and solves an operating point on `interp` and `rust`
- [ ] one smoke twin per polarity or variant passes

**Tests**: smoke twins in `crates/piperine-parity/tests/spice/hisim/`
**Gate**: Build; Run parity-hisim; Run stdlib
**Commit**: `feat(std): spice HisimHv2`

#### T143: Parity matrix: `HisimHv1`, `HisimHv2`

**What**: Fill the parity matrix of `HisimHv1`, `HisimHv2` (design §6.2): the MOS rows at high voltage; the drift region; self-heating; ngspice's `tests/hisimhv1` and `tests/hisimhv2` decks. Each cell a `.cir`/`.msl` twin and a row of `matrix.toml`, compared under an existing `ToleranceContract`, on both backends. A cell that fails is a defect to fix in the model, or a deviation written to the ledger with the ngspice source lines and reported to the user in the phase report (informed, not asked); no contract is edited.
**Where**: `crates/piperine-parity/tests/spice/hisim/`, `crates/piperine-parity/tests/parity/spice/hisim.rs`
**Depends on**: T142
**Requirement**: SPM-27 to SPM-36
**Executor**: Sonnet

**Done when**:
- [ ] every cell of the matrix has a twin or a recorded reason
- [ ] the parameter-coverage gate lists no param of these modules
- [ ] three temperatures and one `tnom` other than 27 °C are covered
- [ ] both backends pass
- [ ] `contract.rs` is unchanged

**Tests**: the family's parity target
**Gate**: Build; Run parity-hisim; Run gates
**Commit**: `test(parity): spice HisimHv1, HisimHv2 matrix`

#### T144: Book and close: phase 16

**What**: Write the Book sections of this phase: "SOI and HiSIM": HiSIM2 and HiSIM_HV; a high-voltage switch. Each device section has the seven parts of design §7 (what it is, choosing it, placing it, a model card as an `alias`, the parameters explained by group, use cases, reading it back and limits); every listing is a run listing; the reference tables are generated from the `///` texts. Regenerate Appendix I. Update `GAPS.md` and `ROADMAP.md` for the phase. Merge the phase.
**Where**: `docs/book/content.html`, `tests/book/`, `docs/spec/appendix_i_spice.md`, `GAPS.md`, `ROADMAP.md`
**Depends on**: T143
**Requirement**: SPM-37 to SPM-41, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] every listing of the new sections is run by the `book` target and every stated value asserted
- [ ] the generated tables equal the library's `///` texts (the test fails on a difference)
- [ ] no phrase the Book's guards refuse; nothing says "as in ngspice" without saying what that is
- [ ] Appendix I is fresh
- [ ] the gates of design §6.4 are at zero for this phase's models
- [ ] the phase is merged to `main`

**Tests**: `tests/book/spice_*.rs`
**Gate**: Build; Run book; Run parity-hisim; Run gates; Run spec
**Commit**: `docs(book): spice phase 16`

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

**What**: `GAPS.md` (what is not provided, what is refused, each deviation of the ledger), `ROADMAP.md`, `CLAUDE.md`, `README.md` (a short showcase of a circuit from `std::spice`), `.specs/STATE.md`. The remaining `tests/e2e/twins/devices.msl` models are replaced by the library and the file is removed.
**Where**: the files named
**Depends on**: T145
**Requirement**: SPM-04, SPM-43
**Executor**: Sonnet

**Done when**:
- [ ] no test declares a device the library has
- [ ] every gate of design §6.4 is at zero
- [ ] each deviation of the ledger names its ngspice cause and the phase report that informed the user

**Tests**: the gates
**Gate**: Build; Run gates
**Commit**: `docs: spice-models records`

#### T147: Final verification

**What**: The full suite once (`cargo test --workspace`) with ngspice-47 installed. The Verifier (Opus, not an author of the tasks it judges) judges each check's test against its criterion; a second round of fixes is by an agent that is not the Verifier.
**Where**: `.specs/features/spice-models/verification.md`
**Depends on**: T146
**Requirement**: SPM-01 to SPM-58
**Executor**: Opus

**Done when**:
- [ ] the suite is green with no tolerance and no expected value edited
- [ ] verification.md has one row per requirement with its test and the verdict

**Tests**: the whole suite
**Gate**: Build; `cargo test --workspace`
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

**C20** - Every quantity ngspice reports for an instance is an operating-point variable of the same name. (SPM-17, AC 12)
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

**C44** - A model that needs a missing capability is refused with a diagnostic naming it, and `GAPS.md` lists it with an owner. (SPM-26, AC 8)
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

**C54** - Each twin passes on `interp` and on `rust`. (SPM-35, AC 10)
Proof: `cargo test -p piperine-parity --test parity spice`

**C55** - Without ngspice, or with another version, the parity targets say so and do not report a pass. (SPM-36, AC 11)
Proof: `cargo test -p piperine-parity --test parity spice::scaffold`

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
