# Release 0.5.1: the repairs (the hunt's list)

**Status**: IMPLEMENTED and released as 0.5.1 (2027-01-02); the design was approved by the owner on 2026-12-30. What was found
and not repaired is in `GAPS.md` and `open-cases.md`. **Base**:
`origin/main` at `bd8cfd77f` (Piperine 0.5.0 plus linking without `cc` and the stop of long transients).
**Made by**: the hunt of 2026-12-30 (Fable), by running small circuits against an oracle. The probes are the hunt's own,
not in the repository (`c/`, `b/`, `g/`, `probe/src/bin/`); each find below names the one that shows it.

0.5.1 is a repair release: no new feature, no broken API, no language decision. `design.md` says, for each find,
what is wrong, why, what is proposed and what it could break; `tasks.md` is the proposal of the work in lanes.

## 1. What the hunt covered, and what held

Everything here was run, not read.

| Ground | Oracle | Result |
| --- | --- | --- |
| A boost converter with the SPICE diode, a switch and an inductor, in continuous and in discontinuous conduction | ngspice-47, loose and tight | agrees to 1.4e-4 (continuous); in discontinuous conduction Piperine's default run equals the tight ngspice run (15.9815 against 15.9807 V) and the loose ngspice run is the one that is 0.17 % off |
| A bridge rectifier of four `if` diodes into 1000 uF | ngspice-47 | mean 9.6175 against 9.6178 V |
| An open-loop buck with a digital PWM, a `transition` switch and an exponential diode; a `cross` monitor | D·Vin minus the diode's share; one run against the same run in 400 and in 4000 pieces (`run_until`) and continued (`continue_to`) | the discrete side is exact, the analog side within 3e-6; records the same but F5 |
| The RC continued 50 to 3000 times with a host `set` at every joint, normal and fast, to 20 s and to 8760 s | `1 - exp(-t/RC)` | worst error 1.7e-4; rows stay on one grid, none repeated |
| A host drive given ahead (`At::Time`), at a suspension and at a continuation (`pwm_filter`) | the three against each other | 6001 rows, discrete cells equal, reals within 1.5e-8 |
| Integers of 128 and 200 levels, shifts by the width or more, casts of NaN and of 1e30, `Logic<4>` at and past its width | Python's integers; the spec's sentences (§1.5, §22.1) | all as the spec says |
| Enums with payloads, structs, tuples, arrays and `Option` on carriers; generic modules; recursion; trait bounds | by hand | all as written |
| Sweeps over a derived param, an integer param and two axes; `dc` sweeps | the divider's formula | exact |
| Eight faulty circuits (`check` against `run`) | the spec's codes | each refused by name, with a help line |
| The cache: an emptied library, a truncated one, a damaged table file, a read-only cache, a file in its place | the run still gives the RC's numbers, or says why not | rebuilt or refused by name |
| A step, a timer and a crossing placed at 1, 2.5, 8, 100 and 9000 s | closed form | the analog side holds; see F2, F5, F6 for what is told |

So the solve itself was not caught wrong. What was found is in how time is told and compared, in what a run
prints, in a run that ends by itself, and in what makes the tests slow.

## 2. The finds, by harm to the user

`Sure` is how sure the cause is: **proven** (shown by a run and located in the code), **shown** (the fault is
reproduced, the cause is read in the code), **read** (seen in the code, no run made).

