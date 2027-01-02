# Part V. Execution

This part specifies what every conforming simulator guarantees, in terms a model can observe.
It is an algorithm specification: an implementation **MAY** use any algorithm whose observable
result equals the one stated here. Time is superdense (Lee and Zheng, HSCC 2005). How the
reference implementation meets these guarantees, and where it does not yet, is Appendix C.2.

**Terms defined here:** instant, microstep, time point, event time, tick, time resolution,
due, pending, solve, equilibrium solve, transient step, jump solve, small-signal sweep,
left value, right value, jump, state (of the jump rule), settle phase,
settle commit, operating point, round, sweep point, held node, hold, continued transient,
converged, accepted step, rejected step, scheduled time, located crossing, active (of a
`limit` instance), nodeset.

**Error codes.** This part owns `E05xx`. A run error ends the analysis; the host receives the
code, the instant and the names stated in the table. Rule citations follow §0.2.

---

## 15. Time and the instant

An **instant** is a pair `(t, n)`: a real time `t` and a microstep index `n ≥ 0`. Instants are
ordered lexicographically. Analog values are continuous in `t`, except at a jump (§15.2),
where they have a left value and a right value.

A **microstep** is one iteration of the microstep loop (step 3 below). At each time `t` the
microsteps are numbered from 0.

A **time point** is a time at which the analog solver produces an accepted solution and runs
the time-point procedure. A simulator MAY accept solutions at other times; those are not time
points and `settle` does not fire there. The set of time points is fixed by §17.2.2. An **event time** is a time at which a commit, an
`at` event, a located crossing or a host action is due. An event time is a time point only
when §17.2.2 makes it one.

### Ticks

- **T1.** The **time resolution** is a session option of the host, 1 fs by default. It is
  constant for a session (mixing resolutions is open, G.10). A **tick** is an integer
  multiple of the time resolution.
- **T2.** Every scheduled time is a tick. `at(x)` is scheduled at the tick nearest `x`. A
  commit made at time `t` with `after d` is **due** at the tick nearest `t + d`. A host
  action and the stop time are scheduled at the tick nearest the time the host gave. A
  scheduled time that lies outside the tick range is `E0502`, which names the **instance**,
  the **statement** (the `at`, the commit or the host action) and the **instant** `(t, n)` at
  which the time was computed (Errors, below).
- **T3.** A commit with no `after`, with `d ≤ 0`, or whose due tick is not later than its own
  time `t`, is due at the next microstep, `(t, n + 1)`.
- **T4.** A located crossing (§17.3) is rounded **up** to a tick. The solution is evaluated at
  that tick and the crossing's reactions run there. The expression has crossed where they
  read it. A located crossing never lands before the time where `e` is `> 0` (§17.3 rule 3),
  so the rounding never moves it earlier.
- **T5.** A time point chosen by step control alone (§17.2) need not be a tick. Only the
  settle phase, and the commits it made at the previous time point, act there (S1).
- **T6.** Two event times are equal when they are the same tick. Events and commits that
  should coincide therefore do.
- **T7.** **A scheduled reaction reads the solution at its tick.** When the step clamp raises a
  candidate to a tick, or an instant is due at that tick, the transient step is taken as an
  exact landing on the tick (§17.2.2), and a reaction due there reads the solution at that
  tick, never the solution of an earlier time. With a coarse resolution, a step smaller than
  a tick therefore cannot run a reaction on a solution of up to one tick before.
- **T8.** **An exact stop is not a tick, and its tick runs at it.** Where an
  analysis ends a transient at an **exact** time `x` (§16.3), T2 does not round `x`. The tick of
  that stop is the tick nearest `x`, which lies up to half a tick to either side; an analysis that
  compares two stops may take the tick next to it, less than one tick from `x` (§16.3). The last step
  ends at `x` itself, and the instants due at that tick run there: their reactions read the
  solution at `x`, where T7 would give the solution at the tick, and their commits are made at
  that tick. An instant due at an earlier tick lands on its own tick by T7; one due at a later
  tick is not run. A transient that continues from `x` starts at `x` with that tick already run:
  its first instant is due at a later tick, so none runs twice and none is lost.

> **Resolution.** T2 rounds a half-tick tie toward the later tick. T2 rounds the absolute due
> time `t + d`, not `d`; the two differ only when `t` is not a tick (T5). T3 extends the rule
> "`d ≤ 0` is the next microstep" (§12.1) to a positive delay that rounds to no advance
> (G.60).

> **Resolution**. The stop time of a transient and its largest step, `max_step`,
> are each the tick nearest the time given, by T2. A stop that rounds to zero ticks after the
> start (under half a tick) is refused: no step reaches it. A `max_step` that rounds to zero
> ticks is refused too. The default largest step, the stop time over 100, is rounded to the nearest
> tick in the same way, and is never under one tick. A stop that is exact is not rounded (T8).

> **Resolution.** Tick counts are signed integers of at least 64 bits. A scheduled time
> outside that range is error `E0502`; the stop time is rounded by T2 first, and a stop time
> that rounds outside the range is `E0502` before the run starts.

> **Resolution.** T2 to T4 are held by one test from source each (PROOF-02 AC 3): a half-tick
> tie, a due time `t + d` that lies between two ticks, a delay that rounds to no advance, a
> crossing rounded up, a stop time between two ticks and a time out of range.

### Solves

A **solve** determines the analog unknowns while every discrete carrier and param is held
constant. There are three kinds: the equilibrium solve, the transient step and the small-signal
sweep. The table also names the jump solve, a transient step that §16.2 gives a column of its
own; §16.2 states what each primitive is in each:

| Kind | Definition | Where it occurs |
| --- | --- | --- |
| **equilibrium solve** | Newton on the equations with every `ddt` equal to 0 | each round of an operating point; each `Dc` sweep point (§16, §16.1) |
| **transient step** | Newton on the equations discretized from the previous time point to a later time | advancing a `Transient` analysis (§17.2) |
| **jump solve** | the transient step that reads a jump: the first step after the time point that made it, or the step that arrives at the next time point after a settle commit that is a jump (§15 S3) | §15.2 |
| **small-signal sweep** | one linear solve per frequency of the linearized equations | `Ac`, `Noise` and host analyses built on them (§11.1, §16.3) |

Every solve but a small-signal sweep converges under §17.1. A sweep has no instants: no reaction runs in it and no
carrier changes (§16.2).

### The time-point procedure

At each time point `t` of a transient, after the operating point (§16), a simulator **SHALL**
produce the result of the following procedure.

1. *Land* on `t` (§17.2). The transient step that arrives at `t` is solved once, here, before
   anything at `t` runs, on the left value (the discrete state as it stood before `t`). It
   reads no change made at `t`. Its solution is the solution at `t`.
2. *Collect* what is due at `t`: `at` events, delayed commits and host drives (§23.1.4).
   Collected commits are due at `(t, 0)`. Collected events fire at `(t, 0)`. A host `set` due at `t` is collected here, as a host
   commit due at `(t, 0)`. An `at` is armed only in an analysis with time (§16.1.3): in `op`,
   `dc` and the operating point of `ac` nothing is armed, so none is collected there. What is
   collected is taken in the order of its due tick, and at one tick in the order of §12.1.2.
3. *Microstep loop*, for `n = 0, 1, …`:
   1. *Apply* the commits due at `(t, n)`. Commits to one level of one drive are ordered by
      §12.1.2: by the instant they were made, then by source order over the module's blocks
      (statement order in a reaction, reaction order in the blocks, then execution order of one
      statement); the last one is the value. The order is that of the source whatever the size
      of each reaction, and whether the module's instances run as one fused unit or not
      (ABI §9.2).
   2. *Settle the structure.* Recompute every definition and every `resolve` whose inputs
      changed, in dependency order, loops by relaxation (§8.2.3). Every carrier or param
      whose value changed, here or in 3.1, fires its `changed()` at `(t, n)`. At `(0, 0)` this
      step runs **before the first solve** (§16 step 2): the definitions settle from the
      committed initial values before the equilibrium is solved, so no `cross` compares the
      settled state with an unsettled one.
   3. *React.* Run each reaction whose event fires at `(t, n)`, once, to completion. Each
      reads the state settled in 3.2 and the solution at `t` (step 1), the solution at the tick
      of rule T7. Its commits are due
      at `(t, n + 1)`, or later under T2. An `extern "cosim"` module runs here as one reaction
      (§8.5).
   4. *Exit test.* Leave the loop when nothing is pending at `(t, n + 1)`. A change made at `t`
      is not read by a solve at `t`: the first step after `t` reads it (§15.2), and a value passed
      through within the instant is read by a zero-width solve at `t` (§15.2 rule 4).
4. *Settle.* Every reaction on `settle` runs once, reading the final discrete state and the
   solution at `t`. This is the **settle phase**.
5. *Advance* to the next time point (§17.2). The first step after `t` reads every change made
   at `t`, a host `set` included (§15.2, "Host `set`").

