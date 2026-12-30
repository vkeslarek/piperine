# Open cases of lane M (M5)

## VDMOS self-heating: ends in E0507 (not a Piperine defect)

- Case: `/var/tmp/spec-closure/vdmos-hot/hot.msl`. The transient heats without a bound and stops at
  `tj = 468.1193 C`, `t = 44.29 ms`, with `E0507` (NaN in `d4.rate`, `std/spice/mosfet/vdmos.msl`).
- ngspice-47 on the twin stops too ("Timestep too small"), its last `tj = 468.1193` at 34.9 ms. It starts
  from another operating point (`tj = 44.6`, which does not balance the 2.37 W that go in), so the two
  trajectories were not compared point by point.
- Cause: thermal runaway of the circuit (the power times `rthca` is above the rise at every temperature the
  device reaches). It ends where the body diode's built-in potential crosses zero (computed: 741.27 K),
  a law both simulators share. The energy balance by hand agrees with Piperine in the cases that settle.
- Proposal, for the owner: refuse by name a temperature past the range of the model, in place of the NaN of
  an inner term. Not made: the range is a language and library choice.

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
