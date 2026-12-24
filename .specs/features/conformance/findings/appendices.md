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
