# The join with 0.5.x (branch `v060/live-param-defaults`)

Base `release-051/join` (bb6786ca5), feature `live-defaults-join` (0005caec7), merge base dbdb85641. 38 conflicted paths.

## Conflicts, by group

| Group | Holds | Why |
| ----- | ----- | --- |
| IR (`model*`, `build`, `reading`, `ids`, printer, serialization, fixtures) | 0.5.x, plus `LiveDefault` | `ParamStructure` (free, by variant, whole) and `ParamProvenance` replace the boolean `structural`. Of the branch's new types only `LiveDefault` is the feature's; `LiveStart` is the rider's |
| Elaboration (`body`, `placement`, `carriers`, `structural`) | 0.5.x, the feature's rule carried in | A default stays live when its param is not whole-structural. Per-instance `ParamPlans` give the order; `defaulted` travels with `BoundParams`. The defaults of a body are folded once (8d6cd304c) |
| Types (`check`, `stage/structural`, `rows/param_default`) | 0.5.x rows and positions, feature's R1 | The row file is gone on `main` (`positions.rs` holds row 7). R1 now returns whole and by-variant reads apart, as every other position does |
| Derive plan and printer | 0.5.x | `main` already prints one derive function per shape. The feature adds `DeriveSource`, the reader index and defaults in the derivation |
| Host (`params`, `session`, `host_write`) | 0.5.x, plus the recomputation | A write visits only its readers, in declaration order, and skips a default the host overrode |
| Solvers, netlist, fusion (`bind`, `builder`, `instance`, `engine`, `state`, `netlist`) | 0.5.x | These hunks are the rider's |
| `STATE.md`, census, specification | both | The branch's MD-104 is now MD-105. The rider's sentences of the specification are left out |

## Rules of the feature that 0.5.x made needless or wrong

- One derive function per expression: on `main` already (needless to add).
- `sens` refusing `wrt` of a param a default reads (Q3, `P0010`), and the branch's extension of the session's derived set: needless,
  `sens` takes the derivatives of `gradients`. The derivative is the whole one, through the default.
- "Only a structural param's default fixes what it reads": read with three kinds on `main`. A default of a param that is structural
  by its variant is folded whole and fixes the whole of each param it reads (`w` of `p: f64? = Some(w)`); the default of an
  initial key makes what it reads an initial key.
- GAPS L126 is not closed (R7 keeps it). ROADMAP item 7 said it was.

## Choices with two readings

- A default of a param that is structural only by its variant fixes the whole of what it reads: the elaborator folds the
  default to a value, which needs every param in it. The other reading, that it fixes only what chooses the variant (one
  rule with every other position), refuses fewer writes and needs a fold of a variant without its payload, which is not
  built (corrected 2027-01-02: this file claimed it was).
- A param read by the default of an initial key is an initial key too, so it stays writable during a run. The other reading
  keeps it live, which would need the start of the run to move (the rider).

## Measured (development build, loaded machine, 0.5.1 against the join)

| Design | 0.5.1 | join |
| ------ | ----- | ---- |
| `check`, a placement writing 40 000 params | 4.8 to 9.2 s | 4.9 to 8.6 s |
| `check`, 40 000 defaults that read nothing | 3.6 to 5.8 s | 3.9 to 6.6 s |
| `check`, a chain of 10 000 defaults | 1.1 s | 1.4 s (8.1 s before the scope's params were shared) |
| `run`, a chain of 2 000 defaults, cold | 9 s, 279 kB of Rust | 22 s, 629 kB: one derive function per default |
| `run`, `Bsim4`, `Bjt` and `Diode`, cold | same generated size and result | |

## Proposal for L126 (an amendment of §8.2.8; approved 2027-01-02, not built)

**What the first attempt found (2027-01-02).** The cost below is too low. A param a bound value reads through an instance
is made a key of its module (`structure/structural.rs`, `is_read_through_an_instance`), so it stays structural however the
derive plan follows it. Taking it out of the keys also takes out the keys that feed it (`add_keys_that_feed_keys`), and a
body then shared by instances whose params differ folds the reading value over one instance's items. It needs one of: the
host deriving the values that read a sibling once at `open`, or elaboration folding them per instance. Unfinished code
(IR, plan, transpile and host sides written; elaborator not working) is on `v060/live-param-defaults-l126-wip`.

**Rule.** A value of a placement block, or a default, that reads a public param of a placed instance is *derived* from that
param, as one that reads the module's own params is: the host's `set` of the source recomputes it. The instances of a module are
derived in the order of those reads, not in source order.

```
let first  = Leaf(a) { r: 1.0e3 };
let second = Leaf(b) { r: first.r * 2.0 };   // today `first.r` is E0803 after `open`
// set first.r = 5e3  =>  second.r is 1e4, and nothing is rebuilt
```

**Cost.** The derive plan joins a child to its parent's params; it would also join a child to a sibling's (and a grandchild's),
order instances topologically, and follow those edges in the host's reach of a write, in sweeps and in gradients (`d second.r /
d first.r`). No syntax and no ABI change. A design that takes today's refusal starts to run; none changes its numbers.

**Stays refused or fixed.** Cycles (`E0332`, as now). Reads at a position that needs a constant at elaboration (rows 1 and 8:
array lengths, widths, indexes) stay structural. Arrays of instances (`cells[i].r`) and reads through a child of a child stay
folded and refused, until asked for.

## The rider `initial-values-live`: left out

Branch `origin/initial-values-live`, head `b1204774f392cfe766ff76608ff4612247d9b72a`. The merge commit makes git count its
commits as merged, so it is recorded here. Each behaviour of its tests, against 0.5.1 run on the same source:

| Behaviour | 0.5.1 |
| --------- | ----- |
| `--param` of a param an initial value reads, through a default too (15/36, 22, 9) | same result |
| A batch of such a param: each point starts at its own value | same result |
| A fused unit starts at the value given | same result |
| Nodes and carriers of two instances start at their own values | same result; one body per value, not one for all |
| `where` of an initial value judged per instance (`E0231`, names `Top.b.code`) | same result |
| An array length that reads the param keeps it structural | same result |
| A `Session.set` of such a param before the run moves the start | refused by name, `E0803` (`session/initial_params.rs`) |
| A derivative (`sens`, `gradients`) by such a param | refused by name, `E0809` |
| IR, plan and solver errors of a live start | not applicable: there is no live start |

No behaviour is missing without a refusal, so GAPS takes no new row.