| Id | Find | Harm | Sure | Size |
| --- | --- | --- | --- | --- |
| F1 | A fast transient that holds a crossing stops between 2.0 s and 4.5 s with "64 consecutive rejected attempts ... the step does not converge" (the owner's buck; in 0.5.0 too). Also from t = 0 beside a digital instant, and in a precise run that gives `dt_min` | a legal run stops by itself, and the sentence blames Newton, which converged | proven (by the agent of `fix/fast-stop-edge`, in its notes) | S, in the frozen step control |
| F2 | Rows of a print grid late in a run tell a discrete value one edge early or late. A 100 ns clock printed every 100 ns with `--from 1.0`: 2 629 of 10 000 rows see no new edge and 2 629 see two | wrong values in a table, in silence. Reachable with `from`, with a `table_file` and in continued runs, once time/step passes about 1e7 | proven (`c/clk2.msl`) | S |
| F3 | A continued transient spends one budget of attempts for its whole life: `max_steps` (2 000 000) is never renewed by `continue_to`. A Live run ends with "exceeded the 2000000 step budget", and the sentence gives the share of the last stretch | a Live run stops by itself; a buck at 1 MHz reaches it after about 60 ms of simulated time | proven (`probe/src/bin/p2.rs` with `MAXSTEPS=1000`: fails in piece 39 of 100, each of 25 steps) | S; one sentence of spec |
| F4 | The CSV file and the text table write every real with 7 digits, the time included: 51 rows of 100 ns from 8 s carry 6 distinct times, from 1000 s one. The Rust and Python tables and the JSON records hold the whole number | data lost in the file a user post-processes; the hosts disagree | proven (`c/late.msl --csv`) | S; changes what a file looks like |
| F5 | The time of a tick is told one ulp off for half of all ticks: an event asked at 500 ns is told at 5.000000000000001e-7, `now()` at `at(100.0)` is 100.00000000000001, and one record line carries two times (`"time":3.5e-6` and `now()` 3.5000000000000004e-6). A run in one go and the same run continued tell the first edge differently | `now() - t0` is not 0, an equality on a time fails, two record files of the same run differ | proven (`c/ev.msl`); twelve places multiply a tick by 1e-15 | M |
| F6 | The cache key of a design is the digest of its whole IR, so a comment line above the design, a renamed file, a changed param value or another top name builds again a library whose generated Rust is the same but for origin comments | every edit of a bench that places a large model costs its whole build again (HiSIM2: 6.24 MB of Rust, 30 s); it is also what makes parity 107 minutes | proven (`rc_a.msl`, two HiSIM2 twins) | M to L; a first slice of `module-libraries` |
| F7 | The fast report counts a step as closer than the fast step by `length + tick < floor`, the comparison of F1: late in a run the count of close points and of pulses moves with rounding | a report line that is off; no result changes | read (`circuit/result.rs:131`, `attempt.rs:712`) | S, with F1 |
| F8 | Messages that mislead or say too little: the budget sentence (F3); `E0105` "a model panicked under known control in `Top` at tick 2000000" (a tick, not a time; "known control" is no user's word); `E0803` for a param another placement reads says "its value selects the body at elaboration", which it does not (GAPS L126); `E0802` "where condition Top.up.top.r is false" names a param, not the condition; `E0502` at 9224 s does not say that the range is 9223 s at 1 fs; an integer param is a real in the column of a sweep (`Top.n 1.000000e0`) | time lost reading | shown (`g/g6.msl`, `gaps/l126.msl`, `c/div.msl`, `c/rc.msl --stop 9224`) | S each |
| F9 | A test binary run from a target directory that cargo did not create (one made by `mkdir` first, a mounted volume) fails every test with "is not inside a target directory": `CompileCache::target_directory` looks for cargo's `CACHEDIR.TAG` | every test of a contributor or a CI with a prepared directory | proven (the hunt's own target) | S |

Not found again, already in the owner's list for 0.5.1 and sorted in §4: the message "no cc on PATH" when `cc` is
there and fails, the `GLIBC_2.39` warning of the release binary on Ubuntu 22.04, the thermal error that names no
reference, VDMOS self-heating, Ctrl-C in a batch of `piperine test`, Python `on_point`, the potentiometer above half
of its track, duplicate rows at corners.

### Suspicions that no run confirmed

- **Duplicate rows at the corners of a host source** (the owner's list): not reproduced. A host source with
  corners 1 ns and 1 fs apart (`probe/src/bin/p4.rs`), with no print step and with steps of 1 us and 250 ns: no
  time repeated, no two neighbouring rows equal. Seen on the way: a row of the grid is told at `k * step`
  (4.9999999999999996e-6 for the fifth row of 1 us), F5's family. The owner's case is needed to go further.
- **`piperine py init` looks hung**: it runs `pip install <checkout>`, which is a release build of the whole
  workspace with `lto = "fat"` and one codegen unit (19 minutes and over 5 GB in the test). Whether the command
  shows pip's output while it waits was not looked at.
- **A long fast run of a real converter past 4.5 s**, where the clock's origin moves: only the RC and a late step
  were run there.
- **`time_epsilon`** of `DigitalLimits` (`piperine-digital-solver/src/limits.rs:17`) is read by nothing.

## 3. GAPS.md, entry by entry

Checked by a run where it says so; the others are sorted by reading the entry and the code it names.

| Entry | Still true | Sort | Why |
| --- | --- | --- | --- |
| B3 language server | yes | later | roadmap item 14 |
| L120 `Bsim3SoiDd` floating body near `vbs` 0 (silent) | not run | later; the owner's | needs a function that declares its own partials, a language decision |
| L12, L33 `extern "C"`, `extern "osdi"` | yes | later | `foreign-models` |
| L126 a param another placement reads is structural | yes (run: `E0803`) | later for the rule (`live-param-defaults`, roadmap item 7); **0.5.1** for its sentence (F8) | |
| L121 a commit at a run-time index over 4096 elements | yes (run) | later | a printer rule, not a message |
| L122, L125 | not run in their exact form | later | elaboration of closures and of operands; medium risk for a repair release |
| §4.7 two closures compared in a hand-built IR | not run | later | no source reaches it |
| V13, V16, V17 | yes | later | features |
| V18 a table with a composite column is written at the end | not run | later | memory only |
| V20 to V25, V33 | yes | later | `fusion-widening` |
| V31, V32 | yes | later | `front-end-memory`; F6 removes most of what V31 costs a user who edits |
| V35 a placement that writes thousands of params is quadratic | not run | **0.5.1 if a lane has room** (S, one crate): a generated netlist writes such lists, and the Volterine editor generates netlists | |
| V34 charges of coulombs beside a voltage source | repaired, waits for the owner's word (question 70) | **the owner's** | touches every transient |
| V36 a stage judged by its stamps, not its flows | yes | **the owner's** | the repair costs 14 % to 99 % more Newton iterations |
| V37, V41, V42 | yes | later | `analog-optimization` |
| V38 locals known by number alone | yes | later | L |
| V39 an operand that reads an assigned `let` | yes | later; **0.5.1** for one sentence: a `delay` whose time is an assigned `let` ends in "the IR fails check()" with no code | |
| V40 eight coupled lossy lines do not build | yes | later; **the owner's** for a refusal by name of a source too large to build (fail loud) | |
| V43 the truncation estimate is second order | yes | **the owner's**, reported only | step control is frozen |
| V44 a delayed loop under what caps the step dies out | yes | **the owner's**, reported only | step control is frozen |
| H15, H27, H28 `pss` | yes | later (`pss-improvements`, `periodic-small-signal`) | **H28 says of itself that it is silent in two cases**, and the header of GAPS counts one silent entry (L120): the count and §3 are repaired in 0.5.1 |
| H22 to H25 | yes | later | ABI 1.1 |
| H26 a derivative refused with `E0459` | not run | later | never a wrong number |
| §11 the Book against the binary | empty | none | |

## 4. The owner's list for 0.5.1, sorted

| Item | Sort |
| --- | --- |
| guards' `suite` at 5 GB; session 18 to 29 min; parity 107 min; Python `test_setup` 19 min and 5 GB; the MCU thread that spins | measured, `design.md` part 3; tasks in lane T |
| the budget that is not renewed by `continue_to` | F3 |
| the 9223 s message; the thermal error; "no cc on PATH" | F8 and lane M (the last two were not run by the hunt: their task begins with the repro) |
| `GLIBC_2.39` on Ubuntu 22.04 | lane R (the release is built on the oldest runner still served, or statically); not run |
| VDMOS self-heating; the potentiometer above half of its track; Python `on_point`; Ctrl-C in a batch of `piperine test`; duplicate rows at corners | not reproduced by the hunt: each needs the owner's repro or a first task that makes one; listed in `tasks.md` as open |
| old sentences of ROADMAP.md; the fast and Live section of the new Book; GAPS.md | lane D |

## 5. What needs the owner

Short, in plain words, each with a recommendation. `design.md` opens with the same list and the reasons.

1. **F1 touches the frozen step control.** Two conditions in `step_control.rs`. Recommendation: **yes**. No step
   size, tolerance or gain changes; it decides by the step that was asked for, not by the rounded one.
2. **F3: what `max_steps` means for a run that is continued.** Recommendation: the budget is of each stretch, from
   a `continue_to` to its stop; one sentence in §16.4 and Appendix C.2.
3. **F4: the CSV writes the whole number.** It changes what the file looks like (17 digits where needed, not 7); a
   program that parses it reads the same numbers, more exactly. Recommendation: yes for the CSV file and `--csv -`;
   the text table on the terminal keeps 7 digits for values and shows the time with as many as tell its rows apart.
4. **F5: one rule for the time of a tick.** It moves times by one ulp in records and goldens. Recommendation: yes,
   with the goldens re-pinned exactly in the same commit.
5. **F6: the key of a library is its code.** It is the first slice of `module-libraries` (roadmap item 11, v0.6)
   brought forward. It is the only repair that takes parity under an hour and the one a Volterine user feels at
   every edit. Recommendation: yes, as a lane of its own that may slip to 0.5.2 without holding the release.
6. **V34 and V36 wait for a word that only the owner gives**; V43 and V44 are reported and nothing is proposed.
7. **Whether `piperine py init` builds the wheel without fat LTO** (a `wheel` profile). Recommendation: yes.
