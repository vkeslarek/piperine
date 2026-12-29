# Merge point 3 (T115, T117)

## The eighteen `spice-models` fixtures (T115)

The needs of `spice-models` that spec-closure folded in (spec.md, "The needs of `spice-models`"): SM-SC1 to SM-SC17 are
SM-01 to SM-17, and SM-SC21 is SM-18. SC18 is fixed on `main`, SC19 was withdrawn, and SC20 stays in `spice-models`, so there
are eighteen. `spice-models` kept no probe files: each row of its "Needs from spec-closure" (its `tasks.md` on
`feature/spice-models-rest`) states the form a model needs and what `main` answered. Each fixture below writes that form as a
lone `.msl` file in `merge-point/`, as the refinement of 2026-12-10 ran its probes, and judges it against a closed form under
`ToleranceContract`.

**How they ran.** On `sc-3` with T108 to T114 committed. The binary is `piperine`, built from this branch
(`cargo build -p piperine-cli`, target `/var/tmp/piperine-target-closure-p3`). Each command runs from the repository root inside
`systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0`. The CLI prints seven significant digits. Every value below
agrees with its closed form within the contract named, except where the contract is finer than the print: there the row says
which test holds the contract.

`std::spice` on this branch holds only the families' `mod.msl`, `constants.msl` and `temperature.msl`. SC10 and SC11 name the
library's `BehavioralVoltageSource` and `VoltageSource`, which `feature/spice-models-rest` holds and this branch does not, so
their fixtures carry copies of those modules, read from that branch with `git show`.

