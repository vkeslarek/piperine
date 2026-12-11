# Amendment A4: how an expression enters a module; constants; instance settings

**Status: draft for the user's review, 2026-12-11.** Nothing here is applied: `spec.md`, `design.md`, `tasks.md` and
`docs/spec/` are unchanged. One refinement pass, iterated three times on the user's words of the day. Every decision
carries a confidence index (section 7); what is the user's to decide is in section 8.

The user's words, in order:

1. "Eu não consigo pensar que ele seja um f64, talvez seja mais interessante ser uma expression. Aliás, mais
   interessante ser um ANALOG expression … tudo é tipo e x + v(a, b) não é um número afinal das contas!"
2. "será que o type é correto? Pensa em closures e etc... Como que um Analog<T> vai saber quais entradas pegar? E
   params e etc?"
3. "É mais fácil a entrada não permitir o f64 e sim permitir uma Fn(a, b, c) -> f64 e dentro do analog fazer a
   avaliação e passar o v(a) v(b) i(a, b) para o closure. Isso não modifica a linguagem mas cria a restrição que
   apenas natures podem entrar na lista de ports e o closure vira um param".

The file keeps its name (`a4-analog-type.md`) although the lead option no longer adds a type.

## Summary

- **Option (d), the user's third sentence, is adopted for every module that is a device** (a module with no result):
  its port list holds carriers only, and an expression enters it as a param of closure type that the module calls
  with the probes of its own ports. No new type, no new rule of evaluation. A value type in such a port list is a
  new error, `E0324`.
- **(d) cannot be the whole rule.** `ddt`, `idt`, `limit`, `noise`, `slew`, `cross` and some twenty more are modules
  whose input is a value input: `ddt(c * v(p, n))`. With no value input at all they have no MSL signature. Three precise
  cases are in section 1.3. What becomes of the input of an **operator** (a module with a result) is the one question
  that blocks A4 (question 1). The recommendation is the smallest change: an operator keeps its **operands**, typed
  and staged as a function's parameters are, and read by name as P5.4 already says.
- **`Analog<T>` as a nominal type and the trait form `impl Analog<Output = T>` are both set aside.** They are scored
  in section 1.2; the nominal type survives only as option (ii) of question 1, specified in section 1.6 so that
  either answer can be applied without another round.
- **Constants**: `std::constants` gains the physical constants with full-word names and CODATA 2018 digits; the math
  constants become associated constants of the float types; `std::spice::constants` keeps only what has ngspice's
  digits. `Q`, `K_B`, `EPS0` and `E` are renamed.
- **Instance settings**: two `std` traits a module implements, `InstanceMultiplicity` and `InstanceTemperature`. The
  elaborator folds each down the instance tree. Multiplicity is applied by the simulator (flows and noise), not by
  the model. ngspice's `m` is four different rules, so each `std::spice` device adopts the trait only where ngspice's
  code is that rule, and a twin at `m ≠ 1` decides.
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

**M3. An operator keeps operands** *(recommended answer to question 1)*. A module with a result may list, after its
carrier ports, parameters of value types: its **operands**. An operand is bound by the one argument rule (P5.1), may
be optional (`Omittable`), is typed as a function's parameter is, and takes the stage its T1 row admits (`continuous`,
or what `#[stage]` says on an intrinsic). It is read by name: the instance reads the placer's expression (P5.4,
unchanged). §8.1.4's sentence "any value type makes a value input" is replaced by M1 and M3; "value input" as a kind
of port is gone, and the T1 row is renamed "operand of an operator".

**M4. A result stays what SM-02 made it**: a named value of the instance, read any number of times. SM-02 and T48 to
T54 do not change.

**M5. The stage is not in the type.** P4 is unchanged: every expression has a type and a stage. Inside an `analog`
block or a `fn`, `x + v(a, b)` has the type `f64` and the stage `continuous`: at one iterate it is a number, with a
tangent. What is "not a number" is the expression that crosses into a device, and M1 and M2 remove it from the port
list.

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
/// What a behavioural source hands to its expression.
pub struct BehavioralInputs<const V: usize, const I: usize> {
    /// The potentials of `controls`, each to the reference.
    pub v: [f64; V],
    /// The flows of the sensing branches.
    pub i: [f64; I],
    /// The time of the solve; the device's temperature in degrees Celsius; the frequency of the sweep point.
    pub time: f64,
    pub temper: f64,
    pub hertz: f64,
}

