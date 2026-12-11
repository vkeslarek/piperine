# Amendment A4: devices, operands, constants and instance multiplicity

**Status: decided 2026-12-11.** The four open decisions of the draft were decided on 2026-12-11 by the orchestrator
under the user's delegation ("Tu está no comando"); each is recorded in section 8 with its reasoning. Every decision
of section 7 is at 85 or more. **Applied to `spec.md`, `design.md` and `tasks.md` on 2026-12-11** (section 10 gives the ids); `docs/spec/` is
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
is untouched: the operand's row of T1 keeps its stage. P1 to P3 are not involved. The thirteen exceptions stay
thirteen: `E0324` is the error of the sentence above (a value type in a port list), as `E0302` is the error of "a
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
- Nothing is added to the thirteen exceptions, the eleven grammar items or the fourteen definitions. One code is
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
pub module rate<N: Continuous>(a: N, b: N) -> f64 { ddt(potential(a, b)) }
```

and calls `rate(p, n)`. It is a library module over the existing `ddt`, with no change to `ddt` and no node.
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
| A4-17 | 4c, `std` | `core.msl`: `Potential`, `Flow`, `Continuous`, the two blanket impls, the bounds of `potential` and `flow`. `carriers.msl` as in section 9.2. `analog.msl`: the helper `rate<N: Continuous>(a, b)` of section 9.5 | NAME-15 AC 1 |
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
| `std` | 4 | 1 (`carriers.msl`); `std::spice` declares none and its probe calls do not change |
| `docs/spec` | about 15 | 6 |
| `docs/pom`, Book | about 6 | 4 |
| `crates/*/tests`, `tests/` | about 100 | about 35 |
| Total | 127, with 162 `access:` lines | about 45 |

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
pub module rate<N: Continuous>(a: N, b: N) -> f64 { ddt(potential(a, b)) }
```

so "the derivative of this net" is written `rate(p, n)`, on carriers, with no change to `ddt` and no extra node.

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
  `f64` expression and adds no unknown) and the helper `rate`; the flow-probe operand it drafted is SM-10 AC 1.

The checks are C391 to C437. C49 (NAME-03 AC 2, four engine traits) moved from T132 to T474, and C56 (NAME-04 AC 4,
now the check in the definition) from the removed T162 to T475.

**Tasks.**

| Draft | Task | Sub-phase |
| --- | --- | --- |
| A4-1, A4-15 (the text) | T463 (written out), T464 (reviewed) | 0e, new |
| A4-2 (compatibility rows) | no task: written with the application (`spec.md`, `compat_ledger.tsv`, `compat/draft-receivers.md`) | |
| A4-3, A4-4, A4-5 (constants) | T465, T466, T467 | 4c |
| A4-16 (parser and POM) | T468 (`nature N;` parses), T474 (a body is refused, after the migration) | 4c |
| A4-17 (`std`) | T469 (`core.msl`), T472 (`carriers.msl`, `rate`) | 4c |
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
