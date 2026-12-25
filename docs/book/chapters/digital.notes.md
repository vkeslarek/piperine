# Chapter 8, `digital`: notes for the tests

Program: `/var/tmp/round4-check/piperine-r5` (commit 2e9c801a9), 2026-12-25. Every MSL file passes `piperine check`
except the two refused on purpose. The files as run are in `/var/tmp/bk1b/ch8/`. Every file with a clock starts with the
seven lines of `Osc` shown in the first listing; the later listings leave them out, and the page says so.
Blocks with `data-cli-lines` hold the whole output of their command; the attribute picks the lines the page shows.

## Blocks, commands and what a test must assert

| Block | Command | Assert |
| --- | --- | --- |
| `count.msl`: `Osc`, `Counter` (unchanged), bench `Count` (unchanged) | `piperine run count.msl --analysis transient --stop 257e-6 --print count --print full --from 254e-6 --print-step 1e-6 --stream state` | 257 `state` records; only the one at 2.555000e-4 has `full=true`; table rows 254/false, 255/true, 0/false, 1/false |
| `count.msl` with `Watch` (new) and `let w = Watch(full);` | `… --print full --print-step 257e-6 --stream seen` | three `seen` records: `@0 was=false full=false`, `@2.545000e-4 was=false full=true`, `@2.555000e-4 was=true full=false` |
| | `… --records count.jsonl` | lines 256 to 259 of the file: `state` at microstep 0 and `seen` at microstep 1, at 254.5 µs and at 255.5 µs |
| `pulse.msl` (new) | `piperine run pulse.msl --analysis transient --stop 5e-6 --print p --print n --print-step 5e-6 --stream edge` | `edge` at 1.000000e-6 `p=true n=2` and at 3.000000e-6 `p=false n=2` |
| `mac.msl`: `MacPipe` (unchanged) with a new bench `Mac` | `piperine run mac.msl --analysis transient --stop 7e-6 --print acc --print done --print-step 1e-6` | `acc` 0, 0, 0, 0, 2, 14, 44, 44; the same table with the three stage lines in reverse order |
| `latch.msl`: `SrLatch` (unchanged), `LatchWatch` and bench `Latch` (new) | `piperine run latch.msl --analysis transient --stop 5e-9 --print q --print qn --print-step 1e-9 --stream out` | `out` at 1.01, 1.02, 3.01, 3.02 ns |
| the loop without `after` (`loop.msl`: the two definitions without `after tpd`, outputs without initial values) | `piperine check loop.msl` | `E0339` with the printed text |
| `pfd.msl`: `Pfd3` (unchanged), bench `Phase` (new) | `piperine run pfd.msl --analysis transient --stop 4e-6 --print dn --print-step 4e-6 --stream up` | `up` true at 0.5, 1.5, 2.5, 3.5 µs and false at 0.625, 1.875, 3.125 µs; `dn` false |
| `debounce.msl` (unchanged but for the `Osc` on top, now the seven-line form) | `piperine run debounce.msl --analysis transient --stop 7e-3 --stream state` | seven `state` records, `run` 0, 0, 0, 1, 2, 3, 0 |
| | `piperine run debounce.msl --analysis transient --stop 7e-3 --stream flip` | unchanged: `@5.500000e-3 Press.db flip t=5.500000e-3 to=true` |
| `debounce.msl` with the check (`flips`, two new reactions in `Press`) | `piperine run debounce.msl --analysis transient --stop 7e-3 --print pressed --print-step 7e-3 --stream checks --all-checks` | two passing `checks` records at 7.000000e-3 |
| `pwm.msl`: `Pwm` and `PwmBench`; **changed**: the words are `u16` (`duty`, `period`, `count`, `width`), since chapter 9 runs this module at 1000 counts | `piperine run pwm.msl --analysis transient --stop 450e-6 --stream cycle` | unchanged output |
| `pwm.msl` with `PwmCheck` (**changed**: `limit` and `high` are `u16`) and `let chk = …` | `piperine run pwm.msl --analysis transient --stop 3e-3 --print pwm --print-step 1e-3 --stream checks --stream sim` | no `checks` record; `@1.900500e-3 PwmBench.chk sim finish=true` |
| | the same with `--param chk.limit=50` | 16 failing records, the first at 4.005000e-4 |
| project `logic` (`/var/tmp/bk1b/ch8/logic/`: `src/lib.msl` with `Osc`, `Debounce`, `Pwm`, `PwmCheck` as `pub module`; `benches/press.msl`, `benches/duty.msl`; the manifest on the page) | `piperine test` | `PASS press (2 checks)`, `PASS duty (20 checks)`, `FAIL tight (16 of 20 checks failed)`, `3 runs, 2 passed, 1 failed` |
| host box `verdict` (unchanged, project `rc`) | as before | `PASS (1 checks, 0 failed)` |
| `peek.msl`: `Peek` and `PeekTop` (unchanged; from the old chapter 5, where the file was `monitor.msl`) | `piperine run peek.msl --top PeekTop --analysis transient --stop 3e-6 --stream compare` | unchanged output but for the file name in the first line |
| the refused `if a == b` (`iflogic.msl`) | `piperine check iflogic.msl` | `E0180` with the printed text |
| `stream.msl`: `Stream` and `Slice` (unchanged; from the old chapter 6), `Producer`, `Consumer`, `Link` (new) | `piperine run stream.msl --analysis transient --stop 8e-6 --print clk --print-step 8e-6 --stream took` | `took` at 1.5, 3.5, 5.5, 7.5 µs with `word=Some(1)` to `Some(4)` |
| `i2c.msl`: `Sda`, `OpenDrainPin` (unchanged), `Sampler` and a bench `I2cBus` with stimulus (new) | `piperine run i2c.msl --analysis transient --stop 5e-6 --print sda --print low --print-step 5e-6 --stream sample` | `sample`: `1 Pull`, `0 Strong` three times, `1 Pull` |

