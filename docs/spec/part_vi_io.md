# Part VI. Input and output

A model writes records, reads files at elaboration, and exposes metadata. None of the three
feeds back into the simulation: no construct of the language reads a record, a run never
reads a file, and metadata is fixed before the first solve.

**Terms defined here:** record, stream, site (of an `emit`), trace, check, reduction,
reserved stream, metadata, path, gradient param.

**Error codes.** This part owns `E06xx`.

---

## 19. Streams and checks

There is one output function: `emit("name", field: value, …)` writes a typed record to the
stream `name`. It is declared in `std` (§22.9) as a function with a named variadic (§3.2.11),
and follows every rule of a call. Every other output is a stdlib function over it (§22.6); the
two reserved streams are written by `finish`, `check` and the simulator alone (rule 4).

A **record** is a set of named, typed fields written by one execution of one `emit`. A
**stream** is the ordered sequence of records written under one name, **by the whole design**:
two sites with the same stream name, in any two instances, write one stream, in time order. A
**site** is one `emit` in the elaborated design: one statement in one instance.

**Syntax**

```
pub extern "intrinsic" fn emit<F: RecordFields>(#[stage(const)] stream: str, ..fields: F);   // §22.9
```

`emit` is a call (§3.2): its first argument is the stream name, a `str` known at elaboration
(Appendix B.2.1, row 5); each field `name: value` is one named field. There is no macro
definition and no `!` form (Appendix A.1 rule 4).

> **Resolution.** The stream name is a text known at elaboration, because metadata lists every
> site with its stream (§21).

**Static semantics.**

10. `emit` is allowed in a reaction and in `analog`; written anywhere else, or reached through a
    `fn` called anywhere else, it is `E0601` (the effect `emits`, Appendix B.2.1). A `fn` that
    calls it is callable only where `emit` is (§3, Appendix B.2). `emit("s");` among the items
    of a module body is an expression statement there, `E0404` (§10 rule 8). A closure written in a definition that emits is
    `E0601` whether it is called or not. *(PARA REVISÃO)*
11. Each field's type implements `RecordValue` (§3.2.13). Field names are distinct within one `emit` (`E0604`).
    `RecordValue` holds for every type with `Repr`, for `str`, and structurally for a tuple, an array, a struct and an enum
    whose every part has it, `()` and a unit struct included (P1.4, P1.12): a field of type `()` is printed `()`. A type that
    is none of these (an elaboration value without a text leaf, a reference) is `E0606`.
12. In one stream, fields of the same name have the same type at every site **anywhere in the
    design**, in any module or instance. Two sites with disjoint field names are legal: the
    stream is the union of their fields. A conflict is `E0605`, which names both sites. `std`'s
    `log(severity, msg: str)` shares the stream `log` with a model's `emit("log", msg: 3u8)`
    only when their field names do not conflict; `log` is an ordinary stream and is not
    reserved.
13. The types and field names of every site are metadata (§21).
14. A site reached from `analog` that writes `sim` or `checks` is `E0603` (dynamic rule 4). The check
    follows calls: `require(…)` in `analog`, or in a `fn` called from `analog`, is that error.
    An `emit` whose stream is `sim` or `checks` is `E0603` wherever it is written: those two
    streams are written by `finish`, `check` (§22.6) and the simulator itself (rule 15) alone.
15. The fields of the reserved streams are the parameters of their writers (§22.6). `finish`
    writes `finish: true` and the `failed: bool` and `msg: str` it is given; `check` writes
    `kind: str`, `name: str` and the `pass: bool` and `margin: f64` it is given. A parameter
    left out writes no field, and an argument of another type is an error of the call (§3).
    A **warning** the simulator raises in a run is a record on `sim` with `kind: str`
    (`"warning"`), `code: str` (the `Wppnn` code, e.g. `W0501`) and `msg: str`, under the
    instance that raised it; it is delivered whether or not the run's `streams` names `sim`.
    A `force` or a `release` of the host (§23.1 rule 3) is a record on `sim` with `kind: str`
    (`"force"` or `"release"`), `target: str` (the path of the carrier or the node) and, for a
    `force`, `value: str`, the value as the host prints it; it is delivered whether or not the
    run's `streams` names `sim`.
    The fields of every other stream are free.
