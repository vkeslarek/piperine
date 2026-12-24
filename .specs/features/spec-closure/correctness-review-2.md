# Correctness review, second part (T459)

What the first part (`correctness-review.md`) names as not covered: fused units, the runtime of the transpiler, the solver's
`circuit/`, the records and tables, the state left between points, and the tests against their criteria. Read at 9ab926248
(all-join a501b5d48).

"Confirmed" means a run of the released binaries showed it: `/var/tmp/trunk-check/piperine` (all-join) and
`/var/tmp/main-check/piperine` (main). No cargo command was run. L and R are written on two branches and **not built**: see
"Fix tasks".

## Counts

| Severity | Count | Findings |
| --- | --- | --- |
| High: silent wrong value, confirmed | 3 | K, L, R |
| Medium: wrong rows for a value that is not finite, confirmed | 1 | N |
| Medium: panic or exhaustion on a user's input, confirmed | 2 | P, Q |
| Medium: valid program refused, confirmed | 2 | S, F |
| Low: valid request refused, confirmed | 1 | D |
| Tests that do not hold their criterion, by reading | 15 | T1 to T15 |

| Finding | In main | In all-join |
| --- | --- | --- |
| K commit order in a fused unit | wrong value | wrong value |
| L leaf of a key param | wrong value, or refused | wrong value |
| R infinite tolerance | wrong value | wrong value |
| N grid with `nan` or `inf` | not run | wrong rows |
| P count of a sweep | panic (`dc`; `ac` by reading) | panic |
| Q tiny `print_step` | not run | memory grows without bound |
| S run-time index in a non-blocking assignment | internal error | internal error |
| F `rustc` refuses the name of a body | refused | refused |
| D `sens` at a bound | not run | refused |

## A. Silent wrong values

### K. Inside a fused unit the statement goes before the reaction

*Confirmed in both. Another lane has it (`fix/commit-order`).*

- **Place**: `MemberCommit::order` in `crates/piperine-transpile/src/runtime/fused.rs`. It sorts by statement, then by reaction.
  The engine's key is in `crates/piperine-digital-solver/src/queue.rs`, line 455.
- **Program** (`ord.msl`): two reactions of one body on `clk.rise()`: the first has `x <- 1; y <- 1;`, the second `y <- 2;`.
- **Expected**: y = 2 after the edge. **Seen**: all-join gives 1 fused and 2 unfused; main gives 1 both ways.
- **Failing test**: the program, fused and unfused, in `crates/piperine-parity/tests/fusion`.
- **Fix**: order by reaction first. The test `two_statements_on_one_slot_apply_in_the_engines_order` holds the wrong order and
  is re-pinned exactly (T1).
- **Delicacy**: small.

### L. A host value for one leaf of a key param is dropped

*Confirmed in both.* A key param is one whose value selects the body, or (before `live-param-defaults`) one that another
default reads. Its request value is an input of the elaborator (§23.1 rules 2 and 3).

- **Place**: `host_override` in `crates/piperine-language/src/elaboration/structure/structural.rs`. It reads the entry of the
  whole param and drops the entries of its leaves. The api then writes the leaf, after the structure and the other defaults
  are fixed.
- **Programs**, `v(b)` below 1 V and 1 S unless said:

  | Program | Value given | Expected | all-join | Main |
  | --- | --- | --- | --- | --- |
  | `leafd.msl`: `p: P; q: P = P { g: 2.0 * p.g, n: p.n }`, both conductances from `p` and `q` | `p.g=4` | 1/7 = 0.142857, `r2.p.g` = 8 | 0.4, 2 | 0.4, 2 |
  | `leafm.msl`: `Mid { p; q: f64 = 2.0 * p.g; Res { g: q } }` | `m.p.g=4` | 1/9 | 0.3333 | refused (`E0802`, no pin) |
  | `leaft.msl`: `Mid { p: (f64, i8) = (1.0, 1); for k in 0..(p.1 as usize) { Res } }`, and `p.0` S in its `analog` | `m.p.1=3` | 1/5 = 0.2 | 0.3333 | 0.3333 |

  None gives a diagnostic. The same designs with scalar params are right.
- **Failing tests**: written with the fix.
- **Fix**: written. In `bind_params` the leaves the host gave of a key param are applied to the chosen value before anything
  reads it. A leaf that cannot be read is refused by name. The api then only checks that leaf, as it does for a whole param.
- **Against `all-join-next` (07d37952c), by reading**: the first two programs are right there, because `p` is no longer a key and
  the live default follows the write. The third is still wrong: `host_override` is unchanged. The fix is needed there too, and
  `git merge-tree` of the two heads reports no conflict.
- **Delicacy**: medium.

### R. `--reltol inf` is accepted

*Confirmed in both.*

- **Place**: `Rules::positive` in `crates/piperine-api/src/request/rules.rs` refuses only what is not above 0. Part VIII §23.1:
  "a value that is not finite and positive is refused by the host before the run, naming the key".
