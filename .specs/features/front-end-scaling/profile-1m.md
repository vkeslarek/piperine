# Front End Scaling: the profile of an open at 1 000 000 (T36)

Taken 2026-12-10, 21:26 to 21:41, on `feature/front-end-scaling` at `b65a70218` (T33 to T35 in), the release bench
binaries of that tree, load 1.2 to 2.1, 20 GB of memory available, nothing else running.

**The runs.** One case per process (`COMPILE_BENCH_CASE=<case>`, the child `the_compile_bench` starts for each case,
cold then warm), pinned to core 2, under `timeout 900` (the bound `COMPILE_BENCH_BUDGET_S=900` gives the parent), in a
scope of its own (`systemd-run --user --scope -p MemoryMax=5G -p MemorySwapMax=0`), the group's `memory.current` and
`memory.peak` read every second. Each case ran three times: unprofiled in the 5 GiB scope (the figures of record),
profiled in the 5 GiB scope (the shares, and the stage a killed case reached), and unprofiled in a 14 GiB scope (the
figures of a case the 5 GiB scope kills). `compile_bench_heap` (`COMPILE_BENCH_MEMORY`) gave the live and peak bytes of
each stage at 1 000 000 (16 GiB scope), with `rustc`'s peak beside it.

**The profile.** T12's method (gdb stack sampling), attached to the running case instead of starting it, so that gdb's
own memory stays outside the 5 GiB scope: gdb attaches (the case stops for about 8 s while gdb reads the symbols of an
indexed copy of the binary), then `SIGUSR1` every 0.2 s prints the stacks. The 8 s fall in the elaborate stage, so the
profiled runs' stage seconds are not used and the shares below leave out the elaborate stage. `grid` was also profiled
at 100 000 the same way (four runs, 77 samples outside the elaborate stage) for the comparison.

## Stage times (s) and memory at 1 000 000

