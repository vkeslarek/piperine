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
| `types_patterns/aggregates.rs:156 to 167` (`a_discriminant_that_does_not_fit_or_repeats_is_e0111`), `types_patterns/compound.rs:86` | removed: sparse or negative discriminants without `#[repr(uN)]` | T253 to T265 | The `#[repr(u8)]` enum of the test is clean before and after; a sparse enum with no `#[repr]` is refused after. Tests of the head that changed: `types_patterns/aggregates.rs:170` (`enum Op { A, B = 2 }`, clean before and `E0111` after: re-pinned), and `types_generics/traits.rs`, `types_analog/positions.rs` and the parity `enum_tag_width*.msl`, which gained `#[repr(u3)]` |
| `piperine-api/tests/host/host_actions.rs:216` (`a_timed_set_of_a_structural_param_is_e0803`), `host/carrier_arrays.rs:109` (`Wide.n`), `session/session.rs:506` (the structural switch) | behaves-otherwise: a param read only by a condition or index that chooses which node a probe reads | T247 to T252 | These tests mark a param structural by the elaborator's own rule (a length, a generation bound, a module `where`); none writes a param read only by a chooser of a probe's node, so none moves. The ledger row stays unpinned until 6b writes the test of probe `q3` |
| `elab_values/values.rs:245` and `:488`, `elab_structure/templates.rs:559`, `session/bound_dispatch.rs:139 to 145` (`E0104` for a panic at elaboration) | legal-after: a literal index past the end of a commit target (`E0104` today, probe `c3`) | T247 to T252 | The panics named here are a run-time division or a constant `rem_euclid` by zero; they stay `E0104`. Only `xs[7] <- 7;` over a shorter target becomes legal; no test of the head writes one |
| `elab_structure/handles.rs:90 to 104` (`E0133` at an `if` over handles) | legal-after: a reference to a discrete carrier bound, passed or returned where the type is written | T279 to T289 | The `E0133` of an `if` that chooses between two handles stays (the `if` itself, not the type written); no test passes `Bit<u8>` as a function parameter or bound `let c: Bit<u8> = a;` |
| `types_carriers/handles.rs` (`a_handle_returned_stored_or_written_is_e0133`, `a_probe_of_a_handle_in_a_function_is_not_e0450`) | legal-after: a reference returned where the result type names it, or bound by a `let` | T282 | The `E0133` rows for `fn pick(a: Electrical) -> Electrical { a }` and the `let` rows (`let b = a`, `let c = { a }`, an `if`, a `match`) are accepted after; the tuple, array, struct, capture, write and non-reference `return` rows stay. The other test stores the handle in a tuple, where it stored it in a `let` |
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

## The evaluator lane of 6c (T260 to T264, T505, T578, T584, T595, T597)

| Test (or fixture) | What changes | Task |
| --- | --- | --- |
| `elab_values`, `session/bound_dispatch.rs` (a negative shift) | the panic names the shift as the run's does (`a shift by a negative amount: `<<` by Int<8> -1`); the code stays `E0104` / `E0105` | T260 |
| `elab_values/constants.rs` (`an_f64_constant_uses_the_runtime_rounding`) and the runtime `f64::clamp` | `clamp` keeps a NaN value as NaN and a `-0.0` inside its bounds, at elaboration and in the run (H.1 rule 3, H.2 rule 4); the run gave `lo` for a NaN value before | T262 |
| the `Constant` rows of the refusal table | legal-after or behaves-otherwise: each form evaluates, or is `E0180` (a type error), `E0104` (a panic), `E0106` (past a bound), and `P0004` for a form the evaluator has no row for, in the place of `P0001` | T264 |
| `session/bound_dispatch.rs`, `parity/source_values/fixes.rs`, `elab_values/constants.rs` | legal-after: a cast of a value to its own type in a `const`, a const generic impl in a param value inside a generic `fn`, a closure with a unit result in a param value, a sequence row over any function value, a call of a `const` of a function type (`P0001` today) | T505, T578, T584, T595, T597 |

## Recount after T620, T607 and T716 (lane `sc-6c-rest`)

