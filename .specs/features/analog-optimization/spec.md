# Analog Optimization Specification

**Status**: APPROVED by the user, 2026-12-28, with the six recommendations (Q1 to Q6). Nothing is built yet. Next feature after `spec-closure`
(user, 2026-12-28: "bota ele logo depois do spec-closure"). Design: `design.md`; tasks: `tasks.md`; what was left open:
`idea.md`. Six questions are open (last section); each has a recommendation, and the tasks are written for the
recommended answers.

**Measured**: 2026-12-28 on branch `plan-analog-optimization` (from `sc-join-final` 00fa8af7e), this machine, other work
running on it. Counts (steps, iterations, calls, instructions) do not depend on the load; cycles are those of one pinned
core; clock times are upper figures. How each figure was taken, and the scratch files: `design.md` §1 and §12.

## The fact that rules the feature, measured again

The idea was written on build d1ef2f3a4. On today's code the same run reads differently, and the difference matters:

| 100 BSIM4, 100 ns, `max_step` 1 ns | ngspice 47 (defaults) | Piperine today | ratio |
| --- | --- | --- | --- |
| accepted steps | 178 (46 rejected) | 1 415 (2 rejected) | 7.9 |
| Newton iterations | 631 | 5 439 (1.92 a stage, two stages a step) | 8.6 |
| evaluations of one transistor | 63 900 | 827 000 (567 000 with partials, 260 000 values alone) | 12.9 |
| instructions, the run | 0.44e9 | 39.6e9 | 90 |
| cycles, the run | 0.24e9 | 17.3e9 | 71 |
| cycles for each evaluation, all around it | 3 800 | 20 900 | 5.5 |
| largest error of `v(a1)` on the 1 ns grid, against ngspice at `reltol` 1e-6 and steps of 10 ps | 11.5 mV | 0.24 mV | 1/48 |
| time | 0.06 s | 8.6 s after a set-up of 3.7 s | about 140 |

The 71 times in cycles are three factors: **7.9 (steps) x 1.65 (evaluations a step) x 5.5 (cost of an evaluation)**.

1. **Steps, 7.9 times.** They are the step control's, which is the user's and frozen. They buy accuracy: the same run
   is 48 times closer to the converged answer than ngspice's. ngspice asked for our accuracy (steps of at most 0.1 ns,
   or `reltol` 1e-5) takes 1 029 to 1 771 steps, 2 100 to 5 900 iterations and 1.45e9 to 4.0e9 instructions: against
   that run we are **at 10 to 27 times in instructions**, not 90. Ours asked for less (`--reltol 1e-2`) takes 481 steps
   and a third of the time, still 5 times closer than ngspice's defaults. Nothing here proposes to change the control.
2. **Evaluations a step, 1.65 times.** A step is two solves (TR-BDF2), each of 1.92 iterations, and each converged
   solve evaluates the values once more at its solution, for the charges it keeps: 5.84 evaluations a step against
   ngspice's 3.55. The evaluation at an acceptance costs nothing (same bytes as the one before, not called again).
3. **The cost of one evaluation, 5.5 times.** This is where the feature works. The model's own arithmetic is 16 % of
   the run and is already near ngspice's (about 3 200 cycles for an average `terms` against 2 500 for one `BSIM4load`,
   stamps included). **The other 84 % surround it**, and no part of them is specific to BSIM4: an RC ladder and the buck
   spend their time in the same places (`design.md` §1).

The earlier figure of 23 us an evaluation and "six times as many" came from a count of the calls with partials alone
(382 250) on a binary older than d1ef2f3a4, whose run took 517 steps; neither holds on today's code.

## Problem Statement

A transient spends four fifths of its time between the solver and the device, not in either: a function of a device
is called through a path that checks, copies and looks up at every call what was settled at bind; a term's partials
reach the matrix through a walk of the plan's lists at every iteration; every value is tested for a NaN by a second
walk; and the code of a device reads its own frame and its prepared values through calls the compiler never inlines.
A transistor makes 3.3 such calls an iteration (its limits are functions too), so the path counts three times.

## Goals

