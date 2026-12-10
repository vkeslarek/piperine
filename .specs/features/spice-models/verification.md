# Spice Models verification: phases 0 and 9

**Verdict**: FAIL (round 2, after fix round 1): F1 to F6 are closed; F7 is new and merge-blocking, the C44 proof is red at a90d86ff1
**Proofs**: `proofs.md` at a90d86ff1 (75 pass, 1 fail: C44, `source_execution scale`)
**Verifier**: independent sub-agent (author != verifier), phases 0 (T1–T19) and 9 (T84–T88) only, diff range `87f131f42..49eb5ea95` (feature commits, `main` merged in at `ec3b3bda3`), then the fix round `49eb5ea95..a90d86ff1`
**Scope**: the checks of phases 0 and 9. The checks that only the model phases (1–8, 10–17) settle are out of scope: their proofs pass vacuously at this `HEAD` (no model yet) and are not judged here.

## Round 2: the fix round re-checked at a90d86ff1 (2026-12-10)

`git diff --stat 49eb5ea95..a90d86ff1` touches 14 files: the feature's `.specs` files, `GAPS.md`, `ROADMAP.md`, the suite report and
`uncited_tests.tsv`, `elaboration/analog/convolutions.rs` (one message), `tests/elab_analog/convolve.rs`, `tests/std/on_demand.rs`,
the Book's E0903 row and `tests/book/core_std.rs`. No solver, ABI, transpiler or buck file moved, so the round-1 runs of
`cargo test --workspace` and the buck stage stand, and the gate policy's rerun is the targets the fixes touched. Same environment as
round 1; load average 11 to 16 (another lane building).

| Run | Wall | Result |
| --- | ---: | --- |
| Build line with the five `--no-run` lines (`piperine-language` and its dependents rebuilt) | ~10 min | 0 warnings, 0 errors |
| `cargo test -p piperine-language --test std`, three times | 3–5 s each | 93 passed each time |
| `on_demand::the_elaboration_..._stays_within_the_bound` with `--nocapture`, three runs | | ratios on-demand / eager: empty 0.946, 0.935, 1.000; `rc` 0.941, 0.933, 0.950 (on demand 59–121 ms) against the bound 1.25 |
| `cargo test -p piperine-language` (all targets) | 113 s | 1 541 passed, 0 failed |
| `cargo test -p piperine --test book` | 31 s | 400 passed |
| `cargo test -p piperine-parity --test source_behavior` | 4 s | 76 passed |
| `cargo test -p piperine-parity --test source_structure` | 11 s | 122 passed |
| `cargo test -p piperine-repository-guards` | 66 s | 219 passed |
| `check_proofs.py spice-models` at a90d86ff1 | 33 s (warm cache) | 75 pass, 1 fail: C44 `cargo test -p piperine-parity --test source_execution scale` |
| `source_execution scale::the_large_model_runs_every_analysis_and_each_stage_stays_within_its_bound`, alone, four more runs (load 6 to 8) | ~4 s each | **failed 4 of 4**: `compile` at 85.3, 101.1, 102.5 and 80.3 times the reference, bound 80; `elaborate` at 5.1 to 5.5, bound 8 |

**F1, judged.** The eager reference is a sound "before". Before T11, `Design::add_std` handed the whole embedded library to `add_crate`,
which read every file through its `mod` items into the POM; the elaborator then worked over that POM. `WholeLibrary::top()` puts one
`use std::<ns> as namespace_<i>;` per namespace in front of the root, and
`the_library_test_reaches_every_namespace_of_the_embedded_library` asserts that such a root reads every embedded file, in library
order, with no diagnostic. So the eager run holds the same POM the pre-T11 path held, parsed, resolved, checked and elaborated in the
same process, profile and load. It differs from pre-T11 in two small ways, neither of which matters for what the guard is for: the
eager run also pays the on-demand name scan (baseline.md measured it at about 5 % before T12), and it always runs second in a round
(cache-warm). Both make the ratio slightly favourable to on demand. The bound of 1.25 itself is unchanged.

