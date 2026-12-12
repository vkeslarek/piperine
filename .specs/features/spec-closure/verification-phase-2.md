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

## Round 2

**Verifier**: Opus, independent. It wrote none of phase 2 and none of the round 1 fixes (author != verifier).
**Head verified**: `5e3ecefe1` (branch `sc-verify2r2`, worktree `~/Git/piperine-sc-verify2r2`).
**Commits judged**: the round 1 fixes, `671df4dd1` to `5e3ecefe1`, on top of round 1's head `8c7fcb337`.
**Evidence**: the code, my own runs and my own probes. I used no implementer report as evidence. I hand-computed every expected value below.

**Verdict: FAIL.** The build is clean and every gate target passes. V2-4 to V2-10 are closed. V2-1, V2-2 and V2-3 are not:
- The V2-1 fix does not cover a `let` that holds a `limit`, an `Option` or a closure. Each still gives a silent wrong value.
- The same fix adds a new silent wrong value: a `let` bound inside a loop keeps the value of its first iteration.
- Two loops that the V2-2 ruling says run are still refused.
- A flow read that reaches a core-module input through an assignment is an internal error, `P0004`.

| Finding | Round 1 item | What is wrong |
| --- | --- | --- |
| V2R2-1 | V2-1 | `ddx` or a `delay` input that reads a `let` holding a `limit`, an `Option` or a closure reads the locals as they stand later. It gives 140 for 1.4, 14 for 1.4, and 49 for 0.49. |
| V2R2-2 | V2-1 (a regression of `4ac72dec0`) | A `let` bound inside a loop body keeps the value its first iteration froze. `ddx` gives 2.8 for 14 in a `for` and in a `while`. The replay of a `while` computes 11.2 for 11.088. |
| V2R2-3 | V2-2 | Two loops the ruling says run are refused. A `while` that assigns a `let` whose source reads another local the loop assigns is `E0416`. A `while` inside a block in the `ddx` argument is a `P0001` whose ledger row is about something else. |
| V2R2-4 | V2-3 | A flow read that reaches a `delay` input through an assignment to a `let` gives `P0004` (ill-formed IR), not the sum. |
| V2R2-5 (minor) | V2-2 | Replaying a `while` that holds an `emit` declares a second trace site that never fires. |

### Runs

Every run used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify2r2`, with `CACHEDIR.TAG` copied in. Each ran alone inside `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`, with ngspice-47 on `PATH` and `PIPERINE_NGSPICE` set. Book ran with `--test-threads=4`.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | clean: exit 0, 0 `warning`/`error` lines |
| `cargo test -p piperine-ir` | ok: 1, 171, 14, 0 |
| `cargo test -p piperine-plan` | ok: 6, 38, 75, 0 |
| `cargo test -p piperine-solver` | ok: 40, 27, 26, 1, 55, 6, 81, 122, 0 |
| `cargo test -p piperine-analog-solver` | ok: 45, 50, 22, 7, 0 |
| `cargo test -p piperine-abi` | ok: 101, 43, 48, 3 |
| `cargo test -p piperine-api --lib` | ok: 92 |
| `cargo test -p piperine-api --test session` | ok: 103 |
| `cargo test -p piperine-language` | ok: 1601 passed across its lib, doc and integration targets, 0 failed |
| `cargo test -p piperine-transpile` | ok: 78, 43, 1, 53, 52, 7, 19, 0 |
| `cargo test -p piperine-numbers` | ok: 0, 21, 4, 0 |
| `cargo test -p piperine-device-fixtures` | ok: 0, 4, 0 |
| `cargo test -p piperine-parity --test source_behavior` | ok: 114 |
| `cargo test -p piperine-parity --test parity` | ok: 65 |
| `cargo test -p piperine-parity --test source_values` | ok: 117 |
| `cargo test -p piperine-cli --test twins` | ok: 5 |
| `cargo test -p piperine --test integrated` | ok: 42 |
| `cargo test -p piperine --test book -- --test-threads=4` | ok: 401 |
| `cargo test -p piperine-repository-guards` (every guard target) | ok: 93, 0, 2, 27, 29, 5, 5, 4, 5, 41, 9, 0 |

No test failed.

### Round 1 findings, judged

| Item | Judgement |
| --- | --- |
| V2-1 | **Not closed** (V2R2-1, V2R2-2). The extension of V-10 is accepted, as ruled. `freeze_readers` (`value/assignments.rs:88`) makes every plain `let` that reads an assigned local hold its own value before the assignment. Those cases now give the hand values: round 1's F18, F26 and F27 (29.4, 2, 1.4), and probes G1 to G9, G11 to G13, G17 to G20, G33 to G37, G39 to G41 and G65 (table below). The cases it leaves out, and the loops it breaks, are wrong. |
| V2-2 | **Not closed** (V2R2-3). The replay (`value/replays.rs`) runs most `while` and `loop` forms that assign a local a `ddx` reads: F15 1.47, F25 9, G6 2.772, G25 2.8, G28 4, G29 1.47, G30 4, G32 4.2, G43 1.4, G45 1.4, G47 1.813, G49 147, G59 2.8 and G60 5.47. `LocalBindingInsideDdxArgument` is gone from the code and from the ledger. Two forms are still refused. |
| V2-3 | **Not closed** (V2R2-4). A flow read inside a core-module input now gives the sum when it is written there or in a `let` initializer: F24 1, H1 1, H2 2, H3 1.4, H5 1.7, H6 1.4 and H7 9. E0353 is raised for a true cycle only: H4 is a direct read, and H8 reads through `delay` (the patched sum would contain itself). `FlowSumContributionThatBindsLocal` is accepted as ruled: L108 is in `GAPS.md`, owner T291 (a real task, "core-module inputs through the evaluator"), and the ledger row is phase 6. A read that reaches the input through an assignment is `P0004`. |
| V2-4 | Closed. `std/core.msl:70` marks `ac_stim` `#[stage(linearized)]`, and so does the copy in `part_vii_stdlib.md`. The test is re-pinned on the shipped library (`types_analog/analog.rs:278`). My probe F22, `last_accepted(ac_stim(1.0, None))`, is now `E0450` at typeck. It is the only item marked, as §14.3.1 says. |
| V2-5 | Closed. §14.15.9 now says the jump solve replaces the recorded point and is accepted, and that it reads what the step read. My probe settles it by putting `last_accepted` on the stepping source node `p`, whose value changes across the jump; round 1 sampled the capacitor node `m`. Over 362 points and 9 jumps, every point holds exactly `v(p)` of the point before it, worst 0. If the jump were not accepted, the point after it would hold the pre-jump `v(p)`. `sm18_ac8_a_jump_solve_*` and `sm18_ac8_a_reaction_*` (§14.15.8) exist and pass. |
| V2-6 | Closed. Every total row is now its column sums: Before 374, 4059, 306, 89, 135466, 2202; After 83, 4516, 608, 6, 147579, 1377; Difference −291, +457, −825, each equal to After minus Before. `assert_total_is_the_sum` checks every column of all three tables. |
| V2-7 | Closed. `local_values.rs` pins F1, F2, F7, F8 to F11, F19 and F20 by value at the operating point. |
| V2-8 | Closed. The early-return row is at x = 2 (closed form 4, against 3 untaken). The `last_accepted` product asserts its IR and pins the value 2 (Bench17). |
| V2-9 | Closed. H.2 rule 11 now says "built-in operator", and H.10 rule 5 does give the arithmetic operators no trait. §14.2.3 cites H.2 rule 11. The conversion cell is a sentence of H.2. ABI §6.1.2 says the solver keeps whether the real was written, which the device cannot read. That matches `Option<f64>`. §14.15.2 says a `fn` that calls `last_accepted` is `E0350`. |
| V2-10 | Closed. The `abs` tangent is `signum(x) · dx` (`differentiate.rs:335-338`). |

### Probes

