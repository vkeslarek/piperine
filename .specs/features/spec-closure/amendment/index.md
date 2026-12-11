# Amendment draft: the index (Part 0)

**Status**: draft of phase 0b (T19), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Target**: `docs/spec/index.md`, plus the three one-line texts SC-28 to SC-30 owe to the sections that state them (§23 and Appendix C.2,
§16.3, §14.4.6). Each entry is the text as it will read; "replaces" names the sentence that goes. Citations, `P1` to `P5`, `T1` to
`T3`, "exception n" and the phases are those of `principles.md` (T4) and of the design's "Spec amendment plan"; this whole file is
phase 0 (text only: DIAG-02 AC 1, TEXT-01, PROOF-03 AC 3), landing by T22's order. `Option` types are written `T?`.

---

## §0.2 Notation (SC-6)

**Section numbers** (replaces the second sentence) Appendices are lettered A-I; their items are cited as `A.2`, `B.3`, `G.6`. [TEXT-01;
SC-6] (The file map, §0.8, lists Appendix I; the old text said A-H.)

**Error codes** (replaces the last two sentences and adds) An error condition has a code `Eppnn`: `pp` is the part that owns the rule,
`nn` a number inside it. Each error table gives the code, the condition and the phase. A code names one condition, and a condition has
one code, owned by the part that states the rule. Another part's table lists that condition as a row keyed by the owning section, with
the code in parentheses. **A gap in a sequence means nothing.** A code that was used and retired is listed in
[Appendix G](appendix_g_scope.md) under the section that retired it (`E0122`, `E0131`, `E0132`, `E0134`, `E0150`, `E0151`, `E0331`,
`E0361`, `E0440`, `E0443`, `E0456`, `E0610`); a number is not reused, whether it was retired or never assigned. [TEXT-01, CODE-01; SC-6]

**Warning codes** (new) A warning has a code `Wppnn`, with the same `pp` as an error of the same part, and is listed in the error table
of the part that states it (the tables carry a row of kind *warning*): `W0101` (`x as T` with `x: T`), `W0301` (a connected `in` port
discards its `= value`), `W0501` (a non-finite value of a `cross` expression). A warning changes no result and no exit status; with
`--deny-warnings` the implementation treats each as an error. [DIAG-03; CD-80, CD-100]

**The `E0511` row** (SC-6, moved) `E0511` has the prefix of [Part V](part_v_execution.md) and belongs to its table. Part III's table
(§8.2) carries it as a row keyed by the owning section of Part V, with the code in parentheses, as the rule above says; the row with its
text and phase `run` is written once, in Part V. [TEXT-01; SC-6, SC-3]

## §0.3 Conformance

**Rule 7** (new; DIAG-02 AC 1, the definition of the `Pnnnn` codes) A diagnostic whose code begins with `P` is **not an error of the
specification**: it is a statement about the implementation that raised it. A conforming model never meets one, and a conforming
implementation never raises one for a model the specification accepts, except as these two codes say.

| Code | Means |
| --- | --- |
| `P0001` | the form is **valid by this specification and not implemented**: the implementation refuses it by name. It is raised for no form the specification forbids (a forbidden form has its own `Eppnn`, never `P0001`) |
| `P0004` | an **invariant of the implementation failed**: the program it was given is not at fault, and the message names the invariant |

An implementation that raises `P0001` for a conforming model is non-conforming for that form until the form is implemented; the
implementation lists each such refusal with its owner (in this repository, `GAPS.md`). A `P` code is never a phase of §0.3's table: it
is raised in the phase where the implementation met the form. Other `P` numbers are the implementation's own. [DIAG-02, TEXT-01;
CD-81, CD-83, CD-118, L83]

**Rule 3** (adds the last sentence) A check of the design that fails stops the run: elaboration does not begin on a design whose check
has failed. [DIAG-02 AC 5]

## §0.4 A complete specification

**The line of "names the language provides"** (replaces "the core names", §0.4 rule 3) The language's own names are the **keywords**
(Appendix A) and the **declarations** of the crate `std` (P1.1). `gnd` is the one contextual keyword that names a value; `Nature`,
`str`, `bool` and the families `uN`, `iN`, `fN` are declarations the prelude names (P1.3). [NAME-01; CD-74]

## §0.5 The eleven concepts

**Row 11, instant** (replaces; SC-1) `(t, n)`: at one time, microsteps run until nothing is pending; `analog` is solved **once**, before
the first microstep, and a change a microstep makes is read by the next transient step, not by a solve inside the instant (a jump has
no solve of its own, §15.2). Covers: the operating point, the jump, time points, what a `settle` commit is. [PROOF-03 AC 3, TEXT-01; SC-1,
X1]

**Rows touched by the principles, stated here so the table does not contradict them** (the review may move them out of this file):
- Row 7, `let`: "names an expression; every read in one context gives the same value (P5.4); an instance bound by a `let` has its name".
- Row 10, event: "a value of type `Event`; `||` and `&&` on events are the functions of `LogicalOr` and `LogicalAnd`".
- Row 1, value and `fn`: "`Option` is an enum of `std`; `T?` is its type syntax". [NAME-11, NAME-13, CALL-04]

## §0.9 Glossary index (SC-6)

