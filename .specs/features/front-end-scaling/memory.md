# Front End Scaling: the memory of an open, stage by stage (T33)

Taken 2026-12-10 on `feature/front-end-scaling` at `4258440ae` (Phase 5 closed), with the release binary of the new
on-demand target `compile_bench_heap` (`crates/piperine-api/tests/compile_bench_heap.rs`), pinned with `taskset -c 2`,
alone on that core, 19:51 to 19:53, load 2.5 to 2.1, 20 GB available, each case in a process of its own inside a
12 GiB scope.

**The method.** `HeapCounter` of `piperine-heap-fixtures` is the target's global allocator: it counts the live bytes of
the host's heap and their peak. A case is opened stage by stage as `Session::open` runs it, each product held until
the next stage has used it, and the live bytes and the peak since the last stage are read after each stage
(`StageMemory`, one `MEMORY` line per case). Then everything is dropped and the case is opened whole by
`Session::open` (warm: the staged build filled the cache), the session held: the `open` row, the host at the end of a
real open. The counter is a target of its own: it costs the timed bench 10 % to 17 % of its seconds (the
`compile_bench` binary with the counter installed, same machine, 19:47: `flops100000` cold 10.576 s against 9.636 s
at T32, warm 8.873 s against 7.693 s; `grid100000` warm 1.349 s against 1.148 s), so `compile_bench` keeps the system
allocator. `rustc`'s peak is read by `/usr/bin/time` around the toolchain's `rustc`, reached through a wrapper first on
`PATH`. The bytes the device library allocates in the process (`malloc` of the `cdylib`) are not the host's heap and
are not counted; the resident size (`resident_kb` of the `COMPILE` line, what `GATE FS-P6.5` reads) holds them, and the
heap the C allocator keeps after a free.

The holders were attributed by experiments that were removed (none is in the tree): the lexer, the parser and the
design load of a case's source measured apart; the arena counts and node sizes of the `Design`; the arenas of the
`Ir` dropped one by one; the parts of the bound `CircuitInstance` dropped one by one.

## Bytes per element after each stage (live; the peak while the stage ran in brackets)

`elaborate` holds the `Design` and the `Ir`; `elaborate alone` is the `Ir` once the `Design` is dropped (as
`Session::open` drops it); `plan` is the `Transpiler` (the `Ir` and the plans); `print` adds the printed source and
table; `build` adds the `Compiled` (the transpiler still held, as `compile` is its method); `bind` adds the
`CircuitInstance`, fused as the session fuses it. `open` is a real `Session` held whole, after everything else was
dropped. A fixed 4 MB to 14 MB (the standard library's `Design`, the harness) is in every row: it is most of a
1 000 case.

| Case | load | check | elaborate | elaborate alone | plan | print | build | bind | open | rustc peak |
| ---- | ---- | ----- | --------- | --------------- | ---- | ----- | ----- | ---- | ---- | ---------- |
| flops10000 | 6 543 (10 305) | 6 884 (7 972) | 8 218 (9 716) | 1 828 | 3 559 | 3 807 | 4 084 | 5 899 | 4 743 (10 717) | 253 MB |
| flops100000 | 6 272 (10 175) | 6 610 (7 668) | 7 722 (9 205) | 1 228 | 2 891 | 3 053 | 3 404 | 5 094 | 3 648 (10 216) | 428 MB |
| grid10000 | 1 366 | 1 406 | 2 295 (2 589) | 1 297 | 2 350 | 2 481 | 2 879 | 4 708 | 4 228 (5 679) | 236 MB |
| grid100000 | 138 | 142 | 841 (996) | 740 | 1 727 | 1 839 | 2 244 | 3 962 (4 519) | 3 188 (4 559) | 335 MB |
| genflops10000 | 738 | 745 | 1 719 (3 128) | 1 374 | 2 124 | 2 129 | 2 511 | 10 489 | 10 336 (11 381) | 228 MB |
| genflops100000 | 74 | 74 | 912 (2 287) | 877 | 1 622 | 1 622 | 1 996 | 9 584 (10 071) | 9 079 (10 111) | 226 MB |

The `open` peak of `flops` is the front end's (the session's open runs load to bind in one); of `grid` and `genflops`
it is the bind's. The resident size at the end of the cold open, from the `COMPILE` lines of the same binary
(`compile_bench`, the counter installed, 19:47; KiB of 1 024 bytes): `flops100000` 8 108 B per element (peak 12 210),
`grid100000` 5 339 (5 799), `genflops100000` 12 194 (14 433); at T27, without the counter, `grid100000` 5 344.

