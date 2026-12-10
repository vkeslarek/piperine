# Digital Performance: the review (T74)

A review of the whole feature diff (`digital-performance-base` to `f3769ce1d`, after the simplification T77) for bugs
the feature introduced and for the correctness of its algorithms. The reviewer wrote no task of the feature.

**Method.** The engine (`piperine-digital-solver`: queue, journal, store, dirty order, microstep loop, look-ahead,
checkpoints, the landing of the passes), the fused runtime and the unit printer (`piperine-transpile`), and the owner
protocol's diff were read whole by the reviewer. Two read-only surveys covered the ABI's caller with its users, and the
fusion plan with the netlist and the bind; every finding of a survey listed here was then checked by the reviewer, by
a test where one could be written. A finding is a **bug** when a test shows a wrong result today, **latent** when the
code is wrong and no path of the product reaches it today, **spec** when the code and a document disagree, **nit**
otherwise.

**Fixes.** R1 to R11 are fixed, each in a commit of its own with a test that failed before it ("Outcomes" below); R10
and R11 were found by the fixer while it worked on R5.

**Evidence.** Each bug has a test that fails at `f3769ce1d`: a design of `crates/piperine-parity/tests/fusion/`, run
fused and unfused by the oracle (`every_design_runs_the_same_fused_and_unfused` takes every `.msl` of the directory)
and by a test of its own in `differential.rs`, or a test of the crate the defect is in.

## Findings

