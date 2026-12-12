# Spec Closure: Verification of Phase 1a (T47 to T55; T56 and T57 on hold for A4)

**Verifier**: Opus, independent. It wrote none of phase 1a (author != verifier).
**Head verified**: `b8e38b14b` (`origin/sc-0-fix`), in a detached worktree. The head holds phase 1a and the phase-0 fixes.
**Commits judged**:
- T47: `c3b2349a1`.
- T48 to T52: `f42dde541`, `cc1ee5313`, `479b68ea2`, `d1a2e479a`, `1b490a5aa`, `914cfe059`.
- T53 and T54: `e0ba5fcaa`, `48aec0c20`, `c5a823aed`, `4e6d6bd2b`, `81af068b5`, `5425fb42d`.
- T55: `dac522604`.
- The fix `48733608a`.

**Sources**: `tasks.md` (T47 to T55), `spec.md` (SM-02, SM-03 and SM-07 with their ACs, and the not-a-change sentence at line 1222), `design.md` (R-6 and the phase 1 row), `compat/phase-1.md`, `compat/draft-receivers.md`, `amendment/part_vi_io.md`, `docs/spec` (§8.3.2, §14.7.2a, §21), `docs/abi` (§6.5, Annex D), `GAPS.md`.
**Evidence**: the code, and my own runs and probes. No implementer report was used as evidence.

**Verdict: FAIL.** The build is clean and every named test passes. Six findings are blocking:

| Finding | Task | What is wrong |
| --- | --- | --- |
| V-1 | T53 | It turns a parity target red. |
| V-2 | T50 and the fix | SM-02 AC 1 still reports `P0004` in two scopes. |
| V-3 | T48 | The removed check guarded a real invariant, and its new test pins the ill-formed case. |
| V-4 | T53 | It refuses with `P0001`, with no owner, lets that SM-03 AC 1 requires. |
| V-5 | T53 | Its spec text and the `GAPS.md` H4 row were not landed. |
| V-6 | T53 | A periodic-transient refusal is unowned. |

## Runs

