# PSS Improvements Specification

**Status**: DRAFT for the user's approval, 2026-12-29. Comes after v0.5.0; nothing is implemented now. Design:
`design.md`; tasks: `tasks.md`; the first thought: `idea.md`. Seven questions are open (last section), each with a
recommendation; the tasks are written for the recommended answers.

**Base**: `fix/pss-timers` 933944a53, which holds `fix/pss-bound` (`E0514`, a shot keeps no step). **Not prototyped**:
this specification rests on what `GAPS.md` H15 and H27 and §16.3 already measured and on a reading of
`analyses/pss.rs`, the plan's timers and the runtime's `TimerClock`. T1 measures every case before any repair, and two
claims are marked "to confirm" where a figure is still owed.

## Problem

A periodic steady state is found when what a period starts with equals what it ends with. Today "equals" means three
different things, and each fails a person in its own way:

| What is compared | How, today | What goes wrong |
| --- | --- | --- |
| the discrete nets | byte for byte (`x.nets == y.nets`) | a net that holds a time counted from the start of the run never equals itself a period later: the instant an armed `at` last fired for, the `t0` of a `transition`, the `t` of `since`, the count of `every`. A comparator with a logic output, a clock made with `every`, a PWL or pulse source are refused, though the circuit is periodic (H15) |
| the histories of `delay` and `convolve`, the queue of commits | not solved for; judged afterwards by one settling rate over two periods | two rates that nearly cancel, or one slower than 0.999 a period, pass in silence 2 to 8 % off; a line needs a long `tstab` (H27) |
| the unknowns | Newton on a dense matrix made of one transient for each unknown, accepted on the residual, relative to the size of the candidate | a candidate far away buys its own tolerance: 1 µF on a 5 V diode clamp is given −4.8e27 V, an integrator closed by `tanh` −5.4e10 for 0.55; a slow leak takes many periods |

## The rule

**The state of a period is everything a continued transient starts from, each part compared as what it is.** A part is
one of four kinds, and its kind is a fact of the design that the device library declares; the solver knows no module,
timer or device by name.

1. **A value.** Equal when its bytes are equal (a discrete net) or within the orbit's tolerances (an unknown, a charge,
   a history). This is today's rule and the kind of everything not declared otherwise.
2. **A time.** A part whose value moves with the clock: a period later it holds what it held plus its **time weight**
   times the period. An instant has weight 1 (`t <- now()`); the count of `every` has weight `1 / period`, since it is
   read only as `t0 + k * period`. Equal when end minus start is the weight times the period, to the tick. A value is a
   time of weight 0, so 1 and 2 are one comparison.
3. **A time out of reach.** A time has a **reach**: how far back its readers tell two instants apart. A time read only
   as the due time of an `at` has no reach into the past (a past time never fires, whichever it is); the instant an `at`
   last fired for is read only as "is it this tick", a reach of one tick; a time read as a number (`now() - t`) reaches
   all the way. Two times both further back than the reach are equal. An infinite time (`-inf`, "never") is equal to
   itself under every weight, by arithmetic.
4. **A past.** The history of a `delay` or a `convolve` over its reach, and the queue of commits. Part of what the
   shooting solves for (the histories) or carries from shot to shot (the queue and every discrete part), and then
   compared as 1 or 2.

Weights and reaches are derived from the IR by one analysis of how a carrier is written and read (design §2): no
attribute in the source, no list of modules.

## What each part costs and what it lets a person do

| Part | Size | What a person can do after it |
| --- | --- | --- |
| A. Times in the period's state (rule 2 and 3) | M: plan analysis, two ABI fields, one comparison in the solver, two lines of `transition` | `pss` of a comparator with a logic output, of a design clocked by `every`, of a PWM made in logic, of a pulse or PWL source: the common converters and every Volterine sheet with a `LogicOutput`. Closes H15 |
| B. A shooting that solves for the whole state (rule 4) | L: `analyses/pss.rs` rewritten around a matrix-free Newton; histories read and written as vectors | `pss` of a line or a `convolve` with no `tstab` and no silent miss; an orbit accepted by its distance, not by its residual; circuits with thousands of unknowns (one transient for each Krylov vector, not for each unknown). Closes H27 |
| C. A search that cannot run away | M: backtracking on the correction, a tolerance scale fixed before the search, on top of `E0514` | the clamp and the `tanh` integrator get their orbit or a refusal that names the unknown, never 1e27 |
| D. A start from an earlier solution | M: the period's state leaves a run and enters another; a batch starts every point from its reference point | a sweep or an optimization of a converter pays the long tail once; a person passes yesterday's orbit to today's run |

## Requirements (EARS)

### A. Times

- **PS-A1.** The plan shall give every discrete carrier and every `last_accepted` term of a body a time weight and a
  reach, derived from the body's IR alone.
