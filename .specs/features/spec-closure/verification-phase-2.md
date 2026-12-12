# Spec Closure: Verification of Phase 2 (2a, 2b, 2c: T76 to T107; T104 withdrawn)

**Verifier**: Opus, independent. It wrote none of phase 2 (author != verifier).
**Head verified**: `8c7fcb337` (branch `sc-verify2`, worktree `~/Git/piperine-sc-verify2`).
**Commits judged**: the phase 2 commits from `ff638c7a9` (T76) to `2ff999774` (T107), together with the fix commits merged into the feature that touch phase 2 code: `980cf679e`, `a4e80dd64`, `c4b19b9d6`, `bd47e1a2b`, `648fa50f9` and `de74808d0`.
**Sources**:
- `tasks.md` (T76 to T107), `spec.md` (SM-05, SM-16, SM-18 and EVAL-08, with their ACs), `compat/phase-2.md` with the orchestrator's rulings, and `compat_ledger.tsv`.
- The refusal ledger, `unswept_count.txt` and `GAPS.md`.
- `docs/spec`: Part III §8.3.5 and §8.3.6; Part IV §11 rule 1, §14.2.3 and §14.15; Appendix A.4; Appendix H.2.
- `docs/abi`: §6.1.2, §7.1, Annex C and Annex D.
- The Book and its inventory.

**Evidence**: the code, my own runs and my own probes. I used no implementer report as evidence. A helper read the phase 2 spec text against the code. I re-checked each of its claims that I cite against the code or a probe before citing it.

**Verdict: FAIL.** The build is clean, every gate target passes, and every named test exists and passes. The problems are elsewhere: one silent wrong value, two refusals the spec and the rulings do not allow, and three sentences the spec states that the code does not do. They are blocking:

| Finding | Task | What is wrong |
| --- | --- | --- |
| V2-1 | T80, T94 (§14.2.3 "The unit") | `ddx` of a `let` gives a silent wrong value when a local that the `let` read is assigned after it. |
| V2-2 | T78, T90, T94 (§14.2.3) | A `while`/`loop` in `analog` that assigns a local a `ddx` reads is `E0416`. §11 rule 12 and the `E0416` row do not allow that, and §14.2.3 claims it runs. |
| V2-3 | T86 and its fixes (§11 rule 1; the E0353 ruling) | A flow read inside a core-module input (`ddt`, `delay`) is `E0353` with no cycle. |
| V2-4 | T105 (§14.15.1) | With the shipped `std`, a `linearized` input of `last_accepted` is not `E0450`. The test holds the rule only on a patched library. |
| V2-5 | T106 (§14.15.9, §14.15.8) | "A jump solve … accepts nothing" is false of the code, and no test holds §14.15.8 or §14.15.9. |
| V2-6 | T107 (census) | The suite-report total row disagrees with its crate rows, and the `suite` guard checks only its run-time column. |

Four further findings are minor: V2-7 to V2-10.

## Runs

