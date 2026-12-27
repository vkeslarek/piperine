# The derivatives of a generated device: design

Status: design, with a spike. No product code was written. Base: `8aea525b0`. Measured on 2026-12-26.
Written for the agent that implements it. The spike's tools and outputs are in `/var/tmp/lanes/sc-derivatives-design/`
(`tools/` holds the three scripts and the two Rust files they insert; section 5 says how each number was made).

## 1. The answer in short

Today the `terms` function of a device runs its whole block once per group of four derivative columns, in `RealDual<4>`:
10 times for `Mos2`, 11 times for `Vbic`. One such evaluation costs 35 to 45 us for `Mos2` and 88 to 103 us for `Vbic`
on the loaded machine of the spike (29.4 us and 73 us in `reports/run-time.md`). ngspice spends about 0.5 us on a whole
MOS2 load and about 2.5 us on a whole VBIC load, derivatives and stamps included.

Three facts explain the cost, in this order of weight.

1. **Most of what the block computes reaches no term.** Of the float operations one evaluation of the `Mos2` block
   executes, 11 to 17 % reach a term (135 to 242 of 1 220 to 1 400); for `Vbic` 29 % (601 to 623 of 2 100 to 2 180). The rest are
   the tangents that `ddx` asked for (`gm`, `gmb`, `gds`, the junction conductances). They are read by the `noise`
   function and by what the host observes, never by a term, yet `terms_block` carries them, because a tangent is bound
   in one statement with its value (`let pair = f$tangent(a, da)`), and the slice keeps whole statements.
2. **A dual number carries every column through every operation.** An operation that carries a tangent depends on 1.8 to
   2.4 columns on the path it runs (2.6 to 3.0 where the code is written once for every path seen), out of 38 and 42.
   The other lanes are zeros that are multiplied and added all the same, 4 at a time, 10 or 11 times over.
3. **The dual type itself is slow in this code.** One `RealDual<4>` pass costs 10 times one `f64` pass for `Mos2` (3.4 to
   4.4 us against 0.34 to 0.51 us): each real is 40 bytes passed by value through functions that are not inlined, and
   `chain` tests each lane against zero.

The design: **the tangents are written out as `f64` statements, one for each pair of an operation and a column the
operation depends on by structure, and nothing is computed that the function does not write.** The block is evaluated
once, in `f64`. The method is forward-mode differentiation by source transformation with static sparsity; the
transformation already exists in the tree for `ddx` (`piperine-ir/src/differentiate`, one column at a time), and the
design extends it to several columns that share the values.

The spike wrote exactly that code for both devices from recorded evaluations (section 5) and timed it:

| one evaluation of the block, values and every partial | `Mos2` | `Vbic` |
|---|---|---|
| today, 10 / 11 passes of `RealDual<4>` | 35 to 45 us | 88 to 103 us |
| written tangents, code written once for every path seen | 0.22 to 0.36 us | 0.85 to 0.98 us |
| ngspice, a whole device load (its own accounting, same minute) | about 0.5 us | about 2.5 us |

The partials are equal to today's as numbers in every entry of every record tried; the only difference in bits is the
sign of a zero (0 to 7 entries of 1 680 or 1 900). `rustc` needs 0.36 s (`Mos2`) and 0.48 s (`Vbic`) for the written
text of one path, against 1.4 s for today's `terms` of `Mos2`.

What this does not reach is in section 9. The largest item: the spike times the block alone; the frame traffic of
`terms` (reads, 50 writes, 241 partials each behind a `wanted` test), the six `limit` functions of a `Mos2` and the
solver's stamps are outside it, and for `Mos2` they are now the larger part.

## 2. Why 38 and 42 columns

A column is a read the function differentiates by (`FunctionPlan::slots`). The columns of the two devices, with the
number of float operations that carry each column's tangent in one evaluation (code written once over all recorded
paths) and the number of terms it reaches:

| `Mos2`, 38 columns | columns | operations each | what they are |
|---|---|---|---|
| pin potentials `d g s b drain source` | 6 | 0 to 2 | `g` and `b` are read only through the limits; the others through the two series resistances |
| branch flows `b0 b1 b2 b4 b6` | 5 | 0 to 1 | the unknown of a branch that may take a potential contribution; the partial is 1 |
| `ddt` rates `d0..d7` | 8 | 0 to 3 | the rate of each charge, added to a flow; the partial is 1 or the polarity sign |
| `last_accepted` values | 9 | 4 to 10 | the Meyer charges read the last accepted charge, voltage and half capacitance |
| limit results `limit0..limit5` | 6 | 256 to 308 for three of them, 0 for the other three on the paths seen | the limited `vds`, `vgs`, `vbs` and their reverse-mode twins |
| noise inputs | 4 | 0 to 3 | added to a flow; the partial is 1 |

| `Vbic`, 42 columns | columns | operations each | what they are |
|---|---|---|---|
| pin potentials | 11 | 7 to 37 | the seven series resistances and `vbe`, `vbc` |
| excess-phase states `xf1 xf2`, flows `b4 b7` | 4 | 1 to 11 | |
| `ddt` rates | 8 | 2 to 5 | the partial is the polarity sign |
| limit results `vbei vbex vbci vbcx vbep vbcp` | 6 | 30 to 206 | the six junction voltages |
| noise inputs | 13 | 1 to 2 | the partial is 1 |

So a `Mos2` has three columns that carry work on a path (six in the text, as the forward and the reverse mode each have
their own limit site), and a `Vbic` six, plus pins that enter linearly. The flows, the rates and the noise inputs are
reads added to a term once: 17 of the 38 columns and 23 of the 42.

Which could be one, or need none:

- **Nothing has to be merged.** A column costs what the operations that depend on it cost. With written tangents a rate
  or a noise input costs one or two statements, where today it costs a share of a whole pass of the block.
