# Correctness review (T459)

Review of `git diff origin/main...HEAD` on `all-join`, read at 7d89d69d7. The places named below are unchanged at
a501b5d48, the newest `origin/all-join` at the end of the review.

"Confirmed" means a run showed it. Each confirmed fault marked *re-run* was run again with the binary of d4a7b45cb.
"Main" is the binary of `origin/main` of 23 Dec 22:40. No cargo command was run, no test was written and no code was changed.

## Counts

| Severity | Count | Findings |
| --- | --- | --- |
| High: silent wrong value, confirmed | 3 | A1, A2, A3 |
| Medium: valid program refused, confirmed | 4 | B1, B2, B3, B4 |
| To judge, by reading | 2 | C1, C2 |

| Finding | In main | In all-join |
| --- | --- | --- |
| A1 table of an array net | wrong value | wrong value |
| A2 compound assignment of an element | right | **wrong value** (regression) |
| A3 `ddx` past a compound assignment, in a function | wrong value | wrong value |
| A3 the same in an `analog` block | refused (`P0001`) | **wrong value** |
| B1 compound assignment under a condition | compiles | **refused by `rustc`** (regression) |
| B2 second `ddx` through a closure | checks | **refused, internal error** (regression) |
| B3 `where` of a hoisted placement | refused | refused |
| B4 struct named `S` or `Default` | compiles | **refused by `rustc`** (regression) |

Two shared modules are used by the programs below:

```
module Src(a: Electrical) { dc: f64 = 1.0; }
analog for Src { v(a) +> dc; }
```

## A. Silent wrong values

### A1. A transient table shows an element of an array net with a value of the future

*Confirmed, re-run. Also in main.*

- **Place**: `crates/piperine-api/src/recorder.rs`, `Column::Array`: the row between two steps clones the cell of the end of
  the step (line 489), and the column is in no `by_path` entry (line 185). The doc of `Probe::Array` in `probe.rs` states the
  assumption: "a change of one element names no element to a recorder".
- **Program**:

  ```
  module Clk(out clk: Bit = false) { }
  digital for Clk { on clk.changed() { clk <- !clk after 1n; } }
  module M(in clk: Bit) { signal s: Bit<u8> = 0; signal ar: [Bit<u8>; 2] = [0; 2]; }
  digital for M { on clk.rise() { s <- s + 1; ar[0] <- ar[0] + 1; ar[(s % 2) as usize] <- 100 + s; } }
  module Top() { signal clk: Bit; let c = Clk(clk); let m = M(clk); }
  ```

  `run ar1.msl --analysis transient --stop 6e-9 --print-step 5e-10 --print clk --print m.s --print 'm.ar[0]' --print 'm.ar[1]'`
- **Expected** (`ar[0]`, `ar[1]`): 0, 0 before 1 ns; 100, 0 from 1 ns; 101, 101 from 3 ns; 102, 101 from 5 ns.
- **Seen**: 102, 101 in every row from 0.5 ns to 6 ns. `m.s`, a plain net, is right in the same table.
- **Failing test**: in `crates/piperine-api/tests/records`, the rows of this program against the values above. By reading, the
  CSV, the plot, Python and the file recorder take the same column; one case for the file recorder is worth adding.
- **Fix**: hold a copy of the array's bytes per column and apply each change to it in time order, as `Net` and `Shaped` do.
  The engine already reports the element (`ObservedEvent::Change { element: Some(..) }`). Afterwards look again at
  `can_stream`, which refuses these columns for the same reason.
- **Delicacy**: medium. One crate; several paths read a column.

### A2. A compound assignment of an element reads the old value after its right side ran

*Confirmed, re-run. Regression against main.*

§1.5.12: `place op= value` is `place = place op value`, so the old value of the place is read before the right side runs.

- **Place**: `crates/piperine-transpile/src/print/statement.rs`, `assign_through_cells`: it writes `let operand_ = …;`, then
  the indexes, and reads the target only in the last line.