| Test (or fixture) | What changes | Row |
| --- | --- | --- |
| `types_values/values.rs::name09_ac3_parse_table_parse_hex_table_model_logic` | The text of `parse_table`, `parse_hex`, `logic`, `matches_bits` and `table_model` is held to stage `const` by the `#[stage(const)]` of its parameter in `std` (row 1 of T1, `E0188`), no longer by a check keyed by the function that refused every call. A call of a function that reads no later value (`fn later(x: f64) -> str { "10" }`) is a const expression: it checks clean, and its text is the `str` value the evaluator gives it (§1.2.9, T750). The test's `later` now reads `now()` and stays `E0188`; its message names row 1 and the chain | none: a const call that was refused now gives its text |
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
- A `None`, `[]` or float literal typed from a later use, and a sparse or negative discriminant without `#[repr(uN)]`: one test of
  the head wrote a sparse one, `types_patterns/aggregates.rs:170` (`enum Op { A, B = 2 }`), and is re-pinned to `E0111`; three tests
  and the parity `enum_tag_width*.msl` gained `#[repr(u3)]` (`types_generics/traits.rs`, `types_analog/positions.rs`).
- Changed by the checker lane of 6c, each with its reason in the test: a comparison of two function values (T594) is `E0180` where it
  was `P0001`; a block whose literal passes through two `let`s (T700) checks where it was `E0180` (`E0432` in a reaction); a method
  of a range without a bound, a float range included, is `E0161` as it was before T680 (T680 had made the float range `E0187`).
- A param read only by a condition or index that chooses a probe's node (probe `q3`), a literal index past the end of a commit
  target (probe `c3`), `let c: Bit<u8> = a;` and `fn pass(c: Bit<u8>) -> Bit<u8>` (probe `l3`): no test writes them.

## Not a change

- Every ngspice parity number, the buck, the twins and every Book listing that is clean today are the same before and after: the
  `const fn` keyword is not written in any twin, example or Book listing (`grep` over `tests/`, `examples/`, `docs/book` and
  `crates/piperine-parity/tests` finds none).
- The `E0104` panics of a `const`, a param default, a `where` and generation stay `E0104`; a panic in a function body, a
  reaction or `analog` is the run's (`E0105`) since T242 (the recount above).

## Phase 6 compatibility rulings

## T655: rows win over §8.3.10 (2026-12-22, the v6a-check verification)

One fault is said once, by its position. A continuous result read where a row of Appendix B.2.1 refuses a probe (row 1 const
initializer, row 7 param default, row 9 `where`) is that row's fault (`E0188`, `E0321`, the stage chain naming the result), never
`E0354` besides. Measured: with the const-read path of `judge_const_reads` made to panic, no test of the 50 targets of
`piperine-language` reached it, so the path was removed. `E0354` stays for the `Event` result outside an event position only.
`docs/spec/part_iii_structure.md` §8.3.10 and the `E0354` row say so.

## R2-3, R3-2: whether a `max` is given is a choice of structure (2026-12-22, PARA REVISAO for the user)

