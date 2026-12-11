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

---

## Round 2

**Verifier**: Opus, independent; it wrote none of phase 0 nor of its fix.
**Head verified**: `1278f7dc5` on `sc-0-fix` (the fixes `3db944f42`, `f6cb10236`, `819665fe8`, `1278f7dc5`), in a detached worktree; base `c4cb78069`.
**Rulings applied**: (1) the spec is never ahead of the code: text that landed early is restored and moved to the task that changes the code; (2) the stage words and the B.2.1 row citations of Parts III and IV wait for phase 5.

**Verdict: FAIL.** Round 1's findings are closed, and the targets are green. Three new findings block the phase (R2-1 to R2-3), all of the class of V-2: the spec states a rule or a code that the code does not have.

### Runs

`CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify0b`, one at a time, each in `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | exit 0, 0 `warning`/`error` lines |
| `piperine-repository-guards`, every target, `--no-fail-fast` | all green: lib 93, repoint 0, authoring 2, boundaries 27, documentation 29, naming 5, ownership 5, proof_ledger 4, structure 5, suite 41, worklists 9 |
| `piperine-language --test spec_structure` | ok, 38 |
| `piperine-language --test msl` / `std` / `refusals` / `pom` | ok, 120 / 93 / 10 / 300 |
| `piperine check` of `note(1.0, a: 2.0, q)` (scratch file, R2-2) | `E0142` at parse, "a positional argument after a named one" |

### Mutations

Each was applied, its target binary run, and the file restored; the tree was clean after the last.

| # | Guard | Mutation | Result |
| --- | --- | --- | --- |
| N1 | `codes::every_code_a_source_raises_is_a_code_of_the_spec` | a `src` line spells `"E0999"` (`piperine-cli/src/main.rs`) | FAIL (bites) |
| N2 | same | delete the `E0132` row of Part I | FAIL (bites) |
| N3 | same | `// E0998` in a comment line | passes, as the counting rule of GAPS §10 says |
| N4 | `text01_ac1_…` (held rows) | write the held G.68 sentence into Appendix G | FAIL, "states … before T303" (bites) |
| N5 | same | held cell `T303` set to `T99999` | FAIL, "names no task" (bites) |
| N6 | same | drop the held cell of the G.68 row (unhold it) | FAIL, sentence not found (bites) |
| N7 | same | held cell `T335` set to `T348`, another task that exists | **passes** (the guard does not check that the task lands the text; R2-8) |
| N8 | `refusals::ref10_ac4_…` (C327) | outcome of `ComparisonOf…` `E0180` set to `E0999` (round 1's M3) | FAIL (bites) |
| N9 | same | `WhereThatIsNotBool` made a named row, `ArrayOf` an unnamed one (round 1's M3b) | FAIL (bites) |
| N10 | same | phase of `ThatIsNotConstantOrParam` 5 set to 6 | FAIL (bites) |
| N11 | same | its task `T228` set to `T229` | FAIL (bites) |

The 21 tuples of the test equal the table "The twenty-one refusal rows no sub-family names" of tasks.md (row for row; the test's order is the ledger's), and each phase is the phase of its task (T302, T303 in 6h; T192 in 4g; T228 in 5c; T343 in 8a). The fifth ledger column now holds only phases and `outside`, which its header defines.

### The held cell of the text-decision ledger: not a weakening

A held row (sixth cell, a task id) fails when its sentence stands **anywhere** in the page, which is stricter than the heading-scoped search of an ordinary row, and fails when the task heading `#### Tnnn:` does not exist (N4 to N6). Before the fix these rows demanded sentences that ruling 1 now forbids, so inverting them follows the ruling. The four held rows (G.68 `T303`, G.38 per item `T442`, CD-105 `E0802` `T335`) are each absent from `docs/spec` at the head. The one gap is fit (N7, R2-8).

### Closed

| Finding | Closed by | Judgement |
| --- | --- | --- |
| V-1.1 naming | `f6cb10236` | closed: four dictionary words and the glossary row `cd`; the comment at `refusals.rs:263` names no type path (`819665fe8`); `naming` green |
| V-1.2 worklists | `f6cb10236` | closed: two `kept:` rows; `worklists` green |
| V-1.3 proof_ledger | `f6cb10236` | closed: 382 rows under a header of the same form as front-end-scaling's; `proof_ledger` green |
| V-2a, b, c | `3db944f42` | closed: rows 28 and 30, the warning paragraph and the three glossary rows equal `c4cb78069`; receivers T154, T254, T364, T203, T232, T122 |
| V-2d | `3db944f42` + `f6cb10236` | closed: §3.1.9, the `E0132` row and the `E0134` row equal `c4cb78069`; the code-to-spec guard exists and bites (N1, N2). Receiver fit is wrong: R2-3 |
| V-2e | `3db944f42` | closed: §3.6.4 and `E0171` equal `c4cb78069`; receiver T408 (H18) fits |
| V-2f | `3db944f42` | closed under ruling 2: no "stage at most", "content stage" or "B.2.1, row" in Parts III and IV; receivers T204, T205, T206 |
| V-2g | `3db944f42` | closed: §19 rules 2, 4, 14, 15 equal `c4cb78069`; receivers T366 and T383 overlap on rule 15 (R2-7) |
| V-2h | `3db944f42` | closed: the `E0802` row and the composite-leaf sentence equal `c4cb78069`; receiver T335 (R2-7) |
| V-2i, j, k | `3db944f42` | closed: no `per_item`, `ttol` or `dt_min` in C.2/C.2.1/C.2.3; the run-key list equals `RUN_KEYS` of `request.rs` for the keys it names; G.38 has no "Per item" paragraph; receivers T441, T407, T442 |
| V-2l | `3db944f42` | closed: G.67 and G.68 are Open with their `c4cb78069` text; receivers T154 and T303 fit (T303 empties `AnalysisOfSomethingOtherThanAnAnalysisVariant`, phase 6) |
| V-2m, n, o, p, q | `3db944f42` | closed: ABI §2.5, §5.3 `known`, §7.5, §9.2 and the `WHOLE_ARRAY` sentence equal `c4cb78069`; design.md line 557 and abi.md agree on CD-113/115/116/98 in T397 |
| V-2r | — | note kept: `TEXT` 12 and `LAST_ACCEPTED` 5 are ahead of `raw/constants.rs`, sanctioned as phase 1 to 3 text (see R2-9) |
| V-3a | `3db944f42` | closed: "The Verilog-AMS edition" in G; no bare `VAMS x.y` left outside it; `:901` reads "§4.6.3 (AC stimulus)" |
| V-3b | `3db944f42` | closed: the Resolution is gone; `idt`, `transition`, `inertial` cells as asked |
| V-3c | `3db944f42` | closed: the `E0511` paragraph matches `part_iii_structure.md:450` and `part_v_execution.md:209` |
| V-3d | `3db944f42` | **partly**: the raw-pointer sentence is right; A.6 still says `await` is a form of §1 rule 2 under `E0101`, which neither §1 rule 2 nor Part I's `E0101` row names (R2-6) |
| V-3e | `3db944f42` | closed: C.2.1 says the run key is `max_step`; review.md's finding 33 and R-18 corrected |
| V-3f | `3db944f42` | closed: §0.4 rule 3 and §0.5 rows 1, 10 in T119; row 7 in T49 |
| V-4a, b, c, d | `3db944f42` | closed: `X` everywhere (no "starting at `Z`" in spec or drafts); F.5 "at `t`"; G.72 states its sentence once; §14.14.12 is last |
| V-5 | `819665fe8` | closed: tuples pinned, N8 to N11 bite; D-3 row names `E0444` |
| V-6a | `3db944f42` | closed: T4 to T39 ticked; their named guards pass |
| V-6b | — | accepted in round 1 |
| V-6c | `1278f7dc5` | closed: baseline.md records the guard targets and why the red target went unseen |
| 0d separator | `3db944f42` | closed: phase cells use `;` (`parse; elaboration`, `elaboration; host`); no `, ` separator left |

### Findings of round 2

**R2-1 (major). The `E0164` row is ahead of the code and contradicts the restored text.** Part I's table (`part_i_values.md:1688`) defines `E0164`, "two candidates of one rank in the lookup of a method on a value (§3.7.8)". No source raises it. §3.7.8 defines no rank and sends two traits that give one method to G.67, whose "In force" line says that the first in declaration order links **with no diagnostic**. The repository's pattern for a spec code not raised yet (`code_owners.tsv` plus GAPS §10, as `E0123`, `E0371` to `E0374` and `E0807` to `E0809`) covers a code whose rule is stated and in force in the spec. Here the rule text was held back (row 28, G.67, §3.7.8 ranks to T154) and only its code stayed. So the row is the one piece of NAME-06 that is ahead, and it contradicts G.67. `E0459` is different: its rule, §14.2.3's "one refusal", stands beside it as phase 1 to 3 text (R2-9).
Fix: delete the `E0164` row from Part I, its row from `code_owners.tsv` and from GAPS §10 (then "10 of 194"). Land all three with T154, which raises it; delete "`E0164`" from T119's row list, or make T119 depend on T154.

**R2-2 (major). §3.2.12 and the `E0145` row name a code that the code does not raise.** §3.2.12 now says that `log(1.0, a: 2.0, q)` is `E0145`, and the `E0145` row adds "or a bare identifier after a named field". Open question 12 was answered "(a) … as the parser has it (text only)". The parser refuses it with **`E0142`** at parse (`msl/parser/check.rs:114`, `argument_order`), which my `piperine check` confirms. No task changes this.
Fix: §3.2.12 reads "`log(1.0, a: 2.0, q)` is `E0142` (§3.2.4)". Revert the `E0145` row to its `c4cb78069` text. Correct the draft (`amendment/part_i_values.md:330`) to match.

**R2-3 (major for the plan). The receiver of §3.1.9 and of the retirement of `E0132` and `E0134` is the wrong task.** T158 (intrinsic traits, `types/traits/intrinsic_impls.rs`) now "lands" the text that retires `E0132` and `E0134`. The task that retires them in code is T166 ("`E0131`, `E0132`, `E0134` are retired", `inherent_coherence.rs`). T158 does not depend on T166, and both are in phase 4e. If T158 lands first, `coherence.rs:46` still raises `E0132` while the spec no longer defines it, so the new guard `every_code_a_source_raises_is_a_code_of_the_spec` turns red. T121's "rows `E0132`, `E0134` retired" (phase 4a) carries the same order risk.
Fix: move the "Lands the text of Part I §3.1.9 … retirement of `E0132` and `E0134`" sentence from T158 to T166. Make T121's retirement wait for T166, by a dependency or by moving that clause to T166.

**R2-4 (minor). Ticked tasks still claim text that was held back.** Their What lines still list:
- T24: §3.6.4 with the `E0171` row, and §3.1.9.
- T29: rules 2, 4 and 15.
- T35: G.67 and G.68 closed.
- T40 and T41: "CD-112 to CD-117", which includes CD-113, CD-115 and CD-116.

T442's What says both that it lands the twelve citations and that they are not there. T444 still lists "the twelve citations name the edition".
Fix: rewrite each What to what landed, and name the held items with their receivers.

**R2-5 (minor). GAPS §10's denominator is stale.** The error tables now hold one more code than at `a8239ec85`: `E0132`, restored. The only change in the set is `+E0132`. The count should read "11 of 195", or "10 of 194" once R2-1 is applied. No guard holds the denominator.

**R2-6 (minor; the rest of V-3d).** `appendix_a_lexical.md:70` says that `unsafe`, `async`, `await` and `dyn` are forms of §1 rule 2 under `E0101`. §1 rule 2 (`part_i_values.md:40-43`) and the `E0101` row (`:140`) do not name `await`. The parser raises `E0101` for `await` (`parser/diagnostics.rs:70-73`).
Fix: add `await` beside `async` in §1 rule 2 and in the `E0101` row. This is text only.

**R2-7 (minor). Receivers are not one per item, and some precede their code.**
- T366 and T383 both land §19 rule 15.
- The `E0802` text goes to T335, the phase 8 text task, not to T348, which changes the code.
- In the same way, the ABI text goes to T397 ahead of the phase 10 code tasks, and C.2.3 and G.38 per item go to T441 and T442. T444 writes `per_item.tsv` and its guard only after them.

Design line 85 allows this inside the phase in progress, but ruling 1 reads "the task that changes the code".
Fix: give each item one receiver, the code task (T348, the phase 10 code tasks, T444), or record that a phase's opening text task may precede its code within the phase.

**R2-8 (minor). The held-row guard checks that the task exists, not that it fits** (N7).
Fix: also require that the named task's What contains "held back from phase 0". Every receiver written by `3db944f42` already says so.

**R2-9 (for a ruling). Phase 1 to 3 text is ahead of the code at the head.**
- Part III: §8.3 (an instance with a value input is named), §8.3.2 and §8.3.5 to §8.3.6 (`last_accepted`).
- Part IV: §14.2.3 (the tangent rule, `E0459`), §14.7.2a, §14.8.1, §14.14.12 and §14.15 (`last_accepted`, which no source or `std` file declares).
- Part I: §1.2.3 lengths, §1.5.12 and §3.9.5.
- Part VI: rule 5 (named `let`s).
- The ABI: `LAST_ACCEPTED`.

design.md line 622 sanctions this ("phase 0 itself lands … the sections of phases 1 to 3"; `main` is consistent at the merge point after phase 3). Line 85 ("by more than the phase in progress") and ruling 1 ("never ahead") do not. Round 1 did not raise it, and the fix did not create it.
Fix: the orchestrator confirms the phases 1 to 3 exception and amends line 85 to name it, or holds this text back to its phase tasks as well.

## Round 3

**Verifier**: Opus, independent; it wrote none of phase 0, of its fix or of the round 2 fix.
**Head verified**: `a798b4620` on `sc-0-fix` (the fixes `6c10bccb4`, `1698f82d6`, `c8d2339ba`, `1ff891a76`, `2d8755661`, `61caddf9c`, `0dac5ee9f`, `cf05fe3d3`, `a798b4620` after `8faf04938`), in a detached worktree; base `c4cb78069`.
**Rule applied**: the spec is never ahead of the code, in any phase; held text is restored to `c4cb78069` and named by the one task that changes the code; nothing of the reviewed amendment is lost, and each section has exactly one receiving task. Amendment A4 (in draft) is not judged.

**Verdict: FAIL.** R2-1 to R2-7 and R2-9 are closed as written, the targets are green and the count of GAPS §10 is exact. Three findings block the phase: the SM-02 text is still ahead of the code (R3-1), about 45 draft sections have no receiving task (R3-2), and the R2-8 guard still passes the exact mutation that motivated it (R3-3).

### Runs

`CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify0c`, one at a time, each in `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | exit 0, 0 `warning`/`error` lines |
| `piperine-repository-guards`, every target, `--no-fail-fast` | all green: lib 93, repoint 0, authoring 2, boundaries 27, documentation 29, naming 5, ownership 5, proof_ledger 4, structure 5, suite 41, worklists 9 |
| `piperine-language --test spec_structure` / `msl` / `std` / `refusals` / `pom` | ok, 38 / 120 / 93 / 10 / 300 |
| `piperine run` of a scratch design, `let y = limit(v(p, n), ..); i(p, n) +> y; i(q, n) +> y * y;` (`op`) | runs, `Bench.b = -1.0e3` |
| the same with the second read `ddx(y * y, v(p, n))` | **`P0004`**: "limit site 0 is used by 2 expressions, once is allowed" (R3-1) |
| an independent count of the error tables (every table row whose first cell is `` `Ennnn` ``) and of the non-comment spellings in `crates/*/src` | 190 codes, the same set as at `c4cb78069`; 9 not raised, equal to the 9 rows of `code_owners.tsv` |
| a walk of the `Depends on` graph of `tasks.md` | `T154 → T152 → T144 → T143 → T132 → T131 → T127 → T119` |
| `validate_tasks.py` | 0 errors, 0 warnings |

### Mutations of the held-row guard (R2-8)

Each was applied, `spec_structure text01_ac1` run, and the file restored; the tree was clean after the last.

| # | Mutation | Result |
| --- | --- | --- |
| H1 | held cell `T348` set to `T347` (exists, its What does not say "held back") | FAIL, "the What of T347 does not say …" (bites) |
| H2 | "held back from phase 0" deleted from the What of T348 | FAIL (bites) |
| H3 | held cell `T94` set to `T99999` | FAIL, "names no task" (bites) |
| H4 | the phrase moved to the Where line of T347, cell `T347` | FAIL (bites: the What alone is read) |
| H5 | held cell `T348` set to `T85`, another receiver | **passes** |
| H6 | held cell `T348` set to `T335`, round 2's N7 | **passes**: T335's What now reads "None of Part VIII lands here: … held back from phase 0" (R3-3) |

### The judgement calls and the arguments

- **§13 rule 11 and §14.6 to T205: sound.** Their codes are raised today (`types/carrier/event.rs:169` raises `E0442`, `elaboration/analog/delays.rs:44` raises `E0452`), and what the drafts add is the stage wording (T1 rows 14 and 15, "reached through a function, a `let` or a value input"), which is POS-03, phase 5, and falls under ruling 2. Two loose ends, both minor: T205's What names §13 rule 11 and §14.6 twice (once in the old sentence, once in the sentence `a798b4620` appended), and design.md's phase 0 row still lists "§14.6 and §13 rule 11 (value forms in an event argument)" among the phases 1 to 3 text, with no receiver in its list.
- **"Sections covered by existing later-phase text tasks get no new receiver": unsound as applied.** Each later text task enumerates its sections after "the sections phase N implements:", and the design's "Spec amendment plan" lists the same. About 45 draft sections are in no enumeration (R3-2). For them, no task names a receiver.
- **The cycle argument: sound.** T154 reaches T119 through the path above, so T119 cannot depend on T154. Moving the row to T154 is right. But T119 now says "§3.7.8 (without the ranks and the `E0164` row, which land with T154)", and T154's What names the row, row 28 and G.67, not the ranks of §3.7.8. As a result, the ranks have no receiver (part of R3-2).
- **GAPS §10 "9 of 190": exact.** Both figures match the guard's counting rule, and the code set is unchanged from `c4cb78069`. Round 2's "195" was wrong: it trusted the stale 193/194 baseline.

### The sweep of `c4cb78069..HEAD -- docs/`

The sweep covered 20 files, +240/−183. Each change was checked against the code, or against the round 1 and round 2 checks of the same passage when those still hold.

Restored to `c4cb78069`, as ruled:
- Part III §8.3 (instance with a value input) and §8.3.5 to §8.3.6 (`last_accepted`).
- Part IV §14.2.3, §14.8.1, §14.14.12, §14.15 and the `E0459` row.
- Part I §1.2.3, §1.5.12, §3.9.5, §3.1.9, §3.6.4 and the `E0164` row.
- Part VI rule 5 and rules 2, 4, 14 and 15 of §19.
- G.38, G.67 and G.68.
- Appendix C.2.3.
- ABI Annexes C and D, §2.5, §6.1, §7.1, §7.5, §9.2 and Part I.

The remaining changes are backed by code:
- the parser's `E0142` and `E0101` for `await`;
- `E0353` (`types/module/result.rs:155`);
- `TEMPERATURE_GIVEN` and the first-field encoding (`circuit/bind.rs`);
- the C.1 rows held by the named parity tests, which exist (`source_behavior/switch.rs:148`, `source_execution/landings.rs:96`).

The one exception is R3-1.

### Findings of round 3

**R3-1 (major). The SM-02 text is ahead of the code.** These passages landed in phase 0 and stay landed at the head:
- §8.3.2's added sentence ("a named value: the placer may read it any number of times and every read is the same value");
- §14.7.2a (new: "one limiting site whatever the number of reads, and `ddx` of an expression that reads it is `ddx` with `limit` transparent");
- §14.7.5's added clause;
- the C.1 row "`let` and value inputs" ("… read any number of times with the same value; fused or not by the plan"), which lost its "gap (G.6)".

Their code is SM-02, phase 1: T48 removes the check at `model/check/code.rs:221`, and T49 binds the result once. My run shows the check still fires: a `limit` result read once plainly and once under `ddx` is `P0004`, "limit site 0 is used by 2 expressions, once is allowed". T26 and T27 even name the code tasks ("SM-02, whose code is T48 and T49"). T49 already holds back §0.5 row 7 for this same claim. Round 2 listed §8.3.2 and §14.7.2a under R2-9, and the fix restored the rest of R2-9 but not these.
Fix:
1. Restore all four passages to their `c4cb78069` text. The C.1 paragraph "The six rows that said gap (G.6)" then counts five.
2. Name the receivers: T48 for §14.7.2a and the §14.7.5 clause; T49 for the §8.3.2 sentence and the C.1 row. Each What says "held back from phase 0".
3. Add the held rows (`SM-02 … T48`, `SM-02 … T49`) to `text_decisions.tsv`.
4. Rewrite the Whats of T26, T27 and T34 to match.

**R3-2 (major for the plan). Draft sections that no task receives.** I checked 195 draft entries:
- every bold-headed section of Parts I to IV (169);
- the 14 entries of Part VII;
- the 12 entries of the ABI draft.

For each, I searched every non-drafting What of `tasks.md`, ranges expanded, and read the zero hits by hand. Entries marked "unchanged" or that only restate were left out. **About 45 of the 195 have no receiving task.** None of them is in the design's "Spec amendment plan" either:
- **Part I (18).** §1 rule 11, §1.2.8, §1.2.15, §1.3.10, §1.5.6, §1.5.10, §1.5.15, §1.5.24, §1.5.26, §1.5.27, §3.4.8 and §3.7.10 are NAME-*, phase 4, absent from T119. §1.2.10, §1.4.8, §3 rule 12, §3.1.1, §3.9.2 and §3.9.7 are EVAL/ELAB, phase 6, absent from T232. Add to these the ranks of §3.7.8, which T119 sends to T154 and T154 does not take. §1.1.5 and §1.1.9 are covered only if "§1.1 resolution" means them.
- **Part II (11).**
  - §4 rule 13 and §6 rule 5 are the statements of exceptions 2 and 9. They are EXC-01, phase 0, but T25 landed only the §7 production, and T392 only guards them.
  - §5.1.7, §5.3.1, §5.3.2 and §6 rules 1, 10 and 11 are NAME-04/05, phase 4, absent from T120.
  - §5.1.8 (CHK-01, phase 8) is absent from T330.
  - §5.3.8 (EX-S-55) has no phase.
  - §7 rule 13 (ELAB-07, phase 6) is absent from T233.
- **Part III (5).** §8.1.18 (CALL-01/05), §8.1.21 (POS-01/02, phase 5), §8.3.3 (CALL-03, phase 7), §8.6.1 and §8.6.14 (CALL-05, phase 7). T308 lists "§8.6.2 to §8.6.11".
- **Part IV (5).** §13 rule 5 (the guard sentence), §13 rule 10 (`cross`/`at` intrinsic, `E0443` retired; T235 holds only the row), §13 rule 12, §13 rule 21 (`cross` tolerances; T205 names only "the `cross` tolerance row") and §14.2.2 (NAME-03, phase 4).
- **Part VII (5).** Entry 1 (§22 preamble rules 3, 4, 7, the tables), Entry 2 (the Index), Entry 11 (§22.7 traits), Entry 12 (§22.8 preamble and §22.8.1 declarations, except `last_accepted`, which T97 takes) and Entry 14 (§22.11 `Option`). T123 takes only `:2518`.
- **ABI (1).** Entry 6 (§7.2, CD-114) is not landed: its text cites V1 to V4, and V4 is CD-24's. No task names it, and `amendment/abi.md`'s "Lands in" line skips Entries 6 and 8. design.md lines 557 and 628 still say phase 0 lands CD-114.

Two items have **two** receivers:
- The `E0459` row: T85 (phase 2) and T235 (phase 6, "rows `E0441`, `E0443`, `E0459`"; design line 631 also lists it).
- G1 and G2: T333 (phase 8) and T442 (phase 11).

Fix:
1. Append each section above to the What of the text task of its requirement's phase:
   - T119, T120 and T122, plus T126 or T123 for Part VII's phase 4 entries;
   - T232 and T233 for phase 6;
   - T204 for §8.1.21;
   - T308 for §8.3.3, §8.6.1 and §8.6.14;
   - T330 for §5.1.8;
   - T154 for the ranks of §3.7.8.
2. Name a receiver for the EXC-01 statements, ideally the code task of each exception (T164 for exception 2). Do the same for §5.3.8.
3. Give ABI Entry 6 to T409 and correct design lines 557 and 628.
4. Delete `E0459` from T235 and from design line 631.
5. Keep G1 and G2 in one of T333 and T442.
6. Mirror the phase of each entry in the draft headers, or in the design's amendment plan, so the plan has one list.

**R3-3 (minor, but R2-8 is not closed in effect). The held-row guard accepts any task whose What contains the phrase.** H5 and H6 pass. H6 is round 2's N7 itself: T335, T397 and T441 now say "None … lands here … held back from phase 0", so they satisfy the check while landing nothing.
Fix: require that the What contains "Lands" and also names the row's evidence: its code (`E0802`) or its draft file (`amendment/<file>`). Write each receiver's What to do so (T348 already names its draft; T85 names `E0459`). Alternatively, reject a What that begins "None of". H5 and H6 must then fail.

**R3-4 (minor). Leftovers of the fix.**
- T166 has its `**Where**` line twice (`c8d2339ba`).
- The "Lands in" lines of four drafts still state the old plan:
  - `amendment/part_iii_structure.md` (phase 0 for "the sections of phases 1 to 3");
  - `amendment/part_vi_io.md` ("rules 2, 4 and 15 land in phase 0");
  - `amendment/appendix_g_scope.md` ("G.67, G.68 … in phase 0"; "G.38 per item in phase 11 (T441, T444)");
  - `amendment/appendix_c_implementation.md` ("C.2.3 per item in phase 11 (T441, T444)").
- The draft of Part IV still says §14.6 lands with phases 1 to 3.

Fix: delete the duplicate line, and rewrite those headers as `amendment/abi.md`'s was.

**Process note.** I stopped a wait loop of mine (a `pgrep -f` whose pattern was on its own command line) after it was moved to the background. It touched nothing.

### Closed

| Finding | Closed by | Judgement |
| --- | --- | --- |
| R2-1 | `6c10bccb4` | closed: no `E0164` row in Part I, none in `code_owners.tsv` or GAPS §10; T154 lands the row with the code; the held row `NAME-06 … T154` guards it. T119 drops it (cycle argument sound); the ranks of §3.7.8 lost their receiver (R3-2) |
| R2-2 | `1698f82d6` | closed: §3.2.12 says `E0142` (§3.2.4); the `E0145` row equals `c4cb78069`; the draft agrees |
| R2-3 | `c8d2339ba` | closed: T166 lands §3.1.9 and the retirement; T158 claims nothing; T121 waits for T166 (T166 reaches T121, no order risk). Duplicate `Where` (R3-4) |
| R2-4 | `2d8755661` | closed: the Whats of T24, T26, T27, T29, T35, T36, T40, T41, T42 say what landed and name each held item's receiver; T442 and T444 agree |
| R2-5 | `0dac5ee9f` | closed: "9 of 190" is exact by an independent count |
| R2-6 | `1ff891a76` | closed: `await` in §1 rule 2 and the `E0101` row |
| R2-7 | `2d8755661` | closed for the items it named: rule 15 to T366 alone, `E0802` to T348, the ABI to T398/T409/T410/T412, C.2.3 and G.38 per item to T444; T335, T397, T441 hold nothing. New double receivers found elsewhere (R3-2) |
| R2-8 | `61caddf9c` | **not closed in effect**: H1 to H4 bite, H5 and H6 pass (R3-3) |
| R2-9 | `2d8755661` | closed for the passages restored (Parts I, III, IV, VI, ABI and the 15 held rows); design lines 85 and 622 agree. The SM-02 passages remain (R3-1) |

## Round 4

**Verifier**: Opus, independent; it wrote none of phase 0, of its fixes or of lane X's code.
**Head verified**: `b8e38b14b` on `sc-0-fix` (the fixes `3b502aaa1`, `116982349`, `eee143b33`, `585f93ac5`, `44d8d70bd`, `da0fb0034`, `a70481671`, `b8e38b14b` after `2a0ec60f6`), in a detached worktree; base `c4cb78069`. Phase 1a's code (`48733608a`, T48 to T55) is judged by its own verifier; here only as the backing of phase-0 text.

**Verdict: PASS.** R3-1 to R3-4 are closed. Nothing in `docs/` is ahead of the code at the head: every doubtful passage was run. The targets are green and the build has 0 warnings. Four minor findings remain (R4-1 to R4-4). None puts text ahead of the code or loses a section. They are bookkeeping of the plan, to fold into the next commit that touches `tasks.md` or the guard.

### Runs

`CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify0d`, one at a time, each in `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | exit 0, 0 `warning`/`error` lines |
| `piperine-repository-guards`, every target, `--no-fail-fast` | all green: lib 93, repoint 0, authoring 2, boundaries 27, documentation 29, naming 5, ownership 5, proof_ledger 4, structure 5, suite 41, worklists 9 |
| `piperine-language --test spec_structure` / `msl` / `std` / `refusals` / `pom` | ok, 38 / 120 / 93 / 10 / 300 |
| `validate_tasks.py` | 0 errors, 0 warnings |
| scratch `sm02.msl`, `op`: `let y = limit(v(p, n), \|new, old\| new); i(p, n) +> y; i(p, n) +> ddx(y * y, v(p, n));` at 1 V | runs, `i(Bench.s) = -3` (= 1 + 2): no `P0004` (round 3's run gave it) |
| scratch `result.msl`: a user module `Scale(x: f64) -> f64` placed once, its result read by two contributions | runs, `-6` (= 2 + 4) |
| scratch `result2.msl`: a module whose result is a `limit`, read plainly and under `ddx` | runs, `-3` |
| scratch `exc2_ok.msl`: a port of a user nature `Elec2` (quantities `Voltage`, `Current`) on an `Electrical` node | runs, `-1e-3` |
| the same with the potential renamed `Volts` | `E0251`, "a node of another nature" |
| a `Bit<bool>` signal on an `in` port of a user `Bit2<bool>` / of `Bit<u8>` / of `Bit` | `E0251` / `E0251` / ok |
| `m.inflow()` on an internal node / `p.inflow()` on a port | `E0243` / no diagnostic |

### R3-1 to R3-4

- **R3-1.** Lane X's merge (`3b502aaa1`) brings T48 to T50. My runs above show that §8.3.2 and §14.7.2a are now backed by code. The two passages that remain ahead are restored to `c4cb78069` (`116982349`):
  - §14.7.5's reaction clause, held to T274;
  - the C.1.2 row of `let` and value inputs, held to T56.

  Both have held rows. The paragraph counts "Five of the six". `48733608a` narrows the bound site to `ddx` values. That fits §14.7.2a: there is one site, and noise and delay read the argument at a solution, as §14.7.4 says. The fix took another route than round 3's (held rows to T48 and T49), and it is sound because the code landed first.
- **R3-2.** `compat/draft-receivers.md` has 538 rows, and the per-draft counts match its header. A script (kept outside the repo) found:
  - no duplicate (draft, section) row and no empty receiver;
  - every named task exists;
  - every multi-task cell is a split whose parts are qualified ("T123; T332 (`SFix`, `UFix`); T97 (`last_accepted`)").

  I read 72 rows by hand against the What of their receiver: every row whose section the script did not find literally in that What. I also read about 15 "landed" rows against `docs/`, so about 87 rows were spot-checked across all 17 drafts. A reverse pass (each What against the table) found one disagreement (R4-1). The R3-2 items are all placed: the 45 sections, ABI Entry 6 (T409; design lines 557, 628 and 631 agree), `E0459` (T85 alone), and G1/G2 (T333 alone).
- **R3-3.** H5 and H6 now fail (below).
- **R3-4.** T166 has one `**Where**`. The "Lands in" lines of Parts III, IV and VI and of Appendices C and G name each receiver and point at the table. The ABI draft names Entries 6 and 8.

### The sweep of `c4cb78069..HEAD -- docs/`

Since round 3's head (`a798b4620`), `docs/` changed in four files. `GAPS.md` drops L102, which is phase 1a's T55 and judged by its verifier.
- `appendix_c_implementation.md`: the C.1.2 row restored, "Five of the six" (R3-1; see R4-3).
- `part_iv_behavior.md`: §14.7.5 restored to `c4cb78069`.
- `part_ii_carriers.md`: the statements of exceptions 2 (§4 rule 13) and 9 (§6 rule 5). Both were run (table above). `NatureRules::compatible` (`types/analog/nature_rules.rs:52`) connects by identity, or by potential and flow quantity names. `types/analog/analog.rs:49` raises `E0243`. The numbering matches design.md's list "Exceptions that remain (13)".
- `part_iii_structure.md`: §8.5.2 cites §22.2.2, where `multiplicity` is (`part_vii_stdlib.md:666`).

The rest of the range equals what round 3 swept, and its checks still hold. §0.5 row 7 equals `c4cb78069`.

### Mutations of the held-row guard

Each mutation was applied, the `spec_structure` binary was run with `text01_ac1`, and the file was restored. The tree was clean after the last.

| # | Mutation | Result |
| --- | --- | --- |
| H5 | CD-105's held cell `T348` set to `T85` | FAIL, "names neither a code of the row's sentence nor its draft" (bites) |
| H6 | the same set to `T335` | FAIL, "says it lands none of the text" (bites) |
| H10 | "Lands" removed from T274's What | FAIL (bites) |
| H11 | the draft name removed from T56's What (its row has no code) | FAIL (bites) |
| H12 | T274's What opens "None of" | FAIL (bites) |
| H13 | the held §14.7.5 clause written into Part IV | FAIL, "states … before T274" (bites) |
| H7 | SM-16's cell `T84` set to `T94` (both name `amendment/appendix_h_library.md`) | **passes** (R4-4) |
| H8 | SM-01's cell `T59` set to `T60` (same page) | **passes** (R4-4) |
| H9 | SM-05's cell `T94` set to `T106` (same page) | **passes** (R4-4) |

### The moves

| Item | Judgement |
| --- | --- |
| §0.5 row 7 to T234 | sound: T49 hands it over (its "every read in one context" is a body `let`, P5.4, phase 6); T234 lands it with the glossary row "named value"; `index.md` row 7 equals `c4cb78069` |
| D3 to T124 | sound: T124 names the D3 row and the draft; `gnd` as a contextual keyword is phase 4 |
| D9 to T361 | sound: T361 names it (attribute docs, CD-43, phase 9) |
| G.73's Where and D13 to T206 | sound: both cite B.2.3, which T206 writes |
| G.72's `Logic<N>`/`Resolve` sentence to T120 | sound: T120 names it; G.72's status Closed stays landed |
| T35's What | names all five hand-overs |

### Findings of round 4

**R4-1 (minor). `E0457` of Part IV's table has two receivers.**
- The table gives "§14 Errors row E0457" (line 241) and "§6 Errors (E0243, E0457)" (line 133) to T120.
- T120's What names neither code.
- T122's What lands "the row `E0457` of §14 rule 1, which Part IV's table holds".

Fix: set line 241 to T122. Mark line 133 "landed (no change)": the Part II draft keeps `E0243` as written and points `E0457` at Part IV's table. Otherwise name the row in T120 and drop it from T122.

**R4-2 (minor). Two `last_accepted` rows have no receiver in a What.**
- The table gives T97 the `last_accepted` row of Part VII Entry 1 (the tables of sources and of the engine) and of Entry 2 (the Index).
- T123's What excludes both and defers them to T97.
- T97's What names only §22.8's listing and §22.8.5.

Fix: add both rows to T97's What.

**R4-3 (minor). C.1.2's paragraph names four tests for five rows.** "Five of the six rows … run, and each is held by a test:" lists the resolved drives, the switch branch, the landing and integer ticks. The `limit` row with a user `f` is the fifth. It runs (`std/analog.msl:34` `limexp` uses a closure `f`; the diode twins run it) but is not named. This was in the paragraph at round 3 too.

Fix: name its test, for example a diode twin of `piperine-parity` that reaches `limexp`.

**R4-4 (minor). The held-row guard does not tell two receivers of one draft apart.** H7 to H9 pass: a held cell moved to another receiver that names the same `amendment/<page>` is accepted. The fix met R3-3 as round 3 wrote it, so this is a residual, not a regression.

Fix (optional): also require the What to name the row's section label (§n.m, `H.n`, `C.n`) or a code of the row. Or record that same-draft swaps are outside the guard.

### Closed

| Finding | Closed by | Judgement |
| --- | --- | --- |
| R3-1 | `3b502aaa1` (T48 to T50) + `116982349` | closed: §8.3.2 and §14.7.2a are backed by the code (scratch runs, no `P0004`); §14.7.5's clause and the C.1.2 row are restored to `c4cb78069` and held to T274 and T56 with held rows; T26, T27, T34 and design line 557 agree |
| R3-2 | `44d8d70bd` | closed: one table of 538 rows, no duplicate or empty row, every task exists; about 87 rows spot-checked; ABI Entry 6 to T409, `E0459` to T85 alone, G1/G2 to T333 alone, the EXC-01 statements landed and true of today's code. One table/What disagreement remains (R4-1), and two rows are missing from T97's What (R4-2) |
| R3-3 | `eee143b33` | closed: H5 and H6 fail, as do H10 to H13; same-draft swaps pass (R4-4) |
| R3-4 | `da0fb0034` | closed: one `Where` in T166; the five drafts' "Lands in" lines name their receivers; the Part IV draft gives §14.6's stage to T205 |
