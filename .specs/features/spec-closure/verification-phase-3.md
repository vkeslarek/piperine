# Spec Closure: Verification of Phase 3 (T108 to T116, with the delay lane and the phase 2 fixes merged into `sc-3`)

**Verifier**: Opus, independent. It wrote none of phase 3 (author != verifier).
**Head verified**: `ff84d6baf` (`sc-3`), on branch `sc-verify3`, worktree `~/Git/piperine-sc-verify3`.
**Commits judged**: from `5a6807211` (T108) to `ff84d6baf` (T116), compared with `5e3ecefe1` (the `feature/spec-closure` head merged by
`fd5d4b5a4`). That range includes the delay lane (`572eb032e`, `f6e61deac`, merged by `9916913fe`) and the three defect fixes of T115 (`e4b8451fc`).
**Sources**:
- `tasks.md` (T108 to T116), `spec.md` (SM-04 to SM-08, SM-11, SM-17, SM-18, and the compatibility tables).
- `compat/phase-3.md`, `merge-point.md` and its 18 fixtures.
- `compat_ledger.tsv`, `refusal_ledger.tsv`, `unswept_count.txt`, `GAPS.md` and the suite report.
- `docs/spec/part_i_values.md` §1.2.3, §1.2.4 and §1.4.8; Appendix H.2; Part III (the instance paragraph).

**Evidence**: the code, my own runs and my own probes. I used no implementer report as evidence. Probes that showed a defect were also run on a
build of the phase-2 head `5e3ecefe1` (`git archive` into `/var/tmp/piperine-tmp-closure-verify3/base`). That separates what phase 3 introduced
from what it inherited.

**Verdict: FAIL.** The build is clean and every gate target passes (table below). I reran 8 of the 18 fixtures, and each matches its closed form.
The ledgers and counts are exact. Phase 3 still has four blocking defects: a silent wrong value, a `where` that is silently dropped, a false
`E0180` on legal programs, and spec text that the code does not hold.

| Finding | Task | What is wrong |
| --- | --- | --- |
| V3-1 | delay lane (L103) | `ddx` of an `Option` map inside a `convolve` input is a silent `0.0`. It was `P0004` before the lane. |
| V3-2 | T115 defect 1 (L101) | When an inlined placement defers a param, the param's `where` is never checked: `k: f64 where k > 0.0` runs with `k = -2`. Before T115 this was `P0001`. |
| V3-3 | T111 | Two token-identical lengths are `E0180` when they hold a cast (`N as usize + 1`) or a path of two segments (`N + k::K`). This is a regression: the phase-2 head accepts both. |
| V3-4 | T111, T112 (§1.2.3, §1.4.8) | The spec makes two lengths inside a generic definition the same type only when token-identical, with no exception. The code holds that only when both lengths are expressions over the definition's own params. `[f64; N]` against `[f64; N + 0]`, and a callee's `N + 1` at `M` against `1 + M`, are accepted. |
| V3-5 | T109, T112 (§1.2.3) | A placement inside a generic module of a module whose param has a length over its const generic (`Tri::<M> { c: .. }` with `c: [f64; N + 1]`) is `E0104` "does not fold", even for `Outer::<3>`. §1.2.3, now landed, says it is a type. This was already wrong on the phase-2 head, but phase 3 landed the text. |

Three further findings are minor: V3-6 to V3-8.

## Runs

Every run used `CARGO_TARGET_DIR=/var/tmp/piperine-target-closure-verify3`, with `CACHEDIR.TAG` copied in, and `CARGO_INCREMENTAL=0`,
`CARGO_PROFILE_DEV_DEBUG=0` and `PIPERINE_NGSPICE` set to ngspice-47. Each test target ran alone inside
`systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`, as `nice cargo test -j 4`. Book ran with `-- --test-threads=4`.

| Run | Result (passed per binary, or total) |
| --- | --- |
| `cargo build --workspace --all-targets` | clean: exit 0, no `warning` or `error` line (9 m 52 s) |
| `cargo test -p piperine-ir` | ok: 1, 171, 14, 0 (186) |
| `cargo test -p piperine-plan` | ok: 6, 38, 75, 0 (119) |
| `cargo test -p piperine-solver` | ok: 40, 27, 26, 1, 55, 6, 81, 122, 0 (358). The 3 ignored are `ignore` doc blocks of `prelude.rs` |
| `cargo test -p piperine-analog-solver` | ok: 45, 50, 22, 7, 0 (124) |
| `cargo test -p piperine-abi` | ok: 101, 43, 48, 3 (195) |
| `cargo test -p piperine-api --lib` | ok: 92 |
| `cargo test -p piperine-api --test session` | ok: 104 |
| `cargo test -p piperine-language` (every target) | ok: 1608 passed, 0 failed |
| `cargo test -p piperine-transpile` | ok: 78, 43, 1, 53, 52, 7, 19, 0 (253) |
| `cargo test -p piperine-numbers` | ok: 0, 21, 4, 0 (25) |
| `cargo test -p piperine-device-fixtures` | ok: 0, 4, 0 (4) |
| `cargo test -p piperine-parity --test source_behavior` | ok: 118 |
| `cargo test -p piperine-parity --test parity` | ok: 65 |
| `cargo test -p piperine-parity --test source_values` | ok: 119 |
| `cargo test -p piperine-parity --test source_structure` | ok: 122 |
| `cargo test -p piperine-cli --test twins` | ok: 5 |
| `cargo test -p piperine --test integrated` | ok: 42 |
| `cargo test -p piperine-repository-guards` (every guard target) | ok: 93, 0, 2, 27, 29, 5, 5, 4, 5, 41, 9, 0 (220) |
| `cargo test -p piperine --test book -- --test-threads=4` | ok: 401 |

The probes are in `/var/tmp/piperine-tmp-closure-verify3/probes/` (`delays.msl`, `delays2.msl`, `conv2.msl`, `l101.msl`, `loops.msl`,
`len1` to `len12`, and `dic/` for the generated source of V3-1). Each design ran with `piperine run` or `piperine check` from this build, in the same scope.

## Task by task

### T108: census. Holds

`compat/phase-3.md` lists the two tests whose outcome changes, with the orchestrator's ruling and the three rows it grants. Those rows are in
`spec.md` and in `compat_ledger.tsv`. `every_filled_row_names_a_test_that_exists` passes in `language`.