Every run used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify2`, with `CACHEDIR.TAG` copied in. Each ran alone, inside `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`, with `PIPERINE_NGSPICE` set to ngspice-47. Book ran with `--test-threads=4`.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | clean: exit 0, 0 `warning`/`error` lines |
| `cargo test -p piperine-ir -j 4` | ok: 1, 170, 14, 0 |
| `cargo test -p piperine-plan -j 4` | ok: 6, 38, 75, 0 |
| `cargo test -p piperine-solver -j 4` | ok: 40, 27, 26, 1, 55, 6, 81, 122, 0 |
| `cargo test -p piperine-analog-solver -j 4` | ok: 45, 50, 22, 7, 0 |
| `cargo test -p piperine-abi -j 4` | ok: 101, 43, 48, 3 |
| `cargo test -p piperine-transpile -j 4` | ok: 78, 43, 1, 53, 52, 7, 19, 0 |
| `cargo test -p piperine-numbers -j 4` | ok: 0, 21, 4, 0 |
| `cargo test -p piperine-device-fixtures -j 4` | ok: 0, 4, 0 |
| `cargo test -p piperine-language -j 4` | ok: 1598 passed across its lib, doc and integration targets, 0 failed |
| `cargo test -p piperine-api --lib -j 4` | ok: 92 |
| `cargo test -p piperine-api --test session -j 4` | ok: 103 |
| `cargo test -p piperine-parity --test source_behavior -j 4` | ok: 105 |
| `cargo test -p piperine-parity --test parity -j 4` | ok: 65 |
| `cargo test -p piperine-parity --test source_values -j 4` | ok: 117 |
| `cargo test -p piperine-cli --test twins -j 4` | ok: 5 |
| `cargo test -p piperine --test integrated -j 4` | ok: 42 |
| `cargo test -p piperine --test book -j 4 -- --test-threads=4` | ok: 401 |
| `cargo test -p piperine-repository-guards -j 4` | ok: 93, 0, 2, 27, 29, 5, 5, 4, 5, 41, 9, 0 |

No test failed. A transpile target prints a `panicked at … mutated.rs` line: that is a mutation check whose panic the test expects, and the target passes.

## The tasks, one by one

I hand-computed the expected value of every value test below and checked it against the test's own closed form.

### 2a (the IR differentiator)

| Task | Test | Judgement |
| --- | --- | --- |
| T76 | `compat/phase-2.md` and `compatibility::every_filled_row_names_a_test_that_exists` | Holds. The census lists six changing tests. The ruling accepts all six as legal-after rows, and each was filled by its task (closing table). |
| T77 | `eval08_ac2_*` | Holds. Each row checks: `Pair{a: x², n: 3}.a` = 2x; `make(x).a` = 3x²; `fixed().a·x` = 2; `(x, xk).1` = k; `split` = 2x + 1; `[x, x², k][1]` = 2x; `[x; 3][2]` = 1; `powers(x)[1+1]` = 2x; `choose` gives `Disc(2x)`/`Dot`; `Box(xk, 4).0` = k; `Some(x²)` = 2x; `root` gives `Some(1/(2√x))`; `count(x) as f64 · x` = 3. A whole-struct tangent is a struct of the value's type. |
| T78 | `sm05_ac1_*` | Holds, with one weak row (V2-8). `power` 3x², `grow` 8x³ (2u⁴ at 1.5, inside (√2, 4^(1/3))), `skip` 6x, pattern `let` 3x², `if let` 3x² and 0, fields 5(2x + 1) and elements 3x² all check. |
| T79 | `eval08_ac3_*` | Holds. 2xk; 4x³ through `g`, with call counts `[1, 1, 0, 0]`; 2xk + k² from one tangent function called twice; a struct argument gives 2x. |
| T80 | `eval08_ac1_*` | Holds at the IR level: u = x²k + x²k² gives 2xk + 2xk², the reversed probe gives the negation, and another probe gives 0. The language does not use this frame (V2-1). |
| T81 (test only) | `eval08_ac4_*` | Holds. It proves the behaviour: 2k + 2k², both for `ddx(ddx(u))` and for a name that holds a `ddx`, at the IR level. At the language level a name that holds a `ddx` goes wrong after a later assignment (V2-1, probe F18). |
| T82 | `a_recursive_function_*` | Holds. f(3) = 3·1.5·0.75 = x³/8, f′ = 3x²/8, three calls of `f$tangent`. `Ir::check` reports §3 rule 12 for the recursion that `analog` reaches, so the language unrolls first (§3 rule 12). Consistent. |
| T83 (test only) | `a_captured_f64_*`, `ddx_through_a_captured_value_is_six` | Holds. It proves the behaviour: 6; 54v² for `f(2)·f(v)` with k = 3v; 6v; 2v through a function value; 6 V from MSL. |
| T84 | `eval08_ac8_*` | Holds. Each H.2 row with an `f64` result is checked against a central difference at three operand mixes. I read the derivative column against `differentiate.rs::method` row by row, and only `abs` differs, at −0.0 and NaN (V2-10). |

### 2b (the language side, float `%`)

| Task | Test | Judgement |
| --- | --- | --- |
| T85 | `eval08_ac5_*` | Holds: `E0459` when the argument moves, clean when it is constant. |
| T86 | `eval08_ac6_*`, `edge8_*` and the round tests | Each passes, but each checks IR text, not values. My value probes F1, F2 and F8 to F11 agree. A read inside a core-module input is a false `E0353` (V2-3). |
| T87 (test only) | `eval08_ac7_*` | Holds: `(-flow(b0)) + (10.0 * flow(b0))`, so the reversed read is the negated unknown. It proves the behaviour. |
| T88 (test only) | `eval08_ac9_*` | Holds: 5 V at the operating point. It proves the behaviour. |
| T89 (test only) | `sm05_ac2_*` | Holds at the IR level: `f` and `f$tangent` each hold one `Emit`, the analog block calls only `f$tangent` (1 call, `f` 0), and one record `[3.0]` is written. It proves the AC as written: under `ddx`, once. |
| T90 | `ddx_through_a_fn_with_a_loop_*`, `every_refused_form_has_a_row` | Holds: 3x² + 2x = 2.87. |
| T91 | `ddx_through_an_option_local_*` | Holds: 1.4. |
| T92 | `float_remainder_checks` | Holds. |
| T93 | `float_remainder_folds_like_the_run` | Holds: 1.5, −1.5, 1.5, with run = fold. |
| T94 | `sm16_ac1_*`, `float_remainder_of_every_width_*` | Holds. −10.5 % 3.25 is −0.75, exact in f16 (0xBA00), f32, f64 and f128, folded and run alike. The tangent is d(x % 3.25) = 1 plus d(−10.5 % (x+1)) = −trunc(−10.5/3) = 3, so 4. `piperine-numbers` `remainder_truncated` is exact (shifted significands, one rounding that cannot round) and is checked against the exact oracle. The IR tangent test also checks: `k % x` = −trunc(1.5/0.7) = −2, and `(2x) % x` = 0. The text T94 landed in §14.2.3 is not all true (V2-1, V2-2, V2-9). |

### 2c (`last_accepted`)

| Task | Test | Judgement |
| --- | --- | --- |
| T95, T96, T97 | `a_stage_attribute_*`, `a_declared_stage_is_the_result_stage`, `last_accepted_is_declared_*` | Hold. |
| T98 | `the_last_accepted_term_has_the_annex_c_layout`, `every_term_kind_is_in_annex_c` | Hold: operator 5, `RawTerm` 64 bytes. |
| T99 | `sm18_ac3_*`, `sm18_ac4_*` | Hold, and they prove the behaviour. Each accepted point holds the input of the point before it (≤ 1e-12). The run has ≥ 1 truncation rejection, and the input moves within every step, so a write on a rejected attempt or on the TR stage would show. Snapshot and restore carry `last_accepted` (`assembly.rs:835-847`). The step count and the times equal those of the circuit without the sampler. |
| T100 (test only) | `sm18_ac2_*` | Holds, and it proves the behaviour: the presence log reads `None` at every call of op, dc, ac, noise, sens and the transient's operating point, and `Some` at every time point. |
| T101, T102 | `last_accepted_lowers_to_its_term`, `last_accepted_prints_its_term` | Hold: 0.125, 0.25 and −0.5 by hand. |
| T103 | `sm18_ac5_*` | Holds. The product case asserts no value (V2-8). My probe F17 gives `ddx(la.unwrap_or(2)·v, v)` = 2. |
| T104 | withdrawn | Binding by the ruling. No check, and C38 stays with SM-18 AC 6 (`gradients`). |
| T105 | `last_accepted_is_refused_where_a_core_module_is` | The `E0350` half holds. The `E0450` half holds only on a patched `std` (V2-4). |
| T106 | `sm18_ac8_*` | Holds. See the ruling on the reference below. |
| T107 | the compatibility and refusal guards | Hold. The phase 2 rows of the refusal ledger are empty: the phase cells read 4 to 9 and `outside`, with no 2, 2a, 2b or 2c, and the unswept count is 490. The census total is V2-6. |

## The orchestrator's rulings, judged

- **The six census changes are legal-after rows.** Met. The closing table of `compat/phase-2.md` maps each census test to what it became, and the two `%` rows are in `compat_ledger.tsv`.
- **`%` on every float width, exactly.** Met at runtime, at fold, and in the four widths, with the bytes compared (T94 row).
- **SM-18 AC 6 moved to `gradients`, T104 withdrawn.** Met. No code claims a sensitivity along a trajectory. ABI §6.1.2 rule 4 is held back.
- **The flow of a branch with no potential contribution is the sum wherever the read stands, and `E0353` only for a true cycle.**
  - Met for reads before or after the contributions, in `if` arms, in unrolled loops, in a `let`, in a `fn` argument, through a captured local, under `ddx`, and beside a `ddt` contribution. Probes F1, F2, F6 to F11, F19 and F20 all give the hand values.
  - Not met inside a core-module input (V2-3).
  - The block-by-block recursive ordering (`flow_order.rs`) keeps data dependences, so a later write to a local read by a moved add stays before it (probe F1).
  - L107 (traces) is owned by T440, as ruled.
- **The seven symbolic-run forms are dead and deleted.** Met: neither `FormWithNoDerivativeRule` nor `CallInsideDdx*` is left in code or ledger. `table_model` has derivatives (cubic, exact: 6.75, 9 and 6). The remainder raises `P0004` (`partial.rs:53-57`).
- **The T106 reference deck uses tightened options.** It is a converged reference, not a hidden tolerance change. I re-ran ngspice-47 myself, and the results are below.

| ngspice run | Max distance from the tightest run, in units of `TRAN_VOLTAGE` |
| --- | --- |
| the deck (reltol 1e-6, trtol 1, tmax 0.1 ns) | 0.10 |
| reltol 1e-7, tmax 0.1 ns | 0.098 |
| gear, reltol 1e-7, tmax 0.02 ns | 0.026 |
| defaults | 1.81 at 19 ns (from 5 ns on); 55.9 at 1 ns |

The tightest run is reltol 1e-7, trtol 1, tmax 0.02 ns. The default run's error at 1 ns is its coarse first step.

So the deck's trajectory is within 0.1 of the contract of the converged one, and the default run is not converged. The header's "1.8 times at 19 ns" is the largest default error from 5 ns on. `TRAN_VOLTAGE` is unchanged: the only change to `contract.rs` since the merge base is the phase 1 `NOISE_CLOSED_FORM`.

The twin also matches `mos1load.c`:
- Its charge step `q₋ + (v − v₋)(c + c₋)/2`, with c = 2·half + overlap, equals ngspice's `(v − v₋)(half + half₋ + overlap) + q₋`.
- The start value is `c·v`.
- The oxide, overlap and `von`/`vdsat` values agree with level 1 at vbs = 0 and γ = 0.

The precedent is `tran_dq`, whose deck also tightens to reltol 1e-4 and trtol 1.
- **The phase 2 rows of the refusal ledger are empty.** Met.

## Probes

The probes were a temporary target, `crates/piperine-parity/tests/verify2_probe.rs`, over a scratchpad MSL file (`verify2-probe/probe.msl`). They compile from source and read `v(o)` at the operating point, with `v(a)` = 0.7. I removed the target before the gate, and the tree was clean before the commit.

| Probe | Source (in `analog`) | Hand value | Result |
| --- | --- | --- | --- |
| F1 | `let x = 1; v(o) +> i(a); x = 5; i(a) +> x;` | 5 | 5 |
| F2 | read first, add 2 under a true `if`, add 3 | 5 | 5 |
| F4, F5 | contributions inside a `while` | — | `E0416` (§11 rule 12: correct) |
| F6 | `i(a) +> 2v; ddx(i(a), v(a))` | 0 (another probe) | 0 |
| F7 | `ddx(i·i, i)` | 2.8 | 2.8 |
| F8 | `let y = 2·i(a);` then the add | 6 | 6 |
| F9 | `let k = i(a); let f = \|x\| x·k;` then the add | 6 | 6 |
| F10 | `sq(i(a))` before the add | 9 | 9 |
| F11 | `ddx(i·y, v)` before the add `i +> y = v²` | 0.686 | 0.686 |
| F12 | `m = v; m = 3m; ddx(m)` | 3 | 3 |
| F13 | `m = m·m` under `if` | 1.4 | 1.4 |
| F14 | `for` of three products | 1.47 | 1.47 |
| **F15, F25** | **`while` of products, then `ddx`** | **1.47, 9** | **`E0416` (V2-2)** |
| F16 | `fn clip` with an early return taken | 1.47 | 1.47 |
| F17 | `ddx(last_accepted(v).unwrap_or(2)·v, v)` at op | 2 | 2 |
| **F18** | **`m = v; d = ddx(m·m); m = 10m; d + ddx(d·m)`** | **29.4** | **2801.4 (V2-1)** |
| F19 | `i +> ddt(v) + 3`, read `i + ddx(i·v, v)` first | 6 | 6 |
| F20 | `s = s + i(a)` and an add in one unrolled loop | 9 | 9 |
| F21 | `v % 0.25 + ddx(v % (0.5v − 0.1), v)` | 0.2 | 0.2 |
| F22 | `last_accepted(ac_stim(1.0, None))` | `E0450` | typeck clean; `P0001` "ac_stim with a phase written as an Option" at elaboration (V2-4) |
| F23 | a body `let la = last_accepted(v)`, `la.unwrap_or(3)` | 3 | 3 |
| **F24** | **`v(o) +> ddt(i(a)) + delay(i(a), 1n); i(a) +> 1;`** | **1** | **`E0353` (V2-3)** |
| **F26** | **`m = v; d = ddx(m·m); m = 10m; ddx(d)`** | **2** | **200 (V2-1)** |
| **F27** | **`m = v; d = m·m; m = 10m; ddx(d)`** | **1.4** | **140 (V2-1)** |
| F28 | the same `d`, read as a value `d·m` | 9.8 | 9.8 |
| F29 | F18 with no reassignment | 4.2 | 4.2 |

F3 (a condition on a probe enclosing a potential contribution) was `E0414`, which is §11 rule 3 and my probe's fault.

**`last_accepted` across breakpoints.** A 50 MHz clock commits a carrier step into a source `lv + now()·1e7`, through 1 kΩ into 1 pF. A sampler holds `last_accepted(v(m))`. Over 100 ns the run made 362 points and 9 jump steps. Every recorded point holds exactly the input of the point before it (worst 0). The operating point holds the `None` default.

## Findings

### V2-1 (blocking; T80, T81, T94; §14.2.3 "The unit"; EVAL-08 AC 1 and AC 4): `ddx` of a `let` reads the local's later value: a silent wrong derivative

`lower_ddx` (`crates/piperine-language/src/elaboration/analog/partial.rs:23-38`) lowers the argument standalone. It inlines a block-local `let` from its source expression and calls `Differentiation::of`. It never calls `of_after` with the statement prefix: no caller of `of_after` exists in `piperine-language`. The inlined source reads the locals as they stand at the `ddx`, not as they stood at the `let`.

**Failure scenario**, with `v(a)` = 0.7:
- `let m = v(a, gnd); let d = m * m; m = m * 10.0; v(o, gnd) +> ddx(d, v(a, gnd));` gives 140 V. The right value is 1.4.
- With `let d = ddx(m * m, ..)`, a name that holds a `ddx`, the same pattern gives 200. The right value is 2.
- F18 gives 2801.4. The right value is 29.4.

The value `d * m` is right (9.8): only the derivative is wrong. The run raises no error. §14.2.3 "The unit", which T94 landed, says the derivative is that of the statement prefix.

**Fix**: differentiate a `ddx` against the statement prefix of its block (`of_after`, the T80 frame), or bind the inlined source to the locals' values at the `let`. Pin F26 and F27 (and F18) as value tests in `parity-behavior`.

### V2-2 (blocking; T78, T90, T94; §14.2.3, §11 rule 12, the `E0416` row): a loop with no constant trip count that assigns a local `ddx` reads is refused

- `let m = 1.0; let n = 0; while n < 3 { m = m * v(a, gnd); n += 1; } v(o, gnd) +> ddx(m, v(a, gnd));` gives `E0416`: "a loop that holds an assignment to a `let` that a primitive reads must have a constant trip count". The raise is at `crates/piperine-language/src/elaboration/value/assignments.rs:115-121`.
- §11 rule 12 (`part_iv_behavior.md:145-147`) asks a constant trip count only of a loop that holds a contribution or a placement. The `E0416` row (`:211`) is "a contribution inside a loop".
- §14.2.3 (`:872-881`, landed by T94) says a loop "runs as written", that a `while` or a `loop` is "differentiated like any other form", and that the tangent statements of the prefix "exist for the leaf".
- A loop that yields a value inside the argument is also `P0001` `LocalBindingInsideDdxArgument` (`partial.rs:42-47`). The ruling allows that refusal as a phase 6 row, but §14.2.3 states no exception, so the spec is ahead of the code.

**Fix**: with V2-1's prefix frame, differentiate the loop as written (the IR holds the tangent statements, T78). Otherwise the user must approve an amendment of §14.2.3 and §11 rule 12 that states the refusals with their owner. Pin F15.

### V2-3 (blocking; T86, `980cf679e`, `a4e80dd64`; §11 rule 1; the ruling "`E0353` only for a true cycle"): a flow read inside a core-module input is a false `E0353`

`v(o, gnd) +> ddt(i(a, gnd)) + delay(i(a, gnd), 1n); i(a, gnd) +> 1.0;` gives `E0353`: "the flow of a branch without a potential contribution is read where the analog block holds no sum of it". The raise is at `crates/piperine-language/src/elaboration/analog/branch_flows.rs:69-73`.

The input of a core module is lowered in `AnalogLowering::standalone_scope` (`analog/derivatives.rs:130-156`), which does not carry `scope.analog.flow_sums`. So `ddt`, `delay`, `noise`, `limit`, `last_accepted` and `convolve` inputs all see no sum. No cycle exists: the add does not read the flow. No test covers the case.

**Fix**: carry the flow sums into the standalone scope, so the read is the local after the adds, as the ordering already puts them. Pin F24 by value.

### V2-4 (blocking; T105; §14.15.1, "a `linearized` input is `E0450`"): the shipped library cannot raise it

- `last_accepted_is_refused_where_a_core_module_is` (`crates/piperine-language/tests/types_analog/analog.rs:280-285`) inserts `#[stage(linearized)]` before `ac_stim` in a patched `std/core.msl`.
- In the shipped `std`, no item carries `#[stage(linearized)]`, and `last_accepted(ac_stim(1.0, None))` passes the checker (probe F22: it is refused only later, by an unrelated `P0001`).
- So the test does not prove the behaviour as the user meets it. §14.15.1 is not true of the shipped language.

