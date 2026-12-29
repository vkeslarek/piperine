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

## Answers to the review of the gallery tables (`C.md`)

- `D.5/w4`: not changed. The flow of the hold is no branch of the design, so no program reads it; what it balances is the slope at
  the release, which `d5_transient_starts_held_and_releases_with_no_jump` holds.
- `D.6/w11`: the row says "time constant `ron · cs` per switch, 0.1 ns". `cs` charges through two switches in series, so the
  time constant of `v(x)` is 0.2 ns; the test holds that, which is what the circuit of the fence gives. The wording reads as 0.1 ns
  for the loop to a quick reader.
- `F.1/w10`: the text of the row waits for the user (§15.2 rule 4).