## What each stage adds, and what holds it

**Load (`flops`: 6.3 kB per element live, 10.2 kB peak).** One element of `flops` is two lines of source, 57 bytes
(`signal qN: Bit;` and `let tN = T(clk, qN);`). Measured apart on `flops100000`:

| Holder | Type | Bytes per element | Kept after the stage |
| ------ | ---- | ----------------- | -------------------- |
| The syntax tree of the file, as the parser returned it | `ast::File` (two `ModuleItem` of 552 bytes inline in the module's `body`, the boxed callee, the argument and path-segment vectors, an identifier `String` each; each list with the capacity it grew by) | 4 226 | no: the lowering reads it, then it is dropped at the end of `add_file` |
| The syntax tree the POM keeps | `SourceFileData.ast`, `parsed.file.clone()`: the same tree, each list as long as its contents | about 2 150 (T34's measure: 8 343 live when the parser's tree was kept instead) | yes: the POM keeps it (`SourceFile::ast()`, `docs/pom/reflection.md`) |
| The POM's arenas | `DeclarationData` (304 bytes, 3 per element), `ExpressionNode` (168 bytes, 4 per element), `PathNode` (48, 4 per element), `PatternNode`, `TypeNode`, their vectors and names; `PomIndex` | about 4 050 (1 950 inline in the arenas; the rest their lists, names and the index: the `Design`'s 6 272 less the kept tree and the text) | yes: the POM |
| The token list | `Vec<(Token, Span)>`, 15 tokens of 56 bytes per element and an identifier `String` each | 1 199 (transient) | no: dropped when the parse ends, before the POM exists |
| The text | `SourceFileData.text` | 57 | yes |

The load's peak (10.2 kB) is the two trees and the POM: the parser's tree (4.2) lives beside its copy (2.15) and the
arenas (4.05) while the file is lowered. `grid` and `genflops` load a few hundred lines: their load is the fixed cost.

**Check (+0.34 kB, `flops`).** The checker's side tables (`ImplementationIndex`, the name tables, the language items),
built once on first use inside the `Design`. Small; kept with the `Design`.

**Elaborate (+1.1 kB with the `Design`; the `Ir` alone 1.2 kB `flops`, 0.74 kB `grid`, 0.88 kB `genflops`).** The
`Ir`'s instance arena (`InstanceData`, 240 bytes inline, a path and a name `String`, children, params and nets
vectors: 280 bytes per element measured), its net arena (`NetData`, 240 bytes inline: 260 per element) and, for
`flops`, the `Top` body's carriers (360 per element; `grid`'s 1 000-flop `Row` body is shared). The arenas measured as
a clone (exact capacities) hold 0.9 kB per element of `flops`; the `Ir` the builder returns holds 1.2 kB: the rest,
**0.3 kB per element, is the arenas' unused capacity** (each `Vec` grown by doubling and never shrunk), kept for the
whole run. `IrOrigin.file` is `bench.msl`, 18 bytes per element: not a holder.

**Plan (+1.66 kB `flops`, +0.99 kB `grid`, +0.75 kB `genflops`).** The transpiler's `BodyPlan`s, `FusedUnits` and
`DerivePlan`. Held by the `Transpiler`, which `Session::bind` keeps alive until the circuit is bound: **the plans and
the circuit live together at the bind**, though `Compiled` owns what the bind reads.

**Print (+0.1 kB to 0.16 kB).** The table bytes (`PrintedDesign.tables`; the source is 31 kB at every size). The build
prints again inside `compile`; the printed design is dropped once written.

