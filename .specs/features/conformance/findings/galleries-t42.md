# Findings of T42, the walkthroughs of the mixed gallery (Appendix F)

A file of its own, beside `galleries.md`, so the two lanes of the galleries do not write the same one. Every run is of the binary of the lanes, not of the tests.

## 1. Loud, and the rule accepts it: a scalar port of a child cannot take an element of an array net through a module between

- Rule: a port of type `Bit` is bound to any `Bit` (§8.2), an element of an array among them, at any depth.
- Program:

```
module Inner(in a: Bit, out q: Bit = false) {}
digital for Inner { on a.changed() { q <- a; } }
module Outer(in a: Bit, out q: Bit) { let inner = Inner(a, q); }
module Top() {
    signal a: [Bit; 2];
    signal q: Bit;
    a[0] = true;
    a[1] = false;
    let outer = Outer(a[0], q);
}
```

- Expected: `op` runs and `q` is true.
- Seen: `check` accepts it; `op` ends with `the compiled design cannot bind: Device: instance Top.outer.inner: pin a of 0 elements bound to array net Top.a of 2 elements`, with no code. The element is lost when `Outer` passes its port on. An array bound straight to the module that reads it runs (`Dram` of F.3 does it).
- In the way here: `SarAdc(vin, clk[0], start[0], …)`. The harness of `gallery_f.rs` names one net for each converter instead. No entry of `GAPS.md` names it.

## 2. The specification disagrees with itself: when the crossing a jump makes fires

- F.1, one conversion, row `(t_s, 1)`: "A crossing found there fires at `(t_s, 2)`, and `cmp` applies at `(t_s, 3)`."
- §15.2 rule 4: a crossing that a change makes "fires at the time point of the step that reads the change, at microstep 0 after that step's solve", so after `t_s`.
- Seen: what §15.2 says. With `start` at 2 ns the crossing fires at microstep 0 of the next time point and `cmp` changes at microstep 1.
- The test holds §15.2 rule 4. The row is older than the rule and should be reworded.

## 3. A message that names one of two nodes: the singular `op` of F.5 with the switch open

- Rule: H5 of §16, a `Dc` of a node with no DC path fails as singular, "naming the node"; F.5 says that no node has a DC path.
- Program: section F.5 with the harness `f5`, `op` (also `dc`, `ac`, `noise`).
- Expected: `Gallery.charge.a` and `Gallery.charge.b`, two nodes apart from each other while the switch is open.
- Seen: `E0503: the linear solve returned a non-finite value: node of Gallery.charge.a, …` alone. With the switch closed both are named, and in F.2 `vc` and `mid` are.
- The test asks for the code and for `a`; it does not hold the missing name, since `E0503` says "the node" in the singular.

## 4. For the record

- The four sections of the appendix have 83 rows, not about 110: the tables of F.4 stand under no "Semantics walkthrough" heading, so the inventory has no row for them. The gallery test of `piperine-api` runs its nets.
