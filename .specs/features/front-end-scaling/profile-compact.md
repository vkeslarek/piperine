# The plan's profile of the compact model (T49)

The plan stage of the scale spike (`source_execution`, `scale.rs`, `PIPERINE_SCALE_SPIKE_CHAINS`) on the tree with
T45 to T48 in (`87ed41ce9`), release binary, alone on the machine, each run in a 12 GiB scope. `perf` is refused here,
so the profile is gdb stack sampling: one gdb session stays attached (the debug information is loaded once, before the
run goes on), and the process is stopped by `SIGSTOP` every 50 ms until the print is measured. The 30-chain figure is
one run; the 3-chain figure is eight runs added up, because its plan takes 20 to 30 ms. The scripts are the lane's
scratch (`prof/sampler.py`, `prof/profile.sh`, `fold.py`); `perf` would give finer shares.

## The stage

| Chains (`let`s) | plan, thread s | plan peak MiB | samples in the plan |
| --- | --- | --- | --- |
| 3 (300) | 0.019 to 0.031 | 33 | 6 (eight runs) |
| 10 (1 000) | 0.165 to 0.256 | 96 | not sampled |
| 30 (3 000) | 0.753 to 1.170 | 323 | 23 (one run) |

At 300, 1 000 and 3 000 `let`s the plan's marginal ratio is about 1.4, which is under FS-P7.1's 1.5 but above the one
of a linear stage. The plan at 3 000 is under the 1 s floor of FS-P7.1, and its 323 MiB are inside FS-P7.3's 512 MiB
for the front end; the site below is what grows.

## Functions over 3 % whose share grew from 3 to 30 chains

Inclusive shares of the plan's samples (a function counted once per sample whatever its depth).

| Function | 3 chains | 30 chains | Closing task | State |
| --- | --- | --- | --- | --- |
| `Body::body_dependencies` (the `DependencyWalk` of the body, reached through `BodyPlan::reads_temperature` → `Body::dependencies` → `sources_of`, built once in its `OnceLock`) | 33 % | 87 % | T50 | closed |
| ├ `DependencyWalk::finish` (combining the operands' values) | - | 65 % | T50 | closed |
| ├ `Sources::join` (21 `BTreeSet`s extended per operand) | - | 48 % | T50 | closed |
| ├ `DependencyWalk::binary` | - | 39 % | T50 | closed |
| └ `Sources` clone (the value memoized per expression, `WalkScope::memo`) | - | 22 % (first frame) | T50 | closed |

`Ir::check` held 67 % at 3 chains and 4 % at 30 (`CodeWalk::intern_scope`): its share fell, it is linear (phase 2).

## The three largest holders

The plan's peak goes from 33 MiB at 3 chains to 323 MiB at 30. `HeapCounter` counts a process's bytes, not who holds
them, so the holders are named from the walk's tables and the profile, not by a byte count of each (T50 measures the
stage's peak before and after):

| Holder | Why it grows | Closing task | State |
| --- | --- | --- | --- |
| `WalkScope::memo`: a `SourceValue` (21 sets) per expression of the `analog` block | one entry per expression, each holding every source its subtree reads: the param and probe sets of a chain grow along it | T50 | closed |
| `WalkScope::locals`: a `SourceValue` per local, and the copies `Task::Restore` keeps for a block | T47 makes a local of every body `let` read twice: 3 000 locals, each a full set | T50 | closed |
| The value stack and the per-branch `flow`, `charge`, `limits` sets | each operand's value is cloned onto the stack and joined into its parent | T50 | closed |

## Sites for T50

One site, the dependency walk's abstract values (`piperine-ir`, `model/reading/dependencies/`): a value is a fresh
`Sources` of 21 sets, cloned into the memo, onto the stack and into each local, and joined operand by operand. The
three holders are its tables. No other function of the plan is over 3 % at 30 chains.

## Closed (T50)

`Sources` is a shared handle (`Arc<SourceSets>`, copy on write): a clone is a reference count, and a join copies
the sets only when it adds something to sets another value holds (it is skipped when the operand reads nothing new,
and it takes the operand's sets when this value reads nothing). The memo, the value stack, the locals and the copies
`Task::Restore` keeps are references. Same answers: every target of `piperine-ir` and the plan pass unedited, and
`the_dependencies_of_a_long_let_chain_are_those_of_the_scan` holds the walk to a scan of 2 000 links. Plan stage,
before and after back to back: 3 chains 0.017 → 0.009 s (34 → 30 MiB); 10 chains 0.171 → 0.045 s (96 → 43 MiB);
30 chains 0.750 → 0.137 s (323 → 62 MiB). The marginal cost of the plan is now flat (5.1e-5 and 4.6e-5 s per `let`).