The probes were a temporary target, `crates/piperine-parity/tests/verify2r2_probe.rs`, over scratchpad MSL files (`verify2r2-probe/`, generated by `verify2r2-gen.py` and `verify2r2-gen2.py`). They read `v(o)` at the operating point, with `x` = `v(a)` = 0.7, and every source sits in `analog`. I removed the target before the gate, and again before the commit; the tree was clean. I reran round 1's F1 to F29: every value matches its hand value, and F3 to F5 are the refusals expected. The table lists the probes I added this round that bear on a finding.

| Probe | Source | Hand value | Result |
| --- | --- | --- | --- |
| G1 | `m = x; q = 2m; d = q·m; m = 10m; ddx(d)` (a chain) | 2.8 | 2.8 |
| G2 | the chain with `q` reassigned, `ddx(d) + ddx(q)` | 11.2 | 11.2 |
| G3, G4, G24 | `m = 10m` in an `if` arm; `d` bound in an arm | 1.4 | 1.4 |
| G5 | `m` doubled in a `for` after `let d = m·m` | 9.4 | 9.4 |
| **G7** | **`for j in 0..2 { let d = m·m; m = 3m; s += ddx(d) }`** | **14** | **2.8** |
| G8, G9 | `m *= 10`; then `d += m` | 1.4, 11.4 | 1.4, 11.4 |
| **G10** | **`let d = limit(m·m, \|new, old\| new); m = 10m; ddx(d)`** | **1.4** | **140** |
| G11, G12, G13 | a tuple, an array and a struct bound from `m`, then `m = 10m` | 2.4, 2.4, 1.4 | 2.4, 2.4, 1.4 |
| **G14** | **`let w = Some(m·m); m = 10m; ddx(w.unwrap_or(0))`** | **1.4** | **140** |
| **G15** | **`let f = \|u\| u·m; m = 10m; ddx(f(x))`; the value `f(x)` is 0.49 (capture by value, §1.5.14)** | **1.4** | **14** |
| G17, G34 | `d` reassigned between two assignments of `m` | 14.7 | 14.7 |
| G18, G19 | `d` assigned in an arm, or after an `if`/`else` that assigns `m` | 2.4, 2.94 | 2.4, 2.94 |
| **G26** | **G7 with `while n < 2`** | **14** | **2.8** |
| G35 | `d = ddx(m³)`, then `m = 10m`, `ddx(d) + d` | 5.67 | 5.67 |
| **G38** | **`let d = m·m; while k < 2 { d = d·m; m = 2m; k += 1 }; ddx(d)`** | **2.744** | **`E0416`** |
| **G42, G62** | **`ddx({ let m = x; let n = 0; while n < 2 { m = m·x; n += 1 } m }, x)`** | **1.47** | **`P0001` "an assignment to a local that is not mutable here"** |
| **G50** | **`while n < 2 { let k = 2m; s = s + k·k; m = m·x; n += 1 }; ddx(s)`** | **11.088** | **11.2** |
| G51, G56 | the values of G7's and G50's loops, `s` | 4.9, 2.9204 | 4.9, 2.9204 |
| **G52** | **G7 with the `ddx` before `m = 3m` in the body** | **14** | **2.8** |
| **G57** | **`for j in 0..2 { let d = m; d = 2d; s += ddx(d); m = 3m }`** | **8** | **6** |
| G54, G55 | the values of G10's `d` and G14's `w` | 0.49 | 0.49 |
| G63 | `delay(m, 1n)` of a `while`-assigned `m` | 0.343 | `E0416` (see the note) |
| **G66** | **`let d = limit(m·m, ..); m = 10m; delay(d, 1n)`** | **0.49** | **49** |
| G68 | an `emit` in a replayed `while` | 1.4 | 1.4; a second trace site (V2R2-5) |
| **H11, H12** | **`let k = 0; k = 2·i(a); .. delay(k, 1n); i(a) +> 1.5`** | **3** | **`P0004`** |
| **H15** | **`k = i(a)` under a true `if`, `delay(k, 1n)`** | **1.5** | **`P0004`** |
| **H16** | **`let k = i(a); k = 2k; delay(k, 1n)`** | **3** | **`P0004`** |
| H13, H14 | the flow in a frozen `let`, or in an assignment, read by `ddx` | 2 | 2 |

Note on G63: replays.rs refuses a core-module input that reads a `while`-assigned local by `E0416`, though §11 rule 12 asks a constant trip count only of a loop that holds a contribution or a placement. The case is outside the V2-2 ruling (which is about `ddx`) and older than phase 2. Phase 6's ledger row `BreakContinueOrNestedWhileInLoop` ("else E0416") owns it, so I raise no finding.

### Findings

#### V2R2-1 (blocking; V2-1, §14.2.3 "The unit"): a `let` that holds a `limit`, an `Option` or a closure still reads later locals

`holds_a_value_read_from` (`crates/piperine-language/src/elaboration/value/assignments.rs:110-113`) decides which `let`s `freeze_readers` holds. It leaves out a candidate of type `Option` or `Fn`, and one in `scope.analog.limit_results`. A standalone read of such a `let` still inlines its source over the locals as they stand at the read.

**Failure scenarios**, with x = 0.7:
- G10, `let m = x; let d = limit(m * m, |new, old| new); m = m * 10.0; ddx(d, x)`, gives 140. The right value is 1.4.
- G66, the same `d` read as `delay(d, 1n)`, gives 49 at the operating point. The right value is 0.49. This is a silent wrong value, not just a wrong derivative.
- G14, `let w = Some(m * m); m = m * 10.0; ddx(w.unwrap_or(0.0), x)`, gives 140. The right value is 1.4.
- G15, `let f = |u: f64| u * m; m = m * 10.0; ddx(f(x), x)`, gives 14. The right value is 1.4. The value `f(x)` is 0.49, so the derivative disagrees with the value. A closure captures by value where it is made (§1.5.14, Part I l. 531).

**Fix**: hold those `let`s too, so each keeps the value it was bound to. Pin G10, G14, G15 and G66 by value in `parity-behavior`.

#### V2R2-2 (blocking; a regression of `4ac72dec0`): a `let` bound inside a loop keeps its first iteration's frozen value

`freeze_readers` (`value/assignments.rs:88-104`) writes the held value of a reader into `scope.values.assigned_values`. Nothing removes that entry when the `let` is bound again. `lower_let` (`value/expressions.rs:778-781`) only re-inserts `let_sources`. The only writers of `assigned_values` are `assignments.rs:74, 78, 96, 101` and `replays.rs:77`. So in every unrolled iteration after the first, and in the replay of a `while`, the `let` reads the value frozen in iteration 0.

**Failure scenarios**, with x = 0.7:
- G7, `let m = x; let s = 0.0; for j in 0..2 { let d = m * m; m = m * 3.0; s = s + ddx(d, x); }`, gives 2.8. The right value is 2x + 18x = 14.
- G52 moves the `ddx` before `m = m * 3.0` in the body, and still gives 2.8.
- G26 is G7 as a `while`: 2.8, where 14 is right.
- G50, `while n < 2 { let k = m * 2.0; s = s + k * k; m = m * x; n += 1; } ddx(s, x)`, gives 11.2. The right value is 8x + 16x³ = 11.088. The replay itself computes `s` from the frozen `k`, while the loop that runs gives the right value of `s` (G56: 2.9204).

Before `4ac72dec0` no reader was frozen, so G7 and G52 read the source over the current `m`, which is right in each iteration. That is why I call this a regression.

G57, `for j in 0..2 { let d = m; d = d * 2.0; s = s + ddx(d, x); m = m * 3.0; }`, gives 6. The right value is 2 + 6 = 8. It is the same missing reset on the V-10 path, where the assignment's own value is held, and I do not attribute it to one commit.

**Fix**: when a `let` is bound, unrolled iteration or replay alike, drop what it held: its `assigned_values`, `unreadable` and `replay_held` entries. Pin G7, G26, G50, G52 and G57 by value.

#### V2R2-3 (blocking; V2-2, §14.2.3, §11 rule 12): two loops the ruling says run are refused

