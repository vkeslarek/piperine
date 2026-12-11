# Amendment draft: Part VIII, the host

**Status**: draft of phase 0b (T12), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Target**: `docs/spec/part_viii_host.md` (§23).
**Sources**: `design.md`, `spec.md`, `principles.md` (T4, this folder; T2 and its `in` row) and `d3-cross-tolerances.md`.
The decisions CD-105, CD-86, SC-4 are quoted from the decision log of the review (`/var/tmp/spec-closure/decisions.md`).

**How to read a citation.** The tag at the end of a statement names the requirement (`CHK-01`, `CORE-03`, ...) or the decision
(`CD-n`, `SC-n`, `Dn`, `Hn`) the sentence states. A sentence with no tag restates the rule before it. Each entry gives what the
section was ("Was") and what it will read ("Reads"). A section that is not named here is unchanged.

| Entry | Section | Statements |
| --- | --- | --- |
| 1 | The header: the phase of the codes | SC-4 |
| 2 | §23 intro: the session options (`ttol`, `dt_min`) | CORE-03, CORE-05; H3, H16, CD-119 |
| 3 | §23.1 rule 9: the order of a top's `in` port | D-11, CD-126, OWN-02 |
| 4 | §23.1 rule 6: a `set` re-checks every `where` it reaches | CHK-01, SC-4, CD-86; F2 |
| 5 | §23.1 rule 7 and a new rule: a param of an elaboration-value type | ELAB-09, D-15 |
| 6 | The Resolution of a composite param | CD-86, SC-4 |
| 7 | The Errors table | CD-105, SC-4, D-15 |
| 8 | §23's option table: the default temperature | SC-28 |

---

## Entry 1. The header of Part VIII (SC-4)

*Was*: "**Error codes.** This part owns `E08xx`. Their phase is *host* (§0.3): they are reported to the host program, not written
to a stream, and the analysis continues."

*Reads*: "**Error codes.** This part owns `E08xx`. Their phase is *host* (§0.3): they are reported to the host program, not
written to a stream, and the analysis continues. Two exceptions: `E0811` is of the *elaboration* phase (the top has a value
input, which no run can start from), and `E0810` refuses the analysis (a run needs a host source for every node port of the
top, rule 1). One condition has one code: a `where` that a host `set` makes false is `E0802` in every path, and `E0317`
remains the code of a `where` false at elaboration alone (§8.1.1)." [SC-4, CD-86]

---

## Entry 2. §23 intro: the session options (H3, H16, CD-119)

The table "Session options this specification refers to" gains two rows, and a sentence names how an option is given.

*Was*:

| Option | Read by | Default |
| --- | --- | --- |
| `reltol`, `trtol`, the default `ttol` | §17.1, §17.2, §17.3 | Appendix C.2 |

*Reads*:

| Option (run key) | Read by | Default |
| --- | --- | --- |
| `reltol`, `trtol` | §17.1, §17.2 | Appendix C.2 |
| crossing time tolerance (`ttol`): the `ttol` of a `cross` that gives none | §17.3 rule 2 | 1 ps, Appendix C.2 |
| minimum transient step (`dt_min`) | §17.2 | Appendix C.2.1 |

and, after the table: "An option has a **run key**, the name it has in the `[run]` table of the manifest (Part I, §3.6), on
the command line and in the host library's request: `reltol`, `abstol`, `vntol`, `trtol`, `temp`, `resolution`, `maxrounds`,
`maxmicro`, `nodeset`, `max_steps`, and the two of this entry. `ttol` gives the session's crossing time tolerance, the one a
`cross` that writes no `ttol` has (§14.9; the `ttol` a `cross` writes is a `param` value and wins, T1 row 17), and `dt_min`
gives the smallest step the transient takes (§17.2, the step floor of Appendix C.2.1). A value that is not finite and positive
is refused by the host before the run, naming the key." [CORE-03 AC 3; H3, H16]

Part V amends the sentence of §17.3 rule 2 ("`ttol` is a session option") with Part V (T9); this entry states the run keys
once. [CD-119]

---

## Entry 3. §23.1 rule 9: the order of a top's `in` port (D-11, CD-126)

Rule 1 is unchanged. Rule 9 keeps its order and gains the sentence that ties it to T2 (D-11: CD-126 against T2, the top's `in`
port that has both an `= value` and a host value; T2's `in` row states rule 9's order).

*Was*: "9. A top-level `in` port starts as §3.3.4 says: its `= value`, else the value the host gave it before the analysis,
else `Default::default()` of its type. When none of the three exists the analysis is refused with `E0187` naming the port."

*Reads*: 9. A top-level `in` port starts as §3.3.4 says: its `= value`, else the value the host gave it before the analysis,
else `Default::default()` of its type. When none of the three exists the analysis is refused with `E0187` naming the port.
This is the order of the `in` row of the ownership table (§5.2, T2): the `= value` of an `in` port is the value it has when no
instance connects it, which is the case of the top alone, and a connection at a placement discards it with `W0301`; the top
has no connection. A digital `in` port of the top that the host never wrote reads no value the language lacks: it is `E0187`
(Part VII, G.72), not an unknown. [D-11, CD-126; OWN-02]

