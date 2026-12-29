# Phase 5 census (T202, COMPAT-01)

Phase 5 (5a to 5c) delivers the rows of "Changes to programs accepted today" whose phase cell in
`crates/piperine-language/tests/support/compat_ledger.tsv` is `5a`, `5b` or `5c`: the two rows of `5b` that place a module or write a
continuous definition (POS-03, POS-04), the `5c` row on the constancy check of `delay` and `convolve`, and the `5b` row on the
code of a diagnostic (`E0122` to the code of the position, `E0443` to `E0350`, `E0210` to `E0323`, `E0440` and `E0185` to `E0180`).
The census reads the tasks T202 to T230 and T579, T581, T583, T589, T590, T592 against the tests of the head of merge 4h
(`997a8a62b`, the base of phase 5). The method is the one of the earlier censuses: for each form a row changes, grep the tests of
every crate, the root `tests/` (the Book and the e2e twins), `examples/` and the `.msl` fixtures for the code or the form (the
codes `E0122`, `E0443`, `E0210`, `E0323`, `E0440`, `E0185`, `E0336`, `E0350`, `E0452`, `E0458`; a `fn` or a closure that reads the
solve or reaches `emit`; a `fn` that places a core module; a definition over `idt`; the `td` of `delay` and the arguments of
`convolve`), and read each hit against the row and against `amendment/appendix_b_grammar.md` B.2.1 (T1), the table that says
which code the new position raises. Every row below has its row in the ledger already; no test changes with no row, so COMPAT-01
AC 3 does not stop the phase.

## Tests whose outcome changes, with their row

