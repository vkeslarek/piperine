# Phase 6 compatibility rulings

## T655: rows win over §8.3.10 (2026-12-22, the v6a-check verification)

One fault is said once, by its position. A continuous result read where a row of Appendix B.2.1 refuses a probe (row 1 const
initializer, row 7 param default, row 9 `where`) is that row's fault (`E0188`, `E0321`, the stage chain naming the result), never
`E0354` besides. Measured: with the const-read path of `judge_const_reads` made to panic, no test of the 50 targets of
`piperine-language` reached it, so the path was removed. `E0354` stays for the `Event` result outside an event position only.
`docs/spec/part_iii_structure.md` §8.3.10 and the `E0354` row say so.

## R2-3, R3-2: whether a `max` is given is a choice of structure (2026-12-22, PARA REVISAO for the user)

Ruling of the orchestrator, taken while the user was away and marked for the user's review; it replaces the round 2 ruling, which
placed the `max` of a `delay` at row 4 and so contradicted row 15 and §14.6.2 (a `max` of `temperature()` is legal). One rule:
whether the `max` of a `delay` is given (`Some` or `None`) is a choice of structure and MUST be decidable at elaboration, so a
param read to decide it is structural; the value of a given `max` stays at row 15 (`analysis`). The row 4 entries of Appendix
B.2.1 and `POSITIONS` are reverted; §8.1.2 says the rule in one sentence and row 15 carries a † note on its `max` that points to
it. The checker (`StructuralSites::presence_roots`) marks only what decides presence: a param that is the `max`, the condition of
an `if` and the scrutinee and guards of a `match` that choose between its arms, followed through parentheses, blocks, `let`s and
a value input to each caller's argument (the T602 argument map, R3-1); `Some(k * 1n)` leaves `k` non-structural; any other form
(a call, a method) is decided by all it reads. A `max` whose presence no fold settles before the run (`if temperature().is_some()
{ .. } else { None }`) is `E0452` at the `td`, its message saying that whether the `max` is given is not settled before the run;
no new code. The `E0452` row of Part IV names it.

## R2-1, R2-2: a `max` the check cannot settle is decided per instance

The check refuses a `td` later than `analysis` only where the `max` is `None` in every reading (§14.6.2: with a `max`, `td` MAY be
any expression of stage at most `continuous`). A `max` it cannot settle is folded per instance by elaboration, which says `E0452` at
the `td` where an instance holds `None`, never `P0004`.
