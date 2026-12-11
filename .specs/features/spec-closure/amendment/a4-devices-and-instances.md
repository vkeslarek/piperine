# Amendment A4: devices, operands, constants and instance multiplicity

**Status: decided 2026-12-11.** The four open decisions of the draft were decided on 2026-12-11 by the orchestrator
under the user's delegation ("Tu está no comando"); each is recorded in section 8 with its reasoning. Every decision
of section 7 is at 85 or more. **Applied to `spec.md`, `design.md` and `tasks.md` on 2026-12-11** (section 10 gives the ids), and **written out as spec text in section 11 by T463** (reviewed by T464); `docs/spec/` is
unchanged, and each of its sections lands with the task `compat/draft-receivers.md` names.

**Section 9 was added after the decisions** (natures as types, probes by bound, carriers passed to closures). It was
decided on 2026-12-11 by the orchestrator under the user's delegation; the decisions are in section 9.9. It replaces the B-source form of
section 1.5 and leaves every decision of section 8 as it is.

The user's words, in order:

1. "Eu não consigo pensar que ele seja um f64, talvez seja mais interessante ser uma expression. Aliás, mais
   interessante ser um ANALOG expression … tudo é tipo e x + v(a, b) não é um número afinal das contas!"
2. "será que o type é correto? Pensa em closures e etc... Como que um Analog<T> vai saber quais entradas pegar? E
   params e etc?"
3. "É mais fácil a entrada não permitir o f64 e sim permitir uma Fn(a, b, c) -> f64 e dentro do analog fazer a
   avaliação e passar o v(a) v(b) i(a, b) para o closure. Isso não modifica a linguagem mas cria a restrição que
   apenas natures podem entrar na lista de ports e o closure vira um param".

The file was first named `a4-analog-type.md`; no type is added, so it was renamed.

## Summary

- **Option (d), the user's third sentence, is adopted for every module that is a device** (a module with no result):
  its port list holds carriers only, and an expression enters it as a param of closure type that the module calls
  with the probes of its own ports. No new type, no new rule of evaluation. A value type in such a port list is a
  new error, `E0324`.
- **(d) cannot be the whole rule.** `ddt`, `idt`, `limit`, `noise`, `slew`, `cross` and some twenty more are modules
  whose input is an expression: `ddt(c * v(p, n))`. With no such input they have no MSL signature. Three precise
  cases are in section 1.3. **Decided: a module with a result keeps its operands**, typed and staged as a function's
  parameters are. The line falls between what is *placed* and what is *called*, and it is not a type.
- **`Analog<T>` as a nominal type and the trait form `impl Analog<Output = T>` are both rejected.** They are scored
  in section 1.2; section 1.6 keeps the specification of the nominal type as a record of what was not chosen.
- **Constants**: `std::constants` gains the physical constants with full-word names and CODATA 2018 digits; the math
  constants become associated constants of the float types; `std::spice::constants` keeps only what has ngspice's
  digits. `Q`, `K_B`, `EPS0` and `E` are renamed.
- **Instance multiplicity**: one `std` trait a module implements, `InstanceMultiplicity`. The simulator applies it
  (flows and noise), not the model. ngspice's `m` is four different rules, so each `std::spice` device adopts the
  trait only where ngspice's code is that rule, and a twin at `m = 3` decides.
- **Temperature does not change.** No trait is added: `temperature()` and `device_kelvin` stay as they are.
- **Nothing running now changes.** SM-02 and T48 to T54 are untouched. T56 and T57 can be released as written, marked
  Rework. The device restriction and the library's migration land in phase 7, after phase 6 gives closure params.

---

## 1. Model

### 1.1 Two things were called "value input"

A census of `main` (`620d86fa5`; every `module` declaration in `docs`, `crates`, `tests`, `examples`):

| A module with a value type in its port list | Declarations | Where |
| --- | --- | --- |
| with a result (`-> T`): an **operator** | 123, in 30 files | the 8 core modules, some 20 modules of `std` (`idt`, `slew`, `laplace_nd`, `white_noise`, `above`, …), the spec, the galleries, the Book |
| with no result: a **device** | 57, in 30 files | 4 modules of `std::spice` (`BehavioralVoltageSource`, `BehavioralCurrentSource`, `VoltageSource`, `CurrentSource`), 5 in `docs/pom`, 1 Book test, the rest test fixtures |

No device of `docs/spec` has a value input; every use the spec teaches is an operator. The user's sentence 1 was said
of a device (`value: f64` among the nets of a source). SM-10, SM-11, T56 and T57 are about devices too.

- An **operator** is placed inside an expression. Its list is an argument list: it is to a `fn` what §3 rule 4 says
  ("Write `module f(x: f64) -> f64 { ddt(x) }`").
- A **device** is placed as a statement or bound by a `let`, and it connects nets. A number among its nets is what
  §8.1.4 made "a value input by position".

### 1.2 The four options, scored

| | Option | New concepts | What breaks it | Score |
| --- | --- | --- | --- | --- |
| (a) | A nominal type `Analog<T>` for the input | one `std` type; one rule that makes it from an argument; one rule that reads it | As "a value that carries its dependencies at run time" it is wrong: nothing exists at run time. Stated correctly it is a P2 elaboration value: its leaf is the argument's site, its environment what the argument captured (section 1.6). It then works, and it is a closure under another name | 70 |
| (b) | A trait, `value: impl Analog<Output = f64>`, one anonymous type per placement | a trait; `impl Trait` in argument and in result position (`E0900` today, B.3.6); associated types (`E0903` today); the same two rules as (a) | MSL has neither `impl Trait` nor associated types, by decision. A module result has an unnameable type. P2 already represents such values as a choice among known leaves with a selector, which is what lets `if c { e1 } else { e2 }` and an array of them run; one static type per placement cannot | 45 |
| (c) | The input is a closure, `X: Fn() -> f64`, written `ddt(\|\| c * v(p, n))` and read `x()` | none | About 1 100 operator call sites change (159 in the spec, 95 in the Book, 54 in `std`, 792 in tests and examples). A closure body places nothing (`E0350`), so `ddt(idt(x))` needs a `let` first. With a rule that wraps the argument (as A1 wraps the right operand of `\|\|`) the call sites stay, and (c) becomes (a) without the name | 60 |
| (d) | Ports are carriers only; the expression is a closure param fed with the probes of the module's ports | none: closure params are P2.10 (ELAB-09) | Operators (section 1.3). For devices nothing breaks it | 90 for devices; not expressible for operators |

**The answer to sentence 2** ("como que um `Analog<T>` vai saber quais entradas pegar?"): by being a closure. Under
every option that keeps an expression input, the expression is elaborated in the placer, and what it names (nodes,
branches, params, `let`s, results) is its captured environment (P2.2). Its stage is its content stage (P2.6): a
capture of params only is `param`, a capture of a probe is `continuous`. Under (d) the question does not arise for a
device: the closure captures params and constants only (P2.10 refuses a closure that probes, `E0321`), and the
unknowns are the module's own ports.

### 1.3 Where (d) cannot be the rule: three cases

With "no module has a value input", these have no form:

- **C1.** `i(p, n) +> ddt(capacitance * v(p, n));` (`std/spice/passive/capacitor.msl:49`). `ddt` is declared
  `extern "intrinsic" module ddt(x: f64, abstol: Option<f64>) -> f64`. With no value input it cannot be a module, and
  it cannot be a `fn`, because a function keeps no state (§3, §3 rule 4).
- **C2.** `let xi = idt(ki * v(e) + kt * windup(kp * v(e) + xi, lo, hi));` (§8.3, `PiAw`). `idt` is written in MSL in
  `std` (a node and a `ddt`). Its input reads a node of the placer, three params and its own result. In (d) form the
  result would have to be a node the placer declares and hands in, and `idt` a device generic over the count and the
  natures of its controls.
- **C3.** `let vd = limit(v(ai, k), |new, old| junction_limit(new, old, vte, vtebrk, critical, …), seed);`
  (`std/spice/diode/diode.msl:433`). The second operand is a closure that captures `vte`, a value of stage `analysis`
  (it comes from the temperature). As a param it is refused (`E0323`: a bound param value is at most `param`), and
  the result `vd` is a local the rest of the block computes with, not a node. The same holds for a `ddt` of a local
  (`ddt(q)` with `q` computed in the block): the local is no probe of a port, so it would need one more node, and
  one more unknown, per value that crosses.

(d) says "values cross a module boundary as node quantities". That is right for a device and is what SPICE does. For
an operator it turns every intermediate value into an unknown of the system.

### 1.4 The model proposed

**M1. A device's port list holds carriers.** A module with no result lists natures, arrays of natures and bundles,
and nothing else. A value type there is `E0324`, and the message says what to write: a param (a number, or a closure
over control ports) or a result. *(the user's (d))*

**M2. An expression enters a device as a param of closure type.** The device calls it in its `analog` block with the
probes of its own ports. The closure is a bound param value: its content stage is at most `param` (P2.10), so it
captures params and constants of the placer and nothing else. Nothing new is needed; ELAB-09 already gives the param.

**M3. A module with a result is called, and its operands are the arguments of the call** *(decided, section 8)*.
A module with a result may list, after its carrier ports, parameters of value types: its **operands**. An operand is
bound by the one argument rule (P5.1), may be optional (`Omittable`), is typed as a function's parameter is, and takes
the stage its T1 row admits (`continuous`, or what `#[stage]` says on an intrinsic). At each evaluation that reads
it, it is a value carried with its partials, exactly as the argument of `exp(x)` is. The instance reads the placer's
expression (P5.4, unchanged), so the value is the one the expression has in the reader's context.

The sentence the spec gets, in §8.1.4, so that this does not read as an exception:

> **A module with no result is placed: its list is a port list, and names the carriers it is wired to. A module with
> a result is called: its list is an argument list, and after its carrier ports it takes operands, bound and typed as
> the arguments of a function are (§3.2).**

Checked against the principles. P5.1 already binds "a function, a method, a constructor, a core primitive and a
placement" by one rule, so an operand is an argument under the rule that exists. P5.3 still makes the call an
instance with a path. P5.4's first sentence becomes "an operand is a connection"; its content does not change. P4
is untouched: the operand's row of T1 keeps its stage. P1 to P3 are not involved. Nothing is added to the
exceptions (thirteen then; twelve since section 9 deleted exception 10): `E0324` is the error of the sentence above (a value type in a port list), as `E0302` is the error of "a
module without `-> T` ends with no expression"; neither is a rule for one form. "Value input" as a kind of port is
gone, and the T1 row is renamed "operand of a module with a result".

**M4. A result stays what SM-02 made it**: a named value of the instance, read any number of times. SM-02 and T48 to
T54 do not change.

**M5. The stage is not in the type.** P4 is unchanged: every expression has a type and a stage. Inside an `analog`
block or a `fn`, `x + v(a, b)` has the type `f64` and the stage `continuous`: at one iterate it is a number, with a
tangent. The user's objection was to a number in a device's port list, the structural side; M1 and M2 remove it there.

What each part of the brief becomes under this model:

| Asked | Answer |
| --- | --- |
| Arithmetic on the input, and `Lift` from `f64` | No operator impl and no `Lift` impl are added. A closure's arguments are `f64`; an operand reads as its type |
| What `v(a) > 0.0` yields, and how `if` reads it | A `bool` of stage `continuous`. `if` takes a `bool` (§3.3.5), unchanged. A lifted `Analog<bool>` would need every control form lifted over it, which is P3's "no position has a sub-language" undone (the reason a type for every continuous value was rejected: `while` over a probe-dependent value in a `fn`, SM-05; `match` on the `Option` of `last_accepted`, SM-18) |
| `ddt`, `idt`, `ddx` as methods or traits | No. A placement is an instance (P5.3); `x.ddt()` would be a placement in method clothes, a new special form. `ddx` stays exception 12 |
| Probes `v()`, `i()` | Return `f64` at stage `continuous`, as `#[stage(continuous)]` on their `std` declarations says. Unchanged |
| Contributions `+>` | The right side is an `f64` expression (§11 rule 8). Unchanged |
| A `let` of an `analog` block | A value at this evaluation, not a closure: it is evaluated once, where written, in order, and its `emit` runs once. A **body** `let` is the closure-like one: a named expression read in the reader's context (§8.2.25), recomputed when a param it reads is `set` (§8.2.26). Unchanged |
| The P4 stages | Unchanged. No stage is removed or added |
| What stays `f64` | Everything: params, consts, operands, results, closure arguments |
| The digital symmetry | `in a: Bit<T>` is a nature port, so M1 keeps it, expression and all: the expression is an anonymous definition, and a carrier is made that holds it. The analog twin of that is a node the placer drives (`v(d) +> expr;`), which a device takes as a control port. An analog expression cannot be "held" without an unknown; (d) says so by making the device read nodes |
| A1's closures | `a \|\| b` passes `\|\| b` because the operator's signature says so. M2 uses a closure the author writes. Neither needs a rule the other lacks |

**Special cases that die.**

- §8.1.4's third sentence and §8.1.13 (a value input "by position"), for devices: replaced by M1. The count of P5.4
  does not change; its text narrows to operands.
- `E0811` (the top has a value input) narrows: a top with no result cannot have one, by `E0324`.
- The fusion of a device because it has a value input (what SM-11 guards against) has no subject after phase 7: a
  device is a self-contained instance whose only coupling is through its ports.
- Nothing is added to the exceptions (thirteen then, twelve after section 9), the eleven grammar items or the fourteen definitions. One code is
  added (`E0324`).

### 1.5 (d) worked through, the nine points

> Section 9.4 replaces the B-source signatures and call sites below: the closure receives the control nets and
> probes them, where here it receives their values. The rest of this section stands.

**1. Flow probes.** A module probes its own branches only (§11 rule 9), so a closure fed from ports cannot read
`i(vin)` of another instance. The answer is the one `std::spice` already uses for `F` and `H`: the device owns a
sensing branch between two ports, a short whose flow is the control
(`controlled/current_controlled_current_source.msl`: `v(sp, sn) +> 0.0; i(p, n) +> … * i(sp, sn);`). A behavioural
source takes an array of such pairs. In the netlist the pair is placed in series with what ngspice names; where
ngspice writes `i(Vsense)` with `Vsense` a 0 V source, the pair replaces it.

**2. Partials and `ddx`.** The closure is MSL code and the module calls it with probes as arguments, so EVAL-08 AC 2
and AC 3 give the partials: the tangent function of the closure leaf, once per instantiation, takes the environment
and the tangents of the arguments. The IR path is P3.3: a module whose param is an elaboration value is specialised
per leaf set, with the environment as run-time data. EVAL-08 AC 9 (`G(v(a) * 5.0, a)` with `ddx(x, v(p))` in `G` is
5) stays, said of an operand. A new AC states the device form: `ddx(f(v(a)), v(a))` is the partial of the closure's
body against its first argument.

**3. Captures.** The closure captures params and constants of the placer. Decision, by P4: **the leaf is fixed at
elaboration; the environment is a bound param value and is recomputed when the host `set`s a param it captured**
(§8.1.23). The captured param stays settable and is not structural. This is what COMPAT-02 AC 2 already requires of
a closure chosen by a param, and it is why P2.10's "fixed at elaboration" must be read of the leaf (the host has no
closure to `set`), not of the numbers in the environment. ELAB-09 gains an AC to say so. A closure that reads
`temperature()` or `now()` is later than `param` (`E0323`, `E0321`); the device passes such values as arguments.

**4. History.** `ddt(f(…))` written in the device's `analog` block is an instance of the device, which always
exists; its history lives there, under the device's path. A `ddt` inside the closure body is `E0350` (a closure
places nothing), so there is one place for state.

**5. Results.** They stay (M4). SM-02 and T48 to T54 need no change.

**6. Every module that changes.** In `std` proper, none: every module of `std` with a value type in its list has a
result (checked: `analog.msl`, `monitor.msl`, `convert.msl`, `nets.msl`, `core.msl`). In `std::spice`, four:

```rust
/// What a behavioural source's expression may read besides its controls (ngspice: `time`, `temper`, `hertz`).
pub struct BehavioralEnvironment {
    /// The time of the solve [s].
    pub time: f64,
    /// The device's temperature [°C].
    pub temper: f64,
    /// The frequency of the sweep point [Hz].
    pub hertz: f64,
}

/// A voltage that is an expression of node voltages.
pub module BehavioralVoltageSource<const V: usize, F: Fn([f64; V], BehavioralEnvironment) -> f64>(
    p: Electrical, n: Electrical,
    controls: [Electrical; V],
) {
    /// The expression (ngspice: `v=`).
    value: F;
    // tc1, tc2, reciproctc, m, reciprocm, temp, dtemp as today
}

/// The same, with branch currents: each `(sense_p[k], sense_n[k])` is a short the device owns, whose flow is read.
pub module SensingBehavioralVoltageSource<const V: usize, const I: usize, F: Fn([f64; V], [f64; I], BehavioralEnvironment) -> f64>(
    p: Electrical, n: Electrical,
    controls: [Electrical; V],
    sense_p: [Electrical; I], sense_n: [Electrical; I],
) {
    value: F;
}
// BehavioralCurrentSource and SensingBehavioralCurrentSource: the same lists, `value: F` (ngspice: `i=`).

pub module VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p: Electrical, n: Electrical) {
    /// The transient waveform: a template of `pulse`, `sine`, …; left out, none.
    waveform: W = no_waveform {};
    // dc, acmag, acphase as today
}
// CurrentSource: the same.
```

`time`, `temper` and `hertz` are arguments because ngspice's `B` expressions read them and a bound param value may
not (point 3). The sensing form is a module of its own because a port is never optional: §22.13 rule 7 already says
that a list of terminals a device accepts is a module. The four modules share one function for the factor of
`asrcload.c`. The waveform is a template param because it has state and events (`pulse` holds three signals and a
`digital` block): a closure cannot be one, and a template is how a stateful thing is a param (§8.4). `Waveform` is a
trait of `std::spice::source` with one constant, `GIVEN: bool`, so that the source knows whether to fall back to
`dc`. The fallback if a generic default of template type does not check when phase 7c lands is a node port,
`wave: State`, and two modules (§22.13 rule 7 allows it); the task that migrates the sources decides by that test and
no other.

The compatibility rows are in section 6.

**7. The call site.** ngspice: `B1 out 0 V = 2*v(a)*i(vin)`, and the common case `B2 out 0 V = 2*(v(a) - v(b))`.

```rust,fragment
// today
let b1 = BehavioralVoltageSource {}(y, gnd, 2.0 * v(a) * i(vin_p, vin_n));
let b2 = BehavioralVoltageSource {}(y, gnd, 2.0 * (v(a) - v(b)));
// (d), final form
let b1 = SensingBehavioralVoltageSource(y, gnd, [a], [vin_p], [vin_n]) { value: |[a], [vin], _| 2.0 * a * vin };
let b2 = BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * (a - b) };
```

**The lighter form, found inside (d) with no new concept.** The first draft handed the closure one struct
(`|x| 2.0 * x.v[0] * x.i[0]`). Three things lighten it, each a rule the language has:

- **The closure's parameters are array patterns**, so the controls are named where they are used: `|[a, b], _|`. A
  closure parameter takes an irrefutable pattern (§1.6), an array pattern of the array's length is one (EVAL-05
  AC 2), and its type comes from the `Fn` bound (CALL-02 AC 1). The expression then reads as ngspice's does.
- **`V` and `I` are inferred** from the array arguments (CALL-02 AC 2): no `::<1, 1>`.
- **The sensing lists are a second module**, so the common case carries no empty `[]`, `[]` (§22.13 rule 7).

What was tried and does not work:

- *Named control ports through a bundle.* The closure would take the bundle and probe its fields (`|c| 2.0 *
  v(c.a)`). A closure that probes has content stage `continuous`, and a bound param value admits `param` (P2.10,
  `E0321`). Letting it through is exactly the value input (d) removes.
- *Named arguments of the closure.* A call through a closure is positional (§3.2.16, `E0140`); and the names would
  have to be declared by the module, which cannot know them.
- *Dropping the environment argument.* ngspice's expressions read `time`, `temper` and `hertz`; without the argument
  those sources are not expressible. It costs `, _` where it is not read.

So the form above is the lightest (d) allows. It stays longer than today's by the list of controls, and that list is
what (d) is for: the device's terminals are in its placement.

What it costs, said plainly:

- a current is sensed in series, so the netlist gains a pair of ports where ngspice names a source;
- `B1 y 0 V = ddt(v(a)) * 1n` needs a helper node in the placer (`signal d: State;` and `v(d) +> ddt(v(a));`), then
  `d` as a control: a closure places nothing. It is expressible; it is one node more than today.

**8. Digital.** `in a: Bit<T>` given an expression is unaffected: a nature port, an anonymous definition (§8.1.12).

**9. T56, T57, SM-10, SM-11.** See section 6. In short: T56 and T57 are released as written and marked Rework; SM-11
is restated without "value input" in phase 7; SM-10's B-source fixture is re-pinned to the (d) form in phase 7, and
its AC about a flow probe is said of an operand (`ddt(l * i(p, n))`, which the inductor already writes).

**Measured on `main` today** (`/var/tmp/piperine-target-main/debug/piperine check`, probes in the scratchpad): a
module with `f: F`, `F: Fn(f64, f64, f64) -> f64`, called in `analog` with three probes is `P0001` ("the template
parameter `F` … bounded by `Fn` is not supported yet"); `[a, b]` of two nodes at an array port is `P0001` ("a node …
inside an array"); a closure parameter is not typed from the bound (`E0181`). All three are rows spec-closure already
closes (ELAB-09 in phase 6, ELAB-06 AC 1 in phase 6, CALL-02 AC 1 in phase 4). So "(d) does not change the language"
holds of the amended spec, and (d) cannot run before phase 6. The plan of section 6 follows from that.

### 1.6 Not chosen: `Analog<T>` for operands

Kept as a record. It is the correct form of option (a), and it was not chosen (section 8, decision 4):

- `pub extern "intrinsic" struct Analog<T = f64>;` in `std::core`, in the prelude. It has no `Repr`, so it is an
  elaboration value by P2.1: its **leaf** is the site of the argument, its **environment** what the argument
  captured in the placer, its **content stage** the stage of the argument (P2.6). It is a zero-parameter closure
  with a name.
- **Made** at an operand position and nowhere else: an argument for a parameter of type `Analog<T>` is checked
  against `T` (so `Lift` applies once, inside: `idt(x, 0.0)` for `ic: Analog<f64?>` passes `Some(0.0)`) and is
  elaborated in the placer as the initializer of a body `let` is. This is §8.3.1 ("a `let` written by the caller"),
  moved from the position to the type, and it is the analog twin of §8.1.12.
- **Read** by P2.8, as a reference reads: where a `T` is expected, `x` is its value at the reader's stage. Passed
  on to another `Analog<T>` parameter it stays what it is.
- A plain operand `T` then admits at most `solve` (a value fixed during a solve, with no tangent); `Analog<T>`
  admits `continuous`. Results: `-> Analog<T>` for a result that depends on the unknowns, `-> T` otherwise
  (`last_accepted -> f64?` is already the second kind).
- Cost: 123 operator declarations and their documentation change spelling; SM-03's "a `let` of a type with `Repr`"
  must name `Analog<T>` too; ELAB-07 AC 1 gains one reference kind. T48 to T54 need a second pass for the result
  type.

---

## 2. Constants

**Rule.** A constant has one home. A value that every model may want is in `std`; `std::spice::constants` holds only
values whose digits are ngspice's and differ, each with its reason.

### 2.1 Math constants are associated constants of the float types

NAME-09 already gives `f64::EPSILON`, `f64::INFINITY` and the rest. The math constants join them, each correctly
rounded for its width (`f16`, `f32`, `f64`, `f128`; `piperine-numbers` has the digits):

`PI`, `TAU`, `E`, `SQRT_2`, `LN_2`, `LN_10`, `LOG2_E`, `LOG10_E`, `FRAC_1_SQRT_2`.

These are Rust's names, which the language follows for its number types (open question 11 of the spec took Rust's
survey whole). `f64::E` is a name inside a type, where the one letter is read with its type; the prelude name is the
full word.

### 2.2 `std::constants` (prelude)

| Name | Value | Was | Note |
| --- | --- | --- | --- |
| `PI` | `f64::PI` | `PI` | kept: the one math constant every model types |
| `EULER_NUMBER` | `f64::E` | `E` | renamed: `E` is one letter |
| `ELEMENTARY_CHARGE` | `1.602176634e-19` C | `Q` | exact (SI 2019) |
| `BOLTZMANN_CONSTANT` | `1.380649e-23` J/K | `K_B` | exact |
| `PLANCK_CONSTANT` | `6.62607015e-34` J s | new | exact |
| `SPEED_OF_LIGHT` | `299792458.0` m/s | new (was `std::spice`) | exact |
| `ELECTRIC_CONSTANT` | `8.8541878128e-12` F/m | `EPS0` | CODATA 2018; the vacuum permittivity |
| `MAGNETIC_CONSTANT` | `1.25663706212e-6` H/m | new | CODATA 2018; the vacuum permeability |
| `CELSIUS_TO_KELVIN` | `273.15` | new (was `std::spice`) | exact |
| `AMBIENT_TEMPERATURE` | `300.15` | kept | 27 °C |
| `DEFAULT_MULTIPLICITY` | `1.0` | kept | |
| `inf` | `1.0 / 0.0` | kept | not touched by A4: it is spelled as a literal is, and `f64::INFINITY` now exists beside it |

`Q`, `K_B`, `EPS0` and `E` are **removed**, not kept as second names: one constant, one name (code rule 4), and a
model that writes one gets the unresolved-name error with the new name in its help. `vt(t)` of `std/analog.msl`
reads the new names; its value does not move.

The `_CONSTANT` suffix and the names `ELECTRIC_CONSTANT` and `MAGNETIC_CONSTANT` (the names CODATA gives ε₀ and μ₀)
are chosen so that **no prelude name equals a name of `std::spice::constants`**. If they were equal, a model of the
library that forgot its `use` would read the prelude's digits with no error.

### 2.3 What `std::spice::constants` keeps

| Constant | Why it stays |
| --- | --- |
| `CHARGE = 1.6021766208e-19` | ngspice-47 `const.h`: CODATA 2014 |
| `BOLTZMANN = 1.38064852e-23` | CODATA 2014 |
| `PLANCK = 6.626070040e-34` | CODATA 2014 |
| `VACUUM_PERMEABILITY = 4.0 * PI * 1e-7` | ngspice's formula (the pre-2019 definition): `1.2566370614359173e-6`, not CODATA 2018 |
| `VACUUM_PERMITTIVITY = 1 / (μ₀ c²)` | derived from the line above: `8.854187817620389e-12` |
| `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY = 3.9`, `SILICON_DIOXIDE_PERMITTIVITY` | a model constant of ngspice, and derived from the line above |
| `REFERENCE_TEMPERATURE = 27.0 + CELSIUS_TO_KELVIN` | ngspice's `REFTEMP` by its formula; equal to `AMBIENT_TEMPERATURE` bit for bit (checked), kept because the models cite `REFTEMP` |
| `BOLTZMANN_OVER_CHARGE`, `VT0` | derived from ngspice's digits |

**Leave**: `PI`, `EULER_NUMBER`, `ROOT_TWO`, `LOG10_E`, `LOG2_E`, `SPEED_OF_LIGHT`, `CELSIUS_TO_KELVIN`. Each is bit
for bit the `std` value: ngspice writes 32 digits, and they round to the same `f64` (checked for `PI`, `e`, `√2`).
The models read `PI`, `EULER_NUMBER`, `f64::SQRT_2`, `f64::LOG10_E`, `f64::LOG2_E`, `SPEED_OF_LIGHT`,
`CELSIUS_TO_KELVIN` from `std`. A test compares the bits of each moved constant with ngspice's literal, so the claim
is held and not trusted.

---

## 3. Instance temperature and multiplicity

### 3.1 What ngspice's `m` is (ngspice-47, read from the source)

| Device | Where `m` enters | Rule |
| --- | --- | --- |
| `bjt`, `cap`, `vccs`, `isrc` | `bjtload.c`, `capload.c`: the stamps are multiplied by `m`; the state is per device; `bjtask.c` multiplies what it reports | **parallel**: `m` devices side by side |
| `res` | `restemp.c`: `conduct = m / (r …)` | parallel (linear, so the same thing) |
| `dio`, `mos1` | `diotemp.c`, `mos1load.c`: `m` is folded into the saturation current, the area, the width | **fold**: one device `m` times as large. Equal to parallel except that the solver's `gmin` and the limiting see the total |
| `ind` | `indload.c`: `INDinduct / m`; the mutual term is not divided | its own |
| `asrc` (`B`) | `asrcload.c`: the *expression* is multiplied by `m`, a voltage included, or divided when `reciprocm` | its own |
| `cccs` | `m * gain * i(sense)` with the sense outside the device | parallel on the output only |

So no one rule of the simulator reproduces ngspice's `m` for every device. That fixes the design: the language gets
the parallel rule as a capability, and `std::spice` uses it exactly where ngspice's code is that rule.

### 3.2 The capability

One trait in `std::core`, in the prelude. A module opts in by implementing it.

```rust
/// A module whose instance stands for `count` identical copies side by side, their matching nodes joined.
pub trait InstanceMultiplicity {
    fn count(self) -> f64;
}
```

`self` is the template (§3.1.4): the function reads the module's params, and it is judged at stage `analysis` (it
may read `simparam`). The engine consults the trait at the instance boundary, as the binder consults `Omittable` and
`Lift` and `?` consults `Try`; the link is by declaration identity (P1.7).

**Applied by the simulator.** The effective multiplicity `M` of an instance is the product of `count` over itself
and every ancestor that implements the trait. The instance then behaves as `M` copies with matching nodes joined:

