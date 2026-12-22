# Phase 9 census (T359, COMPAT-01)

Phase 9 (9a to 9d) delivers the rows of "Changes to programs accepted today" whose phase cell in
`crates/piperine-language/tests/support/compat_ledger.tsv` is `9a`, `9b` or `9c`: the three warnings (9a), the lexical and
grammatical forms no production derives and the attribute forms and repeated quantity key (9b), and the global streams with
`(t, n)` in every record (9c).

This census is taken **ahead of phases 6 to 8** (the coordinator ran 9a and 9b first), over the tree of `sc-6-base`
(`4cad4106e`: `feature/spec-closure` with sub-phases 6a to 6c). T359 depends on T358 (the end of 8c), so **it must be retaken
when 8c lands**: phases 6d to 8 add tests and `std` sources, and each may write a form a row of this phase changes. The method
is the one of the earlier censuses, by reading: for each form a row changes, grep the tests of every crate, the root `tests/`
(the Book and the e2e twins), `examples/` and the `.msl` files of `std`. The suite is not run (this lane runs no cargo).

## Tests whose outcome changes, with their row

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `piperine-analog-solver/tests/assembly/assembly_watch.rs::an_infinite_cross_watch_fails_the_solve` | behaves-otherwise: a non-finite `cross` expression warns (`W0501`) (`9a`) | T367 | An infinite watch failed the solve (ABI §9.5); it now fires nothing and raises `W0501`. Renamed to `an_infinite_cross_watch_warns_and_never_fires` and re-pinned to the warning, its watch and its value |
| `piperine-parity/tests/source_values/fixes.rs::a_cross_over_a_nan_of_known_values_fails_the_solve` | the same row | T367 | A NaN of known values failed the transient; it now warns and completes. Renamed to `..._warns_and_the_run_goes_on` and re-pinned |
| `piperine-language/tests/msl/errors.rs::behavior_statements_in_a_module_body_are_e0404` | a commit of a tuple index in a module body is `E0900` "expected a place", not `E0404` (B.3.3 item 4) | T371 | `q.0 <- 1;` leaves the `E0404` list and is pinned by `diag01_ac4_q_0_1_written_among_items_module` |
| `piperine-transpile/src/print/digital/cross.rs` (unit test of the printed `cross` function) | the same row | T367 | The generated function writes the value as computed: the mapping of a NaN to `+∞` leaves it |

## Forms searched with no hit

- Uppercase radix prefixes, a prefixed literal with no digit, a `\u{}` of more than six digits or with a leading `_`, `(,)`,
  `1..=` with no bound, `S { a, .., }`, `flip flip`, a tuple index that is not canonical: no test, example, Book listing or
  `std` file writes one as a valid program.
- A trailing expression at the end of an `analog` or `digital` block: none.
- `#[doc("x")]`, `#[derive = "Repr"]`, a quantity key written twice: none.
- A cast to the same type (`W0101`) and an `in` port whose `= value` a connection discards (`W0301`) are warnings: no result
  and no exit status changes, so no test moves. `std` writes no cast to the same type.

## Rows of 9c (to retake with 9c)

The global streams and `(t, n)` rows move every record golden; T385 re-pins them once. They are not enumerated here.

No test of the head changes with no row, so COMPAT-01 AC 3 does not stop the phase.
