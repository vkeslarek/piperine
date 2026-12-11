# T21: Review of the amendment

**Reviewer**: lane `p0b-review`. It wrote none of the drafts.
**Read**: the 18 drafts of this folder as one text, against `spec.md` (the requirements) and `design.md` (P1 to P5, T1 to T3, the code map,
the thirteen exceptions, the eleven grammar items, the fourteen definitions, D-1 to D-19). It also read `/var/tmp/spec-closure/0b-open-points.md`.
**Rule checked**: every statement is made once, in the file the amendment plan names, and no two drafts disagree.
**Result**: 41 findings, each closed by the edit named below, none open. Each ruling on the open points (section 2) is recorded with
the draft edit that applies it.

Every count was checked. P1 to P5 have 52 statements; T1 has 24 rows (the design's 23 plus the D-3 row 17); T2 has 7 rows. There are 13
exceptions, 11 grammar items and 14 definitions. The ten new codes (`E0106`, `E0164`, `E0189`, `E0231`, `E0444`, `E0459`, `E0607`,
`W0101`, `W0301`, `W0501`) each have one owning row. D-1 to D-19 are each stated in the drafts the plan names.

## 1. Findings

| # | Draft | Finding | Edit that closed it |
|---|---|---|---|
| 1 | principles (code map) | The `E0803` row said "not touched", but D-15 and §23.1 rule 7 raise it for a `set` of an elaboration-value param | The row reads: gains that `set` (D-15); a run-time `set` of a structural param stays L61 |
| 2 | part_i §1.4.7 | The approval note was "moved to the history Appendix I", but `docs/spec` Appendix I is the SPICE library and has no history | The note stays under the rule, as written (ruling R-3) |
| 3 | part_ii §5.2.3 | The order for a top `in` port put the host's value first. T2 row 4, §23.1 rule 9 and D-11 put `= value` first | §5.2.3 now cites §23.1 rule 9 and states no order of its own |
| 4 | part_ii §5.2 errors | The `E0338` row was drafted again, but Part III owns it, unchanged | Replaced by a pointer to Part III's row |
| 5 | part_ii §5.2.3 | `W0301` was stated in both §5.2.3 and §8.1.7 | §5.2.3 cites §8.1.7; the row text is in Part III alone |
| 6 | part_ii errors | The new set of `E0457` was written in Part II, but Part IV owns the row | Keyed "§14 rule 1 (`E0457`)", with a pointer to Part IV |
| 7 | part_iv §13 rule 2 | It cited §3.1.7 for the method lookup; the lookup is §3.7.8 | It cites §3.7.8 |
| 8 | principles T1, appendix_b B.2.1, part_iv §14.14 | Today's §14.14.2 bounds convolve's `reltol`/`abstol` at `analysis` with no code. The drafts did not put them in T1, and the §14 table and signature disagreed | T1 row 19 gains `reltol`, `abstol` (still 24 rows). §14.14.2 cites T1 row 19 and is `E0458`. Both arguments in the signature carry `#[stage(analysis)]`. The `E0458` row and the code map are updated |
| 9 | index | SC-28, SC-29 and SC-30 edit §23/C.2, §16.3 and §14.4.6, which other drafts own | Moved to part_viii (entry 8) + appendix_c, part_v §16.3, and part_iv §14.4.6. The index keeps a pointer. The landing task of `index.md` in tasks.md no longer lists them (direct edit) |
| 10 | index + part_v | §0.5 row 11 was drafted twice in two wordings. Part V's wording added the operating point's rounds | One text in index.md (solve once, microsteps, change read by the following step, only the operating point solves again in rounds). part_v points to it |
| 11 | part_v §17 errors, part_iv §14 errors | `E0444` (owned by Part IV §13) appeared as an unkeyed row in two tables. Part IV's §14 table had an unkeyed `E0350` row (owned by §8.3) | Rows keyed "§13 rule 21 (`E0444`)" and "§8.3 (`E0350`)" (index §0.2 rule) |
| 12 | part_vi §19 | The warning table wrote the three warnings as rows of their own; Parts I and V had no row | §19 keys them by §1.4.5, §8.1.7 and §17.3. Part I gains a `W0101` row and Part V a `W0501` row; Part III keeps `W0301` |
| 13 | part_iii §8.2.12 | It restated the listing rules of named `let`s that §21 rule 5 (Part VI) owns | Reduced to a citation of §21 rule 5 |
| 14 | part_iii §8.2 | It restated the spelling of an anonymous placement that §21 rule 3 owns | Reduced to a citation of §21 rule 3 |
| 15 | part_iii §8.1.19 | "the code of Part VIII's table" | Names `E0803` and §23.1 rule 7 |
| 16 | part_viii entry 6 | It allowed a scheduled write of a composite leaf, which CD-105 refuses with `E0806` | "before the run; a scheduled write of a leaf is refused with `E0806`" |
| 17 | part_iv §13 rule 21, part_v notes | "The values are read once, when the instance is bound" and Part V's "re-elaboration" note made `cross`'s tolerances stale under a host `set`, unlike every other `param` value | They follow the param as any `param` value does. The Part V note is reworded |
| 18 | abi §6.1.2 rule 2 | It said `None` exactly when `EQUILIBRIUM` is 1, but `is_static()` is false in an `ac`/`noise`/`sens` sweep, so `Some` would be read outside a transient | `Some` exactly when `ANALYSIS_TRANSIENT` is true and `EQUILIBRIUM` is 0; `None` otherwise |
| 19 | tasks T98 (gen p02) | "a presence flag per instance" contradicted ABI §6.1.2 ("the solver keeps no flag") | One `f64` slot per instance; `None` read from the two session nets |
| 20 | principles P4.3, §T, appendix_b B.2 | B.2 was called a "derived, non-normative print" of a table that has no home in `docs/spec` (principles.md does not land) | T1 **is** Appendix B.2.1, normative; `POSITIONS` is the same table as Rust data, held to it by a guard (ruling R-6) |
| 21 | part_i §3 class table | It linked `principles.md` for T1 | Links B.2.1 |
| 22 | part_vii entry 10 | `parse_table`/`parse_hex` written `pub const extern "intrinsic" fn`, but `const fn` leaves the language (`E0900`) | `const` dropped |
| 23 | part_vii entry 14, index row, H.4 | `unwrap` stayed `extern "intrinsic"`, against P1.18 and NAME-13 ("H.4 is MSL") | Ruling R-1: `std::core::panic` declared; `unwrap` written in MSL; index row; §1 rule 11 sentence; P1.18 note |
| 24 | part_i §1.5.11, part_vii entry 13, H.6 | An integer range "also finds the methods of the iterator it is", a lookup rule of its own | Ruling R-2: `Range<T>` implements `IntoIterator<T>`, and an inherent `impl` in std forwards in MSL |
| 25 | part_vii §22.7 | `Reversible<T>` is used by H.7 and H.8 but was not declared | Declared in §22.7 and added to the index row |
| 26 | index §0.2, appendix_g | §0.2 listed the retired codes inline, incompletely (no `E0102`, `E0906`, `E0908`), a second list beside G | §0.2 points to G. G gains one sentence listing this amendment's nine retirements and its new codes |
| 27 | appendix_g, part_iv §14.3 | "Radians, as in VAMS 4.5.13" was carried as LRM 2.4 §4.5.13, which is `limexp`; AC stimulus is §4.6.3. The other eleven citations were checked against the manual's contents and are right | G's row reads §4.6.3, and G's note says the twelve were checked |
| 28 | part_iv §14.6 | It kept "VAMS 4.5.7" as "(unchanged)", unlike G | It reads "Verilog-AMS LRM 2.4 §4.5.7", as G says |
| 29 | appendix_g note | It claimed the Part IV and VII drafts carry the same twelve lines (they do not) | The edits are stated in G once and applied by the landing tasks |
| 30 | galleries E.1, part_iii §8.1.7 | Dff's header reads a body param (`= reset`) and was marked open | Ruling R-8: legal. §8.1.7 states that an initial value reads the module's params as the `where` does. The open note goes |
| 31 | galleries F.3, part_iii §8.4 | The Dram1T1C `analog` block was to be written in F.3 and again in §8.4 | Written once, in F.3. §8.4 gains one sentence citing it |
| 32 | tasks T443 | Appendix I is generated by `AppendixI::render` (`crates/piperine-language/tests/std/spice.rs`), which the landing task did not name | The task changes the renderer, regenerates with `PIPERINE_WRITE_APPENDIX_I=1`, and keeps `appendix_i_is_fresh` passing (direct edit to tasks.md) |
| 33 | appendix_c C.2 and C.2.1 | The finding claimed `max_step` is no run key. It is one: it is in `RUN_KEYS` of `piperine-api` (`request.rs`), read by the request rules and parsed by the run table. `ttol`/`dt_min` are missing from the list (they arrive in phase 10) | The list follows §23's run keys and names `max_step` among them; the max-step row says "the run key is `max_step`" (the verifier of phase 0, V-3e, corrected R-18) |
| 34 | appendix_c | C.2.4 stood before C.2.3 | Moved after C.2.3 |
| 35 | abi | The CD-116 line of Annex F was "not identified" | Checked every Annex F name against `piperine-abi`: the `Pod` row names `PlainData`/`plain_data_*`, which do not exist; it reads `PlainOldData` with `from_bytes`, `from_bytes_mut`, `as_bytes` |
| 36 | part_vii §22.8 | `ddt`'s `abstol` and `delay`'s `max` carried `#[stage(analysis)]`, which neither T1 nor today's spec states (T1 row 20 admits `continuous`) | Attributes removed. The note states which arguments carry an attribute, by T1 row |
| 37 | part_vii §22.8 rule 2, rule 3, intro | Rule 2 restated §13 rules 1, 2 and 9. Rule 3 used "event position", a term that leaves the spec. The intro said the namespaces `solve`, `analog`, `structure` "go", against rule 7 | Rule 2 cites §13. Rule 3: a value of type `Event` stands wherever its type may. The namespaces stay as names with no meaning |
| 38 | part_vii §22.8.5 | It restated the rules of `last_accepted` that §14.15 owns, and lacked the jump-solve reading | Reduced to a pointer to §14.15. Part IV gains §14.15.10 (a jump solve reads what its point's step reads) |
| 39 | principles exceptions 1, 6, 11; part_i | Exceptions 1, 6 and 11 named two sections or a section that does not state them. Exceptions 4 and 5 had no stating sentence in Part I | Each exception names the one section that states it. Part I's §3 and §3.2.11 state exceptions 4 and 5 |
| 40 | design, tasks (T4, POSITIONS), gen p00/p05 | T1 was counted as 23 rows | 24 rows, the D-3 row included. design.md lines 210/461 and tasks.md (direct edits) are changed, and gen/p00.py, p05.py match. The guard text of the POSITIONS task says 24. appendix_h's "sixteen surveyed methods" reads eighteen (10 integer + 8 float), matching T17's rows |
| 41 | abi, tasks T397 | The ABI draft had no "Lands in" line, and no task landed CD-116's Annex F row | abi.md gains "Lands in" (T40, T41, T42, T98, T285, T397). T397 (gen p10) names the Annex F row |

The validators still pass: `validate_spec.py spec.md` and `validate_tasks.py tasks.md` report 0 errors and 0 warnings after these edits.
spec.md needed no rebuild, because it cites no T1 count. tasks.md was edited directly, in six places (T4's count, the POSITIONS count,
T98, T397, T443, the index landing task). `/var/tmp/spec-closure/gen/` p00, p02, p05 and p10 hold the same text. p11 (T443) is not regenerated, so
a regeneration must carry the T443 sentence of row 32.

## 2. Rulings on the open points

### Rulings that change the drafts

- **R-1, `Option::unwrap`.** The condition holds: the language has a panic (§1 rule 11). The ruling follows the types-and-capabilities
  principle:
  - `std::core` declares `pub extern "intrinsic" fn panic<T>(msg: str) -> T` (Part VII §22.8.1, index row, prelude).
  - `unwrap` is MSL: `match self { Some(v) => v, None => panic("unwrap on None") }`.
  - H.4 is then MSL in full (NAME-13 AC 1, P1.18), with no new exception. `panic` is an ordinary intrinsic function, like `include_str`.
- **R-2, `Range<T>`.** It has no `Repr`, so it is an elaboration value, even in a `let`.
  - It implements `IntoIterator<T>` and `Reversible<T>`.
  - The `Iterator<T>` methods of an integer range come from an inherent `impl` in std that forwards in MSL, not from a lookup rule of its own.
  - Edited: §1.5.11, Part VII entry 13, H.6.
- **R-3, §1.4.7.** The approval note stays in place (finding 2).
- **R-4, `const fn`.** It is `E0900` with its own B.3.6 message, never an ignored modifier. Part VII's two `const extern` declarations
  lose `const` (finding 22).
- **R-5, convolve and stage attributes.** convolve `reltol`/`abstol` are in T1 row 19 and use `E0458` (finding 8). `ddt` `abstol` and `delay`
  `max` carry no stage (finding 36). Lane 3's cross-check with §14 is done.
- **R-6, the home of T1.** It is Appendix B.2.1, normative (finding 20).
- **R-7, the tolerances of `cross`.** They follow their param as any `param` does (finding 17).
- **R-8, `Dff`.** Its header reading a body param is legal (finding 30).
- **R-9, Dram1T1C.** The block is written once, in F.3 (finding 31).
- **R-10, `last_accepted`.** It is `None` outside a transient step or jump solve, read from `ANALYSIS_TRANSIENT` and `EQUILIBRIUM`, with
  no flag (findings 18, 19). Term kind 5 and no new aspect: accepted.
- **R-11, VAMS.** The twelve citations were checked against the 2.4.0 manual, and one is corrected (finding 27).
- **R-12, Annex F.** The CD-116 line is identified and corrected (finding 35).
- **R-13, SC-28 to SC-30.** Each is moved to the draft of the file it edits (finding 9).
- **R-14, W0301.** It is owned by §8.1.7. §5.2.3 cites it, and so does T2 (finding 5).
- **R-15, the E0338 row.** It is in Part III only (finding 4).
- **R-16, retired codes.** They are listed in Appendix G only (finding 26).
- **R-17, Appendix I.** Its generator is named in T443 (finding 32).
- **R-18, run keys.** Corrected by the phase 0 verifier (V-3e): `max_step` **is** a run key (finding 33 rested on a false premise); `ttol` and `dt_min` join the list in phase 10.
- **R-19, T1 count.** T1 has 24 rows everywhere (finding 40).

### Accepted as drafted

- Retiring `E0132` makes an associated `const` on a nature legal; deleting the Resolution sentence is accepted.
- A bundle param is refused at any value that binds it, a default included (`E0321`, P2.10 read literally).
- §8.6.2: "extern module" is an object-file module; `extern "intrinsic"` is not a target.
- §8.4.4 and §8.6.10: "connections only" goes with `E0361`, as G.53 records.
- `E0105` for a run-time index into a generated array (GEN-01 AC 3; P2.3).
- §8.1.19 lands in phase 0 with the T1 row 8 sections, and its D-15 sentence in phase 6. §8.1.21 lands in phase 5.
- §8.2.12 agrees with Part VI by citing §21 rule 5 (finding 13).
- SC-6 has six statements, and the draft's set is accepted.
- §15.1: the trace states `q <- d` reading the old value, as drafted.
- §0.5 rows 1, 7 and 10 stay in index.md. No other draft owns them.
- The SC and CD texts taken from `decisions.md` are accepted. They are the recorded decisions.
- The warning record fields `kind`/`code`/`msg` and `kind`/`target` are accepted.
- §8.3.6 lists `last_accepted` with no direct dependence. Part VII's `simparam` reads `f64?`. D-3 is "T1 row 17". `E0510` is raised at
  elaboration for a known value.
- D-15 uses `E0803` (the orchestrator's ruling). The code map now agrees (finding 1).
- CD-108's three cells are accepted.
- CD-24, 45, 79, 98, 99 and 101 are folded into ABI §2.5, §5.3, §7.1 and §10, and stay there. V4's count is 24.
- The CD-107 and SC-16 readings are accepted.
- D-11: rule 9's order (`= value`, host, `Default`, `E0187`) is confirmed. Part VIII's note reads so.
- SC-5's ten points as read are accepted.
- The defaults 2^24 steps, 1024 specialisations and depth 1024 are accepted. The CD-119 rows are taken from the code, except that `max_step` is a run key (finding 33, corrected).
- The six "gap (G.6)" statuses are removed: every test they name exists on main.
- `source_carriers` and the removal of `Stage::jump` are accepted.
- `zi_nd` claims no small-signal test (G.37). Nothing to add.
- The name `Reversible<T>` and `E0180` for `rev` on a non-reversible iterator are accepted.
- Float `%` in H.2 rule 11, the attribute table in A.1, the labels G1 and G2, B.2 note 3 in B.2.3, and `E0904`/`E0125` for `#[stage]` are
  all accepted.
- The ABI draft's CD folds stay in §10 (finding 41 adds the "Lands in").