| On | What the simulator does |
| --- | --- |
| a flow contribution `i(a, b) +> x` of the instance or of anything under it | contributes `M · x` |
| a charge | nothing of its own: `ddt(q)` in a flow contribution is scaled with the contribution |
| a `noise(psd, …)` | the density is `M · psd` (uncorrelated copies add in power) |
| a potential contribution `v(a, b) +> x` | unchanged; the branch's flow unknown is the total |
| a flow probe of the instance's own potential branch | reads the flow of one copy, the unknown over `M` |
| a named `let` | per copy, as written |
| what the host reads at a port (`i(d1)`) | the total |

It is done by the elaborator when it builds the IR of each instance (a factor on the contributions and densities):
no change to the ABI, the plan or the solvers, and the POM is not touched. `M` is an `analysis`-stage value; a param
it reads stays settable.

**What this is not.** No name is implicit: §8.5.1 stays true (`m`, `dtemp` are ordinary names), and a placement that
binds a param the module does not declare is still `E0320`. The decision of 2026-11-23 withdrew implicit params and
automatic scaling together; A4 brings back the scaling as an opt-in a model writes, and leaves the implicit params
withdrawn (decided, section 8).

**The run's `multiplicity`** (the session parameter, `multiplicity()`) is unchanged: a value a `count` may read.

**Temperature: no change** (decided, section 8). A trait `InstanceTemperature`, folded down the tree in the same
way, was drafted and dropped: it removes no line from a model, and a `dtemp` on a block that heats what is under it
was not asked for. `temperature()` stays the run's temperature in every instance (§8.5.2), and a device of
`std::spice` keeps calling `std::spice::temperature::device_kelvin(temp, dtemp)`.

### 3.3 How `std::spice` simplifies, honestly

```rust
// std::spice::multiplicity, shared by every device that adopts the trait
pub fn parallel_count(m: f64?) -> f64 { m.or(multiplicity()).unwrap_or(DEFAULT_MULTIPLICITY) }

// in a model
impl InstanceMultiplicity for Bjt { fn count(self) -> f64 { parallel_count(self.m) } }
```

- `Bjt` loses `let multiplier = …;` and eight `multiplier *` factors (`bjt.msl:449`, `:622` to `:720`). The noise of
  a device that implements the trait cannot be scaled wrongly or forgotten. The capacitors, `VCCS` and
  `CurrentSource` lose their factor.
- **What does not shrink**: the declarations `temp`, `dtemp`, `m` stay in each model, three lines with their
  documentation, and so does the call of `device_kelvin`. The declarations are the model's catalogue (Appendix I
  prints them; ngspice's own tables repeat them). Removing them needs a way for a trait to give a module params, a
  new concept of the language; it is not added (decided, section 8).

**Who adopts `InstanceMultiplicity`**, and how parity is kept:

| Device | Adopts | Why |
| --- | --- | --- |
| `Bjt`, `Capacitor`, `SemiconductorCapacitor`, `VoltageControlledCurrentSource`, `CurrentSource`, the resistors | yes | ngspice's code is the parallel rule |
| `Diode`, the MOSFETs | no; they keep `area * m` as written | ngspice folds. The answers agree but for `gmin` and the Newton path, and §22.13 rule 4 asks for ngspice's equations in ngspice's order |
| `Inductor`, `GeometricInductor` | no | `L / m` with the mutual term unscaled is ngspice's own rule |
| `BehavioralVoltageSource`, `BehavioralCurrentSource` | no | `m` scales the expression, a voltage too; `reciprocm` divides. An ordinary param and one line, as today |
| `CurrentControlledCurrentSource` | no | its sensing branch is its own, and the parallel rule would read one copy's share of the control |

The gate is a twin: a device adopts the trait only if its parity twin at `m = 3` stays inside `ToleranceContract`,
which is not edited. A device that fails it keeps ngspice's rule by hand and the table gains its reason.

---

## 4. Spec changes

Under the decisions of section 8. Each row is text the orchestrator moves in its phase.

