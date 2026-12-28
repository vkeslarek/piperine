# The writer of the derivatives: only what the computation uses

Status: design with probes; no product code written. Base `sc-derivatives` 2afa0ed62. Measured 2026-12-27 on a loaded
machine, one P-core pinned. It continues `derivatives-design.md` (the written partials, built) and answers the brief
`next-fable-inner-derivatives.md`. Probe scripts, the probe patch and their outputs: `/var/tmp/lanes/sc-derivative-writer/`.

The user's rule: the `ddt` and `ddx` only of what the computation uses; a request from outside (command line, host) is a
use too, served by a function of its own, called only when asked, with no new compilation, never refused, never 0.

## 1. The answer in short

Two decks were run: BSIM4 v7 `bsim/bsim4_v7/trnqsmod_0` (transient, 80 400 calls of `terms`) and BSIM4SOI
`soi/bsim4_soi/nmos_transient_floating_body` (40 000 calls). "Model" is `terms_partials_block*` plus its helper functions.

| step | what | BSIM4, instructions a call of the model | SOI, one `terms` | code |
|---|---|---|---|---|
| today | | 30 100 (34 900 in the diagnosis, another run) | 162 us (119 us in the handover) | |
| 1 | the runs of a written block are inlined into it | **12 400, measured** | **52 to 59 us, measured** | 15 lines |
| 2 | nothing is written that no root of the function reads, by part | about 10 000, estimated | about 40 us, estimated, if no term of SOI reads a `ddx` (section 7) | 500 lines |
| 3 | the outside doors, each a function the library always holds | none at run time | none at run time | 600 lines |
| 4 | tangents by the inner quantities, where the count is smaller | 0 (counted: no gain) | about 25 us, estimated | 700 lines |

ngspice's `BSIM4load` is 4 850 instructions. After every step BSIM4 stays near 2 times that; section 7 says why.
The lines of code are estimates.
**Step 1 is the first session: it is a change of one attribute, it gives more than half of the whole gain, and no bit of
any record moves.** Step 2 is the second session. The brief's "share the `ddx` tangent of the same seed" is replaced by
step 2 for `terms` (section 3: no term of BSIM4 reads a `ddx`), and its "common subexpressions" is dropped (section 5).

## 2. Step 1: the interface between blocks

**Counted.** `BlockChunks` cuts a block at 200 statements into runs `terms_partials_block_<k>`, each `#[inline(never)]`,
which take and give back by value every variable alive at the cut. BSIM4 v7: 34 runs take 2 308 values and give back
1 433 on every call. SOI: 684 runs, 107 880 taken and 85 574 given back in the text (an arm runs part of them).

**Probe.** In the generated source of both libraries `#[inline(never)]` of those runs was replaced by
`#[inline(always)]`, the library rebuilt with the flags of its manifest and put back in the cache. Nothing else changed.

| | BSIM4 v7 before | after | SOI before | after |
|---|---|---|---|---|
| whole run, instructions (`perf stat`, user) | 35.49e9 | 33.67e9 (22 700 fewer a call) | 75.99e9 | 62.48e9 (337 800 fewer a call) |
| the block, instructions a call (share of samples) | 26 400 | 9 300 | not reliable | not reliable |
| the helpers, instructions a call (same) | 3 700 | 3 100 | | |
| one `terms`, frame included (timed inside the library) | 8.8 to 11.2 us | 4.5 to 4.8 us | 162 us | 52 to 59 us |
| `rustc`, wall and peak memory | 12.2 s, 744 MB | 11.9 s, 736 MB | 103 s and 70 s, 2.66 GB | 83 s and 71 s, 2.65 GB |
| library | 6.44 MB | 6.24 MB | 13.4 MB | 8.0 MB |

The records are the same file in both cases. They must be: no statement changes and Rust has no fast-math, so each value
and partial is computed by the same operations. The gain is larger than the 9 600 the diagnosis gave the interface:
in one function LLVM also removes the moves it made itself and sees the repetition between runs (section 5).
`perf record` lost samples on this machine, so shares of samples are given for BSIM4 only, where they agree with the
`perf stat` totals; for SOI only the totals and the timer are given.

