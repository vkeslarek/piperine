# spice-lines (chapter 28, "Transmission lines"): notes for the tests

Base: `content.html` lines 17965-18345 (old chapter 33). A keep, with the review's additions (a coupled-lines use
case, the 2 m run on the page, the remedy run, "Reading it back") and the coordinator's: the S parameters taught on
a line. Runs made with `/var/tmp/round4-check/piperine-r5`, 2026-12-25, in `/var/tmp/bk3c/ch28`; the page is built by
`/var/tmp/bk3c/ch28/build.py`. Every output block is the whole output of its command (`data-cli-output`).

## Kept as they were (tests stay)
- `reflection.msl`, `cable.msl`, `rcline.msl`: texts, commands and outputs unchanged, replayed to the last digit.
- `trace.msl`: text and command unchanged; **two cells of the output moved**: row 1 ns, `a` 1.006622e0 -> 1.006621e0
  and `b` -2.533164e-12 -> -2.533163e-12; row 2.5 ns, `b` 9.358749e-1 -> 9.413830e-1 (a row on the edge). The page
  has the new output.
- The three figures, as they were. The cable figure still shows 20 m and 2 m.

## New blocks
| File | Command | Assert |
| --- | --- | --- |
| `section.msl` (a 75 ohm, 2.5 ns lossless line between nodes `a`, `b`) | `piperine run section.msl --analysis sp --ports a,b --from 50e6 --to 200e6 --points 4` | row 1e8: `mag(S11)` 3.846154e-1 (pencil (112.5-50)/(162.5)), `mag(S21)` 9.230769e-1, phase -90; row 2e8: S11 5.1e-17, S21 1 at -180 |
| `cable.msl` with `--param cable.len=2.0` | `... --stop 300e-9 --from 100e-9 --print-step 10e-9 --print motor --param cable.len=2.0` | highest row 6.078122e2 at 170 ns; next peak 5.843281e2 at 250 ns |
| `terminated.msl` (`cable.msl`, module `Terminated`, plus `signal mid`, `rt` 50 ohm, `ct` 10n; the page shows the three added lines) | `piperine run terminated.msl --analysis transient --stop 1e-6 --print-step 50e-9 --print near --print motor` | rows 300 to 400 ns: 4.030433e2, 4.200717e2, 4.361508e2; highest row 5.037706e2 |
| `crosstalk.msl` (`CoupledTransmissionLines::<2>`, l 300n/60n, c 120p/-12p, 0.2 m, 50 ohm at the four ends) | `piperine run crosstalk.msl --analysis transient --stop 4e-9 --print-step 0.25e-9 --print b1 --print a2 --print b2` | `a2` 7.562121e-2 from 0.75 ns to 2.5 ns (pencil 57.74/107.74 - 42.64/92.64 = 0.0756); `b2` -2.872260e-1 in the row of 1.75 ns; `b1` 9.942668e-1 |
| Try it 1 | reflection run with `--stop 12e-9 --print-step 2e-9 --print far --param load.r=150` | 6.250000e0 from 8 ns |
| Try it 2 | section run with `--z0 75 --from 100e6 --to 100e6 --points 1` | `mag(S11)` 5.551115e-17, `phase(S21)` -90 |

Claims in words, each from a run: `--print 'i(r1)'` on the reflection run is 8.333333e-2 from 2 ns; a
`LossyTransmissionLine` with `c=0`, `g=1e-3` is refused with `E0802: ... are refused together: where condition
Cable.cable.c is false`; a `SingleLossyTransmissionLine` with `r: 0.0, g: 0.01` is refused with `E0105: a model
panicked under known control in Trace.y1 at tick 0: txl: a line lossy by its conductance alone (R = 0) has no Pade
form of its admittance during setup of TXL`, and with `r: 30.0, g: 0.012` with `... a distortionless lossy line
(G/C = R/L) ...`.

The three card lines (`T1 ...`, `O1 ...` with `.model ... ltra`, `Y1 ...` with `.model ... txl`) are ngspice's
syntax written by hand; **not run through ngspice by me**.

## What disagreed with the old page
1. "the ringing ten times faster" for the 2 m cable: the run swings each 80 ns against about 500 ns, six times; the
   200 pF at the motor sets it. The page says 80 ns and why.
2. "the peak is lower, 614 V in the run behind the figure": on a 10 ns grid the highest row is 608 V; the page gives
   the rows.
3. Limits: "a heavy loss, of more than about 3 nepers along the line ... refused by name". A trace with `r: 1200.0`
   (3.6 nepers) is **not refused** and runs (0.19 V at 6 ns toward a DC value of 0.217 V). The sentence is dropped;
   the two refusals that were seen stay. If the refusal is wanted, it is a finding about the library.
4. `--print 'i(t1)'` on a lossless line prints the current of one of its branches, -8.33e-6 A once the far end stands
   at 8.33 V on 1 Mohm: the far end's, with a sign. The page tells the reader to print the part beside the line.
5. The refusals of the single lossy line carry E0105, "a model panicked under known control": the text reads as a
   crash for what is a refusal of a param set.
6. The parity counts are the `[[cell]]` entries of each `matrix.toml` (14, 26, 18, 12, 16 = 86), from the writer of
   chapters 24 to 27 and counted again here.

## The two new figures
- `fig-spice-line-sparams`: `mag(S11)` and `mag(S21)` from `piperine run section.msl --analysis sp --ports a,b --from
  4e6 --to 400e6 --points 100` (`section_fig.out`).
- `fig-spice-line-crosstalk`: `a2` and `b2` from the crosstalk run with `--print-step 0.02e-9 --print a2 --print b2`
  (`crosstalk_fig.out`); its lowest point is -3.014894e-1 at 1.76 ns, which the text gives as -0.30 V.
- Both are drawn by `/var/tmp/bk3c/ch28/figs.py` in the frame of the other three (same axes, classes and size), and
  were looked at as images.

## Rows the coming changes touch
- `delay` with a `max` becomes `delay_within`: the page names the built-in `delay` once ("What the model is" of the
  lossless line) and shows no call. The library's call is `delay(wave_two, delay_time, None)`, with no maximum.
- Nothing about how long a run takes is on the page. For the record only: the crosstalk run is the longest.

## Not done
No Python or Rust host box in this chapter. The three old figures were not redrawn. The built page was not rendered.

## Error codes named
E0802, E0105.
