# Spice Models verification: phases 4 to 8 and 10 (the tasks committed so far)

## Round 1 (head `9e1e792b5`, 2026-12-11)

**Verdict**: FAIL (T62, T67, T77, T47+T68 tolerance placement, T48, T63, T68, the SC18 fix, the T92 rows; the defects are listed under Findings)
**Head**: `9e1e792b5` on `feature/spice-models-rest`; diff range `addec82ba..9e1e792b5`
**Verifier**: independent sub-agent (author != verifier), Opus
**Scope**: T46, T47, T48, T55, T62, T63, T67, T68, T77, T89, T92 (the stop), the SC18 fix `3e2606f19`, `cbae78878`, `9e1e792b5`.

### Runs at the head (ngspice-47 via `PIPERINE_NGSPICE`, 5G no-swap scope, cores 4-11, one at a time)

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 3 min 39 s, 0 warnings, 0 errors |
| `cargo test -p piperine-transpile` | 250 passed, 0 failed |
| `cargo test -p piperine-language` | 1549 passed, 0 failed |
| `cargo test -p piperine-parity --test parity spice::` | 56 passed, 0 failed (31.6 s; no OOM at 5G this time) |
| `cargo test -p piperine-parity --lib` | 66 passed |
| `cargo test -p piperine --test integrated` | 42 passed |
| `cargo test -p piperine-repository-guards` | 219 passed, 0 failed |
| `git diff addec82ba..9e1e792b5 -- crates/piperine-parity/src/contract.rs` | empty: no contract changed |

Throwaway mutations and probes (each reverted with `git show HEAD:<file> > <file>`; the tree is clean at the end):

| Change | Result |
| --- | --- |
| diode: `forward_current` times 2 | the `currents` matrix fails (control: the pipeline re-embeds `std`) |
| diode: the bottom junction's reverse region `reverse_current(..)` times **2** | **all 13 cells pass** (F2) |
| diode: `tunnel_current` times 1.2 | the matrix fails |
| bjt: the vertical substrate current's sign flipped (`i(s, cp)`) | the matrix fails |
| bjt: the **lateral** substrate current's sign flipped (`i(s, bp)`) | **all 16 cells pass** (F3) |
| bjt: the base-collector leakage `cbcn` times **1.5** | **all 16 cells pass** (F3) |
| junction: `400e-6` to `400.1e-6` in `capacitance_at_temperature` | 180 of 1373 grid rows fail |
| meyer: `MINIMUM_SATURATION_VOLTAGE` 0.025 to 0.0251 | 240 of 4556 grid rows fail |
| `gate_charging.cir` `.tran 1n 400n 0 1n` (start 0) | fails at 1 ns: 3.136e-3 against 2.905e-3 (the RC start, RC is about 4 ns) |
| start 2 ns | fails at 3 ns |
| start 4, 6, 8, 12, 16 ns | passes 4 to 18 ns, **fails at 19 ns**: 0.40963 against 0.41038, difference 7.5e-4 > bound 4.1e-4 |
| start 19 ns | **fails at 20 ns**: 0.43660 against 0.43715, 5.4e-4 > 4.4e-4 |
| start 19.5 ns, 20 ns (committed) | passes |
| cross.rs: the SC18 line removed | `cargo test -p piperine-transpile`: **250 passed, 0 failed** (F5) |
| interface pages: every `IOP*`/`IP*` name of the ngspice-47 tables of `dio`, `bjt`, `jfet`, `jfet2` (`jfet2parm.h`), `mes`, `mesa`, `hfet1`, `hfet2`, `mos1`..`mos9`, `vdmos`, `urc`, `ltra`, `txl`, `cpl` searched in the page | every name is a row or an exclusion, except names ngspice marks redundant (`IOPR`, `IOPAR`, `PARAMR`: `ik`, `va`, `vb`, `c2`, `c4`, `pe`, `me`, `pc`, `mc`, `ps`, `ms`, `ccs`, `csub`, `trb`, `trc`, `tre`, `tref`, `nk` of bjt; `uo`, `vt0`, `delvt0` of mos; `tphib`, `tggr`, `alphat` of mesa; `vth0`, `vtotc`, `bex` of vdmos), which design §3.2 rule 1 says are not names, and `sens_*` (row `sens`) |

## Checks

