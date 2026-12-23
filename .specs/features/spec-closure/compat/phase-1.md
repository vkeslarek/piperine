# Phase 1 census (T47, COMPAT-01)

Phase 1 (1a and 1b) delivers SM-01 to SM-15. The ledger (`crates/piperine-language/tests/support/compat_ledger.tsv`) has no row
whose phase is 1a or 1b: no row of "Changes to programs accepted today" is delivered by this phase.
The census reads the phase's tasks (T48 to T75) against the tests of `main` at a8239ec85.

## Tests whose outcome changes, with their row

None has a row.

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

| Test | Task | What changes |
| --- | --- | --- |
| `crates/piperine-ir/tests/model/check.rs::a_misplaced_or_duplicated_site_is_named` | T48 (SM-02) | It pins the finding "ac_stim site 0 is used by 2" (three times: a duplicated site, a site under an `if`, a site in a closure). T48 removes that check (`model/check/code.rs`, `site_uses`), so the finding is gone and the assertions on it change. The `if` and closure parts keep their other findings. |

No other test of `main` was found to change: SM-03, SM-07 and SM-11 add behavior (named `let`s for the host, a derivative
through a convolution, a path kept when fused) and the tasks of 1b lower forms that are refused today, with new tests.
The `ac_stim` finding text appears in no other test, ledger or guard (`grep "is used by"`).

The user is asked to rule on the one test above before T48 starts: either add a row to "Changes to programs accepted
today" (the IR check that a result is read by one expression is removed), or amend T48.

## Ruling (orchestrator, before T48)

The IR check removed by T48 (`site_uses`, "ac_stim site 0 is used by 2") is an internal IR invariant. No program that is
accepted or refused today changes. T48's commit adds a not-a-change row for it to
`crates/piperine-language/tests/support/compat_ledger.tsv` and updates
`crates/piperine-ir/tests/model/check.rs::a_misplaced_or_duplicated_site_is_named`: every assertion about a misplaced or
duplicated site stays; only the single-use assertion that SM-02 retires is removed (the new test
`a_result_read_by_two_expressions_has_two_parents` pins the new rule). The table above is therefore resolved.

## Correction (orchestrator, phase 1a verification V-3)

