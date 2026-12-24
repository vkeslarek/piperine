# Findings of the lane `structure`

No silent wrong value was seen.

## Toolchain differs from the rule

- **§8.1.2 (`E0452` position).** `cases/structure/delay_max_presence_from_a_probe_refused.msl`: `delay(a, 1n, max: if v(a) > 0.0 { Some(2n) } else { None })`. The rule says `E0452` "at the `td`" (col of `1n`, 36); seen `E0452` at the `max` expression (col 45). Low. May move with `live-param-defaults`.
- **§8.1.16 (module never placed).** `module Cell(p: Electrical) { a: f64 = b; b: f64 = 1.0; }` with no placement: `piperine check` accepts; the rule says `E0321`. It is `E0321` once placed (the case places it). Low. Same for `a: f64 = a`.

- **§8.2.24 / §8.2.7 (internal error).** `cases/structure/item_of_an_untaken_arm_refused.msl` and `item_of_a_taken_arm_accept.msl`: `fitted: bool; if fitted { signal q: Bit = false; } signal y: Bit; y = q;`. Rule: `E0342` when the arm is not elaborated, accepted when it is. Seen: `P0004` "a node or a port read as a value reached lowering" in both. Medium.
- **§8.2.14 (pattern on a placement with a result).** `let (x, y) = Pair(1.0);` with `Pair(x: f64) -> (f64, f64)` is accepted; the rule says the pattern **MUST** be an identifier. The rule names no code and the table of §8.2 has none, so the case holds the no-result variant only. Medium.

- **§8.4.3 / §3.8.7 (generic argument from a param block).** `module Cell<T: Repr>(a: Electrical) { seed: T; }` with `let t = Cell { seed: 3u16 };` (and the placement `Cell(n) { seed: 3u16 }`) is `E0181`; §8.4.3 says a template names its arguments "or lets them be inferred". `cases/structure/template_names_or_infers_its_arguments_accept.msl` fails on it. Medium (a legal program refused). Whether a param block counts as an argument of §3.8.7 is for the specification to say.

## Contradictions in the specification

- **§8 rule 4 / §8 errors against §8.1.1.** A `where` after the port list that is false: the table of §8 says `E0304` ("is false, or is not a bool expression"); §8.1.1 says "`E0304` when it is not, false at elaboration `E0317`". The binary gives `E0304`; the case follows the table of §8. Proposal: §8.1.1 says `E0304` for both.

## Rules that may move with `live-param-defaults`

§8.1.2, §8.1.16, §8.1.17, §8.1.23, §8.2.8.

## Rows whose proof covers part of the rule

- **9/4**: no test shows that `p.changed()` fires on a host `set` of a param (step 3 of the rule); the cited test proves the recomputation. A case cannot do a host `set` during a run.
- **8.5.13**: `extern "osdi"` is not implemented; the row is behind `L33`. **9/5**: gradients are not implemented; the row is behind `H8`.
- **8.5.2**: the run's `multiplicity` comes through the two cited tests; a case has no `simparam` key.