| Task | Commit | Verdict | Why |
| --- | --- | --- | --- |
| T46 | `d0cee7eb1` | PASS | every settable name of `dio` and `urc` is a row or an exclusion; the eight decisions are reasoned; `tlev`/`tlevc` laws and the one fatal check (`level` 2) are stated; units present |
| T55 | `385220cc9` | PASS (minor) | complete against `jfet.c`, `jfet2parm.h`, `mes.c`; the generated "Decisions taken" are generic (F7) |
| T62 | `276e79141` | FAIL | F6: `tlev`, `tlevc` have unit `K` and say only "Temperature equation selector" where the task asks which law each selects; the `ic-vector` row and decision 5 name `icvds`, `icvgs` (JFET names; the bipolar has `icvbe`, `icvce`); decision 10 says the quasi-saturation set is enabled by "`rco` above zero", where `bjtload.c:507` reads `BJTintCollResistGiven` and `bjtsetup.c:163` clamps to 0.01; `quasimod` keeps ngspice's copy-paste meaning "Temperature equation selector" |
| T67 | `4e33db313` | FAIL | F6: the task asks which of `vto`, `kp`, `gamma`, `phi` is computed from which process params **per level**; decision 9 gives one rule for all levels, and it is wrong for two: `Mos6` has no `kp` (it computes `kc = 0.5 u0 cox`, `mos6temp.c:65`); `Mos1` and `Mos6` compute it only when `tox` is given and non-zero (`mos1temp.c:61`, `mos6temp.c:60`), while `Mos2`, `Mos3`, `Mos9` default `tox` to 1e-7 and always compute it (`mos2temp.c:62`, `mos3set.c:133`). The `kp` row is `option` in `Mos1` and `computed` in `Mos2` for the same rule |
| T77 | `63a397f2f` | FAIL | F6: the task asks "which HFET and MESA defaults the extractor did not find"; the page does not list them, and turns them into `Option` with no default stated. `hfetsetup.c` 35-60 and 224-229 set them: `vt0` 0.15 / -0.15 and `eta` 1.28 / 1.4 by polarity, `klambda`, `kmu`, `kvto` 0. `gatemod` is declared "`i32`, required" although ngspice has no check and the model is zero-allocated, so a card without it is level `gatemod = 0` (`hfetload.c:275`) |
| T89 | `9109dae28` | PASS (minor) | complete against `ltra.c`, `txl.c`, `cpl.c`; the cases, kernels and closed forms are stated; the full-matrix decision for `cpl` is reasoned. Decision 6 ("the closed forms of `ltramisc.c` are the `second_integral` of each") contradicts the RLC row just above it (T92 found this: SC20); `trytocompact` is "not modelled" in decision 2 but has no row of design §3.9 |
| T47 | `0158390f0` | FAIL (F1 only) | the functions restate `diotemp.c`, `devsup.c` line by line (checked: `DEVlimitlog`, `pbfact`, `gmaold`/`gmanew`, the `xbv` loop); 1373 rows hold at 1e-12; my mutation fails 180 rows; `limitlog(x, x) == x` is tested. The bound is written in the test (F1) |
| T48 | `aa6a0943e` | FAIL | F2: "each region's current equals ngspice's in a single-point twin" is checked, but the reverse region is not observed: doubling it passes all 13 cells. Every cell reads only `v(out)` behind 0.1-10 kOhm under `DC_VOLTAGE`; in `reverse` the whole diode current (about 1.2 uA) moves `v(out)` by about 1.2 mV, under the bound of 2 mV. The breakdown voltage after matching, the internal nodes, the `///`s, forward, breakdown and tunnelling are held |
| T63 | `4df0c2ea7` | FAIL | F3: "the substrate current has ngspice's sign for lateral and vertical" is checked, but the lateral sign is not observed (flipping it passes): in `substrate_lateral` the junction is reverse biased (`vsub = type·subs·(vs − vb) ≈ −0.2 V`, about 2e-14 A), although its `.cir` says "forward biased"; `substrate_vertical_pnp` is reverse biased too (`vsub ≈ −4 V`). The base-collector leakage (`isc`, `nc`) is set by `leakage_ratio` but never conducts (vbc ≈ −4.5 V): 1.5 times it passes. The Gummel plots (both polarities, `DC_CURRENT`) and the vertical npn substrate are sound. The coverage ceiling 44 is honest: every unset param is a charge, noise, safe-operating-area or thermal param of T64/T65 (`cje`..`tmjs2`, `kf`, `af`, `vbe_max`..`te_max`, `rth0`, `qco`, `fc`) |
| T68 | `4eda56c14` | FAIL | F1 (bound in the test); F4: the `gate_charging` window is fitted (below); R4 is decided on the points the window removes. The grid (4556 rows) is sound and a mutation fails 240 rows |
| SC18 fix | `3e2606f19` | FAIL (small) | root cause right and general: the three call sites that pass params to a generic block (`analog.rs` terms, `limit.rs`, `cross.rs`) now all go through `lifted`; there is no fourth (`grep is_plain(`). The `limit` test reads the `Option` at `Some` and `None` and fails without the fix. F5: the `cross.rs` change has no test |
| T63 elaboration fix | in `4df0c2ea7` | PASS (note) | `two_sites_written_with_one_name_are_named_apart` holds it; a `fix(elaboration)` commit of its own would have been the rule (one task per commit), as SC18 had |
| T92 stop | `d1ba46fa8` | FAIL (doc) | F8: nothing is written around the stop (no `lossy.msl`), but SC19 states "no form of core or `std::core` reads the kind of solve", and `is_static()` (`std/core.msl:60`, "the equilibrium test", used by `behavioral.msl` and `std/analog.msl`) is that form; the row was not probed with it. Both rows have 4 of the table's 6 columns (no first task, no GAPS row); the phase table (`| 10 |`) and the "40 of the 128 tasks" sentence still list T92 as running now |
| `cbae78878` | | PASS | the scan splits on `;` with whitespace collapsed and counts every call (a line with two calls was one entry before, two now); the three tests' counts and texts are unchanged; it is no weaker than the line scan |
| `9e1e792b5` | | PASS | a token comparison of the nine files before and after differs only by trailing commas; no semantics moved. Its body has a literal `\n` ("on this\nbranch"), cosmetic |
| commit headers | all 15 | PASS | `check_commit.py --message` exits 0 for each |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| F1 The 1e-12 bound of the function grids is written in the test, not in `ToleranceContract` | `function_grid.rs:40` `const RELATIVE_BOUND: f64 = 1e-12;` compared in `differences`. CLAUDE.md: "`ToleranceContract` is the only place a numeric tolerance is written"; `contract.rs`'s own header: "a parity test calls `ToleranceContract::assert` and never compares a difference with a literal"; SPM-28 "one of the `ToleranceContract` constants and no other bound". Rounds 2 and 3 of phases 1-3 judged the same thing (`STANDARD_ERRORS = 6.0` in `harmonics.rs`) a hidden tolerance and moved it into `STATISTICAL`. That the task's text names 1e-12 makes the number the criterion's, not its place | add a class, e.g. `ToleranceContract::FUNCTION_GRID` (`reltol 1e-12`, `abstol 0`, rationale: "the C original restated in MSL; only the order of floating-point operations differs"), make `FunctionGrid` compare through it, and list it in the SPM-28 amendment pending user confirmation beside `STATISTICAL` and `FLICKER_BANK` | |
| F2 The diode's reverse region is not observed | mutation above; every diode cell reads `v(out)` under `DC_VOLTAGE` behind a resistor, so a current below about 1e-3 · V / R is invisible | read the diode current where it is small: `i(v1)` under `DC_CURRENT` (the Bjt twins already read `i(v1)`), or drive the reverse cell with a current source and read the voltage. Add the same check to `reverse` and to the tunnelling cells (their tunnelling current is only 2.5 to 7 times the voltage bound), then show the doubled-reverse mutation failing | |
| F3 The lateral substrate and the base-collector leakage of the Bjt are not observed | mutations above; `substrate_lateral.cir` claims "forward biased", the junction is at about −0.2 V | bias the lateral substrate forward against the **base** (e.g. `vs` above `vb` for the pnp: `vsub = (−1)(−1)(vs − vb) > 0`), and the vertical pnp against the collector; give `leakage_ratio` (or a new cell) a forward base-collector junction (saturation) so `isc`/`nc` conduct; read currents (`i(v3)`, `i(v2)`) under `DC_CURRENT`; show the two mutations failing | |
| F4 The `gate_charging` window is fitted, and R4 is decided on what it removes | the start-time scan above: after the RC start (gone by 4 ns) the only points that fail are at 19-20 ns, `v(g)` 0.41-0.44 V, just past `vgst = −phi/2` (0.4 V), where `DEVqmeyer` switches `capgs` on and the total capacitance turns from falling to rising (`devsup.c` 704-710); the difference is 1.2 to 1.8 times `TRAN_VOLTAGE`, and the window starts at the first time that passes. ngspice integrates there with the **averaged** capacitance (`mos1load.c` 778-786: `state0 + state1`) and the charge `(vgs − vgs1)·capgs + qgs_old` (822); the twin uses the present capacitance (`c * ddt(v)`). That is exactly the R4 question, and spike.md's reason ("a 2 ns edge into a 39 ns RC", 4-8%) describes another circuit: this cell is a 200 ns ramp into about 4 ns, and its start is gone by 4 ns. The window is in spike.md only, not in the matrix, `oracle.md` or the contract | compare from the end of the RC start only (4 ns, stated with its derivation in the matrix and `oracle.md`), or from 0 with the start explained; then either implement ngspice's form (the previous capacitance in a signal, the charge by `(v − v1)·(c + c1)/2`) and show the cell passing through 0.4 V, or keep `c * ddt(v)` and record the difference as a deviation with `mos1load.c` 778-822 and inform the user (spec: no contract widened, no window moved). Rewrite R4 in spike.md with the measured numbers | |
| F5 The `cross` half of the SC18 fix has no test | `3e2606f19` touches `print/digital/cross.rs`; no test names it | a test beside `an_option_param_read_in_the_closure_of_a_limit_is_read_at_both_reals`: an `above`/`cross` whose expression reads an `Option<f64>` param, compiled and evaluated at `Some` and `None`; show it failing with the line removed | |
| F6 Three generated interface pages miss what their task asks | T62, T67, T77 rows above | bipolar: unit `—` for `tlev`, `tlevc`, `quasimod`; say per value which law (`bjttemp.c` 166-290: `tlev` 0/1 the SPICE law, 3 the power laws; `tlevc` 0/1); `icvbe`, `icvce` in the `ic-vector` row and decision 5; "enabled when `rco` is given (clamped to 0.01)". mosfet: decision 9 per level (`Mos1`, `Mos6` only with `tox` given; `Mos2`, `Mos3`, `Mos9` `tox` 1e-7; `Mos6` `kc`), and one given-ness for `kp`. mesfet: a list of the defaults `hfetsetup.c`/`mesasetup.c` set that the extractor missed, each row's default stated (`vt0`, `eta` by polarity; `klambda`, `kmu`, `kvto` `f64 = 0.0`), `gatemod` `i32 = 0` | |
| F7 The generated "Decisions taken" are one text for four pages | decision 1 of `bipolar.md`, `mosfet.md`, `mesfet.md` cites "ngspice's `xti` of the JFET"; decision 5 names the JFET's `icvds`, `icvgs` everywhere | make `tools/interface.py` print per-family decisions, or name the family's own example | |
| F8 SC19 and SC20 are not yet honest need rows | SC19 says no form reads the kind of solve; `is_static()` does, and `convolve` instances stand at module level, so `if is_static() { DC equations } else { the convolution equations }` may express the RC case (the transient memory `steady · x₀` with ngspice's 0, 1, 0 is what the transient needs). SC20 is a parity question (ngspice's number depends on its step grid), not a missing form: a `second_integral` computed by quadrature in a `fn` is MSL today; the row should say why that is not acceptable (cost: one quadrature per history sample per step) | probe the `is_static()` form and write the refusal text it gives, or drop SC19 and do the RC case; for SC20 state the reason against quadrature and that a recorded deviation from ngspice's grid-dependent integral is the alternative, for the user to choose; fill the "First task" and "GAPS row" columns; update the phase-10 row and the "40 of 128" sentence | |

