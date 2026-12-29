# Digital Performance verification

**Verdict**: FAIL
**Proofs**: `proofs.md` at a8d764f45 (59 pass, 17 fail; the tree clean)
**Verifier**: independent sub-agent (author != verifier), T69

The code holds. The full gate passed: the build with no warning, the workspace, parity with ngspice, every
buck target, the fusion oracle and every guard. The V27 replay holds on the two designs it was written for
and on two designs of mine. No code defect was found.

The verdict is FAIL because the proof gate cannot go green as tasks.md is written. Seventeen rows are red,
and none of them is a test that failed:

- Eleven expected lines can never be printed: a stale `FAIL`, figures in parentheses, or the numbers of one
  run (F1).
- The `Run benchnoverilator` line does not hide `verilator` on this machine (F2).
- The four 100 000 rows were not run. The front end reaches no first cycle at 100 000 instances, and that
  is `front-end-scaling`'s job (`GAPS.md` V19, `ROADMAP.md` item 6).

**Merge-blocking**: no code defect. Under the skill's gate rule, F1 (the proof lines), F2 (the
no-verilator `PATH`), F3 (the missing base tag) and F5 (`DP-P6.4` unproven on a loaded machine) keep
`validate_verification.py` red. All are bookkeeping and one quiet bench run; no code fix is owed.

**Deferred with owner**: C10 and the three 100 000 rows of C39 go to `front-end-scaling` (V19). C8 and C24
are not deviations: the bench prints `PASS` for both (see C8 and C24 below).

## The gate (T69, run once at a8d764f45)

| Target | Result | Time |
| --- | --- | --- |
| `cargo build --workspace --all-targets` and the four `--no-run` lines of `examples/buck/README.md` | pass, no warning | cached |
| `cargo test --workspace --no-fail-fast` (every guard among them: `suite`, `boundaries`, `documentation`, `naming`, `ownership`, `proof_ledger`, `structure`, `worklists`) | 163 result lines, 4928 passed, 0 failed, 3 ignored (the doc examples of `piperine-solver`, each registered) | 4431 s |
| the fusion target (`piperine-parity --test fusion`, inside the workspace run) | 29 passed, 0 failed | 1143 s |
| `cargo test -p piperine-parity -- --nocapture`, with ngspice | 16 targets, 688 passed, 0 failed | 3185 s |
| `buck_whole`, `buck_dpwm`, `buck_control`, `buck_boundary`, `buck_power`, `buck_supervisor`, `buck_closed_loop` | 24 passed, 0 failed | 266 s |
| `piperine-api --test buck_long` | 10 passed | 89 s |
| `piperine-cli --test buck --test book_buck` | 9 passed | 144 s |
| `piperine --test buck_scenarios --test book_buck` | 62 passed | 1271 s |
| `check_proofs.py digital-performance` | 59 pass, 17 fail | 26759 s |

Two lines of `examples/buck/README.md` name targets that do not exist: `piperine-language --test buck_example`
and `--test elab_buck`. Both are modules now (`tests/pom/buck_example.rs`, and the twin pin of
`tests/elab_digital`). Its §"each block" also names `buck_records`, `buck_time` and `buck_commits`, which
`crates/piperine-parity/tests/` does not hold. This is recorded, not run, and the four lines the Build uses are
correct.

The machine was not quiet. Another lane (`piperine-target-interp`) ran its suite throughout, with a load
average of 30 to 67. `check_proofs.py` ran the `Run bench*` lines unpinned beside it. Its `Run bench` exited
101 (a gate `FAIL` under `DIGITAL_BENCH_GATE=1`); `proofs.md` keeps only the tail, which does not say which
gate. That run is no evidence for a timing gate. The bench was run again pinned (see "The bench, again").

`Run benchheavy` was stopped by the coordinator after 3 h: **heavy 100 000 cases not run: opt-in, skipped in
the run of record; machine loaded by other lanes.** The front end does not reach a first cycle at 100 000
instances (`diagnosis.md`, "DP-P2 measured", over 72 min). That is `GAPS.md` V19, owner `front-end-scaling`
(`ROADMAP.md` v1 order item 6, the next feature in the queue).

