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
