# Phase 7 census (T307, COMPAT-01)

Phase 7 (7a to 7d) delivers the rows of "Changes to programs accepted today" whose phase cell in
`crates/piperine-language/tests/support/compat_ledger.tsv` is `7a`, `7b`, `7c`, `7d` (and the phase 7 part of the `4c;6f;7a` row).
The census reads the tasks of 7a to 7d against the tests of the head of phase 6 (`987a57795`). It is made **from the texts, by
reading, not by a run**: the lane that wrote it compiles nothing, and "To confirm by a run" at the end lists what the build lane
checks. The method is the one of the earlier censuses: for each form a row changes, grep the tests of every crate, the root `tests/`
(the Book and the e2e twins), `examples/`, `docs/book` and the `.msl` files of `std` for the form (`$<k>` of a hoisted placement,
`#<k>` of an anonymous child, `hoisted()`, `L95`, `L104`, `L105`, an operator of 7d over an expression), and read each hit against
the row. The ledger has a row for each below; no test changes with no row, so COMPAT-01 AC 3 does not stop the phase.

## Tests whose outcome changes, with their row

### Sub-phases 7a and 7b

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `session/value_input_instances.rs` (`a_placement_of_a_module_with_a_result_is_inlined_and_its_param_is_e0801`, `a_plain_module_placed_in_a_placer_with_a_result_is_p0001_by_name`) | behaves-otherwise: an anonymous instance has its own path and params | T310 | The two refusals become reads: `l.r`, `i(x.r1)` |
| `elab_structure/refused_placements.rs` (`a_plain_module_placed_inside_an_analog_block_is_p0001_by_name`) | the same | T310 | The refusal becomes the read of the branch current of the anonymous instance |
| `session/operating_point_lets.rs` (`sm03_ac2_a_body_let_that_places_a_delay_is_p0001_by_name_never_names_nothing` and the `Load` cases at 300 to 330), `session/analog_intrinsics.rs:78` | the same | T310 | `P0001` naming L104 or L105 becomes the value of the `let` |
| `elab_structure/nested_reach.rs` (153 to 245, the L95 messages) | the same | T310 | A read through a module with a result that places a plain module resolves |
| `elab_structure/structure.rs` (412 to 418, 473 to 477, 641 to 659), `elab_structure/generation.rs` (219 to 225), `elab_values/control.rs` (94, 95), `elab_digital/results.rs` (96 to 111), `elab_digital/carrier_arrays.rs` (103), `elab_digital/digital.rs` (915 to 918), `elab_structure/buck_converter.rs` (135 to 162), `tests/fixtures/elab/buck.txt` | behaves-otherwise: `<module>$<k>` becomes `<module>#[<k>]` | T315, T316 | The names alone: `Lag$0.y` is `Lag#[0].y`, a placement in a loop is `Lag#[0][2].y` |
| `elab_structure/instances.rs` (130: `Top.Leaf#0`, `Top.Leaf#2`), `elab_structure/nested_reach.rs` (141 to 148), `elab_analog/natures.rs` (81: names of drives, not of instances, which stay) | the same | T315 | `Top.Leaf#0` is `Top.Leaf#[0]`; `k` counts the anonymous placements of the module alone, so `Leaf#2` is `Leaf#[1]` |
| `session/deferred_where.rs` (79 to 110), `commands/run.rs` (509: `laplace_nd$0.den`), `ir` `text/serialization.rs` and `plan` `shape/check_label.rs` (hand-built labels, which stay) | the same | T315 | The label of a deferred `where` carries the instance's component |
| `source_structure/modules.rs` (112) of `piperine-parity`, `host/carrier_arrays.rs` (147) of `piperine-api`, `tests/book/solver.rs` (51), `tests/e2e/twins/delay_tline.stdout`, `session/buck_converter.rs` where it names a net | the same | T319 | The names alone |
| `model/structure.rs` (687 to 700) of `piperine-ir` | the same | T310 | The record of a hoisted placement gains its params and branches; the hand-built IR gives them |
| `print/text.rs` of `piperine-transpile` (189, the lowercased symbol of `Lag$0.y`) and `print/generics.rs` (309) | the same | T315 | A Rust symbol is printed of `#[0]` as of `$0` (`_v0`), so no generated source moves |
| `run` of the CLI: the tests that print the default table of a design with an anonymous instance | the default table of `run` hides anonymous instances | T318 | Columns under `#[` leave the default table; an explicit `--print` keeps them |