### T109: a length over const generics at an instantiation. Holds at a literal; refused nested (V3-5)

`a_length_over_const_generics_folds_at_an_instantiation` passes. The close note admits that it already passed before the commit. The change it
stands for is real: the phase-2 head refuses `Tri::<3> { c: [1.0, …, 6.0] }` placed from a plain module with
`P0001` "a composite value of a type that has no value type in a param value" (my probe `len12`), and `sc-3` accepts it. A placement under
a generic placer is still `E0104` (V3-5).

### T110: `E0180` naming both lengths. Holds

`sm06_ac2_placement_ac_1_gives_five_values_report` passes and names `[f64; 6]` and `[f64; 5]`. The fixture SM-06 reran: `4.761905e-2` = 1/21.

### T111: the token rule. Fails (V3-3, V3-4)

`sm06_ac3_while_length_read_inside_generic_definition_hold` passes for `N + 1` against `1 + N`. My probes:

| Probe | Spec (§1.2.3, §1.4.8) | `sc-3` | phase-2 head |
| --- | --- | --- | --- |
| `len1`: `fn f<const N: u8>(a: [f64; N as usize + 1]) -> [f64; N as usize + 1] { a }` | accepted | `E0180` "expected `[f64; {N as usize + 1}]`, found `[f64; {N as usize + 1}]`" | accepted |
| `len2`: `[f64; N + k::K]` on both sides, `k::K` a const of a module | accepted | `E0180`, same shape | accepted |
| `len3`: `[f64; N]` returned as `[f64; N + 0]` | `E0180` (not token for token) | accepted | accepted |
| `len4`: `fn g<const M: usize>(y: [f64; 1 + M]) -> f64 { f::<M>(y) }`, `f` taking `[f64; N + 1]` | `E0180` (inside `g`, `M + 1` against `1 + M`) | accepted | accepted |
| `len5`, `len6`: a `let` and a repetition of `[f64; N + 1]`, and `{ N + 1 }` on both sides | accepted | accepted | accepted |

**The narrowing.** `compat/phase-3.md` ("Close", second point) narrows the rule to "two lengths of the definition being checked". A callee's
length is compared by value at the instantiation. Whether that is sound depends on the case:
- For a callee length that has not been substituted, it is sound. `N + 1` of `zi_nd` does not name the caller's params, so no token comparison
  is possible until the arguments are applied, and comparing by value at the instantiation never accepts a wrong length.
- It is not what the spec says. §1.2.3 says "inside a generic definition, where they have no value, they are the same when they are the same
  expression token for token", and §1.4.8 says "token for token inside a generic definition". Neither has an exception. After substitution, the
  callee's length inside `g` is `M + 1`, which has no value there, and §1.2.3 makes it a different type from `1 + M`.
- The code also skips the rule when one side is a bare param (`ConstTerm::Param`, `len3`). The close note does not mention that case.

CLAUDE.md rule 1 forbids keeping that divergence as a documented state (V3-4).

### T112: elaborate a computed-length param; the text. Holds for the elaboration, the text is ahead (V3-4, V3-5)

`sm06_ac1_module_const_generic_n_declares_c_f64` passes. `text_decisions.tsv` releases the SM-06 row. The §1.2.3, §1.2.4 and §1.4.8
sentences landed. They are ahead of the code as V3-4 and V3-5 show.

### T113, T114: `f64` methods in a `const` and a bound param value. Hold

`ConstEval::known_method` (`methods.rs:124-147`) folds every row of Appendix H.2:
- the unary and binary rows go through `Ieee754 for f64` (`floats.rs:96-155`);
- `is_nan`, `is_finite`, `is_infinite` and `powi` go through `float_row_of_f64`;
- a crossed or NaN `clamp` still panics, as rule 4 requires.

I checked each row's Rust method against H.2's dynamic semantics: `round` ties away from zero, `rem_euclid` by 0 is NaN, `min` and `max`
return the other operand when one is NaN, and `signum(±0)` is ±1. All agree.

`a_const_that_calls_sin_equals_the_run_bit_for_bit` and `sm17_ac1_value_bound_param_placed_module_const_calls` pass. Fixture SM-17 reran:
`d = e = 1.000000` (bit for bit), `k = 2.252320`, `a = 4.439867e-1`. By hand, `|sin(8π/3)| + ln 4 = 0.8660254 + 1.3862944 = 2.2523198`,
and its reciprocal is `0.4439867`.

### T115: the eighteen fixtures. The fixtures hold; two of the three fixes break other cases (V3-1 for the lane it relies on, V3-2)

I reran 8 fixtures with this build's `piperine` and checked each closed form by hand:

| SC | Command (as in `merge-point.md`) | Hand | Seen |
| --- | --- | --- | --- |
| SC4 | op; ac 1e4..1e6; ac at 1e5 with `--param line.r=2000` | 1; `1/√(1+(f/100k)²)` = 0.9950372, 0.7071068, 0.0995037, phase `-atan(f/100k)` = −5.71°, −45°, −84.29°; at 50 kHz pole, 0.4472136, −63.43° | 1.000000; 9.950372e-1/−5.710593, 7.071068e-1/−45, 9.950372e-2/−84.28941; 4.472136e-1/−63.43495 |
| SC5 | op | `i = 1e-3·√4 = 2e-3`, `g = 1e-3/(2·2) = 2.5e-4` | 2.000000e-3, 2.500000e-4 |
| SC6 | op | 1/21 = 4.7619048e-2 | 4.761905e-2 |
| SC7 | sens wrt `line.r` | `−3·1k/(2k)² = −7.5e-4` | −7.500000e-4 |
| SC8 | op | 2·3·1.5 = 9 | 9.000000 |
| SC11 | op; dc sweep; tf | 0.5, −5e-4; 0/0, 0.5/−5e-4, 1/−1e-3; gain 0.5, Zin 2 kΩ, Zout 1k∥1k = 500 Ω | the same, each digit |
| SC17 | op | above | above |
| SC21 | op; transient to 3 µs | `s`: 0 then 1; `o = 1 − e^{−t/1µs}` = 0.6321206, 0.8646647, 0.9502129 | 0, then 1; 0.6321119, 0.8646621, 0.9502125 (worst relative 1.4e-5, within `TRAN_VOLTAGE` 1e-3) |

