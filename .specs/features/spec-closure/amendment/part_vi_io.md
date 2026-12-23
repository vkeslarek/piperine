# Amendment draft: Part VI, Input and output

**Status**: draft of phase 0b (T10), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md` (T1 rows 5, 6 and 23; P1.4, P1.12, P2.9, the code map), `design.md` (D-4, D-12, D-14, F4, F7),
`spec.md` (STRM-01, STRM-02, GEN-01 to GEN-03, SM-03, POS-01, DIAG-03, OWN-02) and the decision entries CD-11, CD-22, CD-68, CD-120, SC-7.
A citation at the end of a statement names the requirement or decision it states. A sentence with no tag restates the rule before it.
`Option<T>` is written `T?`.
**Lands in** (rewritten by the fix of phase 0, round 3, R3-4: each section lands with the task that changes the code it states; the one list, row by row, is `compat/draft-receivers.md`): `docs/spec/part_vi_io.md`. Phase 0, T29: the deletion of the `finish` Resolution (SC-7). Held back: rules 2, 4 and 14 to T383, rule 15's warning record and the intro of §19 to T366, the named `let`s of §21 rule 5 to T53; the syntax, rule 10 and `E0601`, `E0602` to T207 (phase 5); rule 11 and `include_str` to T236 (phase 6); the anonymous component to T309 (phase 7); the stream table, `(t, n)`, §21's streams row and the warning table to T360 (phase 9); §22.9.1 to T123 and T285.

---

## 19. Streams and checks

The opening paragraph is unchanged but for one sentence. "Every other output is a stdlib function over it (§22.6); the two reserved streams are written by `finish`
and `check` alone (rule 4)" reads: "...; the two reserved streams are written by `finish`, `check` and the simulator alone (rule 4)." [D-12, STRM-01 AC 5]

A **record** is a set of named, typed fields written by one execution of one `emit`. A **stream** is the ordered sequence of records written under one
name, **by the whole design**: two sites with the same stream name, in any two instances, write one stream, in time order. A **site** is one `emit` in the
elaborated design: one statement in one instance. [STRM-01 AC 1; CD-22, F4]

**Syntax**

```
pub extern "intrinsic" fn emit<F: RecordFields>(#[stage(const)] stream: str, ..fields: F);   // §22.9
```

`emit` is a call (§3.2): its first argument is the stream name, a `str` known at elaboration (T1 row 5); each field `name: value` is one named field. There
is no macro definition and no `!` form (Appendix A.1 rule 4). *Replaces*: "its first argument is the stream name, relative to the instance (rule 2)". [STRM-01, POS-01 AC 3; T1]

> **Resolution.** The stream name is a text known at elaboration, because metadata lists every site with its stream (§21).
>
> **Deleted** (SC-7): the Resolution "A `finish` record ends the analysis when its `finish` field is true; otherwise it is recorded and the analysis goes
> on. The same holds for `fatal()`." `finish` writes `finish: true` (rule 15), so a record with `finish = false` cannot be written by the language;
> a record the host builds by hand is a test of the host's robustness, not a rule of the language. [SC-7]

**Static semantics**

- **10.** `emit` is allowed in a reaction and in `analog`; written anywhere else, or reached through a `fn` called anywhere else, it is `E0601` (T1: the effect `emits`, P4.2). A `fn` that calls
  it is callable only where `emit` is (§3, Appendix B.2). `emit("s");` among the items of a module body is an expression statement there, `E0404` (§10 rule 8). [STAGE-02; P4.2, T1]
- **11.** Each field's type implements `RecordValue` (§3.2.13). Field names are distinct within one `emit` (`E0604`). `RecordValue` holds for every type with `Repr`, for `str`, and structurally for a tuple, an array, a struct and an
  enum whose every part has it, `()` and a unit struct included (P1.4, P1.12): a field of type `()` is printed `()`. A type that is none of these (an elaboration value without a
  text leaf, a reference) is `E0606`. [NAME-03, NAME-08; P1.4, P1.12]
- **12.** In one stream, fields of the same name have the same type at every site **anywhere in the design**, in any module or instance. Two sites with disjoint field names are legal: the stream
  is the union of their fields. A conflict is `E0605`, which names both sites. `std`'s `log(severity, msg: str)` shares the stream `log` with a model's `emit("log", msg: 3u8)` only when their
  field names do not conflict; `log` is an ordinary stream and is not reserved. [STRM-01 AC 2, AC 6; CD-22]
- **13.** The types and field names of every site are metadata (§21).
- **14.** A site reached from `analog` that writes `sim` or `checks` is `E0603` (rule 4). The check follows calls: `require(…)` in `analog`, or in a `fn` called from `analog`, is that error. An `emit` whose
  stream is `sim` or `checks` is `E0603` wherever it is written: those two streams are written by `finish`, `check` (§22.6) and the simulator itself (rule 4) alone. [POS-04 AC 4; D-12]
- **15.** The fields of the reserved streams are the parameters of their writers (§22.6), and, for the simulator's own records, the fields below. `finish` writes `finish: true` and the `failed: bool` and
  `msg: str` it is given; `check` writes `kind: str`, `name: str` and the `pass: bool` and `margin: f64` it is given. A parameter left out writes no field, and an argument of another type is an error of the call (§3).
  A **warning** the simulator raises in a run is a record on `sim` with `kind: str` (`"warning"`), `code: str` (the `Wnnnn` code, `W0501`) and `msg: str`; a `force` or a `release` of the host (§23.1.3) is a record on `sim` with
  `kind: str` (`"force"` or `"release"`) and `target: str` (the path of the carrier). The fields of every other stream are free. [D-12, DIAG-03 AC 3; F4]
- **16.** *(new)* A stream name is identifiers joined by `.` (`mylib.trace`) and is one flat name: the dot is part of the name, it addresses no instance and
  no path. Any other spelling is `E0607`. A stream and a signal of one name are two things; the host decodes the stream when `--stream <name>` names it. [STRM-01 AC 3, AC 4; CD-22]

> **Resolution.** Rules 12 and 15 are stated here. (reworded: rule 12 now reads across the design)

**Dynamic semantics**

1. **What a record carries.** Besides its fields, every record carries the **instance path of its site**, the analysis, the **instant `(t, n)`** and, inside `analog`, the Newton iteration. `t` is the time `t` of the time
   point (not the tick it was rounded to), `n` the microstep; a record of the settle phase carries the time point's `t` and the index of its last microstep. A record is its declared fields and that context, and nothing else
   (§3.3.1): control takes a `bool` (§3.3.5), so a site is reached or it is not. [STRM-02 AC 1; CD-68]
2. **Names.** Stream names are **global**: `emit("conv", …)` in `top.adc` and in `top.dac` write the one stream `conv`, and each record carries the path of the instance that wrote it (rule 1).
   Two names are a **reserved stream** each: `sim` and `checks`. The simulator's own records, a warning (a loop that does not settle (§8.2.3), `W0501`, …) and a host `force` or `release`
   (§23.1.3), go to `sim`; `log` is the stream of the stdlib `log()` and is no reserved name (§22.6). [STRM-01 AC 1, AC 5, AC 6; D-12, CD-22]
   *Replaces*: "Stream names are relative to the instance… The simulator's own records go to the `log` stream of the instance concerned…".
3. **When.** unchanged.
4. **Only reactions decide.** A record written from `analog` depends on the path Newton took. It is a **trace** and nothing more. `sim` and `checks` take records from reactions only, through `finish` and `check`, **and
   the simulator's own records of rule 2**; an `emit` that names either is `E0603`. [D-12; T1 row 23]
5. to **7.** unchanged.
8. **Order.** Records of one stream are ordered by instant `(t, n)`. Within one microstep they are ordered by the instance path of the site, then by source order (§12.1.2). Records of the settle phase follow those of every
   microstep of their time point. Two sites in different instances of one stream interleave in this order. [STRM-01 AC 1; CD-22, CD-68]
9. unchanged.

> **Resolution.** Rule 5 in detail: the time point completes. Its microstep loop runs until nothing is pending and the settle phase runs; then the analysis ends, as at the stop time (§15 S6). In a `Dc` sweep the sweep ends at that
> point. In the operating point of a small-signal analysis no sweep is performed. (unchanged; the second Resolution about `finish = false` is deleted above)

> **Resolution.** Rules 7 and 8 are stated here. A record from the settle phase carries the time point's `t` and the index of its last microstep. Inside `analog`, a `fn` that calls `emit` writes under the path of the instance
> whose block called it. (unchanged)

The paragraphs **Checks** and **Reductions** are unchanged.

### Warnings *(new subsection of §19)*

A **warning** is a diagnostic of severity `warning`: it has a code `Wppnn`, is listed in the table below, changes no result and no exit status, and is reported with the errors
(at `check`, with its span) or, in a run, as a record on `sim` (rule 15). With `--deny-warnings` every warning is an error. A code names its part (`pp`) and the form (`nn`), and its row is in the table of that part (§0.2); the table below lists the three
warnings of the language by the section that owns each. [DIAG-03 AC 1, AC 2, AC 3; F5, CD-80, CD-100]

| Code | Condition | Phase |
| --- | --- | --- |
| §1.4.5 | `x as T` with `x` of type `T` (`W0101`) | elaboration |
| §8.1.7 | an `in` port with `= value` that an instance connects (`W0301`) | elaboration |
| §17.3 | the expression of a `cross` is not finite at a solution (`W0501`) | run |

[NAME-10, OWN-02 AC 5, DIAG-03 AC 4; CD-80, CD-32, CD-100]

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0601` | `emit` written, or reached through a function, outside a reaction and `analog`; `emit("s");` as a statement of a module body is `E0404` (§10 rule 8). (`E0122` is retired) | elaboration |
| `E0602` | The stream of an `emit` is not a `str` known at elaboration (T1 row 5), reported when the call is elaborated. | elaboration |
| `E0603` | A site reached from `analog` writes `sim` or `checks`, or an `emit` names either. | elaboration |
| `E0604` | A field name is repeated in one `emit`, or in one call of a function that declares a named variadic (§3.2.12), forwarded fields included. | elaboration |
| `E0605` | A field's type conflicts with another site of the same stream **anywhere in the design** (rule 12). | elaboration |
| `E0606` | A field's type does not implement `RecordValue` (§3.2.13). `()` no longer is such a type. | elaboration |
| `E0607` | *(new)* A stream name that is not identifiers joined by `.` (rule 16). | elaboration |

[CODE-01; T1, STRM-01]

**Example**

The example of the section is unchanged. A line is added after it: a stream is global, so the two instances of one module below write the single stream `trace`, each record with its path:

```rust
module Probe(p: Electrical) { }
digital for Probe { on settle() { emit("mylib.trace", v: v(p)); } }   // one stream `mylib.trace` for the design (rule 16)
```

---

## 20. Input data

Files are read at elaboration into `const`s; a run never reads a file.

`include_str(path)` is the text of a file, of type `str`. The stdlib parsers are functions over that text (§22.6): `const fn` leaves the language (P3.5).

**Syntax** *(replaces the declaration)*

```
pub extern "intrinsic" fn include_str(#[stage(const)] path: str) -> str;   // §22.6.4
```

`include_str` is a call of a `std` function (§3.2) whose argument is a `str` known at elaboration: a literal, a `const`, or any expression of stage `const` (T1 row 6, `#[stage(const)]`). There is no `!` form
(Appendix A.1 rule 4). [POS-01 AC 4; P4.5, SC-18]

**Static semantics.**

1. *Replaces* "`include_str` is a `const` expression, allowed in `const` items only (§14)": **`include_str` is legal wherever an expression is**, because its result has stage `const` when its argument does. A
   path later than `const` is `E0611` ("not a `str` known at elaboration"). `E0610` ("used outside a `const` item") is retired. [POS-01 AC 4; P4.1, T1 row 6]
2. to **6.** unchanged. (Rule 2's path is relative to the source file that contains the `include_str`; rule 6: a value read this way is a constant, not a param, with no gradient.)

> **Resolution.** Rules 3, 4 and 6 are stated here. An absolute path is accepted and is read as it is, not relative to the source file. (unchanged)

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0610` | *retired* | n/a |
| `E0611` | The argument of `include_str` is not a `str` known at elaboration (T1 row 6). | elaboration |
| `E0612` to `E0614` | unchanged | elaboration |
| §22.6.4 | A stdlib parser rejects the text (`E0706`). | elaboration |

The example of §20 is unchanged: each `parse_table(include_str(...))` and `parse_hex(...)` stands in a `const`, one of the places it is now legal in. [POS-01; EXC-01]

---

## 21. Metadata

**Static semantics** (rules 1 to 3 and 5 amended; rule 4 and rules 6 to 12 as noted)

1. A path is the names of the enclosing instances from the top module down, joined by `.`, then the item's name. An instance takes the name of the `let` that places it; a placement with no `let` is
   anonymous (rule 3). [CALL-03; CD-11]
2. An item made by a generation `for` is indexed: `cells[3][5]`, one index per enclosing loop, outermost first (Appendix F.3). Generated items of one name form an array (GEN-01), and a gap left by a pruned
   arm is read as `E0342`. [GEN-01; F7.1]
3. An instance with no `let` of its own is **anonymous**. It has a path component `<module>#[<k>]`, which the host reads and no source can write (`#` cannot occur in an identifier). [GEN-03; CD-11, CD-120, D-4]
   - `<module>` is the name at the head of the placement: a module, an alias or a name that holds a template. When the head is no path (`mk()(x)`, `(if K { a } else { b })(x)`) it is the name of the module the
     one leaf resolves to. The claim that the path is a function of the source text alone excepts these heads (D-4). [GEN-03 AC 2; D-4]
   - `k` is the 0-based position of the placement **as written** among the anonymous placements of that name in the enclosing module: the module body first, then the behavior blocks in file order. [GEN-03 AC 1]
   - An enclosing loop that is unrolled appends its index, outermost first: `idt#[0][1]`. [GEN-03 AC 3]
   - A placement pruned by a `const` choice (P3.7) leaves its `k` as a gap; a host that names the pruned instance gets `E0801`. [GEN-03 AC 4; P3.7]
   - The default table of `run` hides the items of anonymous instances. [GEN-03 AC 5]
   *Replaces*: the former spelling `<module>#<k>` with `k` counted "in source order of their callee, body and blocks alike, then in unrolling order". The earlier text and the code's `$` (R-7) both go.
4. unchanged.
5. `pub` decides what other models may use (§8.2). The host can observe everything: every item of the metadata, `pub` or not. A **named `let`** is such an item: the host reads `Top.g.id` when `id` is a `let` at the
   top level of the body or of an `analog` block of `g`, of a type with `Repr`; its value is the one at the accepted solution (rule 6). A path that names a `let` of a nested block, or of an elaboration-value type, is
   `E0801`. A `let` of an `analog` block that has the name of a param, a port, a signal or a body `let` of its module does not rename the item: **the item of the body keeps the path** and the shadowing `let` is not
   listed; one block that binds a name twice lists it once, with the value of its last binding. The `///` text of a quantity of a nature, a reaction, a definition and a generation is metadata, read in comment order; the docs of a statement are
   kept in the tree and have no other effect (A.4). [SM-03 AC 1 to AC 4; D-14, F7.2]
   *Replaces*: the sentence "`pub` decides what other models may use (§8.2). The host can observe everything." alone.

The table, rule 6 (the named `let` is an operating-point variable) and rules 7 to 12 are unchanged but for the row "operating-point variables", which reads "every named `let` at the top level of the body or of the `analog` block
(§11 rule 6), of a type with `Repr`; an OSDI model's opvars (§8.5)", and the row "streams and checks", which reads "every `emit` site, with field names and types (§19); a stream is one for the design". [SM-03, STRM-01]

> **Resolution.** Rule 3 fixes the spelling, because the order of drives (§4 rule 2) and of records (§19 rule 8) is the order of instance paths. `#` cannot occur in an identifier, so the name never collides with a `let`.
> Rule 6's "last accepted solution" and rule 8 are stated here. *(amended)*: the form is `<module>#[<k>]`, an index in brackets as a generated item is indexed, so a loop's index follows it.

**Errors.** Metadata raises no error of its own. A host read that names an anonymous or a pruned instance that does not exist, or a `let` rule 5 excludes, is `E0801` (§23).

---

## 22.9 Records (Part VII, restated here because §19 cites it)

*Replaces* the text of §22.9.1 rule 1 and rule 3, and §22.9.2 rule 2. The declarations of `RecordValue`, `RecordFields` and `emit` are those of §19 (the `emit` declaration gains `#[stage(const)]` on `stream`).

#### 22.9.1 `RecordValue`, `RecordFields`

1. `RecordValue` holds for every type with `Repr` (§2), for `str`, and **structurally**, by P1.12, for a tuple, an array, a struct and an enum whose every part has it: a struct with a text field, `(u8, str)`, `[str; 2]` and
   `Option<str>` are record values, and so are `()`, a unit struct, a single-variant enum and `[T; 0]`. A field of type `()` is printed `()`. No blanket impl is written, so nothing overlaps. A type parameter bounded by it has it. [NAME-03, NAME-08;
   P1.4, P1.12]
   *Replaces*: "`()` alone has no `Repr`: a field of type `()` is `E0606`" and "a struct, tuple, array or `Option` whose leaves are those types".
2. `RecordFields` is unchanged: an engine impl, one per anonymous record of a call.
3. `RecordValue` is an **intrinsic trait** (P1.4): its impls for the number types, `bool` and `str` are written in `std`, the structural ones are given by P1.12, and a written `impl` elsewhere is `E0187`. A struct or an
   enum is a `RecordValue` without a `#[derive]`; `RecordValue` is never written in a `#[derive]` (`E0904`). A text chosen at run time is a legal field: what travels is the selector, and the record
   writer prints the text of the leaf (a **text leaf**; ABI Part I; P2.9). [NAME-03, ELAB-08; P1.4, P2.9, CD-134]

#### 22.9.2 `emit`

1. unchanged.
2. The stream is a `str` known at elaboration (`#[stage(const)]`, T1 row 5): one that is not is `E0602`, and one that is not identifiers joined by `.` is `E0607`.
3. unchanged, and the streams are global (§19 rule 2).

---

## Notes for the other drafts (not text of Part VI)

- Part III (T7) holds §8.3.6 and the anonymous instance's other rules (CALL-03, GEN-03).
- Part VIII (T12): §23.1.3's `force` record names its fields as rule 15 does; the `E0801` row names the anonymous and pruned paths.
- `index.md` (T19): the §0.3 definition of `Pnnnn` and the table of severities; the warning table lives here (§19).
- ABI (T20): the text leaf of a record field, an `EmitField::Value` of `ValueType::Text` in the IR (P2.9; CD-134; PARA
  REVISAO, 2026-12-22).
