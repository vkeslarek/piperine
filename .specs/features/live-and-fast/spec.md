# Live and Fast Specification

**Status**: APPROVED by the user, 2026-12-29, with the recommended answers to Q1 to Q5 and the dependency of D1. Asked by the user for v0.5.0, before the rest of Volterine:
"coloca essa feature "live" onde vai emitindo enquanto roda e "modo rápido" para simular o mais rápido possivel de maneira
imprecisa"; "as vezes a gnt não quer precisão, a gnt quer velocidade para ver o comportamento do circuito"; on the ringing:
"é legal essa precisão de oscilação... Mas não necessariamente em TODAS as simulações". Design: `design.md`; tasks:
`tasks.md`. The five questions of the last section are answered as recommended; the tasks are written for these
answers.

**Measured**: 2026-12-29 on `plan/live-and-fast` (from `fix/after-closing` 59f4c3bfb), this machine, other work running.
Steps and Newton iterations do not depend on the load; processor seconds are user time of the whole command and include
about 1.2 s of set-up. The prototype is a patch outside the branch (`design.md` §7).

## Two features, one reason

A person at a schematic wants to see the circuit move. Two things stand between them and that today:

1. **Live.** A run already hands its rows, records and progress to a host while it runs, and can be paused and gone on
   with (`RunSink`, `run_until`, `CancelToken`): for a transient. The other analyses hand nothing until they end, the
   command prints its table only at the end and loses everything on Ctrl-C, and the REPL cannot be interrupted.
2. **Fast.** The transient spends its steps on what the person does not look at. On the user's buck (12 V, 20 kHz,
   100 µH, 22 µF, 5 Ω), 40 periods:

| Where the 27 367 steps go (684 a period) | Steps | Whose |
| --- | ---: | --- |
| ended by a `bound_step` of the model: `LogicOutput` asks for a two-hundredth of its 1 ns edge | 15 607 (390 a period) | the model's (Volterine's `EdgeStep`), not the solver's |
| ended where the truncation error allowed: of these (read in a trace with the model's bound lifted), about 45 at each edge are steps of 0.05 to 5 ps that follow the commutation of the switch into the diode's 100 pF (50 mΩ × 100 pF = 5 ps), at an error of 0.9 of the bound | 11 597 (290 a period) | accuracy bought, as designed |
| of the same 290: about 33 at each edge grow back from 5 ps to 2.5 µs at 1.5 a step with an error under a thousandth of the bound | (within the row above) | the growth limit, frozen |
| landings on events, crossings, the stop | 163 | exact, kept |

   Looser tolerances do not help because none of the first three rows is a tolerance: `reltol` 1e-2 with `trtol` 50
   takes 20 481 steps. With the model's bound lifted (`finest_edge_step`) the run still takes 12 227.

## Fast, in one paragraph

A fast transient has one number, the **fast step**: the shortest time whose detail the person wants. Below it nothing
is tested for truncation error, no step is proposed and no `bound_step` binds; above it the step control is the normal
one. Every event, commit and crossing still lands at its true instant, so duty cycles, delays and frequencies of the
digital side hold exactly, and Newton solves every step to the normal tolerances, so every point is a solution of the
circuit's equations at its step. What is lost is what happens inside one fast step: ringing faster than about twenty
fast steps is damped by the integration method (it does not stay as a false oscillation), edges are as wide as one step,
and a pulse narrower than the fast step delivers the wrong energy. The normal mode is untouched, bit for bit. A result
made in this mode says so, with the step and with counts of what was not checked.

## Gains and losses, measured (prototype)

Steps accepted; mean, ripple (peak to peak) and peak of the output over the last quarter of the run; frequency where the
circuit oscillates. "Loose" is the alternative of looser tolerances alone (`reltol` 1e-2, `trtol` 50).

| Circuit | Normal | Loose | Fast, step = stop/1000 | Steps | What fast loses |
| --- | ---: | ---: | ---: | ---: | --- |
| User's buck, continuous (40 periods) | 27 367 | 20 481 | **916** | 1/30 | mean 4.5337 V the same; ripple +0.3 %; peak +0.00 % |
| User's buck, 100 Ω load, discontinuous with 1.6 MHz ringing | 343 079 | 94 388 | **877** | 1/390 | mean +0.12 %; ripple +0.7 %; peak +0.07 %; the ringing is not drawn |
| README buck (200 periods of 10 µs, so 5 fast steps a period) | 31 974 | 11 718 | **1 403** | 1/23 | mean +0.01 %; ripple −5.6 %; peak −0.17 % |
| MOS1 ring, 5 stages, period 0.826 ns | 6 807 | 2 098 | **1 000** | 1/6.8 | frequency −0.33 %; amplitude −0.2 % |
| Bipolar amplifier, 1 mV at 10 kHz | 332 | 124 | 332 | 1 | nothing: its steps are already above the fast step |
| Rectifier, 60 Hz, 100 µF | 2 004 | 497 | **483** | 1/4.1 | mean −0.00 %; ripple −0.2 % |

Processor time of the whole command on the first row: 4.4 s to 1.4 s, of which about 1.2 s is set-up (read, check, load,
operating point). After fast, the set-up and the cost of one step are the whole run: both are owned elsewhere
(`design.md` §6).

Where fast lies, measured:

| Case | Normal | Fast | Why |
| --- | --- | --- | --- |
| LC tank, 1 MHz, Q 100, 20 periods: amplitude at the end | 122.5 V | step = period/50: 122.5; /20: −2.7 %; /10: −13 %; /4: −54 %, frequency −5.7 % | the method damps what it does not resolve |
| The ring at a step of a quarter of its period | 1.2107 GHz | 1.0474 GHz (−13.5 %), still oscillating | the same |
| User's buck with a duty of 0 to 0.2 % (on-time under 100 ns, fast step 2 µs) | mean 3.2 mV | 104 mV (16.6 mV at a step of 0.5 µs) | the pulse is narrower than the step |
| Bipolar amplifier at a step of a tenth of the signal's period | 0.4566 V | 0.4352 V (−4.7 %) | the same damping |

## Goals

- G1. A person sees the behaviour of the user's buck at least 20 times sooner in steps, with its mean within 1 %.
- G2. Every analysis that has points gives them to the host as they are made; a run can be paused, gone on with, and
  stopped with what came kept.
- G3. The normal mode gives the same bytes as before the feature.
- G4. Small enough for v0.5.0: no change to the ABI, the language, the IR or the device libraries.

## Requirements (EARS)

### Fast

- **LF-F1.** Where a transient run gives a fast step, the solver shall accept, without testing its truncation error,
  every step no longer than the fast step.
- **LF-F2.** Where a transient run gives a fast step, the step control shall propose no step shorter than the fast step,
  except to land on a time point of §17.2 rule 2, on a located crossing, on the stop, or after Newton failed to converge.
- **LF-F3.** Where a transient run gives a fast step, a `bound_step` shorter than the fast step, and the cap of a
  moving delay (§14.6.6), shall bind as the fast step: a delay shorter than the fast step is read inside the step.
- **LF-F4.** While a run is fast, the solver shall land on every time point of §17.2 rule 2 and locate every crossing of
  §17.3 exactly as a normal run does.
- **LF-F5.** While a run is fast, Newton shall converge every step to the tolerances of a normal run; when it does not
  at a step, the step shall be cut below the fast step as a normal run cuts it, down to `dt_min`, and `E0508` stands.
- **LF-F6.** When a transient run gives no fast step, the run shall be bit for bit the run of the commit before this
  feature: the same steps, tables, records and error texts.
- **LF-F7.** When a fast run ends, its outcome shall carry a fast report: the fast step, how many steps were accepted
  untested and the share of the run's time they cover, how many `bound_step` bounds were raised, how many time points lie
  closer than the fast step to the one before with the shortest such distance, and how many pulses were shorter than the
  fast step with the time and node of the first: a node that left a value and came back within one fast step by more than
  a twentieth of the range it had covered, at most one a node a fast step. Where there is such a pulse, the command and
  Python shall warn. No pulse is no statement that the run is right: an oscillation of four or five steps a period loses
  its size and leaves none. (2026-12-29: the pulses replace the largest truncation error, which did not tell a run that
  lost a pulse from one that lost none.)
- **LF-F8.** Whatever shows a result of a fast run (the header line of the command, the verdict line of `piperine test`,
  the title of a raw file, the plot's title, the REPL, the Python and Rust outcomes) shall say that it is fast and at
  which step.
- **LF-F9.** If a run that is no transient gives a fast step, or a transient gives it with `gradients`, then the host
  shall refuse the run with `P0010`, naming the key.
- **LF-F10.** If the fast step is not finite and positive, is under `dt_min`, or is above the largest step of the run,
  then the host shall refuse the run before it starts, naming the key.
- **LF-F11.** Where a run says `fast` without a step, the fast step shall be the stop time divided by 1000.
- **LF-F12.** The fast rules shall name no device, module, nature or circuit: they read only the step, the kind of the
  step and the bound.

### Live

- **LF-L1.** While an analysis with points runs (`dc`, `ac`, `noise`, `sp`, `transient`, `pss`), the session shall hand
  each row of its table to the run's sink when no later change can reach the row, in the order of the table. A `pss`
  orbit is whole only once it is found, so its rows are handed together then (`design.md` §5).
- **LF-L2.** When an analysis without a sweep ends (`op`, `tf`, `pz`, `sens`), the session shall hand its rows to the
  sink before the call returns.
- **LF-L3.** When the run's `CancelToken` is cancelled during an analysis with points that is no transient, the run
  shall end at the next point, and `Session::table` shall give the rows made.
- **LF-L4.** When a suspended transient is gone on with, the table and the records of the whole run shall be those of
  the same run never suspended.
- **LF-L5.** When the command receives an interrupt during a run, it shall stop the run at the next accepted step or
  point, write the rows and records made to every output the run names, print the table made with a line that says where
  it stopped, and exit with status 130; a second interrupt shall end the process. A run of a batch (a sweep, a Monte
  Carlo run, an optimization) shall so end with the points that finished written whole to the outputs it names, a line
  that says it was interrupted and how many of how many finished (a search says how many candidates, and gives the best
  of them that meets every constraint, with its params and margins, when there is one), and each point the
  interrupt found in the middle of its run named and left out. When the REPL receives an interrupt with no run to stop, it
  shall say in one line how to leave, under a new prompt, and go on with its session as it was.
- **LF-L6.** When the REPL receives an interrupt during `run` or `continue`, it shall suspend the run and return to its
  prompt; `continue` with no argument shall go on to the stop.
- **LF-L7.** Where `--csv` or `--records` names `-`, the command shall write the rows or the records to standard output
  as they are handed, and shall print no table.
- **LF-L8.** The Python host shall give what the Rust host gives for LF-L1 to LF-L4, held by `host_surface.tsv`.

## Out of scope

| Left out | Why | Where it goes |
| --- | --- | --- |
| A first-order method (backward Euler) for fast | one solve a step in place of two, but more damping; not needed for the gain | later, measured first |
| Fewer Newton iterations, a looser Newton | makes points that are not solutions; the user's "imprecise" is about time detail | not proposed |
| Bypass of quiet devices, kept factors across steps, single precision | costs of one step; a bypass needs the ABI to declare it | `analog-optimization` (T2 to T13, T53, T54) |
| An averaged or surrogate converter | another feature | `surrogate-models` (V13) |
| A warning that knows when fast lied | the solver cannot know; LF-F7 gives the numbers | later: compare a window run in both modes |
| Fast for `pss` and for gradients | shooting and derivatives through untested steps need their own study | later |
| The status line of the command while it waits | owned by the polish list (rows 4 and 5) | polish |
| Rows of each point of a batch (sweeps, Monte Carlo) | a batch has its own sink already | unchanged |
| Volterine's drawing, its pause button, its badge | Volterine's repository | `tasks.md`, "How Volterine takes it" |

## Questions only the user can answer

| # | Question | Recommendation |
| --- | --- | --- |
| Q1 | The default fast step: stop/1000, or must the person always give it? | stop/1000 for `--fast` alone (ten times finer than the default largest step); Volterine gives it from the plot: the time of one pixel column. |
| Q2 | The name: `fast` and `fast_step`? | Yes: `fast = true`, `fast_step = <seconds>`; `--fast`, `--fast-step`. Not `resolution`, which is the tick of the digital side. |
| Q3 | May `piperine test` judge a fast run? | Yes, and the verdict line says `fast`; a run table may say `fast = true`. A check that fails only in fast is the person's to read. |
| Q4 | Volterine's `EdgeStep` asks for 200 steps an edge in the normal mode (57 % of the buck's steps). Keep it there? | Keep it in normal, since fast lifts it by LF-F3; but ask Volterine to measure what it buys: with it lifted the normal run has the same mean and ripple (4.5337 V, 0.434 V) in 12 227 steps. |
| Q5 | The growth limit of 1.5 a step costs the normal mode 8 to 16 % of its steps on the buck (growth 10: 25 283 of 27 367; with the model's bound lifted 10 306 of 12 227). It is frozen. Open it for study? | Not in this feature. Recorded as a separate item with this evidence; a change would move ngspice parity pins. |