Every run used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify1a`, ran one at a time, and ran inside `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`. `PIPERINE_NGSPICE` was ngspice-47.

The first transpile run failed in all 39 `analog` tests with "is not inside a target directory". The cause was mine: I created the target dir with `mkdir`, so cargo wrote no `CACHEDIR.TAG`. After I added the tag, the target passed, as the table shows.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | clean: exit 0, 0 `warning`/`error` lines |
| `piperine-ir` (all) | ok: lib 1, model 155, 14 |
| `piperine-plan` (all) | ok: 6, 37, 73 |
| `piperine-transpile` (all) | ok: 78, 39, 1, 53, 52, 7, 19 |
| `piperine-solver` (all) | ok: 40, 27, 26, 1, 55, 6, 81, 119 |
| `piperine-analog-solver` (all) | ok: 45, 50, 22, 7 |
| `piperine-api --lib` | ok, 92 |
| `piperine-api --test session` | ok, 81 |
| `piperine-cli` (all) | ok: 10, 18, 120, 5 |
| `piperine-language --test elab_analog` | ok, 63 |
| `piperine-language --test spec_structure` | ok, 38 (T47's `compatibility::every_filled_row_names_a_test_that_exists` included) |
| `piperine-parity --test source_behavior` | **FAIL, 76 of 77**: `limited_exponential::the_derivative_of_limexp_is_limexp` fails with "terms: fault (status 2, code 0): 5 read buffers for 8 read cells" (V-1). The convolve group passes 5 of 5, `sm07_ac1_…` included. |
| `piperine-parity --test parity noise` | ok, 6 (`noise_diode` included: the regression that `48733608a` fixed stays fixed) |
| `piperine --test integrated` | ok, 42 |
| `piperine-repository-guards` (lib and 11 targets) | ok: 93, 2, 27, 29, 5, 5, 4, 5, 41, 9 |

## Probes

The probes were a temporary target module in `elab_analog` and two `.msl` files run through the `piperine` binary. Each was removed afterwards, and the tree was clean before the commit.

**Limit reuse (T50 and `48733608a`).** Module `M`, with `let y = limit(v(a, gnd), |n, o| n);`:

| Form | Outcome |
| --- | --- |
| `ddx(ddx(y*y, v(a)), v(a))` (nested `ddx`) | check clean, 1 site |
| `ddx` under an `if` | check clean, 1 site |
| the `limit` `let` and its `ddx` inside a nested block | check clean, 1 site |
| `ddt(y)` beside `ddx(y, ·)` | check clean |
| `delay(y, 1n)` beside `ddx(y, ·)` | check clean |
| `ddx` inside `ddt` | check clean |
| two limits, `ddx(y*z, ·)` twice | check clean, 2 sites |
| a `noise` density reading `y` beside a `ddx` | check clean |
| **`white_noise(ddx(y*y, v(a)).abs(), ..)`** | **`P0004`**: "limit outside the analog block of a body (body M noise source 0)" |
| **`delay(ddx(y*y, v(a)), 1n)`** | **`P0004`**: "limit outside the analog block of a body (body M delay 0)" |
| **`let z = limit(y * 2.0, ..); ddx(z, v(a))`** | **`P0001`**: "a local outside a function is not supported yet". No `GAPS.md` row has this text. |
| a body `let y = limit(..)` read in `on above(y - 1.0)` | `P0001`: "a `let` in the argument of an event". This is §14.7.5, held back to T274, so it is not a finding here. |

**The result of an instance (T49).** `limexp` read twice gives 1 site and a clean check. A user module `Sl(x) -> f64 { let d = ddt(x); d * 2.0 }` read twice and under `ddx` gives a clean check.

**Values through the CLI.** `a` is held at 1.5 V.

- `ddx(z*z, v(a))` prints 3.0, which is correct.
- After `y = y * 3.0`, `ddx(y, v(a))` prints **1.0**, but 3.0 is correct. A plain `let y = v(a)` behaves the same, so this predates phase 1a (V-10).

**Operating-point variables.** The source is `G` (an `analog` block) inside `Wrap` (no `analog` block), at `op`:

| Path | Outcome |
| --- | --- |
| `Top.x.g.id` | 3.0e-3, correct |
| `Top.x.g.acc`, re-assigned | 6.0e-3, the value at the block's end, correct |
| `big` and `flag` (`bool`), `n` (`i32`) | `P0001` |
| `Top.x.w` (an `f64` body `let` of a body with no `analog` block) | `P0001` |
| `Top.x.g.id` in `ac` | `E0801` |

## Findings

### V-1 (blocking; T53): `terms` now writes every operating-point variable, and a parity target is red

T53 adds an `OperatingPointVariable` write to the `terms` function of every body with an `analog` block. The commits are `e0ba5fcaa` (`plan.rs` unions the observable read sets into `terms`) and `48aec0c20`. So `terms` now reads everything that any top-level analog `let` reads.

In `series_limexp.msl`, the `let nvt = n * vt(temperature()...)` adds three reads (`n`, the temperature, and whether the run set it). `the_derivative_of_limexp_is_limexp` calls `terms` with its five reads and faults on the eight that `terms` now has. T55's gate (`parity-behavior`) ran before T53 landed, and T53's own gate does not include it, so nothing caught the break.

Two further effects follow, beyond the red test:

- Every device in every design now changes its ABI shape.
- Every top-level analog `let` is evaluated at every Newton evaluation.

ABI Annex D says: "At the accepted solution the solver evaluates the functions that write operating-point variables". That text reads as functions of their own, called at acceptance.

**Fix**: write the operating-point variables from a function of their own (one per body, a new `PlanMode`), evaluated only at an accepted solution, so the reads and writes of `terms` are unchanged. If the orchestrator keeps them in `terms` instead, the limexp test must be re-pinned exactly (eight reads, named), and the per-iteration cost must be measured.

### V-2 (blocking; T50 and `48733608a`; SM-02 AC 1): `ddx` of a `limit` result is still `P0004` in two scopes

SM-02 AC 1 says: "`ddx(e, p)` of an `e` that reads the result of a `limit` … SHALL NOT report `P0004`".

Two scopes still report it: a `ddx` inside a `noise` density and a `ddx` inside a `delay` input. The fix `48733608a` gates the bound `Limit` node on `scope.analog.differentiated`. A `ddx` nested in an `at_solution` scope is `differentiated` too, so it reads the analog block's `Limit` node from outside the block.

A third form fails differently. The bound node of a `limit` whose input reads another `let` (`limit(y * 2.0, ..)`) is used inside a standalone `ddx`, where the local `y` has no place, and the result is `P0001` "a local outside a function" with no owner.

**Fix**:
- Read the bound node only when `differentiated && !at_solution`. In an `at_solution` scope, lower the source, whose `limit` is its argument there (§14.7.4).
- For a bound `limit` whose operands read locals, lower the operands through `let_sources` (or bind the node's value as a standalone local).
- Add three tests to `named_results.rs`: `ddx` in a noise density, `ddx` in a delay input, and a `limit` of a `limit` result.

### V-3 (blocking; T48; SM-02 AC 2, R-6): the removed check guarded a real invariant, and the new test pins the ill-formed case

The removed `site_uses` counted the **distinct expression ids** that name one site: `users[site].insert(visit.id)`, where `visit.id` is the `Limit`/`Stimulus` node itself.

One result read by many expressions is one node shared by many parents. It counts as one, so the old check never refused "a result read by two expressions". T50 and T49 confirm this: the elaborator reuses the one node, and no elaborated design in any run tripped the old check.

What the old check refused was two distinct nodes claiming one site. That is still ill-formed. The transpiler takes the first statement that holds a site (`print/analog/limit.rs` `limit_site`, `print/analog/site.rs`), and every read prints the site's one value. A second node's operands are silently dropped. That breaks CLAUDE.md rule 2 (fail loud).

The new test `check::a_result_read_by_two_expressions_checks` builds exactly this case: a **new** `Stimulus` node for site 0, with a different magnitude, beside the existing one. It asserts that the case checks clean, so the test's name states something it does not test. That makes it a tautology about the wrong claim.

Two smaller points about `a_misplaced_or_duplicated_site_is_named`:
- Its name still says "duplicated", but no duplicated case remains.
- Its `if` sub-case now asserts only an absence (`under an \`if\`` count 0), which passes whether the mutation took effect or not.

