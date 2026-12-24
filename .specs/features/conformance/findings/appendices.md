# Findings of the lane `appendices`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.

## Contradictions in the specification (no silent wrong value)

- **B.2.2 rule 2 against B.2.1.** Rule 2 says `ddx`, `ac_stim` and `bound_step` stand in the `analog` block, written there, and that a body `let`, an operand, a
  reaction and the body of a `fn` admit at most `continuous` ("the `fn` row excludes a `ddx` ."). The paragraph under B.2.1 (SM-23, approved 2026-12-22) says
  rows 20 and 24 admit `linearized` and only row 22 refuses them. The row is cited to the tests of the B.2.1 behaviour; rule 2 should be reworded.
- **B.3.3 item 12 against §8.1.7.** Item 12 says `= expr` on a `port` is allowed only on a carrier the module drives; §8.1.7 also allows it on an `in` port
  (the value used when nothing connects it). The case tests the form both rules refuse (a port of a continuous nature, `E0311`).

## Not provable by a case

- **A.9 rule 2** (a byte order mark at the very start of a file is skipped). The toolchain does skip it (`piperine check` on a file with a BOM answers `ok`), but no
  test says so, and a case cannot hold one: the BOM would stand before the `//!` header. The row has no proof and the guard will name it. Wanted:
  a test in `crates/piperine-language/tests/msl/lexer.rs` named `a_byte_order_mark_at_the_start_is_skipped`, then cited by the row.
