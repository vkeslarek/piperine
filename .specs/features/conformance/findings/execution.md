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
- **Where, by reading:** a node whose potential is given directly is listed as an observable of the signal (`note_explicit_node`, `crates/piperine-language/src/elaboration/analog/observables.rs`) and written only when a host observes it (`Session::with_observed`). Without that, no `analog` code reads the carriers it reads, so their changes are no time points.
- **Seen again** in two more designs of the pair search below: a reaction on `settle` with a guard on `now()` acts at 30 ns in one run and at 6 ns in the other; a record of `settle` at 1 ns is missing in one.
- **Text:** Appendix C.2 ("time points") calls the skipped landing "as-if: no model can observe a landing that is skipped". `settle` observes it.
- **Fix:** 08edc65ed on `sc-conformance-solver-fixes`; the case was not run on it.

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

## EX-6. Silent wrong value: printing a `let` of a digital module changes its carriers

- **Item:** 15/3, 21/5. It is EX-3 seen from the host. **Case:** none: a case runs with one set of prints.
- **Program:**

```
module Clock(out clk: Bit = false) {}
digital for Clock { on clk.changed() { clk <- !clk after 2n; } }
module Cell(in clk: Bit, in d: Bit<u8>, out q: Bit<u8> = 0) { signal other: Bit<u8> = 0; let double = d * 2; }
digital for Cell { on clk.rise() { other <- 5; q <- 1; } on clk.rise() { q <- 2; } }
module Top() { signal clk: Bit; signal d: Bit<u8> = 3; signal q: Bit<u8>; let c = Clock(clk); let cell = Cell(clk, d, q); }
```

- **Rule:** `q` is 2 (reaction order), whatever is printed.
- **Seen** (`run --analysis transient --stop 5e-9`): `q` is 1. With `--print Top.q --print Top.cell.double` it is 2.
- **Where, by reading:** an observed `let` gives the body an operating-point function, and `has_analog_part` in `crates/piperine-plan/src/fusion/exclusion.rs` then leaves the module out of the fused unit, where the order of EX-3 no longer applies. With the order repaired the two runs should agree; without two writers of one level no other difference was found. The solver lane owns it. The three fixes on `sc-conformance-solver-fixes` up to 3f204743c do not touch the fusion.

## EX-4. Silent: a crossing under a false guard is located

- **Item:** 17.3/5 (§13 rule 5). **Case:** `17-false-guard.msl`.
- **Program:** `on cross(over) && never { … }`, with `never` a carrier that is false, and `over` crossing zero at 23.45 ns.
- **Rule:** the crossing is not located while the guard is false.
- **Seen:** 23.45 ns is a time point, and `settle` runs there. The reaction does not run. Without the reaction, 23.45 ns is no time point.
- **Fix:** 3f204743c on `sc-conformance-solver-fixes`; the case was not run on it.

## EX-5. Loud: `cross` on a potential that reads no unknown does not compile

- **Items:** 16/O1, 17.3/3. **Case:** `16-constant-crossing.msl`.
- **Program:** `potential(x) +> 1.0;` and `on cross(x) { hit <- true; }`. The same with `if high { 1.0 } else { -1.0 }`.
- **Rule:** the design is legal. The constant fires nothing, the other fires when the carrier takes it through zero.
- **Seen:** `piperine check` accepts it, and `run` stops: `rustc refused the generated source … (a transpiler defect)`, `E0282`, at `let at_iterate_ = Self::cross0_block();`.
- **Fix:** df3173f57 on `sc-conformance-solver-fixes`; the case was not run on it.

## EX-7. Text: a `transition` with no rise time follows its input at a transient's last instant

- **Item:** note 16.4/1. **Not run:** the command line runs no analysis there, and the host tests of this lane are not compiled.
- **Program:** `let y = transition(x);` with `x` changed by a `Dc` sweep run at the last instant of a transient.
- **Rule:** the table of §16.4 says `transition` keeps the value it has and does not follow a change of its input.
- **By reading `std/analog.msl`:** with no delay the change reaches `xd` at the next microstep, the reaction on `xd.changed()` runs because `is_static()` is false there, and with a duration of 0 the result is the new value. With a rise time above 0 the result stays, as the table says, since time does not advance. Either the table says "with a rise or fall time above 0", or the module reads more than `is_static()`.

## The search for differences between a run with its own prints and one that names everything

Each design ran with its own prints and with every potential, carrier and `let` named; records, time points and values at equal instants were compared. The binary is the lane's, which has none of the fixes above.

- **Done:** 46 pairs, 41 of them with something to compare: ten runs of designs written for the search (`Tracked`, disciplines without flow, `settle`, `cross`, `dc`, `op`), 13 cases of `cases/execution`, 11 of `cases/behavior`, four integrated projects, two benches of `operators/reactions.msl`. 36 gave the same.
- **Different:** five. EX-1 in three (`17-landings.msl` among them). EX-6 in one. In one a `let` out of the fused unit moved the time points alone, with equal records and values. No other wrong value was found.
- **Nothing to compare:** `16-constant-crossing.msl` (EX-5), an `ac` run whose prints name a discrete net (`E0801`), `pwm_filter` and `state_machine` (their ports wait for a host, `E0187`), and `20-files.msl`, whose table the CSV writer refuses in both runs ("holds a plain value where the other rows hold composite ones").
- **Not done:** 16 benches of `piperine-parity/tests` (`events`, `wraps`, `fixes`, `nets`, `bundles`, `explicit`) and all the ngspice twins.