On the census: COMPAT-01 AC 3 asks the user to rule. Here the orchestrator ruled (`compat/phase-1.md`, "Ruling (orchestrator, before T48)"), and `spec.md` line 1222 was amended in the same commit.

**Fix**:
1. Restore an `Ir::check` rule: "a `limit` or `ac_stim` site is one expression". Two distinct nodes of one site are a finding. Any number of parents may read the one node.
2. Rewrite `a_result_read_by_two_expressions_checks` to read one node from two parent expressions and assert `ir.check()` is empty, the whole list and not just a filtered one.
3. Keep a test that two distinct nodes of one site are named, under its true name.
4. Amend the `spec.md` sentence (and the compat row): the check that goes is "one reader", which never existed. The check that stays is "one node per site". This is a spec self-contradiction to bring to the user.

### V-4 (blocking; T53; SM-03 AC 1 and AC 2): lets with `Repr` refused by `P0001` with no owner; non-scalar body lets get `E0801`

SM-03 AC 1 covers any named `let` "of a type with `Repr`", at the top level of the body or of the `analog` block. `ObservablePath::listed` refuses with `P0001` two kinds of let:
- every `let` whose value is not an `f64`: `bool` and integers in the probes, and by the code also structs, enums, arrays, tuples and `Option`;
- every body `let` of a body with no `analog` block (`Top.x.w`).

No `GAPS.md` row owns these refusals, so they break CLAUDE.md rule 2. They also break the user's no-deferral rule.

`body_observables` also skips any body `let` that is not a scalar number, `bool` or integer, and any body `let` that places a module. Such a path then gets `E0801` ("names nothing"), but AC 2 reserves `E0801` for nested and elaboration-value lets.

**Fix**:
- Carry each observable's own layout in its `OperatingPointVariableSpecification`, from the `Repr` of its type; ABI §6.5 already allows any layout. Decode it with `TableCell::decode`.
- Give a body with no `analog` block a function that writes its observables, or fold a param-stage body `let` on the host side.
- List every body `let` with `Repr`.
- Add tests: a `bool`, an integer, a struct and an array let; a body with no `analog` block.

### V-5 (blocking; T53): its spec text was not landed, and `GAPS.md` H4 is stale

T53's What says it lands three pieces of text, and none is in `docs/spec/part_vi_io.md`. Rule 5 and the table row still read as before phase 1. The receivers are rows 359, 360 and 363 of `compat/draft-receivers.md`.

| Text (draft `amendment/part_vi_io.md`) | Receiver |
| --- | --- |
| §21 rule 5 (the named `let`s the host observes; nested is `E0801`) | row 359 |
| the table row "operating-point variables" | row 360 |
| the `let` case of the §21 `E0801` paragraph | row 363 |

`GAPS.md` H4 still says "an operating-point variable (`--print Top.g.id` is `E0801`)".

**Fix**: land the three drafts with T53's behaviour, as amended by V-4, and update H4.

### V-6 (blocking; T53): unowned refusals of an operating-point variable by analysis

- **Periodic transient**: `Probe::Variable` gives `Failure::Backend` ("a kept step of a periodic orbit holds none"). It has no `P0001`, no GAPS row and no test.
- **Analyses that use `net_of`** (tf, pz, noise output): it also gives `Failure::Backend`.
- **`ac` and `noise`**: §21 rule 6 says the variable's value in `Ac` and `Noise` is "of the operating point". The `ac` table refuses it with `E0801`. That follows the precedent for params, but the spec gives it a value.

**Fix**:
- Read the variable at each kept step of the orbit, which the step view already carries.
- For `ac` and `noise`, either print the operating-point value or get a ruling that the refusal stands.
- Any refusal that remains must be `P0001` with a GAPS owner and a test.

### V-7 (minor; T55): a finite difference reported as analytic

The approach itself is acceptable:
- The central difference of the steady gain uses `RELATIVE_STEP = 1e-6`, the same value as the sensitivity fallback's `DP_REL` in `piperine-solver/src/analyses/sensitivity.rs`. It is a step, not a tolerance.
- ABI §7.3 condition 4 gives the kernel functions no partials.
- `ToleranceContract::SENSITIVITY` (rel 1e-5, abs 1e-12) predates this phase and was not retuned.
- The test is honest. It compares against both a finite difference of two operating points and the closed form 12, and the central difference of `gain²` is exact.
- The replaced L102 boundary test is not weakened: the refusal is now computed, and the test asserts it is empty for a pin that reaches nothing and still computes the resistor's.

Three problems remain:
- The instance's derivative is reported as `SensitivityEngine::Analytic`, and the instance is not in `fallback_users`, the public list of elements that were differenced.
- The 1e-6 is a second copy of `DP_REL`.
- `spice-models` T150, the owner L102 named, is still unticked, with no note that `spec-closure` T55 closed it.

**Fix**: add the instance to `fallback_users` when a steady-gain difference was taken, or add an engine variant. Share one step constant. Add a Done note to `spice-models` T150.

### V-8 (minor; T51 and T52): observables are invisible to the IR printer and to `Ir::check`

