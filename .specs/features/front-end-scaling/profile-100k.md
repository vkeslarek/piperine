# Front End Scaling: the profile of the whole open at 100 000 (T29)

Taken 2026-12-10 on `feature/front-end-scaling` at `19466bcf1` (Phase 4 closed), the release bench binaries of that tree.

**The run.** `Run compileheavy` (`COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1`, the six series at 1 000, 10 000 and
100 000, cold then warm), the bench pinned with `taskset -c 2`, alone on that core, 18:28:39 to 18:31:28, load 1.2 at
the start and 2.1 at the end, 20 GB of memory available. The target fails under the gate flag: three `FS-P3.1 bind`
lines and the two `FS-P5.1 genflops` lines print `FAIL`; every other gate of FS-P2.1, FS-P4.6, FS-P5.2, FS-P5.3 and
FS-NN.3 prints `PASS`.

**The profile.** `perf` is refused on this machine (`perf_event_paranoid = 3`); the method is T12's (gdb stack
sampling, `SIGUSR1` every 0.1 s, the stack of the thread that runs `the_compile_bench_case`). Each 100 000 case was run
once under the sampler (`COMPILE_BENCH_CASE=<case>`, cold then warm, cores 2 and 3), each 10 000 case four times so
its profile holds 38 to 54 samples. A share is the part of a case's samples whose stack holds the function
(inclusive) or whose innermost frame of this workspace is the function (first frame). The seconds under the sampler
are slower than the run's and are not used; the shares are what this profile decides on. `Rustc::build` (the wait on
`rustc`, 2.1 s to 2.8 s at every size) is no site: the build is flat in the size (FS-P4.6).

## Stage times (s) at 100 000, the run of record

| Case | cold | warm | load | check | elaborate | plan | print | build | library | bind |
| ---- | ---- | ---- | ---- | ----- | --------- | ---- | ----- | ----- | ------- | ---- |
| flops100000 | 9.698 | 7.575 | 3.046 | 1.293 | 1.379 | 0.356 | 0.401 | 2.307 | 0.201 | 0.715 |
| pipeline100000 | 14.680 | 11.461 | 4.258 | 1.715 | 1.991 | 0.850 | 0.408 | 2.817 | 0.244 | 2.396 |
| chain100000 | 12.703 | 9.791 | 3.736 | 1.452 | 1.722 | 0.527 | 0.429 | 2.513 | 0.229 | 2.096 |
| grid100000 | 3.532 | 1.109 | 0.063 | 0.013 | 0.196 | 0.290 | 0.006 | 2.313 | 0.019 | 0.632 |
| genflops100000 | 20.540 | 18.076 | 0.033 | 0.002 | 0.341 | 0.080 | 0.008 | 2.082 | 0.006 | 17.989 |
| aliasflops100000 | 10.653 | 8.429 | 3.257 | 1.440 | 1.557 | 0.410 | 0.381 | 2.609 | 0.220 | 0.779 |

Every stage of the front end, the plan and the print is linear (`FS-P2.1` ratios 0.89 to 1.22, `FS-P3.1` plan and print
1.16 to 1.48). The bind is not: `genflops` 0.027 s, 0.444 s, 17.989 s (ratio 4.21), `pipeline` 0.107 s to 2.396 s
(2.31), `chain` 0.086 s to 2.096 s (2.54).

## The `GATE` lines that do not pass

```text
FIGURE FS-P3.1 pipeline bind T(1000)=0.008 T(10000)=0.107 T(100000)=2.396 marginal_lower=1.100e-5 marginal_upper=2.543e-5 ratio=2.31
GATE FS-P3.1 pipeline bind marginal(10000,100000) <= 2 * marginal(1000,10000) FAIL
FIGURE FS-P3.1 chain bind T(1000)=0.007 T(10000)=0.086 T(100000)=2.096 marginal_lower=8.778e-6 marginal_upper=2.233e-5 ratio=2.54
GATE FS-P3.1 chain bind marginal(10000,100000) <= 2 * marginal(1000,10000) FAIL
FIGURE FS-P3.1 genflops bind T(1000)=0.027 T(10000)=0.444 T(100000)=17.989 marginal_lower=4.633e-5 marginal_upper=1.949e-4 ratio=4.21
GATE FS-P3.1 genflops bind marginal(10000,100000) <= 2 * marginal(1000,10000) FAIL
GATE FS-P3.1 all worst of 18 FAIL
FIGURE FS-P5.1 genflops cold T(1000)=2.146 T(10000)=2.611 T(100000)=20.540 marginal_lower=5.167e-5 marginal_upper=1.992e-4 ratio=3.86
GATE FS-P5.1 genflops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) FAIL
FIGURE FS-P5.1 genflops warm T(1000)=0.084 T(10000)=0.510 T(100000)=18.076 marginal_lower=4.733e-5 marginal_upper=1.952e-4 ratio=4.12
GATE FS-P5.1 genflops warm marginal(10000,100000) <= 1.5 * marginal(1000,10000) FAIL
GATE FS-P5.1 all worst of 12 FAIL
```