## Try it

1. `debounce.msl` with the check, the bench's reactions `on at(2.0m) { button <- true; }` and `on at(4.0m) { button <- false; }` only:
   `run` reads 0, 0, 0, 1, 2, 0, 0; no `flip`; `one_flip` and `pressed` fail at 7.000000e-3.
2. `pwm.msl` (without the check) with `on pwm.fall() { emit("fall", t: now()); }` in `digital for Pwm`,
   `piperine run … --stop 450e-6 --stream fall`: records at 1.245000e-4, 2.245000e-4, 3.595000e-4.
3. `peek.msl` with `logic("10xz")` and the fields `own: same(a, a), masked: a & 0b1111u4`: `own=true masked=10xx`.
4. `i2c.msl` without `let rp = Pullup(sda);`: every sample with both pins released reads `level=z strength=HighZ`,
   and `low` stays false.

## Listings dropped or moved, and why

- The hand-drawn `stream state` tables of the counter and of the debouncer (R6): replaced by real output.
- "Many drivers: resolved nets", the `IrqLine` board: dropped; chapter 4 runs the same shape (its alarm line).
- "Driving with strength", nets 1, 3 and 4 (`AndWire`, `TriBus` with `Keeper`, conflict and instability) and
  `Resolve<X, V>` with `DataBus`: to chapter 37 (`nets`, task T24). Net 2, the open-drain line, stays and runs.
- "Walkthrough: a flip-flop with async reset" (`Dff<T>`): to chapter 35 (`generics`). Its facts about the start
  (`changed()` at `(0, 0)`, `rise()`/`fall()` not, `init()`) are in the section on the instant.
- The `Status` callout: dropped (R8).
- The events table lost its two comparisons with another language (voice rule).

## Findings about the program

1. A generic module bound by `Default` is refused for the plain types. Smallest source (`/var/tmp/bk1b/ch8/b3.msl`):
   ```
   struct S<T: Repr> { out valid: Bit, in ready: Bit, out data: Bit<T> }
   module Mid<T: Repr + Default>(rx: flip S<T>, tx: S<T>) { tx.data = rx.data; tx.valid = rx.valid; rx.ready = tx.ready; }
   module P(tx: S<u8>) { tx.valid = true; tx.data = 1; }
   module C(rx: flip S<u8>) { rx.ready = true; }
   module Top() { signal a: S<u8>; signal b: S<u8>; let p = P(a); let m = Mid::<u8>(a, b); let c = C(b); }
   ```
   `E0187`: "`a.ready` has no initial value and its type `bool` does not implement `Default`". With `Option<u8>` for
   `u8` the same file is accepted. `Default::default()` as a `u16`, `i8`, `bool` or `(u8, u8)` is refused the same way
   ("`u16` does not implement `Default`"), while `signal x: Bit<u8>;` starts at 0. The bench of the page uses
   `Stream<Option<u8>>` for this reason.
2. A bundle signal that nothing drives, `module Top() { signal a: S<u8>; }` with the `S` above, is refused with the
   same `E0187` on `a.valid`, while `signal x: Bit;` is accepted.
3. Two records of one reaction in one microstep print `flip` before `state` although `state` is emitted first
   (`debounce.msl`, `--stream state --stream flip`, at 5.5 ms). The page asks for one stream per command.
4. `piperine test` takes no `--param`; the failing run of the page is a third run table with `params`.
5. (Closed: the host box was run again with the kit, see the last section.)

## Host box, run again (2026-12-25)

The Python and the Rust program of the box `verdict` were run with the kit (`/var/tmp/book-kit/run-python.sh`,
`run-rust.sh`, commit 8180cdbc0) as they stand on the page: both print the output block, byte for byte. Files:
`/var/tmp/bk1b/host/verdict/`. Nothing on the page changed.
