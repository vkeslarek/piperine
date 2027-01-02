# analog-optimization: idea

What `spec-closure` left open when its scope was frozen (user, 2026-12-28): one feature, next after `spec-closure`. Nothing here
is designed; each item says what was seen. The rules stand: no special case in the language or the solver, step control stays
as tuned, no tolerance moves, ngspice first.

## The whole run, measured first

Read this before the list: the model's own arithmetic is no longer the largest part. 100 BSIM4 (a transient of 100 ns with
`max_step` 1 ns), one thread on a fast core, quiet machine, 2026-12-28, build d1ef2f3a4: **8.9 s after a set-up of 2.4 s, against
0.06 s for all of ngspice 47**. Two factors:

- 382 250 evaluations of a device against about 63 100 (631 iterations of 100 devices): six times as many.
- About 23 µs for each evaluation with all that surrounds it, against under 1 µs. One `terms` alone was timed at 3.3 µs in a
  circuit of one transistor, so most of it lies elsewhere: 48 % of the samples are in the device library (about 14 µs an
  evaluation, unexplained beside the 3.3), 44 % in the solver (instance evaluation, flow stamps, limits, reads), and no single
  function has more than 5 %.

More threads do not help: 9.0, 11.3, 11.1 and 8.9 s with 1, 2, 4 and 8, the processor time tripled. So a run takes one thread
unless asked. First question of the feature: what the library does in the 14 µs that are not `terms`.

## Speed of the models

1. **HiSIM2**: one evaluation of its terms was measured at about 100 µs against 2.4 µs in ngspice. Cause found
   (design 6c of `spec-closure`'s derivative writer): "only what a root reads" stops at a function call, so a returned struct
   carries every field and derivative; the cure is estimated at 600 to 900 lines and will not reach ngspice alone. BSIM4 SOI
   went from 52 to 59 µs down to 5.5 µs (ngspice 3.6) once nothing unread was computed.
2. **SOI, the least cut of the derivatives**: an estimated 40 % of the block's statements, about 1.5 µs an evaluation. It moves
   last bits and needs a new oracle.
3. **Coupled lines**: still on the dual numbers, far slower than ngspice; eight coupled lines do not build.
4. **An idle `convolve`** costs about 1.5 µs a site and step while its input rests at 0.
5. **Bind**: the shape's view and pins are made once per instance, not once per shape.

## Convergence and accuracy

6. **Floating body** (`pd.msl` of Book chapter 27 with `vg.dc=0.8`): the operating point at 1.9 V and two sweeps end in `E0505`
   where ngspice's source stepping succeeds; an upward sweep leaves its branch before the fold.
7. **Reads between two points**: a straight line leaves the solution by more than the points do; pass through the point solved
   inside the step.
8. **Simplex**: a restart counts as progress on any strictly better candidate, so noise under the tolerance decides whether it
   ends in its budget.
9. **Two near-zero `settled` slopes** against `kd` moved 4 to 6 %: compare with finite differences.
10. **PSS with a BJT** fails; the model seems to keep a time in its state. `jfet2`, HiSIM2 and the lossy line read alike (not
    run). See also `pss-improvements`.

## Diagnosis

11. **Reads that are 0 by definition**: the flow of a branch nobody contributes to, and `ddx` by a pair whose two potentials
    were limited apart. A warning is proposed; the user has not decided.
12. **`CancelToken`** is not read during elaboration or `rustc`.

## Upkeep

13. The `session` test target takes 32 to 39 minutes on two cores, and the test compile cache is bounded at 16 GiB.
14. The Meyer capacitances are written twice for MOS1.