pub module BehavioralVoltageSource<const V: usize, const I: usize, F: Fn(BehavioralInputs<V, I>) -> f64>(
    p: Electrical, n: Electrical,
    controls: [Electrical; V],
    sense_p: [Electrical; I], sense_n: [Electrical; I],
) {
    /// The expression (ngspice: `v=`).
    value: F;
    // tc1, tc2, reciproctc, m, reciprocm, temp, dtemp as today
}
// BehavioralCurrentSource: the same list, `value: F` (ngspice: `i=`).

pub module VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p: Electrical, n: Electrical) {
    /// The transient waveform: a template of `pulse`, `sine`, …; left out, none.
    waveform: W = no_waveform {};
    // dc, acmag, acphase as today
}
// CurrentSource: the same.
```

`time`, `temper` and `hertz` are arguments because ngspice's `B` expressions read them and a bound param value may
not (point 3). The waveform is a template param because it has state and events (`pulse` holds three signals and a
`digital` block): a closure cannot be one, and a template is how a stateful thing is a param (§8.4). `Waveform` is a
trait of `std::spice::source` with one constant, `GIVEN: bool`, so that the source knows whether to fall back to
`dc`. The fallback if a generic default of template type does not check when phase 7c lands is a node port,
`wave: State`, and two modules (§22.13 rule 7 allows it); the task that migrates the sources decides by that test and
no other.

The compatibility rows are in section 6.

**7. The call site.** ngspice: `B1 out 0 V = 2*v(a)*i(vin)`.

```rust,fragment
// today
let b1 = BehavioralVoltageSource {}(y, gnd, 2.0 * v(a) * i(vin_p, vin_n));
// (d)
let b1 = BehavioralVoltageSource(y, gnd, [a], [vin_p], [vin_n]) { value: |x| 2.0 * x.v[0] * x.i[0] };
```

Longer by the two lists. What it buys: the device names what it reads, so its terminals and its Jacobian columns
are in its signature. What it costs, said plainly:

- a differential control is two entries and a subtraction (`x.v[0] - x.v[1]`);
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

### 1.6 Option (ii) of question 1, specified: `Analog<T>` for operands

Only if the user wants the type of an operand to say that it is an expression. It is the correct form of option
(a), and it adds no principle statement:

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
  type. This is why (i) is recommended.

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

Two traits in `std::core`, in the prelude. A module opts in by implementing one.

```rust
/// A module whose instance stands for `count` identical copies side by side, their matching nodes joined.
pub trait InstanceMultiplicity {
    fn count(self) -> f64;
}

/// A module whose instance sets the temperature that its own blocks and its children read.
pub trait InstanceTemperature {
    /// The temperature, in kelvin, of this instance, given the temperature around it.
    fn kelvin(self, surrounding: f64?) -> f64?;
}
```

`self` is the template (§3.1.4): the function reads the module's params, and it is judged at stage `analysis` (it
may read `simparam`). The engine consults the two traits at the instance boundary, as the binder consults `Omittable`
and `Lift` and `?` consults `Try`; the link is by declaration identity (P1.7).

**Multiplicity: applied by the simulator.** The effective multiplicity `M` of an instance is the product of `count`
over itself and every ancestor that implements the trait. The instance then behaves as `M` copies with matching
nodes joined:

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

**Temperature: folded, read by the model.** `temperature()` in an instance is the fold of `kelvin` from the run's
temperature down the instance tree: each module that implements the trait transforms what it inherits, for itself
and for its children. A module that implements neither trait is unaffected, and `temperature()` in a design with no
impl is the run's temperature, as today. §8.3.8 already calls it "the caller's temperature".

**What this is not.** No name is implicit: §8.5.1 stays true (`m`, `dtemp` are ordinary names), and a placement that
binds a param the module does not declare is still `E0320`. The decision of 2026-11-23 withdrew implicit params and
automatic scaling together; A4 brings back the scaling and the per-instance temperature as an opt-in a model writes,
and leaves the implicit params withdrawn. That it reverses half of that decision is question 3.

**The run's `multiplicity`** (the session parameter, `multiplicity()`) is unchanged: a value a `count` may read.

### 3.3 How `std::spice` simplifies, honestly

```rust
// std::spice::instance, shared by every device
pub fn parallel_count(m: f64?) -> f64 { m.or(multiplicity()).unwrap_or(DEFAULT_MULTIPLICITY) }
pub fn instance_kelvin(temp: f64?, dtemp: f64, surrounding: f64?) -> f64 { … }   // today's device_kelvin