16. A stream name is identifiers joined by `.` (`mylib.trace`) and is one flat name: the dot is
    part of the name, it addresses no instance and no path. A part may be a keyword (`loop`): a name
   in a string is no identifier of the grammar. Any other spelling is `E0607`. A
    stream and a signal of one name are two things; the host decodes the stream when
    `--stream <name>` names it.

> **Amendment.** (question 30, decided 2026-12-24 by delegation) §19 rule 10 and Appendix B.2.1 row 22: in a reaction, `emit` stands in its body and not in its guard: an `emit` in a guard, or reached from one through a `fn`, is `E0601`. *(PARA REVISÃO)*

> **Resolution.** Rules 12 and 15 are stated here.

**Dynamic semantics.**

1. **What a record carries.** Besides its fields, every record carries the **instance path of
   its site**, the analysis, the **instant `(t, n)`** and, inside `analog`, the Newton
   iteration. `t` is the time `t` of the time point (not the tick it was rounded to), `n` the
   microstep; a record of the settle phase carries the time point's `t` and the index of its
   last microstep. A point of a `Dc` sweep has no time: a record written there carries the
   point, which is the swept param's path and its value, in place of `t`; a host reads the time
   as absent, and a record printed as a line starts with `@<swept param>=<value>` where one of
   a transient starts with `@<time>`. A record is its declared fields and that context, and nothing else
   (§3.3.1): control takes a `bool` (§3.3.5), so a site is reached or it is not.
2. **Names.** Stream names are **global**: `emit("conv", …)` in `top.adc` and in `top.dac`
   write the one stream `conv`, and each record carries the path of the instance that wrote it
   (rule 1). Two names are a **reserved stream** each: `sim` and `checks`. The simulator's own
   records, a warning and a host `force` or `release`, go to `sim` (static rule 15), which every
   design has whether or not its model writes it; `log` is the stream of the stdlib `log()` and is no reserved
   name (§22.6).
3. **When.** An output runs when the code around it runs: once per firing in a reaction; once
   per time point in `on settle()`; at every evaluation in `analog`. The last includes
   iterations and steps that are later rejected, which is how non-convergence is debugged. In a
   loop it runs at every iteration, and every record is delivered, in the order written; the
   records one evaluation of one instance may write are bounded (Appendix C.2.1), and one more is
   a panic (`E0105`), never a dropped record.
4. **Only reactions decide.** A record written from `analog` depends on the path Newton took.
   It is a **trace** and nothing more, which is why it reaches neither `sim` nor `checks`
   (static rule 14).
5. **`finish`.** A record on `sim` with `finish = true` ends the analysis at its instant,
   which is the last time point (§17.2.2).
6. **Per analysis.** `emit` in `analog` runs in equilibrium solves, transient steps and jump
   solves, and does not run in a small-signal sweep (§16.2). `emit` in a reaction runs
   wherever the reaction does (§16.2, second table).
7. **Rejection.** A record written by a reaction in a step that is later rejected does not
   exist (§17.2.3). A record written by `analog` in such a step stays (rule 3).
8. **Order.** Records of one stream are ordered by instant `(t, n)`. Within one microstep they
   are ordered by the instance path of the site, then by source order (§12.1.2). Records of
   the settle phase follow those of every microstep of their time point. Two sites in different
   instances of one stream interleave in this order. The records of different streams that one
   instance writes in one microstep are delivered in the order written (rule 3): the run of records
   is ordered by instant, then instance path, then source order, whatever their streams.
9. **No feedback.** No expression reads a stream. A record has no effect on any carrier,
   solve or event, except rule 5.

> **Resolution.** Rule 5 in detail: the time point completes. Its microstep loop runs until
> nothing is pending and the settle phase runs; then the analysis ends, as at the stop time
> (§15 S6). In a `Dc` sweep the sweep ends at that point. In the operating point of a
> small-signal analysis no sweep is performed.

