# Part IV. Behavior

Behavior with time is written in blocks attached to a module. An `analog` block is solved; a
`digital` block reacts to events. Events are values. What only the simulator can provide is the
core of §14.

**Terms defined here:** behavior block, `analog` block, `digital` block, contribution, branch kind,
selector, switch branch, operating-point variable, small-signal rule, noise source, reaction, commit,
transport delay, event, guard, core primitive.

Error codes of this part: `E04xx`. Rule citations and error tables follow §0.2.

---

## 10. Behavior blocks

A **behavior block** attaches time-dependent behavior to a module: `analog<G> for M<G> { … }` or
`digital<G> for M<G> { … }`.

**Syntax**

```
behavior_block ::= 'analog'  names? 'for' path generic_args? '{' ( stmt | contribution )* '}'
                 | 'digital' names? 'for' path generic_args? '{' digital_item* '}'
names          ::= '<' IDENT ( ',' IDENT )* '>'
digital_item   ::= reaction | gen<digital_item>
gen<X>         ::= attrs 'for' pat 'in' expr '{' X* '}'
                 | attrs 'if' expr '{' X* '}' ( 'else' ( '{' X* '}' | gen<X> ) )?
reaction       ::= attrs 'on' expr '{' ( stmt | commit )* '}'                      // expr has type Event
contribution   ::= attrs expr '+>' expr ';'                                         // left side: a probe
commit         ::= attrs place '<-' expr ( 'after' expr )? ';'
place          ::= path ( '[' expr ']' | '.' IDENT )*                           // a carrier, an element or a field of one
```

| Block | Holds | Runs | Writes |
| --- | --- | --- | --- |
| `analog` | statements: `let`, `if`, `match`, calls, `+>` | at every Newton iteration of every analysis | branches, with `+>` |
| `digital` | reactions and generation | when their events fire | discrete carriers, with `<-` |

|  | contract | structure | without time | with time |
| --- | --- | --- | --- | --- |
| values | `trait` | `struct`, `enum` | `impl` | — |
| hardware | bundle (`struct`) | `module`, `nature` | `impl` | `analog for`, `digital for` |

**Static semantics**

- **§10 rule 1** Generic names follow the block keyword; bounds come from the module.
- **§10 rule 2** A block sees every port, param, signal and `let` of its module, and the `pub` items of
  its instances (§8.2.8).
- **§10 rule 3** `analog` and `digital` are keywords only before `for` or `<`.
- **§10 rule 4** A module **MAY** have any number of blocks of each kind. Blocks of one kind act as
  one, in source order. Source order decides the order of reactions (§12.1.2); for `analog` it is
  not observable, because contributions add.
- **§10 rule 5** A block **MUST** be in the file of its module (§3.4). The path names a module that is
  not `extern` (§8.5.7).
- **§10 rule 6** A block repeats the generic names of its module: the `names` list **MUST** hold
  the module's generic parameter names, the same names in the same order, and the path's generic
  arguments **MUST** be exactly those names. A block for one specialization is not expressible.
  A header that declares a name (a bound, `const`) is `E0403` too. *(PARA REVISÃO)*
- **§10 rule 7** Each block is its own scope for locals. A local of one block is not visible in
  another. What blocks share is a named expression of the body (§8.2). A parent reads a top-level
  `let` of a child's `analog` block at `inst.analog.name` (§8.2.8; PARA REVISÃO, SM-29).
- **§10 rule 8** `contribution` is a statement of an `analog` block and of every nested block inside
  it. `commit` is a statement of a reaction body and of every nested block inside it. Neither
  appears anywhere else, nor inside a closure or a `fn`. `<-`, `+>`, `on` and
  `signal` written in a block or body that is not theirs, a module body included, are `E0404`;
  inside a `fn` body, a closure in it included, the code is `E0121`. A module body holds no
  expression statement either (a call such as `bound_step(dt);` or `emit("s");`, `E0404`). A statement of an
  `analog` block, at any depth outside a closure, MUST NOT compute a value and throw it away (`E0404`):
  `v(z) == 0.5 * v(z) + k;` contributes nothing. A statement stands when its value is `()` or `!`, when it is an
  `Event` (§13 rule 10), when it is `e?`, an assignment or a loop, or when it is a call that writes a record,
  bounds the step, places a module or panics, itself or through what it calls (a function value whose source is
  not known counts). An operation that can fault (§1 rule 11: an index, an integer division or remainder, a shift,
  `unwrap`) is a value like any other. The value of an `if`, a `match` or a block written as a statement is judged
  through its tail values. `let _ = e;` discards on purpose, and runs `e` for its fault. `bound_step` is a
  function (§14.10): where it may be called is the class of its namespace (§14 rule 2).
- **§10 rule 9** A block places no item in the netlist. Signals, params and named instances are
  declared in the body. A placement inside a block is an anonymous instance of the module (§8.3.4).

> **Resolution.** §10 rule 6: the names are the module's own, repeated in order, so that a block
> reads as the module reads and covers every instantiation. A block never renames a generic.
> The source design shows only this form.

> **Resolution.** §10 rule 7 reads "act as one" as ordering, not as one lexical scope. The body's `let`
> is the stated way for blocks to share a computation.

> **Resolution.** §10 rule 8: the grammar lists `contribution` and `commit` at the top level of their
> blocks. Every example nests them under `if`, `match` and `for`, so they are statements at any
> depth (Appendix B.3.4).

**Dynamic semantics**

- **§10 rule 10** An `analog` block is evaluated in every solve of every analysis (first table of
  §16.2). A `digital` block acts only at instants (second table of §16.2).
- **§10 rule 11** A module with no block has only the behavior of its definitions and instances.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0401` | a block whose path names no module of the same file | elaboration |
| `E0402` | a block for an `extern` module | elaboration |
| `E0403` | generic names that do not match the module's generic parameters, a header that declares one included (§10 rule 6) | parse; elaboration |
| `E0404` | a well-formed statement in a block or body of the wrong kind: `<-` or `on` in `analog`; `+>` in `digital` or a reaction; `signal` in `analog`, a reaction or a closure outside a `fn`; `<-`, `+>`, `on`, `signal` or an expression statement in a module body, and a statement of an `analog` block whose value nothing reads (§10 rule 8). Inside a `fn` body `E0121` is the code reported (§3 rule 6). A `+>` or `<-` inside an expression is `E0907`. A call of `bound_step` in a reaction body is `E0450` (§14.10.1) | parse; type check |

---

## 11. Analog

An **`analog` block** is straight-line code evaluated at every Newton iteration, with no memory
between iterations. The past comes from instances and from discrete carriers.

A **contribution** is the statement `probe +> x;`. It adds `x` to the flow or to the potential of
a branch. The **kind** of a branch in a solve is *potential* when it receives at least one potential
contribution in that solve, and *flow* otherwise. The **selector** of a contribution is the
conjunction of the conditions of the `if` and `match` arms that enclose it.

**Static semantics**

- **§11 rule 1** `i(a, b) +> x;` adds `x` to the branch's flow. `v(a, b) +> x;` adds `x` to its
  potential, which makes the branch a potential source with its flow as an unknown. Contributions
  add, from anywhere in the module. The flow of a branch that has no potential contribution is the
  sum of every flow contribution to it, wherever the read stands, in a loop or a `match` arm or
  holding a `ddt` included; a contribution that depends on the flow of its own branch, read directly
  or through the flow of another such branch, is a cycle with no unknown in it (`E0353`).
- **§11 rule 3** **A branch's kind is constant during a solve.** For a branch that has a potential
  contribution anywhere in the module, the selector of every contribution to it, potential or flow,
  **MUST** depend only on what is constant during a solve: params, discrete carriers and the
  environment (§14.4), `now()` and `is_static()` included. A selector that depends on a probe,
  or on a result that reads a node, is an elaboration error. The check is made per instance, after
  operands are substituted (§8.3.9).
  - When the selectors of a branch depend on params only, its kind is fixed at elaboration, and
    those params are structural (§8.1.2). A selector whose value the params of the instance decide
    whatever the solve holds (`p && s` with `p` false, `p || s` with `p` true, `p` on either side, through
    `!` and `let`) is one that depends on params only, and the params that can decide it are structural.
    Where `p` is the right operand, the selector is decided only if the left one writes no record and
    cannot fault; otherwise it stays a selector of the run. An operand that reads only which variant a param
    holds (§8.1.2) decides by the variant, and the variant is structural: `given.is_some() && held` is false whatever
    the solve holds for an instance that does not give `given`, and is a selector of the run for one that does. An
    operand that reads what the variant carries decides nothing: that param would be structural by its value, one body
    for each, and no `set` of it. *(PARA REVISÃO)*
  - A call of a function whose body reads nothing but its arguments (no probe, no environment
    read, no module and no function value, and only functions of which the same holds) depends
    on what its arguments depend on: `r.is_some()` depends on `r` only. *(PARA REVISÃO,
    pending user review)*
  - A name bound by a `let`, of the module's body or of an `analog` block, depends on what its value depends on, unless a
    statement assigns it. Of a composite, only the part that is read counts: with `let card = Card { rate: rate, area: area };`,
    `card.rate` depends on `rate` only, and so does `f(card)` where the body of `f` reads `card.rate` alone. *(PARA REVISÃO,
    pending user review)*
  - Of an `if` or a `match` whose selector the params decide, only the arm those params choose counts for what a name depends
    on, through `let`s and called functions. *(PARA REVISÃO, pending user review)*
  - A fixed potential branch whose contributions are all the constant zero merges its two nodes.
    It keeps a flow unknown only if the module probes that flow, directly or through `inflow()`.
  - Every other potential-capable branch keeps its flow unknown.
- **§11 rule 5** Everything is differentiated automatically with respect to every probe, through
  function calls, operands and results. An `if` on a probe chooses between expressions, never
  between kinds (§11 rule 3). How smooth the model is there is the author's business.
- **§11 rule 6** Every named `let` of an `analog` block is an **operating-point variable**: the host
  reads it by path after an analysis, at `<instance>.analog.<name>` and, when it shadows no item of its module, at
  `<instance>.<name>` too (§21 rule 5; PARA REVISÃO, SM-24). A parent reads the same variable at
  `inst.analog.name` (§8.2.8; PARA REVISÃO, SM-29), and at no other path.
- **§11 rule 7** An `analog` block has no reactions. Events on analog quantities are written in
  `digital` (§13).
- **§11 rule 8** The left side of `+>` **MUST** be a call of `potential` or `flow`, or of a probe function over them (§6 rule 4), with one or two
  node arguments. `p.inflow()` is not a contribution target.
  The right side is an `f64` expression.
- **§11 rule 9** Each node of the left side **MUST** be `gnd`, a continuous port or signal of the
  module, a field or element of one, or a `pub` node of one of its instances (§8.2.8). The branch
  is this module's own, whoever declares the nodes.
- **§11 rule 10** The two nodes **MUST** differ. `(b, a)` is the branch `(a, b)` reversed (§6):
  `i(b, a) +> x` is `i(a, b) +> -x`.
- **§11 rule 11** A flow contribution needs a nature with a `flow`. A node of a nature without one
  takes potential contributions only, from exactly one module (§6).
- **§11 rule 12** An `analog` block holds value statements (`let`, assignments to locals,
  `if`, `match`, `for`, calls, `bound_step` among them, §14.10), contributions and `emit` (§19). A loop that
  contains a contribution, a placement or a site (a `ddt`, a `noise`, a `limit`, a `delay`, a `delay_within`, a `convolve`, a `last_accepted`, an `ac_stim`)
  **MUST** have a constant trip count (§8.3.4); it is unrolled, one copy per iteration, and each copy is a site of its own. So
  **MUST** a loop whose `ddx` reads its own result through what the loop carries (§14.2.3). `bound_step` is not one of them: a loop of
  any trip count may call it, and the cap is the smallest `dt` its passes ask for (§14.10.2).
  The index of an array of nodes folds in each copy (`E0188`): it reads the variables of the loop, params, constants and the
  `let`s of these that no statement assigns, `let other = 1 - end;` among them. *(PARA REVISÃO, pending user review)*
- **§11 rule 13** `analog` reads a discrete carrier like any expression (§3.3.6): a carrier of
  `bool`, an integer, a float or an enum is read directly, and a `Logic` through a function that
  returns an `f64` or a `bool`. The same holds for the operands of `noise` and the arguments
  other than the carrier of the functions over a carrier (§14 rule 3a), wherever they stand.
- **§11 rule 14** There is no indirect contribution. An implicit equation is the row of an internal
  node (the `Nullor` example).

> **Resolution.** §11 rule 3 extends the selector rule to the flow contributions of a branch that can
> be a potential branch. Otherwise the kind would depend on a probe through the flow side (G.58).

> **Resolution.** §11 rule 3: a zero-potential branch is merged only when no flow probe of it exists.
> A probed short keeps its flow unknown, like any potential source.

> **Resolution.** §11 rule 10 rejects a branch from a node to itself. §11 rule 12 requires a constant trip
> count around a contribution, as §8.3.4 does around a placement.

> **Amendment.** (question 58, decided 2026-12-24 by delegation) §11 rule 12: an `ac_stim` in a loop with no constant trip count is `E0416`, as any other site; a `bound_step` there is allowed, and the cap is the smallest step the passes ask for (§14.10.2). *(PARA REVISÃO)*

> **Resolution.** §11 rule 13 applies §3.3.6 to the operands of the four solver-evaluated core
> modules even when the placement is in a body `let`.

**Dynamic semantics**

- **§11 rule 2** *Static:* a branch that gets potential contributions in some solves and flow
  contributions in others is a **switch branch**: `v(a, b) +> 0.0` is a short, `i(a, b) +> 0.0` is
  open. *Dynamic:* a branch gets either potential or flow contributions in one solve, never both.
  The kind is decided at the start of the solve from the selectors. A solve in which both kinds
  are enabled fails naming the branch (`E0418`); when the selectors are params only, the failure
  is an elaboration error (`E0415`).
- **§11 rule 4** A branch with no contribution in a solve has zero flow.
- **§11 rule 15** The block is executed at every Newton iteration with probes reading the current
  iterate. Locals do not persist between iterations.
- **§11 rule 16** A branch's equation in a solve, with `Σ` over the contributions enabled in it and
  `x` the contribution's value:

  | Kind | Equation | Unknown added |
  | --- | --- | --- |
  | flow | flow of the branch `= Σ x`, entered in the rows of both nodes | none |
  | potential | `potential(a, b) = Σ x` | the branch flow |

- **§11 rule 17** Per kind of solve, a contribution's right side is evaluated with every primitive in
  its column of §16.2:

  | | Equilibrium solve | Transient step | Jump solve (§15.2) | Small-signal sweep |
  | --- | --- | --- | --- | --- |
  | the block | executed each iteration | executed each iteration | executed each iteration | linearized, not executed |
  | a contribution `x` | `x` with `ddt` terms 0 | `x` with `ddt` as the derivative | `x` with `ddt` as the derivative of the step that reads the jump | `Σ ∂x/∂probe · response`, plus `ac_stim` and `noise` terms |
  | a branch's kind | from the selectors, `is_static()` true | from the selectors | from the selectors after the change | from the selectors under the sweep's flags (§11.1.4) |

- **§11 rule 18** A change of kind happens only between solves. A discrete carrier or param that
  flips a selector is a jump (§15.2); the solve after it uses the new kind.
- **§11 rule 19** A non-finite contribution fails the solve (§17.1).
- **§11 rule 20** `emit` in `analog` runs at every evaluation, rejected iterations and steps included
  (§19 rule 3). It does not run in a small-signal sweep.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0410` | the left side of `+>` is not a potential or flow probe of a branch (§11 rule 8) | elaboration |
