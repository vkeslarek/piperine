# Phase 8 census (T328, COMPAT-01)

Phase 8 (8a to 8c) delivers the rows of "Changes to programs accepted today" whose phase cell in
`crates/piperine-language/tests/support/compat_ledger.tsv` is `8a` or `8b`: an initial value on a body node that an ideal source
contradicts and `= value` on a continuous port or on a bundle port (`8a`), and a host `set` that fails a param's `where` in every
path (`8b`). The census reads the tasks of 8a to 8c against the tests of `987a57795`, the head this phase starts from. It is made
by reading, not by a run (the wave writes first and builds once): the method is the one of the earlier censuses, a grep of the
tests of every crate, the root `tests/`, `examples/`, `docs/book` and the `.msl` files of `std` for the forms a row changes (an
initial value on a node signal or a node port, `E0311`, `E0264`, `E0503`, `P0001` over an array of carriers or of nodes, an array
of a resolved nature, `Option::expect`, a host `set` beside a `where`), each hit read against its row. The ledger has a row for
each program accepted on `main` that stops being accepted; no such program was found with no row, so COMPAT-01 AC 3 does not stop
the phase. The last section lists what the build lane confirms by a run.

## Tests whose outcome changes, with their row

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `types_analog/natures.rs` (`signal b: bool`), `elab_analog/operators.rs` (`signal q: f64` and the `f64` port beside it) | refused-after: a signal of a type that is no nature | T821 | Both are written with `Bit`; what each asserts is unchanged. No `std` file, example, Book listing or model of `origin/sm-merge` declares such a signal |
| `types_analog/positions.rs:822 to 831`, `types_modules/results.rs:39` (`= value` on a value input, `E0311`) | refused-after: `= value` on a continuous port or on a bundle port | T341 | Refused before and after with the same code and span; the message is the only text that may move, and none is pinned |
| `types_modules/structure.rs`, `types_carriers/carriers.rs:162` (an initial value of a node signal that is no `f64`, or that probes) | refused-after: an initial value on a body node that an ideal source contradicts | T341 | Not touched: these are type and stage faults of the value (`E0181`, `E0210`), reported before any run |

## Tests whose outcome changes with no row (refused on `main`, legal or another code after)

A program refused today that becomes legal is not one COMPAT-01 AC 3 stops the phase for (it speaks of a program accepted on
`main`). Each test below pins a refusal the phase removes, and is re-pinned exactly by the task named.

| Test | What changes | Task |
| --- | --- | --- |
| `types_carriers/carrier_arrays.rs:142` (`bits <- [true; 4];`, `P0001` "name an element") | the commit of a whole array is accepted, one commit per element (OWN-01 AC 5) | T338 |
| `types_carriers/carrier_arrays.rs:251 to 257` (a definition of a whole array or of a sub-array, one `P0001`) | the definition is accepted, one drive per element; the value `x`, a `bool`, is `E0337` | T338 |
| `elab_digital/carrier_arrays.rs` (an initial value of a nested array written other than `[x; K]`, a delayed definition of an element) | accepted, element by element | T338, T339 |
| `api/tests/session/operating_point_lets.rs:233` (`let first = bus[0];`, `P0001` naming H20) | the operating-point variable is written | T338 |
| `tests/refusals.rs` (`family_sums`, the unnamed row `TargetThatIsNotCarrierOfThis`, the unswept count) | the `Digital` family is empty | T338, T343, T810 |
| `types_modules/ports.rs` (`D([[a, b], [b, a]])`, two `P0001`) | the nested literal connects its nodes row by row | T343 |
| `types_modules/subset.rs` (an operand of module type, `P0001`) | `E0187`; the row leaves the table and the test is `elab_digital/digital_forms.rs` | T343 |
| a loop, an assigned `let` in one or a closure in the value of a definition (`P0001`, "a `let` inside a definition") | the definition runs | T343 |
| `signal b: [Bit<u8>; n] = [0; 2];` with `n = 3` (accepted, every element 0) | `E0210`: the two lengths differ once `n` folds (a fault the elaborator let pass) | T343 |
| `Digital ArrayOfResolvedCarriers` (`P0001`, "an array of resolved carriers"; L110 in the `GAPS.md` of `main`, opened by `mcu-cosim`; the L110 of this branch is another gap) | the design runs: one net per element, named `pin[0]`; the row of `main` goes at the merge | T810 |
| two definitions of different fields of one carrier (`st.n = x; st.m = y;`, `E0335` or `E0338`), and a definition of one field beside others that keep the initial value | they compose (§8.2.20); a field no definition names and no value starts is `E0187` | T811 |
| a module that only reaches a resolved carrier it never writes itself, and whose parent drives it through `inst.name` | the module no longer holds a drive of its own at the `Default` of the drive type | T810 |

