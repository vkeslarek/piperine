# Release 0.5.1 Tasks (a proposal)

**Status**: CLOSED with release 0.5.1 (2027-01-02). The owner approved the design and its choices on 2026-12-30. Not done: D3
(the Book's section on fast and Live runs) and M5 (cases that did not reproduce, `open-cases.md`). **Spec**: `spec.md`. **Design**: `design.md`. **Base**: `origin/main` at `bd8cfd77f`.

Executors, as the house rule has it: **Sonnet** writes every task; an independent **Opus** verifies each lane (an
author never verifies). Each lane is a worktree and a branch `fix/051-<lane>`, with its own `CARGO_TARGET_DIR` and
`PIPERINE_CACHE_DIR`, in a scope of 6 GB, nice, 300 % CPU; at most three lanes at once. Fewest
tests for the most behaviours, none slow: each task has **one** test, on a design of a few lines. No free
functions, no macro, doc comments on every item, fail loud, never a tolerance retuned, never an assertion
weakened; a re-pin is exact and says why. Never kill a process you did not start.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`

The lanes do not share a file. Where two tasks of different lanes would meet, the table says which goes first.

## Lane A: time (solver, digital solver, the recorder). Waits for choices 1 and 4

Files: `crates/piperine-solver/src/analyses/transient/`, `crates/piperine-solver/src/protocol/`,
`crates/piperine-solver/src/circuit/result.rs`, `crates/piperine-digital-solver/src/`,
`crates/piperine-api/src/{recorder.rs,table.rs,external_records.rs}`, `crates/piperine-api/src/session/host.rs`.

| # | Find | Size | Task | Cause | The one test |
| --- | --- | --- | --- | --- | --- |
| A1 | F1 | S | `assess_step` and `is_at_floor` decide by the step asked for (`time_step_proposed <= floor \|\| actual <= floor + tick`); the two callers of `is_at_floor` (`attempt.rs:543`, `step_control.rs:441`) hand it the proposal. **Only with the owner's yes: `step_control.rs` is frozen** | a step asked at the fast step comes out more than a tick long once doubles are 0.44 fs apart | `tests/analyses/fast_mode.rs`: the note's smallest circuit (a 5 V, 430 kHz sine from `td: 2.0`, 1 kohm, 100 pF, an `A2D` of `vth: 100.0`), fast, 50 ms from 2 s, runs to its stop; the same with `dt_min` given and fast off |
| A2 | F1, F8 | S | The sentence of `protocol/transient.rs:662` names the test that refused the last attempt (the truncation test or Newton) | "the step does not converge" is said of a step Newton solved | a unit test of the sentence for each cause |
| A3 | F7 | S | The attempt carries "asked at the floor"; `FastCounts::count` (`circuit/result.rs:131`) and `count_fast` (`attempt.rs:712`) read it | `length + tick < floor` on a rounded length | in A1's test: the fast report of the run from 2 s counts no close point where the same run from 0 counts none |
| A4 | F5 | M | `TickResolution::seconds_of(tick)`: a division by the whole ticks of a second when the tick is such a part, the product otherwise; the twelve places of `design.md` F5 call it | `tick as f64 * 1e-15` is one ulp off for half of all ticks | `piperine-digital-solver` unit test: `tick_of(seconds_of(t)) == t` and `seconds_of(k * 1e6) == k as f64 * 1e-9` for a million `k` and around 2^52; `tests/records/records.rs`: `c/ev.msl` at `t0 = 5e-7`, the record's `time`, its `now()` and `t0` are one number, in one go and continued |
| A5 | F2 | S | `RecorderGrid` and `Table::on_grid` compare a row and a change as ticks; `row_end`'s allowance goes. After A4 | the allowance of `1e-9 * step` is under one ulp of the time | `tests/records/grid.rs`: the clock of `c/clk2.msl`, `from = 1.0`, 1 000 rows of 100 ns, each one edge more than the one before; the same through `table_file` |
| A6 | F5 | S | The goldens A4 and A5 move are re-pinned exactly; each moved number is listed in the commit with its old and new text; the buck targets of `examples/buck/README.md` are run once and compared within `ToleranceContract` | | the lane's verifier reads the list |

## Lane B: what a run writes and when it ends (host). Waits for choices 2 and 3

Files: `crates/piperine-solver/src/analyses/transient/live/`, `crates/piperine-solver/src/protocol/statistics.rs`,
`crates/piperine-api/src/{render_number.rs,csv_table.rs,session.rs,record.rs}`, `crates/piperine-cli/src/render/`,
`docs/spec/`. B1 touches `attempt.rs` in one method (`device_exhausted_budget`): it goes **after A3**.

| # | Find | Size | Task | Cause | The one test |
| --- | --- | --- | --- | --- | --- |
| B1 | F3 | S | `RunParts::move_stop` begins a stretch: the attempts counted against `max_steps`, and the numbers of the budget sentence, are of the stretch; the sentence says so. Spec: one sentence in §16.4 and Appendix C.2 | `DeviceRun::attempts` counts from the run's start | `tests/host/continuation.rs`: the RC, `max_steps = 1000`, 100 stretches of 2 us all run; one stretch that needs more fails and names the stretch |
| B2 | F4 | S | The CSV file, `--csv -` and the `table_file` write the shortest text that reads back as the same double; the terminal's table gives its time column the digits that tell its rows apart | one renderer of `{:.6e}` for the screen and the file | `tests/records/files.rs`: 51 rows of 100 ns from 8 s, 51 distinct times in the file, each reading back equal to the table's |
| B3 | F8 | S | `E0803` for a param another placement's param reads says that reason (`session.rs:400`); `E0802` of a `where` gives the condition as written and the value; the column of an integer param in a batch table is an integer | | `tests/params`: one case reading the three texts |
| B4 | F8 | S | `E0105` gives the time, not the tick, and no "known control"; `E0502` gives the longest run at the resolution and says a coarser `resolution` lengthens it | | `tests/analyses/circuit_faults.rs`: `g/g6.msl` and a stop of 9224 s |

## Lane C: the key of a library (transpile). Waits for choice 5; may slip to 0.5.2

Files: `crates/piperine-transpile/`, `crates/piperine-abi/src/` (the table of names, if step 2 needs a row),
`crates/piperine-parity/src/compile_cache.rs`.

| # | Find | Size | Task | Cause | The one test |
| --- | --- | --- | --- | --- | --- |
| C1 | F6 | S | Measure first: over the twins of `tests/spice/`, how many distinct texts of `design.rs` are there once origin comments and the top's name are left out (print only, no build)? The number decides whether C2 to C4 are worth their size; it goes in the lane's report | | a `test = false` count, run once |
| C2 | F6 | M | On a miss of the IR key the printed source is hashed without its origin comments; an entry of that hash is taken; the IR key's entry holds its own `tables.bin` and names the library it shares. Eviction keeps a library an entry names | the key is the digest of the whole IR | `tests/compile/cache.rs`: `rc_a.msl`, then the same with a comment line above and with `r: 2k`: one build, three right answers |
| C3 | F6 | M | The top's name of `RawLibrary::revised` and the position texts of fault sites become rows of `tables.bin` read by index | a renamed file or top changes the code | the same test with the file and the top renamed: still one build; the fault of `g/g8.msl` cites the same `file:line:column` as today |
| C4 | F9 | S | `CompileCache::target_directory`: with no `CACHEDIR.TAG` above, the parent of the `debug` or `release` directory above the binary, then `CARGO_TARGET_DIR`, then today's panic naming the three | cargo writes the tag only in a directory it creates | a unit test over three made-up paths |
| C5 | T3, T4 | S | After C2 and C3: the cold times of `session` `bound_dispatch`, of the Book's SPICE chapters and of one parity family, before and after, in the lane's report (the gain per task, as the owner asks of a speed lane) | | none: a measurement |

**C1, measured (2026-12-30).** Twins printed, not built: distinct texts today, then with the text of the comments and
the top's name left out. `diode` 82 and 36, `bipolar` 180 and 59, `mosfet` 361 and 104 (each whole), and samples of
`bsim` 70 and 18, `soi` 30 and 4, `hisim` 40 and 12. The table file was the same wherever the code was.

**C3, narrowed.** The table file is brought into the library by `include_bytes!`, so a row read by index changes the
library as a literal does. To share one library across moved positions it would have to take its tables when loaded,
from a copy of the file per design (a linked file is one image, and two designs of one process would read one set of
tables), with a new load export; over the twins it gains nothing. Done: the library's own name is one constant (no host
reads it). Left out, and why it stays in the key: the position texts and the pins' origins of a body that runs; a
message always cites the design in hand. Owner `module-libraries` (`GAPS.md` V45). C2 keys the text without its
comments, keeps no link between entries (the alias names an entry; eviction removes it with its target), and a new
entry's `design.rs` is the first builder's, comments included.

## Lane T: the tests (guards, fixtures, Python). Waits for choice 7 only in T4

Files: `crates/piperine-repository-guards/`, `crates/piperine-mcu-fixtures/`, `crates/piperine-python/`,
`crates/piperine-cli/src/commands/py.rs`, `Cargo.toml` (one profile), `tests/book/support/`.

| # | Find | Size | Task | Cause | The one test |
| --- | --- | --- | --- | --- | --- |
| T1 | guards | M | One thread owns the one `SourceTree` of the process; `SourceTree::with_workspace(\|tree\| ...)` hands it a closure and returns a plain value; a panic inside comes back as the caller's. The 59 call sites change by a line each | 44 tests each read 33 MB and parse it; 3.2 GB at twelve threads | none new: the targets pass as they are; the report gives `suite` before (25.7 s, 3.19 GB) and after (aim: 5 s, 1.3 GB) |
| T2 | session | S | `Spinner::loop_once` of `firmwares.rs:204` spins for a bounded wall time (ten of the test's watchdogs), then returns | three detached threads each hold a core until the process ends: 523 against 284 CPU-seconds, 191 against 126 s | none new: `cosim::spinning_firmware_trips_the_watchdog` and the command's twin pass; the report gives the two times of the session target |
| T3 | Python | S | `piperine py init --source` takes a wheel file too; `test_setup.py` hands it the wheel the suite built | `pip install <checkout>` is a release build with fat LTO in one unit: 19 min, over 5 GB | `test_setup.py` as it is, under a minute |
| T4 | Python | S | `[profile.wheel]` (inherits `release`, `lto = "thin"`, 16 codegen units) and `[tool.maturin] profile = "wheel"`; `py init` shows pip's output as it comes. **The owner's choice 7** | a user's `py init` is the same 19 minutes | measured once by the verifier: `py init` from a checkout, cold |
| T5 | Book | S | Measure `book` `host::` alone in a warm target directory; if the listings' `cargo build`s wait on one another, build them as one workspace in one call | not ended in 290 s cold; three builds on one lock | none new; the time before and after |
| T6 | survey | S | From the logs of the hunt's cold run of `session` and `book` (every test's time): the twenty slowest tests of `piperine-api`, each sorted into "a build F6 removes", "a long solve" (then: is the stop longer than the behaviour needs?) or "held twice" (then: which other test holds it). A list for the owner, no test removed | | none |

## Lane M: messages and old items of the owner's list. Each begins by reproducing

Files: `crates/piperine-transpile/src/linker.rs` and `rustc.rs` (**after lane C**, or in lane C's worktree if C runs),
`crates/piperine-analog-solver/src/error.rs`, `crates/piperine-cli/src/commands/test.rs`,
`crates/piperine-language/std/`, `crates/piperine-python/python/`.

| # | Item | Size | Task |
| --- | --- | --- | --- |
| M1 | "no cc on PATH" when `cc` is there and fails | S | Reproduce with a `cc` that exits 1; the sentence gives the linker's own last lines |
| M2 | the thermal error that names no reference | S | Reproduce with a thermal node and no path to `gnd`; the sentence says, in plain words, that the thermal net has no reference and how to give it one |
| M3 | Ctrl-C in a batch of `piperine test` | S | Reproduce; the batch stops at the running case and prints the verdicts so far |
| M4 | V39's "the IR fails check()" for a `delay` whose time is an assigned `let` | S | Refused by name (`P0001`, citing GAPS V39) where the form is read |
| M5 | VDMOS self-heating; the potentiometer above half of its track; Python `on_point`; duplicate rows at corners | ? | **Open**: the hunt did not reproduce them (corners: `spec.md` §2). Each needs the owner's case; a task is written when there is one |
| M6 | V35 a placement that writes thousands of params | S | If the lane has room: `piperine-language` builds the list once per placement; a count of the visits, not a time, in its test |

## Lane D: the documents. Last, after the others are verified

| # | Size | Task |
| --- | --- | --- |
| D1 | S | GAPS.md: the header counts the silent entries that exist (L120 and the two cases H28 says are silent; V44 is read again for the same); the entries the lanes closed leave; `spec.md` §3 is the list to read against |
| D2 | S | ROADMAP.md: the sentences 0.5.0 made old; the items brought forward (F6 out of `module-libraries`) |
| D3 | M | The Book's section on fast and Live runs, by Fable; then the Book's gate (artifacts published, the owner reads what changed) |
| D4 | S | The release: built on the oldest runner still served (the `GLIBC_2.39` warning on Ubuntu 22.04), checked by `objdump -T` for the highest symbol version in the release job |

## Order and the gate

A, B (after A3 for B1), C and T can run side by side, three at a time. M after C. D last. The full gate runs once,
on the join of the lanes, as CLAUDE.md has it. Each lane's verifier judges its tasks' tests, regressions against
`bd8cfd77f`, and any new silent value.