`1b490a5aa` removed the observables from the IR printer "so no golden moves", so `{ir}` in every diagnostic hides the table. `Ir::check` does not check observables at all: the range of the expression id, its type having `Repr`, and that an `Analog` observable reads a body local. A serialized IR with a bad index would panic in the plan (`expression_type`) instead of being reported.

**Fix**: print the table and re-pin the goldens exactly, and add the three checks.

### V-9 (bookkeeping; T47)

T47's box in `tasks.md` is unticked, but its census exists and its named test passes (`spec_structure`, 38). It can be ticked.

The census missed one test whose outcome changes, `limited_exponential::the_derivative_of_limexp_is_limexp`. That is V-1: a regression, not a row.

### V-10 (out of phase scope, predates phase 1a): `ddx` ignores a re-assignment of a `let`

With `let y = v(a, gnd); y = y * 3.0; v(o) +> ddx(y, v(a, gnd));`, the result is 1.0; the correct value is 3.0. With a `limit` the result is the same.

The standalone `ddx` scope reads `let_sources` (the initializer), so the assignment is lost **silently**. No `GAPS.md` row names it. It needs an owner, probably the SM-05 / §14.2.3 tangent rewrite. Until then it should be a loud refusal (a `ddx` reading a local that is assigned after its `let`).

## Ticked boxes, judged

| Box | Judgement |
| --- | --- |
| T48 `check::a_result_read_by_two_expressions_checks`; `cargo test -p piperine-transpile` | Both pass. The test pins the ill-formed case under a false name (V-3). **Not accepted.** |
| T49 C4 `named_results::sm02_ac2_…` | Passes and is faithful. Accepted. |
| T50 C3 `named_results::sm02_ac1_…` | Passes, but AC 1 fails in noise and delay scopes (V-2). **Not accepted.** |
| T51 C7, C8 (`ir-model`) | Pass. These are IR-level unit tests of `ObservableNames`, and the elaboration tests of T52 cover the same rules end to end. Accepted, with V-8. |
| T52 `observables::a_top_level_let_of_the_analog_block_is_listed` | Passes. Accepted. |
| T53 C5, C6 (`api-session`) | Both pass. AC 1 is delivered for `f64` only (V-4), the text was not landed (V-5), and a parity target is red (V-1). **Not accepted.** |
| T54 `run::print_names_an_operating_point_let` | Passes, and is faithful through the CLI and `--csv`. Accepted. It inherits V-4. |
| T55 C16 `convolve::sm07_ac1_…` | Passes and is honest. Accepted, with V-7. |
| T47 (unticked) | The census and the guard pass. It may be ticked (V-9). |

On "in a record": SM-03 AC 1 asks for `--print`, a table column and a record. T53 wired `Column::Variable` into the transient `Recorder`/`Tap`, the per-step recording behind the table and `--csv`. An `emit` record cannot name a non-`pub` `let` of a child under §8.2. Reading "record" as the host's recording by path matches the §21 table ("probe and record by path"). I accept that reading, but it should be recorded as a decision in `STATE.md`.

## Round 2 (phase 1a round 2, phase 1b T58 to T74, and the close T75)

**Verifier**: Opus, independent. It wrote none of phase 1, of the 1a fixes (`sc-1a-fa`, `sc-1a-fb`, `sc-1a-z`) or of lanes E1, E2 and transpile/syntax.
**Head verified**: `f9e1c0e3d` (`feature/spec-closure`), in the worktree `sc-verify1`.
**Sources**: `tasks.md` T47 to T75, `spec.md` (SM-01 to SM-15), the orchestrator's rulings on V-1, V-3, V-4, V-6, V-7 and V-10, `compat/phase-1.md`, `compat_ledger.tsv`, `text_decisions.tsv`, `docs/spec`, `GAPS.md`, the code. No implementer report was used as evidence.

**Verdict: FAIL.** The build is clean and every gate target is green. Round 1's findings V-1, V-2, V-3, V-5, V-6, V-7, V-8, V-9 and V-10 are closed in the code. V-4 is not. Phase 1b has five blocking findings: a task whose own AC is a `rustc` error (R2-1), four ticked tasks whose spec text never landed (R2-2), and spec sentences the code contradicts (R2-3, R2-5). There is also R2-4, the V-4 residue.

### Runs

