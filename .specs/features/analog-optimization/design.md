# Analog Optimization Design

**Status**: design, nothing built. Base `sc-join-final` 00fa8af7e. Figures marked *measured* were taken on 2026-12-28 on
this machine with other work running (§12 says how); figures marked *expected* are estimates from the measured
shares, and are held by the bench of AO-P0, never by this page.

## 1. Where a run goes (measured)

Three circuits, one thread, the run after its set-up. Shares are of the cycles of the run, by symbol
(`perf record`, the set-up run subtracted, the 2 to 4 % of sampling noise left in front-end symbols taken out).
The spec quotes these shares.

| Part | 100 BSIM4 | RC ladder 10 000 | buck `startup` | Who cures it |
| --- | --- | --- | --- | --- |
| **the model's arithmetic** (blocks of `terms`, helpers, `libm`, the limit functions' own code) | 15.9 | 0.4 | 1.0 | AO-P4 only |
| prepared values read through a call each (`Carried::decode` of `f64`, `PinTag`, `Word`) | 5.7 | 0.4 | 0.7 | AO-20 |
| frame access in the library (`FrameBuffers::bytes`, `value`, `held_read`, `partial`, `write`, the `terms` wrapper, the thunk) | 12.8 | 6.1 | 10.0 | AO-20 |
| `libc` (compare and copy of read cells, `malloc`, `free`) | 3.6 | 2.9 | 6.5 | AO-21, AO-23 |
| the solver's call path (`FnState::call`, `InstanceEvaluation::run`, `evaluate_frame`, `check_buffers`, `from_utf8`, the finiteness walk) | 17.8 | 39.3 | 29.6 | AO-21, 22, 24, 26 |
| reads placed (`AssemblyReads::place`) | 4.2 | 2.6 | 2.1 | AO-23 |
| the solver's limits (`take_iterates`, `Limits::linear`, `vetoes`) | 8.5 | 11.4 | 2.2 | AO-22, AO-30 |
| stamps of the terms (`FlowStamp`, `DdtStamp`, `StampList`) | 14.6 | 16.7 | 10.4 | AO-30 |
| defined unknowns (gather, reduce, recover) | 2.3 | 0 | 0 | AO-31 |
| fill of the matrix, residual, convergence test | 2.9 | 8.0 | 7.6 | AO-42 if at all |
| factor and solve | 0.4 | 3.7 | 4.4 | closed |
| histories, values kept at a solution, acceptance, watches | 2.5 | 7.8 | 8.0 | AO-26 |
| step control, truncation, protocol | 0.5 | 0.3 | 2.7 | frozen |
| the digital engine and the reaction of each instance at each step | 8.1 | 0.4 | 12.7 | AO-25 |
| records, table, print | 0.2 | 0.1 | 1.9 | none |
| **sum** | **100** | **100** | **100** | |

Cross-check by timers inside a scratch copy of the solver (inclusive, 100 BSIM4, of the time from the first step to
exit): one Newton iteration's assembly 57.3 % (evaluation 40.1, stamps 16.5), the values at a converged solve 19.9,
fill 3.7, residual 1.1, solve 1.9, convergence test 0.3, acceptance 3.5, all outside the analog side 11.5. Inside
the evaluations (61.4): the library 36.0, reads 6.8, limits taken 2.9, the finiteness walk 4.8, the rest of the loop
10.9. The two tables agree: library 36.0 against 34.8 by samples.