| # | Severity | Location | What is wrong | Scenario, and the evidence |
| --- | --- | --- | --- | --- |
| R1 | bug | `crates/piperine-transpile/src/print/fused/layout.rs` (`MemberPlaces::statement`), `runtime/fused.rs` (`MemberCommits::keep`) | A member's commit to a field of a carrier (`u.b <- x`: a statement with a byte range, `StatementPlan::range`) lands at offset 0 of its slot. Unfused, the thunk adds the statement's declared offset (`thunk.rs`, `declared.offset + offset`); a unit declares its statements whole and nothing adds the member statement's offset | `field_commit.msl`: `u.a <- u.a + 1; u.b <- u.b + 3;` on a `Bit<Pair>` starting at (1, 2). Unfused `u` is (2, 5), (3, 8), ...; fused it is (5, 2) once and never changes again. The records and the observations differ from the first edge |
| R2 | bug | `runtime/fused.rs` (`MemberCommits::land`) | The previous slot of a register takes the bytes before **each** commit that moves it. The engine settles the commits due at one microstep into one write (`apply_due`, part III §12.1.1): `PREVIOUS` is the value before the microstep, and only when the settled value differs from it. Two commits to one slot in one pass (two statements, or two fields with R1 fixed) leave the value between them in the previous slot, and a pass that puts the value back still overwrites it | `previous_of_two_commits.msl`: `q <- q + 4; if (n & 1) == 0 { q <- q; }` with a reader of `q.prev()`. Unfused `prev` is 1, 1, 1, 1, 5, 5, ...; fused it is 1, 5, 1, 9, 5, 13, ... The unit test `two_statements_on_one_slot_apply_in_the_engines_order` pins the wrong rule (`next[2] == 8`, "the bytes before the last move"; the engine's `PREVIOUS` there is 1). See "For the user" below |
| R3 | bug | `crates/piperine-plan/src/fusion/stability.rs` (`InputStability::commits_later`) | A writer whose statements all have a literal `after` greater than 0 is judged stable ("lands at an instant's first microstep"). A positive delay that rounds to no tick is the next microstep (part V §15 T3, G.60, ABI part III "a delay that rounds to no tick"; `TickResolution::due`), so at the session's tick such a net moves inside the instant and the domain is not closed. The tick is a session option the plan does not know | `delay_below_a_tick.msl`: `Shadow` commits `b <- a after 0.1f` (a tenth of the default 1 fs tick), a three-pass domain reads `b` in its third pass. Unfused the reader sees the new value (`side` = 1, 2, 3, ...); fused, the pass ran inside the call on the old one (0, 1, 2, ...) |
| R4 | bug | `crates/piperine-plan/src/fusion/grouping.rs` (`QuotientGraph::of`, `false_loops`) against `fusion/unit.rs` (`FusedUnitPlan::evaluate`) | The quotient graph gives a domain the reads of its members' **functions**; the unit's `evaluate` declares a read of every boundary input, those only a member **reaction** reads included. A net a reaction reads that an unfused definition drives from a definition output of the domain is a cycle for the engine's `Dag` and none for the plan, so the fused run is refused at bind where the per-instance run works. design.md §8.9 says no MSL source states a false loop; this one does | `loop_through_a_reaction_read.msl`: `Acc { y = q + 1; on clk.rise() { q <- d; } }`, `Inc { d = y + k; }` left out (`ParamCondition`). Unfused runs; fused: `Digital: bind rule cycle broken: fused:0.evaluate; Top.inc.drive:d` |
| R5 | bug | `crates/piperine-plan/src/netlist.rs` (`circuit`: the unit stands at its first member's place), `crates/piperine-digital-solver/src/run.rs` (`call_all`) | The reactions of a microstep are called in instance order and the first fault ends the run. A unit runs all its members where its first member stood, so an instance that stands between two members (left out, or of another domain) is called after members it precedes unfused. When both fault in one microstep the error names another instance (DP-P5 AC 7: every error byte-identical) | `two_faults_in_one_microstep.msl`: `a = Stage`, `b = Outside` (left out), `c = Inside`, `b` and `c` read past an array at the third edge. Unfused: `fault 0 in Top.b`; fused: `fault 0 in Top.c` |
| R6 | bug | `crates/piperine-digital-solver/src/store.rs` (`write_element`, `stamp_change`) | `write_element` stamps the array net's `changed_at` without journaling the net, so a rewind leaves the stamp of a microstep that was undone. At the base that only made `changed()` read true too often. With T36's list of changed nets a net is listed when its stamp **moves** to the microstep: after a look-ahead that landed and was rewound, the instant runs again, the same element is written in the microstep of the same number, the stale stamp already equals it, and the array net is not listed. `scan_nets` then misses an analog-read array net's change: no boundary value, no landing | `boundary::changed_nets::an_array_net_written_again_after_a_rewind_is_listed_again` (new): mark, write an element, rewind, write it again: `changed()` is true before the write and the list misses the net |
| R7 | latent | `crates/piperine-abi/src/caller.rs` (`BoundFrame::owner`, `BoundFrames::frame`) | A bound frame names its instance by the address of the handle's `Arc<Inner>` and keeps a copy of the call site (the raw instance pointer). Nothing keeps the instance alive: bind on `a`, drop `a`, create `b` (the allocator hands the same address back), and `function_call(&mut b, id)` passes the owner check and calls a destroyed instance with the old lengths. The `SAFETY` comment claims what an address comparison does not give. The engine builds the frames and the handles together and drops them together, so no path of the product reaches it; the API is public and safe | `thunks::call_object::a_frame_bound_on_a_dropped_instance_is_refused_on_the_next_one` (new) |
| R8 | nit (test) | `crates/piperine-digital-solver/tests/engine/advance.rs` (`cause_after_functions`) | Since S11 `Firing::fired` is `fired_into`'s own listing, so no test holds the listing of the firing reactions to a scan written apart from the engine (T77's point 2) | The helper lists the firings by a scan of its own over the plan's reactions and asserts the engine's list equals it |
| R9 | nit (doc) | `fusion/stability.rs` (`writer_is_stable`), design.md §8.8 (T48), simplification.md ("serve no head today") | `defined_by_cross` reads as a test of `cross` functions; `NetUsage` holds digital functions only, so the rule is "no digital function writes it". And an event head on a net a definition of its own domain writes **can** sit in a domain (one instance with `d = q / 2; on d.changed()`), so the `changed` bytes of `derived` and `FlatState::settle` are live; no corpus design ran it | `event_on_a_defined_net.msl` (new): identical fused and unfused, in the three modes. The comment is corrected with R3's change to the same file |

| R10 | bug | `crates/piperine-transpile/src/print/fused/unit.rs` (`evaluate_text`), `crates/piperine-digital-solver/src/run.rs` (`call_into`, `evaluate_fault`) | A fault or a panic in a definition of a fused member is reported in the unit's name. A member reaction names its member through the `fault` statement (`FusedGuard::run`); the unit's function `evaluate` had no such channel, and the engine names the instance it called (DP-P5 AC 7: every error byte-identical). Found by the fixer while checking R5 | `fault_in_a_definition.msl`: `Lookup { y = element([1, 2, 3], n); }` fused with its counter. Unfused: `fault 0 in Top.lookup`; fused: `fault 0 in fused:0` |
| R11 | bug | `crates/piperine-digital-solver/src/dag.rs` (`order_groups`), `run.rs` (`call_function`) | R5's rule for definitions. The functions of an evaluation run in the order of the `Dag` and the first fault ends the run; the unit's `evaluate` is one function of that order, so when a member's definition and a definition of an instance left out fault on the same change, the error can name the other one. Found by the fixer after R10 | `two_faults_in_one_evaluation.msl` (held outside the tree until the fix): `a = Outside(n, y1); b = Lookup(n, y2); c = Outside(n, y3)`, `Outside` left out (`ParamCondition`) with `y = element([1, 2, 3], n) + k`, `Lookup` fused with the counter. Unfused: `fault 0 in Top.a`; fused: `fault 0 in Top.b` |

## Outcomes

Every fix has a test that failed before it (R6, R1, R2 at `f3769ce1d`; the others at the commit before the fix, the fix
switched off; R11's at `90539f1fc`). No assertion, expected value or tolerance of an existing test was weakened; one
expected value was re-pinned exactly, R2's (`fa495e73a`).

| # | Outcome | Commit | Its test |
| --- | --- | --- | --- |
| R1 | Fixed: a reaction table whose statements have a range carries their offsets, and the pass begins each member reaction within them | `1a3e2ec10` | `a_commit_to_a_field_of_a_carrier_lands_at_the_field` (`field_commit.msl`); `a_commit_to_a_field_lands_at_the_field_of_its_slot` (`runtime/fused.rs`) |
| R2 | Fixed: the pass settles each previous slot once, from the value before the pass, when the register settled to other bytes; then `land` no longer writes the previous slot, so that step is the only one, and the wrong pin (`next[2] == 8`) is re-pinned to the engine's 1 (AFK decision 2026-12-10, "For the user") | `c5fddbb95`, `fa495e73a` | `the_previous_value_of_a_register_committed_twice_is_the_value_before_the_microstep` (`previous_of_two_commits.msl`); `the_previous_slot_of_a_pass_is_the_value_before_the_pass` |
| R3 | Fixed: the stability names the shortest literal delay it rests on; the bind gives the unit `pass_limit` 1 when that delay is no tick of the session | `9c6fa71bc` | `a_delay_that_rounds_to_no_tick_lands_inside_the_instant_fused_as_unfused` (`delay_below_a_tick.msl`) |
| R4 | Fixed in the unit, not in the grouping: `evaluate` declares only the inputs a member definition reads, so the engine finds no cycle and the register is fused. The grouping's rule stays (the reads of the members' functions), which now covers what `evaluate` declares | `75dc9060f` | `a_net_only_a_member_reaction_reads_closes_no_loop_through_an_unfused_definition` (`loop_through_a_reaction_read.msl`) |
| R5 | Fixed: the netlist hands the engine where each member stands unfused (`FusedMemberPlace`); when a member's code fails, the engine calls the reactions that stand before it and reports the fault of the one that stands first | `f49a11894` | `two_faults_of_one_microstep_report_the_first_instance_in_instance_order` (`two_faults_in_one_microstep.msl`); `a_unit_table_without_the_place_of_each_member_is_refused` |
| R6 | Fixed: `write_element` journals the array net before it stamps it | `5aab70ab7` | `an_array_net_written_again_after_a_rewind_is_listed_again` |
| R7 | Fixed: a bound frame holds a weak share of its instance, so the block is not reused while the frame lives and the address comparison names one instance; no cost per call | `ec8b9402d` | `a_frame_bound_on_a_dropped_instance_is_refused_on_the_next_one` |
| R8 | Done: the advance tests scan every reaction through the ABI's view of the shape and hold `Firing::fired` to it, in the landing helper and in a test of two fired nets over four instances | `8e8f57aa1` | `the_reactions_listed_from_the_fired_nets_are_those_a_scan_of_every_reaction_finds` |
| R9 | Done: the comment of `writer_is_stable` (with R3, `9c6fa71bc`), the design in the corpus, and the two documents corrected (design.md §8.8 T48, simplification.md) | `ed227e417`, and the commit of this file | `an_event_on_a_net_a_definition_of_its_own_domain_drives_sits_in_the_domain` (`event_on_a_defined_net.msl`) |
| R10 | Fixed: a unit with definitions has a private pin `evaluate_fault`; `evaluate` writes one more than the ordinal of the member whose definition failed into it (`FusedGuard::defining`), and the engine reads it from the failed call's write to name the member | `35e8d2c7e` | `a_fault_in_a_definition_of_a_member_names_the_member` (`fault_in_a_definition.msl`) |
| R11 | Fixed: the netlist hands the engine each definition of a unit, in the order `evaluate` runs them, with its member and the nets it reads and writes (`FusedDefinitionNets`, resolved at bind into `FusedUnit::definitions`); `evaluate_fault` now names the definition, not the member. When a unit's `evaluate` fails, the engine builds the order unfused with its own `Dag` (`UnfusedOrder`: the functions outside the units at their places, the definitions where each member's `FusedMemberPlace` puts it), calls each dirty function still ahead of the walk that runs before the faulting definition unfused and reads nothing the unit writes, and reports the failure that stands first. Nothing is built or read on a call that does not fail. `GAPS.md` V26 removed. The two narrower cases it left (`GAPS.md` V27) closed after: the failed evaluation is replayed from the state before the call, on a copy of the store, in the order unfused (`UnfusedReplay`), each definition run alone through the unit's private pin `replay`; R11's partial calls are a case of the replay and are gone | `1e8fa1853`; V27 `d9e8b30d5` | `two_faults_of_one_evaluation_report_the_function_the_per_instance_order_runs_first` (`two_faults_in_one_evaluation.msl`); V27: `a_function_left_out_that_faults_on_an_earlier_definition_of_a_unit_is_reported_first` (`fault_fed_by_an_earlier_definition.msl`), `two_definitions_of_a_unit_that_fault_are_reported_in_the_per_instance_order` (`two_definitions_ordered_by_an_outside_function.msl`) |