The ruling above removed the whole of `site_uses`. That was wrong: the check counted the distinct expression ids that name
one site, so one node read by many parents never tripped it, and what it refused (two distinct nodes claiming one site)
is still ill-formed, because the transpiler prints one value per site and drops a second node's operands. `Ir::check`
keeps the rule "a site is one expression" (finding: "`<kind>` site N is claimed by K distinct expressions, one is
allowed"). `a_result_read_by_two_expressions_has_two_parents` shares one node between two parents and asserts the whole check is
empty; `a_misplaced_or_duplicated_site_is_named` asserts the duplicated-site finding again. The row in the ledger and the
sentence of `spec.md` say the same. The orchestrator decided this under delegation; COMPAT-01 AC 3 gives the ruling to the
user, who should review it.

# Closing table (T75): what changed against what was listed

The census above named one test of `main` that would change. Read against `a8239ec85` (the census base) and the head of phase 1
(`8b81bd3c2`), the pins of a score of tests of `main` changed and the structural goldens of four designs gained lines. Each is a row of
`compat_ledger.tsv` with its pinning test, and a row of the matching table of `spec.md`, or is a change of test code only.
The orchestrator decided the new rows under delegation (COMPAT-01 AC 3 gives the ruling to the user, who should review them):
each is a form the phase set out to deliver (SM-02, SM-04, SM-07, SM-08, SM-10, SM-11), so no program is changed that the plan
did not say would change.

## Tests of `main` whose outcome changed, against the census

| Test (on `main`) | Task | What changed | Row |
| --- | --- | --- | --- |
| `piperine-ir` `model/check.rs::a_misplaced_or_duplicated_site_is_named` | T48, V-3 | The census named it. After the correction it pins the duplicated-site finding again, in the new wording ("claimed by K distinct expressions") | not-a-change 1a, the site row, now with its test |
| `piperine-analog-solver` `boundary/convolution.rs`, renamed `a_parameter_derivative_through_a_convolution_is_computed_not_refused` | T55 | The refusal naming L102 became the computed sensitivity. Not in the census | legal-after 1a, the sensitivity through a convolution |
| `piperine-language` `elab_analog/convolve.rs`, two tests, now `a_closure_inside_the_input_of_a_convolve_is_one_site` and `an_option_binding_or_a_closure_inside_the_input_or_the_steady_gain_of_a_convolve_is_one_site` | T60 (SM-08) | `P0001` (L103) became one site. Not in the census | legal-after 1b, a closure or an `Option` binding in a `convolve` |
| `piperine-language` `elab_digital/at_arguments.rs::sm15_ac1_argument_holds_let_match_over_discrete_values` | T74 (SM-15) | A `let` of a name or of a tuple in the argument of an `at` was `P0001` ("a `let` in the argument of an event"); it is the expression the name stands for. Found by the round 2 verification | legal-after 1b, a `let` in the argument of an `at` |
| `piperine-language` `elab_structure/generation.rs::sm09_ac2_initial_value_written_generation_reads_both_loop` | T65 (SM-09) | A carrier's initial value in generation that read the loop variable and a param was `P0001` (GAPS L97); it folds per iteration. Found by the round 2 verification | legal-after 1b, the initial value that reads both |
| `piperine-language` `types_analog/analog.rs::potential_probes_are_f64`, `types_modules/buck.rs`, `types_modules/subset.rs` (the row "flow probe read as a value" is gone), `elab_structure/structure.rs::the_water_model_places_idt_and_waits_for_the_flow_probe` | T66 (SM-10) | A flow probe read as a value was `P0001`; it is an `f64`. The water model keeps one refusal, now "a flow probe of a branch without a potential contribution is not supported yet". The refusal row `FlowProbeReadAsValue` left `refusal_ledger.tsv` and `unswept_count.txt` went 496 to 495 | legal-after 1b, a flow probe read as a value |
| `elab_structure/alias.rs::each_refusal_has_its_code_its_span_and_the_names_the_rule_lists`, `elab_values/params.rs::an_environment_function_is_dynamic` and `a_bound_value_that_is_not_constant_is_refused` | T63 (SM-04), re-pinned in `b0dfdbde6` | The checker now judges a bound param value at stage `param`: `now()` or `temperature()` in it is `E0323` from the checker where it was `E0321` from the elaborator, and a port, a signal or a probe in it is `E0321` from the checker. The one program the census row of 5b names (`E0210` to `E0323`) is an initial value, not a bound value. Not in the census | behaves-otherwise 1b, the checker's stage of a bound value |
| `elab_structure/refused_placements.rs`, now `a_value_input_of_a_module_without_a_result_keeps_its_instance`, and two tests of `elab_structure/structure.rs` (`a_selector_through_a_value_input_is_judged_per_placement`, `a_zero_potential_enabled_through_a_value_input_merges_the_nodes`) | T56 (SM-11) | The placement of a module with a value input and no result is an instance (`Top.a`) with its own body; the branch kinds and the merge are the variant of `Gate` its value input selects, no longer of `Top`. The census named "a path kept when fused" as added behavior, not as a changed pin | behaves-otherwise 1b, the instance of a value-input placement |
| `elab_analog/analog.rs::the_device_bodies_equal_the_structural_goldens`, `elab_values/entry_points.rs::device_bodies_match_the_ir_goldens`, and the goldens `fixtures/elab/diode_iv.txt`, `diode_rev.txt`, `diode_series.txt`, `buck.txt` | T51, T52, V-8 | The structural print lists the named `let`s of a body as `observable` lines (four lines for the diodes, one for the buck). The two hand-built golden tests split those lines off and assert them by name. A frozen corpus moved, by the lines added only | not-a-change 1a, the named `let`s listed in the IR |
| `piperine-solver` `transient/failure_rules.rs`, the `pss_options` helper | V-6 | The options struct has a new field, `record_operating_point_variables`. A compile-time change of test code, no outcome | none |
| `piperine-api` `session/main.rs`, `piperine-plan` `circuit/main.rs` and `shape/main.rs`, `refusals.rs` | T53, T56, V-1, T47 | Scope headers and the counts of the guard; no outcome | none |

## What each task changed, against what the plan named

A "premise false" task found the planned change already in the code, and its commit adds a test only.

| Task | Planned file | Files changed | Kind |
| --- | --- | --- | --- |
| T48 | `piperine-ir` `check/code.rs` | `check/code.rs`, `check/expressions.rs`, `check/walk.rs`, `check.rs` | As planned, then corrected by V-3 (`7a8763664`): the rule "a site is one expression" is back |
| T49 | `elaboration/analog/results.rs` | none in `src` | Premise false: one binding per result already; `named_results.rs` pins it |
| T50 | `piperine-ir` `differentiate.rs` | `elaboration/analog/derivatives.rs`, `state.rs`, `value/expressions.rs` | Other files than planned; the transparent limit is read in the elaborator. Corrected by `48733608a` and V-2 (`167a59ecb`) |
| T51, T52 | `model/observables.rs`, `elaboration/analog/observables.rs` | as planned, plus `model.rs`, `body.rs`, `reading.rs`, `build.rs`, `print/body.rs`, `blocks.rs`, `state.rs`, `structure/body.rs` | As planned and more |
| T53 | `session/observables.rs` | plan (`observables.rs`, `plan.rs`, `builder.rs`), transpile `print/analog.rs`, solver `protocol/step.rs`, `sides.rs`, api `probe.rs`, `recorder.rs`, `table.rs`, `session/*` | More than planned; the cut V-1 (`d660f98d9`) moved the writes out of `terms` into their own function |
| T54 | `piperine-cli/src/run.rs` | test only (`commands/run.rs`) | Premise false: the CLI printed a probe by path already |
| T55 | `analog-solver` `device/assembly.rs` | `assembly.rs` | As planned; V-7 (`02112820f`) names the instance a difference is taken at |
| T56, T57 | `structure/hoist.rs`, `plan/fusion/`, `session/instances.rs` | `hoist.rs`, `children.rs`, `body.rs`, `structural.rs`, `compound.rs`, `events.rs`, `elaborator.rs`, `queries.rs`, plan `fusion/`, api `session.rs`, `sweep.rs` | More files than planned |
| T58 | `analog/noise.rs` | `piperine-transpile/src/print/library.rs` | Half false: the lowering was right; the transpiler never reached the `fn` a density calls |
| T59 | `analog/noise_options.rs` | `value/patterns.rs`, `returns.rs`, `expressions.rs`, `state.rs`, `analog/convolutions.rs`, `derivatives.rs` | Other files; `noise_options.rs` is not needed |
| T60 | `analog/convolutions.rs` | `analog/state.rs`, `value/closures.rs`, `expressions.rs`, `patterns.rs` | Other files than planned |
| T61 | `types/analog/convolve.rs` | `types/analog.rs`, `analog/analog.rs`, `analog/convolve.rs` | As planned and more |
| T62 | `structure/params.rs` | none in `src` | Premise false: the bound array already folds; `bound_params.rs` pins it |
| T63 | `types/module/bound_values.rs` | `types/module/module.rs`, `templates.rs` | Other file; adds a check beside the others of a param block. A program the checker accepted is refused by it (see the table above) |
| T64 | `digital/initial_values.rs` | `structure/structural.rs` | Other file: a `match` over params counts as a read of params in the classification of key params |
| T65 | `structure/generation.rs` | `structure/structural.rs` | Other file: the same walk enters the items a generation declares |
| T66 | `types/analog/value_inputs.rs` | `types/analog/analog.rs`, `tables.rs`, `value/state.rs`, `refusal/forms.rs` | Other files |
| T67 | `analog/value_inputs.rs` | none in `src` | Premise false after T66: the lowering reads the flow in the placer's frame |
| T68 | `analog/value_input_partials.rs` | none in `src` | Premise false after T66: `ac` already linearizes the sensed flow |
| T69 | `transpile/print/analog/carriers.rs` | `print/analog/carriers.rs`, `print.rs`, `print/expression.rs` | As planned and more |
| T70 | `msl/parser/statements.rs` | none in `src` | Premise false: the parser took `buf[k] = x` already |
| T71 | `value/assignments.rs` | none in `src` | Premise false: `value/control.rs` places an element already |
| T72 | `analog/expansion.rs` | none in `src` | Premise false after T58, T59 and T60: the input of a `ddt` under an `if` over a `let` lowers as written |
| T73 | `transpile/runtime/option.rs` | none in `src` | Premise false: `runtime::Unwrap` carried the call; `option_unwrap.rs` pins it |
| T74 | `digital/events.rs` | `digital/events.rs`, `value/expressions.rs`, `state.rs` | As planned and more |

## The phase 1a verification fixes

They changed programs the plan did not list, apart from the rows above. Each one is pinned by tests of its own.

| Fix | What it changed | Row or reason |
| --- | --- | --- |
| V-1, `d660f98d9`; V-8, `d033c627c`; `10db586da`; `4e9cafcfe` | The operating-point variables are written by a function of their own at an accepted solution, a `let` is carried only when a host reads it, the check and the printer know the table, and the generated block declares only the sums it uses | not-a-change 1a, the named `let`s listed in the IR: a program no host reads a `let` of compiles as before (`a_let_no_host_reads_costs_its_body_nothing`) |
| V-2, `167a59ecb`, with `48733608a` | `ddx` of a limit result is correct in a noise density, a delay input and a limit over another `let`: `P0004` and `P0001` are gone | legal-after 1a, `ddx` of a limit result |
| V-3, `7a8763664` | "A site is one expression" is back in `Ir::check` | the site row of 1a |
| V-4 and V-6, `377e52d0c`, `b206232b1` | Operating-point variables of every type with `Repr`, in `ac`, `noise` and `pss`; a let that reads an array carrier is `P0001` naming H20 | new behavior of SM-03, with no program of `main` changed |
| V-5, V-9 | Text and `GAPS.md` only | none |
| V-7, `02112820f` | The adjoint names the instance a gain is differenced at | an internal engine name, no program changed |
| V-10, `5f599b1f9`, with `e2c32d8f9` (the orchestrator's ruling on loops) | `ddx` reads a `let` as it was assigned; a loop with a constant trip count is unrolled and one with none is `E0416` | behaves-otherwise 1a, `ddx` of an assigned `let` |

## What the census missed

The census (T47) read the tests of `main` for what the tasks add and saw one test change. It missed that a test which pins "refused
by name, not supported yet" changes when the task lowers the form: five groups above (T55, T60, T66, T56 and T63) are that.
The method for the next census: read each phase task's `What` for the form it lowers or refuses, and grep the pinned text
(`GAPS.md` L-number or the `P0001` message) in the tests.
