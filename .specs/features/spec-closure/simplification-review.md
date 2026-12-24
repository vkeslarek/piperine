# Simplification review of `spec-closure` (T457)

Reviewed: `git diff origin/main...HEAD` at `all-join` 7d89d69d7, and `docs/spec/`. Read-only: no cargo, no test, no code change.
Two small programs were run with a `piperine` binary already built from that commit; the finding they support says so.
Every other finding comes from reading. Places are given as file and symbol, because `all-join` moves.

**19 findings, one task each.** About 1 100 to 1 500 lines go, by estimate. Paths under `language/` are
`crates/piperine-language/src/`; `ir/`, `plan/`, `transpile/`, `api/`, `solver/` are the `src/` of those crates.

| # | Finding | Lines removed (estimate) | Executor | Lane |
| --- | --- | --- | --- | --- |
| S1 | Structural params are found twice, by two sets of walks | 150 to 230 | Opus | A |
| S2 | A param read by an initial value is structural; the spec says it is not | about 40 | Opus | A |
| S3 | "What gives an expression its value" is walked by hand in a dozen places | 120 to 180 | Sonnet | A |
| S4 | Parentheses and block tails are peeled by 14 private helpers | 90 to 130 | Sonnet | A |
| S5 | T560: two ways to settle a literal's width | 60 to 100 | Opus | A |
| S6 | T538: `Expression::Default` has no producer | 60 to 100 | Sonnet | B |
| S7 | Ten matches list the same IR expressions to say "its operands" | 80 to 120 | Sonnet | B |
| S8 | The facts of an IR method are spread over six matches, and two disagree | 40 to 80 | Sonnet | B |
| S9 | The table of float functions is written four times | 150 to 200 | Sonnet | C |
| S10 | The checker and the elaborator hold the same helper functions | 80 to 110 | Sonnet | A |
| S11 | "Which declaration does this name" has 14 private helpers | 80 to 120 | Sonnet | A |
| S12 | Two copies of the structural-trait rule, and a trait missing from exception 6 | 20 to 30 | Sonnet | D |
| S13 | The pattern of `logic` is validated twice, with the same two messages | 30 to 50 | Sonnet | A |
| S14 | Language items and functions nothing reads | 110 to 140 | Sonnet | E |
| S15 | `tf` and `pz` assemble the operating-point matrix twice | about 25 | Sonnet | F |
| S16 | Tag widths three times, ABI fields twice, history terms three times | 50 to 70 | Sonnet | G |
| S17 | The closure of `IntrinsicReach` is written twice | about 25 | Sonnet | H |
| S18 | Small copies that already differ or will | about 45 | Sonnet | I |
| S19 | Names and counts that no longer say what is there | 0 | Sonnet | B, J |

## The two tasks already named

- **T538: still true.** Nothing in the front end or the IR builder makes `Expression::Default`; only tests do. See S6.
- **T560: still true, with one correction.** `literal_last`, `WaitingForm::Float` and the write inside `takes` all remain. The file
  the task names, `types/value/float_variables.rs`, is now `types/value/literal_variables.rs`. See S5.

## Findings

### S1. Structural params are found twice

**Place.** `language/elaboration/structure/structural.rs`: `classify_key_params`, `classify_folded_param_keys`, and
`params_read_by_{node_choices, defaults, array_lengths, generation, generic_arguments, template_heads}`, `choices_of_array_references`,
`collect_choice_params`. Against `language/types/stage/structural.rs` (`StructuralParams`), `types/stage/structural_sites.rs`
(`StructuralSites`) and `Types::is_structural_param`.

**Cost.** The checker reads the rows marked with a dagger in table B.2.1. The elaborator then walks the same positions again with its own code.
A new position must be added in both; when one is missed, a param is refused by the checker and folded silently by the elaborator, or the reverse.