All of these are rows of the behaves-otherwise row "The code of a diagnostic, for a program refused before and after" (`5b`): the
program is refused before and after; only the code (and the class words of the message) changes. The T1 row each takes is the row
of the position the call stands in.

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `elab_values/values.rs::a_const_reading_a_run_value_is_e0188` (the `fn h() { now() }` and `const K = h()` case, `E0122` naming `h` and `solve-reading`) | `E0122` becomes the code of the position | T213, T214 | Position is T1 row 1 (initializer of a `const`): the code is `E0188`; the message names the chain, no class. Re-pinned. The `temperature()` case (`E0188`, a pure function) stays |
| `types_values/values.rs::a_named_solve_reading_fn_in_a_const_is_e0122` | the same row | T213, T214 | `const C = clock()` is T1 row 1, `E0188`; `k: f64 = later()` is the param default of row 7, `E0321`. The names of the functions stay in the message, the word `solve-reading` leaves it. Re-pinned |
| `types_values/values.rs::a_named_emitting_fn_where_emit_is_not_allowed_is_e0601` | the same row | T211, T213 | A call of a `fn` that reaches `emit`, in a module-body `let` (row 20) or in a `const` (row 1), is `E0601` (the effect *emits* where the position does not emit), at the call; the word `emitting` leaves the message. Re-pinned |
| `types_carriers/handles.rs::a_solve_reading_call_in_a_const_context_is_e0122` | the same row | T213, T214, T216 | The `const` cases are `E0188` (row 1); `p: f64 = clock()` is a param default, `E0321` (row 7). The test reads the word `solve-reading` and names `clock`/`viaclock`; it is re-pinned to the chain. The `E0336` assertion of its comment (a definition) stays |
| `types_patterns/control.rs::a_closure_called_outside_its_class_is_e0122` (`solve`, `through`) | the same row | T213, T216 | A closure that reads `now()` called in a param default (`r: f64 = { let f = ..; f(1.0) }`), also through `fn tick`, is `E0321` (row 7). The emitting closure called in a module-body `let` is `E0601` (row 20). The three `E0122` pins and the word `emitting` are re-pinned; the `analog` case stays clean |
| `types_patterns/control.rs::a_closure_with_an_excluded_form_in_a_fn_is_e0121` (the `cycle` case, `E0122` on a recursive `fn` that reads `now()`) | the same row | T213, T216 | The recursive solve-reading `fn` called in a param default is `E0321` through the fixed point of its body's stage. Re-pinned. The `E0121` cases of this test stay |
| `types_analog/events.rs::emit_where_it_is_not_allowed_is_e0601` (four `E0122` cases: `q = check(a)`, `let x = check(a)`, `const C = check(true)`, `!require(..)`) | the same row | T211, T213 | The code is `E0601` at the call in each (the effect is tracked through the call); the case `emit(..)` written directly is `E0601` already. Re-pinned |
| `elab_digital/digital.rs::an_event_function_that_emits_or_loops_without_end_is_refused_by_name` (the `noisy(clk)` case) | the same row | T211, T213 | An event `fn` that calls `emit`, called in an event head (row 20), is `E0601`. Re-pinned. The `while` case (`P0001`) stays |
| `types_generics/traits.rs::a_module_impl_function_that_reads_the_solve_is_e0122` | `E0122` retired; §3.1.4 (a function of an `impl` on a module type reads what its call site admits) | T203, T213 | The `E0122` is not raised in the function: the source with no call is clean. The test is re-pinned to the new rule (the function is accepted; the call site raises the code of its position, a probe-in-`const` case is the new input). This is a refused-before, legal-after case of the same row, in the type checker's `§3.1.4` text |
| `types_analog/events.rs::cross_or_at_outside_an_event_position_is_e0443` (five cases: `cross` or `at` in an `analog` block, as a definition `q = cross(v(p))`, as the argument of a `fn`, inside a `fn` body; each `E0443`) | `E0443` is retired; the code of the position | T220, T222 | Every case is refused before and after, but not by `E0443`. The definition `q = cross(..)` is T1 row 12 (`E0336` or the position's own code), the `fn` argument and the `fn` body are rows 20 and 24, and `cross` in an `analog` block is a placement like any other there (B.2.2 item 3), so its `let` is judged by the value it gives. Each case is re-pinned to the code T220 and T222 give, each derived from the row and not from the output |
| `types_analog/events.rs::a_placement_in_a_reaction_is_e0350` (the `cross` and `at` cases, `E0443`) | the same row (probe `cr`) | T222 | `cross` and `at` in a reaction body are `E0350` (row 22), at the placement. Re-pinned; the `Child()` and `ddt` cases are `E0350` already |
| `types_modules/results.rs::an_event_result_outside_an_event_position_is_e0354` (last assertion, `analog for Top { let e = cross(v(p)); }`, `E0443`) | the same row | T220, T222 | The last assertion (`let e = cross(v(p))` in `analog`, `E0443`) moves with the case above to the code of its position (B.2.2 item 3: a placement in `analog` is legal, so the refusal is of the event value in a `let`, the code of the first loop, `E0354`, if T220 keeps it refused). Re-pinned; the first loop (`E0354`) stays |
| `elab_structure/generation.rs` (the `environment` case at 306 to 312: `signal x: Bit<f64> = temperature();`, `E0323`) | an `analysis`-stage read in an initial value: `E0210` becomes `E0323` | T216, T217 | The test names `E0323` already and passes through the elaboration's fallback; after T217 the checker raises `E0323` itself (T1 row 10), so the elaboration branch is not reached. No assertion changes |

## Tests the rows touch with no change of outcome

- `types_analog/events.rs::name11_ac6_applied_event_joins_bool_left_event_outside` (`E0180`) and
  `types_patterns/control.rs::return_outside_a_function_is_e0185` (the `?` case, `E0180`; `E0185` stays for `?` outside a function):
  the two rows of "`E0440` becomes `E0180`" and "`E0185` becomes `E0180`" were applied by T182 and T186 (phase 4); the phase 5
  row keeps them in its text only. No test changes.
- `types_analog/analog.rs` (134 to 145, 283 to 289), `types_analog/analog_operators.rs:83`, `types_analog/convolve.rs:58`,
  `types_modules/model.rs:104`, `types_modules/entry_points.rs:173`, `tests/book/values.rs` (values~4bd60d1d) and
  `tests/book/mixed_design.rs`, `tests/book/digital.rs` (digital~4bd60d1d): a core module (`ddt`, `delay`, `convolve`) or an event
  module placed in a `fn` or a reaction body is `E0350` today and after (the row "A `fn` that places a module" of `5b` is
  refused after by the stage judge; these tests pin the code `E0350`, the same row T1 24 and 22 name). No form of the row
  (`idt(x)` in a `fn`, called in `analog`) appears in any test of the head, so no test moves; the message of the Book
  entries ("`ddt` is a core module and cannot be placed in a `fn` or a closure") is re-read at T223 and moves only if T223's text
  does (the Book prose is phase 11).
- `types_analog/analog.rs:195 to 212` (`b = freq()` in a definition, `E0336`), `elab_analog/operators.rs:205`,
  `types_modules/structure.rs:56 to 66` (a probe passed to a definition's input, `E0324` and `E0336`),
  `types_carriers/carriers.rs:259`, `tests/book/mixed_design.rs:293`, `tests/book/errors.rs:261 to 265`: definitions that read the
  solve are `E0336` today and after (T1 row 12). The row "A continuous definition: `y = idt(1.0) > 0.5 after 1n;`" has no test of the
  head that pins the `idt` form (no test, example or `.msl` fixture writes a definition over `idt`, `ddt` or `delay`).
- `elab_analog/operators.rs::a_delay_without_max_whose_delay_varies_is_e0452` and `elab_analog/convolve.rs`,
  `types_analog/convolve.rs`, `tests/book/core_std.rs` (core-std~54d7bc1d, core-std~8a52b690): the `E0452` and `E0458` are raised
  today for a `td`, a `second_integral`, a `steady` or a `response` that reads `now()`, a probe or a captured `let` that reads a
  probe, and the closures that read only params and constants are accepted. After T226 and T227 the judge reads the content
  stage; every accepted and every refused form of these tests has the same outcome and code (rows 15 and 19 of T1). The row
  "Forms that pass today's constancy check ... without being shown constant" (`5c`) has no test of the head that passes today and
  is refused after; the tests whose messages name "module `M`" and "§14.14.1" move only if T227 rewords them.
- `types_analog/natures.rs` (the `an_impure_resolve_is_e0203_naming_its_class` test, 203 to 222, and the `wrong` list at 186 to 190):
  `E0203` stays; the test reads the words `solve-reading` and `emitting` in the message, the class names of `FunctionClass`, which
  T229 deleted. The test (its name kept, which older proof ledgers cite) is re-pinned at T229 to read the stage (`stage `solve``) and the
  effect (`emits`) from the message, with the same code and the same refused programs; the Part II rule 8 text is phase 6's.
- `tests/book/errors.rs` (errors~cc8e3f8d, E0210 on `= 0`, a type mismatch) and `types_carriers/*.rs`, `types_modules/structure.rs:182`
  (`E0210` for a carrier or a probe read in an initial value): `E0210` stays the code of row 10 for a read of a carrier or a
  probe; only the `analysis`-stage read changes to `E0323` (the `generation.rs` case above).

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

None found.

## Rows with no test of the head that pins them

- A `fn` that places a module in a position the old matrices admitted (`fn acc(x: f64) -> f64 { idt(x) }` called in `analog`):
  every test of the head that places a core module in a `fn` already pins `E0350`; none passes today.
- A continuous definition (`y = idt(1.0) > 0.5 after 1n;`, a definition that reads `gmin()` or `source_scale()`): no test, example,
  `.msl` fixture or Book listing writes one.
- A `delay` or `convolve` form that passes today's constancy check and is not shown constant after (a `td` through a `fn` that
  reads a param only, a `steady` that reads a `fn` of a probe): no test pins one.
- `#[stage]` outside `std` (`E0125`) and `extern "intrinsic"` outside `std` (T206 constraint 10): no test of the head writes
  either outside `std`.

## Not a change

- Every ngspice parity number, the buck, the twins and every Book listing that is clean today are the same before and after: the
  stage judge refuses the same programs and accepts the same programs, with the code of the position.
- The tests of `E0121`, `E0126` and `E0350` for a module placed in a `fn` or a reaction body stay as they are.

## Close (T230): what phase 5 changed against this census

Read against the census above, over the head of the phase 5 integration (`sc-5-int`: lanes 5a, 5c, 5d and 5e and T229 merged
onto `997a8a62b`). Method: `git diff 997a8a62b..HEAD` over `crates/*/tests/` and `tests/` (41 test files modified, none deleted
or renamed, the rest new tests that pin new behaviour), reading each test that existed at the base and changed its expectation
(the `re-pinned` comments and the changed assertions). The four rows of this phase in `compat_ledger.tsv` name their pinning test
now; the guard `every_filled_row_names_a_test_that_exists` holds them.

- **The census held for every row it named.** Each test of the first table still exists under its name and holds the re-pinned
  expectation (`E0122` to the code of the position, `E0443` to `E0350` or the code of the position, the class words out of the
  messages). Two keep the retired code in their name (`a_named_solve_reading_fn_in_a_const_is_e0122`,
  `a_module_impl_function_that_reads_the_solve_is_e0122`), since older proof ledgers cite them.
- **Rows now pinned by a test of the head** (filled in the ledger):
  - a `fn` that places a module (`5b`): `types_analog/positions.rs::pos04_ac2_module_placed_reaction_body_body_fn_method`, `E0350` at
    the placement in a `fn`, a reaction body or a closure (rows 22 and 24);
  - a continuous definition (`5b`): `types_analog/positions.rs::pos03_ac1_definition_anonymous_definition_delay_after_later_than`,
    `E0336` for a definition, an anonymous definition and the delay of its `after` (row 12);
  - the constancy check of `delay` and `convolve` (`5c`): `types_analog/convolve.rs::elab05_ac3_lag_k_v_given_second_integral_convolve`,
    a closure whose own stage is `const` and whose content stage is `continuous` is `E0458` (row 19, by the content stage);
  - the code of a diagnostic (`5b`): `types_values/values.rs::a_named_solve_reading_fn_in_a_const_is_e0122`, `E0188` in a `const`
    and `E0321` in a param default, the chain named.
- **The refusal rows of this phase.** One row of `refusal_ledger.tsv` carried phase `5`, `Analog` `ThatIsNotConstantOrParam`
  (`E0444`, T228); it is deleted (lane 5e), and the `Analog` sum, the row total (481) and the unnamed rows (eighteen) of
  `refusals.rs` follow it. After this change no row of the ledger carries phase 5. `unswept_count.txt` holds 457, the count of the head
  (lane 5e re-pinned it from 458 with the row; `the_unswept_count_only_shrinks` passes on the integration). The rows T229 left live (`AnalysisOf…`, `CorePrimitive`, the wrong-argument-count rows with `E0141`) carry phase 6 and
  are T303's (the orchestrator's ruling of 2026-12-22).