| Part, section | Change |
| --- | --- |
| Part III §8 syntax | the `port` production: `( sigtype \| type )` stays in the grammar; the comment "a value type: a value input" becomes "a value type: an operand, in a module with a result (§8.1.4)" |
| §8.1 intro and table | the row "value input" becomes "operand: `x: f64`, in a module with `-> T` only; an expression (§8.3)" |
| §8.1.4 | rewritten with the sentence of M3 (section 1.4): a module with no result is placed and its list names carriers; a module with a result is called and takes operands after its carrier ports. A value type in the list of a module with no result is `E0324` |
| §8.1.5, §8.1.7, §8.1.8, §8.1.9, §8.1.13, §8.1.25 | "value input" becomes "operand" |
| §8.1.14 | `E0811` is said of an operator placed as the top |
| §8.1.19 | adds: a bound closure's environment is recomputed at a host `set` of a param it captured (§8.1.23); the leaf is fixed |
| §8.1 errors | new row `E0324`: a value type in the port list of a module with no result |
| §8.3 intro, §8.3.1, §8.3.7 to §8.3.9, §8.3.13, §8.3.18 | "value input" becomes "operand"; §8.3.1 adds that the expression is elaborated in the placer and reads the placer's names as a closure over the body would (P2.2), its stage its content stage (P2.6). The paragraph "an instance with a value input is named like any other" is said of an operator bound by a `let` |
| §8.4 | new example: a device that takes an expression (a closure param over control ports) and one that takes a stateful thing (a template param) |
| §8.5 | §8.5.3 ("nothing scales or offsets a model") is rewritten: a module that implements `InstanceMultiplicity` is scaled, by the table of 3.2; §8.5.5 shows the `impl` beside the body `let`. §8.5.1, §8.5.2 (temperature and `multiplicity()` are the run's) and §8.5.4 stay |
| Part I §1 constants table (`part_i_values.md:80` to `:101`) | the table of 2.2 |
| Part I §3 rule 13, §3.3 | "a value input" becomes "an operand" |
| Part II §6 rule 17 | "no probe is scaled by a multiplicity" becomes the two probe rows of 3.2 |
| Part IV §11 rule 3, rule 5, rule 13 | "value inputs" becomes "operands" |
| §14 table, rule 5; §14.1.6; §14.4.6; §14.8 | "value inputs" becomes "operands"; §14.1.6 and the noise rule (`part_vii_stdlib.md:712`) cite §8.5 for the scaling; §14.4 is unchanged |
| Part VI §21 rule 8 (`part_vi_io.md:260`) | reworded: the settings are no params; `m` is a param where a model declares it |
| Part VII §22 constants; §22.2.2 (`vt`) | the new names |
| §22.8 | the trait `InstanceMultiplicity` |
| §22.13 rules 5, 10, 11 | rule 5: what `std::spice::constants` keeps (2.3); rule 10 unchanged; rule 11: the adoption table of 3.3. New rule: a device takes an expression as a closure param over its control ports (with a sensing module where it reads currents) and a waveform as a template param |
| Appendix B.2.1 (T1) | the row "argument of a value input" is renamed "operand of a module with a result"; no stage moves |
| Appendix G | G.54 gains the line "2026-12-11, A4: the scaling returns as a trait a module implements; the implicit params stay withdrawn and the temperature stays the run's"; a new entry records why a type for every continuous value and the trait form were rejected (1.2) |
| Appendix H | H.2 gains the math constants; H.8 the trait |
| Appendix I | regenerated from the sources: I.2 shrinks, `std::spice::multiplicity` is added, I.5 shows the new source signatures |
| `amendment/principles.md` | P5.4's first sentence: "An operand is a connection"; P2.10 gains the sentence on the environment (point 3 of 1.5); T1 row 20 renamed; the code map gains `E0324` |
| `design.md` | P5: "an instance with a value input keeps its path" is said of an operator; the Rework table gains the T56/T57 row |

---

## 5. Requirements

New ids continue the scheme by subject. One EARS sentence per line.

**CALL-06. A device's port list holds carriers (A4, M1).**

1. IF a module declared without `-> T` has a parameter of a value type in its port list THEN the system SHALL report `E0324`, naming the parameter and the two forms that replace it (a param; a result).
2. WHEN a module declared with `-> T` lists parameters of value types after its carrier ports THEN the system SHALL accept them as operands and bind them by the one argument rule (CALL-01).
3. WHEN `in a: Bit<T>` is connected to a discrete expression THEN the system SHALL make the anonymous definition it makes today.

**CALL-07. An operand is the placer's expression (A4, M3; restates CALL-04 AC 1).**

1. WHEN an operator is placed THEN the system SHALL elaborate each operand in the placer, its placements being instances of the placer, and the instance SHALL read it at the stage T1 gives its row.
2. WHEN an operand reads a param of the placer and the host `set`s that param THEN the next solve SHALL read the new value, and the param SHALL stay settable.
3. WHEN an operator's body places a `ddt` or an `idt` of an operand THEN the history SHALL belong to the operator's instance, under its path, one per instance.
4. WHEN an operand reads a flow probe of a branch of the placer (`ddt(l * i(p, n))`) THEN the system SHALL check, elaborate and run it.

**ELAB-12. A closure param called with probes (A4, M2; extends ELAB-09).**

1. WHEN a module calls a param of closure type in its `analog` block with probes of its ports as arguments THEN the system SHALL check, elaborate and run it, and each contribution SHALL get the partial of the closure's body against each argument (EVAL-08 AC 3).
2. WHEN `ddx(f(v(a)), v(a))` is written with `f` a closure param THEN the system SHALL give the partial of the body of `f` against its first argument.
3. WHEN the closure captured a param of the placer and the host `set`s it THEN the system SHALL recompute the environment (§8.1.23), the captured param SHALL stay settable (`structural false`), and the leaf SHALL stay fixed.
4. IF the closure bound to a param reads a probe, a carrier, `now()` or `temperature()` THEN the system SHALL report `E0321`, or `E0323` for an `analysis`-stage read.
5. IF a module is placed in the body of the closure THEN the system SHALL report `E0350`.

**SM-19. The behavioural sources take a closure (A4).**

1. The system SHALL declare `BehavioralVoltageSource` and `BehavioralCurrentSource` with `controls` and the param `value: F`, `F: Fn([f64; V], BehavioralEnvironment) -> f64`, and `SensingBehavioralVoltageSource` and `SensingBehavioralCurrentSource` with `controls`, `sense_p`, `sense_n` and `F: Fn([f64; V], [f64; I], BehavioralEnvironment) -> f64`, each sensing branch a short the device owns.
2. WHEN `SensingBehavioralVoltageSource(y, gnd, [], [s], [t]) { value: |[], [i], _| 2000.0 * i }` is placed THEN `op`, `dc` and a transient SHALL give the closed-form values of SM-10's test, and `ac` its small-signal gain.
3. WHEN `BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * (a - b) }` is placed THEN the system SHALL infer `V = 2`, type the closure's parameters from the bound, and force `2 (v(a) − v(b))`.
4. WHEN a twin of the `B` family runs THEN it SHALL match ngspice within `ToleranceContract`, `tc1`, `tc2`, `reciproctc`, `m` and `reciprocm` included.

**SM-20. The independent sources take a waveform template (A4).**

1. The system SHALL declare `VoltageSource` and `CurrentSource` with two ports and the template param `waveform`, left out meaning none.
2. WHEN `let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };` is placed THEN the host SHALL read `i(v1)`, sweep `v1.dc` and name `v1` as the input of a transfer (SM-11 AC 1 restated).
3. WHEN `VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } }` runs a transient THEN the result SHALL equal, sample for sample, the result of today's `VoltageSource {}(a, gnd, pulse { … }())`.

**NAME-14. The constants of `std` (A4).**

1. The system SHALL declare `PI`, `TAU`, `E`, `SQRT_2`, `LN_2`, `LN_10`, `LOG2_E`, `LOG10_E`, `FRAC_1_SQRT_2` as associated constants of every float type, each the correctly rounded value of its width.
2. The system SHALL declare in `std::constants` the names and values of the table of section 2.2.
3. IF a model names `Q`, `K_B`, `EPS0` or `E` THEN the system SHALL report the unresolved name with the new name in the help.
4. The system SHALL hold no constant name in both the prelude and `std::spice::constants`.

**SM-21. `std::spice::constants` holds ngspice's digits only (A4).**

1. The system SHALL keep in `std::spice::constants` exactly the constants of the table of section 2.3.
2. WHEN a constant that left `std::spice::constants` is compared with ngspice-47's literal for it THEN the two SHALL be equal bit for bit as `f64`.
3. WHEN the parity suite runs after the move THEN no number SHALL move.

**INST-01. Multiplicity is applied by the simulator (A4).**

1. WHEN a module implements `InstanceMultiplicity` THEN the system SHALL multiply by `M`, the product of `count` over the instance and its ancestors that implement it, every flow contribution and every noise density of the instance and of everything under it.
2. WHEN such an instance probes the flow of its own potential branch THEN the system SHALL give the flow of one copy.
3. WHEN the host reads the flow at a port of such an instance THEN it SHALL read the total.
4. WHEN a design is run with an instance of count `M` and again with `M` instances of count 1 on the same nodes THEN the node potentials, the port flows and the output noise SHALL agree within `ToleranceContract`.
5. WHEN `count` reads a param and the host `set`s it THEN the next analysis SHALL use the new value.
6. IF `count` is not finite or not positive in a run THEN the analysis SHALL fail with `E0105` naming the instance.

**SM-22. The devices of `std::spice` use the traits (A4).**

1. WHEN a device of the adoption table of section 3.3 is run at `m = 3` THEN its twin SHALL match ngspice within `ToleranceContract`.
2. The system SHALL hold, for every device that does not implement `InstanceMultiplicity`, a row of §22.13 rule 11 with the reason.
3. WHEN the parity suite runs at `m = 1` after the adoption THEN no number SHALL move.

**Amended.**

| Requirement | Change |
| --- | --- |
| SM-10 | AC 1's example becomes an operand (`ddt(l * i(p, n))` and a user operator); the B-source example moves to SM-19 AC 2 |
| SM-11 | "a module with a value input" becomes "an operator bound by a `let`" in AC 2; AC 1's source becomes SM-20 AC 2 in phase 7 |
| CALL-04 | AC 1: "an operand" for "a value input" |
| EVAL-08 AC 9, POS-03 AC 3, POS-04 AC 1, STAGE-03 AC 1, STAGE-06 AC 1 | "operand" for "value input"; no code and no stage moves |
| ELAB-09 | AC 1's "a module has a value input of module type" becomes "a param of module type"; AC 3 is narrowed by ELAB-12 AC 3 |

---

## 6. Task changes

Numbers are proposals (`A4-n`); the orchestrator numbers and places them. Lanes follow the files.

**Running now: nothing changes.** T48 to T54 (SM-02, SM-03) do not read a value input's type and lower nothing A4
moves. Lane X continues.

**On hold: released.**

| Task | Becomes |
| --- | --- |
| T56, T57 (SM-11) | released as written, marked **Rework**: the fixture's source is re-pinned by A4-12. T56's metadata rule stays needed for an operator bound by a `let` |
| T66 to T68 (SM-10) | proceed as written on today's lowering; the B-source fixture is re-pinned by A4-11 |
| Phase 7's hoisting tasks (T310, T312) | proceed as written: operators stay instances with a path |
| T313 "A value input is a connection" | amended: "An operand is an argument of a call; a module with no result has none". It adds `E0324` and CALL-06, CALL-07 |

**New tasks.**

| # | Phase, lane | What | Requirement |
| --- | --- | --- | --- |
| A4-1 | 0 addendum (0b to 0d are closed), spec text | Move this file's sections 4 and 5 into the amendment drafts (`part_i`, `part_iii`, `part_iv`, `part_vii`, `principles.md`, appendices G, H); the text guards of 0d re-run | TEXT-01 |
| A4-2 | 0 addendum, records | The compatibility rows below into `spec.md` and `compat_ledger.tsv` | COMPAT-01 |
| A4-3 | 4c, `std` | The math constants as associated constants of the float types | NAME-14 AC 1 |
| A4-4 | 4c, `std` | `std::constants` renamed and extended; `vt`; every use in `std`, the tests, the spec's examples; the `preformat` fixture of `constants.msl` regenerated | NAME-14 AC 2 to 4 |
| A4-5 | 4c, `std::spice` | `std::spice::constants` shrunk; the bit-equality test; Appendix I regenerated | SM-21 |
| A4-6 | 6f, front end (after the ELAB-09 task) | A closure param called in `analog` with probes: partials, `ddx`, `E0350` in the body. Executor: Opus | ELAB-12 AC 1, 2, 5 |
| A4-7 | 6f, front end and `piperine-api` | The environment of a bound closure is recomputed at a host `set`; the captured param stays settable | ELAB-12 AC 3, 4 |
| A4-8 | 7a, front end (with T313) | `E0324`; operands by CALL-01; the census of the 57 device declarations, each fixture rewritten or pinned as refused | CALL-06, CALL-07 |
| A4-9 | 7a, front end | Instance multiplicity: the trait in `std::core`, the product down the instance tree, the factors on contributions and densities. Executor: Opus | INST-01 |
| A4-10 | 7a, `piperine-parity` | The equivalence test (count `M` against `M` instances) in `op`, `ac`, transient and `noise` | INST-01 AC 4 |
| A4-11 | 7c, `std::spice` | The four behavioural sources in closure form; SM-10's and the `B` family's fixtures re-pinned | SM-19 |
| A4-12 | 7c, `std::spice` (after templates) | The independent sources with a waveform template; every twin that places one; SM-11's fixture re-pinned; the sample-for-sample test | SM-20 |
| A4-13 | 7c, `std::spice` | `std::spice::multiplicity`; each device of the adoption table implements `InstanceMultiplicity`, by its `m = 3` twin | SM-22 |
| A4-14 | 11b, Book | The Book's listings: constants, the one device with a value input, the sources; under the Book review gate | TEXT-01 |

`spice-models` resumes after the merge point with the sources and the `B` sources in today's form. Its remaining
families are written against today's signatures and migrate with A4-11 to A4-13. This is the rework A4 costs: the
call sites of two families, re-pinned once.

**Compatibility rows** (programs accepted on `main` c4cb78069).

| Table | Change | Requirement |
| --- | --- | --- |
| Accepted today, refused after | A value type in the port list of a module with no result (`module Amp(p: Electrical, gain: f64)`, `BehavioralVoltageSource(p, n, value: f64)`): `E0324`; the author writes a param | CALL-06 |
| Accepted today, refused after | `VoltageSource {}(a, gnd, None)`, `CurrentSource {}(a, gnd, pulse { … }())` and both `Behavioral…Source` placements: the signatures of `std::spice` changed | SM-19, SM-20 |
| Removed from the language | The prelude names `Q`, `K_B`, `EPS0`, `E`; `std::spice::constants::{PI, EULER_NUMBER, ROOT_TWO, LOG10_E, LOG2_E, SPEED_OF_LIGHT, CELSIUS_TO_KELVIN}` | NAME-14, SM-21 |
| Runs today, behaves otherwise after | None by A4 itself: a design with no `impl` of the trait runs as today, and `multiplicity()` is unchanged. A `std::spice` device that adopts `InstanceMultiplicity` reports its named `let`s per copy where it reported totals | INST-01, SM-22 |
| Not a change | Every operator and its call sites (`ddt(x)`, `idt(x, 0.0)`, `slew(v(a), 1M, 1M)`); every `in` port given an expression; every result | CALL-07, COMPAT-02 |

The last "behaves otherwise" row needs the user's word under COMPAT-01 only if a device's reported `let` is pinned by
a parity test at `m ≠ 1`; A4-13 checks and, where one is, keeps the total by a `let` that multiplies.

---

## 7. Confidence

Final scores, after the decisions of section 8. A decision is high at 85 or more; every one is.

| # | Decision | Confidence | Note |
| --- | --- | --- | --- |
| 1 | A module with no result lists carriers only; a value type there is `E0324` (the user's (d)) | 92 | |
| 2 | An expression enters a device as a closure param fed with the probes of its ports | 90 | |
| 3 | (d) cannot be the rule for a module with a result: C1 to C3 | 95 | |
| 4 | A module with a result keeps operands, typed as a function's parameters are; the line is placed against called, not a type | 90 | decided (i); was 78 |
| 5 | A nominal `Analog<T>` for every continuous value is rejected | 93 | |
| 6 | The trait form (b) is rejected | 93 | |
| 7 | The stage stays out of the type; P4 unchanged | 90 | follows from 4 |
| 8 | A current is sensed through a branch the device owns | 90 | |
| 9 | A captured param re-evaluates at a host `set`; the leaf is fixed; the param is not structural | 86 | |
| 10 | Partials and `ddx` through a closure param by EVAL-08 AC 2 and AC 3; AC 9 kept for operands | 90 | |
| 11 | Results stay; SM-02 and T48 to T54 unchanged | 95 | |
| 12 | T56, T57 and T66 to T68 released as written, as Rework; the restriction lands in phase 7 with its replacement | 87 | |
| 13 | A waveform is a template param of the source | 85 | the fallback (a `State` node port) is decided by A4-12's first test |
| 14 | The B-source form: array-pattern closure parameters, an environment argument, a sensing module of its own | 88 | the lighter form; three alternatives tried and ruled out (1.5 point 7) |
| 15 | The physical constants, their names and digits (2.2) | 88 | |
| 16 | `Q`, `K_B`, `EPS0`, `E` are removed at once, with the new name in the error | 92 | decided; was 80 |
| 17 | The math constants are associated constants of the float types | 86 | |
| 18 | `std::spice::constants` keeps the nine of 2.3; seven leave, held by a bit test | 92 | |
| 19 | Multiplicity is a trait a module implements; the simulator scales flows and noise; the product goes down the tree | 90 | decided (a) yes; was 85 |
| 20 | The scaling is done by the elaborator on the IR; no ABI, plan or solver change | 85 | |
| 21 | Each `std::spice` device adopts it only where ngspice's code is the parallel rule; the `m = 3` twin decides | 90 | |
| 22 | No `InstanceTemperature` trait; `temperature()` and `device_kelvin` unchanged | 93 | decided (b) no; the drafted trait was at 80 |
| 23 | The declarations `temp`, `dtemp`, `m` stay in each model; no trait gives a module params | 92 | decided; was 82 |
| 24 | The run's `multiplicity()` is unchanged | 87 | |

What raised the numbers: the census of 180 declarations (decisions 1, 3, 4); the three probes on `main`'s binary
(2, 12); ngspice-47's sources for eight devices (19, 21); the bit checks of the constants (15, 18); the nine points
of (d) worked against `std::spice`'s own files (8, 13, 14); the four decisions of section 8 (4, 16, 19, 22, 23).

**Under 85: none.** No question is open.

---

## 8. Decisions

Each was a question of the draft. **Decided 2026-12-11 by the orchestrator under the user's delegation** ("Tu está no
comando"), for the user to review.

**1. The input of a module with a result: option (i).** It keeps its operands, typed like a function's parameters
(`module slew(x: f64, …) -> f64`). *Decided 2026-12-11 by the orchestrator under the user's delegation.*

The reasoning. An operator is called inside an evaluation; it is not placed in the structure. At each call its
operand is a value, carried with its partials, exactly like the argument of `exp(x)`. The user's objection ("x +
v(a, b) não é um número") was to a device's port list, the structural side, and (d) fixes that side. So the line
falls between placed and called, and it is not a type. The spec says it in one sentence (M3, section 1.4), which is
a statement of P5 and no exception. Not chosen: (ii) `Analog<T>` for operands (section 1.6), (iii) explicit closures
at about 1 100 call sites, (iv) nodes only.

**2. The old constant names: removed at once.** `Q`, `K_B`, `EPS0` and `E` are gone with no transition period; a use
of one is a loud error whose help names `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `ELECTRIC_CONSTANT` or
`EULER_NUMBER`. *Decided 2026-12-11 by the orchestrator under the user's delegation.*

**3. Instance settings.** *Decided 2026-12-11 by the orchestrator under the user's delegation.*

- (a) **Yes**: `InstanceMultiplicity`, with the scaling done by the simulator, adopted per device by ngspice's own
  rule and checked by the `m = 3` twins. This reverses, for a module that opts in, the half of the decision of
  2026-11-23 that said nothing scales a model; the implicit params stay withdrawn.
- (b) **No** `InstanceTemperature` trait. It removes no line, and a hierarchical `dtemp` is not asked for: fewer
  concepts. `device_kelvin` and `temperature()` stay as they are.

**4. The three declarations stay.** No trait gives a module params: `temp`, `dtemp` and `m` are declared in each
model. *Decided 2026-12-11 by the orchestrator under the user's delegation.*

---

## 9. Natures as types, probes by bound, and carriers passed to closures

Added 2026-12-11, after the decisions of section 8, which stand. The user's words:

4. "Eu acho que podemos afrouxar algumas regras. Onde eu posso aplicar v(a) ou ddt(a)? Em sinais que tem time que não
   são discretos correto? Pq não ter o tipo Electrical e poder aplicar apenas em impl AnalogNature ou algo assim?"
5. "Aí eu passo o Electrical para dentro do closure, ele usa o ddt(a). A mesma coisa para as funções, não pode usar
   ddt no f64 mas pode em natures".
6. The criterion: "Avalia a elegância e simplicidade das coisas e sempre estime o que vai mudar nas outras tasks. Se
   for elegante o suficiente, englobe em todos os lugares ok? Eliminar casos de exceção é maravilhoso."

### 9.0 Decision-ready summary

| # | Proposal | Recommendation | Elegance: added / removed | Exceptions | Score |
| --- | --- | --- | --- | --- | --- |
| N1 | A nature's capabilities are `impl`s of `std` traits, not fields of the declaration | **Adopt, everywhere** | +3 traits (`Potential<Q>`, `Flow<Q>`, `Continuous`); −1 field grammar, −5 rules of §4, −2 error codes, −1 closed key set | exception 6 loses two of its six traits | 88 |
| N2 | `v`, `i`, `temp`, `pwr` are ordinary `std` functions with a bound; `access:` is gone | **Adopt, everywhere** | +0 concepts (4 one-line functions); −1 special form that declared a name without a declaration (it broke P1) | none listed, one P1 hole closed | 92 |
| N3 | The generic probes carry bounds, so a generic over a nature is checked in its definition | **Adopt, everywhere.** It reverses CD-2, which the user's sentence 4 asks for | +0; −1 rule | **exception 10 dies: 13 → 12** | 88 |
| N4 | `nature` stays a declaration kind, with no body: `pub nature Electrical;` | **Adopt** (a struct that implements `Nature` is not adopted) | −2 grammar productions | none | 86 |
| N5 | A closure or function takes carriers as parameters and probes them inside; such a closure is a legal param | **Adopt, everywhere** (the B-sources take this form) | +1 sentence in P2.6; −0 | none | 88 |
| N6 | `ddt`, `idt` and the other operators take a nature and no `f64` | **Do not adopt.** Decision 1 of section 8 stands | would add one node per nonlinear charge and remove nothing | none | 90 that "no" is right |
| N7 | Where a probe or `ddt` may stand is said by bounds on nets | **Probes: yes, by N2 and N3. `ddt`: no**, its place is T1, a rule of positions that already exists | +0 | none | 87 |
| N8 | `analog for M` read as `impl Analog for M` | **Do not adopt** | would add a trait with no function and remove nothing | none (exception 12 is a user decision and stays) | 88 |
| N9 | Placement: inside A4, same feature, same phases | **A4, not an A5** | | | 86 |

Net effect of the adopted rows: **the exceptions go from 13 to 12**, exception 6 shrinks, five rules of §4 and two
error codes are deleted, one name that no declaration made (`v` from `access: v`) becomes a declared function, and
the grammar loses `nature_field`. Three traits and four one-line functions are added to `std`. No IR, plan, ABI or
solver change: a quantity's name, units and `abstol` reach the IR with the same values, so **no parity risk** in N1
to N5. The cost is the migration: about 127 nature declarations and 162 `access:` lines in some 45 files (section
9.7).

**One point for the user's review, with my recommendation.** Sentence 5 asks for "ddt on natures, not on f64". I
recommend no (N6): it costs one extra unknown per nonlinear charge, or it is `Analog<T>` again. What the sentence
wants is already true in another form, and section 9.5 shows it: a function over `f64` cannot hold a `ddt` today
(`E0350`), and what can is a module, which is the thing that has carriers.

### 9.1 What exists today, and what in it is a special form

```rust
pub nature Electrical {
    potential: Voltage { access: v, units: "V", abstol: 1u },
    flow: Current { access: i, units: "A", abstol: 1p },
}
```

- `nature` is a declaration kind with its own field grammar: three field names (`potential`, `flow`, `value`) and
  three closed quantity keys (`access`, `units`, `abstol`), listed as a closed set in Appendix A.4.
- `access: v` puts the name `v` in scope. No declaration of `v` exists. P1 says a name is a keyword or a
  declaration; this is the one name that is neither. §4 rule 10 then resolves `v(a, b)` "by the nature of `a`",
  a lookup no other call has.
- `Voltage` is a label, not a type (§4 rule 5): two natures connect when the labels are spelt alike.
- The engine derives `Nature`, `Discrete<V>` and `Conservative` from the fields (exception 6).
- `potential<N: Nature>` and `flow<N: Nature>` have a bound that is too wide, so a generic module is checked again
  at each instantiation (exception 10, CD-2).

### 9.2 The model (N1 to N4)

A nature is a carrier type. What its carriers can do is what the type implements. All of it is text in `std`.

```rust
// std::core
pub trait Nature {}                                   // intrinsic: given by a `nature` declaration, and by nothing else
pub trait Discrete<V: Repr>: Nature {}                // a carrier that holds a V, level by level
pub trait Potential<Q>: Nature { const UNITS: str = ""; const ABSTOL: f64 = DEFAULT_POTENTIAL_ABSTOL; }
pub trait Flow<Q>: Nature      { const UNITS: str = ""; const ABSTOL: f64 = DEFAULT_FLOW_ABSTOL; }
pub trait Continuous: Nature {}
pub trait Conservative: Continuous {}
impl<Q, N: Potential<Q>> Continuous for N {}
impl<Q, N: Flow<Q>> Conservative for N {}

pub mod solve {
    pub extern "intrinsic" fn potential<N: Continuous>(a: N, b: N?) -> f64;
    pub extern "intrinsic" fn flow<N: Conservative>(a: N, b: N?) -> f64;
}

// std::carriers
pub struct Voltage;  pub struct Current;  pub struct Temperature;  pub struct Power;

pub nature Bit<T: Repr = bool>;
impl<T: Repr> Discrete<T> for Bit<T> {}

pub nature Electrical;
impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
impl Flow<Current> for Electrical      { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }

pub nature Thermal;
impl Potential<Temperature> for Thermal { const UNITS: str = "K"; const ABSTOL: f64 = 1m; }
impl Flow<Power> for Thermal            { const UNITS: str = "W"; const ABSTOL: f64 = 1n; }

pub nature VSignal;
impl Potential<Voltage> for VSignal { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }

pub fn v<N: Potential<Voltage>>(a: N, b: N?) -> f64 { potential(a, b) }
pub fn i<N: Flow<Current>>(a: N, b: N?) -> f64 { flow(a, b) }
pub fn temp<N: Potential<Temperature>>(a: N, b: N?) -> f64 { potential(a, b) }
pub fn pwr<N: Flow<Power>>(a: N, b: N?) -> f64 { flow(a, b) }

pub module Short<N: Continuous>(a: N, b: N) {}
```

The rules, each one a sentence of the amended §4:

1. `nature N<generics>;` declares a carrier type and implements `Nature`. It has no fields. (N4)
2. A nature is **discrete** when it implements `Discrete<V>`, **continuous** when it implements `Potential<Q>`,
   and conservative when it also implements `Flow<Q>`. A nature implements `Discrete` for one `V` or `Potential` for
   one `Q`, never both and never neither, and `Flow` for at most one `Q` and only with `Potential` (`E0201`, its row
   reworded; the supertraits above already refuse a `Flow` on a discrete nature). `Resolve` is unchanged (`E0203`).
3. A quantity is a type, by convention a unit struct. `UNITS` and `ABSTOL` are associated constants of the impl with
   the defaults of Appendix C.2; an `ABSTOL` that is not positive keeps `E0204`, whose row loses its other two
   cases.
4. A probe is a function. `v` is one function for every nature whose potential is `Voltage`: `Electrical`, `VSignal`
   and any nature a user writes. Thermal's `temp` and `pwr` are the same mechanism, with nothing special.
5. Two natures connect when they are the same type, or when both are continuous with the same `Q` of `Potential`
   and, where both have one, the same `Q` of `Flow`. This is exception 2, restated on the traits. It stays one
   exception: a trait cannot make two types equal.

What this deletes: the productions `nature_field` and the quantity block; §4 rules 3, 6, 7, 9 and 10 (rule 6 becomes
rule 2 above, rule 7 is the bound `V: Repr` of `Discrete`); the closed key set of A.4; `E0205`; `E0206` (a probe on a
nature without the capability is an unsatisfied bound, the code every other bound has); the lookup "resolved by the
nature of `a`"; the engine impls of `Discrete<V>` and `Conservative` (exception 6 keeps `Nature` alone of the
three); exception 10.

**What gets looser** (the user's "afrouxar"):

- A function or module written for `N: Potential<Voltage>` works on every voltage nature, the user's included, and
  is checked once, in its definition.
- A user declares probe functions of any name, several for one quantity, or methods in an `impl` of the nature in its
  own crate. Today one `access` name per quantity is all there is.
- A nature with no `access` name was readable only through `potential`; now any function reads it.
- Carriers go into closures and functions, which probe them (section 9.4).

**What gets stricter, stated plainly.** A quantity is a declared type, so two crates that each declare their own
`Voltage` no longer connect by spelling. They share the quantity by importing it. This is P1 applied to the last
label of the language. In the census every fixture declares its quantities in the file that uses them, so no test
depends on the spelling across crates.

**N4, why `nature` stays a keyword.** The alternative is `struct Electrical;` with `impl Nature for Electrical`.
It was tried on paper against three cases and fails each: (1) a struct has values, a literal and maybe `Repr`, so
`let e = Electrical;` would be a legal value of a type that also types nets, and `Bit<T>` would need a phantom
parameter or a field `value: T` that is a struct field and a carrier's content at once; (2) `Nature` would take
impls outside `std`, against P1.4, and every "is this a carrier port" question would depend on an impl that may sit
in another file; (3) exception 3 and the rule "a parameter of a nature type is a handle" (§3 rule 7) name the kind.
A bodiless `nature` declaration is one keyword that says "this type has carriers and no values". That is a type
kind, as `struct`, `enum` and `trait` are, and not a special case. A user type cannot become a carrier by an impl;
a user declares a nature in one line and gives it capabilities by impls.

### 9.3 Where a probe, a contribution and `ddt` may stand (N7, N8)

Two different questions were in one sentence.

**On what.** A probe applies to a carrier whose nature has the capability: `potential` to `N: Continuous`, `flow`
to `N: Conservative`, `v` to `N: Potential<Voltage>`. A contribution `potential(a, b) +> e` and `flow(a, b) +> e`
has the same bounds, because its target is a probe call. A discrete carrier is read by its name and by `Changes<V>`
(P1.5), bound `N: Discrete<V>`. `in` and `out` (§8.1.5) are written on a port whose nature is `Discrete<V>`; the
half "and does not implement `Resolve`" stays prose, because MSL has no negative bound. §8.1.4 becomes "a port whose
type implements `Nature` is a carrier port", which with M1 of section 1.4 is the whole rule for a device.

**Where.** This is not a property of a net. `ddt(c * v(p, n))` reads two nets and a param; `ddt(x)` with `x` a
`let` reads none by name. What limits it is the position: a `ddt` is a placement, and T1 says where a module is
placed (`analog`, a module body; not a reaction, not a `fn`). What limits a probe is its stage, `continuous`, and T1
says which positions admit it. Both rules exist and are single tables. A bound on "the nets the expression reads"
would be a second way to say what T1 says, so it is not added.

**`analog for M` as `impl Analog for M`: not adopted.** A behaviour block holds statements, not items; a trait
`Analog` would have no function to implement, and the block would still need its own row in T1. Exception 12
(`ddx`, `ac_stim`, `bound_step` only in `analog`) is a user decision and would not die: the functions would still be
tied to a block. Cost without gain.

### 9.4 Carriers passed to closures and functions (N5)

A function has always taken carriers: "a parameter of a nature or bundle type is a handle" (§3 rule 7). On main,
`fn drop(a: Electrical, b: Electrical) -> f64 { 2.0 * v(a, b) }` checks; a closure with the same body is `E0450`
today, and T1 row 24 of this feature already makes the two alike.

What blocked a probing closure as a **param** was P2.6 with P2.10: the content stage of a closure counts its body,
a probe is `continuous`, and a bound param admits `param` (`E0321`). My earlier objection applied this to
`|lag| k * v(a)`, where `a` is captured, and there it is right: a captured node is a reference passed around the
port list. It does not apply to a probe of a **parameter**. P2.6 already says the body is staged "with its
parameters taken as `const`"; it only never said what a probe of a parameter is. One sentence is added:

> A read through a parameter is not content. A probe or a carrier read whose handle is a parameter of the closure
> has the stage of that parameter, so it is `const` in the content stage and takes the stage of the argument at each
> call.

So `|a: Electrical, b: Electrical| k * v(a, b)` has content stage `param` (it encloses `k`) and is a legal param
value. Called in an `analog` block with two nodes, its result is `continuous`. The rule is checked in the
definition of the device: a call through `F: Fn(Electrical, Electrical) -> f64` with node arguments is
`continuous`. The host still cannot `set` it (P2.10). Digital is the same sentence: `|d: Bit, en: Bit| d && en` as
the param of a module with a `digital` block has content stage `const` and reads at `discrete` when called.

Reading `now()` or `temperature()` in the body is still content (`E0323`): it is not a read through a parameter. So
the environment stays an argument.

**The B-sources, final form.** It replaces the form of section 1.5, point 7:

```rust
pub struct BehavioralEnvironment { pub time: f64, pub temper: f64, pub hertz: f64 }

pub module BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>(
    p: Electrical, n: Electrical, controls: [Electrical; V]) { value: F; /* tc1, tc2, reciproctc, m, reciprocm, temp, dtemp */ }

pub module SensingBehavioralVoltageSource<const V: usize, const I: usize,
    F: Fn([Electrical; V], [Electrical; I], [Electrical; I], BehavioralEnvironment) -> f64>(
    p: Electrical, n: Electrical, controls: [Electrical; V], sense_p: [Electrical; I], sense_n: [Electrical; I]) { value: F; }

analog<const V: usize, F> for BehavioralVoltageSource<V, F> {
    v(p, n) +> value(controls, BehavioralEnvironment { time: now(), temper: temperature(), hertz: freq() });
}

let b2 = BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * v(a, b) };
let b1 = SensingBehavioralVoltageSource(y, gnd, [a], [vin_p], [vin_n]) { value: |[a], [sp], [sn], _| 2.0 * v(a) * i(sp, sn) };
```

Against the form of section 1.5: the closure writes `v(a, b)` as the netlist's `v(a, b)` does, where before the
device chose a reference and passed two numbers; the device's body loses the loop that probed each control. The
sensing module stays a second module, because a flow is read only on a branch the module owns (§6 rules 3 and 13):
it must contribute `v(sense_p[k], sense_n[k]) +> 0.0` for the closure's `i(sp, sn)` to read a branch unknown. The
closure runs in the callee, so `i(sp, sn)` there is the callee's branch, which is the correct one. `ddx` and the
partials are unchanged: the closure is a residual function of the one evaluator (P3).

**A closure with memory.** Sentence 5 says the closure "usa o ddt(a)". A closure body places nothing (`E0350`,
T1 row 24) and that stays. What carries memory is a module, and P1.4 already says a module implements `Fn` "by its
port list". So `value:` takes a module with a result wherever it takes a closure:

```rust
pub module lead(nets: [Electrical; 1], _env: BehavioralEnvironment) -> f64 {
    tau: f64 = 1n;
    v(nets[0]) + tau * ddt(v(nets[0]))
}

let b3 = BehavioralVoltageSource(y, gnd, [a]) { value: lead { tau: 2n } };
```

The device's call `value(controls, env)` is then a placement in its `analog` block, legal by T1. No new rule.

### 9.5 `ddt` on natures, not on `f64` (N6): worked out

Three forms were written for the three cases of section 1.3.

**Form A, a node per charge.** `ddt(a, b)` takes a branch.

```rust
// capacitor, linear: no node
i(p, n) +> capacitance * ddt(p, n);

// diode junction charge (nonlinear q(v)): one node
signal q: ChargeState;                       // nature ChargeState; impl Potential<Charge>
potential(q) +> junction_charge(v(ai, k));
i(ai, k) +> ddt(q);

// idt with windup: one node for the integrand
signal u: State;
potential(u) +> ki * v(e) + kt * windup(kp * v(e) + xi, lo, hi);
let xi = idt(u);
```

Cost. Each nonlinear charge and each integrand that is not a bare branch is one more unknown and one more row. The
Gummel-Poon BJT has five charges and four to seven nodes, so its matrix about doubles; MOS1 with Meyer has five
charges on four to six nodes. The linear capacitor form `C * dv/dt` is not what ngspice integrates (it integrates
the state `q = C v`), and for a `C` that depends on `v` the capacitance form does not conserve charge, so the node
is not optional for the semiconductor models. The equations with the node are the same DAE, so results stay inside
the `ToleranceContract` in principle, but the convergence test and the LTE gain unknowns with their own `abstol`,
so step sequences move and every charge-bearing twin is re-judged. `std::spice` has four `ddt` sites today
(capacitor and inductor, both linear); the charge models that the spice-models feature still adds would each pay
the node. An elaborator pass could remove the nodes again, which would be machinery whose only purpose is to undo
the rule.

**Form B, a continuous quantity.** `v(a)` returns a type that stays "continuous" through arithmetic, and `ddt`
takes that type. This is `Analog<T>` (option (a), scored 70 in section 1.2, not chosen in section 1.6): every
arithmetic trait impl twice, `let` types that are not `f64`, and the question "which inputs does it read" that the
user raised in sentence 2.

**Form C, today's.** `ddt(e)` takes a value; the evaluator carries the value with its partials.

| | Concepts added | Concepts removed | Nodes | Parity | Call sites touched |
| --- | --- | --- | --- | --- | --- |
| A | a state nature per charge kind | none: `limit`, `noise`, `cross`, `slew`, `delay` still take values, so M3 stays | +1 per nonlinear charge or integrand | every charge twin re-judged | 11 in `std` now, every future charge |
| B | one type and its impls | none | 0 | none | about 1 100 |
| C | none | none | 0 | none | 0 |

Form A removes nothing: M3 (a called module takes operands) is still needed for the twenty other operators. So N6
fails the user's own criterion: it adds, removes no exception, and costs unknowns.

**What the sentence asks for is already the rule.** "Não pode usar ddt no f64 mas pode em natures", read for
functions: a `fn` over `f64` cannot contain `ddt` (a function places nothing, `E0350`). What can is a module, and a
module is the thing with carriers. A user who wants "the derivative of this net" as a named thing writes it once:

```rust
pub module potential_rate<N: Continuous>(a: N, b: N) -> f64 { ddt(potential(a, b)) }
```

and calls `potential_rate(p, n)`. It is a library module over the existing `ddt`, with no change to `ddt` and no node.
`ddt(k)` of a param is legal and is zero; that is harmless and is the same as `ddx` of a constant.

### 9.6 Spec changes, requirements

| Part | Section | Change |
| --- | --- | --- |
| II | §4 | Rewritten around section 9.2: the declaration, the capability traits, rule 2 (one kind), quantities as types, connection by `Q`. Rules 3, 6, 7, 9, 10 deleted; rule 11 becomes "the bounds `Continuous`, `Conservative`, `Potential<Q>`, `Flow<Q>`, `Discrete<V>`"; rule 13 reworded. `E0205`, `E0206` retired; `E0201`, `E0204` reworded |
| II | §6 | The probe table lists functions with their bounds; rule 4 gives the two signatures; rule 10 is the bound |
| I | §3 rule 7 | Gains "a closure parameter likewise" |
| III | §8.1.4, §8.1.5 | "A port whose type implements `Nature` is a carrier port"; direction on a `Discrete<V>` nature |
| III | §8.3, App. I | The B-sources of section 9.4 |
| IV | §11 (`Short`) | `Short<N: Continuous>` |
| VII | §22 | `std::carriers` as in section 9.2 |
| App. A, B | A.4, B.1 | The quantity keys leave A.4; `nature_decl ::= attrs 'pub'? 'nature' IDENT generics? ';'`; `nature_field` deleted |
| design | P1.4, P1.5, P2.6, exceptions | P1.4: a `nature` declaration implements `Nature` only. P1.5: its last sentence (per instantiation) deleted. P2.6: the sentence of section 9.4. Exceptions: 10 deleted, 6 and 2 reworded, the count is 12 |

**NAME-14a (amends NAME-03 and NAME-04).** Capabilities of a nature are impls.
1. The system SHALL accept `nature N;` and refuse a nature with a body, naming the `impl` to write in its place.
2. WHEN a nature implements both `Discrete<V>` and `Potential<Q>`, neither, two `Potential`, or two `Flow` THEN the
   system SHALL refuse it with `E0201`.
3. WHEN two continuous natures with the same `Q` of `Potential` are connected THEN the system SHALL accept it, and
   SHALL refuse two whose `Q` are different types of the same spelling.
4. The `abstol` and units of every unknown in the IR SHALL equal, bit for bit, those of the same design before the
   change (the whole `std` and every twin).

**NAME-15.** Probes are functions with bounds.
1. `v`, `i`, `temp`, `pwr` SHALL be functions declared in `std::carriers`; no name SHALL come from an attribute.
2. WHEN `v(a)` is written with `a` of a nature that does not implement `Potential<Voltage>` THEN the system SHALL
   refuse it as an unsatisfied bound, in a generic definition as well as at a use.
3. WHEN a module generic over `N: Nature` calls `potential` on an `N` THEN the system SHALL refuse it in the
   definition; with `N: Continuous` it SHALL check once and instantiate for every continuous nature (NAME-04 AC 4 is
   reversed; exception 10 is deleted).
4. A user function `fn volts<N: Potential<Voltage>>(a: N) -> f64 { potential(a, None) }` SHALL read `Electrical`,
   `VSignal` and a user's voltage nature with one definition.

**ELAB-13 (amends ELAB-09).** Carriers as parameters of a closure.
1. WHEN a closure whose body probes only its own parameters and reads only params and constants is bound to a param
   THEN the system SHALL accept it, and a call of it in `analog` with nodes SHALL have stage `continuous`.
2. WHEN such a closure probes a captured node, or reads `now()`, THEN the system SHALL refuse it (`E0321`, `E0323`).
3. WHEN a module with a result is bound where `F: Fn(..) -> R` is asked THEN the device's call SHALL be a placement,
   and the placed module's `ddt` SHALL integrate as it does placed by hand.
4. The same SHALL hold for a discrete carrier parameter in a `digital` block, with stage `discrete`.

**SM-20 (amended).** The B-sources have the signatures of section 9.4; AC 2 of the earlier SM-20 reads
`value: |[], [sp], [sn], _| 2000.0 * i(sp, sn)`; the closed-form and twin results are unchanged.

### 9.7 Tasks, and what changes in the other tasks

New tasks, continuing section 6:

| Task | Phase, lane | What | Requirement |
| --- | --- | --- | --- |
| A4-15 | 0 addendum, text | The amended §4, §6, A.4, B.1, P1.4, P1.5, P2.6 and the exception list (12) as the sections will read | NAME-14a, NAME-15, ELAB-13 |
| A4-16 | 4c, parser and POM | `nature N;`; a body is refused by name with the impl to write; the POM's nature has no fields; printer, formatter, `docs/pom` | NAME-14a AC 1 |
| A4-17 | 4c, `std` | `core.msl`: `Potential`, `Flow`, `Continuous`, the two blanket impls, the bounds of `potential` and `flow`. `carriers.msl` as in section 9.2. `analog.msl`: the helper `potential_rate<N: Continuous>(a, b)` of section 9.5 (named `rate` until T464: `rate` is `State`'s flow probe), and `State` by capability | NAME-15 AC 1 |
| A4-18 | 4c, checker | A nature's kind from its impls (`E0201`); identity by `Q`; the access-alias table and its lookup deleted; `E0205`, `E0206` retired | NAME-14a AC 2, 3; NAME-15 AC 2 |
| A4-19 | 4c, elaboration | `UNITS` and `ABSTOL` read from the impls; the bit-for-bit check of NAME-14a AC 4 over `std` and the twins' IR | NAME-14a AC 4 |
| A4-20 | 4c, migration | Every nature declaration and `access:` line outside `std`: compatibility-ledger row, one commit per directory | COMPAT-01 |
| A4-21 | 6f, checker | P2.6's sentence: a read through a parameter; closures and functions over carriers; the refusals | ELAB-13 |
| A4-22 | 11b, Book | The Book's one nature listing and its probe text; under the Book review gate | TEXT-01 |

Existing tasks:

| Task | Change |
| --- | --- |
| T162 (a generic over `N: Nature` checked per instantiation, `nature_instantiation.rs`) | **Removed.** Replaced by NAME-15 AC 3 inside A4-18; its check C56 is rewritten to the definition-time refusal |
| T164 (natures connect by name or by quantity names) | Reworded to "by type, or by the `Q` of `Potential` and `Flow`"; same file, same size |
| T147 (no probe by simple name) | Smaller: `v` and `i` are now declared functions, so the task only deletes `CallClass::Probe` |
| T159 (a probe call against `P: Probe`) | Unchanged in substance; "a probe call" is a call of `potential`, `flow` or a function whose body is one (`v`), which the task must say |
| The task that declares the intrinsic traits in `core.msl` (tasks.md line 4404) | The engine impl list loses `Discrete<V>` and `Conservative`; it keeps `Nature` |
| The task of `E0187` for impls of intrinsic traits outside `std` (line 4912) | `Nature` stays in its list; `Potential`, `Flow`, `Discrete` are ordinary traits a user implements for its own nature |
| The stage declarations of the intrinsics (line 5929) | Unchanged; `v`, `i` take the stage of their body |
| A4-11 to A4-13 (the B-sources and their twins) | Written with the signatures of section 9.4; they now depend on A4-21 |
| T313, T56, T57, T66 to T68 | As section 6 says; T66's example becomes `i(sp, sn)` inside the closure |
| EXC-01 and its checks | The count 13 becomes 12; the check of exception 10 is deleted, C313 is reworded |

Phases and lanes: A4-15 joins the phase-0 addendum with A4-1 and A4-2. A4-16 to A4-20 are phase 4c, beside A4-3 to
A4-5, and need phase 4's associated constants and trait defaults (the task group "every operator a trait call …
associated constants"). A4-21 is phase 6f with A4-6 and A4-7, after ELAB-09. Nothing in phases 0a to 0d or in lane X
(T48 to T54) changes.

The migration, counted on main `620d86fa5` over `docs crates tests examples`:

| Where | Nature declarations (lines) | Files |
| --- | --- | --- |
| `std` | 5 | 2 (`carriers.msl`; `State` in `analog.msl`, missed by the first count and found by T464); `std::spice` declares none and its probe calls do not change |
| `docs/spec` | about 15 | 6 |
| `docs/pom`, Book | about 6 | 4 |
| `crates/*/tests`, `tests/` | about 100 | about 35 |
| Total | 128 (127 before T464 counted `State`), with 164 `access:` lines | about 46 |

Of the 141 quantity lines the scan could classify (the rest are split over lines), 99 are a voltage read as `v` or
a current read as `i` and become an impl with no new function when the file uses `std`'s `Voltage` and `Current`;
the other 42 keep a probe name of their own (`te`, `pos`, `joules`, `lvl`, …) and gain a one-line function each. Probe **call** sites do not change anywhere. Parity
risk: none expected, and NAME-14a AC 4 is the gate that proves it before any twin runs.

### 9.8 Confidence

Continuing the table of section 7.

| # | Decision | Score | What raised it, or what is open |
| --- | --- | --- | --- |
| 25 | N1: capabilities are impls of `Potential<Q>`, `Flow<Q>`, `Discrete<V>` | 88 | Written out for the four `std` natures and the HV variant of §4 rule 5; needs trait constants with defaults, which §3.7 has |
| 26 | N2: probes are bounded functions, `access` is gone | 92 | Census: 26 distinct quantity and name pairs, none needs more than one function; Thermal is the same mechanism |
| 27 | N3: bounds on `potential` and `flow`; exception 10 deleted | 88 | Reverses CD-2, on the user's sentence 4. `Short` is the only generic over a nature in `std` and takes `N: Continuous` |
| 28 | N4: `nature` stays a keyword, bodiless | 86 | Three counter-cases against the struct form (section 9.2) |
| 29 | Quantities are types, so identity is by declaration | 85 | Stricter than a label across crates; no fixture depends on it |
| 30 | N5: a read through a parameter is not content (P2.6) | 88 | The sentence is consistent with "parameters taken as `const`"; checked against `|lag| k * v(a)`, which stays `E0321` |
| 31 | The B-sources take carriers in the closure | 87 | Flow read on the callee's own sensing branch; needs arrays of nodes, as the earlier form did |
| 32 | A closure with memory is a module bound to the `Fn` param | 85 | P1.4 as written; no std model needs it, so it is proved by one test, ELAB-13 AC 3 |
| 33 | N6: `ddt` keeps a value operand | 90 | Forms A and B written for the three cases; A adds unknowns and removes no rule |
| 34 | N7: positions stay T1, no bound on nets read | 87 | A bound would restate T1 |
| 35 | N8: no `impl Analog for M` | 88 | Removes nothing |
| 36 | N9: inside A4, phases 0 addendum, 4c, 6f, 11b | 86 | It shares the B-source tasks and the exception count with A4; an A5 would split one std rewrite in two |

Not run, stated as such: no prototype of the bodiless nature or of the bounded probes exists, because main has
neither trait constants in impls of a nature nor closure params (`P0001`, section 1.5). The scores rest on the
written forms and on the spec text, and A4-19's bit-for-bit check is what turns 25 to 29 into evidence.

### 9.9 Decisions

**Decided 2026-12-11 by the orchestrator under the user's delegation**, for the user to review.

| # | Decision |
| --- | --- |
| N1 | **Adopted, everywhere.** A nature's capabilities are impls of `Potential<Q>`, `Flow<Q>` and `Discrete<V>` |
| N2 | **Adopted, everywhere.** `v`, `i`, `temp`, `pwr` are bounded `std` functions; `access:` is removed |
| N3 | **Adopted, everywhere.** `potential<N: Continuous>`, `flow<N: Conservative>`; a generic over a nature is checked in its definition; exception 10 is deleted and the count is 12 |
| N4 | **Adopted.** `nature` stays a keyword with no body; a struct that implements `Nature` is not a carrier type |
| N5 | **Adopted, everywhere.** Closures and functions take carriers and probe them; P2.6 gains its sentence; the B-sources take the form of section 9.4 |
| N6 | **Not adopted.** `ddt`, `idt` and the other operators keep a value operand; decision 1 of section 8 stands |
| N7 | Follows from N2, N3 and N6: probes are limited by bounds, `ddt` by its position in T1 |
| N8 | **Not adopted.** No `impl Analog for M` |
| N9 | **Adopted.** Section 9 is part of A4, in this feature; there is no A5 |

**N3 reverses CD-2.** CD-2 was a user decision: a generic over `N: Nature` is checked at each instantiation, and the
bound `N: Conservative` was offered in open question 2 and declined. The user's sentence of 2026-12-11 is later and
explicit: "Pq não ter o tipo Electrical e poder aplicar apenas em impl AnalogNature ou algo assim?". The later
sentence wins. CD-2 is reversed, and `.specs/STATE.md` records it when this file is applied.

**N6 is the one point for the user to review on return, against their literal sentence 5** ("não pode usar ddt no
f64 mas pode em natures"). The reason it is not adopted, from section 9.5: a `ddt` that takes only a nature costs
one more unknown for each nonlinear charge and each integrand that is not a bare branch (the matrix of a
Gummel-Poon BJT about doubles) and every charge-bearing twin is judged again, or else it is the type `Analog<T>`
that sections 1.2 and 1.6 did not choose. It removes no rule, because `limit`, `noise`, `cross`, `slew` and `delay`
still take values. What the sentence asks for is given in two ways. A `fn` over `f64` cannot hold a `ddt` (`E0350`);
only a module can, and a module is what has carriers. And `std::analog` gains the helper

```rust
pub module potential_rate<N: Continuous>(a: N, b: N) -> f64 { ddt(potential(a, b)) }
```

so "the derivative of this net" is written `potential_rate(p, n)`, on carriers, with no change to `ddt` and no extra node.

---

## 10. Applied: the ids in `spec.md` and `tasks.md`

Applied on 2026-12-11 to the planning documents (no code, no `docs/spec/`). The text of each section as it will read
is written as section 11 by T463 and reviewed by T464.

**Requirements.** As drafted, with three corrections made while applying:

- `NAME-14a` is **NAME-16** in `spec.md` (the spec validator takes no letter suffix).
- Section 9.6 says "SM-20 (amended)" for the behavioural sources; they are **SM-19**, and its criteria carry the
  signatures of section 9.4. SM-20 is the independent sources, unchanged from section 5.
- ELAB-12 AC 4 is narrowed by ELAB-13: a closure that probes its own parameters is legal; one that probes a node it
  captured, or reads `now()` or `temperature()`, is refused. CALL-07 AC 4 states decision N6 (`ddt(e)` takes any
  `f64` expression and adds no unknown) and the helper `potential_rate`; the flow-probe operand it drafted is SM-10 AC 1.

The checks are C391 to C437. C49 (NAME-03 AC 2, four engine traits) moved from T132 to T474, and C56 (NAME-04 AC 4,
now the check in the definition) from the removed T162 to T475.

**Tasks.**

| Draft | Task | Sub-phase |
| --- | --- | --- |
| A4-1, A4-15 (the text) | T463 (written out), T464 (reviewed) | 0e, new |
| A4-2 (compatibility rows) | no task: written with the application (`spec.md`, `compat_ledger.tsv`, `compat/draft-receivers.md`) | |
| A4-3, A4-4, A4-5 (constants) | T465, T466, T467 | 4c |
| A4-16 (parser and POM) | T468 (`nature N;` parses), T474 (a body is refused, after the migration) | 4c |
| A4-17 (`std`) | T469 (`core.msl`), T472 (`carriers.msl`, `potential_rate`, `State`) | 4c |
| A4-18 (checker) | T470 (the kind from the impls), T475 (bounds, the definition-time check; replaces T162), T164 amended (identity by `Q`) | 4c, 4e |
| A4-19 (elaboration) | T471 | 4c |
| A4-20 (migration) | T473 | 4c |
| A4-6, A4-7, A4-21 (closure params) | T476, T477, T478 | 6f |
| A4-9, A4-10 (multiplicity) | T479, T480 | 7a |
| A4-11, A4-12, A4-13 (`std::spice`) | T481, T482, T483 | 7c |
| A4-8 (`E0324`, the census of devices) | T484 | 7c, not 7a: it lands after T481 and T482, because the sources of `std::spice` list a value type until those tasks rewrite them |
| A4-14, A4-22 (the Book) | T485 | 11b |

Amended: T56, T57, T66 to T68 (**Rework** for A4), T132, T147, T159, T164, T201, T287, T306, T313 (now "An operand
is an argument of a call", with CALL-07), T327, T450. Removed: T162. The tasks are 484.

**Exceptions.** Twelve. The design keeps the numbers of the list and marks row 10 deleted, so "exception 12" and the
others still name what they named.

---

## 11. The text as the sections will read it

Written by T463 (phase 0e), for T464 to review. One entry per row of the A4 table of `compat/draft-receivers.md`, in its
order: `11.n` is row *n*, 42 rows (41 and 42 added by T464), and each opens with the row's **Lands in** (the receiving task) and the section it
changes. An entry gives the sentence, table row or error row as `docs/spec/` will read it; "replaces" names what goes. A
section the entry does not mention keeps its text, or the text its own phase-0 draft gives it. Where a phase-0 draft already
rewrites the sentence (`part_iii_structure.md`, `part_ii_carriers.md`, `part_iv_behavior.md`), the entry says "on top of
the Part III draft" and gives the final text. Nothing here is in `docs/`. One decision stands
for every entry: "value input" is **operand** only for a module with a result; for a device it is gone (`E0324`).
Citations: `[CALL-06; M3]` is a requirement of `spec.md` and the model line of section 1.4.

### 11.1 Part III, the `port` production (row 1; lands with T484)

Replaces the comment of the production, in §8 and in Appendix B.1:

```
port           ::= attrs dir? IDENT ':' ( sigtype | type ) ( '=' expr )?         // a value type: an operand, in a module with a result (§8.1.4)
```

[CALL-06; M3]

### 11.2 §8.1 intro and table (row 2; lands with T484)

Replaces the first paragraph and the last row of the table:

> A **port** is a name in a module's port list. It is a carrier, a bundle of carriers, or, in a module with a result, an
> operand. A **param** is a value fixed during a solve: the model reads it, the host sets it.

| Port | Written | Connected to |
| --- | --- | --- |
| operand, in a module with `-> T` only | `x: f64` | an expression (§8.3) |

Replaces the paragraph after the table:

> An **operand** is a port of a value type in the list of a module with a result. At each instance it names the expression
> the caller wrote in that position (§8.3.1). A module with no result has none: a value type in its list is `E0324`
> (§8.1.4).

### 11.3 §8.1.4 (row 3; lands with T484)

Replaces §8.1.4 (and the sentence of M3 of section 1.4 is its last paragraph):

> - **§8.1.4** The type of a port decides its kind. A nature or an array of natures makes a carrier port: a port whose
>   type implements `Nature` is a carrier port (§4). A bundle type makes a bundle port. A value type makes an operand,
>   and only in a module with a result; a value type in the port list of a module with no result is `E0324`, and the
>   message names what to write instead: a param (a number, or a closure over control ports), or a result. **A module
>   with no result is placed: its list is a port list, and names the carriers it is wired to. A module with a result is
>   called: its list is an argument list, and after its carrier ports it takes operands, bound and typed as the arguments
>   of a function are ([§3.2](part_i_values.md#32-parameters-and-calls)).** [CALL-06; M1, M3]

### 11.4 §8.1.5, §8.1.7, §8.1.8, §8.1.9, §8.1.13, §8.1.25 (row 4; lands with T484)

Each sentence as it reads on top of the Part III draft (the draft's §8.1.7 keeps its other changes):

> - **§8.1.5** A carrier port of a discrete nature, that is, one whose type implements `Discrete<V>` (§4), and that does not
>   implement `Resolve` (rule 8 of §4), **MUST** have a direction, `in` or `out`. A carrier port of any other nature
>   **MUST NOT** have one. A bundle port takes no direction, `flip` in its type, or `in` (§7). An operand **MUST NOT** have a
>   direction. The half "does not implement `Resolve`" is prose: the language has no negative bound.
> - **§8.1.7** (the Part III draft's text, with its last sentence) `= expr` on a port of a continuous nature or on an
>   operand is `E0311`; on a bundle port, `E0264`.
> - **§8.1.8** Every port **MUST** be connected at every instance, except a trailing operand whose type implements
>   `Omittable`, which reads `Omittable::omitted()` when left out (§3.2). A carrier port is never optional.
> - **§8.1.9** Connections are positional. After them, optional operands **MAY** be passed by name (§3.2).
> - **§8.1.13** An operand takes any expression of its type, discrete or continuous. It **MAY** probe: `slew(v(a), …)` is
>   accepted.
> - **§8.1.25** An operand is evaluated as §8.3.1 states. It has no storage and no events.

[CALL-06, CALL-07; A4 rows of §4 and §9.6, M3]

### 11.5 §8.1.14 (row 5; lands with T484)

Replaces the last sentence of §8.1.14:

> … and a piecewise-linear waveform (`E0810` when a run has none). A top module with no result takes no operand
> (`E0324`); `E0811` is said of an **operator** named as the top, that is, a module with a result, whose operands the host
> cannot drive as a source.

[CALL-06; M1; the decision "narrow" of section 1.4, "Special cases that die"]

### 11.6 §8.1.19 (row 6; lands with T477)

Adds, after the Part III draft's text of §8.1.19:

> A bound closure's **environment** is what it captured: params, constants and const generics of the parent. When the host
> `set`s a param it captured, the environment is recomputed (§8.1.23) and the captured param stays settable. The **leaf**,
> which body the closure is, is fixed at elaboration, and the host cannot `set` the closure itself (`E0803`).

[ELAB-12 AC 3; P2.10]

### 11.7 §8.1 errors, `E0324` (row 7; lands with T484)

Adds one row to the table of errors of §8.1:

| Code | Condition | Phase |
| --- | --- | --- |
| `E0324` | a parameter of a value type in the port list of a module with no result (§8.1.4) | elaboration |

[CALL-06 AC 1]

### 11.8 §8.3 intro, §8.3.1, §8.3.7 to §8.3.9, §8.3.13, §8.3.18 (row 8; lands with T313)

On top of the Part III draft:

> **§8.3, the first paragraph** (replaces) A module with a result can be placed inside an expression. It takes operands
> after its carrier ports (§8.1.4). Every operator that keeps a state of its own is written this way: integrators, filters,
> a slew limiter, a transition.
>
> **§8.3.1** (replaces the Part III draft's text) An operand is a connection. **The instance reads the placer's
> expression**, elaborated in the placer: a name in it is the placer's name, read as a closure over the body would read it
> (P2.2), and its stage is its content stage (P2.6), the stage T1 gives it (row 20). The expression is read where the
> instance reads it and differentiated as written. A flow probe is a legal operand (`idt(l * i(p, n))`), and `ac`
> linearizes the operator in the sensed flow. A placement inside an operand is an instance of the placer. [CALL-07 AC 1]
>
> **§8.3, the paragraph of the instance** (on top of the draft of "The head") **An instance of an operator is named like
> any other** (SM-11): bound by a `let` it has the `let`'s name, and the host reads its path, its params and its branch
> currents; whatever an implementation fuses (Appendix C), the path and the branch currents of the instance are
> kept in the metadata, and the host is never answered `E0801` for them.
>
> **§8.3.7** (the Part III draft's text, "value inputs" read "operands") Arguments follow the one rule of §3.2:
> connections and operands are positional, in port-list order, and trailing optional operands (those whose type implements
> `Omittable`) **MAY** be left out or passed by name; a value that does not unify and has a `Lift` is lifted.
>
> **§8.3.8** is unchanged: a name in an argument expression resolves in the caller's scope.
>
> **§8.3.9** An operand **MAY** be read in the callee's body `let`s, result, `analog` blocks, event expressions and
> reaction bodies. Each read is checked as if the caller's expression were written there: a continuous argument read by a
> definition of the callee is `E0336` at the call.
>
> **§8.3.13** **Evaluation of an operand elsewhere.** A read of an operand in the callee's `analog` block evaluates the
> caller's expression at the current iterate and differentiates it (§11 rule 5). A read in a reaction of the callee
> evaluates it at the reaction's instant. A read in a located event is evaluated by the solver. An operator that keeps the
> past of an operand, by an `idt` of it or by a signal of its own that carries it, keeps that history in its instance, under
> its path, one per instance. [CALL-07 AC 3]
>
> **§8.3.18** An operand or result is a value of its type (§3.3.1). An `analog` read through either is an ordinary read
> (§3.3.6).

The rest of the Part III draft's §8.3 entries read "operand" where they read "value input" (§8.3.4's table row, §8.3.5, §8.3.6,
§8.3.12, §8.3.16). The row SM-11 of `crates/piperine-language/tests/support/text_decisions.tsv` holds the sentence "An
instance with a value input is named like any other"; T313 rewords it to "An instance of an operator is named like any
other" in the commit that lands this entry. [CALL-07; SM-11, SM-02]

### 11.9 §8.4, the device that takes an expression (row 9; lands with T476)

Adds to the examples of §8.4, after the binning example:

```rust,fragment
/// A device takes an expression as a closure param, and calls it with the probes of its own ports.
pub module Scaled<F: Fn(Electrical, Electrical) -> f64>(p: Electrical, n: Electrical, control: Electrical) {
    law: F;
}
analog<F> for Scaled<F> { i(p, n) +> law(control, gnd); }

let s = Scaled(a, b, c) { law: |x, y| 2.0 * v(x, y) };
```

> A port list names carriers only (§8.1.4), so an expression enters a device as a param of closure type. The device calls
> it in its `analog` block with its own ports. The closure's parameters are carriers, and a probe of a parameter is not
> content ([§3](part_i_values.md#3-functions) rule 7), so the closure is a legal param value whose content stage is
> `param`; the call is `continuous`. A closure that probes a node it captured is `E0321`, and one that reads `now()` or
> `temperature()` is `E0323`; the device passes such values as arguments. A closure body places nothing (`E0350`).

[ELAB-12, ELAB-13; section 9.4]

### 11.10 §8.4, the device that takes a thing with memory (row 10; lands with T481)

Adds to the same examples, after 11.9:

```rust,fragment
/// A module with a result is a template that satisfies `Fn` by its port list (§8.4.5): the device's call places it.
pub module integral(nets: [Electrical; 1], _environment: BehavioralEnvironment) -> f64 {
    gain: f64 = 1k;
    gain * idt(v(nets[0]))
}
let b3 = BehavioralVoltageSource(y, gnd, [a]) { value: integral { gain: 2k } };
```

> A closure places nothing (`E0350`). What keeps a state of its own (an `idt`, a signal, an event) is a module, and a module
> with a result implements `Fn` by its port list (§8.4.5). A param of type `F: Fn(..) -> R` accepts either, and the device's
> call of it is a placement, so an `idt` in the placed module integrates as it does placed by hand. A thing with state and events, such as a waveform, is a
> template param likewise (§22.13 rule 15).

[ELAB-13 AC 3, SM-19; section 9.4]

### 11.11 §8.5.3, §8.5.5 and §8.5.6 (row 11; lands with T479)

Replaces §8.5.3; adds a sentence to §8.5.5; adds §8.5.6 (the number is free: §8.5 goes from §8.5.5 to §8.5.7). The paragraph that opens §8.5 reads: "An instance has no implicit params: `m`
and `dtemp` are ordinary names. The run sets a temperature and a multiplicity, and a model reads them. A module that
implements `InstanceMultiplicity` is scaled by the simulator."

> - **§8.5.3** A module that implements `InstanceMultiplicity` ([§22.8](part_vii_stdlib.md#228-core-primitives)) stands
>   for `count` copies of itself side by side, with matching nodes joined; the simulator applies it (§8.5.6), and the model
>   does not. A module that does not implement it is not scaled: nothing scales or offsets it, and the model decides
>   whether to use `temperature()` as its temperature all along, as an initial temperature, or to ignore it. The
>   recommended fallbacks are `temperature().unwrap_or(AMBIENT_TEMPERATURE)` and
>   `multiplicity().unwrap_or(DEFAULT_MULTIPLICITY)`. The temperature has no trait: `temperature()` is the run's in every
>   instance (§8.5.2).
> - **§8.5.5** (adds, after the first sentence) A model that implements the trait says so beside the `let`:
>   `impl InstanceMultiplicity for Bjt { fn count(self) -> f64 { parallel_count(self.m) } }` (§22.13 rule 11).
> - **§8.5.6** (new) **Applied by the simulator.** The effective multiplicity `M` of an instance is the product of `count`
>   over itself and every ancestor that implements the trait. It is an `analysis`-stage value, and a param it reads stays
>   settable. The instance then behaves as `M` copies with matching nodes joined:
>
> | On | The simulator |
> | --- | --- |
> | a flow contribution `i(a, b) +> x` of the instance or of anything under it | contributes `M · x` |
> | a charge | does nothing of its own: `ddt(q)` in a flow contribution is scaled with the contribution |
> | a `noise(psd, …)` | takes the density `M · psd` (uncorrelated copies add in power) |
> | a potential contribution `v(a, b) +> x` | leaves it: the branch's flow unknown is the total |
> | a flow probe of the instance's own potential branch | reads the flow of one copy, the unknown over `M` |
> | `p.inflow()` at a port of the instance | reads the flow into one copy, the total over `M` |
> | a named `let` | is per copy, as written |
> | what the host reads at a port (`i(d1)`) | is the total |
>
> `count` that is not finite or not positive in a run fails the analysis with `E0105`, naming the instance.

§8.5.1, §8.5.2 and §8.5.4 stay. The Resolution that withdrew the automatic scaling (G.54) gains: "A4 (2026-12-11) brings the
scaling back as a trait a module implements; the implicit params stay withdrawn." [INST-01; section 3.2]

### 11.12 Part I §1, the constants table (row 12; lands with T466)

Replaces the sentence above the table and the table:

> The prelude constants are `pub const` items of `std::constants` ([§22](part_vii_stdlib.md#22-standard-library)),
> re-exported by the prelude. The math constants beyond `PI` are associated constants of the float types (H.2).

| Name | Type | Value | Meaning |
| --- | --- | --- | --- |
| `PI` | `f64` | `f64::PI` | π, to the nearest `f64` |
| `EULER_NUMBER` | `f64` | `f64::E` | Euler's number, to the nearest `f64` |
| `ELEMENTARY_CHARGE` | `f64` | `1.602176634e-19` | elementary charge, C (exact, SI 2019) |
| `BOLTZMANN_CONSTANT` | `f64` | `1.380649e-23` | Boltzmann constant, J/K (exact) |
| `PLANCK_CONSTANT` | `f64` | `6.62607015e-34` | Planck constant, J s (exact) |
| `SPEED_OF_LIGHT` | `f64` | `299792458.0` | speed of light in vacuum, m/s (exact) |
| `ELECTRIC_CONSTANT` | `f64` | `8.8541878128e-12` | vacuum permittivity, F/m (CODATA 2018) |
| `MAGNETIC_CONSTANT` | `f64` | `1.25663706212e-6` | vacuum permeability, H/m (CODATA 2018) |
| `CELSIUS_TO_KELVIN` | `f64` | `273.15` | the offset from degrees Celsius to kelvin (exact) |
| `AMBIENT_TEMPERATURE` | `f64` | `300.15` | 27 °C in kelvin, ngspice's default temperature: the recommended fallback, `temperature().unwrap_or(AMBIENT_TEMPERATURE)` ([§8.5](part_iii_structure.md#85-run-settings-and-extern-modules)) |
| `DEFAULT_MULTIPLICITY` | `f64` | `1.0` | ngspice's default multiplicity `m`: the recommended fallback, `multiplicity().unwrap_or(DEFAULT_MULTIPLICITY)` |
| `inf` | `f64` | `1.0 / 0.0` | positive infinity |

```rust,complete
pub const PI: f64 = f64::PI;
pub const EULER_NUMBER: f64 = f64::E;
pub const ELEMENTARY_CHARGE: f64 = 1.602176634e-19;
pub const BOLTZMANN_CONSTANT: f64 = 1.380649e-23;
pub const PLANCK_CONSTANT: f64 = 6.62607015e-34;
pub const SPEED_OF_LIGHT: f64 = 299792458.0;
pub const ELECTRIC_CONSTANT: f64 = 8.8541878128e-12;
pub const MAGNETIC_CONSTANT: f64 = 1.25663706212e-6;
pub const CELSIUS_TO_KELVIN: f64 = 273.15;
/// 27 °C in kelvin, ngspice's default temperature: the recommended fallback of `temperature()`.
pub const AMBIENT_TEMPERATURE: f64 = 300.15;
/// ngspice's default multiplicity: the recommended fallback of `multiplicity()`.
pub const DEFAULT_MULTIPLICITY: f64 = 1.0;
pub const inf: f64 = 1.0 / 0.0;
```

> `Q`, `K_B`, `EPS0` and `E` are not names of the prelude: one constant has one name. A model that writes one gets the
> unresolved-name error, and its help names `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `ELECTRIC_CONSTANT` or
> `EULER_NUMBER`. No name of this table is a name of `std::spice::constants` (§22.13 rule 5), so a model that forgot its
> `use` gets an error, never ngspice's digits by accident.

The count in the heading ("The eight constants") becomes "The constants". [NAME-14]

### 11.13 Part I §3 rule 13 and the function-class table (row 13; lands with T484)

Replaces §3 rule 13, and one cell of the table of §3.3's function classes (the `solve-reading` row, which names the
positions a solve-reading function may be called in):

> - **§3 rule 13.** A call evaluates its arguments left to right, then the body. An operand of a module is not an
>   argument in this sense: it is the placer's expression, read where the instance reads it
>   ([§8.3.1](part_iii_structure.md#83-instances-inside-expressions)).

| Class | The body… | Callable in |
| --- | --- | --- |
| solve-reading | probes (`v(a)`, `i(a, b)`) or reads the environment of the solve (`now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`) | `analog`, event expressions, reaction bodies, body `let`s, operands of instances |

The sentence of §3 rule 0 (the Part I draft) reads "reached through a function, a `let` or an operand". [CALL-07]

### 11.14 Part II §6 rule 17 (row 14; lands with T479)

Replaces §6 rule 17:

> - **§6 rule 17.** A probe reads what the simulator holds, and the simulator scales it where the instance has a
>   multiplicity (§8.5.6): the flow probe of a branch the instance owns (a potential contribution) reads the flow of one
>   copy, the unknown over `M`, and what the host reads at a port is the total. No other probe is scaled: the run's
>   multiplicity is otherwise read by the model (§8.5).

[INST-01 AC 2, AC 3]

### 11.15 Part IV §11 rules 3, 5, 13 (row 15; lands with T484)

> - **§11 rule 3** (the last sentence of the first paragraph) The check is made per instance, after operands are
>   substituted (§8.3.9).
> - **§11 rule 5** Everything is differentiated automatically with respect to every probe, through function calls,
>   operands and results. An `if` on a probe chooses between expressions, never between kinds (§11 rule 3). How smooth the
>   model is there is the author's business.
> - **§11 rule 13** `analog` reads a discrete carrier like any expression (§3.3.6): a carrier of `bool`, an integer, a
>   float or an enum is read directly, and a `Logic` through a function that returns an `f64` or a `bool`. The same holds
>   for the operands of `ddt`, `delay`, `limit` and `noise`, wherever they are placed.
>
> **Resolution** (replaces the last of the group) §11 rule 13 applies §3.3.6 to the operands of the four solver-evaluated
> core modules even when the placement is in a body `let`.

The Part IV draft's other entries that read "value input" (§14.2.1, §14.5.1, §14.6.1, §14.14.1) read "operand". [CALL-07]

### 11.16 §14 table, §14 rule 5, §14.4.6, §14.8 (row 16; lands with T484)

> - **§14, the row of the probes** | `potential`, `flow`, `v`, `i`, `temp`, `pwr` and every function of `std::carriers` over
>   them; `p.inflow()` | `fn` | probes (§6) | `analog`, events, reactions, body `let`s, operands | 14.1 |
> - **§14 rule 5** (the Part IV draft's text, "value inputs" read "operands", and one sentence added) The operands of `ddt`,
>   `delay`, `limit`, `noise`, `convolve` and `last_accepted` are `f64` expressions read by the solver, with stage at most
>   `continuous` (T1 row 20; `E0450` for `linearized`). A position takes any expression of its type and stage: `let`, `if let`,
>   `match`, loops, a call of any function and an `Option` binding are legal wherever a block is (P3.6). A `Logic` reaches one
>   through a function (§11 rule 13). `idt(e)` takes any `f64` expression of that stage and adds no unknown for
>   it (CALL-07 AC 4; the words on `ddt(e)` are withdrawn by decision A4.7, 14.14 item 2).
> - **§14.4.6** (the first sentence) This specification names one session parameter of `simparam`, `multiplicity` (§8.5.2),
>   which an `InstanceMultiplicity` `count` MAY read (§8.5.6); the other names are the host's (G.66).
> - **§14.8.1** (the Part IV draft's text, "value input" read "operand") `psd` is an operand and **MAY** read `freq()`. Any
>   expression of its type and stage is legal there: a call of a `fn`, a `let` that calls one, an `if let` that binds an
>   `Option`, and `multiplicity()` (stage `analysis`). It is lowered in the block's scope like every operand, so a noise
>   density written through a function gives the same density as the expression written inline. `name` is a `str` known at
>   elaboration (a `#[stage(const)]` parameter, T1 row 1); it only groups sources in reports.

Likewise "value input" reads "operand" in §14.5.1, §14.6.1, §14.14.1 and §14 rule 9. [CALL-07]

### 11.17 §14.1.6 and the noise rule (row 17; lands with T479)

> - **§14.1.6** A flow probe and `p.inflow()` are scaled by the simulator, not by a model, wherever an instance has a
>   multiplicity: §8.5.6 says how. Nothing in the core reads a multiplicity.
> - **§14.8.4** `psd` is a one-sided density in the squared unit of the contribution per hertz. The core scales it by the
>   instance's multiplicity (§8.5.6), and nothing else does.

The noise rule of Part VII (§22.2's `white_noise` rule stating that a model scales its noise by `m`) cites §8.5 for the
scaling in the same way: "scaled by the multiplicity of the instance (§8.5.6)". [INST-01 AC 1]

### 11.18 Part VI §21 rule 8 (row 18; lands with T479)

Replaces the sentence of §21 rule 8 that says what the settings are (`part_vi_io.md:260`):

> The settings of a run (`temperature`, `multiplicity`) are no params of any instance and are not listed with them: a
> model reads them through `temperature()` and `multiplicity()` (§8.5.2). `m` is a param where a model declares it
> (§8.5.1), and a model that implements `InstanceMultiplicity` makes the simulator apply its `count` (§8.5.6); the metadata
> lists `m` as any other param.

[INST-01; G.54]

### 11.19 Part VII §22 constants and §22.2.2 (row 19; lands with T466)

> - **§22, the sources table** (row 1) `| §1 | std::constants | constants.msl |` is unchanged; the namespace holds the
>   twelve names of 11.12.
> - **§22.2.2** replaces the body of `vt`:

```rust
/// The thermal voltage at the temperature `t`, in kelvin: a model passes the temperature it chose.
pub fn vt(t: f64) -> f64 {
    BOLTZMANN_CONSTANT * t / ELEMENTARY_CHARGE
}
```

> and rule 1 of §22.2.2 reads: "`vt(t)` is the thermal voltage at the temperature `t`, in kelvin. A model passes the
> temperature it chose, `vt(temperature().unwrap_or(AMBIENT_TEMPERATURE))` (§8.5.3). Its value does not move."

[NAME-14 AC 2]

### 11.20 §22.8, the trait `InstanceMultiplicity` (row 20; lands with T479)

Adds to §22.8.1 `std::core`, and rule 6 to the list of §22.8 (the Part VII draft replaces today's six rules by five):

```rust
/// A module whose instance stands for `count` identical copies side by side, their matching nodes joined.
pub trait InstanceMultiplicity {
    /// The number of copies: finite and positive in a run (`E0105`). It reads the module's params and `simparam`.
    fn count(self) -> f64;
}
```

> 6. `InstanceMultiplicity` is an ordinary trait of `std::core` (P1.1): a module implements it with `impl`, and the
>    simulator consults it at the instance boundary by the identity of its declaration (P1.7), as the binder consults
>    `Omittable`. `self` is the template of the module (§3.1.4). `count` is judged at stage `analysis`. §8.5.6 says what
>    the simulator does with it.

[INST-01; section 3.2]

### 11.21 §22.13 rule 5 (row 21; lands with T467)

Replaces rule 5:

> 5. **Constants.** `std::spice::constants` holds the physical constants that have ngspice-47's digits, because they differ
>    from `std::constants` in the last places and a thermal voltage computed from them is ngspice's: `CHARGE`
>    (`1.6021766208e-19`), `BOLTZMANN` (`1.38064852e-23`), `PLANCK` (`6.626070040e-34`), `VACUUM_PERMEABILITY`
>    (`4.0 * PI * 1e-7`, the formula of the pre-2019 definition), `VACUUM_PERMITTIVITY` (derived from it),
>    `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY`, `SILICON_DIOXIDE_PERMITTIVITY`, `REFERENCE_TEMPERATURE`
>    (`27.0 + CELSIUS_TO_KELVIN`), `BOLTZMANN_OVER_CHARGE` and `VT0`. Every other constant a model uses is `std`'s
>    (`PI`, `EULER_NUMBER`, `f64::SQRT_2`, `f64::LOG10_E`, `f64::LOG2_E`, `SPEED_OF_LIGHT`, `CELSIUS_TO_KELVIN`), each equal
>    bit for bit to ngspice's literal. No name is in both `std::constants` and this namespace. A model reads these and never
>    `ELEMENTARY_CHARGE` or `BOLTZMANN_CONSTANT`.

[SM-21]

### 11.22 §22.13 rules 10 and 11 (row 22; lands with T483)

> 10. **Temperature.** (unchanged) A device has the params `temp`, `dtemp` and `tnom`; `device_kelvin(temp, dtemp)` is its
>     temperature. Temperature has no trait: `temperature()` is the run's in every instance (§8.5.2).
> 11. **Multiplicity.** The effective multiplicity of a device is its `m` param, else `multiplicity()`, else
>     `DEFAULT_MULTIPLICITY` (`std::spice::multiplicity::parallel_count`, §8.5.5). A device where ngspice's rule is the
>     parallel rule (`m` devices side by side) implements `InstanceMultiplicity` with that count, and the simulator scales
>     its currents, charges and noise (§8.5.6); the model does not. A device with another rule keeps ngspice's rule as
>     written, for the reason in the table:
>
> | Device | Implements `InstanceMultiplicity` | Why |
> | --- | --- | --- |
> | `Bjt`, `Capacitor`, `SemiconductorCapacitor`, `VoltageControlledCurrentSource`, `CurrentSource`, the resistors | yes | ngspice's code is the parallel rule |
> | `Diode`, the MOSFETs | no; they keep `area * m` as written | ngspice folds `m` into the saturation current, the area and the width; the answers agree but for `gmin` and the Newton path, and rule 4 asks for ngspice's equations in ngspice's order |
> | `Inductor`, `GeometricInductor` | no | `L / m` with the mutual term unscaled is ngspice's own rule |
> | `BehavioralVoltageSource`, `BehavioralCurrentSource` and their sensing forms | no | `m` scales the expression, a voltage too, and `reciprocm` divides |
> | `CurrentControlledCurrentSource` | no | its sensing branch is its own, and the parallel rule would read one copy's share of the control |
>
> A device adopts the trait only if its parity twin at `m = 3` stays inside the `ToleranceContract`; a device that fails it
> keeps ngspice's rule by hand and the table gains its reason. [SM-22]

### 11.23 §22.13 new rule, an expression as a closure param (row 23; lands with T481)

Adds as rule 14 of §22.13 (the rules after 13 shift by none: it is the last):

> 14. **An expression is a closure param over the control ports.** A device that takes an expression takes a param of
>     closure type, `F: Fn(..) -> f64`, and calls it in its `analog` block with its own ports (§8.4). The behavioural sources
>     are `BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>(p, n, controls)`
>     and `BehavioralCurrentSource`, written `BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * v(a, b) }`;
>     `BehavioralEnvironment { time, temper, hertz }` carries what ngspice's expression reads besides the controls, as an
>     argument, because a closure may not read `now()` or `temperature()` (`E0323`). A device that reads a current owns a
>     sensing branch, a short between two ports, and is a module of its own, `SensingBehavioralVoltageSource` and
>     `SensingBehavioralCurrentSource` with `sense_p` and `sense_n` (rule 7: a port is never optional), whose closure
>     takes `[Electrical; I], [Electrical; I]` and reads `i(sp, sn)`.

[SM-19; section 9.4]

### 11.24 §22.13 new rule, a waveform as a template param (row 24; lands with T482)

Adds as rule 15 of §22.13:

> 15. **A waveform is a template param.** A thing with state and events is not a closure: the independent sources
>     `VoltageSource` and `CurrentSource` take a template param `waveform: W` with `W: Waveform + Fn() -> f64`, defaulting to
>     `no_waveform`, placed in the `analog` block. `Waveform` is a trait of `std::spice::source` with the constant
>     `GIVEN: bool`, so the source knows whether to fall back to `dc`. The waveform is written
>     `VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } }`, and a source with no waveform is
>     written `VoltageSource(a, gnd) { dc: Some(1.0) }`; `dc`, `acmag` and `acphase` are params as before.

[SM-20; section 1.5 point 6]

### 11.25 Appendix B.2.1, T1 row 20 (row 25; lands with T484)

T1's row 20 reads, in the column of its positions: "body `let`; **operand of a module with a result**; result expression; event head of `on`; the other operands of the core modules, the operand of `last_accepted`
included". The positions of Appendix B.2.1's table: the cell "in `let`s and value inputs" reads "in `let`s and operands";
the row "an instance inside an expression (every module with a result, core or not)" is unchanged; and B.2.2's headings
"`let`, value input" read "`let`, operand". No stage moves. [CALL-07; P4]

### 11.26 Appendix G, the line of G.54 (row 26; lands with T479)

Replaces the row of G.54:

| G.54 | §8.5 | Superseded (generics phase D, 2026-11-23): `m` and `dtemp` are no implicit params; the run sets a temperature and a multiplicity that `temperature()` and `multiplicity()` return. **2026-12-11, A4: the scaling returns as a trait a module implements (`InstanceMultiplicity`, §8.5.6); the implicit params stay withdrawn and the temperature stays the run's** | the design had implicit params |

[INST-01]

### 11.27 Appendix G, the new entry (row 27; lands with T484)

Adds to the table of the G entries and to the list at its head:

| G.74 | §8.1.4, §22.13 | Closed (A4, 2026-12-11): no type `Analog<T>` for a continuous value and no trait form `impl Analog<Output = T>`. A device takes an expression as a closure param over its control ports; an operator keeps operands. The `ddt` on natures is adopted by decision A4.7 (HIST-01, §14 rule 3a) | `Analog<T>` is a closure under another name, and a lifted type would need every control form lifted over it (P3); the trait form needs `impl Trait` and associated types, which MSL does not have |

[Section 1.2, 9.0]

### 11.28 Appendix H.2, the math constants (row 28; lands with T465)

Adds to H.2, after the table of methods, a table of associated constants, and one rule:

| Name | Value |
| --- | --- |
| `PI` | π |
| `TAU` | 2π |
| `E` | Euler's number |
| `SQRT_2` | √2 |
| `LN_2` | ln 2 |
| `LN_10` | ln 10 |
| `LOG2_E` | log₂ e |
| `LOG10_E` | log₁₀ e |
| `FRAC_1_SQRT_2` | 1/√2 |

> 11. The constants are associated constants of each of `f16`, `f32`, `f64` and `f128`, written `f64::PI`, and each is the
>     mathematical value correctly rounded to the width of its type, to nearest, ties to even. They join `EPSILON`,
>     `INFINITY` and the others (§1.1).

[NAME-14 AC 1]

### 11.29 Appendix H.8, the trait `InstanceMultiplicity` (row 29; lands with T479)

Adds a row to H.8's table and a sentence to its intro:

| Trait | Written as | Note |
| --- | --- | --- |
| `InstanceMultiplicity` | `impl InstanceMultiplicity for M { fn count(self) -> f64 { … } }` | the instance of `M` stands for `count` copies side by side (§8.5.6); a module opts in |

The intro's list of traits "beside `Repr` and `Resolve`, which are not listed here" gains `InstanceMultiplicity` among those
listed. [INST-01]

### 11.30 Appendix I.2, the constants (row 30; lands with T467)

I.2 is regenerated: its introduction reads "ngspice-47's physical constants … with ngspice's digits; the other constants a
model uses are `std`'s", and the table lists ten rows, no more:

| Constant | Type | Value | Meaning |
| --- | --- | --- | --- |
| `CHARGE` | `f64` | `1.6021766208e-19` | The electron charge, C (`CHARGE`). |
| `BOLTZMANN` | `f64` | `1.38064852e-23` | Boltzmann's constant, J/K (`CONSTboltz`). |
| `PLANCK` | `f64` | `6.626070040e-34` | Planck's constant, J s (`CONSTplanck`). |
| `VACUUM_PERMEABILITY` | `f64` | `4.0 * PI * 1e-7` | The permeability of vacuum, H/m (`CONSTmuZero`). |
| `VACUUM_PERMITTIVITY` | `f64` | `1.0 / (VACUUM_PERMEABILITY * SPEED_OF_LIGHT * SPEED_OF_LIGHT)` | The permittivity of vacuum, F/m (`CONSTepsZero`). |
| `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY` | `f64` | `3.9` | The relative permittivity of silicon dioxide (`CONSTepsrSiO2`). |
| `SILICON_DIOXIDE_PERMITTIVITY` | `f64` | `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY * VACUUM_PERMITTIVITY` | The permittivity of silicon dioxide, F/m (`CONSTepsSiO2`). |
| `REFERENCE_TEMPERATURE` | `f64` | `27.0 + CELSIUS_TO_KELVIN` | 27 degrees Celsius in kelvin, ngspice's default temperature (`REFTEMP`). |
| `BOLTZMANN_OVER_CHARGE` | `f64` | `BOLTZMANN / CHARGE` | Boltzmann's constant over the electron charge, V/K (`CONSTKoverQ`). |
| `VT0` | `f64` | `BOLTZMANN * REFERENCE_TEMPERATURE / CHARGE` | The thermal voltage at the reference temperature, V (`CONSTvt0`). |

`PI`, `EULER_NUMBER`, `ROOT_TWO`, `LOG10_E`, `LOG2_E`, `SPEED_OF_LIGHT` and `CELSIUS_TO_KELVIN` leave this table: each is the
`std` value, bit for bit, and the models read it from `std` (`f64::SQRT_2`, `f64::LOG10_E`, `f64::LOG2_E`). In the formulas
above, `PI`, `SPEED_OF_LIGHT` and `CELSIUS_TO_KELVIN` are the prelude's. [SM-21 AC 1, AC 2]

### 11.31 Appendix I, `std::spice::multiplicity` (row 31; lands with T483)

A new section of Appendix I, in the order of the sources, regenerated:

> **I.n `std::spice::multiplicity`** The multiplicity of a device of `std::spice` (§22.13 rule 11). Every device that
> implements `InstanceMultiplicity` computes its `count` with `parallel_count`.
>
> | Function | Meaning |
> | --- | --- |
> | `fn parallel_count(m: Option<f64>) -> f64` | The number of copies of a device: its `m` when given, else the run's `multiplicity()`, else `DEFAULT_MULTIPLICITY`. |

[SM-22]

### 11.32 Appendix I.5, the behavioural sources (row 32; lands with T481)

I.5 is regenerated; its behavioural part reads, with each module's ports and params as the source prints them:

> `pub struct BehavioralEnvironment { time: f64, temper: f64, hertz: f64 }` - what a behavioural source's expression may
> read besides its controls: the time of the solve [s], the device's temperature [°C] and the frequency of the sweep point
> [Hz] (ngspice's `time`, `temper`, `hertz`).
>
> | Module | Ports | Params |
> | --- | --- | --- |
> | `BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>` | `p`, `n`, `controls: [Electrical; V]` | `value: F` (`v=`), `tc1`, `tc2`, `reciproctc`, `m`, `reciprocm`, `temp`, `dtemp` |
> | `BehavioralCurrentSource<…>` | the same | `value: F` (`i=`), the same |
> | `SensingBehavioralVoltageSource<const V: usize, const I: usize, F: Fn([Electrical; V], [Electrical; I], [Electrical; I], BehavioralEnvironment) -> f64>` | `p`, `n`, `controls`, `sense_p: [Electrical; I]`, `sense_n: [Electrical; I]` | `value: F`, the same |
> | `SensingBehavioralCurrentSource<…>` | the same | `value: F`, the same |

[SM-19 AC 1]

### 11.33 Appendix I.5, the independent sources (row 33; lands with T482)

The same section, the independent part:

> | Module | Ports | Params |
> | --- | --- | --- |
> | `VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>` | `p`, `n` | `waveform: W = no_waveform {}` (the transient waveform: a template of `pulse`, `sine`, …), `dc`, `acmag`, `acphase` |
> | `CurrentSource<W: Waveform + Fn() -> f64 = no_waveform>` | `p`, `n` | the same |
>
> `Waveform` is a trait of this namespace with `const GIVEN: bool`; `no_waveform` has `GIVEN = false`. The paragraph "No
> module is delivered yet" leaves I.5.

[SM-20 AC 1]

### 11.34 Part II §4, rewritten (row 34; lands with T474)

The whole of §4, as it reads after the amendment. The rules keep their numbers where a rule survives, so the citations of
other parts hold (§4 rule 2, rule 4, rule 8, rule 13); rules 3, 6, 7, 9 and 10 are retired and their numbers are not reused
(rule 6's "one kind" moves into rule 1, rule 7's bound `V: Repr` into rule 1, rule 3, 9 and 10 into rules 4, 5 and the probe functions of §6).

> ## 4. Natures
>
> **A nature is a carrier type: what its carriers can do is what the type implements.**
>
> **Syntax**
>
> ```
> nature_decl    ::= attrs 'pub'? 'nature' IDENT generics? ';'
> ```
>
> A nature declaration has no body and no field. It declares a type whose carriers a module owns and connects, and which
> has no values (a `nature` is a type kind, as `struct`, `enum` and `trait` are). A nature takes trait `impl`s
> ([§3.1.9](part_i_values.md#31-impl)); the capability traits below are the ones that say what its carriers
> hold and how they combine. A nature written with a body is a parse error whose help names the `impl` that replaces each
> field.
>
> **Static semantics**
>
> The capabilities are traits of `std::core`, all text in `std`:
>
> ```rust,fragment
> pub trait Nature {}                                  // intrinsic: given by a `nature` declaration, and by nothing else
> pub trait Discrete<V: Repr>: Nature {}               // a carrier that holds a V, level by level
> pub trait Potential<Q>: Nature { const UNITS: str = ""; const ABSTOL: f64 = DEFAULT_POTENTIAL_ABSTOL; }
> pub trait Flow<Q>: Nature      { const UNITS: str = ""; const ABSTOL: f64 = DEFAULT_FLOW_ABSTOL; }
> pub trait Continuous: Nature {}
> pub trait Conservative: Continuous {}
> impl<Q, N: Potential<Q>> Continuous for N {}
> impl<Q, N: Flow<Q>> Conservative for N {}
> ```
>
> |  | discrete | discrete that implements `Resolve` | continuous, with `Flow` | continuous, no `Flow` |
> | --- | --- | --- | --- | --- |
> | declared | `nature N;` and `impl Discrete<T> for N {}` | the same and `impl Resolve<X> for N` | `nature N;`, `impl Potential<Q> for N`, `impl Flow<R> for N` | `nature N;` and `impl Potential<Q> for N` |
> | holds | a `T: Repr`, level by level | the same | a real potential and flow; complex in small-signal analyses | a real potential |
> | drivers combine | one driver | `resolve([X; N]) -> T` over all `N` drives | flows sum to zero (KCL) | one driver |
> | port direction | `in` or `out` | none | none | none |
> | computed by | the event engine | the event engine | the analog solver | the analog solver |
> | written by | `=`, `<-` | `=`, `<-` | `+>` | `+>` |
> | past | `prev()` ([§5.3](#53-history)) | the same | located events, modules with state | the same |
>
> - **§4 rule 1.** A nature is **discrete** when it implements `Discrete<V>`, and **continuous** when it implements
>   `Potential<Q>`. A continuous nature that also implements `Flow<R>` is **conservative**. **One kind:** a nature
>   implements `Discrete<V>` for one `V`, or `Potential<Q>` for one `Q`, never both and never neither, and `Flow<R>` for at
>   most one `R` and only with `Potential<Q>` (`E0201`). The type `V` **MUST** implement `Repr`
>   ([§2](part_i_values.md#2-repr)): it is the bound of `Discrete`. A discrete nature may implement `Resolve` (rule 8).
>   Discrete and continuous carriers never connect ([§6.1](#61-crossing-between-kinds)). A nature has no inheritance from
>   another.
> - **§4 rule 2.** `resolve` is a function of the drives, which it receives as an array of plain values in the order of
>   their instance paths. The result is a function of the source even when the function is not exactly associative, as a
>   floating-point sum is not. It is called with an empty array for a carrier nobody drives. High impedance, strengths,
>   wired logic and summing nets are value types and `impl Resolve` of natures that a model declares, never language
>   features and never library natures ([§22.3](part_vii_stdlib.md#223-strengths-and-ready-made-net-modules)).
> - **§4 rule 4.** Each `ABSTOL` **SHOULD** be chosen below the smallest difference that matters. A user state is best
>   normalized to order one (stdlib nature `State`, [§22.2](part_vii_stdlib.md#222-analog-functions-and-modules)).
> - **§4 rule 5.** A **quantity** is a type, by convention a unit struct: `Voltage`, `Current`, `Temperature`, `Power` of
>   `std::carriers`, or one a model declares. `UNITS` (metadata, never checked) and `ABSTOL` (the tolerance of the
>   quantity's unknowns and residuals, [§17.1](part_v_execution.md#171-convergence), and the default `etol` of crossings,
>   [§17.3](part_v_execution.md#173-locating-crossings)) are associated constants of the `impl`, with the defaults of
>   [Appendix C.2](appendix_c_implementation.md). An `ABSTOL` that is not positive is `E0204`; a constant of the wrong type is
>   the type error of any associated constant. Two crates
>   that each declare their own `Voltage` declare two quantities: a quantity is shared by importing it.
> - **§4 rule 8.** `Resolve` is the capability of taking several drives ([§3.7.13](part_i_values.md#37-traits)): *(unchanged:
>   the trait, `X`, `V` which **MUST** be the `V` of the nature's `impl Discrete<V>` (`E0203`), the pure function and the
>   example, with `pub nature AndWire;` and `impl Discrete<bool> for AndWire {}` before the `impl Resolve<bool>`.)*
> - **§4 rule 11.** The bounds a generic over a nature asks are `Nature`, `Continuous`, `Conservative`, `Potential<Q>`,
>   `Flow<Q>` and `Discrete<V>`. A module or function generic over `N: Continuous` is checked **once, in its definition**:
>   a call of `potential` on an `N` is legal there, `flow` needs `N: Conservative`, `v` needs `N: Potential<Voltage>`, and
>   `changed`, `prev`, `others` and `inflow` are the methods of their traits (P1.5). Instantiated, it is the same check for
>   every continuous nature. A probe on a nature without the capability is an unsatisfied bound, `E0187`, in a definition
>   and at a use alike.
> - **§4 rule 12.** A nature may have generic parameters with defaults: `nature Bit<T: Repr = bool>;`. `Bit` alone is
>   `Bit<bool>`.
> - **§4 rule 13.** Two discrete natures connect only when they are the same nature with the same arguments. Two
>   continuous natures are **compatible natures** when both implement `Potential<Q>` for the same type `Q`, and, if both
>   implement `Flow<R>`, for the same type `R`; two quantity types of the same spelling that are two declarations are two
>   types, and the natures do not connect. The two notions of "the same nature" are the two halves of this rule: discrete
>   natures connect by identity, continuous natures by the identity of their quantities. This is **exception** 2: a trait
>   cannot make two types equal, and no principle absorbs it, because it is a definition of which carriers connect.
>
> *(The Resolution on rules 6–10 and the Resolution on rule 11, "misuse surfaces when the generic is instantiated", are
> deleted: the rules they explain are gone.)*
>
> **Resolution.** Rule 13 adds the flow condition to rule 5. Without it, KCL at one node would sum flows of different
> quantities. A nature with `Flow` and one without connect on the potential alone; the node is then conservative
> ([§6](#6-continuous-carriers) rule 2). ([G.49](appendix_g_scope.md)). *(The Resolution on the order of drives stays as
> written.)*
>
> **Dynamic semantics.** §4 rules 14, 15 and 16 are unchanged.
>
> **Errors**
>
> | Code | Condition | Phase |
> | --- | --- | --- |
> | `E0201` | a nature that implements both `Discrete<V>` and `Potential<Q>`, neither, `Discrete` for two `V`, `Potential` for two `Q`, `Flow` for two `Q`, or `Flow` without `Potential` | elaboration |
> | [§2](part_i_values.md#2-repr) | a `V` of `Discrete<V>` that does not implement `Repr` (`E0112`) | elaboration |
> | `E0203` | an `impl Resolve<X, V>` whose `V` is not the `V` of the nature's `Discrete<V>`, one for a continuous nature, or one whose `resolve` is not a pure function with one const parameter `N: usize` and the signature `fn([X; N]) -> V` | elaboration |
> | `E0204` | an `ABSTOL` that is not positive | elaboration |
> | `E0205`, `E0206` | retired: a probe name is a declared function (§6), and a probe on a nature without the capability is an unsatisfied bound, `E0187` | |
>
> **Examples**
>
> ```rust
> pub nature Bit<T: Repr = bool>;                                          // prelude; Bit is Bit<bool>
> impl<T: Repr> Discrete<T> for Bit<T> {}
> pub nature Sda;                                                          // a model's own net (§22.3, Appendix F.4)
> impl Discrete<Driven> for Sda {}
> impl Resolve<Driven> for Sda {
>     fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) }
> }
>
> pub struct Voltage;  pub struct Current;  pub struct Temperature;  pub struct Power;
>
> pub nature Electrical;
> impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
> impl Flow<Current> for Electrical      { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
>
> pub nature Thermal;
> impl Potential<Temperature> for Thermal { const UNITS: str = "K"; const ABSTOL: f64 = 1m; }
> impl Flow<Power> for Thermal            { const UNITS: str = "W"; const ABSTOL: f64 = 1n; }
>
> pub nature VSignal;                                                      // signal-flow
> impl Potential<Voltage> for VSignal { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
> ```

This entry supersedes the Part II draft's §4 rule 11 (exception 10, `E0206`, the check per instantiation) and its §4 rule 13
("by the names of their quantities"): the draft's rule 11 is not landed by T120, and rule 11 lands here with T475 (11.35).

The **exceptions** read: 2 reworded as in rule 13 (by the identity of the quantities); 6 now lists four traits whose impls are
not MSL text, `Fn`, `RecordFields`, `Probe` and `Nature` (the engine gives no impl of `Discrete<V>` or `Conservative`; a nature's
declaration gives `Nature` alone, and what else it implements is written in `std` or by the model); 10 is deleted, and the
list reads twelve. [NAME-16; P1.4, P1.5]

### 11.35 Part II §4 rule 11, §6 probe table, rules 4 and 10, the row of `E0206` (row 35; lands with T475)

The probe table of §6 reads:

| Probe | Reads | Bound |
| --- | --- | --- |
| `potential(a, b)` | the potential of any continuous nature | `N: Continuous` |
| `flow(a, b)` | the flow of a conservative nature | `N: Conservative` |
| `v(a, b)`, `v(a)` | the voltage; `b` is an `Option`, `gnd` when left out | `N: Potential<Voltage>` |
| `i(a, b)`, `i(a)` | the current, from `a` to `b` through the module | `N: Flow<Current>` |
| `temp(a, b)` | the temperature of a thermal node | `N: Potential<Temperature>` |
| `pwr(a, b)` | the power flow | `N: Flow<Power>` |
| `p.inflow()` | flow entering the module at its port `p` (Verilog-AMS `I(<p>)`) | `N: Conservative`, a port (`E0243`) |

> - **§6 rule 4.** Every probe is a function with a bound, and no name comes from an attribute. The two generic probes are
>   `fn potential<N: Continuous>(a: N, b: N?) -> f64` and `fn flow<N: Conservative>(a: N, b: N?) -> f64`, declared
>   `extern "intrinsic"` in `std::core`; `v`, `i`, `temp` and `pwr` are one-line functions of `std::carriers` over them,
>   `fn v<N: Potential<Voltage>>(a: N, b: N?) -> f64 { potential(a, b) }`. A model declares its own probe function of any
>   name by the same form, and one function reads every nature whose quantity is the bound's `Q`: `Electrical`, `VSignal`
>   and a voltage nature the model declares.
> - **§6 rule 10.** The bound is the capability: `potential` and its functions apply to `N: Continuous` and a function
>   over `Potential<Q>`, `flow` and its functions to `N: Conservative`. `inflow()` applies to a port of a conservative
>   nature (rule 5). A probe on a carrier whose nature lacks the capability is an unsatisfied bound, `E0187`.

The row of `E0206` leaves the errors table of §6 (the code is retired, 11.34). [NAME-15; N2, N3, N7]

### 11.36 Part I §3 rule 7 and the sentence of P2.6 (row 36; lands with T478)

> - **§3 rule 7.** A parameter of a nature or bundle type is a handle ([§3.1](#31-impl)); a closure parameter likewise. A
>   function or a closure reads a carrier only through a handle.

P2.6 gains, after the sentence on the content stage of a closure:

> **A read through a parameter is not content.** A probe or a carrier read whose handle is a parameter of the closure has
> the stage of that parameter, so it is `const` in the content stage and takes the stage of the argument at each call.

So `|a: Electrical, b: Electrical| k * v(a, b)` has content stage `param` and is a legal param value, and called in `analog`
with nodes its result is `continuous`; `|x| k * v(a)`, which captures `a`, is `E0321`, and a read of `now()` or
`temperature()` stays content (`E0323`). Digital is the same sentence: `|d: Bit, en: Bit| d && en` has content stage `const`,
and a call in a `digital` block reads at `discrete`. The sentence is stated in §3.2 (closures) of the Part I draft and is
the one T478 lands. [ELAB-13; P2.6, P2.10]

### 11.37 Part IV §11, `Short<N: Continuous>` (row 37; lands with T472)

§11's description of `Short` reads: "`module Short<N: Continuous>(a: N, b: N) {}` is a branch with the potential
contribution 0 between `a` and `b`; with no contribution of its own it merges the two nodes (§11 rule 3). It takes any
continuous nature." The bound `N: Nature` in the Part IV text and its examples is replaced by `N: Continuous`. [NAME-15 AC 3]

### 11.38 Part VII §22, `std::carriers` and `State` (row 38; lands with T472)

The Sources table keeps `| §4, §11 | std::carriers | carriers.msl |`. §22 gains the listing of `std::carriers`, in full;
§22.2.1 gives `State` by capability. (The row for `potential_rate` this entry carried is withdrawn by decision A4.7, 14.14 item 1.)

```rust
// std::carriers
pub struct Voltage;  pub struct Current;  pub struct Temperature;  pub struct Power;

pub nature Bit<T: Repr = bool>;
impl<T: Repr> Discrete<T> for Bit<T> {}

pub nature Electrical;
impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
impl Flow<Current> for Electrical      { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }

pub nature Thermal;
impl Potential<Temperature> for Thermal { const UNITS: str = "K"; const ABSTOL: f64 = 1m; }
impl Flow<Power> for Thermal            { const UNITS: str = "W"; const ABSTOL: f64 = 1n; }

pub nature VSignal;
impl Potential<Voltage> for VSignal { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }

pub fn v<N: Potential<Voltage>>(a: N, b: N?) -> f64 { potential(a, b) }
pub fn i<N: Flow<Current>>(a: N, b: N?) -> f64 { flow(a, b) }
pub fn temp<N: Potential<Temperature>>(a: N, b: N?) -> f64 { potential(a, b) }
pub fn pwr<N: Flow<Power>>(a: N, b: N?) -> f64 { flow(a, b) }

pub module Short<N: Continuous>(a: N, b: N) {}
```

> A nature of the standard library has no privilege over a model's (§22 rule 3): a model declares its own natures, quantities
> and probe functions the same way.

§22.2.1 replaces the declaration of `State` (the fifth nature of `std`, in `std/analog.msl`), and its rules 1 to 4 stand as
written, `pos` and `rate` now being functions:

```rust
/// A unitless nature for states of order one.
pub nature State;
/// The quantity of a `State` node's potential, and of its flow.
pub struct Value;  pub struct Rate;
impl Potential<Value> for State { const ABSTOL: f64 = 1u; }
impl Flow<Rate> for State       { const ABSTOL: f64 = 1n; }

/// The potential probe of a `State` node.
pub fn pos<N: Potential<Value>>(a: N, b: N?) -> f64 { potential(a, b) }
/// The flow probe of a `State` node: `rate(y) +> residual` is a row (§22.2.1 rule 2).
pub fn rate<N: Flow<Rate>>(a: N, b: N?) -> f64 { flow(a, b) }
```

*Withdrawn (T486, 14.14 item 1):* the module `potential_rate`, its listing and the paragraph that ruled its name. `ddt(a, b)` of a carrier is the
derivative of a potential (HIST-01); `State` keeps `rate`. [NAME-15; section 9.5]

### 11.39 Appendix A.1, A.4 and B.1 (row 39; lands with T474)

The closed key set of the nature quantity was Part II §4 rule 9, which 11.34 deletes; T3's line "the quantity keys of a nature"
goes with it, and grammar item 9 reads "the attribute table is closed" (11.40). Appendix A and B change as follows.

- **A.1**, the keyword table: the row "contextual keywords | `potential`, `flow`, `value` | only as a field name inside a `nature`
  declaration" is deleted: a nature has no field, and `potential` and `flow` are functions of `std::core` (§6 rule 4). Rule 6
  loses the sentence "`potential` and `flow` are also the names of the generic probes".
- **A.4** rule 1: "a nature field" leaves the list of what an attribute may precede. Rule 2: "the doc comments of a quantity"
  reads "the doc comments of a quantity (its unit struct, §4 rule 5)".
- **B.3.2** (and the syntax of §4), the production (`nature_field` is deleted):

```
nature_decl    ::= attrs 'pub'? 'nature' IDENT generics? ';'
```

- **B.1.1 and B.1.2**, the counts. Rows 12 and 13 read "`potential` | function | the generic potential probe, `N: Continuous`
  | §6" and "`flow` | function | the generic flow probe, `N: Conservative` | §6"; row 14 (`value`) is retired, its number not
  reused. Rows 61 to 65 are added: `Discrete`, `Potential`, `Flow`, `Continuous`, `Conservative` | trait | the capabilities
  of a nature | §4. B.1.1: "contextual keywords" counts 4 (`analog`, `digital`; `alias`; `gnd`); "analog" counts 10 (it gains
  `potential` and `flow`); "types and traits" counts 10; the total is **64**. The Resolution's sentence "The quantity keys
  `access`, `units` and `abstol` belong to `nature` (2)" is deleted. [NAME-16 AC 1; N4]

### 11.40 `amendment/principles.md` and `design.md` (row 40; applied)

No text of its own: applied on 2026-12-11 to `design.md` and `spec.md`, and folded into `principles.md` by the commit that
records T463 (the note at its head is gone; its eleven edits stand in the statements they name). The statements read:

- **P5.4** "An operand is a connection; a result is a named value." Its content does not change.
- **P2.6** gains the sentence of 11.36; **P2.10** the sentence of 11.6.
- **P1.4**: a `nature` declaration implements `Nature` alone; `Discrete<V>` and `Conservative` are no longer engine impls.
- **P1.5**: its last sentence (the check per instantiation) is deleted.
- **T1 row 20** and **B.2.1**: "operand" (11.25).
- **The exceptions**: twelve; 10 deleted, 6 and 2 reworded (11.34).
- **The code map**: `E0324` is added (11.7); `E0205` and `E0206` are retired and `E0201` is reworded (11.34, 11.35).
- **P4.4, P4.7** (found by T464): "a value input" reads "an operand".
- **T3** loses "the quantity keys of a nature"; **grammar item 9** reads "the attribute table is closed" (11.39). The design's T3
  and its list of grammar items read the same.

### 11.41 "Operand" in every other sentence that says "value input" (row 41; lands with T484)

Found by T464. The entries above follow the tables of sections 4 and 9.6; these sentences, in `docs/` or in a phase-0 draft
that lands before T484, still say "value input". Each reads "operand" ("value inputs": "operands") with no other change,
except where a text is given. Where a phase-0 draft rewrites the sentence, this is on top of that draft.

- **Part III**: the "Terms defined here" line; the comment of §8.1's example (`// operand: may probe`); the last row of §8.2.10's
  table, "a node, a param, an operand, a `let` name" (Part III draft); §8.2.14 (Part III draft) reads "whether the module has a
  result or not and whether it takes operands or not (§8.3.3, SM-11): `let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };` names
  the instance `v1`" (the source's signature of SM-20, landed by T482 before this task); §8.2.25 "Read by another `let`, an
  operand or a result"; §8.3.16 "whatever the operands probe in the caller"; the sentence after the table of §9, "A named
  expression and an operand are not quantities"; the row `E0311` of §8.1's errors (Part III draft) "on an operand".
- **Part III §8.5.7**: "It has no operands: a value type in its port list is `E0324` (§8.1.4)." The row `E0370` loses "or with a
  value input": an extern module has no result, so `E0324` is the one code of a value type in its list. **§8.5.17**:
  "`extern "intrinsic" module name(operands) -> T {}`: its ports are operands".
- **Part II draft**, "The rows T2 states that sit in Part III's tables": "a port of a continuous nature or an operand".
- **Part IV**: §13 rule 11 and §13 rule 21 (Part IV draft) "a function, a `let` or an operand", and "after operands are
  substituted"; the rows `E0442` and `E0450` (Part IV draft); §14.1's sentence of the positions of a probe ("body `let`s and
  operands"); §14.2.3, the unit (Part IV draft), "An operand is the placer's expression"; §14.6.2 (Part IV draft); §14.14.1's
  "after operands are substituted"; §14.15.1 (Part IV draft) "`x` is an operand", "a body `let`, an operand or an `analog`
  statement".
- **Part V** §16.2 rule 1: "because an operand is evaluated where".
- **Part VII**: §22.1.7 rule 3, §22.2.8 rule 4, §22.2.10's table row of `x`, the Resolution of §22.2.12, §22.2.14 rule 6, §22.5.8
  rule 3.
- **Part VIII**: the paragraph on error codes, "(the top is an operator, whose operands no run can drive)"; §23.1 rule 1, "A top
  that is a module with a result has operands with no host source and is refused at elaboration (`E0811`); a top with no result
  has none (`E0324`)"; the row `E0811` (Part VIII draft), "The top module is a module with a result, whose operands the host
  cannot drive as a source (rule 1)".
- **Appendix B**: B.1.1's "forms" cell and B.1.2 row 55, "operands and a result on a module"; B.2.2 item 2 (Appendix B draft);
  B.3.3's shape table, "an operand | `T` is a value type, in a module with a result".
- **Appendix C** (draft): C.1.1's row "operands, results, named expressions"; the informative note, "a call, an operand or an
  instance"; C.1.2's row "`let` and operands". The *Lands in* line of the draft keeps its words: it names a row as it read.
- **Appendix D** D.4: "`td`, `tr`, `tf` are operands of type `Option<f64>`".
- **Appendix G** G.56: "every core result has a direct dependence on its operands". Entry 2 of the Appendix G draft quotes the
  titles of rows it removes and keeps them as written.
- **index.md**: row 7 of §0.5, "operands and results"; the glossary row "port, operand".
- **`docs/abi/` Annex B**, the row `port`: "a carrier, a bundle of carriers or an operand".
- **Part I §3 rule 0** is 11.13's; `principles.md` P4.4 and P4.7 are edited in place (11.40).

After this entry, `docs/spec/` and `docs/abi/` hold no "value input". [CALL-06, CALL-07]

### 11.42 The capability traits in `std::core`, and the probes in Parts IV and VII (row 42; lands with T475)

Found by T464: 11.34 and 11.35 state the traits and the bounds in Part II, and no entry carried them to the sections that declare
`std::core` and that describe the probes.

- **§22.8.1**, the traits of natures and carriers (on top of the Part VII draft's entry 12): `Nature` stays
  `pub extern "intrinsic" trait Nature {}` ("given by a `nature` declaration, and by nothing else"); `Discrete` and
  `Conservative` lose `extern "intrinsic"` and read, with `Potential`, `Flow` and `Continuous`, as the listing of 11.34 (the two
  blanket impls included).
- **§22.8.2** (the Part VII draft's declarations): `#[stage(continuous)] pub extern "intrinsic" fn potential<N: Continuous>(a: N,
  b: N?) -> f64;` and `#[stage(continuous)] pub extern "intrinsic" fn flow<N: Conservative>(a: N, b: N?) -> f64;`.
- **§22**, the index of items (Part VII draft, entry 2): the row reads "`Nature` | intrinsic trait | §22.8.1 | §4", and a row is
  added: "`Discrete`, `Potential`, `Flow`, `Continuous`, `Conservative`, `Changes`, `Shared`, `Conserved` | trait | §22.8.1 | §4,
  §5".
- **§14.1**: "`fn potential<N: Continuous>(a: N, b: Option<N>) -> f64` and `fn flow<N: Conservative>(a: N, b: Option<N>) -> f64`
  read a branch (§6). `v`, `i`, `temp`, `pwr` and a model's own probe functions are functions over them (§6 rule 4)." The
  sentence "A nature's `access` names are aliases" is deleted.
- **§11**, the target of a contribution: "a call of `potential` or `flow`, or of a probe function over them (§6 rule 4), with one
  or two node arguments", for "or an `access` alias (§6)".
- **§14**, the sentence on shadowing: "A probe function is declared like any function (§6 rule 4)", for "An `access` alias is
  declared by its nature (§4)".

[NAME-15 AC 1 to AC 3, NAME-16; N2, N3]

---

## 12. N6 reopened: a past belongs to a carrier (`ddt` on natures, and the general rule)

Added 2026-12-11. The user reopened decision N6 of section 9.9, overrode its "no", and then widened it:

7. "Cara, ddt sob nature é o que faz sentido. Pensa comigo: na definição da nossa linguagem, nature é quem carrega
   histórico. Signals carregam natures saca? Então meio que não precisa de entradas na matriz se o estado já está lá".
8. "o ddt é só derivação numérica sob histórico... Era isso que eu tinha falado que tudo é tipo e que operações são
   sob tipos".

This section designs that, as N6'. It is a recommendation, not yet decided. `spec.md`, `design.md` and `tasks.md` are
not touched by it. Nothing in it was prototyped.

### 12.0 Decision-ready summary

**The rule.** *The value of an expression has no memory. A carrier has: its past in time and its last iterate. An
operator that reads a memory is a function over a carrier, bounded by the carrier's capability.*

| # | Proposal | Recommendation | Score |
| --- | --- | --- | --- |
| H1 | `ddt`, `delay`, `convolve` and `last_accepted` take a carrier (or a branch), never an `f64`; they are functions bounded by `N: Continuous`, as `potential` and `flow` are | **Adopt, everywhere** | 87 |
| H2 | Being functions, they place nothing: a `fn` or a closure that receives a carrier may call them. The user's sentence 5 holds as written | **Adopt, everywhere** | 86 |
| H3 | A charge is a signal-flow signal with one potential contribution. Such a node is *explicit*: no unknown, no matrix row; the solver keeps its history as the state of a term, as it does today | **Adopt, everywhere** | 86 |
| H4 | The tolerance of a state is the `ABSTOL` of its nature; `ddt` loses its `abstol` argument | **Adopt** | 90 |
| H5 | `cross`, `above`, `absdelta`, `last_crossing` (they compare two successive solutions) and `limit` (it reads the last Newton iterate) take a carrier too | **Adopt, so the rule has no exception. Question Q1** | 80 |
| H6 | `idt`, `idtmod`, `slew`, `transition`, `laplace_*`, `zi_*` keep their operands: each already holds its state in a signal of its own, and reads its operand only now | **Keep** | 88 |
| H7 | The digital side already obeys the rule (`changed`, `prev`, `rise`, `fall` are methods of the carrier); no change | **Keep** | 90 |
| H8 | No trait `History`: every continuous carrier has a past, so the bound is `Continuous`; every discrete one has `prev` | **No new trait** | 88 |
| H9 | Decision 4 of section 8 (a module with a result takes operands) **stands**; the distinction placed against called does not vanish, and `E0324` keeps its sentence | **Keep** | 88 |
| H10 | `ddt(q)` read in a reaction body | **Allow. Question Q2** | 78 |
| H11 | Placement: A4, a new sub-phase 7d; phase 2c (`last_accepted`) proceeds as written and is re-pinned | **7d** | 85 |
| E1 | Quantities with dimension (`v(a) * i(b)` of type `Power`) | **Not in spec-closure** | 90 |
| E2 | `+>` as a trait on branch kinds | **Keep the statement** | 86 |
| E3 | A noise source as a value of its own type, contributed | **Not now; a candidate for A5** | 85 |

**My earlier "no" rested on a wrong cost.** Form A of section 9.5 gave each charge a matrix unknown. A `ddt` is a
contribution *term* with the operator `TIME_DERIVATIVE`, whose history and truncation test the analog solver
already keeps (ABI §6: "differentiates the value in time, keeps its history, and tests truncation against
`state_tolerance`"). It is ngspice's state vector. A charge held by a signal needs no row.

**What it buys.** The core's intrinsic modules with a result go from 8 to 2 (`at`, `noise`). Each of the six that
leave was a hidden anonymous instance with a path, refused in a `fn` and a closure (`E0350`); as functions over a
carrier they are legal there. The analog side then reads as the digital side already does. **None of the twelve
exceptions dies and none is added.**

**What it costs.** A migration larger than the one of natures: about 830 call sites in the repository, of which
about 620 take an expression today and gain a signal and a contribution each (12.9). `std::spice` on `main` has 4
`ddt` sites; the semiconductor charges are not written yet.

**Q1 (H5, 80).** Do `cross` and `limit` follow the rule? *Recommended: yes.* Otherwise the rule reads "a value has
no past, except for `cross`; no last iterate, except for `limit`". The cost is about 335 of the 620 sites.
`on cross(v(inp) - v(inn))` becomes `on cross(inp, inn)`; a threshold becomes a named signal. The alternative is H1
to H4 alone, with `cross` and `limit` listed as the two operators that keep a value.

**Q2 (H10, 78).** May a reaction read `ddt(q)`? *Recommended: yes*, with one task that adds a read of a term's
rate to the ABI if a reaction cannot reach it today. The alternative is to refuse the four in a reaction body,
which needs a rule T1 does not have.

### 12.1 What exists today

- `ddt` is `extern "intrinsic" module ddt(x: f64, abstol: Option<f64>) -> f64` (`std/core.msl`). Each call is a
  placement: an anonymous instance that owns one history. It may not stand in a `fn` or a closure (`E0350`).
  `delay`, `convolve`, `limit`, `cross` and `last_accepted` (SM-18) are intrinsic modules of the same kind.
- `idt` is not intrinsic. It is MSL: `signal y: S; flow(y) +> ddt(potential(y)) - x;` with `S = State`
  (`std/analog.msl`). Its state is already a signal, and that signal is a real unknown with a row. `slew`,
  `laplace_nd` and `zi_nd` are written the same way over `signal y: State`.
- `State` has a potential (`pos`) and a flow (`rate`): a node with a row. `VSignal` has a potential only: a
  **signal-flow** nature. A signal-flow node has exactly one potential driver (§6 rule 2, `E0242`, `E0413`) and is
  today an unknown with the row "potential = driver".
- On the digital side `changed()` and `prev()` are methods of the carrier (kept S13 of `std/lib.msl`), and `rise()`
  and `fall()` are written over them in `impl Bit`. A discrete *expression* has neither.
- In the ABI a time derivative is a term, not an unknown; so are a delay and a convolution (ABI §6, the table of
  `term_operator`). A crossing and a limit have tables of their own.

### 12.2 The model

**H1, H2. Functions over a carrier.** In `std::core`, beside `potential` and `flow`:

```rust
/// The time derivative of the potential of the branch from `a` to `b`, `b` left out the reference.
pub extern "intrinsic" fn ddt<N: Continuous>(a: N, b: N?) -> f64;
/// That potential as it was `td` ago.
pub extern "intrinsic" fn delay<N: Continuous>(a: N, td: f64, max: f64?) -> f64;
/// That potential at the last accepted time point.
pub extern "intrinsic" fn last_accepted<N: Continuous>(a: N) -> f64?;
/// That potential convolved with a kernel over its accepted history (the other parameters as today).
pub extern "intrinsic" fn convolve<N: Continuous, K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(a: N, …) -> f64;
```

- They read; they place nothing. Their stage is `continuous`, like a probe's, so T1 admits them where it admits a
  probe. `|[a], _| 1n * ddt(a)` is a legal `value:` of a behavioural source: ngspice's `ddt()` in a `B` source.
- The state belongs to the node, not to a call site. Two `ddt(q)` in one module read one history. There is no
  `ddt#[k]` instance and no path for one.
- `ddt(2.0 * v(a))` is refused: an `f64` does not satisfy `N: Continuous`. The code is `E0187`, the code of every
  unsatisfied bound. No new code.
- The form is a function, not a method `q.ddt()`: a branch has two carriers, and the probes it stands beside are
  functions (N2). One spelling for the analog side.
- H4: `state_tolerance` is the `ABSTOL` of the node's `Potential<Q>` impl. The nine sites that pass `abstol` today
  move the number to a nature.
- H8: no trait `History`. A trait with the same implementors as `Continuous` would be a second name for it.

**H3. A charge is a signal.** `std::analog` gains three signal-flow natures and their probes:

```rust
pub struct Coulomb;  pub struct Weber;
pub nature Charge;   impl Potential<Coulomb> for Charge { const UNITS: str = "C";  const ABSTOL: f64 = 1e-14; }
pub nature Flux;     impl Potential<Weber> for Flux     { const UNITS: str = "Wb"; const ABSTOL: f64 = 1e-14; }
pub nature Tracked;  impl Potential<Value> for Tracked  { const ABSTOL: f64 = 1e-6; }   // any value kept over time
pub fn charge<N: Potential<Coulomb>>(a: N, b: N?) -> f64 { potential(a, b) }
pub fn flux<N: Potential<Weber>>(a: N, b: N?) -> f64 { potential(a, b) }
```

A model declares the signal, contributes its value once, and reads its derivative. None of that is a new form:
the signal, the potential contribution to a signal-flow node and the one-driver rule are §5, §11 and §6 rule 2.
A `let` names a value at an instant; a `signal` names a value over time.

**The explicit node.** One rule is added, in §6 beside rule 2:

> A signal-flow node whose potential contribution does not depend on the node's own potential within the solve
> (§8.3.5) is **explicit**: its potential is that expression. The solver holds no unknown for an explicit node that
> only its own module reads. `ddt`, `delay`, `last_accepted` and `convolve` of it read the history the solver keeps
> for it.

This is the rule that makes the user's sentence 7 true. The dependence test is the one `E0353` already uses;
`last_accepted(q)` does not depend on `q` within the solve, so a charge defined from its own last value is
explicit. A node that reads itself keeps its unknown, as today. An explicit node connected to a port of an
instance compiled apart gets an unknown from the plan; the meaning is the same and the choice is the plan's, as
fusion is (CALL-03 AC 2).

### 12.3 Each operator under the rule

| Operator | Memory it reads | Fits | New form | The operand becomes |
| --- | --- | --- | --- | --- |
| `ddt` | the time history of its value | yes | `ddt(a, b?)`, a function, `N: Continuous` | a carrier or a branch; an expression is first a signal |
| `delay` (Verilog-A's `absdelay`; MSL has the one name) | the same | yes | `delay(a, td, max?)` | the same; `td` and `max` stay values |
| `convolve` | the same | yes | `convolve(a, …)` | the same |
| `last_accepted` (SM-18) | the last accepted point | yes | `last_accepted(a) -> f64?`, a function. Not a method, for one spelling | a carrier; the Meyer form needs a signal for the previous capacitance |
| `cross`, `above`, `absdelta` | the previous solution | yes (H5, Q1) | `cross(a, b?, ttol?, etol?) -> Event`; `above`, `absdelta` the same | a carrier or a branch. It is the analog `rise()`: an event made from a carrier's past, as `clk.rise()` is |
| `last_crossing` | the time of the last crossing | yes, through `cross` | `last_crossing(a, b?)`; stays a module, it owns a `Bit<f64>` | a carrier |
| `limit` | the last Newton iterate | yes, under "memory" (H5, Q1) | `limit(a, b?, f, seed?)`, a function | a carrier or a branch; `type * v(b, e)` becomes a signal `vbe` |
| `idt`, `idtmod` | none of its operand; the past of its own `y` | already a signal inside | unchanged at the call site; inside, `ddt(y)` for `ddt(potential(y))` | stays a value, with `ic` and `reset`; windup is in the operand |
| `slew` | `ddt` of its operand | inside | unchanged at the call site; inside it binds the operand to an explicit `signal xin: Tracked` | stays a value |
| `transition` | the events of `in x: Bit<f64>` | already a carrier | unchanged | already a discrete carrier |
| `laplace_*`, `zi_*` | the past of their own signals, and `delay` of them | already signals inside | unchanged | stays a value |
| `prev`, `changed`, `rise`, `fall` (the edges) | the previous value of a discrete carrier | already methods of the carrier | unchanged (H7) | already a carrier |
| `noise`, `at`, `init` | none | not concerned | unchanged | |

H6 in one sentence: a module that needs the past of an operand makes it a signal of its own, so the history is
the instance's by ownership of the signal, and CALL-07 AC 3 needs no rule of its own.

H7: S13 keeps `changed`, `prev`, `others` and `inflow` as built-in names because they also apply to a param and to
a node port. Moving `prev` and `changed` to `Discrete<V>` would leave S13 with the same sentence for the rest, so
it is not proposed.

### 12.4 The forms, written out

**Linear capacitor.**

```rust
pub module Capacitor(p: Electrical, n: Electrical) { capacitance: f64; signal q: Charge; }
analog for Capacitor {
    charge(q) +> capacitance * v(p, n);
    i(p, n) +> ddt(q);
}
```

`q` is explicit: no unknown. The lowered term is `TIME_DERIVATIVE` of `capacitance * v(p, n)`, the term today's
`ddt(capacitance * v(p, n))` lowers to. `capacitance * ddt(p, n)` is legal too, but it differentiates `v` and then
multiplies, which is not ngspice's order, so `std::spice` writes the charge.

**Inductor.** `signal phi: Flux; flux(phi) +> inductance * i(p, n); v(p, n) +> ddt(phi);`. The unknown is the
flow of the potential branch, as today; `phi` is explicit.

**Nonlinear junction charge.**

```rust
signal qj: Charge;
charge(qj) +> junction_charge(v(ai, k), cj0, vj, m, fc) + tt * current;
i(ai, k) +> current + ddt(qj);
```

One signal, no unknown; the Jacobian entry is `∂qj/∂v` from the expression, by the one evaluator.

**Meyer** (SM-18 AC 8), per terminal pair:

```rust
signal qgs: Charge;  signal cgs: Tracked;
potential(cgs) +> meyer_cgs(vgs, vgd, von, vdsat);
charge(qgs) +> match last_accepted(qgs) {
    None => potential(cgs) * v(g, s),
    Some(q0) => q0 + (v(g, s) - last_accepted(g, s).unwrap_or(v(g, s)))
                   * (potential(cgs) + last_accepted(cgs).unwrap_or(potential(cgs))) / 2.0,
};
i(g, s) +> ddt(qgs);
```

Both signals are explicit. Six signals for the three pairs, no unknown; each is a thing the host can name, as
ngspice's `@m1[cgs]` is. (`last_accepted(g, s)` of a branch is written here; the write-out settles whether
`last_accepted` takes the optional second carrier as `ddt` does. It should.)

**`idt` with windup.** Unchanged: `let xi = idt(ki * v(e) + kt * windup(kp * v(e) + xi, lo, hi));`. `y` reads
itself through its row, so it keeps its unknown, as today.

**`ddt` inside a B-source.** `BehavioralVoltageSource(y, gnd, [a]) { value: |[a], _| 1n * ddt(a) }`. Legal by H2;
no module is placed.

**A comparator** (Q1). `on cross(inp, inn) { out <- true; }` for `on cross(v(inp) - v(inn))`; with a threshold,
`signal over: Tracked; potential(over) +> v(inp) - threshold;` and `on cross(over)`.

**A junction limit** (Q1). `signal vbe: Tracked; potential(vbe) +> polarity * v(b, e); let vl = limit(vbe, pnjlim);`.
ngspice keeps the same `vbe` in its state vector.

### 12.5 Mechanics

- **Elaboration.** The only new work below the checker: find the explicit nodes of a body; substitute the defining
  expression where the node's potential is read; lower `ddt(q)` to the `TIME_DERIVATIVE` term of that expression
  with its partials, and `cross(q)` and `limit(q, f)` to today's crossing and limit rows of it. One history per
  node, shared by its readers.
- **IR, plan, ABI, solvers.** No change: the IR's term kinds and the ABI's
  `term_operator::{TIME_DERIVATIVE, DELAY, CONVOLUTION}` (ABI §6) are what these lower to today. Acceptance appends
  to the history, a rejected step restores it; the truncation test and the TR-BDF2 companion are the solver's and
  do not move. `last_accepted` keeps the term kind of D-19.
- **Parity.** The IR of a model in the new form must equal, term for term, the IR of the same model written
  `ddt(expr)` today. A test holds that (HIST-02 AC 3). Given it, no ngspice number can move.
- **The host.** An explicit node is read like a named `let` (SM-03): its value at the accepted solution.
- **A reaction that reads `ddt(q)` (Q2).** A probe in a reaction reads the solution at the instant of the event;
  the rate of a term is not in the solution vector. I did not verify whether a reaction can reach a value the
  `analog` block computed. If not, the ABI needs a read of a term's rate at the accepted point.

### 12.6 What it does to decision 4

Decision 4 of section 8: "A module with a result keeps operands, typed as a function's parameters are; the line is
placed against called, not a type."

- It **stands**. The 123 declarations with a result do not reduce to pure functions plus devices. `idt`, `slew`,
  `transition`, `laplace_*`, `zi_*`, `white_noise` and every user module of the kind are devices that are
  *called*: each places signals of its own and gives a read of one. Taking the call form away would turn
  `idt(x)` into a placed integrator with a closure for `x`, which is worse at every one of its 52 call sites.
- What changes is which declarations are in the class. The core's intrinsic modules with a result go from 8
  (`cross`, `at`, `ddt`, `delay`, `limit`, `noise`, `convolve`, `last_accepted`) to 2 (`at`, `noise`); 4 if Q1 is
  answered no. `last_crossing`, `above` and `absdelta` change their first parameter to a carrier.
- An **operand** gets simpler: it is a value read now. No operand has a past, so T1's row for "the other inputs of
  the core modules" loses the cases that existed for `ddt`, `delay` and `cross`, and CALL-07 AC 3 follows from who
  owns the signal.
- `E0324` keeps its sentence and its two replacements (a param; a result). M1 and M3 keep theirs.

### 12.7 What dies, what is added, requirements

Dies: six intrinsic modules with a value operand (four if Q1 is no) and the anonymous instance and path of each
call; `E0350` for them in a `fn` or a closure; `ddt`'s `abstol` argument; the helper `rate` / `potential_rate` of
section 9.5 (`ddt(a, b)` is it); CALL-07 AC 4 as written; the design's "flattening of a contribution to find
`ddt`". Added: one statement (the rule of 12.0), the explicit-node rule, three natures and two probes in `std`.
Exceptions: twelve before, twelve after; exception 8 (`delay` with no `max`) is unchanged.

**HIST-01. A value has no memory.**
1. The system SHALL declare `ddt`, `delay`, `last_accepted`, `convolve`, `cross` and `limit` in `std::core` as functions whose first parameters are carriers of a nature `N: Continuous`.
2. IF one of them is called with an `f64` expression in the place of the carrier THEN the system SHALL report `E0187`.
3. WHEN a `fn` or a closure that receives a carrier calls `ddt` on it and is called in an `analog` block THEN the system SHALL check, elaborate and run it, and SHALL NOT report `E0350`.
4. WHEN two reads of `ddt(q)` stand in one module THEN they SHALL read one history.
5. The truncation test of a `ddt` SHALL use the `ABSTOL` of the potential of the node's nature.

**HIST-02. An explicit node has no unknown.**
1. WHEN a signal-flow node has one potential contribution that does not depend on the node's own potential within the solve, and only its module reads it THEN the system SHALL hold no unknown for it.
2. WHEN such a node is defined from `last_accepted` of itself THEN the system SHALL accept it as explicit.
3. WHEN a module is written with a signal and `ddt`, `cross` or `limit` of it THEN its IR SHALL equal, term for term, the IR of the module written over the expression on `main`, for the capacitor, the inductor, a nonlinear junction charge, a comparator and a limited junction.
4. WHEN the host names an explicit node THEN it SHALL read its value at the accepted solution.
5. WHEN a reaction reads `ddt(q)` THEN it SHALL read the derivative at the instant its event fired.

Amended: SM-18 AC 1, 5, 7 and 8 (`last_accepted` takes a carrier; AC 7's `E0350` goes), CALL-07 AC 3 and AC 4,
SM-19 (a closure may call `ddt`), ELAB-13 AC 3, NAME-15 (the probes gain `charge`, `flux`), T1's row of the core
modules' inputs, D3 (`d3-cross-tolerances.md`: the tolerances stay arguments of `cross`).

### 12.8 Three further ideas, briefly

**E1. Quantities with dimension.** With N1, `Voltage` and `Current` are unit structs, so `v(a)` could give a
`Quantity<Voltage>` and `v(a) * i(b)` a `Power`. The product's type needs either associated types on `Mul` (MSL
has none, `E0903`) or a quantity type with exponents as const parameters and arithmetic on them in a return type.
Then every literal, param, model equation and `exp(v / vt)` in `std`, `std::spice`, the Book and the tests carries
a dimension: thousands of lines, and a new diagnostic family. It removes no exception of the list. It is a
feature of its own, with its own spec. **Not in spec-closure** (90).

**E2. `+>` as a trait on branch kinds.** After N2 the target of a contribution is already checked by a bound: the
probe named on the left exists only for a nature with that capability. What stays special is that `+>` is a
statement whose left side is a probe call. Making it a trait needs a *place* type for a branch that also reads as
an `f64`, which is a concept added to remove none; the 2 093 `+>` sites would not change spelling. Rust keeps
assignment a statement for the same reason. **Keep the statement** (86).

**E3. Noise as a contributed value.** Today `noise(psd)` is an `f64` that is zero outside a noise sweep. A type
`Noise` contributed to a branch (`i(a, b) +> Noise::white(psd)`) would say what it is, and `noise` would stop
being an intrinsic module, leaving `at` alone. It needs the right side of `+>` to take a second type, which is E2's
machinery or a second statement rule, and it touches 112 sites and InstanceMultiplicity's noise scaling (INST-01).
It is elegant but it is not a closure of anything refused or contradictory today. **Not now; record it as the
first candidate of A5** (85 for not now).

### 12.9 Impact on the tasks

Call sites, counted on `sc-0e` (regular expressions; approximate):

| | all | take a bare probe today | take an expression | in `std` | in the Book |
| --- | --- | --- | --- | --- | --- |
| `ddt(` | 285 | 43 | 242 | 7 (11 on `main`, 4 in `std::spice`) | 32 |
| `delay(` | 80 | | most | 3 | 3 |
| `convolve(` | 41 | | most | 0 | 9 |
| `cross(`, `above(` (Q1) | 277 | 38 | 239 | 16 | 34 |
| `limit(` (Q1) | 144 | 49 | 95 | 1 | 2 |
| `idt(` (unchanged) | 52 | | | | |

A bare-probe site loses the probe (`ddt(v(a))` becomes `ddt(a)`). An expression site becomes a signal, a
contribution and a read. Compatibility rows: an expression operand of these six is accepted today and refused
after (`E0187`); `ddt` over a carrier in a closure or a `fn` is refused today and legal after.

New tasks, as sub-phase **7d, "A past belongs to a carrier"**, after 7c and before phase 8:

| Task | Lane | What | Requirement |
| --- | --- | --- | --- |
| N6'-1, N6'-2 | text, review | This section written out as the sections will read (§6, §13, §14.5 to §14.7, §14.9, §14.14, §18, §22.2, B.2.1, Appendix C), then reviewed | TEXT-01 |
| N6'-3 | `std` | `core.msl`: the six functions; `analog.msl`: `Charge`, `Flux`, `Tracked`, `charge`, `flux`; `idt`, `slew`, `laplace_*`, `zi_*`, `above`, `absdelta`, `last_crossing` on the new form | HIST-01 AC 1 |
| N6'-4 | checker | The six typed as functions over `N: Continuous`; an `f64` is `E0187`; legal in a `fn` and a closure | HIST-01 AC 2, 3 |
| N6'-5 | elaboration (Opus) | Explicit nodes: the test, the substitution, one history per node | HIST-02 AC 1, 2; HIST-01 AC 4 |
| N6'-6 | elaboration | The lowering to today's terms, crossings and limits; `state_tolerance` from `ABSTOL`; the IR-equality test | HIST-02 AC 3; HIST-01 AC 5 |
| N6'-7 | `piperine-api` | An explicit node read by the host | HIST-02 AC 4 |
| N6'-8 | elaboration; ABI and analog solver if needed (Opus) | `ddt` read in a reaction | HIST-02 AC 5 |
| N6'-9 | `std::spice` | Capacitor and inductor as charge and flux; every junction limit over a signal; the twins must not move | HIST-02 AC 3 |
| N6'-10, N6'-11, N6'-12 | tests and ledgers | The migration outside `std`: the crates' tests and fixtures; `tests/` and `examples/`; `docs/spec` and `docs/pom` | COMPAT-01 |
| N6'-13 | the Book | The Book's sites (about 80), under the review gate | TEXT-03 |

Fourteen tasks; ten if Q1 is answered no, with N6'-10 to N6'-12 about half the size.

Amended: T95 to T107 (phase 2c, `last_accepted`) proceed as written with a value operand and are marked
**Rework**; N6'-3 changes the declaration and N6'-9 re-pins the Meyer fixture. T313 loses CALL-07 AC 4. T472 loses
the helper `rate`. T481 gains the `ddt` closure case. T485 (the Book) is read with N6'-13. T463 and T464 gain this
section. Removed: none. Phases 0a to 0d, lane X and phases 4 to 6 are not touched.

`spice-models`: its semiconductor charges are not written yet. If 7d lands first they are written once, in the
new form: three lines per charge. If they are written first, each family's task rewrites them once: the BJT has
five charges, MOS1 with Meyer six signals. The 6 `limit(` sites of `std::spice` on `main` are rewritten by N6'-9
if Q1 is answered yes.

Parity risk: low. HIST-02 AC 3 holds the IR equal before any twin runs. The new risk is the substitution pass of
N6'-5, which is why it is an Opus task with the IR test as its gate.

### 12.10 Confidence

| # | Decision | Score | Basis |
| --- | --- | --- | --- |
| 37 | H1: the four time-history readers take a carrier | 87 | The ABI's terms already hold the history; the digital side has the same rule |
| 38 | H2: functions, callable in a `fn` and a closure | 86 | The state is the node's, so no instance is needed |
| 39 | H3: the explicit node | 86 | Written for seven forms; the dependence test exists (§8.3.5) |
| 40 | H4: tolerance from the nature | 90 | One field, filled from one constant; nine sites pass `abstol` |
| 41 | H5: `cross` and `limit` too | 80 | Consistent, but 335 sites gain a signal. **Q1** |
| 42 | H6: `idt`, `slew`, `transition`, the filters keep operands | 88 | Each was read in `std/analog.msl`: its state is a signal of its own |
| 43 | H7, H8: the digital side unchanged; no trait `History` | 88 | `values.msl`, kept S13 |
| 44 | H9: decision 4 stands | 88 | 12.6 |
| 45 | H10: `ddt` in a reaction | 78 | Mechanism not verified. **Q2** |
| 46 | H11: sub-phase 7d; phase 2c as written | 85 | 2c is in flight; closures need the evaluator of phase 6 |
| 47 | E1, E2, E3: not in A4 | 85 to 90 | 12.8 |

Not verified: that an explicit node needs no ABI change (read from ABI §6 and Annex D, not run); that the
crossing and limit tables accept the substituted expression unchanged; the split between bare probes and
expressions; the exact signatures where an optional second carrier precedes other parameters.

### 12.11 Decided

Decided 2026-12-11 by the orchestrator under the user's delegation, on the criteria of elegance, fewer exceptions
and applying the rule everywhere.

- **H1 to H4 and H6 to H11 are adopted as recommended.** The user's sentence 5 ("não pode usar ddt no f64 mas pode em
  natures") is adopted as written. This reverses the "no" of N6 in section 9.9 and the row A4.7 as spec.md first
  recorded it.
- **Q1: yes.** `cross`, `above`, `absdelta`, `last_crossing` and `limit` follow the rule, so it carries no named
  exception.
- **Q2: yes.** A reaction may read `ddt(q)`. One task, on Opus, verifies the mechanism and, if the read is missing,
  adds a read of a term's rate to ABI §6 and Annex C.
- **E1 to E3 as recommended:** quantities with a dimension are not in spec-closure; `+>` stays a statement; noise as
  a contributed value is not adopted now and is the first candidate of a later amendment.

---

## 13. Section 12 applied: the ids in spec.md and tasks.md

Applied on 2026-12-11 to `spec.md`, `design.md`, `tasks.md`, `compat/draft-receivers.md`, `compat_ledger.tsv` and the
proof allowances. Where this section and section 12 differ, this section and the three documents win.

| Section 12 | Applied as |
| --- | --- |
| The rule; H1, H2, H4, H5 | HIST-01 (six criteria, C438 to C443); decision A4.7 of spec.md, which replaces the first text of that row |
| H3, H10, the natures of `std::analog` | HIST-02 (six criteria, C444 to C449) |
| `ddt` inside a B-source | SM-19 AC 5 (C450) |
| "Amended: SM-18 AC 1, 5, 7, 8" | Reworded in place; C33 and C39 move from T97 and T105 to T497; C37 and C40 stay with T103 and T106, marked Rework |
| "CALL-07 AC 3 and AC 4" | Kept as two criteria, restated: AC 3 by ownership of the signal, AC 4 for `idt` and for `ddt(p, n)`; C431 moves from T313 to T497 |
| The helper `rate` / `potential_rate` | Withdrawn from T472, from design.md and from the receivers table; T486 strikes it from entry 11.38 |
| N6'-1, N6'-2 | T486, T487, in sub-phase 0e. T463 and T464 had closed, so they are not amended |
| N6'-5, N6'-6 (first half) | T488 (Opus) |
| N6'-7 | T489 |
| N6'-3 (the natures, the bodies of `std`) | T490 |
| N6'-9 | T491 |
| N6'-10 to N6'-12 | T492, T493, T494 |
| N6'-13 | T495 (the listings, in 7d); T485 keeps the prose, in 11b |
| N6'-8, the ABI half | T496 (Opus) |
| N6'-3, N6'-4, N6'-6 (the declarations, the checker, the lowering) | T497 (Opus) for `ddt`, `delay`, `convolve`, `last_accepted`; T498 (Opus) for `cross`, `above`, `absdelta`, `last_crossing`, `limit` (Q1) |
| N6'-8, from source | T499 (Opus) |
| The Meyer cell and the B-source `ddt`, in the final form | T500 |
| The close of the sub-phase | T501; T328 (phase 8) and T485 (the Book) wait for it |

What the application found and section 12 did not say:

1. **Two steps per site, not one.** A module `ddt(x: f64)` and a function `ddt(a: N)` cannot be declared together, so
   the declarations change in one commit per family (T497, T498). To keep those commits mechanical, T490 to T495
   first rewrite every expression site over a signal read through its probe (`ddt(charge(q))`), which is legal
   before and after the explicit-node rule; the two commits then drop the probe.
2. **CORE-05 AC 1 gets simpler.** The default `etol` of `cross` was "the `abstol` of the quantity of the probes `e`
   reads when they are all of one quantity, else the session default" (CD-104, the user's answer (a) to question 25).
   With a carrier for operand the quantity is one by construction, so the criterion reads "the `ABSTOL` of the
   nature of `a`" and the second half has no program. This restates an answer of the user and is for their review.
3. **Criteria of phases 1 to 7c are not reworded** where they say "the input of a `ddt`" or write an operator over
   an expression: their tasks land before 7d, in the form the language then has. spec.md states the reading under
   A4.7, and tasks.md repeats it. Seven examples that would be false at the end were changed to `idt`: POS-03 AC 1 and
   its compatibility row, the compatibility row of a `fn` that places a module, CALL-01 AC 3 and AC 4, EVAL-06 AC 2,
   ELAB-13 AC 3.
4. **`cross` in a `fn` or a reaction body.** As a function it places nothing, so `E0350` no longer names it. HIST-01
   AC 6 says it gets the code an edge of a discrete carrier (`a.rise()`) gets in the same position; T486 names that
   code and T487 checks it against T1.
5. **Phase 2c runs as written.** `last_accepted` is declared over a value there, because `N: Continuous` is written
   in phase 4. Five of its thirteen tasks are marked Rework (T97, T101, T103, T105, T106); the other eight are final.
6. T486 writes its text as **section 14** of this draft.

---

## 14. Decision A4.7 as the sections will read it

Written by T486 (phase 0e), for T487 to review. It writes out section 12 (decision A4.7, "a value has no memory; a carrier
has"; the application of section 13). One entry per row of the A4.7 table of `compat/draft-receivers.md`, in its order:
`14.n` is row *n*, 13 rows, and each opens with the row's **Lands in** (the receiving task) and the sections it changes. An
entry gives the sentence, table row, declaration or error row as `docs/spec/` will read it; "replaces" names what goes. Where a
phase-0 draft or an entry of section 11 already rewrites the sentence, the entry says "on top of" it and gives the final text.
Nothing here is in `docs/`. Citations: `[HIST-01 AC 1]` is a requirement of `spec.md`.

**The rule, as Part II §5.3 and Part IV §14 will state it once:** *the value of an expression has no memory; a carrier has:
its past in time and its last iterate. An operator that reads a memory is a function over a carrier, bounded by the
carrier's capability.*

**The signatures** (the point section 12.10 left unverified, settled here). Every one of the six functions of `std::core` takes
the carrier `a: N` with `N: Continuous` first, and an optional second carrier `b: N?` for a branch, as `potential(a, b)` does;
`b` left out is `gnd` (§6 rule 1). Where `b` stands depends on what follows it, by §3.2.7 (an optional parameter followed by a
required one is passed positionally) and §3.2.8 (an `H?` of a reference has no expression: `None` written for it is `E0180`,
exception 1) alone, with no rule of its own. Together they say that a `b` with a required parameter after it could never be left
out, so:

- where every parameter after `b` is optional, `b` is second and is passed positionally, as the probes do: `ddt(a, b)`,
  `last_accepted(a, b)`, `cross(a, b, ttol, etol)`; with one carrier the later optional ones are passed by name (§3.2.4),
  `cross(over, ttol: 1p)`, because a positional value after `a` binds `b` (a tolerance there is `E0180`);
- where a required parameter would follow it, `b` is the **last** parameter, optional, and is passed by name (§3.2.4):
  `delay(a, td, max, b)`, `limit(a, f, seed, b)`, `convolve(a, .., abstol, b)`, written `delay(a, td, b: n)`, `limit(vbe, f, b:
  e)`. One carrier is the common case and reads without a name: `limit(vbe, pnjlim)`.

The three modules of `std::analog` that read a crossing (`above`, `absdelta`, `last_crossing`) take **one** carrier and no `b`: a
carrier port is never optional (§8.1.8; exception 1), and HIST-01 AC 6 declares them "over one" carrier. A branch or any other
quantity reaches them as a signal first (§13 rule 12): `signal d: Tracked; potential(d) +> v(p, n);` and `above(d)`. The six of
`std::core` are declared in 14.5 and 14.9, and `above`, `absdelta`, `last_crossing` in 14.9. (T487, findings 1 and 2.)

### 14.1 Part II §6 rule 2, the new rule 19, and Appendix C (row 1; lands with T488)

§6 rule 2 reads (replaces the rule, which ends with `E0242`):

> - **§6 rule 2.** A **signal-flow node** is a node no nature of which implements `Flow<Q>` (§4). It has exactly one potential driver,
>   checked at elaboration. A signal-flow node whose driver does not read the node is **explicit** (rule 19).

§6 gains rule 19, after rule 18, in the static semantics:

> - **§6 rule 19.** A signal-flow node whose one potential contribution does not depend on the node's own potential within
>   the solve ([§8.3.5](part_iii_structure.md#83-instances-in-expressions)) is **explicit**: its potential is that
>   expression, and a read of the node is a read of the expression. The solver holds no unknown and no matrix row for an explicit
>   node that only its own module reads; it keeps the history of the expression for the functions that read its past in time
>   (`ddt`, `delay`, `last_accepted`, `convolve`, §14), one history for the node whatever the number of its readers. `cross` reads
>   the node's last two solutions and keeps one state per crossing (§14.9); `limit` keeps one last value per limiting site
>   (§14.7.2a). `last_accepted(q)` has no direct dependence on `q` (§14.15.3), so a node defined from its own
>   last value is explicit. A node whose contribution reads the node's own potential within the solve keeps its unknown, as a
>   node does today. The test is the one `E0353` uses. An explicit node has no new error code: the one-driver rule is rule 2
>   (`E0242`, `E0413`). An explicit node is a value over time and is read by the host as any named node is, at the accepted
>   solution ([§21](part_vi_io.md#21-metadata)). [HIST-02 AC 1, AC 2, AC 4]

The Resolution under rule 2 gains: "Rule 19 does not change what a signal-flow node is, only what the solver holds for one
whose driver is an expression of other nodes."

Appendix C.1.1 gains a row, and C.1.2 and its notes the sentences below:

| Language construct | Resolved by | Section |
| --- | --- | --- |
| an explicit node (a signal-flow node whose one driver does not read it) | the substitution of its driver's expression at each read; one history for the node, kept as a term; no unknown | §6 rule 19 |

> **C.1.2, note 7.** An explicit node that a port of an instance compiled apart reads (CALL-03 AC 2) gets an unknown from the
> plan: the meaning is the same and the choice is the plan's, as fusion is. The reactive term of `ddt(q)` is the term the
> expression of `q` would give under `ddt` written on it (the TIME_DERIVATIVE term of ABI §6); the truncation test uses the
> `ABSTOL` of the nature of `q` (§14.5.2).

C.1.2's row `limit(x, f, seed)` reads "`limit(a, f, seed)` | limited probe of the carrier's potential with previous-iteration state, seed
and RHS correction; a user `f` is a closure that the evaluator specialises". [HIST-02; H3, section 12.2]

### 14.2 Part VII §22.2, the natures `Charge`, `Flux`, `Tracked` (row 2; lands with T490)

§22.2 gains a section, §22.2.18, beside the other natures of `std::analog` (`State` is §22.2.1):

```rust
/// The quantities of a charge and of a flux.
pub struct Coulomb;  pub struct Weber;

/// A charge, a signal-flow nature: one potential, no flow. A capacitor declares `signal q: Charge`, contributes its charge
/// once, and reads `ddt(q)` (§6 rule 19).
pub nature Charge;
impl Potential<Coulomb> for Charge { const UNITS: str = "C";  const ABSTOL: f64 = 1e-14; }

/// A flux linkage, a signal-flow nature, for an inductor.
pub nature Flux;
impl Potential<Weber> for Flux { const UNITS: str = "Wb"; const ABSTOL: f64 = 1e-14; }

/// Any value kept over time: a threshold crossed, a limited junction voltage, a past kept for a model. `Value` is the
/// quantity of `State` (§22.2.1).
pub nature Tracked;
impl Potential<Value> for Tracked { const ABSTOL: f64 = 1e-6; }

/// The potential probe of a charge node and of a flux node.
pub fn charge<N: Potential<Coulomb>>(a: N, b: N?) -> f64 { potential(a, b) }
pub fn flux<N: Potential<Weber>>(a: N, b: N?) -> f64 { potential(a, b) }
```

1. A node of these natures is a signal-flow node (§6 rule 2): `impl Flow` for them is absent, so `flow(q)` and `i(q)` are an
   unsatisfied bound (`E0187`, §6 rule 10). It has one potential driver, and a contribution to it is `charge(q) +> expr;`,
   `flux(phi) +> expr;` or `potential(t) +> expr;`.
2. A node of these natures is explicit (§6 rule 19) whenever its expression does not read it: the usual case, so none of the
   three adds an unknown. The `ABSTOL` of the nature is the tolerance of the truncation test of a `ddt` of the node (§14.5.2).
3. A model declares its own such natures and probes the same way (§22 rule 3): a `signal q: Charge` of a capacitor is nothing
   `std` alone can write.
4. `Tracked` is the nature of "the value of an expression kept over time". It is how `cross`, `limit` and `above` are given
   an expression (§14.9, §14.7): `signal over: Tracked; potential(over) +> v(inp) - threshold;`. A `let` names a value at an
   instant; a `signal` names a value over time.

`std::analog` is the file that declares them (`analog.msl`). The section is **§22.2.18**, after §22.2.17, so no section renumbers. The
index of §22 gains the rows `Coulomb`, `Weber`, `Charge`, `Flux`, `Tracked` (nature, §22.2.18) and `charge`, `flux` (function,
§22.2.18). [HIST-02 AC 6; H3]

### 14.3 Part II §5.3, the past of a continuous carrier (row 3; lands with T497)

§5.3 intro gains a paragraph after the table (on top of the Part II draft's §5.3.1 and §5.3.2):

> A value has no past; a carrier has. A discrete carrier and a param keep one previous value, read by the methods above. A
> continuous carrier keeps its past in time, and the solver keeps its last iterate: they are read by **functions over the
> carrier**, never by a method, and never of an expression ([§14](part_iv_behavior.md#14-core-primitives)).

§5.3.2 reads (replaces the Part II draft's text):

> - **§5.3.2** A node has no `prev()` and no `changed()`: the nature of a node has no `Discrete<V>`, so there is no impl, and the
>   call is `E0230`. A value one step ago would depend on the step size. Its past is read through `ddt`, `delay`, `last_accepted`
>   and `convolve`, which read the history of the node's potential, and through `cross` and `limit`, which read two successive
>   solutions and the last Newton iterate (§14): each is a function over a carrier `N: Continuous`.

§5.3 gains one rule, after §5.3.11:

> - **§5.3.12** The memory belongs to the carrier. The value of an expression, an `f64` bound by a `let`, a param or a
>   closure's result has none: a function of the six of §14 given one is an unsatisfied bound (`E0187`), and the help names the
>   signal that replaces the expression: `signal q: Tracked; potential(q) +> expr;`. Two reads of the same function over the
>   same carrier read one history. The discrete side already reads so, and does not change (`changed`, `prev`, `rise`, `fall` are
>   methods of the carrier). [HIST-01 AC 1, AC 2, AC 4]

### 14.4 Part IV §14, the table and the rules, §14.5, §14.6, §14.14, §14.15 (row 4; lands with T497)

**The table** (§14), on top of the Part IV draft (entry "The table") and 11.16. The rows of `ddt`, `delay`, `limit`,
`convolve`, `last_accepted` and `cross` are replaced, and the row of the probes names the functions over a carrier:

| Primitive | Kind | Meaning | Stage of the result; latest stage an input admits | § |
| --- | --- | --- | --- | --- |
| `potential`, `flow`, `v`, `i`, `temp`, `pwr`, `charge`, `flux` and every probe function over them; `p.inflow()` | `fn` | probes (§6) | `continuous` | 14.1 |
| `ddt(a, b: N?)` | `fn` over a carrier `N: Continuous` | time derivative of the potential of the branch; its history is the carrier's (§5.3) | `continuous` | 14.5 |
| `delay(a, td, max: f64?, b: N?)` | `fn` over a carrier | the potential as it was `td` ago | `continuous`; `td` at most `analysis` when `max` is left out | 14.6 |
| `limit(a, f, seed: f64?, b: N?)` | `fn` over a carrier | Newton step limiting of the potential (§18) | `continuous` | 14.7 |
| `noise(psd, name: str?)` | module | noise source | `continuous` | 14.8 |
| `convolve(a, second_integral, steady, response, reltol: f64?, abstol: f64?, b: N?)` | `fn` over a carrier | the potential convolved with a kernel over its accepted history | `continuous`; `second_integral`, `steady`, `response`, `reltol`, `abstol` at most `analysis` (T1 row 19) | 14.14 |
| `last_accepted(a, b: N?)` | `fn` over a carrier, result `f64?` | the potential at the last accepted time point | `solve` | 14.15 |
| `cross(a, b: N?, ttol: f64?, etol: f64?)` | `fn` over a carrier, result `Event` | the located event (§13) | `continuous`; `ttol` and `etol` at most `param` (T1 row 17) | 14.9 |
| `at` | module, result `Event` | the scheduled event (§13) | its argument at most `discrete` | 14.9 |

The sentence after the table reads (replaces "Each `fn` and each module of the table is declared in `std::core`..."): "Each `fn`
and each module of the table is declared in `std::core` ([Part VII §22.8](part_vii_stdlib.md#228-core-primitives)) and is
`extern "intrinsic"`. A function over a carrier is declared like `potential` (`N: Continuous`) and places nothing. Examples
of the declarations (P4.5): `#[stage(solve)] fn now() -> f64;` `#[stage(continuous)] fn ddt<N: Continuous>(a: N, b: N?) -> f64;`
`module at(#[stage(discrete)] t: f64) -> Event {}` `#[stage(solve)] fn last_accepted<N: Continuous>(a: N, b: N?) -> f64?`."
[HIST-01 AC 1; STAGE-04]

**Rules**, on top of the Part IV draft and 11.16:

> - **§14 rule 3** A core module is an intrinsic module of `std` (P1.2): `at` and `noise` are the two of them. It follows §8.3.1 to
>   §8.3.5 and no other rule (§8.3.6), takes no param block, has no `pub` items, and an alias cannot target it (`E0380`;
>   exception 3). A placement of one is an instance like any (P5.3): bound by a `let` it has the name of the `let`; otherwise it is
>   anonymous, with the path component `<module>#[<k>]` the host reads (§21 rule 3). Its result is a named value that the placer may
>   read any number of times (P5.4). [CALL-03, CALL-04, HIST-01 AC 1]
> - **§14 rule 3a** *(new)* **A function over a carrier places nothing.** `ddt`, `delay`, `last_accepted`, `convolve`, `cross`
>   and `limit` are intrinsic functions (§3 rule 10), bounded by `N: Continuous` as `potential` is, with a first parameter that is
>   a carrier, a node or a branch of two. They add no instance and no path, and may stand in a `fn`, a closure and a reaction body
>   wherever a probe stands. An `f64` expression in the place of the carrier is `E0187` (§5.3.12). [HIST-01 AC 1, AC 2, AC 3]
> - **§14 rule 5** The operand of `noise` (`psd`) and the arguments of the six functions of rule 3a other than the carrier (`td`,
>   `max`, `f`, `seed`, the kernel of `convolve`, the tolerances of `cross`) are expressions read by the solver, with stage at most
>   `continuous` (T1 row 20; `E0450` for `linearized`), or the earlier stage rows 15, 17 and 19 give; the argument of `at` is
>   row 14's. A position takes any expression of its type and stage: `let`, `if let`, `match`, loops, a call of any function and an
>   `Option` binding are legal wherever a block is (P3.6). A `Logic` reaches one through a function (§11 rule 13). `idt(e)`
>   takes any `f64` expression of the stage of T1 row 20 and adds no unknown for it (CALL-07 AC 4). The first parameter of the six
>   functions of rule 3a is not an operand: it is a carrier, and a quantity that is not the potential of one is first a signal
>   (§5.3.12). [EVAL-05, CALL-07; P3.6, HIST-01]
> - **§14 rule 9** A core module's state advances whatever run-time control flow surrounds its placement (§8.3.14), and an `if` or
>   `match` whose condition has stage `const` elaborates only the arm taken (P3.7): the instance of the other arm does not exist and
>   has no state. A condition of a later stage keeps every arm, so every instance in it advances; its operands are evaluated at every
>   accepted solution for that purpose. **The history of a function over a carrier is
>   the carrier's**: it advances at every accepted solution whether or not a call of the function executes, and a call under an
>   untaken branch reads it and adds nothing. [EVAL-06; HIST-01 AC 4]

The error table of §14 gains: a tolerance given to `ddt` is the code of the one argument rule where it stands, `E0180` as the
second argument (it binds `b`, and an `f64` is no `N`), `E0141` as a third, `E0140` by the name `abstol:`; its row for §8.3 reads "a core module
(`at`, `noise`) placed in a `fn`, a closure or a reaction body (`E0350`)" (an event source included only for `at`); and the row
"§5.3.12 | an `f64` expression where a carrier is expected by one of the six (`E0187`) | elaboration".

**§14.5 `ddt`** (replaces the section; §14.5.1 and §14.5.2 are rewritten, §14.5.3 to §14.5.5 are on top of the text of `docs/spec`):

> `fn ddt<N: Continuous>(a: N, b: N?) -> f64` is the time derivative of the potential of the branch from `a` to `b`, `b` left out
> the reference (§6). Its argument is a state of the jump rule (§15.2).
>
> - **§14.5.1** `a` is a carrier or a node, `b` the second node of a branch. The result is a continuous expression with a direct
>   dependence on the potential of `a` and `b` as a probe's has (§8.3.6). A carrier reads there as `potential(a, b)` reads:
>   `ddt(a, b)` is `ddt` of `v(a, b)` for an `Electrical`. An `f64` expression is `E0187` (§5.3.12).
> - **§14.5.2** `ddt` has no tolerance argument: one is refused by the one argument rule (CALL-01), `ddt(q, 1e-9)` with `E0180`
>   (the second argument binds `b`), `ddt(q, n, 1e-9)` with `E0141` and `ddt(q, abstol: 1e-9)` with `E0140`. The tolerance of the state in the truncation-error test
>   (§17.2.1) is the `ABSTOL` of the `Potential<Q>` impl of the nature of the carrier. A nature written for a charge gives it
>   there (`Charge`, §22.2.18).
> - **§14.5.2a** `ddt` places nothing. Two reads of `ddt(q)` in one module read one history, kept for the carrier, and a `fn` or a
>   closure that receives a carrier may call it. `|[a], _| 1n * ddt(a)` is a legal `value:` of a behavioural source.
>
> *Dynamic semantics.* Per solve: the `ddt` row of §16.2. In a transient step the derivative is the integration method's (§17.2);
> in a jump solve, which is a transient step (§15.2), it is the same.
>
> - **§14.5.3** State: the accepted history of the potential. Across a jump it is continuous wherever the equations allow
>   (§15.2.1). The history is kept across a jump; the previous derivative is dropped only in the steps §15.2.6 restarts.
> - **§14.5.4** Read in a reaction or an event argument, the result is the derivative in the solution read, **at the instant the
>   event fired**: 0 at an equilibrium solution; after the step that read a jump, that step's derivative, which is the change of
>   the potential across the step divided by the step (§15.2.6). A reaction may read `ddt(q)` ([§12](part_iv_behavior.md#121-reactions)).
> - **§14.5.5** In `Noise`, `ddt(q)` of a node whose expression carries a noise result `n` is `jω·n` (§11.1.9).
>
> A capacitor, which `ddt(expression)` wrote with `abstol` as its second argument, is written: `signal q: Charge;`, `charge(q) +>
> capacitance * v(p, n);`, `i(p, n) +> ddt(q);`. The term the solver gets is the one `ddt(capacitance * v(p, n))` gave.
> [HIST-01 AC 1 to 5; H1, H2, H4]

**§14.6 `delay`** (the signature, §14.6.1 and the Resolution; §14.6.2 to §14.6.5 on top of the Part IV draft):

> `fn delay<N: Continuous>(a: N, td: f64, max: f64?, b: N?) -> f64` is the potential of the branch from `a` to `b` as it was `td`
> ago. (`b` is last and passed by name: the preface of this section.)
>
> - **§14.6.1** `a` is a carrier; `td` and `max` are `f64` expressions (§14 rule 5), read at stage at most `continuous`.
> - **§14.6.2** unchanged: without `max`, `td` has stage at most `analysis` (T1 row 15; exception 8; `E0452`).
> - **§14.6.3** State: the accepted history of the potential over the last `td`, or `max`, kept for the carrier.

**§14.14 `convolve`** (the signature and §14.14.1 and §14.14.12):

> `fn convolve<N: Continuous, K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(a: N, #[stage(analysis)] second_integral: K,
> #[stage(analysis)] steady: f64, #[stage(analysis)] response: R, #[stage(analysis)] reltol: f64?, #[stage(analysis)] abstol:
> f64?, b: N?) -> f64` is `y(t) = ∫₀^∞ k(τ) · x(t − τ) dτ` with `x` the potential of the branch. The kernel arguments read as on `docs/spec`.
>
> - **§14.14.1** `a` is a carrier; `steady` is an `f64` expression; `second_integral` and `response` are functions or closures that
>   keep no state (§3). The rest of the rule, the content stage and `E0458`, is unchanged.
> - **§14.14.12** The `steady` may call a closure or bind an `Option`; the history is the carrier's. A param's derivative through
>   a convolution is the finite difference within `ToleranceContract` (`sens`; SM-07, F9).

**§14.15 `last_accepted`** (replaces the first paragraph, §14.15.1, §14.15.2, the example and the Resolution):

> `#[stage(solve)] fn last_accepted<N: Continuous>(a: N, b: N?) -> f64?` is the potential of the branch as it stood at the last
> accepted time point, a state of the carrier. [SM-18]
>
> - **§14.15.1** `a` is a carrier; an `f64` expression is `E0187`. The result has stage `solve`, so it is read wherever a position
>   admits `solve`, a body `let`, an operand or an `analog` statement among them, and not in a definition or the argument of `at`
>   (`E0336`, `E0442`).
> - **§14.15.2** It places nothing: it is a function over a carrier, callable in a `fn`, a closure and a reaction body (14.4, rule 3a).
> - **§14.15.3** to **§14.15.10** unchanged, with the potential of the carrier in the place of `x`. A node whose potential is defined from
>   `last_accepted` of itself is explicit (§6 rule 19). The example of §14.15.3 reads "`charge(q) +> step(last_accepted(q), ..);`
>   of a `signal q: Charge` is legal feedback" (the user function was named `charge`, which is now the probe of §22.2.18).
>
> ```rust
> /// The Meyer gate charge as ngspice's `mos1load.c` steps it: the charge moves by the average capacitance times the step.
> module GateCharge(g: Electrical, s: Electrical) { c: f64 = 1p; signal q: Charge; }
> analog for GateCharge {
>     charge(q) +> match last_accepted(q) {
>         Some(q0) => q0 + (v(g, s) - last_accepted(g, s).unwrap_or(v(g, s))) * c,
>         None => c * v(g, s),   // the operating point
>     };
>     i(g, s) +> ddt(q);
> }
> ```
>
> `q` reads itself through `last_accepted`, which §14.15.3 allows: it is explicit, with no unknown. [SM-18 AC 3, AC 5, AC 8]
>
> **Resolution.** `last_accepted` is a function because the state belongs to the carrier, as `delay`'s does, and its result is
> `f64?` because "no previous point" is a value the model branches on. It adds no code: it uses `E0187`, `E0450` and `E0336`.

**The tolerance of a state** (the last sentence of the row): `state_tolerance` of the term of `ddt` is the `ABSTOL` of the nature
of the carrier, and §17.2.1 says so in the same words. [HIST-01 AC 5; H4]

### 14.5 Part VII §22.8, the declarations of `ddt`, `delay`, `convolve`, `last_accepted` (row 5; lands with T497)

§22.8's preamble, on top of the Part VII draft's entry 12 ("Preamble and rules 1 to 6"): rule 2 reads "A call stands where its stage
fits the position (T1): `now()` reads at most the position that admits `solve`, a probe or a function over a carrier where
`continuous` is admitted, `ddx` in `analog` alone. The namespaces `solve`, `analog` and `structure` are kept as names and mean
nothing: the modules `noise` and `at` are placed where instances go, and a placement in a `fn`, a closure or a reaction body is
`E0350` (T1 rows 22 and 24), in a const context `E0352`."

§22.8.1 gains, after `potential` and `flow` (the listing of 11.42):

```rust
/// The time derivative of the potential of the branch from `a` to `b`, `b` left out the reference (§14.5). The tolerance of the
/// state is the `ABSTOL` of the nature of `a`.
#[stage(continuous)] pub extern "intrinsic" fn ddt<N: Continuous>(a: N, b: N?) -> f64;

/// The potential as it was `td` ago, `td` at most `max` when `max` is given (§14.6).
#[stage(continuous)] pub extern "intrinsic" fn delay<N: Continuous>(a: N, td: f64, max: f64?, b: N?) -> f64;

/// The potential convolved with a kernel over its accepted history: the kernel's second integral `K(lag)` in a transient
/// step, its gain `steady` in an equilibrium solve, its frequency response `response(f)` as (real, imaginary) in a
/// small-signal sweep; `reltol` and `abstol` bound the compaction of the history (§14.14).
#[stage(continuous)] pub extern "intrinsic" fn convolve<N: Continuous, K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(
    a: N,
    #[stage(analysis)] second_integral: K,
    #[stage(analysis)] steady: f64,
    #[stage(analysis)] response: R,
    #[stage(analysis)] reltol: f64?,
    #[stage(analysis)] abstol: f64?,
    b: N?,
) -> f64;

/// The potential at the last accepted time point (§14.15): `None` where no time point precedes. The result is at stage
/// `solve`, so it has no direct dependence on `a` (§8.3.5), and its tangent is 0.
#[stage(solve)] pub extern "intrinsic" fn last_accepted<N: Continuous>(a: N, b: N?) -> f64?;
```

§22.8.4 (`std::core::structure`) keeps one module: the sentence reads "The core module with state the solver reads, `noise`
(§14.8): placed where instances go and an `analog` block reads it (§8.3.4), never in a `fn`, a closure, a reaction body or a const
context." and its listing holds `noise` alone; the lines of `ddt`, `delay`, `limit` and `convolve` leave it (the Part VII
draft's listing of them goes with them). The sentence after the listing, "`ddt`'s `abstol`, `delay`'s `td` and `max` and
`limit`'s arguments carry none (T1 row 20..." reads: "`delay`'s `td` without `max` is exception 8, T1 row 15, which no
attribute can state". §22.8.5 reads (replaces): "`last_accepted(a)` is the intrinsic function declared above: the potential at
the last accepted time point of a transient, `None` where no time point precedes. Its rules are §14.15, stated there once; the
solver keeps it as a term of its own kind (ABI §6.1.2, Annex C)." The Part VII draft's fragment under §22.8.5 (`let q = if
last_accepted(q).is_some() ..`, a `let` that reads its own past) leaves it: the example of §14.15 is the one. [HIST-01 AC 1; STAGE-04]

### 14.6 Appendix B.2.1 (T1) (row 6; lands with T497)

T1 keeps its 24 rows; one row per position. Row 20's position cell reads (replaces 11.25's): "body `let`; operand of a module with a
result; result expression; event head of `on`; the operand of `noise` (`psd`); **the arguments of a function over a carrier**
(`ddt`, `delay`, `last_accepted`, `convolve`, `cross`, `limit`) other than the carrier and other than those rows 15, 17 and 19
name (`td` when `max` is given, `max`, `f`, `seed`)". The carrier and `b` are references, read as a probe's are (P2.8), and are
in no row of T1; the argument of `at` stays row 14's, and `absdelta`'s `delta` is an operand of a module with a result. A function
over a carrier stands where a probe stands: the `continuous` positions (rows 20, 22 and 24) and the `analog` block (row 23); the
result of `last_accepted` is `solve`. Rows 22 and 24 read "no (`E0350`; of the core, `at` and `noise` are the modules that
place)" for the column "Places". Row 17 (`ttol` and `etol` of `cross`, `param`, `E0444`) keeps its stage and code, its parenthesis
reading "`#[stage(param)]` on both parameters of the intrinsic function"; rows 15 and 19 are unchanged. B.2.2 item
3 reads (replaces): "Placing a module is allowed where "Places" says yes and nowhere else: a placement in a reaction body or in a
`fn` is `E0350`, an instance in a `for` whose trip count is not `const` is `E0351` (row 18). `at` placed in an `analog` block is a
placement like any other there; `cross` is a function over a carrier: it places nothing and stands where a probe stands, in a
reaction body and a `fn` too. [ELAB-06; P2.7, HIST-01 AC 3]". [HIST-01 AC 3; POS-04]

### 14.7 Part IV §13, `cross` over a carrier (row 7; lands with T498), and §14.9

The table of §13 reads (replaces the row of `cross`):

| Primitive | Fires when |
| --- | --- |
| `cross(a, b: N?, ttol: f64?, etol: f64?)` | the potential of the branch from `a` to `b` goes from `≤ 0` to `> 0` between two successive solutions; located by the solver when the two are time points |

The opening paragraph's list of sources keeps `cross`. §13, on top of the Part IV draft:

> - **§13 rule 10** `cross` is an intrinsic function of `std::core` over a carrier with an `Event` result (§14.9); `at` is an
>   intrinsic module with an `Event` result, placed where a module is placed (T1; §8.3.4): in a module body, in a `let`, in an
>   expression and in an `analog` block, never in a reaction body or a `fn` (`E0350`). `cross` places nothing, so it stands where
>   a probe and an `Event` stand, `a.rise()` of a discrete carrier among them. `E0443` is retired. `settle()` is a core function
>   with an `Event` result (§22.8.1); the bare name `settle` is that function, `fn() -> Event`, and no event (`E0430` as the head of
>   an `on`); `s.changed()` is a core method of the trait `Changes<V>` (P1.5). [ELAB-06, POS-04 AC 2, HIST-01 AC 6]
> - **§13 rule 12** The first argument of `cross` is a carrier or a node of a nature `N: Continuous`, with an optional second for
>   a branch: it crosses the potential, `a - b`. A threshold, a difference with a constant and a quantity that is not a potential
>   (a flow, a function of probes) are a signal first, and `cross` is taken of it: `on cross(inp, inn) { out <- true; }` is the
>   comparator of two nodes, `signal over: Tracked; potential(over) +> v(inp) - threshold; on cross(over)` the comparator of a
>   threshold; a falling crossing of `over` is `cross` of a signal that holds `-over`. An `f64` expression in the place of the
>   carrier is `E0187`. Its tolerances are rule 21; with one carrier they are passed by name, `cross(over, ttol: 1p)`, since a
>   positional value after `a` binds `b` (§3.2.7, §3.2.8).
> - **§13 rule 22** *(new)* **Where `a.rise()` is refused, `cross` gets the code `a.rise()` gets.** `cross` and the edges of a
>   discrete carrier (`rise`, `fall`, `changed`) are `Event` values and are read alike: where an `Event` is read as a `bool` outside
>   a guard and a reaction body (rule 2) the code is `E0441`, for `cross(a)` as for `a.rise()`; where `!` or `bool && Event` is
>   written outside them it is `E0180`, naming the missing impl (rule 1); a position that admits less than `discrete` gives both
>   its own code (P4.4). `cross` has no code of its own for a position. Its stage is `continuous` where an edge's is `discrete`,
>   so a position that admits `discrete` and not `continuous` (a definition, row 12; the argument of `at`, row 14) refuses `cross`
>   alone, with the code of that position (`E0336`, `E0442`). In a reaction body or a guard `cross` is read as a `bool`, "it fired
>   in this microstep" (rule 2): every crossing written in a design, in a `fn` or a reaction body included, is located by the
>   solver whether or not an `on` waits on it (§14.9), so the read is true exactly at the instants that crossing is located.
>   [HIST-01 AC 6; P2.8, P4.4]
> - **§13 rule 21** (the Part IV draft's text, with "of the intrinsic module" read "of the intrinsic function" and "a value
>   input" read "an operand"): the `ttol` and `etol` are `#[stage(param)]` parameters of the function; a value later than `param`
>   is `E0444`. Its Resolution reads "a crossing has one pair of values for the run" for "a `cross` instance has …", and "a
>   `cross` tolerance is an argument of a function" for "… of a module".

The `E0441` row of §13's errors reads: "an `Event` read as a `bool` outside a guard or a reaction body (`cross(a)` included); ...",
and the `E0443` row reads: "*retired*: a `cross` or an `at` is legal in `analog` (§13 rule 10); `at` in a reaction body or a `fn`
is `E0350`, and `cross` places nothing". §13 rule 11's "after value inputs are substituted" reads "operands".

**§14.9** on top of the Part IV draft and 11.16: the first paragraph reads "`fn cross<N: Continuous>(a: N, b: N?, ttol: f64?, etol: f64?)
-> Event` and `module at(t: f64) -> Event` are the located and the scheduled event." The row of `cross` in the table reads:

| Primitive | State | Arguments |
| --- | --- | --- |
| `cross` | the potential at the last accepted solution, the carrier's | a carrier `N: Continuous` and optionally a second; `ttol` and `etol` are `param` values (§13 rule 21): `ttol` defaults to the simulator's, `etol` to the `ABSTOL` of the nature of the carrier (§17.3) |

§14.9.1 and §14.9.3 unchanged. §14.9 gains two sentences: "Two calls of `cross` with the same carrier branch and tolerances are
one crossing; the state is the carrier's, and `d3-cross-tolerances.md` keeps the tolerances as arguments. Whether two equal calls
are kept as one crossing or two is not observable, since both are located at the same instants; every crossing written in a
design, in a `fn` or a reaction body included, is a crossing the solver locates." [HIST-01 AC 6; D-3, H5]

The Part IV draft's example of §13 (`Window`) reads, with the threshold a signal: `signal over: Tracked;` joins the module,
`analog for Window { potential(over) +> v(inp) - 0.5; }`, and `let up = cross(over, ttol: ttol, etol: etol);`; the sentence after
it reads "`cross(over, ttol: v(inp), etol: etol)` with a probe as `ttol` is `E0444`, and so is a `let` that reads a carrier passed
as `etol`". [D-3; HIST-01 AC 6]

### 14.8 Part IV §14.7 and §18, `limit` over a carrier (row 8; lands with T498)

**§14.7** (the signature, §14.7.1, §14.7.2a, §14.7.4 and a new §14.7.6; §14.7.2, §14.7.3 and §14.7.5 on top of the Part IV draft):

> `fn limit<N: Continuous, F: Fn(f64, f64) -> f64>(a: N, f: F, seed: f64?, b: N?) -> f64`, with `f(new, old)`, bounds how far
> Newton moves the potential of the branch from `a` to `b` per iteration. §18 defines it; it changes the path, never the answer.
>
> - **§14.7.1** `f` is a function or a closure. It keeps no state (§3). `a` is a carrier: an `f64` expression is `E0187`
>   (`limit(polarity * v(b, e), pnjlim)` is written `signal vbe: Tracked; potential(vbe) +> polarity * v(b, e); limit(vbe, pnjlim)`).
> - **§14.7.2a** The result is a named value: it may be read by any number of expressions, and every read is the same value.
>   **A limiting site is the pair of carrier branch and `f` written, with its `seed`**: equal calls are one site; a second call on
>   the same branch with another `f` is a second site, with its own last value. Two calls are equal when their branch is the same
>   (`(a, b)`, not `(b, a)`), their `f` is the same leaf (the same function item, or one closure expression with the same captured
>   values, P2.3) and their `seed` is the same value. A site is evaluated once per iteration and every call of it reads that value.
>   Whether two equal calls are kept as one site or two is not observable, since both evolve from the same values, so the rule asks
>   no `==` of a closure (which has none, P2.11).
> - **§14.7.4** An active site vetoes convergence (§17.1.3, §18 rule 5). A site whose result is not read in an iteration is
>   inactive in it and keeps its state.
> - **§14.7.5** (on top of the Part IV draft) Read in a reaction or an event argument, the result is the potential of the branch
>   from `a` to `b`.
> - **§14.7.6** *(new)* `limit` places nothing: a `fn` that receives a carrier may call it. The value it limits is the carrier's
>   potential at the iterate; the previous value `f` is given is the site's own last result (§18 rule 1).

**§18** (the first paragraph and the example). The first paragraph reads: "**Limiting** bounds how far Newton moves a carrier's
potential per iteration: `limit(a, f, seed)` does it for `a`, with `f: fn(new: f64, old: f64) -> f64`. It changes the path, never the
answer. `limit` is a core function over a carrier (§14.7); each site keeps its last value." Dynamic rules 1 to 9 are unchanged but
for naming the "instance" a "site" and `x` "the potential of the branch", and rule 3 ("`x̂_k` replaces `x` in the rest of the
expression") reads "`x̂_k` is the result of the call: it stands where the call stands, and a read of the branch's potential
elsewhere in the expression is not limited". The first example reads as below; the second (`Nmos1`) reads
`let vgs = limit(g, |new, old| fetlim(new, old, vth), b: s);` and `let vds = limit(d, limvds, b: s);`, the rest unchanged.

```rust
/// Junction diode with optional series resistance and a junction charge.
module Diode(a: Electrical, k: Electrical) {
    is: f64 = 1e-14 where is > 0.0;
    n: f64 = 1.0 where (0.1..=10.0).contains(n);
    rs: Option<f64>;
    cj0: f64 = 0.0 where cj0 >= 0.0;
    signal ai: Electrical;
    signal qd: Charge;
}

analog for Diode {
    match rs {
        Some(r) => { i(a, ai) +> v(a, ai) / r; }
        None    => { v(a, ai) +> 0.0; }          // a param selects: ai and a are one node (§11 rule 3)
    }
    let nvt   = n * vt(temperature().unwrap_or(AMBIENT_TEMPERATURE));
    let vcrit = nvt * (nvt / (2.0_f64.sqrt() * is)).ln();
    let vd    = limit(ai, |new, old| pnjlim(new, old, nvt, vcrit), vcrit, b: k);   // the branch (ai, k), no signal
    let id    = is * ((vd / nvt).exp() - 1.0);
    charge(qd) +> cj0 * vd;
    i(ai, k) +> id + ddt(qd) + white_noise(2.0 * Q * id, "shot");
}
```

[HIST-01 AC 6; H5, Q1]

### 14.9 Part VII §22.2, `above`, `absdelta`, `last_crossing`, and §22.8's `cross` and `limit` (row 9; lands with T498)

§22.2.5 to §22.2.7, each over one carrier. They stay modules, because each owns a carrier of its own (`init()`, `last`, `t`),
and take their carrier first among the ports (§8.1.4). Each takes one carrier and no `b`: a carrier port is never optional
(§8.1.8, exception 1), so a branch or any other quantity is a signal first (§13 rule 12):

```rust
/// A rising crossing of the potential of `a` that is also right at the operating point (§13 rule 5).
pub module above<N: Continuous>(a: N, ttol: f64?, etol: f64?) -> Event {
    cross(a, ttol: ttol, etol: etol) || (init() && potential(a) > 0.0)
}

/// Fires at the start, and each time the potential of `a` has moved by `delta` since it last fired.
pub module absdelta<N: Continuous>(a: N, delta: f64) -> Event {
    signal last: Bit<f64> = 0.0;
    signal rising: Tracked;
    signal falling: Tracked;
    let moved = init() || cross(rising) || cross(falling);
    moved
}
analog<N> for absdelta<N> {
    potential(rising)  +> potential(a) - last - delta;
    potential(falling) +> last - delta - potential(a);
}
digital<N> for absdelta<N> {
    on moved {
        last <- potential(a);
    }
}

/// Time of the last rising crossing of the potential of `a`; `-1.0` before the first.
pub module last_crossing<N: Continuous>(a: N) -> f64 {
    signal t: Bit<f64> = -1.0;
    t // a plain real, so analog may read it (§3.3.6)
}
digital<N> for last_crossing<N> {
    on cross(a) {
        t <- now();
    }
}
```

The numbered rules of the three sections read as on `docs/spec` with "`e`" read "the potential of `a`" and these changes: `above` rule
5 and `absdelta` rule 5 say "Each use is one instance, holding one `init`" (the `cross` is a function); `absdelta` rule 3 reads "Each
firing re-seats `last`, which re-forms both signals' contributions"; `above(-e)`'s falling form (rule 4) reads "a falling crossing is
`above` of a signal that holds `-e`", and `last_crossing(-e)`'s (rule 3) "the falling ones are `last_crossing` of a signal that holds
`-e`". The tables of each (the rows `above(e)`, `absdelta(e, d)`, `last_crossing(e)`) read the carrier `a` in the place of `e`.
`above` holds one `init` and a call of `cross`, which places nothing, and no signal of its own; it passes its tolerances to `cross`
by name, since a positional one would bind `b` (§13 rule 12). The two crossings of `absdelta` are of `Tracked` signals, so their
default `etol` is `Tracked`'s `ABSTOL` (`1e-6`, §17.3).

§22.8.1 holds the declaration of `cross` as a function (on top of the Part VII draft's entry 12, whose module line leaves):

```rust
/// The located event: fires when the potential of the branch from `a` to `b` goes from `<= 0` to `> 0` between two successive
/// solutions; `ttol` and `etol` are `param` values (T1 row 17, D-3). `etol` defaults to the `ABSTOL` of the nature of `a`.
pub extern "intrinsic" fn cross<N: Continuous>(a: N, b: N?, #[stage(param)] ttol: f64?, #[stage(param)] etol: f64?) -> Event;

/// The potential limited per Newton iteration (§14.7, §18): `f(new, old)` bounds the step, `seed` the first value; `b` is the
/// second node of a branch.
#[stage(continuous)] pub extern "intrinsic" fn limit<N: Continuous, F: Fn(f64, f64) -> f64>(a: N, f: F, seed: f64?, b: N?) -> f64;
```

`at` keeps its module line. The line of `limit` leaves §22.8.4's listing (14.5). Part VII's index of items reads `ddt`, `delay`,
`limit`, `convolve`, `last_accepted`, `cross` "core function | §22.8.1 | §14.5 to §14.15" and `noise`, `at` "core module". [HIST-01 AC 6; H5]

### 14.10 Part V §17.3, the default `etol` (row 10; lands with T413)

§17.3 rule 2 reads (on top of the Part V draft, which defined the "quantity crossed"; it replaces its text from "`etol` is" on):

> 2. Defaults: `ttol` is a session option (the run key `ttol`, §23.1); `etol` is the `ABSTOL` of the `Potential<Q>` impl of the nature
>    of the carrier crossed. The two nodes of a branch are of one nature (§6 rule 8), so the quantity is one by construction: a
>    crossing of a current or of a thermal quantity has the tolerance of its own nature with no `etol` written, the signal that holds
>    it being a node of a nature that says so (`Tracked`'s `ABSTOL` is `1e-6`; a model declares its own, §22.2.18). The value is the
>    `ABSTOL` of that nature, never the session's `vntol` when the nature is another. `etol` and `ttol` are `param` values (§13 rule
>    21). [CORE-05 AC 1; CD-104, POS-03; D-3, R-9]
>    *Replaces*: the definition of "quantity crossed" and its second case ("any other `e` ... whose `abstol` is `vntol`"), which has no
>    program: an expression is no longer an argument of `cross`.

Event instants of a design with a `cross` of a current move: they stay inside `ToleranceContract` (R-9). Appendix C.2.1's row "default
`etol` of `cross`" reads "the `ABSTOL` of the nature of the carrier crossed; for `Electrical`, 1 µV". This restates the answer (a) of
the user to question 25 (CD-104); it is for their review. [CORE-05 AC 1]

### 14.11 Part IV §12, a reaction reads `ddt` of a carrier (row 11; lands with T499)

§12.1.12 reads (on top of `docs/spec`'s, with the sentence added):

> - **§12.1.12** A reaction body **MAY** probe and read the environment (§14.1, §14.4). It **MAY** read `ddt` of a carrier: the
>   derivative in the solution at the instant its event fired (§14.5.4, §12.1.5). A named expression it reads is evaluated at its
>   instant (§8.2.25).

§12.1.5 gains its last sentence: "A function over a carrier read there (`ddt`, `delay`, `last_accepted`, `convolve`, `limit`) reads
what §14 gives it for a reaction (§14 rule 7; §14.5.4, §14.7.5, §14.14.9, §14.15.9)." The `ddt` read needs the rate of the term at the accepted
point: T496 verifies whether a reaction can reach it today and, if not, writes the read in ABI §6 and Annex C (14.12). T499 then
runs it from source. [HIST-02 AC 5; Q2]

### 14.12 ABI §6 and Annex C, the rate of a term at an accepted point (row 12; lands with T496)

No draft text, by the receivers table: T496 writes it in `docs/abi/` in its own commit, only if its verification finds the read
missing. What the text has to say is this and nothing more: a device may read, at an accepted point and at the instant of a
reaction, the value of the rate of change of a term whose `term_operator` is `TIME_DERIVATIVE`; the read is of the history the
solver already keeps for the term (ABI §6), appends nothing and restores nothing. [HIST-02 AC 5; H10]

### 14.13 The examples that write one of the nine over an expression (row 13; lands with T494)

Examples only, no normative sentence (T494, `docs/spec/`, `docs/pom/` and the galleries). The final form of each site of the
standard library's listings of §22.2, where an expression stood in the place of a carrier, and which T490 writes as bodies in
`analog.msl` (the listings of `docs/spec` follow):

| Listing | Reads today | Reads after |
| --- | --- | --- |
| §22.2.4 `limexp` | `limit(x, |new, old| deltalim(new, old, 1.0)).exp()` | `signal held: Tracked;` in the module; `limit(held, |new, old| deltalim(new, old, 1.0)).exp()` as its result; `analog for limexp { potential(held) +> x; }` |
| §22.2.8 `idt` | `flow(y) +> ddt(potential(y)) - x;` | `flow(y) +> ddt(y) - x;` |
| §22.2.9 `idtmod` | `on cross(acc - lo - modulus)`, `on cross(lo - acc)` | `signal over: Tracked; signal under: Tracked;` with `analog<S> for idtmod<S> { potential(over) +> acc - lo - modulus; potential(under) +> lo - acc; }`, and `on cross(over)`, `on cross(under)` |
| §22.2.10 `slew` | `let dx = ddt(x);` `rate(y) +> ddt(pos(y)) - r;` `on above(dx - r) ..` `on (cross(pos(y) - x) \|\| cross(x - pos(y)))` | `signal xin: Tracked;` with `potential(xin) +> x;` in the `analog` block and `let dx = ddt(xin);`; `rate(y) +> ddt(y) - r;`; three signals `climb`, `fall_away` and `gap` of `Tracked` hold `dx - r`, `-dx - f` and `pos(y) - x` (and `gap_back` holds `x - pos(y)`), read as `above(climb)`, `above(fall_away)` and `cross(gap) \|\| cross(gap_back)` |
| §22.2.12 `zi_nd` | `delay(x, k as f64 * period)`, `delay(pos(y), (k + 1) as f64 * period)` | `signal xin: Tracked;` with `potential(xin) +> x;`; `delay(xin, k as f64 * period)` and `delay(y, (k + 1) as f64 * period)` |
| §22.2.13 `zi_np`, `zi_zd`, `zi_zp` | the same `delay` sites | the same `signal xin: Tracked;` |
| §22.2.14 `laplace_*` | `ddt(pos(w[D - 2]))`, `rate(w[k]) +> ddt(pos(w[k])) - pos(w[k + 1])` | `ddt(w[D - 2])`, `rate(w[k]) +> ddt(w[k]) - pos(w[k + 1])` |

The examples of §11.1, §14.5, §14.6 and §14.14 (and Appendix D to F's) read the same way: a `ddt` over a probe gains no change but the probe
(`ddt(v(a))` is `ddt(a)`), and `ddt(expression)` becomes a signal, a contribution and a read (the capacitor of 14.4). T494 does it; the
sentences it touches are the entries above. The compatibility rows are `compat_ledger.tsv`'s (an expression operand of the nine is
accepted today and refused after, `E0187`; `ddt` and `cross` over a carrier in a `fn` or a closure are refused today and legal
after). [HIST-01; COMPAT-01]

### 14.14 What this section withdraws from section 11, and the sentences of section 11 and of the other drafts it rewords (no row)

T486 closes decision A4.7 against section 11, as the task states:

1. **The row of `potential_rate` leaves 11.38.** `ddt(a, b)` is the derivative of the potential of a branch, so the helper of section
   9.5 has no use: the module, its listing in §22.2 and the "name ruled at T464" paragraph are withdrawn, and 11.38 keeps
   `std::carriers` and `State` by capability. T472 does not write `potential_rate` (section 13).
2. **The sentence of CALL-07 AC 4 leaves 11.16.** The last sentence of §14 rule 5 there, "`ddt(e)` and `idt(e)` take any `f64`
   expression of that stage and add no unknown for it (CALL-07 AC 4)", is replaced by 14.4's: "`idt(e)` takes any `f64` expression ...". The
   task names "11.26"; 11.26 is the line of G.54 and holds no such sentence, and the sentence of CALL-07 AC 4 is in 11.16.
3. **The sentences of section 11 that write `ddt`, `delay`, `convolve`, `cross` or `limit` over an expression, or as a module**
   (checked by T487, findings 10 and 11). Where the new text is true both before and after sub-phase 7d it was edited in place;
   otherwise the entry gives the final text, which the 7d task named lands:
   - 11.8, edited in place: §8.3's first paragraph lists "integrators, filters, a slew limiter, a transition" (no longer
     "derivatives" and "crossings"); §8.3.1's legal operand is `idt(l * i(p, n))`; §8.3.13 states CALL-07 AC 3 as spec.md
     restates it (an `idt` of the operand, or a signal of the operator's own that carries it).
   - 11.10, edited in place: the module the device places is `integral`, over `idt`, as ELAB-13 AC 3 reads, and "A closure has no
     memory" reads "A closure places nothing (`E0350`)": a closure may call `ddt` of a carrier it receives after 7d (14.4, rule 3a;
     SM-19 AC 5), so only a state of its own makes a module.
   - 11.15, final text (T497): §11 rule 13's last sentence reads "The same holds for the operand of `noise` and for the arguments
     other than the carrier of the functions over a carrier (§14 rule 3a), wherever they stand", and its Resolution "§11 rule 13
     applies §3.3.6 to the operand of `noise` and to those arguments even when they stand in a body `let`".
   - 11.16: §14 rule 5, the table and §14 rule 9 are replaced by 14.4.
   - 11.25: T1 row 20 is replaced by 14.6.
   - 11.27, edited in place: G.74's two cells drop "no `ddt` on natures only" and its reason, and say that A4.7 adopts it.
   11.32 holds no example of a behavioural source's `value:` (it is the regenerated table of I.5), so it needs no rewording.
4. **The sentences of the other drafts that write one of the nine over an expression, or `cross`, `ddt`, `delay`, `limit`,
   `convolve`, `last_accepted` as a module** (found by T487, finding 12). Each is named with the entry that rewords it and the 7d
   task that lands it; where the text was true before and after 7d, the draft was edited in place.

   | Draft | Where | Final text, or the entry | Lands with |
   | --- | --- | --- | --- |
   | `part_i_values.md`, `principles.md` P5.1, `appendix_h_library.md` (the traits of syntax) | the example of `Lift`, `ddt(x, 1e-9)` and `ddt(x, Some(1e-9))` | edited in place: `idt(x, 0.5)` passes `Some(0.5)`, and `idt(x, Some(0.5))` is legal (`idt`'s `ic: f64?`) | their own tasks |
   | `principles.md` | P2.6, `cross(v(a) - 1.0)` has content stage `continuous` | "`cross(a)` `continuous`" | T498 |
   | `principles.md` | P2.7, "An `Event` is made by placing a `cross` or an `at` … in a reaction body it is `E0350`" | "An `Event` is made by a `cross`, which places nothing and stands where a probe stands (§14 rule 3a), or by placing an `at`, and T1 says where a module is placed: an `at` in an `analog` block is a placement like any other there and in a reaction body is `E0350`; `cross` read as a `bool` outside a guard or a reaction body is `E0441`, as `a.rise()` is (§13 rule 22). `E0443` is retired." | T498 |
   | `principles.md` | P4.5, the examples `module cross(e: f64, ..)`, `module last_accepted(x: f64)`, `module convolve<..>(x: f64, ..)` | the declarations of 14.5 and 14.9 (`fn cross<N: Continuous>(a: N, b: N?, ..)`, `fn last_accepted<N: Continuous>(a: N, b: N?) -> f64?`, `fn convolve<..>(a: N, .., b: N?)`) | T497, T498 |
   | `principles.md`, `design.md` | the code-map row `E0443` | "retired: an `at` in `analog` is a placement like any; in a reaction body or a `fn` it is `E0350`; `cross` places nothing (§13 rules 10 and 22)" (`design.md` edited in place, being the design of A4.7) | T498 |
   | `part_iii_structure.md` | §8.3.4, "A `cross` or an `at` in an `analog` block is a placement like any other" | "An `at` in an `analog` block is a placement like any other; a `cross` there is a call of a function over a carrier and places nothing" | T498 |
   | `part_iii_structure.md` | §8.3.5, "`let q = charge(last_accepted(q), ..);` is legal feedback" | "`charge(q) +> step(last_accepted(q), ..);` of a `signal q: Charge` is legal feedback, and `q` is explicit (§6 rule 19)" | T497 |
   | `part_iii_structure.md` | §8.3.6, "The core is modules too. `ddt`, `delay`, `limit`, `noise`, `convolve`, `cross`, `at` and `last_accepted` are intrinsic modules" | "**The core is modules and functions.** `noise` and `at` are intrinsic modules of `std::core` (§14), found by the identity of their declaration (P1.7); they follow §8.3.1 to §8.3.5 and no others, and the result of each has a direct dependence on its operands. `ddt`, `delay`, `limit`, `convolve`, `cross` and `last_accepted` are intrinsic functions over a carrier (§14 rule 3a): they place nothing, and the result of each but `last_accepted` has a direct dependence on the potential of its carrier, as a probe's has" | T497, T498 |
   | `part_iv_behavior.md` | §13's table row `cross(e: f64, ..)`, rules 10, 12 and 21, the `E0441`/`E0443` rows, the `Window` example | 14.7 | T498 |
   | `part_iv_behavior.md` | §14's table and its examples, rules 3, 5 and 9, the `E0350` row; §14.6, §14.7, §14.9, §14.14, §14.15 (with §14.15.3's `let q = charge(last_accepted(q), ..)`) | 14.4, 14.7, 14.8 | T497, T498 |
   | `part_v_execution.md` | the event-table row "`cross(e)` located at `t`" | "`cross(a)` located at `t`" | T498 |
   | `part_vii_stdlib.md` | entry 12: the module lines of `cross`, `ddt`, `delay`, `limit`, `convolve`, `last_accepted`; the sentence on attributes; §22.8.5 and its fragment | 14.5, 14.9 | T497, T498 |
   | `part_vii_stdlib.md` | §22.2.4 rule 4, "`limexp` is one `limit` instance per use" | "`limexp` is one instance per use, holding one limiting site over its own signal" (14.13) | T494 |
   | `appendix_c_implementation.md` | C.1.2's row `limit(x, f, seed)` | 14.1 | T488 |
   | `appendix_g_scope.md` | entry 3, "`convolve` is a core module" | edited in place: "`convolve` is a core primitive" | its own task |
   | `galleries.md` | F.3, `i(sn) +> ddt(cs * v(sn)) + v(sn) / rleak;` | `signal qs: Charge;` joins `Dram1T1C`'s declaration of §8.4, and the block reads `charge(qs) +> cs * v(sn);` and `i(sn) +> ddt(qs) + v(sn) / rleak;` | T494 |
   | `abi.md` | §6.1.2, "`last_accepted(x)`" | no change: `x` is the expression the term holds, which for `last_accepted(a, b)` is `potential(a, b)` (section 12.5) | none |
   | `d3-cross-tolerances.md` | "`cross(e: f64, ..)` is a core module" | a record of the text before D-3, kept as written; 14.7 states the tolerances as arguments of the function | none |

**Counts.** Exceptions: twelve before, twelve after (exception 8, `delay` with no `max`, is unchanged). T1 keeps 24 rows. The core's
intrinsic modules with a result go from 8 to 2 (`at`, `noise`).