Minor, no finding: `junction.msl` fixes `RELATIVE_TOLERANCE = 1e-3` for the breakdown matching where `diotemp.c` reads the run's `CKTreltol`; the Gummel plots' lowest decade (Ib, Ic below 1e-12 A at 0.2-0.25 V) lies under the `DC_CURRENT` floor, so nine of the ten decades are held; `Diode`'s `where` on `rsw` refuses `jsw = 0` with `rsw` given, which ngspice accepts.

## Answers to the questions of the brief

1. **The 1e-12 grid bound outside `ToleranceContract`: a violation (F1).** The bound is a numeric tolerance of a comparison against an oracle program, and the rule allows one place for it. The same argument was decided twice in phases 1-3 (`STATISTICAL`, `FLICKER_BANK` moved into the contract). The fix is mechanical and changes no number.
2. **SC18.** Root cause correct and general (above). The missing `cross` test is a gap (F5): no test fails if that line is removed.
3. **T48, T63 cells.** Not enough for the stated coverage: each has a region or sign whose doubling or flipping passes (F2, F3). The ceilings are honest.
4. **The `gate_charging` window.** A disguised weakening, not a measurement choice (F4): the RC start needs 4 ns; the extra 16 ns removes exactly the points where `c * ddt(v)` and ngspice's averaged capacitance disagree by up to 1.8 times the bound, and it is documented only in spike.md with a reason that describes another circuit. R4 is therefore not soundly decided.
5. **T92.** Nothing is written around the stop. SC20's reason is real but the row is framed as a missing form; SC19's central claim is contradicted by `is_static()` (F8).
6. **The formatter fix.** Checks no less than before.

