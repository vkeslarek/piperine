# The variant of an enum param as a key of the body: design

Status: design. No product code was written. Base: `sc-elimination` `dc58b0f0d`; the texts called "old" are those of
`origin/sc-join-32` `5f996ff71` (join 32 changed §11 rule 3; §8.1.2 is the same on both). Brief:
`/var/tmp/spec-closure/next-lane-presence-key.md`. Written for the agent that implements it.

## 1. The rule

> A param whose type is an enum has two parts: **which variant it holds** and **what that variant carries**. A
> structural position that reads only which variant it is makes the variant structural and leaves what it carries a
> value of the run.

`Option<T>` is the enum the std declares with `Some(T)` and `None`, so for an optional param "which variant" is
"given or not" and "what it carries" is the value. Nothing in the rule names `Option`, `is_some` or `ic`: a param of
`enum Drive { Off, Fixed(f64), Ramp(f64, f64) }` read by `match drive { Drive::Off => ..structure.. }` falls under it
the same way.

The rule is the one §11 rule 3 already has for a struct ("of a composite, only the part that is read counts"),
carried to the one composite that has a part without a field name. What reads the variant alone is decided as that
bullet decides what reads a field alone: a pattern test (`Some(_)`, `None`, `Drive::Off`), and a call of a function
whose body reads nothing of its argument but the variant (`is_some` and `is_none` are such functions of the std, by
their bodies and not by their names).

What follows from it, with `icvds: Option<f64>` of `Mos1` and its hold
`if icvds.is_some() && held { v(d, s) +> icvds.unwrap(); } else { i(d, s) +> 0.0; }`:

| the instance | body | unknown of the hold | `set` of `icvds` after `open` |
|---|---|---|---|
| `icvds` not given | "not given": the selector is false whatever the solve holds, the branch is a flow branch | none | any value: `E0803` (it would change the variant) |
| `icvds: 0.2` | "given" | one flow | another value: taken, as a `set` of any param; `None`: `E0803` |
| `icvds: 0.4` | the same "given" body | one flow | the same |

Two bodies, never one for each value. Before `open` a request param may change the variant as it may change any
structural value: the design is elaborated with it (§23.1 rule 5).

A param whose value is read in a structural position (`if icvds.unwrap_or(0.0) > 1.0 { ..structure.. }`) is structural
whole, as today: the rule only says that reading the variant is not reading the value.

## 2. The texts

### 2.1 MSL §8.1.2 (`docs/spec/part_iii_structure.md`)

**Old**, the last two sentences of the rule:

> One reader is not of this kind and is kept as it is: a param that alone selects the kind of a branch is structural
> (§11 rule 3), which is **exception** 11. A structural param is fixed at elaboration; a host `set` of it during a run
> is refused (§8.1.24).

**New**, those two sentences unchanged and one paragraph after them:

> A param is structural by the part that is read. Of a param whose type is an enum, which variant it holds is one part
> and what the variant carries is another. A position of this rule that reads only which variant it is (a pattern that
> binds nothing of what the variant carries, or a call of a function whose body reads no more of that argument) makes
> the **variant** structural, and what it carries stays a value of the run: a host reads it, sets it, sweeps it and
> differentiates by it as any param. For an optional param the variant is whether it is given: `p.is_some()` in a
> condition that chooses structure fixes that `p` is given, and `p.unwrap()` beside it reads the value the run holds. A
> position that reads what the variant carries makes the param structural whole. *(PARA REVISÃO)*

### 2.2 MSL §8.1.24

**Old:** "A host `set` of a structural param during a run is refused. The host re-elaborates."

**New:** "A host `set` of a structural param during a run is refused. The host re-elaborates. Of a param whose variant
alone is structural (§8.1.2), a `set` that keeps the variant is a `set` of a value and is taken; one that changes it
(a value for a param that was not given, `None` for one that was) is refused as a `set` of a structural param."

### 2.3 MSL §11 rule 3, first bullet (`docs/spec/part_iv_behavior.md`)

**Old**, its last sentence (join 32):

> An operand that reads an optional param decides nothing: that param would be structural by its value, one body for
> each, and no `set` of it.

**New:**

> An operand that reads only which variant a param holds (§8.1.2) decides by the variant, and the variant is
> structural: `given.is_some() && held` is false whatever the solve holds for an instance that does not give `given`,
> and is a selector of the run for one that does. An operand that reads what the variant carries decides nothing: that
> param would be structural by its value, one body for each, and no `set` of it.

### 2.4 MSL §23.1 rule 7 (`docs/spec/part_viii_host.md`)

After "A `set` of a structural param during a run is refused (`E0803`); the host re-elaborates (§8.1.2)." add:

> Where only the variant of a param is structural, the refusal is of a `set` that changes the variant; the metadata
> lists the param as settable and says that its variant is fixed.

`E0803` keeps its row in the two error tables; no code is added. `E0452` is untouched: it is about an optional
*argument of an intrinsic item*, which stays decided whole.