The three fixes:
1. **L101 (`hoisted_placement_params`, `frame.deferred_params`).** The deferred value is read in place (`lower_deferred_param`, `in_caller`).
   It follows `--param` at run time: SC4 at `r = 2 kΩ`, and my `ScaleBench2` with `--param u.g=5` gives 5. A default over a deferred param
   is deferred too: `ScaleBench3`, `k2 = 2 k`, gives 6. **But the `where` of a deferred param is lost (V3-2).**
2. **The `let` type on a value that ends in a `loop` (`StatementPrinter::ends_in_loop`).** It holds. I also tried a `fn` whose `if` and whose
   `match` each end in two such loops (`loops.msl`). Both give 2 and slope 0.25 at 4 V. I found no case it breaks.
3. **`Probe::source_branch`.** It holds for SC11 and its own test. When a body has no potential branch, a switch branch now wins over the
   single-flow fallback (`probe.rs:163`). See V3-8.

### Delay and convolve site locals (`sc-3-delay`). Holds for values without a `ddx`; a silent `0.0` with one (V3-1)

The code is as claimed:
- `DelaySite.locals` and `ConvolutionSite.locals` each hold one table, and the input, steady gain and closures of a convolution share it.
- The site's table is used by `site_values` (`print/analog.rs:72`), `closure_sources` (`roots.rs:36-45`) and `value_input_over` (`check/code.rs:224`).
- `ClosureOrOptionBindingInsideDelayInput` and `…ConvolveInput` are deleted from `forms.rs`, the refusal ledger and `registry.json`.
- GAPS L103 is closed.

My probes (`delays.msl`, `delays2.msl`, `conv2.msl`; ramp `F = 1 + 1000 t`, delay 1 ms):

| Probe | Hand | Seen |
| --- | --- | --- |
| nested `Option`: `Some(F).and_then(\|a\| Some(2a).map(\|b\| b + 1)).unwrap_or(0)` in a `delay` | `2 F_d + 1`: 3 until 1 ms, 4 at 1.5 ms, 5 at 2 ms | 3, 3, 3, 4, 5 |
| two delay sites in one body, each binding locals (`[F, 2].iter().sum()` at 1 ms, `Some(F).map(2y)` at 0.5 ms) | 5.5 at 0.75 ms, 7.5 at 1.5 ms, 9 at 2 ms | 5.5, 7.5, 9 |
| a body `let` over an `Option` map read in a `delay` | `2 F_d` | 2 … 2, 2.5, 3, 3.5, 4 |
| `delay(convolve(Some(v(a)).map(2y).unwrap_or(0), …, 1, …) + [1, 2].iter().sum(), 1m)`, 3 V in | 6 + 3 = 9 (op and transient) | 9 |
| `convolve(delay([v(a), 2].iter().sum(), 1m), …, Some(1).map(g).unwrap_or(0), …)`, 3 V in | 5 | 5 |
| `delay(ddx(F·F, F), 1m)` (no local) | `2 F_d` | 2, 2, 2, 3, 4 |
| `convolve(ddx(v(a)·v(a), v(a)), …)`, and with `{ let q = v(a); q·q }` | 6 | 6, 6 |
| **`convolve(ddx(Some(v(a)).map(\|y\| y·y).unwrap_or(0), v(a)), …)`** | **6** | **0 (V3-1)** |
| `delay({ let s = 0; let k = 0; while k < 3 { s = s + F; k = k + 1; } s }, 1m)` | `3 F_d` | `P0001` (V3-7) |

The `ddx` of an `Option` map, an array sum or an `Option` comparison is `P0004` (ill-formed IR) everywhere, at the body level too, on the
phase-2 head as on `sc-3`. That is outside phase 3; see "Seen outside the scope". Inside a convolution site, phase 3 turned it into a silent `0.0`.

### T116: the close. Holds

`compat/phase-3.md` "Close" matches the diff:
- T109 and T112 changed only what they say;
- T114 is test only;
- T115 made the three fixes;
- the lane deleted the two forms;
- R5-1 removed `Idle`.

Every row it names is in `compat_ledger.tsv`: 2 `refused-after` and 6 `legal-after`, phase 3, and each test exists and passes. The narrowing it
records is V3-4.

## Counts

- `refusal_ledger.tsv` loses the two delay and convolve rows. Analog drops from 60 to 58, and the table from 512 to 510 rows (`refusals.rs`).
- `unswept_count.txt` is 488. The delay row's owner was `Unswept` and the convolve row's was `Gap("L103")`, so the count drops from 489 by one. That
  matches the merged ledger, and `the_unswept_count_only_shrinks` and `the_ledger_names_every_row_of_the_table_once` pass in `language`.
- The suite report's `piperine-api` (+1 test, 265) and `piperine-language` (+7, 1551) rows are held by the guards' `suite` targets, which pass.
- The three new tests are rows of `uncited_tests.tsv`.
- `proof_ledger.tsv` drops the four `names no test` allowances of C13, C14, C15 and C32, whose tests now exist.

## The spec is never ahead of the code

The only `docs/` text phase 3 landed is in `part_i_values.md`: §1.2.3, §1.2.4 and §1.4.8. `docs/abi` and `docs/book` are unchanged, and
none of their text names the deleted refusals, L101 or L103. §1.2.4 holds. §1.2.3 and §1.4.8 are ahead of the code (V3-4, V3-5). The Part III
instance paragraph (`i(v1)` read as for a module with no value input) is now held for a switch branch too.

## Findings

### V3-1 (blocking): `ddx` inside a `convolve` input that binds a local is a silent `0.0`

- **Where**: `crates/piperine-language/src/elaboration/analog/convolutions.rs:59-71`. The input, steady gain and closures share one
  standalone table. The `ddx` in the input differentiates over that table. Its tangent `let` takes index 0, which is also the kernel closure's
  `lag`, and the tangent is the constant 0.