- **Programs**:

  | Code | Expected | Main | all-join |
  | --- | --- | --- | --- |
  | `let y = [q, 1.0]; y[0] += { y[0] *= 3.0; y[0] };`, q = 0.7, in `analog` | 2.8 | 2.8 | 4.2 |
  | the same in a function called by a reaction (`comp7.msl`) | 2.8 | 2.8 | 4.2 |
  | `let y = [n, 1]; let i = 0; y[i] += { y[0] *= 3; y[0] };`, n = 7 (`comp7.msl`) | 28 | 28 | 42 |
  | `let y = [1, 10]; let i = 0; y[i] += { i = 1; 5 }; y[0] * 100 + y[1]` (`comp8.msl`) | 106 | 106 | 115 |

  The last row stores 6 in `y[1]` by the expansion of the rule. It has a second reading, see "Question" below.
  A plain local and a tuple field do not go through this method and are right.
- **Failing test**: the first three rows, as runs, in `tests/integrated/`; and in `crates/piperine-transpile/tests/print` that
  the old value is read above the operand.
- **Fix**: when the assignment has an operator, read the cell into a temporary before the operand is computed. Keep the borrow
  of the cell after the operand, since the operand may write the same array.
- **Delicacy**: small to medium. The order must stay as it is for a plain `=`.
- **Question for the user**: §1.5.12 also says "with `place` evaluated once", which does not say whether the index is
  evaluated before or after a right side that writes the index. Main reads the old value at the first index and stores at the
  second. The fix above keeps the first three rows right under either answer.

### A3. `ddx` past a compound assignment whose right side writes the same local

*Confirmed, re-run for the `analog` form. The form in a function is also in main.*

- **Place**: `crates/piperine-ir/src/differentiate/forward.rs`, `assign_in_place` (line 1025): `flat_operands` writes out the
  statements of the right side before `place_read` reads the old value.
- **Programs**, v(a) = 0.7, the value being y + 3y:

  ```
  // comp6.msl
  fn f(q: f64) -> f64 { let y = q; y += { y *= 3.0; y }; y }
  analog for M { v(o) +> f(v(a)); v(d) +> ddx(f(v(a)), v(a)); }
  ```

  ```
  // c6.msl
  analog for M { let y = v(a); y += { y *= 3.0; y }; v(o) +> y; v(d) +> ddx(y, v(a)); }
  ```

  | Program | Expected o, d | Main | all-join |
  | --- | --- | --- | --- |
  | `comp6.msl` | 2.8, 4 | 2.8, **6** | 2.8, **6** |
  | `c6.msl` | 2.8, 4 | refused (`P0001`) | **4.2**, **6** |

  In `c6.msl` the value itself is wrong too, and only because a `ddx` reads the local: without the `ddx` it is 2.8. The same
  derivative goes into the Jacobian of a device that calls such a function, by reading.
- **Failing test**: both programs, value and derivative, beside the `ddx` runs in `tests/integrated/`; and in the tests of
  `piperine-ir` that the read of the place comes before the statements of the right side.
- **Fix**: when there is an operator, hold the read of the place as the first operand, before the right side is written out.
- **Delicacy**: high (Opus). The tangent of the old value must be held with the value, and a zero tangent must stay zero.

## B. Valid programs refused

### B1. A compound assignment under a condition, to a local nothing else reads

*Confirmed, re-run. Regression against main.*

- **Program** (`c2.msl`, reduced):

  ```
  module M(a: Electrical, b: Electrical, o: Electrical) { p1: f64 = 2.0; n: i32 = 3; }
  analog for M { let x = v(a); if p1 > 1.0 { x *= v(b); } for i in 0..n { x += 1.0; } v(o) +> v(a) * v(b); }
  ```

- **Expected**: o = v(a) v(b). **Seen**: `error: rustc refused the generated source`, `cannot find value p1 in this scope`.
  With `x = x + 1.0`, or with x read later, it compiles.