Ruling of the orchestrator, taken while the user was away and marked for the user's review; it replaces the round 2 ruling, which
placed the `max` of a `delay` at row 4 and so contradicted row 15 and §14.6.2 (a `max` of `temperature()` is legal). One rule:
whether the `max` of a `delay` is given (`Some` or `None`) is a choice of structure and MUST be decidable at elaboration, so a
param read to decide it is structural; the value of a given `max` stays at row 15 (`analysis`). The row 4 entries of Appendix
B.2.1 and `POSITIONS` are reverted; §8.1.2 says the rule in one sentence and row 15 carries a † note on its `max` that points to
it. Round 4 (R4-2, R4-1): one evaluator path for the checker and elaboration. The tag of the `max` (`Some` or `None`) is evaluated
with the params it does not know as unknowns (`evaluation/presence.rs` over the engine's probe,
`elaboration/constants/evaluator/presence.rs`): an unbound param read is an unknown that no condition, operator or pattern reads
as a value; the payload of `Some`, the function `map` applies and an argument of a call are not needed for the tag; a `let` of an
`analog` block is read through its value and its assignments. The checker binds a param the probe needed to its default until
the tag is known, then keeps only the params the tag still needs: these are structural, so `Some(k * 1n)`, `mk(k, w)` and
`pm.map(|x| x * w)` leave `w` non-structural. Elaboration settles the tag with the instance's keys bound. A value input is
followed to each caller's argument (the argument map). Where no binding settles the tag (it reads the run, a value input below
the top of the `max`, or a form the engine does not apply) the checker marks every param the `max` reads. A `max` whose presence no fold settles before the run (`if temperature().is_some()
{ .. } else { None }`) is `E0452` at the `td`, its message saying that whether the `max` is given is not settled before the run;
no new code. The `E0452` row of Part IV names it. Round 5 (R5-1, R5-2): one rule reads an unknown, at the point a value is read
(`ConstEval::fold`, the comparison of parts, a pattern that tests): it is only carried (a payload, an argument, a `let`, a
binder) and any read of it faults naming its param, so `pm == None`, `pm != None` and `pm > None` need `pm`, which is then
structural. A value input read below the top of the `max` (`m.or(None)`, `if m.is_some() { m } else { None }`) stands for its
caller's argument: elaboration settles that argument's tag in the caller's frame and the probe reads the input as an `Option` of
that tag, and the checker reads every caller's argument the same way and marks the caller's params that decide it. Round 6
(R6-1, R6-2): no default is bound. A param is structural when the tag reads it as a value on some path: a condition, a scrutinee,
an arm's test or the left operand of `&&` and `||` that reads an unknown records the param and runs every arm it may take
(`evaluator/open_branches.rs`), the values and locals of the arms joined; a payload records nothing. So `if k { .. } else if j { .. }`,
`k || j` and `b || w > 0.0` mark `j` and `w` (the round 4 note that `w` there is not structural is withdrawn). Elaboration settles
the tag with the instance's params; `E0452` is said only of a tag that reads the run, and a local the body assigns holds what the
flow left in it where it is read (T660, `evaluator/flow_reads.rs`; the `P0001` of GAPS L111 is gone); a `let`
destructured by a pattern is read through the part it binds. Round 7 (R7-1, and the ruling of 2026-12-22): in a `match` the
probe cannot settle, each arm's pattern test and guard are reads that decide (a later arm's `(_, true)` over `j`, the guard
`x > w`, `2 if j`), and an operand beside one the probe does not know is read as well; the parts of a tuple, an array or a
struct are carried, not read, until a pattern or a comparison reads them. A given `max` whose payload the probe knows over
the instance's params is lowered as that constant. A param read by a branch toward the `max` is structural even when every arm
gives the same presence (`if k { Some(w) } else { Some(w * 2.0) }` marks `k`): one rule, with no comparison of tags across
arms; §8.1.2 says so in one sentence.

## R2-1, R2-2: a `max` the check cannot settle is decided per instance

The check refuses a `td` later than `analysis` only where the `max` is `None` in every reading (§14.6.2: with a `max`, `td` MAY be
any expression of stage at most `continuous`). A `max` it cannot settle is folded per instance by elaboration, which says `E0452` at
the `td` where an instance holds `None`, never `P0004`.

**T288 (2026-12-22).** A closure that captures where a written function pointer is wanted is `E0180`, where it was `P0001`
(L85 closed). Re-pinned with no other assertion changed: `types_patterns/control.rs` (the capture cases),
`source_behavior/derivative.rs` (`CapturingFunctionFieldsBench`, four codes).

**T287 (2026-12-22).** A param of type `str` is accepted where it was `P0001` (L93 closed): it is fixed at elaboration, the
metadata lists it `structural`, and a host `set` of it is `E0803`. The `P0001` pins that used a `str` param now use a param of a
function pointer type: `tests/book/welcome.rs`, `tests/book/compiler.rs`, `elab_values/entry_points.rs`, the Book's status
sentence and its inventory row.

**T599 (2026-12-22).** A generic function named as a value was `P0001`; it is instantiated at the function type expected of it
or at the arguments of the first call of the `let` that holds it, and a `let` of one never called is `E0181`.

## Lane sc-6-structure (T266, T506, T507, T267, T276, T277, T294, T659)

