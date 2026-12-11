# Spec Closure: Verification of Phase 0 (T1 to T46)

**Verifier**: Opus, independent; it wrote none of phase 0 (author != verifier).
**Head verified**: `a8239ec85` on `feature/spec-closure`, in a detached worktree. The base for every diff is `c4cb78069`, the `main` commit the plan was made from.
**Sources**: `tasks.md` (T1 to T46), `spec.md`, `design.md` (the phase 0 row of the "Spec amendment plan" and line 85), the drafts in `amendment/`, and `amendment/review.md` (findings 1 to 41, rulings R-1 to R-19).
**Evidence**: the code, the text and my own runs. No implementer report was used as evidence.

**Verdict: FAIL.** Every target named on a Run line passes, and every new guard fails when its claim is false. The verdict is FAIL for three reasons:

- Three targets of `piperine-repository-guards` are red at the head (V-1).
- About twenty landed passages state behaviour of later phases that the code does not have yet (V-2).
- Five rulings or decided entries were lost or inverted (V-3).

## Runs

All runs used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify0`, ran one at a time, and each ran inside `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | clean: exit 0, 0 `warning`/`error` lines |
| `piperine-language --test spec_structure` | ok, 37 (31 at baseline, +6) |
| `piperine-language --test msl` | ok, 120 |
| `piperine-language --test std` | ok, 93 |
| `piperine-language --test refusals` | ok, 10 (7 at baseline, +3) |
| `piperine-language --test pom` | ok, 300 |
| `piperine-repository-guards` (lib + 11 targets, `--no-fail-fast`) | **3 targets FAIL**: `naming` (2 tests), `proof_ledger` (1), `worklists` (1). The other 8 targets pass: lib 93, authoring 2, boundaries 27, documentation 29, ownership 5, structure 5, suite 41, repoint 0 |

## Mutations: does each guard fail when its claim is false?

Each mutation was applied to the data file, the target was run, and the file was restored. The tree was clean after the last run.

| # | Guard (task) | Mutation | Result |
| --- | --- | --- | --- |
| M1 | `the_ledger_names_every_row_of_the_table_once`, `the_ledger_sums_match_the_families` (T2) | delete the row `Value ArrayOf` | both FAIL (bites) |
| M2 | same (T2) | move `ArrayOfCarriersAsLetType` from family `Value` to `Constant` | both FAIL (bites) |
| M3 | `ref10_ac4_…` (T2, C327) | change the outcome of the unnamed row `ComparisonOf…` from `E0180` to `E0999` | **passes (survives)** |
| M3b | `ref10_ac4_…` (T2, C327) | make `WhereThatIsNotBool` a named row and `ArrayOf` an unnamed one | **passes (survives)** |
| M4 | `ref10_ac4_…` (T2) | add a 22nd unnamed row | FAIL (bites) |
| M5 | `text01_ac1_…` (T43, C355) | reword the SC-7 sentence in `part_vi_io.md` | FAIL (bites) |
| M6 | `text01_ac1_…` (T43) | add the forbidden SC-6 sentence "a gap in a sequence is a retired code" to `index.md` | FAIL (bites) |
| M7 | `text01_ac1_…` (T43) | drop the SC-7 row from `text_decisions.tsv` | FAIL (bites) |
| M8 | `complete_examples::*` (T44, C356) | put `NoSuchName` in the first `rust,complete` fence of Appendix D | both FAIL (bites) |
| M9 | `text02_ac1_…` (T45, C357) | write `analysis(Static)` in `docs/abi/part_iii_code.md` | FAIL (bites) |
| M10 | `the_ledger_has_a_row_per_row_of_the_spec` (T46) | drop one `refused-after` row | FAIL (bites) |
| M11 | `every_filled_row_names_a_test_that_exists` (T46) | fill a row with `refusals.rs::no_such_test` | FAIL (bites) |
| M12 | `every_parse_phase_row_has_a_fixture` (0d fix) | phase cell of `E0909` set to `elaboration` | FAIL, stale fixture (bites) |
| M13 | `gaps_section_10_lists_exactly_the_owned_codes` (0d fix) | drop `E0164` from GAPS §10 | FAIL (bites) |
| M14 | `docs::every_production_is_mapped` (0d fix) | drop the `file` row of `docs/pom/mapping.md` | FAIL (bites) |
| M15 | `the_suite_report_has_before_and_after` (0d census) | `piperine-language` tests 1493 changed to 1492 | FAIL (bites) |

