# generics (chapter 35, "Traits and generics"): notes for the tests

Base: old chapter 4 (`content.html` 1221-1540). Design: the package `receiver` of chapter 34, changed
(`/var/tmp/be-work/p35/receiver/`), and one lone file `p35/forms.msl`. Runs with `/var/tmp/round4-check/piperine-r5`, 2026-12-25.

## New blocks
- `src/lib.msl`: `impl Family` is replaced by `trait LogicFamily` + `impl LogicFamily for Family`; `worst<F: LogicFamily,
  const N: usize>(family, vdd, vs) … where N >= 1`; `module Receiver<F: LogicFamily>` with `family: F;` and
  `digital<F> for Receiver<F>`. The page shows the two changed parts; the whole file is `p35/receiver/src/lib.msl`.
  (`Family::DEFAULT` and `of_supply` of chapter 34 leave the file with `impl Family`.)
- `benches/ramp.msl` (whole): `Ratio`, its `impl`, two receivers, the `table` record.
- `piperine run ramp` (project `receiver`): `rx` reads Low 3.0e-1, Between 5.0e-1, High 5.0e-1; `ry` reads Low 5.0e-1,
  Between 5.0e-1, Between 5.0e-1; `table ttl=Some(4.000000e-1) own=None levels=4 high=true`; rows `Low Low`,
  `Low Low`, `Between Between`, `High Between`.
- Refusals (each `piperine check` after one edit of the bench): `family: 0.5` → E0187 "`f64` does not satisfy the bound
  `LogicFamily` of `F` in `Receiver`" (ramp.msl:28:14); the `impl` without `const LEVELS` → E0187 "leaves out `LEVELS`";
  `worst(…, [])` → E0127 "the `where` of `worst::<Ratio, 0>` is false" (lib.msl:60:102).
- `forms.msl` (`Window<T>`, `pick`, `at_middle`, `impl Add for Levels`, closures with `map`):
  `piperine run forms.msl --analysis transient --stop 2e-6`, record
  `g supply=true code=false pick=3.300000e0 doubled=5.000000e-1 nothing=0.000000e0 mid=5.000000e-1 low=7.000000e-1 high=2.100000e0`.

## Claims
- E0403 for `digital for Receiver` on a generic module ("the generic names of this block (`<>`) are not those of
  module `Receiver` (`<F>`)"): seen while writing.
- E0900 for `where R: LogicFamily` ("trait-bound `where` clauses are not part of the language"): `p35/e9.msl`.
- Corrected against the spec (review): operators have traits `Add`…`Neg`; `bool` has `PartialEq` and no `PartialOrd`.
- Not run, stated from the old text: `trait A: PartialEq`, `impl<T: Receiver> Describe for T` (dropped), `fn(f64) -> f64`
  (dropped from the page), `Fifo<u8, { DEPTH + 1 }>` (kept as a form).

## Try it answers
- `Ratio { low: 0.2, high: 0.4 }` in both places: last `ry` record `seen=High margin=5.000000e-1`, `own=Some(4.000000e-1)` (run).
- The two questions on `pick` and `largest` are reasoning; `largest`'s header is the old chapter's answer.

## Dropped or moved
- `Receiver` trait with `switches_at` (old listing), `larger`, `overdrive`, `dot`, `mean_of`, `widened`, `clip.msl`,
  `corrected`/`remove_offset`/`mid_ramp`/`clean`: replaced by the receiver package and `forms.msl`.
- "Generic hardware" table: its three rows are taught where they are used (`natures`, `digital`, `modules`).
- The Status box (D7) and the mistakes rows E0101 (`&dyn`), E0905 (lifetimes), E0900 (`impl Trait`, `<T as Tr>`),
  E0903 (`type`): appendix B.

## Added (2026-12-25, asked by the user): "A blank for a nature"

After the four rules of a closure. Kit `/var/tmp/book-kit/piperine` (commit 8180cdbc0); files in
`/var/tmp/lanes/book-nodes/n35/`. Three new blocks at the end of the forms, generics#12 to generics#14.

- **generics#12** `above.msl` (`fn above<N: Continuous>(a: N, level: f64) -> bool`, `Ramp`, `Asker`, `AboveTop`).
  `piperine run above.msl --analysis transient --stop 2e-6 --stream above --print-step 1e-6` (generics#13) prints
  generics#14 (the page shows lines 1 and 2): record `node=true half=false` at 1.5e-6.
- Claims: `above(clk, 1.0)` with `clk` an `in` port of `Bit` is E0187, "`Bit<bool>` does not satisfy the bound
  `Continuous` of `N` in `above`" (`n35/bit.msl`). The bound of the library's `v` is `N: Potential<Voltage>` (spec §6 rule 4).