The timing guard alone cannot catch the regression it exists for. If the reach rule loaded everything, the two runs would do the same
work, the ratio would be about 1.0, and it would pass. The same test catches that regression first, though: before timing anything,
it asserts for both designs that every `std/spice/` file is *not* read and every other embedded file is. A rule that loads everything
fails that assertion by name, and `a_design_that_names_no_item_of_a_namespace_does_not_read_its_file` and
`a_path_into_a_namespace_reads_its_file_and_not_the_files_of_its_own_namespaces` pin the rule on a library of their own. The timing half
catches the other failure, an on-demand path that costs more than the eager read it replaces (a scan that grows with the library). SPM-07
AC 1 asks that a design naming no item of `std::spice` "not pay for parsing or checking it". The read assertions hold that directly. The
timing bound holds the baseline's extra promise, that on demand never costs more than a quarter over eager. Together they hold the
requirement. The guard no longer depends on the build profile: the measured ratios sit at 0.93–1.00 under `opt-level = 2`, with the
bound unchanged, never widened.

**F2–F6, judged.** Each is closed as stated (the `Closed` column below). The fixer's L103 claim is true: an `Option` binding inside
`x` or `steady` (`match simparam("gain") { Some(g) => g, None => 1.0 }`, and an `if let` the Verifier tried) is refused with `P0001`
"a binding inside `Some` in a definition". That is the refusal of `Some(name)` lowered where no local exists
(`elaboration/value/patterns.rs` `reread_payload_test`). A `delay` input gets the same refusal, so it was there before `convolve`, and
the convolve-specific text is reached only by a closure. The corrected L103 row names both messages, and
`an_option_binding_or_a_closure_inside_the_input_or_the_steady_gain_of_a_convolve_is_p0001` asserts each, in `x` and in `steady`. The same
`match` outside a `convolve` runs (`piperine check`). The `steady` message now ends "write it over params and constants", asserted
verbatim by `book core_std::a_varying_convolve_is_e0458_and_a_late_kernel_looks_back_its_lag`.

**The Book's E0903 row** reads "There are no type aliases: an `alias` (§8.6) names a module with its params bound, never a type." That
matches Spec App. B (`appendix_b_grammar.md:323`: "an `alias` (§8.6) names a module with params bound, never a type"), and §8.6 is
"Aliases" (`part_iii_structure.md:830`). `book` passed.

**The approval lines.** The quoted words in `spec.md`, `tasks.md` and `design.md` are byte-identical to those at 49eb5ea95, compared
quote by quote. `spec.md` and `tasks.md` moved the "translated, relayed by the coordinator" note after the quote, and `design.md` kept
it before.

**F7, found in this round.** C44's second proof is red at a90d86ff1, and it fails every time, not just under load. `scale.rs` bounds each stage as a ratio to a parse of the kept model, using `ScaleRun::BOUNDS`, which are twice the spike's ratios. Those ratios were measured with `piperine-language` unoptimized: compile 25 to 34, so the bound is 80. Main's `opt-level = 2` for `piperine-language` (`e6b4153a1`, merged at `ec3b3bda3`) makes the parse, the reference, about three times faster, while `rustc` (child processes) is not affected. The compile ratio is now 80 to 103, and elaborate is 5.1 to 5.5 against the spike's 2.4 to 3.7. This is F1's defect in the other ratio guard of phase 0. At 49eb5ea95 the proof passed in round 1 only because the ratio sat on the bound. The fix round did not touch `scale.rs`; the guard was already marginal at 49eb5ea95.

**Observation (no finding).** Both L103 refusals also apply to a `let` of the `analog` block that `x` or `steady` reads, because a body
`let` is lowered again at its read. `let y = (|q: f64| q * 2.0)(v(a, gnd));` then `convolve(y, ...)` gives the convolve message, and
the `match` `let` read by `steady` gives the `Some` message. Both are loud and both texts are in the L103 row. T151's fix (lower
`x` and `steady` with a place for locals) closes them as well, and its implementer should add the `let` case to its run tests. The
`Some`-in-a-definition refusal is shared with `delay` and is owned `Unswept` in `refusal/forms.rs`, from before this feature.

## Round 1: the gate, run once by the Verifier (2026-12-10)