- The three pairs of limit sites of `Mos2` (`limit0`/`limit2`, `limit1`/`limit3`, `limit4`/`limit5`) are exclusive by
  mode, and ngspice has one variable for each pair. They are six sites because `mos2.msl` writes six `limit`s. Writing
  the model with three is a change of the model, not of the generator, and it would halve the columns of the channel
  statements after the mode is chosen. It is not needed for the numbers above (the reverse mode was not visited by the
  spike's records: see section 9).
- The partial of a term by a flow, a rate or a noise input is the constant 1 or a param. The shape could declare such a
  partial as a constant and the solver could stamp it once. That is a change of the shape specification
  (`docs/abi`), it saves stores and no arithmetic, and this design does not make it.
- **The declared partials are wider than the structure.** `Mos2` declares 241 partials and `Vbic` 458
  (`FunctionPlan::partials`, from `ReadSet::partials`). The structure over every path the spike saw has 92 and 114
  non-zero entries. The plan follows a value through a struct or a tuple as a whole: every field of `VbicBias` is taken
  to reach every field of the result of `branch_values`. The 23 terms that "depend" on each of 17 columns of `Vbic` are
  that, not physics. Section 6.6 says what to do with it and why not in the first step.

## 3. The methods, the crates, and which one this is

The user asked whether an existing crate, or its method, can be used. The answer for each method and tool, with the
constraints that bind: generated code links only `piperine-abi` and the embedded runtime; no crate enters without the
user's word; the product compiles generated code with the user's stable `rustc`.

| method | what it is | verdict here |
|---|---|---|
| forward duals by operator overloading | a number type that carries value and tangents; what `RealDual<N>` is today, and what `num-dual` (MIT OR Apache-2.0), `autodiff` (MIT OR Apache-2.0), `dual_num` and `hyperdual` (MIT) provide | It is the mechanism that is slow here. A crate would replace 700 lines of `runtime/real.rs` we already have, and none of them knows that 80 % of the lanes are zero by structure. Saves nothing. |
| sparse forward duals, sparsity found while running | a dual that holds a short list of (column, tangent) | Spiked (section 5): 16 to 22 us for `Mos2`, twice as fast as today and 60 times slower than written tangents. Rejected by the number. |
| forward mode by source transformation, static sparsity | derivative statements written beside the value statements, only where the structure says non-zero | **The chosen design.** It is what `piperine-ir/src/differentiate` does for `ddx`, and what ngspice's own MOS and VBIC files are by hand or by ADMS. |
| reverse mode (adjoint), by tape or by source transformation | one backward sweep per output; `ad_trait` and `echidna` (both MIT OR Apache-2.0) offer forward and reverse | Counted on the recorded evaluations: with sparsity, reverse needs 161 to 576 adjoint statements where forward needs 301 to 586. No gain worth a backward sweep, which needs every intermediate kept and does not follow a `break` or an early `return` as written. A tape at run time allocates and is slower still. Rejected. |
| symbolic differentiation with common subexpressions | expression trees differentiated and shared | A statement-level forward transformation over `let`s is the same thing with the sharing given by the source's own `let`s. `symbolica`'s licence is not a standard open one; not considered. |
| compiler-level, Enzyme (`std::autodiff`) | LLVM differentiates the optimized code | Needs a nightly `rustc` built with Enzyme. The product compiles with the user's stable compiler. Not available. |
| OpenVAF's way for Verilog-A | from its publications: derivatives are generated at compile time on its SSA form, of any order, only for the unknowns each value depends on, and the derivative code shares the value's expressions | The same method as the chosen one. OpenVAF is GPL-3.0: only its papers and slides were used, as a description of the method; no code of it was read. |

Ideas taken, and from where:

- From ngspice's device files and from the published description of OpenVAF: differentiate by what a value depends on,
  share the value's subexpressions, never compute a derivative nobody reads. Sections 6.1 and 6.3.
- From sparse-Jacobian practice (column compression by colouring, as `ad_trait` and others describe for dense duals):
  it was evaluated as the cheap alternative, and it is not enough: with exact structure a row has up to 8 columns, so
  one dense pass of width 8, and one dense `RealDual<4>` pass already costs 3.4 us for `Mos2`.
- From `num-dual`'s hyper-duals: nothing is needed; a second derivative here is the same transformation applied to the
  statements the first one wrote (section 7).

No source of any of these crates was read for this document; the verdicts rest on what the methods are and on the
spike's numbers. No dependency is proposed.

## 4. The candidates

Work is in float operations of one evaluation; "values" is the block's value statements that reach a term (242 for
`Mos2`, 601 for `Vbic`), "all" what runs today (about 1 400 and 2 100).

| candidate | work for one evaluation | text and `rustc` | accuracy | verdict |
|---|---|---|---|---|
| today: `RealDual<4>`, one pass per 4 columns | all x 5 (value + 4 lanes) x 10 passes; measured 35 to 45 us and 88 to 103 us | the block once in generic form, instantiated for `RealDual<4>`; `terms` of `Mos2` 1.4 s of `rustc` | the reference | too slow by 100 |
| the same, groups with no wanted partial skipped | saves passes only where the caller wants few partials; a Newton iteration wants all | none | equal | does not help the iteration |
| the same, columns compressed by colouring | one or two passes of width 8: about 7 us and 16 us | same | equal bits | 5 times better, 20 times short |
| one pass of a dual with a run-time sparse list | all x merge of two short lists; measured 16 to 22 us (`Mos2`) | one more runtime type | equal bits (measured) | rejected |
| **scalar tangents written where structure says non-zero** | values + 744 to 945 tangent operations (`Mos2`), 936 to 998 (`Vbic`); measured 0.22 to 0.36 us and 0.85 to 0.98 us | about 3 lines of `f64` per value line; 0.36 s and 0.48 s of `rustc` for one path | equal as numbers; the sign of a zero can differ | **chosen** |
| reverse mode per output | 161 to 576 adjoint operations after the values, plus the stores of the intermediates | a second, reversed copy of the block | rounds otherwise (sums in another order) | no gain; rejected |
| mix: local derivatives of each function, chained at the call | greedy best choice of local seeds on the recordings: 510 -> 438 and 586 -> 514 operations | a Jacobian function per function | rounds otherwise where a seed's tangent is not +-1 | 12 to 14 % of the tangent work, which is a third of the evaluation: under 5 %. Rejected. |
| four instances of one body in one SIMD register | at best the values 2 to 4 times faster | the block in a vector type; an entry of the ABI that takes several instances | equal | Instances take different branches; it needs an ABI change. Not now. |
| a values-only function beside it | saves the tangent part, a third of the evaluation, where no partial is wanted | the block's text once more | equal | Not generated: it adds a third to the text to save a third of some calls. The `wanted` test stays at each write. |

## 5. The spike

### 5.1 How it was made

1. `piperine run` (the release binary of `sc-std-bugs`, copied) ran `mos2/inverter.msl` for 12 ns and
   `vbic/deck_diffamp_tran.msl` for 20 ns with a private cache. The cached library of each run was then replaced by one
   built from the same `design.rs` with lines added to `terms` that write the bytes of every read of chosen calls to a
   file (`tools/mkspike.py`, variant `dump`). The waveforms of the instrumented runs are byte-equal to the first runs.
   20 records of `Mos2` (both transistors), 40 of `Vbic` (the six instances of the variant with `td`).
2. A second variant of the same `design.rs` (`replay`) is a program that reads the records and calls `terms_block`
   itself: as today (the group loop of `RealDual<4>`, the values and the full Jacobian kept), once in `f64`, and once
   with a real that records every operation with its operands, its value and the place in the source it was computed
   at (`tools/traced.rs`).
3. `tools/tapegen.py` turns a recording into straight-line Rust in `f64`: the values, and for each operation one tangent
   statement per column it depends on, with the formulas of `RealDual` (`chain` with its test against zero, `combine`,
   `combine_known`). Two structures were written:
   - *path*: the columns the operation depends on in that recording;
   - *written once*: the union, by place in the source, over all the recordings of the device, closed over operands:
     what code generated once has to carry. Where an operand on this path has no tangent for a column that the place has
     on another path, the statement multiplies by a zero that the compiler cannot see (read from an argument).
4. Each generated function is run on the record's reads and compared with today's values and Jacobian bit by bit, then
   timed: thread CPU time (`clock_gettime(CLOCK_THREAD_CPUTIME_ID)`), the least of 7 rounds of 12 batches of 4 000
   calls; today's loop and the `f64` pass were timed by the same clock just before and just after.

Compiled with `rustc --edition 2024 -C opt-level=2 -C debuginfo=1` against the cached `piperine_abi` rlib, the product's
flags, under `nice -n 19` in a 6 GB scope. The machine had a load of 7 to 12 on 12 threads; the times moved by up to
2 times between runs, so every range below is from runs in the same minute.

### 5.2 Run time

