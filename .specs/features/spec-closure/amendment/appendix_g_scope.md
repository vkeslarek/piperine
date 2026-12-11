# Amendment draft: Appendix G (scope and open questions)

**Status**: draft of phase 0b (T16), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md` (T4: P1.9, P5.2, the code map rows `E0164` and `E0457`, exception 13), `design.md` (the amendment
plan rows "0", "8" and "11"), `spec.md` (TEXT-01, PROOF-03, PROOF-04, FIX-01, CHK-01, "The spec this one replaces"), and the
decisions SC-5, SC-8, CD-96 and X2 (`GAPS.md`).
**How to read it**: each block names the section of `docs/spec/appendix_g_scope.md` it rewrites and gives the text as it will
read. A tag at the end of a sentence names the requirement or decision it states.
**Lands in** (rewritten by the fix of phase 0, round 3, R3-4: each section lands with the task that changes the code it states; the one list, row by row, is `compat/draft-receivers.md`): phase 0, T35 (SC-5 without the items below, the Verilog-AMS citations); G.67 closed with T154, G.68 closed with T303; D3 with T124; the G.72 sentence on `Logic<N>` and `Resolve` with T120; G.73 and D13 with T206; D9 with T361; G1 and G2 recorded with T333 (phase 8); the list of retired codes with T442 (phase 11); G.38 per item with T444.

**What the decisions leave open, settled here.** The entry SC-5 says "ten points" and lists none; `GAPS.md` names two of them
(item 9: G.6 and G.38; and the user-visible note on item 7, `P0001` becomes `E0180`). The ten below are this draft's reading,
each checked against the text of the Parts and against `GAPS.md`, and numbered so that those two keep the numbers the decisions
give them. T21 reads the list against `docs/spec/appendix_g_scope.md` once more. [SC-5]

---

## The Verilog-AMS edition (new, after "Status values")

A citation of the Verilog-AMS reference manual names its edition. `VAMS x.y` in this specification means **the Verilog-AMS
Language Reference Manual, version 2.4, section x.y**, the edition that Part VII already names for `$driver_strength`
(§22.3). The twelve citations that gave only a section number now read as below; the sentences they stand in are not otherwise
changed. [PROOF-03 AC 4; TEXT-01]

| Where | Now reads |
| --- | --- |
| Part IV §11.1 (`zi_nd` in `Ac` and `Noise`), the clause "`H(1)` in `Dc` (VAMS 4.5.12)" | (Verilog-AMS LRM 2.4 §4.5.12) |
| Part IV §14.3 Resolution ("Radians, as in VAMS 4.5.13", a wrong section: 4.5.13 is the limited exponential) | as in Verilog-AMS LRM 2.4 §4.6.3 (AC stimulus) |
| Part IV §14.6 (`absdelay`, "VAMS 4.5.7 does for `absdelay`") | Verilog-AMS LRM 2.4 §4.5.7 |
| Part VII §22.2.3 Resolution (`noise_table` ends held outside the table, "VAMS 4.6.4.3") | (Verilog-AMS LRM 2.4 §4.6.4.3) |
| Part VII §22.2.8 rule 9 (`idt`, "VAMS 4.5.4") | Verilog-AMS LRM 2.4 §4.5.4 |
| Part VII §22.2.10 rule 5 (`slew`, "VAMS 4.5.9") | Verilog-AMS LRM 2.4 §4.5.9 |
| Part VII §22.2.11 rule 10 (`transition`, "VAMS 4.5.8") | (Verilog-AMS LRM 2.4 §4.5.8) |
| Part VII §22.2.12 rule 11 (`zi_nd`, "VAMS 4.5.12") | Verilog-AMS LRM 2.4 §4.5.12 |
| Part VII §22.2.13 rule 1 (the `zi_np`, `zi_zd`, `zi_zp` factor, "VAMS 4.5.12") | (Verilog-AMS LRM 2.4 §4.5.12) |
| Part VII §22.2.14 rule 2 (the `laplace_*` factor, "VAMS 4.5.11") | (Verilog-AMS LRM 2.4 §4.5.11) |
| Part VII §22.2.15 rule 2 (`control`, "VAMS 9.21") | (Verilog-AMS LRM 2.4 §9.21) |
| Part VII §22.2.15 Resolution (control-string table, "that of VAMS 9.21") | that of Verilog-AMS LRM 2.4 §9.21 |

The two mentions of the form "VAMS `I(<p>)`" (Part II, §6 table and G.59) name a construct of the language and not a section;
they read "Verilog-AMS `I(<p>)`" and need no edition. T21 checked the twelve against the table of contents of the
manual (Accellera, version 2.4.0, 30 May 2014): eleven are right, and §14.3's 4.5.13 is corrected to 4.6.3 above. [PROOF-03 AC 4]

(The edits of Part IV and Part VII are stated here once, because the requirement belongs to Appendix G's task; the tasks that land
Parts IV and VII apply them. The one Resolution the Part IV draft reproduces, §14.6's, reads the same.)

---

## Summary table: rows that change

| Item | Title | Status |
| --- | --- | --- |
| G.6 | AIR and Piperine gaps | Implementation |
| G.21 | Lossy lines and measured responses | **Closed** |
| G.37 | Periodic small-signal: no traced example, no implementation | Open |
| G.38 | **What runs: the library, the galleries and the conformance set** | Closed |
| G.39 | Size of the addition | Open |
| G1, G2 | Fixed point; `where` on a signal | **Closed (recorded)** |
| G.67 | Two blanket traits with one method name | **Closed** |
| G.68 | `Tran` passed to `analysis` names a module | **Closed** |
| G.72 | Explicit unknowns | **Closed** |

The rows G.67 and G.68 leave "Open items" and enter "Closed in this specification". Every other row is as it is.

---

## SC-5: the ten points

SC-5 is one pass of edits in Appendix G, against the Parts that decide each point. Option 1 of the decision is taken: the
claims are corrected, G.21 (the second option) and G.68 are closed against the sections that decide them, and the recommendation's
fallback ("declare G historical") is dropped. [SC-5; spec.md "A recommendation staged 'refuse now, implement later'"]

| # | Where | What was written | What the Parts say | The edit |
| --- | --- | --- | --- | --- |
| 1 | G.6, row "the explicit model of unknowns" | a gap of the reference implementation | G.72: the reference implementation meets it in every layer | the row is removed |
| 2 | G.6, rows "resolved natures", "user `limit` functions", "integer time", "value inputs and results", "switch branches" | five gaps | C.1.2 and C.2.3 (SC-8): each runs and is held by a test; `GAPS.md` lists none | the five rows are removed; the table keeps "the periodic small-signal linearization" and nothing else |
| 3 | G.21, the second option | "a core `convolve(x, h, tmax)`: one more core primitive; changes the count of Appendix B.1" | B.1 row 60 and §14.14: `convolve` is a core primitive | the item is Closed by `convolve` (§14.14); the first option (rational fitting into `laplace_zp`) stays available as a library technique, and the status is Closed |
| 4 | G.39 | "58 mixed-signal constructs" | B.1.1 counts 60 | "60" |
| 5 | G.72, the last paragraph | "What it does not yet hold is the `Resolve` trait with the library nets, which `resolved-nets` brings" | `resolved-nets` is closed; C.2.3 says `Tran` on nets of a `Resolve<Driven>` nature runs | the sentence is removed, the status is Closed, and "the reference implementation meets this item in every layer" is the end of the entry |
| 6 | G.67 | open | P1.9 and `E0164` | Closed (below) |
| 7 | G.68 | open, "in force: no diagnostic"; the first version of the fix read `P0001` | the argument of `analysis` is an `Analysis`; a module there is a type error | Closed with **`E0180`** (below) |
| 8 | "Closed in this specification", D3 | "`gnd`, `Nature` and `str` ... core names, in the built-in table, that no declaration can define" | A.1 rule 8 and P1.1, P1.6 | D3 reads: "`gnd` | a contextual keyword, the literal of the reference node, that no item and no binding takes (`E0457`); `Nature` and `str` are declarations of `std::core`, shadowed like any prelude name" with the Where column "§6 rule 1, A.1 rule 6 and rule 8" |
| 9 | G.6 and G.38 | "nothing is type-checked, elaborated or executed"; the status of six rows of C.1.2 | C.1.2, C.2.3 | G.6 as item 1 and 2 say; G.38 as below (SC-8, X2) |
| 10 | G.61, D8, D9 | an unlisted attribute "is an error"; `E0910` counts "nesting only ... flat chains ... a separate bound"; docs and attributes "before every item ... and reactions" | A.1, A.4 and A.6 as amended | G.61: "an unlisted attribute is `E0904`"; D8: "nesting up to 256 levels, and 4096 chain links summed over the tokens of one statement, the links of the conditions of `else if` arms included (CD-96)"; D9 adds "`analog for` and `digital for`, whose doc is kept in the metadata of the block (CD-43)" |

Also corrected in the same pass, because they cite a section that moved: the Where column of G.73 reads "B.2.3 note 3" for "B.2.1
note 3", and D13 reads "B.2.3" for "B.2" (Appendix B's draft, T14, moved the notes). [SC-5; TEXT-01]

---

## The codes this amendment retires (index §0.2)

"Closed in this specification" gains one sentence, the one place they are listed: "This amendment retires nine codes: `E0122`
(§3, P4.4), `E0131`, `E0132` and `E0134` (§3.1), `E0361` (§8.4), `E0440` and `E0443` (§13), `E0610` (§20). `E0185` is narrowed;
`E0106`, `E0164`, `E0189`, `E0231`, `E0444`, `E0459`, `E0607`, `W0101`, `W0301` and `W0501` are new." The earlier retirements keep
their sentences (`E0102`, `E0331`; `E0150`, `E0151`, `E0906`, `E0908`; `E0456` in Part IV). [CODE-01, TEXT-01; SC-6; T21]

## G.67 and G.68, closed

Both entries leave "Open items" and enter the table "Closed in this specification" with the rows below.

| Item | Question | Decision | Where |
| --- | --- | --- | --- |
| G.67 | Two blanket traits in scope with one method name | method lookup is two ranks (the inherent `impl`s of the receiver's type, then the traits implemented for it, the trait in scope or not); two candidates in one rank are `E0164` naming both, and the call is written by path (`Tr::f(x)`), which chooses the nature's impl first and the value's after. The first-in-declaration-order rule and the "report an ambiguity" review note are gone | §3.7.8, §3.1.7, P1.9, `E0164` |
| G.68 | `Tran` passed to `analysis` names a module | `analysis` takes an `Analysis` value (§11.1.1); `Tran`, a module of `std::nets`, written as its argument is a type error, `E0180`, naming the expected type `Analysis` and the module found. The kind stays spelled `Transient` (S3) | §14.4, §11.1.1, §1.4.4 and P5.2 (expected types), `E0180` |

[NAME-06; CD-30, G.67, SC-5 item 7, TEXT-01]

---

## G1 and G2, recorded

The spec approved on 2026-11-18 asked two questions that were never recorded in Appendix G. Both rows enter "Closed in this
specification". Their names are those of that spec (`G1`, `G2`), not items G.1 or G.2 of this appendix (G.1 is "Name"; G.2 is
closed with no residue). One decision of the log (`.specs/STATE.md`, an `MD` entry of this feature) records both. [PROOF-04
AC 2; SC-03]

| Item | Question | Decision | Where |
| --- | --- | --- | --- |
| G1 | Whether the language has a fixed-point type | approved 2026-11-18 as a core type with a literal and `as`; **changed** 2026-12-11 (the user's answer to open question 8): a library in MSL. `SFix<const N: usize, const F: usize>` and `UFix<N, F>` in `std::values` are structs over `Int<N>` and `UInt<N>` with `#[derive(Repr)]`, no intrinsic, no literal, no `as`: `SFix::<16, 4>::from(2.5)` holds the bits of the `Int<16>` 40 and `to_f64()` gives 2.5. Two fixed values of equal `N` and `F` add as their integers wrap; different `F` is `E0180` naming the missing impl; `SFix<N, F> * SFix<M, G>` is `SFix<{N + M}, {F + G}>`, exact | `std::values` (Part VII), P1.10, P1.11, `E0180` |
| G2 | Where a signal may be checked | approved 2026-11-18: `where` on a signal, fault `E0230`. **Kept**, with the code `E0231` (`E0230` was taken since by "`prev()` or `changed()` on a node"): `signal code: Bit<u8> = 0 where code <= 168;`; a commit that makes it false fails the analysis with `E0231` naming the carrier, the value and the reaction; a false initial value is `E0231` at elaboration | §3.3.4, §8.1.7, T1 row 11, T2, `E0231` |