**Fix**: declare `ac_stim`'s result `#[stage(linearized)]` in `std/core.msl` (T96 reads it). Otherwise make the namespace classification give `linearized`. Re-pin the test on the shipped library.

### V2-5 (blocking, a spec text fix; T106; §14.15.9 and §14.15.8): "a jump solve accepts nothing" is false, and neither rule has a test

- §14.15.9 (`part_iv_behavior.md:1207-1208`) says a jump solve "accepts nothing, so it reads what the step of that point reads".
- The zero-width solve (`crates/piperine-solver/src/analyses/transient/attempt.rs:595-620`) replaces the recorded point at `t` and calls `accepted`, which reaches `AnalogAssembly::accept` (`crates/piperine-analog-solver/src/device/assembly.rs:458-461`). That replaces the kept value. My breakpoint probe (9 jump steps) shows the next point reads the jump solution's input, which agrees with an accepted solve.
- §14.15.8 (a read in a reaction or event argument) has no test either.

**Fix**: amend §14.15.9 to state what the code does: the zero-width solve replaces the point at `t` and is accepted, and the next step reads its value. Add a test with a jump that pins it. Add a test of §14.15.8, or hold the sentence back until it has one.

### V2-6 (blocking, bookkeeping; T107 and the census re-pins; scope 5): the suite-report total is wrong and unguarded

