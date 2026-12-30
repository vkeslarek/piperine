# Link Without `cc` Specification

**Status**: APPROVED by the user, 2026-12-29, as the ask A1 of Volterine's `releases` ("Aceito tudo": the link
without `cc` in a Piperine 0.5.1 right after 0.5.0, which stays closed). Small feature; this file is also its design.
Tasks: `tasks.md`. **For**: v0.5.1. **Base**: the tag of 0.5.0 (`chore/release-050` until it exists).

**Why.** Piperine builds each design with `rustc` and, on Linux, refuses to start without `cc` on `PATH`
(`Linker::require`): `rustc` asks `cc` to link, and `cc` brings the link-time files of the C library. Piperine
already fetches a compiler by itself; the C toolchain is the one thing a person still has to install before the first
run. Volterine 0.1.0 is a program one unpacks and opens, and carries the compiler: it needs the link to need nothing
of the machine but what every Linux has.

## What was tried, by hand, before this was written

On x86-64, Debian 13, Rust 1.100.1 and the pinned 1.98.0, the release `piperine` of the day, unchanged.

1. `rustc` carries a linker, `rust-lld`, in the standard library's component
   (`<sysroot>/lib/rustlib/<target>/bin/rust-lld`). With `-C linker-flavor=ld.lld -C linker=<that file>` and an empty
   `PATH`, a shared library that uses `std` fails only with "unable to find library" for `-lgcc_s`, `-lutil`, `-lrt`,
   `-lpthread`, `-lm`, `-ldl`, `-lc`: the seven names `std` asks for on this target.
2. Given `-L native=<folder>` where the folder holds seven links `lib<name>.so` to the machine's own run-time
   libraries (`libc.so.6`, `libm.so.6`, `libgcc_s.so.1`, …), it links.
3. **A real design, the longest run of the buck** (`examples/buck`, `startup`, 600 µs), with `PIPERINE_RUSTC` naming
   a three-line script that adds those flags, and a `PATH` that held only a stand-in `cc` which answers `--version`
   and fails if asked to link (it was never asked):

| | Linked by `cc` | Linked by `rust-lld` |
| --- | --- | --- |
| Output of the run, 1 204 lines | | **the same bytes** |
| Messages | | the same |
| First run, empty cache (three builds and the run), two processors | 42.7 s | 42.0 s |
| Run again | 15.3 s | 15.8 s |
| `libdesign.so` | 5 592 624 bytes | 5 591 080 bytes |

No difference in the result and none in the time that is more than the noise of a shared machine. The link itself is
0.4 s of each build either way.

## Behaviours