[FIX-01, CHK-01; G1, G2]

The same pass removes `Option::expect` from H.4 and from every list that names it (`E0161`); `unwrap` stays. This is a
consequence of CHK-01 (the check form is `where`) and is stated in Appendix H's draft (T17), not here. [CHK-01 AC 6; CD-92]

---

## G.6 AIR and Piperine gaps

> ### G.6 AIR and Piperine gaps
>
> **Status: Implementation.** The language is defined; the reference implementation does not yet provide:
>
> | Gap | Defined in |
> | --- | --- |
> | the periodic small-signal linearization | §16.3 |
>
> Appendix C marks the affected row (the periodic small-signal and noise linearization, C.2).

[SC-5 items 1, 2 and 9; SC-8, X2]

---

## G.21 Lossy lines and measured responses

> ### G.21 Lossy lines and measured responses
>
> **Status: Closed.**
> Lossy and coupled lines (SPICE `O`, `Y`, `P`) and S-parameter blocks need a convolution over the input's history. The core
> module `convolve` (§14.14) is that convolution: its argument convolved with a kernel over the history it accepts. Closed by
> `convolve`. Rational fitting into `laplace_zp` (§22.2.14) stays a library technique, with the accuracy of the fit.

The summary row reads "Closed". The "Highest impact" sentence after G.0 drops "G.21 (lossy lines)" and keeps "G.6, G.8, G.22".
[SC-5 item 3]

