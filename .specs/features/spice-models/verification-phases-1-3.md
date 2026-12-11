# Spice Models verification: phases 1 to 3 (the tasks committed so far)

**Verdict**: FAIL (11 of 20 commits; the defects are listed under Findings)
**Head**: `b51cdc7bf` on `feature/spice-models-rest`; diff range `c4cb78069..b51cdc7bf`
**Verifier**: independent sub-agent (author != verifier), Opus
**Scope**: T152, T153, T154+T155, T20, T23, T24, T25+T26, T27, T30, T31, T32, T33, T34, T35, T36, T37, T38, T40, T43, T44.
Not in scope: T21, T22, T28, T29, T39, T41, T42, T45 (not executed; they wait on SC1 and SC3).

## Runs at the head (ngspice-47 via `PIPERINE_NGSPICE`, 5G no-swap scope, cores 4-11)

| Run | Result |
| --- | --- |
| `cargo test -p piperine-parity --test parity spice::` | 32 passed, 0 failed (18.5 s) |
| `cargo test -p piperine-parity --lib` | 63 passed |
| `cargo test -p piperine-language --test std` | 94 passed |
| `cargo test -p piperine-repository-guards` (every target) | all passed (suite 41, documentation 28, naming 5, ...) |
| `git diff c4cb78069..b51cdc7bf -- crates/piperine-parity/src/contract.rs` | empty: `contract.rs` untouched |
| `~/.local/opt/ngspice-47/bin/ngspice --version`; sha256 | `ngspice-47`; `7d7b1c90...af1`, as `oracle.md` says; `~/Git/ngspice-47` clean at `a80f6e3` |

Throwaway probes (not committed), each run with `piperine run <file> --top Top`:

| Probe | Answer |
| --- | --- |
| `VoltageSource { dc: Some(1.0) }(a, gnd, Some(transient_noise { na: 0.0, nt: 1n }()))`, transient | `v(a)` = 0 at every point; ngspice-47 on `V1 a 0 DC 1 TRNOISE(0 1n 0 0)` prints 1.0 (`vsrcload.c` adds `dc` for `TRNOISE` and `TRRANDOM`) |
| `MutualInductor { k: 1.5 }`; a non-increasing PWL; `LosslessTransmissionLine { td: Some(-1n) }` | `E0317` each (the `where`s work; no test holds them) |
| a `Bit<[f64; 4]>` carrier read in `analog` (the history a 1/f filter would keep) | `rustc` refuses the generated source (`E0277`, `f64: Div<R>`): a transpiler defect, no code |
| `out[k] = x` in a `fn` | `E0900` (no index assignment) |

## Checks

