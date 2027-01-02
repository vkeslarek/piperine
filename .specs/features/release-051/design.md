# Release 0.5.1: the design of the corrections

**Status**: APPROVED by the owner on 2026-12-30, implemented and released as 0.5.1 (2027-01-02). The text below is the design as
it was proposed; what the work changed is in `proofs/`, the commits and `GAPS.md`. The finds and their proofs are in
`spec.md`; the work in lanes is in `tasks.md`.

## Overview (five minutes)

**What was looked for.** What a user of 0.5.0 would meet: wrong numbers with no word, legal circuits refused, runs
that stop by themselves, sentences that mislead, and tests that are slow. Circuits were run against ngspice, closed
formulas and the spec's own sentences.

**What held.** The solve. Converters with switches and diodes agree with ngspice (where the two differ, tightening
both shows Piperine's default run to be the right one). A run in one go, in thousands of pieces and continued gives
the same discrete values exactly. Wide integers, four-state logic, sweeps, the cache and the refusals of faulty
circuits all did what the spec says.

**What is wrong.** Nine things, in three families.

1. *Time is rounded, then compared or told as if it were exact.* A time is kept as a count of ticks (1 fs) and as a
   floating number, and the two are not always turned into one another the same way. From this come: the owner's
   buck that dies in fast mode at 2 s (F1); printed rows late in a run that show a clock one edge off (F2); times
   told one last digit off, so that the same run tells an edge at two different times (F5); and a line of the fast
   report that miscounts (F7).
2. *What a run writes loses something.* The CSV file keeps 7 digits of every number, the time too, so late rows
   share a time (F4). A run that is continued again and again, as a Live window does, uses up one budget of steps
   and ends (F3). Some sentences say the wrong cause or a word no user knows (F8).
3. *A library is built again when nothing in it changed.* A comment line, a renamed file or a changed value makes
   the whole design compile again, 30 seconds for a bench with a large transistor model (F6). This is also the
   largest single reason the test suite is slow.

**The tests.** Five slow places were measured.

| Where | Today | Cause, measured | After the repair |
| --- | --- | --- | --- |
| guards `suite` | 26 s and 3.2 GB (5 GB beside other targets) | each of 44 tests reads and parses the whole tree (33 MB of Rust) for itself | about 5 s, 1.3 GB |
| session | 18 to 29 min | three threads of the watchdog test spin until the process ends: warm, 191 s with them and 126 s without; cold, the designs alone take 10 min | 10 to 12 min cold, 2 min warm; less with F6 |
| parity | 107 min | each of 6 149 twins builds its model again (F6): two HiSIM2 twins print the same 6.24 MB of Rust and pay 30 s each | under an hour is reachable only with F6 |
| Python `test_setup` | 19 min, over 5 GB | `pip install` of the checkout is a release build with fat LTO in one unit | the wheel the suite already built: under a minute |
| MCU fixture | a core for the rest of the process, per spinning firmware | the fixture's loop never ends | none |

**The choices that are the owner's.**

| # | Choice | Recommendation |
| --- | --- | --- |
| 1 | F1 changes two conditions in the frozen step control | **Yes.** No step size, tolerance or gain moves: a step that was asked at the fast step is treated as one, whatever its rounding |
| 2 | F3: is `max_steps` the budget of the whole life of a run, or of each stretch a `continue_to` opens? | **Each stretch.** A Live run has no natural end; a budget for its whole life always runs out |
| 3 | F4: the CSV file writes every number whole | **Yes** for the file; the terminal's table keeps short values and shows the time with the digits that tell its rows apart |
| 4 | F5: one rule for the time of a tick; times in records and goldens move by one last digit | **Yes**, with the goldens re-pinned exactly in the same commit |
| 5 | F6: the key of a compiled library becomes its code. It is the first slice of `module-libraries` (v0.6) | **Yes, in a lane of its own** that may slip to 0.5.2 without holding 0.5.1 |
| 6 | V34 and V36 of GAPS wait for the owner's word; V43 and V44 are in the frozen step control | Decide V34 (it is written and waits); leave the other three |
| 7 | `piperine py init` builds the wheel without fat LTO | **Yes**: a user waits 19 minutes today |

**Size of the whole.** Without F6: about 25 small tasks in five lanes that do not share files, two to three days of
Sonnet lanes in parallel, one Opus verdict per lane. F6 is a lane of about 10 tasks by itself.

---

## Part 1. Time: rounded, then compared or told

### F1. A fast run with a crossing stops from 2 s (the owner's buck)

- **As a user sees it.** A fast transient that watches a threshold ends between 2.0 s and 4.5 s with "64
  consecutive rejected attempts from t = 2.000002 s ...: the step does not converge". The same circuit runs without
  the watcher, and runs before 2 s.
- **Cause** (proven by the agent of `fix/fast-stop-edge`, in its notes).
  `TransientSolver::assess_step` (`crates/piperine-solver/src/analyses/transient/step_control.rs:320`) leaves a step
  untested when `time_step_actual <= floor + tick`. From 2 s two neighbouring doubles are 0.44 fs apart, so a step
  that was asked at the fast step comes out more than one tick long (9.300000010092901e-7 against 9.30000001e-7).
  It is then tested, fails, `cut_after_failure` raises it back to the fast step, and this repeats 64 times.
  `is_at_floor` (line 431) has the same comparison with `dt_min`, so a precise run that gives `dt_min` can do the
  same; and from t = 0 a step stretched to a digital instant within two ticks does it too.
- **Correction.** Decide by the step that was asked for: `time_step_proposed <= floor || actual <= floor + tick` in
  `assess_step`, and the same in `is_at_floor` (which takes the step asked for beside the rounded one). The sentence of the failure
  says which test refused (truncation, not Newton).
- **The other way.** Two ticks of allowance: only rarer. Moving the clock's origin before 2 s: changes every long
  run and leaves the case at t = 0.
- **Could break.** A step asked at the floor counts as untested in the fast report where it was counted as tested;
  no step size changes. The same family is F7, repaired with it.
- **Size.** S: two conditions, one sentence, one test beside `crates/piperine-api/tests/analyses/fast_mode.rs`.
  **Needs the owner's yes** (frozen file).

### F2. Printed rows late in a run are one edge off

- **As a user sees it.** A table printed on a grid, far from t = 0, shows a clock or a counter that skips: one row
  sees no new edge, the next sees two. From t = 0 the same grid is exact. Real columns are right.
- **Cause.** `RecorderGrid::row_end` (`crates/piperine-api/src/recorder.rs:78`) lets a row take a change up to
  `at + 1e-9 * step` after its time. The allowance is there for the rounding of `k * step`, but that rounding is
  one ulp of the *time*, not of the step: past time/step of about 1e7 the allowance is smaller than the rounding,
  and whether an edge at the row's instant falls in the row or in the next is decided by the last bit of
  `k * step` against the last bit of `tick * 1e-15`. `Table::on_grid` (`table.rs:683`) has the same allowance.
- **Correction.** A row and a change are compared as ticks: the row `k` is at `tick_of(k * step)` and takes every
  change whose tick is not after it. `PendingChanges::first_row` and `Table::on_grid` use the one comparison. No
  allowance is left.
- **The other way.** A larger allowance (`ulp(at)` times a few): right for times, but a second rule beside §15 T2
  where the spec has one, and wrong again at a coarser `resolution`.
- **Could break.** A row that today shows a change made within 1e-9 of a step *after* its time (and under half a
  tick) shows it still; one made later than half a tick after no longer leaks in. Goldens with rows on edges may
  move where the allowance, not the tick, decided: those are re-pinned by hand against the edge times.
- **Size.** S. Test: the clock of `c/clk2.msl` at `from = 1.0`, every row one edge more than the row before.

### F5. The time of a tick is told one last digit off

- **As a user sees it.** A record of an event asked at 500 ns says `"time":5.000000000000001e-7`. In one record
  line `"time":3.5e-6` stands beside a `now()` of `3.5000000000000004e-6`. `now() - t0` at the instant `at(t0)` is
  1.4e-14, not 0. The same edge is told at 5.000000000000001e-7 by a run in one go and at 5e-7 by a continued one.
  Half of all whole nanoseconds are told wrong.
- **Cause.** Twelve places turn a tick into seconds as `tick as f64 * seconds_per_tick` (`run.rs:61` and
  `tangent/landing.rs:110,196` of the digital solver; `protocol/transient.rs:307,318,345`,
  `protocol/transient/parts.rs:68`, `protocol/sink.rs:268`, `analyses/transient/stop.rs:40,56`,
  `analyses/adapters/digital.rs:794` of the owner; `external_records.rs:316` and `session/host.rs:308` of the
  host). 1e-15 is not exactly a double, so the product is one ulp from the double nearest the tick's time. Other
  places tell the time the analog side landed on, which is the nearest double: hence two times in one line.
- **Correction.** One method, `TickResolution::seconds_of(tick)`, which divides by the whole number of ticks in a
  second when the tick is such a part of one (the rule `TickResolution::count` already has in the other direction),
  and multiplies otherwise. The twelve places call it. `tick_of(seconds_of(t)) == t` is held by a test over a
  million ticks and the powers of two around 2^52.
- **The other way.** Only the hosts round what they tell (records, tables): the model's `now()` would still be off,
  and a model's arithmetic on `now()` is where it matters.
- **Could break.** Times in records, tables and goldens move by one ulp, toward the number the user wrote. The
  analog side's landing time on a digital instant moves by one ulp too, so results can move in their last digits;
  no rule of the step control is touched, but the buck's goldens are compared again within their tolerance. This
  is the reason it is the owner's choice.
- **Size.** M: one method, twelve calls, the re-pin.

### F7. The fast report miscounts late in a run

- **Cause** (read, not run). `FastCounts::count` (`circuit/result.rs:131`) and the `short` of `count_fast`
  (`analyses/transient/attempt.rs:712`) use `length + tick < floor`, the rounded length of F1.
- **Correction.** The same decision as F1, taken once: the attempt carries "this step was asked at the floor" and
  the report reads it. **Size** S, in F1's lane. **Could break**: only the two counts.

### The pattern, where else it was looked for

`floor_tick` and `grid_time` (`protocol/transient.rs:93`, `options.rs:134`) cap their allowance at half a tick and
compare counts: sound. `StopTick::reaches` and `continue_to` compare ticks: sound. The pulse window
(`pulses.rs:120`) works on times since the run's start: sound until F1's window, repaired with it. The periodic
analyses round the period to ticks by their own rule (§16.3); a Fourier table of a two-tone sine at 430 kHz gave
the right magnitudes. The hosts' `At::Time` and `Wait::Time` go through `tick_of`. What is left of the family after
F1, F2, F5 and F7 is nothing the hunt found.

---

## Part 2. What a run writes, and when it ends

### F3. A continued run has one budget of steps for its whole life

- **As a user sees it.** A Live window, or a host that calls `continue_to` again and again, ends with "exceeded the
  2000000 step budget at t = ... (97.52% of the run)". The share is of the last stretch, so it reads as if the run
  had almost made it.
- **Cause.** `DeviceRun::attempts` (`analyses/transient/attempt.rs:38`) counts from the start of the run;
  `LiveTransient::extend` (`analyses/transient/live/stop.rs:16`) moves the stop and leaves the count.
  `device_exhausted_budget` (`attempt.rs:600`) compares the whole count with `max_steps`.
- **Correction.** `RunParts::move_stop` begins a new stretch: the count of attempts, and the numbers the budget
  sentence gives, are of the stretch. The sentence says "of this stretch, from t = .. to ..". Spec: one sentence in
  §16.4 rule 1 and in Appendix C.2 ("the budget is of each stretch of a continued transient").
- **The other way.** No budget for a continued run: a stretch that does not advance (a step at the floor for ever)
  would then never end. A budget that grows with the stop: the same as per stretch, said less simply.
- **Could break.** A host that relied on the whole-life budget to end a runaway Live run; none is known.
- **Size.** S. Test: the RC of `probe/src/bin/p2.rs`, `max_steps = 1000`, 100 stretches of 25 steps all run; one
  stretch that needs 1001 fails and says so.

### F4. The CSV keeps 7 digits

- **As a user sees it.** `--csv out.csv` of rows 100 ns apart from 8 s: 51 rows, 6 distinct times. A ripple of 1e-7
  of a level is gone. The same run read from Rust or Python has every digit.
- **Cause.** One renderer, `RenderNumber::text` (`crates/piperine-api/src/render_number.rs:9`), writes `{:.6e}` for
  the terminal's table and for the file.
- **Correction.** The CSV file (and `--csv -`, and the `table_file`) writes the shortest text that reads back as
  the same double, as the JSON records already do. The terminal's table keeps `{:.6e}` for values; its time column
  takes as many digits as make every row's time distinct.
- **The other way.** A `--digits` flag: a new key, and the default would stay lossy.
- **Could break.** A golden that compares CSV text; a script that reads fixed-width fields. Numbers parse to the
  same or a nearer value. This changes a file's look: the owner's choice.
- **Size.** S.

### F8. Sentences

Each is one string and one test that reads it.

| Where | Today | Proposed |
| --- | --- | --- |
| the budget (`attempt.rs:600`, `protocol/statistics.rs`) | the share "of the run" | of the stretch, with its start (F3) |
| `E0105` (`piperine-solver`, the fault of a reaction) | "a model panicked under known control in `Top` at tick 2000000" | "... in `Top` at t = 2 ns: integer division by zero ..." |
| `E0803` for a param the value of another placement's param reads (`session.rs:400`) | "its value selects the body at elaboration" | the true reason: another placement's param is worked out from it when the design is elaborated; set it before the session opens |
| `E0802` of a `where` (`session/host.rs`) | "where condition Top.up.top.r is false" | the condition as written, `r > 0.0`, and the value that failed it |
| `E0502` (`tick.rs`, `live/stop.rs:31`) | "outside the range of the tick count" | "... the longest run at a resolution of 1 fs is 9223 s; give a coarser `resolution`" |
| the column of an integer param in a sweep table | `1.000000e0` | `1` |
| from the owner's list, not run by the hunt: "no cc on PATH" when `cc` is there and fails; the thermal error that names no reference | | each task begins by reproducing it |

### F9. A test binary outside a directory cargo created

- **Cause.** `CompileCache::target_directory` (`crates/piperine-parity/src/compile_cache.rs:76`) walks up to cargo's
  `CACHEDIR.TAG`, which cargo writes only when it creates the directory.
- **Correction.** With no tag above, the directory named `debug` or `release` above the binary gives its parent;
  failing that, `CARGO_TARGET_DIR`; failing that, the panic of today, which then names the three things tried.
- **Could break.** Nothing: the first rule is unchanged. **Size** S.

---

## Part 3. A library built again when nothing in it changed, and the slow tests

### F6. The key of a compiled library

- **As a user sees it.** Add a comment above a bench, rename the file, change `r: 1k` to `r: 2k` in a placement, or
  rename the top: "compiling run ... with rustc" again. For a bench that places a HiSIM2 transistor that is 30 s
  and 680 MB each time. Volterine regenerates the source at every edit of a drawing.
- **Cause.** `DesignDigest::of` (`crates/piperine-transpile/src/design_digest.rs:26`) hashes the whole serialized
  IR: every origin (file, line, column), the netlist, the values, the names. The generated Rust does not depend on
  most of that: a library holds one module per *body*, and the values go to `tables.bin`. Measured: `rc_a.msl` and
  a copy with two more instances and other values differ only in comments `@ rc_b.msl:7:1`; two HiSIM2 twins
  differ in four comments and the string of `RawLibrary::revised("<top>")`. Source positions also enter the code
  as text at fault sites (`runtime::ControlIndex::at(.., "g8.msl:10:58")`).
- **Correction, in three steps that each stand alone.**
  1. *A second key.* On a miss of the IR key the source is printed (0.98 s for a 3 000-`let` model,
     `front-end-scaling`), its origin comments are left out of a hash of the text, and a library with that hash is
     taken if the cache has one; the entry of the IR key then holds its own `tables.bin` and a link to the shared
     library. A comment line or a changed value no longer builds.
  2. *The top's name and the fault sites leave the code*: the name of `RawLibrary::revised` and the position
     strings become rows of `tables.bin`, read by index. A renamed file or top, or a shifted line beside a fault
     site, no longer builds.
  3. *Parity and the Book name what they share*: nothing to do; they hit by themselves.
- **The other way.** Hash the IR without its origins: the netlist and the values would still spoil the key, and
  every field added to the IR later would have to be sorted into "reaches the code" or not, by hand, with a wrong
  sort giving a stale library in silence. Hashing the text cannot go stale: the text is what is compiled. The whole
  of `module-libraries` (one library per module): the right end, and more than a repair release holds.
- **Could break.** The cache's layout (an entry that links to another): eviction must not remove a library an
  entry still links to. A message that cites a position must cite the same one as today: held by the existing
  tests of fault texts. ABI: unchanged (the name comes from the same call, fed from the table).
- **Size.** Step 1 M, step 2 M. A lane of its own.
- **What it gives.** Parity: 6 149 builds become about one per model family and topology of bodies (to be
  counted by the lane's first task; the HiSIM2 folder alone is 1 730 twins of one model). A user: no build after an
  edit that changes no body.

### T1. Guards: one tree for the process

- **Measured.** `suite`: 25.7 s and 3.19 GB with the default threads at 300 % CPU; 55.2 s and 1.32 GB with one
  thread. 59 calls of `SourceTree::of_workspace()`, each reading 2 520 files (33 MB) and parsing what it visits.
- **Cause.** No test shares the tree. `syn`'s syntax tree cannot cross threads, so a `static` tree is not possible
  as it is.
- **Correction.** One thread owns the one tree; a test hands it a closure and waits for the answer
  (`SourceTree::with_workspace(|tree| ...)`, the answer a plain value). The 59 call sites change by one line each.
- **The other way.** `--test-threads=1` in the gate: half the memory, twice the time, and a rule a person must
  remember. Sharing the texts only: the parse is the cost.
- **Could break.** A test that mutates nothing cannot be broken by sharing; a panic inside the closure must come
  back as the test's own panic (carried through the channel).
- **Size.** S to M (mechanical). Expected: about 5 s, 1.3 GB at most, for every guard target.

### T2. The firmware that spins for ever

- **Measured.** The whole session target, warm, at 300 % CPU: 191 s and 523 CPU-seconds; without
  `spinning_firmware_trips_the_watchdog`, 126 s and 284 CPU-seconds. The test starts three firmwares whose loop
  never returns (`crates/piperine-mcu-fixtures/src/firmwares.rs:204`); each thread is detached and takes a core
  until the process ends. Cold, the designs alone take 599 s module by module, and the gate measured 1 828 s for the
  target in one process.
- **Correction.** The fixture's loop ends by itself after a few seconds of wall time (ten watchdogs of the test):
  it still makes no HAL call within the watchdog, which is all the test asks, and the thread ends.
- **The other way.** Stopping a spinning thread from outside: Rust cannot; a firmware out of process is
  `mcu-toolkit`'s (roadmap).
- **Could break.** The sentence "it is detached and runs until the process exits" stays true of a user's firmware;
  the test still reads it.
- **Size.** S.

### T3. Session, cold

- **Measured** (module by module, cold, 300 % CPU): 599 s in all. `bound_dispatch` 152 s (115 tests, each a design
  of its own built by rustc, for rules of trait dispatch the elaborator decides), `session` 34 s,
  `elaboration_values` 29 s, `small_threads` 28 s, `gradients` 26 s, `analog_reach` 25 s, `gradient_corners` 21 s.
  A small design costs rustc 0.6 s; the first of a cold cache pays the ABI and runtime libraries once.
- **Correction.** (a) T2. (b) `bound_dispatch`: the designs of one test share their bodies, so with F6 step 1 they
  hit; without F6, its cases that differ only in the `impl` are held at the elaborator (`piperine-language`
  `types_generics`, where the folded value is read) and one case per position stays end to end. No assertion is
  dropped: the value each case holds is the same, read one stage earlier.
- **Size.** S for (a); M for (b), which waits for the owner's word on F6.

### T4. Parity

- **Measured.** One HiSIM2 twin, cold: 34 s (29 to 34 s each for three; 6.24 MB of Rust, 9.4 MB library). 6 149
  `.msl` twins: hisim 2 457, bsim 1 414, soi 1 144, mosfet 368, bipolar 185, diode 83.
- **Correction.** F6. Nothing else moves it by much: the solves and ngspice are a small share (not measured twin by
  twin; the lane's first task measures one family whole).
- **Without F6** parity stays an opt-in of its long families, as the gate of 0.5.0 ran it.

### T5. Python `test_setup` and `piperine py init`

- **Cause** (read; a release build cannot be measured inside five minutes). `py init` runs `pip install
  <checkout>/crates/piperine-python`; pip calls maturin, which builds the extension and every crate under it in the
  `release` profile: `lto = "fat"`, `codegen-units = 1` (`Cargo.toml:163`).
- **Correction.** (a) `--source` also takes a wheel file; the test hands it the wheel the Python suite already
  built. (b) `[tool.maturin] profile = "wheel"`, a profile that inherits `release` with `lto = "thin"` and 16
  codegen units, so a user's `py init` is minutes and not 19 (the owner's choice 7). (c) `py init` shows pip's
  output as it comes.
- **Could break.** The wheel is a little larger and a few percent slower than with fat LTO; the command line's own
  binary keeps the `release` profile.
- **Size.** S each.

### T6. The Book target

- **Measured** (cold, module by module, 300 % CPU): 300 s without `host`. The SPICE chapters are 150 s of it
  (`spice_soi` 50 s and 1.3 GB, `spice_bsim_family` 30 s, `spice_bsim` 26 s, `spice_bipolar` 19 s, `spice_mos`
  15 s), which is F6's cost again; no other chapter passes 13 s. `host` did not end in 290 s in a fresh target
  directory: three `cargo build` of generated host projects ran at once, each waiting for the one build of
  `piperine-language` (the listings are built against the workspace and pay its build once per target directory).
- **Correction.** F6 for the SPICE chapters. For `host`: the listings are built as one cargo workspace in one call
  (one resolution, one build of the dependencies), not one `cargo build` per listing in parallel on one lock.
- **Size.** S for `host`; the lane measures it first, since the hunt's number is a timeout and not a time.

### Tests that could never fail, that cover a thing twice, or that race

Not surveyed whole: the hunt measured where the time goes. What was seen on the way: the three watchdog cases of
T2 differ only in how the watchdog is given (the source, a real param, a text param), and each pays a full
watchdog; they stay, at the cost T2 removes. `DigitalLimits::time_epsilon` is read by nothing. A survey of
duplicate coverage is a task of lane T, on the list the per-test times of this hunt give
(the logs of its cold run of `session` and `book`).