---

## G.38 What runs: the library, the galleries and the conformance set

> ### G.38 What runs
>
> **Status: Closed.**
> The standard library is source: `crates/piperine-language/std/*.msl` compile with zero diagnostics, and Part VII's fences are
> excerpts of them (§22). Two guards keep that true. `std_excerpts` ties each Part VII fence to its `std` file and each `std` item
> to a fence. `std_galleries` builds the 20 gallery fences of Appendices D, E and F against the embedded library and requires no
> diagnostic, a sound design and no unresolved member.
> **Per item, what runs.** The conformance set of Appendix C.2.3 says for each of its five items whether it runs and names the
> test that holds it: `transition` (the buck's gate driver and switch, `buck_power`), `zi_nd` (`source_stdlib`, the transient
> form), `inertial` (`source_stdlib`), `Tran` on nets of a `Resolve<Driven>` nature (`source_carriers`) and the trace of §15.1
> (`trace_15_1` of `piperine-solver`). The ledger `per_item.tsv` carries the same rows and a guard checks that each test exists
> (T444). The sentence "nothing is type-checked, elaborated or executed" is removed: it described the front end alone and is no
> longer true of any item above.

[PROOF-03 AC 3, AC 4; SC-5 item 9, SC-8, X2]

---

## G.39, G.72, D3, D8, D9, G.61 and G.73: the sentences changed

