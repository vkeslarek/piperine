# Gradients: verification for 0.6.0

Judged on 2027-01-02 on `b064c8bd1` (release 0.5.1, the same commit as `main`) by an agent that wrote none of the feature. Nothing was
repaired and no tolerance or assertion was touched. Trials ran on the released Linux binary of v0.5.1 and on a wheel built from the same commit;
then the targets that hold most of the named tests were run one by one. One row for each check of `tasks.md`, which are one or two for each criterion.

"Proven" means: the named test exists and was read, asserts the value or the code of the criterion, and calls what only this feature gives, so it
fails without it. Where a row says the test was not run again here, the verdict rests on reading it.

**Result**: 43 of 45 checks proven (8 of them by a test read and not run again here), 0 unproven, 2 partly, 0 missing, 0 overtaken.

## What was tried by hand

- **A BSIM4 amplifier at its operating point**: 130 params against central finite differences at tight solver tolerances. 127 agree to 1e-4 of the larger of the derivative and a small share of the value over the param; two stand on a corner and are `P0010` (`dvtp0` at 0, `a2` at 1); one is at 1.2e-4, where the finite difference is its own rounding.
- **Through a switching edge, linear circuit**: a ramp crosses a level, a reaction turns a source on, an RC integrates. -0.088437 V/V, closed form -0.08844; through a second RC -0.097451, closed form -0.09745. Plain finite differences at the default tolerances are 5 to 20 % off here, by the noise of the run; the gradients are the right ones.
- **Through a switching edge of a BSIM4 inverter**: 0.080191 against 0.080190 by finite differences at `reltol = 1e-6`. At the default tolerance see fault 2.
- A continued transient keeps its sensitivities (-7.32630e-5, closed form -7.32626e-5). A sweep and a Monte Carlo give the gradients of each point. A fast run, a force and a `set` in the run are refused with `gradients`.
- A maximum and an absolute value on their corner are `P0010`, and numbers beside it.

## Faults found, the silent ones first

1. **Silent: `method = "gradient"` says `converged` where the start has no slope.** See `sweeps-montecarlo-optimization/verification-060.md`, fault 1.
2. **`E0808` for an ordinary crossing.** A BSIM4 inverter whose falling output crosses a level at about 5e8 V/s: of 13 levels from 0.3 to 1.5 V, 3 lose every derivative after the edge, at the default step, at 0.1 ns and at 20 ps, each time at other levels; with no load capacitor as well. The derivative of the edge's own time is given and right. With `reltol = 1e-6` the same run gives the right number. The same bench with `Mos1`, or with an RC, loses none. Loud, but the message sends the reader to look for an event that appears or disappears, and none does.
3. **An `Option<f64>` param has no gradient, also when it is given.** `E0809: it is no f64`. In BSIM4 that is 161 params, `vth0`, `toxe` and `u0` among them, the ones a designer asks for first. Within the letter of §23.3 rule 6. `delvto` and `mulu0` are the way round.
4. **The cost of many params grows fast.** The build of the amplifier takes 0.5 GB for 1 to 12 params, 0.9 GB for 30, 1.9 GB for 60, 3.6 GB for 75, and was killed over 4 GB at 90. The time grows from about 20 s to 105 s on a busy machine. No criterion bounds it.
5. A param named twice in `gradients` prints its column twice, and the CSV has two columns of one name.
6. `piperine info` of a design with a BSIM4 is hard to read: one `where` of some thousand characters sets the width of the whole table, and the column `gradient` comes after it.

## Criterion by criterion

