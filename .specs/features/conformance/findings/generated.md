# Findings of the lane `generated`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.
Seen with the prebuilt `piperine-conformance-bin`; no test of this lane was built with cargo.

## Critical, a silent wrong value: an `f64` constant that holds a NaN loses its bits in the run (§3.9.6, §3.9.7, P3.10)

```
const X: f64 = -0.5;
const L: f64 = X.log2();
const HELD: bool = L.encode()[63];
module Top() { signal x: Bit<f64> = -0.5; }
digital for Top { on init() {
  require("run", x.log2().encode()[63]);
  require("folded", HELD);
  require("const read in the run", L.encode()[63]);
} }
```

Expected: the three pass, because a use of a constant is a copy of its value (§3.9.6) and an elaboration and a run give one result bit for bit.
Seen: the first two pass and the third fails, with no diagnostic. The bits of a NaN are implementation-defined (§1.1.8, G.69), but here one value has
two patterns. `f16`, `f32` and `f128` keep the sign: each was tried with a NaN whose sign bit is set, and `-(X.log2())`, whose sign bit is clear in
`f64`, is kept in `f64` too. Of 1600 drawn expressions 7 differ, each with an `f64` NaN on the way; the other 1593 are equal.

## High: `P0004` for a range index on an array literal (§1.5.9)

`signal x: Bit<u8>; signal t: Bit<[u8; 2]>;` with `t <- [x, x, x][1..3];` in a reaction gives `P0004`, "expression 3 has two parents: a value
used twice is a local". Expected: accepted. `{ let held = [x, x, x]; held[1..3] }` is accepted. The case is
`expressions::a_range_index_on_an_array_literal_gives_its_elements`; the drawn set writes the form with the `let`, so that this fault does not hide the
1600 comparisons.

## High: a placement is accepted where its row refuses it (B.2.1 rows 6, 17, 19, 22)

With `module One() -> f64 { 1.0 }`, each of these is accepted with no diagnostic:

| Row | Program | The row says |
| --- | --- | --- |
| 6 | `let t = include_str(if One() > 0.5 { "one.txt" } else { "two.txt" });` in a module | `E0611` |
| 17 | `on cross(a, ttol: One() * 1p) { }`, and `etol` | `E0444` |
| 19 | `convolve` with `One()` as `steady`, as `reltol`, or choosing between two closures for `second_integral` | `E0458` |
| 22 | `on s.changed() && (One() > 0.5) { }` | `E0350` |

## High: a stage is accepted where its row refuses it (B.2.1 rows 16 and 22)

- Row 22, at most `continuous`: `on s.changed() && (ac_stim(1.0) > 0.5) { }` is accepted; expected `E0450`.
- Row 16, at most `solve`: `if ac_stim(1.0) > 0.5 { v(a, b) +> 1.0; } else { i(a, b) +> 1.0; }` is accepted; expected `E0414`.
- Row 16, emits "no": the same selector over `fn note(x: f64) -> f64 { emit("trace", v: x); x }` is accepted; expected `E0601`.

## High: `P0004` for a name in the initial value of a bundle field (B.2.1 row 10)

`const ONE: f64 = 1.0; struct Wires { out level: Bit<f64> = ONE } module Top() { signal wires: Wires; }`

Expected: accepted. Seen: `P0004`, "a name the resolver left unresolved reached the checker with no diagnostic". A literal in place of
`ONE` is accepted. The seven programs of this position all end there.

## Medium: `P0004` for an `emit` in the closure of `convolve` (B.2.1 row 19)

`let y = convolve(a, |t: f64| t * note(1.0), 1.0, |f: f64| (1.0, 0.0));` gives `P0004`, "a function value whose body belongs to the
code that calls it is read as a value". Expected a diagnostic of the language. Found by hand and held by no case: the generated program of the row
chooses between two closures, and is refused as its row says.

## High: a structural param is refused (B.2.1 rows 1, 2 and 4, §8.1.2)

The rows marked with a dagger accept a param, which becomes structural. Each of these reads `n: usize` of its module and is refused:

| Row | Program | Seen |
| --- | --- | --- |
| 1 | `t[..n]` | `E0188` |
| 2 | `w: UInt<{ n }> = 1;` | `E0180` |
| 4 | `Leaf(nodes[n])` | `E0188` |
| 4 | `i(nodes[n]) +> 1.0;` | `E0188` |
| 4 | the index of the target of a definition | `E0188` |
| 4 | `on lines[n].changed() { }` | `E0188` |

The list of §8.1.2 does not name the bound of a range index, though row 1 has the dagger: the two may need one wording.

## Medium: an `emit` in a guard is refused (B.2.1 row 22)

`on s.changed() && (note(1.0) > 0.5) { }` gives `E0601`. The row names the guard and says "Emits: yes".

## Low: another code than the one of the row

| Row | Position and construct | The row says | Seen |
| --- | --- | --- | --- |
| 1 | the length of `[0.0; N]`, any stage after `param` | `E0188` | `E0180` |
| 1 | the same, a placement | `E0352` | `E0180` |
| 1 | a discriminant: an `emit`, a placement | `E0601`, `E0352` | `E0188` |
| 4 | the template of a placement: a placement | `E0362` | `E0321` |
| 4 | the index of the target of a contribution or a definition: an `emit` | `E0601` | `E0188` |
| 18 | a trip count: an `emit` | `E0601` | `E0416` |

## Low: one fault reported twice

Rows 1, 2 and 16 give two diagnostics for one fault (`E0188` twice, `E0188` with `E0601` or `E0352`, `E0103` twice, `E0414` twice). The cases accept
it: they ask only that the code of the row be among those given.

## Low: `fold` annotated with another type gives two codes (Appendix H.5)

A `fold` over `u8` whose result is annotated `bool` gives `E0180`, as wanted, and `E0187` beside it. The case accepts it.
