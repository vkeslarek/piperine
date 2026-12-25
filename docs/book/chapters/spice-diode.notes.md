# Chapter 22, `spice-diode`: notes for the tests

Source: the old chapter 27 (`content.html`), edited. Program: the CLI of the kit (`/var/tmp/book-kit/piperine`) and
`/var/tmp/round4-check/piperine-r5`; the hosts of the kit.

## Kept as they were (tests stay)
- The listings `forward.msl` (top `Forward`), `zener.msl` (`Regulator`), `junction.msl`, `recovery.msl`, `heating.msl`,
  their commands and their output blocks, and the figures. Each listing now has a `<!-- cli-file: … -->` comment and a
  "Save it as" sentence; the old page named none of the files.
- Replayed: `forward`, `zener`, `junction` and `heating` print the page's digits.
- **`recovery.msl` moved in the seventh digit** of the leakage after recovery: the page has `-1.020000e-9` in the last
  rows of `hard.id` and `soft.id`, the program now prints `-1.020002e-9` (one cell `-1.019999e-9` → `-1.020001e-9`).
  The page is left as it was: re-pin with the solver.

## New blocks
- **Host box `qrr`** (after the recovery run): the charge each diode gives back, the area of the reverse current. Three
  tabs in `<div class="ways">`: the shell command, Python and Rust (`data-host-run="qrr"`), output in
  `data-host-output="qrr"`. Run in the folder that holds `recovery.msl` with `/var/tmp/book-kit/run-python.sh` and
  `run-rust.sh`; both hosts printed:

      hard: peak reverse current 2.088 A, recovered charge 136.9 nC
      soft: peak reverse current 2.044 A, recovered charge 95.1 nC

  Hand values on the page: stored `tt · If` = 200 nC; reverse current times storage time, 2.087 A · 69.3 ns = 145 nC.
  The old text said the recovered charge was "about `tt · If`, 200 nC"; the run does not give that, and the sentence
  is gone.
- **`ringing.msl`** ("Use case: recovery in a loop with inductance"): 20 nH in each branch.
  `piperine run ringing.msl --analysis transient --stop 200e-9 --from 172e-9 --print-step 2e-9 --max-step 0.05e-9
  --print 'a[0]' --print 'a[1]'`: fifteen rows as printed; assert `a[0]` at 176 ns (`-4.825982e1`) and that the snappy
  diode's node rings with a period of about 6 ns while the soft one's does not pass −21 V. Hand value: I·√(L/C) = 45 V.
  These rows depend on `--max-step`: re-pin with the solver.
- **`drawn.msl`** ("A diode drawn on a chip", `GeometricDiode`): `piperine run drawn.msl --analysis op --print bare.cd
  --print wired.cd` prints `2.000000e-13` and `2.069063e-13`. Hand value: the metal over oxide adds 6.9 fF.

## Changed text
- Goal box (three clauses), "Where this goes" (hands over to chapter 23).
- Hand checks added: 11.2 mA at 0.7 V from the card (`rs` drops 6.4 mV, the junction 15.31 · n · Vt); the Zener's
  slope of 2.9 Ω; the junction capacitance 55.17 pF; the storage time 69 ns.
- The self-heating paragraph is two; it names `ThermalR` of chapter 4 and the fall from 0.954 V to 0.927 V.
- The limits no longer say "hundreds of volts".
- **Claim "compared with ngspice in 80 cases":** the decks (pairs `name.cir`/`name.msl`) of `tests/spice/diode/currents`
  (19) and `diodes` (61); the matrices hold 86 `[[cell]]` entries. Chapter 19 says the same number.
- New "Common mistakes": a diode with no `bv` never breaks down; a Zener conducts forward at 0.7 V; the diode's `cd`
  is a capacitance and the MESFET's `cd` (chapter 24) a current; a card's `m` is `mj` here, and `m` is the multiplier.

## Try it answers
- `piperine run zener.msl --analysis op --print load --print d1.id --param r2.r=100`: `load` `2.790698e0`,
  `d1.id` `-2.800698e-12` (the divider holds the node under the Zener voltage, so the diode is off).
- `piperine run forward.msl --analysis op --param v1.dc=0.8 --print room.id --print room.vd`: `5.717653e-2`,
  `7.675237e-1`.

## Findings about the program
- The leakage digits of `recovery.msl` moved (above).
- `GeometricDiode` takes its area as `(w + xw)(l + xw)` and `xom` in ångström; the old text called `xw` "etched" and
  gave no unit. `cj` is not one of its params (`cjo` is).