**The counts** (hardware breakpoints and the same timers' counters):

| | 100 BSIM4 | ladder 10 000 | buck |
| --- | --- | --- | --- |
| accepted steps / rejected | 1 415 / 2 | 379 / 6 | 210 196 / 2 484 |
| stages solved | 2 834 | 770 | 425 361 |
| Newton iterations (a stage) | 5 439 (1.92) | 1 405 (1.82) | 561 369 (1.32) |
| passes over the instances: iterations + values at a solution + acceptances | 5 439 + 2 834 + 1 415 | 1 405 + 770 + 379 | 561 369 + 425 361 + 418 026 |
| function calls asked / made (same bytes are not called again) | 3.89 M / 2.76 M | 25.5 M / 6.26 M | 19.4 M / 12.1 M |
| of them: `terms` with partials / values alone / one limit function / the reaction | 567 318 / 259 623 / 809 957 / 141 600 | | |
| instructions / cycles of the run | 39.6e9 / 17.3e9 | 47.5e9 / 42.3e9 | 66.4e9 / 20.8e9 (whole) |
| instructions a cycle | 2.3 | 1.1 | 3.2 |

What the counts say:

- **A BSIM4 makes 3.3 calls an iteration**, 2.3 of them limit functions of a few lines each: seven calls in ten pay
  the whole path for almost no arithmetic.
- **The acceptance evaluates nothing** for BSIM4 (same bytes as the values pass before it). The ladder skips three
  calls in four for the same reason, and still spends 39 % walking instances that have nothing to do.
- **100 against 10 instances**: 47 800 against 49 400 instructions an evaluation, 20 900 against about 17 000 cycles
  (noisy): the caches cost BSIM4 some 10 to 20 %, not a multiple. The ladder is different: 1.1 instructions a cycle,
  6.6 misses of the last cache an instance a pass (`mem_load_retired.l3_miss` 3.4e8 over 51 M instance passes).
- **Params are not unpacked at a call.** The discrete reads of a function are copied only on a new revision
  (`AssemblyReads::refresh`); `terms` declares 916 reads and binds 67. What is paid at each call is each prepared
  value read through a function that is not inlined (5.7 %).
- **The digital side of a purely analog design** is the reaction `on settle()` of each BSIM4 (the safe operating
  area and two checks of temperature): 141 600 runs, 4.7 us each, almost all in fetching some 40 reads by cell.
- **Reads for the record** are nothing (0.2 %).

**One experiment** (scratch copy, not the branch): `#[inline]` on the accessors of `lens.rs`, `runtime/pin.rs` and
`runtime/prepared.rs`, nothing else. The run of 100 BSIM4 went from 39.79e9 to 35.41e9 instructions (**-11.0 %**),
same output bytes, a library no larger. This is the first two thirds of AO-20 and it is a few lines.

## 2. One step of ngspice, by its own parts (measured)

`rusage all` and `perf` over ngspice 47, same decks, defaults.

| | 100 BSIM4 | ladder 10 000 |
| --- | --- | --- |
| accepted / rejected steps, iterations | 178 / 46, 631 (3.55 a step) | 143 / 3, 290 |
| instructions, whole run / a step / an iteration / a device an iteration | 0.44e9 / 2.46e6 / 6.9e5 / 6 900 | 1.65e9 (0.92e9 without the parse) / - / - / about 160 |
| cycles a device an iteration, all in | 3 800 | 145 |
| load (model, its stamps, the integration) | 81.5 % of the analysis; `BSIM4load` 4 600 instructions, 2 500 cycles a device | 40 % (`CAPload` 17, `RESload` 6 of the instructions) |
| truncation error | 1.9 % | 14.5 % (`CKTterr` 22 % of the instructions) |
| factor / solve | 0.5 / 0.6 % | 8 / 17 % |
| the rest (convergence test, output, the loop) | 15.5 % | 20 % |

So the measure of what is possible, a device an iteration: **3 800 cycles with a large model, 145 without**. We are at
31 800 (cycles of the run over devices times iterations) and 1 505.

ngspice asked for more accuracy (100 BSIM4; error against its own run at `reltol` 1e-6, steps of 10 ps):

| ngspice | error of `v(a1)` | steps | iterations | instructions |
| --- | --- | --- | --- | --- |
| defaults | 11.5 mV | 178 | 631 | 0.44e9 |
| `trtol=1` | 3.8 mV | 398 | 1 330 | 0.91e9 |
| `reltol=1e-4` | 1.3 mV | 449 | 1 743 | 1.18e9 |
| steps of at most 0.1 ns | 0.35 mV | 1 029 | 2 099 | 1.45e9 |
| `reltol=1e-5 trtol=1` | 0.12 mV | 1 771 | 5 907 | 3.98e9 |
| **Piperine, defaults** | **0.24 mV** | 1 415 | 5 439 | 39.6e9 |
| Piperine, `--reltol 1e-2` | 2.1 mV | 481 | 1 902 | about 11e9 |
| Piperine, `--trtol 30` | 0.6 mV | 1 403 | 5 403 | about 39e9 |

## 3. The six times, taken apart

Today's code: 12.9 times the evaluations, as 7.9 (steps) x 1.08 (iterations a step: 3.84 against 3.55) x 1.52 (the
values pass at each of the two solves: 5.84 evaluations a step for 3.84 iterations).