- **Scenario**: `v(b) +> convolve(ddx(Some(v(a)).map(|y: f64| y * y).unwrap_or(0.0), v(a)), |lag| lag - tau * (1.0 - (-lag / tau).exp()), 1.0, |f| { … });`
  with `v(a) = 3`. Op and transient both give `v(b) = 0`. Hand: `2·3 = 6`. The generated `terms_block` reads
  `let convolution0_input_ = { let lag = a; R::constant(0.0) };`. The phase-2 head failed loud (`P0004`, "let binds local 0, out of range").
- **Fix**: a `ddx` in a site input must give its tangent its own locals in the site's table, without aliasing the closures', or be refused by
  name. Add a test that this input gives 6 at op. The same forms in a `delay` input and at the body level are `P0004`, so they need the same
  fix (see "Seen outside the scope").

### V3-2 (blocking): the `where` of a param an inlined placement defers is never checked

- **Where**: `crates/piperine-language/src/elaboration/structure/reach/placement_params.rs:112-118`. The `where` loop evaluates the condition
  over `bindings`, which hold no deferred param, so `value` errs and the check is skipped. `hoisted_placement_params` (`:126-138`) then keeps
  the frame. An inlined module has no instance, so no run-time param check exists either.
- **Scenario** (`l101.msl`):
  - `module Scale(x: f64) -> f64 { k: f64 where k > 0.0; x * k }`, placed as `Scale(v(i, gnd)) { k: g }` with `g = -2.0`. It runs with
    `y = -2`. `--param u.g=-5` runs with `y = -5`.
  - `laplace_nd::<1, 2>(..) { den: [1.0, tau] }` with `tau = r·c` and `c = 0` (or `--param line.c=0`) breaks `where den[D - 1] != 0.0` and runs.
  - The non-inlined twin, `Res { r: rr }` with `rr = -1` and `where r > 0.0`, is `E0317`.
  - Before T115 all of these were `P0001`.
- **Fix**: for a deferred param, fold the `where` at elaboration when the given value folds over the placer's constants (`E0317`). Otherwise
  lower the `where` in place as a run-time check of the placer, as a kept instance's param check is. Add tests for `E0317` at elaboration and for
  the run-time failure under `--param`.

### V3-3 (blocking): token-identical lengths are `E0180` when they hold a cast or a path of two segments

- **Where**: `crates/piperine-language/src/types/generics/length_identity.rs:26-36`.
  - A `Cast` key carries the written type's node id (`value_type.0`), which differs at each site.
  - A path of more than one segment gets `unique(expr)`.
  - `lengths_of_the_definition_differ` (`:77-83`) then reads two distinct canonical ids as two types.
- **Scenario**: `fn f<const N: u8>(a: [f64; N as usize + 1]) -> [f64; N as usize + 1] { a }` gives
  `E0180: mismatched types: expected [f64; {N as usize + 1}], found [f64; {N as usize + 1}]`. `[f64; N + k::K]` on both sides does the same.
  The phase-2 head accepts both. This is a regression of a legal program.
- **Fix**: key a cast by its resolved target type and a path by its resolved declaration, whatever its segment count. A form that gets a
  `unique` key must not count as a different written length: defer it to the comparison by value. Add tests for both programs.

### V3-4 (blocking): §1.2.3 and §1.4.8 state the token rule for every length in a generic definition; the code holds it for fewer

- **Where**: `length_identity.rs:77-83`, together with `compat/phase-3.md` ("Close", second point), which records the narrowing as accepted.
- **Scenario**: `fn f<const N: usize>(a: [f64; N]) -> [f64; N + 0] { a }` is accepted (Param against Expression). So is
  `fn g<const M: usize>(y: [f64; 1 + M]) -> f64 { f::<M>(y) }` with `f` taking `[f64; N + 1]`: after substitution the two lengths are
  `M + 1` and `1 + M` in `g`. §1.2.3 makes both programs `E0180`.
- **Fix**: choose one of two:
  - implement the rule as the spec writes it: compare the callee's length after substitution, and treat a bare param as a token sequence;
  - or bring the spec amendment to the user for approval, stating in §1.2.3 that the token rule holds only between two lengths written in the
    definition itself.

  CLAUDE.md rule 1 does not allow the documented-divergence state the close note leaves.

### V3-5 (blocking): a length over a const generic placed under a generic placer is `E0104`

- **Where**: `crates/piperine-language/src/elaboration/functions/instances.rs:238-241`. The `Constant` obligation for the callee's length is
  recorded on the placer, then folded with the placer's values, where the callee's `N` is unbound. The placer type's substitution is at
  `types/module/module.rs:733`.
- **Scenario**: `module Tri<const N: usize>(p, n) { c: [f64; N + 1]; }` and
  `module Outer<const M: usize>(p) { let t = Tri::<M> { c: [1.0, 2.0, 3.0] }(p, gnd); }`, placed as `Outer::<2>`. The result is
  `E0104 "a const expression of Outer::<2> does not fold: it underflows, overflows or divides by zero"`. `N * (N + 1) / 2` at `Outer::<3>` with
  six values fails the same way, and so does a repetition `[1.0; M * (M + 1) / 2]`. A plain `[f64; N]` passes. The phase-2 head fails the same
  way; phase 3 landed §1.2.3, which makes these lengths types.
- **Fix**: fold a callee length's `Constant` and `SameLength` obligations under the callee's substitution, composed with the placer's. Add the two
  programs as tests: accepted at the matching `M`, `E0180` at the other.

### V3-6 (minor): the IR printer prints a site's code over the body's locals

- **Where**: `crates/piperine-ir/src/model/print/body.rs:163-181`. Delay `input`, `time` and `maximum`, and convolution `input` and `steady`,
  are rendered with the body's `scope`, but they now index the site's table. The site tables are never listed.
- **Scenario**: a delay whose input binds a local prints the body's local name at that index, or `<bad local>`.
- **Fix**: render them with `PrintScope { locals: &site.locals, .. }` and list each site's locals.

### V3-7 (minor): a written loop in a `delay` input is still `P0001`

- **Where**: the `spec.md` row "A `delay` input that binds a local of its own (… a loop …)", against `value/control.rs:89-95`.
- **Scenario**: `delay({ let s = 0.0; let k = 0; while k < 3 { s = s + v(src, gnd); k = k + 1; } s }, 1m)` is `P0001` "an assignment to a local
  that is not mutable here". A `for` loop gives the same. The same block outside a `delay` runs (3 F). The refusal is owned (`Unswept`), so it is
  loud, but the row claims loops.