## Checks

One row per ticked check of T1 to T46, judged by my run.

| Check | Test | Result |
| --- | --- | --- |
| T1: every Run line builds `--no-run` | `cargo build --workspace --all-targets` (covers every target) | pass |
| T1: `the_unswept_count_only_shrinks`, 496 | `refusals` | pass |
| T2 / C327 | `refusals::ref10_ac4_task_breakdown_enumerate_outcome_rows_no_sub` | passes, but survives M3 and M3b (V-5) |
| T2 | `refusals::the_ledger_names_every_row_of_the_table_once` | pass, bites (M1, M2) |
| T2 | `refusals::the_ledger_sums_match_the_families` | pass, bites (M1, M2) |
| T3 | `codes::every_spec_code_is_raised_or_owned`; `E0444` spelled nowhere outside `.specs/features/spec-closure` | pass |
| T40, T41, T42, T45 | `documentation` target (`every_cited_abi_section_exists`, `every_link_of_the_abi_specification_resolves`, `the_abi_specification_builds_to_one_page`, `every_file_of_the_abi_specification_is_in_its_index`, `text02_ac1_…`) | pass |
| T43 / C355 | `text_decisions::text01_ac1_feature_merges_docs_spec_state_text_decisions` | pass, bites (M5 to M7) |
| T44 / C356 | `complete_examples::text01_ac2_run_piperine_check_over_example_spec_marked` | pass, bites (M8); 38 fences marked |
| T45 / C357 | `text02_ac1_feature_merges_docs_abi_state_cd_112` | pass, bites (M9) |
| T46 | `compatibility::every_filled_row_names_a_test_that_exists`, `compatibility::the_ledger_has_a_row_per_row_of_the_spec` | pass, bite (M10, M11) |

## Per-task verdicts

| Task | Verdict | Findings |
| --- | --- | --- |
| T1 baseline | PASS (minor) | V-6c |
| T2 refusal ledger | **FAIL** | V-5; also the naming break of V-1 |
| T3 D-3 / `E0444` | PASS | see "D-3" below |
| T4 to T20 drafts | PASS as drafts | Errors carried in the drafts are listed under V-3 and V-4: `galleries.md` "starting at `Z`", the Appendix A draft's `E0101` note, the R-18 premise. The boxes are not ticked (V-6a). |
| T21 review | **FAIL (minor)** | It missed the `E0511` inversion (V-3c), the `E0101` cross-reference (V-3d), the false premise of R-18 (V-3e) and `Logic` "starting at `Z`" (V-4a) |
| T22 owners | PASS | The nine re-owned rows hold. `E0803` and `E0806` are raised (`session.rs`, `session/host.rs`). The commit header differs from the plan's, but the reason is recorded. |
| T23 index | **FAIL** | V-2a, V-2b, V-2c, V-3c, V-3f |
| T24 Part I | **FAIL** | V-2d, V-2e |
| T25 Part II | PASS | |
| T26 Part III | PASS (note) | V-2f (the stage words) |
| T27 Part IV | **FAIL** | V-2f (B.2.1 row citations that do not exist), V-3a (the VAMS citations), V-4d |
| T28 Part V | PASS | |
| T29 Part VI | PASS (note) | V-2g |
| T30 Part VII | **FAIL** | V-3b, V-3a |
| T31 Part VIII | **FAIL** | V-2h |
| T32 Appendix A | **FAIL (minor)** | V-3d |
| T33 Appendix B | PASS | |
| T34 Appendix C | **FAIL** | V-2i, V-2j, V-3e |
| T35 Appendix G | **FAIL** | V-3a, V-2k, V-2l, V-4c |
| T36 Appendix H | PASS | |
| T37 Appendix D | PASS | |
| T38 Appendix E | **FAIL (minor)** | V-4a |
| T39 Appendix F | **FAIL (minor)** | V-4b |
| T40 ABI Part I | **FAIL** | V-2m |
| T41 ABI Parts II, III | **FAIL** | V-2n, V-2o, V-2p, V-2q |
| T42 ABI term kind | PASS | Faithful to Entry 11, R-10 and finding 18. Ahead of the code as the plan sanctions; see V-2r. |
| T43 text decisions | PASS (guard) | Its names break `naming` and `worklists` (V-1) |
| T44 complete examples | PASS | |
| T45 `is_static()` | PASS (guard) | Its test name breaks `naming` (V-1) |
| T46 compatibility ledger | PASS (guard) | Its type names break `naming` (V-1) |

