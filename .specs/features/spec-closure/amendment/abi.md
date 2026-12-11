# Amendment draft: the ABI document

**Status**: draft of phase 0b (T20), read by the review of T21 against the design. Nothing here is in `docs/abi/` yet.
**Target**: `docs/abi/` (`index.md`, `part_i_packaging.md`, `part_ii_tables.md`, `part_iii_code.md`, `part_iv_conformance.md`,
`annex_c_runtime_areas.md`, `annex_d_solver_phases.md`). A section is cited `ABI §n.m`.
**Sources**: `design.md`, `spec.md` (TEXT-02, CORE-04, ELAB-08, SM-18, CORE-01), `principles.md` (T4, this folder) and the decision
log of the review (`/var/tmp/spec-closure/decisions.md`) for CD-112 to CD-117 and CD-140; the ABI text is not language text:
a sentence that changes the contract of a device is marked **(contract)**, one that corrects the wording only **(wording)**.

**Lands in** (rewritten by the fix of phase 0, R2-7 and R2-9: the text lands with the task that changes the code): phase 0, T41
(the first-field bullets of §5.3, CD-112, CD-140); T285 (Entry 1, the text leaf of a record); T104 (Entries 4 and 11, the term kind
of `last_accepted`); T410 (Entry 2, §2.5 and its row of §13, CD-79); T412 (Entry 3's `known` field, CD-98); T398 (Entry 7, CD-4);
T409 (Entries 5, 6, 9, 10 and 12: `WHOLE_ARRAY`, §7.2 and V1 to V4 of CD-114, V4 to V7, CD-24, CD-45, CD-99, CD-101, CD-113, CD-115, CD-116); Entry 8 (§8.1.4) landed with T41. Round 3 (R3-4) added Entries 6 and 8; Entry 5's `EQUILIBRIUM` sentence is T104's. The one list is `compat/draft-receivers.md`.

**How to read a citation.** The tag at the end of a statement names the requirement or the decision it states (`CD-n`, `D-19`,
`ELAB-08`, ...). Each entry gives the section, what it was ("Was") and what it will read ("Reads"). A section not named here is
unchanged. The contract version does not move: the contract is major 1, minor 0, edited in place (Part IV §11, before the
first release).

| Entry | Section | Statements |
| --- | --- | --- |
| 1 | §1.6, new §1.7: the text leaf and the layout of an enum as a record field | ELAB-08, P2.9, CD-134 |
| 2 | §2.5: the long form of an array parameter | CD-79, CORE-04 AC 2 |
| 3 | §5.3: the encoding of a session net | CD-117, CD-98, CORE-04 AC 4 |
| 4 | §6.1, new §6.1.2: the term kind of `last_accepted` | D-19, SM-18, R-17 |
| 5 | §7.1: `is_static()`, `WHOLE_ARRAY` on `DISCRETE_PIN_CHANGED` | CD-140, CD-24 |
| 6 | §7.2: the checks of a function that writes nothing | CD-114 |
| 7 | §7.5 and §9.2: commit sites in source order | CORE-01 AC 1, CD-4 |
| 8 | §8.1.4: the message | CD-112 |
| 9 | §10: V4 and V7 and the checks between shapes | CD-113, CD-24, CD-45, CD-101, CD-99 |
| 10 | §13: the parameter's name | CD-115 |
| 11 | Annex C: the row of the term histories | D-19 |
| 12 | `index.md`: the citations | CD-116 |

---

## Entry 1. §1.6 and the new §1.7: records (ELAB-08, P2.9)

A record the host reads (a commit to a `RECORD_STREAM` pin, §4.2, or a trace buffer, §6.6) can carry a text chosen at run time
and an enum that has no `Repr` (`enum R { T(str), N(u8) }`, Part III §8.1 of the language specification). The leaf list and the
layout of those two are the ABI's.

### §1.6, the list of leaves

*Was*: "`leaf` is one of `BOOL` 1, `U8` 2, `U16` 3, `U32` 4, `U64` 5, `I8` 6, `I16` 7, `I32` 8, `I64` 9, `F32` 10, `F64` 11, all
little-endian."

*Reads*: "`leaf` is one of `BOOL` 1, `U8` 2, `U16` 3, `U32` 4, `U64` 5, `I8` 6, `I16` 7, `I32` 8, `I64` 9, `F32` 10, `F64` 11 and
`TEXT` 12, all little-endian. A `TEXT` leaf has the size and alignment of a `U32`." **(contract)** [ELAB-08 AC 2; P2.9]

### §1.7 (new) Record layouts

**1.7** A **record layout** is the `Layout` of a pin flagged `RECORD_STREAM` or of a trace. Its fields are the leaves of the
record, each named by its path in the value (`st.Data.n`, `bits[3]`, `t.0`), the names the host prints a column with. Two
leaves have no number to give: they are the following.

- **The text leaf.** A field of leaf `TEXT` holds an unsigned index, `U32`, into the texts the producer kept for that field.
  The solvers and the owner deliver the index unchanged and read none of it; the texts are not in the shape (a shape depends on
  structure only, 3.2), and the host reads them from the metadata the producer gave it, outside this contract. A record whose
  text is fixed has no `TEXT` leaf and no field: the stream and field names carry it. The index is below the number of texts
  the producer kept; a value past it is a defect of the producer, and the host names the field. **(contract)** [ELAB-08 AC 2]
- **An enum without `Repr` as a field.** The record carries the **tag** of the variant, a field of the least unsigned leaf that
  holds the number of variants, at the field's own path, then one field per leaf of each variant, at the path
  `<field>.<Variant>.<leaf>`, each at an offset of its own. The leaves of the variant the tag names hold the payload; the
  leaves of the other variants are zero and are **absent** (a leaf the type can hold and this row's value does not, as the
  payload of a `None`). A variant with no payload has the tag alone. The names live in the producer's metadata and the bytes of
  a net do not change. **(contract)** [ELAB-08 AC 3; CD-134]

A `Field` that names a leaf `TEXT` must have `count` 1. Validation (Part IV §10) reads `TEXT` as a constant of the group `leaf`
(V2) and its size and offset like those of any `U32` (V3(c)). [ELAB-08]

---

## Entry 2. §2.5, the long form (CD-79, CORE-04 AC 2)

CD-79's question was whether the owner will ever give distinct values per element in `create`. It is answered (a): the thunk
accepts it, falling to a strike of the clause only on the evidence of the phase-10 task.

*Was*: "**2.5** A `ParameterValue` gives initial bytes to one parameter. `discrete_pin` is the index of that parameter in
`discrete_pins` of the *default shape*. Its bytes MUST have the size of that pin's layout; for an array parameter, the size of
one element or of every element. A parameter's identity is its name (3.3); `create` takes an index because both parties hold the
default shape, where each name has one index, and no string need be compared per call."

*Reads*: "**2.5** A `ParameterValue` gives initial bytes to one parameter. `discrete_pin` is the index of that parameter in
`discrete_pins` of the *default shape*. Its bytes MUST have the size of that pin's layout, which is **the short form**; for an
array parameter the bytes have one of two sizes. **The short form** is the size of one element: every element starts with
those bytes. **The long form** is the size of one element times `element_count`: element *e* starts with the bytes from
`e · size` to `(e + 1) · size`, in the order of the elements. Any other size is refused at `create`, and the refusal names the
parameter and the two sizes it would accept (the name of V7(d)). The thunk of `piperine-abi` accepts both forms and hands the
device the bytes the shape's elements start with. A parameter's identity is its name (3.3); `create` takes an index because both
parties hold the default shape, where each name has one index, and no string need be compared per call." **(contract)** [CD-79;
CORE-04 AC 2]