- G38: `let m = x; let d = m * m; let k = 0; while k < 2 { d = d * m; m = m * 2.0; k += 1; } v(o, gnd) +> ddx(d, x);` gives `E0416`. The right value is 8x³ = 2.744.
  - The loop holds no contribution or placement, so the ruling says it runs as written.
  - With `let d = 1.0` (G59, 2.8) the same loop runs, so the refusal comes from `d`'s source reading `m`, which the loop also assigns.
  - The `E0416` is the one `tracked_value` reports (`value/assignments.rs:186-199`). It survives because the replay of the loop does not take `d`.
- G62 (and G42): `ddx({ let m = x; let n = 0; while n < 2 { m = m * x; n += 1; } m }, x)` gives `P0001` "an assignment to a local that is not mutable here is not supported yet". The right value is 3x² = 1.47.
  - The raise is at `value/control.rs:93`: in the `ddx` argument a block's `let` is inlined (`inline_lets`), so it binds no local the loop can assign.
  - That ledger row (`AssignmentToLocalThatIsNotMutable`, phase 4) is about "a field or element of a local is a place; anything else E0183". It does not cover this case.
  - `spec.md` (the row of `ddx` of a block) and `compat/phase-2.md` both say a loop that yields a value there "is differentiated as written". §14.2.3 says a `while` is differentiated like any other form. Only `(loop { break 1.0; })` is tested.

**Fix**: run both forms through the replay, or through the locals the argument now may bind, as written. Pin G38 and G62 by value.

#### V2R2-4 (blocking; V2-3, §11 rule 1, the ruling "a flow read inside a core-module input gives the sum"): a flow read reached through an assignment is `P0004`

- H16, `let k = i(a, gnd); k = k * 2.0; v(o, gnd) +> delay(k, 1n); i(a, gnd) +> 1.5;`, gives `P0004`: "internal error: elaboration produced an ill-formed IR: flow of branch 0, which the body does not drive with a potential contribution (body H16 delay 0 …)". The right value is 3.
- So do H11 and H12 (`let k = 0.0; k = i(a, gnd) * 2.0;` read by `delay`, with or without `ddt`; the right value is 3), and H15 (`k = i(a, gnd)` under a true `if`; the right value is 1.5).
- The assigned value of a `let` is lowered where code stands alone, so it reads the flow there. That read does not become the patched sum (`branch_flows.rs:118-148` collects the read branches from core-module arguments and `let` initializers only, and `patch_flow_read` at `:259-273` patches only placeholders that its terms cover), so the raw flow reaches the IR check.
- `P0004` is an internal error, not a named refusal, and the ruling asks for the sum.

**Fix**: lower the assigned value's flow read as a patched placeholder whose branch is recorded, so its terms are collected. Pin H11, H15 and H16 by value.

#### V2R2-5 (minor; V2-2): the replay of a loop that holds an `emit` declares a second trace site

For G68, `while n < 2 { m = m * x; emit("t", v: m); n += 1; } v(o, gnd) +> ddx(m, x);`, the IR declares `trace0 "t"` and `trace1 "t"`. The replay lowers the loop body again (`value/replays.rs:66-67`), and `trace1` stands only in the replayed block, which the tangent block does not keep. So the body lists a trace site that never fires. The value is right (1.4).

**Fix**: lower the replay without making the sites of the loop body again (reuse them), or check that no trace site is added. Pin with an IR test that counts the trace sites.

### Regressions and the spec

- **Phase 1** (passed round 5 at `c70244c78`, an ancestor of this head) and **phase 2**: every gate target is green. The new silent values are V2R2-2.
- **The spec is never ahead of the code.** I checked every sentence the fixes landed in `docs/spec/`, `docs/abi/` and `docs/book/` (the Book was not touched):
  - These hold against the code and my probes: H.2 (conversion cell and rule 11), §14.2.3 (the H.2 citations), §14.3.1, §14.15.2, §14.15.9, ABI §6.1.2 and the `std` copy in Part VII.
  - Two sentences are still ahead of the code: §14.2.3's "a `while` … is differentiated like any other form" (V2R2-3, G62) and "the tangent statements of the statement prefix … exist" (V2R2-1, V2R2-2).

## Round 3

**Verifier**: Opus, independent (lane `verify23`). It wrote none of the fixes.
**Head verified**: `sc-23-int` `68d4d4b06` ("chore: merge the phase 3 fixes"), on branch `sc-verify23`, worktree `~/Git/piperine-sc-verify23`.
**Commits judged** (phase 2 side): `901f38b67` (V2R2-1, 2), `73c701bf9` (V2R2-3), `b733ced92` (V2R2-4), `4d36cdfe0` (V2R2-5), `b579f1804`
(V3-1, the fresh locals of a `ddx` argument), `81d86a55d`, `fe121ecae`, `811a31b4b` (tangent twins of a `ddx` in a runtime loop),
`0836df530` and `deb761adb` (`limit` under a condition and in loops), with the spec text they landed.
**Evidence**: the code, my own runs and my own probes. No implementer report was used as evidence.

**Verdict: FAIL.** The five round 2 findings are closed: every round 2 probe gives its hand value, and so do 27 new probes of the
"a `let` reads the value its source had where it was bound" rule. The build is clean and every gate target passes. But the new
forward-mode loop tangents, which this round added beyond the findings, fail on ordinary programs, and one of them leaves a silent
zero tangent in the IR. A `limit` in a constant-trip `for` is refused by an `E0416` that the spec row does not allow.

| Finding | Area | What is wrong |
| --- | --- | --- |
| V23-1 | loop tangents | A `ddx` in a runtime loop whose result is stored in a local (`r = ddx(m, x)`) is a `rustc` error ("a transpiler defect", `cannot find value r_stangent`). 16 of my 24 loop probes fail this way. |
| V23-2 | loop tangents | A local bound by a pattern in such a loop (`if let`, a `match` arm, a destructuring `let`, a tuple pattern over a non-literal, a `for` element) has no twin: the IR differentiates it as a constant (`s$tangent = s$tangent`). Today a second transpiler error hides the wrong value. |
| V23-3 | loop tangents | Two more legal forms are refused by the wrong rule: a `ddx` after a loop that holds a `ddx` is `E0416`; a closure call assigned inside such a loop is `E0459`. |
| V23-4 | `limit` | A `limit` in a `for` with a constant trip count is `E0416`, unless something else in the body unrolls the loop. The `E0416` row says "a loop whose trip count is not a constant". |
| V23-5 (minor) | COMPAT-01 | No compatibility row records what this round changed: a `ddx` in a runtime loop (`E0416` before, now runs), a `limit` in a `while` (`P0004` before, now `E0416`), a `limit` in an unrolled `for` (a link error before, now one site per copy). |

### Runs