- T266: the five named `E0416` reasons are one, "a loop whose body adds structure"; `elab_values/control.rs` is re-pinned to the
  new text. The checker marks a param in a trip count whose loop has a core site structural, as elaboration did.
- T506: `derivative::a_ddx_of_the_break_value_of_a_loop_is_refused_by_name` is replaced by
  `a_ddx_of_the_break_value_of_a_loop_reads_the_replay` (PARA REVISAO: spec.md moves the row from "refused after" to "behaves
  otherwise"). GAPS L109 is closed.
- T267: an arm a `const` condition does not take places no instance and hoists no module; hoisted names keep the number of the
  place the call is written at.
- T276: a param that only chooses the node a probe reads is not structural. It dispatches only where the condition is made of
  literals, params and constants and each arm holds its node alone; any other choice folds as before.
- T277: a stream name stays `E0602`, the code of T1 row 5, where ELAB-03 AC 1 lists it under `E0133` (PARA REVISAO).
- T507: an assignment or a contribution under a `match` arm with a guard runs (it was `P0001`); an arm after a guarded one
  is selected by that guard too.
- ELAB-03 AC 1: an `on` head whose carrier the run chooses is `E0133`.
## Fix round 1 of 6b: the leaves of an `Option` and a tag out of range

Behaves-otherwise: `o.some`, `o.value` of a table are now `o` (`None` or `Some`) and `o.Some.0`; `--param` names are `tag` and
`Some.0`; JSON Lines writes `Some(None)` as `{"Some":null}`. Refused-after: a write of a tag that names no variant, an enum's or
an `Option`'s, is `E0802`. Re-pinned: `piperine-cli/tests/commands/run.rs` (`an_option_cell_prints_none_or_the_value`),
`piperine-api/src/table.rs` (the absent cell), `piperine-python/tests/test_table.py`, `test_csv.py`, `test_dataframes.py`. Both
rows are in the ledger and in spec.md's tables, marked PARA REVISÃO.

## Lane sc-6-write-a (T280 findings F2 and F3, T582, T659)

- T280, refused-after: a call of an `Event` function that places a `cross` or an `at`, read in a reaction body, and a `cross` or an
  `at` that is an operand there (`x || cross(..)`) are `E0350`, where they were accepted; a bad tolerance of a `cross` no reaction
  watches is `E0510`; a `cross` in an `analog` loop with no trip count is `E0416`. Accepted-after: a call of such a function in an
  `analog` block, which was `E0441`.
- T582: a `P0001` for a value the checker gave no value type, or a name of such a type, reads "a type that has no value in the IR".
- T659, accepted-after: a recursion that emits or takes a `str` runs in a reaction, under a `ddx` and at any depth in `analog`,
  where it was `E0126`; one with no end stops the run at the depth limit (`E0105`), where it was `E0126` (PARA REVISAO). Re-pinned:
  `bound_dispatch::a_recursion_that_emits_is_a_residual_function` (renamed from `.._in_analog_is_unrolled_or_e0126`). `E0126`
  stays for a recursion through a handle, a session parameter, a site or a named variadic.
- T851, refused-after: a call through a trait bound that places a `cross` or an `at` in a reaction body is `E0350`, and a reserved
  stream written from `analog` through a method or a bound is `E0603`; both were accepted. Accepted-after: such a call in an
  `analog` block, which was `E0441`; it stays `E0441` in an instance that places none. A recursion that emits through a bound or a
  method alone delivers its records.
- T852, accepted-after: `emit` in a closure of a recursion that emits, which was `E0126`. An emitting closure or function chosen at
  run time, stored or returned in `analog` or in such a recursion was `P0001` (L113) until T923, which runs it where it is called. `E0126` (PARA REVISAO): a recursion given a
  function value that emits, outside an `analog` block.
- T853, accepted-after: a param that holds a closure read as a value, and a param of the type `fn(f64) -> f64`, which was `P0001`.
  Re-pinned to `[fn(f64) -> f64; 2]`, still `P0001`: `tests/book/welcome.rs`, `tests/book/compiler.rs`,
  `elab_values/entry_points.rs`, the Book's status sentence and its inventory row. The `E0803` of a host `set` names "a param of a
  module or a function type".

## Lane sc-6-write-d (T880 to T885, 2026-12-23)

- T880: an `Event` in a tuple, an array or a struct, chosen by an `if` or a `match`, passed as an argument or as `self` was `P0001` or
  `E0441`; it is accepted. An `on` head whose `Event` the run chooses runs, each arm's event guarded by what selects the arm (§13
  rule 8); only a head whose **carrier** the run chooses stays `E0133` (ELAB-03 AC 1). An `Event` found where another type is
  expected is `E0441` at the value in every context, where one passed to a function could be `E0180`.
