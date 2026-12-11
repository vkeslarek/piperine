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

---

# T464: Review of amendment A4's text

**Reviewer**: lane `p0e-review` (Opus). It wrote none of section 11 of `a4-devices-and-instances.md`.
**Read**: section 11 (entries 11.1 to 11.40) against `spec.md` (CALL-06, CALL-07, ELAB-12, ELAB-13, NAME-14 to NAME-16, SM-19 to
SM-22, INST-01), `design.md` ("Amendment A4", T1 to T3, the code map, the exceptions), `principles.md` and every other draft of this
folder; and, where an entry says how `docs/` will read, the sections of `docs/spec/` and `docs/abi/` it changes.
**Rule checked**: no entry contradicts a draft phase 0 reviewed; each "value input" the drafts still say is named by the A4 entry
that rewords it; the exception list reads twelve.
**Result**: 24 findings, each closed by the edit named below, none open. One ruling of the orchestrator is recorded (section 3).

## 1. Findings

| # | Draft | Finding | Edit that closed it |
|---|---|---|---|
| 1 | a4 11.38, spec CALL-07 AC 4 and A4.7, design, tasks T472, T313, C431 | The helper `rate<N: Continuous>` takes the name of `State`'s flow probe (`access: rate`, §22.2.1 rule 1), which ships today; both cannot stand in `std::analog` (T463's open note) | Ruling R-20: the helper is `potential_rate`. Renamed in spec.md (A4.7, CALL-07 AC 4), design.md, a4 sections 9.5, 9.7, 9.9, 10 and 11.38, T472, T313 and C431 (the test name and the check text). `principles.md` names no helper, so it needed no edit. 11.38's open note is replaced by the ruling |
| 2 | a4 11.38, 9.7; tasks T472 | `State` (`std/analog.msl`) is the fifth nature of `std`. No task rewrote it, the census of 9.7 counted four in one file, and 11.38 said it is "written by the same two lines". T474 refuses a nature with a body, so `std` would stop parsing | 11.38 gives `State` in full (`nature State;`, `Value`, `Rate`, two impls, `pos` and `rate` as bounded functions; rules 1 to 4 of §22.2.1 stand). The census reads 5 in 2 files (128 in total). T472's What writes `State` by capability and lands §22.2.1 |
| 3 | a4 11.25, principles T1 row 20 | Row 20 read "argument of an operand", but design.md T1 and the receiver row read "operand of a module with a result". An operand is the argument; "argument of an operand" names nothing | Both read "operand of a module with a result" |
| 4 | a4 11.16 (§14 rule 5) | The entry replaced the Part IV draft's rule 5. That dropped `last_accepted` (SM-18), the bound "at most `continuous` (T1 row 20; `E0450`)" and the P3.6 sentence | The rule is the Part IV draft's text, with "operands" and with the CALL-07 AC 4 sentence added |
| 5 | a4 11.16 (§14.8.1) | The entry restored today's "`name` is a string literal" and dropped the Part IV draft's sentences: any expression, `multiplicity()`, lowering through a function, and `name` as `#[stage(const)]` | The section is the Part IV draft's text, with "operand" |
| 6 | a4 11.8 (§8.3.7) | It claimed to be the Part III draft's text, but it dropped "(those whose type implements `Omittable`)" and the `Lift` clause (A3) | Both clauses restored |
| 7 | a4 11.8 (the instance paragraph); tasks T313 | It dropped "the path and the branch currents are kept whatever the plan fuses; never `E0801`" (SM-11 AC 2). Also, the row SM-11 of `text_decisions.tsv` pins "An instance with a value input is named like any other", which the new sentence removes | The clause is restored. 11.8 and T313's What say that T313 rewords the SM-11 row in its commit |
| 8 | a4 11.5 | "A top module has no result" is false: a module with a result named as the top is `E0811` | "A top module with no result takes no operand (`E0324`)", and `E0811` is said of an operator whose operands the host cannot drive |
| 9 | a4 11.9 | `analog for Scaled<F>` binds no `F`. A behavior block repeats its module's generics (grammar item 4), as 9.4 writes `analog<const V: usize, F>` | `analog<F> for Scaled<F>` |
| 10 | a4 11.10 | It cited §22.13 rule 14 for the waveform; rule 14 is the closure param (11.23) and the waveform is rule 15 (11.24) | It cites rule 15 |
| 11 | a4 11.11, receivers row 11 | §8.5.6 is new but was named in neither the heading nor the receiver row. `p.inflow()`, which 11.17 says the simulator scales, had no row in its table | The heading and the row name §8.5.6 (a free number). The table gains "`p.inflow()` at a port of the instance: the flow into one copy, the total over `M`" (the "`M` copies" reading of INST-01) |
| 12 | a4 11.20, part_vii entry 12 | The new rule was numbered 7, but the Part VII draft replaces §22.8's six rules with five. The draft's own pointer "rule 7" (the namespaces) names rule 2 | The new rule is 6; the Part VII draft's pointer reads rule 2 |
| 13 | a4 11.34 (rule 5, the `E0204` row) | `E0204` gained "not a const `f64`" and "a `UNITS` that is not a `str`". The design's code map, 9.2 rule 3 and T471 keep one case only, the `ABSTOL` that is not positive; a wrong type is the type error of any associated constant | Rule 5 and the row keep the one case |
| 14 | a4 11.34 | "The whole of §4" left out the Resolution on rules 6–10 and the Resolution on rule 11 without saying so. The second ("misuse surfaces when the generic is instantiated") contradicts the new rule 11 | Both are stated as deleted |
| 15 | part_ii §4 rule 11, receivers, tasks T120 | Phase 0 reviewed the Part II draft's rule 11, which states exception 10, `E0206` and the check per instantiation, and T120 still landed it in phase 4. A4 deleted all three, and the code would never hold that text, because T162 was removed | The Part II draft marks rule 11 as superseded and not landed (rule 13 is rewritten by 11.34). The receiver row reads "superseded … T475", T120's What drops §4 rule 11, and 11.34 says what it supersedes |
| 16 | spec NAME-16 AC 2, tasks C413 | 11.34 rule 1 and its `E0201` row refuse `Discrete` for two `V`; the requirement did not list it | NAME-16 AC 2 and C413 add "`Discrete` for two `V`" |
| 17 | a4 11.39, receivers row 39, tasks T474, design phase plan | (a) It sent the closed quantity keys to "A.4". A.4 is Doc comments; the key set was Part II §4 rule 9 (deleted by 11.34). (b) "B.1" is B.3.2. (c) No entry covered A.1's keyword row `potential`, `flow`, `value` and rule 6's sentence, A.4 rules 1 and 2 (a nature field, a quantity's doc), or the B.1.1 and B.1.2 counts (the contextual keywords, rows 12 to 14, the Resolution on quantity keys) | 11.39 is rewritten: the A.1 row and the rule 6 sentence go; A.4 rules 1 and 2; B.3.2; rows 12 and 13 become functions; row 14 is retired; rows 61 to 65 are the five capability traits; the counts are 4, 10 and 10, total 64. The receiver row, T474's What and the design's phase plan name A.1, A.4, B.3.2, B.1.1 and B.1.2 |
| 18 | principles T3 and grammar item 9; design T3 and the grammar list | They still listed the quantity keys as a closed table, which A4 deletes (11.39) | T3 keeps the attributes, with a note that A4 removed the keys. Item 9 reads "the attribute table is closed"; there are still 11 grammar items. 11.40 records it |
| 19 | principles P4.4, P4.7; every draft; `docs/` | "Value input" remained in places no entry named: the P4 statements; the Part II, III and IV drafts (§8.2.10, §8.2.14, the `E0311` row, §13 rules 11 and 21, the `E0442` and `E0450` rows, §14.2.3, §14.6.2, §14.15.1); the drafts of Appendix B (B.2.2 item 2) and Appendix C (C.1.1, C.1.2, the note); and `docs/` itself (Part III terms, §8.2.25, §8.3.16, §9, Part V §16.2, six rules of Part VII, Part VIII, Appendices B, D, G, `index.md`, ABI Annex B) | P4.4 and P4.7 read "operand". New entry 11.41 (row 41, T484) names every other sentence by section and gives a text where more than the word changes. T484's What lands it, so no "value input" is left |
| 20 | `docs` §8.5.7, the `E0370` row | "Extern module … with a value input" (`E0370`) overlaps `E0324`: an extern module has no result | 11.41: §8.5.7 reads "no operands: a value type is `E0324`", and `E0370` loses the clause; §8.5.17 says "operands" |
| 21 | part_viii, the `E0811` row; `docs` §23.1 rule 1 | 11.5 narrowed `E0811` in Part III, but Part VIII's rule and row still said "the top has a value input" | 11.41 gives §23.1 rule 1, the paragraph on error codes and the `E0811` row, all said of an operator named as the top |
| 22 | a4 section 11; part_vii entry 12 | No entry carried the capability traits and the bounded probes to §22.8.1 and §22.8.2. The Part VII draft still declares `Discrete` and `Conservative` intrinsic, and `potential` and `flow` over `N: Nature`. §14.1's signature, §11's contribution target ("an `access` alias"), §14's sentence "an `access` alias is declared by its nature" and the index row of §22 were not covered either | New entry 11.42 (row 42, T475) gives each text; T475's What lands it |
| 23 | spec.md (Success Criteria), a4 §1.4, receivers | The exception count read thirteen in three places: "listed as one of the thirteen" in spec.md, "the thirteen exceptions stay thirteen" and "nothing is added to the thirteen" in A4 section 1, and "the thirteen exceptions" at the head of the receivers file | spec.md reads "one of the twelve". A4 section 1 and the receivers file now say "thirteen then, twelve after section 9". principles.md, design.md, 11.34 and 11.40 already read twelve |
| 24 | design code map | "The nine new codes" was stale once `E0324` joined the map | "The new codes of this map (nine before amendment A4 added `E0324`)" |

## 2. "Value input" in the other drafts, and the entry that rewords each

| Draft | Where | Entry |
|---|---|---|
| principles | P4.4, P4.7 | edited in place (11.40) |
| principles, appendix_b | T1 row 20 | 11.25 (finding 3) |
| appendix_b | B.2.2 item 2 | 11.41 |
| appendix_c | C.1.1 row, the informative note, C.1.2 row | 11.41; the *Lands in* line keeps the row's old name |
| appendix_g | entry 2, the G.6 row titles | quotations of removed rows, kept as written (11.41) |
| part_i | §3 rule 0 | 11.13 |
| part_ii | the `E0311` pointer | 11.41 |
| part_iii | §8.1.7 | 11.4 |
| part_iii | `E0311` row, §8.2.10, §8.2.14 | 11.41 |
| part_iii | the head (instance paragraph), §8.3.1, §8.3.4 to §8.3.7, §8.3.12 | 11.8 |
| part_iii | *Lands in* (T57) | a receiver's history, kept |
| part_iv | §11 rules 3 and 5; §14.2.1; §14.6.1; §14.14.1; §14 rule 9 | 11.15, 11.16 |
| part_iv | §14 rule 5, §14.8.1 | 11.16 (findings 4, 5) |
| part_iv | §13 rules 11 and 21, `E0442`, `E0450`, §14.2.3, §14.6.2, §14.15.1 | 11.41 |
| part_iv | note on §8.3.6 | 11.8 |
| part_viii | `E0811` row | 11.41 (finding 21) |

## 3. Ruling

- **R-20, the name of the helper** (the orchestrator, under the user's delegation, on T463's open note). `rate` is taken: it is
  `State`'s flow probe in `std/analog.msl` and §22.2.1, and it ships today. The new helper is **`potential_rate`**: it returns
  `ddt` of the potential across a net pair, `potential_rate<N: Continuous>(a: N, b: N) -> f64 { ddt(potential(a, b)) }`.
  Applied to spec.md (CALL-07 AC 4, A4.7), design.md, the A4 draft, T472, T313 and C431. `principles.md` has no line that
  names it (finding 1).

## 4. Read and accepted as drafted

- 11.1 to 11.4, 11.6, 11.7, 11.12 to 11.15, 11.17 to 11.19, 11.21 to 11.24, 11.26 to 11.33, 11.35 to 11.37. Their counts were
  checked: twelve prelude constants, ten `std::spice` constants (SM-21 AC 1), nine float constants (NAME-14 AC 1). Their codes
  were checked against the code map: `E0324`, `E0201`, `E0204`, `E0205`/`E0206` retired, `E0187` for an unsatisfied bound. Their
  sources are SM-19 and 9.4, and SM-20 and 1.5 point 6.
- The exception list reads twelve in principles.md, design.md, 11.34 and 11.40, with row 10 kept as "deleted" so the numbers hold.

The validators pass after these edits: `validate_spec.py spec.md` and `validate_tasks.py tasks.md` report 0 errors and 0 warnings.

---

# T487: Review of decision A4.7's text

**Reviewer**: lane `p0e2-review` (Opus). It wrote none of section 14 of `a4-devices-and-instances.md`.
**Read**: section 14 (entries 14.1 to 14.14 and its preface) against `spec.md` (HIST-01, HIST-02, SM-18, SM-19, CALL-07, CORE-05 and
the A4 requirements), `design.md` ("A value has no memory; a carrier has"), sections 11, 12 and 13 of the draft, `principles.md` (P1
to P5, T1, the exceptions, the code map) and every other draft of this folder; where an entry says how `docs/` will read, the
sections of `docs/spec/` it changes.
**Rule checked**: no entry contradicts a draft that phase 0 or T464 reviewed; every sentence of those drafts that writes `ddt`,
`delay`, `convolve`, `cross` or `limit` over an expression (or as a module) is named with the entry that rewords it; T1 has one row
per position; the exception list reads twelve.
**Result**: 17 findings, each closed by the edit named below, none open. The six points the author left for the reader are ruled in
section 2.

## 1. Findings

| # | Draft | Finding | Edit that closed it |
|---|---|---|---|
| 1 | a4 14 preface, 14.9 | `absdelta(a, b: N?, delta)` with "a single node passes `None` for `b`, which §3.2.8 makes positional": §3.2.8 (exception 1) makes `None` written for an `H?` of a reference `E0180`, so a `b` followed by a required `delta` could never be left out. And `b: N?` as a port of `above`, `absdelta`, `last_crossing` contradicts §8.1.8 and exception 1, "a carrier port is never optional" | The three modules take one carrier and no `b` (HIST-01 AC 6 declares them "over one" carrier; receivers row 9 says "over a carrier"); a branch is a signal first (§13 rule 12). The preface's third bullet is replaced by that paragraph; 14.9's listings and rules are rewritten; the `None` sentence goes. No rule is stated and no exception is reworded |
| 2 | a4 14 preface, 14.7, 14.9 | With one carrier, a positional tolerance after `a` binds `b` (`E0180`): `above`'s body `cross(a, b, ttol, etol)` would no longer type, and `cross(over, 1p)` reads as a branch | The preface and §13 rule 12 say the tolerances are passed by name with one carrier (`cross(over, ttol: 1p)`); `above` calls `cross(a, ttol: ttol, etol: etol)` |
| 3 | spec "Changes to programs" row of `limit`, `compat_ledger.tsv`, design | The row wrote `limit(v(a, k), f)` as `limit(a, k, f)`, which binds `k` to `f`: `b` is last (14 preface). design.md's listing of `delay` had no `b`, against HIST-01 AC 1 and 14.4 | Both rows read `limit(a, f, b: k)`; design.md's `delay` gains `b: N?` |
| 4 | a4 14.8 (§14.7.2a), 14.1 (§6 rule 19) | "Equal calls are one site" asked a `==` of `f`, which a closure has not (P2.11). Rule 19 said `cross` and `limit` read "one history for the node", against §14.7.2a (one last value per site) and §14.9 (one state per crossing) | §14.7.2a defines equal calls (same branch, same leaf of `f` with its captured values, same `seed`), evaluates a site once per iteration, and states that sharing is not observable. Rule 19 keeps the one history for `ddt`, `delay`, `last_accepted`, `convolve` and points `cross` and `limit` to their own state. §14.7.6 says the old value is the site's last result |
| 5 | a4 14.8 (§18 rule 3) | "`x̂_k` replaces the potential of `a` in the rest of the expression" would limit every other read of the branch, a new semantics that HIST-01 AC 6 (the IR equals `main`'s) refuses | Rule 3 reads "`x̂_k` is the result of the call: it stands where the call stands, and a read of the branch's potential elsewhere in the expression is not limited" |
| 6 | a4 14.8 (§18 examples, §14.7.5) | The second example of §18 (`Nmos1`, two `limit(v(x, s), ..)` sites) was not covered. The `Diode` declared a `signal vj: Tracked` for `v(ai, k)`, a bare probe, which 14.13's own rule rewrites by dropping the probe. §14.7.5 still said "the result is `x`" | `Nmos1` reads `limit(g, .., b: s)` and `limit(d, limvds, b: s)`; the `Diode` reads `limit(ai, .., vcrit, b: k)` with no `vj`; §14.7.5 reads "the potential of the branch" |
| 7 | a4 14.7 (§13 rule 22) | (Author's point 3.) `E0441` is right: it is rule 2's and P2.8's code for an `Event` read as a `bool` outside a guard and a reaction body, and adds no exception. But the heading "where `cross` is refused, it gets the code `a.rise()` gets" is false where only `cross` is refused by its stage: a definition (T1 row 12, `E0336`) and the argument of `at` (row 14, `E0442`) admit `discrete`, not `continuous`. And "it fired in this microstep" for a `cross` read only in a reaction body needed the crossing to be located | The heading reads "where `a.rise()` is refused, `cross` gets the code `a.rise()` gets", the stage case is stated with its codes (P4.4), and the rule and §14.9 say every crossing written in a design, in a `fn` or a reaction body included, is located |
| 8 | a4 14.7; part_iv §13 rule 21 and its Resolution, T1 row 17, the `Window` example | Rule 21 was called "unchanged" while its text says "of the intrinsic module" and "a value input"; its Resolution and T1 row 17 say "module". The `Window` example of the Part IV draft writes `cross(v(inp) - 0.5, ttol, etol)`, an expression with positional tolerances | 14.7 gives rule 21 and the Resolution with "function"; 14.6 gives row 17's parenthesis; 14.7 gives `Window` with `signal over: Tracked` and named tolerances, and its `E0444` sentence |
| 9 | a4 14.4 (§14 errors, §14.5.2, §14.5.5, the capacitor) | "A tolerance given to `ddt` is `E0141`" holds only for a third argument: `ddt(q, 1e-9)` binds `b` (`E0180`), `ddt(q, abstol: 1e-9)` is `E0140`. `abstol` was `ddt`'s second argument, not its third. §14.5.5 wrote `ddt(n)` of a noise result, an expression | Each case is given with its code of the one argument rule (HIST-01 AC 5); "second argument"; §14.5.5 reads `ddt(q)` of a node whose expression carries a noise result |
| 10 | a4 14.4 (§14 rules 3, 5, 9) | On top of the Part IV draft, the entry dropped rule 3's "its result is a named value (P5.4)", rule 9's arms and operands, and rule 5's bound "at most `continuous` (T1 row 20; `E0450`)" for the arguments other than the carrier, the loss T464's finding 4 had closed | The three sentences are restored; rule 5 names `noise`'s operand and the arguments other than the carrier, with rows 14, 15, 17, 19 and 20 |
| 11 | a4 14.6 (T1 row 20) | The cell listed `at`'s argument (row 14), `td` (row 15 when `max` is left out) and `delta` (an operand of a module, not an argument of a function), so a position stood in two rows; it called the carrier "row 21's identity", which is a connection | The cell lists the arguments other than the carrier and other than rows 15, 17 and 19 (`td` with `max`, `max`, `f`, `seed`) and `noise`'s `psd`; the carrier is a reference read as a probe's (P2.8), in no row; the `analog` block (row 23) is named. One row per position, 24 rows |
| 12 | a4 14.14 item 3; 11.8, 11.10, 11.15, 11.27, 11.32 | (Author's point 4.) The list missed 11.8's "derivatives … crossings" (§8.3's first paragraph), 11.10's "A closure has no memory (`E0350`)", 11.15's Resolution and 11.27's reason cell ("`ddt` on natures would add one unknown"), and named 11.32, which holds no `value:` example | 11.8, 11.10 and 11.27 are edited in place with text true before and after 7d (`idt` for the operand examples, as ELAB-13 AC 3 and CALL-07 AC 3 read); 11.15's final text is given; 11.32 is dropped from the list |
| 13 | part_i §3.2.3, §3.2.10; principles P2.6, P2.7, P4.5, P5.1, code map; design code map; part_iii §8.3.4 to §8.3.6; part_iv; part_v; part_vii; appendix_c, appendix_g, appendix_h; galleries F.3; abi; d3 | The task asks every sentence of the other drafts that writes one of the nine over an expression to be named; section 14 named none outside section 11. Among them, `ddt(x, 1e-9)` is the example of `Lift` in three drafts and is refused after 7d; §8.3.6 says "the core is modules too" for all eight; P2.7 makes `cross` a placement, `E0350` in a reaction body; `let q = charge(last_accepted(q), ..)` reads the past of a `let` and uses `charge`, now a probe | 14.14 item 4 names each with its final text or entry and the 7d task that lands it. Edited in place where the text holds before and after: the `Lift` example reads `idt(x, 0.5)` (Part I, P5.1, H), G entry 3 says "a core primitive", design.md's `E0443` row. principles.md's head note folds A4.7 as it folds A4 |
| 14 | a4 14.11 | §12.1.5's added sentence cited "§14.8.5's parallel", the rule of `noise`, which is no function over a carrier | It cites §14 rule 7, §14.5.4, §14.7.5, §14.14.9 and §14.15.9 |
| 15 | a4 14.1 (§6 rule 2) | "A node no nature of which declares `flow`": after A4 a nature declares no field | "implements `Flow<Q>` (§4)" |
| 16 | a4 14.9 | `analog for absdelta` and `digital for last_crossing` bound no `N`; a behaviour block repeats its module's generics (grammar item 4; T464 finding 9) | `analog<N> for absdelta<N>`, `digital<N> for absdelta<N>`, `digital<N> for last_crossing<N>` |
| 17 | a4 14.4 (the table) | The row of `cross` wrote `ttol, etol` without their types and gave no stage for the result | `cross(a, b: N?, ttol: f64?, etol: f64?)`, `continuous`, the tolerances at most `param` (T1 row 17) |

## 2. Rulings on the author's points

1. **The placement of `b`.** Confirmed for the six functions of `std::core`: §3.2.7 (an optional parameter followed by a required one
   is positional) and §3.2.8 (an `H?` of a reference has no expression, exception 1) give it with no rule of its own, since together
   they make a `b` with a required parameter after it impossible to leave out. So `b` is second where all after it are optional
   (`ddt`, `last_accepted`, `cross`) and last, passed by name, otherwise (`delay`, `limit`, `convolve`): `delay(a, td, b: n)`,
   `limit(vbe, pnjlim)`. Refuted for the third bullet (`absdelta(a, None, 1m)` is `E0180`): findings 1 to 3. HIST-01 AC 1's
   "whose first parameters are a carrier … and an optional second one" is read as "the first parameter is a carrier, and there is an
   optional second carrier"; for `delay` and `convolve` that second carrier is last. No edit of spec.md: the criterion names the
   parameters, and T497's test checks `a` first and a `b: N?`. This reading is for the user's review.
2. **A limiting site is the pair of a carrier branch and `f` (with its `seed`).** Accepted: a site's value is a function of the
   carrier's iterate, `f`, `seed` and its own last value, so two equal calls evolve alike and merging them is not observable. Made
   precise without a `==` on closures (finding 4); §18 rule 3 corrected (finding 5).
3. **§13 rule 22, `E0441`.** Checked against T1 rows 12, 14, 20, 22 and 24, P2.8 and P4.4, and the exception list: `E0441` is the code
   `a.rise()` gets where an `Event` is read as a `bool` outside a guard or a reaction body, and the rule adds no exception. HIST-01
   AC 6's last clause is met. The heading is narrowed to that direction (finding 7).
4. **The sentences of section 11 listed by 14.14.** 11.16 and 11.25 are right; 11.8, 11.10, 11.15 and 11.27 were incomplete and 11.32
   was spurious (finding 12); the other drafts are named in 14.14 item 4 (finding 13).
5. **An optional carrier port `b: N?` in a module with a result.** The spec does not allow it: §8.1.8 says "a carrier port is never
   optional" and exception 1 says the same. Of the two options, changing the signatures is the one consistent with P1 to P5 with
   fewer exceptions: stating the rule would reword exception 1 and §8.1.8 into "never, except in a module with a result", and would
   still leave `absdelta`'s `b`, followed by the required `delta`, impossible to leave out. HIST-01 AC 6 already says "over one".
   So `above`, `absdelta` and `last_crossing` take one carrier (finding 1).
6. **The withdrawal of 14.14 item 2.** The author is right: 11.26 is the line of G.54 and holds no sentence of CALL-07 AC 4; the
   sentence "`ddt(e)` and `idt(e)` take any `f64` expression …" was 11.16's last sentence of §14 rule 5, and it is withdrawn there.
   T486's What in tasks.md keeps "11.26" as the record of the task as it was given.

## 3. Counts

T1 keeps 24 rows, one per position (finding 11). The exceptions stay twelve: §6 rule 19 (the explicit node) says what the solver
holds, not a meaning; §14 rule 3a follows P1.4 and P5.1; §13 rule 22 is rule 2 and P2.8 applied to `cross`; finding 1 states no
rule and rewords no exception. Exception 8 (`delay` with no `max`) is unchanged. The core's intrinsic modules with a result go from
eight to two (`at`, `noise`). 14.10's restatement of CORE-05 AC 1 (the user's answer (a) to question 25) stays for the user's
review, as 14.10 says.

The validators pass after these edits: `validate_spec.py spec.md` and `validate_tasks.py tasks.md` report 0 errors and 0 warnings.