## Findings

Severity: **major** blocks the phase. **Minor** is a text or bookkeeping error. The `Closed` column is the commit that closes each finding, filled in by whoever fixes it.

### V-1 (major). `piperine-repository-guards` is red at the head

Phase 0 touched this crate (T45, and the 0d fix). The 0d fix claims to close the breaks, but three targets fail.

1. **`naming::every_declared_name_is_words_or_glossary`** fails on seven names:
   - `refusals.rs::ref10_ac4_task_breakdown_enumerate_outcome_rows_no_sub`
   - `compatibility.rs::{CompatibilityRow, CompatibilityLedger}`
   - `spec_structure/main.rs::compatibility`
   - `text_decisions.rs::{undecided, a_row_finds_its_sentence_and_refuses_a_contradiction}`
   - `documentation/main.rs::text02_ac1_feature_merges_docs_abi_state_cd_112`

   **`naming::every_member_path_of_a_comment_names_a_member_of_its_type`** fails because the comment `` `Family::Variant` `` at `refusals.rs:263` names no member.

   The guard says that no allowance holds these findings. Fix: rename each identifier into dictionary or glossary words, or add the words to the glossary the guard reads, as its rule allows. Write the comment so that it names no type path (for example "the family and variant key").
2. **`worklists::every_unnamed_test_has_exactly_one_verdict`** fails because `spec_structure::a_row_finds_its_sentence_and_refuses_a_contradiction` has no row in `.specs/features/code-clarity/uncited_tests.tsv`. Fix: add a `kept: <what it asserts>` row, or cite the test from a check.
3. **`proof_ledger::every_proof_names_a_test_that_exists`** fails on 382 proofs of spec-closure that name tests of later phases. Nothing lists them in `allowances/proof_ledger.tsv`, unlike front-end-scaling and interpreter-removal. This has been red since the plan was committed, and T1 did not record it. Fix: add the 382 rows with a header comment ("spec-closure (approved 2026-12-11): its proofs name tests its tasks write; each row is deleted as its test lands"). Then each later task deletes its own rows, and the stale check enforces that.

Process fix: a task that touches this crate runs `cargo test -p piperine-repository-guards` (every target), as CLAUDE.md's gate policy requires for touched crates. The `guards-suite` Run line alone is not enough.

### V-2 (major). Text of later phases landed early and contradicts today's code

Design line 85 says `docs/spec` is never ahead of the code except for text-only entries. Each item below states a behaviour that the code at the head lacks. The fix is to restore the text as it reads at `c4cb78069` and to land it with the task that changes the code, unless the user rules otherwise.

- **a.** `index.md` §0.10 rows 28 and 30 (around line 469):
  - Row 28 states two-rank lookup with `E0164`. That is phase 4, and §3.7.8 still sends this case to G.67.
  - Row 30 says "`const fn` leaves". That is phase 6, and §3.9.2 to §3.9.4 still require `const fn`.

  Fix: keep both rows as they were, and land them with NAME-06 (phase 4) and the const task (phase 6).
- **b.** The "Warning codes" paragraph of `index.md` (lines 100 to 104) names `W0101`, `W0301` and `W0501` and `--deny-warnings`, and says each part's table carries the row. No table does, and no source emits a `W` code. The draft tags this text DIAG-03 / CD-80 / CD-100, which is phase 9. Fix: move it to the phase 9 warnings landing.
- **c.** Three glossary rows of `index.md` point at definitions that are not there yet. "stage, position → §3" fails because §3 still defines "function class". "reference → §3 rule 7" fails because that rule still says "handle". "event position" was dropped although §13 still defines it. Fix: restore the three rows and move them to the phase 4, 5 and 6 landings.
- **d.** Part I §3.1.9 and the error table (`part_i_values.md`, lines 1097 to 1105 and 1132):
  - The text retires `E0132` and `E0134` and deletes the `E0132` row.
  - `types/traits/coherence.rs:46` and `:56` still raise both codes, and `types_generics/traits.rs:157` and `types_carriers/bundles.rs:168` pin `E0134`.
  - `E0132` is now raised by the code and defined nowhere in `docs/spec`. Appendix G does not list it as retired, which breaks R-16.
  - The `compat_ledger` row says these programs become legal in phase "4e", and the design puts rows `E0132` and `E0134` in phase 4.

  Fix: restore the second and last sentences of §3.1.9, the `E0132` Resolution and row, and the `E0134` row as they read at `c4cb78069`. Land them with the phase 4 task. Also add a guard that every code a source raises is a code of `docs/spec` (code → spec), because the existing guard only checks spec → code.
