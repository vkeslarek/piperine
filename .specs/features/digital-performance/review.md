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
- **The mixed path.** A step with no analog unknown takes no discrete mark and a retake of it is an error by name; a
  digital-only advance streams each finished instant; a sink of `Everything` interest on a fused circuit is refused.

## For the user (AFK decisions and what is left)

- **R2, a pinned value that is wrong.** `two_statements_on_one_slot_apply_in_the_engines_order`
  (`runtime/fused.rs`) asserts `next[2] == 8` after `MemberCommits::apply`. The engine's `PREVIOUS` for that pass is 1.
  No assertion was edited: the fix settles the previous slots in a step of its own after `apply` (`settle_previous`,
  from the snapshot), which the unit calls only when a slot has a previous slot, so the old test still holds what
  `apply` alone leaves. Whether to re-pin that test and drop `land`'s own write of the previous slot is the user's.
- **R3.** The plan cannot know the tick, so the domain stays `closed` in the plan and its report. The unit is given
  `pass_limit` 1 at bind when the shortest literal delay its closedness rests on rounds to no tick at the session's
  resolution: one pass per call, every later pass at its own microstep through the engine, which is what a domain
  that is not closed does.
- **R5.** The unit keeps its place; the engine is told where each member stands unfused and, when a unit's call
  faults, calls the reactions that stand before the faulting member unfused, so the first fault in the per-instance
  order is the one reported.