| SC | SM | Fixture | Command (`piperine run .specs/features/spec-closure/merge-point/<file> …`) | Closed form | Result | Status |
| --- | --- | --- | --- | --- | --- | --- |
| SC1 | SM-01 | `sm01_noise_density.msl` | `--top <T> --analysis noise --output o --from 1e3 --to 1e6 --per-decade 1` for `T` in `HelperBench`, `VtBench`, `KelvinBench`, `MultiplicityBench`, `MatchBench` | `sqrt(4 k 300.15 K · 1 kΩ)` = 4.0713722e-9 V/√Hz at every frequency | 4.071372e-9 at all four frequencies, for all five benches; no `rustc` error, no `P0001` | runs. `NOISE_CLOSED_FORM` (1e-9) is finer than the print: `noise_density::sm01_ac1_psd_noise_calls_fn_reads_let_calls` holds it on the same forms |
| SC2 | SM-02 | `sm02_ddx_through_limit.msl` | `--top Bench --analysis op --print Bench.d.gd --print Bench.d.id` | `gd = is / nvt · exp(0.6 / nvt)` = 4.5899492e-3, `id` = 1.1871869e-4 | 4.589949e-3, 1.187187e-4 | runs (`DC_VOLTAGE`) |
| SC3 | SM-03 | `sm03_operating_point_variable.msl` | `--top B --analysis op --print B.m1.id --print B.m1.gm --print B.m1.gds`; `--top B --analysis dc --sweep vg.dc --from 1.0 --to 2.0 --step 0.5 --print B.m1.id --print B.m1.gm --csv <file>` | `id` = 1.02e-4, `gm` = 2.04e-4, `gds` = 1e-6; along the sweep `id = kp/2 (vg − 0.5)² · 1.02` | 1.020000e-4, 2.040000e-4, 1.000000e-6; sweep 2.55e-5, 1.02e-4, 2.295e-4 (and `gm` 1.02e-4, 2.04e-4, 3.06e-4) in the table and the CSV | runs (`DC_VOLTAGE`) |
| SC4 | SM-04 | `sm04_array_param_reads_param.msl` | `--top Bench --analysis op --print y`; `--top Bench --analysis ac --from 1e4 --to 1e6 --per-decade 1 --print y`; the same at 1e5 with `--param line.r=2000` | DC gain 1; `|1 / (1 + j f / 100 kHz)|` = 0.9950372, 0.7071068, 0.0995037; at `r = 2 kΩ`, 0.4472136 at 100 kHz | 1.000000; 9.950372e-1, 7.071068e-1, 9.950372e-2; 4.472136e-1 | runs **after a fix** (defect 1 below): `P0001` "a param value of a placed module that reads a param" before. `AC_MAGNITUDE` |
| SC5 | SM-05 | `sm05_ddx_through_iteration.msl` | `--top Bench --analysis op --print Bench.d.current --print Bench.d.g` | `i = k √4` = 2e-3, `g = k / (2 √4)` = 2.5e-4 | 2.000000e-3, 2.500000e-4 | runs **after a fix** (defect 2 below): `rustc` refused the generated source before. `DC_VOLTAGE` |
| SC6 | SM-06 | `sm06_length_over_const_generics.msl` | `--top Bench --analysis op --print a` | `1 / (1 + 2 + … + 6)` = 4.7619048e-2 V | 4.761905e-2 | runs (`DC_VOLTAGE`) |
| SC7 | SM-07 | `sm07_sensitivity_through_convolution.msl` | `--top Bench --analysis sens --wrt line.r --print o`; `--top Bench --analysis op --print o` | `d v(o) / d r = −3 rl / (r + rl)²` = −7.5e-4 V/Ω; `v(o)` = 1.5 V | −7.500000e-4; 1.500000 | runs (`SENSITIVITY`, `DC_VOLTAGE`) |
| SC8 | SM-08 | `sm08_closure_and_option_in_convolve.msl` | `--top Bench --analysis op --print o` | `2 · 3 · 1.5` = 9 V | 9.000000 | runs (`DC_VOLTAGE`) |
| SC9 | SM-09 | `sm09_initial_value_by_match.msl` | `--top OnBench --analysis op --print s`; `--top OffBench --analysis op --print s` | on: 0.5 V; off: `1e9 / (1e9 + 1e3)` = 0.999999 V | 5.000000e-1; 9.999990e-1 | runs (`DC_VOLTAGE`) |
| SC10 | SM-10 | `sm10_flow_probe_in_operand.msl` | `--top Bench --analysis op --print y`; `--analysis dc --sweep level.dc --from 0 --to 2 --step 1 --print vin --print y`; `--analysis transient --stop 2e-6 --print-step 0.5e-6 --print vin --print y`; `--analysis ac --from 1e3 --to 1e5 --per-decade 1 --print y` | `y = 2 · vin`: 2 V in `op`; 0, 2, 4 across the sweep; `2 (1 + 1e6 t)` in the transient; AC gain 2, phase 0 | 2.000000; 0, 2, 4; 2, 3, 4, 5, 6 at 0, 0.5, 1, 1.5, 2 µs; 2.000000 at 1, 10 and 100 kHz, phase 0 | refused `E0324` since T522 (the device lists `value: f64`); runs again with T481 (`DC_VOLTAGE`, `TRAN_VOLTAGE`, `AC_MAGNITUDE`, `AC_PHASE`) |
| SC11 | SM-11 | `sm11_source_instance.msl` | `--top Bench --analysis op --print o --print "i(v1)"`; `--analysis dc --sweep v1.dc --from 0 --to 2 --step 1 --print o --print "i(v1)"`; `--analysis tf --input v1 --output o` | `o = dc / 2`, `i(v1) = −dc / 2 kΩ`; transfer 0.5, input impedance 2 kΩ, output impedance 500 Ω | 0.5, −5e-4; sweep 0/0, 0.5/−5e-4, 1/−1e-3; gain 5.000000e-1, 2.000000e3, 5.000000e2 | runs **after a fix** (defect 3 below): with spice-models' `VoltageSource`, `i(v1)` was `E0801` and `tf` was `P0010` before. `DC_VOLTAGE` |
| SC12 | SM-12 | `sm12_array_carrier_and_element_assignment.msl` | `--top Bench --analysis op --print a` | `1 / (1·0 + 2·1 + 3·2 + 4·3)` = 5e-2 V | 5.000000e-2 | runs (`DC_VOLTAGE`) |
| SC13 | SM-13 | `sm13_ddt_under_if_over_body_let.msl` | `--top Bench --analysis ac --from 5e4 --to 5e4 --points 1 --print o`; `--analysis transient --stop 3.183098861837907e-6 --max-step 1e-8 --print-step 3.183098861837907e-6 --print o` | AC gain `1 / √2` = 0.7071068, phase −45°; `1 − e⁻¹` = 0.6321206 at one time constant | 7.071068e-1, −45.0; 6.321200e-1 | runs (`AC_MAGNITUDE`, `TRAN_VOLTAGE`) |
| SC14 | SM-14 | `sm14_unwrap_without_guard.msl` | `--top SomeBench --analysis op --print a`; `--top NoneBench --analysis op --print a` | 2 V; `None` fails with `E0105` naming the instance and the time | 2.000000; `E0105: a model panicked under known control in NoneBench.r1 at t = 0e0 s: called Option::unwrap() on a None value` | runs (`DC_VOLTAGE`) |
| SC15 | SM-15 | `sm15_value_forms_in_at.msl` | `--top Bench --analysis transient --stop 12e-6 --max-step 0.1e-6 --print-step 0.5e-6 --print o` | high on [1, 3), [6, 8), [11, 13) µs | 1 V from 1.5 to 3 µs, from 6.5 to 8 µs and from 11.5 µs on; 0 V elsewhere. A row printed at a corner holds the value before the corner | runs |
| SC16 | SM-16 | `sm16_float_remainder.msl` | `--top Bench --analysis op --print r --print c --print Bench.x.slope --stream remainder`; `--analysis transient --stop 5e-6 --max-step 0.05e-6 --print-step 0.5e-6 --print s` | `7.5 % 2.0` = 1.5 in `analog`, in the `const` and in the reaction; `ddx` = 1; the sawtooth `1e6 (t % 2 µs)` = 0.5, 1.5, 0.5, 1.5 at 0.5, 1.5, 2.5, 3.5 µs | 1.5, 1.5, slope 1.0, record `value=1.5`; 0.5, 1.5, 0.5, 1.5 | runs (`DC_VOLTAGE`, `TRAN_VOLTAGE`) |
| SC17 | SM-17 | `sm17_method_in_param_value_and_const.msl` | `--top Bench --analysis op --print a --print d --print e --print k` | `d = e = 1` exactly, when the folded `const` and the folded param equal the same call made in the run bit for bit (a difference of one ulp prints 1.000444); `k = density(4.0)` = 2.2523198; `a = 1 / k` = 0.4439867 | `d` = `e` = 1.000000; 2.252320; 4.439867e-1 | runs (bit for bit; `DC_VOLTAGE`) |
| SC21 | SM-18 | `sm18_last_accepted.msl` | `--top Bench --analysis op --print o --print s`; `--analysis transient --stop 3e-6 --max-step 1e-8 --print-step 1e-6 --print o --print s` | `s` = 0 in `op` and at the operating point of the transient (`None`), 1 at every time point after it; `o = 1 − exp(−t / 1 µs)` = 0.6321206, 0.8646647, 0.9502129 | `s`: 0, then 1; `o`: 0.6321119, 0.8646621, 0.9502125 | runs (`TRAN_VOLTAGE`). The level 1 Meyer cell itself is `last_accepted::sm18_ac8_mos1_s_meyer_charge_written_q_q` (`cargo test -p piperine-parity --test source_behavior last_accepted`) |