| Case | Scope | Ends | cold | warm | load | check | elaborate | plan | print | build | library | bind | Group peak (bytes) | Process peak (KiB) | Resident at the end (KiB) |
| ---- | ----- | ---- | ---- | ---- | ---- | ----- | --------- | ---- | ----- | ----- | ------- | ---- | ------------------ | ------------------ | ------------------------- |
| grid1000000 | 5 GiB | completes, probe 10 | 15.716 | 10.213 | 0.073 | 0.020 | 1.661 | 3.053 | 0.022 | 4.492 | 0.104 | 6.291 | 4 755 939 328 | 4 460 728 | 4 127 564 |
| flops1000000 | 5 GiB | killed for memory at 16 s, in the load (the parse: 100 % of the profiled run's 55 samples) | - | - | - | - | - | - | - | - | - | - | 5 286 821 888 | - | - |
| flops1000000 | 14 GiB | completes, probe 10 | 86.086 | 81.988 | 29.269 | 13.609 | 15.878 | 4.425 | 4.299 | 6.911 | 2.253 | 9.441 | 10 512 637 952 | 9 953 252 | 6 692 488 |
| genflops1000000 | 5 GiB | killed for memory at 21 s, in the bind (83 % of the profiled run's 108 samples under `Session::bind`) | - | - | - | - | - | - | - | - | - | - | 5 348 577 280 | - | - |
| genflops1000000 | 14 GiB | completes, probe 10 | 35.261 | 32.940 | 0.031 | 0.002 | 3.358 | 0.864 | 0.216 | 1.839 | 0.006 | 28.945 | 13 619 490 816 | 13 266 736 | 10 898 012 |

Every stage grows 9.6 to 13 times for 10 times the elements from 100 000 (`gains.md`, T35, and § The gates at 100 000):
`flops` load 3.05 to 29.3 s, check 1.29 to 13.6, elaborate 1.38 to 15.9, plan 0.36 to 4.4, bind 0.72 to 9.4;
`genflops` bind 2.8 to 28.9; `grid` plan 0.26 to 3.05, bind 0.54 to 6.29. The seconds fit FS-P6.1 (cold 300 s, warm
200 s) wherever a case completes; the time is not what fails at 1 000 000.

### The heap of each stage at 1 000 000 (`compile_bench_heap`, bytes per element)

| Case | load live / peak | check peak | elaborate peak | `Ir` alone | plan live | build live | bind live / peak | open live / peak | `rustc` peak (KiB) |
| ---- | ---------------- | ---------- | -------------- | ---------- | --------- | ---------- | ---------------- | ---------------- | ------------------ |
| flops1000000 | 5 625 / 6 343 | 7 008 | 8 382 | 969 | 2 531 | 3 043 | 4 819 / 5 416 | 3 441 / 8 387 | 3 058 044 |
| grid1000000 | 17 / 17 | 19 | 688 | 552 | 1 519 | 2 035 | 3 850 / 4 466 | 3 064 / 3 506 | 1 631 476 |
| genflops1000000 | 7 / 8 | 8 | 2 097 | 715 | 1 459 | 1 831 | 9 179 / 9 688 | 8 641 / 8 948 | 225 320 |

What is over 5 GiB, by case:

- `flops`: the front end. The load's peak (6.3 GB: the parser's tree beside its copy and the POM, `memory.md` M1 as
  T34 left it), the check's (7.0 GB) and the elaboration's (8.4 GB: the `Design` and the `Ir` together) are each over
  the scope on their own; so is the build (3.0 GB live in the host while `rustc` peaks at 3.06 GB on the 150 MB table,
  20 bytes per table byte). What the front end keeps is `memory.md` M4 (the syntax tree the POM keeps, the POM's
  arenas and index: 5.6 kB per element at 1 000 000).
- `genflops`: the bind (9.2 kB per element live: the unfused circuit of 1 000 000 flops, each a device of its own with
  its validated shape and the digital plan's readings): `memory.md` M5, the array of carriers that fusion leaves out
  (`GAPS.md` V20, owner `fusion-widening`).
- `grid`: fits (the group's peak 4.43 GiB, at the bind), but what it keeps is over FS-P6.5: 3 064 bytes per element of
  heap and 4 227 bytes per element resident (4 127 564 KiB, as FS-P6.5 counts it) (glibc keeps what the stages freed; the library's code and table are
  mapped). The bind's 1.8 kB per element (the fused circuit, `memory.md` M5) is the largest part.

## The sites: every function over 3 % of a 1 000 000 case whose share grew from the 100 000 profile

`grid` is the one case whose open completes in the scope, so it is the one compared (outside the elaborate stage, 126
samples at 1 000 000 and 77 at 100 000, inclusive shares). Every share that grew did so because the wait on `rustc`
(`Rustc::build`, 55 % to 15 %: 2.1 s to 4.5 s, the build is near flat in the size, FS-P4.6) took less of the open; the
stage seconds of each function's stage grew 10 to 12 times for 10 times the elements.

| # | Function | 100 000 (inclusive) | 1 000 000 (inclusive) | Its stage, 100 000 to 1 000 000 (s) | Status |
| - | -------- | ------------------- | --------------------- | ----------------------------------- | ------ |
| 1 | `PlanNetlist::circuit` with `CircuitBuilder::build`, `Bind::run`, `Bind::finish` | 22 % | 38 % | bind 0.54 to 6.29 (11.6 times) | linear: no site; closed by T37 (marked) |
| 2 | `Transpiler::new` with `FusedUnits::of` | 13 % | 26 % | plan 0.26 to 3.05 (11.7 times) | linear: no site; closed by T37 (marked) |
| 3 | `FusionPlan::leaving` with `FusedDomainPlan::of` | 10 % | 15 % | plan, as above | linear: no site; closed by T37 (marked) |
| 4 | `DigitalPlan::bind_fused` with `NameRanks::of` (a sort of the names, n log n) | 5 % | 9 % | bind, as above | linear: no site; closed by T37 (marked) |
| 5 | `Bind::instance` | 2 % | 7 % | bind, as above | linear: no site; closed by T37 (marked) |
| 6 | `Session::run` (the ten cycles of the probe) | 0 % | 6 % | not a stage of the open | not the open: no site; closed by T37 (marked) |

`flops` and `genflops` are killed in the scope, so their profiles end at the kill: `flops` in the parse (first frames
the parser's closures 60 %, an `eq` of the lexer's types 14.5 %, a `clone` of them 10.9 %), `genflops`
in the bind (`DeviceHandle::create` 38 %, `Validator::check` 25 %, `ShapeView::of` 24 %: one device per flop, each
shape validated, the unfused path V20 owns). Their stage seconds at 1 000 000 (the 14 GiB runs) are linear (9.6 to
13 times), so neither names a time site.

**What T37 closes.** No function is a time site at 1 000 000: T37 is closed by a commit that marks it and says so.
What fails at 1 000 000 is memory, and it is the holders `memory.md` names for the user (M4, M5, and `rustc`'s peak
on the table), each beyond T37's three sites and owned below.

## What fails at 1 000 000, and who owns it

| Criterion | Case | Measured | Bound | Holder | Owner |
| --------- | ---- | -------- | ----- | ------ | ----- |
| FS-P6.2 (5 GiB) | flops1000000 | killed in the load; 10.5 GB group peak in a 14 GiB scope | 5 GiB | the front end's tree, POM and `Ir` together (M1 as left, M4), `rustc` on the 150 MB table | the user (`memory.md` M4): a smaller syntax tree, the `Design` dropped by stage, or a parse that streams |
| FS-P6.2 (5 GiB) | genflops1000000 | killed in the bind; 13.6 GB group peak in a 14 GiB scope | 5 GiB | the unfused circuit (M5) | `fusion-widening` (`GAPS.md` V20) |
| FS-P6.5 (3 072 B per element) | grid1000000 | 4 227 resident (3 064 heap) | 3 072 | the fused circuit (M5), glibc's freed pages | the user (`memory.md` M5) |
| FS-P6.5 | flops1000000 | 6 853 resident (14 GiB run) | 3 072 | M4, M5 | the user |
| FS-P6.5 | genflops1000000 | 11 160 resident (14 GiB run) | 3 072 | M5 | `fusion-widening` |

T38 runs `Run compilemillion` and records the `GATE` lines; these figures say what it will find.