- **Fix**: a site now has a table, so make the input's `let`s real mutable locals of it and lift the refusal. Otherwise narrow the row to
  `iter().sum()`.

### V3-8 (minor): `i(x)` and the `tf` input pick a switch branch over a single flow branch without saying so

- **Where**: `crates/piperine-api/src/probe.rs:410-415` (`source_branch`).
- **Scenario** (from reading the code; I did not run it): a body with one unconditional flow contribution and one switch branch. Before this change, `i(x)` was the flow branch. Now it is
  the first switch branch's private flow. Several switch branches give the first one silently, as several potential branches already do.
- **Fix**: when the body has more than one candidate (a switch with a flow branch, or several switches), refuse with `E0801` naming them, as the
  several-flows case does.

## Seen outside the scope (for the orchestrator; not phase 3 findings)

- `ddx` of a form that binds a local (`Some(v).map(|y| y * y).unwrap_or(0.0)`, `[v, v * v].iter().sum()`,
  `if Some(v) == None { 1.0 } else { v * v }`) is `P0004` "elaboration produced an ill-formed IR" at the body level. The phase-2 head does the
  same, so phase 3 did not cause it. It belongs to phase 2's `ddx` work (EVAL-08, the "a rule for every form" fix). V3-1 is where it turns silent.
- An `Option<Option<f64>>` param matched as `Some(Some(q))` is `P0001` "an `Option` whose payload has no value in the IR", inside a `delay` and outside.

## Round 2

**Verifier**: Opus, independent (lane `verify23`). It wrote none of the fixes.
**Head verified**: `sc-23-int` `68d4d4b06`, on branch `sc-verify23`. The gate and the counts are the ones of phase 2 round 3 (same head,
same runs; table there).
**Commits judged** (phase 3 side): `4d83224ea` (V3-2), `7545ff190` (V3-3), `74c6d08eb`, `a16db1c02`, `5c4cc4d30`, `e9b9063d0` (V3-4, V3-5,
the one length entry), `121cfcf97` (V3-6), `dae110f7b` (V3-7), `49f2cf394` (V3-8), `df72a6f9c` (method turbofish), and the spec text they
landed (§1.2.3, §1.4.8, §3.8.5, the Part III instance paragraph).

**Verdict: FAIL.** V3-1 to V3-8 are closed: every round 1 probe now gives the value the spec asks for. The deferred `where` and the
nested placement work. Three blocking defects and one minor one remain in the new code: the method turbofish silently ignores written arguments that the
method cannot take, the token rule is not applied to lengths over an `impl`'s const params, and a deferred `where` is judged at run start
under the name of another param, where §8.1.1 judges it at elaboration.

| Finding | Area | What is wrong |
| --- | --- | --- |
| V23-6 | method turbofish (§3.8.5) | `x.abs::<3>()`, `g.twice::<2>(x)` on a method with no generics, and `[..].iter().sum::<u8>()` are accepted, the written arguments dropped. Before `df72a6f9c` each was refused by name. §3.8.7 and the `E0187` row make a wrong number of generic arguments `E0187`. |
| V23-7 | token rule (§1.2.3) | Inside `impl<const N: usize> S<N>`, `[f64; N + 1]` against `[f64; 1 + N]` is accepted, in a signature and in a body `let`. |
| V23-8 | deferred `where` (§8.1.1) | `Scale(v(i)) { k: g }` with `g = -2` passes `piperine check` and fails only at run start, with `E0317 … check:g`, naming the placer's first param. The kept-instance twin fails at elaboration and names `ResBench.u.x.r` and the value. |
| V23-9 (minor) | Part III instance paragraph | The input of a transfer analysis does not fall back to the one flow contribution, as the paragraph says; it is `P0010` "must be a voltage source". |

### Round 1 findings, judged

| Item | Judgement |
| --- | --- |
| V3-1 | Closed. `DdxInConvolve` (`convolve(ddx(Some(F).map(y·y).unwrap_or(0), F), …)`) gives 6 at op; so do the plain, block, array-sum and `Option`-compare forms in a `convolve` input (6, 6, 7, 6), in a `delay` input (7, 6) and at the body level (7, 6). `DelayOfConvolve` 9, `ConvolveOfDelay` 5. On a 1 ms delay of the ramp `F = 1 + 1000 t`, `DdxInsideDelay` is 2, 2, 2, 3, 4 and `TwoSites` is 5, 6, 7.5, 9 at 0, 1, 1.5, 2 ms, each its closed form. |
| V3-2 | Closed for the value, but see V23-8. `ScaleBench` (`g = -2`) and `ZeroBench` (`c = 0`) refuse the run with `E0317`; `--param u.g=-5` and `--param line.c=0` are `E0802`; `ScaleBench2` 3, with `--param u.g=5` 5; `ScaleBench3` 6; `Bench` 1. My nested probes: a module with a result placing `Scale` over its own param, given a negative value by the bench's param, is `E0317` at run start; given a literal `-3.0`, `E0317` at elaboration; positive, 4. A `where` that reads two params (`k > lo`, `k` deferred) is judged. `deferred_where.rs` (4 tests) passes. |
| V3-3 | Closed. `len1` (`N as usize + 1` on both sides) and `len2` (`N + k::K`) are accepted. A cast keys by its resolved type and a path by its declaration (`length_identity.rs:26-56`). `len16` (`N as usize + 1` against `(N as usize) + 1`) is `E0180`, as "token for token" says. |
| V3-4 | Closed by the amendment, except V23-7. `len3` (`N` against `N + 0`) is `E0180`. `len4` (a callee's `N + 1` at `M` against `1 + M`) is accepted, which the amended §1.2.3 allows: "The rule compares two lengths of the definition being checked". My `len18` (a method's own `K + 1` against `1 + K`) and `len20` (an `analog<N>` `let`) are `E0180`. |
| V3-5 | Closed. `len11` (`Tri::<M> { c: [1, 2, 3] }`, `c: [f64; N + 1]`, at `Outer::<2>`) and `len9`, `len10`, `len7` are accepted; `len8` (six values at `M = 2`) and my `len17` (three values for `N + 1` at `Outer::<3>`) are `E0180` naming the instantiation. |
| V3-6 | Closed. The printer renders a delay's input, time and maximum, and a convolution's input and steady gain, over the site's locals, and lists them (`print/body.rs:161-186`). |
| V3-7 | Closed by narrowing: the `spec.md` and ledger rows no longer claim a loop in a `delay` input (`dae110f7b`). `LoopDelay` is still refused loudly (`P0001` and `E0416`). |
| V3-8 | Closed by the amendment of the Part III instance paragraph. `Probe::source_branch` (`probe.rs`) takes the potential branch, else the first switch branch, else the single flow, which is the order the paragraph states; the tests of `value_input_instances.rs` pass (`session`, 110). |