The three stages of the gate in `CLAUDE.md` and `examples/buck/README.md`, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-spice`,
`TMPDIR=/var/tmp/piperine-tmp-spice`, `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` and `nice -n 10 taskset -c 0,1,3-11`. The tree was
already built and the compile cache was warm. Another lane built at the same time; the load average ran from 4 to 17.

| Stage | Wall | Result |
| ----- | ---: | ------ |
| Build line with the five `--no-run` lines | 1 s | 0 warnings, 0 errors (nothing to compile) |
| `cargo test --workspace` | 245 s | **stopped at its first failing target**: `piperine-language --test std`, 92 passed and 1 failed (`on_demand::the_elaboration_of_an_empty_design_and_of_rc_stays_within_the_bound`) |
| `cargo test --workspace --no-fail-fast` (rerun because the first run stopped early) | 598 s | 5 026 passed, 1 failed (the same test); every other target was green, the parity targets ran against ngspice 44.2 |
| The four buck lines | 399 s | 110 passed, 0 failed |
| Python host (`Run py`: wheel, install, `pytest`) | ~5 min | 156 passed |
| `spice::map` with `NGSPICE_SOURCE=/var/tmp/ngspice47/src` (tag `ngspice-47`) | 18 s | 4 passed: the rendering is byte for byte the committed map, with nothing skipped |

The timing guard failed every time. It was run alone three more times: the empty design gave ratios of 2.600, 2.709 and 2.545, and `rc` gave
2.673, 2.546 and 2.546. The bounds are 2.40 for the empty design and 2.54 for `rc`. Load does not explain this; see finding F1.

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `spice::map::parameters_has_one_row_per_settable_parameter_of_the_in_scope_devices` | yes - counts every row of `parameters.tsv` against the IFparm tables of the map |
| C2 | `spice::map::a_fresh_rendering_is_byte_identical` | yes - but without `NGSPICE_SOURCE` it prints a SKIP line and compares nothing. Run with the ngspice-47 checkout, it compared and passed |
| C3 | `spice::gates::a_parameter_missing_from_a_module_is_reported_with_the_model_and_the_parameter`, `spice::map::every_row_is_a_param_or_a_row_of_the_closed_list_and_never_neither` | yes - the gate has a violating input and a clean one; the claim is vacuous until phase 1 delivers a model |
| C4 | `spice::map::every_row_is_a_param_or_a_row_of_the_closed_list_and_never_neither` | yes - the gate's machinery holds (each exclusion id is a row of design §3.9); the replacement text per parameter belongs to the model phases |
| C5 | `spice::map` (the committed `models/*.md` rendered byte for byte) | yes - the analyses column is part of the rendering that is compared |
| C6 | `spice::excluded::every_excluded_device_and_code_model_is_a_row_of_the_gaps_file_that_says_not_provided`, `a_name_without_a_row_that_says_not_provided_is_found` | yes for `models/excluded.md` and `GAPS.md`. The Book part of the claim is the SPICE part of the Book (C56, phase 17) and is out of scope |
| C7 | `spice::scaffold::the_reference_version_is_the_one_the_library_names` | yes - reads `std::spice::NGSPICE_VERSION` from the library itself |
| C8 | `spice::interface::a_page_without_a_row_for_a_param_is_refused_naming_the_module_and_the_param` | yes - for the gate's machinery; the claim is vacuous until a family has modules |
| C9 | `on_demand::a_design_that_names_no_item_of_a_namespace_does_not_read_its_file`, `on_demand::the_elaboration_of_an_empty_design_and_of_rc_stays_within_the_bound`, `spice::skeleton::no_item_of_the_library_is_visible_without_its_path` | yes at a90d86ff1 (round 2) - the read assertions hold the claim and the timing guard now compares with an eager run in the same process (F1 closed); round 1 at 49eb5ea95: **no, the proof was red (F1).** The other tests hold the claim: a counter proves that a namespace is not read. The Verifier also tried examples of its own through `piperine info`: `use std::spice::constants::*`, `use std::spice as s; s::constants::BOLTZMANN`, `use std::*; spice::constants::CHARGE` (each resolves) and a bare `CHARGE` (`E0161`) |
| C10 | `spice::gates::an_extern_module_or_an_intrinsic_is_reported` | yes |
| C11 | `spice::gates::a_parameter_with_a_name_ngspice_does_not_have_is_reported` | yes |
| C12 | `spice::gates::a_name_that_abbreviates_a_word_is_reported_and_full_words_and_acronyms_are_not` | yes |
| C13 | `spice::gates::a_module_or_a_param_without_a_doc_comment_is_reported` | yes |
| C14 | `parity spice` | out of scope (model phases); the proof passes vacuously |
| C15 | `parity spice` | out of scope (model phases) |
| C16 | `spice::generate::a_renamed_param_is_spelled_each_way_on_each_side`, `the_generated_twin_is_committed_and_a_fresh_generation_is_identical` | yes for phase 0: a card is written as an `alias` in MSL and as a `.model` in ngspice. Binning belongs to the model phases |
| C17 | `parity spice` | out of scope (model phases) |
| C18 | `parity spice` | out of scope (model phases) |
| C19 | `parity spice` | out of scope (model phases) |
| C20 | `parity spice` | out of scope (model phases) |
| C21 | `spice::skeleton::device_kelvin_is_a_function_of_the_temperature_namespace`, `source_behavior::spice_temperature` (four cases) | yes for `device_kelvin`; `m` with `multiplicity()` belongs to the model phases |
| C22 | `types_modules::alias::a_generic_alias_gives_its_module_the_arguments_its_target_writes`, `an_alias_is_imported_published_again_and_reached_by_path_as_a_module_is` | yes |
| C23 | `elab_structure::alias::a_placement_through_an_alias_binds_the_alias_then_its_own_block`, `an_alias_of_an_alias_replaces_and_adds` | yes - checked on the Verifier's own example too: `K2 = K { r: 2k }` with `K = R { r: 1k }`, placed bare and with `{ r: 3k }`, gives origins `alias K2` and `placement` |
| C24 | `elab_structure::alias::each_refusal_has_its_code_its_span_and_the_names_the_rule_lists` | yes |
| C25 | `elab_structure::alias::a_function_returning_an_alias_template_places_through_a_callable_param` | yes |
| C26 | `elab_structure::alias::the_instance_is_the_one_written_out_in_full_but_for_its_origins`, `source_structure::aliases` (three analyses, closed forms) | yes |
| C27 | `elab_structure::alias::each_refusal_has_its_code_its_span_and_the_names_the_rule_lists` | yes - the Verifier's own example `alias V = R { r: v(a, b) }` is refused (`E0161`: no `a` in that scope) |
| C28 | `types_modules::alias::an_alias_that_depends_on_itself_is_e0381_at_its_target`, `a_private_alias_is_invisible_from_another_crate` | yes - the Verifier's three-alias cycle `A -> B -> C -> A` gives one `E0381` per alias, at its target, with the chain named |
| C29 | `session::aliases` (four tests) | yes - `set` of an alias-bound param is checked against `where` (`E0802`); the sweep and `sens` equal the design written out in full. The Python host (156 passed) reads `origin` and `aliases` |
| C30 | `pom::alias` (five tests) | yes - the alias keeps only its own block, the chain is derived (nothing stored), and the instance keeps the head as written; the tree and the JSON round-trip |
| C31 | `msl::alias` (six tests), `spec_structure` codes | yes |
| C32 | `book modules::the_alias_file_runs_at_each_of_its_tops`, `the_refusals_of_an_alias_name_what_the_section_says`, `cheat_sheet::the_alias_card_runs`; `spec_structure` | yes - `modules#16..18` and `cheatsheet#9` are rows of `inventory.tsv`, and every value stated is asserted |
| C33 | `types_analog::convolve`, `elab_analog::convolve::a_kernel_a_response_or_a_steady_gain_that_varies_is_e0458` | yes - `now()` in a closure, a probe in `steady` and a captured probe `let` are each refused; params, `PI` and `temperature()` pass |
| C34 | `boundary::convolution` (transient against closed forms within 1e-4, equilibrium within 1e-9, AC within 1e-9, rejected step bit for bit, compaction bounded) | yes - the Verifier re-derived the stamp `steady·x₀ + Σ mⱼ·(K(t−tⱼ₋₁) − K(t−tⱼ)) + K(h)/h·(x − x_last)` from the convolution of `k` with a piecewise-linear `x`: it is exact |
| C35 | `contract::convolution` (10 tests), `boundary::convolution` | yes - `Term` is 64 bytes with the two tolerances at 52 and 56, and aspects 25 to 28; the symbol and `MAJOR`/`MINOR` do not move |
| C36 | `source_behavior::convolve::a_convolve_low_pass_equals_its_rc_network_in_a_transient`, `..._in_a_sweep`, `a_kernel_zero_before_a_lag_is_a_delay`; `book core_std::the_convolve_low_pass_follows_its_ramp_and_its_rc_response` | yes - each is held to the RC network and to the closed form under `TRAN_VOLTAGE`/`AC_MAGNITUDE`/`AC_PHASE`; the Book's 0.368 V, 159 Hz, 1/√2 and −45° are asserted |
| C37 | `parity spice` | out of scope (model phases) |
| C38 | `parity spice` | out of scope (model phases) |
| C39 | `parity spice` | out of scope (model phases) |
| C40 | `parity spice` | out of scope (model phases) |
| C41 | `parity spice` | out of scope (model phases) |
| C42 | `parity spice` | out of scope (model phases) |
| C43 | `spice::notice` (seven tests) | yes |
| C44 | `source_structure::capabilities::a_laplace_filter_with_coefficients_over_params_is_refused_by_name`, `source_execution::scale` (four tests) | **no at a90d86ff1: the `scale` proof is red (F7)**; the `capabilities` half holds. Round 1: yes - L101 is `P0001` with the form named; the spike's failure is in `GAPS.md` V27–V30 with an owner (see F2 and F3 on how the documents agree) |
| C45 | `parity spice::gates::a_cell_with_neither_a_twin_nor_a_reason_fails_the_gate_naming_the_model_and_the_cell` | yes |
| C46 | `parity spice::gates`, `spice::scaffold::a_number_in_a_matrix_is_refused` | yes |
| C47 | `parity spice` | out of scope (model phases) |
| C48 | `parity spice::gates` | out of scope: no gate yet checks the regions, polarities and sweeps (model phases) |
| C49 | `parity spice::gates` | out of scope (model phases) |
| C50 | `parity spice::gates` | out of scope (model phases) |
| C51 | `parity spice::gates` | out of scope (model phases) |
| C52 | `parity spice::gates::a_param_no_twin_sets_is_listed_and_a_model_over_its_ceiling_fails` | yes - the gate's machinery holds; its ceiling file starts in phase 1 |
| C53 | `parity spice` | out of scope (model phases) |
| C54 | `parity spice` | out of scope (model phases) |
| C55 | `spice::scaffold::with_another_ngspice_installed_the_target_says_so_and_does_not_pass` | yes - both versions are named |
| C56 | `book spice` | out of scope (phase 17) |
| C57 | `book spice` | out of scope (phase 17) |
| C58 | `book spice` | out of scope (phase 17) |
| C59 | `book spice` | out of scope (phase 17) |
| C60 | `book spice` | out of scope (phase 17) |
| C61 | `spice::interface` | yes for the machinery; vacuous until phase 1 |
| C62 | `parity spice::gates`, `spice::excluded` | yes for phase 0's rows |
| C63 | `source_structure::capabilities` (four tests) | yes - four capabilities run against their closed forms, and the fifth (N11) is the named refusal L101 |

## The items the dispatch named

- **`alias`.** The object model mirrors the source. An alias holds its own bindings as written; `chain`, `module` and `fields_through_alias`
  are derived walks; an instance keeps the head as written; the origins of its params live in the IR and are never written into the POM.
  Name resolution, generic aliases, `E0380` to `E0383` and the param origins in the IR, the metadata, `piperine info` and Python all hold.
- **On-demand std loading (T11).** The rule "by name" is sound. The standard library is lowered after every crate of the graph, and any path
  into a namespace writes that namespace's name, raw identifiers included. Every identifier of every file read counts as well, so re-exports
  inside `std` are followed. The rule over-approximates: a local named `spice` reads the namespace, which costs time but never correctness.
  **The timing guard is not sound across build profiles** (F1). It is red at `HEAD` whatever the load.
- **`convolve` and the amendment to §14.14.1.** The contradiction is real. §14.14.1 and design §15.3 rule 1 made `steady` a value input,
  so it could read a probe. ABI §7.3 condition 4, as T84 wrote it from design §15.4 decision 4, lets the function that writes
  `TERM_STEADY_GAIN` read only `DISCRETE_PIN_VALUE` on the parameter cone, checked at bind. A `steady` that reads a probe therefore cannot
  be lowered. The amendment is the minimal consistent fix. It changes one sentence of §14.14.1 and the `E0458` row; the ABI decision the
  user approved does not move. It also matches the mathematics: `∫k` is a property of the kernel, and it is the history before the
  operating point (`steady · x₀`), which a varying gain would make ill-defined. The decision is logged for the user in
  `~/Git/piperine-decisoes.md`. The numbers are correct: the transient, equilibrium and AC tests compare against closed forms (C34, C36),
  and the stamp is the exact integral (re-derived above).
- **L101 and L103.** Both are named refusals with an owner. L101 is `P0001` "a param value of a placed module that reads a param is not
  supported yet", held by `capabilities`. L103 is `P0001` "a closure or an `Option` binding inside a `convolve` input", held by
  `elab_analog::convolve::a_closure_inside_the_input_of_a_convolve_is_p0001`. That test covers a closure inside `x`, but not an `Option`
  binding and not `steady`. Neither refusal is silent. No task in `tasks.md` plans their closing (F5).
- **The scale spike.** The kept test (`source_execution::scale`, four tests) bounds each stage as a ratio to a parse, with twice the
  largest measured ratio as headroom, and passed in the gate. GAPS V27–V30 hold the four findings. spike.md and the T17 note still say
  V17–V20 and `compact-model-scale` (F2).
- **Docs.** Every new Book listing (`modules#16..18`, `cheatsheet#9`, `core-std#11`) is a row of `inventory.tsv` held by a named test.
  `book` passed (400), and so did `spec_structure` and `documentation`.

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F1 (**merge-blocking**). The T11 timing guard is red at `HEAD`. `EMPTY_BEFORE = 1.92` and `RC_BEFORE = 2.03` were measured with `piperine-language` unoptimized. The merge of `main` brought `[profile.dev.package.piperine-language] opt-level = 2` (`e6b4153a1`, test-suite-speed), and that changes the elaboration-to-parse ratio (elaboration went from about 200 ms to 60 ms). Nobody ran the `std` target after the merge | `cargo test -p piperine-language --test std on_demand`: empty 2.500/2.600/2.709/2.545 against 2.40, `rc` 2.617/2.673/2.546/2.546 against 2.54, in the gate and three runs alone | Re-measure the two "before" constants with the pre-T11 lowering under the current profile and record them in baseline.md, keeping `BOUND = 1.25`. Better, make the guard independent of the profile: measure a reference in the same process that reads the whole library (the pre-T11 behaviour) and bound the ratio of the two. Never widen `BOUND` |  `a0431bc16`: the guard bounds on-demand by an eager whole-library elaboration in the same process (median of 5 ratios ≤ 1.25, constants gone, baseline.md "Fix round 1"); C9 green at a90d86ff1 (ratios 0.93–1.00, three runs) |
| F2. spike.md and tasks.md (the Done note of T17) name `GAPS.md` V17–V20 and the feature `compact-model-scale`. `GAPS.md` now holds those findings as V27–V30, owned by `front-end-scaling` phase 7. V17–V20 of `GAPS.md` are other rows (digital-performance and fusion), so spike.md sends a reader to the wrong rows | `grep -n -e 'V1[7-9]' -e V20 -e compact-model-scale .specs/features/spice-models/spike.md GAPS.md` | Rename to V27–V30 and `front-end-scaling` phase 7 in spike.md and in the T17 note |  `382ebf5a9`: spike.md, design.md N18/R1 and the T17 note say V27–V30, owner `front-end-scaling` phase 7; no V17–V20 or `compact-model-scale` left in the feature (grep) |
| F3. `ROADMAP.md` item 6 still says "phase 9 next", though this branch delivers phase 9. The phase the scale blocks is told three ways: ROADMAP item 10 says "phases 10 to 16 wait for phase 7 of `front-end-scaling`", GAPS V27 says "before `spice-models` phase 10" and spike.md says "phases 11 to 16". Phase 7 of `front-end-scaling` as the owner exists only on `feature/front-end-scaling` (`d24fb671d`); in this tree, that feature's phase 7 is "Close" and plans none of V27–V30 | `ROADMAP.md:78,82`; `GAPS.md:351`; `.specs/features/front-end-scaling/tasks.md:152` | Say phase 9 is delivered; state one blocked range in all three places; the owner's plan lands with the merge of `front-end-scaling`'s refinement |  `382ebf5a9`: ROADMAP item 6 says phase 9 delivered; ROADMAP item 10, GAPS V27, spike.md and design R1 all say phases 11 to 16 wait; the owner's phase 7 is planned on `feature/front-end-scaling` (its tasks.md "Phase 7: FS-P7: the compact model") |
| F4. `tasks.md` holds the Task Breakdown of phase 0 twice: lines 370–729, a stale copy from `7cd783424`, and the canonical one from line 960. The T19 commit (`679154618`) put the Done note of T19 into the stale copy, under T18, where T19's heading was lost. The canonical T19 has its three `Done when` boxes unchecked and no Done note | `grep -n '^## Task Breakdown' tasks.md` (two); lines 724–728 and 1316–1333 | Remove the stale block 370–959 (keep the Execution Plan's phase diagrams once). Move the T19 Done note under the canonical T19 and check its first box. Its other two boxes are the orchestrator's (merge, artifacts, full gate) |  `382ebf5a9`: one `## Task Breakdown` (line 373); the T19 Done note sits under the canonical T19 with its first box checked, the other two the orchestrator's |
| F5. L101, L102 and L103 are owned by "`spice-models`, before phase 10", but no task of `tasks.md` plans closing them (T89–T94 do not name them). L101 is needed by `txl`/`cpl` and L102 by any sensitivity through a line | `grep -n 'L10[123]' tasks.md` (only the Done notes) | Add a task to phase 10 (or before it) that closes L101–L103, with checks |  `382ebf5a9`: T149 (L101), T150 (L102), T151 (L103) in phase 9, each with Done-when and a gate; T89 depends on them; GAPS names each task as owner |
| F6 (minor). The `E0458` message for `steady` ends "write it over its own argument, params and constants", but `steady` is a value and has no argument. L103's test covers a closure in `x` only, not an `Option` binding or `steady` | `tests/book/core_std.rs:252`; `elab_analog/convolve.rs` | Give `steady` its own message ending; add the `Option` and `steady` cases to L103's test |  `6dc78a9d9`, `a90d86ff1`: the `steady` message ends "params and constants" (asserted by `book core_std`); `elab_analog::convolve::an_option_binding_or_a_closure_inside_the_input_or_the_steady_gain_of_a_convolve_is_p0001` covers `x` and `steady`; L103 row names the `Some` refusal (true, see round 2) |
| F7 (**merge-blocking**). The T17 scale guard is red at a90d86ff1 and fails every run. `ScaleRun::BOUNDS` (compile 80 = twice the spike's 25–34, elaborate 8) are ratios to a parse measured with `piperine-language` unoptimized. Under main's `opt-level = 2` for that package the parse reference is about 3× faster and `rustc` is not, so `compile` measures 80.3–102.5 | `check_proofs.py` C44 row; `cargo test -p piperine-parity --test source_execution scale::the_large_model` 4 of 4 failed at load 6–8: `the stage `compile` took 80.3 times the reference, above its bound 80` | Make the guard independent of the build profile, as F1 did. Give `compile` a reference of its own outside the process: `rustc` on a fixed small generated device, so the ratio compares `rustc` to `rustc`. Or re-measure all of `BOUNDS` with the current profile and record them in spike.md. Never widen a bound without a re-measure |  `a5f24f482`: every stage is bounded against the same kind of work of a fixed small device (`ReferenceDevice`) on the same bench, in the same run: elaborate, plan and print against its front end (processor time, 5 interleaved rounds), `compile` against the slower of two of its compiles (wall time, `rustc` to `rustc`), the run stages against its run (wall time, 40 interleaved rounds); `BOUNDS` re-measured under the current profile with the spike's headroom (eight runs, spike.md "Fix round 2"); `4c69acf9d` re-pins the census. Green alone three times (load 3.6–3.9; compile 4.25–4.59 against 18, elaborate 4.35–4.56 against 9), the whole `source_execution` target 44 passed, C44 green at 4c69acf9d (76 pass) |

**Also noted (no finding).** The ngspice on `PATH` is 44.2. The feature's final gate asks for ngspice-47, but phases 0 and 9 compare no
model against ngspice, so nothing here depends on the version. A model phase needs ngspice-47 installed.