## Gates and the bench after the fixes

**Gates.** Per fix: `cargo build --workspace --all-targets` with no warning, the tests of the crates it touched,
`piperine --test integrated` (42 passed) and the guards (`suite`, `worklists`, `naming`, `documentation`, `structure`,
`proof_ledger`, and `boundaries` and `ownership` at the end), all passing once the census and the verdict rows were
re-pinned (`1a2740035`). `cargo test -p piperine-parity --test fusion` ran once on the last code (`35e8d2c7e`): 26
passed in 723 s.

**Speed** (release bench of `35e8d2c7e`, one group per process, `taskset -c 2`, `DIGITAL_BENCH_GATE=1`, the machine now
with 24 GB; ns per cycle against "After T77" of simplification.md; every process exit 0, no `FAIL`; log
`/var/tmp/piperine-tmp-digperf/t74-groups.log`):

| Case | After T77 | After T74 | Change |
| --- | --- | --- | --- |
| `counter64` | 2211 | 2205 | -0.3 % |
| `fsm` | 2648 | 2367 | -10.6 % |
| `dpwm` | 3533 | 3116 | -11.8 % |
| `sparse10000` | 2290 | 2215 | -3.3 % |
| `chain10` | 2808 | 2517 | -10.4 % |
| `chain100` | 3319 | 2737 | -17.5 % |
| `chain1000` | 8982 | 4885 | -45.6 % |
| `chain10000` | 77774 | 37585 | -51.7 % |
| `flops100` | 4186 | 4136 | -1.2 % |
| `flops1000` | 20750 | 20502 | -1.2 % |
| `flops10000` | 193896 | 200038 | +3.2 % |
| `pipeline10` | 3040 | 2776 | -8.7 % |
| `pipeline100` | 5403 | 4814 | -10.9 % |
| `pipeline1000` | 26526 | 25277 | -4.7 % |
| `pipeline10000` | 265669 | 246567 | -7.2 % |
| `pipeline100_require` | 40569 | 40528 | -0.1 % |