- In `.specs/features/code-clarity/suite-report.md:76`, the "After" total reads 4466 tests and 146411 lines. The crate rows sum to 4503 and 147396.
- The "Difference" total (`:107`, +338) is therefore also not the sum of its rows (+444).
- The total was consistent at the phase 1 head (`8b81bd3c2`). It went wrong at `89253fdd7` (the sc-2c census re-pin), and every re-pin after it carried the error.
- `the_suite_report_has_before_and_after` (`crates/piperine-repository-guards/tests/suite/suite_report.rs`, last two statements) checks only column 5 (run seconds) of the total.
- The "Before" total (382 against 374) is historical. It also disagrees, and was already wrong on `main` before this feature.

**Fix**: re-pin the "After" and "Difference" totals as the sums. Extend the guard to assert every column of each table's total row.

### V2-7 (minor; T86 tests): the flow-sum tests read IR text, not values

`branch_flows.rs` asserts substrings:
- The guarded case checks only that `flow$0 += 3.0` exists, not that it sits under the `if`.
- The `ddx` case checks a prefix, `(flow$0 + e`.
- In the one-path test, the disjunction `first < read && second < read || first < second && second < read` reduces to its first half.

My probes show the values are right. **Fix**: add operating-point value pins (F1, F2, F7, F20) in `parity-behavior`.

