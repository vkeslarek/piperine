# Phase 2 census (T76, COMPAT-01)

Phase 2 (2a, 2b, 2c) delivers SM-05, SM-16 and SM-18, the tangent rule of `ddx` (T77 to T94) and `last_accepted` (T95 to T106).
The ledger (`crates/piperine-language/tests/support/compat_ledger.tsv`) has no row whose phase is 2, 2a, 2b or 2c: no row of
"Changes to programs accepted today" is delivered by this phase. What the phase delivers is a form that is refused or stubbed
today and runs after (`P0001`, a named `NotDifferentiable`, the L73 and L74 stubs, `%` on `f64`) or a new name (`last_accepted`).
The census reads the tasks T77 to T106 against the tests of the head of phase 1 (`8b81bd3c2`, which holds T75). The method is the
one T75 closes with: for each form a task lowers or stops refusing, grep the pinned text (the `P0001` message, the form name, the
`GAPS.md` L-number) in the tests.

## Tests whose outcome changes, with their row

None has a row.

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

Each is a test that pins "refused by name, not supported yet". Every form below is stated as legal by the spec (Part IV §14.2.3,
Appendix H.2, §22.8); the outcome that changes is the refusal.

| Test | Task | What changes |
| --- | --- | --- |
| `crates/piperine-ir/tests/model/operators.rs::a_form_with_no_rule_is_not_differentiable_by_name` | T78, T80, T82, T83 | Five of its six pins stop holding: `a loop` (T78: `while` and `loop` have a tangent statement), `a local outside a function` (T80: the unit is the statement prefix of the `analog` block, so a local has a place), `an assignment` (T78: an assignment has a tangent statement), `a recursive function` (T82: a recursive tangent function) and, if T83's environment holds a `FunctionRef` callee, `a closure or a call through a function value`. The test is re-pinned to forms that still have no row (T84's "a form with no row is a named error"); each removed assertion is replaced by the value test of its task |
| `crates/piperine-language/tests/elab_analog/operators.rs::a_fn_form_with_no_finite_symbolic_reading_is_p0001_naming_it_inside_a_ddx` | T78, T90 | The five `fn` forms (`while`, `break` in a `for`, a `for` whose bounds do not fold, `if let`, a `let` of a pattern) are `P0001` today (GAPS L74) and differentiate after. The ten `Analog` rows of the refusal ledger with phase 2 are the forms |
| `crates/piperine-language/tests/elab_analog/operators.rs::ddx_against_a_flow_with_no_potential_contribution_differentiates_the_expression` | T86 | Its second half, `ddx(i * i, i)` with `P0001` "reads the value of the flow of a branch with no potential contribution" (L73), becomes `2 i`; the first half stays |
| `crates/piperine-language/tests/elab_structure/structure.rs::the_water_model_places_idt_and_waits_for_the_flow_probe` | T86 | The one refusal left, "a flow probe of a branch without a potential contribution is not supported yet" (L73), is gone; the model elaborates |
| `crates/piperine-language/tests/types_values/values.rs::an_unsupported_form_does_not_hide_an_independent_error` | T92 | `a % 2.0` on two `f64` types: `["E0180", "P0001"]` becomes `["E0180"]` and the second snippet assertion goes |
| `tests/book/language.rs`, the row `let p = 7.5 % 2.0;` of `a_form_not_run_yet_is_stopped_before_the_run_with_p0001_naming_it`, and the Book claim `language~20712686` ("Parsed and checked, and not run yet: an item declared inside a block and % on floats") held by it in `tests/book/inventory.tsv` | T92, T93 | `7.5 % 2.0` runs (the truncated remainder, 1.5) where it was `P0001` "operator `%` is not supported yet". The Book sentence and the test row change, so the Book review gate applies: the Book change ends with the artifacts published and the user's review before merge |

Two guards move with the refusal rows, and are not outcomes of a program:

- `refusal_ledger.tsv` holds ten `Analog` rows with phase 2 (T90 deletes the four `CallInside*` rows it names; T85, T86 and T88
  to T91 empty the others) and `unswept_count.txt` is re-pinned by T107.
- The `Value` row `OperatorRemainder` is in the ledger with phase 6 ("implemented as the trait call of P1.2"), but T92 and T93
  make `%` on `f64` run in phase 2, so the form `ValueForm::OperatorRemainder` (raised by `refusal/syntax.rs`) is no longer
  raised for it in phase 2. The row's phase is wrong for the part `f64` delivers; T92 re-owns it or leaves the row to phase 6 for the
  integer and trait forms, and says which.

## Not a change

No other test of the head was found to change. In particular:

- `ddx_against_the_flow_of_a_branch_with_no_potential_contribution_is_the_literal_zero` stays: the derivative against a flow that is
  no unknown is the literal 0 after T86, as before.
- The `ddx` refusals of Part IV that the not-a-change section of `spec.md` keeps (`ddx` in a body `let`, an operand or a `fn` is
  `E0450`, `types_analog/analog_operators.rs::ddx_outside_analog_or_read_by_a_definition_is_e0450`) stay refused.