Every run used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify23`, with `CACHEDIR.TAG` copied in, `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0`, ngspice-47 on `PATH` and `PIPERINE_NGSPICE` set. Each test target ran alone inside
`systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`, as `nice cargo test -j 4`. Book ran with `--test-threads=4`.

| Run | Result (passed per binary) |
| --- | --- |
| `cargo build --workspace --all-targets` | clean: exit 0, 0 `warning`/`error` lines (7 m 37 s) |
| `cargo test -p piperine-ir` | ok: 1, 173, 14, 0 (188) |
| `cargo test -p piperine-plan` | ok: 6, 38, 75, 0 (119) |
| `cargo test -p piperine-solver` | ok: 40, 27, 26, 1, 55, 6, 81, 122, 0 (358) |
| `cargo test -p piperine-analog-solver` | ok: 45, 50, 22, 7, 0 (124) |
| `cargo test -p piperine-abi` | ok: 101, 43, 48, 3 (195) |
| `cargo test -p piperine-api --lib` | ok: 92 |
| `cargo test -p piperine-api --test session` | ok: 110 |
| `cargo test -p piperine-language` (every target) | ok: 1622 passed across 19 binaries, 0 failed |
| `cargo test -p piperine-transpile` | ok: 78, 43, 1, 53, 52, 7, 19, 0 (253) |
| `cargo test -p piperine-numbers` | ok: 0, 21, 4, 0 (25) |
| `cargo test -p piperine-device-fixtures` | ok: 0, 4, 0 (4) |
| `cargo test -p piperine-parity --test source_behavior` | ok: 129 |
| `cargo test -p piperine-parity --test parity` | ok: 65 |
| `cargo test -p piperine-parity --test source_values` | ok: 119 |
| `cargo test -p piperine-parity --test source_structure` | ok: 122 |
| `cargo test -p piperine-cli --test twins` | ok: 5 |
| `cargo test -p piperine --test integrated` | ok: 42 |
| `cargo test -p piperine-repository-guards` (every guard target) | ok: 93, 0, 2, 27, 29, 5, 5, 4, 5, 41, 9, 0 (220) |
| `cargo test -p piperine --test book -- --test-threads=4` | ok: 401 |

No test failed. The probes were a temporary target, `crates/piperine-parity/tests/verify23_probe.rs`, over one MSL file per probe in the
scratchpad (`verify23-probe/`, generated by `verify23-gen.py`); I removed it before the gate and the tree was clean. The phase 3 probes ran
with this build's `piperine check` and `piperine run` (`/var/tmp/piperine-tmp-closure-verify23/probes/`).

### Round 2 findings, judged

| Item | Judgement |
| --- | --- |
| V2R2-1 | Closed. `freeze_readers` and its whitelist are gone. `ValueLowering::bind_source` (`value/environment.rs:35-43`) records the `BoundEnvironment` of every binding, and every read of a `let`'s source enters it (`value_before`, `assignments.rs:236-239`; the plain read, `expressions.rs:496-501`; `Option` sources, `compound.rs:306-311`; a closure call, `closures.rs:146-155`). G10 1.4, G14 1.4, G15 1.4 (value 0.49), G66 0.49. |
| V2R2-2 | Closed. Binding a `let` removes what the name held (`environment.rs:36-39`), so each iteration and each replay binds anew. G7 14, G26 14, G50 11.088, G52 14, G57 8. |
| V2R2-3 | Closed. G38 2.744 and G42/G62 1.47. |
| V2R2-4 | Closed. H11 3, H12 3, H15 1.5, H16 3. My new H20 (the flow assigned in both arms of an `if`) 1.5, H21 (a `let` bound from the flow, the flow's `let` then reassigned) 3, H22 (two flow contributions, then `k = (i + 1) · 2`) 6. |
| V2R2-5 | Closed. G68's IR declares one trace site, `trace0 "t"`. |

Round 1's F1 to F29 and round 2's G and H probes were all rerun (105 designs): every value matches its hand value. The refusals are
the ones round 2 recorded as expected (F3 to F5, G44, H4, H8, H9; G63 is `E0416`, owned by phase 6 as round 2 noted).

### The `let` rule (`BoundEnvironment`), probed as new code

x = `v(a)` = 0.7. Each probe is its own design, read at the operating point. All 27 give the hand value:

| Probe | Source | Hand | Result |
| --- | --- | --- | --- |
| J1 | a chain `p = 2m; d = p·m`, then `m` and `p` reassigned; `ddx(d)` and `delay(d)` | 2.8, 0.98 | 2.8, 0.98 |
| J2 | `let e = m·m` bound in an `if` arm, then `m = 10m; d = e` | 1.4, 0.49 | 1.4, 0.49 |
| J3, J4 | an element and a field read into `d`, then the element or field reassigned | 2.8 and 0.98; 1.89 | the same |
| J5 | `l = limit(m·m); d = l·m; m = 10m` | 1.47, 0.343 | the same |
| J6 | closures `f = \|u\| u·m; g = \|u\| f(u) + m`, then `m = 10m`; `g(1)`, `ddx(g(1))`, `delay(f(2))` | 1.4, 2, 1.4 | the same |
| J7, J13 | `w = Some(m)`, `z = w.map(\|y\| y·m)`, then `m` reassigned | 3 and 2.1; 1.47 | the same |
| J8, J9, J14, J15 | a shadowing `let d = d·m`; a `let` over an assigned `let`; a tuple; `d` reassigned between assignments of `m` | 1.47, 7.49, 3.78, 6.89 | the same |
| J10, J16, J17, J18 | unrolled `for` bodies that bind a `let`, a closure or an `Option` from `m`, then reassign `m` | 10.2, 6.8, 7.56, 6.8 | the same |
| J11, J12 | `m` assigned in both arms of an `if`; a `limit` bound under an `if` | 5.6, 1.4 | the same |
| J19, J20, J21 | a closure over a closure across two assignments; a shadowing `let` in an arm; a `let` over a `limit` result across assignments | 3.4, 11.9, 5.1 | the same |

I found no silent wrong value in this mechanism.

### The loop tangents (`analog/loop_tangents.rs`), probed as new code

Each probe holds `let r = 0.0; let n = 0;` and a `while` (a loop that stays a loop) with a `ddx` in its body.

| Probe | Body | Hand | Result |
| --- | --- | --- | --- |
| K3 | a nested `while` doubling `m`, `r = r + ddx(m)` | 2.772 | 2.772 |
| K30, K31 | `m = m·x; s = s + ddx(m)` (into `s` or into `r`) | 2.87 | 2.87 |
| K25, K26 | `ddx` of a local the loop does not assign; the value `s + m` | 2, 3.213 | 2, 3.213 |
| K10c | `m = sq(m)·x` through a `fn`, `r = r + ddx(m)` | 2.47 | 2.47 |
| K19 (round 2's G38) | `d = d·m; m = 2m` | 2.744 | 2.744 |
| K23 | a `while` inside the `ddx` argument over a loop-assigned `m` | 2.94 | 2.94 |
| K2v, K10v | values of two mutually dependent locals, and of a captured closure | 2.366, 0.49 | the same |
| **K1, K2, K4, K6, K7, K7i, K8, K9, K12, K16, K17, K18, K20, K21, K22, K24** | **`r = ddx(..)`: a chain, two mutually dependent locals (`t = a; a = a·b + x; b = t·x`, 6.74), `break` under a condition (1.47), a struct field (1.4), an array element and a run-time index (1.47, 2.4), an `Option` read (1.4), a `fn` (1.372), `m *= m` (1.372), an `if`/`else` per iteration (4)** | **as listed** | **`rustc` refused the generated source: `cannot find value r_stangent` (V23-1)** |
| **K11s, K13s, K14s, K15s, K27s, K29s** | **`s = s + q` where `q` is bound by a destructuring `let`, a `match` arm, an `if let`, a `for` element or a tuple pattern** | **6, 4.2, 3, 7, 6, 6** | **`rustc`: `cannot find value a`; the IR holds a zero tangent (V23-2)** |
| K28s | `let q = match w { Some(z) => z, None => 0.0 }` (a `let` of a name) | 3 | 3 |
| **K5** | **`r = ddx(m)` in the loop, then `ddx(m)` after it** | **2.94** | **`E0416` (V23-3)** |
| K5b | the same loop without the inner `ddx` | 1.47 | 1.47 |
| **K10** | **`let f = \|u\| u·c` (c captured), `m = f(m)` in the loop** | **1.47** | **`E0459` "a call through a `fn` pointer" (V23-3)** |

### `limit`, probed

| Probe | Source | Hand | Result |
| --- | --- | --- | --- |
| L1, L1f | `limit` under `if x > 0.5 && x < 5`; under a false `if` | 0.49, 1 | 0.49, 1. The IR site is `enabled ((x > 0.5) && (x < 5.0))` |
| L4 | `x > 0.5 && limit(x) > 0.6` | 1 | 1; `enabled (x > 0.5)` |
| L2d | `for j in 0..2 { s = s + limit(x²·(j + 1)) }; ddx(s)` | 4.2 | 4.2; two sites `L0`, `L1`, one per copy |
| L3, L5 | a `limit` in a `while`, also under an `if` there | `E0416` | `E0416` (§14.7.5a) |
| L8 | a `limit` bound before a `while`, its result read in the loop | 1.4 | 1.4 |
| **L2** | **`for j in 0..2 { s = s + limit(x·(j + 1)) }; v(o) +> s`** | **2.1** | **`E0416` "give the loop a constant trip count" (V23-4)** |

### Delay and convolve sites, the flow sum

D1 to D5 (a closure, an `Option` map, an array sum and a `fn` inside a `ddx` inside a `delay` input, and at the body level) give 1.4,
4.4, 5.9, 1.4 and 2.4, each its hand value. Round 1 of phase 3's V3-1 probes (`conv2.msl`, `delays.msl`) are closed (phase 3 report,
round 2).

### Findings

#### V23-1 (blocking): a `ddx` stored in a local inside a runtime loop does not compile

- **Where**: `crates/piperine-language/src/elaboration/analog/loop_tangents.rs:74-95` (the twins' `let`s are put in `pending`, ahead of
  the loop) and `:189-210` (`assign_twins` writes the twin inside the loop). The IR is well formed: K1's body declares
  `local mut r$tangent`, binds `let r$tangent = 0.0` before the `while` and assigns `r$tangent = 0.0` inside it. The generated Rust
  keeps the assignment and drops the `let`. A twin is not an observable, and the twin of a local that holds a `ddx` result is never read
  by a contribution, so the slice of the `terms` function seems to drop its `let` while it keeps the whole loop.
- **Scenario**: `let r = 0.0; let n = 0; let m = v(a); while n < 3 { m = m * v(a); r = ddx(m, v(a)); n += 1; } v(o) +> r;` gives
  `ProjectRejection { stage: "compile" … rustc refused the generated source … (a transpiler defect): error[E0425]: cannot find value
  r_stangent }`. Hand value: 4x³ = 1.372. Every probe of the table that stores a `ddx` with `r = ddx(..)` fails the same way, including
  the two mutually dependent locals, `break` under a condition, a struct, an array, an `Option` and a `fn`. Writing `r = 0.0 * r + ddx(..)`
  fails too. Only `s = s + ddx(..)`, whose twin reads itself, compiles. The parity tests of the commits use only that shape.
- **Fix**: give every twin `let` that a loop assigns the same liveness as the loop that assigns it (or never emit an assignment to a twin
  nothing reads). Pin K1, K2, K4, K6, K7i and K8 by value.

#### V23-2 (blocking): a local bound by a pattern in a runtime loop has no twin, so its tangent is a silent zero

- **Where**: `loop_tangents.rs:172` (`bind_twins`) is called from `lower_let` (`value/expressions.rs:805`) and the two component-`let`
  paths (`compound.rs:795`, `:841`). It is not called by `lower_destructuring_let` (`value/aggregate.rs:477`), by `lower_if_let`
  (`value/patterns.rs:508`), by the arms of `lower_match` (`compound.rs:106`) or by the element of an unrolled `for`. `Differentiation::of_held`
  reads a local with no twin as "a value the leaf does not move" (`piperine-ir/src/differentiate.rs:161-164`), and `reads_local_without_twin`
  guards only the `ddx` argument itself, not the tangent written beside an assignment.
- **Scenario**: K14s, `let s = 0.0; let w = Some(v(a)); while n < 2 { if let Some(q) = w { s = s + q; } r = r + ddx(s, v(a)); n += 1; }`.
  The IR is `while (n < 2) { if w.is { let q = w.val; s$tangent = s$tangent; s = (s + q) } … }`: the tangent of `q` is dropped. Hand
  value 1 + 2 = 3; the IR computes 0. Today the transpiler also fails (`let w_dval = a;`, the probe pin is not read), which is the only
  reason the zero does not reach a run. The same holds for a `match` arm (K13s), a destructuring `let` (K11s, K27s), a tuple pattern over
  a non-literal (K29s) and a `for` element (K15s). §14.2.3 says "a pattern binds the tangents of what it binds" and "an `if let`, a
  `let` of a pattern … are differentiated like any other form".
- **Fix**: bind the twins of every name a pattern binds where the pattern binds it, or refuse the read by name. Pin K11s, K13s, K14s and
  K15s by value.

#### V23-3 (blocking): two legal loop forms are refused by a rule that does not apply

- **`E0416` after the loop.** K5, `while n < 3 { m = m * v(a); r = ddx(m, v(a)); n += 1; } v(o) +> r + ddx(m, v(a));`, is `E0416`
  "`m` is assigned in a loop that stays a loop …" at the read after the loop. The same loop without the inner `ddx` gives the replayed
  value (K5b, 1.47). So the twins break the replay of the loop (`refuse_loop_carried_reads`, `assignments.rs:170`, against `replays.rs`).
  Hand value 2.94.
- **`E0459` for a closure.** K10, `let c = v(a); let f = |u: f64| u * c; c = 5.0; while n < 2 { m = f(m); r = ddx(f(m), v(a)); n += 1; }`,
  is `E0459` "a call through a `fn` pointer". `assign_twins` differentiates the assigned value, where a call of a `let`-bound closure is not
  expanded (`expand_closure_calls` is set only in `ddx_in_loop`, `loop_tangents.rs:234-245`). §14.2.3 keeps `E0459` for a `fn` pointer and
  dispatches an elaboration value first. Hand value 3x² = 1.47 (the value alone, K10v, gives 0.49).
- **Fix**: keep the replay of a loop that has twins, and expand a closure call in the value an assignment writes as `ddx_in_loop` does. Pin K5
  and K10 by value.

#### V23-4 (blocking): a `limit` in a constant-trip `for` is `E0416`

- **Where**: `crates/piperine-language/src/elaboration/analog/unroll.rs:169-198` (`held_by_loop`). A `limit` is not a reason to unroll,
  so a `for` that holds only a `limit` stays a loop, and `blocks.rs:279-283` refuses the `limit` there.
- **Scenario**: L2, `let s = 0.0; for j in 0..2 { s = s + limit(v(a) * (j as f64 + 1.0), |new, old| new); } v(o) +> s;`, is `E0416`
  "a `limit` inside a loop that is not unrolled is refused … give the loop a constant trip count". The trip count is the constant 2. With a
  `ddx` of `s` added (L2d) the loop unrolls and gives two sites and the right value. The `E0416` row of Part IV says "a site … inside a loop
  whose trip count is not a constant", and §14.7.5a says "a `limit` in an unrolled loop is one site per iteration". Hand value 2.1.
- **Fix**: make a `limit` in the body a reason to unroll (`UnrollHeld`), as a `delay` or a `convolve` is. Pin L2 by value.

#### V23-5 (minor): the compatibility record does not show this round's changes

`compat_ledger.tsv` and the compatibility tables of `spec.md` have no row for a `ddx` in a runtime loop (a read refused `E0416` before, it
runs now), for a `limit` in a `while` (`P0004` before, `E0416` now) or for a `limit` in an unrolled `for` (a link error before, one site per
copy now). T115's fixes each got such a row. **Fix**: add the three rows with their pinning tests.

### The spec is never ahead of the code

- §14.7.5a and the `E0416` row: §14.7.5a holds for a `while`. The row is ahead of the code for a constant-trip `for` (V23-4).
- §14.2.3: "a `while` … is differentiated like any other form" now holds (G62). "A pattern binds the tangents of what it binds" and "an
  `if let`, a `let` of a pattern …" are ahead of the code inside a runtime loop (V23-2), and so is "a loop … run as written" for the
  forms of V23-1 and V23-3.
- §14.15.9 is unchanged since round 2, where it was judged.
- `docs/abi` and `docs/book` are unchanged by these commits.

### Counts

- `unswept_count.txt` is 487, and `forms.rs` has 487 rows owned `Unswept`. `the_unswept_count_only_shrinks` passes. The drop from 488 is the
  deleted form `Method` (`df72a6f9c`); its three uses moved to `MethodOutsideCatalogue`, which already had a row.
- `refusal_ledger.tsv` has 509 rows, and the families sum to 509 = 210 + 99 + 58 + 42 + 31 + 24 + 24 + 11 + 10. The ledger tests in
  `language` pass. The `Value Method` row is gone.
- The suite report's changed rows (`piperine-api` 271, `piperine-ir` 187, `piperine-language` 1565, `piperine-parity` 723; total 4563, difference
  +504) are held by the guards' `suite` targets, which pass, as do `uncited_tests.tsv` and the proof ledger.
- `compat_ledger.tsv` changes only the two rows of V3-4 and V3-7; it misses the rows of V23-5.

## Round 4

**Verifier**: Opus, independent (lane `verify23r2`). It wrote none of the fixes.
**Head verified**: `sc-23-int2` `c4a2e1468` ("chore: merge the phase 3 round 2 fixes"), on branch `sc-verify23r2`, worktree `~/Git/piperine-sc-verify23r2`.
**Commits judged** (phase 2 side): `65aad2fba` (the slice keeps every local a kept statement writes, and the IR walk joins a statement's reads into
its writes), `f30ef4d0d` (a twin for every name a pattern binds in a loop), `2b324a81e` (a `ddx` after a `ddx` loop, a closure call in it, twins of
twins), `6b6664caf` (`UnrollHeld::Limit`), `e12d8cb06` (the two compatibility rows), `9e5645ce7` (`standing_value`, assignment to a pattern name),
with the spec text they landed (§11 rule 12, §14.2.3, the `E0416` row, §14.7.5a).
**Evidence**: the code, my own runs and my own probes. No implementer report was used as evidence.

**Verdict: FAIL.** V23-1 to V23-5 are closed: every round 3 probe gives its hand value or its designed diagnostic (129 designs), and so do 24 of my
new loop probes. The build is clean and every gate target passes. But the twins of twins are made up to the number of `ddx` calls in the loop, which
grows the generated code exponentially; the IR walk now declares partials a branch does not have; and four legal forms are refused or wrong: a
`ddx` against two probes in one loop, a `ddx` of a `ddx` after a loop, a pattern over a local assigned before it, and (older, but §11 rule 12 now
promises otherwise) a `delay` or a `last_accepted` in an unrolled `for`, which reads the first copy's input in every copy.

| Finding | Area | What is wrong |
| --- | --- | --- |
| V23R2-1 | twins of twins | The order of the twins is the number of `ddx` calls in the loop body, not the order a `ddx` reads. A loop with 12 first-order `ddx` calls prints 66 MB of Rust (17 KB at `68d4d4b06`), 89 s to elaborate and print. |
| V23R2-2 | IR walk (T53) | `reach_writes` joins everything a top-level statement evaluates into every branch it contributes to: an `if` whose arms bind `let`s for two branches declares the cross partials, structurally zero (4 partials become 6). |
| V23R2-3 | loop tangents | A runtime loop whose `ddx` calls name two different probes is `P0001` "a name with no value here". Hand value 2.04. |
| V23R2-4 | loop tangents | A `ddx` of a `ddx` read after a runtime loop is `E0416`, with or without a `ddx` inside the loop. Hand values 4.2, 8.4. |
| V23R2-5 | §11 rule 12 | A `delay` or a `last_accepted` in a constant-trip `for` is one site, made from the first copy's input and read by every copy: a silent wrong value (1.4 for 2.1; 2.1 for 4.2). Older than this round, but the rule 12 sentence this round landed says "one copy per iteration". |
| V23R2-6 | pattern names | A pattern over a local assigned before the pattern (`t = (x², 3); let (p, q) = t; ddx(p·q)`) is `P0001` "a name with no value here". The value runs (1.47); hand value of the `ddx` 4.2. |

### Runs

Every run used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify23r2`, with `CACHEDIR.TAG` copied in, `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0`, ngspice-47 on `PATH` and `PIPERINE_NGSPICE` set. Each test target ran alone inside
`systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`, as `nice cargo test -j 4`. Book ran with `--test-threads=4`.