### 2.5 ABI (`docs/abi/`)

No table, flag or aspect changes. §9.3 gains one paragraph:

> A parameter of which only one part selects the shape (MSL §8.1.2: which variant an enum holds) is an ordinary
> parameter and is not flagged `STRUCTURAL`. The producer declares a **where condition** (4.2, 9.4) that holds while
> the parameter has the variant its shape was built for, named `variant of <parameter>`. A host write that changes the
> variant is therefore refused by 9.4, whoever the host is; the owner that knows the design refuses it before that,
> naming the param (MSL §23.1 rule 7).

Why a where condition and not a new flag: the generated code of the "given" body reads the value without testing the
tag, so a write of `None` that reached it would run with stale bytes, a silent value. The contract already has the
mechanism that refuses a host write by what the device computes from it; a new flag would be a second one.

## 3. What a host `set` on an absent optional does

| when | `m1.icvds = 0.3`, not given in the source | `m1.icvds = 0.3`, given as `0.2` | `m1.icvds = None`, given |
|---|---|---|---|
| request param, `--param`, a point of a host sweep, a draw (before elaboration) | the design is elaborated with it given: the "given" body | a value: the "given" body, same library | elaborated as not given |
| after `open`: `set`, a scheduled `set`, a live write | `E0803`: "`m1.icvds` is not given, and whether it is given selects the body at elaboration: give it as a request param (before `open`) or re-elaborate" | taken; the hold and the first iterate read 0.3 | `E0803`, the same sentence with "is given" |
| a `Dc` sweep of `icvds` inside one run | `E0803` before any point | each point is a `set` of a value | not expressible (a sweep steps numbers) |

Never ignored, and never a silent rebuild inside a run. A sweep of the host over `icvds` builds one library whether
the source gives it or not: every point has the variant `Some`, so every point has the same key and the cache answers.

## 4. The design

**Constant evaluator** (`elaboration/constants/bindings.rs`, `Bindings`). A binding today binds a value. It gains the
form "variant known, carried values unknown". Folding a pattern test or a variant-only function against it gives a
constant; folding anything that reads what it carries gives "does not fold", which is what a read of a run param gives
today. No expression kind is added.

**Classification** (`elaboration/structure/structural.rs`, `StructuralParamReads`). `of(expression)` returns the
params an expression reads; it returns, for each, the part read: whole or variant. The walk that already follows
"only the part that is read counts" through `let`s and called functions (`let_value`, `collect_input`, with a `part`
path) takes one more kind of part. `reads_an_optional` and its two uses (`deciding_parts`, `folded_condition`) go: an
operand that reads a variant decides, one that reads a carried value does not fold and so decides nothing, by the
evaluator and with no test of the param's type.

**The key of a body** (`request_body`, `body_key`, `fold_bindings`). A key entry is `(param, value)` today; for a
param structural by variant it is `(param, variant)`. Precedent of a key that is not the value: `is_initial`
(`initial_params.rs`).

**IR** (`piperine-ir/src/model/body.rs`). `BodyParam.structural: bool` becomes
`structure: ParamStructure { Free, Variant, Whole }` (`Free` is today's `false`, `Whole` today's `true`). Printer,
parser and `Ir::check` follow; `Ir::check` refuses `Variant` on a param whose type is no enum. The body's `check`
(the joined `where`) gains the conjunct "the variant is the key's" for each `Variant` param, labelled
`variant of <param>` in `check_label`: that is the where condition of 2.5, printed by the code that prints every
`where`.

**Readers of `structural`**, each told which of the two it means:

| reader | `Variant` is treated as |
|---|---|
| `DiscretePinFlag::Structural` (plan, shape) | not structural: the net takes writes |
| api `metadata.rs` `ParamInfo` | `settable: true`; `structural` becomes the three-valued `structure` (the Python host's `host_surface.tsv` row follows) |
| api `ParamTarget::refuse_structural`, `session.rs`, `compiled_design.rs` | compares the variant of the written value with the held one: equal is no refusal, different is `E0803` with the sentence of section 3 |
| solver live writes (`analyses/transient/live/param_writes.rs`, `live.rs`, `last_instant.rs`, `circuit/instance.rs`, `circuit/bind.rs`) | an ordinary param; the where condition is their refusal (ABI 9.4), which they run already |
| gradients (`piperine-plan/src/gradient.rs`, `plan/builder.rs`) | an ordinary param: a given value has a derivative |
| the batch runner (`piperine-api` `batch/`) | a point that changes the variant is "a structural value before elaboration"; one that keeps it is a `set` |

## 5. Steps, each with its tests

Each step is one implementer, one or two commits, and leaves the suite green.

**Step 1. The texts.** Sections 2.1 to 2.5 into `docs/spec/` and `docs/abi/`, each marked *(PARA REVISÃO)* until the
user reads them. Test: the spec and ABI builders pass; `SpecTables` still finds every error row.

**Step 2. `ParamStructure` in the IR, value-preserving.** The enum, printer, parser, `Ir::check`; every reader of
section 4 compiled against it, `Variant` produced by nobody yet. Tests: the IR text round trip holds the three words;
`Ir::check` refuses `Variant` on an `f64` param by name; every existing suite is green with 0 re-pins.

**Step 3. The evaluator and the classification.** The partial binding, the part "variant" in `StructuralParamReads`,
the key by variant, `reads_an_optional` removed, the where conjunct. Tests in
`piperine-language/tests/elab_values/options.rs` and `elab_structure`, by counts:

- two `Mos1` with `icvds` 0.2 and 0.4 (`/var/tmp/sc-join-logs/join32/eleft/ic.msl`): **1** `Mos1` body; with a third
  that gives none: **2** bodies;
- a module with a selector `ic.is_some()` alone, placed with 0.2, 0.4 and not given: **2** bodies (today 3: this is
  the pin of `options.rs` that moves, and the reason written beside it is this rule);
- a module that reads `ic.unwrap_or(0.0) > 1.0` in a structural condition: one body for each value, as today;
- a user enum `Drive { Off, Fixed(f64) }` matched in a structural condition: **2** bodies for `Off`, `Fixed(1.0)`,
  `Fixed(2.0)`;
- `piperine-parity/tests/source_behavior/decided_selectors.rs`: the counts join 32 re-pinned upwards go back down: a
  transistor without `ic` has 3 unknowns fewer than one with the three given
  (`a_transistor_keeps_the_flow_of_its_holds_whether_or_not_ic_is_given` is rewritten to assert the difference, with
  the reason);
- the inverter of `iteration_bench`: 3 flows for each transistor gone (the figure of section 5.6 of
  `unknown-elimination-design.md`: 11 unknowns to 5).

**Step 4. The host.** `refuse_structural` by variant, metadata, batch runner, Python surface. Tests in `piperine-api`
(`host`, in a memory-capped scope) and the CLI: `set` of a given `icvds` gives the records of the run elaborated with
that value (equal records); `set` of a value on an absent one and `set` of `None` on a given one are `E0803` with the
param's path in the message; a sweep of `icvds` over 5 values compiles **1** library (the compiler runs counted by
`CompileTiming`), for a source that gives it and for one that does not; a gradient by a given `icvds` equals a finite
difference of two runs.

**Step 5. The solver's own refusal.** A test with the solver alone (no api): a live write of `None` to the param net
of a "given" body is refused by the where condition `variant of icvds`, and the instance keeps its value. Expected to
pass with no product code after step 3; if it does not, the conjunct is not reaching the shape, and that is the fix.

**Step 6. The std and the twins.** Nothing of `std::spice` is edited. The parity cells of the MOS, BJT and diode
twins run inside their `ToleranceContract`; the cells whose unknown count is pinned are re-pinned downwards, each
with the count before and after.

## 6. Risks

- **A model that reads the value structurally by accident.** `let initial_given = icvds.unwrap_or(0.0) != 0.0 || ..`
  (`mos1.msl` 426) reads the value; if a structural position ever reads `initial_given`, the param is structural whole
  again and the body per value returns, a loss of speed and of `set` though not of results. Step 3's first count (two
  values, one body) is on the real `Mos1` to catch it.
- **The right operand.** Join 32's condition "where `p` is the right operand, the selector is decided only if the left
  one writes no record and cannot fault" stays as written and applies to a variant read like any other.
- **Metadata change.** `structural: bool` becomes three-valued in the api and in Python. A host that tested the
  boolean reads `settable` instead; the surface file holds the two hosts together.
- **A `set` the api takes and the where condition refuses** would be a defect of step 4 (the two must agree); step 5
  keeps the second honest by itself.
- **Not checked here:** whether the evaluator's partial binding meets a case in `match` lowering that needs the whole
  value (a guard that reads the payload). The rule says such a read makes the param structural whole; step 3 owes a
  test of a guard.

## 7. Questions for the user

**P1. Is the rule about enums, or only about optional params?** Example: `enum Drive { Off, Fixed(f64) }` and a model
that writes `match drive { Drive::Off => { i(a, b) +> 0.0; } Drive::Fixed(level) => { v(a, b) +> level; } }`. With
the rule as written, `Off` or `Fixed` selects the body and `level` can be swept; with a rule for `Option` only, each
`level` is a body. *Recommendation:* enums. It is the same code path, it is the rule §11 rule 3 has for a struct, and
an `Option`-only rule would be a special case.

**P2. A `set` that changes the variant after `open`: refuse, or rebuild?** Example: a session opened with `icvds` not
given, then `session.set("m1.icvds", 0.3)`. *Recommendation:* refuse with `E0803`, as every structural `set` is
today, and say in the message to give it before `open`. A rebuild inside `set` would compile for seconds inside a
call that otherwise costs microseconds, and would be the only `set` that does.

**P3. The code.** A variant change reuses `E0803` ("a `set` of a structural param"). *Recommendation:* reuse it; the
message says which part is structural. A new code would name the same refusal twice.
