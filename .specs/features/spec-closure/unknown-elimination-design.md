# Unknowns that only define themselves: design

Status: design, with a spike. No product code was written. Base: `e05fdc15c` (`sc-unknown-elimination`, from
`sc-solver-iteration`). Measured on 2026-12-26, machine at load 7 to 9.
Written for the agent that implements it. The spike's tools and outputs are in `/var/tmp/lanes/sc-unknown-elimination/`
(section 8 says how each number was made). Sibling design: `derivatives-design.md` (branch `sc-derivatives`).

Requirement (user): a simulation takes at most twice ngspice's time and grows with the circuit at most as ngspice's
does; compile time stays reasonable.

## 1. The answer in short

An unknown is a number the solver must find by solving equations. Many of ours are not that: their own equation
already says what they are, as an operator applied to a value that does not read them. The rate of a `ddt` is
`d/dt` of its state. The value of a `last_accepted` is a number kept from the last point. The value of a `delay` is
an older value. An explicit node (MSL §6 rule 19) is its one contribution. Each is a **definition**, and the language
already says so: §6 rule 19 gives an explicit node no unknown, and §17.1 rule 1 says the rate of a `ddt` "follows from
its state".

The ABI already has the place for a definition: a **term that names no pin** (ABI §6.1.3), whose operator's result is
its **output**, read as `TERM_OUTPUT`. Today only code that runs after a solve may read an output, so the front end
gives every definition a solve reads a private pin, an unknown, a row and a term of its own.

The design is one rule in the contract and one mechanism in the solver.

- **Contract.** A function of a solve may read the output of a term that names no pin, and declares a partial against
  it. The row `output - operator(value) = 0` is the solver's own, so its entry on the output is exactly 1.
- **Solver.** An output a solve reads keeps its place in the solution vector, so every reader (records, probes,
  gradients, small signal, noise, convergence, messages) finds it where it is today. It is solved by substitution:
  the linear layer eliminates it by its unit pivot while the stamps are applied, and recovers it after the solve. No
  pivot is searched and nothing is divided. The Newton iterates are the ones of today, up to rounding.

This is static condensation with the block and the pivot given by the shape, and it is ngspice's companion
substitution with the multiplication done by the solver instead of the device. Section 4 compares the three.

Spike, one Newton iteration of each deck (unknowns / matrix positions / matrix stamps):

| deck | today | definitions gone | and structural zeros undeclared (Q1) | ngspice |
|---|---|---|---|---|
| `mos2/inverter` | 47 / 210 / 924 | 11 / 34 / 395 | 11 / 26 / 103 | 6 equations |
| `vbic/deck_diffamp_tran` | 251 / 2620 / 10797 | 145 / 1446 / 10013 | 145 / 623 / 1502 | 120 |
| `coupled/pair_crosstalk` | 858 / 4591 / 4597 | 304 / 3778 / 6258 | 304 / 569 / 749 | 11 |
| the same, pole sections as exact steps (section 9) | | | 16 / 41 / 45 | 11 |

Three findings change the order of work.

1. **Elimination without Q1 gains little.** A partial that is declared and always zero is multiplied through the
   chain like any other: the stamps of the diffamp go from 10797 to 10013, and of the pair from 4597 up to 6258. With
   the structural zeros undeclared they go to 1502 and 749. Q1 (step 8 of `derivatives-design.md`) comes before or with
   this design.
2. **The size of the system is not what costs today.** A lean kernel stamps, factors and solves today's full systems
   in 1.5 us (inverter), 16 us (diffamp) and 24 us (pair). The product spends 41, 411 and 233 us on the same work. What
   the design removes is counts (unknowns, positions, stamps); the price of one stamp in the product is the solver
   lane's and stays.