- **Place**, by reading: `crates/piperine-ir/src/model/reading/dependencies/walk.rs` (line 284) and `walk/roots.rs`. The
  sources of a statement that can fault leave out the old value a compound assignment reads, while `slice_before` in
  `crates/piperine-transpile/src/print/analog.rs` keeps the statements that wrote it. So the function takes no argument for
  what those statements read.
- **Failing test**: this program compiles and runs; in `piperine-ir`, the sources of the loop hold the param `p1`.
- **Fix**: join the sources of the place to `evaluated` when an `Assign` has an operator.
- **Delicacy**: small. It can widen the reads of a function, so golden texts may move.

### B2. A second `ddx` of a function that calls a closure it holds

*Confirmed. Regression against main, whose `check` accepts the program (the value was not run).*

- **Program** (`clos.msl`): `fn f(x: f64) -> f64 { let c = |z: f64| z * x; x * x * c(0.5) }` with
  `v(o) +> ddx(ddx(f(v(a)), v(a)), v(a));`. `Option::map` with a closure fails in the same way.
- **Expected**: f = x^3 / 2, so 3x = 2.1 at 0.7. **Seen**: `P0004 internal error: the differentiator has no rule for a local
  whose tangent was not written`. Order 1 checks; so does the closure called where it is written, or bound in `analog`.
- **Place**, by reading, not traced to one line: `crates/piperine-ir/src/differentiate/`, the second round over a tangent
  function (`functions.rs`, `need.rs`), whose dispatched closure binds its captures and params in `call_through` of
  `dispatch.rs`. The refusal is raised in `forward.rs` (`TANGENT_NOT_WRITTEN`).
- **Failing test**: the program, its value 2.1; one more with `Option::map`.
- **Fix**: give the locals that `call_through` binds their tangents in the round over a tangent function as in the first one.
- **Delicacy**: high (Opus).

### B3. The `where` of a hoisted placement is judged at the default of a key param

*Confirmed, re-run. Also in main. This is the suspicion on `default_bindings`.*

- **Program** (`w4.msl`):

  ```
  module Gain(x: f64) -> f64 { k: f64 = 9.0 where k > 4.0; x * k }
  module Mid(a: Electrical) { n: usize = 2; g: f64 = 1.0; signal t: [Electrical; n]; }
  analog for Mid { i(a, gnd) +> Gain(v(a, gnd)) { k: g * (n as f64) }; for j in 0..n { i(t[j], gnd) +> v(t[j], gnd); } }
  module Top() { signal x: Electrical; let m = Mid(x) { n: 5 }; }
  analog for Top { i(x, gnd) +> -10.0; }
  ```

- **Expected**: k = 5 and x = 2. **Seen**: `E0317`, "the `where` of the param `Mid.Gain#[0].k` is false for the value 2.0".
  The same with `--param m.n=5` (`w6.msl`) and with a param of the top, `--param Top.n=5` (`w8.msl`).
- The reverse, a default that meets the `where` and a given value that does not (`w5.msl`), is refused when the run starts. So
  no silent value was found here. A child placed with `let` does not reach this code. A const generic key was not judged.
- **Place**: `crates/piperine-language/src/elaboration/structure/deferred_where.rs`, `default_bindings`, the frame with no
  parent: it binds every plan to its default, over a key the frame has already bound.
- **Failing test**: `w4.msl`, `w6.msl` and `w8.msl` in `crates/piperine-language/tests/elab_structure`; `w5.msl` stays refused.
- **Fix**: skip a plan whose param the bindings already hold.
- **Delicacy**: small.

### B4. A struct named `S` or `Default` does not compile

*Confirmed, `Default` re-run. Regression against main.*

- **Program** (`s2.msl`): `struct S { u: f64, w: f64 }`, `fn g(q: f64) -> f64 { let y = S { u: q, w: 1.0 }; y.u * y.w }`,
  `v(o) +> g(v(a));`. `s4.msl` is the same with `Default`.
