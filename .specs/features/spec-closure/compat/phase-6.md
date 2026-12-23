# Phase 6 census (T231, COMPAT-01)

Phase 6 (6a to 6h) delivers the rows of "Changes to programs accepted today" whose phase cell in
`crates/piperine-language/tests/support/compat_ledger.tsv` is `6b`, `6c`, `6f` (and the `4c;6f;7a` row, whose phase 6 part is
counted here): the removal of `const fn`, `Option::expect` and the order on `bool` and `Option<bool>` and of the types an
expression takes from later uses (`6c`), the structural param read only by a condition or index (`6b`), the literal index past the
end of a commit target (`6b`), and the references to a discrete carrier and `cross` or `at` in an `analog` block (`6f`). The
census reads the tasks of 6a to 6h against the tests of the head of the phase 5 integration (`79cc51156`, the base of sub-phase 6a).
The method is the one of the earlier censuses: for each form a row changes, grep the tests of every crate, the root `tests/` (the
Book and the e2e twins), `examples/`, `docs/book` and the `.msl` files of `std` for the form (`const fn`, `.expect(`, an order
operator over `bool`, a `None` or `[]` with no type written, a `#[repr]`-less enum with a sparse discriminant, `E0443`, `E0133`,
`E0104` over a literal index, `structural`), and read each hit against the row. The ledger has a row for each below; no test changes
with no row, so COMPAT-01 AC 3 does not stop the phase. The suite itself is not rerun at the base here: the head is the phase 5
integration that is under its merge verification, and each task of phase 6 runs the tests it touches.