Each is a number a test holds on this machine (`AO-P0`, the bench of record). The ratio is the run's wall time
(after the set-up) over ngspice 47's whole run of the twin deck, both at default tolerances, one thread, pinned.

| Circuit | Today | After wave 1 (`AO-P1`, `AO-P2`) | After wave 2 (`AO-P3`, conditional) | Floor with today's steps and method |
| --- | --- | --- | --- | --- |
| 100 BSIM4, 100 ns | 8.6 s, about 140 times (71 in cycles) | 2.2 times faster (about 3.9 s; 31 in cycles) | 2.7 times faster (about 3.2 s; 26) | about 20 times in cycles (13 evaluations for one, each at 1.5) |
| RC ladder of 10 000, 100 ns | 18.3 s, 35 times | 2.5 times faster (about 7.3 s; 14 times) | 3 times faster (about 6.1 s) | about 5 times (4.8 times the iterations) |
| buck `startup`, 600 us (no ngspice twin) | 8.5 s | 1.8 times faster (about 4.7 s) | 2 times faster (about 4.2 s) | n/a |

The bound a `GATE` line holds is the factor over the baseline that the first task measures on a quiet machine
(`baseline.md`); the seconds above are today's, on a loaded one.

- [ ] The three rows above, as `GATE` lines of the bench.
- [ ] Nothing a run computes changes in wave 1: every record, table, observation and error text of every existing
      test is the same bytes. No tolerance moves; `contract.rs` is not edited.
- [ ] No worse: `rustc` time and peak memory of a design (BSIM4, SOI, the buck) within 5 %; bytes per instance at
      most today's (`instance_bytes.rs`); set-up time at most today's.
- [ ] HiSIM2: one `terms` at most 150 000 instructions (635 000 today; ngspice 7 100).
- [ ] The cases of the idea that fail today run, each held by a test (`AO-P5`).
- [ ] The `session` target under 10 minutes on two cores.

**What is not promised.** Parity of speed with ngspice at default tolerances is out of reach while a run takes 8 times
its steps; that is the price of the accuracy the control was tuned for, and only the user can trade it (question Q6
offers nothing but a sentence in the Book). At equal accuracy the aim after wave 2 is **about 8 times** ngspice's cycles (22 today), and
going below needs a different way of writing derivatives (tangents shared across columns) or a different integration
method, neither proposed here.

## Non-negotiables (the user's rules; each is an acceptance criterion)

1. **No special case** in the language or the solver: every cure is a general rule over what the shape or the ABI
   declares. A cure that would need "if it is a MOSFET" or "if the circuit is linear" is not done (AO-01).
2. **The step control is not touched**: no file of `analyses/transient/step_control.rs`, `math/integration.rs`,
   `convergence.rs` changes what a step is, when it is accepted or how the next is proposed. Counts of steps,
   stages and iterations of every bench case are pinned exactly before the first task and stay (AO-02).
3. **Derivatives only of what is used**; one asked from outside is served or refused by name (AO-03).
4. **Results equal, or justified against ngspice; no tolerance moves** (AO-04). Wave 1 is held to "equal".
5. **A param replaced makes a new block** (param-block design): nothing here keeps a second copy of a param (AO-05).
6. **Fail loud**: a non-finite value is still refused with the same text naming the same cell (AO-06).
7. **The code rules of `CLAUDE.md`**: no free function, no macro, no `unsafe` outside `raw.rs`, `thunk.rs`,
   `caller.rs`; a doc comment on every item (AO-07).

## Reopened choices (plainly)

In `spec-closure` the user left alone "stamps, the linear solver, limits and the host around the call" as not worth it
then. The figures of today reopen three of the four, and keep the fourth closed:

| Left alone then | Share of the run today (BSIM4 / ladder / buck) | Proposed now |
| --- | --- | --- |
| the host around the call (call path, reads, frame access, prepared values, `libc`) | 44 % / 51 % / 49 % | **reopened**: AO-P1 |
| stamps (with the defined unknowns and the fill of the matrix) | 20 % / 25 % / 18 % | **reopened**: AO-P2 |
| limits (the solver's part; a limit is also 70 % of the calls) | 8.5 % / 11 % / 2 % | **reopened** inside AO-P1 and AO-P2 |
| the linear solver (factor and solve; faer's copies) | 0.4 % / 3.7 % / 4.4 % | **stays closed**; looked at again in AO-P3 only if it passes 15 % of a run after wave 1 |

## Stories and requirements

Requirements are `AO-nn`; `WHEN/THEN` in the manner of the other features. Shares are of the cycles of the run of 100
BSIM4 unless said.

### AO-P0: the bench of record and the pins (first; no product change)

- **AO-10** WHEN `cargo test --release -p piperine-parity --test analog_bench -- --nocapture` runs THEN for each of
  `bsim4_100`, `ladder_10000`, `buck_startup` it SHALL print one `GATE` line with: set-up s, run s (best of three), ngspice s
  (best of three, the twin deck; none for the buck), the ratio, accepted steps, stages, iterations, device calls made by
  kind, and `PASS`/`FAIL` against the bound of the Goals table for the wave named in `ANALOG_BENCH_WAVE` (0 prints only).
- **AO-11** The target is `test = false`, named on a `--no-run` line of `examples/buck/README.md`, never a stage of
  the gate; it runs alone on the machine, pinned (`taskset -c 2`).
- **AO-12** WHEN the suite runs THEN a test of `piperine-parity` SHALL hold, with `==`, for the three cases cut short
  (10 ns, 10 ns, 20 us): accepted and rejected steps, stages, iterations, calls asked and calls made by kind.
  These are the pins of non-negotiable 2 and they are written before any other task.
- **AO-13** The counts come from documented methods of the types that own them (`SolverStats`, `StepStatistics`, a new
  `CallCounts` of the assembly), never from a `#[cfg(test)]` field.

### AO-P1: the call path (share 44 % + 8 % of reactions; expected: the run at 60 % of today's)

- **AO-20 Frame access compiled in.** WHEN a library is built THEN the accessors of a frame (`FunctionFrameLens`,
  `ReactionFrameLens`, `FrameBuffers`), of a pin (`Carried` of the plain types, `PinTag`, `Word`) and of the prepared
  values (`PreparedPin::at`, `of`, `holds_mark`) SHALL be inlined into the function that uses them: no call to one
  remains in the text of `terms` (held by a test that reads the library's symbols and relocations). Share: 18.5 %
  (12.8 frame, 5.7 prepared); **measured in a scratch copy: -11.0 % of the instructions by the attribute alone**, same
  output. No ABI change; the checks stay, the compiler folds what is constant.
- **AO-21 A call prepared at bind.** WHEN an instance is bound THEN for each of its functions the solver SHALL hold a
  frame ready to call: the pointers of its reads and writes, the checked lengths, the entry and the status rule. A call
  SHALL then do no allocation, no lookup by name, no text conversion and no check of a length (held by a test over
  `HeapCounter` and by a counter of `CallSite::check_buffers`). Share: 17.8 % + 3.6 % (`libc`).
- **AO-22 The functions of a pass, listed once.** WHEN an assembly is built THEN for each kind of pass (an iteration,
  the values at a solution, an acceptance, a linearization, AC, noise) the ordered list of the functions it calls SHALL
  be made once per shape; a pass SHALL walk that list and nothing else of the plan.
- **AO-23 Reads gathered, not placed.** The reads of the solve (unknowns, ambient values, limits held) SHALL be copied
  by a table of (kind, index, offset) made at bind, a real as one word; discrete reads stay as today (only on a new
  revision). Share: 4.2 %.
- **AO-24 One finiteness test, on what is read.** A pass SHALL test for a non-finite value where the value is read
  into a stamp or a history; WHEN one is found THEN the walk of today runs and the error text and the cell named are
  those of today (AO-06). Share: 4.8 % (inside the 17.8).
- **AO-25 A reaction's reads bound once.** WHEN a reaction runs at an accepted step THEN its reads SHALL come from
  places resolved at bind (a param as a field of its block, a potential as an index of the solution), with no lookup of
  a net by cell. Share: 8.1 % (BSIM4: its safe-operating-area check, one reaction an instance a step, 4.7 us each today).
- **AO-26 The state of the instances in one place.** The bytes read, the outputs, the partials and the held limits of
  all instances SHALL be runs of a few buffers of the assembly, in the order of evaluation, so that a pass reads memory
  forward. This is what the ladder needs most (1.1 instructions a cycle, 6.6 misses of the last cache an instance a pass).
- **Stop when** a task's own measured gain is under a third of its estimate: report before going on. The phase ends
  when its tasks are done, whatever the bench says; the bound of wave 1 is judged after AO-P2.

### AO-P2: stamps as a table (share 20 % + the solver's limits 8.5 %; expected: the run from 60 % to 43 % of today's)

- **AO-30 The stamps of a term, resolved once.** WHEN the positions of the matrix are known THEN for each term and
  each kind of stage the solver SHALL hold a list of entries (position of the matrix, the partial or the companion
  coefficient that feeds it, its sign) and of right-side rows; an iteration SHALL run that list. The sums SHALL be made
  in today's order, so every matrix and right side is the same bits (AO-04, held by a test that compares both paths on
  the parity decks before the old one is removed).
- **AO-31 The defined unknowns in the same table.** The reduction of the unknowns a device defines by their own
  equation SHALL read the same list (no second gathering).
- **AO-32 No path left twice.** WHEN AO-30 holds THEN the list walk of today is removed, not kept as a fallback.
- **Stop when** stamps, defined unknowns and fill together are under 8 % of the BSIM4 run.

### AO-P3: wave 2, conditional (each built only if its condition holds after wave 1, measured by AO-P0)

- **AO-40 Only the values asked for.** IF the values evaluated at a solution are over 15 % of a run THEN a function
  SHALL be told which of its writes are wanted, as it is told which partials (ABI §8.4: one more mask in the frame; the
  frame's `size` says whether it is there). A solve's last evaluation wants the charges alone. **ABI change, MINOR**:
  a library built before is still loaded and computes everything; a hand-written device ignores the mask.
- **AO-41 The limits and the terms in one call.** IF the calls of limit functions are over 10 % of a run THEN a shape
  MAY declare the functions of an iteration as one pass, which the solver calls once: the limits in their order, then
  the terms. **ABI change, MINOR**, optional per shape; the solver's limit protocol (§6) is unchanged, and a device
  without the declaration is called as today.
- **AO-42 The fill and the solve.** IF fill, factor and solve are over 15 % of a run THEN they are profiled and the
  copies removed (this reopens the linear solver, with that figure).
- **AO-43 Threads.** WHEN AO-26 holds THEN the run of 1 000 BSIM4 is measured with 1, 2, 4 and 8 threads on a quiet
  machine; the default stays one thread unless 4 threads are at least 1.5 times faster. No promise.

### AO-P4: the models (the idea's items 1 to 5)

- **AO-50 HiSIM2: what a root reads, across a call** (item 1; kept). The demand of a call (which fields of the result,
  in which lanes) SHALL join the key of the function written for it. Bound: 150 000 instructions a `terms`; `rustc` of
  the design no slower. It will not reach ngspice alone (derivative-writer design 6c).
- **AO-51 Coupled lines on the written path** (item 3; kept). Dense locals keep one tangent array and one loop over
  lanes; the dual-number path is removed; eight coupled lines build in under 60 s and 2 GB.
- **AO-52 An idle convolution** (item 4; kept, general rule). A convolution whose input has not moved since its
  history was last compacted SHALL cost a constant a step, not its kernel. Bound: 200 idle sites add under 10 %.
- **AO-53 Bind once per shape** (item 5; kept). `ShapeView::of` and `BindShapePins::of` run once per shape.
- **AO-54 SOI's least cut** (item 2; kept last, conditional). Built only if, after wave 1, the model's arithmetic is
  over 40 % of the SOI bench run; it moves last bits, so it comes with its oracle (dual numbers seeded at the same cut,
  compared with `==`) and with re-pins inside ngspice's tolerance. Otherwise it is argued out in `verification.md`.

### AO-P5: convergence and accuracy (items 6 to 10)

- **AO-60 Floating body** (item 6): the operating point and the two sweeps of `pd.msl` with `vg.dc=0.8` SHALL end
  where ngspice's do, by a rule of the continuation that names no circuit; a cell holds it.
- **AO-61 Reads between two points** (item 7): pass through the point solved inside the step (Q4).
- **AO-62 Simplex** (item 8): a restart counts as progress only above the simplex's own stopping tolerance (decided).
- **AO-63 Two slopes** (item 9): compared with finite differences at a tight `reltol`; a wrong slope is repaired first.
- **AO-64 PSS with a state that holds a time** (item 10): confirmed on a BJT, `jfet2`, HiSIM2 and the lossy line, then
  repaired by one rule for such states.

### AO-P6: diagnosis and upkeep (items 11 to 14)

- **AO-70 Reads that are 0 by definition** (item 11): a warning at `check` (Q5).
- **AO-71 `CancelToken`** (item 12) is read between the stages of elaboration and while `rustc` runs.
- **AO-72 The `session` target** (item 13): profiled, under 10 minutes on two cores; the cache bound lowered to what
  one whole run needs.
- **AO-73 Meyer and the graded junction** (item 14): written once, called by MOS1 and by the copies.

## Out of scope

| Left out | Why |
| --- | --- |
| The step control, the integration method, the Newton convergence rule | the user's, frozen; their cost is stated (7.9 and 1.65), not changed |
| Taking a solve's charges from its last iterate, as ngspice does, instead of evaluating at the solution | would save 18 % and moves every transient in its last digits: Q3, recommended no |
| A check of the safe operating area only when asked (`warn`), as in ngspice | a choice of the standard library, not of speed: AO-25 makes any reaction cheap instead |
| Device evaluation on a GPU, a warm start | future ideas of their own |
| BSIM4 below 2 times `BSIM4load` in instructions | needs tangents that share work across columns: another method (derivative-writer design §7) |

## Open questions for the user (six)

**Q1. Wave 1 with no change of the ABI?** Recommended: **yes**. All of AO-P1 and AO-P2 fits inside the contract; the
two ABI additions (AO-40, AO-41) wait for a measured reason. Example: after wave 1 the bench says the limit calls are
6 % of the BSIM4 run; AO-41 is then not built and the ABI keeps its form.

**Q2. Reopen stamps, limits and the host around the call, and keep the linear solver closed?** Recommended: **yes**
(table above). Example: factor and solve are 0.4 % of the BSIM4 run; removing faer's copies would not show.

**Q3. May a solve keep the charges of its last iterate instead of evaluating once more at the solution?**
Recommended: **no**. It is ngspice's own rule and would remove 260 000 of the 827 000 evaluations, but every transient
result moves in its last digits and the control was tuned on the exact charges. Example: `v(a1)` at 5 ns would change
around its sixth digit; some hundreds of pinned values with it.

**Q4. A read between two points (item 7): what bends?** Recommended: **the unknowns pass through the inside point;
a flow or an operating-point variable printed beside them is evaluated at the inside point when a row needs it; a
gradient stays straight and the Book says so**. Example: `I(r)` and `V(a)` of one printed row then agree; `d V(a)/d r`
of that row is the line between the two points.

**Q5. Reads that are 0 by definition (item 11): warn?** Recommended: **yes, one warning at `check`** (new `W` code),
for a flow probe of a branch nobody contributes to and for a `ddx` by a pair whose two potentials were limited apart.
Example: `i(R1.p, R1.n)` read in the parent prints the warning with the place, and still reads 0.

**Q6. Say in the Book what a run costs beside ngspice and how to trade it?** Recommended: **yes, one paragraph**:
at default tolerances a transient takes several times ngspice's steps and is that much closer to the answer; `--reltol`
is the knob. Example: 100 BSIM4 at `--reltol 1e-2`: 481 steps, a third of the time, error 2 mV against ngspice's 11.5.