---

## Entry 3. §5.3, the session nets (CD-117, CD-98)

*Was*: "**5.3 Session nets.** Several pins, of one instance or of many, MAY be linked to one session net. The layout of the pin
MUST be one into which the owner can encode the net's value: a real for `TEMPERATURE` and `RESOLUTION`; a boolean or a real for
an `ANALYSIS_*` net, which the owner sets to true or to 1.0. A `SESSION_PARAMETER` that the session does not provide is an
error at bind."

*Reads*: "**5.3 Session nets.** Several pins, of one instance or of many, MAY be linked to one session net. The layout of the pin
MUST be one into which the owner can encode the net's value, and the owner encodes it in the **first field** of the layout:

- a real for `TEMPERATURE` and `RESOLUTION`, of leaf `F64` or `F32`;
- a boolean for `TEMPERATURE_GIVEN` and for an `ANALYSIS_*` net, of leaf `BOOL` or `U8`, which the owner sets to true or to 1.0
  (a real field of leaf `F64` or `F32` takes 1.0 for true and 0.0 for false); `TEMPERATURE_GIVEN` follows the rule of the
  `ANALYSIS_*` nets: true when the run set its temperature;
- for `SESSION_PARAMETER`, the value the session gave, in the first field, of the type the pin's layout gives it.

