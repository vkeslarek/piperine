# R-4: recursive closure environments (T240)

Risk R-4 of the design: an elaboration value lowered as an enum over its leaves (P2.2) has, as the payload of a leaf, the
environment of that leaf. A closure that wraps itself in a run-time loop holds, in its environment, a value of its own
type, so the payload would contain the enum. This record reads how today's lowering runs that program and answers the
question T249 acts on.

## The probe

`q1c.msl` (written by this task; the design's author's probe was not in the repository, `baseline.md`):

```msl
fn wrap(n: u8) -> u8 {
    let g = |x: u8| x;
    let i = 0u8;
    while i < n { g = |x: u8| g(x) + i; i += 1; }
    g(10)
}
module Top(out clk: Bit = false) {
    n: u8 = 7;
}
digital for Top {
    on clk.changed() { emit("r", v: wrap(n)); clk <- !clk after 0.001; }
}
```

Each wrap captures the `g` and the `i` of its making (§1.5.14): `wrap(n) = 10 + 0 + 1 + .. + (n - 1)`.

## What today's tree does

Base: `sc-6a-docs` at `4d0319808` (the phase-5 integration `sc-5-int` plus the phase-6a text).

1. **Elaboration, in a param value.** `p: u8 = wrap(7)` is evaluated by the constant evaluator
   (`elaboration/constants/evaluator/control.rs`, `FnValue`): the loop runs at elaboration and `p` is 31.
2. **Lowering, in a reaction.** The loop stays a run-time `while`. The closure lowers to `Expression::Closure`
   (`elaboration/value/closures.rs`), the mutable locals it reads copied where it is written:

   ```
   local g$copy4: fn(u8) -> u8
   local mut g: fn(u8) -> u8
   while (i < n) { g = { let g$copy4 = g; let i$copy5 = i; |x| (g$copy4(x) + i$copy5) }; i += 1u8 }
   g(10u8)
   ```

   The IR type of a function value is `ValueType::Fn(parameters, result)`: the signature alone. The environment is not
   part of the type, so a closure that holds a closure of its own type is no recursive IR type.
3. **The run.** The transpiler prints every function value as `std::rc::Rc<dyn Fn(..) -> ..>`
   (`piperine-transpile/src/print/expression.rs`, `function_type`, `closure_value`): the environment lives behind the
   `Rc`, captured by a `move` closure that clones each function value it reads. The heap indirection is the transpiler's,
   not the IR's.

   Run with the CLI of the phase-5 merge verification (`/var/tmp/target-verify-m5/debug/piperine`):

   | `--param` | record `r` |
   | --- | --- |
   | `Top.n=7` | `v=31` at 0 and at 1 ms |
   | `Top.n=3` | `v=13` at 0 and at 1 ms |

   The host sets `n`, so the trip count is a run-time value and the wraps are made by the compiled code.

The test `control::q1c_gives_31_for_g_of_10_at_n_7` (`lang-elab-values`) holds points 1 and 2 on the tree.

## The answer for T249

Today's mechanism works because the IR never names an environment: the run-time indirection is the `Rc<dyn Fn>` the
transpiler prints. The design's lowered form names it: the payload of a leaf is its environment, and in this program the
leaf `|x: u8| g(x) + i` has the environment `(g, i)` where `g` is the elaboration value itself. The leaf set is finite
(two leaves) but the nesting of environments is not: it is `n` at run time. So the payload must be indirect, and no
finite unrolling can replace it.

**Decision: the IR enum gains a boxed payload.** One general rule, by meaning: a variant payload whose type reaches its
own enum is held indirectly (printed as an `Rc` of the payload), and no other payload is. It is decided from the type,
never from the spelling of the closure, and it covers every recursive environment the same way (a closure wrapped in a
loop, a closure passed down a residual recursion and wrapped at each level, EVAL-03 AC 6). Keeping today's mechanism
would mean keeping `ValueType::Fn` as a second representation of a closure beside the enum over leaves, with its own
dispatch (`CallValue`) and its own capture copies: two rules for one value, which P2.2 removes.

What stays from today: the capture semantics (a copy of the local at the making of the closure, ELAB-01 AC 3) and the
`Rc` of the transpiler, which becomes the print of the indirect payload. `fn` pointers (§1.2.10: a selector with no
environment) need no indirection and keep `ValueType::Fn`.
