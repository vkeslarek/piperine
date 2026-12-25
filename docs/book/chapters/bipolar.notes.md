# Chapter 23, `bipolar`: notes for the tests

Source: the old chapter 28 (`content.html`, id `bipolar`). The Gummel-Poon third is kept and gains the pencil
predictions; VBIC, HICUM and self-heating are rewritten to its shape. Program: `/var/tmp/round4-check/piperine-r5`
(2e9c801a9); the hosts of the kit (8180cdbc0); ngspice 47 on `PATH`. The eight old listings were handed over by the
writer of chapters 19 to 22 with `Some(…)` removed (`dc: 0.7`, `rcx: 10.0`, `favl: 18.96`), one spelling through the Part.

## Files (each has a `<!-- cli-file: … -->` comment)
`gp_first.msl` (top `First`), `gp_card.msl` (`Curves`), `gp_stage.msl` (`Stage`, new), `gp_switch.msl` (`Switch`),
`vbic_bias.msl` (`VbicBias`), `vbic_card.msl` (tops `CommonEmitter`, `Saturation`; every command names one),
`hicum_bias.msl` (`HicumBias`), `hicum_card.msl` (`TransitFrequency`), `heating.msl` (`Heating`). The deck `stage.cir`
is a plain `<pre data-lang="text">` before its `data-ngspice-output` block.

## Blocks and what a test asserts
Every `data-cli-output` block is the program's output, digit for digit. Hand values the text states:
- `gp_first` op: `simple.ic` 8.204764e-4 against 1e-14 · exp(0.65 / 0.0258649) = 0.8205 mA; `simple.ib` = ic / 200;
  `real.ic` 8.776843e-4 (Early +8.7 %, knee −1.6 %); `real.go` 1.614875e-5 = ic / (50 + 4.35).
- `gp_first` dc sweep of `vb.dc` 0.5 to 0.74 in 0.06 (new): each row of `simple.ic` is 10.173 times the row above
  (exp(0.06 / 0.0258649)); `real.ic` in the last row is 2.086617e-2.
- `gp_card` dc sweep (old block, same digits): gains 180 and 168 at 2 V; the Early voltage from the rows at 2 V and
  10 V of `q1.ic`: slope 0.2384 mA/V, intercept −73.3 V, `vaf` 74.03 less the base voltage.
- `gp_stage` op and ac (new): `c` 6.104826e0, `q1.ic` 1.254292e-3, `q1.gm` 4.828082e-2, `q1.go` 1.578051e-5,
  `q1.gpi` 2.720744e-4, `q1.cmu` 3.550032e-12; gain 2.106753e2 at 1 kHz = 92.8 % of gm · 4.7 kΩ (226.9);
  gm · (4.7 kΩ ∥ 1/go) = 211.3; 1.190608e2 at 10 MHz.
- `stage.cir` in ngspice: `v(c)` 6.104826e+00, `@q1[ic]` 1.254292e-03, `@q1[gm]` 4.828082e-02: the same seven digits.
- `gp_switch` transient, 100 ns rows (old block, same digits, old figure), and a second run `--stop 1e-6 --from 800e-9
  --print-step 20e-9 --print c --print q1.ic` (new): the collector is 3.819680e-1 at 900 ns and 2.495050e0 at 920 ns,
  so the storage time is about 300 ns. Hand value: tau = aF (tf + aR tr) / (1 − aF aR) = 281 ns; times
  ln((4.18 + 0.77) / (0.70 + 0.77)) = 1.21: 340 ns. A test should hold the time at which `c` passes 1 V between
  900 ns and 920 ns, not the pencil's figure. These rows depend on the solver's steps: re-pin with the solver.
- `gp_first` with `--param real.vce_max=3`: the record `log severity=Warning msg="|Vce| has exceeded Vce_max"
  value=5.000000e0 maximum=3.000000e0` and an unchanged `real.ic`.
- `vbic_bias` op: `ic` 5.670022e-5, `ib` 5.670010e-7, `beta` 1.000002e2, `gm` 2.192163e-3 (hand: 56.70 µA, 100, ic / vt).
- `vbic_card --top CommonEmitter` op and ac: `c` 4.652459e0, `q1.gm` 1.109555e-2, gain 1.099918e1 at 1 kHz (99.1 % of
  gm · 1 kΩ), 1.081776e1 at 100 MHz, 5.249324e0 at 1 GHz.
- `vbic_card --top Saturation` op: `active.is_` 2.996935e-12, `deep.is_` 6.574039e-5, `deep.ib` 7.203906e-5.
- `hicum_bias` op: `ic_` 5.663197e-5, `ib` 5.670335e-7, `betadc` 9.987412e1.
- Host box `ft` (`data-host-run="ft"`, Python and Rust, output `data-host-output="ft"`): run in the folder of
  `hicum_card.msl` with `/var/tmp/book-kit/run-python.sh ft.py` and `run-rust.sh ft.rs`; both printed the same ten
  lines, ending `peak of q1.ft: 301.6 GHz at 34.1 mA, vbe 0.9625 V`. The figure `fig-bipolar-ft` is drawn from the
  same sweep by a script (29 rows; gmi / (2π · (cpii + cpix + cmui + cmux)) peaks at 377.5 GHz in the same row).
