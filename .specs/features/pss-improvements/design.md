# PSS Improvements Design

**Spec**: `spec.md`. **Tasks**: `tasks.md`. Read from the tree at `fix/pss-timers` 933944a53; nothing was run.

## 1. What is there

- `analyses/pss.rs` (`PssSolver::solve`): the unknowns as a vector; a dense `M − I` from one transient for each unknown
  (`finite_difference_jacobian`), then Broyden updates; accepted when the residual is under `shoot_tolerance`; then
  `verify_orbit`: `check_orbit_repeats`, `check_past_repeats` (rule 4, one rate) and `verify_digital_periodicity`, which
  is `x.nets == y.nets` on the bytes of every instance's nets, then `check_events_close` on the queue.
- `check_state_returns` (`fix/pss-bound`): `E0514` for a state that moves alike in two periods and still as much a
  thousand periods along. A shot keeps only the step it arrives at.
- Timers: the plan gives an `at` that something re-arms a private pin `at:<k>:reached` (`PlanTarget::Reached`), written
  with the firing. The runtime reads it in one place: `TimerClock::is_now(reached)` in `Commits::rearm`, "has this tick
  fired already". `arming_delay` gives a past time `+inf`: never.
- `every` (`std/values.msl`): `signal k: Bit<u64>`, `at(t0 + (first + k) as f64 * step)`, `k <- k + 1`. `since`:
  `t <- now()`, read as `now() - t`, `-inf` before the first change. `transition`: `y0`, `y1`, `t0`, `dt`, with
  `at(t0 + dt) && dt > 0.0`.

Every time in a net is one of: an instant made from `now()`, a count multiplied into an instant, or the plan's own
`reached`. None is marked, so the bytes are all the solver has.

## 2. Part A: weights and reaches

### The analysis (plan, a side table beside the body's plan)

Each expression of a reaction, a definition or an `at` has a **weight**: how much its value moves when every time of the
run moves by one second. It is a number or an expression of the parameter cone, or "unknown".

| Expression | Weight |
| --- | --- |
| a literal, a param, a potential, a flow, `-inf`, `+inf` | 0 (an infinite literal fits every weight) |
| `now()` | 1 |
| a carrier `c` read | `w(c)`, an unknown of the analysis |
| `a + b`, `a - b` | `w(a) ± w(b)` |
| `a * p`, `a / p` with `p` of the parameter cone | `w(a) * p`, `w(a) / p` |
| a cast between number types, `Some(a)`, a field of a struct | that of its operand |
| anything else (a comparison, a product of two weighted terms, a call) | 0 if every operand is 0, else unknown |

Constraints, solved to a fixed point over the body (they are linear in the `w(c)`):

- a commit `c <- e`, a definition `c = e` and an initial value give `w(c) = w(e)`;
- the time of an `at(e)` gives `w(e) = 1`;
- an operand of weight "unknown", or a carrier with two different weights, makes every carrier involved a value
  (weight 0): the safe answer, today's comparison.

`every`: `at(t0 + (first + k) * step)` gives `w(k) * step = 1`; `k <- k + 1` gives `w(k) = w(k)`. So `w(k) = 1 / step`,
a value of the parameter cone, computed where the library computes a promised delay today (`PlanDigital::is_promised`).
`since`: `t <- now()` gives 1, and `now() - t` has weight 0, as a reader wants. `transition`: `t0 <- now()` gives 1 and
`at(t0 + dt)` agrees with `w(dt) = 0`.

The **reach** of a weighted carrier is the widest of its readers: `Due` when it is read only inside the time of an `at`
(and by its own commit); `Tick` for the plan's `reached` pin, whose one reader is `is_now`; `All` otherwise. The plan
states the reach of `reached` where it makes the pin; it is the pin's own contract, not a case in the solver.

A `last_accepted(e)` term of `analog` gets `w(e)` by the same table and reach `All`. *To confirm (T1)*: that the
bipolar's `last_accepted(moment)`, which keeps the time of the last accepted point, is what refuses a `pss` of a BJT
today. If instead it is the kept step size (`step_history`), that is a value which repeats only when the steps do, and
T6 says how it closes.

### The ABI (the only addition)

| Where | New | Default | Read by |
| --- | --- | --- | --- |
| `DiscretePinSpecification` | `time_weight`: none, the constant 1, or the index of a prepared value of the parameter cone | none: a value | the solver's period comparison |
| the same | `time_reach`: `All`, `Tick` or `Due` | `All` | the same |
| the kept term's specification (`last_accepted`) | the same two | the same | the same |

A library written by hand that declares neither behaves as today. `LibraryConformance` gains one check: a weight names
a prepared real, and a pin with a reach other than `All` has a weight. Chapter and annex of `docs/abi` to edit: the pins
chapter (discrete pin fields), the kept terms, Annex of the checks; cited in `tasks.md` T3.

### The comparison (solver)

`PeriodState::closes(start, end, period)` replaces `x.nets == y.nets`. For each discrete pin of each instance, by its
layout: weight none → bytes equal. Weight `w` → read both as the pin's number type; equal when both are the same infinite
value, or both are before `now − reach` at their own end (`Due`: before `now`; `Tick`: before the tick of `now`), or
`|end − start − w·T| / w` is within one tick. A struct or array pin is compared field by field; a field has the weight
its carrier's field has. The queue (`check_events_close`) is unchanged.