- T881: a reference bound to a `match` with a guard, to a call whose function returns early or binds a `let`, or to a method's result
  was `P0001`; it is accepted. A node given by a function with more than one name in its body was `P0001`; it folds per call, is probed
  by the arm the run takes, and is `E0133` where it makes structure. In a function, a node chosen by a parameter was `E0133` at the
  definition; it is judged at each call. A `let` of an array of carriers was `P0001`; it names the array, and is `E0133` when the
  run chooses it. `f(a, f(b, c))` of an inlined function read the parameters of the inner call in the outer body; it reads its own.
- T882: a range or an iterator given by a call, held in a field, chosen in the run or assigned was `P0001`; it is accepted. So are `zip`
  of a filtered iterator, `enumerate` of one that is a value, and `for`, `contains`, `is_empty` and the consumers over any of them. A `let`
  of a chain that reads a local assigned after it read the later value; it reads the value at the `let` (§1.4.6). `rev` of an iterator an
  `if` or a `match` gives is `E0180` (H.7 rule 3), and so is `..` where `Range<T>` over an integer type is written, as `1..` already was.
  `is_empty` of a range value without a bound is false (PARA REVISAO: H.6 rule 2 is silent; written in place it stays `P0001`, owner T302).
- T884: `zip` of a filtered sequence was `P0001` before T882, which searched for each element from the start; each side is walked once,
  as H.7 rule 4 says. An iterator held as a value whose chain numbers filtered elements (`enumerate` or `zip` after a `filter`) gathers
  them where it is made: the closures before that point run there, once each, not when a consumer asks.
- T885: a `const` of type `Iterator<T>` read in run code was `E0180` (a composite with no constant form); its elements are constants.
- T883: a bundle bound by a `let`, returned or chosen was `E0264`; it is a reference (§7 rule 9). A field is read-only through a bound
  name, `E0133` (PARA REVISAO: §7 rule 13 says it of `self` and a parameter). A choice the run makes is `E0133` in a module body, a
  connection and the target of a contribution, and so is a choice at a connection that hands the instance a drive.

## The join of the four write lanes (2026-12-23)

- Both lanes a and d wrote the inlining of a call, the reference given to one and the event held as a value. One of each stays: the
  arguments of an inlined call are evaluated where it stands and bound after (T659, T852), a reference through a call is a
  `ReferenceSelection` (T881), an event held is a `bool` or the name of its source (T880).
- Refused-after: an event read as a `bool` in an `analog` block, one held in an aggregate among them, is `P0001` (`FormOfEvent`): no
  reaction watches it, so it has no microstep to be read in.
- A recursion given a range or an iterator holds it as a value at each level (T659 with T882).
- T265, in part: a const argument over const parameters (`f::<{ N + 1 }>`) or over a param of the module is the value of the evaluator
  alone, wrapping at the type of each operator; `{ ((N as u8) + 1u8) as usize }` with `N` = 255 was 256 and is 0.
- T265, the rest: a length over const parameters, the value of an array repeat and the `WIDTH` of a written `impl Repr` are values
  of the evaluator too, and `IntegerFolder` is gone: `[1.0; (254u8 + 4u8) as usize]` had 258 elements and has 2, `[1.0; (N as u8) as usize]`
  with `N` = 300 had 300 and has 44, and `const WIDTH: u32 = levels();` gives the levels it returns, where the type had no `Repr`. `N - 1`
  with `N` = 0 is 2^64 - 1, past the limit below, and stays `E0104`. Arithmetic over plain literals alone is exact.