Every run used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify1` (with `CACHEDIR.TAG`), ran one at a time inside `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`, with ngspice-47.

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | exit 0, 0 `warning`/`error` lines |
| `piperine-ir` (all) | ok: 1, 156, 14 |
| `piperine-plan` (all) | ok: 6, 38, 75 |
| `piperine-solver` (all) | ok: 40, 27, 26, 1, 55, 6, 81, 119 |
| `piperine-analog-solver` (all) | ok: 45, 50, 22, 7 |
| `piperine-api --lib` / `--test session` | ok, 92 / ok, 86 |
| `piperine-language` (all) | ok, every target |
| `piperine-transpile` (all) | ok: 78, 42, 1, 53, 52, 7, 19 |
| `piperine-parity --test source_behavior` | ok, 88 (`the_derivative_of_limexp_is_limexp` included: V-1 closed) |
| `piperine-parity --test parity` | ok, 65 |
| `piperine-cli --test twins` | ok, 5 |
| `piperine --test integrated` | ok, 42 |
| `piperine-repository-guards` (lib and every target) | ok: 93, 2, 27, 29, 5, 5, 4, 5, 41, 9 |
| `validate_verification.py spec-closure` | 2 errors: no `verification.md`, no `proofs.md`. This is the gate of a finished feature, so it cannot pass mid-feature. |
| `check_proofs.py` | not run: it runs every proof of the whole feature, phases 2 to 14 included, and writes `proofs.md`. The phase 1 proofs were run by name above. |

### Probes (through the `piperine` binary; files in the scratchpad, none in the tree)

| Probe | Expected | Outcome |
| --- | --- | --- |
| `ddx(y)` after `if v(a) > 0 { y = y * 3 }` | 3 | 3, correct |
| the same with a `match` arm, `z * 5` | 5 | 5, correct |
| nested constant loops, `w * 2` four times | 16 | 16, correct |
| `limit(y)` with `y` assigned before it; a `limit` result copied and then assigned `* 4` | 2; 4 | 2; 4, correct |
| a loop of constant trip count that assigns, with a `break` under an `if` | 1, or a loud refusal | `P0001` "a `break` outside a loop is not supported yet" (R2-11) |
| `for k in 0..n` with `n` an `i32` param | 8 (the bounds are over a param) | `E0416` "its bounds are not expressions over params and constants"; the same for a contribution, so it predates phase 1 (R2-11) |
| an operating-point `let` of type `Option<f64>` (`if .. { Some(v(d)) } else { None }`, and `let given = g;`) | its value | **`E0801`** (R2-4) |
| a unit-and-payload enum, `u64`, `f16` lets | their values | `Shape::Line(1.5)`, 5, 1.5, correct |
| a body `let y = 2.0 * delay(v(d), 1n)` | 3.0 | **`E0801`** (R2-4) |
| a `let` of a struct without `#[derive(Repr)]` | `E0801` (rule 5) | printed `Plain { x: 1.5 }` (R2-10) |
| `--analysis tf --print g.id` (and `--print a`) | the column, or a refusal | silently not printed (R2-10) |
| `Broken` `unwrap` of a local `Option` (`None`, then `Some(2.0)`) in a design with no digital form | `E0105` naming the instance and the time; 2 for `Some` | **`rustc` refused the generated source**: "cannot find `Unwrap` in `runtime`" (R2-1) |
| the same with an unbound `Option` param `g.unwrap()` | `E0105` | `E0105: … in Top.x1 at t = 0e0 s: called Option::unwrap() on a None value`, correct |
| `fill(2.0)` in a `fn` (`r#out[2] = x`, a loop over `r#out[k] = x`, `r#out[1] += x`) | 8 | 8, correct (R2-9: no named test runs it) |
| a module-body `let gain = gain_of(3.0)` under `ddt(if gain > 0 ..)` on a 1 kV/s ramp | 3 V | 3 V, correct |
| a module-body `let held = factor;` (an `Option` param) read in the same `ddt` | 3 V | **`P0001`** "an expression the type checker gave no value type" (owner L86) (R2-7) |
| `Load(a)` (a module with a result, no value input) placed by `let`, `--print l.r` | the param (§8.3: "a placement is an instance … wherever written") | **`E0801`** (R2-3) |
| `on at({ let (t, u) = (2n, 1n); t + u })` | armed at 3 ns (§13 rule 4: "a `let` … like any") | **`P0001`** "a `let` in the argument of an event" (R2-6) |

### Round 1 findings, judged against the code

| Finding | State | Evidence |
| --- | --- | --- |
| V-1 | closed | `PlanMode::OperatingPoint` is a function of its own (`piperine-plan/src/plan/observables.rs`). It is evaluated only under `Need::ACCEPT` (`analog-solver/src/device/assembly.rs:391`, `:980`), and only for observed lets (`Observable.observed`, `Ir::with_observed`). Proven by `observables_shape.rs` (`terms` reads nothing for the let; an unread let costs nothing) and by the green limexp test. |
| V-2 | closed | `results.rs`, `with_limit_arguments`. Tests in `named_results.rs` cover noise, delay and a limit of a local; `partial.rs` checks the values (5.6). |
| V-3 | closed | `site_claims` in `check/code.rs`; `a_result_read_by_two_expressions_checks` asserts that the whole check is empty. The duplicated-site test asserts the finding again. The `spec.md` sentence was amended by the orchestrator under delegation; per COMPAT-01 AC 3 the user still has to review it. |
| V-4 | **open** (R2-4) | Every `Repr` type that the probes and the tests exercise is read, except `Option`, which gives `E0801`. A body `let` that places a core module is skipped silently. |
| V-5 | closed | §21 rule 5, the table row and the `E0801` paragraph are landed and true for `f64`, `bool`, integers, structs, arrays, tuples and enums. H4 is updated. |
| V-6 | closed | `sm03_ac1_ac_noise_and_pss_…`. `sens` refuses a variable with `P0010` before `net_of`, but no test pins that (R2-10). |
| V-7 | closed in code | `SensitivityEngine::SteadyGainDifference`, `fallback_users`, one `RELATIVE_DIFFERENCE_STEP`. The `spice-models` T150 Done note is still missing (R2-12). |
| V-8 | closed | The printer prints `observable` lines. `Ir::check` checks the range, duplicates, the code walk, `Repr` and analog locals. |
| V-9 | closed | T47 is ticked. |
| V-10 | closed, with residue (R2-11) | Straight-line, `if`, `match`, nested constant loops, fields and elements are all correct by probe. A loop with no constant trip count is `E0416`. The value part reads the limit site. |
| T56/T57, L104 | L104 exists, owned by T310, pinned by `a_value_input_that_reads_the_placer_is_inlined_and_its_current_is_e0801`, and gives `E0801` | but §8.3's first sentence claims more than the code does (R2-3) |
| SM-14 AC 2 at the api level | partly | `piperine-parity/tests/boundary/run_errors.rs::an_unwrap_of_none_under_known_control_fails_the_run_with_e0105` goes through `Session` and checks `E0105`, `Unwrap.x1` and the time, for a local. Its design needs an `Idle` digital module "so the design gets the runtime … `unwrap` live[s] in", which is the defect of R2-1. No api test covers a param. The T73 proof C29 asserts only the raw fault text (R2-9). |

