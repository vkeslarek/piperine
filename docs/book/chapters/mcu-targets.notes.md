# mcu-targets (chapter 33, "One firmware, two targets"): notes for the tests

**Rewritten on 2027-01-02** around a second made-up chip, the Wren W24, because the toolkit ships no part: no ESP32
crate, package or description (`.specs/features/mcu-toolkit/join.md`). The chapter's frame is the approved one (one
firmware crate, a target per chip, the three refusals, "does the loop hold", the memory table); what is new is said
under "What is new". Kept word for word: the opening paragraph, the section "What does the firmware know of its chip?"
but for two lines of the file tree, the section "What if a chip lacks something?", the box "Common mistake" and "Where
this goes".

## The chip
Made up in name and numbers; it is no maker's part and copies none. 24 pins; ADC inputs on pins 0 to 5, 10 bits
against the supply; no DAC; timers at 48 MHz (a 500 kHz period has 96 counts, the generic chip's 200); 32 kB of flash,
4 kB of RAM, 1 kB of stack. Its description is a constant of the reader's own target crate,
`ChipDescription { name, package, clocks, adc, limits, ..ChipDescription::generic(24, 6, 0) }`; its package is a module
of the reader's own bench, `WrenW24`, over `std::mcu::Mcu` with 24 pads, six ADC pads, no DAC pad and `adc_bits: 10`.
The board wires the gate to `pad[9]` and the divider to `pad[5]`.

## What ran, and where its files are
Tree: branch `book-excellence/mcu`, the merge 06d8df7e2 of the new Book (5158187d8) with `origin/v060/mcu-toolkit`
(fab468b3b); `piperine` and `piperine-mcu` of that tree, debug build. Files: `tests/book/fixtures/mcu/ws` (see the
notes of chapter 29 for how to lay it out and build it: the Rust files are kept as `*.rs.txt`, and a board needs the
link `<board>/firmware/target`). Every output block is the
standard output of its command, byte for byte, unless the table says otherwise.

| Block (26 `pre`) | File that ran | Command |
| --- | --- | --- |
| 1 the signature of `run` | `ws/regulator-firmware/src/lib.rs`, line 31 | built |
| 2 the file tree | `shown` | |
| 3 the target `regulator-wren` | `ws/regulator-wren/src/lib.rs`, the whole file | built |
| 4 the lines of `benches/wren.msl` | `ws/supply/benches/wren.msl`: its `use`, link, declaration, the module `WrenW24`, and the five lines of `Board` that differ from `benches/chip.msl` | runs |
| 5 `[run.wren]` | `ws/supply/Piperine.toml` | |
| 6-8 `wrong-pin` | `ws/regulator-wren/src/lib.rs` with `adc_pin(9)` on line 27 (put there, built, put back) | `cargo build -p regulator-wren 2>&1 \| head -5` without its `Compiling` lines |
| 9-10 `mismatch` | `ws/sup-mismatch` (`benches/chip.msl` linked to `libregulator_wren.so`) | `piperine run chip 2>&1 \| grep -o "error: .*"` |
| 11-13 `bare` | `ws/bare-target/src/lib.rs` (`data-mcu-run="refused"`: it must not build) | `cargo build -p bare-target 2>&1 \| head -19` without `Compiling` lines; rustc 1.100's text, unchanged |
| 14-15 `wren` | `ws/supply`, `regulator-wren` with `regulator-firmware` as chapter 30 leaves it | `piperine run wren` |
| 16-17 `whatif` | `ws/sup-whatif` (`whatif-wren`: the target with `costs: CostTable::uniform(100)`) | `piperine run wren` |
| 18 the three lines of the firmware | `ws/s5-firmware/src/lib.rs` (`regulator-firmware` with them) | built |
| 19-20 `fixed` | `ws/sup-s5-whatif` (`s5-whatif`: `whatif-wren` on `s5-firmware`) | `piperine run wren` |
| 21-22 `limits` | `ws/sup-s5-whatif` | `piperine run wren --stream limits --records run.jsonl`, `piperine-mcu limits run.jsonl` |
| 26 `bits` (Try it) | `ws/sup-bits` (`benches/wren.msl` without `adc_bits: 10`) | `piperine run wren 2>&1 \| grep -o "error: .*"` |
| 23 the two long runs | `ws/sup-s5-sim`, `ws/sup-s5-whatif` | `piperine run chip --stop 2e-3 --print-step 0.5e-3`, `piperine run wren ...` |
| 24-25 `fast` | `ws/sup-s5-whatif` | `piperine run wren --stop 2e-3 --print-step 0.5e-3 --fast`: the standard output, then the three lines of the standard error |

What the outputs say, for a test to hold:
- `wren`: four margins negative (`tracking` and `settled` of both corners; `high.settled` -1.491999e1).
- `whatif`: three negative (`high.settled` -2.614729e0, `low.tracking` -2.750302e-2, `low.settled` -9.773445e0).
- `fixed`: eight positive (high: 5.745997e-1, 1.219373e-2, 3.971236e-1, 8.006332e-1; low: 4.946357e-1, 2.850909e-2,
  3.398676e-1, 8.172628e-1).
- "`piperine run chip` prints what it printed at the end of chapter 30, to the last digit": `ws/sup-s5-sim`
  (`regulator-sim` on `s5-firmware`) printed the block `chip-final` of chapter 30 byte for byte.
- `limits`: the host bytes (14323 flash, 912 stack here) are of this machine's compiler; a test must mask them. The
  prose quotes them ("14 kB", "912 bytes of 1024").

## What is new, for the owner's reading
- The second chip is the Wren W24, described in the chapter's own target and packaged in its own bench; the text says
  that Piperine ships the description of no part.
- The run on the Wren fails for two reasons, and the chapter takes them one at a time: the cost table nobody measured
  (as before), and **the firmware's gains, which are per code of a 12-bit converter**. The second is a real finding of
  the run, not a planned lesson: the regulator of chapter 30 loses three quarters of its gain on 10 bits. The chapter
  repairs it in three lines of `regulator-firmware` (`scale`, `goal = 2048`, the code times `scale`) and shows that
  the generic chip's run does not move. So "without touching the firmware" left the goal box. Chapter 30 is untouched:
  its firmware is the one before the repair.
- The line of `CostTable::uniform(100)` moved from the Try it into the chapter's path; the Try it is now the package
  without `adc_bits: 10`, refused by the description check.
- The memory table has real limits, with a tight stack (112 bytes of margin in host bytes).
- A new section, "How long does a run take?" (`.specs/features/mcu-toolkit/step-cost.md`): a chip placed with the
  pads it has, and the fast mode for a first look. Measured here, processor time of one run, debug build of `piperine`,
  three other lanes on the machine: 2 ms of the generic board 119.9 s, of the Wren's board 70.3 s (0.59); the Wren's
  board again 59.8 s and with `--fast` 41.0 s (0.69; an earlier pair 70.3 s and 49.4 s, 0.70); with `--fast-step 1e-6`
  41.8 s. The page gives the proportions ("six tenths", "seven tenths") and no seconds, because a debug build's seconds
  are not a reader's. The fast table is within 13.7 mV of the careful one at every row; `low.settled` is 6.452649e-1
  fast and 8.172628e-1 careful.

## Not run, or not claimed
- No host box, as before: the chapter's work is builds and their messages.
- `chip.native()`: named, not run. The target for the chip itself: one paragraph, nothing built.
- The three lines of the repair serve converters of 12 bits or fewer; the page says a wider one needs a division.
- The proportions of "How long does a run take?" are of one machine under load; a test should hold the fast block's
  table and report, not a time. The step counts of the `fast:` lines (5994 of 8987) and the count of short pulses
  (5615) are of this run.

## Findings
- The message of the description mismatch names no diagnostic code, where the specification names `E0373`.
- `piperine-mcu limits` prints its `instance` column unpadded when the path is longer than the header's width
  (`Board.high.mcu.chip.core flash ...`): the columns of the first rows do not line up with the header.
- A release build of `piperine-cli` of this tree was killed three times at `MemoryMax=5G` (at `piperine-api`, then at
  `piperine-language` with one job), so every run of the part is of the debug build.