| Run | Result (passed per binary) |
| --- | --- |
| `cargo build --workspace --all-targets` | clean: exit 0, 0 `warning`/`error` lines (6 m 23 s) |
| `cargo test -p piperine-ir` | ok: 1, 173, 15, 0 (189) |
| `cargo test -p piperine-plan` | ok: 6, 38, 76, 0 (120) |
| `cargo test -p piperine-solver` | ok: 40, 27, 26, 1, 55, 6, 81, 122, 0 (358) |
| `cargo test -p piperine-analog-solver` | ok: 45, 50, 22, 7, 0 (124) |
| `cargo test -p piperine-abi` | ok: 101, 43, 48, 3 (195) |
| `cargo test -p piperine-api --lib` | ok: 92 |
| `cargo test -p piperine-api --test session` | ok: 114 |
| `cargo test -p piperine-language` (every target) | ok: 1625 passed across 19 binaries, 0 failed |
| `cargo test -p piperine-transpile` | ok: 78, 43, 1, 53, 52, 7, 19, 0 (253); the panics in the log are the mutation test's own |
| `cargo test -p piperine-numbers` | ok: 0, 21, 4, 0 (25) |
| `cargo test -p piperine-device-fixtures` | ok: 0, 4, 0 (4) |
| `cargo test -p piperine-parity --test source_behavior` | ok: 136 |
| `cargo test -p piperine-parity --test parity` | ok: 67 |
| `cargo test -p piperine-parity --test source_values` | ok: 119 |
| `cargo test -p piperine-parity --test source_structure` | ok: 122 |
| `cargo test -p piperine-cli --test twins` | ok: 5 |
| `cargo test -p piperine --test scenarios` | ok: 27 (`tf_current` among them) |
| `cargo test -p piperine --test integrated` | ok: 42 |
| `cargo test -p piperine-repository-guards` (every guard target) | ok: 93, 0, 2, 27, 29, 5, 5, 4, 5, 41, 9, 0 (220) |
| `cargo test -p piperine --test book -- --test-threads=4` | ok: 401 |

