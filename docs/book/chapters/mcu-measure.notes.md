# mcu-measure (chapter 30, "Measure and act"): notes for the tests

Base: `content.html` of `origin/mcu/join` (b63ed4b70), its chapter 41, with `tests/book/mcu_measure.rs`. **Rewritten**
around the converter of chapter 18 (T29): the old chapter's own stage (`SynchronousBuck`, 22 µH / 47 µF at 200 kHz), its
`VoltageLoop` with gains 8 / 1, its three figures and the interrupt listing leave, because the buck is one family from
chapter 9 on. The meter, the sampling capacitor, the table of the four ways to convert and the trip stay.

Every block ran with the firmware kit (`/var/tmp/book-kit-mcu`, b63ed4b70). Sources: `/var/tmp/book-part4-work/src30/`;
the stages are laid out by `mk30.py` (each stage is the first listing with the page's changed lines put in), run by
`runs30.sh`, outputs in `out/30-*.out`. **All outputs must run again on the final tree**, and the supply's project must
then be the one chapter 18 ends with (here: the copy of the first kit plus `[run.ideal]`, `[run.chip]`, `benches/chip.msl`).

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
| `adc` | `ws/adc.msl` (`meter-firmware`, `meter-sim`) | the command of the page |
| `ideal` | `ws/supply` | `piperine run ideal` |
| `chip-first` | `ws/sup-s1` (`s1-firmware`, `s1-sim`) | `piperine run chip` |
| `chip-probe` | `ws/sup-s1p` | `piperine run chip --stop 24e-6 --stream serial --print-step 12e-6` |
| `chip-two` | `ws/sup-s2` | `piperine run chip` |
| `chip-quick-probe` | `ws/sup-s3p` | as `chip-probe` |
| `chip-quick` | `ws/sup-s3` | `piperine run chip` |
| `chip-short` | `ws/sup-s3s` | `piperine run chip` |
| `chip-float` | `ws/sup-s3f` | `piperine run chip` |
| `chip-tail` | `ws/sup-s3` | `piperine run chip --print-step 2e-6 \| tail -6` |
| `chip-final` | `ws/supply` (`regulator-firmware`, `regulator-sim`) | `piperine run chip` |
| host `compare` | `host/compare.rs`, run in `ws/supply` | a binary built against this tree |
| `break` | `ws/break.msl` (`trip-firmware`, `trip-sim`) | the command of the page |

What changed on the page: the `limits` lines left `adc` and `break`, with the sentence in brackets about the stack's
line; `ideal` moved in its last digits with the solver of 0.5.1 (`high.settled` 7.229353e-1, `low.overshoot`
3.021561e-2, `low.settled` 9.573620e-1, the last row 3.297428e0 and 3.300102e0), and so one row of the host table
(`high.settled 0.723 0.937 +0.214`). Every other block printed the page's text. `host/compare.py` ran too, with the Python host of this tree (`maturin develop --profile dev` into a venv of its own), and
printed the Rust program's text.

## Blocks, in order, and what a test must hold

(The page has 44 `pre` blocks; the numbers below follow the page's order and group some of them. The listing of
`regulator-sim` and every other listing name the reader's crates, `regulator_firmware` and so on; the edit script
refuses a page that holds a name of the work folder, and checks that each whole file on the page is the file that ran.)

1. `meter-firmware` (kept, plus the crate's three head lines). Built.
2. The two lines of `meter-sim`'s `run`. Built (the target is the blink's with them).
3. `adc.msl` (**changed**: whole file on the page; the rail is 3.3 V and the divider 10k/10k, where the old one was 6.4 V
   over 22k/10k). Runs.
4. Command, 5. output `adc`: `code=2047` five times, the pin at 1.650000e0. The `host=` bytes of `limits` vary.
6. Two lines of the PWM set-up (they are lines of block 9). Built.
7. `[run.ideal]` of `Piperine.toml`; 8. `piperine run ideal`; output `ideal`: eight margins positive (high: 7.831017e-1,
   1.167753e-2, 2.166486e-1, 7.223322e-1; low: 7.108674e-1, 3.021145e-2, 3.031874e-1, 9.570523e-1).
9. `control.rs`, 10. `lib.rs` of `regulator-firmware`, 11. `regulator-sim`, 12. `benches/chip.msl`, 13. `[run.chip]`,
   14. the file tree (`shown`), 15. build and run, 16. output `chip-first`: seven margins negative (only `low.tracking`
   positive), `high.settled` -6.293857e1.
17-18. The probe (three changed places in the firmware, two lines in the target), 19. command, 20. output `chip-probe`:
   `code=` lines of each chip 4 µs apart (5.5, 9.5, 13.5, 17.5, 21.5 µs).
21. `periods` 2; 22. output `chip-two`: low corner fails only `inrush` (-1.565967e-1); high corner fails `overshoot`,
   `inrush`, `settled`.
23. The description with calls of 100 ns; 24. output `chip-quick-probe`: lines 2 µs apart (3.7, 5.7, ...);
   25. output `chip-quick`: all pass but `high.inrush` = -1.787877e-2.
26. Sample time 200 ns; 27. output `chip-short`: `high.inrush` = -2.464437e-1.
28. `control.rs` in `f64`; 29. output `chip-float`: `tracking`, `overshoot`, `inrush` of the high corner equal to
   block 25's to seven digits; `low.settled` 8.927144e-1 against 9.790664e-1.
30-31. The last six rows of the whole-number run every 2 µs (`chip-tail`).
32. `Pid::aim`; 33. the loop with the ramp of 256 codes; 34. command; 35. output `chip-final`: eight margins positive.
36-38. Host scenario `compare` (Python, Rust; project `supply`, runs `ideal` and `chip`) and its output: the table of
   sixteen margins and their differences. Both programs printed the same text.
39. `trip-firmware` (**new as a whole file**: the old page had its two fragments, the test wrote the rest), 40. `trip-sim`,
   41. `break.msl` (whole file), 42. command, 43. output `break`: the old page's text line for line, but the `host=` bytes
   and the empty line before the table.

## Try it answer (run)
`adc.msl` with both resistors 1 MΩ (`adcweak.msl` in the work folder), same command: `code=371`, `674`, `923`, `1127`,
`1294`; the pin prints 1.649998e0 in every row.

## Dropped
- `SynchronousBuck`, `VoltageLoop`, the interrupt-at-centre listing, the two sets of gains with their three figures (which
  were drawn from runs of the old stage), the unexplained 40 mV swing, the sentence on the ESP32's missing fault input.
- The Try it that asked for a unit test of the loop: its answer cannot be printed by a run of `piperine`.

## What I measured and left off the page
- A timer clocked at 1 GHz (2000 counts; `clocks: ClockRates { timer: Hertz::mega(1000), .. }`) on the 100 ns chip:
  margins as with 200 counts (`high.inrush` -2.173656e-2), wander of the output about a third.
- A conversion started by the timer (`ProvidesTriggeredAdc`, `PwmEvent::Compare(110)` and `(120)`, sample 100 ns):
  `high.inrush` -5.4e-2 and -2.9e-2, no better than the one-shot loop, since the 0.5 µs conversion and the write must
  still end before the period does.
- A ramp of 128 codes per pass: all pass, `tracking` 0.41 / 0.32; of 64: `low.tracking` fails (-0.07).
- On the generic chip (calls of 1 µs) no variant passed, with or without the ramp.

## What the text does not settle (open in the specification of mcu/join)
- **The cost table.** The page states the generic chip's 1 µs per call as a placeholder of its description and builds a
  description with 100 ns "for a chip you mean to buy". Which calls are charged (here: the duty write and a console line
  are, `wait` and a one-shot `read` beyond its conversion are not) is behaviour of the program, read off runs and the
  source; §8.5.9-8.5.12 have no answer in the review. If the rule changes, blocks 16 to 35 change.
- **When a duty takes effect** (the start of the next period, for a plain PWM): observed in a run of the gate pin, stated
  on the page; not found in the specification.
- **The timer's phase**: a periodic timer counts from the instant it was asked for, so its ticks sit 0.1 µs after the
  PWM's period starts in this firmware. The page's 0.9 µs and 1.7 µs come from that. Observed, not specified.
- **A description that differs from `GenericPackage` only in costs or clocks is accepted** by the description check.
- The trip at the instant of the crossing, and the break input's filter: as the old page had them (review rows 1-6 open).
- The pad and ADC defaults (`csample` 10 pF, `rsample` 500 Ω, sample 1 µs, conversion 0.5 µs): `std::mcu` and the generic
  description of that branch (§22.15 rest, row 8b, open).

## Findings
- `piperine run` prints "compiling run ... with rustc" only at a first run; no box has that line.
- The first draft of this chapter's firmware ran every second period without any sign of it. Nothing reports a periodic
  timer whose period was missed (`PeriodicTimer::wait` "forgets" an end that came before the call). A count of missed
  ends, or a record, would have saved the search. For the user to judge; not a disagreement with the specification.
