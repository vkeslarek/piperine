# Findings of the lane `structure`

Silent wrong values first. None so far.

## Toolchain differs from the rule

- **§8.1.2 (`E0452` position).** `cases/structure/delay_max_presence_from_a_probe_refused.msl`: `delay(a, 1n, max: if v(a) > 0.0 { Some(2n) } else { None })`. The rule says `E0452` "at the `td`" (col of `1n`, 36); seen `E0452` at the `max` expression (col 45). Low. May move with `live-param-defaults`.
- **§8.1.16 (module never placed).** `module Cell(p: Electrical) { a: f64 = b; b: f64 = 1.0; }` with no placement: `piperine check` accepts; the rule says `E0321`. It is `E0321` once placed (the case places it). Low. Same for `a: f64 = a`.

## Contradictions in the specification

- **§8 rule 4 / §8 errors against §8.1.1.** A `where` after the port list that is false: the table of §8 says `E0304` ("is false, or is not a bool expression"); §8.1.1 says "`E0304` when it is not, false at elaboration `E0317`". The binary gives `E0304`; the case follows the table of §8. Proposal: §8.1.1 says `E0304` for both.

## Rules that may move with `live-param-defaults`

§8.1.2, §8.1.16, §8.1.17, §8.1.23, §8.2.8.