- **Seen** (`keys.msl`, `op`): v(b) = 0.7500 with `--reltol inf`, 0.6823 without. No diagnostic.
- **The other keys**: `abstol`, `vntol`, `trtol`, `resolution`, `max_step`, `print_step`, `stop` and `period` pass the same
  rule; `temp` and `tstab` have their own, with the same hole. No text of the spec or the Book gives infinity a meaning for a
  key: what bounds nothing is a key left out.
- **Fix**: written, with tests of the manifest, the flags, the CLI and Python.
- **Delicacy**: small.

### N. A grid with a value that is not finite gives rows

*Confirmed in all-join.*

- `--analysis ac --from 1 --to nan --points 3` gives three rows whose `freq` is `NaN`. `--print-step inf` gives a row at time `NaN`.
- **Fix**: written with R; on all-join also for `analyze_here`, which does not pass by the request rules.

## B. Panics and exhaustion

### P. The number of points of a sweep overflows

*Confirmed.* `attempt to add with overflow`.

| Request | Place |
| --- | --- |
| `dc --from 0 --to 1 --step 1e-30`, or `--to inf` | `session/sweep.rs` line 32 (main: 26); the same expression in `session/last_instant.rs` |
| `ac --from 1 --to inf --per-decade 1` | `request/grid.rs` line 19 (main: 17, by reading) |

In a release build the count would wrap to no row at all, by reading.

- **Fix**: R's change refuses the infinite ends. **`--step 1e-30` is still open**: judge the count in the request rules, with
  a bound, as `batch/axis.rs` does, and share it with the last instant.
- **Failing test**: `P0010` naming `step`, in the unit tests of `request.rs`. **Delicacy**: small.

### Q. A `print_step` far under a tick fills the memory

*Confirmed in all-join: 12.4 GB in two minutes, then stopped by hand.* `--stop 1e-6 --print-step 1e-30`.

- **Place**: `crates/piperine-api/src/recorder.rs`, `last_multiple`; `+ 1` at line 270 can overflow too, by reading.
- **Fix**: refuse a `print_step` of zero ticks, as `max_step` is. **Open.** Run its test under a memory cap. **Delicacy**: small.

## C. Valid programs and requests refused

### S. A run-time index in a non-blocking assignment

*Confirmed in both.* `idx.msl`: `v[(k % 3) as usize] <- 7;`, `v` a `Bit<[u8; 3]>`. §12.1.7 allows it.

- **Seen**: `P0004`, "internal error: elaboration produced an ill-formed IR … a commit's byte range is fixed in the shape".
  `GAPS.md` has no row for it.
- **Fix**: lower it as a write of the whole value with the element replaced, if that keeps the merge rule of §12.1; else refuse
  `P0001` by name, with an owner. **Delicacy**: medium to high (Opus).

### F. The name of a body goes into a format string

*Confirmed in both.* `leafk.msl`: a struct key param on a module with an `analog` block.

- **Seen**: "rustc refused the generated source: invalid format string", from
  `format!("Mid~p={1.0,1}: function {k} does not exist")`.
- **Place**: `crates/piperine-transpile/src/print/library.rs` lines 365, 374 and 385; `print/fused/unit.rs` lines 768 and 782.
- **Fix**: double the braces of `name` in one helper the five lines share. **Failing test**: the design compiles and runs.
  **Delicacy**: small.

### D. `sens` of a param that sits on its bound

*Confirmed in all-join.* `--analysis sens --wrt r1.r` with `r >= 1.0` and r = 1 is refused: the central difference steps outside
the `where`. A one-sided difference would answer (`finite_difference_sensitivity.rs`). Small.

## D. Tests that would pass with the rule broken

By reading. Where a run is named, the behaviour is right and only the test is weak.

| | Test | Why it proves little |
| --- | --- | --- |
| T1 | `piperine-transpile` `two_statements_on_one_slot_apply_in_the_engines_order` | Pins the wrong order (K). |
| T2 | `piperine-parity` `an_index_out_of_range_panics_at_run_time` | `contains("ns")` matches "instance". Run right. |
| T3 | `piperine-language` `an_event_function_chooses_between_events_…`, `an_exit_the_run_decides_guards_…` | Compare a value with itself. Run right. |
| T4 | `event_values.rs` `an_aggregate_with_an_assigned_event_part_…` | Asks only that `en.rise()` is read somewhere (`read > 0`); that the replaced event is no longer read is not asserted. Run right. |
| T5 | `structure_forms.rs` `a_call_that_emits_or_takes_a_text_of_the_run_is_differentiated` | Looks at the IR only. Run right (3.0 and 4.5). |
| T6 | `generics.rs` `a_pattern_call_lowers_in_any_position`, `a_logic_call_in_a_function_tail_lowers` | That it elaborates, not the value. |
| T7 | `source_io/traces.rs` `traces_are_recorded_only_for_a_named_stream` | The comment names a second case, another stream named, which is not run. `records/traces.rs` holds it in the api. |
| T8 | `step_fold.rs` `custom_stepper_receives_propose_calls_through_plan` | Asks for one call at least; the comment gives an exact count, and the count of rejects is read and dropped. |
| T9 | `piperine-cli` `py_init_flags_parse` | Parses; nothing reads the flags. |
| T10 | `natures.rs` `others_lowers_to_the_bodys_others_read` | `contains("others(")` accepts the read of any net. |
| T11 | `session.rs` `core03_ac3_where_run_key_ttol_dt_min_given` | A `ttol` that is accepted and ignored passes. |
| T12 | `waits.rs` `a_crossing_is_located_at_ln_two` | The bound includes about 1 us of `reltol`, so 1 ns of `ttol` is not proven. Also assert the voltage at the stop. |
| T13 | `handles.rs` `a_handle_returned_stored_or_written_is_e0133` | For the forms marked "returned" the message is not judged (`|| how == "returned"`). |
| T14 | `params/noise.rs` `a_node_named_like_a_ground_alias_is_an_output` | Only that it opens. |
| T15 | `core_std.rs` `the_watchdog_builds_with_its_u16_param` | Runs 1 us, far from the 1000 edges: that the limit trips is not shown. |

