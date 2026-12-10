# Interpreter Removal verification

**Verdict**: PASS (two findings, both closed by commits of this round; C35 is the T42 walk, judged by the orchestrator)
**Proofs**: `proofs.md` at 8589e6113 (37 pass, 0 fail)
**Verifier**: independent sub-agent (author != verifier), 2026-12-10, branch `feature/interpreter-removal-exec`, gate run at b5f4a1fda, proofs at 8589e6113 (the two closing commits change a test comment and the `Run twins` line only)

**Gate**: `validate_verification.py interpreter-removal` exits 1 on two errors that are not the Verifier's to close: spec.md has no `**Approved**:` line (its `**Status**` still reads "REFINED 2026-12-10 ..., not approved") and tasks.md's line reads "by the orchestrator on 2026-12-10 under the user's delegation ("Pode passar um Fable e deixar pronto para tu engatilhar antes da spice models")", not the script's `- user: "<their words>"` form. An approval the user did not give is never written; the orchestrator or the user settles these two lines.

## The full gate (T41), run once

| Target | Result | Duration |
| --- | --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors | cached |
| the four `--no-run` lines of `examples/buck/README.md` | all exit 0, 0 warnings | - |
| `cargo test --workspace --no-fail-fast` | 160 targets, 4888 passed, 1 failed, 3 ignored (doc blocks marked `ignore` in `piperine-solver`, before this feature) | 93 min |
| rerun of the one failure, `-p piperine-heap-fixtures --lib` | 3 passed, five times in a row | <1 s |
| `cargo test -p piperine-parity -- --nocapture` (ngspice `/usr/bin/ngspice`) | lib 49, boundary 11, fusion 29, harness 20, parity 53, source_behavior 69 passed; source_carriers 83 passed 1 failed (timing), the run stopped there | 48 min |
| rerun: source_carriers and the six targets after it, `--no-fail-fast -- --nocapture` | 84, 40, 9, 34, 55, 115, 114 passed, 0 failed | 30 min |
| buck line 1 (`piperine-parity`, seven targets) | 3+4+2+4+5+3+3 passed | 293 s |
| buck line 2 (`piperine-api --test buck_long`) | 10 passed | 78 s |
| buck line 3 (`piperine-cli --test buck --test book_buck`) | 8 + 1 passed | 195 s |
| buck line 4 (`piperine --test buck_scenarios --test book_buck`) | 61 + 1 passed | 587 s |
| `check_proofs.py interpreter-removal` (every `Run` line: `py` 155 passed, `twins`, `surface`, `pysurface`, `gone`, `booktext`, `docs`, `coverage`, the guards incl. `proof_ledger`) | 37 pass, 0 fail | 28 min |

Long targets: `piperine-parity` `fusion` 1351 to 1654 s, `source_values` 350 to 619 s, `source_carriers` 249 to 501 s, `source_structure` 349 s, `piperine-solver` `analyses` 308 s, `piperine` `book` 282 s.

The two failures are not this feature's and passed on rerun:
- `piperine-heap-fixtures` `the_peak_of_live_bytes_is_unchanged_by_the_count` saw a peak of 4024 for a 4096-byte block: another thread of the harness freed memory inside the counted window. The crate is untouched by this feature (no diff since a8d764f45); the race is in the test, which `alone()` does not shield from the harness's own thread.
- `piperine-parity` `source_carriers` `a_transient_with_an_array_no_analog_function_reads_stays_sparse` took 48.8 s against its 30 s bound while the buck lines and the fusion target ran beside it; alone it passed.

Not run, on purpose: the timed digital bench (`digital_bench`, `digital_bench_heap`, the `DIGITAL_BENCH_HEAVY` 100 000-element cases). They are opt-in and need a quiet machine; the second `--no-run` line compiled both.

