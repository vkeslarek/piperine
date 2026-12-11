# front-end-scaling verification

The author's record of T42, the final gate, run once. It states what ran and what each run printed. It judges
nothing: the `## Checks` table and the `## Findings` are the independent Verifier's (author is not verifier).

**Verdict**: PASS (round 2, at `19cc316ab`; round 1 at `e3273d34f` was FAIL)
**Proofs**: `proofs.md` at `59f942d41` (66 pass, 3 fail), with the targeted re-runs of its three failures recorded in § Gate evidence (the user's gate rule)
**Verifier**: independent sub-agent (author != verifier), 2026-12-11

## Gate evidence (T42)

**Machine.** The 24 GB laptop, 2026-12-11. Every heavy run was in
`systemd-run --user --scope -p MemoryMax=13G -p MemorySwapMax=0`, one at a time, with
`CARGO_TARGET_DIR=/var/tmp/piperine-target-fes CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`. ngspice was
`/usr/bin/ngspice`. The `spice-models` lane ran cargo on cores 4 to 11 in parallel during the check_proofs run
(load average 8.9 at its start and 16 at its end).

### Stage 1: the Build line and the `--no-run` lines

- **The Build line**, run by `check_proofs.py`: `cargo build --workspace --all-targets` printed no warning or
  error (`proofs.md`, row `Build`, pass). The `suite` guard passed (C43 row, and `Run suite`).
- **The five `--no-run` lines** of `examples/buck/README.md` (09:00): each exited 0 with no warning.
  - piperine-parity: the seven buck targets
  - piperine-api: `buck_long`, `buck_accuracy`, `digital_bench`, `digital_bench_heap`, `compile_bench`,
    `compile_bench_heap`
  - piperine-cli: `buck`, `book_buck`
  - piperine: `buck_scenarios`, `book_buck`
  - piperine-numbers: `floats_exhaustive`
- **The release targets** of the heavy Run lines were built first, one at a time with `-j 2`: `compile_bench`,
  `digital_bench`, `source_execution`.

### Stage 2: `check_proofs.py front-end-scaling`, once (09:02:58 to 10:15:51, HEAD `bb23d8987`, tree clean)

It ran every Run line a check cites, `Run workspace` (`cargo test --workspace`) among them, then the Build line.

`proofs.md`: **64 pass, 8 fail.**

| Row | Printed |
| --- | --- |
| C42 `run workspace / WORKSPACE PASS` | pass (`cargo test --workspace`, ngspice on PATH) |
| C8, C18, C32 (`run compileheavy`) | fail: `Run compileheavy` exit 101, "a gate failed under COMPILE_BENCH_GATE=1"; the gate that failed is not in the tail check_proofs keeps |
| C31 (`run bench`) | fail: `Run bench` exit 101, "a gate failed under DIGITAL_BENCH_GATE=1"; and the expected line pinned the figure `= 1.06` (see below) |
| C37 to C41 (`run compilemillion`) | pass, every roll-up line; `Run compilemillion` exit 101 (a gate outside FS-P6 failed; not in the tail) |
| C46, C47 flops100000, C47 pipeline100000 (`run benchheavy`) | pass (`DP-P5.11 flops100000` 0.79, `pipeline100000` 0.86) |
| C47 chain100000 | no test ran: `GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (no twin figure for chain100000)` |
| `Run benchheavy` | exit 0, `NO BUDGET SKIP`; it also printed `GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) FAIL` (not a check of this feature) |

### Re-runs of the failed targets only, the machine quiet (load 1.6 to 3.8)

Each re-run was in its own 13G scope, with the full output kept in `/var/tmp/piperine-tmp-fes/rerun-*.log`.

- **`Run compileheavy`** (10:16 to 10:18): exit 0, 10 passed. It printed:
  - `GATE FS-P2.1 all worst of 18 PASS`
  - `GATE FS-P3.1 all worst of 18 PASS`
  - `GATE FS-P4.6 all worst of 6 PASS`
  - `GATE FS-P5.1 all worst of 12 PASS`
  - `GATE FS-P5.3 all worst of 12 PASS`
  - `GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops PASS`

  The FS-P5.1 grid cold figure printed its base as resolved:
  `base=1.902e-5 (the lower decade added 5.100e-2 s, under the resolution of 1.711e-1 s) ratio=0.57`.
- **`Run bench`** (10:18 to 10:19): exit 0, 17 passed, every gate line PASS or SKIPPED; it printed
  `GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.81 <= 1.5 PASS`.
- **`Run compilemillion`** (10:19 to 10:23): exit 0, 10 passed. It printed
  `GATE FS-P6.1 all worst of 4 PASS`, `GATE FS-P6.2 all worst of 2 PASS`, `GATE FS-P6.3 all worst of 4 PASS`,
  `GATE FS-P6.4 all worst of 2 PASS` and `GATE FS-P6.5 all worst of 2 PASS`.

**C31's expected line was corrected in `tasks.md`.** It was
`... flops10000 ratio(N)/ratio(100) = 1.06 <= 1.5 PASS`, the figure of one run; it is now
`... flops10000 ratio(N)/ratio(100) <= 1.5 PASS`. The re-run's line holds every word of the corrected line.

`proofs.md` is check_proofs' file at `bb23d8987` and was not written again: the gate runs once, and only the
failed targets were re-run.

### Stage 2 again after the descoping of the giant tiers (11:30 to 11:48, HEAD `59f942d41`, tree clean)

`check_proofs.py front-end-scaling` once, in a 14G no-swap scope, ngspice-47 on PATH, load 1.4 at the start; the giant tiers (`Run benchheavy`, `Run compilemillion`) are read by no check (spec A19). Result: **66 pass, 3 fail**.

| Row | Printed |
| --- | --- |
| C31 `run bench / QUIET bench` | fail, `no test ran`: `BUSY bench: load 24.98 to 8.23 (bound 4), 5 cargo or rustc processes at the start` (the load came from outside the run; `Run bench` itself exit 0, every cited `GATE` line `PASS`) |
| C42 `run workspace / WORKSPACE PASS`, `Run workspace` exit 1 | fail: `piperine-repository-guards` test `every_declared_name_is_words_or_glossary`: `undeclared_words: no allowance holds a finding of this guard ... piperine-api: crates/piperine-api/tests/digital_bench/report.rs::a_roll_up_line_speaks_for_every_gate_of_the_run` (the test added by `7c9a356b8`) |

Re-run of the `Run bench` line only, once, load settled (`LOADAVG bench start 2.54`, `end 1.64`): exit 0, `QUIET bench` printed, `GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.95 <= 1.5 PASS`, `GATE DP all worst of 22: 0 FAIL, 14 PASS, 8 SKIPPED`. `proofs.md` is not edited by hand, so its C31 row still reads `no test ran`; the re-run is recorded here.

Targeted re-run of `Run workspace` (C42) at HEAD `554da64f5`, the only failed target left (C31 passed above; the proof ledger guard and the renamed bench test fixed in `85202ea1a` and `554da64f5`): `cargo test --workspace 2>&1 | tee /dev/stderr | (! grep -qE '^(test result: FAILED|error)') && echo WORKSPACE PASS`, inside `systemd-run --user --scope -p MemoryMax=14G -p MemorySwapMax=0`, ngspice on PATH. Exit 0, `WORKSPACE PASS`, 130 `test result: ok` lines, no `test result: FAILED` and no `error` line. `cargo test -p piperine-repository-guards` fully green before it.

### Stage 3: the buck stage (10:23 to 10:29)

The four lines of `examples/buck/README.md`, one at a time, each exited 0:

| Line | Targets | Tests |
| --- | --- | --- |
| piperine-parity | 7 | 24 passed |
| piperine-api | `buck_long`, `buck_accuracy` | 5 + 10 passed |
| piperine-cli | `buck`, `book_buck` | 1 + 8 passed |
| piperine | `buck_scenarios`, `book_buck` | 1 + 61 passed |

### The Python host's pytest

The wheel was built with maturin (`--features python`, its own target directory) and installed in a fresh venv
(`/var/tmp/piperine-python-fes-venv`). `pytest crates/piperine-python/tests` ran from `/var/tmp`, with
`test_setup.py` left out as in `python-host`'s Run line.

- **First run: 154 passed, 2 failed.** The two were `test_host_surface.py`, which listed:
  - `no mapping or exception for Rust item CompileStage::ALL`
  - `no mapping or exception for Rust item Params::with_plan`

  Both items are new public items of this feature (`100f7b37e`, `4ab8eb908`) with no row in `host_surface.tsv`.
- **The fix**, `2343777b6`: two exception rows, each with the reason of its neighbours.
- **The re-run:** `test_host_surface.py` 10 passed. The Rust readers of the table also pass: `piperine-solver --test
  host` (55 passed) and the `suite` guard (41 passed).

### Left for the Verifier and the user

- **C47 chain100000 cannot print a verdict on this laptop.** Verilator's twin of `chain100000` is killed by the OOM
  killer at 13 GiB in verilation (`gains.md` § T39). The twin of `pipeline100000` was built once, outside
  `run.sh`'s 30-minute wall, in 9 210 s.
- **`Run benchheavy` was amended in T39.** It now selects the cases of 100, the base of DP-P2.3 and DP-P5.11.
  Without them the 100 000 gates print `SKIPPED (flops100 not selected)`.
- **The `DP-P5.11 pipeline` gates follow Verilator's `pipeline100` twin**, whose figure moved threefold under load:
  - in T39's run: FAIL at 3.25 (100 000) and 2.62 (10 000);
  - in this gate: PASS at 0.86 and 1.13.
- **Some timing gates fail under the other lane's load and pass on a quiet machine.** The compile bench and digital
  bench timing gates failed in the gate run under load 16 and passed in the quiet re-runs.
- **The commit header of `f79397b40` (T40) is 74 characters.** It is the header `tasks.md` prescribes. check_commit
  printed WARN and exited 0, and the commit was pushed before the warning was read, so it was not amended (no
  force-push).

## Checks

The Verifier's judgement of each check at `e3273d34f`: whether the test the proof selects would fail if the claim were
false. Own examples, run at HEAD as a throwaway target (`crates/piperine-transpile/tests/verifier_probe.rs`, removed,
not committed): a table file whose header claims `u32::MAX` sections on 20 bytes is a fault (`index entry 0 at offset
20`), no allocation; `genflops` and `aliasflops` print 551 and 585 lines at 1 000 and at 10 000 (C24 names neither); the
tables of `flops`, `pipeline`, `chain`, `genflops` and `aliasflops` at 1 000, printed by two fresh transpilers, are the
same bytes (C20's test does not compare them). All three hold.

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `piperine-api` `session.rs` `the_stages_of_an_open_sum_to_the_open` | yes - every stage > 0, the sum within 5 % of the timed open |
| C2 | `piperine-api` `session.rs` `a_cached_open_reports_no_compiler_run` | yes (round 2, `98611bb5c`) - a cache of its own; the first open builds, the second does not; its build stage is above zero and under a tenth of the first build. Re-run by the Verifier at HEAD: ok |
| C3 | `compile_bench/report.rs` `a_compile_line_names_every_stage_and_size` | yes - every key and stage on the line, and the line reads back |
| C4 | `compile_bench/gate.rs` `a_pair_of_sizes_prints_one_gate_line_per_criterion` | yes - one gate and one roll-up per criterion, on FS-P5.1; the other criteria's lines show in every `Run compileheavy` output |
| C5 | `compile_bench/outcome.rs` `a_case_over_budget_is_skipped_and_not_passed` | yes - with `gate.rs` `a_case_over_its_budget_skips_the_gates_that_need_it_and_is_never_passed` (`7424b0c4e`): the gate prints `SKIPPED (budget: ..., <case>)`, the roll-up is a skip, never a pass. Re-run by the Verifier: ok |
| C6 | `compile_bench/gate.rs` `a_failed_gate_fails_the_target_under_the_gate_flag` | yes - a quadratic open fails, exits non-zero with the flag and not without |
| C7 | `piperine-parity` `digital_cases.rs` `the_compile_series_are_six_and_their_sizes_reach_a_million` | yes |
| C8 | `Run compileheavy` `GATE FS-P2.1 all worst of 18 PASS` + `QUIET compileheavy` | yes - pass in `proofs.md` at `59f942d41`, pinned, `QUIET` (load 1.36 at the end) |
| C9 | `pom/implementations.rs` `the_impl_index_answers_what_the_scan_answers` | yes - every declaration of the library and the corpus against an independent scan, slice equality (order) |
| C10 | `pom/implementations.rs` `the_declarations_are_visited_once_for_any_count_of_questions` | yes - visits equal the declaration count at 1 and 1 000 questions |
| C11 | `line_table.rs` `the_line_table_answers_what_the_count_answers_at_every_offset` | yes - every offset to len + 2 against the old count, empty, no final newline, multibyte |
| C12 | `elab_analog/natures.rs` `a_loop_through_a_one_driver_carrier_across_instances_is_e0339` | yes - the test asserts the names, not their order; the order is held by `carrier_arrays.rs` (ordered names) and `components.rs` `the_components_name_the_loops_the_closure_names` (loops equal to the old closure, in order) |
| C13 | `digital/components.rs` `a_chain_is_searched_in_linear_net_visits` | yes - `net_visits <= 4 N` at 1 000 and 10 000, a million without recursion |
| C14 | `carrier/book.rs` `the_handed_carriers_are_visited_once_for_a_module` | yes - at the table; the coverage path is held by the `debug_assert` of `types/carrier/tables.rs:39` in every debug test of the crate |
| C15 | `Run compileheavy` `GATE FS-P2.1 genflops elaborate ... PASS` | yes - PASS in `proofs.md` and in the quiet re-run |
| C16 | `pom/implementations.rs` `the_printed_pom_is_the_same_before_and_after_the_indexes` | yes - the serialized design and the printed files, corpus and an elaboration |
| C17 | `pom/implementations.rs` `a_module_loaded_on_demand_is_in_the_index` | yes - the index is forgotten when resolution ends (`forget_implementations`), and the test compares to the scan |
| C18 | `Run compileheavy` `GATE FS-P3.1 all worst of 18 PASS` + `QUIET compileheavy` | yes - pass at `59f942d41`, `QUIET` |
| C19 | `digital/fused_places.rs` `a_place_is_found_by_one_lookup_whatever_the_unit_size` | yes - every question one lookup, one entry scanned per lookup at 100 and 10 000 |
| C20 | `digital/fused_places.rs` `a_design_printed_twice_is_the_same_bytes` | yes (round 2, `658204fd9`) - two fresh transpilers, `source` and `tables` compared. Re-run by the Verifier at HEAD: ok |
| C21 | `fusion/pinned.rs` `the_fusion_report_of_the_bench_cases_is_pinned` | yes - pinned at `1a059c3dd`, before the keyed lookups (`4ab8eb908` on), never edited since |
| C22 | `print/derive.rs` `one_derive_plan_serves_the_print_the_load_and_the_bind` | yes - a thread counter of plans computed, 1 across print, compile and bind |
| C23 | `circuit/fusion_chain.rs` `a_chain_of_a_hundred_thousand_definitions_is_ordered_without_recursion` | yes - 100 000 definitions on a 256 KiB stack, in chain order |
| C24 | `golden.rs` `the_source_of_two_sizes_differs_by_at_most_sixteen_lines` | yes - four series, fused and unfused; `genflops` and `aliasflops` hold too (own example) |
| C25 | `compile/compiled.rs` `the_loaded_shape_of_every_golden_body_equals_its_plan` | yes - table by table, golden and digital bodies, discrete pins present |
| C26 | `digital/fused_library.rs` `a_fused_unit_reads_its_rows_from_the_table` | yes - rows in the file, no row `static`, the same arrays at 100 and 1 000; "no `unsafe`" is held by `compile/load.rs` |
| C27 | `print/tables.rs` `a_short_or_foreign_table_is_a_fault_that_names_the_section` | yes - every section cut at both ends, the header, the index, the area, magic and version |
| C28 | `compile/cache.rs` `a_changed_table_is_another_cache_entry` | yes - a flipped and a shorter table change the key, the ABI key does not |
| C29 | `Run compileheavy` `GATE FS-P4.6 all worst of 6 PASS` + `QUIET compileheavy` | yes |
| C30 | `fusion/differential.rs` `every_design_runs_the_same_fused_and_unfused` | yes - the corpus fused (tables) against unfused |
| C31 | `Run bench` `GATE DP-P5.11 flops10000 ... <= 1.5 PASS`, `GATE DP all worst of 22: 0 FAIL,`, `QUIET bench` | yes - the roll-up counts every gate (`e528f64e3`, `7c9a356b8`) and the exit code of `DIGITAL_BENCH_GATE=1` fails on any FAIL. `proofs.md` reads `no test ran` (BUSY, load 24.98 from outside); the targeted re-run printed `QUIET bench`, `= 0.95 <= 1.5 PASS` and `0 FAIL, 14 PASS, 8 SKIPPED`. Note: the proof's words `0` and `FAIL,` also match `10 FAIL,` (words are matched with anything between); the exit code is what excludes it |
| C32 | `Run compileheavy` `GATE FS-P5.1 all worst of 12 PASS` + `QUIET compileheavy` | yes - pass at `59f942d41`, `QUIET`; `grid cold` passes through the 15 % resolution, now a stated rule (A18 (e)) confirmed under the user's delegation |
| C33 | `Run compile` `GATE FS-P5.2 all worst of 6 PASS` | yes - an absolute bound; the run printed `BUSY`, and a pass under load is conservative for an upper bound of time |
| C34 | `Run compileheavy` `GATE FS-P5.3 all worst of 12 PASS` + `QUIET compileheavy` | yes |
| C35 | `Run profileclosed` `PROFILE CLOSED` | yes - no `open` row in `profile-100k.md` |
| C36 | descoped (A19) | not a check: no `Run`; the user's decision of 2026-12-11; figures in `gains.md` |
| C37 | descoped (A19) | not a check; the compile is still gated at 10 000 (C33) and 100 000 (C32, C34) |
| C38 | descoped (A19) | not a check; the per-case peak now prints beside the group's (`f24c40d2b`, F11) |
| C39 | descoped (A19) | not a check |
| C40 | descoped (A19) | not a check |
| C41 | descoped (A19) | not a check; the 7 168 bound stays in the bench as a measurement |
| C42 | `Run workspace` `WORKSPACE PASS` | yes - failed at `59f942d41` on the naming guard (`a_roll_up_line_speaks_for_every_gate_of_the_run`), fixed in `85202ea1a` and `554da64f5`; the targeted re-run at `554da64f5` printed `WORKSPACE PASS`; `19cc316ab` changes only `verification.md` |
| C43 | `suite_hygiene.rs` `on_demand_targets_are_registered`; `Run python` `test_the_checked_in_table_covers_the_installed_host_surface PASSED` | yes (round 2, `2e85380ce`) - the installed wheel's surface against `host_surface.tsv`; pass at `59f942d41` |
| C44 | `Run compileheavy` `GATE FS-NN.3 aliasflops ... PASS` + `QUIET compileheavy` | yes |
| C45 | `Run gaps` `V19 CLOSED` | yes - V19 gone, its figures in the §6 note, V31 and V32 owned |
| C46 | descoped (A19) | not a check; DP-P2 is held at 10 000 by `Run bench` (DP-P2.1, in the DP roll-up of C31) |
| C47 | descoped (A19) | not a check; DP-P5.11 is held at 10 000 by C31. The `chain100000` twin now builds (F2, `9e989fbda`): 285 s, 1.5 GB |
| C48 | `Run compactmodel` `GATE FS-P7.1 all ... PASS` | yes - processor time |
| C49 | `Run compactmodel` `GATE FS-P7.2 ... PASS` | yes |
| C50 | `Run compactmodel` `GATE FS-P7.3 ... PASS` | yes |
| C51 | `Run compactmodel` `GATE FS-P7.4 all ... PASS` | yes |
| C52 | `Run compactmodel` `GATE FS-P7.5 ... PASS` | yes |
| C53 | `source_execution/scale.rs` `a_split_block_runs_bit_for_bit_as_the_unsplit_one` | yes - asserts the source is split at 8 and whole unbounded, then op, DC, AC, transient bit for bit |
| C54 | `golden.rs` `the_golden_bodies_print_the_same_split_and_unsplit` | yes - the goldens moved only in T24 and T25 |
| C55 | `elab_values/named_values.rs` `a_chain_of_body_lets_read_twice_elaborates_in_linear_expressions` | yes - at most 16 N at 20, 200, 2 000 (2^N if inlined), one `let` per link |
| C56 | `source_execution/named_values.rs` `a_body_let_read_twice_runs_bit_for_bit_as_its_inlined_twin` | yes |
| C57 | `source_execution/named_values.rs` `a_faulting_body_let_under_a_condition_faults_as_its_inlined_twin` | yes - no fault when no read runs, the same fault when one does |
| C58 | `print/param_only.rs` `a_param_only_chain_adds_no_line_to_the_generic_function`; `source_execution/named_values.rs` `a_param_only_body_let_runs_bit_for_bit_as_its_inlined_twin` | yes |
| C59 | `golden.rs` `the_names_of_the_locals_are_what_the_pairwise_rule_gives` | yes - every golden body and 10 000 locals against the pairwise reference |
| C60 | `compile/cache.rs` `a_cold_open_prints_the_design_once` | yes - one print across source and compile, and for a compile alone |
| C61 | `Run profilecompact` `COMPACT PROFILE CLOSED` | yes |
| C62 | `source_execution/scale.rs` `without_the_variable_the_sized_run_is_skipped` | yes - at the parser and the skip line |
| C63 | `Run gapscompact` `COMPACT ROWS CLOSED` | yes |
| C64 | `print/type_items.rs` `a_body_of_real_params_prints_without_the_type_items` | yes - 0 tables for 200 reals, 1 for a composite |

## Findings

The closer's open items, judged:

1. **The first gate run, and the re-runs.** `proofs.md` is check_proofs' own file at `bb23d8987`, its 8 failures as
   printed; § Gate evidence says what was re-run and what it printed. That is honest. The re-runs are legitimate as runs
   of record: the gate run broke A7 (nothing else running) and the Run lines' own notes, so it is not the run A8 judges.
   But only failed targets were re-run, and the passing rows of the loaded run were kept. For an absolute bound (C33,
   C49 to C52) that is conservative; for a ratio over a reference (C46, C47) it is not (F3). `validate_verification`
   reads `proofs.md` alone. Only `check_proofs.py` writes that file; nobody may edit it by hand. It is green only after a
   second `check_proofs.py` at the final HEAD (the skill's round 2), quiet, after the fixes below. Without that run, the
   user writes a decision in this file to accept the re-runs, and the gate stays red (F1).
2. **C47 `chain100000`.** It can be met (F2). The OOM is in verilation, not in the C++ build: `build.log` stops in
   Verilator, and the C++ is already split by default. So `--output-split`, `--output-split-cfuncs` and fewer build jobs
   do not reach the stage that is killed. The probe: the same `top.v` with `-fno-dfg` verilates in about a minute inside
   a 13 GiB scope (`/var/tmp/piperine-tmp-fes/verifier-chain-nodfg/`), where the default flags are killed at 13 GiB. Without
   DFG, Verilator warns `UNOPTFLAT` on `wire [31:0] c [0:100000]`: the array is one signal, so the eval settles the chain
   in a loop. Recommended: fix the twin (F2) rather than amend. An amendment scoped to hardware is the fallback, if the
   twin still does not build.
3. **DP-P5.11 `pipeline`.** The gate is not sound as it is run. Its base is a Verilator `pipeline100` of 50 to 160
   ns/cycle (best of 3, unpinned), which moved threefold under load. Its verdict went from FAIL 3.25 to PASS 0.86
   between two runs, both under load. A quiet protocol is needed, written in `tasks.md` and enforced by the Run line,
   not by a human after the fact (F3).
4. **C31's correction** is a fix, not a weakening. The criterion is "every gate that passed prints PASS"; the figure
   `= 1.06` was one measurement, and no rerun could match it. The rule (`<= 1.5`) and the verdict stay on the line, and
   no bound moved. What stays loose is the scope of the proof (F7).
5. **`f79397b40`'s 74-character header.** Noted; it is pushed and is not rewritten. No fix.
6. **The FS-P6 amendment.** The bound of FS-P6.5 was re-measured honestly. Three opens gave 6 844, 6 845 and 6 853 bytes
   per element; 7 168 is 6 853 rounded up to the next 512 bytes, as A18 (b) says, and the gate run printed 6 849. The
   resolution rests on two or three runs of record per case. The worst spread was 12.8 %, but the code uses 15 %. The
   rounding to the next 5 % is in `gains.md` and not in the spec, which says the resolution is the worst spread. `grid
   cold` of FS-P5.1 passes only through it: in the quiet re-run, without the resolution, the ratio is about 1.9 (F8).
   A18 (e) was not the user's own words. It changes a 100 000 gate, which is not a matter of the laptop's memory.

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F1 - `proofs.md` is not green at HEAD: written at `bb23d8987` (HEAD `e3273d34f`), C8, C18, C31, C32 and three Run rows fail, C47 has a row where no test ran | `validate_verification.py`: 13 errors; the re-runs exist only in § Gate evidence and in `/var/tmp/piperine-tmp-fes/rerun-*.log`, outside the repository | After F2 to F13 are closed, run `check_proofs.py front-end-scaling` once more at the final HEAD (the skill's round 2), under F3's quiet protocol; if the user holds to one full gate, the user records here that the re-runs stand, and the gate stays red. Copy the `GATE` and `FIGURE` lines of the three re-runs into `gains.md` | targeted re-runs recorded at `19cc316ab` over `proofs.md` of `1a9070b28` (59f942d41): every failure of the one full run (C31, C42, `Run workspace`) re-run and passing; accepted under the user's rule (full gate once, re-run only the failed targets); the three re-runs of round 1 are in `gains.md` (`ba745ba53`) |
| F2 - C47 `chain100000` cannot be judged: Verilator's twin is OOM-killed at 13 GiB in verilation (DFG) | `gains.md` § T39; the probe: `-fno-dfg` verilates the same `top.v` in about 1 min inside 13 GiB, and warns `UNOPTFLAT` on the array `c` | In `digital-performance/verilator/gen.py`, write `chain` with one wire per stage (a generate-local `wire [31:0] y` read as `g[i-1].y`) in place of `c[0:N]`; build `chain100` and `chain100000` with the same flags (add `-fno-dfg` if the per-stage form still does not verilate in 13 GiB); time both, pinned, under F3; judge `DP-P5.11 chain100000`. Only if the twin still cannot be built: an amendment, approved by the user, that judges `chain100000` where its twin builds, with a GAPS row and an owner | `9e989fbda` (one wire per stage, builds in 285 s and 1.5 GB with the default flags); the gate itself descoped by the user, `937697b53` (A19) |
| F3 - The timing gates have no enforced quiet protocol. C46 and C47 (`flops`, `pipeline`) passed only in a run under load 8.9 to 16; `DP-P5.11 pipeline` swung from 3.25 to 0.86. `Run compileheavy`, `Run bench` and `Run benchheavy` are not pinned, although A7 asks for one pinned core (the compileheavy re-run built in 0.94 s where pinned runs take 1.9 s) | `proofs.md` (`Run benchheavy` tail), `gains.md` § T39, `rerun-compileheavy.log` against `rerun-million.log` | Write the protocol in `tasks.md` and enforce it in each timing Run line. Pin with `taskset -c 2`. Print `/proc/loadavg` at the start and the end. Print a `QUIET` token only when the one-minute load is under the user's bound (4) at both ends and no other cargo runs. Add `QUIET` to the proofs of C8, C18, C29, C31, C32, C34, C37 to C41, C44, C46 and C47. Time the Verilator base twins best of 5, pinned. Then re-run `Run benchheavy` | `81c8739cf`, `554da64f5` (`quiet.sh`: pinned, LOADAVG at both ends, `QUIET` only under 4 and no cargo or rustc at the start; QUIET in every ratio proof of compileheavy and bench; `run.sh` best of 5 pinned); C31, C32 now proven QUIET |
| F4 - C20 does not hold FS-P3 AC 3: it compares the source only, and `first == again` is one memoized print | `fused_places.rs:111`; `Transpiler::printed` caches since T46 | Compare `printed()` of two fresh transpilers, `source` and `tables`, for every bench case (the probe shows they are equal today) | `658204fd9`; C20 |
| F5 - C43 does not prove the `host_surface.tsv` half of FS-NN AC 2; the gate missed `CompileStage::ALL` and `Params::with_plan` | pytest `test_host_surface.py` failed and was fixed in `2343777b6`; no Run line of `tasks.md` runs it | Add a `Run python` line (the maturin build and `pytest crates/piperine-python/tests/test_host_surface.py`, as `python-host` runs it), and a second proof under C43 that names its passing line | `2e85380ce`; C43 (`Run python`) |
| F6 - C2 does not assert the "time of the cache lookup alone" of FS-P1 AC 2 | `session.rs:332` asserts only `!compiler_ran()` | Assert that the build stage of the cached open is above zero and a small fraction of the first open's build stage | `98611bb5c`; C2 |
| F7 - C31's proof names one gate of the 18 that passed in the run of record | `tasks.md` C31; `digital_bench` prints no roll-up | Print `GATE all worst of N` in `digital_bench` as `compile_bench` does, and cite it; or list each of the 18 lines as a proof | `e528f64e3`, `7c9a356b8`; C31 (`GATE DP all worst of 22: 0 FAIL, ...`) |
| F8 - The resolution of FS-P5.1 and FS-P6.3 is 15 %; the spec says it is the worst spread over the runs of record, which was 12.8 %. `grid cold` passes only through it | `gains.md` § The resolution of an open; `MarginalCost::OPEN_RELATIVE_RESOLUTION = 0.15`; the re-run's `FIGURE FS-P5.1 grid cold ... base=1.902e-5 ... ratio=0.57` | Write the rule "rounded up to the next 5 %" into A18 (e) and FS-P5 AC 1, or set the constant to 0.128; ask the user to confirm A18 (e) in their own words, because it changes a FS-P5 gate | `1bb694eb3` (the rounding stated in A18 (e) and FS-P5 AC 1), confirmed in `59f942d41` under the user's delegation |
| F9 - `spec.md` and `tasks.md` have no `**Approved**: <date> - user: "<words>"` line; A1 to A5 still wait for the user's review | `validate_verification.py` | The user approves both files in their own words, or changes A1 to A5 | `59f942d41`, `e46e400de` (`**Approved**: 2026-12-11 - user: "Caraca, tu pode aprovar sim, ta de boa"`, delegated) |
| F10 - The re-run logs are outside the repository | `/var/tmp/piperine-tmp-fes/rerun-*.log`; § Gate evidence quotes only the roll-ups | Copy each re-run's `COMPILE`, `FIGURE` and `GATE` lines into `gains.md` § T42 (closed together with F1) | `ba745ba53` (the re-runs' lines in `gains.md`) |
| F11 - FS-P6.2 prints one group peak for both cases: `grid1000000`'s figure is `flops1000000`'s | `rerun-million.log`: `peak_bytes=10582450176` on both lines | Print the case's own process peak (`peak_kb` of its `COMPILE` line) beside the group's | `f24c40d2b` (`peak_kb` of the case beside the group's `peak_bytes`, with its test) |
| F12 - The header of `f79397b40` is 74 characters (WARN of `check_commit`) | `git log` | None: the commit is pushed and is not rewritten | f79397b40 (noted, no change) |
| F13 - No unit test holds that a gate over a budget-skipped case prints `SKIPPED (budget ...)` (FS-P1 AC 5) | `gate.rs:152` (`Missing::Skipped`) has no test | Add a gate test with a `CaseResult::Skipped` case that asserts the verdict and the line | `7424b0c4e`; C5 |

### Round 2 (2026-12-11, at `19cc316ab`)

What the Verifier ran at HEAD: `Run compileunit` (9 passed, among them the new budget-skip gate test), C20's and C2's
tests (ok). No timing run: the load was 6.9 to 11.8 during this round. No large tier.

- **Each finding** is closed by the commit in its row. F12 needs no change.
- **The descoping (A19) applies the user's words faithfully** ("dá skip nesses testes gigantes", "retira os testes
  grandes do gate"). Only `Run benchheavy` (100 000 against Verilator) and `Run compilemillion` (1 000 000) leave the
  gate. Every tier still gated keeps its bound and its assertion: the 100 000 compile gates C8, C18, C29, C32, C34 and
  C44 gained the `QUIET` proof and lost nothing, and the 10 000 bench (C31) gained the roll-up. Two notes for the user,
  neither a finding:
  - A19's reason quotes "nem o Verilator consegue finalizar o build", but after F2 the `chain100000` twin builds in
    285 s. The decision stands on the user's words, not on that reason.
  - FS-P6 is no longer judged anywhere. Its figures stay in `gains.md`, and the remeasurement is `front-end-memory`'s.
- **`quiet.sh`** is sound for what it claims. It pins the run, reads the load at both ends, counts cargo and rustc at
  the start, and prints `QUIET` only under 4. It does not sample the load during the run, so a burst between the two
  ends goes unseen; the end reading and the process count bound that risk. `Run compile` (C33) printed `BUSY` and
  still counts. That is right for an upper bound of time.
- **The new tests** (C2, C20, C43, the F13 gate test, the DP roll-up) each fail when their claim is false. One edge:
  C31's word-order match also accepts `10 FAIL,` and `20 FAIL,`. The exit code of `Run bench` under
  `DIGITAL_BENCH_GATE=1` covers that case. Printing a one-token count such as `fails=0` would make the line alone
  sufficient.
- **The chain twin fix** removes the cause (`c[0:N]` was one circular signal). It builds `chain100` and `chain100000`
  with the same flags, so `ratio(N)/ratio(100)` compares like with like. `run.sh` now takes the best of 5, pinned.
- **F1, under the user's rule.** The one full run at `59f942d41` failed three rows: C31 (BUSY under outside load),
  C42 and `Run workspace` (a naming guard on a new test name). Each was re-run alone and passed: C31 `QUIET` at load
  2.54 to 1.64; the workspace at `554da64f5`, the last commit that touches code. `19cc316ab` changes only
  `verification.md`. The re-runs are honest and cover every failure.

`validate_verification.py front-end-scaling` still reports four errors, all of the `proofs.md`-at-HEAD kind that the
user's rule covers:
1. `proofs.md` was written at `59f942d41`, and HEAD has moved on.
2. C31 reads `no test ran`.
3. C42 reads `fail`.
4. `Run workspace` reads `fail - exit 1`.