### Phase 1b, per task

| Task | Judgement |
| --- | --- |
| T58 | accepted |
| T59 | **not accepted**: §14.8.1 is not landed (R2-2). The `multiplicity()` case cannot fail (R2-9). |
| T60 | **not accepted**: §14.14.12 is not landed (R2-2). C17 elaborates only and never runs (R2-9). |
| T61 | accepted |
| T62 (false premise) | accepted as elaboration. The test asserts the folded `[1.0, 6.0]` and would fail on a refusal. Nothing runs, and AC 1 says "run" (R2-9). |
| T63 | **not accepted**: §8.1.19 contradicts the code for `now()` (R2-5) |
| T64, T65 | accepted (T65 makes L97 stale, R2-8) |
| T66 | accepted. No silent 0: every flow read goes through `lower_flow_read` (`elaboration/analog/blocks.rs`), which reads the branch flow, takes a `ddx` leaf, or refuses by L73. |
| T67 (false premise) | accepted for op and transient, which run under `ToleranceContract` and would fail without T66. AC 1's `dc` is not run (R2-9). |
| T68 (false premise) | accepted (`AC_MAGNITUDE`, gain 2); §8.3.1 is landed and true |
| T69 | accepted for C25. GAPS H20 names T69 as its owner, but T69 is closed (R2-8). |
| T70 (false premise) | accepted. SM-12 AC 2 spells the array `out`, which is reserved (R2-12). |
| T71 (false premise) | **not accepted**: §1.5.12's "an element of a local array included" is not landed (R2-2). The test only counts IR statements. My probe shows the behaviour is right. |
| T72 (false premise) | **not accepted**: the benches use `analog`-block lets, not body lets. A body `let` that binds an `Option` is `P0001` (R2-7). |
| T73 (false premise) | **not accepted**: AC 1 is a `rustc` error for a local (R2-1), H.4 rule 2 is not landed (R2-2), and C29 does not prove AC 2 (R2-9) |
| T74 | **not accepted**: §13 rule 4's paragraph claims any `let` (R2-6). Re-arming is not exercised. |
| T49, T54 (false premise) | accepted: each test proves the behaviour (one binding read twice with the check empty; the CLI and `--csv` against `k·v²`) |
| T75 | Its guards pass, and the 8 rows each name a test that exists (the user approved this class of ruling). Row 6 names a weak test (R2-12). The legal-after table misses the plain `let` in `at` and the L97 initial value (R2-8). |

### Findings of round 2

**R2-1 (blocking; T73, SM-14 AC 1): `unwrap` of a local `Option` is a `rustc` error in a design with no digital form**
- **Where**:
  - `crates/piperine-transpile/src/print/expression.rs:752` prints `runtime::Unwrap::of(..)`.
  - `Unwrap` is defined only in `src/runtime/integer.rs`, which is embedded only when the design needs the integer runtime.
- **Failure**:
  - `analog for Broken { let missing: Option<f64> = Some(2.0); i(p, n) +> v(p, n) * missing.unwrap(); }`, placed with a resistor and run at `op`, gives "rustc refused the generated source … cannot find `Unwrap` in `runtime`".
  - The same with `None` gives the same error, and no `E0105`.
  - `tests/run_errors/unwrap.msl` hides the defect with an `Idle` digital module.
  - T73's commit claims "no source change was needed". Its hand-built IR test does not reach the from-source runtime selection.
- **Fix**:
  - Embed `Unwrap` whenever the printed code holds an `Expression::Unwrap`, or move it to a runtime file every design gets.
  - Add from-source tests with no digital form: `Some` gives its payload; `None` gives `E0105` naming the instance and the time, through `Session`, for both a param and a local.
  - Remove the `Idle` workaround from `unwrap.msl`.

