# Amendment draft: Part IV, Behavior

**Status**: draft of phase 0b (T8), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md` (P1 to P5, T1 to T3, the code map), `d3-cross-tolerances.md`, `design.md` ("Spec amendment plan")
and `spec.md`. A citation at the end of a statement names the requirement or decision it states (see `principles.md`, "How to
read a citation"). A sentence with no tag restates the rule before it. `Option<T>` is written `T?` (P1.18) in every
signature and example of this file, as the amended spec will print it.
**Lands in** (rewritten by the fix of phase 0, round 3, R3-4: each section lands with the task that changes the code it states; the one list, row by row, is `compat/draft-receivers.md`): `docs/spec/part_iv_behavior.md`, §13 and §14. Phase 0, T27: §14.7.2a, §14.4.6, the Verilog-AMS citations. Held back: §14.2.3 to T94 (with T103 and T205 for its parentheses), `E0459` to T85, §14.7.5's reaction clause to T274, §14.8.1 to T59, §14.14.12 to T60, §14.15 to T106; the event-position definition, `||`, `&&`, the `T?` signatures and §14.2.2 to T122 (phase 4); the `Allowed in` column, rules 3 to 5, §14.2.1, §13 rules 11, 12 and 21 with `E0444`, and §14.6's stage to T205 (phase 5); §13 rules 8 and 10 and §14 rule 9 to T235 (phase 6); §13 rule 4 steps 1 and 4 to T403; §14.9.3 to T367.

Each section below is the text of the section as it will read. A *Replaces* line names what leaves.

---

## 13. Events

### The opening (after the table)

An **event** is a value of type `Event`: something that fires at instants. `on` takes an `Event`. `Event` is an intrinsic struct of
`std::core` (P1.3) with no `Repr`, so a value of it is an elaboration value (P2.1): its leaves are the sources that make it,
`cross`, `at`, `s.changed()` and `settle()` (P2.2). [NAME-02, ELAB-01; P1.3, P2.1]

| Primitive | Fires when |
| --- | --- |
| `s.changed()` | `s`, a discrete carrier or a param, changed in this microstep |
| `at(t: f64)` | time reaches `t` |
| `cross(e: f64, ttol: f64?, etol: f64?)` | `e` goes from `≤ 0` to `> 0` between two successive solutions; located by the solver when the two are time points |
| `settle()` | once per time point, after the instant has gone quiet (§15) |

*Replaces*: the paragraph "An **event position** is the head of an `on`, a body `let`, the result of a module, the return value of a
function, or an operand of `||` or `&&` in one of these." The term **event position** leaves the spec: an `Event` may stand wherever a
value of its type may stand (P2.7), and the one place that makes structure of it, the head of an `on`, is a row of T1 (row 4).
[ELAB-06, EXC-01 AC 2; P2.7, A1, D-16]

A **guard** is the right operand of `&&` whose left operand is an `Event`. [NAME-11; A1]

The terms-defined line of Part IV drops "event position" and keeps "guard". [A1]

### Static semantics

- **§13 rule 1** *Static:* `||` and `&&` are the functions of the traits `LogicalOr` and `LogicalAnd` of `std::traits` (§3.7, H.10):
  `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is `LogicalAnd::logical_and(a, || b)`. `std` implements them for
  `bool` (in MSL, so short-circuit is the body of the impl), `impl LogicalOr for Event` (type `Event`) and
  `impl LogicalAnd<bool> for Event` (type `Event`); a model may implement them for its own types. So `a || b` has type
  `Event` when both operands do, and `ev && c` has type `Event` when `ev` does and `c` is a `bool`. `!` has no impl on
  `Event` and `bool && Event` has none: outside a guard and a reaction body (rule 9) each is `E0180` naming the missing
  impl. A `bool` alone is not an event. *Dynamic:* `a || b` fires in a microstep when either fires. `ev && c` fires when `ev`
  fires and `c` is true; `c` is called in that microstep and reads what the reaction would read (§12.1.1, §12.1.5). When the
  guard is false the reaction does not run, and no guard is neither true nor false (§3.3.5, §3.3.8). The spec states no rule of
  its own for `||` and `&&`: each is a call of a `std` trait (EXC-01 AC 2). [NAME-11; A1, D-16]
  *Replaces*: the sentence "`!` applies to `bool` only", and the code `E0440`.
- **§13 rule 2** Inside a reaction body or a guard an `Event` is a reference-like elaboration value that **reads** as a `bool`: it says
  whether it fired in this microstep. The read takes the second rank of the method lookup of §3.7.8 (the candidates of `Event` first, then those of `bool`), so `!en.changed()` and `a.rise() || busy` have their `bool`
  meaning there (§13 rule 9). Where an `Event` is read as a `bool` outside a guard and a reaction body the code is `E0441`.
  [ELAB-07; P2.8, A1]
  *Replaces*: "Inside a reaction, an event used as a `bool` says whether it fired in this microstep."
