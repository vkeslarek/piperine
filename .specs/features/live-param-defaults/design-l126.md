# L126: a value that reads a sibling's param stays live (design)

Rule approved by the user on 2027-01-02 (`join.md`, "Proposal for L126"). This page chooses the road, says why no wrong
value can pass in silence, and lists the tasks. Base: `v060/live-param-defaults` (6da7c7903). Nothing here is built.

```
let first  = Leaf(a) { r: 1.0e3 };
let second = Leaf(b) { r: first.r * 2.0 };   // set first.r = 5e3  =>  second.r is 1e4, nothing rebuilt
```

## Why the first try stopped, in one paragraph

Today `first.r` is a key of `Leaf` only because a bound value reads it (`types/stage/structural.rs`: `needed` is the
constant positions *and* every bound value; `structure/structural.rs`: `is_read_through_an_instance` makes it a key,
`add_keys_that_feed_keys` makes what feeds it a key). That is what makes today's fold right: a body holds the constant
of `g.n` (`reach/instance_items.rs`), and two instances share a body only when every key is equal. The try took the
param off the keys and kept the fold, so a parent body shared by two instances with different params folded `first.r`
once. It also filled a param that waits for a child with `TypeConstant::Integer(0)` until the body was known.

## The road: the value is never in a body; elaboration computes it per instance, the host on each change

Of the two roads named, this is "elaboration folds them per instance", with one precision: **per instance in the
instance walk (`placement.rs`), never per body**. The walk already evaluates each `ChildValue::Expression` once for
each instance into the flat table; a sibling read adds the sibling's value of the same parent instance to what that
evaluation reads. The host recomputes at a `set` through the derive plan, as it does for a value over the parent's
params. No body is lowered, keyed or compiled for an instance.

Not chosen, "the host derives every such value at `open`": the instance table would hold no value for those params
until a host opens the design. `piperine check`, the `where` of each instance (`E0231`), the IR print and the netlist
read that table before any host exists, and the derive functions are compiled Rust that `check` does not have. Every
one of those readers would need a state "not known yet", and that state is where a silent zero lives.

## Which reads are live (one classification, in the elaborator)

A read `g.n` is **live** when all of these hold; any other read is what it is today, unchanged:

1. It is written in a bound value (Appendix B.2.1 row 8) or in a default (row 7), and the param that value is given to
   is no key of its module after the fixpoint of `classify_key_params` (not structural, not by variant, not initial).
2. `g` is an instance the module places by name, and `n` is a `pub` param of it: no element of an array of instances,
   no child of a child, no `let`, no result (these stay folded, as approved).
3. `n` is no key of the module of `g` for another reason (a constant position reads it, or it feeds a key).

So the checker stops putting bound values in `needed`; it hands the elaborator the reads of bound values and defaults
apart. A bound value given to a key still makes what it reads a key, because `params_that_feed_key_params` already
reads through instances. The fallback of every doubtful case is today's behaviour, which is right and refuses the
write by name (`E0803`).

## A wrong value in silence: excluded by four locks

- **L1, no constant for a live param.** The one function that gives a body the constant of `g.n`
  (`hold_instance_items`) serves a param only when it is a key of the module of `g`, or frozen (a literal, or a default
  over frozen params: the same in every instance, and the host refuses its write). For any other param it holds no
  value, and a reader that needs one is an internal error with the path, not a number.
- **L2, no placeholder.** In the walk a param not computed yet is absent (`Option`), in a table of its own
  (`PendingParams`); a read of an absent one computes it first, one being computed is `E0332` with both spans, and the
  flat table is written only from values that exist. `Integer(0)` as "later" is removed.
- **L3, the IR says it.** A live read is `Expression::Param(InstanceRead::FIRST + k)` (the try's type). `Ir::check`
  refuses one anywhere but a `ChildValue::Expression` or a `LiveDefault`, and refuses one that names a structural or
  initial param of the child.
- **L4, the test of the failure itself.** One parent module placed twice with different params, each with the two
  leaves above: the table, a run and a `set` give each instance its own value.

## Compile time

New work is one walk of the bound values in the checker, and one evaluation for each live value of each instance.
No body is added. A design that reads siblings gets *fewer* bodies than today (`Leaf~r=1000` and `Leaf~r=2000` become
one `Leaf`), so its names in the IR print move; instance paths, records and numbers do not. The 500 equal parts read
no sibling: their keys, bodies and generated source must be byte-identical, and T2 holds that.

## Order with `v060/front-end-time`

That branch works in the same files (`structure/structural.rs`, the constant evaluator, `session.rs`) and is a speed
feature whose numbers are the gate of this one. It goes first. L126 starts from its head, and until then only T1
(checker, no behaviour change) may be written. Never the two in `structural.rs` or `placement.rs` at once.

## Tasks (Sonnet writes, Opus verifies; fewest tests for the most behaviours)

| Task | What | Test that proves it |
| ---- | ---- | ------------------- |
| T1 | Checker: `InstanceReads` holds the reads of constant positions and those of bound values and defaults apart. The elaborator still takes both: no behaviour moves | one table test in `types`: three sources, the two sets of each |
| T2 | Elaborator: the classification above; `LiveReads` of each module | key census: the design above has no key; a value given to a key makes its source a key as today; the 500 parts have the same keys, bodies and generated source as before, byte for byte |
| T3 | IR, plan, transpile: `InstanceRead` from the try, read again; lowering of a live read in `lower_over_params`; L1 and L3 | `Ir::check`: a planted `InstanceRead` in analog code and one naming a structural param are refused; a live param has no entry in `InstanceItems` |
| T4 | Placement: `PendingParams`, on demand per instance, bound values (row 8) | L4 on the instance table; `second` written before `first`; a cycle is `E0332` |
| T5 | Derive plan and host: the edge to a sibling, order by reads, the reach of a write, a `dc` sweep, `sens` and `gradients` through it; a frozen read still refuses | one host target: `set first.r` moves `second.r` and a grandchild given `{ x: r }`; the sweep; the derivative against a difference; `E0803` where `first.r` is also read by code |
| T6 | Defaults (row 7): a param of the module that reads an instance the module places waits for that child | the table and a `set` for `r: f64 = first.r * 2.0`; a default and a child that need each other are `E0332` |
| T7 | Close: the amendment of §8.2.8 without its mark, GAPS L126 out, CHANGELOG 0.6.0, the measured times of the 500 parts and of a board of 500 pairs that read a sibling | the two times in `verification-060.md`; no new test |

## For the user

1. The text of the amendment (below, and in `docs/spec/part_iii_structure.md` marked for review).
2. T6: the approved rule names defaults. They cost the one hard piece (a parent's param that waits for its child). It
   is planned last, and the feature is useful without it. Build it now, or when asked for?

## The amendment as written

> **Amendment.** §8.2.8, §8.1.2: a read of a `pub` param of an instance the module places by name, written in a bound
> param value (row 8) or in a default (row 7) of a param that is not fixed at elaboration, fixes nothing. The value is
> *derived* from that param (§8.1.23): a host `set` of it recomputes the value, each param after those it reads, whatever
> the order of the source; params that need one another are `E0332`. Where the value is given to a param fixed at
> elaboration, and in every other position of rows 1 and 8, the read is a constant as before, and so is a read of an
> element of an array of instances, of a child of a child, and of a named expression.