> **Resolution.** Rules 7 and 8 are stated here. A record from the settle phase carries the
> time point's `t` and the index of its last microstep. Inside `analog`, a `fn` that calls
> `emit` writes under the path of the instance whose block called it.

A transient that ended on a `finish` record is not continued (§16.4 rule 5).

**Checks.** A **check** is a record on `checks`. It is written by an ordinary reaction,
through `require`, `cover` or `target` (§22.6). The language gives a check no meaning; the
host does (§23.2). A `require` record is a pass or a fail: its `pass` field is a `bool`. A verdict
(`piperine test`, a host's `Verdict`) judges and counts the records of `checks` that carry a
`pass`, a `require` among them. A `cover` is a hit count and is not one of them, and a record with
no `pass`, as a `target`, which reports a margin, is none either: neither is counted nor fails a
run; a host may show the margins beside the verdict.

> **Amendment.** (question 28, decided 2026-12-24 by delegation) §19: a failed `require` is a record; it does not by itself fail a run. `piperine run` ends with code 0 and `piperine test` judges the record. *(PARA REVISÃO)*

**Reductions.** A **reduction** over an analysis (a peak, a count, an integral of samples) is
an explicit signal written by a reaction. There is no end-of-analysis event: the host keeps
each target's last record (§22.6). A settle commit made at the stop time is dropped (§15 S6),
so a reduction reports the value it computed, not the one it stored.

### Warnings

A **warning** is a diagnostic of severity `warning`: it has a code `Wppnn`, is listed in the
table below, changes no result and no exit status, and is reported with the errors (at `check`,
with its span) or, in a run, as a record on `sim` (rule 15). With `--deny-warnings` every
warning is an error. A code names its part (`pp`) and the form (`nn`), and its row is in the
table of that part (§0.2); the table below lists the three warnings of the language by the
section that owns each.

| Code | Condition | Phase |
| --- | --- | --- |
| §1.4.5 | `x as T` with `x` of type `T` (`W0101`) | elaboration |
| §8.1.7 | an `in` port with `= value` that an instance connects (`W0301`) | elaboration |
| §17.3 | the expression of a `cross` is not finite at a solution (`W0501`) | run |

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0601` | `emit` written, or reached through a function or a function value (a closure, a function named as a value) called there or given to a call, outside a reaction and `analog`; `emit("s");` as a statement of a module body is `E0404` (§10 rule 8). | elaboration |
| `E0603` | A site reached from `analog` writes `sim` or `checks`, or an `emit` names either. | elaboration |
| `E0604` | A field name is repeated in one `emit`, or in one call of a function that declares a named variadic (§3.2.12), forwarded fields included. | elaboration |
| `E0605` | A field's type conflicts with another site of the same stream **anywhere in the design** (rule 12). | elaboration |
| `E0606` | A field's type does not implement `RecordValue` (§3.2.13). `()` no longer is such a type. | elaboration |
| `E0607` | A stream name that is not identifiers joined by `.` (rule 16). | elaboration |

**Example**

```rust,complete
module Dut(p: Electrical, n: Electrical, vo: Electrical, vi: Electrical, tj: Thermal) {
    hi: f64 = 1.2;
    lo: f64 = 0.0;
    signal ipk: Bit<f64> = 0.0;          // a reduction is state
}

digital for Dut {
    on settle() {
        require("head_hi", v(p, n) <= hi);
        require("head_lo", v(p, n) >= lo);
        target("gain_db", db20(v(vo) / v(vi)) - 40.0);       // a margin: met at or above zero
        cover("hot", temp(tj) > 400.0);
        let pk = ipk.max(p.inflow().abs());
        ipk <- pk;                                           // dropped at the stop time (§15): pk is reported below
        target("ipk_lim", 10m - pk);                         // the host keeps a target's last record (§22.6)
    }
}
```

A stream is one for the design, so the two instances of one module below write the single
stream `mylib.trace`, each record with its path:

```rust,complete
module Probe(p: Electrical) { }
digital for Probe { on settle() { emit("mylib.trace", v: v(p)); } }   // one stream `mylib.trace` for the design (rule 16)
```

A message with values in it is a record: `emit("log", msg: "overrange", vin: v(inp));`.
Fields are typed and formatting them is the host's business. There is no format-string syntax.

---

## 20. Input data

Files are read at elaboration; a run never reads a file.

`include_str(path)` is the text of a file, of type `str`. The stdlib parsers are functions over that text (§22.6): `const fn`
leaves the language (P3.5).

**Syntax**

```
pub extern "intrinsic" fn include_str(#[stage(const)] path: str) -> str;   // §22.6.4
```

`include_str` is a call of a `std` function (§3.2) whose argument is a `str` known at elaboration: a literal, a `const`, or any
expression of stage `const` (Appendix B.2.1, row 5, `#[stage(const)]`). There is no `!` form (Appendix A.1 rule 4).

**Static semantics.**

1. `include_str` is legal wherever an expression is, because its result has stage `const` when its path does (Appendix B.2.1, row 5). A path later than `const`, written there or reached through a function, is `E0188`. `E0610` is retired. `E0611` is retired.
2. The path is relative to the source file that contains the `include_str`.
3. The file is read once, at elaboration. Its content is part of the elaborated design. A
   later change to the file has no effect until the host re-elaborates.
4. The file **MUST** be valid UTF-8.
5. The type of a parsed array is the type the call is read at: the `const`'s, or the one any other position gives it (§1.4.4).
   A file that does not fit that type, in
   its rows or in their number, is an elaboration error.
6. A value read this way is a constant (§3.3.1), not a param, with
   no gradient (§21).

**Dynamic semantics.** None. No file is opened in any analysis, and no primitive reads one
during a run. Data that changes between runs is a param, set by the host (§23).

> **Resolution.** Rules 3, 4 and 6 are stated here. An absolute path is accepted and is read as it is, not relative to the source file.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0612` | The file cannot be read. The report names the resolved path. | elaboration |
| `E0613` | The file is not valid UTF-8. | elaboration |
| `E0614` | A parsed array does not fit the type it is read at (rule 5). The report names the file and the row. | elaboration |
| §22.6.4 | A stdlib parser rejects the text (`E0706`). | elaboration |

**Example**

```rust,complete
const IV:  [(f64, f64); 64] = parse_table(include_str("diode_iv.tbl"));   // whitespace columns
const ROM: [u32; 1024]      = parse_hex(include_str("boot.hex"));         // $readmemh format

module MeasuredDiode(a: Electrical, k: Electrical) {}
analog for MeasuredDiode { i(a, k) +> table_model(v(a, k), IV, "3E"); }   // cubic, error outside

module BootRom(in addr: Bit<u10>, out data: Bit<u32>) {
    signal mem: [Bit<u32>; 1024] = ROM;
    data = mem[addr];
}
```

---

## 21. Metadata

**Metadata** is what a compiled model tells its host without running. It is fixed at
elaboration.

A **path** is the hierarchical name of an item of the elaborated design:
`top.adc.dac.r[3].r`.

**Static semantics.**

1. A path is the names of the enclosing instances from the top module down, joined by `.`,
   then the item's name. An instance takes the name of the `let` that places it; a placement
   with no `let` is anonymous (rule 3).
2. An item made by a generation `for` is indexed: `cells[3][5]`, one index per enclosing
   loop, outermost first (Appendix F.3). Generated items of one name form an array (§8.2.7), and
   a gap left by a pruned arm is read as `E0342`. The host names an element by the
   indexes of its iteration, lists the elements that exist, and refuses the name of a gap (`E0801`).
3. An instance with no `let` of its own is **anonymous**. It has a path component
   `<module>#[<k>]`, which the host reads and no source can write (`#` cannot occur in an
   identifier).
   - `<module>` is the name at the head of the placement: a module, an alias or a name that holds
     a template. When the head is no path (`mk()(x)`, `(if K { a } else { b })(x)`) it is the name
     of the module the one leaf resolves to: for these heads alone the path is not a function of
     the source text.
   - `k` is the 0-based position of the placement **as written** among the anonymous placements of
     that name in the enclosing module: the module body first, then the behavior blocks in file
     order.
   - An enclosing loop that is unrolled appends its index, outermost first: `idt#[0][1]`.
   - A placement pruned by a `const` choice (§8.3.14) leaves its `k` as a gap; a host that names
     the pruned instance gets `E0801`.
   - The default table of `run` hides the items of anonymous instances.
   - A `let` of a behavior block names the instance it places, as a `let` of the body does. When an
     item of the module body, or the instance of an earlier `let` of a block, already has the name,
     the instance is anonymous: a path names one instance *(PARA REVISÃO: spec-closure T315)*.
4. Metadata does not change during a run. A `set` of a structural param makes the host
   re-elaborate (§8.1.2), which produces new metadata.
5. `pub` decides what other models may use (§8.2). The host can observe everything: every
   item of the metadata, `pub` or not. A **named `let`** is such an item: the host reads
   `Top.g.id` when `id` is a `let` at the top level of the body or of an `analog` block of `g`,
   of a type with `Repr`; its value is the one at the accepted solution (rule 6). One whose value places an instance or
   reads the past of a carrier is read like any other: `let late = 2.0 * delay(d, 1n);` reads the output of `delay`, and
   `let l = Load(d);` the result of `Load`. A path that
   names a `let` of a nested block, or of an elaboration-value type, is `E0801`. A `let` of an
   `analog` block that has the name of a param, a port, a signal or a body `let` of its module
   does not rename the item: **the item of the body keeps the path** `Top.g.rd`, and the
   shadowing `let` is read at **`Top.g.analog.rd`**, as ngspice reads its `@g[rd]` beside the
   param. Every top-level `let` of an `analog` block is read under `analog`, the one that
   shadows nothing at both paths; `analog` is a keyword, so the component names no item, and a
   path under it that names no such `let`, a body `let` among them, is `E0801` *(PARA REVISÃO:
   the coordinator's ruling of 2026-12-22, SM-24)*. One block that binds a name twice lists it
   once, with the value of its last binding. A parent module reads the same `analog` `let` at
   `inst.analog.name`, the one path it shares with the host (§8.2.8; PARA REVISÃO, SM-29). The `///` text of a quantity of a nature, a reaction, a definition and a generation
   is metadata, read in comment order; the docs of a statement are kept in the tree and have no
   other effect (A.4). A named `let` is an item and no statement here: its `///` text is metadata, listed under the name it
   binds, one at the top level of an `analog` block included *(PARA REVISÃO: the coordinator's ruling of 2026-12-24)*.

| Item | From | Host operations |
| --- | --- | --- |
| params | the body: type, default, `where`, structural or not, `///`; per instance, the origin of the value (rule 11) | `list`, `get`, `set` (checked) |
| aliases | every alias of the design (§8.6): its path, its target, its bindings as written, `///`, the paths of the instances placed through it (rule 12) | `list` |
| ports | the port list, each with its direction and its type as the source writes it (`Bit`, `Bit<u8>`, `[Bit; 4]`; an argument written as a generic parameter reads as the type it took); the items and the carriers of the netlist write their types the same way, and a signal of a child the top reads is no port of the top | `list` |
| public items | `pub` | `list`, probe |
| every node, branch, carrier, drive and instance | the elaborated netlist | probe and record by path, read-only |
| operating-point variables | every named `let` at the top level of the body or of the `analog` block (§11 rule 6), of a type with `Repr`, a `let` of the `analog` block also under `analog` (rule 5); every signal the `analog` block defines, since a `print` reads it *(PARA REVISÃO: the coordinator's ruling of 2026-12-24)*; an OSDI model's opvars (§8.5) | `get` after an analysis |
| streams and checks | every `emit` site, with field names and types (§19); a stream is one for the design, and the metadata lists it once for each instance that writes it, by the path of the instance and the name of the stream (`Top.p.beat`), which tells the host who can write it *(question 63, decided 2026-12-24 by delegation, PARA REVISÃO)*; its fields are listed as the union of those of its sites (§19 rule 12), a text a site writes among them | `list`, subscribe before the run |
| gradients | every gradient param | `∂(record)/∂p` after an analysis (§23.3) |

6. The host reads an operating-point variable (§11 rule 6) by path after an analysis. Its
   value is the named `let` evaluated at the last accepted solution: of each sweep point in
   `Dc`, of the operating point in `Ac` and `Noise`. A `let` that panics when it is evaluated for the host does not fail the run:
   that read fails with `E0105`, naming the `let`, the instance and the time, and every other value of the run stands. Its cell of
   a table is absent, and the panic is a warning on `sim`.
7. A **gradient param** is an `f64` param that reaches a contribution, a probe-reading
   expression or an event time. The set is found by dependency analysis at elaboration.
8. The settings of a run (`temperature`, `multiplicity`) are no params of any instance and are not listed with them: a
   model reads them through `temperature()` and `multiplicity()` (§8.5.2). `m` is a param where a model declares it
   (§8.5.1), and a model that implements `InstanceMultiplicity` makes the simulator apply its `count` (§8.5.6); the metadata
   lists `m` as any other param.
9. An `extern "osdi"` module's params, operating-point variables, noise sources and internal
   nodes appear under the descriptor's names (§8.5).
10. A param with no gradient is listed as having none, with the reason: it only selects, it
    feeds only discrete values that are not real, it is structural, an initial value
    reads it, it is no `f64`, it belongs to
    an `extern "osdi"` instance, or the session excludes it (`exclude_gradients`, §23.3.6). Every
    other `f64` param is a gradient param. The metadata gives `yes` for a gradient param and
    else the reason: `selects`, `discrete only`, `structural`, `initial value`, `not f64`, `excluded` or `foreign`.
11. Each param of an instance has an **origin**, the last of these that bound it: `default`,
    the module's default; `alias <path>`, the alias whose block gave the value, which of the
    aliases of the chain that bind the param is the one nearest the placement (§8.6.5); `placement`, the instance's param block; `host`, a `set`
    accepted since elaboration (§23). An `Option` param no one bound has the origin
    `default`. A param bound by an alias is a param of the instance like any other: `set`,
    sweeps and gradients address it by the instance's path, and there is no `set` of an alias.
12. Each alias is listed with its target as written, its bindings as written, and the paths of
    the instances placed through it, directly or through an alias whose target it is, in the
    order of rule 3, a generation `for` included (rule 2). An alias with no instance is listed
    with none.

> **Amendment.** (question 82, decided 2026-12-24 by delegation) §21: the output a host selects when none is named leaves out an array of more than 1 024 elements, with a warning that names it; `print` names it or an element of it. *(PARA REVISÃO)*

> **Amendment.** (question 44, decided 2026-12-24 by delegation) §21 rule 6: the panic of a body `let` that only the host reads fails that read, not the run. *(PARA REVISÃO)*

> **Amendment.** (question 76, decided 2026-12-24 by delegation) §21 rule 6: a `let` of the body read at the instant of a host `set` is computed with the new param; a signal read there keeps the value it held. *(PARA REVISÃO)*

> **Resolution.** Rule 3 fixes the spelling, because the order of drives (§4 rule 2) and of
> records (§19 rule 8) is the order of instance paths. `#` cannot occur in an identifier, so
> the name never collides with a `let`. The position stands in brackets, as a generated item is
> indexed, so a loop's index follows it. Rule 6's "last accepted solution" and rule 8 are
> stated here.

**Dynamic semantics.** None. Reading metadata runs no model code.

**Errors.** Metadata raises no error of its own. A host read that names an anonymous or a pruned
instance that does not exist, or a `let` rule 5 excludes, is `E0801` (§23). Errors of the host operations in the table are `E08xx` (§23).