## Rows with no test of the head

- An initial value on a body node that an ideal source contradicts: no test, listing, example or twin writes one. The node of
  each `signal n: Electrical = x;` in the tree (`tests/e2e/twins/tran_dq.msl`, `examples/rc`, `docs/book/content.html`,
  `piperine-parity/tests/{landings,structure}`, `piperine-cli/tests/projects`) is reached from its source through a resistor, a
  diode or a switch, or only by a capacitor, so no loop of potential contributions holds it.
- `= value` on a continuous port or on a bundle port: `P0001` or `E0264` today by the port's kind; no accepted program writes it.
- A host `set` that fails a param's `where`: counted by 8b, whose tasks (T347, T348) rewrite the host paths.

## Not a change

- `Option::expect` leaves `std` in 6c (T257), its text in 8a; no `.msl` file, listing or fixture calls it. The `.expect(` of the
  Rust tests is Rust's own.
- `types_carriers/carrier_arrays.rs:66, 67` (`fn f(a: [Bit; 8])`, `let x: [Bit; 2]`: `P0001`): a reference to an array of
  carriers as a function parameter or a `let` type is no row of the `Digital` family and stays as it is.
- `E0221`, `E0222`, `E0223`, `E0310`, `E0338` in the tests listed by a grep of the codes: the rules move to one owner (T336)
  with their messages; no code, span or pinned text moves.

## What the build lane confirms by a run

1. The full suite of `lang-types-carriers`, `lang-elab-digital`, `lang-elab-structure`, `lang-types-analog`, `lang-types-modules`,
   `api-session`, `api-analyses`, `api-params` and the Book: the tests that fail are those of the tables above, re-pinned.
2. The transients of the twins and examples named under the first row with no test keep their results: `E0503` for a contradicted
   initial value is raised for none of them.
3. The generated source of a design with no array commit or definition is byte-equal to that of the base (the compile cache hits).

## Part VIII before T348 (T335)

Read at the head of this lane: `docs/spec/part_viii_host.md` holds one row `E0802`, the one of `main` ("a `set` gives a value of
the wrong type, or one that fails the param's `where`"). It does not hold the sentence the amendment writes for §23.1 rule 6 (a
`set` re-checks every `where` it reaches, the leaf of a composite param and the `where` of a module included), which lands with T348, the task that raises it. The only text of Part VIII that lands in 8a is §23.1 rule 9, with T340.

## 8b and 8c as landed (lane sc-8b, read, not run)

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `api/tests/host/composites.rs::a_host_sets_a_composite_param_by_leaf_and_checks_its_where` | refused-after: a host `set` that fails a param's `where`, in every path | T348 | a leaf write that fails the composite's `where` is `E0802`, where it was `E0317` |
| `lang-elab-values` (`option` rows, `an_expect_of_a_none_says_its_message_at_elaboration`), `lang-types-patterns`, `parity` `source_stdlib::catalogue` | removed: `Option::expect` | T350, T352 | the tests of `expect` are gone or call `unwrap` |
| `types_analog/stages.rs::the_position_table_is_the_spec_table` | none (no program changes) | T346 | row 11 of T1 names `E0231` |

A module `where` that reads a param and is false for a `--param` or a host `set` was judged by nothing after elaboration,
and is `E0802` now: its row is in "Changes to programs accepted today" and in the ledger (8b). A module with a param
`where` and nothing else to run had no device and was judged by no `set`; it runs now (same row of 8b as the host `set`).

The params written together are judged together (§23.1 rule 6), so a table of `--param` entries that passes through an
invalid state and ends valid is accepted now: `analyses.rs::a_where_holds_at_equality_and_reads_the_other_params` and
`commands/options.rs::a_param_is_checked_at_equality_and_against_the_others` move that table from refused to accepted.
No program accepted before is refused by it.

Close of the phase (T358, read, not run): every `8a` and `8b` row of the ledger names a test, the two silent changes of 8a
(an initial value of another length once a param folds; a resolved reach that holds no drive) have a row each, the
refusal rows of the `Digital` family are gone (T343: 338 rows) and `unswept_count.txt` holds 309.