No test failed.

The probes were a temporary target, `crates/piperine-parity/tests/verify23r2_probe.rs`, over one MSL file per probe in the scratchpad
(`verify23r2-probe/`, generated by `verify23r2-gen.py`, a copy of round 3's generator with my probes added); I removed it before the gate and the
tree was clean. The before figures of V23R2-1 and V23R2-2 come from the same target built at `68d4d4b06` in a throwaway worktree, since removed.

### Round 3 findings, judged

| Item | Judgement |
| --- | --- |
| V23-1 | Closed. K1 1.372, K2 6.74, K4 1.47, K6 1.4, K7 1.47, K7i 2.4, K8 1.4, K9 1.372, K16 1.372, K17 1.372, K18 2, K20 2.8, K21 1.4, K22 2.94, K24 4, and each `r = 0·r + ddx(..)` twin the same. The transpile slice keeps the `let` of every local a kept statement writes (`print/analog.rs:295`, `written_by`). |
| V23-2 | Closed inside the loop. K11s 6, K13s 4.2, K14s 3, K15s 7, K27s 6, K29s 6, K28s 3; the value probes K14n 1.4, K11n 2.8. But see V23R2-6 for a pattern over an assigned local. |
| V23-3 | Closed. K5 2.94 (and K5r), K10 1.47, K10v 0.49, K10c 2.47. |
| V23-4 | Closed. L2 2.1; L2d 4.2; L3, L5 `E0416` naming a `limit` and §11 rule 12; L8 1.4; L1 0.49, L1f 1, L4 1. L6, L7 and L9 (a `limit` in a `fn` or a closure) are `E0350` at type check, a refusal by name before elaboration, as in round 3. |
| V23-5 | Closed. `compat_ledger.tsv` gains the two rows (`a_twin_has_twins_of_its_own…`, `a_limit_in_a_for_with_a_constant_trip_count…`) and `spec.md` the same two rows; the ledger test passes. The first row's "a `ddx` of a `ddx` is the second derivative; a `ddx` read after the loop reads the loop replayed with its twins" is ahead of the code (V23R2-3, V23R2-4). |

The J probes (27), the D probes (5) and the H probes (3) of round 3 all give their hand values again (J1 2.8 … J21 5.1; D1 1.4, D2 4.4, D3 5.9,
D4 1.4, D5 2.4; H20 1.5, H21 3, H22 6). K10b is `E0450` (a closure that reads a probe), a probe of round 3 that type check refuses by name.

### New work, probed

x = `v(a)` = 0.7 (and `v(b)` = 0.5 where a second probe is named); each probe is its own design, read at the operating point.

| Probe | Body | Hand | Result |
| --- | --- | --- | --- |
| N1 | nested `while`s, `ddx` at both levels (`s = s + ddx(m)` inside, `r = r + s + ddx(m)` outside) | 8.014 | 8.014 |
| N2, N2v | `continue` under a condition, `r = r + ddx(m)`; the value | 3.87, 0.343 | the same |
| N3 | `let k = match n { 0 => x, 1 => x², _ => 2 }` per iteration | 9.14 | 9.14 |
| N4b, N4c | a `match` that rebinds `z` from an `Option` made each iteration (`Some(m·x)`; `if n > 0 { Some(m) } else { None }`) | 3.87 | 3.87 |
| N5b | an `Option` mapped by a closure over a captured local, unwrapped, summed | 4.242 | 4.242 |
| N7, N7s | `d = ddx(m)` stored, `r = ddx(ddx(d))` (third derivative), assigned and summed | 16.8, 22.8 | the same |
| N8c, N8e | `d = ddx(m)` stored in the loop, `ddx(d)` or `ddx(m) + d` after it | 4.2, 2.94 | the same |
| N9 | `ddx(ddx(m·m))` in an inner loop over an outer-assigned `m` | 15.76 | 15.76 |
| N10, N10r | `loop` with `break` and `continue`, `ddx` after it and inside it | 1.4, 2.4 | the same |
| N11 | a `for` over a run-time range | 3.87 | 3.87 |
| N12 | a name an `if let` binds, assigned in the arm | 4.2 | 4.2 |
| N13, N16, N17 | a tuple pattern over loop-carried values; `ddx(ddx(m³))` across an assignment; an array pattern | 2.4, 7.203, 4.8 | the same |
| N15 | an inner loop with `continue`, `ddx(m·m)` of an outer-assigned `m` | 5.544 | 5.544 |
| C1 | a closure made inside the loop over a loop-assigned local, `ddx(f(x))` | 2.87 | 2.87 |
| Y1, Y2, XY1 | `ddx` against `v(b)` alone (once, twice) in the loop; against both probes after it | 1.19, 2.38, 0.84 | the same |
| ZX1 … ZX12 | `m = m·u·w + u`, `r = r + k·ddx(m)` written as k calls | 3.55·k | 3.55·k (k = 1, 2, 4, 6, 8); the cost is V23R2-1 |
| N18, N20, N22 | a `limit` and a `delay` in one constant `for`; two nested constant `for`s; `continue` in a constant `for` | 3.5, 6.3, 2.8 | the same |
| N19, N21, LA1b | a `delay` in a `while`; a `limit` in a `for` over a run-time range; a `last_accepted` in a `while` | `E0416` | `E0416`, each naming the site and §11 rule 12 |
| P2, P3, P4, P6 | a pattern name assigned, then `ddx`; the scrutinee assigned after the pattern; a `for` over tuples; a `match` arm name assigned | 4.41, 2, 5, 2.8 | the same |
| **XYs, N23, Z2…Z8** | **`ddx(m, v(a))` and `ddx(m, v(b))` in one loop** | **2.04, 2.04, 5.23 …** | **`P0001` "a name with no value here" (V23R2-3)** |
| **N8, N8b, N8d, N14** | **`ddx(ddx(m))` after a loop (no `ddx` inside; a `ddx` inside; a `ddx(ddx)` inside; a struct field)** | **4.2, 8.4, 8.4, 4.2** | **`E0416` "`m` is assigned in a loop that stays a loop" (V23R2-4)** |
| **DL2b, DL2k, DL3** | **`for j in 0..2 { s = s + delay(x·(j + 1), 1n) }` (and with a `let`, and three copies)** | **2.1, 2.1, 4.2** | **1.4, 1.4, 2.1 (V23R2-5)** |
| **P1** | **`let t = (x, 2); t = (x², 3); let (p, q) = t; ddx(p·q)`** | **4.2** | **`P0001` (V23R2-6); the value P1b gives 1.47** |

Refused by an existing rule, as expected: N4, N4v, N6 (`P0001`, an assignment to an `Option` local), P5 (`P0001`, an assignment under an `if let`).

### The cost of the new walk and slice ("pay only when read", T53)

The generated Rust of each design at `68d4d4b06` and at `c4a2e1468`, printed by `Transpiler::source` (bytes, lines, `let`s, `;`):

| Design | Before | After |
| --- | --- | --- |
| `examples/buck/benches/startup.msl` `Startup` (digital controller and analog stage) | 411 240 B, 6 755, 767, 2 743 | identical |
| `examples/rc/benches/step.msl` `Step` (analog bench) | 28 516 B, 528, 42, 175 | identical |
| `crates/piperine-parity/tests/scale/compact.msl` `ScaleBench` (5 000-line compact model) | 7 451 451 B, 112 699, 4 033, 6 192 | identical |
| round 3's `slice.msl` (a loop writes a local the output does not read) | 12 745 B, 232, 18, 83 | identical |
| `region.msl`: `if v(c) > 0.1 { let x = v(a)²; i(a) +> x; let y = 2 v(b); i(b) +> y } else { … }` | 14 053 B, 254, 19, 92; 4 partials | 14 573 B, 264, 19, 96; 6 partials (V23R2-2) |
| ZX4 / ZX8 / ZX12 (4, 8, 12 `ddx` calls in one `while`) | 16 818 / 16 870 / 17 018 B | 23 986 / 612 990 / 65 797 818 B (V23R2-1) |

The bench designs pay nothing, and round 3's `slice.msl` prints the same source as before. The cost appears where the two new mechanisms
over-approximate.

### Findings

#### V23R2-1 (blocking): the twins of twins grow exponentially with the number of `ddx` calls

- **Where**: `crates/piperine-language/src/elaboration/analog/loop_tangents.rs:96-120` (`ddx_variables_of` returns the count of `ddx` calls as
  `depth`), `:46-48` (`open_twins_of_twins` once per order up to `depth`), `:326` (`bind_twins` stops at `twin_order >= depth`) and `:368-390`
  (`assign_twins` writes every order). Each order is the tangent of the order below, so each order roughly doubles the expression of an
  assignment; every twin is assigned inside the kept loop, read or not.
- **Scenario**: `let r = 0.0; let n = 0; let m = 1.0; let u = v(a); let w = v(b); while n < 2 { m = m * u * w + u; r = r + ddx(m, v(a)) + … ; n += 1; } v(o) +> r;`
  with k first-order calls. The value is right (3.55·k), but the generated source is 17 KB at k = 1 and 24 KB, 75 KB, 613 KB, 6.3 MB and 66 MB at
  k = 4, 6, 8, 10, 12; elaborating and printing k = 10 and 12 took 89 s. At `68d4d4b06` the same designs print 16.8 to 17.0 KB. A loop that takes
  the slope of several quantities is an ordinary model, and its cost now depends on how many times `ddx` is written, not on what is read.
- **Fix**: make the order of the twins the order a `ddx` can read: the deepest nesting of `ddx` in the arguments of a `ddx`, plus the chains through
  locals that hold a `ddx` result (a `ddx` of a local written from a `ddx`); a loop whose calls are all first order gets first-order twins only. Pin
  ZX12 by its value and by a bound on the printed size.

#### V23R2-2 (blocking): the IR walk declares partials a branch does not have

- **Where**: `crates/piperine-ir/src/model/reading/dependencies/walk/roots.rs:233-258` (`reach_writes`). What a top-level statement evaluates
  (`evaluated`: each `let`, assignment, discarded value and condition inside it) is joined into every branch sum the statement contributes to and every
  trace site it records, not only into the locals the slice keeps. The module docs say the transpiler declares its partial pattern from these sets.
- **Scenario**: `analog for M { if v(c) > 0.1 { let x = v(a) * v(a); i(a) +> x; let y = v(b) * 2.0; i(b) +> y; } else { i(a) +> v(a); i(b) +> v(b); } }`.
  At `68d4d4b06` the body declares four partials (`d b0.flow / d a`, `/ d c`, `d b1.flow / d b`, `/ d c`); now six, adding `d b0.flow / d b` and
  `d b1.flow / d a`, both identically zero. Every model whose regions bind `let`s for several branches in one `if` (the common shape of a compact
  model) pays a structural non-zero per cross pair in the matrix, in every Newton iteration. The bench designs above do not have that shape, so they
  print the same source.
- **Fix**: keep the join for what the device code must read (the locals and inputs of the kept statement, which is what V23-1 needed), and leave the
  partial pattern of a branch to the sources of the values contributed to it and the conditions that enclose the contribution, as before. Pin `region.msl`
  at four partials.

#### V23R2-3 (blocking): a loop whose `ddx` calls name two probes is refused

- **Where**: `loop_tangents.rs:410-417` (`reads_local_with_no_twin`) called from `bind_twins` and `assign_twins` for each variable: the second-order
  twin against `v(b)` of a first-order twin against `v(a)` reads the `v(a)` twins, which are not in the `v(b)` map, so the read is refused.
- **Scenario**: `let m = 1.0; let s = 0.0; while n < 2 { m = m * v(a) * v(b); r = r + ddx(m, v(a)); s = s + ddx(m, v(b)); n += 1; } v(o) +> r + s;`
  is `P0001` "a name with no value here" (twice). Hand value: ∂(xy)/∂x + ∂(x²y²)/∂x + the same in y = 0.5 + 0.35 + 0.7 + 0.49 = 2.04. The same loop with
  both calls against `v(b)` (Y2) gives 2.38, and both probes after the loop (XY1) 0.84. §14.2.3 differentiates "against a leaf" with no limit on the
  number of leaves.
- **Fix**: give each twin of order k a twin against every probe, keyed by the probe, so that a tangent against `v(b)` of a `v(a)` twin reads the
  `v(b)` twins of what it reads (the order fix of V23R2-1 bounds the count). Pin XYs and N23 by value.

#### V23R2-4 (blocking): a `ddx` of a `ddx` after a runtime loop is `E0416`

- **Where**: the replay of a loop for a read after it (`value/replays.rs`, `refuse_loop_carried_reads` in `value/assignments.rs`): a single `ddx` after
  the loop is replayed with its twins (K5, K5b, N8c, N8e), a nested one is not.
- **Scenario**: `let m = 1.0; while n < 3 { m = m * v(a); n += 1; } v(o) +> ddx(ddx(m, v(a)), v(a));` (N8) is `E0416` "`m` is assigned in a loop that
  stays a loop …". Hand value 6x = 4.2. With `d = ddx(m)` in the loop and `ddx(d) + ddx(ddx(m))` after it (N8b), 8.4; with `d = ddx(ddx(m))` in the
  loop (N8d), 8.4; a struct field (N14), 4.2. The compatibility row this round added says "a `ddx` of a `ddx` is the second derivative; a `ddx`
  read after the loop reads the loop replayed with its twins".
- **Fix**: replay the loop with twins up to the order the read after it needs. Pin N8 and N8d by value.

#### V23R2-5 (blocking): a `delay` or a `last_accepted` in an unrolled `for` is one site for every copy

- **Where**: `crates/piperine-language/src/elaboration/analog/delays.rs:23-25`: a site is keyed by the call in the frame
  (`frames[..].delays.get(&call)`), so each unrolled copy of the same call returns the site the first copy made, with the first copy's input. The
  `last_accepted` site behaves the same (one site `last_accepted0` over `x·(0 + 1)`, read by both copies). A `limit` gets a site per copy (L2, N20).
- **Scenario**: `let s = 0.0; for j in 0..2 { s = s + delay(v(a) * (j as f64 + 1.0), 1n); } v(o) +> s;` gives 1.4 at the operating point, where the
  delayed inputs are 0.7 and 1.4: hand value 2.1. Three copies give 2.1 for 4.2. The IR shows one site, `delay0((probe(a, gnd) * ((0i32 as f64) + 1.0)), 1e-9)`,
  and `s = (s + delay0.value)` twice. Written out by hand (DL2u) the value is 2.1. The same holds at `68d4d4b06`, so it is older than this round, but
  §11 rule 12 as this round amended it says a loop that contains a site (a `limit`, a `delay`, a `convolve`, a `last_accepted`) "is unrolled, one copy
  per iteration", and §14.6 gives each call its own site. A silent wrong value.
- **Fix**: key the site by the call and the unrolled iteration (as the `limit` sites are), for `delay`, `convolve` and `last_accepted`. Pin DL2b, DL3 and
  a transient of `last_accepted` in a constant `for` by value.

#### V23R2-6 (blocking): a pattern over a local assigned before it is refused under a `ddx`

- **Where**: `crates/piperine-language/src/elaboration/value/patterns.rs:398-403` stores a pattern name's standing value only when `standing_value`
  (`loop_tangents.rs:189-201`) finds every local it reads still bound to its first value; `value/control.rs:54` drops that value at any assignment, so
  a scrutinee assigned before the pattern leaves the name with no value where a `ddx` reads it. `value_before` (`assignments.rs:228-240`) knows what
  the assignment left and is not consulted.
- **Scenario**: `let t = (v(a), 2.0); t = (v(a) * v(a), 3.0); let (p, q) = t; v(o) +> ddx(p * q, v(a));` is `P0001` "a name with no value here"
  (twice). Hand value 6x = 4.2; the value `p * q` runs (1.47). Commit `9e5645ce7` closes "a `ddx` reads a name a pattern binds, assigned or not", and
  §14.2.3 differentiates a `let` of a pattern "like any other form".
- **Fix**: build the standing value of a pattern name from what the locals it reads hold where the pattern stands (`value_before` of an assigned one),
  not only from their first binding. Pin P1 by value.

### The spec is never ahead of the code

- §11 rule 12 (amended): holds for a contribution, a placement and a `limit`; ahead of the code for a `delay`, a `convolve` site and a `last_accepted`
  (V23R2-5; the `convolve` site is keyed by the call the same way, `convolutions.rs:56`, read, not run).
- §14.7.5a and the `E0416` row: hold (L2, L3, L5, N20, N21, N22).
- §14.2.3: holds for every form of the table above except a loop with two probes (V23R2-3), a `ddx` of a `ddx` after a loop (V23R2-4) and a pattern
  over an assigned local (V23R2-6).
- `spec.md` and `compat_ledger.tsv`, the two new rows: the `limit` row holds; the `ddx` row is ahead for V23R2-3 and V23R2-4.
- `docs/abi` is unchanged. `docs/book` changed only for phase 3 (`tf`), judged there.

### Counts

- `unswept_count.txt` is 487 and `forms.rs` has 487 rows owned `Unswept`; unchanged since round 3. `the_unswept_count_only_shrinks` passes.
- `refusal_ledger.tsv` has 509 rows, unchanged; the ledger tests in `language` pass.
- `compat_ledger.tsv` has 120 rows (123 lines with its three comment lines); the two new rows name tests that exist and pass.
- The suite report's after table sums to its total row: 83 targets, 4 584 tests, 608 unit tests, 6 small targets, 148 582 lines, 1 377 s; the difference
  table's total is +525. The guards' `suite` targets, `uncited_tests.tsv` (21 new rows) and the proof ledger pass.
