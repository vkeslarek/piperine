# mcu-targets (chapter 33, "One firmware, two targets"): notes for the tests

Base: `content.html` of `origin/mcu/join` (b63ed4b70), its chapter 44, with `tests/book/mcu_targets.rs`. **Rewritten.**
The old chapter was the example `examples/bench_supply` (a synchronous buck of its own at 200 kHz, its `VoltageLoop`,
the sensor and a serial report) and a chip half that had never been built. The new one gives the regulator of chapter 30
a second target and shows only what ran. Every output ran with the firmware kit (b63ed4b70); sources in
`/var/tmp/book-part4-work/src33/`, laid out by `mk33.py`, run by `runs33.sh`. **All outputs must run again on the final
tree.**

## Decision to review (the coordinator's, then the user's)
The chip half is off the page: no `esp32/src/main.rs`, no `cargo +esp build`, no `espflash`, no `piperine-mcu size`, no
conformance suite, no list "What this part does not claim". Reasons: nothing of it can run here, the rules allow no
block that did not run and no talk about the state of the project, and the support for the ESP32 waits for the user.
One paragraph says what a target for the chip is and why it lives outside the workspace. When the chip half has run
on a board, it is a section to add after "A real module, as data". The example `examples/bench_supply` is no longer
shown by any chapter: its listings were `data-held` to its files, and `tests/book/mcu_targets.rs` holds them.
The part's lead in `parts.html` now ends "one firmware bound to two chips".

## Blocks (18 `pre`), in order
1. One line of `regulator-firmware` (the signature of `run`; it is in chapter 30's listing). 2. The file tree (`shown`).
3. **New** target `regulator-wroom` (depends on `piperine-embedded-esp32` without its feature `chip`). Built.
4. The lines of `benches/wroom.msl` that differ from `benches/chip.msl` (the file that ran is `src33/wroom.msl`). Runs.
5. `[run.wroom]`. 6. The wrong line (`adc_pin(18)`), 7. command, 8. output `wrong-pin`: the first five lines of rustc's
   `error[E0080]: evaluation panicked: pin 18 cannot be an ADC input`.
9. command, 10. output `mismatch`: `... the chip is not the one the firmware was built for: `pads` is 64 in the design
   and 40 in the description of `ESP32-WROOM-32E`` (the bench of the generic chip linked to `libregulator_wroom.so`).
11. **New** `bare-target` (`data-mcu-run="refused"`: it must not build), 12. command, 13. output `bare`: the first 19
   lines of rustc's `error[E0277]: the trait bound `Bare: ProvidesPwm` is not satisfied`. The old page's E0277 block
   was drawn by hand; this one is rustc's text, whose wording follows the compiler's version (1.100 here).
14. command, 15. output `wroom`: seven margins negative (`low.tracking` 6.623512e-2 the only positive).
16. commands, 17. output `limits`: flash limit 4194304, RAM 532480 for both chips, host flash 15730, stack 1232 here.
18. Try it: output `whatif` (the module's description with `costs: CostTable::uniform(100)`): eight margins positive
   (high: 5.764217e-1, 9.915837e-3, 4.019069e-1, 9.959474e-1; low: 4.953505e-1, 3.187717e-2, 3.414167e-1, 8.850385e-1).

No host box: the chapter's work is builds and their messages, and no step of it is a loop that a program should drive.

The two rustc boxes were built in crates laid out as the page says: `wrong-pin` by putting `adc_pin(18)` into
`regulator-wroom/src/lib.rs` itself (line 20), `bare` in `bare-target/src/lib.rs`, whose file is the page's listing; the
lines of `regulator-firmware/src/lib.rs` it quotes (29 to 31) are those of chapter 30's listing.

## What the text does not settle (open in the specification of mcu/join)
- **The ESP32.** The page uses the module's description and package as data and says that its cost table is the
  placeholder; it draws no conclusion about the module ("this run does not say that the module is too slow"). The
  description's provisional numbers (clocks, converter timing, costs, the ADC's reference) are the library's.
- **The description check** (`E0373`, mcu-cosim EXT-05; review rows 4 and 6 open): shown by its message. The message
  carries no code.
- **`chip.native()`**: named, not run.
- **Wiring checked at build** (`adc_pin` and its kin as `const fn` that panic): the program's behaviour, shown by a build.

## Findings
- The message of the description mismatch names no diagnostic code, where the specification names `E0373`.
- `piperine-mcu limits` prints its `instance` column unpadded when the path is longer than the header's width
  (`Board.high.mcu.chip.core flash ...`): the columns of the first rows do not line up with the header.
