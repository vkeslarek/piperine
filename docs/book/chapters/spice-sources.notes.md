# spice-sources (chapter 21, "Sources and switches"): notes for the tests

Base: `content.html` lines 14587-14900 (old chapter 26). A touch. Runs with `/var/tmp/round4-check/piperine-r5`,
2026-12-25, in `/var/tmp/book-part3-runs/sources`.

## Kept as they were (tests stay)
- `waveforms.msl`, `behavioral.msl` (top `ConstantPower`), `controlled.msl` (top `Sense`), `switches.msl` (top
  `Relaxation`), their commands and outputs: replayed, the same to the last digit. The two figures.
- The page now says each file's name ("Save it as …") and each listing has a `cli-file` line: the old text gave the
  commands `behavioral.msl`, `controlled.msl`, `switches.msl` and never said which listing they were.

## Changed listing
- **`trip.msl`**: the doc comment said "passes 2 A"; the switch closes at `it + ih`, 2.2 A, as the prose says. The
  comment now reads "passes 2.2 A". Nothing else changed; the fingerprint of the listing moves, its output does not
  (replayed).

## New blocks
- **The other four waveforms.** `piperine run waveforms.msl --analysis transient --stop 1e-3 --print-step 125e-6
  --print 'a[4]' --print 'a[5]' --print 'a[6]' --print 'a[7]'`: nine rows as printed. Assert: rows at 125 µs and 625 µs
  equal in `a[4]` and `a[5]`; `a[4]`, `a[5]` are `5.000000e-1` at 250, 500, 750 µs and 1 ms; both are `0.000000e0` at
  time zero (ngspice-47 prints the same zero for `SFFM` and `AM` at time zero: checked with a deck, not a parity case,
  so the page states it as what the run prints and does not name ngspice); `a[6]` within 0..1; `a[7]` near 0.5.
- **`ownload.msl`** (the constant-power load as a module with an `analog` block): the same four rows as
  `behavioral.msl`, digit for digit. Claim: `--param load.power=30` is accepted (prints `bus` `1.058258e1`).
- **`softstart.msl`** (a law that reads `environment.time`): seven rows; the row at 1 ms is `3.288013e0`. Claim:
  with `--max-step 10e-6` that row is `3.300000e0`. The names `time`, `temper`, `hertz` are the fields of
  `BehavioralEnvironment` in `std/spice/source/behavioral.msl`.
- **Hand values added:** the bus of the constant-power load, 6 + √26 = 11.099 V; the sense amplifier,
  A / (1 + A/10) = 9.9990.
- **Claim "97 cases":** the decks (pairs `name.cir`/`name.msl`) of `source/independent` (11), `waveform` (24),
  `statistics` (9), `behavioral` (14), `controlled/linear` (16), `switch/switches` (23). The matrices hold 101
  `[[cell]]` entries; the Book counts decks.

## Try it answers
- `piperine run controlled.msl --analysis op --print reading --param e1.gain=1000`: `2.970297e0`.
- `piperine run ownload.msl --analysis op --print bus --param load.power=80`: `bus` `-8.000000e0` (and `i(v1)`
  `-4.000000e1`).

## The host box
- **`period`** (in "Switches", after the relaxation oscillator's run): what is the frequency of the relaxation oscillator of `switches.msl`? A transient with a row every microsecond; the peaks of `ramp` and the time between them. Three tabs in `<div class="ways">`: one shell command, then Python and Rust
  (`data-host-run="period"`); the output block is `data-host-output="period"`. Run in the folder that holds the
  chapter's listings with `/var/tmp/book-kit/run-python.sh` and `run-rust.sh`. Both hosts printed the same lines:

      5 peaks, the first at 0.916 ms
      period 0.704 ms, 1420 Hz

  Hand values on the page: first charge 1 ms·ln(5/2) = 0.916 ms; period 1 ms·ln 2 + 10 µs·ln 3 = 0.693 + 0.011 = 0.704 ms.
