# Spec Closure Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/spec-closure/design.md`
**Spec**: `.specs/features/spec-closure/spec.md`
**Status**: Approved by the user on 2026-12-11 ("Ok, estou de acordo e aprovo. Assim que terminar, pode pausar o spice models, começar essa e tocar ela", after the review doc "spec-closure — o que muda na linguagem" and this task breakdown; the answers to the 27 questions and the amendments of 2026-12-11 are applied). **Amendment A4** (decided 2026-12-11 by the orchestrator under the user's delegation, for the user to review; spec.md, "Amendment A4") added T463 to T485 and removed T162; its decision A4.7 (a value has no memory; a carrier has; decided 2026-12-11 by the orchestrator under the user's delegation, spec.md HIST-01 and HIST-02) added T486 to T501. Implementation in progress on `feature/spec-closure`.
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run abi-contract**: `cargo test -p piperine-abi --test contract`
**Run abi-thunks**: `cargo test -p piperine-abi --test thunks`
**Run analog-boundary**: `cargo test -p piperine-analog-solver --test boundary`
**Run api-analyses**: `cargo test -p piperine-api --test analyses`
**Run api-host**: `cargo test -p piperine-api --test host`
**Run api-params**: `cargo test -p piperine-api --test params`
**Run api-records**: `cargo test -p piperine-api --test records`
**Run api-session**: `cargo test -p piperine-api --test session`
**Run book**: `cargo test -p piperine --test book`
**Run cli-commands**: `cargo test -p piperine-cli --test commands`
**Run guards-documentation**: `cargo test -p piperine-repository-guards --test documentation`
**Run guards-suite**: `cargo test -p piperine-repository-guards --test suite`
**Run ir-model**: `cargo test -p piperine-ir --test model`
**Run lang-elab-analog**: `cargo test -p piperine-language --test elab_analog`
**Run lang-elab-digital**: `cargo test -p piperine-language --test elab_digital`
**Run lang-elab-structure**: `cargo test -p piperine-language --test elab_structure`
**Run lang-elab-values**: `cargo test -p piperine-language --test elab_values`
**Run lang-msl**: `cargo test -p piperine-language --test msl`
**Run lang-pom**: `cargo test -p piperine-language --test pom`
**Run lang-refusals**: `cargo test -p piperine-language --test refusals`
**Run lang-spec**: `cargo test -p piperine-language --test spec_structure`
**Run lang-std**: `cargo test -p piperine-language --test std`
**Run lang-types-analog**: `cargo test -p piperine-language --test types_analog`
**Run lang-types-carriers**: `cargo test -p piperine-language --test types_carriers`
**Run lang-types-generics**: `cargo test -p piperine-language --test types_generics`
**Run lang-types-modules**: `cargo test -p piperine-language --test types_modules`
**Run lang-types-patterns**: `cargo test -p piperine-language --test types_patterns`
**Run lang-types-values**: `cargo test -p piperine-language --test types_values`
**Run parity-behavior**: `cargo test -p piperine-parity --test source_behavior`
**Run parity-control**: `cargo test -p piperine-parity --test buck_control`
**Run parity-twins**: `cargo test -p piperine-parity --test parity`
**Run parity-values**: `cargo test -p piperine-parity --test source_values`
**Run plan-circuit**: `cargo test -p piperine-plan --test circuit`
**Run plan-shape**: `cargo test -p piperine-plan --test shape`
**Run project**: `cargo test -p piperine-project --test project`
**Run solver-protocol**: `cargo test -p piperine-solver --test protocol`
**Run solver-transient**: `cargo test -p piperine-solver --test transient`
**Run transpile-analog**: `cargo test -p piperine-transpile --test analog`
**Run transpile-digital**: `cargo test -p piperine-transpile --test digital`
**Run transpile-print**: `cargo test -p piperine-transpile --test print`

**666 tasks in fifteen phase numbers** (the coordinator added sub-phase 6i, T730 to T738, 2026-12-22, for the `spice-models` needs SC22, SC24, SC25, SC26, SC27, SC28 and SC29; 462 as approved; amendment A4 added 39, T463 to T501, and removed T162; the phase 2 verification of 2026-12-13 added 6, T502 to T507, for finds outside phase 2; the phase 4a verification added T508, 2026-12-13; the phase 4b verification added T509, 2026-12-13; the verification of T156 and T157 added T524, 2026-12-15; the verification of phase 4e round 3 added T525 to T527 at its merge point, 2026-12-15; merge point 4f added T528 to T538, 2026-12-16 (T538 belongs to phase 12); merge point 4g added T539 to T576, 2026-12-18 and 2026-12-19 (T539 to T558 and T561 to T576 in phase 4h, T559 in 6h, T560 in 12; T561 and T562, two silent values, first in 4h); the verification of the 4h checker lane added T582, 2026-12-19, and its third round T583 and T584 (filed as T577 to T579 and renumbered at merge point 4h, whose T577 to T581 are the 4h elaboration lane's); merge point 4h added T585 to T592, 2026-12-19, and by its relocation rule (a pre-existing find goes to the earliest later phase that owns its area) moved T582 to T584 out of 4h (T583, T589, T590 and T592 in 5b; T582 and T588 in 6b; T584 in 6c; T585 to T587 and T591 in 6f); the verification of the elaboration lane of 4h added T577 to T580 and its round 3 T581, 2026-12-19, which the same rule moved (T579 and T581 to 5b, T577 to 6b, T578 to 6c, T580 to 6g), and its round 5 six tasks for finds outside 4h, filed as T582 to T587 and renumbered T593 to T598 at merge point 4h (T593 in 6g, T594 to T597 in 6c, T598 in 9d), and its round 6 T599 (6f) and T600 (9b), 2026-12-20, its third find folded into T592; the phase 5a verification added T601 (5b), 2026-12-20, and its round 2 T610 (5b) and T611 (6b), filed from T610 because T602 onward may be taken by the rows lane of 5b; the verification of phase 5b added T602 to T609, 2026-12-21 (T602 to T605 in 5c, T606 in 6g, T607 in 6c, T608 in 7c, T609 in 6a); the 5c verification added T643 (6a), 2026-12-21; the phase 5 integration added T651 to T655 (6a), 2026-12-22, from the 5a round 6 and T229 verifications (their trait-bound find folded into T601), and the merge-5 verification T656 (6a), 2026-12-22, three of its finds folded into T650 and T655, and the v6a-check verification T657 to T659 (T657 in 6f, T658 in 6b, T659 in 6g), 2026-12-22, for its finds L2, L3 and L4 outside 6a (its L1 closed by T650); the verification of 6a round 1 added T680 (6c), 2026-12-22, a pre-existing find moved to the earliest later phase that owns `std`, and its round 5 T660 (6g) and T661 (6b), 2026-12-22, two pre-existing finds moved the same way; T253 added T700 (6c), 2026-12-22, a pre-existing find of the checker; T248 left T690 and T691 (6b), 2026-12-22; the v6c verification added T715 (6h), T716 (6c) and T717 (9d), 2026-12-22; the T620 step of `sc-6c-rest` added T750 and T751 (6c), 2026-12-22, pre-existing finds of the evaluator and the `str` readers; the 6c verification added T752 (6c), 2026-12-23, a closure that read the generic arguments of its caller, and T753 (6c), the two forms it left refused by name; the needs of the SPICE models added T754 and T755 (6c), 2026-12-23, and their review T756, T758 and T759 (6c); the orchestrator's ruling of 2026-12-12 added phase 3b, T510–T523, and removed T482, whose work T518 does): the design's phases 0 to 11, then 12 (Fable simplification review), 13 (Fable correctness and bug review) and 14 (the full gate and the Verifier). The worktree is `~/Git/piperine-closure`, branch `feature/spec-closure`, planned at `780f8e8b8` on `main` `c4cb78069`.

**Executors (user rule).** Sonnet implements every task unless the task names another executor; **Opus verifies**. After **three failed verifications of the same work**, the next fixes of that work are made by **Opus**. A task marked **Executor: Opus** is implemented by Opus from the start (the evaluator's core, the tangent rewrite, lookup, the binder, the solver's new term kind, the hard parity twins); a task marked **Fable** is a review by Fable and is never fixed by its author. An author never verifies their own work.

**Lanes.** The Execution Plan groups each sub-phase's tasks into lanes by the files they own. The orchestrator may run one implementer per lane at once, each in its own worktree with its own `CARGO_TARGET_DIR` and `TMPDIR`; a lane starts a task when the tasks it depends on are committed on its branch or merged in from the lane that owns them, and the sub-phase closes at its merge point. Two lanes never edit the same file except the shared ledgers named at each merge point, which the merger reconciles row by row.

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** Before any cargo command, in the same command: `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-<lane> TMPDIR=/var/tmp/piperine-tmp-closure-<lane> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`. A heavy run (`cargo test --workspace`, a first open of a large design, `rustc` on a generated source of 1 MB or more) goes inside `systemd-run --user --scope --quiet -p MemoryMax=14G -p MemorySwapMax=0`. If `df /home` or `df /var/tmp` passes 90 %, stop and report.
- Never `git stash`, never `git reset --hard`, never `git checkout -- .`, never a forced push, never `cargo clean`; stop only a process the task started.
- **Gate policy (CLAUDE.md).** Per task: the `**Build**` line, `cargo test -p <crate>` for each crate it touched, and its `Gate`. A task that touches piperine-repository-guards or a shared ledger runs every target of piperine-repository-guards. The full gate runs once, in phase 14, in its three stages; a rerun is of the failed targets only. No other feature's proofs are run.
- **No tolerance moves.** `ToleranceContract` is not edited; a parity number that leaves it is a defect to fix (R-9).
- **The spec first.** Each phase's first tasks move its sections from `.specs/features/spec-closure/amendment/` into `docs/spec/` (and `docs/abi/`); `docs/spec/` is never ahead of the code by more than the phase in progress, except the text-only entries phase 0 lands as the design says. A code written before its source is a row of `code_owners.tsv` owned by `spec-closure` until the task that raises it removes the row.
- **COMPAT-01.** Each phase opens with its census and closes with its check; a program of `main` that changes outcome and is in no row of spec.md's "Changes to programs accepted today" stops the phase until the user rules on it.
- **Refusal rows** are deleted in the commit that empties them (REF-10 AC 3); `refusal_ledger.tsv` says which task owns each row.
- **Book listings** that use a form a phase removes are edited in that phase (R-14); the prose decisions, the artifacts and the user's Book review are phase 11.
- **Rework.** A task marked **Rework** writes code a later phase replaces (design, "Rework"); its tests are final and the replacing task keeps them green.
- **Amendment A4 wording.** Where a task written before 2026-12-11 says "value input", read "operand": the value-typed parameter of a module with a result. A module with no result lists carriers only once T522 lands (`E0324`, phase 3b, moved from T484 by the orchestrator's ruling of 2026-12-12); until then the devices of `main` that list a value type keep working, and the tasks marked **Rework** for amendment A4 say which fixture is re-pinned and by which task.
- **Amendment A4, a value has no memory (A4.7).** Until sub-phase 7d, `ddt`, `delay`, `convolve`, `last_accepted`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` take a value, as on `main`, and a task of phases 1 to 7c that says "the input of a `ddt`" or writes one of them over an expression is done in that form. T490 to T495 rewrite every such site over a signal, and T497 and T498 change the declarations and drop the probes; they keep every earlier test green with its assertions unchanged. Phases 8 to 11 start after T501 and write the final form only.
- **Touches.** `TRANSPILER`, `SOLVER` and `ABI` in a task's **Touches** line mark work outside the front end; `last_accepted` is a new term kind of the analog solver (D-19, T99).
- **No new test target.** `crates/piperine-repository-guards/data/target_plan.tsv` caps the targets of each crate; every test is a module of an existing target, in the crate it exercises. New file paths in **Where** are proposals; a task places the file by its crate's module map and keeps the name the checks print.
- **Code rules** (CLAUDE.md): no free function, no macro, full words, a `///` on every item, no `#[allow]`, no `unwrap` on a user path; the POM mirrors the source.
- One atomic commit per task, the message given, header lowercase and at most 72 characters, checked by `check_commit.py`, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

---

## Test Coverage Matrix

> Generated from the codebase, `CLAUDE.md` ("Tests", "Build and test") and the spec. Guidelines found: `CLAUDE.md`, `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs`, `crates/piperine-repository-guards/data/target_plan.tsv`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Front end: syntax, POM, names (`msl/`, `pom/`) | unit | every form of the amended grammar parses and prints back; each code with its span | `crates/piperine-language/tests/{msl,pom}/*.rs` | Run lang-msl; Run lang-pom |
| Front end: checker, stages, lookup (`types/`) | unit | 1:1 to the spec's criteria; each T1 row written in place and through a `fn`; every code of the code map | `crates/piperine-language/tests/types_*/*.rs` | Run lang-types-* |
| Front end: evaluator and elaboration (`evaluation/`, `elaboration/`) | integration | each criterion from source; the model's probes as named tests; the refusal sub-families one run and one refusal each | `crates/piperine-language/tests/elab_*/*.rs` | Run lang-elab-* |
| `std` | integration | every declaration the amendment adds, by its signature | `crates/piperine-language/tests/std/*.rs` | Run lang-std |
| Refusal table, code owners, ledgers | integration (guards) | the table against the ledger; the end state pinned | `crates/piperine-language/tests/refusals.rs`, `tests/spec_structure/*.rs` | Run lang-refusals; Run lang-spec |
| IR, differentiator | unit | tangents against closed forms; `Ir::check` | `crates/piperine-ir/tests/model/*.rs` | Run ir-model |
| Plan | unit | fusion keeps names; shapes | `crates/piperine-plan/tests/{circuit,shape}/*.rs` | Run plan-circuit; Run plan-shape |
| Transpiler and runtime | integration | the generated Rust compiles and runs each form | `crates/piperine-transpile/tests/{analog,digital,print}/*.rs` | Run transpile-* |
| ABI | unit | layout against `docs/abi/`; validation per rule | `crates/piperine-abi/tests/{contract,thunks}/*.rs` | Run abi-contract; Run abi-thunks |
| Solvers | integration | each decided defect from a device or source; rejected steps and TR stages for `last_accepted` | `crates/piperine-{solver,analog-solver}/tests/**` | Run solver-*; Run analog-boundary |
| Host (api, cli, project) | integration | each host criterion through `Session` or the binary | `crates/piperine-{api,cli,project}/tests/**` | Run api-*; Run cli-commands; Run project |
| Numbers against ngspice and the run | parity | under `ToleranceContract`, no tolerance moved; bit-for-bit where the spec says so | `crates/piperine-parity/tests/{source_behavior,source_values,parity}/*.rs` | Run parity-* |
| Spec and ABI text | integration (guards) | codes, links, complete examples, text decisions, exceptions | `crates/piperine-language/tests/spec_structure/`, `crates/piperine-repository-guards/tests/documentation/` | Run lang-spec; Run guards-documentation |
| The Book | integration | every listing runs; decisions held by rows | `tests/book/**` | Run book |
| Amendment drafts, reviews, records under `.specs/` | review | judged by a reader who did not write them (phase 0 review, phases 12 and 13, the Verifier) | `.specs/features/spec-closure/**` | none: review |

## Gate Check Commands

| Gate | When | Command |
| --- | --- | --- |
| Build | every task | the `**Build**` line |
| Per task | every task | its `Gate` line, and `cargo test -p <crate>` for each crate it touched |
| Per sub-phase | at its merge point | every `Run` line its tasks name, on the merged branch |
| Merge point after phase 3 | only on the user's word (T117) | the three stages of the full gate for phases 0 to 3 |
| Feature | once, phase 14 | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace` once with ngspice on `PATH`; the buck stage of that README |

**Critical path**: T1 → T3 → T4 → T5 → T21 → T22 → T23 → T43 → T47 → T51 → T52 → T53 → T54 → T75 → T76 → T95 → T96 → T97 → T101 → T102 → T103 → T106 → T107 → T108 → T109 → T110 → T115 → T116 → T117 → T118 → T119 → T127 → T131 → T134 → T136 → T138 → T144 → T152 → T169 → T173 → T177 → T181 → T182 → T183 → T184 → T201 → T202 → T203 → T208 → T209 → T210 → T213 → T221 → T225 → T229 → T230 → T231 → T232 → T241 → T242 → T243 → T246 → T253 → T269 → T290 → T291 → T292 → T293 → T296 → T297 → T298 → T299 → T300 → T301 → T302 → T303 → T304 → T305 → T306 → T307 → T308 → T310 → T314 → T324 → T325 → T326 → T327 → T488 → T490 → T492 → T497 → T498 → T499 → T501 → T328 → T329 → T336 → T344 → T353 → T354 → T355 → T356 → T357 → T358 → T359 → T370 → T371 → T387 → T388 → T389 → T391 → T392 → T393 → T394 → T395 → T399 → T400 → T415 → T416 → T417 → T422 → T423 → T424 → T425 → T426 → T427 → T428 → T429 → T430 → T431 → T456 → T457 → T458 → T459 → T460 → T461 → T462 (130 tasks).

---


## Execution Plan

Phases run in order; a sub-phase (`4a`, `4b`, …) is the unit a worker batch takes, and a batch never splits one. Within a sub-phase a task starts when the tasks it depends on are committed. Each diagram lists the dependencies inside its phase number whose target is in that sub-phase, one `A -> B` per line (B depends on A); a dependency on an earlier phase number is in the task's `Depends on` only. **Lanes** group the tasks of a sub-phase by the files they own: lanes run at once in separate worktrees, a lane waits for the cross-lane tasks named in its row, and every sub-phase ends at its **merge point**, where the lanes merge into `feature/spec-closure` before the next sub-phase branches from it.

| Phase | Content | Tasks | Count |
| --- | --- | --- | --- |
| 0a | Ground | T1–T3 | 3 |
| 0b | The amendment, drafted | T4–T21 | 18 |
| 0c | Text-only entries, landed | T22–T42 | 21 |
| 0d | Guards over the texts | T43–T46 | 4 |
| 0e | Amendment A4, written out and reviewed | T463–T464, T486–T487 | 4 |
| 1a | Device needs: results, metadata, solver | T47–T57 | 11 |
| 1b | Device needs on today's lowering | T58–T75 | 18 |
| 2a | `ddx`: the tangent rule in `piperine-ir` | T76–T84 | 9 |
| 2b | `ddx`: the language side, float `%` | T85–T94 | 10 |
| 2c | `last_accepted` (SM-18) | T95–T107 | 13 |
| 3 | Lengths over const generics (SM-06), methods at elaboration (SM-17), the merge point | T108–T117 | 10 |
| 3b | `E0324` ahead of phase 7: a device lists carriers; the sources of `std::spice` take templates | T510–T523 | 14 |
| 4a | Phase 4 opens: census and text | T118–T126 | 9 |
| 4b | Grammar | T127–T130 | 4 |
| 4c | `std` declares the language; A4: constants, natures by capability | T131–T143, T465–T474, T508 | 24 |
| 4d | Names by declaration identity | T144–T151 | 8 |
| 4e | Method lookup and coherence | T152–T161, T524, T163–T168, T475, T502, T509 | 20 |
| 4f | The one binder and expected types | T525–T527, T169–T176, T503 | 12 |
| 4g | Operators, casts and Appendix H as calls | T177–T195, T528–T537 | 29 |
| 4h | Phase 4's forms on today's lowering | T196–T201, T504, T539–T558, T561–T576 | 43 |
| 5a | Phase 5 opens; the stage and the table | T202–T212 | 11 |
| 5b | One position, one code | T213–T223, T579, T581, T583, T589, T590, T592, T601, T610 | 19 |
| 5c | Structural params, the content stage, deletions | T224–T230, T602–T605 | 11 |
| 6a | Phase 6 opens; text and the evaluator's core | T231–T246, T609, T643, T644, T646, T648–T656 | 29 |
| 6b | Elaboration values and their IR form | T247–T252, T577, T582, T588, T611, T640, T641, T658, T661, T690, T691 | 16 |
| 6c | Const contexts through the evaluator | T253–T265, T505, T578, T584, T594–T597, T607, T620, T680, T700, T716, T750–T756, T758–T763, T779, T850, T893–T896 | 44 |
| 6d | Structure: unrolling, required and residual | T266–T268, T506, T507 | 5 |
| 6e | Reactions and definitions | T269–T278 | 10 |
| 6f | Elaboration values stand everywhere; A4: closure params | T279–T289, T476–T478, T585–T587, T591, T599, T657 | 20 |
| 6g | `analog` and the body | T290–T296, T580, T593, T606, T659, T660, T757, T772–T778, T782 | 21 |
| 6h | The `Value` and `Analog` families; one evaluator | T297–T306, T559, T715 | 12 |
| 6i | spice-models needs (SC22, SC24, SC25, SC26, SC27, SC28, SC29) | T730–T738 | 9 |
| 7a | Phase 7 opens; instances without hoisting; A4: multiplicity | T307–T313, T479–T480 | 9 |
| 7b | Anonymous names and the `const` choice | T314–T320 | 7 |
| 7c | Templates, aliases, generated arrays, reach; A4: closures in the behavioural sources, multiplicity, the word "operand" | T321–T327, T481, T483, T484, T608 | 11 |
| 7d | A4: a past belongs to a carrier | T488–T501 | 14 |
| 8a | Phase 8 opens; who drives (T2) | T328–T343 | 16 |
| 8b | `where` is the one check form (F2) | T344–T352 | 9 |
| 8c | Fixed point is a library (F3) | T353–T358 | 6 |
| 9a | Phase 9 opens; warnings | T359–T369 | 11 |
| 9b | The grammar is the boundary; `P` codes; messages | T370–T378, T600, T642, T645, T647 | 13 |
| 9c | Streams are global; what a record carries | T379–T386 | 8 |
| 9d | The refusal table's end state and the code guard | T387–T393, T598, T717 | 9 |
| 10a | Phase 10 opens; the instant and time | T394–T403 | 10 |
| 10b | Verdicts, host params, run keys, the ABI, the solvers | T404–T416 | 13 |
| 11a | Proof: re-runs, twins, galleries, Part V | T417–T440 | 24 |
| 11b | Records and the Book | T441–T456, T485 | 17 |
| 12 | Fable simplification review | T457–T458, T538, T560 | 4 |
| 13 | Fable correctness and bug review | T459–T460 | 2 |
| 14 | Final verification | T461–T462 | 2 |

**666 tasks.** By design phase: 0: 50, 1: 29, 2: 32, 3: 24 (3b: 14), 4: 149, 5: 41, 6: 156, 7: 41, 8: 31, 9: 41, 10: 23, 11: 41, 12: 4, 13: 2, 14: 2.

### Phase 0a: Ground

The baseline and the two ledgers every later phase reads: the refusal rows with their sub-family and owning phase, and the cross tolerances of D-3.

```
starts: T1
T1 -> T2
T1 -> T3
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: baseline.md | T1 | — |
| front-end tests and ledgers | T2 | T1 |
| records: d3-cross-tolerances.md | T3 | T1 |

**Merge point 0a**: after T3, every lane of 0a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 0b: The amendment, drafted

One draft file per Part of `docs/spec/` and one for the ABI under `.specs/features/spec-closure/amendment/`, then one review by a reader who wrote none of them. Nothing here touches `docs/`.

```
starts: T4
T3 -> T4
T4 -> T5
T4 -> T6
T4 -> T7
T4 -> T8
T3 -> T8
T4 -> T9
T4 -> T10
T4 -> T11
T4 -> T12
T4 -> T13
T4 -> T14
T4 -> T15
T4 -> T16
T4 -> T17
T4 -> T18
T4 -> T19
T4 -> T20
T4 -> T21
T5 -> T21
T6 -> T21
T7 -> T21
T8 -> T21
T9 -> T21
T10 -> T21
T11 -> T21
T12 -> T21
T13 -> T21
T14 -> T21
T15 -> T21
T16 -> T21
T17 -> T21
T18 -> T21
T19 -> T21
T20 -> T21
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: principles.md | T4 | — |
| records: part_i_values.md | T5 | T4 |
| records: part_ii_carriers.md | T6 | T4 |
| records: part_iii_structure.md | T7 | T4 |
| records: part_iv_behavior.md | T8 | T4 |
| records: part_v_execution.md | T9 | T4 |
| records: part_vi_io.md | T10 | T4 |
| records: part_vii_stdlib.md | T11 | T4 |
| records: part_viii_host.md | T12 | T4 |
| records: appendix_a_lexical.md | T13 | T4 |
| records: appendix_b_grammar.md | T14 | T4 |
| records: appendix_c_implementation.md | T15 | T4 |
| records: appendix_g_scope.md | T16 | T4 |
| records: appendix_h_library.md | T17 | T4 |
| records: galleries.md | T18 | T4 |
| records: index.md | T19 | T4 |
| records: abi.md | T20 | T4 |
| records: review.md | T21 | T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20 |

**Merge point 0b**: after T21, every lane of 0b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 0c: Text-only entries, landed

Each task moves one file's share of the reviewed amendment into `docs/spec/` or `docs/abi/`: the text-only decisions, whose code is the text itself. The sections of phases 1 to 3 stay in the drafts until the task that changes their code lands them (each such task says "held back from phase 0"); those of phases 4 to 11 are moved by their phase's first text task.

```
starts: T22, T40, T41, T42
T21 -> T22
T21 -> T23
T22 -> T23
T21 -> T24
T22 -> T24
T21 -> T25
T22 -> T25
T21 -> T26
T22 -> T26
T21 -> T27
T22 -> T27
T21 -> T28
T22 -> T28
T21 -> T29
T22 -> T29
T21 -> T30
T22 -> T30
T21 -> T31
T22 -> T31
T21 -> T32
T22 -> T32
T21 -> T33
T22 -> T33
T21 -> T34
T22 -> T34
T21 -> T35
T22 -> T35
T21 -> T36
T22 -> T36
T21 -> T37
T22 -> T37
T21 -> T38
T22 -> T38
T21 -> T39
T22 -> T39
T21 -> T40
T21 -> T41
T21 -> T42
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front-end tests and ledgers | T22 | — |
| spec text: index.md | T23 | T22 |
| spec text: part_i_values.md | T24 | T22 |
| spec text: part_ii_carriers.md | T25 | T22 |
| spec text: part_iii_structure.md | T26 | T22 |
| spec text: part_iv_behavior.md | T27 | T22 |
| spec text: part_v_execution.md | T28 | T22 |
| spec text: part_vi_io.md | T29 | T22 |
| spec text: part_vii_stdlib.md | T30 | T22 |
| spec text: part_viii_host.md | T31 | T22 |
| spec text: appendix_a_lexical.md | T32 | T22 |
| spec text: appendix_b_grammar.md | T33 | T22 |
| spec text: appendix_c_implementation.md | T34 | T22 |
| spec text: appendix_g_scope.md | T35 | T22 |
| spec text: appendix_h_library.md | T36 | T22 |
| spec text: appendix_d_gallery_analog.md | T37 | T22 |
| spec text: appendix_e_gallery_digital.md | T38 | T22 |
| spec text: appendix_f_gallery_mixed.md | T39 | T22 |
| abi text: part_i_packaging.md | T40 | — |
| abi text: part_ii_tables.md | T41 | — |
| abi text: annex_c_runtime_areas.md | T42 | — |

**Merge point 0c**: after T42, every lane of 0c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 0d: Guards over the texts

The ledgers that let a guard hold a text decision, a complete example and a compatibility row to a test.

```
starts: T43, T44, T45, T46
T23 -> T43
T24 -> T43
T25 -> T43
T26 -> T43
T27 -> T43
T28 -> T43
T29 -> T43
T30 -> T43
T31 -> T43
T32 -> T43
T33 -> T43
T34 -> T43
T35 -> T43
T36 -> T43
T37 -> T43
T38 -> T43
T39 -> T43
T23 -> T44
T24 -> T44
T25 -> T44
T26 -> T44
T27 -> T44
T28 -> T44
T29 -> T44
T30 -> T44
T31 -> T44
T32 -> T44
T33 -> T44
T34 -> T44
T35 -> T44
T36 -> T44
T37 -> T44
T38 -> T44
T39 -> T44
T41 -> T45
T1 -> T46
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front-end tests and ledgers | T43, T44, T46 | — |
| piperine-repository-guards | T45 | — |

**Merge point 0d**: after T46, every lane of 0d is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 0e: Amendment A4, written out and reviewed

Amendment A4 was decided on 2026-12-11, after phases 0a to 0d had closed. Its changes are stated as tables in `amendment/a4-devices-and-instances.md`; here they are written out as the sections will read and reviewed by a reader who wrote none of it, before any A4 code task starts. The compatibility rows and the receivers of A4 (`compat_ledger.tsv`, `compat/draft-receivers.md`) were written when the amendment was applied to these documents. Nothing here touches `docs/`. Decision A4.7 (a value has no memory; the draft's section 12) was taken after T464 closed: T486 writes its text as section 14 and T487 reviews it, before sub-phase 7d starts.

```
starts: T463
T21 -> T463
T463 -> T464
T464 -> T486
T486 -> T487
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: amendment A4 | T463, T486 | T464 |
| review | T464, T487 | T463, T486 |

**Merge point 0e**: after T464, and again after T487, every lane of 0e is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 1a: Device needs: results, metadata, solver

The phase's census, then the forms whose code is final: a result is a named value (SM-02), named `let`s for the host (SM-03), a param's derivative through a convolution (SM-07), an instance with a value input named in the metadata (SM-11).

```
starts: T47
T47 -> T48
T48 -> T49
T49 -> T50
T47 -> T51
T51 -> T52
T52 -> T53
T53 -> T54
T47 -> T55
T47 -> T56
T52 -> T56
T56 -> T57
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-1.md | T47 | — |
| piperine-ir | T48, T50, T51 | T47, T49 |
| front end: elaboration | T49, T52 | T48, T51 |
| piperine-api | T53, T57 | T52, T56 |
| piperine-cli | T54 | T53 |
| piperine-analog-solver | T55 | T47 |
| piperine-plan | T56 | T47 |

**Merge point 1a**: after T57, every lane of 1a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 1b: Device needs on today's lowering

SM-01, SM-04, SM-08 to SM-10, SM-12 to SM-15 on today's lowering with final tests; phase 6 replaces the lowering and keeps the tests.

```
starts: T58, T60, T62, T64, T66, T69, T70, T72, T73, T74
T47 -> T58
T58 -> T59
T47 -> T60
T55 -> T60
T60 -> T61
T47 -> T62
T62 -> T63
T47 -> T64
T64 -> T65
T47 -> T66
T66 -> T67
T67 -> T68
T47 -> T69
T47 -> T70
T70 -> T71
T47 -> T72
T47 -> T73
T47 -> T74
T50 -> T75
T54 -> T75
T55 -> T75
T57 -> T75
T59 -> T75
T61 -> T75
T63 -> T75
T65 -> T75
T68 -> T75
T69 -> T75
T71 -> T75
T72 -> T75
T73 -> T75
T74 -> T75
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T58, T59, T60, T62, T64, T65, T67, T68, T71, T72, T74 | T66, T70 |
| front end: checker | T61, T63, T66 | T60, T62 |
| piperine-transpile | T69, T73 | — |
| front end: syntax | T70 | — |
| front-end tests and ledgers | T75 | T59, T61, T63, T65, T68, T69, T71, T72, T73, T74 |

**Merge point 1b**: after T75, every lane of 1b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 2a: `ddx`: the tangent rule in `piperine-ir`

The differentiator rewritten around the forward tangent of the residual (R-5): shapes, statements, functions, the block frame, second order, recursion. Final code: the IR crate survives the redesign.

```
starts: T76
T76 -> T77
T77 -> T78
T78 -> T79
T79 -> T80
T80 -> T81
T79 -> T82
T79 -> T83
T79 -> T84
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-2.md | T76 | — |
| piperine-ir | T77, T78, T79, T80, T81, T82, T83, T84 | T76 |

**Merge point 2a**: after T84, every lane of 2a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 2b: `ddx`: the language side, float `%`

What the language feeds the tangent: flows of branches with no potential contribution, value inputs, emitting functions, `E0459`, float `%` (SM-16), and the pass-through of today's inliners.

```
starts: T85, T86, T88, T89, T90, T92
T79 -> T85
T80 -> T86
T86 -> T87
T80 -> T88
T79 -> T89
T78 -> T90
T83 -> T90
T90 -> T91
T76 -> T92
T92 -> T93
T93 -> T94
T84 -> T94
T85 -> T94
T88 -> T94
T89 -> T94
T91 -> T94
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: checker | T85, T92 | — |
| front end: elaboration | T86, T87, T88, T90, T91, T93 | T92 |
| piperine-ir | T89, T94 | T85, T93 |

**Merge point 2b**: after T94, every lane of 2b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 2c: `last_accepted` (SM-18)

The `#[stage]` attribute on a `std` item, the declaration, the term kind in the ABI and the analog solver, the lowering, the tangent and the Meyer cell against ngspice (the sensitivity along a trajectory, SM-18 AC 6, moved to `gradients` and T104 is withdrawn). Amendment A4 (A4.7) makes `last_accepted` a function over a carrier in sub-phase 7d: this sub-phase runs as written, over a value. T97, T101, T103, T105 and T106 are marked **Rework** (the declaration, the lowering of the call, the feedback fixture, the position rule and the Meyer source are re-pinned by T497 and T500); T95, T96, T98 to T100, T102 and T107 are final.

```
starts: T95, T98
T76 -> T95
T95 -> T96
T96 -> T97
T76 -> T98
T98 -> T99
T99 -> T100
T100 -> T104
T97 -> T101
T98 -> T101
T101 -> T102
T102 -> T103
T80 -> T103
T97 -> T105
T103 -> T106
T100 -> T106
T105 -> T106
T81 -> T107
T82 -> T107
T85 -> T107
T87 -> T107
T88 -> T107
T89 -> T107
T91 -> T107
T94 -> T107
T106 -> T107
T105 -> T107
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: syntax | T95 | — |
| front end: checker | T96, T105 | T95, T97 |
| std | T97 | T96 |
| piperine-abi | T98 | — |
| piperine-analog-solver | T99 | T98 |
| piperine-solver | T100, T104 (withdrawn) | T99 |
| front end: elaboration | T101 | T97, T98 |
| piperine-transpile | T102 | T101 |
| piperine-ir | T103 | T102 |
| piperine-parity | T106 | T100, T103, T105 |
| front-end tests and ledgers | T107 | T105, T106 |

**Merge point 2c**: after T107, every lane of 2c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 3: Lengths over const generics (SM-06), methods at elaboration (SM-17), the merge point

`IntegerFolder` reads const generics at an instantiation; the token-for-token rule inside a generic definition; SM-17 on today's constant evaluator; then the eighteen `spice-models` fixtures and the merge point.

```
starts: T108
T108 -> T109
T109 -> T110
T109 -> T111
T109 -> T112
T108 -> T113
T113 -> T114
T110 -> T115
T111 -> T115
T112 -> T115
T114 -> T115
T115 -> T116
T116 -> T117
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-3.md | T108 | — |
| front end: checker | T109, T110, T111 | T108 |
| front end: elaboration | T112, T113, T114 | T108, T109 |
| records: merge-point.md | T115, T117 | T110, T111, T112, T114, T116 |
| front-end tests and ledgers | T116 | T115 |

**Merge point 3**: after T117, every lane of 3 is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 3b: `E0324` ahead of phase 7: a device lists carriers

The orchestrator's ruling of 2026-12-12, taken while the user was away, is for the user's review. The user saw `BehavioralCurrentSource(p, n, value: f64)` in `std::spice` and said "Isso não deveria nem compilar". An Opus study showed that the form of amendment A4 §9.4 already compiles and runs: a module template with a result, bound where a param `F: Fn(..) -> f64` is asked and placed by the device's call (probes, `ddt`, the direction of `i`, nonlinear partials, exact values). So the sources of `std::spice` move to carriers only now, `E0324` lands here and not in 7c, and phase 7 keeps only what needs closures (T476 to T478) or instances (T310, T313). The sub-phase starts after T117, runs beside phase 4, and must merge before 6f starts, because T279, T310, T481 and T484 depend on its tasks. The sensing sources stay with the closure, in T481. Probe of 2026-12-13: a law module cannot read the device's sensing branch, because a flow is read only on a branch the module owns (§6 rules 3 and 13), and this gives `E0353` on f2f2b0c63.

```
starts: T510
T117 -> T510
T510 -> T511
T510 -> T512
T510 -> T513
T510 -> T514
T510 -> T515
T510 -> T516
T510 -> T517
T510 -> T520
T513 -> T518
T514 -> T518
T512 -> T519
T515 -> T519
T516 -> T519
T517 -> T519
T518 -> T519
T519 -> T521
T511 -> T522
T517 -> T522
T520 -> T522
T521 -> T522
T522 -> T523
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: compat/phase-3b.md | T510 | — |
| spec text: part_iii_structure.md | T511 | T510 |
| front end: checker, generics | T512, T513, T514 | T510 |
| front end: arrays of nodes | T515, T516 | T510 |
| front end: port lists | T517, T522 | T510; T522 waits for T511, T520, T521 |
| front-end tests: the fixtures of piperine-language | T520 | T510 |
| std::spice and the fixtures that place its sources | T518, T519, T521 | T513, T514 (T518); T512, T515, T516, T517 (T519) |
| front-end tests and ledgers | T523 | T522 |

**Beside phase 4c.** Three lanes share no file with 4c and can start now: the spec text (Part III; 4c writes Parts VII and H and the Book), the arrays of nodes (`types/value/aggregate.rs`, `elaboration/structure/hoist.rs`, `elaboration/analog/blocks.rs`), and the checker generics (`types/generics/module_bounds.rs`, `types/module/templates.rs`). One exception in the generics lane: T514 edits `types/value/functions.rs`, which `sc-4c` changed for T132, a merge of a few lines. Three lanes touch files that 4c also edits. Each can start now if the merger takes row-level merges. Otherwise each starts after the 4c task it meets:
- **port lists** (T517, T522): `types/carrier/carrier.rs` (`port_type`), where T470 reads a nature's kind from its impls. The merger keeps `E0324` on T470's carrier predicate.
- **the fixtures of piperine-language** (T520): the test sources that T466 (renames the constants) and T473 (every nature outside `std` by capability) rewrite, in `tests/pom/`, `tests/types_*/` and `tests/elab_*/`. The two sides may change the same fixture text.
- **std::spice** (T518, T519, T521): `std/spice/source/voltage_source.msl` and `current_source.msl`, whose `use std::spice::constants::PI` T467 replaces. `docs/spec/appendix_i_spice.md`, which T467, T518 and T519 each regenerate: the second merge runs the generator again. `docs/spec/part_vii_stdlib.md` (§22.13 rule 15, from T518), which `sc-4c` rewrites in §22. `crates/piperine-language/tests/std/library.rs`, where 4c adds tests. The twins of `crates/piperine-parity/tests/spice` wherever T466 or T467 renames a constant in them.
- Both sides also edit the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`), the checkboxes of this file, and the guards' `proof_ledger.tsv`, `glossary.tsv` and `suite-report.md`. These are reconciled row by row.

**Merge point 3b**: after T523, every lane of 3b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge. If 4c (or a later sub-phase) merged first, 3b merges `feature/spec-closure` in, Appendix I is regenerated once, and the `Run` lines of both run on the result. 3b merges before sub-phase 6f starts.

**Merge point 3b, notes at T523**: the lane's ledgers are closed. `Value ConstWithoutValue` is deleted with its form (no source raised it) and `unswept_count.txt` is 486; the other four rows the phase touched say "corrected in 3b". The outcome changes of the phase, with their pinning tests, are the last section of `compat/phase-3b.md`. The merger reconciles `forms.rs`, `refusal_ledger.tsv`, `unswept_count.txt` and `compat_ledger.tsv` by union and sums.

### Phase 4a: Phase 4 opens: census and text

The census and the sections of Parts I, II, IV, VII and Appendices A, B, H that phase 4 implements.

```
starts: T118
T118 -> T119
T118 -> T120
T118 -> T121
T118 -> T122
T118 -> T123
T118 -> T124
T118 -> T125
T118 -> T126
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-4.md | T118 | — |
| spec text: part_i_values.md | T119 | T118 |
| spec text: part_ii_carriers.md | T120 | T118 |
| spec text: part_iii_structure.md | T121 | T118 |
| spec text: part_iv_behavior.md | T122 | T118 |
| spec text: part_vii_stdlib.md | T123 | T118 |
| spec text: appendix_a_lexical.md | T124 | T118 |
| spec text: appendix_b_grammar.md | T125 | T118 |
| spec text: appendix_h_library.md | T126 | T118 |

**Merge point 4a**: after T126, every lane of 4a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 4b: Grammar

`extern "intrinsic"` on every item kind, `#[stage]` on a parameter, `gnd` as a contextual keyword, the type form `T?`.

```
starts: T127, T128, T129, T130
T119 -> T127
T120 -> T127
T121 -> T127
T122 -> T127
T123 -> T127
T124 -> T127
T125 -> T127
T126 -> T127
T119 -> T128
T120 -> T128
T121 -> T128
T122 -> T128
T123 -> T128
T124 -> T128
T125 -> T128
T126 -> T128
T119 -> T129
T120 -> T129
T121 -> T129
T122 -> T129
T123 -> T129
T124 -> T129
T125 -> T129
T126 -> T129
T119 -> T130
T120 -> T130
T121 -> T130
T122 -> T130
T123 -> T130
T124 -> T130
T125 -> T130
T126 -> T130
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: syntax | T127, T128, T129, T130 | — |

**Merge point 4b**: after T130, every lane of 4b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 4c: `std` declares the language

The intrinsic structs, the engine traits, the carrier traits, the operator and control traits, `Option` as an ordinary enum, the number impls. Amendment A4: the constants of `std` and of `std::spice` (T465 to T467) and natures by capability (T468 to T474).

```
starts: T131
T127 -> T131
T131 -> T132
T132 -> T133
T131 -> T134
T134 -> T135
T134 -> T136
T134 -> T137
T136 -> T138
T137 -> T138
T134 -> T139
T139 -> T140
T139 -> T141
T139 -> T142
T134 -> T508
T132 -> T143
T140 -> T465
T465 -> T466
T466 -> T467
T127 -> T468
T132 -> T469
T468 -> T470
T469 -> T470
T470 -> T471
T471 -> T472
T133 -> T472
T472 -> T473
T473 -> T474
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| std | T131, T133, T134, T135, T136, T137, T138, T139, T140, T141, T142, T143, T508, T465, T466, T467, T469, T472 | T132, T471 |
| front end: checker | T132, T470 | T131, T468, T469 |
| front end: syntax and POM | T468, T474 | T473 |
| front end: elaboration | T471 | T470 |
| front-end tests and ledgers | T473 | T472 |

**Merge point 4c**: after T143, T508 and T474, every lane of 4c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 4d: Names by declaration identity

`BUILTINS`, `CORE_NAMES`, the probe class by simple name and the two allowance files go; `E0125`; `gnd`.

```
starts: T144, T149
T131 -> T144
T132 -> T144
T133 -> T144
T134 -> T144
T135 -> T144
T136 -> T144
T137 -> T144
T138 -> T144
T139 -> T144
T140 -> T144
T141 -> T144
T142 -> T144
T143 -> T144
T508 -> T144
T144 -> T145
T144 -> T146
T144 -> T147
T144 -> T148
T128 -> T148
T129 -> T149
T149 -> T150
T145 -> T151
T147 -> T151
T146 -> T151
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: names | T144, T145, T146, T147, T148, T149 | — |
| front end: elaboration | T150 | T149 |
| piperine-repository-guards | T151 | T145, T146, T147 |

**Merge point 4d**: after T151, every lane of 4d is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 4e: Method lookup and coherence

`MethodLookup` and its ranks, `E0164`, `E0162`, the carrier methods as trait functions, visibility and coherence (F6).

```
starts: T152, T158, T159, T164
T144 -> T152
T152 -> T153
T152 -> T154
T152 -> T155
T152 -> T156
T133 -> T156
T152 -> T157
T132 -> T158
T133 -> T158
T132 -> T159
T156 -> T160
T160 -> T161
T157 -> T524
T161 -> T475
T473 -> T475
T470 -> T164
T152 -> T163
T144 -> T164
T152 -> T165
T156 -> T166
T166 -> T167
T152 -> T168
T152 -> T502
T152 -> T509
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: checker | T152, T153, T154, T155, T156, T157, T158, T159, T160, T161, T524, T475, T163, T164, T165, T166, T167, T168, T502, T509 | — |

**Merge point 4e**: after T502 and T509, every lane of 4e is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 4f: The one binder and expected types

`bind_arguments` for every callable, `Omittable` and `Lift`, `E0140`, `E0141`, expected types inward, `_`, `E0181`.

```
starts: T525, T526, T527, T169
T152 -> T525
T475 -> T525
T152 -> T526
T152 -> T527
T152 -> T169
T138 -> T169
T169 -> T170
T170 -> T171
T169 -> T172
T169 -> T173
T173 -> T174
T173 -> T175
T174 -> T176
T173 -> T503
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: checker | T525, T526, T527, T169, T170, T171, T172, T173, T174, T175, T176, T503 | — |

**Merge point 4f**: after T503, every lane of 4f is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 4g: Operators, casts and Appendix H as calls

Every operator a trait call (`||`, `&&` and `?` included), `As<T>`, associated constants, the structural derive, Appendix H typed from signatures, the trait in the IR function name.

```
starts: T177, T191, T192, T194, T528, T529, T530, T531, T532, T534, T535, T536, T537
T503 -> T528
T503 -> T529
T503 -> T530
T503 -> T531
T503 -> T532
T180 -> T533
T503 -> T534
T503 -> T535
T503 -> T536
T503 -> T537
T535 -> T537
T139 -> T177
T173 -> T177
T177 -> T178
T177 -> T179
T177 -> T180
T177 -> T181
T135 -> T181
T153 -> T181
T181 -> T182
T182 -> T183
T183 -> T184
T183 -> T185
T177 -> T186
T138 -> T186
T186 -> T187
T171 -> T188
T186 -> T188
T130 -> T188
T188 -> T189
T141 -> T190
T177 -> T190
T140 -> T191
T152 -> T191
T169 -> T192
T143 -> T192
T192 -> T193
T174 -> T193
T143 -> T194
T194 -> T195
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: checker | T177, T178, T181, T182, T186, T188, T190, T191, T192, T193, T194, T528, T531, T532, T534, T535, T536, T537 | — |
| front end: elaboration | T179, T183, T184, T187, T195, T529, T530 | T177, T182, T186, T194 |
| piperine-ir | T180, T533 | T177 |
| the Book | T185 | T183 |
| piperine-plan | T189 | T188 |

**Merge point 4g**: after T195, every lane of 4g is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 4h: Phase 4's forms on today's lowering

The bridge that lets the new typing run on the old evaluator and inliners until phase 6 (design, "Rework": about 25 forms), then the close.

```
starts: T561, T562, T196, T199, T200, T539, T540, T542, T543, T544, T545, T546, T547, T548, T549, T550, T551, T552, T553, T554, T555, T556, T557, T558, T563, T564, T565, T566, T567, T568, T569, T570, T571, T572, T573, T574, T575, T576
T177 -> T196
T196 -> T197
T196 -> T198
T142 -> T199
T192 -> T199
T173 -> T200
T152 -> T200
T194 -> T200
T148 -> T201
T150 -> T201
T151 -> T201
T154 -> T201
T155 -> T201
T157 -> T201
T158 -> T201
T159 -> T201
T475 -> T201
T467 -> T201
T474 -> T201
T163 -> T201
T164 -> T201
T165 -> T201
T167 -> T201
T168 -> T201
T172 -> T201
T175 -> T201
T176 -> T201
T178 -> T201
T179 -> T201
T180 -> T201
T184 -> T201
T185 -> T201
T187 -> T201
T189 -> T201
T190 -> T201
T191 -> T201
T193 -> T201
T195 -> T201
T197 -> T201
T198 -> T201
T199 -> T201
T200 -> T201
T200 -> T504
T528 -> T539
T534 -> T539
T186 -> T540
T187 -> T540
T540 -> T541
T183 -> T542
T528 -> T543
T503 -> T544
T177 -> T545
T528 -> T546
T503 -> T547
T533 -> T548
T177 -> T549
T536 -> T549
T535 -> T550
T177 -> T551
T190 -> T551
T534 -> T552
T537 -> T553
T534 -> T554
T503 -> T555
T177 -> T556
T503 -> T557
T177 -> T558
T177 -> T561
T177 -> T562
T177 -> T563
T190 -> T564
T177 -> T565
T177 -> T566
T177 -> T567
T528 -> T568
T177 -> T569
T177 -> T571
T177 -> T572
T177 -> T573
T177 -> T574
T177 -> T575
T177 -> T576
T539 -> T201
T540 -> T201
T541 -> T201
T542 -> T201
T543 -> T201
T544 -> T201
T545 -> T201
T546 -> T201
T547 -> T201
T548 -> T201
T549 -> T201
T550 -> T201
T551 -> T201
T552 -> T201
T553 -> T201
T554 -> T201
T555 -> T201
T556 -> T201
T557 -> T201
T558 -> T201
T561 -> T201
T562 -> T201
T563 -> T201
T564 -> T201
T565 -> T201
T566 -> T201
T567 -> T201
T568 -> T201
T569 -> T201
T570 -> T201
T571 -> T201
T572 -> T201
T573 -> T201
T574 -> T201
T575 -> T201
T576 -> T201
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T561, T562, T196, T197, T198, T504, T540, T541, T544, T545, T547, T550, T551, T553, T554, T558, T563, T565, T566, T567, T572, T573 | — |
| piperine-transpile | T199, T542, T570, T576 | — |
| piperine-ir | T548 | — |
| piperine-api | T569 | — |
| front end: checker | T200, T539, T543, T546, T549, T552, T555, T556, T557, T564, T568, T571, T574, T575 | — |
| front-end tests and ledgers | T201 | T197, T198, T199, T200, T539, T540, T541, T542, T543, T544, T545, T546, T547, T548, T549, T550, T551, T552, T553, T554, T555, T556, T557, T558, T561, T562, T563, T564, T565, T566, T567, T568, T569, T570, T571, T572, T573, T574, T575, T576 |

**Merge point 4h**: after T504 and T201, every lane of 4h is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 5a: Phase 5 opens; the stage and the table

The census, the sections of Parts I, III, IV and Appendix B, the `Stage` order, the inference, `#[stage]` on every intrinsic, and T1 as data.

```
starts: T202
T202 -> T203
T202 -> T204
T202 -> T205
T202 -> T206
T202 -> T207
T203 -> T208
T204 -> T208
T205 -> T208
T206 -> T208
T207 -> T208
T208 -> T209
T209 -> T210
T208 -> T211
T208 -> T212
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-5.md | T202 | — |
| spec text: part_i_values.md | T203 | T202 |
| spec text: part_iii_structure.md | T204 | T202 |
| spec text: part_iv_behavior.md | T205 | T202 |
| spec text: appendix_b_grammar.md | T206 | T202 |
| spec text: part_vi_io.md | T207 | T202 |
| front end: checker | T208, T210, T211, T212 | T203, T204, T205, T206, T207, T209 |
| std | T209 | T208 |

**Merge point 5a**: after T212, every lane of 5a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 5b: One position, one code

Each row family of T1 raises its code, written in place or reached through a function, a `let` or a value input; `E0122` retires.

```
starts: T213
T212 -> T213
T210 -> T213
T211 -> T213
T213 -> T214
T213 -> T215
T213 -> T216
T213 -> T217
T213 -> T218
T213 -> T219
T213 -> T220
T213 -> T221
T213 -> T222
T213 -> T223
T213 -> T583
T213 -> T589
T213 -> T590
T213 -> T592
T213 -> T579
T213 -> T581
T213 -> T601
T214 -> T610
T216 -> T610
T218 -> T610
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: checker | T213, T214, T215, T216, T217, T218, T219, T220, T221, T222, T223, T583, T589, T590, T592, T579, T581, T601, T610 | — |

**Merge point 5b**: after T223, every lane of 5b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 5c: Structural params, the content stage, deletions

Structural params by T1, `linearized` only in `analog`, the content stage of an elaboration value (on today's checked forms), D-3, and the old matrices deleted.

```
starts: T224, T225, T226, T228
T213 -> T224
T221 -> T225
T213 -> T226
T226 -> T227
T213 -> T228
T224 -> T229
T225 -> T229
T227 -> T229
T228 -> T229
T223 -> T229
T222 -> T229
T220 -> T229
T219 -> T229
T218 -> T229
T213 -> T602
T602 -> T604
T218 -> T605
T206 -> T603
T217 -> T229
T216 -> T229
T215 -> T229
T214 -> T229
T229 -> T230
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: checker | T224, T225, T226, T227, T228, T602, T604, T605, T229 | — |
| spec text | T603 | — |
| front-end tests and ledgers | T230 | T229 |

**Merge point 5c**: after T230, every lane of 5c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 6a: Phase 6 opens; text and the evaluator's core

The census, the sections of Parts I to IV, VI and Appendices B, C, H, R-4 read, and the evaluator: known and residual modes, position classes, demand order, limits, the family table.

```
starts: T231
T231 -> T232
T610 -> T609
T602 -> T609
T224 -> T643
T602 -> T644
T225 -> T646
T602 -> T648
T602 -> T649
T602 -> T650
T230 -> T651
T230 -> T652
T230 -> T653
T230 -> T654
T230 -> T655
T230 -> T656
T231 -> T233
T231 -> T234
T231 -> T235
T231 -> T236
T231 -> T237
T231 -> T238
T231 -> T239
T231 -> T240
T232 -> T241
T233 -> T241
T234 -> T241
T235 -> T241
T236 -> T241
T237 -> T241
T238 -> T241
T239 -> T241
T241 -> T242
T242 -> T243
T241 -> T244
T241 -> T245
T243 -> T246
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-6.md | T231 | — |
| spec text: part_i_values.md | T232 | T231 |
| spec text: part_ii_carriers.md | T233 | T231 |
| spec text: part_iii_structure.md | T234 | T231 |
| spec text: part_iv_behavior.md | T235 | T231 |
| front end: checker | T609, T643, T644, T648, T649, T650, T651, T652, T653, T654, T655, T656 | — |
| records: tasks.md | T646 | — |
| spec text: part_vi_io.md | T236 | T231 |
| spec text: appendix_b_grammar.md | T237 | T231 |
| spec text: appendix_c_implementation.md | T238 | T231 |
| spec text: appendix_h_library.md | T239 | T231 |
| records: r4-recursive-environments.md | T240 | T231 |
| front end: evaluator | T241, T242, T243, T244, T245 | T232, T233, T234, T235, T236, T237, T238, T239 |
| front end: elaboration | T246 | T243 |

**Merge point 6a**: after T246, every lane of 6a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

#### T643: The remaining checker sites of the structural params

**What**: T224 marks a param structural at the dagger reads of T1 and through the branch selectors (§11 rule 3, held by the elaborator). The checker does not yet record the other sites that make a param structural: the conditions of row 4, the sites of row 18 and a discriminant, so `Types::is_structural_param` and the elaboration-side `KeyParams` can disagree on them. The sites are recorded by the judge (`structural_roots`) and `KeyParams` reads the checker's answer (the T224 reading of the 5c verification, filed by the orchestrator's ruling of 2026-12-21). The two spellings of a template's block agree: a param read in the block of a template held in a `let` and placed (`let t = M { g: held }; t(s)`) is marked structural through `note_structural_read` and the `let` walk, and the same block written at the head (`M { g: gain }(s)`) is not; row 8 (a template's block) carries no †, so neither marks it once `KeyParams` reads the checker's answer (the v5c1 verification, T224 later item, folded here).
**Where**: `crates/piperine-language/src/types/stage/structural.rs`
**Depends on**: T224
**Requirement**: STAGE-05
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `structural_params::a_param_read_in_a_row_4_condition_a_row_18_site_or_a_discriminant_is_structural` passes (`lang-types-modules`)
- [x] `structural_params::a_template_block_held_in_a_let_marks_as_at_the_head` passes: a param read in the block of a template placed through a `let` and the same block at the head give the same `is_structural_param` answer, not structural (`lang-types-modules`)
- [x] `structural_params::the_checker_and_the_key_params_agree_on_what_is_structural` passes (the v6a-check verification, finding 2): the keys of a body are the params the checker marks structural, one reader (a `for 0..trips` that contributes, a node choice, the default of a later param); a param that only its own default reads is no structure (§8.1.2); the `choice_params` union is gone ; round 2 (R2-3) and round 3 (R3-2, the rule of §8.1.2 and the † note of row 15, `compat/phase-6.md`): a condition that chooses between placements, and the params that decide whether the `max` of a `delay` is given, are structural by the checker (`StructuralSites`), a param that only feeds the value of a `Some` is not, and round 4 (R4-2) reads the params by the evaluator's tag over unknown params, `mk(k, w)` and `pm.map(|x| x * w)` keeping `w` non-structural, each claim on its own source so each reaches its assertion, and the test fails when `KeyParams` stops reading the checker (`lang-types-modules`)

**Tests**: integration: `crates/piperine-language/tests/types_modules/structural_params.rs`
**Gate**: Build; Run lang-types-modules
**Commit**: `feat(lang): the remaining structural param sites`

---

### Phase 6b: Elaboration values and their IR form

Leaf sets, selectors and environments; an elaboration value lowered as an IR enum over its leaves; `Option` an ordinary IR enum; specialisation.

```
starts: T247, T588, T658, T661
T242 -> T247
T247 -> T248
T248 -> T249
T240 -> T249
T248 -> T250
T247 -> T251
T245 -> T251
T248 -> T690
T248 -> T691
T251 -> T691
T249 -> T252
T251 -> T252
T250 -> T582
T250 -> T577
T577 -> T611
T250 -> T640
T250 -> T641
T230 -> T658
T230 -> T661
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: evaluator | T247, T251, T691, T252 | T249 |
| piperine-ir | T248, T249, T250, T588, T690 | T247 |
| front end: checker | T582, T640, T641, T661 | T250 |
| front end: elaboration | T577, T611, T658 | T250 |

**Merge point 6b**: after T252, T611, T690, T691, T582, T640, T641, T658 and T661, every lane of 6b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 6c: Const contexts through the evaluator

Every `const` position calls the evaluator; the `Constant` family to 0; `const fn` leaves; the constant evaluator and `IntegerFolder` deleted; bit-for-bit equality.

```
starts: T253
T244 -> T253
T246 -> T253
T253 -> T254
T254 -> T255
T253 -> T256
T253 -> T257
T253 -> T258
T253 -> T259
T253 -> T260
T253 -> T261
T253 -> T262
T262 -> T263
T256 -> T264
T257 -> T264
T258 -> T264
T259 -> T264
T260 -> T264
T255 -> T264
T255 -> T680
T264 -> T265
T263 -> T265
T253 -> T505
T253 -> T584
T253 -> T594
T253 -> T595
T253 -> T596
T253 -> T597
T594 -> T265
T595 -> T265
T596 -> T265
T597 -> T265
T253 -> T578
T253 -> T620
T620 -> T265
T253 -> T607
T253 -> T700
T258 -> T716
T620 -> T750
T750 -> T751
T751 -> T265
T751 -> T752
T752 -> T265
T752 -> T753
T753 -> T265
T751 -> T754
T754 -> T755
T754 -> T756
T756 -> T758
T758 -> T759
T759 -> T760
T760 -> T761
T761 -> T762
T762 -> T763
T761 -> T779
T761 -> T850
T850 -> T893
T893 -> T894
T894 -> T895
T895 -> T896
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: evaluator | T253, T256, T258, T259, T260, T261, T262, T505, T584, T595, T597, T578, T620, T607, T750, T751, T752, T753 | — |
| front end: syntax | T254 | T253 |
| std | T255, T680 | T254 |
| front end: checker | T257, T594, T596, T700 | T253 |
| TRANSPILER | T716 | T258 |
| piperine-parity | T263 | T262 |
| front end: `panic` and `str` | T754, T755, T756, T758, T759, T760, T761, T762, T763 | T751 |
| front end: reach and lookups | T779, T850 | T761 |
| front end: faults of the models | T893, T894, T895, T896 | T850 |
| front end: refusal table | T264 | T255, T256, T257, T258, T259, T260 |
| front end: elaboration | T265 | T263, T264, T594, T595, T596, T597, T620, T607, T751, T752, T753 |

**Merge point 6c**: after T505, every lane of 6c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

#### T754: `panic` is declared

**What**: §1 rule 11 names `fn panic<T>(msg: str) -> T` of `std::core` as the one declaration of the panic, and no file of `std` declares it (the models of BSIM3-SOI, BSIM4-SOI, `pade`, `single_lossy` and `coupled` call it). `std/core.msl` declares it `pub extern "intrinsic"`, the prelude re-exports it, and Part VII §22.8 lists it. It has no `#[stage]` and no effect, so it stands wherever an expression does; a result of a type parameter no parameter writes is `!`, which fits every position (§1.5.16), so a branch that ends in it needs no value. On a path that runs at elaboration it is `E0104` with the text of `msg`; in a run it is the fault of the run the other panics raise, naming the same text, in an `analog` body, a reaction and a called function: one IR form (`Expression::Panic`) whose message is a `str` value. A statement of the `analog` block that holds a `panic`, a `let` no one reads included, is kept and its reads are planned (it is not dropped with the statements no contribution reads).
**Where**: `crates/piperine-language/std/core.msl`, `crates/piperine-language/src/`, `crates/piperine-ir/src/`, `crates/piperine-plan/src/`, `crates/piperine-transpile/src/print/`, `docs/spec/`
**Depends on**: T751
**Requirement**: EVAL-03
**Touches**: front end, IR, plan, transpiler, spec
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_panic_takes_the_type_of_its_position` passes: a branch of an `if` and of a `match` and a whole body ending in `panic` check and elaborate, each to the IR form typed as its position (`lang-elab-values`)
- [ ] `values::a_panic_on_a_path_that_runs_at_elaboration_is_e0104_with_its_text` passes (`lang-elab-values`)
- [ ] `bound_dispatch::a_panic_fails_the_run_from_every_body` passes: `E0105` naming the text from a called function, from an `analog` statement nothing reads and from a reaction, and a path not selected does not panic (`api-session`)
- [ ] `bound_dispatch::a_panic_in_a_value_position_takes_its_type_and_fails_the_run` passes (`api-session`)
- [ ] `bound_dispatch::a_panic_in_an_analog_body_with_no_contribution_fails_the_run` passes (`api-session`)
- [ ] `stages::a_panic_takes_the_type_written_or_expected` passes (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`, `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run lang-elab-values; Run api-session; Run lang-std; Run lang-spec
**Commit**: `feat(lang): panic is declared in std::core`

---

#### T755: A `str` the run chooses is a value everywhere

**What**: A `str` is a value (§1.2.9), and a method or a function that returns one, or a `match` or `if` that chooses among literals by a value of the run, is refused where a text was asked: `StrThatIsNotTextAfterInlining` in a comparison and a `let`, `ExpectWithMessageThatIsNotString` in `expect`. The value that travels is the index of the text in the design's table, so `panic`, `expect`, a print or record field, `==`, `!=` and the ordering comparisons read it in any body. A form the spec fixes at elaboration (a stream name, a path of `include_str`) keeps its refusal.
**Where**: `crates/piperine-language/src/elaboration/`, `crates/piperine-ir/src/`, `crates/piperine-transpile/src/print/`
**Depends on**: T754
**Requirement**: EVAL-04
**Touches**: front end, IR, transpiler
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_str_the_run_chooses_is_read_by_panic_expect_and_a_comparison` passes (`lang-elab-values`)
- [ ] `bound_dispatch::a_str_a_method_returns_is_the_text_of_the_fault_and_of_the_record` passes: a `str` a method chooses by a `match` in the run is the text of a `panic`, of an `expect`, of a comparison and of a printed line, from a called function, an `analog` body and a reaction (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`, `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run lang-elab-values; Run api-session; Run lang-refusals
**Commit**: `feat(lang): a str the run chooses is read wherever a str is`

---

#### T756: A statement that can fault is never dropped

**What**: A statement of an `analog` block that no contribution reads was dropped with its fault: a bare `x.unwrap();`, `xs[i];`, an integer division or remainder, a shift, a call of a function that can fault. One owner in the IR answers "can this fault" (`Expression::can_fault_itself` for a form, `Ir::statement_can_fault` for a statement, what it holds and what it calls); the plan reads and the back end keeps every statement it names, and the two places that compute a value where the source did not (a `let` bound ahead of its reads, a `let` over params computed once) read the same answer instead of lists of their own, so an `unwrap` is no longer taken to be unable to fault.
**Where**: `crates/piperine-ir/src/`, `crates/piperine-plan/src/`, `crates/piperine-transpile/src/print/`, `crates/piperine-language/src/elaboration/`
**Depends on**: T754
**Requirement**: EVAL-03
**Touches**: IR, plan, transpiler, front end
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_fault_no_contribution_reads_fails_the_run` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session; Run repository-guards
**Commit**: `fix(plan): a statement that can fault is never dropped`

---

#### T758: The stage of values that reach each other is one fixed point

**What**: Locals that reassign each other (the SPICE models' charge and current chains) made the stage inference exponential: a value decided while a recursive read was open was never kept, so every path through the cycle walked it again, and `check` of Bsim4Soi, HisimHv2 and Bsim3SoiDd did not end. The stage is a join over a finite order: each value and expression is decided once, a read of a value still open is `const`, and when the component closes what read a risen value is decided again until none rises. A decision keeps its cause unless it rises, so the chains, the winner of a tie, the effect and the held function values are those of the walk; the second table of causes is gone. The body of a called function is walked once, not once per call.
**Where**: `crates/piperine-language/src/types/`
**Depends on**: T756
**Requirement**: EVAL-03
**Touches**: front end
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `stages::stage_of_locals_that_assign_each_other_again_is_linear_work` passes (`lang-types-analog`)
- [ ] `stages::stage_of_a_cycle_rises_when_it_is_decided_again` passes (`lang-types-analog`)
- [ ] `positions::a_for_pattern_binds_an_element_of_what_it_iterates` still passes (`lang-types-analog`)
- [ ] `stages::stage_of_an_optional_value_passed_down_a_chain_of_lets_is_read_once` passes: what an optional value holds, whether a function reads only its arguments and the tag of a value input are each settled once (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): the stage of a cycle is one fixed point, in linear work`

---

#### T759: A module-body `let` chain is read once per name, not once per path

**What**: Found by the search T758 asked for. A module-body `let` that nothing bound to a local was lowered, and evaluated, again at every read, so a chain whose names each read the one before twice took 2 to the length: in the evaluator (`ConstEval::body_let`, `elaboration/constants/evaluator/names.rs`), and in every value lowered where the body holds no local (a drive, a `ddt` state, a closure's body, an operating-point variable; `elaboration/value/bound_lets.rs`), where the IR grew with it. The evaluator now keeps the value of each `let` for the outermost read in progress. A chain `let` (its value reads a `let`, and the `let`s of the body read it twice or more) has one local reserved in the body, and each such value binds it in a block of its own, placing the one statement made for it. The same reserved local is the one the `analog` block binds. A transpiler read of a local a block binds is no read of the code around the block (`AnalogPrinter::reads`). A blanket `impl` under a trait bound of `std` is judged by the checker's own `BoundCheck` when the stage of a call through a bound is read (it was taken to hold, which refused a legal program). The `analog` block binds a chain over probes too, by the same rule, unless a link reads a branch flow (the coordinator's ruling, PARA REVISAO: it amends FS-P7, where a continuous `let` was never bound). Left as they are: a chain that reads a flow, a chain inside a hoisted frame, and a chain whose `let`s can fault (FS-P7 AC 10).
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T758
**Requirement**: EVAL-03
**Touches**: front end
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_chain_of_module_body_lets_is_read_once_per_name` passes: a drive, a `ddt` state and a closure over a chain of 40 elaborate in at most 16 expressions a link (`lang-elab-values`)
- [ ] `values::a_chain_of_module_body_lets_is_evaluated_once_per_name` passes: the condition over `a40` is decided with the value 2 to the 40 (`lang-elab-values`)
- [ ] `stages::a_blanket_impl_under_a_std_trait_bound_is_a_candidate_only_for_a_type_that_meets_it` passes (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`, `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-elab-values; Run lang-types-analog
**Commit**: `fix(lang): a module body let is read once per name`

#### T760: A guarded `limit` reads the result of an earlier `limit`

**What**: A `limit` under a condition lowers its input and seed standalone (§14.7.4), where a `let` is read as its source: a `let` bound to a `limit` made that site again, whose closure bound locals, and the call was `P0001` (`GuardedLimitWhoseInputBindsLocal`). The result of a `limit` is a named value (§14.7.2a): there a `limit` call the block already lowered is its node. `vdmos`, `hisim_hv1`, `hisim_hv2` and `soi3` write these forms. The state of a `limit` whose condition is false is kept, as §14.7.4 says. The refusal stays for an input that writes a `limit` with a closure inside itself.
**Where**: `crates/piperine-language/src/elaboration/analog/`
**Depends on**: T759
**Requirement**: EVAL-03
**Touches**: front end
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `analog::a_guarded_limit_reading_a_limit_let_makes_one_site_per_call` passes (`lang-elab-analog`)
- [ ] `guarded_limits::a_guarded_limit_reads_an_earlier_limit_through_a_closure_limiter` passes (`api-session`)
- [ ] `guarded_limits::a_guarded_limit_reads_an_earlier_limit_and_is_negated` passes (`api-session`)
- [ ] `guarded_limits::a_guarded_limit_reads_an_earlier_limit_assigned_in_its_arm` passes (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/analog.rs`, `crates/piperine-api/tests/session/guarded_limits.rs`
**Gate**: Build; Run lang-elab-analog; Run api-session
**Commit**: `fix(lang): a guarded limit reads an earlier limit's site`

#### T761: A block `let` is lowered once in each value that stands alone

**What**: A `ddx` value, a `ddt` state and a noise density read an `analog` `let` as its source, lowered again at every read, so a chain of `let`s cost one lowering per path (`ddx` of 12 links: 13.6 s and 1.9 GB; 16 links: more than 8 GB). Such a value now binds each `let` of a chain it reads twice or more by a local of the body's table, in a block around the value (the rule of T759 for the block's own `let`s). A block `let` is evaluated where it is written, so one that can fault is bound as well.
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T760
**Requirement**: EVAL-03
**Touches**: front end
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_chain_of_analog_lets_is_lowered_once_in_each_value_that_stands_alone` passes (`lang-elab-values`)
- [ ] `let_chains::a_chain_of_analog_lets_gives_ddx_ddt_and_noise_the_value_written_directly` passes (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`, `crates/piperine-api/tests/session/let_chains.rs`
**Gate**: Build; Run lang-elab-values; Run api-session
**Commit**: `fix(lang): a block let is lowered once in each standalone value`

#### T762: A generic struct a module's parameter names is read in its `analog` block

**What**: In `analog<N>` of a generic module, a field of a module-body `let` of type `A<N>` (the result of a generic function or a literal) was `P0001` "an expression the type checker gave no value type": only the types of functions entered an instance in the IR's types. Met by the coupled line of `spice-models`.
**Where**: `crates/piperine-language/src/elaboration/value/`
**Depends on**: T761
**Requirement**: EVAL-03
**Touches**: front end
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_generic_struct_of_a_module_parameter_is_read_in_its_analog_block` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): a generic struct of a module parameter is read`

#### T763: A named `fn` is a `limit` function

**What**: `limit(x, damp, seed)` with a function `damp` elaborated and was `Unsupported` in the transpiler (§14.7.1 says `f` is a function or a closure). It is printed as the closure that calls it.
**Where**: `crates/piperine-transpile/src/print/`
**Depends on**: T762
**Requirement**: EVAL-03
**Touches**: TRANSPILER
**Owner**: front end: `panic` and `str` lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `guarded_limits::a_named_function_limits_as_the_closure_that_calls_it` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/guarded_limits.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(transpile): a named function is a limit function`

#### T779: A parent's read of `inst.analog.name` costs the statements it keeps

**What**: Growth diagnosis of 2026-12-23, cause F. A slice of a child's `analog` block was a fixed point over every statement of the block, one round per link of a chain, built again for every read and for every binding a frozen param was looked for under; the seeding of the demands read the whole block's reads for every chain, each name looked up by a linear scan of the module. One def-use table is now built per block and run (`reach/block_dependencies.rs`), a slice is a backward work list over it (`reach/analog_slice.rs`), the slice of one `let` is made once, the params a read item depends on are one walk, the names a block's chains read of their module are found once, and the items of a module are indexed by name. Same slices, same demands, same order. `RunStatistics` counts the tables (`dependency_tables`) and the statements the slices keep (`slice_steps`).
**Where**: `crates/piperine-language/src/elaboration/structure/reach/`
**Depends on**: T761
**Requirement**: EVAL-03
**Touches**: front end
**Owner**: front end: reach and lookups lane (`sc-g-reach`)
**Executor**: Sonnet

**Done when**:

- [ ] `reach::a_parent_reading_m_analog_lets_builds_one_table` passes (`lang-elab-structure`)
- [ ] `reach::a_slice_costs_the_statements_it_keeps` passes (`lang-elab-structure`)
- [ ] `reach::a_let_bound_twice_is_read_as_its_last_binding_over_the_first` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/reach.rs`
**Gate**: Build; Run lang-elab-structure; Run api-session
**Commit**: `fix(lang): an analog let read through a child costs its own slice`

#### T850: A name is looked up, not searched for

**What**: Growth diagnosis of 2026-12-23, causes G and H. Each of these scanned a whole list for one item: the listing of a named `let` (`IrBuilder::observable` rebuilt the reserved names and compared every listed entry), a name read in a block (the `Locals` frame of the resolver), the handle uses of a function (every expression and statement of the design), the field a placement writes for a param, and each now reads an index kept beside the data, with the same first or last match. The file of an `IrOrigin` is one `Arc<str>` per source file, not a copy per IR item (`serde` takes the `rc` feature; the serialised form is the same string). The per-`let` environment snapshots are left to the lane that deletes standalone lowering (diagnosis, item 4).
**Where**: `crates/piperine-ir/src/`, `crates/piperine-language/src/pom/resolve/`, `crates/piperine-language/src/types/`
**Depends on**: T761
**Requirement**: EVAL-03
**Touches**: IR, front end
**Owner**: front end: reach and lookups lane (`sc-g-reach`)
**Executor**: Sonnet

**Done when**:

- [ ] `observables::listing_a_let_reads_only_the_entries_of_its_own_name` passes (`ir-model`)
- [ ] `pom::resolve::names::tests::a_name_read_visits_the_declarations_of_that_name_alone` passes: a unit test of `piperine-language` (`cargo test -p piperine-language --lib`)
- [ ] `types::module::handles::tests::a_function_reads_only_the_expressions_it_holds` passes: a unit test of `piperine-language`
- [ ] `types::stage::bindings::tests::params_of_one_name_each_take_the_values_given_to_their_own_module` passes: a unit test of `piperine-language`
- [ ] `handles::two_methods_of_one_name_are_each_judged_over_their_own_body` passes (`lang-types-carriers`)

**Tests**: integration: `crates/piperine-ir/tests/model/observables.rs`, `crates/piperine-language/tests/types_carriers/handles.rs`; unit: `pom/resolve/names.rs`, `types/module/handles.rs`, `types/stage/bindings.rs`
**Gate**: Build; Run ir-model; Run lang-pom; Run lang-types-carriers; Run lang-elab-analog; Run transpile-print
**Commit**: `perf(lang): names are looked up in an index, not searched for`

#### T893: Functions of one name are named by their paths

**What**: Fault F10 of the SPICE models: private functions of one name in two files of the library printed as one name, so any design with a `Resistor` and a `Jfet` was refused by the printer. The IR name of a free function is decided once from the declarations: its written name while no other function has it, else its path; a function of the library yields to one of a project; one in a namespace below a namespace of `std` always has its path, because the files a design reads may not decide a name; two crates that hold one path are told apart by the crate; two functions of one path in the blocks of one body by their place. A function given as a generic argument and a closure's owner are spelled by the same name. Two names that differ only in letter case print apart: a front-end name the printer lowercases ends in the places of its capitals (`Lag$0.y` is `lag_s0_dy_k0`).
**Where**: `crates/piperine-language/src/elaboration/`, `crates/piperine-language/src/types/`, `crates/piperine-transpile/src/print/`
**Depends on**: T850
**Requirement**: NAME-01
**Touches**: front end
**Owner**: front end: faults of the models lane (`sc-g-faults`)
**Executor**: Opus

**Done when**:

- [ ] `generics::functions_of_one_name_are_named_by_their_paths` passes (`lang-elab-structure`)
- [ ] `generics::functions_of_one_path_in_two_crates_are_named_by_their_crates` passes (`lang-elab-structure`)
- [ ] `generics::functions_whose_names_differ_only_in_letter_case_print_distinct_rust_names` passes (`transpile-print`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/generics.rs`, `crates/piperine-transpile/tests/print/generics.rs`
**Gate**: Build; Run lang-elab-structure; Run lang-elab-values; Run transpile-print
**Commit**: `fix(lang): functions of one name are named by their paths`

#### T894: A placed module folds under its own generic arguments

**What**: Fault F6 of the SPICE models: a `where` of a generic module that calls a function over a const generic was refused, because the placement folded it with no generic argument known. Everything a module writes that is folded where it is placed (a `where` of a param or of the module, a default, the value given to a child) is folded under the arguments of the instance, and the default of a param that fixes structure under those of the module placed, not of the one that places it.
**Where**: `crates/piperine-language/src/elaboration/structure/`
**Depends on**: T893
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: faults of the models lane (`sc-g-faults`)
**Executor**: Opus

**Done when**:

- [ ] `generic_modules::what_a_generic_module_writes_folds_under_the_arguments_of_its_instance` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/generic_modules.rs`
**Gate**: Build; Run lang-elab-structure; Run lang-elab-values
**Commit**: `fix(lang): a placed module folds under its own generic arguments`

#### T895: A generic type in a generic type has its own entry

**What**: Fault F7 of the SPICE models: a generic struct with a field of a generic struct had a field with no type in the arena, when only a generic function reached it. An instance registered while a body is lowered brings the instances its fields hold, at any depth, each numbered before any entry is built. One rule reads the const terms of a type (`CheckedType::reading_terms`), so a const argument (`Inner<{ N + 1 }>`) is folded wherever the length of an array is. A field whose length is an expression over the struct's params, read in a generic item, carries what the struct is given (`ConstTerm::Given`), so each instance folds it over the right values and a wrong length is `E0180`.
**Where**: `crates/piperine-language/src/elaboration/`, `crates/piperine-language/src/types/`
**Depends on**: T894
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: faults of the models lane (`sc-g-faults`)
**Executor**: Opus

**Done when**:

- [ ] `aggregates::a_generic_struct_in_a_generic_type_has_the_entry_of_its_instance` passes (`lang-elab-values`)
- [ ] `aggregates::a_field_read_in_a_generic_function_has_the_length_its_struct_was_given` passes (`lang-elab-values`)
- [ ] `aggregates::a_field_read_in_a_generic_function_as_another_length_is_e0180_naming_the_instance` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/aggregates.rs`
**Gate**: Build; Run lang-elab-values; Run lang-elab-structure; Run lang-types-generics
**Commit**: `fix(lang): a generic type in a generic type has its own entry`

#### T896: A structural param is fed by any expression over params

**What**: Fault F5 of the SPICE models: a value given to a param that fixes structure was refused when it read a param through a `let` or an `if`. A param read by a value elaboration folds is structural whatever form reads it (§8.1.2, §8.1.19): a `let`, a pattern, an `if`, a `match`, a block, a call; the same holds for an initial value, a length and a generic argument, and in a generic module. A selector of a contribution over a body `let` or an `if` of params depends on params only, so it fixes the kind of the branch (§11 rule 3).
**Where**: `crates/piperine-language/src/elaboration/structure/`
**Depends on**: T895
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: faults of the models lane (`sc-g-faults`)
**Executor**: Opus

**Done when**:

- [ ] `structure::a_param_feeds_a_key_param_through_any_expression` passes (`lang-elab-structure`)
- [ ] `structure::a_selector_that_reads_params_through_a_let_fixes_the_kind` passes (`lang-elab-structure`)
- [ ] `compatibility::the_ledger_has_a_row_per_row_of_the_spec` passes with the row of this change (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/structure.rs`
**Gate**: Build; Run lang-elab-structure; Run lang-elab-analog
**Commit**: `fix(lang): any expression over params feeds a structural param`

#### T757: A `fn` expanded where it is differentiated costs one body per distinct call

**What**: Found by the search T759 asked for, not fixed. A `fn` called in a value that is differentiated is run symbolically where each call stands (`elaboration/analog/expansion.rs`, `symbolic.rs`), so `f` calling `g` twice, `g` calling `h` twice, and so on, costs 2 to the depth. The value holds no local, so sharing one run needs a block the symbolic differentiator does not take. `expansion.rs`, `symbolic.rs` and `partial.rs` are deleted by T292, which takes `ddx` of the evaluator's residual in `piperine-ir`: this task holds that the replacement runs each distinct call once.
**Where**: `crates/piperine-ir/src/differentiate.rs`, `crates/piperine-language/src/elaboration/analog/`
**Depends on**: T292
**Requirement**: EVAL-03
**Touches**: front end
**Owner**: front end: elaboration lane of 6g
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_chain_of_differentiated_calls_is_expanded_once_per_function` passes: a `ddx` of 40 functions, each calling the next twice, elaborates in a number of expressions linear in 40 (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): a differentiated call is expanded once per function`

---

### Phase 6d: Structure: unrolling, required and residual

The unroller reads a structural param; required, conditional and residual positions; recursion.

```
starts: T266, T267, T268
T243 -> T266
T246 -> T266
T243 -> T267
T251 -> T268
T266 -> T506
T266 -> T507
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T266, T506, T507 | — |
| front end: evaluator | T267, T268 | — |

**Merge point 6d**: after T507, every lane of 6d is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 6e: Reactions and definitions

Definitions, guards and event arguments through the evaluator; every pattern; dispatched reads and commits; the `Pattern` and `EventFunction` families.

```
starts: T269, T276, T277
T253 -> T269
T250 -> T269
T269 -> T270
T269 -> T271
T269 -> T272
T269 -> T273
T269 -> T274
T248 -> T275
T269 -> T275
T248 -> T276
T248 -> T277
T266 -> T277
T270 -> T278
T277 -> T278
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T269, T270, T274, T275, T276, T278 | T277 |
| front end: evaluator | T271, T272, T273, T277 | T269 |

**Merge point 6e**: after T278, every lane of 6e is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 6f: Elaboration values stand everywhere

Binding, passing and returning closures, texts, events, references and templates; references read as values; the text leaf of a record; params of an elaboration-value type; function pointers. Amendment A4: a closure param called in `analog`, its environment at a host `set`, a read through a parameter (T476 to T478).

```
starts: T279, T284, T585, T587, T591, T657
T252 -> T279
T279 -> T280
T279 -> T281
T279 -> T282
T279 -> T283
T248 -> T284
T284 -> T285
T285 -> T286
T279 -> T287
T279 -> T288
T282 -> T289
T287 -> T476
T476 -> T477
T282 -> T478
T476 -> T478
T585 -> T586
T279 -> T599
T230 -> T657
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: evaluator | T279, T281, T288 | — |
| front end: elaboration | T280, T287, T476, T599 | T279 |
| front end: checker | T282, T283, T289, T478, T657 | T279, T476 |
| piperine-api | T477 | T476 |
| piperine-ir | T284 | — |
| piperine-abi | T285 | T284 |
| piperine-transpile | T286, T585, T586, T587, T591 | T285 |

**Merge point 6f**: after T289, T478 and T657, every lane of 6f is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 6g: `analog` and the body

Selectors, core-module inputs and `ddx` through the evaluator; the three language-side `ddx` files and the five inliners deleted; generation; the `Option` pair lowering deleted.

```
starts: T290, T294, T295, T659, T660, T772, T775
T269 -> T290
T290 -> T291
T291 -> T292
T288 -> T292
T772 -> T773
T773 -> T774
T774 -> T782
T773 -> T292
T292 -> T293
T278 -> T293
T282 -> T293
T266 -> T294
T253 -> T295
T287 -> T295
T250 -> T296
T293 -> T296
T290 -> T593
T593 -> T296
T290 -> T606
T292 -> T757
T775 -> T776
T776 -> T291
T776 -> T777
T292 -> T778
T777 -> T778
T292 -> T580
T230 -> T659
T230 -> T660
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T290, T775, T776, T291, T777, T292, T293, T294, T295, T593, T606, T296, T580, T659, T660, T757, T778 | T773 (IR: tangents) |
| IR: tangents | T772, T773, T774, T782 | — |

**Merge point 6g**: after T296, T659 and T660, every lane of 6g is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 6h: The `Value` and `Analog` families; one evaluator

The sub-families of `Value` and `Analog` emptied; the family table gone; the guard that only one evaluator is left; the close.

```
starts: T297
T293 -> T297
T296 -> T297
T294 -> T297
T295 -> T297
T297 -> T298
T298 -> T299
T299 -> T300
T300 -> T301
T301 -> T302
T302 -> T303
T303 -> T304
T304 -> T305
T305 -> T306
T477 -> T306
T478 -> T306
T303 -> T559
T303 -> T715
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: refusal table | T297, T298, T299, T300, T301, T302, T303 | — |
| front-end tests and ledgers | T304, T305, T306 | T303 |
| front end: checker | T559, T715 | T303 |

**Merge point 6h**: after T306 and T559, every lane of 6h is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 6i: spice-models needs (SC22, SC24, SC25, SC26, SC27, SC28, SC29)

The seven forms `spice-models` asked for after the plan, each with its spec text, code and tests: SC24 (user-approved 2026-12-22), SC22, SC25, SC26, SC27, SC28 and SC29.

```
starts: T730, T731, T732, T733, T734, T735
T731 -> T736
T736 -> T737
T306 -> T730
T306 -> T731
T306 -> T732
T306 -> T733
T306 -> T734
T306 -> T735
T730 -> T738
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| `sc-sm-needs` (one lane, batch then build) | T730, T731, T732, T733, T734, T735, T738 | — |
| `sc-analog-reach` (one lane) | T736, T737 | T731 |

**Merge point 6i**: after T735, T737 and T738, the lane is merged into `feature/spec-closure` and the sub-phase's `Run` lines pass on the merge.

### Phase 7a: Phase 7 opens; instances without hoisting

The census, Parts III and VI, then every placement an instance with a path: `hoist.rs` stops being a source of rules and fusion becomes `FusionPlan`'s choice. Amendment A4: instance multiplicity (T479, T480).

```
starts: T307
T307 -> T308
T307 -> T309
T308 -> T310
T309 -> T310
T310 -> T311
T310 -> T312
T310 -> T313
T310 -> T479
T479 -> T480
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-7.md | T307 | — |
| spec text: part_iii_structure.md | T308 | T307 |
| spec text: part_vi_io.md | T309 | T307 |
| front end: elaboration | T310, T313, T479 | T308, T309 |
| piperine-parity | T480 | T479 |
| piperine-api | T311 | T310 |
| piperine-plan | T312 | T310 |

**Merge point 7a**: after T313 and T480, every lane of 7a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 7b: Anonymous names and the `const` choice

`<module>#[<k>]` by written position, heads that are no path, loop indexes, gaps; a `const` choice elaborates one arm; the `$` goldens re-pinned once.

```
starts: T314, T315
T310 -> T314
T310 -> T315
T315 -> T316
T315 -> T317
T314 -> T317
T315 -> T318
T316 -> T319
T311 -> T319
T319 -> T320
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T314, T315, T316 | — |
| piperine-api | T317 | T314, T315 |
| piperine-cli | T318 | T315 |
| root tests and examples | T319 | T316 |
| the Book | T320 | T319 |

**Merge point 7b**: after T320, every lane of 7b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 7c: Templates, aliases, generated arrays, reach

Templates applied again, `impl` on an alias, the alias checks; generated items as arrays; one reach rule; the `Structure` family to 0. Amendment A4: the behavioural sources also take a closure and the sensing sources arrive (T481), the adoption of `InstanceMultiplicity` (T483), and the word "operand" across the spec (T484). The independent sources, the law templates of the behavioural sources and `E0324` moved to phase 3b (the orchestrator's ruling of 2026-12-12).

```
starts: T321, T324
T310 -> T321
T321 -> T322
T322 -> T323
T314 -> T324
T324 -> T325
T325 -> T326
T323 -> T326
T313 -> T326
T312 -> T326
T326 -> T327
T320 -> T327
T318 -> T327
T317 -> T327
T321 -> T481
T321 -> T608
T480 -> T483
T481 -> T483
T313 -> T484
T483 -> T327
T484 -> T327
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T321, T324, T325 | — |
| front end: names | T322 | T321 |
| front end: checker | T323, T608 | T322 |
| front end: refusal table | T326 | T323, T325 |
| std::spice | T481, T483 | T321 |
| spec text: the word "operand" | T484 | — |
| front-end tests and ledgers | T327 | T326, T483, T484 |

**Merge point 7c**: after T327, every lane of 7c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 7d: A4: a past belongs to a carrier

Decision A4.7 of amendment A4 (spec.md HIST-01, HIST-02; design.md, "A value has no memory; a carrier has"). First the explicit node, which makes a signal that carries an expression free of an unknown; then `Charge`, `Flux` and `Tracked` in `std`, and every site of the nine operators rewritten over a signal in a spelling that is legal before and after; then, one commit per family, the declarations become functions over a carrier and the probes are dropped; last the read of `ddt` in a reaction and the parity of the final form. Phase 8 starts after T501.

```
starts: T488
T327 -> T488
T488 -> T489
T488 -> T490
T488 -> T496
T490 -> T491
T490 -> T492
T490 -> T493
T490 -> T494
T490 -> T495
T491 -> T497
T492 -> T497
T493 -> T497
T494 -> T497
T495 -> T497
T497 -> T498
T496 -> T499
T498 -> T499
T498 -> T500
T489 -> T501
T499 -> T501
T500 -> T501
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: elaboration | T488, T499 | T496, T498 |
| piperine-api | T489 | T488 |
| std | T490 | T488 |
| std::spice | T491, T500 | T490, T498 |
| front-end tests and ledgers | T492, T501 | T490, T489, T499, T500 |
| piperine-parity and the root tests | T493 | T490 |
| spec text: the examples | T494 | T490 |
| the Book | T495 | T490 |
| piperine-abi and the analog solver | T496 | T488 |
| front end: checker | T497, T498 | T491, T492, T493, T494, T495 |

**Merge point 7d**: after T501, every lane of 7d is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 8a: Phase 8 opens; who drives (T2)

The census, the sections of Parts I, II, III, VII and Appendices G, H, then T2: drives, initial values per drive, arrays of carriers element by element, the `Digital` family to 0.

```
starts: T328
T328 -> T329
T328 -> T330
T328 -> T331
T328 -> T332
T328 -> T333
T328 -> T334
T328 -> T335
T329 -> T336
T330 -> T336
T331 -> T336
T332 -> T336
T333 -> T336
T334 -> T336
T335 -> T336
T336 -> T337
T336 -> T338
T337 -> T339
T339 -> T340
T339 -> T341
T339 -> T342
T338 -> T343
T341 -> T343
T342 -> T343
T340 -> T343
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-8.md | T328 | — |
| spec text: part_i_values.md | T329 | T328 |
| spec text: part_ii_carriers.md | T330 | T328 |
| spec text: part_iii_structure.md | T331 | T328 |
| spec text: part_vii_stdlib.md | T332 | T328 |
| spec text: appendix_g_scope.md | T333 | T328 |
| spec text: appendix_h_library.md | T334 | T328 |
| spec text: part_viii_host.md | T335 | T328 |
| front end: checker | T336, T341 | T329, T330, T331, T332, T333, T334, T335, T339 |
| front end: elaboration | T337, T338, T339, T342 | T336 |
| piperine-api | T340 | T339 |
| front end: refusal table | T343 | T338, T340, T341, T342 |

**Merge point 8a**: after T343, every lane of 8a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 8b: `where` is the one check form (F2)

The `where` of a signal at every commit and at elaboration, at every host `set`; `Option::expect` removed with its Book listings.

```
starts: T344, T349
T336 -> T344
T344 -> T345
T345 -> T346
T346 -> T347
T347 -> T348
T342 -> T349
T344 -> T350
T350 -> T351
T350 -> T352
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: syntax | T344 | — |
| front end: checker | T345 | T344 |
| piperine-transpile | T346 | T345 |
| front end: elaboration | T347, T349 | T346 |
| piperine-api | T348 | T347 |
| std | T350 | T344 |
| the Book | T351 | T350 |
| root tests and examples | T352 | T350 |

**Merge point 8b**: after T352, every lane of 8b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 8c: Fixed point is a library (F3)

`SFix` and `UFix` in `std::values`, written in MSL, and the buck's PID rewritten bit for bit.

```
starts: T353
T344 -> T353
T353 -> T354
T354 -> T355
T355 -> T356
T356 -> T357
T343 -> T358
T348 -> T358
T349 -> T358
T351 -> T358
T352 -> T358
T357 -> T358
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| std | T353, T354, T355, T356 | — |
| root tests and examples | T357 | T356 |
| front-end tests and ledgers | T358 | T357 |

**Merge point 8c**: after T358, every lane of 8c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 9a: Phase 9 opens; warnings

The census, Part VI and Appendices A and B, then one warning channel: a severity, `Wppnn`, `--deny-warnings`, warnings as `sim` records, and the three new warnings.

```
starts: T359
T359 -> T360
T359 -> T361
T359 -> T362
T359 -> T363
T360 -> T364
T361 -> T364
T362 -> T364
T363 -> T364
T364 -> T365
T364 -> T366
T366 -> T367
T364 -> T368
T364 -> T369
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-9.md | T359 | — |
| spec text: part_vi_io.md | T360 | T359 |
| spec text: appendix_a_lexical.md | T361 | T359 |
| spec text: appendix_b_grammar.md | T362 | T359 |
| spec text: part_iii_structure.md | T363 | T359 |
| front end: syntax | T364 | T360, T361, T362, T363 |
| piperine-cli | T365 | T364 |
| piperine-solver | T366, T367 | T364 |
| front end: checker | T368, T369 | T364 |

**Merge point 9a**: after T369, every lane of 9a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 9b: The grammar is the boundary; `P` codes; messages

The lexer and parser fixes of CD-39 to CD-44, CD-97, CD-111; `P0001` only for a valid form not implemented; the messages of CD-82, CD-91, CD-93, CD-103, CD-108.

```
starts: T370, T373, T377
T359 -> T370
T370 -> T371
T371 -> T372
T359 -> T373
T373 -> T374
T373 -> T375
T373 -> T376
T364 -> T377
T373 -> T378
T373 -> T600
T373 -> T642
T373 -> T645
T373 -> T647
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: syntax | T370, T371, T372, T377 | — |
| front end: refusal table | T373 | — |
| front end: checker | T374, T375, T378, T600, T642, T645, T647 | T373 |
| front end: elaboration | T376 | T373 |

**Merge point 9b**: after T378, every lane of 9b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 9c: Streams are global; what a record carries

One stream table for the design, `E0605`, `E0607`, `--stream`, `sim`; `(t, n)` and the path in every record; the goldens re-pinned once.

```
starts: T379
T359 -> T379
T379 -> T380
T380 -> T381
T379 -> T382
T379 -> T383
T366 -> T383
T379 -> T384
T384 -> T385
T383 -> T385
T385 -> T386
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| piperine-ir | T379 | — |
| front end: checker | T380, T381 | T379 |
| piperine-cli | T382 | T379 |
| piperine-api | T383 | T379 |
| piperine-transpile | T384 | T379 |
| root tests and examples | T385 | T383, T384 |
| the Book | T386 | T385 |

**Merge point 9c**: after T386, every lane of 9c is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 9d: The refusal table's end state and the code guard

The `Item` family, the last `Value` rows, the guard that pins four rows; the code map held by the guard; the exceptions held by the spec.

```
starts: T387
T371 -> T387
T387 -> T388
T376 -> T388
T388 -> T389
T389 -> T390
T367 -> T390
T368 -> T390
T369 -> T390
T375 -> T390
T381 -> T390
T389 -> T391
T391 -> T392
T392 -> T393
T390 -> T393
T386 -> T393
T377 -> T393
T378 -> T393
T372 -> T393
T374 -> T393
T365 -> T393
T382 -> T393
T387 -> T598
T598 -> T393
T387 -> T717
T717 -> T393
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| front end: refusal table | T387 | — |
| front-end tests and ledgers | T388, T389, T390, T391, T392, T598, T717, T393 | T387 |

**Merge point 9d**: after T393, every lane of 9d is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 10a: Phase 10 opens; the instant and time

The census, Parts V and VIII and the ABI sections, then CORE-01: commit order, definitions before the first solve, the discrete side per sweep, landing on the tick, no `at` without time, stop-time rounding.

```
starts: T394
T394 -> T395
T394 -> T396
T394 -> T397
T395 -> T398
T396 -> T398
T397 -> T398
T395 -> T399
T396 -> T399
T397 -> T399
T399 -> T400
T395 -> T401
T396 -> T401
T397 -> T401
T399 -> T402
T401 -> T403
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-10.md | T394 | — |
| spec text: part_v_execution.md | T395 | T394 |
| spec text: part_viii_host.md | T396 | T394 |
| abi text: part_iii_code.md | T397 | T394 |
| piperine-transpile | T398 | T395, T396, T397 |
| piperine-solver | T399, T400, T401, T402, T403 | T395, T396, T397 |

**Merge point 10a**: after T403, every lane of 10a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 10b: Verdicts, host params, run keys, the ABI, the solvers

CORE-02 to CORE-05: `cover`, `clamp`, composite params, `set`, `ttol`/`dt_min`, `<stem>_`, device validation, the long form, `react`, known flags, `etol`, the floating `switch`, records of a sweep.

```
starts: T404, T405, T406, T407, T408, T409, T413, T414, T415
T394 -> T404
T394 -> T405
T394 -> T406
T394 -> T407
T394 -> T408
T397 -> T409
T409 -> T410
T409 -> T411
T409 -> T412
T394 -> T413
T394 -> T414
T400 -> T415
T398 -> T416
T402 -> T416
T403 -> T416
T404 -> T416
T405 -> T416
T406 -> T416
T407 -> T416
T408 -> T416
T410 -> T416
T411 -> T416
T412 -> T416
T413 -> T416
T414 -> T416
T415 -> T416
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| piperine-api | T404, T406, T407, T415 | — |
| piperine-transpile | T405 | — |
| piperine-project | T408 | — |
| piperine-abi | T409, T410, T411 | — |
| piperine-solver | T412, T413 | T409 |
| piperine-analog-solver | T414 | — |
| front-end tests and ledgers | T416 | T404, T405, T406, T407, T408, T410, T411, T412, T413, T414, T415 |

**Merge point 10b**: after T416, every lane of 10b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 11a: Proof: re-runs, twins, galleries, Part V

The four rows decided by a re-run, the `.cir` fixtures' twins by family, the buck's S1 and S1b, the galleries, the Part V rules, the old spec's probes.

```
starts: T417
T417 -> T418
T417 -> T419
T417 -> T420
T417 -> T421
T417 -> T422
T422 -> T423
T423 -> T424
T424 -> T425
T425 -> T426
T426 -> T427
T427 -> T428
T428 -> T429
T429 -> T430
T430 -> T431
T417 -> T432
T417 -> T433
T417 -> T434
T417 -> T435
T417 -> T436
T417 -> T437
T417 -> T438
T438 -> T439
T417 -> T440
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: phase-11.md | T417 | — |
| piperine-parity | T418, T419, T420, T421, T438, T439 | T417 |
| root tests and examples | T422, T423, T424, T425, T426, T427, T428, T429, T430, T431, T432 | T417 |
| spec text: appendix_d_gallery_analog.md | T433 | T417 |
| spec text: appendix_e_gallery_digital.md | T434 | T417 |
| spec text: appendix_f_gallery_mixed.md | T435 | T417 |
| piperine-solver | T436, T440 | T417 |
| piperine-api | T437 | T417 |

**Merge point 11a**: after T440, every lane of 11a is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 11b: Records and the Book

The last spec sections, the Book's prose decisions, the artifacts and the user's Book review, `GAPS.md`, `ROADMAP.md`, `STATE.md`, the compatibility ledger closed.

```
starts: T441, T442, T443
T417 -> T441
T417 -> T442
T417 -> T443
T441 -> T444
T442 -> T444
T443 -> T444
T441 -> T445
T442 -> T445
T443 -> T445
T441 -> T446
T442 -> T446
T443 -> T446
T446 -> T447
T447 -> T448
T448 -> T449
T449 -> T485
T485 -> T450
T450 -> T451
T445 -> T452
T444 -> T452
T452 -> T453
T453 -> T454
T454 -> T455
T418 -> T456
T419 -> T456
T420 -> T456
T421 -> T456
T431 -> T456
T432 -> T456
T433 -> T456
T434 -> T456
T435 -> T456
T436 -> T456
T437 -> T456
T439 -> T456
T440 -> T456
T451 -> T456
T455 -> T456
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| spec text: appendix_c_implementation.md | T441 | — |
| spec text: appendix_g_scope.md | T442 | — |
| spec text: appendix_i_spice.md | T443 | — |
| front-end tests and ledgers | T444, T445, T454, T456 | T441, T442, T443, T451, T453, T455 |
| the Book | T446, T447, T448, T449, T485, T450, T451 | T441, T442, T443 |
| repository records | T452 | T444, T445 |
| records: STATE.md | T453 | T452 |
| records: summary.md | T455 | T454 |

**Merge point 11b**: after T456, every lane of 11b is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 12: Fable simplification review

An independent Fable pass over the feature's whole diff and the amended spec, with the adversarial instructions the model was refined with: simplicity and elegance, fewer exceptions, every construct as types plus capabilities, no special case and no deferral. Its findings become fix tasks of this phase.

```
starts: T457
T457 -> T458
T457 -> T538
T457 -> T560
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: simplification-review.md | T457, T458, T538, T560 | — |

**Merge point 12**: after T458, T538 and T560, every lane of 12 is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 13: Fable correctness and bug review

An independent Fable pass for correctness and bugs over the feature's diff; its findings become fix tasks of this phase.

```
starts: T459
T459 -> T460
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: correctness-review.md | T459, T460 | — |

**Merge point 13**: after T460, every lane of 13 is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

### Phase 14: Final verification

The full gate once, `check_proofs.py`, the Verifier, merge on the user's word.

```
starts: T461
T461 -> T462
```

| Lane | Tasks, in order | Waits for (other lanes of this sub-phase) |
| --- | --- | --- |
| records: proofs.md | T461 | — |
| records: verification.md | T462 | T461 |

**Merge point 14**: after T462, every lane of 14 is merged into `feature/spec-closure`, the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `forms.rs`, `unswept_count.txt`, `compat_ledger.tsv`) reconciled row by row, and the sub-phase's `Run` lines pass on the merge.

---

## Task Breakdown

### Phase 0a: Ground

#### T1: Re-take the ground

**What**: On the branch head, check that every `Run` line of this file names a target `cargo test --no-run` builds, that every path the design cites at `main` c4cb78069 still exists, and record the baseline: the commit, the build clean, the refusal table (522 rows, 496 `Unswept`), the code owners, the green targets, the count of tests per target.
**Where**: `.specs/features/spec-closure/baseline.md`
**Depends on**: None
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every `Run` line builds with `--no-run` (listed in baseline.md)
- [x] `the_unswept_count_only_shrinks` passes (`lang-refusals`) and baseline.md records 496
- [x] baseline.md lists the test count of every target named by a `Run` line

**Tests**: the existing guards: `crates/piperine-language/tests/refusals.rs`
**Gate**: Build; Run lang-refusals
**Commit**: `docs(specs): spec-closure baseline at the branch head`

---

#### T2: The refusal ledger

**What**: Write one row per variant of `refusal/forms.rs` (522): family, variant, sub-family of the design's refusal map, outcome (implemented, a code, deleted, re-owned), the phase that empties it. The twenty-one rows no sub-family pattern names are listed with the outcome of design item D-1 (see the table under Checks). A test reads the ledger against `ALL` and checks each family's sum (212, 99, 70, 41, 31, 24, 24, 11, 10).
**Where**: `crates/piperine-language/tests/support/refusal_ledger.tsv`
**Depends on**: T1
**Requirement**: REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C327 (REF-10 AC 4): `ref10_ac4_task_breakdown_enumerate_outcome_rows_no_sub` passes (`lang-refusals`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes
- [x] `the_ledger_sums_match_the_families` passes

**Tests**: integration: `crates/piperine-language/tests/refusals.rs`
**Gate**: Build; Run lang-refusals
**Commit**: `test(lang): the refusal ledger of spec-closure`

---

#### T3: D-3: the code of a late `ttol` or `etol` of `cross`

**What**: Read the `cross` rules of §13 and the lowering at `src/elaboration/digital/events.rs:367`; propose the row of T1 for the `ttol` and `etol` of `cross` (`#[stage(param)]`) and its code, and record the proposal in the decision log (`~/Git/piperine-decisoes.md`) for the user. The draft of Part IV (T8) writes the row with the proposed code.
**Where**: `.specs/features/spec-closure/amendment/d3-cross-tolerances.md`
**Depends on**: T1
**Requirement**: POS-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] the proposal names one free code, checked free by `codes::every_spec_code_is_raised_or_owned` (`lang-spec`) at the head

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): d-3, the stage and code of the cross tolerances`

---

### Phase 0b: The amendment, drafted

#### T4: Draft the amendment: The principles and the tables

**What**: Write the amendment of The principles and the tables as the sections will read in `docs/spec/` (or `docs/abi/`): P1 to P5 (52 statements, P1.16 to P1.18 included), T1 (24 rows, the D-3 row included), T2 (7 rows), T3, the thirteen exceptions each with the section that will state it, the eleven grammar items and fourteen definitions, the code map; the one-line settlements of D-6 (`Out` inferred, `E0181`), D-9, D-10 (an operator is the path form `Add::add(a, b)`), D-16 to D-18. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/principles.md`
**Depends on**: T3
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in The principles and the tables has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, the principles and the tables`

---

#### T5: Draft the amendment: Part I

**What**: Write the amendment of Part I as the sections will read in `docs/spec/` (or `docs/abi/`): §1.1 resolution (`u8::MAX`), §1.2 and §3.9 (lengths over const generics), §1.2.12, §1.3.7, §1.4.4, §1.4.5 (`As`), §1.5.1 to §1.5.5, §1.5.12, §1.5.23, §1.8.14 (`?`), §3 rules 0, 6, 7, 10, the class table, §3.1.3 to §3.1.9, §3.2.2 to §3.2.16 (one argument rule over `Omittable` and `Lift`), §3.3.4, §3.4.2, §3.4.8, §3.6.4 (H18: `<stem>_`), §3.6.10, §3.7.6 to §3.7.8, `const fn` leaving §1.2.9, §1.4.7, §1.5.11, §3.1.5, §3.1.6, §3.9.3, §3.9.4; rows `E0125`, `E0131`, `E0162`, `E0164`, `E0171`, `E0182`, `E0185`, `E0188`, `E0189`. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_i_values.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part I has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part i`

---

#### T6: Draft the amendment: Part II

**What**: Write the amendment of Part II as the sections will read in `docs/spec/` (or `docs/abi/`): §4 rule 11, §5.2 (drives by T2, §5.2.7, §5.2.12), §7 production (SC-10) and rules 9, 10, the per-method "applies to" lists (`part_ii_carriers.md:211`, `:295`, `:351`, `:353`, `:433`), `gnd` (`:410`, `:435`); rows `E0211`, `E0223`, `E0224`, `E0230`, `E0231`, `E0264`, `E0338`, `E0457`. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_ii_carriers.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part II has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part ii`

---

#### T7: Draft the amendment: Part III

**What**: Write the amendment of Part III as the sections will read in `docs/spec/` (or `docs/abi/`): §8 rule 6 (SC-11), §8.1.1, §8.1.2, §8.1.7, §8.1.17, §8.2.5 and its restatements, §8.2.7 (generated arrays), §8.2.10 (T2), §8.2.12, §8.2.14, §8.3 (an instance with a value input is named, SM-11), §8.3.4, §8.3.5, §8.3.6 (the row of `last_accepted`), §8.3.7, §8.3.12 (hoisting leaves the normative text), §8.3.14, §8.4.1, §8.4.4, §8.4.6, §8.6.2 to §8.6.11; rows `E0304`, `E0311`, `E0318`, `E0336`, `E0342`, `E0343`, `E0353`, `E0361`, `E0380`, `E0382`. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_iii_structure.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part III has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part iii`

---

#### T8: Draft the amendment: Part IV

**What**: Write the amendment of Part IV as the sections will read in `docs/spec/` (or `docs/abi/`): §13 rules 1, 2, 4, 8, 9, 11, 14 and the definition of an event position (A1, D-16), §14 rule 1, the "Allowed in" column, rules 3 to 5 and 9, §14.2.1, §14.2.3 (the tangent rule replaces the list of forms), §14.6, §14.7, the inputs of `noise` and `convolve`, a new §14.15 `last_accepted`, the `cross` tolerance row of D-3; rows `E0440`, `E0441`, `E0442`, `E0443`, `E0450`, `E0452`, `E0458`, `E0459`. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_iv_behavior.md`
**Depends on**: T4, T3
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part IV has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part iv`

---

#### T9: Draft the amendment: Part V

**What**: Write the amendment of Part V as the sections will read in `docs/spec/` (or `docs/abi/`): §15 steps 2 and 3, §15.1's trace and `index.md` §0.5 row 11 in the solve-then-react order (SC-1), §16, §17.3 (`etol`, CD-104), the tick rounding T2 to T4, `E0502` naming the instance, the statement and the instant. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_v_execution.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part V has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part v`

---

#### T10: Draft the amendment: Part VI

**What**: Write the amendment of Part VI as the sections will read in `docs/spec/` (or `docs/abi/`): §19 resolution (SC-7), rules 2, 4 and 15 (D-12), streams global, `(t, n)` and the path in a record, §21 rules 1 to 3 (the anonymous component `<module>#[<k>]`, D-4) and rule 5 (named `let`s, D-14), §22.9, `include_str` (`part_vi_io.md:168`); rows `E0601`, `E0602`, `E0603`, `E0605`, `E0606`, `E0607`, `E0610`, `E0611`; the warning table (`W0101`, `W0301`, `W0501`). Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_vi_io.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part VI has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part vi`

---

#### T11: Draft the amendment: Part VII

**What**: Write the amendment of Part VII as the sections will read in `docs/spec/` (or `docs/abi/`): CD-106 to CD-110, SC-15 to SC-17, `part_vii_stdlib.md:2518`, `SFix` and `UFix` in `std::values`, `last_accepted` in `std::core`. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_vii_stdlib.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part VII has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part vii`

---

#### T12: Draft the amendment: Part VIII

**What**: Write the amendment of Part VIII as the sections will read in `docs/spec/` (or `docs/abi/`): The table (CD-105, SC-4), §23 run keys `ttol` and `dt_min`, a `set` re-checks every `where` it reaches (`E0802`), the code of a refused `set` of a param of an elaboration-value type (D-15), the top `in` port order (D-11). Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/part_viii_host.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Part VIII has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, part viii`

---

#### T13: Draft the amendment: Appendix A

**What**: Write the amendment of Appendix A as the sections will read in `docs/spec/` (or `docs/abi/`): The contextual keywords (`gnd`), rule 8, the lexer rules of CD-39 to CD-43, A.4 (attribute forms, `stage`, `TableRow` derivable), A.6 (CD-96), SC-14, SC-19 to SC-21, SC-27. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/appendix_a_lexical.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Appendix A has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, appendix a`

---

#### T14: Draft the amendment: Appendix B

**What**: Write the amendment of Appendix B as the sections will read in `docs/spec/` (or `docs/abi/`): B.2.1 to B.2.3 become the print of T1, `extern "intrinsic" trait`, `#[stage]` on an item and a parameter, the type form `T?` with `x as T?` read as `(x as T)?`, the parser rules of CD-44, CD-97, CD-111, `const fn` leaves the grammar. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/appendix_b_grammar.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Appendix B has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, appendix b`

---

#### T15: Draft the amendment: Appendix C

**What**: Write the amendment of Appendix C as the sections will read in `docs/spec/` (or `docs/abi/`): C.1.1 ("an implementation may inline" becomes a note), C.2 (the three limits: steps, specialisations, instance depth; `E0106`, `E0341`), the three exposures of EVAL-09, C.2.1 rows (CD-119), SC-8, X2, C.2.3 per item. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/appendix_c_implementation.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Appendix C has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, appendix c`

---

#### T16: Draft the amendment: Appendix G

**What**: Write the amendment of Appendix G as the sections will read in `docs/spec/` (or `docs/abi/`): SC-5, G.67 and G.68 closed, G1 and G2 recorded with the answers, G.38 per item, the twelve bare `VAMS x.y` citations naming the LRM edition. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/appendix_g_scope.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Appendix G has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, appendix g`

---

#### T17: Draft the amendment: Appendix H

**What**: Write the amendment of Appendix H as the sections will read in `docs/spec/` (or `docs/abi/`): The derivative column (every `f64` method, `%` and `rem_euclid` included), H.4 (`Option` in MSL, `expect` leaves), H.6 (float `%`), H.8 rule 8 (CD-95), H.10 (rule 5 reversed, the operator traits, `LogicalOr`, `LogicalAnd`, `Try`, `ControlFlow`, `Omittable`, `Lift`), every method typed by its signature, the surveyed methods of open question 11, `:191`, `:256`. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/appendix_h_library.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Appendix H has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, appendix h`

---

#### T18: Draft the amendment: Appendices D, E, F and I

**What**: Write the amendment of Appendices D, E, F and I as the sections will read in `docs/spec/` (or `docs/abi/`): SC-22, SC-24, SC-25 in the galleries; F.3's `analog for Dram1T1C` (SC-23); Appendix I's rows for D6 and D7 as scope. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/galleries.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in Appendices D, E, F and I has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, appendices d, e, f and i`

---

#### T19: Draft the amendment: The index

**What**: Write the amendment of The index as the sections will read in `docs/spec/` (or `docs/abi/`): §0.3 defines the `Pnnnn` codes (`P0001` valid and not implemented, `P0004` a failed invariant), SC-6, §0.5 row 11 (SC-1), SC-28 to SC-30. Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/index.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in The index has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, the index`

---

#### T20: Draft the amendment: The ABI document

**What**: Write the amendment of The ABI document as the sections will read in `docs/spec/` (or `docs/abi/`): CD-112 to CD-117, CD-140, Part I's text leaf of a record field and the layout of an enum without `Repr` as a record field, §2.5 (the long form), §5.3, §7.1, §9.2 (commit sites in source order), §10, §13, `analysis(Static)` read as `is_static()`, the term kind of `last_accepted` and its Annex C row (D-19). Each changed sentence cites the requirement or decision it states.
**Where**: `.specs/features/spec-closure/amendment/abi.md`
**Depends on**: T4
**Requirement**: 
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every section of the design's amendment plan that falls in The ABI document has its text in the draft (the review, T21, lists none missing)

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment draft, the abi document`

---

#### T21: Review the amendment as one text

**What**: A reader who wrote none of the drafts (Opus) reads the drafts against spec.md and design.md: every principle, row of T1 and T2, code-map row, exception and item D-1 to D-19 is stated once, in the file the amendment plan names, and no two drafts disagree. Each finding goes to `review.md` and is closed by an edit of the draft it names, in this task's commit.
**Where**: `.specs/features/spec-closure/amendment/review.md`
**Depends on**: T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20
**Requirement**: 
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] review.md lists every finding with the edit that closed it and no finding open

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T21 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): spec-closure amendment reviewed`

---

### Phase 0c: Text-only entries, landed

#### T22: Owners of the codes written before their code

**What**: Check the nine re-owned rows (`E0123`, `E0124`, `E0371` to `E0374` by `foreign-models`; `E0807` to `E0809` by `gradients`) and that `E0803` and `E0806` need no row (already in Part VIII and raised by the api). The rows of the new codes (`E0106`, `E0164`, `E0189`, `E0231`, `E0444`, `E0459`, `E0607`, `W0101`, `W0301`, `W0501`) are NOT written here: `codes::every_owned_code_names_its_owner_and_construct` requires the code to be in `docs/spec` first, so each landing task of 0c (T23 to T39) writes the owner row of every code it introduces, in the same commit as the code's table row (amended 2026-12-11 by the orchestrator after T22's run showed the order could not pass).
**Where**: `crates/piperine-language/tests/support/code_owners.tsv`
**Depends on**: T21
**Requirement**: CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_owned_code_names_its_owner_and_construct` passes
- [x] `codes::no_owned_code_is_raised` passes

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): owners of the codes spec-closure writes first`

---

#### T23: Land phase 0's share of `index.md`

**What**: Move from the reviewed draft into `docs/spec/index.md`: §0.3 `Pnnnn` (DIAG-02 AC 1), SC-6, §0.5 row 11 (SC-1). (SC-28 to SC-30 moved by T21 to the drafts of Parts IV, V, VIII and Appendix C, which T27, T28, T31 and T34 land.) Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/index.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of index`

---

#### T24: Land phase 0's share of `part_i_values.md`

**What**: Landed in `docs/spec/part_i_values.md`: §3.6.10, §3.2.12 (a bare field after a named one is `E0142`, the parser's code), and `await` beside `async` in §1 rule 2 and the `E0101` row. Held back from phase 0 to the task that changes the code: §3.6.4 and the `E0171` row to T408 (H18), §3.1.9 and the retirement of `E0132` and `E0134` to T166 (CD-82), the `E0164` row to T154, §1.2.3 and §1.2.4 to T112 and T244, §3.9.5 to T244 (lengths over const generics, SM-06), §1.5.12 to T71 (SM-12). Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/part_i_values.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part i values`

---

#### T25: Land phase 0's share of `part_ii_carriers.md`

**What**: Move from the reviewed draft into `docs/spec/part_ii_carriers.md`: §7 production (SC-10). Codes a section introduces before their code get a row of `code_owners.tsv` (T22). Also landed by the phase 0 fix, round 3, because both are true of today's code (`nature_rules.rs` connects discrete natures by identity and continuous ones by quantity names; `analog.rs` raises `E0243` for `inflow()` off a port): the statements of exception 2 in §4 rule 13 and of exception 9 in §6 rule 5 (EXC-01).
**Where**: `docs/spec/part_ii_carriers.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part ii carriers`

---

#### T26: Land phase 0's share of `part_iii_structure.md`

**What**: Landed in `docs/spec/part_iii_structure.md`: §8 rule 6 (SC-11), §8.3.2 (the result is a named value read many times, SM-02, whose code T48 to T50 is on the branch) and the code `E0353` in §8.3.5. Held back from phase 0 to the task that changes the code: §8.3's paragraph on an instance with a value input to T57 (SM-11), §8.3.5 and §8.3.6 on `last_accepted` to T103 (SM-18). The T1 rows "bound param value" and "initial value" are phase 5's. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part iii structure`

---

#### T27: Land phase 0's share of `part_iv_behavior.md`

**What**: Landed in `docs/spec/part_iv_behavior.md`: §14.7.2a (the result of a `limit` is a named value read many times, one limiting site, `ddx` through it, SM-02, whose code T48 to T50 is on the branch), §14.4.6 (SC-30) and the Verilog-AMS citations. Held back from phase 0 to the task that changes the code: §14.7.5's clause that a `limit` result read in a reaction is `x` and no error to T274, §14.2.3 (the tangent rule) to T94 and its `E0459` row to T85, the noise density of §14.8.1 to T59, §14.14.12 to T60, §14.15 and its row of the §14 table to T106. Codes a section introduces before their code get a row of `code_owners.tsv` (T22). The citation of `multiplicity` in Part III §8.3 reads §22.2.2, as §14.4.6's does (SC-30).
**Where**: `docs/spec/part_iv_behavior.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part iv behavior`

---

#### T28: Land phase 0's share of `part_v_execution.md`

**What**: Move from the reviewed draft into `docs/spec/part_v_execution.md`: §15.1's trace in the solve-then-react order (SC-1). Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/part_v_execution.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part v execution`

---

#### T29: Land phase 0's share of `part_vi_io.md`

**What**: Landed in `docs/spec/part_vi_io.md`: the retirement of the §19 Resolution that restated `finish` (SC-7). Held back from phase 0 to the task that changes the code: rules 2, 4 and 14 of §19 to T383 and rule 15 with the intro sentence to T366 (D-12), §21 rule 5 and the row "operating-point variables" to T53 (SM-03, D-14). Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/part_vi_io.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part vi io`

---

#### T30: Land phase 0's share of `part_vii_stdlib.md`

**What**: Move from the reviewed draft into `docs/spec/part_vii_stdlib.md`: CD-106 to CD-110, SC-15 to SC-17. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/part_vii_stdlib.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part vii stdlib`

---

#### T31: Land phase 0's share of `part_viii_host.md`

**What**: Move from the reviewed draft into `docs/spec/part_viii_host.md`: the table (CD-105, SC-4). Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/part_viii_host.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of part viii host`

---

#### T32: Land phase 0's share of `appendix_a_lexical.md`

**What**: Move from the reviewed draft into `docs/spec/appendix_a_lexical.md`: A.6 (CD-96), SC-14, SC-19, SC-20, SC-21, SC-27. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/appendix_a_lexical.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix a lexical`

---

#### T33: Land phase 0's share of `appendix_b_grammar.md`

**What**: Move from the reviewed draft into `docs/spec/appendix_b_grammar.md`: the SC rows of B among SC-14 to SC-27. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/appendix_b_grammar.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix b grammar`

---

#### T34: Land phase 0's share of `appendix_c_implementation.md`

**What**: Move from the reviewed draft into `docs/spec/appendix_c_implementation.md`: SC-8, X2, the C.2.1 rows of CD-119. Held back from phase 0 to the task that changes the code: the C.1.2 row "`let` and value inputs" (an instance with its own path, fused or not by the plan) to T56, so five of the six rows that said "gap (G.6)" run. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/appendix_c_implementation.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix c implementation`

---

#### T35: Land phase 0's share of `appendix_g_scope.md`

**What**: Landed in `docs/spec/appendix_g_scope.md`: SC-5 (G.21 Closed, G.38 retitled, G.72 Closed, the Verilog-AMS edition) with G.67 and G.68 left Open. Held back from phase 0 to the task that changes the code: G.67 closed to T154 and G.68 closed to T303, G.38's paragraph "Per item, what runs" to T444. Codes a section introduces before their code get a row of `code_owners.tsv` (T22). Held back as well (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the D3 row (`gnd` a contextual keyword) to T124, D9 to T361, the Where of G.73 and D13 (B.2.3) to T206, the `Logic<N>` and `Resolve` sentence of G.72 to T120.
**Where**: `docs/spec/appendix_g_scope.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix g scope`

---

#### T36: Land phase 0's share of `appendix_h_library.md`

**What**: Landed in `docs/spec/appendix_h_library.md`: H.8 rule 8 (CD-95). Held back from phase 0 to the task that changes the code: the derivative column to T84 and H.6 rule 11 (float `%`) to T94. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/appendix_h_library.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix h library`

---

#### T37: Land phase 0's share of `appendix_d_gallery_analog.md`

**What**: Move from the reviewed draft into `docs/spec/appendix_d_gallery_analog.md`: SC-22, SC-24, SC-25 where they fall in D. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/appendix_d_gallery_analog.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix d gallery analog`

---

#### T38: Land phase 0's share of `appendix_e_gallery_digital.md`

**What**: Move from the reviewed draft into `docs/spec/appendix_e_gallery_digital.md`: SC-22, SC-24, SC-25 where they fall in E. Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/appendix_e_gallery_digital.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix e gallery digital`

---

#### T39: Land phase 0's share of `appendix_f_gallery_mixed.md`

**What**: Move from the reviewed draft into `docs/spec/appendix_f_gallery_mixed.md`: SC-22, SC-24, SC-25 where they fall in F (F.3 waits for phase 11). Codes a section introduces before their code get a row of `code_owners.tsv` (T22).
**Where**: `docs/spec/appendix_f_gallery_mixed.md`
**Depends on**: T21, T22
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `structure::every_internal_link_of_the_specification_names_a_heading_that_exists` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/` (`codes`, `structure`)
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): spec-closure phase 0 text of appendix f gallery mixed`

---

#### T40: Land the ABI text of Part I

**What**: Land the ABI text of Part I that the contract of today states. The text leaf of a record field and the layout of an enum without `Repr` as a record field (`TEXT` among the leaves, §1.7) are held back from phase 0 to T285, which adds the leaf to `piperine-abi`; no sentence of CD-112 to CD-117 or CD-140 falls in Part I, so nothing lands in `docs/abi/part_i_packaging.md`.
**Where**: `docs/abi/part_i_packaging.md`
**Depends on**: T21
**Requirement**: TEXT-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `every_cited_abi_section_exists` passes (`guards-documentation`)
- [x] `every_link_of_the_abi_specification_resolves` passes (`guards-documentation`)

**Tests**: the ABI document's guards: `crates/piperine-repository-guards/tests/documentation/`
**Gate**: Build; Run guards-documentation
**Commit**: `docs(abi): the text leaf and the decided entries of part i`

---

#### T41: Land the ABI text of Parts II and III

**What**: Move into `docs/abi/part_ii_tables.md` and `docs/abi/part_iii_code.md` the sentences the contract of today states: the first-field encoding of the session nets (the bullets of CD-117), CD-112's rule on the message of §8.1.4 and CD-140, and `analysis(Static)` read as `is_static()` wherever the ABI writes it. Held back from phase 0 to the task that changes the code: CD-79 to T410, CD-98 to T412, CD-4 to T398, CD-24, CD-113, CD-115 and CD-116 to T409.
**Where**: `docs/abi/part_ii_tables.md`
**Depends on**: T21
**Requirement**: TEXT-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `every_cited_abi_section_exists` passes (`guards-documentation`)
- [x] `the_abi_specification_builds_to_one_page` passes (`guards-documentation`)

**Tests**: the ABI document's guards: `crates/piperine-repository-guards/tests/documentation/`
**Gate**: Build; Run guards-documentation
**Commit**: `docs(abi): the decided entries of the tables`

---

#### T42: Land the term kind of `last_accepted` (D-19)

**What**: Hold the term kind of `last_accepted` (D-19): nothing lands in `docs/abi/` here. Its text (the `LAST_ACCEPTED` operator, §6.1.2, the row of the term histories in Annex C and the sentence of Annex D) is held back from phase 0 to T104, the last task that changes the code of the term (T104 is withdrawn: the text landed with T98, T99 and T100, and §6.1.2 rule 4 is held for `gradients`).
**Where**: `docs/abi/annex_c_runtime_areas.md`
**Depends on**: T21
**Requirement**: SM-18
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `every_file_of_the_abi_specification_is_in_its_index` passes (`guards-documentation`)
- [x] `every_cited_abi_section_exists` passes (`guards-documentation`)

**Tests**: the ABI document's guards: `crates/piperine-repository-guards/tests/documentation/`
**Gate**: Build; Run guards-documentation
**Commit**: `docs(abi): the term history of last_accepted`

---

### Phase 0d: Guards over the texts

#### T43: Hold each text decision to its sentence

**What**: A ledger row per text decision of TEXT-01 (SC-5 to SC-8, SC-11, SC-14 to SC-17, SC-19 to SC-22, SC-24, SC-25, SC-27 to SC-30, CD-95, CD-96, CD-105 to CD-110, CD-119): the file, the anchor and the sentence that states it; a test finds each sentence under its anchor and no contradicting sentence the row lists.
**Where**: `crates/piperine-language/tests/support/text_decisions.tsv`
**Depends on**: T23, T24, T25, T26, T27, T28, T29, T30, T31, T32, T33, T34, T35, T36, T37, T38, T39
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C355 (TEXT-01 AC 1): `text_decisions::text01_ac1_feature_merges_docs_spec_state_text_decisions` passes (`lang-spec`)

**Tests**: the specification's guards: `crates/piperine-language/tests/spec_structure/text_decisions.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): every text decision is a sentence of the spec`

---

#### T44: Check every complete example of the spec

**What**: Mark the complete programs of `docs/spec/` (a fence attribute the guard reads) and check each with the front end of the branch; an example that needs a later phase stays unmarked until that phase's move task marks it, and T445 marks the rest.
**Where**: `crates/piperine-language/tests/spec_structure/complete_examples.rs`
**Depends on**: T23, T24, T25, T26, T27, T28, T29, T30, T31, T32, T33, T34, T35, T36, T37, T38, T39
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C356 (TEXT-01 AC 2): `complete_examples::text01_ac2_run_piperine_check_over_example_spec_marked` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/complete_examples.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): every complete example of the spec checks`

---

#### T45: `is_static()` in the ABI document

**What**: A guard that `docs/abi/` writes `is_static()` and never `analysis(Static)`, beside the existing citation guard.
**Where**: `crates/piperine-repository-guards/tests/documentation/main.rs`
**Depends on**: T41
**Requirement**: TEXT-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C357 (TEXT-02 AC 1): `text02_ac1_feature_merges_docs_abi_state_cd_112` passes (`guards-documentation`)
- [x] `every_cited_abi_section_exists` passes

**Tests**: integration: `crates/piperine-repository-guards/tests/documentation/main.rs`
**Gate**: Build; Run guards-documentation
**Commit**: `test(guards): the abi document reads is_static`

---

#### T46: The compatibility ledger

**What**: One row per row of the four tables of "Changes to programs accepted today" and per program of "Not a change": the row's text, the phase that changes it, the test that pins it (empty until that phase). A test checks that every filled row names a test that exists in the tree; T454 adds that none is empty.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T1
**Requirement**: COMPAT-01, COMPAT-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] `compatibility::the_ledger_has_a_row_per_row_of_the_spec` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): the compatibility ledger of spec-closure`

---

### Phase 0e: Amendment A4, written out and reviewed

#### T463: Amendment A4 written out as the sections will read

**What**: Write, as section 11 of `amendment/a4-devices-and-instances.md`, every sentence, table row and error row of its sections 4 and 9.6 as `docs/spec/` will read it: one entry per row of the A4 table of `compat/draft-receivers.md`, each with its *Lands in* line and the task that receives it; Part II §4 and `std::carriers` in full (section 9.2), §8.1.4 with the sentence of M3, the constants table, §8.5.3, §22.13's rules. Nothing here touches `docs/`. (Amendment A4 was decided after phase 0 closed; this is its phase-0 work.)
**Where**: `.specs/features/spec-closure/amendment/a4-devices-and-instances.md`
**Depends on**: T21
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every row of the A4 table of `compat/draft-receivers.md` has its entry in section 11, and section 11 has no entry without a row

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T464 judges the text
**Gate**: Build
**Commit**: `docs(specs): amendment a4 written out as spec text`

---

#### T464: Review amendment A4's text

**What**: A reader who wrote none of section 11 (Opus) reads it against spec.md (CALL-06, CALL-07, ELAB-12, ELAB-13, NAME-14 to NAME-16, SM-19 to SM-22, INST-01) and design.md ("Amendment A4"), and against the other drafts of `amendment/`: no entry contradicts a draft that phase 0 reviewed, each "value input" those drafts still say is named with the A4 entry that rewords it, and the exception list reads twelve. Each finding goes to `review.md` and is closed by an edit of the draft it names, in this task's commit.
**Where**: `.specs/features/spec-closure/amendment/review.md`
**Depends on**: T463
**Requirement**: 
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] review.md lists every finding on amendment A4 with the edit that closed it and no finding open

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T464 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): amendment a4 text reviewed`

---

#### T486: Decision A4.7 written out as the sections will read

**What**: Write, as section 14 of `amendment/a4-devices-and-instances.md`, every sentence, table row and error row that decision A4.7 (the draft's section 12: a value has no memory) changes, as `docs/spec/` will read it: one entry per row of the A4.7 table of `compat/draft-receivers.md`, each with its *Lands in* line and the task that receives it. Part II §5.3 and §6 (rule 2 and the new rule of the explicit node); Part IV §13 (`cross` over a carrier), the §14 table, §14.5 (`ddt`), §14.6 (`delay`), §14.7 and §18 (`limit`), §14.9, §14.14 (`convolve`), §14.15 (`last_accepted`); Part VII §22.2 (`Charge`, `Flux`, `Tracked`, `charge`, `flux`, `above`, `absdelta`, `last_crossing`) and §22.8 (the six declarations); Appendix B.2.1 (T1) and Appendix C; Part IV §12 (a reaction reads `ddt` of a carrier) and Part V §17.3 (the default `etol`). It settles the signatures where an optional second carrier precedes other parameters, and names the code a `cross` gets where an edge of a discrete carrier is refused. It withdraws the row of `potential_rate` from the entry 11.38 of section 11 and the sentence of 11.26 that CALL-07 AC 4 replaced. Nothing here touches `docs/`.
**Where**: `.specs/features/spec-closure/amendment/a4-devices-and-instances.md`
**Depends on**: T464
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every row of the A4.7 table of `compat/draft-receivers.md` has its entry in section 14, and section 14 has no entry without a row

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T487 judges the text
**Gate**: Build
**Commit**: `docs(specs): amendment a4, a value has no memory, as spec text`

---
#### T487: Review the text of decision A4.7

**What**: A reader who wrote none of section 14 (Opus) reads it against spec.md (HIST-01, HIST-02, SM-18, SM-19, CALL-07, CORE-05) and design.md ("A value has no memory; a carrier has"), against section 11 and against the other drafts of `amendment/`: no entry contradicts a draft that phase 0 or T464 reviewed, every sentence of those drafts that writes `ddt`, `delay`, `convolve`, `cross` or `limit` over an expression is named with the entry that rewords it, T1 still has one row per position, and the exception list reads twelve. Each finding goes to `review.md` and is closed by an edit of the draft it names, in this task's commit.
**Where**: `.specs/features/spec-closure/amendment/review.md`
**Depends on**: T486
**Requirement**: 
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] review.md lists every finding on decision A4.7 with the edit that closed it and no finding open

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); T487 judges the text against the design
**Gate**: Build
**Commit**: `docs(specs): amendment a4, a value has no memory, reviewed`

---
### Phase 1a: Device needs: results, metadata, solver

#### T47: Phase 1 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-1.md`
**Depends on**: T23, T24, T25, T26, T27, T28, T29, T30, T31, T32, T33, T34, T35, T36, T37, T38, T39, T40, T41, T42, T45, T43, T44, T46, T2
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] compat/phase-1.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 1 census`

---

#### T48: SM-02: a result is a named value in the IR

**What**: Remove the check that a `limit` or `ac_stim` site is used by one expression (`model/check/code.rs:221`); `Ir::check` accepts a body that reads one result from two expressions. (Corrected by the phase 1a verification, V-3: the check counted distinct nodes of one site, never parents, so it stays as "a site is one expression"; one node with many parents checks clean.)
**Where**: `crates/piperine-ir/src/model/check/code.rs`
**Depends on**: T47
**Requirement**: SM-02
**Touches**: IR; the transpiler's targets run
**Executor**: Opus

**Done when**:

- [x] `check::a_result_read_by_two_expressions_has_two_parents` passes (`ir-model`; T778 amends the rule of this task)
- [x] `cargo test -p piperine-transpile` passes (R-6: no other code leaned on the check)

**Tests**: unit: `crates/piperine-ir/tests/model/check.rs`
**Gate**: Build; Run ir-model
**Commit**: `fix(ir): a result is a named value read many times`

---

#### T49: SM-02: two reads of one instance's result

**What**: Elaboration binds the result of an instance once and every read of it in the placer names that binding. (§0.5 row 7 of `index.md`, first named here, lands with T234: its "every read in one context" is the named value of a body `let`, P5.4, phase 6.)
**Where**: `crates/piperine-language/src/elaboration/analog/results.rs`
**Depends on**: T48
**Requirement**: SM-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C4 (SM-02 AC 2): `named_results::sm02_ac2_result_one_instance_read_two_expressions_placer` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/named_results.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): one binding for the result of an instance`

---

#### T50: SM-02: `ddx` through a `limit` is transparent

**What**: The differentiator takes `limit` as transparent (the leaf rule of §14.2.3); `ddx(e, p)` of an `e` that reads a `limit` gives the derivative and no `P0004`.
**Where**: `crates/piperine-ir/src/differentiate.rs`
**Depends on**: T49
**Requirement**: SM-02
**Touches**: IR (the differentiator)
**Rework**: the rule stays; phase 2 rewrites the file around it
**Executor**: Sonnet

**Done when**:

- [x] C3 (SM-02 AC 1): `named_results::sm02_ac1_ddx_e_p_taken_e_reads_result` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/named_results.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `fix(ir): ddx reads a limit as transparent`

---

#### T51: SM-03: the named `let`s of a body in the IR

**What**: The IR carries, per instance, the named `let`s at the top level of the body and of the `analog` block whose type has `Repr`: one entry per name with its last binding; an `analog` `let` that shadows a param, port, signal or body `let` is not listed (D-14).
**Where**: `crates/piperine-ir/src/model/observables.rs`
**Depends on**: T47
**Requirement**: SM-03
**Touches**: IR
**Executor**: Sonnet

**Done when**:

- [x] C7 (SM-03 AC 3): `observables::sm03_ac3_analog_let_has_name_param_port_signal` passes (`ir-model`)
- [x] C8 (SM-03 AC 4): `observables::sm03_ac4_one_block_binds_name_twice_metadata_list` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/observables.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): the named lets of a body as observables`

---

#### T52: SM-03: elaboration fills the observable `let`s

**What**: Elaboration records each top-level named `let` of a body and of an `analog` block into the table of T51, with its value expression at the accepted solution.
**Where**: `crates/piperine-language/src/elaboration/analog/observables.rs`
**Depends on**: T51
**Requirement**: SM-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `observables::a_top_level_let_of_the_analog_block_is_listed` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/observables.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): the named lets of a body reach the ir`

---

#### T53: SM-03: the host reads an operating-point variable by path

**What**: `Session` resolves `Top.g.id` to an observable `let` and gives its value at the accepted solution as a table column and in a record; a nested or elaboration-value `let` is `E0801`. (Amended 2026-12-11 by the orchestrator: lane X found no chain carries a named `let` past the IR, so this task builds the whole path: `piperine-plan` declares one operating-point variable per `Observable` (in `plan/authored.rs`); `piperine-transpile` prints the function that writes the let's value at an accepted solution (the observable writer); `piperine-solver` exposes the stored bytes to the host (in `watch.rs`); `piperine-api` resolves the path.) Lands the text of Part VI §21 rule 5 (the named `let`s the host observes; a nested one is `E0801`) and the row "operating-point variables" of its table (SM-03, D-14; draft `amendment/part_vi_io.md`), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) the `let` case of the §21 `E0801` paragraph (draft `amendment/part_vi_io.md`).
**Where**: `crates/piperine-api/src/session/observables.rs`
**Depends on**: T52
**Requirement**: SM-03
**Touches**: plan, transpile, solver, host (api)
**Executor**: Opus

**Done when**:

- [x] C5 (SM-03 AC 1): `operating_point_lets::sm03_ac1_host_names_top_g_id_id_named` passes (`api-session`)
- [x] C6 (SM-03 AC 2): `operating_point_lets::sm03_ac2_path_names_let_nested_block_let_elaboration` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/operating_point_lets.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(api): read an operating-point variable by path`

---

#### T54: SM-03: `--print` names an operating-point variable

**What**: `piperine run --print Top.g.id` prints the value at each accepted solution, through the session of T53.
**Where**: `crates/piperine-cli/src/run.rs`
**Depends on**: T53
**Requirement**: SM-03
**Touches**: host (cli)
**Executor**: Sonnet

**Done when**:

- [x] `run::print_names_an_operating_point_let` passes (`cli-commands`)

**Tests**: integration: `crates/piperine-cli/tests/commands/run.rs`
**Gate**: Build; Run cli-commands
**Commit**: `feat(cli): print an operating-point variable`

---

#### T55: SM-07: a param's derivative through a convolution term

**What**: The analog solver assembles the derivative of a param through an instance with a `CONVOLUTION` term (`device/assembly.rs:767` refuses it naming L102 today).
**Where**: `crates/piperine-analog-solver/src/device/assembly.rs`
**Depends on**: T47
**Requirement**: SM-07
**Touches**: SOLVER (analog)
**Executor**: Opus

**Done when**:

- [x] C16 (SM-07 AC 1): `convolve::sm07_ac1_sens_asks_derivative_param_through_instance_convolution` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/convolve.rs` (finite difference under `ToleranceContract`)
**Gate**: Build; Run parity-behavior
**Commit**: `feat(analog): the sensitivity of a param through a convolution`

---

#### T56: SM-11: an instance with a value input keeps its path when fused

**What**: A placement of a module with a value input gets an instance with its own path in the IR (today elaboration hoists it with no body and no instance, `elaboration/structure/hoist.rs`, so `i(v1)` is `E0801`), and `FusionPlan` keeps that path and the instance's branch currents in the metadata whatever it fuses (D-20); no `E0801` for them. (Amended 2026-12-11 by the orchestrator: T56 as first written assumed the instance existed at fusion; lane Y's probe showed it is hoisted away, so the elaboration change is part of this task. Phase 7's hoisting rules build on it.) Lands the text of the Appendix C.1.2 row "`let` and value inputs" (an instance with its own path whose result is a named value, read any number of times with the same value; fused or not by the plan; draft `amendment/appendix_c_implementation.md`), held back from phase 0, and the C.1.2 paragraph then counts six rows of six.
**Where**: `crates/piperine-language/src/elaboration/structure/hoist.rs`, `crates/piperine-plan/src/fusion/` (the metadata the plan keeps)
**Depends on**: T47, T52
**Requirement**: SM-11
**Touches**: plan
**Rework**: amendment A4: the fixture places today's `VoltageSource`, a device with a value input; T518 (phase 3b) re-pins its source to the waveform template. The rule itself is final for an operator bound by a `let` (SM-11 AC 2); the test stays
**Executor**: Opus

**Done when**:

- [x] C24 (SM-11 AC 2): `fusion_names::sm11_ac2_keep_path_branch_currents_instance_value_input` passes (`plan-circuit`)

**Tests**: unit: `crates/piperine-plan/tests/circuit/fusion_names.rs`
**Gate**: Build; Run plan-circuit
**Commit**: `feat(plan): a fused value-input instance keeps its names`

---

#### T57: SM-11: the host reads, sweeps and names it

**What**: The host reads `i(v1)`, sweeps `v1.dc` in a `dc` analysis and names `v1` as the input of a transfer, for `let v1 = VoltageSource { dc: Some(1.0) }(a, gnd, None);`. Lands the text of Part III §8.3's paragraph that a placement is an instance and that an instance with a value input is named like any other (SM-11, D-20; draft `amendment/part_iii_structure.md`), held back from phase 0.
**Where**: `crates/piperine-api/src/session/instances.rs`
**Depends on**: T56
**Requirement**: SM-11
**Touches**: host (api)
**Rework**: amendment A4: `VoltageSource { dc: Some(1.0) }(a, gnd, None)` is the signature of `main`; T518 (phase 3b) re-pins the fixture to `VoltageSource(a, gnd) { dc: Some(1.0) }` (SM-20 AC 2) and keeps this test green
**Executor**: Sonnet

**Done when**:

- [x] C23 (SM-11 AC 1): `value_input_instances::sm11_ac1_let_voltage_source_dc_some_1_0` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/value_input_instances.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(api): an instance with a value input is read like any`

---

### Phase 1b: Device needs on today's lowering

#### T58: SM-01: a `noise` density calls a `fn` and reads a `let`

**What**: Lower the `psd` of a `noise` in the scope of its block (`analog/noise.rs:35`): a call of a `fn`, a read of a `let` that calls one.
**Where**: `crates/piperine-language/src/elaboration/analog/noise.rs`
**Depends on**: T47
**Requirement**: SM-01
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] `noise_density::a_density_that_calls_a_fn_equals_the_inline_density` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/noise_density.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): a noise density in the scope of its block`

---

#### T59: SM-01: `if let` and `multiplicity()` in a `noise` density

**What**: The density binds an `Option` with `if let` and reads `multiplicity()`, on today's pair lowering of `Option`; every design of SM-01 compiles with no `rustc` error and no `P0001`. Lands the text of Part IV §14.8.1 (any expression of its type is legal in a `noise` density; draft `amendment/part_iv_behavior.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/analog/noise_options.rs`
**Depends on**: T58
**Requirement**: SM-01
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C1 (SM-01 AC 1): `noise_density::sm01_ac1_psd_noise_calls_fn_reads_let_calls` passes (`parity-behavior`)
- [x] C2 (SM-01 AC 2): `noise_density::sm01_ac2_compile_design_ac_1_without_rustc_error` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/noise_density.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): option bindings and multiplicity in a noise density`

---

#### T60: SM-08: a closure or an `Option` in a `convolve` input

**What**: Lower the input `x` and the `steady` of a `convolve` in the scope of the block (`analog/convolutions.rs:71` and its two siblings): a closure call, an `Option` binding. Lands the text of Part IV §14.14.12 (a closure or an `Option` in the input and the `steady`, and the sensitivity of a param through a convolution that T55 assembles; draft `amendment/part_iv_behavior.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/analog/convolutions.rs`
**Depends on**: T47, T55
**Requirement**: SM-08
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C17 (SM-08 AC 1): `convolve::sm08_ac1_a_closure_or_an_option_in_the_input_and_the_steady_gain_runs_as_the_inline_twin` passes (`parity-behavior`)

**Tests**: integration: `crates/piperine-parity/tests/source_behavior/convolve.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): closures and options in a convolve input`

---

#### T61: SM-08: `E0458` by the content stage

**What**: The checker reports `E0458` when the `second_integral`, the `steady` or the `response` of a `convolve` reads anything later than `analysis`, by what it reads rather than by its syntax.
**Where**: `crates/piperine-language/src/types/analog/convolve.rs`
**Depends on**: T60
**Requirement**: SM-08
**Touches**: front end
**Rework**: the reader of closures moves to the stage inference in phase 5
**Executor**: Sonnet

**Done when**:

- [x] C18 (SM-08 AC 2): `convolve::sm08_ac2_second_integral_steady_response_convolve_has_content` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/convolve.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): e0458 by what a convolve input reads`

---

#### T62: SM-04: an array param bound from a param or a body `let`

**What**: A placement binds an array param with a value that reads a param or a body `let` of the placer (`den: [1.0, r * c]`); elaboration fixes it at stage `param` on today's param lowering.
**Where**: `crates/piperine-language/src/elaboration/structure/params.rs`
**Depends on**: T47
**Requirement**: SM-04
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C9 (SM-04 AC 1): `bound_params::sm04_ac1_a_placement_that_binds_an_array_param_from_params_and_from_a_let_runs` passes (`parity-behavior`)

**Tests**: integration: `crates/piperine-parity/tests/source_behavior/bound_params.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): an array param bound from the placer's params`

---

#### T63: SM-04: a bound value later than `param`

**What**: The checker reports `E0321` for a bound param value that reads anything later than `param`, `E0323` when it is an `analysis`-stage function. Lands the text of Part III §8.1.19 (a bound value is an expression over the parent's params, constants and const generics; later than `param` is `E0321`, `E0323` for an `analysis`-stage function) from the reviewed amendment (draft `amendment/part_iii_structure.md`).
**Where**: `crates/piperine-language/src/types/module/bound_values.rs`
**Depends on**: T62
**Requirement**: SM-04
**Touches**: front end
**Rework**: the check becomes the T1 row in phase 5; the test stays
**Executor**: Sonnet

**Done when**:

- [x] C10 (SM-04 AC 2): `bound_values::sm04_ac2_bound_param_value_reads_anything_later_than` passes (`lang-types-modules`)

**Tests**: unit: `crates/piperine-language/tests/types_modules/bound_values.rs`
**Gate**: Build; Run lang-types-modules
**Commit**: `feat(lang): the stage of a bound param value`

---

#### T64: SM-09: an initial value by `match` over an enum param

**What**: An initial value that is a `match` over an enum param starts the carrier at the selected arm, on today's initial-value lowering.
**Where**: `crates/piperine-language/src/elaboration/digital/initial_values.rs`
**Depends on**: T47
**Requirement**: SM-09
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C19 (SM-09 AC 1): `initial_values::sm09_ac1_initial_value_carrier_match_over_enum_param` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/initial_values.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): an initial value chosen by an enum param`

---

#### T65: SM-09: an initial value in generation reads the loop variable and a param

**What**: Each element generated by a `for` starts at its own value when its initial value reads both the loop variable and a param. Lands the text of Part II §5.1.5's first two sentences (an initial value is an expression of stage at most `param`: params and constants, no carrier and no probe `E0210`, `E0323` for an `analysis`-stage read) from the reviewed amendment (draft `amendment/part_ii_carriers.md`).
**Where**: `crates/piperine-language/src/elaboration/structure/generation.rs`
**Depends on**: T64
**Requirement**: SM-09
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C20 (SM-09 AC 2): `generation::sm09_ac2_initial_value_written_generation_reads_both_loop` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/generation.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): generated initial values read params`

---

#### T66: SM-10: a flow probe read as a value in a value input

**What**: The checker accepts a flow probe read as a value in the argument of a value input (`2000.0 * i(vin, mid)`); the refusal row `FlowProbeReadAsValue` is deleted. (Amendment A4: the argument is an *operand* where the module has a result, and the check is final for it; it also serves a device that still lists a value type until T522, phase 3b.)
**Where**: `crates/piperine-language/src/types/analog/value_inputs.rs`
**Depends on**: T47
**Requirement**: SM-10, REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `value_inputs::a_flow_probe_in_a_value_input_checks` passes (`lang-types-analog`)
- [x] `every_refused_form_has_a_row` passes (`lang-refusals`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/value_inputs.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): a flow probe in a value input`

---

#### T67: SM-10: op, dc and transient of a flow-sensing source

**What**: Elaboration lowers the flow read of a value input into the placer's `analog` frame; `op`, `dc` and a transient give the closed form, for a user operator with a result (`scaled(2000.0 * i(vin, mid))`, the form SM-10 AC 1 states after amendment A4) and for `BehavioralVoltageSource { }(out, gnd, 2000.0 * i(vin, mid))` as `main` declares it.
**Where**: `crates/piperine-language/src/elaboration/analog/value_inputs.rs`
**Depends on**: T66
**Requirement**: SM-10
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay; amendment A4: the device form of the `BehavioralVoltageSource` fixture is pinned as `E0324` by T521 and T522 (phase 3b) and returns as the sensing closure of T481 (C392), the operator fixture is final
**Executor**: Sonnet

**Done when**:

- [x] C21 (SM-10 AC 1): `flow_inputs::sm10_ac1_value_input_placement_reads_flow_probe_behavior_voltage_source` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/flow_inputs.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): lower a flow read in a value input`

---

#### T68: SM-10: `ac` linearizes the sensed flow

**What**: In `ac` the expression of each fixture of T67 is linearized in the sensed flow; the small-signal gain equals the closed form. Lands the text of Part III §8.3.1 (a value input is a connection read where the instance reads it; a flow probe is a legal value input and `ac` linearizes the source in the sensed flow) from the reviewed amendment (draft `amendment/part_iii_structure.md`).
**Where**: `crates/piperine-language/src/elaboration/analog/value_input_partials.rs`
**Depends on**: T67
**Requirement**: SM-10
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay; amendment A4: the device form of the `BehavioralVoltageSource` fixture is pinned as `E0324` by T521 and T522 (phase 3b) and returns as the sensing closure of T481 (C392), the operator fixture is final, and T313 rewords §8.3.1 to "operand"
**Executor**: Sonnet

**Done when**:

- [x] C22 (SM-10 AC 2): `flow_inputs::sm10_ac2_ac_runs_the_design_source_linearized_in_the_flow` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/flow_inputs.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): the small-signal gain of a flow-sensing source`

---

#### T69: SM-12: an array carrier read in `analog`

**What**: The transpiler prints the element read `history[k]` of a `signal history: Bit<[f64; 4]>` in an `analog` block as Rust `rustc` accepts. The same read in the value of a named `let` the host reads by path (`let last = history[3];`, §21 rule 5) then gives its operating-point variable, which the host refuses with `P0001` today (GAPS H20: `BodyPlan::observable_reads_an_array` in `crates/piperine-plan/src/plan/observables.rs`).
**Where**: `crates/piperine-transpile/src/print/analog/carriers.rs`
**Depends on**: T47
**Requirement**: SM-12
**Touches**: TRANSPILER
**Executor**: Sonnet

**Done when**:

- [x] C25 (SM-12 AC 1): `carrier_elements::sm12_ac1_signal_history_bit_f64_4_read_history` passes (`transpile-analog`)

**Tests**: integration: `crates/piperine-transpile/tests/analog/carrier_elements.rs`
**Gate**: Build; Run transpile-analog
**Commit**: `fix(transpile): an element of an array carrier read in analog`

---

#### T70: SM-12: `out[k] = x;` is a place in a `fn`

**What**: The parser takes an element of a local array as the place of an assignment in a function body (§1.5.12); no `E0900`.
**Where**: `crates/piperine-language/src/msl/parser/statements.rs`
**Depends on**: T47
**Requirement**: SM-12
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `parser::an_element_of_a_local_is_a_place` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): an element of a local array is a place`

---

#### T71: SM-12: assign the element

**What**: Elaboration lowers the element assignment of T70 and the compiled design writes the element. Lands the text of Part I §1.5.12 (an element of a local array is a place; draft `amendment/part_i_values.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/value/assignments.rs`
**Depends on**: T70
**Requirement**: SM-12
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C26 (SM-12 AC 2): `element_assignment::sm12_ac2_out_k_x_written_in_a_fn_gives_the_element_values_when_run` passes (`parity-behavior`)

**Tests**: integration: `crates/piperine-parity/tests/source_behavior/element_assignment.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): lower an element assignment in a fn`

---

#### T72: SM-13: a `ddt` input under an `if` over a body `let`

**What**: The input of a `ddt` under an `if` whose condition or arms read a body `let` that calls a function or binds an `Option` is lowered as written; the result equals the inline expression.
**Where**: `crates/piperine-language/src/elaboration/analog/expansion.rs`
**Depends on**: T47
**Requirement**: SM-13
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C27 (SM-13 AC 1): `derivative::sm13_ac1_input_ddt_under_whose_condition_arms_read` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): a ddt input under an if over a body let`

---

#### T73: SM-14: `unwrap` with no guard

**What**: The runtime gains the call `unwrap` on an `Option` param or local with no guard; `None` in a run fails with `E0105` naming the instance and the time. Lands the text of Appendix H.4 rule 2 on `unwrap` (`E0104` at elaboration, `E0105` in a run naming the instance and the time, guard or not) from the reviewed amendment (draft `amendment/appendix_h_library.md`).
**Where**: `crates/piperine-transpile/src/runtime/option.rs`
**Depends on**: T47
**Requirement**: SM-14
**Touches**: TRANSPILER (runtime)
**Rework**: final with `Option` written in MSL in phase 6
**Executor**: Sonnet

**Done when**:

- [x] C28 (SM-14 AC 1): `option_unwrap::sm14_ac1_p_unwrap_called_option_param_local_no` passes (`transpile-analog`)
- [x] C29 (SM-14 AC 2): `option_unwrap::sm14_ac2_an_unwrap_of_a_local_that_holds_none_fails_the_run_with_e0105` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/option_unwrap.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(transpile): unwrap with no guard`

---

#### T74: SM-15: value forms in the argument of `at`

**What**: The argument of `at(..)` may hold a `let`, an `if` or a `match` over discrete values; `at` arms at its value and re-arms by §13 rule 4. Lands the text of Part IV §13 rule 4's closing paragraph (the argument of `at` is any `f64` expression: a `let`, an `if`, a `match` over discrete values; `at` is armed at its value and re-armed when what it reads changes), without the reference to rule 11, which lands with T205 from the reviewed amendment (draft `amendment/part_iv_behavior.md`).
**Where**: `crates/piperine-language/src/elaboration/digital/events.rs`
**Depends on**: T47
**Requirement**: SM-15
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C30 (SM-15 AC 1): `at_arguments::sm15_ac1_argument_holds_let_match_over_discrete_values` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/at_arguments.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): value forms in the argument of at`

---

#### T75: Close phase 1: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-1.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T50, T54, T55, T57, T59, T61, T63, T65, T68, T69, T71, T72, T73, T74
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 1 of spec-closure pinned`

---

### Phase 2a: `ddx`: the tangent rule in `piperine-ir`

#### T76: Phase 2 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-2.md`
**Depends on**: T75
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] compat/phase-2.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 2 census`

---

#### T77: Tangents by the shape of a value

**What**: `TangentShape`: the tangent of a struct, a tuple, an array, an enum and an `Option` has the shape of the value over its `f64` parts; the differentiator no longer refuses a function that returns no `f64`.
**Where**: `crates/piperine-ir/src/differentiate/shape.rs`
**Depends on**: T76
**Requirement**: EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Opus

**Done when**:

- [x] C177 (EVAL-08 AC 2): `tangents::eval08_ac2_e_reads_struct_tuple_array_enum_option` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): tangents by the shape of a value`

---

#### T78: Tangent statements beside each statement

**What**: A tangent statement beside each statement of a function: `while`, `loop`, `break`, `continue`, an early `return`, a pattern `let`, `if let`, a field or element assignment; the tangent is that of the computation as it ran.
**Where**: `crates/piperine-ir/src/differentiate/statements.rs`
**Depends on**: T77
**Requirement**: SM-05, EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Opus

**Done when**:

- [x] C11 (SM-05 AC 1): `tangents::sm05_ac1_ddx_taken_through_fn_whose_body_has` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs` (closed forms)
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): tangent statements for loops and early returns`

---

#### T79: One tangent function per instantiation

**What**: `TangentFunction`: a function called under `ddx` has one tangent function per instantiation, called once, returning the value with its tangent.
**Where**: `crates/piperine-ir/src/differentiate/functions.rs`
**Depends on**: T78
**Requirement**: EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Opus

**Done when**:

- [x] C178 (EVAL-08 AC 3): `tangents::eval08_ac3_function_called_under_ddx_call_tangent_function` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): tangent functions called once`

---

#### T80: The block frame of a leaf

**What**: The unit of differentiation is the statement prefix of the `analog` block, once per distinct leaf a `ddx` names, with the leaf rule of §14.2.3 unchanged (same branch 1, reversed −1, other probes and instances constant, `limit` transparent).
**Where**: `crates/piperine-ir/src/differentiate/frame.rs`
**Depends on**: T79
**Requirement**: EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Sonnet

**Done when**:

- [x] C176 (EVAL-08 AC 1): `tangents::eval08_ac1_compute_ddx_e_p_forward_tangent_residual` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): the block frame of a ddx leaf`

---

#### T81: Second order

**What**: `ddx` of a name that holds a `ddx` takes the tangent of the tangent statements and gives the second derivative.
**Where**: `crates/piperine-ir/src/differentiate/second_order.rs`
**Depends on**: T80
**Requirement**: EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Sonnet

**Done when**:

- [x] C179 (EVAL-08 AC 4): `tangents::eval08_ac4_ddx_applied_name_holds_ddx_give_second` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): the second derivative of a ddx`

---

#### T82: The tangent of a recursive function

**What**: A recursive function under `ddx` has a recursive tangent function; the differentiator no longer refuses recursion.
**Where**: `crates/piperine-ir/src/differentiate/recursion.rs`
**Depends on**: T79
**Requirement**: EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Sonnet

**Done when**:

- [x] `tangents::a_recursive_function_has_its_closed_form_derivative` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): tangents of recursive functions`

---

#### T83: A closure that captured an `f64`

**What**: The tangent flows through the environment of a closure: `let k = v(a) * 3.0; let f = |x: f64| x * k; ddx(f(2.0), v(a))` is 6 (open question 27).
**Where**: `crates/piperine-ir/src/differentiate/captures.rs`
**Depends on**: T79
**Requirement**: EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Sonnet

**Done when**:

- [x] `tangents::a_captured_f64_carries_its_tangent` passes (`ir-model`)
- [x] `derivative::ddx_through_a_captured_value_is_six` passes (`parity-behavior`)

**Tests**: unit and parity: `crates/piperine-ir/tests/model/tangents.rs`, `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run ir-model; Run parity-behavior
**Commit**: `feat(ir): tangents through closure environments`

---

#### T84: A derivative row for every `f64` method

**What**: Every `f64` method of Appendix H has a derivative row in the differentiator, `rem_euclid` included; a form with no row is a named error, never a silent 0. Lands the derivative column of Appendix H.2 with the sentence that introduces it (draft `amendment/appendix_h_library.md`), held back from phase 0.
**Where**: `crates/piperine-ir/src/differentiate/methods.rs`
**Depends on**: T79
**Requirement**: EVAL-08
**Touches**: IR (the differentiator)
**Executor**: Sonnet

**Done when**:

- [x] C183 (EVAL-08 AC 8): `tangents::eval08_ac8_give_f64_method_appendix_h_derivative_column` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs` (a test walks Appendix H's list)
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): a derivative row for every f64 method`

---

### Phase 2b: `ddx`: the language side, float `%`

#### T85: `E0459`: a tangent through a function pointer

**What**: Report `E0459` when an argument whose tangent is not identically zero passes through a call of a `fn` pointer under `ddx`; Lands the `E0459` row of the error table of Part IV (§14.2.3), with no row of `code_owners.tsv` and no entry of GAPS §10, because the code is raised in the same commit, held back from phase 0.
**Where**: `crates/piperine-language/src/types/analog/derivatives.rs`
**Depends on**: T79
**Requirement**: EVAL-08, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C180 (EVAL-08 AC 5): `derivatives::eval08_ac5_argument_tangent_not_identically_zero_passes_through` passes (`lang-types-analog`)
- [x] `codes::no_owned_code_is_raised` passes (`lang-spec`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/derivatives.rs`
**Gate**: Build; Run lang-types-analog; Run lang-spec
**Commit**: `feat(lang): e0459 for a tangent through a fn pointer`

---

#### T86: The flow of a branch with no potential contribution

**What**: Reading the flow of a branch with no potential contribution gives the sum of the module's flow contributions to it, a leaf that contributes 1 against itself under `ddx`; a contribution to that branch that reads its flow is `E0353`.
**Where**: `crates/piperine-language/src/elaboration/analog/branch_flows.rs`
**Depends on**: T80
**Requirement**: EVAL-08
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C181 (EVAL-08 AC 6): `branch_flows::eval08_ac6_flow_branch_no_potential_contribution_read_give` passes (`lang-elab-analog`)
- [x] C384 (edge case 8): `branch_flows::edge8_contribution_branch_reads_flow_branch_branch_has` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/branch_flows.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): the flow of a branch with no potential`

---

#### T87: `i(b, a)` of a potential branch declared `(a, b)`

**What**: The flow read in the reversed order of a potential branch's declaration is the negated flow.
**Where**: `crates/piperine-language/src/elaboration/analog/probes.rs`
**Depends on**: T86
**Requirement**: EVAL-08
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C182 (EVAL-08 AC 7): `branch_flows::eval08_ac7_i_b_reads_flow_potential_branch_declared` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/branch_flows.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `fix(lang): the reversed flow of a potential branch`

---

#### T88: `ddx` of a value input

**What**: Differentiating a value input differentiates the placer's expression (`G(v(a) * 5.0, a)` with `ddx(x, v(p))` in `G` is 5).
**Where**: `crates/piperine-language/src/elaboration/analog/value_input_partials.rs`
**Depends on**: T80
**Requirement**: EVAL-08
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C184 (EVAL-08 AC 9): `derivative::eval08_ac9_value_input_differentiated_differentiate_placer_s_expression` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): ddx of a value input`

---

#### T89: SM-05: a record written once per evaluation

**What**: A tangent function does not emit: a `fn` that emits a record under `ddx` writes it once per evaluation.
**Where**: `crates/piperine-ir/src/differentiate/effects.rs`
**Depends on**: T79
**Requirement**: SM-05
**Touches**: IR (the differentiator)
**Executor**: Sonnet

**Done when**:

- [x] C12 (SM-05 AC 2): `tangents::sm05_ac2_fn_emits_record_record_written_once_per` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `fix(ir): a tangent function writes no record`

---

#### T90: Today's inliners pass loops and returns to the differentiator

**What**: `analog/symbolic.rs`, `expansion.rs` and `partial.rs` pass loops, early returns and composite calls through to the differentiator instead of refusing them; the `Analog` rows `CallInsideDdx*` they emptied are deleted.
**Where**: `crates/piperine-language/src/elaboration/analog/symbolic.rs`
**Depends on**: T78, T83
**Requirement**: SM-05, REF-05
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] `derivative::ddx_through_a_fn_with_a_loop_is_the_closed_form` passes (`parity-behavior`)
- [x] `every_refused_form_has_a_row` passes (`lang-refusals`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run parity-behavior; Run lang-refusals
**Commit**: `feat(lang): pass composite calls to the differentiator`

---

#### T91: The tangent of an `Option` local

**What**: On today's pair lowering of `Option`, the tangent of an `Option` local is that of its payload.
**Where**: `crates/piperine-language/src/elaboration/analog/option_partials.rs`
**Depends on**: T90
**Requirement**: EVAL-08
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] `derivative::ddx_through_an_option_local_is_its_payloads` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `feat(lang): the tangent of an option local`

---

#### T92: SM-16: `%` on `f64` checks

**What**: The checker types `a % b` on two `f64` (no refusal); the lowering in `analog` and in a reaction prints Rust's truncated remainder.
**Where**: `crates/piperine-language/src/types/value/operators.rs`
**Depends on**: T76
**Requirement**: SM-16
**Touches**: front end
**Rework**: the operator becomes the trait call in phase 4; the test stays
**Executor**: Sonnet

**Done when**:

- [x] `operators::float_remainder_checks` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/operators.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): the remainder of two floats`

---

#### T93: SM-16: float `%` in a const context

**What**: The constant evaluator computes `a % b` on `f64` as the truncated remainder.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/operators.rs`
**Depends on**: T92
**Requirement**: SM-16
**Touches**: front end
**Rework**: the constant evaluator is deleted in phase 6; the test stays
**Executor**: Sonnet

**Done when**:

- [x] `fixes::float_remainder_folds_like_the_run` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `feat(lang): float remainder at elaboration`

---

#### T94: SM-16: the derivative of float `%`

**What**: The derivative rows of `%` and `rem_euclid`: `∂a − ∂b · trunc(a / b)`; SM-16's three positions agree. Lands the text of Part IV §14.2.3 (the tangent rule of the leaves, the shapes, the statements, the function, the unit and the one refusal, with the tangent of `a % b`, without the parenthesis on `last_accepted`, which lands with T103) and of Appendix H.2 rule 11 (float `%`; drafts `amendment/part_iv_behavior.md`, `amendment/appendix_h_library.md`), held back from phase 0.
**Where**: `crates/piperine-ir/src/differentiate/remainder.rs`
**Depends on**: T93, T84, T85, T88, T89, T91
**Requirement**: SM-16
**Touches**: IR (the differentiator)
**Executor**: Sonnet

**Done when**:

- [x] C31 (SM-16 AC 1): `fixes::sm16_ac1_b_computed_f64_analog_reaction_const_context` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `feat(ir): the derivative of a float remainder`

---

### Phase 2c: `last_accepted` (SM-18)

#### T95: `#[stage(S)]` on a `std` item

**What**: Parse `#[stage(S)]` on an item and keep it in the POM as written; the attribute table of A.4 gains `stage`.
**Where**: `crates/piperine-language/src/msl/parser/attributes.rs`
**Depends on**: T76
**Requirement**: SM-18, STAGE-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `parser::a_stage_attribute_parses_on_an_item` passes (`lang-msl`)
- [x] `tree::a_stage_attribute_is_kept_as_written` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`, `tests/pom/tree.rs`
**Gate**: Build; Run lang-msl; Run lang-pom
**Commit**: `feat(lang): parse the stage attribute`

---

#### T96: The checker reads a result stage from `#[stage]`

**What**: For an intrinsic declared with `#[stage(S)]`, the stage of its result is `S` (the classification by namespace stays for the others until phase 5).
**Where**: `crates/piperine-language/src/types/analog/stage_contract.rs`
**Depends on**: T95
**Requirement**: STAGE-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `analog::a_declared_stage_is_the_result_stage` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/analog.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): read an intrinsic's result stage from its declaration`

---

#### T97: Declare `last_accepted`

**What**: `std/core.msl` declares the intrinsic module `last_accepted(x: f64) -> f64?` with `#[stage(solve)]` on its result; its input admits at most `continuous`. Lands the text of Part VII §22.8's declaration of `last_accepted` in the listing of the core and of §22.8.5, and the two `last_accepted` rows that T123 leaves to it: the row of Entry 1 (the tables of sources and of the engine) and the row of Entry 2 (the Index), from the reviewed amendment (draft `amendment/part_vii_stdlib.md`).
**Where**: `crates/piperine-language/std/core.msl`
**Depends on**: T96
**Requirement**: SM-18
**Touches**: front end
**Rework**: amendment A4 (A4.7): `last_accepted` becomes the intrinsic function `last_accepted<N: Continuous>(a: N, b: N?) -> f64?` in T497, which owns C33; the `#[stage(solve)]` and the text of §22.8.5 stay
**Executor**: Sonnet

**Done when**:

- [x] `library::last_accepted_is_declared_in_std_core_with_its_stage` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the last_accepted module`

---

#### T98: The term kind in the ABI

**What**: `piperine-abi` gains the term kind of T42: one `f64` slot per instance (no presence flag: `None` is read from `ANALYSIS_TRANSIENT` and `EQUILIBRIUM`, ABI §6.1.2), beside the delay and convolution histories.
**Where**: `crates/piperine-abi/src/raw.rs`
**Depends on**: T76
**Requirement**: SM-18
**Touches**: ABI
**Executor**: Sonnet

**Done when**:

- [x] `layout::the_last_accepted_term_has_the_annex_c_layout` passes (`abi-contract`)
- [x] `specification_tables::every_term_kind_is_in_annex_c` passes (`abi-contract`)

**Tests**: unit: `crates/piperine-abi/tests/contract/layout.rs`
**Gate**: Build; Run abi-contract
**Commit**: `feat(abi): the last-accepted term kind`

---

#### T99: The analog solver keeps the accepted value

**What**: The analog solver updates the term at the acceptance of a solution only, as the term histories are; `None` before the first accepted point. Read first how TR-BDF2's internal stage and a rejected step reach the term histories (D-19).
**Where**: `crates/piperine-analog-solver/src/terms/last_accepted.rs`
**Depends on**: T98
**Requirement**: SM-18
**Touches**: SOLVER (analog: a new term kind)
**Executor**: Opus

**Done when**:

- [x] C35 (SM-18 AC 3): `last_accepted::sm18_ac3_transient_solves_time_point_n_1_last` passes (`solver-transient`)
- [x] C36 (SM-18 AC 4): `last_accepted::sm18_ac4_step_rejected_retried_integrator_takes_internal_tr` passes (`solver-transient`)

**Tests**: integration: `crates/piperine-solver/tests/transient/last_accepted.rs` (a rejected step, the TR stage)
**Gate**: Build; Run solver-transient
**Commit**: `feat(analog): the last-accepted term`

---

#### T100: `None` where no time precedes

**What**: The owner gives `None` in `op`, `dc`, `ac`, `noise`, `sens` and while a transient solves its operating point.
**Where**: `crates/piperine-solver/src/analyses/last_accepted.rs`
**Depends on**: T99
**Requirement**: SM-18
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [x] C34 (SM-18 AC 2): `last_accepted::sm18_ac2_analysis_has_no_time_op_dc_ac` passes (`solver-transient`)

**Tests**: integration: `crates/piperine-solver/tests/transient/last_accepted.rs`
**Gate**: Build; Run solver-transient
**Commit**: `feat(solver): last_accepted is none with no time`

---

#### T101: Lower a call of `last_accepted`

**What**: Elaboration lowers a placement of `last_accepted` to the term of T98; the plan reserves the slot.
**Where**: `crates/piperine-language/src/elaboration/analog/last_accepted.rs`
**Depends on**: T97, T98
**Requirement**: SM-18
**Touches**: front end
**Rework**: amendment A4 (A4.7): the placement becomes a call of a function over a carrier in T497; the term of T98 and the slot are final, and the test stays
**Executor**: Sonnet

**Done when**:

- [x] `analog::last_accepted_lowers_to_its_term` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/analog.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): lower last_accepted`

---

#### T102: Print the term read

**What**: The transpiler prints the read and the update of the last-accepted term in the device library.
**Where**: `crates/piperine-transpile/src/print/analog/terms.rs`
**Depends on**: T101
**Requirement**: SM-18
**Touches**: TRANSPILER
**Executor**: Sonnet

**Done when**:

- [x] `terms_function::last_accepted_prints_its_term` passes (`transpile-analog`)

**Tests**: integration: `crates/piperine-transpile/tests/analog/terms_function.rs`
**Gate**: Build; Run transpile-analog
**Commit**: `feat(transpile): the last-accepted term`

---

#### T103: Tangent 0, no direct dependence

**What**: A read of `last_accepted(x)` has tangent 0 against every leaf, and its result has no direct dependence on `x` (§8.3.5), so `let q = charge(last_accepted(q), ..);` is legal feedback. Lands the text of Part III §8.3.5 and §8.3.6 on `last_accepted` (the result has no direct dependence on `x`, the exception of the core list) and the parenthesis on `last_accepted(x)` in the leaves of Part IV §14.2.3 (draft `amendment/part_iii_structure.md`), held back from phase 0.
**Where**: `crates/piperine-ir/src/differentiate/stage_leaves.rs`
**Depends on**: T102, T80
**Requirement**: SM-18
**Touches**: IR (the differentiator)
**Rework**: amendment A4 (A4.7): the feedback fixture `let q = charge(last_accepted(q), ..);` is re-pinned by T497 to a charge signal that reads `last_accepted` of itself; the tangent rule and the test stay
**Executor**: Sonnet

**Done when**:

- [x] C37 (SM-18 AC 5): `last_accepted::sm18_ac5_ddx_taken_expression_reads_last_accepted_x` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/last_accepted.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(ir): a solve-stage read has no tangent`

---

#### T104: The sensitivity along a trajectory (withdrawn)

**What**: Withdrawn (the orchestrator's ruling of 2026-12-11 under the user's delegation, for the user's review). SM-18 AC 6 asks for the sensitivity of `last_accepted(x)` along a transient trajectory (§23.3), and the solver has no sensitivity along a trajectory: only the DC `sens` and the DC adjoint. That analysis is the `gradients` feature's (H8), which this feature's scope boundary puts outside it, so AC 6 moved to `gradients` (ROADMAP) and this task builds nothing. The text it was to land has landed with T98, T99 and T100 (the `LAST_ACCEPTED` operator, its row and its term of the equation, §6.1.2, the row of Annex C, the sentence of Annex D and the §7.1 sentence on `EQUILIBRIUM`), except §6.1.2 rule 4 (sensitivity), which is held for `gradients`.
**Where**: nothing
**Depends on**: T100
**Requirement**: SM-18
**Touches**: none
**Executor**: none

**Done when**:

- [x] withdrawn: no check; C38 left with SM-18 AC 6

**Tests**: review: no code layer (Test Coverage Matrix row "amendment draft"); withdrawn, it changes only the records under `.specs/`
**Gate**: Build
**Commit**: none: withdrawn (the withdrawal is the commit `docs(specs): move sm-18 ac 6 to gradients`)

---

#### T105: Where `last_accepted` may stand

**What**: A `linearized` input is `E0450`; a placement in a reaction body or a `fn` is `E0350`, by today's core-module checks.
**Where**: `crates/piperine-language/src/types/analog/analog.rs`
**Depends on**: T97
**Requirement**: SM-18
**Touches**: front end
**Rework**: the checks become T1 rows in phase 5; the test stays; amendment A4 (A4.7): the function of T497 places nothing, so the `E0350` half goes and T497 owns C39 (an `f64` is `E0187`)
**Executor**: Sonnet

**Done when**:

- [x] `analog::last_accepted_is_refused_where_a_core_module_is` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/analog.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the positions of last_accepted`

---

#### T106: The Meyer charge against ngspice

**What**: A `Mos1` Meyer gate charge `q = q₋ + (v − v₋)(c + c₋)/2` written with `last_accepted`, starting at `c · v` on `None`, matches ngspice (`mos1load.c` 778-822) in the `gate_charging` cell of `spice-models`' T68, under `ToleranceContract`. Lands the text of Part IV §14.15 and its row of the §14 table (draft `amendment/part_iv_behavior.md`), held back from phase 0.
**Where**: `crates/piperine-parity/tests/source_behavior/last_accepted.rs`
**Depends on**: T100, T103, T105
**Requirement**: SM-18
**Touches**: SOLVER (proof)
**Rework**: amendment A4 (A4.7): the Meyer source is written with a body `let` here and re-pinned by T500 to the charge and capacitance signals; the numbers and the test stay
**Executor**: Opus

**Done when**:

- [x] C40 (SM-18 AC 8): `last_accepted::sm18_ac8_mos1_s_meyer_charge_written_q_q` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/last_accepted.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `test(parity): the meyer charge with last_accepted`

---

#### T107: Close phase 2: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-2.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T81, T82, T85, T87, T88, T89, T91, T94, T106, T105
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 2 of spec-closure pinned`

---

### Phase 3: Lengths over const generics (SM-06), methods at elaboration (SM-17), the merge point

#### T108: Phase 3 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-3.md`
**Depends on**: T107
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] compat/phase-3.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 3 census`

---

#### T109: SM-06: a length over const generics at an instantiation

**What**: `IntegerFolder` (`types/value/lengths.rs:72`) folds a length that reads the const generics of an instantiation: `c: [f64; N * (N + 1) / 2]` at `N = 3` is 6.
**Where**: `crates/piperine-language/src/types/value/lengths.rs`
**Depends on**: T108
**Requirement**: SM-06
**Touches**: front end
**Rework**: `IntegerFolder` is deleted in phase 6; the test stays
**Executor**: Sonnet

**Done when**:

- [x] `generics::a_length_over_const_generics_folds_at_an_instantiation` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generics.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): fold lengths over const generics`

---

#### T110: SM-06: `E0180` naming both lengths

**What**: Placing the module of T109 with five values is `E0180` naming the declared and the given length.
**Where**: `crates/piperine-language/src/types/value/length_mismatch.rs`
**Depends on**: T109
**Requirement**: SM-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C14 (SM-06 AC 2): `generics::sm06_ac2_placement_ac_1_gives_five_values_report` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generics.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): name both lengths of a mismatch`

---

#### T111: SM-06: two lengths in a generic definition

**What**: Inside a generic definition two lengths are the same type only when they are the same expression token for token.
**Where**: `crates/piperine-language/src/types/generics/length_identity.rs`
**Depends on**: T109
**Requirement**: SM-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C15 (SM-06 AC 3): `generics::sm06_ac3_while_length_read_inside_generic_definition_hold` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generics.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): length identity in a generic definition`

---

#### T112: SM-06: elaborate a computed-length param

**What**: Elaboration lifts the refusal of a composite param of a computed length on today's param lowering; the module of T109 with six values runs. Lands the text of Part I §1.2.3 and §1.2.4 (a length over literals, constants, const generics and operators; two lengths are one type when they evaluate equal, or are the same expression in a generic definition), without the sentence on a length that depends on itself, which lands with T244, and §1.4.8's sentence that two lengths are compared token for token inside a generic definition (draft `amendment/part_i_values.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/structure/params.rs`
**Depends on**: T109
**Requirement**: SM-06
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"); the test stays
**Executor**: Sonnet

**Done when**:

- [x] C13 (SM-06 AC 1): `bound_params::sm06_ac1_module_const_generic_n_declares_c_f64` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/bound_params.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): elaborate a param of a computed length`

---

#### T113: SM-17: an `f64` method in a `const`

**What**: The constant evaluator calls a library function that calls an `f64` method (`.sin()`, `.ln()`) through the `Ieee754` path of the embedded runtime, bit for bit with a run.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/methods.rs`
**Depends on**: T108
**Requirement**: SM-17
**Touches**: front end
**Rework**: the constant evaluator is deleted in phase 6; the test stays
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_const_that_calls_sin_equals_the_run_bit_for_bit` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `feat(lang): f64 methods in a const`

---

#### T114: SM-17: an `f64` method in a bound param value

**What**: A bound param value of a placed module that calls such a function is evaluated at elaboration, bit for bit with the same call in a run.
**Where**: `crates/piperine-language/src/elaboration/structure/param_values.rs`
**Depends on**: T113
**Requirement**: SM-17
**Touches**: front end
**Rework**: replaced in phase 6; the test stays
**Executor**: Sonnet

**Done when**:

- [x] C32 (SM-17 AC 1): `fixes::sm17_ac1_value_bound_param_placed_module_const_calls` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `feat(lang): f64 methods in a bound param value`

---

#### T115: The eighteen `spice-models` fixtures

**What**: Run the fixtures of `spice-models`' "Needs from spec-closure" (SM-SC1 to SM-SC17, SM-SC21) from `~/Git/piperine-spice` against this branch's build; record each with its result. A fixture that fails reopens the task of its need.
**Where**: `.specs/features/spec-closure/merge-point.md`
**Depends on**: T110, T111, T112, T114
**Requirement**: SM-01, SM-18
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] merge-point.md lists the eighteen fixtures, each green, with the command that ran it

**Tests**: the fixtures of `spice-models` (cross-repository; listed in merge-point.md)
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): the spice-models fixtures run on spec-closure`

---

#### T116: Close phase 3: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-3.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T115
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 3 of spec-closure pinned`

---

#### T117: The merge point, on the user's word

**What**: Ask the user whether phases 0 to 3 merge to `main` now. On yes: the full gate of `CLAUDE.md` for phases 0 to 3 (its three stages once), merge, push, republish the Spec artifact. On no: record the answer. Either way merge-point.md records it.
**Where**: `.specs/features/spec-closure/merge-point.md`
**Depends on**: T116
**Requirement**: SM-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] merge-point.md records the user's words and, on yes, the three stages of the gate green and the merge commit

**Tests**: the full gate on yes (Gate Check Commands, "Feature")
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): the spec-closure merge point`

---

### Phase 3b: `E0324` ahead of phase 7: a device lists carriers

#### T510: Phase 3b census of programs that change

**What**: Run the suite at the start of the phase. From the rows of "Changes to programs accepted today" that this phase delivers, list every test of `main` whose outcome will change, with the row that changes it. Those rows are the value type in a port list (CALL-06) and the placements of the sources of `std::spice` (SM-19, SM-20); the rows of `compat_ledger.tsv` that give them phases 7a and 7c are re-phased to 3b. Also list:
- every module declared with no result that puts a value type in its port list: about 67 on f2f2b0c63, 4 of them in `std::spice` and the rest in the fixtures of piperine-language, piperine-parity, piperine-api, piperine-plan and piperine-ir, `docs/pom`, `docs/spec` and the Book's tests. Give each the form it takes (a param, a result, or left as written and pinned as `E0324`) and the task that rewrites it (T518 to T521).
- every placement of the four sources: about 114 on f2f2b0c63, 74 of them in the twins of `crates/piperine-parity/tests/spice`.

A test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code is written.
**Where**: `.specs/features/spec-closure/compat/phase-3b.md`
**Depends on**: T117
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] compat/phase-3b.md lists each changing test with its row, each declaration with its form and task, and each placement of a source with its task, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 3b census`

---

#### T511: The text of phase 3b: a module with no result lists carriers

**What**: Lands the text that `E0324` makes true, from the draft `amendment/a4-devices-and-instances.md`. This text was held back from phase 0 and moves here from T484:
- row 1: the comment of §8's `port` production.
- row 2: §8.1's intro and table, with the row "operand".
- row 3: §8.1.4. A module with no result is placed and lists carriers; a module with a result is called and takes operands.
- row 7: the row `E0324` of §8.1's errors.
- from row 8, only the sentences of §8.3's intro and §8.3.1 that give a module with no result a value input. These are the paragraph "An instance with a value input is named like any other" (SM-11) and the example `BehavioralVoltageSource { }(out, gnd, 2000.0 * i(vin, mid))`, which becomes the operator `scaled(2000.0 * i(vin, mid))` of SM-10 AC 1. The rest of row 8 stays with T313.

The row SM-11 of `text_decisions.tsv` that holds "An instance with a value input is named like any other" is reworded to the sentence this task lands; T313 rewords it to its final sentence. `E0324` is added to `code_owners.tsv`, owned by T522 until T522 raises it. The word "operand" in the other Parts stays with T484.

**Notes (what landed, what is held back)**: This task lands only the text that is level with the code at its end (the rule of phase 3b: spec text never ahead of code). Landed in `docs/spec/part_iii_structure.md`: the row `E0324` of §8.1's errors (row 7; a code a section introduces before its code gets a row of `code_owners.tsv`, T22), the SM-11 paragraph of §8.3's intro reworded to "An instance of a module with no result is named like any other" (the sentence of `text_decisions.tsv`; T313 rewords it to its final sentence), and the example of §8.3.1, which is now the operator `scaled(2000.0 * i(vin, mid))` (SM-10 AC 1, true on `main`). Held back to T522, which raises `E0324` (rows 1 to 3 of the draft, `compat/draft-receivers.md`): the comment of §8's `port` production, §8.1's intro and the row "operand, in a module with `-> T` only", and §8.1.4 (a module with no result is placed and lists carriers; a module with a result is called and takes operands). Each says that a device's list holds carriers only, which no code enforces before T522. `text_decisions.tsv` holds the two sentences of the table row and of §8.1.4 as rows held until T522.
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T510
**Requirement**: CALL-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `text_decisions::text01_ac1_feature_merges_docs_spec_state_text_decisions` passes (`lang-spec`)
- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the spec guards: `crates/piperine-language/tests/spec_structure/`
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): a module with no result lists carriers`

---

#### T512: `E0360` reads the const generics of the device

**What**: `first_differing_port` (`types/generics/module_bounds.rs:22`) compares a template's ports with the inputs of an `Fn` bound before it substitutes the device's own generics. So `Bv<const V: usize, F: Fn([Electrical; V]) -> f64>` at `V = 2` (written `Bv::<2, twice>`, or inferred from the connection), given `twice(nets: [Electrical; 2]) -> f64`, is `E0360` on f2f2b0c63 ("`[node of nature Electrical; 2]`, and `Fn` wants `[node of nature Electrical; V]`"). After this task the bound's inputs are read under the device's instantiation, by the same substitution SM-06 gives a length (T109). A template of another length (`[Electrical; 3]` at `V = 2`) stays `E0360` and names both lengths.
**Where**: `crates/piperine-language/src/types/generics/module_bounds.rs`
**Depends on**: T510
**Requirement**: SM-19
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `generic_modules::an_fn_bound_over_a_const_generic_reads_the_instantiation` passes (`lang-types-generics`)
- [x] `generic_modules::a_template_of_another_length_is_e0360_naming_both` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generic_modules.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `fix(lang): read the device's const generics in an fn bound`

---

#### T513: A type parameter's default types a template param

**What**: `VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p, n) { waveform: W = no_waveform {}; }`. A placement that neither writes nor infers `W` takes its default, and a param of type `W` takes the template default of that type. On f2f2b0c63 the param default is `E0180` ("expected `W`, found module `no_waveform`"). After this task, a placement that binds `waveform: ramp { slope: 2.0 }` infers `W = ramp`, and one that leaves it out places `no_waveform`. A default that does not satisfy the bound is `E0187`.
**Where**: `crates/piperine-language/src/types/module/templates.rs`
**Depends on**: T510
**Requirement**: SM-20
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `generic_modules::a_type_parameter_default_types_a_template_param_default` passes (`lang-types-generics`)
- [x] `generic_modules::a_default_that_breaks_its_bound_is_e0187` passes (`lang-types-generics`)
- [x] `generic_modules::a_placement_that_leaves_the_template_out_places_the_default` passes (`lang-elab-structure`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generic_modules.rs`; integration: `crates/piperine-language/tests/elab_structure/generic_modules.rs`
**Gate**: Build; Run lang-types-generics; Run lang-elab-structure
**Commit**: `feat(lang): a type parameter's default types a param`

---

#### T514: A trait constant that each impl gives

**What**: `pub trait Waveform { const GIVEN: bool; }`, with `impl Waveform for pulse { const GIVEN: bool = true; }`, is read as `W::GIVEN` in the `analog` block of a module generic over `W: Waveform`, and it folds to the impl's value at the instantiation (§3.7.1: "A constant may have a value, its default, or none"). An impl that leaves it out is `E0187` (§3.7's errors). On f2f2b0c63 the trait item is `P0001` "`const` without a value": `types/value/functions.rs:33` in the checker and `elaboration/constants/evaluator/names.rs:29` at elaboration. The ledger marks the rows `Value ConstWithoutValue` "unreachable" and `Constant ConstWithoutValue` "implemented", but a trait constant reaches both, so this task corrects the two rows.
**Where**: `crates/piperine-language/src/types/value/functions.rs`
**Depends on**: T510
**Requirement**: SM-20
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `traits::a_trait_constant_without_a_value_is_given_by_each_impl` passes (`lang-types-generics`)
- [x] `traits::an_impl_that_leaves_out_a_trait_constant_is_e0187` passes (`lang-types-generics`)
- [x] `generic_modules::a_trait_constant_folds_at_the_instantiation` passes (`lang-elab-structure`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/traits.rs`; integration: `crates/piperine-language/tests/elab_structure/generic_modules.rs`
**Gate**: Build; Run lang-types-generics; Run lang-elab-structure; Run lang-refusals
**Commit**: `feat(lang): a trait constant that each impl gives`

---

#### T515: `[a, b]` of nodes at an array port

**What**: An array expression whose elements are nodes, `[a, b]`, is an array of nodes. `Bv(y, gnd, [a, b])` connects `controls[0]` to `a` and `controls[1]` to `b`, element by element as an array signal connects, and infers `V = 2`. On f2f2b0c63 the checker refuses it, `P0001` "a `node of nature Electrical` inside an array" (`types/value/aggregate.rs:401`); the ledger marks that row `Value InsideArray` as unreachable, and this task corrects it. An element that is not a node of the port's nature is `E0180`. This task brings forward the part of T279 (ELAB-06) that passes an array of carriers written in place to a port; T279 keeps the other forms.
**Where**: `crates/piperine-language/src/types/value/aggregate.rs`
**Depends on**: T510
**Requirement**: SM-19, ELAB-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `carrier_arrays::an_array_expression_of_nodes_connects_an_array_port_element_by_element` passes (`lang-types-carriers`)
- [x] `carrier_arrays::an_element_of_another_nature_is_e0180` passes (`lang-types-carriers`)
- [x] `structure::an_array_of_nodes_written_in_place_fills_an_array_port` passes (`lang-elab-structure`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/carrier_arrays.rs`; integration: `crates/piperine-language/tests/elab_structure/structure.rs`
**Gate**: Build; Run lang-types-carriers; Run lang-elab-structure; Run lang-refusals
**Commit**: `feat(lang): an array of nodes written in place`

---

#### T516: An array port of nodes on a module with a result

**What**: Take a module with a result whose port is an array of nodes, `twice(nets: [Electrical; 2]) -> f64 { 2.0 * v(nets[0], nets[1]) }`, placed in an `analog` block or by a device's call through `F: Fn([Electrical; V]) -> f64`. It reads `nets[k]` as the node connected at `k`. On f2f2b0c63 elaboration refuses `nets[0]`, "an index of a value that is no array of nodes" (`elaboration/analog/blocks.rs:458`), because the hoisting of a module with a result (`elaboration/structure/hoist.rs`) maps scalar ports only. After this task the hoisted body maps each element, and the index folds as in the placer (CV-26). `v`, `i`, `ddt` and the partials of the body read through the elements, and `op`, `dc`, `ac` and a transient give the closed form. The ledger row `Analog IndexOfValueThatIsNoArray` keeps its phase 6 outcome for the indexes that remain misuse. Risk: T310 replaces the hoisting with instances, and the two tasks edit the same file, so this task's tests are final and T310 keeps them green.
**Where**: `crates/piperine-language/src/elaboration/structure/hoist.rs`
**Depends on**: T510
**Requirement**: SM-19
**Touches**: front end
**Rework**: T310 replaces the hoisting with instances; the tests stay
**Executor**: Opus

**Done when**:

- [x] `instances::a_module_with_a_result_reads_an_array_port_of_nodes` passes (`lang-elab-structure`)
- [x] `device_templates::an_array_port_law_called_by_a_device_gives_the_closed_form` passes (`parity-behavior`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/instances.rs`; parity: `crates/piperine-parity/tests/source_behavior/device_templates.rs`
**Gate**: Build; Run lang-elab-structure; Run parity-behavior
**Commit**: `feat(lang): an array port of nodes on an operator`

---

#### T517: An operand of a composite value type

**What**: Give a module with a result an operand of a struct, tuple or array value type: `module law(nets: [Electrical; 1], environment: BehavioralEnvironment) -> f64`, bound by the device's call `value(controls, BehavioralEnvironment { time: now(), temper: .., hertz: freq() })`, whose body reads the fields. SM-19 AC 1's `F: Fn([Electrical; V], BehavioralEnvironment) -> f64` needs this. On f2f2b0c63 `port_type` (`types/carrier/carrier.rs:148`) admits scalars, enums and `Option` and refuses the rest, `P0001` "value input port of type `struct ..`" (`Digital ValueInputPortOfType`, phase 8). CALL-06 AC 2 names value types, not scalars, so one rule admits every value type as an operand. Under `E0324` the row now concerns operands only, and its outcome is updated for this phase.
**Where**: `crates/piperine-language/src/types/carrier/carrier.rs`
**Depends on**: T510
**Requirement**: SM-19, CALL-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `results::a_module_with_a_result_takes_a_struct_operand` passes (`lang-types-modules`)
- [x] `instances::a_struct_operand_reads_its_fields_in_the_placed_body` passes (`lang-elab-structure`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: unit: `crates/piperine-language/tests/types_modules/results.rs`; integration: `crates/piperine-language/tests/elab_structure/instances.rs`
**Gate**: Build; Run lang-types-modules; Run lang-elab-structure; Run lang-refusals
**Commit**: `feat(lang): an operand of a composite value type`

---

#### T518: The independent sources take a waveform template

**What**: This is the work of T482, which is removed, moved ahead of phase 7. In `std/spice/source/voltage_source.msl` and `current_source.msl`, `VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p: Electrical, n: Electrical) { waveform: W = no_waveform {}; .. }` keeps `dc`, `acmag`, `acphase` and `m` as before, and `CurrentSource` is written the same way.

`std/spice/source/waveform.msl` declares `Waveform { const GIVEN: bool; }`. `no_waveform` implements it with `false`; `pulse`, `sine`, `exponential`, `piecewise_linear`, `frequency_modulated`, `amplitude_modulated`, `transient_random` and `transient_noise` implement it with `true`. The source places its waveform in `analog` and falls back to `dc` when `W::GIVEN` is false; every value of `main` stays the same.

Every placement of the two sources is rewritten once, in the files T510 lists: the twins of `crates/piperine-parity/tests/spice`, `crates/piperine-api/tests/session`, `crates/piperine-plan/tests/circuit`, `crates/piperine-language/tests/std`, and the fixtures copied under `.specs/features/spec-closure/merge-point/`. Two examples:
- `VoltageSource { dc: Some(1.0) }(a, gnd, None)` becomes `VoltageSource(a, gnd) { dc: Some(1.0) }`.
- `CurrentSource {}(a, gnd, pulse { .. }())` becomes `CurrentSource(a, gnd) { waveform: pulse { .. } }`.

SM-11's fixtures (T56, T57) are re-pinned once. A transient with a `pulse` template equals, sample for sample, the result pinned from `main`. The row of `compat_ledger.tsv` for the sources' placements gets its test for these two sources, and Appendix I is regenerated. Lands the text of §22.13 rule 15 (a waveform is a template param, draft row 24) and of Appendix I.5's independent sources (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/spice/source/voltage_source.msl`
**Depends on**: T513, T514
**Requirement**: SM-20
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C395 (SM-20 AC 1): `library::sm20_ac1_declare_voltagesource_currentsource_two_ports_template_param` passes (`lang-std`)
- [x] C396 (SM-20 AC 2): `value_input_instances::sm20_ac2_let_v1_voltagesource_a_gnd_dc_some` passes (`api-session`)
- [x] C397 (SM-20 AC 3): `waveform_templates::sm20_ac3_waveform_pulse_template_equals_main_sample_sample` passes (`parity-behavior`)
- [x] `spice::skeleton::appendix_i_is_fresh` passes (`lang-std`)
- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`, `crates/piperine-api/tests/session/value_input_instances.rs`; parity: `crates/piperine-parity/tests/source_behavior/waveform_templates.rs`, the twins that place a source
**Gate**: Build; Run lang-std; Run api-session; Run parity-behavior; Run parity-twins; Run plan-circuit; Run lang-spec
**Commit**: `feat(std): the independent sources take a waveform template`

---

#### T519: The behavioural sources take a law over their controls

**What**: In `std/spice/source/behavioral.msl`, `BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>(p: Electrical, n: Electrical, controls: [Electrical; V]) { value: F; .. }` and `BehavioralCurrentSource` keep `tc1`, `tc2`, `reciproctc`, `m`, `reciprocm`, `temp` and `dtemp` as today. `BehavioralEnvironment { time, temper, hertz }` completes SM-19 AC 1's signature. The device calls `value(controls, BehavioralEnvironment { .. })` in `analog`. A module with a result bound to `value` is placed by that call (ELAB-13 AC 3, A4 §9.4), so a law with memory, such as an `idt`, is a template.

Every twin of the `B` family is rewritten with one law module per expression: the twins of `crates/piperine-parity/tests/spice/source/behavioral` and `source/stepping/scaled.msl`. For example, `pub module product(c: [Electrical; 2], _environment: BehavioralEnvironment) -> f64 { v(c[0]) * v(c[1]) }` is placed as `BehavioralVoltageSource(r#out, gnd, [a, b]) { value: product }`, and no number moves.

The sensing sources are not declared here. A law module cannot read the device's sensing branch (§6 rules 3 and 13; `E0353` on f2f2b0c63), so they come with the closure in T481, which runs in the callee. The row of `compat_ledger.tsv` for the sources' placements gets its test for these two sources, and Appendix I is regenerated. Lands the text of Part III §8.4's example of a device that takes a thing with memory (draft row 10) and of Appendix I.5's two behavioural sources (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/spice/source/behavioral.msl`
**Depends on**: T512, T515, T516, T517, T518
**Requirement**: SM-19, ELAB-13
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C394 (SM-19 AC 4): `spice::sm19_ac4_twin_b_family_runs_match_ngspice_tolerancecontract` passes (`parity-twins`)
- [x] C423 (ELAB-13 AC 3): `behavioral_sources::elab13_ac3_module_result_bound_fn_param_placed_idt` passes (`parity-behavior`)
- [x] `library::the_behavioral_sources_take_a_law_over_their_controls` passes (`lang-std`)
- [x] `spice::skeleton::appendix_i_is_fresh` passes (`lang-std`)
- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`; parity: `crates/piperine-parity/tests/source_behavior/behavioral_sources.rs`, the `B` twins
**Gate**: Build; Run lang-std; Run parity-behavior; Run parity-twins; Run lang-spec
**Commit**: `feat(std): the behavioural sources take a law template`

---

#### T520: The fixtures of piperine-language list carriers

**What**: Rewrite every module declared with no result that lists a value type in its port list in `crates/piperine-language/tests`, as T510's census lists them: about 45 on f2f2b0c63, some of them POM-only fixtures that never reach the checker.
- A test about something else gets a param: `module Gate(p: Electrical, s: f64)` moves `s: f64` into the block.
- A test about an operator gets a result.
- A fixture whose test is about the value input itself is left as written, and T522 pins it as `E0324`.

Each rewritten test keeps what it asserts.
**Where**: `crates/piperine-language/tests/types_modules/structure.rs`
**Depends on**: T510
**Requirement**: CALL-06, COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every test of piperine-language that compat/phase-3b.md lists for this task passes in its new form, with the same assertions (`lang-pom`, `lang-msl`, `lang-types-modules`, `lang-types-generics`, `lang-types-carriers`, `lang-types-analog`, `lang-elab-structure`, `lang-elab-digital`, `lang-elab-values`, `lang-std`)
- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the fixtures of `crates/piperine-language/tests` that T510 lists
**Gate**: Build; Run lang-pom; Run lang-msl; Run lang-types-modules; Run lang-types-generics; Run lang-types-carriers; Run lang-types-analog; Run lang-elab-structure; Run lang-elab-digital; Run lang-elab-values; Run lang-std; Run lang-spec
**Commit**: `test(lang): fixtures list carriers in a port list`

---

#### T521: The fixtures and documents outside piperine-language list carriers

**What**: The same rewrite as T520, outside piperine-language:
- the fixtures of `crates/piperine-parity/tests`: `structure/modules.msl`, `structure/derivative.msl`, `capabilities/value_input_result.msl`, `generics/hoisted_out.msl`, `generation/generated_items.msl`, `templates/value_cycle.msl` and `source_execution/named_values.rs`.
- `Placer` in `crates/piperine-api/tests/session/value_input_instances.rs`.
- `Scale` and `Step` in `crates/piperine-plan/tests`.
- `crates/piperine-ir/tests/model/amendments.rs`.
- the examples of `docs/pom/`.
- the Book's test `tests/book/modules.rs`.

SM-10's fixtures declare their own `BehavioralVoltageSource(p, n, value: f64)`: `crates/piperine-parity/tests/structure/flow_inputs.msl` and `.specs/features/spec-closure/merge-point/sm10_flow_probe_in_operand.msl`. They keep the operator form of SM-10 AC 1, `scaled(2000.0 * i(vin, mid))`. Their device form is left as written for T522 to pin as `E0324`; its numbers come back with the sensing closure in T481 (C392). Each rewritten test keeps what it asserts.
**Where**: `crates/piperine-parity/tests/structure/modules.msl`
**Depends on**: T519
**Requirement**: CALL-06, COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] every test outside piperine-language that compat/phase-3b.md lists for this task passes in its new form, with the same assertions (`parity-behavior`, `parity-values`, `api-session`, `plan-circuit`, `plan-shape`, `ir-model`, `book`)
- [x] the documentation guards pass on the rewritten `docs/pom` examples (`guards-documentation`)

**Tests**: the fixtures outside `crates/piperine-language` that T510 lists
**Gate**: Build; Run parity-behavior; Run parity-values; Run api-session; Run plan-circuit; Run plan-shape; Run ir-model; Run book; Run guards-documentation
**Commit**: `test: fixtures outside the front end list carriers`

---

#### T522: A device's port list holds carriers (`E0324`)

**What**: This check moves here from T484. A parameter of a value type in the port list of a module with no result is `E0324`, and the message names the parameter and the two forms that replace it (a param; a result). A module with a result takes operands after its carrier ports (CALL-06 AC 2, with T517's composite operands). `in a: Bit<T>` given a discrete expression makes its anonymous definition as before. The check reads the carrier predicate of `port_type` (`types/carrier/carrier.rs`); if T470 has merged, it reads T470's predicate. The fixtures that T520 and T521 left as written are pinned as `E0324`. The row of `compat_ledger.tsv` for a value type in a port list, re-phased to 3b by T510, gets its test, and the row of `code_owners.tsv` that T511 added is removed. Lands the text of Part III §8.1.4, §8.1's intro and table and the comment of the `port` production, held back from phase 0 and from T511 (draft `amendment/part_iii_structure.md` and `amendment/a4-devices-and-instances.md`, rows 1 to 3 of the A4 table): a module with no result is placed and lists carriers, a module with a result is called and takes operands, and a value type in the port list of a module with no result is `E0324`. The two held rows of `text_decisions.tsv` for CALL-06 are released in this commit.
**Notes (what landed)**: `types/module/port_list.rs` (`listed_port_type`) lowers a port's type once and raises `E0324`, at the type, for a value type in the list of a module whose declaration has no `-> T`; `port_type` is split so that `port_type_of` classifies an already lowered type (the carrier predicate, unchanged; T470 keeps `E0324` on its own predicate when it merges). `E0811` keeps one path: a top with a result (`module Top(x: f64) -> f64`), pinned in `a_top_value_input_is_e0811`; a top with no result is `E0324`, and §8.1.14 and Part VIII, which say "a value input of the top", are T484's ("operand"). Text landed: the `port` comment (§8 and Appendix B.1), §8.1's intro, the row "operand, in a module with `-> T` only", the paragraph after the table and §8.1.4; the two held rows of `text_decisions.tsv` are released. Held back to T470: the clause "a port whose type implements `Nature` is a carrier port" of §8.1.4 (§9.6 of the draft), because no `Nature` trait is declared yet. Re-pins, each exact: the device tests of the census became `E0324` (`a_value_input_of_a_module_without_a_result_is_e0324`, `a_selector_read_through_a_value_input_of_a_device_is_e0324`, `both_kinds_enabled_through_a_value_input_of_a_device_are_e0324`, `a_zero_potential_enabled_through_a_value_input_of_a_device_is_e0324`, `a_discrete_argument_for_a_devices_value_input_is_e0324`, `a_top_with_discrete_ports_gets_one_net_per_port`, `ports_and_signals_are_nodes_and_gnd_fits_any` from `P0001`, `a_flow_probe_in_a_value_input_checks`, the device form of SM-10); `a_continuous_argument_read_by_a_callee_definition_is_e0336` is now `["E0324", "E0336"]`, since the call is still judged. Census misses, found by the run (a value type in the list of a module with no result that no row of `compat/phase-3b.md` named): `types_carriers/handles.rs` (two tests: the value read is bound as a param, and the second message is the one of a param read, "the `let` `p` reads its own name (§8.2.16)"), `types_generics/generic_modules.rs` (`Host`, `x: Electrical`), `types_modules/structure.rs::doc_stands_where_a_doc_comment_attaches` (`x: Electrical`), `an_analog_read_of_a_carrier_is_the_value` (`Amp` is an operator, operand after the carrier, assertion unchanged) and the doctest of `docs/pom/reflection.md` (T521's `Resistor { tc: .. }(a, b)` has no `param_bindings`; the block is written after the connections). SM-10: `flow_inputs.msl` keeps the operator form, its device form is `flow_inputs_device.msl` pinned `E0324` (`sm10_ac1_device_form_that_lists_a_value_type_is_e0324`), the merge-point fixture carries the pin in its header and in `merge-point.md`, and `SENSED` is `a_device_that_lists_a_value_type_is_e0324` in the api; their numbers return with T481 (C392), which says so. GAPS L104 and T310 name the new test.
**Where**: `crates/piperine-language/src/types/module/port_list.rs`
**Depends on**: T511, T517, T520, T521
**Requirement**: CALL-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C425 (CALL-06 AC 1): `ports::call06_ac1_module_without_result_value_type_port_e0324` passes (`lang-types-modules`)
- [x] C426 (CALL-06 AC 2): `ports::call06_ac2_module_result_lists_value_types_operands` passes (`lang-types-modules`)
- [x] C427 (CALL-06 AC 3): `ports::call06_ac3_in_port_connected_discrete_expression_anonymous_definition` passes (`lang-elab-digital`)
- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `codes::no_owned_code_is_raised` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)
- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: unit: `crates/piperine-language/tests/types_modules/ports.rs`; integration: `crates/piperine-language/tests/elab_digital/ports.rs`
**Gate**: Build; Run lang-types-modules; Run lang-elab-digital; Run lang-spec
**Commit**: `feat(lang): a device lists carriers only`

---

#### T523: Close phase 3b: what changed is what was listed

**What**: Run every target the phase touched. Each test whose outcome changed against the census is a row of `compat/phase-3b.md` and of `compat_ledger.tsv`, with its pinning test. The refusal rows this phase emptied or corrected (`Value InsideArray`, `Value ConstWithoutValue`, `Constant ConstWithoutValue`, `Digital ValueInputPortOfType`, `Analog IndexOfValueThatIsNoArray`) say so in the ledger, and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T522
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 3b of spec-closure pinned`

---

### Phase 4a: Phase 4 opens: census and text

#### T118: Phase 4 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-4.md`
**Depends on**: T117
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] compat/phase-4.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 4 census`

---

#### T119: Phase 4's sections of `part_i_values.md`

**What**: Move from the reviewed amendment into `docs/spec/part_i_values.md` the sections phase 4 implements: §1.1 resolution, §1.3.7, §1.4.5, §1.5.1 to §1.5.5, §1.5.23, §1.8.14, §3 rule 10, §3.1.3, §3.1.7, §3.4.2, §3.7.7, §3.7.8 (without its ranks and the `E0164` row, which land with T154), §3.2.2 to §3.2.16 (§3.2.12 landed in phase 0), §1.2.12, §1.4.4, §3.3.4's list; rows `E0131`, `E0162`, `E0182`, `E0185`, `E0189`, `E0125`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of the sentence of §0.4 rule 3 of `index.md` (NAME-01, CD-74) and of the rows 1 and 10 of its §0.5 (draft `amendment/index.md`), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §1 rule 11, §1.1.5, §1.1.9, §1.2.8, §1.2.15, the Resolution of §1.2, §1.3.10, §1.5.6, §1.5.10, §1.5.15, §1.5.24, §1.5.26, §1.5.27, the head of §3.2, §3.4.8, §3.7.6, §3.7.10; rows `E0140`, `E0141`, `E0180`, `E0181` of §3.2 and §1.4 (draft `amendment/part_i_values.md`); and the glossary rows of `index.md` that remove "core names" and add "keyword", "intrinsic item", "optional parameter", `Omittable` and `Lift` (draft `amendment/index.md`).
**Where**: `docs/spec/part_i_values.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in part i values`

---

#### T120: Phase 4's sections of `part_ii_carriers.md`

**What**: Move from the reviewed amendment into `docs/spec/part_ii_carriers.md` the sections phase 4 implements: §5.2.7, the per-method "applies to" lists, `gnd`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §5.1.7, §5.3.1, §5.3.2, §5.3.8 (EX-S-55), §6 rules 1, 10 and 11, the Resolution of §6 on `gnd`, `Nature` and `str`, the `E0230` row (draft `amendment/part_ii_carriers.md`); and the `Logic<N>` and `Resolve` sentence of Appendix G.72 (draft `amendment/appendix_g_scope.md`).
**Where**: `docs/spec/part_ii_carriers.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in part ii carriers`

---

#### T121: Phase 4's sections of `part_iii_structure.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iii_structure.md` the sections phase 4 implements: §8.3.7 (amendment A3). The rows `E0132` and `E0134` retire with T166, which stops the code raising `E0132`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §8.1.18 (`Omittable`, `Lift`, `E0320`; draft `amendment/part_iii_structure.md`).
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in part iii structure`

---

#### T122: Phase 4's sections of `part_iv_behavior.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iv_behavior.md` the sections phase 4 implements: §13 rules 1, 2, 9, 14 and the definition of an event position as the impls of `LogicalOr` and `LogicalAnd` (A1), §14 rule 1; row `E0440` retired. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of the glossary change of `index.md` that drops "event position" (the row reads "guard"; draft `amendment/index.md`), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the "Terms defined here" line of Part IV without "event position", the last paragraph of §13 rule 5, the `E0180` row of §13 rule 1, the `ddx<P: Probe>` signature and §14.2.2, the `T?` spelling of the signatures of §14.6, §14.7, §14.8 and §14.9, and the row `E0457` of §14 rule 1, which Part IV's table holds (drafts `amendment/part_iv_behavior.md`, `amendment/part_ii_carriers.md`).
**Where**: `docs/spec/part_iv_behavior.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in part iv behavior`

---

#### T123: Phase 4's sections of `part_vii_stdlib.md`

**What**: Move from the reviewed amendment into `docs/spec/part_vii_stdlib.md` the sections phase 4 implements: `part_vii_stdlib.md:2518`; (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) Entry 1 (§22 preamble rules 3 and 7 and the tables of sources and of the engine, without the `SFix`/`UFix` sentence, T332, and the `last_accepted` row, T97), Entry 2 (the Index, without its `SFix`/`UFix` and `last_accepted` rows), the remainders of Entries 4, 7, 8 and 10 (`TableRow` and `Integer` as intrinsic traits and rule 7 of §22.6.4, the `T?` of `transition`), Entry 11 (§22.7: the opening, rules 2, 4 and 5, `||` and `&&`, rules 6 to 9) and Entry 14 (§22.11 `Option`, without the leaving of `expect`, T332, and the closure of `map`, T281), and §22.9.1 rules 1 and 3 without the text leaf, T285 (drafts `amendment/part_vii_stdlib.md`, `amendment/part_vi_io.md`). A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_vii_stdlib.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in part vii stdlib`

---

#### T124: Phase 4's sections of `appendix_a_lexical.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_a_lexical.md` the sections phase 4 implements: the contextual keywords and rule 8. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): A.10's rows `&&`, `||` and `?` (draft `amendment/appendix_a_lexical.md`), and the D3 row of Appendix G (`gnd` a contextual keyword; draft `amendment/appendix_g_scope.md`).
**Where**: `docs/spec/appendix_a_lexical.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in appendix a lexical`

---

#### T125: Phase 4's sections of `appendix_b_grammar.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_b_grammar.md` the sections phase 4 implements: `extern "intrinsic" trait`, `#[stage]` on a parameter, the type form `T?`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): B.1 items 1 to 4 (`gnd` row 47 and the B.1.1 counts, row 17 `Omittable`, row 41 `f64?`, the rows of `std::core` declarations; draft `amendment/appendix_b_grammar.md`).
**Where**: `docs/spec/appendix_b_grammar.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in appendix b grammar`

---

#### T126: Phase 4's sections of `appendix_h_library.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_h_library.md` the sections phase 4 implements: H.10 (rule 5 reversed, the operator traits, `LogicalOr`, `LogicalAnd`, `Try`, `ControlFlow`, `Omittable`, `Lift`), H.4 (without the leaving of `expect`, T334, and rule 2 on `unwrap`, T73), the method signatures. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): opening rule 2 (`Changes<V>`, `Shared<V>`, `Conserved`), the H.1 rows of the CD-15 survey and dynamic rules 9 to 13, the associated constants of H.1 and H.2, H.2 dynamic rules 12 to 14, the H.8 rows (`Zero`, `IntoIterator`, `Reversible`, `As`, `TableRow`) and rules 4 and 7, the `T?` of H.8 rule 8, the H.9 row of `Option<T>` (draft `amendment/appendix_h_library.md`).
**Where**: `docs/spec/appendix_h_library.md`
**Depends on**: T118
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 4 of spec-closure in appendix h library`

---

### Phase 4b: Grammar

#### T127: `extern "intrinsic"` on every item kind

**What**: The parser takes `extern "intrinsic"` on a `struct`, a `trait`, a `fn`, a method and a `module`; the POM keeps the marker as written.
**Where**: `crates/piperine-language/src/msl/parser/items.rs`
**Depends on**: T119, T120, T121, T122, T123, T124, T125, T126
**Requirement**: NAME-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `parser::extern_intrinsic_parses_on_every_item_kind` passes (`lang-msl`)
- [ ] `tree::an_intrinsic_marker_is_kept_as_written` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`
**Gate**: Build; Run lang-msl; Run lang-pom
**Commit**: `feat(lang): extern intrinsic on every item kind`

---

#### T128: `#[stage]` on a parameter

**What**: The parser takes `#[stage(S)]` on a parameter of an intrinsic; the POM keeps it. Lands, with the code, the grammar text phase 4a held back: `fn_param` with `attrs` in B.3.2, row 3 of B.3.5 (`attrs` on a parameter, for `#[stage]`), the narrowed row of B.3.6 (an attribute other than `#[stage]` on a parameter is `E0904`; `E0900` stays for the rest of the row) and the `#[stage(S)]` row of A.1 naming a parameter of an intrinsic item (draft `amendment/appendix_b_grammar.md`, `amendment/appendix_a_lexical.md`), all four together, with the fixtures of `msl/errors.rs` that pin the row and the removed-forms count of `structure.rs`.
**Where**: `crates/piperine-language/src/msl/parser/parameters.rs`
**Depends on**: T119, T120, T121, T122, T123, T124, T125, T126
**Requirement**: STAGE-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `parser::a_stage_attribute_parses_on_a_parameter` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): the stage attribute on a parameter`

---

#### T129: `gnd` is a contextual keyword

**What**: The lexer and the parser read `gnd` as a contextual keyword where a value name is read; a field or variant named `gnd` stays an identifier.
**Where**: `crates/piperine-language/src/msl/lexer.rs`
**Depends on**: T119, T120, T121, T122, T123, T124, T125, T126
**Requirement**: NAME-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C60 (NAME-05 AC 3): `parser::name05_ac3_struct_field_enum_variant_named_gnd_accept` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): gnd as a contextual keyword`

---

#### T130: The type form `T?`

**What**: `T?` parses in every type position (a `let`, a field, a result, a parameter, a param, a generic argument, an `analog` `let`); `x as T?` parses as `(x as T)?`; the POM keeps `T?` as written and the printer writes it back. Lands the row of Appendix H.9 for the optional type, which reads "`T?`, the optional type: `Option<T>`, the enum of §22.11" (draft `amendment/appendix_h_library.md`), held back from phase 4a because the catalogue guard feeds the row to the parser.
**Where**: `crates/piperine-language/src/msl/parser/types.rs`
**Depends on**: T119, T120, T121, T122, T123, T124, T125, T126
**Requirement**: NAME-13
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C103 (NAME-13 AC 4): `parser::name13_ac4_x_t_written_read_operator_applied_x` passes (`lang-msl`)
- [x] `print::an_optional_type_prints_back_as_written` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`, `print.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): the type form t?`

---

### Phase 4c: `std` declares the language

#### T131: The primitive types as intrinsic structs

**What**: `std/core.msl` declares `bool`, `str`, `Event`, `UInt<const N: usize>`, `Int<..>`, `Float<..>` as `extern "intrinsic" struct`.
**Where**: `crates/piperine-language/std/core.msl`
**Depends on**: T127
**Requirement**: NAME-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C46 (NAME-02 AC 1): `library::name02_ac1_declare_bool_str_event_uint_const_n` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the primitive types as intrinsic structs`

---

#### T132: The engine traits

**What**: `std/core.msl` declares `Nature`, `Discrete<V>`, `Conservative`, `Fn`, `Probe`, `RecordFields`, `As<T>` as intrinsic traits; the checker gives an engine impl for `Fn`, `RecordFields`, `Probe`, and `Nature` from a `nature` declaration; `Discrete<V>` and `Conservative` are still given from a nature's fields here and become impls written in `std` by amendment A4 (T469 to T474), so the end state of NAME-03 AC 2, four engine traits and no other, is proved by T474; the compiler-supplied bound satisfaction of `types/generics/bounds.rs:59-113` goes. Lands the row of Appendix H.8 for `As<T>` (draft `amendment/appendix_h_library.md`), held back from phase 4a for the same reason.
**Note** (2026-12-14, found by the 4c implementer): the compiler-supplied operator satisfaction of `bounds.rs` (`core_operator`: `&`, `|`, `^`, `!` on `bool` and the integers, `<<` and `>>` on the integers) goes: `std/numbers.msl` writes `BitAnd`, `BitOr`, `BitXor` and `Not` for `bool`, `UInt<N>` and `Int<N>`, and `Shl` and `Shr` of `UInt<N>` and `Int<N>` by a `UInt<M>` and an `Int<M>` (§1.5.2 to §1.5.4, H.10; Part VII's fence holds them), and a trait argument an `impl` builds from its own const parameter fits the argument a bound writes. What stays compiler-given in `bounds.rs` is what the specification gives the engine: the structural record traits `RecordValue` and `TableRow` (P1.12) and `RecordFields` (an engine trait, NAME-03 AC 2). The built-in arm of the derive table (`types/traits/derives.rs`, `DerivedTrait::implements`: `Clone`, `Copy`, `Eq`, `Ord`, `Hash`, `Debug` and the rest for `bool`, the integers, the floats, `str` and `()`) is not in this task's text and is in no other task's; H.8 rule 7 says these impls are written in `std`, so it is a divergence the orchestrator assigns.
**Where**: `crates/piperine-language/src/types/generics/bounds.rs`
**Depends on**: T131
**Requirement**: NAME-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `traits::the_engine_traits_are_declared_in_std` passes (`lang-types-generics`)
  - Note: partial: the rest in the 4c remainder lane (the Opus lane ticks it when it lands).

**Tests**: unit: `crates/piperine-language/tests/types_generics/traits.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): the engine traits declared in std`

---

#### T133: The carrier traits

**What**: `std/core.msl` declares `Changes<V>` (`changed`, `prev`), `Shared<V>` (`others`), `Conserved` (`inflow`) and their three blanket impls for `N: Discrete<V>`, `N: Resolve<X, V>`, `N: Conservative`.
**Where**: `crates/piperine-language/std/carriers.msl`
**Depends on**: T132
**Requirement**: NAME-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C53 (NAME-04 AC 1): `library::name04_ac1_declare_changed_prev_changes_v_others_shared` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the carrier methods as traits`

---

#### T134: The operator traits

**What**: `std/traits.msl` declares `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` (`<Rhs = Self, Out = Self>`), `PartialOrd::{lt, le, gt, ge}`, `Zero`, `IntoIterator<T>`. Lands the rows of Appendix H.8 for `Zero` and `IntoIterator<T>` (draft `amendment/appendix_h_library.md`), held back from phase 4a: the catalogue guard reads a row of H.8 as a trait declared in `std`.
**Where**: `crates/piperine-language/std/traits.msl`
**Depends on**: T131
**Requirement**: NAME-07
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::the_operator_traits_are_declared_with_their_signatures` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the operator traits`

---

#### T135: `LogicalOr` and `LogicalAnd`

**What**: `std/traits.msl` declares `LogicalOr<Rhs = Self, Out = Self>` and `LogicalAnd<..>` with `fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out`; `bool`'s impls in MSL (`if self { true } else { rhs() }`), `LogicalOr for Event` and `LogicalAnd<bool> for Event` with intrinsic bodies.
**Where**: `crates/piperine-language/std/logical.msl`
**Depends on**: T134
**Requirement**: NAME-11
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C88 (NAME-11 AC 1): `library::name11_ac1_declare_logicalor_rhs_self_out_self_logicaland` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): logical or and and as traits`

---

#### T136: `Try` and `ControlFlow`

**What**: `std/traits.msl` declares `Try<T, R> { fn branch(self) -> ControlFlow<T, R>; }` and `enum ControlFlow<C, B> { Continue(C), Break(B) }`.
**Where**: `crates/piperine-language/std/control.msl`
**Depends on**: T134
**Requirement**: NAME-12
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::try_and_control_flow_are_declared` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the try trait`

---

#### T137: `Omittable` and `Lift`

**What**: `std/traits.msl` declares `Omittable { fn omitted() -> Self; }` and `Lift<U> { fn lift(x: U) -> Self; }`.
**Where**: `crates/piperine-language/std/omission.msl`
**Depends on**: T134
**Requirement**: CALL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::omittable_and_lift_are_declared` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the omittable and lift traits`

---

#### T138: `Option` as an ordinary enum

**What**: `std/option.msl`: `Option<T>` a plain enum with `#[derive(..)]`, its H.4 methods written in MSL (the `extern "intrinsic"` markers go), `impl<T, U> Try<T, Option<U>> for Option<T>`, `Omittable` (`None`) and `impl<T> Lift<T> for Option<T>` in MSL.
**Where**: `crates/piperine-language/std/option.msl`
**Depends on**: T136, T137
**Requirement**: NAME-12, NAME-13
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C96 (NAME-12 AC 1): `library::name12_ac1_declare_std_trait_try_t_r_fn` passes (`lang-std`)
- [x] C100 (NAME-13 AC 1): `library::name13_ac1_declare_option_t_std_enum_derive_appendix` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): option written in msl`

---

#### T139: Operator impls of the number types

**What**: `std/numbers.msl`: one impl per operator and number type, intrinsic bodies; `%` on every float width.
**Where**: `crates/piperine-language/std/numbers.msl`
**Depends on**: T134
**Requirement**: NAME-07
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::every_number_type_implements_its_operators` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): operator impls of the numbers`

---

#### T140: Associated constants

**What**: `MIN`, `MAX`, `BITS` on the integer types; `EPSILON`, `MIN_POSITIVE`, `MAX`, `MIN`, `INFINITY`, `NEG_INFINITY`, `NAN` on the float types. Lands the text of the two tables of associated constants of Appendix H.1 and H.2, with the sentences that follow them, held back from phase 4a because the std catalogue guard counts the rows (draft `amendment/appendix_h_library.md`), and re-pins the row counts of `std_declarations.rs`, exactly, with them.
**Where**: `crates/piperine-language/std/number_constants.msl`
**Depends on**: T139
**Requirement**: NAME-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::every_number_type_declares_its_constants` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): associated constants of the numbers`

---

#### T141: The `As` impls

**What**: One `std` impl of `As<T>` per row of §1.4.5.
**Where**: `crates/piperine-language/std/casts.msl`
**Depends on**: T139
**Requirement**: NAME-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::every_cast_row_has_its_impl` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): casts as impls`

---

#### T142: The surveyed Rust methods

**What**: Declare `abs_diff`, `wrapping_{add,sub,mul}`, `leading_zeros`, `trailing_zeros`, `count_ones`, `rotate_left`, `rotate_right`, `div_euclid` on the integers and `copysign`, `mul_add`, `to_degrees`, `to_radians`, `div_euclid`, `cbrt`, `exp_m1`, `ln_1p` on the floats (CD-15, open question 11), each with its derivative row in Appendix H. Lands the text of Appendix H.1 and H.2 for these methods, held back from phase 4a because the std catalogue guard counts the rows: the ten rows and rules 9 to 13 of H.1 and rules 12 to 14 of H.2 (draft `amendment/appendix_h_library.md`), and re-pins the row counts of `std_declarations.rs`, exactly, with the rows.
**Where**: `crates/piperine-language/std/numbers.msl`
**Depends on**: T139
**Requirement**: NAME-07
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::the_surveyed_methods_are_declared` passes (`lang-std`)
- [x] `tangents::every_float_method_has_a_derivative_row` passes (`ir-model`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std; Run ir-model
**Commit**: `feat(std): the surveyed integer and float methods`

---

#### T143: `Integer`, `RecordValue`, `TableRow` leaf impls

**What**: `std/io.msl` gives the leaf impls; a tuple, an array, a struct or an enum whose parts all implement `RecordValue` is a record field with no `#[derive]`. Lands the row of Appendix H.8 for `TableRow`, declared in `std/io.msl` with its leaf impls (draft `amendment/appendix_h_library.md`), held back from phase 4a for the same reason.
**Where**: `crates/piperine-language/std/io.msl`
**Depends on**: T132
**Requirement**: NAME-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C50 (NAME-03 AC 3): `records::name03_ac3_tuple_array_struct_enum_has_part_implementing` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/records.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(std): record leaves as impls`

---

#### T508: `Reversible` and the reversible iterators

**What**: `std/sequences.msl` declares `trait Reversible<T> { fn rev(self) -> Iterator<T>; }` and the impls of H.7 rule 3 (the iterator of an array, an integer range, and a `map`, `enumerate`, `zip` or `rev` of those); `rev` on any other iterator has no impl. Lands the row of Appendix H.8 for `Reversible<T>` (draft `amendment/appendix_h_library.md`), held back from phase 4a: no earlier task declares the trait, and H.5, H.7 and H.10 cite §22.7 for it until then (found by the verification of phase 4a, 2026-12-13).
**Where**: `crates/piperine-language/std/sequences.msl`
**Depends on**: T134
**Requirement**: NAME-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::reversible_is_declared_with_its_impls` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the reversible iterators`

---

#### T465: The math constants of the float types

**What**: `PI`, `TAU`, `E`, `SQRT_2`, `LN_2`, `LN_10`, `LOG2_E`, `LOG10_E`, `FRAC_1_SQRT_2` as associated constants of `f16`, `f32`, `f64` and `f128`, each the correctly rounded value of its width (checked against `piperine-numbers`). Lands the text of Appendix H.2's rows of the math constants (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/number_constants.msl`
**Depends on**: T140
**Requirement**: NAME-14
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C404 (NAME-14 AC 1): `library::name14_ac1_declare_pi_tau_e_associated_constants_float` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the math constants of the float types`

---

#### T466: `std::constants` with full-word names

**What**: `std/constants.msl` holds `PI`, `EULER_NUMBER`, `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `PLANCK_CONSTANT`, `SPEED_OF_LIGHT`, `ELECTRIC_CONSTANT`, `MAGNETIC_CONSTANT`, `CELSIUS_TO_KELVIN`, `AMBIENT_TEMPERATURE`, `DEFAULT_MULTIPLICITY`, `inf` with the values of NAME-14 AC 2; `Q`, `K_B`, `EPS0`, `E` are removed with no second name, and the unresolved-name diagnostic of each names its replacement in the help. Every use in `std` (`vt` of `std/analog.msl`, whose value does not move), in the tests, the examples and the Book's listings is renamed in this commit; the `preformat` fixture of `constants.msl` is regenerated. The compatibility row of the removed names gets its test. Lands the text of Part I §1's constants table, of Part VII §22's constants and of §22.2.2 (`vt`) (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/constants.msl`
**Depends on**: T465
**Requirement**: NAME-14
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C405 (NAME-14 AC 2): `library::name14_ac2_declare_std_constants_names_values` passes (`lang-std`)
- [x] C406 (NAME-14 AC 3): `resolve::name14_ac3_model_names_q_k_b_eps0_e` passes (`lang-pom`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)
- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`; unit: `crates/piperine-language/tests/pom/resolve.rs`
**Gate**: Build; Run lang-std; Run lang-pom; Run lang-spec; Run book
**Commit**: `feat(std): the constants of std by their full names`

---

#### T467: `std::spice::constants` keeps ngspice's digits only

**What**: `std/spice/constants.msl` keeps `CHARGE`, `BOLTZMANN`, `PLANCK`, `VACUUM_PERMEABILITY`, `VACUUM_PERMITTIVITY`, the two SiO2 constants, `REFERENCE_TEMPERATURE`, `BOLTZMANN_OVER_CHARGE`, `VT0`; `PI`, `EULER_NUMBER`, `ROOT_TWO`, `LOG10_E`, `LOG2_E`, `SPEED_OF_LIGHT`, `CELSIUS_TO_KELVIN` leave and every model reads them from `std` (`f64::SQRT_2`, `f64::LOG10_E`, `f64::LOG2_E`). A test compares the bits of each moved constant with ngspice-47's literal, and one holds that no name is in both the prelude and `std::spice::constants`. No tolerance moves and no golden moves. Appendix I is regenerated (`PIPERINE_WRITE_APPENDIX_I=1`). Lands the text of §22.13 rule 5 and of Appendix I.2 (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/spice/constants.msl`
**Depends on**: T466
**Requirement**: SM-21, NAME-14
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C398 (SM-21 AC 1): `library::sm21_ac1_keep_std_spice_constants_exactly_ten_names` passes (`lang-std`)
- [x] C399 (SM-21 AC 2): `constants::sm21_ac2_constant_left_std_spice_equals_ngspice_literal` passes (`parity-values`)
- [x] C400 (SM-21 AC 3): `spice::sm21_ac3_parity_suite_runs_move_no_number_moves` passes (`parity-twins`)
- [x] C407 (NAME-14 AC 4): `library::name14_ac4_hold_no_constant_name_prelude_std_spice` passes (`lang-std`)
- [x] `spice::skeleton::appendix_i_is_fresh` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`; parity: `crates/piperine-parity/tests/source_values/constants.rs`, the twins
**Gate**: Build; Run lang-std; Run parity-values; Run parity-twins
**Commit**: `refactor(std): std::spice::constants holds ngspice's digits`

---

#### T468: `nature N;` parses

**What**: The parser, the POM, the printer and the formatter take `nature N<generics>;`: a carrier type with no fields. The form with a body still parses until T474 refuses it. `docs/pom` gains the bodiless nature.
**Where**: `crates/piperine-language/src/msl/parser/msl.rs`
**Depends on**: T127
**Requirement**: NAME-16
**Touches**: front end
**Rework**: the body form it keeps parsing is refused by T474
**Executor**: Sonnet

**Done when**:

- [x] `parser::a_nature_with_no_body_parses_and_prints_back` passes (`lang-msl`)
- [x] `reflection::a_nature_without_impls_holds_nothing` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`, `crates/piperine-language/tests/pom/reflection.rs`
**Gate**: Build; Run lang-msl; Run lang-pom
**Commit**: `feat(lang): a nature declared with no body`

---

#### T469: The capability traits of a nature

**What**: `std/core.msl` declares `Potential<Q>` and `Flow<Q>` with the associated constants `UNITS` and `ABSTOL` and their defaults of Appendix C.2, `Continuous`, `Conservative: Continuous`, `Discrete<V: Repr>: Nature`, and the two blanket impls `impl<Q, N: Potential<Q>> Continuous for N {}` and `impl<Q, N: Flow<Q>> Conservative for N {}`. `potential` and `flow` keep the bound `N: Nature` until T475.
**Where**: `crates/piperine-language/std/core.msl`
**Depends on**: T132
**Requirement**: NAME-16
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::the_capability_traits_of_a_nature_are_declared` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): the capability traits of a nature`

---

#### T470: A nature's kind is read from its impls

**What**: The checker reads whether a nature is discrete, continuous or conservative from its impls of `Discrete<V>`, `Potential<Q>` and `Flow<Q>`; both, neither, two of one or `Flow` without `Potential` are `E0201`; `Resolve` on a nature that is not discrete stays `E0203`. A nature still written with fields is read as the impls its fields stand for, so both forms mean the same until T474. It also Lands the text of Part III §8.1 (its rule §8.1.4) that T522 held back (drafts `amendment/part_iii_structure.md` and `amendment/a4-devices-and-instances.md`, §9.6): "a port whose type implements `Nature` is a carrier port", with its row of `text_decisions.tsv` (held for T470 by T522, released here) in the same commit. This text was held back from phase 0.
**Where**: `crates/piperine-language/src/types/carrier/nature_kind.rs`
**Depends on**: T468, T469
**Requirement**: NAME-16
**Touches**: front end
**Rework**: the reading of fields as impls goes with T474
**Executor**: Opus

**Done when**:

- [x] C413 (NAME-16 AC 2): `carriers::name16_ac2_nature_implements_both_neither_two_e0201` passes (`lang-types-carriers`)
- [x] `text_decisions::text01_ac1_feature_merges_docs_spec_state_text_decisions` passes (`lang-spec`), with the row of §8.1.4 released

**Tests**: unit: `crates/piperine-language/tests/types_carriers/carriers.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): the kind of a nature from its impls`

---

#### T471: Units and `abstol` from the impls

**What**: Elaboration reads the quantity name, `UNITS` and `ABSTOL` of every unknown from the nature's impls of `Potential<Q>` and `Flow<Q>` (the name of `Q` is the quantity name the IR carries); an `ABSTOL` that is not positive is `E0204`. A design written both ways gives the same IR quantity table, bit for bit; no change to the IR, the plan, the ABI or the solvers.
**Where**: `crates/piperine-language/src/elaboration/analog/quantities.rs`
**Depends on**: T470
**Requirement**: NAME-16
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C415 (NAME-16 AC 4): `natures::name16_ac4_quantity_units_abstol_unknown_equal_bit_bit` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/natures.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): units and abstol from a nature's impls`

---

#### T472: `std::carriers` by capability

**What**: `std/carriers.msl`: `nature Bit<T: Repr = bool>;`, `Electrical`, `Thermal`, `VSignal` with no body; the quantities `Voltage`, `Current`, `Temperature`, `Power` as unit structs; the impls of `Discrete<T>`, `Potential<Q>`, `Flow<Q>` with the units and tolerances the fields had; `v`, `i`, `temp`, `pwr` as functions bounded by their quantity; `Short<N: Continuous>`. `std/analog.msl` writes `State` by capability (`nature State;`, the quantities `Value` and `Rate`, the impls of `Potential<Value>` and `Flow<Rate>` with the tolerances its fields had, and `pos` and `rate` as functions bounded by them) (amendment A4, A4.7: the helper `potential_rate` of the first draft is withdrawn; `ddt(a, b)` is the derivative of a net from T497). The blanket impls of the carrier traits (T133) apply unchanged. No probe call site in `std` or `std::spice` changes. Lands the text of Part VII §22's `std::carriers`, §22.2.1's `State`, and of Part IV §11's `Short<N: Continuous>` (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Note** (2026-12-14, found by the 4c implementer): the task as written needs one general mechanism the text did not list, and lands it: (a) a probe is a call of `potential`, of `flow`, or of a function whose body is one call of a probe over its own parameters in order (NAME-03 AC 5; `Design::probe_role`, `pom/capabilities.rs`), so `v`, `i`, `temp`, `pwr`, `pos`, `rate` and a model's `volts` are classified, checked and elaborated as probes, the bounds of the function's first parameter decide which natures it reads (a miss keeps today's `E0206`, or `E0413` for a flow contribution, until T475 makes it `E0187`), and `None` in the place of the second node is the reference; (b) a type parameter whose bound reaches `Nature` through supertraits (`N: Continuous`, `N: Potential<Q>`) stands for a nature, so `Short<N: Continuous>` and the probe functions check; (c) the value a discrete nature holds is the `V` of its `impl Discrete<V>`; (d) two natures connect by the identity of the types `Q` of `Potential<Q>` and `Flow<Q>` (the rule of T164, needed here because `VSignal` meets `Electrical` through it; a nature still written with fields compares by label until T474); (e) a parameter of a blanket impl's own list takes any argument in its bound (`impl<Q, N: Potential<Q>> Continuous for N`); (f) the IR access of a quantity is the name of the probe function that reads it (`v` for `Potential<Voltage>`), so the IR of every design is unchanged and T471's empty access is closed; (g) a bound's arguments are read and never held, so a struct named only in a bound (`Voltage` of `Potential<Voltage>`) adds no type to the IR. Until T474, the access name of a first argument's nature written with fields names its quantity before a prelude probe function of the same name.
**Where**: `crates/piperine-language/std/carriers.msl`
**Depends on**: T471, T133
**Requirement**: NAME-15
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C408 (NAME-15 AC 1): `library::name15_ac1_declare_v_i_temp_pwr_functions_bounded` passes (`lang-std`)
- [x] C411 (NAME-15 AC 4): `probes::name15_ac4_user_fn_volts_reads_electrical_vsignal_user` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`, `crates/piperine-language/tests/elab_analog/probes.rs`
**Gate**: Build; Run lang-std; Run lang-elab-analog
**Commit**: `feat(std): the carriers of std by capability`

---

#### T473: Every nature outside `std` written by capability

**What**: Rewrite every `nature` declaration with fields outside `std` (about 120 declarations in some 45 files on `main` 620d86fa5: the tests of `piperine-language`, `piperine-parity` and the root, the examples, `docs/pom`, the Book's listing) as `nature N;` with its impls; a file that reads a voltage as `v` or a current as `i` uses `std`'s `Voltage` and `Current`, and a probe name `std` does not declare (`te`, `pos`, `joules`, `lvl`) becomes a one-line function beside the nature. One commit per directory is allowed inside this task's branch; the row of `compat_ledger.tsv` for a nature with fields gets its test. No assertion is weakened and no expected number moves.
**Note** (2026-12-14, found by the 4c implementer): the rewrite covers every nature a design uses as a means; a nature whose subject is the field form itself stays written with fields and goes with T474, which refuses the form and so rewrites or deletes its test: the syntax tests of `tests/msl/` (parser, printer, errors), the POM tests of `tests/pom/` (quantities, access aliases, `E0201` of fields, docs on a field), the field and impl equivalence of `name16_ac4_quantity_units_abstol_unknown_equal_bit_bit`, the quantity-attribute cases of `elab_analog/analog.rs` (`E0204`), the `resolve:` field of `types_analog/natures.rs`, and the field-API sections of `docs/pom`; so do `std_declarations.rs`, `types_modules/model.rs` and `GenericSources::HEAD`, whose designs have a standard library without the core that declares `Potential` and `Flow`. The core fixture `PomSource::with_core` gains `std/carriers.msl`, so a nature over the quantities of `std` reads `v` and `i`, and the tests of `types_generics` and `types_modules` that wrote such natures over `with_traits` use `with_core`. A quantity a file names otherwise than `std` (`Odd`'s `Flux` in `session/natures.rs`) keeps its own struct and probe function. The row of `compat_ledger.tsv` names `name16_ac4_quantity_units_abstol_unknown_equal_bit_bit`, the test that the impls stand for the fields.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T472
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] every target that holds a rewritten declaration passes with its assertions unchanged

**Tests**: the compatibility guard; every target the rewrite touches
**Gate**: Build; Run lang-spec; Run lang-pom; Run lang-types-carriers; Run lang-elab-analog; Run parity-behavior; Run book
**Commit**: `refactor(tests): natures written by capability`

---

#### T474: A nature with a body is refused

**What**: The parser refuses a `nature` with a body, the help naming the `impl` that replaces each field (`potential: Voltage { .. }` is `impl Potential<Voltage> for N`); `nature_field`, the quantity block and the keys `access`, `units`, `abstol` leave the grammar and the POM; the reading of fields as impls (T470) and the engine impls of `Discrete<V>` and `Conservative` go, so the engine gives an impl for `Fn`, `RecordFields`, `Probe` and `Nature` and for no other trait; `E0205` is retired. Every nature of `docs/spec/` is rewritten in this commit. Lands the text of Part II §4 (the declaration, the capability traits, one kind per nature, quantities as types, connection by `Q`; rules 3, 6, 7, 9 and 10 deleted), of Appendix A.1 and A.4 (the words of a nature field leave), of B.3.2 (`nature_decl`) and B.1.1 and B.1.2 (the counts), and the rows `E0201`, `E0204` (reworded) and `E0205` (retired) (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Note** (2026-12-14, found by the 4c implementer): not landed by the 4c lane that landed T472 and T473; the task is whole and stays in 4c. What it finds on `sc-4c`: every nature of `std` and of the designs is written by capability, and the forms that still use a body are the tests whose subject is the field form (the list in T473's Note: `tests/msl/`, `tests/pom/`, `name16_ac4_quantity_units_abstol_unknown_equal_bit_bit`, the `E0204` attribute cases of `elab_analog/analog.rs`, the `resolve:` field, `std_declarations.rs`, `types_modules/model.rs`, `GenericSources::HEAD`, the field-API sections of `docs/pom`), each of which this task rewrites or deletes (a design without the core gains `std/core.msl` and `std/carriers.msl`); `docs/spec/` still writes natures with fields outside Part VII §22 and Part II's examples. The access-alias table (`pom/resolve/names.rs` `access_table`, `DeferReason::AmbiguousAccess`, the access arm of `classify.rs::probe_callee`, `NatureRules::access_roles`, `access_name`, `missing_access`) leaves with the grammar's `access` key, so its deletion is this task's and no longer T475's; the IR keeps the quantity's `access`, filled with the name of the probe function that reads it (T472 (f)), or loses it with its readers.
**Note** (2026-12-14, the 4c implementer, at landing): `E0204` keeps a UNITS that is not a string literal beside an ABSTOL that is not positive (the draft named only the ABSTOL case; a wrong type is the type error of any associated constant); §4 rule 11 is kept ("a quantity that `N` does not implement"); `E0206` stays for T475 (the classifier no longer raises it; `E0206` and `E0413` come from the checker's reading of a probe function); `std::spice`'s `FluxLink` declares its quantities `LinkedCurrent` and `CoupledFlux` and no probe function, so its IR quantities carry an empty `access`. The built-in derive arm is T144's (its Note).
**Note** (2026-12-14, the 4c implementer, after the verification of T472 and T473): the first Note's "every nature of `std` and of the designs is written by capability" was false at `b8beb2c12`: `std::spice`'s `FluxLink` (`std/spice/passive/inductor.msl`) and the designs of `tests/types_analog/natures.rs`, `tests/elab_structure/structure.rs` (`Heat`), `tests/types_modules/entry_points.rs` (`T`) and the doc example of `src/lib.rs` still wrote fields. This task's commit (`57792abf6`) rewrites every one of them by capability; a nature written with a body is left only in the tests whose subject is its refusal (`tests/msl/parser.rs`, `tests/msl/errors.rs`, the `resolve:` case of `tests/types_analog/natures.rs`).
**Where**: `crates/piperine-language/src/msl/parser/msl.rs`
**Depends on**: T473
**Requirement**: NAME-16, NAME-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C49 (NAME-03 AC 2): `traits::name03_ac2_give_engine_impl_exactly_four_traits_fn` passes (`lang-types-generics`)
- [x] C412 (NAME-16 AC 1): `parser::name16_ac1_nature_n_written_accept_body_refused_parse` passes (`lang-msl`)
- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`, `crates/piperine-language/tests/types_generics/traits.rs`; the specification's guards
**Gate**: Build; Run lang-msl; Run lang-types-generics; Run lang-spec
**Commit**: `feat(lang): a nature has no body`

---

### Phase 4d: Names by declaration identity

#### T144: Language items by declaration identity

**What**: `LanguageItem::PATHS` links each intrinsic declaration to its engine body by identity; `BUILTINS` and `BuiltinRole` (`pom/builtin.rs:26`) are deleted; a `std` item named by its short name, its full path or a re-export is one item.
**Note** (2026-12-14, found by the 4c implementer): nothing of T132 is left to this task beyond its own text; `Nature`, `Potential`, `Flow`, `Discrete` and the carrier traits still resolve through `BuiltinRole::NatureBound` and the probe roles of `potential` and `flow` through `LanguageItem::probe_role`, which this task links by declaration identity.
**Note** (2026-12-14, ruling of the orchestrator on the 4c implementer's finding): the built-in arm of the derive table (`types/traits/derives.rs`, `DerivedTrait::implements`: `Clone`, `Copy`, `Eq`, `Ord`, `Hash` and `Debug` of `bool`, the integers, the floats, `str` and `()`) contradicts H.8 rule 7, and the general rule wins: this task writes those impls in `std` (`std/numbers.msl`, or the `std` file that owns each type) and deletes the built-in arm, with the other compiler-given builtins it deletes.
**Where**: `crates/piperine-language/src/pom/builtin.rs`
**Depends on**: T131, T132, T133, T134, T135, T136, T137, T138, T139, T140, T141, T142, T143, T508
**Requirement**: NAME-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C41 (NAME-01 AC 1): `resolve::name01_ac1_resolve_name_model_keyword_appendix_declaration_crate` passes (`lang-pom`)
- [x] C42 (NAME-01 AC 2): `resolve::name01_ac2_item_provided_engine_std_declare_extern_intrinsic` passes (`lang-pom`)
- [x] C44 (NAME-01 AC 4): `resolve::name01_ac4_std_item_named_short_name_full_path` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/pom/resolve.rs`
**Gate**: Build; Run lang-pom
**Commit**: `refactor(lang): language items by declaration identity`

---

#### T145: `CORE_NAMES` goes; the prelude is shadowed

**What**: Delete `CORE_NAMES` (`pom/resolve/scopes.rs:69`); a local item or binding named `Nature`, `str`, `bool`, `u8` shadows the prelude as any import does.
**Where**: `crates/piperine-language/src/pom/resolve/scopes.rs`
**Depends on**: T144
**Requirement**: NAME-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C45 (NAME-01 AC 5): `resolve::name01_ac5_local_item_binding_has_name_prelude_item` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/pom/resolve.rs`
**Gate**: Build; Run lang-pom
**Commit**: `refactor(lang): the prelude is an ordinary import`

---

#### T146: `uN`, `iN`, `fN`, `usize`, `isize`

**What**: A `PreludeFamily` answer resolves `uN`, `iN`, `fN`, `usize`, `isize` to `UInt<N>`, `Int<N>`, `Float<N>`, `UInt<64>`, `Int<64>` as a resolution link; the POM keeps the name as written.
**Note** (2026-12-14, the T144 implementer): deleting `BUILTINS` left `u8` and its kin no other way to resolve, so T144 landed the answer: `PomResolution::PreludeFamily { declaration, width }`, written by `LanguageItems::prelude_family` after every scope and the prelude (`pom/resolve/context.rs`, `scope_lookup`), the family read by identity (`NumberFamily::of_name`, `pom/language_items.rs`). What is left to this task is its criterion C47 and, if it still reads better, the move of the answer into `prelude_family.rs`.
**Note** (2026-12-14, the T144 verifier): `const N: usize` and `const N: u64` are different const types (`ConstType::Integer` compares the written name), inconsistent with `usize` = `UInt<64>`; and `const B: usize = f(1usize)` is P0001 "integer type `usize` is not supported yet". Both are this task's: the family answer is the one place that says what `usize` is.
**Where**: `crates/piperine-language/src/pom/resolve/prelude_family.rs`
**Depends on**: T144
**Requirement**: NAME-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C47 (NAME-02 AC 2): `resolve::name02_ac2_model_writes_un_fn_usize_isize_resolve` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/pom/resolve.rs`
**Gate**: Build; Run lang-pom
**Commit**: `feat(lang): the integer names as a prelude family`

---

#### T147: No probe by simple name

**What**: Delete `CallClass::Probe` by simple name (`pom/resolution.rs:37`); a probe is a call of the `std` function its path resolves to. (Amendment A4: `v`, `i`, `temp` and `pwr` become declared functions of `std::carriers` in T472 and the access-alias table goes in T475; this task deletes the class by simple name and nothing else.)
**Where**: `crates/piperine-language/src/pom/resolution.rs`
**Depends on**: T144
**Requirement**: NAME-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `resolve::a_probe_is_its_std_function_by_any_path` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/pom/resolve.rs`
**Gate**: Build; Run lang-pom
**Commit**: `refactor(lang): probes resolved by declaration`

---

#### T148: `E0125`: the `std` privilege

**What**: `extern "intrinsic"` or `#[stage]` written outside `std` is `E0125`.
**Where**: `crates/piperine-language/src/pom/resolve/privilege.rs`
**Depends on**: T144, T128
**Requirement**: NAME-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C43 (NAME-01 AC 3): `resolve::name01_ac3_extern_intrinsic_stage_written_outside_std_report` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/pom/resolve.rs`
**Gate**: Build; Run lang-pom
**Commit**: `feat(lang): e0125 for intrinsics outside std`

---

#### T149: `E0457`: nothing is named `gnd`

**What**: An item of any kind, a port, a signal, a `let`, a param, a function or closure parameter, a loop variable or a pattern binding named `gnd` is `E0457`; `Nature` and `str` leave the row.
**Where**: `crates/piperine-language/src/pom/resolve/reserved.rs`
**Depends on**: T129
**Requirement**: NAME-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C59 (NAME-05 AC 2): `resolve::name05_ac2_item_any_kind_port_signal_let_param` passes (`lang-pom`)

**Tests**: unit: `crates/piperine-language/tests/pom/resolve.rs`
**Gate**: Build; Run lang-pom
**Commit**: `feat(lang): e0457 for any binding named gnd`

---

#### T150: `gnd` reads the reference node

**What**: `gnd` where a value name is read, in a `fn` included, is the reference node of every continuous nature; `v(gnd, a)` is the negated potential of `a`, `v(gnd)` is `0.0`; a node with no path to `gnd` fails the operating point with `E0503`.
**Where**: `crates/piperine-language/src/elaboration/analog/ground.rs`
**Depends on**: T149
**Requirement**: NAME-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C58 (NAME-05 AC 1): `ground::name05_ac1_gnd_read_where_value_name_read_fn` passes (`lang-elab-analog`)
- [x] C61 (NAME-05 AC 4): `ground::name05_ac4_model_writes_v_gnd_give_negated_potential` passes (`lang-elab-analog`)
- [x] C62 (NAME-05 AC 5): `ground::name05_ac5_analog_design_has_node_no_path_gnd` passes (`api-analyses`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/ground.rs`, `crates/piperine-api/tests/analyses/ground.rs`
**Gate**: Build; Run lang-elab-analog; Run api-analyses
**Commit**: `feat(lang): gnd as the reference node everywhere`

---

#### T151: The two allowance files reach zero

**What**: Delete `builtins_not_declared_in_std.tsv` and `std_items_found_by_spelling.tsv` once no row is left (R-13).
**Where**: `crates/piperine-repository-guards/allowances/piperine-language/builtins_not_declared_in_std.tsv`
**Depends on**: T145, T147, T146
**Requirement**: NAME-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes with both files deleted (the ratchets of `ownership` and `naming`)

**Tests**: the guards' ratchets
**Gate**: Build; Run guards-suite
**Commit**: `test(guards): no builtin is found by spelling`

---

### Phase 4e: Method lookup and coherence

#### T152: `MethodLookup`: one rule for `x.f(..)`

**What**: `MethodLookup::candidates(receiver, name, calling_crate)`: the inherent impls of `T`, then the trait impls of `T` the calling crate can see, in scope or not; an impl in a crate it does not depend on is no candidate; `has_closed_methods` and the special rules of `CalleeMethod` (`types/callee.rs:259-277`) go.
**Where**: `crates/piperine-language/src/types/traits/lookup.rs`
**Depends on**: T144
**Requirement**: NAME-06
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C63 (NAME-06 AC 1): `lookup::name06_ac1_x_f_called_x_t_take_first` passes (`lang-types-generics`)
- [x] C69 (NAME-06 AC 7): `lookup::name06_ac7_trait_impl_exists_crate_calling_crate_does` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): method lookup by rank`

---

#### T153: The ranks of a reference and of an `Event`

**What**: A reference that reads `V` and an `Event` in a guard or a reaction body try the two ranks of the nature or `Event` first, then those of `V` or `bool`.
**Where**: `crates/piperine-language/src/types/traits/reference_ranks.rs`
**Depends on**: T152
**Requirement**: NAME-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C64 (NAME-06 AC 2): `lookup::name06_ac2_x_reference_reads_value_type_v_event` passes (`lang-types-generics`)
- [x] C385 (edge case 9): `lookup::edge9_tr_f_x_written_x_carrier_tr` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): the nature's rank before the value's`

---

#### T154: `E0164`: two candidates of one rank

**What**: Two candidates of one rank are `E0164` naming both; `Tr::f(x)` selects one; G.67 is closed. Lands the ranks of Part I §3.7.8 (method lookup by rank; draft `amendment/part_i_values.md`) and the `E0164` row of the error table of Part I (two candidates of one rank in the lookup of a method on a value, §3.7.8), with no row of `code_owners.tsv` and no entry of GAPS §10, because the code is raised in the same commit, and lands the text of `index.md` §0.10 row 28 (method lookup in ranks, `E0164`; draft `amendment/index.md`) and Appendix G.67 closed (draft `amendment/appendix_g_scope.md`), held back from phase 0. Lands also what phase 4a held back because it names the second rank: the clause of §3.2.3 "so it cannot make an `E0164`" (a `Lift` never makes two candidates of one rank), and in Part IV §13 rules 2 and 9 the reading of an `Event` as a `bool` by the second rank of the lookup of §3.7.8 (the candidates of `Event` first, then those of `bool`) (drafts `amendment/part_i_values.md`, `amendment/part_iv_behavior.md`).
**Where**: `crates/piperine-language/src/types/traits/ambiguity.rs`
**Depends on**: T152
**Requirement**: NAME-06, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C65 (NAME-06 AC 3): `lookup::name06_ac3_one_rank_holds_two_candidates_report_e0164` passes (`lang-types-generics`)
- [x] C390 (edge case 14): `lookup::edge14_library_implements_trait_function_changed_bit_u8` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): e0164 for an ambiguous method`

---

#### T155: `E0162`: overlapping inherent impls, repeated generic names

**What**: Two inherent impls whose headers overlap (§3.7.6) that declare one function name are `E0162` at the second; a generic parameter list that repeats a name is `E0162`.
**Where**: `crates/piperine-language/src/types/traits/inherent_overlap.rs`
**Depends on**: T152
**Requirement**: NAME-06, NAME-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C51 (NAME-03 AC 4): `generics::name03_ac4_generic_parameter_list_repeats_name_report_e0162` passes (`lang-types-generics`)
- [x] C66 (NAME-06 AC 4): `lookup::name06_ac4_two_inherent_impl_s_whose_headers_overlap` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): e0162 for overlapping inherent functions`

---

#### T156: `E0131` retired: the carrier method names are free

**What**: A function named `changed`, `prev`, `others` or `inflow` in any impl is accepted; on a nature it hides the carrier method, still callable as `Changes::changed(x)`. `CARRIER_METHOD_NAMES` (`types/traits/coherence.rs:13`) goes.
**Note** (2026-12-14, the T144 verifier): `CARRIER_METHOD_NAMES` (`types/traits/coherence.rs:13`) still emits the retired `E0131` by spelling (Q14); this task deletes it.
**Where**: `crates/piperine-language/src/types/traits/coherence.rs`
**Depends on**: T152, T133
**Requirement**: NAME-06, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C67 (NAME-06 AC 5): `carrier_methods::name06_ac5_function_named_changed_prev_others_inflow_declared` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/carrier_methods.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `refactor(lang): carrier method names are free`

---

#### T157: `encode`, `decode`, `WIDTH` by lookup

**What**: `encode`, `decode` and `WIDTH` on a concrete type that implements `Repr` resolve by `MethodLookup`.
**Where**: `crates/piperine-language/src/types/traits/repr_members.rs`
**Depends on**: T152
**Requirement**: NAME-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C68 (NAME-06 AC 6): `lookup::name06_ac6_encode_decode_width_used_concrete_type_implements` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `refactor(lang): repr members by lookup`

---

#### T158: `E0187`: intrinsic traits take impls in `std` alone

**What**: An impl of an intrinsic trait (`Nature`, `Fn`, `Integer`, `RecordValue`, `TableRow`, `As`, `Changes`, `Shared`, `Conserved`) outside `std` is `E0187`.
**Where**: `crates/piperine-language/src/types/traits/intrinsic_impls.rs`
**Depends on**: T132, T133
**Requirement**: NAME-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C48 (NAME-03 AC 1): `traits::name03_ac1_crate_other_than_std_writes_impl_intrinsic` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/traits.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): intrinsic traits are implemented in std`

---

#### T159: A probe call against `P: Probe`

**What**: A probe call is a call of `potential`, of `flow`, or of a function whose body is one such call (`v`, `i`, `temp`, `pwr` and a user's own, amendment A4). A probe call checked against a `P: Probe` bound is the reference to its branch; anywhere else its `f64` value, so `let x = v(a); ddx(e, x)` is `E0451`.
**Where**: `crates/piperine-language/src/types/analog/probe_bound.rs`
**Depends on**: T132
**Requirement**: NAME-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C52 (NAME-03 AC 5): `analog::name03_ac5_probe_call_checked_against_p_probe_bound` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/analog.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): a probe against a probe bound is its branch`

---

#### T160: `changed()` and `prev()` on parts and params

**What**: `changed()` and `prev()` on a field or an element of a discrete carrier, or on a param name, give the change or previous value of that part.
**Where**: `crates/piperine-language/src/types/carrier/carrier_methods.rs`
**Depends on**: T156
**Requirement**: NAME-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C54 (NAME-04 AC 2): `carrier_methods::name04_ac2_changed_prev_called_field_element_discrete_carrier` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/carrier_methods.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): changed and prev on parts of a carrier`

---

#### T161: No impl: `E0230`, `E0224`, `E0243`, `E0211`

**What**: A carrier method on a receiver with no impl is `E0230` (`changed`, `prev` on a node), `E0224` (`others` on a one-driver carrier), `E0243` (`inflow` on what is no port or has no flow), `E0211` (an array of carriers or a bundle); the `Method{Prev,Others}OnThisReceiver` rows are deleted.
**Note** (2026-12-14, the T144 verifier): `LanguageItems::carrier_method` resolves `changed`, `prev`, `others` and `inflow` on any carrier, whether or not its nature implements `Changes`, `Shared` or `Conserved`; that is looser than §0.11 S13 ("which the impls of std give the natures that have it"). The lookup is tightened to the impls here.
**Note** (2026-12-15, the T153 to T155 verifier, finding E): `ImplTable::carried` answers `None` for a nature argument that is not a primitive, a struct or an enum, which `applies` reads as "every carrier"; that is a false `E0162` for `impl Bit<u8>` beside `impl Bit<[bool; 2]>`. The root is fixed here.
**Where**: `crates/piperine-language/src/types/carrier/missing_impls.rs`
**Depends on**: T160
**Requirement**: NAME-04, REF-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C55 (NAME-04 AC 3): `carrier_methods::name04_ac3_carrier_method_called_receiver_no_impl_report` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/carrier_methods.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): the codes of a carrier method with no impl`

---

#### T524: The built-in and derived types implement `Repr`

**What**: Per §2 (the table and rule 8) and §22.7 rule 1, the built-in types and the types with `#[derive(Repr)]` implement `Repr`, but `x.encode()` on a `u8` or on a derived struct is `E0161`, and `Repr::encode(5u8)` is `E0187` with a false "does not implement" message (`u8::WIDTH` already types). One rule closes both: `std` writes `impl Repr` for `bool` and the numbers in MSL (as the H.8 impls T144 wrote in `std/numbers.msl`), and `#[derive(Repr)]` adds its impl to the impl table, so the one `MethodLookup` finds both, with no special arm. Also (the verifier's F2): `Changes::prev(x)` and `Changes::changed(S { .. })` on a non-carrier are `E0187` per §3.7.8, where today they are `P0001` (owner `Unswept`).
**Where**: `crates/piperine-language/src/types/traits/repr_members.rs`
**Depends on**: T157
**Requirement**: NAME-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C68 (NAME-06 AC 6): `lookup::name06_ac6_encode_decode_width_on_builtin_and_derived_types` passes, `encode`, `decode` and `WIDTH` on a `u8` and on a derived struct, by method, by path and by `WIDTH` (`lang-types-generics`)
- [x] `lookup::a_carrier_trait_path_call_on_a_non_carrier_is_e0187` passes: `Changes::prev(x)` and `Changes::changed(S { .. })` are `E0187` (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): built-in and derived types implement repr`

---

#### T475: Probes carry bounds; a generic over a nature is checked in its definition

**What**: `potential` asks `N: Continuous` and `flow` asks `N: Conservative` (`std/core.msl`); the access-alias table and the lookup "by the nature of `a`" are deleted, a probe being the `std` function its path resolves to (T147); a probe or a carrier method on a value of type `N` in a generic module is checked once, in the definition, against the bounds of `N`, and a use no bound gives is `E0187`; `E0206` is retired. This replaces the removed T162 (a check per instantiation, exception 10, CD-2), which amendment A4 reversed. Lands the text of Part II §4 rule 11 (the bounds; the Part II draft's rule 11 is superseded and not landed), of §6's probe table and rules 4 and 10, the row `E0206` (retired), and of §22.8.1's capability traits, §22.8.2's and §14.1's bounded `potential` and `flow`, the index of §22, §11's contribution target and §14's sentence on probe functions (11.42) (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Note** (2026-12-14, found by the 4c implementer): T472 landed the probe as a call of a `std` function bounded by its quantity (`v<N: Potential<Voltage>>`, the bounds of the first parameter deciding which natures it reads, `pom/capabilities.rs`, `types/analog/probe_functions.rs`); a miss is still `E0206`, or `E0413` for a flow contribution, and becomes `E0187` here. The deletion of the access-alias table moves to T474, which removes the `access` key it reads.
**Note** (2026-12-14, from the verification of T472 and T473, candidates C1 and C3): the parameters of a generic `impl` that its self type does not fix are not checked soundly, and this task owns the fix, since a bound such as `impl<Q: X, N: Potential<Q>>` needs it. (1) `BoundCheck::is_impl_parameter` (`types/generics/bounds.rs`) accepts any argument for such a parameter and ignores its own bound. Two probes are accepted on `main` and on `sc-4c` alike: `impl<T> W<T> { fn f<U: Conv<T>>(self, u: U) -> f64 { 1.0 } fn g(self) -> f64 { self.f(1u16) } }` with only `impl Conv<u8> for u16`, and `W<B>.need(3u8)` with only `impl Has<A> for u8`. Each is an unsatisfied bound to refuse. (2) `ExpressionTyping::impl_substitution` (`types/value/methods.rs`) unifies only the receiver with the self type, so a parameter that only a method's argument fixes is `E0181`: `let a: u8 = 3; let k: u3 = 1; a.shl(k)` (`impl<const N: usize, const M: usize> Shl<UInt<M>> for UInt<N>`) gives `E0181` "cannot infer the const parameter `M` of `shl`", where `a << k` checks. Before the shifts were written in `std`, base gave `E0161` here. §1.4.4 and H.10 make the call valid, so the fix unifies the method's parameters with the arguments and selects the `impl` among `Shl<UInt<M>>` and `Shl<Int<M>>` by them. The test pins that `a.shl(k)` checks and types as `a << k` does.
**Note** (2026-12-14, from the verification of phase 3b): one general rule closes these, and this task owns it: a device's port list is checked in its definition, whatever its placement, a port of a nature or of an array of natures (a nature parameter included, at any depth) being a carrier port and every other type `E0324` (§8.1.4). The verifier's findings are its scope. (a) A bare port `x: T` whose `T` is no nature is `P0001` "value input port of type `T`" (the `other` arm of `port_type_of`, `types/carrier/carrier.rs`), where §8.1.4 says `E0324`; its row in `refusal/forms.rs` (`DigitalForm::ValueInputPortOfType`) names `GAPS.md` L87 as owner, which is mislabelled (L87 is a value input of module type): the owner is this task. (b) `ps: [N; 2]` with `N: Nature` is typed as a composite value, not a carrier (`CheckedType::is_carrier_element` ignores a nature parameter), so reading `ps[0]` is `P0001` at elaboration. (c) A nested `[[N; 2]; 2]` or `[[T; 2]; 2]` gives `E0181` and `P0001` `InsideArray`. (d) A device no module places gets no `E0324`. (e) `ports::an_array_port_of_a_nature_parameter_is_not_e0324` is tightened to `assert_eq!` on the exact code sets: `[]` for the flat `N` cases, `["E0324"]` for the `T` cases, and for the nested `N` case `["E0181", "P0001"]` today, which becomes what (c) makes it.
**Where**: `crates/piperine-language/src/types/generics/nature_bounds.rs`
**Depends on**: T161, T473
**Requirement**: NAME-15, NAME-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C56 (NAME-04 AC 4): `generic_modules::name04_ac4_probe_carrier_method_checked_definition_bounds_n` passes (`lang-types-generics`)
- [x] C409 (NAME-15 AC 2): `carriers::name15_ac2_v_written_nature_without_potential_voltage_e0187` passes (`lang-types-carriers`)
- [x] C410 (NAME-15 AC 3): `generic_modules::name15_ac3_generic_module_n_continuous_checked_once_definition` passes (`lang-types-generics`)
- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generic_modules.rs`, `crates/piperine-language/tests/types_carriers/carriers.rs`
**Gate**: Build; Run lang-types-generics; Run lang-types-carriers; Run lang-spec
**Commit**: `feat(lang): probes bounded by the nature's capability`

---

#### T163: Several `impl Resolve<X, V>` on one nature

**What**: A drive picks its `Resolve` impl by the type it drives; two driven types on one carrier are `E0225`; a literal several impls accept is `E0181`.
**Where**: `crates/piperine-language/src/types/carrier/resolve_choice.rs`
**Depends on**: T152
**Requirement**: NAME-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C57 (NAME-04 AC 5): `carriers::name04_ac5_nature_has_several_impl_resolve_x_v` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/carriers.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): choose a resolve impl by the driven type`

---

#### T164: Natures connect by type or by the quantity of their impls

**What**: A connection checks two natures as one type, and two continuous natures by the `Q` of their impls of `Potential<Q>` and, where both have one, of `Flow<Q>` (exception 2, restated on the traits by amendment A4), as one rule; two quantities declared apart with the same spelling are two types and do not connect, and the row of `compat_ledger.tsv` for that case gets its test.
**Note** (2026-12-14, found by the 4c implementer): the rule landed with T472 (`NatureRules::compatible`, `QuantityIdentity`), which needed it because `VSignal` meets `Electrical` through it; what is left here is the place the task names (`nature_identity.rs`), the test of two quantities declared apart with one spelling, and its row of `compat_ledger.tsv`.
**Where**: `crates/piperine-language/src/types/carrier/nature_identity.rs`
**Depends on**: T144, T470
**Requirement**: EXC-01, NAME-16
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C313 (EXC-01 AC 3): `carriers::exc01_ac3_connect_discrete_natures_name_continuous_natures_quantity` passes (`lang-types-carriers`)
- [x] C414 (NAME-16 AC 3): `carriers::name16_ac3_two_continuous_natures_one_q_connect` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/carriers.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `test(lang): nature identity at a connection`

---

#### T165: Visibility at every member access

**What**: A private field read, written in a struct expression or named in a struct pattern, a private method or associated item used from outside its module, is `E0161`.
**Where**: `crates/piperine-language/src/types/value/visibility.rs`
**Depends on**: T152
**Requirement**: VIS-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C291 (VIS-01 AC 1): `visibility::vis01_ac1_private_field_read_written_struct_expression_named` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/visibility.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): visibility at every member access`

---

#### T166: Inherent impls belong to the type's crate

**What**: An inherent impl outside the crate that declares the type, a nature included, or on a primitive type or a type form outside `std`, is `E0187`; `E0131`, `E0132`, `E0134` are retired. Lands the text of Part I §3.1.9 (the `impl` on a nature or a bundle), its two Resolutions and the retirement of `E0132` and `E0134` (the `E0132` row leaves the error table, `E0134` becomes a row of Appendix G; draft `amendment/part_i_values.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/types/traits/inherent_coherence.rs`
**Depends on**: T156
**Requirement**: VIS-02, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C292 (VIS-02 AC 1): `traits::vis02_ac1_inherent_impl_written_outside_crate_declares_type` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/traits.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): inherent impls in their type's crate`

---

#### T167: Trait impls: foreign traits, overlap

**What**: A crate implements a trait of another crate for its own module, nature or alias; two impls of one trait that apply to some type, defaults applied and a derive counted, are `E0187`.
**Where**: `crates/piperine-language/src/types/traits/trait_coherence.rs`
**Depends on**: T166
**Requirement**: VIS-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C293 (VIS-02 AC 2): `traits::vis02_ac2_crate_implements_trait_another_crate_own_module` passes (`lang-types-generics`)
- [x] C294 (VIS-02 AC 3): `traits::vis02_ac3_two_impls_one_trait_apply_some_type` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/traits.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): trait impl coherence`

---

#### T168: Every declaration is checked

**What**: `check` of a crate drives every declaration, used or not, and reports its errors.
**Where**: `crates/piperine-language/src/types/crate_check.rs`
**Depends on**: T152
**Requirement**: VIS-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C295 (VIS-03 AC 1): `model::vis03_ac1_crate_checked_check_declaration_used_not_report` passes (`lang-types-modules`)

**Tests**: unit: `crates/piperine-language/tests/types_modules/model.rs`
**Gate**: Build; Run lang-types-modules
**Commit**: `feat(lang): check every declaration of a crate`

---

#### T502: `_` in the signature of a trait method is `E0181`

**What**: `_` in the signature of a trait method, `trait TU { fn m(self) -> _; }`, is `E0181` with the message of an item signature (§1.2.12), as it is for a `fn`, a method of an `impl`, a `const` and a field; today it is accepted with no diagnostic (found by the phase 2 verification V23R11, 2026-12-13).
**Where**: `crates/piperine-language/src/types/value/lowering.rs`
**Depends on**: T152
**Requirement**: CALL-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `control::an_underscore_in_a_trait_method_signature_is_e0181` passes (`lang-types-patterns`)

**Tests**: integration: `crates/piperine-language/tests/types_patterns/control.rs`
**Gate**: Build; Run lang-types-patterns
**Commit**: `fix(lang): an underscore in a trait method signature is e0181`

---

#### T509: The attributes of a match arm are checked

**What**: The attributes of a `match` arm (`match_arm ::= attrs pat …`, B.3.7) go through the same check as those of a declaration or a statement: an attribute whose A.1 row does not name the site is `E0904` (`match a { #[bogus] 0 => 1.0, _ => 2.0 }`, `#[inline]` on an arm), and a doc comment or `#[doc]` on an arm checks clean (A.4 rule 1 names a match arm). Today `AttributeCatalogue::misplaced` walks only declarations and statements, so any attribute on an arm is accepted with no diagnostic (found by the phase 4b verification, 2026-12-13).
**Where**: `crates/piperine-language/src/types/attributes.rs`
**Depends on**: T152
**Requirement**: DIAG-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `structure::an_attribute_on_a_match_arm_is_checked` passes (`lang-types-modules`)

**Tests**: integration: `crates/piperine-language/tests/types_modules/structure.rs`
**Gate**: Build; Run lang-types-modules
**Commit**: `fix(lang): check the attributes of a match arm`

---
### Phase 4f: The one binder and expected types

#### T525: A bound met through a supertrait compares its arguments

**What**: `BoundCheck::satisfies_trait` (`types/generics/bounds.rs:89`) accepts a type parameter whose own bound reaches the asked trait through a supertrait (`supertrait_of_a_bound`, `bounds.rs:250`) whatever the arguments of either. The supertrait clause gives exact arguments: `pub trait Resolve<X: Repr, V: Repr = X>: Discrete<V>` (`std/traits.msl:99`) makes `W: Resolve<u16>` meet `Discrete<u16>` and nothing else. One rule: walking a bound's supertraits substitutes the bound's own arguments (a default included, `V = X`) into each supertrait clause, and the asked trait is met when one reached clause names it with arguments that fit (`argument_fits`, as `own_bound_fits` does for an own bound). Found by the verification of phase 4e round 3 (`v4e-main3`, finding (c)): the input `module In<T: Discrete<u8>>(in t: T, in clk: Bit, out q: Bit<u8> = 0) {}` with `digital<T> for In<T> { on clk.rise() { q <- t.prev() + 1; } }`, placed as `let i = In(w, clk, q);` inside `module Out<W: Nature + Resolve<u16>>(w: W, in clk: Bit, out q: Bit<u8> = 0)` (a nature `Uw` with `impl Discrete<u16>` and `impl Resolve<u16>` placed at the top), meets the bound `T: Discrete<u8>` falsely and is refused only later by a misleading `E0251` ("a carrier of `W` is connected to a port of `W`"); it must be `E0187` at the placement, naming `W` and the bound `Discrete<u8>`, with no `E0251`. The same walk gives the `V` of a supertrait to a blanket impl: the control `trait Q2<V> { fn zz(self) -> u8; }`, `impl<V, N: Discrete<V>> Q2<V> for N`, and `w.zz()` on `W: Nature + Resolve<Driven>` gives `E0181` "cannot infer `V`" on b968616bb; it is `E0161` again (no impl reaches `W` until the supertrait's `V` is read), or clean if the walk fixes `V = Driven`, whichever §3.7.8 and §3.8 give; the test states which and why.
**Where**: `crates/piperine-language/src/types/generics/bounds.rs`
**Depends on**: T152, T475
**Requirement**: NAME-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `lookup::a_bound_met_through_a_supertrait_compares_its_arguments` passes: `In<T: Discrete<u8>>` placed in `Out<W: Nature + Resolve<u16>>` is `E0187` at the placement and no `E0251`; with `Resolve<u8>` it checks clean; `w.zz()` on the control is the code the test states (`lang-types-generics`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `fix(lang): compare supertrait arguments when a bound is met`

---

#### T526: A bound argument that names a primitive is the primitive

**What**: `BoundCheck::bound_argument` (`types/generics/bounds.rs:150-164`) reads a plain path to a declaration with no generics as `CheckedType::Struct(nominal)`, so that a bound names a type without typing its fields. Since T144 the primitives are declarations of `std` (`extern "intrinsic" struct bool`), so `Resolve<bool>` in a bound reads as the nominal struct `bool` and never equals the `CheckedType::Bool` an `impl Resolve<bool>` gives: the bound is never met. One rule: a path that resolves to a primitive's declaration reads as that primitive's type (the type `lower_type` gives the same path), in a bound and in an impl's trait arguments alike; the nominal shortcut stays for a user struct or enum. Found by the verification of phase 4e round 3 (`v4e-main3`, finding 3; the same on 8143741ce): `module Out<W: Nature + Resolve<bool>>(w: W) {}` with `pub nature Qw; impl Discrete<bool> for Qw {} impl Resolve<bool> for Qw { fn resolve<const N: usize>(drives: [bool; N]) -> bool { true } }`, placed with `signal n: Qw;`, gives "`Qw` does not satisfy the bound `Resolve<bool>`", where `Resolve<u8>`, `Resolve<u16>` and `Resolve<Driven>` pass. §4 rule 8's own `AndWire` (`part_ii_carriers.md:98-100`) placed under such a bound would be refused.
**Where**: `crates/piperine-language/src/types/generics/bounds.rs`
**Depends on**: T152
**Requirement**: NAME-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `lookup::a_bound_argument_that_names_a_primitive_is_the_primitive` passes: `Qw` placed in `Out<W: Nature + Resolve<bool>>` checks clean, §4 rule 8's `AndWire` placed in the same `Out` checks clean, and a nature with `impl Resolve<u8>` placed there is `E0187` (`lang-types-generics`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `fix(lang): a bound argument naming a primitive is the primitive`

---

#### T527: A carrier of a primitive with no initial value, generic or not

**What**: The verification of phase 4e round 3 (`v4e-main3`, finding 4; the same on 8143741ce) reports a false `E0187` "`q` has no initial value and its type `u8` does not implement `Default`" for `out q: Bit<u8>` with no initial value in a generic module (`module In<T: Nature + Discrete<u8>>(in t: T, in clk: Bit, out q: Bit<u8>) {}` with `q <- t.prev() + 1` in a reaction), and asks that the primitives' `Default` be found. Where it comes from: `ModuleTyping::missing_initial_values` (`types/module/module.rs:712`) asks `TraitTyping::implements(u8, Default)` (`types/traits/derives.rs:101-105`), which asks `BoundCheck::impl_exists` (`types/generics/bounds.rs:174`) for an `impl Default` that applies to `u8`; `std` writes none (`std/numbers.msl` writes `PartialEq`, `PartialOrd`, `Eq`, `Ord`, `Debug`, `Hash` and the operators for `UInt<N>`, no `Default`), so none is found. The same `E0187` is given in a plain module (`module In(in t: Bit<u8>, in clk: Bit, out q: Bit<u8>) {}`, the same reaction): it is not a generic-module fault. Read against the spec it is not false either: §3.3.4 and Appendix H.8 rule 4 say "`bool`, `UInt<N>`, `Int<N>`, `Float<N>` and `str` do not implement `Default`" and "`u8::default()` is `E0187` naming the type"; a reaction's commit is a delayed definition, which §3.3.4 does not count as the initial value; the spec index row 36 says the same. So the code follows the spec, and finding the primitives' `Default` would be a spec amendment for the user, not a fix. This task pins the rule as the spec states it, so the reading cannot drift: the generic and the plain module give one `E0187` naming `q` and `Default`, `out q: Bit<u8> = 0` checks clean in both, and `u8::default()` is `E0187` naming `u8`. If the user amends H.8 rule 4 instead, this task becomes the `impl Default` of the primitives in `std/numbers.msl` with those amended rows.
**Where**: `crates/piperine-language/tests/types_modules/model.rs`
**Depends on**: T152
**Requirement**: NAME-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `model::a_carrier_of_a_primitive_with_no_initial_value_is_e0187_generic_or_not` passes: the generic and the plain module each give one `E0187` naming `q` and `Default`, both are clean with `= 0`, and `u8::default()` is `E0187` naming `u8` (`lang-types-modules`)

**Tests**: integration: `crates/piperine-language/tests/types_modules/model.rs`
**Gate**: Build; Run lang-types-modules
**Commit**: `test(lang): a primitive carrier with no initial value is e0187`

---

#### T169: One binder for every call

**What**: `bind_arguments` (`types/value/call.rs`) binds functions, methods by dot and by path, constructors, core primitives and connections: positional, then the optional parameters (the maximal trailing run whose type implements `Omittable`) by name or left out, a named one skipping earlier ones; `core_module_call`, `core_function_call` checks of binding go.
**Where**: `crates/piperine-language/src/types/value/call.rs`
**Depends on**: T152, T138
**Requirement**: CALL-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C223 (CALL-01 AC 1): `calls::call01_ac1_function_method_written_x_f_t_f` passes (`lang-types-values`)
- [x] C386 (edge case 10): `calls::edge10_fn_f_u8_b_u8_c_u8` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/calls.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `refactor(lang): one argument binder`

---

#### T170: An omitted parameter is `Omittable::omitted()`

**What**: A left-out optional parameter's value is `Omittable::omitted()`; `Option` is the one `std` type that implements it; the checker's rule that names `Option` for omission goes.
**Where**: `crates/piperine-language/src/types/value/omission.rs`
**Depends on**: T169
**Requirement**: CALL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C224 (CALL-01 AC 2): `calls::call01_ac2_optional_parameter_left_out_value_omittable_omitted` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/calls.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `refactor(lang): omission by the omittable trait`

---

#### T171: `Lift`: the one implicit conversion

**What**: An argument that does not unify goes through the one `P: Lift<U>` impl that accepts it, at a call argument, a connection or a param-block value only, one step, never at a bare type parameter; two impls `E0181`, none `E0180`; a unifying argument passes as it is.
**Where**: `crates/piperine-language/src/types/value/lift.rs`
**Depends on**: T170
**Requirement**: CALL-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C225 (CALL-01 AC 3): `calls::call01_ac3_argument_does_not_unify_parameter_s_type` passes (`lang-types-values`)
- [x] C226 (CALL-01 AC 4): `calls::call01_ac4_argument_unifies_parameter_s_type_pass_not` passes (`lang-types-values`)
- [x] C227 (CALL-01 AC 5): `calls::call01_ac5_consult_lift_only_argument_call_connection_placement` passes (`lang-types-values`)
- [x] C228 (CALL-01 AC 6): `calls::call01_ac6_parameter_s_type_bare_type_parameter_argument` passes (`lang-types-values`)
- [x] C387 (edge case 11): `calls::edge11_fn_g_b_u8_called_g_some` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/calls.rs` (a test per clause, R-16)
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): lift at argument positions`

---

#### T172: `E0140`, `E0141` for function values and constructors

**What**: A named argument to a `fn` pointer, an `Fn` bound, a closure or a constructor is `E0140` (`NamedArgumentOfConstructor` deleted); an omitted argument there is `E0141`.
**Where**: `crates/piperine-language/src/types/value/function_values.rs`
**Depends on**: T169
**Requirement**: CALL-01, REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C229 (CALL-01 AC 7): `calls::call01_ac7_named_argument_given_function_value_fn_pointer` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/calls.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): no named argument to a function value`

---

#### T173: Expected types flow inward

**What**: A literal, `None`, `[]`, `..`, a closure parameter, a generic constructor, a trait function with no `self` and an argument of a generic placement are checked against their expected type.
**Note** (2026-12-14, the T144 verifier): a type generic used as a value (`fn tg<T>() -> f64 { let y = T; 0.0 }`) checks clean for any `T`; it is refused where a value name is bound against its expected type.
**Where**: `crates/piperine-language/src/types/value/expected.rs`
**Depends on**: T169
**Requirement**: CALL-02
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C230 (CALL-02 AC 1): `expected_types::call02_ac1_literal_none_closure_parameter_generic_constructor_trait` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): expected types flow inward`

---

#### T174: Generic and const arguments from arguments and the expected type

**What**: Infer generic and const arguments from the arguments, the param block and the expected type; `W::<16>::mk(192)` types the literal as `Int<16>` (D-5, probe `f3.msl`).
**Where**: `crates/piperine-language/src/types/generics/inference.rs`
**Depends on**: T173
**Requirement**: CALL-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C231 (CALL-02 AC 2): `generics::call02_ac2_infer_generic_const_arguments_arguments_param_block` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generics.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `fix(lang): written generic arguments beat the literal`

---

#### T175: `E0181`: no type from a later use

**What**: The type of `None`, `[]` or a float literal fixed only by a later use is `E0181`; inference from later uses stays for the unsuffixed integer literal and the closure parameter.
**Where**: `crates/piperine-language/src/types/value/later_uses.rs`
**Depends on**: T173
**Requirement**: CALL-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C232 (CALL-02 AC 3): `expected_types::call02_ac3_type_none_float_literal_fixed_only_later` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): e0181 for a type from a later use`

---

#### T176: `_` in a type

**What**: `_` in the type of a `let`, of a closure or in an expression's generic arguments is filled by the expected type and inference; `_` in a signature is `E0181`.
**Where**: `crates/piperine-language/src/types/value/placeholders.rs`
**Depends on**: T174
**Requirement**: CALL-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C233 (CALL-02 AC 4): `expected_types::call02_ac4_written_type_let_closure_expression_s_generic` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): the type placeholder`

---

#### T503: `_` in a `let` or a closure annotation is inferred

**What**: `_` in the annotation of a `let` (`let y: _ = x`, `let a: [_; 2] = [x, x]`), of a closure parameter (`|y: _| y * 2.0`) and in the result of a closure (`|y: f64| -> _ { y }`) asks for the type to be inferred and is filled like the annotation left out (§1.2.12, §1.4.4); today each is `P0001` "inferred type `_`" (found by the phase 2 verification V23R11, 2026-12-13).
**Where**: `crates/piperine-language/src/types/value/lowering.rs`
**Depends on**: T173
**Requirement**: CALL-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `control::an_underscore_in_a_let_or_closure_annotation_is_inferred` passes (`lang-types-patterns`)

**Tests**: integration: `crates/piperine-language/tests/types_patterns/control.rs`
**Gate**: Build; Run lang-types-patterns
**Commit**: `feat(lang): an underscore in a let or closure annotation is inferred`

---
### Phase 4g: Operators, casts and Appendix H as calls

#### T177: Every operator a trait call

**What**: `types/value/operators.rs` types each operator as the call of its trait function, the path form `Add::add(a, b)` (D-10); the type lists go; no impl is `E0180` naming it, inside a generic body the missing bound; two impls with the same `Rhs` are `E0187` (H.10 rule 2), and two with different `Rhs` that both take the operands are `E0181` (D-6, 4g ruling).
**Where**: `crates/piperine-language/src/types/value/operators.rs`
**Depends on**: T139, T173
**Requirement**: NAME-07
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C70 (NAME-07 AC 1): `operators::name07_ac1_declare_add_sub_mul_div_rem_neg` passes (`lang-types-values`)
- [ ] C72 (NAME-07 AC 3): `operators::name07_ac3_operator_applied_operands_no_impl_report_e0180` passes (`lang-types-values`)
- [ ] C77 (NAME-07 AC 8): `operators::name07_ac8_two_impls_one_operator_differ_only_out` passes (`lang-types-values`)
- [ ] C389 (edge case 13): `operators::edge13_user_nature_implements_add_b_written_two` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/operators.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `refactor(lang): operators as trait calls`

---

#### T178: `str` order; no order on `bool`

**What**: `<`, `<=`, `>`, `>=` on two `str` order lexicographically by code point (std impl, run on today's paths); on two `bool` or two `Option<bool>` they are `E0180` naming `PartialOrd`.
**Where**: `crates/piperine-language/src/types/value/ordering.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [ ] C74 (NAME-07 AC 5): `values::name07_ac5_two_str_values_compared_order_them_lexicographically` passes (`lang-elab-values`)
- [ ] C75 (NAME-07 AC 6): `operators::name07_ac6_applied_two_bool_two_option_bool_values` passes (`lang-types-values`)

**Tests**: unit and integration: `types_values/operators.rs`, `elab_values/values.rs`
**Gate**: Build; Run lang-elab-values; Run lang-types-values
**Commit**: `feat(lang): order on str and none on bool`

---

#### T179: Float `%` at every width

**What**: `%` on two floats of one width (`f16`, `f32`, `f64`, `f128`) gives the truncated remainder with its derivative row.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/remainder.rs`
**Depends on**: T177, T94
**Requirement**: NAME-07
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C73 (NAME-07 AC 4): `number_widths::name07_ac4_applied_two_floats_one_width_f16_f32` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/number_widths.rs`
**Gate**: Build; Run parity-values
**Commit**: `feat(lang): float remainder at every width`

---

#### T180: The trait in the IR function name

**What**: An IR function's name includes its trait (CD-18); two traits that give one type a function of the same name both compile.
**Where**: `crates/piperine-ir/src/model/function_names.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: IR, TRANSPILER (names)
**Executor**: Sonnet

**Done when**:

- [x] C76 (NAME-07 AC 7): `generics::name07_ac7_two_traits_give_one_type_function_same` passes (`transpile-print`)

**Tests**: integration: `crates/piperine-transpile/tests/print/generics.rs`
**Gate**: Build; Run transpile-print
**Commit**: `fix(ir): a function's name includes its trait`

---

#### T181: `||` and `&&` typed through `LogicalOr` and `LogicalAnd`

**What**: `a || b` is typed as `LogicalOr::logical_or(a, || b)`, `a && b` likewise; an `Event` in a guard or a reaction body takes the second rank and reads `bool`.
**Where**: `crates/piperine-language/src/types/value/logical.rs`
**Depends on**: T177, T135, T153
**Requirement**: NAME-11
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C92 (NAME-11 AC 5): `events::name11_ac5_event_guard_reaction_body_receiver_operand_function` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/events.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `refactor(lang): logical operators as trait calls`

---

#### T182: `E0440` retired

**What**: `!` on an `Event` and `bool && Event` outside a guard and a reaction body are `E0180` naming the missing impl; the event-operator checks (`types/carrier/event.rs:96`, `:136`; `types/value/expression.rs:273`) and `E0440` go.
**Where**: `crates/piperine-language/src/types/carrier/event.rs`
**Depends on**: T181
**Requirement**: NAME-11, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C93 (NAME-11 AC 6): `events::name11_ac6_applied_event_joins_bool_left_event_outside` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/events.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `refactor(lang): retire e0440`

---

#### T183: `bool` and `Event` operands on today's lowering

**What**: Today's lowering runs the typed `||`/`&&` for `bool` (short-circuit) and `Event` (either fires; fires and the guard holds in that microstep).
**Where**: `crates/piperine-language/src/elaboration/digital/logical.rs`
**Depends on**: T182
**Requirement**: NAME-11
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C89 (NAME-11 AC 2): `control::name11_ac2_b_b_evaluated_b_type_bool_evaluate` passes (`lang-elab-values`)
- [x] C90 (NAME-11 AC 3): `digital::name11_ac3_e1_e2_written_two_event_values_give` passes (`lang-elab-digital`)
- [x] C91 (NAME-11 AC 4): `digital::name11_ac4_e_c_written_e_event_c_bool` passes (`lang-elab-digital`)
- [x] C388 (edge case 12): `digital::edge12_guard_reads_rise_b_changed_event_fire` passes (`lang-elab-digital`)

**Tests**: integration: `elab_values/control.rs`, `elab_digital/digital.rs`
**Gate**: Build; Run lang-elab-values; Run lang-elab-digital
**Commit**: `feat(lang): bridge the logical traits to today's lowering`

---

#### T184: A model's own `LogicalOr`

**What**: A model's impl of `LogicalOr` or `LogicalAnd` for its type is called by `||` and `&&`, the right operand a closure.
**Where**: `crates/piperine-language/src/elaboration/value/logical_impls.rs`
**Depends on**: T183
**Requirement**: NAME-11
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C94 (NAME-11 AC 7): `control::name11_ac7_model_implements_logicalor_logicaland_type_crate_call` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/control.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): user impls of the logical traits`

---

#### T185: The Book's event listings unchanged

**What**: The listings with `on a.rise() || b.rise()`, `on d.changed() && en && !en.changed()`, `settle() || ev` give what they give on `main`.
**Where**: `tests/book/digital.rs`
**Depends on**: T183
**Requirement**: NAME-11
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C95 (NAME-11 AC 8): `digital::name11_ac8_book_s_listings_write_rise_b_rise` passes (`book`)

**Tests**: the Book: `tests/book/digital.rs`
**Gate**: Build; Run book
**Commit**: `test(book): event listings after the logical traits`

---

#### T186: `?` as `Try::branch`

**What**: `x?` is `match Try::branch(x) { Continue(v) => v, Break(r) => return r }` with `R` the enclosing result type; a result type with no impl is `E0180`; `?` outside a function and a closure stays `E0185`.
**Where**: `crates/piperine-language/src/types/value/try_operator.rs`
**Depends on**: T177, T138
**Requirement**: NAME-12
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C97 (NAME-12 AC 2): `try_operator::name12_ac2_give_x_meaning_match_try_branch_x` passes (`lang-types-values`)
- [ ] C98 (NAME-12 AC 3): `try_operator::name12_ac3_written_function_closure_whose_result_type_has` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/try_operator.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `refactor(lang): the question mark as try`

---

#### T187: A model's own `Try`

**What**: `?` on a value of a type whose crate implements `Try` calls that impl, on today's lowering.
**Where**: `crates/piperine-language/src/elaboration/value/try_impls.rs`
**Depends on**: T186
**Requirement**: NAME-12
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C99 (NAME-12 AC 4): `control::name12_ac4_model_implements_try_type_crate_value_type` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/control.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): user impls of try`

---

#### T188: No checker rule names `Option`

**What**: Delete every rule of the checker that names `Option` (its methods, the wrap into `Some`, omission); `T?` in a type position reads as `Option<T>`.
**Where**: `crates/piperine-language/src/types/value/options.rs`
**Depends on**: T171, T186, T130
**Requirement**: NAME-13
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C102 (NAME-13 AC 3): `options::name13_ac3_t_written_type_position_type_let_field` passes (`lang-types-values`)
- [x] `options::no_checker_source_names_option` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/options.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `refactor(lang): option is typed as any enum`

**Note (verifier of 4b, 2026-12-13)**: three places still recognise only a written `Option<..>` path and not `T?`: `pom/resolve/classify.rs:326` `is_written_option`, `pom/reflect/module.rs:288` `is_required` (reports `k: f64?` with no default as required), and the port-kind fallback at `classify.rs:270`; T188 covers them.

---

#### T189: `Option` laid out by the derived-enum rule

**What**: The plan lays `Option<T>` out by the derived-enum rule of §2 (one tag level, true for `Some`, then `T`); §2's row is its consequence.
**Where**: `crates/piperine-plan/src/shape/enums.rs`
**Depends on**: T188
**Requirement**: NAME-13
**Touches**: plan
**Executor**: Sonnet

**Done when**:

- [x] C101 (NAME-13 AC 2): `composite_shape::name13_ac2_lay_option_t_out_derived_enum_rule` passes (`plan-shape`)

**Tests**: unit: `crates/piperine-plan/tests/shape/composite_shape.rs`
**Gate**: Build; Run plan-shape
**Commit**: `refactor(plan): option shaped as a derived enum`

---

#### T190: `x as T` is `As<T>::cast(x)`

**What**: Type `x as T` as the call of `As<T>::cast`; an enum without fields has `As<uN>` and `As<iN>`; no impl is `E0182`.
**Where**: `crates/piperine-language/src/types/value/casts.rs`
**Depends on**: T141, T177
**Requirement**: NAME-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C85 (NAME-10 AC 1): `casts::name10_ac1_type_x_t_t_cast_x_one` passes (`lang-types-values`)
- [ ] C86 (NAME-10 AC 2): `casts::name10_ac2_x_t_has_no_impl_report_e0182` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/casts.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `refactor(lang): casts as trait calls`

---

#### T191: `u8::MAX` resolves

**What**: Associated constants resolve by lookup (`u8::MAX`, `f64::EPSILON`), on today's constant paths.
**Where**: `crates/piperine-language/src/types/value/associated.rs`
**Depends on**: T140, T152
**Requirement**: NAME-09
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C82 (NAME-09 AC 1): `values::name09_ac1_resolve_min_max_bits_integer_types_epsilon` passes (`lang-elab-values`)

**Note**: once `u8::MAX` and `f16::PI` resolve, test the associated constants' values at each width (Int MIN/MAX rely on wrapping shifts) (found by the 4c verifier, 2026-12-14).
**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): associated constants`

---

#### T192: Appendix H typed from its signatures

**What**: Every Appendix H method is typed from its declared signature (`sum` by `Add` and `Zero`, `fold` by the expected type, `zip` by `IntoIterator<T>`, `and_then` by any `Fn`); `Intrinsic` (`types/value/intrinsic.rs:17`) goes; the `PrimitiveWithNoSignatureRow` row is deleted.
**Where**: `crates/piperine-language/src/types/value/intrinsic.rs`
**Depends on**: T169, T143
**Requirement**: NAME-09, REF-04
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C83 (NAME-09 AC 2): `values::name09_ac2_type_appendix_h_method_declared_signature_no` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/values.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `refactor(lang): appendix h typed by its signatures`

---

#### T193: `parse_table`, `parse_hex`, `table_model`, `logic`, `matches_bits`

**What**: Their const generics are inferred from the expected type; their text arguments must be at stage `const` (`E0188`).
**Where**: `crates/piperine-language/src/types/value/text_readers.rs`
**Depends on**: T192, T174
**Requirement**: NAME-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C84 (NAME-09 AC 3): `values::name09_ac3_parse_table_parse_hex_table_model_logic` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/values.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): text readers typed by the expected type`

---

#### T194: Structural types derive

**What**: A tuple or array whose parts implement a derivable trait implements it; `()` has every derivable trait with a `Repr` of width 0 (`() == ()`); `RecordValue` in a `#[derive]` is `E0904`.
**Where**: `crates/piperine-language/src/types/traits/structural_derive.rs`
**Depends on**: T143
**Requirement**: NAME-08
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C78 (NAME-08 AC 1): `traits::name08_ac1_part_tuple_array_implements_derivable_trait_partialeq` passes (`lang-types-generics`)
- [x] C79 (NAME-08 AC 2): `traits::name08_ac2_give_derivable_trait_repr_width_0_so` passes (`lang-types-generics`)
- [x] C81 (NAME-08 AC 4): `traits::name08_ac4_recordvalue_written_derive_report_e0904` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/traits.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): structural derive`

---

#### T195: Width 0 restricts nothing

**What**: `()`, a unit struct, a single-variant enum and `[T; 0]` are legal as a carried type, a record field and a field of a `#[derive(Repr)]` struct; a `()` field prints `()`; `E0112` and `E0606` lose `()`.
**Where**: `crates/piperine-language/src/elaboration/digital/zero_width.rs`
**Depends on**: T194
**Requirement**: NAME-08
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C80 (NAME-08 AC 3): `zero_width::name08_ac3_type_whose_repr_has_width_0_unit` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/zero_width.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): types of width zero carried and recorded`

---

#### T528: A float literal default is a true inference variable

**What**: An unsuffixed float literal whose type nothing fixes is an inference variable, settled by the first use that fixes it or, failing that, by §1.4.4: `E0181` where the type is needed before any use fixes it, `f64` only where §1.4.4 gives the default. Today the default is applied early in some forms, so a method, a field, a call or an index reads `f64` before the variable is settled. The forms: `1.5.abs()`, `(1.5, 2u8).0`, `(|| 1.5)()`, `[1.5, 2.5][0]`, `Some(1.5).unwrap()` and `tt((2.5, 1.5f32))`. Each one is `E0181` or has the value §1.4.4 gives it, and the test states which, with the reason. Found at merge point 4f (binder lane, the float literal rounds).
**Where**: `crates/piperine-language/src/types/value/literals.rs`
**Depends on**: T503
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 4g
**Executor**: Opus

**Done when**:

- [x] `expected_types::a_float_literal_default_is_settled_as_an_inference_variable` passes: each of the six forms is the `E0181` or the value the test states (`lang-types-values`)
- [x] round 2 (verification `v4g-infer`): `expected_types::a_bound_float_literal_is_f64_and_a_pattern_meets_its_width` passes (`lang-types-values`) and `fixes::bound_float_literals_take_the_f64_alternative_in_a_param_and_a_body` reads 24 in a param value and 27 in a body (15 and 18 at round 2; round 3 added the R-3 rows and the bound rows) (`parity-values`): a binding of a `let` or a pattern is an `f64` that only `f64` alternatives take (R-2, D-1), a literal or range pattern and `table_model` meet an open width (R-0, R-1), and a later `f32` use is `E0181`
- [x] round 3 (verification `v4g-infer2`): the same two tests hold R-3: a binding that is one part of a lifted argument beside a literal is read as the `f64` it is by the narrowing too (`tt((x, 2.5))`, `vr(match .. { 0 => 2.5, _ => x })`), and an open literal that the impls of a bound or of a method take as `f32` and as `f64` is `E0181` (`gw(1.5)`, `1.5.wd()`)
- [x] round 4 (verification `v4g-infer3`): a choice that decides a width settles it, one write (`FloatVariables::choose`) for the impls of a method, of a bound and of a trait called by its path. `expected_types::a_choice_of_a_float_width_settles_it` passes (`lang-types-values`): `Gen { v: 0.1 }.gb()` with the one impl for `Gen<f32>` is the `f32` `0.1` (F-1, it read the `f64` bits), `{ let g = Gen { v: 1.5 }; g.gb() }` is `E0161` on `Gen<f64>` (ruling c), `ggq(Gen { v: 1.5 })`, `gpu(P2 { a: 1.5, b: 2.5 })` and `gpw(P2 { a: 1.5, b: 2.5f32 })` and their method forms are `E0181` (F-2), `{ let x = 1.5; Wd::wd(x) }` checks clean and `Wd::wd(1.5)` is `E0181` (F-3); and `fixes::a_float_width_a_choice_takes_is_settled_in_a_param_and_a_body` reads 6 in a param value and 8 in a body at round 4 (`parity-values`)
- [x] round 5 (verification `v4g-infer4`, ruling f: the alternatives are impls, never readings): each candidate impl's self type is unified with the receiver or argument, a literal's open width an inference variable of it, with no enumeration of widths and no cap. The one impl that takes it settles the widths it fixes and ties those it keeps generic; two are `E0181` naming them; none leaves the `f64` default for the refusal that follows. The same two tests pass: `P5 { 5 open }.p5w()` and `gp5w(..)` with impls for `P5<f32 ×5>` and `P5<f64, f32 ×4>` are `E0181` (new F-1), the mixed impl alone gives the value, and `impl<T> Pz for P2<T, T>`, `gpz` and the inherent `same2` take `P2 { a: 1.5, b: 2.5 }` (new F-2); the parity bench reads 8 in a param value and 10 in a body

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(lang): a float literal default is an inference variable`

---

#### T529: Every function form runs in a param value

**What**: The elaborator folds a param value whose result is a function value written as an `if` tail (`if c { f } else { g }`), a call of a generic function in tail position, or `return f;`. It runs each one as it runs a function value written by name, with the same value in a param and in a body. Today each one is a fault of the const evaluator. Found at merge point 4f, after binder's `a_call_whose_result_is_a_function_runs_in_a_param_value`.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/function_results.rs`
**Depends on**: T503
**Requirement**: CALL-01
**Touches**: front end (elaboration)
**Owner**: front end: elaboration lane of 4g
**Executor**: Sonnet

**Done when**:

- [x] `fixes::every_function_form_runs_in_a_param_value` passes: the `if` tail, the generic tail call and `return f;` give their values in a param value and in a body (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): every function form runs in a param value`

---

#### T530: A literal lifted into a generic struct runs in an analog body

**What**: An argument lifted at a lift position into a generic struct (§3.2.3, a `Lift` impl of a generic type) lowers in an analog body as it does in a param value. Today the analog lowering refuses it with `P0001`. Found at merge point 4f (binder lane).
**Where**: `crates/piperine-language/src/elaboration/value/expressions.rs`
**Depends on**: T503
**Requirement**: CALL-02
**Touches**: front end (elaboration)
**Owner**: front end: elaboration lane of 4g
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_literal_lifted_into_a_generic_struct_runs_in_an_analog_body` passes: the same value in a param and in an analog body, with no `P0001` (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a literal lifted into a generic struct runs in a body`

---

#### T531: Turbofish on an owner type is read

**What**: The generic arguments written on the owner of a path, `W::<3>::z()` and `W::<3>::K`, are the type's arguments for the lookup of §3.7.8 and for the impl the instance runs. Today they are ignored, so the lookup sees `W` with no arguments (finding P2 of the bounds lane's verification).
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T503
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4g
**Executor**: Sonnet

**Done when**:

- [ ] `lookup::turbofish_on_an_owner_type_chooses_the_impl_of_its_arguments` passes: `W::<3>::z()` and `W::<3>::K` read the impl for `W<3>`, and `W::<2>` the one for `W<2>` (`lang-types-generics`)
- [ ] `bound_dispatch::turbofish_on_an_owner_type_runs_the_impl_of_its_arguments` passes, with the values at the operating point (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/lookup.rs`, `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run lang-types-generics; Run api-session
**Commit**: `fix(lang): read the generic arguments of an owner type`

---

#### T532: A trait default with a parameter of the trait, called through a type

**What**: `S::q(2.0)` with `impl<T> A<T> for S` and a trait default `fn q(x: T) -> f64` reads `T` from the argument (`T = f64`): it is checked and runs the default for that impl. Today it is refused (finding P3 of the bounds lane's verification).
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T503
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4g
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_trait_default_through_a_generic_impl_reads_its_parameter_from_the_argument` passes: `S::q(2.0)` gives its value in a param and in an analog body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a trait default through a generic impl reads its argument`

---

#### T533: Transpiled names of trait items are distinct

**What**: Two traits that give one type an item of the same name, and traits of the same name in different modules, print distinct Rust names: each name is qualified by the trait's path. Today two such items can print one name, so the generated crate does not compile or calls the wrong one. This extends T180 to items, constants included, and to module paths.
**Where**: `crates/piperine-ir/src/model/function_names.rs`
**Depends on**: T180
**Requirement**: NAME-07
**Touches**: IR, TRANSPILER (names)
**Owner**: piperine-ir lane of 4g
**Executor**: Sonnet

**Done when**:

- [x] `generics::trait_items_of_one_name_print_distinct_rust_names` passes: two traits with one item name on a type, and two traits of one name in two modules, both compile and each runs its own item (`transpile-print`)

**Tests**: integration: `crates/piperine-transpile/tests/print/generics.rs`
**Gate**: Build; Run transpile-print
**Commit**: `fix(ir): trait item names are qualified by the trait path`

---

#### T534: Two fits are ambiguous, never the first

**What**: When two alternatives still fit after settling (two impls, two candidates of a rank, two readings of an expected type), or two `Lift` impls accept an argument, the result is `E0181` naming both, in every site of the checker. No site may take the first one that fits. Round 7 of the binder lane fixed the sites known at merge point 4f. This task sweeps the checker for any `find`/`first`/`next` pick left among fitting alternatives and gives each one the same rule, with a test per site.
**Where**: `crates/piperine-language/src/types/`
**Depends on**: T503
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 4g
**Executor**: Opus

**Done when**:

- [x] `expected_types::two_fitting_alternatives_are_e0181_at_every_site` passes: one input per site the sweep found, each `E0181` naming both alternatives; the test lists the sites (`lang-types-values`)
- [x] the same test holds the sites that the binder lane's round-7 verification found silent (`v4f-binder7`, "Pre-existing"). Each one gives `f64` today where two `Lift` impls accept (`VR`/`TR` impls f32 first, `TT`/`VV` as in that report), and each is `E0181` after the sweep:
  - generic methods, which no deferral reaches: `vr(Hd(0.0).get(1.5))`, `vr(Hd(0.0).two(1.5, 2.5))`, `tt(Hd(0.0).get(Some(1.5)))` and `tt(Hd(0.0).get((1.5, 2.5)))`;
  - tuple, array, block, `if`, negated and arithmetic arguments of a generic call: `tt(pair((1.5, 2.5), (0.5, 0.5)))`, `tr(pair((1.5, 2.5), (0.5, 0.5)))`, `tt(same((1.5, 2.5)))`, `tr(same((1.5, 2.5)))`, `tt(same([1.5, 2.5]))`, `tr(same([1.5; 2]))`, `vr(pair({ 1.5 }, 2.5))`, `vr(pair(if true { 1.5 } else { 0.5 }, 2.5))`, `vr(pair(-1.5, 2.5))`, `vr(same(-1.5))` and `vr(pair(1.5 + 1.0, 2.5))`;
  - closure and method results: `vr({ let f = |x: _| x; f(1.5) })`, `vr(Some(1.5).unwrap())`, `vr(Some(1.5).unwrap_or(0.5))` and `vr(1.5.abs())` (with T528);
  - each holds in a param value and in an analog body (`lang-types-values`).
- [x] the codes of the "Cosmetic" rows of `v4f-binder7` are exact:
  - a later written `f32`/`f64` that picks one impl is `E0180` alone, with no extra `E0181`: `tt(if true { none() } else { Some(1.5f32) })`, `np((none(), 2.5f32))` and `vr(if true { pair(1.5, 2.5) } else { 0.5f64 })`;
  - two impls that accept a bare `None` are `E0181`, not `E0180`: `tt(None)` and `oo(None)`;
  - (sc-4g-infer) after T528 the third row is no longer an order artifact: the branches of the `if` are one type, so the written `0.5f64` fixes the literals `pair` is given, one impl accepts the `f64`, and the row reads `1.5`, as `vr(if true { 1.5 } else { 0.5f64 })` does; the test pins that value, chosen by the written type;
  - `lang-types-values`.
- [x] rounds 3 to 5 (with T528): the rule holds at a bound, a method and a trait's path, where the alternatives are the impls (ruling f): two impls whose self types unify with a literal's open widths are `E0181` naming them, in both impl orders, and one generic impl is one alternative (`expected_types::a_bound_float_literal_is_f64_and_a_pattern_meets_its_width`, `expected_types::a_choice_of_a_float_width_settles_it`, `lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(lang): two fitting alternatives are e0181 at every site`

---

#### T535: A trait's items through a bound on a built-in trait

**What**: Two refusals exist on the base (511dba5e8) and are still loud at merge point 4f (`v-merge-4f`, §1); both must check and run:
- `T::from(x)` through a bound `T: From<f64>` is `P0001` "unresolved name";
- `T::ZERO` through `T: Zero` is `E0180` "expected `T`, found `Zero`".

A function with no `self` and a constant of a trait reached through a type parameter go through the one lookup of `associated_items.rs` (`item_through_bounds`), whatever trait the bound names, a built-in one included. The path is resolved, typed, dispatched in the instance to the impl of the parameter's type, and gives its value in a param value and in an analog body.
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T503
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4g
**Executor**: Sonnet

**Done when**:

- [ ] `lookup::a_built_in_trait_item_through_a_bound_is_found` passes: `T::from(x)` through `T: From<f64>` and `T::ZERO` through `T: Zero` check clean, and a type parameter with no such bound is the code the lookup gives (`lang-types-generics`)
- [ ] `bound_dispatch::a_built_in_trait_item_through_a_bound_runs_the_impl_of_the_instance` passes, with the values in a param value and in an analog body (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/lookup.rs`, `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run lang-types-generics; Run api-session
**Commit**: `fix(lang): a built-in trait's items through a bound`

---

#### T536: A derive and a written impl of one trait overlap (`E0187`)

**What**: `#[derive(Default)] struct S(Q); impl Default for S { .. }` gives the written impl's value silently (9.0) on the base of merge point 4f (`v-merge-4f2`, non-blocking 1). A derive IS an implementation of the trait for the type (Appendix H.8 rule 6), so the pair is the overlap of §3.7.6 and the code is `E0187`, reported at the written impl. The coherence check reads the derived impls beside the written ones, for any derivable trait (`Default` and `PartialEq` are the probes). Spec amendment: one sentence in H.8 rule 6 says a derive is an impl for §3.7.6.
**Where**: `crates/piperine-language/src/types/traits/coherence.rs`
**Depends on**: T503
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4g
**Executor**: Sonnet

**Done when**:

- [ ] `coherence::a_derive_and_a_written_impl_overlap` passes: `Default` and `PartialEq`, in both declaration orders, are `E0187` at the written impl (`lang-types-generics`)
- [ ] `bound_dispatch::a_derive_beside_a_written_impl_is_refused_in_a_value_and_a_body` passes: the same pair is `E0187` in a param value and in an analog body, never a value (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/coherence.rs`, `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run lang-types-generics; Run api-session
**Commit**: `fix(lang): a derive and a written impl overlap`

---

#### T537: Loud refusals of `Default` that give values or the right code

**What**: Five forms are loud on the base and on merge point 4f (`v-merge-4f2`, non-blocking 2) with the wrong code or no value; each is made right:
- `let h: G<D2> = G::default()` is `E0180` (found `G`): it gives the value;
- `G::<Q>::default()` is `E0186`: it gives the value;
- `G::<f64>::default()` is `P0001` in a body and `P0004` in a param: it is `E0187`;
- `<()>::default()` is `E0900`: it gives the value;
- `let p: P4 = Default::default()` with `P4(i32)` gives `E0181` beside the correct `E0187`: it gives `E0187` alone.
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T503, T535
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4g
**Executor**: Sonnet

**Done when**:

- [ ] `lookup::default_through_an_owner_type_gives_the_value_or_the_right_code` passes for the five forms (`lang-types-generics`)
- [ ] `bound_dispatch::default_through_an_owner_type_runs` passes, with the values in a param value and in an analog body (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/lookup.rs`, `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run lang-types-generics; Run api-session
**Commit**: `fix(lang): default through an owner type`

---

### Phase 4h: Phase 4's forms on today's lowering

#### T561: Every param-value comparison reads a value by its type

**What**: SILENT. The param evaluator compares some values by their bits, not by their type (`v4g-checker3`): `[f32].contains` does not find `-0.0` and finds a NaN (a param value reads 110 where an analog and a digital body read 101); a float literal pattern misses (`match -0.0 { 0.0 => .. }` falls through in a param value, for `f64` too); `Range::contains` and `Range::is_empty` over an `f32` range compare bits. One rule: every comparison of the evaluator goes through `float_order` and `structural_equal` (`elaboration/constants/evaluator/comparison.rs`), and no other path compares two values bitwise; a search of the evaluator for a bitwise compare finds none.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/comparison.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Opus

**Done when**:

- [x] `bound_dispatch::every_comparison_reads_a_value_by_its_type` passes: `contains` over `[f32]` and `[f64]` with `-0.0` and NaN, a float literal pattern against `-0.0`, and `contains`/`is_empty` over an `f32` range, by value equal in a param value, an analog body and a digital body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): every param comparison reads a value by its type`

---

#### T562: `contains` compares through the element's `PartialEq`

**What**: SILENT. `[V].contains(x)` with `V` a struct whose `PartialEq` is a written impl ignores the impl in a param value and a digital body (0 where the impl gives 1); an analog body refuses it with `E0801` (`v4g-checker3`). `contains` is the element's `==` applied element by element, so it runs the element's impl, written, derived or intrinsic, in every position.
**Where**: `crates/piperine-language/src/elaboration/value/methods.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Opus

**Done when**:

- [x] `bound_dispatch::contains_compares_through_the_element_impl` passes: `contains` over an array of a struct with a written `PartialEq` and of a derived one, by value in a param value, an analog body and a digital body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): contains compares through the element impl`

---

#### T196: A model's operator impl in a reaction and in `analog`

**What**: A user impl of an operator trait is called by the operator in a reaction and in `analog`, on today's lowering.
**Where**: `crates/piperine-language/src/elaboration/value/operator_impls.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] C71 (NAME-07 AC 2): `operators::name07_ac2_model_implements_operator_trait_type_crate_operator` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/operators.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): user operator impls at run time`

---

#### T197: A model's operator impl in a const context

**What**: The constant evaluator calls a user operator impl (a row of `constants/evaluator/methods.rs`).
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/operators.rs`
**Depends on**: T196
**Requirement**: NAME-07
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] `operators::a_user_operator_impl_folds_in_a_const` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/operators.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): user operator impls in a const`

---

#### T198: A model's operator impl under `ddx`

**What**: `analog/symbolic.rs` passes a user operator impl to the differentiator.
**Where**: `crates/piperine-language/src/elaboration/analog/symbolic.rs`
**Depends on**: T196
**Requirement**: NAME-07
**Touches**: front end
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] `operators::a_user_operator_impl_differentiates` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/operators.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): user operator impls under ddx`

---

#### T199: The surveyed methods run

**What**: The runtime and the constant evaluator compute each surveyed method of T142 and `Zero`, `IntoIterator` on today's paths.
**Note** (2026-12-14, at the merge of T142 into 4c): the test `every_surveyed_method_equals_its_rust_original` excludes the float `div_euclid`, because H.2 rule 14 is not Rust's method: Rust computes `(x / d).trunc()` and then corrects it, while rule 14 is the exact floor quotient rounded once, and a zero divisor gives NaN. The task adds a parity row that tells native Rust from rule 14 apart: `x = 3.924921247727865e16`, `d = -1.5273754171935228`, where the two differ, plus the zero divisor, which gives NaN.
**Where**: `crates/piperine-transpile/src/runtime/number_methods.rs`
**Depends on**: T142, T192
**Requirement**: NAME-07
**Touches**: TRANSPILER (runtime)
**Rework**: replaced in phase 6 (design, "Rework"): the bridge to today's lowering goes, the tests stay
**Executor**: Sonnet

**Done when**:

- [x] `value_semantics::every_surveyed_method_equals_its_rust_original` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/value_semantics.rs`
**Gate**: Build; Run parity-values
**Commit**: `feat(transpile): the surveyed methods at run time`

---

#### T200: The `Generics` family

**What**: Each `Generics` row is run (`Default::default()`, a discriminant expression) or refused with `E0161`, `E0180`, `E0187` or `E0904`; the rows are deleted.
**Where**: `crates/piperine-language/src/types/generics/generic_forms.rs`
**Depends on**: T173, T152, T194
**Requirement**: REF-08
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C322 (REF-08 AC 1): `generics::ref08_ac1_row_generics_family_reached_run_form_default` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generics.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): the generics refusals run or have codes`

---

#### T201: Close phase 4: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-4.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T148, T150, T151, T154, T155, T157, T158, T159, T163, T164, T165, T167, T168, T172, T175, T176, T178, T179, T180, T184, T185, T187, T189, T190, T191, T193, T195, T197, T198, T199, T200, T467, T474, T475, T539, T540, T541, T542, T543, T544, T545, T546, T547, T548, T549, T550, T551, T552, T553, T554, T555, T556, T557, T558, T561, T562, T563, T564, T565, T566, T567, T568, T569, T570, T571, T572, T573, T574, T575, T576
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 4 of spec-closure pinned`

---

#### T504: A closure of an `Option` parameter and an `Option` cast to itself

**What**: A closure whose parameter is an `Option` (`|q: Option<f64>| match q { Some(x) => x, None => 0.0 }`) runs, called and under `ddx`, and a cast of an `Option` to its own type gives the value (§1.4.5); today both are `P0001` (GAPS L86, "this form of an `Option` value") (found by the phase 2 verification V23R11, 2026-12-13).
**Where**: `crates/piperine-language/src/elaboration/value/compound.rs`
**Depends on**: T200
**Requirement**: ELAB-10, NAME-10
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] `derivative::a_closure_of_an_option_parameter_and_an_option_cast_run` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run lang-elab-values; Run parity-behavior
**Commit**: `feat(lang): a closure of an option parameter`

---
#### T539: An integer literal is an inference variable

**What**: An integer literal with no suffix is typed as T528 types a float literal: an `Int<_>` whose width is an inference variable, settled by one write (`FloatVariables::choose`'s rule, one owner for both kinds), whose alternatives are impls, never readings, and whose default `i32` holds only when nothing decides. Where a call weighs impls (`accepting_arguments`), an unsuffixed integer literal is weighed by every integer type its value fits, and skipped when it fits none, never at `i32` alone; the task rules on `1u8 << 9` against two `Shl` impls (§1.5's example reads the literal as `i32`), and the spec states the ruling. Today `ii(-3)` and `ii(3 + 1)` with impls for `u8` and `i64` are `E0180`, `GI << 3` is `E0180` where two impls take it (`E0181`), `fold(0, ..)` over `u8` is `E0180`, and `oi(-3)` into `Box<i8>` is `E0180` (`v4g-infer`, `v4g-checker2`, `v4g-elab`).
**Where**: `crates/piperine-language/src/types/value/float_variables.rs`
**Depends on**: T528, T534
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Opus

**Done when**:

- [x] `expected_types::an_integer_literal_is_settled_as_an_inference_variable` passes: `ii(-3)`, `ii(3 + 1)` give the impl their width settles, `GI << 3` is `E0181` naming both impls, `fold(0, ..)` over `u8` and `oi(-3)` into `Box<i8>` check clean (`lang-types-values`)
- [x] `fixes::integer_literals_take_the_impl_their_width_settles` passes, the same forms by value in a param value and in an analog body (`parity-values`)
- [x] `fixes::an_integer_literal_is_weighed_by_every_type_it_fits` passes, by value or by its one code in a param value, an analog body and a reaction, both impl orders (`v-merge-4g6`, merge point 4g round 6; the first three give 64 today, the `i32` reading, the last three a code): `(G { v: 0.1 }).s(7)` over `Sc<u8> for G<f32>` and `Sc<i32> for G<f64>` with `s` written, and with `s` the trait's default; `G { v: 0.1 } + 7` over `Add<u8, f64> for G<f32>` and `Add<i32, f64> for G<f64>`; `(G { v: 0.1 }).s(7)` with one impl and `fn s(self, n: u8)` (7, today `E0161`); `.s((7, 2.5))` with `fn s(self, n: (u8, f64))` (2.5, today `E0161`); two impls both `n: u8`, `.s(G { v: 0.1f32 }, 7) + Sc::s(G { v: 0.1 }, G { v: 0.1f64 }, 7) * 10.0` (672, today `E0180`). The first three are `E0181` when both `u8` and `i32` take the literal, unless the ruling on `1u8 << 9` says otherwise (`parity-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`, `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run lang-types-values; Run parity-values
**Commit**: `fix(lang): an integer literal is an inference variable`

---

#### T540: A closure has its own exit

**What**: `Ir::check` bans a `return` inside a closure, so the lowering refuses one. The ban is lifted: `?` and `return` inside a closure lower as the closure's own exit, with the closure's result type. This closes `?` of a user `impl Try` in a closure (today `P0001`, row `TryInClosureOfModelsOwnType`), a plain `return` in a closure (`P0004` in an analog and a digital body), and `?` of an `Option` inside an explicit closure (`P0001`) (`sc-4g-elab` round 2, `v4g-elab2`). The row `TryInClosureOfModelsOwnType` is deleted in the commit that empties it.
**Where**: `crates/piperine-ir/src/check.rs`
**Depends on**: T186, T187
**Requirement**: NAME-12
**Touches**: front end, IR
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `closures::a_return_and_a_try_leave_the_closure_alone` passes: `return` and `?` (user `Try`, `Option`) inside a closure give the closure's value in a param value, an analog body and a reaction (`lang-elab-values`)
- [x] `fixes::a_closure_exit_runs_in_every_position` passes, by value (`parity-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/closures.rs`, `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run ir-model; Run lang-elab-values; Run parity-values
**Commit**: `fix(lang): a closure has its own exit`

---

#### T541: `?` in the right operand of `||` and `&&` leaves the closure

**What**: `?` of an `Option` in the right operand of a `bool` `||` or `&&` still leaves the enclosing function. By H.10 the right operand is a closure, so `?` there is the closure's exit, by T540's rule (`v4g-elab2`).
**Where**: `crates/piperine-language/src/elaboration/value/logical_impls.rs`
**Depends on**: T540
**Requirement**: NAME-11
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `control::a_try_in_the_right_operand_of_a_logical_operator_leaves_its_closure` passes, by value in a param value, an analog body and a reaction (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/control.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): a try in a logical operand leaves its closure`

---

#### T542: A closure that emits lowers as `FnMut`

**What**: `emit` in the right operand of a user `||` in a reaction is rustc `E0525`, because the closure is `FnMut`; an explicit emitting closure fails the same way on the base. The transpiler types a closure that emits (or writes any state) as `FnMut` (`v4g-elab`).
**Where**: `crates/piperine-transpile/src/print/closures.rs`
**Depends on**: T183
**Requirement**: NAME-11
**Touches**: TRANSPILER
**Owner**: piperine-transpile lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `digital::a_closure_that_emits_compiles_and_records` passes: an explicit closure and the right operand of a user `||` that emit, each record read (`transpile-digital`)

**Tests**: integration: `crates/piperine-transpile/tests/digital/closures.rs`
**Gate**: Build; Run transpile-digital
**Commit**: `fix(transpile): a closure that emits is fnmut`

---

#### T543: Range patterns at every float width

**What**: `match 1.5f32 { 1.0..=2.0 => .. }` is `E0180`: a range pattern meets the scrutinee's float width as a literal pattern does (`v4g-infer2`).
**Where**: `crates/piperine-language/src/types/pattern/patterns.rs`
**Depends on**: T528
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `control::a_range_pattern_meets_the_float_width_of_its_scrutinee` passes: `f16`, `f32`, `f64` and `f128` scrutinees, by value in a param value and an analog body (`lang-types-patterns`)

**Tests**: integration: `crates/piperine-language/tests/types_patterns/control.rs`
**Gate**: Build; Run lang-types-patterns
**Commit**: `fix(lang): range patterns at every float width`

---

#### T544: `table_model` in a param value and a digital body

**What**: `table_model` is `P0001` in a param value and `E0689` in a digital body; it runs in both, as in an analog body (`v4g-infer2`).
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/tables.rs`
**Depends on**: T503
**Requirement**: CALL-01
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::table_model_runs_in_a_param_value_and_a_reaction` passes, by value (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): table model in a param value and a reaction`

---

#### T545: `Option` values through a bound and in bodies

**What**: Each form runs, or is the right code (`v4g-infer2`, `v4g-checker`, `v4g-checker2`):
- `match idt(Some(L))` and an `Option` through a bound in an analog or a digital body: `P0001`;
- `same(Some(..), Some(..))` and `less(Some(5u8), None)` in bodies: `P0001`;
- `None == Some(2u8)` with `None` on the left: `E0181`;
- `Some(()) == None` in a body: `P0001`;
- `let t: (Option<u8>, [Option<u8>; 2]) = (None, [None, None])`: `P0001`;
- an `Option` through a generic parameter in a body, `same(Some(G { v: 0.1 }), b)` with `b: Option<G<f32>>` and `same(Some(0.5), Some(0.5))`: `P0001` "an expression the type checker gave no value type", where a param value gives 2 and 1 (`v-merge-4g3`, merge point 4g round 4; the choice is pinned in a param value by `fixes::a_derived_option_chooses_through_its_parts`).
- `id(None::<f64>)` for `fn id<T>(x: T) -> T`: `E0181` "cannot infer the type parameter `T`", where the variant's written argument gives `T = Option<f64>` (`v-merge-4g4`, merge point 4g round 5; pre-existing).
- `(G { v: 0.1 }).p(None)` with one impl and `fn p(self, o: Option<Self>) -> f64`: 32 in a param value, `P0001` "this form of an `Option` value" in an analog and a digital body (`v-merge-4g6`, merge point 4g round 6; pre-existing).
**Where**: `crates/piperine-language/src/elaboration/value/compound.rs`
**Depends on**: T177
**Requirement**: NAME-13
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::option_values_run_through_a_bound_and_in_bodies` passes: each form by value in a param value, an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): option values through a bound and in bodies`

---

#### T546: Loops, struct patterns and closure parameters by inference

**What**: Three checker forms refuse what the spec gives (`v4g-infer2` to `v4g-infer5`): `for` over a float array literal with an accumulator is `E0903`; a struct pattern `Gen { v }` of a generic struct is `E0900`; a closure parameter is not inferred from its call (`(|x| q(x))(L)` is `E0181` or `E0343`).
**Where**: `crates/piperine-language/src/types/value/control.rs`
**Depends on**: T528
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `expected_types::loops_struct_patterns_and_closure_parameters_are_inferred` passes: each form checks clean and gives its value in a param value and an analog body (`lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(lang): loops, struct patterns and closure parameters`

---

#### T547: A struct `let` and a trait-path call in a param value

**What**: A `let` of a struct in a param value is `E0343` and a call by a trait's path (`Tr::f(x)`) in a param value is `P0001`; both run there as in an analog body (`v4g-infer3` to `v4g-infer5`).
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator.rs`
**Depends on**: T503
**Requirement**: CALL-01
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_struct_let_and_a_trait_path_call_run_in_a_param_value` passes, by value, with the analog body as its twin (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a struct let and a trait path call in a param`

---

#### T548: IR function names carry the owner's path and arguments

**What**: IR function names collide for `a::S` and `b::S`, for generic instances (`kk::<S>`) and for two generic inherent impls (`get::<u8>`): the owner part of a name is the full path with the generic arguments. A struct literal `a::S { .. }` in a param value is `E0161`; it runs (`v4g-checker`).
**Where**: `crates/piperine-ir/src/names.rs`
**Depends on**: T533
**Requirement**: NAME-07
**Touches**: front end, IR
**Owner**: piperine-ir lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `generics::functions_of_one_name_in_two_owners_print_distinct_rust_names` passes: the three collisions compile and each runs its own item (`transpile-print`)
- [x] `fixes::a_path_qualified_struct_literal_runs_in_a_param_value` passes, by value (`parity-values`)

**Tests**: integration: `crates/piperine-transpile/tests/print/generics.rs`, `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run transpile-print; Run parity-values
**Commit**: `fix(ir): function names carry the owner path and arguments`

---

#### T549: A written `impl PartialOrd` satisfies `T: PartialOrd`

**What**: A struct that derives `PartialEq` and writes `impl PartialOrd` is `E0187` ("does not implement the supertrait `PartialEq`" at the impl, "does not satisfy the bound `PartialOrd`" at the call) (`sc-4g-checker`, `v4g-checker`, re-probed at merge point 4g). The same holds when both are written: `less` through `T: PartialOrd` with `impl PartialEq` and `impl PartialOrd` written for `G<f32>` is `E0187`, with `2.0f32` as with an open literal (`v-merge-4g` item 3). A derive is an impl for the supertrait check, as T536 makes it one for coherence, and a written impl is one too; the written impl then runs through the bound.
**Where**: `crates/piperine-language/src/types/generics/bounds.rs`
**Depends on**: T177, T536
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_written_partial_ord_satisfies_its_bound` passes: the written order (not the derived one) is what `less(a, b)` gives, with `PartialEq` derived and with it written, for a struct and for `G<f32>` (a suffixed and an open literal), in a param value, an analog body and a digital body, in both item orders (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a written partial ord satisfies its bound`

---

#### T550: `UInt::<N>::MAX` in a generic function

**What**: `UInt::<N>::MAX` read in a function generic over `N` is `P0001`; it gives the instance's value (`v4g-checker2`). (`T::ZERO` through `T: Zero` is T535's.)
**Where**: `crates/piperine-language/src/elaboration/value/associated.rs`
**Depends on**: T535
**Requirement**: NAME-09
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `values::a_constant_of_a_generic_width_reads_its_instance` passes, by value in a param value and an analog body, for two widths (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): uint max of a generic width`

---

#### T551: `cast`, `same`, `encode` and unit options run everywhere

**What**: Each is `P0001` today and runs (`v4g-checker2`, `v4g-elab`, `v4g-elab2`): `cast` and `same` in a param value; a cast to or from an `Option`; `cast` of a struct with a `()` field; `encode` in a param value; an `Option<()>` local; `G::<[(); 3]>::WIDTH`.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/casts.rs`
**Depends on**: T177, T190
**Requirement**: NAME-10
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::casts_encodings_and_unit_options_run_in_every_position` passes: each form by value in a param value, an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): casts, encodings and unit options everywhere`

---

#### T552: Two fitting impls of a method are `E0181`

**What**: `SA(0.0).take(L)` and `SA::mk(L)`, where two impls fit, are `E0164`; they are `E0181` naming both. The `E0161` message for a struct receiver prints doubled backquotes; it prints the name once quoted (`v4g-infer3`, `v4g-infer4`).
**Where**: `crates/piperine-language/src/types/traits/lookup.rs`
**Depends on**: T534
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `lookup::two_fitting_impls_of_a_method_are_e0181` passes, and the `E0161` message of a struct receiver is pinned exactly (`lang-types-generics`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/lookup.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `fix(lang): two fitting impls of a method are e0181`

---

#### T553: One code for a missing `Default` in an analog body

**What**: `P4` with no `Default` in an analog body gives `P0001` beside the correct `E0187`; it gives `E0187` alone (`v4g-checker`).
**Where**: `crates/piperine-language/src/elaboration/value/methods.rs`
**Depends on**: T537
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `refusals::a_missing_default_is_one_code_in_a_body` passes: `E0187` alone in a param value, an analog body and a reaction (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/refusals.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): one code for a missing default in a body`

---

#### T554: A resolver impl is chosen by the one rule

**What**: `chosen_resolve_impl` (`elaboration/digital/carriers.rs`) falls back to `impls.first()`. It goes through the choice `resolvers.rs` makes, so two fitting impls are `E0181` and never the first (`v4g-infer`).
**Where**: `crates/piperine-language/src/elaboration/digital/carriers.rs`
**Depends on**: T534
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `digital::two_fitting_resolver_impls_are_e0181` passes, with the one-impl case still resolving (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/digital.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `fix(lang): a resolver impl is chosen by the one rule`

---

#### T555: An impl on a tuple type is matched

**What**: An impl written for a tuple type is never matched: any tuple receiver is `E0161` or `E0187`. The impl table matches a tuple head like any other type (`v4g-infer5`).
**Where**: `crates/piperine-language/src/types/traits/impl_table.rs`
**Depends on**: T503
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::an_impl_on_a_tuple_type_runs` passes: a method, an operator and a bound served by an impl on `(f64, f64)`, by value in a param value and an analog body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): an impl on a tuple type is matched`

---

#### T556: A library bound keeps its arguments

**What**: `T: PartialEq<f64>` and `T: PartialEq<T, u8>`: a `GenericBound::Library` is read with no arguments, so `a == b` and `a.eq(b)` are `E0180` or `E0187`; the same reading makes `if either(false, true)` with `fn either<T: LogicalOr<T, T>>` `E0180` ("`bool` does not satisfy the bound `LogicalOr`"), while `T: LogicalOr` runs (merge point 4g, `logical_bounds.msl`). The bound keeps its written arguments, which pick the impl as for any trait (`v4g-checker2r`).
**Where**: `crates/piperine-language/src/types/generics/generics.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_library_bound_with_arguments_picks_its_impl` passes: both bounds and `T: LogicalOr<T, T>` met by `bool`, operator and method form, by value in a param value, an analog body and a digital body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a library bound keeps its arguments`

---

#### T557: A `Repr` enum's tag is sized by its discriminants

**What**: `#[derive(Repr)] enum E { A = 3, B = 7 }` is `E0111`: the tag is sized by the variant count, not by the largest discriminant (§1.3.7, §2) (`v4g-checker2r`).
**Where**: `crates/piperine-language/src/types/traits/repr.rs`
**Depends on**: T503
**Requirement**: NAME-08
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `traits::a_repr_enum_tag_holds_its_largest_discriminant` passes: the width and `encode` of `E` by value, carried in a signal (`lang-types-generics`)

**Tests**: integration: `crates/piperine-language/tests/types_generics/traits.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `fix(lang): a repr enum tag holds its discriminants`

---

#### T558: `Option` and `str` through a bound, unary operators in a param value

**What**: An `Option` or a `str` reached through a bound in an analog or a digital body is `P0001` ("no value type"); a unary written operator (`impl Neg`, `impl Not`) in a param value is `P0001` (also `-(G { v: 0.1f32 }) + -(G { v: 0.1f64 }) * 1000.0` over `impl Neg<f64> for G<f32>` and for `G<f64>`: "a composite value where an `f64` is required", where an analog and a digital body give 64032, `v-merge-4g5`); an `Option` ordered through a bound, or ordered as a field of a derived `PartialOrd`, is `P0001` in an analog and a digital body (`v4g-checker3`). Each runs (`v4g-checker2r`). `bool` meeting `T: PartialOrd` stays `E0187`: `bool` has no `PartialOrd` (H.8 rule 7).
**Where**: `crates/piperine-language/src/elaboration/value/methods.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::an_option_and_a_str_through_a_bound_and_a_unary_impl_run` passes, by value in a param value, an analog body and a digital body (`api-session`)
- [x] `bound_dispatch::an_option_orders_through_a_bound_and_as_a_field` passes: `<` over `Option<f64>` through `T: PartialOrd` and over a derived struct with an `Option` field, by value in a param value, an analog body and a digital body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): option and str through a bound, unary impls`

---

#### T563: `()` through a bound lowers to well-formed IR

**What**: `same((), ())` through `T: PartialEq` gave `P0004` (ill-formed IR) in an analog and a digital body on the checker head (`v4g-checker3`); on the merge it runs (1 in a param value, an analog body and a digital body, `differ` 0: `v-merge-4g`), the elaboration lane's width 0 of `()` having fixed it. What is left is the pin: `()` has every derivable trait (H.8 rule 7), so `==` over two units is `true` in every position.
**Where**: `crates/piperine-language/src/elaboration/value/expressions.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::the_unit_through_a_bound_runs` passes: `==` and `!=` over `()` through `T: PartialEq`, by value in a param value, an analog body and a digital body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): the unit through a bound lowers`

---

#### T564: A cast bound reads the impls a bound implies

**What**: `fn c<T: EnumWithoutFields>(x: T) -> u8 { x as u8 }` is `E0182`, though `EnumWithoutFields` gives `As<uN>` by its blanket impl (`v4g-checker3`, N-1). `bound_gives_cast` reads the impls a bound implies, as the bound check does, through one lookup.
**Where**: `crates/piperine-language/src/types/value/expression.rs`
**Depends on**: T190
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `types_values::a_cast_through_a_bound_reads_the_impls_it_implies` passes: the cast through `T: EnumWithoutFields` checks clean and a target no implied impl gives is `E0182` (`lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/casts.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(lang): a cast bound reads the impls it implies`

---

#### T565: An untyped receiver of an operator is refused, never built in

**What**: `operator_implementation` (`elaboration/constants/evaluator/operator_plan.rs`) returns `None` when the left operand has no checked type (`self.typed(lhs)?`), and `None` reads as the built-in operator (`v4g-checker3`). An operator through a bound whose receiver has no type is `Missing`, refused by name.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/operator_plan.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `operator_plan::tests::an_operator_on_an_untyped_receiver_is_refused` passes: the plan of an operator through a bound with no receiver type is `Missing` and the run is refused by name (`piperine-language --lib`; a crate-internal unit test, because no source reaches an untyped receiver and the plan is `pub(in crate::elaboration)`, round 2 ruling)

**Tests**: unit: `crates/piperine-language/src/elaboration/constants/evaluator/operator_plan.rs`
**Gate**: Build; Run `cargo test -p piperine-language --lib`
**Commit**: `fix(lang): an untyped operator receiver is refused`

---

#### T566: A derived `PartialEq` over a part with a written impl and no `Repr`

**What**: `#[derive(PartialEq)]` on a struct whose field type has a written `impl PartialEq` and no `Repr` checks clean and gives `P0004` in a param value, an analog body and a digital body: `Ir::check` says "derive PartialEq requires every field to implement it" (`v-merge-4g`, pre-existing on the elaboration and infer heads). The field has the trait by its written impl, so the derive holds and `==` compares the part through that impl (H.8 rule 2, rule 6), whether or not the part has a `Repr`.
**Where**: `crates/piperine-language/src/elaboration/value/derived_equality.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_derive_over_a_part_with_a_written_impl_and_no_repr_runs` passes: `==` and `!=` of the derived struct, directly and through `T: PartialEq`, by value in a param value, an analog body and a digital body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a derive over a part with a written impl`

---

#### T567: A trait function reached in a param value runs its impl

**What**: In a param value the evaluator reaches the trait's own declaration, which has no body, where it should run the impl the type picks: `W::decode(x.encode()).unwrap() == x` is `P0004` ("trait item reached here has no body"), and it runs in an analog and a digital body (`v-merge-4g`, merge point 4g round 2; pre-existing on the elaboration head). `Add::add(G { v: 1.0 }, G { v: 2.0f32 })` by its path, once `P0001` here too, runs since merge point 4g round 4, which runs a trait call by path as the method call the check chose. Every trait function the evaluator reaches is the impl the type's choice gives, as in a body.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/dispatch.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_trait_function_runs_its_impl_in_a_param_value` passes: the encode-decode round trip compared with `==`, by value equal in a param value, an analog body and a digital body (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a trait function runs its impl in a param value`

---

#### T568: An operator a `let`-settled width denies is `E0181`

**What**: `let a = G { v: 1.0 }; a + G { v: 2.0f32 }` with `impl Add for G<f32>`: the `let` settles the field at `f64` (§1.4.2), so the operator is refused, and it is `E0180` ("no `impl Add` of `G<f64>` takes `G<f32>`"), where §1.4.2 and the `E0181` row make a later use that requires another float type than the one a `let` settled `E0181`, naming the local (`v-merge-4g` F-1 row, merge point 4g round 2). The operator's refusal reads the receiver as the method form and a bound do.
**Where**: `crates/piperine-language/src/types/value/operators.rs`
**Depends on**: T528
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `types_values::an_operator_a_let_settled_width_denies_is_e0181` passes: the operator, the method form `.add(..)` and a bound each give `E0181` naming the local, in a param and in a body (`lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(lang): an operator a let-settled width denies is e0181`

---

#### T569: A carrier of a struct with an `f32` field prints

**What**: A digital carrier whose struct holds an `f32` field (`signal t: Bit<K>` with `struct K { v: f32 }`) runs, but printing its waveform at the end of `piperine run` fails with "cannot decode a value of type t0: no carrier holds it" (`CarrierLayout::of` has no layout for the field; merge point 4g round 3). Every value type a carrier holds has a layout, so its table prints.
**Where**: `crates/piperine-api/src/table.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: host
**Owner**: piperine-api lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `session::a_carrier_of_a_struct_with_an_f32_field_prints` passes: the table of a `Bit<K>` with an `f32` field and of a `Bit<G<f32>>` prints their values (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/session.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(api): a carrier of an f32 struct prints`

---

#### T570: The user compile cache is bounded

**What**: The user compile cache (`PIPERINE_CACHE_DIR`, else `$XDG_CACHE_HOME/piperine`, else `~/.cache/piperine`) has no eviction (`cache.rs`: "There is no eviction"), and probe runs grew it to 78 GB, which filled `/home` (merge point 4g, item 28). It is bounded like the compile cache of the tests (`piperine-parity` `CompileCache`): a size bound, with a default and a setting `PIPERINE_CACHE_LIMIT`, read where `PIPERINE_CACHE_DIR` is (`SettingsTable`); a value that does not parse is named, as the directory's is. When an entry is stored and the cache holds more than the bound, the least recently used entries are removed until it fits. A load marks its entry used. An entry that a running process has loaded or is building is never removed, and staging directories are not counted as entries. The module header of `cache.rs` states the bound in place of "There is no eviction".
**Where**: `crates/piperine-transpile/src/cache.rs`
**Depends on**: —
**Requirement**: 
**Touches**: TRANSPILER
**Owner**: piperine-transpile lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `cache::a_cache_over_its_bound_drops_the_least_recently_used_entries` passes: with a bound of three stand-in entries, storing a fourth removes the entry used longest ago, and an entry loaded since is kept (`cargo test -p piperine-transpile --test compile`)
- [x] `cache::an_entry_a_process_holds_is_never_dropped` passes: an entry that is held open survives an eviction that would otherwise take it (`cargo test -p piperine-transpile --test compile`)
- [x] `cache::a_cache_limit_that_does_not_parse_is_named` passes: `PIPERINE_CACHE_LIMIT` resolves to its bound, its absence to the default, and a value that does not parse is `TranspileError::Setting` naming it (`cargo test -p piperine-transpile --test compile`)

**Tests**: integration: `crates/piperine-transpile/tests/compile/cache.rs`
**Gate**: Build; `cargo test -p piperine-transpile --test compile`
**Commit**: `fix(transpile): the user compile cache is bounded`

---

#### T571: A derive over a generic part reads the part at the instance

**What**: `#[derive(Default)] struct Wrap<T> { g: G<T> }`, with `impl Default for G<f64>` written, is `E0187` "`Wrap<f64>` does not implement `Default`" on all three CLIs (`v-merge-4g3`, merge point 4g round 3; this is not a float-width choice). A derived trait of a generic struct holds for an instance when each part, read at that instance's arguments, has the trait (H.8 rule 4). So `Wrap<f64>` has the default `Wrap { g: G::<f64>::default() }`, and `Wrap<u8>` with no `impl Default for G<u8>` stays `E0187`, naming the part.
**Where**: `crates/piperine-language/src/types/traits/derives.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_derive_over_a_generic_part_reads_the_part_at_the_instance` passes: `Wrap<f64>::default().g.v` by value in a param value, an analog body and a reaction, and `Wrap<u8>::default()` is one `E0187` naming `G<u8>` and `Default` (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a derive over a generic part reads the part at the instance`

---

#### T572: A closure a method returns is called in a param value

**What**: `((Y { g: |a: f64| a * 2.0 }).put(|a| a * 3.0))(1.0)`, with `impl<T> Y<T> { fn put(self, x: T) -> T { x } }`, gives 3 in an analog and a digital body but `E0321` "a param value is not an expression over params and constants: it reads a call that is not a function" in a param value (`v-merge-4g5`, merge point 4g round 6; the same on `main`). §3.9.2 does not refuse it: the callee is a closure value the method returns, and the closure reads no carrier, so the param value is 3. Calling a function value in a param value is a call like any other.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/control.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_closure_a_method_returns_is_called_in_a_param_value` passes: row 2 of `call_fresh.msl` is 3 in a param value, as it is in an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a closure a method returns is called in a param value`

---

#### T573: A compound assignment over a struct runs in a param value

**What**: `x += G { v: 0.5 }` over `impl Add for G<f32>` and `impl Add for G<f64>` (a local and a field, `k.g += ..`) gives 21016.5, 2001.5 and 1001.5 in an analog and a digital body, but `P0001` "a composite value" in a param value (`v-merge-4g5`, merge point 4g round 6; this is not a float-width choice). A compound assignment is the call of its operator's `impl` and an assignment of the result (§1.5), and the evaluator runs both for a struct as it runs `x = x + G { v: 0.5 }`.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/control.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_compound_assignment_over_a_struct_runs_in_a_param_value` passes: the three rows (a fixed local, an open local, a field) by value in a param value, an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a compound assignment over a struct runs in a param value`

---

#### T574: The fixed-receiver narrowing weighs only the arguments that have a type

**What**: With `impl Tr<f32> for G<f32>` and `impl Tr<f64> for G<f32>`, `(G { v: 0.1f32 }).m(1.0f32, None)` and `.m(1.0f32, |a| a + 1.0)` (summed with the `f64` call, wanted 672 and 673) are `E0164` plus `E0180` plus `E0181` (`v-merge-4g6`, merge point 4g round 6; the same on `main`). The narrowing among one trait's impls for a fixed receiver (`taking_arguments`, §3.7.8) infers every argument, so a waiting argument vetoes. It goes through `accepting_arguments`, as the open-receiver choice does since round 6: a closure or a variant whose type arguments nothing gives is not weighed, and every call form skips it the same way.
**Where**: `crates/piperine-language/src/types/value/methods.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_fixed_receiver_narrows_by_the_arguments_that_have_a_type` passes: the two rows by value (672, 673) in a param value, an analog body and a reaction, both impl orders (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a fixed receiver narrows by the arguments that have a type`

---

#### T575: A generic trait's default over a blanket impl

**What**: A default of `trait Tr<R>` given by a blanket impl `impl<T> Tr<T> for G<T>` is `E0180` "expected `T`, found `f32`" on a `G<f32>` receiver (wanted 555; `v-merge-4g6`, merge point 4g round 6; the same on `main`). The impl's trait arguments are read before its own parameters are solved from the receiver. `default_trait_arguments` and `candidate_substitution` solve the impl's parameters from the receiver (`BoundCheck::impl_takes`) and read `impl_header`'s trait arguments under them, so `R` is `f32`.
**Where**: `crates/piperine-language/src/types/value/methods.rs`
**Depends on**: T177
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: checker lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_generic_default_over_a_blanket_impl_reads_its_arguments` passes: the row by value (555) in a param value, an analog body and a reaction, by the dot and by the path (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a generic default over a blanket impl reads its arguments`

---

#### T576: A float literal receiver keeps its width in a reaction

**What**: `(0.5).min(0.25)` and `(-0.5).abs()` in a reaction are rustc `E0689` ("a transpiler defect"), while a param value and an analog body give 0.25 and 0.5 (`v-merge-4g6`, merge point 4g round 6; the same on `main`). The digital printer writes an unsuffixed float literal as the receiver of a method, and rustc cannot pick the float type of the method. The printer writes the width the check settled as a suffix (`0.5f64.min(0.25)`).
**Where**: `crates/piperine-transpile/src/print/expression.rs`
**Depends on**: T177
**Requirement**: NAME-11
**Touches**: TRANSPILER
**Owner**: piperine-transpile lane of 4h
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_float_literal_receiver_keeps_its_width_in_a_reaction` passes: `(0.5).min(0.25)` and `(-0.5).abs()` by value (0.25, 0.5) in a param value, an analog body and a reaction, and `(0.5f32).min(0.25)` at `f32` (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(transpile): a float literal receiver keeps its width`

---

### Phase 5a: Phase 5 opens; the stage and the table

#### T202: Phase 5 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-5.md`
**Depends on**: T201
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] compat/phase-5.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 5 census`

---

#### T203: Phase 5's sections of `part_i_values.md`

**What**: Move from the reviewed amendment into `docs/spec/part_i_values.md` the sections phase 5 implements: §3 rule 0, the class table, rule 6, §3.1.4. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of the glossary row "stage, position" of `index.md` (draft `amendment/index.md`), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the `E0122` row retired from Part I's table (draft `amendment/part_i_values.md`).
**Where**: `docs/spec/part_i_values.md`
**Depends on**: T202
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 5 of spec-closure in part i values`

---

#### T204: Phase 5's sections of `part_iii_structure.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iii_structure.md` the sections phase 5 implements: §8.2.5 and its four restatements, §8.3.4's table, §8.1.2 (structural params by T1), §8.1.21, the `E0350` row (an event source included); rows `E0304`, `E0318`, `E0336`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of the stage words of Part III §8.1.7, §8.1.19 and §8.3.5 to §8.3.6 (stage `param`, `E0210`, `E0321`, `E0323`, content stage, the stage of `last_accepted`; draft `amendment/part_iii_structure.md`), held back from phase 0.
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T202
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 5 of spec-closure in part iii structure`

---

#### T205: Phase 5's sections of `part_iv_behavior.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iv_behavior.md` the sections phase 5 implements: §14's "Allowed in" column, rules 3 to 5, §14.2.1, the `cross` tolerance row (D-3); rows `E0122`, `E0450`, `E0442`, `E0452`, `E0458`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of the stage words and the Appendix B.2.1 row citations of Part IV: §13 rule 11 and its Resolution, the rows `E0442`, `E0452`, `E0458`, §14.2.3's leaf stage, §14.6.1 to §14.6.2, §14.8.1, §14.14.1 to §14.14.2, §14.15's intro and §14.15.1 and the `last_accepted` row of the core table (draft `amendment/part_iv_behavior.md`), held back from phase 0.  It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §13 rules 12 and 21, the Resolution on rule 21, the `Window` example, the `E0444` rows of §13 and §14 and the §17 row (`E0509`, `E0510`) of §14 (D-3; drafts `amendment/part_iv_behavior.md`, `amendment/d3-cross-tolerances.md`), the declarations paragraph of §14 and the `#[stage(analysis)]` of `convolve`'s signature, the `E0350` row of §14, and the "(rule 11)" reference of §13 rule 4 that T74 hands over.
**Where**: `docs/spec/part_iv_behavior.md`
**Depends on**: T202
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 5 of spec-closure in part iv behavior`

---

#### T206: Phase 5's sections of `appendix_b_grammar.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_b_grammar.md` the sections phase 5 implements: B.2.1 to B.2.3 as the print of T1. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of the table T1 as B.2.1 with its row numbers, which the citations "Appendix B.2.1, row n" of T204 and T205 name (draft `amendment/appendix_b_grammar.md`), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): B.3.3 constraint 10 (`extern "intrinsic"` and `#[stage]` in `std` alone, `E0125`; draft `amendment/appendix_b_grammar.md`), and the Where of G.73 and D13 (B.2.3; draft `amendment/appendix_g_scope.md`).
**Where**: `docs/spec/appendix_b_grammar.md`
**Depends on**: T202
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 5 of spec-closure in appendix b grammar`

---

#### T207: Phase 5's sections of `part_vi_io.md`

**What**: Move from the reviewed amendment into `docs/spec/part_vi_io.md` the sections phase 5 implements: row `E0601`; (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) the §19 syntax (`emit` with a `#[stage(const)]` stream), §19 rule 10 and the `E0602` row (draft `amendment/part_vi_io.md`). A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_vi_io.md`
**Depends on**: T202
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 5 of spec-closure in part vi io`

---

#### T208: The stage order and its inference

**What**: `Stage` (`Const < Param < Analysis < Discrete < Solve < Continuous < Linearized`) and its inference over typed expressions: a compound expression has the latest stage of its parts.
**Where**: `crates/piperine-language/src/types/stage/inference.rs`
**Depends on**: T203, T204, T205, T206, T207
**Requirement**: STAGE-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C187 (STAGE-01 AC 1): `stages::stage01_ac1_give_expression_stage_list_const_param_analysis` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the stage of every expression`

---

#### T209: `#[stage]` on every intrinsic of `std`

**What**: Declare the stage of each intrinsic in `std` (`temperature()` … `analysis`; carrier reads `discrete`; `now()` … `last_accepted(..)` `solve`; probes, `inflow()`, `ddt`, `delay`, `limit`, `noise`, `convolve` `continuous`; `ddx`, `ac_stim`, `bound_step` `linearized`) and the limit of each parameter. Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of Part VII Entry 1 rule 4 (definition and contract) and Entry 12 (§22.8's preamble and rules 1 to 6, and the declarations of §22.8.1 but `last_accepted`, T97), and the `#[stage(const)]` of Entries 4, 7, 8 and 10 (draft `amendment/part_vii_stdlib.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/core.msl`
**Depends on**: T208
**Requirement**: STAGE-01, STAGE-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C188 (STAGE-01 AC 2): `stages::stage01_ac2_classify_temperature_simparam_analysis_multiplicity_analysis_read` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(std): every intrinsic declares its stage`

---

#### T210: `StageContract`: read from `#[stage]` and nowhere else

**What**: `StageContract::of(declaration)` reads `#[stage]`; an intrinsic without it has the latest stage of its arguments; `core_class` by namespace (`types/analog/analog.rs:315`, `pom/design.rs:160`) goes.
**Where**: `crates/piperine-language/src/types/stage/contract.rs`
**Depends on**: T209
**Requirement**: STAGE-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C194 (STAGE-04 AC 1): `stages::stage04_ac1_read_stage_intrinsic_s_result_latest_stage` passes (`lang-types-analog`)
- [x] C195 (STAGE-04 AC 2): `stages::stage04_ac2_stage_left_out_intrinsic_item_result_have` passes (`lang-types-analog`)
- [x] C196 (STAGE-04 AC 3): `stages::stage04_ac3_not_derive_any_rule_namespace_std_core` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `refactor(lang): stages from declarations alone`

---

#### T211: The one effect

**What**: Track "emits" through calls; `emit` written or reached outside a reaction and `analog` is `E0601`.
**Where**: `crates/piperine-language/src/types/stage/effect.rs`
**Depends on**: T208
**Requirement**: STAGE-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C189 (STAGE-02 AC 1): `stages::stage02_ac1_track_one_effect_through_calls_expression_emits` passes (`lang-types-analog`)
- [x] C190 (STAGE-02 AC 2): `stages::stage02_ac2_emit_written_reached_through_function_outside_reaction` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): emits as one effect through calls`

---

#### T212: T1 as data

**What**: `POSITIONS`: the 24 rows of T1 as `PositionRow`s (no macro); a guard compares them with the spec's table.
**Note** (lane A, 2026-12-20): the rows match B.2.1 as written. Row 17's code is `E0444` (restored when T205 landed the code). Two cells still leave out a code that is not yet defined: the `E0231` clauses at row 11 (T330) and `E0607` at row 5 (T360). Add each one when its task lands.
**Where**: `crates/piperine-language/src/types/stage/positions.rs`
**Depends on**: T208
**Requirement**: STAGE-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `stages::the_position_table_is_the_spec_table` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the position table as data`

---

### Phase 5b: One position, one code

#### T213: One code per position, through calls

**What**: An expression later than its position admits raises the row's code, written there or reached through a function, a `let` or a value input, the message naming the chain; a function of an impl on a module is judged at its call; `E0122` is not raised.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T212, T210, T211
**Requirement**: STAGE-03, CODE-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C191 (STAGE-03 AC 1): `positions::stage03_ac1_expression_exceeds_stage_position_admits_report_code` passes (`lang-types-analog`)
- [x] C192 (STAGE-03 AC 2): `positions::stage03_ac2_not_raise_e0122_cases_carry_code_position` passes (`lang-types-analog`)
- [x] C193 (STAGE-03 AC 3): `positions::stage03_ac3_function_impl_module_called_judge_what_reads` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `refactor(lang): one code per position`

---

#### T214: The `const` rows

**What**: A `const` initializer, an array length, a range-index bound, a const generic argument, a discriminant, a `fn` `where` or a `#[stage(const)]` argument later than `const` is `E0188` (a false `fn` `where` `E0127`); a width `E0103`.
**Where**: `crates/piperine-language/src/types/stage/rows/const_rows.rs`
**Depends on**: T213
**Requirement**: POS-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C201 (POS-01 AC 1): `positions::const_rows::pos01_ac1_initializer_const_array_length_bound_range_index` passes (`lang-types-analog`)
- [x] C202 (POS-01 AC 2): `positions::const_rows::pos01_ac2_integer_float_width_later_than_const_report` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs` (each row written in place and through a `fn`)
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the const rows of t1`

---

#### T215: `include_str` wherever an expression is

**What**: A `const` argument makes `include_str` legal anywhere (`E0610` retired); a later argument is `E0611`.
**Where**: `crates/piperine-language/src/types/stage/rows/include_str.rs`
**Depends on**: T213
**Requirement**: POS-01, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C204 (POS-01 AC 4): `positions::include_str_row::pos01_ac4_argument_include_str_later_than_const_report` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): include_str in any position`

---

#### T216: A param default; a placement in a const position

**What**: A param default later than `const` is `E0321`, `E0323` for an `analysis`-stage read at any depth; a module placed in a `const` row or a param position is `E0352`.
**Where**: `crates/piperine-language/src/types/stage/rows/param_default.rs`
**Depends on**: T213
**Requirement**: POS-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C205 (POS-01 AC 5): `positions::param_default_row::pos01_ac5_default_param_later_than_const_report_e0321` passes (`lang-types-analog`)
- [x] C206 (POS-01 AC 6): `positions::param_default_row::pos01_ac6_module_placed_const_row_param_position_report` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the param default row`

---

#### T217: The `param` rows

**What**: A bound param value later than `param` is `E0321` (`E0323`); a param `where` that reads a later param, a carrier or a probe, or is not `bool`, `E0318`; a module `where` checked at instantiation with `E0304`; an initial value later than `param` `E0210` (`E0323` for an `analysis` read).
**Where**: `crates/piperine-language/src/types/stage/rows/param_rows.rs`
**Depends on**: T213
**Requirement**: POS-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C207 (POS-02 AC 1): `positions::param_rows::pos02_ac1_bound_param_value_placement_s_block_alias` passes (`lang-types-analog`)
- [x] C208 (POS-02 AC 2): `positions::param_rows::pos02_ac2_where_param_reads_later_param_carrier_probe` passes (`lang-types-analog`)
- [x] C209 (POS-02 AC 3): `modules::pos02_ac3_module_where_reads_const_generics_params_check` passes (`lang-types-modules`)
- [x] C210 (POS-02 AC 4): `positions::param_rows::pos02_ac4_initial_value_signal_port_bundle_field_node` passes (`lang-types-analog`)

**Tests**: unit: `types_analog/positions.rs`, `types_modules/modules.rs`
**Gate**: Build; Run lang-types-analog; Run lang-types-modules
**Commit**: `feat(lang): the param rows of t1`

---

#### T218: Definitions, `in` arguments, `at`

**What**: A definition, an anonymous definition or its `after` later than `discrete` is `E0336`; an `in` port argument `E0316`; an `at` argument, in place or through a value input, `E0442`.
**Where**: `crates/piperine-language/src/types/stage/rows/discrete_rows.rs`
**Depends on**: T213
**Requirement**: POS-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C212 (POS-03 AC 1): `positions::discrete_rows::pos03_ac1_definition_anonymous_definition_delay_after_later_than` passes (`lang-types-analog`)
- [x] C213 (POS-03 AC 2): `positions::discrete_rows::pos03_ac2_argument_port_later_than_discrete_report_e0316` passes (`lang-types-analog`)
- [x] C214 (POS-03 AC 3): `positions::discrete_rows::pos03_ac3_argument_later_than_discrete_written_there_through` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the discrete rows of t1`

---

#### T219: The `td` of `delay` (exception 8)

**What**: A `td` later than `analysis` with `max` left out is `E0452`; with `max` a varying `td` is legal.
**Where**: `crates/piperine-language/src/types/stage/rows/delay_row.rs`
**Depends on**: T213
**Requirement**: POS-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C215 (POS-03 AC 4): `positions::delay_row::pos03_ac4_td_delay_whose_max_left_out_later` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the delay row of t1`

---

#### T220: Selectors of a branch with a potential contribution

**What**: A selector later than `solve` is `E0414`; two kinds enabled together are `E0415` at elaboration when every selector is at most `param`, else `E0418` in the run.
**Where**: `crates/piperine-language/src/types/stage/rows/selector_rows.rs`
**Depends on**: T213
**Requirement**: POS-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C216 (POS-03 AC 5): `positions::selector_rows::pos03_ac5_selector_contribution_branch_has_potential_contribution_later` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the selector rows of t1`

---

#### T221: The `continuous` and `linearized` rows

**What**: A body `let`, a value input argument, a result expression, an `on` head or a core-module input that is `linearized` is `E0450`; a placement in a reaction body or a `fn`, method or closure, an event source included, is `E0350`.
**Where**: `crates/piperine-language/src/types/stage/rows/continuous_rows.rs`
**Depends on**: T213
**Requirement**: POS-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C217 (POS-04 AC 1): `positions::continuous_rows::pos04_ac1_body_let_argument_value_input_result_expression` passes (`lang-types-analog`)
- [x] C218 (POS-04 AC 2): `positions::continuous_rows::pos04_ac2_module_placed_reaction_body_body_fn_method` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the continuous rows of t1`

---

#### T222: Connections, traces, statements of the wrong kind

**What**: An expression at an `out` port is `E0314`, at a carrier port that is no `in` port `E0315`; `sim` or `checks` from `analog` `E0603`; `<-`/`+>` in the wrong block `E0404`, in a `fn` `E0121`; a loose statement in `digital` `E0434`.
**Where**: `crates/piperine-language/src/types/stage/rows/port_rows.rs`
**Depends on**: T213
**Requirement**: POS-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C219 (POS-04 AC 3): `positions::port_rows::pos04_ac3_expression_stands_out_port_report_e0314_carrier` passes (`lang-types-analog`)
- [x] C220 (POS-04 AC 4): `positions::port_rows::pos04_ac4_site_reached_analog_writes_sim_checks_report` passes (`lang-types-analog`)
- [x] C221 (POS-04 AC 5): `positions::port_rows::pos04_ac5_written_block_wrong_kind_report_e0404_fn` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the port and statement rows of t1`

---

#### T223: A function's body admits what its call admits

**What**: A function body admits what the call site admits, at most `continuous`; an excess carries the code of the caller's position.
**Where**: `crates/piperine-language/src/types/stage/rows/function_bodies.rs`
**Depends on**: T213
**Requirement**: POS-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C222 (POS-04 AC 6): `positions::function_bodies::pos04_ac6_function_called_body_admit_what_call_site` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): function bodies judged at their calls`

---

#### T583: An `Int<N>` of a generic function lifts through `Lift<Int<M>>`

**What**: `fn w<const N: usize>(x: Int<N>) -> f64 { lf(x) }`, with `fn lf(a: L) -> f64` and `impl<const M: usize> Lift<Int<M>> for L` beside `impl Lift<u8> for L`, is refused `E0180` "expected `L`, found `Int<N>`" (`v4h-checker3`, finding Q2; `E0180` and `E0181` on the base `b71d7f867`; filed as T578 in 4h, moved to 5b by the relocation rule of merge point 4h). §1.4.9 and the lift rule take it: `Int<N>` is an `Int<M>` with `M = N`, and `u8` is no `Int<N>`, so the one impl left is `Lift<Int<M>>` and `w(7i8) + w(7) * 1000` is 807 + 3 207 000. The lift weighs a const-generic argument against an impl over a const width as a call does.
**Where**: `crates/piperine-language/src/types/value/lift.rs`
**Depends on**: T557, T213
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [x] `fixes::an_integer_of_a_generic_function_lifts_through_a_const_width_impl` passes: `w(7i8) + w(7) * 1000.0` by value (3 207 807) in a param value, an analog body and a reaction (`parity-values`). Lane C, 2026-12-20: the analog body and the reaction hold 3 207 807; the param value is `P0001` in today's evaluator, the defect T584 (6c) owns for the bound and the operator, so T584 now holds that position of this test. The test is named `an_integer_of_..`, not `an_int_of_..`: the naming guard does not declare `int`

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): an int of a generic function lifts through a const width`

---

#### T589: A const width shared by two literals ties the width, not the sign

**What**: Literals given to one `Int<M>` are held as one variable, the first literal's, sign and width alike, so a signature that writes `M` under two signs fails: `hu(1) + 2` over `fn hu<const M: usize>(x: Int<M>) -> UInt<M>` is `E0180` "expected `u32`, found `u32`" (wanted 3), and `gx(1, 2u8)` over `Int<M>` and `UInt<M>` is `E0180` (wanted 803) (`v4h-checker4`, merge point 4h item 11; pre-existing). A const parameter ties the widths of the literals given to it; each literal's sign is its own position's (§1.4.9).
**Where**: `crates/piperine-language/src/types/value/literals.rs`
**Depends on**: T539, T213
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_const_width_ties_the_width_of_its_literals_not_the_sign` passes: `hu(1) + 2` (3) and `gx(1, 2u8)` (803), by value in a param value, an analog body and a reaction (`parity-values`) Round 2 (`v5c` B1, 2026-12-20): a literal beside a caller's own `UInt<N>` or `Int<N>` shares `N` through the same width tie (`join_caller_width`; only a parameter of the declaration being checked), so `cw(2u8)` with `gx(1, b)` is 8021 and `cw(2u8) + cw(2u16) * 1e5` 1 602 108 021, both argument orders and both signs; a literal no instance's width holds is `E0909` where the instance is made (`fixes::a_literal_beside_a_callers_generic_width_shares_it`). Round 3 (`v5c2` B2, 2026-12-20): a const parameter of the item being checked is opaque in its body (§3 rule 9): `Int<N>` or `UInt<N>` given where an `i8` or a `u8` is wanted, directly or through a literal joined to `N` (`k + 1i8`, `let z: i8 = k`, `h(k)`, after the call or before it), is one `E0180` (`CheckedType::fixes_an_opaque_width`, read by `compatible_at`; `fix_width` refuses a width joined to a caller's term); a parameter of an item being weighed stays open (`fixes::a_caller_width_is_never_a_fixed_width`, ten forms).

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a const width ties its literals' width, not the sign`

---

#### T590: An integer literal no impl takes is refused at the argument

**What**: `x.tf(7)` where the one impl is `Tf<Float<M>>` is `E0181` (`v4h-checker4`, merge point 4h item 12; pre-existing). §1.4.9 says an argument no `impl` takes by its type is refused at the argument (`E0180`): `7` is an integer, which no `Float<M>` holds, so the choice leaves no impl and the one call check (§3.2.18) refuses it by the code of its form.
**Where**: `crates/piperine-language/src/types/generics/inference.rs`
**Depends on**: T539, T213
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [x] `expected_types::an_integer_literal_no_impl_takes_is_refused_at_the_argument` passes: `x.tf(7)` with only `Tf<Float<M>>` is one `E0180` at the argument, by the dot and by the trait path (`lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(types): an integer literal no impl takes is refused at it`

---

#### T592: `Self::k()` in a generic impl is the impl's own instance

**What**: `Self::k()` inside `impl<T> G<T> { fn k() -> f64 { .. } fn m(self) -> f64 { Self::k() } }` is `E0181` "cannot infer the type parameter `T` of `G::k`", alone and with a trait impl `impl Nm for G<f32> { fn k() .. }` beside it (`v4h-elab3`, and `v4h-elab6` L3; pre-existing; probed again at the merge of the elaboration lane of 4h, 3cf8edfbc). Inside an impl, `Self` is the impl's self type with its own parameters, so `Self::k` is the item of the instance the method runs for (§3.7.9), and the trait impl rank 1 covers is no candidate (§3.7.8). `G::k()` with neither an argument nor an expected type that gives `T` stays `E0181` (§1.4.4); `G::<f32>::k()` already runs.
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T549, T213
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [x] `fixes::self_in_a_generic_impl_calls_the_item_of_its_instance` passes: `(G { v: 1.0 }).m()` with `Self::k()` in `impl<T> G<T>` (8), and with `impl Nm for G<f32>` beside it (7), by value in a param value, an analog body and a reaction, both item orders; `G::k()` with nothing giving `T` is one `E0181` (`parity-values`) Lane C, 2026-12-20: `Self` gives the arguments of the enclosing `impl`'s self type to the type segment (`learn_from_type_segment`, `associated.rs`). The row "with `impl Nm for G<f32>` beside it (7)" cannot be 7 under §3.7.8 (the inherent `k` covers `G<f32>`, F15), so it is pinned as 8 + 80 = 88 for `Gn<f64>` and `Gn<f32>`; the 7 is the rank-2 row, `Self::k()` in an `impl<T> Gr<T>` that does not write `k` beside `impl Nm for Gr<f32>`. Round 2 (`v5c` later item 2, 2026-12-20): with no inherent `impl` writing `k`, `Self::k()` in `impl<T> G<T>` goes through the same per-instance dispatch (`inherent_item_by_instance`, the trait `impl`s alone): `impl Nm for G<f32>` (32) and `impl Nm for G<f64>` (64) give 6432 (it was 3232), and with only the `G<f32>` impl the instance for `G<f64>` is `E0161` (it was 7) (`fixes::self_in_a_generic_impl_reaches_the_trait_impl_of_its_instance`).

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(types): self in a generic impl calls the item of its instance`

---

#### T579: An empty array literal takes its type from the other operand

**What**: `fn g<T: PartialEq>(a: [T; 0]) -> bool { [] == a }` is `E0181` (no type for `[]`), though the right operand gives `[T; 0]` (`v4h-elab` PRE-5, pre-existing). An operand that waits for its type is typed against the other operand's type, as `None == a` is, by the one check of the call (`call_bounds_hold`). Filed in 4h by its elaboration lane, moved to 5b by the relocation rule of merge point 4h.
**Where**: `crates/piperine-language/src/types/value/operators.rs`
**Depends on**: T539, T213
**Requirement**: CALL-02
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::an_empty_array_takes_its_type_from_the_other_operand` passes: `[] == a` and `a == []` with `a: [T; 0]` through `T: PartialEq` give 1, by value in a param value, an analog body and a reaction (`api-session`) Lane C, 2026-12-20: the change sits in `waiting.rs`, which `literal_last` reads for both operands of `==`: `[]` is a form that waits for its expected type, as `None` is, so the operand order puts it second.

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): an empty array takes its type from the other operand`

---

#### T581: A method with `self` called by path through an owner with arguments takes that owner's `impl`

**What**: `G::<f32>::k(G { v: 1.0f32 })`, the call by path of a method with `self` that `impl G<f32>` and `impl G<f64>` both write, is `E0180`: the path takes the `self` type of the first `impl` written (`G<f64>`), not the one the owner's arguments choose (`v4h-elab` round 2, PRE-8, pre-existing). A function with `self` is left out of the owner choice that `Self::k`, `G::<f32>::k` and `G::k` go through (round 3 of the elaboration lane of 4h). The owner's arguments choose the `impl` by the lookup of §3.7.8 for a method called by path too, and with no arguments written its receiver argument's type does. Filed in 4h by its elaboration lane, moved to 5b by the relocation rule of merge point 4h.
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T549, T213
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_method_called_by_path_through_an_owner_with_arguments_runs_its_impl` passes: `G::<f32>::k(G { v: 1.0f32 }) + 100 G::<f64>::k(G { v: 1.0 })` with `fn k(self)` in `impl G<f32>` (32) and `impl G<f64>` (64) is 6432, by value in a param value, an analog body and a reaction, in both orders of the `impl`s and of the items (`api-session`) Lane C, 2026-12-20: also with no arguments written, `G::k(G { v: 1.0f32 }) + 100 G::k(G { v: 1.0f64 })` is 6432 (the receiver's type chooses as by the dot; an open float two `impl`s take is `E0181`); eight `owner_path` call-matrix cells.

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(types): a method called by path through an owner takes its impl`

---

#### T601: A method called through a trait bound carries the effect of its impl

**What**: `fn t<T: Noter>(x: T) -> f64 { x.note() }` with `impl Noter for N { fn note(self) -> f64 { emit("trace", v: 1.0); 1.0 } }` is clean where `t(N {})` is a `let` of a module body (the 5a verification, pre-existing): a call through a bound (`Callee::Bound`) reaches the trait's method, which has no body, so the effect inference finds no emission. The effect of a call through a bound is the effect of the impl the bound resolves to where the call is instantiated (Appendix B.2.1, P4.2), as the stage of the call is; a call there is `E0601` naming the chain to `emit`, and the same call in a reaction stays clean. The 5a fix round carried the effect through function values (B3); a bound's method is not a function value, so that path does not cover it.
**Where**: `crates/piperine-language/src/types/stage/inference.rs`
**Depends on**: T213
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [ ] `stages::a_method_called_through_a_bound_carries_the_effect_of_its_impl` passes: `t(N {})` above in a module-body `let` is one `E0601` at the call whose message names `t` and `note`, a trait whose impl does not emit stays clean, and the emitting call in a reaction is clean (`lang-types-analog`)
- [ ] `stages::the_result_of_a_call_through_a_bound_holds_its_function_value` passes (the stage twin, the 5a verification round 6, tb1, a silent acceptance): `fn t<T: Mk>(x: T) -> f64 { x.mk()() }` with `impl Mk for L { fn mk(self) -> fn() -> f64 { later } }` makes `const K: f64 = t(L {})` one `E0188` naming `t`, `mk` and `later`; an impl that returns `early` stays clean (`lang-types-analog`)
- [ ] `stages::a_generic_function_passed_as_a_value_carries_its_instance_and_a_blanket_impl_its_bounds` passes (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a method called through a bound carries its impl's effect`

---

#### T610: An intrinsic function value read outside a call argument has its position's code

**What**: `q = (if true { now } else { gmin })();` and `q = { let h = (now, 1.0); (h.0)() };` in a definition get no `E0336` from the checker, and the same forms in a param default or a `const` no `E0321` or `E0188` (the 5a verification round 2, candidate 3): the judge classifies the excess as written (cause `Declared(now)` reached through the function value), and a row that does not judge a written excess drops it; elaboration then refuses each with `P0001` ("a function without a body … not supported yet"), loud but the wrong code. A closure or a user function in the same forms is judged correctly. A follow-up of T214, T216 and T218 (landed in 5b): rows 1, 7 and 12 judge what is reached through a function value called there as reached through a call, each with its code, so no `P0001` row remains for these forms.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T214, T216, T218
**Requirement**: POS-01
**Touches**: front end
**Owner**: front end: checker lane of 5b
**Executor**: Sonnet

**Done when**:

- [ ] `positions::an_intrinsic_function_value_called_out_of_place_has_its_position_code` passes: the two forms above are one `E0336` in a definition, one `E0321` in a param default and one `E0188` in a `const`, each naming `now`, and none reaches elaboration as `P0001` (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): an intrinsic function value called out of place has its code`

---

### Phase 5c: Structural params, the content stage, deletions

#### T224: Structural params by T1

**What**: A param read in a † row is structural and no other read marks it; every selector of a branch with a potential contribution depending on params only makes them structural (exception 11).
**Where**: `crates/piperine-language/src/types/stage/structural.rs`
**Depends on**: T213
**Requirement**: STAGE-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C197 (STAGE-05 AC 1): `structural_params::stage05_ac1_param_read_position_admits_only_const_row` passes (`lang-types-modules`)
- [x] C198 (STAGE-05 AC 2): `structural_params::stage05_ac2_selector_branch_has_potential_contribution_depends_params` passes (`lang-types-modules`)

**Tests**: unit: `crates/piperine-language/tests/types_modules/structural_params.rs`
**Gate**: Build; Run lang-types-modules
**Commit**: `feat(lang): structural params by the position table`

---

#### T225: `ddx`, `ac_stim`, `bound_step` only in `analog`

**What**: Written in a body `let`, a value input, a definition, a reaction or a `fn` they are `E0450`; in a statement of `analog` they are legal (exception 12).
**Where**: `crates/piperine-language/src/types/stage/rows/continuous_rows.rs`
**Depends on**: T221
**Requirement**: STAGE-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C199 (STAGE-06 AC 1): `positions::linearized_forms::stage06_ac1_ddx_ac_stim_bound_step_written_body` passes (`lang-types-analog`)
- [x] C200 (STAGE-06 AC 2): `positions::linearized_forms::stage06_ac2_ddx_ac_stim_bound_step_written_statement` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Deviation**: the definition position gives `E0336`, not `E0450` as the AC text says: B.2.1 row 12 names E0336 (PARA REVISÃO; the code is unchanged).
**Commit**: `feat(lang): linearized forms only in analog`

---

#### T226: The content stage of an elaboration value

**What**: An elaboration value has the latest stage of its selector, its environment and what each leaf reads (closure parameters `const`), read from today's checked forms of closures and events.
**Where**: `crates/piperine-language/src/types/stage/content.rs`
**Depends on**: T213
**Requirement**: ELAB-05
**Touches**: front end
**Rework**: the reader of today's checked forms is replaced in phase 6; the inference stays
**Executor**: Opus

**Done when**:

- [x] C120 (ELAB-05 AC 1): `stages::elab05_ac1_give_elaboration_value_latest_stage_selector_values` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/stages.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the content stage`

---

#### T227: Tolerances and `max` by stage; `E0458` by content

**What**: A `convolve` tolerance or a `delay` `max` constant during the analysis but no literal, param or operator is legal; `|lag| k * v(a)` as a `second_integral` is `E0458`.
**Where**: `crates/piperine-language/src/types/stage/rows/core_inputs.rs`
**Depends on**: T226
**Requirement**: ELAB-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C121 (ELAB-05 AC 2): `convolve::elab05_ac2_tolerance_convolve_max_delay_constant_during_analysis` passes (`lang-types-analog`)
- [x] C122 (ELAB-05 AC 3): `convolve::elab05_ac3_lag_k_v_given_second_integral_convolve` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/convolve.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): core inputs by their content stage`

---

#### T228: D-3: the stage of `cross`'s `ttol` and `etol`

**What**: `cross` declares `#[stage(param)]` on `ttol` and `etol`; a later value raises the code T3 proposed and the amendment wrote. Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of Part V §17.3 for D-3: the Resolution without the carrier-tolerance sentence, the `E0510` row's phase and the `E0444` row (drafts `amendment/part_v_execution.md`, `amendment/d3-cross-tolerances.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/types/stage/rows/cross_tolerances.rs`
**Depends on**: T213
**Requirement**: POS-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_late_cross_tolerance_has_its_code` passes (`lang-types-analog`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `feat(lang): the stage of the cross tolerances`

---

#### T602: The outer-first skip of the judge keys on the file

**What**: The judge says one fault once by skipping a site inside a position of the same row that already reported (`reported` keyed by `(row, Span)`); a span is a byte offset, so a same-row fault in another file whose offsets fall inside the reported span is hidden (the 5b verification, F1). The key gains the file. Filed by the 5b verification, implemented in 5c.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T213
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 5c
**Executor**: Sonnet

**Done when**:

- [x] `positions::value_input_positions::a_fault_in_another_file_is_not_hidden_by_the_outer_first_skip` passes: two files with a body `let` of `ac_stim`, offsets overlapping, give one `E0450` each (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): the outer-first skip keys on the file`

---

#### T603: Three wordings of Appendix B.2.2 and Part III match B.2.1

**What**: Appendix B.2.2 item 2 says "a value input" where the code means a value input of a module placed in a module body (row 20, §14.3.1). Item 3 says `E0443` is retired, and the Part IV row keeps it for `analog`, a definition and an argument. The Part III `E0323` row reads as covering rows 1 and 9, which give `E0188` and `E0318`. Filed by the 5b verification, implemented in 5c.
**Where**: `docs/spec/appendix_b_grammar.md`
**Depends on**: T206
**Requirement**: POS-03
**Touches**: spec
**Owner**: front end: checker lane of 5c
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-language --test spec_structure` passes with the three wordings changed

**Tests**: integration: `crates/piperine-language/tests/spec_structure`
**Gate**: Run lang-spec
**Commit**: `docs(spec): three wordings of the position table match its rows`

---

#### T604: One fault is said once

**What**: A value already reported at its binding is not reported again where it is read: `let y = ac_stim(1.0); let z = y;` is one `E0450`, at `let y`; a const generic argument that is later than `const` is one `E0188`; a width later than `const` is one `E0103`, the code of its row 2 (the spec wins over the earlier `E0188` of T214). Implemented once in the judge (`reported_values`); the pair of a `fn` body and its caller in rows 20 and 22 stays, both rows sanction it. Filed by the 5b verification (F4), implemented in 5c.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T602
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 5c
**Executor**: Sonnet

**Done when**:

- [x] `positions::one_fault_once::a_fault_is_said_once` passes: the three cases above give one diagnostic each (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): one fault is said once`

---

#### T605: `at` through a value input is `E0442`

**What**: `module Det(x: f64) -> Event { at(x) }` with `Det(v(p))` is `P0004` at elaboration ("an `at` argument reads a probe"); the argument of a value input that the `at` of the callee reads is a position of row 14, as `definition_value_input` makes one of row 12, so it is `E0442` (Part IV §13 rule 11). The callee may be typed after its caller, so the inputs an `at` reads are matched once every declaration is typed. Filed by the 5b verification (F3), implemented in 5c.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T218
**Requirement**: POS-03
**Touches**: front end
**Owner**: front end: checker lane of 5c
**Executor**: Sonnet

**Done when**:

- [x] `positions::value_input_positions::an_at_through_a_value_input_is_e0442` passes (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): at through a value input is in row 14`

---

#### T229: `FunctionClass` and the matrices go

**What**: Delete `FunctionClass` (`types/value/class.rs:10`), `judge_core_place` (`types/analog/analog.rs:126`), the event slot checks (`types/carrier/event.rs:163`, `:174`), `types/analog/continuity.rs`, `Callee::{CoreModule, CoreFunction, Intrinsic}`, the early returns of `types/value/call.rs:137`; the `Analog` rows `AnalysisOf…`, `CorePrimitive` and the wrong-argument-count rows go with `E0141`.
**Where**: `crates/piperine-language/src/types/value/class.rs`
**Depends on**: T224, T225, T227, T228, T223, T222, T220, T219, T218, T217, T216, T215, T214
**Requirement**: STAGE-03, REF-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-language` passes with the files deleted
- [x] `every_refused_form_has_a_row` passes (`lang-refusals`)

**Note** (2026-12-22, the orchestrator's ruling at the phase 5 integration; verification v229, PASS as partial): `FunctionClass` (`types/value/class.rs`), `types/analog/continuity.rs` and `Callee::{CoreModule, CoreFunction}` are deleted. What stays live is re-owned by **T303** (phase 6): `Callee::Core` (the one variant that replaced the two), the event slot checks (`E0443`, and `E0354` for an `Event` result), the `Analog` refusal rows `AnalysisOf…`, `CorePrimitive` and the wrong-argument-count rows, `E0141`, and the early returns of `types/value/call.rs:137` (`intrinsic_placement`, the entry into `Callee::Core`).

**Tests**: every target of `piperine-language`
**Gate**: Build; Run lang-types-analog; Run lang-refusals
**Commit**: `refactor(lang): delete the function classes and placement matrices`

---

#### T230: Close phase 5: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-5.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T229
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [x] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [x] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 5 of spec-closure pinned`

---

### Phase 6a: Phase 6 opens; text and the evaluator's core

#### T231: Phase 6 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-6.md`
**Depends on**: T230, T107, T116
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] compat/phase-6.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 6 census`

---

#### T232: Phase 6's sections of `part_i_values.md`

**What**: Move from the reviewed amendment into `docs/spec/part_i_values.md` the sections phase 6 implements: §1.2.9, §1.4.7, §1.5.11, §3 rule 7, §3.1.5, §3.1.6, §3.9.3, §3.9.4 (`const fn` leaves). A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of the glossary row "reference" of `index.md` (§3 rule 7, P2.8; draft `amendment/index.md`), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §1.2.10, §3 rule 12, the `self is` cells of §3.1's table, §3.1.1, §3.9.2, §3.9.7, the `E0106` row of §1, the rows `E0126` and `E0133` of Part I (draft `amendment/part_i_values.md`); and the glossary rows of `index.md` for elaboration value, leaf, selector, environment, required, conditional, specialised and residual (draft `amendment/index.md`).
**Where**: `docs/spec/part_i_values.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in part i values`

---

#### T233: Phase 6's sections of `part_ii_carriers.md`

**What**: Move from the reviewed amendment into `docs/spec/part_ii_carriers.md` the sections phase 6 implements: §7 rule 9. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §7 rule 13 (draft `amendment/part_ii_carriers.md`).
**Where**: `docs/spec/part_ii_carriers.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in part ii carriers`

---

#### T234: Phase 6's sections of `part_iii_structure.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iii_structure.md` the sections phase 6 implements: §8.2.12, §8.2.14, §8.3.14, §8.4.1, §8.4.6; rows `E0126`, `E0133`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §0.5 row 7 of `index.md` and its glossary row "named value" (a result, a body `let`, P5.4; draft `amendment/index.md`).
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in part iii structure`

---

#### T235: Phase 6's sections of `part_iv_behavior.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iv_behavior.md` the sections phase 6 implements: §13 rule 8, §14 rule 9; rows `E0441`, `E0443`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the opening of §13 (`Event` an intrinsic struct and an elaboration value), §13 rule 10 (`cross` and `at` intrinsic modules), the Resolution of §14 on rules 3, 4 and 9 (draft `amendment/part_iv_behavior.md`).
**Where**: `docs/spec/part_iv_behavior.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in part iv behavior`

---

#### T236: Phase 6's sections of `part_vi_io.md`

**What**: Move from the reviewed amendment into `docs/spec/part_vi_io.md` the sections phase 6 implements: `include_str` (`part_vi_io.md:168`); rows `E0610`, `E0611`, `E0606`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §19 rule 11 (`RecordValue` structural, `()` printed; draft `amendment/part_vi_io.md`).
**Where**: `docs/spec/part_vi_io.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in part vi io`

---

#### T237: Phase 6's sections of `appendix_b_grammar.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_b_grammar.md` the sections phase 6 implements: (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) the `const fn` of `fn_decl` (B.3.2) and B.3.3 item 6 (P3.5); the `const fn` row of B.3.6 lands with T254, the code accepting `const fn` until then; B.2.3 is T206's. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/appendix_b_grammar.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in appendix b grammar`

---

#### T238: Phase 6's sections of `appendix_c_implementation.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_c_implementation.md` the sections phase 6 implements: C.1.1 as a note, C.2 (the three limits, the three equality exposures); rows `E0106`, `E0341`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the sentence that opens C.1 (a residual call, unless the type is an elaboration value; draft `amendment/appendix_c_implementation.md`).
**Where**: `docs/spec/appendix_c_implementation.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in appendix c implementation`

---

#### T239: Phase 6's sections of `appendix_h_library.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_h_library.md` the sections phase 6 implements: `:191`, `:256`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/appendix_h_library.md`
**Depends on**: T231
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [x] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [x] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 6 of spec-closure in appendix h library`

---

#### T240: R-4: how today's lowering runs `q1c.msl`

**What**: Read how today's lowering runs a closure that wraps itself in a run-time loop (`g = |x: u8| g(x) + i`, probe `q1c.msl`) and record whether the IR enum of an elaboration value needs a boxed payload; the answer decides T249.
**Where**: `.specs/features/spec-closure/r4-recursive-environments.md`
**Depends on**: T231
**Requirement**: ELAB-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `control::q1c_gives_31_for_g_of_10_at_n_7` passes on today's tree (`lang-elab-values`), recorded

**Tests**: integration: `crates/piperine-language/tests/elab_values/control.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `docs(specs): r-4, recursive closure environments`

---

#### T241: `Evaluator::known`: the required mode

**What**: The new module `src/evaluation/`: `KnownValue`, `Evaluator::known(expression, environment)` over the value language (expressions, statements, patterns, calls, the Appendix H methods), reading the POM and `Types` and writing neither.
**Where**: `crates/piperine-language/src/evaluation/known.rs`
**Depends on**: T232, T233, T234, T235, T236, T237, T238, T239
**Requirement**: EVAL-02
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C149 (EVAL-02 AC 1): `evaluation::eval02_ac1_give_expression_residual_ir_expression_known_value` passes (`lang-elab-values`)

**Tests**: unit: `crates/piperine-language/tests/elab_values/evaluation.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): the evaluator's known mode`

---

#### T242: `Evaluator::residual`

**What**: `Evaluated { residual, known, value }` for every expression; a known value only where a required position asks one; no substitution elsewhere (`if run_time { 1 / 0 } else { .. }` panics with `E0105` only if reached).
**Where**: `crates/piperine-language/src/evaluation/residual.rs`
**Depends on**: T241
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C155 (EVAL-03 AC 4): `evaluation::eval03_ac4_expression_no_required_position_lower_written_not` passes (`lang-elab-values`)

**Tests**: unit: `crates/piperine-language/tests/elab_values/evaluation.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): the evaluator's residual mode`

---

#### T243: `PositionClass` from the position row

**What**: `Required`, `Conditional`, `Specialised`, `Residual` computed from T1's row and the stage, never from what could be computed; a panic in a required position is `E0104`.
**Where**: `crates/piperine-language/src/evaluation/classes.rs`
**Depends on**: T242
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C152 (EVAL-03 AC 1): `evaluation::eval03_ac1_position_admits_only_const_const_row_t1` passes (`lang-elab-values`)

**Tests**: unit: `crates/piperine-language/tests/elab_values/evaluation.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): position classes`

---

#### T244: Demand-driven order

**What**: A const position is typed, then evaluated, the evaluation demanding the check of what it calls; the checker calls the same evaluator for a length or a const argument and keeps what it learns in `Types` or a side table; a demand that reaches itself is `E0188` naming the chain. Lands the sentences of Part I §1.2.3 and §3.9.5 on a length or a constant that depends on itself (`E0188`, the message naming the chain; draft `amendment/part_i_values.md`), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the rewritten `E0188` rows of Part I §3.9 and Part IV §14 (drafts `amendment/part_i_values.md`, `amendment/part_iv_behavior.md`).
**Where**: `crates/piperine-language/src/evaluation/demand.rs`
**Depends on**: T241
**Requirement**: EVAL-02
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C150 (EVAL-02 AC 2): `generics::eval02_ac2_checker_needs_array_length_const_argument_call` passes (`lang-types-generics`)
- [x] C151 (EVAL-02 AC 3): `evaluation::eval02_ac3_required_evaluation_reaches_itself_const_usize_b` passes (`lang-elab-values`)

**Tests**: unit: `types_generics/generics.rs`, `elab_values/evaluation.rs`
**Gate**: Build; Run lang-types-generics; Run lang-elab-values
**Commit**: `feat(lang): demand-driven evaluation`

---

#### T245: The three limits of Appendix C.2

**What**: `EvaluationLimits { steps, specialisations, instance_depth }`: past the step or specialisation limit `E0106`, past the instance depth `E0341`; `E0106`'s row leaves `code_owners.tsv`.
**Where**: `crates/piperine-language/src/evaluation/limits.rs`
**Depends on**: T241
**Requirement**: EVAL-07, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C171 (EVAL-07 AC 1): `evaluation::eval07_ac1_required_evaluation_passes_step_limit_appendix_c` passes (`lang-elab-values`)
- [x] C172 (EVAL-07 AC 2): `instances::eval07_ac2_nesting_instances_passes_instance_depth_limit_c` passes (`lang-elab-structure`)
- [x] C383 (edge case 7): `evaluation::edge7_recursion_s_type_const_arguments_grow_level` passes (`lang-elab-values`)

**Tests**: unit: `elab_values/evaluation.rs`, `elab_structure/instances.rs`
**Gate**: Build; Run lang-elab-values; Run lang-elab-structure
**Commit**: `feat(lang): the evaluation limits`

---

#### T246: The family table

**What**: A table that says, per position family, whether it calls the evaluator or the old path; each later step of phase 6 flips its row and deletes the old path; T305 deletes the table.
**Where**: `crates/piperine-language/src/elaboration/families.rs`
**Depends on**: T243
**Requirement**: EVAL-01
**Touches**: front end
**Rework**: deleted at the end of phase 6
**Executor**: Sonnet

**Done when**:

- [x] `evaluation::the_family_table_names_every_position_family` passes (`lang-elab-values`)

**Tests**: unit: `crates/piperine-language/tests/elab_values/evaluation.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): the family table of the evaluator's landing`

---

#### T609: An uncalled closure in a reported statement is judged; T610 has its test

**What**: In the same file a never-called closure literal inside a statement that already reported is hidden by the outer-first skip (`let y = ac_stim(1.0) + { let g = |x| { bound_step(x); x }; 0.0 }`, the 5b verification F2), and the Done-when test of T610 (`positions::an_intrinsic_function_value_called_out_of_place_has_its_position_code`) is closed in behaviour but was never written. The skip stops at a closure literal, which is a position of its own (row 24); the test of T610 is written.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T610, T602
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::an_intrinsic_function_value_called_out_of_place_has_its_position_code` and `positions::a_closure_in_a_reported_statement_is_judged` pass (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a closure in a reported statement is judged`

---

#### T644: The T602 test nests one file's span inside the other's

**What**: The Done-when test of T602 (`positions::value_input_positions::a_fault_in_another_file_is_not_hidden_by_the_outer_first_skip`) does not pin the defect it was written for: its two spans overlap but do not nest (`two.msl` 23..35, `one.msl` 32..92), and its exact sources give two `E0450` at base c9c30fe75 as well (the v5c1 verification, T602 later item). The test places the second file's `let` value inside the first file's (as the verifier's repro does: `other.msl` 38..50 inside `lib.msl` 34..100), so the base gives one `E0450` and the fix two.
**Where**: `crates/piperine-language/tests/types_analog/positions.rs`
**Depends on**: T602
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::value_input_positions::a_fault_in_another_file_is_not_hidden_by_the_outer_first_skip` writes the second file's value at offsets inside the first file's, asserts that they nest, and passes with two `E0450` (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `test(types): the t602 test nests the two files' spans`

---

#### T646: T225's Where names the files that hold it

**What**: The **Where** of T225 names `crates/piperine-language/src/types/stage/linearized.rs`, which was never created: the rows of T221 (`stage/rows/continuous_rows.rs`) already carry the `linearized` rows T225 judges (the v5c1 verification, T225 later item). The field names the files that hold the work, so a reader of the task finds it.
**Where**: `.specs/features/spec-closure/tasks.md`
**Depends on**: T225
**Requirement**: STAGE-06
**Touches**: front end
**Owner**: records: tasks.md lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] T225's **Where** names `crates/piperine-language/src/types/stage/rows/continuous_rows.rs` and no file that does not exist, and `python3 ~/.claude/skills/tlc-spec-driven/scripts/validate_tasks.py` reports 0 errors and 0 warnings

**Tests**: review: no code layer (Test Coverage Matrix row "Amendment drafts, reviews, records under `.specs/`"); the Verifier judges the field against the tree
**Gate**: the task validator
**Commit**: `docs(specs): t225 names the files that hold it`

---

#### T648: A module `where` over a value input is judged

**What**: A `where` of a module (row 9) that reads one of the module's value inputs is not judged at the caller's argument: a probe given there is accepted, silently (a pre-existing find of the v5e verification, present at base c9c30fe75 and every head since). The input-positions rule of T602 takes the read as a position of row 9, `E0304`, at the argument, as it does for every other limited row.
**Where**: `crates/piperine-language/src/types/stage/`, `crates/piperine-language/tests/types_analog/positions.rs`
**Depends on**: T602
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_module_where_over_a_value_input_is_e0304_at_the_argument` passes: a probe given to an input that the `where` of the module reads is `E0304` at the argument, with the exact code and span, and a param stands there (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a module where over a value input is judged`

---

#### T649: A signal's initial value does not over-refuse E0321

**What**: The initial value of a signal (row 10) read through a value input gives `E0321` where the argument is a param or a constant, which the row admits (a pre-existing find of the v5e verification: the row is `E0210`, and a value that the row admits is refused). The over-refusal is found and fixed in the checker, so the argument that the row admits is clean and the one it does not is `E0210` at the argument.
**Where**: `crates/piperine-language/src/types/stage/`, `crates/piperine-language/tests/types_analog/positions.rs`
**Depends on**: T602
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_signal_initial_value_through_a_value_input_is_judged_by_its_row` passes: a param given to a value input that a signal's initial value reads is clean, a probe is `E0210` at the argument (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a signal initial value no longer over-refuses`

---

#### T650: A `None` max passed on through a param, a `let`, an `if` or a `fn` is judged

**What**: A `max` of `None` that reaches `delay` through a param `Option`, a `const`, a `let`, an `if` or a `fn` gives `P0001` ("an expression the type checker gave no value type") at every build (a pre-existing find of the v5e verification, F1 round): the type checker gives such a form no value type. The form is typed like any `Option<f64>` expression, so the `td` that the `max` leaves unbounded is `E0452` at the argument by the conditional row-15 rule of the input-positions file.
**Where**: `crates/piperine-language/src/types/stage/`, `crates/piperine-language/tests/types_analog/positions.rs`
**Depends on**: T602
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_none_max_passed_on_through_a_param_a_const_a_let_an_if_or_a_fn_is_judged` passes: each of the five forms gives no `P0001`; the `td` that reaches a probe with such a `max` of `None` is `E0452` at the argument, and a `Some` one is clean; none is ever left as a conditional position that no caller can settle (`lang-types-analog`)
- [x] `positions::a_block_max_that_is_some_is_typed` passes (the merge-5 verification, later item 3): `delay(x, t, { m })` with `m` a `Some` and `delay(x, t, { Some(1u) })` give no elaboration `P0001` ("an expression the type checker gave no value type"); the `max` is typed as `Option<f64>`, the design elaborates and the `td` is free (`lang-types-analog`)
- [x] `positions::input_positions::a_max_a_placement_binds_is_the_value_of_that_instance` passes (the v6a-check verification, finding 3, a and b): a hoisted placement `(Lag { pm: None })(..)` and `{ pm: Some(2u) }` lower the value they bind (`delay0(.., 1e-9)` and `.., 2e-6`), not the default; a `td` that reads a probe beside `pm: None` is `E0452` at the argument, in a hoisted placement and in one placed in a module body; the same fix (a parenthesized template read through in `hoist.rs`) closes L1, a hoisted placement that ignored its param block, pinned with a `lag` of `5n` (`lang-types-analog`)
- [x] `positions::input_positions::a_max_that_every_placement_gives_is_not_the_default` passes (finding 3, c): a default of `None` that every placement binds to `Some(..)` leaves a probe `td` free, and one placement that leaves it out or binds `None` makes it `E0452` (`lang-types-analog`)
- [x] `positions::input_positions::a_max_through_a_function_a_method_an_if_or_a_match_is_read_by_its_value` passes (finding 3, d and e): `id(Some(1u))`, `Some(1u).or(None)`, `None::<f64>.or(Some(1u))`, a `match` and an `if let` over a `Some` leave a probe `td` free; `id(None)` and a non-constant `if` or `match` over a param are `E0452`; `if k { Some(1u) } else { None }` and `match n { .. }` over params elaborate to the value the param holds, with no `P0001` (`lang-types-analog`)
- [x] `positions::input_positions::a_max_the_check_cannot_settle_is_decided_per_instance` passes (the v6a-check round 2, R2-1 and R2-2): the check refuses a `td` later than `analysis` only where the `max` is `None` in every reading; `if k { Some(1u) } else { None }`, a `match`, `pick(true)` and a param `pm` that every instance holds as `Some` are clean and lower their value; a host binding `Top.pm = None`, `Top.k = false` or `Top.n = 2`, and one instance of a `Cell` with `k: false` among `k: true`, are `E0452` at the `td` from elaboration, never `P0004` (`lang-types-analog`)
- [x] `positions::input_positions::a_max_a_caller_gives_a_value_input_is_decided_by_the_callers_params` passes (the v6a-check round 3, R3-1): `Lag(v(a), v(a) * 1n, if k { Some(1u) } else { None })` with `k = true` is clean and lowers its `max`, with `k = false` (written, or bound by the host) is `E0452`, never `P0001`; the same through a value input of a module between and a `let` of the caller (`lang-types-analog`)
- [x] `positions::input_positions::a_max_whose_presence_the_run_decides_is_e0452_at_the_td` passes (the v6a-check round 3, R3-2): a `max` an `if` over `temperature()` decides, written at the `delay` or given through a value input, is `E0452` at the `td`, its message saying that whether the `max` is given is not settled before the run; a `max` whose value alone reads `temperature()` is clean and lowered (`lang-types-analog`)
- [x] `positions::input_positions::a_max_held_in_a_let_of_the_analog_block_is_decided_by_its_value` passes (the v6a-check round 4, R4-1): `let lm = if k { Some(1u) } else { None };` in an `analog` block, given as the `max`, with `k = true` is clean and lowered, with `k = false` (written, or bound by the host) is `E0452` (`lang-types-analog`)
- [x] `structural_params::a_max_that_compares_an_option_whole_is_decided_by_the_param_it_compares` passes (the v6a-check round 5, R5-1): `if pm == None { None } else { Some(1u) }` marks `pm` structural and is `E0452` with `pm = None`, clean with `pm = Some(1u)`; `pm == Some(1u)`, `pm > None` and `pm != None` mark `pm` structural and are clean with `pm = Some(1u)` (`lang-types-modules`)
- [x] `positions::input_positions::a_param_that_decides_a_max_on_some_path_is_structural` passes (the v6a-check round 6, R6-1): with `if k { Some(1u) } else if j { Some(2u) } else { None }` and `if k || j { Some(2u) } else { None }`, `k` and `j` are structural and `w` is not; the host binding `Top.k = false` lowers the `max` `2e-6` with `j = true` and is `E0452` with `j = false`; `either(k, w)` over `b || w > 0.0` marks `w` structural; one module down, `j2` of `Lag` is structural, `Top.k = false` lowers `2e-6`, and `(Lag { j2: false })` is `E0452` (`lang-types-analog`)
- [x] `positions::input_positions::a_max_held_in_a_destructuring_let_is_read_and_a_local_the_probe_does_not_follow_is_refused_by_name` passes (the v6a-check round 6, R6-2): `let (a1, b1) = (k, 1);` and `if a1 { Some(1u) } else { None }` as the `max` is clean and given with `k = true`, left out over the constant `td` with `k = false`; a local whose values differ by the flow is only `P0001`, the L111 one among them, never `E0452` (`lang-types-analog`)
- [x] `positions::input_positions::a_match_that_decides_a_max_reads_every_arm_test_and_guard` passes (the v6a-check round 7, R7-1): `match (k, j) { (true, _) => .., (_, true) => .., _ => None }`, `match pm { Some(x) if x > w => .., _ => None }` and `match n { 1 => .., 2 if j => .., _ => None }` mark `j`, `w` and `j` structural; `Top.k = false` folds `2e-6`, `pm = Some(3.0)` folds `1e-6` and `Some(1u)` is `E0452`, `Top.n = 2` folds `2e-6`; the `max` of `a_param_that_decides_a_max_on_some_path_is_structural` is asserted as the folded value, one module down included (`lang-types-analog`)
- [x] `structural_params::a_value_input_read_below_the_top_of_a_max_stands_for_the_callers_argument` passes (the v6a-check round 5, R5-2): `delay(x, t, m.or(None))` and `delay(x, t, if m.is_some() { m } else { None })` in `Lag`, given `Some(1u)`, are clean; given `if k { Some(w) } else { None }` they mark `k` structural and not `w`, and `k = false` is `E0452` (`lang-types-modules`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`, `crates/piperine-language/tests/types_modules/structural_params.rs`
**Gate**: Build; Run lang-types-analog; Run lang-types-modules
**Commit**: `fix(types): a none max passed on is typed and judged`

---

#### T651: A function value assigned to a local is held

**What**: `const K: f64 = { let g = early; g = later; g() };` is clean (the 5a verification round 6, as1, pre-existing): `BindingValues` binds a local only to its initial value, so the function value an assignment gives it is dropped and its call reads nothing later; the same form in a param default reaches only the backstop `E0321` with no chain (as4). Part I §1.2.11 names "a local and a value assigned to it" as a place where function values meet: the value of a local is the join of its initial value and of every value assigned to it, so the call is `E0188` in a `const`, `E0321` in a param default and `E0601` for an emitting one in a module body, each with the chain through `g` to `later`. A silent acceptance.
**Where**: `crates/piperine-language/src/types/stage/bindings.rs`
**Depends on**: T230
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_function_value_assigned_to_a_local_is_held` passes: `{ let g = early; g = later; g() }` is `E0188` in a `const` and `E0321` in a param default, each naming `g` and `later`, an assigned emitting function called in a module body is `E0601`, and a local assigned only `early` stays clean (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a function value assigned to a local is held`

---

#### T652: The `break` value of a `loop` holds its function value

**What**: `const K: f64 = { let g = loop { break later; }; g() };` is clean (the 5a verification round 6, lp1, pre-existing): `FunctionFlow` (`types/stage/held.rs`) has no `loop` or `break` case, so the function value a `break` gives its `loop` is dropped. A `loop` yields the join of the values of its `break`s, as a block yields its tail, so the call is `E0188` in a `const`, with the chain to `later`. A silent acceptance.
**Where**: `crates/piperine-language/src/types/stage/held.rs`
**Depends on**: T230
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_loop_break_value_holds_its_function_value` passes: `loop { break later; }` called is `E0188` in a `const` naming `later`, `E0601` for an emitting one in a module body, and a `loop` that breaks with `early` stays clean (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a loop's break value holds its function value`

---

#### T653: A recursive chain names its leaf

**What**: The message of a fault reached through a recursive function stops at the function and never names the leaf (the 5a verification round 6, rc1 to rc5, pre-existing; P4.3): rc1, rc3 and rc5 say "reads a later value through `rec`" without `later` or `now`, and rc4 says "reached through `rec`" without `note`. The code is right; the expressions decided under a recursive cut are not kept, so the chain cannot be walked. Once the cut declaration is decided its body is staged again, or the chain is walked over the decided value, so the chain names each declaration read through and the leaf.
**Where**: `crates/piperine-language/src/types/stage/inference.rs`
**Depends on**: T230
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_recursive_chain_names_its_leaf` passes: the stage chain of a recursive function that reads `later` or `now` names `rec` and the leaf, and the emit chain of one that reaches `note` names `rec` and `note`, with the same codes and spans as today (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a recursive chain names its leaf`

---

#### T654: A `const` that holds a function value is called

**What**: `const GG: fn() -> fn() -> f64 = || later; GG()()` is `P0001` ("call of this declaration is not supported yet") beside the right `E0188` (the 5a verification round 6, cn1, pre-existing): a call of a `const` that holds a function value is refused by elaboration. The call is elaborated like a call of a `let` that holds one (Part I §1.2.11), so the program gives `E0188` alone and the same form over `early` runs.
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T230
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_const_that_holds_a_function_value_is_called` passes: `GG()()` over `later` is one `E0188` and no `P0001`; over `early` it elaborates to the value `early` gives (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(lang): a const that holds a function value is called`

---

#### T655: A continuous `let` read in a param default is said once

**What**: One fault is said twice, `E0354` and `E0321` (the T229 verification, pre-existing, the same at base): with `let g = v(a) * 2.0`, `q: f64 = g + 1.0` gives `E0354` at `g` and `E0321` at `g + 1.0`; `q: f64 = g + g` gives two `E0354` and one `E0321`; an array default gives `E0321` and `E0354`. This breaks "one fault is said once" (T604, POS-04): the const read of §8.3.10 (`purity.rs`) and the row 7 judge (`judge.rs`) report the same excess. One of the two reports it, once per position, with the chain through `g`.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T230
**Requirement**: POS-04
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::one_fault_once::a_continuous_let_in_a_param_default_is_said_once` passes: `g + 1.0`, `g + g` and the array default each give exactly one diagnostic, with its code and span pinned exactly (`lang-types-analog`)
- [x] `positions::one_fault_once::e0354_names_only_a_probe_that_is_there` passes (the merge-5 verification, later item 1): `module Top() { let o = Some(later); q: f64 = if let Some(g) = o { g() } else { 0.0 }; }` is one `E0321` and no `E0354`, whose message claims "the continuous result `o`" where no probe is written (`judge_const_reads` keys on a stage that the held function value gives); rows 1, 7 and 9 win over §8.3.10 (ruling in `compat/phase-6.md`): a `let` that does probe, read in a default, is that one `E0321`, and `E0354` is only the `Event` result outside an event position (`lang-types-analog`)
- [x] `positions::one_fault_once::a_value_input_default_is_said_once` passes (the merge-5 verification, later item 4): `m: Option<f64> = Some(1u)` on a value input whose `max` the callee reads is one `E0311`, with no derived `E0452` after it (`lang-types-analog`)
- [x] `results::a_continuous_result_read_in_a_param_default_is_the_one_e0321` passes (the v6a-check verification, finding 4; ruling in `compat/phase-6.md`, §8.3.10 amended): a continuous result read in a param default is the one `E0321` of row 7, naming the result in its chain, and `E0354` is only the `Event` result outside an event position; the unreachable const-read path of the judge is removed (`lang-types-modules`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a continuous let in a param default is said once`

---

#### T656: A variant constructor holds the function value it is given

**What**: `const K: f64 = { let o = Some(later); 1.0 };` is `E0188` (the merge-5 verification, later item 2, pre-existing on every lane head): the inference treats `Some(..)` as a call that is given the function value `later`, so by the Given rule the call reads what `later` reads, though `o` is never called. A variant constructor is no call of a function with a body: it builds a value that holds its argument at the variant's field, like a struct literal or a tuple, so `Some(later)` holds `later` and reads nothing; only a call of what it holds (`if let Some(g) = o { g() }`) reads the solve. An over-refusal.
**Where**: `crates/piperine-language/src/types/stage/held.rs`
**Depends on**: T230
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 6a
**Executor**: Sonnet

**Done when**:

- [x] `positions::a_variant_constructor_holds_the_function_value_it_is_given` passes: `const K: f64 = { let o = Some(later); 1.0 };` is clean, `const K: f64 = { let o = Some(later); if let Some(g) = o { g() } else { 0.0 } };` is one `E0188` naming `o` and `later`, and the same with `early` is clean (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a variant constructor holds the function value it is given`

---

### Phase 6b: Elaboration values and their IR form

#### T247: Leaf sets, selector, environment

**What**: `Leaf`, `LeafSet` (least fixed point for a loop head and a recursive parameter), `ElaborationValue { leaves, selector, environment }` for every value with no `Repr` that is no `fn` pointer.
**Where**: `crates/piperine-language/src/evaluation/leaves.rs`
**Depends on**: T242
**Requirement**: ELAB-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C104 (ELAB-01 AC 1): `elaboration_values::elab01_ac1_treat_value_whose_type_has_no_repr` passes (`lang-elab-values`)

**Tests**: unit: `crates/piperine-language/tests/elab_values/elaboration_values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): elaboration values as leaf sets`

---

#### T248: An elaboration value is an IR enum over its leaves

**What**: Lower an elaboration value to an enum whose tag is the selector and whose variant payload is the leaf's environment; a read or call is a `match`, the arguments evaluated once before it. Done for closure groups of one `fn` body chosen at run time (4f071590c's base, 6efbaea8d); the remainder moved: text and reference leaves and the rest of C108 to T690, closure groups through call arguments, tuples, returns, reaction and `analog` bodies and groups that mix function items to T691.
**Where**: `crates/piperine-ir/src/model/leaf_enums.rs`
**Depends on**: T247
**Requirement**: ELAB-02
**Touches**: IR, TRANSPILER (prints the dispatch)
**Executor**: Opus

**Done when**:

- [ ] C108 (ELAB-02 AC 1): `elaboration_values::elab02_ac1_elaboration_value_chosen_run_time_called_read` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/elaboration_values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(ir): elaboration values as enums over leaves`

---

#### T249: R-4: an environment that holds its own type

**What**: Per T240, keep today's mechanism or give the IR enum a boxed payload; `q1c.msl` gives 31 for `g(10)` at `n = 7`.
**Where**: `crates/piperine-ir/src/model/types.rs`
**Depends on**: T248, T240
**Requirement**: ELAB-01
**Touches**: IR, TRANSPILER
**Executor**: Opus

**Done when**:

- [ ] `control::q1c_gives_31_for_g_of_10_at_n_7` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/control.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(ir): recursive environments of closures`

---

#### T250: `Option` is an ordinary IR enum

**What**: Represent `Option` in the IR as tag and payload like any enum: `Option<Option<T>>`, a field `Bit<Option<T>>` read as a value and a function with an `Option` parameter used as a value run.
**Where**: `crates/piperine-ir/src/model/options.rs`
**Depends on**: T248
**Requirement**: EVAL-01
**Touches**: IR, TRANSPILER
**Executor**: Opus

**Done when**:

- [ ] C148 (EVAL-01 AC 6): `options::eval01_ac6_represent_option_ir_ordinary_enum_tag_payload` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/options.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `refactor(ir): option as an ordinary enum`

---

#### T251: Specialisation

**What**: A function with an elaboration-value type in its signature is specialised once per tuple of type arguments, const arguments and leaf sets; selectors, environments and `Repr` values are run-time arguments of the memoised specialisation.
**Where**: `crates/piperine-language/src/evaluation/specialisations.rs`
**Depends on**: T247, T245
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C154 (EVAL-03 AC 3): `elaboration_values::eval03_ac3_function_has_elaboration_value_type_signature_specialise` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/elaboration_values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): memoised specialisation`

---

#### T252: Closures chosen and wrapped at run time

**What**: A closure reassigned under a run-time `if`, inside a `while`, chosen by a settable param, or wrapping itself in a run-time loop runs with the source semantics (`m4.msl`, `q1c.msl`); a capture takes the value at creation; a call chain past C.2's depth is `E0105`.
**Where**: `crates/piperine-language/src/evaluation/closures.rs`
**Depends on**: T249, T251
**Requirement**: ELAB-01, COMPAT-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C105 (ELAB-01 AC 2): `closures::elab01_ac2_closure_reassigned_under_run_time_reassigned_inside` passes (`lang-elab-values`)
- [ ] C106 (ELAB-01 AC 3): `closures::elab01_ac3_closure_captures_local_capture_value_local_had` passes (`lang-elab-values`)
- [ ] C107 (ELAB-01 AC 4): `closures::elab01_ac4_call_chain_through_environments_passes_call_depth` passes (`lang-elab-values`)
- [ ] C376 (COMPAT-02 AC 2): `closures::compat02_ac2_while_closure_iterator_text_chosen_assigned_built` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/closures.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): closures chosen at run time`

---

#### T582: `T::WIDTH` of an `Option` of a `Repr` enum through a bound

**What**: `fn w<T: Repr>(x: T) -> f64 { T::WIDTH as f64 }` called as `w(Some(E::A))`, with `#[derive(Repr, PartialEq)] enum E { A = 3, B = 7 }`, gives 4 in a param value (the tag bit of `Option` and the 3 bits of `E`) and `P0001` "an expression the type checker gave no value type" in an analog body and a reaction (`v4h-checker2`, finding P4; the same on the base `dc00d6233`; filed as T577 in 4h, moved to 6b by the relocation rule of merge point 4h). The instance of `w` for `T = Option<E>` reads `T::WIDTH` with no levels for `Option<E>`. The width of an `Option` of a `Repr` type is read by the one width rule (§2 rules 2 to 6, `Types::repr_levels`) in every position. It also owns the two catch-all forms GAPS L86 owned until that row closed: `P0001` "an expression the type checker gave no value type" and "a name whose type is not a value type".
**Where**: `crates/piperine-language/src/types/result_table.rs`
**Depends on**: T557, T250
**Requirement**: NAME-08
**Touches**: front end
**Owner**: front end: checker lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::the_width_of_an_option_of_a_repr_enum_is_read_through_a_bound` passes: `w(Some(E::A))` by value (4) in a param value, an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): the width of an option of a repr enum is read through a bound`

---

#### T640: A trait `impl` is reached by a path through an owner

**What**: With `fn k(self)` written by `impl G<f32>` and `impl G<f64>` and `impl Kt for G<u8> { fn k(self) .. }`, `G::k(G { v: 1u8 })` and `G::<u8>::k(G { v: 1u8 })` are `E0180`, though the dot `(G { v: 1u8 }).k()` runs the trait `impl` (8) (`v5c`, later item 3; pre-existing at 997a8a62b, loud). The path through an owner reaches rank 2 of §3.7.8 as the dot does: no inherent `impl` writes `k` for `G<u8>`, so the trait `impl` for `G<u8>` is the item, chosen by the owner's arguments or, with none written, by the receiver's type.
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T250
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_trait_impl_is_reached_by_a_path_through_an_owner` passes: `G::k(G { v: 1u8 })` and `G::<u8>::k(G { v: 1u8 })` give 8, as the dot does, beside the two inherent `impl`s (32, 64), by value in a param value, an analog body and a reaction, both orders of the `impl`s and of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(types): a trait impl is reached by a path through an owner`

---
#### T641: `Self::k(self)` in a concrete `impl` calls its own method

**What**: In `impl G<f32> { fn k(self) -> f64 { 32.0 } fn m(self) -> f64 { Self::k(self) } }` beside `impl G<f64>` writing the same two, `(G { v: 1.0f32 }).m() + (G { v: 1.0 }).m() * 100` is `E0180` (`v5c`, later item 4; pre-existing at 997a8a62b, loud): the path `Self::k` takes the method of the first `impl` written. `Self` in an `impl` is the type that `impl` is written for (§3.7.9), so `Self::k(self)` is the method of that `impl`'s type, by the lookup of §3.7.8 with the owner's arguments those of `Self`; the result is 6432.
**Where**: `crates/piperine-language/src/types/value/associated_items.rs`
**Depends on**: T250
**Requirement**: NAME-06
**Touches**: front end
**Owner**: front end: checker lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::self_with_self_in_a_concrete_impl_calls_its_own_method` passes: the row gives 6432 by value in a param value, an analog body and a reaction, both orders of the `impl`s and of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(types): self with self in a concrete impl calls its own method`

---

#### T661: A local assigned under a probe condition is judged at the `td` and the `max` of `delay`

**What**: `let lt = 1n; if v(a) > 0.0 { lt = 2n; }` in an `analog` block, then `delay(v(a), 1n, Some(lt))` or `delay(v(a), lt)`, checks clean and reaches elaboration, which builds an IR the IR check refuses: `P0004` "the `maximum` of a delay site reads an input" and "the `time` of a delay site reads an input" (the v6a-check verification round 5, finding (b); pre-existing). The stage of a local is the join of its initial value and of every value assigned to it under the conditions that reach the assignment (`BindingValues`), so `lt` is `continuous` here, and the judge of row 15 (Appendix B.2.1: `td` when the `max` is left out, the value of a given `max`, both `analysis`) says `E0452` at `lt`, never `P0004`.
**Where**: `crates/piperine-language/src/types/stage/`
**Depends on**: T230
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `positions::input_positions::a_local_assigned_under_a_probe_condition_is_e0452_at_the_delay` passes: `delay(v(a), 1n, Some(lt))` and `delay(v(a), lt)` with `lt` assigned under `if v(a) > 0.0` are each one `E0452` at `lt` from the check, row 15, and no `P0004`; the same with the assignment under `if k` over a param is clean (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a local assigned under a probe condition is judged at the delay`

---
#### T588: A project function named like a library function prints as its own

**What**: A project's free function named like a free function of a library or a dependency (`fn vt` beside `std::analog::vt`) is refused in an analog body and a reaction: "two functions that print as `vt`" (`v4h-back2`, merge point 4h item 4; T548 qualifies names shared within the project only). The set of shared names T548 reads holds the free functions of the libraries and dependencies the design reaches too, so each prints by its owner path, as two project functions of one name do.
**Where**: `crates/piperine-ir/src/names.rs`
**Depends on**: T548
**Requirement**: NAME-07
**Touches**: IR
**Owner**: piperine-ir lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::a_project_function_named_like_a_library_function_runs_its_own` passes: `fn vt() -> f64 { 3.0 }` beside a use of `std::analog::vt` gives both values, by value in a param value, an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(ir): a function named like a library one prints as its own`

---

#### T577: An option of a value with a written `PartialEq` compares in a body

**What**: `[Some(V { .. }), None].contains(Some(V { .. }))` with a written `impl PartialEq for V`, and `Some(3u100) == Some(..)`, are `P0001` "an expression the type checker gave no value type" in an analog body and a reaction, while a param value gives 1 (`v4h-elab` PRE-3, pre-existing; the param value was fixed by T562). The `Some` the comparison builds of the element's `Option` has a type in both lowerings, and each part compares through its own impl (H.8 rule 2). Filed in 4h by its elaboration lane, moved to 6b by the relocation rule of merge point 4h.
**Where**: `crates/piperine-language/src/elaboration/value/methods.rs`
**Depends on**: T562, T250
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: elaboration lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::an_option_of_a_written_equality_compares_in_every_position` passes: `[Some(V), None].contains(Some(V))` with `V`'s written `PartialEq` (1), `[Some(3u100)].contains(Some(3u100))` (1) and `Some(3u100) == Some(4u100)` (0), by value in a param value, an analog body and a reaction, both item orders (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): an option of a written equality compares in a body`

---

#### T611: A module-body tuple that holds an emitting function elaborates

**What**: `module Top() { let h = (note, 1.0); let y = h.1; }`, with `note` a function that reaches `emit`, passes the checker (the function value is held, never called or given to a call: Part VI's `E0601` row, the 5a fix round 2) and then fails elaboration with `P0004`, an ill-formed IR: a trace outside the analog block (the 5a verification round 2; loud, from the elaborator). A function value that is not called writes no record, so the elaborator lowers the tuple without a trace site for `note`, and `y` is `1.0`.
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T577
**Requirement**: ELAB-01
**Touches**: front end
**Owner**: front end: elaboration lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_module_body_tuple_holding_an_emitting_function_elaborates` passes: the module above elaborates with no diagnostic, `y` is `1.0` and the IR holds no trace site; `(h.0)(1.0)` in the same body stays `E0601` (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(elab): a held emitting function writes no trace site`

---

#### T658: A function value held by a variant in a module-body `let` elaborates

**What**: `let y = { let o = Some(early); 1.0 };` in a module body is `P0004` "elaboration produced an ill-formed IR" (the v6a-check verification, later item L3; pre-existing, found through T656): the checker accepts it now that a variant constructor holds the function value it is given, and the elaboration of the block lowers `Some(early)` as a value of a function type that has no IR form. A value that holds a function value and is never called builds nothing: its `let` is read where it is called, so the block lowers to `1.0`.
**Where**: `crates/piperine-language/src/elaboration/value/`
**Depends on**: T230
**Requirement**: ELAB-01
**Touches**: front end
**Owner**: front end: elaboration lane of 6b
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_function_value_held_by_a_variant_in_a_module_body_let_elaborates` passes: `let y = { let o = Some(early); 1.0 };` in a module body gives 1 by value, and `let y = { let o = Some(early); if let Some(g) = o { g() } else { 0.0 } };` gives what `early` gives, never `P0004` (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a function value held by a variant in a body let elaborates`

#### T690: Text and reference leaves chosen at run time are leaf enums

**What**: The rest of C108 that T248 left: an elaboration value chosen at run time whose leaves are texts or references (a carrier, a port, a signal) lowers as a leaf enum, and every read of it dispatches on the selector with the arguments evaluated once: a value that is probed, emitted as a text, used as the probe of `ddx`, or the target of a commit the module drives. Today these keep the lowering before T248.
**Where**: `crates/piperine-language/src/elaboration/value/leaf_values.rs`
**Depends on**: T248
**Requirement**: ELAB-02
**Touches**: front end, IR, TRANSPILER
**Owner**: piperine-ir lane of 6b
**Executor**: Opus

**Done when**:

- [ ] `elaboration_values::elab02_ac1_text_and_reference_leaves_chosen_run_time_dispatch` passes: a text chosen by `if` on a param and emitted, a reference chosen at run time probed, named as the probe of `ddx`, and the target of a commit, each the hand-computed value, its arguments evaluated once (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/elaboration_values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): text and reference leaves as leaf enums`

---

#### T691: Closure groups through arguments, tuples and returns

**What**: The closure groups T248 left on the `Rc<dyn Fn>` lowering lower as leaf enums: a group that flows through a call argument, a tuple or a return, a group in a reaction or an `analog` body, and a group that mixes closure literals with function items. A call argument is resolved by the memoised specialisation of T251 (one specialisation per leaf set).
**Where**: `crates/piperine-language/src/evaluation/leaf_groups.rs`
**Depends on**: T248, T251
**Requirement**: ELAB-02
**Touches**: front end, IR
**Owner**: front end: evaluator lane of 6b
**Executor**: Opus

**Done when**:

- [ ] `elaboration_values::closure_groups_through_arguments_tuples_and_returns_lower_as_enums` passes: a closure chosen at run time passed as an argument, held in a tuple, returned, called in a reaction and in an `analog` body, and a group of a closure and a function item, each the hand-computed value and each lowered as a leaf enum with no `Rc<dyn Fn>` (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/elaboration_values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): closure groups through arguments as leaf enums`

---

### Phase 6c: Const contexts through the evaluator

#### T253: Every const position calls the evaluator

**What**: A `const`, a param default, a `where`, a length, a const argument, a discriminant and a width evaluate any form legal in a reaction (`if`, a block, `checked_add`, `bool::then`, the 32 `f64` methods); flip the family table's const row.
**Where**: `crates/piperine-language/src/evaluation/const_positions.rs`
**Depends on**: T244, T246
**Requirement**: EVAL-04
**Touches**: front end
**Executor**: Opus

**Done when**:

- [x] C158 (EVAL-04 AC 1): `constants::eval04_ac1_form_appendix_h_method_legal_reaction_written` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/constants.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): const positions through the evaluator`

---

#### T254: `const fn` is a parse error

**What**: The keyword `const` before `fn` is `E0900`; the grammar, the printer, the reflection and the formatter drop it. Lands the text of `index.md` §0.10 row 30 (a const expression is the whole value language, `const fn` leaves; draft `amendment/index.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/msl/parser/functions.rs`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C159 (EVAL-04 AC 2): `errors::eval04_ac2_keyword_const_written_before_fn_report_parse` passes (`lang-msl`)
- [x] Appendix B.3.6 gains the `const fn` removal row, with its fixture in `msl::errors`

**Tests**: unit: `crates/piperine-language/tests/msl/errors.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): const fn leaves the language`

---

#### T255: `std` and the tests without `const fn`

**What**: Remove `const fn` from `std` and from the test sources; every function the evaluator finishes is callable in a const context.
**Where**: `crates/piperine-language/std/numbers.msl`
**Depends on**: T254
**Requirement**: EVAL-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::no_std_function_is_written_const` passes (`lang-std`)
- [x] `constants::an_ordinary_fn_is_called_in_a_const` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std; Run lang-elab-values
**Commit**: `refactor(std): no const fn`

---

#### T680: Range's iterator methods are declared in `std`

**What**: `std/sequences.msl` declares the Iterator methods of `Range<T>` as `self.into_iter().f(..)`, with no rule of its own, as §1.5.11 and H.6 say; the `range_iterator()` fallback in `types/value/call.rs`, which finds them today, is removed, so a method of a range is found by the same lookup as any other (found by the verification of 6a round 1: `std/sequences.msl` declares only `contains` and `is_empty`, and the fallback stands in for the rest).
**Where**: `crates/piperine-language/std/sequences.msl`
**Depends on**: T255
**Requirement**: NAME-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `library::every_iterator_method_of_a_range_is_declared_in_std` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std; Run lang-types-values
**Commit**: `refactor(std): the iterator methods of a range are declared`

---

#### T700: An integer literal stays open through two `let`s

**What**: `{ let a = 2; let b = a * 3; b + 1 }` where `usize` is expected is `E0180` "expected `u64`, found `i32`" in a `const` and in a param default, and `E0432` in a reaction where `u8` is expected, while `{ let a = 2; a + 1 }` checks clean: the variable of the literal is defaulted to `i32` at the second `let`, before the use that fixes it (found by T253, pre-existing at f289f7202). §1.4.4 and CALL-02 AC 3 keep an unsuffixed integer literal open through a `let` with no type until a later use fixes it, however many `let`s it passes through.
**Where**: `crates/piperine-language/src/types/value/literal_variables.rs`
**Depends on**: T253
**Requirement**: CALL-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `integers::an_integer_literal_stays_open_through_two_lets` and `constants::a_literal_open_through_two_lets_is_the_value_a_const_gives` pass (the second asserts `K` is 7): `const K: usize = { let a = 2; let b = a * 3; b + 1 };` checks clean and `K` is 7; the same block given to `q: Bit<u8>` in a reaction checks clean (`lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/integers.rs`
**Gate**: Build; Run lang-types-values; Run lang-elab-values
**Commit**: `fix(types): an integer literal stays open through two lets`

---

#### T716: A wide integer indexes at run time

**What**: `fn wide(a: [u8; 3], i: UInt<100>) -> u8 { a[i] }` reached at run time prints `ControlIndex::at(&a, i.get() as i128, ..)`, and `WideUnsignedInteger` has no `get`, so the generated Rust does not compile; T258 gave the evaluator the saturating read (EVAL-01 AC 3) and the transpiler refuses the form by name until this task (`Unsupported`, found by the v6c verification, finding 6). Give `ControlIndex` a saturating index over an integer of any width, in the printer and the runtime, so a wide index past the length is the same panic (`E0105`) as a narrow one (§1.5.25) and a shift or a slice bound follows.
**Where**: `crates/piperine-transpile/src/print/expression/aggregate.rs`, `crates/piperine-transpile/runtime/`
**Depends on**: T258
**Requirement**: EVAL-01
**Touches**: TRANSPILER (runtime)
**Owner**: TRANSPILER lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::a_wide_index_saturates_at_run_time` passes and closes L112: `a[i]` with `i: UInt<100>` is the element for `i = 1` and the `E0105` out-of-range panic for `i = 2^90` (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(transpile): a wide integer indexes at run time`

---

#### T256: A `const` item as a const generic argument

**What**: A path that resolves to a `const` item is a const generic argument.
**Where**: `crates/piperine-language/src/evaluation/const_arguments.rs`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C160 (EVAL-04 AC 3): `generics::eval04_ac3_path_resolves_const_item_const_generic_argument` passes (`lang-types-generics`)

**Tests**: unit: `crates/piperine-language/tests/types_generics/generics.rs`
**Gate**: Build; Run lang-types-generics
**Commit**: `feat(lang): const items as const arguments`

---

#### T257: Discriminants under `#[repr(uN)]`

**What**: Sparse or negative explicit discriminants are legal only under `#[repr(uN)]`, `N` up to 128; above 128 `E0904`.
**Where**: `crates/piperine-language/src/types/value/discriminants.rs`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C161 (EVAL-04 AC 4): `values::eval04_ac4_enum_has_explicit_discriminants_accept_sparse_negative` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/values.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): discriminants under repr`

---

#### T258: Integers wider than 64 bits

**What**: A wide integer as an array index or a shift amount saturates and follows §1; a `match` over an integer of any width that covers every value needs no `_`; `parse_hex` fills arrays of wide integers.
**Where**: `crates/piperine-language/src/evaluation/integers.rs`
**Depends on**: T253
**Requirement**: EVAL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C145 (EVAL-01 AC 3): `number_widths::eval01_ac3_integer_wider_than_64_bits_array_index` passes (`lang-elab-values`)
- [x] C146 (EVAL-01 AC 4): `number_widths::eval01_ac4_match_over_integer_any_width_covers_value` passes (`lang-elab-values`)
- [x] C147 (EVAL-01 AC 5): `number_widths::eval01_ac5_parse_hex_fills_array_integers_wider_than` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/number_widths.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): wide integers in every position`

---

#### T259: `a[i] += x` evaluates `i` once

**What**: The index of a compound assignment is evaluated once and printed once.
**Where**: `crates/piperine-language/src/evaluation/assignments.rs`
**Depends on**: T253
**Requirement**: EVAL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C144 (EVAL-01 AC 2): `values::eval01_ac2_i_x_evaluated_index_evaluated_once_printer` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): one evaluation of a compound index`

---

#### T260: A negative shift panics (old Q3)

**What**: A negative shift amount is `E0104` in a required evaluation and `E0105` in a run, naming the shift; a shift by `N − 1` is the ordinary shift.
**Where**: `crates/piperine-language/src/evaluation/shifts.rs`
**Depends on**: T253
**Requirement**: EVAL-07
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C175 (EVAL-07 AC 5): `number_widths::eval07_ac5_shift_amount_negative_panic_e0104_required_evaluation` passes (`lang-elab-values`)
- [x] C379 (edge case 3): `number_widths::edge3_shift_amount_equals_n_1_give_ordinary` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/number_widths.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): negative shifts panic in every position`

---

#### T261: Float-to-integer casts at the edges

**What**: `0.0 as UInt<1>` is 0, `1.9999 as UInt<1>` is 1, `-0.0 as i8` is 0, the same at elaboration and in a run.
**Where**: `crates/piperine-language/src/evaluation/casts.rs`
**Depends on**: T253
**Requirement**: NAME-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C377 (edge case 1): `number_widths::edge1_0_0_uint_1_1_9999_uint` passes (`parity-values`)
- [x] C378 (edge case 2): `number_widths::edge2_0_0_i8_computed_give_0` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/number_widths.rs`
**Gate**: Build; Run parity-values
**Commit**: `test(lang): casts at the edges`

---

#### T262: `f64` at elaboration through `Ieee754`

**What**: The evaluator computes `f64` through the `float_row`/`Ieee754` path of `piperine-numbers` (CD-72).
**Where**: `crates/piperine-language/src/evaluation/floats.rs`
**Depends on**: T253
**Requirement**: EVAL-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `constants::an_f64_constant_uses_the_runtime_rounding` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/constants.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): floats at elaboration as the runtime rounds them`

---

#### T263: Elaboration equals the run, bit for bit

**What**: Over the `ShiftGenerator` operands, every `f64` method of Appendix H at elaboration equals a compiled design on the same machine; the three exposures are named in Appendix C.
**Where**: `crates/piperine-parity/tests/source_values/elaboration_equality.rs`
**Depends on**: T262
**Requirement**: EVAL-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] C185 (EVAL-09 AC 1): `elaboration_equality::eval09_ac1_f64_method_appendix_h_evaluated_elaboration_over` passes (`parity-values`)
- [x] C186 (EVAL-09 AC 2): `text_decisions::eval09_ac2_name_three_exposures_remain_powi_cached_device` passes (`lang-spec`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/elaboration_equality.rs`
**Gate**: Build; Run parity-values; Run lang-spec
**Commit**: `test(parity): elaboration equals the run`

---

#### T264: The `Constant` family to 0

**What**: Each of the 99 `Constant` rows evaluates; a type error `E0180`, a failure `E0104`, past the bound `E0106`; the family's enum and rows are deleted.
**Where**: `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T256, T257, T258, T259, T260, T255
**Requirement**: REF-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C314 (REF-01 AC 1): `constants::ref01_ac1_row_constant_family_reached_evaluate_form_type` passes (`lang-elab-values`)
- [ ] `fixes::rest_stands_for_the_parts_a_pattern_leaves_out` passes: `..` in every pattern, a const as the run (`parity-values`)
- [ ] `fixes::min_and_max_order_the_signed_zeros_in_every_float` passes: a const as the run for `min` and `max` of signed zeros in the four float types (`parity-values`)
- [ ] `fixes::a_wide_integer_has_its_layout_in_a_const` passes: `encode` of a wide integer and `decode` with the top bit set, a const as the run (`parity-values`)
- [ ] `fixes::a_template_value_takes_a_const_expression_argument` passes: `R::<{N + 1}>` as a value (`parity-values`)
- [ ] `fixes::a_const_takes_the_forms_a_run_takes`, `fixes::a_const_computes_over_wide_ranges_and_written_sums` and `fixes::a_form_no_run_writes_is_refused_by_name` pass (`parity-values`)
- [ ] `constants::an_expect_of_a_none_says_its_message_at_elaboration` passes (`lang-elab-values`)
- [ ] `constants::a_str_literal_pattern_is_refused_by_name` passes (`lang-elab-values`)
- [ ] `constants::a_call_in_a_const_argument_over_a_generic_parameter_is_typed` passes: `R::<{two() * N + 1}>` inside a generic module elaborates with `n = 5` (`lang-elab-values`)
- [ ] `constants::a_method_in_a_generic_fn_reads_the_caller_under_the_callers_arguments` passes: `encode` of a generic `enum` and of an `Option<[bool; N]>` in a generic `fn` folds (`lang-elab-values`)
- [ ] `constants::an_encode_of_a_str_or_a_function_is_a_type_error` passes: `E0180`, never `P0004` (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/constants.rs` (one form per sub-family run, one refusal per code)
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): the constant refusals are gone`

---

#### T265: The constant evaluator and `IntegerFolder` go

**What**: Delete `elaboration/constants/evaluator*` (sixteen files) and `IntegerFolder` (`types/value/lengths.rs:72`); the tests of T109, T113 and T93 pass on the evaluator.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator.rs`
**Depends on**: T264, T263, T594, T595, T596, T597, T620, T751, T752, T753
**Requirement**: EVAL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::a_const_that_calls_sin_equals_the_run_bit_for_bit` passes (`parity-values`)
- [ ] `generics::a_length_over_const_generics_folds_at_an_instantiation` passes (`lang-types-generics`)
- [ ] `lengths::an_array_length_wraps_at_its_operand_type` passes: `[f64; 255u8 + 1u8]` has length 0 because the integer operators wrap (§1 rule 6, §1.5.18 to §1.5.21), and `let a: [f64; 255u8 + 1u8] = [0.0; 256];` is `E0180` (found by the v6c verification, finding 7: the folder computes in `u128` and ignores the wrap of the type, so the length was 256) (`lang-types-values`)

**Tests**: the tests of phases 2 and 3 on the new path; `crates/piperine-language/tests/types_values/`
**Gate**: Build; Run parity-values; Run lang-types-generics; Run lang-types-values
**Commit**: `refactor(lang): delete the constant evaluator`

---

#### T505: A cast to its own type in a `const` context

**What**: A cast of a `bool`, an enum or a composite to its own type in a constant expression or a `const` (`(true as bool) as u8`, `(E::B as E) as u8`, `const KB: bool = true as bool`, `const KF: f64 = ((2.0, 1.0) as (f64, f64)).0`) folds to the value (§1.4.5); today it is `P0001` "this cast in a constant expression". The legal-after row of the cast to its own type then drops "outside a constant context" (found by the phase 2 verification V23R11, 2026-12-13).
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator.rs`
**Depends on**: T253
**Requirement**: NAME-10, EVAL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `constants::a_cast_to_its_own_type_folds_in_a_const` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/`
**Gate**: Build; Run lang-elab-values; Run lang-spec
**Commit**: `feat(lang): a cast to its own type folds in a const`

---
#### T584: A const-generic impl through a bound and an operator in a param value

**What**: `fn w<const N: usize>(x: Int<N>) -> f64 { fk(H { a: 0.0 }, x) + (H { a: 0.0 }).tk(x) * 10.0 }`, over `impl<const M: usize> Tk<Int<M>> for H` beside `impl Tk<u8> for H` and `fn fk<N, T: Tk<N>>(x: T, n: N) -> f64 { x.tk(n) }`, and the operator form over `impl<const M: usize> Add<Int<M>, f64> for H`, give the rule's values in an analog body and a reaction (`w(7i8) + w(7) * 100000` is 352 778 877) but `P0001` "a param value that reads a param is not supported yet" in a param value (`v4h-checker3`, finding Q3; `E0181` and `E0187` on the base `b71d7f867`; filed as T579 in 4h, moved to 6c by the relocation rule of merge point 4h). The param value reads no param: the instance of the impl's method for `M = N` is evaluated as a body evaluates it. The lift form is the same defect (folded in by lane C of phase 5, T583, 2026-12-20): `fn w<const N: usize>(x: Int<N>) -> f64 { lf(x) }` over `impl<const M: usize> Lift<Int<M>> for L` (`100 * M + x`) beside `impl Lift<u8> for L` gives `w(7i8) + w(7) * 1000` = 3 207 807 in an analog body and a reaction since T583, and `P0001` in a param value (`tests/fixes/generic_int_lift.msl`, BenchP).
**Where**: the evaluator of T241 (`crates/piperine-language/src/evaluation/`), which replaces `elaboration/constants/evaluator.rs`
**Depends on**: T557, T253
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_const_generic_impl_runs_in_a_param_value_inside_a_generic_function` passes: the bound and the operator rows by value in a param value, as in an analog body and a reaction (`parity-values`)
- [x] `fixes::an_integer_of_a_generic_function_lifts_through_a_const_width_impl` reads its row in a param value too (`in_param` holds row 1): 3 207 807 in BenchP of `generic_int_lift.msl` and `generic_int_lift_after.msl` (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a const generic impl runs in a param value in a generic fn`

---

#### T594: Comparing two function values is a type error

**What**: `h1 == h2`, and any comparison of two function values or of two values that hold one, is `P0001` in a param value, an analog body and a reaction (`v4h-elab4` round 4, pre-existing, the same at 8723cc22f). A function type has no `PartialEq` (§1.2.10, H.10), so the comparison is the `E0180` of an operator whose operand types it does not accept, from the check, in every position.
**Where**: `crates/piperine-language/src/types/value/`, `crates/piperine-language/src/elaboration/constants/evaluator/comparison.rs`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: checker lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::comparing_two_function_values_is_e0180` passes: `h1 == h2`, `(h1, 1.0) == (h2, 1.0)` and `S { g: h1 } == S { g: h1 }` are each `E0180` in a param value, an analog body and a reaction, in both orders of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(types): comparing two function values is a type error`

---

#### T595: `map` and `fold` take any function value as their argument

**What**: `xs.map(f)`, `xs.fold(0.0, f)` and the other rows of H.5 to H.7 that take a closure are `P0001` "template parameter F … bounded by Fn" for any argument that is not a closure written in place or a `fn` name: a local that holds a function, a field read, an `if` that chooses one, a tuple part (`v4h-elab4` round 4, pre-existing). §22.10 calls such an argument as a function value. The check takes it as any other value of a function type, and the evaluator's `closure_argument` (`sequences.rs`), the last place that reads a function argument by its form, folds it as any value.
**Where**: `crates/piperine-language/src/types/value/`, `crates/piperine-language/src/elaboration/constants/evaluator/sequences.rs`
**Depends on**: T253
**Requirement**: EVAL-05
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_sequence_row_takes_any_function_value` passes: `[1.0, 2.0].map(q)` with `let q = h2`, `.map(s.f)`, `.map(if c { h1 } else { h2 })` and `.fold(0.0, (t.0))` give the values of the closures written in place, in a param value, an analog body and a reaction, both orders of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a sequence row takes any function value`

---

#### T596: A field of a type parameter bounded by `Fn` is called

**What**: `(w.g)(x)` where `w: W<F>`, `struct W<F> { g: F }` and `F: Fn(f64) -> f64`, is `E0180` "callee's type F is no function" (`v4h-elab4` round 4, pre-existing). A value of a type parameter bounded by `Fn` is called as the bound says (§3.8.1, §1.5.14), whether it is a parameter, a local or a field.
**Where**: `crates/piperine-language/src/types/value/function_values.rs`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: checker lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_field_bounded_by_fn_is_called` passes: `fn ap<F: Fn(f64) -> f64>(w: W<F>, x: f64) -> f64 { (w.g)(x) }` called as `ap(W { g: |a: f64| a * 3.0 }, 2.0)` is 6, by value in a param value, an analog body and a reaction, both orders of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(types): a field bounded by fn is called`

---

#### T597: A `const` of a function type is called

**What**: `const G: fn(f64) -> f64 = h2;` then `G(3.0)` is `P0001` "call of this declaration" (`v4h-elab4` round 4, pre-existing). A `const` that holds a function value is a value (round 5 of the elaboration lane of 4h reads its fields and passes it whole), so calling it calls the function it holds, as calling a local that holds one does.
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_constant_of_a_function_type_is_called` passes: `G(3.0) + K(2.0) * 10.0` with `const G: fn(f64) -> f64 = h2` and `const K: fn(f64) -> f64 = |a: f64| a * 5.0` is 106, in a param value, an analog body and a reaction, both orders of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a const of a function type is called`

---

#### T620: A const `include_str` path is read by the evaluator

**What**: T215 made `include_str` legal wherever an expression is, with the path at stage `const`: a `const` path (`include_str(PATH)`) passes the checker, and the evaluator reads only a literal path, so a non-literal const path is `P0001` by name at elaboration (found by the step that landed T215, pre-existing in the evaluator). The evaluator folds the path expression through the same evaluator as every const position (T253) and reads that file; the `text_is_const` / `require_constant_text` check of `text_readers.rs`, which is keyed by language item and not by `#[stage(const)]`, is replaced by the stage of the parameter in `std`. The call paragraph of Part VI §20 was reworded by T236 (a non-literal `str` path); this task makes the code agree with it.
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_const_path_is_read_by_include_str` passes: `include_str(PATH)` with `const PATH: str = "data.txt"` reads the file, in a param value, an analog body and a reaction (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a const include_str path is evaluated`

---

#### T578: A closure with a unit result is called in a param value

**What**: `fn f(x: f64) -> f64 { let t = 0.0; let c = |a: f64| { if a > 0.0 { return; } }; c(x); t + 5.0 }` gives 5 in an analog body and a reaction and is `P0001` "a function body with no value in a param value" (`v4h-elab` PRE-4, pre-existing). A call of a closure whose result is `()` runs its body for its panics and gives `()`, as a call of a function with no result does. Filed in 4h by its elaboration lane, moved to 6c by the relocation rule of merge point 4h.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/control.rs`
**Depends on**: T540, T253
**Requirement**: NAME-12
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `fixes::a_closure_with_a_unit_result_is_called_in_a_param_value` passes: the design above gives 5 in a param value, an analog body and a reaction, and a panic in the unit closure's body is `E0104` in the param value (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a closure with a unit result runs in a param value`

---

#### T607: A literal `include_str` outside a `const` elaborates

**What**: `include_str("data.txt")` outside a `const` item checks clean (T215) and elaborates to `P0001` ("a `str` that is not a text after inlining"; "this literal in a param default"), in a module-body `let` followed by `P0004`. The evaluator reads the literal path wherever the call stands, as T620 does for a const path (the 5b verification, F6).
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T253
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_literal_include_str_reads_the_file_anywhere` passes: a literal path reads the file in a param default, a module-body `let`, an analog body and a reaction (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a literal include_str reads its file anywhere`

---

#### T750: `str` values in the evaluator

**What**: A `str` produced by a function call (`parse_hex(word())`, `parse_hex(later(1.0))`, `include_str(path())`) checks clean (row 1 of T1) and elaborates to `P0001`, because the evaluator reads a text only from a literal, a `const`, a `let` or `include_str` and holds no `str` value (found by the T620 step, `sc-6c-rest`). A `str` is a value of the evaluator, carried by the known and the residual evaluation, and every reader of a text reads the text the evaluation reaches (§1.2.9, P3.2).
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/`, `crates/piperine-language/src/elaboration/digital/records.rs`
**Depends on**: T620
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [x] `bound_dispatch::a_str_returned_by_a_function_is_read` passes: a `str` a function returns, chosen by an `if` or held by a `const`, is read by `parse_hex`, `==` and `include_str` in a param value, an analog body and a reaction (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a str a function returns is evaluated`

---

#### T751: `parse_table` and `parse_hex` are read wherever their call stands

**What**: §22.6.4 rule 1 makes the text of `parse_table` and `parse_hex` of stage `const`, so a call stands wherever an expression does; in an `analog` or a `digital` body the call was refused (`ParseTableOrParseHexOutsideConst`). The call lowers to the array it reads, as in a `const`, and the refusal row is deleted. Part VI §20 and §22.6.4 rule 2 say "the type the call is read at" where they said "the `const`'s".
**Where**: `crates/piperine-language/src/elaboration/value/intrinsics.rs`
**Depends on**: T750
**Requirement**: EVAL-04
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_parsed_array_is_read_wherever_its_call_stands` passes: `parse_table` and `parse_hex` give their arrays in a param value, an analog body and a reaction (`api-session`)
- [ ] `fixes::a_parser_through_a_generic_fn_runs_in_a_body` passes: `parse_hex` and `parse_table` in a generic `fn` called from an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): parse_table and parse_hex run in any body`

---

#### T752: A closure reads the generic arguments of where it was written

**What**: The evaluator's closure kept only its captured locals, so its body read the generic parameters of the instance that called it: one made in `h::<3>` and called in `h::<4>` read `N = 4` in a const and `3` in the run (a silent wrong value), and one reading `N` passed to another `fn` was `P0001`. It carries the generic arguments and the params of where it was written.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/control.rs`
**Depends on**: T751
**Requirement**: EVAL-01
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::a_closure_reads_the_generics_of_where_it_was_written` passes: a closure called in another instance of the same `fn`, one passed to another `fn` and one a `fn` returns give in a param value the value of an analog body and a reaction (`parity-values`)
- [ ] `constants::a_return_of_a_function_value_stays_in_its_fn` passes: a panic after a call that returns a function value from a loop is reached (`lang-elab-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a closure reads its own generic arguments`

---

#### T753: A `sum` through a written `impl Add` and a cast to a const width run

**What**: A `sum` of a type whose `+` is a written `impl` is computed in a const and refused by name at run time (GAPS L114), and `x as UInt<{N + 1}>` is refused by name in a const and in a run (GAPS L115, L86). Both run.
**Where**: `crates/piperine-language/src/elaboration/value/iterators.rs`, `crates/piperine-language/src/types/value/`
**Depends on**: T752
**Requirement**: EVAL-01
**Touches**: front end
**Owner**: front end: evaluator lane of 6c
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::a_sum_through_a_written_add_and_a_cast_to_a_const_width_run` passes and closes L114 and L115: each gives in an analog body and a reaction the value a const gives (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): sum and const-width casts run`

---

### Phase 6d: Structure: unrolling, required and residual

#### T266: The unroller reads a structural param

**What**: A loop whose trip count reads a param elaborates, the param structural; a later trip count is `E0416` (places or contributes; `E0351` is retired, §11 rule 12 having one code) or `E0340` (generation); a loop that places, contributes and declares nothing lowers as a run-time loop; `UnrollHeld`'s five reasons become one.
**Where**: `crates/piperine-language/src/elaboration/analog/unroll.rs`
**Depends on**: T243, T246
**Requirement**: ELAB-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C117 (ELAB-04 AC 1): `structure::elab04_ac1_trip_count_loop_whose_body_places_contributes` passes (`lang-elab-structure`)
- [ ] C118 (ELAB-04 AC 2): `structure::elab04_ac2_trip_count_such_loop_reads_param_elaborate` passes (`lang-elab-structure`)
- [ ] C119 (ELAB-04 AC 3): `structure::elab04_ac3_loop_s_body_places_nothing_contributes_nothing` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/structure.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): unroll by structural params`

---

#### T267: Conditional positions

**What**: A `const` condition of an `if`/`match` whose arm makes structure is reduced; a later one reduces nothing and every arm exists; `[f64; D - 1]` under `if D > 0` with no structure in its arms is `E0104` at `D = 0`.
**Where**: `crates/piperine-language/src/evaluation/conditional.rs`
**Depends on**: T243
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C153 (EVAL-03 AC 2): `structure::eval03_ac2_condition_match_whose_arm_makes_structure_has` passes (`lang-elab-structure`)
- [ ] C156 (EVAL-03 AC 5): `evaluation::eval03_ac5_f64_d_1_declared_under_d_0` passes (`lang-elab-values`)

**Tests**: integration: `elab_structure/structure.rs`, `elab_values/evaluation.rs`
**Gate**: Build; Run lang-elab-structure; Run lang-elab-values
**Commit**: `feat(lang): conditional positions`

---

#### T268: Recursion as a residual function

**What**: A recursion that makes no structure, in `analog` included, lowers as a residual recursive function; one that passes or wraps a closure (`apply(f, k - 1, f(x))`, `grow(|x| f(x) + 1, k - 1)`) elaborates once and runs; a recursion that makes structure with a depth not `const` is `E0126`.
**Where**: `crates/piperine-language/src/elaboration/analog/unroll.rs` (the owner of the call graph: `callees`, the cycle memo and the choice between a residual call and an expansion; `makes_structure` reads the same graph)
**Depends on**: T251
**Requirement**: EVAL-03, EVAL-07
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C157 (EVAL-03 AC 6): `recursion::eval03_ac6_recursion_passes_one_closure_down_apply_f` passes (`lang-elab-values`)
- [ ] C173 (EVAL-07 AC 3): `recursion::eval07_ac3_recursion_makes_no_structure_analog_included_lower` passes (`lang-elab-values`)
- [ ] C174 (EVAL-07 AC 4): `structure::eval07_ac4_recursion_s_body_makes_structure_depth_not` passes (`lang-elab-structure`)

**Tests**: integration: `elab_values/recursion.rs`, `elab_structure/structure.rs`
**Gate**: Build; Run lang-elab-values; Run lang-elab-structure
**Commit**: `feat(lang): residual recursion`

---

#### T506: The replay after a `loop` carries its break value

**What**: The replay of a `loop` that a `ddx` or a site input reads after it carries the value the loop gives by `break`: `m = loop { n += 1; if n > 2 { break v(a) * v(a); } }` then `ddx(m, v(a))` is 1.4 at 0.7, `break 3.0` gives 0, and the same in an arm and in a `let`. The `P0001` "the break value of a `loop` read by a `ddx`" (GAPS L109) and its refused-after row are removed (found by the phase 2 verification V23R11, 2026-12-13).
**Where**: `crates/piperine-language/src/elaboration/value/replays.rs`
**Depends on**: T266
**Requirement**: EVAL-08
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `derivative::a_ddx_of_the_break_value_of_a_loop_reads_the_replay` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run lang-elab-analog; Run parity-behavior; Run lang-refusals
**Commit**: `feat(lang): the replay of a loop carries its break value`

---
#### T507: A condition or a guard that reads a loop-carried local under `ddx`

**What**: A condition of an `if` or a guard of a `match` that reads a local a loop that stays a loop assigns, under `ddx`, reads the replay of the loop, or §11 rule 12 lists the case by an approved amendment; no `E0416` cites a rule that does not list its case (an11/CondReadsLoopLocal, MatchGuard, an12/CMatchGuard; main gave 0) (found by the phase 2 verification V23R11, 2026-12-13).
**Where**: `crates/piperine-language/src/elaboration/value/assignments.rs`
**Depends on**: T266
**Requirement**: EVAL-08, ELAB-04
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `derivative::a_ddx_under_a_condition_that_reads_a_loop_carried_local_reads_the_replay` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/derivative.rs`
**Gate**: Build; Run lang-elab-analog; Run parity-behavior
**Commit**: `fix(lang): a condition that reads a loop-carried local under ddx`

---
### Phase 6e: Reactions and definitions

#### T269: Definitions through the evaluator

**What**: Definitions (`digital/drives.rs`) lower through the evaluator: `let`, patterns, `if let`, `match`, loops, `break`, `continue`, `return`, any call, an `Option` binding, subject to the stage of the position alone.
**Where**: `crates/piperine-language/src/elaboration/digital/drives.rs`
**Depends on**: T253, T250
**Requirement**: EVAL-05
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C162 (EVAL-05 AC 1): `definitions::eval05_ac1_let_pattern_let_guard_match_loop_break` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/definitions.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `refactor(lang): definitions through the evaluator`

---

#### T270: Guards and event arguments through the evaluator

**What**: Guards and event arguments (`digital/events.rs`) lower through the evaluator; the tests of T74 pass on it.
**Where**: `crates/piperine-language/src/elaboration/digital/events.rs`
**Depends on**: T269
**Requirement**: EVAL-05, SM-15
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `at_arguments::*` pass (`lang-elab-digital`)
- [ ] `digital::a_guard_with_a_match_runs` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/`
**Gate**: Build; Run lang-elab-digital
**Commit**: `refactor(lang): guards through the evaluator`

---

#### T271: Every pattern of B.3

**What**: Literal, string-literal, unit-struct, range, or, `@`, struct, tuple-struct, array with one `..`, binding; a second `..` is `E0184`; the 24 `Pattern` rows are deleted.
**Where**: `crates/piperine-language/src/evaluation/patterns.rs`
**Depends on**: T269
**Requirement**: EVAL-05, REF-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C163 (EVAL-05 AC 2): `patterns::eval05_ac2_pattern_b_3_literal_string_literal_unit` passes (`lang-types-patterns`)
- [ ] C315 (REF-02 AC 1): `patterns::ref02_ac1_row_pattern_family_reached_match_pattern_pattern` passes (`lang-types-patterns`)

**Tests**: unit: `crates/piperine-language/tests/types_patterns/patterns.rs`
**Gate**: Build; Run lang-types-patterns
**Commit**: `feat(lang): every pattern`

---

#### T272: `for` over arrays, ranges and iterators; misplaced jumps

**What**: `for` iterates an array, a range or an iterator with an irrefutable pattern; `break`, `continue`, `return` outside their target are `E0185`.
**Where**: `crates/piperine-language/src/evaluation/loops.rs`
**Depends on**: T269
**Requirement**: EVAL-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C164 (EVAL-05 AC 3): `control::eval05_ac3_iterates_array_range_iterator_irrefutable_pattern_accept` passes (`lang-elab-values`)
- [ ] C165 (EVAL-05 AC 4): `control::eval05_ac4_break_continue_return_written_outside_target_report` passes (`lang-types-patterns`)

**Tests**: integration: `elab_values/control.rs`, `types_patterns/control.rs`
**Gate**: Build; Run lang-elab-values; Run lang-types-patterns
**Commit**: `feat(lang): for over any iterable`

---

#### T273: Items in a block, `usize` suffixes, block widths

**What**: An item declared in a block, a literal suffixed `usize` or `isize`, a width that is a block are legal; `ItemInsideBlock` is deleted.
**Where**: `crates/piperine-language/src/evaluation/blocks.rs`
**Depends on**: T269
**Requirement**: EVAL-05, REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C166 (EVAL-05 AC 5): `values::eval05_ac5_item_declared_inside_block_literal_has_suffix` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): items in blocks`

---

#### T274: A `limit` result in a reaction

**What**: The result of a `limit` read in a reaction is `x`, the unlimited value. Lands the text of Part IV §14.7.5's clause that a `limit` result read in a reaction is `x` and no error (draft `amendment/part_iv_behavior.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/digital/limits.rs`
**Depends on**: T269
**Requirement**: EVAL-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C167 (EVAL-05 AC 6): `results::eval05_ac6_result_limit_read_reaction_give_x_unlimited` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/results.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): a limit read in a reaction`

---

#### T275: Dispatched commits

**What**: `mem[addr as usize] <- 7;` commits to the indexed element; an out-of-range index in a run, a literal one included, is `E0105`; `if D > 0 { ys[0] <- acc; }` is accepted at `D = 0`; a commit whose selector is not `const` counts as a commit of every leaf for `E0220` to `E0222`.
**Where**: `crates/piperine-language/src/elaboration/digital/commits.rs`
**Depends on**: T248, T269
**Requirement**: ELAB-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C109 (ELAB-02 AC 2): `commits::elab02_ac2_mem_addr_usize_7_written_addr_signal` passes (`lang-elab-digital`)
- [ ] C110 (ELAB-02 AC 3): `commits::elab02_ac3_index_dispatched_commit_read_out_range_run` passes (`lang-elab-digital`)
- [ ] C111 (ELAB-02 AC 4): `commits::elab02_ac4_guarded_commit_d_0_ys_0_acc` passes (`lang-elab-digital`)
- [ ] C112 (ELAB-02 AC 5): `commits::elab02_ac5_commit_s_selector_not_const_drive_checks` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/commits.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): commits to a chosen element`

---

#### T276: A param that chooses a probed node stays settable

**What**: `v(if q > 0.0 { a } else { b })` dispatches; `q` stays settable (`structural false`).
**Where**: `crates/piperine-language/src/elaboration/analog/probe_dispatch.rs`
**Depends on**: T248
**Requirement**: ELAB-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C113 (ELAB-02 AC 6): `metadata::elab02_ac6_param_only_chooses_node_probe_reads_v` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/metadata.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(lang): a probe of a chosen node`

---

#### T277: A use that makes structure needs one leaf

**What**: A template at a placement's head, a connection, a contribution or definition target, an `on` head or a stream name depending on a value later than `const` is `E0133` (`E0362` for the template, `E0188` for an index that does not fold); `Sink(if p > 0.0 { a } else { b })` makes `p` structural; `Sink(if sig { a } else { a })` is `E0133`.
**Where**: `crates/piperine-language/src/evaluation/structure_choice.rs`
**Depends on**: T248, T266
**Requirement**: ELAB-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C114 (ELAB-03 AC 1): `structure_choice::elab03_ac1_template_head_placement_connection_target_contribution_definition` passes (`lang-elab-structure`)
- [ ] C115 (ELAB-03 AC 2): `structure_choice::elab03_ac2_let_s_sink_p_0_0_else` passes (`lang-elab-structure`)
- [ ] C116 (ELAB-03 AC 3): `structure_choice::elab03_ac3_sink_signal_else_written_signal_signal_report` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/structure_choice.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): structure needs one leaf`

---

#### T278: The `EventFunction` family

**What**: A function returning `Event` with a guarded or binding `match` arm, `if let`, a loop, `break`, `continue`, a bare `return` or a pattern `let` elaborates; an `on` head with more than one leaf set at run time is `E0133`; the 11 rows are deleted (L75). A device site after a `break` or `continue` of an unrolled loop whose condition reads a `let` the loop assigns (`UnderExitThatSetsFlag`, refused since the join of the phase 6 stack) is lowered, and its row deleted.
**Where**: `crates/piperine-language/src/elaboration/functions/events.rs`
**Depends on**: T270, T277
**Requirement**: REF-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C316 (REF-03 AC 1): `event_functions::ref03_ac1_function_returning_event_has_guarded_binding_match` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/event_functions.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): event functions through the evaluator`

---

### Phase 6f: Elaboration values stand everywhere

#### T279: Elaboration values bound, passed, returned

**What**: A bundle, an array of carriers, a template, a `str`, a range, an iterator, a closure or an `Event` is bound by a `let`, assigned, passed, returned, stored, matched or chosen by an `if`; `Range<T>` and `Iterator<T>` are types a model writes; `iterators.rs:47` and the chain-in-place tests go. An array of nodes written in place at an array port (`[a, b]`) landed with T515 (phase 3b); this task keeps the other forms and T515's tests green.
**Note** (2026-12-15, from the verification of phase 4e round 3, `v4e-main3` finding (a), and the 4e merge point): with `trait Tr { fn g(self) -> bool; }`, `impl Tr for Event { fn g(self) -> bool { false } }`, `trait Low { fn g(self) -> bool; }` and `impl Low for bool { fn g(self) -> bool { true } }`, `d <- c.rise().g()` in a reaction now picks `Event`'s impl (C64: an `Event`'s own ranks before those of the `bool` it reads as), and elaboration gave `P0001` "an expression the type checker gave no value type" from the L86 row (`refusal/forms.rs:700`), which does not own it. This task owns lowering an `Event` passed as `self`: since the 4e merge the form is refused by its own row, `ValueForm::EventPassedAsSelf` ("an `Event` passed as `self` to a method of an `impl` for `Event`", owner `Task("T279")`, raised in `elaboration/value/methods.rs` `lower_method_call`; ledger outcome "implemented (T279)"), pinned by `digital::an_event_passed_as_self_to_a_method_is_refused_by_its_own_row` (`lang-elab-digital`). This task lowers it (Event's `g` runs, `d` takes `false`), deletes the row, and turns that test into the run of the form.
**Where**: `crates/piperine-language/src/evaluation/bindings.rs`
**Depends on**: T252, T515
**Requirement**: ELAB-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C123 (ELAB-06 AC 1): `elaboration_values::elab06_ac1_bundle_array_carriers_template_str_range_iterator` passes (`lang-elab-values`)
- [ ] C124 (ELAB-06 AC 2): `values::elab06_ac2_range_t_iterator_t_written_type_model` passes (`lang-types-values`)

**Tests**: integration: `elab_values/elaboration_values.rs`, `types_values/values.rs`
**Gate**: Build; Run lang-elab-values; Run lang-types-values
**Commit**: `feat(lang): elaboration values bound like any`

---

#### T280: `let c = cross(x);` and `cross`/`at` in `analog`

**What**: `let c = cross(x);` in a body and `on c { .. }` run the reaction at the crossing; a `cross` or `at` placed in `analog` is legal (`E0443` retired), in a reaction body or a `fn` `E0350`.
**Where**: `crates/piperine-language/src/elaboration/digital/event_values.rs`
**Depends on**: T279
**Requirement**: ELAB-06, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C125 (ELAB-06 AC 3): `event_values::elab06_ac3_let_c_cross_x_written_body_c` passes (`lang-elab-digital`)
- [ ] C126 (ELAB-06 AC 4): `event_values::elab06_ac4_cross_placed_analog_block_accept_e0443_retired` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/event_values.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): events as values`

---

#### T281: A closure value for `map`, `and_then`, `then`

**What**: The closure of `map`, `and_then` or `then` may be any closure value, not only a literal. Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of Part VII §22.11's closure of `map`, `and_then` and `then` (draft `amendment/part_vii_stdlib.md`), held back from phase 0. Lands also the text held back from phase 4a: Part I §3 rule 10 and Part VII §22.10 say that `and_then` takes any `Fn` value, as `map` and `then` do, and the doc comment of `std/sequences.msl` loses "except for `and_then`, which wants a closure literal" (draft `amendment/part_vii_stdlib.md`, Entry 13).
**Where**: `crates/piperine-language/src/evaluation/method_closures.rs`
**Depends on**: T279
**Requirement**: ELAB-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C127 (ELAB-06 AC 5): `elaboration_values::elab06_ac5_closure_map_value_no_closure_literal_accept` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/elaboration_values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): closure values as method arguments`

---

#### T282: Reading a reference

**What**: A reference to a discrete carrier or a param reads its value where the expected type is not its reference type (`let c = a;` is `u8`; `id(a)` infers `u8`); it stays a reference where the position names the reference type (D-9); an `Event` read as `bool` outside a guard or a reaction body is `E0441`; `..` is `RangeFull`. `functions/handles.rs` and `types/module/bundle_handles.rs` go.
**Where**: `crates/piperine-language/src/types/value/references.rs`
**Depends on**: T279
**Requirement**: ELAB-07
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C128 (ELAB-07 AC 1): `handles::elab07_ac1_reference_discrete_carrier_param_stands_where_expected` passes (`lang-types-carriers`)
- [ ] C129 (ELAB-07 AC 2): `handles::elab07_ac2_position_names_reference_type_let_parameter_result` passes (`lang-types-carriers`)
- [ ] C130 (ELAB-07 AC 3): `handles::elab07_ac3_event_read_bool_outside_guard_reaction_body` passes (`lang-types-carriers`)
- [ ] C131 (ELAB-07 AC 4): `values::elab07_ac4_written_expression_type_range_full_t_expected_type` passes (`lang-types-values`)

**Tests**: unit: `types_carriers/handles.rs`, `types_values/values.rs`
**Gate**: Build; Run lang-types-carriers; Run lang-types-values
**Commit**: `refactor(lang): one path for every reference`

---

#### T283: `E0112`: an elaboration value is not carried

**What**: An elaboration value as a carried type, committed, or as the payload of a carried value is `E0112` (`E0441` for an `Event`).
**Where**: `crates/piperine-language/src/types/carrier/carried_types.rs`
**Depends on**: T279
**Requirement**: ELAB-08
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C132 (ELAB-08 AC 1): `carriers::elab08_ac1_elaboration_value_carried_type_carrier_committed_payload` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/carriers.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): e0112 for a carried elaboration value`

---

#### T284: The text leaf of a record in the IR

**What**: `EmitField::Text` takes a leaf index: a text chosen at run time emits the text of the leaf its selector names.
**Where**: `crates/piperine-ir/src/model/records.rs`
**Depends on**: T248
**Requirement**: ELAB-08
**Touches**: IR
**Executor**: Sonnet

**Done when**:

- [ ] `digital::a_text_field_carries_its_leaf_index` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/digital.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): a text field by leaf index`

---

#### T285: The text leaf of a record in the ABI

**What**: The record layout of `piperine-abi` gains the text leaf of Part I (T40) and the tag and leaves of an enum without `Repr`. Lands the ABI text of Part I: `TEXT` among the leaves and the new §1.7, the text leaf and the layout of an enum without `Repr` as a record field (draft `amendment/abi.md`, Entry 1), held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) the text leaf of Part VII §22.9.1 rule 3 (draft `amendment/part_vi_io.md`).
**Where**: `crates/piperine-abi/src/records.rs`
**Depends on**: T284
**Requirement**: ELAB-08
**Touches**: ABI
**Executor**: Sonnet

**Done when**:

- [ ] `layout::a_record_text_field_is_a_leaf_index` passes (`abi-contract`)

**Tests**: unit: `crates/piperine-abi/tests/contract/layout.rs`
**Gate**: Build; Run abi-contract
**Commit**: `feat(abi): the text leaf of a record field`

---

#### T286: Print and decode the text leaf

**What**: The transpiler writes the leaf index; the host decodes the text; `if m > 3 { "pass" } else { "fail" }` and `fn verdict(m: u8) -> str` emit their text; a record field `enum R { T(str), N(u8) }` carries its tag and the variant's leaves.
**Where**: `crates/piperine-transpile/src/print/digital/records.rs`
**Depends on**: T285
**Requirement**: ELAB-08
**Touches**: TRANSPILER, host (decode)
**Executor**: Sonnet

**Done when**:

- [ ] C133 (ELAB-08 AC 2): `records::elab08_ac2_text_chosen_run_time_field_emit_m` passes (`api-records`)
- [ ] C134 (ELAB-08 AC 3): `records::elab08_ac3_record_field_enum_without_repr_enum_r` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/records.rs`
**Gate**: Build; Run api-records
**Commit**: `feat(transpile): texts chosen at run time in records`

---

#### T287: Params of elaboration-value types

**What**: A param of type `str`, a template or a closure, or a module type (`cell: Cell` in the param block of `Top`; amendment A4: a device lists no value type), elaborate the placement through them; a bound value later than `param` is `E0321`; the metadata lists such a param as not settable (D-15). Lands the text of Part III §8.1.19's sentences on a bound value of an elaboration-value type and on a `set` of it (`E0803`, D-15) from the reviewed amendment (draft `amendment/part_iii_structure.md`). It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): Part VIII Entry 5 (§23.1 rule 7 and the new rule on a param of an elaboration-value type) and the `E0803` row (draft `amendment/part_viii_host.md`).
**Where**: `crates/piperine-language/src/elaboration/structure/value_params.rs`
**Depends on**: T279
**Requirement**: ELAB-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C135 (ELAB-09 AC 1): `value_params::elab09_ac1_param_has_type_str_template_type_closure` passes (`lang-elab-structure`)
- [ ] C136 (ELAB-09 AC 2): `value_params::elab09_ac2_value_bound_such_param_has_content_stage` passes (`lang-elab-structure`)
- [ ] C137 (ELAB-09 AC 3): `metadata::elab09_ac3_fix_param_elaboration_value_type_elaboration_metadata` passes (`api-session`)

**Tests**: integration: `elab_structure/value_params.rs`, `api/tests/session/metadata.rs`
**Gate**: Build; Run lang-elab-structure; Run api-session
**Commit**: `feat(lang): params of elaboration-value types`

---

#### T288: Function pointers

**What**: A function item or a capture-free closure coerces to `fn(..) -> R` and a deferred `let` of that type is a local; a capturing closure there, or `==` on two `fn` pointers, is `E0180` and `Ir::check` refuses the comparison; a call before assignment is `E0183`.
**Where**: `crates/piperine-language/src/evaluation/function_pointers.rs`
**Depends on**: T279
**Requirement**: ELAB-10
**Touches**: IR (`Ir::check`)
**Executor**: Sonnet

**Done when**:

- [ ] C138 (ELAB-10 AC 1): `function_pointers::elab10_ac1_function_item_closure_captures_nothing_stands_where` passes (`lang-elab-values`)
- [ ] C139 (ELAB-10 AC 2): `function_pointers::elab10_ac2_closure_captures_stands_where_fn_r_expected` passes (`lang-elab-values`)
- [ ] C140 (ELAB-10 AC 3): `function_pointers::elab10_ac3_fn_pointer_called_before_assigned_report_e0183` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/function_pointers.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `feat(lang): function pointers as run-time values`

---

#### T289: An optional reference has no expression (exception 1)

**What**: `None` or `Some(n)` written for an `Option<H>` parameter with `H` a reference type is `E0180`; the parameter bound by a lifted reference or left out is accepted.
**Where**: `crates/piperine-language/src/types/value/optional_references.rs`
**Depends on**: T282
**Requirement**: ELAB-11
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C141 (ELAB-11 AC 1): `handles::elab11_ac1_none_some_n_written_parameter_type_option` passes (`lang-types-carriers`)
- [ ] C142 (ELAB-11 AC 2): `handles::elab11_ac2_such_parameter_bound_reference_lifted_lift_call` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/handles.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): optional references by lift and omission`

---

#### T476: A closure param called in `analog`

**What**: A module calls a param of closure type in its `analog` block with its ports or with probes of its ports: the call is a residual of the one evaluator, each contribution gets the partial of the closure's body against each probe it reads, `ddx(f(v(a)), v(a))` is the partial against the first argument, and a module placed in the closure's body is `E0350`. Lands the text of Part III §8.4's example of a device that takes an expression as a closure param over its control ports (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/analog/closure_params.rs`
**Depends on**: T287
**Requirement**: ELAB-12
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C416 (ELAB-12 AC 1): `closure_params::elab12_ac1_module_calls_param_closure_type_analog_ports` passes (`lang-elab-analog`)
- [ ] C417 (ELAB-12 AC 2): `closure_params::elab12_ac2_ddx_f_v_a_v_a_closure_param` passes (`lang-elab-analog`)
- [ ] C420 (ELAB-12 AC 5): `closure_params::elab12_ac5_module_placed_body_closure_e0350` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/closure_params.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): a closure param called in analog`

---

#### T477: A bound closure's environment follows a host `set`

**What**: When a closure bound to a param captured a param of the placer, a host `set` of that param recomputes the environment in the derivation plan; the captured param stays settable (`structural false`) and the leaf stays fixed; the closure-typed param itself stays not settable (ELAB-09 AC 3). Lands the text of Part III §8.1.19's sentence on the environment of a bound closure at a `set` (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-api/src/session/closure_environment.rs`
**Depends on**: T476
**Requirement**: ELAB-12
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C418 (ELAB-12 AC 3): `closure_environment::elab12_ac3_closure_captured_param_host_sets_recompute_environment` passes (`api-params`)

**Tests**: integration: `crates/piperine-api/tests/params/closure_environment.rs`
**Gate**: Build; Run api-params
**Commit**: `feat(api): a bound closure's environment at a set`

---

#### T478: A read through a parameter is not content

**What**: The content stage (P2.6, T227) takes a probe or a carrier read whose handle is a parameter of the closure at the stage of that parameter: `const` in the content stage, the stage of the argument at each call. So a closure that probes only its own parameters is a legal param value and its call in `analog` with nodes is `continuous`; one that probes a node it captured is `E0321`, one that reads `now()` or `temperature()` `E0323`; a closure over discrete carrier parameters called in a `digital` block is `discrete`. A closure parameter of a nature type is a handle, as a function's is. Lands the text of Part I §3 rule 7 (a closure parameter likewise) and of the sentence of P2.6 where Part I states the content stage (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/types/stage/content_stage.rs`
**Depends on**: T282, T476
**Requirement**: ELAB-13, ELAB-12
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C419 (ELAB-12 AC 4): `closure_params::elab12_ac4_bound_closure_probes_captured_node_reads_now` passes (`lang-types-analog`)
- [ ] C421 (ELAB-13 AC 1): `closure_params::elab13_ac1_closure_probes_own_parameters_bound_param_accept` passes (`lang-types-analog`)
- [ ] C422 (ELAB-13 AC 2): `closure_params::elab13_ac2_closure_probes_captured_node_e0321_now_e0323` passes (`lang-types-analog`)
- [ ] C424 (ELAB-13 AC 4): `closure_params::elab13_ac4_closure_discrete_carrier_parameter_digital_block` passes (`lang-elab-digital`)

**Tests**: unit: `crates/piperine-language/tests/types_analog/closure_params.rs`; integration: `crates/piperine-language/tests/elab_digital/closure_params.rs`
**Gate**: Build; Run lang-types-analog; Run lang-elab-digital
**Commit**: `feat(lang): a read through a parameter is not content`

---

#### T585: A staging directory names its process by its start time too

**What**: The staging directories and probes of a build are named by the process id (`.staging-<pid>-<n>`, `.probe-<pid>-<n>`, `cache.rs`), and a process that has ended is told by its id alone. When the id is reused, the dead process's staging is kept until the reusing process ends: a bounded leak (`v4h-back2`, merge point 4h item 1; pre-existing on the base). The name carries the process's start time as well (`/proc/<pid>/stat`, field 22), and a staging whose id is alive with another start time is the dead process's and is removed.
**Where**: `crates/piperine-transpile/src/cache.rs`
**Depends on**: T570
**Requirement**: 
**Touches**: TRANSPILER
**Owner**: piperine-transpile lane of 6f
**Executor**: Sonnet

**Done when**:

- [ ] `cache::a_staging_of_a_reused_process_id_is_removed` passes: a staging named by a live process id with another start time is removed when the cache opens, and the staging of the running process stays (`cargo test -p piperine-transpile --test compile`)

**Tests**: integration: `crates/piperine-transpile/tests/compile/cache.rs`
**Gate**: Build; `cargo test -p piperine-transpile --test compile`
**Commit**: `fix(transpile): a staging names its process by its start time`

---

#### T586: A live staging is never removed when its process cannot be seen

**What**: In another PID namespace, or with `/proc` mounted `hidepid`, a process that builds into the cache cannot be seen by another, which takes its live staging for a dead one and removes it, and the build fails loud (`v4h-back2`, merge point 4h item 2; pre-existing on the base). A staging is removed only when it is shown to be dead: each staging directory holds a lock its process keeps for the build, and a staging whose lock is held stays whatever `/proc` shows.
**Where**: `crates/piperine-transpile/src/cache.rs`
**Depends on**: T585
**Requirement**: 
**Touches**: TRANSPILER
**Owner**: piperine-transpile lane of 6f
**Executor**: Sonnet

**Done when**:

- [ ] `cache::a_staging_whose_lock_is_held_stays` passes: a staging whose lock another handle holds stays when the cache opens, though no process of its id is seen, and is removed once the lock is released (`cargo test -p piperine-transpile --test compile`)

**Tests**: integration: `crates/piperine-transpile/tests/compile/cache.rs`
**Gate**: Build; `cargo test -p piperine-transpile --test compile`
**Commit**: `fix(transpile): a live staging stays when its process is unseen`

---

#### T587: Discarding a lock never removes a fresh entry's lock

**What**: `Cache::discard_lock` checks that the entry is absent and then takes the lock to remove its file: between the two, another process can place the entry and take a new lock, and the check-then-lock removes the fresh entry's lock file (only an earlier eviction can follow; `v4h-back2`, merge point 4h item 3; pre-existing on the base). The lock is taken first and the entry is looked for while it is held, so a lock file is removed only while its entry is absent under the lock.
**Where**: `crates/piperine-transpile/src/cache.rs`
**Depends on**: T570
**Requirement**: 
**Touches**: TRANSPILER
**Owner**: piperine-transpile lane of 6f
**Executor**: Sonnet

**Done when**:

- [ ] `cache::removing_a_lock_never_takes_the_lock_of_a_placed_entry` passes: an entry placed between the look and the removal keeps its lock file, and an absent entry's lock file is removed (`cargo test -p piperine-transpile --test compile`)

**Tests**: integration: `crates/piperine-transpile/tests/compile/cache.rs`
**Gate**: Build; `cargo test -p piperine-transpile --test compile`
**Commit**: `fix(transpile): discarding a lock never takes a fresh entry's lock`

---

#### T591: A suffixed float literal receiver runs in a reaction

**What**: `4.0f32.sqrt()` in a reaction is rustc `E0689`, while a param value and an analog body give 2 (`v4h-checker4`, merge point 4h item 14; pre-existing). T576 writes the settled width as a suffix on an unsuffixed receiver; a suffixed literal receiver is printed so that rustc reads its type too.
**Where**: `crates/piperine-transpile/src/print/expression.rs`
**Depends on**: T576
**Requirement**: NAME-11
**Touches**: TRANSPILER
**Owner**: piperine-transpile lane of 6f
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::a_suffixed_float_literal_receiver_runs_in_a_reaction` passes: `4.0f32.sqrt()` (2) and `2.25f64.sqrt()` (1.5), by value in a param value, an analog body and a reaction (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(transpile): a suffixed float literal receiver runs in a reaction`

---

#### T599: A generic function is held as a function value

**What**: A generic `fn idf<T>(x: T) -> T` held as a value, `let g = idf;` or `let g: fn(f64) -> f64 = idf;`, is `P0001` "generic function is not supported yet" in a param value, an analog body and a reaction (`v4h-elab6` L1; pre-existing, at the merge of the elaboration lane of 4h as at 8d3d1c186). The use instantiates the function at the arguments its first call or the expected `fn` type gives (§1.2.10, §1.4.4, §3.8.7), and the instance is the value; with nothing giving `T` it is `E0181`.
**Where**: `crates/piperine-language/src/types/value/function_values.rs`
**Depends on**: T279
**Requirement**: ELAB-06
**Touches**: front end
**Owner**: front end: elaboration lane of 6f
**Executor**: Sonnet

**Done when**:

- [ ] `fixes::a_generic_function_is_held_as_a_function_value` passes: `let g: fn(f64) -> f64 = idf; g(2.0)` (2) and `let g = idf; g(2.0) + g(3.0)` (5), by value in a param value, an analog body and a reaction; `let g = idf;` never called is one `E0181` (`parity-values`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values
**Commit**: `fix(lang): a generic function is held as a function value`

---

#### T659: A recursion that emits in `analog` elaborates unrolled, and an unbounded one is `E0126`

**What**: `a(n) = if n == 0 { note(1.0) } else { b(n - 1) }` and `b(n) = a(n)`, called as `v(o) +> b(2.0)` with `note` emitting, overflow the stack in `inline_emitting` (the v6a-check verification, later item L4; pre-existing); the same recursion without `emit` elaborates. §3 rule 12 says a recursion whose depth constants decide **MUST** be unrolled where it is called, so this one elaborates, unrolled and emitting, with no stack overflow; a recursion with no base case, or whose depth no constant decides, is `E0126` (Part I, E0126 row), never an abort of the process.
**Where**: `crates/piperine-language/src/elaboration/analog/`
**Depends on**: T230
**Requirement**: EVAL-01
**Touches**: front end
**Owner**: front end: elaboration lane of 6g
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_recursion_that_emits_in_analog_is_unrolled_or_e0126` passes: the constant-depth pair above, called in an analog body in both orders of the items, elaborates and records `note` once, with no stack overflow, and the same pair with no base case is one `E0126` at the call (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a recursion that emits in analog is unrolled or refused`

---

#### T660: An `Option` local assigned in `analog` is lowered, and a `max` it holds is decided by its flow

**What**: `let lm = Some(1u); if k { lm = None; } v(o) +> delay(v(a), 1n, lm);` in an `analog` block is two `P0001` at `lm` ("an assignment to a local of type `Option` is not supported yet", "an assignment to a local that is not mutable here is not supported yet") and, beside them, the `P0001` of GAPS L111 "whether an `Option` is given, read through a local whose values differ by the flow" (the v6a-check verification round 5, finding (a); pre-existing; the untrue `E0452` said there before is gone since the v6a-check round 6, R6-2, which says `E0452` only of a tag that reads the run). The assignment is a plain form of §3 (a local assigned in the body), so it lowers; the presence probe reads the local through its assignments as the flow reaches the `delay` (here `k`, a structural param, decides it), so `k = true` leaves the `max` out and `k = false` gives it, and the L111 refusal of a local whose values differ by the flow goes (GAPS L111 closes with it).
**Where**: `crates/piperine-language/src/elaboration/analog/`, `crates/piperine-language/src/elaboration/constants/evaluator/presence.rs`
**Depends on**: T230
**Requirement**: EVAL-01
**Touches**: front end
**Owner**: front end: elaboration lane of 6g
**Executor**: Sonnet

**Done when**:

- [ ] `analog::an_option_local_assigned_in_analog_is_lowered_and_decides_the_max_by_flow` passes: the source above with `k = false` elaborates with the `max` given (`delay0(.., 1e-6)`), with `k = true` (written, or bound by the host) the `max` is left out and the `td` `1n` lowers, `k` is structural, and no source gives `P0001` (the L111 row of `forms.rs` is gone) or an `E0452` (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/analog.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `fix(lang): an option local assigned in analog is lowered`

---

#### T657: A function value assigned to a field or an element is held

**What**: `{ let s = (early, 1.0); s.0 = later; (s.0)() }` is clean in a `const`, though the call of `s.0` reads what `later` reads (the v6a-check verification, later item L2; pre-existing at the head of T651). T651 tracks a function value assigned to a local; an assignment to a field or to an element of a local (`s.0 = later`, `a[0] = later`, `s.f = later`) joins its value into the held part (`Field(i)`, `Element`) the same way, so a call of that part reads it.
**Where**: `crates/piperine-language/src/types/stage/bindings.rs`
**Depends on**: T230
**Requirement**: STAGE-02
**Touches**: front end
**Owner**: front end: checker lane of 6f
**Executor**: Sonnet

**Done when**:

- [ ] `positions::function_value_positions::a_function_value_assigned_to_a_field_or_an_element_is_held` passes: `const K: f64 = { let s = (early, 1.0); s.0 = later; (s.0)() };` and the same through `a[0] = later` over an array of function values and `s.f = later` over a struct are each one `E0188` naming `s` and `later`, and the same with `early` assigned is clean (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a function value assigned to a field or an element is held`

---

### Phase 6g: `analog` and the body

#### T290: Selectors through the evaluator

**What**: Selectors of contributions (`analog/selectors.rs`) lower through the evaluator.
**Where**: `crates/piperine-language/src/elaboration/analog/selectors.rs`
**Depends on**: T269
**Requirement**: EVAL-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `analog::a_selector_with_a_match_runs` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/analog.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `refactor(lang): selectors through the evaluator`

---

#### T291: Core-module inputs through the evaluator

**What**: The inputs of `noise`, `convolve`, `ddt`, `delay`, `last_accepted`, `bound_step`, `ac_stim`, of a guarded `limit` and of `at` lower in the block's scope, where the call stands (widened 2026-12-23 by the growth diagnosis; T776 does the core modules); the rework of T58, T60, T72 is deleted and their tests pass.
**Where**: `crates/piperine-language/src/elaboration/analog/noise.rs`
**Depends on**: T290, T776
**Requirement**: SM-01, SM-08, SM-13
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `noise_density::*` pass (`parity-behavior`)
- [ ] `convolve::*` pass (`lang-elab-analog`)

**Tests**: the tests of phase 1
**Gate**: Build; Run parity-behavior; Run lang-elab-analog
**Commit**: `refactor(lang): core-module inputs through the evaluator`

---

#### T775: A site input may read the locals of the block

**What**: The back end refused a derivative state, a last-accepted input and a noise density that reads a local of the `analog` block, so the elaborator copied the chain into each. An input is now read where the block ends: `Ir::check` takes a local a top-level `let` binds, the dependency walk gives what it holds, and the printer binds the input after the block or slices the block into the function of its own. In a function evaluated at a solution alone (`PlanMode::is_at_solution`: a noise density, the operating-point variables) a `limit` is its input.
**Where**: `crates/piperine-transpile/src/print/analog/inputs.rs`
**Depends on**: none
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `site_inputs::a_state_that_reads_a_local_is_bound_in_the_block` passes: the bytes of `terms_block` over (links, sites) in {20, 40} x {4, 8} have no mixed term (`transpile-print`)
- [ ] `operators::a_density_reads_a_limited_local_as_its_input` passes (`transpile-analog`)
- [ ] `operators::a_state_reads_what_the_block_computed` passes (`transpile-analog`)

**Tests**: integration: `crates/piperine-transpile/tests/print/site_inputs.rs`, `crates/piperine-transpile/tests/analog/operators.rs`
**Gate**: Build; Run transpile-print; Run transpile-analog
**Commit**: `feat(transpile): a site input may read the locals of the block`

---

#### T776: Site inputs lowered where the call stands

**What**: Every input of a core module is lowered once, in the scope of the block where the call stands, and bound to a local at the top of the block; the assignment notes, the sources of `let`s, the standalone scope and the replays are deleted. Under a run-time condition an input that reads what the arm binds reads a shadow of the arm's statements, one per source statement (`analog/site_shadow.rs`).
**Where**: `crates/piperine-language/src/elaboration/analog/site_shadow.rs`
**Depends on**: T775
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `values::an_assignment_lowers_its_value_once` passes (`lang-elab-values`)
- [ ] `values::sites_do_not_copy_the_chain` passes (`lang-elab-values`)
- [ ] `values::a_limit_at_the_head_of_a_chain_is_read_as_a_local` passes (`lang-elab-values`)
- [ ] `values::a_site_under_an_if_shadows_each_statement_once` passes (`lang-elab-values`)
- [ ] `values::a_loop_exit_read_by_a_ddt_is_linear_in_its_passes` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values; Run lang-elab-analog; Run parity-behavior
**Commit**: `refactor(lang): site inputs lowered where the call stands`

---

#### T777: A module-body `let` is bound once per root

**What**: Each function and each root binds each module-body `let` it reads once: at the top of the root when its value cannot fault, else at its first read inside the innermost block that holds every read. The read counts and the slots kept for them are deleted.
**Where**: `crates/piperine-language/src/elaboration/value/bound_lets.rs`
**Depends on**: T776
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `values::a_faulting_body_let_is_bound_once_where_it_is_read` passes (`lang-elab-values`)
- [ ] the chain tests of T759 and T761 hold the exact increment a link costs (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `refactor(lang): a body let is bound once per root`

---

#### T778: An IR expression has one parent

**What**: `IrBuilder` and `Ir::check` hold the invariant every pass over the IR relies on: an expression is a tree, and a value used twice is a local. A second parent is a broken invariant, named with the expression.
**Where**: `crates/piperine-ir/src/model/check.rs`
**Depends on**: T292, T777
**Requirement**: EVAL-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `check::an_expression_with_two_parents_is_refused` passes (`ir-model`)

**Tests**: integration: `crates/piperine-ir/tests/model/check.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): an expression has one parent`

---

#### T292: `ddx` of the residual

**What**: T292b, the elaborator half (T773 is the `piperine-ir` half): a `ddx` is lowered to `Expression::Ddx` and resolved by the pass of T773; `analog/symbolic.rs`, `analog/expansion.rs` and `analog/partial.rs` are deleted, and the tangent tests of phase 2 pass.
**Where**: `crates/piperine-language/src/elaboration/analog/partial.rs`
**Depends on**: T291, T288, T773
**Requirement**: EVAL-08
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `derivative::*` pass (`parity-behavior`)
- [ ] `tangents::*` pass (`ir-model`)
- [ ] `tangent_pass::a_gradient_costs_the_same_for_each_variable` and `tangent_programs::a_program_of_two_variables_has_its_gradient_and_its_mixed_derivatives` pass (`ir-model`)
- [ ] `tangent_pass::a_function_given_a_closure_is_written_where_it_is_called` passes (`ir-model`)
- [ ] `derivative::a_ddx_through_a_function_given_a_closure_is_the_derivative_of_what_it_computes` passes (`parity-behavior`)

**Tests**: the tests of phase 2
**Gate**: Build; Run parity-behavior; Run ir-model
**Commit**: `refactor(lang): ddx of the residual`

---

#### T772: The purity walks visit each expression once

**What**: The three walks of the differentiator that ask whether an expression is pure, holds an exit or holds a `return` in a loop visited a shared expression once per path to it, 2 to the length of a chain. Each keeps the set of what it has visited.
**Where**: `crates/piperine-ir/src/differentiate/statements.rs`
**Depends on**: none
**Requirement**: EVAL-08
**Touches**: IR
**Executor**: Opus

**Done when**:

- [ ] `tangents::*` pass (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `fix(ir): the purity walks visit each expression once`

---

#### T773: One pass writes the tangent statements of a body

**What**: T292a, the `piperine-ir` half of `ddx` of the residual. `Expression::Ddx { value, variable }` stands where the source wrote it; `Differentiation::of_block` (and `of_value`) resolves every one: `need` finds, backward, the statements whose tangent a `ddx` reads, and `forward` writes each tangent statement beside its statement, in place, once per variable, through `if`, loops with their exits, calls, dispatches, structs, enums and arrays. A value a rule reads again is bound to a local. A nested `ddx` is resolved by another walk. Function bodies are written by the same walk. `Ir::check` refuses a `Ddx` left in a finished design; a `ddx` in a closure and one of its own result in a loop that is not unrolled are refused by name.
**Where**: `crates/piperine-ir/src/differentiate/block.rs`
**Depends on**: T772
**Requirement**: EVAL-08
**Touches**: IR
**Executor**: Opus

**Done when**:

- [ ] `tangent_pass::a_chain_gains_one_tangent_statement_a_link` passes (`ir-model`)
- [ ] `tangent_pass::k_ddx_of_one_leaf_share_the_tangents` passes (`ir-model`)
- [ ] `tangent_pass::a_let_no_ddx_reads_gains_no_tangent` passes (`ir-model`)
- [ ] `tangent_pass::a_reassigned_local_costs_one_tangent_per_assignment` passes (`ir-model`)
- [ ] `tangent_pass::a_loop_with_exits_is_differentiated_in_linear_size` passes: the loop of A4 with 8 and 10 passes included (`ir-model`)
- [ ] `tangent_pass::a_statement_form_has_its_closed_derivatives` passes: first and second derivatives against closed forms and central differences (`ir-model`)
- [ ] `tangents::*` pass, each value held to the same value through the pass (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangent_pass.rs`, `crates/piperine-ir/tests/model/tangents.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): the tangents of a block stand beside its statements`

---

#### T774: Programs written at random hold the tangent pass

**What**: 500 blocks written from fixed seeds, of every statement form that carries an `f64`, hold the first and the second derivative of the pass to central differences, and the value to the block before it. They found a power whose constant exponent the rules lowered to 0, NaN where the base is 0, and a capture that only an unread `let` of a closure reads; each has a test.
**Where**: `crates/piperine-ir/tests/model/tangent_programs.rs`
**Depends on**: T773
**Requirement**: EVAL-08
**Touches**: IR
**Executor**: Opus

**Done when**:

- [ ] `tangent_programs::programs_written_at_random_have_the_derivatives_of_their_values` passes (`ir-model`)
- [ ] `tangent_programs::programs_that_read_a_ddx_have_the_derivatives_of_their_values` passes (`ir-model`)
- [ ] `tangent_programs::an_integer_power_lowered_to_nothing_has_no_tangent` passes (`ir-model`)
- [ ] `tangent_programs::a_capture_only_an_unread_let_of_a_closure_reads_is_differentiated` passes (`ir-model`)
- [ ] `tangent_powers::*` pass: a power whose exponent is 0 in the run has the derivative 0, at 0 and beside it, to the third order; one whose exponent is written carries no choice (`ir-model`)
- [ ] `tangent_pass::a_third_derivative_costs_a_factor_that_does_not_grow_with_the_block` passes (`ir-model`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangent_programs.rs`, `crates/piperine-ir/tests/model/tangent_powers.rs`
**Gate**: Build; Run ir-model
**Commit**: `test(ir): programs written at random hold the tangent pass`

---

#### T782: A derivative of order above 8 is refused

**What**: The size of the tangents doubles with the order, and an unrolled loop whose `ddx` reads its own result raises the order once a pass. A `ddx` of order 9 is refused where it stands, before a tangent is written: `Orders` walks the block forward and names the first one, with the pass in an unrolled loop. The form is `Differentiation::ORDER_ABOVE_HIGHEST`, reported as `E0459`; §14.2.3 says so (PARA REVISÃO). `RealDual::powf` has no tangent against its base at the exponent 0, as `powi`, and Appendix H.2 says it of both (PARA REVISÃO).
**Where**: `crates/piperine-ir/src/differentiate/orders.rs`
**Depends on**: T774
**Requirement**: EVAL-08
**Touches**: IR
**Executor**: Opus

**Done when**:

- [ ] `tangent_orders::the_eighth_order_is_taken_in_every_form` passes (`ir-model`)
- [ ] `tangent_orders::the_ninth_order_is_refused_at_the_ddx_that_forms_it` passes: no expression is built before the refusal (`ir-model`)
- [ ] `tangent_orders::an_unrolled_loop_is_refused_at_the_pass_that_forms_the_ninth_order` passes, with 9 and with 2000 passes (`ir-model`)
- [ ] `a_power_of_exponent_zero_has_no_tangent_against_its_base` passes (`cargo test -p piperine-transpile --lib`)

**Tests**: unit: `crates/piperine-ir/tests/model/tangent_orders.rs`, `crates/piperine-transpile/src/runtime/real.rs`
**Gate**: Build; Run ir-model
**Commit**: `feat(ir): a derivative of order above 8 is refused`

---

#### T293: The five inliners go

**What**: Delete `digital/records.rs:78` `is_inlined`, `functions/events.rs`'s inliner, `functions/handles.rs`, `value/returns.rs`; the forms they carried run through the evaluator.
**Where**: `crates/piperine-language/src/elaboration/value/returns.rs`
**Depends on**: T292, T278, T282
**Requirement**: EVAL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `cargo test -p piperine-language` passes with the files deleted

**Tests**: every target of `piperine-language`
**Gate**: Build; Run lang-elab-values
**Commit**: `refactor(lang): delete the inliners`

---

#### T294: Generation through the evaluator

**What**: `structure/generation.rs` evaluates its ranges and conditions with the evaluator; the tests of T65 pass.
**Where**: `crates/piperine-language/src/elaboration/structure/generation.rs`
**Depends on**: T266
**Requirement**: EVAL-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `generation::*` pass (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/generation.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `refactor(lang): generation through the evaluator`

---

#### T295: Params and initial values through the evaluator

**What**: Bound param values and initial values evaluate through the evaluator; the rework of T62, T64, T112, T114 is deleted and their tests pass.
**Where**: `crates/piperine-language/src/elaboration/structure/params.rs`
**Depends on**: T253, T287
**Requirement**: SM-04, SM-06, SM-09, SM-17
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `bound_params::*` pass (`lang-elab-structure`)
- [ ] `initial_values::*` pass (`lang-elab-digital`)

**Tests**: the tests of phases 1 and 3
**Gate**: Build; Run lang-elab-structure; Run lang-elab-digital; Run parity-values
**Commit**: `refactor(lang): params and initial values through the evaluator`

---

#### T296: The pair lowering of `Option` goes

**What**: Delete the pair lowering of `Option` (about 28 files of `src/elaboration/`); `unwrap` (T73) runs from MSL. T250 did the elaborator's part with its own: the IR has no `Option` type and no pair form (`OptionPack`, `OptionPart` and `ValueType::Option` are gone), every `Option` is the arena enum of `std/option.msl`, its methods run their MSL bodies (only `unwrap` and `expect` are `extern "intrinsic"`, lowered to the IR's `Unwrap` of `Some`'s payload), `?` is the call of `Try::branch` and the pair's twenty-three refusal forms are deleted; `opt(mk::<f64?>())` runs in an analog body. What is left to this task: the constant evaluator's own `CompositeKind::Option` (`constants/evaluator/options.rs` and the boundary in `elaborator/imports.rs` and `value/imported.rs` that maps it to and from the arena enum) becomes the evaluator's ordinary `Variant` of the enum.
**Where**: `crates/piperine-language/src/elaboration/constants/evaluator/options.rs`
**Depends on**: T250, T293, T593
**Requirement**: EVAL-01, SM-14
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `option_unwrap::*` pass (`transpile-analog`)
- [ ] `options::*` pass (`lang-elab-values`)
- [ ] `opt(mk::<f64?>())` runs in an analog body

**Tests**: every target of `piperine-language` and `transpile-analog`
**Gate**: Build; Run lang-elab-values; Run transpile-analog
**Commit**: `refactor(lang): option lowered as any enum`

---

#### T593: A recursion through a function value in `analog` is refused by its code

**What**: a recursion reached through a function value from an `analog` block (`fn rf(n: f64) -> f64 { fact(rf, n) }` with `fact` calling the `fn` it is passed, or `down` passing itself to `app`) is `P0004` "ill-formed IR" in an analog body, while a param value and a reaction give its value (120, 7) (`v4h-elab4` round 4, pre-existing, the same at 8723cc22f). §3 rule 12 expands a recursion reached from `analog` where it is called; one whose callee is a function value that the expansion cannot name is refused by the check with the code of rule 1, never an internal error.
**Where**: `crates/piperine-language/src/elaboration/analog/unroll.rs`, `crates/piperine-language/src/types/value/`
**Depends on**: T290
**Requirement**: EVAL-01
**Touches**: front end
**Owner**: front end: elaboration lane of 6g
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_recursion_through_a_function_value_in_analog_is_refused_by_code` passes: `recursion_through_fn_value` and `recursion_param_passes_self` of `v4h-elab4`'s `fv.txt` give their values (120, 7) in a param value and a reaction and a code, never `P0004`, in an analog body, both orders of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a recursion through a function value in analog has a code`

---

#### T580: An assignment in a loop of a closure differentiates

**What**: `ddx` through a closure written where it is called whose loop assigns a local of its body, an `f64` (`|a: f64| -> f64 { let s = 0.0; for i in 0..4 { s = s + a; } s }`) or an integer (`let k = 0; loop { k = k + 1; if k > 1 { break; } }` in a closure with no `return`), is `E0416` and `P0001` "an assignment to a local that is not mutable here" (owner Unswept), while the same closure outside `ddx` gives its value and the same loop in a named `fn` differentiates (seen in round 2 of the elaboration lane of 4h). The closure's locals are the closure's, bound again by each call, and the loop's assignment is differentiated as a function's is (§14.2.3). Filed in 4h by its elaboration lane, moved to 6g by the relocation rule of merge point 4h.
**Where**: `crates/piperine-language/src/elaboration/analog/partial.rs`
**Depends on**: T540, T292
**Requirement**: NAME-12
**Touches**: front end
**Owner**: front end: elaboration lane of 6g
**Executor**: Sonnet

**Done when**:

- [ ] `partial::ddx_through_a_closure_whose_loop_assigns_a_local_is_its_slope` passes: the closure above at 0.4 has the slope 4, a `while` that assigns gives its slope too, and a closure whose `loop` counts an integer local before its result (`2 x^2`) has the slope `4 x` (`parity-behavior`)

**Tests**: integration: `crates/piperine-parity/tests/source_behavior/partial.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `fix(lang): an assignment in a loop of a closure differentiates`

---

#### T606: A module-body closure that probes elaborates

**What**: `let c = |y| y + v(p); let z = c(1.0);` passes the checker (row 24 admits a probe in a closure) and elaboration refuses it with `P0004` ("expression is typed f64, its form gives fn(f64) -> f64"); the same program with `g(y) + v(p)` elaborates. The elaborator runs the closure where it is called (the 5b verification, F5).
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T290
**Requirement**: ELAB-01
**Touches**: front end
**Owner**: front end: elaboration lane of 6g
**Executor**: Sonnet

**Done when**:

- [ ] `values::a_module_body_closure_that_probes_elaborates` passes: the program above elaborates and `z` reads the probe (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/values.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(elab): a module-body closure that probes runs`

---

### Phase 6h: The `Value` and `Analog` families; one evaluator

#### T297: `Value` rows: syntax

**What**: Empty the `Value` sub-family of the syntax kinds "not typed here" (about 75 rows): unreachable, deleted, per the ledger; delete its rows.
**Where**: `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T293, T296, T294, T295
**Requirement**: REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `value_forms::syntax_forms_run_or_have_their_codes` passes (`lang-elab-values`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/value_forms.rs`
**Gate**: Build; Run lang-elab-values; Run lang-refusals
**Commit**: `feat(lang): value refusals, syntax`

---

#### T298: `Value` rows: control

**What**: Empty the `Value` sub-family of control flow and `let` forms: implemented; misplaced jumps `E0185`, per the ledger; delete its rows. The deferred `let` of a type with no zero (`DeferredLetOfTypeWithNoZero`, left when L84 closed) is one of them.
**Where**: `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T297
**Requirement**: REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `value_forms::control_forms_run_or_have_their_codes` passes (`lang-elab-values`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/value_forms.rs`
**Gate**: Build; Run lang-elab-values; Run lang-refusals
**Commit**: `feat(lang): value refusals, control`

---

#### T299: `Value` rows: elaboration values

**What**: Empty the `Value` sub-family of elaboration values: implemented; structure chosen at run time `E0133`, carried `E0112`, a name parameter not `const` `E0188`, per the ledger; delete its rows.
**Where**: `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T298
**Requirement**: REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `value_forms::elaboration_values_forms_run_or_have_their_codes` passes (`lang-elab-values`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/value_forms.rs`
**Gate**: Build; Run lang-elab-values; Run lang-refusals
**Commit**: `feat(lang): value refusals, elaboration values`

---

#### T300: `Value` rows: types

**What**: Empty the `Value` sub-family of types: implemented or the code of the type rule, per the ledger; delete its rows.
**Where**: `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T299
**Requirement**: REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `value_forms::types_forms_run_or_have_their_codes` passes (`lang-elab-values`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/value_forms.rs`
**Gate**: Build; Run lang-elab-values; Run lang-refusals
**Commit**: `feat(lang): value refusals, types`

---

#### T301: `Value` rows: places

**What**: Empty the `Value` sub-family of places (`AssignmentTo*`): a field or element of a local is a place, anything else `E0183`, per the ledger; delete its rows.
**Where**: `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T300
**Requirement**: REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `value_forms::places_forms_run_or_have_their_codes` passes (`lang-elab-values`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/value_forms.rs`
**Gate**: Build; Run lang-elab-values; Run lang-refusals
**Commit**: `feat(lang): value refusals, places`

---

#### T302: `Value` rows: named

**What**: Empty the `Value` sub-family of the six rows named with their codes, and the sixteen unnamed `Value` rows of D-1, per the ledger; delete its rows.
**Where**: `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T301
**Requirement**: REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `value_forms::named_forms_run_or_have_their_codes` passes (`lang-elab-values`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/value_forms.rs`
**Gate**: Build; Run lang-elab-values; Run lang-refusals
**Commit**: `feat(lang): value refusals, named`

---

#### T303: The `Analog` family

**What**: Empty the `Analog` rows: functions under `ddx`, inputs that bind a local, event forms, node and probe arguments (misuse `E0180`, `E0206`, `E0413`; out of reach `E0244`; no probe `E0410`, `E0451`), `str` readers (`E0188`, `E0702`, `E0703`, `E0706`), loops (`E0416`; `E0351` is retired, §11 rule 12 having one code), `E0459`, and the four unnamed rows of D-1. Lands the text of Appendix G.68 closed (`Tran` as the argument of `analysis` is `E0180`; draft `amendment/appendix_g_scope.md`), held back from phase 0. Takes from T229 (the orchestrator's ruling of 2026-12-22, T229 landed as partial) what T229 left live: `Callee::Core`, the event slot checks (`E0443`, and `E0354` for an `Event` result; `types/carrier/event.rs`), the `Analog` rows `AnalysisOf…`, `CorePrimitive` and the wrong-argument-count rows with `E0141`, and the early returns of `types/value/call.rs:137` (`intrinsic_placement` into `Callee::Core`); each is deleted, or judged by the position table, once its row is emptied.
**Where**: `crates/piperine-language/src/refusal/analog_forms.rs`
**Depends on**: T302
**Requirement**: REF-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C319 (REF-05 AC 1): `analog_forms::ref05_ac1_row_analog_family_names_form_spec_makes` passes (`lang-elab-analog`)
- [ ] The remainder of T229 is gone: `Callee::Core`, the event slot checks of `types/carrier/event.rs` (`E0443`, and `E0354` for an `Event` result), the `Analog` rows `AnalysisOf…`, `CorePrimitive` and wrong-argument-count with `E0141`, and the early returns of `types/value/call.rs:137` are deleted, each form judged by its position or by its code; `cargo test -p piperine-language` passes

**Tests**: integration: `crates/piperine-language/tests/elab_analog/analog_forms.rs`
**Gate**: Build; Run lang-elab-analog
**Commit**: `feat(lang): analog refusals run or have their codes`

---

#### T304: The `Value` family's end state

**What**: `Value` keeps exactly `ExternFunction`, `ExternModule`, `CallOfFunctionWithNoBodyExtern`, `CallOfGenericExternFunction`, owned by `foreign-models`, plus the no-body rows the ledger re-owns; one form per sub-family runs and one refusal per sub-family shows its code.
**Where**: `crates/piperine-language/tests/elab_values/value_forms.rs`
**Depends on**: T303
**Requirement**: REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C317 (REF-04 AC 1): `value_forms::ref04_ac1_row_value_family_names_form_spec_makes` passes (`lang-elab-values`)
- [ ] C318 (REF-04 AC 2): `ref04_ac2_keep_exactly_four_rows_family_externfunction_externmodule` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/value_forms.rs`, `tests/refusals.rs`
**Gate**: Build; Run lang-elab-values; Run lang-refusals
**Commit**: `test(lang): the value family's end state`

---

#### T305: One evaluator

**What**: Delete the family table; a guard asserts that every position calls `Evaluator` and that no second evaluator or inliner file exists.
**Where**: `crates/piperine-language/tests/elab_values/evaluation.rs`
**Depends on**: T304
**Requirement**: EVAL-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C143 (EVAL-01 AC 1): `evaluation::eval01_ac1_evaluate_value_language_expressions_statements_patterns_calls` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/evaluation.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `refactor(lang): one evaluator`

---

#### T306: Close phase 6: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-6.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T305, T477, T478
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 6 of spec-closure pinned`

---

#### T559: Every operator is the call of its impl

**What**: The checker still splits operators by the category of the left type: `takes_operator_traits` (a struct, an enum or a type parameter takes the trait; every other type the built-in typing) and the `OperatorTyping::BuiltIn` bridge that types a number operand by the built-in rule (`v4g-checker`, `v4g-checker2r`). The design's Rework table replaces the bridge in phase 6, and no task owned it. One rule replaces both: every operator is the call of the impl its operand types pick, for a number as for a struct, and the built-in operation runs only as the body of an `extern "intrinsic"` impl or a derive. `takes_operator_traits`, `OperatorTyping` and the type-category tests go.
**Where**: `crates/piperine-language/src/types/value/operators.rs`
**Depends on**: T303
**Requirement**: NAME-07
**Touches**: front end
**Owner**: front end: checker lane of 6h
**Executor**: Opus

**Done when**:

- [ ] `operators::every_operator_is_the_call_of_its_impl` passes: no `takes_operator_traits` and no `OperatorTyping` remain, and an operator on `f64`, `u8`, a struct and a type parameter is recorded as the call of its impl (`lang-types-values`)
- [ ] the parity targets give their values unchanged (`parity-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/operators.rs`
**Gate**: Build; Run lang-types-values; Run parity-values
**Commit**: `refactor(lang): every operator is the call of its impl`

---

#### T715: A tag of 65 to 128 levels is laid out

**What**: `#[repr(uN)]` with `N` from 65 to 128 checks (T257: AC 4, A.1, §2 rule 5) and its discriminants are read exactly in a const, but the IR types, the plan and the device ABI lay a tag out in at most 64 levels, so a design that holds such an enum is refused by name (`ValueForm::EnumWhoseTagHasMoreThan64Levels`, `P0001`, L110). Lay the tag out in `N` levels as a wide integer (`WideUnsignedInteger<N, L>` is already carried and printed): the enum's IR type (`piperine-ir`), its `Repr` encode and decode, the plan's width and the printed Rust (`piperine-transpile/src/print/types.rs`), with the discriminants read from `EnumTag` as the low `N` bits. The refusal and the sentence the spec carried for it leave with this task (found by the v6c verification, finding 5).
**Where**: `crates/piperine-language/src/elaboration/value/types.rs`
**Depends on**: T303
**Requirement**: EVAL-04
**Touches**: front end, IR, plan, TRANSPILER
**Owner**: front end: checker lane of 6h
**Executor**: Opus

**Done when**:

- [ ] `fixes::an_enum_tag_of_128_levels_is_read_at_one_width_everywhere` passes: `#[repr(u128)] enum E { A = 0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, B = 0 }` is held in a param, a signal and a record, and `E::A as u8` is 255 in a const and at run time (`parity-values`)
- [ ] L110 is closed in `GAPS.md` and `ValueForm::EnumWhoseTagHasMoreThan64Levels` is gone from the table (`lang-refusals`)

**Tests**: integration: `crates/piperine-parity/tests/source_values/fixes.rs`
**Gate**: Build; Run parity-values; Run lang-refusals
**Commit**: `feat(lang): a tag of more than 64 levels is laid out`

---

### Phase 6i: spice-models needs (SC22, SC24, SC25, SC26, SC27, SC28, SC29)

The four forms the `spice-models` lanes asked for after the plan (`## Needs from spec-closure` of `origin/sm-b` and `origin/sm-c`, 2026-12-22): `ddx` and its two siblings wherever the module computes a run-time value (SC24, user-approved 2026-12-22), the host path of a reported quantity that shares a param's name (SC22), the order of the interpolation of `delay` (SC25), a `convolve` kernel whose first integral is unbounded at lag 0 (SC26), a general complex number type in `std` (SC27, the coordinator's addition of 2026-12-22, from `origin/sm-c`), the operating point told from a point of a DC sweep (SC28, the coordinator's addition of 2026-12-22, from lane f), and a parent's read of a child's `analog` `let` by the host's path (SC29, the same day, lane f). Each task lands its spec text, its code and its tests in one commit.

#### T730: `ddx`, `ac_stim` and `bound_step` stand wherever the module computes a run-time value

**What**: One general rule replaces exception 12 of §14.2.1 (user-approved 2026-12-22: "ddx no let do corpo analog é ok!", "os métodos intrinsec analog são permitidos em qualquer lugar do método"): rows 20 and 24 of Appendix B.2.1 admit `linearized`, so `ddx`, `ac_stim` and `bound_step` stand in a module-body `let`, an operand, a result expression, an event head, the input of a core module (`last_accepted` included) and the body of a `fn`, a method or a closure called from one of them; `E0450` is left to a reaction (row 22, PARA REVISÃO). The spec text: §3 rule 6, §14 table and rule 5, §14.2.1, §14.3.1, §14.10.1, §14.15.1, the `E0450` and `E0404` rows, §22.8.3, B.2.1 rows 20 and 24 and their note, `index.md` S12, Appendix G D14; the Book where it says otherwise. The checker's position table and its row judges; the elaboration of a `ddx` in a body `let` read by the `analog` block, by `last_accepted`, by an outer `ddx` (the second derivative) and by an operating-point variable. STAGE-06 AC 1 and 2 and POS-04 AC 1 and 6 are re-pinned to the amended criteria (C199, C200, C217, C222). Files: `crates/piperine-language/src/types/stage/positions.rs`, also its row judges under `types/stage/rows/`, `types/analog/analog.rs`, the `ddx` lowering under `elaboration/analog/`, and the spec text under `docs/spec/`.
**Where**: `crates/piperine-language/src/types/stage/positions.rs`
**Depends on**: T306
**Requirement**: SM-23, STAGE-06, POS-04
**Touches**: front end
**Owner**: front end: the lane `sc-sm-needs`
**Executor**: Opus

**Done when**:

- [ ] C600 (SM-23 AC 1): `analog_intrinsics::sm23_ac1_ddx_in_body_let_is_the_partial_at_the_iterate` passes (`api-session`)
- [ ] C601 (SM-23 AC 2): `analog_intrinsics::sm23_ac2_last_accepted_let_reads_ddx_outer_ddx_is_second` passes (`api-session`)
- [ ] C602 (SM-23 AC 3): `analog_intrinsics::sm23_ac3_fn_that_calls_ddx_gives_the_inline_value` passes (`api-session`)
- [ ] C603 (SM-23 AC 4): `positions::linearized_forms::sm23_ac4_reaction_reading_linearized_is_e0450` passes (`lang-types-analog`)
- [ ] C625 (SM-23 AC 5): `operators::a_structure_module_in_an_arm_of_a_conditional_if_is_placed_whatever_the_condition` passes (`lang-elab-analog`)
- [ ] C199, C200, C217 and C222 pass as re-pinned (`lang-types-analog`)
- [ ] `stages::the_position_table_is_the_spec_table` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-api/tests/session/analog_intrinsics.rs`, `crates/piperine-language/tests/types_analog/positions.rs`, `crates/piperine-language/tests/elab_analog/operators.rs`
**Gate**: Build; Run lang-types-analog; Run lang-elab-analog; Run lang-spec; Run api-session; Run book
**Commit**: `feat(lang): analog intrinsics wherever a run-time value is computed`

---

#### T731: A reported quantity that shares a param's name is read under `analog`

**What**: §21 rule 5 gains the path `<instance>.analog.<name>` (the coordinator's ruling of 2026-12-22, PARA REVISÃO): every top-level `let` of an `analog` block is read there, the one that shadows a param, a port, a signal or a body `let` included, and `<instance>.<name>` keeps naming the item of the body. `analog` is a keyword, so the component never names an item. The IR lists a shadowing `let` marked `shadowed`, the plan names its operating-point variable by its host path, and `Probe::resolve` (so `--print`, a table column and a record) reads it. Files: `crates/piperine-api/src/session/observables.rs`, also the IR's `model/observables.rs`, the plan's `plan/observables.rs`, the api's `session.rs`, and §21 of `docs/spec/part_vi_io.md`.
**Where**: `crates/piperine-api/src/session/observables.rs`
**Depends on**: T306
**Requirement**: SM-24, SM-03
**Touches**: front end, TRANSPILER
**Owner**: host: the lane `sc-sm-needs`
**Executor**: Opus

**Done when**:

- [x] C604 (SM-24 AC 1): `operating_point_lets::sm24_ac1_shadowing_analog_let_is_read_under_analog` passes (`api-session`)
- [x] C605 (SM-24 AC 2): `operating_point_lets::sm24_ac2_an_analog_let_that_shadows_nothing_reads_the_same_under_both_paths` passes (`api-session`)
- [x] C606 (SM-24 AC 3): `operating_point_lets::sm24_ac3_analog_path_with_no_let_is_e0801` passes (`api-session`)
- [x] C7 (SM-03 AC 3, as SM-24 amends it): `observables::sm03_ac3_analog_let_has_name_param_port_signal` passes as re-pinned (`ir-model`)

**Tests**: integration: `crates/piperine-api/tests/session/operating_point_lets.rs`
**Gate**: Build; Run ir-model; Run api-session
**Commit**: `feat(api): read a shadowed analog let under the analog path`

---

#### T732: `delay` reads its history by the order the model names

**What**: `std::core` declares `enum DelayInterpolation { Linear, Quadratic, Mixed }` and `delay` gains `#[stage(const)] order: Option<DelayInterpolation>`, left out `Linear` (§14.6, §22.8.4). The order is folded at elaboration onto the `DELAY` term of the IR, the plan writes it in the term's `interpolation` field (ABI §6, the padding word at @60, `delay_interpolation::LINEAR 1 | QUADRATIC 2 | MIXED 3`, 0 never valid as for every group), and the analog solver interpolates the accepted history by it: quadratic through the two neighbouring points and the one before them, mixed falling back to linear where the quadratic value leaves the range of the three. Files: `crates/piperine-analog-solver/src/device/delay.rs`, also the `std::core` declaration, the elaboration of `delay`, the IR's `DELAY` term, the plan's shape, the ABI's `Term`, §14.6 and §22.8 of `docs/spec/` and §6 of `docs/abi/part_ii_tables.md`.
**Where**: `crates/piperine-analog-solver/src/device/delay.rs`
**Depends on**: T306
**Requirement**: SM-25
**Touches**: front end, TRANSPILER, ABI, SOLVER
**Owner**: solver: the lane `sc-sm-needs`
**Executor**: Opus

**Done when**:

- [ ] C607 (SM-25 AC 1): `library::sm25_ac1_delay_declares_its_order` passes (`lang-std`)
- [ ] C608 (SM-25 AC 2): `delay::sm25_ac2_quadratic_order_reads_a_quadratic_back` passes (`analog-boundary`)
- [ ] C609 (SM-25 AC 3): `delay::sm25_ac3_mixed_order_is_linear_where_the_quadratic_leaves_the_range` passes (`analog-boundary`)
- [ ] C610 (SM-25 AC 4): `site_functions::sm25_ac4_delay_without_order_reads_as_before` passes (`api-session`)
- [ ] `site_functions::a_quadratic_delay_reads_a_quadratic_input_back_in_a_run` passes (`api-session`)

**Tests**: integration: `crates/piperine-analog-solver/tests/boundary/delay.rs`, `crates/piperine-api/tests/session/site_functions.rs`, `crates/piperine-language/tests/std/library.rs`
**Gate**: Build; Run lang-std; Run abi-contract; Run analog-boundary; Run api-session
**Commit**: `feat(core): the order of interpolation of delay`

---

#### T733: A `convolve` kernel may have an unbounded first integral at lag 0

**What**: §14.14 drops `K'(0) = 0` from what `second_integral` must give: `K` is continuous on `[0, ∞)` with `K(0) = 0`, its derivative `K'` (the unit step response) integrable at 0 and so possibly unbounded there, and `steady = K'(∞)` (an integrable singularity of the step response; the `h1'` of ngspice's RC line, `K(τ) = sqrt(4 cbyr τ / π)`, `ltramisc.c`). §14.14.6 already reads `K` only at lags above 0; the rule is stated as the Duhamel form it computes. The ABI's §6.1.1 is aligned. Files: `docs/spec/part_iv_behavior.md`, also §6.1.1 of the ABI's `part_ii_tables.md`.
**Where**: `docs/spec/part_iv_behavior.md`
**Depends on**: T306
**Requirement**: SM-26
**Touches**: front end
**Owner**: solver: the lane `sc-sm-needs`
**Executor**: Opus

**Done when**:

- [x] C611 (SM-26 AC 1): `site_functions::sm26_ac1_kernel_with_unbounded_step_response_runs` passes (`api-session`)
- [x] C612 (SM-26 AC 2): `site_functions::sm26_ac2_square_root_kernel_on_a_ramp_is_k_of_t` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/site_functions.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(spec): a convolve kernel with an unbounded step response at 0`

---

#### T734: `std::complex`, a general complex number type

**What**: A new namespace `std::complex`, file `complex.msl`, re-exported by the prelude (§22 rule 1), declares `Complex { re: f64, im: f64 }` with the operator traits of §22.7 a complex number has (`Add`, `Sub`, `Mul`, `Div`, `Neg`), the methods `new`, `from_polar`, `conj`, `abs`, `arg`, `scale`, `exp`, `ln` and `sqrt` (principal values), and the functions of a square complex matrix lifted from the draft `std/spice/line/complex.msl` of `origin/sm-c`: `matrix_product`, `matrix_inverse` and `matrix_square_root` (an `Option`, `None` for a singular matrix or an iteration that does not settle, where the draft panicked with a message of its caller) and `matrix_exponential`. Part VII §22.14 states it, PARA REVISÃO, with the whole file as its excerpt; the `(f64, f64)` pairs of `convolve`'s `response` and of the `laplace_zp` family stay, rule 4 of §22.14 says why. The `EMBEDDED` table of `standard_library.rs` gains the row of the file; the Book's core-std chapter names the items. Files: `crates/piperine-language/std/complex.msl`, also `std/lib.msl`, `std/prelude.msl`, `src/pom/standard_library.rs`, `docs/spec/part_vii_stdlib.md` and `docs/book/content.html`.
**Where**: `crates/piperine-language/std/complex.msl`
**Depends on**: T306
**Requirement**: SM-27
**Touches**: front end
**Owner**: std: the lane `sc-sm-needs`
**Executor**: Opus

**Done when**:

- [ ] C613 (SM-27 AC 1): `library::sm27_ac1_complex_is_declared_with_its_operators_and_methods` passes (`lang-std`)
- [ ] C614 (SM-27 AC 2): `complex_numbers::sm27_ac2_operators_and_methods_are_complex_arithmetic` passes (`api-session`)
- [ ] C615 (SM-27 AC 3): `complex_numbers::sm27_ac3_matrix_functions_give_their_closed_forms` passes (`api-session`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`, `crates/piperine-api/tests/session/complex_numbers.rs`
**Gate**: Build; Run lang-std; Run api-session
**Commit**: `feat(std): a general complex number type`

---

#### T735: `is_operating_point()` tells an operating point from a point of a DC sweep

**What**: ngspice's models (BSIM4SOI, HiSIM2) report charges and some operating-point values at `.op` and 0 along a `.dc` sweep, and in MSL both are `analysis(Analysis::Dc)` and `is_static()`. The form, spelled as the coordinator relayed from lane f (2026-12-22): `std::core::solve` declares `fn is_operating_point() -> bool`, beside `is_static()` and of its kind, a solve and not an analysis (§11.1.1): true in every round of the operating point of `op` and of the one a transient, an AC or a noise analysis starts from, false at every point of a DC sweep, in a transient step, a jump and a small-signal sweep. It is lowered to `is_static() && !dc_sweep`, where `dc_sweep` is the analysis global the DC sweep sets at each of its points: the IR's `ValueAnalysisKind::DcSweep`, the plan's pin and the ABI's `linkage_kind::ANALYSIS_DC_SWEEP` (14, ABI §5), so no aspect is added; `analysis(...)` keeps its four variants and its column "constant during an analysis". §11.1.1 and its table (PARA REVISÃO), the §14 tables, §13 rule 11, B.2.1's note, §22.8.2's listing and the engine table of Part VII, ABI §5 and Annex E, the Book's environment and linkage tables. Files: `crates/piperine-language/std/core.msl`, also `pom/language_items.rs`, `elaboration/analog/blocks.rs`, `piperine-ir/src/model/value.rs`, `piperine-plan/src/plan.rs`, the transpiler's linkage and environment printers, `piperine-abi/src/raw/constants.rs` and `shape/specification.rs`, `piperine-solver/src/analyses/dc.rs` and `adapters.rs`, `circuit/bind.rs`, `piperine-api/src/session/sweep.rs`.
**Where**: `crates/piperine-language/std/core.msl`
**Depends on**: T306
**Requirement**: SM-28
**Touches**: front end, solver
**Owner**: solver: the lane `sc-sm-needs`
**Executor**: Opus

**Done when**:

- [x] C616 (SM-28 AC 1): `operating_point_solves::sm28_ac1_op_is_an_operating_point` passes (`api-session`)
- [x] C617 (SM-28 AC 2): `operating_point_solves::sm28_ac2_no_point_of_a_dc_sweep_is_an_operating_point` passes (`api-session`)
- [x] C618 (SM-28 AC 3): `operating_point_solves::sm28_ac3_the_operating_point_of_a_transient_is_one_and_its_steps_are_not` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/operating_point_solves.rs`
**Gate**: Build; Run abi-contract; Run api-session
**Commit**: `feat(core): tell an operating point from a dc sweep point`

---

#### T736: A parent reads a child's `analog` `let` at `inst.analog.name`, the host's path

**What**: One rule for host and parent (SC29, the coordinator's relay of lane f, 2026-12-22): the path `<instance>.analog.<name>` that §21 rule 5 gives the host (T731, SM-24) is also what a parent writes to read a top-level `let` of a child's `analog` block, at the iterate the child computes it, so there is no second spelling. §8.2.8, §10 rule 7 and §11 rule 6 are amended (PARA REVISÃO: whether the read needs `pub`, which an `analog` `let` cannot carry today; the lane that wrote T731 proposes no `pub`, the `let` being an operating-point variable the host already reads). The read is lowered as a `pub let` is (`structure/reach/fields.rs`): the child's `analog` block is lowered in the reach frame up to the `let`, its contributions, its `noise` sites and its `bound_step` dropped, and the value of the `let` at that point is the read, so its partials are the reader's (a value read through a node's potential carries the reader's partials). It holds for a placement under a generation `if` (§8.2.24: a read of a placement its arm did not elaborate is the error of a missing item), for a hoisted placement (its frame is the body's own) and for an instance a fused unit runs. Two forms of `origin/sm-f` `3f3c8ff36` (Bsim4Soi and the PD `vbsusr` copy) are covered too: the read written in the placer's own `analog` block (`vbsusr_load.analog.qb`), not only in a body position; and a module that places a copy of itself under a generation `if` over a structural param that the copy is given false (`vbsusr_evaluation`), which §8.2.7 already allows ("A module MAY place itself under an `if`; elaboration unrolls it. A recursion that does not end is an error", `E0126` for a structure-making recursion whose depth is not `const`), so no rule is added for it and the test holds the bound. The parser takes `analog` after `.` in a path; the resolver resolves `inst.analog.name` to the `let` declaration; the checker types it; the consumer is `origin/sm-f`'s `Bsim4Soi` and its PD `vbsusr` second placement. Files: `crates/piperine-language/src/elaboration/structure/reach/fields.rs`, also the parser's path, `pom` resolution, `types/` field reads, `docs/spec/part_iii_structure.md` §8.2.8, `part_iv_behavior.md` §10 rule 7, §11 rule 6 and `part_vi_io.md` §21 rule 5.
**Where**: `crates/piperine-language/src/elaboration/structure/reach/fields.rs`
**Depends on**: T731
**Requirement**: SM-29
**Touches**: front end
**Owner**: front end: a lane of its own, `sc-analog-reach` (the lane `sc-sm-needs` specified it, 2026-12-22, and did not implement it: see its report)
**Executor**: Opus

**Done when**:

- [ ] C619 (SM-29 AC 1): `analog_reach::sm29_ac1_parent_reads_a_child_analog_let_at_the_iterate` passes (`api-session`)
- [ ] C620 (SM-29 AC 2): `analog_reach::sm29_ac2_a_read_under_a_generation_if_follows_its_arm` passes (`api-session`)
- [ ] C621 (SM-29 AC 3): `analog_reach::sm29_ac3_a_hoisted_or_fused_child_reads_the_same` passes (`api-session`)
- [ ] C622 (SM-29 AC 4): `analog_reach::sm29_ac4_host_and_parent_name_one_path` passes (`api-session`)
- [ ] C623 (SM-29 AC 5): `analog_reach::sm29_ac5_the_analog_block_that_places_reads_a_child_analog_let` passes (`api-session`)
- [ ] C624 (SM-29 AC 6): `analog_reach::sm29_ac6_a_module_places_a_copy_of_itself_under_a_structural_if` passes (`api-session`)
- [ ] C626 (SM-29 AC 7): `analog_reach::sm29_ac7_a_write_the_read_would_not_see_is_refused` passes (`api-session`)
- [ ] C627 (SM-29 AC 8): `analog_reach::sm29_ac8_a_run_param_reaches_the_read` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/analog_reach.rs`
**Gate**: Build; Run lang-elab-structure; Run api-session
**Commit**: `feat(lang): a parent reads a child analog let at its host path`

---

#### T737: A parent reads the `analog` `let`s T736 refuses

**What**: The reads `GAPS.md` L112 refuses by name, so that nothing of SM-29 leaves the feature (the coordinator's ruling on T736's report): a value that reads a branch flow or `inflow()` (in the reader that is the flow of the reader's own branch, so the read needs the child's branch); a value that places a module, a noise source or an `ac_stim` (computing it in the reader would place a second one); a `let` whose computation binds a local where the reading code stands alone; a child placed through a callable param; and a run param of a param read below the top, or of one leaf of a composite one, which T736 refuses with `E0803` because the reading body is shared by its instances. A `let` with no value stays an error. T737 closes L112 and re-pins the refusals `sm29_ac4_host_and_parent_name_one_path` and `sm29_ac8_a_run_param_reaches_the_read` assert.
**Where**: `crates/piperine-language/src/elaboration/structure/reach/analog_reads.rs`
**Depends on**: T736
**Requirement**: SM-29
**Touches**: front end
**Owner**: front end: the lane `sc-analog-reach`
**Executor**: Opus

**Done when**:

- [ ] C628 (SM-29 AC 9): `analog_reach::sm29_ac9_a_read_of_a_branch_flow_gives_the_child_flow` passes (`api-session`)
- [ ] C629 (SM-29 AC 10): `analog_reach::sm29_ac10_a_value_that_places_a_module_or_a_source_is_read` passes (`api-session`)
- [ ] C630 (SM-29 AC 11): `analog_reach::sm29_ac11_a_read_where_the_reader_stands_alone_binds_what_it_needs` passes (`api-session`)
- [ ] C631 (SM-29 AC 12): `analog_reach::sm29_ac12_a_child_placed_through_a_callable_param_is_read` passes (`api-session`)
- [ ] C632 (SM-29 AC 13): `analog_reach::sm29_ac13_a_run_param_reaches_a_read_below_the_top` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/analog_reach.rs`
**Gate**: Build; Run lang-elab-structure; Run api-session
**Commit**: `feat(lang): a parent reads any child analog let`

---

#### T738: A function that holds `ac_stim` or `bound_step` is a value, and an `Option` argument of a core module has one spelling rule

**What**: What T730 and the older lowering of the core modules refuse, so that nothing of SM-23 leaves the feature (the coordinator's ruling of 2026-12-23). Two things. (1) The refusal of `GAPS.md` L113: a function or a closure that holds `ac_stim` or `bound_step`, bound to a `let`, stored, returned or otherwise used as a value and not only called or given as a function argument, is accepted wherever the call of it is, with the value and the sites the call written inline gives. (2) An `Option` argument of a module of `std::core` is read like any other value, whatever its spelling: the explicit `Some(phase)` and `None` of the `ac_stim` phase and of the `ddt` abstol, and `Some(x)` for the `limit` seed, are refused today where the argument left out or written bare is accepted. The refusal table, its ledger and the `GAPS.md` row go with what is delivered.
**Where**: `crates/piperine-language/src/elaboration/elaborator/intrinsic_reach.rs`
**Depends on**: T730
**Requirement**: SM-23
**Touches**: front end
**Owner**: front end: the lane `sc-sm-needs`
**Executor**: Opus

**Done when**:

- [ ] C633 (SM-23 AC 6): `operators::a_function_that_holds_ac_stim_or_bound_step_is_used_as_a_value` passes (`lang-elab-analog`)
- [ ] C634 (SM-23 AC 7): `operators::an_option_argument_of_a_core_module_is_read_whatever_its_spelling` passes (`lang-elab-analog`)

**Tests**: integration: the `lang-elab-analog` target's `operators` module
**Gate**: Build; Run lang-elab-analog; Run api-session
**Commit**: `feat(lang): a function with a small-signal site is a value`

---

### Phase 7a: Phase 7 opens; instances without hoisting

#### T307: Phase 7 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-7.md`
**Depends on**: T306
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] compat/phase-7.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 7 census`

---

#### T308: Phase 7's sections of `part_iii_structure.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iii_structure.md` the sections phase 7 implements: §8.3.6, §8.3.12 (hoisting leaves the normative text), §8.4.4, §8.6.2 to §8.6.11, §8.2.7 (generated arrays, gaps); rows `E0361`, `E0380`, `E0382`, `E0340`, `E0341`, `E0342`, `E0343`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): §8.3.3, the head of §8.4, the head of §8.6, §8.6.1, the branch-flow case of the `E0353` row (draft `amendment/part_iii_structure.md`); and the glossary row "anonymous instance" of `index.md` (draft `amendment/index.md`).
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T307
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 7 of spec-closure in part iii structure`

---

#### T309: Phase 7's sections of `part_vi_io.md`

**What**: Move from the reviewed amendment into `docs/spec/part_vi_io.md` the sections phase 7 implements: §21 rules 1 to 3 (the anonymous component). A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the anonymous and pruned cases of the §21 `E0801` paragraph; its `let` case is T53's (draft `amendment/part_vi_io.md`).
**Where**: `docs/spec/part_vi_io.md`
**Depends on**: T307
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 7 of spec-closure in part vi io`

---

#### T310: Every placement is an instance

**What**: `M(conns) { block }` as a statement, bound or inside an expression creates one instance with its own path, params and items; `hoist.rs`'s two refusals and its rules go; `children.rs:268`, `:485` and the flattening of a contribution to find `ddt` go. Lands the text held back from phase 0 and then from phase 1a by T56 and T57, once a placement whose value input reads the placer's state has an instance too: Part III §8.3's sentence that, whatever an implementation fuses, the path and the branch currents of the instance are kept in the metadata and the host is never answered `E0801` for them (draft `amendment/part_iii_structure.md`), and Appendix C.1.2's row of `let` and value inputs as "an instance with its own path whose result is a named value" with no status (draft `amendment/appendix_c_implementation.md`); the C.1.1 row of value inputs, results and named expressions, which T238 landed as "an instance or inlined, as C.1.2 says" so that the two tables agree until now, then says what the C.1.2 row says: an instance placed where it is written, with its own path, params and streams, one that a fusion keeps the path and branch currents of (§8.3). Also lands the sentence that Part III §8.3 and Appendix C.1.2 hold back today (draft `amendment/part_iii_structure.md`): `M(conns) { block }` creates one instance of `M` wherever it is written and elaborated, as a statement, bound by a `let`, inside an expression or inside a behavior block, whether `M` has a result or the placer has a result or a value input (the inlined cases `GAPS.md` L104 lists). A named body `let` whose value places a primitive (`let late = 2.0 * delay(v(d), 1n);`) is read by path too, through the instance its placement makes (`GAPS.md` L105). Closes `GAPS.md` L104: `a_placement_of_a_module_with_a_result_is_inlined_and_its_param_is_e0801` becomes the read of `l.r` (the placement of a device that lists a value type, whose test was `a_value_input_that_reads_the_placer_is_inlined_and_its_current_is_e0801`, is `E0324` since T522; its read of `i(b1)` returns with T481's sensing source). Closes `GAPS.md` L95 with the refusal `HoistedModuleThatHolds`: a module with neither a result nor a value input placed in a placer with a result (`module Placer(p: Electrical) -> f64 { let r1 = Resistor { r: 1k }(p, gnd); v(p) }`) is an instance under the placer's own instance, and `a_plain_module_placed_in_a_placer_with_a_result_is_p0001_by_name` becomes the read of `i(x.r1)`. Closes the other refusal of L95, `PlacementInsideBlockOfModuleThatIsNotHoisted`: a module with neither a result nor a value input placed inside a behavior block (`analog for Placer { Resistor { r: 1k }(p, gnd); }`) is an anonymous instance (§10 rule 9), and `a_plain_module_placed_inside_an_analog_block_is_p0001_by_name` becomes the read of its branch current. T516 (phase 3b) taught the hoisting an array port of nodes on a module with a result; the instance that replaces the hoisting keeps T516's tests green.
**Where**: `crates/piperine-language/src/elaboration/structure/hoist.rs`
**Depends on**: T308, T309, T516
**Requirement**: CALL-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C234 (CALL-03 AC 1): `instances::call03_ac1_m_conns_block_written_statement_bound_let` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/instances.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `refactor(lang): every placement is an instance`

---

#### T311: An anonymous instance's records carry its path

**What**: Records emitted by an instance carry its path, not its placer's.
**Where**: `crates/piperine-api/src/records/paths.rs`
**Depends on**: T310
**Requirement**: CALL-03
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] `records::an_anonymous_instance_records_under_its_own_path` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/records.rs`
**Gate**: Build; Run api-records
**Commit**: `feat(api): records under the emitting instance`

---

#### T312: Fusion is `FusionPlan`'s choice

**What**: The frame merge of `hoist.rs` becomes a choice of `FusionPlan`; no placement is refused or changes meaning because of how it is fused.
**Where**: `crates/piperine-plan/src/fusion/frames.rs`
**Depends on**: T310
**Requirement**: CALL-03
**Touches**: plan
**Executor**: Opus

**Done when**:

- [ ] C235 (CALL-03 AC 2): `fusion_plan::call03_ac2_not_refuse_change_meaning_placement_because_how` passes (`plan-circuit`)

**Tests**: unit: `crates/piperine-plan/tests/circuit/fusion_plan.rs`
**Gate**: Build; Run plan-circuit
**Commit**: `refactor(plan): fusion decides the frame merge`

---

#### T313: An operand is an argument of a call

**What**: An instance with an operand (amendment A4: what was a "value input", in a module with a result) reads the argument expression in the placer at the stage T1 gives it: the operand is elaborated in the placer, a placement inside it an instance of the placer; a param it reads stays settable; the history an operator's body keeps of an operand belongs to the operator's instance, one per instance (CALL-07 AC 3; amendment A4, A4.7: CALL-07 AC 4 and its check C431 moved to T497, where `ddt` reads a carrier). Lands the text of Part III §8.3's intro, §8.3.1, §8.3.7 to §8.3.9, §8.3.13 and §8.3.18 ("operand"; the expression is elaborated in the placer) (draft `amendment/a4-devices-and-instances.md`), held back from phase 0, less the sentences on a module with no result, which T511 landed in phase 3b, and rewords the row SM-11 of `text_decisions.tsv` (which T511 reworded first) to the sentence "An instance of an operator is named like any other" in the same commit. Every read of a result is one value; feedback whose result depends on its input within one solve or microstep is `E0353`; `core_module_call`, `core_function_call` (`types/analog/analog.rs:262-327`) go.
This task also restores the per-placement selector coverage of AS-02 AC 2 that T522 withdrew with the device form (`Gate(a, s: f64)`): a selector that reads an operand of a module with a result is judged per placement, `E0414` for a probe and the variant of the param's value otherwise.
**Where**: `crates/piperine-language/src/elaboration/structure/value_inputs.rs`
**Depends on**: T310
**Requirement**: CALL-04, CALL-07
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C236 (CALL-04 AC 1): `instances::call04_ac1_instance_has_value_input_read_argument_expression` passes (`lang-elab-structure`)
- [ ] C237 (CALL-04 AC 2): `instances::call04_ac2_placer_reads_result_instance_several_times_read` passes (`lang-elab-structure`)
- [ ] C238 (CALL-04 AC 3): `instances::call04_ac3_feedback_through_instance_has_result_depends_input` passes (`lang-elab-structure`)
- [ ] C428 (CALL-07 AC 1): `instances::call07_ac1_operator_placed_operand_elaborated_placer` passes (`lang-elab-structure`)
- [ ] C429 (CALL-07 AC 2): `operands::call07_ac2_operand_reads_param_placer_host_sets_it` passes (`api-params`)
- [ ] C430 (CALL-07 AC 3): `instances::call07_ac3_operator_body_places_ddt_idt_operand_history` passes (`lang-elab-structure`)
- [ ] `instances::an_operand_read_by_a_selector_is_judged_per_placement` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/instances.rs`, `crates/piperine-api/tests/params/operands.rs`
**Gate**: Build; Run lang-elab-structure; Run api-params
**Commit**: `refactor(lang): operands as connections`

---

#### T479: Instance multiplicity

**What**: `std/core.msl` declares `pub trait InstanceMultiplicity { fn count(self) -> f64; }`, in the prelude, and the elaborator consults it at the instance boundary by declaration identity. `M` is the product of `count` over the instance and its ancestors that implement it, judged at stage `analysis` (a param it reads stays settable). When the IR of an instance is built, every flow contribution and every noise density of the instance and of everything under it is multiplied by `M`; a flow probe of the instance's own potential branch reads the flow of one copy; what the host reads at a port is the total; a named `let` is per copy. A `count` that is not finite or not positive fails the analysis with `E0105` naming the instance. No change to the ABI, the plan or the solvers. Lands the text of Part III §8.5.3 and §8.5.5, Part II §6 rule 17, the citation of §8.5 in §14.1.6 and in the noise rule of Part VII, Part VI §21 rule 8, §22.8 and H.8 (the trait), and the line of 2026-12-11 in G.54 (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/analog/multiplicity.rs`
**Depends on**: T310
**Requirement**: INST-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C432 (INST-01 AC 1): `multiplicity::inst01_ac1_module_implements_instancemultiplicity_multiply_m_flow_noise` passes (`lang-elab-analog`)
- [ ] C433 (INST-01 AC 2): `multiplicity::inst01_ac2_instance_probes_flow_own_potential_branch_one` passes (`lang-elab-analog`)
- [ ] C434 (INST-01 AC 3): `multiplicity::inst01_ac3_host_reads_flow_port_instance_total` passes (`api-session`)
- [ ] C436 (INST-01 AC 5): `multiplicity::inst01_ac5_count_reads_param_host_sets_next_analysis` passes (`api-params`)
- [ ] C437 (INST-01 AC 6): `multiplicity::inst01_ac6_count_not_finite_positive_run_e0105` passes (`api-analyses`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/multiplicity.rs`, `crates/piperine-api/tests/session/multiplicity.rs`
**Gate**: Build; Run lang-elab-analog; Run api-session; Run api-params; Run api-analyses
**Commit**: `feat(lang): instance multiplicity applied at elaboration`

---

#### T480: Count `M` against `M` instances

**What**: A design run with one instance of count `M` and again with `M` instances of count 1 on the same nodes agrees in node potentials, port flows and output noise within `ToleranceContract`, in `op`, `ac`, a transient and `noise`, for a resistor, a capacitor, a diode-like nonlinear branch and a potential branch.
**Where**: `crates/piperine-parity/tests/source_behavior/multiplicity.rs`
**Depends on**: T479
**Requirement**: INST-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C435 (INST-01 AC 4): `multiplicity::inst01_ac4_count_m_against_m_instances_agree` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/multiplicity.rs`
**Gate**: Build; Run parity-behavior
**Commit**: `test(parity): count m against m instances`

---

### Phase 7b: Anonymous names and the `const` choice

#### T314: A `const` choice elaborates one arm

**What**: An `if`/`match` whose arm makes structure with a `const` condition elaborates the arm taken: the others are type-checked, make no instance, declare no item, run no reaction (`if N > 2 { ddt(x) } else { 0.0 }` at `N = 1` holds no `ddt`); a later condition or `for` range at the statement level of a body or `digital` block is `E0340`.
**Where**: `crates/piperine-language/src/elaboration/structure/choices.rs`
**Depends on**: T310
**Requirement**: EVAL-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C168 (EVAL-06 AC 1): `choices::eval06_ac1_match_whose_arm_makes_structure_has_const` passes (`lang-elab-structure`)
- [ ] C169 (EVAL-06 AC 2): `choices::eval06_ac2_let_y_n_2_ddt_x_else` passes (`lang-elab-structure`)
- [ ] C170 (EVAL-06 AC 3): `choices::eval06_ac3_condition_range_statement_level_module_body_digital` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/choices.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): a const choice elaborates one arm`

---

#### T315: `<module>#[<k>]`

**What**: `InstancePathComponent::Anonymous { module, ordinal, loops }`: `k` the 0-based position as written among anonymous placements of that last-segment name, the body first then behavior blocks in file order; `a::Filter(x)` and `b::Filter(x)` are `Filter#[0]` and `Filter#[1]`; `idt[0]` and `idt#[0]` differ; `format!("{name}${earlier}")` goes.
**Where**: `crates/piperine-language/src/elaboration/structure/anonymous.rs`
**Depends on**: T310
**Requirement**: GEN-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C302 (GEN-03 AC 1): `anonymous::gen03_ac1_placement_has_no_let_own_path_component` passes (`lang-elab-structure`)
- [ ] C381 (edge case 5): `anonymous::edge5_module_holds_two_anonymous_placements_filter_x` passes (`lang-elab-structure`)
- [ ] C382 (edge case 6): `anonymous::edge6_body_holds_let_idt_under_anonymous_idt` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/anonymous.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): anonymous instances by written position`

---

#### T316: A head that is no path; loop indexes

**What**: For `mk()(x)` the name is the module its one leaf resolves to (D-4); an unrolled loop appends its index, outermost first (`idt#[0][1]`).
**Where**: `crates/piperine-language/src/elaboration/structure/anonymous_heads.rs`
**Depends on**: T315
**Requirement**: GEN-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C303 (GEN-03 AC 2): `anonymous::gen03_ac2_head_anonymous_placement_no_path_mk_x` passes (`lang-elab-structure`)
- [ ] C304 (GEN-03 AC 3): `anonymous::gen03_ac3_enclosing_loop_unrolled_component_append_index_outermost` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/anonymous.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): names of computed heads and loops`

---

#### T317: A pruned placement leaves a gap

**What**: A placement pruned by T314 keeps its `k` as a gap; the host naming it gets `E0801`.
**Where**: `crates/piperine-api/src/session/paths.rs`
**Depends on**: T315, T314
**Requirement**: GEN-03
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C305 (GEN-03 AC 4): `anonymous_paths::gen03_ac4_placement_pruned_eval_06_k_stay_gap` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/anonymous_paths.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(api): e0801 for a pruned anonymous instance`

---

#### T318: `run` hides anonymous instances

**What**: `run`'s default table hides the items of anonymous instances.
**Where**: `crates/piperine-cli/src/run.rs`
**Depends on**: T315
**Requirement**: GEN-03
**Touches**: host (cli)
**Executor**: Sonnet

**Done when**:

- [ ] C306 (GEN-03 AC 5): `run::gen03_ac5_run_prints_default_table_hide_items_anonymous` passes (`cli-commands`)

**Tests**: integration: `crates/piperine-cli/tests/commands/run.rs`
**Gate**: Build; Run cli-commands
**Commit**: `feat(cli): the default table hides anonymous instances`

---

#### T319: Re-pin the `$` paths once

**What**: Every golden, `--print` path and test with `<module>$<k>`, and the H4 paths of phase 1 through an anonymous instance, re-pinned to `#[k]` (R-7).
**Where**: `tests/e2e/twins/delay_tline.stdout`
**Depends on**: T316, T311
**Requirement**: GEN-03, COMPAT-01
**Touches**: front end
**Rework**: re-pin of goldens (design, "Rework")
**Executor**: Sonnet

**Done when**:

- [ ] `cargo test -p piperine-cli --test twins` passes
- [ ] `operating_point_lets::*` pass (`api-session`)

**Tests**: the goldens' targets
**Gate**: Build; Run api-session
**Commit**: `test: re-pin anonymous instance paths`

---

#### T320: The Book's `$` paths

**What**: Edit the listings that print `$` paths so the `book` target stays green (R-14).
**Where**: `docs/book/content.html`
**Depends on**: T319
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `inventory_guard::*` pass (`book`)
- [ ] `cargo test -p piperine --test book` passes

**Tests**: the Book: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): anonymous instance paths`

---

### Phase 7c: Templates, aliases, generated arrays, reach

#### T321: A template is a module with some params bound

**What**: `X { p: v }` with `X` a module, an alias or a template value is a template applied again; `X(conns) { block }` means `X { block }(conns)` (`E0361` retired); generic arguments on a non-generic alias or module, or a mismatch, are `E0187`.
**Where**: `crates/piperine-language/src/elaboration/structure/templates.rs`
**Depends on**: T310
**Requirement**: CALL-05, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C239 (CALL-05 AC 1): `templates::call05_ac1_x_p_v_written_x_module_alias` passes (`lang-elab-structure`)
- [ ] C241 (CALL-05 AC 3): `templates::call05_ac3_generic_arguments_written_alias_module_no_generic` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/templates.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): templates applied again`

---

#### T322: `impl` and attributes on an alias

**What**: An `impl` or an attribute on an `alias` is accepted as on a module.
**Where**: `crates/piperine-language/src/pom/aliases.rs`
**Depends on**: T321
**Requirement**: CALL-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C240 (CALL-05 AC 2): `alias::call05_ac2_impl_attribute_written_alias_accept_module` passes (`lang-types-modules`)

**Tests**: unit: `crates/piperine-language/tests/types_modules/alias.rs`
**Gate**: Build; Run lang-types-modules
**Commit**: `feat(lang): impl on an alias`

---

#### T323: An alias is checked where it is declared

**What**: An alias's block is checked under its generics where it is declared, used or not; a target that is an intrinsic module, a function, a type or a nature is `E0380`; the POM stores only the alias's own bindings and the chain is a derived walk.
**Where**: `crates/piperine-language/src/types/module/aliases.rs`
**Depends on**: T322
**Requirement**: CALL-05
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C242 (CALL-05 AC 4): `alias::call05_ac4_alias_declared_check_block_where_declared_under` passes (`lang-types-modules`)
- [ ] C243 (CALL-05 AC 5): `alias::call05_ac5_target_alias_intrinsic_module_function_type_nature` passes (`lang-types-modules`)
- [ ] C244 (CALL-05 AC 6): `alias::call05_ac6_store_pom_only_bindings_alias_wrote_chain` passes (`lang-pom`)

**Tests**: unit: `types_modules/alias.rs`, `pom/alias.rs`
**Gate**: Build; Run lang-types-modules; Run lang-pom
**Commit**: `feat(lang): aliases checked at their declaration`

---

#### T324: Generated items form arrays

**What**: An item under a generation `for` declares an array keyed by iteration (`m.q[1]`); an inner `if` keeps the elements of its iterations; a gap or out-of-range read with a known index is `E0342`, with a run-time index `E0105`; a read of `m.q[0]` of an empty array is `E0342`.
**Where**: `crates/piperine-language/src/elaboration/structure/generated_arrays.rs`
**Depends on**: T314
**Requirement**: GEN-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C296 (GEN-01 AC 1): `generation::gen01_ac1_item_declared_under_generation_declare_array_keyed` passes (`lang-elab-structure`)
- [ ] C297 (GEN-01 AC 2): `generation::gen01_ac2_inner_elaborates_item_some_iterations_only_array` passes (`lang-elab-structure`)
- [ ] C298 (GEN-01 AC 3): `generation::gen01_ac3_element_was_not_elaborated_index_out_range` passes (`lang-elab-structure`)
- [ ] C380 (edge case 4): `generation::edge4_generated_array_has_no_element_k_0` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/generation.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): generated items as arrays`

---

#### T325: One reach rule

**What**: A path `a.b[i].c` through named or generated instances resolves to any `pub` item (`v(r.h.n)`); not `pub` `E0343`, no item `E0161`; the host reaches every item of the metadata, and `piperine info` and `Session::metadata` list the public items and the sites of §21's table (the rest of GAPS H4).
**Where**: `crates/piperine-language/src/elaboration/structure/reach.rs`
**Depends on**: T324
**Requirement**: GEN-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C299 (GEN-02 AC 1): `nested_reach::gen02_ac1_path_b_i_c_goes_through_named` passes (`lang-elab-structure`)
- [ ] C300 (GEN-02 AC 2): `nested_reach::gen02_ac2_path_names_item_not_pub_report_e0343` passes (`lang-elab-structure`)
- [ ] C301 (GEN-02 AC 3): `metadata::gen02_ac3_let_host_reach_item_metadata_pub_not` passes (`api-session`)

**Tests**: integration: `elab_structure/nested_reach.rs`, `api/tests/session/metadata.rs`
**Gate**: Build; Run lang-elab-structure; Run api-session
**Commit**: `feat(lang): one reach rule`

---

#### T326: The `Structure` family

**What**: Empty the 41 `Structure` rows: templates, generation, initial values and params, const arguments, instances, under `ddx` and recursion; refusals `E0126`, `E0180`, `E0210`, `E0311`, `E0314`, `E0342`, `E0353`; the no-body cases re-owned.
**Where**: `crates/piperine-language/src/refusal/structure_forms.rs`
**Depends on**: T325, T323, T313, T312
**Requirement**: REF-07
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C321 (REF-07 AC 1): `structure_forms::ref07_ac1_row_structure_family_names_template_array_generated` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/structure_forms.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `feat(lang): structure refusals run or have their codes`

---

#### T481: The behavioural sources also take a closure; the sensing sources

**What**: T519 (phase 3b) declared the behavioural sources with `controls: [Electrical; V]` and `value: F`, `F: Fn([Electrical; V], BehavioralEnvironment) -> f64`, and bound a module with a result to `value`. That work moved there by the orchestrator's ruling of 2026-12-12, with the twins, C394, C423 and §8.4's example of a device that takes a thing with memory. Once closures are param values (T476 to T478), this task adds what still needs them:
- `value:` also takes a closure. `BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * v(a, b) }` infers `V = 2` and types the closure's parameters from the bound.
- `SensingBehavioralVoltageSource` and `SensingBehavioralCurrentSource` take `sense_p` and `sense_n`, each sensing branch a short the device owns. Their closure reads `i(sp, sn)` in the callee, which a law module cannot do (§6 rules 3 and 13).

SM-10's device fixture, which T522 pinned as `E0324`, returns in the sensing form with its closed-form values. A closure that calls `ddt` of a control net needs no module, and T500 proves it against ngspice once `ddt` reads a carrier (SM-19 AC 5). The Book's listing with a `B` source, if any, is edited (R-14), and Appendix I is regenerated. Lands the text of §22.13 rule 14 (a device takes an expression as a closure param over its control ports, with a sensing module where it reads currents) and of Appendix I.5's sensing sources (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
This task also pins `BehavioralEnvironment.temper`, `.time` and `.hertz`, which no twin reads today, against ngspice: a law that reads each, and whether `temper` is the circuit or the instance temperature (read from ngspice's `asrcload.c`, not assumed).
**Where**: `crates/piperine-language/std/spice/source/behavioral.msl`
**Depends on**: T321, T478, T519
**Requirement**: SM-19
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C391 (SM-19 AC 1): `library::sm19_ac1_declare_behavioral_sources_controls_param_value_f` passes (`lang-std`)
- [ ] C392 (SM-19 AC 2): `behavioral_sources::sm19_ac2_sensing_source_closure_reads_i_sp_sn` passes (`parity-behavior`)
- [ ] C393 (SM-19 AC 3): `behavioral_sources::sm19_ac3_closure_over_two_controls_infer_v_2` passes (`parity-behavior`)
- [ ] `spice::skeleton::appendix_i_is_fresh` passes (`lang-std`)
- [ ] `behavioral_sources::sm19_ac4_environment_time_temper_hertz_match_ngspice` passes (`parity-behavior`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`; parity: `crates/piperine-parity/tests/source_behavior/behavioral_sources.rs`
**Gate**: Build; Run lang-std; Run parity-behavior; Run book
**Commit**: `feat(std): the behavioural sources take a closure`

---

#### T483: `std::spice` adopts `InstanceMultiplicity`

**What**: `std/spice/multiplicity.msl` declares `parallel_count(m: f64?)`; `Bjt`, `Capacitor`, `SemiconductorCapacitor`, `VoltageControlledCurrentSource`, `CurrentSource` and the resistors implement `InstanceMultiplicity` and lose their `multiplier` factors, each only if its twin at `m = 3` stays inside `ToleranceContract`, which is not edited; a device that fails keeps ngspice's rule by hand and its row of §22.13 rule 11 says why. `Diode`, the MOSFETs, the inductors, the behavioural sources and `CurrentControlledCurrentSource` do not adopt it, each with its row. At `m = 1` no number moves. A named `let` a parity test pins at `m` other than 1 keeps its total by a `let` that multiplies; the row of `compat_ledger.tsv` gets its test. Appendix I is regenerated. Lands the text of §22.13 rules 10 and 11 (the adoption table) and of Appendix I's `std::spice::multiplicity` (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/spice/multiplicity.msl`
**Depends on**: T480, T481
**Requirement**: SM-22
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C401 (SM-22 AC 1): `spice::sm22_ac1_adopting_device_run_m_3_matches_ngspice` passes (`parity-twins`)
- [ ] C402 (SM-22 AC 2): `library::sm22_ac2_device_without_instancemultiplicity_has_row_reason` passes (`lang-std`)
- [ ] C403 (SM-22 AC 3): `spice::sm22_ac3_parity_suite_m_1_adoption_no_number` passes (`parity-twins`)
- [ ] `spice::skeleton::appendix_i_is_fresh` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`; parity: the twins at `m = 3` and at `m = 1`
**Gate**: Build; Run parity-twins; Run lang-std
**Commit**: `feat(std): std::spice adopts instance multiplicity`

---

#### T484: The word "operand" across the spec

**What**: By the orchestrator's ruling of 2026-12-12, the check `E0324`, its fixtures and checks C425 to C427 moved to phase 3b (T520 to T522). So did the text of §8's `port` production, §8.1's intro and table, §8.1.4, the row `E0324`, and the sentences of §8.3 on a module with no result (T511). This task lands the rest of the text of the draft `amendment/a4-devices-and-instances.md`, held back from phase 0:
- §8.1.5: direction on a `Discrete<V>` nature, written by capability after sub-phase 4c.
- the word "operand" in §8.1.7 to §8.1.25.
- §8.1.14 (`E0811`).
- Part I §3 rule 13 and §3.3.
- Part IV §11 rules 3, 5 and 13; §14's table and rule 5; §14.4.6; §14.8.
- Appendix B.2.1 row 20.
- "operand" in every other sentence of `docs/spec/` and `docs/abi/` that says "value input", with §8.5.7, the row `E0370`, §23.1 rule 1 and the row `E0811` (11.41), so that neither holds "value input" after it.
- the Appendix G entry on why no type for a continuous value was added.

A row of `text_decisions.tsv` forbids "value input" in each file it rewrites.
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T313, T522
**Requirement**: CALL-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [x] `text_decisions::text01_ac1_feature_merges_docs_spec_state_text_decisions` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the spec guards: `crates/piperine-language/tests/spec_structure/`
**Gate**: Build; Run lang-spec; Run guards-documentation
**Commit**: `docs(spec): operand replaces value input`

---

#### T327: Close phase 7: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-7.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T326, T320, T318, T317, T483, T484
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 7 of spec-closure pinned`

---

#### T608: The template of a row 8 value is judged by the checker

**What**: `let t = Leaf { gain: X }; t(p)`: the block of a template held in a `let` and called is a position of row 8, and the checker does not judge it (the 5b verification, F7); a value later than `param` there is `E0321`.
**Where**: `crates/piperine-language/src/types/`
**Depends on**: T321
**Requirement**: POS-02
**Touches**: front end
**Owner**: front end: checker lane of 7c
**Executor**: Sonnet

**Done when**:

- [ ] `positions::param_rows::a_template_held_in_a_let_has_its_block_judged` passes: `X` a probe is `E0321` (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a held template's block is a position of row 8`

---

### Phase 7d: A4: a past belongs to a carrier

#### T488: An explicit node has no unknown

**What**: Elaboration finds the explicit nodes of a body: a signal-flow node with one potential contribution that does not depend on the node's own potential within the solve (the dependence test of §8.3.5 that `E0353` uses; `last_accepted` breaks the dependence), read by its own module only. A read of its potential is the defining expression, substituted with its partials; the node gets no unknown and no row; a node that reads itself, and a node connected to an instance compiled apart, keep the unknown they have on `main`. With the forms of `main` (`ddt(potential(q))`) the IR of a body written over a signal equals the IR of the body written over the expression. Lands the text of Part II §6's rule of the explicit node (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/analog/explicit_nodes.rs`
**Depends on**: T327, T487
**Requirement**: HIST-02
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C444 (HIST-02 AC 1): `explicit_nodes::hist02_ac1_signal_flow_node_explicit_no_unknown` passes (`lang-elab-analog`)
- [ ] C445 (HIST-02 AC 2): `explicit_nodes::hist02_ac2_defined_last_accepted_itself_explicit` passes (`lang-elab-analog`)
- [ ] `explicit_nodes::a_signal_read_through_its_probe_lowers_to_the_term_of_its_expression` passes (`lang-elab-analog`)
- [ ] `explicit_nodes::a_node_connected_to_an_instance_compiled_apart_keeps_its_unknown` passes (`lang-elab-analog`)

**Tests**: integration: `crates/piperine-language/tests/elab_analog/explicit_nodes.rs`
**Gate**: Build; Run lang-elab-analog; Run parity-behavior; Run parity-twins
**Commit**: `feat(lang): an explicit node has no unknown`

---
#### T489: The host reads an explicit node

**What**: `Session` reads an explicit node by the path of its signal, at the accepted solution, as it reads a named `let` (SM-03); `info` lists it as a signal and not as an unknown; a probe of it in a record and in `run`'s default table reads the same value. The count of unknowns a report prints moves for a design that has one, and the row of `compat_ledger.tsv` for that gets its test.
**Where**: `crates/piperine-api/src/session/observables.rs`
**Depends on**: T488
**Requirement**: HIST-02
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C447 (HIST-02 AC 4): `explicit_nodes::hist02_ac4_host_names_explicit_node_reads_value` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/explicit_nodes.rs`
**Gate**: Build; Run api-session; Run lang-spec
**Commit**: `feat(api): the host reads an explicit node`

---
#### T490: `std::analog`: `Charge`, `Flux`, `Tracked`, and the operators over signals

**What**: `std/analog.msl` gains the quantities `Coulomb` and `Weber`, the signal-flow natures `Charge`, `Flux` and `Tracked` (impls of `Potential<Coulomb>`, `Potential<Weber>`, `Potential<Value>`; no `Flow`) and the probes `charge` and `flux`. Inside `std`, every operand of `ddt`, `delay`, `cross` and `limit` that is an expression becomes a signal read through its probe (`slew` binds its operand to `signal xin: Tracked` and reads `ddt(potential(xin))`; `above`, `absdelta` and `last_crossing` likewise), a spelling that is legal before and after T497. `idt`, `idtmod`, `slew`, `transition`, the `laplace_*` and the `zi_*` keep their operands and their results; no number of a test of `std` moves. Lands the text of Part VII §22.2's natures and probes (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/analog.msl`
**Depends on**: T488
**Requirement**: HIST-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C449 (HIST-02 AC 6): `library::hist02_ac6_declare_charge_flux_tracked_operators_keep_operands` passes (`lang-std`)
- [ ] every target that runs an operator of `std::analog` passes with its assertions unchanged

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`; every target that runs `idt`, `slew`, `transition`, a filter or `above`
**Gate**: Build; Run lang-std; Run lang-elab-analog; Run parity-behavior; Run book
**Commit**: `feat(std): charge, flux and tracked signals`

---
#### T491: `std::spice`: charges, fluxes and limited junctions are signals

**What**: `std/spice/passive/capacitor.msl` and `inductor.msl` write the charge and the flux as signals (`signal q: Charge; charge(q) +> ..; i(p, n) +> ddt(charge(q));`), and every `limit` of `std::spice` whose operand is an expression reads a `Tracked` signal that carries it (the junction voltages of the diode, the BJT and the MOSFET; six sites on `main` 620d86fa5). The spelling keeps the probe until T497 and T498 drop it. Each signal is explicit, so no device gains an unknown; Appendix I is regenerated. No twin moves and no tolerance is touched.
**Where**: `crates/piperine-language/std/spice/passive/capacitor.msl`
**Depends on**: T490
**Requirement**: HIST-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `explicit_nodes::the_devices_of_std_spice_gain_no_unknown` passes (`lang-std`)
- [ ] every twin passes with its numbers unchanged (`parity-twins`)
- [ ] `spice::skeleton::appendix_i_is_fresh` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/library.rs`; parity: every twin
**Gate**: Build; Run lang-std; Run parity-twins; Run parity-behavior
**Commit**: `refactor(std): spice charges and limits over signals`

---
#### T492: The history operators over signals: the front end's tests and fixtures

**What**: In the tests and fixtures of `piperine-language`, `piperine-language-fixtures`, `piperine-ir-fixtures`, `piperine-ir`, `piperine-plan` and `piperine-transpile`, every operand of `ddt`, `delay`, `convolve`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` that is an expression becomes a signal of `Charge`, `Flux`, `Tracked` or the nature the fixture already declares, with one contribution, read through its probe (`ddt(charge(q))`, `cross(potential(over))`); an operand that is already one probe is left as it is. The spelling is legal before and after T497 and T498, which drop the probe. A test whose subject is the old form itself (an operand under an `if`, a closure in a `convolve` input, `ddx` through a `limit`) keeps its assertion and states it of the signal's contribution. No assertion is weakened and no expected number moves; one commit per directory is allowed inside this task's branch. The rows of `compat_ledger.tsv` for `ddt`, `delay`, `convolve`, `cross` and `limit` of an expression name the census this task takes: the sites by directory, before and after.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T490
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] every target that holds a rewritten site passes with its assertions unchanged

**Tests**: the compatibility guard; every target the rewrite touches
**Gate**: Build; Run lang-spec; Run lang-msl; Run lang-pom; Run lang-types-analog; Run lang-elab-analog; Run lang-elab-digital; Run lang-elab-structure; Run ir-model; Run transpile-analog
**Commit**: `refactor(tests): history operators over signals, front end`

---
#### T493: The history operators over signals: parity, the host, the root tests, the examples

**What**: In the tests of `piperine-parity`, `piperine-api`, `piperine-cli`, `piperine-solver`, the root `tests/` (the Book's modules excepted, T495) and `examples/`, the buck sources included, every operand of `ddt`, `delay`, `convolve`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` that is an expression becomes a signal of `Charge`, `Flux`, `Tracked` or the nature the fixture already declares, with one contribution, read through its probe (`ddt(charge(q))`, `cross(potential(over))`); an operand that is already one probe is left as it is. The spelling is legal before and after T497 and T498, which drop the probe. A test whose subject is the old form itself (an operand under an `if`, a closure in a `convolve` input, `ddx` through a `limit`) keeps its assertion and states it of the signal's contribution. No assertion is weakened and no expected number moves; one commit per directory is allowed inside this task's branch. The buck targets are built by their `--no-run` lines and run by name once.
**Where**: `crates/piperine-parity/tests/source_behavior/operands.rs`
**Depends on**: T490
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] every target that holds a rewritten site passes with its assertions unchanged
- [ ] the `--no-run` lines of `examples/buck/README.md` build

**Tests**: every target the rewrite touches; parity under `ToleranceContract`
**Gate**: Build; Run parity-behavior; Run parity-values; Run parity-twins; Run api-session; Run api-analyses; Run cli-commands
**Commit**: `refactor(tests): history operators over signals, parity and host`

---
#### T494: The history operators over signals: the examples of `docs/spec` and `docs/pom`

**What**: In the examples of `docs/spec/` and `docs/pom/` and in the galleries, every operand of `ddt`, `delay`, `convolve`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` that is an expression becomes a signal of `Charge`, `Flux`, `Tracked` or the nature the fixture already declares, with one contribution, read through its probe (`ddt(charge(q))`, `cross(potential(over))`); an operand that is already one probe is left as it is. The spelling is legal before and after T497 and T498, which drop the probe. A test whose subject is the old form itself (an operand under an `if`, a closure in a `convolve` input, `ddx` through a `limit`) keeps its assertion and states it of the signal's contribution. No assertion is weakened and no expected number moves; one commit per directory is allowed inside this task's branch. Only examples change here: the normative sentences are landed by T497 and T498 from section 14 of the draft. The spec corpus still runs every complete example.
**Where**: `docs/spec/part_iv_behavior.md`
**Depends on**: T490
**Requirement**: COMPAT-01, TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] every complete example of `docs/spec/` runs (`lang-spec`)
- [ ] `documentation` passes (`guards-documentation`)

**Tests**: the spec corpus; the documentation guards
**Gate**: Build; Run lang-spec; Run guards-documentation
**Commit**: `docs(spec): history operators over signals in the examples`

---
#### T495: The history operators over signals: the Book's listings

**What**: In the Book's listings (about 80 sites: `ddt` 32, `cross` and `above` 34, `convolve` 9, `delay` 3, `limit` 2), every operand of `ddt`, `delay`, `convolve`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` that is an expression becomes a signal of `Charge`, `Flux`, `Tracked` or the nature the fixture already declares, with one contribution, read through its probe (`ddt(charge(q))`, `cross(potential(over))`); an operand that is already one probe is left as it is. The spelling is legal before and after T497 and T498, which drop the probe. A test whose subject is the old form itself (an operand under an `if`, a closure in a `convolve` input, `ddx` through a `limit`) keeps its assertion and states it of the signal's contribution. No assertion is weakened and no expected number moves; one commit per directory is allowed inside this task's branch. Each listing keeps its test of `tests/book/` and its row of `inventory.tsv` (R-14: a listing that uses a form a phase removes is edited in that phase). The prose that teaches the rule is T485, in phase 11, under the Book review gate of T451.
**Where**: `docs/book/content.html`
**Depends on**: T490
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Fable

**Done when**:

- [ ] every listing of the Book runs with its numbers unchanged (`book`)
- [ ] `inventory_guard` passes (`book`)

**Tests**: the Book: `tests/book/**`
**Gate**: Build; Run book
**Commit**: `docs(book): history operators over signals in the listings`

---
#### T496: The rate of a term, read at an accepted point

**What**: Verify, with a hand-written device of `piperine-device-fixtures`, whether a reaction can read the time derivative the analog solver holds for a `TIME_DERIVATIVE` term at the accepted point where its event fired (ABI §6, the table of `term_operator`; Annex C, the term histories; Annex D, the solver phases). Record the finding in `compat/phase-7.md`. If the read is missing, add it: a runtime area the solver writes at acceptance and a reaction may read, specified in ABI §6 and Annex C in the same commit, validated like the other areas, restored with the checkpoint at a rejected step and never written by an internal TR stage (as D-19 for `last_accepted`). If the read exists, the test pins it and `docs/abi/` does not change.
**Where**: `docs/abi/part_ii_tables.md`
**Depends on**: T488
**Requirement**: HIST-02
**Touches**: ABI, SOLVER (analog)
**Executor**: Opus

**Done when**:

- [ ] `contract::a_reaction_reads_the_rate_of_a_term_at_the_accepted_point` passes (`abi-contract`)
- [ ] `term_rates::a_rejected_step_and_a_tr_stage_leave_the_rate_of_the_accepted_point` passes (`solver-transient`)
- [ ] `documentation` passes (`guards-documentation`)

**Tests**: unit: `crates/piperine-abi/tests/contract/*.rs`; integration: `crates/piperine-solver/tests/transient/term_rates.rs`
**Gate**: Build; Run abi-contract; Run abi-thunks; Run solver-transient; Run guards-documentation
**Commit**: `feat(abi): the rate of a term read at an accepted point`

---
#### T497: `ddt`, `delay`, `convolve` and `last_accepted` are functions over a carrier

**What**: One commit, because the two declarations cannot stand together. `std/core.msl` declares `ddt<N: Continuous>(a: N, b: N?)`, `delay`, `convolve` and `last_accepted` as intrinsic functions over a carrier, in place of the four intrinsic modules; `ddt` loses `abstol`. The checker types them as it types `potential` (an `f64` in the place of the carrier is `E0187`, the help naming the signal that replaces the expression); they place nothing, so T1 admits them where it admits a probe, in a `fn` and a closure too. Elaboration lowers each to the term it lowers to on `main`, of the potential of the branch or of the defining expression of an explicit node (T488), one history per node; `state_tolerance` is the `ABSTOL` of the node's nature; the anonymous instances and the `#[k]` paths of the four leave the instance list. In the same commit every site of the repository drops its probe by one mechanical rewrite (`ddt(charge(q))` becomes `ddt(q)`, `ddt(v(a, b))` becomes `ddt(a, b)`), the nine sites that pass a tolerance move it to a nature, and the fixtures of phase 2c are re-pinned to the function (T97, T101, T103, T105). Lands the text of Part II §5.3, Part IV §14 table, §14.5, §14.6, §14.14, §14.15, Part VII §22.8 and B.2.1 (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/std/core.msl`
**Depends on**: T491, T492, T493, T494, T495
**Requirement**: HIST-01, HIST-02, SM-18, CALL-07
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C438 (HIST-01 AC 1): `library::hist01_ac1_declare_ddt_delay_last_accepted_convolve_functions_over_carrier` passes (`lang-std`)
- [ ] C439 (HIST-01 AC 2): `history::hist01_ac2_f64_expression_place_carrier_e0187` passes (`lang-types-analog`)
- [ ] C440 (HIST-01 AC 3): `history::hist01_ac3_fn_closure_receives_carrier_calls_ddt` passes (`lang-elab-analog`)
- [ ] C441 (HIST-01 AC 4): `history::hist01_ac4_two_reads_ddt_q_one_history` passes (`lang-elab-analog`)
- [ ] C442 (HIST-01 AC 5): `history::hist01_ac5_truncation_abstol_nature_no_tolerance_argument` passes (`lang-elab-analog`)
- [ ] C446 (HIST-02 AC 3): `explicit_nodes::hist02_ac3_signal_ddt_ir_equals_ddt_expression_main` passes (`lang-elab-analog`)
- [ ] C33 (SM-18 AC 1): `library::sm18_ac1_declare_std_core_function_last_accepted_over_carrier` passes (`lang-std`)
- [ ] C39 (SM-18 AC 7): `analog::sm18_ac7_last_accepted_f64_e0187_fn_closure_over_carrier` passes (`lang-types-analog`)
- [ ] C431 (CALL-07 AC 4): `operands::call07_ac4_idt_any_f64_expression_ddt_branch_net_derivative` passes (`parity-behavior`)
- [ ] no site of `ddt`, `delay`, `convolve` or `last_accepted` in the repository takes an expression: `history::no_site_takes_an_expression` passes (`lang-spec`)
- [ ] every twin passes with its numbers unchanged (`parity-twins`)

**Tests**: integration: `crates/piperine-language/tests/{std/library.rs,types_analog/history.rs,elab_analog/history.rs,elab_analog/explicit_nodes.rs}`; parity: `crates/piperine-parity/tests/source_behavior/operands.rs`, every twin
**Gate**: Build; Run lang-std; Run lang-types-analog; Run lang-elab-analog; Run lang-elab-structure; Run lang-spec; Run parity-behavior; Run parity-twins; Run api-session; Run book
**Commit**: `feat(lang): ddt and its kin read a carrier`

---
#### T498: `cross`, `above`, `absdelta`, `last_crossing` and `limit` read a carrier

**What**: The second family, in one commit for the same reason as T497. `std/core.msl` declares `cross<N: Continuous>(a: N, b: N?, ttol, etol) -> Event` and `limit` over a carrier as intrinsic functions; `std/analog.msl` gives `above`, `absdelta` and `last_crossing` a carrier for their first parameter. Elaboration lowers `cross` and `limit` to the crossing and the limit of `main`, of the potential of the branch or of the defining expression of an explicit node, so `on cross(inp, inn)` is the crossing of `cross(v(inp) - v(inn))`. A `cross` is read where an edge of a discrete carrier is read, and refused with the code `rise()` gets where it is not. Every site drops its probe (`cross(potential(over))` becomes `cross(over)`, `cross(v(inp) - v(inn))` already rewritten becomes `cross(inp, inn)`, `limit(potential(vbe), pnjlim)` becomes `limit(vbe, pnjlim)`). The default `etol` of CORE-05 AC 1 then reads the `ABSTOL` of the carrier's nature (T413 to T415 land it in phase 10). Lands the text of Part IV §13, §14.7, §14.9, §18 and Part VII §22.2 (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/types/analog/history.rs`
**Depends on**: T497
**Requirement**: HIST-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C443 (HIST-01 AC 6): `history::hist01_ac6_cross_limit_over_carrier_ir_equals_main` passes (`lang-elab-analog`)
- [ ] no site of `cross`, `above`, `absdelta`, `last_crossing` or `limit` in the repository takes an expression: `history::no_event_or_limit_site_takes_an_expression` passes (`lang-spec`)
- [ ] every twin passes with its numbers unchanged (`parity-twins`)

**Tests**: integration: `crates/piperine-language/tests/{types_analog/history.rs,elab_analog/history.rs}`; every twin
**Gate**: Build; Run lang-std; Run lang-types-analog; Run lang-elab-analog; Run lang-elab-digital; Run lang-spec; Run parity-behavior; Run parity-twins; Run book
**Commit**: `feat(lang): cross and limit read a carrier`

---
#### T499: A reaction reads `ddt(q)`

**What**: A reaction body, a guard and the value of a commit may read `ddt` of a carrier: the derivative at the instant the event fired, through the read T496 pinned or added. From source: a module with `signal q: Charge`, a `cross` that fires in the middle of a ramp, and a reaction that commits `ddt(q)` to a `Bit<f64>`; the committed value equals the closed form of the slope, at an accepted point after a rejected step too. Lands the text of Part IV §12 on the reads of a reaction (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/elaboration/digital/reaction_reads.rs`
**Depends on**: T496, T498
**Requirement**: HIST-02
**Touches**: front end; TRANSPILER
**Executor**: Opus

**Done when**:

- [ ] C448 (HIST-02 AC 5): `reactions::hist02_ac5_reaction_reads_ddt_q_instant_event` passes (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/reactions.rs`
**Gate**: Build; Run lang-elab-digital; Run transpile-digital; Run parity-behavior
**Commit**: `feat(lang): a reaction reads ddt of a carrier`

---
#### T500: The Meyer charge and the `ddt` of a `B` source, in the final form

**What**: Parity in the final form. The Meyer cell of T106 is written with `signal qgs: Charge`, `signal cgs: Tracked`, `last_accepted(qgs)`, `last_accepted(g, s)` and `last_accepted(cgs)`, six signals for the three pairs and no unknown, and matches ngspice as before (C40 stays with T106; this task keeps it green). A behavioural source whose closure calls `ddt` of a control net (`|[a], _| 1n * ddt(a)`) matches ngspice's `B` source with `ddt(v(a))`, and the design holds no instance for the `ddt`.
**Where**: `crates/piperine-parity/tests/source_behavior/behavioral_sources.rs`
**Depends on**: T498
**Requirement**: SM-19, SM-18
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Sonnet

**Done when**:

- [ ] C450 (SM-19 AC 5): `behavioral_sources::sm19_ac5_closure_calls_ddt_control_net_matches_ngspice` passes (`parity-behavior`)
- [ ] `last_accepted::sm18_ac8_mos1_s_meyer_charge_written_q_q` passes with its numbers unchanged (`parity-behavior`)

**Tests**: parity: `crates/piperine-parity/tests/source_behavior/{behavioral_sources,last_accepted}.rs`
**Gate**: Build; Run parity-behavior; Run parity-twins
**Commit**: `test(parity): meyer and a b-source ddt over carriers`

---
#### T501: Close sub-phase 7d: what changed is what was listed

**What**: Run every target the sub-phase touched; each test whose outcome changed against the census of T492 is a row of `compat/phase-7.md` and of `compat_ledger.tsv` with its pinning test: the six refused forms, the explicit node that is no unknown, the functions over a carrier in a `fn` and a closure. The refusal rows that named `E0350` for one of the nine are gone or re-coded, `unswept_count.txt` is re-pinned, and `LanguageItem::PATHS` holds the nine as functions.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T489, T499, T500
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): sub-phase 7d of spec-closure pinned`

---
### Phase 8a: Phase 8 opens; who drives (T2)

#### T328: Phase 8 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-8.md`
**Depends on**: T327, T501
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] compat/phase-8.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 8 census`

---

#### T329: Phase 8's sections of `part_i_values.md`

**What**: Move from the reviewed amendment into `docs/spec/part_i_values.md` the sections phase 8 implements: §3.3.4. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_i_values.md`
**Depends on**: T328
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 8 of spec-closure in part i values`

---

#### T330: Phase 8's sections of `part_ii_carriers.md`

**What**: Move from the reviewed amendment into `docs/spec/part_ii_carriers.md` the sections phase 8 implements: §5.2 (drives, T2) without §5.2.7, which T120 lands, §5.1.8 (`where` on a signal), §7 rule 10; rows `E0223`, `E0231`, `E0264`, `E0338`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. Lands the text of Part II §5.1.5's remaining sentences (`Default` of a carrier with no initial value, `E0187`, the `where` of an initial value) from the reviewed amendment (draft `amendment/part_ii_carriers.md`). It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) the "(T2)" citation of Appendix E.1's Drives row (draft `amendment/galleries.md`).
**Where**: `docs/spec/part_ii_carriers.md`
**Depends on**: T328
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 8 of spec-closure in part ii carriers`

---

#### T331: Phase 8's sections of `part_iii_structure.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iii_structure.md` the sections phase 8 implements: §8.1.1, §8.1.7, §8.1.17, §8.2.10 (the target table becomes T2); row `E0311`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T328
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 8 of spec-closure in part iii structure`

---

#### T332: Phase 8's sections of `part_vii_stdlib.md`

**What**: Move from the reviewed amendment into `docs/spec/part_vii_stdlib.md` the sections phase 8 implements: `SFix`, `UFix` (with the sentence of the sources table and their Index rows), and (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) the leaving of `expect` from §22.11 (draft `amendment/part_vii_stdlib.md`). A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_vii_stdlib.md`
**Depends on**: T328
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 8 of spec-closure in part vii stdlib`

---

#### T333: Phase 8's sections of `appendix_g_scope.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_g_scope.md` the sections phase 8 implements: G1 and G2 recorded with their answers. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/appendix_g_scope.md`
**Depends on**: T328
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 8 of spec-closure in appendix g scope`

---

#### T334: Phase 8's sections of `appendix_h_library.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_h_library.md` the sections phase 8 implements: `Option::expect` leaves. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/appendix_h_library.md`
**Depends on**: T328
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 8 of spec-closure in appendix h library`

---

#### T335: Phase 8's sections of `part_viii_host.md`

**What**: None of Part VIII lands here: the row `E0802` lands with T348, which raises it, held back from phase 0. This task checks that `docs/spec/part_viii_host.md` holds no such row before T348.
**Where**: `docs/spec/part_viii_host.md`
**Depends on**: T328
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 8 of spec-closure in part viii host`

---

#### T336: Who drives: `E0222`, `E0221`, `E0310`

**What**: A definition or commit to a carrier the module does not drive is `E0222`; one carrier driven by definitions and commits `E0221`; a direction on a port that is no one-driver port `E0310`.
**Where**: `crates/piperine-language/src/types/carrier/drives.rs`
**Depends on**: T329, T330, T331, T332, T333, T334, T335
**Requirement**: OWN-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C245 (OWN-01 AC 1): `drives::own01_ac1_module_defines_commits_carrier_does_not_drive` passes (`lang-types-carriers`)
- [ ] C246 (OWN-01 AC 2): `drives::own01_ac2_one_carrier_driven_both_definitions_commits_report` passes (`lang-types-carriers`)
- [ ] C248 (OWN-01 AC 4): `drives::own01_ac4_direction_written_port_no_one_driver_port` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/drives.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): who drives a carrier, by t2`

---

#### T337: One drive per module of a resolved carrier

**What**: A nature with `Resolve` at an instantiation, a generic one included, gives one drive to each module that can name the carrier, the impl chosen with the nature's arguments; a module with no drive gives no initial value and needs none.
**Where**: `crates/piperine-language/src/elaboration/digital/resolved_drives.rs`
**Depends on**: T336
**Requirement**: OWN-01, OWN-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C247 (OWN-01 AC 3): `drives::own01_ac3_nature_has_resolve_instantiation_generic_nature_included` passes (`lang-elab-digital`)
- [ ] C252 (OWN-02 AC 3): `drives::own02_ac3_module_holds_no_drive_resolved_carrier_give` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/drives.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): drives of a resolved carrier`

---

#### T338: Arrays of carriers element by element

**What**: An initial value, a definition, a commit and a connection of an array of carriers apply to each element. A named `let` the host reads by path whose value reads an element of an array of carriers (`let first = mem[0];`, §21 rule 5; GAPS H20, `P0001` today, since its writer `operating_point` is an analog function and an analog function reads no array pin, ABI §7.3 condition 3) gives its operating-point variable too, the ABI amended with the user's approval if its writer must change. The same holds for a named `let` that reads a carrier that holds an array (`let first = bus[0];` at the top level of a body, GAPS H20): its operating-point variable is delivered, which T69 did not do and which its closed What leaves open.
**Where**: `crates/piperine-language/src/elaboration/digital/carrier_arrays.rs`
**Depends on**: T336
**Requirement**: OWN-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C249 (OWN-01 AC 5): `carrier_arrays::own01_ac5_initial_value_definition_commit_connection_written_array` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/carrier_arrays.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): arrays of carriers element by element`

---

#### T339: A drive starts at `Default`

**What**: A drive with no initial value starts at the driven type's `Default`, else `E0187`; an undelayed definition needs none and an initial value on levels it drives is `E0338`; an initial value from a module without the drive, or twice, is `E0223`.
**Where**: `crates/piperine-language/src/elaboration/digital/initial_values.rs`
**Depends on**: T337
**Requirement**: OWN-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C250 (OWN-02 AC 1): `initial_values::own02_ac1_drive_has_no_initial_value_start_default` passes (`lang-elab-digital`)
- [ ] C251 (OWN-02 AC 2): `initial_values::own02_ac2_carrier_driven_undelayed_definition_need_no_initial` passes (`lang-elab-digital`)
- [ ] C253 (OWN-02 AC 4): `initial_values::own02_ac4_initial_value_given_module_does_not_hold` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/initial_values.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): initial values per drive`

---

#### T340: `= value` on an `in` port

**What**: A connected `in` port discards its `= value` for the connection's; the top's `in` port starts at `= value`, else the host's value, else `Default`, else the analysis is refused with `E0187` naming the port (D-11). Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of Part VIII Entry 3 (§23.1 rule 9, the order of a top's `in` port; draft `amendment/part_viii_host.md`), held back from phase 0.
**Where**: `crates/piperine-api/src/session/top_ports.rs`
**Depends on**: T339
**Requirement**: OWN-02
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C255 (OWN-02 AC 6): `top_ports::own02_ac6_top_module_has_port_start_value_else` passes (`api-session`)
- [ ] `initial_values::a_connected_in_port_takes_the_connection` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-api/tests/session/top_ports.rs`
**Gate**: Build; Run api-session; Run lang-elab-digital
**Commit**: `feat(api): the start of a top in port`

---

#### T341: `E0311`, `E0264`, `E0503` for initial values

**What**: `= value` on a port of a continuous nature or a value input is `E0311`, on a bundle port `E0264`; a body node's initial value that a loop of potential sources contradicts is `E0503`.
**Where**: `crates/piperine-language/src/types/carrier/initial_values.rs`
**Depends on**: T339
**Requirement**: OWN-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C256 (OWN-02 AC 7): `drives::own02_ac7_value_written_port_continuous_nature_value_input` passes (`lang-types-carriers`)
- [ ] C257 (OWN-02 AC 8): `initial_conditions::own02_ac8_node_declared_body_has_initial_value_loop` passes (`api-analyses`)

**Tests**: unit and integration: `types_carriers/drives.rs`, `api/tests/analyses/initial_conditions.rs`
**Gate**: Build; Run lang-types-carriers; Run api-analyses
**Commit**: `feat(lang): where an initial value may be written`

---

#### T342: Who gives a param its value

**What**: An unbound param with no default is `E0319` unless its type implements `Omittable` (`None` for `T?`); a param takes the last of default, alias, placement, host.
**Where**: `crates/piperine-language/src/elaboration/structure/param_binding.rs`
**Depends on**: T339
**Requirement**: OWN-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C258 (OWN-02 AC 9): `bound_params::own02_ac9_param_has_no_default_nothing_binds_report` passes (`lang-elab-structure`)
- [ ] C259 (OWN-02 AC 10): `options::own02_ac10_give_param_last_value_bound_order_default` passes (`api-params`)

**Tests**: integration: `elab_structure/bound_params.rs`, `api/tests/params/options.rs`
**Gate**: Build; Run lang-elab-structure; Run api-params
**Commit**: `feat(lang): param binding order`

---

#### T343: The `Digital` family

**What**: Empty the 31 `Digital` rows: arrays of carriers, `let` in a definition, `DriveValue`, `Field*`, `Element*`, `Index*PastIts`, a carrier of a single-variant enum run; `E0112`, `E0187`, `E0188`, `E0211`, `E0224`, `E0230`, `E0342`, `E0105` as the sub-family states; `TargetThatIsNotCarrierOfThis` is `E0222`.
**Where**: `crates/piperine-language/src/refusal/digital_forms.rs`
**Depends on**: T338, T341, T342, T340
**Requirement**: REF-06
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C320 (REF-06 AC 1): `digital_forms::ref06_ac1_row_digital_family_names_operation_array_carriers` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/digital_forms.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): digital refusals run or have their codes`

---

### Phase 8b: `where` is the one check form (F2)

#### T344: `where` on a signal

**What**: The parser and the POM take `signal code: Bit<u8> = 0 where code <= 168;`.
**Where**: `crates/piperine-language/src/msl/parser/signals.rs`
**Depends on**: T336
**Requirement**: CHK-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `parser::a_signal_takes_a_where` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): parse a signal where`

---

#### T345: What a signal `where` reads

**What**: A signal `where` reads the committed value, params and constants; anything else is `E0318`.
**Where**: `crates/piperine-language/src/types/carrier/signal_where.rs`
**Depends on**: T344
**Requirement**: POS-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C211 (POS-02 AC 5): `signal_where::pos02_ac5_where_signal_reads_anything_but_committed_value` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/signal_where.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): e0318 for a signal where`

---

#### T346: The `where` at every commit

**What**: Generated code checks a signal's `where` at each commit: 100 commits; 200 fails the analysis with `E0231` naming the carrier, the value and the reaction. `E0231`'s row leaves `code_owners.tsv`.
**Where**: `crates/piperine-transpile/src/print/digital/commit_checks.rs`
**Depends on**: T345
**Requirement**: CHK-01, CODE-01
**Touches**: TRANSPILER
**Executor**: Sonnet

**Done when**:

- [ ] C260 (CHK-01 AC 1): `signal_where::chk01_ac1_signal_declared_signal_code_bit_u8_0` passes (`transpile-digital`)
- [ ] C261 (CHK-01 AC 2): `signal_where::chk01_ac2_commit_gives_signal_value_where_false_analysis` passes (`transpile-digital`)

**Tests**: integration: `crates/piperine-transpile/tests/digital/signal_where.rs`
**Gate**: Build; Run transpile-digital
**Commit**: `feat(transpile): check a signal where at every commit`

---

#### T347: A false initial value

**What**: An initial value that fails its `where` is `E0231` at elaboration naming the carrier and the value (D-8); after a host `set` of a param it reads, the first commit of the analysis is checked like any.
**Where**: `crates/piperine-language/src/elaboration/digital/signal_where.rs`
**Depends on**: T346
**Requirement**: CHK-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C262 (CHK-01 AC 3): `signal_where::chk01_ac3_initial_value_signal_fails_where_report_e0231` passes (`lang-elab-digital`)

**Tests**: integration: `crates/piperine-language/tests/elab_digital/signal_where.rs`
**Gate**: Build; Run lang-elab-digital
**Commit**: `feat(lang): e0231 for a false initial value`

---

#### T348: `E0802`: a `set` re-checks every `where` it reaches

**What**: `piperine-api` re-checks at every `set` the param's `where` and the `where` of each module that reads it, for a scalar param and a leaf of a composite one, with or without a device pin, in the derivation plan. Lands the row `E0802` of the error table of Part VIII (a `set` that fails a `where`; draft `amendment/part_viii_host.md`), with no row of `code_owners.tsv`, because the code is raised in the same commit, held back from phase 0. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) Part VIII §23.1's sentence that one condition has one code (`E0802` at a `set`, `E0317` at elaboration, CD-86) and the `E0802` clause of the Resolution of a composite param (draft `amendment/part_viii_host.md`).
**Where**: `crates/piperine-api/src/params/where_checks.rs`
**Depends on**: T347
**Requirement**: CHK-01
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C263 (CHK-01 AC 4): `where_checks::chk01_ac4_host_set_gives_param_value_fails_where` passes (`api-params`)

**Tests**: integration: `crates/piperine-api/tests/params/where_checks.rs`
**Gate**: Build; Run api-params
**Commit**: `feat(api): e0802 at every set`

---

#### T349: `E0317` for a param at elaboration

**What**: A param that fails its `where` at elaboration is `E0317`.
**Where**: `crates/piperine-language/src/elaboration/structure/param_where.rs`
**Depends on**: T342
**Requirement**: CHK-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C264 (CHK-01 AC 5): `bound_params::chk01_ac5_param_fails_where_elaboration_report_e0317` passes (`lang-elab-structure`)

**Tests**: integration: `crates/piperine-language/tests/elab_structure/bound_params.rs`
**Gate**: Build; Run lang-elab-structure
**Commit**: `test(lang): e0317 for a param that fails its where`

---

#### T350: `Option::expect` leaves

**What**: Delete `expect` from `std/option.msl` (line 24); a call is `E0161`; `unwrap` stays.
**Where**: `crates/piperine-language/std/option.msl`
**Depends on**: T344
**Requirement**: CHK-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C265 (CHK-01 AC 6): `options::chk01_ac6_model_calls_option_expect_report_e0161_unwrap` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/options.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(std): remove option expect`

---

#### T351: The Book's eleven `.expect(`

**What**: Rewrite the eleven Book listings that call `.expect(` (R-14), so the `book` target stays green.
**Where**: `docs/book/content.html`
**Depends on**: T350
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `cargo test -p piperine --test book` passes
- [ ] `grep -c '.expect(' docs/book/content.html` reads 0 (asserted by `inventory_guard::no_listing_calls_expect`, `book`)

**Tests**: the Book: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): no option expect`

---

#### T352: The tree's other `.expect(` in MSL

**What**: Rewrite every MSL source in tests, fixtures and examples that calls `Option::expect`.
**Where**: `tests/e2e/integrated`
**Depends on**: T350
**Requirement**: CHK-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `cargo test -p piperine --test integrated` passes
- [ ] `library::no_msl_source_calls_expect` passes (`lang-std`)

**Tests**: the targets that read the sources
**Gate**: Build; `cargo test -p piperine --test integrated`; Run lang-std
**Commit**: `test: no option expect in msl sources`

---

### Phase 8c: Fixed point is a library (F3)

#### T353: `SFix` and `UFix`

**What**: `SFix<const N: usize, const F: usize>` and `UFix<N, F>` in `std/values.msl`: structs over `Int<N>` and `UInt<N>` with `#[derive(Repr)]`, written in MSL with no intrinsic.
**Where**: `crates/piperine-language/std/values.msl`
**Depends on**: T344
**Requirement**: FIX-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C349 (FIX-01 AC 1): `fixed_point::fix01_ac1_declare_sfix_const_n_usize_const_f` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/fixed_point.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): fixed-point types`

---

#### T354: `from` and `to_f64`

**What**: `SFix::<16, 4>::from(2.5)` holds the bits of `Int<16>` 40 and `to_f64()` gives 2.5.
**Where**: `crates/piperine-language/std/fixed_conversions.msl`
**Depends on**: T353
**Requirement**: FIX-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C350 (FIX-01 AC 2): `fixed_point::fix01_ac2_sfix_16_4_2_5_evaluated_value` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/fixed_point.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): fixed-point conversions`

---

#### T355: Fixed-point sums and comparisons

**What**: Equal `N` and `F` add as their integers, wrapping as `Int<N>`; different `F` added or compared is `E0180` naming the missing impl.
**Where**: `crates/piperine-language/std/fixed_add.msl`
**Depends on**: T354
**Requirement**: FIX-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C351 (FIX-01 AC 3): `fixed_point::fix01_ac3_two_fixed_values_equal_n_f_added` passes (`lang-std`)
- [ ] C352 (FIX-01 AC 4): `fixed_point::fix01_ac4_two_fixed_values_different_f_added_compared` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/fixed_point.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): fixed-point sums`

---

#### T356: Fixed-point products

**What**: `SFix<N, F> * SFix<M, G>` is `SFix<{N + M}, {F + G}>` holding the exact product.
**Where**: `crates/piperine-language/std/fixed_mul.msl`
**Depends on**: T355
**Requirement**: FIX-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C353 (FIX-01 AC 5): `fixed_point::fix01_ac5_sfix_n_f_multiplied_sfix_m_g` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/fixed_point.rs`
**Gate**: Build; Run lang-std
**Commit**: `feat(std): fixed-point products`

---

#### T357: The buck's PID in fixed point

**What**: Rewrite the buck's PID with fixed-point types; the run `startup` gives every `checks` record and every duty word equal to the `i32` version's, bit for bit.
**Where**: `examples/buck/src/control.msl`
**Depends on**: T356
**Requirement**: FIX-01
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C354 (FIX-01 AC 6): `fix01_ac6_buck_s_pid_rewritten_fixed_point_types` passes (`parity-control`)

**Tests**: parity: `crates/piperine-parity/tests/buck_control.rs` (a buck target, run by name)
**Gate**: Build; Run parity-control
**Commit**: `feat(examples): the buck pid in fixed point`

---

#### T358: Close phase 8: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-8.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T343, T348, T349, T351, T352, T357
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 8 of spec-closure pinned`

---

### Phase 9a: Phase 9 opens; warnings

#### T359: Phase 9 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-9.md`
**Depends on**: T358
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] compat/phase-9.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 9 census`

---

#### T360: Phase 9's sections of `part_vi_io.md`

**What**: Move from the reviewed amendment into `docs/spec/part_vi_io.md` the sections phase 9 implements: §19 (global streams, `(t, n)`; dynamic rule 2 is T383's), §22.9 of Part VII (§22.9.1 is T123's and T285's), the §21 row of streams and checks, the warning table (`W0101`, `W0301`, `W0501`); rows `E0605`, `E0607`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_vi_io.md`
**Depends on**: T359
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 9 of spec-closure in part vi io`

---

#### T361: Phase 9's sections of `appendix_a_lexical.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_a_lexical.md` the sections phase 9 implements: the lexer rules of CD-39 to CD-43, A.4 (attribute forms). A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): A.8 rule 17 and `TUPLE_INDEX` (CD-111; draft `amendment/appendix_a_lexical.md`), and D9 of Appendix G (draft `amendment/appendix_g_scope.md`).
**Where**: `docs/spec/appendix_a_lexical.md`
**Depends on**: T359
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 9 of spec-closure in appendix a lexical`

---

#### T362: Phase 9's sections of `appendix_b_grammar.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_b_grammar.md` the sections phase 9 implements: the parser rules of CD-44, CD-97, CD-111. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the Resolution of B.3.1 (CD-42, CD-43), `behavior_block`'s `attrs` and `names` (B.3.2) with row 15 of B.3.5, the Resolution of B.3.5 on rows 11 to 17, the struct-update sentence of B.3.6, reading rule 9 and the range expressions (`E0900`; draft `amendment/appendix_b_grammar.md`).
**Where**: `docs/spec/appendix_b_grammar.md`
**Depends on**: T359
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 9 of spec-closure in appendix b grammar`

---

#### T363: Phase 9's sections of `part_iii_structure.md`

**What**: Move from the reviewed amendment into `docs/spec/part_iii_structure.md` the sections phase 9 implements: row `E0204`; the rows of the diagnostics of CD-82, CD-93. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete. It also lands (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`): the `W0301` row of §8.1 and its citation of §23.1 rule 6 (draft `amendment/part_iii_structure.md`).
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T359
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 9 of spec-closure in part iii structure`

---

#### T364: A severity on every diagnostic

**What**: `Diagnostic` gains a `Severity`; a warning has a code `Wppnn`, is listed in the spec's tables and changes no result and no exit status. Lands the text of the "Warning codes" paragraph of `index.md` §0.2 (`Wppnn`, `W0101`, `W0301`, `W0501`, `--deny-warnings`; draft `amendment/index.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/msl/diagnostic.rs`
**Depends on**: T360, T361, T362, T363
**Requirement**: DIAG-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C282 (DIAG-03 AC 1): `errors::diag03_ac1_give_diagnostic_severity_warning_have_code_wppnn` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/errors.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): diagnostics carry a severity`

---

#### T365: `--deny-warnings`

**What**: The CLI flag turns every warning into an error.
**Where**: `crates/piperine-cli/src/options.rs`
**Depends on**: T364
**Requirement**: DIAG-03
**Touches**: host (cli)
**Executor**: Sonnet

**Done when**:

- [ ] C283 (DIAG-03 AC 2): `options::diag03_ac2_where_deny_warnings_given_treat_warning_error` passes (`cli-commands`)

**Tests**: integration: `crates/piperine-cli/tests/commands/options.rs`
**Gate**: Build; Run cli-commands
**Commit**: `feat(cli): deny warnings`

---

#### T366: A warning in a run is a `sim` record

**What**: The owner writes a run-time warning as a record on `sim`. Lands the text of Part VI §19 rule 15's warning record on `sim` and the intro sentence of §19 (draft `amendment/part_vi_io.md`), held back from phase 0.
**Where**: `crates/piperine-solver/src/records/warnings.rs`
**Depends on**: T364
**Requirement**: DIAG-03
**Touches**: SOLVER (owner), host
**Executor**: Sonnet

**Done when**:

- [ ] C284 (DIAG-03 AC 3): `records::diag03_ac3_warning_raised_run_write_record_sim` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/records.rs`
**Gate**: Build; Run api-records
**Commit**: `feat(solver): run-time warnings on sim`

---

#### T367: `W0501`: a non-finite `cross` expression

**What**: A non-finite `cross` expression raises `W0501`; the crossing does not fire; the analysis continues. Its row leaves `code_owners.tsv`. Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of Part IV §14.9.3 and of Part V §17.3's Resolution and row on `W0501` (drafts `amendment/part_iv_behavior.md`, `amendment/part_v_execution.md`), held back from phase 0.
**Where**: `crates/piperine-solver/src/events/crossings.rs`
**Depends on**: T366
**Requirement**: DIAG-03, CODE-01
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C285 (DIAG-03 AC 4): `crossing_rules::diag03_ac4_expression_cross_not_finite_raise_w0501_crossing` passes (`solver-transient`)

**Tests**: integration: `crates/piperine-solver/tests/transient/crossing_rules.rs`
**Gate**: Build; Run solver-transient
**Commit**: `feat(solver): w0501 for a non-finite crossing`

---

#### T368: `W0101`: `x as T` with `x: T`

**What**: `x as T` with `x: T` gives `x` and `W0101`. Its row leaves `code_owners.tsv`. Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of the `W0101` row of Part I §1.4 (draft `amendment/part_i_values.md`), held back from phase 0.
**Where**: `crates/piperine-language/src/types/value/casts.rs`
**Depends on**: T364
**Requirement**: NAME-10, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C87 (NAME-10 AC 3): `casts::name10_ac3_x_t_written_x_t_give_x` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/casts.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): w0101 for a cast to the same type`

---

#### T369: `W0301`: a connected `in` port discards its `= value`

**What**: The warning names the port. Its row leaves `code_owners.tsv`.
**Where**: `crates/piperine-language/src/types/carrier/in_ports.rs`
**Depends on**: T364
**Requirement**: OWN-02, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C254 (OWN-02 AC 5): `drives::own02_ac5_port_has_value_instance_connects_connection_give` passes (`lang-types-carriers`)

**Tests**: unit: `crates/piperine-language/tests/types_carriers/drives.rs`
**Gate**: Build; Run lang-types-carriers
**Commit**: `feat(lang): w0301 for a discarded port value`

---

### Phase 9b: The grammar is the boundary; `P` codes; messages

#### T370: Lexer fixes

**What**: Uppercase radix prefixes, a prefixed literal with no digit, a `\u{}` with more than six digits or a leading `_` are parse errors.
**Where**: `crates/piperine-language/src/msl/lexer.rs`
**Depends on**: T359
**Requirement**: DIAG-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `lexer::the_lexical_forms_of_cd_39_to_43_are_errors` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/lexer.rs`
**Gate**: Build; Run lang-msl
**Commit**: `fix(lang): lexical forms the grammar does not derive`

---

#### T371: Parser fixes

**What**: `(,)`, `1..=`, `S { a, .., }`, `flip flip`, a trailing expression in `analog`, a non-canonical tuple index (`t.01`) are `E0900` or the B.3.6 code; `q.0 = 1;` among a body's items is `E0900` "expected a place".
**Where**: `crates/piperine-language/src/msl/parser/expressions.rs`
**Depends on**: T370
**Requirement**: DIAG-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C273 (DIAG-01 AC 1): `errors::diag01_ac1_source_holds_uppercase_radix_prefix_0x_prefixed` passes (`lang-msl`)
- [ ] C276 (DIAG-01 AC 4): `errors::diag01_ac4_q_0_1_written_among_items_module` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/errors.rs`
**Gate**: Build; Run lang-msl
**Commit**: `fix(lang): parse forms the grammar does not derive`

---

#### T372: Attributes: on `analog for`, and their forms

**What**: A doc comment or attribute on `analog for` or `digital for` is accepted; an attribute form its A.4 row does not state (`#[doc("x")]`, `#[derive = "Repr"]`) is `E0904`.
**Where**: `crates/piperine-language/src/msl/parser/attributes.rs`
**Depends on**: T371
**Requirement**: DIAG-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C274 (DIAG-01 AC 2): `parser::diag01_ac2_doc_comment_attribute_written_analog_digital_accept` passes (`lang-msl`)
- [ ] C275 (DIAG-01 AC 3): `errors::diag01_ac3_attribute_has_form_row_4_does_not` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/parser.rs`, `errors.rs`
**Gate**: Build; Run lang-msl
**Commit**: `fix(lang): attribute forms`

---

#### T373: `P` codes mean one thing

**What**: A failed invariant is `P0004`, never `P0001`; a form the spec forbids reports the spec's code (the six of CD-81, the four of CD-83: `E0180`, `E0183`, `E0103`, `E0184`, `E0243`, `E0311`, `E0112`, `E0204`).
**Where**: `crates/piperine-language/src/refusal/syntax.rs`
**Depends on**: T359
**Requirement**: DIAG-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C277 (DIAG-02 AC 1): `diag02_ac1_define_pnnnn_codes_0_3_p0001_means` passes (`lang-refusals`)
- [ ] C278 (DIAG-02 AC 2): `diagnostics::diag02_ac2_form_spec_forbids_written_report_spec_s` passes (`lang-types-values`)

**Tests**: integration: `tests/refusals.rs`, `types_values/diagnostics.rs`
**Gate**: Build; Run lang-refusals; Run lang-types-values
**Commit**: `fix(lang): p codes mean one thing`

---

#### T374: Calling what is not callable

**What**: A call that names no function, module, struct, variant or local (`E(1.0)` on an enum) is `E0161` when the path does not resolve to what the position takes, `E0180` when the value is not callable (L83).
**Where**: `crates/piperine-language/src/types/value/callables.rs`
**Depends on**: T373
**Requirement**: DIAG-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C279 (DIAG-02 AC 3): `diagnostics::diag02_ac3_call_names_something_no_function_module_struct` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/diagnostics.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(lang): the code of a call of a non-callable`

---

#### T375: `E0189`: a trait used as a type

**What**: Its row leaves `code_owners.tsv`.
**Where**: `crates/piperine-language/src/types/value/trait_types.rs`
**Depends on**: T373
**Requirement**: DIAG-02, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C280 (DIAG-02 AC 4): `diagnostics::diag02_ac4_trait_used_type_report_e0189` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/diagnostics.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): e0189 for a trait used as a type`

---

#### T376: Elaboration does not run after a failed check

**What**: When `check` fails, elaboration does not run; the `Value` rows "checker left no answer" are deleted, `CallOfValueWhoseTypeIsUnknown` among them (L84 closed by 68d0d4080; the row is its fallback).
**Where**: `crates/piperine-language/src/elaboration.rs`
**Depends on**: T373
**Requirement**: DIAG-02, REF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C281 (DIAG-02 AC 5): `diagnostics::diag02_ac5_check_design_fails_elaboration_not_run` passes (`lang-elab-values`)

**Tests**: integration: `crates/piperine-language/tests/elab_values/diagnostics.rs`
**Gate**: Build; Run lang-elab-values
**Commit**: `fix(lang): no elaboration after a failed check`

---

#### T377: A diagnostic in a `std` file

**What**: A primary span in a `std` file prints that text and a label at the user's call.
**Where**: `crates/piperine-language/src/msl/render.rs`
**Depends on**: T364
**Requirement**: DIAG-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C286 (DIAG-04 AC 1): `errors::diag04_ac1_primary_span_diagnostic_std_file_print_text` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/errors.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): std spans in diagnostics`

---

#### T378: Missing methods, quantity keys, `extern`, `E0705`

**What**: A method missing on its receiver (`str`, a tuple, `()`, a `fn` pointer included) is `E0161`; a quantity key written twice `E0204`; a wrong `extern` ABI string or a non-scalar signature `E0125`; `E0705` for an input file carries `file:line`.
**Where**: `crates/piperine-language/src/types/value/methods.rs`
**Depends on**: T373
**Requirement**: DIAG-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C287 (DIAG-04 AC 2): `diagnostics::diag04_ac2_method_does_not_exist_receiver_str_tuple` passes (`lang-types-values`)
- [ ] C288 (DIAG-04 AC 3): `natures::diag04_ac3_quantity_key_nature_access_units_abstol_written` passes (`lang-types-carriers`)
- [ ] C289 (DIAG-04 AC 4): `resolve::diag04_ac4_extern_declaration_has_wrong_abi_string_signature` passes (`lang-pom`)
- [ ] C290 (DIAG-04 AC 5): `project::diag04_ac5_e0705_reported_input_file_message_carry_file` passes (`api-session`)

**Tests**: unit and integration: `types_values/diagnostics.rs`, `types_carriers/natures.rs`, `pom/resolve.rs`, `api/tests/session/project.rs`
**Gate**: Build; Run lang-types-values; Run lang-types-carriers; Run lang-pom; Run api-session
**Commit**: `fix(lang): the messages of cd-82, 91, 93, 103, 108`

---

#### T600: A capturing closure where a function pointer is required is a type error

**What**: `const C: fn(f64) -> f64 = { let k = 3.0; |x: f64| x + k };` is `P0001` "a closure that captures where a function pointer `fn(..) -> R` is expected (only a closure that captures nothing coerces to one) is not supported yet" (`v4h-elab6` L2; pre-existing). §1.2.10 and §1.2.11 make it no form to implement: only a closure that captures nothing has a function-pointer type, so the closure does not have the type its position requires and the refusal is `E0180` naming both types, with no `P0001` row.
**Where**: `crates/piperine-language/src/types/value/closures.rs`
**Depends on**: T373
**Requirement**: DIAG-02
**Touches**: front end
**Owner**: front end: checker lane of 9b
**Executor**: Sonnet

**Done when**:

- [ ] `expected_types::a_capturing_closure_where_a_function_pointer_is_required_is_e0180` passes: the `const` above, a `let c: fn(f64) -> f64` and a `fn(f64) -> f64` argument given a capturing closure are each one `E0180`, and a closure that captures nothing still coerces (`lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(types): a capturing closure is no function pointer`

---
#### T642: An overlap of `impl`s is one `E0187`, without an `E0181` beside it

**What**: With `impl<const M: usize> Lift<Int<M>> for L` and `impl Lift<i8> for L`, which overlap at `i8`, `w(7i8)` of `fn w<const N: usize>(x: Int<N>) -> f64 { lf(x) }` reports an `E0181` beside the `E0187` of the overlap (`v5c`, later item 5; since T583, base 997a8a62b gave `E0187` alone). One defect is one diagnostic: the overlap's `E0187` stands, and the choice of a lift over overlapping `impl`s reports nothing of its own.
**Where**: `crates/piperine-language/src/types/value/lift.rs`
**Depends on**: T373
**Requirement**: DIAG-04
**Touches**: front end
**Owner**: front end: checker lane of 9b
**Executor**: Sonnet

**Done when**:

- [ ] `expected_types::an_overlap_of_lift_impls_is_one_diagnostic` passes: the design gives exactly one diagnostic, the `E0187` of the overlap, in a param value, an analog body and a reaction (`lang-types-values`)

**Tests**: integration: `crates/piperine-language/tests/types_values/expected_types.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `fix(types): an overlap of impls is one diagnostic`

---

#### T645: The chain of a fault already said names what is left

**What**: With `let y = ac_stim(1.0); let z = y + ac_stim(2.0);` the `E0450` at `z`'s value says "through `y`", naming the binding already reported, where the excess the judge says there is the `ac_stim` written in it (the v5c1 verification, T604 nit 1). A chain skips a value already reported and names what is left.
**Where**: `crates/piperine-language/src/types/stage/judge.rs`
**Depends on**: T373
**Requirement**: DIAG-04
**Touches**: front end
**Owner**: front end: checker lane of 9b
**Executor**: Sonnet

**Done when**:

- [ ] `positions::one_fault_once::a_fault_already_said_is_not_the_chain` passes: the `E0450` at `y + ac_stim(2.0)` names `ac_stim` and not `y` (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): a chain skips a value already said`

---

#### T647: The message of `E0103` names a width

**What**: The `E0103` of a width that does not fold still reads "a generic argument that is a constant must be one the checker folds … (§3.8.5)", the words of `E0188`, though the code is that of Appendix B.2.1 row 2, an integer or float width (the v5c1 verification, T604 nit 2). The message names the width and its row.
**Where**: `crates/piperine-language/src/types/generics/substitution.rs`
**Depends on**: T373
**Requirement**: DIAG-04
**Touches**: front end
**Owner**: front end: checker lane of 9b
**Executor**: Sonnet

**Done when**:

- [ ] `positions::one_fault_once::the_e0103_of_a_width_names_the_width` passes: the message names "width" and row 2 and not "generic argument" (`lang-types-analog`)

**Tests**: integration: `crates/piperine-language/tests/types_analog/positions.rs`
**Gate**: Build; Run lang-types-analog
**Commit**: `fix(types): the e0103 message names a width`

---

### Phase 9c: Streams are global; what a record carries

#### T379: One stream table for the design

**What**: A stream is identified by its name alone across the design, its records in time order; `std`'s `log` is not reserved.
**Where**: `crates/piperine-ir/src/model/streams.rs`
**Depends on**: T359
**Requirement**: STRM-01
**Touches**: IR, host (api)
**Executor**: Opus

**Done when**:

- [ ] C266 (STRM-01 AC 1): `streams::strm01_ac1_identify_stream_name_alone_across_design_records` passes (`api-records`)
- [ ] C271 (STRM-01 AC 6): `streams::strm01_ac6_model_writes_emit_log_accept_log_not` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/streams.rs`
**Gate**: Build; Run api-records
**Commit**: `feat(ir): streams global to the design`

---

#### T380: `E0605`: one field name, one type

**What**: Two sites that write one stream with a same-named field of different types are `E0605`; disjoint fields are legal.
**Where**: `crates/piperine-language/src/types/streams.rs`
**Depends on**: T379
**Requirement**: STRM-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C267 (STRM-01 AC 2): `streams::strm01_ac2_two_sites_anywhere_design_write_one_stream` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/streams.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): e0605 across the design`

---

#### T381: Stream names: a dot, `E0602`, `E0607`

**What**: A stream name of identifiers joined by `.` is one flat name; anything else is `E0607`; a name later than `const` is `E0602`. `E0607`'s row leaves `code_owners.tsv`.
**Where**: `crates/piperine-language/src/types/stream_names.rs`
**Depends on**: T380
**Requirement**: STRM-01, POS-01, CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C203 (POS-01 AC 3): `streams::pos01_ac3_stream_name_emit_later_than_const_report` passes (`lang-types-values`)
- [ ] C268 (STRM-01 AC 3): `streams::strm01_ac3_stream_name_identifiers_joined_mylib_trace_accept` passes (`lang-types-values`)

**Tests**: unit: `crates/piperine-language/tests/types_values/streams.rs`
**Gate**: Build; Run lang-types-values
**Commit**: `feat(lang): flat dotted stream names`

---

#### T382: `--stream` against a signal name

**What**: `--stream <name>` decodes and prints the stream when a signal has the same name (H17).
**Where**: `crates/piperine-cli/src/stream.rs`
**Depends on**: T379
**Requirement**: STRM-01
**Touches**: host (cli)
**Executor**: Sonnet

**Done when**:

- [ ] C269 (STRM-01 AC 4): `run::strm01_ac4_stream_name_names_stream_also_name_signal` passes (`cli-commands`)

**Tests**: integration: `crates/piperine-cli/tests/commands/run.rs`
**Gate**: Build; Run cli-commands
**Commit**: `fix(cli): streams looked up apart from signals`

---

#### T383: The simulator's own records on `sim`

**What**: A `force` record is written on `sim`; the run-time warning is T366's. Lands the text of Part VI §19 rules 2, 4 and 14 (the simulator's own records, `force`/`release`, go to `sim`; draft `amendment/part_vi_io.md`), held back from phase 0.
**Where**: `crates/piperine-api/src/records/sim.rs`
**Depends on**: T379, T366
**Requirement**: STRM-01
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C270 (STRM-01 AC 5): `streams::strm01_ac5_simulator_writes_record_own_force_record_run` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/streams.rs`
**Gate**: Build; Run api-records
**Commit**: `feat(api): the simulator's records on sim`

---

#### T384: `t`, `n` and the path in every record

**What**: Every record carries the time of its point, the microstep and the emitting instance's path.
**Where**: `crates/piperine-transpile/src/print/digital/emit.rs`
**Depends on**: T379
**Requirement**: STRM-02
**Touches**: TRANSPILER, host
**Executor**: Sonnet

**Done when**:

- [ ] C272 (STRM-02 AC 1): `records::strm02_ac1_write_record_time_t_time_point_microstep` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/records.rs`
**Gate**: Build; Run api-records
**Commit**: `feat(transpile): time, microstep and path in records`

---

#### T385: Re-pin the record goldens once

**What**: Every record golden moves with `(t, n)` (CD-68); re-pinned once.
**Where**: `tests/e2e/integrated`
**Depends on**: T384, T383
**Requirement**: STRM-02, COMPAT-01
**Touches**: front end
**Rework**: re-pin (design, "Rework")
**Executor**: Sonnet

**Done when**:

- [ ] `cargo test -p piperine --test integrated` passes
- [ ] `cargo test -p piperine-cli --test twins` passes

**Tests**: the goldens' targets
**Gate**: Build; `cargo test -p piperine --test integrated`
**Commit**: `test: re-pin record goldens with time and microstep`

---

#### T386: The Book's per-instance streams

**What**: Edit the listings that rely on per-instance streams or print records without `(t, n)` (R-14).
**Where**: `docs/book/content.html`
**Depends on**: T385
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `cargo test -p piperine --test book` passes

**Tests**: the Book: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): global streams and record fields`

---

### Phase 9d: The refusal table's end state and the code guard

#### T387: The `Item` family

**What**: An item where the grammar does not place it is a parse error or `E0383`, `E0121`, `E0303`; value items in a block are legal; the 24 rows are deleted.
**Where**: `crates/piperine-language/src/refusal/item_forms.rs`
**Depends on**: T371
**Requirement**: REF-09
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C323 (REF-09 AC 1): `errors::ref09_ac1_item_stands_where_grammar_does_not_place` passes (`lang-msl`)

**Tests**: unit: `crates/piperine-language/tests/msl/errors.rs`
**Gate**: Build; Run lang-msl
**Commit**: `feat(lang): item refusals are grammar`

---

#### T388: The refusal table's end state

**What**: `forms.rs` holds no `Unswept` row and none owned by `spec-closure`; `unswept_count.txt` reads 0; a guard pins four rows (and the no-body rows the ledger re-owns), each owned by `foreign-models`.
**Where**: `crates/piperine-language/tests/support/unswept_count.txt`
**Depends on**: T387, T376
**Requirement**: REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C324 (REF-10 AC 1): `ref10_ac1_hold_refusal_forms_rs_no_row_refusalowner` passes (`lang-refusals`)
- [ ] C325 (REF-10 AC 2): `ref10_ac2_pin_guard_count_owner_rows_stay_four` passes (`lang-refusals`)
- [ ] C326 (REF-10 AC 3): `ref10_ac3_phase_empties_row_table_same_commits_delete` passes (`lang-refusals`)

**Tests**: integration: `crates/piperine-language/tests/refusals.rs`
**Gate**: Build; Run lang-refusals
**Commit**: `test(lang): the refusal table's end state`

---

#### T389: Retired codes are neither raised nor listed

**What**: A guard: `E0122`, `E0131`, `E0132`, `E0134`, `E0361`, `E0440`, `E0443`, `E0610` are raised by no source and listed by no table.
**Where**: `crates/piperine-language/tests/spec_structure/codes.rs`
**Depends on**: T388
**Requirement**: CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C307 (CODE-01 AC 1): `codes::code01_ac1_not_raise_e0122_e0131_e0132_e0134_e0361` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/codes.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): retired codes stay retired`

---

#### T390: Every new code is raised from a source

**What**: A guard: each of `E0106`, `E0164`, `E0189`, `E0231`, `E0459`, `E0607`, `W0101`, `W0301`, `W0501` is raised by a test from source; no row owned by `spec-closure` is left.
**Where**: `crates/piperine-language/tests/spec_structure/new_codes.rs`
**Depends on**: T389, T367, T368, T369, T375, T381
**Requirement**: CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C308 (CODE-01 AC 2): `new_codes::code01_ac2_raise_new_code_source_test_e0106_e0164` passes (`lang-spec`)
- [ ] C309 (CODE-01 AC 3): `codes::code01_ac3_raise_source_code_spec_lists_except_e0123` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/new_codes.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): every new code is raised`

---

#### T391: The reworded code rows

**What**: A guard holds the rows `E0125`, `E0126`, `E0133`, `E0162`, `E0185`, `E0188`, `E0210`, `E0304`, `E0318`, `E0380`, `E0382`, `E0441`, `E0450`, `E0457`, `E0601`, `E0611` to the code map's wording (a ledger row per code).
**Where**: `crates/piperine-language/tests/support/code_rows.tsv`
**Depends on**: T389
**Requirement**: CODE-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C310 (CODE-01 AC 4): `codes::code01_ac4_spec_reword_rows_e0125_e0126_e0133_e0162` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/codes.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): the reworded code rows`

---

#### T392: The thirteen exceptions in the spec

**What**: A guard: each of the thirteen exceptions is stated as an exception in the section that owns it, and the spec states no rule of its own for `||`, `&&`, `?`, `Option` or an event position.
**Where**: `crates/piperine-language/tests/spec_structure/exceptions.rs`
**Depends on**: T391
**Requirement**: EXC-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C311 (EXC-01 AC 1): `exceptions::exc01_ac1_spec_state_thirteen_exceptions_design_exception_section` passes (`lang-spec`)
- [ ] C312 (EXC-01 AC 2): `exceptions::exc01_ac2_spec_state_no_rule_own_option_event` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/exceptions.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): the exceptions are listed where they live`

---

#### T393: Close phase 9: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-9.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T392, T390, T386, T377, T378, T372, T374, T365, T382, T598, T717
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 9 of spec-closure pinned`

---

#### T598: A refusal form that nothing raises fails a guard

**What**: a variant of the refusal table (`refusal/forms.rs`) that no source of `piperine-language` raises stays in the table, its ledger row and `registry.json` recorded as implemented, with no guard to say so: round 4 of the elaboration lane of 4h left two such forms behind and three were left before it (`v4h-elab4` F13, removed in round 5). The guard over the repository fails for each variant that is named nowhere in `src/` but its declaration, its `ALL` entry and its row.
**Where**: `crates/piperine-repository-guards/tests/`, `crates/piperine-language/src/refusal/forms.rs`
**Depends on**: T387
**Requirement**: REF-09
**Touches**: front end, repository guards
**Owner**: front-end tests and ledgers lane of 9d
**Executor**: Sonnet

**Done when**:

- [ ] `refusal_forms::every_refusal_form_is_raised` passes and fails on a table with a variant that no source raises (a fixture table), naming the variant (`repository-guards`)

**Tests**: integration: `crates/piperine-repository-guards/tests/`
**Gate**: Build; Run repository-guards
**Commit**: `test(guards): a refusal form that nothing raises fails`

---

#### T717: A forwarded `Fn` parameter reaches an iterator adaptor at run time

**What**: `fn c<F: Fn(u8) -> bool>(n: u8, f: F) -> usize { (0..n).into_iter().filter(f).count() }` called at run time is `P0001` "an iterator method outside Appendix H.7", and `filter` is in H.7: a user generic `fn` that forwards an `Fn` parameter into an adaptor has no lowering, and the message is wrong (found by the v6c verification, finding 8; owner `Unswept`). Lower the forwarded function value as any function value an adaptor takes, and refuse by name what remains. Written so, `std` could declare the iterator methods of a range in MSL as rule 8 prefers (T680 made them intrinsic rows for this reason).
**Where**: `crates/piperine-language/src/elaboration/`
**Depends on**: T387
**Requirement**: REF-09
**Touches**: front end
**Owner**: front-end tests and ledgers lane of 9d
**Executor**: Sonnet

**Done when**:

- [ ] `bound_dispatch::a_forwarded_fn_parameter_reaches_an_adaptor_at_run_time` passes: `c(5, |x: u8| x > 2)` is 2, in an analog body and a reaction, both orders of the items (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/bound_dispatch.rs`
**Gate**: Build; Run api-session
**Commit**: `fix(lang): a forwarded fn parameter reaches an iterator adaptor`

---

### Phase 10a: Phase 10 opens; the instant and time

#### T394: Phase 10 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-10.md`
**Depends on**: T393
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] compat/phase-10.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 10 census`

---

#### T395: Phase 10's sections of `part_v_execution.md`

**What**: Move from the reviewed amendment into `docs/spec/part_v_execution.md` the sections phase 10 implements: §15 steps 2 and 3, §15 rule T7 and the event-table row of `at(x)` in an analysis without time (CD-8, CD-9), §16, §17.3 (`etol`), the tick rounding T2 to T4, `E0502`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_v_execution.md`
**Depends on**: T394
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 10 of spec-closure in part v execution`

---

#### T396: Phase 10's sections of `part_viii_host.md`

**What**: Move from the reviewed amendment into `docs/spec/part_viii_host.md` the sections phase 10 implements: §23 run keys `ttol` and `dt_min`; `set` and `where`. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/part_viii_host.md`
**Depends on**: T394
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 10 of spec-closure in part viii host`

---

#### T397: Phase 10's sections of `part_iii_code.md`

**What**: None of ABI §2.5, §5.3, §7.1, §7.5, §9.2, §10 and §13 lands here: each sentence lands with the code task that changes what it states (T398, T409, T410, T412), held back from phase 0. This task checks that `docs/abi/` holds none of them before its code.
**Where**: `docs/abi/part_iii_code.md`
**Depends on**: T394
**Requirement**: TEXT-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `every_cited_abi_section_exists` passes (`guards-documentation`)
- [ ] `is_static::the_abi_reads_is_static` passes (`guards-documentation`)

**Tests**: the ABI document's guards
**Gate**: Build; Run guards-documentation
**Commit**: `docs(abi): phase 10 of spec-closure in part iii code`

---

#### T398: The last commit in source order wins

**What**: Commit sites are numbered in source order over the body (ABI §9.2); two reactions committing one signal at one instant leave the later one's value. Lands the ABI text of §7.5 and §9.2 (commit sites in source order, CD-4; draft `amendment/abi.md`, Entry 7), held back from phase 0.
**Where**: `crates/piperine-transpile/src/print/digital/commit_sites.rs`
**Depends on**: T395, T396, T397
**Requirement**: CORE-01
**Touches**: TRANSPILER, SOLVER (digital order)
**Executor**: Sonnet

**Done when**:

- [ ] C328 (CORE-01 AC 1): `reaction::core01_ac1_two_reactions_commit_one_signal_one_instant` passes (`transpile-digital`)

**Tests**: integration: `crates/piperine-transpile/tests/digital/reaction.rs`
**Gate**: Build; Run transpile-digital
**Commit**: `fix(transpile): commit sites in source order`

---

#### T399: Definitions settle before the first solve

**What**: An operating point settles the definitions before its first solve; no `cross` fires from the unsettled state.
**Where**: `crates/piperine-solver/src/protocol/operating_point.rs`
**Depends on**: T395, T396, T397
**Requirement**: CORE-01
**Touches**: SOLVER (owner)
**Executor**: Opus

**Done when**:

- [ ] C329 (CORE-01 AC 2): `protocol_operating_point::core01_ac2_operating_point_computed_definitions_settle_before_first` passes (`solver-protocol`)

**Tests**: integration: `crates/piperine-solver/tests/protocol/protocol_operating_point.rs`
**Gate**: Build; Run solver-protocol
**Commit**: `fix(solver): settle definitions before the first solve`

---

#### T400: The discrete side starts once per sweep

**What**: A `dc` sweep starts the discrete side once, not once per point.
**Where**: `crates/piperine-solver/src/analyses/dc_sweep.rs`
**Depends on**: T399
**Requirement**: CORE-01
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C330 (CORE-01 AC 3): `protocol_operating_point::core01_ac3_dc_sweep_runs_discrete_side_start_once` passes (`solver-protocol`)

**Tests**: integration: `crates/piperine-solver/tests/protocol/protocol_operating_point.rs`
**Gate**: Build; Run solver-protocol
**Commit**: `fix(solver): one discrete start per sweep`

---

#### T401: Land on the tick

**What**: When the step clamp acts at a scheduled reaction the solver lands on the tick and the reaction reads that solution.
**Where**: `crates/piperine-solver/src/protocol/landing.rs`
**Depends on**: T395, T396, T397
**Requirement**: CORE-01
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C331 (CORE-01 AC 4): `landing_rule::core01_ac4_step_clamp_acts_scheduled_reaction_solver_land` passes (`solver-transient`)

**Tests**: integration: `crates/piperine-solver/tests/transient/landing_rule.rs`
**Gate**: Build; Run solver-transient
**Commit**: `fix(solver): land on the scheduled tick`

---

#### T402: No `at` without time

**What**: `op`, `dc` and the operating point of `ac` arm no `at`.
**Where**: `crates/piperine-solver/src/protocol/arming.rs`
**Depends on**: T399
**Requirement**: CORE-01
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C332 (CORE-01 AC 5): `protocol_operating_point::core01_ac5_analysis_has_no_time_op_dc_operating` passes (`solver-protocol`)

**Tests**: integration: `crates/piperine-solver/tests/protocol/protocol_operating_point.rs`
**Gate**: Build; Run solver-protocol
**Commit**: `fix(solver): no at in a timeless analysis`

---

#### T403: Stop-time rounding and `E0502`

**What**: A stop time between two ticks is rounded by rule T2 of Part V; out of range is `E0502`, naming the instance, the statement (`at` or commit) and the instant. Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of Part IV §13 rule 4 steps 1 and 4 (CD-90, CD-9; draft `amendment/part_iv_behavior.md`), held back from phase 0.
**Where**: `crates/piperine-solver/src/protocol/ticks.rs`
**Depends on**: T401
**Requirement**: CORE-01
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C333 (CORE-01 AC 6): `landing_rule::core01_ac6_stop_time_lies_between_two_ticks_round` passes (`solver-transient`)
- [ ] C334 (CORE-01 AC 7): `landing_rule::core01_ac7_e0502_reported_name_instance_statement_commit_instant` passes (`solver-transient`)

**Tests**: integration: `crates/piperine-solver/tests/transient/landing_rule.rs`
**Gate**: Build; Run solver-transient
**Commit**: `fix(solver): stop-time rounding and e0502`

---

### Phase 10b: Verdicts, host params, run keys, the ABI, the solvers

#### T404: `cover` counts by kind

**What**: A `cover` never hit fails nothing; the verdict counts hits by kind.
**Where**: `crates/piperine-api/src/verdict.rs`
**Depends on**: T394
**Requirement**: CORE-02
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C335 (CORE-02 AC 1): `records::core02_ac1_cover_never_hit_test_not_fail_verdict` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/records.rs`
**Gate**: Build; Run api-records
**Commit**: `fix(api): cover verdicts by kind`

---

#### T405: `clamp`: NaN and crossed bounds

**What**: `clamp` of NaN is NaN; crossed bounds in a reaction fail the run with `E0105` and a runtime message, not a Rust panic.
**Where**: `crates/piperine-transpile/src/runtime/clamp.rs`
**Depends on**: T394
**Requirement**: CORE-02
**Touches**: TRANSPILER (runtime)
**Executor**: Sonnet

**Done when**:

- [ ] C336 (CORE-02 AC 2): `environment::core02_ac2_clamp_applied_nan_result_nan` passes (`transpile-digital`)
- [ ] C337 (CORE-02 AC 3): `environment::core02_ac3_clamp_called_reaction_crossed_bounds_run_fail` passes (`transpile-digital`)

**Tests**: integration: `crates/piperine-transpile/tests/digital/environment.rs`
**Gate**: Build; Run transpile-digital
**Commit**: `fix(transpile): clamp of nan and crossed bounds`

---

#### T406: Composite params, leaf by leaf; a `set` with no pin

**What**: The host prints a composite param leaf by leaf (`Top.p.x`); a `set` of a param with no device pin that nothing derives from is accepted.
**Where**: `crates/piperine-api/src/params/composites.rs`
**Depends on**: T394
**Requirement**: CORE-03
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C338 (CORE-03 AC 1): `composites::core03_ac1_host_prints_param_not_scalar_print_leaf` passes (`api-host`)
- [ ] C339 (CORE-03 AC 2): `composites::core03_ac2_host_sets_param_no_device_pin_nothing` passes (`api-host`)

**Tests**: integration: `crates/piperine-api/tests/host/composites.rs`
**Gate**: Build; Run api-host
**Commit**: `fix(api): composite params leaf by leaf`

---

#### T407: Run keys `ttol` and `dt_min`

**What**: The run keys set the session's crossing time tolerance and the transient's minimum step (H3, H16). Lands the text of Appendix C.2 and C.2.1: `ttol` and `dt_min` in the list of run keys, the `ttol` and minimum-step rows (draft `amendment/appendix_c_implementation.md`), held back from phase 0.
**Where**: `crates/piperine-api/src/run_keys.rs`
**Depends on**: T394
**Requirement**: CORE-03
**Touches**: host (api)
**Executor**: Sonnet

**Done when**:

- [ ] C340 (CORE-03 AC 3): `session::core03_ac3_where_run_key_ttol_dt_min_given` passes (`api-session`)

**Tests**: integration: `crates/piperine-api/tests/session/session.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(api): ttol and dt_min run keys`

---

#### T408: A root file named by a keyword

**What**: A single root file whose stem is a keyword or `std` names its crate `<stem>_`; no `E0171` (H18). Lands the text of Part I §3.6.4 and the `E0171` row (a root file whose stem is a keyword or `std`; draft `amendment/part_i_values.md`), held back from phase 0.
**Where**: `crates/piperine-project/src/manifest.rs`
**Depends on**: T394
**Requirement**: CORE-03
**Touches**: host (project)
**Executor**: Sonnet

**Done when**:

- [ ] C341 (CORE-03 AC 4): `project::core03_ac4_single_root_file_has_stem_keyword_std` passes (`project`)

**Tests**: integration: `crates/piperine-project/tests/project/project.rs`
**Gate**: Build; Run project
**Commit**: `fix(project): a keyword stem names its crate with a suffix`

---

#### T409: Refuse invalid devices at load

**What**: The owner refuses, naming the rule, `WHOLE_ARRAY` on `DISCRETE_PIN_CHANGED`, a second writer of a facet, a `size` that differs from the structure read, a default shape that fails validation. Lands the ABI text of §7.1's `WHOLE_ARRAY` sentence on `DISCRETE_PIN_CHANGED` and the check list of Part III (V1 to V4, CD-24), of §10 (V7(d), CD-113, CD-45, CD-99, CD-101) and of §13's row for a shape refused against the default shape (CD-115), and the wording of CD-116 (the `Pod` row of Annex F, the forms `ABI §m, §n` and `ABI §m and §n` that the citation guard reads, and the comments of `piperine-abi` that cite a wrong section; draft `amendment/abi.md`, Entries 5, 9, 10 and 12), the V2 constants `TEXT` and `LAST_ACCEPTED` of Entry 9, and Entry 6: §7.2, a function that writes nothing, checked by V1 to V4 (CD-114), held back from phase 0.
**Where**: `crates/piperine-abi/src/validate.rs`
**Depends on**: T397
**Requirement**: CORE-04
**Touches**: ABI
**Executor**: Sonnet

**Done when**:

- [ ] C342 (CORE-04 AC 1): `validate::core04_ac1_device_declares_whole_array_discrete_pin_changed` passes (`abi-contract`)

**Tests**: unit: `crates/piperine-abi/tests/contract/validate.rs` (one device of `piperine-device-fixtures` per rule)
**Gate**: Build; Run abi-contract
**Commit**: `fix(abi): validate devices at load`

---

#### T410: The long form of an array parameter

**What**: The thunk accepts one value per element of an array parameter (ABI §2.5); if no owner path can produce it, the task shows the evidence and the ABI strikes the form instead (open question 10). Lands the ABI text of §2.5 (the long form of an array parameter, CD-79) and the row of §13 for a `ParameterValue` of a size §2.5 does not allow (draft `amendment/abi.md`, Entries 2 and 10), held back from phase 0.
**Where**: `crates/piperine-abi/src/thunk.rs`
**Depends on**: T409
**Requirement**: CORE-04
**Touches**: ABI
**Executor**: Opus

**Done when**:

- [ ] C343 (CORE-04 AC 2): `thunks::core04_ac2_device_gives_array_parameter_one_value_per` passes (`abi-thunks`)

**Tests**: unit: `crates/piperine-abi/tests/thunks/thunks.rs`
**Gate**: Build; Run abi-thunks
**Commit**: `feat(abi): the long form of an array parameter`

---

#### T411: The default `react` returns `FAULT`

**What**: A device with no reactions gets `FAULT` from the trait's default `react`.
**Where**: `crates/piperine-abi/src/device.rs`
**Depends on**: T409
**Requirement**: CORE-04
**Touches**: ABI
**Executor**: Sonnet

**Done when**:

- [ ] C344 (CORE-04 AC 3): `authored::core04_ac3_device_has_no_reactions_default_react_trait` passes (`abi-thunks`)

**Tests**: unit: `crates/piperine-abi/tests/thunks/authored.rs`
**Gate**: Build; Run abi-thunks
**Commit**: `fix(abi): the default react faults`

---

#### T412: Known flags of `SESSION_PARAMETER` pins

**What**: The solver recognises a known-flag layout field as ABI §5.3 states, for `SESSION_PARAMETER` pins alone. Lands the ABI text of §5.3's `known` field and its `OPTIONAL` exception (CD-98; draft `amendment/abi.md`, Entry 3), held back from phase 0.
**Where**: `crates/piperine-solver/src/circuit/session_parameters.rs`
**Depends on**: T409
**Requirement**: CORE-04
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C345 (CORE-04 AC 4): `protocol_host::core04_ac4_solver_recognise_known_flag_layout_field_what` passes (`solver-protocol`)

**Tests**: integration: `crates/piperine-solver/tests/protocol/protocol_host.rs`
**Gate**: Build; Run solver-protocol
**Commit**: `fix(solver): known flags by the abi rule`

---

#### T413: The default `etol` of `cross`

**What**: Without `etol`, `cross(a, b)` uses the `ABSTOL` of the potential of the nature of `a` (amendment A4, A4.7: the operand is a carrier since T498, so the quantity is one by construction and CD-104's "else the session default" has no program; a threshold signal of nature `Tracked` gives `Tracked`'s); parity numbers stay inside `ToleranceContract` (R-9). Lands the reworded sentence of Part V §17.3 (draft `amendment/a4-devices-and-instances.md`), held back from phase 0.
**Where**: `crates/piperine-solver/src/protocol/crossings.rs`
**Depends on**: T394
**Requirement**: CORE-05
**Touches**: SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C346 (CORE-05 AC 1): `crossing_rules::core05_ac1_cross_e_has_no_etol_default_abstol` passes (`solver-transient`)

**Tests**: integration: `crates/piperine-solver/tests/transient/crossing_rules.rs`
**Gate**: Build; Run solver-transient
**Commit**: `fix(solver): the default etol of cross`

---

#### T414: A floating `switch` branch

**What**: A `switch` branch joining two floating nodes with an undriven control fails the solve with `E0503`, no panic (L62).
**Where**: `crates/piperine-analog-solver/src/linear/singular.rs`
**Depends on**: T394
**Requirement**: CORE-05
**Touches**: SOLVER (analog)
**Executor**: Sonnet

**Done when**:

- [ ] C347 (CORE-05 AC 2): `boundary::core05_ac2_switch_branch_joins_two_floating_nodes_undriven` passes (`analog-boundary`)

**Tests**: integration: `crates/piperine-analog-solver/tests/boundary/boundary.rs`
**Gate**: Build; Run analog-boundary
**Commit**: `fix(analog): e0503 for a floating switch branch`

---

#### T415: Records of a `dc` sweep

**What**: A `dc` sweep of a design with a record stream delivers the records, one group per point (§4.7-c).
**Where**: `crates/piperine-api/src/records/sweeps.rs`
**Depends on**: T400
**Requirement**: CORE-05
**Touches**: host (api), SOLVER (owner)
**Executor**: Sonnet

**Done when**:

- [ ] C348 (CORE-05 AC 3): `grid::core05_ac3_dc_sweep_runs_design_record_stream_deliver` passes (`api-records`)

**Tests**: integration: `crates/piperine-api/tests/records/grid.rs`
**Gate**: Build; Run api-records
**Commit**: `fix(api): records of a dc sweep`

---

#### T416: Close phase 10: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-10.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T398, T402, T403, T404, T405, T406, T407, T408, T410, T411, T412, T413, T414, T415
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 10 of spec-closure pinned`

---

### Phase 11a: Proof: re-runs, twins, galleries, Part V

#### T417: Phase 11 census of programs that change

**What**: Run the suite of the phase's start and list, from the rows of "Changes to programs accepted today" this phase delivers, every test of `main` whose outcome will change, with the row that changes it; a test that would change with no row stops the phase (COMPAT-01 AC 3) and is reported to the user before any code.
**Where**: `.specs/features/spec-closure/compat/phase-11.md`
**Depends on**: T416
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] compat/phase-11.md lists each changing test with its row, and `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)

**Tests**: the compatibility ledger's guard: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure phase 11 census`

---

#### T418: Re-run: L58

**What**: Run `AckWithin` with a `u32` param and `limvds` as a function value (L58, §4.7-b) from source; its GAPS row closes naming the test.
**Where**: `crates/piperine-parity/tests/source_values/reruns.rs`
**Depends on**: T417
**Requirement**: PROOF-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C360 (PROOF-01 AC 1): `reruns::proof01_ac1_ackwithin_limvds_function_value_integers_wider_than` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/reruns.rs`
**Gate**: Build; Run parity-values
**Commit**: `test(parity): re-run of l58`

---

#### T419: Re-run: D3

**What**: Run a source that raises `E0333` (D3) from source; its GAPS row closes naming the test.
**Where**: `crates/piperine-parity/tests/source_values/reruns.rs`
**Depends on**: T417
**Requirement**: PROOF-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `reruns::d3_runs_from_source` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/reruns.rs`
**Gate**: Build; Run parity-values
**Commit**: `test(parity): re-run of d3`

---

#### T420: Re-run: WIDE

**What**: Run integers wider than 64 bits through the compiled backend from source; its GAPS row closes naming the test.
**Where**: `crates/piperine-parity/tests/source_values/reruns.rs`
**Depends on**: T417
**Requirement**: PROOF-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `reruns::wide_runs_from_source` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/reruns.rs`
**Gate**: Build; Run parity-values
**Commit**: `test(parity): re-run of wide`

---

#### T421: Re-run: H9

**What**: Run generation in a module body (H9) from source; its GAPS row closes naming the test.
**Where**: `crates/piperine-parity/tests/source_values/reruns.rs`
**Depends on**: T417
**Requirement**: PROOF-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `reruns::h9_runs_from_source` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/reruns.rs`
**Gate**: Build; Run parity-values
**Commit**: `test(parity): re-run of h9`

---

#### T422: Twins: bjt

**What**: Write the MSL twins of `bjt_ce`, `bjt_mirror`, `temp_bjt` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/bjt.msl`
**Depends on**: T417
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Opus

**Done when**:

- [ ] `corpus::every_bjt_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the bjt fixtures`

---

#### T423: Twins: diode

**What**: Write the MSL twins of `four_diode`, `rdiode`, `temp_diode`, `tran_clipper`, `disto_diode` (distortion is `host-analyses`' H2: if no twin can run it, the task stops and reports) in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/diode.msl`
**Depends on**: T422
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Sonnet

**Done when**:

- [ ] `corpus::every_diode_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the diode fixtures`

---

#### T424: Twins: homotopy

**What**: Write the MSL twins of `homotopy_bias`, `homotopy_sink` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/homotopy.msl`
**Depends on**: T423
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Sonnet

**Done when**:

- [ ] `corpus::every_homotopy_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the homotopy fixtures`

---

#### T425: Twins: jfet

**What**: Write the MSL twins of `jfet_bias`, `jfet_id_vds`, `noise_jfet`, `noise_jfet_nlev3` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/jfet.msl`
**Depends on**: T424
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Opus

**Done when**:

- [ ] `corpus::every_jfet_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the jfet fixtures`

---

#### T426: Twins: mos1

**What**: Write the MSL twins of `nmos_fixed`, `nmos_id_vds`, `nmos_id_vgs`, `nmos_load`, `uic_mos`, `noise_mos_linear`, `noise_mos_cox0`, `noise_mos_tox1e7` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/mos1.msl`
**Depends on**: T425
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Opus

**Done when**:

- [ ] `corpus::every_mos1_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the mos1 fixtures`

---

#### T427: Twins: mos2

**What**: Write the MSL twins of `nmos2_fixed`, `nmos2_id_vds`, `nmos2_id_vgs`, `nmos2_load`, `noise_mos2_linear` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/mos2.msl`
**Depends on**: T426
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Opus

**Done when**:

- [ ] `corpus::every_mos2_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the mos2 fixtures`

---

#### T428: Twins: mos3

**What**: Write the MSL twins of `nmos3_fixed`, `nmos3_id_vds`, `nmos3_id_vgs`, `nmos3_load`, `noise_mos3_linear` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/mos3.msl`
**Depends on**: T427
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Opus

**Done when**:

- [ ] `corpus::every_mos3_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the mos3 fixtures`

---

#### T429: Twins: switch

**What**: Write the MSL twins of `noise_csw`, `noise_switch_off` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/switch.msl`
**Depends on**: T428
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Sonnet

**Done when**:

- [ ] `corpus::every_switch_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the switch fixtures`

---

#### T430: Twins: passive

**What**: Write the MSL twins of `pz_rc`, `tran_pwl_rc`, `tran_square_rc` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/passive.msl`
**Depends on**: T429
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Sonnet

**Done when**:

- [ ] `corpus::every_passive_fixture_has_a_twin_within_the_contract` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the passive fixtures`

---

#### T431: Twins: urc

**What**: Write the MSL twins of `urc_fmax`, `urc_isperl`, `urc_lump2`, `urc_lump5`, `urc_lump10`, `urc_taper` in `tests/e2e/twins/`, placing the `std::spice` model when `spice-models` has it on `main`, else a module in `devices.msl` as the existing twins do; each runs under `ToleranceContract`, no tolerance retuned (U1).
**Where**: `tests/e2e/twins/urc.msl`
**Depends on**: T430
**Requirement**: PROOF-02
**Touches**: proof (SOLVER numbers held to ngspice)
**Executor**: Opus

**Done when**:

- [ ] C361 (PROOF-02 AC 1): `corpus::proof02_ac1_feature_merges_remaining_cir_fixture_have_msl` passes (`parity-twins`)

**Tests**: parity: `crates/piperine-parity/tests/parity/corpus.rs`
**Gate**: Build; Run parity-twins
**Commit**: `test(parity): twins of the urc fixtures`

---

#### T432: The buck's S1 at 3.3 V and S1b

**What**: Run S1 at 3.3 V and S1b on the Rust host (U3).
**Where**: `tests/buck_scenarios.rs`
**Depends on**: T417
**Requirement**: PROOF-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `s1_at_3v3_starts_and_regulates` passes (`cargo test -p piperine --test buck_scenarios`)
- [ ] `s1b_runs` passes (same)

**Tests**: the buck stage: `tests/buck_scenarios.rs`
**Gate**: Build
**Commit**: `test(buck): s1 at 3.3 v and s1b`

---

#### T433: Gallery D checked, elaborated, run

**What**: Every fence of Appendix D is type-checked, elaborated and run (U4).
**Where**: `docs/spec/appendix_d_gallery_analog.md`
**Depends on**: T417
**Requirement**: PROOF-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `galleries::every_fence_of_d_runs` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/galleries.rs`
**Gate**: Build; Run lang-std
**Commit**: `test(lang): gallery d runs`

---

#### T434: Gallery E checked, elaborated, run

**What**: Every fence of Appendix E is type-checked, elaborated and run (U4).
**Where**: `docs/spec/appendix_e_gallery_digital.md`
**Depends on**: T417
**Requirement**: PROOF-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `galleries::every_fence_of_e_runs` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/galleries.rs`
**Gate**: Build; Run lang-std
**Commit**: `test(lang): gallery e runs`

---

#### T435: Gallery F checked, elaborated, run

**What**: Every fence of Appendix F is type-checked, elaborated and run (U4), `Dram1T1C` with the `analog for` block of SC-23 written into F.3.
**Where**: `docs/spec/appendix_f_gallery_mixed.md`
**Depends on**: T417
**Requirement**: PROOF-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C362 (PROOF-02 AC 2): `galleries::proof02_ac2_feature_merges_buck_s_s1_3_3` passes (`lang-std`)

**Tests**: integration: `crates/piperine-language/tests/std/galleries.rs`
**Gate**: Build; Run lang-std
**Commit**: `test(lang): gallery f runs`

---

#### T436: The Part V rules U6 lists

**What**: A test from source per rule: record order in a microstep, tick rounding T2 to T4, `E0502`, `E0506`, a crossing between sweep points, a rejected step leaving no record. Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of Part V §15's new Resolution that T2 to T4 are held by tests (draft `amendment/part_v_execution.md`), held back from phase 0.
**Where**: `crates/piperine-solver/tests/transient/part_v_rules.rs`
**Depends on**: T417
**Requirement**: PROOF-02
**Touches**: proof (SOLVER)
**Executor**: Sonnet

**Done when**:

- [ ] C363 (PROOF-02 AC 3): `part_v_rules::proof02_ac3_hold_test_source_naming_part_v_rule` passes (`solver-transient`)

**Tests**: integration: `crates/piperine-solver/tests/transient/part_v_rules.rs`
**Gate**: Build; Run solver-transient
**Commit**: `test(solver): the part v rules from source`

---

#### T437: `ac` with a digital part; a sweep across a threshold

**What**: `ac` of a design with a digital part and a `dc` sweep that crosses a threshold match the analytic values (U8).
**Where**: `crates/piperine-api/tests/analyses/mixed_analyses.rs`
**Depends on**: T417
**Requirement**: PROOF-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C364 (PROOF-02 AC 4): `mixed_analyses::proof02_ac4_ac_runs_design_digital_part_dc_sweep` passes (`api-analyses`)

**Tests**: integration: `crates/piperine-api/tests/analyses/mixed_analyses.rs`
**Gate**: Build; Run api-analyses
**Commit**: `test(api): mixed ac and threshold sweeps`

---

#### T438: G4: the `as` table in a reaction and a param default

**What**: `5000.7 as u10` … `-1i4 as i8` give 1023, 0, 0, -128, 9223372036854775807, 0, 44, 15, -1 in both.
**Where**: `crates/piperine-parity/tests/source_values/old_spec.rs`
**Depends on**: T417
**Requirement**: PROOF-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C365 (PROOF-03 AC 1): `old_spec::proof03_ac1_reaction_param_default_compute_5000_7_u10` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/old_spec.rs`
**Gate**: Build; Run parity-values
**Commit**: `test(parity): the cast table of the old spec`

---

#### T439: G5: the shift table

**What**: `1u8 << 9`, `200u8 >> 8`, `-100i8 >> 9`, `100i8 >> 9`, `1u8 << 300u16` give 0, 0, -1, 0, 0 in a reaction and a param default.
**Where**: `crates/piperine-parity/tests/source_values/old_spec_shifts.rs`
**Depends on**: T438
**Requirement**: PROOF-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C366 (PROOF-03 AC 2): `old_spec::proof03_ac2_reaction_param_default_compute_1u8_9_200u8` passes (`parity-values`)

**Tests**: parity: `crates/piperine-parity/tests/source_values/old_spec.rs`
**Gate**: Build; Run parity-values
**Commit**: `test(parity): the shift table of the old spec`

---

#### T440: §15.1's trace from source

**What**: Run §15.1's trace; its records list instants, applied values and reactions in the solve-then-react order §15.1 and `index.md` §0.5 state (SC-1). Lands the text (receiver named by the phase 0 fix, round 3; the one list is `compat/draft-receivers.md`) of §15.1's closing sentence (the trace is run from source by a test; draft `amendment/part_v_execution.md`), held back from phase 0.
**Where**: `crates/piperine-solver/tests/protocol/trace_15_1.rs`
**Depends on**: T417
**Requirement**: PROOF-03
**Touches**: proof (SOLVER)
**Executor**: Sonnet

**Done when**:

- [ ] C367 (PROOF-03 AC 3): `trace_15_1::proof03_ac3_trace_15_1_runs_source_records_list` passes (`solver-protocol`)

**Tests**: integration: `crates/piperine-solver/tests/protocol/trace_15_1.rs`
**Gate**: Build; Run solver-protocol
**Commit**: `test(solver): the trace of 15.1`

---

### Phase 11b: Records and the Book

#### T441: Phase 11's sections of `appendix_c_implementation.md`

**What**: None of Appendix C lands here: C.2.3 per item lands with T444, which writes its ledger and its guard, held back from phase 0. This task checks that `docs/spec/appendix_c_implementation.md` holds no such paragraph before T444.
**Where**: `docs/spec/appendix_c_implementation.md`
**Depends on**: T417
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 11 of spec-closure in appendix c implementation`

---

#### T442: Phase 11's sections of `appendix_g_scope.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_g_scope.md` the sections phase 11 implements: the list of the codes this amendment retires (index §0.2), once every code of the list is retired. G1 and G2 land with T333. G.38's "Per item, what runs" paragraph lands with T444, which writes its ledger and its guard, held back from phase 0; the twelve Verilog-AMS citations landed in phase 0, and G.67 and G.68 land with T154 and T303. A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/appendix_g_scope.md`
**Depends on**: T417
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 11 of spec-closure in appendix g scope`

---

#### T443: Phase 11's sections of `appendix_i_spice.md`

**What**: Move from the reviewed amendment into `docs/spec/appendix_i_spice.md` the sections phase 11 implements: the rows of D6 and D7 as scope. Appendix I is generated: change `AppendixI::render` (`crates/piperine-language/tests/std/spice.rs`) to write I.17 from `.specs/features/spice-models/models/excluded.md`, regenerate once with `PIPERINE_WRITE_APPENDIX_I=1`, and keep `spice::skeleton::appendix_i_is_fresh` passing (Run lang-std). A code the text adds before its source is a row of `code_owners.tsv`; an example the phase makes runnable is marked complete.
**Where**: `docs/spec/appendix_i_spice.md`
**Depends on**: T417
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `codes::every_spec_code_is_raised_or_owned` passes (`lang-spec`)
- [ ] `structure::every_error_code_is_defined_exactly_once` passes (`lang-spec`)
- [ ] `complete_examples::every_marked_example_checks` passes (`lang-spec`)

**Tests**: the specification's guards
**Gate**: Build; Run lang-spec
**Commit**: `docs(spec): phase 11 of spec-closure in appendix i spice`

---

#### T444: C.2.3 and G.38 say what runs

**What**: A ledger row per item of C.2.3 and G.38 names its test; a guard checks the test exists. Lands the text of Appendix C.2.3 per item what runs and of Appendix G.38's "Per item, what runs" paragraph, with the ledger `per_item.tsv` and its guard (drafts `amendment/appendix_c_implementation.md`, `amendment/appendix_g_scope.md`), held back from phase 0.
**Where**: `crates/piperine-language/tests/support/per_item.tsv`
**Depends on**: T441, T442, T443
**Requirement**: PROOF-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C368 (PROOF-03 AC 4): `text_decisions::proof03_ac4_feature_merges_appendix_c_2_3_g` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/text_decisions.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): c.2.3 and g.38 per item`

---

#### T445: Every complete example marked

**What**: Mark the remaining complete programs of `docs/spec/`; the guard of T44 checks them all.
**Where**: `crates/piperine-language/tests/spec_structure/complete_examples.rs`
**Depends on**: T441, T442, T443
**Requirement**: TEXT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `complete_examples::no_complete_example_is_unmarked` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/complete_examples.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): every complete example is checked`

---

#### T446: The Book: CD-121 to CD-127

**What**: State CD-121 to CD-127 in the Book as decided, each a row of `tests/book/decisions.tsv` held by a test.
**Where**: `docs/book/content.html`
**Depends on**: T441, T442, T443
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `claims_guard::every_decision_row_is_a_sentence_of_its_chapter` passes (`book`) for CD-121 to CD-127

**Tests**: the Book: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): cd-121 to cd-127`

---

#### T447: The Book: CD-128 to CD-134

**What**: State CD-128 to CD-134 in the Book as decided, each a row of `tests/book/decisions.tsv` held by a test.
**Where**: `docs/book/content.html`
**Depends on**: T446
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `claims_guard::every_decision_row_is_a_sentence_of_its_chapter` passes (`book`) for CD-128 to CD-134

**Tests**: the Book: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): cd-128 to cd-134`

---

#### T448: The Book: CD-135 to CD-141

**What**: State CD-135 to CD-141 in the Book as decided, each a row of `tests/book/decisions.tsv` held by a test.
**Where**: `docs/book/content.html`
**Depends on**: T447
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `claims_guard::every_decision_row_is_a_sentence_of_its_chapter` passes (`book`) for CD-135 to CD-141

**Tests**: the Book: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): cd-135 to cd-141`

---

#### T449: The Book: CD-142 to CD-148

**What**: State CD-142 to CD-148 in the Book as decided, each a row of `tests/book/decisions.tsv` held by a test.
**Where**: `docs/book/content.html`
**Depends on**: T448
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `claims_guard::every_decision_row_is_a_sentence_of_its_chapter` passes (`book`) for CD-142 to CD-148

**Tests**: the Book: `tests/book/`
**Gate**: Build; Run book
**Commit**: `docs(book): cd-142 to cd-148`

---

#### T485: The Book: amendment A4

**What**: The Book says what amendment A4 changed, where each chapter already teaches the subject (the Book is didactic: examples in their chapters, detail in the in-depth chapter): a nature and its capabilities with `v` as a function; the constants by their names; a device that takes an expression as a closure over its control nets and one that takes a waveform template; an operator and its operands; `InstanceMultiplicity` on a parallel device; and the rule of A4.7 where the chapters on dynamics and on events teach it: a value has no memory and a carrier has, a charge is a signal, `ddt(q)`, `cross(inp, inn)`, a limited junction, with the listings T495 already rewrote. Each listing is held by a test of `tests/book/` and a row of `inventory.tsv`. It is part of the Book review gate of T451.
**Where**: `docs/book/content.html`
**Depends on**: T449, T501
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Fable

**Done when**:

- [ ] `inventory_guard::every_listing_of_amendment_a4_has_its_row` passes (`book`)

**Tests**: the Book: `tests/book/inventory_guard.rs`
**Gate**: Build; Run book
**Commit**: `docs(book): natures, constants, devices and sources after a4`

---

#### T450: The Book's end state

**What**: A guard: no `.expect(`, no per-instance stream, no `$` path; every listing keeps its `inventory.tsv` row.
**Where**: `tests/book/inventory_guard.rs`
**Depends on**: T485
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C358 (TEXT-03 AC 1): `inventory_guard::text03_ac1_feature_merges_book_state_cd_121_cd` passes (`book`)

**Tests**: the Book: `tests/book/inventory_guard.rs`
**Gate**: Build; Run book
**Commit**: `test(book): the book after spec-closure`

---

#### T451: Republish the artifacts; the user's Book review

**What**: Rebuild the Book and the Spec, republish both Claude artifacts (slugs in memory), and wait for the user's Book review; the review's words go into the Handoff.
**Where**: `docs/book/build.py`
**Depends on**: T450
**Requirement**: TEXT-03
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C359 (TEXT-03 AC 2): shown by its walk (Checks)

**Tests**: walk: the artifacts and the user's review
**Gate**: Build; Run book
**Commit**: `docs(book): republished for review`

---

#### T452: `GAPS.md` and `ROADMAP.md`

**What**: `GAPS.md` lists none of the 48 rows in scope, gives each of the 35 outside rows its owner, its counts match its rows; `ROADMAP.md` follows.
**Where**: `GAPS.md`
**Depends on**: T445, T444
**Requirement**: PROOF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C369 (PROOF-04 AC 1): `repository_records::proof04_ac1_feature_merges_gaps_md_list_no_row` passes (`guards-suite`)

**Tests**: integration: `crates/piperine-repository-guards/tests/suite/repository_records.rs`
**Gate**: Build; Run guards-suite
**Commit**: `docs: gaps and roadmap after spec-closure`

---

#### T453: Appendix G and the `MD` entries

**What**: Check that Appendix G records G1 and G2 with the answers (T333) and closes G.67 and G.68 (T154, T303), which it lands none of; `.specs/STATE.md` holds the decisions of this feature as `MD-95` and following.
**Where**: `.specs/STATE.md`
**Depends on**: T452
**Requirement**: PROOF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C370 (PROOF-04 AC 2): `repository_records::proof04_ac2_feature_merges_appendix_g_record_g1_g2` passes (`guards-suite`)

**Tests**: integration: `crates/piperine-repository-guards/tests/suite/repository_records.rs`
**Gate**: Build; Run guards-suite
**Commit**: `docs(specs): spec-closure decisions in state`

---

#### T454: The compatibility ledger closed

**What**: Every row of the four tables and of "Not a change" names its pinning test; the guard adds that no row is empty.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T453
**Requirement**: COMPAT-01, COMPAT-02
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C372 (COMPAT-01 AC 1): `compatibility::compat01_ac1_hold_row_four_tables_below_test_source` passes (`lang-spec`)
- [ ] C375 (COMPAT-02 AC 1): `compatibility::compat02_ac1_keep_outcome_program_not_change_list_below` passes (`lang-spec`)

**Tests**: integration: `crates/piperine-language/tests/spec_structure/compatibility.rs`
**Gate**: Build; Run lang-spec
**Commit**: `test(lang): every compatibility row is pinned`

---

#### T455: The censuses held

**What**: Each phase's census (`compat/phase-N.md`) was written before its code, and no unlisted change passed a phase; the record is checked against git (each census commit precedes its phase's first code commit).
**Where**: `.specs/features/spec-closure/compat/summary.md`
**Depends on**: T454
**Requirement**: COMPAT-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] C373 (COMPAT-01 AC 2): shown by its walk (Checks)
- [ ] C374 (COMPAT-01 AC 3): shown by its walk (Checks)

**Tests**: walk: the census commits against git
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): the spec-closure censuses`

---

#### T456: Close phase 11: what changed is what was listed

**What**: Run every target the phase touched; each test whose outcome changed against the census is a row of `compat/phase-11.md` and of `compat_ledger.tsv` with its pinning test; the refusal rows the ledger gives this phase are gone and `unswept_count.txt` is re-pinned to the new count.
**Where**: `crates/piperine-language/tests/support/compat_ledger.tsv`
**Depends on**: T418, T419, T420, T421, T431, T432, T433, T434, T435, T436, T437, T439, T440, T451, T455
**Requirement**: COMPAT-01, REF-10
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] `compatibility::every_filled_row_names_a_test_that_exists` passes (`lang-spec`)
- [ ] `the_unswept_count_only_shrinks` passes (`lang-refusals`)
- [ ] `the_ledger_names_every_row_of_the_table_once` passes (`lang-refusals`)

**Tests**: the compatibility and refusal guards
**Gate**: Build; Run lang-spec; Run lang-refusals
**Commit**: `test(lang): phase 11 of spec-closure pinned`

---

### Phase 12: Fable simplification review

#### T457: Fable: the simplification review

**What**: Fable reads `git diff main...HEAD` and `docs/spec/` with the refinement's adversarial brief (`/var/tmp/spec-closure/BRIEF.md`, the critic's instructions of `rounds/`): every rule that is not a principle, a table row or one of the thirteen exceptions; every construct not stated as types plus capabilities; any special case or deferral. Each finding goes to `simplification-review.md` with a proposed fix task.
**Where**: `.specs/features/spec-closure/simplification-review.md`
**Depends on**: T456
**Requirement**: EXC-01
**Touches**: front end
**Executor**: Fable

**Done when**:

- [ ] simplification-review.md lists each finding with its location and a fix task, or says none

**Tests**: review: Fable (no code layer)
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure simplification review`

---

#### T458: Fix the simplification findings

**What**: Placeholder: replaced, before it starts, by one task per finding of T457, each with its own test and commit; a finding the user declines is recorded with his words.
**Where**: `.specs/features/spec-closure/simplification-review.md`
**Depends on**: T457
**Requirement**: EXC-01
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] every finding of simplification-review.md names its closing commit and test
- [ ] `exceptions::*` pass (`lang-spec`)

**Tests**: per finding, the matrix row of the layer it touches
**Gate**: Build; Run lang-spec
**Commit**: `fix: the simplification findings of spec-closure`

---

#### T538: Delete `Expression::Default`

**What**: Nothing produces `Expression::Default` since 057cce39c (`v-merge-4f2`, non-blocking 3). The variant is deleted from `piperine-ir`, the transpiler and the plan, with its printer, parser and check arms.
**Where**: `crates/piperine-ir/src/`, `crates/piperine-transpile/src/`, `crates/piperine-plan/src/`
**Depends on**: T457
**Requirement**: EXC-01
**Touches**: front end
**Owner**: Fable simplification lane
**Executor**: Sonnet

**Done when**:

- [ ] no `Expression::Default` remains in the workspace (`ir-model`, `plan-shape`, `transpile-print`)

**Tests**: integration: the existing `ir-model`, `plan-shape` and `transpile-print` targets
**Gate**: Build; Run ir-model; Run plan-shape; Run transpile-print
**Commit**: `refactor(ir): delete expression default`

---

#### T560: One float-width path in the checker

**What**: T528 made a float literal's width an inference variable, settled by one write (`FloatVariables::choose`). Shape-based paths written before it remain and do the same work a second way (`v4g-infer` notes): the negated-literal case of `types/value/expression.rs`, `literal_last`, `WaitingForm::Float`, and `takes`, which settles a width as a side effect when it returns `false`. Each goes, or is shown to be the inference variable's own rule; `takes` settles nothing when it refuses.
**Where**: `crates/piperine-language/src/types/value/float_variables.rs`
**Depends on**: T457
**Requirement**: EXC-01
**Touches**: front end
**Owner**: Fable simplification lane
**Executor**: Sonnet

**Done when**:

- [ ] no `literal_last` and no `WaitingForm::Float` remain, and `takes` writes no width when it returns `false` (`lang-types-values`)
- [ ] the T528 and T534 tests pass unchanged (`lang-types-values`, `parity-values`)

**Tests**: integration: the existing `lang-types-values` and `parity-values` targets
**Gate**: Build; Run lang-types-values; Run parity-values
**Commit**: `refactor(lang): one float width path in the checker`

---

### Phase 13: Fable correctness and bug review

#### T459: Fable: the correctness review

**What**: Fable reviews `git diff main...HEAD` for correctness and bugs (wrong results, unsound checks, panics on user paths, missed cases of a rule, tests looser than their criterion); each finding goes to `correctness-review.md` with a failing test to write and a fix task.
**Where**: `.specs/features/spec-closure/correctness-review.md`
**Depends on**: T458
**Requirement**: PROOF-04
**Touches**: front end
**Executor**: Fable

**Done when**:

- [ ] correctness-review.md lists each finding with its location, a failing test and a fix task, or says none

**Tests**: review: Fable (no code layer)
**Gate**: Build; Run lang-spec
**Commit**: `docs(specs): spec-closure correctness review`

---

#### T460: Fix the correctness findings

**What**: Placeholder: replaced, before it starts, by one task per finding of T459, each with the failing test first and its commit.
**Where**: `.specs/features/spec-closure/correctness-review.md`
**Depends on**: T459
**Requirement**: PROOF-04
**Touches**: front end
**Executor**: Sonnet

**Done when**:

- [ ] every finding of correctness-review.md names its closing commit and the test that failed before it

**Tests**: per finding, the matrix row of the layer it touches
**Gate**: Build; Run lang-spec
**Commit**: `fix: the correctness findings of spec-closure`

---

### Phase 14: Final verification

#### T461: The full gate, once

**What**: The three stages of `CLAUDE.md`'s gate, none twice: the Build line with the `--no-run` lines of `examples/buck/README.md`, `cargo test --workspace` once (ngspice on `PATH`), the buck stage; then `check_proofs.py spec-closure`.
**Where**: `.specs/features/spec-closure/proofs.md`
**Depends on**: T460
**Requirement**: PROOF-04
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] C371 (PROOF-04 AC 3): shown by its walk (Checks)

**Tests**: the full gate
**Gate**: Build
**Commit**: `docs(specs): spec-closure proofs at head`

---

#### T462: The Verifier

**What**: An Opus Verifier who wrote no task judges every check (`verification.md`); findings are fixed by Sonnet for three rounds, then by Opus; `validate_verification.py` exits 0.
**Where**: `.specs/features/spec-closure/verification.md`
**Depends on**: T461
**Requirement**: PROOF-04
**Touches**: front end
**Executor**: Opus

**Done when**:

- [ ] `validate_verification.py spec-closure` exits 0

**Tests**: the Verifier (validate.md)
**Gate**: Build
**Commit**: `docs(specs): spec-closure verified`

---

## The twenty-one refusal rows no sub-family names (REF-10 AC 4)

Each row with the outcome design item D-1 expects and the task that empties it; the outcome is confirmed at its raise site, and `refusal_ledger.tsv` holds every one of the 522 rows the same way.

| Family | Row | Outcome | Task |
| --- | --- | --- | --- |
| Value | `ComparisonOfValuesThatAreNeither…` | `E0180` | T302 |
| Value | `IsEmptyOfRangeWithMissingBound` | implemented | T302 |
| Value | `LengthOrBoundThatIsNotInteger` | `E0180` | T302 |
| Value | `MethodOutsideCatalogue` | `E0161` | T302 |
| Value | `NameOfWhichHasFieldsUsedAs` | `E0161` | T302 |
| Value | `NameWithNoValueHere` | `E0161` | T302 |
| Value | `NodeOfChildReadAsValue` | `E0180` | T302 |
| Value | `PatternOtherThanNameOrTupleOf` | implemented | T302 |
| Value | `PatternWithFieldsThatNamesNoVariant` | `E0161` | T302 |
| Value | `PrimitiveWithNoSignatureRow` | deleted (every primitive has a signature) | T192 |
| Value | `ResolvedCarrierWhoseDriveTypeHasNo` | `E0187` | T302 |
| Value | `ThatReadsParam` | implemented (T1) | T302 |
| Value | `TuplePatternOverValueThatIsNot` | `E0180` | T302 |
| Value | `ValueThatIsNotArray` | `E0180` | T302 |
| Value | `IndexOfValueThatIsNotArray` | `E0180` | T302 |
| Value | `WhereThatIsNotBool` | `E0318` | T302 |
| Analog | `GeneratedNodeOutsideGenerationThatDeclaresIt` | implemented (F7.1) | T303 |
| Analog | `IndexOfValueThatIsNoArray` | `E0180` | T303 |
| Analog | `MethodOnThisReceiver` | `E0230` | T303 |
| Analog | `ThatIsNotConstantOrParam` | `E0458` (`delay` `max`, `convolve` tolerances; the `cross` tolerance left it in T228, which raises `E0444`) | T227 |
| Digital | `TargetThatIsNotCarrierOfThis` | `E0222` | T343 |

---


## Checks

One check per acceptance criterion of spec.md and per edge case, in the spec's order. A `run` proof names the line the target prints when the test passes; the task that writes the test gives it that name (module = the test file of its `Tests` field).

**C1** - WHEN the `psd` of a `noise` calls a `fn`, reads a `let` that calls one, binds an `Option` with `if let`, or reads `multiplicity()` THEN the system SHALL check, elaborate and run the module, and the `noise` analysis SHALL give the density the same expression gives written inline. (SM-01, AC 1)
Proof: run parity-behavior | test noise_density::sm01_ac1_psd_noise_calls_fn_reads_let_calls ... ok

**C2** - The system SHALL compile every design of AC 1 without a `rustc` error and without `P0001`. (SM-01, AC 2)
Proof: run parity-behavior | test noise_density::sm01_ac2_compile_design_ac_1_without_rustc_error ... ok

**C3** - WHEN `ddx(e, p)` is taken of an `e` that reads the result of a `limit` THEN the system SHALL give the derivative with `limit` transparent, and SHALL NOT report `P0004`. (SM-02, AC 1)
Proof: run lang-elab-analog | test named_results::sm02_ac1_ddx_e_p_taken_e_reads_result ... ok

**C4** - WHEN the result of one instance is read by two expressions of its placer THEN both reads SHALL be the same value and `Ir::check` SHALL accept the body. (SM-02, AC 2)
Proof: run lang-elab-analog | test named_results::sm02_ac2_result_one_instance_read_two_expressions_placer ... ok

**C5** - WHEN the host names `Top.g.id` and `id` is a named `let` at the top level of the body or of the `analog` block of `g`, of a type with `Repr` THEN `--print`, a table column and a record SHALL give its value at the accepted solution. (SM-03, AC 1)
Proof: run api-session | test operating_point_lets::sm03_ac1_host_names_top_g_id_id_named ... ok

**C6** - IF the path names a `let` of a nested block or a `let` of an elaboration-value type THEN the system SHALL report `E0801`. (SM-03, AC 2)
Proof: run api-session | test operating_point_lets::sm03_ac2_path_names_let_nested_block_let_elaboration ... ok

**C7** - WHEN an `analog` `let` has the name of a param, a port, a signal or a body `let` of its module THEN the path SHALL name the item of the body and the shadowing `let` SHALL be listed only under `<instance>.analog.<name>` (amended by SM-24, the coordinator's ruling of 2026-12-22). (SM-03, AC 3; amended by SM-24)
Proof: run ir-model | test observables::sm03_ac3_analog_let_has_name_param_port_signal ... ok

**C8** - WHEN one block binds a name twice THEN the metadata SHALL list it once, with the value of its last binding. (SM-03, AC 4)
Proof: run ir-model | test observables::sm03_ac4_one_block_binds_name_twice_metadata_list ... ok

**C9** - WHEN a placement binds an array param with a value that reads a param or a body `let` of the placer (`den: [1.0, r * c]`) THEN the system SHALL elaborate and run it, the value fixed at stage `param`. (SM-04, AC 1)
Proof: run lang-elab-structure | test bound_params::sm04_ac1_placement_binds_array_param_value_reads_param ... ok

**C10** - IF a bound param value reads anything later than `param` THEN the system SHALL report `E0321`, or `E0323` when what it reads is an `analysis`-stage function. (SM-04, AC 2)
Proof: run lang-types-modules | test bound_values::sm04_ac2_bound_param_value_reads_anything_later_than ... ok

**C11** - WHEN `ddx` is taken through a `fn` whose body has `while`, `loop`, `break`, `continue`, an early `return`, a pattern `let`, `if let`, or a field or element assignment THEN the system SHALL give the forward tangent of the computation as it ran, equal to the closed form the test states. (SM-05, AC 1)
Proof: run ir-model | test tangents::sm05_ac1_ddx_taken_through_fn_whose_body_has ... ok

**C12** - WHEN that `fn` emits a record THEN the record SHALL be written once per evaluation, not once more for the derivative. (SM-05, AC 2)
Proof: run ir-model | test tangents::sm05_ac2_fn_emits_record_record_written_once_per ... ok

**C13** - WHEN a module with a const generic `N` declares `c: [f64; N * (N + 1) / 2]` and is placed with `N = 3` and six values THEN the system SHALL elaborate and run it. (SM-06, AC 1)
Proof: run lang-elab-structure | test bound_params::sm06_ac1_module_const_generic_n_declares_c_f64 ... ok

**C14** - IF the placement of AC 1 gives five values THEN the system SHALL report `E0180` naming both lengths. (SM-06, AC 2)
Proof: run lang-types-generics | test generics::sm06_ac2_placement_ac_1_gives_five_values_report ... ok

**C15** - WHILE a length is read inside a generic definition the system SHALL hold two lengths to be the same type only when they are the same expression token for token. (SM-06, AC 3)
Proof: run lang-types-generics | test generics::sm06_ac3_while_length_read_inside_generic_definition_hold ... ok

**C16** - WHEN `sens` asks the derivative of a param through an instance with a `CONVOLUTION` term THEN the analog solver SHALL return it, equal to the finite difference within `ToleranceContract`, and SHALL NOT fail naming L102. (SM-07, AC 1)
Proof: run parity-behavior | test convolve::sm07_ac1_sens_asks_derivative_param_through_instance_convolution ... ok

**C17** - WHEN the input `x` or the `steady` of a `convolve` calls a closure or binds an `Option` THEN the system SHALL check, elaborate and run it. (SM-08, AC 1)
Proof: run lang-elab-analog | test convolve::sm08_ac1_input_x_steady_convolve_calls_closure_binds ... ok

**C18** - IF the `second_integral`, the `steady` or the `response` of a `convolve` has a content stage later than `analysis` THEN the system SHALL report `E0458`. (SM-08, AC 2)
Proof: run lang-types-analog | test convolve::sm08_ac2_second_integral_steady_response_convolve_has_content ... ok

**C19** - WHEN the initial value of a carrier is a `match` over an enum param THEN the carrier SHALL start at the value of the arm the param selects. (SM-09, AC 1)
Proof: run lang-elab-digital | test initial_values::sm09_ac1_initial_value_carrier_match_over_enum_param ... ok

**C20** - WHEN an initial value written in generation reads both the loop variable and a param THEN each element SHALL start at its own value. (SM-09, AC 2)
Proof: run lang-elab-structure | test generation::sm09_ac2_initial_value_written_generation_reads_both_loop ... ok

**C21** - WHEN an operand of a module with a result reads a flow probe of a branch of the placer (`ddt(l * i(p, n))`, a user operator `scaled(2000.0 * i(vin, mid))`) THEN the system SHALL check, elaborate and run it, and `op`, `dc` and a transient SHALL give the closed-form values the test states. (SM-10, AC 1)
Proof: run parity-behavior | test flow_inputs::sm10_ac1_value_input_placement_reads_flow_probe_behavior_voltage_source ... ok

**C22** - WHEN `ac` runs such a design THEN the expression SHALL be linearized in the sensed flow, its small-signal gain equal to the closed form. (SM-10, AC 2)
Proof: run parity-behavior | test flow_inputs::sm10_ac2_ac_runs_the_design_source_linearized_in_the_flow ... ok

**C23** - WHEN `let v1 = VoltageSource { dc: Some(1.0) }(a, gnd, None);` is placed THEN the host SHALL read `i(v1)`, sweep `v1.dc` in a `dc` analysis and name `v1` as the input of a transfer, as for any other module (SM-20 AC 2 restates this for the source's final signature). (SM-11, AC 1)
Proof: run api-session | test value_input_instances::sm11_ac1_let_voltage_source_dc_some_1_0 ... ok

**C24** - The system SHALL keep the path and the branch currents of an operator bound by a `let`, and of a device that still lists a value type before CALL-06 lands, in the metadata whatever the plan fuses, and SHALL NOT report `E0801` for them. (SM-11, AC 2)
Proof: run plan-circuit | test fusion_names::sm11_ac2_keep_path_branch_currents_instance_value_input ... ok

**C25** - WHEN `signal history: Bit<[f64; 4]>` is read as `history[k]` in an `analog` block THEN the system SHALL compile the design without a `rustc` error and give the element's value. (SM-12, AC 1)
Proof: run transpile-analog | test carrier_elements::sm12_ac1_signal_history_bit_f64_4_read_history ... ok

**C26** - WHEN `out[k] = x;` is written in a `fn` with `out` a local array THEN the system SHALL assign the element and SHALL NOT report `E0900`. (SM-12, AC 2)
Proof: run lang-elab-values | test element_assignment::sm12_ac2_out_k_x_written_fn_out_local ... ok

**C27** - WHEN the input of a `ddt` is under an `if` whose condition or arms read a body `let` that calls a function or binds an `Option` THEN the system SHALL check, elaborate and run it, and the result SHALL equal the same expression written inline. (SM-13, AC 1)
Proof: run parity-behavior | test derivative::sm13_ac1_input_ddt_under_whose_condition_arms_read ... ok

**C28** - WHEN `p.unwrap()` is called on an `Option` param or local with no guard in the same expression THEN the system SHALL compile it without a `rustc` error and give the payload of `Some`. (SM-14, AC 1)
Proof: run transpile-analog | test option_unwrap::sm14_ac1_p_unwrap_called_option_param_local_no ... ok

**C29** - IF the value is `None` in a run THEN the run SHALL fail with `E0105` naming the instance and the time. (SM-14, AC 2)
Proof: run transpile-analog | test option_unwrap::sm14_ac2_value_none_run_run_fail_e0105_naming ... ok

**C30** - WHEN the argument of `at(..)` holds a `let`, an `if` or a `match` over discrete values THEN the system SHALL arm `at` at the value of that expression and re-arm it as §13 rule 4 states. (SM-15, AC 1)
Proof: run lang-elab-digital | test at_arguments::sm15_ac1_argument_holds_let_match_over_discrete_values ... ok

**C31** - WHEN `a % b` is computed on `f64` in `analog`, in a reaction and in a const context THEN the system SHALL give the truncated remainder, equal in the three, and under `ddx` the derivative `∂a − ∂b · trunc(a / b)`. (SM-16, AC 1)
Proof: run parity-values | test fixes::sm16_ac1_b_computed_f64_analog_reaction_const_context ... ok

**C32** - WHEN the value bound to a param of a placed module, or a `const`, calls a library function that calls an `f64` method (`.sin()`, `.ln()`) THEN the system SHALL evaluate it at elaboration, bit for bit equal to the same call in a run (EVAL-09). (SM-17, AC 1)
Proof: run parity-values | test fixes::sm17_ac1_value_bound_param_placed_module_const_calls ... ok

**C33** - The system SHALL declare in `std::core` the intrinsic function `last_accepted<N: Continuous>(a: N, b: N?) -> f64?` with `#[stage(solve)]` on its result: the potential of the branch at the last accepted time point (amendment A4: a function over a carrier; until sub-phase 7d it is the intrinsic module `last_accepted(x: f64) -> f64?`). (SM-18, AC 1)
Proof: run lang-std | test library::sm18_ac1_declare_std_core_function_last_accepted_over_carrier ... ok

**C34** - WHEN the analysis has no time (`op`, `dc`, `ac`, `noise`, `sens`) or a transient solves its operating point THEN `last_accepted(x)` SHALL be `None`. (SM-18, AC 2)
Proof: run solver-transient | test last_accepted::sm18_ac2_analysis_has_no_time_op_dc_ac ... ok

**C35** - WHEN a transient solves its time point `n ≥ 1` THEN `last_accepted(x)` SHALL be `Some` of the value `x` had at the last solution of point `n − 1`, the operating point being point 0 (so the first step reads the DC solution). (SM-18, AC 3)
Proof: run solver-transient | test last_accepted::sm18_ac3_transient_solves_time_point_n_1_last ... ok

**C36** - WHEN a step is rejected and retried, or the integrator takes its internal TR stage THEN the value SHALL stay that of the last accepted point, and reading it SHALL NOT make a jump or restart the integrator (§15.2). (SM-18, AC 4)
Proof: run solver-transient | test last_accepted::sm18_ac4_step_rejected_retried_integrator_takes_internal_tr ... ok

**C37** - WHEN `ddx` is taken of an expression that reads `last_accepted(x)` THEN its tangent SHALL be 0 against every leaf, and its result SHALL have no direct dependence on `x` (§8.3.5), so a charge defined from its own last value (`charge(q) +> f(last_accepted(q), ..);`) is legal feedback. (SM-18, AC 5)
Proof: run lang-elab-analog | test last_accepted::sm18_ac5_ddx_taken_expression_reads_last_accepted_x ... ok

**C39** - IF `last_accepted` is called with an `f64` expression in the place of the carrier THEN the system SHALL report `E0187`, and WHEN a `fn` or a closure that receives a carrier calls it THEN the system SHALL accept it. (SM-18, AC 7)
Proof: run lang-types-analog | test analog::sm18_ac7_last_accepted_f64_e0187_fn_closure_over_carrier ... ok

**C40** - WHEN `Mos1`'s Meyer charge is written `q = q₋ + (v − v₋)(c + c₋)/2` with `last_accepted` of the charge signal, of the branch and of the capacitance signal, starting at `c · v` when it is `None` THEN the `gate_charging` cell of T68 SHALL match ngspice (`mos1load.c` 778-822) within `ToleranceContract`. (SM-18, AC 8)
Proof: run parity-behavior | test last_accepted::sm18_ac8_mos1_s_meyer_charge_written_q_q ... ok

**C41** - The system SHALL resolve every name of a model to a keyword of Appendix A or to a declaration of a crate, `std` included. (NAME-01, AC 1)
Proof: run lang-pom | test resolve::name01_ac1_resolve_name_model_keyword_appendix_declaration_crate ... ok

**C42** - WHEN an item is provided by the engine THEN `std` SHALL declare it `extern "intrinsic"` (a `struct`, a `trait`, a `fn`, a method or a `module`) with its full signature. (NAME-01, AC 2)
Proof: run lang-pom | test resolve::name01_ac2_item_provided_engine_std_declare_extern_intrinsic ... ok

**C43** - IF `extern "intrinsic"` or `#[stage]` is written outside `std` THEN the system SHALL report `E0125`. (NAME-01, AC 3)
Proof: run lang-pom | test resolve::name01_ac3_extern_intrinsic_stage_written_outside_std_report ... ok

**C44** - WHEN a `std` item is named by its short name, by its full path or through a re-export THEN the system SHALL treat the three as the same item (`potential(n)` and `std::core::solve::potential(n)`). (NAME-01, AC 4)
Proof: run lang-pom | test resolve::name01_ac4_std_item_named_short_name_full_path ... ok

**C45** - WHEN a local item or binding has the name of a prelude item (`Nature`, `str`, `bool`, `u8`) THEN the system SHALL shadow the prelude item as §3.4.8 does for any import. (NAME-01, AC 5)
Proof: run lang-pom | test resolve::name01_ac5_local_item_binding_has_name_prelude_item ... ok

**C46** - The system SHALL declare `bool`, `str`, `Event`, `UInt<const N: usize>`, `Int<const N: usize>` and `Float<const N: usize>` as intrinsic structs of `std::core`. (NAME-02, AC 1)
Proof: run lang-std | test library::name02_ac1_declare_bool_str_event_uint_const_n ... ok

**C47** - WHEN a model writes `uN`, `iN`, `fN`, `usize` or `isize` THEN the system SHALL resolve it as the prelude name of `UInt<N>`, `Int<N>`, `Float<N>`, `UInt<64>` or `Int<64>`, and the POM SHALL keep the name as written. (NAME-02, AC 2)
Proof: run lang-pom | test resolve::name02_ac2_model_writes_un_fn_usize_isize_resolve ... ok

**C48** - IF a crate other than `std` writes an `impl` of an intrinsic trait (`Nature`, `Fn`, `Integer`, `RecordValue`, `TableRow`, `As`, `Changes`, `Shared`, `Conserved`) THEN the system SHALL report `E0187`. (NAME-03, AC 1)
Proof: run lang-types-generics | test traits::name03_ac1_crate_other_than_std_writes_impl_intrinsic ... ok

**C49** - The system SHALL give an engine impl for exactly four traits: `Fn`, `RecordFields`, `Probe`, and `Nature` as the consequence of a `nature` declaration; `Discrete<V>`, `Potential<Q>` and `Flow<Q>` SHALL be impls written as MSL text, and `Continuous` and `Conservative` blanket impls of `std` (amendment A4). (NAME-03, AC 2)
Proof: run lang-types-generics | test traits::name03_ac2_give_engine_impl_exactly_four_traits_fn ... ok

**C50** - WHEN a tuple, an array, a struct or an enum has every part implementing `RecordValue` THEN the system SHALL accept it as a record field with no `#[derive]` (`(u8, str)`, `[str; 2]`, `Option<str>`, a struct with a text field). (NAME-03, AC 3)
Proof: run lang-types-values | test records::name03_ac3_tuple_array_struct_enum_has_part_implementing ... ok

**C51** - IF a generic parameter list repeats a name THEN the system SHALL report `E0162`. (NAME-03, AC 4)
Proof: run lang-types-generics | test generics::name03_ac4_generic_parameter_list_repeats_name_report_e0162 ... ok

**C52** - WHEN a probe call (a call of `potential`, of `flow`, or of a function whose body is one such call, as `v` and `i` are) is checked against a `P: Probe` bound THEN the system SHALL take it as the reference to its branch, and anywhere else as its `f64` value, so that `let x = v(a); ddx(e, x)` is `E0451`. (NAME-03, AC 5)
Proof: run lang-types-analog | test analog::name03_ac5_probe_call_checked_against_p_probe_bound ... ok

**C53** - The system SHALL declare `changed`, `prev` in `Changes<V>`, `others` in `Shared<V>` and `inflow` in `Conserved`, implemented in `std` for `N: Discrete<V>`, `N: Resolve<X, V>` and `N: Conservative`. (NAME-04, AC 1)
Proof: run lang-std | test library::name04_ac1_declare_changed_prev_changes_v_others_shared ... ok

**C54** - WHEN `changed()` or `prev()` is called on a field or an element of a discrete carrier, or on a param name THEN the system SHALL accept the call and give the change or the previous value of that part. (NAME-04, AC 2)
Proof: run lang-elab-digital | test carrier_methods::name04_ac2_changed_prev_called_field_element_discrete_carrier ... ok

**C55** - IF a carrier method is called on a receiver with no impl THEN the system SHALL report `E0230` (`changed`, `prev` on a node), `E0224` (`others` on a one-driver carrier), `E0243` (`inflow` on what is no port or has no flow) or `E0211` (an array of carriers or a bundle). (NAME-04, AC 3)
Proof: run lang-types-carriers | test carrier_methods::name04_ac3_carrier_method_called_receiver_no_impl_report ... ok

**C56** - WHEN a probe or a carrier method is applied to a value whose type is a parameter `N` inside a generic module THEN the system SHALL check it in the definition against the bounds of `N` (`Continuous`, `Conservative`, `Potential<Q>`, `Flow<Q>`, `Discrete<V>`), and SHALL report `E0187` there when `N` has no bound that gives the use (amendment A4 reverses CD-2). (NAME-04, AC 4)
Proof: run lang-types-generics | test generic_modules::name04_ac4_probe_carrier_method_checked_definition_bounds_n ... ok

**C57** - WHEN a nature has several `impl Resolve<X, V>` THEN a drive SHALL pick its impl by the type it drives, two driven types on one carrier SHALL be `E0225`, and a literal several impls accept SHALL be `E0181`. (NAME-04, AC 5)
Proof: run lang-types-carriers | test carriers::name04_ac5_nature_has_several_impl_resolve_x_v ... ok

**C58** - WHEN `gnd` is read where a value name is read, in a `fn` included THEN the system SHALL take it as the reference node of every continuous nature. (NAME-05, AC 1)
Proof: run lang-elab-analog | test ground::name05_ac1_gnd_read_where_value_name_read_fn ... ok

**C59** - IF an item of any kind, a port, a signal, a `let`, a param, a function or closure parameter, a loop variable or a pattern binding is named `gnd` THEN the system SHALL report `E0457`. (NAME-05, AC 2)
Proof: run lang-pom | test resolve::name05_ac2_item_any_kind_port_signal_let_param ... ok

**C60** - WHEN a struct field or an enum variant is named `gnd` THEN the system SHALL accept it. (NAME-05, AC 3)
Proof: run lang-msl | test parser::name05_ac3_struct_field_enum_variant_named_gnd_accept ... ok

**C61** - WHEN a model writes `v(gnd, a)` THEN the system SHALL give the negated potential of `a`, and WHEN it writes `v(gnd)` THEN the system SHALL give `0.0`. (NAME-05, AC 4)
Proof: run lang-elab-analog | test ground::name05_ac4_model_writes_v_gnd_give_negated_potential ... ok

**C62** - IF an analog design has a node with no path to `gnd` THEN the operating point SHALL fail with `E0503`. (NAME-05, AC 5)
Proof: run api-analyses | test ground::name05_ac5_analog_design_has_node_no_path_gnd ... ok

**C63** - WHEN `x.f(..)` is called with `x: T` THEN the system SHALL take the first rank that has a candidate: the inherent `impl`s of `T`, then the traits implemented for `T` by an `impl` the calling crate can see, whether or not the trait is in scope. (NAME-06, AC 1)
Proof: run lang-types-generics | test lookup::name06_ac1_x_f_called_x_t_take_first ... ok

**C64** - WHEN `x` is a reference that reads a value of type `V`, or an `Event` in a guard or a reaction body, which reads a `bool` THEN the system SHALL try the two ranks of the nature or of `Event` first and the two ranks of `V` or `bool` after. (NAME-06, AC 2)
Proof: run lang-types-generics | test lookup::name06_ac2_x_reference_reads_value_type_v_event ... ok

**C65** - IF one rank holds two candidates THEN the system SHALL report `E0164` naming both, and `Tr::f(x)` SHALL select one. (NAME-06, AC 3)
Proof: run lang-types-generics | test lookup::name06_ac3_one_rank_holds_two_candidates_report_e0164 ... ok

**C66** - IF two inherent `impl`s whose headers overlap (§3.7.6) declare one function name THEN the system SHALL report `E0162` at the second. (NAME-06, AC 4)
Proof: run lang-types-generics | test lookup::name06_ac4_two_inherent_impl_s_whose_headers_overlap ... ok

**C67** - WHEN a function named `changed`, `prev`, `others` or `inflow` is declared in an `impl` THEN the system SHALL accept it (`E0131` retired), and on a nature it SHALL hide the carrier method, still callable as `Changes::changed(x)`. (NAME-06, AC 5)
Proof: run lang-types-carriers | test carrier_methods::name06_ac5_function_named_changed_prev_others_inflow_declared ... ok

**C68** - WHEN `encode`, `decode` or `WIDTH` is used on a concrete type that implements `Repr` THEN the system SHALL resolve it by this lookup. (NAME-06, AC 6)
Proof: run lang-types-generics | test lookup::name06_ac6_encode_decode_width_used_concrete_type_implements ... ok

**C69** - WHEN a trait impl exists in a crate the calling crate does not depend on THEN the system SHALL NOT count it as a candidate. (NAME-06, AC 7)
Proof: run lang-types-generics | test lookup::name06_ac7_trait_impl_exists_crate_calling_crate_does ... ok

**C70** - The system SHALL declare `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` (each `<Rhs = Self, Out = Self>`) and `PartialOrd::{lt, le, gt, ge}` in `std::traits`, and SHALL type every operator as a call of its trait function. (NAME-07, AC 1)
Proof: run lang-types-values | test operators::name07_ac1_declare_add_sub_mul_div_rem_neg ... ok

**C71** - WHEN a model implements an operator trait for a type of its crate THEN the operator SHALL call that impl in a reaction, in `analog`, in a const context and under `ddx`. (NAME-07, AC 2)
Proof: run lang-elab-values | test operators::name07_ac2_model_implements_operator_trait_type_crate_operator ... ok

**C72** - IF an operator is applied to operands with no impl THEN the system SHALL report `E0180` naming the missing impl, and inside a generic body the missing bound. (NAME-07, AC 3)
Proof: run lang-types-values | test operators::name07_ac3_operator_applied_operands_no_impl_report_e0180 ... ok

**C73** - WHEN `%` is applied to two floats of one width (`f16`, `f32`, `f64`, `f128`) THEN the system SHALL give the truncated remainder, with the derivative `∂a − ∂b · trunc(a / b)`. (NAME-07, AC 4)
Proof: run parity-values | test number_widths::name07_ac4_applied_two_floats_one_width_f16_f32 ... ok

**C74** - WHEN two `str` values are compared with `<`, `<=`, `>` or `>=` THEN the system SHALL order them lexicographically by code point. (NAME-07, AC 5)
Proof: run lang-elab-values | test values::name07_ac5_two_str_values_compared_order_them_lexicographically ... ok

**C75** - IF `<`, `<=`, `>` or `>=` is applied to two `bool` or two `Option<bool>` values THEN the system SHALL report `E0180` naming `PartialOrd`. (NAME-07, AC 6)
Proof: run lang-types-values | test operators::name07_ac6_applied_two_bool_two_option_bool_values ... ok

**C76** - WHEN two traits give one type a function of the same name THEN the IR function name SHALL include the trait and both SHALL compile. (NAME-07, AC 7)
Proof: run transpile-print | test generics::name07_ac7_two_traits_give_one_type_function_same ... ok

**C77** - IF two impls of one operator trait for one type have the same `Rhs` THEN the system SHALL report `E0187` at the second (H.10 rule 2), and IF two impls of one operator with different `Rhs` both take the operands THEN the system SHALL report `E0181`. (NAME-07, AC 8)
Proof: run lang-types-values | test operators::name07_ac8_two_impls_one_operator_differ_only_out ... ok

**C78** - WHEN every part of a tuple or an array implements a derivable trait (`PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`, `Debug`, `Default`, `Repr`, `RecordValue`, `TableRow`) THEN the tuple or array SHALL implement it. (NAME-08, AC 1)
Proof: run lang-types-generics | test traits::name08_ac1_part_tuple_array_implements_derivable_trait_partialeq ... ok

**C79** - The system SHALL give `()` every derivable trait, with a `Repr` of width 0, so that `() == ()` is `true`. (NAME-08, AC 2)
Proof: run lang-types-generics | test traits::name08_ac2_give_derivable_trait_repr_width_0_so ... ok

**C80** - WHEN a type whose `Repr` has width 0 (`()`, a unit struct, a single-variant enum, `[T; 0]`) is a carried type, a record field or a field of a `#[derive(Repr)]` struct THEN the system SHALL accept it, and a field of type `()` SHALL print `()`. (NAME-08, AC 3)
Proof: run lang-elab-digital | test zero_width::name08_ac3_type_whose_repr_has_width_0_unit ... ok

**C81** - IF `RecordValue` is written in a `#[derive]` THEN the system SHALL report `E0904`. (NAME-08, AC 4)
Proof: run lang-types-generics | test traits::name08_ac4_recordvalue_written_derive_report_e0904 ... ok

**C82** - The system SHALL resolve `MIN`, `MAX`, `BITS` on the integer types and `EPSILON`, `MIN_POSITIVE`, `MAX`, `MIN`, `INFINITY`, `NEG_INFINITY`, `NAN` on the float types (`u8::MAX`, `f64::EPSILON`). (NAME-09, AC 1)
Proof: run lang-elab-values | test values::name09_ac1_resolve_min_max_bits_integer_types_epsilon ... ok

**C83** - The system SHALL type every Appendix H method from its declared signature, with no row "typed by contract": `sum` by `Add` and `Zero`, `fold` by the expected type, `zip` by `IntoIterator<T>`, `and_then` by any `Fn` value. (NAME-09, AC 2)
Proof: run lang-types-values | test values::name09_ac2_type_appendix_h_method_declared_signature_no ... ok

**C84** - WHEN `parse_table`, `parse_hex`, `table_model`, `logic` or `matches_bits` is called THEN the system SHALL infer its const generics from the expected type and SHALL require its text arguments at stage `const` (`E0188`). (NAME-09, AC 3)
Proof: run lang-types-values | test values::name09_ac3_parse_table_parse_hex_table_model_logic ... ok

**C85** - The system SHALL type `x as T` as `As<T>::cast(x)`, with one `std` impl per row of §1.4.5 and an impl of `As<uN>` and `As<iN>` for every enum without fields. (NAME-10, AC 1)
Proof: run lang-types-values | test casts::name10_ac1_type_x_t_t_cast_x_one ... ok

**C86** - IF `x as T` has no impl THEN the system SHALL report `E0182`. (NAME-10, AC 2)
Proof: run lang-types-values | test casts::name10_ac2_x_t_has_no_impl_report_e0182 ... ok

**C87** - WHEN `x as T` is written with `x: T` THEN the system SHALL give `x` and the warning `W0101`. (NAME-10, AC 3)
Proof: run lang-types-values | test casts::name10_ac3_x_t_written_x_t_give_x ... ok

**C88** - The system SHALL declare `LogicalOr<Rhs = Self, Out = Self>` and `LogicalAnd<Rhs = Self, Out = Self>` in `std::traits`, each with one function whose right operand is a closure (`fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out`), and SHALL type `a || b` as `LogicalOr::logical_or(a, || b)` and `a && b` as `LogicalAnd::logical_and(a, || b)`. (NAME-11, AC 1)
Proof: run lang-std | test library::name11_ac1_declare_logicalor_rhs_self_out_self_logicaland ... ok

**C89** - WHEN `a || b` or `a && b` is evaluated with `a` and `b` of type `bool` THEN the system SHALL evaluate `b` only when `a` does not decide the result, by the body of `bool`'s impl, written in MSL (`i < n && xs[i] > 0` does not panic at `i == n`). (NAME-11, AC 2)
Proof: run lang-elab-values | test control::name11_ac2_b_b_evaluated_b_type_bool_evaluate ... ok

**C90** - WHEN `e1 || e2` is written with two `Event` values THEN the system SHALL give an `Event` that fires in a microstep when either fires, and a reaction on it SHALL run once in that microstep. (NAME-11, AC 3)
Proof: run lang-elab-digital | test digital::name11_ac3_e1_e2_written_two_event_values_give ... ok

**C91** - WHEN `e && c` is written with `e: Event` and `c: bool` THEN the system SHALL give an `Event` that fires when `e` fires and `c`, evaluated in that microstep, is true. (NAME-11, AC 4)
Proof: run lang-elab-digital | test digital::name11_ac4_e_c_written_e_event_c_bool ... ok

**C92** - WHEN an `Event` in a guard or a reaction body is the receiver or operand of a function its own type has no impl of (`!en.changed()`, `if a.rise() || busy { .. }`) THEN the system SHALL read it as the `bool` "fired in this microstep" and use `bool`'s impl (P2.8, the second rank of P1.9). (NAME-11, AC 5)
Proof: run lang-types-analog | test events::name11_ac5_event_guard_reaction_body_receiver_operand_function ... ok

**C93** - IF `!` is applied to an `Event`, or `&&` or `||` joins a `bool` on the left with an `Event`, outside a guard and a reaction body THEN the system SHALL report `E0180` naming the missing impl (`Not for Event`, `LogicalAnd<Event> for bool`), and SHALL NOT raise `E0440`. (NAME-11, AC 6)
Proof: run lang-types-analog | test events::name11_ac6_applied_event_joins_bool_left_event_outside ... ok

**C94** - WHEN a model implements `LogicalOr` or `LogicalAnd` for a type of its crate THEN `||` and `&&` SHALL call that impl, the right operand passed as a closure. (NAME-11, AC 7)
Proof: run lang-elab-values | test control::name11_ac7_model_implements_logicalor_logicaland_type_crate_call ... ok

**C95** - WHEN the Book's listings that write `on a.rise() || b.rise()`, `on d.changed() && en && !en.changed()` or `settle() || ev` are checked and run THEN each SHALL give the result it gives on `main`. (NAME-11, AC 8)
Proof: run book | test digital::name11_ac8_book_s_listings_write_rise_b_rise ... ok

**C96** - The system SHALL declare in `std` the trait `Try<T, R> { fn branch(self) -> ControlFlow<T, R>; }`, the enum `ControlFlow<C, B> { Continue(C), Break(B) }`, and `impl<T, U> Try<T, Option<U>> for Option<T>` with a body written in MSL. (NAME-12, AC 1)
Proof: run lang-std | test library::name12_ac1_declare_std_trait_try_t_r_fn ... ok

**C97** - The system SHALL give `x?` the meaning `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`, with `R` the result type of the enclosing function or closure. (NAME-12, AC 2)
Proof: run lang-types-values | test try_operator::name12_ac2_give_x_meaning_match_try_branch_x ... ok

**C98** - IF `?` is written in a function or a closure whose result type has no `Try` impl for the operand THEN the system SHALL report `E0180` naming the missing impl, and IF it is written outside a function and a closure THEN `E0185`. (NAME-12, AC 3)
Proof: run lang-types-values | test try_operator::name12_ac3_written_function_closure_whose_result_type_has ... ok

**C99** - WHEN a model implements `Try` for a type of its crate THEN `?` on a value of that type SHALL call that impl. (NAME-12, AC 4)
Proof: run lang-elab-values | test control::name12_ac4_model_implements_try_type_crate_value_type ... ok

**C100** - The system SHALL declare `Option<T>` in `std` as an enum with `#[derive(..)]`, its Appendix H.4 methods and its impls of `Try`, `Omittable` and `Lift` written in MSL, and SHALL state no rule for `Option` that it does not state for every enum. (NAME-13, AC 1)
Proof: run lang-std | test library::name13_ac1_declare_option_t_std_enum_derive_appendix ... ok

**C101** - The system SHALL lay `Option<T>` out by the derived-enum rule of §2: one tag level, true for `Some`, then `T`; the `Option` row of §2's table SHALL become a consequence of that rule. (NAME-13, AC 2)
Proof: run plan-shape | test composite_shape::name13_ac2_lay_option_t_out_derived_enum_rule ... ok

**C102** - WHEN `T?` is written in a type position (the type of a `let`, a field, a result, a parameter, a param, a generic argument, an `analog` `let`) THEN the system SHALL read it as `Option<T>`, and the POM SHALL keep it as written. (NAME-13, AC 3)
Proof: run lang-types-values | test options::name13_ac3_t_written_type_position_type_let_field ... ok

**C103** - WHEN `x as T?` is written THEN the system SHALL read the `?` as the operator applied to `x as T`. (NAME-13, AC 4)
Proof: run lang-msl | test parser::name13_ac4_x_t_written_read_operator_applied_x ... ok

**C104** - The system SHALL treat a value whose type has no `Repr` and is no `fn` pointer (a `str`, a closure, a template, an instance name, an `Iterator<T>`, an `Event`, a reference, or an aggregate with such a part) as an elaboration value with a finite set of leaves, each leaf a site of the source. (ELAB-01, AC 1)
Proof: run lang-elab-values | test elaboration_values::elab01_ac1_treat_value_whose_type_has_no_repr ... ok

**C105** - WHEN a closure is reassigned under a run-time `if`, reassigned inside a `while`, chosen by a param the host may set, or wraps itself in a run-time loop (`g = |x: u8| g(x) + i`) THEN the system SHALL run it and give the value the source semantics give (probes `m4.msl`, `q1c.msl`: 31 for `g(10)` at `n = 7`). (ELAB-01, AC 2)
Proof: run lang-elab-values | test closures::elab01_ac2_closure_reassigned_under_run_time_reassigned_inside ... ok

**C106** - WHEN a closure captures a local THEN the system SHALL capture the value the local had when the closure was made (`let k = 1; let f = |x| x + k; k = 5; f(1)` is 2). (ELAB-01, AC 3)
Proof: run lang-elab-values | test closures::elab01_ac3_closure_captures_local_capture_value_local_had ... ok

**C107** - IF a call chain through environments passes the call depth of Appendix C.2 THEN the run SHALL fail with `E0105`. (ELAB-01, AC 4)
Proof: run lang-elab-values | test closures::elab01_ac4_call_chain_through_environments_passes_call_depth ... ok

**C108** - WHEN an elaboration value chosen at run time is called, read, probed, emitted as a text, named as the probe of `ddx`, or is the target of a commit the module drives THEN the system SHALL dispatch on its selector and evaluate the arguments once, before the dispatch. (ELAB-02, AC 1)
Proof: run lang-elab-values | test elaboration_values::elab02_ac1_elaboration_value_chosen_run_time_called_read ... ok

**C109** - WHEN `mem[addr as usize] <- 7;` is written with `addr` a signal THEN the system SHALL commit to the element the index selects. (ELAB-02, AC 2)
Proof: run lang-elab-digital | test commits::elab02_ac2_mem_addr_usize_7_written_addr_signal ... ok

**C110** - IF the index of a dispatched commit or read is out of range in the run THEN the run SHALL fail with `E0105`, a literal index (`xs[7] <- 7;`) included. (ELAB-02, AC 3)
Proof: run lang-elab-digital | test commits::elab02_ac3_index_dispatched_commit_read_out_range_run ... ok

**C111** - WHEN a guarded commit `if D > 0 { ys[0] <- acc; }` is elaborated at `D = 0` THEN the system SHALL accept it. (ELAB-02, AC 4)
Proof: run lang-elab-digital | test commits::elab02_ac4_guarded_commit_d_0_ys_0_acc ... ok

**C112** - WHEN a commit's selector is not `const` THEN the drive checks `E0220`, `E0221` and `E0222` SHALL count it as a commit of every leaf of its set. (ELAB-02, AC 5)
Proof: run lang-elab-digital | test commits::elab02_ac5_commit_s_selector_not_const_drive_checks ... ok

**C113** - WHEN a param only chooses which node a probe reads (`v(if q > 0.0 { a } else { b })`) THEN the param SHALL stay settable (`structural false`). (ELAB-02, AC 6)
Proof: run api-session | test metadata::elab02_ac6_param_only_chooses_node_probe_reads_v ... ok

**C114** - IF the template at the head of a placement, a connection, the target of a contribution or of a definition, the head of an `on` or a stream name depends on a value later than `const` THEN the system SHALL report `E0133` naming the use and the value (`E0362` for the template, `E0188` for an index that does not fold, `E0602` for the stream name, row 5 of B.2.1; PARA REVISAO). (ELAB-03, AC 1)
Proof: run lang-elab-structure | test structure_choice::elab03_ac1_template_head_placement_connection_target_contribution_definition ... ok

**C115** - WHEN `let s = Sink(if p > 0.0 { a } else { b });` is written with `p` a param THEN the system SHALL accept it and `p` SHALL be structural. (ELAB-03, AC 2)
Proof: run lang-elab-structure | test structure_choice::elab03_ac2_let_s_sink_p_0_0_else ... ok

**C116** - IF `Sink(if sig { a } else { a })` is written with `sig` a signal THEN the system SHALL report `E0133`, although both arms name one node. (ELAB-03, AC 3)
Proof: run lang-elab-structure | test structure_choice::elab03_ac3_sink_signal_else_written_signal_signal_report ... ok

**C117** - IF the trip count of a loop whose body places, contributes or declares an item is later than `const` THEN the system SHALL report `E0416` (places or contributes; `E0351` is retired, §11 rule 12 having one code) or `E0340` (generation). (ELAB-04, AC 1)
Proof: run lang-elab-structure | test structure::elab04_ac1_trip_count_loop_whose_body_places_contributes ... ok

**C118** - WHEN the trip count of such a loop reads a param THEN the system SHALL elaborate the loop and the param SHALL be structural. (ELAB-04, AC 2)
Proof: run lang-elab-structure | test structure::elab04_ac2_trip_count_such_loop_reads_param_elaborate ... ok

**C119** - WHEN a loop's body places nothing, contributes nothing and declares no item THEN the system SHALL lower it as a run-time loop, whatever its bounds. (ELAB-04, AC 3)
Proof: run lang-elab-structure | test structure::elab04_ac3_loop_s_body_places_nothing_contributes_nothing ... ok

**C120** - The system SHALL give an elaboration value the latest stage of its selector, of the values of its environment and of what each leaf reads, a closure's parameters taken as `const`. (ELAB-05, AC 1)
Proof: run lang-types-analog | test stages::elab05_ac1_give_elaboration_value_latest_stage_selector_values ... ok

**C121** - WHEN a tolerance of `convolve` or the `max` of `delay` is constant during the analysis but is no literal, param or operator THEN the system SHALL accept it. (ELAB-05, AC 2)
Proof: run lang-types-analog | test convolve::elab05_ac2_tolerance_convolve_max_delay_constant_during_analysis ... ok

**C122** - IF `|lag| k * v(a)` is given as the `second_integral` of `convolve` THEN the system SHALL report `E0458`. (ELAB-05, AC 3)
Proof: run lang-types-analog | test convolve::elab05_ac3_lag_k_v_given_second_integral_convolve ... ok

**C123** - WHEN a bundle, an array of carriers, a template, a `str`, a range, an iterator, a closure or an `Event` is bound by a `let`, assigned, passed, returned, stored in an aggregate, matched or chosen by an `if` THEN the system SHALL accept it. (ELAB-06, AC 1)
Proof: run lang-elab-values | test elaboration_values::elab06_ac1_bundle_array_carriers_template_str_range_iterator ... ok

**C124** - WHEN `Range<T>` or `Iterator<T>` is written as a type in a model THEN the system SHALL accept it. (ELAB-06, AC 2)
Proof: run lang-types-values | test values::elab06_ac2_range_t_iterator_t_written_type_model ... ok

**C125** - WHEN `let c = cross(x);` is written in a body and `on c { .. }` in the `digital` block THEN the system SHALL run the reaction at the crossing. (ELAB-06, AC 3)
Proof: run lang-elab-digital | test event_values::elab06_ac3_let_c_cross_x_written_body_c ... ok

**C126** - WHEN a `cross` or an `at` is placed in an `analog` block THEN the system SHALL accept it (`E0443` retired), and IF it is placed in a reaction body or a `fn` THEN the system SHALL report `E0350`. (ELAB-06, AC 4)
Proof: run lang-elab-digital | test event_values::elab06_ac4_cross_placed_analog_block_accept_e0443_retired ... ok

**C127** - WHEN the closure of `map`, `and_then` or `then` is a value that is no closure literal THEN the system SHALL accept it. (ELAB-06, AC 5)
Proof: run lang-elab-values | test elaboration_values::elab06_ac5_closure_map_value_no_closure_literal_accept ... ok

**C128** - WHEN a reference to a discrete carrier or to a param stands where the expected type is not its own reference type THEN the system SHALL read its value (`let c = a;` is a `u8`; `id(a)` infers `T = u8`; `a + b` is the operator of the values). (ELAB-07, AC 1)
Proof: run lang-types-carriers | test handles::elab07_ac1_reference_discrete_carrier_param_stands_where_expected ... ok

**C129** - WHEN the position names the reference type (a `let`, a parameter or a result annotated with a nature or bundle type, a parameter bounded by a trait implemented for a nature and not for its value, a connection, the receiver of a carrier method, the target of a commit) THEN the system SHALL keep the reference (`let c: Bit<u8> = a;`). (ELAB-07, AC 2)
Proof: run lang-types-carriers | test handles::elab07_ac2_position_names_reference_type_let_parameter_result ... ok

**C130** - IF an `Event` is read as a `bool` outside a guard or a reaction body THEN the system SHALL report `E0441`. (ELAB-07, AC 3)
Proof: run lang-types-carriers | test handles::elab07_ac3_event_read_bool_outside_guard_reaction_body ... ok

**C131** - WHEN `..` is written as an expression THEN the system SHALL type it `RangeFull`, with `T` from the expected type or from `contains`. (ELAB-07, AC 4)
Proof: run lang-types-values | test values::elab07_ac4_written_expression_type_range_full_t_expected_type ... ok

**C132** - IF an elaboration value is the carried type of a carrier, is committed, or is the payload of a carried value THEN the system SHALL report `E0112` (`E0441` for an `Event`). (ELAB-08, AC 1)
Proof: run lang-types-carriers | test carriers::elab08_ac1_elaboration_value_carried_type_carrier_committed_payload ... ok

**C133** - WHEN a text chosen at run time is a field of an `emit` (`if m > 3 { "pass" } else { "fail" }`, `fn verdict(m: u8) -> str`) THEN the record SHALL carry the text of the leaf the selector names. (ELAB-08, AC 2)
Proof: run api-records | test records::elab08_ac2_text_chosen_run_time_field_emit_m ... ok

**C134** - WHEN a record field is an enum without `Repr` (`enum R { T(str), N(u8) }`) THEN the record SHALL carry its tag and the leaves of the variant. (ELAB-08, AC 3)
Proof: run api-records | test records::elab08_ac3_record_field_enum_without_repr_enum_r ... ok

**C135** - WHEN a param has type `str`, a template type, a closure type or a module type (`cell: Cell` in the param block of `Top`) THEN the system SHALL accept it and elaborate the placement through it. (ELAB-09, AC 1)
Proof: run lang-elab-structure | test value_params::elab09_ac1_param_has_type_str_template_type_closure ... ok

**C136** - IF the value bound to such a param has a content stage later than `param` (a closure that probes a node it captured, a reference) THEN the system SHALL report `E0321`. (ELAB-09, AC 2)
Proof: run lang-elab-structure | test value_params::elab09_ac2_value_bound_such_param_has_content_stage ... ok

**C137** - The system SHALL fix the leaf of a param of an elaboration-value type at elaboration, and the metadata SHALL list that param as not settable by the host (the environment of a bound closure is ELAB-12 AC 3). (ELAB-09, AC 3)
Proof: run api-session | test metadata::elab09_ac3_fix_param_elaboration_value_type_elaboration_metadata ... ok

**C138** - WHEN a function item or a closure that captures nothing stands where `fn(..) -> R` is expected THEN the system SHALL coerce it, and a deferred `let` of that type SHALL be a local like any. (ELAB-10, AC 1)
Proof: run lang-elab-values | test function_pointers::elab10_ac1_function_item_closure_captures_nothing_stands_where ... ok

**C139** - IF a closure that captures stands where `fn(..) -> R` is expected, or two `fn` pointers are compared with `==` THEN the system SHALL report `E0180`, and `Ir::check` SHALL refuse the comparison in a hand-built IR. (ELAB-10, AC 2)
Proof: run lang-elab-values | test function_pointers::elab10_ac2_closure_captures_stands_where_fn_r_expected ... ok

**C140** - IF a `fn` pointer is called before it is assigned THEN the system SHALL report `E0183`. (ELAB-10, AC 3)
Proof: run lang-elab-values | test function_pointers::elab10_ac3_fn_pointer_called_before_assigned_report_e0183 ... ok

**C141** - IF `None` or `Some(n)` is written for a parameter of type `Option<H>` with `H` a reference type THEN the system SHALL report `E0180`. (ELAB-11, AC 1)
Proof: run lang-types-carriers | test handles::elab11_ac1_none_some_n_written_parameter_type_option ... ok

**C142** - WHEN such a parameter is bound by a reference (lifted by `Lift`, CALL-01) or left out (`Omittable`) THEN the system SHALL accept the call. (ELAB-11, AC 2)
Proof: run lang-types-carriers | test handles::elab11_ac2_such_parameter_bound_reference_lifted_lift_call ... ok

**C143** - The system SHALL evaluate the value language (expressions, statements, patterns, calls, the methods of Appendix H) with one partial evaluator that every position calls. (EVAL-01, AC 1)
Proof: run lang-elab-values | test evaluation::eval01_ac1_evaluate_value_language_expressions_statements_patterns_calls ... ok

**C144** - WHEN `a[i] += x` is evaluated THEN the index SHALL be evaluated once, and the printer SHALL print it once. (EVAL-01, AC 2)
Proof: run lang-elab-values | test values::eval01_ac2_i_x_evaluated_index_evaluated_once_printer ... ok

**C145** - WHEN an integer wider than 64 bits is an array index or a shift amount THEN the system SHALL saturate it and apply the rule of §1 (an index out of range panics, a shift by `N` or more gives the result §1.5 states). (EVAL-01, AC 3)
Proof: run lang-elab-values | test number_widths::eval01_ac3_integer_wider_than_64_bits_array_index ... ok

**C146** - WHEN a `match` over an integer of any width covers every value THEN the system SHALL accept it without a `_` arm. (EVAL-01, AC 4)
Proof: run lang-elab-values | test number_widths::eval01_ac4_match_over_integer_any_width_covers_value ... ok

**C147** - WHEN `parse_hex` fills an array of integers wider than 64 bits THEN the system SHALL accept it. (EVAL-01, AC 5)
Proof: run lang-elab-values | test number_widths::eval01_ac5_parse_hex_fills_array_integers_wider_than ... ok

**C148** - The system SHALL represent `Option` in the IR as an ordinary enum (tag and payload), so that `Option<Option<T>>`, a bundle field `Bit<Option<T>>` read as a value and a function with an `Option` parameter used as a value run. (EVAL-01, AC 6)
Proof: run lang-elab-values | test options::eval01_ac6_represent_option_ir_ordinary_enum_tag_payload ... ok

**C149** - The system SHALL give, for every expression, a residual IR expression, and a known value exactly where EVAL-03 requires one. (EVAL-02, AC 1)
Proof: run lang-elab-values | test evaluation::eval02_ac1_give_expression_residual_ir_expression_known_value ... ok

**C150** - WHEN the checker needs an array length or a const argument THEN it SHALL call the same evaluator in a mode that builds no IR, and what it learns SHALL be kept in `Types` or a side table, never in the POM. (EVAL-02, AC 2)
Proof: run lang-types-generics | test generics::eval02_ac2_checker_needs_array_length_const_argument_call ... ok

**C151** - IF a required evaluation reaches itself (`const A: usize = B + 1; const B: usize = A + 1;`) THEN the system SHALL report `E0188` naming the chain. (EVAL-02, AC 3)
Proof: run lang-elab-values | test evaluation::eval02_ac3_required_evaluation_reaches_itself_const_usize_b ... ok

**C152** - WHEN a position admits only `const` (a `const` row of T1, a trip count of ELAB-04, a selector of ELAB-03) THEN the system SHALL evaluate it to a known value, and a panic there SHALL be `E0104`. (EVAL-03, AC 1)
Proof: run lang-elab-values | test evaluation::eval03_ac1_position_admits_only_const_const_row_t1 ... ok

**C153** - WHEN the condition of an `if` or `match` whose arm makes structure has stage `const` THEN the system SHALL reduce it, and WHEN its stage is later THEN the system SHALL reduce nothing and every arm SHALL exist. (EVAL-03, AC 2)
Proof: run lang-elab-structure | test structure::eval03_ac2_condition_match_whose_arm_makes_structure_has ... ok

**C154** - WHEN a function has an elaboration-value type in its signature THEN the system SHALL specialise it once per tuple of type arguments, const arguments and leaf sets, and SHALL call the memoised specialisation with selectors, environments and `Repr` arguments as run-time arguments. (EVAL-03, AC 3)
Proof: run lang-elab-values | test elaboration_values::eval03_ac3_function_has_elaboration_value_type_signature_specialise ... ok

**C155** - WHEN an expression is in no required position THEN the system SHALL lower it as written and SHALL NOT substitute a value it could compute (`if run_time { 1 / 0 } else { .. }` panics in the run with `E0105` only if reached). (EVAL-03, AC 4)
Proof: run lang-elab-values | test evaluation::eval03_ac4_expression_no_required_position_lower_written_not ... ok

**C156** - IF a `[f64; D - 1]` is declared under `if D > 0` whose arms make no structure, at `D = 0` THEN the system SHALL report `E0104`. (EVAL-03, AC 5)
Proof: run lang-elab-values | test evaluation::eval03_ac5_f64_d_1_declared_under_d_0 ... ok

**C157** - WHEN a recursion passes one closure down (`apply(f, k - 1, f(x))`) or wraps it at each level (`grow(|x| f(x) + 1, k - 1)`) THEN the system SHALL elaborate one residual recursive function and run it. (EVAL-03, AC 6)
Proof: run lang-elab-values | test recursion::eval03_ac6_recursion_passes_one_closure_down_apply_f ... ok

**C158** - WHEN a form or an Appendix H method legal in a reaction is written in a `const`, a param default, a `where`, an array length, a const generic argument, a discriminant or a width THEN the system SHALL evaluate it (`if`, a block, `checked_add`, `bool::then`, the 32 `f64` methods). (EVAL-04, AC 1)
Proof: run lang-elab-values | test constants::eval04_ac1_form_appendix_h_method_legal_reaction_written ... ok

**C159** - IF the keyword `const` is written before `fn` THEN the system SHALL report a parse error `E0900`, and any function whose call the evaluator finishes SHALL be callable in a const context. (EVAL-04, AC 2)
Proof: run lang-msl | test errors::eval04_ac2_keyword_const_written_before_fn_report_parse ... ok

**C160** - WHEN a path that resolves to a `const` item is a const generic argument THEN the system SHALL accept it. (EVAL-04, AC 3)
Proof: run lang-types-generics | test generics::eval04_ac3_path_resolves_const_item_const_generic_argument ... ok

**C161** - WHEN an enum has explicit discriminants THEN the system SHALL accept sparse or negative ones only under `#[repr(uN)]`, with `N` up to 128, and SHALL report `E0904` above 128. (EVAL-04, AC 4)
Proof: run lang-types-values | test values::eval04_ac4_enum_has_explicit_discriminants_accept_sparse_negative ... ok

**C162** - WHEN `let`, a pattern, `if let`, a guard, `match`, a loop, `break`, `continue`, `return`, a call of any function or an `Option` binding is written in a definition, a guard, an event argument, a selector, an initial value, a bound param value or an input of a core module THEN the system SHALL accept it, subject to the stage of the position alone. (EVAL-05, AC 1)
Proof: run lang-elab-digital | test definitions::eval05_ac1_let_pattern_let_guard_match_loop_break ... ok

**C163** - WHEN a pattern of B.3 (literal, string literal, unit struct, range, or-pattern, `@`, struct, tuple struct, array with one `..`, binding) is written where a pattern is THEN the system SHALL accept it, and IF an array pattern has a second `..` THEN the system SHALL report `E0184`. (EVAL-05, AC 2)
Proof: run lang-types-patterns | test patterns::eval05_ac2_pattern_b_3_literal_string_literal_unit ... ok

**C164** - WHEN a `for` iterates an array, a range or an iterator with an irrefutable pattern THEN the system SHALL accept it. (EVAL-05, AC 3)
Proof: run lang-elab-values | test control::eval05_ac3_iterates_array_range_iterator_irrefutable_pattern_accept ... ok

**C165** - IF `break`, `continue` or `return` is written outside its target THEN the system SHALL report `E0185`. (EVAL-05, AC 4)
Proof: run lang-types-patterns | test control::eval05_ac4_break_continue_return_written_outside_target_report ... ok

**C166** - WHEN an item is declared inside a block, a literal has the suffix `usize` or `isize`, or a width is a block THEN the system SHALL accept it. (EVAL-05, AC 5)
Proof: run lang-elab-values | test values::eval05_ac5_item_declared_inside_block_literal_has_suffix ... ok

**C167** - WHEN the result of a `limit` is read in a reaction THEN the system SHALL give `x`, the unlimited value. (EVAL-05, AC 6)
Proof: run lang-elab-digital | test results::eval05_ac6_result_limit_read_reaction_give_x_unlimited ... ok

**C168** - WHEN an `if` or `match` whose arm makes structure has a `const` condition THEN the system SHALL elaborate the arm taken alone: the other arms SHALL be type-checked, make no instance, declare no item and run no reaction. (EVAL-06, AC 1)
Proof: run lang-elab-structure | test choices::eval06_ac1_match_whose_arm_makes_structure_has_const ... ok

**C169** - WHEN `let y = if N > 2 { idt(x) } else { 0.0 };` is elaborated with `N = 1` THEN the design SHALL hold no `idt` instance. (EVAL-06, AC 2)
Proof: run lang-elab-structure | test choices::eval06_ac2_let_y_n_2_ddt_x_else ... ok

**C170** - IF the condition of an `if` or the range of a `for` at the statement level of a module body or of a `digital` block is later than `const` THEN the system SHALL report `E0340`. (EVAL-06, AC 3)
Proof: run lang-elab-structure | test choices::eval06_ac3_condition_range_statement_level_module_body_digital ... ok

**C171** - IF a required evaluation passes the step limit of Appendix C.2, or one function passes the specialisation limit THEN the system SHALL report `E0106`. (EVAL-07, AC 1)
Proof: run lang-elab-values | test evaluation::eval07_ac1_required_evaluation_passes_step_limit_appendix_c ... ok

**C172** - IF the nesting of instances passes the instance-depth limit of C.2 THEN the system SHALL report `E0341`. (EVAL-07, AC 2)
Proof: run lang-elab-structure | test instances::eval07_ac2_nesting_instances_passes_instance_depth_limit_c ... ok

**C173** - WHEN a recursion makes no structure, in `analog` included THEN the system SHALL lower it as a residual recursive function. (EVAL-07, AC 3)
Proof: run lang-elab-values | test recursion::eval07_ac3_recursion_makes_no_structure_analog_included_lower ... ok

**C174** - IF a recursion's body makes structure and its depth is not `const` THEN the system SHALL report `E0126`. (EVAL-07, AC 4)
Proof: run lang-elab-structure | test structure::eval07_ac4_recursion_s_body_makes_structure_depth_not ... ok

**C175** - IF a shift amount is negative THEN the system SHALL panic: `E0104` in a required evaluation, `E0105` in a run, naming the shift. (EVAL-07, AC 5)
Proof: run lang-elab-values | test number_widths::eval07_ac5_shift_amount_negative_panic_e0104_required_evaluation ... ok

**C176** - The system SHALL compute `ddx(e, p)` as the forward tangent of the residual of `e` against the leaf `p`, with the leaf rule of §14.2.3 unchanged (same branch 1, reversed branch −1, other probes and other instances constant, `limit` transparent). (EVAL-08, AC 1)
Proof: run ir-model | test tangents::eval08_ac1_compute_ddx_e_p_forward_tangent_residual ... ok

**C177** - WHEN `e` reads a struct, a tuple, an array, an enum, an `Option` or a closure that captured an `f64` THEN the tangent SHALL have the shape of the value (`let k = v(a) * 3.0; let f = |x: f64| x * k; ddx(f(2.0), v(a))` is 6). (EVAL-08, AC 2)
Proof: run ir-model | test tangents::eval08_ac2_e_reads_struct_tuple_array_enum_option ... ok

**C178** - WHEN a function is called under `ddx` THEN the system SHALL call its tangent function once, which returns the value with its tangent, one tangent function per instantiation. (EVAL-08, AC 3)
Proof: run ir-model | test tangents::eval08_ac3_function_called_under_ddx_call_tangent_function ... ok

**C179** - WHEN `ddx` is applied to a name that holds a `ddx` THEN the system SHALL give the second derivative. (EVAL-08, AC 4)
Proof: run ir-model | test tangents::eval08_ac4_ddx_applied_name_holds_ddx_give_second ... ok

**C180** - IF an argument with a tangent that is not identically zero passes through a call of a `fn` pointer under `ddx` THEN the system SHALL report `E0459`. (EVAL-08, AC 5)
Proof: run lang-types-analog | test derivatives::eval08_ac5_argument_tangent_not_identically_zero_passes_through ... ok

**C181** - WHEN the flow of a branch with no potential contribution is read THEN the system SHALL give the sum of the module's flow contributions to that branch, and under `ddx` it SHALL be a leaf that contributes 1 against itself. (EVAL-08, AC 6)
Proof: run lang-elab-analog | test branch_flows::eval08_ac6_flow_branch_no_potential_contribution_read_give ... ok

**C182** - WHEN `i(b, a)` reads the flow of a potential branch declared `(a, b)` THEN the system SHALL give the negated flow. (EVAL-08, AC 7)
Proof: run lang-elab-analog | test branch_flows::eval08_ac7_i_b_reads_flow_potential_branch_declared ... ok

**C183** - The system SHALL give every `f64` method of Appendix H a derivative in a column of H, `a % b` and `a.rem_euclid(b)` included, and SHALL NOT yield a silent 0 for a form it cannot differentiate. (EVAL-08, AC 8)
Proof: run ir-model | test tangents::eval08_ac8_give_f64_method_appendix_h_derivative_column ... ok

**C184** - WHEN an operand is differentiated THEN the system SHALL differentiate the placer's expression (`G(v(a) * 5.0, a)` with `ddx(x, v(p))` in `G` is 5). (EVAL-08, AC 9)
Proof: run parity-behavior | test derivative::eval08_ac9_value_input_differentiated_differentiate_placer_s_expression ... ok

**C185** - WHEN an `f64` method of Appendix H is evaluated at elaboration over the `ShiftGenerator` operands THEN the result SHALL equal, bit for bit, the result of a compiled design on the same machine. (EVAL-09, AC 1)
Proof: run parity-values | test elaboration_equality::eval09_ac1_f64_method_appendix_h_evaluated_elaboration_over ... ok

**C186** - The system SHALL name the three exposures that remain (`powi`, a cached device library under another `libm`, a literal argument folded by the compiler) in Appendix C. (EVAL-09, AC 2)
Proof: run lang-spec | test text_decisions::eval09_ac2_name_three_exposures_remain_powi_cached_device ... ok

**C187** - The system SHALL give every expression a stage on the list `const` < `param` < `analysis` < `discrete` < `solve` < `continuous` < `linearized`, the stage of a compound expression being the latest stage of its parts. (STAGE-01, AC 1)
Proof: run lang-types-analog | test stages::stage01_ac1_give_expression_stage_list_const_param_analysis ... ok

**C188** - The system SHALL classify `temperature()`, `simparam(..)`, `analysis(..)` and `multiplicity()` as `analysis`; a read of a discrete carrier, `prev()`, `others()` as `discrete`; `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`, `last_accepted(..)` as `solve`; a probe, `inflow()`, `ddt`, `delay`, `limit`, `noise`, `convolve` as `continuous`; `ddx`, `ac_stim`, `bound_step` as `linearized`. (STAGE-01, AC 2)
Proof: run lang-types-analog | test stages::stage01_ac2_classify_temperature_simparam_analysis_multiplicity_analysis_read ... ok

**C189** - The system SHALL track one effect through calls: an expression emits when it calls `emit`, directly or through a function. (STAGE-02, AC 1)
Proof: run lang-types-analog | test stages::stage02_ac1_track_one_effect_through_calls_expression_emits ... ok

**C190** - IF `emit` is written, or reached through a function, outside a reaction and `analog` THEN the system SHALL report `E0601`. (STAGE-02, AC 2)
Proof: run lang-types-analog | test stages::stage02_ac2_emit_written_reached_through_function_outside_reaction ... ok

**C191** - WHEN an expression exceeds the stage its position admits THEN the system SHALL report the code of the position (POS-01 to POS-04), whether the expression is written there or reached through a function, a `let` or an operand, and the message SHALL name the chain. (STAGE-03, AC 1)
Proof: run lang-types-analog | test positions::stage03_ac1_expression_exceeds_stage_position_admits_report_code ... ok

**C192** - The system SHALL NOT raise `E0122`; each of its cases SHALL carry the code of its position. (STAGE-03, AC 2)
Proof: run lang-types-analog | test positions::stage03_ac2_not_raise_e0122_cases_carry_code_position ... ok

**C193** - WHEN a function of an `impl` on a module is called THEN the system SHALL judge what it reads at the call site, like any function. (STAGE-03, AC 3)
Proof: run lang-types-analog | test positions::stage03_ac3_function_impl_module_called_judge_what_reads ... ok

**C194** - The system SHALL read the stage of an intrinsic's result and the latest stage each of its parameters admits from `#[stage(S)]` on its `std` declaration, and from nowhere else. (STAGE-04, AC 1)
Proof: run lang-types-analog | test stages::stage04_ac1_read_stage_intrinsic_s_result_latest_stage ... ok

**C195** - WHEN `#[stage]` is left out on an intrinsic item THEN its result SHALL have the latest stage of its arguments. (STAGE-04, AC 2)
Proof: run lang-types-analog | test stages::stage04_ac2_stage_left_out_intrinsic_item_result_have ... ok

**C196** - The system SHALL NOT derive any rule from the namespace (`std::core::{solve, analog, structure}`) an item is declared in. (STAGE-04, AC 3)
Proof: run lang-types-analog | test stages::stage04_ac3_not_derive_any_rule_namespace_std_core ... ok

**C197** - WHEN a param is read in a position that admits only `const` (a † row of T1) THEN the system SHALL mark it structural, and SHALL NOT mark it for any other read. (STAGE-05, AC 1)
Proof: run lang-types-modules | test structural_params::stage05_ac1_param_read_position_admits_only_const_row ... ok

**C198** - WHEN every selector of a branch that has a potential contribution depends on params only THEN those params SHALL be structural (§11 rule 3), as today. (STAGE-05, AC 2)
Proof: run lang-types-modules | test structural_params::stage05_ac2_selector_branch_has_potential_contribution_depends_params ... ok

**C199** - IF `ddx`, `ac_stim` or `bound_step` is written in a reaction THEN the system SHALL report `E0450`, and in a definition `E0336`. (STAGE-06, AC 1; amended by SM-23, user-approved 2026-12-22)
Proof: run lang-types-analog | test positions::linearized_forms::stage06_ac1_ddx_ac_stim_bound_step_written_body ... ok

**C200** - WHEN `ddx`, `ac_stim` or `bound_step` is written in a statement of an `analog` block, a body `let`, an operand, an input of a core module or the body of a `fn` called from one of them THEN the system SHALL accept it. (STAGE-06, AC 2; amended by SM-23, user-approved 2026-12-22)
Proof: run lang-types-analog | test positions::linearized_forms::stage06_ac2_ddx_ac_stim_bound_step_written_statement ... ok

**C201** - IF the initializer of a `const`, an array length, the bound of a range index, a const generic argument, a discriminant, the `where` of a `fn` or an argument of a `#[stage(const)]` parameter is later than `const` THEN the system SHALL report `E0188`, and a `fn` `where` that is false SHALL be `E0127`. (POS-01, AC 1)
Proof: run lang-types-analog | test positions::const_rows::pos01_ac1_initializer_const_array_length_bound_range_index ... ok

**C202** - IF an integer or float width is later than `const` THEN the system SHALL report `E0103`. (POS-01, AC 2)
Proof: run lang-types-analog | test positions::const_rows::pos01_ac2_integer_float_width_later_than_const_report ... ok

**C203** - IF the stream name of an `emit` is later than `const` THEN the system SHALL report `E0602`, and IF it is not identifiers joined by `.` THEN `E0607`. (POS-01, AC 3)
Proof: run lang-types-values | test streams::pos01_ac3_stream_name_emit_later_than_const_report ... ok

**C204** - IF the argument of `include_str` is later than `const` THEN the system SHALL report `E0611`, and WHEN it is `const` THEN `include_str` SHALL be legal wherever an expression is (`E0610` retired). (POS-01, AC 4)
Proof: run lang-types-analog | test positions::include_str_row::pos01_ac4_argument_include_str_later_than_const_report ... ok

**C205** - IF the default of a param is later than `const` THEN the system SHALL report `E0321`, or `E0323` when the excess is an `analysis`-stage read at any depth. (POS-01, AC 5)
Proof: run lang-types-analog | test positions::param_default_row::pos01_ac5_default_param_later_than_const_report_e0321 ... ok

**C206** - IF a module is placed in a `const` row or in a param position THEN the system SHALL report `E0352`. (POS-01, AC 6)
Proof: run lang-types-analog | test positions::param_default_row::pos01_ac6_module_placed_const_row_param_position_report ... ok

**C207** - IF a bound param value (a placement's block, an alias's block, a template) is later than `param` THEN the system SHALL report `E0321`, or `E0323` for an `analysis`-stage read. (POS-02, AC 1)
Proof: run lang-types-analog | test positions::param_rows::pos02_ac1_bound_param_value_placement_s_block_alias ... ok

**C208** - IF the `where` of a param reads a later param, a carrier or a probe, or is not `bool` THEN the system SHALL report `E0318`. (POS-02, AC 2)
Proof: run lang-types-analog | test positions::param_rows::pos02_ac2_where_param_reads_later_param_carrier_probe ... ok

**C209** - WHEN a module `where` reads const generics and params THEN the system SHALL check it at instantiation with `E0304`, for a generic and a non-generic module alike. (POS-02, AC 3)
Proof: run lang-types-modules | test modules::pos02_ac3_module_where_reads_const_generics_params_check ... ok

**C210** - IF the initial value of a signal, a port, a bundle field or a node is later than `param` THEN the system SHALL report `E0210`, or `E0323` for an `analysis`-stage read. (POS-02, AC 4)
Proof: run lang-types-analog | test positions::param_rows::pos02_ac4_initial_value_signal_port_bundle_field_node ... ok

**C211** - IF the `where` of a signal reads anything but the committed value, params and constants THEN the system SHALL report `E0318`. (POS-02, AC 5)
Proof: run lang-types-carriers | test signal_where::pos02_ac5_where_signal_reads_anything_but_committed_value ... ok

**C212** - IF a definition, an anonymous definition or the delay of its `after` is later than `discrete` (`y = idt(1.0) > 0.5 after 1n;`, a read of `gmin()`) THEN the system SHALL report `E0336`. (POS-03, AC 1)
Proof: run lang-types-analog | test positions::discrete_rows::pos03_ac1_definition_anonymous_definition_delay_after_later_than ... ok

**C213** - IF the argument of an `in` port is later than `discrete` THEN the system SHALL report `E0316`. (POS-03, AC 2)
Proof: run lang-types-analog | test positions::discrete_rows::pos03_ac2_argument_port_later_than_discrete_report_e0316 ... ok

**C214** - IF the argument of `at` is later than `discrete`, written there or through an operand THEN the system SHALL report `E0442`. (POS-03, AC 3)
Proof: run lang-types-analog | test positions::discrete_rows::pos03_ac3_argument_later_than_discrete_written_there_through ... ok

**C215** - IF the `td` of a `delay` whose `max` is left out is later than `analysis` THEN the system SHALL report `E0452`, and WHEN `max` is given THEN a varying `td` SHALL be legal. (POS-03, AC 4)
Proof: run lang-types-analog | test positions::delay_row::pos03_ac4_td_delay_whose_max_left_out_later ... ok

**C216** - IF the selector of a contribution to a branch that has a potential contribution is later than `solve` THEN the system SHALL report `E0414`; two kinds enabled together SHALL be `E0415` at elaboration when every selector is at most `param`, else `E0418` in the run. (POS-03, AC 5)
Proof: run lang-types-analog | test positions::selector_rows::pos03_ac5_selector_contribution_branch_has_potential_contribution_later ... ok

**C217** - IF a reaction body is `linearized`, written there or reached through a function or a `let` THEN the system SHALL report `E0450`, and WHEN a body `let`, an operand of a module with a result, a result expression, the event head of an `on` or an input of a core module is `linearized` THEN the system SHALL accept it (amended by SM-23, user-approved 2026-12-22). (POS-04, AC 1)
Proof: run lang-types-analog | test positions::continuous_rows::pos04_ac1_body_let_argument_value_input_result_expression ... ok

**C218** - IF a module is placed in a reaction body or in the body of a `fn`, a method or a closure, an event source included THEN the system SHALL report `E0350`. (POS-04, AC 2)
Proof: run lang-types-analog | test positions::continuous_rows::pos04_ac2_module_placed_reaction_body_body_fn_method ... ok

**C219** - IF an expression stands at an `out` port THEN the system SHALL report `E0314`, and at a carrier port that is no `in` port `E0315`. (POS-04, AC 3)
Proof: run lang-types-analog | test positions::port_rows::pos04_ac3_expression_stands_out_port_report_e0314_carrier ... ok

**C220** - IF a site reached from `analog` writes `sim` or `checks` THEN the system SHALL report `E0603`. (POS-04, AC 4)
Proof: run lang-types-analog | test positions::port_rows::pos04_ac4_site_reached_analog_writes_sim_checks_report ... ok

**C221** - IF `<-` or `+>` is written in a block of the wrong kind THEN the system SHALL report `E0404`, in a `fn` `E0121`, and a loose statement in a `digital` block SHALL be `E0434`. (POS-04, AC 5)
Proof: run lang-types-analog | test positions::port_rows::pos04_ac5_written_block_wrong_kind_report_e0404_fn ... ok

**C222** - WHEN a function is called THEN its body SHALL admit what the call site admits, `linearized` included where the call site admits it (amended by SM-23, user-approved 2026-12-22), and an excess SHALL carry the code of the caller's position. (POS-04, AC 6)
Proof: run lang-types-analog | test positions::function_bodies::pos04_ac6_function_called_body_admit_what_call_site ... ok

**C223** - WHEN a function, a method written `x.f(..)` or `T::f(x, ..)`, a constructor, a core primitive or a placement is called THEN the system SHALL bind arguments positionally, then the optional parameters (the maximal trailing run of parameters whose type implements `Omittable`) by name or left out, a named argument skipping earlier optional ones. (CALL-01, AC 1)
Proof: run lang-types-values | test calls::call01_ac1_function_method_written_x_f_t_f ... ok

**C224** - WHEN an optional parameter is left out THEN its value SHALL be `Omittable::omitted()`, which is `None` for `T?`; `Option` SHALL be the one `std` type that implements `Omittable`. (CALL-01, AC 2)
Proof: run lang-types-values | test calls::call01_ac2_optional_parameter_left_out_value_omittable_omitted ... ok

**C225** - WHEN an argument does not unify with its parameter's type `P` and exactly one impl `P: Lift<U>` accepts it THEN the system SHALL pass `Lift::lift(x)` (`idt(x, 0.0)` passes `Some(0.0)`); `impl<T> Lift<T> for Option<T>` SHALL be the one `std` impl. (CALL-01, AC 3)
Proof: run lang-types-values | test calls::call01_ac3_argument_does_not_unify_parameter_s_type ... ok

**C226** - WHEN an argument unifies with its parameter's type THEN the system SHALL pass it as it is and SHALL NOT lift it (`idt(x, Some(0.0))`; `None` for an `Option<T>` parameter is `None`). (CALL-01, AC 4)
Proof: run lang-types-values | test calls::call01_ac4_argument_unifies_parameter_s_type_pass_not ... ok

**C227** - The system SHALL consult `Lift` only for an argument of a call, a connection of a placement and a value of a param block, once and never in a chain, and SHALL NOT consult it for a receiver, an operand of an operator or of `?`, a `let`, a result or a field. (CALL-01, AC 5)
Proof: run lang-types-values | test calls::call01_ac5_consult_lift_only_argument_call_connection_placement ... ok

**C228** - IF the parameter's type is a bare type parameter THEN the argument SHALL bind it and no lift SHALL be tried; IF two impls `P: Lift<U>` accept one argument THEN the system SHALL report `E0181`, and IF none does and the types differ THEN `E0180`. (CALL-01, AC 6)
Proof: run lang-types-values | test calls::call01_ac6_parameter_s_type_bare_type_parameter_argument ... ok

**C229** - IF a named argument is given to a function value (`fn` pointer, `Fn` bound, closure) or to a constructor THEN the system SHALL report `E0140`, and an omitted argument there SHALL be `E0141`. (CALL-01, AC 7)
Proof: run lang-types-values | test calls::call01_ac7_named_argument_given_function_value_fn_pointer ... ok

**C230** - WHEN a literal, `None`, `[]`, `..`, a closure parameter, a generic constructor, a trait function with no `self` (`Default::default()`) or an argument of a generic placement has an expected type THEN the system SHALL check it against that type. (CALL-02, AC 1)
Proof: run lang-types-values | test expected_types::call02_ac1_literal_none_closure_parameter_generic_constructor_trait ... ok

**C231** - The system SHALL infer generic and const arguments from the arguments, the param block and the expected type (`W::<16>::mk(192)` types the literal as `Int<16>`). (CALL-02, AC 2)
Proof: run lang-types-generics | test generics::call02_ac2_infer_generic_const_arguments_arguments_param_block ... ok

**C232** - IF the type of `None`, `[]` or a float literal is fixed only by a later use THEN the system SHALL report `E0181`; inference from later uses SHALL stay for the unsuffixed integer literal and the closure parameter. (CALL-02, AC 3)
Proof: run lang-types-values | test expected_types::call02_ac3_type_none_float_literal_fixed_only_later ... ok

**C233** - WHEN `_` is written in the type of a `let`, of a closure or in an expression's generic arguments THEN the system SHALL fill it by AC 1 and AC 2, and IF `_` is written in a signature THEN the system SHALL report `E0181`. (CALL-02, AC 4)
Proof: run lang-types-values | test expected_types::call02_ac4_written_type_let_closure_expression_s_generic ... ok

**C234** - WHEN `M(conns) { block }` is written as a statement, bound by a `let` or inside an expression, and elaborated THEN the system SHALL create one instance of `M` with its own path, params and items, and its records SHALL carry its path. (CALL-03, AC 1)
Proof: run lang-elab-structure | test instances::call03_ac1_m_conns_block_written_statement_bound_let ... ok

**C235** - The system SHALL NOT refuse or change the meaning of a placement because of how an implementation fuses it into its placer. (CALL-03, AC 2)
Proof: run plan-circuit | test fusion_plan::call03_ac2_not_refuse_change_meaning_placement_because_how ... ok

**C236** - WHEN an instance has an operand THEN it SHALL read the argument expression in the placer, at the stage T1 gives it. (CALL-04, AC 1)
Proof: run lang-elab-structure | test instances::call04_ac1_instance_has_value_input_read_argument_expression ... ok

**C237** - WHEN the placer reads the result of an instance several times THEN every read SHALL be the same value. (CALL-04, AC 2)
Proof: run lang-elab-structure | test instances::call04_ac2_placer_reads_result_instance_several_times_read ... ok

**C238** - IF feedback through an instance has a result that depends on its input within one solve or one microstep THEN the system SHALL report `E0353`. (CALL-04, AC 3)
Proof: run lang-elab-structure | test instances::call04_ac3_feedback_through_instance_has_result_depends_input ... ok

**C239** - WHEN `X { p: v }` is written with `X` a module, an alias or a template value THEN the system SHALL give a template that may be applied again, and `X(conns) { block }` SHALL mean `X { block }(conns)` (`E0361` retired). (CALL-05, AC 1)
Proof: run lang-elab-structure | test templates::call05_ac1_x_p_v_written_x_module_alias ... ok

**C240** - WHEN an `impl` or an attribute is written on an `alias` THEN the system SHALL accept it as on a module. (CALL-05, AC 2)
Proof: run lang-types-modules | test alias::call05_ac2_impl_attribute_written_alias_accept_module ... ok

**C241** - IF generic arguments are written on an alias or a module with no generic list, or do not match its list THEN the system SHALL report `E0187`. (CALL-05, AC 3)
Proof: run lang-elab-structure | test templates::call05_ac3_generic_arguments_written_alias_module_no_generic ... ok

**C242** - WHEN an alias is declared THEN the system SHALL check its block where it is declared, under the alias's own generics, whether or not a placement uses it. (CALL-05, AC 4)
Proof: run lang-types-modules | test alias::call05_ac4_alias_declared_check_block_where_declared_under ... ok

**C243** - IF the target of an alias is an intrinsic module, a function, a type or a nature THEN the system SHALL report `E0380`. (CALL-05, AC 5)
Proof: run lang-types-modules | test alias::call05_ac5_target_alias_intrinsic_module_function_type_nature ... ok

**C244** - The system SHALL store in the POM only the bindings an alias wrote; the chain to its module SHALL be a derived walk. (CALL-05, AC 6)
Proof: run lang-pom | test alias::call05_ac6_store_pom_only_bindings_alias_wrote_chain ... ok

**C245** - IF a module defines or commits to a carrier it does not drive THEN the system SHALL report `E0222`. (OWN-01, AC 1)
Proof: run lang-types-carriers | test drives::own01_ac1_module_defines_commits_carrier_does_not_drive ... ok

**C246** - IF one carrier is driven by both definitions and commits THEN the system SHALL report `E0221`. (OWN-01, AC 2)
Proof: run lang-types-carriers | test drives::own01_ac2_one_carrier_driven_both_definitions_commits_report ... ok

**C247** - WHEN a nature has `Resolve` at an instantiation, a generic nature included THEN the system SHALL give one drive to each module that can name the carrier, the `impl` chosen with the nature's arguments. (OWN-01, AC 3)
Proof: run lang-elab-digital | test drives::own01_ac3_nature_has_resolve_instantiation_generic_nature_included ... ok

**C248** - IF a direction is written on a port that is no one-driver port THEN the system SHALL report `E0310`. (OWN-01, AC 4)
Proof: run lang-types-carriers | test drives::own01_ac4_direction_written_port_no_one_driver_port ... ok

**C249** - WHEN an initial value, a definition, a commit or a connection is written for an array of carriers THEN the system SHALL apply it to each element. (OWN-01, AC 5)
Proof: run lang-elab-digital | test carrier_arrays::own01_ac5_initial_value_definition_commit_connection_written_array ... ok

**C250** - WHEN a drive has no initial value THEN it SHALL start at the `Default` of the driven type, and IF the type has none THEN the system SHALL report `E0187`. (OWN-02, AC 1)
Proof: run lang-elab-digital | test initial_values::own02_ac1_drive_has_no_initial_value_start_default ... ok

**C251** - WHEN a carrier is driven by an undelayed definition THEN it SHALL need no initial value (its first evaluation is its first value), and IF an initial value is written on levels such a definition drives THEN the system SHALL report `E0338`. (OWN-02, AC 2)
Proof: run lang-elab-digital | test initial_values::own02_ac2_carrier_driven_undelayed_definition_need_no_initial ... ok

**C252** - WHEN a module holds no drive of a resolved carrier THEN it SHALL give that carrier no initial value and need none. (OWN-02, AC 3)
Proof: run lang-elab-digital | test drives::own02_ac3_module_holds_no_drive_resolved_carrier_give ... ok

**C253** - IF an initial value is given by a module that does not hold the drive, or twice THEN the system SHALL report `E0223`. (OWN-02, AC 4)
Proof: run lang-elab-digital | test initial_values::own02_ac4_initial_value_given_module_does_not_hold ... ok

**C254** - WHEN an `in` port has `= value` and an instance connects it THEN the connection SHALL give the value, the `= value` SHALL be discarded, and the system SHALL raise the warning `W0301` naming the port. (OWN-02, AC 5)
Proof: run lang-types-carriers | test drives::own02_ac5_port_has_value_instance_connects_connection_give ... ok

**C255** - WHEN the top module has an `in` port THEN it SHALL start at its `= value`, else the value the host gave, else `Default`, and IF none exists THEN the analysis SHALL be refused with `E0187` naming the port. (OWN-02, AC 6)
Proof: run api-session | test top_ports::own02_ac6_top_module_has_port_start_value_else ... ok

**C256** - IF `= value` is written on a port of a continuous nature or on an operand THEN the system SHALL report `E0311`, and on a bundle port `E0264`. (OWN-02, AC 7)
Proof: run lang-types-carriers | test drives::own02_ac7_value_written_port_continuous_nature_value_input ... ok

**C257** - IF a node declared in a body has an initial value that a loop of potential sources contradicts THEN the system SHALL report `E0503`. (OWN-02, AC 8)
Proof: run api-analyses | test initial_conditions::own02_ac8_node_declared_body_has_initial_value_loop ... ok

**C258** - IF a param has no default and nothing binds it THEN the system SHALL report `E0319`, except a param whose type implements `Omittable`, which SHALL be `Omittable::omitted()` (`None` for `T?` and `Option<T>`). (OWN-02, AC 9)
Proof: run lang-elab-structure | test bound_params::own02_ac9_param_has_no_default_nothing_binds_report ... ok

**C259** - The system SHALL give a param the last value that bound it, in the order default, alias, placement, host. (OWN-02, AC 10)
Proof: run api-params | test options::own02_ac10_give_param_last_value_bound_order_default ... ok

**C260** - WHEN a signal is declared `signal code: Bit<u8> = 0 where code <= 168;` and a reaction commits 100 THEN the carrier SHALL hold 100. (CHK-01, AC 1)
Proof: run transpile-digital | test signal_where::chk01_ac1_signal_declared_signal_code_bit_u8_0 ... ok

**C261** - IF a commit gives a signal a value for which its `where` is false THEN the analysis SHALL fail with `E0231` naming the carrier, the value and the reaction. (CHK-01, AC 2)
Proof: run transpile-digital | test signal_where::chk01_ac2_commit_gives_signal_value_where_false_analysis ... ok

**C262** - IF the initial value of a signal fails its `where` THEN the system SHALL report `E0231` at elaboration naming the carrier and the value. (CHK-01, AC 3)
Proof: run lang-elab-digital | test signal_where::chk01_ac3_initial_value_signal_fails_where_report_e0231 ... ok

**C263** - IF a host `set` gives a param a value that fails its `where`, or the `where` of a module that reads it, a scalar param and a leaf of a composite param alike, with or without a device pin THEN the system SHALL refuse the `set` with `E0802`. (CHK-01, AC 4)
Proof: run api-params | test where_checks::chk01_ac4_host_set_gives_param_value_fails_where ... ok

**C264** - IF a param fails its `where` at elaboration THEN the system SHALL report `E0317`. (CHK-01, AC 5)
Proof: run lang-elab-structure | test bound_params::chk01_ac5_param_fails_where_elaboration_report_e0317 ... ok

**C265** - IF a model calls `Option::expect` THEN the system SHALL report `E0161`; `unwrap` SHALL stay. (CHK-01, AC 6)
Proof: run lang-types-values | test options::chk01_ac6_model_calls_option_expect_report_e0161_unwrap ... ok

**C266** - The system SHALL identify a stream by its name alone across the design, its records in time order. (STRM-01, AC 1)
Proof: run api-records | test streams::strm01_ac1_identify_stream_name_alone_across_design_records ... ok

**C267** - IF two sites anywhere in the design write one stream with a field of the same name and different types THEN the system SHALL report `E0605`, and sites with disjoint field names SHALL be legal. (STRM-01, AC 2)
Proof: run lang-types-values | test streams::strm01_ac2_two_sites_anywhere_design_write_one_stream ... ok

**C268** - WHEN a stream name is identifiers joined by `.` (`mylib.trace`) THEN the system SHALL accept it as one flat name, and IF it is anything else THEN the system SHALL report `E0607`. (STRM-01, AC 3)
Proof: run lang-types-values | test streams::strm01_ac3_stream_name_identifiers_joined_mylib_trace_accept ... ok

**C269** - WHEN `--stream <name>` names a stream that is also the name of a signal THEN the system SHALL decode and print the stream. (STRM-01, AC 4)
Proof: run cli-commands | test run::strm01_ac4_stream_name_names_stream_also_name_signal ... ok

**C270** - WHEN the simulator writes a record of its own (a `force` record, a run-time warning) THEN it SHALL write it on `sim`. (STRM-01, AC 5)
Proof: run api-records | test streams::strm01_ac5_simulator_writes_record_own_force_record_run ... ok

**C271** - WHEN a model writes `emit("log", ..)` THEN the system SHALL accept it; `log` SHALL NOT be reserved. (STRM-01, AC 6)
Proof: run api-records | test streams::strm01_ac6_model_writes_emit_log_accept_log_not ... ok

**C272** - The system SHALL write in every record the time `t` of its time point, the microstep `n` and the path of the instance that emitted it. (STRM-02, AC 1)
Proof: run api-records | test records::strm02_ac1_write_record_time_t_time_point_microstep ... ok

**C273** - IF a source holds an uppercase radix prefix (`0X`), a prefixed literal with no digit (`0x_`), a `\u{}` with more than six digits or a leading `_`, `(,)`, `1..=`, `S { a, .., }`, `flip flip`, a trailing expression in `analog` or a tuple index that is not canonical (`t.01`) THEN the system SHALL report a parse error (`E0900`, or the code B.3.6 gives the form). (DIAG-01, AC 1)
Proof: run lang-msl | test errors::diag01_ac1_source_holds_uppercase_radix_prefix_0x_prefixed ... ok

**C274** - WHEN a doc comment or an attribute is written on `analog for` or `digital for` THEN the system SHALL accept it. (DIAG-01, AC 2)
Proof: run lang-msl | test parser::diag01_ac2_doc_comment_attribute_written_analog_digital_accept ... ok

**C275** - IF an attribute has a form its row of A.4 does not state (`#[doc("x")]`, `#[derive = "Repr"]`) THEN the system SHALL report `E0904`. (DIAG-01, AC 3)
Proof: run lang-msl | test errors::diag01_ac3_attribute_has_form_row_4_does_not ... ok

**C276** - IF `q.0 = 1;` is written among the items of a module body THEN the system SHALL report `E0900` "expected a place". (DIAG-01, AC 4)
Proof: run lang-msl | test errors::diag01_ac4_q_0_1_written_among_items_module ... ok

**C277** - The system SHALL define the `Pnnnn` codes in §0.3: `P0001` means "valid by the spec, not implemented", a failed invariant is `P0004`. (DIAG-02, AC 1)
Proof: run lang-refusals | test diag02_ac1_define_pnnnn_codes_0_3_p0001_means ... ok

**C278** - WHEN a form the spec forbids is written THEN the system SHALL report the spec's code and never `P0001` (the six forms of CD-81 and the four of CD-83: `E0180`, `E0183`, `E0103`, `E0184`, `E0243`, `E0311`, `E0112`, `E0204`). (DIAG-02, AC 2)
Proof: run lang-types-values | test diagnostics::diag02_ac2_form_spec_forbids_written_report_spec_s ... ok

**C279** - IF a call names something that is no function, module, struct, variant or local (`E(1.0)` on an enum name) THEN the system SHALL report `E0161` when the path does not resolve to what the position takes and `E0180` when the value is not callable. (DIAG-02, AC 3)
Proof: run lang-types-values | test diagnostics::diag02_ac3_call_names_something_no_function_module_struct ... ok

**C280** - IF a trait is used as a type THEN the system SHALL report `E0189`. (DIAG-02, AC 4)
Proof: run lang-types-values | test diagnostics::diag02_ac4_trait_used_type_report_e0189 ... ok

**C281** - WHEN the check of a design fails THEN elaboration SHALL NOT run. (DIAG-02, AC 5)
Proof: run lang-elab-values | test diagnostics::diag02_ac5_check_design_fails_elaboration_not_run ... ok

**C282** - The system SHALL give every diagnostic a severity; a warning SHALL have a code `Wppnn`, be listed in the spec's tables, and change no result and no exit status. (DIAG-03, AC 1)
Proof: run lang-msl | test errors::diag03_ac1_give_diagnostic_severity_warning_have_code_wppnn ... ok

**C283** - WHERE `--deny-warnings` is given, the system SHALL treat every warning as an error. (DIAG-03, AC 2)
Proof: run cli-commands | test options::diag03_ac2_where_deny_warnings_given_treat_warning_error ... ok

**C284** - WHEN a warning is raised in a run THEN the system SHALL write it as a record on `sim`. (DIAG-03, AC 3)
Proof: run api-records | test records::diag03_ac3_warning_raised_run_write_record_sim ... ok

**C285** - WHEN the expression of a `cross` is not finite THEN the system SHALL raise `W0501`, the crossing SHALL NOT fire and the analysis SHALL continue. (DIAG-03, AC 4)
Proof: run solver-transient | test crossing_rules::diag03_ac4_expression_cross_not_finite_raise_w0501_crossing ... ok

**C286** - WHEN the primary span of a diagnostic is in a `std` file THEN the system SHALL print that text and a label at the user's call. (DIAG-04, AC 1)
Proof: run lang-msl | test errors::diag04_ac1_primary_span_diagnostic_std_file_print_text ... ok

**C287** - IF a method does not exist on its receiver, `str`, a tuple, `()` and a `fn` pointer included THEN the system SHALL report `E0161`. (DIAG-04, AC 2)
Proof: run lang-types-values | test diagnostics::diag04_ac2_method_does_not_exist_receiver_str_tuple ... ok

**C288** - IF a quantity key of a nature (`access`, `units`, `abstol`) is written twice THEN the system SHALL report `E0204`. (DIAG-04, AC 3)
Proof: run lang-types-carriers | test natures::diag04_ac3_quantity_key_nature_access_units_abstol_written ... ok

**C289** - IF an `extern` declaration has a wrong ABI string or a signature that is not scalar THEN the system SHALL report `E0125`. (DIAG-04, AC 4)
Proof: run lang-pom | test resolve::diag04_ac4_extern_declaration_has_wrong_abi_string_signature ... ok

**C290** - WHEN `E0705` is reported for an input file THEN the message SHALL carry `file:line`. (DIAG-04, AC 5)
Proof: run api-session | test project::diag04_ac5_e0705_reported_input_file_message_carry_file ... ok

**C291** - IF a private field is read, written in a struct expression or named in a struct pattern, or a private method or associated item is used, from outside the module that declares it THEN the system SHALL report `E0161`. (VIS-01, AC 1)
Proof: run lang-types-values | test visibility::vis01_ac1_private_field_read_written_struct_expression_named ... ok

**C292** - IF an inherent `impl` is written outside the crate that declares the type, a nature included, or on a primitive type or a type form outside `std` THEN the system SHALL report `E0187`. (VIS-02, AC 1)
Proof: run lang-types-generics | test traits::vis02_ac1_inherent_impl_written_outside_crate_declares_type ... ok

**C293** - WHEN a crate implements a trait of another crate for its own module, nature or alias THEN the system SHALL accept the `impl`. (VIS-02, AC 2)
Proof: run lang-types-generics | test traits::vis02_ac2_crate_implements_trait_another_crate_own_module ... ok

**C294** - IF two impls of one trait apply to some type, defaults applied to their headers first and a derive counted as an impl THEN the system SHALL report `E0187`. (VIS-02, AC 3)
Proof: run lang-types-generics | test traits::vis02_ac3_two_impls_one_trait_apply_some_type ... ok

**C295** - WHEN a crate is checked THEN the system SHALL check every declaration of it, used or not, and report its errors. (VIS-03, AC 1)
Proof: run lang-types-modules | test model::vis03_ac1_crate_checked_check_declaration_used_not_report ... ok

**C296** - WHEN an item is declared under a generation `for` THEN the system SHALL declare an array keyed by iteration (`for k in 0..3 { pub signal q: .. }` declares `q[0..3]`), and the parent SHALL reach `m.q[1]`. (GEN-01, AC 1)
Proof: run lang-elab-structure | test generation::gen01_ac1_item_declared_under_generation_declare_array_keyed ... ok

**C297** - WHEN an inner `if` elaborates the item for some iterations only THEN the array SHALL hold an element for those iterations alone. (GEN-01, AC 2)
Proof: run lang-elab-structure | test generation::gen01_ac2_inner_elaborates_item_some_iterations_only_array ... ok

**C298** - IF an element that was not elaborated, or an index out of range, is read with an index known at elaboration THEN the system SHALL report `E0342`, and WHEN the index is known only in the run THEN the run SHALL fail with `E0105`. (GEN-01, AC 3)
Proof: run lang-elab-structure | test generation::gen01_ac3_element_was_not_elaborated_index_out_range ... ok

**C299** - WHEN a path `a.b[i].c` goes through named or generated instances to a `pub` item THEN the system SHALL resolve it, whatever kind of item it is and whatever its module places (`v(r.h.n)`, a child's node connected to another placement). (GEN-02, AC 1)
Proof: run lang-elab-structure | test nested_reach::gen02_ac1_path_b_i_c_goes_through_named ... ok

**C300** - IF the path names an item that is not `pub` THEN the system SHALL report `E0343`, and IF it names no item THEN `E0161`. (GEN-02, AC 2)
Proof: run lang-elab-structure | test nested_reach::gen02_ac2_path_names_item_not_pub_report_e0343 ... ok

**C301** - The system SHALL let the host reach every item of the metadata, `pub` or not (§21 rule 5). (GEN-02, AC 3)
Proof: run api-session | test metadata::gen02_ac3_let_host_reach_item_metadata_pub_not ... ok

**C302** - WHEN a placement has no `let` of its own THEN its path component SHALL be `<module>#[<k>]`, `<module>` the name of the module, alias or template-holding name at its head, and `k` its 0-based position as written among the anonymous placements of that name: the module body first, then the behavior blocks in file order. (GEN-03, AC 1)
Proof: run lang-elab-structure | test anonymous::gen03_ac1_placement_has_no_let_own_path_component ... ok

**C303** - WHEN the head of an anonymous placement is no path (`mk()(x)`) THEN `<module>` SHALL be the name of the module its one leaf resolves to. (GEN-03, AC 2)
Proof: run lang-elab-structure | test anonymous::gen03_ac2_head_anonymous_placement_no_path_mk_x ... ok

**C304** - WHEN an enclosing loop is unrolled THEN the component SHALL append its index, outermost first (`idt#[0][1]`). (GEN-03, AC 3)
Proof: run lang-elab-structure | test anonymous::gen03_ac3_enclosing_loop_unrolled_component_append_index_outermost ... ok

**C305** - WHEN a placement is pruned by EVAL-06 THEN its `k` SHALL stay a gap and the host naming it SHALL get `E0801`. (GEN-03, AC 4)
Proof: run api-session | test anonymous_paths::gen03_ac4_placement_pruned_eval_06_k_stay_gap ... ok

**C306** - WHEN `run` prints its default table THEN it SHALL hide the items of anonymous instances. (GEN-03, AC 5)
Proof: run cli-commands | test run::gen03_ac5_run_prints_default_table_hide_items_anonymous ... ok

**C307** - The system SHALL NOT raise `E0122`, `E0131`, `E0132`, `E0134`, `E0361`, `E0440`, `E0443` or `E0610`, and the spec's tables SHALL NOT list them. (CODE-01, AC 1)
Proof: run lang-spec | test codes::code01_ac1_not_raise_e0122_e0131_e0132_e0134_e0361 ... ok

**C308** - The system SHALL raise each new code from a source in a test: `E0106`, `E0164`, `E0189`, `E0231`, `E0459`, `E0607`, `W0101`, `W0301`, `W0501`. (CODE-01, AC 2)
Proof: run lang-spec | test new_codes::code01_ac2_raise_new_code_source_test_e0106_e0164 ... ok

**C309** - The system SHALL raise from a source every code the spec lists, except `E0123`, `E0124`, `E0371` to `E0374` (owner `foreign-models`) and `E0807` to `E0809` (owner `gradients`), each a row of `code_owners.tsv` naming that feature. (CODE-01, AC 3)
Proof: run lang-spec | test codes::code01_ac3_raise_source_code_spec_lists_except_e0123 ... ok

**C310** - The spec SHALL reword the rows `E0125`, `E0126`, `E0133`, `E0162`, `E0185`, `E0188`, `E0210`, `E0304`, `E0318`, `E0380`, `E0382`, `E0441`, `E0450`, `E0457`, `E0601` and `E0611` as the design's code map states. (CODE-01, AC 4)
Proof: run lang-spec | test codes::code01_ac4_spec_reword_rows_e0125_e0126_e0133_e0162 ... ok

**C311** - The spec SHALL state each of the twelve exceptions of the design as an exception, in the section that owns it, and the design's list SHALL be the complete list of rules that no principle, table or decided fix produces. (EXC-01, AC 1)
Proof: run lang-spec | test exceptions::exc01_ac1_spec_state_thirteen_exceptions_design_exception_section ... ok

**C312** - The spec SHALL state no rule of its own for `||`, `&&`, `?`, `Option` or an event position: each SHALL be the call of a `std` trait (NAME-11 to NAME-13, CALL-01) or a type rule. (EXC-01, AC 2)
Proof: run lang-spec | test exceptions::exc01_ac2_spec_state_no_rule_own_option_event ... ok

**C313** - The system SHALL connect two natures that are one type, and two continuous natures that implement `Potential<Q>` for one `Q` and, where both implement `Flow`, `Flow<Q>` for one `Q`. (EXC-01, AC 3)
Proof: run lang-types-carriers | test carriers::exc01_ac3_connect_discrete_natures_name_continuous_natures_quantity ... ok

**C314** - WHEN a row of the `Constant` family is reached THEN the system SHALL evaluate the form; a type error SHALL be `E0180`, a failure a panic `E0104`, a run past the bound `E0106`, and the family SHALL be deleted. (REF-01, AC 1)
Proof: run lang-elab-values | test constants::ref01_ac1_row_constant_family_reached_evaluate_form_type ... ok

**C315** - WHEN a row of the `Pattern` family is reached THEN the system SHALL match the pattern; a pattern over a type it cannot match SHALL be `E0180`, and the family SHALL be deleted. (REF-02, AC 1)
Proof: run lang-types-patterns | test patterns::ref02_ac1_row_pattern_family_reached_match_pattern_pattern ... ok

**C316** - WHEN a function returning `Event` has a guarded or binding `match` arm, `if let`, a loop, `break`, `continue`, a bare `return` or a pattern `let` THEN the system SHALL elaborate it, and IF the head of an `on` has more than one leaf set at run time THEN the system SHALL report `E0133`. (REF-03, AC 1)
Proof: run lang-elab-digital | test event_functions::ref03_ac1_function_returning_event_has_guarded_binding_match ... ok

**C317** - WHEN a row of the `Value` family names a form the spec makes legal THEN the system SHALL run the form, and WHEN it names a form the spec refuses THEN the system SHALL report the code the design's refusal map gives its sub-family (`E0112`, `E0121`, `E0125`, `E0133`, `E0140`, `E0161`, `E0180`, `E0183`, `E0185`, `E0187`, `E0188`, `E0189`, `E0222`, `E0342`, `E0343`, `E0404`). (REF-04, AC 1)
Proof: run lang-elab-values | test value_forms::ref04_ac1_row_value_family_names_form_spec_makes ... ok

**C318** - The system SHALL keep exactly four rows of the family, `ExternFunction`, `ExternModule`, `CallOfFunctionWithNoBodyExtern` and `CallOfGenericExternFunction`, each owned by `foreign-models` with its GAPS row. (REF-04, AC 2)
Proof: run lang-refusals | test ref04_ac2_keep_exactly_four_rows_family_externfunction_externmodule ... ok

**C319** - WHEN a row of the `Analog` family names a form the spec makes legal THEN the system SHALL run it, and WHEN it names a refusal THEN the system SHALL report the code of its sub-family (`E0141`, `E0180`, `E0188`, `E0206`, `E0244`, `E0410`, `E0413`, `E0416`, `E0451`, `E0459`, `E0702`, `E0703`, `E0706`). (REF-05, AC 1)
Proof: run lang-elab-analog | test analog_forms::ref05_ac1_row_analog_family_names_form_spec_makes ... ok

**C320** - WHEN a row of the `Digital` family names an operation on an array of carriers, a `let` in a definition or a carrier of a single-variant enum THEN the system SHALL run it, and WHEN it names a refusal THEN the system SHALL report `E0112`, `E0187`, `E0188`, `E0211`, `E0224`, `E0230`, `E0342` or `E0105` as its sub-family states. (REF-06, AC 1)
Proof: run lang-elab-digital | test digital_forms::ref06_ac1_row_digital_family_names_operation_array_carriers ... ok

**C321** - WHEN a row of the `Structure` family names a template array, a generated item, an initial value, a param of an elaboration-value type, a const argument or an instance form the spec makes legal THEN the system SHALL run it, and WHEN it names a refusal THEN the system SHALL report `E0126`, `E0180`, `E0210`, `E0311`, `E0314`, `E0342` or `E0353` as its sub-family states. (REF-07, AC 1)
Proof: run lang-elab-structure | test structure_forms::ref07_ac1_row_structure_family_names_template_array_generated ... ok

**C322** - WHEN a row of the `Generics` family is reached THEN the system SHALL run the form (`Default::default()`, a discriminant expression) or report `E0161`, `E0180`, `E0187` or `E0904` as its sub-family states. (REF-08, AC 1)
Proof: run lang-types-generics | test generics::ref08_ac1_row_generics_family_reached_run_form_default ... ok

**C323** - WHEN an item stands where the grammar does not place it THEN the system SHALL report a parse error or `E0383`, `E0121` or `E0303`; value items in a block SHALL be legal, and the family SHALL be deleted. (REF-09, AC 1)
Proof: run lang-msl | test errors::ref09_ac1_item_stands_where_grammar_does_not_place ... ok

**C324** - The system SHALL hold in `refusal/forms.rs` no row with `RefusalOwner::Unswept` and no row owned by `spec-closure`, and `tests/support/unswept_count.txt` SHALL read 0. (REF-10, AC 1)
Proof: run lang-refusals | test ref10_ac1_hold_refusal_forms_rs_no_row_refusalowner ... ok

**C325** - The system SHALL pin by a guard the count and the owner of the rows that stay: four, plus any row the task finds whose text is only about an `extern` function with no body, each owned by `foreign-models`. (REF-10, AC 2)
Proof: run lang-refusals | test ref10_ac2_pin_guard_count_owner_rows_stay_four ... ok

**C326** - WHEN a phase empties a row of the table THEN the same commits SHALL delete the row. (REF-10, AC 3)
Proof: run lang-refusals | test ref10_ac3_phase_empties_row_table_same_commits_delete ... ok

**C327** - The task breakdown SHALL enumerate, with the outcome of each, the rows no sub-family pattern names (the design lists twenty-one). (REF-10, AC 4)
Proof: run lang-refusals | test ref10_ac4_task_breakdown_enumerate_outcome_rows_no_sub ... ok

**C328** - WHEN two reactions commit to one signal at one instant THEN the last reaction in source order over the body SHALL win (commit sites numbered in source order; ABI §9.2). (CORE-01, AC 1)
Proof: run transpile-digital | test reaction::core01_ac1_two_reactions_commit_one_signal_one_instant ... ok

**C329** - WHEN an operating point is computed THEN the definitions SHALL settle before the first solve, and no `cross` SHALL fire from the unsettled state. (CORE-01, AC 2)
Proof: run solver-protocol | test protocol_operating_point::core01_ac2_operating_point_computed_definitions_settle_before_first ... ok

**C330** - WHEN a `dc` sweep runs THEN the discrete side SHALL start once per sweep, not once per point. (CORE-01, AC 3)
Proof: run solver-protocol | test protocol_operating_point::core01_ac3_dc_sweep_runs_discrete_side_start_once ... ok

**C331** - WHEN the step clamp acts at a scheduled reaction THEN the solver SHALL land on the tick, and the reaction SHALL read the solution at that tick. (CORE-01, AC 4)
Proof: run solver-transient | test landing_rule::core01_ac4_step_clamp_acts_scheduled_reaction_solver_land ... ok

**C332** - WHEN an analysis has no time (`op`, `dc`, the operating point of `ac`) THEN no `at` SHALL be armed. (CORE-01, AC 5)
Proof: run solver-protocol | test protocol_operating_point::core01_ac5_analysis_has_no_time_op_dc_operating ... ok

**C333** - WHEN a stop time lies between two ticks THEN the system SHALL round it by rule T2 of Part V, and IF it is out of range THEN the system SHALL report `E0502`. (CORE-01, AC 6)
Proof: run solver-transient | test landing_rule::core01_ac6_stop_time_lies_between_two_ticks_round ... ok

**C334** - WHEN `E0502` is reported THEN it SHALL name the instance, the statement (`at` or commit) and the instant. (CORE-01, AC 7)
Proof: run solver-transient | test landing_rule::core01_ac7_e0502_reported_name_instance_statement_commit_instant ... ok

**C335** - WHEN a `cover` is never hit THEN the test SHALL NOT fail for it, and the verdict SHALL count its hits by kind. (CORE-02, AC 1)
Proof: run api-records | test records::core02_ac1_cover_never_hit_test_not_fail_verdict ... ok

**C336** - WHEN `clamp` is applied to NaN THEN the result SHALL be NaN. (CORE-02, AC 2)
Proof: run transpile-digital | test environment::core02_ac2_clamp_applied_nan_result_nan ... ok

**C337** - IF `clamp` is called in a reaction with crossed bounds THEN the run SHALL fail with `E0105` and a message of the runtime, not a raw Rust panic. (CORE-02, AC 3)
Proof: run transpile-digital | test environment::core02_ac3_clamp_called_reaction_crossed_bounds_run_fail ... ok

**C338** - WHEN the host prints a param that is not scalar THEN the system SHALL print it leaf by leaf (`Top.p.x`). (CORE-03, AC 1)
Proof: run api-host | test composites::core03_ac1_host_prints_param_not_scalar_print_leaf ... ok

**C339** - WHEN the host sets a param with no device pin that nothing derives from THEN the system SHALL accept the `set`. (CORE-03, AC 2)
Proof: run api-host | test composites::core03_ac2_host_sets_param_no_device_pin_nothing ... ok

**C340** - WHERE the run key `ttol` or `dt_min` is given, the system SHALL use it as the session's crossing time tolerance or the transient's minimum step. (CORE-03, AC 3)
Proof: run api-session | test session::core03_ac3_where_run_key_ttol_dt_min_given ... ok

**C341** - WHEN a single root file has a stem that is a keyword or `std` (`module.msl`) THEN the system SHALL name its crate `<stem>_` and SHALL NOT report `E0171`. (CORE-03, AC 4)
Proof: run project | test project::core03_ac4_single_root_file_has_stem_keyword_std ... ok

**C342** - IF a device declares `WHOLE_ARRAY` on `DISCRETE_PIN_CHANGED`, a second writer of one written facet, a `size` that differs from the structure read, or a default shape that fails validation THEN the owner SHALL refuse the device at load or bind, naming the rule. (CORE-04, AC 1)
Proof: run abi-contract | test validate::core04_ac1_device_declares_whole_array_discrete_pin_changed ... ok

**C343** - WHEN a device gives an array parameter one value per element (ABI §2.5, the long form) THEN the thunk SHALL accept it. (CORE-04, AC 2)
Proof: run abi-thunks | test thunks::core04_ac2_device_gives_array_parameter_one_value_per ... ok

**C344** - WHEN a device has no reactions THEN the default `react` of the trait SHALL return `FAULT`. (CORE-04, AC 3)
Proof: run abi-thunks | test authored::core04_ac3_device_has_no_reactions_default_react_trait ... ok

**C345** - The solver SHALL recognise a known-flag layout field by what ABI §5.3 states, for `SESSION_PARAMETER` pins alone. (CORE-04, AC 4)
Proof: run solver-protocol | test protocol_host::core04_ac4_solver_recognise_known_flag_layout_field_what ... ok

**C346** - WHEN `cross(a, b)` has no `etol` THEN its default SHALL be the `ABSTOL` of the potential of the nature of `a` (amendment A4: the operand is a carrier, so the quantity is one by construction and the case "else the session default" of CD-104 has no program). (CORE-05, AC 1)
Proof: run solver-transient | test crossing_rules::core05_ac1_cross_e_has_no_etol_default_abstol ... ok

**C347** - IF a `switch` branch joins two floating nodes with an undriven control THEN the solve SHALL fail with `E0503` and SHALL NOT panic. (CORE-05, AC 2)
Proof: run analog-boundary | test boundary::core05_ac2_switch_branch_joins_two_floating_nodes_undriven ... ok

**C348** - WHEN a `dc` sweep runs a design with a record stream THEN the system SHALL deliver the records, one group per point. (CORE-05, AC 3)
Proof: run api-records | test grid::core05_ac3_dc_sweep_runs_design_record_stream_deliver ... ok

**C349** - The system SHALL declare `SFix<const N: usize, const F: usize>` and `UFix<N, F>` in `std::values` as structs over `Int<N>` and `UInt<N>` with `#[derive(Repr)]`, written in MSL with no intrinsic. (FIX-01, AC 1)
Proof: run lang-std | test fixed_point::fix01_ac1_declare_sfix_const_n_usize_const_f ... ok

**C350** - WHEN `SFix::<16, 4>::from(2.5)` is evaluated THEN the value SHALL hold the bits of the `Int<16>` 40, and `to_f64()` SHALL give 2.5. (FIX-01, AC 2)
Proof: run lang-std | test fixed_point::fix01_ac2_sfix_16_4_2_5_evaluated_value ... ok

**C351** - WHEN two fixed values of equal `N` and `F` are added THEN the result SHALL be the sum of their integer values, wrapping as `Int<N>` does. (FIX-01, AC 3)
Proof: run lang-std | test fixed_point::fix01_ac3_two_fixed_values_equal_n_f_added ... ok

**C352** - IF two fixed values of different `F` are added or compared THEN the system SHALL report `E0180` naming the missing impl. (FIX-01, AC 4)
Proof: run lang-std | test fixed_point::fix01_ac4_two_fixed_values_different_f_added_compared ... ok

**C353** - WHEN `SFix<N, F>` is multiplied by `SFix<M, G>` THEN the result SHALL be `SFix<{N + M}, {F + G}>` holding the exact product. (FIX-01, AC 5)
Proof: run lang-std | test fixed_point::fix01_ac5_sfix_n_f_multiplied_sfix_m_g ... ok

**C354** - WHEN the buck's PID is rewritten with fixed-point types and the run `startup` runs THEN every record of its `checks` stream and every duty word SHALL equal the `i32` version's, bit for bit. (FIX-01, AC 6)
Proof: run parity-control | test fix01_ac6_buck_s_pid_rewritten_fixed_point_types ... ok

**C355** - WHEN the feature merges THEN `docs/spec/` SHALL state each of the text decisions above as decided, and no two sections SHALL disagree on them. (TEXT-01, AC 1)
Proof: run lang-spec | test text_decisions::text01_ac1_feature_merges_docs_spec_state_text_decisions ... ok

**C356** - The system SHALL run `piperine check` over every example of the spec that is marked as a complete program, in a guard (SC-20). (TEXT-01, AC 2)
Proof: run lang-spec | test complete_examples::text01_ac2_run_piperine_check_over_example_spec_marked ... ok

**C357** - WHEN the feature merges THEN `docs/abi/` SHALL state CD-112 to CD-117 as decided, every `ABI §n.m` citation SHALL resolve (guard), and `analysis(Static)` SHALL read `is_static()`. (TEXT-02, AC 1)
Proof: run guards-documentation | test text02_ac1_feature_merges_docs_abi_state_cd_112 ... ok

**C358** - WHEN the feature merges THEN the Book SHALL state CD-121 to CD-148 as decided, SHALL hold no `.expect(`, no per-instance stream and no `$` path, and every listing SHALL keep its row of `tests/book/inventory.tsv`. (TEXT-03, AC 1)
Proof: run book | test inventory_guard::text03_ac1_feature_merges_book_state_cd_121_cd ... ok

**C359** - WHEN the Book changes THEN the Book and Spec artifacts SHALL be republished and the merge SHALL wait for the user's Book review. (TEXT-03, AC 2)
Proof: walk - WHEN the Book changes THEN the Book and Spec artifacts SHALL be republished and the merge SHALL wait for the user's Book review.

**C360** - WHEN `AckWithin`, `limvds` as a function value, integers wider than 64 bits through the compiled backend, a source that raises `E0333`, and generation in a module body are run THEN each SHALL pass, and its GAPS row SHALL be closed naming the test. (PROOF-01, AC 1)
Proof: run parity-values | test reruns::proof01_ac1_ackwithin_limvds_function_value_integers_wider_than ... ok

**C361** - WHEN the feature merges THEN each remaining `.cir` fixture SHALL have an MSL twin under `ToleranceContract`, with no tolerance retuned. (PROOF-02, AC 1)
Proof: run parity-twins | test corpus::proof02_ac1_feature_merges_remaining_cir_fixture_have_msl ... ok

**C362** - WHEN the feature merges THEN the buck's S1 at 3.3 V and S1b SHALL run, and the galleries of Appendices D, E and F SHALL be checked, elaborated and run, `Dram1T1C` with its `analog` block included. (PROOF-02, AC 2)
Proof: run lang-std | test galleries::proof02_ac2_feature_merges_buck_s_s1_3_3 ... ok

**C363** - The system SHALL hold a test from source naming each Part V rule U6 lists (record order in a microstep, tick rounding T2 to T4, `E0502`, `E0506`, a crossing between sweep points, a rejected step leaving no record). (PROOF-02, AC 3)
Proof: run solver-transient | test part_v_rules::proof02_ac3_hold_test_source_naming_part_v_rule ... ok

**C364** - WHEN `ac` runs a design with a digital part, and a `dc` sweep crosses a threshold THEN the results SHALL match the analytic values the tests state. (PROOF-02, AC 4)
Proof: run api-analyses | test mixed_analyses::proof02_ac4_ac_runs_design_digital_part_dc_sweep ... ok

**C365** - WHEN a reaction and a param default compute `5000.7 as u10`, `-3.9 as u10`, `f64::NAN as i8`, `-200.5 as i8`, `1e300 as i64`, `-0.5 as u8`, `300u16 as u8`, `-1i8 as u4`, `-1i4 as i8` THEN both SHALL give 1023, 0, 0, -128, 9223372036854775807, 0, 44, 15 and -1. (PROOF-03, AC 1)
Proof: run parity-values | test old_spec::proof03_ac1_reaction_param_default_compute_5000_7_u10 ... ok

**C366** - WHEN a reaction and a param default compute `1u8 << 9`, `200u8 >> 8`, `-100i8 >> 9`, `100i8 >> 9` and `1u8 << 300u16` THEN both SHALL give 0, 0, -1, 0 and 0. (PROOF-03, AC 2)
Proof: run parity-values | test old_spec::proof03_ac2_reaction_param_default_compute_1u8_9_200u8 ... ok

**C367** - WHEN the trace of §15.1 runs from source THEN its records SHALL list the instants, the applied values and the reactions in the order §15.1 and `index.md` §0.5 state after their rewrite to the solve-then-react order. (PROOF-03, AC 3)
Proof: run solver-protocol | test trace_15_1::proof03_ac3_trace_15_1_runs_source_records_list ... ok

**C368** - WHEN the feature merges THEN Appendix C.2.3 and G.38 SHALL say per item what runs, naming the test, and the twelve bare `VAMS x.y` citations SHALL name the LRM edition. (PROOF-03, AC 4)
Proof: run lang-spec | test text_decisions::proof03_ac4_feature_merges_appendix_c_2_3_g ... ok

**C369** - WHEN the feature merges THEN `GAPS.md` SHALL list no row of the 48 in scope, SHALL give each of the 35 outside rows the owner this spec names, and its counts SHALL match its rows. (PROOF-04, AC 1)
Proof: run guards-suite | test repository_records::proof04_ac1_feature_merges_gaps_md_list_no_row ... ok

**C370** - WHEN the feature merges THEN Appendix G SHALL record G1 and G2 with the answer, G.67 and G.68 SHALL be closed, and `.specs/STATE.md` SHALL hold the decisions of this feature as `MD` entries. (PROOF-04, AC 2)
Proof: run guards-suite | test repository_records::proof04_ac2_feature_merges_appendix_g_record_g1_g2 ... ok

**C371** - The system SHALL run the full gate of `CLAUDE.md` once, at final verification. (PROOF-04, AC 3)
Proof: walk - The system SHALL run the full gate of `CLAUDE.md` once, at final verification.

**C372** - The system SHALL hold, for every row of the four tables below, a test from source that shows the outcome after the change. (COMPAT-01, AC 1)
Proof: run lang-spec | test compatibility::compat01_ac1_hold_row_four_tables_below_test_source ... ok

**C373** - WHEN a phase starts THEN its first task SHALL run the test suite of `main` against the phase's rules and list every test whose outcome changes. (COMPAT-01, AC 2)
Proof: walk - WHEN a phase starts THEN its first task SHALL run the test suite of `main` against the phase's rules and list every test whose outcome changes.

**C374** - IF a program accepted on `main` changes outcome and is in no row below THEN the phase SHALL stop, add the row to this section and wait for the user's word on it. (COMPAT-01, AC 3)
Proof: walk - IF a program accepted on `main` changes outcome and is in no row below THEN the phase SHALL stop, add the row to this section and wait for the user's word on it.

**C375** - The system SHALL keep the outcome of every program of the "Not a change" list below, each held by a test. (COMPAT-02, AC 1)
Proof: run lang-spec | test compatibility::compat02_ac1_keep_outcome_program_not_change_list_below ... ok

**C376** - WHILE a closure, an iterator or a text is chosen, assigned or built in a loop at run time, the system SHALL keep running it as today, and a param that chooses one SHALL stay settable. (COMPAT-02, AC 2)
Proof: run lang-elab-values | test closures::compat02_ac2_while_closure_iterator_text_chosen_assigned_built ... ok

**C377** - WHEN `0.0 as UInt<1>` and `1.9999 as UInt<1>` are computed THEN the system SHALL give 0 and 1. (Edge case 1; NAME-10)
Proof: run parity-values | test number_widths::edge1_0_0_uint_1_1_9999_uint ... ok

**C378** - WHEN `-0.0 as i8` is computed THEN the system SHALL give 0. (Edge case 2; NAME-10)
Proof: run parity-values | test number_widths::edge2_0_0_i8_computed_give_0 ... ok

**C379** - WHEN a shift amount equals `N - 1` THEN the system SHALL give the ordinary shift. (Edge case 3; EVAL-07)
Proof: run lang-elab-values | test number_widths::edge3_shift_amount_equals_n_1_give_ordinary ... ok

**C380** - WHEN a generated array has no element (`for k in 0..0 { pub signal q: .. }`) THEN a read `m.q[0]` SHALL be `E0342`. (Edge case 4; GEN-01)
Proof: run lang-elab-structure | test generation::edge4_generated_array_has_no_element_k_0 ... ok

**C381** - WHEN a module holds two anonymous placements `a::Filter(x)` and `b::Filter(x)` THEN their paths SHALL be `Filter#[0]` and `Filter#[1]`, counted by the last segment. (Edge case 5; GEN-03)
Proof: run lang-elab-structure | test anonymous::edge5_module_holds_two_anonymous_placements_filter_x ... ok

**C382** - WHEN a body holds `let idt = ..` under a `for` and an anonymous `idt(x)` THEN the paths `idt[0]` and `idt#[0]` SHALL name two different things. (Edge case 6; GEN-03)
Proof: run lang-elab-structure | test anonymous::edge6_body_holds_let_idt_under_anonymous_idt ... ok

**C383** - IF a recursion's type or const arguments grow at each level THEN the system SHALL stop at the specialisation limit with `E0106`. (Edge case 7; EVAL-07, CODE-01)
Proof: run lang-elab-values | test evaluation::edge7_recursion_s_type_const_arguments_grow_level ... ok

**C384** - IF a contribution to a branch reads the flow of that branch and the branch has no potential contribution THEN the system SHALL report `E0353`. (Edge case 8; EVAL-08)
Proof: run lang-elab-analog | test branch_flows::edge8_contribution_branch_reads_flow_branch_branch_has ... ok

**C385** - WHEN `Tr::f(x)` is written with `x` a carrier and `Tr` implemented for the nature and for its value THEN the system SHALL choose the nature's impl. (Edge case 9; NAME-06)
Proof: run lang-types-generics | test lookup::edge9_tr_f_x_written_x_carrier_tr ... ok

**C386** - WHEN `fn f(a: u8, b: u8?, c: u8?)` is called as `f(1)`, `f(1, 2)`, `f(1, c: 3)` and `f(1, None, Some(3))` THEN `(b, c)` SHALL be `(None, None)`, `(Some(2), None)`, `(None, Some(3))` and `(None, Some(3))`. (Edge case 10; CALL-01)
Proof: run lang-types-values | test calls::edge10_fn_f_u8_b_u8_c_u8 ... ok

**C387** - WHEN `fn g(b: u8?)` is called as `g(Some(None))` or a parameter of type `Option<Option<u8>>` is given `None` THEN the system SHALL pass the argument as it is, with no lift (it unifies). (Edge case 11; CALL-01)
Proof: run lang-types-values | test calls::edge11_fn_g_b_u8_called_g_some ... ok

**C388** - WHEN a guard reads `on a.rise() && !b.changed()` THEN the event SHALL fire when `a` rises in a microstep in which `b` did not change. (Edge case 12; NAME-11)
Proof: run lang-elab-digital | test digital::edge12_guard_reads_rise_b_changed_event_fire ... ok

**C389** - WHEN a user nature implements `Add` and `a + b` is written on two carriers of it THEN the system SHALL give the result the amendment of phase 0 states for it (design item D-10: the operator as the path form `Add::add(a, b)`, so that it equals `a.add(b)`). (Edge case 13; NAME-07)
Proof: run lang-types-values | test operators::edge13_user_nature_implements_add_b_written_two ... ok

**C390** - IF a library implements a trait with a function `changed` for `Bit<u8>` THEN `x.changed()` in a crate that depends on it SHALL be `E0164`. (Edge case 14; NAME-06, CODE-01)
Proof: run lang-types-generics | test lookup::edge14_library_implements_trait_function_changed_bit_u8 ... ok

**Amendment A4** (2026-12-11). Its checks follow the edge cases, in the spec's order among themselves.

**C391** - The system SHALL declare `BehavioralVoltageSource` and `BehavioralCurrentSource` with the ports `p`, `n`, `controls: [Electrical; V]` and the param `value: F`, `F: Fn([Electrical; V], BehavioralEnvironment) -> f64`, and `SensingBehavioralVoltageSource` and `SensingBehavioralCurrentSource` with `controls`, `sense_p`, `sense_n` and `F: Fn([Electrical; V], [Electrical; I], [Electrical; I], BehavioralEnvironment) -> f64`, each sensing branch a short the device owns. (SM-19, AC 1)
Proof: run lang-std | test library::sm19_ac1_declare_behavioral_sources_controls_param_value_f ... ok

**C392** - WHEN `SensingBehavioralVoltageSource(y, gnd, [], [s], [t]) { value: |[], [sp], [sn], _| 2000.0 * i(sp, sn) }` is placed THEN `op`, `dc` and a transient SHALL give the closed-form values of SM-10's test, and `ac` its small-signal gain. (SM-19, AC 2)
Proof: run parity-behavior | test behavioral_sources::sm19_ac2_sensing_source_closure_reads_i_sp_sn ... ok

**C393** - WHEN `BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * v(a, b) }` is placed THEN the system SHALL infer `V = 2`, type the closure's parameters from the bound, and force `2 (v(a) − v(b))`. (SM-19, AC 3)
Proof: run parity-behavior | test behavioral_sources::sm19_ac3_closure_over_two_controls_infer_v_2 ... ok

**C394** - WHEN a twin of the `B` family runs THEN it SHALL match ngspice within `ToleranceContract`, `tc1`, `tc2`, `reciproctc`, `m` and `reciprocm` included. (SM-19, AC 4)
Proof: run parity-twins | test spice::sm19_ac4_twin_b_family_runs_match_ngspice_tolerancecontract ... ok

**C395** - The system SHALL declare `VoltageSource` and `CurrentSource` with two ports and the template param `waveform`, left out meaning none. (SM-20, AC 1)
Proof: run lang-std | test library::sm20_ac1_declare_voltagesource_currentsource_two_ports_template_param ... ok

**C396** - WHEN `let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };` is placed THEN the host SHALL read `i(v1)`, sweep `v1.dc` and name `v1` as the input of a transfer. (SM-20, AC 2)
Proof: run api-session | test value_input_instances::sm20_ac2_let_v1_voltagesource_a_gnd_dc_some ... ok

**C397** - WHEN `VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } }` runs a transient THEN the result SHALL equal, sample for sample, the result of `VoltageSource {}(a, gnd, pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n }())` on `main`. (SM-20, AC 3)
Proof: run parity-behavior | test waveform_templates::sm20_ac3_waveform_pulse_template_equals_main_sample_sample ... ok

**C398** - The system SHALL keep in `std::spice::constants` exactly `CHARGE`, `BOLTZMANN`, `PLANCK`, `VACUUM_PERMEABILITY`, `VACUUM_PERMITTIVITY`, `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY`, `SILICON_DIOXIDE_PERMITTIVITY`, `REFERENCE_TEMPERATURE`, `BOLTZMANN_OVER_CHARGE` and `VT0`. (SM-21, AC 1)
Proof: run lang-std | test library::sm21_ac1_keep_std_spice_constants_exactly_ten_names ... ok

**C399** - WHEN a constant that left `std::spice::constants` (`PI`, `EULER_NUMBER`, `ROOT_TWO`, `LOG10_E`, `LOG2_E`, `SPEED_OF_LIGHT`, `CELSIUS_TO_KELVIN`) is compared with ngspice-47's literal for it THEN the `std` value SHALL equal it bit for bit as `f64`. (SM-21, AC 2)
Proof: run parity-values | test constants::sm21_ac2_constant_left_std_spice_equals_ngspice_literal ... ok

**C400** - WHEN the parity suite runs after the move THEN no number SHALL move. (SM-21, AC 3)
Proof: run parity-twins | test spice::sm21_ac3_parity_suite_runs_move_no_number_moves ... ok

**C401** - WHEN `Bjt`, `Capacitor`, `SemiconductorCapacitor`, `VoltageControlledCurrentSource`, `CurrentSource` or a resistor is run at `m = 3` THEN its twin SHALL match ngspice within `ToleranceContract`. (SM-22, AC 1)
Proof: run parity-twins | test spice::sm22_ac1_adopting_device_run_m_3_matches_ngspice ... ok

**C402** - The system SHALL hold, for every device of `std::spice` that does not implement `InstanceMultiplicity`, a row of §22.13 rule 11 with the reason. (SM-22, AC 2)
Proof: run lang-std | test library::sm22_ac2_device_without_instancemultiplicity_has_row_reason ... ok

**C403** - WHEN the parity suite runs at `m = 1` after the adoption THEN no number SHALL move. (SM-22, AC 3)
Proof: run parity-twins | test spice::sm22_ac3_parity_suite_m_1_adoption_no_number ... ok

**C404** - The system SHALL declare `PI`, `TAU`, `E`, `SQRT_2`, `LN_2`, `LN_10`, `LOG2_E`, `LOG10_E` and `FRAC_1_SQRT_2` as associated constants of every float type, each the correctly rounded value of its width. (NAME-14, AC 1)
Proof: run lang-std | test library::name14_ac1_declare_pi_tau_e_associated_constants_float ... ok

**C405** - The system SHALL declare in `std::constants` `PI`, `EULER_NUMBER`, `ELEMENTARY_CHARGE` (1.602176634e-19), `BOLTZMANN_CONSTANT` (1.380649e-23), `PLANCK_CONSTANT` (6.62607015e-34), `SPEED_OF_LIGHT` (299792458.0), `ELECTRIC_CONSTANT` (8.8541878128e-12), `MAGNETIC_CONSTANT` (1.25663706212e-6), `CELSIUS_TO_KELVIN` (273.15), `AMBIENT_TEMPERATURE` (300.15), `DEFAULT_MULTIPLICITY` (1.0) and `inf`. (NAME-14, AC 2)
Proof: run lang-std | test library::name14_ac2_declare_std_constants_names_values ... ok

**C406** - IF a model names `Q`, `K_B`, `EPS0` or `E` as a constant of the prelude THEN the system SHALL report the unresolved name, and the help SHALL name `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `ELECTRIC_CONSTANT` or `EULER_NUMBER`. (NAME-14, AC 3)
Proof: run lang-pom | test resolve::name14_ac3_model_names_q_k_b_eps0_e ... ok

**C407** - The system SHALL hold no constant name in both the prelude and `std::spice::constants`. (NAME-14, AC 4)
Proof: run lang-std | test library::name14_ac4_hold_no_constant_name_prelude_std_spice ... ok

**C408** - The system SHALL declare `v`, `i`, `temp` and `pwr` as functions of `std::carriers` bounded by `Potential<Voltage>`, `Flow<Current>`, `Potential<Temperature>` and `Flow<Power>`, and SHALL take no name from an attribute of a nature. (NAME-15, AC 1)
Proof: run lang-std | test library::name15_ac1_declare_v_i_temp_pwr_functions_bounded ... ok

**C409** - IF `v(a)` is written with `a` of a nature that does not implement `Potential<Voltage>` THEN the system SHALL report `E0187`, at a use and in a generic definition alike. (NAME-15, AC 2)
Proof: run lang-types-carriers | test carriers::name15_ac2_v_written_nature_without_potential_voltage_e0187 ... ok

**C410** - WHEN a generic module declares `N: Continuous` and calls `potential` on an `N` THEN the system SHALL check the module once, in its definition, and SHALL instantiate it for every continuous nature; `flow` SHALL ask `N: Conservative`. (NAME-15, AC 3)
Proof: run lang-types-generics | test generic_modules::name15_ac3_generic_module_n_continuous_checked_once_definition ... ok

**C411** - WHEN a user writes `fn volts<N: Potential<Voltage>>(a: N) -> f64 { potential(a, None) }` THEN the one definition SHALL read `Electrical`, `VSignal` and a voltage nature the user declares. (NAME-15, AC 4)
Proof: run lang-elab-analog | test probes::name15_ac4_user_fn_volts_reads_electrical_vsignal_user ... ok

**C412** - WHEN `nature N;` is written, with or without generics THEN the system SHALL accept it as a carrier type that implements `Nature`, and IF a nature is written with a body THEN the system SHALL refuse it at the parse, the help naming the `impl` that replaces each field. (NAME-16, AC 1)
Proof: run lang-msl | test parser::name16_ac1_nature_n_written_accept_body_refused_parse ... ok

**C413** - IF a nature implements both `Discrete<V>` and `Potential<Q>`, neither of them, `Discrete` for two `V`, `Potential` for two `Q`, `Flow` for two `Q`, or `Flow` without `Potential` THEN the system SHALL report `E0201`. (NAME-16, AC 2)
Proof: run lang-types-carriers | test carriers::name16_ac2_nature_implements_both_neither_two_e0201 ... ok

**C414** - WHEN two continuous natures that implement `Potential<Q>` for one `Q` (and `Flow` for one `Q` where both implement it) are connected THEN the system SHALL accept the connection, and IF their `Q` are two declared types of the same spelling THEN the system SHALL refuse it as it refuses two different natures. (NAME-16, AC 3)
Proof: run lang-types-carriers | test carriers::name16_ac3_two_continuous_natures_one_q_connect ... ok

**C415** - WHEN a design is elaborated with its natures written as impls THEN the quantity name, the units and the `abstol` of every unknown in the IR SHALL equal, bit for bit, those of the same design with its natures written with fields on `main`. (NAME-16, AC 4)
Proof: run lang-elab-analog | test natures::name16_ac4_quantity_units_abstol_unknown_equal_bit_bit ... ok

**C416** - WHEN a module calls a param of closure type in its `analog` block with its ports, or with probes of its ports, as arguments THEN the system SHALL check, elaborate and run it, and each contribution SHALL get the partial of the closure's body against each probe it reads (EVAL-08 AC 3). (ELAB-12, AC 1)
Proof: run lang-elab-analog | test closure_params::elab12_ac1_module_calls_param_closure_type_analog_ports ... ok

**C417** - WHEN `ddx(f(v(a)), v(a))` is written with `f` a closure param THEN the system SHALL give the partial of the body of `f` against its first argument. (ELAB-12, AC 2)
Proof: run lang-elab-analog | test closure_params::elab12_ac2_ddx_f_v_a_v_a_closure_param ... ok

**C418** - WHEN the closure captured a param of the placer and the host `set`s that param THEN the system SHALL recompute the environment, the captured param SHALL stay settable (`structural false`), and the leaf SHALL stay fixed. (ELAB-12, AC 3)
Proof: run api-params | test closure_environment::elab12_ac3_closure_captured_param_host_sets_recompute_environment ... ok

**C419** - IF the closure bound to a param probes a node it captured, reads a carrier it captured, or reads `now()` or `temperature()` THEN the system SHALL report `E0321`, or `E0323` for an `analysis`-stage read. (ELAB-12, AC 4)
Proof: run lang-types-analog | test closure_params::elab12_ac4_bound_closure_probes_captured_node_reads_now ... ok

**C420** - IF a module is placed in the body of the closure THEN the system SHALL report `E0350`. (ELAB-12, AC 5)
Proof: run lang-elab-analog | test closure_params::elab12_ac5_module_placed_body_closure_e0350 ... ok

**C421** - WHEN a closure whose body probes only its own parameters and otherwise reads only params and constants (`|a: Electrical, b: Electrical| k * v(a, b)`) is bound to a param THEN the system SHALL accept it, and a call of it in `analog` with nodes SHALL have stage `continuous`. (ELAB-13, AC 1)
Proof: run lang-types-analog | test closure_params::elab13_ac1_closure_probes_own_parameters_bound_param_accept ... ok

**C422** - IF such a closure probes a node it captured THEN the system SHALL report `E0321`, and IF it reads `now()` THEN `E0323`. (ELAB-13, AC 2)
Proof: run lang-types-analog | test closure_params::elab13_ac2_closure_probes_captured_node_e0321_now_e0323 ... ok

**C423** - WHEN a module with a result is bound where a param of type `F: Fn(..) -> R` is asked THEN the device's call of the param SHALL be a placement, and an `idt` in the placed module SHALL integrate as it does placed by hand. (ELAB-13, AC 3)
Proof: run parity-behavior | test behavioral_sources::elab13_ac3_module_result_bound_fn_param_placed_idt ... ok

**C424** - WHEN a closure over a discrete carrier parameter (`|d: Bit, en: Bit| d && en`) is bound to a param and called in a `digital` block THEN the system SHALL accept it, its content stage `const` and the call's stage `discrete`. (ELAB-13, AC 4)
Proof: run lang-elab-digital | test closure_params::elab13_ac4_closure_discrete_carrier_parameter_digital_block ... ok

**C425** - IF a module declared without `-> T` has a parameter of a value type in its port list THEN the system SHALL report `E0324`, naming the parameter and the two forms that replace it (a param; a result). (CALL-06, AC 1)
Proof: run lang-types-modules | test ports::call06_ac1_module_without_result_value_type_port_e0324 ... ok

**C426** - WHEN a module declared with `-> T` lists parameters of value types after its carrier ports THEN the system SHALL accept them as operands and bind them by the one argument rule (CALL-01). (CALL-06, AC 2)
Proof: run lang-types-modules | test ports::call06_ac2_module_result_lists_value_types_operands ... ok

**C427** - WHEN `in a: Bit<T>` is connected to a discrete expression THEN the system SHALL make the anonymous definition it makes today. (CALL-06, AC 3)
Proof: run lang-elab-digital | test ports::call06_ac3_in_port_connected_discrete_expression_anonymous_definition ... ok

**C428** - WHEN an operator is placed THEN the system SHALL elaborate each operand in the placer, a placement inside the operand being an instance of the placer. (CALL-07, AC 1)
Proof: run lang-elab-structure | test instances::call07_ac1_operator_placed_operand_elaborated_placer ... ok

**C429** - WHEN an operand reads a param of the placer and the host `set`s that param THEN the next solve SHALL read the new value, and the param SHALL stay settable. (CALL-07, AC 2)
Proof: run api-params | test operands::call07_ac2_operand_reads_param_placer_host_sets_it ... ok

**C430** - WHEN an operator's body keeps the past of an operand, by an `idt` of it or by a signal of its own that carries it THEN the history SHALL belong to the operator's instance, under its path, one per instance. (CALL-07, AC 3)
Proof: run lang-elab-structure | test instances::call07_ac3_operator_body_places_ddt_idt_operand_history ... ok

**C431** - WHEN `idt(e)` is called with `e` any `f64` expression at most `continuous` THEN the system SHALL accept it and SHALL add no unknown for `e`, and `ddt(p, n)` SHALL be the time derivative of `potential(p, n)`. (CALL-07, AC 4)
Proof: run parity-behavior | test operands::call07_ac4_idt_any_f64_expression_ddt_branch_net_derivative ... ok

**C432** - WHEN a module implements `InstanceMultiplicity` THEN the system SHALL multiply by `M`, the product of `count` over the instance and its ancestors that implement it, every flow contribution and every noise density of the instance and of everything under it. (INST-01, AC 1)
Proof: run lang-elab-analog | test multiplicity::inst01_ac1_module_implements_instancemultiplicity_multiply_m_flow_noise ... ok

**C433** - WHEN such an instance probes the flow of its own potential branch THEN the system SHALL give the flow of one copy. (INST-01, AC 2)
Proof: run lang-elab-analog | test multiplicity::inst01_ac2_instance_probes_flow_own_potential_branch_one ... ok

**C434** - WHEN the host reads the flow at a port of such an instance THEN it SHALL read the total. (INST-01, AC 3)
Proof: run api-session | test multiplicity::inst01_ac3_host_reads_flow_port_instance_total ... ok

**C435** - WHEN a design is run with an instance of count `M` and again with `M` instances of count 1 on the same nodes THEN the node potentials, the port flows and the output noise SHALL agree within `ToleranceContract`. (INST-01, AC 4)
Proof: run parity-behavior | test multiplicity::inst01_ac4_count_m_against_m_instances_agree ... ok

**C436** - WHEN `count` reads a param and the host `set`s it THEN the next analysis SHALL use the new value. (INST-01, AC 5)
Proof: run api-params | test multiplicity::inst01_ac5_count_reads_param_host_sets_next_analysis ... ok

**C437** - IF `count` is not finite or not positive in a run THEN the analysis SHALL fail with `E0105` naming the instance. (INST-01, AC 6)
Proof: run api-analyses | test multiplicity::inst01_ac6_count_not_finite_positive_run_e0105 ... ok

**Amendment A4, decision A4.7** (2026-12-11). Its checks follow those of amendment A4, in the spec's order among themselves.

**C438** - The system SHALL declare `ddt`, `delay`, `last_accepted` and `convolve` in `std::core` as intrinsic functions whose first parameters are a carrier of a nature `N: Continuous` and an optional second one for a branch, and a call of one SHALL place nothing: the design SHALL hold no instance and no path for it. (HIST-01, AC 1)
Proof: run lang-std | test library::hist01_ac1_declare_ddt_delay_last_accepted_convolve_functions_over_carrier ... ok

**C439** - IF one of them is called with an `f64` expression in the place of the carrier (`ddt(c * v(p, n))`) THEN the system SHALL report `E0187`, the help naming the signal that replaces the expression. (HIST-01, AC 2)
Proof: run lang-types-analog | test history::hist01_ac2_f64_expression_place_carrier_e0187 ... ok

**C440** - WHEN a `fn` or a closure that receives a carrier calls `ddt` on it and is called in an `analog` block THEN the system SHALL check, elaborate and run it, and SHALL NOT report `E0350`. (HIST-01, AC 3)
Proof: run lang-elab-analog | test history::hist01_ac3_fn_closure_receives_carrier_calls_ddt ... ok

**C441** - WHEN two reads of `ddt(q)` stand in one module THEN they SHALL read one history, kept for the node. (HIST-01, AC 4)
Proof: run lang-elab-analog | test history::hist01_ac4_two_reads_ddt_q_one_history ... ok

**C442** - The truncation test of a `ddt` SHALL use the `ABSTOL` of the potential of the node's nature, and IF `ddt` is given a tolerance argument THEN the system SHALL refuse the call by the one argument rule (CALL-01). (HIST-01, AC 5)
Proof: run lang-elab-analog | test history::hist01_ac5_truncation_abstol_nature_no_tolerance_argument ... ok

**C443** - The system SHALL declare `cross` and `limit` in `std::core` as intrinsic functions over a carrier of a nature `N: Continuous` and `above`, `absdelta` and `last_crossing` in `std::analog` over one; IF one of the five is called with an `f64` expression in the place of the carrier THEN the system SHALL report `E0187`; WHEN `on cross(inp, inn)` and `limit(vbe, pnjlim)` over `signal vbe` are elaborated THEN the crossing and the limit of the IR SHALL equal those of `cross(v(inp) - v(inn))` and `limit(polarity * v(b, e), pnjlim)` on `main`; and IF `cross` is read where `a.rise()` of a discrete carrier is refused THEN the system SHALL report the code `rise()` gets there. (HIST-01, AC 6)
Proof: run lang-elab-analog | test history::hist01_ac6_cross_limit_over_carrier_ir_equals_main ... ok

**C444** - WHEN a signal-flow node has one potential contribution that does not depend on the node's own potential within the solve (§8.3.5), and only its own module reads it THEN the system SHALL hold no unknown and no matrix row for it, and a read of its potential SHALL be the value of that expression. (HIST-02, AC 1)
Proof: run lang-elab-analog | test explicit_nodes::hist02_ac1_signal_flow_node_explicit_no_unknown ... ok

**C445** - WHEN such a node is defined from `last_accepted` of itself THEN the system SHALL accept it as explicit, and IF the contribution reads the node's own potential within the solve THEN the node SHALL keep its unknown, as on `main`. (HIST-02, AC 2)
Proof: run lang-elab-analog | test explicit_nodes::hist02_ac2_defined_last_accepted_itself_explicit ... ok

**C446** - WHEN a module is written with a signal and `ddt` of it THEN its IR SHALL equal, term for term, the IR of the module written `ddt(expr)` on `main`, for the capacitor (`charge(q) +> capacitance * v(p, n); i(p, n) +> ddt(q);`), the inductor and a nonlinear junction charge. (HIST-02, AC 3)
Proof: run lang-elab-analog | test explicit_nodes::hist02_ac3_signal_ddt_ir_equals_ddt_expression_main ... ok

**C447** - WHEN the host names an explicit node THEN it SHALL read its value at the accepted solution, under the signal's path. (HIST-02, AC 4)
Proof: run api-session | test explicit_nodes::hist02_ac4_host_names_explicit_node_reads_value ... ok

**C448** - WHEN a reaction reads `ddt(q)` THEN it SHALL read the derivative at the instant its event fired. (HIST-02, AC 5)
Proof: run parity-behavior | test reactions::hist02_ac5_reaction_reads_ddt_q_instant_event ... ok

**C449** - The system SHALL declare in `std::analog` the signal-flow natures `Charge`, `Flux` and `Tracked` (impls of `Potential<Coulomb>`, `Potential<Weber>` and `Potential<Value>`, no `Flow`) and the probe functions `charge` and `flux`, and `idt`, `idtmod`, `slew`, `transition`, the `laplace_*` and the `zi_*` SHALL keep the operands they have on `main`. (HIST-02, AC 6)
Proof: run lang-std | test library::hist02_ac6_declare_charge_flux_tracked_operators_keep_operands ... ok

**C450** - WHEN `BehavioralVoltageSource(y, gnd, [a]) { value: |[a], _| 1n * ddt(a) }` runs a transient THEN the result SHALL match ngspice's `B` source with `ddt(v(a))` within `ToleranceContract`, and the design SHALL hold no instance for the `ddt`. (SM-19, AC 5)
Proof: run parity-behavior | test behavioral_sources::sm19_ac5_closure_calls_ddt_control_net_matches_ngspice ... ok

**C600** - WHEN `ddx(e, probe)` stands in a module-body `let` THEN the system SHALL check and elaborate it without `E0450`, and its value SHALL be the partial derivative of `e` against `probe` at the present iterate, equal to the same `ddx` written in the `analog` block. (SM-23, AC 1)
Proof: run api-session | test analog_intrinsics::sm23_ac1_ddx_in_body_let_is_the_partial_at_the_iterate ... ok

**C601** - WHEN a body `let` that `last_accepted` carries reads such a `let` THEN the system SHALL accept it, and WHEN an outer `ddx` differentiates a value that reads it THEN the result SHALL be the second partial derivative. (SM-23, AC 2)
Proof: run api-session | test analog_intrinsics::sm23_ac2_last_accepted_let_reads_ddx_outer_ddx_is_second ... ok

**C602** - WHEN a `fn` whose body calls `ddx` against a probe of a carrier it receives is called from the `analog` block or from a body `let` THEN the system SHALL accept it and give the value the call written inline gives. (SM-23, AC 3)
Proof: run api-session | test analog_intrinsics::sm23_ac3_fn_that_calls_ddx_gives_the_inline_value ... ok

**C603** - WHEN a reaction reads an expression of stage `linearized`, written there or reached through a function or a `let` THEN the system SHALL report `E0450`. (SM-23, AC 4)
Proof: run lang-types-analog | test positions::linearized_forms::sm23_ac4_reaction_reading_linearized_is_e0450 ... ok

**C625** - WHEN a module of `std::core::structure` or another placement stands in an arm of a conditional `if` or `match` whose condition is a body `let` THEN the system SHALL place it whatever the condition, which SHALL not be structural, and a generation `if` over a structural param SHALL place its arm alone (§8.3.4, the coordinator's relay of lane c, 2026-12-22, PARA REVISÃO). (SM-23, AC 5)
Proof: run lang-elab-analog | test operators::a_structure_module_in_an_arm_of_a_conditional_if_is_placed_whatever_the_condition ... ok

**C604** - WHEN a top-level `let` of an `analog` block has the name of a param, a port, a signal or a body `let` of its module THEN the host SHALL read it at `<instance>.analog.<name>` (`--print`, a table column, a record), and `<instance>.<name>` SHALL still name the item of the body. (SM-24, AC 1)
Proof: run api-session | test operating_point_lets::sm24_ac1_shadowing_analog_let_is_read_under_analog ... ok

**C605** - WHEN a top-level `let` of an `analog` block shadows nothing THEN `<instance>.analog.<name>` and `<instance>.<name>` SHALL give the same value. (SM-24, AC 2)
Proof: run api-session | test operating_point_lets::sm24_ac2_an_analog_let_that_shadows_nothing_reads_the_same_under_both_paths ... ok

**C606** - WHEN a path names `<instance>.analog.<name>` and no `analog` block of the instance's module binds a top-level `let` `name` THEN the host SHALL report `E0801`. (SM-24, AC 3)
Proof: run api-session | test operating_point_lets::sm24_ac3_analog_path_with_no_let_is_e0801 ... ok

**C607** - The system SHALL declare in `std::core` the enum `DelayInterpolation { Linear, Quadratic, Mixed }` and give `delay` the fourth parameter `#[stage(const)] order: Option<DelayInterpolation>`, left out `Linear`, the rule of `main`. (SM-25, AC 1)
Proof: run lang-std | test library::sm25_ac1_delay_declares_its_order ... ok

**C608** - WHEN `delay(x, td, max, Some(DelayInterpolation::Quadratic))` reads a time between accepted points THEN its value SHALL be the quadratic through the two neighbouring points and the point before them, so a quadratic input is read back exactly. (SM-25, AC 2)
Proof: run analog-boundary | test delay::sm25_ac2_quadratic_order_reads_a_quadratic_back ... ok

**C609** - WHEN the order is `Mixed` THEN the value SHALL be the quadratic one unless it leaves the range of the three points, and the linear one then. (SM-25, AC 3)
Proof: run analog-boundary | test delay::sm25_ac3_mixed_order_is_linear_where_the_quadratic_leaves_the_range ... ok

**C610** - WHEN a `delay` leaves the order out, or gives `Linear` THEN no number SHALL move. (SM-25, AC 4)
Proof: run api-session | test site_functions::sm25_ac4_delay_without_order_reads_as_before ... ok

**C611** - WHEN `second_integral` is continuous on `[0, ∞)` with `K(0) = 0`, its derivative `K'` (the unit step response) integrable at 0 but unbounded there, such as `K(τ) = 2 sqrt(τ / π)`, and `steady = K'(∞)` THEN the system SHALL accept it and run a transient. (SM-26, AC 1)
Proof: run api-session | test site_functions::sm26_ac1_kernel_with_unbounded_step_response_runs ... ok

**C612** - WHEN such a kernel convolves a ramp of slope 1 that starts at the operating point THEN the result at `t` SHALL be `K(t)`. (SM-26, AC 2)
Proof: run api-session | test site_functions::sm26_ac2_square_root_kernel_on_a_ramp_is_k_of_t ... ok

**C613** - The system SHALL declare in `std::complex`, re-exported by the prelude, the struct `Complex { re: f64, im: f64 }` with impls of `Add`, `Sub`, `Mul`, `Div` and `Neg`, the methods `new`, `from_polar`, `conj`, `abs`, `arg`, `scale`, `exp`, `ln` and `sqrt`, and the functions `matrix_product`, `matrix_inverse`, `matrix_square_root` and `matrix_exponential`. (SM-27, AC 1)
Proof: run lang-std | test library::sm27_ac1_complex_is_declared_with_its_operators_and_methods ... ok

**C614** - WHEN a model computes with the operators and the methods of `Complex`, on a value of the run or on one the elaborator folds THEN each result SHALL be the complex arithmetic of its operands, on the principal branch for `ln` and `sqrt`. (SM-27, AC 2)
Proof: run api-session | test complex_numbers::sm27_ac2_operators_and_methods_are_complex_arithmetic ... ok

**C615** - WHEN a model calls the matrix functions THEN `matrix_inverse` SHALL give the inverse, or `None` for a singular matrix, `matrix_product` the product, `matrix_square_root` the principal square root (§22.14), and `matrix_exponential` the exponential. (SM-27, AC 3)
Proof: run api-session | test complex_numbers::sm27_ac3_matrix_functions_give_their_closed_forms ... ok

**C616** - WHEN a model reads `is_operating_point()` in the operating point of `op` THEN it SHALL be true, beside `analysis(Analysis::Dc)`. (SM-28, AC 1)
Proof: run api-session | test operating_point_solves::sm28_ac1_op_is_an_operating_point ... ok

**C617** - WHEN it reads it at a point of a DC sweep THEN it SHALL be false at every point, while `analysis(Analysis::Dc)` is true. (SM-28, AC 2)
Proof: run api-session | test operating_point_solves::sm28_ac2_no_point_of_a_dc_sweep_is_an_operating_point ... ok

**C618** - WHEN it reads it in a transient THEN it SHALL be true in the operating point the transient starts from and false at every step. (SM-28, AC 3)
Proof: run api-session | test operating_point_solves::sm28_ac3_the_operating_point_of_a_transient_is_one_and_its_steps_are_not ... ok

**C619** - WHEN a parent reads `inst.analog.name`, a top-level `let` of the `analog` block of a child it places THEN the value SHALL be the `let`'s at the iterate the child computes it, the value the host reads at `<instance>.analog.<name>`. (SM-29, AC 1)
Proof: run api-session | test analog_reach::sm29_ac1_parent_reads_a_child_analog_let_at_the_iterate ... ok

**C620** - WHEN the placement stands under a generation `if` THEN the read SHALL give the value where its arm is elaborated, and be the error of a missing item where it is not. (SM-29, AC 2)
Proof: run api-session | test analog_reach::sm29_ac2_a_read_under_a_generation_if_follows_its_arm ... ok

**C621** - WHEN the child is hoisted, or run in a fused unit THEN the read SHALL give the same value. (SM-29, AC 3)
Proof: run api-session | test analog_reach::sm29_ac3_a_hoisted_or_fused_child_reads_the_same ... ok

**C622** - The system SHALL name the `let` by one path for host and parent: a parent's `inst.analog.name` and the host's `<instance>.analog.<name>` read the same item, and no other spelling reads it from the parent. (SM-29, AC 4)
Proof: run api-session | test analog_reach::sm29_ac4_host_and_parent_name_one_path ... ok

**C623** - WHEN the placer's own `analog` block reads `inst.analog.name` THEN the value SHALL be the one AC 1 gives. (SM-29, AC 5)
Proof: run api-session | test analog_reach::sm29_ac5_the_analog_block_that_places_reads_a_child_analog_let ... ok

**C624** - WHEN a module places a copy of itself under a generation `if` over a structural param it gives the copy false THEN elaboration SHALL place the copy once and stop, and the parent SHALL read the copy's `analog` `let`. (SM-29, AC 6)
Proof: run api-session | test analog_reach::sm29_ac6_a_module_places_a_copy_of_itself_under_a_structural_if ... ok

**C626** - WHEN a host writes, after the session opened, a param of a child whose value a parent's read took at elaboration (a literal or a default one, under `pub let` as under `.analog.`) THEN the write (a `set`, a sweep, a `sens` of it) SHALL be refused with `E0803` naming the reader and saying to give it as a run param; a param the parent passes on SHALL follow the parent's. (SM-29, AC 7)
Proof: run api-session | test analog_reach::sm29_ac7_a_write_the_read_would_not_see_is_refused ... ok

**C627** - WHEN that param is given as a run param and the top reads it THEN the read SHALL be computed with the value given. (SM-29, AC 8)
Proof: run api-session | test analog_reach::sm29_ac8_a_run_param_reaches_the_read ... ok

**C628** - WHEN the `let` read depends on a branch flow or `inflow()` of the child THEN the read SHALL give the flow of the child's branch. (SM-29, AC 9)
Proof: run api-session | test analog_reach::sm29_ac9_a_read_of_a_branch_flow_gives_the_child_flow ... ok

**C629** - WHEN the `let` read places a module, a noise source or an `ac_stim` THEN the read SHALL give the child's value and the design SHALL hold one instance of what it places. (SM-29, AC 10)
Proof: run api-session | test analog_reach::sm29_ac10_a_value_that_places_a_module_or_a_source_is_read ... ok

**C630** - WHEN the read stands in a `ddt` state, a `ddx` value or an operating-point variable and the `let`'s computation binds a local THEN the read SHALL give the value. (SM-29, AC 11)
Proof: run api-session | test analog_reach::sm29_ac11_a_read_where_the_reader_stands_alone_binds_what_it_needs ... ok

**C631** - WHEN the child is placed through a callable param THEN the read SHALL give its `let`. (SM-29, AC 12)
Proof: run api-session | test analog_reach::sm29_ac12_a_child_placed_through_a_callable_param_is_read ... ok

**C632** - WHEN a run param names a param, or one leaf of a composite one, that an instance below the top read THEN the read SHALL be computed with the value given. (SM-29, AC 13)
Proof: run api-session | test analog_reach::sm29_ac13_a_run_param_reaches_a_read_below_the_top ... ok

**C633** - WHEN a function or a closure that holds `ac_stim` or `bound_step` is used as a value, and not only called or given as a function argument, THEN the system SHALL accept it and give the value and the sites that its call written inline gives. (SM-23, AC 6)
Proof: run lang-elab-analog | test operators::a_function_that_holds_ac_stim_or_bound_step_is_used_as_a_value ... ok

**C634** - WHEN an `Option` argument of a module of `std::core` is written `Some(x)` or `None` THEN the system SHALL read it as it reads that argument given bare or left out: the `ac_stim` phase, the `ddt` abstol and the `limit` seed. (SM-23, AC 7)
Proof: run lang-elab-analog | test operators::an_option_argument_of_a_core_module_is_read_whatever_its_spelling ... ok

---

## Requirement Traceability

| Requirement | Criteria | Checks | Tasks | Phases |
| --- | --- | --- | --- | --- |
| SM-01 | 2 | C1–C2 | T58, T59, T115, T117, T291 | 1b, 3, 6g |
| SM-02 | 2 | C3–C4 | T48, T49, T50 | 1a |
| SM-03 | 4 | C5–C8 | T51, T52, T53, T54, T731 | 1a, 6i |
| SM-04 | 2 | C9–C10 | T62, T63, T295 | 1b, 6g |
| SM-05 | 2 | C11–C12 | T78, T89, T90 | 2a, 2b |
| SM-06 | 3 | C13–C15 | T109, T110, T111, T112, T295 | 3, 6g |
| SM-07 | 1 | C16–C16 | T55 | 1a |
| SM-08 | 2 | C17–C18 | T60, T61, T291 | 1b, 6g |
| SM-09 | 2 | C19–C20 | T64, T65, T295 | 1b, 6g |
| SM-10 | 2 | C21–C22 | T66, T67, T68 | 1b |
| SM-11 | 2 | C23–C24 | T56, T57 | 1a |
| SM-12 | 2 | C25–C26 | T69, T70, T71 | 1b |
| SM-13 | 1 | C27–C27 | T72, T291 | 1b, 6g |
| SM-14 | 2 | C28–C29 | T73, T296 | 1b, 6g |
| SM-15 | 1 | C30–C30 | T74, T270 | 1b, 6e |
| SM-16 | 1 | C31–C31 | T92, T93, T94 | 2b |
| SM-17 | 1 | C32–C32 | T113, T114, T295 | 3, 6g |
| SM-18 | 7 (AC 6 moved to `gradients`) | C33–C37, C39–C40 | T42, T95, T97, T98, T99, T100, T101, T102, T103, T105, T106, T115, T497, T500 | 0c, 2c, 3, 7d |
| SM-19 | 5 | C391–C394, C450 | T512, T515, T516, T517, T519, T481, T500 | 3b, 7c, 7d |
| SM-20 | 3 | C395–C397 | T513, T514, T518 | 3b |
| SM-21 | 3 | C398–C400 | T467 | 4c |
| SM-22 | 3 | C401–C403 | T483 | 7c |
| SM-23 | 7 | C600–C603, C625, C633–C634 | T730, T738 | 6i |
| SM-24 | 3 | C604–C606 | T731 | 6i |
| SM-25 | 4 | C607–C610 | T732 | 6i |
| SM-26 | 2 | C611–C612 | T733 | 6i |
| SM-27 | 3 | C613–C615 | T734 | 6i |
| SM-28 | 3 | C616–C618 | T735 | 6i |
| SM-29 | 13 | C619–C624, C626–C632 | T736, T737 | 6i |
| NAME-01 | 5 | C41–C45 | T127, T144, T145, T147, T148, T151, T893 | 4b, 4d, 6c |
| NAME-02 | 2 | C46–C47 | T131, T146 | 4c, 4d |
| NAME-03 | 5 | C48–C52 | T132, T143, T155, T158, T159, T474, T527 | 4c, 4e, 4f |
| NAME-04 | 5 | C53–C57 | T133, T160, T161, T163, T475, T525, T526 | 4c, 4e, 4f |
| NAME-05 | 5 | C58–C62 | T129, T149, T150 | 4b, 4d |
| NAME-06 | 7 | C63–C69 | T152, T153, T154, T155, T156, T157, T524, T531, T532, T535, T536, T537, T549, T555, T564, T568, T592, T581 | 4e, 4g, 4h, 5b |
| NAME-07 | 8 | C70–C77 | T134, T139, T142, T177, T178, T179, T180, T533, T196, T197, T198, T199, T548, T556, T558, T561, T562, T563, T565, T566, T567, T569, T571, T572, T573, T574, T575, T583, T584, T559, T588, T577 | 4c, 4g, 4h, 5b, 6b, 6c, 6h |
| NAME-08 | 4 | C78–C81 | T194, T195, T557, T582 | 4g, 4h, 6b |
| NAME-09 | 3 | C82–C84 | T140, T191, T192, T193, T508, T550, T680 | 4c, 4g, 4h, 6c |
| NAME-10 | 3 | C85–C87 | T141, T190, T261, T368, T551 | 4c, 4g, 6c, 9a, 4h |
| NAME-11 | 8 | C88–C95 | T135, T181, T182, T183, T184, T185, T541, T542, T576, T591 | 4c, 4g, 4h, 6f |
| NAME-12 | 4 | C96–C99 | T136, T138, T186, T187, T540, T578, T580 | 4c, 4g, 4h |
| NAME-13 | 4 | C100–C103 | T130, T138, T188, T189, T545 | 4b, 4c, 4g, 4h |
| NAME-14 | 4 | C404–C407 | T465, T466, T467 | 4c |
| NAME-15 | 4 | C408–C411 | T472, T475 | 4c, 4e |
| NAME-16 | 4 | C412–C415 | T164, T468, T469, T470, T471, T474 | 4c, 4e |
| HIST-01 | 6 | C438–C443 | T497, T498 | 7d |
| HIST-02 | 6 | C444–C449 | T488, T489, T490, T491, T496, T497, T499 | 7d |
| ELAB-01 | 4 | C104–C107 | T240, T247, T249, T252, T611 | 6a, 6b |
| ELAB-02 | 6 | C108–C113 | T248, T275, T276, T690, T691 | 6b, 6e |
| ELAB-03 | 3 | C114–C116 | T277 | 6e |
| ELAB-04 | 3 | C117–C119 | T266 | 6d |
| ELAB-05 | 3 | C120–C122 | T226, T227 | 5c |
| ELAB-06 | 5 | C123–C127 | T515, T279, T280, T281, T599 | 3b, 6f |
| ELAB-07 | 4 | C128–C131 | T282 | 6f |
| ELAB-08 | 3 | C132–C134 | T283, T284, T285, T286 | 6f |
| ELAB-09 | 3 | C135–C137 | T287 | 6f |
| ELAB-10 | 3 | C138–C140 | T288 | 6f |
| ELAB-11 | 2 | C141–C142 | T289 | 6f |
| ELAB-12 | 5 | C416–C420 | T476, T477, T478 | 6f |
| ELAB-13 | 4 | C421–C424 | T519, T478 | 3b, 6f |
| EVAL-01 | 6 | C143–C148 | T246, T250, T258, T259, T265, T293, T296, T305, T716, T752, T753 | 6a, 6b, 6c, 6g, 6h |
| EVAL-02 | 3 | C149–C151 | T241, T244 | 6a |
| EVAL-03 | 6 | C152–C157 | T242, T243, T251, T267, T268, T754, T775, T776, T777, T778, T779, T850 | 6a, 6b, 6c, 6d, 6g |
| EVAL-04 | 4 | C158–C161 | T253, T254, T255, T256, T257, T715, T750, T751, T755, T894, T895, T896 | 6c, 6h |
| EVAL-05 | 6 | C162–C167 | T269, T270, T271, T272, T273, T274, T290, T294 | 6e, 6g |
| EVAL-06 | 3 | C168–C170 | T314 | 7b |
| EVAL-07 | 5 | C171–C175 | T245, T260, T268 | 6a, 6c, 6d |
| EVAL-08 | 9 | C176–C184 | T77, T78, T79, T80, T81, T82, T83, T84, T85, T86, T87, T88, T91, T292, T772, T773, T774, T782 | 2a, 2b, 6g |
| EVAL-09 | 2 | C185–C186 | T262, T263 | 6c |
| STAGE-01 | 2 | C187–C188 | T208, T209 | 5a |
| STAGE-02 | 2 | C189–C190 | T211, T601 | 5a, 5b |
| STAGE-03 | 3 | C191–C193 | T212, T213, T229 | 5a, 5b, 5c |
| STAGE-04 | 3 | C194–C196 | T95, T96, T128, T209, T210 | 2c, 4b, 5a |
| STAGE-05 | 2 | C197–C198 | T224 | 5c |
| STAGE-06 | 2 | C199–C200 | T225, T730 | 5c, 6i |
| POS-01 | 6 | C201–C206 | T214, T215, T216, T381, T610 | 5b, 9c |
| POS-02 | 5 | C207–C211 | T217, T345 | 5b, 8b |
| POS-03 | 5 | C212–C216 | T3, T218, T219, T220, T228 | 0a, 5b, 5c |
| POS-04 | 6 | C217–C222 | T221, T222, T223, T730 | 5b, 6i |
| CALL-01 | 7 | C223–C229 | T137, T169, T170, T171, T172, T529, T544, T547 | 4c, 4f, 4g, 4h |
| CALL-02 | 4 | C230–C233 | T173, T174, T175, T176, T528, T530, T534, T539, T543, T546, T552, T554, T589, T590, T579, T700 | 4f, 4g, 4h, 5b, 6c |
| CALL-03 | 2 | C234–C235 | T310, T311, T312 | 7a |
| CALL-04 | 3 | C236–C238 | T313 | 7a |
| CALL-05 | 6 | C239–C244 | T321, T322, T323 | 7c |
| CALL-06 | 3 | C425–C427 | T511, T517, T520, T521, T522, T484 | 3b, 7c |
| CALL-07 | 4 | C428–C431 | T313, T497 | 7a, 7d |
| INST-01 | 6 | C432–C437 | T479, T480 | 7a |
| OWN-01 | 5 | C245–C249 | T336, T337, T338 | 8a |
| OWN-02 | 10 | C250–C259 | T337, T339, T340, T341, T342, T369 | 8a, 9a |
| CHK-01 | 6 | C260–C265 | T344, T346, T347, T348, T349, T350, T352 | 8b |
| STRM-01 | 6 | C266–C271 | T379, T380, T381, T382, T383 | 9c |
| STRM-02 | 1 | C272–C272 | T384, T385 | 9c |
| DIAG-01 | 4 | C273–C276 | T370, T371, T372, T509 | 4e, 9b |
| DIAG-02 | 5 | C277–C281 | T373, T374, T375, T376, T600 | 9b |
| DIAG-03 | 4 | C282–C285 | T364, T365, T366, T367 | 9a |
| DIAG-04 | 5 | C286–C290 | T377, T378 | 9b |
| VIS-01 | 1 | C291–C291 | T165 | 4e |
| VIS-02 | 3 | C292–C294 | T166, T167 | 4e |
| VIS-03 | 1 | C295–C295 | T168 | 4e |
| GEN-01 | 3 | C296–C298 | T324 | 7c |
| GEN-02 | 3 | C299–C301 | T325 | 7c |
| GEN-03 | 5 | C302–C306 | T315, T316, T317, T318, T319 | 7b |
| CODE-01 | 4 | C307–C310 | T22, T85, T154, T156, T166, T182, T213, T215, T245, T280, T321, T346, T367, T368, T369, T375, T381, T389, T390, T391 | 0c, 2b, 4e, 4g, 5b, 6a, 6f, 7c, 8b, 9a, 9b, 9c, 9d |
| EXC-01 | 3 | C311–C313 | T164, T392, T457, T458, T538, T560 | 4e, 9d, 12 |
| REF-01 | 1 | C314–C314 | T264 | 6c |
| REF-02 | 1 | C315–C315 | T271 | 6e |
| REF-03 | 1 | C316–C316 | T278 | 6e |
| REF-04 | 2 | C317–C318 | T66, T172, T192, T273, T297, T298, T299, T300, T301, T302, T304, T376 | 1b, 4f, 4g, 6e, 6h, 9b |
| REF-05 | 1 | C319–C319 | T90, T229, T303 | 2b, 5c, 6h |
| REF-06 | 1 | C320–C320 | T161, T343 | 4e, 8a |
| REF-07 | 1 | C321–C321 | T326 | 7c |
| REF-08 | 1 | C322–C322 | T200 | 4h |
| REF-09 | 1 | C323–C323 | T387, T717 | 9d |
| REF-10 | 4 | C324–C327 | T2, T75, T107, T116, T523, T201, T230, T306, T327, T358, T388, T393, T416, T456, T501 | 0a, 1b, 2c, 3, 3b, 4h, 5c, 6h, 7c, 7d, 8c, 9d, 10b, 11b |
| CORE-01 | 7 | C328–C334 | T398, T399, T400, T401, T402, T403 | 10a |
| CORE-02 | 3 | C335–C337 | T404, T405 | 10b |
| CORE-03 | 4 | C338–C341 | T406, T407, T408 | 10b |
| CORE-04 | 4 | C342–C345 | T409, T410, T411, T412 | 10b |
| CORE-05 | 3 | C346–C348 | T413, T414, T415 | 10b |
| FIX-01 | 6 | C349–C354 | T353, T354, T355, T356, T357 | 8c |
| TEXT-01 | 2 | C355–C356 | T23, T24, T25, T26, T27, T28, T29, T30, T31, T32, T33, T34, T35, T36, T37, T38, T39, T43, T44, T119, T120, T121, T122, T123, T124, T125, T126, T203, T204, T205, T206, T207, T232, T233, T234, T235, T236, T237, T238, T239, T308, T309, T329, T330, T331, T332, T333, T334, T335, T360, T361, T362, T363, T395, T396, T441, T442, T443, T445, T463, T486, T494 | 0c, 0d, 0e, 4a, 5a, 6a, 7a, 7d, 8a, 9a, 10a, 11b |
| TEXT-02 | 1 | C357–C357 | T40, T41, T45, T397 | 0c, 0d, 10a |
| TEXT-03 | 2 | C358–C359 | T320, T351, T386, T446, T447, T448, T449, T450, T451, T485, T495 | 7b, 7d, 8b, 9c, 11b |
| PROOF-01 | 1 | C360–C360 | T418, T419, T420, T421 | 11a |
| PROOF-02 | 4 | C361–C364 | T422, T423, T424, T425, T426, T427, T428, T429, T430, T431, T432, T433, T434, T435, T436, T437 | 11a |
| PROOF-03 | 4 | C365–C368 | T438, T439, T440, T444 | 11a, 11b |
| PROOF-04 | 3 | C369–C371 | T452, T453, T459, T460, T461, T462 | 11b, 13, 14 |
| COMPAT-01 | 3 | C372–C374 | T1, T46, T47, T75, T76, T107, T108, T116, T510, T520, T521, T523, T118, T201, T202, T230, T231, T306, T307, T319, T327, T328, T358, T359, T385, T393, T394, T416, T417, T454, T455, T456, T473, T492, T493, T494, T501 | 0a, 0d, 1a, 1b, 2a, 2c, 3, 3b, 4a, 4c, 4h, 5a, 5c, 6a, 6h, 7a, 7b, 7c, 7d, 8a, 8c, 9a, 9c, 9d, 10a, 10b, 11a, 11b |
| COMPAT-02 | 2 | C375–C376 | T46, T252, T454 | 0d, 6b, 11b |

**Coverage:** 129 requirements, 471 criteria and 14 edge cases, 485 checks, each owned by one task; every requirement is traced to at least one task. Amendment A4 added 12 requirements, 47 criteria and the checks C391 to C437; C49 moved from T132 to T474 and C56 from the removed T162 to T475. Its decision A4.7 added 2 requirements, 13 criteria and the checks C438 to C450; C33 moved from T97, C39 from T105 and C431 from T313 to T497. The orchestrator's ruling of 2026-12-12 (phase 3b) moved C394 and C423 from T481 to T519, C395 to C397 from the removed T482 to T518, and C425 to C427 from T484 to T522. Sub-phase 6i (2026-12-22) added SM-23 to SM-29, 35 criteria and the checks C600 to C634; T730 also re-pins C199, C200, C217 and C222, whose criteria SM-23 amends (user-approved 2026-12-22).

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none yet. Open for the user before phase 0's code tasks: the code of D-3 (T3).
**Dispatched:** none. The next task is T1.
**Walked:** nothing yet.