**Design.** A run exists for `rustc`'s front end alone (a function of 200 000 lines is slow to check); at run time the
written block is one function. The rule: *the runs of a block that is only ever called in `f64` are
`#[inline(always)]`*: `terms_partials_block`, `terms_affine_block`, `signals_partials_block`. The runs of the generic
block that the dual numbers call (`terms_block` under `noise_terms` and under a gradient) and of `prepared_block` stay
as they are: a dual instance of one huge function was not measured. `RunFamily` in `print/analog/chunks.rs` gains the
attribute; the written printer asks for it.

Not chosen: printing the block as one function (the front end's time on 208 000 lines was not measured and is the
reason runs exist); a cut where few values are alive, or a struct passed by reference (they keep a call and a memory
round trip that inlining removes, for more code). No effect on small devices, which have no runs.

## 3. Step 2: nothing no root reads, by part

**What was found.** The diagnosis counted 5 700 instructions a call for the `ddx` values of BSIM4 and their partials
(second derivatives), and 27 of 62 helper calls that repeat a helper on the same argument. By the names of the written
code, BSIM4 v7 has 4 973 value statements, 9 513 tangents of values, 1 009 `ddx` tangents and 2 381 tangents of `ddx`
tangents: 19 % of the block is `ddx`. SOI: 11 408, 117 386, 3 905 and 43 205: 27 %.

In the source of `bsim4_v7.msl` every `ddx` stands in an operating-point `let` (`gm`, `gds`, `cgg`, `capbd` ...) or
feeds a noise strength. Probe: in the built library the `ddx` tangents of five central locals (`theta0`, `vth_base`,
`n`, `abulk0_raw`, `vgsteff`, 22 statements) were multiplied by 1.5, then by -1e6. The transient's records are the same
file both times. **No term of BSIM4 reads a `ddx` on this path: `terms` computes them and their second derivatives for
nobody.** Forcing the block to be written without its noise responses (`PartialCode::quiet`) does not remove them
(1 008 and 2 381 statements stay), so noise is not the cause.

The cause is the order of two passes. `Differentiation::of_block` expands `ddx` first: the value of a helper then comes
out of the pair its tangent function returns (`theta0 = f$tangent(a, da).0`). `with_partials` then writes one tangent
for each value and column it *depends on*, the `ddx` tangents included, whoever reads them; its roots are the terms and
also every observable `let`, since one table serves `terms` and `signals`. The printer slices what it prints by whole
statements, and a statement that binds a pair keeps both halves alive.

**Design.** `with_partials` is called once for each function that reads partials, on the block narrowed to that
function's roots **by part** before a tangent is written:

- `terms`: the roots are the addends of the contributions, the inputs of the history sites, the inputs of the limits
  and the crossings. No observable.
- `signals`: the readouts of the explicit nodes and the observable `let`s, which do read `ddx` values.

The narrowing is the rule the printer already has for the generic block (`print/analog/narrowing.rs`, design 6.7), moved
into `piperine-ir` as a pass over statements: a tuple `let` whose parts past the first nobody reads binds the value; a
call of a tangent function whose tangent nobody reads is the call of the function it is the tangent of; an `if` of pairs
is an `if` of values; a `let` nobody reads and that cannot fault leaves, with what only it read. It runs to a fixed
point with the statement-level `NoiseResponses::live`, which stays. `Body::partials` keeps the code of each function;
the printer takes the one of the function it prints. The same rule serves the user's "none for values used only in
conditions, checks, observables": such a value keeps its statement and gets no tangent, because no root's tangent
reads one.

**Bits.** None moves: every statement that stays is the statement of today, under the same rules.

**The brief's sharing by seed** (a `ddx` whose variable is the seed of a column reads the column's tangent) is then left
for bodies whose *terms* read a `ddx`, and for `signals`. It needs `ddx` to take the rules of the partials (the old
question Q2), which moves the last bits of every `ddx` value. It is not in this plan; step 2 prints the count that says
which bodies of the std would gain (section 8).

## 4. Step 4: columns, counted