- **The gains are R4's.** `evaluate` no longer declares the inputs only the reactions and the event heads read (the
  clock, in every case with definitions), so the engine no longer runs the definitions again at each clock edge that
  moves no register: the chains halve, and every case with a definition gains. The fusion oracle holds the result.
- **`flops10000` is about 3 % slower, and it is this task's.** The same group run again on the same machine: this
  code 200038, 197147, 201082, 198084, 200684 (mean 199407); the T77 commit `f3769ce1d` built apart 191663, 194470
  (mean 193067); the commit this task started from, `c5fddbb95` (R6, R1 and R2 in), 195157, 193225. So the move, +3.3 %
  against T77 and +2.7 % against `c5fddbb95`, came with R3, R4, R5, R7 or R10, while `flops100` moved the other way
  (4217, 4169 at T77; 4240, 4237 at `c5fddbb95`; 4098 to 4136 here, -2.5 %) and `flops1000` did not move. The cause
  is not isolated: the `flops` unit has no definition, so R4 and R10 leave its generated code as it was, and R5 and
  R7 add no work per member (a `match` per call of a reaction, a weak share per bound frame). A move of opposite
  signs at 100 and at 10 000 members could be the layout of the rebuilt binary at the cache edge; that is a guess,
  not a measurement. For the Verifier.