- `ddx_against_a_non_probe_is_e0451` stays; `E0459` (T85) and `E0353` for a contribution that reads its own branch flow (T86)
  are new codes with no test of the head that raises them.
- `last_accepted` (T97) is a new item of `std/core.msl`. No test, example, `std` file or Book listing of the head uses the name
  (`grep last_accepted` finds the drafts and the ledger rows only), so no user item is shadowed. The `std` tests that list the core
  items (`std/library.rs`, `std_declarations.rs`) read the files, not a fixed count.
- T98's term kind adds a value to the ABI's term operators. The ABI tests name each operator (`term_operator::CONVOLUTION` is 4)
  and none counts them, so none changes.
- The ngspice parity targets and the twins do not use `%` on `f64`, a loop in a function under `ddx` or a recursive function.

The user is asked to rule on the six tests above before T77 starts: either add a row to "Changes to programs accepted today"
(forms refused by name today that run after, the classes the 1b rows of T75 added), or amend the tasks. The orchestrator's
ruling of phase 1 is the precedent: a refusal by name of a form the spec states as legal is a not-yet-supported stub, and its
change is a row of the "Refused today, legal after" table of its sub-phase, filled when the phase closes (T107).

**Ruling (orchestrator, under the user's delegation, 2026-12-11; the user approved the phase 1 rulings with "Ok, aceito tudo").**
All six changes are accepted. Each is a refusal by name of a form the spec states as legal. Each becomes a row of the
"Refused today, legal after" table of phase 2, added by the task that changes the pin, in the same commit as the re-pin, and
checked at T107. The refusal ledger row `OperatorRemainder` moves from phase 6 to phase 2, because T92 runs `%` on `f64`; T92
changes its phase cell. The Book row and claim `language~20712686` change with T92/T93, and the Book review gate applies at the
feature's merge.

## Refused today, legal after

Each row is a refusal by name of a form the spec states as legal, added by the task that changes the pin, in the same commit as the re-pin (the ruling above); T107 checks the table.

| Change | Required by | Requirement |
| --- | --- | --- |
| `%` of two floats of any width (`P0001` "operator `%` is not supported yet" today) checks as the truncated remainder with the sign of the dividend (§1.5.22), exact in every width (`piperine-numbers` gains `Rem` for `f16` and `f128`): `a % 2.0` in a function body gives `["E0180"]` and no `P0001` (`types_values/values.rs::an_unsupported_form_does_not_hide_an_independent_error`), and `true % false` is `E0180` alone. The refusal ledger row `Value OperatorRemainder` is deleted (it was phase 6; nothing is left for it to cover) and the unswept count goes from 495 to 494 | T92 | SM-16 |
| `7.5 % 2.0` in a reaction runs and gives 1.5 where it was `P0001` "operator `%` is not supported yet": the row `let p = 7.5 % 2.0;` of `tests/book/language.rs` becomes the test `the_remainder_of_two_floats_runs`, Book claim `language~20712686` becomes `language~2c6d293e` and `language~5628120b` becomes `language~5a0caae4` (the sentence says "it" for the one form left); the Book review gate applies | T93 | SM-16 |

## Closing (T107)

The phase is closed against the census above and the ruling at its end. The census named six tests that change; the table below
is what changed, test by test, and the rows each change filled.

### The tests of the census, and what each became

| Test of the census | Task | What it is now |
| --- | --- | --- |
| `crates/piperine-ir/tests/model/operators.rs::a_form_with_no_rule_is_not_differentiable_by_name` | T78, T80, T82, T83, T84 | Re-pinned to the forms that still have no row; each removed pin is held by the value test of its task (`tests/model/tangents.rs`: `sm05_ac1_*`, `eval08_ac1_*`, `a_recursive_function_has_its_closed_form_derivative`, `a_captured_f64_carries_its_tangent`) |
| `crates/piperine-language/tests/elab_analog/operators.rs::a_fn_form_with_no_finite_symbolic_reading_is_p0001_naming_it_inside_a_ddx` | T78, T90 | `..._is_a_call_of_the_differentiator_inside_a_ddx`: the five `fn` forms elaborate and the derivative is a call of the tangent function (GAPS L74 closed); the ledger rows named in the census are deleted |
| `crates/piperine-language/tests/elab_analog/operators.rs::ddx_against_a_flow_with_no_potential_contribution_differentiates_the_expression` | T86 | The second half is the derivative `2 i` (GAPS L73 closed) |
| `crates/piperine-language/tests/elab_structure/structure.rs::the_water_model_places_idt_and_waits_for_the_flow_probe` | T86 | `the_water_model_places_idt_and_reads_the_flow_probe`: the model elaborates |
| `crates/piperine-language/tests/types_values/values.rs::an_unsupported_form_does_not_hide_an_independent_error` | T92 | `["E0180"]` alone; row of "Refused today, legal after" and of `compat_ledger.tsv` |
| `tests/book/language.rs` row `let p = 7.5 % 2.0;`, claim `language~20712686` | T92, T93 | The test `the_remainder_of_two_floats_runs`, claims `language~2c6d293e` and `language~5a0caae4`; the Book review gate applies at the feature's merge |

Tests that changed and the census did not list (each is the same row as a census test, a refusal that became the form's
meaning): `elab_analog/mixed_design.rs::a_flow_probe_of_a_branch_without_a_potential_contribution_is_the_sum_of_its_contributions`
(was `..._is_p0001`, DIG-13 AC 3: the row "the flow of a branch the module gives no potential contribution", T86),
`types_modules/bound_values.rs` (`now()` joins `temperature()` as `E0323`, the stage of an intrinsic read from its `#[stage]` declaration), and the helper
`ObservableLines`, moved to `piperine-language-fixtures` (no outcome changed). No test changed with no row.

### Rows filled

`spec.md` "Refused today, legal after" and `compat_ledger.tsv` gain the two rows of `%` (T92, T93), each with its pinning test;
every other row phase 2 added was filled by its task in the commit of the re-pin (the `legal-after` rows of phase 2a, ledger lines
`2a`). The ledger has no row whose phase is 2c: `last_accepted` is a new name and changes no program of today.

### False premises of the plan (what the tasks assumed against what the code held)

- T81, T83, T87, T88 and T89 were test only: the second-order rule, the tangent through a closure's captures, the reversed flow of
  a potential branch, the `ddx` of a value input and the one write of a record under `ddx` already held once T77 to T80 (and, for
  T83, the elaborator's own inlining of a closure) had landed; each task added its test and no owner code.
- T100 needed no owner code: the owner already gave `None` where no time precedes (T99's term), and T100 is the test of `op`,
  `dc`, `ac`, `noise`, `sens` and the transient's operating point.
- The census expected the ten `Analog` rows of phase 2 to be emptied by T85, T86 and T88 to T91; they were emptied together by
  `c4b19b9d6` (T90, "delete the forms the differentiator took over"), with a row of phase 6, `FnCalledInsideDdxThatForksInto`,
  whose form the same change removed, and one row was added (`FlowContributionMovesAheadOfEffect`, L107, phase `outside`).
- The `Value` row `OperatorRemainder` was deleted by T92 (`4e7dc918f`); the unswept count went 495, 494 (T92), 493 (T91, `1fc568ad6`)
  and 490 (T90), and is pinned at 490.

### Amendments to the specification this phase made

- **§11 rule 1 and `E0353`** (T86 and its fix rounds): the flow of a branch the module gives no potential contribution is the
  sum of every contribution to it, wherever the read stands; `E0353` is only for a cycle (a contribution that depends on the flow
  of its own branch). The statements of each block that add to it are put before the statements that read it.
- **§14.15.3**: a self-read through `last_accepted` is typed `f64` (the result has no direct dependence on `x`; `q` reads itself
  through `last_accepted`, which §14.15.3 allows).
- **SM-18 AC 6** (the sensitivity of `last_accepted(x)` along a transient trajectory) moved to the `gradients` feature with H8;
  AC 7 and AC 8 keep their numbers; T104 is withdrawn.

### GAPS and the refusal ledger

- GAPS L73 (the flow of a branch without a potential contribution) and L74 (a `fn` form with no finite symbolic reading) are
  closed (T86, T90). L107 is new, owner T440: a read in a trace that must follow an add made in a later trace stays refused by
  name (`P0001`, ledger row `Analog FlowContributionMovesAheadOfEffect`, phase `outside`).
- The `Value` row `OperatorRemainder` is deleted; GAPS counts and the refusal counts were recounted from the merged ledger
  (512 rows: Analog 60, Structure 42; unswept count 490).
- **The phase 2 rows are empty.** The last one, `Analog FormWithNoDerivativeRule`, was classified by what can reach the raise in
  `elaboration/analog/partial.rs` (every `NotDifferentiable` the differentiator can return): a type the rule does not cover
  (`str`, `bool`, an integer, `f16`, a function) is `E0180` from the checker; a `table_model` was the one legal form with no rule,
  and now has one (the slope of the interpolant, then each next derivative, `Expression::TableDerivative`, the runtime's
  `TableModel::derivative`; value test `ddx_through_a_table_is_the_slope_of_the_table`, a cubic exact to its third
  derivative); a block that binds a `let` in the argument of a `ddx` (`P0004` today) is read as its source, as in the argument of
  an event (`inline_lets` of the standalone scope; value test `ddx_through_a_block_that_binds_a_let_reads_the_let_as_its_source`);
  a `loop` that yields a value there needs a local the argument has nowhere to hold, and is `P0001` by the form
  `LocalBindingInsideDdxArgument`, a row of the family `"binds a local" inputs` (phase 6, owner unswept like its peers).
  Nothing else reaches the raise, so it is the elaborator's internal error `P0004`, and the form and its ledger row are deleted.
  The refusal counts hold (512 rows, unswept 490).