No test of the head places an instance in an arm a `const` `if` or `match` does not take and then counts its records: T267 made the arm
place nothing in phase 6, and the row of 7b is pinned by the tests of T314. No test of the head asserts the path of a record of an
anonymous instance (T311).

### Sub-phase 7c

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `types_modules/modules.rs` (317), `types_generics/templates.rs` (132), `elab_structure/alias.rs` (134), `spec_structure/codes.rs` (`this_features_codes_are_all_raised` lists `E0361`) | legal after: a template value takes a block (§8.4.4) | T321 | `E0361` is retired: the placements are accepted, the row leaves the list |
| `types_generics/traits.rs` (549 to 570) | legal after: `impl Tr for Alias` (§8.6.11) | T322 | `E0382` at the head of an `impl` goes; the other type positions keep it |
| no test | refused-after: `alias D = ddt {};` | T322 | No test, listing or `.msl` file writes an alias of a core primitive (`grep "alias .* = (ddt\|delay\|limit\|noise\|convolve\|cross\|at)"`) |
| `source_behavior/behavioral_sources.rs` (`sm19_ac4_environment_time_temper_hertz_match_ngspice`) | behaves-otherwise: `temper` of a behavioural source is the run's temperature | T481 | New pin against ngspice; no test of the head read `temper` at a run temperature |
| the twins of `piperine-parity` that read a named `let` of a device of `std::spice` at `m` other than 1 | behaves-otherwise: a device that implements `InstanceMultiplicity` reports its `let`s per copy | 7c, after T479 | The expected column is divided by `m`; node potentials and port flows do not move |
| `elab_structure/generation.rs` (the array with gaps) | legal by a rule already in the spec (§8.2.23) | T324 | `P0001` "a generated array with gaps" becomes the array; the read of an absent element is `E0342` |
| `host/carrier_arrays.rs` (new test) | behaves-otherwise: an index past an inner level | T790 | `g[r][c]` with `c` past the row ends the run (`E0105`) |
| `elab_structure/nested_reach.rs` (the L94 and L96 messages, `missing` and `hidden`), `pom/classify.rs`, `commands/info.rs`, `piperine-python` `test_metadata.py` | behaves-otherwise: the code of a diagnostic; the reads of L94 and L96 are legal by §8.2.8 | T325 | `P0001` becomes the value; a missing item is `E0161`, not `E0343`; `info` lists the `pub` items and the sites after the aliases |
| `elab_structure/templates.rs` (the index past an array of templates) | the text of a diagnostic, its code unmoved | T326 | "the index 2 is out of range for an array of 2 elements" |
| `tests/book/welcome.rs`, `tests/book/compiler.rs`, one row of `tests/book/inventory.tsv` | behaves-otherwise: the code of a diagnostic | T326 | The Book's example of `P0001`, a param of type `fn(f64) -> f64`, is `E0180` by §8.1.15: the example is an `extern module` now |
| `elab_structure/structure_forms.rs` (new) | legal after: a generation `for` over an array and a param that holds a `str` or a module in a part | T326 | New pin of the 32 rows of the `Structure` family |
| `spice/multiplicity.rs` (5 cells to 7) | no row: no program moves | T791 | Two cells of the current source at `m = 3`, `ac` and `noise` |

### Sub-phase 7d

The rows refuse `ddt`, `delay`, `convolve`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` of an expression, and the
tolerance argument of `ddt`. Files that write each operator, by crate; each is rewritten to the signal form of its row, no expected
value moving but the ones of the "behaves-otherwise" row (the count of unknowns, the `#[k]` paths of these operators):

