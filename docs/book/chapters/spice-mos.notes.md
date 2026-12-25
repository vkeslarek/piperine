# spice-mos (chapter 25, "MOSFETs: the classic levels and the power MOSFET"): notes for the tests

Base: `content.html` lines 16313-16977 (old chapter 30). A keep, with the two additions the review asked for and the
bridge chapter 19 promised. Runs made with `/var/tmp/round4-check/piperine-r5`, 2026-12-25, in
`/var/tmp/book-part3-runs/mos`.

## Kept as they were (tests stay)
- `mos1.msl` (`Curves`), `inverter.msl`, `levels.msl`, `vdmos.msl` (`Curves`), `switching.msl`, `bridge.msl`,
  `heating.msl`: texts unchanged, each now with a `<!-- cli-file: … -->` line. Commands and outputs replayed: the same
  to the last digit, but for `heating.msl` (below).
- The two windows of the switching run (rows 40 to 110 ns and 450 to 540 ns of 61) are left exactly as the old page
  has them, **without** `data-cli-output`: `data-cli-lines` takes one range, and a window with its header is two. The
  existing test holds them.
- The four figures, the datasheet table, every hand check of the old text.

## Re-pinned
- **`heating.msl`**: four cells moved in the seventh digit (`4.156911e-1`, `4.377158e1`, `4.168722e1` at 0.25 s;
  `6.308839e1`, `6.008418e1` at 0.5 s; `7.583636e1` at 1 s; `7.768415e1` at 1.25 s). The block now holds what the
  program prints; the prose (78.5 K, 3.7 K, 3.76 W, 21 K/W) is unchanged and still right.

## New blocks
- **Two decks** (level 1 with one gate voltage; the `VDMOS` card): shown, not run.
- **The rating** ("Reading it back, and limits"):
  `piperine run vdmos.msl --analysis dc --sweep vd.dc --from 0 --to 10 --step 2 --print m4.id --param m4.id_max=60 --stream drain_over_current`
  prints four records, `@Curves.vd.dc=4.000000e0 Curves.m4 drain_over_current current=9.055162e1 voltage=4.000000e0 limit=6.000000e1`
  and the same form at 6, 8 and 10 V, then the six-row table of `m4.id`. Assert the four records and that the table's
  values are those of the first run.
- **`buckmos.msl`** ("Use case: the buck stage with a real switch"): chapter 19's `buck.msl` with `Smod` replaced by
  the card `Power` and a driver between `sw` and the gate through 10 Ω.
  `piperine run buckmos.msl --analysis transient --stop 2e-3 --print-step 200e-6 --print load --print 'i(l1)'` ends at
  `4.534482e0` and `1.599059e0`. **The run takes about four minutes** (finding 1): a test target for it should be
  `test = false`, or run 200 µs and hold the row `2.000000e-4  3.751197e0  8.792227e-1`. Chapter 19's last row is
  `4.485297e0`; the page says "49 mV more". These digits move with the solver: re-pin.
  Claim "about 880 steps for a period": `--stop 30e-6` without `--print-step` and with `--csv` writes 2650 rows.
- **Claim "484 small circuits: 84, 106, 89, 62, 85, and 58 … two of them the charging of a gate":** the `[[cell]]`
  counts of `tests/spice/mosfet/{mos1,mos2,mos3,mos6,mos9,vdmos,gate_charging}/matrix.toml` (56 + 2 for the last two).

## Changed text (claims to move)
- Goal box: three clauses. References by id (`spice-bsim`, `spice-soi`, `spice-diode`, `host`, `spice-reference`).
- New hand checks: the inverter's 1.181 mA and why it switches at half the supply; the 11 A of the power MOSFET at
  4.5 V (12.5 A by the square law, less `theta` and the drop in `rs`).
- Each use case opens with its question. `Mos6`: one sentence added (placed like the others, params in appendix A);
  it still has no listing.
- "It is how the 213 A of the first run would have been caught" → "are caught", with the run.
- New: "How far to trust them", "Common mistakes" (E0312 text as printed for `Nch(d, g[0], gnd)`), "Try it",
  "Where this goes".

## Try it answers
- `piperine run inverter.msl --analysis dc --sweep vin.dc --from 2 --to 2.5 --step 0.1 --print y --param mp.w=10e-6`:
  `3.760437e0` at 2.1 V, `9.452505e-1` at 2.2 V. By hand 2.162 V.
- `piperine run mos1.msl --analysis op --print m1.id --print m1.gm --print m1.vdsat`: `5.500000e-4`, `1.100000e-3`,
  `1.000000e0`.

## Host box
`edges`, after the clamped load: `/var/tmp/book-part3-runs/mos/host/edges.py` and `edges.rs`, run with
`/var/tmp/book-kit/run-python.sh` and `run-rust.sh` in `/var/tmp/book-part3-runs/mos`; both print the five lines of
`host/edges.py.out` (761 rows; turn-on 4.03 µJ, turn-off 3.94 µJ, on-state 4.25 W, 0.80 W at 100 kHz). The command-line
way is the same run with `--csv edges.csv`. The pencil's 15 ns is measured from the same table: the current passes
0.5 A at 60.3 ns and the drain passes 5 V at 75.8 ns.

## Findings about the program
1. **A step of a circuit with one `Vdmos` costs about 1.3 ms** (176 000 steps of `buckmos.msl` in 3 min 34 s of CPU),
   where a step of chapter 19's buck with the ideal switch costs microseconds. Each edge also takes about 400 steps
   (the count per microsecond of the first 30 µs: 400 in the microsecond of each edge, 3 or 4 in the others). A
   converter with a real switch is the first thing a power designer runs for more than a few periods.
2. The transistor of `buckmos.msl` gives 49 mV more output than the ideal switch, by its turn-off delay. Not a
   defect; noted because the opposite is what a reader expects, and the page explains it.