The probe (`probe.patch`, in `LaneAnalysis`) marks each value *plain* when it is made of reads by `+`, `-`, a product
with a value that does not move, and a choice between arms; a product of two moving values, a division by one, a method
and a call make it *bent*. It then finds, by maximum flow, the least set of plain values that stands between the reads
and everything bent (a cut), seeds the tangents there instead of at the columns, and counts again.

| body | tangents of locals, by columns | by the least cut | the widest locals |
|---|---|---|---|
| BSIM4SOI | 45 239 | **21 004** | 2 899 locals: 15 columns, 7 inner quantities |
| BSIM4 v7 | 5 010 | 5 000 | 3 and 3 |
| MOS1 | 627 | 411 | |
| HiSIM2 without noise responses | 263 | 230 | |
| HiSIM2 whole | 1 008 | 1 422 (worse) | its code is in functions, which the probe does not enter |

So "about 7 combinations" is true for SOI by a count, and the brief's doubt about BSIM4 is confirmed: nothing to gain.
A first rule, "every plain combination is a seed", is wrong: it gives 108 026 for SOI (37 seeds a local) and 8 299 for
BSIM4. The cut is what makes it pay.

**Design.** After the forward analysis the writer builds the plain graph and its least cut. A candidate is a plain
value bound at the top level of the block, so that its own tangents by the columns are in scope at the end. The cut is
taken **only when its count is smaller: tangents of locals by the cut, plus the statements of the final chain, against
tangents of locals by the columns.** By the numbers above that takes it for SOI and leaves BSIM4, MOS1 and HiSIM2 as
they are; no size is written in the rule and no model is named. Below the cut the code is today's (plain values carry
their column tangents, a few hundred statements). Above it a lane is an inner quantity. Each root is chained once where
it is read, and each sum of contributions once at the end of the block: `d root / d column = Σ (d root / d q) · (d q /
d column)`. In a function the lanes are the caller's, so nothing changes there.

**Arms that pick a voltage by a sign.** `if vds >= 0 { a } else { b }` is plain. On the cut it is one inner quantity;
its tangents by the columns are written in the arms by today's writer and are those of the arm taken, so the chain is
right in each arm. The oracle (`written_partials`, reads drawn to cover both arms) must cover one such body.

**Bits.** Values do not move. The partials of a body that takes the cut move in their last bits (the same products, summed in
another order), so its Newton iterates and its records may move in the last digits. Re-pins allowed: the exact pins of
the twins whose body takes the cut, each still inside the `ToleranceContract` against ngspice; no tolerance is touched.
See question 1 for the oracle.

**Estimate.** SOI's tangent statements about halve: one `terms` from about 40 us to about 25 us, `rustc` from 70 s to
about 40 s. Not measured.

## 5. Slopes and partials: is there repetition to remove?

Counted in the text: of BSIM4's 13 341 computed one-line statements, 854 repeat an earlier text (6 %), nearly all
`1.0 / x`, the slope of a division; SOI 10 264 of 111 893 (9 %). Inside one function LLVM removes equal operations on
equal operands by itself, and step 1 gives it one function: part of step 1's gain beyond the interface is this. **No
common-subexpression step in the writer.** What LLVM cannot remove is semantics: 738 tests `if da == 0.0` in BSIM4
(6 323 in SOI), kept so that an infinite slope times a zero tangent is zero.

## 6. Step 3: the outside doors

Today two doors change the build, so asking after the session is open means a new compilation or a refusal:
`Session::with_observed` marks the `let`s the run prints and only those are carried, and a gradient request adds
`read_partials` to `terms`. `Session::read` of a `let` the run does not print is refused (`E0801`).

