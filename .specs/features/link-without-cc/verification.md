# Verification of link-without-cc

**PASS**, 2026-12-30, on x86-64. Judged at 64d7d8e8f with the repairs 3d91597ae and 47fac0470. AArch64 was not tried: no
such machine here.

## The proof: `examples/buck`, `startup`, empty caches, Rust 1.98.0, dev build, 3 cores

| | `cc` (`PIPERINE_LINKER=cc`) | `rust-lld` (`env -i`, a `PATH` that leads nowhere) | `spec.md`: cc / rust-lld |
| --- | --- | --- | --- |
| First run, two times | 15.6 s, 12.7 s | 12.7 s, 12.7 s | 42.7 s / 42.0 s |
| `libdesign.so`, bytes | 5 529 160, 5 529 016 | 5 527 440, 5 527 416 | 5 592 624 / 5 591 080 |
| Output | 1 204 lines | the same bytes | 1 204 lines |

The seconds of `spec.md` were taken at another time and are not comparable with these; within each run the two linkers cost the same.

## Each behaviour

| | Held by | Tried by hand |
| --- | --- | --- |
| LW-01 | `a_design_linked_by_the_compilers_own_linker_is_the_same_design` | The base images of Debian 13, Ubuntu 22.04 (glibc 2.35), Fedora and Arch under `bwrap`, no `cc` and no Rust: a design builds and runs, the same CSV on all four. On Debian with an empty cache two processes at once: one download, both right, 30 s in all. |
| LW-02 | `each_setting_gives_its_linker_or_says_why_not` | `cc`, `own`, `mold`, `OWN`, empty (as unset). A `cc` that fails `--version` or is no program: the compiler's own, though the words are "no `cc` on PATH". |
| LW-03 | the tests of `run_status`, `test_built_reports_the_compiled_source` | the line is there, and absent with `cc` |
| LW-04 | `the_stand_ins_point_at_the_libraries_of_this_machine_or_are_empty_files` | Debian and Ubuntu `/usr/lib/x86_64-linux-gnu`, Fedora `/usr/lib64` (`libgcc_s-16-….so.1`), Arch `/usr/lib`; two repairs below |
| LW-05 | the same test as LW-01 | A cache written by 0.5.0 (da8ee35dd): the compiler is asked its version and nothing is built. With an empty cache both give `rustc` the same three commands, but for the names of staging folders. |
| LW-06, LW-07 | the test of LW-02 | `PIPERINE_LINKER=cc` with no `cc` |
| LW-08 | the end of the test of LW-01 | |
| LW-09 | the proof above | |

A library linked by `rust-lld` keeps threads, thread-local destructors and caught panics as one linked by `cc`: a library of
eight threads gives the same count both ways. With no `cc` on `PATH`, all of `digital` and `golden` of
`piperine-transpile`, 63 session tests of `piperine-api` and `integrated` pass.

## Repaired

- A library that an upgrade of the system replaced under a running program reads `… (deleted)` in `/proc/self/maps` and
  was taken for missing: all seven stand-ins, `libc` too, became empty archives, for good. The path is now read without
  the mark, and only `util`, `rt`, `pthread` and `dl` may be empty: a missing `libc`, `libm` or `libgcc_s` is an error by name.
- A `cc` that answers and cannot link (`gcc` without the C library's development files) was "a transpiler defect". The error
  now says the linker failed and names both ways out, `PIPERINE_LINKER=own` among them.
- The compile cache the tests share removed the stand-ins while another test process linked with them.

## For code written for 0.5.0

Besides the public fields `Settings::linker` and `CompilerSearch::linker`: `piperine_transpile::Linker` was a unit struct and
is an enum (`Linker::require()` stands). `Built` of Python has a third field with a default.

## The gate

The build line (`cargo build --workspace --all-targets`, no warning); `piperine-transpile` and `piperine-cli` whole;
`piperine-api`'s unit tests and `host` whole, and of `session` the compiled design, cosim and the generic MCU; the
repository guards; the Python surface but `test_setup.py` (`py init` compiles a release wheel, past the 5 GB this was given;
the branch does not touch it). Clippy gives no finding on a line the branch adds; under the installed toolchain it
refuses older code (`piperine-ir`). Parity and conformance were not run: with `cc` the compiler's commands are those of 0.5.0.