**R2-2 (blocking; T59, T60, T71, T73): four tasks are ticked, but the spec text their What lands is not in `docs/spec`**
- **Where**:
  - §14.8.1 (`part_iv_behavior.md:1019`) is unchanged, and §14.14.12 is absent; both come from `amendment/part_iv_behavior.md`.
  - §1.5.12 (`part_i_values.md:516`) lacks "an element of a local array included".
  - H.4 rule 2 (`appendix_h_library.md:130`) lacks `E0104`/`E0105` "naming the instance and the time".
  - `text_decisions.tsv` rows 45, 46 and 50 still hold T59, T60 and T71, and `compat/draft-receivers.md` still names the four tasks as receivers.
- **Failure**: the code delivers the forms (or, for T73, is meant to), and the spec still says what it said before phase 1. No guard sees that a held row's task is ticked.
- **Fix**:
  - Land the four drafts and clear the held cells.
  - Add to the text-decision guard: a held row whose task is ticked in `tasks.md` is a fault.

**R2-3 (blocking; T56 and T57, Part III §8.3 and Appendix C.1.2): "a placement is an instance … wherever it is written" is false today beyond the value-input case**
- **Where**:
  - `docs/spec/part_iii_structure.md:497-504`; `appendix_c_implementation.md:38` and `:53`.
  - Code: `elaboration/structure/hoist.rs`. Every module with a result is inlined, as is a placement inside a behaviour block or inside a placer that has a result or a value input.
