# Digital Performance - Measured Diagnosis

Measured 2026-11-22 on `origin/main` 754784a1 (the hidden known flag in the generated digital code) and,
for comparison, on `origin/feature/explicit-unknowns` 2cd962bd (the flag removed, T31 to T33; B7 still in
progress there). Digital-only designs, no analog unknown anywhere, compiled backend (`rust`), harness in
release (`fat` LTO; the generated design library is built by `rustc -C opt-level=2` either way). Machine:
AMD Ryzen 5 4600H, 12 threads, `clocksource = hpet`, shared with other build lanes (load 10 to 18 for the
whole session): wall times move by up to 2x between runs, so every figure below is the **best** of two to
four runs of the same case (see §7 for how to reproduce). No solver code was changed.

## 1. Verdict

**Piperine's digital engine is 175x (a 64-bit counter) to 560 000x (10 000 flops) slower per clock cycle
than Verilator on the same logic, and it does not scale: the cost per flop grows with the number of flops,
and the memory of a digital-only run grows with its length until it fails.** The generated code is 1 to 8 %
of the time. The rest is the engine's per-call, per-commit and per-microstep machinery, built for exactness
and rewindability of an event-driven mixed-signal instant, never for throughput.

Recommendation, argued in §6: **act now on a small `digital-performance` feature limited to the
scalability defects and the per-call overhead (levers L1 to L3 of §5)**, which are local to
`piperine-digital-solver`, `piperine-abi` and the owner's digital-only path, change no semantics and
promise 10x to 100x+ on the cases measured, and **defer the Verilator-style compiled evaluation of
synchronous domains (L4 to L6) to a later, designed feature**, after `explicit-unknowns` has landed
(it changes the generated code's shape) and after L1 to L3 have shown what the event engine costs when
it is done well.

Four findings, in order of severity:

1. **A digital-only run keeps everything until its end** (§3). With no analog unknown the owner's
   transient takes one step from 0 to the stop time (`protocol/transient.rs:312`, `None => stop_tick`):
   `Digital::advance` runs every instant of the run under the one checkpoint of that step, so the store's
   and the queue's journals (`store.rs:183`, `queue.rs` `Undo::Taken` clones each due list) and every
   observation (`Obs`, a `String` net name and a `Vec<u8>` per change, a `String` instance path per
   commit) are held until the stop, then delivered at once. Measured: 3.7 KiB per cycle for a counter,
   about 1.2 KiB per flop update for 100 flops; 3 M cycles of the counter under an 8 GB cap abort with
   `memory allocation of 1073741824 bytes failed`; an uncapped 20 M-cycle run reached 20 GB in three
   minutes and had to be killed. A host that streams records receives nothing until the run ends. This
   alone rules out long digital runs, whatever the speed.
2. **The reaction path is quadratic in the reactions that fire together** (§2.2, §4): `flops`
   costs 4.6 us per flop update at 100 flops, 14 us at 1000 and 195 us at 10 000 (one clock cycle of
   10 000 flops: 1.9 s). Causes, all in `piperine-digital-solver`: the `HORIZON` fixed point of
   `run_reactions` (`run.rs:699`) calls `earliest_other` (`run.rs:640`) for every reaction against every
   other's commits on every pass (O(J^2) per pass), and re-calls each reaction once more with the capped
   horizon whenever another reaction of the microstep commits before its horizon, which happens at every
   clock edge (the oscillator's next edge and every register's next-microstep commit cap each other), so
   each register's reaction is called more than once per edge, whether or not it reads `HORIZON`; `Queue::push` (`queue.rs:99`) walks
   every pending commit of every due instant to apply transport (C3) on each push, O(pending) per
   commit; `check_canonical` looks a net's layout up with `DigitalPlan::net_layout` (`plan.rs:489`), a
   linear search over every instance's pins, once per applied net.
3. **Every device call costs about 1 to 2 us at best (up to 75 us where finding 2 bites), of which the generated code is a few percent** (§2.1, §4):
   per discrete-function call the solver side computes the cell lengths with `cell_lens` (a walk over
   the shape building a `Vec`) twice, `Handle::eval` twice more, the thunk twice more: six shape walks
   and six `Vec`s for one call; plus a 16-byte-aligned `Vec` per input and per output cell, a
   `Vec<&[u8]>` of each, a seed and a jac `Vec` (empty), a `Vec` of pointers each way, a `Mutex` lock, a
   `catch_unwind`, a `to_vec` of each written value and a `Vec<Out>`. A reaction call adds a clone of
   the instance's pin table, a `Vec<String>` of every pin name, a `Vec<Statement>`, a `Planned` with a
   `Vec<u8>` per commit, a trampoline per commit, then an `Observation::Commit` with a cloned instance
   path per commit and a `Pending` with its own `Vec<u8>` in the queue. 36 to 47 % of all samples end in
   `malloc`/`free`.
4. **Per microstep, the engine walks the whole design** (§2.1): `run_functions` steps through the
   entire levelized order checking a dirty flag per function (`run.rs` `walk`), `fired_reactions`
   (`run.rs:459`) scans every reaction of every instance, and `microsteps` (`instant.rs:166`) scans every
   net for fired and boundary changes. This is cheap per item but it is O(design) per microstep, paid
   even when one net moved; with event-driven calls this costly it is hidden, after L2 it would show.

## 2. Numbers

### 2.1 Throughput

Each case is MSL generated by `crates/piperine-api/tests/digital_bench.rs` on a 100 MHz `Osc` (two
instants per cycle). "Calls/cycle" counts the device calls of one cycle from the design: every `on
<event>` head is a discrete function of its instance (it computes the event's bit) evaluated at both
edges, so a register clocked by `clk.rise()` costs two function calls and one reaction call per cycle; a
definition (`y = ...`) is one function call when its input moved. "ns/call" is the wall of a cycle divided
by its calls (reactions and functions together). Peak memory is the whole process's (`VmHWM`) at the end
of that case's run, and grows with the cycles run (finding 1). Verilator: §4.

| case | calls/cycle (react + fn) | main: cycles/s | main: ns/cycle | main: ns/call | explicit: cycles/s | explicit: ns/cycle | explicit: ns/call | peak MiB (main) | cycles run | Verilator ns/cycle | main / Verilator |
|---|---|---|---|---|---|---|---|---|---|---|---|
| counter64 | 3 + 4 | 95,202 | 10,504 | 1,501 | 94,331 | 10,601 | 1,514 | 743 | 200,000 | 59.9 | 175x |
| fsm | 3 + 4 | 78,082 | 12,807 | 1,830 | 74,438 | 13,434 | 1,919 | 838 | 200,000 | 47.8 | 268x |
| pipeline10 | 13 + 34 | 15,927 | 62,786 | 1,336 | 16,918 | 59,107 | 1,258 | 953 | 50,000 | 42.0 | 1,495x |
| pipeline100 | 103 + 304 | 1,818 | 550,003 | 1,351 | 1,795 | 557,000 | 1,369 | 795 | 5,000 | 76.3 | 7,208x |
| pipeline1000 | 1003 + 3004 | 73 | 13,730,296 | 3,427 | 69 | 14,526,185 | 3,625 | 784 | 500 | 890.1 | 15,426x |
| flops100 | 103 + 204 | 2,176 | 459,466 | 1,497 | 2,035 | 491,307 | 1,600 | 2,357 | 20,000 | 94.5 | 4,862x |
| flops1000 | 1003 + 2004 | 72 | 13,962,779 | 4,643 | 64 | 15,690,053 | 5,218 | 1,163 | 1,000 | 630.1 | 22,160x |
| flops10000 | 10003 + 20004 | 1 | 1,946,752,146 | 64,877 | 0 | 2,253,259,248 | 75,091 | 311 | 20 | 3,460.0 | 562,645x |
| chain10 | 3 + 14 | 47,619 | 21,000 | 1,235 | 48,950 | 20,429 | 1,202 | 382 | 50,000 | 66.8 | 314x |
| chain100 | 3 + 104 | 9,706 | 103,031 | 963 | 9,469 | 105,613 | 987 | 219 | 5,000 | 201.9 | 510x |
| chain1000 | 3 + 1004 | 1,116 | 896,327 | 890 | 1,098 | 910,592 | 904 | 206 | 500 | 1,858.3 | 482x |
| dpwm | 5 + 8 | 28,280 | 35,361 | 2,720 | 29,143 | 34,314 | 2,640 | 1,741 | 200,000 | 68.8 | 514x |

Reading the table:

- **Per call** the engine costs 0.9 to 1.8 us in the cases without many reactions at one edge (counter,
  FSM, chains, small pipelines), 2.7 us in the DPWM (seven to nine commits per edge); at this CPU's 3 to
  4 GHz that is 3 000 to 7 000 machine cycles per call. Verilator spends 0.3 to
  2 ns per flop or per combinational stage of these designs.
- **Scaling, functions**: the chain is linear: its marginal cost is about 0.9 us per definition
  (`chain100` to `chain1000`). Scaling, reactions: the flops are not (finding 2): the per-flop cost
  grows 3x from 100 to 1 000 flops and 14x from 1 000 to 10 000; the pipeline's per-stage cost grows
  2.5x from 100 to 1 000 stages (its stages are registers).
- **Fixed cost per cycle**: about 10 us for the counter, i.e. two instants of seven calls. Verilator's
  fixed cost (its `eval()` scheduling loop, called twice per cycle by the testbench) is 40 to 60 ns.
- **DPWM** (`examples/buck/src/dpwm.msl` verbatim, the `Never` monitor included, 100 MHz): 35 us per
  cycle, 28 000 cycles per second, against 69 ns per cycle in Verilator (500x). The buck's DPWM runs at
  200 MHz: a millisecond of the buck's digital side alone is 200 000 cycles, 7 s of engine time even
  with no analog step at all.
- **Explicit unknowns** (`feature/explicit-unknowns`): within 6 % of `main` on every case but the
  flops (11 to 15 %, from one or two runs each, inside this machine's noise). The hidden known flag costs a few generated instructions per value; the generated code is 1 to
  8 % of the time (§3), so removing the flag cannot move the engine's figures, and does not.
- **Compile time** (not part of the run): 0.1 to 1 s for the small designs once cached, 6 to 13 s for
  10 000 flops; one cold compile of the 10 000-flop design under the heaviest load of the session took
  419 s (not reproduced, not investigated).

### 2.2 Scaling of the reaction path

| flops | ns per flop update (main, best) | growth per 10x flops |
| --- | --- | --- |
| 100 | 4 600 | - |
| 1 000 | 14 000 | 3.0x |
| 10 000 | 195 000 | 13.9x |

The ratio to Verilator per cycle: 100 flops 4 900x, 1 000 flops 22 000x, 10 000 flops 560 000x.

## 3. Profile

`perf` is refused (`perf_event_paranoid = 3`). The profile is gdb stack sampling: the bench runs under
`gdb` (symbols loaded before it starts, `gdb-add-index` on a copy of the binary), a shell loop sends
`SIGUSR1` every 0.1 s, gdb stops on it without passing it on, prints every thread's stack and continues
(`profile/prof.sh`). 805 samples over four cases on `main` (about +-3 points per row). Each sample goes to
the category of its innermost frame that matches one (`profile/split.py`), so a `malloc` reached from
`Queue::take_due` counts as queue; the last row gives the share whose leaf is the allocator, across rows.

| Where (by innermost owner) | counter64 (218) | chain1000 (210) | dpwm (157) | flops1000 (220) |
| --- | --- | --- | --- | --- |
| Generated code (`design::*`, its runtime `rt`) | 2.8 % | 8.1 % | 7.6 % | 0.9 % |
| Per-call marshalling, solver side (`call_function`, `call_reaction`: buffers, pin clones, name `Vec`s) | 23.9 % | 19.5 % | 16.6 % | 9.5 % |
| ABI frame (`Handle::eval`/`react`, thunks, `Mutex`, `catch_unwind`, commit trampolines) | 21.1 % | 21.0 % | 15.9 % | 6.4 % |
| Shape walks per call (`cell_lens`, `validate`) | 10.1 % | 16.7 % | 14.6 % | 7.7 % |
| Scheduler and queue (`Queue::push`/`take_due`, `fired_reactions`, `HORIZON` fixed point, dag walk) | 11.5 % + 4.6 % `run_reactions` | 1.0 % | 7.6 % + 1.9 % | 55.9 % + 2.3 % |
| Commits applied to the store (`apply_due`, `write_net`, `check_canonical`/`net_layout`) | 6.4 % | 8.6 % | 10.2 % | 11.4 % |
| Observations and their delivery (`Obs`, `Delivery::collect`/`flush`, adapter `drain`) | 11.9 % | 21.4 % | 12.7 % | 2.3 % |
| Journal (marks, rewinds, releases of store and queue) | 1.8 % | 3.3 % | 9.6 % | 1.4 % |
| Instant loop and protocol (`microsteps` net scans, `BTreeSet`s, `advance`) | 6.0 % | 0.5 % | 3.2 % | 2.3 % |
| **Leaf in `malloc`/`free`/`realloc`** (spread over the rows above) | **42.7 %** | **35.7 %** | **47.1 %** | **15.9 %** |

In flops1000, `earliest_other` alone is 40.9 % inclusive and `Queue::push` 14.5 % (`Pending::removed_by`
4.5 %).

The time split asked for, folded into five:

| | counter64 | chain1000 | dpwm | flops1000 |
| --- | --- | --- | --- | --- |
| Generated code | 3 % | 8 % | 8 % | 1 % |
| Call protocol (marshalling + ABI frame + shape walks) | 55 % | 57 % | 47 % | 24 % |
| Scheduler and queue | 16 % | 1 % | 10 % | 58 % |
| Commits, observations and records, journal | 20 % | 33 % | 33 % | 15 % |
| Instant loop and owner protocol | 6 % | 1 % | 3 % | 2 % |
| (of all of it, allocation) | 43 % | 36 % | 47 % | 16 % |

## 4. Against Verilator

Verilator 5.043 is installed (oss-cad-suite), so the same designs were built in Verilog and timed directly
(`verilator/gen.py`, `verilator/run.sh`; nothing was installed): `--cc --exe --build -O3 --x-assign fast
--x-initial fast --no-assert`, C++ at `-O2`, single-threaded (no `--threads`), best of three runs of about
a second each. Every register reaches an output, so nothing is optimized away; the 10 000 flops are a
generate loop of 1-bit module instances, not one vector.

What the comparison is and is not:

- **Two-state against four-valued.** Verilator is two-state (`--x-assign fast`); `main`'s values carry
  a known flag. The explicit-unknowns column removes that difference in the generated code and changes
  nothing measurable (§2.1): the gap is not the value model.
- **Clock.** Ours is an `Osc` module in simulated time: each edge is a commit through the event queue,
  an instant with its microsteps, a reaction and its event function. Verilator's testbench toggles `clk`
  in a C++ loop and calls `eval()` twice per cycle: cycle-based, no time wheel, no delay. A Verilog
  `always #5 clk = ~clk` under `--timing` would add Verilator's own timing machinery; it was not
  measured. The clock is 3 of the counter's 7 calls per cycle, so it is part of our fixed cost, not of
  the scaling.
- **Single thread on both sides.**
- **Semantics we keep and Verilator does not**: rewindable instants (the owner protocol's checkpoints),
  observations of every change, transport (C3) per statement, `HORIZON`, `MERGE` commits under unknown
  control, records. Part of that has a real cost; §5 separates what does not need to cost what it does.

Per element, Verilator spends about 0.35 ns per 1-bit flop (`flops10000`), 0.85 ns per registered
32-bit stage with its definition (`pipeline1000`), 1.8 ns per 32-bit combinational stage (`chain1000`),
on a fixed 40 to 60 ns per cycle. These are measured here, on this machine, so no published figure is
used as the reference.

The ratio per cycle is in the table of §2.1: 175x to 270x for a few calls per cycle (counter, FSM), 300x
to 500x for the DPWM and the chains, and 1 500x to 560 000x for the register-heavy cases, growing with
size.

### How far the engine is from Verilator's model

| Verilator | Piperine today |
| --- | --- |
| One static schedule per trigger, computed at compile time | A levelized order of functions (`dag.rs`) walked dynamically per microstep with a dirty flag per function; reactions found per microstep by scanning every instance |
| Whole design fused into a few C++ functions over a flat struct of native integers | One `extern "C"` call per function and per reaction, each through a shape-described frame, byte buffers built per call |
| No per-event bookkeeping: a nonblocking assignment is a store to a shadow variable | Every commit is a heap `Pending` in a `BTreeMap` queue with transport (C3) applied by scanning, observed with `String`s, journaled for rewind |
| Change detection only on triggers (clock edges) | Change tracking on every net, `PREVIOUS` kept, readers dirtied per write |
| Evaluation of comb logic until settled, settled by construction (levelized) | Same idea (levelized, cycles through `RELAX`), but with per-call overhead three orders above the logic's own cost |

The levelized order is there; what separates the two is that our order is interpreted per microstep over
generic, rewindable, observed byte-net machinery, and Verilator's is compiled into straight-line code.
"Ordena em topo order e reavalia até convergir" is what `dag.rs` + `walk` already do; the cache benefit the
user expects needs the second half, the fusion.

## 5. Levers, ranked by expected gain

Estimated, not measured (no solver code changed): each row says what removes which measured share.

| # | Lever | What it removes | Expected gain | Size |
| --- | --- | --- | --- | --- |
| L1 | **Bound a digital-only run's memory**: step a transient with no unknown in bounded windows (an advance to `min(stop, now + window)`, or release the journal between instants when nothing can retake them: with no analog side no instant is ever rewound), and deliver observations as instants finish | Finding 1: the O(run) memory and the end-of-run delivery (6 to 21 % of the time is `Delivery::flush`/`collect` at the end) | Correctness of long runs (from "fails at a few million cycles" to constant memory); 5 to 20 % of time | S |
| L2 | **Remove the quadratic paths**: index pending commits by `(writer, statement)` for C3 instead of scanning; precompute each net's layout at bind; compute the `HORIZON` caps in one pass (sort the others' earliest dues once) and re-call only reactions whose shape reads `HORIZON`; name observations by `NetId`, not by a name scan (`adapters.rs:273` scans every net name per fired event) | Finding 2: 58 % of flops1000, all the super-linear growth | 3x at 1 000 flops, 20x to 60x at 10 000, and the per-flop cost flat in size | S to M |
| L3 | **An allocation-free call path**: cell lengths and offsets computed once at bind (no `cell_lens` per call, no per-call validation of a shape that bind already validated); per-instance input/output buffers reused, or pointers straight into the store (it is already 16-byte aligned); no pin-table clone, no pin-name `Vec<String>`; commits written into a reused arena; observations only for nets someone watches (probes, records, the analog boundary), by id; the `Mutex` and `catch_unwind` per call reconsidered (one guard per instant) | Finding 3: the 47 to 57 % call protocol and most of the 36 to 47 % allocation | 5x to 10x on every case (from 1 to 2.7 us per call to a few hundred ns) | M |
| L4 | **Per-microstep work proportional to activity**: a worklist of dirty functions in level order instead of walking the whole order; reactions found from the fired event nets' readers instead of scanning every instance; a changed-net list instead of a scan of every net | Finding 4 (small today, dominant after L2 and L3 for large sparse designs) | 1x today; up to 10x for large designs with little activity per edge | S |
| L5 | **Static scheduling of synchronous domains + fusion (the Verilator model)**: at elaboration, recognize the reactions of one clock edge that only read registered state and commit at the next microstep with no delay; compile the domain into one generated function over a flat state struct (two-phase: compute every next value, then commit), followed by its levelized definitions as straight-line code; the engine calls it once per edge and sees one device with one commit list (or none, when nothing outside watches) | The per-call cost itself, the queue for intra-domain commits, the per-net observation | 20x to 100x beyond L1 to L4 for register-heavy designs: the remaining gap to Verilator | L (IR, transpile, ABI: a domain kernel; exactness against the event engine as oracle) |
| L6 | **Change tracking vs full re-evaluation per domain**: once L5 exists, a domain whose state mostly moves every cycle (datapaths, pipelines) re-evaluates in full; a sparse one (FSMs, control) keeps event-driven tracking. A per-domain choice, measured | Wasted re-evaluation or wasted tracking | 1x to 3x per domain | M, after L5 |
| L7 | **Per-instant parallel partitions**: the functions of one level and the reactions of one microstep are independent by construction (R2: one snapshot) and could run in parallel | Wall per instant on many cores | Negative today: a call costs 2 us and an instant has a handful of calls, so thread handoff (1 to 10 us) is larger than the work. Worth it only after L5, on domains of thousands of flops, with coarse partitions (Verilator's `--threads` needs large designs to gain too) | L, after L5 |

Change tracking vs full re-eval today: our engine already does change tracking (a function runs only when
a read moved); its cost is per call, not per check, so tracking is not what is slow. Full re-evaluation
becomes the better choice only when a call costs a few nanoseconds, i.e. after L5.

## 6. Act now or later

**Now: L1, L2 (and L4 with them, it is small), then L3**, as one `digital-performance` feature. Reasons:

- L1 is a defect, not an optimization: a long digital-only run cannot complete, and the user's stated
  target is big circuits that are mostly digital. Every other lever is moot while memory grows with time.
- L2 is a defect for the same target: 10 000 flops on one clock cost 2 s per cycle today, and the
  growth is super-linear, so "big" is exactly where it breaks.
- L1 to L4 stay inside `piperine-digital-solver`, `piperine-abi`'s caller/thunk and the owner's
  digital-only stepping; they change no semantics and no generated code, and the existing digital tests
  plus the buck are their oracle. They also help the mixed buck: its instant run at every accepted step
  was 11 % of a transient step (`transient-performance` diagnosis §3), all of it this machinery.
- Expected outcome: 10x to 100x on the measured cases, flat per-flop cost, constant memory. That still
  leaves us roughly 20x to 100x behind Verilator on register-heavy logic, which is the honest boundary of an
  event-driven engine with a call per process.

**Later: L5 and L6 (the Verilator model), then L7.** Reasons:

- L5 is a design feature: it needs the elaborator or the plan to identify synchronous domains, a new
  kind of generated kernel, and an ABI contract for it, plus the event engine kept as its exactness
  oracle (records, `HORIZON`, transport and unknown merges must give the same observations).
- `explicit-unknowns` is still in flight and changes the generated digital code; fusion written against
  `main` would be written twice.
- Its gain can only be judged once L3 has shown what an event-driven call costs when done well: if a
  call drops to ~100 ns, a 1 000-flop domain is 100 us per cycle, and whether that is enough depends on
  the sizes the user actually simulates, which this diagnosis does not know.
- L7 is last: parallelism multiplies whatever per-instant cost exists; today that cost is overhead.

## 7. Reproducing

```sh
# Piperine (release; one case: DIGITAL_BENCH=<prefix>; cycles: DIGITAL_BENCH_CYCLES=<n>)
cargo test --release -p piperine-api --test digital_bench -- --nocapture
# Verilator twins (needs verilator and a C++ compiler on PATH; installs nothing)
.specs/features/digital-performance/verilator/run.sh /var/tmp/<work>
# Profile one case (gdb; ~220 samples at 0.1 s)
cp target/release/deps/digital_bench-<hash> /tmp/b && gdb-add-index /tmp/b
DIGITAL_BENCH=counter DIGITAL_BENCH_CYCLES=2000000 .specs/features/digital-performance/profile/prof.sh 220 raw.txt /tmp/b --nocapture
.specs/features/digital-performance/profile/fold.sh raw.txt > fold.txt
python3 .specs/features/digital-performance/profile/split.py fold.txt
.specs/features/digital-performance/profile/incl.sh fold.txt | head -60
```

Cap the memory (`ulimit -v`) of any long run: finding 1 makes it grow by kilobytes per cycle.
The explicit-unknowns column came from a detached worktree of `origin/feature/explicit-unknowns` at
2cd962bd with the same bench file, the FSM's `phase.known_or(Phase::Idle)` and `ticks.known_or(0)`
written `phase` and `ticks` (the explicit model has no `known_or` there); the worktree was removed after.


## Baseline, before the feature's work (2026-12-07 and 2026-12-08)

The first run of the bench of record (`digital_bench`), pre-ABI: `feature/digital-performance-refine` at the
bench commit, which is `main` at `35fdcf76e` without `device-abi-simplification` (a second baseline follows the
ABI merge; `baseline.md`). The tree is the engine as it is: no work of this feature is in it. No gate is expected to pass.

**Machine.** 13th Gen Intel(R) Core(TM) i5-13420H, 12 logical cores, 7.5 GB RAM, no swap beyond the 4 GiB
of the memory scope; load average 0.7 before the run, the bench alone. Verilator 5.032 (`-O3`, `--unroll-count 1000000`
for the 10 000 and 100 000 twins), gdb 16.3. Release build, `rustc` from the pinned toolchain, one cache of compiled libraries.

**Table** (`ours` is the best of three runs when a run takes under 10 s, else one run; `ratio` is ours over Verilator per cycle; peak is the process's resident peak over the case's first open and run; compile is `Session::open`, a cache hit for a case the budget probe had already compiled).

| case | cycles | ours_ns_per_cycle | ours_ns_per_call | verilator_ns_per_cycle | ratio | peak_mib | compile_s |
|---|---|---|---|---|---|---|---|
| counter64 | 200000 | 5822 | 832 | 31.7 | 183.65 | 776 | 0.05 |
| fsm | 200000 | 6731 | 962 | 32.4 | 207.75 | 906 | 0.05 |
| dpwm | 200000 | 18993 | 1461 | 33.9 | 560.25 | 1857 | 0.05 |
| sparse10000 | 2000 | 1330211 | 190030 | n/a | n/a | 578 | 34.46 |
| pipeline100_require | 5000 | 516160 | 1268 | 135.5 | 3809.30 | 1431 | 0.06 |
| flops100 | 20000 | 256605 | 836 | 44.9 | 5715.03 | 2557 | 0.06 |
| flops1000 | 1000 | 7703311 | 2562 | 278.5 | 27660.01 | 1568 | 0.22 |
| flops10000 | 20 | 910255567 | 30335 | 2023.9 | 449753.23 | 366 | 32.89 |
| pipeline10 | 50000 | 33928 | 722 | 34.2 | 992.04 | 1415 | 0.05 |
| pipeline100 | 5000 | 333267 | 819 | 49.2 | 6773.71 | 1301 | 0.06 |
| pipeline1000 | 500 | 9025449 | 2252 | 310.0 | 29114.35 | 1288 | 0.28 |
| pipeline10000 | 20 | 1168374908 | 29204 | 2051.3 | 569577.78 | 503 | 42.85 |
| chain10 | 50000 | 10551 | 621 | 32.6 | 323.66 | 960 | 0.05 |
| chain100 | 5000 | 52556 | 491 | 71.3 | 737.11 | 805 | 0.06 |
| chain1000 | 500 | 462041 | 459 | 659.8 | 700.27 | 760 | 0.26 |
| chain10000 | 20 | 9071342 | 906 | 6557.5 | 1383.35 | 310 | 37.11 |

Verilator only: `flops100000` 20955.5 ns/cycle. The twin of `pipeline100000` and of `chain100000` did not build inside 30 minutes in a 4.5 GB scope (`SKIPPED (twin build)`).

**Slopes** (log-log, least squares over the sizes that ran): flops ours 1.775, Verilator 0.887; pipeline ours 1.504, Verilator 0.613; chain ours 0.975, Verilator 0.788.

**Gates as printed** (`GATE` lines of the run; no gate passes but the last):
`DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 FAIL` (35.5 times); `DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 FAIL` (2.71 times); `DP-P2.3 flops100000 SKIPPED (budget)`;
`DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 FAIL` (228 times); `DP-P5.11` ratio(N)/ratio(100): flops 1000 4.84 FAIL, flops 10000 78.7 FAIL, pipeline 1000 4.30 FAIL, pipeline 10000 84.1 FAIL, chain 1000 0.95 PASS, chain 10000 1.88 FAIL (the 100 000 sizes SKIPPED);
`DP-P1.1 counter64 20 000 000 cycles under ulimit -v 2 GiB FAIL` (the capped child dies);
`DP-P1.2`: peak growth 770.5 MiB for 180 000 more cycles of `counter64`, 4 489 bytes per cycle (gate at 2 000 000 and 20 000 000 cycles is `SKIPPED`: at this rate 2 000 000 cycles hold 9 GB, more than the machine);
`DP-P1.3`: 1 220 MiB for 900 more cycles of `flops1000`, 1 422 bytes per flop update (the long run `SKIPPED`: 1.4 GB per 1 000 cycles, 14 GB for 10 000);
`DP-P3.3 allocations per device call`: counter64 25.57, dpwm 34.40 (bound 0.01) FAIL. `DP-P3.1`, `DP-P3.2` and `DP-P5.12` are the `PRINT` lines of the table above (`baseline_ns/cycle` is `baseline.tsv`). `DP-P5.14` and `DP-P6.4` SKIPPED (fusion and modes are not built).

**SKIPPED and failed.**

| Case | Result | Reason |
| ---- | ------ | ------ |
| flops100000 (ours) | SKIPPED (budget) | the budget probe (1 and 3 cycles) did not finish inside the 2400 s hard limit (rc 124); peak RSS about 0.9 GB, so not memory |
| chain100000 (ours) | SKIPPED (budget) | same: no figure in 2400 s |
| pipeline100000 (ours) | SKIPPED (budget) | not run, by the user's skip rule: pipeline10000 takes 1.17 s per cycle and grows superlinearly, extrapolated over budget |
| pipeline100000, chain100000 (Verilator) | SKIPPED (twin build) | `verilator_bin` and `cc1plus` at 1.8 to 4.6 GB did not finish in 30 minutes |
| flops100000 (Verilator) | ran | 20 955.5 ns/cycle |
| flops10000, pipeline10000, chain10000 (Verilator) | ran | first attempt failed, `Loop unrolling took too long`; fixed by `--unroll-count 1000000 --unroll-stmts 100000000` in `run.sh` |
| DP-P1.1, DP-P1.2 and DP-P1.3 long runs | FAIL / SKIPPED | memory grows 4.5 KB per cycle; 20 000 000 cycles would need 90 GB |

No case was over the 600 s budget by estimate below 100 000 elements; `flops10000` takes 16.7 s of run and 31 s to open, `pipeline10000` 21 s and 41 s.

**What is surprising.**

- The cost per cycle of `counter64`, with a single counter, is 5 800 ns (7 calls, 830 ns per call) against Verilator's 31.6 ns: 184 times.
- `flops` is the worst series: 1.78 in the exponent against Verilator's 0.89; `flops10000` takes 0.9 s per cycle, 450 000 times Verilator's twin (which packs the flops, D5).
- `chain` is already near linear (0.975), so the trend gate holds from 100 to 1 000 and is only off at 10 000 (1.88); its 8 to 9 ms per cycle at 10 000 is cheap and so the lever is not there.
- `sparse10000`: 10 000 flops whose clock never moves cost 1.33 ms per cycle, 228 times the counter alone: the engine's work is not proportional to activity today (DP-P4).
- Memory: every case's peak is dominated by the journals (775 MiB for 200 000 cycles of a counter); `flops100` at 20 000 cycles peaks at 2.5 GB.
- Run to run, `flops10000` varied from 834 ms to 910 ms per cycle on this machine.
- The `Session::open` of a 10 000 element design takes 31 to 43 s; for 100 000 it did not finish a probe in 40 minutes, so the front end, `Dag::build` or the bind is the first thing a 100 000 case meets (risk R8).


## Baseline, after the device ABI (2026-12-08, post-ABI)

The second baseline of the feature (`baseline.md` promised it): `feature/digital-performance-refine` at the merge of
`main` at `87f131f42` (`device-abi-simplification` merged), before any work of this feature's Phase 2. Same machine as
above (i5-13420H, 7.5 GB, load average about 1 before the run, the bench alone); one release run of the timed target
(`DIGITAL_BENCH=counter64,fsm,dpwm,sparse10000,pipeline,flops,chain`, the 100 000 cases not selected), **one run per case**
(the pre-ABI column of the short cases is the best of three, so a few percent either way is run to run noise: `flops10000`
alone varied from 834 ms to 910 ms before). The Verilator twins were **not rebuilt**: the Verilator figures are the pre-ABI
ones above, reused, and `ratio to Verilator` is ours post-ABI over that figure. The heap target ran in short mode only.

**Table** (`ratio post/pre` is post-ABI ns/cycle over pre-ABI ns/cycle: below 1 is faster; peak is the process's resident peak over the case):

| case | cycles | pre ns/cycle | post ns/cycle | ratio post/pre | pre ns/call | post ns/call | pre peak MiB | post peak MiB | verilator ns/cycle (pre run) | ratio to Verilator | compile_s |
|---|---|---|---|---|---|---|---|---|---|---|---|
| counter64 | 200000 | 5822 | 5267 | 0.905 | 832 | 752 | 776 | 777 | 31.7 | 166.2 | 2.42 |
| fsm | 200000 | 6731 | 5967 | 0.886 | 962 | 852 | 906 | 913 | 32.4 | 184.2 | 0.57 |
| dpwm | 200000 | 18993 | 15188 | 0.800 | 1461 | 1168 | 1857 | 1849 | 33.9 | 448.0 | 0.80 |
| sparse10000 | 2000 | 1330211 | 1670292 | 1.256 | 190030 | 238613 | 578 | 573 | n/a | n/a | 44.23 |
| pipeline100_require | 5000 | 516160 | 483846 | 0.937 | 1268 | 1189 | 1431 | 1424 | 135.5 | 3570.8 | 0.72 |
| flops100 | 20000 | 256605 | 245639 | 0.957 | 836 | 800 | 2557 | 2557 | 44.9 | 5470.8 | 0.70 |
| flops1000 | 1000 | 7703311 | 7756329 | 1.007 | 2562 | 2579 | 1568 | 1569 | 278.5 | 27850.4 | 1.05 |
| flops10000 | 20 | 910255567 | 1004265475 | 1.103 | 30335 | 33468 | 366 | 815 | 2023.9 | 496203.1 | 44.45 |
| pipeline10 | 50000 | 33928 | 29181 | 0.860 | 722 | 621 | 1415 | 1418 | 34.2 | 853.2 | 0.68 |
| pipeline100 | 5000 | 333267 | 302548 | 0.908 | 819 | 743 | 1301 | 1304 | 49.2 | 6149.3 | 0.72 |
| pipeline1000 | 500 | 9025449 | 9063725 | 1.004 | 2252 | 2262 | 1288 | 1295 | 310.0 | 29237.8 | 1.49 |
| pipeline10000 | 20 | 1168374908 | 1172802036 | 1.004 | 29204 | 29315 | 503 | 925 | 2051.3 | 571736.0 | 76.38 |
| chain10 | 50000 | 10551 | 9105 | 0.863 | 621 | 536 | 960 | 963 | 32.6 | 279.3 | 0.68 |
| chain100 | 5000 | 52556 | 44251 | 0.842 | 491 | 414 | 805 | 809 | 71.3 | 620.6 | 0.70 |
| chain1000 | 500 | 462041 | 423614 | 0.917 | 459 | 421 | 760 | 764 | 659.8 | 642.0 | 1.42 |
| chain10000 | 20 | 9071342 | 10749970 | 1.185 | 906 | 1074 | 310 | 721 | 6557.5 | 1639.3 | 71.24 |

**Slopes** (log-log): flops ours 1.806 (pre-ABI 1.775), pipeline 1.529 (1.504), chain 1.020 (0.975); Verilator's are the pre-ABI ones (0.887, 0.613, 0.788).

**Reading.** The ABI changed no order of magnitude: every case is within -20 % to +26 % of its pre-ABI figure and the slopes
moved by at most 0.05. The small cases (`counter64`, `fsm`, `dpwm`, `pipeline10`, `pipeline100`, `chain10` to `chain1000`) are 6 to 20 %
faster per cycle and per call; `flops10000`, `chain10000` and `sparse10000` are 10 to 26 % slower, in the spread this machine
shows between runs of those long cases. Peak memory is the same (the journals dominate). No gate moved: the quadratic paths,
the unbounded memory and the allocations per call are the pre-ABI problems.

**Heap target, short mode** (`cargo test --release -p piperine-api --test digital_bench_heap -- --nocapture`, `DIGITAL_BENCH_LONG` off):

```
PRINT DP-P1.2 counter64 cycles=20000..200000 peak_low_bytes=44685 peak_high_bytes=9391 bytes_per_cycle_and_element=0.0
GATE DP-P1.2 counter64 peak(200000)-peak(20000) = 0.0 MiB <= 16 MiB SKIPPED (long runs off: DIGITAL_BENCH_LONG=1)
GATE DP-P3.3 counter64 allocations/call = 25.7143 < 0.01 FAIL
PRINT DP-P1.3 flops1000 cycles=100..1000 peak_low_bytes=1888648 peak_high_bytes=1888648 bytes_per_cycle_and_element=0.0
GATE DP-P1.3 flops1000 peak(1000)-peak(100) = 0.0 MiB <= 16 MiB SKIPPED (long runs off: DIGITAL_BENCH_LONG=1)
GATE DP-P3.3 dpwm allocations/call = 32.3198 < 0.01 FAIL
```

Allocations per device call: `counter64` 25.71 (pre-ABI 25.57), `dpwm` 32.32 (pre-ABI 34.40); bound 0.01. The short mode does not judge the
growth gates (`SKIPPED`); the peak figures it prints (0.0 MiB) are not a measure of growth. The growth figures of DP-P1 come from the long run (T15).

**Gates as printed** (timed run; the Verilator-dependent gates are `SKIPPED (no verilator)` because the twins were not rebuilt):
`DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 FAIL`; `DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 FAIL`; `DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 FAIL`;
`DP-P2.3` and the 100 000 sizes of `DP-P5.11` `SKIPPED (not selected)`; `DP-P5.11` at 1 000 and 10 000 `SKIPPED (no verilator)`; `DP-P1.1`, `DP-P1.2`, `DP-P1.3`, `DP-P3.3` `SKIPPED (judged by the long or heap target)`; `DP-P5.14`, `DP-P6.4` `SKIPPED (not built)`.

## DP-P1 measured (T15, 2026-12-08)

Release, `CARGO_BUILD_JOBS=1`, each target alone, no Verilator.

```
GATE DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes with probe = cycles PASS
GATE DP-P1.2 counter64 peak(20000000)-peak(2000000) = 0.0 MiB <= 16 MiB PASS
GATE DP-P1.3 flops1000 peak(10000)-peak(1000) = 0.0 MiB <= 16 MiB PASS
PRINT DP-P1.2 counter64 cycles=2000000..20000000 peak_low_bytes=44757 peak_high_bytes=10057
PRINT DP-P1.3 flops1000 cycles=1000..10000 peak_low_bytes=1888720 peak_high_bytes=1888720
PRINT DP-P1.files counter64 cycles=2000000..20000000 peak_low_bytes=26055 peak_high_bytes=26055 growth_mib=0.0
```

With both files named (`table_file`, `record_file`, T70) `counter64` at 2 000 000 and 20 000 000 cycles peaks at the same 26 055 live bytes, and the table file's last row is the probe, equal to the cycles.

| Case, metric | Post-ABI baseline | Now | Factor |
| --- | --- | --- | --- |
| counter64, peak at 20 M cycles (heap target) | grows 4 489 B/cycle, 20 M cycles needs 90 GB | flat, 0.0 MiB growth | bounded |
| counter64, ns/cycle (200 000 cycles) | 5 267 | 4 587 | 1.15x |
| counter64, calls/cycle | 7 | 7 | 1.0x |
| flops1000, peak growth 1 000 to 10 000 cycles | 14 GB extrapolated | 0.0 MiB | bounded |

Not met by DP-P1: `GATE DP-P3.3` still fails (counter64 25.71 and dpwm 32.32 allocations per device call), which is the work of DP-P3, not DP-P1.


## DP-P2, task by task (2026-12-08)

### T16: the `HORIZON` fixed point re-calls only its readers; what `jump_step` proved

`jump_step.rs` asserted `ReactionCounts::of("recorder") >= 2`, "the instant ran again after the rejection", and saw 2 before
T16 and 1 after. A temporary trace of every reaction call, every planned step and every restore (removed) shows the run:
the first step is planned `0 -> 8e-4` (the sampler reads a continuous pin, so the instant at 8e-4 is a landing and the
digital side stops before it, ABI Annex D "a transient step"), the attempt is rejected and retaken six times (`0 -> 1.25e-4`
down to `0 -> 3.8e-6`), and no instant runs during any of them. The instant at 8e-4 runs once, after the step to it is
accepted: one call of the sampler, one of the recorder. Before T16 the recorder was called a second time **inside that same
instant**, by the `HORIZON` fixed point (the sampler's commit due at 8e-4 cut the recorder's horizon although it does not
read `HORIZON`). So the old `>= 2` never proved a re-run after a rejection; the spec requires none for a landing. The test is
now `the_landing_instant_of_a_rejected_step_runs_once_after_the_accept` (sampler 1, recorder 1, the eight records once), and
the run-ahead case it was named for has its own test in the same target,
`an_instant_run_ahead_of_a_rejected_step_is_undone_and_runs_again` (a recorder alone at 2e-4, no landing: run ahead in the
rejected first attempt to 1e-3, undone, run again; exactly 2 calls, the eight records once). `host_surface.rs`
`records_of_an_undone_instant_do_not_reach_the_sink` is that same scenario and is pinned to exactly 2. transient-performance
C17 and C38 now cite the two tests.

### T17: transport per target

`PendingByTarget` keeps, per `(net, element)`, the due instant and order number of each pending commit; `by_due` keeps each
instant's commits in a map by order number, so a list keeps the order its commits were pushed in (the C2 tie-break) while
transport removes one by its number. A push examines the pending commits of its own target only
(`Queue::visited_by_last_push`). Indexing the due lists by target (the design's wording) was not enough: every flop's
commit of one edge is due at the same instant, so scanning that list would stay O(J) per push. `take_due` moves the list
when no mark is open; under a mark the journal keeps the list and the caller gets a copy, as before (the digital-only
runs of the bench hold no mark since DP-P1).

## Profile after T18 (2026-12-08)

`perf record -g --call-graph dwarf,16384 -F 199` on the release bench binary of T18 (`0d0cdaa5a`), one case at a time,
alone: `flops1000` at 3 000 cycles (4.30 ms/cycle) and `flops10000` at 20 cycles (563 ms/cycle). Only the samples of the
test thread inside the run window are counted (the front end of `flops10000` takes 35 s before it and is left out).
Each sample goes to the stage of its innermost frame that names one (an allocator or `libc` leaf goes to its caller's
stage); ns/cycle is the share times the case's ns/cycle. 2 497 and 1 990 samples.

| Stage | flops1000 share | ns/cycle | flops10000 share | ns/cycle | growth 1000 → 10000 | Removed by |
| --- | --- | --- | --- | --- | --- | --- |
| Observations: the crossing check of `DigitalSide::drain` (`plan().nets.iter().any(\|n\| n.name == net && n.crossing)`, every net name compared per firing) | 60.2 % | 2 588 000 | 91.4 % | 514 244 000 | 199x | T19 (the crossing flag read by id) |
| Observations: sort, building, sink delivery | 4.9 % | 210 000 | 0.8 % | 3 960 000 | 19x | T19, T20 |
| Calling reactions and functions (caller path, frames, lens, allocations) | 15.0 % | 646 000 | 2.3 % | 12 729 000 | 20x | DP-P3 (T23 to T33) |
| Firing events, finding readers | 3.1 % | 133 000 | 0.7 % | 3 677 000 | 28x | DP-P4 (T35) |
| Applying and settling commits | 2.8 % | 122 000 | 0.3 % | 1 697 000 | 14x | T18 done; the rest is the store's journal and writes |
| Runtime inside the generated device code | 2.4 % | 105 000 | 0.6 % | 3 111 000 | 30x | DP-P5 (fusion) |
| Event queue (push, take_due, transport) | 2.1 % | 90 000 | 0.5 % | 2 829 000 | 32x | T17 done |
| Instant loop and protocol (self) | 2.2 % | 93 000 | 0.3 % | 1 697 000 | 18x | DP-P4 |
| Host side (recorder, probe) | 1.5 % | 65 000 | 0.1 % | 283 000 | 4x | none needed |
| Scanning nets and functions (self) | 0.6 % | 28 000 | 0.1 % | 283 000 | 10x | DP-P4 (T34, T36) |
| Other (`[unknown]` leaves without a caller, the allocator) | 6.9 % | 296 000 | 3.5 % | 19 800 000 | 67x | (unattributed) |

**Reading.** One cost is the quadratic one: the crossing check of the solver's adapter, a scan of every net's name for
every firing drained (every flop's edge fires), 60 % of `flops1000` and 91 % of `flops10000`, growing 199x for 10x the
flops. T19 removes it (`DigitalSolverAdapter::drain` reads the crossing flag by the net's id). What is left after it is
about 1.6 µs per flop at 1 000 and 4.6 µs per flop at 10 000; its stages each grow 14x to 32x for 10x the flops, which
is the call path (DP-P3), the walks (DP-P4) and the cache of a ten-times larger state, with no single dominant stage.
The front end of `flops10000` (35 s, three passes of `Design::impls_of` in the type check) is compile time, not cost per
cycle, and no task of this plan covers it.

### T19: observations by id

The engine's buffer holds `ObservedEvent` (net ids, instance positions); `ObservationNames`, built once at bind, names
an event where it leaves the engine (`drain`, `list`, and the solver's adapter through `drain_events`), and the
adapter reads the crossing flag by the firing's net id: the scan of every net name per firing (the profile above) is
gone. A record is held by its instance and pin, not by a net id as design.md §5 writes: its stream path is
`instance.pin`, which no net id gives.

### T20: the sort of a microstep by rank

`NameRanks` (plan.rs), computed once at bind, ranks every net name, instance path and stream path `instance.pin` in
text order (equal texts share a rank). `ObservationOrder` compares (kind, rank, statement); a change of an element of
an array net has no rank and compares by its text `name[element]`, built for that comparison only, so the order is the
order of the names for every name.

## DP-P2 measured (T22, 2026-12-08)

`DIGITAL_BENCH_GATE=1 cargo test --release -p piperine-api --test digital_bench -- --nocapture` at `a3c72db98` (T21), alone,
`CARGO_BUILD_JOBS=1`. The gate lines of DP-P2 (DP-P2.9 moved to `device-plugins`, R16):

```
GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 FAIL
GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS
GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (front end, compile time)
```

DP-P2.1 FAIL: 33 581 928 ns/cycle at 10 000 flops is 3 358 ns/flop, against 138 843 ns/cycle at 100 flops, 1 388 ns/flop:
2.42x, bound 1.5x (the bound is not moved). DP-P2.2 PASS: 2 513 343 ns/cycle at 1 000 stages is 2 513 ns/stage, against
188 434 / 100 = 1 884 ns/stage at 100: 1.33x. DP-P2.3: `DIGITAL_BENCH_HEAVY=1 DIGITAL_BENCH=flops100000` alone ran 72 minutes
(1 h 12 min of CPU, 1 GB resident) without reaching its first cycle and was stopped by the coordinator; the front end is
quadratic at this size (`Design::impls_of`, 35 s at 10 000, "Profile after T18"), a compile-time cost this feature does not cover.
The case is SKIPPED, not passed. The release compile of the bench test is the one that was OOM-killed twice under
`piperine-lowmem.sh` (swap 0), not a case; it builds under a bare `systemd-run` scope with 4 GB of swap.

| Case | ours ns/cycle | Verilator ns/cycle (baseline.tsv) | ratio | ours ns/element | Verilator ns/element |
| --- | --- | --- | --- | --- | --- |
| flops100 | 138 843 | 44.9 | 3 092x | 1 388 | 0.449 |
| flops1000 | 1 610 077 | 278.5 | 5 781x | 1 610 | 0.279 |
| flops10000 | 33 581 928 | 2 023.9 | 16 592x | 3 358 | 0.202 |
| pipeline100 | 188 434 | 49.2 | 3 830x | 1 884 | 0.492 |
| pipeline1000 | 2 513 343 | 310.0 | 8 108x | 2 513 | 0.310 |
| pipeline10000 | 44 244 109 | 2 051.3 | 21 568x | 4 424 | 0.205 |
| chain1000 | 506 546 | 659.8 | 768x | 507 | 0.660 |
| counter64 | 4 094 | 31.7 | 129x | | |
| fsm | 4 630 | 32.4 | 143x | | |
| dpwm | 10 208 | 33.9 | 301x | | |

Slopes (log-log, ours against Verilator): flops 1.192 against 0.828; pipeline 1.106 against 0.613; chain 1.036 against 0.787.
Other gate lines of the same run, for the owners: DP-P4.1 sparse10000 FAIL; DP-P5.11 FAIL for flops1000 (1.87), flops10000 (5.35),
pipeline1000 (2.11), pipeline10000 (5.66), chain10000 (3.07), PASS chain1000 (1.39). The ratio at 10 000 elements is dominated by what
the profile names: the call path (DP-P3), the walks (DP-P4) and the cache of a larger state.

## Profile after T29 (2026-12-08)

`perf record -g --call-graph dwarf -F 499` on the release bench binary of T29 (`c6f157d70`), one case at a time, alone,
inside a `systemd-run` scope of 4 500 MB: `counter64` and `dpwm` at 200 000 cycles (2 827 and 6 856 ns/cycle under perf),
`flops1000` at 3 000 cycles (1 195 195 ns/cycle) and `flops10000` at 100 cycles (24 913 455 ns/cycle). Only the samples of
the test thread under `TransientSolver::run_protocol` are counted: compile, bind and Verilator are left out (732, 1 787,
4 942 and 3 790 samples). Each sample goes to the stage of its innermost frame that names one; an allocator leaf
(`malloc`, `free`, `realloc`, `finish_grow`) is its own stage, and a frame of the device library (thunk, lens,
generated body) is "device side". The shares are those of that attribution (a stage holds its own time and that of the
frames under it that name no other stage); ns/cycle is the share times the case's ns/cycle.

| Stage | counter64 share | ns/cycle | dpwm share | ns/cycle | flops1000 share | ns/cycle | flops10000 share | ns/cycle | growth 1000 → 10000 | Removed by |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Calling, engine side: `FunctionRun::call_function`, `ReactionRun::call_reaction`, `CellReader::{fill, fill_reads, in_place}`, the commit check | 22.0 % | 622 | 23.2 % | 1 591 | 30.5 % | 364 534 | 35.8 % | 8 919 017 | 24x | not covered (DP-P3's call path ends at T29); fusion (DP-P5) |
| Calling, host ABI caller (call objects, checks, the lock) | 1.0 % | 28 | 1.6 % | 110 | 1.8 % | 21 514 | 0.7 % | 174 394 | 8x | T23 to T25 done; no lock is visible |
| Device side (thunk, lens, generated body and runtime) | 6.0 % | 170 | 5.8 % | 398 | 9.3 % | 111 153 | 10.4 % | 2 590 999 | 23x | fusion (DP-P5) |
| Allocator (`malloc`, `free`, `realloc`) | 17.8 % | 503 | 20.4 % | 1 399 | 16.9 % | 201 988 | 15.3 % | 3 811 759 | 19x | by site, below: T30 to T32, T34, T36; the queue's not covered |
| Host: observation delivery (`DigitalSolverAdapter::drain`, `SinkDelivery::flush`, `RecordDelivery`, `Streams::record`) | 13.5 % | 382 | 15.3 % | 1 049 | 7.9 % | 94 420 | 4.1 % | 1 021 452 | 11x | T31, T32 (a sink reads only what it prints) |
| The clock edge and the queue (`Queue::push`, `PendingByTarget::add` and its SipHash `HashMap`, the `BTreeMap`s) | 10.7 % | 302 | 12.5 % | 857 | 7.9 % | 94 420 | 6.9 % | 1 719 028 | 18x | not covered |
| Applying and settling commits (`apply_due`, `write_net`, `Store::{write, journal_net}`) | 8.9 % | 252 | 5.9 % | 405 | 5.0 % | 59 760 | 6.0 % | 1 494 807 | 25x | T36 in part (the settle reads the change list); the writes stay |
| Firing events and finding readers (`Firing::fired_into`, `fire_net`) | 3.8 % | 107 | 2.2 % | 151 | 6.3 % | 75 297 | 10.6 % | 2 640 826 | 35x | T35 |
| Scans of nets and functions (`ReactionRun::run` over the jobs, `FunctionRun::walk`) | 6.4 % | 181 | 4.0 % | 274 | 3.7 % | 44 222 | 3.1 % | 772 317 | 17x | T34, T36 |
| Instant loop and protocol (`EngineDigital::microsteps` self, `mark`, `release`) | 6.6 % | 187 | 4.3 % | 295 | 5.0 % | 59 760 | 3.7 % | 921 798 | 15x | T34, T36 in part |
| Observations (`ObservationBuffer::flush`, `ObservationNames::text`, the sort) | 1.8 % | 51 | 2.1 % | 144 | 4.1 % | 49 003 | 2.1 % | 523 183 | 11x | T30 |
| Host side, the rest (solver owner, api) | 1.6 % | 45 | 2.7 % | 185 | 1.6 % | 19 123 | 1.3 % | 323 875 | 17x | none needed |
| Other | 0.0 % | 0 | 0.0 % | 0 | 0.0 % | 0 | 0.0 % | 0 | | |

No sample falls in a `pthread_mutex` or `futex` frame in the run window: the locks of the call path are gone from the
profile.

Top ten functions by exclusive share (first named frame of the sample):

| flops1000 | | flops10000 | |
| --- | --- | --- | --- |
| `FunctionRun::call_function` | 16.9 % | `FunctionRun::call_function` | 16.2 % |
| `malloc` | 10.8 % | `Firing::fired_into` | 10.2 % |
| `Firing::fired_into` | 5.9 % | `malloc` | 9.7 % |
| `free` | 5.4 % | `ReactionRun::call_reaction` | 7.1 % |
| `DigitalSolverAdapter::drain` | 4.8 % | `free` | 5.1 % |
| `ReactionRun::call_reaction` | 4.6 % | `CellReader::fill` | 4.1 % |
| `ReactionRun::run` | 3.4 % | `EngineDigital::apply_due` | 3.3 % |
| `ReactionRun::call_reaction` (its commit closure) | 2.6 % | `CellReader::fill_reads` | 3.2 % |
| `CellReader::in_place` | 2.5 % | `ReactionRun::run` | 2.9 % |
| `BTreeMap<DigitalNetId, BTreeSet<..>>` (the readers' map) | 2.4 % | `FrameBuffers::bytes` (abi lens) | 2.7 % |

For `counter64` and `dpwm` the first ten are `call_function` (9.6 %, 10.9 %), `DigitalSolverAdapter::drain` (8.6 %,
7.9 %), `malloc` (8.5 %, 10.1 %), `free` (7.5 %, 6.4 %), `call_reaction`, `apply_due`, `ReactionRun::run`,
`microsteps`, `fired_into`, and SipHash's `Hasher::write` (2.7 %, 3.4 %, the queue's `HashMap` keyed by net and time).

Allocation sites (the allocator's share, by the first engine or host frame above it):

| Site | counter64 | dpwm | flops1000 | flops10000 | Removed by |
| --- | --- | --- | --- | --- | --- |
| `Queue::push` (the pending map's entries) | 6.0 % | 4.2 % | 2.0 % | 1.3 % | not covered |
| `SinkDelivery::flush` | 3.0 % | 3.6 % | 4.0 % | 3.5 % | T31, T32 |
| `DigitalSolverAdapter::drain` (the `SideObservation` vector) | 2.3 % | 1.8 % | 5.0 % | 3.2 % | T31, T32 |
| `EngineDigital::apply_due` | 0.7 % | 2.3 % | 1.6 % | 2.4 % | T36 in part |
| `EngineDigital::microsteps` | 1.0 % | 1.3 % | 1.4 % | 1.7 % | T34, T35 |
| `ObservationBuffer::flush` | 1.4 % | 2.2 % | 1.0 % | 1.3 % | T30 |
| `EngineDigital::release` | 2.0 % | 0.8 % | 0.3 % | | T34 (the checkpoint's content) |
| `FunctionRun::write_net` | 0.5 % | | 1.3 % | 0.6 % | T30 (an event built only when watched) |
| `Statements::of` under `Streams::record` | | 2.0 % | | | T32 |

**Reading.** After T29 no stage dominates. The biggest is the engine's side of a call (22 % to 36 %, about 120 ns of the
400 ns of a call at 1 000 flops): reading the inputs into the scratch (`CellReader`), the call plan's walk over reads
and writes, landing the results and the commit check. No task left in DP-P3 to DP-P4 removes it; it is the work fusion
(DP-P5) folds into the generated code. The allocator is still 15 % to 20 %, now spread over the queue, the host's
observation delivery and the engine's per-microstep lists, not the call path (T26 to T29): T30 to T32 take the
observation share (13 % to 15 % of the small cases plus their allocations), T35 the firing list, which grows fastest
(35x for 10x the flops, 10.6 % at 10 000), and T34 and T36 the walks. The clock edge and the queue (7 % to 13 %, a SipHash
`HashMap` and two `BTreeMap`s per pending commit) are covered by no remaining task.

### Slopes at T29

`DIGITAL_BENCH=flops100,pipeline100,chain100 cargo test --release -p piperine-api --test digital_bench -- --nocapture` at
`c6f157d70`, alone, `CARGO_BUILD_JOBS=1`, no heavy case (the prefixes admit 100, 1 000 and 10 000). Verilator's figures
are those the bench measures beside each case.

| Case | ours ns/cycle | Verilator ns/cycle | ratio | ours ns/element | Verilator ns/element |
| --- | --- | --- | --- | --- | --- |
| flops100 | 85 144 | 44.9 | 1 896x | 851 | 0.449 |
| flops1000 | 1 207 177 | 279.6 | 4 318x | 1 207 | 0.280 |
| flops10000 | 28 265 771 | 2 033.3 | 13 901x | 2 827 | 0.203 |
| pipeline100 | 142 023 | 49.1 | 2 893x | 1 420 | 0.491 |
| pipeline1000 | 2 117 155 | 308.3 | 6 867x | 2 117 | 0.308 |
| pipeline10000 | 35 243 183 | 2 041.7 | 17 262x | 3 524 | 0.204 |
| chain100 | 29 596 | 71.4 | 415x | 296 | 0.714 |
| chain1000 | 371 067 | 660.1 | 562x | 371 | 0.660 |
| chain10000 | 9 203 486 | 6 557.8 | 1 403x | 920 | 0.656 |

Slopes (log-log least squares over 100, 1 000 and 10 000, ours against Verilator): flops 1.261 against 0.828; pipeline
1.197 against 0.809; chain 1.246 against 0.982. The slopes are steeper than at T22 (flops 1.192, pipeline 1.106) because
T23 to T29 cut a fixed cost per call, which the small cases feel most (flops100 1.63x faster, flops10000 1.19x): what is
left grows faster than linearly, the firing list (35x for 10x, T35) and the engine's side of a call with the cache of a
larger state (24x).

## Locality (T72, 2026-12-08)

**Method.** The release bench binary, run under `perf stat -I 500 -x, -e cpu_core/{cache-misses,cache-references,LLC-load-misses,LLC-loads,instructions,cycles}/`,
pinned to one P-core (`taskset -c 2`; the i5-13420H has P-cores 0 to 7 and E-cores 8 to 11, L2 7 MiB, L3 12 MiB) and
run one case per process with `DIGITAL_BENCH_CYCLES` set so that the run lasts about 20 s. Only the 500 ms intervals
wholly inside the case's run phase count (the front end and the compile are left out), divided by the cycles they
simulated and by the elements (flops or chain stages). flops1000 is 20 000 cycles, flops10000 1 000, chain1000 60 000
and chain10000 2 500. The misses were also sampled (`perf record -e cpu_core/mem_load_retired.l3_miss/pp`) on
flops10000 and annotated by source line.

**Pinning matters.** Unpinned, and with other cases run before it in the same process, flops1000 was 1.36 ms/cycle at
T71 against 1.13 ms for the queue before T71, which looked like a regression of T71. Pinned to P-core 2 and run alone,
it is 1.00 to 1.04 ms (T71) against 1.13 ms (the old queue). The case that runs before it in the same process
(sparse10000 or flops10000) slows it by about 30 %. From here on every figure of this feature is taken pinned, one case
group per process.

**At T71 (`9b2f0f2eb`), per element and simulated cycle:**

| Case | instructions | cycles | IPC | LLC loads | LLC load misses | LLC miss ratio | cache misses |
| --- | --- | --- | --- | --- | --- | --- | --- |
| flops1000 | 11 926 | 4 808 | 2.48 | 27.1 | 2.6 | 0.095 | 57.3 |
| flops10000 | 11 994 | 8 857 | 1.35 | 38.3 | 26.2 | 0.683 | 247.2 |
| chain1000 | 3 561 | 1 232 | 2.89 | 9.6 | 0.1 | 0.011 | 2.1 |
| chain10000 | 3 493 | 2 765 | 1.26 | 13.1 | 8.0 | 0.613 | 71.4 |

**The jump tracks the LLC misses.** The work per element does not grow: the instructions per element are the same at
1 000 and at 10 000 (11 926 against 11 994; 3 561 against 3 493). The cycles per element nearly double (flops +4 049,
chain +1 533), the IPC halves, and the LLC load misses per element grow tenfold or more (flops +23.6, chain +7.9). At a
DRAM latency of about 170 to 190 core cycles per miss, the added misses account for the added cycles: 23.6 × 172 ≈ 4 049 and
7.9 × 194 ≈ 1 533. At 1 000 elements the state the engine touches per cycle fits in the L3; at 10 000 it does not.

**Where the misses were (flops10000, sampled L3 misses, run phase).** `call_function` 25 %, `call_reaction` 11 %,
`CellReader::fill` 9 %, the generated device code 11 %, `microsteps` 6 %, `FrameBuffers::bytes` 4 %. Inside
`CellReader::fill`, 90 % of the misses were the load of the `CellReading` (`c.source`) from the instance's reading, a
`Vec` of its own. Inside `call_function` they were: the instance's `CallPlan` cells (two `Vec`s per function), the
reading of each write, the store's bytes of each net (two heap buffers per net, `Aligned` value and previous), and, in
the ABI's `DeviceHandle`, the `Arc<Inner>` of the instance, the per-instance `FrameLengths` (`check_buffer`'s `wanted`), the
lock and the `CallBuffers`.

**The layout (this task).** Two pieces of the engine's own per-call state now live in one allocation each, in instance
and net order:

- `Store`: every net's value and previous value in one 16-byte-aligned buffer, net after net in id order (the
  `NetBytes` of a net hold its offset and lengths instead of two `Aligned` buffers). A checkpoint's copy of the store is
  one allocation, not two per net.
- `CallPlans`: the plans of every function and reaction, instance after instance (functions, then reactions), with their
  cells in two tables (reads, writes) in the same order; each cell carries its `CellReading`, so a call reads one table
  instead of the plan's cells and the reading's cells side by side. `CallPlan` is a view (slices into the tables).

**After the layout, same method:**

| Case | instructions | cycles | IPC | LLC loads | LLC load misses | ms/cycle before → after |
| --- | --- | --- | --- | --- | --- | --- |
| flops1000 | 12 128 | 4 746 | 2.56 | 21.0 | 2.3 | 1.04 → 1.04 |
| flops10000 | 12 284 | 8 766 | 1.40 | 33.8 | 21.4 | 19.35 → 19.16 |
| chain1000 | 3 668 | 1 234 | 2.97 | 6.7 | 0.0 | 0.27 → 0.27 |
| chain10000 | 3 591 | 2 469 | 1.45 | 11.1 | 5.8 | 6.05 → 5.40 |

The LLC misses per element fall by 18 % (flops10000) and 28 % (chain10000). The cycles fall by 1 % (flops10000) and 11 %
(chain10000), and the peak memory of the bench process drops (flops1000 224 → 50 MiB, flops10000 296 → 200 MiB), because a
checkpoint no longer allocates two buffers per net.

**What is left.** The sampled misses after the layout are in `call_function` 26 %, `call_reaction` 10 %, `microsteps`
7 %, the generated device code 10 %, `FrameBuffers::bytes` 5 % and `run_listed` 5 %; `CellReader::fill` fell from 9 % to
2 %. Inside `call_function`, 75 % of the misses are now in the ABI's `DeviceHandle`, which `piperine-abi` owns, outside
this task's files: the first touch of the instance's `Arc<Inner>` (22 %), `check_buffer`'s per-instance `FrameLengths` for
reads and writes (27 %), the `CallBuffers` and the lock (10 %). Below that are the device's own instance memory, which
the device library allocates. The next lever on locality is the caller: lengths shared by every instance of one
shape, and the call buffers held by the caller rather than per instance. No task of the plan owns it yet; it is reported
for the plan, not done here.

## After T72 (2026-12-08)

**Method.** At `b10760192`, release bench binary, every process pinned to P-core 2 (`taskset -c 2`; P-cores 0 to 7, E-cores
8 to 11), one case group per process: `DIGITAL_BENCH=<group>` with the groups `counter64`, `sparse10000`, `fsm`, `dpwm`,
`flops100`, `pipeline100` and `chain100` (a prefix admits 100, 1 000 and 10 000, smallest first, never a larger case before
a smaller one; no heavy case). A larger case run earlier in the same process slows a later one by about 30 %
(Locality, above). The 10 000 cases run 20 cycles in the bench, so they are the noisiest figures. The Verilator twins
were timed the same way: each `obj_dir/sim` that `run.sh` built (under `$TMPDIR/piperine-digital-bench-verilator/`)
was run pinned to P-core 2, one case per process, the best of three; they agree with the unpinned figures of
`baseline.tsv` within 0.5 %.

| Case | ours ns/cycle | Verilator ns/cycle | ratio | ours ns/element | Verilator ns/element |
| --- | --- | --- | --- | --- | --- |
| flops100 | 81 575 | 44.9 | 1 817x | 816 | 0.449 |
| flops1000 | 992 454 | 277.6 | 3 575x | 992 | 0.278 |
| flops10000 | 22 673 700 | 2 023.8 | 11 204x | 2 267 | 0.202 |
| pipeline100 | 111 556 | 49.3 | 2 263x | 1 116 | 0.493 |
| pipeline1000 | 1 534 879 | 309.2 | 4 964x | 1 535 | 0.309 |
| pipeline10000 | 32 702 480 | 2 043.6 | 16 002x | 3 270 | 0.204 |
| chain100 | 25 604 | 71.5 | 358x | 256 | 0.715 |
| chain1000 | 263 271 | 660.1 | 399x | 263 | 0.660 |
| chain10000 | 7 421 648 | 6 561.5 | 1 131x | 742 | 0.656 |
| counter64 | 2 606 | 31.5 | 83x | | |
| fsm | 2 789 | 32.4 | 86x | | |
| dpwm | 6 443 | 33.9 | 190x | | |
| sparse10000 | 28 218 | 33.0 | 855x | | |

Slopes (log-log least squares over 100, 1 000 and 10 000, ours against Verilator): flops 1.222 against 0.827; pipeline
1.234 against 0.809; chain 1.231 against 0.981. At T29 they were flops 1.261, pipeline 1.197 and chain 1.246. sparse10000
is 10.8x counter64 (DP-P4.1 asks for at most 2x; about 300x at T22). Against T29: flops1000 −18 %, flops10000 −20 %,
pipeline1000 −28 %, pipeline10000 −7 %, chain1000 −29 %, chain10000 −19 %, counter64 −7 %, fsm and dpwm not taken at T29
in this table.

## The bound call (T73, 2026-12-08)

**Method.** As "Locality (T72)": release bench, pinned to P-core 2, one case group per process; `perf stat` over
the run phase of flops10000 (1 000 cycles) and chain10000 (2 500 cycles); the L3 misses sampled on flops10000.

**What changed.** A call reaches its instance through a frame bound once (`BoundFrames` of `piperine-abi`'s caller):
the call site and the buffer lengths sit in one table, in instance order, beside one set of `CallBuffers`, so a call
reads neither the instance's `Arc<Inner>`, nor its `FrameLengths`, nor its lock. An instance with no analog
function is called by the digital side alone (the analog side holds a shape share) and takes no lock. The engine's
calling shares and frames live in its call scratch, which a call now borrows in place (a first version moved the
scratch out and back per call, 7 % more instructions per element; holding the guard removed that).

| Case | LLC load misses per element, T72 → T73 | cycles per element, T72 → T73 | ms/cycle (long run), T72 → T73 |
| --- | --- | --- | --- |
| flops10000 | 21.4 → 20.6 (−4 %) | 8 766 → 8 534 (−3 %) | 19.16 → 18.65 (−3 %) |
| chain10000 | 5.8 → 4.3 (−26 %) | 2 469 → 2 240 (−9 %) | 5.40 → 4.90 (−9 %) |

**Where the misses went (flops10000).** `call_function` and `call_reaction`, 36 % of the run's sampled L3 misses
after T72, are now below the top ten. The misses moved to the next thing a call touches: the generated device
code (`design::t::T`, 24 %, the device's own instance memory, allocated by the device library), the lens reading the
store's bytes of each read (`FrameBuffers::bytes` 9 %, `write_buffer` 5 %), `microsteps` (7 %) and the reaction
lists (`run_listed` 5 %). For a flop the miss is the data itself: the instance's state and the bytes of its nets,
touched once per call of an instance that last ran one cycle ago, with 10 000 instances between. No layout of the
engine's tables removes that; what does is touching fewer distinct instances' memory per cycle (fusion, DP-P5, keeps a
level's state in the generated unit).

## DP-P3 measured (T33, 2026-12-08)

**Method.** Release bench at `f91d87e4a` (the code of T32), every process pinned to P-core 2 (`taskset -c 2`) inside a
`systemd-run` scope, one case group per process (`DIGITAL_BENCH=counter64`, `fsm`, `dpwm`, `flops100`, `pipeline100`,
`chain100`, `sparse10000`; a prefix admits 100, 1 000 and 10 000), no 100 000 case, `DIGITAL_BENCH_HEAVY` off, alone on the
machine. The heap target ran in short mode and then with `DIGITAL_BENCH_LONG=1`. The Verilator twins are timed by the bench
beside each case.

```
PRINT DP-P3.1 counter64 ns/call=271 ns/cycle=1895 baseline_ns/cycle=5822 factor=3.07 (aim: not gated)
PRINT DP-P3.1 fsm ns/call=282 ns/cycle=1974 baseline_ns/cycle=6731 factor=3.41 (aim: not gated)
PRINT DP-P3.1 dpwm ns/call=386 ns/cycle=5017 baseline_ns/cycle=18993 factor=3.79 (aim: not gated)
PRINT DP-P3.2 dpwm ns/call=386 (aim: not gated)
PRINT DP-P3.1 sparse10000 ns/call=3815 ns/cycle=26703 baseline_ns/cycle=1330211 factor=49.81 (aim: not gated)
PRINT DP-P3.1 pipeline100_require ns/call=363 ns/cycle=147862 baseline_ns/cycle=516160 factor=3.49 (aim: not gated)
PRINT DP-P3.1 flops100 ns/call=154 ns/cycle=47202 baseline_ns/cycle=256605 factor=5.44 (aim: not gated)
PRINT DP-P3.1 flops1000 ns/call=188 ns/cycle=565467 baseline_ns/cycle=7703311 factor=13.62 (aim: not gated)
PRINT DP-P3.1 flops10000 ns/call=532 ns/cycle=15976203 baseline_ns/cycle=910255567 factor=56.98 (aim: not gated)
PRINT DP-P3.1 pipeline100 ns/call=144 ns/cycle=58421 baseline_ns/cycle=333267 factor=5.70 (aim: not gated)
PRINT DP-P3.1 pipeline1000 ns/call=197 ns/cycle=788678 baseline_ns/cycle=9025449 factor=11.44 (aim: not gated)
PRINT DP-P3.1 pipeline10000 ns/call=586 ns/cycle=23457615 baseline_ns/cycle=1168374908 factor=49.81 (aim: not gated)
PRINT DP-P3.1 chain100 ns/call=101 ns/cycle=10856 baseline_ns/cycle=52556 factor=4.84 (aim: not gated)
PRINT DP-P3.1 chain1000 ns/call=104 ns/cycle=104437 baseline_ns/cycle=462041 factor=4.42 (aim: not gated)
PRINT DP-P3.1 chain10000 ns/call=397 ns/cycle=3971841 baseline_ns/cycle=9071342 factor=2.28 (aim: not gated)
GATE DP-P3.3 counter64 allocations/call = 2.4286 < 0.01 FAIL
GATE DP-P3.3 dpwm allocations/call = 3.9235 < 0.01 FAIL
```

No factor is under 1 against the baseline on any case. `DP-P3.2` prints `ns/call` only: the bench does not print
`commits/edge=` nor a baseline on that line (C18's expected line asks for both; the line is replaced by what the run prints).
`DP-P3.3` FAILS: the allocations per device call are 2.43 (counter64) and 3.92 (dpwm), against 25.71 and 32.32 post-ABI, 4.29
and 5.85 at T71, and 4.14 and 5.77 before T32; the bound is 0.01 and is not moved.

**What each task of DP-P3 gave** (pinned, ns/cycle; T73 and T72 from "The bound call" and "After T72"):

| Case | T73 | T30 | T31 | T32 | Verilator |
| --- | --- | --- | --- | --- | --- |
| counter64 | 2 500 | 2 499 | 2 488 | 1 895 | 31.6 |
| fsm | ~2 789 | 2 721 | 2 684 | 1 974 | 32.4 |
| dpwm | ~6 443 | 6 507 | 6 435 | 5 017 | 33.8 |
| flops1000 | 981 036 | 983 692 | 946 565 | 565 467 | 277.4 |

T30 and T31 gave nothing on the bench because the default interest is `Everything`; T32, where `RecordDelivery` selects the
printed nets and the kept streams, gave 24 % (counter64), 29 % (fsm), 22 % (dpwm) and 42 % (flops1000). Allocations per
call: T30 4.14 and 5.77, T31 the same, T32 2.43 and 3.92.

**What is left to allocate (counter64 and dpwm), by site.** Method: a counting `LD_PRELOAD` shim over `malloc`, `calloc` and
`realloc` (a stack of 14 frames per call, hashed), the release bench binary pinned, `DIGITAL_BENCH_CYCLES` 20 000 and 60 000;
the per-cycle count of a site is the difference of the two runs over 40 000 cycles, so compile, bind and the first
cycles cancel; only the single timed run (`BenchRun::measure`) is counted, not the best-of-three repeats. The total
reproduces the heap target's figure exactly (counter64 17.0 per cycle = 2.43 x 7 calls; dpwm 51.0 per cycle = 3.92 x 13).
The binary has symbols but no line tables, and release inlining merges most callees into their caller, so a site is the
function that holds the allocating call, and the lines below it are read from the code (stated as such).

counter64, 17.0 allocations per cycle:

| Site | Per cycle | Share | Code path |
| --- | --- | --- | --- |
| `EngineDigital::microsteps` (the allocating calls are inlined in it) | 7.0 | 41.2 % | `engine/instant.rs` `microsteps`: per microstep the `Reached` sets (`BTreeSet` nodes for `boundary` and `fired`), the `host_events` collect, `list_firings`, `scan_nets`, `report`/`analog_values` (a `Vec<u8>` per boundary net), `passing.read_state`; three microsteps per cycle (3, 2 and 2 by stack) |
| `EngineDigital::apply_due`, a `Vec` growing (printed as `RawVec<SettleHeld>`, an identical-code alias) | 3.0 | 17.6 % | `apply_due`: `let mut settled: Vec<Settled> = Vec::new()` then `push` per written net, once per microstep with a commit |
| `EngineDigital::apply_due`, a second `Vec` growing (printed as `RawVec<CallCell>`, an alias) | 3.0 | 17.6 % | `apply_due`: `Settled { bytes: store.value(net).to_vec() }`, the copy of each written net's bytes per microstep |
| `TransientSolver::run_protocol` (inlined `mark`, `release`, `observe_step`) | 3.0 | 17.6 % | `EngineDigital::mark`: `dirty.content()` (a `Vec`), `passing.clone()`, `settle_commits.clone()`; one `Mark` per accepted step, plus the protocol's own per-step vectors |
| `SinkDelivery::flush` | 1.0 | 5.9 % | `protocol/sink.rs` `flush`: `stream: Vec<(u8, SideObservation)>` built per flush |

dpwm, 51.0 allocations per cycle:

| Site | Per cycle | Share | Code path |
| --- | --- | --- | --- |
| `Streams::record` and its callees, called from `RecordDelivery::observe` | 17.0 | 33.3 % | `piperine-api/src/record.rs`: `Statements::of` builds `Vec<Option<NodeId>>` (4.0), reserves (2.0) and a `Vec<FunctionId>` (2.0) per record; `format!` of the stream path (2.0); the decode `collect` (1.0); the `Record` itself (6.0) |
| `EngineDigital::microsteps` (inlined callees) | 15.0 | 29.4 % | as for counter64, 5 microsteps per cycle |
| `EngineDigital::apply_due` (the two `Vec`s) | 10.0 | 19.6 % | as for counter64 |
| `RecordDelivery::observe` itself (the `Record`'s field vector and strings) | 4.0 | 7.8 % | `record.rs` `decode`, `record` |
| `TransientSolver::run_protocol` | 4.0 | 7.8 % | as for counter64 |
| `SinkDelivery::flush` | 1.0 | 2.0 % | as for counter64 |

None of these is on the device side: the thunks, the lens and the commits of the call path allocate nothing (T26 to T29).
What remains is the engine's per-microstep lists (about 60 % of counter64: `microsteps` and `apply_due`), the owner's
per-step marks (18 %), and for a design that emits records the host's decoding of each record (41 % of dpwm). The decision on
them is the coordinator's; none is fixed here.

## DP-P4 measured (T37, 2026-12-08)

Same binary, pinned method and machine as "DP-P3 measured". The event engine of this commit (`f91d87e4a`, the code of T32;
`52aaa02a4` adds only the census) is the oracle DP-P5 is held to.

```
GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 FAIL
PRINT DP-P3.1 counter64 ns/call=269 ns/cycle=1885 baseline_ns/cycle=5822 factor=3.09 (aim: not gated)
PRINT DP-P3.1 sparse10000 ns/call=3815 ns/cycle=26703 baseline_ns/cycle=1330211 factor=49.81 (aim: not gated)
```

`DP-P4.1` FAIL: sparse10000 26 703 ns/cycle against counter64 1 885 in the same process (bound 2 262): 14.2x, bound 1.2x, not
moved. 10 000 flops whose clock never moves still cost 2.7 ns per flop per cycle (about 3 815 ns per device call, 7 calls):
the walks are now proportional to activity (T34 to T36), but the 7 calls of the counter run in a design whose state is
10 000 instances larger, and each microstep's lists and marks (the sites of "DP-P3 measured") touch it. `cargo test -p piperine
--test integrated` passes (42 tests, at `f91d87e4a`; nothing in `src/` changed after it).

## T37: where DP-P3 and DP-P4 leave us (2026-12-08)

Every figure is pinned (P-core 2, one case group per process, no 100 000 case, no heavy run), release bench at
`f91d87e4a`. Verilator is the twin the bench times beside each case in the same process family.

### The table

| Case | ours ns/cycle | Verilator ns/cycle | ratio | ours ns/element | Verilator ns/element |
| --- | --- | --- | --- | --- | --- |
| flops100 | 47 202 | 44.8 | 1 054x | 472 | 0.448 |
| flops1000 | 565 467 | 277.4 | 2 038x | 565 | 0.277 |
| flops10000 | 15 976 203 | 2 018.8 | 7 914x | 1 598 | 0.202 |
| pipeline100 | 58 421 | 49.1 | 1 190x | 584 | 0.491 |
| pipeline1000 | 788 678 | 309.6 | 2 547x | 789 | 0.310 |
| pipeline10000 | 23 457 615 | 2 045.7 | 11 467x | 2 346 | 0.205 |
| chain100 | 10 856 | 71.4 | 152x | 109 | 0.714 |
| chain1000 | 104 437 | 659.9 | 158x | 104 | 0.660 |
| chain10000 | 3 971 841 | 6 557.4 | 606x | 397 | 0.656 |
| counter64 | 1 895 | 31.6 | 60x | | |
| fsm | 1 974 | 32.4 | 61x | | |
| dpwm | 5 017 | 33.8 | 148x | | |
| sparse10000 | 26 703 | 33.0 | 809x | | |

### The slopes

Log-log least squares over 100, 1 000 and 10 000, ours against Verilator: flops 1.265 against 0.827 (+0.438); pipeline 1.302
against 0.810 (+0.492); chain 1.282 against 0.982 (+0.300). At T72: 1.222, 1.234 and 1.231; at T29: 1.261, 1.197 and 1.246.
The constant factor fell (see the evolution) and the slope did not: the cost per element still rises from 1 000 to 10 000 by
2.8x (flops), 3.0x (pipeline) and 3.8x (chain), the cache of a larger state (T72, T73).

### The evolution (ns/cycle)

| Case | post-ABI baseline | T20 | T22 | T29 | T72 | T73 | now (T32) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| counter64 | 5 267 | not measured | 4 094 | 2 827 (under perf) | 2 606 | 2 500 | 1 895 |
| flops1000 | 7 756 329 | not measured | 1 610 077 | 1 207 177 | 992 454 | 981 036 | 565 467 |
| flops10000 | 1 004 265 475 | not measured | 33 581 928 | 28 265 771 | 22 673 700 | 18 650 000 (long run) | 15 976 203 |
| chain10000 | 10 749 970 | not measured | not measured | 9 203 486 | 7 421 648 | 4 900 000 (long run) | 3 971 841 |
| sparse10000 | 1 670 292 | not measured | about 300x counter64 | not measured | 28 218 | not measured | 26 703 |

T20 has no pinned or whole-table measurement in `diagnosis.md` (its own section describes the sort only), and the T22 table
holds no chain10000 or sparse10000 figure; those cells are left empty rather than estimated. Before T72 the figures were taken
unpinned (T29 and T22) and run before larger cases in one process, so they read up to 30 % slower than a pinned figure.
Against the post-ABI baseline: counter64 2.8x faster, flops1000 13.7x, flops10000 62.9x, chain10000 2.7x, sparse10000 62.6x.

### Every gate line of DP-P1 to DP-P4

| Gate | Printed | Value |
| --- | --- | --- |
| DP-P1.1 counter64 20 000 000 cycles under `ulimit -v` 2 GiB | FAIL | the child exits 0 and prints `probe=20000000` at 1 880 ns/cycle (37.6 s), so the run completed; the gate's judge (`BenchCappedRun::judge`) wants a line starting `CASE counter64 ` and under `--nocapture` libtest prefixes the first line with `test digital_throughput ... `; it printed PASS at T15. Reported as printed; the judge is not edited here |
| DP-P1.2 counter64 peak(20M) - peak(2M) <= 16 MiB | PASS | 0.0 MiB (heap target, long) |
| DP-P1.3 flops1000 peak(10000) - peak(1000) <= 16 MiB | PASS | 0.0 MiB (heap target, long) |
| DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 | FAIL | 1 598 ns/flop against 472 at 100 (3.39x; bound 1.5x, 708 ns) |
| DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 | PASS | 789 ns/stage against 584 (1.35x) |
| DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 | SKIPPED | heavy case, not run (instruction) |
| DP-P3.3 counter64 allocations/call < 0.01 | FAIL | 2.4286 |
| DP-P3.3 dpwm allocations/call < 0.01 | FAIL | 3.9235 |
| DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 | FAIL | 26 703 against 1 885 (14.2x) |

### The three user targets

| Target | Now | Met |
| --- | --- | --- |
| Slope at most Verilator + 0.15 | +0.438 (flops), +0.492 (pipeline), +0.300 (chain) | not met |
| Small cases at most about 15x Verilator | counter64 60x, fsm 61x, dpwm 148x | not met |
| Wide designs at most about 100 ns per active flop | 565 ns (flops1000), 1 598 ns (flops10000), 789 and 2 346 ns per stage (pipeline1000, 10000) | not met |

### What fusion must remove

The engine is now a bounded, allocation-light event loop, and what it still pays per cycle is the machinery around each
device call, not the call: the counter's 7 calls cost 1 895 ns, 271 ns each, against Verilator's 31.6 ns for the whole cycle.
The profile after T29 put 22 % to 36 % of a cycle in the engine's side of a call (`call_function`, `call_reaction`, reading
the inputs into the call scratch, landing the writes, the commit check; 622 ns of counter64's cycle then, 364 534 ns of
flops1000's), 15 % to 20 % in the allocator, and only 6 % to 10 % in the device code itself; T30 to T32 removed the host's
observation delivery (13 % to 15 % of the small cases), and what allocates now (2.43 and 3.92 per call, "DP-P3 measured") is
the per-microstep lists of `microsteps` and `apply_due` (about 60 % of counter64's allocations), the owner's mark per step,
and the host's decode of each record (41 % of dpwm). The slope is the other half: at T72 the instructions per flop per cycle
were the same at 1 000 and 10 000 (about 12 000), while the cycles doubled (4 746 to 8 766) with the LLC load misses growing
tenfold (2.3 to 21.4 per element), and T73 removed only 4 % of those misses: for a flop the miss is the data itself, the
instance's state and the bytes of its nets, touched once per call, with 10 000 instances between two touches. Fusion has to
remove all three: the call (a fused body reads its inputs and writes its outputs in place, with no frame, no scratch, no
landing and no commit check between two devices of one domain), the per-microstep bookkeeping (the lists, the sets, the
marks and the settle copies become a static order over a domain, with its nets as plain fields), and the cache footprint
(a level's state held in one generated unit, in the order it is run, instead of one `Arc`-reached instance and two heap
buffers per net).

## DP-P1.1 judged again (2026-12-08, after T37)

`BenchCappedRun::judge` now finds the `CASE counter64` record wherever libtest puts it on its line (under `--nocapture`
the first line a test prints follows `test digital_throughput ... `); the probe, the bound and the exit-code rule are
unchanged, and a test feeds it the prefixed and the plain line. Pinned, `DIGITAL_BENCH_LONG=1 DIGITAL_BENCH=counter64`:

```
GATE DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes with probe = cycles PASS
```

## No allocation per call (T75, 2026-12-08)

Every site of "DP-P3 measured" was found again with a counting `LD_PRELOAD` shim over `malloc`, `calloc` and `realloc`
(40 frames a stack, the release heap target at T37's code, the allocations of the 1 000-cycle run subtracted from the
11 000-cycle run of `allocations_per_call`, so only the 10 000 measured cycles count; the binary carries line tables now).
counter64, 17.0 a cycle: `apply_due`'s `Vec<Settled>` (3) and the `to_vec` of each settled net (3); `Queue::take_due_into`'s
log of a take under the look-ahead's mark (3); `scan_nets`' `BTreeSet` node (2) and `report`'s `fired` and `boundary`
vectors (2); the owner's drain (`drain_events`' vector 1, the observation's owned bytes 1, its owned name 1) and
`SinkDelivery::flush`'s stream (1). dpwm, 50.9 a cycle: the same engine sites (24), the drain (6) and the host's decode
of each record (about 20: `Statements::of` through `record_at` and `reaction_statements`, each field's name, the instance
and stream names, the fields' vector).

What each site does now, with the semantics it had:

| Site | Now |
| --- | --- |
| `apply_due` | `SettledNets`, owned by the engine: entries and their byte vectors kept, emptied per microstep |
| `Reached` (`scan_nets`, `settle_phase`, `report`) | `ReachedNets`: two `ReachedSet`s, a stamp per net id and a member list, sorted when listed; a look-ahead's outcome lists no net (`advance_instant` reads `finish` alone) |
| the queue's log of a take | one `Undo::Taken` per commit, logged newest order first through a reused scratch, so a rewind restores push order as before |
| the drain | `EngineDigital::drain_each` hands each event with its bytes borrowed; `ObservationNames::write_name` writes the name into a kept `String` |
| the owner's observations | `SideObservations`: the side fills an observation delivered before (`reused`), the protocol gives each delivered one back (`reuse`); `flush` partitions and sorts a kept stream (unstable sort by time, source, then place: the stable order) |
| the host's decode | `Streams::decode_into` fills a `Record` the delivery keeps (`RecordFill` reuses each field's name and text); the `emit` of each site is found once, at `Streams::of` |
| the owner's `mark` | unchanged: in these runs it allocates nothing (its copies are of empty vectors); it allocates only for a dirty order, a passing record or settle commits open at a mark, which a mixed run has |

```
GATE DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS
GATE DP-P3.3 dpwm allocations/call = 0.0000 < 0.01 PASS
```

What still allocates on the delivery path, not met by these cases: a record field that decodes to a composite or an
enum variant (the `Box` of a `CompositeCell`, the `String` of a variant), a trace record, the outcome vectors of a
`run_instant` the owner runs at a landing (the outcome is owned by the adapter), and a commit whose bytes do not fit
inline. None is per call of these cases; none is a stream the user keeps that grows.

The gain, pinned, one case group per process (ns/cycle, T37 to T75; Verilator in the same process):

| Case | T37 | T75 | change | Verilator | ratio |
| --- | --- | --- | --- | --- | --- |
| counter64 | 1 895 | 1 675 | -11.6 % | 31.5 | 53x |
| fsm | 1 974 | 1 703 | -13.7 % | 32.4 | 53x |
| dpwm | 5 017 | 3 847 | -23.3 % | 33.9 | 113x |
| flops100 | 47 202 | 42 909 | -9.1 % | 44.9 | 956x |
| flops1000 | 565 467 | 495 187 | -12.4 % | 277.8 | 1 783x |
| flops10000 | 15 976 203 | 14 807 612 | -7.3 % | 2 017.8 | 7 338x |
| sparse10000 | 26 703 | 26 208 | -1.9 % | 33.0 | 794x |

## Idle logic (T76, 2026-12-08)

```
CASE counter64 cycles=200000 ... ns/cycle=1675 ns/call=239 calls/cycle=7
CASE sparse10000 cycles=2000 ... run_s=0.052 ns/cycle=26208 ns/call=3744 calls/cycle=7
GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 FAIL
```

**The cost per cycle already follows the activity.** sparse10000 run for three lengths, pinned, release, T75's code:

| cycles | run_s | ns/cycle | counter64 ns/cycle (same method) |
| --- | --- | --- | --- |
| 2 000 (the case's own) | 0.052 | 26 208 | 1 675 |
| 40 000 | 0.116 | 2 901 | 1 677 |
| 200 000 | 0.376 | 1 881 | 1 671 (same process: `GATE DP-P4.1` prints PASS at this length, 1.13x) |

A line through the three: 1 625 ns per cycle and 51 ms per run. The slope is counter64's (1 671 to 1 677): the 10 000
idle flops cost nothing per cycle. What scales with the design is a fixed cost per run of about 50 ms (5 us per
instance), which the case's 2 000 cycles turn into 24 500 ns per cycle.

**Where the 50 ms go.** `perf record --call-graph lbr` of the bench process (`DIGITAL_BENCH=sparse10000`, pinned), the
samples whose stack holds `Session::run` (818 over the five runs of the process, the budget probe's included):

| Part of `Session::run` | Share |
| --- | --- |
| the drop of the `Solver` in `TransientRunner::table`: the bound circuit (`BindBound`, `EngineDigital`, the call scratch, the plans, `NameMap`, `DeviceSpec`s, the 10 000 thunk instances and their `FrameLengths`), almost all of it `free` | 61 % |
| `RunStart::enter` and the first instant: the start commits and the first evaluation of every function, 10 000 flops | 14 % (start) + about 10 % (the first `run_whole_instant`) |
| the cycles themselves (`run_protocol`'s look-ahead, the microsteps) | about 12 % |
| `WatchSet::selecting` (a `format!` of every instance's pin path, every run) | 5 % |
| `Params::clone` | 4 % |

So nothing touched once per cycle scales with the design: what is left is the per-instance state built, evaluated once and
torn down once per run. The watch selection and the params copy (9 %) could be made cheaper, but they cannot bring 50 ms
under the 0.67 ms the gate allows at 2 000 cycles (1.2 x 1 675 ns x 2 000 = 4.0 ms for the whole run, of which the cycles
take 3.3 ms); the teardown and the start evaluation are one allocation set and one call per instance, which fusion's
generated unit (one state per domain, one evaluation per domain) is what removes. T76 stops at the measurement: no
code changes. `DP-P4.1` prints FAIL at the case's 2 000 cycles and is not moved; at a length where the run's fixed
cost is amortized (200 000 cycles) it prints PASS.

## The cycle window (2026-12-09, after T76)

**The method.** DP-P4 bounds a cost per cycle, and T76 showed that what sparse10000 paid on top of counter64 was a
cost per run. From this commit the bench times, for every case alike, the cycle window: from the start's step
(after the solver is built, the operating point and the instant at the start) to the last accepted step. The session
measures it (`Session::run_timing`: a clock on the step observer stamps the first and the last step; the setup is the
run's entry to the first stamp, the teardown the last stamp to the run's return, the table and the drop of the solver
included). The best of three is the run with the shortest window, with its own setup and teardown, printed apart:
`PRINT run <case> setup_ms=.. teardown_ms=.. (once per run, outside ns/cycle; not gated)`. No bound moved.

```
CASE counter64 cycles=200000 run_s=0.330 ns/cycle=1652 ns/call=236 calls/cycle=7
CASE sparse10000 cycles=2000 run_s=0.004 ns/cycle=1812 ns/call=259 calls/cycle=7
PRINT run counter64 setup_ms=0.05 teardown_ms=0.04
PRINT run sparse10000 setup_ms=18.03 teardown_ms=35.12
GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS
```

`DP-P4.1` PASS: 1 812 against 1 652 (1.10x, bound 1.2x). The 53 ms of setup and teardown are the fixed cost T76 found
(51 ms by the three lengths), two thirds of it the teardown (the drop of the bound solver, 61 % of the T76 profile).
It is a `GAPS.md` row for T68, owned by a later feature.

**The table, cycle window** (pinned to core 2, one case group per process, the figure of the process named for the
case; release bench at `5b2f70344`; the twin of the T37 table):

| Case | T37 ns/cycle | T75 ns/cycle (whole run) | cycle window ns/cycle | setup ms | teardown ms | Verilator | ratio | ns/element |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| flops100 | 47 202 | 42 909 | 42 593 | 0.11 | 0.17 | 44.8 | 951x | 426 |
| flops1000 | 565 467 | 495 187 | 488 839 | 0.81 | 1.91 | 277.5 | 1 762x | 489 |
| flops10000 | 15 976 203 | 14 807 612 | 12 524 674 | 16.97 | 34.92 | 2 013.6 | 6 220x | 1 252 |
| pipeline100 | 58 421 | not measured | 54 697 | 0.14 | 0.26 | 49.0 | 1 116x | 547 |
| pipeline1000 | 788 678 | not measured | 658 385 | 1.19 | 2.72 | 309.2 | 2 129x | 658 |
| pipeline10000 | 23 457 615 | not measured | 18 339 549 | 19.96 | 46.22 | 2 042.6 | 8 979x | 1 834 |
| chain100 | 10 856 | not measured | 10 382 | 0.08 | 0.09 | 71.3 | 146x | 104 |
| chain1000 | 104 437 | not measured | 99 071 | 0.49 | 1.16 | 659.7 | 150x | 99 |
| chain10000 | 3 971 841 | not measured | 2 108 097 | 11.15 | 21.77 | 6 555.2 | 322x | 211 |
| counter64 | 1 895 | 1 675 | 1 652 | 0.05 | 0.04 | 31.5 | 52x | |
| fsm | 1 974 | 1 703 | 1 692 | 0.05 | 0.03 | 32.4 | 52x | |
| dpwm | 5 017 | 3 847 | 3 931 | 0.06 | 0.04 | 33.8 | 116x | |
| sparse10000 | 26 703 | 26 208 | 1 812 | 18.03 | 35.12 | 33.0 | 55x | |

**What moved.** Where a case runs many cycles the window changes nothing beyond noise (counter64, fsm, dpwm, flops100,
flops1000, the 100 cases: -1.4 % to +2.2 % against T75). The 10 000 cases run 20 cycles (sparse10000 2 000), so their
51 to 66 ms of setup and teardown were 2.6 ms (flops10000), 3.3 ms (pipeline10000) and 1.6 ms (chain10000) of each cycle:
flops10000 -15 %, pipeline10000 -22 % against T37 (T75 did not run pipeline), chain10000 -47 % against T37, sparse10000 -93 %.
The other gates:

| Gate | Whole run (T37) | Cycle window | Verdict |
| --- | --- | --- | --- |
| DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 | 3.39x | 1 252 against 426: 2.94x (same process: 413 / 139 per call) | FAIL, not moved |
| DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 | 1.35x | 686 against 547 in one process: 1.25x | PASS |
| DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 | 14.2x | 1.10x | PASS |

The slopes (log-log over 100, 1 000 and 10 000, ours against Verilator): flops 1.234 against 0.826 (+0.408), pipeline
1.263 against 0.810 (+0.453), chain 1.154 against 0.982 (+0.172); at T37 +0.438, +0.492 and +0.300. Part of what the
slope paid at 10 000 was the fixed cost of the run; the rest, the cost per element rising 2.9x from 100 to 10 000 for
flops, is the cache footprint of "What fusion must remove", unchanged. The groups `flops100`, `pipeline100` and
`chain100` exit non-zero under `DIGITAL_BENCH_GATE=1`: a gate their process judges fails (DP-P2.1 for flops; for
pipeline and chain a gate the run script did not keep, it keeps only the DP-P2 and DP-P4 lines).


## DP-P5 measured (T61, 2026-12-09)

**The method.** Release bench built once at `badc102a0` (the code of T60 and its census), binary
`digital_bench-e36e80da0249790f`, with the Verilator twins. Each `DIGITAL_BENCH` group ran in a process of its own,
pinned to P-core 2 (`taskset -c 2`), on a quiet machine, in this order: counter64, fsm, dpwm, sparse10000, chain10
(chain10 to chain10000), flops100 (flops100 to flops10000), pipeline10 (pipeline10 to pipeline10000 and
`pipeline100_require`). The 100 000 cases and `DIGITAL_BENCH_HEAVY` were not run (instruction): their gates print
`SKIPPED`. The figures of the table are the group runs.

A first run with every case in one process was **discarded for the figures**: the cases timed after the large compiles
of the process ran several times slower than in a process of their own (flops100 15 443 against 4 695 ns/cycle,
flops1000 86 280 against 21 589, pipeline100 20 291 against 5 377, `pipeline100_require` 167 681 against 41 279), the
heap and the caches the earlier cases leave behind, so its ratios to Verilator at the small end are 3x to 4x too high.
That run is kept only for the gate lines below: every DP-P5 gate is judged on ratios of cases of one process or on
facts of the fusion report, and it is the one run that judges all of them in one place.

**The table** (ns/cycle; the ratio is ours over Verilator in the same process; ns per element for the series):

| Case | ours ns/cycle | Verilator ns/cycle | ratio | ours ns/element | Verilator ns/element |
| --- | --- | --- | --- | --- | --- |
| flops100 | 4 695 | 44.8 | 104.8x | 47.0 | 0.448 |
| flops1000 | 21 589 | 277.5 | 77.8x | 21.6 | 0.278 |
| flops10000 | 205 360 | 2 016.7 | 101.8x | 20.5 | 0.202 |
| pipeline10 | 3 002 | 34.1 | 88.0x | 300.2 | 3.410 |
| pipeline100 | 5 377 | 49.2 | 109.3x | 53.8 | 0.492 |
| pipeline1000 | 26 875 | 309.9 | 86.7x | 26.9 | 0.310 |
| pipeline10000 | 262 130 | 2 054.9 | 127.6x | 26.2 | 0.205 |
| pipeline100_require | 41 279 | 135.3 | 305.1x | | |
| chain10 | 2 707 | 32.6 | 83.0x | 270.7 | 3.260 |
| chain100 | 3 240 | 71.2 | 45.5x | 32.4 | 0.712 |
| chain1000 | 8 870 | 659.6 | 13.4x | 8.9 | 0.660 |
| chain10000 | 80 786 | 6 554.9 | 12.3x | 8.1 | 0.655 |
| counter64 | 2 135 | 31.5 | 67.8x | | |
| fsm | 2 576 | 32.4 | 79.5x | | |
| dpwm | 3 436 | 33.8 | 101.7x | | |
| sparse10000 | 2 170 | 33.0 | 65.8x | | |

Every case runs fused: one domain (sparse10000 two), every instance but the oscillator `Top.osc` a member, which stays
on the event engine as `DelayedCommit` (`LEFT <case> Top.osc: a definition with `after`, or a commit with a nonzero
`after``).

**The slopes** (log-log over the series' sizes, as the bench's `SERIES` lines print them):

```
SERIES flops slope_ours=0.820 slope_verilator=0.827
SERIES pipeline slope_ours=0.652 slope_verilator=0.614
SERIES chain slope_ours=0.486 slope_verilator=0.788
```

At T37 they were +0.438, +0.492 and +0.300 above Verilator's; now -0.007, +0.038 and -0.302. The cost per element falls
from 100 to 10 000 for every series (flops 47.0 to 20.5 ns, pipeline 53.8 to 26.2, chain 32.4 to 8.1): what is left at
the small end is the fixed cost of a cycle (the oscillator's calls on the engine and the unit's three calls), which the
larger sizes share out.

**Every DP-P5 gate line** (`t61-all.log`, the single-process run, judged on ratios and on the fusion report):

```
GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS
GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS
GATE DP-P5.11 flops1000 ratio(N)/ratio(100) = 0.90 <= 1.5 PASS
GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 0.30 <= 1.5 PASS
GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (flops100000 not selected)
GATE DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.80 <= 1.5 PASS
GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 0.31 <= 1.5 PASS
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100000 not selected)
GATE DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.30 <= 1.5 PASS
GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.27 <= 1.5 PASS
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100000 not selected)
GATE DP-P5.14 dpwm fused Dpwm, Never PASS
GATE DP-P5.14 pipeline100_require fused 100/100 PASS
GATE DP-P6.4 fsm,pipeline100,flops1000 chosen mode <= 1.1 * the faster forced mode SKIPPED (modes are not built)
```

The same ratios from the group runs, which print no gate line: flops 0.74 and 0.97, pipeline 0.79 and 1.17, chain 0.30
and 0.27, all under 1.5. `DP-P2.1`, FAIL at T76 (2.94x), now prints PASS
(in the group run flops10000 20.5 ns per flop against flops100 47.0, 0.44x). `DP-P5.12` prints each case's ratio beside the aim of 2 to 3, not
gated (`PRINT DP-P5.12 counter64 ratio_to_verilator=68.00 (aim 2..3)` in that run). `DP-P5.14` prints
`pipeline100_require` beside `pipeline100` (`PRINT DP-P5.14 pipeline100_require ns/cycle=167681
pipeline100_ns/cycle=20291 (aim: not gated)` in that run; in the group run 41 279 against 5 377, 7.7x: each stage's
`require` is a record reaction the unit runs on every edge). `DP-P6.4` waits for Phase 11.

**The evolution** (ns/cycle; each column pinned, one group per process; "post-ABI" was one unpinned run):

| Case | post-ABI baseline | T37 | T76 (cycle window) | now (T61, fused) | post-ABI / now | T76 / now |
| --- | --- | --- | --- | --- | --- | --- |
| flops100 | 245 639 | 47 202 | 42 593 | 4 695 | 52x | 9.1x |
| flops1000 | 7 756 329 | 565 467 | 488 839 | 21 589 | 359x | 22.6x |
| flops10000 | 1 004 265 475 | 15 976 203 | 12 524 674 | 205 360 | 4 890x | 61.0x |
| pipeline10 | 29 181 | not measured | not measured | 3 002 | 9.7x | |
| pipeline100 | 302 548 | 58 421 | 54 697 | 5 377 | 56x | 10.2x |
| pipeline1000 | 9 063 725 | 788 678 | 658 385 | 26 875 | 337x | 24.5x |
| pipeline10000 | 1 172 802 036 | 23 457 615 | 18 339 549 | 262 130 | 4 474x | 70.0x |
| pipeline100_require | 483 846 | not measured | not measured | 41 279 | 11.7x | |
| chain10 | 9 105 | not measured | not measured | 2 707 | 3.4x | |
| chain100 | 44 251 | 10 856 | 10 382 | 3 240 | 13.7x | 3.2x |
| chain1000 | 423 614 | 104 437 | 99 071 | 8 870 | 48x | 11.2x |
| chain10000 | 10 749 970 | 3 971 841 | 2 108 097 | 80 786 | 133x | 26.1x |
| counter64 | 5 267 | 1 895 | 1 652 | 2 135 | 2.5x | 0.77x |
| fsm | 5 967 | 1 974 | 1 692 | 2 576 | 2.3x | 0.66x |
| dpwm | 15 188 | 5 017 | 3 931 | 3 436 | 4.4x | 1.14x |
| sparse10000 | 1 670 292 | 26 703 | 1 812 | 2 170 | 770x | 0.84x |

The wide cases gained 9x to 70x over the event engine of T76. **The small cases did not:** counter64 is 29 % slower
than T76, fsm 52 %, sparse10000 20 % (its active part is counter64's); dpwm gained 14 %. A one-member domain still pays
the oscillator's calls on the engine, and the unit adds its own (`evaluate`, `events`, `react`) and its per-pass
bookkeeping (the `changed` bytes of every slot, the snapshot copy of `registers`, the group's commits), which for one
member cost more than the member's own call did. DP-P6's tracked mode and the user's small-case target are where that
is taken up.

**The three user targets:**

| Target | Now | Met |
| --- | --- | --- |
| Slope at most Verilator + 0.15 | flops 0.820 against 0.827, pipeline 0.652 against 0.614, chain 0.486 against 0.788 | **met**, all three series |
| Small cases at most about 15x Verilator | counter64 68x, fsm 80x, dpwm 102x, sparse10000 66x | **not met** |
| Wide designs at most about 100 ns per active flop | flops10000 about 20.5 ns per flop (flops1000 21.6; pipeline10000 26.2 per stage) | **met** |

## DP-P6 measured (T66, 2026-12-10)

**Method.** The release bench (`digital_bench`, rebuilt after T65), one `DIGITAL_BENCH` group per process, each
pinned to CPU 2 (`taskset -c 2`), nothing else heavy running. The cases of `DP-P6.4` (`fsm`, `pipeline100`,
`flops1000`) run three times each: in the mode their rule chose, and with every domain forced `Full` (`<case>@full`)
and `Tracked` (`<case>@tracked`), each the best of three runs. `counter64`, `dpwm` and `sparse10000` ran the same way
under `DIGITAL_BENCH_MODES=1`. Logs: `/var/tmp/piperine-tmp-digperf/t66-a.log`, `t66-b.log`.

| Case | Rule's reading of domain 1 | Chosen | ns/cycle chosen | `Full` | `Tracked` | `Tracked` / `Full` |
| --- | --- | --- | --- | --- | --- | --- |
| fsm | 2 of 3 registers, share 0.67 | full | 2 651 | 2 651 | 2 913 | 1.10 |
| pipeline100 | 101 of 101, share 1.00 | full | 5 338 | 5 333 | 9 647 | 1.81 |
| flops1000 | 1 001 of 1 001, share 1.00 | full | 20 734 | 20 606 | 20 717 | 1.01 |
| counter64 | 1 of 1, share 1.00 | full | 2 203 | 2 198 | 2 214 | 1.01 |
| dpwm | 8 of 10, share 0.80 | full | 3 524 | 3 517 | 4 010 | 1.14 |
| sparse10000 | 1 of 1, share 1.00 (2 domains) | full | 2 257 | 2 246 | 2 260 | 1.01 |

The gate lines, as printed:

```
GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
```

**The threshold** stays at **0.5**. Every case of the bench commits two thirds of its registers or more on every edge,
and on every case `Full` is the faster mode, so any threshold up to 0.67 makes each chosen mode its faster one. 0.5 is
the value under which that holds with the widest margin on both sides that the bench can see. No case measured has a
share below 0.67, so the bench does not show where `Tracked` starts to pay.

**What `Tracked` does.** It never wins on the bench:
- On the four small cases it costs 1 % (`counter64`, `sparse10000`), 10 % (`fsm`) and 14 % (`dpwm`).
- On `flops1000` it costs 1 %, and on `pipeline100` 81 %. Every stage moves on every edge there, so each definition
  runs anyway, and the memo's compare and copy of every range are paid on top.

The small cases' cost is not in their definitions: one member's evaluation is a few nanoseconds of the 2 200 ns of a
cycle. The rest is the calls of the oscillator and of the unit on the engine, which neither mode changes. The
small-case target of DP-P5 (about 15x Verilator, `counter64` at 68x) is not reached by the mode of a domain.

## The run of record (T67, 2026-12-09)

**Machine and load.** The machine of the baseline: 13th Gen Intel(R) Core(TM) i5-13420H, 12 logical cores, 7.5 GB RAM,
no swap beyond the 4 GiB of the memory scope; Verilator 5.032 (`-O3`, `--unroll-count 1000000` for the 10 000 twins).
Load average 0.9 before the run; no other heavy process (`ps` checked before each run, nothing building). Release
build at `68b97f28c` (the code of T66; the documents since changed no Rust), binary `digital_bench-e36e80da0249790f`.

**Method.** One `DIGITAL_BENCH` group per process, each pinned to CPU 2 (`taskset -c 2`), under `DIGITAL_BENCH_GATE=1`
and `systemd-run --scope -p MemoryMax=4500M`: counter64, fsm, dpwm, sparse10000, chain10 (chain10 to chain10000),
flops100 (flops100 to flops10000, with `flops1000@full` and `@tracked`), pipeline10 (pipeline10 to pipeline10000,
`pipeline100_require`, `pipeline100@full` and `@tracked`). A gate that compares two cases is printed only by a process
that holds both; `DP-P4.1` (sparse10000 against counter64) therefore ran in one more process,
`DIGITAL_BENCH=counter64,sparse10000`. The heap target `digital_bench_heap` ran with `DIGITAL_BENCH_LONG=1` for
`DP-P1.2`, `DP-P1.3` and `DP-P3.3`; the capped run (`DIGITAL_BENCH_LONG=1 DIGITAL_BENCH=counter64`) for `DP-P1.1`.
The 100 000 cases and `DIGITAL_BENCH_HEAVY` were not run (instruction), so their gates are `SKIPPED`. Logs:
`/var/tmp/piperine-tmp-digperf/t67-groups.log`, `t67-heap.log`. Every process exited 0 except the heap target (below).

**Every gate line of DP-P1 to DP-P6**, as printed by the run that judges it:

```
GATE DP-P1.1 counter64 20000000 cycles under ulimit -v 2 GiB completes with probe = cycles PASS
GATE DP-P1.2 counter64 peak(20000000)-peak(2000000) = 0.0 MiB <= 16 MiB PASS
GATE DP-P1.3 flops1000 peak(10000)-peak(1000) = 0.0 MiB <= 16 MiB PASS
GATE DP-P2.1 flops10000 ns/flop <= 1.5 * flops100 PASS
GATE DP-P2.2 pipeline1000 ns/stage <= 1.5 * pipeline100 PASS
GATE DP-P2.3 flops100000 ns/flop <= 1.5 * flops100 SKIPPED (flops100000 not selected)
GATE DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS
GATE DP-P3.3 dpwm allocations/call = 0.1538 < 0.01 FAIL
GATE DP-P4.1 sparse10000 ns/cycle <= 1.2 * counter64 PASS
GATE DP-P5.11 flops1000 ratio(N)/ratio(100) = 0.79 <= 1.5 PASS
GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 1.00 <= 1.5 PASS
GATE DP-P5.11 flops100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (flops100000 not selected)
GATE DP-P5.11 pipeline1000 ratio(N)/ratio(100) = 0.78 <= 1.5 PASS
GATE DP-P5.11 pipeline10000 ratio(N)/ratio(100) = 1.18 <= 1.5 PASS
GATE DP-P5.11 pipeline100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (pipeline100000 not selected)
GATE DP-P5.11 chain1000 ratio(N)/ratio(100) = 0.29 <= 1.5 PASS
GATE DP-P5.11 chain10000 ratio(N)/ratio(100) = 0.26 <= 1.5 PASS
GATE DP-P5.11 chain100000 ratio(N)/ratio(100) <= 1.5 SKIPPED (chain100000 not selected)
GATE DP-P5.14 dpwm fused Dpwm, Never PASS
GATE DP-P5.14 pipeline100_require fused 100/100 PASS
GATE DP-P6.4 fsm chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 pipeline100 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
GATE DP-P6.4 flops1000 chosen ns/cycle <= 1.1 * min(full, tracked) PASS
```

23 lines: 18 PASS, 1 FAIL, and 4 `SKIPPED` for the three 100 000 series and `DP-P2.3`
(instruction: the 100 000 cases are not run; none is skipped for want of Verilator). `DP-P2.9` is not a gate of this
feature (V17, `device-plugins`). `DP-P5.12` and `DP-P3.1` print the constant factor, not gated.

**The one FAIL: `DP-P3.3 dpwm`, 0.1538 allocations per device call (bound 0.01).** At T75 this line printed 0.0000
(`No allocation per call`); counter64 is 0.0000 now as then. dpwm runs fused now (the `Top.pwm` instance and
its `Never` monitor, 2 members), and T75 measured it on the event engine, so the first suspect is the fused path or the
delivery of its records (`MemberCommits`, `PassGroups`, the record's decode). That is a hypothesis: no profile was
taken (T67 measures; the bound is not moved). The cause has no owner yet; the Verifier or the user names it.

**Fixed (2026-12-09, `beb26acef`).** Found with T75's counting `LD_PRELOAD` shim (call stacks, the 1 000-cycle run
subtracted from the 11 000-cycle run, `DIGITAL_BENCH=dpwm`, pinned to CPU 2): 2.0 allocations a cycle (13 calls a
cycle, so 0.1538 a call), both of one commit a cycle of the fused unit whose bytes are longer than the 16 `CommitBytes`
holds inline: `CommitBytes::copied` in `CommitCheck::plan_commit` (the commit made in the unit's call), and the `clone`
that `Queue::take_due_into` logs as `Undo::Taken` under the look-ahead's mark. T75 had named such a commit as one these
cases did not meet; fused, dpwm meets it. Neither the record delivery nor `MemberCommits`, `PassGroups` or the group
handoff allocated. The fix is T75's: `SpareBytes`, owned by the `Queue`, holds emptied buffers; a commit too long to be
held inline is copied into one (`plan_commit`, the log's copy, the host's and the start's commits), and the buffer goes
back, cleared, where the commit is applied (`apply_due`), dropped (transport, an undone insert, a marker, a commit that
never comes due) or leaves the log (`release`). The bytes and their order are the same; no test changed. The heap target
(`DIGITAL_BENCH_LONG=1 DIGITAL_BENCH_GATE=1`, pinned) exits 0:

```
GATE DP-P3.3 counter64 allocations/call = 0.0000 < 0.01 PASS
GATE DP-P3.3 dpwm allocations/call = 0.0000 < 0.01 PASS
```

**The table** (ns/cycle; ours over Verilator is the ratio the same process prints; the factor is the post-ABI baseline
of `baseline.tsv` over ours):

| Case | ours ns/cycle | ns/call | Verilator ns/cycle | ratio to Verilator | post-ABI baseline ns/cycle | factor over post-ABI |
| --- | --- | --- | --- | --- | --- | --- |
| counter64 | 2 191 | 313 | 31.5 | 69.5x | 5 267 | 2.4x |
| fsm | 2 658 | 380 | 32.3 | 82.3x | 5 967 | 2.2x |
| dpwm | 3 501 | 269 | 33.9 | 103.3x | 15 188 | 4.3x |
| sparse10000 | 2 248 | 321 | 33.0 | 68.1x | 1 670 292 | 743x |
| chain10 | 2 800 | 165 | 32.6 | 85.9x | 9 105 | 3.3x |
| chain100 | 3 315 | 31 | 71.3 | 46.5x | 44 251 | 13.3x |
| chain1000 | 8 911 | 9 | 659.8 | 13.5x | 423 614 | 47.5x |
| chain10000 | 77 772 | 8 | 6 556.7 | 11.9x | 10 749 970 | 138x |
| flops100 | 4 191 | 14 | 44.8 | 93.5x | 245 639 | 58.6x |
| flops1000 | 20 607 | 7 | 277.7 | 74.2x | 7 756 329 | 376x |
| flops10000 | 189 346 | 6 | 2 014.8 | 94.0x | 1 004 265 475 | 5 304x |
| pipeline10 | 3 043 | 65 | 34.1 | 89.2x | 29 181 | 9.6x |
| pipeline100 | 5 344 | 13 | 49.2 | 108.6x | 302 548 | 56.6x |
| pipeline1000 | 26 080 | 7 | 308.6 | 84.5x | 9 063 725 | 348x |
| pipeline10000 | 262 455 | 7 | 2 050.5 | 128.0x | 1 172 802 036 | 4 469x |
| pipeline100_require | 40 845 | 100 | 135.4 | 301.7x | 483 846 | 11.8x |

The constant factor of the aim (2x to 3x Verilator, printed by `DP-P5.12`, not gated) is not reached anywhere: 12x
(chain10000) to 128x (pipeline10000) on the series, 68x to 103x on the small cases.

**The slopes** (the bench's `SERIES` lines, each from the process of its group):

```
SERIES flops slope_ours=0.827 slope_verilator=0.826
SERIES pipeline slope_ours=0.650 slope_verilator=0.613
SERIES chain slope_ours=0.476 slope_verilator=0.788
```

Ours minus Verilator: +0.001 (flops), +0.037 (pipeline), -0.312 (chain); the target is at most +0.15, met by all three.

**The setup and the teardown of a run** (`PRINT run`, outside ns/cycle): 0.05 ms and 0.05 ms at the small cases;
4.2 ms and 5.5 ms at flops10000, 4.9 and 6.1 at sparse10000, 5.9 and 6.1 at chain10000, 5.6 and 9.2 at pipeline10000.
About 10 ms to 15 ms at 10 000 instances on the fused path, against about 50 ms on the event engine at T76; the compile of
the same cases (`compile_s`) is 33 s (sparse10000), 35 s (flops10000), 44 s (pipeline10000), 71 s (chain10000):
the front end's, V19.

**The mode of a domain** (the three cases of `DP-P6.4`, `<case>@full` and `@tracked` in the same process): fsm 2 658
chosen, 2 655 `Full`, 2 921 `Tracked`; pipeline100 5 344, 5 364 and 9 555; flops1000 20 607, 20 915 and 20 460. Every
case runs `Full` (share 0.67 to 1.00, threshold 0.50); `Tracked` pays only on flops1000, and there within 2 %.

**The evolution** (ns/cycle):

| Case | post-ABI baseline | T37 | T76 (cycle window) | T61 (fused) | now (T67) | post-ABI / now |
| --- | --- | --- | --- | --- | --- | --- |
| counter64 | 5 267 | 1 895 | 1 652 | 2 135 | 2 191 | 2.4x |
| fsm | 5 967 | 1 974 | 1 692 | 2 576 | 2 658 | 2.2x |
| dpwm | 15 188 | 5 017 | 3 931 | 3 436 | 3 501 | 4.3x |
| sparse10000 | 1 670 292 | 26 703 | 1 812 | 2 170 | 2 248 | 743x |
| flops100 | 245 639 | 47 202 | 42 593 | 4 695 | 4 191 | 58.6x |
| flops1000 | 7 756 329 | 565 467 | 488 839 | 21 589 | 20 607 | 376x |
| flops10000 | 1 004 265 475 | 15 976 203 | 12 524 674 | 205 360 | 189 346 | 5 304x |
| pipeline100 | 302 548 | 58 421 | 54 697 | 5 377 | 5 344 | 56.6x |
| pipeline10000 | 1 172 802 036 | 23 457 615 | 18 339 549 | 262 130 | 262 455 | 4 469x |
| chain10000 | 10 749 970 | 3 971 841 | 2 108 097 | 80 786 | 77 772 | 138x |

**The three user targets:**

| Target | Now | Met |
| --- | --- | --- |
| Slope at most Verilator + 0.15 | flops 0.827 against 0.826, pipeline 0.650 against 0.613, chain 0.476 against 0.788 | **met**, all three series |
| Small cases at most about 15x Verilator | counter64 69.5x, fsm 82.3x, dpwm 103.3x, sparse10000 68.1x | **not met** (GAPS V24, `fusion-widening`) |
| Wide designs at most about 100 ns per active flop | flops10000 about 18.9 ns per flop (flops1000 20.6; pipeline10000 26.2 per stage) | **met** |

**What stays open, for the user.** (1) `GATE DP-P3.3 dpwm` FAIL, 0.1538 allocations per call. (2) The small-case target
(about 15x Verilator) is not met: the small fused domains are slower than the event engine they replaced (counter64
2 191 against 1 652 at T76; GAPS V24). (3) The four `SKIPPED` gates (the three 100 000 series and `DP-P2.3`) were not
run, by instruction; they are the heavy run, and the front end's compile time at 100 000 instances (V19) is why.
