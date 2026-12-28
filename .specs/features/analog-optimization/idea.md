# analog-optimization: idea

What `spec-closure` left open when its scope was frozen (user, 2026-12-28): one feature, at the end of the queue. Nothing here
is designed; each item says what was seen. The rules stand: no special case in the language or the solver, step control stays
as tuned, no tolerance moves, ngspice first.

## Speed of the models

1. **HiSIM2**: one evaluation of its terms was measured at about 100 µs against 2.4 µs in ngspice. To check first: whether
   "only what a root reads" stops at a function call, so that a returned struct carries every field and derivative. BSIM4 SOI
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