- **Failure**: `pub module Load(p: Electrical) -> f64 { r: f64 = 1k; v(p) / r }`, placed as `let l = Load(a);`, gives `--print l.r` → `E0801` "names nothing". §8.3 says it is "one instance of `M`", named like any other. Only the value-input case is excepted, and only it is covered by L104.
- **Fix**: hold the general sentence for T310, whose What lands it. Until then §8.3 and C.1.2 state every inlined case: a result, a behaviour-block placement, a placer with a result or a value input. Each is `E0801` under L104 (widen L104's text), with a test.

**R2-4 (blocking; V-4 ruling "every type with `Repr`", §21 rule 5): an `Option` let and a body let that places a core module are left out silently**
- **Where**:
  - `crates/piperine-language/src/elaboration/analog/observables.rs:32`, `note_observable`. An analog `Option` local is lowered as a flag and payload pair, so it never reaches the table.
  - `:60` skips `places_a_module(value)`, and `:70` skips a failed `lower_expression`, both without a word.
  - The session's doc (`api/src/session/observables.rs:5-6`) claims that an `Option` is decoded.
- **Failure**:
  - `let opt = if v(d) > 1.0 { Some(v(d)) } else { None };` and `let given = g;` (an `Option` param), at the top of the `analog` block, each give `--print h.opt` → `E0801`.
  - `pub module G(d) { let y = 2.0 * delay(v(d), 1n); }` gives `--print g.y` → `E0801`.
  - Rule 5 reserves `E0801` for nested and elaboration-value lets.
- **Fix**:
  - List an `Option` let (pair-lowered) with its pair as the value, and decode it by `CellShape`.
  - List a body `let` that places a core module by its site's value, or refuse it by name with a GAPS owner.
  - Never `continue` past a failed lowering without a diagnostic.
  - Add the `Option` and `delay` cases to `sm03_ac1_a_let_of_every_type_with_repr_is_read_by_path`.

**R2-5 (blocking; T63, §8.1.19): the spec gives `E0321` for `now()` in a bound value; the code gives `E0323`**
- **Where**:
  - `docs/spec/part_iii_structure.md:188-190`: "later than `param` is `E0321`, and `E0323` when what it reads is an `analysis`-stage function". `now()` is a `solve`-stage function (`std/core.msl`, `mod solve`).
  - Code: `require_param_stage` in `types/module/module.rs` gives `E0323` for the constant and solve classes.
  - Re-pin: `b0dfdbde6`, `elab_structure/alias.rs:131` (`cj: now()` → `E0323`).
- **Failure**: the spec contradicts itself. The `E0323` row ("an environment function in a const context", §8.1.21) and §8.1.19's own "MUST NOT read … the environment (§14.4)" agree with the code. The `E0321`/`E0323` sentence does not.
- **Fix**:
  - Amend §8.1.19, and §5.1.5's twin sentence, to "`E0323` when what it reads is an environment function (§14.4)". Under delegation, this is the cheapest option consistent with the code and the error table.
  - Add `now()` to `bound_values.rs::sm04_ac2_…`.

**R2-6 (major; T74, Part IV §13 rule 4): the new paragraph says "a `let` … like any", but a pattern `let` is still `P0001`**
- **Where**: `docs/spec/part_iv_behavior.md:609`. The code (`elaboration/digital/events.rs`, `inline_lets`) handles a plain identifier `let` only, plus a `match` arm with no binding.
- **Failure**: `on at({ let (t, u) = (2n, 1n); t + u })` gives `P0001` "a `let` in the argument of an event". That row is owned Unswept in phase 6.
- **Fix**:
  - Either lower pattern lets and binding arms, or narrow the sentence to a `let` of a name and cite the held refusal.
  - Add a transient test in which a carrier read by a `let`/`if`/`match` argument changes and `at` re-arms (SM-15 AC 1, second half).

**R2-7 (major; T72, SM-13 AC 1): the AC's form, a body `let`, is untested, and with an `Option` it is refused**
- **Where**: `piperine-parity/tests/structure/derivative.msl:134-158`. Every `let` there is an `analog`-block `let`.
- **Failure**:
  - `module BodyMixer(..) { factor: Option<f64> = Some(3.0); let held = factor; }` read in `ddt(if gain > 0 { match held { .. } } ..)` gives `P0001` "an expression the type checker gave no value type" (owner L86).
  - The body `let` that calls a `fn` works (3 V by probe).
- **Fix**:
  - Add body-`let` benches for the `fn` and the `Option` forms to `sm13_ac1_…`.
  - Deliver the `Option` body let, or re-own the half of AC 1 that L86 still refuses, with the user's ruling.

**R2-8 (major; GAPS and compat bookkeeping)**
- `GAPS.md:382`, H20: owner "T69 (a carrier that holds an array)", but T69 is closed, and its What says the refusal stays. That half of H20 has no open owner. Re-own it to an open task, or deliver it.
- `GAPS.md:131`, L97: the generated initial value that reads the loop variable and a param is delivered by T65 (`generation.rs::sm09_ac2_…` pins 0, 10 and 20). Close the row and fix the §4 counts.
- `GAPS.md:133`, L101: an array param bound from `r * c`. T62 now elaborates `den: [1.0, r * c]`. Check whether L101's `laplace_nd` case still refuses, and close the row or name what is left.
- `compat/phase-1.md`, the legal-after table: two programs refused on `main` are legal now and have no row, a plain `let` in an `at` argument (T74) and the L97 initial value (T65).

**R2-9 (major; named proofs weaker than their ACs)**
- T60 C17 (`elab_analog/convolve.rs:135`): elaborates only. Fix: run the closure and `Option` forms in parity `source_behavior/convolve.rs` against the inline twin.
- T71 C26 (`elab_values/element_assignment.rs:30`): counts `Assign`/`Index` statements only. Fix: compile and run `fill`, and assert the value (the probe gives 8).
- T62 C9: no run. Fix: run, and assert the current through the bound `den`.
- T67 C21: SM-10 AC 1 names `dc`, but no dc sweep is run. Fix: sweep `Level.volts` and assert `v(y)` at each point.
- T59: `MultiplicitySource` (`noise_density.msl:44`) gives the same density whether `multiplicity()` is read or not. Fix: place it at m = 2 and assert the scaling.
- T73 C29 (`option_unwrap.rs`): asserts the raw fault text, with no `E0105`, no instance and no time. Fix: cite or extend `run_errors.rs` as R2-1 says.

**R2-10 (minor; host surface)**
- `tf` and `pz` drop `--print` entries without a word, an operating-point variable included. The commit says they "print no probe", but the user is not told. Fix: refuse a print entry an analysis does not print (`P0010`), with a test.
- `sens` refuses an operating-point variable with `P0010` (`session.rs:599`), but no test pins it.
- A `let` of a struct without `#[derive(Repr)]` is read by path. `has_repr` and `checked_has_repr` take every struct and enum. Rule 5 lists only types with `Repr`. Fix: check the derive, or amend rule 5.

**R2-11 (minor; residue of V-10, partly before phase 1)**
- A constant-trip loop that assigns a primitive-read `let` and holds a `break` is refused with the false text "a `break` outside a loop" (Unswept row). Fix: a text that says what is refused, inside an unrolled loop.
- `for k in 0..n` with `n` an `i32` param is `E0416` "its bounds are not expressions over params and constants" for an assignment and for a contribution alike. The message contradicts §11 rule 12. It predates phase 1 and has no GAPS row. Fix: fold the param, or own the refusal.
- `a_ddx_of_a_let_assigned_under_a_condition_follows_the_arm_taken` asserts only that "3.0" and "if " appear in the IR text. My probe shows the value is right. Fix: a parity value test for the `if` and `match` arms.

**R2-12 (minor; text and bookkeeping)**
- `spice-models` `tasks.md` T150 has no Done note that `spec-closure` T55 closed L102 (V-7, third item).
- `piperine-api/tests/session/value_input_instances.rs:73` still says a flow probe in a value input "is refused at check today, `P0001`". T66 removed that refusal.
- `piperine-parity/tests/source_behavior/noise_density.rs:48` writes the tolerance `1e-9 * wanted` in the test. `ToleranceContract` is the only place a tolerance is written.
- `compat_ledger.tsv` row 6 (line 72) names `a_parameter_derivative_through_a_convolution_is_computed_not_refused`, which pins no value. The parity `convolve::sm07_ac1_…` pins it. Rows 1, 3 and 7 pin their extra clauses only through sibling tests.
- SM-12 AC 2 spells the local `out`, a reserved word, so `out[k] = x;` as written is `E0900`. The tests use `r#out`.
- `ObservableLines` is duplicated in `elab_analog/analog.rs` and `elab_values/entry_points.rs`.

### What the orchestrator must rule (outside a fix)
- R2-5: the spec amendment of §8.1.19 and §5.1.5 (a spec self-contradiction; the user's approval or a delegated ruling).
- R2-7: whether the `Option` half of SM-13 AC 1 waits for L86 (that is a deferral, against the user's rule) or is delivered now.
- V-3's `spec.md` amendment, which per COMPAT-01 AC 3 is the user's to review.
