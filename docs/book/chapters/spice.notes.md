# spice (chapter 19, "Using the SPICE library"): notes for the tests

Base: `content.html` lines 13858-14432 (old chapter 24). A touch. Runs made with `/var/tmp/round4-check/piperine-r5`,
2026-12-25 (the kit had no binary yet), in `/var/tmp/book-part3-runs/spice`. ngspice is ngspice-47 of `PATH`.

## Kept as they were (tests stay)
- `buck.msl`, `cards.msl`, `temperature.msl`, `parallel.msl`, their six commands and outputs: replayed, all the same
  to the last digit. Each listing now has a `<!-- cli-file: … -->` line before it; the text of the listing is unchanged.
- The figure of the buck stage, the three-column table of the first deck, "Units", the model-choice table, the
  mistakes callout (one row added).

## New blocks
- **`latch.msl`** (section "Starting conditions"). `piperine run latch.msl --analysis op --print c1 --print c2`
  prints both collectors at `1.078481e0`; with `--param q2.off=true` it prints `c1` `7.283477e-2`, `c2` `4.609060e0`.
  Assert both outputs. Hand value on the page: (5 − 0.7) V / 11 kΩ = 0.39 mA, `c2` = 4.61 V.
- **`compare.cir` and `compare.msl`** (section "How far to trust it"): the parity case
  `crates/piperine-parity/tests/spice/diode/currents/forward_plain` with its node `out` renamed `a` and the library's
  `Resistor` and `VoltageSource` in place of the twin's `devices.msl`. `piperine run compare.msl --analysis op --print a
  --print d1.id` prints `5.044761e-1` and `2.955241e-6`. `ngspice -b compare.cir` prints `5.044761e-01` and
  `2.955241e-06` (the block is marked `data-ngspice-output`, two lines of ngspice's page). A test should run the
  Piperine side and, where ngspice is on `PATH`, hold the pair under `ToleranceContract::DC_VOLTAGE` / `DC_CURRENT`.
- **Claim "one case of 80 for the diodes":** the decks (pairs `name.cir`/`name.msl`) of `tests/spice/diode/currents`
  (19) and `diodes` (61). The two matrices hold 86 `[[cell]]` entries, since a deck can be compared in more than one
  cell; the Book counts decks, in every chapter of this part.
- **The short netlist table** replaces the 46-row map. The full map is saved, unchanged, as
  `docs/book/chapters/spice.netlist-table.html` for T26 (appendix B); the order has no id for appendix B yet, so the
  chapter points to each family's opening table and to appendix A.

## Changed text (claims to move)
- Goal box: the three clauses. The deck's section relates the stage to the converter of `mixed` (a diode where that
  one has a low-side switch).
- "A card is an alias": refers to `mixed` (where `alias` is first used), not to old chapter 7.
- "Starting conditions": the two bullets now follow a run. New claim: "`off` is a param like any other, so the listing
  could also say `{ is: 1e-14, bf: 100.0, off: true }`" (checked with `piperine check`).
- "How far to trust it": says where the comparisons live and shows one.
- New mistakes row: a node named `out` or `in` is E0903 (seen when writing `compare.msl`).

## Try it answers
- `piperine run parallel.msl --analysis op --print d1.id --print d4.id --param d1.area=4`: both `2.933516e-2`.
- `piperine run latch.msl --analysis op --print c1 --print c2 --param q1.off=true`: `c1` `4.609060e0`, `c2` `7.283477e-2`.

## The host box
- **`knee`** ("From a program: where the diode becomes a resistor", before "Starting conditions"): above which current is the drop of the card's diode set by `rs`? A loop over `i1.dc` on `cards.msl`, reading `a1` and `d1.gd`. Three tabs in `<div class="ways">`: one shell command, then Python and Rust
  (`data-host-run="knee"`); the output block is `data-host-output="knee"`. Run in the folder that holds the
  chapter's listings with `/var/tmp/book-kit/run-python.sh` and `run-rust.sh`. Both hosts printed the same lines:

        0.1 A:  314.7 mV, junction 271.58 mohm, junction leads
        0.3 A:  348.5 mV, junction  90.53 mohm, junction leads
        1.0 A:  395.2 mV, junction  27.16 mohm, junction leads
        3.0 A:  465.0 mV, junction   9.05 mohm, rs leads
       10.0 A:  637.7 mV, junction   2.72 mohm, rs leads

  Hand values on the page: n·Vt = 27.16 mV, so 27.16 mΩ at 1 A; equal to `rs` (20 mΩ) at 1.36 A.

## Findings about the program
1. **`--nodeset` does not steer the latch.** `piperine run latch.msl --analysis op --print c1 --print c2 --nodeset
   c1=0.07 --nodeset c2=4.6` (also with `b1=0.7`, `b2=0.05`) prints the balanced point, `1.078481e0` twice. ngspice-47
   with `.nodeset v(c1)=0.07 v(c2)=4.6` on the same deck gives `7.283506e-02` and `4.609060e+00`. Chapter 11 teaches
   the nodeset as the way to choose among several answers, so a reader will try it here.
2. **`off` ends elsewhere than in ngspice.** With `off` on `Q2`, ngspice-47 still gives the balanced point
   (`1.078474e+00` twice); Piperine gives the latched state the page shows. Both are operating points of the circuit,
   so neither is wrong, but the section rests on Piperine's path. If the solver is aligned with ngspice the example
   must change (a transient from `ic` would then be the robust form).

## To run again after the repair of `nodeset` and `off`
- The section "Starting conditions" stands on Piperine's path for `off` (finding 2). Run both commands of `latch.msl`
  again once the repair is in. If the repaired `--nodeset c1=0.07 --nodeset c2=4.6` picks the latched state as
  ngspice's `.nodeset` does, the section should show that run too, beside `off`: it is what a SPICE user tries first,
  and chapter 11 taught it. If `off` then gives the balanced point, as in ngspice, the nodeset run takes its place.