**Out of scope, by the orchestrator's ruling.** SM-18 AC 6, the sensitivity of `last_accepted(x)` along a transient trajectory,
moved to `gradients` (spec.md, SM-18). No fixture needs it: SC21 asks for the value, not its sensitivity.

**SC21 and spice-models' R4.** Fixture SC21 does not depend on R4. T106 found that `last_accepted` does not explain R4. At
ngspice-47's default options, ngspice's own trajectory on `gate_charging` is 1.8 times `TRAN_VOLTAGE` away from the one it
converges to, at 19 ns. The deck `crates/piperine-parity/tests/operators/meyer_charge.cir` tightens the options (`reltol 1e-6`,
`trtol 1`, `tmax 0.1 ns`). Against that reference, both the averaged charge and `c * ddt(v)` pass. spice-models' own
`gate_charging` cell (its T68) needs the same tightened deck options. `last_accepted` alone does not fix it.

### Defects the fixtures found, fixed in this commit

1. **SC4: an inlined placement refused a param value over its placer's params** (GAPS L101). T62 narrowed L101 to a
   placement that keeps its instance. A placement that is inlined (a module with a result: `laplace_nd`, the case `txl` and
   `cpl` need) still needed every param to fold at elaboration (`hoist.rs` through `placement_params`). Any value over a
   param of the placer was `P0001`. Now the hoisted frame defers a param whose value does not fold
   (`ConstFault::UnboundParam`) and reads it in place, as a reach frame does (`hoisted_placement_params` in
   `reach/placement_params.rs`, `frame.deferred_params` in `hoist.rs`). The value stays an expression over the placer's
   params, so `--param line.r=2000` moves the pole. L101 is closed. `capabilities::a_laplace_filter_with_coefficients_over_params_is_its_rc_low_pass`
   replaces the test that held the refusal, as its fixture's header said it would.
