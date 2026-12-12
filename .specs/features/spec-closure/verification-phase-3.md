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
