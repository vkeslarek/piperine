# mcu-first (chapter 29, "A first firmware"): notes for the tests

Base: `content.html` of `origin/mcu/join` (b63ed4b70), lines 31611-31958 (its chapter 40), with the tests of
`tests/book/mcu_first.rs` of that branch. Touched, not rewritten. Everything ran with the firmware kit
(`/var/tmp/book-kit-mcu`, the same commit); the workspace of the runs is `/var/tmp/book-part4-work/ws`, laid out from
the listings by `mkws.py` as the old tests lay them out.

## Run again with the toolkit joined (2027-01-02)
Tree: branch `book-excellence/mcu`, the merge 06d8df7e2 of the new Book (5158187d8) with `origin/v060/mcu-toolkit`
(fab468b3b). Programs: `piperine` and `piperine-mcu` of that tree, debug build (`cargo build -p piperine-cli`,
`cargo build -p piperine-mcu --features runner --bin piperine-mcu`). The files that ran are in the repository, under
`tests/book/fixtures/mcu/`: `ws/` is one Cargo workspace with a crate for each firmware and target of the part (one
per stage where a chapter changes a file step by step) and the boards; `host/` holds the host programs. Where the
notes below name `/var/tmp/book-part4-work/ws` or the kit, read `tests/book/fixtures/mcu/ws` and this tree. Each Rust
file is kept as `<name>.rs.txt`, because the repository's guards read every `.rs` under `tests/` as code of the root
package; the tables below name the files without `.txt`. To run them: copy `ws/` out of the repository, drop `.txt`
from every `*.rs.txt`, point the `path` of `piperine-embedded` and `piperine-mcu` in the manifests at `crates/`, and
`cargo build --workspace --exclude bare-target` (`bare-target` must not build); a board that links
`../firmware/target/debug/lib*.so` needs `<board>/firmware/target` to be the workspace's target directory (a link,
not kept in the repository); the lone `.msl` files of `ws/` link `target/debug/lib*.so` beside themselves. Every
output block below is the standard output of its command, byte for byte.

| Block | Where | Command |
| --- | --- | --- |
| `blink` | `ws/board` (crates `blink-firmware`, `blink-sim`) | `piperine run blink --print chip.gpio0 --print-step 0.5e-3` |
| `overcurrent` | `ws/board100` (the load at 100 Ω) | the same command |
| `follow` | `ws/follow.msl` (crates `follow-firmware`, `follow-sim`) | the command of the page |
| host `load` | `host/load.rs`, run in `ws/board` | a binary built against this tree (`piperine` by path) |

What changed on the page, and only this: the `limits` lines left the three output blocks (the generic chip states no
memory, so a run on it writes no such record) and the paragraph that explained them is gone; the three sentences that
named an ESP32 module (the path of the part, the chip description, the package) now name a second chip that chapter 33
describes, and say that the library ships no part; the Rust host program passes `HostValue::Real(ohms)`.
Everything else printed what the page held. The two runs of the Try it ran again (the blink's bench with
`use std::spice::passive::Capacitor;` and `Capacitor(chip.gpio0, gnd) { c: 10n }`) and print what the answer quotes.
`host/load.py` ran too, with the Python host of this tree (`maturin develop --profile dev` into a venv of its own), and
printed the Rust program's text.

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