`examples/buck/README.md` names two targets that do not exist, before this feature too: `piperine-language --test buck_example` and `--test elab_buck` (lines 56 and 57), and three that are not targets (`buck_records`, `buck_time`, `buck_commits`); it also says the `test = false` targets are registered in `crates/piperine-language/tests/suite_hygiene.rs`, which moved to the guards crate. Recorded, not invented; the four run lines of the README all name real targets.

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `workspace_shape::default_members_are_the_green_crates` (crates/piperine-repository-guards/tests/boundaries/workspace_shape.rs:166) | yes - `assert_eq!` of the whole `default-members` list, which no longer names the crate; `KEPT_CRATES` lost it too; the directory's absence is `Run gone` (C2) |
| C2 | `Run gone` | yes - `git grep -i` of both spellings outside `.specs/` and `test ! -e crates/piperine-interpreter`; a single mention fails it |
| C3 | the build line | yes - any `warning` or `error` line fails it; 0 at b5f4a1fda and at 8589e6113 |
| C4 | `cargo test -p piperine-repository-guards` | yes - every guard passes; `boundaries`, `structure`, `suite` and `proof_ledger` hold no row for the crate (the one allowance left is ir-rust C50, judged below) |
| C5 | `Run surface` | yes - the grep names `RuntimeSelection`, `SelectionError`, `SessionBuilt::Interpreted`, `FusionOff::Interpreter`, `enum Backend`, the variable; the field `backend` of `RunSpec`/`RequestOverrides` is held by C9 (an unknown key) and by the build |
| C6 | `run::run_prints_header_records_blank_line_and_table` (crates/piperine-cli/tests/commands/run.rs:38) | yes - `assert_eq!(lines[0], "run step: transient, top Step")`, the whole line |
| C7 | `info::info_prints_params_ports_and_streams` (crates/piperine-cli/tests/commands/info.rs:9) | yes - `assert_eq!(lines[0], "info op: top Step")` |
| C8 | `run::the_backend_flag_is_an_unknown_argument` (run.rs:273) | yes - exit 2, `error:`, `--backend`, `Usage:` and an empty stdout, for `run`, `build`, `test` and `info` |
| C9 | `request::tests::a_run_key_named_backend_is_an_unknown_key` (crates/piperine-api/src/request.rs:436) | yes - `P0010`, `unknown key \`backend\``, the key list without it |
| C10 | `test_session.py::test_the_backend_keyword_is_an_unknown_keyword` | yes - `RequestError` P0010 for `Project.session` and `Session(...)`, before anything is read |
| C11 | `run::the_backend_variable_changes_nothing` (run.rs:285) | yes - the bytes of stdout with the variable unset, `interp` and `spice` are equal; before this feature `interp` changed the header, so the test would fail |
| C12 | `Run pysurface` | yes - `_Backend`, `class Backend`, `.backend`, `"interpreted"`, `backend=` absent from the package, the native module and both tables |
| C13 | `commands::build_prints_one_line_per_run` (crates/piperine-cli/tests/commands/commands.rs:157) | yes - exact stdout `built op: compiled\nbuilt step: cached\n`, and no line holds `interp` |
| C14 | `rustc::a_missing_compiler_is_named_with_how_to_provide_one` (crates/piperine-transpile/tests/compile/rustc.rs:34) | yes - `NoCompiler`, names `rustc`, the path and `install a Rust toolchain or set PIPERINE_RUSTC`, and no `interp` outside the path |
| C15 | `fusion::each_reason_a_run_is_not_fused_is_named` (crates/piperine-api/tests/session/fusion.rs:81) | yes - each of the three reasons on a run that has it, two at once, and an exhaustive `match` that stops compiling at a fourth |
| C16 | `session::describing_a_request_shows_the_values_a_run_derives_of_every_param_type` (crates/piperine-api/tests/session/session.rs:600) | yes - the integer and the enum a placement passes, at the set values; f64, `Option`, a composite leaf and a u64 above 2^53 are held beside it by `a_description_shows_the_values_a_run_reads_for_every_param_kind` (:556). Own example below: a derived f64 and bool |
| C17 | `session::describing_a_request_that_sets_no_param_builds_nothing` (session.rs:616) | yes - the settings closure counts its calls and fails if called; 0 for no set and for a set on a design with no derive |
| C18 | `Run surface` | yes - `struct Evaluated` and `Option<&dyn Derive>` are in the grep; the five `Params` methods take `&dyn Derive` (params.rs:359 to 435) |
| C19 | `params::tests::a_derive_of_a_design_that_was_not_compiled_is_e0802` (crates/piperine-api/src/params.rs:673) | yes - `E0802`, names `Top.m.rr`, `was not compiled`, no `backend`, no `interpreter`; nothing written, `t` unchanged |
| C20 | `derived::a_method_call_placement_derives_through_a_param_flag` (crates/piperine-api/tests/host/derived.rs:237) | yes - `rr.max(10.0)` with `rr = 3000` reaches the node at 0.75 (0.5 if not recomputed); the sweep and the timed set beside it hold the other two paths |
| C21 | `Run coverage` | yes - `coverage_check.py`: a row for every removed, moved or re-homed test, each `moved`/`kept-compiled` naming a test that exists |
| C22 | `body_shape::pins_come_in_the_declared_order` (crates/piperine-plan/tests/shape/body_shape.rs) | yes - moved from the interpreter's `shape.rs` with its assertions, now on `BodyPlan` |
| C23 | `limit_site::old_is_seed_or_last_by_age_and_static` (crates/piperine-transpile/tests/analog/limit_site.rs:112) | yes - compared line by line with the deleted original (a8d764f45 `limit.rs:100`): the same six (AGE, STATIC) cases, the same seed, last and `x`, exact `assert_eq!` |
| C24 | `Run twins` | yes after F1 - 23 twins counted; the `parity` target runs every ngspice comparison with `PIPERINE_NGSPICE` unset, so ngspice is found or the test panics; 53 passed |
| C25 | `the_parity_oracles_are_not_reduced` (proof_ledger) | yes - the floor `data/parity_oracles.tsv` lost only the four rows of the backend tests (A8, commit e8e9b4c17 lists them) |
| C26 | `every_proof_names_a_test_that_exists` | yes - every proof of every feature resolves; ir-rust C50 is an allowance, judged below |
| C27 | `every_retired_check_is_recorded` | yes - each `(retired by ... interpreter-removal-T<n>)` proof has its row in `code-clarity/retired.tsv` |
| C28 | `Run docs` | yes - GAPS U9 (one implementation, held by ngspice parity, partials, closed forms, goldens) and U2 (no second digital implementation) are stated; no `interpreter is frozen` or `two backends agree` |
| C29 | `Run booktext` | yes - none of the ten spellings in `content.html` |
| C30 | `every_cli_listing_of_the_book_is_what_the_binary_prints` (crates/piperine-cli/tests/book.rs) | yes - each command-line block is compared with what the binary prints; the 51 headers moved with A3 |
| C31 | `inventory_guard::every_block_of_the_book_has_one_row` | yes - the block count 367 is pinned and each block has one row |
| C32 | `claims_guard::every_claim_row_is_a_sentence_of_its_chapter` | yes - the reworded claims (`host~fd0455cc`, the three new prose rows of T37) are sentences of their chapters |
| C33 | `the_architecture_document_names_every_step_and_owner` (crates/piperine-repository-guards/tests/structure.rs) | yes - `ARCHITECTURE_STEPS` is 11 entries with no interpreter, checked against `ARCHITECTURE.md` |
| C34 | `Run docs` | yes - no `interpreter`, `two backends`, `both backends` (case-insensitive) in CLAUDE.md, ARCHITECTURE.md, README.md; STATE.md holds MD-92 "always compiled" |
| C35 | walk - T42 | not judged here - the Book artifact and the user's review are T42 (orchestrator). The `**Walked:** none` line lets the script pass; the check holds only when T42 writes the artifact version and the user's review |