The layout of a `SESSION_PARAMETER` pin is `{ v, known }`: `v` is the value, and the second field, named `known` and of leaf
`BOOL`, is set to 1 by the owner when the session gave the value, and left at 0 otherwise. The owner recognises that field
**for a pin of linkage `SESSION_PARAMETER` alone**: a field named `known` of a pin of another kind is an ordinary field. A
`SESSION_PARAMETER` that the session does not provide is an error at bind, unless the pin is `OPTIONAL` (5.4)." **(contract)**
[CD-117, CD-98; CORE-04 AC 4]

(The decision CD-117 says it is decided together with CD-98, the field `known`; the two are one paragraph. The `OPTIONAL`
exception is 5.4's existing rule, restated for the reader.)

---

## Entry 4. §6.1 and the new §6.1.2: the term kind of `last_accepted` (D-19, SM-18)

`last_accepted(x)` (language specification §14.15, §22.8.5) needs one thing the solver keeps and no existing term keeps: one real
per instance, the value a function wrote at the last accepted solution.

### §6, the `Term` listing

*Was*: `pub operator: u32, // @32  term_operator::DIRECT 1 | TIME_DERIVATIVE 2 | DELAY 3 | CONVOLUTION 4`

*Reads*: `pub operator: u32, // @32  term_operator::DIRECT 1 | TIME_DERIVATIVE 2 | DELAY 3 | CONVOLUTION 4 | LAST_ACCEPTED 5`
**(contract)** [D-19]

### §6.1, the equation and the table of operators

The equation of an unknown *x* gains one sum:

> Σ (direct terms) + d/dt Σ (time-derivative terms) + Σ (delay terms) + Σ (convolution terms) + Σ (last-accepted terms) = 0

and the table of `term_operator::` gains a row:

| `term_operator::` | The solver does | Reads |
| --- | --- | --- |
| `LAST_ACCEPTED` | uses the value the term's function wrote at the last accepted solution, kept from there on (6.1.2) | — |

The sentence "The four index fields are validated whatever the operator, and each is read only by the operator that the table
gives" is unchanged: `LAST_ACCEPTED` reads none of them.

### §6.1.2 (new) Last-accepted terms

**6.1.2** A `LAST_ACCEPTED` term adds to the equation, at each iteration of a solve, the value `v` that the term's function wrote
(`TERM_VALUE`) **at the last accepted solution**, and nothing else; it contributes `0` where no solution has been accepted, which
the call environment tells (below). **(contract)**

1. *Keeping the value.* At the acceptance of a solution, the solver stores the value the term's function wrote in that
   solution, one real per instance of the term. The operating point of a transient is a solution that is accepted: the first
   step reads its value. A solve that is not accepted (a Newton iteration, a rejected step, a retaken step, the internal stage
   of the integrator) stores nothing, and reading the term does not make a jump or restart the integrator. [SM-18 AC 3, AC 4;
   D-19, R-17]
2. *Where it is `None`.* The term has a kept value in a transient step and nowhere else: an equilibrium solve, an operating
   point, an `ac`, `noise` or `sens` analysis and the operating point of a transient contribute `0`. The language's
   `last_accepted(x)` is `Some` of the term's value exactly in a transient step or jump solve, which the function reads as the
   session net `ANALYSIS_TRANSIENT` (5.3) true and `EQUILIBRIUM` (the aspect of `is_static()`) 0, and `None` otherwise: an
   equilibrium solve, and every solve of an `ac`, `noise` or `sens` analysis, where `is_static()` is false in the small-signal
   sweep. The front end writes that choice, and the solver keeps no flag. [SM-18 AC 2; T21]
3. *No dependence.* The contribution is a constant of the solve, so it has no partial against any pin of that solve, and the
   solver ignores a partial the function declares for the value it writes to this term. [SM-18 AC 5]
4. *Sensitivity.* A sensitivity analysis along the trajectory (language specification §23.3) carries the kept value's
   sensitivity from the point that stored it, as for a delay term's history. [SM-18 AC 6]
5. *Who writes it.* The function that writes `TERM_VALUE` of a `LAST_ACCEPTED` term is an analog function (7.2) like any, and
   reads the same aspects (7.3); its value goes to `TERM_VALUE` and has one writer (V8, bind). A term of another operator is
   unchanged.

---

## Entry 5. §7.1, the call environment and the whole array (CD-140, CD-24)

### The environment sentence (CD-140)

*Was*: "`TIME`, `FREQUENCY`, `MINIMUM_CONDUCTANCE`, `SOURCE_SCALE` and `EQUILIBRIUM` are the language's `now()`, `freq()`, `gmin()`,
`source_scale()` and `analysis(Static)`."

*Reads*: "... and `is_static()`." The language has no analysis `Static`: the equilibrium solve is `is_static()` (language
specification §22.8 rule 5). The change is of wording and has no effect on the contract. **(wording)** [CD-140; TEXT-02]

(The Book's line that copied it, `book/content.html:10602`, is corrected with the Book, not here.)

### `WHOLE_ARRAY` (CD-24)

*Was*: "`Read.element` ... is `WHOLE_ARRAY` (`u64::MAX`), in which case the read holds an `ArrayView` (8.6)", valid for the three
aspects of a discrete pin.

*Reads*: "... in which case the read holds an `ArrayView` (8.6). `WHOLE_ARRAY` is valid for `DISCRETE_PIN_VALUE` and
`DISCRETE_PIN_PREVIOUS` alone: the view answers `CHANGED` for each element, so a whole-array read of `DISCRETE_PIN_CHANGED`
adds nothing and is refused (V4(e), section 10)." **(contract)** [CD-24]

### The call environment and the term kind (D-19)

The paragraph after the table of aspects names `EQUILIBRIUM` as the aspect that tells a `LAST_ACCEPTED` term's function whether a
point has been accepted (6.1.2 rule 2). No aspect is added: the table of aspects keeps its 28 rows and the count of the
paragraph ("eight aspects name none, the seven of the call environment and the step bound") is unchanged. [D-19]

---

## Entry 6. §7.2, a function that writes nothing (CD-114)

*Was*: "One that writes nothing is neither kind; its reads are checked for known constants and indices in range (V2, V3) and for
nothing else; this costs nothing, because neither solver calls a function that writes nothing."

*Reads*: "... its reads are checked for known constants, indices in range, and what must be zero (V1 to V4) and for nothing else;
this costs nothing, because neither solver calls a function that writes nothing. Checking more is harmless: the function is
never called." **(wording)** [CD-114]

---

## Entry 7. §7.5 and §9.2, commit sites in source order (CORE-01 AC 1, CD-4)

*Was* (§9.2): "Commits to the same bytes that apply in one microstep are ordered by (the instant each was made, the index of its
commit site, the order of the calls); the last is the value."

*Reads* (§9.2): "**9.2 Commits.** Commits to the same bytes that apply in one microstep are ordered by (the instant each was
made, the index of its commit site, the order of the calls); the last is the value. The index of a commit site is its position
in `commit_sites` of the reaction, and a producer lists the sites of the reactions of a body **in the order of the commits in
the source of the body**: two reactions that commit to one signal at one instant give the value of the last reaction in source
order. A commit removes the pending commits of its own site, ..." (the rest as it is). **(contract)** [CORE-01 AC 1; CD-4]