**Tests a task names and the tree does not have**: `the_family_table_names_every_position_family` (T246),
`a_max_held_in_a_destructuring_let_…` (T650), `recursion_param_passes_self` and `recursion_through_fn_value` (T593),
`every_operator_is_the_call_of_its_impl` (T559), `a_signal_whose_value_has_no_name_is_refused` (T901),
`compat02_ac1_…` and `compat01_ac1_…` (T454), `the_sp_twin_runs` (host-analyses),
`smo03_a_structure_that_does_not_build_fails_its_points_only` (sweeps). They may exist under another name; each task has to
say so. Of the 396 tasks of phases 6 to 11, 293 still have an open box.

About 65 tests of phases 7 to 11 and of host-iii were read against their criterion and hold.

## Fix tasks, and what can run in parallel

| Lane | Tasks | Files | Model | State |
| --- | --- | --- | --- | --- |
| 1 | K, T1 | `transpile/src/runtime/fused.rs` | Sonnet | `fix/commit-order` |
| 2 | L, R, N | `language/…/structure/`, `api/src/request/`, `api/src/session.rs` | written | `fix/leaf-override`, `sc-leaf-override`: to build and verify |
| 3 | P (small step), Q | `api/src/request/rules.rs`, `recorder.rs` | Sonnet | open, after lane 2 |
| 4 | F | `transpile/src/print/` | Sonnet | open |
| 5 | S | `language/src/elaboration/digital/` | Opus | open |
| 6 | D | `finite_difference_sensitivity.rs` | Sonnet | open |
| 7 | T2 to T15, the missing names | tests only | Sonnet | open |

Lanes 1, 4, 5, 6 and 7 can run at once.

## To review (PARA REVISÃO)

- A leaf of the value an `Option` or an enum holds has no value while the design is elaborated. For a key param it is refused
  with `E0802`; before, it was dropped. The whole value can be given as text (`Some(0.5)`).
- An infinite value has the message zero has ("must be greater than 0, found inf"), as the coordinator asked. Keys that had the
  message "must be a finite number greater than 0" keep it.
- `vary` of a Monte Carlo names a whole `f64` param: a leaf is refused with `E0801`, whose text says there is no such param.
  Whether a leaf should be drawn is a question for the user.
- A host that writes `RunSpec::options` directly passes by the request rules, for zero as for infinity. Not changed.

## What was checked and holds

- **Fused against unfused, random programs**: seeds 2, 6 and 101 to 106 agree; seed 4 is K and seed 1 is S.
- **Composite values through the readers**: integers of 5, 70 and 12 bits, a nested `Option`, a tuple, a struct, `f32` and an enum,
  in JSON Lines, CSV and columns, against values by hand.
- **By run**: event functions; the derivative of a call that emits; `sens` of a derived param is refused; `--max-step inf`
  ran like no `max_step`, and `--stop inf`, `--period inf` and `--resolution inf` were already refused.
- **Read, no fault found**: in the transpiler the runtime `integer`, `real`, `table`, `tables`, `array`, `control`, `prepared`,
  `commits`; in the solver `circuit/` `net`, `fused`, `bind_pins`, `introspect`, `ground`, `instance`, `forceable` and the
  transient protocol; in the api the verdict, tables, recorder, composites, number cells, JSON and CSV, Fourier, the periodic
  run, scattering, sources, carriers, params, the joint write, the trial and `batch/`.
- The tests whose expectation the last-instant work changed were not loosened.

## What was not covered

- Force and release, `run_until`, the continued transient and the optimizer were judged by reading only: the CLI does not reach
  them.
- Not read: `circuit/bind`, `result` and `builder`; `print/fused/` `layout`, `schedule`, `kernel` and `place_index`; `runtime/`
  `pin`, `widths` and `numbers`; most of `analyses/transient/`; `plot.rs`; part of `record.rs`; the Python host.
- The random comparison stopped at eight agreeing seeds: each takes minutes on the loaded machine.
- Not every test of phases 6 to 11 was compared with its criterion: a sample was, those with changed expectations first.