- **§13 rule 3** unchanged.
- **§13 rule 4** unchanged but for step 1 and an added sentence, which state decisions:
  1. It is armed at `(0, 0)`, after the initial values settle, with its argument's value, rounded to the tick by
     rule T2 of §15. A value outside the tick range is `E0502`, which names the instance, the `at` and the instant (§15 Errors). [CORE-01 AC 6, AC 7; CD-90]
  2. unchanged.
  3. unchanged.
  4. `at` never fires, and is never armed, in an analysis without time (§16.1.3): `op`, `dc` and the operating point of
     `ac`. In the operating point of a transient it is armed as step 1 says. [CORE-01 AC 5; CD-9]
  The argument is any `f64` expression of stage at most `discrete` (rule 11); a `let`, an `if` and a `match` over discrete values
  are expressions like any, and `at` is armed at the value of the whole expression and re-armed when a carrier or param it
  reads changes. [SM-15, EVAL-05; P3.6]
- **§13 rule 5** unchanged but for the first sentence of its last paragraph: *a guard made only of discrete carriers also tells the solver not
  to locate the crossing while the guard is false* is stated for a `cross` under `ev && c` as the `LogicalAnd<bool> for Event`
  impl calls it (rule 1). The table of rule 5 is unchanged.
- **§13 rule 6, rule 7** unchanged.
- **§13 rule 8** `Event` has no `Repr`. It is an elaboration value (P2.1): it may be bound by a `let`, assigned, passed,
  returned, stored in an aggregate, matched, chosen by an `if` or a `match` and named as a type in a signature, as any
  value may (P2.7), and the host cannot `set` one (P2.10). It is never **carried or committed**: a carrier of type
  `Event`, a commit of an `Event` where the type is not `bool`, and an `Event` as the payload of a carried value are `E0441`
  (`E0112` for any other elaboration value). Where an `Event` is chosen at run time, the selector (P2.2) is the run-time
  datum; the head of an `on` that makes structure needs one leaf (T1 row 4, P2.4; `E0133`). [ELAB-06, ELAB-08, ELAB-09; P2.7, P2.9, P2.10]
  *Replaces*: "An `Event` value appears only in event positions and, as a `bool`, under §13 rule 2."
- **§13 rule 9** Inside a guard, and in the body of a reaction, a subexpression of type `Event` reads as a `bool` (rule 2), by the
  second rank of the lookup: `on d.changed() && en && !en.changed()`. Elsewhere `!` on an `Event` and `bool && Event` are
  `E0180` (rule 1). [NAME-11, ELAB-07; A1, P2.8]
- **§13 rule 10** `cross` and `at` are intrinsic modules of `std::core` with an `Event` result (§14.9). They are placed where a module is placed (T1; §8.3.4):
  in a module body, in a `let`, in an expression and in an `analog` block, never in a reaction body or a `fn` (`E0350`).
  `E0443` is retired. `settle()` is a core function with an `Event` result (§22.8.1); the bare name `settle` is that
  function, `fn() -> Event`, and no event (`E0430` as the head of an `on`); `s.changed()` is a core method of the trait
  `Changes<V>` (P1.5). [ELAB-06, POS-04 AC 2; P2.7, P1.5, L59]
- **§13 rule 11** The argument of `at` has stage at most `discrete` (T1 row 14): no probe, no `now()`, no `freq()`, no
  `gmin()`, no `source_scale()`, no `is_static()`, no result of `last_accepted`. The stage is judged where the excess is written or
  reached through a function, a `let` or a value input: after value inputs are substituted, the instance is checked as if the
  caller's expression were written there (§8.3.9). The code is `E0442`; the message names the chain. [POS-03 AC 3; P4.4, CD-20]
- **§13 rule 12** The argument `e` of `cross` is any `f64` expression, continuous or not. Its tolerances are rule 21. unchanged otherwise.
- **§13 rule 13** unchanged.
- **§13 rule 14** `settle()` is combined with `&&` and `||` like any event: the impls of rule 1 serve it, so `settle() || ev` is
  `Event || Event` and fires in the settle phase of a time point, or when `ev` fires in a microstep. The phase in which a reaction
  ran decides when its commits are due (§12.1.17). [NAME-11; A1]