§7.5 gains the one sentence "A site's index is its position in the reaction's `commit_sites`; the producer numbers them in the
source order of the commits (9.2)." [CORE-01 AC 1]

---

## Entry 8. §8.1.4, the message (CD-112)

*Was*: "**8.1.4** The caller zeroes `message` before the call. The device writes it only when it returns `FAULT` or `RESHAPE`: a
code of its own choosing, and up to 248 bytes of UTF-8 text."

*Reads*: "**8.1.4** The caller sets `code` and `length` of `message` to 0 before the call; the bytes of `text` beyond `length` are
undefined (the caller does not clear the 248 bytes on a hot path). The device writes `message` only when it returns `FAULT` or
`RESHAPE`: a code of its own choosing, and up to 248 bytes of UTF-8 text, its `length` the number of bytes it wrote." **(contract)**
[CD-112]

---

## Entry 9. §10, validation

### V7(d) (CD-113)

*Was*: "(d) an array's initial value is neither one element nor every element long".

*Reads*: "(d) an initial value is not the length of one element, or, on an array pin, of every element": a **single-valued**
pin's initial value is checked too, by name of the rule, at the shape and not later at bind. **(contract)** [CD-113]

### V4(e), new (CD-24)

V4 gains a case: "(e) `WHOLE_ARRAY` in a `Read.element` of `DISCRETE_PIN_CHANGED`" (7.1). V4's cases are five and the count
at the foot of the section ("Eight of them have twenty-three cases between them") becomes twenty-four. [CD-24]

