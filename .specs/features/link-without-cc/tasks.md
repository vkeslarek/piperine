# Link Without `cc` Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: activate it by name and follow its Execute flow and Critical
Rules. If the skill cannot be activated, STOP and tell the user.

---

**Spec and design**: `spec.md`. **Status**: APPROVED (user, 2026-12-29). **For**: v0.5.1. **Base**: the tag of 0.5.0;
branch `feature/link-without-cc`.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`
**Run transpile**: `cargo test -p piperine-transpile --test compile linker`
**Run guards**: `cargo test -p piperine-repository-guards`

Executors: **Sonnet** writes every task; an independent **Opus** verifies at the end (an author never verifies). One
lane. Fewest tests for the most behaviours, none slow: the tests build one design of a few lines; the buck is a proof
run once, by the verifier, not a test. No free functions, no macro, doc comments on every item, fail loud. Never kill
a process you did not start. `CARGO_TARGET_DIR` and `PIPERINE_CACHE_DIR` under `/var/tmp`, in a scope of 5 GB, nice.

| # | Size | Task | Behaviours | Test (in `tests/compile/`, one module `linker`) | After |
| --- | --- | --- | --- | --- | --- |
| T1 (done) | S | `PIPERINE_LINKER` in `Settings` (`cc`, `own`, unset; another value is `TranspileError::Setting`); `Linker` as a value with `Linker::locate(settings, search)`, the search naming the `cc` to probe; `NoLinker`'s words of LW-07; the refusals of LW-06 by name. No build changes yet: `Own` is found and not used. | LW-02, LW-06, LW-07 | One table test: each setting against a `cc` that exists and one that does not, a sysroot with and without `rust-lld`, the four hosts: the value or the error's words. | |
| T2 (done) | S | `StandIns`: the table of seven names, the loaded libraries from `/proc/self/maps`, the folder made whole or not at all, checked at a start, the empty archive. | LW-04 | The folder for this process has seven entries, each a link to a file that exists or an archive; with a made-up list of loaded libraries that lacks two names, two archives; an entry whose library was removed is made again. | T1 |
| T3 (done) | M | `Rustc::build` takes the linker's flags for the two `cdylib` builds; the sysroot read once; the order of `locate_with` (the check before a download counts the pinned compiler's linker); the linker's name in `cache_keys` and `runtime_key`. | LW-01, LW-05, LW-08 | **One build**: a design of a few lines built with `Linker::Own` through a search whose `cc` does not exist, loaded and evaluated: the value of the same design built with `cc`. The two keys differ. A stand-in folder with one name taken away fails with that name in the error. | T1, T2 |
| T4 (done) | S | The line of LW-03 in the command and the value in the host library (`piperine-api`, where a build's warnings are given today), read by the Python host's facade as the other build facts are (`host_surface.tsv` gains its row). | LW-03 | The CLI's existing test of the compiling line, two rows more: `own` because no `cc`, `own` because asked. | T3 |
| T5 (done) | S | The texts: `README.md`, the head comment of `linker.rs`, the Book's sentence if its chapter exists (then the Book's gate: artifacts published, the user reads what changed). | the table of texts | The documentation guard. | T3 |
| T6 | the Verifier (Opus) | One check for each behaviour against its test. **The proof**: `examples/buck`, `startup`, twice with empty caches, once with `PIPERINE_LINKER=cc` and once in a part of the machine with an empty `PATH` and the fetched compiler (`env -i`, the cache's own toolchain): the outputs compared byte for byte, the two first-run times and the two sizes of `libdesign.so` written into `verification.md` beside those of `spec.md`. Then the build line and `cargo test -p piperine-transpile -p piperine-cli -p piperine-repository-guards`; the full gate is 0.5.1's, once. | LW-09, all | | T1 to T5 |

**What Volterine waits for**: T3 on a commit it can pin. T4's value is what its window shows; T5 and T6 do not hold
it.
