# Phase 6 compatibility rulings

## T655: rows win over §8.3.10 (2026-12-22, the v6a-check verification)

One fault is said once, by its position. A continuous result read where a row of Appendix B.2.1 refuses a probe (row 1 const
initializer, row 7 param default, row 9 `where`) is that row's fault (`E0188`, `E0321`, the stage chain naming the result), never
`E0354` besides. Measured: with the const-read path of `judge_const_reads` made to panic, no test of the 50 targets of
`piperine-language` reached it, so the path was removed. `E0354` stays for the `Event` result outside an event position only.
`docs/spec/part_iii_structure.md` §8.3.10 and the `E0354` row say so.
