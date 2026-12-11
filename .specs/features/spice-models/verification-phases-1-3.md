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
