# Digital Performance: the simplification list (T77)

Added 2026-12-10 by the user: a pass over the whole feature (`digital-performance-base` to `2c6b71648`) for what can
be simpler with no loss of function and no loss of speed, before the bug review (T74).

**Method.** The diff was read crate by crate: the engine (`piperine-digital-solver`) by the author of this list, and
three read-only surveys over the fusion plan with the solver and the host library, the generated unit with its
runtime and the ABI's caller, and the tests with the bench. Every survey finding listed here was checked against the
code (a `grep` of each item's uses over `crates/` and `tests/`) before it was ranked. Lines are estimates until an
item is applied; the "Result" column is filled as the items land.

**What stays out.** Nothing a run computes changes: no record, observation, error, microstep stamp or report text.
No assertion and no expected value is edited. The ABI contract, the tolerances and the bench's gate bounds are not
touched. A test that held only a removed internal structure leaves with it and is named here.

**Baseline of the guards.** At `2c6b71648` `proof_ledger::every_proof_names_a_test_that_exists` fails on 24 rows,
all of `front-end-scaling` (a feature whose tests are not written yet); every other guard passes. An item is held to
that same state.

## Findings, ranked by value

| # | Location | What is complex | The simpler form | Risk | Lines | Result |
| --- | --- | --- | --- | --- | --- | --- |
| S1 | `crates/piperine-digital-solver/tests/engine/{call_plan,dirty_order,reaction_call,fired_nets}.rs`, beside the older `functions.rs` and `reactions.rs` | Four new modules of one test target each declare the same "one microstep over a bound plan" (plan, store, dirty order, queue, observations; write, fire, run the functions, run the reactions), as the two older modules already did; `AT` is declared four times | One `MicrostepEnvironment` module of the `engine` target, used by the six | low: test code only, no assertion touched | 80 (tests) | **Applied** (`ce179bf38`, census `215a412df`): `tests/engine/microstep_environment.rs`; 110 test lines fewer. No assertion or expected value changed; the asserts that moved only name the helper they call |
| S2 | `crates/piperine-digital-solver/src/engine.rs` (`Mark`, `EngineCheckpoint`, `mark`, `checkpoint`, `rewind`, `restore`) | The two types repeat nine fields (the dirty steps, the observed count, `now`, `call`, `running`, `suspended`, `passing`, the settle commits, the units' passes), taken in two places and put back in two | One `EngineBookkeeping` both hold, with one `of` and one `restore` | low: same clones, same order | 30 | **Applied** (`b16765eee`): `EnginePosition` (the dictionary of the naming guard has no `bookkeeping`) |
| S3 | `crates/piperine-api/tests/digital_bench_heap.rs`, `digital_bench/{gate,measure,main,capped}.rs`, `crates/piperine-parity/src/{digital_session,digital_cases}.rs` | The heap target keeps a second verdict type and a second `GATE` formatter; `assert_probe` is copied; `DroppedRecords` is `sinks::Ignore` again; `session.run(Rc::new(RefCell::new(DroppedRecords)))` is written six times; the test of an environment flag six times | The verdict and the gate line in `piperine-parity` beside the case table; `BenchCase::assert_probe`; `BenchSession::run_ignoring`; `BenchSelection::flag` | low: the printed lines are the same text | 50 (tests) | **Applied in part** (`edbe6c1be`, census `7ef6b3b68`): `BenchSession::run` takes no sink (`DroppedRecords` is private to it) and `BenchCase::assert_probe` is the one probe assertion. **Left**: the heap target's verdict and `GATE` line (sharing them puts a public verdict type in a library for two `test = false` targets: more surface than the 15 lines it saves) and `BenchSelection::flag` |
| S4 | `crates/piperine-digital-solver/src/observe.rs` (`ObservationBuffer::push`, `StoredEvent::lent`, `StoredEvent::resolved`) | Three eight-line matches rebuild an `ObservedEvent` only to change where its bytes are | One `ObservedEvent::with_bytes(self, map)`; the three call it | low: monomorphized, the drain's path is the same code | 20 | **Applied** (`12b68487c`): `ObservedEvent::with_bytes` |
| S5 | `crates/piperine-transpile/src/print/fused/schedule.rs` (`tables`, `kernel_texts`) | The dispatch of a kind to its runs is written twice, a `KernelPrinter` is built per run in both, and every kernel's text is printed before duplicates are dropped | One `runs(kind)`; a kernel is printed once, when its name is first seen | low: the printed text is the same, order included | 20 | **Applied in part** (`7e71c6159`): `SchedulePrinter::runs`. **Left**: printing a kernel once (the texts are dropped by name after printing; keying them before needs the name without the text, which is the same two calls) |
| S6 | `crates/piperine-transpile/src/print/digital.rs`, `print/digital/reaction.rs`, `print/fused/kernel.rs` | The reaction kernel repeats the prelude of a body's reaction (lines, committed statements, their check, the binds, `freq`); the function kernel repeats the skeleton of `drive` and `event`; `FunctionBody` is a struct of one `Vec<String>` | One prelude method and one function-text method of `DigitalPrinter`; `Vec<String>` | low: printed text unchanged (the goldens and the cache key hold it) | 25 | **Dropped**: about 8 lines once the two printers' different frames (`cx_` against `work_`/`row_`) are parameters; the shared method would take five arguments. Not simpler |
| S7 | `crates/piperine-plan/src/fusion/{unit,order,stability,state,nets,exclusion}.rs` | `plans.get(instance.body().id().index()).and_then(Option::as_ref)` is written eight times; "the reads of the digital functions, then of the reactions" three times; `FusionExclusion::is_digital` is a fact of `PlanMode` | `FusionInputs::plan_of`; one `digital_reads` iterator; `PlanMode::is_digital` | none | 16 | **Applied** (`0d1a2573a`): `FusionInputs::plan_of`, `BodyPlan::digital_reads`, `PlanMode::is_digital` |
| S8 | `crates/piperine-plan/src/fusion/{state,unit,grouping,nets}.rs`, `placement.rs`, `crates/piperine-transpile/src/print/fused/unit.rs` | `derived_previous` is always empty since T46 (the reader leaves at grouping) and is still laid out, chained and refused; `InstanceNets::writes` and `NetUsage::is_empty` have no caller; the index of every writer is rebuilt twice per grouping round and the seeds of the design once per domain and once per unit; the rules of step 2 are a staircase of five `if`s | Drop the field and the dead methods; build the index and the seeds once; a table of rules | low: one plan test names `derived_previous` (it asserts it is empty) and leaves with the field | 30 | **Applied in part** (`0d1a2573a`): the index of every writer once per grouping, the five rules as one table, `InstanceNets::writes` removed. **Dropped**: `derived_previous` (the unit printer's refusal of a plan that has one is the fail-loud check of the grouping rule that keeps it empty; without the field a miss of that rule is a silent wrong value), `NetUsage::is_empty` (the pair of `len`), `FusedState::seeds` once (its two callers are two phases, the plan and later the unit; sharing it needs a field on `FusionInputs`) |
| S9 | `crates/piperine-digital-solver/src/engine/instant.rs` (`settle_phase`, `begin_microstep`, `SettlePhase`) | The settle phase repeats the scan of the moved nets and the reading of the ambient values; `SettlePhase` is a struct of one flag | `scan_nets(false)`, one `microstep_ambient`, a `bool` | low | 20 | **Applied** (`42c6a55c5`): `scan_nets(false)`, `microstep_ambient`, a `bool`. `EngineDigital::microsteps` left the long-function worklist |
| S10 | `crates/piperine-abi/src/caller.rs` (`FunctionCall`, `ReactionCall`); `crates/piperine-abi/tests/thunks/call_object.rs` | `FunctionCall.function` and `ReactionCall.reaction` repeat `site.index`; `ReactionCall::read` re-implements `FunctionCall::read`; the test's three function-call helpers and three reaction-call helpers repeat their set-up | The site's index; one lending method; one frame fixture in the test | low: the refusal texts keep their words | 10 + 35 (tests) | **Dropped**: `caller.rs` is the call path of every device call and one of the three `unsafe` files; 10 production lines do not pay for a change there before the bug review |
| S11 | `runtime/fused.rs` (`PassGroups::groups`, `MemberCommits::new`), `print/fused/kernel.rs` (`KernelColumns::ORDINAL`), `print/fused/layout.rs` (`1 << 31`), `print/library.rs` (`camel`), `print/fused.rs` (re-exports), `protocol/sides.rs` (`SideObservations::len`, `is_empty`), `piperine-parity/src/fused_run.rs` (`Comparison::is_identical`), `run.rs` (`Firing::fired`), `plan.rs` (`has_fused_units` beside `holds_units`), `engine.rs` (`!!`) | Dead items, a constant spelled twice, a reference scan kept for one test helper, two names for one question | Delete; name the constant; the helper lists the firings as the engine does | none to low | 45 | **Applied in part** (`235bb640e`, `7e71c6159`): `Firing::fired` is `fired_into`'s listing, `DigitalPlan::has_fused_units` is gone (`holds_units`), `PassGroups::groups` is gone, `!!` fixed with S2. **Left**: `MemberCommits::new` (six callers), `KernelColumns::ORDINAL`, the `1 << 31` of `layout.rs`, the re-exports, `SideObservations::len`, `Comparison::is_identical`: a line or two each |
| S12 | `crates/piperine-transpile/src/print/fused/unit.rs`, `layout.rs` | `methods_text` recomputes what `module` holds (the two functions, `defines`, the device name three times); the loop of `REACT_READS` repeats `read_places`; the `BlockPlace` text is written twice; an output's statement of the unit is computed in two places | Read them from `ModuleParts`; one `read_places`; one text method; one statement method | none: printed text unchanged | 15 | **Dropped** for this pass: 15 lines in the unit printer, whose text every cached library is keyed by; any slip changes generated code |
| S13 | `crates/piperine-transpile/src/runtime/fused.rs` | A range of bytes is sliced by hand six times (`ChangeMemo::begin`, `end`, `PassGroups::last_group`, `flush`, `MemberCommits::apply`); "a bit of the mask is set" twice | `TrackedRange::span`, `GroupCommit::bytes`, one mask test | none: inlined | 8 | **Dropped**: the runtime's `advance` and `settle` are the pass loop of every closed domain; 8 lines do not pay for a risk to the speed |
| S14 | `crates/piperine-plan/src/placement.rs`, `fusion/unit.rs`, `fusion/mode.rs`, `crates/piperine-solver/src/circuit/{bind,fused,builder}.rs` | `pass_limit` is named in two crates and the four state pins are literals beside `FusedDevice`'s constants; `layout(net, slot)` takes `slot.net` twice; a param is looked up twice; the `u32` pin layout and the initial-value `match` are written twice; `ModeRule::of` repeats `DomainMode::share`; `fused_device(values)` is always given none; `limit_passes` reads every device's shape before it asks whether it is a unit | One constant each; the small methods | none | 20 | **Dropped**: `fused_device` keeps `values` as `device` does (a public builder, and a given `pass_limit` is how a host overrides the bound); the two `PASS_LIMIT` are in crates that may not depend on each other's side (`piperine-solver` does not read `piperine-plan`) |
| S15 | `crates/piperine-api/src/{fusion,session,recorder,table_file,record_file}.rs`, `crates/piperine-solver/src/circuit/result.rs`, `protocol/sink.rs` | The fusion report takes the plan and the report made of it; the header columns are built twice; `File::create(..).map_err(..)` three times; `by_name` is a loop of two cases; a sink's interest is asked twice per run | One argument; one `header`; one opener; one iterator; ask once | low | 12 | **Not applied**: 12 lines over five places of the host library; left open |
| S16 | `crates/piperine-parity/tests/fusion/{modes,differential,report,cases}.rs` | `modes.rs` re-implements `CorpusRun`; `derived_clock` is compiled three times in one test; a bench case is built by hand beside `FusionCases::bench_case`; small wrappers | One generic `CorpusRun`; reuse the scenario | low; costs a 15-minute oracle run to prove | 30 (tests) | **Not applied**: 30 test lines, each change needing the 15-minute oracle to prove; left open |
| S17 | `crates/piperine-api/tests/digital_bench/{main,report,measure,verilator,gate}.rs`, `crates/piperine-parity/src/digital_cases.rs` | `run_case` measures, records and prints twice; the `BenchMeasurement` literal is written three times and the report's set-up five; `BenchSeries` wraps one enum; a trend's two ratios are computed twice | One loop over the modes; one fixture; the enum; one `ratios` | low: the sources and the printed lines stay byte for byte | 35 (tests) | **Not applied**: left open |
| S18 | seven files of four crates (`digital_cases.rs`, `fusion_source.rs`, `fused_*.rs`, `session/fusion.rs`) | The MSL of the bench's clock, source and mixer is copied | One set of constants in `piperine-language-fixtures` | medium: a new dependency of `piperine-parity`, and the text keys the compile cache and the Verilator twins | 45 (tests) | **Dropped**: sharing the MSL fragments between the bench cases and the Verilator twins makes a test-only crate a dependency of a second suite; a new edge for 45 test lines |
| S19 | `crates/piperine-digital-solver/tests/engine/{fused_passes,fused_sites}.rs`, `tests/plan/fused.rs`, `fused_slices.rs`; `crates/piperine-transpile/tests/digital/fused_*.rs` | The pass-chain run and the two-slot unit are set up twice; the at-rest `Scenario` literal four times | Builders in `piperine-device-fixtures` and in `fused_units.rs` | low to medium | 35 (tests) | **Not applied**: left open |

## Looked at and left, with the reason

| Location | What it is | Why it stays |
| --- | --- | --- |
| The diagnostic counters (`DirtyOrder::visited`, `readers_visited`, `visited_by_last_push`, `settle_lookups`, `named_count`, `listed_nets`, `Mark::dirty_steps`, the two scratch capacities, `shape_readings`, `CommitBytes::is_inline`, `locks_taken`, `ChangeMemo::evaluated`) | Counters only tests read | Each is the proof of a complexity claim of the spec (tasks.md, "Diagnostic counters"): removing one removes its test, which is a loss of what is proven, not a simplification |
| `DeviceHandle::hold`, `HeldDevice`, `DeviceHandle::function_call`, `reaction_call`, `exclusive_parts` (`caller.rs`) | Call paths only the ABI's tests and the Book take; the engine calls through `BoundFrames` | They are the ABI's public caller (the contract's surface, out of scope), and their tests hold DP-P3's lock rule |
| `FrameBuffers::Cut` and the lenses' `new` (`lens.rs`) | The lens form built from slices, which only tests construct | The tests of two crates would need a safe constructor of a `FrameWindow`, which is `unsafe` and crate-private by the ABI's rule (`unsafe` only in `raw.rs`, `thunk.rs`, `caller.rs`): the change is larger than what it removes |
| `FusionExclusion::Foreign` | A variant nothing constructs | design.md §8.1 names it and §8.8 (T38) says its test asserts its text; removing it is a spec change |
| `FusedDomain::triggers`, `FusedDomain::definitions`, `FusedSlot::writer`, `FusedState::slot`, `FusionCandidates::standing`, `FusedSite::path` | Fields and accessors only the plan's tests read | Their tests assert the grouping and the layout through them; removing them edits assertions |
| `FlatState::load_function` and `load_reaction` | The same body over two lens types | The lenses share no trait, and one would be new ABI surface |
| `MovedNets` (the fired and the changed lists of the store) | Two lists of one type | Already one type; the two lists are read apart (`fired_nets`, `changed_nets_into`) |
| `PlanEntry` beside `CallPlan` (`call_plan.rs`) | Five fields repeated | `CallPlan` is the copy a call reads from one cache line; holding a reference to the entry adds an indirection per call on the hot path |
| `derived`'s `changed` bytes and `settle`'s change of `derived` (`runtime/fused.rs`) | T48 says they serve no head today | `MemberPlaces::changed` still lets a reaction kernel read them as a value: dropping them could change a run. The review (T74, R9) found they do serve a head: an instance's event on a net its own definition drives (`event_on_a_defined_net`) |
| `every_exclusion_design_runs_the_same_fused_and_unfused` (`tests/fusion/report.rs`) | It repeats ten comparisons of the corpus test | Under `FUSION_CASES` the corpus test may skip them; removing it weakens what a filtered run holds |

## Result of the pass

**Applied**: S1, S2, S4, S7, S9 whole; S3, S5, S8, S11 in part. **Dropped** (reason in the table): S6, S10, S12, S13,
S14, S18 and the parts named. **Not applied, left open**: S15, S16, S17, S19 (small, and each a gate of its own).

**Lines** (`8b97462d7` to the last `refactor` commit, added / removed):

| Crate | Production | Tests |
| --- | --- | --- |
| `piperine-digital-solver` | +82 / -136 | +262 / -372 |
| `piperine-plan` | +51 / -59 | none |
| `piperine-transpile` | +10 / -17 | none |
| `piperine-parity` | +14 / -5 | none |
| `piperine-solver` | +1 / -1 | none |
| `piperine-api` | none | +12 / -32 (the bench targets) |
| **total** | **+158 / -218** | **+274 / -404** |

**Tests removed**: none. **Assertions or expected values edited**: none. Guard re-pins: the census of
`piperine-digital-solver` (6724 to 6614 test lines) and `piperine-api` (8240 to 8220), the closed long-function row of
`EngineDigital::microsteps`, the test-only row `BenchCase::expected_probe` renamed to `BenchCase::assert_probe`.

**Gates.** Each group: `cargo build --workspace --all-targets` with no warning, the touched crates' tests, the guards
(`proof_ledger` on the same 24 `front-end-scaling` rows as the base), `piperine --test integrated` (42 passed).
`cargo test -p piperine-parity --test fusion` ran once, after the last applied change (the fused-path batch and the end
are the same point of this pass): 18 passed in 904 s, no expected value changed.

**Speed** (release bench, one group per process, `taskset -c 2`, `DIGITAL_BENCH_GATE=1`; ns per cycle against the run
of record of T67; every process exit 0, no `FAIL`):

| Case | Record | After T77 | Change |
| --- | --- | --- | --- |
| `counter64` | 2191 | 2211 | +0.9 % |
| `fsm` | 2658 | 2648 | -0.4 % |
| `dpwm` | 3501 | 3533 | +0.9 % |
| `sparse10000` | 2248 | 2290 | +1.9 % |
| `chain10` | 2800 | 2808 | +0.3 % |
| `chain100` | 3315 | 3319 | +0.1 % |
| `chain1000` | 8911 | 8982 | +0.8 % |
| `chain10000` | 77772 | 77774 | +0.0 % |
| `flops100` | 4191 | 4186 | -0.1 % |
| `flops1000` | 20607 | 20750 | +0.7 % |
| `flops10000` | 189346 | 193896 | +2.4 % |
| `pipeline10` | 3043 | 3040 | -0.1 % |
| `pipeline100` | 5344 | 5403 | +1.1 % |
| `pipeline1000` | 26080 | 26526 | +1.7 % |
| `pipeline10000` | 262455 | 265669 | +1.2 % |
| `pipeline100_require` | 40845 | 40569 | -0.7 % |

The largest move is +2.4 %; none is past 3 %. The figure of a case is that of its own group. In the
`DP-P4.1` group (`counter64,sparse10000`; 2193 and 2296 in the record) the first run gave 2274 and 2365 (+3.7 % and
+3.0 %) and a second run of the same binary 2216 and 2244 (+1.0 % and -2.3 %): the spread of a 0.4 s window, not a
change.

**Heap** (`DIGITAL_BENCH_LONG=1 DIGITAL_BENCH_GATE=1`, pinned): `GATE DP-P3.3` 0.0000 for `counter64` and for `dpwm`,
`DP-P1.2` and `DP-P1.3` 0.0 MiB, all `PASS`.

**The release build of the heap target, for the record.** With `debug = true` and fat LTO the build of
`digital_bench_heap` was killed by the memory limit of its scope (4500M and 4G of swap) at the head of this pass and
equally at its base `2c6b71648`, built in a worktree and a target directory of its own: no commit of T77 moved it. The
heap figures above are of a binary built from the same sources under the same limit with
`CARGO_PROFILE_RELEASE_DEBUG=0` (the target counts allocations and bytes and times nothing; debug info changes
neither). The timed bench was built with the profile as it is.