2. **SC5: the tangent of a `fn` whose body ends in a `loop` left only by `return`** was refused by `rustc`. The
   differentiator binds the pair of the `loop`'s value and tangent with a `let`. The `loop` has no `break`, so Rust types it
   `!` and cannot infer the `let` read after it ("type annotations needed"). The transpiler now writes the local's type on a
   `let` whose value ends in a `loop` (`StatementPrinter::ends_in_loop`, `print/statement.rs`).
   `loop_exits::the_ddx_through_a_fn_that_ends_in_a_loop_left_by_a_return_compiles_and_is_its_slope` holds it.
3. **SC11: the host could not read the current of a source whose potential contributions are all conditional.**
   spice-models' `VoltageSource` writes `if dc.is_some() && !analysis(Analysis::Transient) { v(p, n) +> .. } else { v(p, n) +> .. }`.
   By §11 rule 2 that is a switch branch, whose private flow is shaped like a potential branch's. `i(v1)` (`probe.rs`) and
   the `input` of a `tf` or `pz` (`session.rs`) looked for a `Potential` branch only, and failed with `E0801` and `P0010`.
   Both now take the potential branch, else the switch branch (`Probe::source_branch`).
   `value_input_instances::a_source_whose_potential_contribution_is_conditional_is_read_and_named_as_the_input_of_a_transfer`
   holds it.

Each change is a row of "Refused today, legal after" (spec.md) and of the compatibility ledger, phase 3.

### Open limits seen on the way (not needs of `spice-models`, rows already owned)

- A body `let` that places a primitive (`last_accepted` among them) has no operating-point variable (GAPS L105, owner
  T310). Fixture SC21 reads `seen` through a node for that reason.

### Gate of T115

`cargo build --workspace --all-targets` with no warning. Then `piperine-language` (every target, `spec_structure` among
them), `piperine-transpile`, `piperine-parity` `source_structure`, `source_behavior`, `source_values` and `parity`,
`piperine-api` `session`, `piperine-cli` `twins`, and every target of `piperine-repository-guards` in one run. Each runs alone
in the 6G scope and passes. The census of `.specs/features/code-clarity/suite-report.md` is re-pinned for the two tests
added (`piperine-api` +1, `piperine-parity` +1). The three tests are rows of `uncited_tests.tsv`.

## The merge point (T117)

