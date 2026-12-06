# Code Clarity verification

**Round**: 3
**Verdict**: PASS. Every finding is closed by a commit, and every check's test holds its criterion.
- The one open gate error is mechanical. `validate_verification.py` requires the `**HEAD**` of `proofs.md` to equal git `HEAD`, and committing this file moves `HEAD` past 3aef34a7a.
- `proofs.md` was written at 8da17ca89 on a clean tree: 63 pass, 0 fail. The commits after it touch `.specs/` only.
- `check_proofs.py code-clarity` must run once more, as the last commit, after this file.
**Proofs**: `proofs.md` at 8da17ca89 (clean, 63 pass, 0 fail)
**Verifier**: independent sub-agent (Opus; author != verifier). Rounds 1 to 3 of phases 24-25 are below; the rounds of phases 1 to 23 are under History.

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `structure` `every_crate_states_its_purpose_and_module_map` | yes (rounds 24-25) |
| C2 | `structure` `no_module_is_named_for_no_concern` ; `structure` `no_file_is_named_mod_rs` | yes - judged in its phase round (History) |
| C3 | `boundaries` `the_dependency_graph_is_the_documented_one` ; `boundaries` `no_type_of_the_inventory_is_defined_in_two_crates` | yes - judged in its phase round (History) |
| C4 | `ownership` `no_free_function_outside_the_language_exceptions` | yes (rounds 24-25) |
| C5 | `ownership` `every_owner_of_the_design_exists_and_has_its_methods` | yes (rounds 24-25) |
| C6 | `naming` `every_declared_name_is_words_or_glossary` | yes - judged in its phase round (History) |
| C7 | `ownership` `an_inherent_impl_lives_with_its_type` ; `naming` `no_bare_type_name_is_declared_twice` | yes - judged in its phase round (History) |
| C8 | `worklists` `every_long_function_of_the_inventory_has_a_verdict` ; `ownership` `no_allow_hides_a_design_problem` | yes (rounds 24-25) |
| C9 | `worklists` `every_single_implementor_trait_is_removed_or_justified` ; `refusals` `p0001_is_worded_in_one_place` ; `refusals` `every_refused_form_has_a_row` ; `refusals` `the_unswept_count_only_shrinks` | yes - judged in its phase round (History) |
| C10 | `structure` `every_crate_states_its_data_path_with_existing_types` | yes (rounds 24-25) |
| C11 | `structure` `the_architecture_document_names_every_step_and_owner` | yes - each step, owner and crate checked against the item scan, in order (rounds 24-25) |
| C12 | `twins` `the_two_backends_print_the_same_bytes` ; `golden` `the_five_core_bodies_print_as_the_golden_files` ; `book` `every_block_of_the_book_has_one_row` ; ``cargo test -p piperine-parity --test parity`` | yes - no golden, twin or contract value moved; `contract.rs` only its test helper since the base (rounds 24-25) |
| C13 | `book` `every_row_names_an_existing_test` ; ``cargo test -p piperine --test book`` | yes - judged in its phase round (History) |
| C14 | `documentation` `every_item_is_documented` | yes (rounds 24-25) |
| C15 | `documentation` `every_crate_denies_missing_docs` | yes (rounds 24-25) |
| C16 | `documentation` `no_feature_or_task_id_in_a_doc_comment` | yes - since 6bbaa4470 the id scan sees a prefix ending in a digit (`LRMW2-53`, `PIV2-03`); probed in round 2 |
| C17 | `naming` `no_renamed_name_survives_in_a_comment` | yes - judged in its phase round (History) |
| C18 | `refusals` `p0001_does_not_name_a_milestone` | yes - judged in its phase round (History) |
| C19 | `variadics` `a_user_function_declares_and_calls_a_named_variadic` ; `variadics` `a_user_wrapper_forwards_its_fields` ; `variadics` `a_bang_form_is_a_parse_error` ; `stddecl` `option_range_and_iterator_are_std_declarations` ; `stddecl` `every_kept_special_case_has_its_written_reason` ; `stddecl` `an_analysis_kind_is_written_with_its_enum` ; `variadics` `an_optional_parameter_wins_over_a_field_of_its_name` | yes - judged in its phase round (History) |
| C20 | `stddecl` `every_builtin_is_declared_in_std` ; `stddecl` `no_std_item_is_found_by_its_spelling` ; `stddecl` `every_method_of_the_appendix_catalogue_is_declared_in_std` ; `stddecl` `include_str_is_a_std_function` | yes - judged in its phase round (History) |
| C21 | `specstructure` `the_revision_note_names_every_special_case_removed` ; `book` `every_row_names_an_existing_test` | yes - judged in its phase round (History) |
| C22 | `srcio` `emit_writes_the_records_it_wrote_before` ; `srcio` `finish_and_check_are_the_writers_of_the_reserved_streams` ; `srcio` `a_user_wrapper_over_emit_writes_the_record` | yes - judged in its phase round (History) |
| C23 | ``grep -q '^## 3. The test suite (CC-12)' .specs/features/code-clarity/findings.md`` | yes - judged in its phase round (History) |
| C24 | `worklists` `every_duplicate_of_the_inventory_has_a_verdict` ; `ledger` `every_retired_check_is_recorded` | yes - the record holds; the retires were judged in V24-4 and their live halves repointed (672bdcef0); `uncited_tests.tsv` resynced (abd59b6de) |
| C25 | `suite` `no_crate_has_more_targets_than_its_plan` ; `suite` `every_integration_target_declares_its_scope` | yes - judged in its phase round (History) |
| C26 | `ownership` `no_free_helper_function_in_test_code` ; `suite` `no_test_support_is_shared_by_path` ; `suite` `no_allow_in_test_code` | yes - judged in its phase round (History) |
| C27 | `ledger` `every_proof_names_a_test_that_exists` ; `ledger` `every_inventory_row_names_a_test_that_exists` ; `ledger` `the_parity_oracles_are_not_reduced` | yes - `PackageTests::selects` applies the filters, `--exact`, `--skip`, `--lib` and several `-p`, and refuses the flags it cannot judge (c9d66c417); probed in round 2 |
| C28 | `suite` `the_suite_report_has_before_and_after` | yes - the report shape; the after run time re-measured on an idle machine, 1 377 s against 2 202 s (0aa70362c) |

## Findings

The findings of phases 1 to 23 were each closed in the round that found them; see History. Below are the findings of the phases 24-25 rounds.

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| V24-1 (Medium) the after run time was not comparable | `suite-report.md` After taken on a loaded machine; `piperine-language` 462 s vs 244 s idle | re-measured idle, before method: 1 377 s vs 2 202 s | 0aa70362c (C28) |
| V24-2 (Medium) 27 proofs.md were written on a dirty tree at a8e9bdbb7 | `**Tree**: dirty - proof_ledger.tsv`; check_proofs exits 1 on a dirty tree | every feature's proofs rerun at the code HEAD | afc1df650, 9d82f4205 (code-clarity: 3aef34a7a) |
| V24-3 (Low) tasks.md duplicated by e287002f4, T155 unticked | a stray `## Checks` heading fragment at line 3995, two copies of the plan | one copy; T155's boxes carry their written reasons | da9b7641f |
| V24-4 (Low) three retired claims kept a live, tested half | msl-elab C4, msl-polish C15, retire-vams-frontend C1 | live halves repointed; retire decision on the Handoff | 672bdcef0 |
| V24-5 (Low) solver-abi-integration C27's guard half not cited | `abi_devices.rs:39` not a proof | guard cited, note corrected | bc193535e |
| V24-6 (Low) `selects` misjudged `--exact`, `--skip`, `--doc`, `--bin`, `--lib --test`, `--workspace` | throwaway probe, round 1 | modelled or refused by name; planted self-tests | c9d66c417 (C27) |
| V24-7 (Low) broken T148 leftovers; `LRMW2-53` passed the id scan | `tolerances.rs:17`, `structure.rs:223` | comments rewritten; scan accepts a digit in the prefix | 6bbaa4470 (C16) |
| R2-1 (Medium) `worklists` red at HEAD after the proofs rewrite | `every_unnamed_test_has_exactly_one_verdict`: 9 unlisted, 16 stale rows | `uncited_tests.tsv` resynced | abd59b6de (C24) |
| R2-2 (Low) a rewritten comment quoted a requirement as the spec | `tolerances.rs:61` | reworded without the quote | 8da17ca89 |

### Round 3 (3aef34a7a)

- **R2-1, closed.** abd59b6de deletes the 16 stale rows and adds 9 `kept:` verdicts. I read four of them against their test bodies, and each says what the test asserts:
  - `session::a_leaf_text_is_read_by_the_leafs_type` (`session.rs:524-538`): `true`, `0x3` and `2.5` are accepted; `1`, `1.5`, `true` and `yes` are E0802 by leaf type.
  - `render/json.rs::the_absent_cell_is_null`: `JsonRecord::scalar(&TableCell::Absent) == "null"`.
  - `engine::a_reaction_that_reaches_nothing_neither_probes_nor_samples` (`advance.rs:293`): the flags are `(false, false)`.
  - `elab_structure::both_kinds_enabled_through_a_value_input_bound_to_a_param_are_e0415` (`structure.rs:445-455`): one E0415 naming `(a, gnd)` for k = 1, and it elaborates for k = 0.

  `proofs.md` at 8da17ca89 shows `worklists` green.
- **R2-2, closed.** 8da17ca89 is comment-only. `tolerances.rs:61-64` now says what the field shows, quotes no requirement and attributes nothing to §6.5.8.
- **Gate.** Before this commit, `validate_verification.py code-clarity` gave 3 errors: no `## Checks` table and no `## Findings` section (this restructure answers both), and `proofs.md written at 8da17ca89 and HEAD is 3aef34a7a`. The script compares the commit exactly and does not skip `.specs`-only commits, so that error persists after this commit. Closing it needs `check_proofs.py code-clarity` as the last commit. The Verifier was told not to run it.

## History

The earlier rounds as written, headings moved one level down.

### Phase 1 (B0 Ground, T1 to T8)

**Verdict**: FAIL (one Medium finding, five Low)
**Head**: 013901355 (T8 9e74b6af2 plus the merge of origin/main), base 93c831ffc
**Verifier**: independent sub-agent (Opus; author != verifier). No `proofs.md` exists yet: `check_proofs.py` runs after T155. This round reran the phase gates itself.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | lib 33, boundaries 26, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 24, worklists 4: all pass |
| `cargo test --no-fail-fast -p piperine-solver -p piperine-lang -p piperine-cli -p piperine-transpile` | 185 result lines, 2 338 passed, 0 failed |
| CC-09: `git diff 93c831ffc 013901355` over `crates/piperine-parity`, goldens, twins, `tests/`, `examples/`, `contract.rs` | empty |

#### Checks

| Check | Test | Holds |
| --- | --- | --- |
| T1 MD-n entry | `.specs/STATE.md` MD-85 | yes: names the guards crate with its allowances, dev-only test support, one module layout, `LanguageItems`, `Refusal` and the MD-28 amendment; the Handoff names the base and the answers to OQ1 to OQ5 |
| T2 no reference left | `git grep -iE 'piperine-lang-server\|editors/vscode' -- . ':!.specs'` | yes: only GAPS B3's history line and the planted detector fixtures in `suite_hygiene.rs`. `release.yml` builds and packs `piperine-cli` only, `release` now `needs: build`, and `ide.yml` and `.vscode/` are gone. CLAUDE.md drops "never --workspace bare". GAPS B3 reads "No language server" and matches the summary row at GAPS:338; ROADMAP's `lang-server` row agrees |
| T3 scan rules (Appendix G) | `item_scan.rs` unit tests (13) | yes: one test per rule, including the nested `fn`, the `#[cfg(test)] mod x;` file, the `#[path]` include and the 15-line closure. `#![deny(missing_docs)]` is present, and the manifest has no in-tree dependency |
| C27 / T4 ledger | `proof_ledger::every_proof_names_a_test_that_exists` (and the other three) | yes: a planted dangling proof fails the test, and so does a stale allowance row (see below). `repoint.rs` has one byte-for-byte unit test per row kind |
| T5 moved tests keep names | the 46 base `#[test]` names of `workspace_shape`, `crate_boundaries` and `suite_hygiene` | yes: all 46 exist under `boundaries` and `suite`, and 4 are new. `repoints/T5.tsv` moves the three targets and replaces the 16 solver-restructure proofs. The 19 new lines of `solver-abi-integration/removed.txt` are the base-list tests that left `piperine-solver`, each tagged "moved to …" |
| C3 `the_dependency_graph_is_the_documented_one` | `boundaries/dependency_graph.rs` | yes: an exact per-crate equality against the manifests, so any added or dropped arrow fails |
| C4, C5, C7, C8 (ownership) | `ownership::*` | yes: each fails on an unlisted violation and on a stale row (see below) |
| C1, C2 (structure) | `structure::*` | yes: same proof |
| C6, C7 (naming) | `naming::*` | yes: same proof; the dictionary is looser than findings §1.3, see finding 4 |
| C14, C15 (documentation) | `documentation::*` | yes: same proof |
| C8, C9, C24 (worklists) | `worklists::*` | yes: a planted row with no item fails |
| C25 `no_crate_has_more_targets_than_its_plan` | `suite/target_plan.rs` | yes, for "more than". It does not force the plan down after a merge; the spec does not ask it to |

**Ratchet proof (scrutiny point 1).** Throwaway edits were made, then reverted with `git checkout`; the tree is clean afterwards. The planted violations:

- `pub fn zzqx_helper` in `piperine-numbers/src/lib.rs`;
- `fn zzqx_build` in `piperine-numbers/tests/conversions.rs`;
- `pub mod helpers` and `pub struct Context` in `piperine-numbers`;
- a dangling proof in `integrated-tests/tasks.md`.

Separately, a stale row naming `gone.rs`, `Ghost` or `zzqx_gone` went into each of these allowance files:

- `free_functions`
- `test_helper_functions`
- `impls_away_from_their_type`
- `owners`
- `allow_attributes`
- `crate_docs`
- `empty_module_names`
- `undeclared_words`
- `repeated_type_names`
- `undocumented_items`
- `missing_docs_deny`
- `proof_ledger.tsv`
- `worklists/duplicate_tests.tsv`

Every guard failed on both kinds of edit and printed the offending row.

**Seeding (scrutiny point 2).** Every allowance key is `file::item`, and none is a wildcard. Counts are judged both ways (`Allowance::judge`), so a count above the real number fails as stale. All 222 rows of `proof_ledger.tsv` name a feature, a check and a test that do not exist at the base. None of them is caused by T2 or T5: no row names the language server or a moved target.

**T8 (scrutiny point 8).** `suite-report.md` states that the two timing columns were not taken. It names the findings §3.1 values (1 561 CPU-s build, 2 202 s run at 93c831ffc) only as an option the coordinator may accept. It does not record that the coordinator did accept them. That gap is finding 5.

#### Findings

| # | Severity | Finding | Evidence / repro | Fix | Closed |
| --- | --- | --- | --- | --- | --- |
| 1 | Medium | The `**Build**:` lines of 27 feature files still run targets that T5 deleted. `ProofLedger` reads only `Run` lines, lone `Proof:` commands and proof rows, so the ledger stays green. Each of these lines will fail when T155 runs `check_proofs.py <feature>` for every feature. The repoint fixture (`repoint.rs:478`) has no `**Build**` line, so no test covers this. | `grep -lE '^\*\*Build\*\*:.*(piperine-lang --test suite_hygiene\|--test (workspace_shape\|crate_boundaries))' .specs/features/*/*.md` lists 27 files, e.g. `generics/tasks-e.md:14`, `integrated-tests/tasks.md:14`, `nested-reach/tasks.md:13`. The targets `crates/piperine-lang/tests/suite_hygiene.rs` and `crates/piperine-solver/tests/{workspace_shape,crate_boundaries}.rs` no longer exist. | Make `ProofLedger` read the commands of `**Build**` lines and `Repointer` rewrite them, then rerun `repoint repoints/T5.tsv` and add a fixture row. Alternatively, list the 27 lines as allowance rows. | |
| 2 | Low | The Done-when boxes of T1 to T8 are all still `- [ ]`. Only the Handoff says "T1 to T8 done". Skill rule 3 requires tasks.md to be marked complete in each task's commit. | `tasks.md:314-315, 336-339, 360-362, 383-385, 406-408, 429-432, 453-455, 476-479` | Tick the boxes that hold. | |
| 3 | Low | Items of the new guards crate have no `///` doc. The crate-wide rule is "a `///` on every new item", but `#![deny(missing_docs)]` covers `pub` items only, and the documentation guard skips test code. | `tests/ownership.rs:17,21`; `tests/worklists.rs:17,21`; `tests/proof_ledger.rs:19,23,28`; `src/repoint.rs:482,494,499`; `src/feature_file.rs:250`; `src/worklist.rs:61`; `src/documentation_rules.rs:12`; `src/naming_rules.rs:98`; moved `tests/suite/suite_hygiene.rs:201,250` and `suite_hygiene/sources.rs:66` | Add one-line docs. | |
| 4 | Low | The naming guard's word lists are wider than findings §1.3. `data/dictionary.txt` admits `pats`, which §1.3 (b) lists to spell out as `pattern`. `data/glossary.tsv` adds about 21 terms that §1.3 (a) does not list (`tr`, `inf`, `dev`, `doc`, `docs`, `impls`, `vams`, `cfg`, `ord`, `neg`, …). A future `walk_pats` or `inf_bound` would pass. | `grep -x pats crates/piperine-repository-guards/data/dictionary.txt`; `cut -f1 data/glossary.tsv` | Drop `pats` from the dictionary. Either justify each extra glossary term in the file or move it to an allowance row. | |
| 5 | Low | `suite-report.md` `## Before` has no timing columns. It offers the §3.1 numbers as an option but does not record the coordinator's AFK decision to adopt them. | `suite-report.md:37-48` | State the decision and add the two columns with the §3.1 values marked "from findings §3.1, at 93c831ffc". | |
| 6 | Low | `.gitignore` keeps the orphan heading "# VS Code extension build artifacts" with nothing under it. | `.gitignore:27` | Delete the line. | |

#### Observations (not findings)

- `compiled.rs`'s `#![allow(dead_code)]` is gone, and the build is clean. Its dead items stay hidden by the includers' pre-existing `#[allow(dead_code)]` (`transpile/tests/resolve.rs:16`, `operators.rs:18`). Those are allowance rows owned by the test-support tasks, so this meets T5's text.
- `cli/tests/docs.rs` dropped the GAPS language-server pin rather than re-pinning "No language server". The pin's subject left the tree, and T10 deletes the target anyway.
- `workspace_shape::hygiene_guard_lives_in_piperine_lang` keeps its name (the rule says tests keep their names), but it now asserts the opposite location. A comment says why.
- `Allowance::parse` reads a malformed count as 1 (`allowance.rs:107`). `Findings::seed` is a `pub` method with no caller.
- `suite_hygiene/sources.rs` keeps its own `SourceWalk` beside `SourceTree::rust_files_under`. T5 asked for the free helpers to become methods of `SourceTree` (M7), so this is a small duplicate.

### Phase 1, round 2

**Verdict**: FAIL. Two Medium findings and one Low.
**Head**: d457291c0. The fixes are a41e59dca and d457291c0, on top of 25e3b199f.
**Verifier**: independent sub-agent, the same one as round 1. The author is not the verifier.

#### Gates rerun at d457291c0

| Gate | Result |
| --- | --- |
| `**Build**` line (`cargo build --workspace --all-targets`) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | All pass: lib 35, boundaries 26, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 24, worklists 4 |
| `cargo test --no-fail-fast -p piperine-solver -p piperine-lang -p piperine-cli -p piperine-transpile` | 185 targets, 2 338 passed, 0 failed |

#### Round 1 findings

| # | Status | Evidence |
| --- | --- | --- |
| 1 | Closed for `cargo test` commands; part of it reopens as R2-2 | The 27 Build lines now run `piperine-repository-guards --test suite suite_hygiene::` or `--test boundaries`. A grep for the deleted targets finds 0 files. **Throwaway proof**: I prepended `` `cargo test -p piperine-lang --test suite_hygiene` `` to the Build line at `integrated-tests/tasks.md:14`. `every_proof_names_a_test_that_exists` failed with `integrated-tests	Build	no test target piperine-lang/suite_hygiene`. I then reverted the edit. The new allowance row `msl-parser	Build	no test target piperine/suite_hygiene` is real: `msl-parser/tasks.md:14` runs `cargo test -p piperine --test suite_hygiene`, and the root package has had no such target since before the base. |
| 2 | Closed | The 26 Done-when boxes of T1 to T8 are ticked. None is left open in lines 300 to 480. |
| 3 | Closed | Every item of the guards crate now carries `///`. A re-scan of `src/` and `tests/` finds none missing, apart from the `visit_*` trait methods. |
| 4 | Reopened as R2-1 | `pats` and `specs` are gone from the dictionary. But the cut went past §1.3(a) and Appendix H: see R2-1. |
| 5 | Closed | The settled decision is written in `suite-report.md`, `tasks.md` (the Settled line, T8, T152) and `spec.md` AC 1, each quoting the user. `Run s` holds the §3.1 values, and the build column is gone. Spec AC 6 and the checks C23 and C28 were not updated: see R2-3. |
| 6 | Closed | The `.gitignore` heading is removed. |

#### Round 1 observations

| Observation | Status |
| --- | --- |
| `Allowance::parse` reads a malformed count as 1 | Closed. It now panics with `<file>:<line>: ... is not key<TAB>count`. The unit test `a_malformed_count_fails_loud_naming_the_file_and_line` expects `allowance.tsv:2`. |
| `Findings::seed` is an unused `pub` method | Closed. It is deleted. |
| `SourceWalk` duplicates `SourceTree` | Closed. It now uses `SourceTree::rust_files_under`. |

**`root_targets_match_the_naming_rule` is not weakened.** It only changes the order of the comparison: both vectors are sorted and then compared with `assert_eq!`. Duplicates are kept, so the comparison is still exact multiset equality. The change was needed because the new walk visits files in a different order.

#### Round 2 findings

| # | Severity | Finding | Evidence / repro | Fix | Closed |
| --- | --- | --- | --- | --- | --- |
| R2-1 | Medium | **The naming cut now flags good names.** The coordinator's criterion was §1.3(a), plus Q2, plus the Appendix H math names. This glossary misses part of it. About 138 of the 252 new `undeclared_words` rows are names built only from three kinds of word. Those rows would send B9 and B10 tasks to rename correct names. (1) `add`: an English verb that is missing from `dictionary.txt`. The removed glossary row used to hide this gap. Rows include `add`, `add_crate`, `add_node` and `two_sources_add_their_powers`. (2) `piperine`: the product name. Rows include `the_binary_is_named_piperine` and `piperine_in`. (3) Appendix H method words. §1.3(a) lists Appendix H whole ("`rem_euclid`, …"), yet `is_nan`, `saturating_add`, `checked_mul`, `wrapping_sub` and the trait names `Add`, `Mul`, `Sub`, `IsNan`, `SaturatingAdd` are all rows. Appendix H words still absent from both lists: `add`, `sub`, `mul`, `nan`, `rev`, `log2`, `log10`. Also, §1.3(a) cites `bdf` (`TrBdf2`) as accepted, but removing `tr` made `TrBdf2` and `TrBdf2Phase` rows. | `grep -x add crates/piperine-repository-guards/data/dictionary.txt` finds nothing. `git diff 25e3b199f d457291c0 -- crates/piperine-repository-guards/allowances \| grep -E '::(add\|is_nan\|saturating_add\|piperine_in\|TrBdf2)\b'` lists the rows. | Add `add` to the dictionary. Add every word of the Appendix H names to the glossary, plus `piperine` and `tr` (for `TrBdf2`). Then delete the rows that become stale; the guard lists them. | |
| R2-2 | Medium | **Build lines are checked only for `cargo test`.** `ProofLedger::command_problem` and the repointer go through `CargoTestCommand`, so two gaps remain. First, a `cargo build -p <missing>` in a Build line passes the ledger. **Throwaway proof**: I prepended `` `cargo build -p piperine-nope --all-targets` `` to `integrated-tests/tasks.md:14`, all 4 `proof_ledger` tests passed, and I reverted the edit. Second, `rename-crate` leaves `cargo build -p <old>` unchanged. The unit test `a_crate_rename_changes_every_package_flag_and_prefix` (`repoint.rs:531`) asserts this non-rename: `.replace("cargo build -p gamma", "cargo build -p alpha")`. 36 feature files have Build lines with `cargo build … -p piperine-lang` or `-p piperine-interp`. After T138 and T139 those lines will point at missing crates, no guard will notice, and T155's `check_proofs.py` will fail on them. | `grep -lE '^\*\*Build\*\*:.*cargo build[^`]*-p piperine-(lang\|interp)\b' .specs/features/*/*.md \| wc -l` gives 36. | Parse every `-p` of any `cargo` command in a Build line, and report a missing package. Make `rename-crate` rewrite every `-p <old>`. Fix the unit test so it expects the rename. | |
| R2-3 | Low | **The user's run-time decision is not carried through the whole spec.** Spec CC-12 AC 6 still says "total build+run time" (`spec.md:157`). C23 (`tasks.md:3915`) and C28 (`tasks.md:3936`) still say "build and run time", so T153 or T155 would be asked for a column the user dropped. | the lines named | Reword AC 6, C23 and C28 to "run time", quoting the user as AC 1 does. | |

### Phase 1, round 3

**Verdict**: FAIL on two Low findings. Neither one is a regression, and every gate is green.
**Head**: 0c52e420d (fixes 1ef85fe86 for R2-1, 15728fccf for R2-2 and 0c52e420d for R2-3)
**Verifier**: the same independent sub-agent as rounds 1 and 2; it authored none of the fixes.

#### Gates at 0c52e420d

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | all pass: lib 37, boundaries 26, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 24, worklists 4 |
| `cargo test --no-fail-fast -p piperine-lang` | 83 targets, 1 577 passed, 0 failed |

#### R2-1: the glossary additions

**Rows left flagged.** The coordinator decided that the 67 `undeclared_words` rows still flagged stay flagged and are not a defect. They are `doc`/`Doc*`, `impls`, `cfg`, `specs`, `pats`, `inf`, `vams`, `dev`, `backticked` and `subcommand`.

**Rows the additions cleared.** The additions cleared 193 rows. I took every deleted row and listed the names each new word now clears:

| Word | Basis | Names it clears | Honest |
| --- | --- | --- | --- |
| `add` (dictionary) | English verb | `add`, `add_crate`, `add_node`, `saturating_add`, … (54) | yes |
| `ok` (dictionary) | English | `ok`, `repr_ok`, `…_is_ok` (7) | yes |
| `piperine` | product name | `piperine_in`, `the_binary_is_named_piperine`, … (21) | yes |
| `tr` | §1.3(a) `bdf` (`TrBdf2`) | `TrBdf2`, `TrBdf2Phase` | yes |
| `sub`, `mul`, `nan` | Appendix H (`checked_sub`, `checked_mul`, `is_nan`) and Rust's `Sub`/`Mul` | `Sub`, `SaturatingMul`, `is_nan`, `quiet_nan`, `NanDelay`, `sub_scope`, … | yes. `sub_scope` uses the English prefix. |
| `div`, `neg` | Rust operator traits, the same precedent as §1.3(a)'s `shl`, `shr` and `bitand` | `ast::Div`, `ast::Neg`, `model::Div`, `wrapping_neg`, `neg_flips_value_and_tangent` | yes today. It would also clear a future `neg_rail` (negative) or `div_index` (divider); note for B9. |
| `ord`, `usize`, `isize` | Appendix H.8, Rust types | `Ord`, `PartialOrd`, `partial_ord` | yes |
| `mod`, `extern`, `dyn`, `async` | Rust and MSL keywords, the same precedent as `fn`, `impl` and `const` | lexer tokens `Mod`, `Extern`, `Dyn`, `Async`; `ModItem`, `load_mod`, `extern_module`, `ExternFunction`. The `mod` words mean the module keyword. None is the modulo operator: `ast.rs:487` `Mod(ModItem)`. | yes |
| `rev` | "reversed order, Appendix H's `rev`" | `Rev` and `IteratorRev` (Appendix H, which is fine), but also two other meanings | **no**, see R3-1 |

#### R2-2: `CargoCommandLine`

- **What it reads.** It reads every `-p`, `--package X` and `--package=X` of every `cargo` command on a line, and stops at `--`, `|`, `;`, `&&` and `||`. Its unit tests cover `build`, `run`, `test` and `--package=`.
- **The ledger fails on a missing package.** I made throwaway edits to `integrated-tests/tasks.md:14` and reverted each one:
  - `` `cargo build -p piperine-nope --all-targets` `` failed `every_proof_names_a_test_that_exists` with `integrated-tests	Build	no package piperine-nope`.
  - `` `cargo build --package=piperine-nope2 …` `` failed with `no package piperine-nope2`.
- **`rename-crate` on the real tree.** I ran `cargo run -p piperine-repository-guards --bin repoint -- <scratch>/T139.tsv` with `rename-crate piperine-lang piperine-language`, then ran `git checkout -- .specs examples`. The tree is clean afterwards.
  - It changed 36 files: 35 feature files and `examples/buck/README.md`, 260 lines in all.
  - 259 of the changed lines differ from the old text only by `-p` or `--package` `piperine-lang` becoming `piperine-language`, with spacing kept.
  - The one other change is the README's prose path `crates/piperine-lang/tests/…` becoming `crates/piperine-language/…`. That is the prose rewrite working as intended.
  - Old flags remain only in historical records (`proofs.md`, `verification.md`, `t9-decision.md`), which are not Build or Run lines.
  - 33 of the 34 files whose Build line runs `cargo build -p piperine-lang` were rewritten. The one missed is `retire-vams-frontend/spec.md`: see R3-2.

#### R2-3: run time only

CC-12 AC 6 (`spec.md:157`) and C28 (`tasks.md:3936`) ask for run time only, quoting the user. C23 (`tasks.md:3915`) says "run time", and so do T152's Done-when (`tasks.md:3768`) and the Settled line. A grep of spec, design and tasks for `build time`, `build+run`, `build and run`, `CPU`, `timings` and `1 561` finds no build-time ask left. **Closed.**

#### Round 3 findings

| # | Severity | Finding | Evidence / repro | Fix | Closed |
| --- | --- | --- | --- | --- | --- |
| R3-1 | Low | **`rev` in the glossary hides two other meanings.** The row's own meaning is "reversed order, Appendix H's `rev`". It also clears `diode_rev` (reverse bias) in `crates/piperine-parity/tests/parity_dc.rs:59` and `tests/scenarios.rs:490`. It also clears `GitRef::Rev` (revision) in `crates/piperine-project/src/manifest.rs:91`, `git.rs::branch_tag_and_rev_select_their_commit` and `manifest.rs::a_rev_is_a_commit_id_of_seven_to_forty_hex_digits`. "Revision" is Cargo's own `rev` key, so the last three could be argued as domain spelling. `diode_rev` is a plain abbreviation of "reverse". | `git diff 2f8fa92b8 0c52e420d -- crates/piperine-repository-guards/allowances \| grep -E '::(diode_rev\|Rev)\b'` | Keep `rev`, but restore the `diode_rev` rows as allowance rows. If the revision meaning stays, add it to the row's description. | |
| R3-2 | Low | **The ledger and the repointer read only `{tasks,checks}*.md`.** `retire-vams-frontend` skipped its Tasks phase, so it keeps `## Checks` in `spec.md`. Its Build line (`spec.md:62`, `cargo build -p piperine-lang`), its `Run msl` (`:63`) and its lone proofs (`:66` to `:78`) are therefore never checked or rewritten. The repoint run above left that file unchanged. After T139, these lines will dangle with no guard noticing, and T155's `check_proofs.py retire-vams-frontend` will fail. That contradicts C27 ("every proof of every feature"). | `grep -lE '^\*\*(Build\|Run [a-z]+)\*\*:' .specs/features/*/*.md \| grep -vE '/(tasks\|checks)[^/]*\.md$'` | Have `FeatureFile::read_all` also read the `## Checks` section of a `spec.md`. That is where the skill puts checks when the Tasks phase is skipped. | |

### Phase 1, round 4

**Verdict**: FAIL (one Medium and one Low finding). R3-1 and R3-2 are closed, and every gate is green. While checking R3-2, I found that the ledger never checks a lone `Proof:` command. That gap was present in all three earlier rounds.
**Head**: bd129208c (fixes 31585186a R3-1 and bd129208c R3-2)
**Verifier**: the same independent sub-agent as before; it authored none of the fixes.

#### Gates at bd129208c

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | all pass: lib 39, boundaries 26, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 24, worklists 4 |

#### R3-1: the third column of the glossary (closed)

- **`diode_rev` is a finding again.** `allowances/piperine-parity/undeclared_words.tsv` has `parity_dc.rs::diode_rev 1`, and `allowances/piperine/undeclared_words.tsv` has `tests/scenarios.rs::diode_rev 1`.
- **`GitRef::Rev` stays accepted.** No allowance row names `Rev`, `rev_select` or `a_rev_is`. The description of the `rev` row now names the git-revision meaning.
- **The column cannot hide an abbreviation.** `NamingRules::is_made_of_words` returns `false` when `means_otherwise_in` matches, so the column only takes acceptance away. It cannot accept a name that the dictionary and glossary would reject. A row listed there by mistake shows up as an unlisted violation, and the ratchet catches it.
- **The unit test passes.** `a_name_in_which_a_term_means_something_else_fails` passes.
- **`meanings` is a fair addition to the dictionary.** It is an English word, the plural of the dictionary's own `meaning`. The new field `other_meanings` needs it.
- **Parsing does not fail loud.** This is finding R4-2.

#### R3-2: the `## Checks` section of a `spec.md` (closed)

`retire-vams-frontend` is the only feature folder with no `tasks*.md` or `checks*.md` and a `## Checks` in its `spec.md`.

**Repointer on a scratch run.** I ran `repoint` with `rename-crate piperine-lang piperine-language`, then `git checkout -- .specs examples`.

- In `spec.md` it changed only lines 62, 63 and 72: the Build line, `Run msl` and C3's proof.
- Lines 7 to 47 mention `piperine-lang` and `cargo build -p piperine-lang` (AC 3 at :45), and all of them sit outside the section. None changed.
- Across the tree, the run changed 37 files and 263 lines.

**Ledger.** `a_spec_is_read_only_inside_its_checks_section` proves the bounds: `Run early` before the section and `Run late` after it are not read. On the real tree, the earlier repoint run shows that the section's Build and Run lines are now read and rewritten.

**Point 3: the `cd crates/piperine-lang` proofs.** The proofs of C1, C2 and C5 (`spec.md:66,69,78`) `cd` into a path that `rename-crate` does not rewrite and the ledger does not check.

- T139's Done-when covers them: "`grep -rw piperine-lang` … find nothing outside `proofs*.md` and `retired.tsv`". T138 has the same line for `piperine-interp`.
- So T139 cannot close while these paths remain. That is not a guard, but the task text closes the gap for this rename. I do not count it as a finding.
- The general blindness to lone proofs is R4-1.

#### Round 4 findings

| # | Severity | Finding | Evidence / repro | Fix | Closed |
| --- | --- | --- | --- | --- | --- |
| R4-1 | Medium | **The ledger never checks a lone `Proof:` command.** `ProofLedger::dangling_proofs` checks `Run` lines, `Build` commands and run-proof rows. It never calls `FeatureFile::lone_proofs()`, whose only caller is a unit test. T4 says the ledger reads every "lone `Proof:` command", and C27 says "every proof of every feature … names a test that exists". The guard holds neither for the 35 lone proofs that run `cargo test`. One kind it misses is the `o=$(cargo test …)` form at `solver-abi-integration/tasks.md:751,754,769` and `retire-vams-frontend/spec.md:75`. When B2 and B11 merge the targets these proofs name, nothing will fail. Neither will `move`, which handles only commands that start with `cargo test`. | Throwaway edits, each reverted: `solver-restructure/tasks.md:709` changed to `` Proof: `cargo test -p piperine-solver --test zzqx_gone` `` gives `proof_ledger` 4 passed. `solver-abi-integration/tasks.md:754` changed to `--test zzqx_gone` gives 4 passed, with or without a space after `$(`. | In `dangling_proofs`, run `command_problem` over each lone proof's command, recording the subject as the check id. List the lines that dangle at the base as allowance rows. Have `move` rewrite a `cargo test` that is not at the start of a command, and give it a unit test. | |
| R4-2 | Low | **`Glossary::parse` does not fail loud.** A row without a tab turns its whole text into one term. A fourth column is ignored. A third-column name that no declared name matches is kept without a word. For example, once `diode_rev` is renamed, its entry lingers. `Glossary::read` also treats a missing file as empty, although the flood of findings would make that loud anyway. `Allowance::parse` panics on a malformed row. The glossary, which decides acceptance, does not. | `naming_rules.rs:27-32` | Panic, with the file and line, on a row that is not 2 or 3 tab-separated cells. Have `every_declared_name_is_words_or_glossary` fail on a third-column name that no scanned item declares. | |

### Phase 1, round 5

**Verdict**: FAIL on one Low finding. R4-1 and R4-2 are closed, and every gate is green.
**Head**: d2d6ba465 (fixes 27a2f652d R4-1 and d2d6ba465 R4-2)
**Verifier**: the same independent sub-agent as before; it authored none of the fixes.

#### Gates at d2d6ba465

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | all pass: lib 45, boundaries 26, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 24, worklists 4 |
| `cargo test --no-fail-fast -p piperine-lang` | 83 targets, 1 577 passed, 0 failed |

#### R4-1: lone proofs (closed)

Each throwaway edit below was reverted, and the tree is clean.

| Edit | Result |
| --- | --- |
| `solver-restructure/tasks.md:709` to `` `cargo test -p piperine-solver --test zzqx_gone` `` | fails: `solver-restructure	C2	no test target piperine-solver/zzqx_gone` |
| `solver-abi-integration/tasks.md:754` `o=$(cargo test … --test zzqx_gone` | fails: `solver-abi-integration	C22	no test target piperine-solver/zzqx_gone` |
| the same line with `o=$( cargo test` (a space after `$(`) | fails, with the same row |
| `root-e2e/tasks.md:1166` `--test 'zzqx_*'` | fails: `root-e2e	C16	no test target piperine-parity/zzqx_*` |
| `root-e2e/tasks.md:1166` `--test 'parity_zz?'` | fails |

**The glob cannot keep a dangling proof alive.** `names_target` is an anchored match: `*` matches any run of characters, `?` matches one character, and the whole name must match. A pattern that matches no target fails exactly like a missing name. This follows cargo, which accepts Unix glob patterns for `--test` and refuses a pattern that matches nothing.

**The two new allowance rows are honest.**
- `code-clarity C12	no test target piperine-parity/parity` is the target that T88 creates ("the twelve `parity_*` into `parity`"; its Done-when runs `cargo test -p piperine-parity --test parity`).
- `code-clarity C13	no test target piperine/book` is the target that T89 creates ("The Book is one target").
- Neither target exists today (`crates/piperine-parity/tests/parity.rs` and `tests/book.rs` are absent). These are forward proofs of this feature, the same kind as the 37 `code-clarity` rows already there.

**Redirections.** `2>&1` now ends a command's arguments, so `move` no longer reads it as a test filter. The unit test `a_redirection_is_no_test_filter` covers it.

#### R4-2: glossary parsing (closed)

- A throwaway row `zzq the bad row`, with no tab, makes `every_declared_name_is_words_or_glossary` panic with ``data/glossary.tsv:112: `zzq the bad row` is not `term<TAB>meaning[<TAB>names]` ``.
- A throwaway third-column name `zzqx_renamed`, which no item declares, makes the same test fail and print `zzqx_renamed`.
- I reverted both edits.
- The unit tests cover a row with no tab, a row of four cells, and an undeclared third-column name.
- `shell`, `redirection`, `tab` and `third` are plain English words.

#### The two points left to the verifier

1. **Test names inside a lone proof's `for t in …` loop.** The coordinator's reading does not hold for the proofs in the tree. Those loops use no cargo filter. They grep the printed result line:
   - `solver-abi-integration/tasks.md:751,754,769` run `printf '%s' "$o" | grep -q "test $t ... ok"`;
   - `:769` also greps `grep -c "test its_devices_pass_the_partials_verifier ... ok"` and `grep -l 'fn its_devices_pass_the_partials_verifier' crates/piperine-solver/tests/*.rs`.

   Once B2 moves a target into a `mod`, cargo prints `test <module>::<name> ... ok`. The grep `"test <name> ... ok"` no longer matches, because the substring after `test ` is now `<module>::`. `move` rewrites the `--test` in the substitution, but not the loop's grep text or the `tests/*.rs` path. So a plain merge, not only a retire, breaks these proofs. The ledger does not read the loop names, so nothing fails before T155, whose `check_proofs.py` run will fail on them loudly. This is warranted as **R5-1, Low**. It is three proofs in one feature, and T155 catches it, but the repointer exists to keep proofs true through a move.
2. **`move` when the `--test` value carries the closing `)`.** For `x=$( cargo test -p a --test old)`, the `module::` filter would land after `merged)`, outside the substitution. No proof in the tree has this form today: the four substitution proofs end their argument list with `2>&1)`. **A note, not a finding.** Add a unit test if T33 meets that form.

#### Round 5 findings

| # | Severity | Finding | Evidence / repro | Fix | Closed |
| --- | --- | --- | --- | --- | --- |
| R5-1 | Low | **The result-line greps of lone proofs are neither repointed nor checked.** `move` rewrites the `cargo test` inside a proof but not the proof's own `grep "test $t ... ok"` lines or its `tests/*.rs` path. After a merge they look for `test <name> ... ok` while cargo prints `test <module>::<name> ... ok`, and the ledger does not read them. | `solver-abi-integration/tasks.md:751,754,769`. Repro: move `piperine-solver/protocol_crossings` into a merged target; `:754` then prints `no pass line for a_cap_watch_bounds_the_next_step`. | Two options. (a) Rewrite those three proofs as run proofs (`Proof: run <name> \| test <t> ... ok`), which `check_proofs.py` matches word by word, so a module prefix is tolerated and the ledger checks each name. (b) Have `move` also rewrite `"test $t ... ok"` to `"test <module>::$t ... ok"` and `tests/*.rs` paths. (a) is the simpler. | |

### Phase 1, round 6

**Verdict**: PASS
**Head**: 09983f4c3 (fixes 2b84ff729 R5-1 and 09983f4c3 the `move` placement)
**Verifier**: the same independent sub-agent as before; it authored none of the fixes.

#### Gates at 09983f4c3

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | all pass: lib 45, boundaries 26, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 24, worklists 4 |

#### R5-1: solver-abi-integration proofs (closed)

- **C21.** Before, one lone proof ran `cargo test` over `abi_dc`, `abi_tran`, `abi_ac`, `abi_noise` and `limiting_report`, then grepped for 7 exact pass lines. Now `**Run drivers**` runs the same five targets, and there are 7 run-proof rows with the same 7 names. The claim is the same. The ledger now checks every name, and `check_proofs.py` matches word by word, so a `module::` prefix is tolerated.
- **C22.** It is the same change for `protocol_crossings`, through `**Run crossings**` and two rows.
- **C27.** Before, the three named tests were grepped from `cargo test -p piperine-solver`. A count required "pass lines of `its_devices_pass_the_partials_verifier`" to equal "files under `tests/*.rs` declaring it", with that count above 20. Now:
  - the three tests, plus `its_devices_pass_the_partials_verifier`, are run rows under `**Run solver**`;
  - the count proof matches `^test ([A-Za-z0-9_]+::)*its_devices_pass_the_partials_verifier \.\.\. ok$`;
  - it compares that with `grep -rhow --include='*.rs' 'fn its_devices_pass_the_partials_verifier' crates/piperine-solver/tests`, which counts declarations, recursively;
  - it keeps `m > 20`.

  Counting declarations instead of files is at least as strict, because a second declaration in one file must also pass. The old and new `m` are both 27.
- **Survives a move.** I prefixed every `its_devices…` line of a saved `cargo test -p piperine-solver` output with `merged::inner::`, and the count stayed 27. The recursive grep reads `tests/<folder>/*.rs`, so a folder move does not change it either.
- **Run once at the head, and both pass.**
  - `cargo test -p piperine-solver --test abi_dc --test abi_tran --test abi_ac --test abi_noise --test limiting_report` exits 0, and all 7 names print `ok`.
  - `cargo test -p piperine-solver --test protocol_crossings` exits 0, and both names print `ok`.
  - The C27 lone proof, run as written, exits 0, with n = m = 27.
- **The ledger fails on a dangling row.** I made two throwaway edits and reverted both, and the tree is clean.
  - `Proof: run crossings | test zzqx_cap_gone ... ok` fails with `solver-abi-integration	C22	run crossings names no test zzqx_cap_gone`.
  - `**Run drivers**` with `--test zzqx_abi` fails with `solver-abi-integration	Run drivers	no test target piperine-solver/zzqx_abi`.

#### `move` inside a substitution (closed)

The unit test `a_cargo_test_inside_a_substitution_is_read_and_moved` asserts both cases:

- `x=$( cargo test -p a --test old)` becomes `x=$( cargo test -p b --test merged old::)`;
- `x=$(cargo test -p a --test old inner);` becomes `x=$(cargo test -p a --test merged old::inner);`.

In both, the filter stays inside the `)`, and the trailing `;` is kept.

#### Remaining note: test names in lone proofs

I scanned every lone `Proof:` of every `tasks*.md`, `checks*.md` and `spec.md` `## Checks` section. I looked for `for t in`, `test $t`, a grep of `"test <name>`, or `... ok`. Two lines remain, and neither carries the R5-1 risk:

- `solver-abi-integration/tasks.md:723` (C11) greps `differential.txt`. That is a frozen record of the run T10 took; its target was deleted in T22. It is not live cargo output, so no move can change it.
- `msl-pom/tasks.md:1315` greps `test result: ok. [1-9][0-9]+ passed` of a doc-test run. That is a count, and no name is involved.

`retire-vams-frontend/spec.md:75` sums `passed` counts and requires 49. That is also count-only, and a merge keeps the count.

#### Round 6 findings

None. I probed the following, and every check held:

- the equivalence of the 3 rewritten proofs;
- the 3 proofs, run at the head;
- a simulated module and folder move against the C27 count;
- 2 dangling-row edits;
- the `)` placement;
- a tree-wide scan for name-grepping lone proofs.

Phase 1 (T1 to T8) is verified. Every round 1 to round 5 finding is closed by the commits named in the rounds above.

### Phase 2 (B1 Lean tests I, T9 to T14)

**Verdict**: FAIL (one Medium finding, five Low)
**Head**: 8203b71af on `feature/code-clarity-p2`, base 4742ea9c5
**Verifier**: independent sub-agent (Opus; author != verifier). No `proofs.md` exists yet, because `check_proofs.py` runs after T155. This round reran the phase gates itself.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | lib 45, boundaries 19, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 30, worklists 4: all pass |
| `cargo test -p piperine-solver` | 370 passed, 0 failed |
| `cargo test -p piperine-cli` | 144 passed, 0 failed |
| `cargo test -p piperine-lang` | 1 433 passed, 0 failed |
| CC-09: `git diff 4742ea9c5..HEAD` over `crates/piperine-parity`, `crates/piperine-transpile`, `tests/`, `docs/`, `examples/`, the IR goldens and `contract.rs` | empty |

#### Checks

| Check | Test | Holds |
| --- | --- | --- |
| T9: no test is named for a retired crate, PHDL or the Verilog-AMS front end | a name scan of every `#[test]` for `phdl`, `vams`, `verilog`, `lang_server` | no, on the letter: `workspace_shape.rs:147` `examples_hold_no_vams_or_python` remains (finding P2-3). `removed_surface.rs` is gone, and so are the 7 `workspace_shape` rows and the 3 hygiene tests with their helpers |
| T9, T10, T11: `every_retired_check_is_recorded` and the ledger | `proof_ledger::*` (4 pass) | yes. Each of the 236 `#[test]` names that left `removed_surface.rs`, `workspace_shape.rs`, `suite_hygiene.rs`, `docs.rs` and `spec_text.rs` has a `retire` or `replace` row in `repoints/T9.tsv`, `T10.tsv` or `T11.tsv`; a set difference found none missing |
| Orphan `Run` lines | each `**Run x**:` line deleted from a feature file | yes. 46 deleted lines were all used at the base and have zero uses at the head: every proof that named them was repointed in the same commit. No proof at the head names a missing `Run` line outside the code-clarity prose files |
| T10: moved tests keep their names and assertions | the 9 tests of `suite/repository_records.rs` against their base bodies in `docs.rs` | yes: 8 are byte-equal in their assertions, and 1 differs only by `read` becoming `RepositoryRecords::read`. Four of the nine are sentence pins the task did not ask to keep (finding P2-2) |
| T10: the 56 retired `docs.rs` tests are wording pins | read of `the_buck_spec_holds_the_bench_bounds`, `abi_md_describes_the_unreleased_contract`, `the_book_no_longer_says_settle_is_not_compiled`, `the_scenario_package_states_its_measured_step_count`, `gaps_section_11_holds_no_net_row`, `gaps_rows_carry_no_unknown_control_clause`, `the_per_level_feature_is_recorded_as_dropped`, and the name list | yes. Each asserts `contains` or `!contains` on a document. Five of them read a document that is not a tracking file (the Book, `examples/buck/SPEC.md`, `abi.md`, a `Piperine.toml` comment, a feature spec), but the retire reason calls it one (finding P2-6) |
| T11: `spec_structure` keeps the structural guards with their names | the 5 tests against their base bodies in `spec_text.rs` | yes: the assertions are identical. The 5 tests cover the 4 kinds the task names, plus `b36_rows_carry_a_code_and_a_replacement` (a table-shape check). The `//!` header is present |
| T11: the 144 retired tests are wording pins | a scan of every base body for tests with few `contains` calls and a loop | yes, within the task's wording. Two of the retired tests are scans rather than sentences: `appendix_h_renders_every_code_span`, a backtick lint, and `tran_in_fences_is_the_module`, a token check over every `rust` fence. Neither is among the four kinds the task keeps, so retiring them is in scope; recorded as a note |
| T12, T13: every uncited test has a verdict, and no removed test was the only assertion of its rule | `.specs/features/code-clarity/uncited_tests.tsv` (371 rows) and reads of 30 uncited tests across solver, digital-solver, analog-solver, lang, api, parity, interp and ir | **no**. Every row is `kept: it alone proves that <test name with spaces>; no other test asserts it on the same input`, and both commit bodies say no test asserts the same rule on the same input. That is false for at least 5 rows (finding P2-1) |
| T14: `every_duplicate_of_the_inventory_has_a_verdict` with no open row; `the_parity_oracles_are_not_reduced` | `worklists::*`, `proof_ledger::*` | yes. 58 rows, all `kept: <what differs>`, each with a specific reason. 10 pairs were read side by side (below). Keeping the T2 layer pairs agrees with design.md:282 and T90, which removes the `commits` four later. Two reasons are wrong (finding P2-4) |
| Allowances: rows only deleted, or moved net-zero | `git diff` of `allowances/` | yes: 191 deletions and 3 insertions. The 3 insertions are the `spec_text.rs::{b1_counts_60_constructs, b36_rows_carry_a_code_and_a_replacement, appendix_h_is_in_the_file_map_and_nav}` rows re-keyed to `spec_structure.rs`, each with count 1, net zero. The `docs.rs` word rows of the moved README and ROADMAP tests were deleted rather than moved; in their place `readme` and `roadmap` joined `data/dictionary.txt`. That widens the word check tree-wide by two words, which T124's dictionary review should confirm |

**The 10 Appendix E pairs read.** Each is a different input or a different layer, and the verdict holds for all ten:

- `e0901_there_is_no_println` and `e0404_a_commit_belongs_in_a_reaction`: different Book claims and different sources (a module body against an analog block).
- `an_unknown_top_is_one_diagnostic`: `Types::check`, which asserts P0003 and the std-module case, against `Elaborator::run`.
- `m_and_dtemp_are_ordinary_names`: E0161 resolution against E0320 binding.
- `abs_has_the_derivative_of_sign`: two `Dual` implementations.
- `the_adc_commits_the_rounded_code_after_tconv`: hand-built IR against source, and the source side is `test = false`.
- `a_simparam_entry_naming_an_option_is_p0010`: the cli flag against the api manifest.
- `a_limited_diode_reaches_the_unlimited_operating_point`: the circuit builder against the plan.
- `the_crate_depends_on_the_abi_crate_only`: each crate's own manifest.
- `divider`: the Q9 twin.

#### P2-1 (Medium): T12 and T13 kept duplicates; the "kept" reasons are generated from the test name

T12's verdict is `kept: <the rule it alone proves>`, given after a test is compared with the others. Each of the 371 rows instead restates its own test name with spaces and appends the same clause. Reading the uncited clusters turned up these tests, which are asserted again by another test on the same input. The survivor holds at least the same assertion:

| Uncited test | Survivor | Why it is a duplicate |
| --- | --- | --- |
| `digital-solver/tests/advance.rs:342` `a_changed_analog_read_net_lands_by_analog_read_changed` | `advance.rs:471` `a_commit_that_changes_a_carrier_the_analog_side_reads_lands_in_both_rules` (cited: transient-performance C7) | The same inverter design, `analog = ["y"]`, `host_commit(a, HIGH, Tick(4))`, `advance(Tick(10))`, and the same `Landing { Tick(4), AnalogReadChanged }`. The survivor loops over both rules, so the Declared rule (`engine_with`'s rule) is included |
| `advance.rs:349` `a_reaction_that_reads_a_continuous_pin_lands_by_continuous_read` | `advance.rs:481` `a_reaction_that_reads_a_continuous_pin_lands_in_both_rules` (cited: C8) | The same sampler design, `fire g @ 4` and `advance(10)`. The uncited test checks the cause only; the survivor checks the tick and the cause under both rules |
| `advance.rs:368` `an_irreversible_reaction_lands_by_irreversible` | `advance.rs:604` `an_irreversible_reaction_lands_in_both_rules` | The same stub design, `fire g @ 4` and `advance(10)`, and the same cause `Irreversible`. The survivor also checks the tick and both rules |
| `digital-solver/tests/queue.rs:192` `a_replace_commit_removes_every_pending_commit_of_its_statement` | `queue.rs:74` `replace_removes_every_pending_commit_of_the_statement` | The same three pushes of statement 0, `(0,0,1,0,5)`, `(0,3,2,0,20)` and the REPLACE `(0,0,9,1,12)`. The survivor adds one commit of another statement and asserts the drained values `[3, 9]`, which implies the uncited test's `len == 1` and `due_at(12) == [9]` |
| `lang/tests/buck_example.rs:80` `the_package_builds_with_no_diagnostics` | `lang/tests/types_buck.rs:94`, inside `the_buck_type_checks_with_no_diagnostic` | The same `examples/buck` graph, loaded the same way (manifest name, then `src/lib.msl`), and the same `design.diagnostics().is_empty()` |

There is also a near-duplicate that should be merged: `advance.rs` `a_finish_at_an_instant_run_ahead_is_final_in_both_rules` repeats `advance_returns_final_at_a_finish` on the same input, both rules included, but without the checkpoint assertion.

Repro: read the line pairs above, or run `cargo test -p piperine-digital-solver --test advance -- lands_by_ lands_in_both_rules`. Both forms pass on the same design.

Fix:

- Remove the five tests with their survivors recorded, as T12 says.
- Re-run the comparison over pairs in the same file that share a fixture call. That is where these five were found; the cross-repository similarity pass missed them.
- Replace the generated reason on the rows that remain with the rule that differs, at least for every uncited test that shares a file with a test of a similar name.

One thing the run-time goal should take into account: these crates run in seconds, so the fix trims lines, not test time. The suite's run time is in the compiled-backend crates and the compile cache (findings §3.2), and B2 and B11 handle those.

#### P2-2 (Low): T10 kept four sentence pins outside its keep-list

T10 says to keep `gaps_section_10_lists_exactly_the_owned_codes`, `the_roadmap_is_forward_looking` and the buck README's command lines. It also kept these, which P1 names as the kind to remove:

- `the_instructions_name_the_integrated_gate_and_the_buck_on_demand` (`repository_records.rs:58`, CLAUDE.md `contains`);
- `the_instruction_files_say_the_host_crates_build` (`:84`, a CLAUDE.md table-row sentence);
- `the_buck_readme_points_at_the_scenarios` (`:69`), which has three `!contains` absence pins on stale README sentences.

The two `generics/checks.md` guards are structural (phase completeness, unique ids), and keeping them is right. In addition, `:98` still says delivery history is "held by the `state_records_*` tests above", and those tests are retired.

Fix: retire the three pins with their proofs, or record why each is structural, and correct the comment.

#### P2-3 (Low): T9's Done-when, "no test is named for the Verilog-AMS front end", fails on one test

`crates/piperine-repository-guards/tests/boundaries/workspace_shape.rs:147` `examples_hold_no_vams_or_python` guards against `.vams` and `.py` files returning under `examples/`.

Fix: retire it, or rename it to the present rule, for example `examples_hold_only_msl_packages`. Renaming needs repointing.

#### P2-4 (Low): two kinds of T14 reason are wrong

- The 8 T2 layer pairs, `an_unchanged_commit_fires_nothing` (`duplicate_tests.tsv:14`) among them, are labelled "parity oracle (Q9)". Q9 is the `parity_*` against `tests/scenarios.rs` question. These pairs are kept because design.md:282 and T90 defer the layer deduplication.
- `the_adc_commits_the_rounded_code_after_tconv` and `the_comparator_trips_at_its_thresholds` (`:41`) say the parity definition is "over the MSL source". In fact `boundary.rs` is the hand-built IR side, and the source side `buck_boundary.rs` is `test = false`.

Fix: cite T90 or §3.3 T2 in the reason, and state which side is which.

#### P2-5 (Low): T12's verdicts landed in T11's commit, outside the guarded worklist

`uncited_tests.tsv` arrived in 980f640e0 (T11), and c2a1b0ef2 (T12) changes only `tasks.md`; the commit body admits the staging mistake. T12 and T13 name `worklists/duplicate_tests.tsv` as **Where**, but the verdicts sit in `.specs/features/code-clarity/uncited_tests.tsv`, which no guard reads. "Every uncited test has a verdict" is therefore not mechanically held. The coordinator chose the file. The cost is that a later task can remove or rename a test without the table noticing.

Fix: none required if the coordinator accepts it. Otherwise, make the `worklists` guard read the file.

#### P2-6 (Low): the T10 retire reason misnames five documents as tracking files

`repoints/T10.tsv:31` (`the_buck_spec_holds_the_bench_bounds`, `examples/buck/SPEC.md`), `:33` (`the_book_no_longer_says_settle_is_not_compiled`, the Book), `abi_md_describes_the_unreleased_contract` (`abi.md`), `the_scenario_package_states_its_measured_step_count` and `the_per_level_feature_is_recorded_as_dropped` all read "a pin on a sentence of a tracking file". They are wording pins, so retiring them is right, but the documents they read are not tracking files, and these reasons are copied into the closed features' checks.

Fix: say "a pin on a sentence of <the file>".

#### Phase 2 findings

| Finding | Severity | Evidence | Fix | Closed |
| --- | --- | --- | --- | --- |
| P2-1 uncited duplicates kept; generated reasons | Medium | `advance.rs:342,349,368`, `queue.rs:192`, `buck_example.rs:80` | remove the five with their survivors; re-scan same-file pairs; give the rule that differs | |
| P2-2 sentence pins kept by T10 | Low | `repository_records.rs:58,69,84,98` | retire them or justify each; fix the comment | |
| P2-3 a test named for the VAMS front end | Low | `workspace_shape.rs:147` | retire or rename | |
| P2-4 Q9 mislabel, ADC pair inverted | Low | `duplicate_tests.tsv:14,41` | cite T90 or §3.3 T2; name the sides | |
| P2-5 T12 file in T11's commit, unguarded | Low | 980f640e0, c2a1b0ef2 | accept, or guard the file | |
| P2-6 "tracking file" reason on non-tracking documents | Low | `repoints/T10.tsv:31,33` | name the file | |

### Phase 2 round 2

**Verdict**: FAIL (one Medium finding, four Low)
**Head**: 39295ddfc (the fix of round 1, on top of 6375cebe5)
**Verifier**: independent sub-agent (Opus; author != verifier). This round reran the gates itself.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | lib 45, boundaries 19, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 27, worklists 5: all pass |
| `cargo test -p piperine-digital-solver` | 161 passed, 0 failed |
| `cargo test -p piperine-lang` | 1 432 passed, 0 failed (round 1 had 1 433; `the_package_builds_with_no_diagnostics` left) |

#### Round 1 findings

| Finding | Status at 39295ddfc |
| --- | --- |
| P2-1 | **Closed.** The 5 duplicates are gone, each with a `retire` row naming its survivor (`repoints/T12.tsv`, `T13.tsv`). The finish pair is merged: `a_finish_at_an_instant_run_ahead_is_final_in_both_rules` now takes `before = d.checkpoint()` per rule and asserts `d.checkpoint() == before` after `Final(Tick(6))`, so it holds both assertions of `advance_returns_final_at_a_finish` under both rules, and a `replace` row moves that test's proofs. The `RemovedUnknownForms` successor row (`suite_hygiene.rs:1069`) now names `replace_removes_every_pending_commit_of_the_statement`. Ten more uncited tests found no further duplicate (detail below). The rewritten reasons are acceptable with two wrong rows (R2-3) |
| P2-2 | Three pins retired with reasons that name the file. `the_buck_readme_says_how_to_run_it` is half wording pin (R2-4) |
| P2-3 | Renamed to `examples_hold_only_package_sources` with a `replace` row, but the repointed proof is broken (R2-1) |
| P2-4 | **Closed.** The 8 layer pairs cite design.md:282 and T90. The ADC and comparator pairs name the hand-built-IR side (`boundary.rs`) and the on-demand source side (`buck_boundary.rs`, `test = false`). `traces_are_recorded_only_for_a_named_stream` states the two inputs |
| P2-5 | Guard added. It fails on an unlisted test, a stale row and a repeated row, but passes any verdict text (R2-2) |
| P2-6 | **Closed.** `T10.tsv:21,22,31,33,39` name the document each test read (abi.md, `examples/buck/SPEC.md`, the Book, the `Piperine.toml` comment, the per-level spec) |

**Ten more uncited tests checked** (none is a duplicate):

- `probe_selection` `…_requested_state_observable` and `…_var_observable`: they request different observables.
- `param_text.rs` `an_integer_above_2_pow_53_is_read_exactly` against `session.rs` `…_is_set_exactly`: the parser alone, against the session plus `describe`.
- `types_structure` `a_parent_may_drive_a_childs_pub_resolved_signal` against `source_nets` `a_parent_drives_…`: a type check against a run, giving 121.
- `integration.rs` `the_jump_estimate_is_zero…` against `the_state_estimate_is_zero…`: `jump_lte` against `state_lte`.
- `failure_rules` `section_12_unresolvable_noise_reference_node…` against `…output_node…`: different fields.
- `ir/operators` delay against noise read: different operators.
- `usage.rs` `help_lists_exactly_the_eight_commands`: this one is the strongest of its group. The cited Book test `help_lists_the_commands_and_version_prints_the_version` asserts only `len() == 8` plus the version, which `version_prints_the_workspace_version` already asserts. So the weaker test is the cited one. It is out of T13's scope (it is cited and needs repointing) and is noted here for B11.

**Throwaway edits for the P2-5 guard.** Each edit was reverted with `git checkout`, and the tree is clean.

- A planted `#[test] fn zzqx_planted_uncited_check` in `piperine-plan/tests/nan_param.rs` fails the guard: "unnamed tests with no row".
- A row for a test that does not exist fails it: "rows whose test is gone".
- A duplicated first row fails it: "rows that stand more than once".
- The first `piperine-abi` row's verdict replaced by `TODO`, or by an empty cell, passes the guard (R2-2).

**Code rules (`src/unnamed_tests.rs`).** There is no free function: one unit type, `UnnamedTests`, with methods. The names are full words. Every item has a `///`, including both `const`s, and so does the module's `//!`.

#### R2-1 (Medium): the repointed proof of solver-restructure C11 can no longer match

`.specs/features/solver-restructure/tasks.md:737` now reads:

`Proof: run boundaries | test workspace_shape::workspace_shape::examples_hold_only_package_sources ... ok`

The module segment is doubled. Cargo prints `test workspace_shape::examples_hold_only_package_sources ... ok`; this was checked by running `cargo test -p piperine-repository-guards --test boundaries`. `check_proofs.py` will therefore find no such line, and C11 loses its proof at T155.

`proof_ledger` cannot see the mistake. `proof_ledger.rs:156` (`test.rsplit("::").next()`) and `repoint.rs:37` compare only the last segment of a test path.

Repro: `grep -n examples_hold_only .specs/features/solver-restructure/tasks.md`.

Fix:

1. Correct the line.
2. Find out whether the `repoint` binary or a hand edit doubled the prefix. If it was the binary, fix `repoint` for a rename inside a module, and add a unit test for it.
3. Consider having the ledger compare the full module path a proof names with the module the test lives in.

#### R2-2 (Low): the unnamed-tests guard accepts any verdict and leaves out two crates on a rule that does not exist

`UnnamedTests::verdict_rows` (`unnamed_tests.rs:90`) keys on the first three cells and never reads the fourth. A row whose verdict is empty or `TODO` passes. The guard proves only that the rows and the inventory match one to one; it does not prove that every test has a verdict. Fix: refuse a row whose fourth cell does not start with `kept: `.

`JUDGED_CRATES` (`:10-27`) leaves out `piperine-numbers` and `piperine-project`, "the two that CC-12 AC 2 leaves out". CC-12 AC 2 (spec.md:153) leaves out no crate. Both crates have no uncited test today (22 and 53 tests, all cited), so including them costs no row. Excluding them means a future uncited test there escapes the guard. Fix: include both, or invert the list to exclude only the guards crate. Either way, correct the comment.

The header of `uncited_tests.tsv` (line 2) also names the guard `every_uncited_test_has_exactly_one_verdict`; the test is `every_unnamed_test_has_exactly_one_verdict`.

#### R2-3 (Low): the generated reasons are mostly specific, but two rows are wrong

The 366 rows have the form "asserts <comment or first assertion>; its nearest test in the file, <name>, asserts <…>". In a sample of 15 rows, 13 state what the test proves in a way that differs visibly from its neighbour. That meets T12's `kept: <the rule it alone proves>`; it is generated rather than judged per row, but the text comes from the test itself. 98 rows fall back to the raw text of an assertion, and 147 are cut off with `…`.

These rows are wrong:

- `section_12_unresolvable_noise_reference_node_is_an_analysis_error` reads "asserts its run to completion without an error". The test (`failure_rules.rs:186-200`) asserts that the analysis fails with a `Noise` error naming "reference node". Its nearest test gets the same text, so the row states no difference.
- `a_std_file_sees_another_namespace_through_the_prelude` gives the identical text for itself and its neighbour `bit_rise_resolves_into_std_values`.
- Weaker, from the sample: `a_commit_reaches_the_owner`'s neighbour text, "asserts 'functions, 3'", says nothing.

Fix: write these rows by hand, and scan for rows whose two halves are equal.

#### R2-4 (Low): `the_buck_readme_says_how_to_run_it` is half a wording pin

T10 keeps "the buck README's command lines". The command-line assertions of `repository_records.rs:19` are in scope: `piperine run startup`, `piperine test`, `--print-step 1e-8 --csv`, `--plot`. Its other assertions are the same kind of pin as `the_buck_readme_points_at_the_scenarios`, which this round retired with the reason "three of them absences":

- two sentence pins: "prints the whole start" and "No such host exists yet";
- six `!contains` pins on stale sentences: "from = 599e-6", "last microsecond", "two-row table", and three on "no host API…" / "no testbench".

Fix: keep the command-line assertions and retire the sentence and absence pins, recording the narrowing in `retired.tsv`. Or retire the whole test, as was done for its sibling.

#### Round 2 findings

| Finding | Severity | Evidence | Fix | Closed |
| --- | --- | --- | --- | --- |
| R2-1 doubled module in a repointed proof | Medium | `solver-restructure/tasks.md:737`; `proof_ledger.rs:156` | correct the line; fix `repoint` if it is the cause; make the ledger compare the module | |
| R2-2 the guard accepts any verdict; two crates left out | Low | `unnamed_tests.rs:10-27,90`; `uncited_tests.tsv:2` | require `kept: `; include numbers and project; fix the guard name | |
| R2-3 two wrong generated reasons | Low | `uncited_tests.tsv` rows `section_12_unresolvable_noise_reference_node…`, `a_std_file_sees_another_namespace…` | rewrite them by hand; scan for equal halves | |
| R2-4 README sentence and absence pins kept | Low | `repository_records.rs:19-36` | narrow to the command lines, or retire | |

### Phase 2 round 3

**Verdict**: PASS
**Head**: acf28ab8e. Four fix commits sit on 21bad1466: 3e504144c (R2-1), dbda0d62b (R2-2), 1f98685e5 (R2-3), acf28ab8e (R2-4).
**Verifier**: independent sub-agent (Opus; author != verifier; the fixer was another Opus agent). The gates were rerun at the head.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | lib 49, boundaries 19, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 27, worklists 5: all pass |
| `cargo test -p piperine-digital-solver` | 161 passed, 0 failed |
| `cargo test -p piperine-lang` | 1 432 passed, 0 failed |

#### Round 2 findings

| Finding | Status | Evidence |
| --- | --- | --- |
| R2-1 | **Closed** (3e504144c) | See "R2-1" below |
| R2-2 | **Closed** (dbda0d62b) | See "R2-2" below |
| R2-3 | **Closed** (1f98685e5) | See "R2-3" below |
| R2-4 | **Closed** (acf28ab8e) | See "R2-4" below |

**R2-1.**

- C11 now reads `test workspace_shape::examples_hold_only_package_sources ... ok`.
- `repoint` replaces the whole written path. The unit test `a_replace_inside_a_module_writes_the_module_once` shows that the module is written once.
- The ledger builds each test's cargo path. `SourceTree::modules_reached_from` gives the module path from the target root. `TestTargets::test_paths` adds each test's inline `mod` scope.
- `TestTarget::path_names` accepts the full path or a `::`-suffix of it, and nothing else.

Throwaway edits, reverted with `git checkout`; the tree is clean:

| Edit | Result |
| --- | --- |
| C11 with `crate_boundaries::` as its module | fails, "names no test crate_boundaries::…" |
| C11 with `workspace_shape::workspace_shape::` (the round-2 bug) | fails |
| C11 with the bare name | passes |
| host-ii C1, a unit test, rewritten from `request::tests::…` to `recorder::tests::…` | fails |

Unit-test roots come from `lib.rs`, `main.rs` and `src/bin/*`. The 215 module-path proofs at the head pass, `clilib`'s `cli::tests::…` and `apilib`'s `request::tests::…` among them. `a_test_path_follows_the_module_declarations_from_the_root` covers a file module, an inline `mod tests` and a `mod inline { mod deep; }`.

There are 209 `proof_ledger.tsv` rows before and after. With the leading module path removed, the old and new sets are identical. Only the 12 rows whose proof writes a path (`rt::…`, `recorder::tests::…`, `verdict::tests::…`, `plot::tests::…`) changed spelling. No dangling proof was added and none was hidden.

**R2-2.**

- `UnnamedTests::is_judged` requires `kept: ` followed by a non-empty rule that is not `-` and not `TODO`. Its unit test covers 8 cases that are not judged.
- A throwaway `TODO` verdict fails `every_unnamed_test_has_exactly_one_verdict` with "rows whose verdict is not `kept: <rule>`". It was reverted.
- `JUDGED_CRATES` now holds `piperine-numbers` and `piperine-project`. Neither has an uncited test today, so the inventory gains no row.
- The file header names the guard correctly.

**R2-3.**

- 366 rows; none has equal halves, and 1 contains a `…`.
- `section_12_unresolvable_noise_reference_node_is_an_analysis_error` and `a_std_file_sees_another_namespace_through_the_prelude` were rewritten by hand.

I sampled 15 rows (seed 7). 12 state the rule and a visible difference from the neighbour; examples are the two `emit!` positions of `msl_errors`, `edge_gnd_name_routes_to_ground` against `ac3_node_is_idempotent`, the `Logic<4>` pattern against the enum names, and `a_type_that_contains_itself_is_refused`. Two are thin but true:

- `test_setup_error_propagates`, "asserts 'result.is_err()'";
- `analytic_and_fallback_paths_coexist…`, "asserts Engine attribution (DVG-07)".

One is wrong. `reset_clears_stamps_without_reallocating` reads "asserts Stamp a matrix entry and an RHS entry", which is the setup comment at `faer.rs:236`, not what the test checks.

A scan for setup-style openings found two more of the same kind: `a_derivative_chains_through_a_discrete_function` ("asserts Run the instant at t = 0 by hand…") and the DVG-07 row above.

The 123 halves that quote an assertion verbatim do meet T12's `kept: <the rule it alone proves>`. The quote is the exact value the test fixes, such as `TrBdf2::jump_lte(..) < 1e-9` against the neighbour's `state_lte`, or the SP-05 messages "a port on ground" against "a port on a node not in the circuit". That is more precise than a paraphrase.

Verdict on R2-3: closed. The three setup-comment rows are a bookkeeping imprecision in a `.specs` record that no proof reads. They do not change which test is kept, or whether a duplicate exists. They are noted, not opened as a finding:

- `reset_clears_stamps_without_reallocating`;
- `a_derivative_chains_through_a_discrete_function`;
- `analytic_and_fallback_paths_coexist_and_the_fallback_is_named`.

The coordinator may rewrite them by hand in any later commit.

**R2-4.**

- `the_buck_readme_says_how_to_run_it` now asserts only the four command lines: `piperine run startup`, `piperine test`, `--print-step 1e-8 --csv` and `--plot`. This is T10's keep-list, "the buck README's command lines".

On the claims:

- **msl-cli C157** reads "names `piperine run startup` and no longer says nothing executes". The first half is still proved exactly. The second half's absence pin is gone, and the annotation says so.
- **long-run C58** reads "describes the whole-start run". `--print-step 1e-8 --csv` with `--plot` is the whole-start run's invocation, so the proof still falsifies the claim's checkable core: drop those flags from the README and the test fails.

The annotation "(narrowed by code-clarity T10: …)" is the honest record. It matches Q13's decision that a prose pin's criterion loses its prose proof with a note naming code-clarity. Retiring C58 would discard a proof that still holds part of the claim. I judge the annotation right. The only gap is that no guard reads "narrowed", as `every_retired_check_is_recorded` reads "retired". That is acceptable for two rows.

**Code rules** (`test_targets.rs`, `source_tree.rs`, `unnamed_tests.rs`, `repoint.rs`):

- no free function;
- full words;
- a `///` on every new field and method (`paths`, `unit_paths`, `path_names`, `holds_path`, `test_paths`, `modules_reached_from`, `is_judged`, `rows_without_a_verdict`);
- no `#[allow]`;
- the new unit tests are in `mod tests` blocks.

#### Round 3 findings

None. I probed:

- wrong, doubled and bare module paths in a run proof;
- a wrong module in a unit-test proof;
- a `TODO` verdict;
- the re-spelled allowance rows (the same set modulo the path);
- 15 sampled reasons and a setup-comment scan (three imprecise rows, noted above);
- the narrowed README test against C157 and C58.

Phase 2 (T9 to T14) is verified. The round 1 and round 2 findings are closed by 39295ddfc, 3e504144c, dbda0d62b, 1f98685e5 and acf28ab8e.

### Phase 3 (B4 Refusals have an owner, T15 to T22)

**Verdict**: FAIL (one Medium finding, two Low)
**Head**: 40a85da92 on `feature/code-clarity-p3`, base 4742ea9c5. It does not include Phase 2.
**Verifier**: independent sub-agent (Opus; author != verifier). The implementer changed after T16. I reran the gates myself in the foreground, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors (the full log was read) |
| `cargo test -p piperine-lang --no-fail-fast` | 84 result lines, 1 584 passed, 0 failed; `refusals` has 7 tests, all pass |
| `cargo test -p piperine-repository-guards` | lib 46, boundaries 26, documentation 2, naming 2, ownership 5, proof_ledger 4, structure 2, suite 24, worklists 4: all pass |
| `cargo test -p piperine-parity --no-fail-fast` | 64 result lines, 645 passed, 0 failed (the `rt.rs:335` panics in the log are the compiled-fault tests, which pass) |

#### Checks

| Check | Test or probe | Holds |
| --- | --- | --- |
| T15 `p0001_is_worded_in_one_place` | `refusals.rs`; `git grep` | yes. The literal is only in `refusal.rs:112`, and the other `P0001` mentions in `src/` are comments |
| T16 label, no "M1 subset" in non-test files | `p0001_does_not_name_a_milestone`, `git grep "M1 subset"` | yes for `piperine-lang/src`. `api/src/session.rs:1044` is lane K's, as noted. No test pinned the old label: at the base the only Rust occurrences were the two `format!` labels and comments, so nothing needed re-pinning. GAPS §4.8's row is gone |
| T15–T20: no message changes (CC-09) | A static diff. I took every string literal and every `format!` template passed to a base refusal site (420 + 66), normalised `{..}` to `{}`, and looked each up among the 526 head row texts | yes. All of them match except `{what} in {position}` (now `Refusal::in_position`) and `{what} is not supported yet` (now `Refusal::diagnostic`), both rebuilt byte for byte. No test, golden, twin, Book listing or `contract.rs` changed: `git diff --name-only` outside `piperine-lang/src`, `.specs` and allowances lists only `refusals.rs`, `unswept_count.txt`, GAPS, ROADMAP, the parity rename and the guards' data. 1 584 unedited lang tests pass |
| T20 `RefusedForm` has no `Text` | `refusal.rs` | yes |
| T17 "no `Refusal` of `types/` from `Text`" | `tasks.md:689` | it holds at the head (`Text` is deleted), but the box is unticked (finding P3-3) |
| T21: no two sites build one form | `no_two_sites_build_the_same_refused_form`. Throwaway: `// ValueForm::Assignment ValueForm::Assignment` in `elab/mod.rs` | fails "ValueForm::Assignment x2"; reverted |
| T21: `types/unsupported.rs`, `elab/unlowered.rs` gone | `the_catch_all_refusal_files_are_gone` | yes |
| T21 R4, P0004 unreachable | read of `types/call.rs:441-446` against `elab/compound.rs:556-566`, and of `types/patterns.rs:278-314` against `elab/patterns.rs:314-333` | yes. The checker refuses an `expect` whose argument is not `ExprKind::Lit` of `LitKind::Str`, and the elaborator's guard fires only when the literal gives no string. The checker accepts a path pattern only for a variant or a `const`, and `path_value` handles exactly those two. `Elaborator::run` stops when `Types::check` fails (`elaborator.rs:54`). The dropped `scope`/`span` parameters fed only the removed refusals |
| T22 `every_refused_form_has_a_row` | `refusals.rs:137` | yes. Every variant is in `ALL`, in declaration order, with a non-empty text |
| T22 `the_unswept_count_only_shrinks` | throwaway: one `Gap("L83")` turned `Unswept`; one `Unswept` turned `Gap` | the first fails with "492 … the count never grows" and the second with "write 490"; both reverted |
| T22 `every_gap_owner_names_a_gaps_row` | throwaway `Gap("L999")` | fails; reverted. But the test checks only that the row exists, not that it owns the form (finding P3-1) |
| T22 ROADMAP | `ROADMAP.md:53` | yes. The `spec-closure` row hands over the sweep of `refusal/forms.rs` and ends at `unswept_count.txt` 0 |
| Coordinator decisions in commit bodies | T15 (d6566fd93): `Box<Refusal>`, no file or span, Run refusals and C9 until T139, target plan 82. 4373846e4: `ActionRefusal`. T17 (9ef70b1af): the diagnostic-code token with its unit tests, several `{}`, the `ROWS` table. T19 (600bd8e2e): the IR's `NotDifferentiable` as one `{}` form. T21 (9e3d2ac54): R4 `P0004`, the 48 repeated forms | yes. T15's body still says `p` joined the glossary, but `glossary.tsv` has no `p` at the head; T17 replaced it with the token |
| Naming-guard token | `naming_rules.rs` `a_diagnostic_code_is_one_accepted_part_and_a_bare_letter_or_short_number_is_not` | yes: `p0001` and `e0341` are accepted; `p`, `x12` and `p00012` are refused |
| Generated Rust | `refusal/{forms,repeated,syntax}.rs` | no `macro_rules`, no free function, no `#[allow]`. Every item has a `///`. `syntax.rs`'s `match`es are exhaustive with no wildcard. The generators (`generate.py`, `share.py`, `syntax.py`, `registry.json`) are tracked only under `.specs/features/code-clarity/refusal-gen/` |
| Allowances | `git diff` of `allowances/` | yes: 591 deletions and 0 additions. `undocumented_items`' `unsupported_decl` row came and went. Dictionary additions are real English: anything, catch, details, greater, here, image, inlining, less, rather, shrinks, these, tuple, unary, undefined, wildcard. `refutable`, `worded`, `milestone`, `xor` and `unswept` are glossary rows with a meaning |
| T20 test edit | `p0001_does_not_name_a_milestone`, efbb748c8 | meaning unchanged. `Refusal::of(Text("a form"))` became `Refusal::of(ValueForm::Assignment)`, with the expected message moving from `"a form is not supported yet"` to `"assignment is not supported yet"`. It still asserts the full message, the label, and the absence of "M1 subset". The test is the task's own (T16), not one that existed before the feature |

#### P3-1 (Medium): the blanket L74 owner is wrong for the forms event functions raise, and for one general form

The T22 commit gives `Gap(id)` to a form whose text a GAPS row quotes, "or, for elab/symbolic.rs, L74". Two kinds of row get the wrong owner from that.

**Forms raised for both ddx and event functions.** `elab/symbolic.rs` serves two bodies: `ExpandedBody::Differentiated` ("a `fn` called inside a `ddx`", L74) and `ExpandedBody::EventFunction` ("a `fn` that returns an `Event`", L75). `event_functions.rs:176,196,204,233,246` runs the same steps with `EventFunction`. The forms whose `{}` is `body.describes()` or `context.describes()` are therefore raised for both bodies. Yet every one of them is `Gap("L74")`:

- `LetOfPatternThatIsNoName`
- `ForThatIsNotOverRangeWith`
- `ForWhoseBoundsDoNotFoldTo`
- `ForWhoseVariableIsNoNameIn`
- `ForOfMoreThanIterationsIn`
- `BreakContinueOrNestedWhileInLoop`
- `ElseThatIsNoBlockOrIf`
- `AssignmentToSomethingThatIsNoName`
- `CompoundAssignmentThroughOperatorOfTypeIn`

L75 names exactly the event-function side ("a `let` of a pattern that is no name, … a `while` or `loop`, a `break`…").

Repro: `crates/piperine-lang/tests/elab_digital.rs:937` asserts the message "a `let` of a pattern that is no name in a `fn` that returns an `Event`". That is raised as `AnalogForm::LetOfPatternThatIsNoName`, whose row (`forms.rs:1416`) says `Gap("L74")`. When `spec-closure` closes L74, this L75 case goes with it.

**A general form owned by a ddx gap.** `ValueForm::AssignmentToFieldOrElement` (`forms.rs:744`, `Gap("L74")`) is raised by `elab/control.rs:79`, `assigned_local`. That is the general assignment lowering behind `lower.rs:696` and `aggregate.rs:234`, not only a ddx body. No site cites L74 for it; L74's prose merely contains the phrase.

**The guard cannot catch either.** `every_gap_owner_names_a_gaps_row` (`refusals.rs:145`) checks only that `| L74 |` exists.

Fix:

- Give the event-function context its own forms, or own the shared forms by context, and own the event-function ones by L75.
- Return `AssignmentToFieldOrElement` to `Unswept`, unless it is shown to be reached only inside a ddx body.
- Consider having the guard require that the owning GAPS row quote the row's text, with `{}` as a wildcard. That holds for the quoted rows; the blanket rows would then need an explicit note.

#### P3-2 (Low): three names stay vague or in the wrong family after deviation 7 ("names fixed")

- `ValueForm::Expression` is the "`?` expression" (`forms.rs:792`, from `syntax.rs` `ExprKind::Try`). The `?` was stripped from the name. A fitting name is `TryExpression`.
- `AnalogForm::Refused` (`forms.rs:1441`, text "{} `{}`", raised at `types/analog.rs:215`) is a core primitive or built-in with no signature row. The name says nothing, and the form is not analog.
- The event-function forms above live in `AnalogForm` though `event_functions.rs` raises them for digital bodies, and the item kinds (`EnumItem`, `ModItem`, `ImplItem`, …) live in `ValueForm`.

Fix:

- Rename the first two, for example to `TryExpression` and `PrimitiveWithNoSignatureRow`.
- Move the family classification with the P3-1 split.

#### P3-3 (Low): T17's first Done-when box is unticked

`tasks.md:689`, "- [ ] No `Refusal` of `types/` is built from `RefusedForm::Text`". It holds at the head, because `Text` was deleted in T20, and T17's commit body asserts it. The tick was lost at the handoff.

Fix: tick it.

#### Notes, not findings

- **`refusal/repeated.rs` is indirection only.** It holds 48 one-line methods of the form `fn cast() -> RefusedForm { ConstantForm::Cast.into() }`. Each site still calls `refuse(file, span, RefusedForm::cast())`, so no owner logic moved into a method. It is what T21's Done-when asks for: the test counts constructions per variant. But since T17–T20 made each variant the one owner of its words, R3 already held without these methods, and the textual count is satisfied by any wrapper. Whether to keep 237 lines of pass-through is the user's call (code-cleanliness rules).
- **Cross-lane allowance deletions.** The dictionary additions emptied about 190 stale `undeclared_words` rows in other crates' allowance files (parity 19, project 14, solver 12, root 123, numbers 4, transpile 4). Phase 2 (lane T) edits the same files, so expect merge conflicts at integration. They are deletions on both sides and resolve by taking both.
- **T15's commit body is out of date.** It says `p` joined the glossary; that was replaced by the token in T17, which is the coordinator's decision. History only.

#### Phase 3 findings

| Finding | Severity | Evidence | Fix | Closed |
| --- | --- | --- | --- | --- |
| P3-1 wrong Gap owners: L74 blanket over L75 forms and a general form | Medium | `forms.rs:744,1369-1399,1416`; `event_functions.rs:176-246`; `elab_digital.rs:937`; `control.rs:79`; `refusals.rs:145` | split or own by context (L75); `AssignmentToFieldOrElement` to `Unswept`; make the guard check that the row quotes the text | |
| P3-2 vague and misplaced form names | Low | `forms.rs:792,1441`; `types/analog.rs:215` | rename; reclassify with P3-1 | |
| P3-3 T17 box unticked | Low | `tasks.md:689` | tick it | |

### Phase 3 round 2

**Verdict**: FAIL (one Low finding)
**Head**: 84e215ff4. It is d2fb2cc4d (the merge of Phase 2) followed by the fix for P3-1, P3-2, P3-3 and the removal of `repeated.rs`.
**Verifier**: independent sub-agent (Opus; author != verifier). I reran every gate with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a` and read the full logs.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards --no-fail-fast` | 11 result lines, 116 passed, 0 failed |
| `cargo test -p piperine-lang --no-fail-fast` | 84 result lines, 1 439 passed, 0 failed; `refusals` 7/7 |
| `cargo test -p piperine-parity --no-fail-fast` | **64 result lines, 645 passed, 0 failed**, the same as round 1 |

**Parity count (point 5).** No test is lost. The full run gives 64 result lines and 645 passing tests, as in round 1. There are 74 `.rs` files under `parity/tests` at both 40a85da92 and the head, and the diff 40a85da92..84e215ff4 does not touch `crates/piperine-parity`. The fixer's "23 targets, 176 passed" is therefore a partial view of the run, not the suite.

**Lang count.** It fell from 1 584 to 1 439, a drop of 145. Phase 2 explains the whole drop: it retired 144 `spec_text` tests and removed one duplicate in `buck_example`.

#### Merge (point 1)

- **Allowances.** For each of the 129 files under the guards' `allowances/`, `data/` and `worklists/`, I compared the merge with the rows kept by both sides plus each side's additions. The formula is `(base ∩ phase-3 ∩ phase-2) ∪ (phase-3 − base) ∪ (phase-2 − base)`, and it holds for all 129 files. No row was resurrected and none was dropped.
- **`verification.md`.** Lines 1–673 of the head are byte-identical to the Phase 2 side's file, Phase 2 rounds 1–3 included. The Phase 3 round 1 section is byte-identical to `d679ea223`'s.

#### Round 1 findings

| Finding | Status |
| --- | --- |
| P3-1 | **Closed in substance.** The nine shared ddx/event-function forms and `AssignmentToFieldOrElement` are `Unswept`. Of the 35 round-1 owners, all 17 `Gap("L74")` rows left; the other 18 are unchanged. The 18 that remain were spot-checked against GAPS: L73 ×2, L75 ×2, L76, L83, L84 ×2, L85, L86 ×3, L87, L92 ×2, L94, L95, L96. Each row's last column quotes the form's words. The strengthened guard is unsound in both directions, though (finding P3R2-1) |
| P3-2 | **Closed.** `ValueForm::TryExpression`. `ValueForm::PrimitiveWithNoSignatureRow` (a call of a core primitive or built-in with no signature row) is a value or expression form, so `ValueForm` is an honest home and a family of one would add nothing. `ItemForm` holds the 24 declaration kinds. `EventFunctionForm` holds the 11 event-function forms. The nine shared forms stay in `AnalogForm` even though event functions raise them in digital bodies; a family such as an "expanded body" form would say so, but that is a naming nicety and stays a note |
| P3-3 | **Closed.** `tasks.md:689` is ticked |

#### `repeated.rs` removal (point 4)

The file and `share.py` are gone, and the sites build the variant directly.

- **No two rows share words.** `each_form_words_live_in_one_row` asserts it.
- **No site builds a refusal from text.** `RefusedForm` has no text variant, `"P0001"` is only in `refusal.rs`, and every detail fills a `{}` of a row.
- **T21's reworded Done-when.** It says "a form's words are defined in exactly one row and each repeated form is one named variant, not one message per site". That still states the finding it closes, R3's 25 messages written at 68 sites. T21's **What** still reads "is raised by one method of its owner", which now contradicts the Done-when. The Done-when is marked "coordinator decision … pending review", so this is noted for the user's review rather than raised as a finding.

#### P3R2-1 (Low): the 20-character guard admits a wrong owner and refuses honest ones

`every_gap_owner_names_a_gaps_row` (`refusals.rs:113-125`) requires each fragment of 20 characters or more between `{}` to appear verbatim somewhere in the owning GAPS line, prose included. Five throwaway edits were made, each reverted with `git checkout`:

| Edit | Guard | Should be |
| --- | --- | --- |
| `FormOfOptionValue` `L92`→`L83` | fails | fails ✓ |
| `LetOfPatternThatIsNoName` → `Gap("L74")` | fails, but only because the fragment "… no name in" ends in "in" | fails ✓ (by accident) |
| `AssignmentToFieldOrElement` → `Gap("L74")`, the round-1 wrong owner | **passes**: L74's prose contains the phrase | fails ✗ |
| `WhileOrLoopInFnCalledInside` → `Gap("L74")`; raised only at `symbolic.rs:189` inside a ddx body; L74 quotes "a `while` or `loop` in a `fn` called inside a `ddx`" | **fails**: the row's text adds ": it has no finite symbolic reading" | passes ✗ |
| `MatchArmWhosePatternBindsNameIn` → `Gap("L75")`; L75 quotes "a `match` arm whose pattern binds a name" | **fails**: the row's text adds ", in a function that returns an `Event`" | passes ✗ |

GAPS quotes messages abbreviated, so "every long fragment verbatim" rejects honest owners. Meanwhile, matching anywhere in the line, prose included, admits a form whose phrase L74 merely mentions.

As a result L74, the one GAPS row a source file actually cites (`symbolic.rs:15`), now owns no form. Seven forms raised only inside a ddx body are honestly L74's:

- `WhileOrLoopInFnCalledInside`
- `BreakContinueOrReturnWithNoValue`
- `ExpressionStatementThatIsNoAssignmentIf`
- `StatementThatIsNoLetOfName`
- `IfLetInFnCalledInsideDdx`
- `FnCalledInsideDdxThatForksInto`
- `FnWithNoValueInsideDdx`

At least `MatchArmWhosePatternBindsNameIn` and `WhileLoopBreakContinueOrReturnWith` are likewise L75's.

None of this leaves a form unowned: L74, L75 and `Unswept` all close in `spec-closure`. That is why this is Low. The table still drops the one ownership the task's rule ("`Gap(id)` where a site already cites a `GAPS.md` row") names explicitly, and the guard would let the round-1 mistake back in.

Fix:

1. Match the form against the owning row's last column (the quoted `P0001` messages) only, not its prose.
2. Accept a quote that is a prefix of the form's text, or that equals its text with the context suffix (`{}` or the body clause) removed.
3. Restore `Gap("L74")` on the seven ddx-only forms and `Gap("L75")` on the event-function forms L75 quotes.
4. Lower `unswept_count.txt` to match.

The coordinator asked about "five forms with short text" that lost their owner. I could not find them: the 17 owners lost between 40a85da92 and the head are all `L74` rows, none of them short.

#### Phase 3 round 2 findings

| Finding | Severity | Evidence | Fix | Closed |
| --- | --- | --- | --- | --- |
| P3R2-1 the guard admits `AssignmentToFieldOrElement`→L74 and refuses honest L74/L75 owners; L74 owns nothing | Low | `refusals.rs:113-125`; five throwaway edits above; `symbolic.rs:102,128,189,193,198,239,252` | match only the quoted column, as a prefix or with the context removed; restore the ddx-only L74 and quoted L75 owners | |

### Phase 3 round 3

**Verdict**: FAIL (one Medium finding, one Low)
**Head**: a53a47e22 (on a16a6e5e2)
**Verifier**: independent sub-agent (Opus; author != verifier). The fixer is another Opus agent. I reran the gates on target-a and read the full logs. I probed with the head's `piperine` binary, `/var/tmp/piperine-target-a/debug/piperine run <file> --analysis op`, on lone `.msl` files that place a `fn` inside a `ddx`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards --no-fail-fast` | 11 result lines, 116 passed, 0 failed |
| `cargo test -p piperine-lang --no-fail-fast` | 84 result lines, 1 439 passed, 0 failed; `refusals` 7/7 |

#### Round 2 finding and the four proofs

Throwaway owner edits on `forms.rs`, each reverted with `git checkout`:

| Owner | Guard | Expected |
| --- | --- | --- |
| `AssignmentToFieldOrElement` → `Gap("L74")` | fails: L74's `P0001` column quotes none of it | fails ✓ |
| `FormOfOptionValue` → `Gap("L83")` | fails | fails ✓ |
| `WhileOrLoopInFnCalledInside` = `Gap("L74")` (the head) | passes. L74 quotes "a `while` or `loop` in a `fn` called inside a `ddx`", the text cut at `:` | passes ✓ |
| `MatchArmWhosePatternBindsNameIn` = `Gap("L75")` (the head) | passes. L75 quotes "a `match` arm whose pattern binds a name", the text cut at `,` | passes ✓ |
| `LetOfPatternThatIsNoName` → `Gap("L74")` | **passes** | should fail: the form is shared (P3-1) |
| `LetOfPatternThatIsNoName` → `Gap("L75")` | **passes** | should fail: the form is shared (P3-1) |

Reading only the `P0001` cell closes the prose leak of round 2: `AssignmentToFieldOrElement` is refused now. The over-match is P3R3-2.

**Owners.**

- 28 `Gap` and 498 `Unswept`, with `unswept_count.txt` at 498.
- The new rows are seven ddx-only forms raised only in `symbolic.rs:102,128,189,193,198,239,252`, owned by L74, and three event-function forms, owned by L75. Those three join the two L75 rows from before.

**GAPS edits, judged one by one.**

| Edit | The code emits it? | The row covers it? | Verdict |
| --- | --- | --- | --- |
| L74 "an `if let` in a `fn` called inside a `ddx`" (tightened) | yes, probed (`if let Some(z) = o` in the `fn`) | yes (prose: "an `if let`") | honest |
| L74 "a statement that is no `let` of a name, assignment, `if` or `for`" | yes, probed (a deferred `let y;`, a `let … else`) | yes: a deferred `let` and `let … else` have no finite symbolic reading, and a `match` statement is in the prose | honest |
| L74 "a `fn` called inside a `ddx` that forks into more than 4096 paths" | yes, probed (thirteen unfolded `if`s in a `for 0..13`) | **no**. L74's prose says `ddx` runs `if`, and names no path cap. `symbolic.rs:15` lists while/loop/break/match statement/`let` pattern/call for effect, not the cap. It is a limit of the pass (`symbolic.rs:27`), not one of the forms the row describes | quote added to fit the guard |
| L74 "a `break`, a `continue` or a `return` with no value" | **not shown**. `return;` inside the `fn` is `E0180` at type check; `continue` outside a loop is `E0185`; `break` inside a `for` raises the nested-loop form instead | prose: "a `break` or `continue`" | quote of a message no probe printed |
| L74 "a `fn` with no value inside a `ddx`" | **not shown**. A `fn` whose `if`/`else` both `return` with a trailing `;` runs; the checker gives every such `fn` an `f64` value | prose: no | quote of a message no probe printed |
| L86 "a function with an `Option` parameter or result used as a value" | yes, verbatim the text of `closures.rs:79`. The row's prose already named it as "the lowering's own refusal … behind the two the probe meets" | yes | honest. The prose records that the probe did not print it |

Section 4's column is "Diagnostic (probe)", and GAPS's **Evidence** line says a diagnostic "is quoted as the binary prints it" from a lone-file probe.

No other guard or pin reads these cells:

- `repository_records::gaps_section_10…` reads §10.
- `tests/book/inventory_guard.rs` reads row ids and §11.
- `UnnamedTests` reads words for test names; the quotes add none.

**T21.** The **What** line now says each repeated message "is one named variant whose words live in one row … each site builds that variant directly". It is marked as the coordinator's decision pending review, and it agrees with the Done-when. Closed.

#### P3R3-1 (Medium): GAPS L74 now quotes messages no probe printed, so the guard passes

To give the seven ddx-only forms their L74 owner, three quotes were written into L74's "Diagnostic (probe)" column without a probe that prints them. Two of them may be unreachable:

- "a `break`, a `continue` or a `return` with no value" (`BreakContinueOrReturnWithNoValue`, `symbolic.rs:193`).
- "a `fn` with no value inside a `ddx`" (`FnWithNoValueInsideDdx`, `symbolic.rs:102`).
- "… forks into more than 4096 paths" is printable, but L74's prose does not describe it. The prose says `if` runs.

These cells were edited to fit the test. An unreachable refusal's owner is the sweep, which proves it unreachable (R4's `P0004` pattern), not a GAPS row. A form the row does not describe needs the row's prose to grow, under the owning feature, before its quote can be added.

Fix:

1. Take the first two quotes out of L74 and set those forms back to `Unswept`, or give each a probe that prints it.
2. For the 4096-path cap, either add it to L74's prose as a known limit of the symbolic pass, or return the form to `Unswept`.
3. Adjust `unswept_count.txt`.

#### P3R3-2 (Low): the clause cut lets a shared form take either owner

`QuotedMessages::message_names` (`refusals.rs:141-145`) cuts at every `:`, `,`, ` in ` or ` before ` in the text, not only at its trailing context clause.

The shared `LetOfPatternThatIsNoName`, "a `let` of a pattern that is no name in {}", is raised for ddx bodies and for event functions. Cut at " in ", it matches L74's quote. Filling `{}` with "a `fn` that returns an `Event`", it matches L75's. So `Gap("L74")` and `Gap("L75")` both pass (the throwaway edits above).

An early cut can also let a short quote own an unrelated form whose words share the prefix before the first comma or " in ". No such pair exists among today's quotes, so the risk is latent.

The hand decision that keeps the nine shared forms `Unswept` is right, but no test holds it.

Fix (either):

- Split each shared form by `ExpandedBody` into a ddx form and an event-function form. Each then has one honest owner, and the ambiguity disappears. This also answers the family question of round 2.
- Restrict the cut to the last opener, and refuse a `Gap` on a form whose `{}` is the body clause.

#### Phase 3 round 3 findings

| Finding | Severity | Evidence | Fix | Closed |
| --- | --- | --- | --- | --- |
| P3R3-1 L74 quotes two unprobed messages and an undescribed cap to satisfy the guard | Medium | `GAPS.md` L74 last column; `symbolic.rs:102,193,252`; the probes above (`E0180`, `E0185`, a clean run) | drop the two quotes and set their forms back to `Unswept`, or probe them; add the cap to the prose or set it back to `Unswept` | |
| P3R3-2 the clause cut admits either owner on a shared form | Low | `refusals.rs:141-145`; `LetOfPatternThatIsNoName` passes with both `L74` and `L75` | split the shared forms by body, or cut only the trailing clause | |

### Phase 3 round 4

**Verdict**: PASS (one latent weakness recorded as a note)
**Head**: 20d79a232 (on bcb5974ac)
**Verifier**: independent sub-agent (Opus; author != verifier). Gates rerun on target-a with the full logs read. Probes use the head's `piperine run <file> --analysis op`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards --no-fail-fast` | 11 result lines, 116 passed, 0 failed |
| `cargo test -p piperine-lang --no-fail-fast` | 84 result lines, 1 439 passed, 0 failed; `refusals` 7/7 |

#### The six proofs (throwaway owner edits on `forms.rs`, each reverted; tree clean)

| Owner | Guard | Expected |
| --- | --- | --- |
| head as committed | passes | passes ✓ |
| `AssignmentToFieldOrElement` → L74 | fails: L74's column quotes none of it | fails ✓ |
| `FormOfOptionValue` → L83 | fails | fails ✓ |
| `LetOfPatternThatIsNoName` → L74 | fails: "its last `{}` is the body it is raised in" | fails ✓ |
| `LetOfPatternThatIsNoName` → L75 | fails, same message | fails ✓ |
| `IfLetInFunctionThatReturnsEvent` → L74 | fails | fails ✓ |
| `IfLetInFnCalledInsideDdx` → L75 | fails | fails ✓ |

`WhileOrLoopInFnCalledInside` = L74 and `MatchArmWhosePatternBindsNameIn` = L75 are the committed owners, and they pass.

#### Round 3 findings

| Finding | Status |
| --- | --- |
| P3R3-1 | **Closed** (20d79a232). The three unprobed L74 quotes are gone, and `BreakContinueOrReturnWithNoValue`, `FnWithNoValueInsideDdx` and `FnCalledInsideDdxThatForksInto` are `Unswept` again. L74's column now holds seven quotes. Every one is printed by the binary: the `while`, the nested `break`, the unfolded `for` bound, the `if let`, the tuple `let`, the expression statement and the deferred `let`/`let … else` were each probed at this head, and each message begins with the quote. Counts: 25 `Gap`, 501 `Unswept`, and `unswept_count.txt` is 501. The 25 are the 18 I checked in round 2, plus 4 ddx-only L74 forms whose message the binary prints, plus 3 L75 forms. Each passes the strengthened guard |
| P3R3-2 | **Closed for shared forms.** `detail_is_context` refuses a `Gap` on any form whose last clause carries a `{}`, which is the body. Both shared-form proofs above fail as they should. Over-matching remains possible in a latent form (note below) |

#### Note: the last-clause cut still lets a very short quote own an unrelated form

`context_clause` (`refusals.rs:140-145`) treats the last ` in `, `:`, `,` or ` before ` as the context clause. But in several forms the last ` in ` belongs to the subject, not to a context. Replicating the rule over the 526 rows gives 18 forms whose cut prefix is under 20 characters. For example:

- "a `let` in a param value" cuts to "a `let`";
- "a node declared in generation of a module a parent reads through" (L94) cuts to "a node declared";
- "this pattern in a const expression" cuts to "this pattern".

Six prefixes are shared by several forms ("a `let`" ×4, "an `if let`" ×2, "this statement" ×2, …).

Throwaway proof: I added `"a `let`"` to L83's column and set `StructureForm::LetInParamValue` → L83. The guard **passes**. Both edits were reverted.

So the test's doc comment, "a quote cannot own a form by its first words alone", is not true in general. No current quote is that short, so no owner at the head is wrong. That is why this is a note and not a finding.

A cheap hardening, if wanted: refuse a match whose cut prefix is shorter than the quote's own row needs to be distinctive, for example under 20 characters. Or treat ` in ` as a context opener only when the clause names a body (` in a `fn``, ` in a function`, ` in {}`).

#### Round 4 findings

None. I probed:

- the six owner proofs;
- a short-prefix over-match (latent, noted above);
- every L74 quote against the binary;
- the 25 owners through the guard.

Phase 3 (T15 to T22) is verified. The round 1 to round 3 findings are closed by 84e215ff4, a53a47e22 and 20d79a232.

### Phase 4 (B3 Small defects of structure, back end, T23 to T32)

**Verdict**: FAIL (five Medium findings, four Low)
**Head**: dee56eda8 on `feature/code-clarity-p4`, base a0bba62cb
**Verifier**: independent sub-agent (Opus; author != verifier). No `proofs.md` exists yet, because `check_proofs.py` runs after T155. This round reran the phase gates itself.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | all pass (boundaries 20, suite 27, lib 49, worklists 5, proof_ledger 4, the rest 2 each) |
| `cargo test -p piperine-solver` | 371 passed, 0 failed |
| `cargo test -p piperine-analog-solver` | 111 passed, 0 failed |
| `cargo test -p piperine-digital-solver` | 161 passed, 0 failed |
| `cargo test -p piperine-plan` | 68 passed, 0 failed |
| `cargo test -p piperine-transpile` (goldens included; the implementer skipped it after T31/T32) | 171 passed, 0 failed |
| `cargo test -p piperine-interp` | 72 passed, 0 failed |
| `cargo test -p piperine-ir` | 162 passed, 0 failed |
| `cargo test -p piperine-api` (the implementer skipped it after T31/T32) | 307 passed, 0 failed |
| `cargo test -p piperine-cli` (twins) | 144 passed, 0 failed |
| `cargo test -p piperine-parity` | 645 passed, 0 failed |
| `cargo test -p piperine --test book_inventory` | 18 passed, 0 failed |
| CC-09: `git diff a0bba62cb..HEAD` over goldens, twins, `docs/`, `.msl` corpora, `tests/book*` and `crates/piperine-parity/src/contract.rs` | empty, except one new test appended to `crates/piperine-transpile/tests/reject.rs`. The parity tests and `tests/scenarios.rs` changed by call path only (below) |

#### Checks

| Check | Test | Holds |
| --- | --- | --- |
| T23: no `expect` on the binding in `analyses/` or `core/circuit.rs` | grep, plus the solver targets | yes. `abi` and `recipe` are held by value. Residue: see P4-9 |
| T24: a test per site drives the input that panicked and reads the error | `pz.rs` `a_matrix_with_an_infinite_entry_is_refused`; `tests/pss.rs` `a_shot_with_no_step_is_an_error_not_a_panic` | partly. The pz test fails without the new non-finite guard, so it proves the refusal. The base code could not panic there, though: a non-finite root was already skipped before the sort (`pz.rs:248`). The pss test never runs a shooting analysis (P4-7) |
| T25: no `unwrap`/`expect` outside `#[cfg(test)]` in analog-solver `src` | grep; each of the five remaining files has its hits below its `#[cfg(test)]` line | yes |
| T26: a test per crate builds the offending `Ir` and reads the error | `structure_shape.rs` `an_own_terminal_on_a_branch_is_a_plan_error_not_a_panic`; `reject.rs` `an_own_terminal_on_a_branch_is_a_rejection_not_a_panic` | plan: yes, because it calls `BodyPlan::build` directly. transpile: **no**, the test is vacuous (P4-5). The 7 panics of `ir/src/build.rs` are deferred with no owner (P4-3) |
| T27: no `eprintln!` in the two crates' `src`; the same bytes through the sink | grep; `convergence.rs` `a_trace_line_reaches_the_sink_with_the_bytes_the_flag_printed` | yes. `writeln!(stderr, "{line}")` writes what `eprintln!("{..}")` wrote. The three format strings are unchanged. The only cost of dropping `Copy` is one `.clone()` in `dc.rs` |
| T28: both `lib.rs` hold no `struct`/`enum`/`impl`/`fn`; public paths unchanged; goldens byte-identical | grep of both `lib.rs`; the transpile `golden` target | yes. No golden file changed. `compile.rs` was folded into `transpiler.rs` as a rename plus the moved type |
| T29: `no_type_of_the_inventory_is_defined_in_two_crates` passes; cli and parity green | `boundaries::no_type_of_the_inventory_is_defined_in_two_crates` | passes, but the guard names the wrong owner for `LogicPattern` (P4-2). The S21 stop condition was met and not honoured (P4-1) |
| T29: parity and `tests/scenarios.rs` edits are call paths only | a normalised diff: `Backend::{selected,parse,VARIABLE}` and `BackendSelection::…` both mapped to one token | yes. All 70 changed lines pair one to one, and every assertion, message and filter is identical. The 16 import lines add `BackendSelection` |
| T30: the 12 items gone; every back-end row has a verdict | `findings.md` §4.1 against the tree; `worklists/test_only_items.tsv` | **no**. 8 of 12 removed. The box is ticked, and tasks.md carries no Deferred note (P4-3). 41 back-end rows are `kept: <host>` with a doc comment. The 2 `piperine-abi` rows remain `-` (P4-8) |
| T31: no `SPEC_DEVIATION` in the back-end crates; each closure named | grep; commit body; `solver-abi-integration/design.md`, `solver-abi-analog/design.md:92` | yes. One stale reference remains (P4-8) |
| T32: `every_single_implementor_trait_is_removed_or_justified` passes with no open row | `worklists.rs` and the tsv | **no** on the letter: `lang::In` and `numbers::Limbs` are `-`. The box is ticked. The three linear-algebra traits are kept against the task text (P4-4) |

#### P4-1 (Medium): T29 removed the `GND` alias after its stop condition fired

T29 reads: "S21: stop and report if a corpus, example **or test** uses `GND`, `vss` or `VSS` as ground". design.md's Error Handling table says the same ("T29 stops and reports before removing the aliases").

- `crates/piperine-solver/src/core/builder.rs:243` `edge_gnd_name_routes_to_ground` asserted `b.node("GND") == ground`, which is a test using `GND` as ground.
- The implementer inverted that assertion to `assert_ne!` and went on.

S21 is in "What may move", so the end state is probably what the user wants. The stop-and-report step is not optional, though, and inverting an assertion is the "test edited to pass" pattern that the rules forbid.

Corpus check at the head (`git grep -nwE 'GND|vss|VSS'`, outside `.specs`): no `.msl` corpus, example, Book listing, `docs/` page, parity rig or twin uses an alias as ground. The `pump_tolerance` hits are comments naming the 555's pin.

One residue matters for the decision. The ground pseudo-net's public label is still `"GND"` (`core/net.rs:84`). A host that feeds a net label back into `CircuitBuilder::node` or into a noise reference now gets a fresh node, or `E0801`. No in-tree caller does this.

**Fix**: put the decision to the user and record it. Either ratify the inverted test, with a decision line in STATE/design, or restore the test and keep the aliases until the user decides. Consider whether `Net`'s ground label should become `gnd`.

#### P4-2 (Medium): the new guard gives `LogicPattern` to the wrong crate

The guard at `crates/piperine-repository-guards/tests/boundaries/inventory_types.rs:9` reads `("LogicPattern", "piperine-api")`, and the baseline row it seeds is `crates/piperine-lang/src/types/logic_pattern.rs::LogicPattern`.

T52 says the opposite: "`LogicPattern` is declared once (`piperine-lang`) and `api/src/logic_pattern.rs` is gone". Its Done-when is "`no_type_of_the_inventory_is_defined_in_two_crates` passes with no allowance row". After T52 the guard flags the lang type that T52 keeps, so T52 cannot close without editing the guard.

**Fix**: make the owner `piperine-lang`. The baseline row then names `crates/piperine-api/src/logic_pattern.rs::LogicPattern` (allowance `piperine-api/`).

#### P4-3 (Medium): three deferrals have no owner, and two Done-when boxes are ticked while false

| Task | What is left | Recorded where | Owner |
| --- | --- | --- | --- |
| T26 | the 7 out-of-range panics of `crates/piperine-ir/src/build.rs:222,556,566,583,586,595,598` | tasks.md "Deferred … Reported to the coordinator" | none. No later task names `build.rs`. "Not a user-input path" contradicts T26's own title: a host misusing `IrBuilder` is the case it covers |
| T30 | `BinaryFormat::round_integer`, `GenericParam::default_type`, `Ty::has_repr`, `DeferReason::InferredGenerics` | commit body only. tasks.md has no Deferred note, and "The 12 items are gone" is ticked | none |
| T32 | rows `lang::In`, `numbers::Limbs` (`-`) | tasks.md Deferred | none. "with no open row" is ticked. T32's own gate names `numbers` ("Quick for abi, numbers, …"), so the task expected lane K to touch it |

The lane argument is sound for wave 1: lane K owns `src/**` of solver, analog-solver, digital-solver, plan, transpile, interp, ir, api and cli only. But a deferral needs a named closer.

**Fix**: untick the false boxes. Add each leftover to a task whose lane owns the path, and name that task in the Deferred note. For example:

- T51 (lane F, owns `piperine-numbers/src` in wave 2) for `round_integer` and `Limbs`;
- T47 to T50 for the three `pom`/`types` items and `In`;
- a lane-K wave-2 IR task (T55 or T56) for `build.rs`, with lane F's five call sites coordinated at rebase.

#### P4-4 (Medium): T32 keeps the layer it was told to remove

T32's text is explicit. It says to remove "the linear-algebra layer over `faer` (`LinearSystem`, `SymbolicMatrix`, `SymbolicLinearSystem`, `FaerToNdarray`)", and to keep only `DiscreteSide` and `In`. findings.md A3 says the same: "the linear-algebra layer over `faer` has one backend and three traits, remove".

The worklist instead reads `kept: … removing it edits tests` (`worklists/single_implementor_traits.tsv:1-3`, the doc comments at `crates/piperine-analog-solver/src/math/linear.rs:23,40,51`).

That is a refusal written as a verdict. The test-side cost is small:

- the import at `crates/piperine-analog-solver/tests/support/system.rs:177`;
- the `Solver` alias at `:19`, if `L` goes;
- three `LinearSystem::new` ascriptions in `faer.rs`'s own `#[cfg(test)]` module (`:225,279,349`).

That cost is exactly when a task should stop and report, not re-scope itself. `NetRead`'s keep is a genuine reason: `DiscreteSide` has an associated `Mark`, so it is not object-safe, and `StepView` must erase it. I accept that one.

**Fix**: remove the three traits, with the support-file edit named in the commit as the call-path exception. Or take it to the user as a scope change and give it an owner task.

#### P4-5 (Medium): T26's transpile test passes at the base and never reaches the code it claims to prove

`crates/piperine-transpile/tests/reject.rs:127` `an_own_terminal_on_a_branch_is_a_rejection_not_a_panic` cannot fail on the claim, for two reasons:

- `Transpiler::new` runs `ir.check()` first and returns `Error::Rejected` (`transpiler.rs:35-38`). `check()` refuses the own terminal.
- Even past that, the body has `analog: None` and no initial node, so `runs` is false and `BodyPlan::build` is never called.

The base `Transpiler::new` (a0bba62cb `lib.rs`) is identical in both respects, so this test passes with the fix reverted. Neither of the two print sites it was meant to cover (`print/contribution.rs:78`, `print/value.rs:401`) is reached.

From the public API those sites are unreachable behind `check()`. The honest proof is a crate-internal test that hands the printer an `Own` terminal. The alternative is to state that the sites are unreachable and say so in the Done-when.

Related (Low): `BodyPlan::new` stays `pub` and still panics (`crates/piperine-plan/src/plan.rs:555-560`). All production callers moved to `build`, but a host calling `new` on an unchecked body still panics.

#### P4-6 (Low): T24's pss test does not drive the shooting

`crates/piperine-solver/tests/pss.rs:144` calls `TransientAnalysisResult::final_step` on an empty result. Reverting any of the four `pss.rs` sites to `.last().unwrap()` keeps it green. Its doc comment says "the shooting reads the error", which it does not show.

The pz test asserts only `is_err()`, not `SolverDomain::Pz`. Its message says "NaN" while the entry is `f64::INFINITY`. My own example, a `NaN` entry, is caught by the same `is_finite` guard.

**Fix**: assert the domain. Either drive `PssSolver` with a stub that returns an empty shot, or narrow the claim to the helper.

#### P4-7 (Low): two test edits outside the call-path exception

- **T23** rewrote the setup of `sp.rs` `zero_ports_fails_loud`: it now builds through `CircuitBuilder`, because the `pub(crate)` `from_netlist` gained two parameters. The assertion is unchanged, but this is not a "`pub` fn became a method" edit.
- **T29** inverted `edge_gnd_name_routes_to_ground` (P4-1).

#### P4-8 (Low): small residues

- The two `piperine-abi` rows of `test_only_items.tsv` are still `-`. abi is a back-end crate, though not one of lane K's wave-1 paths. They need an owner, like P4-3.
- `.specs/features/solver-abi-analog/design.md:92` still says "(the code's `SPEC_DEVIATION` markers)", and T31 deleted those markers.

#### P4-9 (Low): `bound()` still says a circuit can be unbound

`CircuitInstance::bound`/`bound_mut` (`crates/piperine-solver/src/core/circuit.rs:56,65`) return `Option`, which is always `Some`. About 30 test and host call sites still `.expect("bound")`. The field is right, but the public type still states the invariant T23 removed. Changing it edits tests, so it needs an owner (for example the B5b solver task).

#### Allowances and the dictionary

- **Allowances.** Rows were deleted or moved net-zero (`long_functions` `BodyPlan::new` → `build`, `undocumented_items` `compile.rs` → `transpiler.rs`, `apply_iv`). The one new file is `allowances/piperine-lang/inventory_types_in_two_crates.tsv` (2 rows). T29's Done-when sanctions it ("the rows T51 and T52 close are allowance rows"), so it is not an added allowance in the forbidden sense. Its `LogicPattern` row points at the wrong crate (P4-2).
- **Dictionary.** `transpiler` joining `data/dictionary.txt` is a domain word, the crate's own name. Accepted.

#### Code rules on new code

- **Free functions.** The only new free functions are `#[test]` functions. `ShapeLookup`, `RealCell`, `GroundName`, `BackendSelection`, `TraceSink` and `PlanError` are types with methods.
- **Docs and suppressions.** Every new item has a `///`. There is no macro and no `#[allow]`.
- **Unwraps.** No new `unwrap`/`expect` is reachable from input. The two added are in `#[cfg(test)]`.

Three notes, not findings:

- `RealCell::read` zero-extends a short buffer instead of failing.
- `NewtonRaphsonSolver::commit` labels an empty buffer with the singular-matrix error.
- `TraceSink::write` drops a poisoned lock.

All three are unreachable after `validate`, and none is silent on a real path.

#### Round 1 findings

| Finding | Severity | Closed |
| --- | --- | --- |
| P4-1 S21 stop condition overridden | Medium | |
| P4-2 `LogicPattern` owner reversed in the guard | Medium | |
| P4-3 deferrals with no owner; ticked boxes that are false (T26, T30, T32) | Medium | |
| P4-4 linear-algebra traits kept against T32 | Medium | |
| P4-5 transpile T26 test vacuous | Medium | |
| P4-6 pss test does not drive the shooting; pz assertion loose | Low | |
| P4-7 test edits outside the exception | Low | |
| P4-8 abi rows open; stale design reference | Low | |
| P4-9 `bound()` still `Option` | Low | |

### Phase 4 round 2

**Verdict**: PASS. All nine round 1 findings are closed in code by 471de10ca. Two Low notes stay open for the coordinator and block nothing.
**Head**: 471de10ca on `feature/code-clarity-p4`, base a0bba62cb
**Verifier**: independent sub-agent (Opus; author != verifier). Gates were rerun in the foreground, with target dir `-d`.

#### Gates at 471de10ca

| Gate | Result |
| --- | --- |
| `**Build**` line (`cargo build --workspace --all-targets`, filtered for `^(warning|error)`) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 116 passed, 0 failed |
| `cargo test -p piperine-abi` | 58 passed |
| `cargo test -p piperine-analog-solver` | 111 passed |
| `cargo test -p piperine-solver` | 371 passed |
| `cargo test -p piperine-plan` | 68 passed |
| `cargo test -p piperine-interp` | 72 passed |
| `cargo test -p piperine-transpile` (the `golden` target included) | 172 passed |
| `cargo test -p piperine-api` | 307 passed |
| `cargo test -p piperine-cli` (the `twins` target included) | 144 passed |
| `cargo test -p piperine-parity` | 645 passed |
| `cargo test -p piperine --test book_inventory` | 18 passed |
| `cargo test -p piperine --test integrated` (`tests/integrated/package.rs` was edited) | 42 passed |
| CC-09: `git diff a0bba62cb..HEAD` over goldens, twins, `docs/`, `examples/`, `.msl`, `tests/book*` and `contract.rs` | empty. The only change near a golden is `tests/golden.rs` dropping `.expect(..)` on `bound()`, a call path |

#### Closure of round 1

| Finding | Closed by | Evidence |
| --- | --- | --- |
| P4-1 | 471de10ca | `GroundName::names` accepts `gnd`/`GND`/`vss`/`VSS` again (`core/ground.rs`). `edge_gnd_name_routes_to_ground` carries its base assertion (`assert_eq!(g, n2)`). The ground behaviour is now identical to a0bba62cb; only the owner changed. S21 is a T29 Deferred note to the user, with the `GND` label as the reason |
| P4-2 | 471de10ca | The guard owner is `piperine-lang` (`inventory_types.rs:9`). The `LogicPattern` row moved from `allowances/piperine-lang/` to `allowances/piperine-api/inventory_types_in_two_crates.tsv` as `api/src/logic_pattern.rs::LogicPattern 1`. That is net-zero: one row out, one row in, the same count, and T52 deletes it |
| P4-3 | 471de10ca | Owner lines exist as unticked Done-when items: T43 `lang::In`; T48 `InferredGenerics`; T49 `Ty::has_repr`; T50 `default_type`; T51 `round_integer` and `Limbs`; T55 the 7 `build.rs` panics. The T26, T30 and T32 boxes now say what is true, with the open parts unticked. Lane reach: see note R2-2 |
| P4-4 | 471de10ca | `LinearSystem`, `SymbolicMatrix` and `SymbolicLinearSystem` are gone (`math/linear.rs` holds `AsIndex` and `Stamp`), and `NewtonRaphsonSolver<A, E>` has no `L`. The methods are inherent, with `///` on each. Test edits are the import at `support/system.rs`, the `Solver` alias and three `FaerSparseLinearSystem::new` ascriptions, which are type paths only. `reset_clears_stamps_without_reallocating` and the other faer tests are unchanged |
| P4-5 | 471de10ca | `BodyPlan::new` is gone. Every `.expect("the body plans")` in `src` sits below a `#[cfg(test)]` line: `print/{analog,cross,digital,limit,shape,site}.rs` at 790/97/314/224/453/377. The two production callers, `interp/src/interpreter.rs:76` and `transpile/src/transpiler.rs:47`, `map_err` into `Rejected`. The vacuous `reject.rs` test is gone. The two new unit tests call `ValuePrinter::probe(Own, Ground)` and `ContributionSums::branch_text` on an `Own` branch. Both APIs exist at a0bba62cb (`analog.rs:80` `values()`, `contribution.rs:75`), where those exact arms are `panic!(..)` (base `value.rs:401`, `contribution.rs:80`), so both tests would fail there. "A checked Ir cannot reach them" holds: `probe` is called only with a branch's terminals (`analog.rs:659`), and `check.rs:318` refuses an `Own` branch terminal |
| P4-6 | 471de10ca | pz asserts `Error::Simple { domain: Pz, .. }` with "infinite". pss is renamed `a_result_with_no_step_has_no_final_step_error` and asserts the `Transient` domain. The Done-when and the doc comment narrow the claim to the reader. Judgement below |
| P4-7 | 471de10ca | The T23 Notes name the `sp.rs` setup change |
| P4-8 | 471de10ca | The two `piperine-abi` rows are `kept: <host>`, with doc comments at `abi/src/raw.rs` and `abi/src/verify.rs`. `solver-abi-analog/design.md:92` now says the markers were deleted by T31 |
| P4-9 | 471de10ca | `bound()` returns `&Bound` and `bound_mut()` returns `&mut Bound`. The api edits (`probe.rs:281,289`, `pins.rs:22`, `session.rs:721,793,888,938`) drop an `Option` path that could not be `None`. The removed `none("the circuit binds no design")` was unreachable. A normalised diff of every test edit (`BodyPlan::new(x)` → `build(x).expect(..)`, `.bound().expect/unwrap` → `.bound()`) leaves no other change, and no assertion moved |

**P4-6 judgement.** T24's claim is "an empty shoot is an error, not a panic". After the fix, every one of the five `pss.rs` sites returns `Err` through `final_step()?`. The t=0 site returns through `ok_or_else(.. Pss ..)`. So no panic remains, which is the claim, and the reader's error is pinned by the test.

The `?` is not dead code worth deleting. It is the T25-style replacement of an `unwrap` on an invariant: shooting records its first step, so the error path is unreachable today, and the `?` keeps a future empty result from becoming a panic. Removing it would bring back the `unwrap` T24 exists to remove. The narrowed wording is honest. I accept it.

#### Round 2 notes (Low, not blocking)

- **R2-1.** `GroundName::TEXT` (`crates/piperine-solver/src/core/ground.rs:8`) is a new `pub` item that nothing references, which is the kind of item T30 removes. The type doc also says "whatever the case", but only four spellings match (`Gnd` does not). Fix: drop `TEXT`, or use it in `names`, and say "these four spellings".
- **R2-2.** Two owner tasks reach paths that the design's Lanes table does not give their lane in their wave:
  - T49 (lane F, wave 2, `{msl,pom}/**`) removes `Ty::has_repr` in `lang/src/types/ty.rs`, which is a wave-3 path.
  - T55 (lane K, wave 2) edits `lang/src/elab/{place,resolvers}.rs`.

  No other lane owns those paths in wave 2, so nothing collides. The table should still name them, or T49's item should move to a P10 task.

### Phase 6 (B6a Owners in `msl/`: lexer, printer, parser, T41 to T46)

**Verdict**: PASS (no Medium or High finding; four Low findings and three notes)
**Head**: 9eb8c0a42 on `feature/code-clarity-p6`, base 7bfe85f7d.
**Verifier**: independent sub-agent (Opus; author != verifier). Sonnet wrote T41–T43 and T45–T46, and Opus wrote T44. I reran the gates myself, one at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-lang` | 84 result lines, 1 439 passed, 0 failed |
| `cargo test -p piperine-repository-guards` | 11 result lines, 116 passed, 0 failed |
| `cargo test -p piperine-cli` (twins included) | 12 result lines, 144 passed, 0 failed |
| `cargo test -p piperine-parity` | 64 result lines, 645 passed, 0 failed |
| `cargo test -p piperine-project` | 7 result lines, 53 passed, 0 failed |
| `cargo test -p piperine --test book_inventory` | 18 passed, 0 failed |

#### Checks

| Check | Test or probe | Holds |
| --- | --- | --- |
| CC-09 behaviour: expression grammar (T44) | A side-by-side read of the base `build`/`block_like`/`stmt` against the head's `ExpressionGrammar` methods | yes. The Pratt table has the same levels, operators and binding powers (15 postfix … 4 `\|\|`). The postfix `first_of` order is method/field, call, index, `?`. The atom `first_of` order is unchanged (14 alternatives, `.labelled("expression")`), as are the range `first_of`, the assignment operator `choice`, the statement `first_of` order (item, then meta + empty/let/signal/on/block-like/simple), the `Recovery::recover` wrapper, and the `else` select that is not listed among expected tokens. `.boxed()` sits where it did on `assignment`, `operators`, `block`, `path_expression` and every `first_of` arm. `emit_expression` folds the four "first argument" arms into one, with the same span per variant and the same message |
| CC-09 behaviour: printer (T42) | A multiset diff of every non-comment line of the base `print.rs` against the head's `print.rs` + `print/*.rs` | yes. Every differing line is a rename (`enc`→`escape`, `dec`→`restore`, `doc`→`documentation_comment`, `binop`→`binary_operator`, `vis`→`visibility`, `dir`→`direction`), a `Self::` prefix, a `pub(super)`, or a `use`. No format string changed |
| CC-09 behaviour: check (T46), lexer (T41) | Diff read of `check.rs`; `float_dot`→`closes_float`/`float_closed_by_dot`, `unescape` | yes. `check.rs` is indentation plus `ParseCheck::` prefixes and three renames. The lexer's float rule is the same predicate |
| CC-09 behaviour, whole crate | The unedited assertions of `msl_errors` (recovery, spans, E0910 depth/chain), `msl_format`/`msl_print` (round trip, idempotence, 20 000-link chains), `msl_corpus`, `std_library`, the CLI twins, the Book inventory | yes, all pass |
| Test edits are call paths only | `git diff --word-diff` of `crates/piperine-lang/tests` and of the CLI and project changes, as token counts | yes. The only removed or added tokens are `parse`→`SourceParser::parse`, `parse_expr`→`ExpressionGrammar::parse`, `parse_{type,pat,generics,module_item,block}`→`<Grammar>::parse`, `lex`/`lex_bytes`→`Lexer::…`, `print`→`Printer::print`, `render(d, …)`→`d.render(…)`, and their `use` lines. No assertion, literal or expected value changed |
| T43 deferrals closed | `grep 'fn parse_(expr\|type\|pat\|generics\|module_item\|block)'` over `crates/` | yes. None remain: T44 took `parse_expr`; T45 took `TypeGrammar`/`PatternGrammar`/`GenericsGrammar::parse`; T46 took `ModuleGrammar`/`BlockGrammar::parse` |
| T46 "0 `free_functions` rows for `msl/`" | `grep -c msl/ allowances/piperine-lang/free_functions.tsv` | yes, 0 rows. `diag::render` is `Diagnostic::render` |
| T44 split rows | `fnlen` probe: brace-matched length of every `fn` in `msl/` | yes. Every `ExpressionGrammar` method is ≤ 60 lines; `block_like` and `stmt` are gone; `classify_number` and `lex_with_comments` are also under 60. The ten functions over 60 (`expr_inner` 103, `ParseCheck::statement` 80, `expression_inner` 87, `lex_limited` 95, `ItemGrammar::fn_decl` 99, `ItemGrammar::definition` 188, `recover_item` 122, `module_decl` 79, `PatternGrammar::definition` 193, `TypeGrammar::definition` 113) are exactly the ten rows `long_functions.tsv` carries at the head |
| Cross-lane edits (T46) | Diff of `piperine-cli/src/commands/fmt.rs`, `render/diagnostic.rs`, `piperine-project/src/error.rs` | yes. Each is `diag::render(d, …)`→`d.render(…)` and a dropped `use` |
| Allowances only delete or move | `git diff` of `allowances/` and `worklists/` | yes. `free_functions` −161, `owners` −11, `repeated_type_names` −2. `undeclared_words` +16/−61: the 16 are printer rows moved from `print.rs` to `print/*.rs`. `undocumented_items` +43/−87: each `+` is the same item moved to its owner, some renamed (`expr`→`expression`, `stmt`→`statement`, `dir`→`direction`, `path_with`→`path_with_sugar`, `build`→`definition`). `long_functions` +10/−15 |
| Dictionary and glossary | `data/dictionary.txt`, `data/glossary.tsv` | yes. `postfix`, `punctuation`, `recovery` and `unclosed` are English words, used in `apply_postfix`, `TokenInput::punctuation`, `mod recovery` and `unclosed_delimiters`. `si` is a glossary row with a meaning, used in `classify_si`, `is_si_letter`, `malformed_si` and `si_exponent` |
| No free fn, no macro, no `#[allow]`/`#[expect]` in new code | `grep` over `msl/` | yes. `macro_rules` appears only as the parser's refusal of the token |
| No `unwrap`/`expect` on user-input paths | `grep 'unwrap(\|expect(\|panic!\|unreachable!'` over `msl/` | yes. The lexer's two `expect`s and the entry's bookkeeping `expect`s are gone. The one `panic!` left is `ParseDiagnostics::removed` (`diagnostics.rs:23`), and every caller passes a `&'static str` literal from the grammar (including the `row: &'static str` of `item.rs:457`), never input. A wrong row is a programming error that a test parse of each form hits |
| Commit subjects, one per task, `tasks.md` in each | `git show --stat` | yes |

#### P6-1 (Low): `ItemGrammar` is a public type with no public method

`crates/piperine-lang/src/msl/parser/mod.rs:34` re-exports `pub use item::ItemGrammar`, and `item.rs:7` declares it `pub`. All of its methods are `pub(crate)` or private, so the type is an inert name in `piperine_lang`'s public surface, and nothing outside the crate names it. Repro: `grep -rn ItemGrammar crates tests | grep -v src/msl/parser/` prints nothing. The fix is `pub(crate)` on both lines (as with `ParseCheck`). `MAX_CHAIN` also became reachable through the new re-export (`mod.rs:38`). That one matches msl-polish's design, which lists it as public surface, so it is not a finding.

#### P6-2 (Low): `BlockGrammar` is a shell around one test-only entry point, and the `parse` name hides all six from the test-only worklist

`BlockGrammar` (`expr.rs:97-107`) holds only `parse`; the block production stays `ExpressionGrammar::block`. `GenericsGrammar` is honest by comparison, because it owns the `parameters` production that `ItemGrammar` uses. None of the six fragment `parse` methods (`ExpressionGrammar`, `TypeGrammar`, `PatternGrammar`, `GenericsGrammar`, `ModuleGrammar`, `BlockGrammar`) has a caller outside `tests/`. Repro: `grep -rn 'Grammar::parse' crates --include=*.rs | grep -v /tests/` finds only the definitions. T43's and T44's notes say why the guard misses them: `parse` is a word product code spells, so `test_only_items` cannot see that these particular `parse`s are test-only.

This is not a regression: the base free functions were just as test-only and were not in the worklist either. The design choice is defensible, since a fragment entry point is the grammar's own `parse`. But the method makes the coverage gap invisible rather than recording it. A `kept: <test surface of the grammar>` row for each of the six would be the honest record. `SourceParser` in place of the plan's `Parser` is justified by the `chumsky::Parser` clash through `use super::*` and is fine.

#### P6-3 (Low): ten `long_functions` rows were renamed and left open, against design's "each task gives the rows of its files a verdict"

T44 split its rows and deleted them, as its box says. T42, T43, T45 and T46 instead moved their rows to the new paths with verdict `-`:

- `Printer::expr_inner`
- `SourceParser::lex_limited`
- `ItemGrammar::{definition,fn_decl}`
- `PatternGrammar::definition`
- `TypeGrammar::definition`
- `ParseCheck::{statement,expression_inner}`
- `ModuleGrammar::{module_decl,recover_item}`

Source: `worklists/long_functions.tsv:66-75`.

T45's text and Done-when do not ask for a split or a verdict, so T45 is not failed. `design.md:412` does ask for one, though ("each task above gives the rows of its files a verdict, `split` or `kept: <reason>`"), and T41's box is the only one in this phase that says so explicitly. The open rows pass today only because open rows are allowance rows until the closing task (`tasks.md:3739`). They are debt carried forward, not judged.

#### P6-4 (Low): five Done-when boxes say "no existing test edited" while their commits edit tests

T41 (`msl_lexer.rs`, `msl_print.rs`, `spec_structure.rs`), T42, T43 (16 test files), T45 and T46 each tick "`cargo test -p piperine-lang` passes with no existing test edited", yet each commit edits test files. Every edit is a call path, so the substance holds. Only T44's box names the exception ("the calls of `parse_expr`"). The other five boxes are literally untrue and should carry the same parenthesis.

#### Notes (not findings)

- `Lexer::float_closed_by_dot` (`lexer.rs:365`) replaced `expect` with `let … else { return }`. If the invariant ever broke, the popped token and the dot would be dropped silently instead of panicking. `closes_float` (`lexer.rs:353`) is checked just before and guarantees the `Int`, so the branch is unreachable. Behaviour is unchanged.
- The renamed undocumented items (`ParseCheck::expression`, `ItemGrammar::direction`, `TypeGrammar::path_with_sugar`, the three `definition`s) kept their `undocumented_items` rows. That is allowed as a move, but these are the identifiers the authors touched most, and a `///` would have closed the rows.
- a09b3c257 inserted an empty line 3 into `data/dictionary.txt`. It is cosmetic, and the guard ignores it.

#### Phase 6 findings

| Finding | Severity | Status |
| --- | --- | --- |
| P6-1 `ItemGrammar` public and inert | Low | open |
| P6-2 `BlockGrammar` shell; six test-only `parse`s invisible to the worklist | Low | open |
| P6-3 ten `long_functions` rows renamed with no verdict | Low | open (debt to the closing task) |
| P6-4 "no existing test edited" boxes untrue as worded | Low | open |

### Phase 5 (B2a Device fixtures and the back-end merges, T33 to T40)

**Verdict**: FAIL (three Medium findings, five Low)
**Head**: ef7a2da28 on `feature/code-clarity-p5`, base 97d327d58
**Verifier**: independent sub-agent (Opus; author != verifier). There is no `proofs.md` yet, because `check_proofs.py` runs after T155. This round reran the phase gates itself, one at a time.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets, after touching `src/*.rs`) | all pass: lib 50, boundaries 20, suite 29 (with the two new ratchets), proof_ledger 4, worklists 5, ownership 5, the rest 2 each |
| `cargo test -p piperine-abi` | 59 passed (58 at the base, plus the T33 test) |
| `cargo test -p piperine-analog-solver` | 111 passed, the same as the base |
| `cargo test -p piperine-digital-solver` | 161 passed, the same as the base |
| `cargo test -p piperine-device-fixtures` | 1 passed (`its_devices_pass_the_partials_verifier`) |
| `cargo test -p piperine-solver`, and `--tests -- --test-threads=1` | 371 passed both ways, the same as the base |
| `cargo test -p piperine-parity` | 645 passed |
| `cargo test -p piperine --test book_inventory` | 18 passed |
| CC-09: `git diff 97d327d58..HEAD` over `docs/`, `examples/`, `tests/`, `crates/piperine-{parity,transpile,cli}`, `*.msl` and goldens | empty. `crates/piperine-parity/src/contract.rs` is untouched |

#### Timing (the user's goal: a leaner, faster suite)

Measured in the same target dir with a warm dependency cache. The base came from a `git archive` of 97d327d58 in `/var/tmp`, which was deleted afterwards.

| `piperine-solver` | 97d327d58 (57 binaries) | ef7a2da28 (8 binaries) |
| --- | --- | --- |
| `touch src/lib.rs`, then `cargo test --no-run` (lib rebuild plus every test link) | 68.2 s | 50.8 s (the fixtures crate rebuild included) |
| `cargo test -p piperine-solver`, with everything built | 6.25 s | 1.67 s |

The same 371 tests run in both. The gain is real: link time drops by about a quarter and run time to a quarter.

#### Tests kept (scrutiny 1)

- I extracted every `#[test] fn` from the five crates at both revisions, 699 before and 701 after. Each name keeps its count.
- The two additions are the T33 test `a_device_that_only_evaluates_reacts_and_continues` and the fixtures crate's `its_devices_pass_the_partials_verifier` (28 copies of that name now, 27 before).
- For every test I compared the assertion count and the numeric and string literals between the two revisions. 4 tests differ, and all four are the boundary edits judged under scrutiny 5:
  - `crate_declares_no_dependency`
  - `the_crate_depends_on_the_abi_crate_only`, in both analog and digital
  - `every_hand_written_device_is_in_a_partials_check`, see P5-5
  - `a_whole_read_cell_holds_an_array_view`, where only the `extern "C" fn` moved into `ArrayViews`
- Every other body change is a call-path rewrite: a free helper became `Type::method`, and `add_vsrc` became `CircuitBuilding::add_voltage_source`.
- The repoints are all `move` rows, 11 + 13 + 16 + 22 + 30 = 92. Four modules carry a full-word name rather than the former target's: `abi_sens`→`abi_sensitivity`, `adjoint_vs_sens`→`adjoint_against_sensitivity`, `sens`→`sensitivity`, `stepper_fold`→`step_fold`. Each has its `move` row, and I accept them under the full-words rule.
- `proof_ledger` passes.

#### Seeded allowances (scrutiny 2)

- At T34 (026c8d269), `test_support_shared_by_path` holds 548 rows with a summed count of 548. `allow_in_test_code` holds 243 rows with a summed count of 498, and `allow_attributes` holds 3 rows with a count of 4.
- At the base, `allow_attributes` held 246 rows with a count of 502. 243 + 3 = 246 and 498 + 4 = 502, so the move is net-zero.
- At the head, the files hold 401 rows/401 and 169 rows/352. The back-end crates have no row in either file.
- The rows are exact keys `file::item<TAB>count`, with no wildcard. `Allowance::judge` fails on a count above the real one (stale) and on one below it (unlisted), so a green guard proves the rows are exactly today's violations.
- Throwaway probes, all reverted, with `git status` clean afterwards:
  - I appended `#[allow(dead_code)] #[path = "host_set.rs"] mod probe_duplicate;` to `solver/tests/host/main.rs` and raised `piperine-lang/tests/book.rs`'s two rows to 2. Both ratchets failed, each naming the new row as unlisted and the raised row as stale.
  - I put a free `#[allow]`ed fn into `device-fixtures/src/lib.rs`. `no_free_helper_function_in_test_code` failed on it, so the fixtures crate is held to the test-code rules.

#### Judgements

- **Scrutiny 5, the fixtures dev-cycle.**
  - design.md:255 names the crate's users as "abi, analog-solver, digital-solver, solver (dev-dependency)". The fixtures crate depends on solver, so the dev-cycle is inherent to the approved design. The `DOCUMENTED_ARROWS` row and the three boundary edits are its necessary consequence.
  - Every loosening is scoped to the one name `piperine-device-fixtures`.
  - A normal (non-dev) dependency on it from a back-end crate would be a cargo cycle, and `DOCUMENTED_ARROWS` would refuse it anyway. Accepted.
  - Cost noted: `cargo test -p piperine-abi` now builds the whole back end.
- **Scrutiny 5, "each device once".** Not met: P5-2.
- **Scrutiny 5, `*-fixtures` as test code.**
  - Acceptable as a classification. It is what makes `test_only_items` and the test-code ratchets right, and `#![deny(missing_docs)]` covers the documentation rule.
  - It also removes the crate from `long_functions` (none over 60 lines today), `single_implementor_traits`, `repeated_type_names` (which would have flagged P5-2) and the module-structure rule.
  - `is_fixtures_crate` (`source_tree.rs:120`) has no unit test. Low: P5-8.
- **Scrutiny 6, `context_init`.** The reason is real. `Context::init_global` sets faer's global parallelism behind a process `Once`, and the test asserts that `Context::default()` has not done so. Any earlier solver build in the same binary would make it fail or pass vacuously. The approved T39 text said 6, though: P5-6.
- **Scrutiny 9, the code rules.**
  - There is no free function, no macro and no `#[allow]` in the new test or fixtures code (the guards are green, and the probe above shows they reach the fixtures).
  - Names pass the dictionary guard, and no new undeclared word was added (the allowances only shrank: abi 53→42, analog 120→96, digital 37→27, solver 288→216).
  - Doc quality is poor: P5-7.

#### Checks

| Check | Test | Holds |
| --- | --- | --- |
| T33: a device with `eval` only, and its `react` thunk returns `Continue` | `thunks::thunks::a_device_that_only_evaluates_reacts_and_continues` | yes. `EvalOnly` declares one reaction and writes no `react`. The test asserts `status::OK` and that nothing is committed |
| T34: `#![deny(missing_docs)]`, no free function, one `PartialsCheck` over every device, once | `device-fixtures/tests/partials.rs` `its_devices_pass_the_partials_verifier` | **no**. 27 copies plus 4 variants remain, and the check misses `digital::PulseGenerator` (P5-1, P5-5). "Each device once" and "analog-only ones with no `react`" are unmet (P5-2, P5-4) |
| T34: the two ratchets pass under `**Run suite**` | `suite::test_code::{no_test_support_is_shared_by_path,no_allow_in_test_code}` | yes, both ways (probes above) |
| T35: 2 targets, a header each, names kept, no `#[path]`/`#[allow]`/free helper; plan 2 | `target_plan`, the ratchets, the name diff | yes |
| T36: 3 targets, names kept, `support/devices.rs` gone, plan 3 | the same | yes |
| T37: 3 targets, names kept, `support/devices.rs` gone, plan 3 | the same | yes |
| T38: the three targets pass with `--test-threads=1` and the default; names kept | solver run both ways | yes on the Done-when. **no** on the What: the 27 copies did not leave, and there are no `replace` rows (P5-1) |
| T39: 7 targets, `tests/helpers/` gone, plan 7, both ways | the same | yes, against an approved text the implementer edited from 6 (P5-6) |
| T40: no row of the four crates in the three allowances | the allowance files | honestly unticked. The `tests/` rows are closed and 36 `src/` rows remain. The named owners do not carry them (P5-3) |

#### P5-1 (Medium): the 27 partials-verifier copies were not retired, and nothing owns them

- tasks.md:1166 (T38 What): "the 27 copies of `its_devices_pass_the_partials_verifier` leave with `replace` rows to the one of T34". T34's Done-when (tasks.md:1086) ticks "`its_devices_pass_the_partials_verifier`, once".
- At the head:
  - 27 copies remain in `crates/piperine-solver/tests/`, plus `its_device_passes_the_partials_verifier` in `analyses/noise_report.rs:137` and `transient/truncation.rs:222`, and `its_corner_source_…`/`its_once_faulting_device_…` in `truncation.rs:216,227`.
  - The 59 `impl Device for` in the solver's tests stay target-local.
  - `repoints/T38.tsv` has no `replace` row.
- Both boxes are ticked, and no task owns the remainder.
- Repro: `grep -rln 'fn its_devices_pass_the_partials_verifier' crates/piperine-solver/tests | wc -l` prints 27.
- Fix: either move the target-local devices into the fixtures crate and retire the copies with `replace` rows, or untick the T34 and T38 items and name an owner task with a Done-when line.

#### P5-2 (Medium): "each device once" is not met, and the M6 file was copied rather than replaced

- T34 What: "each device once" and "`solver/src/analyses/test_devices.rs` (M6)" among the sources replaced.
- The fixtures crate declares one device type several times:
  - `Resistor` 3× (`examples.rs:30`, `circuit.rs:43`, `analyses.rs:18`).
  - `Capacitor` and `VoltageSource` 3× each.
  - `Diode`, `Comparator`, `Counter`, `Timer`, `DataFlipFlop`, `Inverter`, `Recorder`, `Sampler`, `Stub`, `Faulty`, `Tracer`, `Inductor`, `NoisyResistor` and `Call` 2× each, for 18 repeated names in all.
- The three `Resistor`s are the same `I = V/r` device. They differ in the `origin` string, the default bytes and whether `∂/∂r` is declared. The commit's reason, that "merging would change behaviour", holds for the stateful digital variants but not for these.
- `fixtures/src/analyses.rs` (391 lines) is a copy of `solver/src/analyses/test_devices.rs`, which still exists and is still what `pz.rs:381` and `sp.rs:246` use. The copy's only consumer is the fixtures partials test.
- Repro: `grep -rlE '^\s*pub struct Resistor\b' crates/piperine-device-fixtures/src` lists 3 files.
- Fix: merge the pure-analog duplicates. The `test_devices.rs` side is lane K's `src/**`, so either drop `analyses.rs` until lane K repoints `pz`/`sp` to it, or give that repoint an owner line.

#### P5-3 (Medium): the T40 deferral names owners whose text does not carry it, and the dependency is circular

- T40's box (tasks.md:1219) says the 36 `test_helper_functions` rows stay open "for lane K's back-end phase, T77 to T85 (T84 for the solver analyses)". None of T77 to T85 mentions `test_helper_functions`, `#[cfg(test)]` helpers, or `test_devices.rs`.
  - T84 (tasks.md:2208) closes the **free-function** allowance of product code.
  - T78 splits `raw.rs` by section.
- T77 and the lane-K phase "Start after T40" (tasks.md:178, 2057), so T40 waits on lane K and lane K waits on T40.
- The box itself is honestly unticked.
- Rows still open: abi `raw.rs` 1; analog `convergence.rs`, `math/{faer,integration,newton_raphson,singular}.rs`, `stamp_validation.rs` 6; solver `pz.rs` 5, `sp.rs` 3, `test_devices.rs` 20, `protocol/statistics.rs` 1.
- Fix:
  - Add a Done-when line naming these rows to the owning tasks (T77 for abi, T79 or T80 for analog, T84 for solver).
  - Make T40's remaining item depend on them, or split T40 so lane K's start does not wait on its open half.

#### P5-4 (Low): 55 trivial `react` bodies survive the T33 default

- T34 What: "analog-only ones with no `react`".
- `crates/piperine-device-fixtures/src` still holds 55 `fn react(&self, _k: u32, _cx: &mut React) -> Result<Flow, Fault> { Ok(Flow::Continue) }`, for example `circuit.rs:88,159,221`. Each is exactly the new default.
- Repro: `grep -rn -A1 'fn react' crates/piperine-device-fixtures/src | grep -c 'Ok(Flow::Continue)'`.

#### P5-5 (Low): the "every device is in a partials check" guard no longer reaches the shared devices

- At the base, `every_hand_written_device_is_in_a_partials_check` scanned `tests/helpers/*.rs` with `device_impls` and required each helper device in a check.
- At the head (`solver/tests/abi_devices/abi_devices.rs:77`), it scans only the solver's `tests/`. The fixtures crate's coverage rests on the hand-written list `EveryDevice` (`device-fixtures/tests/partials.rs`), which no scan holds to the crate's `impl Device for` set.
- That list already misses `digital::PulseGenerator` (`device-fixtures/src/digital.rs:916`). Before, that device lived in digital-solver's support, where no partials check ran, so nothing regressed for it. The guard's reach is what shrank.
- Repro: `grep -c PulseGenerator crates/piperine-device-fixtures/tests/partials.rs` prints 0.
- Fix: build `EveryDevice` from a scan of the crate's `impl Device for` items, or add a test that compares the two.

#### P5-6 (Low): an approved Done-when was edited without a recorded approval

- T39's Done-when read "6 targets … Plan lowered to 6". The implementer changed it to 7 in tasks.md:1198-1199.
- The reason is sound (scrutiny 6), and C25's "75 link steps" total shifts with it, as does the new `piperine-device-fixtures 1` plan row.
- An approved task text needs the coordinator's or the user's word in a Deferred or Notes line. A silent rewrite of the criterion does not do that.

#### P5-7 (Low): tautological doc comments and a stray comment

- 147 doc comments in the fixtures crate read "The shape helper `shape`." or "The module helper `module`." (for example `circuit.rs:49,67`). They satisfy `///` on every item and say nothing, against the manual-style docs rule.
- `crates/piperine-abi/tests/thunks/thunks.rs:321` holds a leftover `// 2.0f64` as the first line of `impl ProbeCalls`.

#### P5-8 (Low): `is_fixtures_crate` is unpinned and broader than its doc

- `source_tree.rs:120` treats every crate whose name ends in `-fixtures` as test code. That matches the planned `piperine-ir-fixtures` (T63) and is fine, but no unit test pins it.
- It also removes the crate from the product-only `repeated_type_names`, `long_functions` and `single_implementor_traits` guards.
- Fix: add a unit test in `item_scan.rs`'s scenarios. A test-origin `repeated_type_names` would also have caught P5-2.

### Phase 5 round 2

**Verdict**: FAIL (one Medium finding, one Low note)
**Head**: eacc83455 on `feature/code-clarity-p5` (fix commits e49f059ea, e10dcb63e, 475feb12b, eacc83455 on 472c8c2cb)
**Verifier**: independent sub-agent (Opus; author != verifier). Same environment as round 1 (`/var/tmp/piperine-target-t`), with the guard sources touched first.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 121 passed, 0 failed |
| `cargo test -p piperine-abi` | 59 passed |
| `cargo test -p piperine-analog-solver` | 111 passed |
| `cargo test -p piperine-digital-solver` | 161 passed |
| `cargo test -p piperine-device-fixtures` | 2 passed |
| `cargo test -p piperine-solver`, and `--tests -- --test-threads=1` | 337 passed both ways |
| `cargo test -p piperine-parity` | **645 passed** over 64 result lines. Every binary's count is identical to round 1. The fixer's "449" is a counting artefact, not lost tests |
| `cargo test -p piperine --test book_inventory` | 18 passed |
| CC-09: `git diff 97d327d58..HEAD` over `docs/`, `examples/`, `tests/`, `crates/piperine-{parity,transpile,cli,api}`, `*.msl` and goldens | empty |

#### Timing of `piperine-solver`

- The run, with everything built, took 1.71 s, against 1.67 s in round 1 and 6.25 s at the base.
- `touch src/lib.rs` followed by `--no-run` took 29.7 s, against 50.8 s in round 1 and 68.2 s at the base.

#### Closure of round 1

| Finding | Closed by | Evidence |
| --- | --- | --- |
| P5-1 | 475feb12b | See below; the reconciliation holds. One replaced proof, C61, is not held by its survivor (P5R2-1) |
| P5-2 | e49f059ea, e10dcb63e | No repeated type name in the fixtures crate (`uniq -d` is empty). `repeated_type_names` now covers fixtures, with a unit test. `test_devices.rs` places the fixtures' devices (`AnalysisDevices`), and `analyses.rs` is no longer a second copy |
| P5-3 | e49f059ea | The 36 `test_helper_functions` rows are gone: the allowance falls from 1004 to 968 and none of the four crates has the file. The helpers are associated functions of `Cases` structs. No `src/` unit test changed its assertion signature. T40's first box is ticked, with the coordinator's decision recorded |
| P5-4 | e49f059ea | No `react` in the fixtures crate is the bare `Ok(Flow::Continue)` body |
| P5-5 | 475feb12b | `every_device_of_the_crate_is_in_the_list` fails on a device with no row and on a row with no device (probes below). `digital::PulseGenerator` is listed |
| P5-6 | coordinator amendment | T39 carries "Coordinator amendment (user AFK, pending review)" |
| P5-7 | eacc83455 | 0 "helper `…`" docs remain, and the docs name what the item is. The stray `// 2.0f64` comment at `thunks.rs:321` is gone |
| P5-8 | e10dcb63e | `item_scan.rs` `a_fixtures_crate_is_test_code_and_a_product_crate_is_not` pins `is_fixtures_crate`, including the negative `piperine-fixtures-core` |

#### Tests removed, reconciled

- `piperine-solver` lost 35 tests and gained 1 (`every_hand_written_device_lives_in_the_fixtures_crate`): 371 − 35 + 1 = 337.
- The 35 removed tests are:
  - the 27 `its_devices_pass_the_partials_verifier` copies;
  - 4 variants: `its_device_…` ×2, `its_corner_source_…` and `its_once_faulting_device_…`;
  - `the_fixture_devices_pass_the_partials_check` (array_windows);
  - `every_helper_device_passes_at_generic_points`;
  - `every_hand_written_device_is_in_a_partials_check`;
  - `a_check_of_another_module_does_not_count`.
- `repoints/T38.tsv` and `T39.tsv` hold 15 + 20 = **35** `replace` rows, one per removed test. The brief said 36 rows; there are 35, and they match exactly.
- `piperine-device-fixtures` gained `every_device_of_the_crate_is_in_the_list`.

#### The partials checks reproduce on the same points

Each held point of the old copies is carried over unchanged as a `Check::Holding` or `Check::Fixtures` row:

| Device | Check | Point or fixture kind |
| --- | --- | --- |
| FlakyC | `Holding` | `(0,3,0.0)` |
| AcFault | `Holding` | `(0,1,0.0)` |
| Collapsible | `Holding` | `(0,0,1e3)` |
| LateOscillator | `Holding` | `(0,2,0)` |
| JumpOscillator | `Holding` | `(0,3,0)` |
| LateSource | `Holding` | `(0,3,0)` |
| OpenAboveDc | `Holding` | `(0,2,0)` |
| StepSource | `Holding` | `(0,5,0)` |
| FaultOnce | `Holding` | `(0,2,0)` |
| NanSource | `Fixtures` | `NonFinite` |
| Oscillator | `Fixtures` | `Impure` |
| AlwaysLimited | `Fixtures` | `AlwaysLimited` |

- Every other old copy called `verify_every_function` at the generic points, and its devices are `Check::Generic` rows.
- The 30 devices of `every_helper_device_passes_at_generic_points` are all `Generic` rows, under their merged names: the mixed copies became `digital::*`, `BitDigitalToAnalog` and `ConductanceTracer`.
- The exemptions are the round-1 set minus `bad_limit`, which now builds a raw module and has no `impl Device`. Each exemption carries a reason.
- `every_device_function_passes_the_partials_verifier` (the `Verdict::Exact` table) is kept.
- The list has 128 rows.

#### Merges and the two data changes

- Across every test that kept its name, I compared assertion counts, numbers and strings between ef7a2da28 and HEAD.
  - 29 tests differ, each only by losing a string literal.
  - Every lost literal is a module name in a construction that moved to the fixtures crate, such as `module::<Diode>("Diode")`.
  - No assertion, number or message changed.
- `circuit` ORIGIN changed from `"abi_devices.rs"` to `"abi.md:11"`. No test or product file names the old string. `boundary/plan.rs` asserted `abi.md:11` on the former `examples::Resistor`, and that assertion is unchanged.
- The merged `mixed::Comparator` watches changed from `rise`/`fall` to `up`/`down`. No solver, api or parity test reads a watch name of a fixtures device. The `"rise"` in `api/tests/options.rs:350` belongs to that crate's own device, and `assembly_watch.rs:346` builds its own.
- The digital merges also change the module name, for example `"Timer"` to `"timer"`. They bump the same thread-local counter keyed by the same device name, so `ReactionCounts::of` call sites are unchanged.
- Conclusion: fixture data only, with no user-visible output.

#### Probes (throwaway edits to `device-fixtures/tests/partials.rs`, each reverted; `git status` clean)

| Edit | Result |
| --- | --- |
| Delete the `circuit::Resistor` row | `every_device_of_the_crate_is_in_the_list` FAILED: "devices no row of EveryDevice names: [\"circuit::Resistor\"]" |
| Add a row labelled `circuit::Ghost` | FAILED: "rows whose device is gone: [\"circuit::Ghost\"]" |
| Keep the label `circuit::Resistor` but give the row `circuit::Capacitor::module()` | **both tests pass**, so the Resistor is never checked (P5R2-1) |

#### P5R2-1 (Medium): C61 "a check of another module does not count" is re-pointed to a test that does not hold it

- `a_check_of_another_module_does_not_count` planted a label naming `Foo` over `Bar`'s module and asserted that `Foo` stays unchecked (HYG-16 AC 3; `solver-hygiene/verification.md:112` judged it on exactly that).
- The `replace` row moves it to `every_device_of_the_crate_is_in_the_list`, and `solver-hygiene/tasks.md:1193-1194` now proves C61 with that test.
- That test compares labels with the scanned `impl Device for` names only. A row's `module` is never tied to its label. The third probe shows a row labelled `circuit::Resistor` that checks the Capacitor's module, which leaves the Resistor unchecked with every test green.
- C60 ("in a partials check of its **own** module") has the same gap.
- Fix: derive each row's label and module from the one type, for example a `ListedDevice::of::<T: Device>(check)` built on `std::any::type_name::<T>()` and `T`'s own `module()`. Alternatively, assert that each row's `module` is the module its label's type builds, and plant the probe-3 case as a test.

#### Note (Low, not blocking)

- `BadLimit` (`analog.rs:170`) and `Rogue` (`digital.rs:877`) assemble raw modules by hand, without `impl Device`, so `DeviceScan` cannot see them.
- Both are deliberate rule-breakers, so leaving them unlisted is right. The scan's doc should say that it only reaches `impl Device` devices.

### Phase 5 round 3

**Verdict**: PASS (one Low note, not blocking)
**Head**: 7009c644d on `feature/code-clarity-p5` (fix commit 7009c644d on 8e15d6703)
**Verifier**: independent sub-agent (Opus; author != verifier). Same environment as before, with the guard sources touched first.

#### Gates

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-device-fixtures` | 4 passed: `its_devices_pass_the_partials_verifier`, `every_device_of_the_crate_is_in_the_list`, `a_check_of_another_module_does_not_count - should panic`, `a_row_takes_its_label_from_its_type` |
| `cargo test -p piperine-solver` | 337 passed |
| `cargo test -p piperine-repository-guards` | 121 passed (`proof_ledger` included) |

#### Closure of round 2

| Finding | Closed by | Evidence |
| --- | --- | --- |
| P5R2-1 | 7009c644d | Each row is built as `ListedDevice::of::<T>(module, check)`, with the label taken from `type_name::<T>()`. `of` asserts `ptr::eq(module.prototype_ptr(), T::prototype())`. `a_check_of_another_module_does_not_count` is `#[should_panic(expected = "holds the module of another device")]` and plants round 2's repro (`of::<circuit::Resistor>(circuit::Capacitor::module())`). The C61 proof (`solver-hygiene/tasks.md:1194`) and the T38 `replace` row point at it |

#### Judgements

1. **The prototype pointer ties a row to its type, with one harmless exception.**
   - A throwaway test collected `prototype_ptr` over all 128 rows and found 127 distinct pointers.
   - The one shared prototype belongs to `solver_devices::lifecycle::{Counted, Failing}`. Both return `LifecycleShapes::shared()` (`solver_devices/lifecycle.rs:31,51`).
   - `of::<Counted>(Failing::module())` is accepted, which is a false pass. It is harmless: that shape has 0 functions, so `PartialsCheck::run` returns before checking anything for either device, and no function can go unchecked by the swap.
   - A device whose instance shape varies (for example `Collapsible`) is still tied correctly. Its module's prototype is its type's static prototype, and the check runs on the shape that the module's own `create` returns.
2. **The `#[should_panic]` test fails for the right reason.**
   - `expected` names the assertion's message, and only `of`'s assertion carries that text. A panic for another cause would fail the test.
   - As a throwaway, I replaced the assertion with `let _ = own;`. The test then FAILED ("should panic ... FAILED"), so it holds the rule.
3. **C60 and C61 are honestly proved.**
   - C61 ("a check of another module does not count") is the planted swap in the `#[should_panic]` test.
   - C60 ("every hand-written device is in a partials check of its own module") is `every_device_of_the_crate_is_in_the_list`. It builds every row through `of`, so it fails on a wrong module as well as on a missing or stale row.
   - The `sees` matcher of `check_proofs.py` requires the proof's words in order on one line. It accepts the printed `test a_check_of_another_module_does_not_count - should panic ... ok`.

All the probes were reverted, and `git status` is clean.

#### Note (Low, not blocking)

- **R3-1.** `Counted` and `Failing` share one prototype, so the type-to-module tie cannot tell them apart.
- No check is lost today.
- Fix: give `Failing` its own static shape, or assert in `every_device_of_the_crate_is_in_the_list` that the rows' prototype pointers are distinct.

### Phase 7 (B6a Owners in `pom/`, and the front end's small defects, T47 to T52)

**Verdict**: PASS (no Medium or High finding; seven Low findings and three notes)
**Head**: ed23b656a on `feature/code-clarity-p7`, base 4e027c56b.
**Verifier**: independent sub-agent (Opus; author != verifier). Sonnet wrote T47–T52. I reran the gates myself, one at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, after touching `crates/piperine-repository-guards/src/*.rs`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 117 passed, 0 failed |
| `cargo test -p piperine-lang` | 84 result lines, 1 439 passed, 0 failed |
| `cargo test -p piperine-numbers` (`purity` included) | 10 result lines, 22 passed, 0 failed |
| `cargo test -p piperine-api` (`host_patterns` included) | 28 result lines, 307 passed, 0 failed |
| `cargo test -p piperine-project` | 7 result lines, 53 passed, 0 failed |
| `cargo test -p piperine-cli` (twins included) | 12 result lines, 144 passed, 0 failed |
| `cargo test -p piperine-parity` | 64 result lines, 645 passed, 0 failed |
| `cargo test -p piperine-transpile --test golden` | 7 passed, 0 failed |
| `cargo test -p piperine --test book_inventory` | 18 passed, 0 failed |

#### Checks

| Check | Test or probe | Holds |
| --- | --- | --- |
| CC-09 behaviour: `DynamicInteger` (T51) | `diff` of the base `lang/src/elab/consts/integers.rs` against the head's `numbers/src/dynamic.rs` | yes. The only differences are the module `//!` line, three `use piperine_numbers::…` → `use super::…`, and `pub(in crate::elab)` → `pub` on 31 items. No body line changed, so every integer result is the old one. `tests/purity.rs` passes with the new file. `dynamic.rs` is not in `transpile/src/rt.rs`'s `NUMBER_FILES`, so generated code does not move |
| CC-09 behaviour: E0702 text (T52) | A side-by-side read of the base `api/src/logic_pattern.rs::parse` against the head's `LogicPattern::parse_with_width` + `Failure::logic_pattern`, with my own cases (`""` at width 4, `" 10xz "`, `10X1`, `10xz1`) | yes, byte-identical. Both trim the text and check the character before the length. Both accept only lowercase `0 1 x z`, and the level count equals `chars().count()`. The two format strings are the same character for character, including `(§22.1.4)`. `what` was not dropped. It moved from `parse` to `Failure::logic_pattern(fault, text, width, what)`, and both host call sites (`host.rs:88`, `param_text.rs:110`) pass the same `what` as before (`the port \`{port}\``, `` `{label}` ``) |
| CC-09 behaviour: the pin bytes (T52) | Read of the base and head `bytes` | yes. The same plane layout, with `PatternLevel::{Zero,One,Z,X}` in place of `'0' '1' 'z' _`. `CellShape::logic_planes` is the old `planes_of`, verbatim. `host_patterns` passes unedited in its assertions |
| CC-09 behaviour: out-of-range float (T52) | Read of the two removed blocks against `LiteralText::is_out_of_range` (`override_text.rs:36`) | yes. The infinite class and the spelled `inf`/`infinity` (sign-stripped, lowercase) predicate are the same expression the elaborator and the host each wrote |
| CC-09 behaviour, whole front end | lang (unedited assertions), the CLI twins, parity, transpile goldens, `book_inventory` | yes, all green (table above) |
| Owner lines closed by earlier deferrals | `grep` over `crates/`, `docs/`, `tests/` | yes. `DeferReason::InferredGenerics`, `Ty::has_repr`, `GenericParam::default_type` and `BinaryFormat::round_integer` have no definition and no use, and their `docs/pom` rows are gone. The api `LogicPattern` file is deleted. `piperine_api::LogicPattern` is now a re-export of `piperine_lang::types::LogicPattern`. `numbers::Limbs` has a `kept:` verdict (see P7-1) |
| `inventory_types_in_two_crates` empty | `ls allowances/*/inventory_types_in_two_crates.tsv`; `boundaries/inventory_types.rs` | yes. Both files are deleted, and the guard's `OWNERS` (`LogicPattern`→lang, `DynamicInteger`→numbers, `Backend`→api) passes with no allowance |
| `ShapeCheck` → `DeclarationShapeCheck` (T48) | `data/owners.tsv:19`, `resolve/shape.rs:16`, `transpile/src/shape_check.rs:10` | yes, honest. `piperine-transpile` already declares a public `ShapeCheck`, and the inventory guard would have flagged a second one. The renamed row names a real type with a `run` method that owns the pass. No row was dropped, because `NameResolution`, `MemberResolution` and `LeafResolution` still sit next to it. The four `owners` allowance rows they replace are deleted |
| Impls away from their type: `Lowerer`, `Decl` | `lower/mod.rs` + `lower/lowerer.rs`; `reflect/mod.rs` + `reflect/handle.rs`, `module.rs`, `nature.rs`, `behavior.rs` | yes, it meets the owner intent. Each struct is declared once, in the `mod.rs` of the family whose files extend it, and every impl sits in a child file of that module. A struct in `lowerer.rs` or `handle.rs` would put `body.rs`/`items.rs`'s `impl Lowerer` and `module.rs`'s `Decl::as_module` beside it rather than below it, which is what the guard measures. Each `mod.rs` `//!` names the file that holds the core impl. Both `mod.rs` files are under the 60-line ceiling |
| SPEC_DEVIATION comments (T49) | `msl-pom/design.md` diff; `msl-elab/spec.md:151` | partly; see P7-6. The two `pom` ones were design-text divergences (`QuantityRole` because `Quantity` is taken in `pom`, and `ModLayout`'s `is_root`). Amending the feature's design text is the closure that T31's approved text and design.md:612 name, and these are designs that could not be built as written, not a deviation from the spec. They are fixed. The third, in `tests/elab_unlowered.rs`, is a spec-level divergence (ELAB-06 AC 3 says `P0001`, the code gives `E0320`). Its comment now cites amendment (d), which predates this phase. That relabels it; it does not fix it |
| `suite_hygiene` registry → 0 | `suite_hygiene.rs` diff | stricter, not weaker. The registry now returns `None` for every path and the count is 0, so any `mod.rs` over 60 lines fails. The removed "the walk reaches the three registered files" assertion only existed to prove the exemptions were visible; the `> 10` floor still guards blindness. Leftovers are in P7-3 |
| Test edits are call paths only | `git diff 4e027c56b..HEAD -- '*/tests/*'` | yes. `is_crate_name` → `CrateGraph::is_crate_name` (3 sites and the `use`); `LogicPattern::parse(t, w, what)` → `parse_with_width(t, w)` plus `Failure::logic_pattern` in the error arm; one comment in `elab_unlowered.rs`; the hygiene registry. No assertion, literal or expected value changed. `BodyWalk::new(design)` is `pub(crate)`, so tests do not call it |
| Allowances only delete or move | Row multiset diff by item name of `allowances/` and `worklists/` | yes. `free_functions` −86, `owners` −6, `undocumented_items` −26 net (every `+` row is a moved item with a deleted twin), `undeclared_words` −11 net (the four `decl` rows sum 14 → 14, `imports.rs` 1 → `context.rs` 1, and `from_i128`/`to_i128` move lang → numbers), `repeated_type_names` −1 lang/−1 api, `crate_docs` −1, `impls_away` 1 renamed, `long_functions` 2 renamed (see P7-7) |
| `test_only_items` reflection rows "kept" | `grep` of each of the 15 methods in `docs/pom/reflection.md` | yes. Each one has its own method row (for example `is_binding` at :900, `bundle_view` at :782, `is_intrinsic` at :460, `struct_named` at :70, `is_pub` at :251). They are documented public reflection API with no in-tree consumer yet, which is the honest verdict for a library surface |
| No free fn, no macro, no `#[allow]`, no `#[expect]` in new code | `grep` of the `+` lines under `crates/*/src` | yes, none. The 5 `unreachable!` are moved from `reflect/hardware.rs` (5 removed, 5 added) and sit on handle-kind invariants, not on user input |
| No `unwrap` on user-input paths | same grep | yes. `dynamic.rs` uses `unwrap_or_default` on `minus` results that are non-negative by construction, as before |
| Full words, `///` on new items | read of `BodyWalk`, `NameResolution`, `MemberResolution`, `LeafResolution`, `DeclarationShapeCheck`, `Classifier`, `PatternFault`, `Failure::logic_pattern`, `CellShape::logic_planes`, `LiteralText::is_out_of_range`, `CrateGraph::is_crate_name` | yes. Every new item is documented and spelled in full (`expression_children`, `statement_own_expressions`, `descendants_depth_first`). The undocumented `Decl::{new,id,design,kind}` and `Lowerer` fields are moved code that keeps its rows |
| Every public path of `piperine_lang::pom` unchanged (T50) | `pub use` lines of base `reflect/mod.rs` against head | yes for T50: the same names are re-exported from `pom`. T49 removed `pom::is_crate_name` (it is now `CrateGraph::is_crate_name`); that is the intended free-fn removal, and every caller was edited |
| Commits, one per task, `tasks.md` in each | `git show --stat` | yes |

#### P7-1 (Low): `Limbs` is kept, but its reason is not written on the trait

T51's Done-when reads "the trait is removed, or kept with its reason written on it (T32)". The verdict exists only in `worklists/single_implementor_traits.tsv:2`. The trait's doc at `crates/piperine-numbers/src/limbs.rs:9` still says only "Arithmetic on a magnitude held as little-endian `u64` limbs." Compare `In` (`msl/parser/base.rs:97-101`) and `NetRead` (`solver/src/protocol/step.rs:18-19`), which carry their reason on the item. Repro: `grep -n -B3 'pub trait Limbs' crates/piperine-numbers/src/limbs.rs`. The row also says "the file is embedded verbatim" as if that blocked the edit. It does not: no transpile golden holds the text of `limbs.rs` (`grep -rl 'Arithmetic on a magnitude' crates/piperine-transpile/tests` is empty), so one `///` line on the trait closes this.

#### P7-2 (Low): `docs/pom/model.md` still documents the free `is_crate_name`

T49 removed `piperine_lang::pom::is_crate_name` and made it `CrateGraph::is_crate_name`. `docs/pom/model.md:266` (`InvalidName` unless `is_crate_name(name)`) and `:270` (`` `is_crate_name(name: &str) -> bool` is true for … ``) still describe a free function. It should be a row of the `CrateGraph` method table above it. Repro: `grep -n is_crate_name docs/pom/model.md`.

#### P7-3 (Low): `suite_hygiene.rs` keeps dead scaffolding after the registry emptied

These are in `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs`:

- At :91-92 the comment is two half-sentences spliced together ("so the floor is 10; the walk / no `mod.rs` is registered as oversized any more").
- The `registered_oversized_mod_rs` doc at :102-111 still says "Two remain …", although the registry is now empty.
- The registry itself is `fn registered_oversized_mod_rs(_path: &str) -> Option<&'static str> { None }`, a function whose parameter is ignored.

The guard is stricter, as it should be. Only the text and the dead registry are wrong. Either keep the registry as a documented empty table or delete it and the two calls in `mod_rs_declares_only` (:692, :698), together with the `exempted` count.

#### P7-4 (Low): "no existing test edited" boxes and commit bodies are untrue as worded (P6-4 again)

- T48 and T50 tick "`cargo test -p piperine-lang` passes with no existing test edited", and their commit bodies say "No test edited", yet each edits `tests/suite/suite_hygiene.rs`.
- T49's box says the same, while its commit edits `lang/tests/pom_crates.rs` and `lang/tests/elab_unlowered.rs`. Its body does say so.

Every edit is a call path, a comment or the exemption registry the task required deleting, so the substance holds. The wording does not.

#### P7-5 (Low): the deferral boxes of T30 and T32 stay unticked although Phase 7 closed them

`tasks.md:992` (T30: "The other 4 (`round_integer`, `GenericParam::default_type`, `Ty::has_repr`, `DeferReason::InferredGenerics`) are removed by T51, T50, T49 and T48") and `tasks.md:1038` (T32: "no open row: `lang::In` (T43) and `numbers::Limbs` (T51)") are still `[ ]`. Their closing tasks have landed (T32's row waits on P7-1). Repro: `sed -n '992p;1038p' .specs/features/code-clarity/tasks.md`.

#### P7-6 (Low, for the user): ELAB-06 AC 3 is relabeled, not fixed

`crates/piperine-lang/tests/elab_unlowered.rs:82` replaced `SPEC_DEVIATION (ELAB-06 AC 3)` with "ELAB-06 AC 3 is met earlier than written (msl-elab spec, amendment (d))".

- The criterion (`.specs/features/msl-elab/spec.md:169`) still says a placement that sets `m`/`dtemp` is `P0001`, while the code returns `E0320` from the front end.
- Amendment (d) (`:151`) was accepted by an orchestrator "under the user's standing delegation", not in the user's words.
- Under the project rule (code follows spec; a divergence is a defect, never an accepted documented state), the comment change only moved the record.

This comment was not one of M5's nine, the amendment predates this phase, and the model is still refused with no `Ir`. It is not a regression of this phase. The user should decide whether to fix the code (`P0001` at the placement) or rewrite AC 3 itself.

#### P7-7 (Low): two renamed `long_functions` rows with no verdict (P6-3 again)

`worklists/long_functions.tsv` renamed `pom/index.rs::::build` → `IndexBuilder::build` and `pom/resolve/mod.rs::::run` → `NameResolution::run`, both still `-`. Both are appended at the end of the file, out of path order (:132-133). design.md:412 asks each task to give its files' rows a verdict.

#### Notes (not findings)

- **The `piperine-api` public surface moved in T52.** `pub mod logic_pattern` is gone. `piperine_api::LogicPattern` is the lang type, so `parse` now takes one argument and returns `Result<_, char>`, and `planes_of` became `CellShape::logic_planes`. A host that called the old `parse(text, width, what)` fails to compile; it does not misbehave silently. Nothing in `docs/`, the Book or Python names it. It is a consequence of "declared once", and the commit body states it.
- `pom/resolve/classify.rs:189`: the doc of `Classifier::run` is indented 8 spaces instead of 4. This is cosmetic.
- `Classifier` holds `design` only. T47's "holds the `Ctx` they thread" reads loosely: the base functions threaded `design: &Design`, not a `Ctx`, so this is correct.

#### Phase 7 findings

| Finding | Severity | Status |
| --- | --- | --- |
| P7-1 `Limbs` reason not on the trait | Low | open |
| P7-2 `model.md` documents a free `is_crate_name` | Low | open |
| P7-3 `suite_hygiene` dead registry and stale comments | Low | open |
| P7-4 "no existing test edited" untrue as worded (T48–T50) | Low | open |
| P7-5 T30/T32 deferral boxes unticked | Low | open |
| P7-6 ELAB-06 AC 3 relabeled, not fixed | Low | open (user decision) |
| P7-7 two `long_functions` rows renamed with no verdict | Low | open (debt to the closing task) |

### Phase 8 (B5a Owners in ir, plan, transpile, interp, project, api, T53 to T62)

**Verdict**: FAIL (two Medium findings, four Low)
**Head**: 481df5ac3 on `feature/code-clarity-p8`, base 97d327d58
**Verifier**: independent sub-agent (Opus; author != verifier). No `proofs.md` exists yet, because `check_proofs.py` runs after T155. This round reran the phase gates itself, one at a time, with target dir `-d`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, then filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (all targets) | 117 passed (lib 50, boundaries 20, suite 27, worklists 5, ownership 5, proof_ledger 4, documentation 2, naming 2, structure 2) |
| `cargo test -p piperine-ir` | 162 passed |
| `cargo test -p piperine-plan` | 68 passed |
| `cargo test -p piperine-transpile` (the `golden` target included) | 172 passed |
| `cargo test -p piperine-interp` | 72 passed |
| `cargo test -p piperine-project` | 53 passed |
| `cargo test -p piperine-api` | 307 passed. The first run stopped on a missing `carrier_array_storage` test binary in the shared target dir (removed under it, not a test failure); the rerun is green |
| `cargo test -p piperine-cli` (the `twins` target included) | 144 passed |
| `cargo test -p piperine-parity` | 645 passed |
| `cargo test -p piperine --test book_inventory` | 18 passed |
| `cargo test -p piperine-lang`, in full (T55 edited `elab/place.rs` and `elab/resolvers.rs`) | 1 439 passed, 0 failed |
| CC-09: `git diff 97d327d58..HEAD` over goldens, twins, `docs/`, `examples/`, `.msl`, `tests/` and `crates/piperine-parity` | empty |
| CC-09: `piperine check` and `piperine run` at the base and the head, 22 scenarios over a copy of `examples/rc` | identical, but for one line: the base printed `compiling run \`op\` (top Step) with rustc` and the head did not. The base ran first, and the head hit its compile cache, whose key is the SHA-256 of the generated source (`transpile/src/transpiler.rs:136`). So the hit itself shows the generated Rust is byte-identical. The scenarios cover `check` and `run` on: the good project (`op` and `step` on both backends); 9 run-request faults (two grids, a negative `reltol`, a foreign key, an unknown analysis, a missing `stop`/`wrt`, a step away from `to`, `temp` below absolute zero, `maxrounds` 0); a bad param path; a manifest with a bad version and an unknown key; two faulty run tables; a bad git `rev`; a type error; an unresolved import |

#### Behaviour (CC-09)

- **`Ir::check` order (T53).** The base ran, in one `Checker`: `ids`, `instances`, `resolutions`, `structure`, `paths`, `types`, `type_arena`, `aggregate_constants`, `composite_params`, `code`, `discrete`. The head runs `IdCheck::run` (`references`, `instances`, `resolutions`, `structure`, `paths`), then `TypeCheck::run` (`declared_types`, `type_arena`, `aggregate_constants`, `composite_params`, `code`), then `ClassCheck::run` (the base `discrete`, with the event, derivative-tolerance and commit loops as methods, called in the base order). All three report into one `BrokenInvariants` list (`check.rs:59-66`), so the order of the findings is the base order. I compared base `discrete` with `ClassCheck::run` line by line: the same loops, the same messages, the same order. The ir tests are unedited by T53.
- **Generated Rust (T58).** No golden, twin or Book file changed. The moved unit tests of `print/value.rs` differ from the base only in the type name (`ValuePrinter` → `ExpressionPrinter`, 5 lines).
- **`Session` (T61).** The `pub fn` set of `session.rs` plus `session/*.rs` is identical to the base `session.rs`. `open_announced` resolves, refuses and binds in the base order; the backend choice moved to `Session::bind` unchanged. `Session::analysis` dispatches to the eight runners with the same arguments.
- **The run request (T62).** The `pub`/`pub(crate)` item set of `request.rs` plus `request/*.rs` is identical to the base. `Keys::spec` checks in the base order: `analysis`, the analysis's key list, foreign keys, `check_options` (tolerances, `temp`, whole bounds, `simparam`), then one reader per analysis, each with the base checks in the base order.

#### Checks

| Check | Test | Holds |
| --- | --- | --- |
| T53: same errors, same order; the file's `long_functions` rows have a verdict | ir targets, unedited; the pass order above | yes. The 7 `check.rs` rows are gone because the functions are now short |
| T54: printed IR byte-identical | ir text tests, unedited | yes. One verdict is not true (P8-6) |
| T55: every `model::…` path compiles; 6 of 7 `build.rs` panics typed | the build; ir, interp, plan, transpile targets | yes for the 6 sites. The 7th has no owner (P8-1). The error path has no test (P8-5) |
| T56: dependency tests unedited; rows have a verdict | ir targets | yes, but the split adds 3 allowance rows (P8-3) |
| T57: plan tests unedited; `BodyPlan::new`'s row `split` | plan targets | yes. `Digital::functions` stays `-` (P8-2) |
| T58: goldens byte-identical; the test-path exception | `golden`; a normalised diff | yes |
| T59: interp tests unedited; crate doc says Q10 | interp targets; `interp/src/lib.rs:6-9` | yes. `Walk::form_name` stays `-` (P8-2) |
| T60: no free-function row; cli and api follow | ownership guards; a normalised diff | yes. `ProjectRoot` departs from the design's table (P8-4). The `manifest.rs` rows stay `-` (P8-2) |
| T61: `Session`'s public methods unchanged | the `pub fn` diff above | yes |
| T62: no free-function row; request tests unedited | ownership guards; `request.rs` tests | yes. `Source::key` stays `-` (P8-2) |

#### P8-1 (Medium): the 7th `build.rs` panic has no owner

`crates/piperine-ir/src/build.rs:220-228`, `IrBuilder::body_data`, still panics: `panic!("body id {} out of range ({count} bodies)", ...)`. T55's box says "(open, not owned by a later task) ... reported to the coordinator". The box is honestly unticked.

But Phase 4 round 2 closed P4-3 on the ground that T55 owns all 7 sites, and T26's open box still reads "(deferred to T55)". The deferral now points at a task that hands it on to nobody. No later task names `build.rs`, `body_data` or `BuildError` (`grep -n` over tasks.md: lines 887-907 for T26 and 1572-1573 for T55 only). T152 checks allowances and worklists, not panics.

The reason holds: 23 `body_data(` calls sit behind 22 builder methods (`carrier`, `drive`, `event`, ...), and about 30 callers are in `piperine-lang/src/elab/{carriers,resolvers,body,children}.rs`, which is lane F's code.

**Fix**: give it an owner in lane F's elab phase, for example T96 (`DigitalLowering`, which moves the carriers, drives, events and resolvers files that hold most callers) or T99 (the last elab task), coordinated with lane K for `ir/src/build.rs`. Point T26's and T55's boxes at that task.

#### P8-2 (Medium): five long-function rows of this phase's files have no verdict

design.md:412 reads: "each task above gives the rows of its files a verdict, `split` or `kept: <reason>`". At the head these rows of T57/T59/T60/T62 files are still `-` (`worklists/long_functions.tsv`):

| Row | Lines | Task | Recorded |
| --- | --- | --- | --- |
| `plan/src/digital/reactions.rs::Digital::functions` | 83 (`:109`) | T57 | "Left open: no owner" |
| `interp/src/walk/diagnostics.rs::Walk::form_name` | 64 (`:36`) | T59 | commit body only ("moved") |
| `project/src/manifest.rs::Walk::dependency` | 84 (`:263`) | T60 | nowhere |
| `project/src/manifest.rs::Walk::package` | 74 (`:349`) | T60 | nowhere |
| `api/src/request/run_table.rs::Source::key` | 82 (`:56`) | T62 | commit body only ("still over 60 lines, `-`") |

`form_name` is a one-line-arm table of `Expr` names and could be `kept: one arm per variant` today. T152 will refuse any open row at the close, so leaving them pushes the work to the closing task, which has no budget for splits.

Repro: `grep -E "reactions.rs|diagnostics.rs|manifest.rs|run_table.rs" crates/piperine-repository-guards/worklists/long_functions.tsv`.

**Fix**: give each row its verdict in this phase (`split`, or `kept: <reason>`), or name an owner task in its Done-when.

#### P8-3 (Low): T56 adds three allowance rows

The `undeclared_words` growth is mostly net-zero, because a name is counted once per declaration per file. I summed every allowance file's counts per name, commit by commit (base 97d327d58 to each task's commit). Every file is flat or lower except one:

- T56 (d2ac33137), `allowances/piperine-ir/undeclared_words.tsv`: `ats` 1→2, `etols` 1→2, `ttols` 1→2.

Those are three new declarations: the fields of the new `EventSources` (`crates/piperine-ir/src/deps/walk/roots.rs:17-23`), which repeat the abbreviations of `BodyDeps` (`deps/results.rs:38-42`). That is new allowance, not a move. Other growth in row count (api 72→77, ir 162→171 in T55) is the same declarations under new file keys, and the sum is unchanged (api 82→82).

The commit body's "a name or field now counted once per file, 20 rows became 28" hides the three new ones.

**Fix**: name the new fields in full words (`time_tolerances`, `error_tolerances`, `times`) and drop the three rows. Leave `BodyDeps` for B9/B10.

#### P8-4 (Low): `ProjectRoot` departs from the design's owner table, recorded only in a commit

`data/owners.tsv` is "the owner table of design.md" (tasks.md:419, T6). design.md:405 and T60's text still name `Project`, and T60's tasks.md entry has no note. Only the commit body explains the change.

The reason is sound. `piperine-api/src/project.rs:40` declares `Project`, and `repeated_type_names` refuses a second one.

The rename does not hide a missing owner. `ProjectRoot` holds `find_root` and `load`, which are exactly the two F12 functions (`find_project_root`, `load_project`) the design gave `Project`. `every_owner_of_the_design_exists_and_has_its_methods` passes on it. Only T152 ("`owners.tsv` matches the tree") is meant to reconcile the table, so a task may change it only when it records the departure.

A note, not part of the finding: `Resolver`, `GitCheckout` and `ProjectRoot` are field-less unit structs (`resolver.rs:190`, `git.rs:29`, `lib.rs:20`). The free functions became associated functions of a namespace. That matches the design's owner list but holds no state; `Resolver` could own its `Options`.

**Fix**: amend design.md:405 to `ProjectRoot` with the reason, and add a one-line note to T60.

#### P8-5 (Low): `BuildError` has no test of its error path

None of the four variants is constructed by a test. Every test call takes `.unwrap()` on the success path.

Each `Err` arm is read-proven: `resolve_net`, `bind_nets`, `bind_reached_node` and `bind_reached_net` (`build.rs:556-606`) return the variant before any write. `Display` (`build/error.rs:21-30`) prints the base panic texts verbatim. The 5 lang sites route `Err` to `Elaboration::internal_error` (P0004, `elab/elaborator.rs:332`).

No source can reach those arms: the ids come from the same builder. T26's Done-when asked for "a test per crate [that] builds the offending `Ir` through `IrBuilder` and reads the error", and that standard is not met for ir.

**Fix**: one `#[cfg(test)]` unit test in `build.rs` that calls `bind_nets(InstanceId(99), ..)` on an empty builder and asserts `Err(BuildError::InstanceOutOfRange { .. })`, with its `uncited_tests.tsv` row. Or state in T55 that the path is proven by reading only.

#### P8-6 (Low): one `kept: one arm per variant` verdict is not true

`crates/piperine-ir/src/print/expression.rs:118` `Printer::stmt` (80 lines) carries `kept: one arm per variant`. Its `Stmt::Trace` (`:163-178`) and `Stmt::Emit` (`:179-196`) arms are 16-line loops with a nested `match`, nearly the same loop twice. design.md:412 accepts "an exhaustive `match` with one-line arms" as a reason, and these arms are not one line.

The other three new `kept` rows (`Printer::expr`, `Printer::form`, `Walk::leaf_value`) are tables of one-line or closure arms, and I accept them. `ExpressionPrinter::piece` (133 lines) is borderline: a few multi-line arms (`Math`, `Block`, `SessionParameter`).

**Fix**: one method for the field list (`fields(next, fields, name_of)`) shared by both arms, or the verdict `split`.

#### Test edits, cross-lane edits, ledger

- **Normalised diff of every test edit** (23 files). I removed `.unwrap()`, mapped `ExpressionPrinter`→`ValuePrinter`, `Resolver::resolve`→`resolve`, `ProjectRoot::{find_root,load}`→`{find_project_root,load_project}` and `GitCheckout::normalize_url`→`normalize_url`. What remains is import lines and the `git::` qualifier on three `normalize_url` calls. No assertion, message or setup changed. The type-path exception named for T58 is used in `transpile/tests/{aggregates,control,generics,number_widths}.rs`, and T60's in `project/tests/{git,lock,paths,project}.rs`.
- **T55 `.unwrap()`s** are in test files only. The count of `unwrap`/`expect` in `src` of ir, plan, transpile, interp, project, api and lang is identical at base and head (0/4/45/24/0/49/18).
- **T55 cross-lane edits.** `elab/place.rs` has 3 sites and `elab/resolvers.rs` 2. Each is `if let Err(error) = self.ir.<call>(..) { self.internal_error(&error.to_string()); }`, which is a call site only, routed to P0004. They are recorded in T55's Done-when and commit body.
- **Ledger (T58).** `ir-rust/tasks.md` C4 and C67 now name `print::expression::tests::{an_unsupported_form_is_named_with_path_and_origin,a_type_rust_lacks_is_refused_by_name}`. Both tests exist in `print/expression.rs`'s test module, and `proof_ledger` passes. The two `uncited_tests.tsv` rows moved with the same text. The older `print::value` mentions in `ir-rust/{proofs,verification}.md` and `msl-fixes/*` are historical records.

#### Code rules on new code

- **Free functions.** No new free function in `src`: the four `fn` at column 0 of `print/expression.rs:1111-1342` are inside test strings.
- **Docs.** Every new type and method has a `///`. Fields of the new private structs (`Rules`, `EventSources`, `DriveSources`) and of `BuildError`'s variants do not; the guard does not count fields.
- **Suppressions and macros.** No `#[allow]` or `#[expect]` attribute. The four `#[allow(...)]` added lines are generated-code strings, moved from `print/value.rs` to `print/statement.rs`. No macro.
- **Unwraps.** See above.
- **Extra files.** `plan/src/digital/events.rs` (T57) and `api/src/request/rules.rs` (T62) are named in their commits; both are one concern each.
- `request/rules.rs:60-61` is a double blank line (cosmetic).

#### Round 1 findings

| Finding | Severity | Closed |
| --- | --- | --- |
| P8-1 `body_data` panic has no owner | Medium | 6f58d85f4 (round 2) |
| P8-2 five long-function rows of the phase's files have no verdict | Medium | 6f58d85f4 (round 2) |
| P8-3 T56 adds three `undeclared_words` rows | Low | 6f58d85f4 (round 2) |
| P8-4 `ProjectRoot` departs from design.md:405, unrecorded | Low | 6f58d85f4 (round 2) |
| P8-5 `BuildError` error path untested | Low | 6f58d85f4 (round 2) |
| P8-6 `Printer::stmt` verdict not true | Low | 6f58d85f4 (round 2) |

### Phase 8 round 2

**Verdict**: PASS. All six round 1 findings are closed in code or in the task records by 6f58d85f4. Two Low notes stay open for the coordinator and block nothing.
**Head**: 6f58d85f4 on `feature/code-clarity-p8`, base 97d327d58
**Verifier**: independent sub-agent (Opus; author != verifier). The gates were rerun one at a time, with target dir `-d` and the guard sources touched first.

#### Gates at 6f58d85f4

| Gate | Result |
| --- | --- |
| `**Build**` line (`cargo build --workspace --all-targets`, filtered for `^(warning|error)`) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 117 passed |
| `cargo test -p piperine-ir` | 163 passed (one more: the new `build.rs` unit test) |
| `cargo test -p piperine-plan` | 68 passed |
| `cargo test -p piperine-interp` | 72 passed |
| `cargo test -p piperine-project` | 53 passed |
| `cargo test -p piperine-transpile` (the `golden` target included) | 172 passed |
| `cargo test -p piperine-api` | 307 passed |
| `cargo test -p piperine-parity` | 645 passed |
| `cargo test -p piperine --test book_inventory` | 18 passed |
| CC-09: `git diff 42c3fa3ac..HEAD` over goldens, twins, `docs/`, `examples/`, `.msl`, `tests/`, parity and every `*/tests/*` | empty. No test file is edited |
| CC-09: `piperine check`/`run`, base CLI (97d327d58) against the round 2 head | byte-identical over 29 scenarios. These are round 1's 22, plus 7 new ones on the paths this fix split. The run table covers a non-number in `params`, a non-number `simparam` entry, a `nodeset` that is no table, and an unknown key. The manifest covers an `authors` item that is no string, an `authors` that is no array, a `branch` on a `path` dependency, `branch` with `tag`, both `path` and `git`, and neither |

#### Closure of round 1

| Finding | Closed by | Evidence |
| --- | --- | --- |
| P8-1 | 6f58d85f4 | T96 (`tasks.md` ~2501) carries an unticked Done-when line: `IrBuilder::body_data` returns `Result<_, BuildError>`, and the ~22 builder methods and the elab callers propagate it to `internal_error`. T26's and T55's open boxes point at T96. Coordinator decision, recorded as pending the user's review |
| P8-2 | 6f58d85f4 | The four functions are split, and every part is ≤ 60 lines (measured: `Walk::dependency` 52, `Walk::package` 59, `Source::key` 59; the `Digital::functions` parts are each under 30). The four rows are deleted from `long_functions.tsv`. `Walk::form_name` is `kept: one arm per variant, every arm a one-line name`: every line between `match expr {` and `}` matches `Expr::X[ { .. }|(_)] => "X",` (61 arms; the note says 60) |
| P8-3 | 6f58d85f4 | `EventSources` fields are `time_tolerances`, `error_tolerances` and `times` (`deps/walk/roots.rs:19-22`). The three `roots.rs` rows are gone from `piperine-ir/undeclared_words.tsv`, so its sum is again below the base |
| P8-4 | 6f58d85f4 | design.md:405 reads `ProjectRoot`, with the reason. T60 carries a ticked note naming the two F12 functions it holds |
| P8-5 | 6f58d85f4 | `build.rs` `#[cfg(test)]` `a_builder_call_with_an_id_it_never_handed_out_names_the_id_and_the_count` drives all four variants on a one-body builder. It asserts `NetOutOfRange` and `InstanceOutOfRange` by value and message, and the node-slot and carrier-slot variants by message, which names the path, the slot and the count. Against the base it fails: `unwrap_err` on a `()` return does not compile, and the old code panics. Citing it in T55's Done-when instead of adding an `uncited_tests.tsv` row is right: `UnnamedTests::inventory` (`repository-guards/src/unnamed_tests.rs:36-55`) leaves out any test whose name appears in a `tasks*.md`, so a row for it would be stale and the guard would fail |
| P8-6 | 6f58d85f4 | `Printer::emit_fields` is shared by `Trace` (`f{field}`) and `Emit` (the stream's field name, or `<bad field>`). The separator, the `name = ` prefix, the `Expr` piece and the text form `{name} = {text:?}` are the base code moved. The ir text test `operators.rs:152` (`trace0 {f0 = probe(a, gnd), who = "diode"}`) and lang `elab_operators.rs:195` pass. `Printer::stmt` is 62 lines now; its remaining multi-line arms (`Contribute`, `Commit`) are short, so the `kept` verdict is fair |

**Behaviour of the splits.**
- `Digital::functions` calls the six family methods in the base loop order: cross, tolerances, drives, events, delayed, rearm. Each declares with the same name, origin and plan.
- `Source::numbers` collects in table order and fails on the first entry that is no number, with the base message.
- `unknown_key` prints `key.get_ref()`, which is the base's `name`.
- `Walk::dependency` returns `None` on a missing source before the reference keys are read, as before. `apply_references` reports the same fault at the same span and returns `false` where the base set `ok = false`.
- `authors` reports every non-string item, and then the non-array case, as the base did. `broken |= !self.authors(..)` always runs it.

The scenario diff above confirms these on real input.

#### Round 2 notes (Low, not blocking)

- **R2-1.** T96 is lane F, but its new Done-when line changes `ir/src/build.rs`, a lane K path. That is the mirror of T55's cross-lane edit. The design's Lanes table should name it when T96 is scheduled. The decision is the coordinator's and is pending the user's review.
- **R2-2.** `Digital::declare_function` (`plan/src/digital/reactions.rs`) takes 7 parameters, past the design's "about 5" reviewer heuristic, which is not a rule. A small value carrying `(s, pins, body, functions)` would fold four of them. Leave it for B9/B10, or for T79–T82 if they touch `plan`.

### Phase 9 (B2b IR fixtures, one compile cache, more merges, T63 to T68)

**Verdict**: FAIL (one High finding, one Medium, five Low, three notes)
**Head**: 546ffcdc5 on `feature/code-clarity-p9`, cut from d68de6cd5
**Verifier**: independent sub-agent (Opus; author != verifier). Every cargo command ran with `CARGO_TARGET_DIR=/var/tmp/piperine-target-t TMPDIR=/var/tmp/piperine-tmp-t CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, one at a time, and the guard sources were touched before the guard run. Two other lanes were building on their own target directories the whole time (load average 11 to 22 on 12 cores), so the machine was never quiet.

#### Gates

| Gate | Result |
| --- | --- |
| `**Build**` line (`cargo build --workspace --all-targets`) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (guards rebuilt) | 121 passed |
| `piperine-ir-fixtures` | 2 passed |
| `piperine-ir` | 162 passed |
| `piperine-plan` | 68 passed |
| `piperine-interp` | 72 passed |
| `piperine-transpile` (golden included) | 172 passed |
| `piperine-api` | 307 passed (plus 10 in `buck_long`, `test = false`, and 1 in the root's `host_ii`: 318, the same as the base) |
| `piperine-cli` (twins included) | 144 passed |
| `piperine-numbers` | 22 passed (`floats` 306 s under load) |
| `piperine-project` | 53 passed |
| `piperine-parity` | 649 passed |
| `cargo test -p piperine --test integrated` | 42 passed |
| `cargo test -p piperine --test book_inventory` | **FAILED**: 17 passed, 1 failed (`every_row_names_an_existing_test`, see P9-1) |

#### Judgements

1. **No test was lost or weakened.**
   - Test names per crate, collected statically from every `#[test]` at d68de6cd5 and at HEAD, are identical. The only additions are `piperine-ir-fixtures` (2) and `piperine-parity` (`two_processes_share_one_cache` and `a_process_that_writes_the_cache`).
   - Test bodies were compared with whitespace removed: 158 of 4 341 differ. After the renames are mapped back (`Wire`→`TopDesign`, `Built`→`BuiltDesign`, `Written`→`SwitchingWrites`/`OperatorWrites`, `Circuits`→`HandCircuits`, `Ty`→`ValueAliases`, `rise`→`TopDesign::rising_edge`, `settings()`/`shared_cache()`→`CompileCache::shared()`, `binary()`→`PathBuf::from(env!("CARGO_BIN_EXE_piperine"))`), the residue is the following:
     - The sinks became `Ignore`. The old api `Kept` in `bindings.rs`, `NoRecords` and `Discard` all had an empty `record`, so they are equivalent.
     - `Kept::run_streams` became `StreamRun::run_streams`, with the same body.
     - `SourceTree::files()` became `RustSources::files(env!("CARGO_MANIFEST_DIR"))`, which reads the same root.
     - `let _turn = HEAP.alone();` was added to the two memory tests.
     - Comment wording changed in one place.
     - No assertion changed. `should_panic` (6) and `#[ignore]` (4) counts are unchanged. The only `#[cfg(...)]` attributes removed are the four `#[cfg(test)] #[path]` includes the tasks remove.
   - All 105 `move` rows of `repoints/T64,T65,T67,T68.tsv` resolve to a `mod <name>;` in the new target's `main.rs`. The renamed modules are honest: `deps`→`dependencies` and `stim`→`stimulus` give full words, and `serde`→`serialization` avoids a module that shadows the `serde` crate.
   - The goldens (`ir/tests/golden/**`, transpile's `golden.rs` expectations) are untouched. Only `golden.rs`'s imports changed.
2. **T66: one compile cache, and it is safe across lanes.**
   - `grep -r 'static CACHE' crates tests` finds nothing; the base had 32.
   - The key is `<target>/piperine-compile-cache/<parent pid>`, and the target directory is derived from the test binary's own path. Two lanes on different target directories therefore have different bases and cannot collide.
   - Two runs on one target directory get different pid directories. `remove_finished_runs` deletes only entries whose `/proc/<pid>` is absent.
   - A probe confirmed this: I planted `1/keep`, `999999` and `notapid`, then ran the `harness` test. `1` (live) stayed, and `999999`, `notapid` and the previous run's directory were removed.
   - PID reuse can only keep a stale directory alive; it never deletes a live one.
   - A stale artefact cannot be read wrongly. The transpiler's cache key is a SHA-256 over the source, `rustc -vV` and the flags, and entries are staged and renamed (`transpile/src/cache.rs:177-200`).
   - Every test that asserts `report().warnings == ""` builds into its own `tempdir` (`BuiltDesign::new`, `control.rs`, `reaction.rs`, `digital_circuit.rs`, `generics.rs`, `analog_if.rs`, `compile.rs`). So no warning check became vacuous through a cache hit from another target.
   - `parity/tests/project.rs` uses a persistent `CARGO_TARGET_TMPDIR` cache. That predates this phase and is not changed here.
3. **Scope.**
   - The removal of the `#[cfg(test)] #[path]` includes in `interp/src/lib.rs` and `transpile/src/lib.rs`, the `use` lines in `walk.rs`/`print/*.rs`, and the new edges are inside design.md's row for `piperine-ir-fixtures` and lane T's paths. The `CLAUDE.md` row for the new crate is a one-line consequence.
   - The run harness (`BuiltDesign`/`Seen`) going to `piperine_parity::mixed` instead of the fixtures crate is technically forced, because the fixtures crate depends on `piperine-ir` alone. It is recorded in the T65 commit but not in design.md (P9-7).
   - No guard body was loosened beyond one line (P9-3). The allowance totals per kind were summed by item at the base and at HEAD, and no item's count grows in any kind:
     - `allow_in_test_code` 352→155
     - `test_support_shared_by_path` 401→174
     - `test_helper_functions` 968→942
     - `undeclared_words` 2103→2093
     - the others are equal
   - The six deleted allowance files (interp, ir, project, transpile and root) are emptied, not moved elsewhere. The new `piperine-ir-fixtures/undeclared_words.tsv` holds rows moved from ir.
4. **The renames are honest full words.**
   - `TopDesign`, `HandCircuits`, `SwitchingWrites`, `OperatorWrites`, `BuiltDesign` and `SeenSink` say what each type is.
   - `ValueAliases` ("the value types of the MSL source, by their aliases") is acceptable. `IntegerTypes` would say more.
   - The short names inside (`Dx`, `Ex`, `u`, `i`) are carried over from the base under moved `undeclared_words` rows.
5. **Off-plan counts.**
   - `data/target_plan.tsv` matches the tree: ir 2, plan 2, interp 1, transpile 5, api 6, cli 3, numbers 2, project 1, ir-fixtures 1.
   - api's sixth target `memory` is justified. A `#[global_allocator]` counts the whole process, so a peak measured beside any other test would include that test's allocations (`api/tests/memory/main.rs`).
   - The numbers profile (`[profile.dev.package.piperine-numbers]`) is unchanged.
   - `binary` and `shared_cache` are gone from every cli target.
6. **The path shares left behind are owned.**
   - Four `test_support_shared_by_path` rows are re-keyed to new paths: `numbers/floats/main.rs::random`, `plan/circuit/shared.rs::models`, `transpile/{analog,digital}/main.rs::compiled`.
   - T91's text ("close every remaining row of ... `no_test_support_is_shared_by_path` ...") owns every remaining row by kind, so none is silently kept.
7. **Timing.** These were measured back to back on the same target directory, under the same foreign load, with each test binary already built and a cold compile cache for each run.

   | Crate | d68de6cd5 | 546ffcdc5 |
   | --- | --- | --- |
   | `piperine-transpile` | 167 s (30 binaries) | 101 s (6 binaries) |
   | `piperine-api` | 392 s (27 binaries) | 317 s (7 binaries) |
   | `piperine-cli` | 183 s (11 binaries) | 197 s, rerun 189 s (4 binaries) |
   | Sum | 742 s | 615 s (−17 %) |

   - The cli time is dominated by `book` and `twins`, which this phase did not change. The difference there is within the load noise.
   - Link steps for the three crates fall from 68 to 17.
   - The machine was not quiet: load average 11 to 22, so the numbers carry about ±15 %. The direction for transpile and api holds well outside that.
8. **The code rules on new code.**
   - There is no new free function. The free `fn`s in the diff are pre-existing helpers whose signatures changed, and their allowance rows moved net-zero.
   - There is no new `#[allow]` or `#[expect]` and no macro.
   - `piperine-ir-fixtures` has `#![deny(missing_docs)]`. The new items of `compile_cache.rs`, `sinks.rs` and `parity/src/mixed.rs` carry `///`.

#### Findings

##### P9-1 (High): `book_inventory` is red at HEAD. The Book inventory names 30 cli tests that its resolver cannot find.

- T68 repointed `tests/book/inventory.tsv` rows from `piperine-cli/commands::<fn>` to `piperine-cli/commands::<module>::<fn>`, for example `commands::run::run_prints_header_records_blank_line_and_table`.
- `Coverage::resolve` (`tests/book/support/inventory.rs:245-248`) maps `<crate>/<target>` to `crates/<crate>/tests/<target>.rs` only. It does not know a directory target (`tests/<target>/main.rs` plus `<module>.rs`), and it splits at the first `::`.
- Every one of the 30 rows therefore fails with "`crates/piperine-cli/tests/commands.rs` is unreadable".
- The gate named for this phase is red, and the Book's claim-to-test link is broken for those 30 claims.
- Introduced by 546ffcdc5. The T68 commit says its Ledger gate passed, but `proof_ledger` does not read the inventory's `covered_by` through this resolver.
- Repro: `cargo test -p piperine --test book_inventory` gives `every_row_names_an_existing_test ... FAILED`.
- Fix: teach `Coverage::resolve` the directory form `<crate>/<target>::<module>::<fn>` → `crates/<crate>/tests/<target>/<module>.rs`. Root targets already resolve through `[[test]]` paths. Add a planted test for it beside the existing `Coverage::at` tests.

##### P9-2 (Medium): two approved Done-when lines were rewritten instead of recording a deviation

- `tasks.md` T67 ("5 targets") and T68 ("`binary` and `shared_cache` exist once") were replaced with new criterion text: "6 targets, not 5 ..." and "... exist no more ...".
- The departures themselves are sound (judgement 5). The skill's rule is that an approved criterion is never edited: a departure is recorded beside it and goes to the user.
- T67's commit subject still says "five targets" for a commit that makes six.
- Fix: restore the approved text, and record both departures in a deviation note for the user (and in design.md's table of the target plan, which still says api 5).

##### P9-3 (Low): the leaf dev-dependency guard now admits `piperine-ir-fixtures` for every leaf

- `repository-guards/tests/boundaries/dependency_graph.rs:73` exempts `piperine-ir-fixtures` for all six crates it walks: abi, ir, numbers, both sub-solvers and the guards.
- Only `piperine-ir` needs the exemption. The design names its consumers as ir, plan, interp and transpile.
- As written, `piperine-abi` or a sub-solver could take an edge into the IR through its tests, and the guard would stay green.
- Fix: exempt it for `piperine-ir` only.

##### P9-4 (Low): the root dev-depends on `piperine-ir-fixtures` and uses nothing from it

- `Cargo.toml:39` adds the edge.
- `tests/integrated` now imports `piperine_parity::mixed`, and no root target names `piperine_ir_fixtures` (`grep -rn ir_fixtures tests/` is empty).
- Fix: drop the edge.

##### P9-5 (Low): the keying rule of `CompileCache` has no test

- `two_processes_share_one_cache` proves that the transpiler's cache tolerates two writers in one explicit directory (the T66 precondition). It never calls `CompileCache::shared()`.
- So no test holds the rules that actually changed:
  - two targets of one `cargo test` resolve to one directory;
  - a live run's directory survives another run's start;
  - a finished run's directory is removed.
- My probe (judgement 2) shows the behaviour is right today.
- `a_process_that_writes_the_cache` is a test that asserts nothing in a normal run: it is the child's entry point, counted as a pass.
- Fix: give `remove_finished_runs` a base directory parameter and plant the three cases, or run two child binaries and compare the paths they print.

##### P9-6 (Low): two stale docs on the cache, each with a copy of `CompileCache::settings`

- `parity/src/host.rs:46` still says "one temporary cache", and `tests/book/support/model.rs:165` says "shared by the target". Both are now one cache per run under the target directory.
- Both functions rebuild `Settings { rustc: None, cache: ... }` by hand where `CompileCache::shared().settings()` exists.

##### P9-7 (Low): the harness's move to parity is not recorded in the design

- design.md's `piperine-ir-fixtures` row lists `transpile/tests/support/mixed.rs` among its sources (`Mixed`).
- The run half went to `piperine_parity::mixed`, and `piperine-transpile` gained a dev-dependency on `piperine-parity`, which pulls `piperine-lang` and `piperine-api` into transpile's test build.
- The choice is forced (the fixtures crate depends on ir alone), but only the T65 commit body says so.
- Fix: add the row and the edge to design.md.

#### Notes (not blocking)

- **N1.** T63's What reads "(`Buck::dpwm`, 173 lines, one method per block)". `Buck::dpwm` is still 173 lines (`ir-fixtures/src/digital.rs:550-722`), with one method per buck block as at the base. If the text meant splitting `dpwm` itself, that was not done. It is a fixture outside the product length worklist.
- **N2.** `PathBuf::from(env!("CARGO_BIN_EXE_piperine"))` is spelled 18 times in the cli tests. `Command::new` takes the `&str` as is.
- **N3.** `CompileCache` uses `std::os::unix::process::parent_id` and `/proc`, so `piperine-parity` no longer builds off Linux. The project is Linux-only today.

### Phase 9 — re-verification

**Verdict**: PASS (one Low note, not blocking)
**Head**: 3af5a76a0 on `feature/code-clarity-p9` (fix commits cf16edbaa and 3af5a76a0 on 1e7d2b75c)
**Verifier**: independent sub-agent (Opus; author != verifier). Same environment as round 1: target-t, guard sources touched first, one cargo command at a time, no stash or clean.

#### Gates

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `piperine-repository-guards` | 121 passed |
| `piperine-ir-fixtures`, `ir`, `plan`, `interp` | 2, 162, 68, 72 passed |
| `piperine-transpile` | 172 passed |
| `piperine-api` | 307 passed |
| `piperine-cli` | 144 passed |
| `piperine-numbers`, `piperine-project` | 22, 53 passed |
| `piperine-parity` (the whole crate) | 653 passed (649 + the four new cache tests) |
| `piperine --test integrated` | 42 passed |
| `piperine --test book_inventory` | 20 passed (18 + the two planted directory-target tests) |
| `piperine --test book_claims` | 7 passed |


#### Closure of round 1

| Finding | Closed by | Evidence |
| --- | --- | --- |
| P9-1 | cf16edbaa | `Coverage::resolve` (`tests/book/support/inventory.rs:248-259`) reads `<crate>/<target>::<module>::<fn>` as `tests/<target>/<module>.rs` when `tests/<target>` is a directory, and keeps the file form otherwise. `a_test_of_a_directory_target_resolves_through_its_module` and `a_missing_module_or_function_of_a_directory_target_fails` plant both cases. `book_inventory` is green, with all 30 cli rows resolving |
| P9-2 | cf16edbaa | The approved Done-when text of T67 ("5 targets") and T68 ("`binary` and `shared_cache` exist once") is restored word for word, and each departure is written beneath it as a `Departure:` line. design.md's target table says "6 (departure from 5, T67)" with the reason |
| P9-3 | cf16edbaa | `dependency_graph.rs:73-74` exempts `piperine-ir-fixtures` for `piperine-ir` only |
| P9-4 | cf16edbaa | The root's `piperine-ir-fixtures` dev-dependency is gone (and its `Cargo.lock` line) |
| P9-5 | cf16edbaa, 3af5a76a0 | The four rules each have a test. |
| P9-6 | cf16edbaa | `host.rs:46` and `model.rs:165` describe the run's one compile cache, and both call `CompileCache::shared().settings()` |
| P9-7 | cf16edbaa | design.md records the run half in `piperine_parity::mixed`, the transpile→parity dev edge and what it pulls in, and the Linux-only cache |

The four tests that close P9-5:

- `two_calls_of_the_shared_cache_give_one_directory_of_the_run` asserts the pointer identity and that the directory is `piperine-compile-cache/<parent pid>`.
- `a_live_process_keeps_its_folder_when_finished_runs_are_removed`, `the_folder_of_a_finished_process_is_removed` (pid 4294967294, above Linux's `pid_max`, so it is never live) and `a_folder_that_is_no_process_number_is_removed` plant each case into a temporary base through the now-public `remove_finished_runs`.
- Each would fail if the rule were inverted.
- `a_process_that_writes_the_cache` now builds and asserts an entry even when run alone.
- The new tests carry `uncited_tests.tsv` verdict rows.

#### Judgements on the fixer's choices

1. **`structure~58f974e3` was stale, and deleting it loses no claim.**
   - The sentence was "Until it is, piperine check gives the same diagnostics on the command line." It belonged to the Book's paragraph on the language server not yet built.
   - 68351dfcd ("remove the language server and the vscode extension", an ancestor of d68de6cd5) deleted that paragraph from the Book. The removed line is shown in its diff at the Book's crate-map paragraph.
   - No Book page carries the sentence at HEAD. `git grep "Until it is"` finds only an unrelated line in `design-verification/ideal.md`.
   - So the row held a claim the Book no longer makes. Its test, `check_renders_every_diagnostic_and_exits_1`, still holds `errors~a1afa480`.
   - `book_claims` is green with the row gone.
2. **`Buck::dpwm` left unsplit is accepted.**
   - T63's Done-when has no length criterion: it asks for the crate to build with `deny(missing_docs)`, no free function, and bodies passing `Ir::check`, and all three hold.
   - The What's parenthesis "(`Buck::dpwm`, 173 lines, one method per block)" reads as well as a description of the fixture (one method per buck block, `dpwm` among them) as an instruction to split it. findings.md §T2 uses the same "173-line function" as a measure, not a target.
   - The length worklist covers product code only, and the fixtures crate is test code.
   - If the user wants it split, the owner is the god-method work (B5), not T63.

#### Note (Low, not blocking)

- **R2-1.** `crates/piperine-cli/tests/commands/commands.rs:107` still says `// Book claims held here: errors~a1afa480, structure~58f974e3`. The second id no longer exists in the inventory. Fix: drop it from the comment.

### Phase 10 (B6b `Checker` split into per-concern views, T69 to T76)

**Verdict**: PASS (no Medium or High finding; seven Low findings and four notes)
**Head**: fb5b86c57 on `feature/code-clarity-p10`, base c44a85b5a (`git merge-base feature/code-clarity-p10 feature/code-clarity`).
**Verifier**: independent sub-agent (Opus; author != verifier). Sonnet wrote T70–T76, Opus wrote T69. I reran the gates myself, one at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, after touching `crates/piperine-repository-guards/src/*.rs`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` (`**Run ownership**` included: `an_inherent_impl_lives_with_its_type`, `every_owner_of_the_design_exists_and_has_its_methods` ok) | 11 result lines, 121 passed, 0 failed |
| `cargo test -p piperine-lang` | 84 result lines, 1 439 passed, 0 failed (the same 84/1 439 as Phase 7's head) |
| `cargo test -p piperine-transpile` (goldens included) | 31 result lines, 172 passed, 0 failed |
| `cargo test -p piperine-cli` (twins included) | 12 result lines, 144 passed, 0 failed |
| `cargo test -p piperine-parity` | 64 result lines, 645 passed, 0 failed |
| `cargo test -p piperine-api` | 28 result lines, 307 passed, 0 failed |
| `cargo test -p piperine --test book_inventory --test integrated` | 18 + 42 passed, 0 failed |
| `cargo test -p piperine --test book_claims` | 6 passed, 1 failed: `every_claim_row_is_a_sentence_of_its_chapter`, its only offence `structure~58f974e3` (N3) |

#### Checks

| Check | Test or probe | Holds |
| --- | --- | --- |
| No test lost, weakened or edited | `git diff --name-status c44a85b5a HEAD` outside `crates/piperine-lang/src/types/`, `allowances/`, `worklists/`, `.specs/`; `#[test]` names under `types/` base and head | yes. The diff touches nothing outside those four places: no `tests/` file, no golden, no `.msl`, no doc. `types/` holds no in-source test at base or head. So every crate's test-name set is unchanged, and lang's counts match the Phase 7 head exactly |
| T69: `Checker` has two fields; each table documents what it holds | `check.rs:61-67`, `CheckState` at `:71-91`, each `*/tables.rs` | yes. `Checker { state, worklist }`. `CheckState` holds `design`, `diagnostics`, `values`, `modules`, `analog`, `carriers`, `generics`, `traits`, `result`; every field and every table struct has a `///`. There is no `PatternTables` (see P10-3) |
| T70–T75: no `impl Checker` in `value/`, `pattern/`, `generics/`, `traits/`, `module/`, `analog/`, `carrier/` | `grep -rn '^impl.*Checker' crates/piperine-lang/src/types` | yes. The only one is `check.rs:132`. Each directory's `mod.rs` declares its view (`ExpressionTyping`, `PatternTyping`, `GenericsSolver`, `TraitTyping`, `ModuleTyping`, `AnalogTyping`, `CarrierTyping`), and every `impl` of it is below that `mod.rs` |
| Table fields private to their directory | `*/tables.rs` | yes, by the compiler. Every table field is `pub(super)` from `<dir>/tables.rs`, so visible in that directory only; another concern asks through a method (`is_open_let`, `begin_placement`, `replace_generic_item`, `save`/`restore` …) |
| T76: no `Checker` row in `an_inherent_impl_lives_with_its_type` | `allowances/piperine-lang/impls_away_from_their_type.tsv`; the guard | yes. All 55 `types/*::Checker` rows are deleted, the only `types/` row left is `traits/repr.rs::Types` (moved from `repr.rs`), and the guard passes |
| T76: 8 root files and the directories of design.md's map | `ls crates/piperine-lang/src/types` | yes: `attributes`, `callee`, `catalogue`, `check`, `mod`, `result_table`, `ty`, `whole_model`, and seven directories. design.md:346-353 lists seven directories (`value`, `pattern`, `module`, `analog`, `carrier`, `generics`, `traits`), so the box's "6" was a slip in the box and "the real count" is right; how the box was changed is P10-1 |
| CC-09 behaviour: `check_ahead` with `SavedValues`/`SavedModules` | base `check.rs` `check_ahead` against head `check.rs:250-263`, `value/tables.rs:211-230`, `module/tables.rs:87-95`, `carrier/tables.rs:56-63` | yes. The base saved `owner, context, event_slot, in_guard, fn_where` by copy and took `book, lets_open, placing, flow`, then set `context = Module`, `event_slot = None`, `in_guard = false`, `fn_where = false`. The head sets aside exactly those ten values (the four takes in `save`), resets the same four, leaves `owner` as the base did, and restores all ten. The order of takes is irrelevant (disjoint fields) |
| CC-09 behaviour: E0904 now raised in `Checker::run` | base `attributes.rs::check_attributes`/`check_attribute` against head `AttributeCatalogue::misplaced`/`fault_of` and `check.rs:180-182` | yes, same text, code, label, span, file and order. Both walk declarations then statements in index order and call the same `coded(file, "E0904", span, message, "an attribute A.1 does not allow here")` before `reach(top)`; the message `match` is the same arm for arm. `run_model` did not check attributes before and does not now. `coded` is the base `module.rs` body verbatim, and `report`'s span dedupe is unchanged |
| CC-09 behaviour: the pass order | base and head `run`, `drain`, `declaration`, `reach`, `within` | yes. `declaration` sets `owner` and resets `flow` (`ValueTables::begin_declaration`) as before; `run` calls attributes, reach, drain, unread template locals, node choices, then continuity in the same order. `Types::empty` starts every result field at the value the base `Checker::new` gave it, and the head fills `result` in place instead of moving the fields at the end |
| CC-09 behaviour: the four split functions | base `expr.rs::path`, `analog.rs::{probe, core_call}`, `check.rs::lower_type_node` against head `value/expr.rs::{path, local_read}`, `analog/analog.rs::{probe, probe_access, core_call, judge_core_place}`, `check.rs::{lower_type_node, lower_builtin_type}` | yes. Each extracted method is the old arm or block verbatim (field reads re-pointed to the tables, calls re-pointed to the views), called from the same place, so no call is reordered. See note N1 |
| Allowances and worklists: no growth, deletions closed, moves net-zero | row diff of every `allowances/piperine-lang/*.tsv` and `worklists/*.tsv` | yes. `impls_away` −55 +1 (moved `repr.rs::Types`); `owners` −7 (`CheckState`, the six views; each is now a declared type with methods, which `every_owner_of_the_design_exists_and_has_its_methods` checks); `undocumented_items` −11 +7, every `+` a moved twin, the 4 net deletions (`Checker::new`, `binary`, `infer_kind`, `literal`) now carry a `///`; `free_functions` 3 moved; `repeated_type_names` 11 moved; `undeclared_words` per identifier: no identifier grows, `exprs`, `impls`, `drive_impls`, `carrier_drive_impls` each −1 (806 → 802); `test_only_items` 2 moved; `long_functions` −13 +9 |
| `owners.tsv` rows of `ModuleTyping`, `AnalogTyping`, `CarrierTyping` | `data/owners.tsv:25-27`; `module/mod.rs`, `analog/mod.rs`, `carrier/mod.rs` | yes. Each is declared once in its `mod.rs`, with `new` and the moved methods (144, 26, 54 per the commit bodies), so the guard's "declared and has a method" holds. The rows' task column is off by one (P10-7) |
| `long_functions` verdicts under `types/` | `worklists/long_functions.tsv:85-93`; lengths measured at the head | partly; see P10-4. Four rows are closed by a real split (`Checker::new` by T69's partition, `path`, `core_call`, `lower_type_node`). Nine are `kept:`. `binary` (74 lines, one arm per operator rule) and `infer_kind` (84, an exhaustive dispatch) meet design.md:412. `let_statement` (74), `placement` (77), `connections` (62), `probe` (63) are close to the line and their reasons describe the code. `method_call` (123) and `check_as` (131, with its `closure` row) do not |
| Implementer's decisions | tasks.md T70, T72, T76 annotations; commit bodies | see the judgements below |
| No free fn, macro, `#[allow]`, `#[expect]`, `unwrap` added | `grep` of the `+` lines of `git diff c44a85b5a HEAD -- crates/` | yes, none (the one `unwrap()` hit is the doc of a moved method) |
| Full words, `///` on new items | read of `CheckState`, `DeclarationWorklist`, `Diagnostics`, the seven views, the five `*Tables`, `SavedValues`, `SavedModules`, `MisplacedAttribute`, the accessors and the table methods | yes. All new items are documented (the `undocumented_items` guard passes with no new row) and spelled in full |
| Visibility | `pub(in crate::types)` and `pub(crate)` on the `+` lines | no widening. A file at `types/` root wrote `pub(super)`, which is `crate::types`; a moved item another concern names is `pub(in crate::types)`, the same reach, and one used only in its directory stays `pub(super)`, which is narrower. The only `pub(crate)` is the existing `ElementCoverage` re-export. The `pub` re-exports of `types/mod.rs` name the same items by their new paths |
| Commits, one per task, subjects as approved | `git log c44a85b5a..HEAD` | yes, eight commits with tasks.md's subjects. T72's is 74 characters and names "the trait table" while the commit gives the methods to the view `TraitTyping` (P10-6) |

#### Judgements on the eight decisions

1. **Views borrow `&mut Checker` and deref to it** (T70 annotation). Agreed. `reach` and `check_ahead` re-enter `declaration()`, so a view over `&mut CheckState` could not reach the worklist without a rewrite of the control flow, which design.md:328 rejects. The cost is that the boundary is enforced for fields (the compiler keeps each table private to its directory) but only by convention for methods: through `Deref` a view can call any `Checker` method, including another view's accessor. The two-phase borrow workaround writes `self.checker.` in 87 places next to `self.` for the same thing; it is explained in the T70 body and is cosmetic.
2. **One `tables.rs` per directory, no `PatternTables`** (T69 body). Agreed: no field belongs to patterns alone. The departure is not written under T69's box (P10-3).
3. **`TraitTyping` instead of methods of `TraitTable`** (T72 annotation). Agreed. `TraitTable` does not exist; the data type is `ImplTable`, shared as `Rc` and built once. The moved methods report diagnostics and reach declarations, which a data type cannot. `ImplTable` keeps the methods that read only itself, and `traits.rs` → `traits/impl_table.rs` names the file for its type.
4. **`coded` moved to `check.rs`** (T73 body). Agreed: it is `report` with a code, called from every concern; leaving it in `module/` would make every other view call it through `modules()`. Its body is unchanged.
5. **`check_attributes` → `AttributeCatalogue::misplaced`** (T76). Agreed and verified behaviour-neutral (Checks). It also turns the walk into a function of the design alone, which is what the catalogue is.
6. **Seven directories, not six** (T76 box). The count is right: design.md's map has seven rows under `types/`. The way the box was changed is not (P10-1).
7. **`check.rs` left at 793 lines** (T76 annotation). Design is violated: design.md:346 says the root holds "`Checker` (the declaration worklist and the pass order, nothing else)", and T76's What says `check.rs` "holds the declaration worklist and the pass order". At the head it also holds reporting (13 methods, `file_of_expr` included), type lowering (`lower_type`, `lower_type_node`, `lower_builtin_type`, `writes_no_arguments_to_a_plain_type`, `sized_type`, `integer_type`, `is_std`), signatures (`signature`, `declared_signature`, `signature_parts{,_of}`), function and constant checking (`function{,_of,_body}`, `constant`), and the module pass (`module`, `module_of`, `module_item`, `inside_generation`). Base `check.rs` was 883 lines, so the file shrank by the 68-field struct only. No Done-when box requires more, the departure is declared, and T76's guard criterion (C7: no `impl Checker` outside its file) holds, so it is not a failed box. It is P10-2, with a proposed owner.
8. **Visibility widening**. There is none (Checks): `pub(in crate::types)` restates the reach `pub(super)` had at the root.

#### P10-1 (Low): approved Done-when text rewritten in place (P5-6 again)

- T76's second box read "`types/` holds 8 files at its root and 6 directories, as design.md's map". At the head it reads "… and 7 directories, as design.md's map (it lists seven: …; this box said six)". The number in the approved text was changed in the box itself.
- T70–T76 append parentheticals inside the boxes ("(no test edited; every moved item was `pub(super)`)", "(the last one, `attributes.rs`, went when …)", "(and `cargo test -p piperine-cli --test twins`, …)").

The substance is right (the count is seven, and the parentheticals are true). The rule is that approved text stays and a departure is an annotation under the box. Repro: `git diff c44a85b5a HEAD -- .specs/features/code-clarity/tasks.md`. Fix: restore the approved box texts and move each parenthetical to an indented `Note:` line under its box; for T76, keep "6 directories" struck or quoted and say under it that design.md:346-353 lists seven.

#### P10-2 (Low, for the user): `check.rs` holds more than the worklist and the pass order

See judgement 7. A follow-up that finishes T76's What without behaviour risk, one concern per commit as T70–T75 did:

- **Reporting** → methods of `Diagnostics` (already declared in `check.rs:106-112`, holding `list` and `reported_spans`): `report`, `report_distinct`, `coded`, `mark`/`annotate_since`, `reported`. `refuse*` and `mismatch*` need `design` for names and can take it as an argument, or stay as one-line `Checker` forwarders.
- **Type lowering** (`lower_type*`, `lower_builtin_type`, `sized_type`, `integer_type`, `writes_no_arguments_to_a_plain_type`) → `ExpressionTyping` in `value/`, which already owns `tuple_type`, `array_type`, `option_type`, `enum_type` and `struct_type`, the methods `lower_type_node`'s arms call.
- **Functions and constants** (`function*`, `constant`, `signature*`) → `ExpressionTyping` (or `GenericsSolver` for the generic signature part).
- **The module pass** (`module`, `module_of`, `module_item`, `inside_generation`) → `ModuleTyping`.

`check.rs` then keeps `run`, `run_model`, `drain`, `reach`, `check_ahead`, `declaration`, `within` and the seven accessors. Owner: a new Phase 10 task (T76a) or the first task of P14, which design.md:115 already gives lane F over `types/{value,generics,…}`; either way it amends T76 or adds a task, so it needs the user's approval.

#### P10-3 (Low): T69's `PatternTables` departure is recorded only in the commit body

T69's What names `PatternTables`; none exists. The reason ("no field belongs to patterns alone", c0a1b5786) is sound, but tasks.md carries no annotation, while T70, T72 and T76 do. Fix: one `Note:` line under T69.

#### P10-4 (Low): two `kept:` verdicts are not the design's kind of reason

design.md:412 gives "an exhaustive `match` with one-line arms" as the example reason. Two rows do not fit:

- `value/call.rs::ExpressionTyping::method_call` (123 lines). The verdict says "each rule is a guard and a hand-off", but it holds a 30-line `match res` that computes the built-in and a 30-line miss arm that builds `E0161` with its help text. Both are self-contained blocks that a method each would take with no call reordered.
- `value/expr.rs::ExpressionTyping::check_as` (131 lines) and its `closure` row. The verdict says the order of the guards is the order of the diagnostics. That holds, but a split keeps it: the `If` arm, the integer `Neg` arm and the trailing mismatch block are multi-line and independent.

"The order is the order of the diagnostics" is a reason not to reorder, not a reason not to split, since this phase's own four splits kept the order. Fix: mark the two rows `split` and owe them to the P10-2 follow-up, or split them now.

#### P10-5 (Low): stale names in doc comments

- `check.rs:204`: "the whole-model check (`model.rs`)". The file is now `whole_model.rs`.
- `value/aggregate.rs:6`: "kept in `Checker::layouts`". `layouts` is a field of `Types` (`CheckState::result`) now.

Repro: `grep -rn '\`model.rs\`\|Checker::layouts' crates/piperine-lang/src`.

#### P10-6 (Low): T72's subject is 74 characters and names the wrong owner

`35662380c refactor(types): the generics solver and the trait table own their methods` is 74 characters, over the usual 72. It is the subject tasks.md approved, so the text is faithful to the plan, but after decision 3 the methods belong to the view `TraitTyping` and `ImplTable` is unchanged. The body says so. No action on history; note it for whoever writes the merge summary.

#### P10-7 (Low): `data/owners.tsv` task column is off by one for four rows

`owners.tsv:25-28` assigns `ModuleTyping` to T72, `AnalogTyping` to T73, `CarrierTyping` to T74 and `GenericsSolver` to T75. They landed in T73, T74, T75 and T72 respectively. This is inherited from the base (the phase did not edit the file), and the guard reads only the crate and type columns, so it is cosmetic. Fix: correct the four task cells.

#### Notes (not findings)

- **N1: the splits go beyond design.md:356.** design.md:356 says a commit "moves the files with `git mv`, changes the `impl` headers and the receivers, and nothing else". T70, T74 and T76 also split four long functions to close their `long_functions` rows. Each split is verbatim and reorders nothing (Checks), and each commit body declares it. It is a small, declared, behaviour-neutral departure.
- **N2: merge with the integration branch.** `git merge-tree feature/code-clarity HEAD` reports one content conflict, in `worklists/long_functions.tsv`: Phase 9 edited rows next to the `types/` rows. `verification.md` will also conflict, since both branches append a section. Both are textual; keep both sides.
- **N3: `book_claims`.** Red at this head for one reason only: the panic lists one offence, `structure~58f974e3: the chapter no longer has this sentence`. The row is in `tests/book/inventory.tsv:675` at the base, which this phase does not touch, and the integration branch removed it in cf16edbaa (P9-1). It goes green on merge; it is not a Phase 10 regression.
- **N4:** The views' `Deref` lets a view reach any `Checker` method, so "a call into another concern goes through `Checker`'s accessor" is a convention, not a check. If the follow-up in P10-2 empties `check.rs`, the views will need only the worklist, the reporting and the accessors from it.

#### Phase 10 findings

| Finding | Severity | Status |
| --- | --- | --- |
| P10-1 approved box text rewritten in place (T70–T76) | Low | open |
| P10-2 `check.rs` holds more than the worklist and pass order | Low | open (user decision; proposed T76a or P14) |
| P10-3 `PatternTables` departure not annotated under T69 | Low | open |
| P10-4 `method_call`, `check_as` `kept:` verdicts | Low | open (with P10-2) |
| P10-5 stale `model.rs` / `Checker::layouts` docs | Low | open |
| P10-6 T72 subject 74 characters, names `TraitTable` | Low | note |
| P10-7 `owners.tsv` task column off by one | Low | open |

### Phase 10 — re-verification

**Verdict**: PASS (round 1 closes P10-1 to P10-5 and P10-7; two new Low findings, cosmetic; no Medium or High)
**Head**: ac2508f75 on `feature/code-clarity-p10` (fix round 1), checked against 10617e6cc (the verified head plus the Phase 10 section).
**Verifier**: the same independent sub-agent (Opus; author != verifier). I reran the gates myself, in the foreground, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, after touching `crates/piperine-repository-guards/src/*.rs`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 121 passed, 0 failed |
| `cargo test -p piperine-lang` | 84 result lines, 1 439 passed, 0 failed (unchanged) |
| `cargo test -p piperine-transpile` (goldens included) | 31 result lines, 172 passed, 0 failed |
| `cargo test -p piperine-cli` (twins included) | 12 result lines, 144 passed, 0 failed |
| `cargo test -p piperine-parity` | 64 result lines, 645 passed, 0 failed |
| `cargo test -p piperine-api` | 28 result lines, 307 passed, 0 failed |
| `cargo test -p piperine --test book_inventory --test integrated` | 18 + 42 passed, 0 failed |
| `cargo test -p piperine --test book_claims` | 6 passed, 1 failed: the same single offence, `structure~58f974e3` (N3) |

#### Closure of round 1's findings

| Finding | Closure | Holds |
| --- | --- | --- |
| P10-1 approved box text rewritten | tasks.md T70–T76 | yes. Every box carries its approved text again: T76's reads "8 files at its root and 6 directories, as design.md's map". Each departure is an indented `Note:` under its box, and T76's note says the "6" was a slip and the tree has seven |
| P10-2 `check.rs` beyond the worklist | `check.rs` 793 → 363 lines; `value/lowering.rs`, `value/functions.rs`, `module/body.rs`; `Diagnostics` methods; design.md annotation after :356; T76 note | yes, with a residual I accept (judgement below). I extracted every moved method from 10617e6cc's `check.rs` and from its new file, stripped the receiver re-pointing (`self.<view>().`, `self.checker.`, `pub(..)`), and diffed the bodies. 14 of 18 are identical. The other four differ only by binding a value to a `let` before a call, for the borrow (`signature_parts`, `function`, `module`: `let generic_item = …; replace_generic_item(generic_item)`), or by `super::Obligation` → `Obligation` (`function_of`). `diagnostics_mark` and `reported` (both `list.len()`) became `Diagnostics::count`. The `Diagnostics` bodies of `report`, `report_distinct`, `coded`, `refuse`, `refuse_with` and `annotate_since` are the old `Checker` bodies over `self.list`/`self.reported_spans`. `mismatch*` are unchanged |
| P10-3 `PatternTables` | tasks.md T69 | yes. A `Note (P10-3)` under the first box |
| P10-4 `method_call`, `check_as` | `value/call.rs`, `value/expr.rs`; `long_functions.tsv` | yes. `method_call` → `method_builtin` (the `match res`, returning `ControlFlow`), `method_on_value` and `method_not_found` (the miss arm). `check_as` → `expected_flow`, `if_as`, `negated_integer_as` and `report_found_mismatch`. Each block is moved verbatim and called where it stood. The three old rows are gone. The new row `expected_flow` (77 lines) is `kept:` as an exhaustive match whose multi-line arms are now methods; that is design.md:412's reason, and it is honest |
| P10-4: the one non-verbatim `return` | `value/expr.rs`, the two `Lit` arms of `expected_flow` | yes, unreachable as claimed. `let LitKind::Int(text) = &lit.kind else { return };` (which left `check_as` early) became `… else { return None };` (which would continue to `report_found_mismatch(None)`, a no-op, and record `expected`). Each arm's guard is `matches!(&lit.kind, LitKind::Int(..))` or `LitKind::Float { .. }`, so the `else` never runs. The same holds for the new `let ExprKind::MethodCall { .. } = &node.kind else { return None }` in the three `method_*` helpers: every caller passes the `node` that `method_call` already destructured as a `MethodCall` |
| P10-5 stale docs | `check.rs:185`, `value/aggregate.rs:6` | yes: `whole_model.rs`, `Types::layouts`. `grep` finds no stale `Checker::` path for a moved method in `crates/piperine-lang/src` |
| P10-6 subject | — | note only, as recorded |
| P10-7 `owners.tsv` task column | `data/owners.tsv:25-28` | yes: T73, T74, T75, T72 |

#### Judgement on what `check.rs` keeps (P10-2, design.md:346)

`check.rs` now holds the worklist (`reach`, `drain`, `check_ahead`, `declaration`, `refuse_declaration`), the pass order (`run`, `run_model`, `sorted_diagnostics`, `within`), the seven view accessors, and these as well:

- six one-line forwarders: `report`, `coded`, `refuse`, `refuse_with` to `Diagnostics`, and `file_of_expr`;
- the three `mismatch*`;
- `is_std` and `project_defines`.

**Acceptable.** The forwarders are the entry point every view reaches through `Deref`. Inlining `self.state.diagnostics.x(..)` at about 200 sites fails wherever an argument borrows `self` (`self.file_of_expr(e)`, `self.state.design`), because two-phase borrows do not pass through `DerefMut`. Hoisting each argument into a `let` would grow every site and buy nothing. The new design.md annotation names exactly this residue, so the design text and the code agree again. That is the closure T31 and design.md:612 prescribe for a design that could not be built as written.

**What still carries logic, and its precise owner, if the user wants `check.rs` to be forwarders only:**

- `mismatch_coded` holds a rule, not a forwarder: it first asks `ModuleTyping::untyped_template_read` and only then reports. Its owner is `ExpressionTyping`. `mismatch` and `mismatch_text` would follow it, and `Checker` would keep a one-line forwarder.
- `project_defines` is a query of the impl table. Its owner is `TraitTyping`, or `ImplTable::defines_method` called with `is_std` at the two call sites.
- `is_std` is a query of a declaration. Its owner is `Decl`, which already has `krate()`.

This is about 25 lines and has no behaviour risk. I record it as a note (N5), not a finding.

#### New observations at the round-1 head

#### R1-1 (Low): 43 redundant `self.expressions()` hops inside `ExpressionTyping`

The round moved `lower_type`, `signature`, `function` and the other moved methods onto `ExpressionTyping`, and re-pointed every call to them as `self.expressions().x(..)`, including the 43 calls inside `ExpressionTyping`'s own `impl` (in `value/lowering.rs` 11, `functions.rs` 9, `expr.rs` 6, `operators.rs` 4, `call.rs` 3, `associated.rs` 3, `aggregate.rs` 3, `methods.rs` 2, `closures.rs` 1, `compound.rs` 1). There were 0 at 10617e6cc. Each hop derefs to `Checker` and builds a second view of the same checker to call a method the first already has. It is behaviour-neutral but reads as if the call left the concern. Probe: `sed -i 's/self\.expressions()\./self./g' crates/piperine-lang/src/types/value/*.rs` and `cargo check -p piperine-lang` compile clean in a scratch target. The edit was reverted, and `git status` is clean. Fix: apply that substitution.

#### R1-2 (Low): `report_found_mismatch` is not formatted

The body of `value/expr.rs:179-191` is indented 4 spaces, at the level of the `fn`, and its closing braces sit at 4 as well. Fix: `rustfmt` the file, or indent by hand.

#### Notes

- **N5**: see the judgement above. `mismatch*`, `project_defines` and `is_std` have named owners, should the user want `check.rs` reduced to forwarders.
- `method_not_found` ends in an explicit `return None;` (`value/call.rs:448`), the old arm's last line kept verbatim. As a function tail it is `clippy::needless_return`; clippy is not a gate here.
- No test, golden, doc, `.msl` or file outside `types/`, `repository-guards` data and `.specs/` changed (`git diff --name-only 10617e6cc HEAD`). Allowances shrink or move: `undocumented_items` −3 (`declaration`, `file_of_expr`, `lower_type_node`, each now documented); `undeclared_words` 1 moved (`ret`, `check.rs` → `value/functions.rs`); `long_functions` −3 +1 (`expected_flow`, a new name for the core of `check_as`). Nothing in a `+` line adds a macro, an `#[allow]`, an `#[expect]`, an `unwrap`, a free function or a `pub(crate)`.
- `book_claims`: still red for the one stale row `structure~58f974e3` only, which the integration branch removed in cf16edbaa (N3); this round does not touch `tests/book/`.

#### Phase 10 findings after round 1

| Finding | Severity | Status |
| --- | --- | --- |
| P10-1 approved box text rewritten | Low | closed |
| P10-2 `check.rs` beyond the worklist | Low | closed (residue accepted, design annotated; N5 names the owners) |
| P10-3 `PatternTables` note | Low | closed |
| P10-4 `method_call`, `check_as` verdicts | Low | closed |
| P10-5 stale docs | Low | closed |
| P10-6 T72 subject | Low | note |
| P10-7 `owners.tsv` task column | Low | closed |
| R1-1 43 redundant `self.expressions()` hops | Low | open |
| R1-2 `report_found_mismatch` unformatted | Low | open |

### Phase 11 (B5b Owners in abi, analog-solver, digital-solver, solver, T77 to T85)

**Verdict**: FAIL (four Medium findings, six Low)
**Head**: 22640559c on `feature/code-clarity-p11`, base 7b347a927 (`git merge-base feature/code-clarity-p11 feature/code-clarity`)
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates myself with target dir `-d`, after touching the guard sources first. No base snapshot was built.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, filtered for `^warning` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 121 passed, 0 failed |
| `cargo test --no-fail-fast -p` abi, device-fixtures, analog-solver, digital-solver, solver, interp, plan, transpile (the `golden` target included), api, parity | 169 result lines, 1 936 passed, 0 failed. The `panicked at …/rt.rs:335` lines in the log come from expected-panic tests |
| `cargo test -p piperine-cli --test twins` | 6 passed |
| `cargo test -p piperine --test book_inventory --test integrated` | 18 + 42 passed |
| `cargo test -p piperine --test book_claims` | 6 passed, 1 failed: `every_claim_row_is_a_sentence_of_its_chapter`. The panic names exactly one row, `structure~58f974e3`, which is the stale row the integration branch fixes. Nothing else is red |
| CC-09: `git diff 7b347a927..HEAD` over `docs/`, `examples/`, `.msl`, goldens, twins and `crates/piperine-parity/src` | empty. The parity *tests* change only call paths (`Validator::validate`, `shape.cell_lens`, `Verdict::of_partials`) |

#### Behaviour (CC-09)

- **Test names.** I collected the `#[test]` names per crate over the whole tree at the base and at the head: 4 357 each. The only difference is the declared replace row: `piperine-solver` `edge_gnd_name_routes_to_ground` → `edge_a_ground_alias_is_refused` (`repoints/T83.tsv`).
- **Assertions.** Only the S21 ones changed: `net.rs` `ground_is_a_pseudo_net_with_no_index` (`"GND"` → `"gnd"`) and the replaced builder test. Every other test edit is a call path of a moved `pub` item, with one exception: T78's file-path edits (P11-8).
- **T80, `bind_instance`.** The order is unchanged: terms (errors first), then pins (errors), then samples. `bind_watches` and `bind_inputs` are pure maps. In the function loop, `claim_writes` ("written by two functions") comes before `link_partials`, then sources, read lens, write lens: the base order.
- **T81, digital execution.** `CommitCheck::plan_commit` checks in the base order: statement exists, then byte range, then `LATER` bound, then `Resolution::due` (with the NaN re-labelling), then the pin/element target, then P1 per element, then record, then settle. `call_all`/`cut_horizon` keep the base horizon algorithm: the reversible ones first; the fixed point at most `len+1` rounds; the instant on no fixed point; the irreversible cap formula unchanged. `queue_commits`/`queue_commit` keep the order (observe Commit → Record → `call += 1` → settle hold / queue push / cancel). `relax` keeps its order (functions that write no `RELAX` net first; zeroing; bounded passes; restore and one observed write per net; dirty clear; fires). `CellReader::inputs` is the duplicated `WHOLE` loop; `WHOLE` is a constant pattern, and the 0-warning build rules out a catch-all binding.
- **T82.** `DigitalPlan::analyze` fails in the base order: validate/pin-count per input, `check_bindings`, `check_layouts`, `find_writers`.
- **T83, binding order.** Instances are bound one by one in spec order (duplicate path → given values → `Handle::create` → pins in shape order → port count). The pin dispatch is the base `match`, with the same messages. Then `finish`: `mark_analog_reads` → `sample_numbers` (the same instance/reaction/read numbering) → `into_plans` per instance (slots are taken in the base site order) → `check_seeds` → `array_slots` → slot seeds → the two plans. The optional named `GLOBAL` that nobody set still gives `Site::Absent` and no merge.
- **T85, `solve`.** `reentry_point` → `scheduled_commits` (text value, early `set`, early `write_net`, `param_bytes`, `net_bytes`: base order) → `check_reentry_binding` → `sides` (the digital engine taken out, continuation, settled, resume and rewrites) → `run_protocol` (`hooks.nets` read after the engine left the circuit, as before; enter, commits, `transient(stop)`; the engine is put back whatever the outcome) → `finish_solve`. Numerics are carried by the parity and twin gates above.
- **T84** was checked by the gates and a skim of the call sites only.

#### Checks

| Task | Box | Holds |
| --- | --- | --- |
| T77 | allowance = the extern "C"s; `unsafe` only in raw/thunk/caller | honestly unticked. 30 of 32 rows are closed. `unsafe` appears only in `raw/`, `thunk.rs` and `caller.rs` (`device.rs` and `lib.rs` mention it only in comments). The 2 rows left have no owner (P11-4). `Validator` departs from its What (P11-9) |
| T77 | fixtures/transpiler follow; goldens byte-identical | yes |
| T78 | every `raw::` path unchanged; layout tests unedited | paths: yes (`pub use` of the 4 sections, field visibility identical). "Unedited": no, see P11-8 |
| T79, T82, T84 | the crate has no free-function row | yes: the analog-solver, digital-solver and solver `free_functions.tsv` are empty or deleted |
| T80 | row `split`; the crate's rows have verdicts | the box text was rewritten (P11-5); the `kept` verdicts are not true (P11-2) |
| T81 | no free fn, no `#[allow]`, ≤ 5 params | yes. The two-owner departure is sound (borrow split). `ReactionRun`'s pub fields are judged under P11-6 |
| T83 | S21 | builder: yes (refusal recorded; `build` fails naming `gnd`, tested for all three). Label: yes. Noise request: refuses, but wrongly, and untested (P11-1). Corpora/Book/docs/goldens/examples: no alias used as ground (`git grep` clean apart from prose comments in `cli/tests/projects/pump_tolerance`) |
| T83 | no free fn; `bind` row | yes; the deletion departure is annotated correctly |
| T85 | public paths unchanged; transient/parity targets unedited | yes. The 584-line root is judged under the notes |

**Allowances and worklists.** I summed every allowance file per item name, base against head. Nothing grows. The re-keys are net-zero: solver `undeclared_words` is 183 → 183 over 167 → 169 rows, because `dt`/`t`/`prev_h` split across the new files, and digital-solver `reachability` → `Reachability` is 1 → 1. Every deletion is real: the abi/analog/digital/solver `free_functions`, `owners`, the digital `allow_attributes`, and 54 `undocumented_items` rows. `test_only_items` rows are re-keyed 1:1. Dictionary `validator`: accepted. It is an ordinary English agent noun of `validate` (already a word), and naming the type in full is the point of CC-05. Adding it is no more than adding any full word.

**Code rules on new code.** No new free fn (the 10 `extern "C"` thunks/trampolines and `thunk::{module, library}` only). No `#[allow]`/`#[expect]` and no macro added. New items carry `///` (the guard passes, and its rows only fall). Fields are the exception, see P11-6.

#### P11-1 (Medium): the noise request refuses a node the design has, and says it names nothing

`crates/piperine-api/src/noise.rs:68-74`. `NoiseProbe::node_of` checks `GroundName::refusal(path)` *before* `Probe::resolve`. In MSL, `vss`, `VSS` and `GND` are ordinary identifiers: `gnd` is the only core name (spec part II §6 rule 1, appendix A rule 8). A design whose top node is `vss` therefore cannot be probed as `vss`, and the error is false.

Repro (throwaway, reverted): copy `tests/e2e/twins/ac_rc.msl` with `r#out` renamed `vss`, then open a noise run with output `vss`. The result is `E0801 \`vss\` names nothing in the design: \`vss\` does not name the ground: the ground is spelled \`gnd\``. `AcRcVss.vss` opens. On the plain twin, `GND`, `vss`, `VSS` and `v(out, GND)` are each refused as intended.

No test of the api crate covers the noise refusal: `GroundName::refusal` is tested only through the builder. S21 asked for "never silently a new node", not "never a node the design declares".

**Fix**: resolve first, and refuse only when the name resolves to nothing (`names nothing in the design: the ground is spelled \`gnd\``). Add two noise tests: `GND` → E0801 naming `gnd`; a design node `vss` → it resolves.

#### P11-2 (Medium): the two Newton `kept` verdicts are not reasons, and close rows T80 did not work

`worklists/long_functions.tsv`: `NewtonRaphsonSolver::solve` (63 lines, `analog-solver/src/math/newton_raphson.rs:313`) and `::solve_with_strategy` (about 105 lines, `:448`). The verdict reads "the convergence path is pinned by the numeric oracles, so a split is not this task's change". Extracting methods moves no number, and design.md:412 accepts as a reason only something like "an exhaustive `match` with one-line arms".

`solve_with_strategy` has separable stages: the seed guess, assemble + solve with timing, damping, the convergence gate, the failing report. Both functions share an identical exhaustion tail. The file is outside T80's Where (`device/plan.rs`). The rows were given verdicts only so that "the crate's rows all have verdicts" would read true.

**Fix**: split them (for example `seed_guess`, `iterate`, `damp`, and one `exhausted_after` shared by both), or set the rows back to `-` and name the owner task in a Done-when line.

#### P11-3 (Medium): ten long-function rows of this phase's files have no verdict (P8-2 again)

design.md:412 asks each task to give the rows of its files a verdict. Still `-` at the head:

| Row | Task |
| --- | --- |
| `digital-solver/src/instant.rs::Digital::microsteps` | T81 |
| `digital-solver/src/dag.rs::Dag::build` | T82 |
| `solver/src/analyses/adjoint.rs::AdjointSolver::solve` | T84 |
| `solver/src/analyses/noise.rs::NoiseSolver::solve` | T84 |
| `solver/src/analyses/pss.rs::PssSolver::solve` | T84 |
| `solver/src/analyses/sensitivity.rs::ParamStampCollector::diff_residual` | T84 |
| `solver/src/analyses/sensitivity.rs::ParamStampCollector::collect_device` | T84 |
| `solver/src/analyses/sp.rs::SpSolver::new` | T84 |
| `solver/src/protocol/transient.rs::Protocol::transient_loop` | T84 |
| `solver/src/analyses/transient/attempt.rs::TransientSolver::device_attempt` (110 lines) | T85: its note says "keeps its row", but a row with `-` is not a verdict |

Repro: `grep -P '\t-$' crates/piperine-repository-guards/worklists/long_functions.tsv | grep -E 'digital-solver|piperine-solver/'` (each file is in `git log 7b347a927..HEAD`).

**Fix**: `split`, or `kept: <reason of the accepted kind>`, or an owner task named in a Done-when.

#### P11-4 (Medium): `thunk::module` and `thunk::library` are left without an owner in this feature

T77 was right to stop: the "What may move" table (design.md:167-178) lets the abi names generated code spells move goldens only in T132/T137, and only by identifier. So T77 could not move them (CC-09). But the coordinator's default, "leave for device-abi-simplification", sends the two rows to a feature outside this spec. T152 ("the allowance holds exactly the exceptions of findings.md") will then fail on them.

**Fix**: pick one.

- Give T132 a Done-when line (`module`/`library` → `Thunk::module`/`Thunk::library`; the five transpile goldens move by path only) and amend the What-may-move row to name it.
- Or record them in findings.md §1.2 as CC-04 exceptions with the reason, for the user's review.

Point T77's open box at whichever is chosen.

#### P11-5 (Low): T80's approved box text was rewritten

`tasks.md` T80. The approved line is "Its row of `long_functions.tsv` is `split`; the crate's rows all have verdicts". The implementer added a parenthetical to the box itself.

Restore the box to that text, and put the departure as an annotation under it:

> `  - Departure: the row is deleted, not marked `split`: `bind_instance` is no longer long, and the guard refuses a row whose item is not. `Assembly::param_stamps` was split too and its row deleted. The two Newton solves carry `kept` verdicts (open: Phase 11 P11-2).`

The tick depends on P11-2.

#### P11-6 (Low): `ReactionRun`'s nine pub fields

`digital-solver/src/run.rs:775-786`. The rule's intent is that the state a group of methods shares has an owner, rather than a long positional list. That is met here: `ReactionRun` *is* that owner, the crate builds it in one place (`Digital::reaction_run`, `instant.rs`), and named fields at construction are clearer than the base 10 positional arguments. I accept the departure.

But the fields are `pub` only for the engine tests in `tests/engine/`, and 7 of 9 have no `///` (`plan`, `samples`, `ambient`, `at`, `queue`, `observer`, `call`, `settle_commits`; only `store` is documented). `FunctionRun` beside it uses a constructor with private fields. `Bind` and `InstanceBinding` (bind.rs) also leave most fields bare.

**Fix**: document the fields (`call` → "the commit counter of the microstep (C2)").

#### P11-7 (Low): one more printed `GND`, and the S21 design row is stale

- `analog-solver/src/netlist.rs:28` still has `NodeIdentifier::Gnd` display as `GND`. That is the last place ground is spelled otherwise. Fix: print `gnd`, and rerun goldens/twins.
- design.md:176 "What may move" still gives S21 to T29 and says it "moves nothing in the corpora". T83 owns it, and it moves the host-visible ground label (`Net::ground().label()`). Fix: amend the row (task T83; moves: the ground net's label `GND` → `gnd`; `GND`/`vss`/`VSS` refused).

#### P11-8 (Low): T78's test edits are file paths, not call paths

`abi/tests/contract/contract.rs` (`ContractReading::raw_sources`, and the `raw` dir skipped by the no-unsafe scan). `transpile/tests/abi_source.rs` (a recursive `SourceTree`). `transpile/tests/cache.rs` (`raw.rs` → `raw/shape.rs`, including one assertion message).

I checked that none is weaker. The pointer-field scan reads all raw text. The unsafe scan still covers every non-raw file, and `seen >= 6` holds. The cache test still finds and replaces the `Field` struct.

But the commit body says "call paths only", and T78's box says "the layout tests pass unedited". Fix: an annotation under T78's first box naming these three files and why (the split moves the text the tests read).

#### P11-9 (Low): `Validator` holds the shape, not "the `Rule` list it reports"

`abi/src/validate.rs:267`. T77's What and F11 say the validator holds its `Rule` list. It holds `shape` and returns the first broken rule. That is the better owner, but the departure is unrecorded. Fix: one annotation line in T77.

#### P11-10 (Low): T83's commit and note wording

- The subject `refactor(solver): binding one method per pin role` carries a behaviour change: S21 refusals and the ground label. The body says so, but the subject hides it. A `feat`/`fix` split, or naming S21 in the subject, would have matched content.
- T83's note says the replace row comes "with its `uncited_tests.tsv` verdict". fd51c8c1f removed that row, correctly: the test is cited by the note, as P8-5 round 2 established. Fix: drop the phrase.

#### Notes (not findings)

- **T85 layout.** The five files design.md names exist, each with its concern. `transient.rs` (584 lines) is the module root with `TransientSolver`, its setup, the recording helpers and the `solve` stages. That is a fair reading of G7. The recording group (`record_step`, `finish_run`, `snapshot`, `full_snapshot`, `collect_*`) could later be `transient/recording.rs`. `device_attempt` is covered by P11-3.
- **T81's two owners.** The borrow argument is correct: D needs `&plan, &mut store`, R needs `&mut plan, &store`, and `Digital::shadow` has only `&self.plan`.
- **T84.** The commit says 21 functions and the task says 22; the 26 base rows = 5 (T83) + 21 (T84), so all are closed.

#### Phase 11 findings

| Finding | Severity | Closed |
| --- | --- | --- |
| P11-1 noise refusal pre-empts a real node `vss`/`GND`; untested | Medium | open |
| P11-2 Newton `kept` verdicts are not reasons | Medium | open |
| P11-3 ten `-` long-function rows of this phase's files | Medium | open |
| P11-4 `thunk::{module, library}` without an in-feature owner | Medium | open |
| P11-5 T80 box text rewritten | Low | open |
| P11-6 `ReactionRun` (and `Bind`) fields undocumented | Low | open |
| P11-7 `NodeIdentifier::Gnd` prints `GND`; design.md S21 row stale | Low | open |
| P11-8 T78 file-path test edits unrecorded | Low | open |
| P11-9 `Validator` owner departure unrecorded | Low | open |
| P11-10 T83 subject and note wording | Low | open |

### Phase 11 — re-verification

**Verdict**: PASS. All four Medium and all six Low findings of round 1 are closed. Three Low notes stay open and block nothing.
**Head**: d2d0d5429 on `feature/code-clarity-p11` (fix round 1: 48865eb1d, d2d0d5429), against the round 1 head 03bb32368
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates with target dir `-d`, after touching the guard sources first.

#### Gates at d2d0d5429

| Gate | Result |
| --- | --- |
| `**Build**` line (`cargo build --workspace --all-targets`, filtered for `^(warning|error)`) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 121 passed |
| `cargo test --no-fail-fast -p` abi, device-fixtures, analog-solver, digital-solver, solver, interp, plan, transpile, api, parity | 0 test failures. In the first run, 80 targets of plan/solver/transpile/parity were "never executed": their binaries were removed from the shared target dir under the run, as in P8. A rerun of `-p piperine-plan -p piperine-solver -p piperine-transpile -p piperine-parity` gives 115 result lines, 1 222 passed, 0 failed. The other six crates passed in the first run (998 passed across its 89 result lines) |
| `cargo test -p piperine-cli --test twins` | 6 passed |
| `cargo test -p piperine --test book_inventory --test integrated` | 18 + 42 passed |
| `cargo test -p piperine --test book_claims` | 6 passed, 1 failed. The only cause is the stale row `structure~58f974e3`, as before |
| CC-09: `git diff 03bb32368..HEAD` over `docs/`, `examples/`, `.msl` corpora, goldens and `crates/piperine-parity` | empty. The one new file is the test fixture `api/tests/fixtures/noise_vss.msl`. `NodeIdentifier::Gnd` now displays `gnd`, and no golden, twin or Book value moved (the gates above) |

#### Tests, allowances

- **Test names.** Per crate, 03bb32368 against HEAD, the sets differ by exactly the two declared additions, both in `api/tests/noise.rs` module `ground_spellings`: `a_node_named_like_a_ground_alias_is_an_output` and `a_ground_alias_naming_nothing_is_e0801_naming_gnd`. T83's note cites both, so they leave the uncited inventory, as P8-5 round 2 established.
- **Test edits.** No other test file changed. The `noise.rs` refactor (`Twin::open` → `Twin::open_file`, made `pub` for the sibling module) keeps every assertion of `an_output_or_input_that_names_nothing_is_e0801`.
- **Allowances.** No file grows. Only `repeated_type_names` shrinks: solver `sensitivity.rs::Key` and its pair transpile `cache.rs::Key` go, because the local `Key` is now `StampPosition`. All 12 long-function rows of the phase are deleted, and the guard's own check, that a row's item is still long, passes.

#### Closure of round 1

| Finding | Evidence |
| --- | --- |
| P11-1 | `noise.rs::node_of` now calls `Probe::resolve` first, and refuses `GND`/`vss`/`VSS` only on `Err` (it keeps the base resolution error otherwise). The new fixture's top node `vss` is a noise output. `GND` naming nothing is E0801 with "spelled `gnd`". Both cases are pinned by the two new tests. The builder note (a design's node reaches the builder as `Top.vss`) is true: no host path calls `CircuitBuilder::node` with a bare design name |
| P11-2 | The Newton solves are split verbatim. `iterate` and `iterate_timed` are the base bodies unchanged. `seed_guess` is the base `match`. `damp` and `failing_unknowns` are verbatim; the base assigned `failing` only on the last iteration and only with a latest row, and `None → Vec::new()` equals the unassigned value. `exhausted_after` is the shared tail. Their rows are deleted |
| P11-3 | All ten rows are split and deleted. I compared each extraction with its base (see below) |
| P11-4 | `thunk::{module, library}` are a findings.md §1.2 CC-04 exception row with the reason. T77's first box stays unticked, with the annotation |
| P11-5 | T80's box is restored to the approved text, and the departure is an annotation under it |
| P11-6 | `ReactionRun`, `FunctionRun`, `CommitCheck`, `CellReader`, `Bind`, `InstanceBinding`, `InstanceInput`, `RunStart`, `RunEnd`, `TransientRun` and `HostCommit` fields carry `///` |
| P11-7 | `netlist.rs:28` displays `gnd`. design.md:176 names T83 and the label move |
| P11-8, P11-9 | annotations under T78 and T77 |
| P11-10 | T83's stale "uncited verdict" phrase is gone, and a plain "Behaviour change (S21)" annotation is added. The subject of the landed commit stays; rewriting it would mean rewriting pushed history, so the annotation is the right fix |

**The extractions, sampled against the base.**
- `Protocol::transient_loop`: `stop_tick`, then `plan_step`, which keeps the steps 1–2 body and the "does not advance" error. Then `attempt_step`: the retry match and accept are verbatim. Its only reorder is that `rejections = 0` now follows `settle_delivered = false` and the crossing fires instead of preceding them; it is a loop-local, so nothing observes it. Then `refuse_rejections`, keeping the retake order (restore, release, count, `record_retake`, refuse, `forced`). Then `run_step_instant` (the instant, retake read and deferred settle, verbatim) and `deliver_outcome` (jump, boundary delivery, settle boundary, in order). The `at` closure is `Self::at`.
- `Digital::microsteps`:
  - The loop is preserved: `resume_microstep`, `begin_microstep` (apply-due, then ambient), functions, `scan_nets` (same fired/boundary/passing scan), `landing_after_functions` (only under look-ahead), reactions, host suspension, `live_at`, `not_quiet`.
  - `suspended_for_host` keeps the base early return; it sets no `settle_boundary`, as before.
  - `report` is the base tail.
  - `last_run` is unchanged under look-ahead.
- `PssSolver::solve`: `starting_step` and `check_orbit_repeats` are verbatim, the latter followed by digital periodicity and then the trace shot, in the base order. `finite_difference_jacobian` and `update_jacobian` (`n = g.len() = vars.len()`), `solve_update` and `damp_update` are verbatim.
- `TransientSolver::device_attempt`: `refuse_exhausted_budget`, then `target_time`, then `predict` (which sets `attempted`, rejects a non-advancing step, and sets the jump position), then the base attempt body. Same order.
- `Dag::build`: the strict-cycle refusal comes before the groups, as in the base. `comp_of` moves after `group_steps`, which is pure and does not read it.
- `AdjointSolver`, `NoiseSolver::contributions`, `SpSolver::{validate_ports, resolve_ports}` (the DC solve still sits between the two, as before), and `ParamStampCollector::{tally, row_contributions, requested_net, analytic_stamps}`: verbatim, the same order of errors.

**T77's unticked box.** I accept it for a phase PASS. CC-04 AC 1 is phrased over "the exceptions listed in `findings.md` with their reason", and the two functions are now such a listed exception. So T152's check passes as written, and the box honestly records that its own wording ("exactly the 10 `extern "C"`") is not met. What closes it is the user's review of the exception row:

- accepted → the box is annotated as met by the recorded exception and ticked;
- or refused → a What-may-move row for T132 moves them, and the goldens move by path.

The row should name one decision point (T155), not "T155 / device-abi-simplification".

#### Round 2 notes (Low, not blocking)

- **R2-1.** `solver/src/protocol/transient.rs:559-583`: the body of `run_step_instant` keeps the indentation of its old place, 24 and 12 spaces inside an 8-space body. It is cosmetic; `cargo fmt -p piperine-solver` on the file fixes it.
- **R2-2.** T84's fix note names `collect_device`'s extraction `param_net`; the method is `requested_net` (`sensitivity.rs`). T81's note lists 3 of the 9 methods `microsteps` became. These are wording only.
- **R2-3.** findings.md §1.2's new exception row gives two owners. Name T155 (the user's review) alone.

### Phase 12 (B11a The remaining merges, T86 to T91)

**Verdict**: FAIL (two Medium findings, four Low, two notes)
**Head**: 521c882e4 on `feature/code-clarity-p12`. Base 35d30d015 (`git merge-base feature/code-clarity-p12 feature/code-clarity`).
**Verifier**: independent sub-agent (Opus; author != verifier). Every cargo command ran with `CARGO_TARGET_DIR=/var/tmp/piperine-target-t TMPDIR=/var/tmp/piperine-tmp-t CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, one at a time, and the guard sources were touched first.

#### Gates

| Gate | Result |
| --- | --- |
| `**Build**` line (`cargo build --workspace --all-targets`) | 0 warnings, 0 errors |
| `piperine-repository-guards` | 122 passed (121 + `only_files_under_tests_golden_are_left_out_of_the_helper_guard`) |
| `piperine-lang-fixtures`, `device-fixtures`, `ir-fixtures` | 0, 4, 2 passed |
| `piperine-ir`, `plan`, `interp`, `project` | 163, 68, 72, 53 passed |
| `piperine-transpile` | 168 passed (172 − T90's 4) |
| `piperine-lang` | 1 439 passed (1 384 tests + 55 doc tests) |
| `piperine-api` | 307 passed |
| `piperine-cli` | 144 passed |
| `piperine-numbers` | 22 passed |
| `piperine` (root: `book`, `integrated`, `scenarios`, `host_ii`) | 424 passed. `inventory_guard::every_row_names_an_existing_test` and `every_block_of_the_book_has_one_row` are included. The 62 tests of `buck_scenarios` and `book_buck` (`test = false`) account for the rest of the root's 485 |
| `piperine-parity` (the whole crate, with ngspice) | 653 passed, no `SKIP` |

#### Judgements

1. **No test was lost and no assertion changed.**
   - Test names per crate, collected statically from every `#[test]`, are identical at the base and at HEAD, with two exceptions:
     - the guard self-test was added;
     - T90's four transpile tests were removed.
   - I compared test bodies after stripping comments, whitespace, path prefixes and hoisted nested items. 47 of 4 352 still differ. Every residue is one of the following:
     - a renamed helper whose body is identical: `lowering_codes`→`LoweringCodes::of`, `build`→`PomSource::build` (the same `std_source` stub), `type_decl`→`CheckedSource::type_declaration`, `Xorshift::next_u64`→`ShiftGenerator::next_bits` (the same constants), `Models::all`→`Interpreter::new(Devices::design_of_every_device())` (the same five bodies and top);
     - a renamed type (`Block`/`Class`→`SpecBlock`/`BlockClass`);
     - an annotated path edit in `std/library.rs` or `msl/errors.rs` (`include_str!("../../Cargo.toml")`);
     - the root buck test's switch from `Model` to `BuckStart`, which keeps the same run, overrides and assertions.
   - Names that occur more than once in a crate, such as `a_carried_type_without_repr_is_e0112` (2) and `a_form_not_run_yet_…` (3), were compared as multisets and are equal.
   - The moved oracle (`exact*.rs`, `oracle.rs` → `device-fixtures`) is byte-equal apart from `use` lines and comments.
   - The test-support `Mode` enum keeps `Run = 1` explicitly, and `LevelPattern` was dead test code.
2. **T90's four retired tests are proven from source.**
   - `two_commits_exchange_two_carriers`, `the_later_statement_wins`, `two_statements_make_a_pulse` and `an_unchanged_commit_fires_nothing` exist in `parity/tests/source_execution/commits.rs`, a default target.
   - They assert the same values: the instants `5·NS/2` and `15·NS/2` with the same bytes, `[2]`, the pulse pair, four commits, and one counter move to `[2]`.
   - `repoints/T90.tsv` holds the four `replace` rows.
3. **The goldens are untouched.**
   - `crates/piperine-transpile/tests/golden/*.rs` and `crates/piperine-ir/tests/golden/**` are unchanged.
   - `OwnershipRules::is_golden` matches a `tests`→`golden` pair of path components, and only for `CodeOrigin::Test`.
   - Its self-test plants a golden, a `tests/other` helper and a `tests/golden_like` look-alike, and counts 2 findings. The exclusion is narrow.
4. **Approved text is intact and the departures are recorded.**
   - The tasks.md diff for T86 to T91 only ticks boxes and adds `Annotation:`/Progress lines.
   - design.md records the phase-12 and T91 departures.
   - Every `move` row of `repoints/T86-T89.tsv` (20 + 61 + 62 + 23) resolves to a `mod` in its new `main.rs`.
   - `inventory.tsv` keeps 827 rows, and only `covered_by` changed.
5. **The guard data is consistent.**
   - The plan is `piperine` 4, `piperine-lang` 15, `piperine-parity` 11, `piperine-lang-fixtures` 1, and it matches the tree.
   - `KEPT_CRATES`, `DEFAULT_MEMBERS`, the dependency graph (`lang-fixtures` → lang, ir; `device-fixtures` + numbers; parity + abi, plan) and the CLAUDE.md table gain the new crate.
   - The 8 `kept:` rows of `test_only_items.tsv` are honest. `piperine-parity` is a test-only library, and those items exist for its `buck_*`/`source_*` targets.
   - The `piperine/<target>::<module>::<fn>` resolver mirrors the crate form. The 493 real `piperine/book::` rows exercise it (note N1).
6. **Allowances.**
   - The three T91 kinds are empty: `allow_in_test_code` 155→0, `test_helper_functions` 942→0, `test_support_shared_by_path` 174→0.
   - No other kind grows per item, except `undeclared_words` (P12-4).
   - No `#[allow]`/`#[expect]` is left in test code.
   - The one `#[path]` left is `tests/book/main.rs`'s `#[path = "support"] mod support { … }`. That is a directory for one target's own modules, not a share.

#### Findings

##### P12-1 (Medium): most of the new "fixture types" are free helpers in disguise

- T91 made 171 unit structs.
- 155 are named `<File>Fixture` and carry the same generated doc, "Associated test helpers of `<file>`, grouped on one fixture type."
- 16 are named after a truncated test name and documented "Fixtures of the test `…`, hoisted out of its body". Examples: `DepthLimitFitsFixture`, `GenerationIfItemsFixture`, `FilesUnderFixture`, `CountStatementsFixture`.
- Their associated functions are the old free functions unchanged, and they are often unrelated to each other.
  - Example: `crates/piperine-lang/tests/elab_digital/digital.rs:40` `DigitalFixture` holds `ports_of` (buck source text), `body_text` (a print slicer), `controller`, `guard_value` (an expression evaluator), `edges` (an MSL template), `golden` (a file reader) and `reaction_text`.
- A type named for the file it sits in says where the functions are, not what they are. This meets the letter of `no_free_helper_function_in_test_code` and of Q17 ("methods of fixture types"), not rule 3/4's intent ("OO names", one purpose per type).
- design.md's "Departures of T91" records the pattern, but the user has not approved it.
- Fix: either regroup the helpers by what they act on (for example a `ReactionPrint` for `body_text`/`reaction_text`, a `GuardEvaluation`, the buck sources on `BuckSource`), or take the pattern to the user as a departure for a decision.

##### P12-2 (Medium): T86's "exist once" for `design_of`, `diagnostics` and `snippet` is not met

- T86's What reads: "`design_of`, `diagnostics` and `snippet` exist once as methods of a `Checked` source fixture". C26 also says helpers "live once".
- The T86 and T87 annotations defer this to T91. T91 did not do it, and recorded no departure for it.
- `CheckedSource::design_of` (`lang-fixtures/src/checked.rs:20`) now stands beside 12 more `design_of`, for example `types_values/explicit.rs:22` and `types_analog/events.rs:15`.
- There are 15 `diagnostics` in the lang tests.
- My duplicate scan finds 43 helper bodies of 120+ characters that are byte-identical across files. Examples: `design_of` ×8, `binding` ×6, `checked` ×5, `holds` ×4, `operating_point` ×3, `piperine_in` ×2 twice in cli.
- Fix: route the identical copies to the one fixture method, or record the departure with its reason (some signatures differ) and the residual list.

##### P12-3 (Low): `piperine-device-fixtures` is no longer only "the hand-written ABI devices"

- It now also holds a PRNG (`random::ShiftGenerator`), an allocator (`heap::HeapCounter`), the exact-rational oracle of `piperine-numbers` (`exact`, `oracle`) and `shapes::View`.
- `piperine-numbers`, a leaf, dev-depends on it, so the numbers tests now build `piperine-abi`, both sub-solvers and `piperine-solver` to get a 23-line generator and the oracle. The crate also gains `piperine-numbers` and `num-bigint` as dependencies.
- The departure is recorded in design.md. The crate's name and its `Cargo.toml` description ("The hand-written ABI devices…") no longer say what it holds.
- Fix: give the numbers oracle and the generator a home that does not drag the solvers into a leaf's tests, for example a `piperine-numbers-fixtures` crate, or the numbers tests' own `support` module.

##### P12-4 (Low): five new `undeclared_words` rows

- The merges turned target names into module names, and the scanner reads module names. So `parity/tests/parity/main.rs::sens`, `lang/tests/elab_structure/main.rs::unlowered`, `source_stdlib/main.rs::stdlib_generic`, `tests/book/main.rs::cheatsheet` and a `limexp` row are new allowance rows.
- That breaks "rows only deleted or moved net-zero". In P9 the same case was solved by renaming the module (`stim`→`stimulus`).
- Fix: full-word module names (`sensitivity`, ...) or dictionary/glossary entries.

##### P12-5 (Low): the CLAUDE.md row of `piperine-lang-fixtures` names a type that does not exist

- `CLAUDE.md` lists `Elab`. The crate's type is `SourceElaboration`, and it also holds `LoweringCodes`, `ElaborationForms`, `GenericSources` and `SpecTables`.

##### P12-6 (Low): a new copy of `copy_tree`

- `tests/book/buck.rs:49` (`BuckStart::copy_tree`, with `cell`) duplicates `tests/book/support/model.rs:189` (`Model::copy_tree`, `Model::cell`).
- This is a fourth copy in the tree. The cli has two more.
- The root `book_buck` dropped its include of the Book support and re-wrote what it needed.

#### Notes (not blocking)

- **N1.** No planted test holds the root `main.rs` form of `Coverage::resolve`, as the P9 fix did for the crate form. The 493 real `piperine/book::` rows cover the resolving case, but not a missing module or function.
- **N2.** `piperine-lang-fixtures` has no self-test. `piperine-ir-fixtures` holds its bodies to `Ir::check` in `tests/bodies.rs`.

### Phase 12 — re-verification

**Verdict**: FAIL on Low findings only (R12-1, R12-2). Every round-1 Medium finding is closed and every gate is green.
**Head**: e1bb2be77 on `feature/code-clarity-p12` (fix commits 7f5a479e8..e1bb2be77 on 26523ae8b). The base for the name and body sets is 35d30d015.
**Verifier**: independent sub-agent (Opus; author != verifier). The environment is the same as round 1. The machine powered off during the first attempt, so every gate was re-run from the start on a fresh build, with the guard sources touched first.

#### Gates

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `piperine-repository-guards` | 122 passed |
| `lang-fixtures`, `device-fixtures`, `ir-fixtures`, `numbers-fixtures`, `heap-fixtures` | 7, 4, 2, 0, 0 passed |
| `ir`, `plan`, `interp`, `project` | 163, 68, 72, 53 passed |
| `abi`, `analog-solver`, `digital-solver`, `solver` | 59, 111, 161, 337 passed |
| `transpile` | 168 passed |
| `numbers` | 22 passed |
| `api` | 307 passed |
| `cli` | 144 passed |
| `lang` | 1 439 passed |
| `piperine --test book --test integrated` | 399 passed (book 357 = 355 + the two N1 tests; integrated 42) |
| `piperine-parity` (the whole crate, with ngspice) | 653 passed, no `SKIP` |

#### Unchanged tests

- Base and HEAD hold the same test names per crate, except for these changes:
  - added: the seven `lang-fixtures` self-tests (N2), the two root-`main.rs` resolver tests (N1) and the golden guard self-test;
  - removed: T90's four tests.
- I compared test bodies after normalising paths, hoisted items and the names of the helpers they call. 54 bodies still differ.
  - Every one of the 54 differences is a call to a helper that moved to a new type.
  - The busiest case is `operating_point(top)` becoming `OutputProbe::new(<File>Models::project()).operating_point(top)`. Each call keeps its own file's project (`modules.msl`, `params.msl`, `reach.msl`). It reads `v(o)` exactly as the three removed copies did.
  - The other changes are `NodeVoltages::at_operating_point`, `CarrierLookup::decl`, `row.check()`, the `SpecFences`/`StdItems`/`GalleryDesign` methods, and `design_of`→`CheckedSource::standard_design_of`. The last has the same no-library `Design::builder().source(..)` and the same assertion as the types_carriers copy.
  - No assertion changed.
- `buck_enum("Mode")` became `BuckSource::item("supervisor.msl", "pub enum Mode")`. It yields the same text, but the fixture no longer panics when the enum has no derive (note N3).
- The goldens (`transpile/tests/golden/`, `ir/tests/golden/`, `tests/e2e/`) are unchanged from the base.
- No allowance item grows against the base: `undeclared_words` 2 064→2 040, and the three T91 kinds are empty.

#### Closure of round 1

| Finding | Closed by | Evidence |
| --- | --- | --- |
| P12-1 | 34c7fbf44, bbbaa4930, dcb21dc3c, 224a47bf8, 72671f0a1 | There is no `*Fixture` type and no "hoisted out of its body" type left. One generated doc line survives (R12-2). A sample of 30 of the new unit structs found single-purpose subjects with real docs: `ReactionPrint` ("slices the structural print of a body"), `RecordRun`, `NamedRepository`, `LockFile`, `PidReference`, `GoldenDesigns`, `CrateSources`, `RealCell`. |
| P12-2 | 34c7fbf44, 72671f0a1 | `design_of` is in `lang-fixtures/src/checked.rs` only. `snippet` has no copy. The five `diagnostics` left in the test files have other signatures (a body wrapped in a nature, a lexer's, a method on `&self`) and are built on `CheckedSource`. 43 byte-identical helper groups of 120 characters or more became 19 (R12-1). |
| P12-3 | f9c1359ad | Two new dev crates. The guard exemption is narrow (judgements below). |
| P12-4 | 7f5a479e8 | The modules are named `sensitivity`, `refused_placements`, `standard_library_generic`, `cheat_sheet` and `limited_exponential`, and their five rows are deleted. |
| P12-5 | 7f5a479e8 | The CLAUDE.md row lists the crate's real types. |
| P12-6 | f9c1359ad, e1bb2be77 | `TreeCopy::copy` and `TableColumns::cell` (parity library) are the one home of the copy and the lookup that the root Book wrote three times. |
| N1, N2 | f9c1359ad, e1bb2be77 | The planted root-`main.rs` resolver tests and seven `lang-fixtures` self-tests exist. Both new tests carry `uncited_tests` rows. |

The two new dev crates for P12-3:

- `piperine-numbers-fixtures` holds the oracle and `ShiftGenerator`. Its only arrow is `piperine-numbers`.
- `piperine-heap-fixtures` holds `HeapCounter` and has no in-tree arrow.
- `piperine-device-fixtures` lost `piperine-numbers` and `num-bigint`. `piperine-numbers` now dev-depends only on `num-bigint` and its own fixtures crate, so it no longer builds the ABI or the solvers.

#### Judgements

1. **Two crates are the right call over the alternatives.**
   - The oracle and generator serve `numbers` and `parity`. They cannot be shared between them without a crate, because `#[path]` sharing is forbidden.
   - The allocator serves two `api` targets (`memory`, `buck_long`). Its only other reachable home is the parity library, the ngspice harness, which would be a grab bag again.
   - The cost is two manifests; they are one line in each guard table and one CLAUDE.md row.
2. **The guard relaxation is narrow.**
   - `the_leaves_and_the_sub_solvers_keep_their_dev_dependencies_out_of_the_tree` admits `piperine-device-fixtures`, as before, plus exactly `format!("{name}-fixtures")` of the leaf itself.
   - `piperine-abi` could only take a `piperine-abi-fixtures`, which does not exist. A leaf cannot reach another crate's fixtures.
3. **The five new worklist rows are honest.**
   - `NodeVoltages::at_operating_point`, `OutputProbe::ac_magnitudes`, `UnitBranchNetwork::voltages` and `BuckProject::with_buck` are test support in the test-only parity library.
   - `DesignBuilder::std_source` is a new `-` (unjudged) row, but the file's count of `-` rows is unchanged at 30.

#### Findings

##### R12-1 (Low): four of the 19 remaining identical helpers have a reachable home

C26 says "live once". I classed each of the 19 groups the fixer kept by whether one copy can reach the other without `#[path]`.

Acceptable: no dependency edge or target lets the copies share, and a home would need a new crate.
- `chapter`, `plain` (cli and lang)
- `dc`, `follow`, `next` (interp and transpile test files)
- `parameterised` (plan and transpile)
- `files`, `get` (root `buck_scenarios` and `integrated`, two targets)
- `shown`, `index` (two api targets each)
- `dc_node` (two solver targets)
- `script` (a parity test target and transpile)
- `value` (an api test and a parity test file)
- `rows` (two trait impls over different sample types, `DiscreteSample` and `Sample`)
- `react` (pre-existing duplicated devices `Poker`/`Summer` of device-fixtures and digital-solver's `array_nets.rs`, from phase 5; note N4)

Need a home:
- **`holds`.** Three chapter copies (`tests/book/welcome.rs:22`, `values.rs:21`, `natures.rs:24`) of `support/printed.rs:12`, inside the one `book` target.
- **`pnjlim`.** Twice inside the `piperine-device-fixtures` library (`solver_devices/checkpoint_restore.rs:89`, `limiting_report.rs:140`).
- **`decode`.** `transpile/tests/digital/pid.rs:211` copies `piperine_parity::buck_fixture::ByteInteger::decode`, and transpile dev-depends on parity.
- **`run_cells`.** `transpile/tests/analog/structure.rs:59` copies `piperine_parity::compiled::CompiledDevice::run_cells`, also reachable through the same edge.

##### R12-2 (Low): one generated doc survives

- `crates/piperine-parity/tests/source_behavior/environment.rs:143` documents `EnvironmentKinds` as "Associated test helpers of `environment`, grouped on one fixture type."
- It should say what the type is: the four kind nodes of `KindsBench`.

#### Notes (not blocking)

- **N3.** The old `buck_enum` panicked without a `#[derive`. `BuckSource::item` accepts an enum without one. The assertions of `carriers_of_bit_are_typed_by_their_value` are unchanged.
- **N4.** `Poker`/`Summer` are declared both in `device-fixtures/src/solver_devices/array_windows.rs` and in `digital-solver/tests/plan/array_nets.rs`. This predates phase 12; it belongs to the device-fixtures work.

### Phase 12 — re-verification 2

**Verdict**: PASS (two notes, not blocking)
**Head**: e9325bec3 on `feature/code-clarity-p12` (fix commit e9325bec3 on 38693a963)
**Verifier**: independent sub-agent (Opus; author != verifier). Same environment: target-t, guard sources touched first, one cargo command at a time.

#### Gates

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `piperine-repository-guards` | 122 passed |
| `piperine-device-fixtures` | 4 passed |
| `piperine-digital-solver` | 161 passed |
| `piperine-transpile` | 168 passed |
| `piperine-lang-fixtures` | 7 passed |
| `piperine --test book` | 357 passed |
| `piperine-parity` (the whole crate, with ngspice) | 653 passed, no `SKIP` |

#### Against e1bb2be77

- The test names are identical in every crate.
- The only `assert` lines the diff removes are the three bodies of the deleted chapter copies of `Printed::holds`. The kept `support/printed.rs` holds the same assertion with the same message.
- No test body changed beyond the call site.

#### Closure of round 2

| Item | Closed by | Evidence |
| --- | --- | --- |
| R12-1 `holds` | e9325bec3 | `welcome.rs`, `values.rs` and `natures.rs` call `support::printed::Printed::holds`, whose parse and `rounds_from` assertion are byte-equal to the three copies removed |
| R12-1 `pnjlim` | e9325bec3 | Both device-fixtures diodes call `examples::LimitingDiode::limit_junction`, with the same body. The two `undeclared_words` rows go with the copies |
| R12-1 `decode` | e9325bec3 | `pid.rs` calls `piperine_parity::buck_fixture::ByteInteger::decode`, with the same body |
| R12-1 `run_cells` | e9325bec3 | The transpile `analog::structure` copy of the whole `Device` is gone, and every call is `CompiledDevice::of_body(ir, "Sw")` or `of_body(ir, "Lag")`. `of_body` builds the same way as the removed type: its own tempdir cache, `rustc: None`, the body found by name, the module from `Modules`, and `Handle::create`. `run_with_partials` is added with the removed body, and its `test_only_items` row is honest |
| R12-2 | e9325bec3 | `EnvironmentKinds` is documented as the four kind nodes of `KindsBench` |
| N3 | e9325bec3 | `BuckSource::item` panics when a `pub enum` has no derive, as `buck_enum` did, and keeps the derive optional for other items |
| N4 | e9325bec3 | See below |
| `DesignBuilder::std_source` | e9325bec3 | Its verdict is `kept: the host seam that replaces the embedded standard library`. That is honest: the builder method is public API, and only tests call it |

How N4 was closed:

- `array_nets.rs` uses `piperine_device_fixtures::solver_devices::array_windows::Poker`, through its `module()`.
- The fixture's shape equals the removed copy's:
  - `bit`: `BIT`, `PORT`;
  - `go`: an event, `PRIVATE`;
  - reaction `poke` writes `Statement { pin: bit, offset 0, len 1, flags 0, min_after 0 }`, which is what `Kit::statement` built;
  - `react` commits `[1]`.
- The two `Summer` devices differ, so keeping both is right.

#### Notes (not blocking)

- **N5.** `array_nets.rs`'s new `Kit::placed` repeats the last line of `Kit::instance`. `instance` could end in `Kit::placed(path, module, pins)`.
- **N6.** In `parity/src/compiled.rs`, `run` and the new `run_with_partials` each map the cells to `f64`. `run` could be `run_with_partials(..).map(|(values, _)| values)`, as the removed transpile copy wrote it.

### Phase 13 (B6c `Elaboration` split into per-concern lowering views, T92 to T99)

**Verdict**: PASS (no Medium or High finding; five Low findings and two notes)
**Head**: 6e4e38057 on `feature/code-clarity-p13`. Base c1ab49a67 (`feature/code-clarity`, merged into the branch at 1d93818f7, so `git diff c1ab49a67 HEAD` is exactly the phase).
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates myself, one cargo command at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, after touching `crates/piperine-repository-guards/src/*.rs`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 47 result lines, 1 439 passed, 0 failed |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |
| `cargo test -p piperine-ir` | 163 passed, 0 failed |
| `cargo test -p piperine-ir-fixtures` | 2 passed, 0 failed |
| `cargo test -p piperine-plan` | 68 passed, 0 failed |
| `cargo test -p piperine-interp` | 72 passed, 0 failed |
| `cargo test -p piperine-transpile` (goldens included) | 168 passed, 0 failed |
| `cargo test -p piperine-parity` (whole; `ngspice` is installed, `/usr/bin/ngspice`, so the oracle comparisons ran) | 15 result lines, 653 passed, 0 failed |
| `cargo test -p piperine-api` | 309 passed, 0 failed |
| `cargo test -p piperine-cli` (twins included) | 144 passed, 0 failed |
| `cargo test -p piperine --test book --test integrated` | 399 passed, 0 failed (the stale `book_claims` row of Phase 10 is gone after the merge) |

#### Method

- **Moves.** I extracted every `fn` of `crates/piperine-lang/src/elab/` at the base and at the head and compared the bodies by name, after undoing only the re-pointing the views impose: `self.<view>().` and `self.elaboration.` → `self.`, `self.state.<table>.` → `self.`, `scope.<part>.` → `scope.`, `builder` → `ir`, `in_analog_code` → `analog`.
  - 960 bodies are identical.
  - I read the other 94 one by one. 38 are the new view plumbing or new split helpers.
  - The rest differ only in one of these ways:
    - a borrow `let` (`let span = …; self.x(span)`);
    - a `crate::elab::<dir>::` path for a moved type;
    - `Self::` → `Scope::`/`AnalogLowering::`/`ValueLowering::`;
    - a scope local's part (`standalone.analog.at_solution`);
    - a builder call wrapped as `let built = …; self.built(built)` (T96).
- **Splits.** For the three split functions I checked that every line of the base body appears in the head function or its new helpers: `lower_expr_unchecked` (213 → 64, twelve helpers), `lower_option` (four helpers) and `lower_path` (three helpers). I then read the arm order of each `match`.
- **Tests.** The `#[test]` function names of the whole tree are listed at the base and the head (4 572 each, identical). Each edited test or fixture file was diffed after stripping `.expect("…")`.

#### Checks

| Check | Test or probe | Holds |
| --- | --- | --- |
| No test lost or weakened, assertions unchanged | the name sets above; `git diff c1ab49a67 HEAD` over every `tests/` file, `piperine-ir-fixtures/src`, and the in-source test modules of `plan/src/derive.rs`, `api/src/params.rs` and `elab/elaborator.rs` | yes, with one exemption widened (P13-1). 32 of the 33 edited test or fixture files differ only by `.expect("a body this builder handed out")` on a builder call. The `plan` and `api` sites sit inside their `#[cfg(test)]` modules, so no product code gains a panic. The two tests of `elaborator.rs` re-point field paths (`elaboration.state.structure.frames`, `.state.builder`, `.state.diagnostics`) and call `values().constant_expr`; their `assert_eq!(codes, ["P0004"])` is unchanged. No golden, `.msl`, `.stdout` or doc changed: the diff holds only `.rs`, `.tsv` and the two spec files |
| T92: `Elaboration` holds the state only; `Scope` has three fields; each table documented | `elaborator.rs`, `elaborator/state.rs`, `elaborator/scope.rs:10-17`, `*/state.rs` | yes. `Elaboration { state }`; `Scope { values, analog, digital }`; every table and field carries a `///`. The departures (the tables' files, `ExpressionTables`, `consts`/`impls` at the root, `in_analog_code`) are notes under the box and design.md's T92 annotation |
| T93–T97: no `impl Elaboration` in `value/`, `functions/`, `analog/`, `digital/`, `structure/` | `grep -rn '^impl.*Elaboration' crates/piperine-lang/src/elab` | yes. `impl Elaboration` is only in `elaborator.rs` and below `elaborator/`; each directory's `mod.rs` declares its view with `Deref`/`DerefMut`, the shape of Phase 10 |
| T97: no `#[allow]` in `crates/piperine-lang/src` | `grep -rn '#\[allow' crates/piperine-lang/src` | yes (the only hits are a doc comment and the parser's `macro_rules` keyword). The two `too_many_arguments` became `GenerationRange` and `GeneratedLet` (`structure/generation.rs:95-124`), each field documented and spelled in full. `expand_range` and `generated_let_level` destructure them into the old local names, so the bodies are unchanged. `allow_attributes.tsv`'s row is deleted |
| T98: `ConstEval` one type, every `impl ConstEval` below `elab/consts/` | `grep -rn 'impl.*ConstEval'` | yes: `consts/evaluator.rs` and the 16 files of `consts/evaluator/` |
| T99: no row for `Elaboration` or `ConstEval` in `an_inherent_impl_lives_with_its_type` | `impls_away_from_their_type.tsv` | yes. It went from 77 rows (90 counted) to 11 (12), none under `elab/`, and the guard passes |
| T99: `elab/` holds 3 files at its root and 6 directories | `ls crates/piperine-lang/src/elab` | **no**: 2 files (`elaborator.rs`, `mod.rs`) and 7 directories. The box is ticked with a `Departure` note (P13-2) |
| CC-09 behaviour: verbatim moves | Method | yes (above). No call is reordered, no diagnostic text or code changed, no `match` arm moved across another. `lower_expr_unchecked`: the `Field` triple and the `MethodCall` quintuple became `if` chains in the same order, evaluating the same guards in the same order. `lower_path`: the guarded `Signal` arm and the three guarded `FnParam`/`Binding` arms are the first statements of `lower_carrier_path` and `lower_binding_path`. `lower_option`: the `refused` closure became `refuse_option_form(scope.file, span)`, the same `file` and `span` |
| CC-09 behaviour: `finish_structure` | base `carriers.rs` against head `digital/carriers.rs` | yes. `std::mem::take` of the whole `Structure`, then the 19 loops in the base order (hoisted … drives, events, reactions, streams, derivatives … partials, child carriers, windows, params, reaches, inflows), split over four methods called in that order. Each field is taken once, and the fields it never read stay dropped as before |
| T96: `IrBuilder` returns `Result`; `Elaboration::built` reports `P0004` | `ir/src/build.rs`, `build/error.rs`, `elab/elaborator/diagnose.rs:84-94` | yes. `body_data` returns `BuildError::BodyOutOfRange` where it panicked, with the same text, and the 22 methods propagate it with `?`. `built` routes an `Err` to `internal_error`, the existing `P0004` channel T55 used for the other six builder sites and design.md:315 names for "an internal guard, unreachable by construction". It is the right code. For users nothing changes: a body id comes only from the same builder, so the `Err` arm is unreachable from any source. Before, it panicked; now it reports `P0004` and gives no `Ir`. Where a result is needed (`resolver_body`'s `self.built(built)?`) the lowering returns `None` after the diagnostic |
| POM navigability (UNBREAKABLE rule) | `git diff --stat c1ab49a67 HEAD -- crates/piperine-lang/src/pom crates/piperine-lang/src/types` | empty. The phase touches only the elaborator (POM → IR) and the IR builder; `Design`'s structure is not written by either |
| Allowances and worklists: nothing grows | per-identifier counts of `impls_away`, `repeated_type_names`, `undeclared_words`, `undocumented_items`; row diff of `owners`, `allow_attributes`, `long_functions`, `test_only_items` | yes. `impls_away` 90 → 12; `undocumented_items` 444 → 442; `repeated_type_names` 114 and `undeclared_words` 786 move net-zero with no identifier growing; `owners` −6 (the five views and `ElaborationState`, now declared with methods); `allow_attributes` −1; `test_only_items` 1 moved; `long_functions` −23 +22 (`lower_path` deleted after its split; 22 rows re-pathed with a verdict) |
| No free fn, macro, `#[allow]`, `#[expect]`, `unwrap`, `panic!` added | `grep` of the `+` lines under `crates/*/src` | yes, none. The removed `panic!` of `body_data` is the only panic site touched |
| Full words, `///` | read of the views, `ElaborationState`, the tables, `Scope`, `GenerationRange`, `GeneratedLet`, `built`, the split helpers | yes; the `undocumented_items` guard passes with two rows fewer |
| Approved box text intact | `git diff c1ab49a67 HEAD -- .specs/features/code-clarity/tasks.md` | yes. Every approved line of T92–T99 is unchanged; each departure is an indented `Note:` or `Departure` under its box. T96's second box gained a `(done after the coordinator's decision …)` prefix on the box line itself, the form P10-1 asked to avoid (P13-5) |
| Commit subjects | `git log --first-parent c1ab49a67..HEAD` | the eight task subjects are tasks.md's. Two extra commits exceed 72 characters: 6e4e38057 (80) and 6687c3ae0 (75) (P13-5) |

#### Judgements on the implementer's departures

- **About 55 shared `&self` helpers stay on `Elaboration`, under `elab/elaborator/`.** Accepted, on Phase 10's reasoning. A view is reached through `&mut self`, so a helper called from `&self` code or inside another call's arguments (`self.emit(.., self.type_of(x), ..)`) cannot belong to a view without a borrow error. The files are split by what they answer (`diagnose`, `emitted`, `typing`, `naming`, `queries`, `imports`), and design.md's T93 and T99 annotations name each helper. `elaborator.rs` itself is 292 lines of pass order and accessors, which is design.md's "`Elaboration` keeps the pass order".
- **Seven directories instead of six.** The seventh, `elaborator/`, follows from the decision above plus `an_inherent_impl_lives_with_its_type`: an `impl Elaboration` in `origin.rs` or `diagnose.rs` at the root would sit away from its type. The reason is sound, and design.md records it. But the T99 box states a count the tree does not meet and is ticked (P13-2).
- **Renames.**
  - `lower.rs` → `value/expressions.rs`, `functions.rs` → `functions/declarations.rs`, `analog.rs` → `analog/blocks.rs`: these avoid a module named like its directory.
  - `place.rs` → `structure/placement.rs` and `reach/` → `structure/reach/`: these put each file under its concern.

  Each rename is declared under its box, and every caller was re-pointed by the compiler. Accepted.
- **`GenerationRange` and `GeneratedLet`.** Accepted: T97 asked for exactly this, the bodies are unchanged, and two `#[allow]` are gone.
- **`lower_expr_unchecked` 213 → 64, `kept`.** Honest: an exhaustive `match` over `ExprKind` whose arms are one call each, design.md:412's own example.
- **`finish_structure` with `std::mem::take`.** Order preserved (Checks).
- **`Elaboration::built` and `P0004`.** The right code; no user-visible change (Checks).
- **`ExpressionTables`.** Accepted. `ValueTables` is taken by `types/value/tables.rs`, and the table holds the type, continuity and origin of each lowered expression plus the type arena, so it is named for what it holds.
- **The 22 `kept:` verdicts, now body-specific.** Mostly honest. The reasons name the real stages of each body, and a `match` with one arm per form or per Appendix H row (`lower_option_method`, `lower_option_row`, `known_method`, `run_row`, `test_pattern`, `lower_call`, `lower_expr_unchecked`) meets design.md:412. Three do not (P13-3).

#### P13-1 (Low): a structure test's exemption widened from one file to a directory

`crates/piperine-lang/tests/elab_structure/generics.rs:50` changed from `!path.ends_with("consts.rs")` to `!path.starts_with("src/elab/consts")`. The rule the test holds is "the three raw reads of the type table live in `ConstEval` and nowhere else". Before, the exemption was the one file that declared `ConstEval`. Now it covers all 20 files of `consts/`, including `bindings.rs` (`Bindings`), `faults.rs` (`ConstFault`, `Exit`) and `mod.rs`, which are not `ConstEval`. The commit (2e5e9a00b) and the T98 note call it "a path only, the assertions unchanged". The assertion text is unchanged, but its reach is smaller. At the head the four raw reads are all in `consts/evaluator.rs:152-183`, so the test is still green and loses nothing today. Fix: `!path.starts_with("src/elab/consts/evaluator")`, which is `ConstEval`'s file and directory exactly.

#### P13-2 (Low, for the user): T99's directory box is ticked although its text is not met

The box reads "`elab/` holds 3 files at its root and 6 directories, as design.md's map". The tree has 2 files and 7 directories. The departure is reasoned (judgement above) and recorded under the box and in design.md's T99 annotation. A coordinator decision under AFK cannot make the box true, though. Either the user accepts the amended map (design.md then states 2 + 7 as the target and the box is restated under it), or the box stays `[ ]` with its departure. Repro: `ls crates/piperine-lang/src/elab`.

#### P13-3 (Low): three `kept:` verdicts on bodies with separable parts

design.md:412: "an exhaustive `match` with one-line arms is a reason". Phase 10's P10-4 settled that "the order of the steps" is a reason not to reorder, not a reason not to split.

- `value/compound.rs::lower_option` (128 lines). The verdict says "one arm per form, the long ones already methods". Not so. Three arms (`Index` of an element, `Index` of an array, `Field`) each build the same `half` closure and the same `Pair { is, val, literal: None }`, a duplication one `option_halves(scope, read, payload, origin)` would remove. The `Match` and `if let` arms are each 8–10 lines.
- `digital/events.rs::disjuncts` (116 lines). The `MethodCall` arm is about 27 lines and the `Call` arm about 50 lines of nested `match`. Each is its own form of event and splits as `method_event` / `call_event` with no call reordered.
- `structure/children.rs::lower_child` (109 lines). The verdict lists five stages (classify, bind ports, fold key params, request the body, build the child). Each consumes the one before, which is exactly the shape that splits into five methods called in order.

The other "stages" verdicts (`hoist` 86, `node_run` 76, `lower_body_under_substitution` 75, `bind_params` 71, `place_instance` 70, `classify_key_params` 66 and the 61–65-line ones) are near the line and describe their bodies. I accept them. Fix: split the three, or mark them `split` and owe them to a named task.

#### P13-4 (Low): T96 widened the IR builder's public signatures

The 22 `pub fn`s of `IrBuilder` now return `Result<_, BuildError>`. That is the intent of the box. It is also a public API change of `piperine-ir` (`BuildError::BodyOutOfRange` is a new public variant), and it moves 345 call sites outside the elaborator to `.expect(..)`. The box's own text names only the elab callers. The extent is recorded in the note under the box and was coordinator-approved, so this is recorded for the user, not as a defect. No product caller outside `elab/` exists (the `plan` and `api` sites are in-source tests).

#### P13-5 (Low): form only

- T96's second box carries "(done after the coordinator's decision of 2026-11-28; user AFK, pending review)" on the box line itself. Approved text should stay as written, with that line under the box as the other notes are (P10-1).
- Two commit subjects exceed 72 characters: 6e4e38057 (80) and 6687c3ae0 (75).

#### Notes (not findings)

- N1: the `source_behavior`, `source_carriers` and `source_structure` targets named by T95–T97's gates no longer exist (merged by an earlier phase). The notes list the `source_*` targets run in their place, and the whole `-p piperine-parity` run below covers them all.
- N2: `elab/elaborator/` (about 900 lines) is now the shared surface every view reaches through `Deref`. It is the analogue of Phase 10's residue, and design.md names it. A later pass that wants it smaller should start with `queries.rs` (258 lines of read-only design questions, which are `Design`-level queries).

#### Phase 13 findings

| Finding | Severity | Status |
| --- | --- | --- |
| P13-1 `elab_structure/generics.rs` exemption widened to all of `consts/` | Low | open |
| P13-2 T99 directory box ticked, not met | Low | open (user decision) |
| P13-3 `lower_option`, `disjuncts`, `lower_child` `kept:` verdicts | Low | open |
| P13-4 `IrBuilder` public signatures changed (T96) | Low | note for the user |
| P13-5 a box-line prefix; two subjects over 72 characters | Low | open |

### Phase 14 (CC-11 ground: how the compiler finds a `std` item, T100 to T102)

**Verdict**: FAIL (one High finding: T102's spelling guard does not catch the comparison forms findings.md §2.1 names, so its Done-when box is not met; one Medium, four Low)
**Head**: d05e5dd99 on `feature/code-clarity-p14`. Base 09d6feeae (`feature/code-clarity`).
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates myself, one cargo command at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, after touching `crates/piperine-repository-guards/src/*.rs`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` (`std_declarations` and `refusals` included) | 1 459 passed, 0 failed |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |
| `cargo test -p piperine-transpile --test golden` | 7 passed, 0 failed |
| `cargo test -p piperine-cli --test twins` | 6 passed, 0 failed |
| `cargo test -p piperine --test book --test integrated` | 357 + 42 passed, 0 failed |
| `cargo test -p piperine-parity` (whole) | 15 result lines, 653 passed, 0 failed (the `rt.rs:335` panics in the log are the compiled runtime's expected-panic cases; every result line is ok) |

#### Checks

| Check | Test or probe | Holds |
| --- | --- | --- |
| T100: one test per form, each on the Handoff; lang plan 15 → 16 named in the commit body | `std_declarations.rs:41-127`; tasks.md "T100 contract"; `target_plan.tsv`; body of ebbf9c5a0 | yes. Six form tests, each asserting today's outcome by its code, each row naming its owner task. §19 rule 11 test records `()` as the one field type outside `Repr`/`str` (P14-5) |
| T101: `a_shadowed_intrinsic_is_the_models_own_function`, `a_std_without_a_language_item_is_an_internal_error` pass; `Intrinsic::named` and the `Logic` scan gone | `std_declarations.rs:197-235`; `types/value/intrinsic.rs` diff | yes. `intrinsic_of` and `library_logic` read `design.language_items()`; the `(namespace, name)` table and the all-declarations scan are deleted. The extra test `every_language_item_is_found_in_the_embedded_std` proves each path against the shipped `std` |
| T101: POM JSON and equality unchanged | `pom/design.rs`: `#[serde(skip)] language_items: LanguageItemCell`, `PartialEq` always `true`, `Default` for deserialize | yes by construction; the POM JSON tests of `tests/pom` pass |
| T102: four guards pass; each fails on a new builtin row, a new string comparison, a stale row | `std_declarations.rs:501-600` | builtin, Appendix H, kept-case and stale-row: yes. String comparison: **only for three syntactic forms** (P14-1) |
| Allowance counts measured correctly | `BUILTINS` 65 rows − 14 closed-set names = 51; Appendix H 13+32+2+9+7+2+10 = 75 (findings.md §2.1 agrees); spelling rows sum 206 in 61 files | builtin and Appendix H: yes. Spelling: the count is right for what the scanner counts, but the scanner is not §2.1's measure (P14-1) |
| Behaviour unchanged except P0001 → P0004 | goldens, twins, Book, parity green; no `.msl` corpus, golden or `.stdout` in the diff (only `std/lib.msl` doc lines) | yes |
| No test lost or weakened | `git diff 09d6feeae HEAD` has no removed `#[test]`; five planted self-tests have `uncited_tests.tsv` rows | yes |
| Approved box text intact | tasks.md diff: ticks, one indented `Note:` under T101's first box, a blockquote under `**Run stddecl**` | yes |
| Commit subjects, trailer | `git log 09d6feeae..HEAD` | the three tasks.md subjects, all ≤ 72 characters, trailer present |
| Code rules | read of `pom/language_items.rs`, `design.rs`, `intrinsic.rs`, `check.rs`, `std_crate.rs`, the test file | no free fn, macro, `#[allow]`, `unwrap` added to product code; every item documented. Form: `mac` parameter (P14-6) |

#### Judgements on the implementer's departures

- **`LanguageItems::of` never fails; `P0004` at the use.** Accepted. design.md's `Result` at build would make every test `std` written as a prelude alone (`StdCrate`, about twenty others) report an error it does not have. "Absent until used" still fails loud, with `P0004` and a text that names `std::<path>`, never a fallback. The departure is written in design.md under its own heading.
- **The P0001 row `logic` without the standard library's `Logic` removed (unswept 501 → 500).** Accepted. The row was `Unswept` (no `Gap` owner), and `the_unswept_count_only_shrinks` allows the count to fall. The case is a defect of a `std`, not a form a model writes: under the shipped `std` it cannot be reached, which is the R4 rule for `P0004` (design.md: "an internal guard, unreachable by construction"). The only text left naming the form is the generator's historical `refusal-gen/registry.json`.
- **Items found at the end of `DesignBuilder::build`, held in a `OnceLock`.** Accepted. After `NameResolution::run` nothing pushes a declaration, so the ids cannot go stale. A cloned design copies the cell with the same ids.
- **`piperine-lang` dev-depends on the guards crate, `syn` and `proc-macro2`.** Accepted. T102 says "Reuses T6's `Allowance`", and the guard sits in `piperine-lang/tests`, so no other edge is possible. The guards crate has no in-tree dependency, so there is no cycle, and `dependency_graph` checks `[dependencies]` only. Its doc comment is now stale (P14-4).
- **Closed set holds `Fn` and `Nature` (S10).** Accepted. design.md's kept list names them, and the departure is recorded.
- **`lib.msl.pre` carries the same doc lines.** Necessary: `formatting_keeps_the_printed_tree_of_every_shipped_source` compares the formatted `.pre` to the shipped file byte for byte.
- **Glossary word `h`.** Not accepted as written (P14-2).
- **Run-line annotation.** Harmless. The header already says the `Run` lines name the tree after T139.

#### P14-1 (High): the spelling guard misses literals nested in a pattern, which are §2.1's own examples

`SpellingComparisons::is_literal_pattern` (`crates/piperine-lang/tests/std_declarations.rs:307-314`) counts an arm only when the pattern is a `Pat::Lit`, an `Or` of them or a reference. A literal inside a `Pat::Tuple`, `Pat::TupleStruct`, `Pat::Struct` or `Pat::Slice` is not counted, and neither is an `if let`/`let` pattern or a literal argument to a method (`derives(decl, "Default")`, `ends_with("f64")`). These are exactly the forms findings.md §2.1 and §2.2 point at:

- the `(namespace, name)` tuple table T101 deleted (`("io", "parse_table") =>`);
- `types/module/record.rs:47-49`, the reserved-field table, a §2.1 row (`("sim", "finish" | "failed") =>`). The allowance holds 2 for that file;
- `elab/analog/blocks.rs:186-189`, S7's bare analysis names (`Some("Dc") =>`);
- `types/carrier/carrier.rs:261-276`, S14's `rise`/`fall` (`(DeclKind::Impl(_), "rise") =>`) and the primitive spellings (`("bool", _) =>`). The allowance holds 1 for that file.

A rough `grep` finds about 54 such arm lines in `crates/piperine-lang/src`. A new comparison written as `Some("x") =>` or `(kind, "x") =>` passes the guard. So the box "each fails on … a new string comparison" is ticked but not met. The Handoff's "findings.md §2.1's about 220 in 60 files is the same measure made exact" is also not established.

Fix:
- Make `is_literal_pattern` recurse through every sub-pattern (`Tuple`, `TupleStruct`, `Struct` fields, `Slice`, `Ident` sub-pattern, `Paren`, `Reference`, `Or`), counting once per arm.
- Count `let`/`if let`/`let … else` patterns the same way (`visit_local`, `visit_expr_let`).
- Decide and document whether a literal argument of a method call counts.
- Add `Some("x") =>` and `("a", "x") =>` to `a_new_string_comparison_fails_the_guard`.
- Re-measure `std_items_found_by_spelling.tsv`, and correct the count in the Handoff.

#### P14-2 (Medium): the glossary row `h` clears names where `h` is a height

`crates/piperine-repository-guards/data/glossary.tsv:121` adds `h` ("Appendix H, the integration step"). It cleared 19 `undeclared_words` rows, among them `crates/piperine-api/src/plot.rs::h` (`Rect { x, y, w, h }`, a height, `plot.rs:35`) and `crates/piperine-parity/tests/source_structure/generics.rs::h` (a rectangle's height, `:87`). The `w` of both rectangles is still an allowance row (`piperine-api/undeclared_words.tsv:13`). The gloss is false for those two names, and the glossary's third column cannot exclude them: it is keyed by bare name, so excluding `h` would also exclude the step `h`.

No task ordered a glossary change. The row was added to admit the new test names `every_method_of_appendix_h_is_declared_in_std` and `a_missing_appendix_h_declaration_is_found`.

Fix: drop the row and restore the 19 allowance rows. Then either rename the two tests (for example `every_method_of_the_library_catalogue_is_declared_in_std`) or record the user's decision that `h` is a domain term, together with the rename of the two heights.

#### P14-3 (Low): `docs/pom/model.md` lost the heading `## The built-in table`

The new `## Language items` section replaced the heading instead of preceding it. Now "The closed table of names the language provides without a declaration." (`docs/pom/model.md:1308`) and `BuiltinKind`, `BuiltinInfo` and `BuiltinId` read as part of "Language items". Fix: restore `## The built-in table` before line 1308.

#### P14-4 (Low): `dependency_graph.rs`'s doc is stale

`crates/piperine-repository-guards/tests/boundaries/dependency_graph.rs:9` says "the guards crate names nothing and nothing names it". `piperine-lang` now names it in `[dev-dependencies]`. Fix: say "no `[dependencies]` names it (a crate's tests may, through `[dev-dependencies]`)", or encode the permitted dev arrow.

#### P14-5 (Low): T116 does not carry the `()` handoff

The §19 rule 11 finding (`()` is `E0112` today, with no `Repr` row) is recorded only in the Handoff. T116's What/Done-when does not mention it, so its executor can miss it. Fix: a `Note:` under T116: "give `()` a `Repr` of width 0 or refuse it as a field (T100 Handoff)".

#### P14-6 (Low): form only

- `fn visit_macro(&mut self, mac: …)` (`std_declarations.rs:355`) is an abbreviation; use `invocation`.
- `is_test_only` (`:329-331`) skips any `cfg` whose tokens contain `test` (`cfg(not(test))` too); none exist in `piperine-lang/src` today.
- `CatalogueRows::RECEIVERS` matches an `impl` by the prefix of its self type, so `"u"`/`"i"` match any type text starting with those letters (`:377`).
- `pom/mod.rs:39` adds `mod language_items;` on the line of `mod index;`. This follows the file's existing style.

#### Phase 14 findings

| Finding | Severity | Status |
| --- | --- | --- |
| P14-1 spelling guard misses literals nested in patterns (§2.1's own forms); T102 box not met | High | open |
| P14-2 glossary `h` clears two names where `h` is a height; not ordered by a task | Medium | open |
| P14-3 `model.md` heading `## The built-in table` lost | Low | open |
| P14-4 `dependency_graph.rs:9` doc stale | Low | open |
| P14-5 T116 lacks the `()` note | Low | open |
| P14-6 `mac`, `cfg` test match, receiver prefix | Low | open |

### Phase 14 — re-verification (fix round 1, 94862ee12)

**Verdict**: FAIL. P14-2 to P14-6 are closed. P14-1 is closed for patterns, but one residual Medium is open: the expression side of a comparison still does not look through `Some("x")`, and `x == Some("Repr")` is the most direct way to find a `std` item by its spelling.
**Head**: 94862ee12 on `feature/code-clarity-p14`.
**Verifier**: independent sub-agent (Opus). I reran the gates myself, one cargo command at a time, with target-a, after touching the guards crate's sources.

#### Gates

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 48 result lines, 1 459 passed, 0 failed (`std_declarations` 20) |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |

#### Findings re-checked

| Finding | Re-check | Status |
| --- | --- | --- |
| P14-1 | `holds_literal` now recurses through tuple, tuple-struct, struct, slice, `Or`, reference, paren, type and `@` sub-patterns. It counts patterns in `match` arms, `let`, `let .. else`, `if let` and `while let`. The plant holds 12 forms, plus a `cfg(not(test))` module that now counts, and the `ends_with`, other-call, `cfg(test)` and `cfg(all(test, ..))` cases that do not. I reran my grep of nested-literal arm lines (`(..,"x") =>`, `Some("x") =>`, `Path("x") =>`): it hits 14 files. Every one is an allowance row, and the counts rose by the arms found: `blocks.rs` 16 → 20, `record.rs` 2 → 5, `carrier.rs` 1 → 11, `events.rs` 4 → 7, `override_text.rs` 4 → 5, `impl_table.rs` 0 → 9, `lowering.rs` 5 → 15. The remaining grep hits are a guard `ends_with("f64")` (documented as not counted) and a `matches!` already counted. Over-count spot check: `impl_table.rs`'s 9 are exactly the 9 `("bool", _) =>` arms at 321-329. `lexer.rs` 7 → 13 counts text-token arms, which the rule "every literal of those forms counts" declares. No double count: an arm's pattern and a helper call in its guard are two comparisons. The re-measured total, 267 in 64 files, matches the file. The Handoff now says plainly that this is a measure of these forms, not §2.1's figure | patterns closed; residual P14-7 |
| P14-2 | glossary row `h` dropped; `git diff 09d6feeae HEAD` of every `undeclared_words.tsv` and of `glossary.tsv` is empty, so the 19 rows are back exactly. Two tests renamed, with a Note under T102's box (coordinator decision) | closed |
| P14-3 | `## The built-in table` restored at `docs/pom/model.md:1307` | closed |
| P14-4 | `dependency_graph.rs:9` reworded | closed |
| P14-5 | Note under T116's first box | closed |
| P14-6 | `invocation`; `is_test_only` parses the `cfg` predicate (`test`, `all(test, ..)`); receivers are matched whole by their head, and the new assertion shows that `f64x` matches nothing | closed |

Tests against d05e5dd99: two renames (`every_method_of_the_appendix_catalogue_is_declared_in_std`, `a_missing_catalogue_declaration_is_found`), the plant count 3 → 13, and one assertion added. No assertion was removed or weakened. The old name's `uncited_tests.tsv` row was removed; the new name is cited by T102's Note, and `proof_ledger`/`suite` pass. Allowances grew only in `std_items_found_by_spelling.tsv`, the re-measure that was ordered.

**Lookup-helper rule (judged).** Counting a string-literal argument of `derives`, `builtin`, `builtin_member`, `builtin_method` and `is_core_primitive` is sound: each compares its argument with an item's name. A closed list, though, misses any other helper of the same kind: `builtin_functions("Default", "default", ty)` (`impl_table.rs:108`), `names(out, "bool")` (`:101`), `builtin_name(path)`. It is acceptable as a stated rule, provided P14-7 closes and later tasks add a helper to the list when they meet one.

#### P14-7 (Medium): `x == Some("Name")` is not counted

`SpellingComparisons::is_literal` (`crates/piperine-lang/tests/std_declarations.rs`, around `:296-304`) sees through `&`, `*` and parentheses, not through a call, tuple or array expression. Twelve comparisons of `crates/piperine-lang/src` escape it, all of them name lookups of `std` items (S6/S8):

- `entry.builtin_trait == Some("Repr")`: `impl_table.rs:99,186`, `coherence.rs:125,129`, `elab/value/repr.rs:39`, `types/value/associated.rs:25`;
- `builtin_name(*path) == Some("None")` / `builtin_callee(..) == Some("Some")`: `elab/consts/evaluator/options.rs:13-14`, `patterns.rs:20,51`;
- `self.abi() == Some("intrinsic")`: `pom/reflect/items.rs:90`;
- `what != Some("a probe")`: `types/carrier/carrier.rs:244`.

A new `entry.builtin_trait == Some("Hash")` passes the guard, so the box "fails on … a new string comparison" is still not met for the commonest spelling of the lookup.

Fix:
- Let `is_literal` recurse into `Expr::Call` arguments, `Expr::Tuple` and `Expr::Array`, so that it holds a string literal anywhere, like `holds_literal`.
- Plant `x == Some("Repr")` in `a_new_string_comparison_fails_the_guard` (13 → 14).
- Re-measure the allowance (about +12).

| Finding | Severity | Status |
| --- | --- | --- |
| P14-1 nested pattern literals | High | closed (residual moved to P14-7) |
| P14-2 to P14-6 | Medium/Low | closed |
| P14-7 `== Some("x")` not counted | Medium | open |

### Phase 14 — re-verification 2 (fix round 2, 953084f24)

**Verdict**: PASS. P14-7 is closed; every finding of Phase 14 is closed.
**Head**: 953084f24 on `feature/code-clarity-p14`.
**Verifier**: independent sub-agent (Opus). Gates rerun with target-a, after touching the guards crate's sources.

| Gate | Result |
| --- | --- |
| `**Build**` line | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 48 result lines, 1 459 passed, 0 failed |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |

**P14-7: closed.** `is_literal` now sees through calls (`Some("x")`), tuples, arrays and groups. Each of the twelve `== Some("…")`/`!= Some("…")` sites I listed is now counted, and the allowance rows rose to match:

| Site | Allowance row |
| --- | --- |
| `impl_table.rs:99,186` | 9 → 14, with three helper literals (`names(out, "bool")`, `builtin_functions("Default", "default", ..)`) |
| `coherence.rs:125,129` | 1 → 3 |
| `elab/value/repr.rs:39` | new, 1 |
| `associated.rs:25` | new, 3, with the two literals of `builtin_functions("From", "from", ..)` at `:28` |
| `options.rs:13-14` | new, 2 |
| `patterns.rs:20,51` | 1 → 3 |
| `pom/reflect/items.rs:90` | new, 1 |
| `carrier.rs:244` | 11 → 12 |

The other growth also comes from the three added helpers: `carriers.rs` +2 (`derives(.., "Default")`, `builtin_functions`), `module.rs` +2 and `derives.rs` +2. The total, 290 in 68 files, matches the file, and the Handoff's figure was updated.

**Over-count (judged).** `x == make("a")` now counts, as does every literal of a lookup helper, `builtin_functions("From", "from")` counting two. I accept this. The guard is a ratchet whose job is to fail on a new lookup by spelling, so counting a little more than the strict name comparisons is the safe direction. The doc comment states the rule, and any over-count only makes a later task's row larger, never hides a site.

**Tests compared with 94862ee12:** no test renamed or removed. `a_new_string_comparison_fails_the_guard` gained two planted forms (`== Some("Repr")` and a two-literal `builtin_functions` call), and its count rose from 13 to 16. Only `std_items_found_by_spelling.tsv` changed among the allowances, by the ordered re-measure.

| Finding | Severity | Status |
| --- | --- | --- |
| P14-1 to P14-7 | High/Medium/Low | closed |

### Phase 15 (B7 Declare what exists I: traits, core, carriers, T103 to T109)

**Verdict**: FAIL (two Medium findings: T109's box "the revision note names S16" is ticked but not met, and T108's stop leaves four `BUILTINS` rows that no later task owns, so T114 cannot close; six Low)
**Head**: 60ef7409e on `feature/code-clarity-p15`. Base 58d23e8c5 (`feature/code-clarity`).
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates myself with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, after touching the guards crate's sources.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `**Build**` line: `cargo build --workspace --all-targets`, filtered for `^(warning|error)` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 48 result lines, 1 463 passed, 0 failed |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |
| `cargo test -p piperine-transpile` (goldens included) | 7 result lines, 168 passed, 0 failed |
| `cargo test -p piperine-cli` (twins, Book included) | 6 result lines, 144 passed, 0 failed |
| `cargo test -p piperine --test book --test integrated` | 399 passed, 0 failed |
| `cargo test -p piperine-parity` (whole) | 15 result lines, 653 passed, 0 failed |
| `cargo test -p piperine-api -p piperine-plan -p piperine-ir -p piperine-interp` | 19 result lines, 612 passed, 0 failed |

#### Checks

| Check | Test or probe | Holds |
| --- | --- | --- |
| Ratchets only shrank | base vs head of the allowance files | yes. `builtins_not_declared_in_std.tsv` 51 → 7 rows (`changed`, `prev`, `others`, `inflow`, `Option`, `Some`, `None`). `std_items_found_by_spelling.tsv` 290 in 68 files → 179 in 46. `unswept_count.txt` 500 → 498. `free_functions`, `undeclared_words` and `undocumented_items` only lost rows. The one addition is `worklists/long_functions.tsv`, the row for `LanguageItem::path` (P15-6) |
| Valid-program behaviour unchanged | goldens, twins, Book, parity, integrated all green. No golden, `.stdout` or record file is in the diff (`git diff --name-status` holds only `.rs/.msl/.md/.tsv/.html/.pre/.json/.txt`). The changes outside `piperine-lang` (ir, plan, transpile, solver, interp, device-fixtures, digital-solver) are comments and doc lines only | yes |
| T103 traits | `std/traits.msl` and §22.7 match verbatim (`tests/std/excerpts.rs` green); `trait_impl_rules` is general; the omitted-default test is rewritten to "takes its default" and adds a refused `E0187` case | yes |
| T104 bounds | `io.msl` `TableRow`, `Integer`; §22.6.4 prints them; index row S15 | yes |
| T105/T106 `Analysis` | `an_analysis_kind_is_written_with_its_enum`. Probe: `analysis(Dc)` is `E0161` "cannot find `Dc`". The grep of `analysis\((Dc\|…\|Static)\)` outside `.specs` finds only the printed-IR assertions of `elab_analog/analog.rs:363-366` and the IR crates, as the task note says | yes (test weak, P15-4) |
| T107 core modules, `settle()`, `bound_step` | §22.8 fences verbatim; `a_bare_settle_is_a_function_and_no_event_e0430`; `bound_step_out_of_analog_is_refused_by_its_class_e0450`; repoints `T107.tsv` (C90 to `transient_is_the_kind_and_tran_the_module`) | yes (spec residue, P15-3) |
| T108 rise/fall from `std` | `a_model_may_write_its_own_rise_on_its_own_nature`. The `E0126` and `E0188` pins (`elab_digital/digital.rs:851`, `carrier_arrays.rs:158`) are unchanged and pass. Probe: `a.rise() \|\| l.fall() \|\| ls[1].rise()` and `ls[2].fall() && en` check clean; `Bit<u8>.rise()` is `E0180` | yes, S14. S13 stop: see the judgement below and P15-2 |
| T109 one shadowing rule | `a_model_may_declare_its_own_ddt`; `CORE_NAMES` = `gnd`, `Nature`, `str`; repoints `T109.tsv`; Book `E0457` row uses `gnd` | code yes; **revision-note box not met** (P15-1) |
| No test lost or weakened | every removed `#[test]` name is a rename with a repoint row (`T107.tsv`, `T109.tsv`) or a deletion that design.md declares (`transient_is_a_builtin_variant`, proof repointed). The `bound_step` rows of `msl/errors.rs` left with the form they pinned, and `E0450` now covers it | yes, with one rename lacking a row (P15-5) |
| Spec and Book agree with the code | §22.7 and §22.8 append after §22.6 (no renumbering); Part IV §14 rule 1 and the `E0457` row; `docs/pom/resolution.md`; `reflection.md` (`Instance::core_module`, `Module::is_intrinsic`) | mostly. Stale: P15-3 |
| Commit subjects, trailer | `git log 58d23e8c5..HEAD` | the seven tasks.md subjects, trailer present |
| Code rules | read of `analog.rs`, `call.rs`, `events.rs`, `elements.rs`, `carrier.rs`, `builtin.rs`, `scopes.rs`, `language_items.rs`, `instance.rs` | no macro, `#[allow]` or product `unwrap`/`expect` added; every item documented. Form: P15-7 |

#### Judgements on the departures and decisions

- **T103.** I accept all of the departures. The 29 items, `Self` in a trait meaning the implementing type, and general `trait_impl_rules` for library `impl`s each remove a special case, and the `E0187` wording changes affect refused programs only and are declared.
- **T105.** I accept the three class namespaces and `E0457` until T109. The `ac_stim` (and, in T107, `ddt` `abstol`) `Option` argument now passes the checker under its declared `Option<f64>` but is refused at lowering as `P0001` "core primitive". It was `E0180` before. The change is declared and stays fail-loud, so I accept it.
- **T106.** I accept that `analysis` became a pure function (the §3 table) and that the IR keeps printing `analysis(Dc)`.
- **T107.** Decision 2 (`settle()`) is the user's. Decisions 1 and 3 to 8 hold on merit:
  - the `{}` body reuses the existing module grammar;
  - `limit<F: Fn(f64, f64) -> f64>` keeps capturing closures accepted;
  - the class enum replaces `Allowed`;
  - the general module-body `E0404` replaces a spelling peek.
  - `bound_step` in a `fn` or a reaction moves from `E0121`/`E0404` to `E0450`. The change is declared, and Part IV §10 and §14.10 say so. Appendix G D14 still has the old wording (P15-3).
  - Named arguments of core modules now resolve to their ports, so `ddt(x, abstol: 1u)` is accepted. A refused program becomes valid, which design decision 1 states.
- **T108 S13 stop.** The task text allowed a stop only for `others` and `inflow`. design.md's general rule ("if a form cannot be made general inside its task, the task stops and the item stays a row … with the reason") covers `changed` and `prev`. Reason (ii) is sound: an inherent `impl<T: Repr> Bit<T>` would take the two methods away from every other nature, from params and from array elements, so the declaration the task names does not preserve behaviour. I accept the stop. Its routing is incomplete (P15-2).
- **T108 depth limit and `E0188` quoting.** Both are general fixes. The pins stay unchanged and pass. Accepted.
- **T109.** Accepted. With the prelude a glob import, §3.4.8 needs no departure.

#### P15-1 (Medium): T109's revision-note box is ticked, but there is no S16 row

T109 Done-when says "… the Book's `E0457` listing follows; the revision note names S16". `docs/spec/index.md` §0.11 has rows S7, S8, S11, S11 (modules), S12 and S15, and no S16. Commit 60ef7409e does not touch `index.md`. S14 (T108: `rise`/`fall` compiled from `std`) has no row either, and T114's `the_revision_note_names_every_special_case_removed` will ask for S3 to S16.

Fix: add the row S16 (`E0457` covered every §14 name, now only `gnd`/`Nature`/`str`, everything else shadows by §3.4.8; sections §14 rule 1, §22 rule 3, `part_ii_carriers.md` §6). Add an S14 row for T108 (§22.1.5).

#### P15-2 (Medium): T108's stop leaves four rows that no task owns

`changed`, `prev`, `others` and `inflow` stay in `BUILTINS` and in `builtins_not_declared_in_std.tsv`. The reason given is "T112's neighbourhood". T112, though, declares only the scalar methods, and T114's first box requires `every_builtin_is_declared_in_std` with empty allowances. As it stands, T114 cannot close and nothing carries the rows to the user's review (CC-11 AC 1).

Fix: name an owner. Either add a `Note:` under T112 or T113 for the carrier-kind bound or intrinsic trait (design.md "Decisions of T108" 3), or a new task. Add a `Note:` under T114 that the four rows are its precondition. List the stop among the AFK decisions for review at T155.

#### P15-3 (Low): text left stale by the phase

- `docs/spec/appendix_g_scope.md:445` (D14) still lists `bound_step` under `E0404`/`E0121`. It is `E0450` now (Part IV §10 rule 8 and the `E0404` row say so).
- `crates/piperine-lang/src/refusal/forms.rs:1014,1230` and `refusal-gen/registry.json:38` read "`analysis` of a kind other than `Static`, `Dc`, …". `Static` is no kind (§22.8 rule 5), and the variant name `AnalysisOfKindOtherThanStaticDc` carries the same error.
- `crates/piperine-lang/std/lib.msl:4-5` (and `lib.msl.pre`): `core` "declares the core functions of §14 and the kinds of analysis" omits the core modules and `settle` (T107), and the line is not rewrapped.

Fix: reword each to the current rule.

#### P15-4 (Low): `an_analysis_kind_is_written_with_its_enum` does not pin the code its box names

`crates/piperine-lang/tests/std_declarations.rs` (T106 test) asserts `!bare.is_empty()`. The box says "`analysis(Dc)` is the ordinary unresolved-name error", and that error is `E0161` (probe: "cannot find `Dc` in this scope").

Fix: `assert_eq!(bare, ["E0161"])`.

#### P15-5 (Low): a rename with no repoint row

`continuation_variables_are_builtin_functions` became `continuation_variables_are_core_functions` (`crates/piperine-lang/tests/pom/resolve.rs`). No repoint row records it, and `.specs/features/spec-abi-amendments/tasks.md:204` still names the old test. The new name also collides textually with the retired `spec_text::continuation_variables_are_core_functions` (`retired.tsv:210`). The target differs, so the ledger is not broken.

Fix: add a `replace` row to `repoints/T109.tsv` (or T105) and let `repoint` rewrite the prose.

#### P15-6 (Low): a worklist row added without being declared

`crates/piperine-repository-guards/worklists/long_functions.tsv` gained `LanguageItem::path` ("kept: one arm per variant") in 2db5a709b. Neither the task note nor the commit body mentions it. design.md does prescribe "an arm in `LanguageItem::path`" per item, so the length follows from the design. It is still an allowance addition no task ordered.

Fix: declare it in T105's note, or express the paths as one `const` table `[(LanguageItem, &str); 66]`, which drops the row.

#### P15-7 (Low): form

- `AnalogTyping::named_ports` (`types/analog/analog.rs`) duplicates `ExpressionTyping::named_parameters` (`types/value/call.rs`) except for `DeclKind::Port` vs `FnParam`. The "required = params minus trailing `Option`s" and arity block is written three times (`core_module_call`, `core_function_call`, `function_call`). Factor both into one helper.
- `core_function_class(..).unwrap_or(CoreFunctionClass::Constant)` (`analog.rs`, in `core_module_call` and `core_function_call`) falls back silently to the most permissive class. Every core item sits in a classed namespace, so a missing class is an internal error and must not be read as "allowed everywhere".

#### P15-8 (Low): the date of the user's decision

T107's decision is dated "2026-11-29" in `docs/spec/index.md` §0.11, design.md, tasks.md, the commit body and `types_analog/events.rs:118`. The commits are dated 2026-11-28. Confirm the date with the user, or correct it.

#### Phase 15 findings

| Finding | Severity | Status |
| --- | --- | --- |
| P15-1 T109 box: no S16 (nor S14) revision-note row | Medium | open |
| P15-2 T108 stop: four rows with no owning task; T114 unachievable | Medium | open |
| P15-3 stale D14, refusal text with `Static`, `lib.msl` doc | Low | open |
| P15-4 bare-`Dc` test does not pin `E0161` | Low | open |
| P15-5 `continuation_variables_are_core_functions` rename without repoint | Low | open |
| P15-6 `long_functions.tsv` row undeclared | Low | open |
| P15-7 duplicated binding helpers; silent class fallback | Low | open |
| P15-8 decision dated in the future | Low | open |

### Phase 15 — re-verification (fix round 1, 7c42f94ca)

**Verdict**: PASS. P15-1 to P15-8 are closed. Two new Low notes remain open; neither blocks the phase (P15-9, P15-10).
**Head**: 7c42f94ca on `feature/code-clarity-p15`.
**Verifier**: independent sub-agent (Opus). I reran the gates with target-a, after touching the guards crate's sources.

| Gate | Result |
| --- | --- |
| `**Build**` line (`--workspace --all-targets`) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 48 result lines, 1 463 passed, 0 failed |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |
| `cargo test -p piperine-transpile --test golden` | 7 passed, 0 failed |
| `cargo test -p piperine-cli --test twins --test book` | 24 passed, 0 failed |
| `cargo test -p piperine --test book` | 357 passed, 0 failed |
| `cargo test -p piperine-parity` (whole) | 15 result lines, 653 passed, 0 failed |

Behaviour is unchanged. The round touches no `.msl` corpus, golden, twin or Book listing. The only product changes are the refusal form's name and text, `core_class` (where a silent fallback became `P0004`), the shared argument helpers and the `PATHS` table. All valid-program gates are green.

| Finding | Re-check | Status |
| --- | --- | --- |
| P15-1 | `docs/spec/index.md` §0.11 has rows S14 (§22.1.5) and S16 (§14 rule 1, §22 rule 3, Part II §6); I checked that the anchors resolve | closed |
| P15-2 | Notes under T112 ("T112 owns closing them", listed for review at T155) and under T114 (the empty-allowance box depends on it); design.md "Decisions of T108" 3 adds the owner line | closed |
| P15-3 | D14 now says `bound_step` is refused by its class (`E0450`). The refusal is `AnalysisOfSomethingOtherThanAnAnalysisVariant`, "`analysis` of something other than a variant of `Analysis`", in `forms.rs` and `registry.json` alike; `git grep` finds no old name outside history. `lib.msl` and `.pre` are rewrapped and name the modules and `settle` | closed |
| P15-4 | `assert_eq!(bare, ["E0161"])` | closed |
| P15-5 | `repoints/T105.tsv` replaces `continuation_variables_are_builtin_functions` with `continuation_variables_are_core_functions`; the prose at `spec-abi-amendments/tasks.md:204` follows. That line is a follow-up note, not a proof claim, so the edit is the same one `repoint` would make | closed |
| P15-6 | `LanguageItem::PATHS: [(LanguageItem, &str); 66]` is the one table; `all()` derives from it; the `long_functions.tsv` row is gone | closed (see P15-9) |
| P15-7 | `named_parameters` serves functions and core modules (`FnParam \| Port`; a fn has no port children and a module no `FnParam`); `required_arguments` and `checked_required_arguments` replace the three copies; `core_class` reports `P0004` instead of falling back to `Constant` | closed |
| P15-8 | the date is kept and annotated: the decision was dated 2026-11-29, the commits 2026-11-28 local time | closed |

**On `path()`'s `.expect` (judged).** `path()` is now `PATHS.iter().find(..).expect("every language item has a row in PATHS")`. The old exhaustive `match` checked at compile time that every variant had a path. Now a variant added without a `PATHS` row compiles, is missing from `all()`, and panics only when `path()` is called on it. `is_declared_by`'s exhaustive match still forces an arm, but not a row. I accept the trade, because the table removes the 66-arm function, but recorded it as P15-9.

#### P15-9 (Low): nothing checks that `PATHS` is complete

Fix: a unit test or `const` check that the items of `PATHS` are distinct and that each variant named in `is_declared_by` has a row. Alternatively, `path()` returns an `Option` and the caller reports `P0004`.

#### P15-10 (Low): design.md's T101 recipe still names the old shape

`.specs/features/code-clarity/design.md:504` reads "a later item is one `LanguageItem` variant with its arm in `LanguageItem::path` … and its entry in `LanguageItem::ALL`". The module doc of `language_items.rs` was updated to "one more row of `PATHS`"; the design was not. Fix: point it at `PATHS` and `is_declared_by`.

| Finding | Severity | Status |
| --- | --- | --- |
| P15-1, P15-2 | Medium | closed |
| P15-3 to P15-8 | Low | closed |
| P15-9 `PATHS` completeness not checked | Low | open (non-blocking) |
| P15-10 design.md:504 recipe stale | Low | open (non-blocking) |

### Phase 17 (B8 (a) Named variadic, `emit`, the reserved streams, `include_str`, T115 to T123)

**Verdict**: FAIL (four Medium findings, five Low, three notes). Every gate is green, and records, goldens and twins are unchanged.
**Head**: 33cf5b3c0 on `feature/code-clarity-p17`. Base 58d23e8c5 (`feature/code-clarity`).
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates myself, one cargo command at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-d`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, after touching `crates/piperine-repository-guards/src/*.rs`. I also probed the built `piperine` binary with small `.msl` files.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 49 result lines, 1 470 passed, 0 failed (`member_tables_scale_subquadratically` passed in this run) |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |
| `cargo test -p piperine-ir -p piperine-plan -p piperine-interp -p piperine-digital-solver` | 464 passed, 0 failed |
| `cargo test -p piperine-transpile` | 168 passed, 0 failed (the `mutated.rs` panics in the log are expected mutation cases) |
| `cargo test -p piperine-api` | 309 passed, 0 failed |
| `cargo test -p piperine-cli` | 144 passed, 0 failed |
| `cargo test -p piperine --test book --test integrated` | 399 passed, 0 failed |
| `cargo test -p piperine-parity` (whole) | 15 result lines, 658 passed, 0 failed (the `rt.rs:335` panics are the expected-panic cases) |

#### Checks

| Check | Evidence | Holds |
| --- | --- | --- |
| Done-when boxes T115 to T120, T122 | the named tests exist and pass in the gates above; `grep -rn 'emit!\|include_str!' --include=*.msl .` finds nothing; the remaining Rust hits are parse-error tests and comments | yes |
| T121 and T123 box `the_revision_note_names_every_special_case_removed passes` | the test does not exist on this branch (lane F, T114) | ticked but not met (P17-7) |
| Approved text intact | tasks.md diff removes only `- [ ]` lines (ticked); Departures and `>` notes added | yes |
| Departures annotated | tasks.md has T115 to T123; design.md has T116 to T119 only | partly (P17-6) |
| Records, outputs and goldens identical | no golden, `.stdout`, twin or expected-record file in the diff; twins, Book, golden and parity are green; `fatal` → `finish(failed: true, msg)` gives the same field order `finish, failed, msg` (`finish_and_check_are_the_writers_of_the_reserved_streams`) | yes |
| T120 rewrite | I sampled about 25 rewritten sites across `.msl` and Rust strings: only `emit!(`→`emit(` and the top-level `=`→`:` changed. No `==`, `<=` or `=` inside a value was touched (`if … == …` field values are intact) | yes |
| No test lost or weakened | removed tests: `macros_other_than_emit_and_include_str_report_e0901` → `every_macro_reports_e0901`, `only_two_built_in_bang_forms_exist` → `no_built_in_bang_form_exists`, `e0605_a_reserved_stream_field_has_a_fixed_type` → `e0603_…`, the two `an_emit_statement_…_e0601` → `an_emit_bang_reports_e0901_naming_the_function`, `e0602_*` → `e0180_*`/`e0145_*` | the renames are sound, but E0602 lost every test (P17-1), FIX-01 AC 3's proof is vacuous (P17-2), and one clause was dropped with no replacement (P17-8) |
| Ratchets only shrank | `free_functions` −2, `std_items_found_by_spelling` −2 rows, `undocumented_items` −1, `long_functions` −1, `proof_ledger` −3. Additions: target plan 16→17 (ordered), glossary `variadic`, dictionary `forwards` (both stated in Departures) | yes |
| Spec, Book and Appendix consistent | §3.2.11–17, §19, §20, §22.6/22.9, A.1, B.1 (58), B.3; Book `RecordValue` rows | mostly; README and stale strings (P17-4, P17-8) |
| Code rules | read of `types/value/variadic.rs`, `elab/digital/records.rs`, `generics/bounds.rs`, `ty.rs`, `piperine-ir/src/reserved.rs`, parser diffs | no free functions, macros, `#[allow]` or abbreviations added. Spelling special case in the parser (P17-3); form notes (P17-9) |
| Commit subjects and trailer | `git log 58d23e8c5..HEAD`: the nine task subjects plus `chore(specs): drop the uncited-test rows T119's notes now cite`; trailer present on all ten | yes |

#### Judgements on the coordinator's decisions

- **T116: `()` is refused as a field (`E0606`) rather than given a width-0 `Repr`.** Accepted. A width-0 `Repr` would add a §2 row and an IR layout for a field that carries nothing. The probe `emit("b", u: ())` gives `E0606` with a clear message.
- **T118: `RecordValue` covers `Repr` types, `str`, and structs, tuples, arrays and `Option`s of them.** Accepted on merit. CC-09 forbids refusing records that models write today, and design.md says to stop if a carried type falls outside both groups. `docs/spec` says so in §22.9.1 rule 1 and `std/records.msl`, and the Book does in its two `RecordValue` rows. The feature spec does not: `spec.md` Assumption 14 is approved text and still reads "implemented for the `Repr` types and `str`". It should be amended at T155 if the user confirms. Also, design.md's T116 paragraph ("`RecordValue` is exactly the `Repr` types and `str`") now contradicts its T118 paragraph and should say it was superseded.
- **T117: per-record instantiation is realized by inlining.** Accepted. A record type is no IR value. §3.2 gains a Resolution, and nothing observable separates "one instance per record type" from "one inlined instance per call". A left-out optional parameter read in the body fails loud (`P0001`, probe), and is not silently zero.
- **T119: `finish = false` can no longer be written.** Accepted as a language consequence, since `finish` always raises the field. However, the parity test that proved the `false` case was left in place under its old name and comment (P17-2). Moving the lang `files` fixtures to stream `notes` does **not** weaken them: those tests prove file reading (E0612/E0613, the read-once rule), and the stream only needs to accept a `str` field.
- **T120: the removed clause of `a_repeated_or_reserved_field_is_e0604`.** The semantics are justified: an `Event` in an argument position is read as `bool` (§13), and the probe `emit("a", e: clk.rise())` is accepted. But the clause was deleted, not turned into a positive assertion, and the test name still says "reserved" (P17-8).
- **T122/T123: the generic E0901 help.** Accepted. The help names both functions for any macro, which meets A.1 rule 4 ("whose help names the function"). It is slightly noisy for `foo!(…)`.
- **Appendix B 60 → 58, `b1_counts_60_constructs` asserting 58.** Not accepted as named (P17-5).
- **`ReservedStream` in `piperine-ir`.** Accepted. It is the one spelling of `"sim"`/`"checks"`, and `the_texts_of_the_reserved_streams_are_in_one_file` scans every `crates/*/src` up to `#[cfg(test)]`. The field names a host interprets (`"finish"`, `"failed"`, `"pass"`) are still spelled in `api`/`transpile`. A5 named only the streams (note N2).
- **The `member_tables_scale_subquadratically` flake.** It passed here. It is an unchanged, pre-existing wall-clock ratio test (`crates/piperine-lang/tests/pom/design.rs:349`) that can fail under concurrent builds. It is not caused by P17 (note N1).
- **§0.11 revision-note format.** Acceptable as a placeholder (Id, special case, removed by, now; S1–S3). A merge conflict with lane F's §0.11 table is expected in `docs/spec/index.md`. Lane F's T114 owns the final format; I did not touch it.

#### P17-1 (Medium): `E0602` has no test, and it is reachable

The phase deleted every `E0602` test: `tests/book/errors.rs` `e0602_is_an_emit_without_a_literal_stream_name`, `e0602_an_emit_has_no_format_string`, and the three parse fixtures of `msl/errors.rs`. The Book rows moved to `E0180`/`E0145`. The code is now only raised at `crates/piperine-lang/src/elab/digital/records.rs:169`, and no test in the workspace names it. It is reachable: `fn pick(b: bool) -> str { if b { "x" } else { "y" } }` … `emit(pick(b), a: 1.0);` in a reaction gives `E0602` (probe). Fix: add a test with that source (for example in `crates/piperine-parity/tests/source_io/records.rs`, or in `types_analog/events.rs` if it fires at check level), and a Book row for `E0602` if the Book lists §19's codes.

#### P17-2 (Medium): FIX-01 AC 3's proof is now vacuous under its old name

`crates/piperine-parity/tests/fixes/finish.msl` `Idle` lost its two `emit!("sim", finish = false)` sites. `a_finish_field_false_or_unknown_runs_to_stop` (`crates/piperine-parity/tests/source_values/fixes.rs:293`) still says "a `sim` record with `finish` false (at 1 ns) or unknown (at 2 ns) leaves the run to its `stop`". No such record exists any more. `.specs/features/msl-fixes/proofs.md:12` (C3) and `crates/piperine-repository-guards/data/parity_oracles.tsv:86` still cite it as that proof. Fix: rename it (for example `a_run_without_finish_runs_to_stop`) through a repoint ledger, rewrite its comment, and annotate msl-fixes C3. Either remove the host's `finish` false branch as dead, or prove it at the API level with a synthesized `sim` record.

#### P17-3 (Medium): the parser still recognizes `emit` by its spelling, so a macro in an item position is not `E0901`

T122 added `stray_emit` (`crates/piperine-lang/src/msl/parser/item.rs:501`, `select! { Token::Ident(s) if s == "emit" … }`) and kept the same test in `crates/piperine-lang/src/msl/parser/msl.rs:311`. As a result, `emit!("a", x = 1);` at a file's top or in a module body is `E0901`, but `foo!("a", x = 1);` in the same positions is `E0900` ("unexpected identifier `foo`, expected item" / "unexpected `!`") (probes). A.1 rule 4 and the `E0901` row say any `path '!'` delimiter is a macro. This phase exists to remove special cases, and this one is a fresh special case keyed on a spelling. The spelling guard does not see it (no allowance row for these two files). Fix: recover on `IDENT '!' ('(' | '[' | '{')` generically in both positions, with `ParseDiagnostics::macro_error`. Extend `every_macro_reports_e0901` to a module body and a file's items with a non-`emit` name.

#### P17-4 (Medium): README still shows the removed form

`README.md:171`, `:180` (`emit!("trip", v = v(a));`) and `:252` present `emit!` as the language's output. That code is now an `E0901` parse error. The README is the project's showcase, and no task of the phase listed it. Fix: rewrite the three lines to `emit("trip", v: v(a))` / "`emit`", and add a line to T121's Departures. `GAPS.md` L75 ("A `fn` that calls `emit!`") should follow too.

#### P17-5 (Low): `b1_counts_60_constructs` asserts 58

`crates/piperine-lang/tests/spec_structure/structure.rs:155`: the name and the comment say 60, and the body asserts 58. A reader of a failure or of a citation is misled. Fix: rename to `b1_counts_58_constructs` with a repoint row (T11's ledger and the `undeclared_words` row cite the old name), update the comment (58 since code-clarity T123: `emit!` and `include_str!` left), and assert that B.1.2 lists neither `` `emit!` `` nor `` `include_str!` ``.

#### P17-6 (Low): design.md has no departures for T120 to T123, and T123 changed spec-level facts it does not predict

These phases changed the spec in ways design.md does not state:
- `E0611` moved from parse to elaboration;
- `emit("…");` in a module body is now `E0900` (it was `E0601`);
- a non-`str` stream is `E0180` (design.md's `E0602` wording implies `E0602`);
- A.1 renumbered;
- B.3.2's constraint 7 was deleted, so the list now jumps from 6 to 8 (`appendix_b_grammar.md:246`/`:265`).

Fix: add "Departures of T120–T123 (as built)" under the `emit`/`include_str` heading of design.md, and mark the T116 paragraph's "exactly the `Repr` types and `str`" as superseded by T118.

#### P17-7 (Low): two boxes ticked for a test that does not exist

T121's second box and part of T123's second box ("the revision note names S3", via `the_revision_note_names_every_special_case_removed`) are ticked. The test is lane F's (T114) and is absent here. The note under the box says so, but the box asserts "passes". Fix: untick both, and leave them for the merge with lane F, where §0.11's table must be reconciled.

#### P17-8 (Low): stale names, comments and a dropped clause

- `crates/piperine-lang/tests/types_analog/events.rs:394` `a_repeated_or_reserved_field_is_e0604` now covers neither reserved fields nor the event clause. Rename it (`a_repeated_field_is_e0604`), and add a positive assertion that `emit("s", e: clk.rise())` is accepted as a `bool` field.
- `events.rs:679` `an_emit_to_a_reserved_stream_is_e0603` says "in either form", but there is now one form.
- `uncited_tests.tsv` row `every_macro_reports_e0901` still says "'emit!' and 'include_str!' are grammar forms" and "A.1 rule 6" (now rule 5).
- `crates/piperine-lang/tests/elab_structure/files.rs:43` still says "(the `msg` of a `sim` record)", but the stream is now `notes`.
- `std_declarations.rs:142` ("a field expression of `emit!`") and `piperine-interp/tests/interpreter/frozen.rs:689` still name the old form.
- The Book's E0901 row (`docs/book/content.html:6772`) says "`emit!` and `include_str` included". The second name lacks its `!`.

#### P17-9 (Low): form

- `elab/digital/records.rs:57-61`: two stacked comments, the first describing the third arm. Put each comment above its own arm.
- `reserved_callee` (`:154`) repeats the head of `reserved_writer` (`:119`), and `reserved_writer(expr)` is evaluated twice in one match guard (`:62`).
- `named_variadic` is written twice, identically: `types/value/variadic.rs:36` and `elab/digital/records.rs:84`. Make it one `Design` or POM query.
- `crate::msl::Span` is written inline at `records.rs:189`, where an import would do.
- `std/io.msl`: the new `include_str` declaration has no `///`, and the `//!` line does not list `check` and `include_str`.
- `emit_writes_the_records_it_wrote_before` no longer compares two spellings (necessarily, after T122). It never checks the value of the `half` field.

#### Notes

- **N1**: `member_tables_scale_subquadratically` is a wall-clock ratio and flakes under concurrent builds. It is pre-existing and not P17's. A later task may want an operation count instead of a time.
- **N2**: the reserved field names (`finish`, `failed`, `pass`, `margin`) are still compared as text in `piperine-api` (`record.rs`, `verdict.rs`) and `piperine-transpile/src/print/record.rs:222`. A5 covered only the stream names. Consider `ReservedStream` field constants for spec-closure.
- **N3**: the expected conflict with lane F on `docs/spec/index.md` §0.11 (two tables of special cases) is to be merged at T114/T155, not here.

#### Phase 17 findings

| Finding | Severity | Status |
| --- | --- | --- |
| P17-1 `E0602` reachable but untested after its tests were deleted | Medium | open |
| P17-2 FIX-01 AC 3 proof vacuous, name/comment/proofs.md stale | Medium | open |
| P17-3 parser special-cases the spelling `emit`; `foo!(…)` in item positions is not `E0901` | Medium | open |
| P17-4 README shows `emit!` | Medium | open |
| P17-5 `b1_counts_60_constructs` asserts 58 | Low | open |
| P17-6 design.md lacks T120–T123 departures; B.3.2 list gap | Low | open |
| P17-7 T121/T123 boxes ticked for a lane-F test | Low | open |
| P17-8 stale names, comments, dropped event clause | Low | open |
| P17-9 form | Low | open |

### Phase 17 — re-verification (fix round 1, 347d9f94b)

**Verdict**: PASS. All four Medium findings and all five Low findings of Phase 17 are closed, every gate is green, and no record, golden or twin changed (the fix commit touches no `.msl`, golden or expected-output file). Two Low notes stay open and block nothing.
**Head**: 347d9f94b on `feature/code-clarity-p17`.
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates on `/var/tmp/piperine-target-d` after touching the guards' sources, and reran my round-1 probes on the rebuilt binary.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 1 470 passed, 0 failed |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |
| `cargo test -p piperine-ir -p piperine-transpile -p piperine-api -p piperine-cli` | 785 passed, 0 failed |
| `cargo test -p piperine-parity` | 658 passed, 0 failed |
| `cargo test -p piperine --test book --test integrated` | 400 passed, 0 failed (one more than round 1: the new `E0602` test) |

#### Findings

| Finding | Closed by | Status |
| --- | --- | --- |
| P17-1 `E0602` untested | `tests/book/errors.rs` `e0602_is_an_emit_whose_stream_is_no_text_known_at_elaboration` (my probe's source: `emit(pick(b), …)`), with a Book cheat-sheet row and an inventory claim row | closed |
| P17-2 FIX-01 AC 3 proof vacuous | renamed to `a_run_that_never_calls_finish_runs_to_stop` (`repoints/T119.tsv`); the comment is rewritten; msl-fixes `tasks.md` C3, `proofs.md` and `parity_oracles.tsv` follow; new `piperine-api` test `a_false_finish_field_does_not_end_the_run` | closed (note R17-1) |
| P17-3 parser special case on the spelling `emit` | `TokenInput::macro_head()` (`IDENT '!'` then a delimiter, nothing consumed) in both item positions. In `item.rs` it is tried last, so `macro_rules!` keeps its own item; `macro_rules! x {` does not match the head anyway. `every_macro_reports_e0901` now covers `foo!`/`emit!` at a file's top and in a module body. My probes `g.msl` and `i.msl` (`foo!(…)`) now give `E0901` (they gave `E0900` in round 1) | closed |
| P17-4 README/GAPS show `emit!` | README lines 171, 180 and 252 and GAPS L75 rewritten | closed |
| P17-5 `b1_counts_60_constructs` | `b1_counts_58_constructs` (`repoints/T123.tsv`, `undeclared_words` row); it asserts that neither `` `emit!` `` nor `` `include_str!` `` is a B.1.2 row | closed |
| P17-6 design.md departures | "Departures of T120–T123 (as built)" added; the T116 paragraph is marked superseded; B.3.2's constraints are renumbered 7–13 with their citing sentence. No other text cites those numbers (grep) | closed |
| P17-7 boxes ticked for a lane-F test | both boxes unticked, each with a re-tick note for the lane merge | closed |
| P17-8 stale names and texts | `a_repeated_field_is_e0604_and_an_event_field_is_a_bool` (`repoints/T120.tsv`; msl-digital C49 follows) now asserts that an `Event` field is accepted; the "either form" comment, the `uncited_tests` row, `files.rs:43`, `std_declarations.rs`, `frozen.rs` and the Book E0901 row are fixed | closed |
| P17-9 form | the comments sit on their arms; `reserved_writer` returns the item and the function and is evaluated once; `reserved_callee` is deleted; `Design::named_variadic` is the one copy (types, elab and the classifier's `has_named_variadic` all use it); `Span` is imported; `include_str` has a `///` (also in `.pre` and §22.6.4's fence); the `io.msl` `//!` line lists `check` and `include_str` | closed |
| N2 reserved field names | `piperine_ir::ReservedField` (`finish`, `failed`, `pass`, `margin`) beside `ReservedStream`, used by `api` (`record.rs`, `verdict.rs`), `transpile` (`print/record.rs`) and the elaborator (`finish`'s raised field) | closed |

#### Judgement: keeping the host's `finish` false branch

Accepted. MSL can no longer write `finish: false`, but the field is still a value field of the `sim` stream on the transpiled runtime (`commits_.finish(value)`), and the host's `Streams::finish_of` still reads it by value. Deleting the branch would change the ABI's record semantics, which is no part of this phase. The proof moved to the host, where the decision is made.

#### Notes (Low, not blocking)

- **R17-1**: `a_false_finish_field_does_not_end_the_run` (`crates/piperine-api/tests/records/records.rs:374`) proves only `Record::holds("finish")` on hand-built records, not a run that goes on past a false `finish`. It spells `"sim"`/`"finish"` instead of `ReservedStream`/`ReservedField`, which is allowed in test code. A stronger proof would feed a `sim` observation with `finish = false` through `Streams::finish_of`.
- **R17-2**: the verdict code still compares `"kind"`, `"name"` and `"target"` as texts (`verdict.rs:95-96`). These are fields of `check` that only the host's target tally reads, outside A5's scope and `ReservedField`'s four. Left for spec-closure if wanted.

### Phase 16 (B7 II with B8 (b), (c): `Range`, `Iterator`, `Option`, the method catalogue, T110 to T114)

**Verdict**: FAIL (three Medium findings, five Low). Every gate is green, and no golden, twin, record or Book output moved.
**Head**: 975c6a92b on `feature/code-clarity-p16`. Phase diff: `7bf4eb280..975c6a92b` (the second parent of the merge f3bc36055, so P17's work is excluded; the merge base 986e3233f is its ancestor). Commits e8809366d, 7e10a960b, fc2c44827 (post-merge fix), e53411a79, 05b4861d7, 975c6a92b.
**Verifier**: independent sub-agent (Opus; author != verifier). I reran the gates myself, one cargo command at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, `TMPDIR=/var/tmp/piperine-tmp-a`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, after touching `crates/piperine-repository-guards/src/*.rs`. I also probed the built `piperine` binary with small `.msl` files.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` (Build line) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards --test suite` / whole crate | 29 passed / 11 result lines, 122 passed, 0 failed |
| `cargo test -p piperine-lang` | 49 result lines, 1 476 passed, 0 failed |
| `cargo test -p piperine-lang-fixtures` | 7 passed, 0 failed |
| `cargo test -p piperine-transpile` | 168 passed, 0 failed (the `mutated.rs` panics are the expected mutation cases) |
| `cargo test -p piperine-cli` | 144 passed, 0 failed |
| `cargo test -p piperine --test book --test integrated` | 400 passed, 0 failed |
| `cargo test -p piperine-parity` (whole, `source_values` included) | 15 result lines, 658 passed, 0 failed (the `rt.rs:335` panics are the expected-panic cases) |
| `cargo test -p piperine-api -p piperine-plan -p piperine-ir -p piperine-interp` | 19 result lines, 613 passed, 0 failed |

#### Checks

| Check | Evidence | Holds |
| --- | --- | --- |
| Done-when boxes T110 to T113 | named tests exist and pass (`option_range_and_iterator_are_std_declarations`, `every_method_of_the_appendix_catalogue_is_declared_in_std`, `a_generic_method_with_an_fn_bound_checks_and_elaborates`, `an_extern_intrinsic_method_is_found_by_the_ordinary_lookup_and_lowers_by_its_binding`); probes: `Range { }` is `E0186`, `extern "intrinsic" struct` outside std is `E0125`, `fn f(r: Range<u8>)` and `let i: Iterator<f64> = ..` are `P0001` | yes |
| T114 boxes | builtins allowance 4 (carrier rows), spelling 97 in 30: departure annotated; `the_revision_note_names_every_special_case_removed` exists and passes; P17's two unticked boxes re-ticked | partly (P16-3) |
| Approved text intact | tasks.md diff removes only `- [ ]` lines and P17's two `>` unticks; departures and notes added under each box; design.md has "Decisions of T110" to "T114" | yes |
| Valid programs unchanged | no golden, `.stdout`, twin or record file in the diff; transpile goldens, twins, Book, parity green. Probes: `Option::Some`, a model's own `Option`, `enum Mode { None, .. }` with `use Mode::*`, `map`/`sum`/`unwrap_or_else`, `Float<N>`/`UInt<N>` generic functions, `rev().sum()` on a range, a user trait impl on `f64` all check | yes |
| Refused-program changes declared | `Range<T>`/`Iterator<T>` written by a model `P0001` (H.9, §1.5.11); intrinsic struct expression `E0186` (`E0186` row); `.rise()`/`.fall()` and removed names `E0161` on every receiver (Appendix H rule 1, Appendix G removed-names row; design T114 2, 3) | yes |
| No test lost or weakened | removed: `an_extern_intrinsic_method_is_refused_p0001` and `a_generic_function_with_an_fn_bound_checks_but_a_generic_method_is_refused_e0180`, both inverted on purpose (the form now exists), renamed in design.md T112 9 / tasks T113 note. No repoint ledger needed (the claims inverted). The T100 contract table still cites the old names (P16-4) | yes, citation stale |
| Ratchets only shrank | builtins 7 → 4, Appendix H 75 → 0, spelling 172 in 44 → 97 in 30, `free_functions` −2, `repeated_type_names` −2, `undeclared_words` −6, `undocumented_items` −5. Added: `long_functions` +2 (`IntrinsicBinding::method`, one arm per variant; `Inference::unify`, one arm per type form: both acceptable), `uncited_tests` +1 (P16-4), glossary `revision` (used by the §0.11 test) | yes, one row avoidable |
| Spec Part VII | §22.10 to §22.12 follow §22.9 Records; each fence equals its `std` file (library tests green); Sources, Index and engine rows present; §0.11 rows S4 to S6, two broken anchors fixed | yes |
| Spec consistency | Part I §3 rule 10 says an intrinsic method is "typed from its declared signature" (`part_i_values.md:974`); 17 are not (P16-2). Appendix G D2 (`appendix_g_scope.md:434`) still says the catalogue's names "exist without a declaration" (P16-8) | no |
| Book | library chapter gains `std::sequences`, `std::option`, `std::numbers`, engine rows (39), cheat sheet; Book tests green | yes |
| Code rules | no free functions, macros, `#[allow]` or abbreviations added; `IntrinsicBinding`, `RemovedNames`, `NumberFamily`, `CarrierMethod` are types with methods. Row-index constants (P16-7) | mostly |
| Commit subjects and trailer | the five task subjects plus the post-merge `fix(lang)`; trailer on all six | yes |

#### Judgements on the coordinator's decisions

- **T110: a model writing `Range<T>`/`Iterator<T>` is `P0001`, `let` annotations included.** Accepted as declared (H.9, §1.5.11), with the cost stated: S5 is only half removed, since the types are now nameable by `std` alone, and an unannotated `let` accepts what an annotated one refuses. The wording is wrong for the `let` case (P16-5). The reason (a written `Iterator<T>` loses reversibility) is sound.
- **T111: `Option::Some(x)` accepted; a model's `Option` is just an enum.** Accepted. It is what an ordinary enum gives, and probes confirm that a model's own `Option` and `None` variant shadow cleanly.
- **T112: the four carrier methods stay `BUILTINS`.** Accepted on merit. `changed`/`prev` belong to a declaration kind (carrier, param, array element), not a value type; a local `f64` must not gain them, and no bound of the language ranges over declaration kinds. A `Carrier` bound would be a new language form (S10's family), which is the user's call at T155. The carrier rows are now read by row (`Builtin::of`), not by spelling.
- **T112: `Float<N>` const-generic impl target.** Accepted. It is general (a user `fn f<const N: usize>(x: Float<N>)` checks, §1 rule 5).
- **T112: `numbers.msl` writes `Float<N>` instead of `Self`.** This is a defect to fix, not an acceptable state (P16-1).
- **T112/T113: 17 methods typed by contract.** Partly accepted. Reversibility (`iter`, `enumerate`, `rev`, and `map`/`filter`/`zip` keeping it) and the inlined in-place closure are real engine contracts that `Iterator<T>` cannot carry, and §22.10 states them. `expect` and `contains` need no contract, though: `msg: str` is already a §3 type, and `T: PartialEq` can be a bound on a separate `impl<T: PartialEq, const N: usize> [T; N]` (today it is a doc comment, the S15 pattern). Part I §3 rule 10 also does not say that any method is typed by contract (P16-2).
- **T113: array methods in `sequences.msl`.** Accepted.
- **T114: `RemovedNames` table.** Accepted. It words a refusal only after the resolver or lookup has already missed (`imports.rs`, `call.rs:method_not_found`), and decides nothing.
- **T114: removed methods `E0161` on every receiver; `.rise()`/`.fall()` on a non-carrier `E0161`.** Accepted. This aligns with Appendix H rule 1 and Appendix G. It leaves `x.changed()` on a local `P0001` (P16-6).
- **T114: spelling allowance 97 in 30, not empty.** Partly accepted (P16-3). Most of what remains is lexer, parser, printer and keyword (`crate`/`self`/`super`/`Self`) text, which the guard should not measure at all. About 25 of the rows are item lookups by spelling that T114's "the remaining string comparisons go" covers.
- **Glossary `revision`, the revision-note test.** Accepted. The test checks every link of each removed case and found the two broken S3/S15 anchors.

#### P16-1 (Medium): `Self` in a generic `impl` has no arguments; the workaround in `std` leaves a user-visible bug unowned

`Frame::SelfTy` (`crates/piperine-lang/src/pom/resolve/names.rs:371`) resolves `Self` to the last segment's resolution of the self type, without its generic arguments. T112 met this and wrote `Float<N>`/`UInt<N>`/`Int<N>` (and T113 wrote `Option<T>`) where Appendix H writes `Self` (design.md "Decisions of T112" 6). The bug is not `std`-only. Probe: `enum Maybe<T> { No, Yes(T) } impl<T> Maybe<T> { fn same(self) -> Self { self } }` gives `E0187` "`Maybe` takes 1 generic arguments, found 0". That contradicts §1.2.13 and §3.7.2 ("`Self` is the type the trait is implemented for"). The bug predates the phase (names.rs is unchanged except one line), but the phase found it and left no owner: no task, no ROADMAP row, no test. Under "code follows spec" this is a defect. **Fix**: make `Self` in an `impl` the full self type, with the impl's generic parameters as arguments; add a test with a user generic `impl` returning `Self`; then let `std` write `Self` as Appendix H does. Or, at minimum, add an owning task and a test that pins the current refusal.

#### P16-2 (Medium): Part I §3 rule 10 says intrinsic methods are typed from their signatures; 17 are not, two of them needlessly

`part_i_values.md:974` says an `extern "intrinsic"` method is "typed from its declared signature". `Method::is_typed_by_contract` (`crates/piperine-lang/src/types/callee.rs:129`) bypasses the declaration for 17 rows (`call.rs` `method_on_value` sends them to `payload_row`). So the declared signature is not what the checker uses, which is S14's "the source says one thing, the compiler another" for those rows. Probes: `Some(1.0).expect(3)` gives `P0001` "a message that is not a string literal" although the declaration says `msg: str`. `a.iter().map(g)` with a named `fn g` or a closure variable gives `P0001`, although `F: Fn(T) -> U` admits both, and a user generic method with the same bound accepts them (T113 5). No test checks that each contract row's result agrees with its declared signature. **Fix**: (a) type `expect` from its signature (every `str` is a text at elaboration). (b) Declare `contains` in `impl<T: PartialEq, const N: usize> [T; N]` and type it from its signature. (c) Amend §3 rule 10 to name the contract-typed rows and point at §22.10 and H.7 rule 3. (d) Add a test asserting that each contract row's result fits its declared signature.

#### P16-3 (Medium): T114 left item lookups by spelling that its task names

T114 "What": "`types::Method`'s name table and the remaining string comparisons go". The departure keeps 97 comparisons in 30 files. Most are not item lookups (lexer 13, parser, printer, path keywords), and they belong outside the guard's measure, not in its allowance. Others are item lookups by spelling that T114 could delete:
- The S17 primitive rows matched by `id.info().name` spelling in three duplicate tables: `types/carrier/carrier.rs:258-264`, `types/value/lowering.rs:42-51` and `types/traits/impl_table.rs:344-350` (`"fN"`, `"bool"`, `"str"`, `"uN"`, `"iN"`, `"usize"`, `"isize"`, `"Event"`). This is the same pattern `NumberFamily` replaced for `UInt`/`Int`/`Float` in this very phase.
- `pom/resolve/context.rs:396` `name == "default"`: the member of the `std` trait `Default` (T103), found by spelling. It is `LanguageItem::DefaultFunction`.
- `pom/resolve/classify.rs:109` `t.info().name == "Nature"` and `:423` `== "Fn"`: S10 rows found by spelling.

**Fix**: add a `BuiltinId` primitive classification, as `NumberFamily` does, used by the three tables; read `Default::default`, `Nature` and `Fn` by item or row. Narrow `no_std_item_is_found_by_its_spelling` to exclude the lexer, parser and printer (token text is not an item), so the allowance can reach empty as T114's box requires. Anything still left is listed for T155 by name.

#### P16-4 (Low): the T100 contract table cites two deleted tests; an uncited row was added instead

`tasks.md:4110` and `:4113` still name `an_extern_intrinsic_method_is_refused_p0001` and `a_generic_function_with_an_fn_bound_checks_but_a_generic_method_is_refused_e0180`. T103 updated its own row ("T103; was …"); T112 and T113 did not. Because the new name went uncited, T112 added an `uncited_tests.tsv` row. **Fix**: update both rows to the new names, with "T112: checks" / "T113: checks", and drop the `uncited_tests.tsv` row.

#### P16-5 (Low): the `P0001` for a written iterator or range type contradicts the program

`let i: Iterator<f64> = a.iter();` reports "an iterator that is not a chain written where it is used or bound by a `let` is not supported yet". The iterator *is* bound by a `let`; what is refused is the written type. The same holds for `RangeThatIsNotWrittenWhereIt` (`refusal/forms.rs:197`, `:335`). **Fix**: a form that names the written type ("`Iterator<T>` written in a model"), declared in H.9 beside the rule.

#### P16-6 (Low): `x.changed()` on a local is `P0001`, `x.rise()` is `E0161`

`call.rs:481` exempts a carrier-method name from `E0161` on a closed receiver, so `let x = 1.0; x.changed()` says "not supported yet". The language will never support it (design T112 7), and `x.rise()` on the same receiver is now `E0161`. **Fix**: drop the exemption so it is `E0161` (Appendix H rule 1, B.1), and declare the change.

#### P16-7 (Low): builtin row indices are bare constants

`pom/builtin.rs:40-60` (`UINT_FAMILY_ROW = 6` … `INFLOW_ROW = 17`) must match the order of `BUILTINS`, and no test checks this. T111 already shifted every index by removing three rows. The post-merge fix fc2c44827 cured the same fragility for language items with a table column. **Fix**: give `BuiltinInfo` a role column (family or carrier method), or add a test that each constant's row has the expected name.

#### P16-8 (Low): Appendix G D2 is stale

`docs/spec/appendix_g_scope.md:434` still decides that "library names exist without a declaration: a closed catalogue …". After T112 and T113, every one is a `std` declaration. **Fix**: amend the decision text, or add a "superseded by S4 (§0.11)" note as D7 does.

### Phase 16 — re-verification (fix round 1, 782fe8253)

**Verdict**: PASS. All eight findings are closed, and three Low notes remain, none of which blocks. Every gate is green, and no golden, twin, record, Book or parity output moved (the fix commit touches none of those files).
**Verifier**: independent sub-agent (Opus). I reran the gates at 782fe8253 with the same environment as the first pass, after touching the guard sources, and probed the rebuilt binary.

#### Gates

| Gate | Result |
| --- | --- |
| Build line | 0 warnings, 0 errors |
| `piperine-repository-guards` (`--test suite` / whole crate) | 29 / 122 passed, 0 failed |
| `-p piperine-lang` | 1 483 passed (+7 new tests), 0 failed |
| `-p piperine-lang-fixtures` | 7 passed |
| `-p piperine-transpile` | 168 passed |
| `-p piperine-cli` | 144 passed |
| `piperine --test book --test integrated` | 400 passed |
| `-p piperine-parity` | 658 passed |
| `-p piperine-api -p piperine-plan -p piperine-ir -p piperine-interp` | 613 passed |

#### Findings re-checked

| Finding | Evidence | Closed |
| --- | --- | --- |
| P16-1 `Self` | probe `impl<T> Maybe<T> { fn same(self) -> Self }` checks; `numbers.msl` writes `Self`; `self_in_a_generic_impl_is_the_type_the_impl_is_written_for` covers a user enum, the float family and a width mismatch | yes |
| P16-2 contract rows | 17 → 3 (`sum`, `fold`, `zip`), named in §3 rule 10, with `every_row_typed_by_its_contract_agrees_with_its_declared_signature`. `Some(1.0).expect(3)` is `E0180` on `3`. `[P{..}].contains(..)` is `E0187` naming `PartialEq` (it was `E0180`; declared in §3 rule 10 and design.md). `map(g)`, `filter(small)` and `fold(0, step)` check and run (probe: an analog `pick` with `a.iter().map(g).sum()` runs). A mismatched `fn` is `E0180` against the bound, also for a user generic `fn` (new check, a refused program; declared in §3 rule 10). `rev` after `filter` stays `E0161`; `rev` after `map` checks (`Method::result_can_run_backward`) | yes |
| P16-2 `expect` at elaboration | the checker accepts any `str`; elaboration reads a literal or a `const` and otherwise refuses with `P0001` naming `expect`. **Judged acceptable.** It is honest (the fault text is a compile-time text, CAT-03 AC 8), and the claim moved from checker to elaborator through `repoints/T113.tsv`, with `msl-fixes/tasks.md`'s proof line updated. It is not weakened: `a str param` now checks because inlining gives the text | yes |
| P16-3 spelling | `BuiltinRole` column; `Ty::primitive(BuiltinId)` replaces the three tables; `Default::default` (resolve), `Nature`, `Fn` by item or role; the guard skips `src/msl/`; 97 in 30 → 47 in 22 | yes (note N2) |
| P16-4 | T100 table cites both new names; the `uncited_tests.tsv` row is gone | yes |
| P16-5 | `let i: Iterator<f64> = ..` gives "`Iterator<T>` written as a type in a model (H.9)"; H.9 says so; registry +2/−2 forms | yes |
| P16-6 | `x.changed()` etc. on a local `f64` is `E0161` (`a_carrier_method_on_a_local_value_is_e0161_like_rise`) | yes |
| P16-7 | row indices gone; `every_builtin_row_is_found_by_its_role_and_no_role_is_on_two_rows` | yes |
| P16-8 | Appendix G D2 amended, superseded note to S4–S6 | yes |
| Tests | no test deleted; one repointed (`expect_with_a_non_literal_message_is_p0001` → `elab_values::values::expect_with_a_message_elaboration_cannot_read_is_p0001`); seven added. `long_functions` −1 | yes |

#### Notes (Low, not blocking; for T155 or the next touch of the files)

- **N1: `and_then` with a named function is promised by the spec and refused at elaboration.** §3 rule 10 now says an `F: Fn(T) -> U` bound "admits a closure, a function's name or a closure variable". `Some(x).and_then(h)` checks, but at run elaboration it is `P0001` "a closure argument that is not a closure literal" (probe: analog `pick(v(p, gnd))`). The cause is the general rule that a function with an `Option` result is no value (`FunctionWithOptionParameterOrResultUsed`), recorded only in design.md. **Judged acceptable as `P0001`**, because the limit is general, not `and_then`'s own. But §3 rule 10 should name the exception, and the `P0001` text should name the real reason (a function whose result is an `Option`).
- **N2: residual spelling lookups are item lookups, not only keywords.** The T114 note says the 47 are "path keywords, attribute names and the like". Several are lookups of `std` items or removed names:
  - `types/analog/nature.rs:183` and `elab/digital/resolvers.rs:196` compare `"resolve"`, the method of the `std` trait `Resolve`;
  - `types/traits/derives.rs:216` compares `"default"`;
  - `types/generics/bounds.rs:372` compares `"clone"`, a removed name that belongs in `RemovedNames`;
  - `pom/resolve/context.rs:60` compares `"prelude"`, the `std` namespace.

  List them by name in the T155 review, or read them by language item.
- **N3: §22.10 and `std/sequences.msl` still say a closure is "written in place, its body inlined".** See `part_vii_stdlib.md:2452`, the `impl<T> Iterator<T>` doc at `sequences.msl:53`, and its fence at `:2503`. After P16-2 a function's name or a closure variable is also admitted. Reword it as "a closure literal is inlined, anything else is called as a function value", and update the file and its fence together.

### Phase 18 (B9 Names I: glossary and rename map, one module layout, the IR's names, T124 to T126)

**Verdict**: FAIL (one High gate failure, one High weakened test, two Medium, five Low). Printed IR text, goldens, twins, Book and parity are unchanged and green.
**Head**: 525200d57 on `feature/code-clarity-p18`. Base 314c249a8 (`feature/code-clarity`).
**Verifier**: independent sub-agent (Opus; author != verifier). Gates rerun with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, after touching `crates/piperine-repository-guards/src/*.rs`, one cargo command at a time.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 128 passed, **1 failed**: `every_unnamed_test_has_exactly_one_verdict` (P18-1) |
| `-p piperine-ir -p piperine-ir-fixtures -p piperine-transpile` | 333 passed, 0 failed (the `mutated.rs` panics are expected mutation cases) |
| `-p piperine-lang -p piperine-plan -p piperine-interp -p piperine-api` | 1 933 passed, 0 failed |
| `-p piperine-abi -p piperine-analog-solver -p piperine-solver` | 507 passed, 0 failed |
| `-p piperine-cli` | 144 passed, 0 failed |
| `-p piperine --test book --test integrated` | 400 passed, 0 failed |
| `-p piperine-parity` | 658 passed, 0 failed |

#### Checks

| Check | Evidence | Holds |
| --- | --- | --- |
| T124 allowance fell by deletions only | per-file multiset diff of every `undeclared_words.tsv`: no row added or raised, 2 014 → 1 360 | yes |
| T124 `NameWords` numeric-type change | `numeric_type_length` accepts only `f/i/u` + 8/16/32/64/128 at a word start and not followed by a lower-case letter; 6 asserts pin `from_f64`, `NearestF64`, `u128_bits`, `Utf8`, `elf64`, `f7`. Sound: the old splitter left a bare `f`/`u`/`i` | yes |
| T124 glossary (101) and dictionary (132) | dictionary additions are real words. Glossary additions are, with a few exceptions, user-facing spellings (MSL options `maxrounds`/`maxmicro`, stdlib `Tgate`/`Tribuf`, SPICE/Verilog-A names, tool names, Rust keywords). Lenient: P18-7 | mostly |
| T124 `renames.tsv` | 1 670 rows now (1 672 at T124; T125 deleted the three rows of the deleted `mod_rs_declares_only` helpers, unstated), 7 cells each; module rows cover every name T137 lists; type `new` names are unique except test types per file (`DeviceEnvironment`, `Laboratory`, `Rectangle`: test-only or one product + tests) | yes, with P18-5 |
| T124 `the_rename_map_is_complete_and_collision_free` | checks words, map-internal collisions, every allowance key mapped. It does not compare a new name with the names declared today | partly (P18-5) |
| T125 28 moves | `git show -M`: 28 × R100, no `.rs` content change, no `mod.rs` left, allowance re-keys net zero | yes |
| T125 docs | `docs/pom/model.md:1736,1742,1748` still cite `src/pom/reflect/mod.rs` | no (P18-4) |
| T125 `rs` glossary term with diode third column | the third column is enforced by `undeclared_other_meanings` (a renamed-away name fails the guard), so T136 is forced to clean it. `rev`/`diode_rev` is not stale (`tests/scenarios.rs:490`) | yes |
| T126 printed IR text unchanged | no golden, `.txt` or fixture text in the diff; `tests/text` goldens green | yes |
| T126 serde key changes | no persisted IR JSON (no cache/CLI/Book/spec shows IR JSON); only the hand-edited JSON of `tests/model/check.rs`, `tests/text/print.rs` follows | yes |
| T126 abi `ShapeStatement` | transpiler `use` and printed struct follow; the five transpile goldens are analog-only and hold no `Statement`; generated code compiles against the same tree | yes |
| T126 tests not weakened | `a_finished_ir_has_no_mutating_operation` no longer guards three handles | no (P18-2) |
| T126 IR names all spelled out | enum-variant named fields are not scanned (`Expression::Math { f, args }`, `Stimulus { mag }`, `Binary { op }`, `Call { args }`) | no (P18-3) |
| Repoints / ledger | `repoints/T125.tsv`, `T126.tsv` present; the four renamed tests exist | yes |
| Docs naming renamed Rust items | no doc/spec/CLAUDE.md/AGENTS.md names an IR item or abi `Statement` | yes |
| Code rules | `rename_map.rs`, `naming_rules.rs`, `structure_rules.rs`: methods on types, `///` docs, no macros or `#[allow]` | yes |

#### P18-1 (High): the guard suite is red at the head

`every_unnamed_test_has_exactly_one_verdict` (`crates/piperine-repository-guards/tests/worklists.rs:64`) fails: "rows whose test is gone or now cited: `piperine-ir	model	derives_imply_what_derivable_says`". T126's own Departures paragraph (`tasks.md:3313`) names the test, and `UnnamedTests::named_words` reads every `tasks*.md`, so the row added by T126 is now a stale verdict. The commit message claims "guards 129"; the paragraph was written after that run. Fix: delete that `uncited_tests.tsv` row (the test is cited now), or reword the Departures paragraph so it does not spell the test's name. Then rerun the guards.

#### P18-2 (High): `a_finished_ir_has_no_mutating_operation` silently stopped guarding three handles

`crates/piperine-ir/tests/model/model.rs:48` matches impl targets by prefix: `["Ir ", "Ir{", "Body<", "Function<", "Instance<", "Node<", "Nature<"]`. T126 renamed the handles to `HandleNature`, `HandleFunction`, `HandleInstance` (`crates/piperine-ir/src/handle.rs:485,514,561`), and none of these starts with a listed prefix. A `&mut self` method added to any of them would now pass. I replayed the test's matching over `handle.rs`: it guards `Ir`, `Body`, `Node` and nothing else. `HandleNet` (`:693`) was never guarded. The `IrPrinter` exclusion is not a weakening (`Printer` was never matched). Fix: list `"HandleNature<"`, `"HandleFunction<"`, `"HandleInstance<"`, `"HandleNet<"`. Better, assert that every `impl` in `handle.rs` is matched, so a later rename (T137 `handle` → `reading`) cannot silence it again.

#### P18-3 (Medium): the naming scan does not see named fields of enum variants, so the IR is not fully spelled out and the map is not complete

`ScanVisitor::visit_item_enum` (`crates/piperine-repository-guards/src/scan_visitor.rs:171`) records each variant but not its `{ … }` fields, while `visit_item_struct` records struct fields. So `crates/piperine-ir/src/model/value.rs:28,29,34,45,105` keep `args`, a one-letter `f`, `mag`, and `op` (where `op` is the glossary's *operating point*). The serde keys `args` and `mag` stay with them. findings §1.3 (b) lists `arg/args` and the one-letter fields as names to spell out. T126's done-when ("`piperine-ir` has no row in the naming allowance") is met only because the scanner cannot see these fields. T140 will delete the allowances under the same blind spot. Fix: scan `Fields::Named` of each variant as `Field` with scope `Enum::Variant`. Add the findings to the allowances and rows to `renames.tsv` (T126 for the IR ones) before T127 starts consuming the map.

#### P18-4 (Low): a doc still cites a `mod.rs` path

`docs/pom/model.md:1736,1742,1748` say "in `src/pom/reflect/mod.rs`". T125's Departures say no doc cites one. The POM docs test checks headings only, so it stays green. Fix: `src/pom/reflect.rs`.

#### P18-5 (Low): the collision check is map-internal only, and the Departures overstate it

`RenameMap::collisions` compares new names only with each other. T124's claim that "no rename ever takes a name another type holds today" is false: `Recv`→`Receiver` (`lang/src/pom/resolve/members.rs`, product) while `Receiver` exists in `lang/tests/std_declarations.rs:589`, `TolComparator`→`ToleranceComparator` (test) while device-fixtures declares it, and `EnvProbe`→`EnvironmentProbe`, `V`→`Value`, `Fns`→`Functions`, `Isource`/`Vsource`→`CurrentSource`/`VoltageSource`. All of them are product-vs-test pairs, so `repeated_type_names` will not fire. But the claim is not true as written, and nothing checks it. Fix: either check the new type names against `ItemScan` in the test, or correct the claim to "unique among product types".

#### P18-6 (Low): forward conflicts in T126's naming choices

(a) `HandleFunction`/`HandleInstance`/`HandleNature`/`HandleNet` take the module's name as a prefix, and T137 renames that module to `reading`, so the subject will be stale. `FunctionHandle`-style names would read as English and survive. (b) `BinaryOp::diagnostic_name` keeps `Lt`/`Le`/`Gt`/`Ge` in IR-checker messages (pinned by `tests/model/control.rs:74`). That preserves behaviour, but the rename map's `old` column holds `Lt`…, and T140's `no_renamed_name_survives_in_a_comment` covers "diagnostics' prose", so T140 will meet it. Meanwhile `transpile/src/print/expression.rs:964` (`the operator {op:?}`) now prints `LessThan`, so the two spellings already disagree. Fix: decide now. Either print the operator symbol or full name and update the one assertion, or record the exception for T140.

#### P18-7 (Low): a few glossary rows legitimise abbreviations

The following have cheap full words and no external spelling to mirror: `kmax` (an `api` local and test names), `osc`, `integ` (test-fixture module names), `rng`, `pod`, `sim` (beyond the reserved stream name), `err`, and `io`. `rhs`/`lhs` sit against findings §1.3 (b)'s spirit. Fix: drop the rows whose only users are Rust-side names, and add those names to the map (T136).

#### P18-8 (Low): counts in the record drift

The T124 Departures and commit say 1 672 rows. The file holds 1 670 after T125 deleted three rows of the deleted `mod_rs_declares_only` helpers (and T126 added `ShapeStatement`). T125's Departures do not mention the deletion. Findings counted 14 `mod.rs` against 28 (stated). Fix: one sentence in T125's Departures.

#### Notes

- N1: the `undocumented_items` (48), `crate_docs`, `impls_away_from_their_type` re-keys of T126 are net-zero (multiset diff) — accepted.
- N2: the `deps` → `dependencies` pull-forward from T137 and abi `Statement` → `ShapeStatement` are justified (allowance co-location; the IR takes the bare name). The changed cache hash of compiled designs is acceptable: no on-disk format promises it.

### Phase 18 — re-verification (fix round 1, 14b6d172f)

**Verdict**: FAIL (one Medium: the P18-2 fix silences a guard that held at the base; two Low notes). Every gate is green and every other finding is closed.
**Head**: 14b6d172f on `feature/code-clarity-p18`. Gates rerun as before (target-a, guard sources touched first).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings |
| `cargo test -p piperine-repository-guards` | 131 passed, 0 failed |
| `-p piperine-ir -p piperine-ir-fixtures -p piperine-transpile` | 333 passed, 0 failed |
| `-p piperine-lang -p piperine-plan -p piperine-interp -p piperine-api` | 1 933 passed, 0 failed |
| `-p piperine-abi -p piperine-analog-solver -p piperine-solver` | 507 passed, 0 failed |
| `-p piperine-cli` | 144 passed, 0 failed |
| `-p piperine --test book --test integrated` | 400 passed, 0 failed |
| `-p piperine-parity` | 658 passed, 0 failed |

| Finding | Re-check | Closed |
| --- | --- | --- |
| P18-1 | stale `uncited_tests.tsv` row deleted; `every_unnamed_test_has_exactly_one_verdict` green | yes |
| P18-2 | every `impl` of the file holding `impl Ir {` and `impl<'a> Body<'a> {` is guarded, `handle_impls >= 7` asserted. But see P18-R1 | no |
| P18-3 | `visit_item_enum` records `Fields::Named` of each variant with scope `Enum::Variant` (unit test `a_variant_with_named_fields_lists_each_field_under_its_variant`). The IR variant fields are spelled out (`arguments`, `function`, `magnitude`, `operator`, `left`/`right`, …); `piperine-ir` has no allowance file. `undeclared_words` 1 215 → 1 362. A per-file multiset diff gives +182/−35 findings: the added keys are variant fields or the demoted glossary terms (`Pod`, `Rhs`/`rhs`/`lhs`, `Rng`), and the removed lines are count updates of the same keys. This is the allowed one-time measurement raise | yes |
| P18-4 | `docs/pom/model.md` cites `src/pom/reflect.rs` | yes |
| P18-5 | `collisions_with_declared` (unit test + `the_rename_map_is_complete_and_collision_free`) checks new type names against every declared type, product and test; the 7 clashing rows take a subject | yes |
| P18-6 | handles are `NatureHandle`/`FunctionHandle`/`InstanceHandle`/`NetHandle`; `diagnostic_name` is the full variant (`LessEqual`), its one assertion follows. That agrees with the transpiler's `{op:?}` | yes |
| P18-7 | `kmax`, `osc`, `integ`, `rng`, `pod`, `err`, `rhs`, `lhs` dropped with map rows; `sim` narrowed to the reserved stream; `io` kept (accepted). Three tests renamed through `repoints/T126.tsv`; the new names exist and the old ones are gone from code | yes |
| P18-8 | counts corrected in tasks.md | yes |

#### P18-R1 (Medium): the new handle guard drops the `Body` impl outside the handle module

`a_finished_ir_has_no_mutating_operation` (`crates/piperine-ir/tests/model/model.rs:45`) now guards only `Ir` impls, plus every impl in the one file that holds both `impl Ir {` and `impl<'a> Body<'a> {`. `crates/piperine-ir/src/dependencies/queries.rs:11` holds `impl<'a> Body<'a> {`, the only handle impl outside `handle.rs`. The base's prefix `"Body<"` guarded it; the new rule does not, so a `&mut self` method there would pass. Fix: collect the type names the handle module implements, then guard any impl in any file whose target starts with one of them (keep the `>= 7` assertion).

#### Judgements asked for

- **`CurrentSourceDesign` / `VoltageSourceDesign` (Low, note for T136).** `crates/piperine-transpile/tests/golden/{isource,vsource}.rs` are generated files. Their `struct Isource` is the name of the MSL fixture body (`devices.msl:24`), not a Rust name anyone writes. The `Design` suffix is a placeholder chosen only to avoid the `piperine-device-fixtures` `CurrentSource`/`VoltageSource`. It also makes these two goldens unlike `Resistor`, `Capacitor` and `Diode`. Either of two fixes is cleaner. (a) Exempt `tests/golden/` from the declared-name scan as generated output; its names are the model's. (b) At T136, rename the fixture body to `CurrentSource`/`VoltageSource` and let the goldens regenerate, accepting the fixture-vs-golden test clash, for example by having `collisions_with_declared` ignore generated files. I recommend (a).
- **Rust mirrors of MSL fixtures (Low, note for T136).** `crates/piperine-parity/tests/source_values/aggregates.rs:190` documents `Tx` as "`enum Tx { … Data { n: u3 } … }` of `enums.msl`, in Rust", and `Shape::Rect { w, h }` and `Level::High { b }` mirror MSL the same way. The map's rows 1840–1843 (`b`→`bit`, `h`→`height`, `n`→`count`, `w`→`width`) are behaviour-safe, since the comparisons are by value. But they would break the side-by-side reading those comments promise. At T136, rename the MSL fixture fields to the same full words (`Data { count: u3 }`, `Rect { width, height }`, `High { bit }`) so that the mirror stays literal. The parity expectations are by value and do not change.

### Phase 18 — re-verification 2 (fix round 2, f751d2a9d)

**Verdict**: PASS. Every finding is closed; one cosmetic note.
**Head**: f751d2a9d on `feature/code-clarity-p18`. Gates rerun as before (target-a, guard sources touched first).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings |
| `cargo test -p piperine-repository-guards` | 132 passed, 0 failed |
| `-p piperine-ir -p piperine-ir-fixtures -p piperine-transpile` | 333 passed, 0 failed |
| `-p piperine-parity` | 658 passed, 0 failed |
| `-p piperine-lang` | 1 483 passed, 0 failed |

| Item | Re-check | Closed |
| --- | --- | --- |
| P18-R1 | `a_finished_ir_has_no_mutating_operation` collects the type names the handle module (`impl Ir {` + `impl<'a> Body<'a> {`) implements, guards every impl of them in any `piperine-ir` file, and asserts both that `dependencies/queries.rs`'s `Body` impl is guarded and that there are at least 7 handle impls. Coverage is now a superset of the base's | yes |
| Golden exemption | `OwnershipRules::is_golden` matches a `tests/golden` path pair only. In the tree that is `crates/piperine-transpile/tests/golden/` (the five generated `.rs`) and `crates/piperine-ir/tests/golden/` (no `.rs`). It is applied in `undeclared_words` and `collisions_with_declared`, with a unit test showing that a non-golden test file is still judged. 17 golden rows are gone from `renames.tsv` and the transpile allowance, including the `*Design` placeholders. The generator's own `rt` module row (`src/lib.rs`, T137) stays | yes, narrow |
| MSL mirrors | `enums.msl`, `carriers.msl`, `records.msl`, `literal_conditions.msl`, `compare.msl` rename only the fields (`count`, `width`/`height`, `bit`), matching the Rust mirrors in `aggregates.rs`. The expected values are unchanged (by-value and layout-byte comparisons), and parity is green. The `aggregates.rs` allowance only falls (`b` 3→2; `h`, `n`, `w` gone) | yes |
| Test names and assertions vs 14b6d172f | no test removed or renamed. Added: unit test `a_golden_names_are_not_judged_and_those_of_other_test_files_are` and the `guarded_in_queries` assertion; the `>= 7` assertion is kept | yes |

Note (cosmetic): two comments in `crates/piperine-parity/tests/source_values/aggregates.rs` still say `n` for the renamed field (`:798` "the tag of Data, then n", `:911` "n = 5"). Fold them into T136.

### Phase 19 (B9 Names, front end: `msl/`, `pom/`, `types/`, `elab/` and the subject of a bare type name, T127 to T131)

**Verdict**: FAIL (one High, three Medium, four Low). Every gate is green apart from one on-demand target. All 806 rows ran, and no glob-imported variant became a silent binding. The POM's serde keys are not persisted or published anywhere. Diagnostics are unchanged.
**Head**: b2ef7ca66 on `feature/code-clarity-p19`. Base 5b8b727b2.
**Verifier**: independent sub-agent (Opus; author != verifier). Gates rerun with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`, after touching `crates/piperine-repository-guards/src/*.rs`, one cargo command at a time.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors |
| `cargo build -p piperine-parity --test buck_whole --test buck_dpwm … --test buck_closed_loop` | **`buck_whole` fails to compile (2 errors)**. All seven targets warn about an unused import (P19-1) |
| `cargo build -p piperine --test buck_scenarios --test book_buck`, `-p piperine-api --test buck_long`, `-p piperine-cli --test buck --test book_buck` | compile; root `book_buck` warns about an unused import `Table` (`tests/book/buck.rs:11`, present before this phase) |
| `cargo test -p piperine-repository-guards` | 132 passed, 0 failed |
| `-p piperine-lang -p piperine-lang-fixtures` (with doctests) | 1 490 passed, 0 failed |
| `-p piperine-transpile` | 168 passed, 0 failed |
| `-p piperine-api -p piperine-plan -p piperine-interp -p piperine-cli` | 594 passed, 0 failed |
| `-p piperine-parity` | 658 passed, 0 failed |
| `-p piperine --test book --test integrated` | 400 passed, 0 failed |

#### Checks

| Check | Evidence | Holds |
| --- | --- | --- |
| Every row of T127–T131 ran | 806 rows (180/298/33/196/99). A script checked each row: the new name is in the row's file, and the old declaration (`struct/enum/trait/type`, `fn`, field `name:`, variant line) is gone from it. No misses | yes |
| Allowances only shrank or were re-keyed | lang `repeated_type_names` 99 → 0; lang `undeclared_words` 550 → 10, and the 10 left are the T137 module rows (`consts`, `elab`, `diag`, `expr`, `pat`, `ty`, `decl`, `stdlib`, …); other crates' `repeated_type_names` lost only the rows whose twin was in lang. `undocumented_items` (432 → 432, same sum), `impls_away_from_their_type`, `long_functions`, `test_only_items` and `duplicate_tests` were re-keyed with no net change | yes |
| Glob-imported variants | every `use Enum::*` in the workspace was checked: `lexer.rs:79`, `parser/diagnostics.rs:103,340,350`, `parser/entry.rs:157`, `print.rs:178`, `tests/types_values/{integers,values}.rs`, `tests/elab_values/values.rs:440`, `tests/pom/resolve.rs:48`. Every pattern names a live variant (`LessThan`, `Private`, `Generation`, `TypeOf`, `IntegerAbs`, …). The 0-warning build also rules out a capitalised catch-all binding (`non_snake_case`/`unreachable_patterns`) | yes |
| POM serde keys | `Design::from_json` is the only reader. No `to_json` exists, and no CLI, LSP, cache, Book or docs/pom page carries POM JSON. Only the hand-edited JSON of `tests/pom/*` follows | yes |
| Diagnostics and user-facing text | the string literals in the diff are unchanged apart from the serde `from = "LiteralKindRepr"`; `HostSourceParam::name` still prints `t0/v0/t1/v1/mag` | yes |
| Renamed tests (T130) | 75 rows in `repoints/T130.tsv`: each new name is declared and each old one is gone. Closed features' `tasks*.md`/`checks.md` proofs were repointed. Several new names are not honest | no (P19-4) |
| Honest, full-word names | most hold (`CheckedType`, `ResultType`, `Receiver`, `Environment`, `StructuralOverrides`, `ReflectedPath`, `SyntaxPath`, `BodyArm`, `NameFrame`, `PlaceStep`). `crate_name` is not honest | no (P19-3) |
| docs/pom names existing items (T128 done-when) | many stale Rust names remain | no (P19-2) |
| `Printer` → `SyntaxPrinter` owners row | `data/owners.tsv` follows; `allowances/piperine-lang/owners.tsv` has no `Printer` row | yes |
| Edits outside lang | api `source.rs` (3 sites, not 1), `project.rs`, `session.rs`; parity `src/bench.rs`, `tests/parity/op.rs`; project tests; lang-fixtures. Each is a rename that follows the map, with no behaviour change | yes (record: P19-7) |
| Code rules | no macro, `#[allow]` or free function added | yes |

#### P19-1 (High): `piperine-parity`'s `buck_whole` does not compile

`cargo build -p piperine-parity --test buck_whole` fails with two errors:
- `crates/piperine-parity/tests/buck_whole.rs:50`: `n.init` (T126 renamed `BodyNode::init` → `initial_value`).
- `:128`: `.map(rise)`. The free function `rise` left with 49cc25e66, and the helper is now `TopDesign::rising_edge` (`crates/piperine-ir-fixtures/src/mixed.rs:114`). It has not compiled since then, and T126 added the second error.

The target is `test = false`, so `--all-targets` and every gate skip it. All seven `buck_*` targets also warn about `unused import: piperine_ir_fixtures::digital`, and `buck_boundary` and `buck_closed_loop` about `piperine_parity::mixed`.

Fix: `n.initial_value.is_some()`; `(1..=4000).map(TopDesign::rising_edge)`; delete the unused imports in the seven files. Better still, let a guard or the build line compile the on-demand targets, for example `cargo build -p piperine-parity --test 'buck_*'`, so that a rename cannot silently break them again.

#### P19-2 (Medium): `docs/pom` still names removed items (T128's done-when is not met)

`every_public_pom_type_has_a_heading` and the fence doctests check headings and fences only. The tables and prose kept old names:
- `docs/pom/model.md:183,184,188`: `decl_data`, `decls`, `exprs / stmts / pats`, `expr_node`, `stmt_node`, `pat_node`, the handles `expr`, `stmt`, `pat`, `ty`, and `expr_parent / expr_stmt`. The fields are now `expressions`, `statements`, `expression_parent` and `expression_statement`; the methods are `declaration_data` and `expression_node`.
- `model.md:251` and `mapping.md:16`: `krate(name)`, `SourceFileData::krate`, `Reflect::krate`.
- `model.md:317`: `DuplicateDependency { krate, name }`.
- `model.md:1003,1034`: `{ stmts }`.
- `TypeId` 23× in `model.md` and 4× in `reflection.md`, with a `#### TypeId` heading at `reflection.md:1501`. The type is now `BodyTypeId`.
- `Meta` (`model.md:355,628,981,1056`, now `PomMeta`).
- `FieldsForm`, `NatureData`, `VariantData` (`model.md:373,377,529,565`, `reflection.md:516,588`, `mapping.md:57`, `resolution.md:203`; now `Declared*`).
- `GenFor` (`model.md:742`), `FnPtr` (`:885`), `Arm` (`:1037`).
- `Lt/Le/Gt/Ge` (`:1778`).
- the handle `FnParam` (`model.md:499`, `reflection.md:311`).

`crates/piperine-lang/tests/pom/docs.rs:427` (`mapping_has_a_crate_row`) still requires the text `design.krate(`, so the test now pins a method that does not exist.

Fix: rewrite these cells to the current names, and make the test require `design.crate_named(` (or whatever name P19-3 settles on). Optionally, extend the docs test to resolve every backticked `Type::member` and field-table cell against the scan, so that T137 and T139 cannot repeat this.

#### P19-3 (Medium): `krate` → `crate_name` is not honest for the methods and the id fields

`Design::crate_name(&self, name: &str) -> Option<Crate>` (`crates/piperine-lang/src/pom/reflect/crates.rs:114`) looks a crate up by name. `SourceFile::crate_name(self) -> Crate` (`reflect/body.rs:54`) and `Reflect::crate_name` (`reflect/handle.rs:188`) return the owning crate. `SourceFileData::crate_name`/`SourceFileRepr::crate_name` (`pom/design.rs:32,44`) and `DependencyData::crate_name` (`pom/crates.rs:36`) hold a `CrateId`. None of them is a name. Tests now read `design.crate_name("util").unwrap().name()`. Only `GraphError::DuplicateDependency { crate_name: String }` is honest. The map chose one spelling for six differently-typed rows. That choice was made at T124, but T128 executed it unexamined.

Fix: fields `crate_id` (serde key follows); the method on `Design` `crate_named(name)`; on `SourceFile`/`Reflect`, `owning_crate()`. Correct the `renames.tsv` rows (and T135's `ResolvedPackage::krate`, which is also a `CrateId`, before T135 runs).

#### P19-4 (Medium): renamed tests that now say something else

- `crates/piperine-lang/tests/types_patterns/aggregates.rs:284` `the_rows_of_aggregate_method_to_aggregate_method_type_check` (was `h5_to_h7`). It is a mechanical substitution that reads as nonsense. Suggest `the_array_iterator_and_range_rows_type_check`.
- `crates/piperine-lang/tests/types_patterns/compound.rs:362` `a_method_outside_compound_method_compound_method_is_e0161` (was `h3_h4`). Suggest `a_method_missing_from_bool_and_option_is_e0161`.
- `crates/piperine-lang/tests/elab_structure/files.rs:367` `a_one_row_table_under_a_dimension_is_e0704`. The `"D"` there is `table_model`'s control string, the discrete (no-interpolation) mode, not a dimension. Suggest `a_one_row_table_under_discrete_control_is_e0704`.
- `crates/piperine-lang/tests/std/galleries.rs:502` `…generics_phase_three_lifted…` and `tests/types_generics/generics.rs:438` `phase_four_and_five_forms…`. The generics feature names its phases by letter (`design-c.md`, `tasks-c.md`, `tasks-d.md`), so "phase three/four/five" points at nothing. Name the content instead, e.g. `the_generic_module_fences_are_checked` and `the_bundle_forms_stay_p0001_by_name`.
- `crates/piperine-lang/tests/elab_structure/instances.rs:127` `an_unnamed_placement_is_module_hash_count`. `k` is the placement's index (`Leaf#0`, `Leaf#2`), not a count. Suggest `…_module_hash_index`.

Each change takes a `repoints` row, and the cited proofs (`generics/checks.md`, T130's Departures) follow.

#### P19-5 (Low): `BinOp` and `SyntaxUnaryOp` keep `Op`, cleared by glossary rows that mean something else

`crates/piperine-lang/src/msl/ast.rs:345,351`. The map itself wrote `UnOp` → `SyntaxUnaryOp`, and `BinOp` has no row. Both pass only because the glossary has `op` = *operating point* and `bin` = *a binary crate target*. The glossary's third column exists for exactly this case. Fix: `SyntaxUnaryOperator` and `BinaryOperator` (`BodyBinaryOperator` if T131's subject rule asks for it), and list both names in the `op`/`bin` rows' third column. T140 meets them otherwise.

#### P19-6 (Low): weak or abbreviated subjects

- `PomMeta`/`SyntaxMeta` (`pom/meta.rs:26`, `msl/ast.rs:93`) hold docs plus attributes, so `Meta` stands for *metadata*. It passes because `meta` is in the dictionary as a prefix. Suggest `PomMetadata`/`SyntaxMetadata`.
- `MetaDoc` takes `Meta` as its subject, against its siblings' `Pom`/`Syntax` (`PomDoc`).
- `MslStep` (`msl/parser/msl.rs:94`) is a parser *place* step. `Msl` says nothing about it (`SyntaxPlaceStep`).
- `ControlFlow` (`elab/consts/evaluator/control.rs`) shadows `std::ops::ControlFlow` by spelling.
- `HostSourceParam::Voltage0/Voltage1` are documented as "the potential", which need not be a voltage (`Potential0`).

#### P19-7 (Low): the record

- T127–T131's done-when boxes are left `[ ]` (`tasks.md`); T126's were ticked.
- T130 has two `**Departures (T130)**` paragraphs (`tasks.md:3418,3420`). The first says `crates/piperine-api/src/source.rs` changed "at one call site only". It changed at three, and `api/src/project.rs`, `api/src/session.rs`, `parity/src/bench.rs` and `parity/tests/parity/op.rs` changed too.
- The T131 Departures say docs/pom follows for the reflection types, but `#### TypeId` remains (see P19-2).

#### P19-8 (Low): developer-facing text with old names

- Hand-written `Debug` impls still print `Decl(…)` (`pom/reflect/handle.rs:154`) and `FnParam(…)` (`reflect/items.rs:232`) for the renamed handles.
- `check()`'s problems now print `DeclarationId(n)` through `{id:?}`. This is acceptable; nothing pins it.
- Worklist prose keeps `ExprKind` (`worklists/long_functions.tsv`).

Fold these into T140's comment-and-prose guard.

#### Notes

- N1: base-era warnings of on-demand targets (root `book_buck`'s `Table`) are outside this phase. They should go with P19-1's fix.
- N2: `LiteralKindRepr` keeps `Repr` through the glossary row `repr` (*the representation of a value*), which is its meaning here. Accepted.

### Phase 20 (B9 Names II: back-end names spelled out, abi, the sub-solvers, solver, plan/project/numbers, the rest, T132 to T136)

**Verdict**: FAIL (one Medium, three Low). No behaviour change found: the ABI layout, symbols and constants hold, goldens moved by identifier only, no test was lost, and every gate is green. The Medium is a glossary decision that hides abbreviations the guard should still flag.
**Head**: f97f53052 on `feature/code-clarity-p20`. Base 5b8b727b2 (`feature/code-clarity`).
**Verifier**: independent sub-agent (Opus; author != verifier). Gates rerun with `CARGO_TARGET_DIR=/var/tmp/piperine-target-d`, `TMPDIR=/var/tmp/piperine-tmp-d`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, after touching `crates/piperine-repository-guards/src/*.rs`, one cargo command at a time.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` (Build line) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 132 passed, 0 failed |
| `-p piperine-abi -p piperine-device-fixtures -p piperine-analog-solver -p piperine-digital-solver -p piperine-solver` | 672 passed, 0 failed |
| `-p piperine-plan -p piperine-project -p piperine-numbers` | 143 passed, 0 failed |
| `-p piperine-transpile -p piperine-interp -p piperine-api -p piperine-cli` | 694 passed, 0 failed |
| `-p piperine-parity` | 658 passed, 0 failed |
| `-p piperine --test book --test integrated` | 400 passed, 0 failed |

#### Checks

| Check | Evidence | Holds |
| --- | --- | --- |
| Goldens by identifier only | `git diff --word-diff=porcelain` of `crates/piperine-transpile/tests/golden/`: every changed token is a renamed identifier (`Cell`→`ShapeCell`, `Eval`→`DeviceEval`, `FunctionSpec`→`ShapeFunctionSpec`, `ShapeBuf`→`ShapeBuffer`, `Module`→`CallModule`, `Shape`→`RawShape`, `Flow`/`React`/`Values`→`Device…`, `jac()`→`jacobian()`, `init:`→`initial_value:`). The only other change is the alphabetical order of a `use` list | yes |
| Rust diff is identifiers only | a word diff of every `.rs` file, split into identifier, number and punctuation tokens: no number or operator changed. The non-identifier tokens are struct-shorthand expansions (`time_step:`, `reference_impedance:`, …). String-literal changes (script over `-U0` hunks) are only renamed identifiers: the transpiler's print strings, the `RESERVED` list, `rt::WideUInt`/`WideInt` → `WideUnsignedInteger`/`WideInteger`, and the `Int(`→`Integer(` debug text in `api/tests/records/records.rs`, `parity/tests/source_io/records.rs` and `tests/book/natures.rs` | yes |
| ABI unchanged | `raw` layout test: same sizes and offsets, with only the type paths renamed (its labels keep the C names `"Module"`, `"ptr"`). No `no_mangle`/`export_name`/constant/`repr` changed. `piperine_abi_1` untouched | yes |
| `thunk::module`/`thunk::library` | unchanged (CC-04 exception) | yes |
| Book | `content.html`: only the abi listing's identifiers changed. `inventory.tsv`: 4 abi block fingerprints, with claim and test keys re-keyed to the renamed tests. `tests/book/compiler.rs`: one `use` assertion | yes |
| No test lost | `#[test]` count 4 459 at the base and at the head. 184 distinct test names changed, and each has a new name in the same place: 165 through `repoints/T132–T136.tsv` (1/5/13/5/141), the rest unit tests carried by `uncited_tests.tsv`. No assertion was weakened (see the first two rows) | yes |
| Twins and parity | no twin file changed. The nine twin-named tests keep `fn <twin>()` | yes |
| Rename rows executed | for all 749 rows of T132–T136, the new name is present in the row's file. The one mismatch is `_x` → map `unused_abscissa`, code `_unused_abscissa`. 19 runtime rows were moved to T137; 18 twin rows were deleted from the map | yes |
| Allowances only shrank | `undeclared_words` and `repeated_type_names`: deletions only. `undocumented_items`, `impls_away_from_their_type`, worklists, `parity_oracles.tsv`: re-keyed net-zero (equal +/−). But see P20-1 for which deletions are legitimate | partly |
| Collision fixes | `FunctionEnvironment`/`ReactionEnvironment` and `WalkLaboratory`/`StimulusLaboratory`/`TermsLaboratory`/`GenericRectangle`/`TermsRandomNumberGenerator` are file subjects of test-only types; sound | yes |
| Code rules | no `#[allow]`/macro/free function added (the one `+#[allow(unused_assignments)]` line is a renamed print string of generated code that was already there) | yes |
| Commit subjects | the five `refactor(...)` subjects match tasks.md, plus `docs(code-clarity): T136 …`, each with the trailer | yes |
| Docs that name renamed Rust items | `CLAUDE.md` `ApiProject`/`ApiVerdict` done. See P20-3 for what is left | partly |

#### P20-1 (Medium): plain glossary terms for twin names hide unrelated abbreviations

To keep the nine twin-named tests, f97f53052 adds `iv`, `isrc`, `tline`, `sens`, `dq` and `res` to `data/glossary.tsv` as plain terms, beside the compound `isrc_r`. A plain term clears the word in every declared name, with any meaning. The commit then deleted the allowance rows this cleared, and not all of them are twin names:

- **`res` = resolution** in piperine-lang: 13 findings deleted from `allowances/piperine-lang/undeclared_words.tsv`. They are `pom/body.rs::res` ×7 (`pub res: Resolution`, body.rs:32, 95, 117, 139, …), `pom/check.rs::res`, `pom/design.rs::set_segment_res`, `pom/resolve/classify.rs::path_res`, `pom/resolve/imports.rs::res` (imports.rs:105), `pom/resolve/members.rs::res` and `tests/pom/crates.rs::path_res`. These are T128 rows (lane F, P19 in flight). The guard no longer forces them, and lane K edited lane F's allowance file.
- **module `iv` = initial value** (`piperine-analog-solver/src/math.rs:7`) and **module `sens`** (`piperine-solver/src/analyses.rs:20`): their allowance rows were deleted. T136's own Note says the T137 module rows (`config, iv, num, sens, rt, int`) are left, but only `config`, `num`, `rt` and `int` remain. The glossary now says `iv` is "current against voltage", which is not what the module holds.
- `sens` as a plain term also re-admits the `sens` abbreviation for sensitivity that T134 and T136 renamed out of ~15 names.

**Fix**: `NamingRules::is_made_of_words` reads compound terms whole (`replace(compound, "_")`). Replace the plain terms with the twin names as compounds: `diode_iv`, `delay_tline`, `tran_dq`, `sens_divider`, `temp_res`, `tnom_res`, and `isrc_r` (which already is one). This also covers `delay_tline_ac` and `TwinReadings::temp_res`, if kept. Then restore the 15 allowance rows above, keeping the lang rows for T128 and the module rows for T137. If a plain `res` is still wanted, give it a third column listing every `res`/`path_res`/`set_segment_res` that means resolution.

#### P20-2 (Low): renamed tests whose new name says something else

- `crates/piperine-parity/tests/source_carriers/bundles.rs:121` `diode_voltage_on_a_diff_bundle_…`: `vd` is the bundle's differential voltage (`d.vd()` = `v(d.p, d.n)`), not a diode's. Use `the_vd_method_of_a_diff_bundle_…` or `differential_voltage_of_a_diff_bundle_reads_its_pair`.
- `crates/piperine-solver/tests/analyses/sensitivity_fallback.rs:47` `the_fallback_does_not_resolve_the_operating_point`: the test proves the fallback does not *re-solve* (solve again). Use `…does_not_solve_the_operating_point_again`.
- `e0175_the_crate_root_is_always_source_lib_msl` and `a_file_under_source_is_refused_with_p0010` name the literal path `src/`. `every_row_of_aggregate_method_to_aggregate_method_gives_rusts_result` (was `h5_to_h7`) and `f128_exact_methods_follow_value_method` (was `h2`) lost their Appendix-H section references. Dropping the possessive gives `the_solver_own`, `the_run_maxrounds` and `the_worked_example_reaction`. Plurals: `1_volts`, `1_milliamperes`. Units are inconsistent: `us` and `a` are kept while `ms`, `mv` and `ns` are spelled out.

#### P20-3 (Low): stale names outside the code

- `CLAUDE.md:53` "`Net` naming": the type is `CoreNet` (`piperine-solver/src/core/net.rs:38`).
- `docs/spec/appendix_c_implementation.md:74,76,106,115` cite `dt_min`, `prev_h` and `propose_dt`, now `min_time_step`, `prev_time_step` and `propose_time_step`.
- A user-facing message, `piperine-solver/src/analyses/transient/attempt.rs:413-418`, says "raise `dt_min`", and no option has that name now (`with_min_time_step`). Change the message text: an error text is not pinned by any golden.
- Intra-doc links now broken, e.g. `analog-solver/src/math/integration.rs:6` `[`TrBdf2::phase_coeffs`]`. These are T140's comment sweep; noted only.

#### P20-4 (Low): the ledger text does not match the data

- T136 says the coordinator moved "twelve" runtime rows to T137, in the Note and in the T137 Note. 19 moved (`Extrapolation`, the four `to_int`/`to_uint` rows, …).
- T136 says "the glossary keeps `diode_rs` and `diode_rev` in its third columns". The diff deletes both third columns (`glossary.tsv` `rev` and `rs` rows), so `diode_rev` (reverse bias) now passes under `rev` = "reversed order", the very case the third column exists for.
- T132's Done-when asks for the golden word diff pasted in the commit body; b04c51913 only asserts it.
- The `_x` row's `new` is `unused_abscissa`, and the code uses `_unused_abscissa`.

#### Judgements asked for

- **Goldens by identifier, print strings, RESERVED, Book listing/fingerprints, one assertion (T132)**: accepted. The diff is identifiers only.
- **`FunctionEnvironment`/`ReactionEnvironment` (T133)** and the file-subject test types (T136): accepted.
- **`WideUInt`/`WideInt` in generated text (T135)**: accepted. Identifiers only, and the `number_widths` test assertions follow.
- **19 runtime rows to T137**: accepted, given design.md "What may move". Fix the count (P20-4).
- **Nine twin-named tests as exceptions**: accepted. **The glossary vehicle is not**: see P20-1 for compounds instead of plain terms.
- **`_unused_abscissa`**: accepted (a Rust mirror of an MSL struct field that is never read). Align the map row.
- **Rewritten old test names in closed features' proofs**: accepted. The ledger guard passes.
- **Debug-text `Int(` → `Integer(` assertions**: accepted. They follow the IR variant rename and are not weakened.

### Phase 20 — re-verification (fix round 1, 030c1b9a9)

**Verdict**: PASS. Every finding is closed. Two Low notes remain, for T137/T140.
**Head**: 030c1b9a9 (3053ff669 + 030c1b9a9 over abf587233). Gates rerun as before (target-d, guard sources touched first).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 133 passed (one new unit test) |
| `-p piperine-solver -p piperine-analog-solver` | 448 passed |
| `-p piperine-parity` | 658 passed |
| `-p piperine-cli -p piperine-api` | 454 passed |
| `-p piperine --test book --test integrated` | 400 passed |
| `-p piperine-lang --test pom` | 294 passed |

| Item | Re-check | Closed |
| --- | --- | --- |
| P20-1 | The plain `iv`/`isrc`/`tline`/`sens`/`dq`/`res` terms are gone. The glossary holds the twin compounds `diode_iv`, `delay_tline`, `tran_dq`, `sens_divider`, `temp_res`, `tnom_res` and `isrc_r`. `is_made_of_words` now matches a compound only as whole `_`-delimited words. The unit test `a_glossary_compound_is_read_whole_and_never_inside_a_longer_word` shows that `temp_resistance` is cleared by its words and `temp_res_x` is refused. `allowances/piperine-lang/undeclared_words.tsv` is byte-identical to the base 5b8b727b2. `math.rs::iv` and `analyses.rs::sens` are back. Against the base, no `undeclared_words` row was added (0 `+` rows), so the allowances only shrank or were restored | yes |
| P20-2 | `repoints/T136b.tsv` (24 renames). The `.rs` word diff of the fix shows only test names, the error text and the new unit test. `differential_voltage_method_on_a_diff_bundle_…`, `…does_not_solve_the_operating_point_again`, `src_lib_msl`/`under_src` (path compounds), the "methods appendix" names, `of the` in place of the dropped possessives, `one_volt`, `one_milliampere`, `microseconds`, `amperes`. `#[test]` count 4 459 → 4 460 (the new guard unit test) | yes |
| P20-3 | `CLAUDE.md` says `CoreNet`. Appendix C says `min_time_step` and `prev_time_step`. The step-floor error says `min_time_step` (030c1b9a9). That is the declared text change, and the Book CLI listing `solver#21` and its fingerprint follow | yes, see note 2 |
| P20-4 | "nineteen" runtime rows in T136, its Note and T137's Note. The T132 departure lists the word-diff token counts. The map row is `_unused_abscissa`. `diode_rev`/`diode_rs` are back in the third columns of `rev`/`rs` | yes, see note 1 |

Notes (Low, not blocking):

1. `diode_rev` and `diode_rs` are kept by a third column plus 4 allowance rows and 4 map rows (`diode_rev`→`diode_reverse`, `diode_rs`→`diode_series_resistance`, task T136). Those map rows can never run, because the twin lookup needs `fn diode_rev() {`. Two things now disagree with the data:
   - T136's Note says "the twin rows are gone from the map and the allowance".
   - Its first Done-when box ("no crate but `piperine-lang` has a row") is checked.

   T140's `no_renamed_name_survives_in_a_comment` will also read `diode_rev`/`diode_rs` from the `old` column. The consistent form is the one used for the other seven twins: make `diode_rev` and `diode_rs` compound terms, drop the two third-column entries, and delete the 4 map rows and the 4 allowance rows.
2. `docs/spec/appendix_c_implementation.md:76` still cites `TrBdf2::stage_coeffs` and `TrBdf2::jump_coeffs`, now `stage_coefficients` and `jump_coefficients` (`analog-solver/src/math/integration.rs:104,117`). Also, the error's advice "raise `min_time_step`" names an option that neither the CLI nor the API exposes. That was already true of `dt_min`; it is noted only.

### Phase 19 — re-verification (fix round 1, 9a4d2c688)

**Verdict**: FAIL (one Medium, one Low). Every gate is green and P19-1 and P19-3 to P19-8 are closed. P19-2 is only partly closed: `docs/pom` still names removed items, and in three cells it now shows a type where it lists variants.
**Head**: 9a4d2c688 on `feature/code-clarity-p19` (8943498fc merges P20, 5b94c87a8 is the fix, 9a4d2c688 corrects one map row). Gates were rerun as before (target-a, guard sources touched first).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings |
| The README's four `--no-run` lines | 12 test executables built, 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 134 passed, 0 failed |
| `-p piperine-lang -p piperine-lang-fixtures` (with doctests) | 1 490 passed, 0 failed |
| `-p piperine-transpile` | 168 passed, 0 failed |
| `-p piperine-api -p piperine-plan -p piperine-interp -p piperine-cli -p piperine-project` | 647 passed, 0 failed |
| `-p piperine-parity` | 658 passed, 0 failed |
| `-p piperine --test book --test integrated` | 400 passed, 0 failed |

| Finding | Re-check | Closed |
| --- | --- | --- |
| P19-1 | `buck_whole` compiles (`initial_value`, `TopDesign::rising_edge`); the unused imports are gone from the seven targets and from root `book_buck`. `the_on_demand_targets_are_compiled_by_a_documented_command` requires every `ON_DEMAND_TARGETS` entry (checked against each manifest's `test = false`) on a `--no-run` line of the README, with a planted case on each side. `CLAUDE.md` points the reader there. The class is closed for whoever runs those lines, but see P19-R2 | yes |
| P19-2 | the cells I named are fixed, and `mapping_has_a_crate_row` requires `design.crate_named(`. Others remain (P19-R1) | partly |
| P19-3 | `crate_id` on `SourceFileData`/`SourceFileRepr`/`DependencyData` and P20's `ResolvedPackage`; `Design::crate_named`; `SourceFile::owning_crate`/`Reflect::owning_crate`; the serde key in `tests/pom/crates.rs` follows. `owning` is a dictionary word. The new `test_only_items` row for `crate_named` is accepted: before the rename the scan matched product uses of the field `krate` by spelling | yes |
| P19-4 | six tests renamed through `repoints/T130b.tsv` (its header says "seven"; six rows). Each new name is declared and each old name is gone. The names say what the bodies assert (`…under_discrete_control…`, `…module_hash_index`, `a_form_a_later_phase_delivers_stays_p0001_by_name`, …). Bodies are unchanged | yes |
| P19-5 | `BinaryOperator`, `SyntaxUnaryOperator`; no `BinOp`/`UnOp` is left in the tree (the `syn::BinOp` in a test is the `syn` crate's) | yes |
| P19-6 | `PomMetadata`, `SyntaxMetadata`, `PomDoc`, `SyntaxPlaceStep`, `IterationOutcome`, `HostSourceParam::Potential0/1` (the printed `v0`/`v1` are unchanged) | yes |
| P19-7 | the boxes are ticked; one Departures paragraph per task, and T130's names every edit outside `elab/` | yes |
| P19-8 | the `Debug` texts follow the handle names; `long_functions.tsv` no longer says `ExprKind` | yes |
| P20 merge intact | outside lang, the tree differs from f2e563197 only by P19's own edits (api, parity, project `crate_id`, the guard, the README and CLAUDE.md lines). All 1 755 rows of T126–T136 were rechecked. The rows that do not match the tree (some T133/T134 field rows that are really multi-line parameters, and some T134–T136 test-function rows) match f2e563197 byte for byte in their files, so no P20 rename was undone. The transpile `rt/` `repeated_type_names` rows were stale and are gone, and the guard is green | yes |
| Allowances | against f2e563197: lang `undeclared_words` 550 → 10 and `repeated_type_names` 78 → 0; transpile 3 → 0; `undocumented_items`, `impls_away_from_their_type`, `long_functions` and `duplicate_tests` keep their row count and sum (re-keyed); `test_only_items` +1 (the kept `crate_named` row above) | yes |
| Tests not weakened | round diff: 419 assertion or `#[test]` lines removed, 424 added. The removed lines are renames, and the additions are the planted cases of the new guard | yes |

#### P19-R1 (Medium): `docs/pom` still names removed items, and three cells now show a type where they list variants

T128's done-when ("`docs/pom/` names existing items") still fails:
- **Variants replaced by type names.** T131's pass replaced variant names with type names in `docs/pom/mapping.md`:
  - `:19` lists `NatureFieldNode` (`ReflectedQuantity`, `Value`); the variants are `Quantity` and `Value`.
  - `:34` lists `BodyTypeKind` (`ReflectedPath`, `Array`, `Flip`); the variant is `Path`.
  - `:45` lists `BodyExpressionKind` (`ReflectedPath`, `PomIndex`, `ReflectedField`); the variants are `Path`, `Index` and `Field`.

  The T131 Departures say that a variant spelled like a type stays as it is; these three cells contradict that.
- **Stale type names.**
  - `Index` for the type `PomIndex`: `model.md:186` (the `index` field's type) and the heading `reflection.md:1443` (`#### Index`, whose table is `references`/`writers`/`instantiated_by`).
  - `Resolution` for the type `PomResolution`: `model.md:33,837`, `reflection.md:1146,1331`, `resolution.md:5`.
  - `Vec<Doc>` at `model.md:1198` (now `PomDoc`).
  - "a `Binding`/`Nature`/`Quantity`/`Trait` handle" at `reflection.md:297-317` and "`Module`, `Port`, `Signal`, …" at `:258`. The handles are `ReflectedBinding`, … (`Signal` is right).
  - "An `Instance` is not stored" at `model.md:36` (`ReflectedInstance`).
- **Stale methods.**
  - `ReflectedPort::ty`, `Signal::ty`, `ReflectedField::ty` at `mapping.md:34,133`; T128 made them `value_type`.
  - `Reflect::decl` at `model.md:1742` and `decl()` at `reflection.md:25`; they are now `declaration`.

Fix: correct these cells. The three `mapping.md` cells take the variant names back. A mechanical check would stop the class recurring: resolve every backticked `Name`/`Name::member` of `docs/pom` against the names declared in `piperine-lang/src`, with variants listed per enum, either in `tests/pom/docs.rs` or as a one-off script before T137 and T139 rename modules and the crate.

#### P19-R2 (Low): the feature's `**Build**` line does not carry the `--no-run` lines

`CLAUDE.md` and design.md say the Build line also runs the README's four `--no-run` lines. But `tasks.md:14`'s `**Build**` is still only `cargo build --workspace --all-targets …` plus the guards. Those `--no-run` lines are also not held to the zero-warnings filter. T137 to T140 rename modules and crates, and the executor reads that line. Fix: add the four `--no-run` lines to `**Build**`, piped through the same `grep -qE '^(warning|error)'` filter.

### Phase 19 — re-verification 2 (fix round 2, 007b95f3d)

**Verdict**: PASS. P19-R1 and P19-R2 are closed and every gate is green. There are two Low notes on the new docs check, neither blocking.
**Head**: 007b95f3d on `feature/code-clarity-p19`. Gates rerun as before (target-a, guard sources touched first).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings |
| The four `--no-run` lines of the `**Build**` line | 12 executables built, 0 warnings |
| `cargo test -p piperine-repository-guards` | 134 passed, 0 failed |
| `-p piperine-lang -p piperine-lang-fixtures` (with doctests) | 1 491 passed, 0 failed |
| `-p piperine-api -p piperine-plan -p piperine-interp -p piperine-cli -p piperine-transpile -p piperine-project` | 815 passed, 0 failed |
| `-p piperine-parity` | 658 passed, 0 failed |
| `-p piperine --test book --test integrated` | 400 passed, 0 failed |

| Item | Re-check | Closed |
| --- | --- | --- |
| P19-R1 cells | `mapping.md:19,34,45` list the variants again (`Quantity`, `Path`, `Index`, `Field`). Other fixes: `PomIndex` at `model.md:186` and the heading `reflection.md:1443`, `PomResolution`, `PomDoc` and `Reflected*` handle prose, `value_type` for `::ty` (`mapping.md:34,133`), and `declaration` for `decl`. `BuiltinKind` rows now name only the variants it has (`Type`, `Trait`, `Method`, `Node`). Two independent scans find nothing stale: (a) backticked CamelCase names outside fences, composites included, that `piperine-lang`/`piperine-ir` sources do not spell (only `Send`/`Sync`, which are std); (b) `Type::member` and `method(&self …)` inside composite cells (only the wildcard `Declaration::as_*`) | yes |
| New check `every_rust_looking_name_of_the_docs_is_declared` | uses a `syn` visitor over `piperine-lang/src` (types with fields, methods, associated constants and variants, plus variant fields; every fn name). It judges `Type::member`, `name()` and bare CamelCase tokens outside fences, and its planted case shows three stale names caught while a current name and a fenced one are not. The allowlists are narrow: `MSL_NAMES` holds 34 grammar productions, MSL keywords and std spellings; `OTHER_CRATES` holds 8 (`Vec`, `String`, `PathBuf`, `Copy`, `Clone`, `Deserialize`, `Self`, `QuantityRole`). It does catch stale names. See N1 and N2 for its limits | yes |
| `dir` → `direction` | the five map rows (msl `Field`/`Port`, `FieldData`/`PortData`, `ReflectedField`) are now `direction`. Each holds `Option<Direction>`, so the name is honest. The path-directory rows (T135/T136) keep `directory`. No `directory` holding a `Direction` remains in any crate; `docs/pom` uses `direction(self)` and `ReflectedPort::direction`/`ReflectedField::direction`. The `undocumented_items` row was re-keyed with no net change | yes |
| P19-R2 | `tasks.md:14` `**Build**` carries the four `--no-run` lines, each piped through the warnings filter | yes |
| `repoints/T130b.tsv` header | says six, matching its six rows | yes |
| Behaviour and tests | the src diff is the `direction` rename only, and the test edits rename the accessor in four assertions with the same expected values. One test added, with a `kept` verdict in `uncited_tests.tsv` | yes |

#### Notes (Low, not blocking)

- N1: the docs check skips any backticked span that is not a bare word, `Type::member` or `name()`. That covers signatures (`type_node(&self, id: TypeId)`), generics (`Option<ReflectedBinding<'d>>`, `Vec<PomDoc>`) and struct-like cells (`{ meta: PomMetadata, … }`), which hold most of the type names in the Returns columns. A stale `Vec<Doc>` would pass. Fix: split such spans into their identifiers and `A::b` pairs and judge each, ignoring lower-case identifiers. Do it before T137/T139, or with T140.
- N2: a bare CamelCase token passes when *any* enum declares a variant of that spelling, so a stale type name that is also some variant (`Index`, `Path`, `Field`) passes. That is how the P19-R1 type-for-variant cells would also slip past. Accepted as a limit of a spelling-level check. Judging a `Kind` (`A`, `B`) list against the enum named before it would close it.

### Phase 21 — verification

**Verdict**: FAIL (two Medium, three Low). Every gate is green and nothing changes behaviour: the goldens, the Book and the inventory changed by identifier only, no twin or parity value moved, and no test was lost. The Mediums are a comment guard that cannot see a whole class of stale names it claims to cover, and one module name that is not true of what the module holds.
**Head**: d80735fa9 on `feature/code-clarity-p21`. Base 34921da7d.
**Verifier**: independent sub-agent (Opus; author != verifier). Gates rerun with `CARGO_TARGET_DIR=/var/tmp/piperine-target-a`, `TMPDIR=/var/tmp/piperine-tmp-a`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, after touching `crates/piperine-repository-guards/src/*.rs`, one cargo command at a time.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` (Build line) | 0 warnings, 0 errors |
| The four `--no-run` lines of the Build line (parity buck ×7, api `buck_long`, cli `buck`/`book_buck`, piperine `buck_scenarios`/`book_buck`) | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 138 passed |
| `-p piperine-language -p piperine-language-fixtures` (doctests included) | 1 491 passed |
| `-p piperine-transpile` | 168 passed |
| `-p piperine-api -p piperine-plan -p piperine-interpreter -p piperine-cli -p piperine-project` | 647 passed |
| `-p piperine-parity` | 658 passed |
| `-p piperine --test book --test integrated` | 400 passed |

#### Checks

| Check | Evidence | Holds |
| --- | --- | --- |
| T137 module rows applied | All 30 module rows: the new `mod` is declared in the row's file and the old one is gone. No `mod` of the old names is left in the tree (`pom/reflect.rs::handle` and `ir::dependencies` are words and not in the map). The one row whose `file` column was not re-keyed is `int` (see P21-5) | yes |
| T137 runtime rows | The 19 rows are declared under their new names in `src/runtime/*.rs`, and no old declaration is left. The generated code and `RESERVED` follow | yes |
| Goldens by identifier only | Token word diff of `tests/golden/` (5 files, 60/60 lines): `Dual`→`RealDual` 45, `Real`→`RuntimeReal` 25, `d`→`derivatives` 18, `rt`→`runtime` 15, `v`→`value` 9. No other token changed | yes |
| Book | `content.html`: `piperine_language::pom`, two crate-graph nodes, two crate-table rows, `RuntimeReal` in `compiler#3`. `inventory.tsv`: only the `compiler#3` fingerprint and the `book::mixed`→`book::mixed_design` keys. No twin, parity fixture or `.msl` text changed apart from the crate name in `std/lib.msl`'s `//!` and its preformat twin | yes |
| No test lost | `#[test]` count 4 462 → 4 466 (the guard and its three unit tests). No test function was renamed or removed in the range | yes |
| Crate renames complete | `Cargo.toml` members, default-members, workspace deps and package names. `CLAUDE.md`, `AGENTS.md`, `README.md`, `GAPS.md`, `ROADMAP.md`, `docs/spec`, `docs/pom`, the Book and `mkdocs.yml` hold no old crate name or module path (`GAPS.md:63` is `piperine-lang-server`, the deleted crate). The guards' data and sources hold none either. Residual `piperine-lang`/`piperine-interp` hits are only `proofs*.md`, `retired.tsv`, the feature's own narrative files and `repoints/T138,T139.tsv`, as the departures say. The ticked `cargo test -p piperine-lang` boxes of done tasks are history | yes |
| History kept | The crates moved with `git mv` (`git log --follow` of `piperine-language/src/lib.rs` crosses f36689d75). Git lists four small files as add/delete: `interpreter/tests/interpreter/main.rs` (10 lines, one changed), the allowance TSVs, and `rt.rs`→`runtime.rs` (54 of 157 lines changed). That is git's similarity threshold, not a lost move | yes |
| Comment sweep is comments only | `-U0` diff of 5d315b2bf and d80735fa9, outside the two guard files: every changed line is a comment. Spot checks of 40 `A::b` targets resolve to declared items, with one exception (P21-5) | yes |
| N1/N2 docs check | Planted in `docs/pom/model.md`: `Vec<TypeKind>`, `fn f(&self) -> Option<DeclData>` and a `BodyStatementKind` variant row `Index`. All three were reported, and the page was restored. The new `MSL_NAMES` entries (`Voltage`, `Current`, `Target`, `Point`, `Stream`, `Cell`, `Tr`, `Piperine`, `Kept`) are the MSL examples of `docs/pom` | yes |
| `no_renamed_name_survives_in_a_comment` | A planted `//! the \`NetSpec\` of a net` in `piperine-plan/src/plan.rs` fails the test (`NetSpec is now BuildNetSpec or DigitalNetSpec`). A planted `const _PLANTED: &str = "the \`NetSpec\` of a net";` passes it. Both were reverted. See P21-1 | partly |
| Naming guards with no allowance | The 25 deleted files were empty (0 rows), so this commit deletes no finding | yes, see P21-3 |
| 17 `///` on the guard module | These document the new code the phase adds, as `deny(missing_docs)` requires, and they are one line each. This is minimal compliance, not the suspended doc-comment sweep. Accepted | yes |
| T139 departure (`piperine-language-fixtures`) | `grep -w piperine-lang` would otherwise match the fixtures crate, and the pair would be inconsistent. Accepted | yes |

#### P21-1 (Medium): a retired name spelled in a literal is never found, and it shields every comment that spells it too

`RenamedNames::of` (`crates/piperine-repository-guards/src/renamed_names.rs:226-231`) counts a name as live when any non-comment segment spells it, and string literals are non-comment segments. `mentions_in` then searches literals for retired names. A name written in a literal is live by that rule, so the literal half of the search can never report anything. Worse, one stale literal makes the name live, so every comment that spells it passes too. The T140 departure says the guard covers "a comment, doc comment or literal", and the task names "diagnostics' prose". The literal case is dead.

In the tree:
- `ShapeBuf` (now `ShapeBuffer`): an assert message at `piperine-abi/src/shape.rs:213`, plus 10 comment mentions (`raw/views.rs:11,263`, `shape.rs:2,342-355`, `tests/contract/shape.rs:2,133`, `digital-solver/tests/engine/relax.rs:6`).
- `propose_dt`/`reject_dt` (now `propose_time_step`/`reject_time_step`): an assert message at `piperine-solver/tests/transient/step_fold.rs:102`, plus about 15 comment mentions in `step_fold.rs`, `analog-solver/src/convergence.rs`, `configuration.rs`, `solver/src/analyses/transient.rs` and `tests/parity_baseline.rs`.
- `Stmt`: Debug text at `pom/reflect/body.rs:549`, plus 6 comment spans.
- A script count finds about 38 map names in this state. Some are legitimate, such as MSL device names inside fixture sources (`ChargedC`, `FlakyG`) and the C layout labels `Eval`/`React` in `raw.rs`.

**Fix**: build `live` from code segments and `.msl` texts only. For MSL embedded in Rust literals, also count the identifiers of raw-string literals (`r#"…"#`, the form the fixtures use), or list those device names explicitly. Then fix what surfaces: the `ShapeBuf`, `propose_dt` and `Stmt` texts and their comments. Add a unit test where a plain literal spells a retired name in backticks and the test expects a finding. Correct the departure's description of the limits.

#### P21-2 (Medium): `msl/parser/checked_type.rs` holds the grammar of types, not checked types

The design's `ty`→`checked_type` was applied to both `ty` modules. `types/checked_type.rs` holds `CheckedType`, which is true. `msl/parser/checked_type.rs` (`crates/piperine-language/src/msl/parser.rs:23`) holds `GenericsGrammar` and `TypeGrammar`, and its doc says "Types, paths and generics". That is syntax: nothing in it is checked. The new name says something false about the module, so this is the mechanical rename the standard rejects.

**Fix**: name it for what it parses, e.g. `type_syntax` (beside `pattern` and `expression`). Update the `ty` row of `renames.tsv` for `msl/parser.rs`, and record the departure from design.md's single target name.

#### P21-3 (Low): the "strict" naming guards still read allowance files

`every_declared_name_is_words_or_glossary` and `no_bare_type_name_is_declared_twice` still call `.judge(guard)`, and `allowance.rs:44-48` reads `Allowance::read(crate, guard)`. Re-creating `allowances/<crate>/undeclared_words.tsv` would quietly re-admit findings. `RenameMap::allowance_keys` and `RenameRow::allowance_key` (`rename_map.rs:32,87`) have no caller left except their own unit test.

**Fix**: assert on the findings directly (an empty list) in the two naming tests, and delete `allowance_keys`/`allowance_key`, or say in their docs why they stay.

#### P21-4 (Low): leftovers of the `core`→`circuit` move

- `CoreNet` and `CoreNetKind` (`piperine-solver/src/circuit/net.rs:20,38`) keep the prefix of a module that no longer exists.
- The move produces `crate::circuit::circuit::CircuitInstance` (`analyses/adjoint.rs:27`, `prelude.rs:19`, `abi.rs:8`).
- `circuit.rs:1-5` still calls the module "the solver's contracts" and lists an `element.rs` the module does not have.

**Fix**: `CoreNet`→`CircuitNet` and `CoreNetKind`→`CircuitNetKind` (rename rows, with `CLAUDE.md` following). Rename the inner `circuit/circuit.rs` to `instance.rs`. Rewrite the module's `//!` to list its real children.

#### P21-5 (Low): the record

- `renames.tsv`'s `int`→`integer` row still has `file` = `crates/piperine-transpile/src/rt.rs`, which no longer exists. The T137 departure says the file column follows the move. Change it to `src/runtime.rs`.
- `piperine-solver/src/circuit/bind.rs:236` (d80735fa9) changed `NetSpec::analog_windows` to the bare `analog_windows`, which drops the owner. Use `DigitalNetSpec::analog_windows`.
- T140's `**Commit**` is `test(guards): names are words or glossary terms everywhere`, but the phase landed it as three commits with other subjects. Either align the line or note the split.
- `single_body::Alone` and `backend_pair::Both`: the modules were renamed, but the types they hold keep the old names (noted only).

#### Judgements asked for

- **Goldens, print strings, `RESERVED`, Book `compiler#3` re-key (T137)**: accepted. Identifiers only.
- **`piperine-language-fixtures` (T139)**: accepted.
- **Old names left in proofs, `retired.tsv` and the feature's narrative files**: accepted.
- **Comment sweep (95 names, 19 intra-doc links)**: accepted, apart from P21-5's one dropped owner.
- **17 one-line `///` forced by `deny(missing_docs)`**: accepted as minimal compliance on new code.
- **`no_renamed_name_survives_in_a_comment`**: catches comments. It does not catch literals, and stale literals shield comments (P21-1).

### Phase 21 — re-verification (fix round 1, 51fd7e79e)

**Verdict**: FAIL (two Medium, one Low). P21-2 to P21-5 are closed, and P21-1's guard now does what it claims. Every gate is green, including the crate tests the executor did not re-run after reverting the Book `diag` tag. But the ~130-mention sweep that P21-1 triggered renamed several mentions that do not refer to the Rust item: ngspice cards, an MSL module, a golden export key and a different fixture type. Those comments are now false. Separately, one `compile_fail` doctest has proved nothing since T132.
**Head**: 51fd7e79e. Gates rerun as before (target-a, guard sources touched first, one cargo command at a time).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` + the four `--no-run` lines | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 139 passed |
| `-p piperine-language -p piperine-language-fixtures` (doctests included) | 1 491 passed |
| `-p piperine-transpile -p piperine-solver -p piperine-abi` | 564 passed |
| `-p piperine-analog-solver -p piperine-digital-solver -p piperine-device-fixtures` (also touched) | 276 passed |
| `-p piperine-api -p piperine-plan -p piperine-interpreter -p piperine-cli -p piperine-project` | 647 passed |
| `-p piperine-parity` | 658 passed |
| `-p piperine --test book --test integrated` | 400 passed |

| Item | Re-check | Closed |
| --- | --- | --- |
| P21-1 guard | Plants in `piperine-plan/src/plan.rs`, each reverted: (A) a comment with \`NetSpec\` fails the test; (B) a plain literal `"the \`NetSpec\` of a net"` fails it; (D) a bare literal `"NetSpec: …"` beside the comment no longer shields the comment, which fails. (C) A bare `"NetSpec: a net"` literal alone passes: only backticked spans are judged, as the departure now says. The new unit test pins the literal case. `KEPT_NAMES` is narrow: five MSL grammar productions that `msl/ast.rs:14-23` and `type_syntax.rs` cite as productions, plus the Book block tag `diag`, each with a reason | yes, but see R1/R2 for the sweep |
| No user-facing text changed | Every changed line with a `"` in 51fd7e79e: only `CircuitNet::node(…, "v(n2)")`-style type renames, the guard's own assert texts and the guard's unit test. No diagnostic, error or panic text changed (see R2) | yes |
| P21-2 | `msl/parser/type_syntax.rs` holds `GenericsGrammar`/`TypeGrammar`. The map rows (`ty`, `generic_args`, `sigtype`) point at it. No `checked_type` is left under `msl/` | yes |
| P21-3 | `Findings::assert_none` is used by both naming tests, so no allowance file is read. `allowance_key(s)` are deleted, and the unit test asserts the row's `file` instead | yes |
| P21-4 | `CircuitNet`/`CircuitNetKind` (map rows, prelude, `CLAUDE.md`). `circuit/instance.rs`. The `circuit.rs` `//!` lists the real children. `undocumented_items.tsv` is re-keyed net-zero (9/9) | yes |
| P21-5 | The `int` row reads `src/runtime.rs`. `DigitalNetSpec::analog_windows`. The T140 Commit line names the three commits | yes |

#### P21-R1 (Medium): the sweep renamed mentions that are not the Rust item

The guard no longer counts plain (non-raw) literals as live, so names spelled only in plain-string MSL, ngspice text or golden keys became "retired". The sweep then renamed their comment mentions to a map row's new name:

- `crates/piperine-parity/tests/source_host/host.rs:47,78,105,155`: "the ngspice source `Potential1 vin 0 DC 0 AC 1`" and three more. The cards are `V1 …` (`tests/e2e/twins/tran_square_rc.cir:9`). `V1`→`Potential1` is a variant of `HostSourceParam`, unrelated. Restore `V1`.
- `crates/piperine-solver/src/analyses/tf.rs:49`: "`BranchIdentifier::from_component("Potential1")` for voltage source V1". The component name is `"V1"`. Restore it.
- `crates/piperine-language/tests/types_carriers/bundles.rs:304`: `ObservationBuffer` refers to the MSL module `Obs` of the test source (`:281`, `:306`). Restore `Obs`.
- `crates/piperine-device-fixtures/src/mixed_design.rs:451,457`: `FlakyConductance::arm`/`has_faulted` now say "`ProtocolFlakyConductance`s". That is a different type in `solver_devices/protocol_real.rs`. Here the type is `FlakyConductance` (module `"FlakyG"`, `:481`). Write `FlakyConductance`.
- `crates/piperine-parity/tests/parity/ac.rs:96`: "the export `delay_transmission_line_ac`". The export key is `"delay_tline_ac"` (`:105-106`); only the test function was renamed. Restore `delay_tline_ac`.

**Fix**: restore these mentions. Then re-read the rest of the sweep's pairs, and give the guard a way to keep a name that plain-string MSL or ngspice text spells. For example, treat literals that hold MSL/netlist text as live, as raw strings already are, or add such names to `KEPT_NAMES` with a reason. Otherwise the next sweep will repeat this.

#### P21-R2 (Medium): the `ShapeBuffer` `compile_fail` doctest proves nothing

`crates/piperine-abi/src/shape.rs:352-358` still writes `use piperine_abi::shape::ShapeBuf;` and `ShapeBuf::new()`. Since T132 (b04c51913) that type does not exist, so the doctest fails to compile on the unresolved import, not on the borrow it claims to show. It passes vacuously. The fix round edited the prose two lines above the fence and left the fence as it was.

**Fix**: spell `ShapeBuffer` in the fence, and confirm the failure is the borrow (E0597), for example with a `compile_fail,E0597` fence.

#### P21-R3 (Low): the departure claims texts changed that did not

T140's fix-round note says "`ShapeBuf` in an assert message … `propose_dt` … the two panic texts name Rust identifiers and changed with them". Neither changed:
- `abi/src/shape.rs:213` still reads `"ShapeBuf: a layout whose field list is unreadable …"`.
- `solver/tests/transient/step_fold.rs:102` still reads `"propose_dt must route through plan.stepper_mut()"`; `:118` still reads `"default reject_dt shrinks dt"`.

They are bare (not backticked), so the guard does not see them, which is the stated limit (plant C).

**Fix**: rename the three texts. They are developer-facing assert messages that spell Rust identifiers, not user diagnostics. Or correct the note.

### Phase 21 — re-verification 2 (fix round 2, 81d4a66a5)

**Verdict**: FAIL (one Medium, one Low). P21-R1's nine named mentions, P21-R2 and P21-R3 are closed, and every gate is green. But fix round 2 says every other pair of the sweep was re-read and names the renamed Rust item. That is not so: a sample of the groups the executor did not list finds SAFETY comments that now name the wrong type, a Book tag renamed into one that does not exist, and half-renamed lines.
**Head**: 81d4a66a5. Gates rerun as before (target-a, guard sources touched first, one cargo command at a time).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` + the four `--no-run` lines | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 140 passed |
| `-p piperine-language -p piperine-language-fixtures` (doctests included) | 1 491 passed |
| `-p piperine-abi` (doctests included) | 59 passed |
| `-p piperine-transpile -p piperine-solver -p piperine-analog-solver -p piperine-digital-solver -p piperine-device-fixtures` | 781 passed |
| `-p piperine-api -p piperine-plan -p piperine-interpreter -p piperine-cli -p piperine-project` | 647 passed |
| `-p piperine-parity` | 658 passed |
| `-p piperine --test book --test integrated` | 400 passed |

| Item | Re-check | Closed |
| --- | --- | --- |
| P21-R1, the nine named mentions | `V1` (host.rs ×4, tf.rs:49), `Obs` (bundles.rs:304), `FlakyConductance` (mixed_design.rs:451,457), `delay_tline_ac` (ac.rs:96), `v_mid` (adjoint_dc.rs, adjoint_against_sensitivity.rs, sensitivity.rs) are restored | yes |
| Device-fixture shape docs (`ChargedCapacitor`, `Thermal`, `DiscreteConductance`, …) | Each new name is the Rust type the doc's file declares, the type `module::<T>("Name")` registers under the old MSL-visible name. "The shape of `T`" is about the Rust type. Accepted | yes |
| Guard's test-code rule | Plants, each reverted. (A) A product plain literal `"the \`NetSpec\` of a net"` in `piperine-plan/src/plan.rs` fails the test. (B) A product comment fails it. (C) A comment in a test file (`plan/tests/circuit/shared.rs`) fails it. (D) A plain literal `"NetSpec"` in that test file shields a product comment that spells `NetSpec`, and the test passes. That follows from the rule as written: test literals are sources, and their names are live. Noted, not blocking | yes |
| P21-R2 doctest | Run as a plain block, the snippet fails with exactly `error[E0597]: \`frozen\` does not live long enough`, so the doctest now fails for the borrow. Stable rustdoc does not check the code in `compile_fail,E0597`: a planted `E0425` also passed. So the pin is documentation; the real proof is that the snippet compiles but for E0597 | yes |
| P21-R3 | `"ShapeBuffer: …"` (shape.rs:213), `"propose_time_step must …"` and `"default reject_time_step shrinks dt"` (step_fold.rs:102,118) | yes |

#### P21-R2-1 (Medium): sweep pairs that still name the wrong thing

From the groups fix round 2 did not list:

- `crates/piperine-abi/src/thunk.rs:314,320` and the two `react` twins below them: "SAFETY: … `frame` is one `DeviceEval`" / "`DeviceReact`". `frame` is `*const raw::CallEval` / `raw::CallReact` (the parameter at `:311`, and the doc three lines above says `raw::CallEval`). `DeviceEval`/`DeviceReact` are the safe lenses built from it (`:341`). A SAFETY argument about the wrong type. Use `CallEval` and `CallReact`.
- `tests/book/support/inventory.rs:97`: "a `diagnostic` block". The Book's block tag is `diag` (`content.html` `data-lang="diag"`, `inventory.rs:106` `block.language() == "diag"`, and `KEPT_NAMES`' own reason). Restore `diag`.
- `crates/piperine-transpile/src/runtime/real.rs:1-2`: the sweep turned `Dual<N>` into `RealDual<N>` on two lines that still say `Real` and "`f64` is a `Real`". The trait is `RuntimeReal` (`:10`, `:73`; T137's own row). Use `RuntimeReal`.
- `crates/piperine-solver/src/analyses/solver.rs` and `tests/context_init.rs:1,3,14`: `Context::init_global` became `Context::initialize_global`, but the type is `AnalysisContext` (`context.rs:85`; the test calls `AnalysisContext::initialize_global()` at `:29`). The same is true of `Context::default()` in the same comments.
- `crates/piperine-abi/src/device.rs:3`: `Shape::cell_lens`, where the item is `RawShape::cell_lens` (`:115` spells it so).

**Fix**: correct these. The guard cannot see them, because `Real`, `Context` and `Shape` are live as other items, and `DeviceEval` is a current name in the wrong place. So re-read the sweep's pairs for every old name with two or more new names (`Eval`, `React`, `Netlist`, `Env`, `Site`, `Entry`, …). Then correct fix round 2's sentence "every other pair names the renamed Rust item".

#### P21-R2-2 (Low): one stale literal in a test file shields comments everywhere

Plant (D) above. A test file's plain literal makes a retired name live for the whole tree, so the leftovers of a test `assert!` message keep product comments unchecked. This is exactly how `propose_dt` stayed hidden until P21-R3. Either count test literals as live only for the test files themselves, or write this limit into the T140 departure.

### Phase 21 — re-verification 3 (fix round 3, dc222a165)

**Verdict**: FAIL (one Medium). Every gate is green. P21-R2-2 is closed, and so are the named pairs of P21-R2-1. But `sweep_pairs.tsv` marks as "ok" fourteen `Scope`→`ElaboratorScope` rows whose comments name members `ElaboratorScope` does not have. These are among the rows checked by crate row only, so the record certifies what was not read.
**Head**: dc222a165. Gates rerun as before (target-a, guard sources touched first, one cargo command at a time).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` + the four `--no-run` lines | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 140 passed |
| `-p piperine-language -p piperine-language-fixtures` (doctests included) | 1 491 passed |
| `-p piperine-abi` (doctests included) | 59 passed |
| `-p piperine-transpile -p piperine-solver -p piperine-analog-solver -p piperine-digital-solver -p piperine-device-fixtures` | 781 passed |
| `-p piperine-api -p piperine-plan -p piperine-interpreter -p piperine-cli -p piperine-project` | 647 passed |
| `-p piperine-parity` | 658 passed |
| `-p piperine --test book --test integrated` | 400 passed |

| Item | Re-check | Closed |
| --- | --- | --- |
| P21-R2-1, named pairs | `thunk.rs` SAFETY now says `raw::CallEval`/`raw::CallReact` (the parameter type). `inventory.rs:97` says `diag`. `runtime/real.rs` says `RuntimeReal`. `solver.rs` and `context_init.rs` say `AnalysisContext` (an assert text in the test file follows, developer-facing). `device.rs:3` says `RawShape::cell_lens` (impl at `device.rs:107`). `exits.rs` says `Statement::Expression`. `tf.rs:49-50` now writes `from_component(name)` with `(V1)`/`(I1)` outside backticks. The meaning is unchanged, and it avoids a product-comment finding for `V1`. Accepted | yes |
| P21-R2-2 | Plants, each reverted. (D) A plain literal `"NetSpec"` in `plan/tests/circuit/shared.rs` with a product comment spelling \`NetSpec\` in `plan/src/plan.rs`: fails, the product comment is reported. (E) The same literal with a comment in the same test file: passes, the stated rule. (A) A product plain literal: fails. The unit test uses a fictitious map (`Legacy`→`Modern`) and pins both sides | yes |
| `sweep_pairs.tsv` honesty | 134 rows. I checked mechanically every `New::member` that the sweep commits (5d315b2bf, 51fd7e79e, 81d4a66a5, dc222a165) added to a comment for a new name of the file: does the member exist on that type (fn, field or variant, anywhere in the tree for split impls)? Two that first looked missing resolve: `InterpreterWalk::call_closure` (`walk/statements.rs:80`) and `RawShape::cell_lens` (`abi/src/device.rs:111`). Eleven `ElaboratorScope::…` references do not. I also sampled the dependency rows by hand: `Stmt`→`Statement` (IR `Statement::{Commit,Emit,Trace,Assign}` exist), `Eval`/`React`→`DeviceEval`/`DeviceReact` in `print/` (the goldens spell them), `EngineDigital`, `ValueEnvironment`, `AnalogSite`, `PlanNetlist::circuit`. All right | no, see P21-R3-1 |

#### P21-R3-1 (Medium): fourteen "ok" rows of `sweep_pairs.tsv` name members `ElaboratorScope` does not have

`ElaboratorScope` (`crates/piperine-language/src/elaboration/elaborator/scope.rs:10-17`) holds three parts: `values: ValueScope`, `analog: AnalogScope` and `digital: DigitalScope`. The sweep turned `Scope::x` into `ElaboratorScope::x` on eleven lines, and `sweep_pairs.tsv` calls each "ok: the comment names ElaboratorScope, the item the line talks about". None of the members is on `ElaboratorScope`:

- `ElaboratorScope::let_sources`: `analog/derivatives.rs:14`
- `ElaboratorScope::conditions`: `analog/selectors.rs:6`
- `ElaboratorScope::unrolled`: `analog/unroll.rs:7`
- `ElaboratorScope::decisions`: `analog/unroll.rs:72`
- `ElaboratorScope::in_analog_block`: `digital/elements.rs:221`
- `ElaboratorScope::handles`: `functions/handles.rs:4`
- `ElaboratorScope::keys`: `structure/structural.rs:16`
- `ElaboratorScope::loops`: `value/control.rs:15`
- `ElaboratorScope::pending`: `value/returns.rs:215,367,373`

The fields are on `ValueScope` (`value/state.rs:35`: `pending`, `let_sources`, `decisions`, `loops`, `unrolled`, `keys`), `AnalogScope` (`analog/state.rs:30`: `conditions`, `in_analog_block`) and `DigitalScope` (`digital/state.rs:43`: `handles`).

`Scope::x` was already stale at the base: the struct had the same three parts. But the sweep re-spelled these lines and the record certifies them. Every row of the TSV carries the same template sentence, and 83 of 134 rows were, by the executor's own account, checked only by crate.

**Fix**:
- Point each reference at its owning part: `ValueScope::pending`, `AnalogScope::conditions`, `DigitalScope::handles`, and so on. The prose can also say "the scope's `values.pending`".
- Give the 14 rows of the TSV a true verdict.
- Mark in the TSV which rows were read and which were checked by crate only, rather than one "ok" template for both.
- Add the mechanical `Type::member` existence check used here to the script that produced the TSV.

### Phase 21 — re-verification 4 (fix round 4, 508825c41 + 8c60bdeba)

**Verdict**: PASS. P21-R3-1 is closed. The new guard catches stale member paths in comments and doc links, through derives and aliases. The 85 corrections name the true owner. `sweep_pairs.tsv` now says how each row was checked. Two Low notes, not blocking.
**Head**: 8c60bdeba. Gates rerun as before (target-a, guard sources touched first, one cargo command at a time).

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` + the four `--no-run` lines | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 144 passed |
| `-p piperine-language -p piperine-language-fixtures` (doctests included) | 1 491 passed |
| `-p piperine-abi` (doctests included) | 59 passed |
| `-p piperine-ir -p piperine-interpreter -p piperine-digital-solver -p piperine-analog-solver -p piperine-solver -p piperine-transpile -p piperine-device-fixtures` | 1 016 passed |
| `-p piperine-api -p piperine-plan -p piperine-cli -p piperine-project` | 575 passed |
| `-p piperine-parity` | 658 passed |
| `-p piperine --test book --test integrated --test scenarios` | 426 passed |

| Check | Evidence | Holds |
| --- | --- | --- |
| Only comments changed outside the guards crate | `-U0` diff of 508825c41 and 8c60bdeba without `crates/piperine-repository-guards` and `.specs`: no changed line that is not a comment. The guard crate already depended on `syn` (its `Cargo.toml` did not change) | yes |
| Planted stale member paths (each in `piperine-plan/src/plan.rs`, reverted) | `// \`ValueScope::nonexistent\`` (line comment) fails. `//! [\`CircuitNet::bogus\`]` (doc link) fails. Derive: `Schedules::default()` (`#[derive(Default)]`) passes, `Schedules::defaults()` fails. Alias: `ShapeRef::bogus` (`type ShapeRef = Arc<ShapeBuffer>`) fails | yes |
| `EXTERNAL_NAMES` | One entry, `Option`, needed because a workspace impl on `Option` makes it a judged name. Narrow | yes |
| `MSL_EXAMPLE_PATHS` | Five exact `(type, member)` pairs, each with a reason, not whole types. `Phase`, `Owner`, `Pair` and `Point` are also Rust types, but only the listed member is exempt. Narrow | yes |
| Stated limits | Same-named types judged by the union of their members, a correct member in the wrong prose, members from macros/blanket impls/other derives, lowercase `module::item` paths and `{a, b}` groups. Written in the T140 "Fix round 4" departure | yes |
| The 85 corrections name the true owner (sampled) | `ValueScope`/`AnalogScope`/`DigitalScope` members exist where named (`value/state.rs:35`, `analog/state.rs:30,67`, `digital/state.rs:43`). `AnalogScope::values` in `symbolic.rs:5` is the expansion environment the line means (`analog/state.rs:67`, `BTreeMap<DeclarationId, LoweredExpr>`). `ConstEval::value` (`evaluator.rs:267`). `Expression::Param` (`ir/model/value.rs:22`). `Expression::OptionPart` with `LevelPart` (`:130`). `GminStepping::converge` (`analog-solver/src/convergence.rs:499`). `SideOutcome::passing` (`protocol/sides.rs:82`). `NanSource::eval` (`device-fixtures/src/solver_devices/failure_rules.rs`). `PlanMode::*`, `PlanSource::*`, `PlanPins::*`, `Text::identifier`, `TableCell::*`, `StructureLowering::*` all resolve under the guard | yes |
| `sweep_pairs.tsv` (134 rows, 7 columns, `line` + `checked`) | 95 `read`, 39 `mechanical`, none crate-only. The 14 `Scope` rows carry true verdicts: 11 "wrong in the sweep … round 4 names the owner", `symbolic.rs` explained, 2 `ok` for `ElaboratorScope` itself. A sample of 12 `read` rows matches the lines (`msl/ast.rs:25` `SyntaxReaction`, `pom.rs:13` `ReflectedInstance`, `introspect.rs:41` `IntrospectValue`, `control.rs:6` `ControlDepth`, `plan.rs:361` `ValueAnalysisKind`, …) | yes |

#### Notes (Low, not blocking)

1. **The guard is over-strict on some items it does not know.** Plants that it reports, although the member exists:
   - `Schedules::fmt`, from `#[derive(Debug)]`;
   - `NetName::len` (`type NetName = String`);
   - `Result::map_err` (`analog-solver`'s `type Result<T> = std::result::Result<..>`).

   The first falls under "a derive other than the three". Aliases to external types are not in the written limits. None appears today, and a false finding fails loudly, so nothing stale gets through. If it bites later, treat an alias whose target the workspace does not declare as not judged, and add `Debug`→`fmt` (and `Hash`, `PartialOrd`/`Ord`) to `DERIVED_MEMBERS`.
2. `EXTERNAL_NAMES`'s doc says "type names the workspace declares". `Option` becomes judged only through an `impl` on it, so the sentence could say so.

### Phases 24 to 25 — verification (T148 to T155, the proof repair and the retire pass, 402c15c4f)

**Verdict**: FAIL (two Medium, five Low). Nothing changes behaviour, the build is clean and the code-clarity proofs are green at a clean `HEAD`. The Mediums are about records, not code. First, the suite report's after run time is not a measurement that can answer CC-12's question. Second, the committed `proofs.md` of 27 features were written on a dirty tree at an older commit.
**Proofs**: `check_proofs.py code-clarity` rerun by the Verifier at 402c15c4f: **Tree clean, 63 pass, 0 fail, exit 0** (Build line included: zero warnings, `--no-run` buck lines, `suite`). This proofs.md was not committed: the round commits only this file, and the copy is in `/var/tmp/pc-tmp/cc-proofs-verifier.md`. The committed `proofs.md` still reads `HEAD a8e9bdbb7`, `Tree: dirty` (see V24-2).
**Verifier**: independent sub-agent (Opus; author != verifier). Range `827a0f812..402c15c4f`. `CARGO_TARGET_DIR=/var/tmp/piperine-clarity-target`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `TMPDIR=/var/tmp/pc-tmp`.

#### Gates rerun at the head

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors (already built; also inside check_proofs' Build line, pass) |
| `check_proofs.py code-clarity` | 63 pass, 0 fail, tree clean, exit 0 |
| `cargo test -p piperine-language --no-fail-fast` (machine idle at start) | 19 result lines ok; sum of `finished in` = **244 s** (report: 462 s after, 288 s before) |
| Tolerance / `ToleranceContract` | `contract.rs` unchanged in the range; against base 93c831ffc only the test helper `ContractRejection` moves, no number. `tolerances.rs`, `configuration.rs`, `convergence.rs` and `newton_raphson.rs` change in doc comments only |
| Code in the range | 7d147ec5b (manifest `[lints]`, unused workspace deps), 64fffab20 (doc comments), b4aca0422 and 2b7c1ac80 (crate docs, ARCHITECTURE.md), 735ef5a47 (impls moved under their type, file moves, free functions become associated functions), 3b35b30ab (guard). None changes what a run computes; the full suite at T155 and the proofs above are green |
| Claim text of other features | every `**Cn**` line edited in the range keeps its text and only gains a `(retired by code-clarity T155: …)` suffix, the convention earlier rounds used. The one other edit is msl-parser's `**Build**` (guard moved). Exception: solver-abi-integration C27, judged in V24-5 |

#### Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `structure` `every_crate_states_its_purpose_and_module_map` | yes |
| C4 | `ownership` `no_free_function_outside_the_language_exceptions` | yes |
| C5 | `ownership` `every_owner_of_the_design_exists_and_has_its_methods` | yes |
| C8 | `worklists` `every_long_function_of_the_inventory_has_a_verdict`, `ownership` `no_allow_hides_a_design_problem` | yes |
| C10 | `structure` `every_crate_states_its_data_path_with_existing_types` | yes |
| C11 | `structure` `the_architecture_document_names_every_step_and_owner` | yes - each step, owner and crate is checked against the item scan, in order |
| C12 | `twins` `the_two_backends_print_the_same_bytes`, `golden` `the_five_core_bodies_print_as_the_golden_files`, `book` `every_block_of_the_book_has_one_row`, `parity` | yes for this range (no golden, twin or contract line moved since 827a0f812) |
| C14 | `documentation` `every_item_is_documented` | yes |
| C15 | `documentation` `every_crate_denies_missing_docs` | yes |
| C16 | `documentation` `no_feature_or_task_id_in_a_doc_comment` | no - an id whose prefix holds a digit passes: `LRMW2-53` (V24-7) |
| C24 | `ledger` `every_retired_check_is_recorded` | yes for the record; the judgement of each retire is V24-4 |
| C27 | `ledger` `every_proof_names_a_test_that_exists` (now `PackageTests::selects`), `every_inventory_row_names_a_test_that_exists`, `the_parity_oracles_are_not_reduced` | partly - the Run-line filter is applied for the forms in use, but `--exact`, `--skip`, `--doc`, `--bin` and `--workspace` are judged wrongly (V24-6) |
| C28 | `suite` `the_suite_report_has_before_and_after` | yes for the shape (both tables, same rows, census = sources, totals). The run seconds it checks are only summed, and their value does not hold (V24-1) |

#### V24-1 (Medium): the after run time is not comparable, and on one crate it is off by about 2x

`suite-report.md:42-106`. CC-12 AC 6 asks for the run time before and after. The user's words carried by C28 say what the number is for: "O importante é menor tempo de testes". The report gives 2 467 s after against 2 202 s before. The report says itself that the after value was taken on a machine shared with another worker's builds. It was also taken by another method: per-crate `cargo test`, against the before value's one serial pass over the executables.

On an idle machine at 402c15c4f, `cargo test -p piperine-language --no-fail-fast` sums to **244 s**. The report has 462 s after and 288 s before. So the after column is inflated by load by about 2x on that crate. The total cannot show whether the feature made the suite faster or slower. The report is written, so the letter of AC 6 holds. But the one number the user named as the point is unknown, and the table presents it as measured. Failure scenario: the user reads "+265 s" and concludes the sanitisation slowed the suite. The opposite is likely: fewer link steps, and `piperine-language` 244 s vs 288 s.
**Fix**: re-measure the `Run s` column of `## After` on an idle machine, by the before method (one serial pass over the executables with ngspice), and rewrite the Difference table and the closing paragraph.

#### V24-2 (Medium): the committed proofs of 27 features are not proofs at HEAD on a clean tree

Every `proofs.md` rewritten by a8e9bdbb7 and a1a77c3f2 reads `**HEAD**: a8e9bdbb7` and `**Tree**: dirty - crates/piperine-repository-guards/allowances/proof_ledger.tsv`. That covers code-clarity, analog-structure, composite-values, generics, host-ii, the msl-* features, the solver-* features and the others. The 13 features rewritten earlier read `HEAD 68b70ac93`, clean.

This is also the answer to "exit 1 with 0 fail" (`/var/tmp/pc-proofs3/summary.txt`). `check_proofs.py` returns `0 if failed == 0 and not dirty else 1`. At those runs, the emptied `proof_ledger.tsv` was not yet committed; it was committed only in a1a77c3f2. So every run exited 1 for the dirty tree, not for a red proof. The checks ran against the content later committed, but the record does not attest `HEAD`. `validate_verification.py` requires proofs green at `HEAD` on a clean tree.
**Fix**: rerun `check_proofs.py <feature>` at the final `HEAD`, clean tree, for every feature whose proofs.md names a8e9bdbb7. code-clarity's own rerun at 402c15c4f is already clean and green (above).

#### V24-3 (Low): tasks.md was duplicated by the T155 commit, and T155 is unticked

e287002f4 inserted 3 921 lines into `tasks.md`:
- A stray heading ``## Checks` |`` at line 3995.
- A second full copy of `## Execution Plan` and `## Task Breakdown` (lines 3999-7935). The first copy, lines 81-3994, lacks T155.

The real `## Checks` is now at line 7936. T155's three `Done when` boxes (lines 7929-7931) are `[ ]` although the Handoff says T155 is done. Its first box ("Every command exits 0") is in fact false: the cli `book_buck` listing is red, accepted as pre-existing. `validate_tasks.py` still exits 0, so no gate catches the duplicate. Failure scenario: a reader or a script that takes the first `T153`/`T154` copy reads a different body, and T155 does not exist there.
**Fix**: delete lines 3995-7935 (the duplicate), keep one copy, and tick T155's boxes, with the book_buck departure written on the first box.

#### V24-4 (Low): three retired claims keep a true, tested half that should have been repointed

Sampled 41 of the 170 retire rows (`repoints/T155.tsv` and `retired.tsv`). The sample covers every cause:
- MD-78 (12 rows).
- MD-61/62 (4).
- generics C/D (6).
- MD-74/75/83 (8).
- P0002→E0180 (2).
- The history-bound and count commands (9).

For each, the named commit is an ancestor of base 93c831ffc and removes or changes the behaviour, so no retire hides a behaviour code-clarity removed. The behaviour is gone or the claim's wording is false today for all but these:
- **msl-elab C4** (`tasks.md:363`): "IF the named top does not exist, or has a port, THEN … one diagnostic naming the module". The "does not exist" half is still the rule. It is held by `elab_values/entry_points.rs:49` `an_unknown_top_is_one_diagnostic`, which asserts one diagnostic naming `Missing`. Only the ported-top half went (MD-75).
- **msl-polish C15** (`tasks.md:1529`): "outside a module `m` is `Unresolved` with one `E0161`". This is still true: `m` is an ordinary name now. The successor `multiplicity_and_dtemp_are_ordinary_names` (`pom/resolve.rs:775`) says it "replaces the three implicit-param tests" and asserts the E0161, though inside a module.
- **retire-vams-frontend C1** (`spec.md:66`): "no VAMS frontend source or header remains". This is still true: `preprocessor.rs`, `directives.rs`, `keywords.rs`, `vams_include.rs`, `annex_e.rs` and `headers` are absent. Only the generic paths (`src/pom`, `src/elab`) came back with MSL meaning. The proof could drop those paths instead of the claim being retired.
- Note (no finding): generics C49's typing half is said in the reason to be held by `a_call_of_an_extern_intrinsic_types_over_the_logic_of_std`. That test asserts E0180 and no "generic function" message, not E0181/E0187, so the retire is right.

Also: 3b35b30ab left the 151 for "the user's decision (retire or re-prove)". a1a77c3f2 retired them, and no user decision is recorded on the Handoff.
**Fix**: repoint the true half of msl-elab C4 and msl-polish C15 to the tests named, and narrow retire-vams-frontend C1's command to the VAMS-only paths. Record who decided the retire.

#### V24-5 (Low): solver-abi-integration C27's note says the remaining proofs hold the claim; they do not hold its guard half

`solver-abi-integration/tasks.md:780` (the known exception: a note appended to the claim, with the lone count deleted). The claim includes "a guard names every hand-written device of the suite in a check". The remaining proofs are:
- `every_device_function_passes_the_partials_verifier`: a plain table of the `circuit`/`mixed` devices.
- `its_devices_pass_the_partials_verifier` and `every_device_of_the_crate_is_in_the_list`: they scan the fixtures crate only.

None of them fails if a test target of `piperine-solver` declares its own `Device`. The guard that does exists: `crates/piperine-solver/tests/abi_devices/abi_devices.rs:39` `every_hand_written_device_lives_in_the_fixtures_crate`. But it is not cited. (It scans only `piperine-solver/tests`; `Device` impls remain in `piperine-digital-solver/tests/engine/relax.rs` and `plan/array_nets.rs` and `piperine-analog-solver/tests/assembly/assembly_watch.rs`.) Removing the count is right after MD-85. The note's "the run proofs below hold the claim" is not.
**Fix**: add `Proof: run solver | test every_hand_written_device_lives_in_the_fixtures_crate ... ok` to C27 (a pointer, not a claim edit) and correct the note.

#### V24-6 (Low): `PackageTests::selects` misjudges flags no Run line uses yet

`crates/piperine-repository-guards/src/test_targets.rs:99` and `proof_ledger.rs:92`. A throwaway test on the planted package (not committed) shows:
- These return `true` where libtest runs nothing or skips the test: `--test merged tran -- --exact` for `tran::delay`, `-- --skip delay` for `tran::delay`, `--doc` for a unit test, `--bin x` for a library unit test.
- `--lib --test merged` returns `false` for `tran::delay`, which cargo runs.

`test_exists` also returns `true` for any name under a `--workspace` or `--all` command, and a command with two `-p` reads only the first package. The common case (one target, module filters, `--lib`, harness flags) is right, and its self-tests hold it. No `Run` line uses these forms today; one lone proof uses `-- --exact` (msl-digital, `tasks.md:2419`). So this is latent: a proof under such a line would pass the guard and be red in `check_proofs`, or the reverse.
**Fix**: refuse what the guard cannot judge: `--exact` with an inexact filter, `--skip`, `--doc`, `--bin`, `--workspace`, several `-p`. Or apply them, and treat `--lib` with `--test` as both.

#### V24-7 (Low): T148's sweep left broken text and missed one id form

- `crates/piperine-analog-solver/src/tolerances.rs:17`: "`Clone`, not `Copy` (as of /LRMW2-53)": the T-id was cut and the slash left behind.
- `crates/piperine-language/tests/spec_structure/structure.rs:223`: `design.md "Decisions of " 7`: the T112 was cut, so the reference names no section.
- `LRMW2-53` survives at `tolerances.rs:17, 49, 61` and `crates/piperine-solver/tests/host/nature_abstol_inheritance.rs:19`. It is a requirement id, and C16's guard does not see an id whose prefix ends in a digit. So C16's test passes while its claim is false at four lines.
**Fix**: rewrite the two comments, cite §6.5.8 in place of `LRMW2-53`, and let the id scan accept `[A-Z]+[0-9]*-[0-9]+`.

#### Judgements asked for

1. **Retire pass**: sound in cause. Every retiring commit predates the base and removed or changed the behaviour by an approved feature or MD decision. No claim text was edited; each only gained a retire suffix. No repointed proof sampled points at a weaker test: the 3b35b30ab repoints move `deviation`→`deviation_temp`/`_sensitivity`/`_corpus` and `clianalyses`→`clirun`/`clicommands`, the same test under a Run line that selects it. Exceptions are in V24-4 and V24-5.
2. **New guard**: catches the case it was written for: a test that exists but is outside the module filter (planted self-test, and my rerun). Edge cases are in V24-6.
3. **T153**: V24-1.
4. **Exit 1 with 0 fail**: the dirty tree (V24-2).
5. **Zero-warning build, guards crate green, no tolerance change**: confirmed.
6. **book_buck** (integrated-tests C51, long-run C55, msl-cli C146): not counted.

### Phases 24 to 25 — re-verification (fix round 1, 9d82f4205)

**Round**: 2
**Verdict**: FAIL (one Medium, one Low).
- Every V24 finding is closed by its fix.
- But `check_proofs.py code-clarity` rerun at 9d82f4205 on a clean tree is **63 pass, 1 fail, exit 1**. The `worklists` run fails `every_unnamed_test_has_exactly_one_verdict`, because V24-2's regeneration of every feature's `proofs.md` changed which tests are cited, and `uncited_tests.tsv` did not follow.
- The committed code-clarity `proofs.md` says green, but it was taken at 6bbaa4470, before the other features' proofs were rewritten.

**Verifier**: independent sub-agent (Opus; author != verifier). Every cargo command was run through `/var/tmp/piperine-lowmem.sh 3500M`, one at a time, with `CARGO_TARGET_DIR=/var/tmp/piperine-clarity-target TMPDIR=/var/tmp/pc-tmp`. Sampled features: code-clarity (above) and msl-elab (**43 pass, 0 fail, clean, exit 0** at 9d82f4205; the new C4 pointer `entry_points::an_unknown_top_is_one_diagnostic` passes). Neither rerun `proofs.md` was committed.

#### The V24 findings at 9d82f4205

| Finding | Fix | Closed |
| --- | --- | --- |
| V24-1 | 0aa70362c: `## After` re-measured on an idle machine by one serial `cargo test --workspace --no-fail-fast`, the before method. Total 1 377 s against 2 202 s; the window and the load are written down. My own idle measure of `piperine-language` (244 s) matches its 249 s | yes |
| V24-2 | afc1df650 and 9d82f4205: the 27 features read at the code HEAD 6bbaa4470 (transient-performance at afc1df650, same code), clean. The 3 book_buck proofs are the known exception. The other 13 features still read 68b70ac93, clean. Since then the only code changes are the guards and doc comments of c9d66c417 and 6bbaa4470, so this is noted, not a finding. The rewrite broke code-clarity's own `worklists` proof: see R2-1 | partly - R2-1 |
| V24-3 | da9b7641f: one copy of the plan, no stray heading, `## Checks` at line 4018. T155's boxes stay `[ ]`, each with its reason written: book_buck red, `contract.rs` helper lines. That is honest, and `validate_tasks.py` exits 0 | yes |
| V24-4 | 672bdcef0: the msl-elab C4 and msl-polish C15 pointers name the live tests (msl-elab passes, above). retire-vams-frontend C1's command keeps only paths that are absent. The orchestrator's retire decision, made under the user's delegation, is on the Handoff | yes |
| V24-5 | bc193535e: C27 cites `abi_devices::every_hand_written_device_lives_in_the_fixtures_crate` and the note is corrected | yes |
| V24-6 | c9d66c417 handles each case. Planted self-tests cover them, and so do my throwaway probes, not committed: | yes |
| | - `--exact`: a short filter selects nothing; the full path selects. | |
| | - `--skip`: by substring, including inside `$( … )`. | |
| | - `--lib` with `--test`: runs both. | |
| | - `--lib tran::`: does not reach a target test. | |
| | - Two filters: either one matches. | |
| | - A wrong module selects nothing. | |
| | - Refused by name (`run_problem`): `--doc`, `--bin`, `--workspace`, `--all`, `--ignored`. | |
| | - Several `-p`: every package is read. | |
| | The `--test-threads=1` spelling is refused as unknown. That is a loud refusal, not a false pass | |
| V24-7 | 6bbaa4470: the two broken comments are rewritten and `LRMW2-53` is gone. C16 probe: `ABC12-7`, `AB1-2`, `PIV2-03`, `LRMW2-53` after a `/` and `T148` are found; `MD-78`, `IEEE-754` and `CC-09a` are not. Its test would now fail on the old lines | yes (wording: R2-2) |

#### R2-1 (Medium): code-clarity's `worklists` proof is red at HEAD

`cargo test -p piperine-repository-guards --test worklists`, `every_unnamed_test_has_exactly_one_verdict` (`tests/worklists.rs:64`), fails at 9d82f4205 against `.specs/features/code-clarity/uncited_tests.tsv`:
- 9 tests are now unnamed and have no row. Examples: `piperine-api session a_leaf_text_is_read_by_the_leafs_type`, `piperine-ir model a_malformed_aggregate_type_is_refused`, `piperine-language elab_structure a_contribution_in_the_analog_blocks_own_list_still_lowers`.
- 16 rows name tests that are now cited or gone. Examples: `piperine-api host an_undriven_top_input_keeps_its_initial_value`, `piperine-language msl nested_tuple_index`, `piperine-language pom check_reports_a_broken_parent_table`.

The inventory reads the features' proof records, which afc1df650 and 9d82f4205 rewrote. The committed code-clarity `proofs.md` was written at 6bbaa4470, before that rewrite, so it shows 63 pass. `validate_verification.py` would accept a record that does not hold at HEAD. C24, C8 and C9's `worklists` proofs share this run.
**Fix**: regenerate the verdict rows of `uncited_tests.tsv`: a `kept: …` verdict read from each new test's body, and the 16 stale rows deleted. Then rerun `check_proofs.py code-clarity` last, after every other feature's `proofs.md` is final.

#### R2-2 (Low): one rewritten comment now attributes to the spec a sentence it does not hold

`crates/piperine-analog-solver/src/tolerances.rs:61`: "§6.5.8's acceptance asks for 'a tighter nature abstol observably tightens convergence on the connected net'". The quoted sentence was the Done-when of the old requirement LRMW2-53, and `docs/spec` holds no such text (`grep -rn "observably tightens" docs/spec` is empty). CC-10 AC 4 asks for comments that say what is true.
**Fix**: say it is the acceptance of the per-node override, without the quote, or cite the test that shows it (`nature_abstol_inheritance`).