| # | Behaviour |
| --- | --- |
| LW-01 | On Linux with the GNU C library, x86-64 and AArch64, a design is built, linked and run with no `cc`, no `ld` and nothing else of a C toolchain on the machine, when the compiler in use carries `rust-lld`. |
| LW-02 | **How it is chosen**: the setting `PIPERINE_LINKER`, `cc` or `own`. Named, it is used or refused, never passed over: `cc` with no `cc` is the error of today; `own` where LW-01 does not hold is refused with the reason (LW-06). Unset, the order is `cc` when it answers, then `own`. |
| LW-03 | **Said where it matters**: every time a design is built with the compiler's own linker, the line that says the design is being compiled says so and why ("…, linked by the compiler's own linker: no `cc` on PATH", or "…: `PIPERINE_LINKER=own`"). A build linked by `cc` says nothing new. The host library gives the same fact to a host as a value of the build, so a program such as Volterine can show it. |
| LW-04 | The stand-ins: one folder in the cache, `<cache>/linker/<target>/`, with one entry for each of the seven names. An entry is a link `lib<name>.so` to the library of that name the process itself has loaded, else to the one that stands beside the process's C library; where neither exists, an empty archive `lib<name>.a` for the four names a C library may have merged and ship no file for (`util`, `rt`, `pthread`, `dl`), and for the other three an error that names the missing file. It is made whole or not at all (as the toolchain is), and checked at each start: an entry whose library is gone is made again. Nothing of the C library is copied or carried. |
| LW-05 | The linker that linked is part of the cache key of the three builds: a library linked one way is never taken for the other. The system's `cc` adds no mark, the compiler's own linker adds one: every library cached before there was a choice was linked by `cc`, so no cache of 0.5.0 is thrown away for this. |
| LW-06 | **What keeps `cc`**, each refused by name when `own` is asked: macOS (the link needs Apple's SDK; `xcode-select` as today); a C library that is not GNU's (musl: Piperine loads the design into its own process and pins no compiler there); any architecture but the two of LW-01 (no compiler is pinned for them and none was tried); a compiler that carries no `rust-lld` (some distributions' packages), with the path looked at. Windows is untouched: its pinned compiler has carried its linker since the first release. |
| LW-07 | When neither is there, the error names both ways out: install the C toolchain (the commands of today), or use a compiler that carries its linker (the one Piperine fetches does). Nothing is fetched that could not link: the check stays before the download, and counts the pinned compiler's `rust-lld` as a linker that will be there. |
| LW-08 | A later Rust whose `std` asks for an eighth name fails at the link by that name ("unable to find library -l…"), which Piperine passes on whole: never a silent build of something else. |
| LW-09 | The result of a design does not depend on the linker: the buck's `startup` prints the same bytes with both (the proof of this feature, and a line of its verification). |

## How (the design, short)

- `Linker` (`piperine-transpile/src/linker.rs`) becomes a value: `Linker::Cc` or `Linker::Own { program, stand_ins }`,
  found by `Linker::locate(settings, search)` where the search names the `cc` to probe (as `CompilerSearch` names the
  `rustc`), so a test asks for one that does not exist without touching the process's `PATH`.
- `Settings` reads `PIPERINE_LINKER`; a third value is `TranspileError::Setting`, as for the other settings.
- `Rustc::build` takes the linker's flags for the two `cdylib` builds (the `rlib`s are not linked): for `Own`,
  `-C linker-flavor=ld.lld -C linker=<program> -L native=<stand_ins>`.
- `StandIns` (new, `linker/stand_ins.rs`) makes the folder: the loaded libraries are read from `/proc/self/maps` (a
  file read, no `unsafe`), the seven names are a table.
- `Transpiler::cache_keys_linked` and `runtime_key` take the linker's name beside the flags.
- The order of `Rustc::locate_with` changes in one place: the linker is settled after the compiler when the choice is
  `own` or unset-without-`cc`, because the program is in the compiler's sysroot (`rustc --print sysroot`, once, kept
  with the version text); the check before a download asks only "will a linker be there".
- The sentence of LW-03 is written where "compiling run … with rustc" is written today, from the build's value.

## The texts it touches

| Where | Today | After |
| --- | --- | --- |
| `README.md`, "Piperine compiles each design…" | "Linux needs the system C linker (`sudo apt install build-essential`)" | "Linux needs nothing more when the compiler carries its linker, as the one Piperine fetches does; with another compiler, the system C linker" |
| `TranspileError::NoLinker` | "needs the system linker and none was found" | LW-07 |
| `docs/spec/` | nothing speaks of the linker | nothing to amend: how a design is built is not the language's |
| `docs/book/` | nothing speaks of it | one sentence where the first run is told, if the chapter of installing has one by then; the Book's gate applies |
| `CLAUDE.md`, the pipeline's line of `piperine-transpile` | "built by `rustc`" | unchanged |
| The comment at the head of `linker.rs` | "A `cdylib` cannot be linked there with the compiler's bundled `rust-lld` alone" | what this file says |

## Out

Linking on macOS without Apple's tools (to be tried on a Mac before Volterine 0.1.1 is specified); carrying any file
of a C library; a linker of Piperine's own; changing what Windows does; making `own` the first choice where `cc`
exists (it could be, the two are equal here; it is not, so that nothing changes for who has `cc`).

## Not known

AArch64 was not tried (no such machine here): the test of T3 runs wherever the suite runs, and LW-01 names it on the
strength of the same component layout; if the suite is never run there before 0.5.1, the release's note of what was
proven says x86-64 only. An empty archive as a stand-in (LW-04) was not tried either: every name had a library on
the machine used; T2's test makes the case.
