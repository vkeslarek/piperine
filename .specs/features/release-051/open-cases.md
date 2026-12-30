# Open cases of lane M (M5)

## VDMOS self-heating: the transient does not finish (not a Piperine defect)

- Case: a VDMOS with self-heating whose transient heats without a bound (the owner's hunt case; it is not in
  the repository). With the default options it does not finish: at `t = 44.2809 ms` the step falls to 1 fs
  and the run ends at the budget of 2 000 000 steps, `tj` near 468 C. It is not `E0507` with the default
  options.
- ngspice-47 on the twin stops too ("Timestep too small"), at the same `tj = 468.1193`, at 34.9 ms. It starts
  from another operating point (`tj = 44.6`, which does not balance the 2.37 W that go in), so the two
  trajectories were not compared point by point.
- Cause: the thermal balance depends on `rthca`. A balance exists at `rthca` 2, 5 and 8, and none at 12 or
  100: there the circuit runs away, up to where the body diode's built-in potential crosses zero (computed:
  741.27 K), a law both simulators share.
- Proposal, for the owner: refuse by name a temperature past the range of the model. Not made: the range is a
  language and library choice.

## Rows that print with the same time at a corner

- Case: a `piecewise_linear` source with two corners 1 ps apart (at 1 us), transient with no print step, one
  shot or continued from the repl. The CSV and the printed table hold two rows of `1.000000e-6`.
- Cause: they are two instants, 0.1 ps apart (the raw file in ASCII gives `1e-06` and `1.0000001e-06`, times
  strictly increasing); the table prints a time with 7 significant digits. With corners far apart, or with a
  print step, no pair was seen.
- Proposal, for the owner: print the time of a row with the digits that tell it from the row before. Not made:
  it changes what every host prints, the Book and its pinned outputs.
- If the owner's case shows two rows with equal times in the raw file, it is another defect and this entry
  does not cover it.

## Potentiometer above half of its track: not reproduced

- Volterine's `catalog/library/potentiometer.msl`, with a load and a squared law over its output: operating
  points at positions 0, 0.25, 0.5, 0.51, 0.75 and 1 agree with the hand computation, and so do positions
  changed during a continued transient in the repl. Needs the owner's case.

## Python `on_point`: not reproduced

- A sweep with `jobs` 1 and 4: points in order, on the calling thread; an exception is raised after the point
  that raised it and no further point is delivered; a cancel raises `CancelledError`. With `jobs > 1` the
  points that had finished when the token was cancelled still arrive, as `BatchOptions::cancel` says for the
  Rust host. Needs the owner's case.
