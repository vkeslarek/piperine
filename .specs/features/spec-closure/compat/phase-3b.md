# Phase 3b census (T510, COMPAT-01)

Phase 3b delivers two rows of "Changes to programs accepted today" (`crates/piperine-language/tests/support/compat_ledger.tsv`):
a value type in the port list of a module with no result (CALL-06, `E0324`; the row was phase `7a`) and the placements of the
sources of `std::spice` as written on `main` (SM-19, SM-20; the row was phase `7c`). T510 re-phases both rows to `3b`. The row
`behaves-otherwise 7c` (`InstanceMultiplicity` of a `std::spice` device) is not this phase's and keeps its phase.

The census reads the tests of the base of sub-phase 3b (`eddc21646`, the plan on top of `f2f2b0c63`). The method is the one of the
earlier censuses: scan every tracked `.rs`, `.msl`, `.md`, `.html` and `.tsv` file outside `.specs` for a `module` declaration
whose port list holds a parameter of a value type (`f64`, `u8`, `u32`, `bool`, `str`, `Option<..>`, a tuple) and no `->` result, then
read each hit against the row; and grep every file for a placement of `VoltageSource`, `CurrentSource`, `BehavioralVoltageSource`
and `BehavioralCurrentSource` (`Name { .. }(..)` or `Name(..)`). Modules with a result (`-> T`) take operands and are not a change:
about 140 declarations in `std`, `docs/spec`, the Book and the tests are left alone, as is `module M(a: (Bit, Bit))`
(`msl/errors.rs`, a tuple of carriers) and the const generic of `pom/design.rs`.

The forms a declaration takes (CALL-06 AC 1):

- **param**: the value moves into the block, `module Gate(a: Electrical) { s: f64; }`, and a placement binds it in braces.
- **result**: the test is about an operator, so the module has a result and takes the value as an operand.
- **carrier**: the test is about something the port is (an attribute, a duplicate name) and its type becomes a carrier.
- **left**: the test is about the value input itself; T520/T521 leave it as written and T522 pins it as `E0324`.
- **POM only**: the fixture never reaches the checker (`PomSource`, the parser), the value port is what the test classifies or
  parses, and no check raises `E0324` on it; it is left as written and its outcome does not move. T520 confirms each stays green.

Every row below has its row in the ledger already (the two rows above); no test changes with no row, so COMPAT-01 AC 3 does not
stop the phase.

