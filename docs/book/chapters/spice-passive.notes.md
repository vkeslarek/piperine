# spice-passive (chapter 20, "Passive elements"): notes for the tests

Base: `content.html` lines 14292-14550 (old chapter 25). A touch. Runs with `/var/tmp/round4-check/piperine-r5`,
2026-12-25, in `/var/tmp/book-part3-runs/passive`.

## Kept as they were (tests stay)
- `resistors.msl`, `capacitors.msl`, `inductors.msl`, `transformer.msl`, their five commands and outputs (replayed: the
  same to the last digit), the `Rpoly` fragment, the transformer's figure. Each listing now has a `cli-file` line.

## New blocks
- **`divider.msl`** ("Use case: a divider's noise, and a part over its rating").
  `piperine run divider.msl --analysis op --print mid --print top.power`: the record
  `@0.000000e0 Divider.top resistor_over_voltage voltage=5.000000e0 limit=4.000000e0`, `mid` `5.000000e0`, `top.power`
  `2.500000e-3`. `piperine run divider.msl --analysis noise --output mid --from 1e3 --to 1e5 --per-decade 1`: the same
  record, three rows of `9.103864e-9`, `onoise_total  2.864464e-6`. Hand values on the page: √(4·k·300.15 K·5 kΩ) =
  9.104 nV/√Hz; total = density · √(99 kHz).
- **`saturating.msl`** ("Use case: a core that saturates"): a module of the reader's (`flux(phi) +> l * isat *
  (i(p, n) / isat).tanh()`), beside the library's `Inductor`. Command and the eleven rows as printed. Assert the rows at
  40, 60 and 80 µs of `r2.i` (`3.992462e0`, `1.911716e1`, `2.400000e1`). Claim: `i(core)` prints the same current
  (checked: `--print 'i(core)'` gives `3.990342e0` at 40 µs; the last digits differ because the step sequence does).
- **`flyback.msl`** ("Use case: a flyback, and what its leakage costs"). Two runs of about 40 s each:
  `--stop 2e-3 --print-step 0.5e-3 --print vout` ends at `5.192292e0`; with `--param k1.k=0.98` at `5.083593e0`.
  Hand values: 11.52 µJ per period, 1.152 W, V·(V + 0.36)/25 Ω → 5.19 V; with 4 % less, 5.08 V. These two numbers
  will move in the last digits with the solver: re-pin.
- **Claim "compared with ngspice in 55 cases":** the `[[cell]]` counts of `passive/resistor` (22), `capacitor` (13),
  `inductor` (20).

## Changed text
- Goal box (three clauses), an opening paragraph that links to Part 1, a question at the head of each device.
- The one sentence on the flyback became the use case; its measuring advice (`k = √(1 − l_leak / l)`) closes it.
- References by id: the variable capacitor points to `analog`, the diode's capacitance to `spice-diode`.
- New "Common mistakes": `ic` in an operating point (`piperine run capacitors.msl --analysis op --print a` prints
  `0.000000e0`); `MutualInductor(l1, l2)` is E0333; `bv_max` is not a clamp.

## Try it answers
- `piperine run resistors.msl --analysis op --print copper.i --temp -40`: `1.353730e2`.
- `piperine run saturating.msl --analysis transient --stop 100e-6 --print-step 10e-6 --print 'i(l1)' --print r2.i
  --param core.isat=2`: the row at 30 µs already reads `2.400000e1` for `r2.i` (the page quotes the row at 60 µs).

## Not done
- **The host box.** Its question: the hottest board on which the copper shunt still reads within 10 % (a loop over
  `temp`). Waits for the kit.
