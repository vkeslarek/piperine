# Findings of the lane values-1 (§1 to §2)

No silent wrong value was seen. Each program below is a case of `crates/piperine-conformance/cases/values_1/`, written as the rule says.

## 0. SILENT WRONG VALUE: an or-pattern binds the names of its last alternative (§1.6.8, §1.6.13)

Found by the review of the ledger. Fix in progress.

- **Program:** `1.6-or-patterns.msl`, `match (1u8, 5u8) { (1, x) | (x, 2) => x, _ => 77 }`.
- **Rule:** the pattern matches when one alternative matches, and the name holds the part that alternative matched: 5. With `(x, _) | (_, x)` on `(1, 2)` the left alternative is tried first: 1.
- **Seen:** 1 where only the first alternative matches. Over an `Option` (same file) and an enum (`1.6-or-patterns-enum.msl`) the run stops with `E0105`, "the value is not the variant".

## 1. `i1::MIN` and `i1::MAX` do not elaborate (§1.1.2, §1.1.9)

- **Program:** `1.1-narrowest.msl`, `require("1.1.2", i1::MIN == -1i1 && i1::MAX == 0i1)`.
- **Rule:** `Int<N>` holds `-2^(N-1)` to `2^(N-1) - 1` for every `N >= 1`; the integer types declare `MIN` and `MAX`.
- **Seen:** `E0909` twice, inside `std` (`numbers.msl`): `MIN = 1 << (N - 1)` and `MAX = !(1 << (N - 1))` write a literal `1` that `i1` does not hold.

## 2. A node chosen by the run is refused when a `let` names it (§1.4.7)

- **Program:** `1.4-node-named-by-let.msl`, `let y = if v(x) > 4.0 { x } else { p }; v(o) +> v(y);`.
- **Rule:** a `let` bound to a node names that node; a node chosen by a run-time selector is legal wherever its leaf is, and `E0133` only where structure is made from more than one leaf. A probe makes no structure.
- **Seen:** `E0133` at the `if`. The same choice written inside the probe is accepted. The test
  `piperine-language/elab_structure::handles::a_node_chosen_at_run_time_is_e0133_not_an_elaboration_refusal` asserts the refusal, so the rule's text and that test disagree: one of the two is wrong.

## 3. Arrays and tuples have no `encode` (§2, the layout table)

- **Program:** `2-arrays.msl`, `[1u2, 2u2].encode()` and `(1u2, true).encode()`.
- **Rule:** the table of §2 lists `[T; N]` and tuples among the built-in layouts of `Repr`, whose trait has `encode`.
- **Seen:** `E0161`, "`[u2; 2]` has no such method"; `std` writes `impl Repr` for `bool`, `UInt`, `Int` and `Float` only (Part VII §22). Either `std` lacks the two impls or §2 must say they are carried without the trait's methods.

`std` gives arrays and tuples no `Repr` at all: the trait path `Repr::decode([1u2, 2u2].encode())` expected as `Option<[u2; 2]>` is `E0187`, "does not implement `Repr`" (`2-arrays.msl`, which also holds the §2 items 2/4 and 2/11 for these two kinds).

## 4. A `const` that panics and is never read is accepted (§1 rule 11, §3.9.7)

- **Program:** `1-unused-const-panic.msl`, `const BAD: u8 = XS[2];` with `XS: [u8; 2]`.
- **Rule:** a panic while a const expression is evaluated is `E0104`; a `const` names a value fixed at elaboration.
- **Seen:** no diagnostic. Read by a carrier's initial value the same `const` is `E0104`.

## Minor: one mistake, two diagnostics

`!a` on an `f64` gives `E0180` at 5:23 and 5:24 (`1.5-not-on-float.msl`); `"a" + "b"` gives two `E0180` (`1-new-string.msl`); a struct expression in the head of an `if` gives two `E0900` (`1.5-struct-in-head.msl`). Each case expects the one diagnostic of its one mistake, so the three are red.

## Diagnostic positions: left open by the specification

§0.3 rule 4 says a diagnostic **MUST** identify the source location; no rule says which token. Where the reference implementation points at another reasonable token than the lane first marked, the case's `line:column` is the implementation's: the type argument of `Bit<str>` and `Bit<Analysis>` (not `Bit`), the start of `[u8]`, the field type of a self-containing struct, the end of the generic list read after `as u8`, the pattern that binds a name twice, the field type of a derive over `str`, the operand of `as` in `W0101`, the argument of `need` in the closure bound, the two refused array lengths and the constant of a self-dependent length. These columns are not derived from a rule.
