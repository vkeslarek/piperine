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

## Verdict on T1 to T4: PASS (an independent verifier, 2026-12-29)

**The normal mode (LF-F6).** The diff of the analog solver and of the owner read line by line: with a floor of 0 every
changed expression gives the old bits (a `max(0.0)` on a positive step, a cap left as it was, the worst ratio with the
same rule for a NaN). Tables and records of the command built at `d8277cd01` and at `4fb7a12c2` compared by bytes on 35
designs, all equal: four bucks, a ring, an amplifier, a rectifier, a tank, a lossless and a lossy line, delays, `slew`
and `transition`, a latch-up, crossings under a `bound_step`, pure logic, two MCU firmwares, the twins, two `pss`, `ac`,
noise and `dc`. Four transients resumed twice in the shell print the same rows.

**Hostile use.** No panic, no crawl, no value that is not finite in a table. A step longer than the delay of a line reads
the present value and stays bounded; a step of 200 ns on a carrier of 1 MHz finds the 42 crossings the normal run finds,
within `ttol` or `etol`; a latch holds; a value that grows without bound ends in the `E0508` of the normal run and a
partial that is infinite in its `E0507`. A comb of 300 rad/V on which Newton fails all the time takes about one failed
attempt an accepted step (257 to 573 steps, 1.2 to 1.6 s, against 18 492 steps and 8.1 s). A zero, negative, NaN,
infinite or too long fast step, `gradients`, `pss`, `ac` and `op` are refused with `P0010`.

**Repaired.** `stop = 100e-9` with `fast_step = 1e-9`, a hundredth of the stop as a person writes it, was refused: the
division leaves the largest step an ulp under it. Two steps within half a tick are now one.

**The choices.** `min(error, 1)` for the controller, the floor on the fraction after a jump, `fast = false` beside a
`fast_step` refused and the counts in `SolverStats::fast` are right as built.

**Honesty.** `worst_error` claims nothing: 107 on the honest buck, 94 on an honest exponential, 45 on a tank
at five steps a period, whose amplitude falls. One general figure tells what the runs lost to a commanded pulse, and is not built: the **excursions**, the times a
node goes from a value to another and back within one fast step, by more than a twentieth of the range it has covered.
It reads only the landed points of the last fast step, so it costs a few solutions kept, and only after a step shorter
than the fast one. An edge goes and stays, so it does not count. Taken from the tables of twelve fast runs: three bucks
with a pulse shorter than the step give 40, 100 and 9; the same three at an honest duty, and the ring, the
exponential, the rectifier, the slopes and the latch give 0. It is one-sided: it says that a pulse was shorter than
the step, and a 0 does not say the run is right (a tank at four steps a period gives 0 and loses its amplitude).

**The tests.** `fast_mode` is now a module of the target `analyses`, six tests in place of ten: the pins are held by every
normal run the others make, and the report is read on the buck that is run anyway.

**Found, not of this feature.** The normal mode of `main` damps a small delay oscillator to nothing without a word: a node
of 1 nF and 1 kohm fed back through `tanh` and a `delay` of 1 us. At the default largest step of a stop of 400 us (4 us) it
ends at 2e-46 V; with a `max_step` of 50 ns it holds an oscillation of volts. The step control is frozen, so nothing was changed.

## Verdict on T5, T6, T7 and the pulses: PASS after repairs (an independent verifier, 2026-12-29, over `b23f3996b`)

**The count.** The rule was run on 14 circuits. It is one-sided, as `spec.md` and `amendments.md` say.

| Circuit | Pulses |
| --- | --- |
| Buck with on-times of 100 ns and 30 ns at a fast step of 2 us | 79 each: two devices' nodes a period; the first is an inner node, `Top.d1.ai` |
| A clock of 100 MHz on an analog edge, fast steps of 20 ns, 200 ns, 2 us | 904, 100, 100 |
| Honest: buck, ring, tank at 50 steps a period, watched tank, exponential, slow slope with its corners, digital edges of 7 us | 0 |
| Tank at 5 steps a period (the blind spot, written in `spec.md`, `amendments.md` and the help) | 0 |
| Buck with a snubber; buck with 10 nH in its supply | 1 in 40 periods each: a node ringing down is thrown up again within one step. True, and harmless |

A spike seen at one point only, which the next full step finds gone, is not counted: leaving and coming back then take a
fast step and the landing. A node of 1 pF and 1 kohm at a switching node does it at every edge, on an honest run.

**Repaired.**

- The shell said nothing after a fast run: neither the closing lines nor the warning.
- `piperine test` gave its verdict on a run with lost pulses with no warning; a sweep, a Monte Carlo run and a search neither.
  A batch now warns once: how many points, and what the first says. The verdict lines of a batch and of a `fatal` did not say `fast`.
- The table of a sweep had no `fast_step`.
- `--fast-step` over a table's `fast = false`, and Python's `fast=False` over a table's `fast_step`, were refused with no way
  round in Python, which has one keyword for the two. The one given now replaces the other. Both written in one place are still refused.
- Python warned at every `run_until`, each time with another count: now once a session.
- The count looked back over every point of the last fast step for every node at every step: with a clock much faster than the
  step, a third of a run. It now looks only at a node that has moved by more than the threshold. Same counts.

**Judged.** `P0010` names the key for `op`, `ac`, 0, NaN and `fast = false` beside `fast_step`, in the table (with a frame) and as
flags. A run suspended three times has the rows, the untested steps and the pulses of one never suspended. An interrupt of a
fast run gives its rows, its closing lines, its warning and 130; the shell goes on with `continue`.
Normal mode: table, records and output of ten designs equal by bytes to a binary with no fast mode.

**Left.** The candidates of a yield optimization are many runs and carry no report, so that search does not warn. The times of
the texts are bare numbers (`first at 4.990100e-5`) until `Seconds` is there at the join.

**Run.** The guards, whole; `fast_mode`; the api's tests named fast, batch, sweep, overrides, live rows or suspended (lib, `analyses`,
`host`); the command's named fast, repl, batch or test; seven files of the Python suite, all but the one test that asks for a
wheel installed outside the tree. That suite was red as it came: thirteen members had no row in `api_cases.tsv`. No whole suite.