- **G.39**: "The language has **60** mixed-signal constructs beside its value language (Appendix B.1), for 11 concepts (§0)."
  [SC-5 item 4]
- **G.72**: the status reads "Closed"; its last paragraph reads "The reference implementation meets this item in every layer: it
  carries no known byte in its IR, its plan, its layouts, its generated code or its device contract (the contract is major 1,
  minor 0, edited in place), runs no merge, writes no `maybe`, and stops a loop that does not settle with `E0511`. `Logic<N>`,
  `logic`, `matches_bits` and the operator traits that write them are library source (`std/logic.msl`); the edges of
  `Bit<Logic>` (§22.1.5) are `impl Bit<Logic>` in `std/values.msl`; the `Resolve` trait and the library nets run (C.2.3)."
  [SC-5 item 5]
- **G.72, the table of what was removed**, the row "`Option<T>` says 'may be absent'" stays; the type is written `T?` in the
  examples of H. [P1.18]
- **D3, D8, D9, G.61**: as items 8 and 10 of the table above.
- **G.73**: the Where column reads "§8.6, §8.1.18, §8.4.4, §21 rules 11 and 12, A.1, B.1 (row 59), B.2.3 note 3, B.3.2, B.3.5
  amendment 10, B.3.6". [TEXT-01]
- **D2** (the catalogue of library names) keeps "everything else is `E0161`"; its parenthesis "(Superseded as 'without a
  d...)" is as it is.
