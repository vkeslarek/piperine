# Release 0.5.2: verification

Judged on 2027-01-02 by an agent that wrote none of it. Nothing was repaired and no tolerance or assertion was touched. Trials ran on the
released binaries of v0.5.0 and v0.5.1 and on a release build of the branch. "v0.5.1" below is always the released binary.

**1dce25b49: PASS.**

Sections 1 to 9 were judged on d46006087 and 2484c1f5f; no commit after them touches what they judge, except the law of `Vdmos`, judged in
section 10 on the file of e6b49ae33 (`vdmos.msl`, md5 b4abe29e), and the Python package (section 8). The full gate is the author's and is not part of this verdict.

## 1. Gradients after an edge (4091d63d1): PASS

A refusal became a number here, so each new number was held to something.

- Bench: a BSIM4 inverter whose output starts a 1 V (and a 2 V) step into an RC, 14 to 32 levels, both edges, default step and 0.1 ns,
  undisturbed and with: a kick of 1 nV to 0.1 mV in the watched expression, 1 and 50 uA pulled from the watched node, a second crossing
  0.1 uV, 0.1 mV and 0.5 V on, an edge ten times faster, no load, the output read through a `delay`.
- Every number that v0.5.1 gave is the same, character for character. About 80 that were `E0808` are numbers now.
- What follows the edge is an RC: its derivative is `-A exp(-(T - t) / tau) / tau` times that of the edge, which this commit does not
  touch. The 63 new numbers of that kind agree within 0.054 %.
- Central finite differences at `reltol` 1e-6, 5 ps steps and `ttol` 1 fs: 0.02 to 0.8 % without the delay. Each difference over 1 % was
  followed up: an unsettled finite difference, or the error of the edge itself (section 9, 1).
- Linear circuits, `Mos1`, `delay`, two crossings, an event that moves its own node, a ramp near its corner: about 2 300 numbers, none
  changed. A level touched or missed by up to 1e-5 of it stays `E0807` or `E0808`.

## 2. The warning of `Vdmos` (05559248a): PASS

The numbers of this section are those before the repair of section 10.

- It fires once an instance on every wrong point and on no right one: 15 of 15 (12 V high side with a resistive load), 15 of 15 and 13 of
  13 (current load, P and N channel), 5 of 5 (12 to 40 V, `lambda` 0.03 and 0.0174), 329 of 329 (the four cells over 1 200 points).
- It is silent on the 41 twins of `Vdmos` and on a synchronous buck with a supply ramp and dead time, whose body diode conducts at
  -0.92 V, with `lambda` from 0.01 to 0.5.
- Results are the bits of v0.5.1 on all of those grids: the model itself did not move.
- **What GAPS said was not true** (corrected in 37b450df3). The probe named there (12 A, 4.4 V, steps of 1.933 V) gives the right -0.15 V on v0.5.0 and v0.5.1. The
  false solution is reached by other numbers, the same on both versions, and by an ordinary circuit: 12 V supply, P-channel high side,
  0.3 ohm, gate 6 V under the supply, `lambda` 0.05 puts the output at 21.47 V, where ngspice says 11.50 V. ngspice is right on all 15
  resistive points. At `lambda` 0.03, 12 V, 0.2 ohm and 9 V of gate: 26.40 V. At 0.0174: none of 684 points.
- Transients: a supply ramp and a switch that starts off never end there (40 loads, supplies and `lambda`s each, two gate drives). One whose
  gate is on at time 0 starts there, from its operating point.

## 3. Yield

PASS at 2484c1f5f. At 91a182670 it failed: a design whose checks exist in some draws or points only was refused, `best:` gave no count, and
targets alone still said 100 %.

| Batch | Says now |
|---|---|
| `require` under an `if`, in a child, a generic child, a function, in `settle`; `fatal`; `finish(failed:)`; `Stable` alone | the yield of v0.5.1 |
| a check only in some structural draws | 57.5 %, as v0.5.1, 23 of 40 reached none |
| a run that stops before its check, `op` of a check on a timer | the yield, with the count, and a warning |
| `target`, `cover` or a plain `finish` alone, no `constraints` | `yield: none, nothing was judged`; `test` fails with that sentence |
| `target` with `constraints` | the yield |
| sweep, and a Monte Carlo run a point, where one point has no check | each point its own yield or none; `test`: `1 of 2 points had nothing to judge` |
| yield search of targets alone, or whose first candidate has nothing to judge | refused, `P0010` |
| yield search whose later candidate has nothing to judge | that one is `failed`, the search goes on |

One and eight jobs gave the same bytes (at 91a182670). The `best:` line says `no check was reached in 2 of them`, where "them" names nothing:
reworded in 37b450df3.

## 4. `rel` around 0

PASS at 2484c1f5f. At 91a182670 one instance at 0 refused `P::x` whole, and a yield search died at a candidate at 0.

- All the params an entry reaches at 0: refused, `P0010`, with what to write. Some at 0: the run goes on, with one warning that names them.
- A search that reaches 0 ends as in v0.5.1 (yield 1, 57 candidates), with the same warning.
- A swept Monte Carlo point at 0 is refused alone; the others run.
- A param whose default is another param, an `Option`, a negative one, a uniform `rel`, 1e-300: right. `rel = 0`, `sigma`, `lo`/`hi`: untouched.

## 5. Gradient search: PASS