`Mos2`, records 0, 2, 3, 4 (three different paths), nanoseconds for one evaluation of the block:

| | record 0 | record 2 | record 3 | record 4 |
|---|---|---|---|---|
| today: 10 passes of `RealDual<4>` | 34 900 to 43 400 | 36 300 to 43 900 | 36 900 to 40 600 | 41 100 to 45 100 |
| one `RealDual<4>` pass | 3 400 to 4 200 | 4 000 to 4 200 | 3 600 to 3 900 | 4 200 to 4 400 |
| one `f64` pass of today's block | 342 to 402 | 425 to 445 | 395 to 436 | 471 to 513 |
| one pass of the run-time sparse dual | 17 300 | 20 700 | 16 300 | 21 700 |
| values that reach a term, straight line | 160 | 186 | 136 to 145 | 199 to 211 |
| written tangents, path structure | 267 | 318 | 206 | 303 to 443 |
| **written tangents, written once** | **290** | **341** | **220** | **356** |

`Vbic`, records 0, 3, 10, 25:

| | record 0 | record 3 | record 10 | record 25 |
|---|---|---|---|---|
| today: 11 passes of `RealDual<4>` | 89 100 to 95 900 | 89 000 to 90 500 | 89 100 to 103 100 | 88 300 to 103 600 |
| one `RealDual<4>` pass | 8 200 to 8 300 | 8 100 to 9 400 | 8 000 to 9 100 | 8 000 to 9 100 |
| one `f64` pass of today's block | 1 750 to 1 790 | 1 870 to 2 160 | 1 820 to 2 150 | 1 820 to 1 970 |
| values that reach a term, straight line | 667 | 767 | 764 | 763 |
| written tangents, path structure | 816 | 963 | 963 | 962 |
| **written tangents, written once** | **845** | **979** | **981** | **977** |

ngspice 47 on the same decks in the same minute, with `.options acct`: `inverter` 0.0831 s of load time over 83 921
iterations, 0.99 us an iteration for two MOS2, a capacitor and two sources; `deck_diffamp_tran` 2.64 s over 80 068
iterations, 33 us an iteration for 13 VBIC and 8 small devices, about 2.5 us a VBIC.

The test of `chain` against zero costs nothing measurable: written without it the same code took 0.20 to 0.48 us
(`Mos2`) and 0.82 to 0.96 us (`Vbic`), inside the noise. It is kept (section 6.2).

### 5.3 Structure

| | `Mos2` (4 records) | `Vbic` (4 records) |
|---|---|---|
| operations recorded in one evaluation | 1 220 to 1 400 | 2 100 to 2 180 |
| of them reaching a term | 135 to 242 | 601 to 623 |
| carrying a tangent, path | 109 to 213 | 331 to 335 |
| columns per such operation, path: mean, most | 1.9 to 2.4, 6 | 1.75, 5 |
| run by code written once / carrying a tangent | 337 to 382 / 283 to 341 | 641 to 663 / 331 to 335 |
| columns per such operation, written once: mean, most | 2.6 to 2.8, 6 | 2.8 to 3.0, 8 |
| tangent statements, path / written once | 219 to 510 / 744 to 945 | 582 to 586 / 936 to 998 |
| partials not zero by structure, path / written once / declared today | 60 to 90 / 92 / 241 | 84 / 114 / 458 |

### 5.4 Results against today's

Values: equal bits in every record, every variant. Partials, of 1 900 (`Mos2`) and 1 680 (`Vbic`) entries of the full
Jacobian:

| variant | `Mos2` | `Vbic` |
|---|---|---|
| path structure | 1 900 equal bits in all four records | 1 679 or 1 680 equal bits; at most 1 differs in the sign of a zero |
| written once | 1 899 or 1 900 equal bits; at most 1 sign of a zero | 1 673 to 1 677 equal bits; 3 to 7 signs of a zero |
| either, without the zero test of `chain` | 6 to 31 signs of a zero | 5 to 30 signs of a zero |

No entry differs as a number, none became or stopped being a NaN.

Where bits can move, and why that is right:

- **The sign of a zero partial.** Today a lane that is zero by structure is still computed: `1.0 * da + 1.0 * 0.0`,
  `b * da + a * 0.0`, `0.0 - db`. With `da = -0.0` the sum with a `+0.0` gives `+0.0`; written out, the statement is
  `da`, which keeps `-0.0`; and `-db` of `db = +0.0` is `-0.0` where `0.0 - db` is `+0.0`. Both are the number zero.
  Reproducing the old sign would mean computing the products with the absent operand again, which is the cost being
  removed.
- **A NaN that today comes from a value that is not finite times a structural zero** (`inf * 0.0` in `combine`, which
  has no zero test). The written code has no such product and gives the number. No record showed one. This is the rule
  `chain` and `combine_known` already state ("an entry whose tangent is zero contributes nothing"), applied everywhere.
- Nothing else: each tangent statement is the same formula on the same operands in the same order as the lane of the
  dual it replaces.

### 5.5 `rustc` time

| compiled | lines | `rustc` user time |
|---|---|---|
| the inverter's `design.rs` as generated (356 KB; `Mos2`, 4 small devices, the runtime) | | 6.1 s (9.9 s when the machine was busier) |
| the same with the body of `Mos2::terms` cut off, so `terms_block` is never instantiated | | 4.7 s |
| the diffamp's `design.rs` as generated (523 KB, two `Vbic` variants) | | 11.0 s |
| the same with the body of one `Vbic` variant's `terms` cut off | | 10.6 s |
| written values of 4 `Mos2` paths / with their tangents | 2 064 / 6 375 | 0.53 s / 1.42 s |
| written values of 4 `Vbic` paths / with their tangents | 3 388 / 8 324 | 0.77 s / 1.90 s |

So the text of one path with its tangents compiles in 0.36 s (`Mos2`, about 1 600 lines) and 0.48 s (`Vbic`, about 2 100
lines): 0.22 ms a line. Today's `terms` of `Mos2` costs 1.4 s. A block written once holds every arm; taking three
times one path as its size (not measured: section 9), `terms` of `Mos2` would take about 1 s, no more than today.
`rustc` time of `terms` does not get worse; the other 4.7 s and 10.6 s are not this document's subject.

### 5.6 In the frame (step 0, `evaluation_bench`)

One call through `DeviceHandle`, frame traffic included, on the machine at load 9 to 14 (numbers move by up to 2 times).
`Mos2`: 86 reads, 46 writes, 225 partials. `Vbic`: 161 reads, 40 writes, 434 partials.

| | before step 1 | after step 1 (two runs) |
|---|---|---|
| `Mos2` `terms` | 36 866 ns | 7 299 and 10 872 ns |
| `Vbic` `terms` | 119 609 ns | 37 536 and 76 063 ns |
| `Mos2` `limit`, each | 289 to 556 ns | 129 to 594 ns |
| `Vbic` `limit`, each | 388 to 515 ns | 279 to 640 ns |

## 6. The design

### 6.1 What is generated

For a function that writes terms with partials (`terms`, `signals`, the input of a limit, a crossing):

- `terms_block` is a function over `f64`. It is no longer generic over `R: RuntimeReal`.
- Beside each `let` whose value depends on a column, one `let` per such column holds its tangent by that column:
  `let x = a * b;` then `let dx_28 = b * da_28;` and `let dx_32 = b * da_32 + a * db_32;`. A statement has no tangent
  statement for a column it does not depend on. The tangent statements stand under the same control flow as their
  statement: in the same arm, in the same loop, before the same `break`.