## Tests whose outcome changes, with their row

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `elab_values/entry_points.rs::a_top_value_input_is_e0811` and the `Top(in en: Bit, p: f64)` snippet of `elab_digital/digital.rs::a_top_with_discrete_ports_gets_one_net_per_port` | CALL-06: a value type in a port list | T522 | The checker refuses the value port first: `["E0811"]` becomes `["E0324"]`. T522 re-pins both and reads whether `E0811` keeps another path (a top is a module with no result, so its value-input arm has none; the row of PI-07 AC 6 is the owner's to word) |
| `types_modules/modules.rs::ports_and_signals_are_nodes_and_gnd_fits_any` (`Top(a: str)`, `P0001`) and `types_modules/subset.rs` row `ROWS` "value input of an unsupported type" (`Top(x: (f64, f64))`, `P0001`) | CALL-06 | T522 | The refusal by name `P0001` becomes `E0324`; the row of `subset.rs` is re-worded to the code |
| `elab_structure/refused_placements.rs::a_value_input_of_a_module_without_a_result_keeps_its_instance` | CALL-06 | T522 | `Amp(x: f64, p)` placed as `Amp(1.0, s)` is `E0324`; the test is about the value input and is left |
| `elab_structure/structure.rs::a_selector_through_a_value_input_is_judged_per_placement`, `both_kinds_enabled_through_a_value_input_bound_to_a_param_are_e0415`, `a_zero_potential_enabled_through_a_value_input_merges_the_nodes` | CALL-06 | T522 | `Gate(a, s: f64)` with a value that selects the branch kind is `E0324`; left. The variants by value (`Gate~s=`) return with the operand of a module with a result (phase 7) |
| `types_modules/structure.rs::a_continuous_argument_read_by_a_callee_definition_is_e0336` and `a_discrete_argument_read_by_a_callee_definition_is_accepted` (`Hold(x: f64, out q)`, `Probe(x: f64, p)`) | CALL-06 | T522 | `E0336` and the accepted `Probe` become `E0324`: a device with an `out` carrier or a contribution cannot have a result. Left; the operand form of these two rules is held by the tests of a module with a result (`results.rs`) |
| `types_modules/results.rs::an_analog_read_of_a_carrier_is_the_value` (`Amp(x: f64, p)`, `c.prev()` as the value) | CALL-06 | T522 | Left: the test is about a stateful carrier read passed as a value input; `E0324` |
| `types_analog/value_inputs.rs` (`HEAD`, `Drive(p, n, value: f64)`), the three tests that place it (SM-10 AC 1) | CALL-06 | T522 | The device form is `E0324`; the operator form (`scaled(2000.0 * i(vin, mid))`) is the test's final form and stays. The device form returns with the sensing closure of T481 (C392) |
| `parity-structure` `flow_inputs.msl` (`BehavioralVoltageSource(p, n, value: f64)`, two placements) and `.specs/features/spec-closure/merge-point/sm10_flow_probe_in_operand.msl` | CALL-06, SM-19 | T521, T522 | The operator form is kept; the device form is left and T522 pins it `E0324`, its numbers come back with T481 (C392) |
| the copies of today's `VoltageSource(p, n, waveform: Option<f64>)` and `BehavioralVoltageSource(p, n, value: f64)` declared in `piperine-api/tests/session/value_input_instances.rs` (`DESIGN`, `SENSED`, `CONDITIONAL_SOURCE`), `piperine-plan/tests/circuit/fusion_names.rs` and `.specs/features/spec-closure/merge-point/sm11_source_instance.msl` | CALL-06, SM-20 | T518, T519 | The copies are replaced by the library's sources (`use std::spice::source::VoltageSource`); the placements become `VoltageSource(a, gnd) { dc: Some(1.0) }` (SM-20 AC 2). The assertions keep what they read; SM-11's fixtures (T56, T57) are re-pinned once |
| `std/spice.rs`, `std/spice_where.rs` and the twins: every placement of the four sources (table below) | SM-19, SM-20 | T518, T519 | The three-connection forms are refused (a third connection) once the sources list two carriers and a template. Rewritten in the same task as the source; no number moves (C394, C397) |
| `crates/piperine-language/std/spice/source/{voltage_source,current_source,behavioral}.msl` and Appendix I (`docs/spec/appendix_i_spice.md`, `spice::skeleton::appendix_i_is_fresh`) | CALL-06, SM-19, SM-20 | T518, T519 | The four declarations change signature; Appendix I is regenerated |

## Declarations: a module with no result that puts a value type in its port list

`std::spice` (4):

| Declaration | Form | Task |
| --- | --- | --- |
| `VoltageSource(p, n, waveform: Option<f64>)` (`voltage_source.msl:13`) | a template param `waveform: W` with `W: Waveform + Fn() -> f64 = no_waveform` | T518 |
| `CurrentSource(p, n, waveform: Option<f64>)` (`current_source.msl:12`) | the same | T518 |
| `BehavioralVoltageSource(p, n, value: f64)` (`behavioral.msl:41`) | `controls: [Electrical; V]` and a param `value: F`, `F: Fn([Electrical; V], BehavioralEnvironment) -> f64` | T519 |
| `BehavioralCurrentSource(p, n, value: f64)` (`behavioral.msl:71`) | the same | T519 |

`crates/piperine-language/tests` (T520 rewrites or leaves; T522 pins the "left" ones):

| Fixture (test) | Form |
| --- | --- |
| `elab_digital/digital.rs:231` (`a_top_with_discrete_ports_gets_one_net_per_port`), `elab_values/entry_points.rs:225` (`a_top_value_input_is_e0811`) | left (T522: `E0324`) |
| `elab_structure/refused_placements.rs:143` `Amp` | left (T522) |
| `elab_structure/structure.rs:430, 452, 466` `Gate(a, s: f64)` | left (T522) |
| `elab_structure/structure.rs:531` `Gate(x: f64)` (`a_childs_own_signal_is_bound_to_own_in_the_authored_child`) | param |
| `types_modules/structure.rs:50, 60` `Hold`, `:82` `Probe` | left (T522) |
| `types_modules/structure.rs:232` `Top({attribute} x: f64)` (`an_attribute_other_than_stage_on_a_port_is_e0904`) | carrier (`x: Electrical`; the attribute is what the test asserts) |
| `types_modules/results.rs:161` `Amp` | left (T522) |
| `types_modules/modules.rs:89` `Top(a: str)`, `types_modules/subset.rs:35` `Top(x: (f64, f64))` | left (T522) |
| `types_modules/alias.rs:14` `Cell(a: f64)` | param |
| `types_analog/value_inputs.rs:9` `Drive(p, n, value: f64)` | left (T522); the operator form is final |
| `types_carriers/handles.rs:119` `Leaf(x: f64)` (`Leaf(clock())`, `E0122` clean) | result (the argument is an operand of an operator; assertion `[]` kept) |
| `types_generics/generic_modules.rs:67` `Idle<S: Nature = Electrical>(x: f64)`, `:111` `Lowpass(input: f64, o)` | param |
| `std/library.rs:645` `M(.., tpd: f64)`, `:1024` `Top(.., x, n, tpd, period)` (`GROUP_SOURCE`) | param |
| `pom/alias.rs:14` `Mos(d: f64, g: f64)`, `:33` `Fifo(x: f64)` | param |
| `pom/classify.rs:523, 551` `M(.., a: f64)` | param |
| `pom/classify.rs:112` `port_kinds`, `:184`, `:621`, `:681`, `:1020` (named arguments `tc:`, `k:`), `pom/reflect.rs:105` (`carrier_nature_through_array_and_flip`), `:252`, `pom/tree.rs:419` (`ports_in_order_with_direction_type_default`), `:858`, `pom/crates.rs:888` (`out o: f64`), `msl/parser.rs:1310` | POM only |
| `pom/tree.rs:531` `L(a: f64, b: f64)` | param |
| `pom/resolve.rs:208, 511` (duplicate names) | carrier (the duplicate name is what the test asserts) |
| `pom/resolve.rs:532, 578, 766, 780` | param |
| `pom/resolve.rs:738` `M(in a: , b: bool)` (`module_with_a_bad_port_still_resolves`) | carrier (`b: Bit`) |

Outside `piperine-language` (T521): `parity/structure/modules.msl:31` `Drive`, `:60` `Sample`, `parity/generation/generated_items.msl:39`
`Load`, `parity/generics/hoisted_out.msl:10` `Hold`, `parity/templates/value_cycle.msl:5` `Cell`, `parity/source_execution/named_values.rs:19` `Drive`,
`parity/capabilities/value_input_result.msl:6` `Source` (bound by `Source(o) { x: Pulse { .. }() }`, or a result if that does not check) and
`api/session/value_input_instances.rs:131` `Placer(p, g: f64)`: **param**. `parity/structure/derivative.msl:180` `OperandDerivative`
(`ddx(x, v(p, gnd))` is about the operand): **result**. `plan/circuit/fusion_names.rs:21` `Scale(.., k: u32)` and
`plan/shape/amended_shape.rs:533` `Step(.., tt, et)`, `ir/model/amendments.rs:1107` `Cmp(.., tt, et)` (the last two are comments
that describe the IR's source): **param**. `docs/pom/mapping.md:178, 189` `Vco`, `docs/pom/reflection.md:818, 1126, 1265`:
**param** (the guide teaches the author's form). `tests/book/modules.rs:350` `Top(c: f64 = 1.0)` (`e0330_one_name_is_declared_once_in_a_module`):
**param**. `tests/book/cheat_sheet.rs:54` and the Book listing `docs/book/content.html:9526` (`M<const N: usize>(a, in clk, out q, x: f64)`, the cheat sheet card): **param**, the listing's comment
"value input" is rewritten with it (R-14); the prose and the Book review stay with phase 11. The cheat sheet is not in T521's text; this
census adds it to T521's files. `docs/spec/part_iii_structure.md:518` `Placer(p, g: f64)` is text, not a program: it is about a placer that takes a value input and is inlined, so T310 (the instance replaces the hoisting) and T313 reword it; T511 leaves it.

## Placements of the four sources (SM-19, SM-20)

About 100 placements in some 80 files (the 114 of `f2f2b0c63` counted the amendment's prose too): the rows below add to 59 + 14 + 12 + 6 + 1 + 2 + 4 + 1 + the prose ones. Those of the library's own sources, and the copies, are:

| Where | Placements | Task |
| --- | --- | --- |
| `crates/piperine-parity/tests/spice/source/waveform/*.msl` (22), `source/independent/*.msl` (7), `source/random/*.msl` (8), `source/statistics/*.msl` (9), `source/stepping/scaled.msl` (4), `line/analytic/*.msl` (2), `line/lossless/*.msl` (6), `pending/mosfet_gate_charging/gate_charging.msl` (1) | 59 of `VoltageSource`/`CurrentSource` | T518 |
| `crates/piperine-parity/tests/spice/source/behavioral/*.msl` (12), `source/stepping/scaled.msl` (2) | 14 of `BehavioralVoltageSource`/`BehavioralCurrentSource`, and the reason text of `source/behavioral/matrix.toml:95` (a prose placement) | T519 |
| `crates/piperine-language/tests/std/spice_where.rs` | 12 `VoltageSource { }(a, gnd, Some(pulse { .. }()))` rows, one per waveform `where` | T518 |
| `crates/piperine-api/tests/session/value_input_instances.rs` | 5 `VoltageSource { dc: Some(1.0) }(.., None)` on a copy, 1 `BehavioralVoltageSource` on a copy (`DESIGN`, `SENSED`, `CONDITIONAL_SOURCE`) | T518, T519 |
| `crates/piperine-plan/tests/circuit/fusion_names.rs` | 1 on a copy | T518 |
| `.specs/features/spec-closure/merge-point/sm11_source_instance.msl` | 2 (a comment and a placement) | T518 |
| `.specs/features/spec-closure/merge-point/sm10_flow_probe_in_operand.msl`, `crates/piperine-parity/tests/structure/flow_inputs.msl` | 4 `BehavioralVoltageSource` on a copy that lists `value: f64` | T521, T522 |
| `docs/spec/part_iii_structure.md:528` | 1, prose (`BehavioralVoltageSource { }(out, gnd, 2000.0 * i(vin, mid))`), replaced by the operator form | T511 |

The twins of the other families (`VoltageControlledVoltageSource` and the like) place no source of the four, and the twins of
`diode`, `mosfet` and `bipolar` write their own `VoltageSource`-free devices (`devices.msl`); `api/session/operating_point_lets.rs`
declares its own two-port `VoltageSource(p, n)`: none of these changes. The Rust fixtures of `piperine-solver` and
`tests/book/listings` use `piperine_device_fixtures::circuit::VoltageSource`, a hand-written ABI device, which is not the module.

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

None found.

## Rows with no test of the base that pins them

- A module with a result that lists a composite operand (T517): no test of the base declares one; `Digital ValueInputPortOfType` is
  the only mention.
- An array of nodes written in place at an array port (T515) and an array port on a module with a result (T516): the refusals
  `Value InsideArray` and `Analog IndexOfValueThatIsNoArray` are pinned by the refusal ledger, not by a program of the tests.
- A type parameter's default that types a param (T513) and a trait constant with no value (T514): no test of the base writes one.

## Not a change

- Every module with a result (`module scaled(x: f64) -> f64`, the operators of `std`, `lowpass`, `Integ`, `Scale`, the `std::spice`
  waveforms) keeps its operands; the check `E0324` reads only a module with no result.
- A param declared in the block (`dc: Option<f64>;`) and a value type on the right of `in`/`out` of a carrier (`Bit<f64>`) are
  carriers or params, not a value port.
- The numbers of every ngspice parity twin: each rewrite of a placement keeps its pinned values.

## Closing the phase (T523): every outcome that changed, with its pinning test

`compat_ledger.tsv` holds one row per row of the four tables of `spec.md` (the guard `the_ledger_has_a_row_per_row_of_the_spec`), so the
changes below fall under the existing rows: the value type in a port list (`refused-after 3b`, pinned by
`types_modules/ports.rs::call06_ac1_module_without_result_value_type_port_e0324`) and the placements of the sources (`refused-after 3b`).
Each test is `crates/piperine-language/tests/<target>/<file>::<test>` unless it says otherwise.

| Test | Outcome | Task |
| --- | --- | --- |
| `elab_digital/digital.rs::a_top_with_discrete_ports_gets_one_net_per_port`, `elab_values/entry_points.rs::a_top_value_input_is_e0811` | `E0811` to `E0324` for a top with no result; `E0811` stays for a top with a result | T522 |
| `types_modules/modules.rs::ports_and_signals_are_nodes_and_gnd_fits_any` | `P0001` to `E0324` | T522 |
| `elab_structure/refused_placements.rs::a_value_input_of_a_module_without_a_result_is_e0324`, `elab_structure/structure.rs::{a_selector_read_through_a_value_input_of_a_device_is_e0324, both_kinds_enabled_through_a_value_input_of_a_device_are_e0324, a_zero_potential_enabled_through_a_value_input_of_a_device_is_e0324}` | renamed; the device that lists a value type is `E0324` | T522 |
| `types_modules/structure.rs::a_continuous_argument_read_by_a_callee_definition_is_e0336` | `["E0336"]` to `["E0324", "E0336"]`: the declaration is refused and the call is still judged | T522 |
| `types_modules/structure.rs::a_discrete_argument_for_a_devices_value_input_is_e0324` | accepted to `E0324`; renamed | T522 |
| `types_analog/value_inputs.rs::a_flow_probe_in_a_value_input_checks` | the device half is `E0324`; the operator half is clean | T522 |
| `types_carriers/handles.rs::a_cycle_of_node_connections_through_any_depth_of_reach_is_hardware`, `a_module_body_is_typed_in_any_order` | census misses: the value is bound as a param; the second message is re-pinned to "the `let` `p` reads its own name (§8.2.16)" | T522 |
| `types_generics/generic_modules.rs::a_param_of_a_type_parameter_is_typed_under_its_bounds` | census miss: `x: Electrical`; assertion unchanged | T522 |
| `types_modules/structure.rs::doc_stands_where_a_doc_comment_attaches` | census miss: `x: Electrical`; assertion unchanged | T522 |
| `types_modules/results.rs::an_analog_read_of_a_carrier_is_the_value` | census miss: `Amp` is an operator with its operand after the carrier; assertion unchanged | T522 |
| `crates/piperine-parity/tests/source_behavior/flow_inputs.rs::sm10_ac1_device_form_that_lists_a_value_type_is_e0324` | the SM-10 device form is `E0324` (its numbers return with T481) | T522 |
| `crates/piperine-api/tests/session/value_input_instances.rs::a_device_that_lists_a_value_type_is_e0324` | the sensed placement is `E0324` | T522 |
| the doctest of `docs/pom/reflection.md` (`pom::guide::reflection`) | T521 left `Resistor { tc: .. }(a, b)`, which has no `param_bindings`; fixed in T522 as `Resistor(a, b) { tc: Some(0.5) }` | T521 (fixed in T522) |

Refusal rows: `Value ConstWithoutValue` is empty (no source raises it) and is deleted with its form; `Value InsideArray` (an array of nodes, T515),
`Constant ConstWithoutValue` (a trait const through a bound), `Digital ValueInputPortOfType` (T517, T522) and `Analog IndexOfValueThatIsNoArray` (T516) are
corrected (the last one keeps its pinned outcome cell, `E0180 (T303)`, which `ref10_ac4` holds) and the others say so in `refusal_ledger.tsv`; `unswept_count.txt` is 486.

One more outcome, from the review of sc-3b:

| Test | Outcome | Task |
| --- | --- | --- |
| `types_modules/ports.rs::an_array_port_of_a_nature_parameter_is_not_e0324` | an array (nested or not) of a type parameter that is no nature, in the list of a placed module with no result, bounded or not: `P0001` to `E0324`; a nature parameter, bare or in an array, stays a carrier port. A bare `x: T` keeps its `P0001` by name (the generic module is judged at its placement) | T522 (fixed in sc-3b-fix) |