(T21: confirmed. Part II's draft had reversed the order in §5.2.3; it now cites this rule.)

---

## Entry 4. §23.1 rule 6: a `set` re-checks every `where` it reaches (CHK-01 AC 4, F2)

*Was*: "6. A `set` is checked against the param's `where` (§8.1.1). A `set` that fails is refused (`E0802`) and changes nothing."

*Reads*: 6. A `set` is checked against every `where` it reaches: the `where` of the param, the `where` of every param that reads
it (T1 row 9), and the `where` of every module whose const generics and params it reads (T1 rows 9 and 11's module form).
The host re-evaluates them in the derivation plan that recomputes the params derived from the one set, whether the param has a
device pin or not, for a scalar and for each leaf of a composite alike, and for an immediate and for a scheduled `set` (rule 4).
A `set` that makes any of them false is refused with `E0802` and changes nothing: the value, the derived params and the
`where`s are as before. After a host `set` of a param that a signal's `where` reads (T1 row 11), the first commit of the
analysis is checked like any commit, with `E0231` (the signal's own rule; D-8). [CHK-01 AC 4; F2, SC-4, CD-86, D-8]

---

## Entry 5. §23.1 rule 7 and a new rule: a param of an elaboration-value type (ELAB-09 AC 3, D-15)

A param of an elaboration-value type (a `str`, a template, a closure type, a module type) is fixed at elaboration (§8.1.17):
the metadata (§21) lists it as not settable. D-15 asks the code of a refused `set` of it. The code is `E0803`: such a param
shapes the elaboration as a structural param does (the module placed through it, the text that chooses a branch), and a
structural param is what rule 7 already refuses with `E0803`.

*Was*: "7. A `set` of a structural param during a run is refused (`E0803`); the host re-elaborates (§8.1.2). A `set` that
would change the structure of an extern module (§8.5.10) is refused the same way, with `E0803`; in a `Dc` sweep that point
re-elaborates the instance."

*Reads*: 7. A `set` of a structural param during a run is refused (`E0803`); the host re-elaborates (§8.1.2). So is a `set` of a
param of an elaboration-value type (§8.1.17), at any time: such a param is fixed at elaboration, the metadata lists it as not
settable, and the host that wants another value elaborates again. A `set` that would change the structure of an extern module
(§8.5.10) is refused the same way, with `E0803`; in a `Dc` sweep that point re-elaborates the instance. [ELAB-09 AC 3; D-15]

(T21: `E0803` confirmed, and the code map's row of `E0803` now says so. Reasoning: `E0801` is the code of a path that is *not in* the metadata, and this path is in it, listed as not
settable; `E0802` is a wrong type or a false `where`, and the type is right. `E0803` is the one code about a param whose value
the elaboration consumed. The cheapest consistent choice is `E0803`; the user's word on D-15 would override it. `E0803` is not
touched in the code map beyond this: reaching it from a run-time `set` of a structural param stays L61, outside this
feature.)

---

## Entry 6. The Resolution of a composite param (CD-86, SC-4)

*Was* (last sentence of the Resolution "A host reads a carried tuple, array, struct, enum or `Option`, ..."): "A composite
param is set by the path of one leaf (`Top.f.num[2]`, `Top.p.x`, `Top.t.0`), before the run; the `where` of the param is
checked on the whole value after the write and a false one is `E0317`, a path that names no leaf `E0801`."

*Reads*: "A composite param is set by the path of one leaf (`Top.f.num[2]`, `Top.p.x`, `Top.t.0`), before the run; a scheduled
write of a leaf is refused with `E0806` (CD-105); the `where` of the param is checked on the
whole value after the write and a false one is `E0802`, as a `set` of a scalar is (rule 6); a path that names no leaf is
`E0801`." `E0317` is the code of a `where` false at elaboration alone. [CD-86, SC-4, CHK-01 AC 4, AC 5]

---

## Entry 7. The Errors table of §23.1 (CD-105, SC-4)

*Was* and *Reads*, row by row; rows not listed are unchanged.

| Code | Was | Reads |
| --- | --- | --- |
| `E0802` | A `set` gives a value of the wrong type, or one that fails the param's `where`. Refused. | A `set` or a host drive gives a value of the wrong type, or one that fails a `where` the `set` reaches (rule 6): the param's own, that of a param that reads it, that of a module that reads it; or a `set` of a param the instantiation derives (a param with no `set` of its own, rule 6's derivation plan). Refused; nothing changes. |
| `E0803` | A `set` of a structural param during a run, or one that would change the structure of an extern module. Refused. | A `set` of a structural param during a run, of a param of an elaboration-value type at any time (rule 7), or one that would change the structure of an extern module. Refused. |
| `E0806` | A host action scheduled for a time already past. | A host action scheduled for a time already past or later than the end of the analysis, or a scheduled write of a leaf of a composite param. |
| `E0811` | The top module has a value input, which the host cannot drive as a source (rule 1). | (unchanged text; the header now names its phase, elaboration, as the table says) |

The phase column of `E0811` is already *elaboration*. `E0810` keeps the phase *host* and the header says it refuses the
analysis. `E0801`, `E0804`, `E0805` are unchanged. [CD-105 option 1: the two rows widened, "ampliar as duas linhas"; SC-4
option 1: one code per condition and the header; CD-86]

(Note for T21: CD-105's third situation is "a time after the end of the analysis", and its fourth the scheduled write of a leaf of a
composite param; both are stated in the `E0806` row as decided, and `E0802`'s "param derived by the instantiation" is the
decision's second widening.)

---

## Entry 8. §23's option table: the default temperature (SC-28; moved here from the index draft by T21)

The row `temperature` of the table "Session options this specification refers to" reads, in its Default cell: "none: the model
reads `None` and chooses; the recommended fallback is `AMBIENT_TEMPERATURE` (300.15 K, 27 degrees C),
`temperature().unwrap_or(AMBIENT_TEMPERATURE)`" in place of "300.15 K". Appendix C.2 and C.2.1 say the same (Appendix C draft).
The Book follows (`:7645`, and the default cell of `:12042`: "none; models fall back to 27 degrees C"), under its review gate.
Text only; lands in phase 0. [TEXT-01; SC-28, §14.4]