- **e.** §3.6.4 and the `E0171` row say that a keyword file stem is no error, but `pom/design.rs:644-650` still raises `E0171`. The code change is H18, a phase 10 task. Fix: land this text with that task, or move the H18 code task into phase 0 or 1. Either way, the plan's phase 0 row must be amended.
- **f.** Part IV §13 rule 11, the `E0442`, `E0452` and `E0458` rows, §14.6.1 to §14.6.2, §14.14.1 to §14.14.2 and §14.15.1 cite "Appendix B.2.1, row 14/15/19/20" and use stage words ("stage at most `discrete`/`analysis`/`continuous`", "content stage"). Part III §8.1.7, §8.1.19 and §8.3.5 use the same words. Today B.2.1 is the old table with no row numbers: T1 becomes B.2.1, and the stage order is defined, only in phase 5. Fix: write these sentences in today's words now, and add the row citations in phase 5. Or land T1 as B.2.1 and the stage order in phase 0, which needs a ruling.
- **g.** Note: Part VI rule 15 describes a `Wnnnn` record on `sim` and `force`/`release` records that no source emits. The design's D-12 places this in phase 0, so it follows the plan, but it is ahead of the code. Rule on it together with b.
- **h.** Part VIII says that a `where` a host `set` makes false is `E0802` in every path, a composite leaf included. That is CHK-01 AC 4, delivered by T348 in phase 8. Today `piperine-api/src/session.rs:371` answers `E0317`. Fix: keep the old `E0802` row and the composite-leaf sentence, and land the new text with T348.
- **i.** Appendix C.2.3 "per item what runs" (lines 125 to 137) and its sentence about the `per_item.tsv` guard: no `per_item.tsv` exists, and the test it names, `trace_15_1::proof03_ac3_…`, does not exist either. The draft puts this text in phase 11 (T441, T444). Fix: restore the old C.2.3.
- **j.** Appendix C.2 and C.2.1 list `ttol` and `dt_min` as run keys. They are not in `RUN_KEYS` (`piperine-api/src/request.rs:238`); they arrive in phase 10. Fix: drop them until the §23 landing of phase 10.
- **k.** Appendix G.38 "Per item, what runs" cites the same missing ledger and test as i. Fix: keep the corrected first paragraph and drop the "Per item" paragraph until T441 and T444.
- **l.** Appendix G.67 and G.68 are now "Closed":
  - G.67 states the two-rank lookup with `E0164`, but today the first trait in declaration order links.
  - G.68 says `Tran` as an argument is `E0180`, but today `analysis(Tran)` gives `P0001`. That is the refusal row `AnalysisOfSomethingOtherThanAnAnalysisVariant`, which the ledger empties in phase 6.

  The design's phase 0 row sanctions "G.67, G.68 closed", which contradicts design line 85. **The user must rule.** Either keep both items open with "In force" lines that describe today's behaviour, or amend design.md to say that these closures precede their code.
- **m.** ABI §2.5, the long form of an array parameter (CD-79), landed in `0b76e5c64` (T40). The draft and the design put it in phase 10 (T397), and `piperine-abi` `thunk.rs:242` refuses it. Fix: revert §2.5.
- **n.** ABI `part_iii_code.md:46-48` says a `WHOLE_ARRAY` read of `DISCRETE_PIN_CHANGED` "is refused (V4(e), §10)". V4(e) does not exist, and `validate/specification.rs:273` accepts the read. This is CD-24, phase 10. Fix: remove the sentence until T397.
- **o.** ABI §7.5 and §9.2 say "in the order of the commits in the source". spec.md lists commit-site numbering as changing in phase 10 (CD-4). Fix: revert until T397.
- **p.** ABI §5.3 says the owner recognises `known` for a `SESSION_PARAMETER` pin alone. `circuit/bind.rs:131` sets `known` for any `ParamValue` pin. This is CD-98, phase 10. Fix: land only the CD-117 bullets now.
- **q.** Note: the design's phase 0 row lists CD-112 to CD-117. CD-113, CD-115 and CD-116 (including Annex F `PlainOldData`, R-12 and finding 35) did not land, and abi.md's "Lands in" puts them in T397. Fix: reconcile design.md lines 557 and 627 with abi.md.
- **r.** Note: ABI §1.6 and §1.7 (the text leaf, `TEXT` 12) and the `LAST_ACCEPTED` 5 term kind are ahead of `piperine-abi` (`raw/constants.rs`). The plan sanctions both for phase 0, but neither is marked. Fix: no change, beyond confirming the owners T285 and T98.