- PARA REVISAO (Appendix C.2.1, new row): an array holds at most 2^32 elements, `E0104` past it, in every array type and `[x; N]`,
  whether the length is written, wrapped (`[0.0; 0usize - 1usize]`) or given by the arguments or the params of an instance. No bound
  was stated before. An instance of a generic struct or enum is held to it where it is written, so `fn first(b: Buffer<4294967297>)`
  is refused though nothing calls `first` (T914).

## T896: a param read through a `let` or an `if` is structural

Accepted-after: a value over a `let`, an `if` or a block given to a param that fixes structure (was `P0001`), in a generic module
too. Behaves-otherwise, as §11 rule 3 and §8.1.2 already say: a contribution selector over a body `let` or an `if` of params fixes
the kind of its branch at elaboration, so those params are structural and a host `set` of one during a run is `E0803`. The row is in
spec.md "Runs today, behaves otherwise after" and in the ledger, approved by the user on 2026-12-23. No test of
the head pins the earlier behaviour (grep of the `if` and `match` selectors of every `analog` block with a potential contribution).

## Lane sc-6-write-a (T278, 2026-12-23)

- T278, accepted-after: a function that returns an `Event` whose body has an `if let`, a `let .. else`, a `while`, a `loop`, a `for`
  over an array, a `break`, a `continue`, a `return` in the initializer of a `let`, a pattern `let`, a deferred `let`, or an assignment
  to a field, which was `P0001`; so is a head split per disjunct whose guard binds a `let`. The same forms run in an `if`, a `match`, a
  block or a `loop` that gives an event anywhere.
- A loop that gives the event, returns or assigns an event has a constant trip count, or is `E0416` (§11 rule 12): PARA REVISAO, the
  rule names loops that place or contribute, and an event is a source its body names. Such a loop whose end the run decides more than
  1 024 times is `E0416` too, and one of more than 2^24 passes `E0104`. A `for` over an iterator chain that gives the event is `E0416`;
  one over an array runs.
- Any other loop is folded, or is lowered as the loop it is and runs in the guard, once per disjunct. One that never ends is `E0106`
  when it folds.
- T905, accepted-after: an exit inside an operand (`a + (if c { break } else { b })`, `f(return x)`, `-(return x)`) anywhere, which was
  `P0001`, `P0004`, or `E0180`, `E0182` and `E0161` naming `!`. The operands before it run first. A form one of whose operands is an
  exit is of type `!` and fits any type.
- T905, changed: a `break` or a `continue` under an `if let` or a `let .. else` in an unrolled `analog` loop was taken as decided at
  elaboration, whatever the run chose, silently; the run decides it.
- T907, refused-after: a length read through an instance (`let x: [f64; 2] = c.t` where `c` has `n: 3`), and a length over `n` nested in
  the block of a module that places itself, passed in silence; both are `E0180`. A template placed by another module was `P0004`, and
  is `E0180` at the value written.
- T907, accepted-after: `[1.0; m]` in a template or a block (`P0001`, or `E0180` in a module that places itself), and an item of an
  instance whose length is over a param, held by a `let` (`P0001`).
- T908, accepted-after: a const argument inferred from the length a param or a port of a placed module declares (`C { n: 3, t: make() }`),
  which was `P0001`.
- T907, PARA REVISAO: a length read through the instances of a generation is one length: where they have different ones it is `E0180`.
  A length written in an arm of a generation `if` that a body does not elaborate is not compared.
- T905, PARA REVISAO: §1.5.16 says that a form one of whose operands never produces a value never produces one, and §1.8.10 that the
  condition of a `while` and the sequence of a `for` stand outside their loop, as the check already had it: an exit there is of the
  loop around it.
- T906, accepted-after: an aggregate with an assigned event part, or one a pattern took out of another, read whole as a value, which
  was `P0001` (`NameAsEvent`): each part is what it holds now.
- Re-pinned: `elab_digital::digital::an_event_function_that_emits_or_loops_without_end_is_refused_by_name` (its `while false { }`,
  `if let` and pattern `let` elaborate now, asserted in `event_functions.rs`; a `loop` the run ends is `E0416`), and
  `elab_analog::analog::a_device_site_after_an_exit_held_by_a_flag_is_refused_by_name`, renamed `.._is_enabled_where_no_exit_was_taken`.