**The answer.** The user's own words on `main`'s models, 2026-12-11: "Destravando a spice-models, recomendo deixar os
models que já temos a par do código e ponto. O restante dos models deixa para depois dessa feature toda" (unblocking
spice-models: bring the models we already have level with the code, and that is all; the other models wait until after
this whole feature). No word of the user's own on merging phases 0 to 3 into `main` is on record. The orchestrator ruled on
2026-12-13, under the user's delegation of 2026-12-11 (the queue: spec-closure to the end, the orchestrator decides while the
user is away), after the user's "Desde ontem você não saiu da mesma task!" of 2026-12-13 moved T117 ahead of the phase 2
verification: phases 0 to 3 do **not** go to `main` now; `main` (`origin/main` `f826f3852`, spice-models phases 1 to 8 and
front-end-scaling) is merged **into** the phase 3 head instead, so that phase 4 and later start from `main`'s library. The
ruling's words: "merge main into sc-t117 with a merge commit [...] spec-closure's language/spec rules win on the language;
spice-models' MSL models are only SYNCED to the code as it is now [...] Shared ledgers [...] are reconciled row by row". The
merge of spec-closure into `main` stays at phase 14. This is the task's "no" branch; the Spec artifact is not republished.

**The merge.** Branch `sc-t117`, from `cbac4bdf9` (the phase 2 fix head, which holds T108 to T116), merged with
`origin/main` `f826f3852` (202 commits past their base `c4cb78069`; 614 files). Twenty-two files conflicted:

| File | Resolution |
| --- | --- |
| `piperine-ir` `model/reading.rs` | `main`'s import list (`ReachedItem` now unused: `is_reached` reads `main`'s table of carrier uses), with spec-closure's `LastAcceptedSite` and `Observable` |
| `piperine-ir` `reading/dependencies/sources.rs` (merged clean, did not build) | `main` made `Sources` a shared `Arc<SourceSets>`; spec-closure added `last_accepted` and `ran`. Both fields move into `SourceSets` (`EMPTY`, `is_within`, `extend` hold them; `ran` is within another's when it is absent or within that one's `ran`); `run_with`, `flattened` and `flowing` stay methods of `Sources` and copy the sets only when they change |
| `piperine-ir` `tests/model/dependencies.rs` | both tests and their row types (spec-closure's `ExitRow`, `main`'s `LetChain`); `LetChain`'s params gain `check_label: None` |
| `piperine-language` `elaboration/analog/blocks.rs` | both: spec-closure's flow sums around the blocks and `main`'s `NamedValues` (body `let`s read twice bound once); a `limit` site's name is `main`'s rule (a later site of one name is numbered `vd1`), which also covers spec-closure's unrolled copies |
| `piperine-language` `elaboration/value/expressions.rs` | both: spec-closure's statements after a decided exit and `main`'s pending `let`s of the bound body values |
| `piperine-language-fixtures` `lib.rs` | both module lines |
| `piperine-parity` `src/contract.rs` | both: `main`'s classes (`STATISTICAL`, `FLICKER_BANK`, `FUNCTION_GRID`) and spec-closure's `NOISE_CLOSED_FORM`, which takes `class: ContractClass::Point`; no number moves |
| `piperine-parity` `src/spice/run.rs` (merged clean, did not build) | `main`'s matrix walker names the input of `tf` and `pz` as `input_source`; spec-closure's solver takes `input: TransferInput` (a current source may be the input): `TransferInput::Voltage(..)`, the same source |
| `piperine-plan` `tests/{circuit,shape}/main.rs` | both scope headers and module lines |
| `piperine-transpile` `runtime.rs` | spec-closure's rule (every design gets the whole runtime, one cache key) with `main`'s readers of the table file inline in the root |
| `piperine-transpile` `transpiler.rs` | `main`'s `DerivePlan` field, `PrintedDesign` and the table bytes in the cache key; spec-closure's `Runtime::files()` with no forms (the predicates that chose the runtime are gone) |
| `piperine-transpile` `print/analog.rs`, `print/library.rs` | both: spec-closure's `site_inputs` (delays, convolutions, `last_accepted`) feeds `main`'s chunked block and its `let`s over params alone; a last-accepted output's read moved into `main`'s `written_reads` |
| `piperine-transpile` `print/text.rs` | `main`'s one-walk speller with spec-closure's marks: ` -> ` is `_r`, and any other character a name holds is spelled by its code point (`_u<hex>`) |
| `piperine-transpile` `tests/compile/cache.rs` | `main`'s table bytes in the key, `Runtime::files()` |
| `docs/spec/appendix_c_implementation.md` | spec-closure's row of `let` and value inputs, with `main`'s sentence on the body `let` bound once (FS, MD-94) |
| `.specs/STATE.md` | both took MD-93: `main`'s MD-93 and MD-94 keep their numbers (`ARCHITECTURE.md` cites them); spec-closure's becomes **MD-95**, and design.md and tasks.md now say "MD-95 and following" |
| `GAPS.md`, the census and the worklists | below |

