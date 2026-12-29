# Live and Fast: verification

## T3 measurements (the implementer's; the judgement of the checks is the verifier's)

Taken 2026-12-29 through the host (`Session`), dev profile, on copies of the circuits of `design.md` §7. Steps are
accepted steps.

| Circuit | Stop | Normal | Fast, stop/1000 | Mean of the last quarter, normal / fast | Peak to peak, normal / fast | Peak, normal / fast |
| --- | --- | ---: | ---: | --- | --- | --- |
| User's buck, continuous | 2 ms | 27 367 | 916 | 4.533665 / 4.533670 | 0.433191 / 0.434301 | 7.024539 / 7.024638 |
| User's buck, 100 ohm | 2 ms | 343 079 | 877 | 9.954326 / 9.966436 | 0.133317 / 0.134230 | 10.033303 / 10.039520 |
| README buck | 2 ms | 31 974 | 1 403 | 4.490069 / 4.490516 | 0.036071 / 0.034038 | 6.910716 / 6.898914 |
| MOS1 ring | 20 ns | 6 807 | 1 000 | frequency 1.210741 / 1.206705 GHz | 3.473003 / 3.466096 | 3.406959 / 3.403266 |
| Bipolar amplifier | 2 ms | 332 | 332 | 5.550276 / 5.550276 | 0.456555 / 0.456555 | 5.776538 / 5.776538 |
| Rectifier | 100 ms | 2 004 | 483 | 8.539475 / 8.539306 | 1.268171 / 1.265510 | 9.194110 / 9.194207 |

The step counts are those of the table of `spec.md`, all six rows.

The narrow pulse (the user's buck at a duty of 0.002, on-time 100 ns, a twentieth of the fast step of 2 us): normal
mean 4.075 mV, fast 106.5 mV (`spec.md`: 3.2 mV and 104 mV), 18.6 mV at a step of 0.5 us (16.6 mV). The prototype also
raised every proposal to the fast step, Newton's cuts included, which LF-F5 does not allow.

## `worst_error` on an honest run and on a lying one (design §4)

The largest truncation error accepted untested, as a multiple of the `trtol` bound.

| Circuit and fast step | Honest (duty 0.4) | Narrow pulse (on-time a twentieth of the step) |
| --- | ---: | ---: |
| User's buck, 2 us | 55.1 (mean right to 0.0001 %) | 164.7 (mean 26 times the true one) |
| Buck of `fast_mode`, 500 ns | 107.4 (mean right to 0.01 %) | 124.4 (mean 7.7 times the true one) |
| README buck, 2 us | 243.6 (mean right to 0.01 %) | not taken |

**`worst_error` does not separate the two.** The honest README buck has a larger figure than either lying run, and on the
buck of `fast_mode` the honest and lying figures differ by 16 %. A step that lands on an edge has a large error whether
or not the pulse behind it is lost. The closing line of design §4 must give the figure as a count of what was not
checked and claim nothing from its size. `raised_bounds` does not separate them either: it is 0 on every buck.

## Where the built rule is narrower than the words

- `raised_bounds` counts accepted steps taken under a `bound_step` shorter than the fast step. A driver that bounds the
  step only while its `transition` moves (the buck of `fast_mode`, the user's library) raises none: a fast run lands on
  the start and the end of the ramp and never accepts a point inside it.