- **PS-A2.** Where a carrier is written with terms of different weights, or a weighted carrier is read by anything that
  is not linear in it with a result of weight 0 or 1, the plan shall give it weight 0.
- **PS-A3.** The device ABI shall carry the weight (a value of the parameter cone) and the reach of each discrete pin and
  each kept term; a library that declares neither shall be read as weight 0.
- **PS-A4.** When a periodic steady state compares a discrete part at the start and the end of a period, it shall take
  them as equal when end minus start is the weight times the period within one tick, or when both lie further back than
  the reach, or when both are the same infinite time.
- **PS-A5.** If a part does not close, then the run shall fail with `E0513`, naming the net or term, its kind, the two
  values and what a period would have asked for.
- **PS-A6.** When a `transition` comes to rest, it shall forget the instant and the level of its last edge.
- **PS-A7.** The solver shall name no module, timer or device: the comparison reads the weight and the reach alone.

### B. The whole state

- **PS-B1.** A shooting shall solve for the unknowns, the charges, the kept terms and the histories of every `delay` and
  `convolve` over their reach, and shall carry the discrete state and the queue of commits from each shot to the next.
- **PS-B2.** A shooting shall accept an orbit when the correction Newton would still make is within the orbit's
  tolerances, and a period run from it returns to it.
- **PS-B3.** The linear solve of a shooting step shall need no more transients than its Krylov space has vectors, and
  shall bound that number.
- **PS-B4.** The one-rate judgment of §16.3 rule 4 shall be removed with the cases it guarded: a history is solved for,
  not estimated.

### C. A bounded search

- **PS-C1.** The tolerances of a shooting shall be scaled by the sizes seen in the warm-up and the first period, fixed
  before the first correction.
- **PS-C2.** When a correction does not reduce the next correction, the shooting shall shorten it, and after a bounded
  number of shortenings shall fail naming the unknown that moves most.
- **PS-C3.** If a shot ends with a value that is not finite, then the shooting shall take the correction that led there
  as failed (PS-C2), never as a state.

### D. A start state

- **PS-D1.** The outcome of a `pss` run shall hold the period's state it found, and a `pss` run shall take one as its
  start, in the Rust and Python hosts and by a file from the command.
- **PS-D2.** If a start state does not fit the design (another shape, another structural param), then the host shall
  refuse it before the run, naming what differs.
- **PS-D3.** Where a batch runs `pss`, every point shall start from the state of the batch's reference point, so that a
  result does not depend on the order points run in.

## Out of scope

| Left out | Why |
| --- | --- |
| A start from an averaged model of the converter | needs the averaged stage that `surrogate-models` gives; PS-D1 is the door it will use |
| A `since` whose signal does not change in the period | its age really grows; it is refused by PS-A5 with its net named. Telling that no reader cares would need a bound on what a comparison can tell, which no analysis gives in general |
| A clock whose period does not divide the run's | not periodic at `T`; PS-A5 says by how much |
| Periodic small-signal and periodic noise (V16) | its own feature, on the orbit this one finds |
| `fast` transients inside a shooting | `live-and-fast` leaves `pss` out |
| Harmonic balance | ROADMAP 20 |

## Questions only the user can answer

| # | Question | Recommendation |
| --- | --- | --- |
| Q1 | A slot nobody reads at rest (`y0`, `t0` of a `transition`): should the ABI declare "dead here", or should the module forget it? | The module forgets (`-inf` and `y0 <- y1`, two lines). "Dead here" depends on other state, so the ABI would need a function the solver calls for each slot; an infinite time needs no rule at all. A person's own module with a stale register is told its net by PS-A5 and repairs it the same way. |
| Q2 | Is a count of time (`k` of `every`, weight `1 / period`) worth a real-valued weight, or should `every` keep an instant instead? | The weight. `next <- next + period` is an instant and simpler, but it drifts from `t0 + n * period` by rounding, which the spec forbids; the weight costs nothing more once instants exist. |
| Q3 | Replace the dense Newton and Broyden wholly by the matrix-free one, or keep both? | Replace: one method. The `pss` twins may move in their last digits, within their tolerance; a re-pin is exact and listed. |
| Q4 | A batch's reference point: its first point, or each point's neighbour? | The first point: reproducible whatever the threads do. A neighbour is closer and order-dependent. |
| Q5 | The ABI change is two fields a library may leave out. Now, or with ABI 1.1 (H22)? | Now, as an addition with a default: no library written by hand changes. |
| Q6 | `analog-optimization` T34 ("PSS with a state that holds a time") is this feature's part A for kept terms. Move it here? | Yes: AO keeps its measurement only if it lands first; the repair is one rule here. |
| Q7 | The start state from the command: a file written by `--period-state-out` and read by `--period-state`? | Yes, opaque and versioned with the design's hash; refused by PS-D2 when stale. |