### Work added beyond the findings

- **`EngineDigital::failed_check_at_start`** (`engine.rs`): runs the parameter cone on a copy of the store and reports the first false
  `check` pin; `DigitalSolverAdapter` (`adapters.rs:263-266`) turns it into `E0317` before the first instant. It works for op, and
  nothing of the engine changes. The deferred conditions are joined into the check of the placer's first param
  (`structure/body.rs:291-301`), which is why the message names that param (V23-8).
- **`length_identity` keys**: hold (V3-3 above). A form with no tokens a key can read is left to the comparison by value
  (`is_written_in_tokens`).
- **`GenericsTables::replace_length_under`**: the one entry for placements, functions, methods and intrinsic methods. `len7` to `len12`,
  `len17`, the turbofish method `g.last::<3>([1, 2, 3x])` (6 at x = 1, my `tf6`) and `g.last::<3, 4>(..)` (`E0187`) hold.
- **Method turbofish**: a generic project method takes them (the four `MethodWrittenArguments` tests pass, and my `tf6`, `tf8`), but a method
  without generic params ignores them (V23-6).
- **The three `MethodOutsideCatalogue` uses** (`types/value/call.rs:444, 453, 459`). None is reachable from source.
  `MemberResolution::method` (`pom/resolve/members.rs:231-272`) resolves a method call only to a function of an `impl` or a trait (which
  `is_project_method` accepts), to one of the four carrier methods (each mapped by `Builtin::of`), to `Unresolved` or to
  `Deferred(ReceiverTypeUnknown)`. A POM built through the API could still set another resolution. "A method outside the catalogue" (`E0161`,
  T302, phase 6) names that case correctly, so they are acceptable as defensive refusals.

### Spec amendments made while the user was away

| Text | Judgement |
| --- | --- |
| §1.2.3, §1.4.8 (the narrowed token rule) | Consistent with each other and with §3.8.9 (by value at each instantiation). It matches the code for functions, methods' own params and modules. It does not match the code for an `impl`'s const params (V23-7). |
| §14.2.3 | Not changed by these commits. Its loop sentences are ahead of the code inside a runtime loop (phase 2 round 3, V23-1 to V23-3). |
| §14.7.5a and the `E0416` row | §14.7.5a is consistent with §11 rule 12 and §14.7.4, and holds for a `while`. The row is ahead of the code for a constant-trip `for` (phase 2 round 3, V23-4). |
| §3.8.5 (method turbofish) | Consistent with §3.8.7 and the `E0187` row only if a method that takes fewer arguments than are written is `E0187`. The code ignores them (V23-6). |
| Part III, `i(source)` (the instance paragraph, §8.3) | Consistent with §11 rule 2 (a switch branch's private flow). It matches the host's `i(v1)`, but not the transfer input (V23-9). |
| §14.15.9 | Unchanged since phase 2 round 2, which judged it. |

### Regressions

Nine of the eighteen merge-point fixtures reran with this build's `piperine` and match `merge-point.md` digit for digit: SC2 (4.589949e-3,
1.187187e-4), SC4 at 100 kHz with `--param line.r=2000` (4.472136e-1, −63.43495°), SC5 (2e-3, 2.5e-4), SC6 (4.761905e-2), SC7
(−7.5e-4), SC8 (9), SC11 (tf: 0.5, 2 kΩ, 500 Ω), SC12 (5e-2), SC17 (`a` 4.439867e-1, `d = e = 1`, `k` 2.252320). Phases 1 to 3's gate
targets are green.

### Findings

#### V23-6 (blocking): a method turbofish the method cannot take is dropped

- **Where**: `crates/piperine-language/src/types/value/methods.rs:135-145` and `:166-175`. The written arguments are read only in
  `GenericsSolver::method_arguments`, which runs only when the method has a generic list (`generics_span`). `df72a6f9c` removed the refusal
  in `method_call` (`call.rs:356-364`) for every method, so the turbofish of a non-generic project method, of an intrinsic method
  (`intrinsic_method_call`), of a sequence row (`sequence_row`) and of a bound method of a type param is never looked at.
- **Scenario**: `analog for T { v(o, gnd) +> v(a, gnd).abs::<3>(); }` (`tf1`), `impl G { fn twice(self, x: f64) -> f64 { 2.0 * x * self.g } }`
  with `g.twice::<2>(v(a))` (`tf2`), and `[v(a), 1.0].iter().sum::<u8>()` (`tf3`) all pass `piperine check`. Before the commit each was
  `P0001` naming the method. §3.8.5 says a method call takes written generic arguments "as a function call does", and §3.8.7 and the `E0187`
  row make a wrong number of them `E0187`. (A function's turbofish on a non-generic `fn`, `twice::<2>(x)`, is accepted too; that is older
  than phase 3, but it is the behaviour §3.8.5 now copies.)
- **Fix**: give every method call's written arguments to the method's generic list, empty when it has none, so that a count mismatch is
  `E0187` and a kind mismatch `E0180`, for project, intrinsic, sequence and bound methods alike (and for a non-generic `fn`). Pin `tf1` to
  `tf3` as `E0187`.

#### V23-7 (blocking): the token rule skips lengths over an `impl`'s const params

- **Where**: `crates/piperine-language/src/types/generics/length_identity.rs:97-104` (`is_written_in_the_definition`) takes the params of
  `GenericSignature::of(current)`, the method alone, so a length over the enclosing `impl`'s `N` is "not written here" and is compared by value.