| Part | Its cost | Touched here? |
| --- | --- | --- |
| steps: the control accepts at the method's own error | 7.9 times | no (frozen). It is what gives 0.24 mV for 11.5 |
| two solves a step (TR-BDF2) at 1.92 iterations each | 1.08 | no |
| a stage that converges in its first iteration | 8 % of the stages do | no |
| the values at the solution of each solve (`push_stage`) | 260 000 evaluations, 19.9 % of the time | Q3, recommended no; AO-40 makes it cheaper |
| the evaluation at an acceptance | 0 calls for BSIM4 | already free |
| rejected steps | 2 of 1 417 | nothing to gain |
| calls not needed: same bytes | already skipped (29 % of those asked) | AO-26 makes the skip itself cheap |

## 4. AO-20: frame access compiled in

The library is built by `rustc -C opt-level=2` against `piperine-abi` and the runtime as separate crates; a function
that is not generic and not `#[inline]` stays a call. A `terms` of BSIM4 makes about 60 frame reads, 42 writes, 135
partial writes and some 1 500 reads of a prepared `f64`, each a call that tests a position it was compiled with.

- `#[inline]` on the accessors (measured: -11 %). An item-scoped attribute, no macro, no `unsafe`.
- The wrapper of a function reads its frame through one borrowed view made once (`FunctionFrameLens::reads()` gives
  the slice of read buffers; the wrapper indexes it with constants), and writes its partials through
  `partials_mut()`: the bound checks become one each, the `Result` of every access goes. The transpiler prints this
  form (`print/analog/written_terms.rs`, the frame printer); a hand-written device keeps the accessors.
- Nothing of the raw layout, of `MAJOR`/`MINOR` or of `piperine_abi_1` moves. Transpile goldens move (the printed
  wrapper); no result does.
- Proof: `call_path` of `piperine-transpile` gains a test that reads the symbols `terms` of a compiled BSIM4 calls
  (`objdump -d` over its range, or the relocation table): none of `FrameBuffers`, `Carried`, `PreparedPin`.
- Risk: `rustc` time of a design (bound 5 %, measured by `compile_bench`). If it passes the bound, the accessors of
  the prepared values alone are inlined (they are two thirds of the gain) and the rest is reported.

## 5. AO-21 to AO-24, AO-26: a pass over prepared frames

Today a call does, each time: the handle's role check, a pointer comparison, a lookup of the function's lengths, a
walk of every write's length (`check_buffers`), a clear and refill of the write pointer list, a `RawFunctionFrame`
built on the stack, the device type's name turned from bytes into text for the status rule, a fill of the partials
with zeros and of the trace buffers, and a walk of the read table that dispatches on an enum for each cell and
compares bytes. Around it the instance's loop filters all its functions by the need at every pass, and a second walk
tests every output and partial for a NaN.

The design, in types (all inside `piperine-analog-solver` and `piperine-abi::caller`; no ABI text changes):

- **`BoundCall`** (`caller.rs`): a function of an instance ready to call. Made once by `DeviceHandle::bind_call` with
  the read frame and the write buffers it will be called over; it checks then everything a call checks today and
  keeps the raw frame, the entry and a `StatusRule` with the name already as text. `BoundCall::call(wanted,
  partials)` is the indirect call and the test of the status. The buffers it points into do not move (below).
- **`InstanceArena`** (`device/`, new file): the read bytes, the write buffers, the partials and the held limits of
  every instance as runs of four buffers owned by the `Assembly`, laid in the order of evaluation; an instance's
  `FnState` holds offsets. A snapshot (`AssemblySnapshot`) copies runs, not vectors of vectors.