| §6 | a contribution node the module may not use (`E0244`) or whose nature misses the bound of the probe (`E0187`); a branch from a node to itself (`E0241`) | elaboration |
| `E0413` | a flow contribution on a nature without `flow` (§11 rule 11) | elaboration |
| `E0414` | a selector of a potential-capable branch depends on a probe (§11 rule 3) | elaboration |
| `E0415` | potential and flow contributions to one branch both enabled, the selectors being params only (§11 rule 2) | elaboration |
| `E0418` | potential and flow contributions to one branch enabled in one solve (§11 rule 2) | run |
| `E0416` | a contribution, a placement (§8.3.4), a site (a `ddt`, a `noise`, a `limit`, a `delay`, a `delay_within`, a `convolve`, a `last_accepted`, an `ac_stim`; §8.3.6), or a `ddx` that reads its own result through what the loop carries (§14.2.3), or a function value whose body belongs to the code that calls it (§14.2.1), inside a loop whose trip count is not a constant (§11 rule 12) | elaboration |
| `E0417` | the right side of `+>` is not `f64` | elaboration |
| §6 | a second potential driver of a signal-flow node (`E0242`) | elaboration |
| §17.1 | a non-finite value in a solve (`E0507`) | run |

**Examples**

```rust
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }     // `signal q: Charge;` in the module
analog for Inductor  { flux(phi) +> l * i(p, n); v(p, n) +> ddt(phi); }     // `signal phi: Flux;` in the module

module Switch(a: Electrical, b: Electrical, in ctl: Bit) {}
analog for Switch {
    if ctl { v(a, b) +> 0.0; } else { i(a, b) +> 0.0; }
}

/// Two nodes made one: with no selector the kind is fixed, and the nodes merge at elaboration.
pub module Short<N: Continuous>(a: N, b: N) {}
analog<N> for Short<N> {
    potential(a, b) +> 0.0;
}

/// An equation is a row: a nature whose "flow" is the residual gives it the right tolerance.
nature Servo;
impl Potential<Voltage> for Servo { const ABSTOL: f64 = 1u; }
impl Flow<Voltage> for Servo { const ABSTOL: f64 = 1u; }

/// The residual of the row of `a`: the flow of a `Servo`.
fn err<N: Flow<Voltage>>(a: N, b: Option<N>) -> f64 { flow(a, b) }

/// Ideal op-amp (nullor): drives vout so that v(inp, inn) == 0.
module Nullor(inp: Electrical, inn: Electrical, vout: Electrical) { signal x: Servo; }
analog for Nullor {
    err(x) +> v(inp, inn);  // the row of x carries the equation, tested against 1 µV
    v(vout) +> v(x);        // v(x) is the free unknown
}

/// Two coupled inductors: coupling is inside one module, which writes only its own branches.
module Coupled(p1: Electrical, n1: Electrical, p2: Electrical, n2: Electrical) {
    l1: f64; l2: f64; k: f64 where k.abs() <= 1.0;
    let mu = k * (l1 * l2).sqrt();
    signal phi1: Flux;
    signal phi2: Flux;
}
analog for Coupled {
    flux(phi1) +> l1 * i(p1, n1) + mu * i(p2, n2);
    flux(phi2) +> l2 * i(p2, n2) + mu * i(p1, n1);
    v(p1, n1) +> ddt(phi1);
    v(p2, n2) +> ddt(phi2);
}
```

| Branch | Selector depends on | Kind | Flow unknown |
| --- | --- | --- | --- |
| `Switch (a, b)` | the carrier `ctl` | chosen per solve: a switch branch | kept |
| `Short (a, b)` | nothing | potential, fixed; nodes merged | none |
| `Diode (a, ai)` (§18), `match rs` | the param `rs`, structural | fixed at elaboration; merged when `rs` is `None` | none when merged |
| `idt (y, gnd)` (§8.3) | `reset`, `ic`, `is_static()` | chosen per solve | kept |

Coupling among any number of separate inductors goes through a port: each inductor has a
`Magnetic` node (potential: magnetomotive force, flow: flux rate) and a core module connects them.

### 11.1 One block, every analysis

An **analysis** is one run the host asks of an elaborated design: `Analysis::Dc`, `Analysis::Transient`, `Analysis::Ac`, `Analysis::Noise`, or
a host procedure over them (§16.3). One `analog` block serves every analysis. What each primitive is in each kind of solve is one table
(§16.2). `analysis(a)` tells the block which analysis and which solve it is in.

**Static semantics**

- **§11.1.1** `Analysis` is a closed enum of `std::core` with four variants, written with their enum:
  `Analysis::Dc`, `Analysis::Transient`, `Analysis::Ac`, `Analysis::Noise` (a model that wants the bare
  names writes `use std::core::Analysis::*;`). `fn analysis(#[stage(const)] a: Analysis) -> bool` is an environment
  function (§14.4). A solve is not an analysis: `fn is_static() -> bool` tells an equilibrium solve.

  | | True during | Constant during an analysis |
  | --- | --- | --- |
  | `analysis(Analysis::Dc)`, `analysis(Analysis::Transient)`, `analysis(Analysis::Ac)`, `analysis(Analysis::Noise)` | the whole of that analysis, its operating point included | yes |
  | `is_static()` | an equilibrium solve: a `Dc` point and every operating point, all its rounds, but in an analysis run at a transient's last instant (§16.4 rule 2). False in a transient step, a jump and a small-signal sweep | no: it names a solve, not an analysis |
  | `is_operating_point()` | an equilibrium solve of an operating point, all its rounds: the one of `op` and the one a transient, an AC or a noise analysis starts from. It is true only where `is_static()` is, so an analysis run at a transient's last instant has none (§16.4 rule 2). False at every point of a DC sweep, in a transient step, a jump and a small-signal sweep; so `is_static() && !is_operating_point()` is a point of a DC sweep run alone, the solve where ngspice's models report 0 for what they report at `.op` (PARA REVISÃO, SC28, 2026-12-22; the last instant, 2026-12-23) | no: it names a solve, not an analysis |

- **§11.1.2** Every other analysis a host offers is built by the host from these solves. The model
  sees the kind it is built from (§16.3).

**Dynamic semantics**

- **§11.1.3** In a reaction, the solve is the one whose solution the reaction reads. So
  `is_static()` holds there exactly at the instants of an operating point or a `Dc` point that
  §16.4 rule 2 does not except.
- **§11.1.4** **The small-signal rule.** A small-signal sweep linearizes the equations the
  `analog` blocks execute *under the sweep's own flags* (`is_static()` false, `ddt(a)` read as
  `jω·v(a)`), at the solution and discrete state it is taken around. That is the operating point's
  solution and state or, in a periodic analysis (§16.3), those of each point of a periodic
  transient. Nothing else is said about the sweep.
- **§11.1.5** Consequences of §11.1.4, not further rules:

  | Construct | In the operating point | In the sweep |
  | --- | --- | --- |
  | a switch branch | the kind its selector gives with `is_static()` true | the kind its selector gives with `is_static()` false |
  | `idt` with an `ic` | held at `ic` | `1/jω` |
  | a capacitor held at an initial voltage (`CapIc`, §16) | a potential source | a capacitor |
  | a discrete carrier | its settled value | constant: no response |
  | `delay(a, td)` | `v(a)` | `exp(−jω·td)·v(a)` |

- **§11.1.6** A sampled system that has a small-signal response around an operating point states
  it: under `!analysis(Analysis::Transient)` it writes the same transfer with `delay`. `zi_nd` (§22.2) is written
  this way, which gives `H(exp(jωT))` in `Ac` and `Noise` and `H(1)` in `Dc` (Verilog-AMS LRM 2.4 §4.5.12).
- **§11.1.7** Around a periodic trajectory a real-valued carrier carries the perturbation
  committed to it, and event times move (§23.3.4). Every sampled system then has a response with
  nothing written: `SampleHold` (§12.1) has its zero-order-hold response.
- **§11.1.8** **A noise source is an instance** of `noise` (§14.8). One instance read in two
  contributions is fully correlated. Two instances are independent. The name only groups sources in
  reports.
- **§11.1.9** In `Noise`, every operator applies its small-signal response to a noise result, as
  to any signal: with `n` the noise the potential of `a` carries, `ddt(a)` is `jω·n`, `delay(a, td)` is `exp(−jω·td)·n`, a `laplace_*` filter is
  `H(jω)·n`. Partly correlated noise is one instance read along two paths.

One point is open: whether "constant during an analysis" in §11.1.1 needs a row for a periodic
analysis (G.36).

**Examples**

```rust,fragment
let n = noise(4.0 * BOLTZMANN_CONSTANT * temperature().unwrap_or(AMBIENT_TEMPERATURE) / r, "thermal");
i(a, mid) +> n;
i(mid, b) +> -n;          // fully correlated
```

Induced gate noise is `n` in the drain and `ddt(q)` in the gate, with `charge(q) +> c * n;`: one source, two paths.

### 11.2 Bounded state

A state that must stay inside `[lo, hi]` is held at the bound by a switch branch, turned on by a
crossing and off when the drift turns back. The pattern uses §11 rule 3 and §13 only; it adds no rule.
It is exact, unlike a window function. With `v` and `i` of a branch, it is the ideal diode.

**Examples**

```rust,complete
module Bounded(p: Electrical, n: Electrical) {
    hi: f64 = 1.0;
    signal xs: State = 0.0;                 // stdlib nature, order one: pos and rate (§22.2)
    signal at_hi: Bit = false;
    signal excess: Tracked;
    signal falling: Tracked;
    let drift = v(p, n) * 1e-3;             // shared by both blocks
}
analog for Bounded {
    potential(excess) +> pos(xs) - hi;
    potential(falling) +> -drift;
    if at_hi { pos(xs) +> hi; } else { rate(xs) +> ddt(xs) - drift; }
}
digital for Bounded {
    on above(excess) { at_hi <- true; }
    on above(falling) && at_hi { at_hi <- false; }
}
```

