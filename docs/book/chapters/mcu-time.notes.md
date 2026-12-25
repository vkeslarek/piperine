# mcu-time (chapter 32, "Time, tasks and faults"): notes for the tests

Base: `content.html` of `origin/mcu/join` (b63ed4b70), its chapter 43, with `tests/book/mcu_time.rs`. The sections on
time, the three styles of waiting and the edge stay; the others are rewritten around runs. Every output ran with the
firmware kit (b63ed4b70); sources in `/var/tmp/book-part4-work/src32/`, laid out by `mk32.py`, run by `runs32.sh`.
**All outputs must run again on the final tree.**

## Blocks (32 `pre`), in order
1. **New**: the regulator's loop of chapter 30 with `chip.spend_us(1)` (three lines changed in the final firmware of
   chapter 30). 2. command. 3. output `spend`: seven margins negative (`low.tracking` 3.763338e-2 the only positive).
4-6. The blocking, polled and interrupt echoes (unchanged; built in the wrapper of the old test, not run).
7. **Changed**: the async fragment is now the whole target `tasks-sim` (the fragment is its middle, with
   `.with_baud(115_200)`). 8. **New** `tasks.msl`: a `UartEnd` on pins 4 and 5 and a reaction that types byte 72 at
   120 µs. 9. command (as before, with the build). 10. output `tasks`: now ends with
   `@2.869386e-4 Board.terminal rx byte=72 framed=true parity_ok=true`; the pin's column is the old one. The old run had
   no byte on the line.
11. The watchdog fragment (unchanged). 12. **New** whole target `watchdog-sim`. 13. **New** `watchdog.msl`. 14. command.
15. output `watchdog`: `reset cause="watchdog" statics="cleared"` at 6.000100e-2 (the old page had 6.000200e-2: its
   firmware made one more call before the feed), the pin 1.076760e-2 at the row of 60 ms.
16. **New** target `spin-sim`. 17. its declaration with `watchdog: f64 = 2.0`. 18. command (`2>&1 | grep -o "error: .*"`).
19. output `spin`: the error line, ending "its thread is detached and holds one core until the process exits (1 detached
   in this firmware library)".
20. **Changed**: the `isolated` declaration, now on `spin.msl` (it was the bench supply's, checked and not run).
21. output `spin-isolated`: the same line ending "its process was killed".
22. **New** `sag/benches/brownout.msl`, 23. its `Piperine.toml`, 24. command, 25. output `sag`:
   `@3.002000e-2 ... reset cause="brown-out" statics="cleared"`.
26-28. **New** host scenario `sag` (Python, Rust; project `sag`, run `sag`, param `low`): both print
   `the chip resets at 2.399 V and not at 2.400 V, found in 10 runs`.
29. command of the limits table, 30. **new** output `limits` (was "expected, not run yet"): the table of the thermometer
   of chapter 31 (flash 43248, stack 1504 on this machine; estimate, limit and margin `-`).
31-32. Try it: the target `counter-sim` and its output `counter`.

A statement checked by a run and not shown: `watchdog.msl` with `isolated: bool = true;` prints the output of block 15
again, byte for byte.

## Try it (run)
Board `counter.msl` (in the work folder: two `GenericPackage`, `first` and `second`, both with the firmware `Counting`),
`piperine run counter.msl --top Board --analysis transient --stop 50e-3 --stream serial --stream reset --print vdd
--print-step 25e-3`: each chip prints `start 1` at 0, 20.001 ms and 40.002 ms, with a `reset` record before the last two.

## Dropped
- The status box "Not claimed: cycle times" (its content is a paragraph now), the block of four `limits` lines of the
  bench supply, the table "expected, not run yet", the sentences on other platforms and on about 1,000 starts of a
  firmware that uses threads ("neither was run"), "No factor has been fitted yet", the pointer to `piperine-mcu size`
  (chapter 33 has it), the old Try it's question on the blink.

## What the text does not settle (open in the specification of mcu/join)
- **The firmware time and its costs** (§8.5.9-8.5.12, review rows 1-6): what moves the clock, `spend_us`, `lookahead`
  (1 ms), the rule that an armed edge stops the firmware from running ahead. Stated as the program has them.
- **Statics** (§8.5.18): cleared at each reset is accepted by the user (7a). "Each chip has its own copy" is the rest
  (7b), still open: the page shows it by the Try it's run and says no more. The limits of a firmware that uses threads
  are off the page.
- **`isolated` and a firmware that spins** (amendment A7, open): the page shows the two error lines as the program
  prints them and claims equality of output for one firmware (checked). No claim about other systems.
- **Brown-out**: level 2.4 V and hysteresis 0.1 V are the defaults of `std::mcu` of that branch (§22.15 rest, row 8b).
  The record is written when the supervisor lets go, not when it takes hold: observed, stated on the page.
- **`limits`** and `piperine-mcu limits`, `enforce_limits`: as the program has them; `enforce_limits` is not run.
- `piperine-mcu-embassy` is named and not run.

## Findings
- A hanging firmware in a process of its own leaves a cut line on the terminal: the child writes
  "piperine-mcu: the firmware thread `mcu:" and is killed before the end of the line, so the simulator's `error:` follows
  on the same line. The page reads the error with `grep -o "error: .*"` for both runs for that reason.
- The table row at 6.000000e-2 already shows the pin released (1.076760e-2 V) while the `reset` record is stamped
  6.000100e-2. Either the row is not the value at its time or the record is stamped after the cost of a call.