**Build (+0.35 kB to 0.4 kB).** `Compiled`: the loaded library, the fusion plan and the unit plans, the derive plan.
`rustc` runs while the host holds the `build` row: 0.23 GB to 0.43 GB at 100 000 (15.8 bytes per table byte, T26).

**Bind (+1.7 kB fused, +7.6 kB unfused).** The `CircuitInstance`. Fused (`flops`, `grid`), measured part by part on
`flops100000`, kB per element: the digital plan's nets 0.28, its analysis, DAG and readings 0.26, its names and
layouts 0.26, the recipe the instances were bound from 0.26, the name map 0.19, the store and the queue 0.17, the
fused passes 0.14, the holds and tolerances 0.09. `genflops` is not fused: each of its flops is left out of the domain
("an array of carriers", `GAPS.md` V20, owner `fusion-widening`), so each is a member of the event engine: the
digital plan's analysis, DAG and readings 2.86, its per-instance plans 0.62 (`DigitalInstancePlan`, 416 bytes inline,
a `DeviceHandle` with two 256-byte failure buffers), its call plans 0.49, its names and layouts 0.40, the analog
assembly's per-instance state 0.72, the name map 0.57, the recipe 0.43, the nets 0.15, the fused passes 0.20.

**Open.** What a session holds at the end: the `Ir`, the `Compiled`, the circuit, the probes, streams, param table and
the fusion report (the member paths). `flops100000` 3.65 kB per element: the `Ir` 1.2, the circuit 1.7, the rest 0.7
(the `Compiled`'s fusion and unit plans, the report); `grid100000` 3.19; `genflops100000` 9.08, of which 7.6 is the
unfused circuit.

## The three largest holders, by case

| Case | 1 | 2 | 3 |
| ---- | - | - | - |
| flops (peak, front end) | the parser's syntax tree, 4.2 kB, transient (lives while the file is lowered) | the POM's arenas and index, 4.05 kB, kept | the tree the POM keeps (its copy), 2.15 kB, kept |
| flops (end of the open) | the fused circuit, 1.7 kB | the `Ir`, 1.2 kB (0.3 of it unused capacity) | the `Compiled` and the session's own, 0.7 kB |
| grid (peak, bind) | the fused circuit, 1.7 kB | the transpiler's plans held through the bind, 1.0 kB | the `Ir`, 0.74 kB |
| genflops (peak and end) | the unfused circuit, 7.6 kB | the `Ir`, 0.88 kB | the transpiler's plans held through the bind, 0.75 kB |

## What a stage can drop when it ends

- The load: the second syntax tree. The parser's own tree is the larger of the two (4.2 kB per element of `flops`
  against 2.15 kB for its copy: the parser's lists keep the capacity they grew by), so the copy is what is kept and
  the parser's tree is dropped before the file is lowered (T34). The token list is already dropped with the parse.
- The elaboration: the `Design` (already: `Session::elaborated` consumes it); the arenas' unused capacity of the `Ir`
  (shrunk once the builder finishes).
- The build: the `Transpiler` (its plans) as soon as `compile` returns, before the circuit is bound; the printed design
  (already dropped once written).
- Nothing the session reads later can be dropped: the `Ir` (probes, params, streams), the `Compiled` (the library, the
  derive plan), the circuit.

## The projection at 1 000 000 against 3 KiB per element and 5 GiB

Linear from 100 000 (every holder is per element; the fixed part is under 15 MB). `rustc` at 1 000 000: 15.8 bytes
per table byte over its 0.23 GB base, the table ten times the 100 000 one (`flops` 14.8 MB, `grid` 7.0 MB, `genflops`
2.3 kB at 100 000).

| Case | Host peak (stage) | Host while `rustc` runs | `rustc` | End of the open (heap) | `GATE FS-P6.2` (5 GiB) | `GATE FS-P6.5` (3 072 B per element) |
| ---- | ----------------- | ----------------------- | ------- | ---------------------- | ---------------------- | ------------------------------------ |
| flops1000000 | 10.2 GB (load) | 3.4 GB | 2.6 GB | 3.65 GB, 3 648 B per element | FAIL: the load alone is twice the limit, the build (host and `rustc`) 6.0 GB | FAIL |
| grid1000000 | 4.6 GB (bind) | 2.2 GB | 1.3 GB | 3.19 GB, 3 188 B per element | at the edge: the heap fits; the resident size, 5.3 kB per element at 100 000, does not | FAIL |
| genflops1000000 | 10.1 GB (bind) | 2.0 GB | 0.23 GB | 9.08 GB, 9 079 B per element | FAIL | FAIL |

After the three holders T34 and T35 close (below), linear again:

| Case | Host peak | End of the open | What is left over the bounds |
| ---- | --------- | --------------- | ---------------------------- |
| flops1000000 | about 9.2 GB (elaborate: the `Design` 6.6 kB and the `Ir` 1.2 kB per element) | about 3.35 kB per element | the `Design` the elaboration reads (6.3 kB per element: the retained tree 2.15, the arenas and the index 4.05; the checker's tables 0.34 more) beside the `Ir`: over 5 GiB at 1 000 000. The POM is not thinned (it mirrors the source; `docs/pom` documents the retained tree): a decision for the user |
| grid1000000 | about 3.6 GB (bind) | about 3.0 kB per element of heap | the resident size: the C allocator keeps the bind's freed transient; the circuit's 1.7 kB per element lives in `piperine-solver` and `piperine-digital-solver` |
| genflops1000000 | about 9.4 GB (bind) | about 8.8 kB per element | the unfused circuit (7.6 kB per element): fusion of an array of carriers (`GAPS.md` V20, owner `fusion-widening`), or the event engine's per-member plan, in `piperine-digital-solver`, outside this phase's crates |

## The holders and their closing tasks

| # | Holder | Crate | Bytes per element (case) | Budget | Closing task | Status |
| - | ------ | ----- | ------------------------ | ------ | ------------ | ------ |
| M1 | The parser's syntax tree held beside its copy while a file is lowered (`Design::add_file`, `Lowerer::load_file` lower from the parser's tree and store `parsed.file.clone()`) | `piperine-language` | 4 226 transient (flops100000 load peak 10 175 against 6 272 live) | the load's peak at most 1.15 times what the load leaves live (`flops10000`) | T34 | closed by T34 (the load's peak 7 171; 1.11 times at `flops10000`) |
| M2 | The unused capacity of the `Ir`'s arenas (each `Vec` of `IrBuilder` never shrunk) | `piperine-ir` | about 300 (flops100000: 1 228 live, 0.9 kB as an exact clone) | the `Ir` the elaborator returns holds at most 1.03 times the bytes of its clone (`flops10000`) | T35 | closed by T35 (1 228 to 1 023 at flops100000; 1.021 times its clone at `flops10000`, the rest the lists inside expressions and statements) |
| M3 | The transpiler's plans held while the circuit is bound (`Session::bind`) | `piperine-api` | 990 (grid100000), 1 660 (flops100000), 750 (genflops100000) | the peak of a real open at most the bytes the staged open holds with the transpiler, the build and the circuit together, less the plans: at most 0.9 times the staged bind's peak (`grid100000`; a 10 000 case's peak is the fixed cost) | T35 | closed by T35 (grid100000 open peak 4 559 to 3 424; 0.78 times the staged bind's) |
| M4 | The syntax tree the POM keeps, and the POM's arenas | `piperine-language` | about 2 150 and 4 050 (flops100000) | none: the POM mirrors the source and is not thinned (`docs/pom`) | the user, with T38's figures | not closed in this feature |
| M5 | The bound circuit: 1.7 kB per element fused, 7.6 kB unfused (`genflops`, its members left out as an array of carriers) | `piperine-solver`, `piperine-digital-solver` | 1 690 (flops100000), 7 590 (genflops100000) | none in this phase: the crates are outside T35's | the user, with T38's figures (`fusion-widening` owns V20) | not closed in this feature |

Not holders: the token list (dropped before the POM exists, under the load's peak); `IrOrigin.file` (18 bytes per
element); the printed source (31 kB at every size, dropped once written); the `ast::ModuleItem` layout (552 bytes,
of which boxing the third expression of a definition and the second of a param would save 0.29 kB per element of the
5.4 kB the front end keeps: it is M4's, with the tree).