### V-3 (major). Rulings or decided entries lost or inverted

- **a.** R-11 and findings 27 and 29: the draft's new section "The Verilog-AMS edition" of Appendix G did not land, and the twelve citations were not applied. Eleven are unchanged, for example in `part_iv_behavior.md:306` and `:901` and `part_vii_stdlib.md:714`. `part_iv_behavior.md:901` still reads "Radians, as in VAMS 4.5.13" (that section is `limexp`). Fix: land the section in G and the citations in Parts IV and VII, with `:901` reading "Verilog-AMS LRM 2.4 §4.6.3".
- **b.** CD-108 items 1 and 2 (T30's What) are missing. The Resolution "The explicit model of unknowns (Appendix G.72) is stated here…" is still at `part_vii_stdlib.md:82`. The "Built on" cells of `idt`, `transition` and `inertial` (lines 108, 111 and 129) still name `analysis`. Fix:
  - Delete the Resolution.
  - Set the cells as follows: `idt` gets `ddt`, `is_static`; `transition` gets `at`, `after`, `now`, `is_static`; `inertial` gets `at`, `changed`, `now`, `is_static`.
- **c.** The new "`E0511` row" paragraph of `index.md` (lines 106 to 109) states the opposite of the tables. It says Part V owns the row and Part III keys it. In fact Part III holds the full row (`part_iii_structure.md:459`) and Part V keys it by §8.2.3 (`part_v_execution.md:209`). Fix: say that the row carries Part V's prefix, that its rule is §8.2.3, that it is written once in Part III, and that Part V keys it.
- **d.** `appendix_a_lexical.md:243` says Part I's `E0101` row names `await` and the raw-pointer `E0900`. It does neither (`part_i_values.md:140`). The code raises `E0101` for `await` (`parser/diagnostics.rs:71`) and `E0900` for a raw pointer (`tokens.rs:51`). Fix: amend Part I's `E0101` row and the Part I draft, or reduce A.6's sentence to "A raw-pointer type is `E0900` (B.3.6)".
- **e.** R-18 / finding 33 rest on a false premise. `max_step` **is** a run key: it is in `RUN_KEYS` (`request.rs:240`), read at `request/rules.rs:138` and parsed at `run_table.rs:79`. Fix: word C.2.1 as "a transient run's `max_step` key", and correct the ruling in review.md.
- **f.** The draft index's §0.4 rule 3 sentence (NAME-01, CD-74) and §0.5 rows 1, 7 and 10 are in no landing task. review.md "accepted" that they stay. Fix: name them in the phase 4 text task (rows 1 and 10, §0.4) and in the task that lands P5.4 (row 7).

### V-4 (minor). Text errors

- **a.** Appendix E (lines 87, 174 and 312) and the `galleries.md` draft say `Logic<8>` "starting at `Z`". `Logic::default()` is `{binary: 0, value: 0}` (`std/logic.msl:18-20`), which is `X` (part VII line 258, H.8 rule 4). Fix: write "`X`" in all four places.
- **b.** The F.5 "The step" row says the second stage starts "from the charges of `t − h`". The new F.5 paragraph puts the start at the charges at `t`. Fix: "at `t`".
- **c.** G.72 now repeats its opening sentence at the end. Fix: delete the trailing "The reference implementation meets this item in every layer."
- **d.** §14.14.12 sits between §14.14.4 and §14.14.5. Fix: move it to the end of the list, or renumber.

### V-5 (major for C327). The T2 guard does not hold the 21 rows or their outcomes

`ref10_ac4_task_breakdown_enumerate_outcome_rows_no_sub` checks only the per-family counts (16, 4, 1). Its outcome assertion is tautological, because `RefusalLedger::parse` already refuses an empty cell. Mutations M3 (outcome `E0180` changed to `E0999`) and M3b (one unnamed row swapped for another) pass.

Fix: pin the 21 `(family, variant, outcome, task)` tuples. Either read the table "The twenty-one refusal rows no sub-family names" from tasks.md, or keep the tuples as a data table in the test, and assert equality.

Two smaller points in the same ledger:

- The fifth column mixes phase numbers with task ids (`T302`, `T228` and others) and `outside`. Fix: use one meaning (the phase) and put the task in the outcome cell, or add a column.
- The D-3 row reads "the code of D-3". It can now name `E0444`.

### V-6 (minor). Bookkeeping

- **a.** The boxes of T4 to T39 are not ticked, although every task is committed and its named guards pass at the head. Fix: tick them once the findings above are closed.
- **b.** T22's commit header (`docs(specs): spec-closure owner rows land with their codes`) differs from the planned one. The reason, that T22 could not pass in its planned order, is recorded in the task, so this is accepted.
- **c.** T1's What asks for "the green targets", but baseline.md ran only `lang-refusals`. That gap is how the red `proof_ledger` guard (V-1 item 3) went unseen. Fix: record the guard targets' state in baseline.md, or note that it was not run.

## The 0d fix commit (`a8239ec85`)

| Change | Judgement |
| --- | --- |
| The parse-phase guard splits the phase cell on `;` | **Legitimate, not a weakening.** The `E0909` row became `parse; elaboration` (SC-27, faithful to the draft). With the old test `last == "parse"`, the `E0909` fixture would have been reported as stale. The new reading keeps `E0909` in the parse set, so the guard is stricter, and M12 shows it still bites. **Minor:** the spec now uses two separators in phase cells (`parse; elaboration` here, `elaboration, host` elsewhere). Fix: use one separator in both rows, and split on the one chosen. |
| GAPS §10 adds `E0164` and `E0459`, "11 of 194" | **Exact.** The listed codes equal `code_owners.tsv`, which the guard enforces (M13). The denominator has no guard. By my count the E-code rows of `docs/spec` went from 190 to 191: `E0164` and `E0459` added, `E0132` removed. So 193 to 194 is consistent. The `E0132` removal behind that count is itself V-2d. |
| `docs/pom/mapping.md` gains a `file` row | **Legitimate.** SC-21 added the `file ::= INNER_DOC* item*` production to B.3.2. The row is true of `SourceFileData` (`pom/design.rs:28`), and M14 shows the guard bites. |
| Census re-pin of `suite-report.md` | **Exact.** `piperine-language` has +9 tests (refusals +3; spec_structure +6), matching my runs (refusals 10, spec_structure 37), and +392 lines, the added lines of the five test files. `piperine-repository-guards` has +1 test and +21 lines. The census guard passes at the head, which proves the after row equals the source census, and M15 shows it bites. |

## D-3 / `E0444` (T3): sound

- The facts are correct. `elaboration/digital/events.rs:366-367` refuses any tolerance that is not a constant or param with `AnalogForm::ThatIsNotConstantOrParam` (`P0001`). The Part V Resolution that allowed a carrier was therefore never implemented.
- Settling toward the code (`#[stage(param)]`) agrees with P4, because a value read once per run is a `param`.
- `E0444` sits in the event band beside `E0442`, the same kind of rule. It is free: no `docs/spec` table, no source, no `code_owners.tsv` row and no other `.specs` feature spells it. It has not landed early: phase 5, T228, raises it.
- R-7 ("they follow their param as any `param`") is consistent with the proposal's `E0510`-at-run case.
- The decision is in `~/Git/piperine-decisoes.md` (2026-12-11, T3), marked as the orchestrator's delegated decision for the user to review.
- Choosing a new code over `E0323` is justified, because `E0323` is a declaration position and this is a module argument.
- The ledger row `Analog ThatIsNotConstantOrParam` names its owner as T228.

## What the orchestrator must rule (outside a fix)

1. Design line 85 against the phase 0 row. These items are not text-only, yet the design's phase 0 row lands them before their code: G.67 and G.68 closed, §3.1.9 with the retirement of `E0132` and `E0134`, H18 (§3.6.4 and `E0171`), and the D-12 warning records. The user must rule: either the phase 0 row is cut back, or line 85 is amended to name these exceptions.
2. V-2f: either the stage words and the B.2.1 row citations wait for phase 5, or T1 lands as B.2.1 in phase 0.
