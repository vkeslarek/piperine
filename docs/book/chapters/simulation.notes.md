# Chapter 10, `simulation`: notes for the tests

Touched from the old chapter 11. The text between "The chapter's circuit" and "Reading a failure" is the old one, with
the edits listed here. CLI blocks were re-run with `/var/tmp/round4-check/piperine-r5` on 2026-12-25 and all match;
the three host boxes are moved or kept unchanged and were not re-run (the kit's hosts were not built).

## What changed

| Place | Change | Test |
| --- | --- | --- |
| Goal box | three clauses; "You do not need to know how to build a solver" is out | rubric |
| "Many points from one run" (grid, Monte Carlo, search; old lines 5619-5864) | **left out of this chapter**: it opens Part 2 (T15). Its listings (`tune` project, host runs `grid`, `mc`, `search`) are not dropped from the Book; they move with that task | inventory: their rows change chapter id |
| References | by id: `analog` (limexp), `core-std` (gmin(), source_scale()), `solver` (the reference), `analyses`, `errors`, `mixed`, `values`, `welcome`, `host`, `exploring` | references guard |
| "When Newton does not get there" | "Chapter 20 gives the bound…" replaced by the bound itself: 20 rounds, `E0506` | claim: `maxrounds` default 20 (solver reference table) |
| "Inside one instant" | "chapter 20 gives the bound and the error" replaced by: 1000 microsteps, `E0501` | claim: `maxmicro` default 1000 |
| callout "When a step cannot be completed" | class `callout status` → `callout` (it is no status note) | rubric |
| "Events" | **new block**: `piperine run step --reltol 1e-5` in the project `rc` of chapter 1 (`data-cli-project="rc"`), the promise of chapter 2: 693.107 ns at the default, 693.1466 ns here, 693.147 ns on paper | the block; the record `@6.931466e-7 Step.mon trip v=5.000000e-1` |
| "Analog and digital take turns" | new paragraph: a record of a rejected step does not exist, because reactions run only in step 4 (the promise of chapter 3) | spec Part VI (a record is written by a reaction of an accepted instant); no new block |
| "A program inside the run" | **moved in, unchanged**, from the old host chapter: the `actions` box (timed `set` on `divider.msl`, Python and Rust, output) and "A transient in pieces" (the `sequence` box, output, the two lists, the two costs, "When should the sequence live in the bench"). One word cut: "`set` and `drive` work here too" → "`set` works here too" (`drive` has no listing before this chapter). The wait table, the state table and `analyze_here` stay in the host reference (T27) | `book::host` `actions` and `sequence` under their new ids |
| the same | new pencil check of the `actions` output: 3.672 V at 20 µs, τ = 5 µs, e⁻² of 1.172 V left at 30 µs = 2.659 V | the held output |
| AC, Noise | unchanged; the last sentence of Noise now points to chapter 11 | - |
| "Why a fast clock makes a run slow" | **rewritten on chapter 9's converter** (`buck.msl`, `buckpwm.msl` of `origin/book-excellence/part1b` 4b90f8ced). The figure's labels change from a 200 MHz clock over 10 ns to a 100 MHz clock over 20 ns (same drawing). New table of step counts | see "The step counts" |
| "Reading a failure" | the paragraph on the message without a code is rewritten on a real case; see "The budget message" | see below |
| "Where this goes" | new closing section | rubric |
| voice (R8) | "simply" ×6, "easy" ×4 and one softening "just" reworded; three paragraphs over 130 words split in two at a sentence, no word changed | rubric |

## The step counts (new table, no output block: the form of the old "three runs" table)

Rows of `--csv` minus the header, `--stop 1e-3 --print vout`, no `print_step`:

| File | Options | Rows |
| --- | --- | --- |
| `buck.msl` (chapter 9, as in `/var/tmp/bk1b/ch9/`) | - | 869 |
| `buckpwm.msl` | - | 851 |
| `buckpwm.msl` | `--param counts=1000` | 870 |
| `buckpwm.msl` with `on wrap.rise()` of `digital for CountedBuck` written `on settle()` | - | 55 287 |
| the same | `--param counts=1000` | 555 163 (about 40 s) |

These counts move with any solver change (chapter 9's notes, finding 4): re-pin them exactly in T30. The prose says
"between eight and nine for each switching period", "nearly three for each edge" and "640 times": a test should hold
the ratios with a margin as well as the counts.

## The budget message

`buckpwm.msl` with the check on `settle()`:
`piperine run buckpwm.msl --analysis transient --stop 12e-3 --print vout --print-step 1e-3 --stream checks --param counts=1000`
runs about three minutes and ends, exit 1, with

```
error: the transient analysis failed: Transient: at t = 3.5647849520600004e-3 s
Caused by: Transient: exceeded the 2000000 step budget at t = 3.564782e-3 s of 1.200000e-2 s (29.71% of the run) with dt = 2.971e-9 s (accepted 1999999, rejected 1, step floor hits 0, smallest dt seen 1.394e-14 s). The timestep has collapsed: the circuit is either stiff at a switching edge or has a discontinuity the stepper cannot land on. Raise `max_steps` to let it run longer, or soften the discontinuity (a source that jumps, a hard step across a capacitor, a switch with no transition time).
```

The chapter quotes four fragments of it in a list (where it stopped, `dt`, accepted and rejected, floor hits) and does
not print the whole line, because its last two sentences are a wrong diagnosis here (finding 1) and may be repaired.
A test asserts the four fragments. The divider's case is the old one: `piperine run divider.msl --analysis transient --stop 40e-6 --print b --max-steps 20`
→ `exceeded the 20 step budget at t = 4.422859e-6 s … with dt = 4.000e-7 s (accepted 20, rejected 0, step floor hits 0, smallest dt seen 4.000e-8 s)`.

## Numbers kept from the old text, re-run

112, 403 and 437 rows; crossings 5.544857e-6, 5.545401e-6, 5.545173e-6; the Try it (first step 400 ns, 41 rows in the
first 40 µs with `--stop 400e-6`); `E0505` of `stuck.msl`. All unchanged.

## Findings about the program

1. **The budget message diagnoses a collapse that did not happen** (also reported by the chapter 9 writer). With
   `accepted 1999999, rejected 1, step floor hits 0` it still says "The timestep has collapsed: the circuit is either
   stiff at a switching edge or has a discontinuity the stepper cannot land on". The same sentence is printed for the
   divider with `--max-steps 20` (`accepted 20, rejected 0`). The diagnosis should follow the numbers: few rejections
   and no floor hit is a long run or a run with many landings.
2. **With a `settle()` reaction the solver lands on the falling edges of the clock too, which the spec does not
   ask for.** The rule is Part V §17.2, static semantics rule 2 ("The solver lands exactly on every instant that can
   touch it"): a scheduled time is a time point when what is due at `(t, 0)` changes a carrier or param that `analog`
   reads, or when a reaction that *counts* there (its event fires at `(t, 0)`, a dynamic test) probes or can change
   such a carrier; "a commit whose delay always advances time by at least one tick changes nothing at the instant
   that makes it". At a falling edge of `Osc.clk` the only reaction whose event fires is the oscillator's own
   `on clk.changed() { clk <- !clk after 0.5 / f; }`, a delayed commit; `Pwm`'s `on clk.rise()` does not fire. So the
   falling edges are not time points, and the rising ones are (the PWM's reaction can change `hs`). The CSV of
   `buckpwm.msl` with the bench's check on `settle()` has a row every 5 ns for a 100 MHz clock: both edges. If the
   solver is repaired, the last two rows of the chapter's table (55 287 and 555 163) will about halve, and the `dt`
   and the time of the budget message will move. The prose no longer says "for each edge, rising and falling"; it
   gives the two counts and the factor 640, which T30 re-pins. Smallest source: `buckpwm.msl` with
   `on settle()` in `digital for CountedBuck`, `--stop 1e-6 --print vout --csv steps.csv`.

   **The callout "What makes an instant a landing" was narrower than that rule** and is corrected in this chapter. Old:
   "a time is a time point when a reaction that runs in it can probe a voltage, or can change a carrier that an analog
   model reads". New: "a time at which something is due is a time point when what is due changes a carrier that an
   analog model reads, or when a reaction that runs there probes a voltage or can change such a carrier" (rule 2's
   first two bullets; the third, a host action that probes, is the callout's last sentence).
3. **Chapter 1 (part1a) explains the 0.04 ns of the RC crossing as the solver's time tolerance** ("the solver locates
   the crossing to within its time tolerance, here 0.04 ns early"). The time tolerance is 1 ps; the 0.04 ns are the
   waveform's error at the default `reltol` (they shrink to 0.0005 ns at `--reltol 1e-5`). Chapter 10 says so; the
   sentence of chapter 1 should be made to agree.

## Not done in this chapter

- Host box `steps` (after the step-count table): `/var/tmp/book-part3-runs/sim-host/steps.py` and `steps.rs` with the
  chapter's `buck.msl` and `buckpwm.msl`, run with the kit; both print the four lines of `steps.py.out` (the command tab carries `--stream sim`, so only the line of the file is printed; rows 869, 851,
  870, as the table; rejected 1, 1, 4; instants 868, 201, 204).

## Fast and live runs (task D3 of release 0.5.1, 2027-01-02)

Two new subsections of "What this means for you", between "What the knobs actually do" and "Reading a failure":
"A fast look first" and "A live run: watch it, stop it, go on". Written on `book-excellence/fast-live`, after
`release-051/join` (bb6786ca5, version 0.5.1) was merged into the Book's branch. Every output is what that program
printed: the command (`target/debug/piperine` of the merged tree), a debug build of the Python host
(`maturin develop --profile dev`) and the two Rust programs built against the tree.

| Block (new order) | What | Held by |
| --- | --- | --- |
| 30 to 35, 39, 40 | `chopper.msl`, its normal run, its fast run, the fast report, the `--csv -` run: **the blocks of the old chapter 11 (`content.html`), byte for byte**, so that their rows (`simulation#38` to `#45` of the inventory) and their tests follow them through `moves` | as before: the command-line test, `simulation::a_fast_run_takes_far_fewer_steps_and_says_what_it_did_not_check`, `simulation::a_fast_run_steps_over_the_corners_of_a_source_that_schedules_none` |
| 36, 37, 38 | host box `fast` (Python, Rust, output) | rows in `.specs/features/book-excellence/rows-fast-live.tsv`; `host.rs` once its `SCENARIOS` holds the new Book's list |
| 41, 42, 43 | host box `live` (Python, Rust, output): a sink that prints each row, `continue_to` until the output moved by less than 1 mV | the same |

The five claim sentences of the old section are kept whole (`simulation~c33a13f7`, `~f68668c1`, `~88c56eaa`,
`~a6389e28`, `~3d868ae6`); two long paragraphs were split at a sentence end for the rubric's 130 words.

New sentences that state a value, each run by hand on the merged tree:

| Sentence | Run |
| --- | --- |
| the chopper with `--fast-step 5e-6` takes 500 steps and warns of 300 pulses | `piperine run chopper.msl --analysis transient --stop 1e-3 --print load --fast-step 5e-6`: "500 of 500 steps untested", the warning |
| `buck.msl` of chapter 9, 1 ms: 868 steps normal, 681 fast | `--csv` rows 869 and 682 (the file of `/var/tmp/bk1b/ch9/buck.msl`) |
| a fast key on a run that is no transient is P0010 | `piperine run chopper.msl --analysis ac --fast`: "P0010: run `chopper`: `fast` is not read by a `ac` run" |
| the rows of the continued run are those of the one fast run | 1.7672, 1.9309, 1.9461, 1.9475 against 1.767170, 1.930948, 1.946126, 1.947532 |
| Ctrl-C keeps what was made and exits with 130 | a 50 ms run with `--csv`, `kill -INT` after 2.5 s: status 130, "wrote int.csv (60 rows)", "stopped at t = ..." |
| `fast` in the shell is chosen before `run` | `fast on` after `run`: "P0012: the run has begun: `fast` is chosen before `run`" |

Not run by the writer: Ctrl-C inside `piperine repl` (it needs a terminal; the rule is LF-L6 of `live-and-fast`), a
`CancelToken` cancelled from another thread, and the edge one row later of a continued digital run (GAPS V50, told
from its entry).

Elsewhere: two rows `fast` and `fast_step` in the tolerance table of chapter 41 and in "Time and steps" of chapter
43, whose `transient` row names the two keys and whose `max_steps` row says the budget is of each stretch; one row
in the key table of chapter 42 and one in its table of the outcome's sections.
