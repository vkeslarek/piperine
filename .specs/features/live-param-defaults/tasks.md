# Live Param Defaults Tasks

## Execution Protocol (MANDATORY - do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the per-task cycle, check_proofs, the Verifier and the gates, with the one change the user fixed (below): lanes write without cargo and one lane builds.

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/live-param-defaults/design.md`
**Spec**: `.specs/features/live-param-defaults/spec.md`
**Status**: Built and judged (`verification-060.md`). Boxes ticked on 2027-01-02 from the code and the verdict. Open: T15 (not built: `sens` takes the derivatives of `gradients`, see `join.md`), the artifact of T19, the ledger box of T20, and T21 and T22 (the gate)
**Starts**: from the head of `all-join` (7d89d69d7 when this was written), or from `main` once `all-join` is `main`
**Worktree**: `/home/keslarek/Git/piperine-live-defaults`, branch `feature/live-param-defaults`. Each lane of phase 1: `/home/keslarek/Git/piperine-live-defaults-<lane>`, branch `live-param-defaults/<lane>`, cut from the same commit. `/var/tmp/spec-closure/lane-rules.md` binds every lane.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run ir**: `cargo test -p piperine-ir --test model --test text`
**Run plan**: `cargo test -p piperine-plan --lib`
**Run print**: `cargo test -p piperine-transpile --test print`
**Run types**: `cargo test -p piperine-language --test types_modules --test types_analog`
**Run elab**: `cargo test -p piperine-language --test elab_values --test elab_structure`
**Run api**: `cargo test -p piperine-api --lib`
**Run host**: `cargo test -p piperine-api --test host`
**Run session**: `cargo test -p piperine-api --test session`
**Run cli**: `cargo test -p piperine-cli --test commands`
**Run parity**: `cargo test -p piperine-parity --test source_structure`

## Execution model (the user's rule of 2026-12-24)

- **Sonnet implements, Opus verifies.** A task marked **Model: Opus** is delicate (the evaluator, the IR, the plan, the host's param table) and is written by Opus. Fable writes no code.
- **Phase 1 is eight lanes with disjoint files. A lane writes its whole batch and runs no cargo.** It writes against the signatures of `design.md`, "The contract", commits one task per commit and pushes. Its checks are reading, `/var/tmp/trunk-check/piperine check` for MSL texts, and `check_commit.py`.
- **Phase 2 is one lane: merge, one build, each `Run` line once, fix rounds.** A failure goes back to the model that owns the task.
- **The full gate runs once**, in T22. A rerun reruns only what failed.
- No new test target: tests are modules of the targets named above. No tolerance is written or moved. No free function, no macro, a doc comment on every item.
- A lane that needs a file outside its list, or a signature other than the contract's, stops and reports.

**Tasks an answer changes.** Q1 (a `clear`): adds tasks, changes none. Q2 other than "allowed": T13, T16, T17 (C14, C17). Q3 other than "refused": T15, T16 (C23). Q4 other than "refused": T9, T10, T16 (C22, C26). Q5 not approved: the lanes may still write, and nothing merges: the code would contradict §8.1.2 as it stands (code rule 1), and the guard of `POSITIONS` against Appendix B.2.1 fails without T19.

---

## Test Coverage Matrix

> From `CLAUDE.md` (zero warnings; a target lives in the crate it exercises; never weaken an assertion; re-pins are exact), `.specs/features/host-analyses/tasks.md` (the shape of the matrix in this repository) and the spec's oracles: a cold run with the same values, and the closed forms of the divider.

| Code layer | Required test type | Coverage expectation | Location pattern | Run command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| IR model, printer, `Ir::check` (`piperine-ir`) | integration | every rule of `design.md` "piperine-ir": print, round trip, each check finding | `crates/piperine-ir/tests/{model,text}/*.rs` | `Run ir` |
| `DerivePlan` (`piperine-plan`) | unit | order, both sources, shared functions, `readers`, `giving`, `defaulting` | `#[cfg(test)]` of `crates/piperine-plan/src/derive.rs` | `Run plan` |
| `DerivePrinter` (`piperine-transpile`) | integration | one function per expression, the export, an unchanged source | `crates/piperine-transpile/tests/print/derive.rs` | `Run print` |
| Checker (`types/`) | integration over MSL source | row 7, the closure, each re-pin of `design.md` | `crates/piperine-language/tests/{types_modules,types_analog}/*.rs` | `Run types` |
| Elaboration (`elaboration/`) | integration over MSL source | spec examples 1 to 5 as IR; every fold site of `design.md` | `crates/piperine-language/tests/elab_values/params.rs` | `Run elab` |
| `Params`, `HostWrite` (`piperine-api`) | unit | every branch of the host-given rule | `#[cfg(test)]` of `crates/piperine-api/src/params.rs` | `Run api` |
| Session over MSL source | integration, compiled design | every AC of the spec by value, code and names in the message | `crates/piperine-api/tests/host/live_defaults.rs`, `crates/piperine-api/tests/session/metadata.rs` | `Run host`, `Run session` |
| Command line | integration (child process) | `info` and `run --param` of example 1 | `crates/piperine-cli/tests/commands/info.rs` | `Run cli` |
| Documents | guards | the guard of `POSITIONS` against B.2.1; suite hygiene | existing guards | `Build`, `Run types` |

## Gate Check Commands

| Gate level | When to use | Command |
| ---------- | ----------- | ------- |
| Quick | phase 1 tasks | none: `check_commit.py` and reading (the user's rule: no cargo in a writing lane) |
| Full | T21 | the `Build` line, then each `Run` line once |
| Build | T22 | the `Build` line with the `--no-run` lines of `examples/buck/README.md`, `cargo test --workspace` once, the buck stage |

---

## Execution Plan

### Phase 1: eight writing lanes (parallel between lanes, no cargo)

An arrow is a dependency inside a lane; a lane's tasks are written in number order.

```
T1 -> T2
T1 -> T3
T4 -> T5
T6 -> T7
T7 -> T8
T6 -> T9
T8 -> T10
T9 -> T10
T13 -> T14
T14 -> T15
T16 -> T17
T17 -> T18
T19 -> T20
```

| Lane | Tasks | Model | Files (only this lane edits them) |
| ---- | ----- | ----- | --------------------------------- |
| ir | T1, T2, T3 | Opus (T2 Sonnet) | `crates/piperine-ir/src/`, `crates/piperine-ir/tests/{model,text}/` |
| checker | T4, T5 | Sonnet | `crates/piperine-language/src/types/`, `crates/piperine-language/tests/{types_modules,types_analog}/` |
| elaboration | T6 to T10 | Opus | `crates/piperine-language/src/elaboration/`, `crates/piperine-language/tests/elab_values/params.rs` |
| plan | T11 | Opus | `crates/piperine-plan/src/{derive,lib}.rs` |
| transpile | T12 | Sonnet | `crates/piperine-transpile/src/print/derive.rs`, `crates/piperine-transpile/tests/print/derive.rs` |
| api | T13, T14, T15 | Opus (T14, T15 Sonnet) | `crates/piperine-api/src/{params,session}.rs`, `crates/piperine-api/src/session/host_write.rs` |
| tests | T16, T17, T18 | Sonnet | `crates/piperine-api/tests/host/{live_defaults,main}.rs`, `crates/piperine-api/tests/session/metadata.rs`, `crates/piperine-cli/tests/commands/info.rs` |
| docs | T19, T20 | Sonnet | `docs/spec/`, `.specs/STATE.md`, `crates/piperine-language/tests/support/compat_ledger.tsv` |

### Phase 2: merge and prove (one lane, the only one that runs cargo)

```
T21 -> T22
```

---

## Task Breakdown

### T1: The IR carries a live default and who holds it

**Model**: Opus
**What**: `LiveDefault`, `BodyData::live_defaults`, `InstanceData::live_defaults`, `IrBuilder::live_default`, `IrBuilder::set_live_defaults`, `Body::live_defaults`, `Body::live_default`, `Instance::live_defaults`, the export in `lib.rs`, exactly as `design.md` "piperine-ir" gives them
**Where**: `crates/piperine-ir/src/model/body.rs` (with `model.rs`, `build.rs`, `model/reading.rs`, `lib.rs`: one type and its accessors)
**Depends on**: None
**Reuses**: `FrozenParam` and `IrBuilder::frozen_param` (`build.rs:476`); `set_param_origins` (`build.rs:811`)
**Requirement**: LPD-03, LPD-06
**Done when**:
- [x] the signatures match the contract character for character
- [x] both lists are `serde(default, skip_serializing_if = "Vec::is_empty")`, and `release_spare_capacity` shrinks the instance's
- [x] `crates/piperine-ir/tests/text/serialization.rs` gains a round trip of a body and an instance with a live default, and a design without one serializes no `live_defaults` key
**Tests**: integration
**Gate**: quick
**Commit**: `feat(ir): carry a live default and the instances that hold it`

---

### T2: The printer writes a live default

**Model**: Sonnet
**What**: the body line `live <param> = <expression>` after the `frozen` lines and the instance suffix `  live (<param>, ..)`, both absent when the list is empty
**Where**: `crates/piperine-ir/src/model/print/body.rs`
**Depends on**: T1
**Reuses**: the `frozen` lines (`print/body.rs:245`), the `origins (..)` suffix (`print/body.rs:476`)
**Requirement**: LPD-06
**Done when**:
- [x] `crates/piperine-ir/tests/text/print.rs` pins both forms and that a design without a live default prints what it printed
**Tests**: integration
**Gate**: quick
**Commit**: `feat(ir): print a live default and the params that hold it`

---

### T3: `Ir::check` holds a live default to its rules

**Model**: Opus
**What**: the findings of `design.md` "piperine-ir", last bullet: a param out of range, two entries for one param, a structural param, a type that differs, a read of a param not before it, a read of a carrier, node, probe, local, flow or the environment, an instance index with no `LiveDefault`, an unordered or repeated index
**Where**: `crates/piperine-ir/src/model/check/code.rs` (the walk of `check/ids.rs` gains the expression id)
**Depends on**: T1
**Reuses**: the rule of `ChildValue::Expression` (`check/code.rs:119`), `check/ids.rs:348`, `check/parents.rs:62`
**Requirement**: LPD-14
**Done when**:
- [x] `crates/piperine-ir/tests/model/check.rs` has one test per finding, each asserting the finding's text names the param
**Tests**: integration
**Gate**: quick
**Commit**: `feat(ir): check what a live default reads`

---

### T4: Row 7 of the position table admits a param

**Model**: Sonnet
**What**: row 7 of `POSITIONS` becomes `structural: false`, `admits: Admits::Stage(Stage::Param)`
**Where**: `crates/piperine-language/src/types/stage/positions.rs`
**Depends on**: None
**Reuses**: row 8 (a bound param value), which admits `param` the same way
**Requirement**: LPD-01
**Done when**:
- [x] `crates/piperine-language/tests/types_analog/positions.rs:52` is re-pinned to "the default of a param admits at most `param`", with the reason of `design.md` in a comment
- [x] a default that reads `now()` is still `E0321` and one that reads `temperature()` still `E0323` (existing tests, untouched)
**Tests**: integration
**Gate**: quick
**Commit**: `feat(lang): the default of a param admits a param`

---

### T5: The checker closes structural params over defaults

**Model**: Sonnet
**What**: in `Checker`, the default of `owner` adds its earlier reads to `structural_params` only when `owner` is in the set or of an elaboration-value type, repeated to a fixed point, and once more after `deciding_presence`; `PositionJudge` keeps `default_owners` for it
**Where**: `crates/piperine-language/src/types/check.rs`
**Depends on**: T4
**Reuses**: `default_owner` (`types/stage/judge.rs:132`), `Design::declared_before`
**Requirement**: LPD-01, LPD-02
**Done when**:
- [x] `types_modules/structural_params.rs::stage05_ac1_param_read_position_admits_only_const_row` is re-pinned: `base` is `false`
- [x] `...::the_checker_and_the_key_params_agree_on_what_is_structural` is re-pinned and gains the case `follows` as an array length, where `base` is structural
- [x] new `a_default_of_a_structural_param_fixes_what_it_reads`: a chain of three defaults ending in an array length marks all three; the same chain ending in a value marks none
- [x] new `a_default_of_a_str_param_fixes_what_it_reads`
**Tests**: integration
**Gate**: quick
**Commit**: `feat(lang): only a default fixed at elaboration fixes what it reads`

---

### T6: The elaborator closes the keys over defaults

**Model**: Opus
**What**: `params_read_by_defaults` keeps a read only when the later param is fixed at elaboration; it leaves `classify_folded_param_keys`; a new `classify_default_reads` runs after `classify_key_params` and repeats with `params_that_feed_key_params` until no key is added
**Where**: `crates/piperine-language/src/elaboration/structure/structural.rs` (and the one call in `elaboration/elaborator.rs:189`)
**Depends on**: None
**Reuses**: `operator_keys` (`structural.rs:942`), which already closes over the defaults of keys
**Requirement**: LPD-01, LPD-02
**Done when**:
- [x] the module documentation of `structural.rs` states the rule as spec R1
- [x] no other classifier is reordered
**Tests**: integration (written in T10, the lane's test task, which is the first commit of the lane that can state the IR)
**Gate**: quick
**Commit**: `feat(lang): a key's default alone makes its reads keys`

---

### T7: A live default is lowered as an expression

**Model**: Opus
**What**: `lower_param` folds a default whose every read is a key, and otherwise lowers it with `lower_expression`, records `LiveDefault` on the body and sets `BodyParam::default` to the fold over the defaults of the params before it (`None` when it does not fold)
**Where**: `crates/piperine-language/src/elaboration/structure/body.rs`
**Depends on**: T6
**Reuses**: the lowering of the param's `where` (`body.rs:346`); `default_at` (`body.rs:136`)
**Requirement**: LPD-03, LPD-06
**Done when**:
- [x] the readers of `BodyParam::default` (`crates/piperine-plan/src/plan/builder.rs:160`, `crates/piperine-plan/src/netlist.rs:272`) are read and the commit message says what each does with the new value
- [x] a generic module's instance lowers its default under its own substitution (`lower_body` sets it before `lower_param` runs)
- [x] a default the lowering refuses reports the lowering's diagnostic and records nothing
**Tests**: integration (T10)
**Gate**: quick
**Commit**: `feat(lang): lower a default that reads a live param`

---

### T8: A placement records the params that hold their default

**Model**: Opus
**What**: `bind_params` returns the indices that took the default of a param whose body has a `LiveDefault`; `place` gives them to `IrBuilder::set_live_defaults`
**Where**: `crates/piperine-language/src/elaboration/structure/placement.rs`
**Depends on**: T7
**Reuses**: `param_origins` and its `set_param_origins` call (`placement.rs:163-167`)
**Requirement**: LPD-03, LPD-07
**Done when**:
- [x] a param bound by the placement, by an alias block or by a template is not listed; the top's own params are listed like any instance's
- [x] the elaborated values of every instance are what trunk gives
**Tests**: integration (T10)
**Gate**: quick
**Commit**: `feat(lang): record the params of an instance that hold their default`

---

### T9: A frozen read follows a default to the params it reads

**Model**: Opus
**What**: `freeze_params` and `freeze_params_of_the_instance`, when they list a param the placement did not give, list the params its default reads, transitively
**Where**: `crates/piperine-language/src/elaboration/structure/reach/frozen_params.rs`
**Depends on**: T6
**Reuses**: `freeze_what_gives` (`frozen_params.rs:89`), `collect_params`
**Requirement**: LPD-11
**Done when**:
- [x] spec example 3 lists `u.g` and `u.r` among the frozen params of `Top`'s body
- [x] a param the placement gave is followed through the placement as today, not through its default
**Tests**: integration (T10)
**Gate**: quick
**Commit**: `feat(lang): a read taken at elaboration fixes what its default reads`

---

### T10: The elaboration of the five examples is pinned

**Model**: Opus
**What**: the tests of T6 to T9 and of every fold site of `design.md` "Elaboration", item 5: the re-pin of `a_default_that_reads_earlier_params_is_folded_per_instance` and the new tests the checks C1, C2, C4, C5, C26 and C36 name
**Where**: `crates/piperine-language/tests/elab_values/params.rs`
**Depends on**: T8, T9
**Reuses**: `SourceElaboration::ir`; the five examples of the spec, verbatim
**Requirement**: LPD-01, LPD-02, LPD-03, LPD-06, LPD-11
**Done when**:
- [x] each example of the spec is a test that reads `structural`, `live_defaults` of the body and of each instance, and the instance values
- [x] one test per fold site of item 5 states why it is unchanged (a key's default reads keys; a const generic is no param; a node choice reads keys)
- [x] a grep of `\.default\b` and `default_at` under `crates/piperine-language/src/elaboration` finds no site outside item 5 and T7 to T9; a site it finds is reported, not patched
**Tests**: integration
**Gate**: quick
**Commit**: `test(lang): pin the elaboration of a live default`

---

### T11: The derive plan binds a default

**Model**: Opus
**What**: `DeriveSource`, `DeriveBinding::{source, body}`, `DeriveFunction`, `DerivePlan::functions`, the order of `bindings`, shared `function_index`, `readers` as positions, `giving` (placement), `defaulting`, `deriving`, as `design.md` "piperine-plan" gives them
**Where**: `crates/piperine-plan/src/derive.rs` (and the export in `lib.rs`)
**Depends on**: None
**Reuses**: `DeriveParamReads::of`; `ChildIndex`
**Requirement**: LPD-03, LPD-05
**Done when**:
- [x] the inline tests cover: a default binding of an instance (`parent == child`); a chain inside an instance in declaration order; a placement binding before the default bindings of the same instance and both before the children's; two instances of one body sharing one function; `giving` blind to a default binding; `readers` seeing both sources
- [x] the three existing tests pass unchanged except `readers`, whose asserted values are the same numbers
**Tests**: unit
**Gate**: quick
**Commit**: `feat(plan): a default over live params is a derive binding`

---

### T12: One derive function per expression

**Model**: Sonnet
**What**: `DerivePrinter::text` prints one `derive_<k>_` per `DerivePlan::functions()` entry, reading the body by `DeriveFunction::body`, with one arm each; the comment names the first binding
**Where**: `crates/piperine-transpile/src/print/derive.rs`
**Depends on**: None
**Reuses**: `ExpressionPrinter::of_placement`; `PinLayout::in_ir`
**Requirement**: LPD-05, LPD-06
**Done when**:
- [x] `crates/piperine-transpile/tests/print/derive.rs` pins: a default binding's function over its own instance's params; two instances, one function; the symbol and the signature of the export; the source of a design with no binding, unchanged
- [x] `LibraryPrinter::reached` (`print/library.rs:488`) is read: it takes the expressions from the bindings and needs no change, or the commit says what changed
**Tests**: integration
**Gate**: quick
**Commit**: `feat(transpile): print one derive function per expression`

---

### T13: The table recomputes a default until the host gives the param

**Model**: Opus
**What**: `Params::changes_together` applies a `DeriveSource::Default` binding only when its param is neither given in this write nor in `host_set`; `refuse_derived` refuses a placement binding only; `Params::holds_default`
**Where**: `crates/piperine-api/src/params.rs`
**Depends on**: None
**Reuses**: `host_set` and `apply` (`params.rs:163,586`)
**Requirement**: LPD-03, LPD-07, LPD-09, LPD-13
**Done when**:
- [x] inline tests over a hand-built IR: a chain of two defaults; a default behind a placement binding; a host-given default param is skipped and what reads it is recomputed from the host's value; `r` and `g` given together keep `g` in either order; a refused write leaves `host_set` and every value as before; `Underived` names the default param in `E0802`
- [x] the four existing tests pass untouched
**Tests**: unit
**Gate**: quick
**Commit**: `feat(api): a set recomputes the defaults that read it`

---

### T14: A refused `where` is traced through a default

**Model**: Sonnet
**What**: `HostWrite::reaches` follows `plan.deriving(..)` and stops at a default binding whose param the table holds as host-given
**Where**: `crates/piperine-api/src/session/host_write.rs`
**Depends on**: T13
**Reuses**: `Params::holds_default`
**Requirement**: LPD-09
**Done when**:
- [x] an inline test: the `E0802` of `set r = 0.05` on spec example 1 names `r`, its value and the `where` of `g`
**Tests**: unit
**Gate**: quick
**Commit**: `feat(api): name the set that breaks the where of a default`

---

### T15: `sens` sees the params that hold a default

**Model**: Sonnet
**What**: `ParamPath::derived` also lists each param of the same instance in `Instance::live_defaults` whose `LiveDefault` reads this param, transitively, as `<param> (its default)`
**Where**: `crates/piperine-api/src/session.rs`
**Depends on**: T14
**Reuses**: `DeriveParamReads::reads`
**Requirement**: LPD-12
**Done when**:
- [ ] an inline test over a hand-built IR lists `g (its default)` and `g2 (its default)` for `r`, and nothing for `g2`
**Tests**: unit
**Gate**: quick
**Commit**: `feat(api): a default is a dependant a sensitivity names`

---

### T16: The session proofs of a live default

**Model**: Sonnet
**What**: the module `live_defaults` of the target `host`: the tests the checks C6 to C9, C13, C14, C16, C19 to C23 and C27 to C35 name, over the spec's examples verbatim, each value from a closed form or a cold run
**Where**: `crates/piperine-api/tests/host/live_defaults.rs` (and its `mod` line in `tests/host/main.rs`)
**Depends on**: None
**Reuses**: the helpers of `crates/piperine-api/tests/host/derived.rs` (`open`, `op`, `run`, `column`, `close`); `batch_sweep.rs` for the batch points
**Requirement**: LPD-03, LPD-04, LPD-07, LPD-09 to LPD-12, LPD-15 to LPD-19
**Done when**:
- [x] the file opens with a `//!` scope header
- [x] every refusal asserts the code and the names in the message
- [x] the cold-run comparisons assert every printed column
**Tests**: integration
**Gate**: quick
**Commit**: `test(api): a default follows the param it reads`

---

### T17: The metadata of a default-held param

**Model**: Sonnet
**What**: the tests of C17 and C18: origin `default` with the recomputed value after a `set` of `r`; origin `host` after a `set` of `g`; `structural` false for the four params of example 1
**Where**: `crates/piperine-api/tests/session/metadata.rs`
**Depends on**: T16
**Reuses**: `metadata_lists_a_derived_param_at_the_value_the_run_uses` (`tests/host/derived.rs:296`)
**Requirement**: LPD-08
**Done when**:
- [x] two tests, each asserting value, origin and `structural`
**Tests**: integration
**Gate**: quick
**Commit**: `test(api): the origin and value of a param that holds its default`

---

### T18: The command line over example 1

**Model**: Sonnet
**What**: `piperine info` of example 1 prints `structural false` for `Top.k`, `Top.fed.r`, `Top.fed.g`, `Top.both.r`, `Top.both.g`; `piperine run --param both.r=4` prints the node voltage of `g2 = 0.5`
**Where**: `crates/piperine-cli/tests/commands/info.rs`
**Depends on**: T17
**Reuses**: the existing `info` table tests of that file
**Requirement**: LPD-01, LPD-04
**Done when**:
- [x] one test per command, the table rows compared whole
**Tests**: integration
**Gate**: quick
**Commit**: `test(cli): info and run of a design with a live default`

---

### T19: The specification states option 2 (PARA REVISÃO)

**Model**: Sonnet
**What**: amendments A1 to A9 of `design.md`, word for word, each marked `(PARA REVISÃO, live-param-defaults, 2026-12-24)`. Runs only once the coordinator, under the user's mandate, or the user, says so
**Where**: `docs/spec/part_iii_structure.md` (with `appendix_b_grammar.md` row 7 and `part_viii_host.md` §23.1 rules 6 and 8)
**Depends on**: None
**Reuses**: the form of the existing PARA REVISÃO marks of §8.1.2
**Requirement**: LPD-01, LPD-02, LPD-07
**Done when**:
- [x] the nine texts are in place and no other sentence moved
- [ ] the Spec artifact is republished after the merge (memory "Docs artifacts"); the task records the version
**Tests**: none (documents; the guard of `POSITIONS` against B.2.1 runs in `Run types`)
**Gate**: quick
**Commit**: `docs(spec): a default follows the params it reads`

---

### T20: The decision and the ledger

**Model**: Sonnet
**What**: MD-105 in `.specs/STATE.md` as `design.md` "Decision record" words it; the `behaves-otherwise` rows of the compat ledger for a param that was structural and is settable, each naming its test of T10 or T16
**Where**: `.specs/STATE.md` (with `crates/piperine-language/tests/support/compat_ledger.tsv`)
**Depends on**: T19
**Reuses**: MD-69's entry as the form; ledger row 30 as the form of a relaxation
**Requirement**: LPD-01
**Done when**:
- [x] MD-105 names what it supersedes and extends
- [ ] each ledger row's test path exists on the merged branch
**Tests**: none (documents; the ledger's guard runs in the `Build` line)
**Gate**: quick
**Commit**: `docs(specs): record the decision of live param defaults`

---

### T21: Merge, build once, run each line once

**Model**: Opus
**What**: the eight lane branches merged into `feature/live-param-defaults`; the `Build` line; each `Run` line once; each failure sent to its task's model as a fix round, one commit per fix; the goldens that lose a body (design.md, "Risks") re-pinned exact with the unchanged instance tables as the reason
**Where**: `.specs/features/live-param-defaults/tasks.md` (the Handoff section records each round)
**Depends on**: None in its phase; it starts when every lane of phase 1 has pushed its last task (T3, T5, T10, T11, T12, T15, T18, T20)
**Reuses**: `/var/tmp/spec-closure/lane-rules.md` for the cargo line
**Requirement**: LPD-01 to LPD-19
**Done when**:
- [ ] the `Build` line is green with zero warnings
- [ ] every `Run` line is green; no assertion was loosened and no tolerance moved
- [ ] every re-pin of a golden carries its reason in the commit message
**Tests**: integration
**Gate**: full
**Commit**: `chore: merge the lanes of live-param-defaults`

---

### T22: Proofs, the Verifier and the gate

**Model**: Opus (the Verifier; an author never verifies their own work)
**What**: `check_proofs.py live-param-defaults`, the Verifier's judgement of each check in `verification.md`, every finding closed by a commit, then the full gate once
**Where**: `.specs/features/live-param-defaults/verification.md`
**Depends on**: T21
**Reuses**: `references/validate.md` of the skill
**Requirement**: LPD-01 to LPD-19
**Done when**:
- [ ] `proofs.md` is green at `HEAD`
- [ ] the Verifier tried, beyond the checks: a default over a composite param; a generic module; an alias-bound param; a default whose reads are all keys; a timed set out of time order
- [ ] `validate_verification.py live-param-defaults` exits 0
- [ ] the full gate of `CLAUDE.md` ran once: the Build line with the `--no-run` lines, `cargo test --workspace`, the buck stage
**Tests**: integration
**Gate**: build
**Commit**: `docs(specs): give the checks of live-param-defaults their verdicts`

---

## Checks

**C1** - `r: f64 = 2.0; g: f64 = 1.0 / r;` with neither choosing structure: the IR marks neither structural. (LPD-01, AC 1)
Proof: run elab | test params::a_param_read_by_a_live_default_is_not_structural ... ok

**C2** - Example 1: `Top.k`, `Top.fed.r`, `Top.fed.g`, `Top.both.r` are not structural. (LPD-01, AC 2)
Proof: run elab | test params::the_first_example_marks_no_param_structural ... ok

**C3** - Example 2: the checker and the keys both mark `k` structural because `n` is an array length. (LPD-02, AC 3)
Proof: run types | test structural_params::the_checker_and_the_key_params_agree_on_what_is_structural ... ok

**C4** - A default of a `str` param fixes the params it reads. (LPD-02, AC 4)
Proof: run elab | test params::a_default_of_an_elaboration_value_param_fixes_what_it_reads ... ok

**C5** - A default over a key and a live param folds the key and lists the param live. (LPD-02, AC 5)
Proof: run elab | test params::a_default_over_a_key_and_a_live_param_folds_the_key_only ... ok

**C6** - Example 1, `set Top.both.r = 4`: `g = 0.25` and `g2 = 0.5` in the same write. (LPD-03, AC 6)
Proof: run host | test live_defaults::a_set_recomputes_a_chain_of_defaults ... ok

**C7** - Example 1, `set Top.k = 8`: `fed.r = 8`, `fed.g = 0.125`, `fed.g2 = 0.25`. (LPD-03, AC 7)
Proof: run host | test live_defaults::a_set_of_a_parent_param_reaches_the_defaults_of_the_child ... ok

**C8** - A `set` of `r` then `op` prints what a session opened with that `r` prints. (LPD-04, AC 8)
Proof: run host | test live_defaults::a_set_gives_the_operating_point_of_a_cold_run ... ok

**C9** - Example 4, `set Top.s.r = 0.5`: `mode = Slow`, `gain = 2.0`. (LPD-03, AC 9)
Proof: run host | test live_defaults::a_default_of_an_enum_follows_and_feeds_the_next ... ok

**C10** - Two instances of one body with one default share one derive function. (LPD-05, AC 10)
Proof: run plan | test derive::tests::the_instances_of_a_body_share_one_function_per_expression ... ok

**C11** - The export is `piperine_derive_3(k, params, out) -> u32`. (LPD-05, AC 11)
Proof: run print | test derive::the_export_keeps_its_symbol_and_signature ... ok

**C12** - A design with no live default prints the source it printed. (LPD-06, AC 12)
Proof: run print | test derive::a_design_with_no_binding_prints_no_derive_function ... ok

**C13** - A `g` bound by a placement, an alias block or a template is not recomputed by a `set` of `r`. (LPD-07, AC 1)
Proof: run host | test live_defaults::a_param_the_author_bound_is_not_recomputed ... ok

**C14** - After `set both.g = 1`, `set both.r = 4` leaves `g = 1` and `g2 = 2`. (LPD-07, AC 2)
Proof: run host | test live_defaults::a_param_the_host_set_is_not_recomputed ... ok

**C15** - `r = 4` and `g = 1` given in one write leave `g = 1`, in either order. (LPD-07, AC 3)
Proof: run api | test params::tests::a_default_given_with_what_it_reads_stays_as_given ... ok

**C16** - `g` given as a request param stays the host's after a `set` of `r`. (LPD-07, AC 4)
Proof: run host | test live_defaults::a_request_param_is_host_given_for_the_session ... ok

**C17** - A `set` of a param that holds its default is taken and its origin becomes `host`. (LPD-08, AC 5)
Proof: run session | test metadata::a_set_of_a_default_held_param_is_taken_and_its_origin_is_host ... ok

**C18** - After a `set` of `r`, the metadata lists `g` at the recomputed value with origin `default`. (LPD-08, AC 6)
Proof: run session | test metadata::a_recomputed_default_lists_its_new_value_and_the_origin_default ... ok

**C19** - `set both.r = 0.05` is `E0802` naming `both.r`, `0.05` and the `where` of `g`, by the name every `where` refusal gives it (`where condition Top.both.g is false`); `r`, `g`, `g2` are unchanged. (LPD-09, AC 1)
Proof: run host | test live_defaults::a_where_the_recomputed_default_breaks_refuses_the_set ... ok

**C20** - The same `set` at 1 us is refused when it is scheduled. (LPD-09, AC 2)
Proof: run host | test live_defaults::a_timed_set_that_breaks_a_where_is_refused_when_scheduled ... ok

**C21** - Example 2: `set Top.b.k = 3` is `E0803` naming `Top.b.k`. (LPD-10, AC 3)
Proof: run host | test live_defaults::a_default_that_reaches_structure_is_e0803 ... ok

**C22** - Example 3: `set Top.u.r` is `E0803` naming the reader `Top`. (LPD-11, AC 4)
Proof: run host | test live_defaults::a_param_read_by_a_frozen_default_is_e0803_naming_the_reader ... ok

**C23** - `sens` with `wrt` `both.r` is `P0010` naming `g` and `g2`. (LPD-12, AC 5)
Proof: run host | test live_defaults::sens_takes_the_defaults_that_read_a_param_whole ... ok

**C24** - An uncompiled design asked to recompute a default is `E0802` naming the param. (LPD-13, AC 6)
Proof: run api | test params::tests::a_default_of_a_design_that_was_not_compiled_is_e0802 ... ok

**C25** - A live default that reads a later param is a finding of `Ir::check`. (LPD-14, AC 7)
Proof: run ir | test check::a_live_default_that_reads_a_param_not_before_it_is_named ... ok

**C26** - Example 3: the body of `Top` lists `u.g` and `u.r` frozen. (LPD-11, AC 4)
Proof: run elab | test params::a_frozen_default_freezes_the_params_it_reads ... ok

**C27** - A `dc` sweep of `both.r` equals, row by row, `op` runs with that request param. (LPD-15, AC 1)
Proof: run host | test live_defaults::a_sweep_point_is_a_cold_run_of_its_value ... ok

**C28** - That sweep elaborates and compiles once. (LPD-15, AC 2)
Proof: run host | test live_defaults::a_sweep_of_a_param_a_default_reads_compiles_once ... ok

**C29** - A batch point that gives only `both.r`, after one that gave `both.g`, holds `g = 1 / r`. (LPD-16, AC 3)
Proof: run host | test live_defaults::a_batch_point_starts_from_the_elaborated_values ... ok

**C30** - Timed sets `r` at 0.5 us, `g` at 1 us, `r` at 1.5 us: `g` follows at 0.5 us and keeps the host's value at 1.5 us. (LPD-17, AC 4)
Proof: run host | test live_defaults::a_timed_set_of_a_default_param_ends_its_following ... ok

**C31** - A session that ran and is set again applies the same rules. (LPD-17, AC 5)
Proof: run host | test live_defaults::a_warm_session_recomputes_like_a_new_one ... ok

**C32** - A sweep at a transient's last instant leaves `g` and `g2` as before it. (LPD-18, AC 6)
Proof: run host | test live_defaults::an_analysis_at_the_last_instant_restores_the_defaults ... ok

**C33** - Example 5 with `--param k=8` runs with `g = 0.125`. (LPD-19, AC 7)
Proof: run host | test live_defaults::a_default_of_a_module_with_a_result_follows_the_placer ... ok

**C34** - The top's own live default is recomputed by a request param. (LPD-04, edge)
Proof: run host | test live_defaults::a_request_param_recomputes_a_default_of_the_top ... ok

**C35** - A composite param that holds a default over a live param is recomputed whole. (LPD-03, edge)
Proof: run host | test live_defaults::a_composite_default_is_recomputed_whole ... ok

**C36** - A generic module's live default is lowered under each instance's arguments. (LPD-03, edge)
Proof: run elab | test params::a_generic_instance_lowers_its_own_live_default ... ok

**C37** - `piperine info` of example 1 prints `structural false` for the five params. (LPD-01, AC 2)
Proof: run cli | test info::info_of_a_live_default_prints_no_structural_param ... ok

**C38** - The divider of `templates/defaults.msl` sits at 3/4 of the drive, as on trunk, with its source untouched. (LPD-03, AC 6)
Proof: run parity | test templates::a_param_default_reads_the_params_before_it ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build** (T21, branch `live-defaults-join`, 2026-12-24 and 25):

- The feature is joined with `initial-values-live` and `sc-param-chain`: an initial value that can start at a param is live, and one that is folded makes its param a key.
- A default that reads an item of a template (`(M { g: gain }).g`) is folded at elaboration, so what it reads stays structural (§8.1.2, PARA REVISÃO).
- `a_template_gives_its_module_the_defaults_over_its_block` is re-pinned: a read of a param through a value of the module fixes no structure since `8812dc20b`, so the default stays live. The values are the same.
- `a_timed_set_of_a_default_param_ends_its_following` gives its second `set` at 1.2 us and not at 1 us: a param on a net shows its new value at the row of the instant of its `set`. The expected values are the same.
- `sens` by a param that defaults follow gives the whole derivative, where Q3 refused it: the trunk's `sens` takes the derivatives of `gradients` (`46ee4c164`). By a param an initial value reads it is `E0809`.

**Dispatched:** none (T22 is of another agent)

**Walked:** none

---

## Phase Execution Map

Phase 1 is the eight lanes of the table above, written at the same time; phase 2 is T21 then T22. The lanes of phase 1 share no file. T16 to T18 are written against the spec's examples and the contract, not against the code of the other lanes, so they are an independent statement of the behaviour.

## Task Granularity Check

| Task | Scope | Status |
| ---- | ----- | ------ |
| T1 | one type, its two lists, their builder and reader | ✅ cohesive |
| T2, T3, T4, T5, T11, T12, T13, T14, T15 | one method or one type in one file | ✅ Granular |
| T6, T7, T8, T9 | one method each | ✅ Granular |
| T10, T16, T17, T18 | one test module each | ✅ Granular |
| T19, T20 | one document change each | ✅ Granular |
| T21, T22 | one merge; one verification | ✅ Granular |

## Diagram-Definition Cross-Check

| Task | Depends on (task body) | Diagram shows | Status |
| ---- | ---------------------- | ------------- | ------ |
| T1, T4, T6, T11, T12, T13, T16, T19 | None | lane heads | ✅ |
| T2, T3 | T1 | T1 -> T2, T1 -> T3 | ✅ |
| T5 | T4 | T4 -> T5 | ✅ |
| T7 | T6 | T6 -> T7 | ✅ |
| T8 | T7 | T7 -> T8 | ✅ |
| T9 | T6 | T6 -> T9 | ✅ |
| T10 | T8, T9 | T8 -> T10, T9 -> T10 | ✅ |
| T14 | T13 | T13 -> T14 | ✅ |
| T15 | T14 | T14 -> T15 | ✅ |
| T17 | T16 | T16 -> T17 | ✅ |
| T18 | T17 | T17 -> T18 | ✅ |
| T20 | T19 | T19 -> T20 | ✅ |
| T21 | none in its phase | starts after phase 1 | ✅ |
| T22 | T21 | T21 -> T22 | ✅ |

## Test Co-location Validation

| Task | Layer | Matrix requires | Task says | Status |
| ---- | ----- | --------------- | --------- | ------ |
| T1, T2, T3 | IR | integration | integration | ✅ |
| T4, T5 | checker | integration | integration | ✅ |
| T6, T7, T8, T9 | elaboration | integration | integration, in T10 | ✅ by merge forward: no lane runs cargo, and T10 is the first task of the lane where the IR of an example can be stated whole |
| T10 | elaboration | integration | integration | ✅ |
| T11 | plan | unit | unit | ✅ |
| T12 | transpile | integration | integration | ✅ |
| T13, T14, T15 | api table | unit | unit | ✅ |
| T16, T17, T18 | session, CLI | integration | integration | ✅ |
| T19, T20 | documents | guards | none | ✅ |
| T21, T22 | all | integration | integration | ✅ |
