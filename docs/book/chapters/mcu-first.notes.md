# mcu-first (chapter 29, "A first firmware"): notes for the tests

Base: `content.html` of `origin/mcu/join` (b63ed4b70), lines 31611-31958 (its chapter 40), with the tests of
`tests/book/mcu_first.rs` of that branch. Touched, not rewritten. Everything ran with the firmware kit
(`/var/tmp/book-kit-mcu`, the same commit); the workspace of the runs is `/var/tmp/book-part4-work/ws`, laid out from
the listings by `mkws.py` as the old tests lay them out.

## Run again on the final tree
Every block below ran on b63ed4b70, a day older than the tree of the other parts. All of them must run again when
`mcu-cosim` is on main: the three `data-mcu-output` blocks, the host box `load`, and the two runs of the Try it.

## Kept, and what the kit printed
- `data-mcu-output="blink"`, `"overcurrent"`, `"follow"`: the kit prints the old page's lines, value for value, but
  for the `host=` bytes of the `limits` records (10873 and 336 on this machine for the blink; the tests mask them) and
  an empty line between the records and the table, which the old page did not have. The blocks hold the kit's text.
- The block numbers of the old tests (`mcu-first#1` to `#9`) are unchanged up to the table of the overloaded pin; the
  host box adds three `pre` blocks after it, so `mcu-first#7` (the button firmware) and the two after it move by three.

## Changed after the first reading
- `follow.msl` is now on the page as a whole file (it was only named); the crates are `follow-firmware` and `follow-sim`,
  and the link is `target/debug/libfollow_sim.so`, beside the lone file. The command gained `cargo build -p follow-sim`.
  The output `follow` is the kit's for that file (stack `host=` bytes vary). This adds one `pre` before the command.
- No output box holds the line "compiling run ... with rustc", which comes only at a first run.

## Dropped
- The box "Draft: what was run, and what was not" at the head of the part.

## New blocks
- Host scenario `load` (Python, Rust; the project of the blink's board, run `blink`): a bisection on `load.r` between
  100 Ω and 1 kΩ on `verdict.passed`. Must print `the pin drives 140.4 ohms and not 139.6, found in 10 runs`. The
  pencil beside it: 3.3 V / 20 mA − 25 Ω = 140 Ω.

## Try it answer (run; the board of the blink with `Capacitor(chip.gpio0, gnd) { c: 10n }`)
- `piperine run blink --stop 3e-6 --print chip.gpio0 --print-step 0.25e-6`: the pin is 0 until 1.0 µs, then
  2.039363e0, 2.796022e0, 3.067656e0, 3.165154e0 at each quarter of a microsecond.
- `piperine run blink --stream checks --stream overcurrent --print chip.gpio0 --print-step 1e-3`: no record before
  the table.

## What the text does not settle
- The pad's defaults (`ron`, `rpull`, `vil`, `vih`, `tr`, `imax`, `timax`, `rleak`) are quoted from `std::mcu` of
  that branch. Of these, the user has accepted the 1 µs of `timax` (review row 8a); the rest of §22.15 (row 8b) has no
  answer yet. The chapter states them as the library's defaults.
- "The simulator compares … and refuses the run on the first difference" (the description check, `E0373`): no run on
  the page shows it. It is specified (mcu-cosim EXT-05), and unanswered in the review (rows 4 and 6).
- `(chapter 45)` for the entry `piperine_abi_1` points to the id `abi`.
