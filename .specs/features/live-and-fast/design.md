# Live and Fast Design

**Spec**: `spec.md`. **Tasks**: `tasks.md`. Nothing here is built; §7 says how each number was taken.

## 1. What makes an edge cost, measured

The user's buck in continuous conduction, 40 periods, `--stop 2m`, default tolerances. The counts are the run's own
(`TransientStatistics`, printed by a line added to the command in the prototype).

| Run | Accepted | Ended by `bound_step` | Ended by the truncation proposal | Landings | Rejected | Newton iterations |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| normal | 27 367 | 15 607 | 11 597 | 160 | 42 | 72 154 |
| normal, the model's bound lifted (`--simparam finest_edge_step=1e-6`) | 12 227 | 0 | 11 940 | 160 | 516 | 45 756 |
| normal, growth 10 in place of 1.5 (prototype knob) | 25 283 | | | | 53 | 68 120 |
| normal, bound lifted and growth 10 | 10 306 | | | | 893 | 45 009 |
| `reltol` 1e-2, `trtol` 50 | 20 481 | | | | 1 | 46 217 |

A trace of one period of the second run (157 steps), at the rising edge:

```
+5.0e-12  dt=9.4e-07  Ordinary    error 1.27      the step that lands on the PWM's event
+5.1e-12  dt=1.0e-13  ReadsJump                   the step after the jump: a tenth of the gap
+5.05e-10 dt=5.0e-10  Ordinary    error 1e-5      to the middle of the 1 ns ramp: the switch passes its threshold
+5.051e-10 dt=9.8e-14 ReadsJump   error 2.9
   ... 42 steps of 5e-14 to 5e-12, error 0.5 to 0.95 of the bound      the commutation: 50 mohm x 100 pF = 5 ps
   ... 34 steps from 5e-12 to 2.3e-06, each 1.5 times the last, error 2e-3 falling to 1e-8 then rising      growth
   ... 6 steps of 2.5e-06, error 0.95                                   the ripple itself
+2.0e-05  dt=1.0e-13  ReadsJump                   the falling edge
+2.00005e-05 dt=1.0e-15 Ordinary, then dt=1.0e-15 ReadsJump             two steps at the 1 fs floor
```

Four causes, in the order of their size:

1. **The model asks for it.** `LogicOutput` of Volterine's library calls `bound_step(edge_time / 200)` while its
   `transition` moves ("No step jumps over an edge: see `EdgeStep`"). 390 steps a period, 57 % of the run. This is not
   the solver's, and it is why no tolerance changed the count the coordinator saw (230 to 260 an edge with the ramp's own
   landings). It is Volterine's to decide (spec Q4); fast lifts it by a general rule (LF-F3).
2. **The commutation is stiff and is resolved.** The switch (50 mΩ) into the diode's 100 pF has a time constant of 5 ps.
   The truncation test holds the step near 0.1 ps to 5 ps for about 45 steps, at 0.9 of its bound. Accuracy bought as
   designed; not waste.
