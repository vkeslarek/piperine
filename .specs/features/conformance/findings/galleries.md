# Findings of the lane `galleries`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.

## 1. SILENT WRONG VALUE: the initial value of an `out` port of type `Option<T>` is lost

Items: `E.2/w2`, `E.3/w7` (their harnesses write such a port); Part III §5.2 (the `= value` is the drive's first commit).

```rust
module Src(out d: Bit<Option<u8>> = Some(1)) {}
module Top() {
    signal d: Bit<Option<u8>>;
    let s = Src(d);
}
```

`run x.msl --analysis op --print d`: the rule says `Some(1)`; the run prints `None`, with no diagnostic. A transient prints `None` at
every row until something commits the port. A tuple or an array port (`out a: Bit<(u8, u8)> = (3, 4)`) and a
`signal i: Bit<Option<u8>> = Some(9)` hold their values. Seen on both binaries of `/var/tmp` (`piperine-conformance-bin` and
`trunk-check/piperine`, commit `d4a7b45cb`).

Consequence seen: `tests/fixtures/gallery_runs/e2.msl` and `e3.msl` (`out d: Bit<Option<u8>> = Some(1)`) read `None` until the first
reaction commits `d`, so `every_fence_of_e_runs` (`crates/piperine-api/tests/session/galleries.rs`), which expects `shown == 1` at
2.5 ns, cannot pass on these binaries. Not run here (no cargo).

## Rows cited to a gap or not asserted whole

- `D.2/w13`, `D.3/w19`, `D.5/w14` (gradients) cite `gap:H8`.
- `D.3/w16` is tested on the same `idtmod` call in a module of its own: the model's `ph` is private (`E0343` from the host).
- `D.5/w13`: the clause "also at a transient's last instant" (§16.4.2) is not run.
- `E.7/w2`: the independence of `Driven::strongest` from the order is not exercised: a design has one instance-path order.