| Instant | What happens | Rule |
| --- | --- | --- |
| `pos(xs)` reaches `hi` | the crossing is located; `at_hi <- true` | §13 rule 5, §17.3 |
| next microstep | `at_hi` applies; `analog` reads it: a jump; the branch becomes a potential source at `hi` | §15.2, §11 rule 18 |
| `drift` goes negative | the second crossing fires under its guard; `at_hi <- false` | §13 rule 1 |
| next microstep | a jump; `pos(xs)` is a `ddt` state and stays at `hi`; integration resumes | §15.2.1 |

---

## 12. Digital

A **`digital` block** holds reactions and generation (`for`, `if` over params, §8.2.7). It writes
discrete carriers only. It cannot contribute.

**Static semantics**

- **§12 rule 1** Generation in a `digital` block follows §8.2.7. Each unrolled reaction is a reaction
  of its own, in unrolling order.
- **§12 rule 2** A `digital` block holds no statement outside a reaction.

### 12.1 Reactions

A **reaction** `on ev { body }` runs `body` once, to completion, when the `Event` `ev` fires. A
**commit** `q <- x;` is a write to this module's drive of a discrete carrier that applies at a
later microstep.

| Statement | Meaning |
| --- | --- |
| `q <- x;` | commit: applies at the next microstep |
| `q <- x after d;` | applies `d` later; `d <= 0` is the next microstep |
| `bits[3] <- true;` `mem[a] <- d;` `st.n <- 3;` | commits one element or field: those levels only |
| `let x = …;` | a local |
| `emit(…)`, or a function that calls it | output (§19) |

**Static semantics**

- **§12.1.7** The target `place` of a commit **MUST** name a discrete carrier, or an element or
  field of one, that this module may drive. The table of §8.2.10 applies unchanged.
- **§12.1.8** Within one module, a carrier driven by commits has no definition (§5.2, §8.2.20).
- **§12.1.9** The committed expression's type **MUST** be the value type of the levels the `place`
  names.
- **§12.1.10** The head of `on` **MUST** have type `Event` (§13). A `bool` alone is not an event.
- **§12.1.11** A reaction body holds value statements (`let`, assignments to locals,
  `if`, `match`, loops, calls), commits and `emit`. It holds no placement (§8.3.4), no
  contribution and no definition. It reads named results of the body.
- **§12.1.12** A reaction body **MAY** probe and read the environment (§14.1, §14.4). It **MAY** read `ddt` of a carrier: the
  derivative in the solution at the instant its event fired (§14.5.4, §12.1.5). A named expression it reads is evaluated at its
  instant (§8.2.25).
- **§12.1.13** The delay of `after` is an `f64` expression in seconds, evaluated when the commit is
  made.
- **§12.1.14** A statement, for §12.1.4, is one `commit` of one elaborated reaction of one
  instance. Copies made by generation are different statements. A loop in a reaction body runs one
  statement several times.

> **Resolution.** §12.1.14 fixes the identity of "the same statement" under generation and loops.

> **Resolution.** A condition of a reaction that whether a param is given decides (§8.1.2) is decided when the body is
> elaborated, as a branch selector is (§11 rule 3). A reaction whose body does nothing then is no part of the elaborated
> body, unless its trigger is observed by itself: it makes a time point (a `cross`, whose located crossings are time
> points, §17.3; a guard that probes, §17.2 rule 2) or it can fault. An `at`, a `changed()` and a `settle()` make no time
> point (§17.2 rule 2). *(PARA REVISÃO)*

**Dynamic semantics**

- **§12.1.1** **Reads see the past.** Every read sees the values at the start of the microstep,
  after its definitions settled. The commits of a microstep apply together.