- **Scenario**: `struct S<const N: usize> { a: [f64; N] } impl<const N: usize> S<N> { fn f(self, x: [f64; N + 1]) -> [f64; 1 + N] { x } }`
  (`len13`) and `… fn f(self, x: [f64; N + 1]) -> f64 { let y: [f64; 1 + N] = x; y[0] }` (`len19`) are accepted. Both are lengths of the
  definition being checked, inside a generic definition, not the same token for token: §1.2.3 makes them `E0180`. The method's own params
  (`len18`) and a module's (`len20`) are `E0180`.
- **Fix**: count the params of the enclosing `impl` (and trait) among the definition's own. Pin `len13` and `len19` as `E0180`.

#### V23-8 (blocking): a deferred `where` is judged at run start, under the placer's first param

- **Where**: `crates/piperine-language/src/elaboration/structure/body.rs:291-301` joins every deferred condition into the `check` of the placer's
  **first** param, and `crates/piperine-solver/src/analyses/adapters.rs:263-266` reports it before the first instant.
- **Scenario**: `l101.msl`'s `ScaleBench` (`Scale(v(i)) { k: g }`, `g: f64 = -2.0`): `piperine check` accepts it, and the run fails with
  `the op analysis failed: Digital: E0317: the where condition ScaleBench.u.check:g is false for the params the run starts with`. For
  `ZeroBench` the message is `… ZeroBench.line.check:r …`, though the condition that failed is `laplace_nd`'s `den[D - 1] != 0.0` and the
  param that makes it false is `c`. For my `Bench3` (`k > lo` on `Scale3`) it names `gg`. The kept-instance twin (`ResBench`, `Res { r: rr }`
  with `rr = -1`) fails at elaboration: `the where of the param ResBench.u.x.r is false for the value -1.0`. §8.1.1 says a `where` "is checked
  at elaboration and on every host `set`", and the `E0317` row says "`where` is false at elaboration". The default of `g` is known at
  elaboration, as `rr`'s is.
- **Fix**: judge the deferred condition at elaboration over the placer's param values, as a kept instance does, and keep the run-time check for
  a host `set` (`E0802`, which already works). Name the param whose `where` failed and its value. If the run-start check is meant, amend §8.1.1
  and the `E0317` row, with the user's approval.

#### V23-9 (minor): the transfer input does not take the flow fallback the paragraph gives it

- **Where**: `crates/piperine-api/src/session.rs:593-596`. The host's `i(v1)` (`probe.rs:163-173`) falls back to the one flow contribution and
  refuses several by `E0801`. The transfer input calls `source_branch` alone and refuses everything else with `P0010` "`input` must be a
  voltage source".
- **Scenario** (from reading the code; I did not run it): a `tf` whose input is an instance with one unconditional flow contribution and no
  potential or switch branch. The amended paragraph says "`i(v1)`, and the input of a transfer analysis named `v1`, is the flow of the
  instance's source branch: its potential branch, else its switch branch, … else its one flow contribution", and `E0801` for none or several.
- **Fix**: share the fallback between the two readers, or narrow the paragraph to `i(v1)`.

### The spec is never ahead of the code

The phase 3 text is §1.2.3, §1.2.4, §1.4.8, §3.8.5 and the Part III instance paragraph. §1.2.4, §1.4.8 and the instance paragraph hold.
§1.2.3 is ahead for an `impl`'s params (V23-7), §3.8.5 for a method without generics (V23-6), and the instance paragraph for a transfer input (V23-9). `docs/abi` and `docs/book` are unchanged.

### Counts

See phase 2, round 3: the same head and the same counts.

## Round 3