The summaries that pass: `GATE FS-P2.1 all worst of 18 PASS`, `GATE FS-P4.6 all worst of 6 PASS`, `GATE FS-P5.2 all
worst of 6 PASS`, `GATE FS-P5.3 all worst of 12 PASS` (`genflops100000 warm` at 18.076 s of its 20 s), `GATE FS-NN.3
all worst of 1 PASS`. Every line of the run is in `gains.md` (§ The open at 100 000, before Phase 5's sites).

## The sites: every function over 3 % of a 100 000 case whose share grew from the 10 000 profile

| # | Function | 10 000 (inclusive) | 100 000 (inclusive) | The scan | Status |
| - | -------- | ------------------ | ------------------- | -------- | ------ |
| 1 | `DigitalPlan::find_writers` (`piperine-digital-solver/src/plan.rs`), first frames `NetWriter::eq` (44.5 %), `WriterEntry::collides` (17.2 %), `WriterEntry::clash` (9.3 %) | 18 % genflops | 76 % genflops | the writers of one net are a list: each writer is searched among the writers before it (`list.iter().any(..)`, the dedup) and compared with every writer after it (the P1 clash check). The `genflops` array signal has 100 000 element writers: 5 * 10^9 comparisons, twice | closed by T31 |
| 2 | `FusedPlacement::definitions` (`piperine-plan/src/placement.rs`), first frames `InstanceId::eq` and `Iterator::position` | 0 % pipeline, 0 % chain | 11 % pipeline, 13 % chain | each definition of a fused domain looks its member up by `members().iter().position(..)`: 100 000 definitions over 100 000 members | closed by T31 |

Over 3 % and not grown, not named: `ModuleTyping::check_handle_uses` (first frame 3 % to 4.6 % at 100 000, 2 % to 4 %
at 10 000: the check stage is linear, ratio 1.15 to 1.22); `Design::file_data` under `SourceFile::owning_crate` (3.2 %
flops100000, 2 % at 10 000: an index into the file arena, no scan; five samples). Nothing in `piperine-language` is
named: T30 closes on a marking commit. **Closed by T30**: nothing in `piperine-language` is named; T30 changes no
code.

## The fused run after the tables (the open item of T28)

T28 left the fused series slower than at T23 (`6acb94984`, the tree before the tables). Measured again here, one
process of each binary alternated, pinned to core 2 alone (`DIGITAL_BENCH=flops1000,pipeline10000`, 18:24, load 1.8 to
1.9), ns/cycle, two rounds:

| Case | T23 | T28 (`19466bcf1`) |
| ---- | --- | ----------------- |
| flops1000@full | 19 382 / 21 478 | 26 819 / 26 982 |
| flops1000@tracked | 19 580 / 22 537 | 26 956 / 24 722 |
| flops10000 | 183 177 / 205 868 | 240 108 / 252 276 |
| pipeline10000 | 278 272 / 275 272 | 283 936 / 295 427 |

Profiled with `DIGITAL_BENCH_CYCLES=40000` on `flops10000` (291 and 260 samples), the two profiles hold the same
functions in the same shares within the sampling error; the generated source of the unit is the same code but for the
rows' place (a `static` then, the table file now). The cause is in the machine code of the unit's `react`, read from
the two `libdesign.so` of `flops10000`: at T23 `FusedGuard::run` (the `catch_unwind` around each member reaction) is
inlined into the loop over the reaction rows, the loop calling the kernel `t3_reaction0_` directly; at T28 the inliner
keeps `FusedGuard::run::<pass_::{closure#1}>` out of line (a symbol of its own), so each triggered member costs one more
call, with its frame and its `Result` returned through memory. The loops over the rows, the event heads and the
triggers compile to the same instructions in the two libraries (the rows indexed with no bound check, T27's fix). The
likely reason the inliner's choice moved: `pass_` grew, holding the cold `OnceLock` initialisation of `rows_()` and
`places_()`. T31 takes the choice from the inliner and measures the run before and after.

| # | Site | Status |
| - | ---- | ------ |
| 3 | `FusedGuard::run` (`piperine-transpile/src/runtime/fused.rs`) left out of line in a unit's `pass_` since T27: one call more per triggered member | closed by T31 (residual: `flops10000` about 7 % over T23 at the steady state, owner T40) |

**Closed by T31.** Sites 1 and 2 are tables (`NetWriters` and its window sweep, `MemberOrdinals`): the bind of
`genflops100000` takes 3.141 s where it took 17.625 s, `pipeline100000` 1.153 s (2.317 s), `chain100000` 0.927 s
(2.151 s); every `GATE FS-P3.1 bind` and `FS-P5.1` line of the three series prints `PASS` (`gains.md` § T31). Site 3:
`FusedGuard::run` is `#[inline(always)]` and the libraries of `flops1000` and `flops10000` hold no out-of-line guard.
The fused run, three rounds alternated on core 2 (medians, ns/cycle): `flops1000` 22 769 (T23), 27 109 (T28), 23 022
(T31); `flops10000` 209 206, 248 189, 225 969; `pipeline10000` 281 087, 292 723, 279 288. What is left: `flops10000`
at 1 000 cycles 196 130 (T23) against 211 573 (T31), about 7 % at the steady state, with the unit's code the same
(the guard inlined, the loops the same instructions) and the rows on the heap where they were `static`; no other
function of the run grew in the profile. Owner: T40 (the costs the feature leaves), which measures it again and, if it
holds, T41 writes its row.
