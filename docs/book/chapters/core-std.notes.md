# core-std (chapter 40, "Core and standard library"): notes for the tests

Base: `content.html` lines 7338-7805 (old chapter 13); the "operators" table, the table "construct / operating point /
AC sweep" and the correlated `noise` listing of old chapter 8; "Where a function may be called" of old chapter 5;
"Fields of a record" of old chapter 3. Program: `/var/tmp/round4-check/piperine-r5` (2e9c801a9), 2026-12-25. Truth read:
`crates/piperine-language/std/*.msl`, spec Appendix H, §3, §14, §22. The files as run are kept in
`/tmp/claude-1000/s/910668383230/scratchpad/c40/` (scratch; every file is also whole on the page).
A reference chapter: no Goal box (RR, R4, R6, R8, R9, R10 apply).

## Blocks kept byte for byte (their tests hold)
`Tour` (old core-std#1), `VT_300K` (#2), `Rc` (#3), `Latch` (#4), `DacRamp` (#5), `Pad` (#7), `Reg` (#8), `Probe` (#9),
`Watchdog` (#10), `Lowpass` by `convolve` (#11), `pub fn vt` (#12). Their order is unchanged, but new blocks stand
between them, so every block number of the chapter moves.

## Block dropped
- `IrqLine` / `IrqSource` / `Board` (old core-std#6, `run`): the review's REPEAT, it is the alarm line of chapter 4
  under other names. The text points to chapter 4 and chapter 37. Its test goes, or moves to `nets`.

## New blocks: file, command, what a test must assert
| File | Command | Assert |
| --- | --- | --- |
| `hiss.msl` (`Twice`, `Pair`, `Load`, tops `Same`, `Apart`) | `piperine run hiss.msl --top Same --analysis noise --output x --from 1e3 --to 1e3 --points 1` | `1.000000e3  2.000000e-9`, `onoise_total  0.000000e0` |
| | the same with `--top Apart` | `1.000000e3  1.414214e-9` |
| `constants.msl` | `piperine run constants.msl --analysis op` | the three records (lines 2 to 4), e.g. `vt=2.586493e-2` |
| `values.msl` | `piperine run values.msl --analysis op` | `fixed raw=44 back=2.750000e0 sum=2.500000e0 product=-6.875000e-1`; `levels run=true none=true bits=Some(2)`; `logic high=false unknown=false bits=None top=true matches=true same=true masked=Some(8)` |
| `shaping.msl` (`Step`, `Shaping`) | `piperine run shaping.msl --analysis transient --stop 4e-3 --print-step 0.5e-3 --print vin --print slewed --print filtered --print area --print phase` | the table; row 1.5e-3: `2.500000e-1`, `3.903229e-1`, `4.950008e-4`, `4.500000e-1`; row 3.5e-3 phase `5.000000e-2` |
| `kernel.msl` (the old `Lowpass` block + `Ramp` + `Bench`, two blocks on the page) | `piperine run kernel.msl --analysis transient --stop 3e-3 --print-step 1e-3 --print vin --print vout` | `3.679108e-1`, `1.135350e0`, `2.049787e0` |
| | `piperine run kernel.msl --analysis ac --from 159.1549431 --to 159.1549431 --points 1 --print vout` | `7.071068e-1`, `-4.500000e1` |
| `watchdog.msl` (the old `Watchdog` block + the bench `Stuck`, two blocks) | `piperine run watchdog.msl --analysis transient --stop 20e-6` | the whole output; exit status 1; `stuck t=5.500000e-6 edges=3`; last line `fatal at 5.500000e-6: busy was never released` |
| `fields.msl` | `piperine run fields.msl --analysis transient --stop 2e-6` | the two `trace` records |
| `methods.msl` | `piperine run methods.msl --analysis op` | the five records (lines 2 to 6) |
| `sequences.msl` | `piperine run sequences.msl --analysis op` | the four records (lines 2 to 5) |

Records of one instant print sorted by stream name, so each file writes its `emit`s in that order.

## Try it
- Quiz: `transition`, `since`, `Never` (no run).
- `piperine run watchdog.msl --analysis transient --stop 20e-6 --param dog.limit=5`: `@7.500000e-6 Stuck.dog stuck
  t=7.500000e-6 edges=5`, `fatal at 7.500000e-6: busy was never released`. The old second half (a `Watchdog` in the
  `Press` bench of the digital chapter) is replaced: that bench belongs to a chapter rewritten by another writer.

## Claims and what holds each
- Every signature in the tables is the declaration in `std/*.msl` (bounds shortened to `<W>` for the net parts, said
  in the line above the table). A test can hold them by parsing `std` and comparing names per namespace:
  constants 12; the methods of `impl UInt<N>` 21, `impl Int<N>` 23, `impl Float<N>` 40, `impl bool` 2,
  `Option` 8 (+ `?`), arrays 7, ranges 2, iterators 10.
- Mistakes rows, each checked with `piperine check`: E0457 (`fn gnd() -> f64 { 1.0 }`), E0125, E0603 twice
  (`require` in `analog`; `emit("checks", …)`), E0350 (`fn f(x: f64) -> f64 { noise(x) }`: new row, the old "Good to
  know" said only "is an error"), E0458, E0161 (`x.recip()`, `o.expect("x")`), E0702 (`logic("10q1")`).
- `emit!(` is E0901: `emit!("x", a: 1);` → `E0901 macros are not part of the language`.
- `unwrap` on `None`: E0104 in a `const`, `E0105 … called `Option::unwrap()` on a `None` value` in a run.
- `rev` after `filter` is E0161 (`no method `rev` on this `Iterator<f64>``).
- `cross(a, ttol: 1p)`: an `Option` parameter passed by name passes `piperine check`; `gain()` and `gain(2.0)` for
  `fn gain(limit: Option<f64>)` print `a=1.000000e0 b=2.000000e0`.
- The stage table is the table of spec §3 (Static semantics), with `linearized` from §14.2.1.

## What disagreed with the old text
1. `std::option`: the old chapter said its methods "are `extern "intrinsic"` methods". In `std/option.msl` they are
   written in MSL; only `unwrap` is intrinsic (spec H.4 says the same; the spec's index table of §22 still says
   "`extern "intrinsic"` methods" for `Option`: a small inconsistency inside the spec).
2. "One name is reserved: `gnd`": it is a contextual keyword (spec A.1, §14 rule 1). Fixed, as in chapter 39.
3. "Fifty-two library items have no body to read" and its 52-row table: dropped. The count is not held by anything
   a reader can check and the table repeated each name with four words. One paragraph ("What has no body to read")
   names the groups. If the count matters to a tool author it belongs to chapter 44.
4. The table of `std::core` said `cross` is "a function over a node, a signal or a branch" and listed `noise` under
   "Core modules ... You place them like any module": kept, now with the signatures of `core.msl`.
5. "the built-in types have them by the rules of chapter 4" (stale number): now by id.
6. `Logic` row listed six methods; `std/logic.msl` also has `to_bit`, `at`, the constants `X Z L H` and `From`.
7. Old function "classes" (pure / probes / event / emit): the spec calls it the *stage* of a function and has
   seven stages. The section uses the spec's word and table.

## Findings about the program (not written around)
1. **`slew` does not limit an ideal step.** With the source `v(p) +> level;` (a `Bit<f64>` that jumps from 0 to 1 at
   1 ms) and `slew(v(vin), 500.0, 500.0)`, the result is `1.000000e0` at 1 ms: the jump passes whole. The spec's table
   of §22.2.10 says "a ramp at the bound" in a transient and rule 5 says it follows Verilog-AMS §4.5.9, where a step is
   limited. Smallest source: `shaping_ideal.msl` in the scratch directory (the `Step` of the page with
   `analog for Step { v(p) +> level; }`). The page uses an edge of 10 µs and says in one sentence that a jump is not
   limited. Worth an owner.
2. **`idtmod` prints the top of its range at the last instant.** `idtmod(1000.0, 0.0, 1.0)` over 4 ms prints
   `1.000000e0` in the row of `stop`, where the range is `[0, 1)`: the crossing is located at the end and the wrap has
   no step left to run in. The page uses 300 turns a second, which never lands a printed row on a wrap.
3. `kernel.msl` prints `-0.000000e0` for `Bench.vin` at time 0 (`rate * now()` with a negative zero somewhere). Shown
   as printed.

## Not taken
- "Walkthrough: the switched-capacitor integrator" of old chapter 8: a tutorial on a circuit of the modules chapter;
  nothing of it is reference. Not in this chapter.
- The method-by-method derivative column of spec H.2: left to the spec; the page says calls are differentiated.

## Changed (2026-12-25, asked by the user)
- "Where a function may be called" gains one sentence: a node or a signal reaches a function only as a parameter of a
  nature (spec §3 rule 7), with a pointer to chapter 4. No block changed.