**Where the two met beyond the conflicts.** `main`'s chain of body `let`s (FS-25, `named_values`) met spec-closure's operating-point
variables (SM-03): every body `let` is listed with its value lowered where it stands, so a chain of twenty `let`s, each read
twice by the next, listed 6 291 497 expressions (2^N) and a chain of 2 000 would not finish. Now a body `let` the `analog`
block bound once is listed as the block's local that holds it (`bound_observable`, `observables.rs`; the block keeps the
bound map in `ElaboratorScope::analog.bound_body_lets`): at the accepted solution that local holds the `let`'s value, as an
`analog` `let`'s observable reads its local. The chain is linear again; `a_body_let_read_once_is_bound_once_where_the_block_reads_it` compares the
print without its `observable` lines (the twin has no `let`) and pins the names it lists (k, p, q) and their `Body` scope. `a_cased_name_is_spelled_once`
holds the speller to the chained form spec-closure's marks give (its oracle gains ` -> ` and the code-point fallback, and a
name with ` -> ` joins its list).

The same two features met in the plan of `main`'s large compact model (`scale::the_large_model_runs_every_analysis_and_each_stage_stays_within_its_bound`,
`piperine-parity` `source_execution`): its 343 operating-point variables each lowered every body `let` they read as a tree of
its own, and the dependency walk of the body took about 0.4 s, five times the stage's bound. While a body's variables are
lowered, a body `let` one of them lowered is kept by its declaration and read again as the same expression by the next
(`shared_body_let`, `bound_lets.rs`; `ValueScope::shared_lets`, set only by `observable_value`); a value that needed a
statement or a local of its own is lowered again at each read, as before. The variables read what they read before, the
printed IR is the same text, and the walk, which memoizes a shared expression, takes about 13 ms. That left the plan
stage at 1.85 times its bound: `Ir::check` walked each of the 343 variables with a walk of its own, so an expression they share
was checked once per variable. One walk now serves every variable of a kind (`analog` or of the body, `check/code.rs`
`observables`), the same rule the walk of one block already keeps; the stage measures 0.49 of its bound, `elaborate` 3.7 of its 9.

**The `spice-models` models.** None needed a change. Every model of `std::spice` that `main` brings (the passive, controlled,
source, diode, bipolar, MOSFET level 1 with Meyer, lossless line and switch families, and the scaffolding of the others)
elaborates on spec-closure's language as it is, and every twin of `piperine-parity` `parity` (the `spice` modules among
them) passes against ngspice-47 under `ToleranceContract`, with no number moved. No model was written.

**Ledgers, row by row.**

