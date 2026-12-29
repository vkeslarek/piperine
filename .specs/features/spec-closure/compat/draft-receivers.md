# The receiver of every section of the amendment drafts

Written by the phase 0 fix, round 3 (R3-2), from a sweep of every entry of every draft of `amendment/` but
`a4-devices-and-instances.md` (amendment A4, decided after phase 0 closed; its rows are the last table below, added when A4 was applied on 2026-12-11) and `review.md` (the review of T21, no text of its own).
Each row names a section, or one sentence or row of it, and either **landed** (in `docs/` today, backed by the code on the
branch, with the task that landed it) or the **one** task whose What lands it, held back from phase 0. A section split
between tasks names each part once. This table is the one list; the design's "Spec amendment plan" summarises it by phase,
and each draft's "Lands in" line points here. "landed (no change)" is an entry the draft restates as `docs/` already reads.

`principles.md` (P1 to P5, T1 to T3, the twelve exceptions (thirteen before A4), the grammar items, the definitions, the code map) states no text
of its own: each statement lands through the section its *Lands in* names, which is a row below. T1 lands as B.2.1 (T206).
`d3-cross-tolerances.md` settles D-3; its rows are below.

Counts (a4-devices-and-instances.md 42, in its own table at the end): part_i_values.md 84, part_ii_carriers.md 30, part_iii_structure.md 45, part_iv_behavior.md 89, part_v_execution.md 27, part_vi_io.md 49, d3-cross-tolerances.md 4, part_vii_stdlib.md 26, part_viii_host.md 10, appendix_a_lexical.md 20, appendix_b_grammar.md 39, appendix_c_implementation.md 13, appendix_g_scope.md 29, appendix_h_library.md 24, abi.md 21, index.md 22, galleries.md 6; 538 rows.

## `part_i_values.md`

| Section | Receiver |
| --- | --- |
| §1 rule 11 (adds a sentence) | T119 |
| §1 Errors row E0106 (new) | T232 |
| §1.1.5 (replaces the second and third sentences) | T119 |
| §1.1.9 (new) | T119 |
| §1.1 Resolution (replaces first sentence of the Resolution after §1.1.8) | T119 |
| §1.2.3 (replaces the second sentence) | T112 (all but the self-dependence sentence); T244 (that sentence) |
| §1.2.4 (replaces the second sentence) | T112 |
| §1.2.8 (replaces) | T119 |
| §1.2.9 (replaces) | T232 |
| §1.2.10 (adds) | T232 |
| §1.2.12 (replaces) | T119 |
| §1.2.15 (new) | T119 |
| §1.2 Resolution (blockquote, replaces the last sentence) | T119 |
| §1.3.7 (replaces) | T119 |
| §1.3.10 (replaces) | T119 |
| §1.4.4 (replaces) | T119 |
| §1.4.5 (replaces the first sentence and the last row) | T119 |
| §1.4.7 (replaces from "A let bound to a node" to the end) | T232 |
| §1.4.8 (adds) | T112 |
| §1.4 Warnings row W0101 (new) | T368 |
| §1.4 Errors rows E0182, E0181 | T119 |
| §1.5.1 to §1.5.5 (replace; head and the impls paragraph) | T119 |
| §1.5.1 (bullet of §1.5.1 to §1.5.5) | T119 |
| §1.5.2 (bullet of §1.5.1 to §1.5.5) | T119 |
| §1.5.3 (bullet of §1.5.1 to §1.5.5) | T119 |
| §1.5.4 (bullet of §1.5.1 to §1.5.5) | T119 |
| §1.5.5 (bullet of §1.5.1 to §1.5.5) | T119 |
| §1.5.6 (replaces) | T119 |
| §1.5.10 (replaces the second to the last sentences) | T119 |
| §1.5.11 (replaces the last sentence) | T232 |
| §1.5.12 (replaces the middle) | T71 |
| §1.5.15 (replaces) | T119 |
| §1.5.23 (replaces the third sentence) | T119 |
| §1.5.24 (replaces) | T119 |
| §1.5.26 (replaces) | T119 |
| §1.5.27 (replaces) | T119 |
| §1.8.14 (replaces) | T119 |
| §3 The class table (replaces) | T203 |
| §3 rule 0 (replaces) | T203 |
| §3 rule 6 (replaces) | T203 |
| §3 rule 7 (replaces) | T232 |
| §3 rule 10 (replaces) | T119 |
| §3 rule 12 (replaces the second sentence) | T232 |
| §3 Errors rows E0121 unchanged, E0122 retired, E0125, E0126 | T119 |
| §3.1 The table (replaces the "self is" cells) | T232 |
| §3.1.1 (replaces) | T232 |
| §3.1.3 (replaces) | T119 |
| §3.1.4 (replaces) | T203 |
| §3.1.5 (replaces) | T232 |
| §3.1.6 (replaces) | T232 |
| §3.1.7 (replaces) | T119 |
| §3.1.9 (replaces the second sentence and the last) | T166 |
| §3.1 Errors rows E0131, E0132, E0134 retired; E0133 rewritten | T119 (`E0131` retired); T166 (`E0132`, `E0134` retired); T232 (`E0133` rewritten) |
| §3.2 The head (replaces the first paragraph) | T119 |
| §3.2.1 | landed (no change) |
| §3.2.2 (replaces) | T119 |
| §3.2.3 (replaces) | T119 |
| §3.2.4 | T119 |
| §3.2.5 | landed (no change) |
| §3.2.6 | T119 |
| §3.2.7 (replaces) | T119 |
| §3.2.8 (replaces) | T119 |
| §3.2.9 | landed (no change) |
| §3.2.10 | T119 |
| §3.2.11 (adds) | T119 |
| §3.2.12 (replaces the second sentence) | landed (T24) |
| §3.2.16 | T119 |
| §3.2 Errors rows E0140, E0141, E0181, E0180 | T119 |
| §3.3.4 (replaces) | T119 (the list); T329 (the rest) |
| §3.4.2 (replaces the last sentence) | T119 |
| §3.4.8 (adds) | T119 |
| §3.6.4 (replaces the second sentence) | T408 |
| §3.6.10 (replaces) | landed (T24) |
| §3.6 Errors row E0171 | T408 |
| §3.7.6 (adds) | T119 |
| §3.7.7 (replaces) | T119 |
| §3.7.8 (replaces) | T119 (the section); T154 (the ranks) |
| §3.7.10 (adds) | T119 |
| §3.9.2 (replaces) | T232 |
| §3.9.3 (replaces) | T232 |
| §3.9.4 (replaces) | T232 |
| §3.9.5 (replaces the second sentence) | T244 |
| §3.9.7 (adds) | T232 |
| §3.9 Errors rows E0188, E0189 (new), E0164 (new), E0162, E0185 | T119 (`E0189`, `E0162`, `E0185`); T154 (`E0164`); T244 (`E0188`) |