`E0513` then says, for the net: `Top.clk.k counts time and advanced by 3 in the period where 3.5 was asked (period of
the run 3.5 times its own)`, or `Top.mon.t is an instant last written before the period: what reads it sees its age
grow`.

### The library

`transition` at its far corner and at a change with no duration: `y0 <- y1` (or `to`) and `t0 <- -inf`
(`/var/tmp/spec-closure/pss-transition-rest.patch` with `-inf` in place of `0.0`, so `t0` keeps one weight). `analog`
reads `t0` only while `dt > 0`. The listing of Part VII follows. `every` and `since` do not change.

## 3. Part B: the whole state, matrix-free

The state vector `s` of a period: the unknowns, the charges and kept terms (what `step_to_vector` holds today), and the
samples of each `delay` and `convolve` history over its reach, taken on the history's own grid relative to the end of
the period (`device/delay.rs`, `device/convolution.rs` already snapshot and restore them: `find_input_jumps` uses it).
The discrete state and the queue are not in `s`: they are carried, each shot starting from what the last ended with,
and must close by part A.

`F(s) = Φ_T(s) − s`. Newton: solve `(M − I) ds = −F(s)` with GMRES, where `M v` is one more transient from
`s + ε v`, differenced against the shot already made (the same difference `finite_difference_jacobian` takes, for one
direction in place of one unknown). The Krylov space is bounded (PS-B3: 30 vectors, restarted once); a circuit has as
many slow modes as it has slow states, and the fast ones are already in `F`.

Acceptance (PS-B2): `|ds|` scaled by the tolerances of PS-C1 at most 1, then one confirming period. This is what
removes the silent misses of H27: two rates that cancel in the residual do not cancel in `(M − I)^-1 F`, and a mode at
0.999 a period has a correction a thousand times its residual. `check_past_repeats` and the rate text of §16.3 rule 4
go; rule 4 becomes "a period's state is the four kinds, and an orbit is one whose state closes".

Cost: one transient for the shot, one for each Krylov vector. Today: one for each unknown on the first iteration. For
the README's amplifier (5 nodes) it is about the same; for a converter with a line, or a thousand nodes, it is the
difference between running and not.

Discrete jumps: a perturbation that moves an event across the period's end makes `M v` discontinuous. Today's finite
difference has the same weakness. The line search of part C takes it as a failed correction and shortens; no special
handling.

## 4. Part C: a search that cannot run away

- **A fixed scale.** The tolerance of each part of `s` is `abstol + reltol × size`, where `size` is the largest
  magnitude that part took in the warm-up and the first period. It is fixed before the first correction (PS-C1), so
  −5.4e10 cannot be "within 1e-3 of itself".
- **Backtracking.** A correction is kept when the correction computed from where it leads is smaller (the natural
  monotonicity test, in the fixed scale); else it is halved, at most eight times, and then the run fails naming the part
  that moves most (PS-C2). A non-finite shot is a failed correction (PS-C3). `damp_update` goes.
- **`E0514`** stays as `fix/pss-bound` made it, run before the first correction.

*To confirm (T1)*: that the clamp's −4.8e27 V and the integrator's −5.4e10 are a first correction taken whole, and not
orbits of the equations. If one is an orbit, C refuses nothing and the case is recorded with the equation that admits
it.

## 5. Part D: a start state

`PeriodState` (api): `s`, the discrete state and the queue at the start of the period, with the hash of the design and
of its structural params. `RunOutcome::period_state`; `RequestOptions::period_start`. The shooting starts from it in
place of the operating point, and skips `tstab` unless the run gives one. A batch solves its reference point first (the
point of the sweep's first values, or the nominal draw of a Monte Carlo run) and hands its state to every other point
(PS-D3). The command: `--period-state-out FILE`, `--period-state FILE`.

The averaged start of `idea.md` is the same door with another source; it waits for `surrogate-models`.

## 6. Collisions

| With | Where | What to do |
| --- | --- | --- |
| `analog-optimization` T34 | the same defect (a kept time in `pss`) | spec Q6: it moves here; AO keeps T30 to T33 |
| `analog-optimization` phases 1 and 2 | they rewrite how a device is called and stamped; this feature reads histories and pins, not the call path | none in files; a shot is a transient, so every gain there is a gain of each Krylov vector |
| `analog-optimization` T31 (reads between two points) | history sampling in `delay.rs` | whichever lands second rebases; B reads histories through their snapshot, not their interpolation |
| `live-and-fast` | `TransientAnalysisOptions::fast_step` | `PssAnalysisOptions::transient` sets none; `pss` refuses `fast` (LF-F9). Its LF-L1 hands `pss` rows at the end: unchanged by B |
| `fix/pss-bound`, `fix/pss-timers` | `pss.rs`, §16.3 rules 4 and 5 | the base; rule 5 is kept, rule 4 is rewritten by T10 |
| ABI 1.1 (H22) | the specification of pins | additive; spec Q5 |