### The bench, again

The verifier ran `Run bench` again (`DIGITAL_BENCH_GATE=1 taskset -c 2 cargo test --release -p piperine-api --test
digital_bench -- --nocapture`, 2212 s). The other lane was still running, at a load of about 25.

- These gates print `PASS`: `DP-P2.1`, `DP-P2.2`, `DP-P4.1`, every `DP-P5.11` at 1 000 and 10 000 (for
  example flops10000 0.65, pipeline10000 0.73, chain10000 0.01), both `DP-P5.14`, and `DP-P6.4 flops1000`.
- `DP-P6.4 fsm` and `DP-P6.4 pipeline100` print `FAIL`, so the process exits 101.
- For fsm the chosen mode is `Full`, the same unit as `fsm@full`. Yet it ran at 54 380 ns/cycle, against
  16 503 for `@full` in the same process. Its quiet figure is 2 362 against 2 361 (the author's A/B,
  `v27-ab.log`). A 23-fold swing of one code path is contention, not the mode rule.
- `DP-P6.4` is therefore not re-proven green at `HEAD` by the verifier (F5). The author's A/B, made pinned
  on a quiet machine at `d9e8b30d5`, prints `PASS` for all three. Every commit after it is documentation.


## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `digital_bench` `GATE DP-P1.1` (`Run benchlong`) | yes - the probe equals the cycle count under `ulimit -v 2 GiB` |
| C2 | `digital_bench_heap` `GATE DP-P1.2` | yes - 0.0 MiB |
| C3 | `digital_bench_heap` `GATE DP-P1.3` | yes - 0.0 MiB |
| C4 | `protocol_sink.rs` `a_digital_only_run_delivers_each_instant_before_the_next` | yes - each arrival lies between its own finish and the next instant's finish |
| C5 | `engine/advance.rs` `a_digital_only_instant_leaves_no_journal_entry` | yes, partly - both journals are asserted 0 after every instant; "no observation behind" is not asserted here (C22/C38 hold the observation side) |
| C6 | `protocol_transient.rs` `a_mixed_run_keeps_its_checkpoint_and_rewind` | yes - the exact mark, restore, mark sequence |
| C7 | `recorder.rs` `the_recorder_holds_one_change_per_column_and_pending_row` | yes - at most 5 for rows 0 to 4 on a grid, exactly 1 with none, over 999 changes |
| C8 | `digital_bench` `GATE DP-P2.1` | yes as a gate; its proof line is stale (F1) - the run of record and the rerun print `PASS` |
| C9 | `digital_bench` `GATE DP-P2.2` | yes as a gate; the proof line carries figures the bench never prints (F1) |
| C10 | `digital_bench` `GATE DP-P2.3` (`Run benchheavy`) | not proven by this feature - deferred to `front-end-scaling` (V19); the expected line is prose the bench never prints |
| C11 | `engine/reactions.rs` `only_the_reactions_that_read_horizon_are_called_again` | yes |
| C12 | `engine/queue.rs` `a_push_visits_only_the_pending_commits_of_its_target` | yes - visits exactly 2 with 10 and with 1000 others pending, 0 for a host commit |
| C13 | `plan/net_index.rs` `a_host_write_finds_its_net_and_layout_without_a_scan` | yes |
| C14 | `engine/checkpoint.rs` `an_observation_is_named_only_when_it_is_drained`, `the_order_by_rank_is_the_order_by_name` | yes |
| C15 | `engine/instant.rs` `the_commits_due_at_a_microstep_settle_with_one_lookup_each` | yes |
| C16 | `engine/reactions.rs` `only_the_reactions_that_read_horizon_are_called_again` | yes (the bench case moved to `device-plugins`, D7) |
| C17 | `digital_bench` `PRINT DP-P3.1` | yes as a print; the proof line pins one run's numbers (F1) |
| C18 | `digital_bench` `PRINT DP-P3.2` | yes as a print; the proof line pins one run's numbers (F1) |
| C19 | `digital_bench_heap` `GATE DP-P3.3` counter64, dpwm | yes - 0.0000 each |
| C20 | `engine/call_plan.rs` `the_call_plan_is_built_once_at_bind` | yes |
| C21 | `thunks/call_object.rs` `an_unshared_handle_takes_no_lock_and_a_shared_one_one_per_instant` | yes - 0 locks over 20 calls; exactly 1 per instant over 3 instants of 8 calls |
| C22 | `engine/watch.rs` `an_unwatched_net_builds_no_observation` | yes |
| C23 | `call_path.rs` `a_function_and_a_reaction_with_one_small_commit_allocate_nothing` | yes - 0 allocations, with the calls proven to have run and committed |
| C24 | `digital_bench` `GATE DP-P4.1` | yes as a gate; its proof line is stale (F1) - the run of record and the rerun print `PASS` |
| C25 | `engine/dirty_order.rs` `the_functions_of_a_microstep_come_from_the_dirty_order` | yes - 5 calls and 5 visits out of 200 steps |
| C26 | `engine/fired_nets.rs` `the_reactions_of_a_microstep_come_from_the_fired_nets` | yes |
| C27 | `boundary/changed_nets.rs` `the_changes_of_a_microstep_come_from_the_changed_nets` | yes |
| C28 | `engine/dirty_order.rs` `a_mark_and_a_due_test_cost_what_is_dirty` | yes - content 2 of 200, restore exact, 0 dirty steps in a mark |
| C29 | `fusion_order.rs` `the_static_order_of_a_domain_is_stored_in_its_plan` | yes |
| C30 | `runtime/fused.rs` `a_fused_pass_reads_the_snapshot_then_applies_every_commit` | yes |
| C31 | `fusion/differential.rs` `a_closed_domain_runs_its_passes_in_one_call_and_lands_each_at_its_microstep`; `fused_passes.rs` `group_g_of_a_call_at_n_lands_at_n_plus_g` | yes - the microstep is held by the engine test (the microsteps and observations equal the plain chain's); the differential test holds the instant |
| C32 | `fusion/differential.rs` `a_fused_domain_at_the_bound_fails_as_the_event_engine` | yes - identical to unfused, `E0501` at 1000 and at 8 |
| C33 | `fusion_candidates.rs` `every_exclusion_leaves_its_instance_out_with_its_reason`, `a_reaction_that_emits_is_fused` | yes |
| C34 | `fused_library.rs` `every_compiled_unit_has_the_shape_of_its_plan`; `fusion_netlist.rs` `a_unit_is_one_device_and_a_foreign_device_is_never_fused` | yes |
| C35 | `fusion/differential.rs` `every_design_runs_the_same_fused_and_unfused`; `buck_dpwm.rs` `the_dpwm_runs_the_same_fused_and_unfused` | yes - errors, steps, rejections, records and every observation compared; the refused list is exact |
| C36 | `fusion_netlist.rs` `with_fusion_off_every_device_is_a_member` | yes |
| C37 | `fusion/mixed.rs` `a_rejected_step_rewinds_the_fused_state` | yes |
| C38 | `engine/fused_slices.rs` `an_unwatched_slice_builds_no_observation` | yes |
| C39 | `digital_bench` `GATE DP-P5.11` | at 1 000 and 10 000 yes as gates, but the proof lines pin one run's ratios (F1); at 100 000 not proven by this feature - deferred to `front-end-scaling` (V19) |
| C40 | `digital_bench` `PRINT DP-P5.12` | yes as a print; the proof line pins one run's ratio (F1) |
| C41 | `fusion/differential.rs` `a_fused_record_keeps_its_stream_site_instant_and_order_once`; `fused_passes.rs` `a_record_of_group_g_is_observed_at_n_plus_g_minus_one` | yes - exact (instant, microstep) list |
| C42 | `fusion/report.rs` `the_buck_fuses_its_dpwm_and_its_monitor`; `digital_bench` `GATE DP-P5.14` | yes |
| C43 | `fusion_mode.rs` `the_mode_of_a_domain_follows_the_rule_and_is_reported` | yes |
| C44 | `session/fusion.rs` `a_forced_mode_is_the_mode_every_domain_runs` | yes |
| C45 | `fusion/modes.rs` `every_design_runs_the_same_in_the_three_modes` | yes |
| C46 | `digital_bench` `GATE DP-P6.4` fsm, pipeline100, flops1000 | yes as gates; fsm and pipeline100 printed `FAIL` in both of the verifier's runs on the loaded machine, flops1000 `PASS` (F5) |
| C47 | `cargo test --workspace`; `workspace_shape.rs` `state_records_the_digital_performance_decision` | yes - the workspace run is the proof; the guard only holds the STATE record |
| C48 | the `git diff` test, parity, `golden`, `twins` | yes, but the `git diff` proof is vacuous: the tag `digital-performance-base` does not exist (T1's box is open), so `git diff` errors to stderr and `test -z ""` passes (F3). Taken against the merge base `87f131f42`, it is empty, as claimed |
| C49 | `fused_kernels.rs` `the_generated_digital_code_has_no_hidden_known_flag` | yes - over the fused kernels of every bench case, the code this feature adds (DP-03 says "reintroduce") |
| C50 | `digital_bench` `a_report_prints_each_figure_its_gate_and_its_verdict` | yes |
| C51 | `digital_bench` `a_failed_gate_exits_non_zero_only_under_the_gate_variable` | yes |
| C52 | `digital_bench` `without_verilator_the_trend_lines_are_skipped_and_not_passed`; `Run benchnoverilator` | the unit test holds the rule; the `Run benchnoverilator` proof cannot (F2) |

## Open items judged

**V27, the replay (`d9e8b30d5`, `f7aed7c08`, `a8d764f45`): sound.**
`crates/piperine-digital-solver/src/replay.rs` replays a failed `evaluate` on a copy of the store, in the
order unfused. The `replay` pin is private, read last by `evaluate`, and zero in every call of a run.
`UnitCheck` refuses a `replay` too short to mark every definition. The plan's pin (`asked` u32, then
`4 * ceil(n/32)` bytes of marks) agrees with `FusedUnit::replay_marks` (bit `p % 8` of byte `4 + p / 8`). The
author made five claims; my verdict on each:

1. **A clean definition does not fault, relax-deferred definitions included: holds.**
   - Every definition of the failed unit is marked, and the replay pops positions in increasing order.
     So each definition that stands before `d` unfused has already run alone without a fault.
   - A definition of another unit runs only when a landed write marks it, or when its `evaluate` is still
     pending. Either way its reads did not move since a successful call, or the marker stands before it in a
     topological order. A function is pure (ABI §8.4).
   - `pending()` keeps only positions ahead of the cursor. So a step deferred behind it (a cone walk's
     `defer`, or a relax group's self-mark) is not replayed.
   - In a cone walk, `runs()` skips a definition whose `evaluate` is outside the cone. So a deferred
     definition whose reads moved never runs.
   - A relaxing cycle through a definition is `Unsupported`, and the fusion plan leaves every member of a
     loop out. The finer unfused dag has no edge the fused one lacks, so it cannot form a new cycle.
2. **The fallback to the unit's own failure: accepted.** It is taken when `UnfusedOrder::of` errs (in
   `Dag::build`, only an event loop, which definitions cannot form), on `Unsupported`, and when the replay
   meets no failure. Purity makes the last two unreachable while the plan's invariants hold. The fallback is
   still a named fault, never a silent success. It is the behaviour from before V27, and it breaks no
   fail-loud rule.
3. **Unit-internal writes do not land on the copy: holds.** `definition()` lands only the writes in
   `written.writes` that are bound to a write pin (the boundary outputs). A slot write marks its readers,
   which are the unit's later definitions. Each of those runs again with the definitions before it, over a
   cleared flat state, so it reads the slot the unfused run gives. `replay_` clears `work`, never the
   `ChangeMemo` (which keeps its own bytes), so a later `Tracked` call is not disturbed.
4. **The non-zero hot-path cost: accepted.** It is one more read cell per `evaluate` and one 4-byte compare
   (`DefinitionReplay::asked`). It applies only to units with definitions.
5. **The A/B bench replacing the r11 comparison: accepted.** The first runs were void (an `ffmpeg` at about
   1100 %). Alternating the base build and the fix's build, group by group, pinned on one quiet machine, is
   the right control, and `v27-ab.log` holds it: every case moved by at most 3.3 %, and `chain10000` sits
   inside its own run-to-run spread.

My own examples (throwaway designs in `tests/fusion`, run with `Scenario::identical` and then removed, never
committed):

- `probe_chain_through_a_slot`. A definition `c` reads the slot that `a` writes, and the function left out,
  `f`, reads `c`'s output. A later definition `b` faults on the same change. Fused and unfused are identical,
  and both report `fault 0 in Top.f`.
- `probe_reverse`. The faulting definition stands first, before the function left out. Both runs are
  identical and report `Top.b`.

**The `UnfusedOrder` fallback path: accepted, with a note.** `UnfusedOrder::of` returns `Dag::build`'s error
only for a cycle no plan has. `index[...]` cannot miss, because every definition's `(standing, function)`
pair is unique. No test reaches the fallback, which is expected, since the invariants make it unreachable. A
`debug_assert!` or a test that plants a cyclic table would make "unreachable" checked, not argued. This is
not owed by this feature.

**Commit `20e35e81d`** (`docs(specs): R11 and R2 closed in the review; T74 ticked`) fails `check_commit.py`
(the description starts uppercase). It is pushed, and the coordinator chose not to rewrite history. Noted,
not fixed.

**T69's Done-when.** No tolerance, contract or e2e fixture differs from the merge base `87f131f42`. The
allowances gained 30 rows in `proof_ledger.tsv` (`f3769ce1d`), all `front-end-scaling`'s planned proofs and
none of this feature's.

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F1: eleven bench proof lines in tasks.md can never match a run. C8 and C24 still expect `FAIL` (from T22 and T37), though every run since T67 prints `PASS`. C9 and C10 carry text in parentheses. C17, C18 and C40 pin one run's numbers. The three 1 000 and 10 000 rows of C39 pin one run's ratios | `proofs.md` rows C8, C9, C17, C18, C24, C39, C40; `v27-groups.log` and the rerun print `GATE DP-P2.1 ... PASS` and `GATE DP-P4.1 ... PASS` | replace each with the line the bench prints, without one run's figures: `... PASS` for the gates, and the stable prefix (`PRINT DP-P3.1 counter64 ns/call=`) for the prints; then a pinned run of `Run bench` on a quiet machine | |
| F2: `Run benchnoverilator` keeps `verilator` (`/usr/bin/verilator`) and runs Debian's `/usr/bin/cargo`, so the ratio lines `PASS` and C52's run proof finds no `SKIPPED (no verilator)` | `proofs.md` "Run benchnoverilator": `GATE DP-P5.11 chain1000 ... = 0.12 <= 1.5 PASS` | a `PATH` with the rustup `cargo` and no `verilator` (a directory that links `cargo` and `rustc` alone) | |
| F3: C48's `git diff` proof is vacuous; the tag `digital-performance-base` does not exist (T1's box is open), so `git diff` fails on stderr and `test -z ""` passes | `git tag -l` lists none; review.md and simplification.md cite the tag too | tag the base (the merge base with `main` is `87f131f42`) or name the commit in the proof | |
| F5: `DP-P6.4 fsm` and `pipeline100` are not re-proven green at `HEAD`. Both runs here were on a machine another lane kept at a load of 25 to 67 | the rerun: fsm chosen (`Full`) 54 380 ns/cycle against `@full` 16 503 in the same process (quiet: 2 362 against 2 361) | rerun `Run bench` alone, pinned, on a quiet machine (with F1's lines) | |
| F6: `validate_verification.py` rejects tasks.md's approval line, which reads `**Approved**: user, 2026-12-07 (...)`, not the form `**Approved**: <date> - user: "<their words>"` | the script's last error | rewrite the line in the script's form, keeping the user's words already quoted there ("topo suas decisões") | |
| F4 (cosmetic, not this feature's): `examples/buck/README.md` names `buck_example` and `elab_buck` as test targets of `piperine-language` and `buck_records`, `buck_time`, `buck_commits` as parity targets; none exists | `ls crates/piperine-language/tests`, `crates/piperine-parity/tests` | correct the README to the modules that hold them | |

## Merge decision (orchestrator, 2026-12-10)

The user asked to stop waiting and merge ("acelera o digital-performance e interpreter-removal"). The Verifier found no code defect, and the full gate is green: workspace 4928/0, parity 688/0, every buck target, fusion 29/0, every guard. The open items F1, F2, F3 and F6 were bookkeeping and were fixed in 22229d45f. The re-run of `check_proofs.py` at that head was stopped before it finished. The timed proofs (DP-P6.4 fsm and pipeline100 under a quiet machine) are re-proven by the feature `test-suite-speed`, which reworks the gate. Until then `validate_verification.py digital-performance` stays red on the stale proofs.md.

## Planning time of the fused units (`fix/fusion-plan-time`, 5735e1bf8): judged 2026-12-29

**PASS**, with one case the repair does not reach (F7).

| Asked | Judged | Evidence |
| --- | --- | --- |
| Refused domains that leave together give the plan one by one gives | holds | by reading: an instance changes another only through a net they share, and a set of joined instances with one a rule held back still leaves one domain at a time. By run: 600 random designs (seeds 0 to 599: flops, reactions with two edges, shared and derived clocks, resolved nets, hierarchy, analog readers), 525 elaborate and 75 are refused by the language as loops. Against main 13fa96c0c the plan, the report and the generated source are the same bytes in all 525. In 337 at least two members are left for a form, and 240 of those also have an instance a grouping rule held back |
| The same, for refusals the printer does not make | holds | 400 of those designs with 16 invented refusal rules each: 6400 cases, 0 differ, and in 1802 of them a held-back instance came back. The comparison can fail: with the rule for held-back instances taken out, 146 of 2400 differ (seeds 141, 142, 155) |
| `DesignNets` is never stale | holds | it is built in `FusionPlan::leaving` from the design, the body plans and the net usage, none of which the grouping changes, and each round builds its own |
| One count more, for the scans over the whole design | not added | the table is built once a round by construction, so its count is the round count; a count of scans would see only the scans that report themselves |
| `Transpiler::grouping_rounds` in public | removed | it served one test, and `FusedUnits::rounds` was already public; the test reads that |

One thing did change: the order of the members `FusedUnits::left` lists (32 of the 525 designs, the first seeds 0, 13, 18, 28, 29).
The list is in the cache's text key, so such a design may be built once more after the upgrade; its library is the same.

Not judged by run: `SharedWriter` and `FalseLoop`, which no MSL source can state. They were judged by reading.

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F7: one instance a grouping rule holds back, anywhere on the nets that join the refused domains (a common clock is enough), brings back a round per refused domain, and the time grows with the square of the design | buses of 24 bits on one clock, planning time without and with one module whose `out` is never written: 8 buses 0.04 s and 3.8 s, 16 buses 0.08 s and 14.5 s | not made here. Proposed: let all of them leave, and go back to one at a time only when a held-back instance returns. Tried outside the tree on 2400 cases: 0 differ | open |

Linear as measured, planning only: 256 buses of 24 bits 1.4 s; one domain of 1000 flops 16 ms and of 4000 flops 67 ms;
500 domains 0.20 s and 2000 domains 0.75 s. The times were taken in a debug build on a loaded machine: they show growth, not speed.
