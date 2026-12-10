# Test suite speed verification

**Verdict**: PASS
**Proofs**: `proofs.md` at the commit that follows this report (check_proofs.py run once, after the fix of V1)
**Verifier**: independent sub-agent (author != verifier), diff range `8d1e3b9ae..01b2f464a`, fix `888f44940` and its census re-pin `e3558537f`

## The gate, run once by the Verifier (2026-12-10)

The three stages of the new gate policy, in order, as `CLAUDE.md` and `examples/buck/README.md` write them,
`CARGO_TARGET_DIR=/var/tmp/piperine-target-tests`, `nice -n 10 taskset -c 0,1,3-11` (11 threads). The compile
cache was warm (8.7 GB, generation 0, left by the author's runs on the same tree). Another lane
(front-end-scaling) built and tested concurrently: load average 13 at the start, 23 at the peak, 9 at the end.

| Stage | Wall | Result |
| ----- | ---: | ------ |
| Build line with the five `--no-run` lines | 1 s | 0 errors; nothing to compile (tree already built at `01b2f464a`) |
| `cargo test --workspace` | 569 s | 4 885 passed, 0 failed; the 13 default parity targets and the twins ran against ngspice 44.2, no reference skipped |
| The four buck lines | 481 s | 110 passed, 0 failed |
| **Total (warm)** | **1 051 s** | <= 1 200 s (C4 holds by an independent measurement) |

`~/.cache/piperine` received no entry during the whole gate (`find -newermt` of the start time: empty); the cache
held one generation and its lock file after it.

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `Run gatetext` grep of `CLAUDE.md` | yes - the policy names the three stages; read in the diff |
| C2 | `Run gatetext` (no `piperine-parity --nocapture`) | yes |
| C3 | `Run ngspice`: a parity binary with `PATH` stripped | yes - re-shown by the Verifier with a `PATH` that holds `rustc` and `cc` but no ngspice: `parity` 37 failed, `source_behavior` 2 failed, each `ngspice not found` (a panic of `Ngspice::from_environment`), none skipped |
| C4 | grep of the author's recorded total | yes - the line is self-reported, so the Verifier measured the gate itself: 1 051 s warm |
| C5 | `harness::two_calls_of_the_shared_cache_give_one_generation_under_the_target_directory` | yes - asserts `generation-<n>` under `piperine-compile-cache` beside cargo's `CACHEDIR.TAG`; the sharing across packages follows from that lookup (every executable finds the same tag) |
| C6 | `harness::a_generation_at_the_limit_is_used`, `harness::a_second_run_finds_the_generation_the_first_left` | yes - 2000 bytes at limit 2000 stays generation 3; an entry written by a first open is read by the second |
| C7 | `harness::a_generation_over_the_limit_is_left_for_the_next_one_and_removed` | yes - 2000 bytes at limit 1999 gives generation 4 and removes 3 (the other side of C6's boundary) |
| C8 | `harness::an_earlier_generation_nothing_holds_is_removed`, `harness::an_entry_of_the_base_that_is_no_generation_is_removed` | yes |
| C9 | `harness::a_generation_a_process_holds_stays_when_another_opens_a_new_one` | yes - the held generation stays with its file; after the drop it must go (the retry of `b71ca7421` waits out a sibling's fork, it still requires removal) |
| C10 | `bench_library::the_rust_bench_runs_loaded_modules` | yes - a `FreshCache` holds no design, so `rustc_invocations > 0` is a real build, and the divider solves to 7.5 V |
| C11 | `compile::a_hit_reports_the_warnings_of_the_build_that_made_the_entry` | yes - a wrapper `rustc` prints a warning; the hit has 0 invocations and the same warnings text (V1 fixed its turn) |
| C12 | `Run nouser` grep | yes - the grep is narrow (one spelling), so the Verifier checked the claim at run time: no write to `~/.cache/piperine` across the gate |
| C13 | `Run profile` grep of `Cargo.toml` | yes - and the profile sets no `debug-assertions` or `overflow-checks`, so both stay on in the dev profile |
| C14 | `carrier_arrays::a_transient_with_an_array_no_analog_function_reads_stays_sparse` | yes - the 30 s bound is unchanged and now times the transient alone (stricter) |
| C15 | `suite_hygiene::the_on_demand_targets_are_compiled_by_a_documented_command` | yes - `buck_accuracy` and `floats_exhaustive` registered; the Verifier's build stage ran the five `--no-run` lines |
| C16 | `suite_hygiene::the_buck_readme_names_every_on_demand_target` | yes |
| C17 | `differential::every_design_runs_the_same_fused_and_unfused`, `modes::every_design_runs_the_same_in_the_three_modes`, `half::binary_f16_operations_are_correctly_rounded` | yes - `ParallelCorpus::each` returns results in case order and the assertions read them as before; the f16 pairs are drawn on one thread from the same generator before the split, so the same pairs are checked |
| C18 | `Run readme` grep | yes |
| C19 | `Run coverage` (`coverage_check.py`) | yes - the Verifier deleted a row (exit 1, naming the test) and pointed a row at an undefined test (exit 1, naming it), then restored the file (exit 0) |
| C20 | `transcendental::every_f16_transcendental_is_correctly_rounded_over_one_input_in_61`, `tests::the_counter_counts_allocations_and_keeps_the_peak_of_live_bytes` | yes - `HalfOracle` is the former oracle moved verbatim; stride 1 (`floats_exhaustive`) checks exactly the old set; the heap test keeps the three bodies' assertions unchanged |
| C21 | `cargo test -p piperine-repository-guards` | yes |
| C22 | `every_unnamed_test_has_exactly_one_verdict` | yes - an unlisted uncited test still fails; only a row whose test came to be cited no longer does |
| C23 | `every_proof_names_a_test_that_exists` | yes - the repointed proofs of composite-values and transient-performance name the moved tests |
| C24 | `Run frozen` | yes - `git diff 8d1e3b9ae` of `contract.rs`, `tests/fixtures`, `tests/e2e/twins` is empty |

## What the diff was judged for

- **No assertion weakened, no tolerance or corpus moved, nothing switched off.** Every changed test swaps a private
  temporary cache for `CompileCache::shared()` and keeps its assertions; the one bound touched (C14) is stricter;
  no `#[ignore]`. Every row of `coverage.tsv` was opened: the four harness rows are replaced by seven tests of the
  new behaviour; `report::every_exclusion_design_runs_the_same_fused_and_unfused` is held by the differential test
  (`FusionCases::own` reads every `.msl` of `tests/fusion`, the ten `exclusion_*` among them, at stop 2e-7, and
  compares the same `Comparison::difference`); the heap tests are one test with every assertion; the f16 test is
  on demand with the same oracle; the five `buck_accuracy` and `power_stage_bench` tests moved at similarity 100 %.
- **The parity stage.** `cargo test --workspace` ran all 13 default parity targets (and the twins of
  `piperine-abi-macros` and `piperine-cli`); a missing ngspice fails them (C3); the seven buck targets of parity run in
  the buck stage.
- **The persistent cache.** The key (`Transpiler::cache_keys`) hashes the generated source, every runtime file, the
  `rustc -vV` text, `Rustc::FLAGS` and every ABI file, so a printer, lowering, runtime, ABI, flag or compiler
  change misses. Concurrent processes: an entry is placed by one rename (RS-04), a generation is removed only under
  an exclusive `flock` no holder permits, and `hold` re-takes the lock when another process unlinked the file in
  between (inode check), so a process never uses a generation another may delete. Two processes that both see the
  newest generation full open the same `n + 1`.
- **`9110701c9`.** The warnings file is written inside the staging directory before the entry's rename, so an entry
  never appears without it; a hit reads it. Proven by C11. An entry built before the file existed reads as no
  warnings (only the old per-process folders, which the first open removes).
- **`opt-level = 2`.** No `debug-assertions` or `overflow-checks` line anywhere in the profiles: both stay on.
- **`08a4c31aa`.** The guard still fails on every uncited test with no row, on repeated rows and on unjudged rows; it
  no longer demands deleting a row when its test becomes cited. The worklist can only keep a row too many, never
  miss one: the purpose (each uncited test is justified) holds.
- **`b71ca7421`.** A real effect of `flock` (a forked child shares the open file description until its exec); the
  test retries the open for up to 5 s and still asserts the generation goes. Not masking.

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| V1. The new test `a_hit_reports_the_warnings_of_the_build_that_made_the_entry` writes and execs a compiler wrapper without the turn its five neighbours take against ETXTBSY (not merge-blocking: a rare flake) | `crates/piperine-transpile/tests/compile/compile.rs` - `ONE_AT_A_TIME` "Writing an executable and exec'ing it races ... the tests here take turns"; the new test did not lock it | take `ONE_AT_A_TIME` first | `888f44940`, census re-pinned in `e3558537f` (the first check_proofs after the fix failed C21 on the one added line: `piperine-transpile` 11275 -> 11276); C11 and C21 prove it |

Observed and not findings: the README's "bounded at 16 GiB" is the threshold at which a generation is left; a
generation grows past it during the run that crosses it and two can coexist while one is held, so the disk bound is
nearer 2 x (16 GiB + one run's 8.5 GB). A lock file whose generation directory is gone is never removed (a few bytes).
