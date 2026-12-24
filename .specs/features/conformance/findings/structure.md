# Findings of the lane `structure`

No silent wrong value was seen.

## Toolchain differs from the rule

- **§8.1.2 (`E0452` position).** `cases/structure/delay_max_presence_from_a_probe_refused.msl`: `delay(a, 1n, max: if v(a) > 0.0 { Some(2n) } else { None })`. The rule says `E0452` "at the `td`" (col of `1n`, 36); seen `E0452` at the `max` expression (col 45). Low. May move with `live-param-defaults`.
- **§8.1.16 (module never placed).** `module Cell(p: Electrical) { a: f64 = b; b: f64 = 1.0; }` with no placement: `piperine check` accepts; the rule says `E0321`. It is `E0321` once placed (the case places it). Low. Same for `a: f64 = a`.

- **§8.2.24 / §8.2.7 (internal error).** `cases/structure/item_of_an_untaken_arm_refused.msl` and `item_of_a_taken_arm_accept.msl`: `fitted: bool; if fitted { signal q: Bit = false; } signal y: Bit; y = q;`. Rule: `E0342` when the arm is not elaborated, accepted when it is. Seen: `P0004` "a node or a port read as a value reached lowering" in both. Medium.
- **§8.2.14 (pattern on a placement with a result).** `let (x, y) = Pair(1.0);` with `Pair(x: f64) -> (f64, f64)` is accepted; the rule says the pattern **MUST** be an identifier (`E0180`). `cases/structure/placement_name_in_a_pattern_refused.msl` fails on it until commit `bb25daad9` (branch `sc-conformance-structure-fixes`) is merged. That commit rewords §8.2.14 and adds an errors-table row, so the fingerprint of the `8.2.14` row is stale after the merge and has to be taken again. Medium.
- **§8.4.8 (public param through a template param, in a definition).** `signal s: Bit<f64>; s = c.k;` with `c = cell(a)`, `cell: C`, and `k` a `pub` param of the bound module is `E0336` ("reads `cell` through `c`, continuous"). The same read of a concretely typed `cell: Cell` is accepted. `param_through_a_template_param_in_a_definition_accept.msl`. Medium (a legal program refused).
- **§8.4.8 (read with no context type).** `let t = c.k;` that nothing reads is accepted; the Resolution says `E0181`. `item_through_a_template_param_in_an_unread_let_refused.msl`. Low. The other two forms of the Resolution hold (`E0181` on a method receiver, `E0180` on a wrong instantiation).
- **§8.4.5 (`Fn(P)` and an `out` port).** `module Holder<C: Fn(Bit<u32>)>(out y: Bit<u32>) { cell: C; let c = cell(y); }` with `cell: Cell { }`, `Cell(out y: Bit<u32>)`, is `E0187` "`y` has no initial value": the placement through `C` is not counted as the driver of `y`. `Fn(P)` has no syntax to say `out` (B: `path '(' type,* ')'`), though §8.4.5 matches "types and directions". No case pins it. Medium; the text has a part too.
- **§8.6.4 (`E0321`).** `alias A = Cell { r: r };` is `E0161` (no name `r`); the rule says a namespace has no params, so a bound value never reads one (`E0321`). `alias_value_reads_a_param_refused.msl`. Low.
- **§8.3.11 / A.6 (diagnostic twice).** `if Gain(v(a)) { k: 2.0 } > 0.0 {` gives `E0900` twice (the `:` and a second one). The case pins the first alone, so it fails. Low.

- **§8.4.3 / §3.8.7 (generic argument from a param block).** `module Cell<T: Repr>(a: Electrical) { seed: T; }` with `let t = Cell { seed: 3u16 };` (and the placement `Cell(n) { seed: 3u16 }`) is `E0181`; §8.4.3 says a template names its arguments "or lets them be inferred". `cases/structure/template_names_or_infers_its_arguments_accept.msl` fails on it. Medium (a legal program refused). Whether a param block counts as an argument of §3.8.7 is for the specification to say.

## Contradictions in the specification

- **§8 rule 4 / §8 errors against §8.1.1.** A `where` after the port list that is false: the table of §8 says `E0304` ("is false, or is not a bool expression"); §8.1.1 says "`E0304` when it is not, false at elaboration `E0317`". The binary gives `E0304`; the case follows the table of §8. Proposal: §8.1.1 says `E0304` for both.

- **§8.2.8 against Appendix B.2.1 row 8.** A bound param value that reads a value of the run (`Cell(n) { k: c.width }`, `width` a signal of `c`): §8.2.8 says `E0188` for "rows 1 and 8", row 8 of B.2.1 says `E0321`; the binary gives `E0321`. The case uses row 1 (a const generic argument, `E0188`). Proposal: §8.2.8 names `E0321` for row 8.
- **Note 8.2/2 against §8.2.8** (a `pub` item of an instance with a result). The binary reads `c.k`. Left open: the text waits for the user.

## Columns

Each refusal code is the rule's. Where the rule names no position, the column is the construct the rule names, checked by hand against the source; for `instance_params_that_need_each_other_refused` and `feedback_over_two_names_without_an_unknown_refused` (which member of the cycle), `initial_value_by_a_module_without_the_drive_refused`, `commit_to_a_consumed_bundle_field_refused`, `lacking_item_through_a_template_refused`, `parent_drives_a_private_carrier_refused` and `instance_value_of_the_run_as_a_constant_refused` it was settled after seeing the caret of `check`.

## Rules that may move with `live-param-defaults`

§8.1.2, §8.1.16, §8.1.17, §8.1.23, §8.2.8.

## Rows that stay open

- **note 8.2/2**: see above.
- **9/4**: a `set` during a run is proved to recompute and to fire `p.changed()`. No test shows that signals and instance state are kept, that the initial value is not committed again, or that an armed `at` time is recomputed; a case cannot `set` during a run.
- **8.5.12**: no test shows that the descriptor gets `temperature` and `m`.
- **8.5.14**: the cited test runs a transient only; no `op` or `dc` of a cosim instance asks for a time. A case cannot build a library.
- **8.5.16**: bytes in and out, `X` and `Z` are proved; a port that may be absent (`Option`) is not.
- **8.2.8**: "never contributes to a child's branch" has no refusal proof; no form of the language names a child's branch.
- **8.5.13**: `extern "osdi"` is not implemented (`L33`). **9/5**: gradients are not implemented (`H8`).

## Citations of rows of other lanes

`8.3.15`, `8.3.17`, `8.2.31` and `note 8.2/12` cite `17.2/3`, `16.2/1`, `16.1/1`, `16.1/3` and `A.1/6`, which the lanes `execution` and `appendices` fill: the ledger guard needs those files merged.
