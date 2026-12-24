# Live Param Defaults Design

**Spec**: `.specs/features/live-param-defaults/spec.md`
**Base**: `all-join` 7d89d69d7. Every file and line below is of that commit.

## Verdict

The feature is smaller than the roadmap row suggests. The host half exists: a host write already recomputes what derives from it, judges the `where`s together, undoes on a refusal, schedules timed sets in time order and feeds sweeps and batches (`Params::changes_together`, `HostWrite`, `Session::timed_changes`, MD-69). The device ABI, `piperine_derive_3`, both sub-solvers and the prepared values of a device are untouched: a recomputed default is one more param write, and a param write already invalidates what the device prepared (`solver-live-params`).

What is missing is in the front end and in one table:

1. two classifiers call every param a later default reads structural;
2. the IR does not carry a default as an expression, nor which instance holds it;
3. `DerivePlan` knows one kind of binding, the placement's;
4. `Params` refuses a `set` of any derived param and has no notion of "held by its default until the host gives it";
5. the frozen-read refusal (§8.2.8) does not follow a default to the params it reads;
6. `sens` does not see a defaulted dependant.

## What exists today

| What | Where | State |
| ---- | ----- | ----- |
| A default that reads earlier params is kept unfolded and folded at each placement | `ParamPlan::default_over_params`, `StructureLowering::default_at`, `crates/piperine-language/src/elaboration/structure/body.rs:28,136`; `bind_params`, `structure/placement.rs:403` | Kept: it gives the elaborated value |
| The params a later default reads are keys of the body | `params_read_by_defaults`, `structure/structural.rs:786`, called by `classify_folded_param_keys`, `structural.rs:544` | Narrowed (T7) |
| The checker marks the same params structural | `crates/piperine-language/src/types/check.rs:236-241` (`default_owner`), row 7 of `POSITIONS`, `types/stage/positions.rs:175` | Narrowed (T5, T6) |
| The body's default of such a param folds over the keys | `lower_param`, `structure/body.rs:352` | Changed (T8) |
| Where a param's value came from, per instance | `ParamOrigin`, `crates/piperine-ir/src/model.rs:175`; printed and serialized only when an alias bound one (`is_shown`), "the plan and the backends do not read it" | Not reused: a new explicit list (T1) |
| A default lowered live in the placer of a module with a result | `DeferredParam::Default`, `structure/reach/placement_params.rs:119`; `default_bindings`, `structure/deferred_where.rs:30` | **Done.** Example 5 of the spec prints `Top.k structural false` on trunk. Pinned by T17 |
| A param a reader took at elaboration refuses a write | `FrozenParam`, `crates/piperine-ir/src/model/body.rs:296`; `record_frozen_params`, `structure/reach/frozen_params.rs:17`; `ParamPath::refuse_read_at_elaboration`, `crates/piperine-api/src/session.rs:254` | Extended (T10) |
| The derive plan: one binding per `ChildValue::Expression`, one function per binding | `crates/piperine-plan/src/derive.rs` | Extended (T11) |
| The derive functions and the export | `crates/piperine-transpile/src/print/derive.rs` | One function per expression (T12) |
| A host write: given params, then every binding whose reads changed, in plan order | `Params::changes_together`, `crates/piperine-api/src/params.rs:520` | Extended (T13) |
| A derived param cannot be set | `Params::refuse_derived`, `params.rs:505` | Placement bindings only (T13) |
| Which params the host gave | `Params::host_set`, `params.rs:163`, filled by `Params::apply` | Read by T13 |
| The refusal of a false `where` traced to the entries that reach it | `HostWrite::reaches`, `crates/piperine-api/src/session/host_write.rs:163` | Follows default bindings (T14) |
| `sens` refuses a param others derive from | `ParamPath::derived`, `session.rs:290`, read at `session.rs:725` | Lists defaulted dependants (T15) |
| Structural refusals of `set`, sweep, batch point, sensitivity | `ParamPath::refuse_structural`, `fixes_design`, `selects_body` (`session.rs:262-287`), all over `BodyParam::structural` and `frozen_params` | Unchanged: they follow the IR |
| Timed sets | `Session::timed_changes`, `session/host.rs:370`: each set is derived over a working table that `apply` keeps | Unchanged: `host_set` moves with the working table |
| A `dc` sweep point, a batch point | `HostWrite::one` per point (`session/last_instant.rs:271`, `session/sweep.rs`); a batch point opens from `JointParams::of(ir, compiled)` (`session/joint_params.rs:29`) | Unchanged |
| An uncompiled design | `Underived`, `params.rs:35` | Unchanged: it names the param of any binding |

## The rules as data

