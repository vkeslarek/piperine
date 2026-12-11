# Amendment draft: Part V, Execution

**Status**: draft of phase 0b (T9), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md`, `d3-cross-tolerances.md`, `design.md` ("Spec amendment plan") and `spec.md` (CORE-01, PROOF-02,
PROOF-03, POS-03, DIAG-03). A citation at the end of a statement names the requirement or decision it states. A sentence with no tag
restates the rule before it. `Option<T>` is written `T?`.
**Lands in**: `docs/spec/part_v_execution.md` §15 to §17 and `docs/spec/index.md` §0.5 row 11. The text of §15.1 and §0.5 row 11 is text-only
and lands in phase 0 (SC-1, PROOF-03). The rest lands with phase 10 (F9: CD-4, CD-5, CD-6, CD-8, CD-9, CD-90, CD-104) and the
removal of the Resolution about a carrier tolerance with phase 5 (D-3, T228).

---

## 15. Time and the instant

### Ticks

- **T1** unchanged.
- **T2** Every scheduled time is a tick. `at(x)` is scheduled at the tick nearest `x`. A commit made at time `t` with `after d` is **due**
  at the tick nearest `t + d`. A host action and the stop time are scheduled at the tick nearest the time the host gave. A scheduled
  time that lies outside the tick range is `E0502`, which names the **instance**, the **statement** (the `at`, the commit or the host
  action) and the **instant** `(t, n)` at which the time was computed (Errors, below). [CORE-01 AC 6, AC 7; CD-90]
- **T3** unchanged.
- **T4** A located crossing (§17.3) is rounded **up** to a tick. The solution is evaluated at that tick and the crossing's reactions run
  there. The expression has crossed where they read it. A located crossing never lands before the time where `e` is `> 0` (§17.3 rule 3),
  so the rounding never moves it earlier.
- **T5** unchanged.
- **T6** unchanged.
- **T7** *(new)* **A scheduled reaction reads the solution at its tick.** When the step clamp raises a candidate to a tick, or an instant is due at
  that tick, the transient step is taken as an exact landing on the tick (§17.2.2), and a reaction due there reads the solution at that tick,
  never the solution of an earlier time. With a coarse resolution, a step smaller than a tick therefore cannot run a reaction on a
  solution of up to one tick before. [CORE-01 AC 4; CD-8]

> **Resolution.** T2 rounds a half-tick tie toward the later tick. T2 rounds the absolute due time `t + d`, not `d`; the two differ only when
> `t` is not a tick (T5). T3 extends the rule "`d ≤ 0` is the next microstep" (§12.1) to a positive delay that rounds to no advance (G.60).
> (unchanged)

> **Resolution.** Tick counts are signed integers of at least 64 bits. A scheduled time outside that range is error `E0502`; the stop time is
> rounded by T2 first, and a stop time that rounds outside the range is `E0502` before the run starts. (reworded) [CORE-01 AC 6; CD-90]

> **Resolution.** *(new)* T2 to T4 are held by one test from source each (PROOF-02 AC 3): a half-tick tie, a due time `t + d` with `t` off the tick, a
> delay that rounds to no advance, a crossing rounded up, a stop time between two ticks and a time out of range. [PROOF-02 AC 3, U6]

### The time-point procedure

Steps 1, 4 and 5 are unchanged.

2. *Collect* what is due at `t`: `at` events, delayed commits and host drives (§23.1.4). Collected commits are due at `(t, 0)`. Collected events
   fire at `(t, 0)`. A host `set` due at `t` is collected here, as a host commit due at `(t, 0)`. An `at` is armed only in an analysis with
   time (§16.1.3): in `op`, `dc` and the operating point of `ac` nothing is armed, so none is collected there. What is collected is
   taken in the order of its due tick, and at one tick in the order of §12.1.2. [CORE-01 AC 5, AC 1; CD-9, CD-4]
3. *Microstep loop*, for `n = 0, 1, …`:
   1. *Apply* the commits due at `(t, n)`. Commits to one level of one drive are ordered by §12.1.2: by the instant they were made, then by
      source order over the module's blocks (statement order in a reaction, reaction order in the blocks, then execution order of one
      statement); the last one is the value. The order is that of the source whatever the size of each reaction, and whether the
      module's instances run as one fused unit or not (ABI §9.2). [CORE-01 AC 1; CD-4]
   2. *Settle the structure.* unchanged, and **before the first solve** at `(0, 0)` (§16 step 2): the definitions settle from the committed
      initial values before the equilibrium is solved, so no `cross` compares the settled state with an unsettled one. [CORE-01 AC 2; CD-5]
   3. *React.* unchanged. Each reads the state settled in 3.2 and the solution at `t` (step 1), the solution at the tick of rule T7.
   4. *Exit test.* unchanged.

The event table keeps its rows. The row for `at(x)` armed in microstep `n` and the row for `cross(e)` located at `t` are unchanged; a row is
added: [CORE-01; CD-9]

| Event | Fires at |
| --- | --- |
| `at(x)` in an analysis without time | never armed (§16.1.3) |

> **Resolution.** In the settle phase the only primitive event that has fired is `settle`. An event read as a `bool` there (§13 rule 2) is true only
> if `settle` makes it fire. (unchanged)

### Errors

| Code | Condition | Phase |
| --- | --- | --- |
| `E0501` | The microstep loop at one time does not go quiet within the session's bound. The report names the carriers that kept changing. | run |
| `E0502` | A scheduled time lies outside the tick range. The report names the **instance**, the **statement** that scheduled it (the `at`, the commit or the host action) and the **instant** `(t, n)` at which it was made, not the time in seconds alone. | run |
| §8.2.3 | A loop of resolved drives still moves after its bounded passes (`E0511`). The report names the loop's drives. | run |

[CORE-01 AC 7; CD-90]

### 15.1 An instant, traced

*Replaces* the trace of §15.1 and the sentence after it, which still used the earlier order of microsteps (the solver re-solving `analog` inside
the instant and the crossing firing at microstep 2). The rule and the code agree on the order below: the solve at `t` comes first (step 1), the
located crossing fires at microstep 0 together with every other event due at `(t, 0)`, and a change a reaction makes is read by the step that
follows (§15.2). [PROOF-03 AC 3; SC-1, X1]

`Front` (§0) with `vin` crossing the upper threshold at `t = 10 ns`, exactly when `clk` rises. 10 ns is a time point: a crossing is located there
(§17.2.2).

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

The trace is run from source by a test whose records list the instants, the applied values and the reactions in this order. [PROOF-03 AC 3; SC-1]

### `index.md` §0.5, row 11

Stated once, in the draft of `index.md` (T19), which the review (T21) aligned with this section: `analog` solved once before the
first microstep, a change read by the step that follows, and only the operating point solving again in rounds (§16 step 4). [SC-1]

--- | --- | --- | --- | --- |
| 11 | instant | `(t, n)`: at one time, `analog` is solved once before the first microstep; microsteps then run until nothing is pending; a change they make is read by the step that follows | the operating point, the jump, time points, what a `settle` commit is | [15](part_v_execution.md#15-time-and-the-instant), [16](part_v_execution.md#16-the-operating-point), [17](part_v_execution.md#17-transient) |

*Replaces*: "`analog` is solved before the first, and again after each one that changes what it reads" (the operating point alone re-solves; §16
step 4, which the row's Covers names). [SC-1]

---

## 16. The operating point

Steps 1, 4 and 5 and the held-node rules H1 to H7 are unchanged.

2. *Commit the initial values* at `(0, 0)`: every `= value` of the design, and every drive the host made before the run (§23.1.4). This is step
   3.1 of §15. **Definitions and `resolve`s then settle, and `changed()` fires (step 3.2; §13 rule 6), before the equilibrium is solved**: the first
   solve reads the settled state, so the first round has no definition still at its unsettled value and no `cross` fires from a state the second
   round corrects. A `set` made before the run binds the param; it is not a change (§5.3.11). [CORE-01 AC 2; CD-5]
3. *Solve* the equilibrium with that state. unchanged.

**Dynamic semantics.** O1, O2, O4, O5 unchanged. O3 is reworded for the arming of `at`:

- **O3.** In a `Transient` analysis, time advances from this instant. A delayed commit made at `(0, n)` is due at its time (§15 T2). `at(x)` is armed
  in a `Transient` analysis only, and with `x` at tick 0 it is armed with a time equal to the current one and fires at `(0, 1)` (§13 rule 4); a
  negative time never fires. In `op`, `dc` and the operating point of `ac` no `at` is armed. [CORE-01 AC 5; CD-9]

### 16.1 Analyses without time

Rules 1, 2 and 4 are unchanged. Rule 2 states the code that follows it: **the discrete side starts once per sweep**, not once per point (the `Protocol`
continues the sweep; the carriers, `init()` and `settle` state of a point are those the previous point left, and a point commits only what the
host changed). [CORE-01 AC 3; CD-6]

3. **What waits for time does not happen.** `at` is never armed: `at(0.0)` and `every(0.0, p)` fire in no `op`, `dc` or `ac` operating point (the operating
   point of a transient is different: O3). A commit with `after d` whose due time is later than the current time never comes due: it is dropped when
   the analysis ends. A delayed definition is such a commit (§8.2.4), so a delayed drive holds its value through the analysis. A gate that should follow
   its input here says so (G.32). [CORE-01 AC 5; CD-9]

### 16.2 and 16.3

The tables of §16.2 keep their rows. The row of `cross` in the second table says the crossing is compared **after the definitions settled** at the
first point of an analysis (step 2 above). [CD-5]

**§16.3, the first sentence** (SC-29; moved here from the index draft by T21; text only, phase 0) reads: "`Analysis` has four variants (§11.1); the
equilibrium solve is `is_static()`. Every other analysis is a host procedure over them and adds no column to §16.2." [TEXT-01; SC-29]

---

## 17. Transient

### 17.3 Locating crossings

Rules 1 and 3 to 7 are unchanged.

2. Defaults: `ttol` is a session option (the run key `ttol`, §23.1); `etol` is the `abstol` of the nature of the **quantity crossed**. The quantity
   crossed is the probe `p` when `e` is `p - c` or `c - p` with `c` constant during the analysis (`e` is `v(a) - 1.0`: the potential of `a`, whose
   nature gives `abstol`); for any other `e` it is the potential quantity of the session, whose `abstol` is `vntol`. A crossing of a current or of a thermal
   quantity therefore has the tolerance of its own nature with no `etol` written. The value is the `abstol` of the nature, never the session's `vntol` when
   the nature is another. `etol` and `ttol` are `param` values (§13 rule 21). [CD-104, POS-03; D-3, R-9]
   *Replaces*: "`etol` is the `abstol` of the nature of the quantity crossed (§4 rule 3)" with the definition of "quantity crossed". Event instants of a design with a
   `cross` of a current move; they stay inside `ToleranceContract` (R-9).

> **Resolution.** The crossing of rule 1 is the crossing of the numerical solution: `ttol` bounds the distance between the landing and where the computed `e` crosses
> zero, never the distance to the closed form of the model. (unchanged)

> **Resolution.** Rule 3's guarantee is stated as: the landing time exceeds the true crossing time by at most `ttol` plus one tick, or `e < etol` holds there. Rule 4 is stated
> here. (unchanged)

> **Resolution.** A `ttol` or `etol` argument that is not finite and positive is error `E0510`. An argument that is `None` uses the default tolerance.
> *Removed*: "A tolerance the discrete side has not written yet, as at the operating point's first solve, which comes before the parameter cone's first run, has its carrier's
> initial value (§3.3.4)." A tolerance is a `param` value (§13 rule 21; T1 row 17), so it has no carrier and no initial value of a carrier: the sentence is deleted, and a carrier
> there is `E0444`. [D-3, POS-03]

> **Resolution.** *(new)* A `cross` whose `e` is not finite at a solution does not fire, raises the warning `W0501` (a record on `sim`, Part VI) and the analysis goes on. [DIAG-03 AC 4; CD-100]

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0510` | `cross` with a `ttol` or `etol` that is not finite and positive. A value known at elaboration is reported there; a param the host set to such a value, at the run. | elaboration, or run |
| §13 rule 21 | the `ttol` or `etol` of `cross` reads a value later than `param` (`E0444`) | elaboration |
| `W0501` | warning: the expression of a `cross` is not finite at a solution; the crossing does not fire and the analysis goes on | run |

[D-3; the code map]

---

## Notes for the other drafts (not text of Part V)

- Part VIII (T12): §23 gives the run keys `ttol` and `dt_min`. A `set` of a param that `cross`'s tolerance reads takes effect as any `set` does (§13 rule 21).
- Part VI (T10): the warning table carries `W0501`.
- ABI (T20): §9.2 states the commit order over the body (CD-4); the tick range error carries the instance, the statement and the instant (CD-90).
