# pss-improvements: start an expensive analysis from a good guess

**Status:** idea only (user, 2026-12-23), last in the queue. No spec, design or tasks until the user asks.

## The idea

The periodic steady state (PSS) is expensive: the shooting starts from the operating point, which for a
converter is far from the orbit. If the converter is first solved on mean values (KCL and KVL over a period,
the switches replaced by their average) and the shooting starts from that solution, it starts near the orbit.
The user tried this in ngspice and it took far fewer steps to converge.

The same holds for optimization and any run repeated many times: a point started from an averaged or an earlier
solution converges in fewer iterations, often without gmin stepping.

## What is missing today

`nodeset` is a run key, but it is only the first iterate of the operating point. The shooting starts from the
operating point once converged, so a nodeset cannot carry an averaged solution into it. What is needed is a
**start state**: capacitor voltages, inductor currents, and the discrete registers (a compensator's integrator).

## Two sources of the start state

1. **An averaged solution**, for the first run. The simulator does not guess where the PWM enters: the author of
   the switching cell also gives its averaged form, which takes the duty in place of the PWM. In a closed loop the
   duty is not guessed either: it is the value that puts the output at its reference, and it gives the start of
   the compensator's integrator.
2. **The solution of an earlier point**, for sweeps and optimization. A neighbour's orbit, its discrete state
   included, is already a good guess and needs no averaged model. Likely the first to build.

## A shooting that solves for the past

`pss` solves for the unknowns and not for the history of a `delay` or of a `convolve`, nor for the queue of commits
(`GAPS.md` H27, §16.3 rule 4). It judges the history of the orbit it found, by one rate over two periods, so a line runs
only after a long `tstab`, and a history with several rates can be accepted before it has settled. The cure is to make
the history over the reach of its term, and the queue, part of what the shooting solves for.

## Points to settle when it is planned

- How the averaged form is tied to the switching one, and how the digital modules are quieted while it is solved
  (the user's concern: the digital part has no average).
- Reproducibility: a point that starts from "the previous one" can depend on the order threads run. Starting from
  a fixed reference point avoids it.
- A circuit with more than one steady state: the guess can choose which one is found.
- `surrogate-models` (approved spec) already gives the buck an averaged power stage with the ports of the
  switching one, chosen by a structural param. This feature can take that stage as the source of its averaged
  solution, so `surrogate-models` comes first or is planned with it.
- Measure: periods and time the PSS takes on the example buck, with and without the guess.

## An orbit where a period's change is lost in rounding (2026-12-29)

`E0514` refuses an orbit to which shooting carried a state so far that a period's change is lost in rounding, and an orbit
is taken only once the Newton step left there is within what an orbit may move (§16.3 rule 5). What stays is `GAPS.md` H28:
a start state that moves by less than the tolerance is taken for the orbit, and true orbits that shooting does not reach are
refused. Shooting's Jacobian is finite differences of 1e-10 around a state near zero and is noise for a state with a slow
leak or none, which is what carries Newton that far; a better Jacobian along a slowly moving state is the repair to study.

## A circuit with a state that only grows (user, 2026-12-29)

Today a run whose state gains the same amount every period, and so never repeats (a phase that is not wrapped, a capacitor fed by a constant
current), stops with `E0514`, naming the state and the amount. The user agrees that this is not a periodic steady state, and that the
refusal stays in v0.5.0. The wish for later: a smarter analysis that solves such a case analytically once the rest of the circuit is
periodic. An idea only, to be thought through together:

- the rest of the circuit may well repeat while that state grows by a fixed amount a period: solve for the repeating part, and give the
  growing one as "this much a period", when nothing else depends on its absolute value;
- when something does depend on it (the capacitor that ends up saturating what feeds it), there is no such answer, and the refusal
  stays;
- near the answer, solve for the period directly from the circuit's linear behaviour over one period, rather than by more
  simulated periods.