- **Fixed at elaboration** (spec R1): a param is fixed when it is a key of its module (`StructuralKeys::is_key`) or its type is an elaboration value (`is_text_param`, `is_held_param`, `is_module_param`, `is_template_param`, a function type).
- **Live default**: the default of a param that is not fixed, whose expression reads at least one param that is not fixed. A default whose every read is a key folds per body, as today, and is no live default.
- **Holds its default**: an instance's param with a live default that nothing bound at elaboration (`bind_params` took the `default_at` arm). Host values are not known to the IR: the host's table decides those.

## The contract

Lanes write without cargo, so these signatures are fixed here. A lane that needs another shape stops and reports.

### `piperine-ir`

```rust
/// A default the body recomputes: param `param` is `expression` over the body's earlier params (§8.1.16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveDefault {
    /// The index of the param in the body.
    pub param: u32,
    /// The default, over the body's params: it reads only params before `param`.
    pub expression: ExpressionId,
}
```

- `BodyData::live_defaults: Vec<LiveDefault>`, `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, in the order of `param`. Set by `IrBuilder::live_default(&mut self, body: BodyId, default: LiveDefault) -> Result<(), BuildError>` (the shape of `IrBuilder::frozen_param`, `build.rs:476`). Read by `Body::live_defaults(&self) -> &'a [LiveDefault]` and `Body::live_default(&self, param: u32) -> Option<&'a LiveDefault>`.
- `InstanceData::live_defaults: Vec<u32>`, same serde attributes: the indices of the params of the instance that hold their default, ascending. Set by `IrBuilder::set_live_defaults(&mut self, instance: InstanceId, params: Vec<u32>) -> Result<(), BuildError>` (the shape of `set_param_origins`, `build.rs:811`). Read by `Instance::live_defaults(&self) -> &'a [u32]`.
- No field is added to `BodyParam`, `BodySpec` or `InstanceSpec`: they are written as struct literals in every crate, and a new field would touch every lane.
- `BodyParam::default` of a param with a live default: the constant the default folds to over the defaults of the params before it, `None` when one of them has no default. Its readers are `crates/piperine-plan/src/plan/builder.rs:160` and `crates/piperine-plan/src/netlist.rs:272`; T8 reads both and keeps each right.
- Printed: a body line `live <param> = <expression>` per entry, after the `frozen` lines (`model/print/body.rs:245`); an instance gains `  live (<param>, ..)` after `params (..)`, only when the list is not empty. A design with no live default prints what it printed.
- `Ir::check`: `param` names a param of the body; no two entries name one param; the param is not `structural`; the expression is of the param's type; it reads only `Expression::Param(i)` with `i < param`, and no carrier, node, probe, local, flow or environment (the rule of `ChildValue::Expression`, `model/check/code.rs:119`); each index of an instance's list names a param with a `LiveDefault` in its body, ascending, no repeat.

### `piperine-plan`

```rust
/// What gives a derived param its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeriveSource {
    /// The placement's block: an expression over the parent's params (§8.1.19).
    Placement,
    /// The param's own default: an expression over the earlier params of the same instance (§8.1.16).
    Default,
}
```

- `DeriveBinding` gains `pub source: DeriveSource` and `pub body: BodyId` (the body whose params `expression` reads: the parent's for a placement, the instance's own for a default). For a default binding `parent == child`.
- `function_index` becomes the index of the binding's function, shared by every binding with the same `(body, expression)`, numbered in first-met order. `DerivePlan::functions(&self) -> &[DeriveFunction]`, `DeriveFunction { pub index: u32, pub body: BodyId, pub expression: ExpressionId, pub value_type: ValueType, pub first: usize }` (`first` the index in `bindings()` of the first binding that uses it, for the printed comment).
- Order of `bindings()`: instances in the IR's order (a parent before its children); for each instance, the placement bindings that give its params, then its default bindings in the order of `Instance::live_defaults`. A default binding reads what its own instance holds, so a chain inside an instance and a chain through a placement both resolve in one pass.
- `DerivePlan::readers(instance, param) -> Vec<usize>`: positions in `bindings()`, of both sources, where `binding.parent == instance` and it reads `param`. (Today it returns function indices, which were the positions; its two callers, `params.rs:405` and `params.rs:522`, only ask whether it is empty.)
- `DerivePlan::giving(instance, param)`: the **placement** binding only, as today's callers mean it (`refuse_derived`).
- `DerivePlan::defaulting(instance, param) -> Option<&DeriveBinding>`: the default binding.
- `DerivePlan::deriving(instance, param) -> Option<&DeriveBinding>`: either, for the trace of a refusal.

### `piperine-transpile`

- `DerivePrinter::text` prints one `derive_<k>_` per `DerivePlan::functions()` entry, reading the body by `function.body` (today it finds the parent instance by path, `print/derive.rs:74`), and one arm per function. The comment names the first binding. `SYMBOL` stays `piperine_derive_3`; its three parameters and its answer do not change.
- For a design where no two bindings share an expression the source is what it was. Where they do (an array of placements with one expression), the functions shrink to one: a golden that pins such a design is re-pinned once, exact, with that reason.