3. **The coupled lines are not a ladder.** The std model is a modal decomposition with one delay per mode and Padé
   pole sections, as ngspice's `cpl` is. The difference is that each pole is a state-space filter inside Newton
   (four unknowns for a one-pole section today: its state, its rate, its result node and that node's flow) where ngspice advances it by a closed formula in the device. The same
   exact step is expressible in MSL today with `last_accepted`; the spike ran it (section 9).

What this does not reach is in section 11. The largest items: the device evaluation (99 % of the pair deck, the
derivatives lane's), the price of a stamp in the product, the 3.6 times more iterations the inverter takes than
ngspice, and three switch-branch flows per MOS transistor.

## 2. What is there today

Unknowns by kind (the text `CircuitInstance::describe` gives each solution index), head `e05fdc15c`:

| deck | all | nodes | branch flows | `ddt` rates | `last_accepted` values | `delay` values | ngspice equations |
|---|---|---|---|---|---|---|---|
| `mos2/inverter` | 47 | 4 | 9 | 16 | 18 | 0 | 6 |
| `vbic/deck_diffamp_tran` | 251 | 117 | 30 | 104 | 0 | 0 | 120 |
| `coupled/pair_crosstalk` | 858 | 474 | 184 | 176 | 0 | 24 | 11 |

(The run-time report counts 55 for the inverter; at this head its eight inner nodes are merged with their terminals.)

One Newton iteration in the product, release without LTO, probes of the solver lane (`instr.py`), microseconds:

| part | inverter | diffamp | pair (first 2000 assemblies) |
|---|---|---|---|
| device evaluation | 54.8 | 1512 | 8348 |
| stamps (assembly less device calls) | 24.2 | 213 | 127 |
| entries and slots | 4.5 | 52 | 15 |
| factor | 2.3 | 43 | 43 |
| solves | 1.4 | 13 | 15 |
| remainders | 8.9 | 90 | 33 |
| everything else | 14.1 | 219 | not measured |
| total | 110 | 2144 | about 8600 |
| iterations of the run | 301 995 | 80 025 | cut at 170 s |
| ngspice, whole iteration (load / factor / solve) | 2.5 (1.05 / 0.07 / 0.07) | 43 (31 / 6.2 / 1.6) | 5.0 (3.3 / 0.4 / 0.15) |
| ngspice iterations | 83 929 | 80 068 | 40 035 |

The pair deck was never profiled before: one `terms` call of the line costs 4.2 ms and is called twice an iteration.
At that rate the whole run takes about six minutes against ngspice's 0.2 s.

How a definition is an unknown today (`piperine-plan/src/plan/histories.rs`): a history site read by a solve gets a
private continuous pin `d0.rate` (unknown `u`), a `DIRECT` term whose value is the read of `u`, and a term `-x` of its
operator on the same row: `u - op(x) = 0`. A site only the host reads is already a term that names no pin
(`OutputSites`, `plan/outputs.rs`). An explicit node the lowering cannot substitute (Appendix C.1.2 note 7) is a node,
a potential branch and its flow: two unknowns for one definition.

## 3. The rule

> A quantity whose equation gives it from other quantities, through an operator the solver applies, is a definition.
> A definition is a term that names no pin; its output is read where the quantity is read.

Nothing is listed by kind. Each case falls under it by what it is:

| what the author wrote | its value | operator | within one solve the output is `w * value + p` with |
|---|---|---|---|
| `ddt(x)` read as a value | the state `x` | `TIME_DERIVATIVE` | `w` the companion's `c0`, `p` the rest of the companion; `0, 0` in an equilibrium |
| `delay(x, td)` | `x` | `DELAY` | `w` the weight of the present value (0 when `td` is longer than the step), `p` from the history; `1, 0` in an equilibrium |
| `last_accepted(x)` | `x` | `LAST_ACCEPTED` | `w = 0`, `p` the kept value |
| `convolve(x, ...)` | `x` | `CONVOLUTION` | `w = K(h)/h`, `p` the history part; the steady gain in an equilibrium |
| an explicit node the lowering cannot substitute | its one contribution | `DIRECT` | `w = 1`, `p = 0` |

**One exception, and it is the language's own.** A site whose value reads its own output within the solve, directly
or through other outputs, is an equation and not a definition: it keeps its pin and its unknown as today. The test is
the dependence test of §8.3.5 that §6 rule 19 and `E0353` use. `last_accepted` never falls under it (§14.15.3: no
direct dependence). No std model has such a site.

What stays an unknown, because it is one: a node with a flow balance; the flow of a potential branch (a voltage
source, a short the model probes); a state given by an implicit equation (`rate(w) +> den1 * ddt(w) + den0 * w - x`
of `laplace_nd`); a switch-branch flow (section 5.6).

## 4. The ways compared

| way | what it is | cost in the solver | verdict |
|---|---|---|---|
| A. static condensation of each device's block | the solver finds the unknowns only one instance touches, assembles the instance's dense block, factors its interior and stamps the Schur complement | a local factorization every iteration; `m^3` for the block of the lines (552 definitions in one instance); the pivots are numbers it must test, since the shape does not say that the row of a rate has a 1 on its diagonal; every analysis that factors needs the same block code | Rejected. It is a sparse LU with an order imposed, plus a test for pivots the front end already knows are 1. Measured: the factorization is 2 % of an iteration today. |
| B. the device does the companion (ngspice) | the solver hands the device the operator's `w` and `p` (two new aspects), the device computes `w * q + p` and declares partials against the pins only | least: no chain, merged stamps | Rejected as the mechanism. The solver still needs `q` and its partials apart for truncation, the history, a jump, and for AC, noise and pz, where `w` is `j omega`: the device cannot fold a complex weight into real partials. A `MIXED` delay is not affine in its value. The operator would be half in the device. |
| **C. a definition by contract, eliminated by its unit pivot at stamping** | the shape says which quantities are outputs; the solver owns their rows, whose diagonal is exactly 1, and eliminates them as the stamps are applied | one multiply and add for each pair (a stamp of the output's column, a stamp of its row); no pivot search, no division, no fill beyond those products | **Chosen.** It is A with the block and the pivot given by the contract, and B with the multiplication done by the solver. One mechanism serves real and complex stamps, the sensitivity solve and the adjoint. |
| D. the front end substitutes the expression at each read | what §6 rule 19 does for an explicit node of one body | none | Kept where it exists. It does not reach a history operator, whose result only the solver can compute. |

## 5. The design

### 5.1 The contract (ABI)

No struct, no aspect and no table changes. Three sentences change. **Each is marked for the user (question Q-A).**

*ABI §6.1.3, proposed text:*

> **6.1.3 Terms that name no pin.** A term whose `positive` and `negative` are both `GROUND` is in no equation of a
> pin. It gives the operator's result as `TERM_OUTPUT`; for a `DIRECT` term that is its value. The output is an
> unknown of the solve that the solver gives itself: its equation is `output - operator(value) = 0`, and the solver
> solves it by substitution. A function a solve calls may read it, and declares a partial against that read; the
> solver then calls the term's function in that solve and tests the truncation of its state. An output that no
> function of a solve reads is computed after a solution is found and at every stage of an accepted step, changes no
> solution, step or time point, and its state is no part of the truncation test. A term may read the output of
> another. A term whose value reads its own output, directly or through others, is refused at bind.

*ABI §7.3, condition 6, proposed text:*

> 6. *Whose output.* A function reads `TERM_OUTPUT` only of a term that names no pin. A function that writes only
> what no solve needs (`OPERATING_POINT_VARIABLE_VALUE`, the strength of a `NOISE` source, `TERM_VALUE` and
> `TERM_DELAY` of terms that name no pin and that no solve reads) reads the output at the solution; every other
> function reads it at the iterate.

and in the table of §7.3 the cell of `TERM_OUTPUT` under **Reaction** becomes "read" (the accepted solution of its
instant, as `CONTINUOUS_PIN_VALUE`): a rate read in a reaction is read there today through the private pin.

*ABI §7.2, row "Partials wanted" of an analog function:* "those against continuous pins, limits, small-signal sources
and outputs".

`§4.1` loses nothing: a private pin is still a branch unknown of its own; the front end makes fewer of them. Annex
A.3 gains a row ("the rate of a `ddt`, the value of a `delay` or of a `last_accepted`, read in the model: the output of
a term that names no pin") and Annex D a paragraph on the substitution. `V` rules: the cycle refusal is bind's, as
today.

### 5.2 The plan and the printer

- `OutputSites` (`piperine-plan/src/plan/outputs.rs`) today holds the sites nothing of a solve reads. It becomes every
  site but those of the exception of section 3; the plan keeps, for each, whether a solve reads it (the shape does
  not store that: it follows from who reads the output). `history_pins` and the `DIRECT` output term of
  `history_terms` remain only for the exception.
- A read of a site in `terms`, `limit`, `signals` and a reaction is `PlanSource::History(site)` as today; it is
  printed as a read of `TERM_OUTPUT` of the site's term where it is printed today as a read of the pin. The partial
  against it is declared as today's partial against the pin is.
- The term keeps the host's name of the quantity (`d0.rate`, `delay0.value`, `last_accepted0.value`), so what a host
  prints by that name is unchanged.
- The IR, the elaboration of sites (`elaboration/analog/derivatives.rs`, `histories.rs`, `idle_rates.rs`) and the
  POM do not change.
- A `Mos2` body loses 17 private pins, 17 `DIRECT` terms and their 17 unit partials; a `Vbic` 8 of each.

### 5.3 The solver

**Bind** (`piperine-analog-solver/src/device/plan.rs`). A term that names no pin and whose output a function of a
solve reads gets an `AnalogReference` of its own, a branch variable named by the instance and the term: a **defined
unknown**. The unknowns are numbered with the solved ones first and the defined ones after them, so the linear
system is a prefix of the solution vector. `DevicePlanSource::TermOutput` of such a term reads the solution vector
at that index; `HeldRead::Output` in `TermPlan::via` becomes a column (`TermPlan::direct`) on that reference. The
pattern gains, for each defined unknown, its own row: its diagonal and the columns of its value.
`DerivativeClassification::rates` goes: the defined unknowns are known by construction.

**Assembly** (`device/assembly.rs`, `assemble`). A term that keeps an output a solve reads is stamped as its pair is
today, on the row of its defined unknown: the constant 1 on the diagonal and the right side that goes with it, and
the operator's stamp of the value (`DdtStamp`, `DelayStamp`, `LastAcceptedStamp`, `ConvolutionStamp`; a `DIRECT` one
by `FlowStamp::norton`). Nothing else in the assembly changes: a term that reads the output stamps its partial on
the output's column like any column. After this step alone the stamps are today's (step 1 of section 10).

**The linear layer** (`math/`). A new type, `DefinedUnknowns`, owns the elimination. Made at bind from the pattern
and the list of defined unknowns, in the order in which each is eliminated before those its row reads (the order
exists: bind refuses a cycle). For each defined unknown `o`:

- every stamp `(i, o, g)` of its column and every stamp `(o, j, a)` of its row give `-g * a` at `(i, j)`, and the
  right side of `i` loses `g * b_o`; the diagonal is 1, so there is no division;
- where `j` is a defined unknown eliminated later, the product is a stamp of that column and is carried on;
- the destinations are slots found once, at bind.

It gives the stamps of the reduced system to the factorization (`faer.rs`, `kept_factors.rs`: unchanged, on fewer
unknowns) and, after the solve, **recovers** each defined unknown in the reverse order: `x_o = b_o - sum a_j x_j`.
The Newton solver keeps the whole vector; damping scales the whole update, the recovered part included.

`DefinedUnknowns` is used by the Newton solves (equilibrium, transient stages, jump solves, the homotopy stages) and by
the sensitivity solve along a trajectory (`analyses/gradient/linear.rs`), which solves with the Jacobian of the
accepted step. It is written over the scalar type of the linear system (`NumberScalar`), so it serves complex stamps
too; the small-signal analyses do not use it in the first landing (section 6).

**Convergence** (`tolerances.rs`, `newton_raphson.rs`). MSL §17.1 rule 1 already leaves the rate of a `ddt` out of
the update test; the same holds of every defined unknown, by the same sentence ("it follows from its state").
Rule 2 holds: the row of a defined unknown is a row, with the session's flow `abstol`, and its imbalance at an
iterate is `held - operator(value)`, the remainder of the linearization. So what counts as converged is what counts
today for a rate; for a `delay` value and a `last_accepted` value the update test goes (their rows stay). Proposed
text of the last sentence of §17.1 rule 1, **for the user (Q-B)**:

> A quantity the solver defines from others (the rate of a `ddt`, the value of a `delay`, of a `last_accepted` or of
> a `convolve` read in the model, an explicit node) is no unknown of this rule: it follows from what it is defined
> from, whose unknowns are tested here, and rule 2 holds the row that gives it.

The Resolution "the rate of a `ddt`" stays as written.

**The first iterate, a stage, an acceptance, a checkpoint.** A defined unknown is an entry of the solution vector, so
the predictor, the Newton buffer, `push_stage`, `accept`, `AssemblySnapshot` and the re-entry state treat it as they
treat the unknown it replaces. `settle_outputs` keeps computing the outputs no solve reads.

### 5.4 Explicit nodes

§6 rule 19 says an explicit node that only its own module reads has no unknown. Appendix C.1.2 note 7 lists where the
lowering cannot substitute the expression and gives the node an unknown: read through a child, contributed below the
top level or over a `let` read before it, given an initial value, named as a value. Each such node is today a node, a
potential branch and a flow.

With section 5.1 the lowering has a second way that needs no substitution: the node is a `DIRECT` term that names no
pin, whose value is the contribution, and each read is a read of its output. The elaborator marks the node (a side
table of the body, `Body::defined_nodes`: node to the root expression of its contribution; `Ir::check`, the printer
and the parser of the IR text learn it), and the plan makes the term. The cases of note 7 that remain with a real
unknown are a node a port of an instance compiled apart reads, and a node given an initial value (`= v`: a hold
needs a row). Note 7 is informative and is rewritten to say so; no rule of the language changes.

The pair deck has 177 such nodes (the result `y` of each `laplace_nd`, and the source's `wave.y`): 354 unknowns.

### 5.5 Which partials are declared

Section 1, finding 1. This design needs `FunctionPlan::partials` narrowed to the structure
(`derivatives-design.md` section 6.6, step 8, question Q1 there). It adds nothing to that step and asks that it land
before step 2 here.

### 5.6 Switch-branch flows

A branch that takes a potential contribution in one arm and a flow contribution in the other keeps its flow as an
unknown, and its kind is chosen per solve (§11 rule 3). In the flow kind its row is `f - i = 0`: a definition, but
only in that solve. The std MOS models write their `ic` holds so
(`if icvds.is_some() && held { v(d, s) +> ... } else { i(d, s) +> 0.0 }`, `held = analysis(Transient) && is_static()`):
three flows for each transistor, 6 of the 11 unknowns the inverter keeps.

The design does not eliminate per solve. It proposes the smaller thing: §11 rule 3 fixes the kind at elaboration
"when the selector depends on params only". A selector `p && s`, with `p` of params and `s` of the solve, is decided
by the params when `p` is false. Proposed Resolution under §11 rule 3, **for the user (Q-D)**:

> **Resolution.** A selector whose value the params of the instance decide whatever the solve holds (`p && s` with
> `p` false, `p || s` with `p` true) is one that depends on params only.

The inverter then has 5 unknowns, ngspice's count less the ground. The params that decide are structural
(`STRUCTURAL`, as `rd` is today for the inner drain node).

## 6. Each reader and each analysis

| reader | effect |
|---|---|
| step records, probes by name (`analyses/transient.rs` `full_snapshot`, `circuit/result.rs`) | None: a defined unknown is an entry of the solution vector under the name its pin had. |
| convergence (`tolerances.rs`, `newton_raphson.rs`) | Section 5.3: the update test leaves every defined unknown out; the residual test keeps its row. |
| truncation (`ddt_states`, `math/integration.rs`) | None: it reads the term's state, not the rate. |
| a site only the host reads | None: as today, computed after the solve. |
| equilibrium, DC sweep, homotopy | Use `DefinedUnknowns`. The rows of a `ddt` output are `o = 0`, of a `delay` `o = value`. |
| transient, jump solves | Use `DefinedUnknowns`. `(w, p)` are what the operator's stamp writes today. |
| gradients along a trajectory (`analyses/gradient.rs`) | The sensitivity vector keeps every reference (line 315). Its linear solve uses `DefinedUnknowns` with the step's Jacobian and recovers the defined part; the right side of a defined row is the one the pin's row has today (`history_tangent.rs`; to be confirmed at step 2). ABI §6.1.2 rule 5 is unchanged. |
| AC, noise, tf, sp, sens, pz (`device/small_signal.rs`, `assemble_ac`, `transcendental_entries`) | First landing: the matrix keeps the defined unknowns, with the solver's own row. The stamps are today's, complex ones and the transcendental entries of a `DELAY` included, so every small-signal result is unchanged. One factorization per frequency is not where time goes. Step 7 moves them only if a measurement asks. |
| pss | The shooting transient uses `DefinedUnknowns`; the re-entry state and the flows it reads (`pss.rs:408`) are entries of the vector as today. |
| the adjoint of `sens` | Stays on the full matrix with the small-signal analyses. |
| the digital boundary | A reaction that reads a rate reads `TERM_OUTPUT` at the accepted solution of its instant (the table cell of section 5.1); the sample is the entry of the vector. Events and commits do not change. |
| fused units (`FusionPlan`, `print/fused/`) | A fused unit has one plan, whose sites are its members'. Nothing is expected to change; step 1's tests include the fusion tests. A definition read across two units compiled apart stays an unknown (section 5.4). |
| limits | A limit's proposed value may read an output; its columns then hold the defined unknown, and the chain `g * dx/dunknowns` of §6.2 carries it like a pin. |
| crossings, operating-point variables, traces | None. |
| a singular matrix (`math/singular.rs`) | The reduced matrix is diagnosed as the full one is. A defined unknown cannot be the singular one: its pivot is 1. |
| messages that name an unknown (`circuit/bind.rs` `describe`) | A defined unknown is named `flow of <instance> (<term>)` as its pin was; the term carries the pin's name. A non-finite output (`E0507`) names the instance and the term. |
| `OWNS_LIMIT_CORRECTION`, the hand-written devices of `piperine-device-fixtures` | A fixture that declares a private rate pin keeps working: the contract still allows it. Step 1 moves those that mirror generated code. |

## 7. With the derivatives design, and Q1

- **Which columns still exist.** A read of an output is a read the function differentiates by, so it stays a column
  of `FunctionPlan::slots` (E1 of the derivatives design: "the result of a site has tangent 1.0 by its own read").
  The count of columns does not fall, except that a `last_accepted` output needs no partial (its `w` is 0, ABI §6.1.2
  rule 3): 9 of the 38 columns of `Mos2`. With today's passes of `RealDual<4>` that is 10 passes down to 8; with
  written tangents a column costs its own statements either way.
- **What falls** is on the solver's side: for `Mos2` 17 `DIRECT` terms, their writes and unit partials, and the 17
  rows and columns.
- **Q1** (undeclared structural zeros): a precondition here (section 5.5). The derivatives design counts 92 partials
  not zero by structure of 241 declared for `Mos2` and 114 of 458 for `Vbic`; the spike here finds 187 of 924 stamps
  of the inverter and 1700 of 10797 of the diffamp not zero in three dumped iterations.
- **Order.** Steps 1 to 2 of this design touch the plan's sites, the printer's read of a site and the solver. The
  derivatives design touches the block and the partial expressions. They meet in `print/analog/site.rs` and
  `history.rs` (its step 6) and in `FunctionPlan::partials` (its step 8). Land derivatives step 5, then this design's
  step 1, then derivatives step 8, then this design's step 2.

## 8. The spike

### 8.1 How it was made

1. `probe-all.patch` (the solver lane's `probe.patch` and `instr.py`, and `probe2.py` of this lane) was applied to
   the worktree, built once as `walk_matrix` in release without LTO, and reverted. It times the parts of an iteration
   and writes, at chosen transient assemblies, the name of every unknown and every stamp with the term it comes from
   (`dump/<deck>/names`, `stamps-<n>`). Dumped: assemblies 3, 2000 and 20000 of the inverter and the diffamp; 3, 400
   and 2000 of the pair, whose run was stopped at 170 s.
2. `analyze.py` reads a dump and makes the variants: *today*; *definitions gone* (each rate, `delay` value and
   `last_accepted` value solved from its own row and substituted stamp by stamp, then each pair of a node whose row
   holds one flow alone and that flow); either with the stamps that are 0.0 in every dump left out; and, for the pair,
   the 288 filter states solved from their rows too. It counts unknowns, positions and stamps, and solves each variant
   to compare the solutions.
3. `kernel.rs` (`rustc -C opt-level=3`, no crate) takes a variant's stamps: each stamp goes to a slot found once; the
   factorization is a right-looking elimination in an order found once (Markowitz count, a pivot at least 0.01 of the
   largest of its column) replayed over slot indices, as Sparse 1.3 does in ngspice. It times stamping, factoring and
   solving apart, the least of 25 rounds, pinned to one core.
4. ngspice 47 on the three `.cir` twins with `.options acct` and `rusage all` (`ng/`).
5. `msl/pole.msl`, `pole2.msl`, `pole_check.py`: section 9.

### 8.2 Structure

In section 1. The own entry of every eliminated row was the same number in every dump (1.0), for all 34, 104 and 200
sites. The solution of each reduced system against the full one: largest relative difference 2.0e-11 (inverter),
1.3e-7 (diffamp, on entries near 1e-9), 6.0e-16 (pair), by a dense solve in Python.

What is left after the definitions go:

| deck | left | of which |
|---|---|---|
| inverter | 11 | 3 nodes, 2 source flows, 6 switch flows of the `ic` holds (section 5.6) |
| diffamp | 145 | 116 nodes, 29 flows (26 of them two branch flows of each `Vbic`; which branches was not looked at) |
| pair | 304 | 288 states of the pole sections, 9 nodes, 7 flows |

### 8.3 Time of the linear algebra, kernel, microseconds (stamp / factor / solve, sum)

| deck | today | today, zeros out | definitions gone | definitions gone, zeros out |
|---|---|---|---|---|
| inverter | 0.91 / 0.29 / 0.31, 1.51 | 0.19 / 0.11 / 0.21, 0.51 | 0.46 / 0.05 / 0.07, 0.58 | 0.13 / 0.02 / 0.05, 0.19 |
| diffamp | 6.91 / 5.72 / 3.35, 15.98 | 1.24 / 2.04 / 1.72, 5.00 | 6.69 / 4.00 / 1.86, 12.55 | 1.27 / 1.43 / 1.21, 3.91 |
| pair | 4.14 / 13.45 / 6.67, 24.26 | 1.51 / 2.41 / 3.67, 7.59 | 4.66 / 11.15 / 4.16, 19.97 | 0.63 / 0.89 / 1.24, 2.76 |
| pair, pole sections as exact steps | | | | 0.04 / 0.07 / 0.10, 0.21 |

Against ngspice's factor and solve of an iteration: 0.14 us (inverter), 7.8 us (diffamp), 0.55 us (pair).

### 8.4 Before and after in the product

Before is measured (section 2). After is **not measured**: no product code was written. Two readings of the same
counts:

| solver's part of an iteration (stamps, entries, factor, solves, remainders), us | inverter | diffamp | pair |
|---|---|---|---|
| product today, measured | 41 | 411 | 233 |
| the same at today's price per stamp, position and operation, with the counts of "definitions gone, zeros out" (stamps and entries by stamps, factor and solves by the kernel's ratio, remainders by positions) | about 5 | about 73 | about 33 |
| the kernel's floor for those counts | 0.2 | 3.9 | 2.8 |
| twice ngspice, the whole iteration | 5.0 | 86 | 10 |

### 8.5 Not measured

- Any time of the product after the change.
- "Everything else" (14 and 219 us an iteration: the evaluation after each stage, the convergence test, records) and
  how it moves with fewer unknowns.
- Whether a stamp that is zero in three dumps is zero by structure. The counts "zeros out" are a sample.
- Growth with the size of the circuit. The kernel's setup is dense and was not run on the large families of the
  solver lane. What the counts say: a `Vbic` brings 8 unknowns of its own today and 0 after, a `Mos2` 17 and 0 (3
  switch flows remain until section 5.6), so the unknowns grow with the devices as ngspice's do.
- The pair deck to its end, and the pair deck with its model rewritten (section 9 measures one pole).
- Compile time. The shapes get smaller (section 5.2); `rustc` was not timed.
- AC, noise, pz, pss and gradient runs.

## 9. The coupled lines

### 9.1 What the std model is

`std/spice/line/coupled.msl` is not a ladder. It takes the lines to the modes of `L` and `C`, gives each mode a
`delay`, and writes the dispersion of the loss as Padé pole sections `laplace_nd::<1, 2>`, `<1, 3>`, `<2, 3>`: what
`cplsetup.c` and `cplload.c` do. The 858 unknowns of the pair deck are 176 pole sections, each with one or two
states `w`, a result node `y` with its branch flow, and a rate; and 24 delay values. 32 of the sections belong to the
arm the deck does not take (`if approximation.coupled`): both arms are placed, as the condition is a value of the
run.

ngspice has none of these in its matrix. `cplload.c` keeps one number for each pole (`cnv_i`, `cnv_o`) and advances
it at each accepted point by a closed formula (`update_cnv`, from line 584: `exp(x h)` of the pole times the old
value plus the input's part); the matrix sees a constant conductance `aten + h/2 * C` on the port rows
(lines 293 to 296). 11 equations.

### 9.2 The forms

| form | unknowns of the pair deck | cost of an iteration | accuracy | in MSL today |
|---|---|---|---|---|
| today: each pole a state-space filter integrated by TR-BDF2 inside Newton | 858; 304 after this design | kernel 2.8 us after this design and Q1; the line's block still computes 176 filters and their partials | the parity cell `pair_crosstalk` (not re-run to its end here); one pole against its exact response: 1.2e-5 at a 20 ps cap, 1.3e-4 at 200 ps, 6.6e-4 at 1 ns | yes, it is the model |
| each pole advanced by its exact step from the last accepted point (`last_accepted`), `convolve` outside a transient | 16 after this design | kernel 0.21 us; the block computes one `exp` and three products a pole, as `cplload.c` | one pole against its exact response: 4e-15 to 6e-15 at every cap tried, for an input that moves on a line over a step; AC equal to `1/(1 + j w tau)` to the 7 digits printed | **yes: spiked** (`msl/pole2.msl`) |
| the whole dispersive kernel as one `convolve` a mode | as the row above | the history sum of ABI §6.1.1 is over every kept sample, at every step: it grows with the run (20 000 points here) unless compaction drops them | exact for a history that is lines between samples | yes; not spiked; not proposed |
| a ladder of `R L G C` segments | about 10 segments for each rise time along the line: 80 to 160 segments, 2 unknowns each, for each line | a banded matrix of 300 to 600 unknowns | numerical dispersion; no delay is exact | yes; not spiked; rejected |

The exact step, for `tau y' + y = x` over a step `h` with `e = exp(-h/tau)` and `k = (1 - e) tau / h`:
`y1 = e y0 + (1 - k) x1 + (k - e) x0`. In MSL the section keeps three explicit signals (its value, its input, the
time) and reads their `last_accepted`; with section 5 none of them is an unknown. A pair of complex poles has the
same form with `exp(a h) cos(b h)` and `exp(a h) sin(b h)` (`expC`, `multC` of `cplload.c`). Outside a transient
`last_accepted` is `None`, and the section is a `convolve` with the pole's kernel, which gives the equilibrium its
gain and a small-signal sweep its response; in a transient that arm is off for the whole analysis (§17.2 rule 1), so
its history is never kept.

What the exact step gives up: the truncation test no longer sees the pole's state, so the step is set by the rest of
the circuit and by the model's `bound_step(0.9 * least delay)`; ngspice has the same. The error is that of taking the
input as a line over the step.

### 9.3 Proposal

Rewrite the pole sections of `std::spice::line` (`pade.msl`, used by `lossy.msl`, `single_lossy.msl` and
`coupled.msl`) as exact steps, in one private module of that namespace, after steps 1 to 4. `laplace_nd` itself is
not touched: it is the language's filter and its states are unknowns by what it is. This changes numbers of the line
twins and is a change of std models against their parity cells: **for the user (Q-E).**

## 10. Steps, each with its test

Each step is one or a few commits, builds alone and leaves the suite green. Report the gain of each as it lands.

**Step 0. The bench that holds the numbers.** A `test = false` target `iteration_bench` in `piperine-parity` (named on a
`--no-run` line of `examples/buck/README.md`, as the guard requires): it runs the three twins for a fixed number of
steps and prints `GATE` lines: unknowns solved and defined, matrix positions, stamps of one assembly, and the
microseconds of device evaluation, stamps, factor and solves of an iteration (counters kept by the assembly and the
linear system; no probe left in the product's hot path beyond two counters). Test: it builds; its first run is
section 2's table.

**Step 1. The contract, the plan, the printer, the solver's own row.** Sections 5.1 to 5.3 up to the assembly;
`DefinedUnknowns` does not exist yet, so every defined unknown is in the matrix. Tests: (a) `docs/abi` holds the three
texts and `abi-check` passes on every std device; (b) a plan test: the shape of `Mos2` has no private pin and no
`DIRECT` term of a site, and each site read in `terms` is a `TERM_OUTPUT` read with a partial; (c) a solver test with
a hand-written device (`piperine-device-fixtures`): a capacitor written as `i = ddt` read through an output gives the
records of the same device written with a private pin, bit for bit; (d) `PartialsCheck` passes for a partial against
an output; (e) a site whose value reads its own output keeps its pin (the exception), and one built by hand without a
pin is refused at bind by name; (f) every twin of the matrices of `mosfet`, `bipolar`, `line` and the integrated
tests gives records equal to before, bit for bit where the unknowns keep their order, and otherwise each moved
record is listed with its largest relative change; (g) the fusion tests; (h) a reaction that reads a rate
(`source_execution`) is unchanged. Expected gain: none in the solver; 17 terms and writes fewer in a `Mos2` call.

**Step 2. `DefinedUnknowns` in the Newton and the sensitivity solves.** After derivatives step 8 (section 5.5).
Tests: (a) unit, in `math/`: for random sparse systems with unit-diagonal defined rows in chains of depth 1 to 4,
the reduced solve and the recovery equal the full solve to 1e-12 relative, for real and complex scalars; (b) the
Newton iteration counts and the accepted and rejected steps of the three decks are equal to step 1's; (c) every twin
stays inside its `ToleranceContract`, and the records that move are listed with their largest relative change;
(d) the gradient suites of `tests/e2e/gradients` give equal values to their printed precision; (e) `iteration_bench`:
unknowns solved 11, 145 and (with step 4) 304, and the stamps and times against step 1.

**Step 3. The update test (MSL §17.1 rule 1, Q-B).** Small: `UnknownTolerances` leaves every defined unknown out.
Tests: the iteration counts of the three decks, reported; the twins inside their contracts.

**Step 4. Explicit nodes as `DIRECT` outputs (section 5.4).** In `piperine-language/src/elaboration/analog`
(`explicit_nodes.rs`, `explicit_elements.rs`), `piperine-ir` (the side table) and the plan. Tests: (a) `Ir::check` and
the IR text hold the table; (b) a module with a result read by its placer (`laplace_nd`) elaborates to no node and no
branch for the result; (c) each case of note 7 that this step moves has a source test that counts the body's nodes;
(d) the two that remain (a port of an instance compiled apart, `= v`) keep their node, by test; (e) the twins of the
lines and of the sources; (f) `iteration_bench`: the pair deck solves 304 unknowns.

**Step 5. A selector the params decide (section 5.6, Q-D).** In the elaboration of branches. Tests: `Mos2` with no
`ic` has no flow for its three holds, and with `icvds` given keeps that one; the `ic` twins of the MOS matrices;
`iteration_bench`: the inverter solves 5 unknowns.

**Step 6. The pole sections of the lines as exact steps (section 9, Q-E).** In `std/spice/line`. Tests: (a) one section
against its closed-form response in a transient, to 1e-12, and against `1/(1 + j w tau)` in AC, real and complex
poles; (b) every cell of the `line` matrices, and the tests that hold the lines to their exact solutions
(`the_coupled_sine_starts_from_its_operating_point_and_follows_the_exact_line` and its like), unchanged in their
tolerances; (c) `iteration_bench`: the pair deck solves about 16 unknowns; its whole run timed against ngspice.

**Step 7. Small-signal analyses on the reduced matrix.** Only if a measurement of an AC or noise sweep on a large
design asks for it. Tests: every AC, noise, tf, sp, sens and pz result equal to its printed precision.

Order of gain. Inverter and diffamp: derivatives step 8 (stamps 924 to 187, 10797 to 1700), then step 2 (unknowns
47 to 11, 251 to 145; stamps to 103 and 1502), then step 5 for the inverter (11 to 5). Pair: the derivatives design
first (the device is 99 %), then step 6 (304 to 16), then steps 2 and 4.

## 11. What this does not reach

- **The device evaluation.** 50 % of the inverter's iteration, 70 % of the diffamp's, 99 % of the pair's. It is the
  derivatives design's. This design removes writes and partials of a call, not its arithmetic.
- **The price of a stamp in the product.** After every step here the solver's part of an iteration is, at today's
  price, about 5 us for the inverter (the whole budget of an iteration at twice ngspice), 73 us for the diffamp (of
  86) and 33 us for the pair before step 6 (of 10). The kernel's floor for the same counts is 12 to 25 times under
  that. Closing it is the solver lane's work on the stamp list, the slots and the remainders; a list of slots found
  at bind, which `DefinedUnknowns` needs anyway for its products, is the same structure.
- **The inverter takes 3.6 times ngspice's iterations** (the truncation estimate; a spec question of the solver
  lane). At twice ngspice's time for the run, an iteration of ours has 1.4 us.
- **The states of `laplace_nd`** stay unknowns. Only the lines' own sections change (step 6).
- **A switch branch whose selector the solve decides** keeps its flow.
- **A definition read across two instances compiled apart** stays an unknown. With module libraries this case grows;
  it would need a net that is an output, which this design does not propose.
- **The 26 branch flows of the 13 `Vbic`** of the diffamp were not looked at.
- **Both arms of `if approximation.coupled`** stay placed in the lines' model; after step 6 the arm not taken costs
  arithmetic and no unknown.

## 12. Questions for a person

- **Q-A. The three sentences of the ABI (section 5.1): an output may be read in a solve, with a partial; a reaction
  may read one.** Recommendation: yes. It adds no struct, aspect or table, and removes the private pin and the
  `DIRECT` term the front end makes for every site.
- **Q-B. MSL §17.1 rule 1 (section 5.3): the update test leaves out every quantity the solver defines, not the rate
  alone.** Today a `delay` value and a `last_accepted` value are tested as flows. Recommendation: yes; iteration
  counts may fall by a few and are reported at step 3.
- **Q-C. Q1 of the derivatives design before step 2 here.** Without it the elimination multiplies declared zeros
  (section 1, finding 1). Recommendation: yes, and in that order.
- **Q-D. The Resolution under §11 rule 3 (section 5.6): a selector the params decide is fixed at elaboration.**
  Recommendation: yes. The other way is to rewrite the `ic` holds of every MOS model.
- **Q-E. The pole sections of `std::spice::line` as exact steps (section 9.3).** It changes the numbers of the line
  twins inside their tolerances and makes the lines cost what ngspice's do. Recommendation: yes for the lines; no
  change to `laplace_nd`.
- **Q-F. Should a step record keep the defined unknowns?** Today every record holds 34 of the inverter's 47 values
  for them. This design keeps them, so nothing a host reads changes. Recommendation: keep now; decide with the
  records' cost when it is measured.
- **Q-G. Small-signal analyses stay on the full matrix in the first landing (section 6).** Recommendation: yes.
