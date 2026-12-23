# Gradients Baseline: the census of the tree before the feature

**Stop condition of section 2: not met, the feature goes on.** `terms_block` is generic over `RuntimeReal` and `terms` passes each param as `RealDual::<N>::constant`.

**Taken**: 2026-12-23, by reading alone, nothing compiled or run. The tree is `origin/all-join` at `3b7546972`, the language trunk with the whole host half. It is not `main`, and nothing of it is built yet. Paths are from the root of the repository.

## 1. The head and what it holds

```sh
git log --oneline -1 origin/all-join
git log --oneline 3b7546972 | grep -E "sc-g-sites|sc-g-tangent|sc-g-faults"
ls crates/piperine-ir/src/differentiate
git log --oneline 3b7546972 | grep -E "lane of host-iii|analyses\): join|sw-"
git merge-base --is-ancestor 3b7546972 origin/main
```

| Asked | Found |
| ----- | ----- |
| `spec-closure` with the linear lowering | the lowering is in (`a018c1397`, `6edd1b4e3`, `5243679c9` merge `sc-g-sites` and `sc-g-sites-wip`; the pass is `crates/piperine-ir/src/differentiate/`). `spec-closure` is not closed: `origin/sc-sm-join` is being merged into `all-join`, and phase 7d is in progress |
| `spice-models` | its commits are in the trunk; its tasks are not all marked done |
| `sweeps-montecarlo-optimization` | in (`8feb41e9d`, `9cd3578f3`): `RunSink`, `DesignStructure`, `CandidateRank`, `Optimize`, `batch_size_rc.msl` exist |
| `host-analyses`, phase 1 | in: `RunOutcome` exists |
| `host-iii` | **merged** (`2ee7f48bc`, `6a9e50780`), and the plan was written without it. Its lanes are finished, so nobody edits the transient protocol beside this feature |

Nothing here is on `main`: the last command exits 1.

What `host-iii` adds that the design does not know: a run in pieces (`crates/piperine-solver/src/protocol/transient/parts.rs`, `ProtocolParts`, holds the protocol between two calls of the host), forces on nets and nodes, waits for a host's own crossing, and analyses at the last instant (`analyses/last_instant.rs`).

## 2. The block is generic

```sh
grep -n "terms_block<R: RuntimeReal>\|RealDual::<{}>::constant" -r crates/piperine-transpile/src/print
```

- `print/analog.rs` prints `fn terms_block<R: RuntimeReal>(..)` in both of its forms; `print/analog/chunks.rs` prints its runs `terms_block<n><R: RuntimeReal>`.
- `terms` passes a continuous pin as `RealDual::<N>::seeded(v, i)`, and a real param as `RealDual::<N>::constant(name)`.
- `print/analog/param_only.rs` computes a `let` of params alone in `terms` and hands it to the block, also as `RealDual::constant`. This is the first of the three reads R2 says change form.
- `print/analog/limit.rs` prints `<site>_limit_block<R: RuntimeReal>`, which returns the proposed value, a closure and the seed. **New since the plan**: the chain of limits, where the input of one limit may read the value of another.

## 3. The owners

```sh
cd crates; ls piperine-plan/src/{plan,plan/builder,digital/events}.rs \
  piperine-transpile/src/{transpiler,print/analog,print/analog/{param_only,limit,chunks},print/digital/cross}.rs \
  piperine-analog-solver/src/{device/{ddt,assembly,delay,convolution,watch},terms/last_accepted}.rs \
  piperine-digital-solver/src/{queue,journal,store,run,engine/{instant,advance}}.rs \
  piperine-solver/src/{analyses/{adjoint,sensitivity,dc,transient/{attempt,system}},protocol/{sides,transient,transient/{retake,operating_point}}}.rs \
  piperine-api/src/{metadata,recorder,table,session/{run,operating_point,sweep,transient},batch/{design_cache,optimize}}.rs \
  piperine-cli/src/{cli,render,commands/{run,info}}.rs piperine-python/src/{lib,metadata,session,request}.rs
```

Every file that design names as existing is where design says. What has another name or another owner today:

| Design says | Today |
| ----------- | ----- |
| the printer of a crossing, `print/digital/cross.rs` | the same; it already runs over `RealDual` |
| `ParamInfo` is built in one place | in two: `Metadata::param_info` and `Metadata::operator_param_info` (a param of a module with a result, fixed at elaboration: `Structural`) |
| a host reads one analysis per session | `SessionInstant` and the live transient run `op` and others at the last instant (`crates/piperine-api/src/session/{last_instant,live}.rs`) |
| `RunSpec` gives the params of a run | `set` and `replace` of a run in pieces change them during a run |

## 4. Who lists a type exhaustively

```sh
grep -rn "PlanMode::" --include=*.rs crates -l; grep -rn "match f.mode" --include=*.rs crates/piperine-transpile/src
grep -rnE "impl.* (Run)?Sink for" --include=*.rs crates tests
grep -rnE "RunSpec \{|let RunOutcome \{|let SinkDelivery \{|let ProtocolParts \{|TransientAnalysisOptions \{|DesignStructure \{" --include=*.rs crates tests
```

