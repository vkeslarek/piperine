# Phase 4 census (T118, COMPAT-01)

Phase 4 (4a to 4h) delivers the rows of "Changes to programs accepted today" whose phase cell in
`crates/piperine-language/tests/support/compat_ledger.tsv` is `4c`, `4d`, `4e`, `4f`, `4g` (and the `4c;4e`, `4c;6f;7a` rows, whose
phase 4 part is the one counted here). The census reads the tasks T127 to T200 and T465 to T475, T502 to T504 against the tests of
the head of phase 3 (`cbac4bdf9`, the base of sub-phase 4a). The method is the one of the earlier censuses: for each form a row
changes, grep the tests of every crate, the root `tests/` (the Book and the e2e twins), `examples/` and the `.msl` fixtures for the
form (an item named `gnd`, a `nature` with a body, `Q`/`K_B`/`EPS0`, a method named `changed`/`prev`, a constant or a trait impl on
a nature or a bundle, an inherent `impl` on a prelude nature, `()` as a field, `T?`), and read each hit against the row.
Every row below has its row in the ledger already (the rows were added when the specification was amended); no test changes with
no row, so COMPAT-01 AC 3 does not stop the phase.

## Tests whose outcome changes, with their row

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `types_generics/traits.rs::a_method_named_like_a_carrier_method_is_e0131` | legal-after: a function named `changed`, `prev`, `others` or `inflow` in any `impl` | T156 | The four `E0131` become no finding; the test is re-pinned to the new rule (the method is accepted, the carrier method is still called by path) |
| `types_carriers/handles.rs::a_carrier_method_call_follows_the_lookup_order` | the same row (last assertion, a project `prev` on `impl Bit` is `E0131`); refused-after: an inherent `impl` on a nature of another crate (`impl Electrical`, `impl Bit`, `impl Bit<f64>` in a user file) | T156, T166 | The `E0131` assertion changes with the first row. The seven `clean(..)` snippets with `impl Electrical { .. }` and `impl Bit { .. }` become refusals of the second row (T166) (the author writes a trait of the crate and implements it for the nature; the trait impl snippet with `impl Describe for Thermal` stays) |
| `types_carriers/handles.rs`, the `impl Thermal { fn celsius .. }` snippet at line 20 | refused-after: an inherent `impl` on a nature of another crate | T166 | Refused after; re-written with a trait |
| `elab_structure/handles.rs::a_handle_call_lowers_to_its_written_out_body` | the same row (`impl Thermal { fn celsius(self) .. }` is the spec's example the row names) | T166 | The `items` text is re-written with a trait; the expected IR is unchanged |
| `types_generics/traits.rs::a_non_function_item_in_an_impl_on_a_nature_is_e0132` | legal-after: a constant or a trait `impl` on a nature or a bundle | T166 | `E0132` (a constant on `impl E` and on `impl Bn`) is retired with T166; the two snippets elaborate. The test is re-pinned |
| `types_generics/traits.rs::impl_trait_for_a_bundle_is_e0134` | the same row | T166, T167 | `E0134` is retired; the trait impl for a bundle checks |
| `types_carriers/bundles.rs::a_trait_is_not_implemented_for_a_bundle` | the same row | T166, T167 | The refusal `E0134` becomes the accepted impl; re-pinned |
| `std/library.rs` (the `constants` reads at 227 to 243, the set of names at 731 and the list at 888), `std/excerpts.rs::prelude_items_outside_part_seven_are_shown_pub` (the names `Q`, `K_B`, `EPS0`, `E`) | removed: the prelude constants `Q`, `K_B`, `EPS0` and `E` | T465, T466 | The names read are `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `ELECTRIC_CONSTANT`, `EULER_NUMBER`; each value is the same number (no expected value moves) |
| `std/spice.rs` (the constants of `std::spice::constants`: `PI`, `EULER_NUMBER`, `ROOT_TWO`, `LOG10_E`, `LOG2_E`, `SPEED_OF_LIGHT`, `CELSIUS_TO_KELVIN`) | removed: `std::spice::constants::{PI, ..}` read from `std` | T467 | The module keeps ngspice's digits only; the tests that read the removed names read `std`'s |
| `tests/book/language.rs` (`language~9273ae3d`, `emit("r", q: Q, kb: K_B, eps0: EPS0, pi: PI, e: E, ..)`), `tests/book/core_std.rs` (core-std#2, `K_B * 300.0 / Q`), `tests/book/analog.rs` (analog#15, `K_B`) | removed: the prelude constants `Q`, `K_B`, `EPS0`, `E` | T466 | The listings are edited (R-14: a Book listing that uses a form a phase removes is edited in that phase); the prose decisions and the Book review are phase 11 |
| `tests/e2e/twins/noise_diode.msl` (`Q`), `noise_rc.msl`, `noise_switch.msl` (`K_B`), `tests/e2e/twins/devices.msl` (header text), `crates/piperine-parity/tests/operators/noise.msl` (`K_B`) | removed: the prelude constants | T466 | Renamed to the full-word constants; the twins' numbers do not move (the same value) |
| every `nature` with a body in `crates/piperine-language/tests/` (`types_analog/natures.rs`, `pom/*.rs`, `msl/parser.rs`, `msl/errors.rs`, `types_generics/templates.rs`, `elab_analog/natures.rs`, `std/library.rs`, `types_modules/*.rs`, ..), `crates/piperine-parity/tests/**/*.msl`, `crates/piperine-api/tests/session/natures.rs`, `crates/piperine-plan/tests/circuit/fusion_candidates.rs`, `tests/book/welcome.rs`, `tests/e2e/`, `examples/`, `docs/pom` | removed: a `nature` declared with fields and the keys `access:`, `units:`, `abstol:` | T468 to T474 | About 120 declarations in some 45 files become `nature N;` with impls (T473); T474 refuses the body. No assertion is weakened and no expected number moves; the tests of the parser that pin the body form (`msl/parser.rs`, `msl/errors.rs`, `msl/print.rs`) are re-pinned to the bodiless form and to the refusal |
| `types_analog/natures.rs` and `types_generics/templates.rs` tests on a generic over `N: Nature` that probes (`potential(n)`, `Short<N: Nature>`) | refused-after: a probe or a carrier method on a value of type `N: Nature` in a generic module | T475 | The bound is `Continuous`, `Conservative`, `Potential<Q>`, `Flow<Q>` or `Discrete<V>`; `elab_structure/handles.rs` (`fn generic<N: Nature>(n: N) -> f64 { potential(n) }`) and `crates/piperine-parity/tests/generics/short.msl` are the programs to re-bound |
| `std_declarations.rs::section_19_rule_11_field_types_are_repr_types_or_str` (the `()` arm, `E0606`, and `without_repr` listing `()`) and `named_variadics.rs` (`note(1.0, u: ())` is `E0606`) | legal-after: `()` as a record field, as a carried type and as a field of a `#[derive(Repr)]` struct | T194 | The unit value is a record field; the `E0606` and `E0112` pins for `()` are re-pinned. `types_patterns/control.rs` and `types_values/value_semantics.rs` tests of `E0112`/`E0110` for other types stay |

## Tests whose outcome changes with no row (COMPAT-01 AC 3: the phase stops, the user rules)

None found.

## Rows with no test of the head that pins them

- A port, a signal, a `let`, a param, a function or closure parameter, a loop variable or a pattern binding named `gnd` (T149): no
  test, example, `.msl` fixture or Book listing declares one (the `gnd` of the Rust tests is a Rust variable, `let gnd = b.ground()`).
- A named argument in a call of a closure (T169 to T172): no test passes one.
- Two traits that both give a method to one receiver, with the new operator trait names (T154, T177): no user trait of the tests
  names `add`, `sub`, `mul`, `div`, `rem`, `neg`, `lt`, `le`, `gt`, `ge`, `cast`, `logical_or`, `logical_and`, `branch`, `omitted`
  or `lift`.
- An inherent `impl T {}` outside `T`'s crate or on a built-in type other than a nature, `impl Nature for T`, a repeated generic
  name, a private field read from outside, two overlapping inherent `impl`s (T155, T165 to T168): none of the tests of the head
  pins one (the nature cases are above).
- `Tr::f(c)` on a carrier whose nature and value both implement `Tr` (T152): no test of the head (`traits.rs:219` calls a trait
  item by path on a value only).
- `T?` as a type (T130) and a model's own `LogicalOr`, `LogicalAnd`, `Try`, `Omittable` or `Lift` (T184, T187): no test pins the
  parse error of `T?`, and no test implements one of these traits.
- Natures connected by the spelling of a quantity name (T164): no test of the head connects two natures that way.

## Not a change

- Every probe call (`v(a, b)`, `i(p, n)`, `temp(t)`) is written as today and reads the same value (the "not a change" row of 4c).
- The Book's event listings (T185), the buck, the twins and every ngspice parity number are the same before and after: the
  operators become trait calls with the same lowering (T196 to T199 hold the forms on today's lowering).
- The tests of `E0112`/`E0110` for types other than `()` (`types_patterns/aggregates.rs`, `types_values/value_semantics.rs`,
  `types_generics/templates.rs`, `types_carriers/carriers.rs`) stay.
