# Findings of the lane `execution`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says. The silent wrong values come first.

## EX-1. Silent wrong value: what the host prints decides the time points `settle` sees

- **Items:** 17.2/2, and through it 15/3 (step 4) and 15/S1. **Case:** `17-landings.msl`, check `17.2/2 a given potential`.
- **Program:**

```
module Inner(in power: Bit) { signal level: Tracked; signal high: Bit = false; }
analog for Inner { potential(level) +> if high { 1.0 } else { 0.0 }; }
digital for Inner {
    on init() { high <- true after 11.3n; }
    on settle() { emit("point", t: now()); }
}
module Top() { signal power: Bit = true; let inner = Inner(power); }
```

- **Rule:** a change of a carrier that `analog` reads makes its time a time point, and `settle` runs once at each. 11.3 ns is one.
- **Seen** (`run --analysis transient --stop 3e-8 --max-step 1e-8`): `settle` runs at 0 and 30 ns only. With `--print Top.inner.level` it runs at 0, 10, 11.3, 11.43 ns and on to 30 ns. A carrier that a `settle` reaction writes has another value in the two runs. The largest step is not kept either in the first run.
- **Where:** not confirmed in the source. A potential that nothing observes seems to leave the solve, and what it reads with it.

## EX-2. Silent wrong value: a settle phase that commits twice to one level gives the solve the first of them

- **Items:** 15/S2, 15/3. **Case:** `15-one-level.msl`, check `15/S2 a settle loop`.
- **Program:** `on settle() { for k in 0u8..2 { if k == 1 { level <- 1; } else { level <- 2; } } }`, with `level` read by `analog`.
- **Rule:** the step reads the winner under §12.1.2: `level` is 2, the last statement of the source, in digital code and in the step.
- **Seen:** digital code reads 2, the solve of the next time point reads 1.
- **Where, by reading:** `SettleCommits::boundary` in `crates/piperine-digital-solver/src/settle.rs` keeps the order in which the commits were made. The branch `fix/commit-order` changes that function; the case was not run on it.

## EX-3. Silent wrong value, known and owned: a fused unit orders the commits by statement before reaction

- **Item:** 15/3. **Case:** `15-one-level-clocked.msl`, both checks.
- **Program:** `on clk.rise() { other <- 5; level <- 1; } on clk.rise() { level <- 2; }` in a module that runs as part of a fused unit.
- **Rule:** reaction order comes before statement order across reactions: `level` is 2.
- **Seen:** `level` is 1. The same module outside a fused unit gives 2.
- **Where, by reading:** `MemberCommit::order` in `crates/piperine-transpile/src/runtime/fused.rs`. Changed on `fix/commit-order`; the case was not run on it.

## EX-4. Silent: a crossing under a false guard is located

- **Item:** 17.3/5 (§13 rule 5). **Case:** `17-false-guard.msl`.
- **Program:** `on cross(over) && never { … }`, with `never` a carrier that is false, and `over` crossing zero at 23.45 ns.
- **Rule:** the crossing is not located while the guard is false.
- **Seen:** 23.45 ns is a time point, and `settle` runs there. The reaction does not run. Without the reaction, 23.45 ns is no time point.

## EX-5. Loud: `cross` on a potential that reads no unknown does not compile

- **Items:** 16/O1, 17.3/3. **Case:** `16-constant-crossing.msl`.
- **Program:** `potential(x) +> 1.0;` and `on cross(x) { hit <- true; }`. The same with `if high { 1.0 } else { -1.0 }`.
- **Rule:** the design is legal. The constant fires nothing, the other fires when the carrier takes it through zero.
- **Seen:** `piperine check` accepts it, and `run` stops: `rustc refused the generated source … (a transpiler defect)`, `E0282`, at `let at_iterate_ = Self::cross0_block();`.