**After R11 and R2** (`1e8fa1853`, `fa495e73a`, census `1a5a8ca0d`). Gates: `cargo build --workspace --all-targets`
with no warning; the tests of `piperine-digital-solver`, `piperine-solver`, `piperine-plan`, `piperine-transpile` and
`piperine-device-fixtures`; `piperine --test integrated` (42 passed); the guards `suite`, `worklists`, `naming`,
`documentation`, `structure`, `proof_ledger`, `boundaries`, `ownership`; `cargo test -p piperine-parity --test fusion`
once on the last code, 27 passed in 695 s. The release bench, rebuilt and run as above (log
`/var/tmp/piperine-tmp-digperf/r11-groups.log`), against "After T74": no case slower by more than 3 % (the largest
move up `chain10000` +1.9 %; `counter64` -2.9 %, `flops10000` 173735, -13.1 %, back under T77's 193896, which
supports the guess above that its +3 % was the layout of the binary); every process exit 0, no `FAIL`.

**After V27** (`d9e8b30d5`, census `f7aed7c08`). Gates: `cargo build --workspace --all-targets` with no warning and
the four `--no-run` lines of the buck README; the tests of `piperine-digital-solver`, `piperine-plan`,
`piperine-solver`, `piperine-transpile` and `piperine-device-fixtures`; `piperine --test integrated` (42 passed); the
guards `suite`, `worklists`, `naming`, `documentation`, `structure`, `proof_ledger`, `boundaries`, `ownership`;
`cargo test -p piperine-parity --test fusion`, 29 passed in 884 s. The two new designs failed before the fix (fused
`Top.b` against unfused `Top.f`; fused `Top.p` against unfused `Top.q`). The call path changed (`evaluate` reads
`replay` last, one check of four bytes per call), so the release bench was rebuilt. A first run against
`r11-groups.log` (`v27-groups.log`, `v27b-groups.log`) is void: the machine was not quiet (an `ffmpeg` at about 1100 %
CPU during the first; in the second, cases with no definition, the `flops`, moved up 17 %, which this change cannot
reach). So the bench was run as an A/B on the same quiet machine instead: the release bench of `20e35e81d` (the commit
before the fix, built apart) and of `d9e8b30d5`, alternated group by group, two rounds, `taskset -c 2`,
`DIGITAL_BENCH_GATE=1` (log `/var/tmp/piperine-tmp-digperf/v27-ab.log`). Best of two, no case moved by more than 3 %
(`chain10` +2.3 %, `chain1000` +2.1 %, `pipeline10000` -3.3 %, `dpwm` -0.5 %, `counter64` +1.2 %) but `chain10000`,
20 cycles whose run-to-run spread is about 10 %: six runs each, base 34318 to 40814 (mean 37523), V27 32235 to 40511
(mean 36868), no difference. No `FAIL`.