| Operator | Files |
| --- | --- |
| `ddt` | `piperine-language` 31, `piperine-parity` 46, `piperine-api` 11, `piperine-cli` 7, `piperine-ir` 4, `piperine-transpile` 4, `piperine-plan` 2, `piperine-ir-fixtures` 2, `piperine-analog-solver` 1, `piperine-device-fixtures` 1, `tests/book` 7, `tests/e2e` 4, `examples` 2, the Book |
| `delay` | `piperine-language` 14, `piperine-parity` 12, `piperine-ir` 4, `piperine-api` 2, `piperine-plan` 2, `piperine-ir-fixtures` 1, `piperine-transpile` 1, `tests/book` 2, `tests/e2e` 1, `tests/scenarios.rs`, the Book |
| `convolve` | `piperine-language` 6, `piperine-ir` 3, `piperine-parity` 2, `piperine-api` 1, `piperine-ir-fixtures` 1, `tests/book` 2, the Book |
| `cross`, `above`, `absdelta` | `piperine-language` 16, `piperine-parity` 15, `piperine-cli` 6, `piperine-ir` 5, `piperine-transpile` 4, `piperine-api` 2, `piperine-plan` 2, `piperine-ir-fixtures` 1, `tests/book` 8, `examples/rc`, the Book |
| `last_crossing` | none |
| `limit` | `piperine-language` 17, `piperine-parity` 10, `piperine-ir` 4, `piperine-transpile` 4, `piperine-ir-fixtures` 3, `piperine-plan` 2, `piperine-abi` 2, `piperine-abi-macros` 2, `piperine-analog-solver` 1, `piperine-device-fixtures` 1, `piperine-api` 1, `tests/book` 2, `tests/e2e` 3, the Book |

A file counted here writes the operator's name before a parenthesis; one that applies it to a carrier (`ddt(q)`) already keeps its text.
The lane of 7d reads each.

## Rows that no test of the head moves

- `7a` not-a-change (`idt(x, 0.0)`, `idtmod`, `slew`, `transition`, the filters; an `in` port given a discrete expression; a design with
  no `impl` of `InstanceMultiplicity`): every test that writes them keeps its values.
- `4c;6f;7a` legal-after: the phase 7 part is a model's own `impl` of `InstanceMultiplicity`, a trait T479 declares; no test names it.
- `7d` not-a-change (`a.rise()`, `a.changed()`, `a.prev()`), and `7d` legal-after (an operator over a carrier in a `fn` or a closure).

## To confirm by a run

1. Before any phase 7 code: `cargo test --workspace --no-fail-fast` at `987a57795`, to hold the base this file reads against.
2. After 7a and 7b: the failing set of the same command is contained in the first table above, each test re-pinned. A failing test
   that no row names stops the phase (COMPAT-01 AC 3).
3. The column of the default table of `run` (T318): the CLI tests that print a design with an anonymous instance.
4. After 7c: the same, against the table of 7c. Run on the merged tree (7a, 7b and 7c): the language, `ir`, `plan` and `transpile`
   suites, `api-host`, `api-memory`, `api-records`, `cli-commands`, `cli-book`, `integrated` and `scenarios`. Run, with failures fixed
   since and to be run again: `lang-types-modules`, `api-analyses`, `api-params`, `api-session`, `book`, `guards-suite` and the proof
   ledger. Not run yet: `parity-behavior`, `parity-values`, `parity-twins`, the other targets of `piperine-parity`, the suites of the
   two analog crates and of `piperine-abi` after the last fixes, and `pytest` of the installed `piperine-python`.

## The refusal rows of the phase

`unswept_count.txt` is 290: 336 at the end of the first round of 7c, one row less by T324, 13 by
T325 and 32 by T326. Of the family `Structure` two
rows stay, neither of phase 7: `AnalogLetThroughTemplate` (GAPS L116) and `PortDefaultValue` (8a and 8b).