| door | the derivative it reads | function that serves it | today | after |
|---|---|---|---|---|
| CLI probe, measure, record, `Session::read` of a `let` (`gm = ddx(..)`) | the `ddx` value | `operating_point<g>`, at an accepted solution | carried only if printed at build; `E0801` otherwise | every `let` that can be carried is; a group is called only when one of its variables is read |
| the same, of an explicit node | its value | `signals` | same mark | always carried |
| `ac`, `noise`, `tf`, `pz`, `sp` on unknowns | the partials of `terms` | `terms`, partials `wanted` | as is | as is |
| `noise` | noise densities; partials against noise inputs | `noise`; `terms` or the arm `noise_terms` | arm only above 80 000 statements | as is |
| small signal of a `let` or an explicit node | its partials | `signals` (its own written code, step 2) | written with `terms` | its own code |
| `sens`, gradients, optimizer | partials against params | `terms` with `read_partials` (dual numbers over the generic block) | a build for each request | a function of its own, `gradient_terms`, always in the library (question 3) |
| checks, warnings, `abstol` | none | `check:<param>`, `d<k>.abstol`, events | as is | as is; a guard holds that their plans declare no partial |

Run-time cost of a door nobody opens: none; each is a function the solver does not call. The cost is `rustc`'s:
`operating_point` is values and first-order `ddx` in `f64`; `gradient_terms` is one dual instance of the generic block,
the one `noise_terms` already builds where a body has a noise arm. To be measured on BSIM4 and SOI against the 60 s
and 6 GB allowed, before it lands.

One test a door, on a small device whose term never reads the derivative (`i = k·v²`, `let gm = ddx(i, v)`, so
`gm = 2kv` and `d i / d k = v²`): the CLI probe and a measure of `gm` (`piperine-cli` `commands`); a record column
(`piperine-api` `records`); `Session::read("…gm")` of a `let` the run does not print, with the count of compilations
unchanged (`session`); `sens` and a gradient of `i` by `k`, and one optimizer run that recovers `k` (`analyses`,
`host`); the noise density of a device whose strength reads `gm`, against its closed form, and the `ac` phasor of an
explicit node (`analyses`). Each asserts the value against the closed form, not against 0, and that `terms`' code holds no `ddx`
tangent (the count of step 2).

## 6a. Step 3 as decided (2026-12-27): today's rule stays

A signal is compiled when the run asks for it (`--print`, a request's `print`, a record or measure over the table,
`StructuralOverrides::with_observed`); `Session::read` of a `let` that was not asked is `E0801`, whose message says how
to ask. Nothing is always carried, and nothing changes in the solver or in fusion. Sections 1 (row 3) and 6 above are not
built. The reasons, measured before any code (operating point, step-2 writer; "values only" is the build with every
signal printed and the partials of the readouts taken out of the generated source; `rustc` user seconds and peak memory,
machine loaded):

| model | nothing printed | every value, no partial |
|---|---|---|
| BSIM4 v7 | 16.4 s, 608 MB, 6.15 MB | 16.9 s, 705 MB, 6.62 MB (+3 %, +16 %, +8 %) |
| BSIM4SOI self heating | 19 to 24 s, 956 to 1005 MB, 6.79 MB | 27 s, 1180 MB, 7.30 MB (about +33 %, +20 %, +8 %) |

The bound was 25 %. Two more obstacles: the analog solver calls every `operating_point` function at each accept, so a
value always carried would need to be called on read; and a carried `let` leaves a digital instance out of fusion
(`ObservedLet`), because a fused unit holds no such function, so "always carried" would unfuse every digital module with a
named `let`, or those `let`s would still be refused.

Shipped libraries (`module-libraries`) must decide this again: there nothing can be compiled on request cheaply.

A print in a run that takes no partial still writes `signals_partials_block` in the library (it is not called): the
compile does not know the analysis, and a `CompiledDesign` built for a transient opens sessions of every analysis, so
leaving it out would need a second mark and a new build for a small-signal session. Left as it is: all 913 signals of SOI
cost 20 s and 1.3 GB. Gradients by params stay compiled on request (`read_partials`), as before.

## 6b. Step 4: where SOI stands after steps 1 and 2 (measured 2026-12-28, not built)

One `terms` of the SOI device (floating body transient, 40 000 calls, timed inside the library, one core pinned, machine
loaded): **5.4 to 5.6 us**, against 162 us before step 1 and 52 to 59 us after it; ngspice's is 3.6 us. `rustc` of the
design 11.6 s, 943 MB.