### `piperine-api`

- `Params::changes_together(given, derive)` walks `plan.bindings()` in order. A binding is applied when one of its reads changed in this write **and**, for `DeriveSource::Default`, its param is neither in `given` nor in `self.host_set`. The inputs are `working.parent_bytes(&binding.parent)`, unchanged.
- `Params::refuse_derived` refuses only `plan.giving(..)` (placement). A default-held param is set like any other; `apply` already records it in `host_set` because its `Changed::derived` is false.
- `Params::absorbs` is unchanged in text: `readers` now counts default bindings.
- `Params::holds_default(&self, instance: &str, param: &str) -> bool`: `plan.defaulting(..).is_some() && !self.is_host_set(..)`. Metadata keeps reading `is_host_set` and `param_origins`.
- `HostWrite::reaches` follows `plan.deriving(..)` and stops at a default binding whose param is host-given in the table.
- `ParamPath::derived(ir)` also lists, as `<param> (its default)`, each param of the same instance in `Instance::live_defaults` whose `LiveDefault` reads this param, transitively.

## Elaboration

1. **Classification (T7).** `params_read_by_defaults` keeps a read only when the later param is fixed at elaboration. It no longer runs in `classify_folded_param_keys`: a new `classify_default_reads(&with_generic)` runs after `classify_key_params` (`elaboration/elaborator.rs:190`) and repeats, together with the rule that a parent's param feeding a key of a child is a key (`params_that_feed_key_params`, `structural.rs:935`), until no key is added. `operator_keys` (`structural.rs:942`) already closes over defaults of keys and stays.
2. **The plan of a param (T8).** `ParamPlan::default_over_params` stays. `lower_param`:
   - every read of the default is a key: fold over `body_keys`, as today;
   - else lower the default with `self.values().lower_expression(scope, expr)`, the call that lowers the param's `where` two lines above, and record `LiveDefault` for the body. Key reads inside it fold through the scope's keys; reads of other params are `Expression::Param`. `BodyParam::default` is the fold over the defaults of the earlier params (`default_at` over bindings built from the plans before it), `None` if that does not fold.
   - A default the lowering cannot express is refused by name through the lowering's own diagnostic; no fallback to a fold.
3. **Placement (T9).** `bind_params` returns, with the values, the indices that took the `default_at` arm for a param whose body has a `LiveDefault`; `place` hands them to `IrBuilder::set_live_defaults` next to `set_param_origins` (`placement.rs:163-167`). The elaborated value is unchanged: the fold over the values bound before it.
4. **Frozen reads (T10).** `freeze_params` (`reach/frozen_params.rs:42`), when it lists a param of a child that the frame holds as a constant and the placement did not give, also lists the params of that child its default reads, and theirs, through `collect_params` on the default. `freeze_what_gives` then follows each to the placer as it does today. `freeze_params_of_the_instance` (`frozen_params.rs:69`) gets the same closure.
5. **The other readers of a default** are left as they are, each for a reason T16 pins with a test: `key_value` and `child_key_values` (`structure/children.rs:266-321`) read keys only, and a key's default reads keys by R1; `default_bindings` (`deferred_where.rs:30`) judges a deferred `where` over defaults; `fold_placement_params` (`reach/placement_params.rs:94`) defers what does not fold; `placement_bindings` (`structural.rs:1108`) folds for a node choice, whose reads are keys; `constants/evaluator/templates.rs:191` and `given_lengths.rs:81` fold template and length positions, whose reads are keys.

## The checker