The glossary points at the one defining occurrence of each term. Changes:

| Term | Today | After |
| --- | --- | --- |
| event position, guard | §13 | **guard** only (the definition of "event position" leaves §13: P1.16, D-16); **event** keeps §13 |
| function class | §3 | **stage**, and **position**: §3 (the class table is now T1 of P4); *function class* is removed |
| handle | §3.1 | **reference**: §3 rule 7 and P2.8; *handle* is removed |
| core names | §3.4.2 | removed; **keyword** (Appendix A), **intrinsic item** (§3 rule 10) |
| (new) elaboration value, leaf, selector, environment | | §1 (P2.1, P2.2) |
| (new) required, conditional, specialised, residual | | §3.9 (P3.3) |
| (new) optional parameter, `Omittable`, `Lift` | | §3.2 (P5.1) |
| (new) named value (a result, a body `let`) | | §8.2.12, §8.3.2 (P5.4) |
| anonymous instance | §8.3 | §8.3.3 (path `<module>#[<k>]`) |

A term the Parts no longer define is removed from the table, not left pointing at a section that does not state it. [TEXT-01; SC-6]

## §0.10 Rules formerly inherited, now stated (SC-6)

Two rows say what the amended Parts no longer say, and are corrected here:

| # | Question | Rule written (after) | Stated in |
| --- | --- | --- | --- |
| 28 | Method lookup on a value | the inherent `impl`s of the type, then the traits implemented for it that the calling crate can see, the first rank with a candidate deciding; two candidates in one rank are `E0164` | [§3.7.8](part_i_values.md#37-traits), P1.9 |
| 30 | What a const expression is | the whole value language: any function whose call the evaluator finishes is callable (`const fn` leaves) | [§3.9.2](part_i_values.md#39-constants) to §3.9.4, P3.5 |

The column "Against Rust" of row 28 reads "differs: a nature's inherent function hides a carrier method; two candidates in one rank
are an error, not a choice". [NAME-06, EVAL-04; SC-6]

---

## SC-28 to SC-30: the three one-line texts

**SC-28, the default temperature.** (Appendix C.2 and C.2.1, and §23: "none; the fallback of a model is `AMBIENT_TEMPERATURE`") The
tables of options say `temperature`: "none: the model reads `None` and chooses; the recommended fallback is `AMBIENT_TEMPERATURE`
(300.15 K, 27 degrees C), `temperature().unwrap_or(AMBIENT_TEMPERATURE)`" in place of "300.15 K" (C.2 row "temperature", C.2.1 row
"`temperature`", §23's option table). The Book follows (`:7645`, and the default cell of `:12042`: "none; models fall back to 27 degrees C"),
under its review gate. [TEXT-01; SC-28, §14.4]

**SC-29, the variants of `Analysis`.** (§16.3's first sentence) "`Analysis` has four variants (§11.1); the equilibrium solve is
`is_static()`. Every other analysis is a host procedure over them and adds no column to §16.2." [TEXT-01; SC-29]

**SC-30, the names of `simparam`.** (§14.4.6) "This specification names one session parameter of `simparam`, `multiplicity` (§8.5.2);
the other names are the host's (G.66)." The citation of `multiplicity` reads §22.2.2 (`vt` and `multiplicity`), not §22.2.3. The
rest of the rule (the result is an `Option<f64>` with no default argument; `tnom` is no session parameter) stays. [TEXT-01; SC-30]

---

## What this draft could not settle (for the review, T21)

1. **The six statements of SC-6.** The decision names four kinds ("A-I"; retired codes; the glossary; method lookup) and says
   "six statements" without listing the six. The draft corrects what it found in `docs/spec/index.md` at the branch head: A-H
   against the file map (§0.2); the gap sentence (§0.2); `E0511` keyed in Part III's table against Part V's prefix (§0.2); the
   glossary rows of "event position", "function class" and "handle" (§0.9); rows 28 and 30 of §0.10. If the model meant a sixth
   different statement, T21 must name it.
2. **The retired-code list in Appendix G.** §0.2 sends the reader to Appendix G for retired codes; the list in the draft is the code
   map of T4 plus `E0150`, `E0151`, `E0331`, `E0456` that the Parts already say are retired. Appendix G's table of them is a phase-0
   edit owned by the draft of Appendix G (SC-5); whether it already has the table is not checked here.
3. **The rows of §15.1 under SC-1.** The decision gives the new table in words (two microsteps: the crossing and `clk.rise()` at
   `(10 ns, 0)`; `above_th` and `d` at `(10 ns, 1)`; `q` without a change). The rewrite of the table itself is Part V's text and is
   not in this file (the draft of Part V owns it); only §0.5 row 11 is here, as the task says. The review should check that Part V's draft
   states `q <- d` as the commit of the old value `d`, which `q` already holds.
4. **The three extra row edits of §0.5** (rows 1, 7, 10) are not in T19's list; they are there because the principles make the old
   cells false. T21 may drop them from this file if another draft owns them.
5. **`W0101`, `W0301`, `W0501` in §0.2.** The warning codes are listed by DIAG-03 AC 1 ("listed in the spec's tables"); the draft
   lists them once in §0.2 and leaves each to its Part's table, which the drafts of the Parts state.