**Fix.** `classify_key_params` starts from `Types::is_structural_param` and drops the walks above. These stay, because the table does
not give them: the branch selector (exception 11), module and text params (`classify_module_param_keys`), reads through an instance,
operands an operator folds, and the closure `params_that_feed_key_params`.
**Trap.** `collect_choice_params` follows assignments to a `let` and the conditions around them. `StructuralParams::take` follows only the
value the `let` was given. Move that into `StructuralParams` first, or a param is lost.
**Files.** The three above.
**Done when.** None of the named `params_read_by_*` functions remains, and a param read only by the condition around an assignment to
a node-choosing `let` is structural.
**Tests.** `tests/types_modules/structural_params.rs` unchanged (`the_checker_and_the_key_params_agree_on_what_is_structural`), plus the assignment case.

### S2. A param read by an initial value is structural

**Place.** `language/elaboration/structure/structural.rs`: `params_read_by_initial_values`, `operator_folds_operand`; `BodyNode::initial_value` in
`elaboration/structure/body.rs`.

**Cost.** §8.1.2 lists what makes a param structural and says nothing else does. Row 10 of B.2.1 (the initial value) has no dagger.
The code makes it structural anyway, so a host `set` of it in a run is refused, and each value of the param builds its own body.
**Reproduced** with `piperine info`, which prints `Top.h.seed ... structural true` and `Top.h.plain ... false` for

```
module Holder(out kept: Bit<u8>, out other: Bit<u8>) { seed: u8 = 3; plain: u8 = 1; signal held: Bit<u8> = seed; kept = held; other = plain; }
module Top() { signal a: Bit<u8>; signal b: Bit<u8>; let h = Holder(a, b) { seed: 5 }; }
```