- **§13 rules 15 to 20** unchanged.
- **§13 rule 21** *(new; the next free number)* **`cross` tolerances are `param` values.** The `ttol` and `etol` of `cross` are
  `#[stage(param)]` parameters of the intrinsic module: an expression there has stage at most `param` (a constant, a param,
  a function of them). A carrier, a probe or an `analysis`-stage read (`temperature()`, `simparam(..)`) is `E0444`, written
  there or reached through a function, a `let` or a value input. A `None` (a left-out argument) uses the default (§17.3). A value
  that is not finite and positive and is known at elaboration is `E0510` at elaboration; a param the host set to such a value
  is `E0510` in the run. They are `param` values like any: a host `set` of a param they read takes effect as every `set` does (§23.1). [POS-03; D-3, T1 row 17, P4.5]

> **Resolution.** §13 rule 9 extends "an event used as a `bool`" from reaction bodies to guards. The stdlib monitor `Stable` (§22.5)
> is written this way.

> **Resolution.** §13 rule 11 reads "`now()` is not an input" as a prohibition, together with probes: an `at` time is recomputed only when a
> carrier or param changes, exactly as a definition is (G.50). The same stage list now states it (P4.1).

> **Resolution.** §13 rule 14 gives `settle() || ev` a meaning instead of rejecting it. (unchanged)

> **Resolution.** §13 rule 2 reads an event as a `bool` in the value of a commit too: in a reaction `on up || dn { q <- up; }`, the
> `Comparator` of this section, commits whether `up` fired in this microstep onto a carrier of `bool`. §13 rule 8's "never
> committed" is an `Event` committed where a type other than `bool` is expected (`E0441`): the commit holds the `bool` that rule 2
> reads, never an `Event`. (unchanged)

> **Resolution.** *(new)* Rule 21 settles the tolerances toward what the solver reads: a `cross` instance has one pair of values for the run. The
> earlier sentence of §17 that let a tolerance be a discrete carrier ("a tolerance the discrete side has not written yet has its
> carrier's initial value") is removed, so no rule reads a carrier at the operating point's first solve. `E0323` is not used: it
> is the code of an `analysis`-stage read in a declaration; a `cross` tolerance is an argument of a module, which no other row of T1 covers.
> [D-3, POS-03]

### The start (unchanged)

The table "The start is said three ways" is unchanged.

### Errors of §13

| Code | Condition | Phase |
| --- | --- | --- |
| `E0440` | *retired* (A1): `!` on an `Event` and `bool && Event` outside a guard and a reaction body are `E0180`, naming the missing impl (`Not for Event`, `LogicalAnd<Event> for bool`) | n/a |
| `E0441` | an `Event` read as a `bool` outside a guard or a reaction body; an `Event` committed where the type is not `bool`, or carried (§13 rule 8) | elaboration |
| `E0442` | the argument of `at` is later than `discrete`, written there or reached through a function, a `let` or a value input (§13 rule 11) | elaboration |
| `E0443` | *retired*: a `cross` or an `at` is legal in `analog` (§13 rule 10); in a reaction body or a `fn` it is `E0350` (P2.7) | n/a |
| `E0444` | *(new)* the `ttol` or `etol` of `cross` reads a value later than `param`: a carrier, a probe or an `analysis`-stage read (§13 rule 21) | elaboration |
| §12.1 | a `bool` as the head of `on` (`E0430`) | elaboration |
| §5.3 | `changed()` or `prev()` on a node (`E0230`) | elaboration |
| §13 rule 1 | `!` on an `Event`, `bool && Event`, outside a guard or a reaction body (`E0180`) | elaboration |

[CODE-01; A1, D-3, P2.7]

### Examples of §13

The two examples of the section (`Comparator`, `Pfd3`) and the `Water` example are unchanged, but for the signatures that name an
`Option`: none of them does. One example is added after rule 21:

```rust
/// A comparator whose crossing tolerances are params the host may set; the time tolerance is a param, never a carrier.
module Window(inp: Electrical, out hit: Bit = false) {
    ttol: f64 = 1p;
    etol: f64 = 1u;
    let up = cross(v(inp) - 0.5, ttol, etol);   // both are param values (rule 21)
}
digital for Window { on up { hit <- true; } }
```

`cross(v(inp) - 0.5, v(inp), etol)` with a probe as `ttol` is `E0444`, and so is a `let` that reads a carrier passed as `etol`. [D-3]

---

## 14. Core primitives

### The table

| Primitive | Kind | Meaning | Stage of the result; latest stage an input admits | § |
| --- | --- | --- | --- | --- |
| `potential`, `flow`, every `access` alias; `p.inflow()` | `fn` | probes (§6) | `continuous` | 14.1 |
| `ddx(e, probe)` | `fn` | partial derivative | `linearized`; written in `analog` only (§14.2.1) | 14.2 |
| `ac_stim(mag, phase: f64?)` | `fn` | small-signal stimulus | `linearized`; `analog` only | 14.3 |
| `temperature()`, `simparam(name) -> f64?`, `analysis(a)` for an analysis kind | `fn` | environment, constant during an analysis | `analysis` | 14.4 |
| `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()` | `fn` | environment of the solve (§16.2) | `solve` | 14.4 |
| `ddt(x, abstol: f64?)` | module | time derivative; its argument is a state of the jump rule (§15.2) | `continuous`; `x` at most `continuous` | 14.5 |
| `delay(x, td, max: f64?)` | module | `x` as it was `td` ago | `continuous`; `td` at most `analysis` when `max` is left out | 14.6 |
| `limit(x, f, seed: f64?)` | module | Newton step limiting (§18) | `continuous` | 14.7 |
| `noise(psd, name: str?)` | module | noise source | `continuous` | 14.8 |
| `convolve(x, second_integral, steady, response, reltol: f64?, abstol: f64?)` | module | `x` convolved with a kernel over its accepted history | `continuous`; `second_integral`, `steady`, `response`, `reltol`, `abstol` at most `analysis` (T1 row 19) | 14.14 |
| `last_accepted(x)` | module, result `f64?` | `x` at the last accepted time point | `solve`; `x` at most `continuous` | 14.15 |
| `cross`, `at` | module, result `Event` | located and scheduled events (§13) | `cross`: `ttol` and `etol` at most `param`; `at`: its argument at most `discrete` | 14.9 |
| `s.changed()`, `settle()` | method, `fn`, result `Event` | (§13) | `discrete` | 14.9 |
| `bound_step(dt)` | `fn` | the next step is at most `dt` | `linearized`; `analog` only | 14.10 |
| `emit(…)` | `std` function | output (§19) | emits; legal in reactions and `analog` (T1 rows 22, 23) | 14.11 |
| `include_str(…)` | `std` function | the text of a file, read at elaboration (§20) | `const` argument | 14.11 |
| `s.prev()`, `s.others()` | methods | history, drives | `discrete` | 14.12 |

*Replaces* the column "Allowed in" and its sentence "The column 'Allowed in' is the class of the namespace that declares it (§22.8
rules 1 to 3 and 6)". The column is **derived**: each cell is the `#[stage(S)]` of the declaration in `std::core` (P4.5), and the
position that admits that stage is a row of T1 (P4.3). The namespaces `std::core::{solve, analog, structure}` stay as names and carry no meaning. A position
that admits less than a primitive's stage reports the position's code, written there or reached through a function (P4.4). [STAGE-03, STAGE-04; P4.3, P4.5, SC-12, SC-13]