- Node counts in 32 bits (point 3 of the join, 2026-12-23), refused-after: an array of nodes whose last node has no number in 32 bits is
  `E0104` where it is declared; its count wrapped to 0 for 2^32 nodes and the array was left with no node, silently. A nested array of
  carriers whose count is past 64 bits is `E0104` as well; the product overflowed. PARA REVISAO (Appendix C.2.1, new row): the nodes of
  one module's body are at most 2^32 - 1.
- T897, refused-after: two array lengths of which one reads a param of a module (`let x: [f64; n] = [1.0, 2.0]`, a `Tail<{ n }>`, a param
  default, an argument) are compared in each body the module is lowered to, and a value given to a param or a port of a placed module is
  compared where it is placed: `E0180` naming the two lengths. Before, such a pair was an internal error `P0004` of the IR check, or
  passed: `H([v(p), v(p)])` with `x: [f64; n]` and `n = 3` elaborated. Lengths inside the type arguments of an `Option` or of another
  generic type, a range, an iterator and a function type are compared as well, for a generic function too.
- T897, accepted-after: `[f64; N + n]` in a generic module, over a generic parameter and a param, folds in the body; it was `E0104`.

## The phase 6 review, findings 1 to 12 (2026-12-23)

- Behaves-otherwise: a `break` after a run's `continue` (1), a length or `WIDTH` with a cast or a wrap (3), a written operator at elaboration
  (4), `p.part op= v` beside an event (5), a closure over an assigned name in the head of a `for` (6), the inner choice of an event function
  (7), an argument of `get` and `contains` that assigns (9) and a guard that assigns the scrutinee (10) now do what the specification says.
- Accepted-after: a generation (2), an unrolled loop, a compiled loop and the loop of an event function (11) over a range wider than 64
  bits; an assignment to the variable of an unrolled loop (12, §1.5.12: the name a `for` binds is a local, and so a place).
- Refused-after: `E0414` where a selector reads a probe through an assigned local, a tuple, a field, an element or a payload (8, §11 rule 3).

## The second language review, findings 2, 4 and 6 (2026-12-23)

- Refused-after: two lengths of a definition that differ by the type a constant is read through (`T::WIDTH * 2` and `U::WIDTH * 2`), by
  the label of an argument (`area(a: Some(N))` and `area(b: Some(N))`) or by the type a call names are two lengths (`E0180`, §1.2.3);
  the second was read as the first.
- Refused-after: a length over a generic parameter or a param that also reads a value of the body (`[1.0; x + N]`) is `E0180` or `E0188`
  where it is written, instantiated or not; it was `E0104` at each instantiation, `E0112` in a module, and accepted where nothing
  instantiated it.
- Accepted-after: a length of any form over a generic parameter or a param of a module (`{k + 1}`, `twice(k)`, an `if`, a block with a
  `let`, `width_of::<T>()`, `Self::doubled()`, a `let` of the module by its name alone), §3.8.5 and §3.9.2; it was `E0180` or `E0188`.
- Accepted-after: a length or a param value over a `pub` param or `let` of a placed instance (`{g.n + k}`, `let m = g.n;`), §8.2.8; it
  was `E0112`. PARA REVISAO: the param read is structural in the child (§8.1.2), so a host `set` of it during a run is `E0803`.
- Behaves-otherwise: an event function says the fault of an outer condition whatever the inner conditions are (`E0105`, §1.8.3).

## The second language review, findings 8, 9, 11 and 12 (2026-12-23)

- Accepted-after: a local written inside an `if`, a `match`, a condition or a field of an `emit` beside a flow of the module, where only the
  name of the local tied the flow to what a contribution to it reads (§11 rule 1): an arm an inner `if` closes, an arm that reads the local
  and then gives it the flow. It was `E0353`; a value that waits for the flow and reaches a contribution to it still is.
- Accepted-after: a tuple, an array, a struct or an enum that holds a real as a field of an `emit` in `analog` (§19); the generated source
  did not compile.
- Accepted-after: an analysis of a design whose every node is explicit (Part II §6 rule 19) gives the values of its nodes, and writes its
  traces, which it left out with no word; printing a node was a failure.
