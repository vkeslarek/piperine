# Findings of the lane `values-2`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.
Silent wrong values first.

## SILENT WRONG VALUE: §3.2.17, named arguments are evaluated in parameter order

Case `values_2/s32_parameters.msl`, check `3.2.17 order written`.

```rust
fn opts(a: u8, b: Option<u8>, c: Option<u8>) -> u32 { (a as u32) * 10000 + (b.unwrap_or(7) as u32) * 100 + c.unwrap_or(9) as u32 }
// in `on init()`, `k` a `Bit<u32>` holding 1
let n = k;
r <- opts({ n = n * 2; 1 }, c: { n = n + 1; n as u8 }, b: { n = n * 3; n as u8 });
```

- Rule: "Arguments are evaluated in the order written, named ones included." `c` runs before `b`, so `r` is 10903.
- Seen: `r` is 10607, `b` ran first. The same call with positional arguments gives the written order (10309).

## §3 rule 7: a node handed back as an `f64` is `E0180`, not `E0112`

Case `values_2/s3_node_handed_back.msl`: `fn f(a: Electrical) -> f64 { a }`.

- Rule: a reference MUST NOT be handed back as a value of a `Repr` type (`E0112`, P2.9).
- Seen: `E0180` at the same place (`expected f64, found node of nature Electrical`). Refused either way.

## §3.2.18: no candidate of a method by the dot is `E0180`, not `E0161`

Case `values_2/s32_no_candidate_by_dot.msl`: two `impl`s of `Pick<u8>` and `Pick<u16>` for `S`, called `S {}.pick(true)`.

- Rule: with no candidate left the call is refused by the code of its form, `E0161` for a method by the dot.
- Seen: `E0180` on the argument (`expected u8, found bool`). The same with one `impl`.

## §3 rule 9: the message of `E0161` for a method no bound gives is garbled

Program of `values_2/s3_method_no_bound_gives.msl`. The code and place are right. The text says the reason twice
("no bound of `T` give none called `nothing` (§3 rule 9); no bound of the parameter gives it").

## Contradiction: §3.3 rule 6 (`E0180`) and §11 (`E0417`) for a `Logic` contributed

`i(p, gnd) +> bus;` with `bus` a `Bit<Logic<1>>`.

- §3.3.6: "a `Logic` where an `f64` or a `bool` is required is `E0180`". §11's table: `E0417`, the right side of `+>` is not
  `f64`.
- Seen: `E0417`, the more specific code. The case `values_2/s33_logic_in_analog.msl` uses an `analog` condition instead, where
  only `E0180` applies. Proposal: §3.3.6 says "except where a more specific code names the position".

## §3.8.6 and §3.8.7: an `Fn` bound not met is `E0180`, not `E0187`

Case `values_2/s38_fn_bound_not_met.msl`: `apply::<F: Fn(u8) -> u8>` called with `fn no(x: bool) -> bool`.

- Rule: a generic argument that does not satisfy its bound is `E0187`.
- Seen: `E0180` (`expected fn(u8) -> u8, found fn(bool) -> bool`). Refused either way.

## Low: errors of a declaration nothing uses are not reported

- `struct P<const N: f64> {}` and `struct P<T = u8, U> { .. }` with no use of `P` are accepted by `check` (§3.8.3, §3.8.4,
  `E0187`); the same list on a `fn` is refused unused.
- `const N: u8 = 1u8 / Z;` with `Z` zero, and `const A: usize = B + 1; const B: usize = A + 1;`, are accepted while nothing
  reads them (§3.9.5, §3.9.7: a const expression is evaluated at elaboration).
- The cases `s38_*` and `s39_*` use the declaration, where both are refused as the rules say.

## Low: a handle in an array or a struct field is `E0133`, twice for two elements

`let t = [a, a];` with `a: Electrical` gives two `E0133` with one message; §3.1.5 names `E0112` for a reference stored where a
value is required and `E0133` for structure. Not a case: the rules do not say which applies to a local array.

## Positions of the cases added after the review

The columns of `s3_closure_stage`, `s31_value_has_no_carrier_method`, `s32_omitted_for_a_value`, `s37_item_not_of_the_trait` and `s37_item_with_another_signature` are the implementation's: §0.3 rule 4 asks for a source location and no rule says which token. The codes follow the rules' tables.
