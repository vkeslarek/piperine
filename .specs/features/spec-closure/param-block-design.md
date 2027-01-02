# The params of an instance are one block, kept once for equal instances

**Status:** design, nothing built. Base `sc-release-memory` 68455d89b. It follows the user's rule of 2026-12-27
("guardar por alias"; "se alguém substituir um param, tem que criar um novo") and replaces the split into card and
instance params of `next-fable-shared-card.md`. Figures marked *measured* come from the generated source of
`bsim4_1000.msl` and from the sampler table of the handover (dev build, KB per added instance); figures marked
*expected* are estimates from that table and are held by the count tests of §8, never by this page.

## 1. What is measured

| Fact (BSIM4 v4.7, one instance) | Value |
| --- | --- |
| params declared | 912: 724 `f64`, 162 `Option<f64>`, 24 `i32`, one `bool`, one enum; 17 with a `where`, 8 structural |
| bytes of the params; of `prepared:values` | about 8 KB; 2 849 B |
| discrete pins that are a net of the engine today | about 940: the 912 params and about 25 private pins |
| functions that read params | `prepared:values` (855 reads), 17 `check:<p>`, 3 `d<k>.abstol`: all in the parameter cone |
| reads `terms` declares; reads its code binds | 916; 67 |
| digital engine today | names, dag, plan 670 + store 186 + readings 166 + bind names 45 = 1 067 of 1 979 KB |

So a net costs about 1.1 KB and a param is 9 bytes. Two things are true at once: almost all the cost is **that a param
is a net**, whoever shares it; and sharing removes what is left, the bytes themselves and the cone's calls.

A param cone in the hierarchy is already no matter of the engine: `Params::set` (api) walks the `DerivePlan` from the
param set down and hands every param it changed to the engine as **one** host write. The engine sees host writes only.

## 2. The rule

> The params of an instance are one **block**: one run of bytes, each param at the offset its shape gives. Two
> instances whose blocks hold the same bytes hold the same block. A write to any param of an instance gives that
> instance a block of its own, whole. Nothing asks which param a value depends on.

The block is a net of the engine like any other, the **param net** of the instance; what is shared is its bytes. Every
table keyed by a net (who reads it, tangents, change marks, observations, checkpoints) stays per instance and needs no
new case. A device sees what it sees today: a pointer for each read.

**Which params are in the block, by property.** A `PARAMETER` pin is in the block unless its shape says one of:

1. a function or a reaction reads its `DISCRETE_PIN_PREVIOUS` or `DISCRETE_PIN_CHANGED`: it hears the change, and
   a change belongs to a net;
