# Phase 3 census (T108, COMPAT-01)

Phase 3 delivers SM-06 (a length over const generics, T109 to T112) and SM-17 (an `f64` method in a `const` and in a bound param
value, T113 and T114). The ledger (`crates/piperine-language/tests/support/compat_ledger.tsv`) has no row whose phase is 3 before
this phase: no row of "Changes to programs accepted today" is delivered by it. What the phase changes is one form refused by name
today that runs after (a method of `f64` in a `const`, `P0001`), and two forms accepted today that are `E0180` after (a length
that is not checked where the spec says it is). The census reads the tasks T109 to T114 against the tests of the head of phase 2
(`57fc4b8d5`, which holds T107): for each form a task lowers, checks or stops refusing, grep the pinned text (the `P0001` message,
the form name, `.sin()`, the `[f64; N + 1]` lengths) in the tests, and run every target of `piperine-language` over the change.

## Tests whose outcome changes, with their row

None has a row yet; the ruling below gives each of them one.

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

| Test | Task | What changes |
| --- | --- | --- |
| `crates/piperine-language/tests/elab_values/params.rs::a_bound_value_that_is_not_constant_is_refused` | T113, T114 | Its first half pins `P0001` ("a form the evaluator does not fold") for the value bound `r: (2.0).sin()`. A method of `f64` is a form the evaluator folds after: the placement elaborates and the param holds `sin(2.0)`. The second half (`temperature()` is `E0323`) stays |
| `crates/piperine-language/tests/types_generics/generics.rs::array_lengths_and_where_are_deferred_to_the_instantiation` | T111 | It pins that the definition records a `SameLength` obligation for `let wide = [0.0; N + 1]` met by the declared `[f64; N + 1]`. The two lengths are the same expression token for token, so the definition decides it and owes nothing: the assertion becomes "no `SameLength` obligation". The `Constant` and `Where` obligations and the call-site errors stay. No program changes: both forms are accepted before and after |

Two programs change with no test of `main` that pins them (nothing in the tests places a computed-length param with a value of
another length, or returns a length written with other tokens than the declared one; the suites of `piperine-language` pass
over the change except the two tests above):

- a placement that binds `c: [f64; N * (N + 1) / 2]` at `N = 3` with five values: accepted today and not checked against the folded
  length; `E0180` naming both lengths after (T109, T110);
- `[f64; 1 + N]` returned where `[f64; N + 1]` is declared in a generic definition: accepted today, compared by value only at an
  instantiation; `E0180` naming both after (T111).

## Not a change

- `analog/delays.rs:37` (`ClosureOrOptionBindingInsideDelayInput`) and the refusal ledger rows are untouched by T109 to T114.
- `Length::fits` stays the same for a length of another item: a callee's `[f64; N + 1]` met by a caller's `[f64; M + 1]` is compared
  by value at the instantiation (`std::zi_nd` places such a pair), so the token-for-token rule holds only between two lengths of the
  definition being checked.
- The ABI, the IR, the transpiler and the solvers are not touched: the transpile and parity suites are unchanged by the phase.

## Ruling (orchestrator, standing ruling of the spec-closure phases)

Both tests above are accepted, and the three programs are accepted as changes: each is a form the spec states (Part I §1.2.3,
§1.2.4, §1.4.8, Appendix H.2 and SM-17) and the code did not hold. A refusal by name of a form the spec states as legal becomes a row
of "Refused today, legal after", added by the task that changes the pin in the same commit; a form accepted today that the spec
refuses becomes a row of "Accepted today, refused after" the same way:

| Row | Table | Task |
| --- | --- | --- |
| a placement that binds an array param of a computed length with a value of another length (`E0180`) | Accepted today, refused after | T110 |
| two lengths of one generic definition written with other tokens (`E0180`) | Accepted today, refused after | T111 |
| a library function that calls an `f64` method, read by a `const` or a bound param value | Refused today, legal after | T113 |
