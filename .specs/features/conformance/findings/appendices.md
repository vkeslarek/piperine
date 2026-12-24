# Findings of the lane `appendices`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.

## Contradictions in the specification (no silent wrong value)

- **B.2.2 rule 2 against B.2.1.** Rule 2 says `ddx`, `ac_stim` and `bound_step` stand in the `analog` block, written there, and that a body `let`, an operand, a
  reaction and the body of a `fn` admit at most `continuous` ("the `fn` row excludes a `ddx` ."). The paragraph under B.2.1 (SM-23, approved 2026-12-22) says
  rows 20 and 24 admit `linearized` and only row 22 refuses them. The row is cited to the tests of the B.2.1 behaviour; rule 2 should be reworded.
- **B.3.3 item 12 against §8.1.7.** Item 12 says `= expr` on a `port` is allowed only on a carrier the module drives; §8.1.7 also allows it on an `in` port
  (the value used when nothing connects it). The case tests the form both rules refuse (a port of a continuous nature, `E0311`).

- **B.3.7 reading rule 11 against B.3.2 and §12 rule 2.** Rule 11 says `signal` and `on` are items of a module body and of a `digital` block. The production
  `digital_item ::= reaction | gen<digital_item>` of B.3.2 has no `signal`, a module body takes no `on`, and §12 rule 2 refuses a `signal` in a `digital` block
  (`E0434`, which the toolchain reports). The case follows B.3.2: `signal` in the module body, `on` in the `digital` block.

## Appendix H: the binary differs from the rule (no silent wrong value)

- **High. H.10 rule 5: the path form of an operator on a number is an internal error.** `case:appendices/h10_path_form_on_a_number_accepted.msl`:
  `signal two: Bit<u8> = 2;` and, in a reaction, `require("x", Add::add(two, 3u8) == two + 3u8);`. Expected: accepted. Seen: `P0004 internal error: a
  function without a body reached lowering` (`numbers.msl`, the `extern "intrinsic" fn add` of `UInt<N>`).
- **Medium. H.10 rule 5: a negation whose `Out` is another type is refused under an expected type.** `case:appendices/h10_negation_with_another_out_accepted.msl`:
  `impl Neg<u8> for Grams` and `k: u8 = -Grams { count: 2u8 };`. Expected: accepted, as `Neg::neg(..)` is (it is). Seen: `E0180 expected u8, found struct Grams` at the
  operand: the expected type of the result is pushed into the operand.
- **Low. H.7 rule 3: `rev` on a filtered iterator is `E0161`, not `E0180`.** `case:appendices/h7_rev_of_filter_refused.msl`:
  `[1u8, 2u8].iter().filter(|v| v > 1u8).rev()`. Expected: `E0180` naming the missing impl. Seen: `E0161 no method `rev` on `Iterator<u8>``.

## After review C (repair)

- **H.8 rules 2 and 3: the derive gives another code than the written `impl`.** `case:appendices/h8_eq_without_partial_eq_refused.msl` and
  `h8_partial_ord_without_partial_eq_refused.msl`: `#[derive(Eq)]` / `#[derive(PartialOrd)]` without `PartialEq`. Expected: `E0187`
  (§3.7.3). Seen: `E0180`. The cases are red until the compiler follows (queue item 18).
- **§21: the host's metadata holds no doc comment.** The table of §21 lists the `///` of a param and of an alias, and A.4 rule 2 makes the
  docs of a quantity and of a reaction metadata; `crates/piperine-api/src/metadata.rs` has no field for any of them. `A.4/2` holds the kept
  text only.
- **Codes the text does not give**, not pinned: a param block on a function call (B.3.3 item 9), `derive(Eq)` over a float field (H.8),
  `sum` over a type without `Add` (H.7 rule 3), the `fourier` cause of `P0010`. Questions 23, 41 and 42 of the amendments page.