## `part_ii_carriers.md`

| Section | Receiver |
| --- | --- |
| §4 rule 11 | superseded by amendment A4 (T464): not landed; T475 lands A4's rule 11 (`a4-devices-and-instances.md` 11.34, 11.35) |
| §4 rule 13 | landed (T25; true of today's code: `nature_rules.rs`) |
| §5.1.5 | T65 (the first two sentences); T330 (the rest) |
| §5.1.7 | T120 |
| §5.1.8 (new) | T330 |
| §5.1 Errors (E0210, E0211, E0231) | T330 |
| §5.2 drive paragraph (gains the T2 sentence; not bold-headed) | T330 |
| §5.2.1 | T330 |
| §5.2.3 | T330 |
| §5.2.4 | T330 |
| §5.2.6 | T330 |
| §5.2.7 | T120 |
| §5.2.8 | T330 |
| §5.2.12 | T330 |
| §5.2 Errors (E0220 to E0225, W0301) | T330 |
| §5.3.1 | T120 |
| §5.3.2 | T120 |
| §5.3.8 (adds rise/fall at (0, 0)) | T120 |
| §5.3 Errors (E0230) | T120 |
| §6 rule 1 | T120 |
| §6 rule 10 | T120 |
| §6 rule 11 | T120 |
| §6 Resolution (gnd, Nature, str) | T120 |
| §6 rule 5 (statement of exception 9) | landed (T25; true of today's code: `E0243` in `analog.rs`) |
| §6 Errors (E0243, E0457) | landed (no change) |
| §7 The production | landed (T25) |
| §7 rule 9 | T233 |
| §7 rule 10 | T330 |
| §7 rule 13 | T233 |
| §7 Errors (E0264) | T330 |

## `part_iii_structure.md`

| Section | Receiver |
| --- | --- |
| §8 rule 6 | landed (T26) |
| §8.1.1 | T331 |
| §8.1.2 | T204 |
| §8.1.7 | T331 (the section); T204 (its stage words) |
| §8.1.17 | T331 |
| §8.1.18 | T121 |
| §8.1.19 | T63 (the core sentences); T204 (the stage words); landed (T287: the elaboration-value and D-15 sentences) |
| §8.1.21 | T204 |
| §8.1 Errors (E0304, E0311, E0318, E0321/E0323, W0301, E0802) | T204 (`E0304`, `E0318`); T331 (`E0311`); T363 (`W0301` and the §23.1 rule 6 citation) |
| §8.2 The discrete and the continuous expression | T204 |
| §8.2.5 | T204 |
| §8.2.7 | T308 |
| §8.2.10 | T331 |
| §8.2.12 | T234 |
| §8.2.14 | T234 |
| §8.2 Errors (E0336, E0338, E0340 to E0343) | T204 (`E0336`); T308 (`E0340` to `E0343`) |
| §8.3 The head | T57 |
| §8.3.1 | T68 |
| §8.3.2 | landed (T26; backed by T49) |
| §8.3.3 | T308 |
| §8.3.4 | T204 |
| §8.3.5 | landed (T26: `E0353`); T103 (`last_accepted`); T204 (the stage words) |
| §8.3.6 | T308 (the section); T103 (`last_accepted`); T204 (the stage words) |
| §8.3.7 | T121 |
| §8.3.12 | T308 |
| §8.3.14 | T234 |
| §8.3 Errors (E0350 to E0353) | T204 (`E0350`); T308 (the branch-flow case of `E0353`); `E0351`, `E0352` landed (no change) |
| §8.4 The head | T308 |
| §8.4.1 | T234 |
| §8.4, the Dram1T1C declaration | T435 |
| §8.4.4 | T308 |
| §8.4.6 | T234 |
| §8.4 Errors (E0361 retired) | T308 |
| §8.6 The head | T308 |
| §8.6.1 | T308 |
| §8.6.2 | T308 |
| §8.6.3 | T308 |
| §8.6.4 | T308 |
| §8.6.5 | T308 |
| §8.6.6 | T308 |
| §8.6.9 | T308 |
| §8.6.10 | T308 |
| §8.6.11 | T308 |
| §8.6.14 | landed (no change) |
| §8.6 Errors (E0380, E0382) | T308 |

## `part_iv_behavior.md`

| Section | Receiver |
| --- | --- |
| §13 opening (Event is an intrinsic struct, elaboration value; primitive table with f64?) | T235 |
| §13 Replaces: "event position" paragraph leaves | T122 |
| §13 guard definition | landed (no change) |
| §13 terms-defined line drops "event position" | T122 |
| §13 rule 1 (\|\| and && as LogicalOr/LogicalAnd; E0180; replaces "! applies to bool only" and E0440) | T122 |
| §13 rule 2 (Event reads as bool by 2nd rank of §3.7.8; E0441) | T122 |
| §13 rule 4 step 1 (rounded by T2; E0502 names instance, at, instant) | T403 |
| §13 rule 4 step 4 (at never armed in op, dc, ac op) | T403 |
| §13 rule 4 closing paragraph (argument any f64 expr: let/if/match; re-armed) | T74 |
| §13 rule 5 last-paragraph first sentence (guard of discrete carriers via LogicalAnd<bool> for Event impl) | T122 |
| §13 rule 8 (Event elaboration value; never carried/committed; E0441/E0112; selector; E0133) | T235 |
| §13 rule 9 (guard and reaction body read Event as bool; else E0180) | T122 |
| §13 rule 10 (cross/at intrinsic modules placed where a module is; E0443 retired; Changes<V>) | T235 |
| §13 rule 11 (argument of at at most discrete; chain; E0442) | T205 |
| §13 rule 12 ("Its tolerances are rule 21") | T205 |
| §13 rule 14 (settle() \|\| ev via rule 1 impls) | T122 |
| §13 rule 21 (new: cross ttol/etol are param values; E0444; E0510) | T205 |
| §13 Resolution on rule 9 (extends event-as-bool to guards) | landed (no change) |
| §13 Resolution on rule 11 (+ "The same stage list now states it (P4.1)") | T205 |
| §13 Resolution (new) on rule 21 (tolerances one pair per run; §17 carrier sentence removed; E0323 not used) | T205 |
| §13 Errors row E0440 retired | T122 |
| §13 Errors row E0441 (reworded) | T235 |
| §13 Errors row E0442 (later than discrete, chain) | T205 |
| §13 Errors row E0443 retired | T235 |
| §13 Errors row E0444 (new) | T205 |
| §13 Errors row §12.1 (E0430) | landed (no change) |
| §13 Errors row §5.3 (E0230) | landed (no change) |
| §13 Errors row "§13 rule 1" (E0180 for ! on Event, bool && Event) | T122 |
| §13 example Window (param tolerances) and E0444 sentence | T205 |
| §14 table (stage column replaces "Allowed in"; T? signatures) | T205 |
| §14 table row last_accepted | T106 (the row); T205 (its stage word) |
| §14 table row cross/at (ttol, etol at most param; at at most discrete) | T205 |
| §14 Replaces paragraph (column derived from #[stage]; namespaces carry no meaning; P4.4) | T205 |
| §14 declarations paragraph (extern intrinsic, #[stage] examples: now, temperature, ddx, at, cross, last_accepted) | T205 |
| §14 rule 1 (gnd sole core name; Nature, str intrinsic; E0457; identity not spelling) | T122 |
| §14 rule 3 (core module = intrinsic module; alias E0380; anonymous path <module>#[<k>]; result named value) | T205 |
| §14 rule 4 (environment functions by stage; "Everywhere" leaves) | T205 |
| §14 rule 5 (value inputs of ddt..last_accepted at most continuous; any expression) | T205 |
| §14 rule 9 (state advances whatever control flow; const if prunes) | T235 |
| §14 Resolution on rules 3, 4, 9 (reworded: "by the conditional class of P3.3") | T235 |
| §14 Errors row E0450 (stage linearized, chain) | T205 |
| §14 Errors row E0451 | landed (no change) |
| §14 Errors row E0452 (later than analysis; T1 row 15) | T205 |
| §14 Errors row E0453 | landed (no change) |
| §14 Errors row E0454 | landed (no change) |
| §14 Errors row §17 (E0509; E0510 T1 row 17; elaboration for a known value) | T205 |
| §14 Errors row "§13 rule 21" (E0444) | T205 |
| §14 Errors row E0457 (item or binding named gnd) | T122 |
| §14 Errors row E0458 (content stage; reltol/abstol; T1 row 19) | T205 |
| §14 Errors row E0459 (new) | T85 |
| §14 Errors row §8.3 (E0350, event source included) | T205 |
| §14 Errors row §8.1 (E0323, E0188) | T244 (`E0188`); `E0323` landed (no change) |
| §14 Errors row §8.2 (E0336) | landed (no change) |
| §14.2 signature fn ddx<P: Probe> | T122 |
| §14.2.1 (ddx, ac_stim, bound_step written in analog; exception 12) | T205 |
| §14.2.2 (probe call checked against P: Probe; let x = v(a) is E0451) | T122 |
| §14.2.3 (tangent rule replaces list of forms) | T94 (the rule); T103 (the `last_accepted` parenthesis); T205 (the leaf stage) |
| §14.4.6 simparam (SC-30) | landed (T27, with Part III's citation of `multiplicity` corrected to §22.2.2) |
| §14.6 signature delay (max: f64?) | T122 |
| §14.6.1 (x, td value inputs, at most continuous) | T205 |
| §14.6.2 (td at most analysis without max; E0452 chain) | T205 |
| §14.6 Resolution (Verilog-AMS LRM 2.4 §4.5.7) | landed (T27) |
| §14.7 signature limit (seed: f64?) | T122 |
| §14.7.1 | landed (no change) |
| §14.7.2 | landed (no change) |
| §14.7.2a (result is a named value) | landed (T27; backed by T48 to T50) |
| §14.7.5 (limit result read in a reaction is x, no error) | T274 |
| §14.8 signature noise (name: str?) | T122 |
| §14.8.1 (psd any expression; multiplicity(); name #[stage(const)]) | T59 (the density); T205 (the stage words) |
| §14.9 signatures cross/at (T?) | T122 |
| §14.9 table (cross Arguments: ttol, etol param values; at: stage at most discrete) | T205 |
| §14.9.3 (new: non-finite cross e, W0501) | T367 |
| §14.14 convolve signature (#[stage(analysis)] parameters) | T205 |
| §14.14.1 (content stage; E0458) | T205 |
| §14.14.2 (reltol, abstol at most analysis; E0458) | T205 |
| §14.14.12 (closure or Option in x and steady; sens) | T60 |
| §14.15 intro / signature last_accepted | T106 (the section); T205 (the stage words) |
| §14.15.1 | T106 (the section); T205 (the stage words) |
| §14.15.2 | T106 |
| §14.15.3 | T106 |
| §14.15.4 | T106 |
| §14.15.5 | T106 |
| §14.15.6 | T106 |
| §14.15.7 | T106 |
| §14.15.8 | T106 |
| §14.15.9 | T106 |
| §14.15.10 | T106 |
| §14.15 example GateCharge | T106 |
| §14.15 Resolution (module, f64?, no new code) | T106 |

## `part_v_execution.md`

| Section | Receiver |
| --- | --- |
| §15 T2 (E0502 names instance, statement, instant) | T395 |
| §15 T4 (+ never lands before e > 0) | T395 |
| §15 T7 (new: scheduled reaction reads the solution at its tick) | T395 |
| §15 Resolution tick counts (reworded; stop time E0502 before run) | T395 |
| §15 Resolution (new) T2 to T4 held by tests | T436 |
| §15 step 2 Collect (at armed only with time; order) | T395 |
| §15 step 3.1 Apply (source order over blocks; fused) | T395 |
| §15 step 3.2 Settle before the first solve | T395 |
| §15 step 3.3 React (solution at the tick of T7) | T395 |
| §15 event table row at(x) in an analysis without time | T395 |
| §15 Errors row E0501 | landed (no change) |
| §15 Errors row E0502 (instance, statement, instant) | T395 |
| §15 Errors row §8.2.3 (E0511) | landed (no change) |
| §15.1 trace (Replaces; solve-then-react order) | landed (T28) |
| §15.1 closing sentence (trace run from source by a test) | T440 |
| index.md §0.5 row 11 | landed (T23) |
| §16 step 2 (definitions settle before the equilibrium) | T395 |
| §16 O3 (at armed in Transient only) | T395 |
| §16.1 rule 3 (at never armed; op of transient differs) | T395 |
| §16.2 cross row (compared after the definitions settled) | T395 |
| §16.3 first sentence (SC-29) | landed (T28, per T23) |
| §17.3 rule 2 (etol from quantity crossed; param values) | T395 |
| §17.3 Resolution E0510 (carrier-tolerance sentence removed) | T228 |
| §17.3 Resolution (new) W0501 | T367 |
| §17.3 Errors row E0510 (elaboration, or run) | T228 |
| §17.3 Errors row "§13 rule 21" (E0444) | T228 |
| §17.3 Errors row W0501 | T367 |

## `part_vi_io.md`

| Section | Receiver |
| --- | --- |
| §19 opening sentence ("finish, check and the simulator alone") | T366 |
| §19 definitions (stream by the whole design) | T360 |
| §19 Syntax (emit with #[stage(const)] stream) | T207 |
| §19 emit is a call paragraph (Replaces "relative to the instance") | T360 |
| §19 Resolution stream name + Deleted finish Resolution | landed (T29) |
| §19 rule 10 (E0601 written or reached through a fn) | T207 |
| §19 rule 11 (RecordValue structural; () printed; E0606) | T236 |
| §19 rule 12 (anywhere in the design; E0605 names both) | T360 |
| §19 rule 13 | landed (no change) |
| §19 rule 14 (+ the simulator itself) | T383 |
| §19 rule 15 (simulator's warning and force/release records) | T366 |
| §19 rule 16 (new: dotted flat stream name; E0607) | T360 |
| §19 Resolution rules 12 and 15 (reworded) | landed (no change) |
| §19 dynamic rule 1 (path, (t, n) explained) | T360 |
| §19 dynamic rule 2 (global names; sim gets simulator records) | T383 |
| §19 dynamic rule 4 (+ simulator's own records) | T383 |
| §19 dynamic rule 8 (by (t, n); interleave) | T360 |
| §19 Warnings subsection paragraph | T360 |
| §19 Warnings row §1.4.5 W0101 | T360 |
| §19 Warnings row §8.1.7 W0301 | T360 |
| §19 Warnings row §17.3 W0501 | T360 |
| §19 Errors row E0601 (E0122 retired) | T207 |
| §19 Errors row E0602 (T1 row 5) | T207 |
| §19 Errors row E0603 | landed (no change) |
| §19 Errors row E0604 | landed (no change) |
| §19 Errors row E0605 (anywhere in the design) | T360 |
| §19 Errors row E0606 (() no longer such a type) | T236 |
| §19 Errors row E0607 (new) | T360 |
| §19 Example addition (Probe, mylib.trace) | T360 |
| §20 opening (parsers are functions; const fn leaves) | T236 |
| §20 Syntax (#[stage(const)] path, no const) | T236 |
| §20 include_str call paragraph (any const-stage argument) | T236 |
| §20 rule 1 (legal wherever an expression is; E0611; E0610 retired) | T236 |
| §20 Errors row E0610 retired | T236 |
| §20 Errors row E0611 | T236 |
| §20 Errors row §22.6.4 (E0706) | landed (no change) |
| §21 rule 1 (placement with no let anonymous) | T309 |
| §21 rule 2 (generated array; gap E0342) | T309 |
| §21 rule 3 (<module>#[<k>] and its five bullets) | T309 |
| §21 rule 5 (named let the host observes; E0801) | landed (T53) |
| §21 table row operating-point variables | landed (T53) |
| §21 table row streams and checks (one for the design) | T360 |
| §21 Resolution (amended: #[<k>]) | T309 |
| §21 Errors paragraph (E0801 anonymous, pruned, let) | landed (T53: the `let`); T309 (anonymous, pruned) |
| §22.9 intro (emit declaration gains #[stage(const)]) | T360 |
| §22.9.1 rule 1 (RecordValue structural) | T123 |
| §22.9.1 rule 3 (intrinsic trait; E0187; E0904; text leaf) | T123; T285 (the text leaf) |
| §22.9.2 rule 2 (#[stage(const)]; E0602; E0607) | T360 |
| §22.9.2 rule 3 (+ streams are global) | T360 |

## `d3-cross-tolerances.md`

| Section | Receiver |
| --- | --- |
| The row (T1): ttol and etol of cross, param, E0444/E0510 | T205 (the row of Part IV); T206 (T1 printed as B.2.1) |
| Consequences: Part IV (rule N, E0444 row, §14.9 cell) | T205 |
| Consequences: Part V (Resolution removed, E0510 row kept) | T228 |
| The proposed code E0444 (event band; owner row) | T228 |

## `part_vii_stdlib.md`

| Section | Receiver |
| --- | --- |
| Entry 1: §22 preamble, Rule 3 (replaceable items) | T123 |
| Entry 1: §22 preamble, Rule 4 (definition and contract) | T209 |
| Entry 1: §22 preamble, Rule 7 (new): items found by identity | T123 |
| Entry 1: §22 preamble, The Resolution that goes | landed (T30) |
| Entry 1: §22 preamble, The tables of sources and of the engine | T123; T332 (the `SFix`/`UFix` sentence); T97 (the `last_accepted` row) |
| Entry 2: The Index (rows added, row changed: SFix/UFix, last_accepted, operator/logical/As/Try/Omittable traits, carrier traits, intrinsic structs, Option methods, panic) | T123; T332 (`SFix`, `UFix`); T97 (`last_accepted`) |
| Entry 2: The Index (cells corrected: idt, transition, inertial "Built on") | landed (T30) |
| Entry 3: §22.1.1, rule 3 | landed (T30) |
| Entry 4: §22.1.4 same, matches_bits, logic | landed (T30: CD-106 to CD-110, SC-15 to SC-17); T123 (`TableRow`, `Integer`, §22.6.4 rule 7, the `T?` of `transition`); T209 (`#[stage(const)]`) |
| Entry 5: §22.1.7 every | landed (T30) |
| Entry 6: §22.1.9 (new) SFix and UFix | T332 |
| Entry 7: §22.2.11 transition, rule 7 | landed (T30: CD-106 to CD-110, SC-15 to SC-17); T123 (`TableRow`, `Integer`, §22.6.4 rule 7, the `T?` of `transition`); T209 (`#[stage(const)]`) |
| Entry 8: §22.2.15 table_model, rule 6 | landed (T30: CD-106 to CD-110, SC-15 to SC-17); T123 (`TableRow`, `Integer`, §22.6.4 rule 7, the `T?` of `transition`); T209 (`#[stage(const)]`) |
| Entry 9: §22.5.1, rule 5 | landed (T30) |
| Entry 10: §22.6.4 include_str, parse_table, parse_hex | landed (T30: CD-106 to CD-110, SC-15 to SC-17); T123 (`TableRow`, `Integer`, §22.6.4 rule 7, the `T?` of `transition`); T209 (`#[stage(const)]`) |
| Entry 11: §22.7 Traits, opening sentence restated | T123 |
| Entry 11: §22.7 Rule 2, PartialOrd | T123 |
| Entry 11: §22.7 Rule 4, the operator traits (Add, Sub, Mul, Div, Rem, Neg; impls in numbers.msl) | T123 |
| Entry 11: §22.7 Rule 4 (new block): \|\| and && | T123 |
| Entry 11: §22.7 New rules 6 to 9: As, Zero, IntoIterator, Try, Omittable, Lift (and Reversible, ControlFlow) | T123 |
| Entry 11: §22.7 Rule 5, Resolve | T123 |
| Entry 12: §22.8 Preamble and rules 1 to 6 | T209 |
| Entry 12: §22.8.1 std::core, declarations (intrinsic structs, carrier traits, functions/modules with #[stage], panic, last_accepted) | T209; T97 (`last_accepted`) |
| Entry 12: §22.8.5 (new) last_accepted | T97 |
| Entry 13: §22.10, the iterator paragraph (part_vii_stdlib.md:2518) | T123 (the paragraph); T281 (`and_then` takes any `Fn` value, held back from T123) |
| Entry 14: §22.11 Option | T123; T332 (`expect` leaves); T281 (the closure of `map`) |

## `part_viii_host.md`

| Section | Receiver |
| --- | --- |
| Entry 1: The header of Part VIII | landed (T31: the two exceptions); T348 (the one-code sentence, CD-86) |
| Entry 2: §23 intro: the session options | T396 |
| Entry 3: §23.1 rule 9: the order of a top's in port | T340 |
| Entry 4: §23.1 rule 6: a set re-checks every where it reaches | T396 |
| Entry 5: §23.1 rule 7 and a new rule: a param of an elaboration-value type | landed (T287) |
| Entry 6: The Resolution of a composite param | landed (T31: `E0806`); T348 (the `E0802` clause) |
| Entry 7: Errors table row E0802 | T348 |
| Entry 7: Errors table row E0803 | landed (T287) |
| Entry 7: Errors table row E0806 | landed (T31) |
| Entry 8: §23's option table: the default temperature | landed (T31) |

## `appendix_a_lexical.md`

| Section | Receiver |
| --- | --- |
| ### The keyword table: one row added (`gnd` contextual keyword) | T124 |
| ### Rule 6 (contextual keywords), one sentence added | T124 |
| ### Rule 8 (core names), rewritten | T124 |
| ### The `r#out` example, corrected | landed (T32) |
| ### The Resolution on reserved words, narrowed | landed (T32) |
| ### The attributes table, amended (closed table of forms, `TableRow`, `stage`, its Resolution with E0904) | T361 (the table of forms); T95 (the `stage` row) |
| ### A.2 Rule 5, corrected | landed (T32) |
| ### A.2 Rule 8, widened | landed (T32) |
| ### A.4 Rule 1, one sentence changed (behavior blocks take docs; `#[stage(S)]` on a parameter) | T361 |
| A.6 row `E0900` (literal and value forms no production derives) | T361 |
| A.6 row `E0902` | landed (T32) |
| A.6 row `E0904` (a listed attribute in a form its row does not give) | T361 |
| A.6 row `E0909` | landed (T32) |
| A.6 row `E0910` | landed (T32) |
| **CD-96, stated for the reader.** | landed (T32) |
| **The `E0101` row.** (raw-pointer type is E0900) | landed (T32) |
| ### A.8 The production of the `\u` escape (CD-41) | T361 |
| ### A.8 Rules changed or added: rules 1, 2, 11 | T361 |
| ### A.8 Rules changed or added: rule 17 (Tuple indexes) and `TUPLE_INDEX` | T361 |
| ## A.10 Punctuation (two rows: `&&` `\|\|`; `?`) | T124 |

## `appendix_b_grammar.md`

| Section | Receiver |
| --- | --- |
| ## B.1 item 1: `gnd` is a contextual keyword (row 47; B.1.1 counts 7 and 4) | T125 |
| ## B.1 item 2: row 17 (optional trailing parameters, `Omittable`) | T125 |
| ## B.1 item 3: row 41 `temperature` an `f64?`, `T?` in cells | T125 |
| ## B.1 item 4: rows of `std::core` declarations, sentence added under the table | T125 |
| ## B.2 Where each thing is allowed (replaced by the print of T1; POSITIONS guard) | T206 |
| ### B.2.1 Positions | T206 |
| ### B.2.2 What follows from the table | T206 |
| ### B.2.3 Notes (kept from the old B.2.1) | T206 |
| ### B.3.1 Conventions, one Resolution amended (empty list has no comma) | T362 |
| ### B.3.2 Productions: SC-21 lines (`file`, `impl_block`, `args`, `callee`, `template`, `module_item`) | landed (T33) |
| ### B.3.2 Productions: `fn_decl` (`const fn` leaves) | T237 |
| ### B.3.2 Productions: `fn_param` (`attrs`, `#[stage(S)]`) | T128 (held back from T125) |
| ### B.3.2 Productions: `behavior_block` `attrs`, `names` no trailing comma, and the paragraph after | T362 |
| ### B.3.2 Productions: attribute productions (`attr_derive` .. `attr_stage`, `STAGE`) | T362 |
| ### B.3.3 item 4 (one message "expected a place") | T362 |
| ### B.3.3 item 6 (`const fn` is not among them) | T237 |
| ### B.3.3 Constraint 10 (second half: `extern "intrinsic"` and `#[stage]` in `std` alone, E0125) | T206 |
| ### B.3.5 row 3 (`const` removed; `attrs` on a parameter) | T128 (`attrs`; held back from T125), T237 (`const`) |
| ### B.3.5 row 11 (`trait_decl`, `extern "intrinsic" trait`) | T125 |
| ### B.3.5 row 12 (`type`, `cast_expr`: `T?`) | T125 |
| ### B.3.5 row 13 (`impl_block` takes `type`) | landed (T33) |
| ### B.3.5 row 14 (six corrections) | landed (T33) |
| ### B.3.5 row 15 (`behavior_block` `attrs`) | T362 |
| ### B.3.5 row 16 (`attr_repr`, `attr_doc`, `attr_stage`) | T362 |
| ### B.3.5 row 17 (`postfix` `TUPLE_INDEX`) | T362 |
| ### B.3.5 Resolution (rows 11 to 17 add no construct) | T362 |
| ### B.3.6 row `const fn` (and intro sentence on the E0101 row) | T237 |
| ### B.3.6 row attributes and doc comments (narrowed: `#[stage]` on a parameter, E0904) | T128 (held back from T125) |
| ### B.3.6 row references and borrows, `unsafe`, `async`, `await`, `dyn` (E0101) | landed (T33) |
| ### B.3.6 struct-update sentence (`S { a, .., }` is E0900) | T362 |
| ### B.3.7 `trait_decl` production | T125 |
| ### B.3.7 `type` / `type_base` productions (`T?`) | T125 |
| ### B.3.7 `cast_expr` production | T125 |
| ### B.3.7 `postfix` (`'.' TUPLE_INDEX`) | T362 |
| ### B.3.7 `struct_expr` (no `generic_args?`; no `..`) | landed (T33) |
| **Reading rule 3** (`x as T?` is `(x as T)?`) | T125 |
| **Reading rule 7** (tuple index token) | T362 |
| **Reading rule 9** (`(,)` is E0900) | T362 |
| **Range expressions.** (`1..=` is E0900) | T362 |

## `appendix_c_implementation.md`

| Section | Receiver |
| --- | --- |
| ## Introduction: the sentence that opens C.1 (residual call unless elaboration-value type) | T238 |
| ## Introduction: the sentence that opens C.2 (run keys) | landed (T34: the phase 0 part); T407 (`ttol`, `dt_min`) |
| ## C.1.1 What elaboration removes (four rows and the Note) | T238 |
| ## C.1.2 The lowering table (six "gap (G.6)" rows; `Stage::jump`/`source_nets`; notes renumbered) | landed (T34; the C.2.3 row naming `source_nets` is T444's); T56 (the row of `let` and value inputs) |
| ### C.2 The jump row (no `Stage::jump`) | landed (T34) |
| ### C.2 The row added (three limits, `EvaluationLimits`) | T238 |
| ### The temperature rows (C.2 and C.2.1, `AMBIENT_TEMPERATURE`) | landed (T34, per T23) |
| ### C.2.1 rows: steps, specialisations, instance depth | T238 |
| ### C.2.1 rows: Newton iterations, maximum time step, budget of transient steps | landed (T34) |
| ### C.2.1 row: minimum time step (run key `dt_min`) | landed (T34: the row); T407 (the run key) |
| ### C.2.1 row "default `ttol` of `cross`" gains run key | T407 |
| ### C.2.3 Conformance set, per item what runs | T444 |
| ### C.2.4 Where elaboration and a run may differ in the last bit (new) | T238 |

## `appendix_g_scope.md`

| Section | Receiver |
| --- | --- |
| ## The Verilog-AMS edition (new) | landed (T35) |
| ## Summary table row G.21 Closed | landed (T35) |
| ## Summary table row G.38 retitled, Closed | landed (T35) |
| ## Summary table row G1, G2 Closed (recorded) | T333 |
| ## Summary table row G.67 Closed | T154 |
| ## Summary table row G.68 Closed | T303 |
| ## Summary table row G.72 Closed | landed (T35) |
| ## SC-5 item 1 (G.6 row "the explicit model of unknowns" removed) | landed (T35) |
| ## SC-5 item 2 (G.6 five rows removed) | landed (T35) |
| ## SC-5 item 3 (G.21 closed by `convolve`) | landed (T35) |
| ## SC-5 item 4 (G.39 "60") | landed (T35) |
| ## SC-5 item 5 (G.72 last paragraph, status Closed) | landed (T35: status Closed); T120 (the `Logic<N>`, `Resolve` sentence) |
| ## SC-5 item 6 (G.67 Closed) | T154 |
| ## SC-5 item 7 (G.68 Closed with E0180) | T303 |
| ## SC-5 item 8 (D3: `gnd` contextual keyword; `Nature`, `str` in std::core) | T124 |
| ## SC-5 item 9 (G.6 and G.38) | landed (T35: G.6 and G.38 status); T444 (G.38 per item) |
| ## SC-5 item 10 (G.61, D8, D9) | landed (T35: G.61, D8); T361 (D9) |
| ## SC-5 "Also corrected": G.73 Where "B.2.3 note 3", D13 "B.2.3" | T206 |
| ## The codes this amendment retires (index §0.2) | T442 |
| ## G.67 and G.68, closed: row G.67 | T154 |
| ## G.67 and G.68, closed: row G.68 | T303 |
| ## G1 and G2, recorded | T333 |
| ## G.6 AIR and Piperine gaps | landed (T35) |
| ## G.21 Lossy lines and measured responses (and "Highest impact" sentence) | landed (T35) |
| ## G.38 What runs: status and first paragraph | landed (T35) |
| ## G.38 What runs: **Per item, what runs.** | T444 |
| ## G.39 sentence ("60" constructs) | landed (T35) |
| ## G.72 status and last paragraph | landed (T35: status Closed); T120 (the `Logic<N>`, `Resolve` sentence) |
| ## G.73 Where column | T206 |

## `appendix_h_library.md`

| Section | Receiver |
| --- | --- |
| ## Opening rule 2 (methods of intrinsic traits `Changes<V>`, `Shared<V>`, `Conserved`) | T126 |
| ## Opening rule 4 (closure methods generic with `Fn` bound; no "typed by contract") | T126 |
| ### H.1 New rows (CD-15 survey) and dynamic rules 9 to 13 | T142 (held back from T126: the std catalogue guard counts the rows) |
| ### H.1 Associated constants (`MIN`, `MAX`, `BITS`) | T140 (held back from T126) |
| ### H.2 The derivative column | T84 (the column); T142 (the rows of the surveyed floats) |
| ### H.2 Dynamic semantics rule 11 (float `%`) | T94 |
| ### H.2 Dynamic semantics rules 12 to 14 (surveyed floats) | T142 (held back from T126) |
| ### H.2 Associated constants (`EPSILON` ... `NAN`) | T140 (held back from T126) |
| ## H.3 `bool` (signatures) | T126 |
| ## H.4 `Option`: introduction and table | T126 |
| ## H.4 **`expect` leaves.** | T334 |
| ## H.4 **Dynamic semantics**, rule 2 changed (`unwrap`: E0104 / E0105) | T73 |
| ## H.5 Arrays (signatures, `IntoIterator`, `Reversible`) | T126 |
| ## H.6 Ranges (sentence rewritten: inherent impl, rank 1) | T126 |
| ### H.7 The introduction, `:191` | T239 |
| ### H.7 Signatures and rule 3 | T126 |
| ### H.8 The table, rows added (`Zero`, `IntoIterator`, `Reversible`, `As`, `TableRow`) | T132 (`As`), T134 (`Zero`, `IntoIterator`), T143 (`TableRow`), T508 (`Reversible`); held back from T126 |
| ### H.8 Rules changed: rule 4 (`Default`) and rule 7 | T126 |
| ### H.8 **Rule 8 (CD-95, option 2)** | landed (T36) |
| ## H.9 row for `Option<T>` reads "`T?`, the optional type" | T130 (held back from T126) |
| ## H.9 **The paragraph at `:256`** | T239 |
| ### H.10 Rule 5 reversed, and the table extended | T126 |
| ### H.10 Static semantics, rules 1 to 5 (and the `\|\|`/`&&` paragraph) | T126 |
| ### H.10 The traits of syntax (new): `Try`, `ControlFlow`, `Omittable`, `Lift`, `As` | T126 |

## `abi.md`

| Section | Receiver |
| --- | --- |
| Entry 1. §1.6 and §1.7 (new): TEXT leaf, record layouts, enum without Repr as a field | T285 |
| Entry 2. §2.5, the long form | T410 |
| Entry 3. §5.3, first-field bullets (TEMPERATURE/RESOLUTION, TEMPERATURE_GIVEN and ANALYSIS_*, SESSION_PARAMETER) | landed (T41) |
| Entry 3. §5.3, the `{ v, known }` paragraph and the OPTIONAL exception | T412 |
| Entry 4. §6 Term listing (LAST_ACCEPTED 5), §6.1 equation and operator row, §6.1.2 (new) | T104 |
| Entry 5. §7.1 the environment sentence (`is_static()`) | landed (T41) |
| Entry 5. §7.1 `WHOLE_ARRAY` valid for VALUE and PREVIOUS alone | T409 |
| Entry 5. §7.1 the call environment and the term kind (EQUILIBRIUM tells a LAST_ACCEPTED term's function; no aspect added) | T104 |
| Entry 6. §7.2, a function that writes nothing (V1 to V4) | T409 |
| Entry 7. §7.5 and §9.2, commit sites in source order | T398 |
| Entry 8. §8.1.4, the message | landed (T41) |
| Entry 9. §10 V7(d) | T409 |
| Entry 9. §10 V4(e) new and the count twenty-four | T409 |
| Entry 9. §10 the count, V2 and V3 (TEXT and LAST_ACCEPTED among V2's constants) | T409 |
| Entry 9. §10 checks needing more than one shape: one writer per written facet, default shape at load, size under the struct | T409 |
| Entry 10. §13 row "A shape refused against the default shape": the parameter's name | T409 |
| Entry 10. §13 new row for a ParameterValue of a size 2.5 does not allow | T410 |
| Entry 11. Annex C, the row of the term histories | T104 |
| Entry 11. Annex D, the sentence in "A transient step" | T104 |
| Entry 12. index.md, the citation forms `ABI §m, §n` / `ABI §m and §n` (and the six code comments) | T409 |
| Entry 12. Annex F, the `Pod` row | T409 |

## `index.md`

| Section | Receiver |
| --- | --- |
| §0.2 **Section numbers** (A-I) | landed (T23) |
| §0.2 **Error codes** (gap sentence, retired codes in Appendix G) | landed (T23) |
| §0.2 **Warning codes** (new: Wppnn, W0101, W0301, W0501, --deny-warnings) | T364 |
| §0.2 **The `E0511` row** (moved) | landed (T23, reworded by `3db944f42` to the tables as they stand: the row is Part III's, keyed in Part V) |
| §0.3 **Rule 7** (Pnnnn: P0001, P0004) | landed (T23) |
| §0.3 **Rule 3** (adds: a failed check stops the run, no elaboration) | landed (backed: `Session::elaborate` returns before `Elaborator` on a failed check; T376 adds the proof of DIAG-02 AC 5) |
| §0.4 **The line of "names the language provides"** (replaces "the core names", rule 3/4) | T119 |
| §0.5 **Row 11, instant** | landed (T23) |
| §0.5 Row 7, `let` (rows touched by the principles) | T234 |
| §0.5 Row 10, event (rows touched by the principles) | T119 |
| §0.5 Row 1, value and `fn` (rows touched by the principles) | T119 |
| §0.9 glossary row: event position, guard -> guard | T122 |
| §0.9 glossary row: function class -> stage, position | T203 |
| §0.9 glossary row: handle -> reference | T232 |
| §0.9 glossary row: core names removed; keyword (Appendix A), intrinsic item (§3 rule 10) | T119 |
| §0.9 glossary row (new): elaboration value, leaf, selector, environment -> §1 (P2.1, P2.2) | T232 |
| §0.9 glossary row (new): required, conditional, specialised, residual -> §3.9 (P3.3) | T232 |
| §0.9 glossary row (new): optional parameter, `Omittable`, `Lift` -> §3.2 (P5.1) | T119 |
| §0.9 glossary row (new): named value (a result, a body let) -> §8.2.12, §8.3.2 (P5.4) | T234 |
| §0.9 glossary row: anonymous instance §8.3 -> §8.3.3 (path <module>#[<k>]) | T308 |
| §0.10 row 28, method lookup (incl. the "Against Rust" cell) | T154 |
| §0.10 row 30, what a const expression is | T254 |

## `galleries.md`

| Section | Receiver |
| --- | --- |
| D.1 Piecewise-linear source: row "Failure modes" | landed (T37) |
| E.1 Flip-flop with asynchronous reset (Purpose, header, Drives and Reset-low rows) | landed (T38); T330 (the "(T2)" citation of the Drives row) |
| E.2 DLatch, Delay, E.6 Slice (Purpose corrected, row "A u8, a bool") | landed (T38) |
| F.3 DRAM array: the analog block of Dram1T1C and its Resolution | T435 |
| F.5 Charge sharing: the paragraph, node-row table, row "No solve of its own" | landed (T39) |
| I.17 Not provided (new): D6 devices, D7 code models | T443 |

## `a4-devices-and-instances.md`

Amendment A4, decided on 2026-12-11 after phase 0 closed. "§4" and "§9.6" are the two change tables of the draft; T463 writes each row out as the section will read (the draft's section 11) and T464 reviews it. Each code task below says in its What that it lands the text, "held back from phase 0".

| Section | Receiver |
| --- | --- |
| §4 Part III §8 syntax: the comment of the `port` production ("a value type: an operand, in a module with a result") | landed (T522) |
| §4 §8.1 intro and table: the row "operand" | landed (T522) |
| §4 §8.1.4 (placed or called, the sentence of M3) | landed (T522) |
| §9.6 §8.1.4 (a port whose type implements `Nature` is a carrier port) | T470 (T522 landed the rest of §8.1.4 without it: no `Nature` trait is declared yet) |
| §4 §8.1.5, §8.1.7, §8.1.8, §8.1.9, §8.1.13, §8.1.25 ("operand"); §9.6 §8.1.5 (direction on a `Discrete<V>` nature) | T484 |
| §4 §8.1.14 (`E0811` said of an operator placed as the top) | T484 |
| §4 §8.1.19 (the environment of a bound closure at a host `set`) | T477 |
| §4 §8.1 errors: the row `E0324` | T511 |
| §4 §8.3 intro and §8.3.1: the sentences that give a module with no result a value input (the SM-11 paragraph; the `BehavioralVoltageSource` example of §8.3.1) | T511 |
| §4 §8.3 intro, §8.3.1, §8.3.7 to §8.3.9, §8.3.13, §8.3.18 ("operand"; the expression is elaborated in the placer), less the sentences T511 lands | T313 |
| §4 §8.4: the example of a device that takes an expression (a closure param over control ports) | T476 |
| §4 §8.4: the example of a device that takes a thing with memory (a module bound to the `Fn` param) | T519 |
| §4 §8.5.3 (a module that implements `InstanceMultiplicity` is scaled), §8.5.5, §8.5.6 (new: applied by the simulator) | T479 |
| §4 Part I §1 constants table | T466 |
| §4 Part I §3 rule 13, §3.3 ("operand") | T484 |
| §4 Part II §6 rule 17 (the two probe rows of the multiplicity table) | T479 |
| §4 Part IV §11 rules 3, 5, 13 ("operands") | T484 |
| §4 §14 table and rule 5, §14.4.6, §14.8 ("operands") | T484 |
| §4 §14.1.6 and the noise rule of Part VII: the citation of §8.5 for the scaling | T479 |
| §4 Part VI §21 rule 8 (the settings are no params) | T479 |
| §4 Part VII §22 constants; §22.2.2 (`vt`) | T466 |
| §4 §22.8: the trait `InstanceMultiplicity` | T479 |
| §4 §22.13 rule 5 (what `std::spice::constants` keeps) | T467 |
| §4 §22.13 rules 10 and 11 (the adoption table) | T483 |
| §4 §22.13 new rule: an expression as a closure param over the control ports, with a sensing module | T481 |
| §4 §22.13 new rule: a waveform as a template param | T518 |
| §4 Appendix B.2.1 (T1): row 20 renamed "operand of a module with a result" | T484 |
| §4 Appendix G: the line of 2026-12-11 in G.54 | T479 |
| §4 Appendix G: the new entry on why no type for a continuous value and no trait form were added | T484 |
| §4 Appendix H.2: the math constants | T465 |
| §4 Appendix H.8: the trait `InstanceMultiplicity` | T479 |
| §4 Appendix I.2 (regenerated: the constants) | T467 |
| §4 Appendix I: `std::spice::multiplicity` (regenerated) | T483 |
| §4 Appendix I.5: the behavioural sources `BehavioralVoltageSource` and `BehavioralCurrentSource` (regenerated) | T519 |
| §4 Appendix I.5: the sensing behavioural sources (regenerated) | T481 |
| §4 Appendix I.5: the independent sources (regenerated) | T518 |
| §9.6 Part II §4 rewritten (the declaration, the capability traits, one kind per nature, quantities as types, connection by `Q`; rules 3, 6, 7, 9, 10 deleted; rule 13 reworded); rows `E0201`, `E0204` (reworded), `E0205` (retired) | T474 |
| §9.6 Part II §4 rule 11 (the bounds); §6 probe table, rules 4 and 10; row `E0206` (retired) | T475 |
| §9.6 Part I §3 rule 7 (a closure parameter likewise); the sentence of P2.6 on a read through a parameter | T478 |
| §9.6 Part IV §11: `Short<N: Continuous>` | T472 |
| §9.6 Part VII §22: `std::carriers` by capability; §22.2.1 `State` by capability (the row of `potential_rate` is withdrawn by decision A4.7; T486 strikes it from the entry 11.38) | T472 |
| §9.6 Appendix A.1 and A.4 (the words of a nature field leave); B.3.2 (`nature_decl`, `nature_field` deleted); B.1.1 and B.1.2 (the counts) | T474 |
| §4 `amendment/principles.md` and `design.md`; §9.6 design (P1.4, P1.5, P2.6, the exceptions) | applied 2026-12-11 to `design.md` and `spec.md`; `principles.md` carries a note at its head and states no text of its own |
| T464: "value input" reads "operand" in every other sentence of `docs/spec/`, `docs/abi/` and the phase-0 drafts (11.41); §8.5.7 and the row `E0370`; §23.1 rule 1 and the row `E0811` | T484 |
| T464: the capability traits in §22.8.1, the bounded `potential` and `flow` in §22.8.2 and §14.1, the index of §22, the contribution target of §11 and the sentence on probe functions of §14 (11.42) | T475 |

### Decision A4.7 of amendment A4: a value has no memory

Decided on 2026-12-11, after T464 had closed. "§12" is section 12 of the draft; T486 writes each row out as the section will read (the draft's section 14) and T487 reviews it. Each code task below says in its What that it lands the text, "held back from phase 0".

| Section | Receiver |
| --- | --- |
| §12 Part II §6 rule 2 and the new rule beside it (the explicit node: no unknown for a signal-flow node whose one driver does not read it); Appendix C (the plan gives an unknown to an explicit node connected to an instance compiled apart) | T488 |
| §12 Part VII §22.2: the natures `Charge`, `Flux`, `Tracked`, the quantities `Coulomb` and `Weber`, the probes `charge` and `flux` | T490 |
| §12 Part II §5.3 (the past of a continuous carrier; a value has none) | T497 |
| §12 Part IV §14 table (the rows of `ddt`, `delay`, `convolve`, `last_accepted`: functions over a carrier), §14.5, §14.6, §14.14, §14.15; the tolerance of a state is the `ABSTOL` of its nature | T497 |
| §12 Part VII §22.8: the declarations of `ddt`, `delay`, `convolve` and `last_accepted` in the listing of the core | T497 |
| §12 Appendix B.2.1 (T1): the row of "the other inputs of the core modules" without `ddt`, `delay`, `convolve`, `cross` and `limit`; a function over a carrier stands where a probe stands | T497 |
| §12 Part IV §13 (`cross` over a carrier or a branch; where it is read, and the code where it is not), §14.9 | T498 |
| §12 Part IV §14.7 and §18 (`limit` over a carrier or a branch) | T498 |
| §12 Part VII §22.2 (`above`, `absdelta`, `last_crossing` over a carrier) and §22.8 (the declarations of `cross` and `limit`) | T498 |
| §12 Part V §17.3: the default `etol` of `cross` is the `ABSTOL` of the nature of its carrier (CORE-05 AC 1 reworded) | T413 |
| §12 the read of `ddt` in a reaction body (Part IV §12, the reads of a reaction) | T499 |
| §12 ABI §6 and Annex C: the rate of a term read at an accepted point, only if T496 finds the read missing | T496 writes it in `docs/abi/` in its own commit; no draft text |
| §12 the examples of `docs/spec/`, `docs/pom/` and the galleries that write one of the nine over an expression | T494 (examples only; no normative sentence) |