## Tests whose outcome changed with no row of the census (COMPAT-01 AC 3)

These existed at `997a8a62b` and changed their expectation in phase 5, and the census named no row for them. Each is a re-pin of a
diagnostic's code, span or message to the position table (Appendix B.2.1) the task states; none weakens an assertion and none moves
a number of a twin, a golden or a parity target. The closest ledger row is the `5b` `behaves-otherwise` row, "the code of a
diagnostic", for each that is refused before and after; the ones that change outcome are marked. They are listed for the user to
rule on.

| Test | Task | What changes |
| --- | --- | --- |
| `elab_analog/convolve.rs::a_kernel_a_response_or_a_steady_gain_that_varies_is_e0458` | T223, T227 | A probe written in a closure is `E0458` (row 19), no longer `E0450`; the message names the row, not "module `M`" |
| `elab_analog/convolve.rs::a_tolerance_that_is_not_a_constant_or_a_param_is_p0001` | T227 | `P0001` (a refusal by the form written) becomes `E0458` for a tolerance that probes; one constant during the analysis is **accepted** (refused today, legal after) |
| `elab_analog/operators.rs::a_delay_without_max_whose_delay_varies_is_e0452` | T227, lane 5e | A `max` that reads a probe is `E0452` (row 15), no longer `P0001`; a `td` or `max` through a value input is `E0452` at the caller's argument |
| `elab_digital/digital.rs::a_cross_tolerance_that_is_not_constant_is_p0001` | T228 | A tolerance that reads a carrier or a probe is `E0444` (row 17), no longer `P0001`; a block with a local of a constant is **accepted** (refused today, legal after), pinned by the same test: `on cross(v(a) - 0.5, { let t = 1p; t })` elaborates with `1p` as the event's `ttol` |
| `elab_structure/alias.rs::each_refusal_has_its_code_its_span_and_the_names_the_rule_lists`, `types_modules/bound_values.rs::sm04_ac2_bound_param_value_reads_anything_later_than`, `types_modules/results.rs::now_and_analysis_static_are_typed` | T214, T216 | `now()` and `is_static()` read the solve: `E0321` (rows 7 and 8), no longer `E0323`, which is left to an `analysis`-stage read |
| `elab_structure/structure.rs::a_param_value_let_that_reads_a_probe_is_e0321`, `elab_values/params.rs::a_bound_value_that_is_not_constant_is_refused` | T216 | The judge reports at the whole bound value with its chain; `temperature()` is `E0323` |
| `types_modules/modules.rs::a_core_primitive_is_checked_where_it_is_written`, `::an_environment_function_in_a_const_context_is_e0323`, `types_modules/results.rs::a_placement_in_a_const_context_is_e0352` | T216, T217 | The `where` of a param is `E0318` and the `where` of a module `E0304` (row 9), at the whole condition; a probe in a param default is `E0321`, no longer `E0450`; a `source_scale()` `const` is `E0188` |
| `types_carriers/handles.rs::a_probe_of_a_handle_in_a_function_is_not_e0450` | T223 | A probe in a function is `E0133` where it is no handle probe, no longer `E0450` |
| `types_modules/structure.rs::a_continuous_argument_read_by_a_callee_definition_is_e0336`, `tests/book/mixed_design.rs` (`E0336`, `E0316`, `E0442`) | T218, lane 5e | The second `E0336` is at the caller's argument, naming the input and row 12; the Book messages are the judge's |
| `types_analog/natures.rs::an_impure_resolve_is_e0203_naming_its_class` | T229 | Named in the census above: the message reads "reads the solve (stage `solve`)" and "emits" for the class words |
| `std_declarations.rs::include_str_is_a_std_function`, `types_values/values.rs::include_str_outside_a_const_is_e0610`, `tests/book/packages.rs` (`packages~64f2111d`) | T215 | `E0610` is retired: `include_str` stands wherever an expression is (**accepted**, refused today); a path later than `const` is `E0611` |
| `crates/piperine-parity/tests/source_host/implicit.rs::multiplicity_in_a_param_default_is_e0323` (was `…_is_e0321`), `tests/book/modules.rs` (`modules~b26ce4bf`) | 5a fix round | `multiplicity()` in a param default is `E0323` (an `analysis`-stage read, row 7), no longer `E0321`; the test is renamed with its code |
| `tests/book/core_std.rs`, `tests/book/digital.rs`, `tests/book/errors.rs`, `tests/book/values.rs` (the `E0350` and `E0458` listings) | T221, T223, T227 | Same codes; the messages are the judge's, naming the row |
| `elab_structure/generation.rs::sm09_ac2_initial_value_written_generation_reads_both_loop` | T217 | Named in the census above; the snippet is `temperature().unwrap_or(1.0)`, since the bare `Option` was also a type mismatch at the same span |
| `elab_analog/ground.rs::a_none_second_node_in_parentheses_or_a_block_is_the_reference` (new; no test of the base pinned the form) | lane 5e, F2 (`names_none`) | A probe whose second node is written `(None)` or `{ None }`, in place or in a `fn`, was `E0181`; it is now **accepted** (reversed by T928: `E0180`, §3.2.8, `None` bare included; the test is `a_none_second_node_is_refused_however_it_is_spelt`) as the branch to ground (§14.1), the same IR as `v(a, None)` (probe `n0 gnd`; the verification ran `op`: `Top.o` = 3.0 for both) |

The four **accepted** cases (a tolerance or a `max` constant during the analysis, `include_str` outside a `const`, and `None`
in parentheses or a block as a probe's second node) are the "refused today, legal after" direction; Part IV §14.14.2,
§14.6.2, §14.1 and Part VI §20 rule 1 as amended say so.

## Rulings

- **Intended** (the merge-5 verification, probes cn1 and m2, recorded by the orchestrator 2026-12-22): `const F: fn() -> fn() -> f64 = || later;`
  is now `E0188` at `F`; it was clean on the three lane heads. The value of `F` holds `later`, which a call of it yields
  (lane 5a's yields rule), so the initializer of a `const` (row 1) holds a value that reads the solve. It agrees with
  `const F: fn() -> f64 = later`, `E0188` already.