- `heating` op: `junction` 3.557232e0 = `warm.p` 3.557232e-4 · 10 000; `cool.ic` 5.670022e-5, `warm.ic` 7.104518e-5;
  `inside.dtsh` 3.647160e0 = `inside.p` · 10 000; `inside.ic_` 7.294321e-5.

## Mistakes table (each row was run)
- `Bjt(c, b, gnd)`: E0312, "`Bjt` has 4 port(s), found 3 connection(s)".
- `beta: 200.0` in a `Bjt` block: E0320, "no param `beta` in `Bjt`".
- `piperine run vbic_card.msl` with no `--top`: P0011.
- `--param r2.r=3.3k`: E0802, "`Switch.r2.r` refuses the value `3.3k`: it is not a number".
- `--print q1.is` on a `Bjt` prints the param (1.434000e-14 on `gp_card`); `q1.analog.is` is the substrate current
  (9.110515e-14 with `--param vc.dc=0.1`). On `Hicum2`, `q1.is` is the substrate current (−2.000000e-12 on `hicum_bias`).
- `--print q1.ic` on a `Hicum2` prints `[None, None, None]`.
All four codes are already rows of the table of chapter 39.

## Try it (answers from runs)
- `gp_stage` with `--param r1.r=9400`: `c` 9.711522e-1, `q1.ic` 1.173282e-3, `q1.gm` 4.516149e-2, gain at 1 kHz
  3.686726e2 (gm · 9.4 kΩ = 424.5; gm / go = 2862).
- `gp_switch` with `--param r2.r=3300`, `--stop 1.2e-6 --print-step 20e-9 --print c`: 4.821160e-1 at 700 ns,
  1.768208e0 at 720 ns, 6.318136e0 at 780 ns. Without the param the collector passes 6 V between 940 ns and 960 ns.

## Dropped from the old chapter, with the reason
- The long name lists of "The parameters, explained" (VBIC 28 temperature names in one sentence, HICUM 23): the review
  asks for the groups a designer tunes; the lists are in appendix A.
- The equations of `qb`, the avalanche factor and the flicker noise of VBIC: reference, not use.
- The paragraph that repeats what a card and an `alias` are: chapter 19 has it.
- The bullet "`ft` is not the transit frequency": no longer true. `hicum2.msl` reports
  gmi / (2π (C + (rcx_t + re_t + (re_t + rb) / betaac) · gmi · (cmui + cmux))), and the page now shows both figures.
- The paragraph on the thirteen named noise sources: one row of the table of differences keeps the fact a user meets.
- No storage time of `Vbic` is printed (the coordinator: its `storage_time` cell differs from ngspice with the step).
- Nothing says how long a run takes.

## What disagreed with the program or the spec
1. **`vbic_operating_region` says "device is in saturation" for a transistor in the forward region** (vbe 0.7 V,
   collector junction reverse-biased by 1.3 V): `vbic.msl` 1595-1603 compares the magnitudes of both junction
   voltages with `vbefwd`. The record is printed by every `Vbic` run, so the page shows it and has one paragraph
   ("The line above the table is a record…") that says what it compares. **That paragraph goes when the record is
   repaired**, and every `Vbic` output block loses or changes its second line.
2. **`q1.is` of a `Bjt` is the param**, and the substrate current is reached as `q1.analog.is`; the old table said
   `is` was the substrate current. The page states the path as it is. If the model gains a reported `is_`, as `Vbic`
   has, the sentence after the table and one row of the mistakes table change.
3. **`q1.ic` of a `Hicum2`** prints the initial-condition param as `[None, None, None]` with no diagnostic.
4. `--param` takes plain numbers only (`3.3k` is E0802); the page says so in the mistakes table.
5. The row "`Bjt`, `Vbic`: the transient of a card with `qco` above zero" of the table of differences follows
   `matrix.toml` (the deviation recorded as ngspice's). Read it again when the `Vbic` storage-time repair lands.

## Counts
"173 pairs of circuits: 63, 54, 56" are the decks of `crates/piperine-parity/tests/spice/bipolar/` (characteristics 29,
charges 12, currents 22; vbic 54; hicum2 56), counted by the writer of chapter 19, which counts decks too.

## Not done
- No test written or run (no cargo in this lane): `book::spice_bipolar` and `book::spice_gummel_poon` need the new
  blocks above and the `ft` host box.
- The safe-operating-area records of `Vbic` and `Hicum2` (`vbic_collector_emitter_over_voltage` and kin) are not shown
  by a run; only the `Bjt` record is.
- A pnp is described in one sentence and not run on the page (a probe gave the npn's currents with the sign turned:
  −8.204764e-4 and −4.102377e-6).
