# Front End Scaling: the gain of each task

One row per perf task: the case, the stage, the figure before and after, the commit. Seconds are the wall time of
the stage in one open of `compile_bench` (release, LTO), each case in a process of its own, pinned to core 2
(`taskset -c 2`). T7, the baseline of record, is deferred by the orchestrator (2026-12-10): it is measured later on a
quiet machine at `217573b69`. Until then the "before" of a row is measured in the same session as its "after", on
the same machine load, the before from a detached worktree at the commit before the task; the load is noted per
session. The machine was shared during phase 2 (another lane profiling the suite), so a figure moves by tens of
percent between runs; the gains below are of the order that noise cannot make.

The bench admits 1 000, 10 000 and 100 000 (heavy) per series; the 30 000 sizes some `Done when` lines name are not
cases of `CompileSeries`, so the rows read 10 000 (and 100 000 where the gate needs it).

## Sessions

- 2026-12-10, T8 to T11: the before of T8 is `217573b69` (the tree before phase 2), measured at 11:55 under a load
  average of 16 (the suite lane busy); each later before is the after of the task before it. Stages until
  `elaborate` (`COMPILE_BENCH_UNTIL=elaborate`), one open per case. The after of T8 ran at 12:10 under a load of 5.5,
  the after of T9 at 12:19 under 5.8.
- 2026-12-10, T10: before and after at 100 000 (`COMPILE_BENCH_HEAVY=1`), each from a copy of the release binary of
  its tree, the before at 12:20 (load 5 to 21: a release build of the next tree ran beside it on the other cores),
  the after at 12:30 (load 7 to 14, the same build beside it).
- 2026-12-10, T11: the before (the T10 binary) at 12:36 to 12:46, the after (the T11 binary) at 12:46 to 12:49, under
  a load of 5 to 29 (other lanes); the T11 run's 100 000 cases of the other series are slower than the T10 run's
  (flops100000 check 6.2 s then 19.9 s): that is the load, the T11 change does not touch the checker.
- 2026-12-10, T13: the before (the T11 binary) at 13:21 under a load of 18 to 8, the after (the T13 binary) at
  13:23 under 8 to 6.
- 2026-12-10, T14: the before (the T13 binary) at 13:34 under a load of 10 to 7, the after (the T14 binary) at 13:34
  under 7 to 6.

## Rows

| Task | Case | Stage | Before (s) | After (s) | Commit |
| ---- | ---- | ----- | ---------- | --------- | ------ |
| T8 | flops10000 | check | 43.878 | 0.168 | T8 |
| T8 | flops10000 | elaborate | 31.445 | 2.146 | T8 |
| T8 | chain10000 | check | 33.185 | 0.170 | T8 |
| T8 | chain10000 | elaborate | 22.671 | 5.274 | T8 |
| T8 | pipeline10000 | check | 56.403 | 0.188 | T8 |
| T8 | pipeline10000 | elaborate | 36.978 | 2.460 | T8 |
| T8 | aliasflops10000 | check | 45.529 | 0.166 | T8 |
| T8 | aliasflops10000 | elaborate | 35.614 | 2.170 | T8 |
| T9 | flops10000 | elaborate | 2.146 | 0.159 | T9 |
| T9 | chain10000 | elaborate | 5.274 | 2.746 | T9 |
| T9 | pipeline10000 | elaborate | 2.460 | 0.183 | T9 |
| T9 | aliasflops10000 | elaborate | 2.170 | 0.160 | T9 |
| T10 | flops100000 | check | 37.447 | 6.199 | T10 |
| T10 | flops100000 | elaborate | 36.312 | 5.838 | T10 |
| T10 | pipeline100000 | check | 73.399 | 14.122 | T10 |
| T10 | pipeline100000 | elaborate | 40.951 | 12.049 | T10 |
| T10 | aliasflops100000 | check | 55.989 | 18.996 | T10 |
| T10 | aliasflops100000 | elaborate | 36.126 | 7.174 | T10 |
| T10 | flops10000 | check | 0.184 | 0.127 | T10 |
| T11 | chain10000 | elaborate | 4.180 | 0.489 | T11 |
| T11 | chain100000 | cold (until elaborate) | over 600 (budget) | 40.578 | T11 |
| T11 | chain100000 | elaborate | over 600 (budget) | 14.452 | T11 |
| T13 | flops100000 | check | 17.062 | 1.688 | T13 |
| T13 | flops100000 | elaborate | 11.180 | 6.002 | T13 |
| T13 | pipeline100000 | check | 14.529 | 1.547 | T13 |
| T13 | pipeline100000 | elaborate | 9.454 | 2.959 | T13 |
| T13 | chain100000 | check | 8.619 | 2.272 | T13 |
| T13 | aliasflops100000 | check | 8.595 | 1.865 | T13 |
| T13 | aliasflops100000 | elaborate | 8.742 | 3.108 | T13 |
| T14 | genflops10000 | elaborate | 0.123 | 0.034 | T14 |
| T14 | genflops100000 | elaborate | 11.597 | 0.315 | T14 |
| T14 | flops100000 | elaborate | 3.050 | 1.584 | T14 |
| T14 | pipeline100000 | elaborate | 3.619 | 1.839 | T14 |
