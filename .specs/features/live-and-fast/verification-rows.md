# Live rows (T8 to T11): verification

**PASS**, with one criterion not met for a batch (F1, a decision). Judged 2026-12-29 at `6b96b38be`; the repairs of the
table below are on top of it. The fast mode is not in this branch. By a verifier who wrote none of it but the repairs.

| Criterion | Judgement | Evidence |
| --- | --- | --- |
| LF-L1 | holds | `host live_rows::each_analysis_hands_the_rows_of_its_table`, `host observe`; by hand, the rows of `--csv -` are the file written whole, byte for byte (transient, print grid, dc, ac), times in order and none twice |
| LF-L2 | holds | same test |
| LF-L3 | holds | `live_rows::stopped`; by hand dc, ac and noise |
| LF-L4 | holds for a normal run | `live_rows::suspended`, `observe::a_cancelled_run_is_resumed`; the half of fast runs is the join's |
| LF-L5 | holds for a run; **not for a batch** (F1) | `interrupt::*`; by hand with a pseudo-terminal and with pipes: during `rustc`, in the operating point, mid transient with csv, raw, records and plot, in dc, ac and noise, twice at once. Files whole, exit 130 within 0.02 s |
| LF-L6 | holds | `interrupt::the_shell_suspends_at_an_interrupt_and_continue_goes_on` |
| LF-L7 | holds after R1 | `interrupt::a_run_ends_once_the_reader_of_its_output_is_gone` |
| LF-L8 | holds | `test_host_iii.py`; by hand: a sink that raises, `SIGINT` in a transient, dc and ac (back in 1 to 19 ms, table equal to the rows handed), going on afterwards bit for bit, another thread never kept waiting more than 12 ms |

No child `rustc` stays after an interrupt at a terminal and the cache holds no half entry. A signal sent to the `piperine`
process alone leaves its one `rustc` to end by itself some seconds later, as before this change.

**Cost with no sink**, against `473ae307c` (60 000 steps, pinned): 12.23 and 12.24 G instructions, 57.0 and 57.2 MB. An ac
of 100 000 points: 3.13 and 3.20 G instructions (+2.4 %), 101 and 115 MB. Tables equal byte for byte.

## Repaired here

| | What was wrong | Commit |
| --- | --- | --- |
| R1 | `piperine run --csv - \| head` ran on to the stop for nobody | `250dae268` |
| R2 | `end_here` wrote no `table_file` when a printed value was composite | `f545893f9` |
| R3 | an interrupt ignored at the start (`command &` in a script) was no longer ignored | `337e21b73` |
| R4 | a cancel in the operating point of 8000 instances took 5 to 6 s, now 0.9: a param was found by a walk over every instance (older than this feature) | `95d7e2995` |
| R5 | a dc sweep slowed down with each point, for each left a dead entry in an index every point copies (older than this feature): 8000 points from 7.4 to 1.7 s | `eb24c0fb1` |
| R6 | `ndarray` and `num-complex` were dependencies of the api for one signature: a type alias of the solver serves | `1dfb64baf` |
| R7 | `live_rows` is a module of the target `host`: the api has 6 targets, as before | `676821ad6` |

## To decide

- **F1. An interrupted batch dies as before**: its csv is never written and its records file may end inside a line, exit by
  the signal. LF-L5 says "a run"; "Out of scope" speaks only of a batch's rows. `BatchOptions::cancel` exists, so the
  command needs the token, the partial report written, "stopped after N points" and 130. Either that, or a line under "Out
  of scope".
- **F2. The idle shell ends at an interrupt** (130), as before; the design is silent. A double tap during `run` therefore
  suspends the run and then loses it. Proposed: at an idle prompt an interrupt only gives a new prompt.

## For an application (Volterine)

It has what it needs: `columns`, `row`, `record` and `progress` as they are made; `CancelToken` pauses within
milliseconds; `reset` and `run_until` or `run` go on; `end_here` ends for good and lets `plot` and the raw file be made;
`Session::table` at any time. To know: the sink runs on the thread of the run and slows it, so it should only pass values
on; a sweep can be ended, not resumed; a pause inside the operating point gives `Ready`, and the run begins again and tells
its columns again; a sink first given at a later call is told no columns (read `Session::table`).

## The join with the fast mode

- Git conflicts, tried against `62cf6e85b`: `session/transient.rs` (the `LiveRun` literal: keep both `ended_here` and
  `fast_step`), `suite-report.md` (count again), `uncited_tests.tsv` (keep both), `tasks.md`.
- `commands/run.rs`: `write_stopped` must also say the closing line of a fast run, and `--csv -` keep it off standard output.
- `fast_mode` as a target of its own makes the api 7 again: it can be a module of `host` as `live_rows` is; then "Run fast"
  of `tasks.md` and `target_plan.tsv` change. `proof_ledger` fails here only for naming it.
- LF-L4 for a fast run suspended twice, and the fast keys in Python's `host_surface.tsv`.

## What was run, and what was not

Passed on the repaired tree: the unit tests of the api and its targets `analyses`, `host`, `memory`, `params` and `records`;
195 of the 746 tests of `session` (those of the host surface; the others elaborate and run designs this change does not
reach); `piperine-cli` whole; `piperine-digital-solver`; the small-signal, noise and scattering tests of the solver; the
guards but `proof_ledger` (above); the Python suite, 234 tests, but `test_setup.py`, which builds a release wheel from source.
Not run: the build of the whole workspace to its end (stopped half way, no warning until there), parity, the buck targets, the Book's target `book`, anything on Windows or macOS.

## Second look: interrupted batches and the idle shell (F1, F2)

**PASS** after two repairs, judged at `ce44efd5a` on a real pseudo-terminal. F1 and F2 are closed.

- **Points.** 32 points of uneven length on 4 threads, interrupted at three moments with csv, records and plot: each point in
  the csv has every row of the batch never interrupted, every record is one of its records, and the points found running
  are named. Monte Carlo, its sweep, and a search (best feasible candidate; none feasible; none finished) end the same way, 130.
- **Repaired: a point whose build the interrupt killed.** The terminal sends the interrupt to `rustc` too, so a sweep of a
  structural param printed "rustc refused the generated source (a transpiler defect)" and counted that point as finished. It is
  now left out by name. The same complaint after an interrupted `open` of the shell is now "the run was cancelled".
- **Shell.** The idle prompt stays and the suspended run goes on whole. Two interrupts 20, 50 and 100 ms apart, or in one
  write, suspend the run and keep it: a run stops within milliseconds. Two before it has stopped still end the shell. That is
  right: it is the only way out of a step that does not end. It can lose a run only where one step outlasts the double tap
  (0.13 s was seen at 8000 instances).
- **Two at once in a batch** end the process with nothing written, as LF-L5 says.
- **Python, by reading.** `on_point=` has had every finished point and the call raises. One rest: at a terminal `rustc` may die
  up to 50 ms before Python reads its signal, so `on_point=` can be told one false build failure just before
  `KeyboardInterrupt`.

Passed on the repaired tree: the 42 tests of `commands` named interrupt, repl or batch, and the 67 unit tests of the api's
batches. Not run in this second look: the api's `host` batch tests, the Python suite, the guards.
