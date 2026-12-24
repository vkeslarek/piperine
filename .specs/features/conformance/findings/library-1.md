# Findings of lane library-1 (§22, §22.1, §22.2)

No run showed a silent wrong value. Each case below is written as the rule says, so it fails until the toolchain is fixed.

## Major

### F1. An internal error for `slew` of a value chosen by a carrier
- Rule: §22.2.10 (`x` is an operand), 22.2.10/1.
- Program: `cases/library_1/slew_of_a_conditional.msl`
  (`signal go: Bit = true; let step = if go { 1.0 } else { 0.0 }; let y = slew(step, Some(1.0), Some(1.0));`).
- Expected: accepted. Seen: `P0004` "elaboration produced an ill-formed IR: expression must be t0, found f64 (body Top derivative 0)".

### F2. `idt` refuses an `ic` that probes
- Rule: 22.2.8/4 ("`ic` and `x` are operands. They MAY probe").
- Program: `cases/library_1/idt_probes_its_initial_condition.msl` (`let y = idt(0.0, Some(v(a)));`).
- Expected: accepted. Seen: `E0414` four times: the selector `ic.is_some() && is_static()` of the definition is judged to read the probe.

### F3. `zi_nd` with no pole is refused, and the definition itself indexes past the array
- Rule: 22.2.12/2, whose example is `zi_nd(v(inp), 1u) { num: [0.5, 0.5], den: [] }`.
- Program: `cases/library_1/zi_with_no_poles.msl`.
- Expected: accepted. Seen: `E0104` five times ("the element is out of range for an array of 0 carriers"), each rendered as
  "Failed to read contents for label: OutOfBounds".
- The definition of §22.2.12 writes `ys[0] <- acc;` with no test of `D`, so the text contradicts its own example. To the user: the
  proposal is to guard that write with `if D > 0` in the definition and in `analog.msl`.

### F4. The const generics of `zi_nd` and `laplace_nd` are not inferred from the param block
- Rule: 22.2.12/3 ("`N` and `D` are const generics, inferred from the arrays").
- Program: `cases/library_1/zi_infers_its_lengths.msl` (`zi_nd(2.0, 1u) { num: [0.5, 0.5], den: [0.0] }`).
- Expected: accepted. Seen: `E0181` "cannot infer the const parameter `N`". The same for `laplace_nd(1.0) { .. }` and for a model's own
  `module M<const N: usize>() { c: [f64; N]; }` placed as `M() { c: [1.0, 2.0] }`.

### F5. A bare `None` is refused for an `Option` param of a generic module
- Rule: 22.2.9/1 ("`ic` is not trailing, so it is always written: a value, or `None`"); 22.2.5/3.
- Program: `cases/library_1/idtmod_takes_none.msl` (`idtmod(1.0, None, 1.0, None)`).
- Expected: accepted. Seen: `E0181` "cannot infer the type parameter `T` of `Option`". The same for `idt(1.0, None)`,
  `above(a, etol: None)` and a model's own generic module; a module with no generic parameter accepts it.

## Minor

### F6. A `slew` with no bound on one side warns at every solution
- Rule: §22.2.10, the table of arguments ("Left out: no bound").
- Program: `slew(go, None, Some(1e7))`, as in `cases/library_1/events_in_time.msl`.
- Expected: no diagnostic. Seen: `W0501` at every accepted solution, "the expression of a `cross` is not finite: -inf" (`climb` is `dx - inf`).

### F7. `since` of a node is `E0181`, not `E0180`
- Rule: 22.1.8/4; Part I, `E0180` ("an argument that does not unify with its parameter").
- Program: `cases/library_1/since_of_a_node.msl`.
- Expected: `E0180` at 6:13. Seen: `E0181` "cannot infer the type parameter `T` of `since`".

## The harness

A case header holds a place in the case file alone. A refusal reported inside a `std` file (`idt` with a `reset` that probes: `E0414` at
`analog.msl:264`) cannot be written as a case; row 22.2.8/2 cites the test of the front end instead.