| Ledger | Base `c4cb78069` | spec-closure | `main` | Merged |
| --- | --- | --- | --- | --- |
| `uncited_tests.tsv` | 511 lines | +188 −2 | +79 −1 (the row it removed, `piperine tests/book each_row_of_the_table_of_what_a_module_becomes_is_run_from_a_listing`, is `main`'s own) | 775 after the first merge, 789 at the head: the union |
| `data/dictionary.txt` | 3 451 | +22 | +36 | 3 507: the union (`compatibility` and `undecided` were already twice on spec-closure's side, `refuses`, `spy` and `summarize` on `main`'s; left as each side had them) |
| `data/glossary.tsv` | 246 | +9 | +31 | 286: the union, no key twice |
| `worklists/duplicate_tests.tsv` | 50 | +1 | +1 | 52: the union |
| `GAPS.md` | | L97, L101, L102, L103 closed; L104, L105, L107, L108, L109, H19, H20 opened | L100 closed (by its T154); V19, V27 to V30 closed; V17, V18, V20 to V25, V31 to V33 opened | spec-closure's §4 and §7, `main`'s §6 and its "13 solver and performance points"; the row of L100 is gone and its index says it was closed by `spice-models` T154; `main`'s rows of L102 and L103 stay closed (spec-closure closed both) |
| `.specs/STATE.md` | MD-92 last | MD-93 (now MD-95) | MD-93, MD-94 | MD-93, MD-94 (`main`'s), MD-95 (spec-closure's) |
| `compat_ledger.tsv`, `refusal_ledger.tsv`, `unswept_count.txt`, `code_owners.tsv` | | spec-closure's | not on `main` | spec-closure's, unchanged: the merge changes no outcome a row names (the site names of a `limit` are the transpiler's, no host reads them; the operating-point variables read what they read before) |
| `suite-report.md` (the census) | | | | the after table and the difference re-pinned to `SuiteCensus::take()` of the merged sources (api, digital-solver, ir, language, parity, plan, repository-guards, transpile rows; totals 83 targets, 4 726 tests, 641 unit tests) |


**The gate of the merge.** With ngspice-47 on `PATH`; `--no-fail-fast`; the targets that failed before the last two fixes
(`piperine-parity`, `piperine-cli`, `piperine-repository-guards`) were run again, whole, on the final tree.

| Stage | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | exit 0, 0 warnings |
| the `--no-run` lines of `examples/buck/README.md` | exit 0, 0 warnings |
| `cargo test -p piperine-language` | 1 659 passed, 0 failed |
| `cargo test -p piperine-ir` | 192 passed, 0 failed |
| `cargo test -p piperine-transpile` | 278 passed, 0 failed |
| `cargo test -p piperine-parity` (every target, the `spice` twins against ngspice-47) | 887 passed, 0 failed |
| `cargo test -p piperine-api` | 371 passed, 0 failed |
| `cargo test -p piperine-cli` | 155 passed, 0 failed |
| `cargo test -p piperine-repository-guards` | 220 passed, 0 failed |
| `cargo test -p piperine --test integrated --test scenarios` | 69 passed, 0 failed |
| `cargo test -p piperine --test book -- --test-threads=4` | 401 passed, 0 failed |

**The second merge: `feature/spec-closure` into the merge point.** `sc-t117` was cut at `cbac4bdf9`. Since then
`feature/spec-closure` has received the loop-break compat row fix (`79b239ffc`), the nested-`ddt` lane (`d1c97a422`), its
census re-pin (`57ae2e073`) and phase 4a (`5466bda1c`, the tip at the merge). The orchestrator ruled that the branch be
merged in after the merge of `main`, with the header `chore: merge spec-closure into the phase 3 merge point`. That merge
had three conflicts:

- `model/reading.rs`: the imports are `main`'s list plus the lane's `WholeDerivative`. `ReachedItem` stays out, as it does
  after the merge of `main`.
- `uncited_tests.tsv`: the union. `main`'s rows and the lane's rows of the nested-`ddt` tests are kept, with no row twice.
- `suite-report.md`: the after table and the difference are re-pinned again to the census of the merged sources (analog-solver
  53 unit tests, totals 83 / 4 732 / 649).

`spec.md` and `compat_ledger.tsv` merged clean. The gate below covers the targets the orchestrator named, plus
`piperine-ir` (the file that conflicted) and `piperine-language` (phase 4a changes `std`):

| Stage | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | exit 0, 0 warnings |
| `cargo test -p piperine-analog-solver` | 132 passed, 0 failed |
| `cargo test -p piperine-parity --test source_behavior` (ngspice-47) | 163 passed, 0 failed |
| `cargo test -p piperine-ir` | 192 passed, 0 failed |
| `cargo test -p piperine-repository-guards` | 220 passed, 0 failed |
| `cargo test -p piperine-language` | 1 659 passed, 0 failed |
