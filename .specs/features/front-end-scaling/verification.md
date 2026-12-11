# front-end-scaling verification

The author's record of T42, the final gate, run once. It states what ran and what each run printed. It judges
nothing: the `## Checks` table and the `## Findings` are the independent Verifier's (author is not verifier).

## Gate evidence (T42)

**Machine.** The 24 GB laptop, 2026-12-11. Every heavy run was in
`systemd-run --user --scope -p MemoryMax=13G -p MemorySwapMax=0`, one at a time, with
`CARGO_TARGET_DIR=/var/tmp/piperine-target-fes CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`. ngspice was
`/usr/bin/ngspice`. The `spice-models` lane ran cargo on cores 4 to 11 in parallel during the check_proofs run
(load average 8.9 at its start and 16 at its end).

### Stage 1: the Build line and the `--no-run` lines

- **The Build line**, run by `check_proofs.py`: `cargo build --workspace --all-targets` printed no warning or
  error (`proofs.md`, row `Build`, pass). The `suite` guard passed (C43 row, and `Run suite`).
- **The five `--no-run` lines** of `examples/buck/README.md` (09:00): each exited 0 with no warning.
  - piperine-parity: the seven buck targets
  - piperine-api: `buck_long`, `buck_accuracy`, `digital_bench`, `digital_bench_heap`, `compile_bench`,
    `compile_bench_heap`
  - piperine-cli: `buck`, `book_buck`
  - piperine: `buck_scenarios`, `book_buck`
  - piperine-numbers: `floats_exhaustive`
- **The release targets** of the heavy Run lines were built first, one at a time with `-j 2`: `compile_bench`,
  `digital_bench`, `source_execution`.

### Stage 2: `check_proofs.py front-end-scaling`, once (09:02:58 to 10:15:51, HEAD `bb23d8987`, tree clean)

It ran every Run line a check cites, `Run workspace` (`cargo test --workspace`) among them, then the Build line.

`proofs.md`: **64 pass, 8 fail.**

| Row | Printed |
| --- | --- |
| C42 `run workspace / WORKSPACE PASS` | pass (`cargo test --workspace`, ngspice on PATH) |
| C8, C18, C32 (`run compileheavy`) | fail: `Run compileheavy` exit 101, "a gate failed under COMPILE_BENCH_GATE=1"; the gate that failed is not in the tail check_proofs keeps |
| C31 (`run bench`) | fail: `Run bench` exit 101, "a gate failed under DIGITAL_BENCH_GATE=1"; and the expected line pinned the figure `= 1.06` (see below) |
| C37 to C41 (`run compilemillion`) | pass, every roll-up line; `Run compilemillion` exit 101 (a gate outside FS-P6 failed; not in the tail) |
| C46, C47 flops100000, C47 pipeline100000 (`run benchheavy`) | pass (`DP-P5.11 flops100000` 0.79, `pipeline100000` 0.86) |
| C47 chain100000 | no test ran: `GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (no twin figure for chain100000)` |
| `Run benchheavy` | exit 0, `NO BUDGET SKIP`; it also printed `GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) FAIL` (not a check of this feature) |

### Re-runs of the failed targets only, the machine quiet (load 1.6 to 3.8)

Each re-run was in its own 13G scope, with the full output kept in `/var/tmp/piperine-tmp-fes/rerun-*.log`.

- **`Run compileheavy`** (10:16 to 10:18): exit 0, 10 passed. It printed:
  - `GATE FS-P2.1 all worst of 18 PASS`
  - `GATE FS-P3.1 all worst of 18 PASS`
  - `GATE FS-P4.6 all worst of 6 PASS`
  - `GATE FS-P5.1 all worst of 12 PASS`
  - `GATE FS-P5.3 all worst of 12 PASS`
  - `GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops PASS`

  The FS-P5.1 grid cold figure printed its base as resolved:
  `base=1.902e-5 (the lower decade added 5.100e-2 s, under the resolution of 1.711e-1 s) ratio=0.57`.
- **`Run bench`** (10:18 to 10:19): exit 0, 17 passed, every gate line PASS or SKIPPED; it printed
  `GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.81 <= 1.5 PASS`.
- **`Run compilemillion`** (10:19 to 10:23): exit 0, 10 passed. It printed
  `GATE FS-P6.1 all worst of 4 PASS`, `GATE FS-P6.2 all worst of 2 PASS`, `GATE FS-P6.3 all worst of 4 PASS`,
  `GATE FS-P6.4 all worst of 2 PASS` and `GATE FS-P6.5 all worst of 2 PASS`.

**C31's expected line was corrected in `tasks.md`.** It was
`... flops10000 ratio(N)/ratio(100) = 1.06 <= 1.5 PASS`, the figure of one run; it is now
`... flops10000 ratio(N)/ratio(100) <= 1.5 PASS`. The re-run's line holds every word of the corrected line.

`proofs.md` is check_proofs' file at `bb23d8987` and was not written again: the gate runs once, and only the
failed targets were re-run.

### Stage 3: the buck stage (10:23 to 10:29)

The four lines of `examples/buck/README.md`, one at a time, each exited 0:

| Line | Targets | Tests |
| --- | --- | --- |
| piperine-parity | 7 | 24 passed |
| piperine-api | `buck_long`, `buck_accuracy` | 5 + 10 passed |
| piperine-cli | `buck`, `book_buck` | 1 + 8 passed |
| piperine | `buck_scenarios`, `book_buck` | 1 + 61 passed |

### The Python host's pytest

The wheel was built with maturin (`--features python`, its own target directory) and installed in a fresh venv
(`/var/tmp/piperine-python-fes-venv`). `pytest crates/piperine-python/tests` ran from `/var/tmp`, with
`test_setup.py` left out as in `python-host`'s Run line.

- **First run: 154 passed, 2 failed.** The two were `test_host_surface.py`, which listed:
  - `no mapping or exception for Rust item CompileStage::ALL`
  - `no mapping or exception for Rust item Params::with_plan`

  Both items are new public items of this feature (`100f7b37e`, `4ab8eb908`) with no row in `host_surface.tsv`.
- **The fix**, `2343777b6`: two exception rows, each with the reason of its neighbours.
- **The re-run:** `test_host_surface.py` 10 passed. The Rust readers of the table also pass: `piperine-solver --test
  host` (55 passed) and the `suite` guard (41 passed).

### Left for the Verifier and the user

- **C47 chain100000 cannot print a verdict on this laptop.** Verilator's twin of `chain100000` is killed by the OOM
  killer at 13 GiB in verilation (`gains.md` § T39). The twin of `pipeline100000` was built once, outside
  `run.sh`'s 30-minute wall, in 9 210 s.
- **`Run benchheavy` was amended in T39.** It now selects the cases of 100, the base of DP-P2.3 and DP-P5.11.
  Without them the 100 000 gates print `SKIPPED (flops100 not selected)`.
- **The `DP-P5.11 pipeline` gates follow Verilator's `pipeline100` twin**, whose figure moved threefold under load:
  - in T39's run: FAIL at 3.25 (100 000) and 2.62 (10 000);
  - in this gate: PASS at 0.86 and 1.13.
- **Some timing gates fail under the other lane's load and pass on a quiet machine.** The compile bench and digital
  bench timing gates failed in the gate run under load 16 and passed in the quiet re-runs.
- **The commit header of `f79397b40` (T40) is 74 characters.** It is the header `tasks.md` prescribes. check_commit
  printed WARN and exited 0, and the commit was pushed before the warning was read, so it was not amended (no
  force-push).