The least cut counted again on the narrowed block (the probe of section 4 over what `with_partials` writes now): of the
statements of the source that bind or assign, times the lanes of their locals, 12 880 by columns and 5 985 by the cut
(-54 %). The writer counts 29 853 tangent statements for that block; `terms_partials_block` of the printed source holds
24 730 statements, 21 674 of them tangents. Taking 54 % of the tangents, less a chain of some hundreds to a thousand,
removes about 40 % of the statements: **over the third the bar asks**. This is an estimate from counts, not a build.

It was not built in the session that measured it: it is the largest change of the writer, it moves the last bits of the
partials of the bodies that take the cut (re-pins of records), and its oracle (dual numbers seeded at the same cut and
chained in the same order) has to be written with it. What it can give is now about 1.5 us a call of SOI.

## 6c. The next step: what only a root reads, across a call (measured 2026-12-28, not built)

One `terms` of each large model beside ngspice 47, one transient deck each with one MOSFET, each run once on a machine that
other lanes and tests were loading (the times are upper figures, the instructions are stable). Ours: a timer inside the
library around `terms` for the time; the share of `libdesign.so` in the `perf` samples times the instructions of the run,
over the calls, for the instructions. ngspice: total analysis time over its iterations for the time (all of an iteration,
not the load alone), and the share of the model's symbols times the instructions of the run (`perf -c 1000`), over the
iterations.

| model | ours, us | ngspice, us | ours, instructions | ngspice, instructions |
|---|---|---|---|---|
| HiSIM2 | 75.6 | 5.9 | 635 000 | 7 100 |
| BSIM4 v7 | 3.3 | 2.1 | 30 000 | 5 300 |
| BSIM4 SOI | 7.2 (5.5 on a quieter machine) | 3.6 | 68 500 | 6 900 |
| HiSIM HV1 | 24.7 | 9.5 | 128 000 | 10 500 |
| HiSIM HV2 | 32.2 | 5.8 | 163 000 | 8 900 |
| MOS1 | 2.4 | 1.1 | 24 500 | 820 |

Where HiSIM2's time goes. It is the generated code: libm is 3 % of the samples under its frames, `memcpy` and the
allocator 3 %. The partials of `evaluate` run once per `terms`, and no value or tangent function runs beside them. The
counted entries for one `terms`: `channel_pass` 2, `drain_current` 2, `threshold` 10, `solve_potential` 16,
`poisson_residual` 83, and the operators of the model's `Sensitivity` struct (a value with the four derivatives ngspice
writes by hand) some 4 500, each written again with five columns. By entries times the lines of the function (a rough
weight: it ignores the branches not taken) those operators are about two thirds, `poisson_residual` one sixth; by samples
`Sensitivity * Sensitivity` alone is 27 %.

Cause one: step 2 does not cross a call. `RootNarrowing` runs on the block of a body; the function written for a call is
written whole (`PartialWriter::lane_function`): every field of the struct it returns, in every column of the union of its
lanes. `evaluate` returns nine `Evaluation`s (the value and eight columns), each with the whole `Channel`, `LeakCurrents`
and noise intensities, of which the terms read a few scalars; `noise_intensities` has its partials written (1 500 lines)
and no term reads them; what only `ddx` in a `let` reads (`slope_ids`, `von`, `vdsat`) is computed with its columns.

Cause two, of step 4: inside `evaluate` the columns are node unknowns (five below `channel`) where the inputs are the three
biases.

The cure of cause one: the demand of a call (which fields of the result, in which lanes) joins the key of the function
written for it, and the narrowing runs on the body of a function for that demand, by field where it now goes by the first
part of a pair. It is in `differentiate/` (the lane analysis, the writer, `RootNarrowing`), some 600 to 900 lines with
tests, and it can raise the number of functions of a source (the ceilings of `source_size.rs`). The gain is not measured:
it needs a demand analysis by field to count. It does not reach the second derivatives the terms do read, those of a
`Sensitivity` field used as a value (the Newton steps of `solve_potential`), so it alone should not be expected to bring
HiSIM2 to ngspice's figure.

## 7. What stays, and why