### Own examples (throwaway, not committed)

- **IR-P3 AC 1 and 2 on a project** (`piperine info` of a package whose `Top` passes `r: 2.0 * q` (f64) and `enabled: flag > 0` (bool) to a child): the run that sets `Top.q = 1500`, `Top.flag = 1` lists `Top.r1.r` 3.000000e3 and `Top.r1.enabled` true and leaves one cache entry; the run that sets nothing lists 2.000000e3 and false and leaves the cache empty. Holds.
- **IR-P2 AC 4 and 6 at the edges**: `PIPERINE_BACKEND=""` and `=interp` print the same `run set: op, top Top` table as unset; a run key `backend = ""` (empty value) is `P0010` at `Piperine.toml:17:1`; `--backend=` (empty, `=` form) is exit 2. Holds.

## The items the orchestrator named

| Item | Verdict |
| --- | --- |
| Moved tests keep their values | Holds. Spot-checked against the deleted originals at a8d764f45: `limit.rs::old_is_seed_or_last_by_age_and_static` and `the_seed_is_kept_when_the_limited_value_falls_below` (same points, same exact and `close` asserts), `circuit.rs::a_diode_converges_to_the_shockley_point` and `an_rc_low_pass_is_at_minus_three_db_at_its_corner` (identical bodies, 1e-9 unchanged), `dual.rs::div_follows_the_quotient_rule` and `exp_ln_sqrt_have_their_analytic_derivatives` (same `POINTS`, same 1e-12 `close`). One `moved` row changed its name: `walk.rs::short_circuit_and_if_evaluate_one_side` became `control.rs::a_decided_left_side_never_runs_the_right_side`, which holds `&&` and the logical or (a zero division on the side not taken) and that `true && x` runs `x` (`both 4 true`); the `if` half is held by `fact` in `known_control_prints_plain_rust_and_runs`, whose recursion ends only if the `else` arm is lazy. IR-P4 AC 2 says "of the same name"; the coverage note explains it; acceptable. |
| T8: guarded Hold to unguarded Hold in `the_terms_function_reads_the_limit_value_untouched` | Holds. The original (a8d764f45 `terms.rs:410`) built Hold with `x = if c == c {..}` over a closure so that evaluating `x` faulted, and asserted the site function faults naming `hold.msl:3:14`. That guarded body is no compiled module (rustc refuses `==` on closures, E0369), so the fault assertion had the interpreter alone as subject. The claim "terms does not evaluate `x`" is still held: `terms` declares exactly one read (the limit's VALUE), writes it with partial 1 at three values, and a compiled function reads only its declared cells. The replacement assertion is stronger on the site: it reads pins p and n and writes PROPOSED 0.5, LIMITED 0.25 (the seed at AGE 0). Every other assertion is unchanged. |
| T14: the allowance row `ir-rust C50` in `allowances/proof_ledger.tsv` | Acceptable. ir-rust's frozen `Run backend` filters `backend::`; the test moved to `bench_library::the_rust_bench_runs_loaded_modules` in the same target, so the run selects nothing. The row is honest (it names the run, the check and the test, with a comment), the test exists and passed in the workspace run (`parity` target). The row was written in e8e9b4c17, before the repoint fix e14a14e66; a repoint run after the fix would have added a `Run` line to ir-rust's tasks.md instead. Either is consistent; the allowance keeps the frozen file smaller. |
| T24: Python `list` vs `tuple` | Holds. `test_session.py:127` compared `lines[0].split(",")` (a list) with `Table.columns`, a `tuple` since 2026-11-30 (`table.py:51`); the line was added on 2026-12-08 (fde5224de), so it failed on main before this feature. `tuple(...)` keeps the exact comparison; nothing is loosened. |
| e14a14e66 `repoint` fix | Holds. `run_for` now picks a run of the package and target whose filters let the survivor run (`CargoTestCommand::lets_run`, the rule `PackageTests::selects` already applied, moved from `test_targets.rs` so both use one method), creating a run only when none does. A new unit test, `a_replace_keeps_to_a_run_whose_filter_selects_the_survivor`, holds the case (two runs on one target, the first filtering another module). |
| d50e6968a's 77-char header | Noted, not fixed (pushed; history is kept). Two more headers of this feature pass 72: a685570a6 (86 chars) and d518e59de (75); `check_commit.py` warns on all three. |
| T33/T34 edits to historic features' md files | Holds. d8aaaec89 removes `-p piperine-interpreter` from the `**Build**` and `Proof: cargo build` lines of the finished features and deletes their `**Run**` lines that named the crate (`frozen`, `interp`, `lib`, `shape`, `terms`, `limit`, `stim`, `circuit`, `partials`); fb34e69c4 had retired or repointed every proof on those lines with the `repoint` tool (rows in `code-clarity/retired.tsv`). `proof_ledger` passes, so no proof names a removed run. One vestige: ir-interp's Build keeps `test ! -d crates/piperine-interpreter || cargo build --all-targets`, true without running anything now; harmless, inside `.specs/`. |
| GAPS 4.7 closure-comparison bullet: unreachable from MSL | Verified. With the branch's `piperine check` on lone files: `c == c` over a closure, `keep == keep` over a named function and `c != d` over two closures are each `P0001` "comparison of values that are neither `f64`, `bool` nor an integer is not supported yet"; a tuple `(c, 1.0) == ...` is `E0180` (no `PartialEq`); a generic `fn same<T: PartialEq>(a: T, b: T)` called with a closure is `E0187` (bound not satisfied, §3.8.7). The bullet names P0001 and E0180; E0187 is a third refusal it does not name, which only strengthens "not reachable from source". |
| Decisions A1 to A13 | Honored. A1: `Evaluated` gone, `describe` derives through the compiled library (own example). A2: `Failure::Backend`, kind `backend`, Python `BackendError` keep their name (failure.rs:55, 90). A3: the headers (C6, C7). A4: refused as unknown flag/key/keyword, variable unread (C8 to C11, own example). A5: no `RuntimeSelection`; hosts call `Settings::from_environment()` (cli run.rs:234, info.rs:60, build.rs:41). A6: differential tests removed, closed forms moved, GAPS U9. A7: parity on the compiled design, `contract.rs` untouched but for the label (T13). A8: four oracle rows left with their tests. A9: what remains of `backend`/`interpreter` outside `.specs/` is the failure kind, the Python interpreter, `pyo3-macros-backend`, the JIT log comment, the dictionary, the GAPS category heading, the kept `Rust backend` claim of T37, and tests that assert the removed names are refused; one stale comment was found (F2). A10: Book amended, review in T42. A11: `SessionBuilt` is `Compiled` or `Cached`. A12: no new guard (the guards' diff only removes rows). A13: `Modules` (plan netlist.rs:29) and `Derive` (params.rs:23) stay, `Params` takes `&dyn Derive`. |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F1. `Run twins` could never pass: it failed on any `SKIP` line, and six tests of the `parity` target print one by design | `cargo test -p piperine-parity --test parity -- --nocapture` at b5f4a1fda prints `SKIP tran_rc`, `SKIP noise_rc`, `SKIP noise_switch`, `SKIP noise_diode`, `SKIP diode_rs`, `SKIP uic_rc` from `grid.rs:113`, `noise.rs:141`, `op.rs:67`, `tran.rs:208` (`Ngspice::new(NgspiceLookup::Skip)`), so the run's grep for `SKIP` exits 1 with every comparison green; C24 had no passing proof | the run unsets `PIPERINE_NGSPICE` and fails on a failed test only: `Ngspice::from_environment` then finds ngspice or panics, so no comparison can be skipped | 8589e6113 - C24 green in `proofs.md` |
| F2. A test comment still said the Book's code blocks print `backend rust` | `crates/piperine-language/tests/spec_structure/book.rs:389`, against A9 ("comments that say ... are reworded") | reworded: "code blocks apart, which show what the binary prints" | 7565ff663 - comment only; `book.rs` builds clean in the proofs' build line |