## Tests whose outcome changes, with their row

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `elab_values/aggregates.rs` (the `const fn total`, `doubled`, `head`, `pick`, `swap`, `element` cases at 75 to 200), `elab_values/control.rs` (the `const fn` cases at 173 to 252: `gcd`, `fact`, `first_square_over`, `weigh`, `early`, `through_closure`, `pick`, `bad`, `spin`, `down`), `elab_values/number_widths.rs:359` (`const fn` over `f16` and `UInt<100>`) | removed: `const fn` (the keyword) | T253 to T265 | The keyword is dropped from each source (a `fn` is evaluated where its stage admits it); every expected value, code and count stays. Re-written, no assertion weakened |
| `msl/parser.rs:896` (a declaration with `const fn`), `pom/body.rs:481` (`pub const fn f(self, ..)`), `msl/errors.rs` (the `removed` rows at 195) | removed: `const fn` | T253 | The parser tests that pin the form are re-pinned to the refusal by name, with its code and help; the printer test loses the keyword |
| `crates/piperine-language/std/analog.msl` (`conjugate_closed`, `poly_q`, `den_q`, `poly_s`, 364 to 421) | removed: `const fn` | T253 to T265 | The four `const fn` of `std` are written `fn`; they are the leaves of the `convolve` and `laplace` closures, whose results do not move |
| `crates/piperine-language/std/option.msl:68` (`Option::expect`), any caller in `std` | removed: `Option::expect` | T253 to T265 | The method leaves `std`; no test, listing or `.msl` file calls it (the `.expect(` of the Rust tests are Rust's `Result::expect`) |
| `types_values/values.rs:55` (`1.0 < true`) | removed: order on `bool` | T253 to T265 | Refused before and after, with the same code; the message names the missing `PartialOrd` impl. No outcome change |
| `types_values/expected_types.rs:81` (`None` with no type: "cannot infer the type parameter `T`" `E0180`) | removed: `None`, `[]` and float literals typed from later uses | T253 to T265 | Refused before and after; the text of the message is the checker's and moves only if the task rewords it. The cases that rely on a later use to type `None` or `[]` are refused after (none found in the tests of the head) |
| `types_patterns/aggregates.rs:156 to 167` (`a_discriminant_that_does_not_fit_or_repeats_is_e0111`), `types_patterns/compound.rs:86` | removed: sparse or negative discriminants without `#[repr(uN)]` | T253 to T265 | The `#[repr(u8)]` enum of the test is clean before and after; a sparse enum with no `#[repr]` is refused after (none found in the tests of the head) |
| `piperine-api/tests/host/host_actions.rs:216` (`a_timed_set_of_a_structural_param_is_e0803`), `host/carrier_arrays.rs:109` (`Wide.n`), `session/session.rs:506` (the structural switch) | behaves-otherwise: a param read only by a condition or index that chooses which node a probe reads | T247 to T252 | These tests mark a param structural by the elaborator's own rule (a length, a generation bound, a module `where`); none writes a param read only by a chooser of a probe's node, so none moves. The ledger row stays unpinned until 6b writes the test of probe `q3` |
| `elab_values/values.rs:245` and `:488`, `elab_structure/templates.rs:559`, `session/bound_dispatch.rs:139 to 145` (`E0104` for a panic at elaboration) | legal-after: a literal index past the end of a commit target (`E0104` today, probe `c3`) | T247 to T252 | The panics named here are a run-time division or a constant `rem_euclid` by zero; they stay `E0104`. Only `xs[7] <- 7;` over a shorter target becomes legal; no test of the head writes one |
| `elab_structure/handles.rs:90 to 104` (`E0133` at an `if` over handles) | legal-after: a reference to a discrete carrier bound, passed or returned where the type is written | T279 to T289 | The `E0133` of an `if` that chooses between two handles stays (the `if` itself, not the type written); no test passes `Bit<u8>` as a function parameter or bound `let c: Bit<u8> = a;` |
| `types_analog/events.rs:225 to 234` and `:353`, `types_modules/results.rs:228 to 235` (`cross` and `at` outside an event position, `E0443`) | legal-after: a `cross` or an `at` placed in an `analog` block | T279 to T289 | `E0443` is raised today for the placement in `analog` (`results.rs:235`: `["E0443"]`); after, the placement is a placement like any other (Appendix B.2.2 item 3) and the case is accepted or refused by the code of its position. The cases already moved to `E0350` by phase 5 stay. `results.rs:235` is re-pinned in 6f |
| `types_carriers/handles.rs` (a closure over carriers, a model's own `impl Potential<Q>`) | legal-after: a closure that takes carriers and probes them, a param of closure type called in `analog`, a model's own impl (`4c;6f;7a`) | T279 to T289 | The cases that stand as refusals today (`E0133`, `E0131`) are re-pinned when 6f admits them; phase 4 re-pinned the `impl` ones already |

## Recount at the merge of `feature/spec-closure` 2912b9592 into the evaluator lane (after T242)

The four commits the merge brings (`elab_analog/ground.rs`, a `None` second node spelt `(None)` or `{ None }`; `elab_digital/digital.rs`,
the cross tolerance block; the suite report and `uncited_tests.tsv`) write none of the forms above: every row keeps its count.

T242 (`Evaluator::residual`, EVAL-03 AC 4) changes the outcome of tests of this lane that pinned a value substituted outside a
required position. Each is re-pinned exactly, the reason at the assertion:

| Test (or fixture) | What changes | Row |
| --- | --- | --- |
| `elab_values/values.rs` (`a_constant_division_by_zero_is_e0104`, the `rem_euclid` and `div_euclid` by zero of `numeric_rows_..` and `the_surveyed_methods_..`) | `fn f() -> u8 { 7 % 0 }`, `3i16.clamp(2, 1)`, `7u8.rem_euclid(0)`, `7u8.div_euclid(0)` in a function body were `E0104` at elaboration; they elaborate, and panic in the run (`E0105`) only if reached. Each `E0104` case now stands in a `const`, where it stays `E0104` | none: a program refused today becomes legal (see below) |
| `elab_values/values.rs` (`integer_constants_fold`, `folded_casts_..`, `integers_lower_to_typed_ir`, `numeric_rows_..`, `the_surveyed_methods_..`), `elab_values/number_widths.rs` (`-5` of `Int<100>`) | an operator, a cast or a method over constants in a function body is lowered as written (`(400u9 - 1u9)`, `((400u9 as i32) * 2i32)`, `(-256i16)`); the folds are asserted in a `const` the function reads, with the same values | not a change: the run gives the same value |
| `elab_digital/digital.rs` (`Pid`, `Dpwm`), `elab_structure/buck_converter.rs`, `tests/fixtures/elab/buck.txt` | `DUTY_MAX as i32` is the transcription's cast again; `N_PERIOD - 1`, `N_PERIOD - DEAD_COUNTS` and `1000 - 1` are lowered as written | not a change: the run gives the same value |

A program refused today that becomes legal is not one COMPAT-01 AC 3 stops the phase for (it speaks of a program accepted on
`main`), but the "Refused today, legal after" table has no row for it: a panic over constants in a function body, a reaction or
`analog` (`fn f() -> u8 { 7 % 0 }`, `if run_time { 1u8 / 0u8 } else { 2u8 }`; `E0104` today) is a panic in the run, `E0105`, only
if reached (EVAL-03 AC 4). The row is the user's to add; its test is
`evaluation::eval03_ac4_expression_no_required_position_lower_written_not` (`lang-elab-values`).

## Recount after T620, T607 and T716 (lane `sc-6c-rest`)

| Test (or fixture) | What changes | Row |
| --- | --- | --- |
| `types_values/values.rs::name09_ac3_parse_table_parse_hex_table_model_logic` | The text of `parse_table`, `parse_hex`, `logic`, `matches_bits` and `table_model` is held to stage `const` by the `#[stage(const)]` of its parameter in `std` (row 1 of T1, `E0188`), no longer by a check keyed by the function that refused every call. A call of a function that reads no later value (`fn later(x: f64) -> str { "10" }`) is a const expression: it checks clean, and its text is `P0001` at elaboration (`TextThatIsNoIncludeStrOr`, the evaluator holds no `str` value). The test's `later` now reads `now()` and stays `E0188`; its message names row 1 and the chain | none: a program refused today stays refused (the code moves from the check to elaboration for a const call) |
| `std_declarations.rs::include_str_is_a_std_function` | `include_str`'s parameter is written `#[stage(const)]`, as §20 declares it; the outcomes it pins do not move | not a change |
| `elab_values/values.rs::eval01_ac3_a_wide_index_at_run_time_is_read_saturated_by_the_transpiler` | An index of an integer wider than 64 bits at run time is printed through `runtime::IndexPosition` (T716); it was `Unsupported` by name | none: a program refused today becomes legal |
| `types_analog/events.rs::emit_is_typed_in_a_reaction`, `types_values/values.rs::include_str_outside_a_const_is_e0610` | A module-body `let` that binds a `str` (`let s = "a";`, `let a = include_str("data.txt");`) checks clean and binds the text, its reads standing for it; it was the `P0001` "a string literal bound by a `let`" (`StringLiteralBoundByLet`, whose row T607 empties and deletes) | none: a program refused today becomes legal |
| `session/bound_dispatch.rs` (`a_const_path_is_read_by_include_str`, `a_literal_include_str_reads_the_file_anywhere`) | `include_str` with a `const` path, and with a literal path outside a `const` (a param default, a module-body `let`, an analog body, a reaction), reads the file; both were `P0001` at elaboration | none: a program refused today becomes legal |
| `session/bound_dispatch.rs` (`a_str_returned_by_a_function_is_read`) | A `str` a function returns, an `if` chooses or a `const` holds is read by `parse_hex`, `==` and `include_str` (T750); it was `P0001` | none: a program refused today becomes legal |
| `session/bound_dispatch.rs` (`a_parsed_array_is_read_wherever_its_call_stands`), `refusals.rs` | `parse_table` and `parse_hex` in an `analog` or a `digital` body give their arrays (T751, §22.6.4 rule 1); the call was refused and its row is deleted | none: a program refused today becomes legal |

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

None found.

## Rows with no test of the head that pins them

- `Option::expect` (T253 to T265): no test, example, `.msl` fixture or Book listing calls it.
- A `None`, `[]` or float literal typed from a later use, and a sparse or negative discriminant without `#[repr(uN)]`: no test of
  the head writes one that passes today.
- A param read only by a condition or index that chooses a probe's node (probe `q3`), a literal index past the end of a commit
  target (probe `c3`), `let c: Bit<u8> = a;` and `fn pass(c: Bit<u8>) -> Bit<u8>` (probe `l3`): no test writes them.

## Not a change

- Every ngspice parity number, the buck, the twins and every Book listing that is clean today are the same before and after: the
  `const fn` keyword is not written in any twin, example or Book listing (`grep` over `tests/`, `examples/`, `docs/book` and
  `crates/piperine-parity/tests` finds none).
- The `E0104` panics of a `const`, a param default, a `where` and generation stay `E0104`; a panic in a function body, a
  reaction or `analog` is the run's (`E0105`) since T242 (the recount above).