- **`PassProgram`** (`device/plan.rs`): for a shape and a kind of pass, the ordered function indices and for each
  what is done after it (take the limit's iterate, record traces). One per (shape, need), made at bind (AO-22).
- **`ReadGather`**: a function's solve reads as three index lists (unknowns, ambient, held limits) with their offsets
  in the frame; a pass copies words and compares them (AO-23). `ReadTable` stays for the discrete reads.
- **Zeroing**: the partials of a function are zeroed only where the function does not write every wanted one; the
  shape says which it writes (`WRITES_ALL_WANTED`, a fact computed by `ShapeFacts`, not a flag in the ABI).
- **Finiteness (AO-24)**: the stamp table of §6 adds each value it reads; a sum that is not finite sets a flag and
  the pass then runs today's `check_finite` over that instance, which names the cell with today's text. A value no
  stamp or history reads is not tested, as ABI §9.5 says.
- **Skipping (AO-26)**: an instance none of whose reads changed and which holds what the pass asks is passed over
  by one comparison of its gathered words; its stamps are added from the arena as today.

Expected (100 BSIM4): call path 17.8 -> 4.5, reads 4.2 -> 2.0, `libc` 3.6 -> 1.0. Ladder: 39.3 -> 7. Buck: 29.6 -> 7.

**Byte identity.** Every one of these is a re-arrangement of when a check or a copy happens; the functions are
called with the same bytes in the same order (the order of the pass is today's: limits in `limit_order`, then the
rest by index). The pins of AO-12 (calls asked and made) and every existing suite hold it.

## 6. AO-30 to AO-32: the stamp table

Today each term's stamp is produced by `InstanceStamping::terms` -> `Limits::linear` -> `Linear::cols` (a chain of
iterators over `term.direct`, `term.via`, the limit's columns and slopes) -> `StampList::matrix` (a table lookup by
key and position) -> later `apply_table` and, where a device defines unknowns, `DefinedUnknowns::gather` and
`reduce`. For BSIM4 that is 42 terms and several hundred entries an iteration.

- **`StampProgram`** (new, `device/`): made when the assembly's places are first recorded (`out.begin_table`, which
  exists and already fixes the order). For each term, per kind of stage (equilibrium, trapezoidal, BDF2, the zero
  rows of a `ddt` at equilibrium), a run of `StampEntry { slot, source, sign }` where `source` is one of: a partial
  of a function (offset in the arena), a partial times a limit's slope, a constant 1 (a defined row), and for the
  right side a run that sums `value - sum(partial * x)` in today's order.
- The stage's coefficients (the companion's `c0`, `c1`) are read once per pass; the entry multiplies.
- **Order.** The entries are generated by running today's walk once and recording it, so the order of every sum is
  today's by construction. Until the old walk is removed (AO-32) a test stamps the parity decks both ways and
  compares the matrix and right side with `==`.
- The defined unknowns read their rows from the same entries (AO-31).
- `Limits::linear` remains for the histories (a value with its limit distance), read from the arena.

Expected (100 BSIM4): stamps + defined + part of the fill 19.8 -> 7; the solver's limits 8.5 -> 4.

## 7. AO-25: a reaction's reads

`CellReader::in_place` and `Store::value` fetch each read of a reaction by cell at each run. The reads of a reaction
are known at bind: a param is a field of the instance's param net (offset known, param-block design), a potential
or flow is a sample index, a net is a store entry. `ReactionRun` keeps, per reaction, the resolved places and a
pointer list refilled only when the store moved an entry (a checkpoint or a resize), by the same revision the analog
side already uses. Nothing about when a reaction runs changes. Expected: 8.1 -> 2 (BSIM4), 12.7 -> 8 (buck).

## 8. Wave 2 (conditional)

After wave 1 the bench is read again and each item is built only on its condition (spec AO-P3).

- **AO-40** `RawFunctionFrame` gains `wanted_writes: *const u8`, read only when `size` covers it (the frame already
  starts with its `size`). The writer leaves out what no wanted write reads, as it does for partials
  (`RootNarrowing` over the writes asked). `docs/abi/part_iii_code.md` §8.4 gains the field and one sentence;
  `MINOR` + 1. Breaks nothing loaded; `piperine-abi-conformance` gains the case "a device that ignores the mask".
- **AO-41** A shape lists a *pass* (function indices in order, with the reads of each that are writes of an earlier
  one); the device type gains an entry `evaluate_pass`. The solver still holds each limit (§6 of the ABI) and gives
  the held value in; the library runs the limit functions and `terms` without leaving. `MINOR` + 1; optional.
- **AO-42** profile of fill, factor, solve; nothing designed before the figure.
- **AO-43** threads, measured only.

Expected of wave 2 on 100 BSIM4: 43 -> 37 of today's 100. It buys little; that is why it is conditional.

## 9. What each step is expected to give (100 BSIM4, today = 100)