The refusal of the `set` itself (`E0803`) was read in the code, not run. `.specs/STATE.md` (the decision "a module is lowered once per
value of its key params") still lists the initial value; it is older than the present §8.1.2.

**Fix.** The IR keeps the initial value as an expression over params, evaluated when the run starts. The function goes. An operand of an operator
that an initial value reads is still read as a constant, unless the same change covers it.
**Files.** The two above, the node and carrier of `ir/model`, `plan` and `transpile` where the initial value is written.
**Done when.** `info` prints `false` for `seed`; two instances with different `seed` share one body and start at their own value.
**Tests.** One in `structural_params.rs`; one integrated run with two seeds and a `set`.
**Order.** After S1 and after lane B (it touches the IR). See question 1.

### S3. "What gives an expression its value" is walked by hand

**Place.** `language/types/module/handles.rs` (`parts_of_value`, `handle_held`), `types/value/expression.rs` (`event_position_parts`),
`types/module/bundle_references.rs` (`gives_a_bundle`, `block_gives_a_bundle`), `types/module/reference_places.rs` (`collect_places`),
`types/value/lift.rs`, `evaluation/leaves.rs` (`flows_into`), `evaluation/leaf_groups.rs` (`is_fed`, `passes_on`), `pom/index.rs`
(`referred`), `elaboration/digital/references.rs` (`note_reference_positions`), `elaboration/structure/bundle_references.rs` (`bundle_start`).

**Cost.** Each walks parentheses, the end of a block, the arms of `if` and `match`, and sometimes the `break`s of a `loop`. They do not agree on the
last: `is_fed` and `passes_on` have no case for `loop`. I tried a closure chosen by `break` in a `loop` and by `if`: both ran and gave the same value, so this
is a risk and not a fault today.

**Fix.** `BodyWalk::value_sources(expression) -> Vec<BodyExpressionId>` in `pom/operands.rs`, one step down, using the existing `breaks_of_loop`. Each
walk keeps only what it does with a source.
**Trap.** Do not merge the elaboration walks that choose one arm by a folded condition (`node_choice.rs`, `evaluation/conditional.rs`).
**Files.** Those above.
**Done when.** No listed function matches on both `If` and `Match` only to find values. `LeafSets::of_result` (no caller) is deleted here.
**Tests.** A unit test of `value_sources` per form, `loop` included; the existing types, evaluation and elaboration targets.

### S4. Parentheses and block tails

**Place.** `BodyWalk::inside_parentheses` exists. Copies: `peel_parentheses` (`elaboration/elaborator/queries.rs`), `unparenthesized`
(`types/module/bundle.rs`, `pom/resolve/members.rs`), `peel` (`elaboration/constants/evaluator/control.rs`), `without_parentheses`
(`elaboration/structure/anonymous.rs`), `peeled` (`elaboration/analog/probe_choices.rs`, `evaluation/structure_choice.rs`), and about 15 loops written in place.
Block tails: `tail` (`types/stage/held.rs`), `block_tail` (`types/module/handles.rs`), `block_value` (`types/value/expression.rs`,
`elaboration/digital/references.rs`), `tail_of` (`elaboration/analog/node_choice.rs`), and `semi: false` matched in 33 places.

**Cost.** Fourteen names for two operations, so the next lane writes a fifteenth.
**Fix.** Call `inside_parentheses`; add `BodyWalk::block_tail(block)` beside it; delete the copies.
**Done when.** `rg 'fn (peel|peeled|peel_parentheses|unparenthesized|without_parentheses|tail_of|block_tail)\b'` finds only the ones in `pom/`.
**Tests.** Existing; no behaviour changes.

### S5. T560, the second way to settle a literal's width

**Place.** `language/types/value/expression.rs` (`literal_last`, seven call sites: four there, and `operators.rs`, `iterators.rs`, `loops.rs`;
`negated_integer_as`), `types/value/waiting.rs` (`WaitingForm::Float`, `WaitingForm::Integer`), `types/value/literal_variables.rs` (`takes`).

**Cost.** A literal's width is an inference variable, yet the order of operands is still swapped by the shape of the literal.
`takes` calls `meet` before it compares, so it can fix a width and then answer `false`, and a later message names a type nobody asked for.
**Fix.** As T560, with these corrections: the file is `literal_variables.rs`; since integers became variables too, the bare-integer half of
`literal_last` goes with the float half. What remains is one rule, "the operand with no type of its own is typed second" (`None`, `[]`, `panic`, a template
read), under a name that says so. `takes` restores the slots when it refuses.
**Done when.** T560's criteria, and a test that a refused `takes` leaves the width open.
**Tests.** T528 and T534 unchanged. **Executor.** Opus: inference order changes types silently.

### S6. T538, `Expression::Default`

**Place.** `ir/model/value.rs`, `ir/model/check/{aggregates,ids,classes,expressions}.rs`, `ir/print/{expression,arenas}.rs`, `ir/{contributions,statements,differentiate}.rs`,
`ir/reading/dependencies/walk*`; `transpile/print/expression.rs`, `print/expression/aggregate.rs`, `print/analog.rs`; `plan/derive.rs`,
`plan/prepared/{constancy,demand}.rs`; `language/elaboration/elaborator/emitted.rs`. 27 mentions.

**Cost.** A form no program reaches, handled by every pass.
**Fix.** Delete it with its printed form. The tests that build it (`ir/tests/model/{tangents,aggregates}.rs`, `transpile/tests/print/aggregates.rs`) lose
that case only. `impl Default` of a printed type (`transpile/print/types.rs::default_impl`) is a different thing: keep it.
**Done when, tests.** As T538.

### S7. The IR's "everything else" matches

**Place.** The list `Loop | While | ... | ElementChanged`, about 40 variants, in `ir/contributions.rs`, `ir/statements.rs`, `ir/differentiate.rs`,
`ir/model/check/{classes,ids}.rs`, `ir/reading/dependencies/walk/{finish,expressions}.rs`, `plan/derive.rs`, `plan/prepared/{demand,constancy}.rs`.

**Cost.** A new expression edits ten lists; a wrong place in one is a silent wrong answer.
**Fix.** One exhaustive `Expression::group()` in `ir/model/value.rs` that says which group a variant is in. The ten passes match on the group. It stays exhaustive
in one place, so a new variant still does not compile until it is classified.
**Trap.** The ten lists are not all equal: compare each with the group before it is replaced and keep a difference as its own arm.
**Done when.** No list of more than eight variants stands in those files outside `group()`.
**Tests.** Existing `ir-model`, `plan-shape`, `transpile-print`; printed output is identical. **Order.** After S6.

### S8. The facts of an IR method

**Place.** `ir/typing.rs` (`arity`, `operands_fit`, `result_of`), `ir/model/value/fault_forms.rs` (`method_cannot_fault`), `ir/model/value.rs` (names),
`ir/differentiate.rs`.

**Cost.** One method is described in six matches. Two already disagree: `method_cannot_fault` leaves out `Log10`, `Log2` and `Atan2`, which are total float
functions; `ln`, a math form of its own, is taken as unable to fault. The three count as able to fault, so they are not hoisted. A cost in speed, not a wrong value.
**Fix.** `ValueMethod::facts() -> MethodFacts { name, arity, operands, result, can_fault }`, one row per method; the matches read it. Derivatives stay where they are.
**Done when.** Adding a method edits one row and its derivative.
**Tests.** One test that each row's name parses back; one that a body with `log10` hoists as one with `ln` does. Goldens that move are re-pinned exactly. **Order.** After S7.

### S9. The table of float functions

**Place.** `language/elaboration/constants/evaluator/floats.rs`, the four `impl Ieee754` (`f32`, `f64`, `Float16`, `Float128`). `unary` (about 27 rows) and
`ternary` are the same text four times; `binary` nearly so.

**Cost.** 341 lines for one table. A method added to three of four fails only at that width.
**Fix.** The rows become default methods of the trait over the few operations the types spell differently.
**Trap.** Rounding must stay each type's own: do not go through `f64`.
**Done when.** Each impl holds only what differs. **Tests.** Existing constant-evaluation tests at the four widths.

### S10. The same helper in the checker and in the elaborator

**Place, pairs.** `generation_loops` (`types/module/generation.rs`, `elaboration/elaborator/queries.rs`); `conditions_of` (`types/module/handles.rs`, `queries.rs`);
`is_rest_pattern` and `is_rest` (`types/pattern/aggregate_patterns.rs`, `elaboration/value/aggregate.rs`, `evaluator/patterns.rs`); `is_trait_function`
(`types/value/methods.rs`, `elaborator/naming.rs`); `has_result` and `is_hoisted` (`types/module/result.rs`, `queries.rs`); `DEEPEST_REFERENCE = 32`
(`pom/index.rs`, `types/module/reference_places.rs`, `elaboration/digital/references.rs`); `place_steps` (`types/carrier/element_target.rs`,
`elaboration/digital/element_commits.rs`).

**Cost.** The two stages must agree on each. The reference limit is the clearest: raised in one, the checker accepts what the elaborator cuts.
**Fix.** Each is a question about the source, so it becomes one method of `Design` or `BodyWalk`. `place_steps` differs a little: compare first.
**Done when.** One definition of each. **Tests.** Existing. **Order.** After S4.

### S11. "Which declaration does this name"

**Place.** `named` (`types/stage/inference.rs`, `pom/index.rs`), `read_declaration` (`types/stage/structural.rs`), `named_declaration` (`elaboration/functions/call_graph.rs`,
`elaboration/value/sequence_values.rs`), `read` (`evaluation/specialisations.rs`), `declaration_named_by` (`structure/reach/frozen_params.rs`), `read_binding`
(`analog/derivatives.rs`), `declaration_named` and `declaration_of_path` (`analog/explicit_nodes.rs`), `function_named` (`value/numbered_types.rs`), `last_resolution`
(`pom/capabilities.rs`, `analog/symbolic.rs`), `path_resolution` (`pom/resolve/classify.rs`). About 145 places write `segments.last().map(|s| s.resolution)`.

**Cost.** The helpers differ on whether parentheses are looked through, so two passes can disagree on `(f)(x)`.
**Fix.** `Design::path_resolution(PathId)` and `Design::named_by(expression) -> Option<DeclarationId>`, which looks through parentheses. The helpers go first; the places
written out follow in the same commit only where the file is already open.
**Done when.** None of the listed helpers remains. **Tests.** One of `named_by` on `f` and `(f)`; existing targets. **Order.** Last of lane A.

### S12. Structural traits

**Place.** `language/types/generics/bounds.rs`: `implements_trait` (four items answered by identity), `carries_table_row`, `carries_record_value`, `record_part`.

**Cost.** Two walks for one rule, "a composite has the trait when every part has it". The spec is short too: exception 6 (§3.7.7) lists the traits the engine
implements and does not list `TableRow` or `EnumWithoutFields`, while §22.6.4 rule 7 says `TableRow` holds structurally.
**Fix.** One `holds_in_every_part(type, trait)` for tuple, array and struct; each trait keeps only its rule for `()` and for an enum. `record_part`
(a call of its caller) goes. The spec half is question 2.
**Done when.** One walk. **Tests.** Existing ones of `parse_table` and records, with the empty tuple and `Option` of an empty array.

### S13. The pattern of `logic`

**Place.** `language/types/value/text_readers.rs` (`checked_pattern`), `elaboration/value/intrinsics.rs` (`call_pattern`, `lower_logic_pattern`),
`elaboration/constants/evaluator/aggregates.rs` (`logic_literal`).

**Cost.** The two `E0702` messages are written word for word twice; the literal is parsed in three places.
**Fix.** The checker is the one that refuses. The body lowering reads the value through the evaluator, as `lower_parsed_array` does for `parse_table`.
A failure after the check is a broken invariant, not a second `E0702`.
**Done when.** `E0702` for a pattern is built in one function. **Tests.** Existing `E0702` tests; `logic("1x0z")` gives the same bytes in a `const` and in a body.
**Order.** After S4 (`evaluator/`).

### S14. What nothing reads

**Place.** `language/pom/language_items.rs`: `OptionIsSome`, `OptionIsNone`, `OptionMap`, `OptionOr`, `OptionUnwrapOr`, `OptionUnwrapOrElse`, `OptionAndThen`, `From`,
`FromFunction`, `CoreAnalog`, `CoreSolve`, `CoreStructure`, `DelayInterpolation` (the enum; its three variants are used), and the function `names_probe_function`. Functions with no caller, tests included:
`Differentiation::has_tangent` (`ir/differentiate.rs`), `impl_arguments_of_self` (`types/result_table.rs`), `arguments_name` (`types/checked_type.rs`), `section_count`
(`transpile/print/tables.rs`), `used_by` (`transpile/print/expression/widths.rs`), `fusion_report` and `is_identical` (`piperine-parity`), `event_pin_names` and
`continuous_pin_index` (`piperine-device-fixtures`), `parity_oracles` and `render_rows` (`piperine-repository-guards`).

**Cost.** The compiler pins the path of ordinary `std` functions it has no rule for: the `Option` methods are MSL now, and a rename in `std/option.msl` breaks the build for nothing.
**Fix.** Delete them. `tests/types_values/values.rs` names `OptionAndThen` in a `ContractSample`: keep that sample's call, found by path.
**Trap.** `is_hidden` of `ir/model.rs` looks unused and is not (serde calls it). `from_bytes_mut` of `piperine-abi` is part of a contract its module text cites: leave it.
**Done when.** `cargo build --workspace --all-targets` with no warning. **Tests.** Existing. **Order.** In `differentiate.rs`, after lane B.

### S15. `tf` and `pz`

**Place.** `solver/analyses/tf.rs` (`assemble_dc_stamps`), `solver/analyses/pz.rs` (`assemble_conductance_matrix`).

**Cost.** Both rebuild the state vector and the same `SolveEnvironment` at the operating point. A new field of the environment is set in one and forgotten in the other.
**Fix.** The state vector already has a method, `AcSystem::operating_vector` (`solver/analyses/ac.rs`), which `pz` calls for its other matrix: both use it. One function gives the stamps at it; `pz` keeps only its dense sum.
**Done when.** One `SolveEnvironment` between the two files at the operating point. **Tests.** Existing `tf` and `pz` targets, no number moves.

### S16. Layout facts and history terms

**Place.** Tag width: `plan/composite.rs` (`TagWidth::of`), `transpile/print/types.rs` (`tag_bytes`), `api/composite.rs` (`CompositeTag::width`). ABI fields: `abi_fields` in `plan/composite.rs`
and `plan/digital/records.rs`. History terms: `delay_terms` (`plan/plan.rs`), `last_accepted_terms` (`plan/last_accepted.rs`), `convolution_terms` (`plan/convolutions.rs`).

**Cost.** The tag table decides byte offsets. If one copy moves, the host reads the wrong bytes of an enum in silence.
**Fix.** The tag width becomes one method in `piperine-ir`, which the three crates already use. `ShapeField` rows come from one method. One function adds the "value and history" pair of terms and takes the operator and its extras.
**Trap.** `api/external_records.rs::leaf_size` looks like `ShapeField::leaf_size` of the ABI and must **not** be merged: it leaves out `TEXT_INDEX` on purpose or by luck, and merged it would print a text's index as a number.
**Done when.** One table of tag widths outside the embedded runtime. **Tests.** A test at 8, 9, 16, 17, 64 and 65 levels; existing `plan-shape`.

### S17. The closure of `IntrinsicReach`

**Place.** `language/elaboration/elaborator/intrinsic_reach.rs`: `functions_reached_from` repeats the walk of `function_reach`; `code_reach` joins two reaches field by field where `IntrinsicReach::join` exists.
**Cost.** A new field of the reach is dropped by `code_reach` without an error.
**Fix.** One walk that gives the reach and the functions seen; `code_reach` calls `join`.
**Done when.** One `while let Some(next) = pending.pop()` in the file. **Tests.** Existing.

### S18. Small copies

- `widen` (`piperine-project`: `manifest.rs`, `lockfile.rs`): already differ. At the end of the text the manifest underlines the last character and the lockfile gives an empty span. Keep the manifest's.
- The `E0605` message of a stream field: `types/module/streams.rs` (`field_conflict`), `elaboration/digital/stream_fields.rs` (`one_type_per_field`). Both sites are needed; one builder is enough.
- `holds` in `transpile/print/contribution.rs` and `print/trace.rs`: one walk with a test given by the caller.
- `load_function` and `load_reaction` in `transpile/runtime/fused.rs`: the same body over two lenses. Leave them unless the lenses gain a trait: a trait for two uses is not simpler.

**Done when.** One `widen`, one builder, one `holds`. **Tests.** A lockfile error at the end of the file underlines the last character; existing `E0605` tests.

### S19. Names and counts

- Lane B: `digital_expression_builder` is the name of a derivative in `ir/differentiate.rs` (25 lines) and in the IR tests `control.rs`, `aggregates.rs`, `shape.rs`, `number_widths.rs` (about 100). It was `dx` before a mechanical rename. Name it `derivative`.
- Lane J: the exceptions in force are eleven (`StatedException::IN_FORCE`: 1 to 9, 11, 13). EXC-01 in `spec.md` says twelve; T457 and `exc01_ac1_spec_state_thirteen_exceptions_...` say thirteen.
- Lane J: "It goes to `elab/functions/`" in `elaboration/{functions,structure,value}/state.rs` (look at the other `state.rs` and the parent modules too), "as later tasks add them" in `types/value/flow.rs`, and `types/streams.rs` in `elaboration/digital/stream_fields.rs` speak of a plan that is over.

**Done when.** `rg digital_expression_builder` finds only real builders; the count is one number everywhere. **Tests.** Build; `exceptions::*`.

## What can be written at the same time

Lanes share no file. Inside a lane, the order is the one written.

| Lane | Findings, in order | Files |
| --- | --- | --- |
| A | S1, S4, S3, S10, S5, S13, S11, then S2 | `language/types`, `elaboration`, `evaluation`, `pom` (without the files of the lanes below) |
| B | S6, S7, S8, S19 (the rename) | `piperine-ir`; `plan/derive.rs`, `plan/prepared/`; `transpile/print/{expression,analog}.rs`, `print/expression/aggregate.rs`; `language/.../emitted.rs` |
| C | S9 | `evaluator/floats.rs` |
| D | S12 | `types/generics/bounds.rs` |
| E | S14 | `pom/language_items.rs`, `types/{result_table,checked_type}.rs`, `transpile/print/tables.rs`, `print/expression/widths.rs`, the fixture crates |
| F | S15 | `solver/analyses/{tf,pz}.rs` |
| G | S16 | `plan/{composite,plan,last_accepted,convolutions}.rs`, `plan/digital/records.rs`, `transpile/print/types.rs`, `api/composite.rs`, one new file in `piperine-ir` |
| H | S17 | `elaborator/intrinsic_reach.rs` |
| I | S18 | `piperine-project`, `types/module/streams.rs`, `digital/stream_fields.rs`, `transpile/print/{contribution,trace}.rs` |
| J | S19 (the counts and comments) | `spec.md`, `tasks.md`, `tests/spec_structure/exceptions.rs`, the `state.rs` files and their parent modules, `types/value/flow.rs` |

Three points of contact: S2 waits for A and B; the one line of S14 in `ir/differentiate.rs` waits for B; the comment in `stream_fields.rs` (S19) is done by lane I.
S11 meets files of other lanes: it runs when they are merged.

## PARA REVISÃO

1. **S2, the initial value.** The spec says such a param is not structural and the code says it is. I took the spec as right, as `CLAUDE.md` rule 1 says. The other way is a dagger on row 10 and one more item in §8.1.2, which is
   cheaper and makes one body per value for ever.
2. **S12, exception 6.** `TableRow` and `EnumWithoutFields` are implemented by the engine and are not in the list of §3.7.7. Proposed: add both to the list. The alternative for `TableRow` is a structural `impl` MSL can write, which needs a new form.
3. **The notes awaiting your ruling.** "PARA REVISÃO" stands on 99 lines of `docs/spec/`, most in Parts III, IV, V and VIII. They are decisions taken in your absence; the feature is not closed in the spec until each is accepted or changed.

## Looked at and not made a finding

- **`table_model`, `parse_table` in the evaluator and in the lowering**: they share the parser and the validation; only the diagnostics are separate.
- **The analysis runners of `api/session/`**: `op` and the sweep repeat about eight lines of closures. Moving them costs as much as it saves.
- **Passes that scan the whole expression arena** (about 80 places): an index by owner might help elaboration of large designs. It needs a measurement first.
- **The walks that run a body at elaboration** (`analog/symbolic.rs`, `functions/event_runs.rs`, `analog/node_choice.rs`, `value/node_exits.rs`, `value/returns.rs`): they look like a second evaluator. The review of phase 6 already says so (T292, T293). I did not read
  them closely enough to write a task.
- **Deferred work**: no `TODO` or `FIXME` in `src/`. The `P0001` refusals left are the `foreign-models` ones.

## What this review does not cover

`piperine-plan`, `piperine-transpile`, `piperine-api` and the three solver crates were searched for duplicated and unreferenced functions by a script, and only the pairs it gave were read. The two sub-solvers gave nothing worth a task. `docs/spec/` was
searched for special cases and not read from end to end. The line counts are estimates. Python, `piperine-mcu` and the Book were not reviewed.