**Verifier**: Opus, independent (lane `verify23r2`). It wrote none of the fixes.
**Head verified**: `sc-23-int2` `c4a2e1468`, on branch `sc-verify23r2`. The gate and the counts are the ones of phase 2 round 4 (same head, same
runs; table there).
**Commits judged** (phase 3 side): `16d1756f2` (V23-6, `written_arguments_fit`), `5aaf78b29` (V23-7, an `impl`'s const params), `addc1e92e` and
`e31a3d779` (V23-8, the deferred `where` on the defaults, `BodyParam.check_label`), `35d49069e`, `48409594c` and `695b0ab36` (V23-9, the transfer
input, `transfer_input.rs`, `Probe::source_flow`, the twin `tf_current`), the re-pins `43fa0ee8c` and `177e31b61`, and the text they landed (§8.1.1,
the `E0317` row, the Part III instance paragraph, the Book's `tf` sentences).

**Verdict: PASS.** V23-6 to V23-9 are closed, each by its probe from round 2 and by new ones; `tf` and `pz` from a current source agree with ngspice
on two circuits of my own; the gate is green. Two minor findings remain, neither a wrong value.

| Finding | Area | What is wrong |
| --- | --- | --- |
| V23R2-7 (minor) | Book, `tf` | "a source that is not a voltage source is excited by a unit current across its two nodes" is wider than the code and the spec: an instance with several flow contributions and no potential branch is `E0801`. |
| V23R2-8 (minor) | `Probe::node_of_terminal` | A terminal index the instance does not bind becomes ground, silently (`probe.rs:441`), against code rule 2. |

### Round 2 findings, judged

| Item | Judgement |
| --- | --- |
| V23-6 | Closed. `tf1` (`v(a).abs::<3>()`), `tf2` (`g.twice::<2>(x)`), `tf3` (`.iter().sum::<u8>()`), `tf5` (`d.prev::<3>()`) and `tf7` (`twice::<2>(x)`, a function) are `E0187` "takes no generic arguments, found 1"; `tf8` (`g.last::<3, 4>`) is `E0187`; `tf6` passes `check` and runs. `written_arguments_fit` (`types/generics/generics.rs:257-269`) is called for functions (`call.rs:140`, `:176-182`), project and bound methods (`methods.rs:134`), intrinsic methods (`methods.rs:178`) and sequence rows (`iterators.rs:100`). |
| V23-7 | Closed. `len13` and `len19` are `E0180`; `len18`, `len20` and `len16` stay `E0180`; `definition_parameters` (`length_identity.rs:95-101`) adds the params of an enclosing `impl` or trait, and `GenericsTables::scope_of` records a method of a generic `impl` as a generic item. |
| V23-8 | Closed. `piperine check` of `ScaleBench` alone is `E0317` "the `where` of the param `ScaleUser.Scale$0.k` is false for the value -2.0" at elaboration; `ZeroBench` names `ZeroLine.laplace_nd$0.den` "for the defaults of the params it reads". `ScaleBench2` 3, with `--param u.g=5` 5, with `u.g=-5` `E0802` "where condition ScaleBench2.u.check:Scale$0.k is false"; `Bench` 1, with `line.c=0` `E0802` naming `check:laplace_nd$0.den`; `ScaleBench3` 6; the kept instance `ResBench` `E0317` naming `ResBench.u.x.r`. Nested, through a module with a result: `BenchN` and `BenchL` `E0317`, `BenchP` 4, `--param u.gg=-5` on `BenchP` `E0802` naming `check:Mid$0.Scale$0.k`; `Bench3` (`k > lo`) `E0317`. A default that fails is refused at elaboration even when a `--param` would fix it, which is what §8.1.1 now says ("at elaboration, over the default values"). |
| V23-9 | Closed by code. `Probe::source_flow` (`probe.rs:419-433`) is the one rule for `i(v1)` and the transfer input; a plain flow contribution becomes `TransferInput::Current`, excited at its two nodes (`transfer_input.rs`). |

### Work added beyond the findings

- **`BodyParam.check_label`** (`piperine-ir/src/model/body.rs:123-127`, `check_name`): `#[serde(default)]`, so an IR written before the field reads as
  `None` (`a_check_label_round_trips_and_names_the_check`); the IR's only parser is serde, and the text printer adds ` judges <label>`. The plan names the
  pin and the function by it (`check_label.rs`), and the transpiler's comment line too. A deferred condition is joined into the check of every placer
  param it reads (`hoist.rs:540-557`, `body.rs:291-307`), the param 0 when it reads none.
- **`tf`/`pz` from a current source**, against ngspice-47 on my own circuits (`/var/tmp/piperine-tmp-closure-verify23r2/tfc/`):

| Circuit | ngspice | piperine |
| --- | --- | --- |
| `I1 a 0 1m`, 3 kΩ a–0, 1 kΩ a–b, 2 kΩ b–0, `tf v(b) i1` (source reversed, output away from the input) | −1.000000e3, 1.5e3, 1.333333e3 | −1.000000e3, 1.500000e3, 1.333333e3 |
| `I1 0 a 1m`, 3 kΩ a–0, 1 kΩ a–b, 1 µF b–0, `pz` to `b` | pole −250 rad/s | pole −2.500000e2, no zero |

  The twin `tf_current` (750, 750, 750) passes in `scenarios` and `twins`. The sign convention (a unit current leaving `plus`, entering `minus`; input
  resistance `V(minus) − V(plus)`) agrees with SPICE in both orientations.
- **The Book**: the `tf` sentence and the run-option table, with the renamed test `tf_names_its_source_by_instance_or_in_full_and_drives_an_instance_with_no_voltage_branch_by_a_unit_current`
  and the new assertions in `solver.rs` (`r1` as the input: 1 kΩ, the same pole); `inventory.tsv` re-hashes the two claims; `book` passes. The Book changed,
  so its artifact must be republished and the Book reviewed before merge (the Book review gate).

### Regressions

Ten merge-point fixtures reran with this build's `piperine` and match `merge-point.md` digit for digit: SC2 (4.589949e-3, 1.187187e-4), SC4 at 100 kHz
with `--param line.r=2000` (4.472136e-1, −63.43495°), SC5 (2e-3, 2.5e-4), SC6 (4.761905e-2), SC7 (−7.5e-4), SC8 (9), SC11 (tf: 0.5, 2 kΩ, 500 Ω),
SC12 (5e-2), SC17 (`a` 4.439867e-1, `d = e = 1`, `k` 2.252320), SC21 (transient `o` 0.6321119, 0.8646621, 0.9502125; `s` 0 then 1). Phases 1 to 3's
gate targets are green.

### Findings

#### V23R2-7 (minor): the Book's `tf` sentence is wider than the rule

- **Where**: `docs/book/content.html:7958`: "a source that is not a voltage source is excited by a unit current across its two nodes, and the gain it
  gives is in volts per ampere". `Probe::source_flow` takes the one flow contribution and refuses several (`E0801`), as the Part III paragraph says.
- **Scenario**: an instance with flow contributions on two branches and no potential one, named as `--input`, is `E0801`, not excited.
- **Fix**: say "a source with one flow contribution and no potential branch (a current source) is excited by a unit current …", and keep the claim's test.

#### V23R2-8 (minor): a terminal the instance does not bind is read as ground

- **Where**: `crates/piperine-api/src/probe.rs:437-443` (`node_of_terminal`): `InstanceHandle::node` is `None` for ground and for an index out of
  range, and both become `NodeIdentifier::Gnd`.
- **Scenario**: an IR whose branch names a node index the instance does not bind (an inconsistent IR built through the API) excites the input at ground
  and gives a number, where code rule 2 asks for a refusal by name. Not reachable from MSL that I found.
- **Fix**: match `instance.binding(index)`: `NodeRef::Ground` is ground, `None` is a `P0010` naming the instance.

### The spec is never ahead of the code

- §8.1.1 and the `E0317` row: hold (V23-8 above). The example name `Scale.k` is printed as `ScaleUser.Scale$0.k`, the placed param under its placer,
  which is what the sentence asks ("naming the placed param, not the placer's").
- Part III, the instance paragraph ("One rule gives the branch to both readers … as SPICE `.tf` reports for a current source"): holds.
- The Book: the run-option table and the solver chapter hold; the CLI chapter's sentence is wider than the rule (V23R2-7).
- §1.2.3 and §3.8.5 now hold (V23-6, V23-7). `docs/abi` is unchanged.

### Seen outside the scope (for the orchestrator)

A trait method with a const generic (`trait Sc { fn sc<const K: usize>(self, a: [f64; K]) -> f64; }` and its `impl`) is `E0187` "`sc` has the type
`fn(struct G, [f64; K]) -> f64`, the trait gives it `fn(struct G, [f64; K]) -> f64`", two equal signatures (round 2's `tf4b`). The same at `68d4d4b06`,
so not this round's.

### Counts

See phase 2, round 4: the same head and the same counts.