## Per task at `9e1e792b5`

| Task | Verdict |
| --- | --- |
| T46, T55, T89 | PASS |
| T62, T67, T77 | FAIL (F6, F7) |
| T47 | FAIL (F1) |
| T48 | FAIL (F2) |
| T63 | FAIL (F3) |
| T68 | FAIL (F1, F4) |
| SC18 fix | FAIL (F5) |
| T92 stop | FAIL, doc (F8) |
| `cbae78878`, `9e1e792b5` | PASS |

## Implementer's fixes after round 1 (not a verdict; the verifier closes the table)

| Finding | Fix | Proof now |
| --- | --- | --- |
| F1 | `ToleranceContract::FUNCTION_GRID` (reltol 1e-12, abstol 0, `ContractClass::Point`, pending user confirmation like `STATISTICAL` and `FLICKER_BANK`; listed in the SPM-28 amendment of spec.md and design.md); `FunctionGrid::differences` compares through `holds`; the literal is gone | the grids pass (`spice::diode`, `spice::mosfet` grid tests); `--lib` 66 passed |
| F2 | four cells read `i(v1)` under `DC_CURRENT` for `reverse`, `tunnel_reverse`, `tunnel_band_gap`, `sidewall_shared` | `reverse_current` times 2 fails `currents-reverse / i(v1)`; the sidewall tunnel times 1.2 fails `currents-tunnel_reverse / i(v1)`; the bottom tunnel times 1.2 fails `currents-tunnel_band_gap / v(out)` |
| F3 | lateral pnp substrate forward against the base (`vs` -0.2), vertical pnp against the collector (`vs` -5.5), both read as `i(v2)`, `i(v3)`; new cell `collector_leakage` (saturated npn, `isc` 2000, `nc` 1.4) read as `i(v1)`, `i(v2)` | lateral sign flipped fails `substrate_lateral / i(v2)` (7.25e-7 against 1.097e-6); `cbcn` times 1.5 fails `collector_leakage / i(v1)` (1.709e-4 against 1.540e-4); the vertical sign flipped fails `gummel_npn / i(v2)` first (the vertical-pnp cell is held by the same sign through `substrate_sign`, not separately mutated) |
| F5 | `an_option_param_read_by_a_cross_watch_is_read_at_both_reals` | with the `lifted` branch of `cross.rs` removed: `rustc` E0308 "expected `Option<RealDual<1>>`, found `Option<f64>`", the test fails |
| F6, F7 | `tools/interface.py` reads the defaults of each setup file from the C (`setup_defaults`), has per-row overrides and per-family decisions; the four pages regenerated | the guards pass (219 tests) |
| F8 | SC19 withdrawn: probed `if is_static() { v(b) +> 2.0 * v(a); } else { v(b) +> y; }` with `y = convolve(..)`: op reads 2.0, the transient starts at 2.0 then reads the convolution; SC20 rewritten (cost, recorded-deviation alternative, six columns); phase 10 row and "39 of 128" | text only |
| F4 | **not done**: see the report. ngspice's charge form needs the value of an analog expression at the previous accepted time point (`CKTstate1`); the language has none (`delay` is by time, a carrier read by `analog` is a jump of §15.2) | the window of `gate_charging` and R4 are as they were |
| minor | `rsw` with `jsw = 0` accepted (a cell compares it with ngspice; the sidewall's critical voltage is 0 at no saturation current); `junction.msl` keeps `RELATIVE_TOLERANCE = 1e-3`: no form of `std::core` reads the run's `reltol` (§14.4.6 names no session parameter) | `spice::diode` matrix passes |

## Round 2 (fix commits `58f7e0e60..b5e981208`, head `b5e981208`, 2026-12-11)

**Verdict: FAIL.** F1, F2, F3, F5, F7 and F8 are closed. F6 is closed for T62 and T67; T77 has residual unit and default defects (R2-1). The `rsw` minor is closed, with a note. F4 is open. T68 cannot keep its box, and its status is set out below.

### Runs at `b5e981208` (5G no-swap scope, cores 4-11, ngspice-47 via `PIPERINE_NGSPICE`, one at a time)

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors |
| `cargo test -p piperine-transpile` | 251 passed (one more: the `cross` test) |
| `cargo test -p piperine-language` | 1549 passed |
| `cargo test -p piperine-parity --test parity spice::` | 56 passed (32 s) |
| `cargo test -p piperine-parity --lib` | 66 passed |
| `cargo test -p piperine --test integrated` | 42 passed |
| `cargo test -p piperine-repository-guards` | 219 passed |

Mutations, each reverted with `git show HEAD:<file> > <file>` (tree clean at the end):

| Change | Result |
| --- | --- |
| diode: the bottom junction's `reverse_current` times 2 | fails `currents-reverse / i(v1)` |
| bjt: the lateral substrate current's sign flipped (`i(s, bp)`) | fails `currents-substrate_lateral / i(v2)` |
| bjt: the sign flipped **for a vertical pnp only** (`substrate_sign = if vertical { if is_npn { polarity_sign } else { -polarity_sign } } ..`; the npn untouched) | fails `currents-substrate_vertical_pnp / v(c)`: the vertical pnp cell now holds its own sign |
| bjt: `cbcn` times 1.5 | fails `currents-collector_leakage / i(v1)` |
| `cross.rs`: the `lifted` branch removed | `an_option_param_read_by_a_cross_watch_is_read_at_both_reals` fails (`rustc` E0308) |
| probe of SC19: a module whose `analog` reads `convolve(v(a), K, 0.5, R)` as `y`, with `if is_static() { v(b) +> 2.0 * v(a); } else { v(b) +> y + 2.0 * v(a); }`, run by `piperine run` | `op` gives `b` = 2.0; `transient` gives 2.0 at t = 0, then 2.5 (`steady · x₀` added): the equilibrium solve and the steps read different equations |

### The round-1 findings

| Finding | At `b5e981208` | Closed |
| --- | --- | --- |
| F1 grid bound | `ToleranceContract::FUNCTION_GRID` (reltol 1e-12, abstol 0, `Point`, rationale, "pending user confirmation"). It is listed in the SPM-28 amendment of spec.md and design.md and in the class test. `FunctionGrid::differences` goes through `holds`, which is the same inequality, and no literal is left. The grids pass. The user still has to confirm it, as with `STATISTICAL` and `FLICKER_BANK` | `58f7e0e60` |
| F2 diode reverse | `i(v1)` under `DC_CURRENT` in `reverse`, `tunnel_reverse`, `tunnel_band_gap`, `sidewall_shared`. My doubled-reverse mutation fails | `4d1298c7e` |
| F3 bjt substrate and leakage | the lateral junction is forward against the base (`vs` −0.2 V) and the vertical pnp against the collector (`vs` −5.5 V); both are read as `i(v2)`, `i(v3)`. `collector_leakage` saturates an npn with `isc` 2000, `nc` 1.4. All three mutations fail, the vertical pnp in its own cell | `02edfade4` |
| F5 `cross` test | the test compiles a `cross` watch over `v(a) − level.unwrap_or(0.5)`, evaluates it at `Some(0.25)` and `None`, and asserts the value and the Jacobian. It fails without the line | `5a2ea9c6e` |
| F6 pages (T62) | `tlev`, `tlevc`, `quasimod` have unit `—`, and each value's law is stated. Checked against `bjttemp.c` 166-290 in `/var/tmp/ngspice-47-src`: `tlev` 0 gives `exp(ratlog·xtb)` and 1 gives `1 + xtb·dt`, 3 gives the power laws; `tlevc` 0 and 1; `quasimod` at 216. The `ic-vector` row names `icvbe`, `icvce`. `rco` is "given, clamped to 0.01" | `ae5e0e480` |
| F6 pages (T67) | decision 9 is now per level and matches the C: `mos1set.c` sets `kp` 2e-5 left out; `mos1temp.c` 61 and 73-74 (`tox` given and non-zero; `nsub` above 1.45e16); `mos6set.c` 48 sets `kc` 5e-5; `tox` is 1e-7 in `mos2temp.c` 62, `mos3set.c` 133, `mos9set.c` 133 | `ae5e0e480` |
| F6 pages (T77) | decision 12 and the rows give the setup defaults (`hfetsetup.c`, `hfet2setup.c`): `vt0` ±0.15, `eta` 1.28/1.4, `mu` 0.4/0.03, `vs` 1.5e5/0.8e5 by polarity; `klambda`, `kmu`, `kvto` `f64 = 0.0`; `gatemod` `i32 = 0` with the zero-allocation reason. Checked against the C. Residual defects remain: R2-1 | partly |
| F7 generic decisions | decision 1 of each page cites its own family (`rco`; `phib`, `tf` of the MESA and HFET); decision 5 names the family's own `ic` params; per-family decisions are printed by `tools/interface.py` | `ae5e0e480` |
| F8 SC19, SC20 | SC19 is withdrawn, and the probe above confirms `is_static()` separates the equilibrium solve from the steps while a module-level `convolve` keeps `steady · x₀` for the transient. T92 now says its RC, RG and LC cases run and only the RLC case waits. SC20 is rewritten with six columns. It says plainly "not a missing form": a quadrature `second_integral` is MSL today. It gives the cost (one quadrature per history sample per step) and the parity reason (ngspice's integral depends on ngspice's grid), and names the recorded deviation as the alternative, the choice being the user's. The phase-10 row and the "39 of 128" sentence are updated. Honest. Note: the RC, RG and LC cases of T92 are now unblocked work, not yet done | `d381f8bf8` |
| minor `rsw` | the `where` no longer refuses `jsw = 0`, and the cell `sidewall_resistance_only` compares it with ngspice. Note: for zero sidewall current ngspice's `DIOtVcritSW` is `vts·log(vts/0)` = +inf (`diotemp.c` 203), which never limits. The library sets 0, which limits every forward step above 2 vt. The converged answer is equal (no current flows), but the comment "would seed the limit at infinity" names ngspice's behaviour as the thing avoided. `f64::MAX` (no limiting) would follow ngspice. Not blocking | `71e96defb` |
| minor `RELATIVE_TOLERANCE` | kept at 1e-3, with the reason that no core form reads the run's `reltol`. Accepted as stated. It belongs on the list of things a model cannot read (beside design §3.4 rule 7), not hidden | note |

### New findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| R2-1 `mesfet.md` still has wrong units and one undeclared default (T77) | `mu` of `Mesa`, `Hfet1`, `Hfet2` has unit cm^2/(V s), but `hfettemp.c` 80 uses `GCHI0 = CHARGE·W·TMU/L` in SI, so `mu` (0.4, 0.03) is in m^2/(V s). The `UNITS` table of `interface.py` gives `mu: cm^2/(V~s)` for every family, which is right for the MOS `u0` and wrong here. `kmu`, `kvto`, `klambda` are `—`, but `TMU = MU − KMU·ΔT` makes `kmu` m^2/(V s K), `kvto` is V/K, and `klambda` is 1/(V K). Hfet1's `rg` is `Option<f64>` with no default, but ngspice never sets it and reads `rg != 0` (`hfettemp.c` 36, `hfetsetup.c` 295). That is the `gatemod` case: `f64 = 0.0` | per-device units for `mu`, `kmu`, `kvto`, `klambda` (the `DEVICE_UNITS` map already exists); `rg` `f64 = 0.0` with the zero-allocation reason; regenerate | |
| R2-2 commit header over 72 | `71e96defb` "fix(std): spice Diode accepts rsw with no sidewall current as ngspice does" is 74 characters; `check_commit.py` prints `WARN header is 74 chars (>72)` and exits 0. It is pushed and not rewritten | noted only | noted |

### F4 and T68

**1. Is the implementer's claim true?** The claim is that no form of the language gives an analog expression's value at the previous accepted time point, so ngspice's Meyer charge `q_n = q_{n−1} + (v_n − v_{n−1})(c_n + c_{n−1})/2` cannot be written without first-order restarts. **Yes, it is true**, for every form there is:

- **A carrier written in `on settle()` and read by `analog`.** This can hold `c_{n−1}`, `v_{n−1}`, `q_{n−1}`. But §15 (the table of what lands and restarts: "a commit from `on settle()`, read by `analog`": restarts yes) and §15.2 make every step that reads it a jump. A jump restarts the integrator and takes rule 6's first-order test. Written this way, every step would be first order: that is the restart the coordinator excludes.
- **`limit`'s `old`.** Its state is "the last value returned" (§14.7.3, §18 rule 1). It is the last accepted value only on the first iteration of a step (rule 6), then the previous iterate. At convergence it must equal its input (rules 5 and 8), so it cannot carry the previous point into the converged equation.
- **`delay(x, td)`.** It is by time with a constant `td` (§14.6), not by step.
- **`ddt`, `idt`, `laplace_*`, `convolve`.** Their states are the solver's own history, so no previous value is readable. `ddt(c * v)` with `c` an analog expression differentiates the product: `c dv/dt + v dc/dt`, another model. With `c` a carrier, §15.2 rule 3 keeps the product across a jump: the same restart again.
- **A charge function `Q(v)` with `ddt(Q(v))`.** This is the only route without state. It exists only when the capacitances are the derivatives of one charge. The Meyer capacitances of a MOS transistor depend on `vgs` and `vgd` and are not (that is why ngspice keeps `CKTstate1`). In `gate_charging` alone (d, s, b grounded: one variable) a `Q` exists. Because DEVqmeyer's capacitances are linear in `vgs` within its cut-off and depletion regions, the trapezoid in `v` of ngspice equals `Q(v_n) − Q(v_{n−1})` there exactly. So it could serve as a diagnostic of the twin. It is not a form for `Mos1`..`Mos9`, and it would not decide R4.

So ngspice's form needs something the language lacks: the value of an analog expression at the last accepted time point, read without a jump. That makes it a need row (a new SC, or an amendment to `spec-closure`), or else a recorded deviation. The user decides; this verification does not.

**2. What T68's status must honestly be now.** T68 is **open, not done**:

- **Done-when.** The criterion "the gate-charging twin passes `TRAN_VOLTAGE` with the form chosen, and spike.md records which" must be unchecked. The twin passes only because the window starts at 20 ns, and the window removes the points (19-20 ns, `v(g)` 0.41-0.44 V, 1.2-1.8 times the bound) where the chosen form and ngspice's averaged charge disagree.
- **R4 in spike.md.** It must say "not decided". It should give the measured numbers and the two choices: a form for the previous accepted value, or a deviation recorded with `mos1load.c` 778-822. It must not say `c * ddt(v)` was chosen because the twin passes.
- **The window.** It must not stay as the proof. Either:
  - start the comparison after the RC start only (4 ns, derived from the ~4 ns time constant and stated in the matrix and `oracle.md`), so the twin fails today and stands as the evidence for the user; or
  - take the cell out of the passing set and name it as a pending deviation.
- **Tracking.** A need row (for example SC21, "the value of an analog expression at the previous accepted time point, read without a jump"). It should give the refusal and restart evidence above, name T68 (and T69 to T75, whose Meyer charges are the same) as the tasks that need it, and leave T68 open on it.
- **What stays done.** The other four criteria of T68 (the grid, the `///`s, the module opens, the smoke twin) are met and stay checked.

### Per task at `b5e981208`

| Task | Verdict |
| --- | --- |
| T46, T55, T89 | PASS |
| T47 | PASS (F1 closed; `FUNCTION_GRID` pending user confirmation) |
| T48 | PASS (F2 closed) |
| T63 | PASS (F3 closed) |
| T62, T67 | PASS (F6, F7 closed) |
| T77 | FAIL (R2-1: units of `mu`, `kmu`, `kvto`, `klambda`; `rg` default) |
| SC18 fix | PASS (F5 closed) |
| T92 stop | PASS (F8 closed; the RC, RG and LC cases are now runnable work) |
| T68 | FAIL: F4 open. Its gate-charging box must be unchecked, R4 marked undecided, the 20 ns window withdrawn as proof, and a need row written; the choice between a new primitive in `spec-closure` and a recorded deviation is the user's |
| `71e96defb` | 74-character header (R2-2), noted; it is pushed, so it is not rewritten |

## Round 3 (fix commits `4aec74389`, `6b2081759`, head `6b2081759`, 2026-12-11)

**Verdict: PASS for R2-1 and for T68's status as open.** One documentation defect is left: the new `gate_operating_point` cell does not test the Meyer parts (R3-1). T68 stays open on SC21, which is the honest state.

### Runs at `6b2081759` (5G no-swap scope, cores 4-11, ngspice-47 via `PIPERINE_NGSPICE`, one at a time)

| Run | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | 0 warnings, 0 errors |
| `cargo test -p piperine-repository-guards` | 219 passed |
| `cargo test -p piperine-parity --test parity spice::` | 56 passed |
| `cargo test -p piperine-parity --lib` | 66 passed |
| `cargo test -p piperine-language --test std` | 100 passed |

Mutations, each reverted with `git show HEAD:<file> > <file>` (tree clean at the end):

| Change | Result |
| --- | --- |
| `meyer.msl`: `meyer_gate_source_capacitance` above threshold (`vgs` 1 V, `vgst` 0.3 V, the branch this cell reaches) divided by 0.003 instead of 3 (1000 times) | **`gate_operating_point` passes** |
| twin's `devices.msl`: a conductance `gate_source · v(g, s) · 1e9` added beside the `ddt` term | `gate_operating_point / v(g)` fails |

### R2-1 (`mesfet.md`, T77)

Checked against `/var/tmp/ngspice-47-src`:
- `mu` of Mesa, Hfet1 and Hfet2 is now m^2/(V s). That is right: `hfettemp.c` 80 and `hfet2temp.c` 62 compute `GCHI0 = CHARGE·W·TMU/L`, and `mesatemp.c` 67 computes `gchi0 = CHARGE·W/L·tMu`, all in SI.
- The temperature coefficients are now right: `klambda` is 1/(V K), `kmu` m^2/(V s K), `kvto` V/K (`hfettemp.c` 71-73, `hfet2temp.c` 50-53: `TLAMBDA = LAMBDA + KLAMBDA·ΔT`, `TMU = MU − KMU·ΔT`, `TVTO = VTO − KVTO·ΔT`).
- Hfet1's `rg` is `f64 = 0.0` with the zero-allocation reason (`hfettemp.c` 36 reads `rg != 0`).
- `interface.py` carries the per-device units, so a regeneration keeps them.

**CLOSED** (`4aec74389`). T77: PASS.

### T68's status

| Check | At `6b2081759` |
| --- | --- |
| the gate-charging box is unchecked | yes, "open: R4 is not decided; blocked on need SC21, the user's choice between a new primitive and a recorded deviation" |
| R4 reads "not decided" with the measured numbers | yes. spike.md says it was not decided, says the earlier 20 ns start was a fit, and gives the numbers (RC start 4-8 %, gone by about 4 ns; failures at 19-20 ns, `v(g)` 0.41-0.44 V, 1.2-1.8 times `TRAN_VOLTAGE`) and the two options as the user's |
| the 20 ns window is gone | yes. The only deck with the transient is `tests/spice/pending/mosfet_gate_charging/gate_charging.cir`, with `.tran 1n 400n 4n 1n` |
| the twin sits under `tests/spice/pending/`, which no test runs | yes. The directory has no `matrix.toml`, and no test target names `pending` (searched in `tests/parity` and `src`) |
| the matrix records the transient cell as a `reason` | yes, with SC21, the numbers and the pending directory |
| SC21 has all six columns and names T69-T75 | yes: the form, the refusal and restart evidence for each existing form (as in round 2), the numbers, "Meyer gate charges of `Mos1` to `Mos9` (T69 to T75)", first task T68, and "none (a form of the language)" with the recorded deviation as the alternative |
| `oracle.md` states the ~4 ns start | yes. "The oracle's Meyer gate charge" derives the start from the time constant (100 Ohm against the gate capacitance) and says the earlier 20 ns hid the disagreement |

All seven checks pass. T68 is honestly **open on SC21**. The decision stays with the user.

### R3-1: `gate_operating_point` does not test the Meyer parts

The cell compares `v(g)` of a gate held at 1 V through 100 Ohm at the operating point. At DC every capacitance carries no current (`ddt` is 0), so `v(g)` is 1 V whatever `meyer.msl` returns. The 1000-times mutation above passes. The cell fails only on a DC path added to the twin's own wrapper, which is not part of `std::spice::mosfet`. So, judged against the box:

- It is an honest run of box 4: the module elaborates, compiles and solves an operating point against ngspice.
- As the "passing smoke twin" of box 5 it is tautological for the shared parts. The Done note says "the passing smoke twin is the operating-point cell `gate_operating_point`", which gives it more weight than it carries.
- Box 5 can still be met honestly, on the ground already accepted for T47: the module is a set of pure functions with no params and no polarity, so its grid (4556 rows against the C, `FUNCTION_GRID`) is its twin. That grid is sensitive: a 0.025 to 0.0251 change fails 240 rows (round 1).

| Finding | Fix | Closed |
| --- | --- | --- |
| R3-1 the operating-point cell is called the smoke twin but cannot see the Meyer parts | in the Done note of T68 and the cell's `condition`, say that the cell holds box 4 (elaborate, compile, solve an operating point) and that box 5 rests on the grid, as for T47; or remove the cell. No code change | |

### Per task at `6b2081759`

| Task | Verdict |
| --- | --- |
| T77 | PASS (R2-1 closed) |
| T68 | open on SC21, honestly marked: the status checks PASS. R3-1 (documentation) to fix in the Done note. The remaining criterion waits for the user's choice between a new primitive and a recorded deviation |
| T46, T47, T48, T55, T62, T63, T67, T89, SC18 fix, T92 stop | PASS (unchanged since round 2) |