- Row 7 of `POSITIONS` (`types/stage/positions.rs:175`) becomes `structural: false, admits: Admits::Stage(Stage::Param)`. `PositionJudge` then admits a param in a default by the row itself and no longer says "(a param read there is structural)".
- `Checker` (`types/check.rs:236-241`): the default of `owner` adds its earlier reads to `structural_params` only when `owner` is in the set or is of an elaboration-value type; repeated until the set is stable (a later default can fix an earlier owner). `deciding_presence` (`check.rs:256`) adds to the set after; the closure runs once more after it.
- The checker's set stays a subset of the elaborator's keys, as today (`types/stage/structural.rs`, module doc): the kinds only elaboration finds (a branch's kind, an initial value, an unrolled trip count) are closed over by T7.

## Amendments to `docs/spec/` (PARA REVISÃO)

Applied by T19, each with the mark `(PARA REVISÃO, live-param-defaults, 2026-12-24)`. Exact text:

**A1, §8.1.2**, replace "the default of a later param (§8.1.16)," by:

> the default of a later param that is itself fixed at elaboration (a structural param, or a param of an elaboration-value type, §8.1.19),

**A2, §8.1.2**, replace the resolution block that ends `user: "Vamos ficar com opção 1"` by:

> **Resolution.** §8.1.2 counted every param a later default reads (generics phase D fix round 2, 2026-11-24, option 1), because a default was folded once. Option 2 (`live-param-defaults`) recomputes the default at a host `set` (§8.1.16, §8.1.23), so only the default of a param fixed at elaboration fixes what it reads. **Approved**: 2026-11-24 - user: "ROADMAP `live-param-defaults` is option 2"

**A3, §8.1.16**, replace the whole item by:

> - **§8.1.16** A default is an expression over constants, const generics and earlier params (stage `param`; Appendix B.2.1, row 7); reading the param itself or a later one is `E0321`. A param that nothing binds (§8.1.17) *holds its default*: its value is the default over the values its earlier params hold in that instance, and it is recomputed when a host `set` changes one of them (§8.1.23). The default of a param fixed at elaboration is folded then, and the params it reads are structural (§8.1.2).

**A4, §8.1.17**, append:

> A param the host gave, before the run or by a `set`, no longer holds its default: it keeps the host's value until the session ends, whatever the params its default reads become.

**A5, §8.1.23**, replace the first sentence by:

> When a host `set` changes a param, every value bound from it (§8.1.19) and every param that holds a default reading it (§8.1.16) is recomputed, an instance before its children and a param before the later ones of its instance, and every dependent `where` is checked again.

**A6, §8.2.8**, in "takes a literal or a default param of the child at its value at elaboration, so a host write of such a param after the session opened is `E0803` naming the reader", insert after "such a param":

> , or of a param its default reads,

**A7, Appendix B.2.1**, row 7 becomes:

> | 7 | default of a param | `param` | no | no (`E0352`) | `E0321`; `E0323` when the excess is an `analysis`-stage read |

and the sentence before the table gains: "A param read by the default of a param that is fixed at elaboration is structural as well (§8.1.2)."

**A8, §23.1 rule 6**, replace "and every param derived or forwarded from them" by:

> and every param derived, defaulted (§8.1.16) or forwarded from them

**A9, §23.1**, append to rule 8:

> A `set` of a param that holds its default (§8.1.16) is a `set` like any other, and the param is the host's from then on (§8.1.17). No host action returns a param to its default; a new session starts from the elaborated values.

## Decision record

T20 writes MD-104 in `.specs/STATE.md`: "a param holds its default until something binds it; a host `set` recomputes it through the derive plan; only the default of a param fixed at elaboration makes its reads structural", superseding the sentence of the §8.1.2 resolution of 2026-11-24, extending MD-69. It also adds the `behaves-otherwise` rows of `crates/piperine-language/tests/support/compat_ledger.tsv` (a param that was structural and is settable: a relaxation) and drops nothing from `GAPS.md` (no L-number names this). `ROADMAP.md` is the coordinator's.

## Tests that pin option 1 today (exact re-pins, each with this reason)

| Test | Today | After |
| ---- | ----- | ----- |
| `crates/piperine-language/tests/elab_values/params.rs::a_default_that_reads_earlier_params_is_folded_per_instance` | `r` structural; the body's default of `g` reads its own `r` (`1/4`) | `r` not structural; the body lists `live g`; `BodyParam::default` of `g` is `1/2`; instance values unchanged; `Top.bound` and `Top.defaulted` list `g` live, `Top.given` does not |
| `crates/piperine-language/tests/types_modules/structural_params.rs::stage05_ac1_param_read_position_admits_only_const_row` | `[true, true, true, false, false, false]` | `base` is `false`: `follows` chooses no structure |
| `...::the_checker_and_the_key_params_agree_on_what_is_structural` | `base` a key | `base` no key; a new case where `follows` is an array length keeps `base` a key |
| `crates/piperine-language/tests/types_analog/positions.rs:52` | "admits at most `const` (a param read there is structural)" | "admits at most `param`" |
| `crates/piperine-language/tests/elab_structure/generic_modules.rs:187` | reads T16 | each default over `N` folds (a const generic is no param): unchanged, confirmed by T16 |
| `crates/piperine-parity/tests/source_structure/templates.rs:108` (`templates/defaults.msl`) | a divider over per-instance `g` | numbers unchanged (check C38) |

No tolerance moves. No golden of a design without a live default moves.

## Risks

- **A read of a default nobody listed.** Mitigation: T16 greps `\.default\b` and `default_at` under `elaboration/` and holds each site to a test; the list of "Elaboration", item 5, is the starting point.
- **Body count.** A param that stops being a key stops splitting its module into one body per value: fewer bodies, and goldens of designs that placed one module with two values of such a param change (two bodies become one). They are re-pinned exact in T21, with the two instance tables unchanged as the proof.
- **`readers` changing meaning.** Its two callers only test emptiness; T11 changes the return type so a third caller cannot read positions as functions by accident.