2. it carries a flag of a net (`STRUCTURAL`, `UNTRACKED`, `RECORD_STREAM`, `RELAXED_LOOP_ALLOWED`);
3. it is an array (`element_count`);
4. a table names it where the solver itself reads a pin from the store (a tolerance or bound of a term or a
   crossing, a commit site's `minimum_delay`).

Such a pin keeps a net of its own, as today. The four are read from the shape, once per shape (`ShapeFacts`). The param
of a member of a fused unit is a `PORT` of the unit and is untouched. For BSIM4: 904 params in the block, 8 nets kept.

## 3. The reduced version: step A alone

**The params of an instance become one net. No sharing yet, no ABI change, one implementer, one session.**

- Bind makes one net per instance (`<path>.param:block`, `param = true`, its initial bytes the defaults with the
  given values written over them) and binds each block pin to a run of its bytes: a new `DigitalBinding::Field { net,
  offset }` beside `ArrayElement`. The fused units already do this for a member net (`NetSlice`, `host_target`).
- A read of the pin is `store bytes + offset`. A host write is `(net, offset, bytes)`, which `Engine::host_commit`,
  `shadow_together` and `Store::write` take today. The net keeps no previous bytes: by property 1 nobody can ask.
- A set of one param wakes every function of the instance that reads a param. That is a call the contract allows
  (ABI §8.4, "to call twice"), it writes the bytes it wrote before, and no change goes on from it.
- The name `<path>.<param>` is found by the instance's path and the shape's table (`name → pin, offset, layout`),
  built once per shape: the map `(path, param) → net` of `BindBound` goes away.

*Expected:* nets per added BSIM4 instance 940 → 34; digital engine 1 067 → about 100 KB; total 1 979 → about 1 000 KB;
the sort of names at 1 000 devices 2 s → nothing. That is roughly nine tenths of what the whole design gives the
engine. **It does not yet do what the user asked for**: each instance still holds its own 8 KB, and the cone still runs
for each instance.

## 4. The full version

**B. Equal blocks are one (the user's rule).** The store holds the bytes of a param net as `Arc`. At bind, instances
of one shape with the same given values take the same `Arc` (§6). A host write does `Arc::make_mut`: an instance alone
on its block is written in place, a shared one gets its copy. A joint write (a set of a parent's param, which the api
hands down as one write to many children) groups its instances by (old block, bytes written) and makes one new block
for each group, so instances that were equal and are written alike stay equal. A checkpoint and the shadow store
clone the `Arc`. The analog copy of a param net is the `Arc` too, swapped at delivery.

**C. The values prepared from a block are computed once for the block.** A function of the cone whose reads are its
instance's param net and session nets alone (`prepared:values`, every `check:<p>`, the tolerances) is asked once for
each (shape, function, block) in a pass of the cone; the other instances of the block take its written bytes as an
`Arc`. ABI §8.4 already says a function depends on its reads alone; one sentence is added so that it holds across
instances (§7). In a run with gradients the cone of every instance runs: tangents are per net, so per instance.

**D. The same rule above the engine.** The IR keeps the bound params of an instance as one interned set
(`Arc<[TypeConstant]>`; the printed and serialized forms do not change), the api's `Params` keeps a set's cells once
until a set replaces one, and the cell shapes once per body. Bind then finds equality by pointer.

**How each thing reaches its readers.**

| Case | What happens |
| --- | --- |
| a param given by a parent's param | the api derives it and writes it: a host write like any (as today) |
| the run's temperature, a session net, the kind of the analysis | not in the block. The cone reads them as nets; with C it runs once per block when one changes |
| a host `set` during a run | written at an instant on the shadow first (`where`s, `RESHAPE`: ABI §9.4 unchanged), then to the store; the param net is marked changed, its readers run, and the instant is a landing where an analog function reads it. The revision of a block is its `Arc`: no counter |
| a gradient by a param | the tangent is of a real of a net (`RealPlace`), now at `offset + byte` of the param net: per instance, shared bytes or not |
| a `dc` sweep over a param | the instance leaves its block at the first point and is written in place after it |
| a mismatch draw | every instance its own block: 8 KB each, where it is 1 MB today |
| a batch (sweep, Monte Carlo, optimizer) | each point is a session of its own with its own blocks; nothing is shared between sessions or threads |

## 5. Why no frame area

A frame area for the block (one pointer, params read at constant offsets) would cut the pointers of a frame from 855 to
one. It is not needed: after C the functions with many param reads are called per block, not per instance, and after
step P (§9) an analog function declares the few reads its code binds. So the device contract keeps its form: a param
is a discrete pin of linkage `PARAMETER`, a read is a pointer. The bytes behind a read pointer are immutable while a
call runs, as today: a block is written only at an instant, between calls, and in place only when one instance holds
it. Calls of different instances on different threads (ABI §12.2) read a shared block and never write it.

## 6. Equality at the bind

In B the key is (shape, the values `PlanNetlist::instance_values` gives): only the params that differ from their
default, one for a BSIM4 placed through a card with no replaced param, so the cost is by given value and not by param.
After D the key is (body, pointer of the interned set): one comparison an instance. The elaborator interns where it
binds: an `alias` with no replaced param gives one set for all its placements; a placement that replaces `w` gives
another. Equal values reached by two ways (two aliases with the same bindings) are found by the content of the set,
hashed once per set, so "grouping by equal values whatever the source" costs nothing more. The POM is not touched.

## 7. Texts

**`docs/abi/part_ii_tables.md` §5, table, row `PARAMETER`.** Old: "a net that the host writes under the pin's name,
one per instance: a **parameter**". New: "a value that the host writes under the pin's name, one per instance: a
**parameter**. The solver MAY keep the parameters of an instance in one net and one copy of the bytes for instances
whose parameters are equal; no read can tell."

**§8.4, *Purity*, one sentence added (step C).** "Two instances of one shape are one function: called with the same
bytes read they write the same bytes, under the same exception for a NaN." A check of it goes into
`piperine-abi-conformance` (two instances created with equal values, every function of the cone compared).

**Annex C, row "Parameter nets".** Old: "the store entries behind the parameters, one per instance". New: "Parameter
block: the parameters of an instance one after another, in one store entry; the bytes are shared by the instances
whose parameters are equal and copied for the one a host write changes. A parameter the shape gives a net of its own
(a flag of a net, an array, a read of its change, a pin the solver reads) is a store entry as before."

**Annex D, "Create and bind".** Old: "a parameter's by name, seeded with the given value or the pin's initial value".
New: "a parameter's is a run of bytes of the instance's parameter block, which starts at the pins' initial values with
the given values written over them".

`docs/spec/`: no text. When and where a param's bytes are kept is not observable (§1.5); §5.3.1 (`CHANGED`, `PREVIOUS`
of a param) is kept by property 1.

## 8. Names

Records, probes and reflection name a param `<instance path>.<param>` as today. The name is made when asked for, from
the instance's path and the shape's pin name. A probe reads `(param net, offset, layout)`. A set of a param is observed
under the param's name: the write knows its offset. The order of observations of one instant is by name
(`PathOrder`): a param's name is compared as text when it takes part, which is at a host's own write only.

## 9. Steps

Each for one implementer; A, P and S touch different crates and can run side by side. Every step ends with the count
tests beside `crates/piperine-api/tests/memory/instance_bytes.rs` (`HeapCounter`), for MOS1 and BSIM4, and no value
of any suite may move.

| Step | What | Tests by counts | Expected KB per BSIM4 instance |
| --- | --- | --- | --- |
| **A** | the param net (§3): solver bind, digital engine, tangent leaves, api names | nets per added instance = 1 + private pins + pins kept by property (exact, from the shape); bytes per added instance under a pinned bound; a set, a probe and a record of a param give the bytes and the text of today | 1 979 → about 1 000 |
| **P** | plan and transpiler: an analog function declares the reads its code binds (`terms`: 916 → 67) and the prepared pin; a build with gradients keeps what it declares | reads of `terms` in the BSIM4 shape, exact; analog plan bytes per instance | → about 620 (analog plan 338 → 25, frame lengths 76 → 6) |
| **S** | api: cell shapes of `Params` once per body; `ShapeView::of`, `BindShapePins::of` once per shape | `CellShape` allocations for 100 instances = those for one | → about 500 |
| **B** | shared bytes, copy on write, joint writes by group, analog copy by `Arc` | **one block for 100 equal instances, two after a `set` on one, two after the same `set` on fifty**; a `set` back to the old value need not join the blocks again | → about 480 |
| **C** | cone once per block; the §8.4 sentence and its conformance check | calls of `prepared:values` at a start for 100 equal instances = those for one; with gradients, 100 | → about 470; at a start the cone runs for one instance of a block, not for each |
| **D** | IR sets interned, api table by set, bind by pointer | distinct sets of 1 000 placements of one card = 1; IR bytes per instance | → about 350 |

What is left after D is not params: digital call plans and frames (92), analog assembly (128), LU (26), the tree.
**The goal of 100 KB is not reached by this design**; it needs the call plans by shape and a look at the assembly,
and neither is designed here. The analog instance plan and the bind names need no sharing by shape of their own once
P and A are in: there is too little left of them.

## 10. Risks

- **A changes about 80 places** that match on a pin's binding (`DigitalBinding`, `BoundNet`), 25 of them in the engine.
  It is mechanical, but it is the whole session. The tangent leaves (`RealPlace`, `NetLayouts`) need the layout of the
  param net, built from the pins' layouts once per shape.
- **The order of records.** A set observed under a name that has no rank must sort where it sorts today. Test: the
  records of a run with sets during a transient, byte for byte against the base.
- **P undoes a sentence of `params-once.md` §3** ("it keeps the reads it depends on, so the shape says what it depends
  on as before"). No reader of that fact was found; the implementer looks for one first (landings, the check of
  kernels, gradients) and stops if there is one. The transpile goldens are re-pinned exactly.
- **C relies on purity across instances.** A hand-written device that keeps a create value in the instance and uses it
  in a cone function breaks it; the conformance check finds it, and the fixtures are run through it in the step.
- **A wake that is wider** (every param reader of the instance at a set): legal, but it moves call counts that tests
  pin. They are re-pinned with the reason; no value moves.
- **A host watch on a param** fires at the host's own write; it must still fire for a param in the block.
- The figures of §9 are estimates until A is measured. If A gives much less than expected, stop and measure before P.