### V2-8 (minor; T78, T103 tests): two rows do not discriminate

- `tangents.rs` `sm05_ac1_*` row "an early return, taken" is at x = 1.5. There the taken branch (2x = 3) and the untaken branch (3) agree, so a tangent that ignored the `return` would pass. Probe F16 shows the behaviour is right.
- `sm18_ac5_*`'s product case asserts only `ir.check().is_empty()`.

**Fix**: move the taken row to x = 2 (closed form 4). Assert the product's derivative by value.

### V2-9 (minor; doc text phase 2 landed)

- H.2 rule 11 (`appendix_h_library.md:103`) calls float `%` "the function of `Rem` for the four float widths (H.10)". H.10 has no `Rem`, and no `std` file declares one.
- §14.2.3 (`part_iv_behavior.md:886`) cites "(H.6)" for the `%` tangent. H.6 is Ranges; the rule is H.2 rule 11.
- §14.2.3 (`:870-871`) says the derivative 0 of a conversion out of `f64` "is declared in the derivative column of Appendix H". No conversion row exists, though the code gives 0 (`differentiate.rs` `Cast` arms).
- ABI §6.1.2 (`docs/abi/part_ii_tables.md:222`, `:236`) says "with no flag of presence" and "the solver keeps no flag". The solver keeps `Option<f64>` (`piperine-analog-solver/src/terms/last_accepted.rs:16-18`). A device cannot see the flag, but the sentence is literally false.
- §14.15.2 (`part_iv_behavior.md:1189-1190`) refuses a `fn` that calls `last_accepted` with `E0350`, then says such a `fn` "is callable only where a module is placed". The code and test do the former.

**Fix**: correct each sentence.

### V2-10 (minor; T84): the `abs` row differs from the code at −0.0 and NaN

The H.2 cell is `signum(x) · dx`, where `signum(-0.0)` = −1 and `signum(NaN)` = NaN (rule 5). `differentiate.rs::math` writes `if x >= 0 { dx } else { -dx }`, so it gives +dx at −0.0 and −dx at NaN.

**Fix**: write the derivative as `signum(x) · dx`, or change the cell to the code's rule.

## Phase 1 regressions seen

No phase 1 target is red at this head; every gate target that holds phase 1 work (language, parity `source_behavior` with `the_derivative_of_limexp_is_limexp`, `parity` noise, api, integrated) passes. V2-1 is in the family of phase 1 V-10 (`ddx` and a re-assigned `let`, fixed for the `let` itself by `5f599b1f9`): the fix covers `let y = ..; y = 3y; ddx(y)` (probe F12, 3) but not a `let` whose source reads a local assigned after it (F27). The phase 1 verifier should know of it.