| Start | Says |
|---|---|
| on a least, on a true smooth optimum, on a bound with no slope | `flat (the objective has no slope at the start)` |
| on a bound with a slope, held by a constraint, two objectives crossing under `worst` | `converged` |
| no slope along one of two params, which matters | moves, finds the optimum, `converged` |
| a param that reaches nothing | `E0809`, as before |
| level objective, constraint missed | mends the constraint, goes on, `converged` |
| 1e-9 beside a least | leaves it, `converged` at the bound |
| flat later: a shelf, an inflexion | `converged` at the shelf; known limit, as decided |

Apart from the word `flat`, each end and each candidate is that of v0.5.1.

## 6. Fourier on `pss`

PASS at 2484c1f5f. Before, two and three times the orbit's frequency read a cut signal (76.6 and 74.9 % on `pss_rc`), in v0.5.1 too.

- At the orbit's frequency: the rows of v0.5.1, the same characters; THD 14.0 %.
- At 2, 3 and 4 times it: row `k` is row `2k`, `3k`, `4k` of the orbit (within 4e-7 V beside 0.34 V), and the warning names 250 kHz and its amplitude.
- An orbit of two drive periods: 14.0 % at the drive, no false warning; at half the drive every component is counted, no warning; at three
  times the orbit's frequency it warns.
- No multiple: refused, and the refusal states 250000 Hz. 250.2 kHz is taken as 250 kHz, within `reltol`.

## 7. The small ones

PASS.

- A param twice in `gradients` or in `wrt`, short or by path: refused by name, `P0010`.
- `info` of a BSIM4 inverter: the same 3 923 lines, the longest 327 characters for 4 462. An ordinary design: the same table.
- A cancelled `op`, then a reset and a run: the lane's test passes here (5 of 5 cancel tests); not tried otherwise.

## 8. Nothing else moved: PASS

The 26 end-to-end twins (`op`, `dc`, `ac`, transient, `noise`, `pz`, `tf`, `sens`, `sp`, `pss`) give the same CSV and the same records as
v0.5.1, byte for byte; so do the 2 332 operating points of the `Vdmos` grids.

The held node (a4525402f): the text is what ngspice does. With `.ic` and no `uic` its row 0 has 0 A in the capacitor and 1 mA in the
resistor, and both 1 mA from row 1.

`piperine-conformance` once: 152 of 152, with its ledger (67 of 67); it was red by three reworded rules at d46006087. The repository guards: green.
Python, from an installed wheel of 1dce25b49, with pandas and polars: 246 of 246. At 2484c1f5f six were red: two waited for the old
sentences, four found the tables of the surface without the new fields. No test was lost or weakened in their repair, one was added. Without
pandas or polars pytest skips `test_dataframes.py` whole: 241 passed, 1 skipped.

## 9. Seen, not new

1. The derivative of an edge read through a `delay` is off by up to 9 % at default tolerances, in v0.5.1 too (level 0.2 V: -1.187e-9 s/V for
   -1.094e-9), with nothing said. At `reltol` 1e-5 and 10 ps steps it is within 1 %.
2. `piperine test` passes a Monte Carlo whose `constraints` every draw misses, beside `yield: 0 %`.
3. A yield search over a param that decides the structure builds a design a draw: 32 candidates of 10 draws take minutes, in v0.5.1 too.

## 10. The repaired law of `Vdmos` (e6b49ae33): PASS

Each operating point was compared with ngspice's own for the same circuit; "wrong" is more than 0.1 % + 2 mV away.

| Grid | Points | Wrong before | Wrong now | Largest move of a right one |
|---|---|---|---|---|
| P high side, resistive load, 12 V | 364 | 15 | 0 | 0.5 uV |
| P high side, current load, 12 V | 520 | 15 | 0 | 0.3 uV |
| N low side, current load | 520 | 13 | 0 | 0.1 uV |
| P high side, 12 to 40 V, `lambda` 0.0174 and 0.03, both loads | 1 368 | 5 | 0 | 9.3 uV |
| the four cells | 4 800 | 329 | 0 | 0.1 uV |
| N and P pulled to either side of zero through 0.01 to 1 ohm | 3 856 | 2 | 0 | 0.6 uV |
| **All** | **11 428** | **379** | **0** | |

- No warning is left on them. The 16 circuits of the last grid that end in `E0505` (-60 and -40 V through 10 mohm, thousands of amperes)
  are the same 16 as before.
- Transients, 240 runs: the 13 with the gate on at time 0 that started on the false solution start right. Of the others one differs by
  73 mV on a moving edge (24 V, 0.3 ohm, `lambda` 0.2), the rest by less than 50 mV. A synchronous buck over 100 us: within 17 uV.
- The 41 twins run without a warning: 19 the same bits, 22 within 2e-8. A 2 ms switching run takes no longer than before.
- `VdmosSelfHeating`, 528 circuits of one N and one P at constant current, `rthjc` 0.5, `rthca` 1:

| | v0.5.1 | now |
|---|---|---|
| ends on the false solution | 160 | 2, both with the warning |
| of those, was right before | | 1: 12 A, gate 4.4 V, `lambda` 0.2, -3.194 V for 0.2421 V |
| false before, an error now | | 13, near thermal runaway (gate 3.6 or 4 V, 10 to 20 A) |
| an error before, an answer now | | 6: 5 right, 1 the other of the two false ones |

  ngspice ends on the false solution at 2 A, gate 9 V, `lambda` 0.1 (-5.112 V), where this gives the right 0.0206 V. At 12 A, gate 4 V,
  `lambda` 0.02 the two differ (0.498 V, ngspice 0.446 V), in v0.5.1 too. `CHANGELOG.md` and V49 say that the rare case is left.