Something is **pending** at `(t, n + 1)` when a commit is due there or an event fires there.
The table fixes the microstep at which each event fires; §13 defines the events themselves.

| Event | Fires at |
| --- | --- |
| `s.changed()` | `(t, n)`, when `s` changed in step 3.1 or 3.2 of microstep `n` |
| `at(x)`, scheduled at tick `t` before `t` was reached | `(t, 0)` |
| `at(x)`, armed or re-armed in microstep `n` with a time equal to `t` (§13 rule 4) | `(t, n + 1)` |
| `cross(a)`, located at `t` (§17.3) | `(t, 0)`, after the solve of step 1 |
| `cross(a)`, across a jump read by the step to `t` (§15.2.4) | the same: `(t, 0)`; it is not located |
| `settle` | the settle phase of `t`; no microstep |
| `at(x)` in an analysis without time | never armed (§16.1.3) |
| `a \|\| b`, `ev && c`, a function or module returning `Event` | whenever its definition (§13) fires from the rows above |

> **Resolution.** In the settle phase the only primitive event that has fired is `settle`.
> An event read as a `bool` there (§13 rule 2) is true only if `settle` makes it fire.

**Event times that are not time points.** At such a time `t`, steps 2, 3.1, 3.2, 3.3 and 3.4
run, in the same order. Steps 1 and 4 do not:
by §17.2.2 nothing at `t` probes and nothing that `analog` reads can change. These instants run in increasing order of `(t, n)`,
interleaved with the time points.

> **Resolution.** The step list for an event time that is not a time point is stated here; the
> source design states only that such an instant "is not a time point" and that `on settle()`
> does not run there.

### Invariants

A conforming execution satisfies all of the following at every instant.

- **I1. Determinism.** The result is a function of the source, the param values, the session
  options and the sequence of host actions. No rule depends on evaluation order within a
  microstep (§12.1.1–§12.1.3).
- **I2. Snapshot.** Every reaction of microstep `n` reads the same discrete state. No commit
  made at `(t, n)` is visible at `(t, n)`.
- **I3. Order.** Instants take effect in increasing order of `(t, n)`. A commit never applies
  at an instant earlier than or equal to the one that made it.
- **I4. Constancy.** Every discrete carrier and every param is constant during a solve.
- **I5. Agreement.** The solution at a time point `t` was solved with the discrete state as it
  stood before `t` (the left value). Every change made at `t` is read by the first step after
  `t` (§15.2).
- **I6. One solve per time point.** A reaction at `(t, n)` reads the solution at `t`, solved
  once in step 1.
- **I7. Termination.** The loop exits or the analysis fails with `E0501`. The bound on the
  number of microsteps per time is a session option (Appendix C.2 gives the default). Raising
  a bound never changes a result that did not hit it.
- **I8. No trace of rejection.** A rejected step (§17.2.3) leaves no observable effect,
  except the records `analog` wrote during it (§19 rule 3).

> **Resolution.** I3 and I8 make the ordering an as-if rule. An implementation **MAY** execute
> instants speculatively before the enclosing step is accepted, provided a rejected step
> undoes them. A commit made at an event time `t'` and due at a time that can touch `analog`
> makes that due time a time point, even when it precedes the tentative end of the step.

### The settle commit

A **settle commit** is a commit made by a reaction in the settle phase that is due at the
next microstep under T3. It is an ordinary commit with one fixed due instant.

- **S1.** A settle commit made at time point `t` is due at `(t_next, 0)`, where `t_next` is
  the next time point. There it fires `changed()`, and reactions to it run in that instant's
  loop like any others.
- **S2.** Unlike every other change due at `(t_next, 0)`, which applies after the step that
  arrives at `t_next` is solved (§15.2), the commit applies before that step, so the step
  reads the value it gives that carrier, and the definitions and `resolve`s that follow from
  it. When other settle commits to the same level are due, the step reads the winner under
  §12.1.2.
- **S3.** The solver delivers a settle commit to the analog side when the settle phase of `t`
  ends: the step that arrives at `t_next` is a landing and reads it. Settle commits **continue a
  motion** when no value `analog` reads changes by more than ten times what the settle phase of the time
  point before changed it. The change of a number, of any type, is the difference of the two values; a value
  that is no number (a `bool`, an `enum`) changes by 1; a struct, a tuple or an array changes by the largest
  change of its parts, so a `Logic<N>` by that of its two planes, which is 1 for one level; a struct whose
  `Repr` is written by hand changes by the difference of its encodings. A change made after a shorter step
  counts in proportion to the length of the steps. The step that reads commits that continue a motion is
  an ordinary step: the integrator does not restart, and the step is sized and tested like any other. Any
  other settle commit is a **jump**: the integrator restarts, and the step that reads it is the step that
  reads a jump (§15.2 rule 6), first order and sized and tested by that rule. A settle commit that changes
  a value the settle phase before left as it was is a jump, and so are the first after the operating point
  and one the operating point holds. A reaction that samples a moving quantity at every time point is thus
  an explicit lag of one step that costs no restart (§9, example C). A commit due at
  `t_next` that is not a settle commit is run after the solve of `t_next` like any other change at
  `t_next` (§15.2).
- **S4.** Event times strictly between `t` and `t_next` read the old value.
- **S5.** If the step to `t_next` is rejected, the commit moves with `t_next`.
- **S6.** Where time does not advance, the next time point is the next sweep point (§16.1).
  A settle commit made at the stop time is dropped, unless the transient is continued
  (§16.4.1); then it is due at microstep 0 of the first time point after the stop time.
- **S7.** A commit made in the settle phase with a delay that advances time (T2) is an
  ordinary delayed commit. It is not a settle commit, and S2–S3 do not apply to it.

> **Resolution.** S7 and the second sentence of S6 are stated here. A settle commit made in an
> analysis without time that is run at a transient's last instant is gone with that analysis
> (§16.4 rule 3).

### What each kind of code reads

| Code | Discrete carriers and params | Analog values |
| --- | --- | --- |
| `analog` | constant for the whole solve | the current iterate |
| a reaction at `(t, n)` | settled at microstep `n` (step 3.2) | the solution at `t` |
| a reaction on `settle` | the final values of the time point | the solution at `t` |
| a definition | settled in dependency order within the microstep | none (§8.2.5) |
| a located `cross` expression | constant between event times | the solver's solution along the step |

The operating point and the instant an analysis ends are always time points (§17.2.2).
`settle` therefore fires at least there, also in a design with nothing analog.

### Errors

| Code | Condition | Phase |
| --- | --- | --- |
| `E0501` | The microstep loop at one time does not go quiet within the session's bound. The report names the carriers that kept changing. | run |
| `E0502` | A scheduled time lies outside the tick range. The report names the **instance**, the **statement** that scheduled it (the `at`, the commit or the host action) and the **instant** `(t, n)` at which it was made, not the time in seconds alone. | run |
| §8.2.3 | A loop of resolved drives still moves after its bounded passes (`E0511`). The report names the loop's drives. | run |

### 15.1 An instant, traced

`Front` (§0) with `vin` crossing the upper threshold at `t = 10 ns`, exactly when `clk` rises. 10 ns is a time point: a crossing is located there
(§17.2.2). The order is the rule's: the solve at `t` comes first (step 1), the located crossing fires at microstep 0 together with every other
event due at `(t, 0)`, and a change a reaction makes is read by the step that follows (§15.2).

| Step | Instant | Applied (3.1) | Definitions (3.2) | Events fired | Reactions commit (3.3) |
| --- | --- | --- | --- | --- | --- |
| 1 | 10 ns | — | — | — | the solver lands on the located crossing and solves `t` on the left value |
| 2 | 10 ns | — | — | — | collected: the commit of `clk` |
| 3 | (10 ns, 0) | `clk ← H`, from its clock source | `d` unchanged | `clk.rise()` and the crossing, both at microstep 0 | `q <- d` reads the old `d`; `above_th <- true` |
| 3 | (10 ns, 1) | `q` (unchanged: it takes the old `d`, which is false), `above_th` | `d ← H` | `above_th.changed()`, `d.changed()` | none listens to them |
| 4 | 10 ns | — | — | `settle` | no reaction on `settle` |
| 5 | — | — | — | — | time advances |

No jump: `Front` has no `analog` block, so no step reads a change made at 10 ns. At `(10 ns, 1)` nothing is pending at microstep 2, so the loop
exits. The two events of microstep 0 are simultaneous (§13 rule 18): the crossing was located by the solve of step 1, which precedes
every reaction, so it fires at microstep 0 and not after the commit of `q`.

The flip-flop took the value from before the edge, as hardware does: `q` stays false and `d` becomes true. The comparator's new output reaches
`q` at the next clock edge.

The trace is run from source by a test whose records list the instants, the applied values and the reactions in this order.

### 15.2 The jump

A **jump** is the change, at one time `t`, of something `analog` reads at `(t, n)`: a discrete
carrier or a param. The last solution accepted before the change is its **left value**: the
solution at the time point whose instant makes the change. The **right value** is the solution of the first
transient step that reads the change. One rule defines the jump:

**A jump has no solve of its own.** The change is read by a transient step (§17.2) and by
nothing else. The solver lands exactly on the time `t` of the change (§17.2.2). Which step reads
it depends on when the change is made:

- **At `t`.** The step that arrives at `t` solves on the left value, the discrete state as
  it stood before `t`, and reads no change: it is an ordinary step, tested for truncation
  error like any other (§17.2.1). What is due at microstep 0 of `t` (a commit, an `at`), the
  microsteps that follow from it (commits with no delay, definitions and `resolve`s) and every
  change a reaction that reads the solution at `t` makes (a crossing found by that solve, a
  converter's threshold, a probe) run after that solve is accepted. The first step after `t`
  reads all of them: it restarts the integrator and is sized and tested by rule 6. A settle
  commit is a change due before the solve of `t_next` (§15 S3): the step that arrives at the
  next time point reads it, and rule 6 sizes and tests that step likewise unless the commit continues a motion.
- **A host `set`** is a host commit at `(t, 0)`, read by the first step after `t`, with the
  restarts of the paragraph below.

When several changes occur at one `t`, in successive microsteps, the step that reads the first
of them reads them all. A value that one of them gives and a later one takes back within the
instant (a pulse) is not lost: a zero-width solve at `t` reads it (rule 4).

**Host `set`.** A `set` due at `t` lands the solver on `t` but is not applied before the step
that arrives there: that step is tested for truncation error like any other and does not read
the set. The set is a host commit due at `(t, 0)`: it applies after the step to `t` is
accepted, like any other change at `t`, so the reactions of `(t, n)` and the settle phase of
`t` read it. The first step after `t` reads it. That step is tested with the first-order estimate of rule 6, restarts
the integrator, and its size restarts at a tenth of the last step (Appendix C.2). The step is a
transient step that reads the change, so the set has no solve of its own.

**Dynamic semantics.** The following hold with no further rule.

1. **The arguments of `ddt` are the states.** A **state** is the argument of one `ddt`
   instance. The integrator's history carries each state across a jump, to the accuracy of the
   step and not as an exact limit at one time. A capacitor keeps `c·v`, an inductor keeps
   `l·i`, an `idt` keeps its integral. Everything else (algebraic unknowns, flows) is free and
   is solved for.
2. **A constraint may force a state to move.** The step that reads the jump takes the new
   value of the constraint, and the sum of the states over each cut the constraint closes is
   conserved by that step, to the accuracy of the step. Shorting a 1 pF capacitor at 1 V to a
   3 pF one at 0 V gives 0.25 V on both at the first step that reads the jump (Appendix F.5).
3. **A state multiplied by a carrier keeps the product.** In `ddt(q)` with `charge(q) +> c * v(p, n);` and `c` a
   `Bit<f64>` that jumps, `c·v` is carried and `v` moves. Charge is conserved.
4. **Probes and `cross` read solutions that exist.** A reaction at `(t, n)` reads the latest
   solution (§15 step 3.3), the solution at `t`, solved on the left value until a step has read the change. A crossing
   that a change makes is found between the left value and the right value. It is not located
   (§17.3): it fires at the time point of the step that reads the change, at microstep 0 after that
   step's solve (§15 step 1), so never before the change that caused it. **When the
   reactions of that crossing change a carrier or a param that `analog` reads, the step is
   retaken to the same time `t` with the change, and the retaken solution replaces the first.**
   The retaken step is exempt from the truncation-error test, since it lands on the same `t` and
   cannot be taken smaller; it restarts the integrator like every step that reads a change
   (rule 6). The reactions that ran are not run again. A crossing that
   the retaken solution makes, and the first did not, fires at the next microstep of `t` and may
   retake again. A step that reads no jump never retakes, and neither does a crossing whose
   reactions change nothing `analog` reads. More retakes at one `t` than the operating point's
   round bound fail as `E0504`, naming the instant. A change due before the solve that a settle
   commit makes (S2, S3), unless it continues a motion, is a jump like any other: the step that reads it retakes by this rule.
   The instant's microstep numbering goes on across the rounds: a crossing only a retaken solution makes fires at the next microstep of `t`, and the settle phase that follows runs after the last microstep, so its records are stamped `(t, last)` (§19). The instant's settle phase runs once, after its last round, so a retake never runs an
   `on settle()` reaction twice at `t`, and the settle commits it holds are the ones the analog side
   is given.
   **A value passed through within the instant is read by a zero-width solve.** A carrier or a
   param that `analog` reads **passes through** a value when it holds that value at the end of one
   microstep of `t` (step 3.2) and loses it at a later microstep of `t`, as the high of a pulse
   that rises and falls within the instant does, whatever host watches suspend the instant
   between. The instant does not leave it behind, so the first step after `t` cannot read it.
   When the microstep loop of a transient time point passes through a value, a **zero-width
   solve** at `t` reads every change the loop made: each carrier or param that passed through a
   value at the first value it passed through, every other one at its value after the loop. A
   zero-width solve is solved at `t` as a backward-Euler step of width ε = 10⁻⁶ tick from the
   solution at `t`, its time kept at `t`. Every state is carried from that solution (rule 1): it
   moves by at most ε times its derivative, far below any tolerance, so an integrand gains no
   area that a tolerance can see, whatever the step that arrived at `t` (a pulse of zero width
   has zero area). A constraint the values force moves its states as
   in the step that reads a jump (rule 2): an `idt` whose `reset` holds takes its `ic` there.
   Its solution replaces the solution at `t`, the reactions that ran are not run again, and a
   crossing only that solution makes fires at the next microstep of `t`. When the reactions of
   that crossing pass through a value or change a carrier or a param that `analog` reads, another
   zero-width solve at `t` reads it; a retake of the step would undo the reading before it. The
   round bound and `E0504` are the retake's. A value passed through is read by a zero-width
   solve even at a step that read a jump: the change rule 4 would retake the step with is read
   with it. The settle phase runs once, after the last solve at `t`, and reads its solution. The
   first step after `t` reads what the instant leaves behind: it reads a jump (rule 6). In an
   operating point, a round solves the equilibrium again (§16), which carries no state, and a
   value passed through is not solved; a host `set` between two runs, which solves nothing, makes
   no zero-width solve either. The run's statistics count the zero-width solves by cause.
5. **Other instance state is untouched.** `delay` keeps its history and `limit` its last
   value. `idt`, `slew` and `transition` have no rule of their own: their state is a node
   under `ddt` and discrete carriers.
6. **The integrator restarts when a step reads a change.** Four steps restart the
   integrator: the first step after the operating point (H2), the first step after a time
   point whose instant changed a carrier or a param that `analog` reads (a landing at which
   nothing `analog` reads changed restarts nothing), the step that arrives at a time point
   after a settle commit that is a jump (S3), and the step that reads a host `set`. Restarting, the trapezoidal stage drops the previous
   derivative and runs as backward Euler over its sub-step. **The step that reads a jump is
   first order throughout: its second stage also runs as backward Euler, over the whole step
   from the step's start, so the derivative it ends with is the change of each state across
   the step divided by the step. The step after it takes that derivative as its previous
   derivative.** The first step after the operating point keeps its BDF2 stage unless the
   operating point holds a settle commit, which that step reads as a jump (S3) and takes first order. After a host `set` the step size also restarts
   at a tenth of the last step (Appendix C.2). **The step that restarts the integrator after a
   change or a host `set` is at most a tenth of the smaller of the last accepted step and the
   time from `t` to the next scheduled time point, and never larger than the controller's
   proposal; the first stage is first order, whose error grows with the square of the step.** A step that
   reads only a jump that settle commits made (S3), right after a step that read a jump, is not cut again: the controller
   sizes it, so that carriers that jump at every time point do not stop the run.
   **The step that reads a jump is tested for truncation error with the first-order estimate
   of its two stages, against the tolerance of §17.2 rule 1; a step that fails is rejected and
   retaken smaller, and it is still the step that reads the jump.**
   In every other case the controller's proposal is kept.
7. The step that reads a jump converges under §17.1. Each primitive has in it the meaning of
   the "Jump solve" column of §16.2, which is the meaning in a transient step.
   `is_static()` is false and `now()` is the time of the step.
8. A jump that leaves a node with no path to `gnd` except through `ddt` terms is still
   determined, because the step discretizes those terms.
9. A jump whose constraints contradict each other, such as two potential sources in a loop,
   fails as a singular solve (`E0503`).
10. Sensitivities across a jump are those of the states carried and of the step that reads it
    (§23.3.2).

> **Resolution (**Approved**: 2026-11-25 - user: "Essas pendencias, pode decidir tu").** The value passed through within an
> instant and the zero-width solve that reads it (rule 4) are stated here. Before them the step
> after `t` read only what the instant left behind, so a pulse that ended where it began never
> reached `analog`, and `idtmod` (§22.2.9), whose wrap is a pulse of `seat`, never wrapped. A
> retake of the step to `t` would read the pulse too, but over the whole step: an integrand that
> reads it would gain an area of the step times its value, which depends on the step, where a
> pulse of zero width has none. The zero-width solve is a backward-Euler step of width
> ε = 10⁻⁶ tick and not a solve with every state fixed: a constraint that moves states (rule 2)
> then conserves them over each cut it closes as the step that reads a jump does, and each state
> moves by at most ε times its derivative. The solver runs the order of §15: the step to `t`
> first, on the left value, then the microsteps of `t` (MD-62).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0503` | A solve of any kind is singular. The report names the branches, or the node, that make it so. | run |
| `E0504` | A transient step that reads a jump does not converge (§17.1), or the crossings of one instant retake the step more often than the round bound (rule 4). The report names the instant and the carriers or params whose change caused it. | run |

**Example.** Appendix F.5 traces the charge-sharing jump row by row.

---

## 16. The operating point

The **operating point** is the state an analysis starts from: an analog equilibrium and a
digital state that agree. It is the instant `(0, ·)` of §15 with an equilibrium solve in place
of the transient step, since there is no earlier time point to step from. The solve comes after
the commits of microstep 0 and before its reactions, and a change `analog` reads made after it
starts another round (step 4) instead of waiting for a step.

**Procedure.**

1. *Elaborate*: check params, run generation. Every discrete carrier is given its initial
   value, written or `Default::default()` (§3.3.4); a carrier whose type has no `Default` and
   no initial value is `E0187`.
2. *Commit the initial values* at `(0, 0)`: every `= value` of the design, and every drive
   the host made before the run (§23.1.4). This is step 3.1 of §15. Definitions and
   `resolve`s then settle, and `changed()` fires (step 3.2; §13 rule 6), **before the
   equilibrium is solved**: the first solve reads the settled state, so the first round has no
   definition still at its unsettled value and no `cross` fires from a state the second round
   corrects. A `set` made before the run binds the param; it is not a change (§5.3.11).
3. *Solve* the equilibrium with that state. Newton starts from the host's nodesets (§18),
   else from the nodes' `= value`, else from zero; at a sweep point after the first it starts
   from the point before (§16.1 rule 5). A start value reaches the devices: the circuit is first
   solved with each given node tied to its start value, and then, the ties gone, as it is, from
   that solution. When the tied circuit does not converge, the start values are the first iterate
   alone. When Newton alone fails, the simulator
   uses continuation methods. A continuation method **MUST NOT** change the answer: the last
   solve is of the unmodified circuit.
4. *Run the microstep loop*, starting with the reactions of `(0, 0)` (step 3.3 of §15),
   which read that solution. At the end of the loop, when something `analog` reads has
   changed, the equilibrium is solved again, and `cross` compares the two solutions (§13
   rule 5). This is a new equilibrium, not a jump: there are no states to carry. The number
   of rounds is bounded; exceeding the bound is error `E0506`.
5. *Settle* once (the settle phase of §15) and start.

A **round** is one equilibrium solve of an operating point: the solve of step 3 is the first,
and each re-solve in step 4 is another. `is_static()` is true through the whole instant,
every round of it (§11.1).

**Dynamic semantics.**

- **O1.** `cross` needs two solutions, so it cannot fire on the first round. A crossing that
  must be right at time 0 is the stdlib `above` (§13, §22.2).
- **O2.** A crossing found between round `r` and round `r + 1` fires at the microstep after
  the one that caused round `r + 1`.
- **O3.** In a `Transient` analysis, time advances from this instant. A delayed commit made at
  `(0, n)` is due at its time (§15 T2). `at(x)` is armed in a `Transient` analysis only, and
  with `x` at tick 0 it is armed with a time equal to the current one and fires at `(0, 1)`
  (§13 rule 4); a time that rounds to a negative tick never fires. In `op`, `dc` and the operating point of `ac` no
  `at` is armed.
- **O4.** A settle commit made at the operating point follows §15 S1 and S6.
- **O5.** `transition`, `zi_nd` and `inertial` seed their state under `is_static()`
  (§22).

> **Resolution.** O2 and the `at` clause of O3 apply §15's event table to the operating point.

**Held nodes.** A node's `= value` is where Newton starts. In a transient it is also held.

- **H1.** A **held node** is a node declared with `= value`, during the operating point of a
  `Transient` analysis. Through step 3 and every round of step 4 it is tied to that potential by a
  potential source to `gnd`, the **hold**. The hold is removed as the first step begins
  (SPICE `.ic`). The row at the start time
  is that held solution: every `ddt` is 0 in it, so a capacitor on a held node shows no current there and the hold
  carries what the rest of the circuit puts into the node, as the first row of ngspice with `.ic` and no `uic` does.
- **H2.** The first step starts from the held solution, with the arguments of `ddt` as its
  states (§15.2.1). The release is not a jump. A held node with no `ddt` on it moves
  freely in that step, which the integrator takes as a restart (§15.2.6).
- **H3.** In every other analysis nothing is held. For a held node that has a DC path, a
  transient's operating point and a `Dc` of the same circuit differ on purpose. A model that
  wants only a hint leaves it to the host's nodeset (§18).
- **H4.** A hold is a potential source like any other. Where it closes a loop of potential
  contributions the solve is singular (`E0503`) and names both, whether or not their values
  agree.
- **H5.** A node with no DC path has no equilibrium of its own. A transient starts from its
  held value. A `Dc` of that circuit fails as singular (`E0503`), naming the node.
- **H6.** There is no `uic`. A held start is always a solved, consistent one.
- **H7.** An initial condition on a branch is model text: the switch-branch pattern below.
  By the small-signal rule (§11.1) it is gone in a sweep.

```rust,complete
/// A capacitor that starts charged.
module CapIc(p: Electrical, n: Electrical) { c: f64; ic: f64; signal q: Charge; }
analog for CapIc {
    charge(q) +> c * v(p, n);
    if analysis(Analysis::Transient) && is_static() { v(p, n) +> ic; }      // the transient's operating point
    else { i(p, n) +> ddt(q); }
}
```

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| §15.2 | A singular equilibrium solve (`E0503`): a hold closing a loop of potential contributions (H4); a node with no DC path in an analysis that does not hold it (H5); an `idt` with no `ic` outside a feedback loop (§8.3), naming the instance. `check` **MAY** report `E0503` before a run: a certain loop of potential contributions as an error, a circuit with no path to `gnd` as a warning; a case that depends on the analysis or on the host stays with the run. | run |
| `E0505` | An equilibrium solve does not converge, after Newton and every continuation method. The report names the unknowns or `limit` sites that failed §17.1. | run |
| `E0506` | The rounds of an operating point exceed the session's bound. The report names the carriers still changing. | run |

### 16.1 Analyses without time

In `Dc` (each point of a sweep), and in the operating point of `Ac`, `Noise` and the other
small-signal analyses, time does not advance. A **sweep point** is one setting of what a `Dc`
analysis sweeps; an unswept `Dc` has one.

1. Each sweep point is an operating point. What the host changed for the point is committed
   at its microstep 0. Then steps 3–4 of §16 run, then the settle phase once.
2. **Discrete state carries from one sweep point to the next.** Initial values are committed,
   and `init()` fires, at the first point only. For `settle` a sweep point is a time point
   (§15 S6). `cross` compares the last solution of one point with the first of the next
   (§13 rule 5), and such a crossing fires at microstep 0 of the later point. The discrete
   side starts once per sweep, not once per point: the carriers, `init()` and `settle` state
   of a point are those the previous point left, and a point commits only what the host
   changed.
3. **What waits for time does not happen.** `at` is never armed: `at(0.0)` and
   `every(0.0, p)` fire in no `op`, `dc` or `ac` operating point (the operating point of a
   transient is different: O3). A commit with `after d` whose due time is later than the
   current time never comes due: it is dropped when the analysis ends. A delayed definition is
   such a commit (§8.2.4), so a delayed drive holds its value through the analysis. A gate
   that should follow its input here says so (G.32).
4. A small-signal analysis linearizes at the fixed point of step 4 of §16, with the discrete
   state found there (§11.1). If the fixed point does not go quiet the analysis fails
   (`E0501` or `E0506`). It never linearizes around an oscillating state.
5. **Newton carries from one sweep point to the next.** At every point after the first, the
   first solve starts from the solution of the point before, and each `limit` from the value it
   held there. A circuit with more than one equilibrium therefore stays on the branch of the
   point before for as long as that branch exists. When Newton does not converge from there, or
   the change of the point made the circuit anew, the point is solved as a first point is (§16
   step 3).

A Schmitt trigger swept up and down traces its hysteresis loop, because `above` sees each
threshold crossed between successive points (rule 2). `SrLatch` (Appendix E.2) keeps the
state it was given (rule 3).

> **Resolution.** The microstep at which a crossing between sweep points fires (rule 2) is
> stated here. It follows from §16: the solve of a point precedes the reactions of its
> microstep 0.

### 16.2 Every primitive in every solve

Two tables close the semantics. Everything in the standard library inherits its behavior from
their rows.

The first has one column per kind of solve (§15). `analog` is what runs in a solve. A
small-signal analysis is its operating point (the first column) followed by a sweep over
frequency (the last), in which `analog` is linearized under the small-signal rule (§11.1),
not executed.

| In `analog` | Equilibrium solve (a `Dc` point, every operating point) | Transient step | Jump solve (§15.2) | Small-signal sweep |
| --- | --- | --- | --- | --- |
| probes, `p.inflow()` | the iterate | the iterate | the iterate | the complex response |
| `ddt(a)`, `x` the potential of `a` | 0 | the derivative | the derivative of the step that reads the jump | `jω·x` |
| `delay(a, td)` | `x` | `x(t − td)`; the operating point's `x` while `t < td` | as in the step | `exp(−jω·td)·x` |
| `convolve(a, K, steady, response)` | `steady · x` | `steady · x₀ + Σⱼ wⱼ·(xⱼ − x₀)` over the accepted history and the iterate (§14.14.6) | as in the step; the history is kept | `response(freq()) · x` |
| `limit(a, f)`, `x` the potential of `a` | bounds the Newton path; equals `x` at convergence | the same | the same | `x` |
| `last_accepted(a)` | `None` | `Some` of the potential at the last accepted time point (§14.15.6) | what the step of that time point read (§14.15.9) | constant: no response (§14.15.4) |
| `ddx(e, probe)` | the partial derivative at the iterate | the same | the same | the response of that value: the derivative of the partial derivative, times the response of what it reads (rule 5) |
| `noise(psd)` | 0; `psd` is not read | 0; not read | 0; not read | 0 in `Ac`; in `Noise` a source of density `psd`, carried through every operator by its response |
| `ac_stim(mag, phase)` | 0 | 0 | 0 | the phasor in `Ac`; 0 in `Noise` |
| `bound_step(dt)` | nothing | caps the next step | nothing | nothing |
| `now()` | 0 (rule 3) | `t` | `t` | 0 (rule 3) |
| `freq()` | 0 | 0 | 0 | the frequency of the point |
| `gmin()` | the session `gmin`; the shunt of the step in a gmin-stepping solve | the session `gmin` | the session `gmin` | the session `gmin` |
| `source_scale()` | 1.0; the scale of the step in a source-stepping solve | 1.0 | 1.0 | 1.0 |
| `is_static()` | true; false in an analysis run at a transient's last instant (§16.4 rule 2) | false | false | false |
| `is_operating_point()` | true; false at a point of a DC sweep (§11.1.1) and in an analysis run at a transient's last instant (§16.4 rule 2) | false | false | false: true at the operating point the sweep is linearized at, where it has one |
| `temperature()`, `simparam`, `analysis` of a kind | constant | constant | constant | constant |
| a discrete carrier, a param | constant | constant | constant: its change is why the solve runs | constant: no response |
| `emit` | at every evaluation | the same | the same | not run |

> **Amendment.** (question 68, decided 2026-12-24 by delegation) §16.2: `bound_step` may read a `noise`, which is 0 outside a noise analysis, as any expression does.

1. `noise` reads its `psd` only where it is a source, because an operand is evaluated where
   it is read (§8.3.1). `k / freq().powf(exp)` is never evaluated at `freq() == 0`.
2. In a periodic analysis (§16.3) the last column is taken at each point of the trajectory.
   There `now()` is the point's time and a real carrier is as in §23.3.4.
3. In an analysis run at a transient's last instant (§16.4), `now()` is that instant in every
   column.
4. `analog` computes with reals in every column (§3.3.6).
5. A `ddx` is part of the equations a sweep linearizes (§11.1.4), so its value responds as any
   other does. A charge written `ddx(energy, v)` has its capacitance in `Ac`, as it has in
   `Transient`.

The second table is what happens at instants. A sweep over frequency has none.

| At instants | Where time does not advance (`Dc` points; the operating point of `Ac`, `Noise`) | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| commits with no delay or `after 0`, definitions, `resolve`, `changed()`, reactions | at the microsteps of `(0, ·)`, and of each sweep point | at every instant | none |
| `cross(a)` | compares successive solves and sweep points, after the definitions settled at the first point (§16 step 2); nothing to locate | located in time; also compared across a jump and across the rounds of the operating point | none |
| `at`, `after d` with `d > 0` | never due | due at their times | none |
| `settle` | once per operating point or sweep point | once per time point | none |

### 16.3 Analyses the host builds

`Analysis` has four variants (§11.1); the equilibrium solve is `is_static()`. Every other
analysis is a host procedure over them and adds no column to §16.2. A host **MUST NOT** expose
to a model an analysis kind outside the table's last column.

| Host analysis | Built from | The model sees |
| --- | --- | --- |
| transfer function, poles and zeros, S-parameters (the analysis `sp`, with the run keys `ports` and `z0`), AC sensitivity | an operating point and the sweep's linearization, with the host's own stimulus, ports or eigenproblem in place of `ac_stim` | `Ac` |
| DC sensitivity | `Dc` and the gradients of §21 | `Dc` |
| distortion, harmonic measures (the run keys `fourier` and `harmonics` of a `transient` or a `pss` run) | a transient, and the host's Fourier analysis of its records | `Transient` |
| periodic steady state | transients, each continued from the last (§16.4), until the state at the end of a period equals the state at its start | `Transient` |
| periodic small-signal and periodic noise | a periodic steady state, then the small-signal rule (§11.1) at each point of it | `Transient` for the trajectory, `Ac` or `Noise` for the linearization |

In a periodic small-signal or periodic noise analysis:

1. The discrete state is the trajectory's and `now()` is the point's time.
2. Commits and event times carry the perturbation as in §23.3.4.
3. The linearization runs under the sweep's own flags. `zi_nd` (§22.2) is therefore in its
   `delay` form there, on purpose.

How a shooting method updates the state between continued transients is the simulator's
procedure. No model can observe it.

4. **What a period starts with is what it ends with**. A shot solves for the
   unknowns and for what one accepted point determines, the charge of a `ddt` and the value
   `last_accepted` reads, not for the history of a `delay` or of a `convolve` nor for the queue
   of commits, so an orbit that is found is refused with `E0513` unless each such history over
   all its term reaches back (the `max` of a delay, all of its past for a `convolve`) at the
   start of the period, moved by one period, is the history at its end, and the commits pending
   at the two are the same, each as long before it is due: values within the tolerances within
   which the orbit itself repeats, times within the relative tolerance of the period. A history
   that changes by less can still have far to go, so one that changes from the first period to
   the second and by `r` times as much from the second to the third is refused unless `r` is
   under 1 and the change divided by `1 - r` is within that tolerance; a change of no more than
   the run's relative tolerance times that tolerance is no change. The tolerance is taken of the
   greatest value of the history, so a linear circuit is judged alike at every size of its
   signals above the absolute one. **This sees one rate, over two periods.** It misses what they
   do not show: a history with several rates whose parts nearly cancel, one that settles while
   it swings, and one so slow that its change is already taken for none can be accepted before
   they have settled, further from the orbit than the tolerance. A longer `tstab` lets the slow
   part be seen or die out, and a transient shows the settling itself. A history is judged
   whether or not a transient still reads its site; a `convolve` whose input has moved since the
   operating point, and a commit still pending from the warm-up, however far off, are refused. A
   run that finds no orbit fails with its own error. The report names the instance and the term,
   or the net and its driver.
5. **A state that only grows has no periodic value**. Where shooting finds no orbit,
   and a state moves in the second period from the start state as much as in the first and as much
   still in the last period shooting ran (or that period ran so far off that the change of a period
   is under the rounding of the value), such as a phase `idt(f)` that is not wrapped, there is no
   periodic steady state: the run fails with `E0514`, in place of the error of the shooting, and
   names the unknown and the amount. Amounts are as much as each other within the tolerances within
   which the orbit repeats. A state that
   only settles slowly, such as a capacitor with a leak, moves alike in two periods too: it is
   never refused for that, and is solved for. Nor is an orbit one to which shooting carried a state
   so far from the start state that what a period adds to it there is under the rounding of the way it was
   carried, over the steps of a period: it fails with `E0514` too. A state that starts at a large
   value and stays there is not carried. And a period that hardly moves a state is not enough for an
   orbit: shooting goes on while the step it would still take is more than an orbit may move, since
   along a state with a slow leak a small change leaves a long way. A shot keeps
   the state it arrives at and no other step, so that a run that goes astray is bounded in memory
   and by its step budget.

> **Resolution**. The period `T` of a periodic steady state is exact: it is never
> rounded to a tick. The warm-up ends at `tstab`, and the state is compared at `tstab + T` and
> `tstab + 2T`, each an exact stop (§15 T8). A `max_step` is rounded (§15 T2).
>
> The states compared are the ones after the same number of instants. A delay is a whole number of
> ticks (§15 T2) and `T` need not be one, so the ticks nearest `tstab`, `tstab + T` and
> `tstab + 2T` need not lie equally far apart. The first period takes at least as many ticks as `T`
> rounds to, and the second at most as many as the first took: where the nearest tick (§15 T8) gives
> fewer or more, the tick next to it on that side is the tick of the stop. An edge that runs at the
> end of one period then runs at the end of the other. A clock whose own period, a sum of rounded
> delays, is more than `T` rounds to is still later than the stop, and its state does not repeat.

### 16.4 From one analysis to the next

An analysis starts from the declared initial values (§16) unless the host runs it at the last
instant of a transient.

**An analysis run at a transient's last instant keeps everything**: time, the event queue
(pending commits, armed `at`s), discrete state, instance state, the analog history and what the
host forces (§23.1 rule 3). It has no operating point of its own, an `op` included (rule 2). No initial value is committed
again, nothing is held, no `changed()` fires and `init()` does not.

1. **A `Transient` run there is the same transient with a later stop time**: a **continued
   transient**. `is_static()` is never true in it. The old stop time remains a time
   point. Whatever the host `set` or drove between the two runs is a commit at the next
   microstep of that instant (§23.1 W6), not an initial value. Where the host gave no largest
   step, it is the new stop time over 100 from there on. The budget of transient steps
   (Appendix C.2) is of each stretch, from where the run stood when its stop moved to the new stop.
2. **An analysis without time (`Dc`, `Ac`, `Noise`) run there is one more instant of that
   transient, at which time does not advance** (§16.1). `now()` stays. The queue stays and
   nothing in it comes due.
   - `is_static()` is false in it, in `analog` and in reactions, although its solves are
     equilibrium solves: nothing is seeded over the state the transient built. So is
     `is_operating_point()`, which is true only where `is_static()` is (§11.1.1): what a model
     reports there is what it reports in a step of the transient. `analysis(kind)` answers for the
     analysis that runs, and `analysis(Analysis::Transient)` is false.
   - Its microsteps start at 0 again, at every point it solves.
   - `Ac` and `Noise` are linearized around the transient's final solution, and solve no point.
   - `Dc` starts Newton from the transient's final solution. In a sweep that is the first point; each
     later one starts from the point before (§16.1 rule 5) and, when Newton does not converge from
     there, from the transient's final solution. The continuation methods of §16 step 3 come only
     after that.
3. **Nothing such an analysis does survives it.** When it ends, fails or is cancelled, the
   transient is as it was before it, and its continuation gives what it would have given without
   it. The commits the analysis made are gone with it, the delayed ones and those of its settle
   phase included. A settle commit the transient made at its last instant is neither read nor
   applied in the analysis: it applies in the continued transient (§15 S6).
4. **What cannot be taken back is refused, before anything runs**: an operating
   point or a `Dc` sweep of a design with an `extern "cosim"` module (§8.5), whose reactions act
   outside the simulator, and a sweep of a structural param. `Ac` and `Noise` run no reaction and
   are not refused for one.
5. **A transient that a `finish` record ended is not continued**, `fatal` included (§19 rule 5),
   nor is one that failed. Rule 2 holds at the instant of the `finish` record as at a stop time;
   a transient that failed has no last instant, and every analysis there is refused.

> **Resolution.** `is_static()` false in rule 2 has these consequences, and no further rule:
>
> | Item | In an analysis of rule 2 |
> | --- | --- |
> | `idt` with an `ic` (§22.2.8) | not held at `ic`: its row is `x = 0`, as with no `ic`, so outside a feedback loop the solve is singular (`E0503`) |
> | `transition`, `inertial` (§22.2.11, §22.5.8) | keep the value they have, and do not follow a change of their input |
> | `zi_nd` (§22.2.12) | gives `H(1)·x`, the form of every solve that is no transient, and leaves its samples as they are |
> | `CapIc` (§16) | a capacitor: open |

> **Amendment.** (question 66, decided 2026-12-24 by delegation) §16.4: the row of `transition` and `inertial` holds with a rise or fall time, or a delay, above 0; a `transition` with no time to take follows its input.

**A `Transient` whose start time is later than zero, with no such last instant to start from,
starts from an operating point at `(t_start, 0)`**: the operating point of §16 is solved at
the start time, the initial commits and `START` run at that instant, `now()` reads the start
time there and the first time point is the start time. No instant before the start time runs.
A start time that is not finite or is negative fails before the operating point.

`ClockGen` (Appendix D.2) keeps ticking across a continuation, and a `transition` mid-ramp
finishes its edge. A periodic steady state is continued transients only (§16.3).

---

## 17. Transient

A transient advances from the operating point to the stop time through a sequence of time
points. Between them it runs the event times that are not time points (§15).

### 17.1 Convergence

Every solve but a small-signal sweep is a Newton iteration. It has **converged** when all
three hold:

1. **Update.** Every unknown moved by at most `reltol · max(|x|, |x_old|) + abstol`. `abstol`
   is the smaller of the session's and the nature's: for a node, the session `vntol` and the
   smallest potential `abstol` of the natures meeting there; for a branch unknown, the session
   `abstol` and its flow `abstol`. A nature can only tighten the session's value: `--vntol` and
   `--abstol` always take effect, and a looser nature (a potential `abstol` of 1 mV) does not
   loosen the default. A quantity the solver defines by its own equation (the value of a `ddt`,
   a `delay`, a `last_accepted` or a convolution read in the model) is no unknown of this rule:
   it follows from what it is defined from, whose unknowns are tested here, and rule 2 holds
   the row that gives it. The flow of a branch is one of the unknowns, the flow of a branch
   that takes a potential contribution in one solve and a flow contribution in another
   included.
2. **Residual.** Every row's imbalance is at most `abstol + reltol · scale`, with the `abstol`
   of rule 1. A node's row is tested against the smaller of the session `vntol` and the
   smallest potential `abstol` of the natures meeting there (default 1 µV). A branch row is
   tested against the smaller of the session `abstol` and its flow `abstol` (default 1 pA).
   This is the mapping the reference implementation's ngspice parity was validated with.
3. **Limiting.** No `limit` site is active (§18 rule 5).
4. A non-finite value in an unknown, a residual or a Jacobian entry fails the solve
   (`E0507`). The solve is one Newton iteration, so it is the attempt that fails: an equilibrium goes
   on with the next stage of its plan, from the last solution reached or the first guess, a transient
   with a smaller step, and the run fails with the first `E0507` only when none converges.
5. `reltol` is a session option. Appendix C.2 gives its default and the reference
   implementation's damping and bypass, which **MUST NOT** change what counts as converged.

> **Resolution.** In rule 2, `scale` is the largest magnitude among the terms summed in the
> row. Where several natures meet at a node (§4 rule 5), the row uses the smallest of their
> potential `abstol`s, as rule 1 does. In a stage of a transient step that has a step behind it,
> with no jump between them, `scale` is instead the sum of the magnitudes of the linearised terms
> of the row, which is never smaller: such a stage starts from the line through the accepted
> points, beside its solution, and the largest term would cost it a further iteration. Every other
> solve is judged by the largest term: the first step of a run, the step that reads a jump and the
> zero-width solve start where nothing says they are close. A stage with a step behind it that has
> not converged after ten iterations did not start beside its solution, as one that reads a jump
> the run is not told of (a contribution that selects on the time), and is judged by the largest
> term from there on.

> **Resolution** (what the arithmetic can hold). A rate is a difference of terms far above
> what it leaves, as a charge over a step is of `q / h`, and only its last digit is held. The
> update of a **flow** may exceed its tolerance by what one last digit of the scale of each
> row of a quantity the solver defines (rule 1) moves it through the Jacobian
> (`|J⁻¹ · ε · scale|`), when rule 2 holds: the flow of a source feeding a large capacitance
> is a sum of rates, and no iteration would settle it closer. A potential is held to its own
> tolerance.

> **Resolution** (the rate of a `ddt`). A step of size `h` gives the rate as `(x − x₀)·c` with
> `c` near `1/h`, so at the step a jump forces, 1 fs, the rounding of the unknowns alone moves it
> by more than any `abstol`: no iteration would settle it. A rate that does not fit its state
> leaves its own row unbalanced, which rule 2 refuses.

> **Resolution.** A node of a nature without `flow` has no row of its own. Its potential is
> set by the row of its one potential driver (§6 rule 2).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0507` | A non-finite value appears in a solve. The report names the instance and the contribution or unknown. | run |

### 17.2 Steps

1. The truncation error of every accepted step is within `trtol`, measured with the natures'
   tolerances. `trtol` is a session option. A `ddt` every call of which stands in an arm that is off for the whole of
   the running analysis has no error to measure: nothing reads it. An arm is off for the whole of an analysis when a condition that
   reads only literals, params and what is constant during an analysis (§14.4.1, `analysis(kind)` among them) turns it off. The
   history, the kernel, the gain and the response of a `convolve`, and the history of a `delay`, every call of which stands
   in such an arm, hold no input in that analysis, which nothing in it can tell.
   Neither has a `ddt` that only what the host observes reads: its rate is worked out after the step from the accepted history. The
   same holds of a `delay`, a `convolve` and a `last_accepted`: one only the host reads adds no unknown to the solve. So what a run
   prints moves none of its time points.
   A transient that gives a **fast step** (§23, the run key `fast_step`) measures the truncation error only of a step
   longer than the fast step: a step no longer than it is accepted untested, and is counted.
2. **The solver lands exactly on every instant that can touch it.** A **scheduled time** is
   the time of an `at`, of a commit with `after`, or of a host action. A reaction *counts*
   at a scheduled time `t` when its event fires at `(t, 0)` on the discrete state settled
   there, a guard that probes being taken as true; or when a reaction that counts can make
   it fire in a later microstep of `t`, through commits, definitions and `resolve`s. The
   first test is dynamic and needs no solve. The second is made on the static dependencies
   of the elaborated design. A scheduled time is a time point exactly when one of these
   holds:
   - what is due at `(t, 0)` changes, directly or through definitions and `resolve`s, a
     carrier or param that `analog` reads;
   - a reaction that counts there probes, in its guard or body, or can change, at that
     instant, a carrier that `analog` or a probing reaction reads. A commit whose delay
     always advances time by at least one tick changes nothing at the instant that makes
     it; its due time is a scheduled time tested on its own. A delay always advances time when it is a literal above zero,
     or an expression of params and the temperature of the session alone, written there or through `let`s of the reaction
     that are never assigned, which cannot fault, whose value is a tick or more. Such an expression is read again when a
     param it reads changes, in a run too; a commit already pending keeps its due time. A delay that reads anything else
     (a carrier, a potential, the time, another local of the code around the commit) is not known to advance time;
   - a host action there probes (rule 6).

   The operating point, the stop time, every located crossing (§17.3) and the instant at
   which a `finish` record ends the analysis (§19 rule 5) are time points too. Every other
   event time is not a time point (§15).
3. A **rejected step** is a transient step whose result is discarded. It leaves everything
   unchanged: carriers, pending events, instance state, the analog history.
4. An **accepted step** is a transient step whose solution becomes a time point. Instance
   state (that of the functions over a carrier, §14 rule 3a, and the nodes and carriers of stdlib modules)
   advances only on accepted steps.
5. `bound_step(dt)` caps the step that follows the time point at which it was evaluated. The
   cap is the smallest `dt` among the calls executed in that time point's final evaluation of
   `analog`. It is re-evaluated at every time point. A call not executed imposes no cap. A
   `delay` or `delay_within` whose delay is above 0 at that time point, and whose value moved over
   the last delay, caps the step at that delay the same way (§14.6.6).
   In a transient that gives a fast step, a cap shorter than the fast step is the fast step, that
   of a moving delay too: a delay shorter than the fast step is read inside the step.
6. A host `set`, drive, read or probe at a scheduled time is a host action in the sense of
   rule 2. A host action that probes makes its time a time point.

**Advance procedure** (step 5 of §15). From the accepted time point `t`:

- **A1.** Choose a candidate `t_c > t`, no later than the next scheduled time that is a time
  point, the stop time, and `t` plus the cap of rule 5 (`bound_step` and the moving delays).
- **A2.** Perform the transient step to `t_c` (step 1 of §15). It reads the discrete state as
  it stood before `t_c`, the settle commits of `t` included (§15 S2); once it is accepted the
  instant `t_c` runs (§15 step 3).
- **A3.** If Newton does not converge, or rule 1 fails, reject the step and go to A1 with a
  smaller candidate.
- **A4.** If a `cross` expression went from `≤ 0` to `> 0` in the step, locate it (§17.3),
  unless the step reads a jump (§15.2.4). This may replace `t_c` by an earlier time and repeat
  from A2.
- **A5.** Accept the step. `t_c` is the next time point. Event times in `(t, t_c)` that are
  not time points take effect in order, before `t_c` (§15 I3).

How the candidate is chosen is the simulator's (Appendix C.2). The set of times at which the
solver **MUST** land is rule 2.

**The fast transient.** A fast step is the shortest time whose detail the run keeps. It changes how the candidate of
A1 is chosen and nothing else: no candidate is shorter than the fast step on behalf of the truncation error (rule 1)
or of a cap (rule 5), and the step after a jump (§15.2) or after a host action is not shorter than it either. Every
other bound of A1 holds as written: the next scheduled time that is a time point, the stop time and a located crossing
(§17.3) are landed on exactly, however close they lie, so the discrete side of a fast run is that of the normal run for
the same analog values. Convergence (§17.1) is not relaxed: when Newton does not converge at a step, the step is cut as
in any transient, below the fast step if need be, and `E0508` stands at the smallest step. What a fast run loses is
what moves within one fast step: the integration method damps it, and a pulse shorter than the fast step delivers the
wrong amount. A result of a fast run says that it is one and gives the fast step, with what the run did not check
(§23). The fast step names no device, module or nature: it reads the length of a step and the size of a cap.

| Situation | Time point at `t` | Jump (§15.2) |
| --- | --- | --- |
| discrete change that cannot reach `analog` or a probe | no | no |
| scheduled commit whose only listeners cannot fire there: a falling `clk` heard by `rise()` | no | no |
| discrete change at a microstep, read by `analog` | yes | yes |
| host `set` of a param read by `analog` | yes | yes |
| reaction at `t` that probes | yes | no |
| `cross` located at `t` | yes | only if what `analog` reads changes |
| `on settle()` | runs only at time points; adds none | no |
| a commit from `on settle()`, read by `analog` | no: it is due at the next one | yes, read by the step that arrives there, a landing (§15 S3) |
| `bound_step(dt)` | no: caps the step | no |
| `bound_step(dt)` with `dt` under the fast step of a fast transient | no: caps the step at the fast step | no |

A digital clock that nothing analog depends on costs the solver nothing.

> **Resolution.** Rule 5's "smallest among the calls executed" and rule 6 are stated here.
> A `dt` that is not finite and positive is error `E0509`.

> **Resolution.** Rule 2 tests the reactions of microstep 0 on the settled discrete state, and
> those of later microsteps statically. The set of scheduled times that are time points is
> exactly the one rule 2 gives: `settle` observes it. The `finish` clause is dynamic too: it
> is the instant at which the record is written.

> **Resolution.** Where rule 1 is measured: on the `ddt` states of §15.2 rule 1, which is
> what the integrator advances. The error of a state is tested against the larger of two
> bounds: the step times the state's current tolerance, the session's flow `abstol` plus
> `reltol` of the larger magnitude of the state's two currents; and `reltol` of the larger
> magnitude of the state's value, or the floor of the state when that is larger. The floor is
> the tolerance of the state itself, since a potential is solved to its `ABSTOL` and no closer
> (§17.1 rule 1); where that tolerance is `chgtol`, it is `reltol` times it (question 98,
> approved 2026-12-24). The tolerance of the state of `ddt(a, b)` is the `ABSTOL` of the `Potential<Q>` impl of the
> nature of the carrier (§14.5.2); where that is the default of the session's charge
> tolerance `chgtol` (`1e-14`, as `Charge` and `Flux` declare), it is `chgtol`, so the
> option still sets it. The states contributed to one branch are one state, with the
> smallest tolerance of them. Node potentials and branch flows are not measured on their own: they are tested
> for convergence (§17.1), and a circuit with no `ddt` state has no truncation error to
> limit the step.

> **Amendment.** (question 43, decided 2026-12-24 by delegation) A `ddt` only the host reads had a state that was tested like any
> other, so printing it shortened the steps of the run. It is worked out from the accepted history now.

> **Amendment.** (user, 2026-12-29) The fast transient. Until now every transient tested every step above `dt_min`
> against `trtol`, and a `bound_step` bound whatever its size. A run may now name a fast step below which neither
> holds. A run that names none is unchanged, step for step.

> **Resolution ("a derivative of a derivative").** A `ddt` **integrates** when its argument
> depends, through the equations, on the value of that `ddt` (a capacitor, an inductor, an
> equation written with `ddt` of its own unknowns); otherwise it **differentiates**: its
> argument is known before its value, as a `ddt` of a drive is. A differentiating `ddt` whose
> argument depends, through the equations, on the value of another differentiating `ddt` is a
> **chain**: it differentiates a derivative (`ddt(d)` with `potential(d) +> ddt(a);` and `a` a drive, a `ddt` of a
> differentiator's output, directly or through any node it moves). A transient of a circuit
> with a chain stops with `E0512` before its operating point, whatever its step, naming both
> `ddt`s by instance and source position. A small-signal analysis runs a chain, each `ddt`
> being `jω` times its argument. A derivative of a derivative that integrates, a second-order equation
> written on its own unknown, is no chain and runs.
> A `ddt` whose value enters no equation is no part of a chain, unless the run prints or records it, directly or inside a
> current that contains it; then the chain is refused. A value enters no equation when nothing it is added to is read: its
> branch has both ends on one net, or it feeds only unknowns (the current of an ideal source, a kept output) that no
> equation, crossing, step bound or host reads.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0508` | A transient step cannot be completed at the smallest step the simulator takes: Newton does not converge there, an attempt already at that step having failed (a step first cut to it is retaken there once; a step that fails the truncation error (§17.2 rule 1) at it is accepted and counted, as ngspice does, never failed). The report names the time and the failing unknowns or `limit` instances. | run |
| `E0509` | `bound_step(dt)` evaluated with `dt` not finite or `dt ≤ 0`. | run |
| `E0512` | A transient of a circuit with a chain of derivatives: a differentiating `ddt` whose argument depends on the value of another differentiating `ddt` (Resolution "a derivative of a derivative"), naming both `ddt`s by instance and source position. | run |
| `E0513` | A periodic steady state found for a circuit whose past does not repeat: the history of a `delay` or of a `convolve`, or the queue of commits, that the period starts with is not the one it ends with (§16.3 rule 4). The report names the instance and the term, or the net and its driver. | run |
| `E0514` | A periodic steady state of a circuit with an unknown that grows by the same amount in each period, or that shooting carried so far that a period's change is lost in rounding (§16.3 rule 5), naming the unknown and the amount. | run |

### 17.3 Locating crossings

A **located crossing** is a `cross` whose expression `e` goes from `≤ 0` to `> 0` between two
time points, and whose time the solver finds.

1. The step is retaken until the crossing time is known within `ttol`, or `0 < e < etol`.
2. Defaults: `ttol` is a session option (the run key `ttol`, §23.1); `etol` is the `ABSTOL`
   of the nature of the quantity crossed (§4 rule 5). `etol` and `ttol` are `param` values
   (§13 rule 21).
3. The landing time is rounded up to a tick (§15 T4). At the landing time point `e > 0`
   holds, and `e ≤ 0` held at the previous time point.
4. When several crossings fall in one step the solver lands on the earliest. Crossings that
   round to the same tick fire together, at microstep 0 of `t`, after its solve (§15 step 1).
5. A `cross` under a guard made only of discrete carriers is not located while the guard is
   false (§13 rule 5).
6. A corner of a waveform computed from `now()` is invisible to the error estimate. It
   **MUST** be written as a carrier change (§9, case D), which makes it a time point and a
   jump.
7. A crossing between the two solutions a jump separates is not located. It fires at the
   time point of the step that reads the jump, after that step's solve (§15.2.4).

> **Resolution.** The crossing of rule 1 is the crossing of the numerical solution: `ttol` bounds the distance between the landing and where the computed `e` crosses zero, never the distance to the closed form of the model. The solution is accurate to the step's truncation tolerance (`reltol`, `trtol`), so an event may differ from an analytic crossing by what that tolerance allows; a closed-form check caps the step so the two agree.

> **Resolution.** Rule 3's guarantee is stated as: the landing time exceeds the true crossing
> time by at most `ttol` plus one tick, or `e < etol` holds there. Rule 4 is stated here.

> **Resolution.** A `ttol` or `etol` argument that is not finite and positive is error
> `E0510`. An argument that is `None` uses the default tolerance. A tolerance is a `param` value
> (§13 rule 21, Appendix B.2.1 row 5), so a carrier there is `E0188`.

> **Resolution.** A `cross` whose `e` is not finite at a solution does not fire, raises the warning `W0501` (a record on
> `sim`, Part VI) and the analysis goes on. No crossing is located from or to such a solution: the next one compares with
> no value.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0510` | `cross` with a `ttol` or `etol` that is not finite and positive. A value known at elaboration is reported there; a param the host set to such a value, at the run. | elaboration, or run |
| §13 rule 21 | the `ttol` or `etol` of `cross` reads a value later than `param` (`E0188`) | elaboration |
| `W0501` | warning: the expression of a `cross` is not finite at a solution; the crossing does not fire and the analysis goes on | run |

The reference implementation lands on the located crossing (Appendix C.2).

---

## 18. Limiting

**Limiting** bounds how far Newton moves a carrier's potential per iteration: `limit(a, f, seed)`
does it for `a`, with
`f: fn(new: f64, old: f64) -> f64`. It changes the path, never the answer. `limit` is a core
function over a carrier (§14.7); each site keeps its last value.

**Dynamic semantics.** `x` is the potential of the branch.

1. At iteration `k` the site returns `x̂_k = f(x_k, x̂_{k−1})`, where `x̂_{k−1}` is what
   this site returned before. On the first iteration of an equilibrium solve, `x̂_{k−1}`
   is `seed` when given, else the last accepted value or the initial guess; at a sweep point
   that starts from the one before (§16.1 rule 5) it is the value held there, seed or not.
   The solve around the start values of §16 step 3 and the one that lets them go are one
   equilibrium solve: a site takes its seed at the first iteration of the first, and goes into the
   second with the value it holds.
2. While the site still holds its seed and the limited value would fall below it, the
   seed is kept. A junction opens near its turn-on point (ngspice `MODEINITJCT`).
3. `x̂_k` is the result of the call: it stands where the call stands, and a read of the branch's
   potential elsewhere in the expression is not limited. For differentiation `limit` is
   transparent: `∂x̂/∂x = 1`. An `x` that reads other limits, through the value contributed to an explicit node (Part II §6
   rule 19), is computed at their limited values of the same iteration, and its derivative goes through them.
4. The right-hand side is corrected to linearize around `x̂_k` (OSDI `lim_rhs`).
5. A site is **active** while its limited value differs from the potential beyond a
   tolerance. An active site vetoes convergence (§17.1.3). At convergence the model
   is exactly the unlimited one.
6. On the first iteration of a transient step (a jump solve included), `x̂_{k−1}` is the site's
   value at the last accepted solution. `seed` is not read there.
7. In a small-signal sweep `limit(a, f)` is `x` (§16.2). The site's last value advances
   only on accepted steps (§17.2.4) and is untouched by a jump (§15.2.5).
8. `f` **SHOULD** satisfy `f(x, x) == x`. With an `f` that does not, the site stays
   active and the solve fails to converge (`E0504`, `E0505` or `E0508`).
9. An `extern "osdi"` module's own limiting vetoes convergence under rule 5 (§8.5).

A **nodeset** is a starting potential the host gives for a node, by path. It is a hint, not
an equation, so it is not model text. It is read only as Newton's starting point in step 3 of
§16. The answer is always one of the circuit's own; in a circuit with several operating points the
nodeset chooses among them, and it comes before the `seed` of a `limit` (and so before the `off` of
a device of `std::spice`).

> **Resolution.** Rules 6–8 are stated here. The tolerance of rule 5 is the simulator's
> (Appendix C.2 gives the reference value).

**Errors.** `limit` raises no error of its own. A non-finite result of `f` or a non-finite
`seed` is `E0507`.

**Examples**

```rust,complete
/// Junction diode with optional series resistance.
module Diode(a: Electrical, k: Electrical) {
    is: f64 = 1e-14 where is > 0.0;
    n: f64 = 1.0 where (0.1..=10.0).contains(n);
    rs: Option<f64>;
    cj0: f64 = 0.0 where cj0 >= 0.0;
    signal ai: Electrical;
    signal q: Charge;
}

analog for Diode {
    match rs {
        Some(r) => { i(a, ai) +> v(a, ai) / r; }
        None    => { v(a, ai) +> 0.0; }          // a param selects: ai and a are one node (§11 rule 3)
    }
    let nvt   = n * vt(temperature().unwrap_or(AMBIENT_TEMPERATURE));
    let vcrit = nvt * (nvt / (2.0_f64.sqrt() * is)).ln();
    let vd    = limit(ai, |new, old| pnjlim(new, old, nvt, vcrit), vcrit, b: k);
    let id    = is * ((vd / nvt).exp() - 1.0);
    charge(q) +> cj0 * vd;
    i(ai, k) +> id + ddt(q) + white_noise(2.0 * ELEMENTARY_CHARGE * id, "shot");
}

/// Square-law NMOS. Assumes vds >= 0.
module Nmos1(d: Electrical, g: Electrical, s: Electrical) {
    kp: f64 = 100u; vth: f64 = 0.5; lambda: f64 = 0.0; w: f64 = 1u; l: f64 = 1u;
}

analog for Nmos1 {
    let vgs = limit(g, |new, old| fetlim(new, old, vth), b: s);
    let vds = limit(d, limvds, b: s);
    let beta = kp * w / l;
    let vov = vgs - vth;
    let clm = 1.0 + lambda * vds;
    let id = if vov <= 0.0 { 0.0 }
             else if vds < vov { beta * (vov - vds / 2.0) * vds * clm }
             else { beta / 2.0 * vov * vov * clm };
    i(d, s) +> id;
    let gm = ddx(id, v(g, s));          // an operating-point variable, like every named let (§11 rule 6)
}
```