| Task | Commit | Verdict | Why |
| --- | --- | --- | --- |
| T152 | `1b8415093` | FAIL (doc) | "every refused probe is recorded" is checked, but SC3 and SC5 were not re-run, and the SC4, SC6 and SC9 rows of `baseline.md` record other forms than the rows describe (SC6: `[Electrical; N]` ports instead of an array param length `N * (N + 1) / 2`; SC9: a `signal` in a `digital` block instead of a carrier initial value by `match`; SC4 answers `E0321` where the row says `P0001`) |
| T153 | `d372c142f` | PASS | built from the tag, 44.2 and 47 both green, `--enable-xspice` deviation justified (upstream compile defect), the link refusal written in `oracle.md` as the criterion allows |
| T154+T155 | `0db7282b2` | T154 PASS, T155 FAIL | T154: a cell and a failing mutation per analysis, the 75 C cell runs both sides hot, L100 closed. T155: "two seeded noise waveforms of equal statistics pass" is proved with one sequence and its reversal, whose mean, variance and band powers are identical by construction; the test cannot fail for an independent second sequence, which T155's own caveat says the `NOISE` contract cannot hold below ~2e6 samples. The comparison exists but is shown on a tautology |
| T20 | `a6ec2e5a9` | PASS | pages and decisions; guards green; the synonym table regenerates the map (freshness guard passes) |
| T23 | `96da141d6` | PASS | the model matches `captemp.c`/`capload.c`; the `on_demand` test holds the family loading |
| T24 | `913b06015` | FAIL | "the parameter-coverage gate lists no param of these modules" is checked, but the gate never reads a matrix of the tree (F1). The cells themselves are sound (13, ngspice-47 green; the discharge window cut is a stimulus choice, not a bound) |
| T25+T26 | `534384dd4` | T25 FAIL, T26 PASS | T25 "the DC value follows ngspice's rule for the four cases": no twin has `dc` and a waveform together, and none reads a waveform's time-0 value in an `.op`; and the rule is wrong for `transient_noise`/`transient_random`, where ngspice adds `dc` (F2). T26: the four sources match `vcvs`..`ccvs` and the named 0 V source |
| T27 | `d7297cdf9` | FAIL | coverage gate (F1); the "both" case of T25 has no cell; the source-stepping cell is a reason pointing at "phase 4" with no task named (F6) |
| T30 | `a68da0be4` | PASS | pages; the `.tran` defaults and C3 decided per waveform |
| T31 | `036ea6a2c` | PASS | `M = k sqrt(l1 l2)` with the undivided inductances, as `muttemp.c` (checked: ngspice divides only the self flux by `m`); `k` refused by `where` (probe), but no test holds it (F7) |
| T32 | `41f49ded4` | FAIL | coverage gate only (F1). The 19 cells are sound; the 5 ns `.tran` cap is design §6.5's own handling (the walker gives the twin `print_step / 10` in every cell, so only ngspice is constrained) |
| T33 | `e1ba19e76` | PASS | corners as time points; `tr`, `tf` refused (no test, F7) |
| T34 | `256106ab5` | PASS | header is 86 characters (> 72): noted, history not rewritten |
| T35 | `96bd439dd` | FAIL | "mean, variance and spectrum slope match ngspice's within the `NOISE` contract" is checked and is not met: there is no ngspice comparison, no spectrum test, and the bounds are literals of the test (six standard errors; the telegraph mean `0.667 +- 0.25`), not a `ToleranceContract` (F3). GAPS L104 opened against the standing rule (F4). The `dc` offset of ngspice's `TRNOISE`/`TRRANDOM` is lost (F2). `interface/source.md` still shows `nalpha`/`namp` with no `where` and `rtscapt`/`rtsemt` as `Option`, the code refuses the first two and declares the others `f64 = 0.0` |
| T36 | `4cd479f6a` | FAIL | coverage gate (F1); the random rows are a reason resting on the literal-bound test (F3); no cell with a `dc` beside a waveform (F2) |
| T37 | `2203e17ac` | FAIL | "an expression over a voltage and over a sensed current both linearize in AC" is checked; the sensed-current half is not provable today (T38's own note) (F5) |
| T38 | `a7c34ada3` | FAIL | coverage gate (F1); the sensed-current cells are reasons with no need row (F5). The twelve twins are sound (300.15 K reference, `reciproctc`, `m`, `reciprocm` against ngspice) |
| T40 | `a20acb8e1` | PASS | consistent with `sw*.c` and `tra*.c` (see answer 5); `rel`/`abs` are `OP` (read-only) in ngspice-47's `tra.c`, so not params, but the page files them under an id `read-only` that design §3.9's closed list does not have (cosmetic) |
| T43 | `be6a8156a` | PASS | method of characteristics, `td` or `nl / f` (= `tratemp.c` with `trasetup.c`'s 1 GHz and 0.25), AC `exp(-jw td)`, reflections, all against ngspice-47 |
| T44 | `b51cdc7bf` | FAIL | coverage gate (F1); the initial-condition cell sets seeds equal to the operating point, so it passes with the seeding deleted; the reason for the other ic cell cites "the language-level test of the module", which does not exist (no test outside `tests/spice/` names the line); a `uic` cell was feasible, as T24 did for the capacitor (`charge.cir`: `.tran ... uic` against the held start); the step and short rows are reasons with Piperine's own value asserted nowhere (F8) |

Code rules over the diff: no free function, macro, `#[allow]` or missing `///` found in `src/spice/{deck,run,harmonics,walker}.rs`
or the MSL; `std/spice` is plain MSL (no `extern`, no intrinsic); `.expect` appears only in test support on paths a fixture
drives. The POM is untouched (no `src/pom` change but the `EMBEDDED` table).

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F1 The parameter-coverage gate reads no matrix of the tree; six matrix tasks check "lists no param of these modules" | `tests/parity/spice/gates.rs`: `Coverage` is built only from literals in two tests; no ceiling file exists, though tasks.md line 54 and T15's decision put it at the first model's first twin | write the per-model ceiling file and a test that runs `Coverage` over every `tests/spice/<family>/<model>/` against the module's params; it must also read positional values (`IC=`, `PULSE(...)`), or the page says how | |
| F2 `transient_noise` and `transient_random` drop the source's `dc` | probe above; `vsrcload.c` `case TRNOISE`/`TRRANDOM`: `if (VSRCdcGiven) value += VSRCdcValue`; `voltage_source.msl`/`current_source.msl` use `waveform.unwrap_or(dc)` | add `dc` for these two waveforms (an offset the source applies, or a param of the waveform), and a twin with `DC 1 TRNOISE(...)` / `TRRANDOM` with a deterministic part (`na = 0`, or the mean) | |
| F3 The random sources are not compared with ngspice, and their test writes its own bounds | `source.rs` `assert_moments` (`6.0 *` standard errors) and the telegraph's `0.25`; design §6.5 says "compare mean, variance and spectrum" with ngspice; SPM-28 allows only `ToleranceContract` | compare with ngspice's samples through `RandomStatistics` under `NOISE` with enough samples (an FFT band estimator in the support; a long `trrandom`/`trnoise` run), or put the question to the user as a spec change; uncheck T35's box until then | |
| F4 GAPS L104 (the 1/f part of `transient_noise`) opened with no owner | `GAPS.md` L104, "owner the follow-up ... none yet"; T39: GAPS gains no row; user rule: nothing deferred | remove L104; reopen T35's 1/f part in this feature (answer 4) and, for the array form, add an SC row | |
| F5 The sensed-current expression of a behavioural source is unproven and owned by nobody | T37 box checked; `matrix.toml` of `behavioral` reasons; `P0001` "flow probe read as a value" is `RefusalOwner::Unswept` in `refusal/forms.rs`, with no GAPS row and no SC row | uncheck T37's criterion; add an SC row (flow probe read as a value in a value input) to "Needs from spec-closure"; T37/T38 stay open on it | |
| F6 Language findings of T23, T25, T33/T34, T38 are reported to the user but are no need rows | tasks.md T23 (`ddt` under `if` over a `let` that calls a function or reads an `Option`: `P0001` / rustc), T25 (unguarded `unwrap` fails in rustc; a module with a value input is no IR instance: `i(v1)` `E0801`, no DC sweep of a library source), T33/T34 (`let`/`if` in `at(...)`, `%` on `f64`), T38 (F5) | one SC row each (or one row per cause) with the refusal text, the models it blocks and the first task; name the task that owns the source-stepping cell | |
| F7 No test holds a `where` of the library | `k`, `tr`/`tf`, PWL order, `z0`, `td`, `nalpha` refused only by probe; the only `std` test added is `on_demand` | one test per refusing `where` (a placement that fails with `E0317` naming the param) | |
| F8 The line's initial conditions, step and short are not held anywhere | T44 cell `initial_conditions` (seeds = OP); the false "language-level test" in its reason; step and short reasons assert no Piperine value | a `uic` cell with seeds that differ from the OP on a resistive circuit; the step and the short held against their exact answers in a test of the support (spec: an ngspice defect is recorded and Piperine's value asserted), or the short as a 0 V source with its current compared | |
| F9 `baseline.md` probes do not match their rows | T152 row above | re-run SC3, SC5 and the SC4/SC6/SC9 forms as written | |
| F10 `RandomStatistics` is shown on a reversed copy | `scaffold.rs` `two_seeded_waveforms_of_equal_statistics_pass_...` | two independent seeds of one distribution, with a sample count at which `NOISE` holds | |

Minor, no finding: the voltage source omits ngspice's `srcFact` in a transient's operating point (`vsrcload.c` `MODETRANOP`),
and the behavioural sources apply `source_scale()` in every analysis where `asrcload.c` applies it in `MODETRANOP` only (the
doc comment says "in the operating point of a transient"); converged values are equal, only the stepping path differs.

## Answers to the six questions

1. **T37's sensed-current criterion.** Not honestly marked: T37's box is checked while its note defers it to T38, and T38
   records it as unprovable. The cause is the front end: `P0001` "flow probe read as a value" in a value input (owner
   `Unswept` in `refusal/forms.rs`, no GAPS row) and `E0333` for `i(vs)` of an instance (that one is the spec, §8.2.14). It
   belongs to `spec-closure` as a new row of "Needs from spec-closure" (beside SC3, which owns reading a library source's
   current); T37 and T38 stay open on it (F5).
2. **Random sources.** Not the spec. Design §6.5 compares mean, variance and spectrum with ngspice; SPM-28 allows only a
   `ToleranceContract`; T35's criterion names ngspice and `NOISE`. The analytic six-standard-error test is a useful extra but
   it is a bound written in the test, has no spectrum, and the telegraph's `+-0.25` on 0.667 holds almost nothing. It is a gap
   with a cheap remedy inside the harness (an FFT estimator and a long run), not a reason (F3, F10).
3. **Stimulus changes.** The transformer's 5 ns `.tran` cap and the sine's 0.5 ns step are design §6.5's stated handling
   (ngspice's own step made small); the walker gives the twin `print_step / 10` in every cell anyway, so no bound moved. EXP
   delays between print points: ngspice-47 sets no breakpoint for `SIN`/`EXP` (`vsrcacct.c`), and "corners between print
   points" is a matrix row, so legitimate. The cosine drive of the line and the dropped step and 1 mOhm short are not a
   tolerance change either, but they remove design §6.2 rows ("a step", "shorted terminations") and the spec's rule for an
   ngspice defect ("Piperine's value is asserted") was not followed: nothing holds the line's step or short today (F8).
4. **L104.** Two things block a faithful 1/f: (a) ngspice's generator fills the whole run at once by an FFT
   (`1-f-code.c`), its length set by the stop time, which a model cannot read (design §3.4 rule 7); (b) the form an MSL
   waveform would keep a history in, a `Bit<[f64; N]>` carrier read in `analog`, fails in `rustc` today (probe), and there is
   no index assignment. (b) is a `spec-closure` need (an SC row); (a) is a library choice: a 1/f source can be built now from
   scalar carriers (a bank of first-order filters over a stated band, or Kasdin's filter as a sum recomputed from the seed),
   with an explicit param for the lowest frequency in place of the run length, and compared statistically as F3 does. It
   belongs to this feature (T35 reopened), not to GAPS (F4).
5. **Library decisions.** `Option` params follow SPM-11 where checked (`acmag`/`acphase`, `dc`, `narrow`/`short`/`di`, `dia`,
   `nt`, `td` of the line). `FluxLink` gives ngspice's `M = k sqrt(L1 L2)` with the self flux alone divided by `m`, as
   `indload.c`/`muttemp.c`. `SwitchInitial` with default `Off` matches `swparam.c` (no flag and `off` are the same state) and
   `roff` left out as `1 / gmin` matches `SW_OFF_CONDUCTANCE`. The line's `td` default `nl / f` with 0.25 and 1 GHz matches
   `trasetup.c`/`tratemp.c`. The held start without `uic` (seeds used whenever given) follows the spec's own choice (no `uic`;
   `ic` holds the start), but it differs from ngspice without `uic` (which ignores the ics), and nothing tests it (F8). One
   edge of the merged `l`/`nt` of `GeometricInductor`: in ngspice an instance `nt` beats a model `l`; a single param cannot
   say that (informational).
6. **T34's header** (`256106ab5`) is 86 characters, over 72; noted only.

## Round 2 (fix commits `4c909501b..54e952a6f`, head `54e952a6f`, 2026-12-11)

**Verdict**: FAIL. F1, F2, F4 to F7, F9 and F10 are closed; F3 and F8 are partly closed; R2-1 to R2-6 are new.

### Runs at `54e952a6f` (5G no-swap scope, cores 4-11, ngspice-47 via `PIPERINE_NGSPICE`)

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` (5G scope) | 4 min 10 s, 0 warnings, 0 errors |
| `cargo test -p piperine-parity --test parity spice::` (default threads) | **killed by the OOM killer at the 5G cap** after 33 tests had passed, during `the_waveforms_match_ngspice_in_every_cell_of_their_matrix` (R2-6) |
| the same test alone, `--test-threads=1` | passed, 62 s, maximum resident set **5.2 GB** |
| `spice::` with that test skipped | 34 passed |
| `piperine-parity --lib`; `piperine-language --test std`; every target of `piperine-repository-guards` | 63; 97; all passed |

### The round-1 findings

| Finding | At `54e952a6f` | Closed |
| --- | --- | --- |
| F1 coverage gate | `every_matrix_of_the_tree_sets_the_params_of_its_modules_up_to_its_ceiling` reads each module's params from the POM and the `name:` of its MSL twins, against `tests/spice/coverage.tsv`; every matrix but `scaffold` has a row. Ceilings are 0 except `source/waveform` 3 (`rtsam`, `rtscapt`, `rtsemt`), and T36's box is unchecked for it. Two weak points: a `name:` in a comment counts, and "set to a non-default value" (design §6.4) is not checked | `49199c664` |
| F2 `dc` beside `TRNOISE`/`TRRANDOM` | a `dc` param on both waveforms, with the cells `noise_dc` and `random_dc` against ngspice. The translation trap stays: `VoltageSource { dc: Some(1.0) }(.., Some(transient_noise { .. }()))` still drops the offset in a transient. The doc of `VoltageSource::dc` should say so | `1f07a9f46` |
| F3 random sources against ngspice | the cells now compare with ngspice's samples. The bound is `RandomStatistics::STANDARD_ERRORS = 6.0`, written in `harmonics.rs`, while each cell names `contract = "NOISE"`, which `compare_statistics` no longer reads (item 1) | partly, `b17b49df6` |
| F4 GAPS L104 | the row is gone and the 1/f part is built; its factor is fitted (items 2 and 3, R2-1) | `a8c1ac618` |
| F5 SC10 | the need row is written; T37's box is unchecked; T38's reasons cite SC10 | `4c909501b`, `54e952a6f` |
| F6 need rows | SC11 to SC16 are written, with the refusal texts. The source-stepping reason names T48 | `4c909501b` |
| F7 `where` tests | `tests/std/spice_where.rs` covers 16 params plus PWL length and the flicker ranges, each refused (`E0317`) and allowed. It asserts the code, not that the message names the param | `b0881ced5` |
| F8 the line | `uic_start` (seeds 0.2 and 0.3, not the operating point, against ngspice `uic` up to 90 ns) proves the seeding. The step is held to the exact ramp over 0 to 40 ns. **The short is not:** `short_cosine` is checked for `index in 1..100` at 0.2 ns, that is up to 19.8 ns, and the reflection returns at `2 td` = 20.14 ns. Only the operating point and the incident wave are held, which any termination would give in that window except through the DC divider | partly, `d6068fd09` |
| F9 baseline probes | SC3, SC4, SC5, SC6 and SC9 re-run as written | `4c909501b` |
| F10 statistics test | two independent seeds of 2^20 samples pass; twice the variance and a smoothed (coloured) sequence fail | `b17b49df6` |

### New findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| R2-1 The 1/f factor `1 + nalpha` is fitted to an ngspice-47 defect | `1-f-code.c` lines 77-78 (FFTW path, which this oracle takes: its log says "32778 1/f noise values", not a power of two) multiply the in-place r2c outputs as `hfa[i]*wfa[i] - hfa[i+1]*wfa[i+1]`, while complex `i` is stored at `[2i]`, `[2i+1]`, so neighbouring real and imaginary parts are mixed. Measured: ngspice's band power over Kasdin's closed form `namp^2 / |2 sin(w/2)|^nalpha` is 1.5, 1.9 and 2.3 at `nalpha` 0.6, 1 and 1.5, with the top bands lower. A numpy replica of lines 77-78 gives 1.47-1.49, 1.9-2.0 and 2.0-2.4, top band 1.35, 1.63, 1.88. The correct product gives 1.00 (0.8-0.9 at 1.5 from truncation). The library's bank without the fitted factor is at 0.86-0.99 of the closed form in the four lowest bands | per the spec ("ngspice's bugs"): drop the fitted factor and derive the bank from Kasdin's definition, `S(w) = namp^2 / |2 sin(w/2)|^nalpha`. Record the deviation with `1-f-code.c:77-78` and the measurement, and inform the user. Assert Piperine's value: a deterministic test of the bank's PSD against the closed form in all six bands, plus a statistical test of the output against it. The ngspice cells become a recorded deviation | |
| R2-2 Only the lowest four of six bands are compared for 1/f | `RandomStatistics::LOWEST_BANDS`; the top two differ by 10-30%. Part of that is R2-1 (the defect's top band falls to 1.35-1.88 of Kasdin). Part is the bank itself: poles up to 8 rad/sample target `w^-nalpha`, not `|2 sin(w/2)|^-nalpha`, and it is 0.77 of the closed form in band 5 at 0.6. For `nalpha < 1` most of the variance is in those two bands | after R2-1, set the section weights against the discrete target (a least-squares fit to the closed form, which is derivation and not fitting to the oracle) and hold all six bands | |
| R2-3 A statistics cell names a contract it does not apply | the seven `stat_*` cells say `contract = "NOISE"`; `compare_statistics` ignores `self.run.contract` and uses six standard errors (item 1) | as item 1 decides; until then the walker refuses `NOISE` on a `statistics(...)` or `spectrum(...)` quantity | |
| R2-4 No ngspice cell for Poisson or for the telegraph | `stat_*` covers gaussian, uniform, exponential, white and 1/f. `TRRANDOM` type 4 and `rtsam`/`rtscapt`/`rtsemt` are held only by the analytic test (the telegraph mean as 0.667 +- 0.25) | a `stat_poisson` cell and a telegraph cell against ngspice: mean, variance and the Lorentzian spectrum. Then lower the waveform ceiling to 0 | |
| R2-5 The behavioural source's stepping factor disagrees with its doc | `behavioral.msl` applies `source_scale()` in every analysis; its `///` and `asrcload.c` apply it in `MODETRANOP` only. `VoltageSource` omits `srcFact` in a transient's operating point (`vsrcload.c:469`) | guard with `analysis(Transient) && is_static()` as ngspice does; add the factor to the sources' transient operating point. Converged values do not move | |
| R2-6 The waveform matrix needs about 5 GB | at the 5G cap `spice::` is OOM-killed, and alone the test peaks at 5.2 GB RSS. The 32768-step transients of the seven `stat_*` cells, with the 20 unrolled flicker sections, run in one test while the others run beside it. A `cargo test --workspace` on 24 GB, beside another lane, is at risk | split the statistics cells into a matrix of their own (one test each), bound their memory (read the samples at print points without keeping every step), and report the peak in the task note | |

### The implementer's open items

1. **A statistical bound outside `ToleranceContract`.** Yes, it is a hidden tolerance as written. `STANDARD_ERRORS = 6.0` is a numeric bound in `harmonics.rs`, CLAUDE.md makes `ToleranceContract` the only place one is written, and SPM-28 says "an existing constant and no other bound". The cells also claim `NOISE`. The bound itself is sound, though: two independent draws can meet no relative tolerance, and a bound in standard errors is a false-alarm rate (about 1e-9 per statistic), not an accuracy. **Recommendation:** add a new class, not a retune. No existing constant changes; a new one, e.g. `ToleranceContract::STATISTICAL`, holds the number of standard errors with its rationale, and the statistics cells name it. This adds a contract, which SPM-28's "existing constants" and design §6.1 do not allow, so it is a spec amendment for the user to approve (code rule 1). Until then, FAIL, and the cells should not name `NOISE` (R2-3).
2. **Lowest four bands only.** FAIL (R2-2). The top two bands are where a shallow 1/f keeps its power. Their 10-30% gap is partly the ngspice defect (R2-1) and partly the bank's target `w^-nalpha` against the discrete `|2 sin(w/2)|^-nalpha`. **Fix:** derive the bank against the discrete closed form and hold all six bands against it.
3. **The fitted `1 + nalpha`.** Not acceptable; it must be derived. The factor is not a property of Kasdin's algorithm: the correct algorithm gives 1. It reproduces the indexing defect of `1-f-code.c:77-78` in the FFTW build of ngspice-47 (R2-1). The non-FFTW build, which uses Green's FFT and a power-of-two length, would give another number, so the fit also ties the library to one build option of the oracle. **Fix:** follow the spec's rule for an ngspice defect (record, inform, assert Piperine's value against the derivation).
4. **Telegraph uncovered, ceiling 3.** Honestly marked open (T36's box unchecked), so not hidden, but not acceptable at T36's close: design §6.4 wants the ceiling at 0 at the model's closure. **Fix:** a telegraph cell against ngspice by its statistics (mean `rtsam · rtsemt / (rtscapt + rtsemt)`, variance, Lorentzian spectrum), and Poisson too (R2-4). Then ceiling 0.
5. **T37 sensed current on SC10.** Acceptable: the box is unchecked, the need row is written with the refusal text and its first task, and T37 and T38 stay open on it, which is the user's rule. Not a FAIL of this round.
6. **Coverage gate reads MSL twins, not positional `.cir` values.** Acceptable. The MSL twin is where the library's param names live, and every twin mirrors its `.cir`, so reading `name:` in the MSL is the right source. Two small fixes: skip `//` comments, and check that the value differs from the param's default (design §6.4: "a non-default value").
7. **`srcFact` and `source_scale()`.** A small fidelity and doc defect; it does not block, but fix it now (R2-5). The behavioural source's code contradicts its own `///`. The converged values are equal, so no twin can see it, and the fix is two guards.

### Per task at `54e952a6f`

| Task | Verdict |
| --- | --- |
| T152 | PASS (F9 closed) |
| T153 | PASS |
| T154, T155 | PASS (F10 closed) |
| T20, T23, T26, T30, T31, T33, T34, T40, T43 | PASS |
| T24, T27, T32 | PASS (F1 closed; T27's `dc` and waveform cases now have cells) |
| T25 | PASS (the four DC cases have cells; F2 fixed by the waveform's `dc`) |
| T35 | FAIL: R2-1 (fitted factor), R2-2, item 1. Its open box is honest |
| T36 | FAIL: R2-3, R2-4, ceiling 3 (honestly open) |
| T37, T38 | open on SC10, honestly marked; R2-5 for T37's code |
| T44 | FAIL: the short is not held past `2 td` (F8) |

## Round 3 (fix commits `d2ea3083b`, `b5cd56bfc`, `eb7102da2`, head `eb7102da2`, 2026-12-11)

**Verdict: FAIL**, on T35 only. F8, R2-2, R2-3, R2-4 and R2-5 are closed and the derivation of the bank is right. But the `FLICKER_BANK` bound is a measured worst case, not a derived one. Below the range it is checked on, the bank is silently wrong by up to 70% (R3-1). The band test cannot see that, because its standard error is wrong for a steep spectrum (R3-2).

### Runs at `eb7102da2` (5G no-swap scope, cores 4-11, ngspice-47 via `PIPERINE_NGSPICE`)

| Run | Result |
| --- | --- |
| `cargo test -p piperine-parity --test parity spice::` (default threads, 8 cores) | OOM-killed (exit 143) after 38 tests passed (R2-6 partly open) |
| the five tests left over, `--test-threads=1` (`the_flicker_noise_has_the_closed_form_spectrum`, `the_poisson_…`, `the_telegraph_…`, `the_white_noise_…`, `the_waveforms_match_…`) | 5 passed, 26.7 s; all 43 `spice::` tests pass |
| `cargo test -p piperine-parity --lib` | 63 passed |
| `cargo test -p piperine-language --test std` | 99 passed (with `spice_stepping`, `spice_where`) |
| `cargo test -p piperine-repository-guards` | 93 + 2 + 27 + 28 + 5 + 5 + 4 + 5 + 41 + 9 passed, 0 failed |
| numeric check of the bank (scratch Python, the library's own widths, poles and deviations) | below |

### The round-2 items

| Item | Status | Evidence |
| --- | --- | --- |
| F8 shorted line past `2 td` | CLOSED | window 38 ns, past the first reflection at 20.14 ns. The expected wave is derived: the initial backward wave `(rest - Z0 · 1/(Rs+RL))/2` until `2 td`, then `Γ · cos(t - 2td)/2` with `Γ = (RL-Z0)/(RL+Z0)`. 189 points, TRAN_VOLTAGE |
| R2-1 fitted `1 + nalpha` | CLOSED | the factor is gone. The bank targets Kasdin's `namp²/|2 sin(w/2)|^nalpha`. The ngspice cells are reason cells citing `1-f-code.c:77-78` and `oracle.md`; the twins are held to the closed form |
| R2-2 four of six bands | CLOSED in code | `assert_spectrum_consistent`, `assert_closed_form` and `assert_consistent` compare all six; `LOWEST_BANDS` is removed. See R3-2 for what band 0 can prove |
| R2-3 cells name NOISE | CLOSED | the cells name `STATISTICAL`. The bound reads `ToleranceContract::STATISTICAL_STANDARD_ERRORS`; no number is left in `harmonics.rs` |
| R2-4 no Poisson or telegraph cell | CLOSED | `stat_poisson` (statistics) and `stat_telegraph` (spectrum) run against ngspice; the `source/statistics` ceiling is 0 and `source/waveform` is 0 |
| R2-5 `srcFact` | CLOSED in code | behavioural sources step under `analysis(Transient) && is_static()`; the voltage and current sources' transient waveforms step in the transient operating point only, and their DC steps outside a transient. The test is a text scan; see item 6 |
| R2-6 memory | PARTLY OPEN | one test per statistics cell; the transient is read into waveforms, so the steps are no longer cloned. The implementer measured 2.3 GB for telegraph and 1.5 GB for flicker. The `spice::` group at its default thread count still exceeds 5 GB here. Six 1.5-2.3 GB tests at once (about 12 GB) can still meet the 13G gate scope or the 24 GB machine. **Fix:** serialise the statistics and flicker tests, e.g. a `static Mutex<()>` taken in `SourceMatrix::statistics` and `FlickerRun`, or lower their peak |
| item 6 coverage gate | CLOSED | `without_comments` strips `//`. `defaulted_only` lists a param every twin sets only to its default |

### The questions of this round

1. **`ToleranceContract::STATISTICAL`: sound, with two defects.** The class itself is sound. Two independent seeded runs meet no relative tolerance; a bound in standard errors is a false-alarm rate, the decision is written in spec SPM-28 and design §6.1 as pending user confirmation, and `reltol = abstol = 0` makes a point quantity under it fail loud. Two defects:
   - **R3-3 (FAIL, small):** the walker refusal `require_contract_class` has no test. Nothing shows that a `statistics(...)` cell under `NOISE` is refused, nor a point under `STATISTICAL`. Add both to `scaffold.rs`, as the other refusals there are held.
   - **R3-4 (minor):** `is_statistical()` compares the `rationale` strings. A class's identity is its prose, so a reworded or duplicated rationale silently changes which comparison runs. A field or an enum of the class would say what it means.
2. **`FLICKER_BANK` reltol 0.04: chosen, not derived (R3-1, FAIL).** I evaluated the bank's density from its own widths, poles and deviations (24 sections, widths `2π·30e-6 … 400`, `log_step` 0.633).
   - **Error over 0.1 ≤ w ≤ π:** 2.94% (α 0.6), 0.23% (α 1), 3.32% (α 1.5). The rationale's 3.3% is a measured maximum, and 0.04 is the next round number above it.
   - **Where the error comes from:** it is truncation at the two ends, not the spacing.
     - At α 0.6 the mass above width 400 is missing at high w. Estimate: `(x/400)^α / (α·I)` ≈ 3.6% at x = 2.
     - At α 1.5 the mass below the lowest width is missing at low w.
     - The spacing error alone (24 sections against 2400 over the same range, ends at half weight) is ≤ 4.4e-4 over 0.1..π and ≤ 1.6e-3 from 30·w_min.
     - With the two tails in closed form, the bank matches Kasdin's density to 0.04% (α 0.6), 0.07% (α 1) and 0.15% (α 1.5) from 30·w_min to π. The tails are the mass `K·b_min^(2-α)/(2-α)` as one more Lorentzian at `b_min`, and the white `K·top^(-α)/α`.
   - **The right way:** add those two end terms, or widen the range by decades, so that no truncation is left. Then derive the bound from the spacing error, bound it, and state it as the class's figure (a few 1e-3). Assert it over the whole band the source claims, from the angle of `nfmin` to π, not at five chosen angles in 0.1..π.
   - **"Outside 0.1..π the error grows" is a silent inaccuracy, not a refused range.** At α 1.5 the bank is −10.5% at w = 0.01, −33% at w = 0.001 and −70% at the lowest bin of the 32768-sample run (2π/32768). At α 1 it is −8.6% at w = 0.001. Every one of those angles is above `nfmin` (30 Hz ↔ w = 1.9e-4), where the doc says the source has Kasdin's density, and nothing refuses or reports it: it breaks fail-loud (code rule 2) and the doc of `transient_noise`.
3. **The 1/f derivation: correct.**
   - An AR(1) section of pole p has density `s²/(1 - 2p cos w + p²)`. With `cos w = 1 - x²/2` this is `s²/(p(x² + b²))`, where `b = (1-p)/√p = 2 sinh(-ln p / 2)`; `flicker_pole` inverts that as `p = exp(-2 asinh(b/2))`.
   - Weights `c = K b^(2-α) Δ ln b`, summed over `c/(x²+b²)`, approximate `K ∫ b^(1-α)/(x²+b²) db = K x^(-α) I`, with `I = π/(2 sin(πα/2))` for 0 < α < 2. So `K = namp²/I`, `s² = c·p`, and nothing is fitted.
   - The only approximation is the one in question 2, and it can be removed.
4. **R3-2 (FAIL, part of T35): the band test cannot hold a steep spectrum.** `hold_band` sets the bound to `6·√(2/bins)` as if every bin of a band carried equal power. Under a 1/f^α density the lowest bins carry the band:
   - The effective number of independent bins, `(Σ S)² / Σ S²`, of band 0 (bins 1..512) is about 5 at α 1.5 and about 28 at α 1, not 256.
   - So at α 1.5 the true 6-SE band-0 bound is about 260%, while the test applies 53%. The test can neither fail a 47% deficit nor promise a 1e-9 false-alarm rate. A different seed can fail it at random, or pass a defect at random.
   - The bank's expected band 0 is in fact 47% under the closed form at α 1.5, and 10% under at α 1. It passes only because 53% > 47%.
   - Smaller: `hold_band` counts band 0 as 256 bins, but `closed_form_bands` sums 512.
   - **Fix:** weight the error by the effective bins of the reference density (`√(Σ S²) / Σ S` per band), or compare the bank's deterministic density over the low bins, as fixed in R3-1, rather than a noisy run.
5. **Telegraph by spectrum, mean analytic: enough, with a wording fix.**
   - The RTS samples are correlated (τ 3 µs and 6 µs at 1 µs steps), so the independent-sample SE of `assert_consistent` would be wrong for its mean and variance. Spectrum-only is the right comparison.
   - The six bands carry the variance outside DC, and their shape tests `rtscapt`/`rtsemt` against ngspice's generator.
   - The mean is held only analytically (2/3 ± 0.25, 4000 samples). That is loose, but it catches a wrong level or sign.
   - **R3-5 (minor):** `tasks.md` T36 says "mean, variance and the six octave bands … match ngspice's … for … the telegraph", which is not so. Say "the telegraph by its six bands, its mean against `rtsam · rtsemt/(rtscapt+rtsemt)`". Better, compare the mean with ngspice under the correlated SE `√(S(0)/N)`, taken from band 0.
6. **R2-5 tests scan text: acceptable only as a guard, not as the proof.**
   - `spice_stepping.rs` fails if the guard's text is removed. It would not fail if `is_static()` meant something other than `MODETRANOP`, or if the factor were applied to the wrong term, so it does not prove the behaviour.
   - `CurrentSource` is not in it at all.
   - The analog solver can set the source scale directly (`convergence.rs:324`, "Set the forced-source scale"). A behavioural test can therefore solve a transient's operating point and a DC operating point at scale 0.5, and read each source's value.
   - Not blocking (the converged values are equal and no twin can see the difference), but add the behavioural test or at least `CurrentSource` to the scan.
7. **SC17: PASS.** The refusal exists (`refusal/forms.rs:2082`, `MethodInConstExpression`, "this method in a const expression"), and the row names its symptom, the place it meets and its task. It blocks nothing: the twins read `flicker_density` in an analog block with literal constants, which is the language as it is.
8. **The header of `eb7102da2`** fails `check_commit.py` ("description should start lowercase: 'STATISTICAL class, …'"). Noted only; pushed history is not rewritten.

### Per task at `eb7102da2`

| Task | Verdict |
| --- | --- |
| T152, T153, T154, T155, T20, T23-T27, T30-T34, T40, T43 | PASS (unchanged; their cells pass at this head) |
| T44 | PASS (F8 closed) |
| T35 | FAIL: R3-1 (the bound is chosen and the bank is silently wrong below 0.1 rad) and R3-2 (the band test cannot see it). The derivation itself is right |
| T36 | PASS on its criteria (Poisson and telegraph against ngspice, six bands, `STATISTICAL`, ceilings 0), subject to the user's confirmation of `STATISTICAL`. R3-3 (an untested refusal) and R3-5 (wording) to fix |
| T37, T38 | open on SC10, honestly marked; R2-5 closed in code, question 6 to strengthen |
| R2-6 | partly open: serialise the statistics tests |

## Round 4 (fix commits `d638d4b58..2ee04439c`, head `2ee04439c`, 2026-12-11)

**Verdict: PASS.** Every round-3 item and R2-6 is closed. I judged each from the code, the tests and my own numbers, not from the implementer's notes. Every commit header of `ed0bdf2da..2ee04439c` passes `check_commit.py`.

### Runs at `2ee04439c` (5G no-swap scope, cores 4-11, ngspice-47 via `PIPERINE_NGSPICE`, one at a time)

| Run | Result |
| --- | --- |
| `cargo test -p piperine-parity --test parity spice::` at the **default** thread count | 47 passed, 32.5 s, peak RSS 1.58 GB (R2-6 closed) |
| `cargo test -p piperine-parity --lib` | 66 passed |
| `cargo test -p piperine-language --test std` | 100 passed |
| `cargo test -p piperine-repository-guards` | all targets passed, 0 failed |
| `cargo test -p piperine-solver --lib` | 40 passed |
| the bank's density, computed independently (Python, the library's formulas) | below |

### Per item

| Item | Verdict | Evidence |
| --- | --- | --- |
| R3-1 `FLICKER_BANK` bound | PASS | details below the table |
| R3-2 band error under a steep spectrum | PASS | details below the table |
| R3-3 untested refusal | PASS | `scaffold.rs`: `a_statistics_quantity_under_a_point_contract_is_refused` (statistics under `NOISE`) and `a_point_quantity_under_the_statistical_contract_is_refused` (a point under `STATISTICAL`, and a spectrum under `TRAN_VOLTAGE`). Each walks a one-cell copy of the model against the real oracle and asserts the refusal text |
| R3-4 class by prose | PASS | the `ContractClass { Point, Statistical }` field; `is_statistical` reads it. The unit test builds a contract with `STATISTICAL`'s rationale but the `Point` class and asserts it is not statistical; every other constant is `Point` |
| R3-5 telegraph mean and wording | PASS | `assert_correlated_consistent` holds the mean within 6 SE of `sqrt(S(0)/N)`, with `S(0)` the mean bin of band 0; that is right for the telegraph, flat below its corner at about 0.5 rad, over band 0's top at about 0.1 rad. A mutation test exists (a correlated run shifted by 0.05 fails, naming the mean). The T36 text now says what is compared |
| R2-6 memory | PASS | the `LONG_RUN` mutex serialises the 32768-sample runs, and `Reentry::LastStep` keeps no per-step state. The whole `spice::` group passes at default threads in the 5G scope with a peak of 1.58 GB |
| R2-5 stepping | PASS | details below the table |

**R3-1, `FLICKER_BANK` bound.**
- **The derivation.** I recomputed the bank (24 sections, `FLICKER_MARGIN` 50, `FLICKER_TOP` 400, end factors `1/(1-e^(-(2-a)h))` and `1/(1-e^(-a h))`). I evaluated it from the angle of `nfmin` to π, over `nfmin·nt` in [1e-7, 0.49] and α in [0.01, 1.99].
  - The worst error is 4.7e-4, at `nfmin·nt` = 1e-7, α 1.99, h = 1.051.
  - That is under the rationale's sum of 7.7e-4: the spacing term by Poisson summation ≤ 3.4e-4 at h = 1.05, the low lump ≤ 50^-2, the high lump ≤ (2/400)^(2+a).
  - All three terms are written in the rationale and in the `///` of `flicker_end_factor` and `flicker_deviation`. The 1e-3 is a derived figure, rounded up.
- **The `where` on `nfmin`.** It refuses `nfmin·nt` < 1e-7 or ≥ 0.5 with E0317. `spice_where.rs` holds 0.05 Hz and 500 kHz refused and 0.1 Hz, 30 Hz and 499 kHz accepted, at `nt` 1 µs.
- **The test** (`the_flicker_bank_has_the_closed_form_density_from_the_angle_of_nfmin_to_pi`): two floors (the runs' 30 Hz and the widest allowed), five exponents (0.1 to 1.9), two angles per octave from the floor to π, plus the lowest eight bins of a run, each held at 1e-3.
  - The old bank fails it: −70% at the run's lowest bin and 3.3% at w ≥ 0.1 (round 3), both far over 1e-3.
- **Below `nfmin`.** The doc says the density is not held there and bends to flat under `nfmin/50`. My numbers agree: −0.1% at a tenth of the floor angle (α 0.6), −32% at a fiftieth (α 1.5).
  - This is the documented flat region under the user's own `nfmin`, which is the spectrum's stated lower limit, so it is not silent.

**R3-2, band error under a steep spectrum.**
- **The error estimate.** The Hann periodogram's band error is `sqrt(35/18 · Σ E_k²)`, where 35/18 = 1 + 2(2/3)² + 2(1/6)², the window's neighbour correlations.
  - By Cauchy-Schwarz it is an upper bound, exact for a locally flat band.
  - Under a steep density it takes the error of the few bins that carry the band: band 0's 6 SE is 58%, 142% and 318% of the band at α 0.6, 1 and 1.5, against the old 53% for all.
  - So band 0 of a noisy run now honestly holds almost nothing at α ≥ 1, and `a_steep_band_has_the_error_of_its_few_strong_bins` states that.
  - The low bins are held deterministically instead, by the density test of R3-1, which reads the lowest eight bins at 1e-3. That is the right split.
- **The bin count.** `the_bands_of_the_closed_form_count_every_bin_of_their_band` fixes the 256-for-512 miscount.
- **What a mutation does.** By expected values, the noisy spectrum test fails an amplitude error of about 10% in power or more (the band-5 bound is 9.3%). It does not fail an exponent error of 0.1 by itself (the most it moves a band is 5.6% in band 5); the density test fails that by a factor of 60.
- **The white bands.** Their bound is now `sqrt(35/18)` times the rectangular one. That is the window's real variance and is derived, not a retune.

**R2-5, stepping.**
- **The twin.** `tests/spice/source/stepping/scaled.msl` puts each of the six sources on its own node: DC, waveform and expression, voltage and current.
- **The behavioural test.** `the_sources_step_in_a_transient_operating_point_and_their_dc_elsewhere` solves the DC and the transient operating point at scale 1 and at 0.5, through `DcSolver::set_source_scale`.
  - It expects, derived by hand from `vsrcload.c` 82/469 and `asrcload.c` 58: at 0.5 in DC only the given DCs halve; in the transient operating point everything halves.
  - It would fail on the round-2 behaviour (the behavioural sources stepping in a DC) and on a missing guard.
- **The text scan** now also covers `CurrentSource`, and it says it is the guard, not the proof.

### Other checks

- **No assertion weakened.** `spice_where` only adds values. The five-angle density test is replaced by a superset over more floors, exponents and angles at a 40 times tighter bound. The telegraph's analytic mean test is unchanged. The band bounds change only by the derived Hann factor.
- **No tolerance retuned** but `FLICKER_BANK` (0.04 → 1e-3, derived). The nine point constants are unchanged apart from the new `class` field.
- **Note (not a FAIL):** `piperine-solver` changed: `DcSolver` and `HomotopyDriver` are exported from the prelude, and two `pub` fields of `DcSolver` got doc comments. No behaviour moved, but `tasks.md` says no model-phase task changes a solver. The user may want to know this API surface was widened for a test.
- **Note:** the user still has to confirm `STATISTICAL` and `FLICKER_BANK` (SPM-28 amendment, "pending user confirmation").

### Per task at `2ee04439c`

| Task | Verdict |
| --- | --- |
| T152, T153, T154, T155, T20, T23-T27, T30-T34, T40, T43, T44 | PASS |
| T35 | PASS (R3-1, R3-2 closed), subject to the user confirming `FLICKER_BANK` and `STATISTICAL` |
| T36 | PASS (R3-3, R3-4, R3-5 closed), subject to the user confirming `STATISTICAL` |
| T37, T38 | open on SC10, honestly marked; R2-5 closed with a behavioural test |
