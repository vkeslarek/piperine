# Conformance scan, part `bk2`: The Book, chapters 11 to 23, against the specification and the ABI

Coverage, notes and what was not covered. The findings of this part are entries of `../divergences.md` (CD) and `../self_contradictions.md` (SC):

| Finding | Entry | Title |
| --- | --- | --- |
| `bk2-1` | CD-125 | "a definition may read gmin() and source_scale()"; the spec and the binary refuse it (E0336) |
| `bk2-2` | CD-126 | "a top's digital `in` ports are left undriven and read as unknown"; spec and binary: E0187 |
| `bk2-3` | CD-127 | "a step that lands on a scheduled event or right after a jump is exempt from the error test" |
| `bk2-4` | CD-128 | "what makes an instant a landing" is told as static, and "today every clock edge is a landing" |
| `bk2-5` | CD-129 | the carrier method `level` ("the known flag of one level") is listed as core; it does not exist |
| `bk2-6` | CD-131 | `m` and `dtemp` listed as core names |
| `bk2-7` | CD-130 | "`Bit`, `Bit<u8>`, `Bit<f64>` ... start at the value you write, or at its type's default" |
| `bk2-8` | CD-139 | chapter 18 counts "twenty-four aspects" (sixteen facets) and omits the convolution term from the equation |
| `bk2-9` | CD-140 | `EQUILIBRIUM` is given as the language's `analysis(Static)`; the language has no `Static` |
| `bk2-10` | CD-141 | the manifest "is the whole format ... any other table or key is E0171" although `[run]` is allowed |
| `bk2-11` | CD-142 | "the only `!` form is `include_str`" |
| `bk2-12` | CD-104 (merged) | default `etol` of a crossing: the Book says "the run's `vntol`", §17.3 says the nature's `abstol` |
| `bk2-13` | SC-28 | the default temperature: "27 by default" / "300.15 K" against "`None` when the run sets none" |
| `bk2-14` | SC-29 | `Analysis` has four variants (§11.1.1, §22.8.1, Book) or five (§16.3) |
| `bk2-15` | SC-30 | `simparam`: "this specification names no session parameter" against `multiplicity` |
| `bk2-16` | CD-143 | a located crossing ends "on the nearest tick"; the spec rounds it up |
| `bk2-17` | CD-144 | "A large step is damped"; the reference solver does not damp by default |
| `bk2-18` | CD-145 | the Book disagrees with itself (and the binary) on what the command offers |
| `bk2-19` | CD-118 | P-codes are stated by the Book and raised by the binary; the spec defines none |
| `bk2-20` | CD-119 | numeric defaults the Book states that App. C.2.1 does not list |
| `bk2-21` | SC-31 | a device type without reactions: `react` "answers FAULT" (ABI §2.3) or "continues" (Annex E) |
| `bk2-22` | CD-146 | convergence told as "two tests"; §17.1 has three |
| `bk2-23` | CD-147 | "the `= 0.0` on `vout` plays no part" in an operating point |
| `bk2-24` | CD-148 | stale cross-references and statements inside the Book |
| `bk2-25` | CD-120 | the default table "shows the top module's own signals and ports"; the binary also prints `Top.init$0.up` |

Scope: Book prose claims and tables against `docs/spec/` and, for chapters 18 and 19, `docs/abi/`.
Listings were not re-run (each is held by `tests/book/`). Probes are under
`probes/bk2/p/`; the CLI was always run as
`TMPDIR=<tmp> nice -n 15 taskset -c 0,1,3-11 piperine ...`
(written `piperine` below). Line numbers are those of `content.html`.

## Coverage

"Claims" are prose sentences and table rows that state a checkable fact (approximate counts).

| Chapter (content.html lines) | Compared with | Claims examined | DV | SC | SS |
| --- | --- | --- | --- | --- | --- |
| 11 Inside a simulation (5286-6529) | Part V §15-§18, App. C.2, §23 table | ~70 | 5 (bk2-4, -16, -18, -22, -24) | 0 | 1 (bk2-20) |
| 12 Files, modules and packages (6530-6815) | §3.4-§3.6, §20 | ~35 | 3 (bk2-6, -10, -11) | 0 | 0 |
| 13 Core and standard library (6816-7249) | §14, §22, App. H, App. G.72 | ~110 | 2 (bk2-5, -7) | 2 (bk2-14, -15) | 0 |
| 14 Reading errors (7250-7455) | every error table row cited | ~50 (38 codes) | 0 | 0 | 1 (bk2-19) |
| 15 The command line (7456-9510) | §19-§21, §23 | ~95 | 1 (bk2-2; parts of -18) | 1 (bk2-13) | 1 (bk2-25) |
| 16 Cheat sheet (9511-9646) | §4, §8, §8.6, App. A.2 | ~30 | 0 (one stale comment in bk2-18) | 0 | 0 |
| 17 The object model (9648-9746) | CLAUDE.md POM rule only (docs/pom not in scope) | ~15 | 0 | 0 | 0 |
| 18 The device ABI (9747-10759) | docs/abi §1-§13, Annex D | ~150 | 2 (bk2-8, -9) | 0 | 0 |
| 19 Writing a device (10760-11764) | docs/abi §7-§8, Annex E | ~70 | 0 | 1 (bk2-21) | 0 |
| 20 The solver (11765-12116) | Part V, App. C.2, §14.4 | ~80 | 5 (bk2-1, -3, -12, -17, -23) | 0 | (in bk2-20) |
| 21 From source to solver (12117-12228) | App. C.1 (in flight), CLAUDE.md | ~20 | 0 (part of bk2-24) | 0 | (in bk2-19) |
| 22 How Piperine is organized (12229-12279) | CLAUDE.md crate map | ~20 | 0 (part of bk2-18) | 0 | 0 |
| 23 The host library (12280-end) | §23, §19-§21 | ~70 | 0 (one cross-chapter item in bk2-24) | 0 | 0 |

Totals: 25 findings: 18 DV (11 of them wording only: bk2-6, -8, -9, -10, -11, -16, -17, -18, -22, -23, -24), 4 SC (bk2-13, -14, -15, -21), 3 SS (bk2-19, -20, -25). A finding that spans chapters is counted in the row of its first location; the per-row counts are therefore indicative.
Checked and found consistent (not listed further): the ticks and the instant's order, the settle phase, held nodes,
E0503-E0508 conditions, gmin/source stepping (the figure's 0/15/37.5/62.5/87.5/100 % is what
`crates/piperine-analog-solver/src/convergence.rs:584-598` does; C.2's "first step 0.1" is the seed of that
sequence), `trtol` 7, reject/8, growth 1.5 and shrink 5, `ttol` 1 ps, every `std` name of chapter 13 against the
§22 index and the "implemented by the engine" table (40 items, 14 fn + 7 modules), `convolve` (§14.14: listed,
arguments, `E0458`, core placement in `std::core::structure`), the name lookup order (§3.5.4), the lockfile, all 38
codes of chapter 14 against their table rows, SI suffixes (A.2), the alias card (§8.6), the nine kinds, eleven
tables, thirteen linkages, the 28-row aspect table, the who-may-use table, statuses, V1-V9, `piperine_abi_1` / 1.0,
the term operators incl. `CONVOLUTION`, the five discrete-pin flags, E0801/E0802/E0170 in the host chapters.