### The count, V2 and V3

V2's list of constants gains `TEXT` among the leaves and `LAST_ACCEPTED` among the term operators; no case is added (the groups
are those V2 names: "a constant is outside the group its field allows"). [ELAB-08, D-19]

### The one writer (CD-45) and the checks that need more than one shape (CD-101, CD-99)

The list "Checks that need more than one shape" is amended:

- *at bind*, "one writer per net; one writer per term value and per strength of a small-signal source" becomes "...; one writer
  per **written facet** of an analog table: a term value, a strength of a small-signal source, a crossing value, an
  operating-point variable, a limit's value and proposed value and a kernel aspect, each by one function" [CD-45]; the second
  writer is refused at bind, naming the table, the entry and the two functions. **(contract)**
- *at load*, one more check, before any instance is created: the **default shape** of every device type passes V1 to V9 once
  [CD-101]; **(contract)**
- *before V1*, a shape whose `size`, or a frame whose `size`, is under the size of the struct the reader knows (`Shape`,
  `FunctionFrame`, `ReactionFrame`) is refused, as 11.3 does for `Library` and `CommitQueue`. [CD-99]

(CD-45, CD-99 and CD-101 land in §10 by CORE-04 AC 1 and are drafted here with the sections they amend; the phase-10 tasks
implement each. If T21 reads them as outside T20's list, move the three sentences to Part IV §11 with no change of text.)

---

## Entry 10. §13, the shape against the default shape (CD-115)

*Was*: "A shape refused against the default shape | the instance path, the parameter number and what differs".

*Reads*: "A shape refused against the default shape | the instance path, **the parameter's name** and what differs". A
parameter's identity in this contract is its name (3.3), so the report gives the name. **(wording)** [CD-115]

The row "A refused host write" is unchanged. A row is added for the long form of 2.5: "A `ParameterValue` of a size 2.5 does not
allow | the instance path, the parameter's name and the two sizes it accepts". [CD-79]

---

## Entry 11. Annex C, the row of the term histories (D-19)

*Was*: "Term histories | for time-derivative terms, past values and currents; for delay terms, past values; for convolution terms,
the accepted samples of the value since the operating point, compacted under the term's tolerances, and the operating point's
value | analog solver | `terms` | acceptance of a solution | yes".

*Reads*: "Term histories | for time-derivative terms, past values and currents; for delay terms, past values; for convolution
terms, the accepted samples of the value since the operating point, compacted under the term's tolerances, and the operating
point's value; **for last-accepted terms, one real: the value written at the last accepted solution, the operating point's
included** | analog solver | `terms` | acceptance of a solution | yes". The restore puts the kept real back with the history. A
rejected step and the internal stage of the integrator do not reach it. [D-19, R-17; SM-18 AC 4]

Annex D gains one sentence, in "A transient step": "A `LAST_ACCEPTED` term contributes the real it kept at the last acceptance;
at acceptance the solver replaces it with the value its function wrote in the accepted solution (6.1.2)." [D-19]

---

## Entry 12. `index.md`, the citations (CD-116)

*Was*: "A section is cited as `ABI §n` for a chapter or `ABI §n.m` (or `ABI §n.m.k`) for a section ... A citation of a section that
the text does not hold is a defect."

*Reads*: the sentence keeps its text and adds the forms the guard reads: "`ABI §m, §n` and `ABI §m and §n` cite two sections, and
each is a citation". The six comments of `piperine-abi` that cite a section that is not there or the wrong one are corrected with
the code, and the guard of `ABI §n.m` citations reads the two forms above; a citation of an existing but wrong section has no
automatic guard and is kept by review. **(wording)** [CD-116; TEXT-02 AC 1]

**The line of Annex F** (identified by T21, checking every name of the "Now" column against `piperine-abi`): the row
"`Pod`, `pod_ref`, `pod_mut`, `pod_bytes` | `PlainData`, `plain_data_reference`, `plain_data_mutable`, `plain_data_bytes`" reads
"`Pod`, `pod_ref`, `pod_mut`, `pod_bytes` | `PlainOldData`, with `from_bytes`, `from_bytes_mut` and `as_bytes`", the names of
`raw/views.rs`. **(wording)** [CD-116]