**Heap** (`DIGITAL_BENCH_LONG=1 DIGITAL_BENCH_GATE=1`, pinned, the profile as it is): `GATE DP-P3.3` 0.0000 for
`counter64` and for `dpwm`, `DP-P1.2` and `DP-P1.3` 0.0 MiB, all `PASS`; `DP-P4.1` `PASS` (2210 and 2214).

## The T77 author's three points

1. **`settle_phase` calls `scan_nets(false)`.** Confirmed: with `tracks_passing` false the scan touches the two reached
   sets (what the base's `SettlePhase` extended them with), the reused `changed_nets` buffer, and nothing else:
   `passing` is not written, the store is only read, and the returned `analog_now` is dropped as before.
2. **`Firing::fired` is `fired_into`'s listing.** True, and the one test user builds its list with it: R8.
3. **The writer index of `DomainGrouping::of`.** Confirmed: `all` is `NetIndex::of(usage, 0..usage.len())` over every
   instance; `NetUsage` is immutable and does not depend on the candidates, so no round can change it. The index of the
   candidates is rebuilt each round.

## Read and found sound

- **Queue.** C2 order (`(made, statement, call)`, then the order number), C3 over the target's own list, `cancel`,
  the slab and its free list. Undo: a push logs `Removed` then `Inserted` and the rewind undoes them newest first; a
  take logs its commits newest order first so they go back in push order; a re-inserted commit keeps its order number.
  No entry is lost or doubled. `SpareBytes` and `Journal::close_each`: `CommitBytes` is moved into `give_back`, so a
  buffer cannot be given back twice or read after; the set is capped at 64.
- **Dirty order.** Every dirty position has an entry in `ahead` or `behind`; a mark at or behind the cursor waits for
  the next walk; a duplicate at the cursor is dropped only while the position is in `behind`; `relax`'s `clear`
  leaves a stale entry that the next pop skips; `content` and `restore` keep exactly the dirty positions.
- **Store journal.** One entry per net and mark epoch, the epoch moved by every mark and rewind; the lists of fired
  and changed nets are truncated to the mark (but R6).
- **Microsteps.** A unit's group g is made at `(t, n + g - 1)` and due at `(t, n + g)`; a call of G groups covers
  `n + 1 ..= n + G - 1`; `Mark` and `EngineCheckpoint` both hold `FusedPasses`; a look-ahead that lands rewinds
  them. A group with a set mask bit is a commit to a net that is not `QUIET`, so the instant lives as long as it does
  unfused, and `E0501` comes from the engine's own count.
- **Termination.** `react_` runs at most `pass_limit` passes (the session's `maxmicro`); a pass that faults, panics
  or finishes is dropped and runs at its own microstep; the engine's bound then gives `E0501`. Nothing spins and
  nothing is capped silently.
- **Tracked mode.** `ChangeMemo` is keyed by bytes: a definition is skipped only when every range it reads holds the
  memo's bytes, so a shadow run, a rewound look-ahead or a restart between two calls cannot give a stale value. A
  place the tracked form does not compare is refused by name.
- **The pass.** Two-phase over one snapshot; `advance` and `settle` give `registers`, `derived` and the committed
  outputs the change and the `PREVIOUS` the store gives them; an input's `CHANGED` is cleared for a later pass.
- **`unsafe`.** Share roles (`Caller`, `Alone`, `Shape`) and `calling_alone`; the lock of a `Caller`; `CallBuffers`
  nulled per call and every buffer required before a run; a panic in the commit closure; `FrameWindow`. Sound, but R7.
- **The layout of T72.** `CallPlans` keeps the cells of every plan in two tables in instance order; a cell's place in
  the scratch is a multiple of 16 and `ScratchBytes::region` gives back the bytes `region_mut` gave (one buffer, one
  alignment offset). A read is the store's own slice only for the value or the previous value of a net of one carrier
  at least as long as the cell (`CellReader::in_place`), and `fill_reads` skips exactly those; every write is a place
  of the scratch filled with the net's bytes before the call, landed after it, so no call writes the store it reads.
- **The records of a microstep around an instance left out.** A unit hands its records over where its first member
  stands; `records_around_an_instance_left_out.msl` (new, `ed227e417`) puts an instance left out between two members
  that all `emit` at one edge: the records and the observations are identical fused and unfused.
- **The mixed path.** A step with no analog unknown takes no discrete mark and a retake of it is an error by name; a
  digital-only advance streams each finished instant; a sink of `Everything` interest on a fused circuit is refused.

## For the user (AFK decisions and what is left)

- **R2, a pinned value that was wrong: decided by the orchestrator (AFK decision 2026-12-10, for the user's review).**
  `two_statements_on_one_slot_apply_in_the_engines_order` (`runtime/fused.rs`) asserted `next[2] == 8` after
  `MemberCommits::apply`, the bytes before the last move; the engine's `PREVIOUS` for that pass is 1 (part III
  §12.1.1, `apply_due`), so the test pinned a rule that contradicts the spec. `MemberCommits::land` no longer writes the
  previous slot: one step sets it, `settle_previous`, from the value before the pass. The test calls that step and is
  re-pinned to 1, the value the engine gives; no other assertion was edited.
- **R4, the fix chosen.** Two fixes were open: judge the false loop with every read of the members (the member then
  leaves as `FalseLoop`), or have `evaluate` declare only what the definitions read. The first would have changed the
  expected domain of an existing plan test (`fusing_never_closes_a_loop_through_an_unfused_definition`: `Top.sink`
  reads `c3` in a reaction and would leave), and that test's design would have been refused at bind before this fix
  for the same reason. The second fuses both designs and edits no test, so it was taken.
- **R10, a new pin of the unit.** `evaluate_fault` is a private `QUIET` pin after `fault` and `trigger`, only in a
  domain with definitions; `evaluate` leaves it as it is unless a definition fails, so no run that does not fault
  sees it change. It adds one write cell of 4 bytes to each call of `evaluate`.
- **R11, fixed in this feature (AFK decision 2026-12-10, for the user's review).** The order unfused is built by the
  engine with its own `Dag`, from the plan's definitions and the members' places, and only when a unit's `evaluate`
  fails. The candidates it calls are the dirty functions still ahead of the walk that read nothing the unit writes: a
  function that reads what an earlier definition of the unit wrote is not called, since that value is lost with the
  failed call. Two narrower cases stay, as `GAPS.md` V27 (owner `fusion-widening`): (a) a function outside that
  faults on the value an earlier definition of the unit gives in the same evaluation, while a later definition faults
  (the unit's failed call lands nothing, so that value is not there to call the function on); (b) two definitions of
  one unit that both fault, when a function outside that one of them reads orders them otherwise unfused than the
  unit's static order (`FusedOrder` orders the members' definitions among themselves). An exact answer to either needs
  the unit to run its definitions one by one in the order unfused on a failure. **Closed after (V27, `d9e8b30d5`):**
  the failed evaluation is replayed in the order unfused on a copy of the store, each definition alone through a new
  private pin of the unit, `replay`, read last by `evaluate` and zero in every call of a run (ABI-legal as written: a
  private pin nothing writes in a run, a declared read, a call on a copy of the store, ABI §8.4; no amendment). A
  successful call pays one check of four bytes; the A/B bench shows no move beyond noise.
- **R3.** The plan cannot know the tick, so the domain stays `closed` in the plan and its report. The unit is given
  `pass_limit` 1 at bind when the shortest literal delay its closedness rests on rounds to no tick at the session's
  resolution: one pass per call, every later pass at its own microstep through the engine, which is what a domain
  that is not closed does.
- **R5.** The unit keeps its place; the engine is told where each member stands unfused and, when a unit's call
  faults, calls the reactions that stand before the faulting member unfused, so the first fault in the per-instance
  order is the one reported. A reaction has no memory (R3 of the engine) and the run ends at the fault, so the extra
  calls leave nothing behind.