| Type | Exhaustive in | So |
| ---- | ------------- | -- |
| `PlanMode` | `crates/piperine-transpile/src/print/digital.rs` (`function_name`), `src/print/library.rs` (`body`) | the feature adds no mode: a partial is one more entry of an existing function |
| `Sink`, `RunSink` | no implementation is hurt by a method with a default. Four forward to another sink and must forward the new method: `SharedSink` through the trait `SinkCell` (`analyses/adapters/hooks.rs`), `AtStartSink` in the same file, `WaitingSink` (`analyses/transient/record_waits.rs`) and `Lent` (`tests/protocol/protocol_sink.rs`) | those of the sources are edited in T5 |
| `SinkDelivery`, `ProtocolParts` | `protocol/sink.rs` (`without_sink`), `protocol/transient/parts.rs` | a field of the protocol that a lane adds has to be added there too, or it does not compile: that is wanted |
| `TransientAnalysisOptions` | its `new` alone | a new field needs one line |
| `RunSpec` | `Keys::spec` (`request/rules.rs`); `RunSpec::point` uses `..self` | one place |
| `RunOutcome` | `RunOutcome::opened`, and the destructuring of `crates/piperine-api/tests/session/outcome.rs` | both are edited in T6 |
| `DesignStructure` | `DesignStructure::named` of `compiled_design.rs`; the rest use `..` | one place |

## 5. A param read only through a derived one (GRD-17)

```sh
sed -n '/fn collect_device/,/^    }$/p;/fn net_derivatives/,/^    }$/p' crates/piperine-solver/src/analyses/sensitivity.rs
```

```msl
module Half(p: Electrical, n: Electrical) {
    unit: f64 = 1k where unit > 0.0;
    let upper = Resistor(p, n) { r: 2.0 * unit };
}

module Derived() {
    signal a: Electrical;
    signal mid: Electrical;
    let source = Vdc(a) { dc: 1.0 };
    let half = Half(a, mid);
    let lower = Resistor(mid, gnd) { r: 1k };
}
```

`half.unit` is read by no function of `Half`: the placement alone reads it, to give `half.upper.r`. `v(mid) = 1k / (2 unit + 1k)`, so `dv(mid)/d(unit) = -2k / (2 unit + 1k)^2`, which is -2.2222e-4 at `unit = 1k`.

The path, read and not run:

1. `ParamStampCollector::collect_device` asks `analytic_stamps` for the partials chained from the net of `half.unit`.
2. `net_derivatives` walks `plan.analysis().functions()`, the discrete functions. A derived param is no discrete function: a host recomputes it over `DerivePlan` when it sets a param. So the net of `half.upper.r` is not reached and the stamps are empty.
3. The fallback asks `bound.names.slots.get(&net)`. No analog function reads `half.unit`, so there is no slot, and the answer is **empty stamps under `StampPerturbation`: a derivative of 0**, where it is -2.2222e-4.

T22 turns this source into the failing test first. `gradient_derived.msl` of T7 is the same circuit.

## 6. The bytes GRD-11 compares

```sh
grep -n "gradient_" .specs/features/gradients/tasks.md
grep -n "^\[run\." tests/e2e/integrated/Piperine.toml examples/buck/Piperine.toml
```

A run without `gradients`, and the same run with it, give the same bytes. T35 and T36 take these on the merge base first, since no binary exists here:

| Bytes | Of |
| ----- | -- |
| the generated source (`Transpiler::source`) and the key it is cached by, with no request | `gradient_divider`, `gradient_edge`, `gradient_sample` of T7; `tests/e2e/twins/{sens_divider,diode_iv}.msl`; `threshold` of `tests/e2e/integrated`; `idle` of `examples/buck` |
| standard output and the CSV, on the merge base and on the head, with no request | the same designs |
| standard output less the added columns and the gradient table, and the records file, with a request and without | the ten designs `gradient_*` of T7, and the first 50 us of `startup` of `examples/buck` |

## 7. The tree after the contract

The branch was taken from `3b7546972` and stands on `origin/all-join` at `35c3af106` (merges `946441d08`, `cd3d2ea18` and `8f8780510`). Read again at T8, nothing compiled. What moved in the areas above:

| Moved | So |
| ----- | -- |
| `print/analog/param_only.rs` is gone; `crates/piperine-plan/src/prepared.rs` and `print/prepared.rs` compute every value of params alone once, in the pin `prepared:values` | design D20; sections 2 and 3 name a file that no longer exists |
| `PlanMode::Prepared` is new | the exhaustive matches of section 4 already have it |
| `EngineDigital::definitions_at` and `ParameterReach` are new: the adjoint moves the param on a copy of the store and follows the discrete functions | design D22. Step 3 of section 5 is out of date: the fallback asks no slot any more. It moves the net of `half.unit`, no function reads it, both evaluations are equal, and the answer is still a derivative of 0 |
| the analog side: `limit_slopes`, `Assembly::chain_refusal`, `accepted_flow`, `is_companion_current` | read by T13; no signature of the contract changed |
| records of one microstep are delivered in path order | `RecordPlace` counts within one statement, so an order between instances does not matter |

One sink that forwards was missing in section 4: `CallSink` (`crates/piperine-api/src/session/transient.rs`). It would have dropped every derivative of a record in silence; it forwards since T8.
