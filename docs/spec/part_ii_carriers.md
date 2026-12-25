# Part II. Carriers

A **carrier** exists over time and can be connected. Every port and every internal signal is a
carrier, and its type is a nature. A **signal** is a carrier declared in a module body with
`signal`; a port is a carrier declared in a port list
([§8.1](part_iii_structure.md#81-ports-and-params)).

Error codes of this part: `E02xx`.

**Terms defined here:** carrier, signal, nature, `Nature`, nature quantity, discrete nature,
continuous nature, compatible natures, discrete carrier, drive, one-driver carrier, resolved
carrier, change, node, branch, probe, `gnd`, signal-flow node, bundle, view.

## 4. Natures

**A nature is a carrier type: what its carriers can do is what the type implements.**

**Syntax**

```
nature_decl    ::= attrs 'pub'? 'nature' IDENT generics? ';'
```

A nature declaration has no body and no field. It declares a type whose carriers a module owns and connects, and which
has no values (a `nature` is a type kind, as `struct`, `enum` and `trait` are). A nature takes trait `impl`s
([§3.1.9](part_i_values.md#31-impl)); the capability traits below are the ones that say what its carriers hold and how
they combine. A nature written with a body is a parse error (`E0900`) whose help names the `impl` that replaces each
field.

**Static semantics**

The capabilities are traits of `std::core`, all text in `std` ([§22.7](part_vii_stdlib.md)):

```rust,fragment
pub extern "intrinsic" trait Nature {}               // given by a `nature` declaration, and by nothing else
#[stage(discrete)] pub trait Discrete<V: Repr>: Nature {}   // a carrier that holds a V, level by level; a read of one is `discrete`
pub trait Potential<Q>: Nature { const UNITS: str = ""; const ABSTOL: f64 = 1u; }
pub trait Flow<Q>: Continuous  { const UNITS: str = ""; const ABSTOL: f64 = 1p; }
pub trait Continuous: Nature {}
pub trait Conservative: Continuous {}
impl<Q, N: Potential<Q>> Continuous for N {}
impl<Q, N: Flow<Q>> Conservative for N {}
```

|  | discrete | discrete that implements `Resolve` | continuous, with `Flow` | continuous, no `Flow` |
| --- | --- | --- | --- | --- |
| declared | `nature N;` and `impl Discrete<T> for N {}` | the same and `impl Resolve<X> for N` | `nature N;`, `impl Potential<Q> for N`, `impl Flow<R> for N` | `nature N;` and `impl Potential<Q> for N` |
| holds | a `T: Repr`, level by level | the same | a real potential and flow; complex in small-signal analyses | a real potential |
| drivers combine | one driver | `resolve([X; N]) -> T` over all `N` drives | flows sum to zero (KCL) | one driver |
| port direction | `in` or `out` | none | none | none |
| computed by | the event engine | the event engine | the analog solver | the analog solver |
| written by | `=`, `<-` | `=`, `<-` | `+>` | `+>` |
| past | `prev()` ([§5.3](#53-history)) | the same | located events, modules with state | the same |

- **§4 rule 1.** A nature is **discrete** when it implements `Discrete<V>`, and **continuous** when it implements
  `Potential<Q>`. A continuous nature that also implements `Flow<R>` is **conservative**. **One kind:** a nature
  implements `Discrete<V>` for one `V`, or `Potential<Q>` for one `Q`, never both and never neither, and `Flow<R>` for at
  most one `R` and only with `Potential<Q>` (`E0201`). The type `V` **MUST** implement `Repr`
  ([§2](part_i_values.md#2-repr)): it is the bound of `Discrete`. A discrete nature may implement `Resolve` (rule 8).
  Discrete and continuous carriers never connect ([§6.1](#61-crossing-between-kinds)). A nature has no inheritance from
  another.
- **§4 rule 2.** `resolve` is a function of the drives, which it receives as an array of plain
  values in the order of their instance paths. The result is a function of the source even
  when the function is not exactly associative, as a floating-point sum is not. It is called
  with an empty array for a carrier nobody drives. High impedance, strengths, wired logic and
  summing nets are value types and `impl Resolve` of natures that a model declares, never
  language features and never library natures
  ([§22.3](part_vii_stdlib.md#223-strengths-and-ready-made-net-modules)).
- **§4 rule 4.** Each `ABSTOL` **SHOULD** be chosen below the smallest difference that
  matters. A user state is best normalized to order one (stdlib nature `State`,
  [§22.2](part_vii_stdlib.md#222-analog-functions-and-modules)).
- **§4 rule 5.** A **nature quantity** is a type, by convention a unit struct: `Voltage`, `Current`, `Temperature`, `Power` of
  `std::carriers`, or one a model declares. `UNITS` (metadata, never checked) and `ABSTOL` (the tolerance of the
  quantity's unknowns and residuals, [§17.1](part_v_execution.md#171-convergence), and the default `etol` of crossings,
  [§17.3](part_v_execution.md#173-locating-crossings)) are associated constants of the `impl`, with the defaults of
  [Appendix C.2](appendix_c_implementation.md). A `UNITS` that is not a string literal and an `ABSTOL` that is not
  positive are `E0204`, as is either constant written twice in one `impl`; a constant of the wrong type is the type error of any associated constant. Two crates that each declare their own `Voltage` declare two quantities: a quantity
  is shared by importing it.
- **§4 rule 8.** `Resolve` is the capability of taking several drives
  ([§3.7.13](part_i_values.md#37-traits)):

  ```rust,complete
  pub trait Resolve<X: Repr, V: Repr = X>: Discrete<V> {
      fn resolve<const N: usize>(drives: [X; N]) -> V;
  }
  ```

  `X` is the type a module drives into the carrier; `V` **MUST** be the `V` of the nature's `impl Discrete<V>`, what a
  reader sees (`E0203`). An `impl` whose `V` is another type, or for a continuous
  nature, is `E0203`. The drives are an array, passed by value like any other
  ([§1.4.6](part_i_values.md#14-typing-inference-and-conversion)); elaboration instantiates
  the function with `N` the number of drives a call receives, zero included
  ([§8.2.3](part_iii_structure.md#82-the-body)). The function **MUST** be of class pure
  ([§3](part_i_values.md#3-functions)). A nature may implement `Resolve` for several `X`; a
  drive picks the `impl` by the type it drives ([§5.2.15](#52-drives)).

  ```rust,complete
  pub nature AndWire;
  impl Discrete<bool> for AndWire {}
  impl Resolve<bool> for AndWire {
      fn resolve<const N: usize>(drives: [bool; N]) -> bool { drives.iter().all(|d| d) }
  }
  ```
- **§4 rule 11.** **`Nature`** is the bound that every nature satisfies; the capabilities a generic may ask of `N` are the
  bounds `Continuous`, `Conservative`, `Potential<Q>`, `Flow<Q>` and `Discrete<V>`. A module or function generic over `N` is
  checked once, in its definition, against the bounds of `N`: a probe or a carrier method that no bound of `N` gives is an
  unsatisfied bound (`E0187`), at the definition and not at an instantiation.
- **§4 rule 12.** A nature may have generic parameters with defaults:
  `nature Bit<T: Repr = bool>;`. `Bit` alone is `Bit<bool>`.
- **§4 rule 13.** Two discrete natures connect only when they are the same nature with the same arguments. Two
  continuous natures are **compatible natures** when both implement `Potential<Q>` for the same type `Q`, and, if both
  implement `Flow<R>`, for the same type `R`; two quantity types of the same spelling that are two declarations are two
  types, and the natures do not connect. The two notions of "the same nature" are the two halves of this rule: discrete
  natures connect by identity, continuous natures by the identity of their quantities. This is **exception** 2: a trait
  cannot make two types equal, and no principle absorbs it, because it is a definition of which carriers connect.

> **Resolution.** Rule 11: the design uses `N: Nature` for both generic probes and generic
> state (`Short<N>`, `idt<S>`) and never restricts it. Every nature satisfies the bound; a use
> that needs more than it is `E0187` at the definition.

> **Resolution.** Rule 13 adds the flow condition to rule 5. Without it, KCL at one node would sum flows of different
> quantities. A nature with `Flow` and one without connect on the potential alone; the node is then conservative
> ([§6](#6-continuous-carriers) rule 2) ([G.49](appendix_g_scope.md)).

> **Resolution.** Rules 3, 6, 7, 9 and 10 are retired and their numbers are not reused: the one kind of rule 6 and the
> bound `V: Repr` of rule 7 are rule 1, and the quantity attributes of rules 3 and 9 are the associated constants of
> rule 5. `E0205` is retired with rule 10 (§0.2: numbers are not reused): a nature has no `access` name, and a probe name
> is a declared function ([§6](#6-continuous-carriers)). `E0206` is retired with it: a probe on a nature without the capability is
> an unsatisfied bound, `E0187` (§6 rule 10).

> **Resolution.** The order of rule 2 is the lexicographic order of the hierarchical paths of
> the instances that hold the drives, compared segment by segment: names by code point, array
> indices numerically. The host's drive of a top-level carrier comes first. An instance with
> no `let` of its own has the name [§21](part_vi_io.md#21-metadata) rule 3 gives it. The
> drives one instance holds on one net (two of its carriers connected to it) are ordered,
> after the instance path, by the declaration order of those carriers in the instance's
> module. *(**Approved**: 2026-11-25 - user: "Essas pendencias, pode decidir tu".)*

**Dynamic semantics**

- **§4 rule 14.** A nature has no behavior of its own. What it decides is which engine
  computes its carriers and how drives combine (table above).
- **§4 rule 15.** `resolve` is called in the microstep in which any drive of the carrier
  changes ([§5.2](#52-drives)). It receives every present drive as a plain value of type `X`.
  A drive that relaxation has not yet produced is absent from what it receives
  ([§8.2.3](part_iii_structure.md#82-the-body)); absence is not a value of the type.
- **§4 rule 16.** In every analysis a discrete nature's carriers are constant during a solve,
  and a continuous nature's carriers are unknowns of the solve
  ([§16.2](part_v_execution.md#162-every-primitive-in-every-solve)).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0201` | a nature that implements both `Discrete<V>` and `Potential<Q>`, neither, `Discrete` for two `V`, `Potential` for two `Q`, `Flow` for two `Q`, or `Flow` without `Potential` | elaboration |
| [§2](part_i_values.md#2-repr) | a `V` of `Discrete<V>` that does not implement `Repr` (`E0112`) | elaboration |
| `E0203` | an `impl Resolve<X, V>` whose `V` is not the `V` of the nature's `Discrete<V>`, one for a continuous nature, or one whose `resolve` is not a pure function with one const parameter `N: usize` and the signature `fn([X; N]) -> V` | elaboration |
| `E0204` | a `UNITS` of an impl of `Potential<Q>` or `Flow<Q>` that is not a string literal, an `ABSTOL` that is not positive, or either written twice | elaboration |

> **Amendment.** (question 26, decided 2026-12-24 by delegation) §4: `E0204` is judged for every nature that a carrier of the design has; a nature no carrier has is not judged. *(PARA REVISÃO)*

**Examples**

```rust,complete
pub nature Sda;                                                          // a model's own net (§22.3, Appendix F.4)
impl Discrete<Driven> for Sda {}
impl Resolve<Driven> for Sda {
    fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) }
}
```

`std::carriers` writes its natures by capability: each quantity is a unit struct, `Bit` implements
`Discrete<T>`, each continuous nature implements `Potential<Q>` and, where it has one, `Flow<Q>`, and each probe is a
function bounded by its quantity. `Bit` alone is `Bit<bool>`.

```rust,complete
/// The potential of an electrical node, in volts.
pub struct Voltage;

/// The flow of an electrical branch, in amperes.
pub struct Current;

/// The potential of a thermal node, in kelvin.
pub struct Temperature;

/// The flow of a thermal branch, in watts.
pub struct Power;

/// The discrete carrier of a value of `T` (§5): one level per bit of `T`.
pub nature Bit<T: Repr = bool>;

impl<T: Repr> Discrete<T> for Bit<T> {}

/// The electrical nature (§4): a node with a voltage, a branch with a current.
pub nature Electrical;

impl Potential<Voltage> for Electrical {
    const UNITS: str = "V";
    const ABSTOL: f64 = 1u;
}

impl Flow<Current> for Electrical {
    const UNITS: str = "A";
    const ABSTOL: f64 = 1p;
}

/// The thermal nature (§4): a node with a temperature, a branch with a power.
pub nature Thermal;

impl Potential<Temperature> for Thermal {
    const UNITS: str = "K";
    const ABSTOL: f64 = 1m;
}

impl Flow<Power> for Thermal {
    const UNITS: str = "W";
    const ABSTOL: f64 = 1n;
}

/// A signal-flow voltage (§4): a node with a voltage and no flow.
pub nature VSignal;

impl Potential<Voltage> for VSignal {
    const UNITS: str = "V";
    const ABSTOL: f64 = 1u;
}

/// The voltage of the branch from `a` to `b`, `b` left out the reference (§14.1).
pub fn v<N: Potential<Voltage>>(a: N, b: Option<N>) -> f64 {
    potential(a, b)
}

/// The current of the branch from `a` to `b`, `b` left out the reference (§14.1).
pub fn i<N: Flow<Current>>(a: N, b: Option<N>) -> f64 {
    flow(a, b)
}

/// The temperature of the branch from `a` to `b`, `b` left out the reference (§14.1).
pub fn temp<N: Potential<Temperature>>(a: N, b: Option<N>) -> f64 {
    potential(a, b)
}

/// The power of the branch from `a` to `b`, `b` left out the reference (§14.1).
pub fn pwr<N: Flow<Power>>(a: N, b: Option<N>) -> f64 {
    flow(a, b)
}
```

## 5. Discrete carriers

A **discrete carrier** is a carrier of a discrete nature. It holds a value of its nature's
type and changes only at events. `Bit<T>` is the common one.

**Syntax**

```
signal_decl    ::= 'signal' IDENT ':' sigtype ( '=' expr )? ';'
sigtype        ::= 'flip'? path generic_args? | '[' sigtype ';' expr ']'
```

### 5.1 Declaring and reading

**Static semantics**

- **§5.1.4** `signal x: N;` declares one carrier of nature `N`. A type that is no nature, `f64`, a struct of values or a type
  parameter bound by `Repr` alone, is `E0187`, as is an array of one (a discrete signal that holds a `T` is a `Bit<T>`); a
  struct of carriers is a bundle (§7). `signal x: [N; K];` declares
  `K` carriers; `K` is a const expression.
- **§5.1.5** The initial value `= expr` has the nature's `value` type, or for an array an
  array of it. It is an expression of stage at most `param`: it reads params and constants, no
  carrier and no probe (`E0210`), and a read of an environment function (§14.4: `temperature()`, `now()`, `simparam(..)`) is
  `E0323`. A carrier with no initial value starts at `Default::default()` of its value type
  ([§3.3.4](part_i_values.md#33-uncertainty-and-absence)), as the ownership table of
  [§8.2.10](part_iii_structure.md#82-the-body) states per declaration. A type without `Default`
  requires the initial value (`E0187`), except for what §3.3.4 excepts. An initial value written
  with a `where` is checked as §5.1.11 says.
- **§5.1.6** Where a discrete carrier may be read is the placement matrix
  ([Appendix B.2](appendix_b_grammar.md)). Inside `analog` a read is an ordinary expression
  ([§3.3.6](part_i_values.md#33-uncertainty-and-absence)).
- **§5.1.7** `changed`, `prev` and `others` are the functions of the intrinsic traits `Changes<V>` and `Shared<V>` of
  `std::core` (P1.5) and apply to **one carrier**, a param name or a field or element of a carrier. On an array of carriers and on a
  bundle they are written on an element or a field: `lines[k].changed()`; applied to the array or the bundle itself they are `E0211`.
  Two receivers are not a nature type, so the engine gives their impl of `Changes<V>`: a param name (§5.3.1) and a field or element of a
  discrete carrier.
- **§5.1.11** A signal may carry a `where`: `signal code: Bit<u8> = 0 where code <= 168;`. It stands on a signal that is
  one discrete carrier of one driver holding a `bool`, an integer or an `f64`, outside generation (`E0318` on a bundle, an
  array, a node, a resolved nature or a generated signal), its commits writing the whole value. The module that declares
  it drives it: connecting it to an `out` port of an instance is `E0318`. It is a `bool` expression
  of stage `param`: it reads the committed value and what the `where` of a param reads (`E0318` when it reads anything
  else, §8.1.1). It is checked at **each commit** to the carrier, in the run, and a commit that makes it false is `E0231`;
  a false initial value is `E0231` at elaboration, judged over the params each instance has. A delayed definition (`code = x after d`) is checked when its value is
  computed, so a value the delay then cancels is judged too (**PARA REVISAO**). After a host `set` of a param the `where` reads, the first commit of the
  analysis is checked like any commit: the initial value itself, committed at `(0, 0)` (rule 5) (**PARA REVISAO**).

> **Resolution.** Rule 5: an initial value is committed at `(0, 0)` before any solve, so it
> can depend on nothing that exists over time. Rule 7 keeps the carrier methods per carrier;
> the design never applies one to an array.

**Dynamic semantics**

- **§5.1.1** Reading a carrier yields its value
  ([§3.3](part_i_values.md#33-uncertainty-and-absence)). The carrier has a value from `(0, 0)`
  on: the initial value is committed there, `= value` or `Default::default()`
  ([§16](part_v_execution.md#16-the-operating-point)).
- **§5.1.2** A discrete carrier is constant during every Newton solve. It has no derivative
  and no small-signal response around an operating point
  ([§11.1](part_iv_behavior.md#111-one-block-every-analysis)). What a commit of a real value
  carries along a trajectory is [§23.3.4](part_viii_host.md#233-gradients-across-events).
- **§5.1.3** An array of carriers reads as an array value. Storage and history of an element
  exist from its first commit, so `[Bit<u8>; 1 << 32]` costs what is written.
- **§5.1.8** An element that was never committed reads as the array's initial value for that
  element, and its `prev()` is the same value. An implementation **MUST NOT** require storage
  proportional to the declared length.
- **§5.1.9** The initial expression is evaluated with the param values in force when the
  analysis starts. A later `set` does not commit it again
  ([§9](part_iii_structure.md#9-quantities) rule 4).
- **§5.1.10** When a carrier is read, and what value a reader sees within an instant, is
  [§15](part_v_execution.md#15-time-and-the-instant): a reaction sees the values settled at its
  microstep; `analog` sees them constant for the whole solve.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0210` | an initial value of a signal or node of the wrong type or length, or one that reads a carrier or a probe | elaboration |
| `E0211` | a carrier method applied to an array of carriers or to a bundle | elaboration |
| `E0231` | the `where` of a signal is false: at a commit, naming the carrier, the value and the reaction, or for its initial value (§5.1.11) | elaboration, run |
| [§3.7](part_i_values.md#37-traits) | a signal whose type, or element type in an array, does not implement `Nature` (`E0187`, §5.1.4); a signal, an `out` port or a drive with no initial value whose value type does not implement `Default` and whose driver gives none (`E0187`, naming the carrier and `Default`; §3.3.4) | elaboration |

**Examples**

```rust,fragment
signal en:    Bit = false;               // a bool has no default: the initial value is written
signal last:  Bit<Option<u8>>;           // starts at None: Option has a default
signal count: Bit<u8> = 0;
signal level: Bit<f64> = 0.0;            // real-number modeling: piecewise constant
signal st:    Bit<Tx> = Tx::Idle;
signal lines: [Bit; 8] = [false; 8];     // eight carriers, each with its own events
signal bus:   Bit<Logic<4>> = logic("10xx");  // four-state, level by level; starts xxxx without `= ..`
signal sda:   Sda;                       // resolved: any number of drivers, no initial value of its own
```

### 5.2 Drives

A **drive** is what one module writes to one discrete carrier. Each module that writes a
carrier holds one drive of it: either one `=` definition
([§8.2](part_iii_structure.md#82-the-body)) or the commits of its reactions
([§12.1](part_iv_behavior.md#121-reactions)), never both. The carrier's value is what its
nature makes of the drives. The table of [§8.2.10](part_iii_structure.md#82-the-body) states who
drives each declared thing and what `= expr` on it means; the rules below state its rows one by
one.

A **one-driver carrier** is a carrier of a discrete nature that does not implement `Resolve`.
A **resolved carrier** is a carrier of a discrete nature that does
([§4](#4-natures) rule 8).

**Static semantics**

- **§5.2.1 One driver.** One module holds the drive: the one that declares the carrier, or,
  when the carrier is handed to an `out` port, the instance that has that port. A second drive is `E0220`, and its diagnostic names
  the nature and `Resolve`.
- **§5.2.2 Resolved.** Any module that sees the carrier may hold a drive, and the carrier
  takes any number of them, zero included. Its ports take no direction.
- **§5.2.3** `= expr` on a signal or an `out` port is the first commit of the declaring module's
  drive ([§16](part_v_execution.md#16-the-operating-point) step 2); on a resolved carrier it is
  the first commit of the declarer's drive, of type `X`. A carrier's initial value is given once,
  by its driver. For a top-level `in` port the value is the order of
  [§23.1](part_viii_host.md#231-testbenches) rule 9; for an `in` port that an instance connects,
  §8.1.7 says what its `= value` becomes. A resolved carrier whose declarer holds no drive needs
  no initial value: its value is `resolve` of its drives.
- **§5.2.4** A module **MUST NOT** hold both a definition and commits for one carrier (`E0221`).
  An element of an array of carriers is one carrier for this rule only when written as the array;
  a definition, a commit, an initial value and a connection of an array of carriers are those of
  **each element**.
- **§5.2.5** A module never writes a carrier it has as an `in` port.
- **§5.2.6** When a module passes a one-driver carrier it declares to an `out` port of an
  instance, the instance holds the drive: the declaring module then holds none, and its `signal`
  **MUST NOT** have an initial value (`E0223`, the code of an initial value given by a module that
  does not hold the drive, or given twice). An array of carriers is judged per element, as §8.2.21
  does for definitions: the instance holds the drive of the elements handed to it only, so an
  initial value is the value of the elements no `out` port holds, and is `E0223` only once every
  element is handed. *(**Approved**: 2026-11-25 - user: "Essas pendencias, pode decidir tu".)*
- **§5.2.7** `s.others()` is the function of `Shared<V>` and applies to a **resolved carrier** (the nature has an
  `impl Resolve<X, V>`): `impl<X, V, N: Resolve<X, V>> Shared<V> for N`. It gives a `V`. On a one-driver carrier there is no impl and the
  call is `E0224`.
- **§5.2.8** A one-driver carrier with no drive is allowed. It holds its initial value in every
  analysis: the one written, else the `Default` of its value type, and a type without it is
  `E0187`.

> **Resolution.** Rule 6 states who gives the initial value when the declaring module is not
> the driver: the `out` port does (`signal up: Bit;` with `out up: Bit = false`). Rule 8
> follows from "a module that never writes a carrier has no drive of it".

**Dynamic semantics**

- **§5.2.9** On a one-driver carrier the value is the drive.
- **§5.2.10** On a resolved carrier the value is always `resolve` of its present drives,
  recomputed in the microstep any drive changes, also when there is one or none. Readers,
  `changed()` and history see the resolved value.
- **§5.2.11** `s.others()` reads `resolve` of every drive but this module's own. This is how
  a bidirectional element looks through itself
  ([§22.3](part_vii_stdlib.md#223-strengths-and-ready-made-net-modules)). In a module that holds no drive of `s`, it
  equals the value of `s`.
- **§5.2.12** A drive with no `= expr` starts at `Default::default()` of the driven type; a type
  without it is `E0187` (§5.1 errors). A resolved carrier has one drive per module that can name
  it, and **each drive starts at the `Default` of its driven type**, which is the type that drive's
  `impl` of `Resolve` accepts (§5.2.15); a module that holds no drive gives none and needs none
  (§5.2.3). It is a drive from `(0, 0)` on, and `resolve` receives it. A module that never writes
  a carrier has no drive of it.
- **§5.2.13** A commit to some levels of a drive leaves its other levels as they were
  ([§12.1](part_iv_behavior.md#121-reactions)).
- **§5.2.14** In which microstep a drive takes a new value, and how commits to one level are
  ordered, is [§12.1](part_iv_behavior.md#121-reactions) and
  [§15](part_v_execution.md#15-time-and-the-instant). Where time does not advance, drives
  behave as [§16.1](part_v_execution.md#161-analyses-without-time) states.
- **§5.2.15** A drive picks its `impl` of `Resolve` by the type of the value it drives. Every
  drive of one carrier has the same `X`: two driven types on one carrier are `E0225`, naming
  both modules and both types. A drive whose type no `impl` accepts is `E0180`, naming the
  nature and the driven type; a literal that several `impl`s accept is `E0181`.

On a node, the counterpart of a drive is the module's branches ([§6](#6-continuous-carriers)).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0220` | a second drive of a one-driver carrier; the diagnostic names the nature and `Resolve` | elaboration |
| `E0221` | a definition and a commit to the same carrier in one module | elaboration |
| `E0222` | a definition or commit whose target the module may not drive ([§8.2.10](part_iii_structure.md#82-the-body)): an `in` port, a carrier it neither declares nor has as a port, a child's one-driver carrier, or anything that is not a discrete carrier | elaboration |
| `E0223` | an initial value given by a module that does not hold the drive, or given twice: for an array, over every element handed to `out` ports | elaboration |
| `E0224` | `others()` on a one-driver carrier, or on a node (a receiver with a carrier's lookup but no impl of `Shared<V>`); on a plain value the method form `x.others()` is `E0161` (no method of its type, §3.7.8) and the path form `Shared::others(x)` is `E0187` (the type does not implement the trait) | elaboration |
| `E0225` | two drives of one resolved carrier whose driven types differ | elaboration |

### 5.3 History

Every discrete carrier, and every param, keeps one previous value.

| Method | Gives |
| --- | --- |
| `s.changed()` | `Event`: `s` changed in this microstep |
| `s.prev()` | the value before the most recent change (on a resolved carrier, the previous settled value); before any change after `(0, 0)`, the initial value of a carrier and the param's own value on a param |

A value has no past; a carrier has. A discrete carrier and a param keep one previous value, read by the methods above. A
continuous carrier keeps its past in time, and the solver keeps its last iterate: they are read by **functions over the
carrier**, never by a method, and never of an expression ([§14](part_iv_behavior.md#14-core-primitives)).

**Static semantics**

- **§5.3.1** `changed()` and `prev()` are the functions of `Changes<V>` and apply to a discrete carrier and to a param (the
  engine's impl for a param name, P1.5). On a param, a change is a host `set` ([§9](part_iii_structure.md#9-quantities)).
- **§5.3.2** A node has no `prev()` and no `changed()`: the nature of a node has no `Discrete<V>`, so there is no impl, and
  the call is `E0230`. A value one step ago would depend on the step size. Its past is read through `ddt`, `delay`,
  `last_accepted` and `convolve`, which read the history of the node's potential, and through `cross` and `limit`, which read two
  successive solutions and the last Newton iterate (§14).
- **§5.3.3** Any longer memory is a signal written by a reaction. The time of the last change
  is the stdlib `since(s)` ([§22.1](part_vii_stdlib.md#221-values-and-bit)).

**Dynamic semantics**

- **§5.3.4** A carrier undergoes a **change** in a microstep when its value there differs from
  its value in the previous microstep in at least one level.
- **§5.3.5** A commit of the value the carrier already holds is not a change.
- **§5.3.6** A `Bit<f64>` changes when its levels change: `0.0` to `-0.0` is a change, the
  same NaN is not ([G.9](appendix_g_scope.md)).
- **§5.3.7** `prev()` is the whole value of the carrier before its most recent change. It is
  constant between changes.
- **§5.3.8** The initial value, written or `Default::default()`, is committed at `(0, 0)` and
  that commit is a change ([§13](part_iv_behavior.md#13-events) rule 6). Before any later
  change `prev()` equals the initial value, as a param's does. At `(0, 0)` the first commit is a change, but `rise()` and
  `fall()` do not fire: a carrier that starts high has not risen at `(0, 0)`. This is one of the definitions kept as definitions
  (item 9).
- **§5.3.9** On a resolved carrier, a change and `prev()` refer to the resolved value after
  the microstep's structure has settled
  ([§8.2.3](part_iii_structure.md#82-the-body)). Intermediate relaxation passes are not
  changes.
- **§5.3.10** No change happens in a small-signal sweep
  ([§16.2](part_v_execution.md#162-every-primitive-in-every-solve), second table).
- **§5.3.11** A param has a value from elaboration and no first commit: binding it, at elaboration or
  by a `set` made before the run, is not a change
  ([§13](part_iv_behavior.md#13-events) rule 16). Before the first `set` during a run,
  `p.prev()` equals `p`.
- **§5.3.12** The memory belongs to the carrier. The value of an expression, an `f64` bound by a `let`, a param or a
  closure's result has none: a function over a carrier (§14 rule 3a) given one is an unsatisfied bound (`E0187`), and the help
  names the signal that replaces the expression: `signal q: Tracked; potential(q) +> expr;`. Two reads of the same function over
  the same carrier read one history. The discrete side already reads so (`changed`, `prev`, `rise`, `fall` are methods of the
  carrier).

> **Resolution.** Rules 4, 5 and 7 define "changed" level by level, as the stdlib's `rise` and
> `fall` assume: a commit of the value a carrier holds is not a change, and a carrier that
> starts high has not risen at `(0, 0)`. Whether one previous value is enough stays open
> ([G.19](appendix_g_scope.md)).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0230` | `prev()` or `changed()` on a node, or on anything whose nature has no `Discrete<V>` (the receiver has no impl of `Changes<V>`) | elaboration |

## 6. Continuous carriers

A **node** is a carrier of a continuous nature; the solver computes its value. A **branch** is
a pair of nodes of one module; the module contributes to it and probes it
([§11](part_iv_behavior.md#11-analog)). A **probe** is a function that reads the potential or
the flow of a branch.

**Syntax.** A node is declared by `signal_decl` ([§5](#5-discrete-carriers)) or as a port.

| Probe | Reads | Bound |
| --- | --- | --- |
| `potential(a, b)` | the potential of any continuous nature | `N: Continuous` |
| `flow(a, b)` | the flow of a conservative nature | `N: Conservative` |
| `v(a, b)`, `v(a)` | the voltage; `b` is an `Option`, `gnd` when left out | `N: Potential<Voltage>` |
| `i(a, b)`, `i(a)` | the current, from `a` to `b` through the module | `N: Flow<Current>` |
| `temp(a, b)` | the temperature of a thermal node | `N: Potential<Temperature>` |
| `pwr(a, b)` | the power flow | `N: Flow<Power>` |
| `p.inflow()` | flow entering the module at its port `p` (Verilog-AMS `I(<p>)`) | `N: Conservative`, a port (`E0243`) |

**Static semantics**

- **§6 rule 1.** **`gnd`** is a **contextual keyword** (Appendix A): the literal of the reference node of every continuous
  nature, wherever a value name is read. It is not a global net: a model reaches any other node only through its ports. No item and no
  binding of a value takes the name: an item of any kind (a `mod` included), a port, a signal, a `let`, a param, a function or closure
  parameter, a loop variable and a pattern binding named `gnd` are `E0457`. A field and an enum variant named `gnd` stay legal: they
  are read after `.` or `::`, never as a value name. This is **exception** 13.
- **§6 rule 2.** A **signal-flow node** is a node no nature of which implements `Flow<Q>` (§4). It has
  exactly one potential driver, checked at elaboration. A signal-flow node whose driver does not read the node is
  **explicit** (rule 19).
- **§6 rule 3.** A module has one branch between two given nodes: every probe and contribution
  on `(a, b)` is that branch, and `(b, a)` is the same branch reversed. A second, independent
  branch between the same nodes goes through an internal node.
- **§6 rule 4.** Every probe is a function with a bound, and no name comes from an attribute. The two generic probes are
  `fn potential<N: Continuous>(a: N, b: Option<N>) -> f64` and `fn flow<N: Conservative>(a: N, b: Option<N>) -> f64`, declared
  `extern "intrinsic"` in `std::core`; `v`, `i`, `temp` and `pwr` are one-line functions of `std::carriers` over them,
  `fn v<N: Potential<Voltage>>(a: N, b: Option<N>) -> f64 { potential(a, b) }`. A model declares its own probe function of any
  name by the same form, and one function reads every nature whose quantity is the bound's `Q`: `Electrical`, `VSignal`
  and a voltage nature the model declares.
- **§6 rule 5.** `i(p)` is the flow of this module's branch `(p, gnd)`. `p.inflow()` is the
  total flow of all this module's branches at `p`; it needs a port (`E0243`): this is
  **exception** 9.
- **§6 rule 6.** The initial value `= expr` of a node is an `f64` expression over params and
  constants. Its meaning is [§16](part_v_execution.md#16-the-operating-point). A port of a
  continuous nature takes no `= expr` ([§8.1.7](part_iii_structure.md#81-ports-and-params)).
- **§6 rule 7.** A module probes and contributes only on its own nodes: its ports, its
  signals, `gnd`, and the `pub` nodes of its instances
  ([§8.2](part_iii_structure.md#82-the-body)). Where probes may be written is
  [Appendix B.2](appendix_b_grammar.md).
- **§6 rule 8.** Both nodes of a branch have the same nature, the one `N` of rule 4. `gnd`
  takes the nature of the other node. Compatible natures meet only through a connection
  ([§6.1.3](#61-crossing-between-kinds)).
- **§6 rule 9.** A branch is identified by the names of its nodes in the module, not by the
  nets they are connected to. A contribution to `(a, a)` is an error; a probe of it reads 0.
- **§6 rule 10.** The bound is the capability: `potential` and its functions apply to `N: Continuous` and a function over
  `Potential<Q>`, `flow` and its functions to `N: Conservative`. `inflow()` is the function of `Conserved` (P1.5) and applies to a
  port of a nature with `flow` (`impl<N: Conservative> Conserved for N`): on anything that is not a port, the call is `E0243`, the
  one condition of a carrier method that its trait bound cannot state (**exception** 9). A probe on a carrier whose nature lacks
  the capability is an unsatisfied bound, `E0187`.
- **§6 rule 11.** `gnd` is a contextual keyword (§6 rule 1). It may be passed as a connection and named in a branch. It has no
  initial value, no flow probe of its own and no `inflow()`.

> **Resolution.** `gnd` is the one name the language reserves in the name space of values; `Nature` and `str` are declarations of `std`
> (§3.4.2), and a model may shadow them like any prelude name. `E0457` is the code of an item or a binding of a value named `gnd` (§14
> rule 1). The prelude (§3.4.2) holds the standard library and is replaceable (§22).

> **Resolution.** Rule 2 counts a node as signal-flow only when every nature meeting there
> lacks `flow`. Its one potential driver is one module that contributes potential to
> `(n, gnd)`; a flow contribution to such a node is `E0413`
> ([§11](part_iv_behavior.md#11-analog) rule 11). Rule 19 does not change what a signal-flow node is, only what the solver
> holds for one whose driver is an expression of other nodes.

> **Resolution.** Rule 9: two ports of a module may be connected to one net by the parent
> (`Resistor(x, x)`). The branch still exists; a potential contribution on it then fails as a
> singular solve naming the branch, not at elaboration.

> **Resolution.** "This module's branches" in rule 5 includes the branches of the module's
> instances that end on `p`. This makes `p.inflow()` the flow entering the module, as the
> table and Verilog-AMS `I(<p>)` state ([G.59](appendix_g_scope.md)).

**Dynamic semantics**

- **§6 rule 12.** `potential(a, b)` is the potential of `a` minus that of `b`. The potential
  of `gnd` is 0. `potential(b, a) == -potential(a, b)`.
- **§6 rule 13.** `flow(a, b)` is the flow from `a` to `b` through this module's branch
  `(a, b)`: the sum of its flow contributions, or the branch unknown when it has potential
  contributions. A branch with no contribution in a solve has zero flow
  ([§11](part_iv_behavior.md#11-analog) rule 4). `flow(b, a) == -flow(a, b)`.
- **§6 rule 14.** What a probe returns in each kind of solve is the first row of
  [§16.2](part_v_execution.md#162-every-primitive-in-every-solve).
- **§6 rule 15.** In a reaction a probe reads the solution at the instant its event fired
  ([§12.1.5](part_iv_behavior.md#121-reactions)). In an event expression it is read by
  the solver ([§13](part_iv_behavior.md#13-events)).
- **§6 rule 16.** A probe is a plain `f64` ([§3.3.1](part_i_values.md#33-uncertainty-and-absence)).
- **§6 rule 17.** A probe reads what the simulator holds, and the simulator scales it where the instance has a
  multiplicity ([§8.5.6](part_iii_structure.md#85-run-settings-and-extern-modules)): the flow probe of a branch the
  instance owns (a potential contribution) reads the flow of one copy, the unknown over `M`, and what the host reads at a
  port is the total. No other probe is scaled: the run's multiplicity is otherwise read by the model.
- **§6 rule 18.** A node's value is continuous in time except at a jump, where it has a left
  and a right value ([§15.2](part_v_execution.md#152-the-jump)).
- **§6 rule 19.** A signal-flow node whose one potential contribution does not depend on the node's own potential within
  the solve ([§8.3.5](part_iii_structure.md#83-instances-inside-expressions)) is **explicit**: its potential is that
  expression, and a read of the node is a read of the expression. The solver holds no unknown and no matrix row for an explicit
  node that only its own module reads; it keeps the history of the expression for the functions that read its past in time
  (`ddt`, `delay`, `last_accepted`, `convolve`, §14), one history for the node whatever the number of its readers. `cross` reads
  the node's last two solutions and keeps one state per crossing (§14.9); `limit` keeps one last value per limiting site
  (§14.7.2a). `last_accepted(q)` has no direct dependence on `q` (§14.15.3), so a node defined from its own
  last value is explicit. A node whose contribution reads the node's own potential within the solve keeps its unknown. The test
  is the one `E0353` uses. An element of an array of nodes is a node, judged apart from the other elements: one may be explicit and
  the next keep its unknown. An explicit node has no error code of its own: the one-driver rule is rule 2
  (`E0242`, `E0413`). An explicit node is a value over time and is read by the host as any named node is, at the accepted
  solution ([§21](part_vi_io.md#21-metadata)). What the host prints of it is worked out from that solution, its small-signal
  quantities from the expression linearized there, and changes nothing the solver holds, solves, steps or records (PARA REVISAO).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0240` | a probe or contribution whose two nodes have different natures | elaboration |
| `E0241` | a contribution to a branch `(a, a)` | elaboration |
| `E0242` | a signal-flow node with no potential driver, or with more than one | elaboration |
| `E0243` | `inflow()` on something that is not a port of a nature with `flow` | elaboration |
| `E0244` | a probe or contribution on a node the module cannot reach under rule 7 | elaboration |
| [§5.1](#51-declaring-and-reading) | a node initial value of the wrong type, or one that reads a carrier or a probe (`E0210`) | elaboration |

**Examples**

```rust,fragment
signal mid:  Electrical;          // internal node
signal vout: Electrical = 0.0;    // where Newton starts; held there through a transient's operating point (§16)
```

### 6.1 Crossing between kinds

A discrete carrier is never connected to a node, and no converter is inserted implicitly.

**Static semantics**

- **§6.1.1** Crossing is a module: the stdlib `D2A`, `A2D` and `Bidir`
  ([§22.4](part_vii_stdlib.md#224-converters)).
- **§6.1.2** Inside a module, behavior crosses freely: `analog` reads discrete carriers
  ([§3.3.6](part_i_values.md#33-uncertainty-and-absence)), and events and reactions probe.
- **§6.1.3** A carrier connects to a port only when their natures are the same discrete
  nature or compatible continuous natures ([§4](#4-natures) rule 13).

**Dynamic semantics**

- **§6.1.4** A discrete carrier that `analog` reads is a constant of each solve. Its change
  is a jump ([§15.2](part_v_execution.md#152-the-jump)).
- **§6.1.5** A reaction that probes makes its instant a time point
  ([§17.2](part_v_execution.md#172-steps)).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0250` | a discrete carrier connected to a port of a continuous nature, or the reverse | elaboration |
| `E0251` | a carrier connected to a port of a different discrete nature, or of an incompatible continuous nature | elaboration |

## 7. Bundles

A `struct` whose fields are carriers is a **bundle**: a carrier type, not a value. Fields of a
one-driver nature have directions, written from the producer's side; other fields have none. A
bundle has no behavior with time, and may have functions ([§3.1](part_i_values.md#31-impl)).

**Syntax**

```
struct_field   ::= attrs 'pub'? dir? IDENT ':' ( type | sigtype ) ( '=' expr )?   // carrier fields make a bundle; `= expr` on an `in` or `out` carrier field only (rule 10)
dir            ::= 'in' | 'out'
sigtype        ::= 'flip'? path generic_args? | '[' sigtype ';' expr ']'
```

**Static semantics**

A **view** is the way one module sees a bundle: which of its one-driver fields it drives.

| Use | Written |
| --- | --- |
| producer view | `tx: Stream<T>` |
| consumer view, every direction reversed | `rx: flip Stream<T>` |
| observer view, every field an input | `in s: Stream<T>` |
| internal bundle | `signal a: Stream<T>;` |
| connection | a bundle carrier, or a literal `Cell { wl: wl[r], bl: bl[c] }` |

- **§7 rule 1.** Every field of a bundle is a carrier, an array of carriers, or a bundle. A
  `struct` that mixes carrier fields and value fields is an error.
- **§7 rule 2.** A field of a one-driver nature (a discrete nature that does not implement
  `Resolve`) **MUST** have `in` or `out`. A field of any other nature, a resolved one
  included, **MUST NOT** have a direction.
- **§7 rule 3.** In the producer view the module drives the `out` fields and reads the `in`
  fields. `flip` swaps `in` and `out` on every one-driver field, nested bundles included. The
  observer view makes every one-driver field an input.
- **§7 rule 4.** Fields without a direction are the same in every view.
- **§7 rule 5.** A field whose type is a bundle is written plain, or with `flip` to reverse
  it. It takes no `in` and no `out`.
- **§7 rule 6.** `flip` applies to a bundle type only. `out` on a bundle port is an error.
- **§7 rule 7.** `signal a: Stream<T>;` declares every carrier of the bundle. The declaring
  module drives none of its one-driver fields unless it writes them; it connects a producer
  to a consumer.
- **§7 rule 8.** A bundle literal names every field once. Each field is given a carrier of
  that field's nature, or a nested literal. The literal is written only as a connection.
- **§7 rule 9.** A **bundle is a reference**, an elaboration value (P2.1): it is not carried, committed or stored where a
  `Repr` value is required (`E0112`), and it does not implement `Repr`. A param of bundle type is a bound param value of T1
  row 8, whose content stage must be at most `param`, so a bundle is no param value (`E0321`): a bundle is passed by a port
  (P2.10). A bundle is a function parameter and a function result as any reference is; an operand of an operator reads its
  value (P2.8), and a bundle has none, so it is `E0264` there. A bundle is not the type argument of a nature.
- **§7 rule 10.** A bundle signal or port has no initial value: **`= expr` on a bundle port is
  `E0264`**. A field's initial value comes from its driver ([§5.2.3](#52-drives)), or from the
  field's own declaration: an `in` or `out` carrier field may carry `= value` after its type,
  `out valid: Bit = false`, `in ready: Bit = false`. It is the initial value of the carrier the
  field becomes on the side that drives it: the producer's port leaf for an `out` field, the
  `flip` consumer's port leaf for an `in` field, and a bundle signal's leaf for either (the signal
  carries the field whoever drives it), which holds for a bundle signal alone and for each element of an array of bundles. The leaf on the reading side is an input and takes none.
  The value is the field declaration's, not the port's. A field of a value `struct`, a nested
  bundle field (its own fields carry theirs) and a field with no direction take none (`E0261`). A
  side that commits a field it drives needs one, as it needs one on any `out` port of a type with
  no `Default` (`E0187`, whose help names the field with the direction its `struct` writes). On
  the connection of a bundle, the initial value of a field follows the rule of its carrier (the
  table of §8.2.10). *(**Approved**: 2026-11-25 - user: "Essas pendencias, pode decidir tu".)*
- **§7 rule 11.** A bundle may be generic, and may be an array element:
  `[flip Stream<T>; N]`.
- **§7 rule 12.** Fields are reached with `.`: `tx.valid`, `c.bl`. Each field is a carrier
  with the rules of [§5](#5-discrete-carriers) or [§6](#6-continuous-carriers). Carrier
  methods apply to a field, not to the bundle.
- **§7 rule 13.** A function takes a bundle as a reference (§3 rule 7). Through it every field is read-only, whatever the
  view.

> **Resolution.** Rules 1, 5, 6, 8 and 10 close the cases the use table leaves open: mixed
> structs, directions on nested bundles, what a literal's fields may be, and initial values.
> A bundle that needs extra ports is an open item ([G.4](appendix_g_scope.md)).

**Dynamic semantics**

- **§7 rule 14.** A bundle has no semantics of its own in any analysis. Each field behaves as
  the carrier it is. Passing a bundle to a port connects each field to the field of the same
  name.
- **§7 rule 15.** The one-driver rule ([§5.2.1](#52-drives)) is checked field by field after
  views are applied: each one-driver field has at most one module that sees it as `out`.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0260` | a `struct` that mixes carrier fields and value fields | elaboration |
| `E0261` | a one-driver field without a direction, or a direction on any other field; an initial value on a field that is no `in` or `out` carrier of a bundle | elaboration |
| `E0262` | `flip` on something that is not a bundle; `out` on a bundle port; `in` or `out` on a nested bundle field | elaboration |
| `E0263` | a bundle literal with a missing, repeated or unknown field, or a field that is not a carrier of the field's nature | elaboration |
| `E0264` | a bundle given an initial value, or used where a value of a `Repr` type stands (an operand, a param, a carried or committed value) | elaboration |

**Examples**

```rust,complete
struct Stream<T: Repr> { out valid: Bit, in ready: Bit, out data: Bit<T> }
struct Diff { p: Electrical, n: Electrical }
struct Cell { in wl: Bit, bl: Electrical }

impl<T> Stream<T> {
    pub fn beat(self, clk: Bit) -> Event { clk.rise() && self.valid && self.ready }
}
impl Diff {
    pub fn vd(self) -> f64 { v(self.p, self.n) }
}
```
