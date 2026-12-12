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
| SC10 | SM-10 | `sm10_flow_probe_in_operand.msl` | `--top Bench --analysis op --print y`; `--analysis dc --sweep level.dc --from 0 --to 2 --step 1 --print vin --print y`; `--analysis transient --stop 2e-6 --print-step 0.5e-6 --print vin --print y`; `--analysis ac --from 1e3 --to 1e5 --per-decade 1 --print y` | `y = 2 · vin`: 2 V in `op`; 0, 2, 4 across the sweep; `2 (1 + 1e6 t)` in the transient; AC gain 2, phase 0 | 2.000000; 0, 2, 4; 2, 3, 4, 5, 6 at 0, 0.5, 1, 1.5, 2 µs; 2.000000 at 1, 10 and 100 kHz, phase 0 | runs (`DC_VOLTAGE`, `TRAN_VOLTAGE`, `AC_MAGNITUDE`, `AC_PHASE`) |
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