Each `fn` and each module of the table is declared in `std::core` ([Part VII §22.8](part_vii_stdlib.md#228-core-primitives)) and is
`extern "intrinsic"`: a function (§3 rule 10) or a module (§8.5.17) whose declaration states its signature and its stages, and
whose contract is this section. The prelude re-exports them. Examples of the declarations (P4.5): `#[stage(solve)] fn now() -> f64;`
`#[stage(analysis)] fn temperature() -> f64?;` `#[stage(linearized)] fn ddx<P: Probe>(e: f64, probe: P) -> f64;`
`module at(#[stage(discrete)] t: f64) -> Event {}`
`module cross(e: f64, #[stage(param)] ttol: f64?, #[stage(param)] etol: f64?) -> Event {}`
`module last_accepted(x: f64) -> f64?` with `#[stage(solve)]` on its result. [STAGE-04; D-3, SM-18]

### Static semantics

- **§14 rule 1** `gnd` is the one core name: a contextual keyword (Appendix A) that no item and no binding of a value can take
  (`E0457`; P1.6). `Nature` and `str` are no longer core names: they are intrinsic declarations of `std::core` (P1.3) and a model
  shadows them as it shadows any prelude name (§3.4.8; P1.8). The functions and modules of the table are declared in `std::core`
  (§22.8) and are library items: a model's own item of the same name shadows one as it shadows any imported item (§3.4.8), with no
  privilege lent to it by the name; the compiler knows a `std` item by the identity of its declaration, never by its spelling (P1.7). An `access` alias is declared by
  its nature (§4). [NAME-01, NAME-05; P1.6, P1.7, P1.8, SC-9, CD-60]
  *Replaces*: "`gnd`, `Nature` and `str` are the core names: the language provides them with no declaration…".
- **§14 rule 2** unchanged.
- **§14 rule 3** A core module is an intrinsic module of `std` (P1.2) and follows §8.3.1 to §8.3.5 and no other rule (§8.3.6). It takes no
  param block, has no `pub` items, and an alias cannot target it (`E0380`; exception 3). A placement of one is an instance like any
  (P5.3): bound by a `let` it has the name of the `let`; otherwise it is anonymous, with the path component `<module>#[<k>]` the host
  reads (§21 rule 3). Its result is a named value that the placer may read any number of times (P5.4). [CALL-03, CALL-04; P5.3, P5.4, CD-11]
- **§14 rule 4** An expression's stage says where a call of a core function may stand (P4.1): the environment functions of stage
  `analysis` stand in every run-time position and in a position that admits `analysis`; those of stage `solve` stand where a
  position admits `solve` (not in a definition, §8.2.5, nor the argument of `at`). No environment function stands in a `const`
  context (§8.1.21). "Everywhere" leaves the spec. [STAGE-01, POS-02, POS-03; P4.1, SC-12]
  *Replaces*: the sentence on "Everywhere".
- **§14 rule 5** The value inputs of `ddt`, `delay`, `limit`, `noise`, `convolve` and `last_accepted` are `f64` expressions read by the
  solver, with stage at most `continuous` (T1 row 20; `E0450` for `linearized`). A position takes any expression of its type and stage: `let`, `if let`, `match`, loops, a
  call of any function and an `Option` binding are legal wherever a block is (P3.6). A `Logic` reaches one through a function
  (§11 rule 13). [EVAL-05; P3.6, SM-01, SM-08, SM-13]
- **§14 rule 6 to rule 8** unchanged.
- **§14 rule 9** A core module's state advances whatever run-time control flow surrounds its placement (§8.3.14), and an `if` or `match` whose
  condition has stage `const` elaborates only the arm taken (P3.7): the instance of the other arm does not exist and has no state. A
  condition of a later stage keeps every arm, so every instance in it advances. Its value inputs are evaluated at every accepted
  solution for that purpose. [EVAL-06, EVAL-03; P3.3, P3.7]

> **Resolution.** §14 rule 3 and §14 rule 4 bound what "follows rules 1–5" and "everywhere" mean. §14 rule 9 makes §8.3.14 concrete for modules the
> simulator implements, by the conditional class of P3.3. (reworded)

### Errors of §14

| Code | Condition | Phase |
| --- | --- | --- |
| `E0450` | an expression of stage `linearized` outside `analog`, written there or reached through a function (a body `let`, a value input, a definition, a reaction, the body of a `fn`, an input of a core module); `emit` is `E0601` | elaboration |
| `E0451` | the second argument of `ddx` is not a potential or flow probe of a branch (§14.2.2) | elaboration |
| `E0452` | `delay` without `max` whose `td` is later than `analysis` (§14.6.2; T1 row 15) | elaboration |
| `E0453` | `delay` with `td < 0`, or `max` not positive | run |
| `E0454` | `noise` with a negative or non-finite `psd` in a `Noise` sweep | run |
| §17 | an invalid `bound_step` argument (`E0509`); an invalid `ttol` or `etol` of `cross` (`E0510`, T1 row 17) | run, or elaboration for a known value |
| §13 rule 21 | the `ttol` or `etol` of `cross` reads a value later than `param` (`E0444`) | elaboration |
| `E0457` | an item or a binding of a value named `gnd` (§14 rule 1) | elaboration |
| `E0458` | a `second_integral`, `steady`, `response`, `reltol` or `abstol` of `convolve` whose content stage is later than `analysis` (§14.14.1, §14.14.2; T1 row 19; P2.6) | elaboration |
| `E0459` | the first argument of `ddx` depends on the probe through a call of a `fn` pointer (§14.2.3) | elaboration |
| §8.3 | a core module placed in a `fn`, a closure or a reaction body, an event source included (`E0350`) | elaboration |
| §8.1 | an environment function in a const context (`E0323`, `E0188`) | elaboration |
| §8.2 | `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()` or a probe in a definition (`E0336`) | elaboration |

[CODE-01; T1, STAGE-03; the code map]

### 14.2 `ddx`

`fn ddx<P: Probe>(e: f64, probe: P) -> f64` is the partial derivative of `e` with respect to one branch quantity.

- **§14.2.1** `ddx`, `ac_stim` and `bound_step` are **written in the `analog` block**: they are the stage `linearized`, which only
  the `analog` block admits (T1 row 23), and a body `let`, a value input, a definition, a reaction and the body of a `fn` admit at
  most `continuous`. A `ddx` there is `E0450`, also when the `fn` is called from `analog`. This is the one exception to "the stage list
  alone decides", kept because the user decided it ("ddx é operador analógico"; exception 12). [STAGE-06; CD-64, P4.7]
  *Replaces*: "`ddx` is allowed in `analog`, and in a body `let` or value input that only `analog` reads (Appendix B.2.2, note ²)."
- **§14.2.2** The second argument **MUST** be a probe call: a potential or a flow of a branch of this module. A probe call
  checked against a `P: Probe` bound is the reference to the branch (P1.4). `p.inflow()` is not accepted. `let x = v(a);` binds an
  `f64`, so `ddx(e, x)` is `E0451`. [NAME-03; P1.4]
- **§14.2.3** **`ddx` is the forward tangent of the residual.** One rule replaces the list of forms. [EVAL-08; P3.9]
  - *The leaves.* A probe of the same branch contributes 1, the reversed branch −1; any other probe, a value of the environment
    (`now()`, a param, a carrier read) and the result of any other instance are constant; `limit` is transparent (§18 rule 3);
    the flow of a branch that has no potential contribution is a probe like any other, contributing 1 against itself; a value fixed
    during the solve (stage `solve` or earlier, `last_accepted(x)` included) has the tangent 0.
  - *The tangent of a value* against a leaf has the shape of the value over its `f64` parts: an `f64` for an `f64`; a struct,
    tuple, array, enum or `f64?` of tangents for a composite; for an elaboration value, the tangent of its environment; nothing for an
    integer, a `bool`, a text or a float of another width, which are constant. A conversion out of `f64` is a rounding function whose
    derivative, 0, is declared in the derivative column of Appendix H. No form yields a silent 0.
  - *The tangent of a statement* is a statement beside it, under the same control flow: `let x = e` gains `let dx = de`; `x = e` gains
    `dx = de`; a pattern binds the tangents of what it binds; a loop, `break`, `continue` and an early `return` run as written. A
    `while`, a `loop`, an `if let`, a `let` of a pattern, an assignment to a field or an element, an array read by an index and a
    call made for its effect are differentiated like any other form.
  - *The tangent of a function* `f` is the function `f'(args, dargs)` whose body is the tangent of `f`'s body, one per
    instantiation of `f`, made once. A call `f(a)` under a `ddx` becomes `f'(a, da)`: the body runs once, so a function that emits a
    trace emits once. A recursive `f` has a recursive `f'`.
  - *The unit.* `ddx(e, p)` reads `de` where it stands, so the tangent statements of the statement prefix of the enclosing `analog`
    block, and of the body `let`s it reads, exist for the leaf `p`. A value input is the placer's expression, read where the instance
    reads it, so it is differentiated as written.
  - *The one refusal.* A call through a `fn` pointer has no `f'` to name. If any argument's tangent is not identically zero it is
    `E0459`; otherwise its tangent is 0. A callee that is an elaboration value is dispatched first (P2.3) and each leaf has its `f'`.

  The result of an instance is a named value read any number of times (§8.3.5; P5.4), so the `limit` inside `e` and inside `de` is one
  site. `a % b` has the tangent `da − db · trunc(a / b)` (H.6). [SM-02, SM-05, SM-16, SM-18; P5.4]
  *Replaces*: the whole of "Amendment (approved 2026-11-23)" and the sentence "A probe of any other branch is held constant…"
  keeps its meaning in the leaves above. The `P0001` for `while`, `loop`, `if let` and the other forms leaves with them (GAPS L73, L74).

> **Resolution.** §14.2.3 defines the derivative over probe leaves. `ddx(v(g) - v(s), v(g, s))` is therefore 0: the two single-node probes
> are other branches. (unchanged)

### 14.4.6 `simparam` (SC-30; moved here from the index draft by T21; text only, phase 0)

The rule reads: "This specification names one session parameter of `simparam`, `multiplicity` (§8.5.2); the other names are the host's
(G.66)." The citation of `multiplicity` reads §22.2.2 (`vt` and `multiplicity`), not §22.2.3. The rest of the rule (the result is a
`f64?` with no default argument; `tnom` is no session parameter) stays. [TEXT-01; SC-30]

### 14.6 `delay`

`module delay(x: f64, td: f64, max: f64?) -> f64` is `x` as it was `td` ago.

**Static semantics**

- **§14.6.1** `x` and `td` are value inputs: `f64` expressions (§14 rule 5), read at stage at most `continuous`.
- **§14.6.2** Without `max`, `td` **MUST** have stage at most `analysis` (T1 row 15; exception 8): an expression over params, constants and the
  environment constant during an analysis. The test is the stage of the expression and never what the compiler happens to know, so a
  `td` that reaches a probe, a carrier or the environment of the solve through a function, a `let` or a value input is `E0452` at the
  argument, where the forms of today's check that slipped through are caught (CD-21). With `max`, `td` **MAY** be any expression of
  stage at most `continuous`, and its value is limited to `max`. [POS-03 AC 4; CD-21, P4.4]
- §14.6.3 to §14.6.5 unchanged.

> **Resolution.** §14.6.2 and §14.6.4 complete "with `max`, `td` may vary up to it" in the way Verilog-AMS LRM 2.4 §4.5.7 does for `absdelay`. (the citation as Appendix G names it)

### 14.7 `limit`

`module limit<F: Fn(f64, f64) -> f64>(x: f64, f: F, seed: f64?) -> f64`, with `f(new, old)`, bounds how far Newton moves `x` per
iteration. §18 defines it; it changes the path, never the answer.

- **§14.7.1** `f` is a function or a closure. It keeps no state (§3).
- **§14.7.2** For differentiation `limit` is transparent (§18 rule 3).
- **§14.7.2a** *(new)* **The result is a named value.** The result of a `limit` may be read by any number of expressions of its placer, and every read
  is the same value: `let y = limit(..); a(y) +> y * y;` reads one site. It is one limiting site whatever the number of reads, and
  `ddx` of an expression that reads it is `ddx` with `limit` transparent (§14.2.3). [SM-02 AC 2, CALL-04; P5.4, SM-10]
  *Replaces*: the check that a `limit` site is used by one expression.
- §14.7.3 to §14.7.5 unchanged. In §14.7.5, "Read in a reaction or an event argument, the result is `x`" reads a `limit` result in a reaction: it is `x` and
  no error (CD-19).

> **Resolution.** §14.7.4, second sentence: a `limit` under an untaken branch cannot hold a solve open. (unchanged)

### 14.8 `noise`

`module noise(psd: f64, name: str?) -> f64` is a noise source of power spectral density `psd`.

- **§14.8.1** `psd` is a value input and **MAY** read `freq()`. Any expression of its type and stage is legal there: a call of a `fn`, a
  `let` that calls one, an `if let` that binds an `Option`, and `multiplicity()` (stage `analysis`). It is lowered in the block's scope like
  every value input, so a noise density written through a function gives the same density as the expression written inline.
  `name` is a `str` known at elaboration (a `#[stage(const)]` parameter, T1 row 1); it only groups sources in reports. [SM-01, EVAL-05; P3.6, SM-01]
- §14.8.2 to §14.8.5 unchanged.

### 14.9 `cross`, `at`, `changed`, `settle`

`module cross(e: f64, ttol: f64?, etol: f64?) -> Event` and `module at(t: f64) -> Event` are the located and the scheduled event.

| Primitive | State | Arguments |
| --- | --- | --- |
| `cross` | `e` at the last accepted solution | `e` may be continuous; `ttol` and `etol` are `param` values (§13 rule 21): `ttol` defaults to the simulator's, `etol` to the `abstol` of the nature of the quantity crossed (§17.3) |
| `at` | the armed time, and whether it fired | an expression of stage at most `discrete` (§13 rule 11) |
| `s.changed()` | none: the carrier's previous value is §5.3 | — |
| `settle` | none | — |

*Replaces* the Arguments cell of `cross`: "`ttol` defaults to the simulator's, `etol` to the nature's `abstol` (§17.3)" gains "`ttol` and `etol` are
`param` values". [D-3, POS-03, CD-104]

§14.9.1 and §14.9.2 unchanged. *(new)* **§14.9.3** A `cross` whose `e` is not finite in a solution fires no crossing, raises the warning `W0501` and the
analysis goes on (the warning table of Part VI §19). [DIAG-03 AC 4; CD-100]

### 14.14 `convolve`

The signature is `module convolve<K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(x: f64, #[stage(analysis)] second_integral: K, #[stage(analysis)] steady: f64, #[stage(analysis)] response: R, #[stage(analysis)] reltol: f64?, #[stage(analysis)] abstol: f64?) -> f64`. [STAGE-04; P4.5]

**Static semantics** (replaces §14.14.1 and §14.14.2)

- **§14.14.1** `x` is a value input and `steady` is an `f64` expression; `second_integral` and `response` are functions or closures that keep no
  state (§3). Any expression of its type is legal in an input: a closure that calls a `fn`, binds an `Option`, or is chosen by a param
  (P3.6). The test of what the kernel may read is the **content stage** of the argument (P2.6): the stage of the body of a closure leaf with
  its parameters taken as `const`, of a `steady` expression, and of the leaves a selector reaches. It **MUST** be at most `analysis`:
  params, constants and the environment constant during an analysis, since the device describes the kernel once per analysis (ABI §7.3,
  condition 4). A `steady` or a closure whose content stage is later (a probe, a carrier, a core result or the environment of the solve),
  reached through a function or a `let` as well, is `E0458` at the argument (T1 row 19). A probe written in a closure is refused first
  by `E0450` where it is `linearized`, and by `E0458` otherwise. [SM-08, POS-03; P2.6, CD-67, CD-21]
- **§14.14.2** `reltol` and `abstol`, when given, have stage at most `analysis` (T1 row 19); a later stage is `E0458`, which this rule had no code for. [POS-03; T21]
- §14.14.3 and §14.14.4 unchanged. *(new)* **§14.14.12** The input `x` and the `steady` may call a closure or bind an `Option`; the result is the
  value the same expression gives written inline. A param's derivative through a convolution is the finite difference within
  `ToleranceContract` (`sens`; SM-07, F9). [SM-07, SM-08]

Dynamic semantics (§14.14.5 to §14.14.11) unchanged.

### 14.15 `last_accepted` *(new section)*

`#[stage(solve)] module last_accepted(x: f64) -> f64?` is `x` as it stood at the last accepted time point, a state of the module. [SM-18; D-19, P4.1]

**Static semantics**

- **§14.15.1** `x` is a value input: an `f64` expression of stage at most `continuous` (T1 row 20). A `linearized` input is `E0450`. The result has stage
  `solve`, so it is read wherever a position admits `solve`, a body `let`, a value input or an `analog` statement among them, and
  not in a definition or the argument of `at` (`E0336`, `E0442`).
- **§14.15.2** It is a core module (§14 rule 3): placed in a reaction body or in a `fn` it is `E0350`. A `fn` that calls it is callable only where a
  module is placed.
- **§14.15.3** The result has **no direct dependence** on `x` (§8.3.5): the result is the value of a previous point, so a model
  that reads its own accepted past is not a loop with no unknown. `let q = charge(last_accepted(q), ..);` is legal feedback.
- **§14.15.4** For `ddx` the tangent of `last_accepted(x)` against every leaf is 0 (a value fixed during the solve; §14.2.3).

**Dynamic semantics**

- **§14.15.5** In an analysis without time (`op`, `dc`, `ac`, `noise`, `sens`) and in the operating point that a transient solves, the result is
  `None`.
- **§14.15.6** In a transient, at its time point `n ≥ 1`, the result is `Some` of the value `x` had at the last solution of the time point
  `n − 1`, the operating point being point 0: the first step reads the DC solution.
- **§14.15.7** The value is updated only when a step is **accepted** (§17.2.4), and is restored by a rejected one (§14 rule 8). A step that is rejected and
  retried, and the internal TR stage of the integrator, read the value of the last accepted point. Reading it makes no jump and does
  not restart the integrator (§15.2).
- **§14.15.8** Along a trajectory, the sensitivity of `last_accepted(x)` to a param is that of `x` at the previous accepted point, as for the history of a
  `delay` term (§23.3).
- **§14.15.9** Read in a reaction or an event argument, the result is the value read in the solution `t` (§14 rule 7).
- **§14.15.10** A jump solve lies inside the instant of its time point and accepts nothing, so it reads what the step of that point reads. [SM-18; T21]

```rust
/// The Meyer gate charge as ngspice's `mos1load.c` steps it: the charge moves by the average capacitance times the voltage step.
module GateCharge(g: Electrical, s: Electrical) {
    c: f64 = 1p;
    let vgs = v(g, s);
    let q = match (last_accepted(q), last_accepted(vgs)) {
        (Some(q0), Some(v0)) => q0 + (vgs - v0) * c,   // a later point
        _ => c * vgs,                                   // the operating point: None
    };
}
analog for GateCharge { i(g, s) +> ddt(q); }
```

`q` reads itself through `last_accepted`, which §14.15.3 allows. [SM-18 AC 3, AC 5, AC 8; D-19]

> **Resolution.** *(new)* `last_accepted` is a module because it keeps state, as `delay` does, and its result is `f64?` because "no previous point" is a value
> the model branches on. It is declared in `std::core` with `#[stage(solve)]` on its result and adds no code: it uses `E0450` and
> `E0350` like every core module. [SM-18; SC21, D-19]

---

## Notes for the other drafts (not text of Part IV)

- §8.3.6 (Part III draft, T7) lists `last_accepted` among the core modules and states that the result of each has a direct dependence on
  its value inputs *except* `last_accepted` (§14.15.3).
- Part V draft (T9): §17 loses the Resolution that lets a tolerance be a carrier (D-3); the row `E0510` keeps its text and phase.
- Appendix G (T16) states the edition of every VAMS citation; §14.3's Resolution reads "Radians, as in Verilog-AMS LRM 2.4 §4.6.3" (T21 checked the manual).
- Appendix B draft (T14): B.2.1 to B.2.3 become a derived print of T1; `Option<T>` is `T?` in the primitives table of Appendix B.
- Part VII draft (T11): §22.8 declares `last_accepted`, and writes `cross`, `at`, `ddt`, `delay`, `limit`, `noise` and `convolve` with the `#[stage]` of the
  table above; the signature of `simparam` returns `f64?`.
