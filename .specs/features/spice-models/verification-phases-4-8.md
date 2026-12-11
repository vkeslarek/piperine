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
