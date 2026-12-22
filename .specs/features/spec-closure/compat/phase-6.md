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
- The `E0104` panics of a run (division by zero, a bound past the width) stay `E0104`.