3. **Growth.** From 5 ps back to 2.5 µs at 1.5 a step is 34 steps during which the error is far under its bound.
   Lifting the limit to 10 saves 8 % of the normal run (16 % with the model's bound lifted) and adds rejections. **This
   is the one item that could be called waste, and it touches what is frozen**: recorded as spec Q5, not changed here.
4. **The tenth-of-the-gap rule lands at the floor.** After a jump the step is a tenth of the smaller of the last step and
   the gap to the next due time; when the last step was a remainder cut by a landing, the tenth is under 1 fs and the run
   takes one or two steps at `dt_min`. Two to four steps an edge; same remark as 3.

The discontinuous case (100 Ω load) takes 8 577 steps a period: the inductor rings with the diode's capacitance at
1.6 MHz for the rest of each period and every period of the ringing is followed at full accuracy. Nothing there is waste;
it is the detail the user said is not wanted in every run.

## 2. Fast: the rule

One number, `fast_step`, held by the transient's options. It enters the step control at four places, and nowhere else:

| Place | Normal | Fast |
| --- | --- | --- |
| `assess_step` (the truncation gate) | accept when the error is within `trtol` | the same for a step longer than `fast_step`; a step no longer than it is accepted and counted, its error kept for the report |
| `propose_time_step` (after an accepted step), `cut_after_failure` for a truncation rejection | the controller's value | the larger of it and `fast_step` (never above `max_step`) |
| `device_propose`: the step after a jump, and the restart after a host `set` | a tenth of the last step and of the gap | the larger of that and `fast_step`; a landing still cuts it |
| `device_propose`: the cap of `bound_step` | the smallest `dt` executed | the larger of it and `fast_step` |

Unchanged in fast: the landings (the protocol's `plan_step`), the crossing locator and its `ttol`, Newton and its
tolerances, the cut after a Newton failure (free down to `dt_min`), the first-order step that reads a jump, `max_step`,
the step budget, every analysis other than the transient.

Why this is one rule and not four: the specification already has it. §17.2 and `E0508` say that a step that fails the
truncation test **at the smallest step** is accepted and counted, never failed, "as ngspice does". Fast names a second,
larger smallest step for the truncation test alone: "the smallest step the truncation error may ask for". The three
other rows are what "may ask for" means wherever a shorter step is asked for on behalf of accuracy in time. Newton keeps
the true `dt_min`.

Why the method needs no change: TR-BDF2 is L-stable, so a mode of the circuit faster than the step decays in the step
and does not alternate, as a trapezoidal step would. That is the whole "damps what it cannot see" of the idea, already in
the solver. The tank and the ring rows of the spec measure how much it damps: under 1 % of amplitude at 30 steps a
period, 13 % at 10, half at 4.

## 3. The alternatives, with numbers

Same prototype, same circuits; steps accepted. "Tau" is the rule of §2.

| Alternative | User's buck, continuous | README buck | Ring | What it costs |
| --- | ---: | ---: | ---: | --- |
| normal | 27 367 | 31 974 | 6 807 | |
| looser truncation and Newton (`reltol` 1e-2, `trtol` 50) | 20 481 | 11 718 | 2 098 | still pays the bound, the commutation and the growth |
| larger growth alone (10) | 25 283 | 26 368 | not run | 8 to 18 %, more rejections |
| the model's bound lifted alone | 12 227 | no such bound | no such bound | one model's choice, not a mode |
| **tau = stop/1000** | **916** | **1 403** | **1 000** | spec table |
| tau and growth 10 | 911 | not run | not run | nothing gained: above tau the error rules, not the growth |
| tau at a fixed step (`max_step` = tau) | 1 081 | not run | not run | more steps: the quiet stretches cannot be taken long |
| tau = stop/4000 | 1 078 | not run | 3 964 (tau 5 ps) | finer, for a person who wants it |
| tau, the step after a jump left at the tenth | 1 286 | not run | not run | 40 % more steps for the same means, and it does not repair the narrow pulse (104 mV to 106 mV) |

Not prototyped, judged from the profile and the counts:

- **Backward Euler in place of TR-BDF2.** One solve a step in place of two: at most half the time of a step. First
  order, so more damping than the table shows. Left for later, behind a measurement on the same six circuits.
- **Fewer Newton iterations, or a looser Newton.** Fast spends 7.9 iterations a step on the buck (two stages, jumps
  included), so a gain of up to about 2 is there. But a point would stop being a solution of the equations: wrong
  currents, not coarse time. The user's "imprecise" was about the oscillation's detail. Not proposed.
- **Kept factors, bypass of quiet devices, single precision.** They cut the cost of a step, not the count. The cost of a
  step is 74 % call path and stamps (the ring's profile, polish survey), which `analog-optimization` phases 1 and 2
  rewrite; a bypass needs a statement of the device that its output did not move, which is an ABI rule, not this
  feature's.

## 4. What the person is told

A fast run cannot know when it lied: the pulse narrower than the step and the edge of 1 ns look the same to the solver
(two time points closer than the fast step), and only one of them carries energy. So the run reports numbers and the
documentation says the rule of thumb.

`FastReport`, in `RunOutcome` beside `statistics`:

| Field | Meaning |
| --- | --- |
| `step` | the fast step, seconds |
| `untested_steps`, `steps` | steps accepted without the truncation test, of all accepted |
| `untested_time` | the share of the run's time those steps cover |
| `raised_bounds` | how many times a `bound_step`, and the cap of a moving delay (§14.6.6), was raised to the fast step |
| `close_points`, `closest` | time points closer than the fast step to the one before, and the shortest such distance |
| `pulses`, `first_pulse` | pulses shorter than the fast step (below), and the time and node of the first |

The command prints the first line as its header and the others after the table (the figures below only show the
form; they are not a measurement):

```
run buck: transient, top Top, fast (step 2.000000e-6)
...
fast: 874 of 916 steps untested (93.1 % of the time);
      15607 step bounds raised; 160 time points closer than the step, the closest 1.000000e-9
warning: 40 pulses shorter than the fast step, first at 1.250000e-4 on Top.sw
```

Rule of thumb for the Book and the help: *an oscillation needs twenty fast steps a period to keep its size; what is
shorter than one fast step is not there; means and slow envelopes hold.*

**Pulses shorter than the step.** After each accepted step shorter than the fast step, the solver looks back one fast step: a node that
left a value and came back, by more than a twentieth of the range it has covered (and by more than `reltol` and `vntol`
tell apart), is one pulse, at most one a node a fast step. An edge goes and stays and is none. It keeps the node
potentials of the points of the last fast step, in fast mode alone, and names no device or source. The count is
one-sided: it says that a pulse was shorter than the step, and 0 does not say that the run is right. The blind spot is
what no point saw: a tank at four or five steps a period loses its amplitude and counts nothing. The largest truncation
error accepted was measured at T3 and judged: it did not tell the lying run from the honest one (107 on the honest buck,
45 on a tank whose amplitude falls), so nothing shows it and the report does not carry it.

## 5. Live: what exists and what is added

Exists today and is kept as it is: `RunSink::{record, row, progress}` for a transient, in Rust and in Python;
`Session::run_until` with `Wait`s; `CancelToken` suspends a transient and a reset goes on; `Session::table` holds the
rows so far; the command writes records as they come and a CSV of scalar columns as the run goes; Volterine already
draws rows through its `Watch`.

Added:

| Piece | Where | Size |
| --- | --- | --- |
| The rows of `dc`, `ac`, `noise`, `sp` handed at each point; of `op`, `tf`, `pz`, `sens`, `pss` when they end | `piperine-api/src/session/{sweep,frequency,small_signal,operating_point,periodic,scattering,sensitivity}.rs`: one call of `sink.row` where a row is pushed; the solver's analyses already test the cancel token at each point (`dc.rs` 536, `ac.rs` 235) | M |
| A cancelled analysis with points keeps its rows | the same files: on `Cancelled` the session keeps `self.rows` and is `Finished` | S |
| Interrupt in the command | `piperine-cli`: a handler that cancels the token; second interrupt restores the default action. Needs one dependency (`ctrlc`) or a `signal` call through `libc` in the cli alone: decision D1 below | S |
| Interrupt in the REPL, `continue` with no argument | `commands/repl.rs`; at the idle prompt the handler writes how to leave and returns (`Interrupt::keep_idle`), so no interrupt there ends the shell | S |
| Interrupt of a batch | `commands/batch.rs` gives the batch the handler's token (`BatchOptions::cancel`). A cancelled sweep or Monte Carlo run tells its sink what it made (`BatchSink::interrupted`: the report of the finished points and the points cut), then returns `Failure::Cancelled` as before; a search so tells the best feasible candidate judged (`OptimizeStop::Interrupted`); the command writes that report as a whole batch's, says how many of how many finished and names the cut points. The points run on threads of the process, so none is left behind. `piperine test` is not watched: it judges a whole batch or none | S |
| `--csv -`, `--records -` | `commands/run.rs`: `Destination::Lines` already writes to standard output for records; the table file takes the same | S |
| Python: the same, `KeyboardInterrupt` suspends | `piperine-python` | S |

**D1.** The interrupt handler: `ctrlc` (one small crate, the three platforms of the release) rather than `libc` and
`unsafe` in the cli. The handler only sets the token; everything else runs on the run's own thread.

No new type of event: Volterine needs rows, records, progress and the state of the session, which it has. The one thing
it lacks for a pause is to call `run_until` in place of `run`.

## 6. Collisions and help from `analog-optimization`

Fast edits `piperine-solver/src/analyses/transient/{options,step_control,attempt}.rs`, the statistics of the result, and
the api, cli and python hosts. `analog-optimization` phases 0 to 3 edit the call path and the stamps
(`piperine-analog-solver/src/device/`, `piperine-abi/src/{caller,lens}.rs`, the transpiler's runtime); its phase 5 edits
convergence and reads. The one shared file is `step_control.rs` if AO's T31 (reads between two points) lands there;
whichever merges second rebases a few lines.

Its pins (`analog_counts`, T1) are counts of the normal mode: this feature must leave them equal, and they are the best
proof of LF-F6 once they exist. Until then T2 takes its own counts.

What of it makes fast runs faster: after fast, a run is its steps times the cost of a step, and nothing else. T2 to T8
(the call path), T10 to T13 (stamps as a table) and T53 (fill and solve) cut that cost for every mode. On the user's
buck fast already leaves 0.2 s of run in 1.4 s of command; the 1.2 s of set-up is the polish list's (rows 10 and the
set-up note).

## 7. How the numbers were taken

Tree `/var/tmp/wt-live-fast`, target `/var/tmp/target-live-fast`, dev profile (the solvers at `opt-level = 2`). The
prototype is `/var/tmp/lanes/live/prototype.patch`, never committed: an environment variable for the fast step read in
`assess_step`, `propose_time_step`, `device_propose`, `cut_after_failure` and the restart of `attempt.rs`; one for the
growth bound; a line that prints `TransientStatistics`; a line that prints each accepted step. Circuits in
`/var/tmp/lanes/live/`: `duty/` (the user's buck, continuous), `dcm2/` (the same with 100 Ω), `dcm/` (duty ramp from 0),
`buck.msl` (README), `ring.msl`, `amp.msl`, `rect.msl`, `tank.msl`; `m.sh` runs one case and `metric.py` reads its CSV
(time-weighted mean, peak to peak and maximum over the last quarter, frequency from rising crossings of the mid level).
Every run in a scope of 4 GB, 300 % of a processor, `nice 15`.