- A value that merges arms (`if`, `match`) has the union of the arms' columns; an arm gives the literal `0.0` for a
  column it lacks.
- The block returns the terms and the partials: the values as today, and for each declared partial the tangent of its
  term by its column (the literal `0.0` where the structure has none).
- `terms` reads the frame, calls the block once (twice for a body with affine terms: at the iterate and with the pins
  read as 0, as today), and writes each value and each partial behind its `wanted` test. There is no group loop.
- A statement, or a part of a statement, whose result nothing in the function reads is not in the function.

### 6.2 The rules of a tangent statement

The rules are those of `RealDual` in `runtime/real.rs`, one for one, so that the numbers stay:

| operation | tangent by a column, `da`/`db` the operands' tangents by it |
|---|---|
| `a + b` | `da + db`; with one operand lacking the column, the other's (`da`, `db`) |
| `a - b` | `da - db`; `da`; `-db` |
| `a * b` | `b * da + a * db`; `b * da`; `a * db` |
| `a / b`, `q` the quotient | `(1.0 / b) * da + (-q / b) * db`, the two factors bound once per statement; one product where one operand lacks the column |
| `a % b` | `da + (-(a / b).trunc()) * db` |
| `-a` and every one-argument function `f` with slope `s` (`exp`: the result; `ln`: `1.0 / a`; `sqrt`: `0.5 / result`; the rest as in `real.rs`) | `if da == 0.0 { 0.0 } else { s * da }`, `s` bound once per statement |
| `powf`, `rem_euclid`, `hypot`, `atan2`, `mul_add` | the two slopes of `real.rs`, each product behind the same zero test (`combine_known`) |
| `min`, `max`, `clamp` | the tangent of the operand the value rule chose, `0.0` where it lacks the column |
| `abs` | slope `1.0`, `-1.0` or `0.0` by the sign, as a one-argument function |
| `floor`, `ceil`, `round`, `trunc`, `signum`, `div_euclid`, a comparison | no tangent |
| `finite_or_zero` | the value and each tangent, or `0.0` for all, where the value or one of its tangents is not finite |

The zero test of `chain` is kept. It is semantics, not an optimization: `sqrt` of a value that is `0.0` with a tangent
that is `0.0` on this path has slope infinity and derivative zero.

### 6.3 Where it is written: `piperine-ir/src/differentiate`

The tangent statements are IR, written by the differentiation the IR already has, and the printer prints them as it
prints any statement. `Differentiation` today (`differentiate.rs`, 5 500 lines with its modules) does this for `ddx`:
it writes a tangent statement beside each statement a `ddx` depends on, under the same control flow, folds a zero as it
is built (`0 + x`, `0 * x`), differentiates a function into a tangent function (`functions.rs`), and gives a composite
a tangent of its shape (`shape.rs`). It does so for one `Variable` at a time; `of_block` runs one round per variable of
the block, and the rounds share the value statements.

Four extensions make it the generator of the partials.

**E1. A variable that is a read.** `Variable` gains `Read(ExpressionRead)`: the derivative by one differentiable read of
the body, as the plan knows it (`piperine_ir::ExpressionRead`, mapped to `PlanSource`). Against `Variable::Read`:
- a pin potential in `Expression::Probe { plus, minus }` has tangent `1.0` by the read of `plus` and `-1.0` by the read
  of `minus`;
- a branch flow, the result of a site (the result of a `limit`, the rate of a `ddt`, a `last_accepted` value, a noise
  input, an excess-phase state) has tangent `1.0` by its own read and none by any other;
- **`limit` is not transparent**: `Expression::Limit` is the read of the limit's result. (For `ddx` it stays
  transparent, §18 rule 3.) The partials of a limit's input by the pins are those of the limit's own function.
- every other leaf is a constant, as for `ddx`.

**E2. The rules of section 6.2.** `ddx` writes the quotient rule as `(da - q * db) / b` and its own forms of the chain
rule; they round otherwise than the dual's. The partials use the rules of 6.2. The rule set is an object the
differentiation holds (`TangentRules`, with the two instances `ddx` and `partials`), not a test on the variable in each
rule. Whether `ddx` may move to the same rules, so that one set remains, is question Q2.

**E3. A tangent function for several columns.** Today a call `f(a)` against one variable becomes `f$tangent(a, da)`,
which returns the value with one tangent, made once per function and per pattern of arguments that carry a tangent
(`GivenFunctions`, the `_` parameters). A block differentiated by k columns would call it k times and compute the
callee's values k times: for `Vbic`, whose whole model is the one function `branch_values`, 16 times.
The extension: one tangent function per function and per **lane pattern**, where a lane is one column of the caller
and the pattern says, for each lane, which float parts of which arguments carry a tangent. It is written by one round
per lane over the callee's body, as `of_block` does for a block, so the values are computed once; it returns the value
and one tangent per lane. Lanes are numbered by first use, so two calls whose arguments depend on different columns
in the same pattern share the function. The single-lane function of `ddx` is the pattern of one lane.

