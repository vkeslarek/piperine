# Phase 6 compatibility rulings

## T655: rows win over §8.3.10 (2026-12-22, the v6a-check verification)

One fault is said once, by its position. A continuous result read where a row of Appendix B.2.1 refuses a probe (row 1 const
initializer, row 7 param default, row 9 `where`) is that row's fault (`E0188`, `E0321`, the stage chain naming the result), never
`E0354` besides. Measured: with the const-read path of `judge_const_reads` made to panic, no test of the 50 targets of
`piperine-language` reached it, so the path was removed. `E0354` stays for the `Event` result outside an event position only.
`docs/spec/part_iii_structure.md` §8.3.10 and the `E0354` row say so.

## R2-3: an optional input of a core module is a choice of structure (2026-12-22, PARA REVISAO for the user)

Ruling of the orchestrator, taken while the user was away and marked for the user's review. The general rule: a param whose value
elaboration consumes is structural. The `max` of a core module's optional input (`delay(x, td, pm)`) is consumed by elaboration,
which folds it to lower the site, so the params it reads (a param, a condition or a scrutinee that chooses it) are a choice of
structure of row 4. `docs/spec/part_iii_structure.md` §8.1.2 and the row 4 text of Appendix B.2.1 say so; the checker marks them
(`StructuralSites`) and `KeyParams` reads the checker, so the two agree with no special case. Elaboration keeps only the value
inputs, which are no params.

## R2-1, R2-2: a `max` the check cannot settle is decided per instance

The check refuses a `td` later than `analysis` only where the `max` is `None` in every reading (§14.6.2: with a `max`, `td` MAY be
any expression of stage at most `continuous`). A `max` it cannot settle is folded per instance by elaboration, which says `E0452` at
the `td` where an instance holds `None`, never `P0004`.