- **§12.1.2** **The last write wins.** Commits to one level of a drive that apply in the same
  microstep are ordered by the instant they were made, then by source order (statement order in a
  reaction, reaction order in the module's blocks), then by execution order of one statement. The
  last one is the value. Every writer of a drive is in one module (§5.2), so the order is visible in
  one file. Different levels never interact: two reactions that write different fields of one
  carrier compose.
- **§12.1.3** **Modules never race.** Between modules there is nothing to order: a one-driver
  carrier has one writer, and `resolve` sees the drives in a fixed order (§4).
- **§12.1.4** **Delays are transport, per statement.** A commit made for time `T` removes the
  pending commits *of the same statement* to that level due at or after the new commit's due
  instant, then waits. In one
  statement a shorter delay overtakes a longer one, and the statement's schedule is always its
  latest decision about each future time. Different statements never cancel each other: their
  commits meet only when they apply, under §12.1.2. `p <- true; p <- false after w;` is a pulse in
  either order. This behavior is the **transport delay**.
- **§12.1.5** **Probes read the latest solution at the instant** the event fired: at `(t, n)`,
  the solution at `t`, solved in §15 step 1 on the left value (§15 step 3.3). A reaction that probes makes its instant a time point of
  the solver (§17.2). A function over a carrier (§14 rule 3a) read there reads
  what §14 gives it for a reaction (§14 rule 7; §14.5.4, §14.7.5, §14.14.9, §14.15.9).
- **§12.1.6** **A reaction never suspends.** It runs to completion at its instant. A sequence over
  time is visible state (§12.2).
- **§12.1.15** A reaction runs at most once per microstep, however many of the events in its head
  fired.
- **§12.1.16** The order in which the reactions of one microstep run is not observable through
  carriers, by §12.1.1. The order of their records is §19.
- **§12.1.17** A commit applies at microstep `n + 1` of its instant, or at microstep 0 of the
  instant `d` later, with `d` rounded to the tick (§15). A commit made from the `settle` phase is
  due at microstep 0 of the next time point (§15).
- **§12.1.18** A commit that changes a level of the carrier's value fires `changed()` in the
  microstep where it applies (§13). A commit that leaves the value as it was fires nothing.
- **§12.1.20** A delay of `+inf` never comes due. A `NaN` delay is a run error.
- **§12.1.21** Per analysis, reactions and commits follow the second table of §16.2. Where time
  does not advance, a commit with a positive delay is never due and is dropped when the analysis
  ends (§16.1.3).

- **§12.1.22** A discrete carrier that `analog` reads and a commit changes makes a jump (§15.2).
  Along a trajectory a commit of a real value carries the sensitivity of the expression committed
  (§23.3.4).

> **Resolution.** §12.1.2 adds "then by execution order" for one statement run several times in one
> reaction. §12.1.15, §12.1.18 and §12.1.20 state what the source design leaves implicit.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0430` | the head of `on` is not of type `Event` (§12.1.10) | elaboration |
| `E0432` | a commit whose type differs from its target's (§12.1.9) | elaboration |
| `E0433` | a delay that is not `f64` (§12.1.13) | elaboration |
| `E0434` | a statement outside a reaction in a `digital` block (§12 rule 2) | parse |
| `E0435` | a `NaN` delay (§12.1.20) | run |
| §5.2 | a commit target this module may not drive (§12.1.7; `E0220`, `E0222`); a carrier with both a definition and commits in one module (`E0221`) | elaboration |
| §8.3 | a placement in a reaction body (`E0350`) | elaboration |
| §15 | a microstep loop that never goes quiet (`E0501`) | run |

**Examples**

```rust,complete
module Counter(in clk: Bit, out count: Bit<u8> = 0, out full: Bit = false) {}
digital for Counter {
    on clk.rise() {
        count <- count + 1;
        full  <- count == 254;      // reads the old count
    }
}
module SampleHold(vin: Electrical, vout: Electrical, in clk: Bit) { signal held: Bit<f64> = 0.0; }
digital for SampleHold { on clk.rise() { held <- v(vin); } }
analog for SampleHold { v(vout) +> held; }
```

A doc comment or an attribute goes before a reaction, as before any other item of a `digital`
block:

```rust,complete
module Latch(in d: Bit, in en: Bit, out q: Bit = false) {}
digital for Latch {
    /// Copies `d` to `q` when `en` rises.
    on en.rise() { q <- d; }
}
```

A `clk` that starts high has not risen at `(0, 0)` (§13 rule 6, §22.1), so `Counter` does not count
that start. A model that wants an action at the start writes it with `init()` (§22.1).

Transport per statement, for `phi1 = clk after if clk { gap } else { 0.0 };` (D.6), a delayed
definition and therefore one statement (§8.2.4):

| Instant | `clk` | Commit made | Pending after it |
| --- | --- | --- | --- |
| `t0` | rises | `true` for `t0 + gap` | `true @ t0 + gap` |
| `t1 < t0 + gap` | falls | `false` for the next microstep of `t1` | `false @ t1`; the pending `true` is removed (time `≥ t1`) |

### 12.2 Sequences

There is no `wait` and no `sleep` in a model. A sequence over time is written with its state in the
open: a carrier that counts the steps and an `at` for the next one. A bench writes its stimulus
this way (§23.1); a sequence that waits on the running design from outside is the host's (§23).
This section adds no rule.

**Examples**

```rust,complete
/// Sends one byte, MSB first, SPI mode 0.
module SpiMaster(out sclk: Bit = false, out mosi: Bit = false, out cs_n: Bit = true, in miso: Bit) {
    half: f64 = 50n;
    byte: u8 = 0xA5;
    signal k: Bit<u5> = 0;                         // half periods done
}

digital for SpiMaster {
    on at(1u + k as f64 * half) && k <= 16 {        // re-armed when k changes
        match k {
            0  => { cs_n <- false; mosi <- (byte >> 7) & 1 == 1; }
            16 => { sclk <- false; cs_n <- true; }
            _ if k % 2 == 1 => { sclk <- true; }
            _  => { sclk <- false; mosi <- (byte >> (7 - k / 2)) & 1 == 1; }
        }
        k <- k + 1;
    }
}
```

---

## 13. Events

An **event** is a value of type `Event`: something that fires at instants. `on` takes an `Event`. `Event` is an intrinsic struct of
`std::core` (P1.3) with no `Repr`, so a value of it is an elaboration value (P2.1): its leaves are the sources that make it,
`cross`, `at`, `s.changed()` and `settle()` (P2.2).

| Primitive | Fires when |
| --- | --- |
| `s.changed()` | `s`, a discrete carrier or a param, changed in this microstep |
| `at(t: f64)` | time reaches `t` |
| `cross(a, b: Option<N>, ttol: Option<f64>, etol: Option<f64>)` | the potential of the branch from `a` to `b` goes from `≤ 0` to `> 0` between two successive solutions; located by the solver when the two are time points |
| `settle()` | once per time point, after the instant has gone quiet (§15) |

A **guard** is the right operand of `&&` whose left operand is an `Event`.

**Static semantics**

- **§13 rule 3** An event is named in the module body, `let up = above(over);`, and every use of the name
  is the same event. Two placements with equal arguments are two instances (§8.3.3); they fire
  together.
- **§13 rule 7** Every other event is a function returning `Event` (§3), or a module with an `Event`
  result when it keeps state: `clk.rise()`, `s.beat(clk)`, `init()`, `every(t0, period)`,
  `above(a)`, `absdelta(a, d)`.
- **§13 rule 8** `Event` has no `Repr`. It is an elaboration value (P2.1): it may be bound by a `let`, assigned, passed,
  returned, stored in an aggregate, matched, chosen by an `if` or a `match` and named as a type in a signature, as any value
  may (P2.7), and the host cannot `set` one (P2.10). It is never **carried or committed**: a carrier of type `Event`, a
  commit of an `Event` where the type is not `bool`, and an `Event` as the payload of a carried value are `E0441` (`E0112`
  for any other elaboration value). Where an `Event` is chosen at run time, the selector (P2.2) is the run-time datum; the
  head of an `on` that makes structure needs one leaf (T1 row 4, P2.4; `E0133`).
- **§13 rule 9** Inside a guard, and in the body of a reaction, a subexpression of type `Event` reads as a `bool` (rule 2), by the
  second rank of the lookup: `on d.changed() && en && !en.changed()`. Elsewhere `!` on an `Event` and `bool && Event` are
  `E0180` (rule 1).
- **§13 rule 10** `cross` is an intrinsic function of `std::core` over a carrier with an `Event` result (§14.9); `at` is an
  intrinsic module with an `Event` result, placed where a module is placed (T1; §8.3.4): in a module body, in a `let`, in an
  expression, in an `analog` block and in the body of a `fn` whose result is `Event`, which places it where it is called; a call of
  such a `fn` from a body that admits no placement is `E0350`, as is an `at` written in a reaction body (*PARA REVISÃO, pending user
  review*). `cross` places nothing, so it stands where a
  probe and an `Event` stand, `a.rise()` of a discrete carrier among them. `E0443` is retired. `settle()` is a core function with an `Event` result (§22.8.1); the
  bare name `settle` is that function, `fn() -> Event`, and no event (`E0430` as the head of an `on`); `s.changed()` is a
  core method of the trait `Changes<V>` (P1.5).
- **§13 rule 11** The argument of `at` has stage at most `discrete` (it is declared `#[stage(discrete)]`, Appendix B.2.1, row 5): no probe, no `now()`, no
  `freq()`, no `gmin()`, no `source_scale()`, no `is_static()`, no `is_operating_point()`, no result of `last_accepted`. The stage is judged where the
  excess is written or reached through a function, a `let` or an operand: after operands are substituted, the instance
  is checked as if the caller's expression were written there (§8.3.9). The code is `E0188`; the message names the chain.
- **§13 rule 12** The first argument of `cross` is a carrier or a node of a nature `N: Continuous`, with an optional second for a
  branch: it crosses the potential, `a - b`. A threshold, a difference with a constant and a quantity that is not a potential (a
  flow, a function of probes) are a signal first, and `cross` is taken of it: `on cross(inp, inn) { out <- true; }` is the
  comparator of two nodes, `signal over: Tracked; potential(over) +> v(inp) - threshold;` and `on cross(over)` the comparator of a
  threshold; a falling crossing of `over` is `cross` of a signal that holds `-over`. An `f64` expression in the place of the
  carrier is `E0187`. Its tolerances are rule 21; with one carrier they are passed by name, `cross(over, ttol: 1p)`, since a
  positional value after `a` binds `b` (§3.2.7, §3.2.8).
- **§13 rule 13** `changed()` applies to a discrete carrier, an element or field of one, a bundle
  field, and a param. A node has none (§5.3).
- **§13 rule 14** `settle()` is combined with `&&` and `||` like any event: the impls of rule 1 serve it, so `settle() || ev` is
  `Event || Event` and fires in the settle phase of a time point, or when `ev` fires in a microstep. The phase in which a reaction
  ran decides when its commits are due (§12.1.17).
- **§13 rule 21** **`cross` tolerances are `param` values.** The `ttol` and `etol` of `cross` are `#[stage(param)]` parameters
  of the intrinsic function: an expression there has stage at most `param` (a constant, a param, a function of them). A carrier,
  a probe or an `analysis`-stage read (`temperature()`, `simparam(..)`) is `E0188`, written there or reached through a function,
  a `let` or an operand (Appendix B.2.1, row 5). A `None` (a left-out argument) uses the default (§17.3). A value that is
  not finite and positive and is known at elaboration is `E0510` at elaboration; a param the host set to such a value is
  `E0510` in the run. They are `param` values like any: a host `set` of a param they read takes effect as every `set` does
  (§23.1).
- **§13 rule 22** **Where `a.rise()` is refused, `cross` gets the code `a.rise()` gets.** `cross` and the edges of a discrete
  carrier (`rise`, `fall`, `changed`) are `Event` values and are read alike: where an `Event` is read as a `bool` outside a guard
  and a reaction body (rule 2) the code is `E0441`, for `cross(a)` as for `a.rise()`; where `!` or `bool && Event` is written
  outside them it is `E0180`, naming the missing impl (rule 1); a position that admits less than `discrete` gives both its own
  code (P4.4). `cross` has no code of its own for a position. Its stage is `continuous` where an edge's is `discrete`, so a
  position that admits `discrete` and not `continuous` (a definition, row 12; the argument of `at`, row 5) refuses `cross` alone,
  with the code of that position (`E0336`, `E0188`). A `let` of an `analog` block that holds nothing but a `cross` names its event,
  as it names that of an `at` *(PARA REVISÃO)*. In a reaction body or a guard `cross` is read as a `bool`, "it fired in this
  microstep" (rule 2): every crossing written in a design, in a `fn` or a reaction body included, is located by the solver whether
  or not an `on` waits on it (§14.9), so the read is true exactly at the instants that crossing is located.

> **Amendment.** (question 64, decided 2026-12-24 by delegation) §13 rule 22: a `settle` reaction is the exception to the last sentence: a `cross` read there is false (Part V §15). *(PARA REVISÃO)*

> **Resolution.** §13 rule 9 extends "an event used as a `bool`" from reaction bodies to guards. The
> stdlib monitor `Stable` (§22.5) is written this way.

> **Resolution.** §13 rule 11 reads "`now()` is not an input" as a prohibition, together with probes:
> an `at` time is recomputed only when a carrier or param changes, exactly as a definition is
> (G.50). The same stage list now states it (P4.1).

> **Resolution.** §13 rule 14 gives `settle() || ev` a meaning instead of rejecting it.

> **Resolution.** §13 rule 2 reads an event as a `bool` in the value of a commit too: in a reaction
> `on up || dn { q <- up; }`, the `Comparator` of this section, commits whether `up` fired in this
> microstep onto a carrier of `bool`. §13 rule 8's "never committed" is
> an `Event` committed where a type other than `bool` is expected (`E0441`): the commit holds the
> `bool` that rule 2 reads, never an `Event`.

> **Resolution.** Rule 21 settles the tolerances toward what the solver reads: a crossing has one pair of values for
> the run. The earlier sentence of §17 that let a tolerance be a discrete carrier ("a tolerance the discrete side has not
> written yet has its carrier's initial value") is removed, so no rule reads a carrier at the operating point's first solve.
> `E0323` is not used: it is the code of an `analysis`-stage read in a declaration; a `cross` tolerance is an argument of a
> function, which no other row of Appendix B.2.1 covers.

**Dynamic semantics**

- **§13 rule 1** *Static:* `||` and `&&` are the functions of the traits `LogicalOr` and `LogicalAnd` of `std::traits` (§3.7, H.10):
  `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is `LogicalAnd::logical_and(a, || b)`. `std` implements them for
  `bool` (in MSL, so short-circuit is the body of the impl), `impl LogicalOr for Event` (type `Event`) and
  `impl LogicalAnd<bool> for Event` (type `Event`); a model may implement them for its own types. So `a || b` has type
  `Event` when both operands do, and `ev && c` has type `Event` when `ev` does and `c` is a `bool`. `!` has no impl on
  `Event` and `bool && Event` has none: outside a guard and a reaction body (rule 9) each is `E0180` naming the missing
  impl, and `E0440` is retired. A `bool` alone is not an event. *Dynamic:* `a || b` fires in a microstep when either fires. `ev && c` fires when `ev`
  fires and `c` is true; `c` is called in that microstep and reads what the reaction would read (§12.1.1, §12.1.5). When the
  guard is false the reaction does not run, and no guard is neither true nor false (§3.3.5, §3.3.8). The spec states no rule of
  its own for `||` and `&&`: each is a call of a `std` trait (EXC-01 AC 2).
- **§13 rule 2** Inside a reaction body or a guard an `Event` is a reference-like elaboration value that **reads** as a `bool`: it says
  whether it fired in this microstep. `!en.changed()` and `a.rise() || busy` have their `bool`
  meaning there (§13 rule 9). The read takes the second rank of the method lookup of §3.7.8 (the candidates of `Event` first, then those of `bool`). Where an `Event` is read as a `bool` outside a guard and a reaction body the code is `E0441`.
- **§13 rule 4** **`at` fires once for each value of its argument.**
  1. It is armed at `(0, 0)`, after the initial values settle, with its argument's value, rounded
     to the tick by rule T2 of §15. A value outside the tick range, `+inf` and a NaN included, is `E0502`, which names the
     instance, the `at` and the instant (§15 Errors).
  2. It is re-armed when the carriers and params in the argument change its value.
  3. A time already past does not fire. A time equal to the
     current one fires at the next microstep. A later time is a scheduled time (§17.2).
  4. `at` never fires, and is never armed, in an analysis without time (§16.1.3): `op`, `dc` and
     the operating point of `ac`. In the operating point of a transient it is armed as step 1 says.

  The argument is any `f64` expression of stage at most `discrete` (rule 11); a `let`, an `if` and a `match`, one that binds the payload of an `Option` included
  (`at(match d { Some(t) => t + 1n, None => 1n })`), are expressions like any, and `at` is
  armed at the value of the whole expression and re-armed when a carrier or param it reads changes.

  A periodic event is an `at` re-armed by a count: the stdlib `every(t0, period)` (§22.1).
- **§13 rule 5** **`cross` compares successive solutions**, whatever separates them:

  | The two solutions are | `cross` |
  | --- | --- |
  | two time points of a transient | located by the solver (§17.3); fires at the located instant, rounded up to a tick (§15) |
  | two time points a jump separates (§15.2) | not located: fires at the time point of the step that reads the change, at microstep 0 after that step's solve (§15 step 1), never before the change (§15.2.4) |
  | two rounds of an operating point (§16 step 4) | fires in the round that follows |
  | two points of a sweep (§16.1.2) | fires at the later point |

  It fires when the potential was `≤ 0` in the earlier solution and is `> 0` in the later. It has no
  direction argument: a falling crossing of the branch from `a` to `b` is `cross(b, a)`, either is `cross(a, b) || cross(b, a)`
  (rule 12 gives the form of a single carrier). It
  cannot fire on the first solution of an analysis. A guard made only of discrete carriers also tells the solver not to locate the crossing
  while the guard is false: for a `cross` under `ev && c` this is what the `LogicalAnd<bool> for Event` impl calls (rule 1).
- **§13 rule 6** **The first commit is a change.** At `(0, 0)` every initial value, written or
  `Default::default()`, is committed (§16 step 2, §5.3.8) and that commit is a change of every
  carrier. So `changed()` fires there for every carrier. `rise()` and `fall()` do not: a carrier
  that starts high has not risen (§22.1). Level-sensitive logic and asynchronous resets are right
  from time 0 because they read the level, and a model that wants an action at the start writes
  `init()`.
- **§13 rule 15** `s.changed()` fires in the microstep in which the value of `s` changed: by a commit
  that applied (§15 step 3.1) or by a definition or `resolve` that settled (§15 step 3.2). On a
  resolved carrier it follows the resolved value. On an element or field it follows those levels.
- **§13 rule 16** `p.changed()` on a param fires at the instant a host `set` during a run changes it
  (§9 rule 4). It does not fire at `(0, 0)`.
- **§13 rule 17** `settle()` fires once per time point, after the microstep loop has gone quiet (§15 step
  4). Its reactions read the final state. Their commits do not reopen the loop: they are due at
  microstep 0 of the next time point.
- **§13 rule 18** An event fires in a microstep or does not; firing is a `bool` (`fired(k)`, rule 2). Two events that
  fire in one microstep are simultaneous, and a reaction tells them apart under §13 rule 2.
- **§13 rule 19** Per analysis, every event follows the second table of §16.2.

- **§13 rule 20** Along a trajectory, a located event moves with the params, and an `at` time moves by
  its own derivative (§23.3).

> **Resolution.** §13 rule 4 step 1 states the initial arming. With step 3, `at(0.0)` in a transient
> fires at `(0, 1)`, inside the operating point's instant, as §15 also states.

> **Resolution.** §13 rule 16: a param has a value from elaboration, so it has no first commit and no change at
> `(0, 0)`, also when a `set` made before the run bound it (§5.3.11, §16 step 2; G.52).

**The start is said three ways, none of them a rule of its own.**

| Need | Written | Mechanism |
| --- | --- | --- |
| once per analysis | `init()` (§22.1) | a carrier whose first commit is its only one (§13 rule 6) |
| through the whole operating point, every round | the guard `is_static()` | §11.1.1 |
| a crossing that is right at time 0 | `above(a)` (§22.2) | `cross(a) \|\| (init() && potential(a) > 0.0)` |

Any of them is restricted to an analysis with a guard: `init() && analysis(Analysis::Transient)`.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0441` | an `Event` read as a `bool` outside a guard or a reaction body (`cross(a)` included); an `Event` committed where the type is not `bool`, or carried (§13 rule 8) | elaboration |
| §12.1 | a `bool` as the head of `on` (`E0430`) | elaboration |
| §5.3 | `changed()` or `prev()` on a node (`E0230`) | elaboration |
| §13 rule 1 | `!` on an `Event`, `bool && Event`, outside a guard or a reaction body (`E0180`) | elaboration |

**Examples**

```rust,complete
/// Comparator, right from the operating point: the event says which way it went.
module Comparator(inp: Electrical, inn: Electrical, out q: Bit = false) {
    ttol: f64 = 1p;
    signal over: Tracked;
    signal under: Tracked;
    let up = above(over, ttol);
    let dn = above(under, ttol);
}
analog for Comparator { potential(over) +> v(inp, inn); potential(under) +> -v(inp, inn); }
digital for Comparator { on up || dn { q <- up; } }

/// Three-state phase detector: two events in one reaction, each tested as a bool.
module Pfd3(in fref: Bit, in fvco: Bit, out up: Bit, out dn: Bit) {
    signal state: Bit<i2> = 0;
    up = state == 1;
    dn = state == -1;
}
digital for Pfd3 {
    on fref.rise() || fvco.rise() {
        let s = state;
        if fref.rise() && s < 1 { s += 1; }    // which one fired?
        if fvco.rise() && s > -1 { s -= 1; }   // both at once: up first, then down
        state <- s;
    }
}
```

```rust,complete
/// Water heated through a thermal port boils at 100 °C: the event changes the state,
/// the state changes the contribution.
#[derive(Repr, PartialEq)]
enum Phase { Liquid, Boiling, Vapor }

/// Energy, in joules.
struct Energy;

nature Heat;
impl Potential<Energy> for Heat { const UNITS: str = "J"; const ABSTOL: f64 = 1m; }
impl Flow<Power> for Heat { const UNITS: str = "W"; const ABSTOL: f64 = 1n; }

/// The heat stored in the water: a signal-flow nature, whose tolerance bounds the step of its `ddt`.
nature Stored;
impl Potential<Energy> for Stored { const UNITS: str = "J"; const ABSTOL: f64 = 1e-14; }

module Water(t: Thermal) {
    mass: f64 = 1.0;     // kg
    tb:   f64 = 373.15;  // K
    cl:   f64 = 4.18k;   // J/(kg·K)
    cv:   f64 = 2.01k;
    hv:   f64 = 2.26M;   // J/kg
    pub signal phase: Bit<Phase> = Phase::Liquid;
    signal liquid_heat: Stored;
    signal vapor_heat: Stored;
    signal superheat: Tracked;
    signal vaporized: Tracked;
    let ph = phase;
    let absorbed = idt::<Heat>(pwr(t), 0.0, reset: ph != Phase::Boiling);   // energy since boiling began
}

analog for Water {
    potential(liquid_heat) +> mass * cl * temp(t);
    potential(vapor_heat) +> mass * cv * temp(t);
    potential(superheat) +> temp(t) - tb;
    potential(vaporized) +> absorbed - mass * hv;
    match ph {
        Phase::Liquid  => { pwr(t) +> ddt(liquid_heat); }
        Phase::Boiling => { temp(t) +> tb; }                 // held; the heat vaporizes
        Phase::Vapor   => { pwr(t) +> ddt(vapor_heat); }
    }
}

digital for Water {
    on above(superheat) && phase == Phase::Liquid { phase <- Phase::Boiling; }   // also at time 0 if hot
    on above(vaporized) { phase <- Phase::Vapor; }
}
```

`Water`'s branch `(t, gnd)` is a switch branch selected by a `Bit`, as §11 rule 3 requires. What
happens to `temp(t)` at the instant the phase changes is the jump rule (§15.2).

```rust,complete
/// A comparator whose crossing tolerances are params the host may set; the time tolerance is a param, never a carrier.
module Window(inp: Electrical, out hit: Bit = false) {
    ttol: f64 = 1p;
    etol: f64 = 1u;
    signal over: Tracked;
    let up = cross(over, ttol: ttol, etol: etol);   // both are param values (rule 21)
}
analog for Window { potential(over) +> v(inp) - 0.5; }
digital for Window { on up { hit <- true; } }
```

`cross(over, ttol: v(inp), etol: etol)` with a probe as `ttol` is `E0188`, and so is a `let` that reads a carrier passed as
`etol` (§13 rule 21).

---

## 14. Core primitives

A **core primitive** is what only the simulator can provide. Everything else is the standard
library (§22), written in the language over this section.

| Primitive | Kind | Meaning | Earliest stage of the result; latest stage an input admits | § |
| --- | --- | --- | --- | --- |
| `potential`, `flow`, `v`, `i`, `temp`, `pwr`, `charge`, `flux` and every probe function over them; `p.inflow()` | `fn` | probes (§6) | `continuous` | 14.1 |
| `ddx(e, probe)` | `fn` | partial derivative | `linearized`; wherever the module computes a run-time value, a reaction excepted (§14.2.1) | 14.2 |
| `ac_stim(mag, phase: Option<f64>)` | `fn` | small-signal stimulus | `linearized`; where `ddx` is (§14.3.1) | 14.3 |
| `temperature()`, `simparam(name) -> Option<f64>`, `analysis(a)` for an analysis kind | `fn` | environment, constant during an analysis | `analysis` | 14.4 |
| `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`, `is_operating_point()` | `fn` | environment of the solve (§16.2) | `solve` | 14.4 |
| `ddt(a, b: Option<N>)` | `fn` over a carrier `N: Continuous` | time derivative of the potential of the branch; its history is the carrier's (§5.3.12) and a state of the jump rule (§15.2) | `continuous` | 14.5 |
| `delay(a, td, order: Option<DelayInterpolation>, b: Option<N>)` | `fn` over a carrier | the potential of the branch as it was `td` ago | `continuous`; `td` at most `analysis`, `order` `const` | 14.6 |
| `delay_within(a, td, max, order: Option<DelayInterpolation>, b: Option<N>)` | `fn` over a carrier | the potential of the branch as it was `td` ago, `td` limited to `max` | `continuous`; `max` at most `analysis`, `order` `const` | 14.6 |
| `limit(a, f, seed: Option<f64>, b: Option<N>)` | `fn` over a carrier | the potential of the branch with its Newton step bounded (§18) | `continuous` | 14.7 |
| `noise(psd, name: Option<str>)` | module | noise source | `continuous` | 14.8 |
| `convolve(a, second_integral, steady, response, reltol: Option<f64>, abstol: Option<f64>, b: Option<N>)` | `fn` over a carrier | the potential of the branch convolved with a kernel over its accepted history | `continuous`; `second_integral`, `steady`, `response`, `reltol`, `abstol` at most `analysis` (Appendix B.2.1, row 5) | 14.14 |
| `last_accepted(a, b: Option<N>)` | `fn` over a carrier, result `Option<f64>` | the potential of the branch at the last accepted time point | `solve` | 14.15 |
| `cross(a, b: Option<N>, ttol: Option<f64>, etol: Option<f64>)` | `fn` over a carrier, result `Event` | located event (§13) | `continuous`; `ttol` and `etol` at most `param` | 14.9 |
| `at(t)` | module, result `Event` | scheduled event (§13) | its argument at most `discrete` | 14.9 |
| `s.changed()`, `settle()` | method, `fn`, result `Event` | (§13) | `discrete` | 14.9 |
| `bound_step(dt)` | `fn` | the next step is at most `dt` | `linearized`; where `ddx` is (§14.10.1) | 14.10 |
| `emit(…)` | `std` function | output (§19) | emits; legal in reactions and `analog` (Appendix B.2.1, rows 22 and 23) | 14.11 |
| `include_str(…)` | `std` function | the text of a file, read at elaboration (§20) | `const` argument | 14.11 |
| `s.prev()`, `s.others()` | methods | history, drives | `discrete` | 14.12 |

The column is **derived**: each cell is the `#[stage(S)]` of the declaration in `std::core` (P4.5), and the position that
admits that stage is a row of Appendix B.2.1 (P4.3). A call's stage is the later of that stage and the stage of each input
whose parameter writes no limit, the receiver of a method included (§22.8 rule 1): `s.changed()` is `discrete` over a
discrete `s`, and later when `s` reads later. The namespaces `std::core::{solve, analog, structure}` stay as names and
carry no meaning. A position that admits less than a primitive's stage reports the position's code, written there or reached
through a function (P4.4).

Each `fn` and each module of the table is declared in `std::core`
([Part VII §22.8](part_vii_stdlib.md#228-core-primitives)) and is `extern "intrinsic"`: a function (§3 rule 10) or a module
(§8.5.17) whose declaration states its signature and its stages, and whose contract is this section. The prelude re-exports
them. A function over a carrier is declared like `potential` (`N: Continuous`) and places nothing (rule 3a). Examples of the declarations (P4.5): `#[stage(solve)] fn now() -> f64;`
`#[stage(analysis)] fn temperature() -> Option<f64>;` `#[stage(linearized)] fn ddx<P: Probe>(e: f64, probe: P) -> f64;`
`module at(#[stage(discrete)] t: f64) -> Event {}`
`#[stage(continuous)] fn cross<N: Continuous>(a: N, b: Option<N>, #[stage(param)] ttol: Option<f64>, #[stage(param)] etol: Option<f64>) -> Event;`
`#[stage(continuous)] fn ddt<N: Continuous>(a: N, b: Option<N>) -> f64;`
`#[stage(solve)] fn last_accepted<N: Continuous>(a: N, b: Option<N>) -> Option<f64>;`.

**Static semantics**

- **§14 rule 1** There is no core name: `gnd` is a keyword (Appendix A), so no item and no binding takes it, and `r#gnd` is the
  name. `Nature` and `str` are no longer core names: they are intrinsic declarations of `std::core` (P1.3) and a model
  shadows them as it shadows any prelude name (§3.4.8; P1.8). The functions and modules of the table are declared in `std::core`
  (§22.8) and are library items: a model's own item of the same name shadows one as it shadows any imported item (§3.4.8), with no
  privilege lent to it by the name; the compiler knows a `std` item by the identity of its declaration, never by its spelling (P1.7). A probe function is declared like any function (§6 rule 4).
- **§14 rule 2** A core `fn` follows §3: a function that calls one is callable only where that
  primitive is allowed.
- **§14 rule 3** A core module is an intrinsic module of `std` (P1.2): `noise` and `at`. It follows §8.3.1 to §8.3.5 and no other rule (§8.3.6).
  It takes no param block, has no `pub` items, and an alias cannot target it (`E0380`; exception 3). A placement of one is an
  instance like any (P5.3): bound by a `let` it has the name of the `let`; otherwise it is anonymous, with the path component
  `<module>#[<k>]` the host reads (§21 rule 3). Its result is a named value that the placer may read any number of times (P5.4).
- **§14 rule 3a** **A function over a carrier places nothing.** The functions over a carrier are `ddt`, `delay`, `delay_within`,
  `last_accepted`, `convolve`, `limit` and `cross`; a rule that says "a function over a carrier" means these seven. They are intrinsic
  functions (§3 rule 10), bounded by `N: Continuous` as `potential` is; their first parameter and `b` name a branch as a probe's
  nodes do. They add no instance and no path, and stand in a `fn`, a closure and a reaction body wherever a probe stands. An `f64`
  expression in the place of the carrier is `E0187` (§5.3.12). Over a node that a run-time condition chooses, each call reads the
  past of the node chosen, as a probe of it reads that node's potential *(PARA REVISÃO)*.
- **§14 rule 4** An expression's stage says where a call of a core function may stand (P4.1): the environment functions of stage
  `analysis` stand in every run-time position and in a position that admits `analysis`; those of stage `solve` stand where a
  position admits `solve` (not in a definition, §8.2.5, nor the argument of `at`). No environment function stands in a `const`
  context (§8.1.21).
- **§14 rule 5** The operands of `noise`, and the arguments of the functions of rule 3a other than the carrier
  (the `td` of `delay_within`, the kernel of `convolve`, the `f` and `seed` of `limit`), are expressions read by the solver, of any stage up to `linearized` (Appendix B.2.1,
  row 20 in a module body, row 23 in `analog`; §14.2.1) or the earlier stage row 5 gives. A position takes any
  expression of its type and stage: `let`, `if let`, `match`, loops, a call of any function and an `Option` binding are legal
  wherever a block is (P3.6). A `Logic` reaches one through a function (§11 rule 13). `idt(e)` takes any `f64` expression and adds
  no unknown for it. The carrier is not an operand: a quantity that is not the potential of one is first a signal
  (§5.3.12), whose contribution takes any expression of a contribution, `ddx` and `ac_stim` included.

**Dynamic semantics**

- **§14 rule 6** The first table of §16.2 is the consolidated per-solve definition of every
  primitive. §14.1–§14.10 cite its rows, restate one only to add detail, and add what a
  reaction reads. Where they differ, §16.2 governs.
- **§14 rule 7** A continuous core result read in a reaction, a guard or an event argument has the
  value it has in the solution that context reads (§15 step 3.3): the solution at `t`, solved in
  §15 step 1 on the left value, also in `on settle()`.
- **§14 rule 8** State of a core module advances only on accepted steps (§17.2.4) and is restored by
  a rejected one (§17.2.3). It is kept by an analysis run at a transient's last instant (§16.4).
- **§14 rule 9** A core module's state advances whatever run-time control flow surrounds its placement (§8.3.14), and an `if`
  or `match` whose condition has stage `const` elaborates only the arm taken (P3.7): the instance of the other arm does not
  exist and has no state. A condition of a later stage keeps every arm, so every instance in it advances. Its operands
  are evaluated at every accepted solution for that purpose. **The history of a function over a carrier is the carrier's**: it
  advances at every accepted solution whether or not a call of the function executes, and a call under an untaken branch reads
  it and adds nothing.

> **Resolution.** §14 rule 3 and §14 rule 4 bound what "follows rules 1–5" and "everywhere" mean. §14 rule 9 makes §8.3.14
> concrete for modules the simulator implements, by the conditional class of P3.3.

**Errors (all of §14)**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0450` | an expression of stage `linearized` in a reaction body, written there or reached through a function or a `let` (Appendix B.2.1, row 22; §14.2.1); `emit` is `E0601`. A `linearized` read in a definition is `E0336` (Appendix B.2.1, row 12). *(PARA REVISÃO: the reaction is the one position kept, SM-23, user-approved 2026-12-22)* | elaboration |
| `E0451` | the second argument of `ddx` is not a potential or flow probe of a branch (§14.2.2) | elaboration |
| `E0452` | whether an optional input of an intrinsic item is given is not settled before the run (§8.1.2) | elaboration |
| `E0453` | `delay` with `td < 0`, or `max` not positive | run |
| `E0454` | `noise` with a negative or non-finite `psd` in a `Noise` sweep | run |
| §17 | an invalid `bound_step` argument (`E0509`); an invalid `ttol` or `etol` of `cross` (`E0510`, Appendix B.2.1, row 5); a transient of a circuit with a chain of derivatives (`E0512`) | run, or elaboration for a known value |
| §13 rule 21 | the `ttol` or `etol` of `cross` reads a value later than `param` (`E0188`) | elaboration |
| `E0459` | the first argument of `ddx` depends on the probe through a call of a `fn` pointer or through a `ddt`, or through a value of an instance that reads a branch flow or places a module, or the `ddx` forms a derivative of an order above 8 (§14.2.3) *(PARA REVISÃO: the `ddt`, the signal and the order)* | elaboration |
| §8.1 | an environment function in a const context (`E0323`, `E0188`) | elaboration |
| §8.2 | `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()` or a probe in a definition (`E0336`) | elaboration |
| §8.3 | a core module placed in a `fn`, a closure or a reaction body, an `at` included (`E0350`) | elaboration |
| §5.3.12 | a value where a function of rule 3a reads a carrier (`E0187`) | elaboration |
| §3.2 | a tolerance given to `ddt`: `E0180` as the second argument (it binds `b`), `E0141` as a third, `E0140` by the name `abstol:` (§14.5.2) | elaboration |

### 14.1 Probes

`fn potential<N: Continuous>(a: N, b: Option<N>) -> f64` and `fn flow<N: Conservative>(a: N, b: Option<N>) -> f64`
read a branch (§6). `v`, `i`, `temp`, `pwr` and a model's own probe functions are functions over them (§6 rule 4). `p.inflow()` reads the total flow
entering the module at its port `p`.

**Static semantics**

- **§14.1.1** A probe is a continuous expression (§8.2). It is allowed in `analog`, event
  expressions, reaction bodies, body `let`s and operands. It is an error in a definition, an
  anonymous definition, the argument of `at` and a const context.
- **§14.1.2** Its nodes follow §11 rule 9. `b` left out is `gnd`. A probe of `(a, a)` reads 0 (§6 rule 9).
- **§14.1.3** A probe call is also the left side of a contribution (§11 rule 8) and the second
  argument of `ddx` (§14.2).

**Dynamic semantics**

- **§14.1.4** A probe is a plain `f64` (§3.3.1).
- **§14.1.5** In `analog` a probe is the first row of §16.2. In a reaction or a guard it reads
  the solution §12.1.5 states, and makes the instant a time point. In `on settle()` it reads the
  final solution of the time point; under `cross`, each successive solution
  (§13 rule 5).

- **§14.1.6** A flow probe and `p.inflow()` are scaled by the simulator, not by a model, wherever an instance has a
  multiplicity: §8.5.6 says how. Nothing in the core reads a multiplicity.

### 14.2 `ddx`

`fn ddx<P: Probe>(e: f64, probe: P) -> f64` is the partial derivative of `e` with respect to one branch quantity.

**Static semantics**

- **§14.2.1** `ddx`, `ac_stim` and `bound_step` are the stage `linearized`, and **they stand wherever the module computes a run-time
  value**: a statement of the `analog` block (row 23), a module-body `let`, an operand of a module with a result, a result expression, an
  event head and an input of a core module, `last_accepted`'s included (row 20), and the body of a `fn`, a method or a closure, which
  admits what its call site admits (row 24). The stage list alone decides: a reaction body admits at most `continuous` (row 22), so
  one written or reached there is `E0450`, because a reaction runs at an event instant on a solution already solved and no
  small-signal sweep exists there *(PARA REVISÃO: the one position kept)*. A `ddx` in a body `let` has the value of the partial
  derivative at the present iterate, as in `analog`; a `let` that `last_accepted` carries may read it, and an outer `ddx` of a value
  that reads it differentiates it as any value of the iterate, which gives the second derivative (§14.2.3). Exception 12 is gone
  (SM-23, user-approved 2026-12-22: "ddx no let do corpo analog é ok!", "os métodos intrinsec analog são permitidos em qualquer lugar do
  método").
  **A function or a closure that holds one of the three, limits, reads the past of a carrier or writes a record is a value like any
  other** (§1.5.14): stored in a tuple, an array, a struct or an enum, chosen by an `if` or a `match`, assigned, returned or handed
  to a function. Wherever the value is called, the body of the function it is runs where the call stands: its sites are those of that
  `analog` block, each reached under the condition that the value is that function, its records are written by the code that calls, and
  a `ddx` in it reads the tangents of what the closure captured, which holds what it held where the closure was made. One made in a loop
  whose trip count is not a constant, where it captures a value of the run or is called by an earlier pass, is `E0416`; a function whose
  body calls it through its value is `E0126` (§3 rule 12). *(PARA REVISÃO)*
- **§14.2.2** The second argument **MUST** be a probe call: a potential or a flow of a branch of this module. A probe call
  checked against a `P: Probe` bound is the reference to the branch (P1.4). `p.inflow()` is not accepted. `let x = v(a);` binds an
  `f64`, so `ddx(e, x)` is `E0451`.
- **§14.2.3** **`ddx` is the forward tangent of the residual.** One rule replaces the list of forms.
  - *The leaves.* A probe of the same branch contributes 1, the reversed branch −1; a probe of an explicit node (§6 rule 19) moves as
    the value contributed to it, whether or not the solver holds an unknown for it and wherever the code of the module stands: in an
    `analog` block, a body `let`, a reaction or a closure. A module that reads a `let` of an instance (`inst.analog.name`) follows the
    signals that `let` reads in the same way; what it reads of a signal of the instance itself (`v(inst.w)`) is a result of that instance,
    a leaf that moves with itself alone. A value of an instance, contributed to a signal of it or read as `inst.analog.name`, that reads the
    flow of a branch of the instance or places a module is computed by the instance alone, and a `ddx` of another module through it is `E0459`. Where the value is made from
    a flow the statement of the `ddx` contributes to, neither comes first: `E0353` (§11 rule 1). *(PARA REVISÃO)* Any other probe, a value of the environment
    (`now()`, a param, a carrier read) are constant; the result of an instance that reads nodes of the caller carries their tangent
    (§8.3.16), and a result with memory (`idt`, a `delay` by more than zero, `convolve`) is constant; `limit` is transparent
    (§18 rule 3);
    the flow of a branch that has no potential contribution is a probe like any other, contributing 1 against itself; a value fixed
    during the solve (stage `solve` or earlier, `last_accepted(x)` included) has the tangent 0. A `delay` by zero is its operand and
    carries its tangent. *(PARA REVISÃO)* A `delay` by more than zero and an `idt` are values of the past, constant to `ddx`.
    *(PARA REVISÃO)*
  - *The tangent of a value* against a leaf has the shape of the value over its `f64` parts: an `f64` for an `f64`; a struct,
    tuple, array, enum or `f64?` of tangents for a composite; for an elaboration value, the tangent of its environment; nothing for an
    integer, a `bool` or a text, which are constant. A conversion from one float width to another carries the derivative: the
    derivative of `x as T` is the derivative of `x` rounded to `T`, and arithmetic in another width has the tangent of the same
    operation in that width. A conversion to an integer or to `bool` has the derivative 0. No form yields a silent 0.
  - *The tangent of a statement* is a statement beside it, under the same control flow: `let x = e` gains `let dx = de`; `x = e` gains
    `dx = de`; a pattern binds the tangents of what it binds; a loop, `break`, `continue` and an early `return` run as written. A
    `while`, a `loop`, an `if let`, a `let` of a pattern, an assignment to a field or an element, an array read by an index and a
    call made for its effect are differentiated like any other form.
  - *The tangent of a function* `f` is the function `f'(args, dargs)` whose body is the tangent of `f`'s body, one per
    instantiation of `f`, made once. A call `f(a)` under a `ddx` becomes `f'(a, da)`: the body runs once, so a function that emits a
    trace emits once. A recursive `f` has a recursive `f'`.
  - *The unit.* `ddx(e, p)` reads `de` where it stands, so the tangent statements of the statement prefix of the enclosing `analog`
    block, and of the body `let`s it reads, exist for the leaf `p`. An operand is the placer's expression, read where the instance
    reads it, so it is differentiated as written.
  - *Time derivatives.* The `ddt` of a value that depends on the probe has no derivative against the probe's present value alone, so a
    `ddx` through one is `E0459`; the `ddt` of any other value is constant. *(PARA REVISÃO)*
  - *The refusal of a call.* A call through a `fn` pointer has no `f'` to name. If any argument's tangent is not identically zero it is
    `E0459`; otherwise its tangent is that of the environment of the function it holds: 0 for a named `fn`, which captures nothing,
    and for a closure the tangent of its body through what it captured. A callee that is an elaboration value is dispatched first
    (P2.3) and each leaf has its `f'`; so is one chosen at run time among functions of which one at least is a closure, whose leaves are
    known (P2.2), and a function that a call gives to another function. *(PARA REVISÃO)*
  - *The loop rule.* A `ddx` whose argument reads, through what a loop carries, a value made from that `ddx`'s own result reads a
    tangent one order higher at each iteration, so no tangent of a fixed order holds it. Such a loop has a constant trip count and is
    unrolled, one copy per iteration (§11 rule 12); without one it is `E0416`. This is a rule of the loop, not of the form: the `ddx`
    itself is differentiated as above.
  - *The highest order.* The order of a `ddx` is one more than the highest order of a `ddx` its argument was made from, written there or
    read through names, calls and the passes of an unrolled loop. An order above 8 is `E0459` at the first `ddx` that forms it; the message
    gives the order and, in an unrolled loop, the pass. *(PARA REVISÃO)*

> **Amendment.** (question 65, decided 2026-12-24 by delegation) §14.2.1: a closure that holds a `ddx`, bound to a local and called where it stands, in a loop of the run included, is the function written there and is accepted. *(PARA REVISÃO)*

> **Amendment.** (question 1, decided 2026-12-24 by delegation) §14.2.3 and Appendix H.2: a float of another width is differentiated in that width, so a value that passes through `f32` keeps its derivative. *(PARA REVISÃO)*

  The result of an instance is a named value read any number of times (§8.3.5; P5.4), so the `limit` inside `e` and inside `de` is one
  site. `a % b` has the tangent `da − db · trunc(a / b)` (H.2 rule 11).

> **Resolution.** §14.2.3 defines the derivative over probe leaves. `ddx(v(g) - v(s), v(g, s))` is
> therefore 0: the two single-node probes are other branches.

**Dynamic semantics.** Per solve: the `ddx` row of §16.2.

### 14.3 `ac_stim`

`fn ac_stim(mag: f64, phase: Option<f64>) -> f64` is a small-signal stimulus.

**Static semantics**

- **§14.3.1** `ac_stim` is allowed where `ddx` is (§14.2.1). `phase` is in radians; left out or `None`, it is 0, an `Option` only the run settles included *(PARA REVISÃO)*. Its result is of stage `linearized` (`#[stage(linearized)]`, §3 rule 10): it has a value in a small-signal sweep alone, and 0 in every other solve (§16.2), so read at an accepted solution, by `last_accepted` among others, it is 0.
- **§14.3.2** Several calls in one contribution add as phasors.

**Dynamic semantics.** Per solve: the `ac_stim` row of §16.2. The phasor is `mag·exp(j·phase)`,
with `mag` and `phase` evaluated at the operating point.

- **§14.3.3** In a host-built analysis that supplies its own stimulus (§16.3), `ac_stim` is 0.

> **Resolution.** Radians, as in Verilog-AMS LRM 2.4 §4.6.3 (AC stimulus). §14.3.3 reads "in place of `ac_stim`" in §16.3.

### 14.4 Environment

| Function | Returns | Class |
| --- | --- | --- |
| `temperature() -> Option<f64>` | `Some` of the run's temperature in kelvin when the run set it, else `None` (§8.5.2) | constant during an analysis |
| `simparam(name: str) -> Option<f64>` | `Some` of the session parameter `name` when the run gave it, else `None` | constant during an analysis |
| `analysis(a: Analysis) -> bool`, `a` in `Analysis::Dc`, `Analysis::Transient`, `Analysis::Ac`, `Analysis::Noise` | whether the analysis is of that kind (§11.1.1) | constant during an analysis |
| `now() -> f64` | the time of the solve | environment of the solve |
| `freq() -> f64` | the frequency of the sweep point | environment of the solve |
| `gmin() -> f64` | the conductance of the shunt the solver adds on every node, in siemens | environment of the solve |
| `source_scale() -> f64` | the factor, in `[0, 1]`, by which the solver scales independent sources | environment of the solve |
| `is_static() -> bool` | whether the solve is an equilibrium solve (§11.1.1) | environment of the solve |
| `is_operating_point() -> bool` | whether the solve is one of an operating point, not a point of a DC sweep (§11.1.1) | environment of the solve |

**Static semantics**

- **§14.4.1** The functions constant during an analysis form discrete expressions. They are
  allowed in every run-time position, definitions included.
- **§14.4.2** The functions of the environment of the solve form continuous expressions (§8.2).
  They are allowed everywhere but definitions, anonymous definitions and the argument of `at`.
- **§14.4.3** All are plain values. All are constant during a solve, so any of them **MAY** appear in a
  selector (§11 rule 3).
- **§14.4.6** This specification names two session parameters of `simparam`: `multiplicity` (§8.5.2) and `resolution`, the seconds of a
  tick (§15 T1), which every host gives (§22.1.7);
  the other names are the host's (G.66). The result is an `Option<f64>` with no default argument: a model writes
  `simparam("x").unwrap_or(1.0)` or a `match`. `E0456` is retired with the default (user decision
  2026-11-23: "É, melhor voltar Option"). `tnom` is no session parameter: it is a per-instance model
  param, and the core keeps only the run temperature (`temperature()`).
- **§14.4.7** `gmin()` and `source_scale()` are the continuation variables (§16 step 3). They
  change between solves, as `now()` and `freq()` do, so they are not constant during an
  analysis and §14.4.1 does not apply to them. At rest `gmin()` is the session `gmin` and
  `source_scale()` is 1.0: every solve reads these values except the solves of a continuation
  method of an equilibrium, where `gmin()` is the shunt of the step and `source_scale()` the
  scale of the step. The last solve of every sequence is at rest (§16 step 3).

**Dynamic semantics.** Per solve: the environment rows of §16.2.

- **§14.4.4** In a reaction, `now()` is the time `t` of its instant, `freq()` is 0,
  `gmin()` is the session `gmin` and `source_scale()` is 1.0 (their values at rest, §14.4.7),
  and `is_static()` follows §11.1.3.
- **§14.4.5** In a periodic analysis the last column is taken at each point of the trajectory,
  with `now()` its time. In an analysis run at a transient's last instant, `now()` is that instant
  (§16.2, §16.4).

### 14.5 `ddt`

`fn ddt<N: Continuous>(a: N, b: Option<N>) -> f64` is the time derivative of the potential of the branch from `a` to `b`, `b`
left out the reference (§6). Its argument is a state of the jump rule (§15.2).

**Static semantics**

- **§14.5.1** `a` is a carrier or a node, `b` the second node of a branch. The result is a continuous expression with a direct
  dependence on the potential of `a` and `b`, as a probe's has (§8.3.6): `ddt(a, b)` is the derivative of `potential(a, b)`, of
  `v(a, b)` for an `Electrical`. An `f64` expression is `E0187` (§5.3.12).
- **§14.5.2** `ddt` has no tolerance argument: one is refused by the one argument rule (§3.2), `ddt(q, 1e-9)` with `E0180` (the
  second argument binds `b`), `ddt(q, n, 1e-9)` with `E0141` and `ddt(q, abstol: 1e-9)` with `E0140`. The tolerance of the state
  in the truncation-error test (§17.2.1) is the `ABSTOL` of the `Potential<Q>` impl of the nature of the carrier. A nature
  written for a charge gives it there (`Charge`, [§22.2.18](part_vii_stdlib.md#222-analog-functions-and-modules)).
- **§14.5.2a** `ddt` places nothing. Two reads of `ddt(q)` in one module read one history, kept for the carrier, and a `fn` or
  a closure that receives a carrier may call it: `|[a], _| 1n * ddt(a)` is a legal `value:` of a behavioural source.

A capacitor is written with a signal for its charge; the term the solver gets is the charge itself, with no unknown (§6 rule 19):

```rust,fragment
signal q: Charge;
charge(q) +> capacitance * v(p, n);
i(p, n) +> ddt(q);
```

**Dynamic semantics.** Per solve: the `ddt` row of §16.2. In a transient step the derivative is
the integration method's (§17.2); in a jump solve, which is a transient step (§15.2), it is the
same.

- **§14.5.3** State: the accepted history of the potential. Across a jump it is continuous wherever the
  equations allow (§15.2.1). The history is kept across a jump; the previous derivative is
  dropped only in the steps §15.2.6 restarts.
- **§14.5.4** Read in a reaction or an event argument, the result is the derivative in the
  solution read: 0 at an equilibrium solution; after the step that read a jump, that step's
  derivative, which is the change of the potential across the step divided by the step (§15.2.6), so it
  has the sign of the change.
- **§14.5.5** In `Noise`, `ddt(q)` of a node whose expression carries a noise result `n` is `jω·n` (§11.1.9).

### 14.6 `delay`

`fn delay<N: Continuous>(a: N, #[stage(analysis)] td: f64, #[stage(const)] order: Option<DelayInterpolation>, b: Option<N>) -> f64`
is the potential of the branch from `a` to `b` as it was `td` ago.
`fn delay_within<N: Continuous>(a: N, td: f64, #[stage(analysis)] max: f64, #[stage(const)] order: Option<DelayInterpolation>, b: Option<N>) -> f64`
is that potential with `td` limited to `max`. `b` is last and is passed by name, `delay(a, td, b: n)`
*(PARA REVISÃO: `order` stands before `b`)*.

**Static semantics**

- **§14.6.1** `a` is a carrier (§14 rule 3a); `td` and `max` are `f64` expressions (§14 rule 5).
- **§14.6.2** `delay(a, td)` keeps a line as long as `td`, which is declared `#[stage(analysis)]`: an expression over params,
  constants and the environment constant during an analysis. `delay_within(a, td, max)` reads a `td` of stage at most
  `continuous`, limited to `max`, which sizes the delay line and is declared `#[stage(analysis)]`. The test is the stage of the
  expression and never what the compiler happens to know. An argument later than its parameter admits is `E0188`
  (Appendix B.2.1, row 5); the message names the chain. *(PARA REVISÃO, pending user review)*
- **§14.6.2a** `order` is an argument of a `#[stage(const)]` parameter (Appendix B.2.1, row 5): a constant, or an expression
  over params, which it makes structural (§8.1.2), folded at elaboration. It is a variant of `std::core::DelayInterpolation`;
  left out or `None` it is `Linear` (SM-25).

**Dynamic semantics.** Per solve: the `delay` row of §16.2. In a sweep, `td` is its value at the
operating point.

- **§14.6.3** State: the accepted history of the potential over the last `td`, or `max`, kept for the carrier. A jump leaves it
  untouched (§15.2.5). Between two accepted points the history is read by `order`: `Linear` the line through
  them; `Quadratic` the quadratic through them and the point before them, so a quadratic potential is read back
  exactly (the line where no point is before them); `Mixed` that quadratic unless its value leaves the range of
  the three values, the line then (ngspice's `LTRAquadInterp`, `LTRAlinInterp`, `ltraload.c`; *PARA REVISÃO: the rule
  of `Mixed` as the LTRA model's author states it, 2026-12-22*). A time inside the present step takes the last two
  accepted points and the present potential as the three.
- **§14.6.4** `td == 0` returns the potential. With `max`, a `td` above `max` reads as `max`. A negative
  `td` is a run error.
- **§14.6.5** `delay` adds no time point. A corner of the potential reappears `td` later without one.
- **§14.6.6** A `delay` whose value moves caps the step (§17.2 rule 5): the step that follows a time point is at most the
  `td` above 0 the delay has there, when the values the potential took over the last `td` differ by more than the sum of
  `trtol` times `reltol` of the lesser of two lengths, the farthest the potential has been from its value at the operating
  point and the largest magnitude of those values, and `reltol` of the tolerance of §17.1 rule 1 for it (`reltol` of that
  magnitude plus its `ABSTOL`). What such a step reads is accepted history; read on the line to its own end instead, the potential of a longer step would lose its
  delay with no error the truncation test measures. A value at rest within that bound, and `td == 0`, cap nothing. The
  level a potential has at the operating point is no part of its motion; one it went to later is, while it stands there.
  An oscillation that starts under the bound may die: with the defaults, one that moves over a delay by less than 1 nV plus
  a millionth of the level, or, on a level the potential went to later, as behind a supply that ramped up, by less than
  0.7 % of the way there. *(PARA REVISÃO: the lesser of two)*

> **Resolution.** §14.6.2 and §14.6.4 complete "with `max`, `td` may vary up to it" in the way
> Verilog-AMS LRM 2.4 §4.5.7 does for `absdelay`.

### 14.7 `limit`

`fn limit<N: Continuous, F: Fn(f64, f64) -> f64>(a: N, f: F, seed: f64?, b: N?) -> f64`, with `f(new, old)`, bounds how far
Newton moves the potential of the branch from `a` to `b` per iteration. §18 defines it; it changes the path, never the answer.

**Static semantics**

- **§14.7.1** `f` is a function or a closure. It keeps no state (§3). `a` is a carrier: an `f64` expression is `E0187`
  (`limit(polarity * v(b, e), pnjlim)` is written `signal vbe: Tracked; potential(vbe) +> polarity * v(b, e); limit(vbe, pnjlim)`).
- **§14.7.2** For differentiation `limit` is transparent (§18 rule 3).
- **§14.7.2a** **The result is a named value.** It may be read by any number of expressions, and every read is the same value:
  `let y = limit(vbe, f); i(a) +> y * y;` reads one site, and `ddx` of an expression that reads it is `ddx` with `limit` transparent
  (§14.2.3). A **limiting site** is the pair of carrier branch and `f` written, with its `seed`: equal calls are one site; a second
  call on the same branch with another `f` is a second site, with its own last value. Two calls are equal when their branch is the
  same (`(a, b)`, not `(b, a)`), their `f` is the same leaf (the same function item, or one closure expression with the same
  captured values, P2.3) and their `seed` is the same value. A site is evaluated once per iteration and every call of it reads that
  value. Whether two equal calls are kept as one site or two is not observable, since both evolve from the same values, so the rule
  asks no `==` of a closure (which has none, P2.11).
- **§14.7.6** `limit` places nothing: a `fn` that receives a carrier may call it. The value it limits is the carrier's potential at
  the iterate; the previous value `f` is given is the site's own last result (§18 rule 1).

**Dynamic semantics.** Per solve: the `limit` row of §16.2.

- **§14.7.3** State: the last value returned. A jump leaves it untouched (§15.2.5).
- **§14.7.4** An active site vetoes convergence (§17.1.3, §18 rule 5). A site whose result is
  not read in an iteration is inactive in it and keeps its state. A body `let` is a value computed once, outside every
  branch: a site in its value is read in every iteration that reads the `analog` block, whichever arm reads the name. A
  condition written inside the value guards the site as anywhere else. A `let` no code reads makes no site, and one whose
  value can fault the run is evaluated only where it is read. *(PARA REVISÃO, pending user review)*
- **§14.7.5** Read in a reaction or an event argument, the result is the potential of the branch from `a` to `b`, the unlimited value:
  a reaction or an event argument may read the result of a `limit`, which is no error there.
- **§14.7.5a** A `limit` inside a loop that is not unrolled is `E0416`, as a contribution is (§11 rule 12): a site has one result per
  solve, and such a loop would read it once per iteration. A `limit` in an unrolled loop is one site per iteration.

> **Resolution.** §14.7.4, second sentence: a `limit` under an untaken branch cannot hold a solve
> open.

### 14.8 `noise`

`module noise(psd: f64, name: str?) -> f64` is a noise source of power spectral density
`psd`.

**Static semantics**

- **§14.8.1** `psd` is an operand and **MAY** read `freq()`. Any expression of its type and stage is legal there: a call of a
  `fn`, a `let` that calls one, an `if let` that binds an `Option`, and `multiplicity()` (stage `analysis`). It is lowered in the
  block's scope like every operand, so a noise density written through a function gives the same density as the expression
  written inline. `name` is a `str` known at elaboration (a `#[stage(const)]` parameter, Appendix B.2.1, row 5); it only
  groups sources in reports.
- **§14.8.2** Correlation is instance identity (§11.1.8).

**Dynamic semantics.** Per solve: the `noise` row of §16.2. In `Noise`, `psd` is evaluated at
the operating point and the point's `freq()` (§11.1.9).

- **§14.8.3** `psd` is read only where the instance is a source, so `k / freq().powf(exp)` is
  never evaluated at `freq() == 0`.
- **§14.8.4** `psd` is a one-sided density in the squared unit of the contribution per hertz. The core scales it by the
  instance's multiplicity (§8.5.6), and nothing else does.
- **§14.8.5** Read in a reaction or an event argument, the result is 0.

### 14.9 `cross`, `at`, `changed`, `settle`

`fn cross<N: Continuous>(a: N, b: N?, ttol: f64?, etol: f64?) -> Event` and
`module at(t: f64) -> Event` are the located and the scheduled event. `s.changed()` is an `Event`
value and `settle()` a call of `extern "intrinsic" fn settle() -> Event`. §13 defines all four; this
section adds their state.

| Primitive | State | Arguments |
| --- | --- | --- |
| `cross` | the potential at the last accepted solution, the carrier's | a carrier `N: Continuous` and optionally a second; `ttol` and `etol` are `param` values (§13 rule 21): `ttol` defaults to the simulator's, `etol` to the `ABSTOL` of the nature of the carrier (§17.3) |
| `at` | the armed time, and whether it fired | an expression of stage at most `discrete` (§13 rule 11) |
| `s.changed()` | none: the carrier's previous value is §5.3 | — |
| `settle` | none | — |

Per analysis, all four follow §13 rule 19.

- **§14.9.1** A located `cross` makes its instant a time point. It makes a jump only if what
  `analog` reads changes (§17.2).
- **§14.9.2** An `at` time is a scheduled time. It is a time point only under §17.2.2.
- **§14.9.3** A `cross` whose `e` is not finite in a solution fires no crossing, raises the warning `W0501` and the
  analysis goes on (§17.3).

Two calls of `cross` with the same carrier branch and tolerances are one crossing; the state is the carrier's. Whether two equal calls
are kept as one crossing or two is not observable, since both are located at the same instants; every crossing written in a design, in
a `fn` or a reaction body included, is a crossing the solver locates.

### 14.10 `bound_step`

`fn bound_step(dt: f64)` caps the next transient step at `dt`.

**Static semantics**

- **§14.10.1** `bound_step` is a function of `std::core::analog`: it is called where `ddx` is (§14.2.1), and a call in a
  reaction body is `E0450`. `dt` is an `f64`.

**Dynamic semantics.** Per solve: the `bound_step` row of §16.2.

- **§14.10.2** It is re-evaluated every step (§17.2.5). The cap is the smallest `dt` among the
  calls executed at the accepted solution of the step, each pass of a loop that calls it among them. A call under an untaken branch caps nothing.
- **§14.10.3** It adds no time point and no jump (§17.2).

> **Resolution.** §14.10.2 takes the cap from the accepted solution, not from intermediate
> iterates.

### 14.11 `emit` and `include_str`

`emit("name", field: value, …)` writes a record (§19). `include_str(path)` is the text of a
file, read at elaboration (§20). Both are defined in Part VI. For Part IV: `emit` is a call that is a statement of
reactions and of `analog`; in `analog` it is a trace (§19 rule 4) and is not run in a small-signal sweep
(§11 rule 20).

### 14.12 Carrier and value methods

`s.changed()` (§13 rules 15 and 16), `s.prev()` (§5.3), `s.others()` (§5.2) and `p.inflow()` (§6, §14.1) are defined where cited. They are allowed wherever the
carrier is read. `impl` names **MUST NOT** repeat them (§3.1).

### 14.13 Not core

Written in the language in §22: `init`, `every`, `since`, `idt`, `idtmod`, `slew`, `above`,
`absdelta`, `transition`, `inertial`, `last_crossing`, `laplace_*`, `zi_*`, `limexp`,
`white_noise`, `flicker_noise`, `table_model`, and every output function. Each inherits its
behavior in every analysis from the rows of §16.2.

There is no `discontinuity()`: a discontinuity is a discrete carrier change that `analog` reads
(§9, case D).

### 14.14 `convolve`

`fn convolve<N: Continuous, K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(a: N, #[stage(analysis)] second_integral: K, #[stage(analysis)] steady: f64, #[stage(analysis)] response: R, #[stage(analysis)] reltol: Option<f64>, #[stage(analysis)] abstol: Option<f64>, b: Option<N>) -> f64`
is `y(t) = ∫₀^∞ k(τ) · x(t − τ) dτ`, the convolution of the potential `x` of the branch from `a`
to `b` with a kernel `k` over its accepted history.
The model describes the kernel three ways, one per kind of solve, because none of them gives the
others cheaply: the simulator does not integrate a kernel numerically or transform it.

| Argument | What the model gives | Read in |
| --- | --- | --- |
| `second_integral` | `K(τ)`, with `K'' = k`, as a function of the lag `τ` in seconds: continuous on `[0, ∞)` with `K(0) = 0`, its derivative `K'` (the unit step response) integrable at 0, so it may be unbounded there (SM-26) | transient steps |
| `steady` | `∫₀^∞ k = K'(∞)`, the gain for a constant signal | equilibrium solves |
| `response` | the kernel's frequency response at the frequency it is given, in hertz, as `(real, imaginary)` | small-signal sweeps |
| `reltol`, `abstol` | the tolerances under which a sample of the history that lies on the line between its neighbours is dropped; left out, the simulator's | the upkeep of the history |

A first-order low-pass of time constant `tau` has `k(t) = exp(−t/tau)/tau`, so
`K(t) = t − tau·(1 − exp(−t/tau))`, `steady` is 1 and the response is `1/(1 + jω·tau)`:

```msl
module Lowpass(a: Electrical, b: Electrical) {
    tau: f64 = 1u;
    let y = convolve(a, |lag| lag - tau * (1.0 - (-lag / tau).exp()), 1.0, |f| { let wt = 2.0 * PI * f * tau; (1.0 / (1.0 + wt * wt), -wt / (1.0 + wt * wt)) });
}
analog for Lowpass { v(b) +> y; }
```

**Static semantics**

- **§14.14.1** `a` is a carrier (§14 rule 3a) and `steady` is an `f64` expression (§14 rule 5); `second_integral` and `response`
  are functions or closures that keep no state (§3), as the `f` of `limit` is. Any expression of its type is legal in an
  input: a closure that calls a `fn`, binds an `Option`, or is chosen by a param (P3.6). The test of what the kernel may read
  is the **content stage** of the argument (P2.6): the stage of the body of a closure leaf with its parameters taken as
  `const`, of a `steady` expression, and of the leaves a selector reaches. It **MUST** be at most `analysis`: params,
  constants and the environment constant during an analysis, since the device describes the kernel once per analysis
  (ABI §7.3, condition 4). A `steady` or a closure whose content stage is later (a probe, a carrier, a core result or the
  environment of the solve), reached through a function or a `let` as well, is `E0188` at the argument (Appendix B.2.1,
  row 5). A probe or a `linearized` read written in a closure is its content, so it is `E0188` at the argument (SM-23: the body of the closure admits what its call site admits).
- **§14.14.2** `reltol` and `abstol`, when given, have stage at most `analysis` (Appendix B.2.1, row 5); a later stage is
  `E0188`.
- **§14.14.3** `convolve` places nothing and stands where a probe stands (§14 rule 3a). Its result is a continuous
  expression with a direct dependence on `x` (§8.3.6).
- **§14.14.4** For `ddx` the result of `convolve` is held constant (§14.2.3).

> **Amendment.** (question 53, decided 2026-12-24 by delegation) §14.2.3 and §14.14.4: the sentence "the result of any other instance are constant" is withdrawn: `ddx(Squared(g), v(g))` is the true derivative of the module's result, and only a result with memory is constant. *(PARA REVISÃO)*

**Dynamic semantics.** Per solve: the `convolve` row of §16.2.

- **§14.14.5** State: the accepted pairs `(tⱼ, xⱼ)` since the operating point. Before it `x` is taken as constant at
  its operating-point value `x₀`, so the kernel's memory of the time before the run is `steady · x₀`. A jump leaves
  the history untouched (§15.2.5).
- **§14.14.6** A transient step to `t`, with `x` piecewise linear through the accepted points and the present
  iterate, is `y = steady · x₀ + Σⱼ wⱼ · (xⱼ − x₀)`. The weight of a sample is the exact integral of the kernel
  against the two linear pieces that meet at it, which `K` gives at the lags to the sample and to its two
  neighbours. The present sample's weight is `K(h)/h` for a step `h`, and it is the partial of `y` against `x`
  that the solver's linearization uses. `K` is read at lags above 0 alone, so a step response unbounded at lag 0
  (the `h1'` kernel of an RC line, `K(τ) = sqrt(4 cbyr τ / π)`) needs no value of `K'` (SM-26). The history steps only
  where `x` itself jumps: in the step that reads a jump (§15.2), an `x` that changes by more than ten times what its last
  slope gives over the step is taken as constant from the last accepted point, at which it jumped, and any other `x`
  as linear. A jump elsewhere in the design does not change `y`. *(PARA REVISÃO)*
- **§14.14.7** A sample of the history that lies within `reltol` and `abstol` of the line through its neighbours
  **MAY** be dropped. The sample at the operating point is never dropped.
- **§14.14.8** In a small-signal sweep the result is `response(freq()) · x`, complex. In `Noise` it applies to a
  noise result as any operator does (§11.1.9).
- **§14.14.9** Read in a reaction or an event argument, the result is its value in the solution read.
- **§14.14.10** `convolve` adds no time point. A kernel that is zero up to a lag `T` makes the result depend on
  nothing more recent than `T` ago; a model caps its step with `bound_step` where its accuracy needs it.
- **§14.14.11** A value of `second_integral`, `steady` or `response` that is not finite fails the solve (`E0507`),
  naming the instance.
- **§14.14.12** The `steady` may call a closure or bind an `Option`; the history is the carrier's. A param's derivative through
  a convolution is the finite difference within `ToleranceContract` (`sens`).

> **Resolution.** §14.14.6 is how a convolution with a kernel that has no finite-state form is evaluated by a
> circuit simulator's lossy line: the signal is piecewise linear between accepted points and the kernel's integrals
> are the model's, in closed form. `ddt`, `delay` and `laplace_*` are the special cases a model prefers when its
> kernel has a state, a single lag, or finitely many states.

### 14.15 `last_accepted`

`#[stage(solve)] fn last_accepted<N: Continuous>(a: N, b: Option<N>) -> Option<f64>` is the potential of the branch from `a` to
`b` as it stood at the last accepted time point, a state of the carrier.

**Static semantics**

- **§14.15.1** `a` is a carrier; an `f64` expression is `E0187` (§5.3.12). The result has stage `solve`, so it is read wherever a
  position admits `solve`, a body `let`, an operand or an `analog` statement among them, and not in a definition or the
  argument of `at` (`E0336`, `E0188`). Of a signal whose expression reads a `ddx` it is the partial derivative at the accepted
  solution.
- **§14.15.2** It places nothing: it is a function over a carrier, callable in a `fn`, a closure and a reaction body (§14 rule 3a).
- **§14.15.3** The result has **no direct dependence** on the potential (§8.3.5): it is the value of a previous point, so a
  model that reads its own accepted past is not a loop with no unknown. A node whose potential is defined from
  `last_accepted` of itself is explicit (§6 rule 19): `charge(q) +> step(last_accepted(q), ..);` of a `signal q: Charge` is legal
  feedback.
- **§14.15.4** For `ddx` the tangent of `last_accepted(a)` against every leaf is 0 (a value fixed during the solve; §14.2.3).

**Dynamic semantics**

- **§14.15.5** In an analysis without time (`op`, `dc`, `ac`, `noise`, `sens`) and in the operating point that a transient
  solves, the result is `None`.
- **§14.15.6** In a transient, at its time point `n ≥ 1`, the result is `Some` of the value the potential had at the last solution of
  the time point `n − 1`, the operating point being point 0: the first step reads the DC solution.
- **§14.15.7** The value is updated only when a step is **accepted** (§17.2.4), and is restored by a rejected one (§14 rule
  8). A step that is rejected and retried, and the internal TR stage of the integrator, read the value of the last accepted
  point. Reading it makes no jump and does not restart the integrator (§15.2).
- **§14.15.8** Read in a reaction or an event argument, the result is the value read in the solution `t` (§14 rule 7).
- **§14.15.9** A jump solve (the zero-width solve at a breakpoint, §15.2 rule 4) lies inside the instant of its time point
  and is the last solution of that point: it replaces the point's recorded solution and is accepted, so it stores the
  value the potential had in it, and the next step reads that value (§14.15.6). The jump solve itself reads what the step of that
  point read.
- **§14.15.10** Along a trajectory the sensitivity of `last_accepted(a)` (§23.3) is that of the potential at the point whose
  value it reads, the motion of that point's time included where it was an event. This is not the tangent of §14.15.4, which
  is taken within one solve.

```rust,complete
/// The Meyer gate charge as ngspice's `mos1load.c` steps it: the charge moves by the average capacitance times the voltage step.
module GateCharge(g: Electrical, s: Electrical) { c: f64 = 1p; signal q: Charge; }
analog for GateCharge {
    charge(q) +> match last_accepted(q) {
        Some(q0) => q0 + (v(g, s) - last_accepted(g, s).unwrap_or(v(g, s))) * c,   // a later point
        None => c * v(g, s),                                                       // the operating point
    };
    i(g, s) +> ddt(q);
}
```

`q` reads itself through `last_accepted`, which §14.15.3 allows: it is explicit, with no unknown.

> **Resolution.** `last_accepted` is a function because the state belongs to the carrier, as `delay`'s does, and its result is
> `Option<f64>` because "no previous point" is a value the model branches on. It is declared in `std::core` with `#[stage(solve)]`
> on its result and adds no code: it uses `E0187`, `E0450` and `E0336`.