// in a model
impl InstanceTemperature for Bjt { fn kelvin(self, surrounding: f64?) -> f64? { Some(instance_kelvin(self.temp, self.dtemp, surrounding)) } }
impl InstanceMultiplicity for Bjt { fn count(self) -> f64 { parallel_count(self.m) } }
```

- `Bjt` loses `let multiplier = …;` and eight `multiplier *` factors (`bjt.msl:449`, `:622` to `:720`). The noise of
  a device that implements the trait cannot be scaled wrongly or forgotten. The capacitors, `VCCS` and
  `CurrentSource` lose their factor.
- Every model reads `temperature()` and none calls a helper with two params.
- **What does not shrink**: the declarations `temp`, `dtemp`, `m` stay in each model, three lines with their
  documentation. They are the model's catalogue (Appendix I prints them; ngspice's own tables repeat them). Removing
  them needs a way for a trait to give a module params, which is a new concept of the language. It is not proposed
  (question 4).

**Who adopts `InstanceMultiplicity`**, and how parity is kept:

| Device | Adopts | Why |
| --- | --- | --- |
| `Bjt`, `Capacitor`, `SemiconductorCapacitor`, `VoltageControlledCurrentSource`, `CurrentSource`, the resistors | yes | ngspice's code is the parallel rule |
| `Diode`, the MOSFETs | no; they keep `area * m` as written | ngspice folds. The answers agree but for `gmin` and the Newton path, and §22.13 rule 4 asks for ngspice's equations in ngspice's order |
| `Inductor`, `GeometricInductor` | no | `L / m` with the mutual term unscaled is ngspice's own rule |
| `BehavioralVoltageSource`, `BehavioralCurrentSource` | no | `m` scales the expression, a voltage too; `reciprocm` divides. An ordinary param and one line, as today |
| `CurrentControlledCurrentSource` | no | its sensing branch is its own, and the parallel rule would read one copy's share of the control |

The gate is a twin: a device adopts the trait only if its parity twin at `m = 3` stays inside `ToleranceContract`,
which is not edited. A device that fails it keeps ngspice's rule by hand and the table gains its reason. Every
device adopts `InstanceTemperature`: `instance_kelvin` is today's `device_kelvin` with the run's temperature as an
argument, so no number moves.

---

## 4. Spec changes

Under the recommended answers. Each row is text the orchestrator moves in its phase.

| Part, section | Change |
| --- | --- |
| Part III §8 syntax | the `port` production: `( sigtype \| type )` stays in the grammar; the comment "a value type: a value input" becomes "a value type: an operand, in a module with a result (§8.1.4)" |
| §8.1 intro and table | the row "value input" becomes "operand: `x: f64`, in a module with `-> T` only; an expression (§8.3)" |
| §8.1.4 | rewritten: a nature, an array of natures or a bundle type makes a carrier or bundle port; a value type makes an **operand** and is legal only in a module with a result; in a module with no result it is `E0324` |
| §8.1.5, §8.1.7, §8.1.8, §8.1.9, §8.1.13, §8.1.25 | "value input" becomes "operand" |
| §8.1.14 | `E0811` is said of an operator placed as the top |
| §8.1.19 | adds: a bound closure's environment is recomputed at a host `set` of a param it captured (§8.1.23); the leaf is fixed |
| §8.1 errors | new row `E0324`: a value type in the port list of a module with no result |
| §8.3 intro, §8.3.1, §8.3.7 to §8.3.9, §8.3.13, §8.3.18 | "value input" becomes "operand"; §8.3.1 adds that the expression is elaborated in the placer and reads the placer's names as a closure over the body would (P2.2), its stage its content stage (P2.6). The paragraph "an instance with a value input is named like any other" is said of an operator bound by a `let` |
| §8.4 | new example: a device that takes an expression (a closure param over control ports) and one that takes a stateful thing (a template param) |
| §8.5 | retitled "Instance settings and extern modules". §8.5.2 and §8.5.3 rewritten for the two traits and the fold; the multiplicity table of 3.2; §8.5.5 shows the `impl` instead of the body `let`. §8.5.1 and §8.5.4 stay |
| Part I §1 constants table (`part_i_values.md:80` to `:101`) | the table of 2.2 |
| Part I §3 rule 13, §3.3 | "a value input" becomes "an operand" |
| Part II §6 rule 17 | "no probe is scaled by a multiplicity" becomes the two probe rows of 3.2 |
| Part IV §11 rule 3, rule 5, rule 13 | "value inputs" becomes "operands" |
| §14 table, rule 5; §14.1.6; §14.4.6; §14.8 | "value inputs" becomes "operands"; §14.1.6 and the noise rule (`part_vii_stdlib.md:712`) cite §8.5 for the scaling; §14.4 says `temperature()` is the instance's |
| Part VI §21 rule 8 (`part_vi_io.md:260`) | reworded: the settings are no params; `m` is a param where a model declares it |
| Part VII §22 constants; §22.2.2 (`vt`) | the new names |
| §22.8 | the two traits |
| §22.13 rules 5, 10, 11 | rule 5: what `std::spice::constants` keeps (2.3); rule 10: every device implements `InstanceTemperature`; rule 11: the adoption table of 3.3. New rule: a device takes an expression as a closure param and a waveform as a template param |
| Appendix B.2.1 (T1) | the row "argument of a value input" is renamed "operand of an operator"; no stage moves |
| Appendix G | G.54 gains the line "2026-12-11, A4: the scaling and the per-instance temperature return as traits a module implements; the implicit params stay withdrawn"; a new entry records why a type for every continuous value and the trait form were rejected (1.2) |
| Appendix H | H.2 gains the math constants; H.8 the two traits |
| Appendix I | regenerated from the sources: I.2 shrinks, I.3 becomes `std::spice::instance`, I.5 shows the new source signatures |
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

1. The system SHALL declare `BehavioralVoltageSource` and `BehavioralCurrentSource` with `controls`, `sense_p`, `sense_n` and the param `value: F`, `F: Fn(BehavioralInputs<V, I>) -> f64`, each sensing branch a short the device owns.
2. WHEN `BehavioralVoltageSource(y, gnd, [], [s], [t]) { value: |x| 2000.0 * x.i[0] }` is placed THEN `op`, `dc` and a transient SHALL give the closed-form values of SM-10's test, and `ac` its small-signal gain.
3. WHEN a twin of the `B` family runs THEN it SHALL match ngspice within `ToleranceContract`, `tc1`, `tc2`, `reciproctc`, `m` and `reciprocm` included.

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

**INST-02. Temperature is folded down the instance tree (A4).**

1. WHEN a module implements `InstanceTemperature` THEN `temperature()` in its blocks and in every instance under it SHALL be `kelvin(self, t)`, `t` the temperature around it.
2. WHEN no module of a design implements the trait THEN `temperature()` SHALL be the run's temperature in every instance.

**SM-22. The devices of `std::spice` use the traits (A4).**

1. WHEN a device of the adoption table of section 3.3 is run at `m = 3` THEN its twin SHALL match ngspice within `ToleranceContract`.
2. The system SHALL hold, for every device that does not implement `InstanceMultiplicity`, a row of §22.13 rule 11 with the reason.
3. WHEN the parity suite runs after every device implements `InstanceTemperature` THEN no number SHALL move.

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
| T313 "A value input is a connection" | amended: "An operand is a connection; a device has none". It adds `E0324` and CALL-06, CALL-07 |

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
| A4-9 | 7a, front end | The instance settings: the two traits in `std::core`, the fold in the elaborator, the factors on contributions and densities. Executor: Opus | INST-01, INST-02 |
| A4-10 | 7a, `piperine-parity` | The equivalence test (count `M` against `M` instances) in `op`, `ac`, transient and `noise` | INST-01 AC 4 |
| A4-11 | 7c, `std::spice` | The behavioural sources in closure form; SM-10's and the `B` family's fixtures re-pinned | SM-19 |
| A4-12 | 7c, `std::spice` (after templates) | The independent sources with a waveform template; every twin that places one; SM-11's fixture re-pinned; the sample-for-sample test | SM-20 |
| A4-13 | 7c, `std::spice` | `std::spice::instance`; each device implements `InstanceTemperature`; the adoption table by the `m = 3` twins | SM-22 |
| A4-14 | 11b, Book | The Book's listings: constants, the one device with a value input, the sources; under the Book review gate | TEXT-01 |

`spice-models` resumes after the merge point with the sources and the `B` sources in today's form. Its remaining
families are written against today's signatures and migrate with A4-11 to A4-13. This is the rework A4 costs: the
call sites of two families, re-pinned once.

**Compatibility rows** (programs accepted on `main` c4cb78069).

| Table | Change | Requirement |
| --- | --- | --- |
| Accepted today, refused after | A value type in the port list of a module with no result (`module Amp(p: Electrical, gain: f64)`, `BehavioralVoltageSource(p, n, value: f64)`): `E0324`; the author writes a param | CALL-06 |
| Accepted today, refused after | `VoltageSource {}(a, gnd, None)`, `CurrentSource {}(a, gnd, pulse { … }())` and both `Behavioral…Source` placements: the signatures of `std::spice` changed | SM-19, SM-20 |
| Removed from the language | The prelude names `Q`, `K_B`, `EPS0`, `E`; `std::spice::constants::{PI, EULER_NUMBER, ROOT_TWO, LOG10_E, LOG2_E, SPEED_OF_LIGHT, CELSIUS_TO_KELVIN}`; `std::spice::temperature::device_kelvin` | NAME-14, SM-21, SM-22 |
| Runs today, behaves otherwise after | None by A4 itself: a design with no `impl` of the two traits runs as today, and `multiplicity()` is unchanged. A `std::spice` device that adopts `InstanceMultiplicity` reports its named `let`s per copy where it reported totals | INST-01, SM-22 |
| Not a change | Every operator and its call sites (`ddt(x)`, `idt(x, 0.0)`, `slew(v(a), 1M, 1M)`); every `in` port given an expression; every result | CALL-07, COMPAT-02 |

The last "behaves otherwise" row needs the user's word under COMPAT-01 only if a device's reported `let` is pinned by
a parity test at `m ≠ 1`; A4-13 checks and, where one is, keeps the total by a `let` that multiplies.

---

## 7. Confidence

A decision is high at 85 or more. Below that, the alternative and what settles it.

| # | Decision | Confidence | If under 85: alternative, and what settles it |
| --- | --- | --- | --- |
| 1 | A device's port list holds carriers; a value type there is `E0324` (the user's (d)) | 92 | |
| 2 | An expression enters a device as a closure param fed with the probes of its ports | 90 | |
| 3 | (d) cannot be the rule for operators: C1 to C3 | 95 | |
| 4 | An operator keeps operands, typed as a function's parameters are, no new type (question 1, option i) | 78 | (ii) `Analog<T>` for operands, section 1.6; (iii) explicit closures; (iv) no operands. **The user's answer to question 1** |
| 5 | A nominal `Analog<T>` for every continuous value is rejected | 93 | |
| 6 | The trait form (b) is rejected | 93 | |
| 7 | The stage stays out of the type; P4 unchanged | 88 | |
| 8 | A current is sensed through a branch the device owns | 90 | |
| 9 | A captured param re-evaluates at a host `set`; the leaf is fixed; the param is not structural | 86 | |
| 10 | Partials and `ddx` through a closure param by EVAL-08 AC 2 and AC 3; AC 9 kept for operands | 90 | |
| 11 | Results stay; SM-02 and T48 to T54 unchanged | 95 | |
| 12 | T56, T57 and T66 to T68 released as written, as Rework; the restriction lands in phase 7 with its replacement | 87 | |
| 13 | A waveform is a template param of the source | 85 | The written fallback (a `State` node port, two modules) is decided by A4-12's first test, not by taste |
| 14 | `BehavioralInputs` carries `time`, `temper`, `hertz` as arguments | 85 | |
| 15 | The physical constants, their names and digits (2.2) | 88 | |
| 16 | `Q`, `K_B`, `EPS0`, `E` are removed, not kept as second names | 80 | Keep them one release with a warning. **The user's answer to question 2** |
| 17 | The math constants are associated constants of the float types | 86 | |
| 18 | `std::spice::constants` keeps the nine of 2.3; seven leave, held by a bit test | 92 | |
| 19 | Multiplicity is a trait a module implements; the simulator scales flows and noise; the product goes down the tree | 85 | It reverses half of the decision of 2026-11-23: **question 3** |
| 20 | The scaling is done by the elaborator on the IR; no ABI, plan or solver change | 85 | |
| 21 | Each `std::spice` device adopts it only where ngspice's code is the parallel rule; the `m = 3` twin decides | 90 | |
| 22 | Temperature is a second trait, folded the same way | 80 | Leave temperature as a function (`device_kelvin`) and add no trait: it removes no line from a model and its gain is the hierarchy alone. **Question 3** |
| 23 | The declarations `temp`, `dtemp`, `m` stay in each model | 82 | A trait that gives a module params. **Question 4** |
| 24 | The run's `multiplicity()` is unchanged | 85 | |

What raised the numbers in this pass: the census of 180 declarations (decisions 1, 3, 4); the three probes on
`main`'s binary (2, 12); ngspice-47's sources for eight devices (19, 21); the bit checks of the constants (15, 18);
the nine points of (d) worked against `std::spice`'s own files (8, 13, 14).

**Still under 85, each waiting on one answer:** 4 (question 1), 16 (question 2), 22 (question 3), 23 (question 4).

---

## 8. Questions for the user

**1. The input of an operator.** Your option (d) removes value inputs. It fits every device, and A4 adopts it for
them. It does not fit `ddt(c * v(p, n))`, `idt(ki * v(e) + xi)` and the diode's `limit(v(ai, k), |new, old| …)`
(section 1.3): these are modules whose input is the expression. Which do you want for a module with a result?

- (i) It keeps its operands, typed like a function's parameters (`module slew(x: f64, …) -> f64`). No new type, no
  call site changes. `x: f64` still appears, in an operator's argument list only, where it reads as it does in a `fn`.
- (ii) The same, with the type saying it: `module slew(x: Analog, …) -> Analog` (section 1.6). One `std` type; 123
  declarations respelled; the call sites unchanged.
- (iii) Explicit closures: `ddt(|| c * v(p, n))`, read `x()`. No new concept; about 1 100 call sites change.
- (iv) No operands at all: operators take nodes, and every intermediate value becomes a node.

**Recommendation: (i).** If "no `f64` as an input, anywhere" is the point, then (ii).

**2. The old constant names.** `Q`, `K_B`, `EPS0` and `E` become `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`,
`ELECTRIC_CONSTANT` and `EULER_NUMBER`. Remove the short names at once (a loud error with the new name in the help),
or keep them for a while with a warning? **Recommendation: remove.**

**3. Instance settings reverse half of 2026-11-23.** That day you withdrew implicit `m` and `dtemp` and the automatic
scaling ("nothing scales or offsets a model"). A4 keeps the implicit params withdrawn and brings back (a) the scaling
by the simulator for a module that implements `InstanceMultiplicity`, and (b) a per-instance temperature for a module
that implements `InstanceTemperature`. Confirm each. **Recommendation: (a) yes. (b) yes, knowing that it removes no
line from a `std::spice` model: its gain is that a `dtemp` on a block heats everything under it.** If you want only
fewer lines, say no to (b).

**4. The three declarations.** `temp`, `dtemp` and `m` stay declared in every model. Removing them needs a trait
that gives a module params (`impl SpiceInstance for Diode {}` and the three appear). That is a new concept of the
language, against "isso não modifica a linguagem". **Recommendation: do not add it.**