**E4. Zero by part.** `Tangent` is `Zero` or `Of(expression)` for a whole value. A struct with one float field that
depends on a column has a tangent for the column, and reading another field of it gives a tangent that is zero only
at run time. `VbicBias` has 18 fields, each depending on one or two columns: without this, every statement of
`branch_values` carries all 16 lanes (section 2's "declared" structure) and the gain for `Vbic` is lost.
The extension: `Tangent::Of` carries, beside its expression, which float parts are zero by structure (a mask over the
parts of the shape, `TangentShape`'s order). A part read of a zero part is `Tangent::Zero`. The mask of a struct, tuple
or array literal is built from its parts'; of an `if` or `match`, a part is zero when it is zero in every arm; of a
call, from the tangent function's result, which is known when the function is written; of a parameter, from the lane
pattern (E3); of a local assigned in a loop, the fixed point over the loop's body. An array whose elements are not
written out one by one, and an enum, have one bit for all their parts: correct, less sparse.

What is not extended: the walk over statements, loops, `break`, `continue`, early `return`, assignment, closures and
dispatch (`statements.rs`, `forward.rs`, `dispatch.rs`) is used as it is, once per column.

### 6.4 Where the result is kept: a side table of the body

Elaboration already calls `Differentiation::of_block` for the `ddx` of an `analog` block
(`piperine-language/src/elaboration/analog/partial.rs`). After it, a second call writes the partials:
`Differentiation::of_partials(builder, locals, statements, roots)`, where a root is an expression a term is made of and
the columns are the differentiable reads the block reaches. The roots:

- the value of each `Statement::Contribute` (the sums of a branch are built by the printer, `ContributionSums`);
- each input of a history site that is a term (the state of a `ddt`, the input of `last_accepted`, of a delay);
- the input of each limit, the value of each crossing and each readout the host observes (`signals`).

It returns the tangent statements, placed in the block beside their statements like those of `ddx`, and a table the
body keeps: `Body::partials`, a map from (root expression, read) to the expression of the root's tangent by that read,
absent where the tangent is zero by structure. No expression form and no statement form is added to the IR: the table
is the only new thing a reader of the `Ir` meets, and `Ir::check`, the printer and the parser of the IR text learn it.

### 6.5 The printer

- `ContributionSums` (`print/contribution.rs`) declares, beside each sum of a branch, one sum per column that some
  contribution to the branch has a tangent by, and after each contribution adds the tangent from `Body::partials`
  to it, under the same control flow. The equation of a switch branch (`d - drain - b0_potential_`, or
  `b0_flow_ - b0_flow_sum_`) has its partials by rule: `1.0` and `-1.0` by the two pins, `1.0` by the flow, minus the
  tangent sums.
- `TermsFunction` (`print/analog/terms_function.rs`) loses `GROUP`, `is_grouped`, `groups`, `values_of_first_group` and
  `partials_of_group`. `call` passes each read as `f64`. `derivative(w, slot)` names the block's partial output.
  The affine rule is unchanged: `at_zero_` is a second call of the same block.
- The block's result type is the terms array and the partials array. `BlockChunks` works on the text of the lines and
  needs no change; the bound on a run counts statements, and a block has about three times as many, so it makes about
  three times as many runs.
- `analog.rs`, `site.rs`, `limit.rs`, `observable.rs`, `history.rs`: every function that today seeds a `RealDual` and
  reads `.derivatives[k]` reads the partial output of its block instead.
- The slice (`slice_before` in `analog.rs`) reaches the tangent statements from the entries of `Body::partials` of the
  roots it holds, as it reaches value statements from the roots. Section 6.7 is about the parts it must stop reaching.

### 6.6 The plan and the ABI

**The ABI needs nothing.** The frame, `wanted`, `partial(p, value)`, the shape's list of partials are as they are.

The plan needs nothing in the first landing: `FunctionPlan::partials` stays the list of today, and a declared partial
whose tangent is zero by structure is written as `0.0`. This is deliberate. The list is the Jacobian's sparsity
pattern; a solver that orders its elimination by the pattern would round otherwise with a smaller pattern, and the
first landing must be checkable by equal records. Narrowing the list to the entries of `Body::partials` (241 -> about
a hundred for `Mos2`, 458 -> about 114 for `Vbic`) cuts the partial writes and the solver's stamps by the same factor;
it is step 8, on its own, with its own measurement, and it moves numbers in the last bits if the ordering moves.

### 6.7 Nothing dead: the slice by part

This is independent of everything above and is the first step, because it is small and it makes every pass of today's
code 2 to 3 times cheaper for a device whose model uses `ddx`.

`ddx` binds a value with its tangent in one statement: `let pair = f$tangent(a, da);` then `x = pair.0`,
`dx = pair.1`; and an `if` whose arms are such pairs. The `terms` function reads `pair.0`. The slice keeps the
statement, the statement reads `da`, and so the whole chain of tangent statements is kept: in `Mos2`, three tangent
copies of the channel current (52 lines of `terms_block` call a tangent function), none of which a term reads.

The rule: **a pair whose tangent part no statement of the slice reads is printed as its value.** The slice computes
which parts of a paired local are read; where only part 0 is, a call of a tangent function is printed as the call of
the function it is the tangent of with the value arguments alone, and an `if` or `match` of pairs as the same choice
over the first parts. The statements that fed only the dropped parts are then not reached and leave the slice.
For this the `Ir` must say, of a function, that it is the tangent of another and which of its parameters are values:
`IrBuilder` knows it while building (`tangent_function_given`) and the function's data gains that field.

After E3, the same rule covers the lanes of a tangent function for partials: a function of the body that reads only
some lanes of a call prints the call of the pattern with those lanes. The patterns a body needs are all made at
elaboration (one per function of the body that reads the call: `terms`, `noise`, `signals`).

### 6.8 What `RealDual` is left for

After steps 1 to 6 no generated analog function with declared partials uses `RealDual`. Two users remain until their
own steps: the partials by the reads of a gradient request (`FunctionPlan::read_partials`, printed by
`print/analog/read_tangent.rs`), and the hand-written devices of the fixtures. Section 7 and step 7.

### 6.9 HiSIM2 on the written path: tried, not kept (2026-12-27)

HiSIM2 is over the limit on tangent statements (104 302: its 81 functions are written once for each of 1 307 patterns
of lanes) and keeps the dual path. bed6387c1 wrote the block and the calls of 4 lanes or less, and called each wider
function once with `RealDual<8>`; it was reverted because `rustc` went from 15 s to 40 s. Measured on the HiSIM2 quasi
static twin (load average 10 to 12; `rustc` alone on the generated source; evaluation is one `terms` call):

| variant | Rust bytes | `rustc` wall | first run | `check` | evaluation / values alone |
|---|---|---|---|---|---|
| dual path, groups of 4 (kept) | 1 850 669 | 14.4, 16.0 s | 29.8 s | 4.9 s | 7.5 ms / 7.6 ms |
| written, wide functions at 8 lanes | 2 227 449 | 39.6, 45.4 s | 41.4 s | 1.9 s | 1.7 ms / 0.09 ms |
| written, every function at 8 lanes | 2 174 237 | 34.0, 30.6 s | 55.8 s | 4.5 s | not measured |
| dual path, one group of 16 | 1 825 851 | 15.7, 20.4 s | 31.1 s | 4.2 s | 21 ms / 21 ms |

`check` does not print a device: its spread is the load. The instances of the dual number are one width in each
variant, about 25 functions and 1.5 MB of machine code, the same as the dual path alone builds. What the written
variants add is the written block, and each called function a second time in `f64`. So no written variant can come
under the dual path's `rustc` time while it keeps a dual instance.

**Why one evaluation takes milliseconds** (counted under gdb, one `op` of the twin, dual path). One `terms` call
runs the block 9 times (33 differentiated reads in groups of 4), and each run calls `evaluate` 5 times: once for its
value and 4 times more for the `ddx` of `cgg`, `cgd`, `cgb`, which reach `terms` through the induced gate noise
current that `i(gate, source)` contributes, also with `coign` 0. That is 45 full evaluations where ngspice's `hsm2eval`
makes 1 (its whole load is 5.0 to 5.5 us a call: 10 to 11 ms of load time over 2 019 iterations). One `evaluate` makes 2
channel passes, 20 surface potential solves and 97 residual evaluations (4.3 iterations a solve; no loop runs to its
limit). The 5 calls are on the written path too. Open, in this order: what feeds only a noise source is not computed
in a large-signal call; the `ddx` of one call by several reads and its value are one call; a part a structural param
switches off goes.

**Where `rustc`'s time goes**: the written path adds 25 % of machine code (3.73 MB of `.text` against 2.97 MB) and 40 to
50 % of CPU time (1 / 8 / 16 codegen units, CPU seconds: 34 / 37 / 35 dual, 50 / 47 / 50 written; wall: 35 / 25 / 24
and 52 / 35 / 39). Its largest function is the written `evaluate` in `f64` (246 kB); the dual instances are 100 to
155 kB each. No one function carries the difference.

**The inner solves** (estimate, not measured). The model carries `Sensitivity` (5 reals) through its own Newton
iterations for the slope of each step, and our derivatives multiply every one of them: a `Sensitivity` operation on
4-lane duals is 25 reals. A solve whose iterations carry only the slope of its unknown, and whose derivatives are
taken once at the converged point by the implicit rule, would do about 4.3 iterations of 2 reals and one pass of 5
where it does 4.3 passes of 5: 2 to 3 times less arithmetic in the surface potential part. It changes the std model,
and it changes the last digits.

### 6.10 After 6.9: what was tried, and the split that is to be built (2026-12-27)

**What feeds only a noise source is not dead in `terms`.** A factor on a noise response (HiSIM2's `induced_sigma` on the
rates of its two noise nodes) is the partial of a term by that rate, which a noise analysis reads (ABI annex D). The rate
is a continuous pin, so ABI 7.2 has its partial wanted in every solve. The amended sentence is in
`/var/tmp/spec-closure/wave-sentences/derivatives.md` (decided for now by the coordinator, PARA REVISAO).

**Several `ddx` of one call as one call: built, measured, reverted.** One tangent function with a tangent for each
variable, in the rules of `ddx`, gave one call of `evaluate` in `terms` and in `noise` in place of five. A function with
K tangents is (1 + K) / 2 times the code of the shared one: HiSIM2's source went from 1.83 to 5.72 MB and `rustc` from
14-16 s to 58-69 s. The patch is `/var/tmp/lanes/sc-derivatives/item2-merged-calls.patch`.

**The `ddx` calls carry 66 % of the written text.** HiSIM2: 104 302 tangent statements, 35 882 with every `ddx` of the
model written as 0. That text is still 5.54 MB (150 bytes a statement) and 21-27 s of `rustc`.

**Written once, ddx included (limit on tangent statements lifted), load 11 to 13:**

| | tangent statements | Rust bytes | `rustc` wall | dual path: bytes, `rustc` |
|---|---|---|---|---|
| HiSIM_HV1 | 59 346 | 9.35 MB | 59.5, 61.8 s | 1.62 MB, 20.1, 20.5 s |
| HiSIM_HV2 | 65 713 | 8.88 MB | 20.9, 29.7 s | 1.56 MB, 16.6, 18.8 s |

**The split (limit for HiSIM and BSIM4SOI: 30 s of `rustc` at this load, the noise arm included).**

1. A body's noise responses are its nodes whose contributions are noise sources and noise responses alone, and the rates
   of those nodes. The solver finds the same from the shapes, once at bind.
2. The large-signal block is written with the noise responses read as the literal 0 and folded, so that `sigma` and what
   feeds it alone, the `ddx` calls included, is not reached.
3. The noise arm is today's dual path of the body, one lane width, `#[cold]`: `terms` calls it where a partial against a
   noise response is wanted or a noise response reads other than 0. It is the one place the dual type stays in a written
   body, for the reason that it runs once an operating point and a written form of it is three times the code.
4. The solver says in each analysis by name whether it wants those partials (op, dc, tran, ac: no; noise, and a
   sensitivity through a noise response: yes); an analysis that does not say wants them.
5. Then the text: shorter local names, no repeated casts or parentheses, constants bound once, a tangent only passed on
   not bound again (`let dvalue$_0 = dvalue$_0;` is printed today), and nothing written that nothing reads.
6. The observables a written body reports (`cgg` and the rest) still need their `ddx`: their functions take the same arm
   or keep the dual path. Not decided.

### 6.11 HiSIM2's split, HiSIM_HV1 and 2 written: as built (2026-12-27)

**The written text of HV1 against HV2** (short look). HV1's source (9.35 MB) took about 41 s of `rustc` against HV2's 24 s,
23 s of it in thin LTO between the codegen units. Splitting HV1's longest run (25 766 lines, an `if` in an `else` arm is
not split) did not help. `-C debuginfo=0` took the written HV1 to 26 s and is what the device libraries are built with;
`lto=off` and 64 codegen units gave little or nothing and are not taken.

**The limits** on tangent statements: 200 000 for a block written whole (raised from 120 000 for BSIM4SOI, below), so HV1
(59 346; 79 558 with self heating), HV2 (65 713; 107 701 with self heating, first run 37 s, 1.4 GB) and BSIM4SOI are
written; a block with noise responses over 80 000 is written without them (HiSIM2, 104 302, of which 35 882 are left
without the `ddx` calls). The coupled lines (sum tangents) keep the dual numbers.

**BSIM4SOI written.** Why so many statements: 14 586 are in the tangent copies of its functions, the rest in the block.
2 899 of its 5 726 locals move with the same 15 columns, the 4 node potentials and 11 limited values the block picks its
inner voltages from (by mode, by `vbsusr`, by the body node), so each such local has 15 tangents. Nothing of the list of
optimisations shares them; taking the tangents by the inner voltages and chaining to the columns would be a new one and
was not built. It has no noise response, so it is written whole. On `nmos_transient_floating_body` (10 005 rows, load
average 7 to 9, debug host):

| | Rust bytes | `rustc` wall, peak | first run | second run | one `terms` |
|---|---|---|---|---|---|
| dual numbers | 3.0 MB | 17 s, 0.8 GB | 57 s | 19.5 s | 282 us |
| written | 33.9 MB | 58 s, 2.7 GB | 81 s | 11.2 s | 119 us |

The aim of 25 to 40 us of one `terms` is not reached.

**The split of HiSIM2** (`differentiate/noise_responses.rs`). A body over the limit is written again with its noise
responses read as 0: the history sites of `ddt` whose input is noise sources and responses alone. The block is then cut
by liveness (a statement that can fault stays; a call a `ddx` made faults where the function's own call does, which is
judged by itself), and a value read out of a tangent call nothing else reads is taken from the function's own call. A
noise source in such a block is its read alone: its density is computed by the noise function from the whole body.
`PartialCode::quiet` names the sites. The printer emits the written `terms` with a guard that goes to `noise_terms`
(`#[cold]`, the dual path of the whole body) where a partial against a response is wanted or a response reads other
than 0. The fused plan and the fault-free written block are not used for such a body.

The solver (`device/noise_response.rs`) finds the noise responses once per shape at bind (a private pin, or the output of
a term that names no pin, as the rates are since the elimination), and wants the partials against them, in equations that are not their own, only while `Assembly::want_noise_partials` is on (the noise analysis). No
sensitivity analysis was changed: `sens` asks for every partial. The reported observables (`cgg` and the rest) keep
their own functions.

Measured on the quasi static twin (load average 7 to 12):

| | Rust bytes | `rustc` wall | `evaluate` in `terms` | one `terms` | transient of 3.2 ns, second run |
|---|---|---|---|---|---|
| dual path (before) | 1.85 MB | 14 to 16 s | 45 | about 11 ms (of the run's difference) | 34.6 s |
| split | 6.35 MB | 43 s | 1 (value and partials) | 72 us | 18.1 s |

ngspice's load is about 5 us an iteration on the same deck (2 019 iterations). What is left is the arithmetic of the
inner solves (6.9, last paragraph). About 12 s of the second run is spent before the first step, on both sides.

### 6.12 A design the cache holds is neither derived nor written (2026-12-27)

The partials are derived and the text printed only on a miss. The key is made of what decides the text
(`piperine-transpile/src/design_digest.rs`): the IR before any partial, walked once as it serializes; the reads of a
gradient request; the print options; and the version of the code that writes it, the hash of the sources of
`piperine-ir`, `piperine-numbers`, `piperine-plan` and `piperine-transpile` (`build.rs`). The runtime, the ABI sources,
`rustc -vV` and the flags join it as before. The solver is not hashed: the only files of the printing crates that name
it bind a built design, which a test holds. The table file is written from the same inputs, so a changed table is a
changed key (FS-P4 AC 5).

A hit needs no written plan: the bodies planned from the IR as given have the printed reads and writes, and every
partial the reads allow, which the writing only narrows. So each printed module's shape is held to its plan once, at the
build (an entry that fails is removed), and the entry keeps one fact of the print the load cannot make again without
printing: the members no fused unit holds because their form does not print (`units`).

Measured (debug build of the host, whose printing crates are built at `opt-level=2`; `op`; load average 8 to 11):

| second run, s (median of 3) | load | check | elaborate | plan | print | lookup | library | total |
|---|---|---|---|---|---|---|---|---|
| resistor, capacitor: before | 0.19 | 0.11 | 0.02 | 0.00 | 0.00 | 0.05 | 0.07 | 0.45 |
| resistor, capacitor: after | 0.14 | 0.06 | 0.02 | 0.00 | 0 | 0.05 | 0.11 | 0.37 |
| BSIM4 (`min_0`): before | 1.45 | 0.67 | 1.11 | 0.59 | 2.16 | 0.10 | 0.14 | 6.24 |
| BSIM4: after | 1.33 | 0.78 | 1.34 | 0.56 | 0 | 0.15 | 0.11 | 4.27 |
| HiSIM2: before | 1.35 | 0.95 | 1.34 | 9.96 | 1.17 | 0.13 | 0.16 | 15.08 |
| HiSIM2: after | 1.05 | 1.12 | 1.23 | 1.08 | 0 | 0.20 | 0.14 | 4.83 |
| HiSIM_HV1: before | 1.24 | 0.87 | 3.45 | 0.79 | 5.52 | 0.24 | 0.12 | 12.25 |
| HiSIM_HV1: after | 0.98 | 0.78 | 3.50 | 0.39 | 0 | 0.17 | 0.11 | 5.96 |

What is left of a second run is the front end (load, check, elaborate) and the bare planning; neither is this design's.

## 7. Each feature

| feature | effect |
|---|---|
| `ddx` | Unchanged in its values and its rules. Its statements are differentiated by the partials' rounds like any statement, as a dual differentiates them today, so a term that reads a `ddx` has the right partials (a second derivative written out). Its dead tangents leave `terms` (6.7). |
| faults | A statement that can fault runs once instead of 10 times, with the same fault. A tangent statement adds no fault: an index, an `unwrap` and a division of integers are in the value statement, and a tangent reads the same place. The rule that a body that can fault runs at the iterate alone (`TermsFunction::faults`) is unchanged. `prepared_.raise(k)` stands in the value statements. |
| `limit` | The result of a limit is a read, with partial 1 to itself; the limit's function writes the partials of its input by the pins with the same mechanism. The six `limit` functions of a `Mos2` take 1.6 s of the inverter's 27 s of `terms` today and are not timed here. |
| loops, `break`, early `return` | Followed as written by `statements.rs`. The columns of a local assigned in a loop are the fixed point over the body (E4). A loop the elaborator unrolled is straight code. |
| arrays | An array local has one tangent array per column some element depends on. Element-wise zero parts only for an array literal read by constant index. |
| user functions | One tangent function per function and lane pattern (E3). Recursion: the pattern of the recursive call is the function's own; if it would differ, the union is taken until it does not (a fixed point over at most the number of columns). |
| closures and `fn` values | As `ddx` does today (`shape.rs`, `dispatch.rs`), one round per column; a form `ddx` refuses with `P0001` is refused the same way for a partial. This is the one place the new path can refuse what today's duals compute; step 3's test lists every such form over the corpus, and a form found there keeps the device on a diagnostic by name, never on a silent value. Q3 asks what to do if the list is not empty. |
| noise | A noise input is a read with partial 1. The `noise` function declares no partial: its block is printed in `f64` and keeps the `ddx` tangents it reads. |
| fused circuits | A fused unit calls the member's block and reads its terms; `print/fused/` prints no derivative of its own. It reads the block's new result type. To be confirmed at step 5 with the fusion tests. |
| gradients by params | `read_partials` are more columns (params, session parameters, reads of other bodies). They stay on today's path in steps 1 to 6: `ReadTangent` evaluates the generic block for them. They move at step 7, where the difficulty is that a param reaches the block through the prepared values, so `prepared_block` must give tangents too. |
| second derivatives where asked | A `ddx` of a `ddx` is another walk, as today. The partial of a term that reads one is one more round over those statements. Nothing asks for a second partial of a term. |
| the affine rule | Unchanged: the second evaluation with the pins at 0 calls the same block. |
| traces, records | Value statements; written once, not once per group (`traced` passes the empty buffer to the evaluation at 0 as today). |

## 8. Steps, each with its test

Each step is one or a few commits, builds alone and leaves the suite green. "Equal partials" means equal under `==`
with NaN equal to NaN; a difference in the sign of a zero is allowed and counted.

**Step 0. The bench that holds the number.** A `test = false` target `evaluation_bench` in `piperine-transpile`
(named on a `--no-run` line of `examples/buck/README.md`, as the guard requires): it transpiles the `Mos2` inverter and
the `Vbic` diffamp twins, binds one instance through `DeviceHandle`, replays recorded reads and prints, per device,
`GATE` lines with the nanoseconds of one `terms` call, frame traffic included, and of each `limit` function.
Test: the target builds; its first run records today's numbers in this document's section 5 as "in the frame".
This step also answers what the spike could not: what the reads, the 50 writes and the 241 `wanted` tests cost.

**Step 1. The slice by part (6.7).** Tests: (a) a print test in `piperine-transpile/tests/print`: the `terms_block` of
`Mos2` holds no call of a tangent function and the `noise` block holds them; (b) every twin of `mos1`, `mos2`, `mos3`,
`bjt`, `vbic` gives byte-equal records before and after (values and partials are untouched: only unread statements
go); (c) `evaluation_bench`: the `f64` pass of `Mos2` goes from about 0.4 us toward 0.2 us and today's `terms`
toward half. Report the gain (perf rule: each task's gain as it lands).

**Step 2. `Variable::Read` and the rule set (E1, E2), scalars and straight code only.** In `piperine-ir`. Tests, unit,
in `differentiate`: (a) for every operation and method of section 6.2, the tangent expression evaluated at the points
of `runtime/real.rs`'s own test table (`POINTS`, and the edge rows: `sqrt(0)` with a zero tangent, `powf` with exponent
0, `min`/`max` ties, a NaN operand) equals the lane of `RealDual<1>` bit for bit; (b) a probe has `1.0` and `-1.0` by
its pins; a limit's result is a read; (c) a statement that does not depend on a column gets no tangent statement.

**Step 3. Lanes and parts (E3, E4).** Tests: (a) a function called with two arguments that depend on different
columns is differentiated into one tangent function whose body computes each value statement once (count the
statements); (b) two calls with the same lane pattern share the function; (c) a struct of three fields, each by
another column, passed to a function that returns a struct: each result field has tangent statements only by the
columns of the fields it reads; (d) the same inside a loop and through an `if`; (e) over the std corpus
(`std/spice/**`), the list of forms `of_partials` refuses: expected empty, written into the test as the exact list.

**Step 4. `of_partials` in elaboration and `Body::partials` (6.4).** Tests: (a) `Ir::check` holds every entry to a
root and a read of the body; (b) the IR text round-trips the table; (c) for `Mos2` and `Vbic`, the number of entries
(expected near the spike's 92 and 114, more where the spike saw no path: assert the exact number once it is known)
and that no term of `Vbic` has an entry by `substrate` except the substrate resistor's.

**Step 5. The printer (6.5): `terms` and `signals` in `f64`.** The generic printing of `terms_block` is kept behind a
test-only setting of the printer for this step and the next, as the oracle. Tests: (a) for every std device the twins place, the library built both ways gives equal partials (definition above)
and equal bits in the values on recorded reads; the count of sign-of-zero differences is printed; (b) `PartialsCheck`
(the finite-difference verification of the ABI) passes for the new libraries; (c) the twins of the five device families
give byte-equal records; a record that moves is explained entry by entry as a zero's sign before it is re-pinned;
(d) `evaluation_bench`: `terms` of `Mos2` and `Vbic` in the frame, against step 1's; (e) the size ceilings of
`piperine-transpile`'s tests (bytes and bodies per device) are re-pinned to the new sizes, exactly, with the old ones
in the commit message; (f) the fusion tests.

**Step 6. The other functions with partials:** the input of a limit, a crossing, the history sites the host reads
(`print/analog/limit.rs`, `site.rs`, `history.rs`, `observable.rs`). Tests: as step 5 (a) to (c) for each kind, and
`evaluation_bench`'s `limit` lines.

**Step 7. Gradient reads.** `prepared_block` and the block give tangents by the params a gradient request names;
`ReadTangent` reads them. Tests: the gradient suites of `tests/e2e/gradients` byte-equal; the corner cases of
`piperine-plan/src/gradient/rounding.rs` unchanged. Then delete (section 10).

**Step 8. Narrow the declared partials to the structure (6.6).** Only after step 5 is on the branch and measured.
Tests: the shape of `Vbic` declares the number of step 4 (c); every twin stays inside its `ToleranceContract`; the
records that move are listed with their largest relative change. This step moves numbers; it needs the user's word
(Q1).

Order of gain: step 1 is worth 2 to 3 times on its own for models with `ddx`; step 5 is the factor of 100 on the block.

## 9. What this does not reach, and what the spike did not measure

- **The spike's code is straight-line, one function per recorded path.** The real block has the branches and the
  function calls of the model. Its values will cost what today's `f64` pass costs less the dead part: the measured
  `f64` pass is 0.34 to 0.51 us (`Mos2`) and 1.75 to 2.16 us (`Vbic`) with the dead part, the straight live values
  0.14 to 0.21 us and 0.67 to 0.77 us. Expect the real block between the spike's number and
  (today's `f64` pass + the spike's tangent part): **0.22 to 0.65 us for `Mos2`, 0.85 to 2.4 us for `Vbic`.** The upper
  ends would hold only if step 1 removed nothing.
- **"Written once" is the union over the paths the records took**, 20 calls of two transistors over 12 ns and 40 calls
  of six over 20 ns. The reverse mode of `Mos2` (`limit2`, `limit3`, `limit5`) was never taken. In the full text the
  channel statements after the choice of mode carry up to 6 limit columns instead of 3; the tangent part of `Mos2`
  (0.08 to 0.15 us of the 0.22 to 0.36) could double. The text of a block with every arm was taken as three times one
  path for the `rustc` estimate; not measured.
- **`Mos2` against the 2 times of ngspice.** ngspice: about 0.5 us for the whole load of a MOS2. Ours after this
  design: the block 0.25 to 0.65 us, plus `terms`' frame traffic (not measured; 58 reads, 50 writes, 241 partials),
  plus the `limit` functions (0.30 us a call today and 2.3 calls for each `terms` call, by the report's counts: 0.7 us), plus the solver's 241 stamps. **The block
  meets the target; a `Mos2` evaluation as a whole does not, until the limits and the frame are dealt with.** The limits
  fall under step 6 (same cure) and the partial count under step 8; what remains after them is the ABI's price per
  read and write, which step 0 measures and this design does not change.
- **`Vbic` against 2 times:** about 2.5 us in ngspice, so 5 us allowed; the block at 0.85 to 2.4 us leaves room for
  the frame and six limits. Expected to meet it. Its 458 declared partials, most of them structural zeros, are written
  and stamped until step 8.
- The evaluation the solver asks after each stage (`Assembly::push_stage`, a third of the diffamp's run) gets cheaper
  by the same factor but is still asked with every partial; whether it is needed is the solver lane's.
- The first-build targets (3 s for a simple device, 15 s for BSIM4) are not reached by this design: it keeps `terms`
  at or under its present `rustc` time and the other 4.7 s of the inverter's 6.1 s are elsewhere (the runtime, the
  prepared values, the limits, the shape tables). BSIM4 and HiSIM were not spiked.
- Devices with self-heating, with loops left in the block, with arrays of states, and the coupled lines were not
  spiked.
- In-frame time (a real `terms` call in a running transient) was measured only for today's code: 54 to 58 us mean for
  `Mos2` while its loop alone took about 43 us in replay under the same load.

## 10. What can be deleted

After step 6: `TermsFunction::GROUP`, `is_grouped`, `width`, `groups`, `values_of_first_group`, `partials_of_group`;
`RealDual::seeded_in_group`; the generic parameter `R` of `terms_block`, of the runs of `BlockChunks` and of the limit
and site blocks, with `argument_beyond_slots`, `names_the_real` and the `::<RealDual<N>>` turbofish; the note on the
2 MB of stack in `terms_function.rs`. After step 7: `print/analog/read_tangent.rs`'s `TangentCall` evaluations, the
`lift::<R>` methods of generated structs (`print/lift.rs`), the generic parameter of every user function printed for
analog code, and the test-only generic printing of step 5. `RealDual` and `RuntimeReal` then remain only if the
hand-written fixture devices use them; `piperine-device-fixtures` decides, and the embedded runtime loses
`runtime/real.rs`'s dual half (about 350 lines) and `WidthDual` if they do not.

## 11. Questions for a person

- **Q1. May the declared partials shrink to the structure (step 8)?** It cuts the partial writes and stamps by about
  2.4 times for `Mos2` and 4 times for `Vbic`, and it can move results in the last bits if the solver's ordering
  follows the pattern. The design lands everything else first with the pattern as it is.
- **Q2. May `ddx` take the dual's rules (section 6.2)?** Then one rule set remains. The values `ddx` gives would move
  in the last bit where the two forms round otherwise (the quotient rule). Default taken: no, two instances of
  `TangentRules`.
- **Q3. A form today's duals differentiate and the transformation refuses** (expected: none in std; step 3 (e) finds
  out). Keep the dual path for such a body, or refuse it by name? Default taken: refuse by name with an owner, since a
  second path kept for rare forms is a special case that never goes away.
- **Q4. The sign of a zero partial changes** in a few entries (section 5.4). Default taken: accepted, counted by the
  tests, never reproduced by computing the absent products.
- **Q5. Three limit sites instead of six in `mos2.msl`** (and the like in `mos1`, `mos3`, `mos6`, `mos9`, `vdmos`)
  would halve the channel's columns in reverse-capable text and halve the limit calls. It is a change of the std
  models, against their parity cells. Not part of this design; worth its own look once step 0 shows what a limit call
  costs.
- **Q6. `-C target-cpu`.** Not needed by this design (scalar statements; nothing to vectorize by hand). Left alone.