- **Expected**: 0.7. **Seen**: `rustc` refuses the generated source: `E0109`/`E0574` for `S`, `E0404` for `Default`.
- **Place**: `crates/piperine-transpile/src/print/lift.rs` line 114 (`pub fn lift<S: runtime::RuntimeReal>(self) -> {name}<S>`)
  and `types.rs` line 686 (`impl Default for`). User type names share the scope of the names the printer writes itself.
- `Vec`, `Fault`, `String`, `Rc`, `RuntimeReal`, `RealDual`, `WritePosition`, `Integer`, `Box`, `Self_`, `T`, `R`,
  `FunctionFrameLens`, `Clone` and `List` were tried in one program and give the right value.
- **Failing test**: both programs, in `crates/piperine-transpile/tests/compile`.
- **Fix**: name the type parameter with a generated name (`Text::generated`) and write `std::default::Default`; or add both
  words to `RESERVED` in `print/text.rs`.
- **Delicacy**: small; golden texts move.

## C. To judge, by reading only

- **C1.** `crates/piperine-api/src/batch/optimize.rs`: a candidate whose objective margin is no number, with every constraint
  met, is ranked in the feasible class with the score minus infinity. A search where every candidate is so could then report
  one as its best. It needs a run through the host. Test: an optimize whose only objective is never written.
- **C2.** `accepted_flow` gives `None` for a term with a delay, a `last_accepted` or a convolution. What `--print 'i(..)'` shows
  for such a branch was not tried.

## Fix tasks, and what can run in parallel

| Lane | Findings | Files | Who |
| --- | --- | --- | --- |
| 1 | A1 | `piperine-api/src/recorder.rs`, `probe.rs` | Sonnet, then an Opus verifier |
| 2 | A2, B4 | `piperine-transpile/src/print/{statement,lift,types,text}.rs` | Sonnet |
| 3 | B1 | `piperine-ir/src/model/reading/dependencies/` | Sonnet |
| 4 | A3, then B2 | `piperine-ir/src/differentiate/` | Opus |
| 5 | B3 | `piperine-language/src/elaboration/structure/deferred_where.rs` | Sonnet |

The five lanes own different files. Lanes 2 and 3 can both move the golden texts of the transpiler: re-pin after both are
merged. The programs named above are in `/var/tmp/lanes/review-correct/`, which is not kept.

## What was checked and holds

- **Analog, random programs against a Python model**: values, `ddx`, the AC gain and its derivative, `ddt` and a delay, for seeds
  1, 100 to 126, 300 to 324 and 330 to 335; the last six also compare `sens`. Every difference was traced to A2, A3, B1, B2 or
  a fault of the generator.
- **Digital, random integer programs of up to 130 bits against a Python model**: seeds 1 to 30, final values and rows. The
  differences were A1; the refused programs were faults of the generator.
- **By hand**: params derived from others under `--param`, sweeps of one and two axes and Monte Carlo; noise densities that read
  reassigned locals; the order of a compound assignment of a plain local.
- **Read, no fault found**: most of the diff of `piperine-ir`, `piperine-plan`, `piperine-transpile`, `piperine-solver`, the
  digital solver, and of `piperine-api` the batch and the session.

## What was not covered

- **Force and release, `run_until`, continued transients and the optimizer were judged by reading only**: the CLI does not
  reach them and no Python wheel of this tree exists.
- Fused units were not run: no option of the CLI turns fusion on or off.
- Not read: in `piperine-ir`, `check/traits`, `check/wide_data` and the widening; in `piperine-plan`, `fusion/frames.rs` and the
  trace records; in `piperine-transpile`, `trace.rs`, `convolution.rs`, `fused/` and the runtime (`real`, `integer`, `widths`,
  `table`); in `piperine-solver`, `circuit/` and part of the adapters; in `piperine-api`, `session.rs`, the records, the tables,
  Fourier and the params; the batch output of the CLI.
- The tests were not compared with their criteria one by one, which the task also asks for.
- The commits after 7d89d69d7 were not reviewed, apart from the diffs of `piperine-plan` and of the transpiler's printer.