| After | Run (today 100) | Faster by | Cycles against ngspice, defaults | Against ngspice at our accuracy (0.1 ns steps) |
| --- | --- | --- | --- | --- |
| today | 100 | 1 | 71 | 22 |
| AO-20 (measured two thirds: 89) | 84 | 1.2 | 60 | 18 |
| AO-21 to 24, 26 | 66 | 1.5 | 47 | 14.5 |
| AO-25 | 60 | 1.7 | 43 | 13 |
| AO-30 to 32 (end of wave 1) | 43 | 2.3 | 31 | 9.5 |
| wave 2, all of it | 37 | 2.7 | 26 | 8 |
| floor: the arithmetic and what cannot go (about 30) | 30 | 3.3 | 21 | 6.5 |
| the arithmetic alone (15.9) | 16 | 6.3 | 11 | 3.5 |

Gates of the bench (factor over the baseline T1 measures on a quiet machine): wave 1: 2.2 (BSIM4), 2.5 (ladder),
1.8 (buck); wave 2: 2.7, 3.0, 2.0.

**Honest reach.** With the steps and the method as they are, about 20 times ngspice's cycles at default tolerances
and 6 to 8 at equal accuracy is where the general cures end. Beyond that there are three things, none proposed:
tangents that share work across columns (the arithmetic, a new writer); one solve a step instead of two (another
method); fewer steps (the control).

## 10. The other items of the idea

| Item | Decision | Note of design |
| --- | --- | --- |
| 1 HiSIM2 across calls | kept (AO-50) | derivative-writer design 6c: the demand of a call joins the key of its written function; `differentiate/` 600 to 900 lines; ceilings of `source_size.rs` may move up, said in the task |
| 2 SOI least cut | kept last, conditional (AO-54) | design 6b; needs its oracle; moves last bits |
| 3 coupled lines | kept (AO-51) | the size limit that keeps the dual path goes; one tangent array per dense local |
| 4 idle `convolve` | kept (AO-52) | the kernel's sum runs over the samples kept; a history at rest holds one sample after compaction, so the rule is "cost by samples", no test for zero |
| 5 bind per shape | kept (AO-53) | cache keyed by the shape's address |
| 6 floating body | kept (AO-60) | read ngspice's `CKTop` source stepping against ours first; the sweep's leaving its branch is looked at as a predictor question |
| 7 reads between points | kept (AO-61, Q4) | map in `/var/tmp/spec-closure/next-lane-inside-point.md`, copied into the task |
| 8 simplex | kept (AO-62) | decided rule; Part VIII §23.2 sentence |
| 9 two slopes | kept (AO-63) | finite differences at `reltol` 1e-9 |
| 10 PSS with a BJT | kept (AO-64) | confirm first; the rule for a state that holds a time |
| 11 silent zeros | kept (AO-70, Q5) | elaboration knows both cases |
| 12 `CancelToken` | kept (AO-71) | between stages; `rustc` child killed by its own id |
| 13 `session` target | kept (AO-72) | profile first: ten slowest tests, distinct designs, cache hits |
| 14 Meyer twice | kept (AO-73) | with the graded-junction copies |

Nothing is argued out but the unconditional build of item 2.

## 11. Proof

- **Equal results**: every existing suite unedited; the full gate once at the end. Wave 1 edits no assertion but
  the transpile goldens of the printed wrapper (AO-20).
- **The pins** of AO-12 hold the step control and the calls.
- **The bench** of AO-10 holds the gains; each task of AO-P1 and AO-P2 reports its own measured gain as it lands
  (the user's rule for perf features).
- **Compile time and memory**: `compile_bench` and `instance_bytes.rs`, bounds of the spec.
- **An independent Opus verifies** each phase against the ACs, regressions against `main` and new silent values.

## 12. How it was measured

Scratch `/var/tmp/lanes/plan-analog/` (not in the repository): `piperine-base` (the branch, release, thin LTO, 16
units), `piperine-probe` (a copy with counters and `rdtsc` timers in `assembly.rs`, `newton_raphson.rs`,
`attempt.rs`; `PROBE=1` prints them at exit), `piperine-inl` (the probe plus the `#[inline]` experiment).
`case.sh` gives a case's command; `stat.sh` the run less its set-up; `cat.py` the table of §1 from two `perf record`
files; `count.sh` the calls of a library symbol by a hardware breakpoint; `ng/acc.py` the accuracy table of §2.
Decks: `decks/` (from `/var/tmp/lanes/sc-scaling/decks`), the buck from `examples/buck` (`run startup`).
Every run under `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0 -p CPUQuota=200% nice -n 19`,
`taskset -c 2`. Not measured: `rustc` time with the inlined accessors; a quiet machine (T1 does both).