- **BSIM4 at about 2 times `BSIM4load`.** Ours writes one tangent statement for each value and column, about two
  tangent operations for each value operation with 3 columns, each one-argument function behind a zero test; ngspice's
  hand-written derivatives share factors across the three columns. The values are at par. Getting below 2 times needs
  another method (tangents that share work across columns), not a repair of this one.
- **The helpers** (3 100 instructions a call in BSIM4 after step 1; step 2 removes the repeated runs): separate
  functions, one for each lane pattern. Not inlined; not measured further.
- **Second derivatives where a term really reads a `ddx`** stay: they are entries of the matrix.
- **Outside the model, by the user's decision:** stamps, factor and solve, the host around the call, limit calls, step
  control; and the frame accessors, the `terms` frame and the thunks (11 300 instructions a call in the diagnosis).
- **HiSIM2 and the coupled lines:** HiSIM2's statements are in its functions, where step 4's probe does not count; it
  gains from steps 1 and 2 only. The coupled lines keep the dual numbers (sum tangents), untouched here.
- **SOI's `ddx` share (27 %)** was counted but not perturbed: whether a term of SOI reads a `ddx` is not established.

## 8. Steps, each for one implementer

1. **Inline the runs** (`chunks.rs`, the written printer). Tests by counts: in the printed library of BSIM4 v7 and of
   SOI, runs of a written block marked `#[inline(never)]`: 34 and 684 before, 0 after; every golden and every record
   byte for byte as before (no re-pin). Outside the gate, with the lane's scripts: instructions of the two runs
   (35.49e9 to about 33.67e9; 75.99e9 to about 62.48e9), `rustc` time and memory. Risk: a body whose written block is
   also called by a dual: the attribute follows the family, and a test holds that no such call is printed.
2. **The count, then the narrowing** (`piperine-ir/src/differentiate`, `body_partials.rs`, `written_terms.rs`). First
   the count alone, printed for every std twin: tangent statements written, and those a root of `terms` reads by part;
   and which bodies have a term that reads a `ddx`. Then the pass. Tests by counts: `ddx` tangents in the `terms` code
   of BSIM4 v7 from 1 009 to 0, its tangent statements from 17 041 to under 14 000, helper calls with a repeated first
   argument from 27 to 0; the oracle `written_partials` unchanged (`==`); records byte for byte. Risks: a fault inside a
   statement that leaves (only a statement that cannot fault leaves, as today); the writer runs once more for a body
   with readouts, and its time on SOI is to be measured with the count.
3. **The doors** (`piperine-plan/src/plan/observables.rs`, `piperine-api/src/session`, the solver's call of a group):
   the table of section 6 and its tests. Risk: `rustc` time of the always-carried functions; measure first.
4. **The least cut** (`lane_analysis.rs`, `partial_writer.rs`, a lane kind for an inner quantity beside `ReadColumn`).
   Tests by counts: SOI's tangents of locals from 45 239 to under 22 000, the widest local from 15 to 7 lanes; BSIM4,
   MOS1, HiSIM2 unchanged statement for statement (the cut not taken); the oracle on a body with a sign-picked voltage.
   Risk: the largest change to the writer; a root read inside an arm needs its chain in the arm.

Steps 1 and 2 move no bit. Step 4 is the only one with re-pins.

## 9. Questions for the user

1. **Step 4 moves the last bits of the partials of the bodies that take the cut, so the oracle cannot compare them
   with `==` to the dual numbers.** Recommended: keep `==` for every body that does not take the cut, and for those
   that do add one named relative bound to `ToleranceContract` (a few units in the last place), approved once.
2. **Carrying every `let` always changes §21 rule 6** ("a design pays for a variable only when a host reads it") into
   "pays at run time only": `rustc` pays always, and `E0801` goes for `let`s. Recommended: yes; it is what "never
   refused, no new compilation" asks.
3. **Gradients by params with no new compilation** need a function always in the library. Recommended: `gradient_terms`
   on the dual numbers first, since it reuses the instance `noise_terms` builds, and only after its `rustc` cost on
   BSIM4 and SOI is measured. Until then `sens` and gradients keep compiling for each request, which breaks the rule.
4. **Order:** recommended 1, 2, 3, 4. If SOI's speed matters more than the doors, 4 before 3.
