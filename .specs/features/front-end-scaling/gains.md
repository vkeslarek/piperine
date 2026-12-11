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
- 2026-12-10, T16: the before (the T15 binary, `3a9296e3b`) and the after (the T16 binary) alternated twice at 13:58,
  under a load of 10.2 to 6.8 (this lane's gate on the other cores). Stages until `print` (`COMPILE_BENCH_UNTIL=print`).
  The bench has no 30 000 case: the rows are 10 000.
- 2026-12-10, T17: the before (the T16 binary) and the after (the T17 binary) alternated twice at 14:16 at 10 000 under
  a load of 1.8 to 1.7, then at 100 000 (`COMPILE_BENCH_HEAVY=1`, budget 400 s) one after the other from 14:17 to
  14:37 under a load of 1.6 to 2.4 (this lane's builds on the other cores). Stages until `plan`.
- 2026-12-10, T18: the before (the T17 binary) and the after (the T18 binary) alternated twice at 14:35, at 10 000
  until `plan`, under a load of 2.4 to 2.0.
- 2026-12-10, T19: the before (the T18 binary) and the after (the T19 binary) alternated twice at 14:48 at 10 000
  until `print`, under a load of 17.9 to 13.0 (another lane's builds on the other cores; core 2 alone); then the
  T19 binary at 100 000 at 14:49 (load 11.6) and the T18 binary on `grid100000` at 14:50 (load 7.4). The 100 000
  rows of flops and pipeline compare with the T17 binary's figures, the T18 binary not being run there.
- 2026-12-10, T20: the before (the T19 binary) and the after (the T20 binary) alternated twice at 15:05 at 10 000
  until `print`, under a load of 11.8 to 25.5 (other lanes' builds on the other cores; core 2 alone), then each once
  at 100 000 from 15:06 to 15:09 under a load of 25.5 to 19.1.
- 2026-12-10, T21: the before (the T20 binary) and the after (the T21 binary) alternated twice from 15:30 to 15:37,
  at 10 000 through `bind` (each open built by `rustc` on core 2), under a load of 2.1 to 6.7.
- 2026-12-10, T24 and T25: the T23 binary (`6acb94984`), the T24 binary (`e76d3a958`) and the T25 binary
  (`a65fd9bf0`) alternated twice from 16:41 to 16:45, whole opens (cold, warm and a run) of `flops10000` and
  `chain10000`, each library built by `rustc` on core 2, under a load of 1.0 to 2.0 (nothing else running). The
  T23 binary leaves `table_bytes` at 0: the bench filled it from T24 on. T24 adds the table file and its readers
  (inlined into the runtime): the source grows by 422 bytes and the build by 1.4 s to 1.6 s on `flops10000` and
  0.3 s to 1.8 s on `chain10000`, a cost the rows of T25 pay back. T25 moves every discrete pin (the params among
  them) into the table: the source of `flops10000` from 4.64 MB to 2.79 MB, of `chain10000` from 4.39 MB to
  1.17 MB, the table to 786 kB and 770 kB. Each row is the mean of the two rounds.
- 2026-12-10, T26 and T27: the T25 binary (`a65fd9bf0`), the T26 binary (`bb337195c`) and the T27 binary
  (`00a372742`), whole opens, each library built by `rustc` on core 2 with nothing else running (load 1.8 to 3.0):
  `grid100000` once per binary from 17:15 to 17:21, then `flops10000`, `pipeline10000`, `chain10000` and `grid10000`
  alternated twice from 17:21 to 17:23 (the 10 000 rows are the means of the two rounds). An earlier run of the T26
  binary on `grid100000` at 17:01, beside this lane's build (load 2 to 12), built in 248.9 s; it is not a row, the
  quiet run is. The sources: `grid100000` 28.8 MB (T25), 20.7 MB (T26), 33 kB (T27), its table 190 kB, 3.39 MB,
  6.99 MB; at 10 000 every series prints 31 kB to 37 kB of source after T27 (`flops10000` 2.79 MB at T25, 2.06 MB at
  T26). `rustc`'s peak resident memory on `grid100000` (`/usr/bin/time` around it, through a `rustc` on `PATH` that
  wraps the toolchain's): 2.08 GB (T25), 1.99 GB (T26), 0.33 GB (T27). `chain10000` builds 0.25 s slower at T27 than
  at T26: the place readers are code every unit carries.
- 2026-12-10, T26, what `rustc` holds per table byte: the same entry built twice by the same wrapper, once with its
  table and once with a table of a header alone (16 bytes), the difference of `rustc`'s peak resident memory over the
  difference of the bytes. `grid100000` at T26: 1 988 444 kB against 1 984 900 kB for 3 389 884 bytes, 1.07 bytes
  per table byte (the peak is the code's: the table is held before it). At T27, where the table is most of what
  `rustc` reads: 334 668 kB against 227 136 kB for 6 990 324 bytes, 15.8 bytes per table byte, under the 19 of
  design.md §6.4; the build 2.30 s against 2.14 s.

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
| T16 | flops10000 | print | 0.416 | 0.100 | T16 |
| T16 | pipeline10000 | print | 0.493 | 0.104 | T16 |
| T16 | chain10000 | print | 0.319 | 0.104 | T16 |
| T16 | aliasflops10000 | print | 0.305 | 0.100 | T16 |
| T17 | flops10000 | plan | 0.351 | 0.258 | T17 |
| T17 | pipeline10000 | plan | 0.988 | 0.872 | T17 |
| T17 | chain10000 | plan | 0.293 | 0.190 | T17 |
| T17 | aliasflops10000 | plan | 0.347 | 0.264 | T17 |
| T17 | flops100000 | plan | 129.626 | 109.587 | T17 |
| T17 | pipeline100000 | plan | 385.134 | 316.208 | T17 |
| T18 | flops10000 | plan | 0.257 | 0.207 | T18 |
| T18 | pipeline10000 | plan | 0.906 | 0.829 | T18 |
| T18 | chain10000 | plan | 0.197 | 0.142 | T18 |
| T18 | aliasflops10000 | plan | 0.264 | 0.212 | T18 |
| T19 | flops10000 | plan | 0.350 | 0.085 | T19 |
| T19 | pipeline10000 | plan | 2.303 | 0.233 | T19 |
| T19 | chain10000 | plan | 0.226 | 0.117 | T19 |
| T19 | grid10000 | plan | 0.299 | 0.053 | T19 |
| T19 | aliasflops10000 | plan | 0.381 | 0.134 | T19 |
| T19 | grid100000 | plan | 121.522 | 0.810 | T19 |
| T19 | flops100000 | plan | 109.587 | 1.284 | T19 |
| T19 | pipeline100000 | plan | 316.208 | 14.836 | T19 |
| T20 | flops10000 | print | 0.229 | 0.118 | T20 |
| T20 | pipeline10000 | print | 0.329 | 0.129 | T20 |
| T20 | chain10000 | print | 0.236 | 0.131 | T20 |
| T20 | aliasflops10000 | print | 0.315 | 0.122 | T20 |
| T20 | flops100000 | plan | 1.729 | 0.922 | T20 |
| T20 | pipeline100000 | plan | 22.249 | 3.230 | T20 |
| T20 | chain100000 | plan | 10.148 | 1.842 | T20 |
| T20 | flops100000 | print | 3.171 | 0.455 | T20 |
| T20 | pipeline100000 | print | 1.586 | 1.242 | T20 |
| T20 | chain100000 | print | 2.134 | 1.345 | T20 |
| T21 | flops10000 | bind | 0.064 | 0.063 | T21 |
| T21 | pipeline10000 | bind | 0.930 | 0.106 | T21 |
| T21 | chain10000 | bind | 0.082 | 0.085 | T21 |
| T21 | grid10000 | bind | 0.061 | 0.059 | T21 |
| T24 | flops10000 | build | 13.327 | 14.896 | T24 |
| T24 | chain10000 | build | 32.686 | 33.734 | T24 |
| T25 | flops10000 | build | 14.896 | 3.405 | T25 |
| T25 | chain10000 | build | 33.734 | 3.080 | T25 |
| T25 | flops10000 | cold | 15.718 | 4.155 | T25 |
| T25 | chain10000 | cold | 34.584 | 3.905 | T25 |
| T26 | grid100000 | build | 178.012 | 174.931 | T26 |
| T26 | flops10000 | build | 3.402 | 3.261 | T26 |
| T26 | pipeline10000 | build | 4.754 | 3.570 | T26 |
| T26 | chain10000 | build | 3.129 | 2.042 | T26 |
| T26 | grid10000 | build | 3.520 | 3.397 | T26 |
| T27 | grid100000 | build | 174.931 | 2.361 | T27 |
| T27 | grid100000 | cold | 176.216 | 3.557 | T27 |
| T27 | flops10000 | build | 3.261 | 2.155 | T27 |
| T27 | pipeline10000 | build | 3.570 | 2.352 | T27 |
| T27 | chain10000 | build | 2.042 | 2.289 | T27 |
| T27 | grid10000 | build | 3.397 | 2.243 | T27 |

## The front end at 100 000 (T15)

Run 2026-12-10 13:36 to 13:37, load average 4.8 to 3.3, the bench binary of the tree at `0d2531f49` (T14), release,
on core 2 alone: `COMPILE_BENCH_UNTIL=elaborate COMPILE_BENCH_HEAVY=1 COMPILE_BENCH_GATE=1 COMPILE_BENCH=flops,pipeline,chain,grid,genflops,aliasflops`.
The target passed under `COMPILE_BENCH_GATE=1`: every `GATE FS-P2.1` line (six series, three stages) prints `PASS`.
The bench prints no `GATE FS-P2.1 all` line; the eighteen lines are its whole verdict. The stage seconds of each
case (the rest of each `COMPILE` line is zero or memory, an open stopped after elaborate):

```text
COMPILE flops1000 n=1000 cold_s=0.095 load_s=0.069 check_s=0.013 elaborate_s=0.013
COMPILE flops10000 n=10000 cold_s=0.662 load_s=0.362 check_s=0.140 elaborate_s=0.160
COMPILE flops100000 n=100000 cold_s=6.392 load_s=3.640 check_s=1.333 elaborate_s=1.419
COMPILE pipeline1000 n=1000 cold_s=0.088 load_s=0.062 check_s=0.012 elaborate_s=0.014
COMPILE pipeline10000 n=10000 cold_s=0.664 load_s=0.384 check_s=0.127 elaborate_s=0.154
COMPILE pipeline100000 n=100000 cold_s=7.236 load_s=3.842 check_s=1.541 elaborate_s=1.853
COMPILE chain1000 n=1000 cold_s=0.080 load_s=0.057 check_s=0.010 elaborate_s=0.012
COMPILE chain10000 n=10000 cold_s=0.564 load_s=0.328 check_s=0.106 elaborate_s=0.130
COMPILE chain100000 n=100000 cold_s=6.320 load_s=3.400 check_s=1.331 elaborate_s=1.589
COMPILE grid1000 n=1000 cold_s=0.074 load_s=0.054 check_s=0.010 elaborate_s=0.011
COMPILE grid10000 n=10000 cold_s=0.090 load_s=0.054 check_s=0.010 elaborate_s=0.025
COMPILE grid100000 n=100000 cold_s=0.233 load_s=0.055 check_s=0.011 elaborate_s=0.166
COMPILE genflops1000 n=1000 cold_s=0.037 load_s=0.031 check_s=0.002 elaborate_s=0.004
COMPILE genflops10000 n=10000 cold_s=0.069 load_s=0.031 check_s=0.002 elaborate_s=0.037
COMPILE genflops100000 n=100000 cold_s=0.394 load_s=0.031 check_s=0.002 elaborate_s=0.361
COMPILE aliasflops1000 n=1000 cold_s=0.075 load_s=0.054 check_s=0.010 elaborate_s=0.011
COMPILE aliasflops10000 n=10000 cold_s=0.528 load_s=0.298 check_s=0.107 elaborate_s=0.123
COMPILE aliasflops100000 n=100000 cold_s=6.432 load_s=3.199 check_s=1.585 elaborate_s=1.648
FIGURE FS-P2.1 flops load T(1000)=0.069 T(10000)=0.362 T(100000)=3.640 marginal_lower=3.256e-5 marginal_upper=3.642e-5 ratio=1.12
GATE FS-P2.1 flops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops check T(1000)=0.013 T(10000)=0.140 T(100000)=1.333 marginal_lower=1.411e-5 marginal_upper=1.326e-5 ratio=0.94
GATE FS-P2.1 flops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops elaborate T(1000)=0.013 T(10000)=0.160 T(100000)=1.419 marginal_lower=1.633e-5 marginal_upper=1.399e-5 ratio=0.86
GATE FS-P2.1 flops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline load T(1000)=0.062 T(10000)=0.384 T(100000)=3.842 marginal_lower=3.578e-5 marginal_upper=3.842e-5 ratio=1.07
GATE FS-P2.1 pipeline load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline check T(1000)=0.012 T(10000)=0.127 T(100000)=1.541 marginal_lower=1.278e-5 marginal_upper=1.571e-5 ratio=1.23
GATE FS-P2.1 pipeline check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline elaborate T(1000)=0.014 T(10000)=0.154 T(100000)=1.853 marginal_lower=1.556e-5 marginal_upper=1.888e-5 ratio=1.21
GATE FS-P2.1 pipeline elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain load T(1000)=0.057 T(10000)=0.328 T(100000)=3.400 marginal_lower=3.011e-5 marginal_upper=3.413e-5 ratio=1.13
GATE FS-P2.1 chain load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain check T(1000)=0.010 T(10000)=0.106 T(100000)=1.331 marginal_lower=1.067e-5 marginal_upper=1.361e-5 ratio=1.28
GATE FS-P2.1 chain check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain elaborate T(1000)=0.012 T(10000)=0.130 T(100000)=1.589 marginal_lower=1.311e-5 marginal_upper=1.621e-5 ratio=1.24
GATE FS-P2.1 chain elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid load T(1000)=0.054 T(10000)=0.054 T(100000)=0.055 marginal_lower=0.000e0 marginal_upper=1.111e-8 ratio=inf
GATE FS-P2.1 grid load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid check T(1000)=0.010 T(10000)=0.010 T(100000)=0.011 marginal_lower=0.000e0 marginal_upper=1.111e-8 ratio=inf
GATE FS-P2.1 grid check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid elaborate T(1000)=0.011 T(10000)=0.025 T(100000)=0.166 marginal_lower=1.556e-6 marginal_upper=1.567e-6 ratio=1.01
GATE FS-P2.1 grid elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops load T(1000)=0.031 T(10000)=0.031 T(100000)=0.031 marginal_lower=0.000e0 marginal_upper=0.000e0 ratio=0.00
GATE FS-P2.1 genflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops check T(1000)=0.002 T(10000)=0.002 T(100000)=0.002 marginal_lower=0.000e0 marginal_upper=0.000e0 ratio=0.00
GATE FS-P2.1 genflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops elaborate T(1000)=0.004 T(10000)=0.037 T(100000)=0.361 marginal_lower=3.667e-6 marginal_upper=3.600e-6 ratio=0.98
GATE FS-P2.1 genflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops load T(1000)=0.054 T(10000)=0.298 T(100000)=3.199 marginal_lower=2.711e-5 marginal_upper=3.223e-5 ratio=1.19
GATE FS-P2.1 aliasflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops check T(1000)=0.010 T(10000)=0.107 T(100000)=1.585 marginal_lower=1.078e-5 marginal_upper=1.642e-5 ratio=1.52
GATE FS-P2.1 aliasflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops elaborate T(1000)=0.011 T(10000)=0.123 T(100000)=1.648 marginal_lower=1.244e-5 marginal_upper=1.694e-5 ratio=1.36
GATE FS-P2.1 aliasflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
```

## The plan and the print at 100 000 (T22)

`COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1 COMPILE_BENCH_UNTIL=print COMPILE_BENCH=flops,pipeline,chain,grid,genflops,aliasflops`,
the release bench binary of the tree of T21 (`9c00fcd30`; the census commit after it changes no code), pinned with
`taskset -c 2`, alone on that core, from 15:37:34 to 15:38:25 on 2026-12-10, load 1.5 at the start and 3.0 at the end
(this lane's guards building on the other cores); 21 GB of memory available. 1 000, 10 000 and 100 000 of each series.
Every `GATE FS-P3.1` prints `PASS` (the FS-P2.1 lines of the same run pass too). The FS-P3.1 lines:

```text
FIGURE FS-P3.1 flops plan T(1000)=0.004 T(10000)=0.046 T(100000)=0.688 marginal_lower=4.667e-6 marginal_upper=7.133e-6 ratio=1.53
GATE FS-P3.1 flops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops print T(1000)=0.003 T(10000)=0.031 T(100000)=0.508 marginal_lower=3.111e-6 marginal_upper=5.300e-6 ratio=1.70
GATE FS-P3.1 flops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline plan T(1000)=0.009 T(10000)=0.138 T(100000)=1.319 marginal_lower=1.433e-5 marginal_upper=1.312e-5 ratio=0.92
GATE FS-P3.1 pipeline plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline print T(1000)=0.005 T(10000)=0.058 T(100000)=0.419 marginal_lower=5.889e-6 marginal_upper=4.011e-6 ratio=0.68
GATE FS-P3.1 pipeline print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain plan T(1000)=0.004 T(10000)=0.058 T(100000)=0.987 marginal_lower=6.000e-6 marginal_upper=1.032e-5 ratio=1.72
GATE FS-P3.1 chain plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain print T(1000)=0.003 T(10000)=0.039 T(100000)=0.693 marginal_lower=4.000e-6 marginal_upper=7.267e-6 ratio=1.82
GATE FS-P3.1 chain print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid plan T(1000)=0.007 T(10000)=0.060 T(100000)=0.609 marginal_lower=5.889e-6 marginal_upper=6.100e-6 ratio=1.04
GATE FS-P3.1 grid plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid print T(1000)=0.005 T(10000)=0.009 T(100000)=0.024 marginal_lower=4.444e-7 marginal_upper=1.667e-7 ratio=0.38
GATE FS-P3.1 grid print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops plan T(1000)=0.002 T(10000)=0.014 T(100000)=0.213 marginal_lower=1.333e-6 marginal_upper=2.211e-6 ratio=1.66
GATE FS-P3.1 genflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops print T(1000)=0.000 T(10000)=0.001 T(100000)=0.013 marginal_lower=1.111e-7 marginal_upper=1.333e-7 ratio=1.20
GATE FS-P3.1 genflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops plan T(1000)=0.008 T(10000)=0.081 T(100000)=0.684 marginal_lower=8.111e-6 marginal_upper=6.700e-6 ratio=0.83
GATE FS-P3.1 aliasflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops print T(1000)=0.006 T(10000)=0.056 T(100000)=0.449 marginal_lower=5.556e-6 marginal_upper=4.367e-6 ratio=0.79
GATE FS-P3.1 aliasflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
```

## The fused run with the tables as bytes (T28)

`Run bench` as the run of record of `digital-performance` (T67 of that feature) ran it: one `DIGITAL_BENCH` group per
process, each pinned with `taskset -c 2` under `DIGITAL_BENCH_GATE=1` and `systemd-run --user --scope -p MemoryMax=4500M`
(counter64, fsm, dpwm, sparse10000, chain10, flops100, pipeline10, counter64,sparse10000), Verilator 5.032 on `PATH`;
then `Run bench` itself (every default case in one process, 18:06:32 to 18:07:47 on 2026-12-10, load 7.6 at the start,
falling from this lane's guard build, and 3.9 at the end), `digital_bench_heap` with `DIGITAL_BENCH_LONG=1`
(`DP-P1.2`, `DP-P1.3`, `DP-P3.3`) and the capped run of `counter64` (`DP-P1.1`). The release binary is the tree of
`e49b33540` (the fix below). Every gate that passed in the run of record passes; `DP-P3.3 dpwm`, the one `FAIL` of the
run of record, fixed later in `digital-performance`, passes too. The two sets of lines, the run of record on the left:

| Run of record (`digital-performance`, T67) | This run (T28) |
| --- | --- |
| `DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes with probe = cycles PASS` | `DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes with probe = cycles PASS` |
| `DP-P1.2 counter64 peak(20000000)-peak(2000000) = 0.0 MiB <= 16 MiB PASS` | `DP-P1.2 counter64 peak(20000000)-peak(2000000) = 0.0 MiB <= 16 MiB PASS` |
| `DP-P1.3 flops1000 peak(10000)-peak(1000) = 0.0 MiB <= 16 MiB PASS` | `DP-P1.3 flops1000 peak(10000)-peak(1000) = 0.0 MiB <= 16 MiB PASS` |
| `DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS` | `DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS` |
| `DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS` | `DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS` |
| `DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (flops100000 not selected)` | `DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (flops100000 not selected)` |
| `DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS` | `DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS` |
| `DP-P3.3 dpwm allocations/call = 0.1538 < 0.01 FAIL` | `DP-P3.3 dpwm allocations/call = 0.0000 < 0.01 PASS` |
| `DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS` | `DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS` |
| `DP-P5.11 flops1000 ratio(N)/ratio(100) = 0.79 <= 1.5 PASS` | `DP-P5.11 flops1000 ratio(N)/ratio(100) = 0.84 <= 1.5 PASS` |
| `DP-P5.11 flops10000 ratio(N)/ratio(100) = 1.00 <= 1.5 PASS` | `DP-P5.11 flops10000 ratio(N)/ratio(100) = 1.06 <= 1.5 PASS` |
| `DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (flops100000 not selected)` | `DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (flops100000 not selected)` |
| `DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.78 <= 1.5 PASS` | `DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.79 <= 1.5 PASS` |
| `DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 1.18 <= 1.5 PASS` | `DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 1.16 <= 1.5 PASS` |
| `DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100000 not selected)` | `DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100000 not selected)` |
| `DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.29 <= 1.5 PASS` | `DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.20 <= 1.5 PASS` |
| `DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.26 <= 1.5 PASS` | `DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.19 <= 1.5 PASS` |
| `DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100000 not selected)` | `DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100000 not selected)` |
| `DP-P5.14 dpwm fused Dpwm, Never PASS` | `DP-P5.14 dpwm fused Dpwm, Never PASS` |
| `DP-P5.14 pipeline100_require fused 100/100 PASS` | `DP-P5.14 pipeline100_require fused 100/100 PASS` |
| `DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS` | `DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS` |
| `DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS` | `DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS` |
| `DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS` | `DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS` |

The `SKIPPED` lines of `digital_bench` for `DP-P1.1`, `DP-P1.2`, `DP-P1.3` and `DP-P3.3` (`judged by digital_bench_heap`,
`judged by the capped run`) are left out of the right column: the right column holds the line of the run that judges each.

**The first run of T28 was slower, and the cause was fixed in T27's code.** At `8d4fcd269` (T27) every gate passed, but
the fused series ran slower than at T23 (`6acb94984`, the tree before the tables): `flops10000` 334 916 ns/cycle against
213 474, `pipeline10000` 376 370 against 273 411, `DP-P5.11 pipeline10000` at 1.43 of its 1.5. Two costs came with
reading the rows at run time where they were `static` arrays: a kernel indexed a `&[u32]` row of unknown length, a bound
check per cell, where it indexed a `[u32; W]` row; and each `TriggerPlace` held its fired bytes in a vector of its own.
`e49b33540` walks each run table as rows of the constant width the printer knows (`as_chunks::<W>()`, the width checked
once when the table is read, `ROW_WIDTHS`), and a trigger names a run of one vector of fired bytes, `Copy` again. ns/cycle,
each figure one process pinned to core 2, load 1.6 to 2.0 (two rounds of each binary, alternated):

| Case | T23 (before the tables) | T27 | T27 + `e49b33540` |
| --- | --- | --- | --- |
| counter64 | 2 219 / 2 459 | 2 555 | 2 268 / 2 519 |
| flops100 | 4 656 / 4 433 | 5 134 | 5 022 / 4 794 |
| flops1000 | 23 109 / 22 573 | 28 836 | 26 723 / 26 416 |
| flops10000 | 213 474 / 202 260 | 334 916 | 252 336 / 238 227 |
| pipeline100 | 5 635 / 5 810 | 6 450 | 5 807 / 5 955 |
| pipeline1000 | 27 730 / 25 847 | 30 351 | 29 800 / 27 592 |
| pipeline10000 | 273 411 / 272 726 | 376 370 | 294 962 / 295 277 |

What is left: `flops10000` about 20 % and `pipeline10000` about 8 % over T23, `flops1000` about 15 %; the small cases
are within the spread of two runs. The gates hold with room (`DP-P5.11` flops10000 1.06, pipeline10000 1.16, against
1.00 and 1.18 in the run of record). The places still live in vectors behind a `OnceLock`, one indirection more per
read than a `static`; closing the rest is left to the profile of Phase 5 (T29), which names the sites.

## The phase gate of Phase 4 (`Run compile`)

`Run compile` (`COMPILE_BENCH_GATE=1`, the default cases, 1 000 and 10 000 of the six series), the release bench binary of `37c1b02de`, pinned with `taskset -c 2`, alone on that core, 18:16:45 to 18:17:23 on 2026-12-10, load 1.8 at the start and 2.0 at the end. 12 tests pass. Every `GATE FS-P5.2` prints `PASS`; the gates that need the 100 000 or 1 000 000 cases print `SKIPPED (no ... in this run)` (they are the heavy runs of Phases 5 and 6, and `FS-P4.6`, the build at 100 000, was measured per task above: `grid100000` builds in 2.361 s at T27). The 10 000 rows and the gate lines that judge:

```text
COMPILE flops10000 n=10000 cold_s=2.585 warm_s=0.765 build_s=1.921 library_s=0.026 source_bytes=31077
COMPILE pipeline10000 n=10000 cold_s=3.268 warm_s=0.976 build_s=2.288 library_s=0.029 source_bytes=37652
COMPILE chain10000 n=10000 cold_s=3.048 warm_s=0.835 build_s=2.224 library_s=0.027 source_bytes=32767
COMPILE grid10000 n=10000 cold_s=2.350 warm_s=0.202 build_s=2.149 library_s=0.010 source_bytes=32966
COMPILE genflops10000 n=10000 cold_s=2.574 warm_s=0.524 build_s=2.045 library_s=0.007 source_bytes=29232
COMPILE aliasflops10000 n=10000 cold_s=2.886 warm_s=0.768 build_s=2.132 library_s=0.027 source_bytes=31077
GATE FS-P5.2 flops10000 cold <= 5 s PASS
GATE FS-P5.2 pipeline10000 cold <= 5 s PASS
GATE FS-P5.2 chain10000 cold <= 5 s PASS
GATE FS-P5.2 grid10000 cold <= 5 s PASS
GATE FS-P5.2 genflops10000 cold <= 5 s PASS
GATE FS-P5.2 aliasflops10000 cold <= 5 s PASS
GATE FS-P5.2 all worst of 6 PASS
```

## The open at 100 000, before Phase 5's sites (T29)

`Run compileheavy` (`COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1`), the release bench binary of `19466bcf1`, pinned with `taskset -c 2`, alone on that core, 18:28:39 to 18:31:28 on 2026-12-10, load 1.2 at the start and 2.1 at the end; 20 GB of memory available. T29 changes no code: this is the run the profile of `profile-100k.md` reads, and the figures T31's rows start from. 11 tests pass, `the_compile_bench` fails under the gate flag (the bind lines below). The `COMPILE` lines (stage seconds; bytes and memory cut) and every `FIGURE` and `GATE` line of FS-P2.1 to FS-P5.3 and FS-NN.3:

```text
COMPILE flops1000 n=1000 cold_s=1.934 warm_s=0.096 load_s=0.054 check_s=0.011 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=1.840 library_s=0.008 bind_s=0.005
COMPILE flops10000 n=10000 cold_s=2.558 warm_s=0.670 load_s=0.290 check_s=0.108 elaborate_s=0.122 plan_s=0.029 print_s=0.030 build_s=1.900 library_s=0.024 bind_s=0.056
COMPILE flops100000 n=100000 cold_s=9.698 warm_s=7.575 load_s=3.046 check_s=1.293 elaborate_s=1.379 plan_s=0.356 print_s=0.401 build_s=2.307 library_s=0.201 bind_s=0.715
COMPILE pipeline1000 n=1000 cold_s=2.127 warm_s=0.130 load_s=0.063 check_s=0.011 elaborate_s=0.014 plan_s=0.005 print_s=0.003 build_s=2.014 library_s=0.009 bind_s=0.008
COMPILE pipeline10000 n=10000 cold_s=3.316 warm_s=0.982 load_s=0.445 check_s=0.147 elaborate_s=0.177 plan_s=0.066 print_s=0.034 build_s=2.310 library_s=0.029 bind_s=0.107
COMPILE pipeline100000 n=100000 cold_s=14.680 warm_s=11.461 load_s=4.258 check_s=1.715 elaborate_s=1.991 plan_s=0.850 print_s=0.408 build_s=2.817 library_s=0.244 bind_s=2.396
COMPILE chain1000 n=1000 cold_s=2.304 warm_s=0.118 load_s=0.062 check_s=0.011 elaborate_s=0.013 plan_s=0.003 print_s=0.003 build_s=2.195 library_s=0.010 bind_s=0.007
COMPILE chain10000 n=10000 cold_s=3.042 warm_s=0.823 load_s=0.370 check_s=0.120 elaborate_s=0.143 plan_s=0.039 print_s=0.032 build_s=2.225 library_s=0.027 bind_s=0.086
COMPILE chain100000 n=100000 cold_s=12.703 warm_s=9.791 load_s=3.736 check_s=1.452 elaborate_s=1.722 plan_s=0.527 print_s=0.429 build_s=2.513 library_s=0.229 bind_s=2.096
COMPILE grid1000 n=1000 cold_s=2.247 warm_s=0.113 load_s=0.061 check_s=0.011 elaborate_s=0.012 plan_s=0.003 print_s=0.003 build_s=2.142 library_s=0.009 bind_s=0.006
COMPILE grid10000 n=10000 cold_s=2.338 warm_s=0.197 load_s=0.061 check_s=0.011 elaborate_s=0.029 plan_s=0.025 print_s=0.003 build_s=2.140 library_s=0.010 bind_s=0.059
COMPILE grid100000 n=100000 cold_s=3.532 warm_s=1.109 load_s=0.063 check_s=0.013 elaborate_s=0.196 plan_s=0.290 print_s=0.006 build_s=2.313 library_s=0.019 bind_s=0.632
COMPILE genflops1000 n=1000 cold_s=2.146 warm_s=0.084 load_s=0.034 check_s=0.003 elaborate_s=0.004 plan_s=0.001 print_s=0.000 build_s=2.071 library_s=0.007 bind_s=0.027
COMPILE genflops10000 n=10000 cold_s=2.611 warm_s=0.510 load_s=0.058 check_s=0.002 elaborate_s=0.038 plan_s=0.006 print_s=0.000 build_s=2.055 library_s=0.008 bind_s=0.444
COMPILE genflops100000 n=100000 cold_s=20.540 warm_s=18.076 load_s=0.033 check_s=0.002 elaborate_s=0.341 plan_s=0.080 print_s=0.008 build_s=2.082 library_s=0.006 bind_s=17.989
COMPILE aliasflops1000 n=1000 cold_s=2.181 warm_s=0.110 load_s=0.063 check_s=0.012 elaborate_s=0.012 plan_s=0.003 print_s=0.003 build_s=2.073 library_s=0.009 bind_s=0.006
COMPILE aliasflops10000 n=10000 cold_s=2.879 warm_s=0.762 load_s=0.334 check_s=0.126 elaborate_s=0.137 plan_s=0.033 print_s=0.033 build_s=2.123 library_s=0.028 bind_s=0.065
COMPILE aliasflops100000 n=100000 cold_s=10.653 warm_s=8.429 load_s=3.257 check_s=1.440 elaborate_s=1.557 plan_s=0.410 print_s=0.381 build_s=2.609 library_s=0.220 bind_s=0.779
test the_compile_bench_case ... SKIP: the compile bench case runs under `the_compile_bench`, which names its case
FIGURE FS-P2.1 flops load T(1000)=0.054 T(10000)=0.290 T(100000)=3.046 marginal_lower=2.622e-5 marginal_upper=3.062e-5 ratio=1.17
GATE FS-P2.1 flops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops check T(1000)=0.011 T(10000)=0.108 T(100000)=1.293 marginal_lower=1.078e-5 marginal_upper=1.317e-5 ratio=1.22
GATE FS-P2.1 flops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops elaborate T(1000)=0.011 T(10000)=0.122 T(100000)=1.379 marginal_lower=1.233e-5 marginal_upper=1.397e-5 ratio=1.13
GATE FS-P2.1 flops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline load T(1000)=0.063 T(10000)=0.445 T(100000)=4.258 marginal_lower=4.244e-5 marginal_upper=4.237e-5 ratio=1.00
GATE FS-P2.1 pipeline load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline check T(1000)=0.011 T(10000)=0.147 T(100000)=1.715 marginal_lower=1.511e-5 marginal_upper=1.742e-5 ratio=1.15
GATE FS-P2.1 pipeline check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline elaborate T(1000)=0.014 T(10000)=0.177 T(100000)=1.991 marginal_lower=1.811e-5 marginal_upper=2.016e-5 ratio=1.11
GATE FS-P2.1 pipeline elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain load T(1000)=0.062 T(10000)=0.370 T(100000)=3.736 marginal_lower=3.422e-5 marginal_upper=3.740e-5 ratio=1.09
GATE FS-P2.1 chain load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain check T(1000)=0.011 T(10000)=0.120 T(100000)=1.452 marginal_lower=1.211e-5 marginal_upper=1.480e-5 ratio=1.22
GATE FS-P2.1 chain check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain elaborate T(1000)=0.013 T(10000)=0.143 T(100000)=1.722 marginal_lower=1.444e-5 marginal_upper=1.754e-5 ratio=1.21
GATE FS-P2.1 chain elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid load T(1000)=0.061 T(10000)=0.061 T(100000)=0.063 marginal_lower=0.000e0 marginal_upper=2.222e-8 ratio=inf
GATE FS-P2.1 grid load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid check T(1000)=0.011 T(10000)=0.011 T(100000)=0.013 marginal_lower=0.000e0 marginal_upper=2.222e-8 ratio=inf
GATE FS-P2.1 grid check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid elaborate T(1000)=0.012 T(10000)=0.029 T(100000)=0.196 marginal_lower=1.889e-6 marginal_upper=1.856e-6 ratio=0.98
GATE FS-P2.1 grid elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops load T(1000)=0.034 T(10000)=0.058 T(100000)=0.033 marginal_lower=2.667e-6 marginal_upper=-2.778e-7 ratio=0.00
GATE FS-P2.1 genflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops check T(1000)=0.003 T(10000)=0.002 T(100000)=0.002 marginal_lower=-1.111e-7 marginal_upper=0.000e0 ratio=0.00
GATE FS-P2.1 genflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops elaborate T(1000)=0.004 T(10000)=0.038 T(100000)=0.341 marginal_lower=3.778e-6 marginal_upper=3.367e-6 ratio=0.89
GATE FS-P2.1 genflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops load T(1000)=0.063 T(10000)=0.334 T(100000)=3.257 marginal_lower=3.011e-5 marginal_upper=3.248e-5 ratio=1.08
GATE FS-P2.1 aliasflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops check T(1000)=0.012 T(10000)=0.126 T(100000)=1.440 marginal_lower=1.267e-5 marginal_upper=1.460e-5 ratio=1.15
GATE FS-P2.1 aliasflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops elaborate T(1000)=0.012 T(10000)=0.137 T(100000)=1.557 marginal_lower=1.389e-5 marginal_upper=1.578e-5 ratio=1.14
GATE FS-P2.1 aliasflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
GATE FS-P2.1 all worst of 18 PASS
FIGURE FS-P3.1 flops plan T(1000)=0.003 T(10000)=0.029 T(100000)=0.356 marginal_lower=2.889e-6 marginal_upper=3.633e-6 ratio=1.26
GATE FS-P3.1 flops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops print T(1000)=0.003 T(10000)=0.030 T(100000)=0.401 marginal_lower=3.000e-6 marginal_upper=4.122e-6 ratio=1.37
GATE FS-P3.1 flops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops bind T(1000)=0.005 T(10000)=0.056 T(100000)=0.715 marginal_lower=5.667e-6 marginal_upper=7.322e-6 ratio=1.29
GATE FS-P3.1 flops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline plan T(1000)=0.005 T(10000)=0.066 T(100000)=0.850 marginal_lower=6.778e-6 marginal_upper=8.711e-6 ratio=1.29
GATE FS-P3.1 pipeline plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline print T(1000)=0.003 T(10000)=0.034 T(100000)=0.408 marginal_lower=3.444e-6 marginal_upper=4.156e-6 ratio=1.21
GATE FS-P3.1 pipeline print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline bind T(1000)=0.008 T(10000)=0.107 T(100000)=2.396 marginal_lower=1.100e-5 marginal_upper=2.543e-5 ratio=2.31
GATE FS-P3.1 pipeline bind marginal(10000,100000) <= 2 * marginal(1000,10000) FAIL
FIGURE FS-P3.1 chain plan T(1000)=0.003 T(10000)=0.039 T(100000)=0.527 marginal_lower=4.000e-6 marginal_upper=5.422e-6 ratio=1.36
GATE FS-P3.1 chain plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain print T(1000)=0.003 T(10000)=0.032 T(100000)=0.429 marginal_lower=3.222e-6 marginal_upper=4.411e-6 ratio=1.37
GATE FS-P3.1 chain print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain bind T(1000)=0.007 T(10000)=0.086 T(100000)=2.096 marginal_lower=8.778e-6 marginal_upper=2.233e-5 ratio=2.54
GATE FS-P3.1 chain bind marginal(10000,100000) <= 2 * marginal(1000,10000) FAIL
FIGURE FS-P3.1 grid plan T(1000)=0.003 T(10000)=0.025 T(100000)=0.290 marginal_lower=2.444e-6 marginal_upper=2.944e-6 ratio=1.20
GATE FS-P3.1 grid plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid print T(1000)=0.003 T(10000)=0.003 T(100000)=0.006 marginal_lower=0.000e0 marginal_upper=3.333e-8 ratio=inf
GATE FS-P3.1 grid print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid bind T(1000)=0.006 T(10000)=0.059 T(100000)=0.632 marginal_lower=5.889e-6 marginal_upper=6.367e-6 ratio=1.08
GATE FS-P3.1 grid bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops plan T(1000)=0.001 T(10000)=0.006 T(100000)=0.080 marginal_lower=5.556e-7 marginal_upper=8.222e-7 ratio=1.48
GATE FS-P3.1 genflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops print T(1000)=0.000 T(10000)=0.000 T(100000)=0.008 marginal_lower=0.000e0 marginal_upper=8.889e-8 ratio=inf
GATE FS-P3.1 genflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops bind T(1000)=0.027 T(10000)=0.444 T(100000)=17.989 marginal_lower=4.633e-5 marginal_upper=1.949e-4 ratio=4.21
GATE FS-P3.1 genflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) FAIL
FIGURE FS-P3.1 aliasflops plan T(1000)=0.003 T(10000)=0.033 T(100000)=0.410 marginal_lower=3.333e-6 marginal_upper=4.189e-6 ratio=1.26
GATE FS-P3.1 aliasflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops print T(1000)=0.003 T(10000)=0.033 T(100000)=0.381 marginal_lower=3.333e-6 marginal_upper=3.867e-6 ratio=1.16
GATE FS-P3.1 aliasflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops bind T(1000)=0.006 T(10000)=0.065 T(100000)=0.779 marginal_lower=6.556e-6 marginal_upper=7.933e-6 ratio=1.21
GATE FS-P3.1 aliasflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
GATE FS-P3.1 all worst of 18 FAIL
FIGURE FS-P4.6 flops build seconds=2.307
GATE FS-P4.6 flops build <= 8 s PASS
FIGURE FS-P4.6 pipeline build seconds=2.817
GATE FS-P4.6 pipeline build <= 8 s PASS
FIGURE FS-P4.6 chain build seconds=2.513
GATE FS-P4.6 chain build <= 8 s PASS
FIGURE FS-P4.6 grid build seconds=2.313
GATE FS-P4.6 grid build <= 8 s PASS
FIGURE FS-P4.6 genflops build seconds=2.082
GATE FS-P4.6 genflops build <= 8 s PASS
FIGURE FS-P4.6 aliasflops build seconds=2.609
GATE FS-P4.6 aliasflops build <= 8 s PASS
GATE FS-P4.6 all worst of 6 PASS
FIGURE FS-P5.1 flops cold T(1000)=1.934 T(10000)=2.558 T(100000)=9.698 marginal_lower=6.933e-5 marginal_upper=7.933e-5 ratio=1.14
GATE FS-P5.1 flops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 flops warm T(1000)=0.096 T(10000)=0.670 T(100000)=7.575 marginal_lower=6.378e-5 marginal_upper=7.672e-5 ratio=1.20
GATE FS-P5.1 flops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 pipeline cold T(1000)=2.127 T(10000)=3.316 T(100000)=14.680 marginal_lower=1.321e-4 marginal_upper=1.263e-4 ratio=0.96
GATE FS-P5.1 pipeline cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 pipeline warm T(1000)=0.130 T(10000)=0.982 T(100000)=11.461 marginal_lower=9.467e-5 marginal_upper=1.164e-4 ratio=1.23
GATE FS-P5.1 pipeline warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 chain cold T(1000)=2.304 T(10000)=3.042 T(100000)=12.703 marginal_lower=8.200e-5 marginal_upper=1.073e-4 ratio=1.31
GATE FS-P5.1 chain cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 chain warm T(1000)=0.118 T(10000)=0.823 T(100000)=9.791 marginal_lower=7.833e-5 marginal_upper=9.964e-5 ratio=1.27
GATE FS-P5.1 chain warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 grid cold T(1000)=2.247 T(10000)=2.338 T(100000)=3.532 marginal_lower=1.011e-5 marginal_upper=1.327e-5 ratio=1.31
GATE FS-P5.1 grid cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 grid warm T(1000)=0.113 T(10000)=0.197 T(100000)=1.109 marginal_lower=9.333e-6 marginal_upper=1.013e-5 ratio=1.09
GATE FS-P5.1 grid warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 genflops cold T(1000)=2.146 T(10000)=2.611 T(100000)=20.540 marginal_lower=5.167e-5 marginal_upper=1.992e-4 ratio=3.86
GATE FS-P5.1 genflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) FAIL
FIGURE FS-P5.1 genflops warm T(1000)=0.084 T(10000)=0.510 T(100000)=18.076 marginal_lower=4.733e-5 marginal_upper=1.952e-4 ratio=4.12
GATE FS-P5.1 genflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) FAIL
FIGURE FS-P5.1 aliasflops cold T(1000)=2.181 T(10000)=2.879 T(100000)=10.653 marginal_lower=7.756e-5 marginal_upper=8.638e-5 ratio=1.11
GATE FS-P5.1 aliasflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 aliasflops warm T(1000)=0.110 T(10000)=0.762 T(100000)=8.429 marginal_lower=7.244e-5 marginal_upper=8.519e-5 ratio=1.18
GATE FS-P5.1 aliasflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
GATE FS-P5.1 all worst of 12 FAIL
FIGURE FS-P5.2 flops10000 cold seconds=2.558
GATE FS-P5.2 flops10000 cold <= 5 s PASS
FIGURE FS-P5.2 pipeline10000 cold seconds=3.316
GATE FS-P5.2 pipeline10000 cold <= 5 s PASS
FIGURE FS-P5.2 chain10000 cold seconds=3.042
GATE FS-P5.2 chain10000 cold <= 5 s PASS
FIGURE FS-P5.2 grid10000 cold seconds=2.338
GATE FS-P5.2 grid10000 cold <= 5 s PASS
FIGURE FS-P5.2 genflops10000 cold seconds=2.611
GATE FS-P5.2 genflops10000 cold <= 5 s PASS
FIGURE FS-P5.2 aliasflops10000 cold seconds=2.879
GATE FS-P5.2 aliasflops10000 cold <= 5 s PASS
GATE FS-P5.2 all worst of 6 PASS
FIGURE FS-P5.3 flops100000 cold seconds=9.698
GATE FS-P5.3 flops100000 cold <= 30 s PASS
FIGURE FS-P5.3 flops100000 warm seconds=7.575
GATE FS-P5.3 flops100000 warm <= 20 s PASS
FIGURE FS-P5.3 pipeline100000 cold seconds=14.680
GATE FS-P5.3 pipeline100000 cold <= 30 s PASS
FIGURE FS-P5.3 pipeline100000 warm seconds=11.461
GATE FS-P5.3 pipeline100000 warm <= 20 s PASS
FIGURE FS-P5.3 chain100000 cold seconds=12.703
GATE FS-P5.3 chain100000 cold <= 30 s PASS
FIGURE FS-P5.3 chain100000 warm seconds=9.791
GATE FS-P5.3 chain100000 warm <= 20 s PASS
FIGURE FS-P5.3 grid100000 cold seconds=3.532
GATE FS-P5.3 grid100000 cold <= 30 s PASS
FIGURE FS-P5.3 grid100000 warm seconds=1.109
GATE FS-P5.3 grid100000 warm <= 20 s PASS
FIGURE FS-P5.3 genflops100000 cold seconds=20.540
GATE FS-P5.3 genflops100000 cold <= 30 s PASS
FIGURE FS-P5.3 genflops100000 warm seconds=18.076
GATE FS-P5.3 genflops100000 warm <= 20 s PASS
FIGURE FS-P5.3 aliasflops100000 cold seconds=10.653
GATE FS-P5.3 aliasflops100000 cold <= 30 s PASS
FIGURE FS-P5.3 aliasflops100000 warm seconds=8.429
GATE FS-P5.3 aliasflops100000 warm <= 20 s PASS
GATE FS-P5.3 all worst of 12 PASS
FIGURE FS-NN.3 aliasflops aliasflops=6.286e-5 flops=5.776e-5
GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops PASS
GATE FS-NN.3 all worst of 1 PASS
```

## The bind and the fused run of the whole-open profile (T31)

The three sites of `profile-100k.md`: the writers of a net held once and judged by a window sweep (`NetWriters`,
`piperine-digital-solver`), the ordinal of a fused member read from a map (`MemberOrdinals`, `piperine-plan`), the
member guard always inlined (`FusedGuard::run`, the embedded runtime). Previous binary: the release benches of
`ec7f26401` (T30; the code of T28); new: the tree of this task. Both pinned with `taskset -c 2`, alone on that core.

**The bind.** `COMPILE_BENCH_HEAVY=1 COMPILE_BENCH=genflops,pipeline,chain`, the previous binary then the new one,
19:16:38 to 19:19:45 on 2026-12-10, load 1.7 to 1.8 (seconds):

| Case | stage | before | after |
| ---- | ----- | ------ | ----- |
| genflops10000 | bind | 0.402 | 0.296 |
| genflops100000 | bind | 17.625 | 3.141 |
| genflops100000 | warm open | 18.851 | 3.557 |
| genflops100000 | cold open | 20.219 | 5.695 |
| pipeline10000 | bind | 0.094 | 0.095 |
| pipeline100000 | bind | 2.317 | 1.153 |
| pipeline100000 | warm open | 11.494 | 10.309 |
| chain10000 | bind | 0.087 | 0.072 |
| chain100000 | bind | 2.151 | 0.927 |
| chain100000 | warm open | 9.681 | 8.536 |

The gate lines of the new binary: `GATE FS-P3.1 pipeline bind ... PASS`, `GATE FS-P3.1 chain bind ... PASS`,
`GATE FS-P3.1 genflops bind ... PASS`, and `GATE FS-P5.1 <series> cold` and `warm` `PASS` for the three series (the
previous binary: the three bind lines and the two genflops lines `FAIL`, as in T29's run).

**The fused run.** `DIGITAL_BENCH=flops1000,pipeline10000`, one process per binary, T23 (`6acb94984`, before the
tables), T28 and T31 alternated, three rounds, 19:13:33 to 19:15:38, load 2.8 to 2.0 (two stray `verilator_bin` builds
of the profile runs were stopped before), ns/cycle:

| Case | T23 | T28 (before) | T31 (after) |
| ---- | --- | ------------ | ----------- |
| flops1000 | 19 545 / 23 077 / 22 769 | 27 109 / 27 125 / 26 844 | 22 172 / 23 022 / 23 372 |
| flops1000@full | 19 364 / 22 844 / 22 905 | 27 540 / 27 359 / 26 715 | 23 040 / 24 575 / 23 937 |
| flops1000@tracked | 19 445 / 21 895 / 21 227 | 28 493 / 27 215 / 26 974 | 23 985 / 24 526 / 24 416 |
| flops10000 | 177 262 / 209 206 / 210 548 | 241 858 / 248 189 / 253 605 | 222 385 / 225 969 / 231 980 |
| pipeline10000 | 244 908 / 282 520 / 281 087 | 292 723 / 296 862 / 289 456 | 279 288 / 289 458 / 277 077 |

At 1 000 cycles of `flops10000` (`DIGITAL_BENCH_CYCLES=1000`, 19:16, three rounds): T23 173 829 / 196 966 / 196 130,
T31 208 166 / 211 930 / 211 573. The guard's call is gone; what is left on `flops10000` (about 7 %) is recorded in
`profile-100k.md` with T40 as its owner.

## The gates at 100 000 (T32)

`Run compileheavy` (`COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1`, the six series at 1 000, 10 000 and 100 000, cold then warm), the release bench binary of `f3163d86b` (T31; the census commit after it changes no code), pinned with `taskset -c 2`, alone on that core, 19:20:45 to 19:23:01 on 2026-12-10, load 1.3 at the start and 1.7 at the end; 20 GB of memory available. 12 tests pass, the target passes under the gate flag. Every `GATE FS-P2.1`, `FS-P3.1`, `FS-P4.6`, `FS-P5.1`, `FS-P5.2`, `FS-P5.3` and `FS-NN.3` line prints `PASS`, the summaries `GATE FS-P2.1 all worst of 18 PASS`, `GATE FS-P3.1 all worst of 18 PASS`, `GATE FS-P4.6 all worst of 6 PASS`, `GATE FS-P5.1 all worst of 12 PASS`, `GATE FS-P5.2 all worst of 6 PASS`, `GATE FS-P5.3 all worst of 12 PASS`, `GATE FS-NN.3 all worst of 1 PASS`; the `FS-P6` lines print `SKIPPED` (no 1 000 000 case in this run: Phase 6). No `FAIL`, so no rerun under A8. At 100 000 the slowest cold open is `pipeline100000`, 13.691 s of its 30 s, the slowest warm open `pipeline100000`, 10.416 s of its 20 s; the highest `FS-P5.1` ratio is 1.23 (`pipeline cold`) of 1.5. Against T29's run: `genflops100000` cold 20.540 s to 5.578 s, warm 18.076 s to 3.562 s. The lines:

```text
COMPILE flops1000 n=1000 cold_s=1.923 warm_s=0.096 load_s=0.054 check_s=0.010 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=1.830 library_s=0.008 bind_s=0.005
COMPILE flops10000 n=10000 cold_s=2.603 warm_s=0.672 load_s=0.300 check_s=0.120 elaborate_s=0.142 plan_s=0.034 print_s=0.031 build_s=1.888 library_s=0.025 bind_s=0.064
COMPILE flops100000 n=100000 cold_s=9.636 warm_s=7.693 load_s=3.030 check_s=1.276 elaborate_s=1.390 plan_s=0.375 print_s=0.355 build_s=2.296 library_s=0.205 bind_s=0.710
COMPILE pipeline1000 n=1000 cold_s=2.440 warm_s=0.134 load_s=0.069 check_s=0.013 elaborate_s=0.016 plan_s=0.005 print_s=0.003 build_s=2.315 library_s=0.010 bind_s=0.008
COMPILE pipeline10000 n=10000 cold_s=3.288 warm_s=0.929 load_s=0.450 check_s=0.143 elaborate_s=0.173 plan_s=0.064 print_s=0.030 build_s=2.304 library_s=0.029 bind_s=0.094
COMPILE pipeline100000 n=100000 cold_s=13.691 warm_s=10.416 load_s=4.317 check_s=1.833 elaborate_s=2.140 plan_s=0.810 print_s=0.393 build_s=2.769 library_s=0.256 bind_s=1.173
COMPILE chain1000 n=1000 cold_s=2.314 warm_s=0.118 load_s=0.065 check_s=0.012 elaborate_s=0.014 plan_s=0.003 print_s=0.003 build_s=2.201 library_s=0.009 bind_s=0.007
COMPILE chain10000 n=10000 cold_s=3.020 warm_s=0.815 load_s=0.366 check_s=0.123 elaborate_s=0.143 plan_s=0.041 print_s=0.035 build_s=2.212 library_s=0.027 bind_s=0.072
COMPILE chain100000 n=100000 cold_s=11.608 warm_s=8.625 load_s=3.750 check_s=1.470 elaborate_s=1.742 plan_s=0.498 print_s=0.447 build_s=2.523 library_s=0.229 bind_s=0.948
COMPILE grid1000 n=1000 cold_s=2.225 warm_s=0.110 load_s=0.059 check_s=0.011 elaborate_s=0.012 plan_s=0.003 print_s=0.003 build_s=2.121 library_s=0.009 bind_s=0.006
COMPILE grid10000 n=10000 cold_s=2.344 warm_s=0.194 load_s=0.061 check_s=0.011 elaborate_s=0.029 plan_s=0.025 print_s=0.003 build_s=2.146 library_s=0.010 bind_s=0.058
COMPILE grid100000 n=100000 cold_s=3.653 warm_s=1.148 load_s=0.063 check_s=0.013 elaborate_s=0.190 plan_s=0.295 print_s=0.006 build_s=2.396 library_s=0.021 bind_s=0.669
COMPILE genflops1000 n=1000 cold_s=2.119 warm_s=0.086 load_s=0.035 check_s=0.003 elaborate_s=0.004 plan_s=0.001 print_s=0.000 build_s=2.043 library_s=0.007 bind_s=0.026
COMPILE genflops10000 n=10000 cold_s=2.413 warm_s=0.376 load_s=0.034 check_s=0.003 elaborate_s=0.038 plan_s=0.006 print_s=0.000 build_s=2.025 library_s=0.007 bind_s=0.300
COMPILE genflops100000 n=100000 cold_s=5.578 warm_s=3.562 load_s=0.035 check_s=0.003 elaborate_s=0.360 plan_s=0.084 print_s=0.009 build_s=2.049 library_s=0.006 bind_s=3.034
COMPILE aliasflops1000 n=1000 cold_s=2.179 warm_s=0.113 load_s=0.061 check_s=0.012 elaborate_s=0.013 plan_s=0.003 print_s=0.003 build_s=2.072 library_s=0.009 bind_s=0.006
COMPILE aliasflops10000 n=10000 cold_s=2.874 warm_s=0.762 load_s=0.325 check_s=0.126 elaborate_s=0.138 plan_s=0.033 print_s=0.032 build_s=2.129 library_s=0.027 bind_s=0.064
COMPILE aliasflops100000 n=100000 cold_s=10.747 warm_s=8.439 load_s=3.281 check_s=1.442 elaborate_s=1.572 plan_s=0.408 print_s=0.404 build_s=2.621 library_s=0.227 bind_s=0.791
FIGURE FS-P2.1 flops load T(1000)=0.054 T(10000)=0.300 T(100000)=3.030 marginal_lower=2.733e-5 marginal_upper=3.033e-5 ratio=1.11
GATE FS-P2.1 flops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops check T(1000)=0.010 T(10000)=0.120 T(100000)=1.276 marginal_lower=1.222e-5 marginal_upper=1.284e-5 ratio=1.05
GATE FS-P2.1 flops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops elaborate T(1000)=0.011 T(10000)=0.142 T(100000)=1.390 marginal_lower=1.456e-5 marginal_upper=1.387e-5 ratio=0.95
GATE FS-P2.1 flops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline load T(1000)=0.069 T(10000)=0.450 T(100000)=4.317 marginal_lower=4.233e-5 marginal_upper=4.297e-5 ratio=1.01
GATE FS-P2.1 pipeline load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline check T(1000)=0.013 T(10000)=0.143 T(100000)=1.833 marginal_lower=1.444e-5 marginal_upper=1.878e-5 ratio=1.30
GATE FS-P2.1 pipeline check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline elaborate T(1000)=0.016 T(10000)=0.173 T(100000)=2.140 marginal_lower=1.744e-5 marginal_upper=2.186e-5 ratio=1.25
GATE FS-P2.1 pipeline elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain load T(1000)=0.065 T(10000)=0.366 T(100000)=3.750 marginal_lower=3.344e-5 marginal_upper=3.760e-5 ratio=1.12
GATE FS-P2.1 chain load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain check T(1000)=0.012 T(10000)=0.123 T(100000)=1.470 marginal_lower=1.233e-5 marginal_upper=1.497e-5 ratio=1.21
GATE FS-P2.1 chain check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain elaborate T(1000)=0.014 T(10000)=0.143 T(100000)=1.742 marginal_lower=1.433e-5 marginal_upper=1.777e-5 ratio=1.24
GATE FS-P2.1 chain elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid load T(1000)=0.059 T(10000)=0.061 T(100000)=0.063 marginal_lower=2.222e-7 marginal_upper=2.222e-8 ratio=0.10
GATE FS-P2.1 grid load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid check T(1000)=0.011 T(10000)=0.011 T(100000)=0.013 marginal_lower=0.000e0 marginal_upper=2.222e-8 ratio=inf
GATE FS-P2.1 grid check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid elaborate T(1000)=0.012 T(10000)=0.029 T(100000)=0.190 marginal_lower=1.889e-6 marginal_upper=1.789e-6 ratio=0.95
GATE FS-P2.1 grid elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops load T(1000)=0.035 T(10000)=0.034 T(100000)=0.035 marginal_lower=-1.111e-7 marginal_upper=1.111e-8 ratio=inf
GATE FS-P2.1 genflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops check T(1000)=0.003 T(10000)=0.003 T(100000)=0.003 marginal_lower=0.000e0 marginal_upper=0.000e0 ratio=0.00
GATE FS-P2.1 genflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops elaborate T(1000)=0.004 T(10000)=0.038 T(100000)=0.360 marginal_lower=3.778e-6 marginal_upper=3.578e-6 ratio=0.95
GATE FS-P2.1 genflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops load T(1000)=0.061 T(10000)=0.325 T(100000)=3.281 marginal_lower=2.933e-5 marginal_upper=3.284e-5 ratio=1.12
GATE FS-P2.1 aliasflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops check T(1000)=0.012 T(10000)=0.126 T(100000)=1.442 marginal_lower=1.267e-5 marginal_upper=1.462e-5 ratio=1.15
GATE FS-P2.1 aliasflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops elaborate T(1000)=0.013 T(10000)=0.138 T(100000)=1.572 marginal_lower=1.389e-5 marginal_upper=1.593e-5 ratio=1.15
GATE FS-P2.1 aliasflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
GATE FS-P2.1 all worst of 18 PASS
FIGURE FS-P3.1 flops plan T(1000)=0.003 T(10000)=0.034 T(100000)=0.375 marginal_lower=3.444e-6 marginal_upper=3.789e-6 ratio=1.10
GATE FS-P3.1 flops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops print T(1000)=0.003 T(10000)=0.031 T(100000)=0.355 marginal_lower=3.111e-6 marginal_upper=3.600e-6 ratio=1.16
GATE FS-P3.1 flops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops bind T(1000)=0.005 T(10000)=0.064 T(100000)=0.710 marginal_lower=6.556e-6 marginal_upper=7.178e-6 ratio=1.09
GATE FS-P3.1 flops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline plan T(1000)=0.005 T(10000)=0.064 T(100000)=0.810 marginal_lower=6.556e-6 marginal_upper=8.289e-6 ratio=1.26
GATE FS-P3.1 pipeline plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline print T(1000)=0.003 T(10000)=0.030 T(100000)=0.393 marginal_lower=3.000e-6 marginal_upper=4.033e-6 ratio=1.34
GATE FS-P3.1 pipeline print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline bind T(1000)=0.008 T(10000)=0.094 T(100000)=1.173 marginal_lower=9.556e-6 marginal_upper=1.199e-5 ratio=1.25
GATE FS-P3.1 pipeline bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain plan T(1000)=0.003 T(10000)=0.041 T(100000)=0.498 marginal_lower=4.222e-6 marginal_upper=5.078e-6 ratio=1.20
GATE FS-P3.1 chain plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain print T(1000)=0.003 T(10000)=0.035 T(100000)=0.447 marginal_lower=3.556e-6 marginal_upper=4.578e-6 ratio=1.29
GATE FS-P3.1 chain print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain bind T(1000)=0.007 T(10000)=0.072 T(100000)=0.948 marginal_lower=7.222e-6 marginal_upper=9.733e-6 ratio=1.35
GATE FS-P3.1 chain bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid plan T(1000)=0.003 T(10000)=0.025 T(100000)=0.295 marginal_lower=2.444e-6 marginal_upper=3.000e-6 ratio=1.23
GATE FS-P3.1 grid plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid print T(1000)=0.003 T(10000)=0.003 T(100000)=0.006 marginal_lower=0.000e0 marginal_upper=3.333e-8 ratio=inf
GATE FS-P3.1 grid print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid bind T(1000)=0.006 T(10000)=0.058 T(100000)=0.669 marginal_lower=5.778e-6 marginal_upper=6.789e-6 ratio=1.18
GATE FS-P3.1 grid bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops plan T(1000)=0.001 T(10000)=0.006 T(100000)=0.084 marginal_lower=5.556e-7 marginal_upper=8.667e-7 ratio=1.56
GATE FS-P3.1 genflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops print T(1000)=0.000 T(10000)=0.000 T(100000)=0.009 marginal_lower=0.000e0 marginal_upper=1.000e-7 ratio=inf
GATE FS-P3.1 genflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops bind T(1000)=0.026 T(10000)=0.300 T(100000)=3.034 marginal_lower=3.044e-5 marginal_upper=3.038e-5 ratio=1.00
GATE FS-P3.1 genflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops plan T(1000)=0.003 T(10000)=0.033 T(100000)=0.408 marginal_lower=3.333e-6 marginal_upper=4.167e-6 ratio=1.25
GATE FS-P3.1 aliasflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops print T(1000)=0.003 T(10000)=0.032 T(100000)=0.404 marginal_lower=3.222e-6 marginal_upper=4.133e-6 ratio=1.28
GATE FS-P3.1 aliasflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops bind T(1000)=0.006 T(10000)=0.064 T(100000)=0.791 marginal_lower=6.444e-6 marginal_upper=8.078e-6 ratio=1.25
GATE FS-P3.1 aliasflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
GATE FS-P3.1 all worst of 18 PASS
FIGURE FS-P4.6 flops build seconds=2.296
GATE FS-P4.6 flops build <= 8 s PASS
FIGURE FS-P4.6 pipeline build seconds=2.769
GATE FS-P4.6 pipeline build <= 8 s PASS
FIGURE FS-P4.6 chain build seconds=2.523
GATE FS-P4.6 chain build <= 8 s PASS
FIGURE FS-P4.6 grid build seconds=2.396
GATE FS-P4.6 grid build <= 8 s PASS
FIGURE FS-P4.6 genflops build seconds=2.049
GATE FS-P4.6 genflops build <= 8 s PASS
FIGURE FS-P4.6 aliasflops build seconds=2.621
GATE FS-P4.6 aliasflops build <= 8 s PASS
GATE FS-P4.6 all worst of 6 PASS
FIGURE FS-P5.1 flops cold T(1000)=1.923 T(10000)=2.603 T(100000)=9.636 marginal_lower=7.556e-5 marginal_upper=7.814e-5 ratio=1.03
GATE FS-P5.1 flops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 flops warm T(1000)=0.096 T(10000)=0.672 T(100000)=7.693 marginal_lower=6.400e-5 marginal_upper=7.801e-5 ratio=1.22
GATE FS-P5.1 flops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 pipeline cold T(1000)=2.440 T(10000)=3.288 T(100000)=13.691 marginal_lower=9.422e-5 marginal_upper=1.156e-4 ratio=1.23
GATE FS-P5.1 pipeline cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 pipeline warm T(1000)=0.134 T(10000)=0.929 T(100000)=10.416 marginal_lower=8.833e-5 marginal_upper=1.054e-4 ratio=1.19
GATE FS-P5.1 pipeline warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 chain cold T(1000)=2.314 T(10000)=3.020 T(100000)=11.608 marginal_lower=7.844e-5 marginal_upper=9.542e-5 ratio=1.22
GATE FS-P5.1 chain cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 chain warm T(1000)=0.118 T(10000)=0.815 T(100000)=8.625 marginal_lower=7.744e-5 marginal_upper=8.678e-5 ratio=1.12
GATE FS-P5.1 chain warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 grid cold T(1000)=2.225 T(10000)=2.344 T(100000)=3.653 marginal_lower=1.322e-5 marginal_upper=1.454e-5 ratio=1.10
GATE FS-P5.1 grid cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 grid warm T(1000)=0.110 T(10000)=0.194 T(100000)=1.148 marginal_lower=9.333e-6 marginal_upper=1.060e-5 ratio=1.14
GATE FS-P5.1 grid warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 genflops cold T(1000)=2.119 T(10000)=2.413 T(100000)=5.578 marginal_lower=3.267e-5 marginal_upper=3.517e-5 ratio=1.08
GATE FS-P5.1 genflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 genflops warm T(1000)=0.086 T(10000)=0.376 T(100000)=3.562 marginal_lower=3.222e-5 marginal_upper=3.540e-5 ratio=1.10
GATE FS-P5.1 genflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 aliasflops cold T(1000)=2.179 T(10000)=2.874 T(100000)=10.747 marginal_lower=7.722e-5 marginal_upper=8.748e-5 ratio=1.13
GATE FS-P5.1 aliasflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 aliasflops warm T(1000)=0.113 T(10000)=0.762 T(100000)=8.439 marginal_lower=7.211e-5 marginal_upper=8.530e-5 ratio=1.18
GATE FS-P5.1 aliasflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
GATE FS-P5.1 all worst of 12 PASS
FIGURE FS-P5.2 flops10000 cold seconds=2.603
GATE FS-P5.2 flops10000 cold <= 5 s PASS
FIGURE FS-P5.2 pipeline10000 cold seconds=3.288
GATE FS-P5.2 pipeline10000 cold <= 5 s PASS
FIGURE FS-P5.2 chain10000 cold seconds=3.020
GATE FS-P5.2 chain10000 cold <= 5 s PASS
FIGURE FS-P5.2 grid10000 cold seconds=2.344
GATE FS-P5.2 grid10000 cold <= 5 s PASS
FIGURE FS-P5.2 genflops10000 cold seconds=2.413
GATE FS-P5.2 genflops10000 cold <= 5 s PASS
FIGURE FS-P5.2 aliasflops10000 cold seconds=2.874
GATE FS-P5.2 aliasflops10000 cold <= 5 s PASS
GATE FS-P5.2 all worst of 6 PASS
FIGURE FS-P5.3 flops100000 cold seconds=9.636
GATE FS-P5.3 flops100000 cold <= 30 s PASS
FIGURE FS-P5.3 flops100000 warm seconds=7.693
GATE FS-P5.3 flops100000 warm <= 20 s PASS
FIGURE FS-P5.3 pipeline100000 cold seconds=13.691
GATE FS-P5.3 pipeline100000 cold <= 30 s PASS
FIGURE FS-P5.3 pipeline100000 warm seconds=10.416
GATE FS-P5.3 pipeline100000 warm <= 20 s PASS
FIGURE FS-P5.3 chain100000 cold seconds=11.608
GATE FS-P5.3 chain100000 cold <= 30 s PASS
FIGURE FS-P5.3 chain100000 warm seconds=8.625
GATE FS-P5.3 chain100000 warm <= 20 s PASS
FIGURE FS-P5.3 grid100000 cold seconds=3.653
GATE FS-P5.3 grid100000 cold <= 30 s PASS
FIGURE FS-P5.3 grid100000 warm seconds=1.148
GATE FS-P5.3 grid100000 warm <= 20 s PASS
FIGURE FS-P5.3 genflops100000 cold seconds=5.578
GATE FS-P5.3 genflops100000 cold <= 30 s PASS
FIGURE FS-P5.3 genflops100000 warm seconds=3.562
GATE FS-P5.3 genflops100000 warm <= 20 s PASS
FIGURE FS-P5.3 aliasflops100000 cold seconds=10.747
GATE FS-P5.3 aliasflops100000 cold <= 30 s PASS
FIGURE FS-P5.3 aliasflops100000 warm seconds=8.439
GATE FS-P5.3 aliasflops100000 warm <= 20 s PASS
GATE FS-P5.3 all worst of 12 PASS
FIGURE FS-NN.3 aliasflops aliasflops=6.340e-5 flops=5.704e-5
GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops PASS
GATE FS-NN.3 all worst of 1 PASS
```

## The memory of an open (Phase 6)

Bytes per element of the host's heap (`compile_bench_heap`, the `MEMORY` line: the live bytes after a stage and the
peak while it ran, `memory.md`), and the seconds and the resident size of `compile_bench` beside them. Each "before"
is the binary of the commit before the task, built in a detached worktree; before and after alternate in one session,
pinned to core 2, alone on it.

- 2026-12-10, T34: the T33 binaries (`458fe7d24`) and the T34 binaries, 20:38 to 20:41, load 3.9 to 1.5 (this lane's
  release build ending on the other cores): `MEMORY` of `flops10000` and `flops100000` once each, then `flops100000`
  of `compile_bench` alternated twice (the seconds and the resident figures are the means of the two rounds). A first
  form of the change (store the parser's tree, no copy) left the load's peak at 9 225 and raised what the load keeps
  to 8 343 bytes per element: the parser's tree holds the capacity its lists grew by (a list of one path segment
  holds four), about twice the bytes of its copy. The change kept is the copy, made before the file is lowered, with
  the parser's tree dropped first.

| Task | Case | Measure | Before | After | Commit |
| ---- | ---- | ------- | ------ | ----- | ------ |
| T34 | flops100000 | load, peak (bytes per element) | 10 175 | 7 171 | T34 |
| T34 | flops100000 | load, live (bytes per element) | 6 272 | 6 272 | T34 |
| T34 | flops10000 | load, peak (bytes per element) | 10 305 | 7 240 | T34 |
| T34 | flops100000 | open, peak (bytes per element) | 10 216 | 9 246 (now the elaboration's) | T34 |
| T34 | flops100000 | load (s) | 3.172 | 3.057 | T34 |
| T34 | flops100000 | cold open, peak resident (KiB) | 1 176 416 | 1 102 806 | T34 |

- 2026-12-10, T35: the T34 binaries (`53b0fa393`) and the T35 binaries, 20:48 to 20:58, load 2.5 falling to 1.5:
  `MEMORY` of `flops10000`, `flops100000`, `grid100000` and `genflops100000` once each, then the three 100 000 cases
  of `compile_bench` alternated twice (means of the two rounds). The `Ir`'s arenas shrunk when the builder finishes
  (M2) and the transpiler dropped before the circuit is bound (M3). The `Ir` of `flops10000` is 1.021 times its clone
  after the change; the rest is the lists inside expressions and statements (18 bytes per element), left as they are.

| Task | Case | Measure | Before | After | Commit |
| ---- | ---- | ------- | ------ | ----- | ------ |
| T35 | flops100000 | the `Ir` alone (bytes per element) | 1 228 | 1 023 | T35 |
| T35 | flops100000 | open, live (bytes per element) | 3 648 | 3 443 | T35 |
| T35 | grid100000 | open, peak (bytes per element) | 4 559 | 3 424 | T35 |
| T35 | grid100000 | open, live (bytes per element) | 3 188 | 3 039 | T35 |
| T35 | genflops100000 | open, peak (bytes per element) | 10 111 | 9 244 | T35 |
| T35 | genflops100000 | open, live (bytes per element) | 9 079 | 8 956 | T35 |
| T35 | flops100000 | resident at the end of the open (KiB) | 777 676 | 695 492 | T35 |
| T35 | grid100000 | resident at the end of the open (KiB) | 521 520 | 434 060 | T35 |
| T35 | genflops100000 | resident at the end of the open (KiB) | 1 187 894 | 1 124 608 | T35 |
| T35 | flops100000 | cold (s) | 9.947 | 9.953 | T35 |
| T35 | grid100000 | cold (s) | 3.208 | 3.277 | T35 |
| T35 | genflops100000 | cold (s) | 5.085 | 5.093 | T35 |

- T36 and T37: no row. T36 measures (`profile-1m.md`) and T37 changes no code (no time site at 1 000 000).

## The gates at 1 000 000 (T38)

`Run compilemillion` at `6e599f888` (T33 to T37 in), 2026-12-10, 21:43:52 to 21:45:48, load 0.7 to 1.0, 20.4 GB
available, alone on the machine, the bench pinned to core 2:
`systemd-run --user --scope -p MemoryMax=5G -p MemorySwapMax=0 -p OOMPolicy=continue env COMPILE_BENCH_GATE=1
COMPILE_BENCH_HEAVY=1 COMPILE_BENCH_MILLION=1 COMPILE_BENCH=flops,grid,genflops taskset -c 2 cargo test --release -p
piperine-api --test compile_bench -- --nocapture`. A first run without `OOMPolicy=continue` (21:42:56) was stopped
whole by systemd at 41 s when the kernel killed `flops1000000` (the scope's default policy stops the unit on an OOM
kill), so it printed no line; the property keeps the parent alive to judge the killed case, and bounds nothing.

The two cases the scope kills (`flops1000000` in the load, `genflops1000000` in the bind) fail every gate they enter;
`grid1000000` passes all but FS-P6.5. `FS-P6.2`'s `peak_bytes` is the group's over the whole run (the killed cases
reached the limit), not the one case's: `grid1000000` alone peaked at 4 755 939 328 bytes (`profile-1m.md`). Each
`FAIL` goes to the user with its figures (`profile-1m.md`, § What fails at 1 000 000): the bounds stay.

```text
COMPILE flops1000000 FAILED (signal: 9 (SIGKILL) after 17 s)
COMPILE grid1000000 n=1000000 cold_s=15.051 warm_s=10.227 load_s=0.069 check_s=0.019 elaborate_s=1.639 plan_s=2.908 print_s=0.024 build_s=4.097 library_s=0.100 bind_s=6.195 source_bytes=32992 table_bytes=69202840 peak_kb=4554236 resident_kb=4127648 probe=10
COMPILE genflops1000000 FAILED (signal: 9 (SIGKILL) after 22 s)
FIGURE FS-P6.1 flops1000000 cold flops1000000: signal: 9 (SIGKILL) after 17 s
GATE FS-P6.1 flops1000000 cold <= 300 s FAIL
FIGURE FS-P6.1 flops1000000 warm flops1000000: signal: 9 (SIGKILL) after 17 s
GATE FS-P6.1 flops1000000 warm <= 200 s FAIL
FIGURE FS-P6.1 grid1000000 cold seconds=15.051
GATE FS-P6.1 grid1000000 cold <= 300 s PASS
FIGURE FS-P6.1 grid1000000 warm seconds=10.227
GATE FS-P6.1 grid1000000 warm <= 200 s PASS
FIGURE FS-P6.1 genflops1000000 cold genflops1000000: signal: 9 (SIGKILL) after 22 s
GATE FS-P6.1 genflops1000000 cold <= 300 s FAIL
FIGURE FS-P6.1 genflops1000000 warm genflops1000000: signal: 9 (SIGKILL) after 22 s
GATE FS-P6.1 genflops1000000 warm <= 200 s FAIL
GATE FS-P6.1 all worst of 6 FAIL
FIGURE FS-P6.2 flops1000000 limit_bytes=5368709120 peak_bytes=5368709120
GATE FS-P6.2 flops1000000 completes within a memory limit of 5 GiB FAIL
FIGURE FS-P6.2 grid1000000 limit_bytes=5368709120 peak_bytes=5368709120
GATE FS-P6.2 grid1000000 completes within a memory limit of 5 GiB PASS
FIGURE FS-P6.2 genflops1000000 limit_bytes=5368709120 peak_bytes=5368709120
GATE FS-P6.2 genflops1000000 completes within a memory limit of 5 GiB FAIL
GATE FS-P6.2 all worst of 3 FAIL
FIGURE FS-P6.3 flops cold flops1000000: signal: 9 (SIGKILL) after 17 s
GATE FS-P6.3 flops cold marginal(100000,1000000) <= 1.5 * marginal(10000,100000) FAIL
FIGURE FS-P6.3 flops warm flops1000000: signal: 9 (SIGKILL) after 17 s
GATE FS-P6.3 flops warm marginal(100000,1000000) <= 1.5 * marginal(10000,100000) FAIL
FIGURE FS-P6.3 grid cold T(10000)=2.088 T(100000)=3.206 T(1000000)=15.051 marginal_lower=1.242e-5 marginal_upper=1.316e-5 ratio=1.06
GATE FS-P6.3 grid cold marginal(100000,1000000) <= 1.5 * marginal(10000,100000) PASS
FIGURE FS-P6.3 grid warm T(10000)=0.172 T(100000)=0.972 T(1000000)=10.227 marginal_lower=8.889e-6 marginal_upper=1.028e-5 ratio=1.16
GATE FS-P6.3 grid warm marginal(100000,1000000) <= 1.5 * marginal(10000,100000) PASS
FIGURE FS-P6.3 genflops cold genflops1000000: signal: 9 (SIGKILL) after 22 s
GATE FS-P6.3 genflops cold marginal(100000,1000000) <= 1.5 * marginal(10000,100000) FAIL
FIGURE FS-P6.3 genflops warm genflops1000000: signal: 9 (SIGKILL) after 22 s
GATE FS-P6.3 genflops warm marginal(100000,1000000) <= 1.5 * marginal(10000,100000) FAIL
GATE FS-P6.3 all worst of 6 FAIL
FIGURE FS-P6.4 flops1000000 flops1000000: signal: 9 (SIGKILL) after 17 s
GATE FS-P6.4 flops1000000 probe = 10 after 10 cycles FAIL
FIGURE FS-P6.4 grid1000000 probe=10
GATE FS-P6.4 grid1000000 probe = 10 after 10 cycles PASS
FIGURE FS-P6.4 genflops1000000 genflops1000000: signal: 9 (SIGKILL) after 22 s
GATE FS-P6.4 genflops1000000 probe = 10 after 10 cycles FAIL
GATE FS-P6.4 all worst of 3 FAIL
FIGURE FS-P6.5 flops1000000 flops1000000: signal: 9 (SIGKILL) after 17 s
GATE FS-P6.5 flops1000000 resident bytes per element <= 3072 FAIL
FIGURE FS-P6.5 grid1000000 bytes_per_element=4227
GATE FS-P6.5 grid1000000 resident bytes per element <= 3072 FAIL
FIGURE FS-P6.5 genflops1000000 genflops1000000: signal: 9 (SIGKILL) after 22 s
GATE FS-P6.5 genflops1000000 resident bytes per element <= 3072 FAIL
GATE FS-P6.5 all worst of 3 FAIL
```

The other gates the run prints (the 1 000 to 100 000 cases of the three series; the other three series are not in it,
so each `all` line of FS-P2.1, FS-P3.1, FS-P4.6, FS-P5.2 and FS-P5.3 is `SKIPPED`): every per-series line passes but
one, `GATE FS-P5.1 grid cold ... FAIL` (`T(1000)=2.092 T(10000)=2.088 T(100000)=3.206`: the 1 000 to 10 000 marginal
is negative, so the ratio is infinite; `grid`'s cold open up to 10 000 is the flat `rustc` build, and a 4 ms
difference decides it). Phase 5's gate, not this run's subject; it passed at T32 (ratio 1.10, § The gates at 100 000) and
goes to the user as a flat-series edge of FS-P5.1.

| Task | Case | Measure | Before | After | Commit |
| ---- | ---- | ------- | ------ | ----- | ------ |
| T38 | grid1000000 | cold (s) | - | 15.051 | T38 |
| T38 | grid1000000 | warm (s) | - | 10.227 | T38 |
| T38 | grid1000000 | resident (bytes per element) | - | 4 227 | T38 |
| T38 | flops1000000 | cold (s), 14 GiB scope (`profile-1m.md`) | - | 86.086 | T38 |
| T38 | genflops1000000 | cold (s), 14 GiB scope (`profile-1m.md`) | - | 35.261 | T38 |

## The compact model (Phase 7)

The scale spike (`source_execution`, `scale.rs`) in release, one run of the model through every stage per size, on
the 24 GB machine alone; processor seconds (`rustc`'s for the compile) and peaks in MiB. Sizes are chains of 100
`let`s: 3, 10 and 30 chains are 300, 1 000 and 3 000 `let`s. A size whose compile cannot finish runs in a scope
(`MemoryMax=12G`, `MemorySwapMax=0`; from 2026-12-10 23:00 every heavy run is capped, at most 14 GiB, one at a time).

### The baseline (T43, `25d6ab5da`)

| Size | elaborate | plan | print | compile | compile peak | plan peak |
| ---- | --------- | ---- | ----- | ------- | ------------ | --------- |
| 300 | 0.122 | 0.040 | 0.045 | 50.4 | 1 418 | 72 |
| 1 000 | 0.368 | 0.443 | 1.289 | killed at 12 GiB (4 min 43 s) | above 12 288 | 312 |
| 3 000 | 1.108 | 1.840 | 6.000 | killed at 12 GiB (26 s) | above 12 288 | 1 185 |

### Rows

| Task | Size | Stage | Before | After | Commit |
| ---- | ---- | ----- | ------ | ----- | ------ |
| T45 | 300 | print (s) | 0.045 | 0.036 | T45 |
| T45 | 1 000 | print (s), before and after run back to back | 1.302 | 1.392 | T45 |
| T45 | 3 000 | print (s), before and after run back to back | 6.559 | 4.304 | T45 |
| T46 | 300 | compile stage, own thread (s): the second print gone, back to back | 0.047 | 0.017 | T46 |
| T46 | 300, 1 000, 3 000 | prints per cold open (`Transpiler::prints`) | 2 | 1 | T46 |
| T55 | 1 000 | print (s), before and after run back to back | 1.985 | 0.120 | T55 |
| T55 | 3 000 | print (s), before and after run back to back | 6.168 | 0.374 | T55 |
| T47 | 300 | compile, `rustc` processor (s) / peak (MiB) | 52.6 / 1 243 (T45 run) | 6.3 / 406 | T47 |
| T47 | 1 000 | compile, `rustc` processor (s) / peak (MiB) | killed at 12 GiB | 89.9 / 2 831 | T47 |
| T47 | 3 000 | compile, `rustc` | killed at 12 GiB (26 s) | killed at 12 GiB (1 min 37 s, `oom-kill` of the scope) | T47 |
| T47 | 300 / 1 000 | longest function (lines) | 3 492 / - | 759 / 2 998 | T47 |
| T47 | 3 000 | elaborate / plan / print (s), not back to back | 1.873 / 2.840 / 0.374 (T55 run) | 0.654 / 1.170 / 0.035 | T47 |
| T48 | 300 | compile, `rustc` processor (s) / peak (MiB), two rounds back to back, mean | 8.3 / 410 | 7.0 / 358 | T48 |
| T48 | 1 000 | compile, `rustc` processor (s) / peak (MiB) | 89.9 / 2 831 | 71.7 / 1 889 | T48 |
| T48 | 300 / 1 000 | longest function (lines) | 759 / 2 998 | 757 / 2 307 | T48 |
| T50 | 300 | plan (s) / peak (MiB), back to back | 0.017 / 34 | 0.009 / 30 | T50 |
| T50 | 1 000 | plan (s) / peak (MiB), back to back | 0.171 / 96 | 0.045 / 43 | T50 |
| T50 | 3 000 | plan (s) / peak (MiB), back to back | 0.750 / 323 | 0.137 / 62 | T50 |
| T51 | 300 | compile, `rustc` processor (s) / peak (MiB), back to back | 5.3 / 364 | 4.0 / 261 | T51 |
| T51 | 1 000 | compile, `rustc` processor (s) / peak (MiB), back to back | 55.0 / 1 889 | 20.0 / 457 | T51 |
| T51 | 1 000 | longest function (lines): `terms`, not the block (its runs: 363 lines at most) | 2 307 | 2 307 | T51 |
| T53 | 300 | compile, `rustc` processor (s) / peak (MiB) / longest function (lines) | 4.0 / 261 / 757 (T51) | 3.9 / 259 / 757 | T53 |
| T53 | 1 000 | compile, `rustc` processor (s) / peak (MiB) / longest function (lines) | 20.0 / 457 / 2 307 (T51) | 11.7 / 427 / 1 192 | T53 |
| T53 | 3 000 | compile, `rustc` processor (s) / peak (MiB) / longest function (lines), back to back | 27.3 / 603 / 2 475 (T51 binary) | 27.1 / 604 / 1 196 | T53 |

## The gates of the compact model (T54)

`Run compactmodel` (`PIPERINE_SCALE_SPIKE_GATE=1 PIPERINE_SCALE_SPIKE_CHAINS=3,10,30`, the release `source_execution` of the T53 tree; the binary was built before two renames of names alone). It ran alone, not pinned, in a `systemd-run --user --scope -p MemoryMax=14G -p MemorySwapMax=0`, at 2026-12-11 01:55 (load 1.6), and passed in 62.26 s. Unpinned, `rustc` runs on several cores: the compile figures are processor seconds, above the pinned runs of T53. Its lines:

```
FIGURE FS-P7.1 elaborate T(300)=0.120 T(1000)=0.252 T(3000)=0.668 marginal_lower=1.885e-4 marginal_upper=2.080e-4 ratio=1.10
GATE FS-P7.1 elaborate marginal(1000,3000) <= 1.5 * marginal(300,1000) PASS
FIGURE FS-P7.1 plan T(300)=0.007 T(1000)=0.068 T(3000)=0.237 marginal_lower=8.654e-5 marginal_upper=8.475e-5 ratio=0.98
GATE FS-P7.1 plan marginal(1000,3000) <= 1.5 * marginal(300,1000) PASS
FIGURE FS-P7.1 print T(300)=0.004 T(1000)=0.021 T(3000)=0.072 marginal_lower=2.494e-5 marginal_upper=2.551e-5 ratio=1.02
GATE FS-P7.1 print marginal(1000,3000) <= 1.5 * marginal(300,1000) PASS
FIGURE FS-P7.1 compile T(300)=4.550 T(1000)=21.141 T(3000)=39.295 marginal_lower=2.370e-2 marginal_upper=9.077e-3 ratio=0.38
GATE FS-P7.1 compile marginal(1000,3000) <= 1.5 * marginal(300,1000) PASS
FIGURE FS-P7.1 all stage failed=[]
GATE FS-P7.1 all stage marginal(1000,3000) <= 1.5 * marginal(300,1000) PASS
FIGURE FS-P7.2 rustc(3000) compiler_peak_mib=840 compiler_processor_s=39.270
GATE FS-P7.2 rustc(3000) peak <= 6 GiB and processor <= 600 s PASS
FIGURE FS-P7.3 front(3000) front_end_processor_s=0.978 front_end_peak_mib=98
GATE FS-P7.3 front(3000) processor <= 15 s and peak <= 512 MiB PASS
FIGURE FS-P7.4 operating point lets=3000 seconds=0.001
GATE FS-P7.4 operating point analysis(3000) <= 5 s PASS
FIGURE FS-P7.4 dc sweep lets=3000 seconds=0.012
GATE FS-P7.4 dc sweep analysis(3000) <= 5 s PASS
FIGURE FS-P7.4 ac sweep lets=3000 seconds=0.001
GATE FS-P7.4 ac sweep analysis(3000) <= 5 s PASS
FIGURE FS-P7.4 transient lets=3000 seconds=0.068
GATE FS-P7.4 transient analysis(3000) <= 5 s PASS
FIGURE FS-P7.4 all failed=[]
GATE FS-P7.4 all analysis(3000) <= 5 s PASS
FIGURE FS-P7.5 longest longest_function=1196
GATE FS-P7.5 longest function(3000) <= 2000 lines PASS
```

## The FS-P6 amendment (2026-12-11, spec A18)

The user's decision after T38 ("Ajustar ao laptop de 24 GB"): FS-P6 on the 24 GB laptop under a 16 GiB limit, on
`flops1000000` and `grid1000000`; the resident bound re-measured and pinned; `genflops1000000` to `fusion-widening`
(V20); the memory left to `front-end-memory`; the ratio over an unresolved base stated. Two measurements stand
behind the two figures the amendment pins.

### The resolution of an open (FS-P5.1, FS-P6.3)

How much two opens of the same case differ, run to run, decides when a lower decade's added time is noise. The runs
of record, each alone on the machine and pinned to core 2: T29 (`gains.md` § The open at 100 000, before Phase 5's
sites), T32 (§ The gates at 100 000) and T38 (§ The gates at 1 000 000, `grid` only, from its `FIGURE` line). The
worst spread of a cold open at 1 000 or 10 000, `(max - min) / max`:

| Case | Cold opens of record (s) | Spread |
| ---- | ------------------------ | ------ |
| `pipeline1000` | 2.127 (T29), 2.440 (T32) | 12.8 % |
| `grid10000` | 2.338 (T29), 2.344 (T32), 2.088 (T38) | 10.9 % |
| `genflops10000` | 2.611 (T29), 2.413 (T32) | 7.6 % |
| `grid1000` | 2.247 (T29), 2.225 (T32), 2.092 (T38) | 6.9 % |

(`genflops10000` warm moved 0.510 to 0.376 between T29 and T32 by T31's change to the bind, a gain, not a spread.)
The worst, 12.8 %, rounded up to the next 5 %: `MarginalCost::OPEN_RELATIVE_RESOLUTION = 0.15`. A lower decade that
added less than 15 % of the open at its upper size is taken as that time over the decade, and the `FIGURE` line
prints `base=... (the lower decade added ... s, under the resolution of ... s)`. On T38's `grid cold`
(`T(1000)=2.092 T(10000)=2.088 T(100000)=3.206`) the base is `3.480e-5` and the ratio 0.36 (it was `inf`).
The stage gates (FS-P2.1, FS-P3.1) and the spike (FS-P7.1) keep the clock's nanosecond alone: a ratio is finite,
and a quadratic stage is still judged by its own gate.

The same cases measured again on 2026-12-11, 02:10 to 02:12, three rounds pinned to core 2, while the
`spice-models` lane built on cores 4 to 11 (load 3.9 to 4.9): the spreads reach 54 % (`genflops1000` warm
0.155/0.087/0.071, `aliasflops10000` cold 3.183/5.032/2.500). Under a concurrent build the bench resolves nothing
at 1 000 and 10 000; that is why its timed gates are judged alone (spec A7), and why this figure is not the one
pinned. The lines (`COMPILE` lines cut after the build stage; the first case of each round, `flops1000`, printed
on libtest's `test ... ` line and was not kept by the filter):

```text
ROUND 1 02:10:06 load 3.95
COMPILE flops10000 n=10000 cold_s=3.070 warm_s=0.755 load_s=0.345 check_s=0.126 elaborate_s=0.136 plan_s=0.032 print_s=0.035 build_s=2.302
COMPILE pipeline1000 n=1000 cold_s=2.725 warm_s=0.172 load_s=0.077 check_s=0.015 elaborate_s=0.017 plan_s=0.005 print_s=0.003 build_s=2.586
COMPILE pipeline10000 n=10000 cold_s=4.389 warm_s=1.471 load_s=0.559 check_s=0.191 elaborate_s=0.227 plan_s=0.081 print_s=0.044 build_s=3.105
COMPILE chain1000 n=1000 cold_s=3.411 warm_s=0.151 load_s=0.099 check_s=0.018 elaborate_s=0.020 plan_s=0.005 print_s=0.005 build_s=3.244
COMPILE chain10000 n=10000 cold_s=3.339 warm_s=0.878 load_s=0.452 check_s=0.136 elaborate_s=0.156 plan_s=0.039 print_s=0.037 build_s=2.409
COMPILE grid1000 n=1000 cold_s=2.490 warm_s=0.153 load_s=0.065 check_s=0.012 elaborate_s=0.014 plan_s=0.003 print_s=0.003 build_s=2.372
COMPILE grid10000 n=10000 cold_s=3.607 warm_s=0.283 load_s=0.088 check_s=0.017 elaborate_s=0.041 plan_s=0.035 print_s=0.005 build_s=3.324
COMPILE genflops1000 n=1000 cold_s=3.764 warm_s=0.155 load_s=0.046 check_s=0.003 elaborate_s=0.006 plan_s=0.001 print_s=0.000 build_s=3.615
COMPILE genflops10000 n=10000 cold_s=4.223 warm_s=0.472 load_s=0.063 check_s=0.005 elaborate_s=0.068 plan_s=0.011 print_s=0.001 build_s=3.618
COMPILE aliasflops1000 n=1000 cold_s=2.648 warm_s=0.125 load_s=0.067 check_s=0.013 elaborate_s=0.013 plan_s=0.003 print_s=0.003 build_s=2.532
COMPILE aliasflops10000 n=10000 cold_s=3.183 warm_s=0.877 load_s=0.349 check_s=0.128 elaborate_s=0.139 plan_s=0.032 print_s=0.034 build_s=2.403
ROUND 2 02:10:58 load 4.58
COMPILE flops10000 n=10000 cold_s=2.600 warm_s=0.623 load_s=0.336 check_s=0.113 elaborate_s=0.122 plan_s=0.028 print_s=0.030 build_s=1.897
COMPILE pipeline1000 n=1000 cold_s=2.073 warm_s=0.112 load_s=0.062 check_s=0.012 elaborate_s=0.013 plan_s=0.004 print_s=0.003 build_s=1.964
COMPILE pipeline10000 n=10000 cold_s=3.298 warm_s=1.043 load_s=0.382 check_s=0.127 elaborate_s=0.155 plan_s=0.061 print_s=0.031 build_s=2.413
COMPILE chain1000 n=1000 cold_s=2.732 warm_s=0.157 load_s=0.071 check_s=0.013 elaborate_s=0.015 plan_s=0.003 print_s=0.003 build_s=2.607
COMPILE chain10000 n=10000 cold_s=4.096 warm_s=1.246 load_s=0.502 check_s=0.163 elaborate_s=0.188 plan_s=0.048 print_s=0.044 build_s=3.005
COMPILE grid1000 n=1000 cold_s=3.399 warm_s=0.144 load_s=0.093 check_s=0.018 elaborate_s=0.019 plan_s=0.004 print_s=0.005 build_s=3.240
COMPILE grid10000 n=10000 cold_s=2.703 warm_s=0.208 load_s=0.078 check_s=0.015 elaborate_s=0.037 plan_s=0.032 print_s=0.005 build_s=2.468
COMPILE genflops1000 n=1000 cold_s=2.269 warm_s=0.087 load_s=0.037 check_s=0.003 elaborate_s=0.005 plan_s=0.001 print_s=0.000 build_s=2.189
COMPILE genflops10000 n=10000 cold_s=2.931 warm_s=0.566 load_s=0.037 check_s=0.003 elaborate_s=0.043 plan_s=0.008 print_s=0.001 build_s=2.382
COMPILE aliasflops1000 n=1000 cold_s=3.141 warm_s=0.156 load_s=0.095 check_s=0.019 elaborate_s=0.019 plan_s=0.004 print_s=0.005 build_s=2.979
COMPILE aliasflops10000 n=10000 cold_s=5.032 warm_s=1.167 load_s=0.505 check_s=0.198 elaborate_s=0.212 plan_s=0.050 print_s=0.055 build_s=3.861
ROUND 3 02:11:42 load 4.91
COMPILE flops10000 n=10000 cold_s=3.281 warm_s=0.742 load_s=0.382 check_s=0.139 elaborate_s=0.155 plan_s=0.036 print_s=0.039 build_s=2.435
COMPILE pipeline1000 n=1000 cold_s=2.090 warm_s=0.112 load_s=0.066 check_s=0.013 elaborate_s=0.015 plan_s=0.005 print_s=0.003 build_s=1.973
COMPILE pipeline10000 n=10000 cold_s=2.858 warm_s=0.867 load_s=0.376 check_s=0.125 elaborate_s=0.159 plan_s=0.055 print_s=0.028 build_s=2.008
COMPILE chain1000 n=1000 cold_s=2.030 warm_s=0.100 load_s=0.056 check_s=0.010 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=1.934
COMPILE chain10000 n=10000 cold_s=2.667 warm_s=0.741 load_s=0.330 check_s=0.105 elaborate_s=0.131 plan_s=0.032 print_s=0.028 build_s=1.951
COMPILE grid1000 n=1000 cold_s=1.976 warm_s=0.097 load_s=0.054 check_s=0.010 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=1.883
COMPILE grid10000 n=10000 cold_s=2.085 warm_s=0.167 load_s=0.054 check_s=0.010 elaborate_s=0.025 plan_s=0.023 print_s=0.003 build_s=1.913
COMPILE genflops1000 n=1000 cold_s=1.882 warm_s=0.071 load_s=0.031 check_s=0.002 elaborate_s=0.004 plan_s=0.001 print_s=0.000 build_s=1.816
COMPILE genflops10000 n=10000 cold_s=2.170 warm_s=0.327 load_s=0.031 check_s=0.002 elaborate_s=0.035 plan_s=0.006 print_s=0.000 build_s=1.820
COMPILE aliasflops1000 n=1000 cold_s=1.940 warm_s=0.095 load_s=0.054 check_s=0.010 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=1.847
COMPILE aliasflops10000 n=10000 cold_s=2.500 warm_s=0.643 load_s=0.280 check_s=0.100 elaborate_s=0.114 plan_s=0.025 print_s=0.027 build_s=1.878
```

### The resident bytes per element at the end of a 1 000 000 open (FS-P6.5)

`flops1000000` and `grid1000000`, two rounds, one process per case, pinned to core 2, in
`systemd-run --user --scope -p MemoryMax=13G -p MemorySwapMax=0 -p OOMPolicy=continue` (the release bench binary of
`df7c5ff4b`), 02:13 to 02:21, 19.4 GB available at the start; the `spice-models` lane built on cores 4 to 11 (the
seconds are not of record; the bytes are). Both cases complete; the group peaked at 10 541 248 512 bytes
(`flops1000000`, inside 13 GiB and so inside 16 GiB). The bench still judged the 5 GiB form of FS-P6 (this run is
the measure, not the gate). The resident bytes per element at the end of the cold open (`FIGURE FS-P6.5`):

| Case | Round 1 | Round 2 | T36 (14 GiB scope) |
| ---- | ------- | ------- | ------------------ |
| `flops1000000` | 6 844 | 6 845 | 6 853 |
| `grid1000000` | 4 227 | 4 227 | 4 227 |

The worst, 6 853, rounded up to the next 512 bytes: `GateSeries::RESIDENT_BYTES_PER_ELEMENT = 7168` (4.6 % above
it). What holds it is `profile-1m.md` § What fails at 1 000 000 (M4, M5, glibc's freed pages), now
`front-end-memory`'s.

```text
ROUND 1 02:13:15 load 2.28 available_mb 19439
COMPILE grid1000000 n=1000000 cold_s=16.917 warm_s=13.731 ... peak_kb=4467180 resident_kb=4128184 probe=10
FIGURE FS-P6.1 flops1000000 cold seconds=89.962
FIGURE FS-P6.1 flops1000000 warm seconds=99.556
FIGURE FS-P6.1 grid1000000 cold seconds=16.917
FIGURE FS-P6.1 grid1000000 warm seconds=13.731
FIGURE FS-P6.2 flops1000000 limit_bytes=13958643712 peak_bytes=10540343296
FIGURE FS-P6.2 grid1000000 limit_bytes=13958643712 peak_bytes=10540343296
FIGURE FS-P6.5 flops1000000 bytes_per_element=6844
FIGURE FS-P6.5 grid1000000 bytes_per_element=4227
PEAK 10540343296
ROUND 2 02:17:07 load 3.18 available_mb 18572
COMPILE grid1000000 n=1000000 cold_s=19.128 warm_s=13.458 ... peak_kb=4553460 resident_kb=4127760 probe=10
FIGURE FS-P6.1 flops1000000 cold seconds=115.877
FIGURE FS-P6.1 flops1000000 warm seconds=92.737
FIGURE FS-P6.1 grid1000000 cold seconds=19.128
FIGURE FS-P6.1 grid1000000 warm seconds=13.458
FIGURE FS-P6.2 flops1000000 limit_bytes=13958643712 peak_bytes=10541248512
FIGURE FS-P6.2 grid1000000 limit_bytes=13958643712 peak_bytes=10541248512
FIGURE FS-P6.5 flops1000000 bytes_per_element=6845
FIGURE FS-P6.5 grid1000000 bytes_per_element=4227
PEAK 10541248512
```

| Task | Case | Measure | Before | After | Commit |
| ---- | ---- | ------- | ------ | ----- | ------ |
| A18 | flops1000000 | group peak (bytes), 13 GiB scope | killed at 5 GiB | 10 541 248 512 | amendment |
| A18 | flops1000000 | resident (bytes per element) | - | 6 845 | amendment |
| A18 | grid1000000 | resident (bytes per element) | 4 227 | 4 227 | amendment |


## The costs the feature leaves (T40)

Two series the bench measures and no gate judges (`CompileSeries::measured_only`: `modules`, `ladder`, run only
when `COMPILE_BENCH` names them), and the residual of the fused run T31 left. 2026-12-11, the release bench binary
of the T40 tree, one case per process, pinned to core 2, each in
`systemd-run --user --scope -p MemoryMax=13G -p MemorySwapMax=0 -p OOMPolicy=continue`, while the `spice-models`
lane built and tested on cores 4 to 11 (load 3 to 7): the seconds carry that noise; the shape of the costs does
not depend on it. A first run of the four cases in one scope without `OOMPolicy=continue` (04:06 to 04:12) was
stopped whole when `modules10000` reached 13 GiB.

### The cost per module definition (`modules`: N leaf modules, each defined once and placed once)

```text
COMPILE modules1000 n=1000 cold_s=321.805 warm_s=1.002 load_s=0.223 check_s=0.045 elaborate_s=0.386 plan_s=0.066 print_s=0.058 build_s=320.852 library_s=0.149 bind_s=0.026 source_bytes=6818555 table_bytes=491696 peak_kb=163652 resident_kb=60704 probe=10
COMPILE modules10000 FAILED (exit status: 101 after 61 s)
```

`modules1000`: the front end, plan and print take 0.78 s; `rustc` takes 320.9 s on 6.8 MB of source (one core):
0.32 s per module definition, against 0.0005 s per instance of one definition (`flops`). `modules10000` (about
68 MB of source) is killed at 13 GiB in the build (the group peaked at 13 GiB; the case process panics when its
compiler is killed). The cost per definition is `rustc`'s, linear in the code it is given at best and over 13 GiB
at 10 000 definitions: a row of `GAPS.md` (T41).

### The analog compile (`ladder`: N resistors, half in series and half shunt, driven by a 1 V source)

```text
COMPILE ladder1000 n=1000 cold_s=4.369 warm_s=0.213 load_s=0.107 check_s=0.015 elaborate_s=0.017 plan_s=0.001 print_s=0.002 build_s=4.161 library_s=0.013 bind_s=0.052 source_bytes=147427 table_bytes=2448 peak_kb=46052 resident_kb=40880 probe=10
COMPILE ladder10000 n=10000 cold_s=16.375 warm_s=1.672 load_s=0.688 check_s=0.201 elaborate_s=0.251 plan_s=0.008 print_s=0.028 build_s=14.184 library_s=0.031 bind_s=0.984 source_bytes=1170287 table_bytes=2448 peak_kb=195548 resident_kb=176016 probe=10
```

| Stage | ladder1000 (s) | ladder10000 (s) | per element, 1 000 (us) | added per element, 1 000 to 10 000 (us) |
| ----- | -------------- | --------------- | ----------------------- | ---------------------------------------- |
| load | 0.107 | 0.688 | 107 | 65 |
| check | 0.015 | 0.201 | 15 | 21 |
| elaborate | 0.017 | 0.251 | 17 | 26 |
| plan | 0.001 | 0.008 | 1 | 1 |
| print | 0.002 | 0.028 | 2 | 3 |
| build | 4.161 | 14.184 | 4 161 | 1 114 |
| bind | 0.052 | 0.984 | 52 | 104 |

The printed source grows with the resistors (147 kB to 1.17 MB, about 113 bytes per resistor, where a digital series prints one source for any size), so
`rustc` is linear in it (1.1 ms per resistor added). The bind adds twice per element in the upper decade what it
costs per element at 1 000 (0.052 s to 0.984 s for ten times the resistors): the analog bind is super-linear on
this evidence. Check and elaborate add 1.4 to 1.5 times more per element in the upper decade, inside the bench's
stage rule of 2.0. A row of `GAPS.md` (T41) for the bind and for the analog source growing with the instances.

### The residual of the fused run (`flops10000`, `DIGITAL_BENCH_CYCLES=1000`, T23 against the T40 tree)

The `digital_bench` binaries of T23 (`6acb94984`, built in a detached worktree, removed after) and of this tree,
alternated three rounds, pinned to core 2 (04:30 to 04:33, load 5.7 to 6.5):

```text
ROUND 1 t23  CASE flops10000 cycles=1000 ns/cycle=320827
ROUND 1 head CASE flops10000 cycles=1000 ns/cycle=432451
ROUND 2 t23  CASE flops10000 cycles=1000 ns/cycle=265868
ROUND 2 head CASE flops10000 cycles=1000 ns/cycle=349643
ROUND 3 t23  CASE flops10000 cycles=1000 ns/cycle=297253
ROUND 3 head CASE flops10000 cycles=1000 ns/cycle=251442
```

Medians 297 253 (T23) against 349 643 (this tree), 18 % over; the best runs 265 868 against 251 442, 5 % under.
Under the concurrent build the spread of either binary (21 % for T23, 72 % for this tree) is larger than the
residual T31 measured alone (7 %), so this run neither confirms nor clears it. It is kept as a row of `GAPS.md`
(T41) with T31's figure (196 130 against 211 573 ns per cycle, alone) and this run's, owner `fusion-widening`
(the fused run's costs, V24 and V25).

## The 100 000 cases of the digital bench (T39)

`Run benchheavy`, 2026-12-11, the release `digital_bench` of the T40 tree (`f79397b40`; T41 changed no code), pinned to
core 2, in `systemd-run --user --scope -p MemoryMax=13G -p MemorySwapMax=0 -p OOMPolicy=continue`, while the
`spice-models` lane built and tested on cores 4 to 11 (load 8.4 at the start). The gates are `digital-performance`'s
(C46, C47 of this feature carry its C10 and C39 at 100 000): reported here, not judged.

Two corrections to `Run benchheavy` came out of the first run (04:33 to 05:41, below):
- **The selection.** It named only the 100 000 cases, so every gate over the base of 100 printed
  `SKIPPED (flops100 not selected)`. The line now names `flops100,pipeline100,chain100` too.
- **The twins.** The Verilator twins of `pipeline100000` and `chain100000` did not verilate inside `run.sh`'s
  30-minute wall (4 500 MB + 4 GB swap, single core under `taskset -c 2`).

They were built once beforehand, as `run.sh` calls `verilator`, in a 13 GiB no-swap scope on cores 0, 1 and 3:
- `pipeline100000` built in 9 210 s (`cvt` 8 997 s, `bld` 209 s, 2.7 GB peak); `run.sh` takes the built `obj_dir/sim`.
- `chain100000` was killed by the OOM killer at 13 GiB in verilation after 170 s. Its twin cannot be built on the
  24 GB laptop under the RAM rule, so `DP-P5.11 chain100000` has no Verilator figure.

### The first run (the 100 000 cases alone)

```text
CASE flops100000 cycles=3 compile_s=14.56 run_s=0.010 ns/cycle=3176095 ns/call=11 calls/cycle=300007 peak_mib=1136 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=39822.1 ratio=79.76 probe=3
CASE pipeline100000 cycles=3 compile_s=19.96 run_s=0.013 ns/cycle=4352287 ns/call=11 calls/cycle=400007 peak_mib=1474 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=n/a ratio=n/a probe=3
CASE chain100000 cycles=3 compile_s=15.97 run_s=0.002 ns/cycle=547923 ns/call=5 calls/cycle=100007 peak_mib=1456 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=n/a ratio=n/a probe=3
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3843.02s
NO BUDGET SKIP
GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (flops100 not selected)
GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (flops100 not selected)
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100 not selected)
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100 not selected)
```

### The run with the base of 100 (08:18 to 08:57)

The selection is by prefix, so the 1 000 and 10 000 cases of the three series ran too.

```text
CASE pipeline100_require cycles=5000 compile_s=2.70 run_s=0.244 ns/cycle=48888 ns/call=120 calls/cycle=407 peak_mib=65 baseline_ns/cycle=516160 factor=10.56 verilator_ns/cycle=364.2 ratio=134.23 probe=5000
CASE flops100 cycles=20000 compile_s=2.24 run_s=0.106 ns/cycle=5308 ns/call=17 calls/cycle=307 peak_mib=94 baseline_ns/cycle=256605 factor=48.34 verilator_ns/cycle=62.2 ratio=85.35 probe=20000
CASE flops1000 cycles=1000 compile_s=2.30 run_s=0.025 ns/cycle=24971 ns/call=8 calls/cycle=3007 peak_mib=125 baseline_ns/cycle=7703311 factor=308.49 verilator_ns/cycle=430.7 ratio=57.98 probe=1000
CASE flops1000@full cycles=1000 compile_s=2.30 run_s=0.024 ns/cycle=23779 ns/call=8 calls/cycle=3007 peak_mib=136 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=n/a ratio=n/a probe=1000
CASE flops1000@tracked cycles=1000 compile_s=2.30 run_s=0.024 ns/cycle=23733 ns/call=8 calls/cycle=3007 peak_mib=142 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=n/a ratio=n/a probe=1000
CASE flops10000 cycles=20 compile_s=0.77 run_s=0.004 ns/cycle=221180 ns/call=7 calls/cycle=30007 peak_mib=272 baseline_ns/cycle=910255567 factor=4115.45 verilator_ns/cycle=7590.2 ratio=29.14 probe=20
CASE flops100000 cycles=3 compile_s=8.43 run_s=0.009 ns/cycle=2871134 ns/call=10 calls/cycle=300007 peak_mib=1248 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=37170.2 ratio=77.24 probe=3
CASE pipeline100 cycles=5000 compile_s=4.93 run_s=0.039 ns/cycle=7761 ns/call=19 calls/cycle=407 peak_mib=834 baseline_ns/cycle=333267 factor=42.94 verilator_ns/cycle=161.2 ratio=48.15 probe=5000
CASE pipeline100@full cycles=5000 compile_s=4.93 run_s=0.036 ns/cycle=7117 ns/call=17 calls/cycle=407 peak_mib=834 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=n/a ratio=n/a probe=5000
CASE pipeline100@tracked cycles=5000 compile_s=4.93 run_s=0.044 ns/cycle=8801 ns/call=22 calls/cycle=407 peak_mib=834 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=n/a ratio=n/a probe=5000
CASE pipeline1000 cycles=500 compile_s=3.61 run_s=0.015 ns/cycle=29775 ns/call=7 calls/cycle=4007 peak_mib=835 baseline_ns/cycle=9025449 factor=303.12 verilator_ns/cycle=794.2 ratio=37.49 probe=500
CASE pipeline10000 cycles=20 compile_s=3.52 run_s=0.006 ns/cycle=305760 ns/call=8 calls/cycle=40007 peak_mib=837 baseline_ns/cycle=1168374908 factor=3821.22 verilator_ns/cycle=2421.0 ratio=126.29 probe=20
CASE pipeline100000 cycles=3 compile_s=11.05 run_s=0.012 ns/cycle=3905476 ns/call=10 calls/cycle=400007 peak_mib=1682 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=24977.6 ratio=156.36 probe=3
CASE chain100 cycles=5000 compile_s=2.32 run_s=0.016 ns/cycle=3223 ns/call=30 calls/cycle=107 peak_mib=1427 baseline_ns/cycle=52556 factor=16.30 verilator_ns/cycle=94.8 ratio=34.00 probe=5000
CASE chain1000 cycles=500 compile_s=2.40 run_s=0.003 ns/cycle=5771 ns/call=6 calls/cycle=1007 peak_mib=1428 baseline_ns/cycle=462041 factor=80.06 verilator_ns/cycle=824.1 ratio=7.00 probe=500
CASE chain10000 cycles=20 compile_s=3.32 run_s=0.001 ns/cycle=43541 ns/call=4 calls/cycle=10007 peak_mib=1432 baseline_ns/cycle=9071342 factor=208.34 verilator_ns/cycle=13758.2 ratio=3.16 probe=20
CASE chain100000 cycles=3 compile_s=10.10 run_s=0.002 ns/cycle=626609 ns/call=6 calls/cycle=100007 peak_mib=1806 baseline_ns/cycle=n/a factor=n/a verilator_ns/cycle=n/a ratio=n/a probe=3
SERIES flops slope_ours=0.915 slope_verilator=0.958
SERIES pipeline slope_ours=0.912 slope_verilator=0.705
SERIES chain slope_ours=0.774 slope_verilator=1.081
GATE DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes SKIPPED (judged by the capped run (DIGITAL_BENCH_LONG=1))
GATE DP-P1.2 counter64 peak(20M) - peak(2M) <= 16 MiB SKIPPED (judged by digital_bench_heap)
GATE DP-P1.3 flops1000 peak(10000) - peak(1000) <= 16 MiB SKIPPED (judged by digital_bench_heap)
GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS
GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS
GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 PASS
GATE DP-P3.3 counter64,dpwm allocations per device call < 0.01 SKIPPED (judged by digital_bench_heap)
GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 SKIPPED (sparse10000 not selected)
GATE DP-P5.11 flops1000 ratio(N)/ratio(100) = 0.68 <= 1.5 PASS
GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.34 <= 1.5 PASS
GATE DP-P5.11 flops100000 ratio(N)/ratio(100) = 0.91 <= 1.5 PASS
GATE DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.78 <= 1.5 PASS
GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 2.62 <= 1.5 FAIL
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) = 3.25 <= 1.5 FAIL
GATE DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.21 <= 1.5 PASS
GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.09 <= 1.5 PASS
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (no twin figure for chain100000)
GATE DP-P5.14 dpwm fused Dpwm, Never SKIPPED (dpwm not selected)
GATE DP-P5.14 pipeline100_require fused 100/100 PASS
GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) SKIPPED (fsm not selected)
GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2308.75s
NO BUDGET SKIP
```

What the run prints for C46 and C47:
- `GATE DP-P2.3 flops100000` **PASS**.
- `GATE DP-P5.11 flops100000` **PASS**, at 0.91.
- `GATE DP-P5.11 pipeline100000` **FAIL**, at 3.25. `pipeline10000` also prints FAIL, at 2.62, where T28 printed
  PASS at 1.16.
- `GATE DP-P5.11 chain100000` prints `SKIPPED (no twin figure)`.

**Why the pipeline gates moved.** It is the base, Verilator's `pipeline100`, not our run. Our side matches T28:
`pipeline10000` ran 305 760 ns/cycle against 294 962 and 295 277. Verilator's twin of `pipeline100` printed 161.2
ns/cycle, against 49.2 in the run of record of `digital-performance` (`diagnosis.md`, the table of its T67 run).
The same twin, timed again at 09:00 with nothing else of this lane running (load 5.6), five runs pinned to core 2
and three unpinned, ran 82 to 121 ns/cycle (0.411 s to 0.604 s for 5 000 000 cycles). Over the run-of-record base
of 49.2 ns, `ratio(100)` is 157.7, so `pipeline100000` would be at 156.36 / 157.7 = 0.99 and `pipeline10000` at 0.80.
The figure moves threefold under the concurrent load of the other lane; this run does not settle the gate. T42 runs
`Run benchheavy` again; a FAIL there stands as printed, for the Verifier and the user.

| Case | ours ns/cycle | Verilator ns/cycle | ratio | ns per element (ours) |
| ---- | ------------- | ------------------ | ----- | --------------------- |
| flops100 | 5 308 | 62.2 | 85.35 | 53.1 |
| flops100000 | 2 871 134 | 37 170.2 | 77.24 | 28.7 |
| pipeline100 | 7 761 | 161.2 | 48.15 | 77.6 |
| pipeline100000 | 3 905 476 | 24 977.6 | 156.36 | 39.1 |
| chain100 | 3 223 | 94.8 | 34.00 | 32.2 |
| chain100000 | 626 609 | n/a (no twin) | n/a | 6.3 |

## F2: the `chain100000` Verilator twin builds (verification finding F2)

`gen.py` writes `chain` with one wire per stage (`g[i].y`, read as `g[i-1].y`) in place of the array `c[0:N]`; the same flags
build `chain100` and `chain100000` (no `-fno-dfg`, none needed). Build of `chain100000` in a 13 GiB, no-swap scope,
pinned: Verilator 285 s (`elab=3.35 cvt=52.4 bld=223.7`), 1 543 MB allocated, 196 C++ files. Smoke timing, best of 5,
pinned, NOT a judgement (the machine was loaded by a concurrent build; the protocol of A7 and F3 judges):
`chain100` 89.5 ns/cycle, `chain100000` 86 188.8 ns/cycle (5 000 cycles). `run.sh` now times best of 5 under `taskset -c 2`
and takes `TWIN_BUILD_MEMORY` and `TWIN_BUILD_SWAP` for the build scope (defaults 4500M and 4G).

## T42: the lines of the three re-runs (verification finding F10)

Copied from `/var/tmp/piperine-tmp-fes/rerun-*.log` (outside the repository). These re-runs were not under the quiet protocol of F3 (not pinned for `compileheavy` and `bench`); the figures of record come from the quiet `check_proofs.py` re-run.

### rerun-bench

```
START bench 10:18:08 load 1.58
GATE DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes SKIPPED (judged by the capped run (DIGITAL_BENCH_LONG=1))
GATE DP-P1.2 counter64 peak(20M) - peak(2M) <= 16 MiB SKIPPED (judged by digital_bench_heap)
GATE DP-P1.3 flops1000 peak(10000) - peak(1000) <= 16 MiB SKIPPED (judged by digital_bench_heap)
GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS
GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS
GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (flops100000 not selected)
GATE DP-P3.3 counter64,dpwm allocations per device call < 0.01 SKIPPED (judged by digital_bench_heap)
GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS
GATE DP-P5.11 flops1000 ratio(N)/ratio(100) = 0.76 <= 1.5 PASS
GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.81 <= 1.5 PASS
GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (flops100000 not selected)
GATE DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.79 <= 1.5 PASS
GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 1.10 <= 1.5 PASS
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100000 not selected)
GATE DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.20 <= 1.5 PASS
GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.13 <= 1.5 PASS
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100000 not selected)
GATE DP-P5.14 dpwm fused Dpwm, Never PASS
GATE DP-P5.14 pipeline100_require fused 100/100 PASS
GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
END 10:19:04 exit=0
```

### rerun-compileheavy

```
START compileheavy 10:16:22 load 3.83
COMPILE flops1000 n=1000 cold_s=1.037 warm_s=0.102 load_s=0.055 check_s=0.010 elaborate_s=0.010 plan_s=0.002 print_s=0.003 build_s=0.944 library_s=0.008 bind_s=0.005 source_bytes=31062 table_bytes=146780 peak_kb=47504 resident_kb=37648 probe=10
COMPILE flops10000 n=10000 cold_s=1.561 warm_s=0.626 load_s=0.285 check_s=0.098 elaborate_s=0.111 plan_s=0.025 print_s=0.029 build_s=0.938 library_s=0.022 bind_s=0.054 source_bytes=31077 table_bytes=1466920 peak_kb=134664 resident_kb=120932 probe=10
COMPILE flops100000 n=100000 cold_s=8.457 warm_s=6.931 load_s=2.910 check_s=1.292 elaborate_s=1.465 plan_s=0.361 print_s=0.369 build_s=1.072 library_s=0.201 bind_s=0.788 source_bytes=31092 table_bytes=14848184 peak_kb=1113508 resident_kb=695716 probe=10
COMPILE pipeline1000 n=1000 cold_s=1.056 warm_s=0.117 load_s=0.061 check_s=0.012 elaborate_s=0.013 plan_s=0.004 print_s=0.003 build_s=0.948 library_s=0.008 bind_s=0.007 source_bytes=37629 table_bytes=185892 peak_kb=49612 resident_kb=42020 probe=10
COMPILE pipeline10000 n=10000 cold_s=1.789 warm_s=0.868 load_s=0.372 check_s=0.121 elaborate_s=0.156 plan_s=0.054 print_s=0.029 build_s=0.949 library_s=0.025 bind_s=0.082 source_bytes=37652 table_bytes=1852048 peak_kb=177224 resident_kb=145916 probe=10
COMPILE pipeline100000 n=100000 cold_s=10.870 warm_s=9.547 load_s=3.804 check_s=1.558 elaborate_s=1.931 plan_s=0.749 print_s=0.384 build_s=1.094 library_s=0.225 bind_s=1.126 source_bytes=37675 table_bytes=18693328 peak_kb=1360200 resident_kb=882632 probe=10
COMPILE chain1000 n=1000 cold_s=1.008 warm_s=0.105 load_s=0.056 check_s=0.010 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=0.912 library_s=0.008 bind_s=0.005 source_bytes=32755 table_bytes=105536 peak_kb=48476 resident_kb=40552 probe=10
COMPILE chain10000 n=10000 cold_s=1.653 warm_s=0.743 load_s=0.324 check_s=0.103 elaborate_s=0.129 plan_s=0.031 print_s=0.030 build_s=0.946 library_s=0.023 bind_s=0.067 source_bytes=32767 table_bytes=1050560 peak_kb=148884 resident_kb=130168 probe=10
COMPILE chain100000 n=100000 cold_s=9.482 warm_s=7.959 load_s=3.381 check_s=1.352 elaborate_s=1.668 plan_s=0.488 print_s=0.411 build_s=1.056 library_s=0.207 bind_s=0.920 source_bytes=32779 table_bytes=10680584 peak_kb=1199480 resident_kb=713876 probe=10
COMPILE grid1000 n=1000 cold_s=1.090 warm_s=0.104 load_s=0.053 check_s=0.010 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=0.997 library_s=0.008 bind_s=0.005 source_bytes=32953 table_bytes=146964 peak_kb=47832 resident_kb=37912 probe=10
COMPILE grid10000 n=10000 cold_s=1.141 warm_s=0.173 load_s=0.059 check_s=0.010 elaborate_s=0.026 plan_s=0.024 print_s=0.003 build_s=0.962 library_s=0.009 bind_s=0.048 source_bytes=32966 table_bytes=769088 peak_kb=72300 resident_kb=63416 probe=10
COMPILE grid100000 n=100000 cold_s=2.118 warm_s=0.976 load_s=0.055 check_s=0.011 elaborate_s=0.170 plan_s=0.270 print_s=0.006 build_s=1.052 library_s=0.017 bind_s=0.537 source_bytes=32979 table_bytes=6990340 peak_kb=468256 resident_kb=433108 probe=10
COMPILE genflops1000 n=1000 cold_s=0.972 warm_s=0.076 load_s=0.031 check_s=0.002 elaborate_s=0.004 plan_s=0.001 print_s=0.000 build_s=0.906 library_s=0.006 bind_s=0.022 source_bytes=29232 table_bytes=2300 peak_kb=39552 resident_kb=33184 probe=10
COMPILE genflops10000 n=10000 cold_s=1.241 warm_s=0.333 load_s=0.031 check_s=0.002 elaborate_s=0.034 plan_s=0.005 print_s=0.000 build_s=0.895 library_s=0.006 bind_s=0.266 source_bytes=29232 table_bytes=2300 peak_kb=161464 resident_kb=133932 probe=10
COMPILE genflops100000 n=100000 cold_s=4.165 warm_s=3.180 load_s=0.030 check_s=0.002 elaborate_s=0.314 plan_s=0.075 print_s=0.007 build_s=0.905 library_s=0.005 bind_s=2.826 source_bytes=29232 table_bytes=2300 peak_kb=1375012 resident_kb=1125316 probe=10
COMPILE aliasflops1000 n=1000 cold_s=1.067 warm_s=0.115 load_s=0.055 check_s=0.010 elaborate_s=0.011 plan_s=0.003 print_s=0.003 build_s=0.972 library_s=0.009 bind_s=0.005 source_bytes=31062 table_bytes=146784 peak_kb=47728 resident_kb=37788 probe=10
COMPILE aliasflops10000 n=10000 cold_s=1.697 warm_s=0.676 load_s=0.293 check_s=0.104 elaborate_s=0.116 plan_s=0.027 print_s=0.029 build_s=1.041 library_s=0.026 bind_s=0.061 source_bytes=31077 table_bytes=1466924 peak_kb=134688 resident_kb=122920 probe=10
COMPILE aliasflops100000 n=100000 cold_s=8.733 warm_s=7.237 load_s=2.854 check_s=1.307 elaborate_s=1.515 plan_s=0.365 print_s=0.376 build_s=1.209 library_s=0.232 bind_s=0.874 source_bytes=31092 table_bytes=14848188 peak_kb=1123788 resident_kb=682608 probe=10
FIGURE FS-P2.1 flops load T(1000)=0.055 T(10000)=0.285 T(100000)=2.910 marginal_lower=2.556e-5 marginal_upper=2.917e-5 ratio=1.14
GATE FS-P2.1 flops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops check T(1000)=0.010 T(10000)=0.098 T(100000)=1.292 marginal_lower=9.778e-6 marginal_upper=1.327e-5 ratio=1.36
GATE FS-P2.1 flops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops elaborate T(1000)=0.010 T(10000)=0.111 T(100000)=1.465 marginal_lower=1.122e-5 marginal_upper=1.504e-5 ratio=1.34
GATE FS-P2.1 flops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline load T(1000)=0.061 T(10000)=0.372 T(100000)=3.804 marginal_lower=3.456e-5 marginal_upper=3.813e-5 ratio=1.10
GATE FS-P2.1 pipeline load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline check T(1000)=0.012 T(10000)=0.121 T(100000)=1.558 marginal_lower=1.211e-5 marginal_upper=1.597e-5 ratio=1.32
GATE FS-P2.1 pipeline check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline elaborate T(1000)=0.013 T(10000)=0.156 T(100000)=1.931 marginal_lower=1.589e-5 marginal_upper=1.972e-5 ratio=1.24
GATE FS-P2.1 pipeline elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain load T(1000)=0.056 T(10000)=0.324 T(100000)=3.381 marginal_lower=2.978e-5 marginal_upper=3.397e-5 ratio=1.14
GATE FS-P2.1 chain load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain check T(1000)=0.010 T(10000)=0.103 T(100000)=1.352 marginal_lower=1.033e-5 marginal_upper=1.388e-5 ratio=1.34
GATE FS-P2.1 chain check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 chain elaborate T(1000)=0.011 T(10000)=0.129 T(100000)=1.668 marginal_lower=1.311e-5 marginal_upper=1.710e-5 ratio=1.30
GATE FS-P2.1 chain elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid load T(1000)=0.053 T(10000)=0.059 T(100000)=0.055 marginal_lower=6.667e-7 marginal_upper=-4.444e-8 ratio=0.00
GATE FS-P2.1 grid load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid check T(1000)=0.010 T(10000)=0.010 T(100000)=0.011 marginal_lower=0.000e0 marginal_upper=1.111e-8 base=1.111e-13 (the lower decade added 0.000e0 s, under the resolution of 1.000e-9 s) ratio=100000.00
GATE FS-P2.1 grid check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid elaborate T(1000)=0.011 T(10000)=0.026 T(100000)=0.170 marginal_lower=1.667e-6 marginal_upper=1.600e-6 ratio=0.96
GATE FS-P2.1 grid elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops load T(1000)=0.031 T(10000)=0.031 T(100000)=0.030 marginal_lower=0.000e0 marginal_upper=-1.111e-8 base=1.111e-13 (the lower decade added 0.000e0 s, under the resolution of 1.000e-9 s) ratio=0.00
GATE FS-P2.1 genflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops check T(1000)=0.002 T(10000)=0.002 T(100000)=0.002 marginal_lower=0.000e0 marginal_upper=0.000e0 base=1.111e-13 (the lower decade added 0.000e0 s, under the resolution of 1.000e-9 s) ratio=0.00
GATE FS-P2.1 genflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops elaborate T(1000)=0.004 T(10000)=0.034 T(100000)=0.314 marginal_lower=3.333e-6 marginal_upper=3.111e-6 ratio=0.93
GATE FS-P2.1 genflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops load T(1000)=0.055 T(10000)=0.293 T(100000)=2.854 marginal_lower=2.644e-5 marginal_upper=2.846e-5 ratio=1.08
GATE FS-P2.1 aliasflops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops check T(1000)=0.010 T(10000)=0.104 T(100000)=1.307 marginal_lower=1.044e-5 marginal_upper=1.337e-5 ratio=1.28
GATE FS-P2.1 aliasflops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 aliasflops elaborate T(1000)=0.011 T(10000)=0.116 T(100000)=1.515 marginal_lower=1.167e-5 marginal_upper=1.554e-5 ratio=1.33
GATE FS-P2.1 aliasflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
GATE FS-P2.1 all worst of 18 PASS
FIGURE FS-P3.1 flops plan T(1000)=0.002 T(10000)=0.025 T(100000)=0.361 marginal_lower=2.556e-6 marginal_upper=3.733e-6 ratio=1.46
GATE FS-P3.1 flops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops print T(1000)=0.003 T(10000)=0.029 T(100000)=0.369 marginal_lower=2.889e-6 marginal_upper=3.778e-6 ratio=1.31
GATE FS-P3.1 flops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops bind T(1000)=0.005 T(10000)=0.054 T(100000)=0.788 marginal_lower=5.444e-6 marginal_upper=8.156e-6 ratio=1.50
GATE FS-P3.1 flops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline plan T(1000)=0.004 T(10000)=0.054 T(100000)=0.749 marginal_lower=5.556e-6 marginal_upper=7.722e-6 ratio=1.39
GATE FS-P3.1 pipeline plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline print T(1000)=0.003 T(10000)=0.029 T(100000)=0.384 marginal_lower=2.889e-6 marginal_upper=3.944e-6 ratio=1.37
GATE FS-P3.1 pipeline print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline bind T(1000)=0.007 T(10000)=0.082 T(100000)=1.126 marginal_lower=8.333e-6 marginal_upper=1.160e-5 ratio=1.39
GATE FS-P3.1 pipeline bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain plan T(1000)=0.003 T(10000)=0.031 T(100000)=0.488 marginal_lower=3.111e-6 marginal_upper=5.078e-6 ratio=1.63
GATE FS-P3.1 chain plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain print T(1000)=0.003 T(10000)=0.030 T(100000)=0.411 marginal_lower=3.000e-6 marginal_upper=4.233e-6 ratio=1.41
GATE FS-P3.1 chain print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 chain bind T(1000)=0.005 T(10000)=0.067 T(100000)=0.920 marginal_lower=6.889e-6 marginal_upper=9.478e-6 ratio=1.38
GATE FS-P3.1 chain bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid plan T(1000)=0.003 T(10000)=0.024 T(100000)=0.270 marginal_lower=2.333e-6 marginal_upper=2.733e-6 ratio=1.17
GATE FS-P3.1 grid plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid print T(1000)=0.003 T(10000)=0.003 T(100000)=0.006 marginal_lower=0.000e0 marginal_upper=3.333e-8 base=1.111e-13 (the lower decade added 0.000e0 s, under the resolution of 1.000e-9 s) ratio=300000.00
GATE FS-P3.1 grid print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid bind T(1000)=0.005 T(10000)=0.048 T(100000)=0.537 marginal_lower=4.778e-6 marginal_upper=5.433e-6 ratio=1.14
GATE FS-P3.1 grid bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops plan T(1000)=0.001 T(10000)=0.005 T(100000)=0.075 marginal_lower=4.444e-7 marginal_upper=7.778e-7 ratio=1.75
GATE FS-P3.1 genflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops print T(1000)=0.000 T(10000)=0.000 T(100000)=0.007 marginal_lower=0.000e0 marginal_upper=7.778e-8 base=1.111e-13 (the lower decade added 0.000e0 s, under the resolution of 1.000e-9 s) ratio=700000.00
GATE FS-P3.1 genflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops bind T(1000)=0.022 T(10000)=0.266 T(100000)=2.826 marginal_lower=2.711e-5 marginal_upper=2.844e-5 ratio=1.05
GATE FS-P3.1 genflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops plan T(1000)=0.003 T(10000)=0.027 T(100000)=0.365 marginal_lower=2.667e-6 marginal_upper=3.756e-6 ratio=1.41
GATE FS-P3.1 aliasflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops print T(1000)=0.003 T(10000)=0.029 T(100000)=0.376 marginal_lower=2.889e-6 marginal_upper=3.856e-6 ratio=1.33
GATE FS-P3.1 aliasflops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 aliasflops bind T(1000)=0.005 T(10000)=0.061 T(100000)=0.874 marginal_lower=6.222e-6 marginal_upper=9.033e-6 ratio=1.45
GATE FS-P3.1 aliasflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
GATE FS-P3.1 all worst of 18 PASS
FIGURE FS-P4.6 flops build seconds=1.072
GATE FS-P4.6 flops build <= 8 s PASS
FIGURE FS-P4.6 pipeline build seconds=1.094
GATE FS-P4.6 pipeline build <= 8 s PASS
FIGURE FS-P4.6 chain build seconds=1.056
GATE FS-P4.6 chain build <= 8 s PASS
FIGURE FS-P4.6 grid build seconds=1.052
GATE FS-P4.6 grid build <= 8 s PASS
FIGURE FS-P4.6 genflops build seconds=0.905
GATE FS-P4.6 genflops build <= 8 s PASS
FIGURE FS-P4.6 aliasflops build seconds=1.209
GATE FS-P4.6 aliasflops build <= 8 s PASS
GATE FS-P4.6 all worst of 6 PASS
FIGURE FS-P5.1 flops cold T(1000)=1.037 T(10000)=1.561 T(100000)=8.457 marginal_lower=5.822e-5 marginal_upper=7.662e-5 ratio=1.32
GATE FS-P5.1 flops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 flops warm T(1000)=0.102 T(10000)=0.626 T(100000)=6.931 marginal_lower=5.822e-5 marginal_upper=7.006e-5 ratio=1.20
GATE FS-P5.1 flops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 pipeline cold T(1000)=1.056 T(10000)=1.789 T(100000)=10.870 marginal_lower=8.144e-5 marginal_upper=1.009e-4 ratio=1.24
GATE FS-P5.1 pipeline cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 pipeline warm T(1000)=0.117 T(10000)=0.868 T(100000)=9.547 marginal_lower=8.344e-5 marginal_upper=9.643e-5 ratio=1.16
GATE FS-P5.1 pipeline warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 chain cold T(1000)=1.008 T(10000)=1.653 T(100000)=9.482 marginal_lower=7.167e-5 marginal_upper=8.699e-5 ratio=1.21
GATE FS-P5.1 chain cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 chain warm T(1000)=0.105 T(10000)=0.743 T(100000)=7.959 marginal_lower=7.089e-5 marginal_upper=8.018e-5 ratio=1.13
GATE FS-P5.1 chain warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 grid cold T(1000)=1.090 T(10000)=1.141 T(100000)=2.118 marginal_lower=5.667e-6 marginal_upper=1.086e-5 base=1.902e-5 (the lower decade added 5.100e-2 s, under the resolution of 1.711e-1 s) ratio=0.57
GATE FS-P5.1 grid cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 grid warm T(1000)=0.104 T(10000)=0.173 T(100000)=0.976 marginal_lower=7.667e-6 marginal_upper=8.922e-6 ratio=1.16
GATE FS-P5.1 grid warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 genflops cold T(1000)=0.972 T(10000)=1.241 T(100000)=4.165 marginal_lower=2.989e-5 marginal_upper=3.249e-5 ratio=1.09
GATE FS-P5.1 genflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 genflops warm T(1000)=0.076 T(10000)=0.333 T(100000)=3.180 marginal_lower=2.856e-5 marginal_upper=3.163e-5 ratio=1.11
GATE FS-P5.1 genflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 aliasflops cold T(1000)=1.067 T(10000)=1.697 T(100000)=8.733 marginal_lower=7.000e-5 marginal_upper=7.818e-5 ratio=1.12
GATE FS-P5.1 aliasflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 aliasflops warm T(1000)=0.115 T(10000)=0.676 T(100000)=7.237 marginal_lower=6.233e-5 marginal_upper=7.290e-5 ratio=1.17
GATE FS-P5.1 aliasflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
GATE FS-P5.1 all worst of 12 PASS
FIGURE FS-P5.2 flops10000 cold seconds=1.561
GATE FS-P5.2 flops10000 cold <= 5 s PASS
FIGURE FS-P5.2 pipeline10000 cold seconds=1.789
GATE FS-P5.2 pipeline10000 cold <= 5 s PASS
FIGURE FS-P5.2 chain10000 cold seconds=1.653
GATE FS-P5.2 chain10000 cold <= 5 s PASS
FIGURE FS-P5.2 grid10000 cold seconds=1.141
GATE FS-P5.2 grid10000 cold <= 5 s PASS
FIGURE FS-P5.2 genflops10000 cold seconds=1.241
GATE FS-P5.2 genflops10000 cold <= 5 s PASS
FIGURE FS-P5.2 aliasflops10000 cold seconds=1.697
GATE FS-P5.2 aliasflops10000 cold <= 5 s PASS
GATE FS-P5.2 all worst of 6 PASS
FIGURE FS-P5.3 flops100000 cold seconds=8.457
GATE FS-P5.3 flops100000 cold <= 30 s PASS
FIGURE FS-P5.3 flops100000 warm seconds=6.931
GATE FS-P5.3 flops100000 warm <= 20 s PASS
FIGURE FS-P5.3 pipeline100000 cold seconds=10.870
GATE FS-P5.3 pipeline100000 cold <= 30 s PASS
FIGURE FS-P5.3 pipeline100000 warm seconds=9.547
GATE FS-P5.3 pipeline100000 warm <= 20 s PASS
FIGURE FS-P5.3 chain100000 cold seconds=9.482
GATE FS-P5.3 chain100000 cold <= 30 s PASS
FIGURE FS-P5.3 chain100000 warm seconds=7.959
GATE FS-P5.3 chain100000 warm <= 20 s PASS
FIGURE FS-P5.3 grid100000 cold seconds=2.118
GATE FS-P5.3 grid100000 cold <= 30 s PASS
FIGURE FS-P5.3 grid100000 warm seconds=0.976
GATE FS-P5.3 grid100000 warm <= 20 s PASS
FIGURE FS-P5.3 genflops100000 cold seconds=4.165
GATE FS-P5.3 genflops100000 cold <= 30 s PASS
FIGURE FS-P5.3 genflops100000 warm seconds=3.180
GATE FS-P5.3 genflops100000 warm <= 20 s PASS
FIGURE FS-P5.3 aliasflops100000 cold seconds=8.733
GATE FS-P5.3 aliasflops100000 cold <= 30 s PASS
FIGURE FS-P5.3 aliasflops100000 warm seconds=7.237
GATE FS-P5.3 aliasflops100000 warm <= 20 s PASS
GATE FS-P5.3 all worst of 12 PASS
FIGURE FS-P6.1 flops1000000 cold no flops1000000 in this run
GATE FS-P6.1 flops1000000 cold <= 300 s SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.1 flops1000000 warm no flops1000000 in this run
GATE FS-P6.1 flops1000000 warm <= 200 s SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.1 grid1000000 cold no grid1000000 in this run
GATE FS-P6.1 grid1000000 cold <= 300 s SKIPPED (no grid1000000 in this run)
FIGURE FS-P6.1 grid1000000 warm no grid1000000 in this run
GATE FS-P6.1 grid1000000 warm <= 200 s SKIPPED (no grid1000000 in this run)
GATE FS-P6.1 all worst of 4 SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.2 flops1000000 limit_bytes=13958643712 peak_bytes=2162982912
GATE FS-P6.2 flops1000000 completes within a memory limit of 16 GiB SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.2 grid1000000 limit_bytes=13958643712 peak_bytes=2162982912
GATE FS-P6.2 grid1000000 completes within a memory limit of 16 GiB SKIPPED (no grid1000000 in this run)
GATE FS-P6.2 all worst of 2 SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.3 flops cold no flops1000000 in this run
GATE FS-P6.3 flops cold marginal(100000,1000000) <= 1.5 * marginal(10000,100000) SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.3 flops warm no flops1000000 in this run
GATE FS-P6.3 flops warm marginal(100000,1000000) <= 1.5 * marginal(10000,100000) SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.3 grid cold no grid1000000 in this run
GATE FS-P6.3 grid cold marginal(100000,1000000) <= 1.5 * marginal(10000,100000) SKIPPED (no grid1000000 in this run)
FIGURE FS-P6.3 grid warm no grid1000000 in this run
GATE FS-P6.3 grid warm marginal(100000,1000000) <= 1.5 * marginal(10000,100000) SKIPPED (no grid1000000 in this run)
GATE FS-P6.3 all worst of 4 SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.4 flops1000000 no flops1000000 in this run
GATE FS-P6.4 flops1000000 probe = 10 after 10 cycles SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.4 grid1000000 no grid1000000 in this run
GATE FS-P6.4 grid1000000 probe = 10 after 10 cycles SKIPPED (no grid1000000 in this run)
GATE FS-P6.4 all worst of 2 SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.5 flops1000000 no flops1000000 in this run
GATE FS-P6.5 flops1000000 resident bytes per element <= 7168 SKIPPED (no flops1000000 in this run)
FIGURE FS-P6.5 grid1000000 no grid1000000 in this run
GATE FS-P6.5 grid1000000 resident bytes per element <= 7168 SKIPPED (no grid1000000 in this run)
GATE FS-P6.5 all worst of 2 SKIPPED (no flops1000000 in this run)
FIGURE FS-NN.3 aliasflops aliasflops=5.737e-5 flops=5.748e-5
GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops PASS
GATE FS-NN.3 all worst of 1 PASS
END 10:18:08 exit=0
```

### rerun-million

```
START compilemillion 10:19:04 load 2.33
COMPILE flops10000 n=10000 cold_s=2.493 warm_s=0.622 load_s=0.282 check_s=0.095 elaborate_s=0.110 plan_s=0.025 print_s=0.028 build_s=1.874 library_s=0.023 bind_s=0.056 source_bytes=31077 table_bytes=1466920 peak_kb=134828 resident_kb=123068 probe=10
COMPILE flops100000 n=100000 cold_s=10.138 warm_s=8.260 load_s=3.026 check_s=1.371 elaborate_s=1.618 plan_s=0.390 print_s=0.427 build_s=2.303 library_s=0.201 bind_s=0.803 source_bytes=31092 table_bytes=14848184 peak_kb=1136128 resident_kb=692532 probe=10
COMPILE flops1000000 n=1000000 cold_s=93.896 warm_s=85.618 load_s=31.476 check_s=14.779 elaborate_s=17.259 plan_s=4.654 print_s=4.786 build_s=8.678 library_s=2.310 bind_s=9.953 source_bytes=31107 table_bytes=150460700 peak_kb=9991404 resident_kb=6688500 probe=10
COMPILE grid1000 n=1000 cold_s=1.981 warm_s=0.101 load_s=0.053 check_s=0.010 elaborate_s=0.011 plan_s=0.002 print_s=0.003 build_s=1.889 library_s=0.008 bind_s=0.005 source_bytes=32953 table_bytes=146964 peak_kb=47780 resident_kb=37712 probe=10
COMPILE grid10000 n=10000 cold_s=2.072 warm_s=0.166 load_s=0.054 check_s=0.010 elaborate_s=0.026 plan_s=0.024 print_s=0.003 build_s=1.896 library_s=0.009 bind_s=0.049 source_bytes=32966 table_bytes=769088 peak_kb=72160 resident_kb=63200 probe=10
COMPILE grid100000 n=100000 cold_s=3.184 warm_s=0.973 load_s=0.055 check_s=0.011 elaborate_s=0.178 plan_s=0.290 print_s=0.006 build_s=2.086 library_s=0.017 bind_s=0.543 source_bytes=32979 table_bytes=6990340 peak_kb=468076 resident_kb=432940 probe=10
COMPILE grid1000000 n=1000000 cold_s=14.929 warm_s=10.189 load_s=0.070 check_s=0.019 elaborate_s=1.589 plan_s=2.938 print_s=0.030 build_s=4.049 library_s=0.100 bind_s=6.134 source_bytes=32992 table_bytes=69202840 peak_kb=4554456 resident_kb=4127708 probe=10
FIGURE FS-P2.1 flops load T(1000)=0.053 T(10000)=0.282 T(100000)=3.026 marginal_lower=2.544e-5 marginal_upper=3.049e-5 ratio=1.20
GATE FS-P2.1 flops load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops check T(1000)=0.010 T(10000)=0.095 T(100000)=1.371 marginal_lower=9.444e-6 marginal_upper=1.418e-5 ratio=1.50
GATE FS-P2.1 flops check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 flops elaborate T(1000)=0.011 T(10000)=0.110 T(100000)=1.618 marginal_lower=1.100e-5 marginal_upper=1.676e-5 ratio=1.52
GATE FS-P2.1 flops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 pipeline load no pipeline1000 in this run
GATE FS-P2.1 pipeline load marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P2.1 pipeline check no pipeline1000 in this run
GATE FS-P2.1 pipeline check marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P2.1 pipeline elaborate no pipeline1000 in this run
GATE FS-P2.1 pipeline elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P2.1 chain load no chain1000 in this run
GATE FS-P2.1 chain load marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P2.1 chain check no chain1000 in this run
GATE FS-P2.1 chain check marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P2.1 chain elaborate no chain1000 in this run
GATE FS-P2.1 chain elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P2.1 grid load T(1000)=0.053 T(10000)=0.054 T(100000)=0.055 marginal_lower=1.111e-7 marginal_upper=1.111e-8 ratio=0.10
GATE FS-P2.1 grid load marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid check T(1000)=0.010 T(10000)=0.010 T(100000)=0.011 marginal_lower=0.000e0 marginal_upper=1.111e-8 base=1.111e-13 (the lower decade added 0.000e0 s, under the resolution of 1.000e-9 s) ratio=100000.00
GATE FS-P2.1 grid check marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 grid elaborate T(1000)=0.011 T(10000)=0.026 T(100000)=0.178 marginal_lower=1.667e-6 marginal_upper=1.689e-6 ratio=1.01
GATE FS-P2.1 grid elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P2.1 genflops load no genflops1000 in this run
GATE FS-P2.1 genflops load marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P2.1 genflops check no genflops1000 in this run
GATE FS-P2.1 genflops check marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P2.1 genflops elaborate no genflops1000 in this run
GATE FS-P2.1 genflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P2.1 aliasflops load no aliasflops1000 in this run
GATE FS-P2.1 aliasflops load marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
FIGURE FS-P2.1 aliasflops check no aliasflops1000 in this run
GATE FS-P2.1 aliasflops check marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
FIGURE FS-P2.1 aliasflops elaborate no aliasflops1000 in this run
GATE FS-P2.1 aliasflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
GATE FS-P2.1 all worst of 18 SKIPPED (no pipeline1000 in this run)
FIGURE FS-P3.1 flops plan T(1000)=0.003 T(10000)=0.025 T(100000)=0.390 marginal_lower=2.444e-6 marginal_upper=4.056e-6 ratio=1.66
GATE FS-P3.1 flops plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops print T(1000)=0.003 T(10000)=0.028 T(100000)=0.427 marginal_lower=2.778e-6 marginal_upper=4.433e-6 ratio=1.60
GATE FS-P3.1 flops print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 flops bind T(1000)=0.005 T(10000)=0.056 T(100000)=0.803 marginal_lower=5.667e-6 marginal_upper=8.300e-6 ratio=1.46
GATE FS-P3.1 flops bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 pipeline plan no pipeline1000 in this run
GATE FS-P3.1 pipeline plan marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P3.1 pipeline print no pipeline1000 in this run
GATE FS-P3.1 pipeline print marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P3.1 pipeline bind no pipeline1000 in this run
GATE FS-P3.1 pipeline bind marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P3.1 chain plan no chain1000 in this run
GATE FS-P3.1 chain plan marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P3.1 chain print no chain1000 in this run
GATE FS-P3.1 chain print marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P3.1 chain bind no chain1000 in this run
GATE FS-P3.1 chain bind marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P3.1 grid plan T(1000)=0.002 T(10000)=0.024 T(100000)=0.290 marginal_lower=2.444e-6 marginal_upper=2.956e-6 ratio=1.21
GATE FS-P3.1 grid plan marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid print T(1000)=0.003 T(10000)=0.003 T(100000)=0.006 marginal_lower=0.000e0 marginal_upper=3.333e-8 base=1.111e-13 (the lower decade added 0.000e0 s, under the resolution of 1.000e-9 s) ratio=300000.00
GATE FS-P3.1 grid print marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 grid bind T(1000)=0.005 T(10000)=0.049 T(100000)=0.543 marginal_lower=4.889e-6 marginal_upper=5.489e-6 ratio=1.12
GATE FS-P3.1 grid bind marginal(10000,100000) <= 2 * marginal(1000,10000) PASS
FIGURE FS-P3.1 genflops plan no genflops1000 in this run
GATE FS-P3.1 genflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P3.1 genflops print no genflops1000 in this run
GATE FS-P3.1 genflops print marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P3.1 genflops bind no genflops1000 in this run
GATE FS-P3.1 genflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P3.1 aliasflops plan no aliasflops1000 in this run
GATE FS-P3.1 aliasflops plan marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
FIGURE FS-P3.1 aliasflops print no aliasflops1000 in this run
GATE FS-P3.1 aliasflops print marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
FIGURE FS-P3.1 aliasflops bind no aliasflops1000 in this run
GATE FS-P3.1 aliasflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
GATE FS-P3.1 all worst of 18 SKIPPED (no pipeline1000 in this run)
FIGURE FS-P4.6 flops build seconds=2.303
GATE FS-P4.6 flops build <= 8 s PASS
FIGURE FS-P4.6 pipeline build no pipeline100000 in this run
GATE FS-P4.6 pipeline build <= 8 s SKIPPED (no pipeline100000 in this run)
FIGURE FS-P4.6 chain build no chain100000 in this run
GATE FS-P4.6 chain build <= 8 s SKIPPED (no chain100000 in this run)
FIGURE FS-P4.6 grid build seconds=2.086
GATE FS-P4.6 grid build <= 8 s PASS
FIGURE FS-P4.6 genflops build no genflops100000 in this run
GATE FS-P4.6 genflops build <= 8 s SKIPPED (no genflops100000 in this run)
FIGURE FS-P4.6 aliasflops build no aliasflops100000 in this run
GATE FS-P4.6 aliasflops build <= 8 s SKIPPED (no aliasflops100000 in this run)
GATE FS-P4.6 all worst of 6 SKIPPED (no pipeline100000 in this run)
FIGURE FS-P5.1 flops cold T(1000)=1.928 T(10000)=2.493 T(100000)=10.138 marginal_lower=6.278e-5 marginal_upper=8.494e-5 ratio=1.35
GATE FS-P5.1 flops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 flops warm T(1000)=0.095 T(10000)=0.622 T(100000)=8.260 marginal_lower=5.856e-5 marginal_upper=8.487e-5 ratio=1.45
GATE FS-P5.1 flops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 pipeline cold no pipeline1000 in this run
GATE FS-P5.1 pipeline cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P5.1 pipeline warm no pipeline1000 in this run
GATE FS-P5.1 pipeline warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no pipeline1000 in this run)
FIGURE FS-P5.1 chain cold no chain1000 in this run
GATE FS-P5.1 chain cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P5.1 chain warm no chain1000 in this run
GATE FS-P5.1 chain warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no chain1000 in this run)
FIGURE FS-P5.1 grid cold T(1000)=1.981 T(10000)=2.072 T(100000)=3.184 marginal_lower=1.011e-5 marginal_upper=1.236e-5 base=3.453e-5 (the lower decade added 9.100e-2 s, under the resolution of 3.108e-1 s) ratio=0.36
GATE FS-P5.1 grid cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 grid warm T(1000)=0.101 T(10000)=0.166 T(100000)=0.973 marginal_lower=7.222e-6 marginal_upper=8.967e-6 ratio=1.24
GATE FS-P5.1 grid warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS
FIGURE FS-P5.1 genflops cold no genflops1000 in this run
GATE FS-P5.1 genflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P5.1 genflops warm no genflops1000 in this run
GATE FS-P5.1 genflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no genflops1000 in this run)
FIGURE FS-P5.1 aliasflops cold no aliasflops1000 in this run
GATE FS-P5.1 aliasflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
FIGURE FS-P5.1 aliasflops warm no aliasflops1000 in this run
GATE FS-P5.1 aliasflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) SKIPPED (no aliasflops1000 in this run)
GATE FS-P5.1 all worst of 12 SKIPPED (no pipeline1000 in this run)
FIGURE FS-P5.2 flops10000 cold seconds=2.493
GATE FS-P5.2 flops10000 cold <= 5 s PASS
FIGURE FS-P5.2 pipeline10000 cold no pipeline10000 in this run
GATE FS-P5.2 pipeline10000 cold <= 5 s SKIPPED (no pipeline10000 in this run)
FIGURE FS-P5.2 chain10000 cold no chain10000 in this run
GATE FS-P5.2 chain10000 cold <= 5 s SKIPPED (no chain10000 in this run)
FIGURE FS-P5.2 grid10000 cold seconds=2.072
GATE FS-P5.2 grid10000 cold <= 5 s PASS
FIGURE FS-P5.2 genflops10000 cold no genflops10000 in this run
GATE FS-P5.2 genflops10000 cold <= 5 s SKIPPED (no genflops10000 in this run)
FIGURE FS-P5.2 aliasflops10000 cold no aliasflops10000 in this run
GATE FS-P5.2 aliasflops10000 cold <= 5 s SKIPPED (no aliasflops10000 in this run)
GATE FS-P5.2 all worst of 6 SKIPPED (no pipeline10000 in this run)
FIGURE FS-P5.3 flops100000 cold seconds=10.138
GATE FS-P5.3 flops100000 cold <= 30 s PASS
FIGURE FS-P5.3 flops100000 warm seconds=8.260
GATE FS-P5.3 flops100000 warm <= 20 s PASS
FIGURE FS-P5.3 pipeline100000 cold no pipeline100000 in this run
GATE FS-P5.3 pipeline100000 cold <= 30 s SKIPPED (no pipeline100000 in this run)
FIGURE FS-P5.3 pipeline100000 warm no pipeline100000 in this run
GATE FS-P5.3 pipeline100000 warm <= 20 s SKIPPED (no pipeline100000 in this run)
FIGURE FS-P5.3 chain100000 cold no chain100000 in this run
GATE FS-P5.3 chain100000 cold <= 30 s SKIPPED (no chain100000 in this run)
FIGURE FS-P5.3 chain100000 warm no chain100000 in this run
GATE FS-P5.3 chain100000 warm <= 20 s SKIPPED (no chain100000 in this run)
FIGURE FS-P5.3 grid100000 cold seconds=3.184
GATE FS-P5.3 grid100000 cold <= 30 s PASS
FIGURE FS-P5.3 grid100000 warm seconds=0.973
GATE FS-P5.3 grid100000 warm <= 20 s PASS
FIGURE FS-P5.3 genflops100000 cold no genflops100000 in this run
GATE FS-P5.3 genflops100000 cold <= 30 s SKIPPED (no genflops100000 in this run)
FIGURE FS-P5.3 genflops100000 warm no genflops100000 in this run
GATE FS-P5.3 genflops100000 warm <= 20 s SKIPPED (no genflops100000 in this run)
FIGURE FS-P5.3 aliasflops100000 cold no aliasflops100000 in this run
GATE FS-P5.3 aliasflops100000 cold <= 30 s SKIPPED (no aliasflops100000 in this run)
FIGURE FS-P5.3 aliasflops100000 warm no aliasflops100000 in this run
GATE FS-P5.3 aliasflops100000 warm <= 20 s SKIPPED (no aliasflops100000 in this run)
GATE FS-P5.3 all worst of 12 SKIPPED (no pipeline100000 in this run)
FIGURE FS-P6.1 flops1000000 cold seconds=93.896
GATE FS-P6.1 flops1000000 cold <= 300 s PASS
FIGURE FS-P6.1 flops1000000 warm seconds=85.618
GATE FS-P6.1 flops1000000 warm <= 200 s PASS
FIGURE FS-P6.1 grid1000000 cold seconds=14.929
GATE FS-P6.1 grid1000000 cold <= 300 s PASS
FIGURE FS-P6.1 grid1000000 warm seconds=10.189
GATE FS-P6.1 grid1000000 warm <= 200 s PASS
GATE FS-P6.1 all worst of 4 PASS
FIGURE FS-P6.2 flops1000000 limit_bytes=13958643712 peak_bytes=10582450176
GATE FS-P6.2 flops1000000 completes within a memory limit of 16 GiB PASS
FIGURE FS-P6.2 grid1000000 limit_bytes=13958643712 peak_bytes=10582450176
GATE FS-P6.2 grid1000000 completes within a memory limit of 16 GiB PASS
GATE FS-P6.2 all worst of 2 PASS
FIGURE FS-P6.3 flops cold T(10000)=2.493 T(100000)=10.138 T(1000000)=93.896 marginal_lower=8.494e-5 marginal_upper=9.306e-5 ratio=1.10
GATE FS-P6.3 flops cold marginal(100000,1000000) <= 1.5 * marginal(10000,100000) PASS
FIGURE FS-P6.3 flops warm T(10000)=0.622 T(100000)=8.260 T(1000000)=85.618 marginal_lower=8.487e-5 marginal_upper=8.595e-5 ratio=1.01
GATE FS-P6.3 flops warm marginal(100000,1000000) <= 1.5 * marginal(10000,100000) PASS
FIGURE FS-P6.3 grid cold T(10000)=2.072 T(100000)=3.184 T(1000000)=14.929 marginal_lower=1.236e-5 marginal_upper=1.305e-5 ratio=1.06
GATE FS-P6.3 grid cold marginal(100000,1000000) <= 1.5 * marginal(10000,100000) PASS
FIGURE FS-P6.3 grid warm T(10000)=0.166 T(100000)=0.973 T(1000000)=10.189 marginal_lower=8.967e-6 marginal_upper=1.024e-5 ratio=1.14
GATE FS-P6.3 grid warm marginal(100000,1000000) <= 1.5 * marginal(10000,100000) PASS
GATE FS-P6.3 all worst of 4 PASS
FIGURE FS-P6.4 flops1000000 probe=10
GATE FS-P6.4 flops1000000 probe = 10 after 10 cycles PASS
FIGURE FS-P6.4 grid1000000 probe=10
GATE FS-P6.4 grid1000000 probe = 10 after 10 cycles PASS
GATE FS-P6.4 all worst of 2 PASS
FIGURE FS-P6.5 flops1000000 bytes_per_element=6849
GATE FS-P6.5 flops1000000 resident bytes per element <= 7168 PASS
FIGURE FS-P6.5 grid1000000 bytes_per_element=4227
GATE FS-P6.5 grid1000000 resident bytes per element <= 7168 PASS
GATE FS-P6.5 all worst of 2 PASS
FIGURE FS-NN.3 aliasflops no aliasflops10000 in this run
GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops SKIPPED (no aliasflops10000 in this run)
GATE FS-NN.3 all worst of 1 SKIPPED (no aliasflops10000 in this run)
END 10:23:12 exit=0
```

## Descoped 2026-12-11 (spec A19)

User, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build". `Run benchheavy` (100 000-element bench cases) and `Run compilemillion` (1 000 000-element FS-P6 cases) are no longer gated. Every figure above measured at 100 000 and 1 000 000 stays as measured evidence, not as a gate; the criteria are held at 10 000 (C31, C33) and, for the compile, 100 000 (C32, C34). Redoing the measurements is the roadmap row `front-end-memory`.