| Check | Criterion | Verdict | Proof |
| --- | --- | --- | --- |
| C1 | the params that reach a contribution, a probe-reading expression or an event time are gradient params, one that reaches only an `after` included (GRD-01, AC 1) | proven | `gradient_reads::a_param_that_reaches_a_contribution_a_probe_or_an_event_has_a_gradient`; named test read, not run again here |
| C2 | a param read by a condition alone is `Selects`, one that ends in non-floats `DiscreteOnly` (GRD-01, AC 2) | proven | `gradient_reads::a_selecting_param_and_a_discrete_only_param_have_none`; named test read, not run again here |
| C3 | one param per reason, in the metadata (GRD-02, AC 3) | proven | `gradients::each_param_says_whether_it_has_a_gradient_and_why_not` |
| C4 | `piperine info` has the column `gradient` (GRD-02, AC 4) | proven | `gradients::info_lists_the_gradient_of_each_param` |
| C5 | an excluded param is `Excluded` and its request `E0809` (GRD-03, AC 5) | proven | `gradients::an_excluded_param_has_no_gradient` |
| C6 | the refusal names the path (GRD-03, AC 6) | proven | `gradients::an_exclusion_that_names_no_param_is_e0801` |
| C7 | `op` and each point of `dc` give one value per signal, field and param (GRD-04, AC 1) | proven | `gradients::each_point_of_a_sweep_has_its_gradients` |
| C8 | one solve per output with 1 and with 8 params (GRD-04, AC 2) | proven | `operating_point_gradients::eight_params_take_one_transposed_solve_for_each_unknown` |
| C9 | -1.875e-4 for `r1` (GRD-05, AC 3) | proven | `gradients::the_ratio_of_a_divider_by_the_chain_rule` |
| C10 | three derivatives under `SENSITIVITY` (GRD-13, operating point AC 4) | proven | `gradients::sens_divider_agrees_with_ngspice` |
| C11 | the chain rule through a derived param, in the adjoint and here (GRD-17, operating point AC 5) | proven | `operating_point_gradients::a_param_read_only_through_a_derived_param_is_not_zero` |
| C12 | every unknown's sensitivity along the run (GRD-06, transient AC 1) | proven | `gradients::an_rc_charge_follows_its_closed_form` |
| C13 | `1/k` for `vth` (GRD-07, transient AC 2 and AC 9) | proven | `gradient_events::the_edge_of_a_ramp_moves_by_one_over_its_slope` |
| C14 | 4.060058497e-4, the error falling by at least 3 at each halving of the step (GRD-07, transient AC 3) | proven | `gradients::a_source_dropped_at_the_crossing_carries_the_saltation` |
| C15 | a carrier written twice at one instant holds the second tangent (GRD-07, transient AC 4) | proven | `gradient_events::two_events_of_one_instant_apply_in_microstep_order` |
| C16 | 1 for `at(d)` and for `after d` (GRD-08, transient AC 5) | proven | `gradient_events::a_timer_and_a_delay_move_by_their_own_derivative` |
| C17 | a sample at a fixed time by its closed form; at the crossing 0 for `R` and 1 for `vth` (GRD-09, transient AC 6) | proven | `gradient_events::a_sample_at_a_moving_instant` |
| C18 | a `bool` and an integer commit hold no tangent; the time they cause moves (GRD-09, transient AC 7) | proven | `tangents::a_commit_that_is_not_real_sets_none` |
| C19 | the reader keeps the tangent of the other reads (GRD-09, transient AC 8) | proven | `definition_tangents::a_logic_carrier_gives_none_to_its_reader_and_a_real_in_an_option_is_refused` |
| C20 | `gradient_swap.msl`'s ordered case and the step that lands on another event (GRD-13, transient AC 10) | proven | `gradient_events::a_run_that_crosses_events_agrees_with_the_finite_difference` |
| C21 | the output at 50 µs against the capacitance (GRD-13, transient AC 11) | proven | `gradients::a_closed_loop_buck_agrees_with_the_finite_difference` |
| C22 | `t` of the previous accepted point (GRD-16, transient AC 12) | proven | `gradients::last_accepted_has_the_sensitivity_of_the_point_before` |
| C23 | the same live state after 1e3 and 1e5 steps (GRD-06, transient AC 13) | proven | `gradients::the_memory_of_a_long_run_is_that_of_a_short_one` |
| C24 | both sides of `sqrt(eps/a) = ttol`; the message names the `cross` and `t*` (GRD-10, no gradient AC 1) | proven | `gradient_events::a_crossing_within_ttol_of_its_extremum_is_e0807` |
| C25 | a peak within 1e-6 of the threshold, one outside, two events that would swap (GRD-10, no gradient AC 2) | partly | `gradient_events::an_event_about_to_appear_or_to_swap_is_e0808`; the three cases of the test hold; an ordinary crossing of a BSIM4 output is also given `E0808` (fault 2) |
| C26 | before anything compiles (GRD-10, no gradient AC 3) | proven | `gradients::a_param_with_no_gradient_is_e0809_with_its_reason` |
| C27 | the other circuit's records are numbers (GRD-10, no gradient AC 4) | proven | `gradients::a_crossing_that_grazes_has_no_derivative_by_what_moves_it` |
| C28 | `P0010` names the instance, in the place of what the reaction writes from what moves (GRD-10, no gradient AC 5; PARA REVISAO, was a refusal of the run) | proven | `tangents::an_irreversible_reaction_is_refused_by_name` |
| C29 | rows, records and event times of 50 µs (GRD-11, AC 1) | proven | `the_buck_with_gradients_prints_the_same_bytes`; named test read, not run again here |
| C30 | the source and the plan are equal with an empty request (GRD-11, AC 2) | proven | `param_partials::no_request_generates_the_source_of_today`; named test read, not run again here |
| C31 | number or diagnostic; a `None` field has none (GRD-12, reading AC 1) | proven | `gradients::an_entry_per_record_field_and_param` |
| C32 | the four columns, a code in place of a value (GRD-12, reading AC 2) | proven | `gradients::the_gradient_table_follows_the_run` |
| C33 | `d(<signal>)/d(<param>)` on the run's own rows (GRD-12, reading AC 3) | proven | `gradients::a_transient_gains_columns_and_no_rows` |
| C34 | each of the seven (GRD-12, reading AC 4) | proven | `gradients::an_analysis_with_no_gradient_is_refused_by_name` |
| C35 | the divider's value and a `NoGradient` with its code (GRD-12, reading AC 5) | proven | `test_the_outcome_holds_numbers_and_no_gradient` |
| C36 | the search moves by the gradients of objectives and constraints inside the boxes (GRD-15, AC 1) | partly | `batch_gradient_search::two_objectives_end_at_their_corner`; holds where the objective has a slope at the start; with none the search ends there as `converged` (fault 1) |
| C37 | `r = 1e4`, `c = 1e-9` under `OPTIMUM` (GRD-15, AC 2) | proven | `batch_gradient_search::size_rc_in_at_most_forty_candidates` |
| C38 | no candidate ran (GRD-15, AC 3) | proven | `batch_gradient_search::a_vary_param_with_no_gradient_is_e0809` |
| C39 | `P0010` naming both keys (GRD-15, AC 4) | proven | `batch_gradient_search::a_yield_has_no_gradient` |
| C40 | and ends with the diagnostic (GRD-15, AC 5) | proven | `batch_gradient_search::a_missing_gradient_halves_the_region` |
| C41 | the Comparator's listing (GRD-14, AC 1) | proven | `host::the_gradient_of_an_edge_is_listed_and_runs`; named test read, not run again here |
| C42 | H8, the method and the three codes are gone (GRD-14, AC 2) | proven | `gradients::gaps_lists_no_gradient_row`; named test read, not run again here |
| C43 | §6.1.2 has the rule (GRD-16, documents AC 3) | proven | `gradients::the_abi_says_how_a_last_accepted_term_is_differentiated`; named test read, not run again here |
| C44 | the four stages against the derivative written by hand, and a delayed ramp in `k` and `td` (GRD-06, transient AC 1) | proven | `stage_tangent::each_stage_is_differentiated_as_computed`; named test read, not run again here |
| C45 | three solved, one infeasible, Beale's (GRD-15, AC 1) | proven | `batch::linear_program::tests::five_programs_by_hand` |
