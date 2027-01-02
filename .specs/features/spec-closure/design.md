# Spec Closure Design

**Spec**: `.specs/features/spec-closure/spec.md`
**Status**: Approved by the user on 2026-12-11 ("Ok, estou de acordo e aprovo. Assim que terminar, pode pausar o spice models, começar essa e tocar ela", after the review doc "spec-closure — o que muda na linguagem" and this task breakdown; the answers to the 27 questions and the amendments of 2026-12-11 are applied). Implementation in progress on `feature/spec-closure`.

Written from `/var/tmp/spec-closure/rounds/model-v9.md` with the edits of `critique-v9.md` applied. Section numbers
written `model §n` point into that file; `P1.5` is statement 5 of principle P1. Paths: `src/` is
`crates/piperine-language/src/`, `std/` is `crates/piperine-language/std/`, `spec/` is `docs/spec/`. Every file and
line cited was checked to exist at `main` c4cb78069. Names of new types are proposals; the names of existing ones are
the code's.

---

## Architecture Overview

Today the front end gives one construct several meanings: an expression is checked by one of five placement matrices,
evaluated by the constant evaluator or by one of five inliners depending on where it stands, and refused by name where
none of them has a case (522 rows). The design replaces that with one pipeline in which each fact has one owner.

```mermaid
flowchart TD
    SRC[MSL source + std/*.msl] --> POM[pom/ Design: names resolved by declaration identity. P1]
    POM --> CHK[types/ check: one binder, expected types, method lookup by rank. P5, P1.9]
    CHK --> STG[types/ stage inference over typed expressions. P4]
    STG --> T1{{T1: position table as data}}
    CHK <-->|demand: lengths, const arguments| EV[evaluation/ partial evaluator. P3]
    T1 --> EV
    EV -->|known value| CTX[const contexts, generation, unrolled loops]
    EV -->|residual IR + leaf sets, selectors, environments. P2| IR[piperine-ir Ir]
    IR --> TAN[piperine-ir tangent: ddx as forward tangent of the residual. P3.9]
    IR --> PLAN[piperine-plan: BodyPlan, FusionPlan: whether an instance is fused is decided here. P5.3]
    PLAN --> TR[piperine-transpile: Rust, text leaf of a record. P2.9]
    TR --> ABI[piperine-abi device library]
    ABI --> SOL[solver crates + api: the F9 fixes]
```

**The five principles, in one line each.**

- **P1 Declared names.** A name is a keyword or a declaration; what the engine provides is declared in `std` as
  `extern "intrinsic"`, operators included.
- **P2 Elaboration values.** A value with no `Repr` is a selector over a finite set of leaves (sites of the source)
  plus an environment; reading or calling it dispatches; only a use that makes structure needs one leaf.
- **P3 One evaluator.** One partial evaluator gives the value language its meaning in every position; a position is
  required, conditional, specialised or residual; `ddx` is the forward tangent of the residual.
- **P4 Stages.** Every expression has a stage on one ordered list; every position states the latest stage it admits
  and one code.
- **P5 One callable, one instance.** One rule binds and types every call; a placement is always an instance.

**Approaches considered.** All three deliver the same scope.

| Approach | What it is | Verdict |
| --- | --- | --- |
| A. The five principles (recommended) | Replace the exception clusters by P1 to P5, then close every decision inside them | Chosen. Nine adversarial rounds; the critic's last verdict is SATISFACTORY. Leaves 13 listed exceptions against 96 + 68 counted today |
| B. Fix the 179 decisions and 522 refusals one by one | Keep the five matrices, two evaluators and five inliners; add the missing cases | Rejected. Each of about 25 added forms needs a row in up to seven places; the user's second mandate ("casos especiais demais") is not met |
| C. The principles, but P3 before P2 as two phases | Land the evaluator for `Repr` values first, elaboration values after | Rejected. Two lowerings of expressions would coexist for a whole phase. The split by position family (phase 6) avoids it |

**Where the rules run.** Every rule a user sees is in `piperine-language` (check or elaboration), `piperine-ir`
(`Ir::check`, the tangent), the solvers or `piperine-api`, each reached by the crate's own tests. `piperine-cli` stays
a shell.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --- | --- | --- |
| `LanguageItem::PATHS`, `LanguageItems` | `src/pom/language_items.rs:19`, `:686` | Kept as the one link table from an intrinsic declaration to its engine body; loses `ItemShape` and `CoreFunctionClass` (`:627`, `:669`), which `#[stage]` replaces |
| `IntegerFolder` | `src/types/value/lengths.rs:72` | Widened in phase 3 to const generics at an instantiation (SM-06); deleted in phase 6 when the evaluator answers the checker |
| `Differentiation`, `Variable` | `crates/piperine-ir/src/differentiate.rs:81`, `:32` | Kept and rewritten around the tangent rule (phase 2). The IR crate survives the redesign, so this work is final |
| `float_row` / `Ieee754` path of `piperine-numbers` | embedded runtime | `f64` at elaboration goes through it (P3.10, CD-72) |
| `RealDual` | `crates/piperine-transpile/src/runtime/real.rs` | Unchanged: the tangent is IR, not a runtime type |
| `ToleranceContract`, the parity twins | `crates/piperine-parity` | The oracle for every numeric move (CD-104, CD-5, CD-8); no tolerance is retuned |
| `ShiftGenerator`, `ExactOracle` | `crates/piperine-numbers-fixtures` | Operands of the bit-equality target (EVAL-09) |
| `FusionPlan` | `crates/piperine-plan` | Takes the frame-merge choice that `structure/hoist.rs` makes today as a language rule |
| `RefusalOwner`, the `*Form` enums | `src/refusal/forms.rs` | The table shrinks family by family; the guard over it stays and pins the end state |
| The guards and their allowances | `crates/piperine-repository-guards`, `allowances/piperine-language/builtins_not_declared_in_std.tsv`, `std_items_found_by_spelling.tsv` | Both allowance files reach zero rows in phase 4 and are deleted; the ratchet does the checking |
| `tests/support/code_owners.tsv`, `unswept_count.txt` | `crates/piperine-language/tests/support/` | Nine codes re-owned (CODE-01); the count reaches 0 (REF-10) |

### Integration Points

| System | Integration Method |
| --- | --- |
| `docs/spec/` | Amended per phase (see "Spec amendment plan"); `spec/` never states a rule the branch's code lacks by more than the phase in progress |
| `docs/abi/` | Part I gains the text leaf of a record field and the layout of an enum without `Repr` as a record field; §2.5, §5.3, §7.1, §9.2, §10, §13 amended as decided |
| `piperine-ir` | `Option` becomes an ordinary enum type; an elaboration value lowers to an enum over its leaves; a `str` chosen at run time is an `EmitField::Value` of `ValueType::Text`, the index into the design's text table, and `EmitField::Text` stays the fixed text (PARA REVISAO, 2026-12-22); the "a site is used once" check goes (`model/check/code.rs:221`) |
| `piperine-transpile` | Prints the new IR forms; the text leaf of a record; the IR function name carries its trait (CD-18) |
| Solvers and `piperine-api` | The F9 fixes; `ttol` and `dt_min` run keys; warnings as `sim` records |
| `spice-models` (`~/Git/piperine-spice`) | Consumes phases 1 to 3 at the merge point (see "Phase plan") |
| The Book | Changed only in phase 11, behind the Book review gate, artifacts republished |

---

## Components

### P1. Declared names

- **Purpose**: every name resolves to a keyword or a declaration; the compiler knows a `std` item by the identity of
  its declaration.
- **Location and what lands**:
  - `std/core.msl`: `extern "intrinsic" struct` for `bool`, `str`, `Event`, `UInt<const N: usize>`, `Int<..>`,
    `Float<..>`; the traits `Nature`, `Discrete<V>`, `Conservative`, `Fn`, `Probe`, `RecordFields`, and by amendment A4
    `Potential<Q>`, `Flow<Q>` and `Continuous` (below, "Amendment A4"); the carrier traits
    `Changes<V>`, `Shared<V>`, `Conserved` with their three blanket impls (P1.5); `As<T>`; every intrinsic `fn` and
    `module` with `#[stage(..)]`.
  - `std/traits.msl`: `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` (`<Rhs = Self, Out = Self>`); `PartialOrd::{lt, le, gt,
    ge}`; `Zero`, `IntoIterator<T>`; `LogicalOr`, `LogicalAnd` (`<Rhs = Self, Out = Self>`, the right operand an
    `F: Fn() -> Rhs`, P1.16) with the `bool` impls written in MSL (`if self { true } else { rhs() }`) and the `Event`
    impls `LogicalOr for Event` and `LogicalAnd<bool> for Event` with intrinsic bodies; `Try<T, R>` and
    `enum ControlFlow<C, B>` (P1.17); `Omittable` and `Lift<U>` (P1.18, P5.1).
  - `std/numbers.msl`: one impl per operator and number type with intrinsic bodies; the associated constants; the
    `As` impls, one per row of §1.4.5; the surveyed methods (open question 11).
  - `std/io.msl`: `Integer`, `RecordValue` and `TableRow` leaf impls. `std/option.msl`: `Option` is a plain enum with
    `#[derive(..)]`, its layout the derived-enum rule of §2; its H.4 methods written in MSL (the `extern "intrinsic"`
    markers go); its impls of `Try`, `Omittable` and `Lift` in MSL; `expect` deleted (line 24). `std/values.msl`: the two `impl Bit` blocks stay; `SFix`, `UFix` arrive in
    phase 8. `std/prelude.msl`: unchanged in form; the `uN`/`iN`/`fN` family is answered by the resolver.
  - `src/msl/`: grammar for `extern "intrinsic" trait`, `#[stage(S)]` on an item and on a parameter, `gnd` as a
    contextual keyword, the type form `T?` in every type position (`x as T?` parses as `(x as T)?`). `src/pom/`: the
    POM stores each as written, `T?` included.
  - `src/pom/resolve/`: a `PreludeFamily` answer for `uN`, `iN`, `fN`, `usize`, `isize` (the name is kept as written;
    the link to `UInt<N>` is a resolution link). `E0457` for an item or a binding named `gnd`.
  - `src/types/traits/`: `MethodLookup`, the ranks of P1.9 in one type (`inherent of T`, `traits of T visible from
    the calling crate`, then the same two for the value a reference reads); `E0164`; the inherent-overlap check
    (`E0162`); the structural derive of P1.12 as one rule over tuples, arrays and `()`.
  - `src/types/value/operators.rs`: an operator is typed as the call of its trait function, `||` and `&&` with the
    right operand as a closure and `?` as `Try::branch` (P1.16, P1.17); the type lists go. An `Event` in a guard or a
    reaction body takes the second rank of the lookup as a reference does (P2.8).
  - `std/core.msl`: the intrinsic module `last_accepted(x: f64) -> f64?` with `#[stage(solve)]` (SM-18); a function over a carrier from sub-phase 7d (amendment A4, A4.7).
  - `piperine-ir`: a function's name includes its trait (CD-18).
- **Interfaces** (new):
  - `MethodLookup::candidates(receiver: &CheckedType, name: &str, calling_crate: CrateId) -> Ranked` where `Ranked` is
    `One(DeclarationId)`, `None`, or `Ambiguous(Vec<DeclarationId>)` (the `E0164` case).
  - `StageContract::of(declaration: DeclarationId) -> Contract` reading `#[stage]` (shared with P4).
- **Deleted**: `BUILTINS` (18 rows) and `BuiltinRole` (`src/pom/builtin.rs:26`); `CORE_NAMES`
  (`src/pom/resolve/scopes.rs:69`); `CARRIER_METHOD_NAMES` (`src/types/traits/coherence.rs:13`); the compiler-supplied
  bound satisfaction of `src/types/generics/bounds.rs:59-113` (three engine impls and `Nature` from a `nature` declaration remain; amendment A4);
  `CallClass::Probe` by simple name (`src/pom/resolution.rs:37`); `Intrinsic` (`src/types/value/intrinsic.rs:17`); the
  special rules of `CalleeMethod` (`src/types/callee.rs:259-277`); `has_closed_methods`; `E0131`, `E0132`, `E0134`;
  the event-operator checks and `E0440` (`src/types/carrier/event.rs:96`, `:136`; `src/types/value/expression.rs:273`);
  every rule of the checker, the elaborator and the transpiler that names `Option` (its layout, its methods, the
  wrapping into `Some` and the omission of §3.2).
- **Dependencies**: none for the declarations; the one binder and expected types (P5.1, P5.2) land with it, because
  operator impls with `Out` and the Appendix H signatures need them.
- **Reuses**: `LanguageItem::PATHS` as the link table.

### P2. Elaboration values

- **Purpose**: one representation for every value that has no `Repr`.
- **Location**: the evaluator (`src/evaluation/`, new, see P3) owns leaf sets; `piperine-ir` owns the lowered form.
- **Data** (new, in the evaluator):
  - `Leaf`: a site of the source. Kinds: a string literal, a closure expression, a template expression, an iterator
    chain, an event source (`cross`, `at`, `changed()`, `settle`), an elaborated carrier or node.
  - `LeafSet`: the finite, ordered set of leaves that can reach an expression. For a loop head and a parameter of a
    recursive function it is the least fixed point over the sites that reach it.
  - `ElaborationValue { leaves: LeafSet, selector: ExpressionId, environment: EnvironmentType }`.
  - `ContentStage`: the latest stage of the selector, the environment and what each leaf reads (P2.6).
- **Lowered form** (in `piperine-ir`): an elaboration value is an **enum over its leaves**; the tag is the selector
  and the payload of a variant is the environment of that leaf. A call or read is a `match` on it (the dispatch of
  P2.3); a text leaf has no payload; a reference leaf carries its index. `Option` uses the same ordinary enum type.
  An environment that holds a value of its own type (a closure that wraps itself in a loop, probe `q1c.msl`) needs an
  indirect payload; the first task of phase 6 reads how today's lowering runs `q1c.msl` and keeps that mechanism or
  adds a boxed payload to the IR enum (Risks, R-4).
- **Rules that land with it**: P2.4 (a use that makes structure needs every input of its selector at stage `const`,
  `E0133`); P2.5 (a loop that makes structure is unrolled); P2.8 (a reference reads where the expected type is not its
  reference type); P2.9 (`E0112`; the text leaf in the ABI); P2.10 to P2.12.
- **Deleted**: the per-position checks of the dedicated `CheckedType` variants; `src/types/value/iterators.rs:47`;
  the chain-in-place tests of `src/elaboration/value/iterators.rs`; the "written out" tests of
  `src/elaboration/structure/templates.rs`; `src/elaboration/functions/handles.rs` and
  `src/types/module/bundle_handles.rs` (one path for every reference parameter); the five named reasons of
  `UnrollHeld` (`src/elaboration/analog/unroll.rs:36`) become "the body adds structure".
- **Dependencies**: P4 (stages), P5.2 (expected types decide when a reference reads).

### P3. One evaluator

- **Purpose**: the single implementation of the value language.
- **Location**: `src/evaluation/` (new module of `piperine-language`, beside `types/` and `elaboration/`). The checker
  calls it for a length or a const argument; elaboration calls the same code for everything else. It reads the POM
  and `Types` and writes neither the POM nor the authored tree.
- **Interfaces** (new):
  - `Evaluator::known(expression, environment) -> Result<KnownValue, Diagnostic>`: the required mode; builds no IR.
  - `Evaluator::residual(expression, position: &PositionRow) -> Evaluated` where
    `Evaluated { residual: ExpressionId, known: Option<KnownValue>, value: Option<ElaborationValue> }`.
  - `PositionClass`: `Required`, `Conditional`, `Specialised`, `Residual`, computed from the position row and the
    stage, never from what the evaluator could compute (P3.3).
  - `Specialisations`: the memo keyed by `(function, type arguments, const arguments, leaf sets)`.
  - `EvaluationLimits { steps, specialisations, instance_depth }` (Appendix C.2; `E0106`, `E0341`).
- **Order**: demand-driven. A const position is typed, then evaluated; the evaluation demands the check of each
  function and constant it calls. A demand that reaches itself is `E0188` naming the chain.
- **`ddx`** (`crates/piperine-ir/src/differentiate.rs`, rewritten): `TangentShape` (the shape of a value over its
  `f64` parts); tangent statements beside each statement; `TangentFunction` per instantiation, returning the value
  with its tangent; the unit is the statement prefix of the `analog` block per distinct leaf named by a `ddx`;
  second order by taking the tangent of tangent statements; `E0459` for a call through a `fn` pointer with a non-zero
  tangent argument. Appendix H gains the derivative column, `%` and `rem_euclid` included.
- **Deleted, and only when the evaluator covers what they cover**: `src/elaboration/constants/evaluator*` (sixteen
  files); the five inliners (`src/elaboration/digital/records.rs:78` `is_inlined`, `functions/events.rs`,
  `functions/handles.rs`, `analog/symbolic.rs` with `analog/expansion.rs`, `value/returns.rs`); the narrow lowerings
  of definitions (`digital/drives.rs`), guards and event arguments (`digital/events.rs`), selectors
  (`analog/selectors.rs`), core-module inputs (`analog/noise.rs:35`, `analog/convolutions.rs:71` and two siblings),
  generation (`structure/generation.rs`); `analog/partial.rs`; the pair lowering of `Option` (about 28 files of
  `src/elaboration/`); `const fn` (grammar, printer, reflection, `std`, tests).
- **Dependencies**: P1 (operators are calls), P4 (the position decides the class), P5.2.

### P4. Stages

- **Purpose**: one inference and one table decide where an expression may stand.
- **Location**: `src/types/` (a `stage` module): the inference runs over typed expressions.
- **Data** (new):
  - `Stage`: `Const < Param < Analysis < Discrete < Solve < Continuous < Linearized`, ordered.
  - `PositionRow { position, admits: Stage, emits: bool, places: Option<Code>, code: Code, structural: bool }` and
    `POSITIONS`, a data table of 24 rows (the D-3 row included): T1 as Rust data (no macro). A guard compares it with the spec's table.
  - `Contract`: what `#[stage]` gives an intrinsic (result stage, per-parameter limit).
  - The effect "emits" stays one flag (today's `FunctionClass::emitting`).
- **Deleted**: `FunctionClass` (`src/types/value/class.rs:10`; `solve_reading` becomes the stage);
  `judge_core_place` (`src/types/analog/analog.rs:126`); the event slot checks (`src/types/carrier/event.rs:163`,
  `:174`); the continuity analysis (`src/types/analog/continuity.rs`); `core_class` by namespace
  (`src/types/analog/analog.rs:315`, `src/pom/design.rs:160`); `Callee::{CoreModule, CoreFunction, Intrinsic}`
  (`src/types/callee.rs:313`); the early returns of `src/types/value/call.rs:137`; the per-item place checks of
  `lower_core_module` and `lower_core_function`; `E0122`.
- **Dependencies**: P1 (`#[stage]` on declarations).

### P5. One callable, one instance

- **Purpose**: one binder; a placement always makes an instance with a path.
- **Location**: `src/types/value/call.rs` (`bind_arguments` becomes the only binder: functions, methods by dot and by
  path, constructors, core primitives, connections; the optional parameters are the trailing run whose type implements
  `Omittable`, and an argument that does not unify is passed through the one `P: Lift<U>` impl that accepts it, at
  argument positions only, one step); `src/elaboration/structure/` (instances, templates, aliases, reach);
  `crates/piperine-plan` (fusion; an operator bound by a `let` keeps its path and branch currents, SM-11; amendment A4
  says "operand" where this design said "value input").
- **Data** (new): `InstancePathComponent::Anonymous { module: Name, ordinal: u32, loops: Vec<u32> }`, printed
  `<module>#[<k>][i]..`; `ordinal` is the position as written (body first, then behavior blocks in file order), fixed
  from the source text alone.
- **Deleted**: `src/elaboration/structure/hoist.rs` as a source of rules (its two refusals go; `format!("{name}${earlier}")`
  at `:233` goes; the frame merge becomes a choice of `FusionPlan`); `core_module_call`, `core_function_call`
  (`src/types/analog/analog.rs:262-327`); `src/elaboration/structure/children.rs:268`, `:485`; the flattening of a
  contribution to find `ddt`; `E0361`.
- **Dependencies**: P3.7 (a `const` choice elaborates one arm) for the gaps in anonymous numbering.

### Amendment A4. Devices, operands, constants, multiplicity, natures by capability

Decided on 2026-12-11 by the orchestrator under the user's delegation; the draft of record is
`amendment/a4-devices-and-instances.md` (its sections 8, 9.9 and 12.11 hold the decisions). It adds no principle. It restates three statements, deletes one
exception, and by its decision A4.7 adds one statement: a value has no memory; a carrier has.

- **Placed or called (P5.4).** A module with no result is placed: its list is a port list and names the carriers it
  is wired to; a value type there is `E0324`. A module with a result is called: its list is an argument list, and
  after its carrier ports it takes **operands**, bound and typed as the arguments of a function are (§3.2). "Value
  input" is "operand" in every statement of this design, in T1 (the row of position 20) and in T2. P5.4 reads "An
  operand is a connection; a result is a named value".
  - **Location**: `src/types/module/` (the check of a port list, `E0324`), `src/elaboration/structure/` (an operand is
    elaborated in the placer, as T313 already states).
- **An expression enters a device as a closure param (P2.6, P2.10).** P2.6 gains one sentence: *a read through a
  parameter is not content; a probe or a carrier read whose handle is a parameter of the closure has the stage of that
  parameter, so it is `const` in the content stage and takes the stage of the argument at each call.* So
  `|a: Electrical, b: Electrical| k * v(a, b)` has content stage `param` and is a legal param value; called in
  `analog` with nodes it is `continuous`. A captured node (`|x| k * v(a)`) and a read of `now()` stay `E0321` and
  `E0323`. P2.10 gains: the environment of a bound closure is recomputed at a host `set` of a param it captured; the
  leaf is fixed. A module with a result bound where `F: Fn(..) -> R` is asked is placed by the device's call (P1.4
  already gives a module `Fn` by its list), which is how a device takes a thing with memory; a closure body still
  places nothing (`E0350`).
  - **Location**: the stage inference of P4 (`ContentStage`), the evaluator's closure leaves, `piperine-api` (the
    derivation plan recomputes the environment at a `set`).
  - **In `std::spice`**: `BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>(p, n,
    controls: [Electrical; V]) { value: F; }` and its current twin; `SensingBehavioral…Source` with `sense_p`,
    `sense_n` (each sensing branch a short the device owns, because a flow is read only on a branch the module owns);
    `VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p, n) { waveform: W = no_waveform {}; }` and `CurrentSource`.
- **Constants.** The math constants (`PI`, `TAU`, `E`, `SQRT_2`, `LN_2`, `LN_10`, `LOG2_E`, `LOG10_E`,
  `FRAC_1_SQRT_2`) are associated constants of the float types. `std::constants` holds `PI`, `EULER_NUMBER`,
  `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `PLANCK_CONSTANT`, `SPEED_OF_LIGHT`, `ELECTRIC_CONSTANT`,
  `MAGNETIC_CONSTANT` (CODATA 2018), `CELSIUS_TO_KELVIN`, `AMBIENT_TEMPERATURE`, `DEFAULT_MULTIPLICITY`, `inf`; `Q`,
  `K_B`, `EPS0`, `E` are removed at once. `std::spice::constants` keeps only what has ngspice-47's digits (ten
  constants, SM-21); no name is in both.
- **Instance multiplicity.** `pub trait InstanceMultiplicity { fn count(self) -> f64; }` in `std::core`, consulted
  at the instance boundary by declaration identity (P1.7), as the binder consults `Omittable`. `M` is the product of
  `count` over the instance and its ancestors that implement it, an `analysis`-stage value. The elaborator applies it
  when it builds the IR of an instance: flow contributions and noise densities times `M`; the flow probe of the
  instance's own potential branch per copy; a port's flow read by the host the total; named `let`s per copy. No change
  to the ABI, the plan or the solvers. Temperature gets no trait, and no trait gives a module params.
  - **Location**: `src/elaboration/analog/` (the factor on contributions and densities), `std/core.msl`,
    `std/spice/multiplicity.msl` (`parallel_count`).
- **Natures by capability (P1.4, P1.5).** `nature N<generics>;` declares a carrier type and implements `Nature`; it
  has no fields. What its carriers can do is what the type implements, all of it text in `std`:

  ```
  pub trait Discrete<V: Repr>: Nature {}
  pub trait Potential<Q>: Nature { const UNITS: str = ""; const ABSTOL: f64 = DEFAULT_POTENTIAL_ABSTOL; }
  pub trait Flow<Q>: Nature      { const UNITS: str = ""; const ABSTOL: f64 = DEFAULT_FLOW_ABSTOL; }
  pub trait Continuous: Nature {}
  pub trait Conservative: Continuous {}
  impl<Q, N: Potential<Q>> Continuous for N {}
  impl<Q, N: Flow<Q>> Conservative for N {}
  pub extern "intrinsic" fn potential<N: Continuous>(a: N, b: N?) -> f64;
  pub extern "intrinsic" fn flow<N: Conservative>(a: N, b: N?) -> f64;
  pub fn v<N: Potential<Voltage>>(a: N, b: N?) -> f64 { potential(a, b) }
  ```

  A nature implements `Discrete` for one `V` or `Potential` for one `Q`, never both and never neither, and `Flow` for
  at most one `Q` and only with `Potential` (`E0201`). A quantity is a declared type (a unit struct). `v`, `i`, `temp`,
  `pwr` are functions; `access:` and the quantity keys are gone, with `E0205` and `E0206` (an unsatisfied bound is
  `E0187`). A generic over a nature is checked once, in its definition (CD-2 reversed). `Short<N: Continuous>`.
  The `State` of `std::analog` is written by capability like the natures of `std::carriers`. (The helper
  `potential_rate` of the first draft is withdrawn: `ddt(a, b)` is the derivative of a net, below.)
  - **Location**: `src/msl/parser/msl.rs` and `src/pom/` (the bodiless declaration), `src/types/carrier/` (a nature's
    kind from its impls; identity by `Q`), `src/elaboration/` (units and `abstol` from the impls' constants),
    `std/core.msl`, `std/carriers.msl`.
  - **Deleted**: the `nature_field` grammar and the quantity block; the access-alias table and its lookup "by the
    nature of `a`"; the per-instantiation check of a generic over `N: Nature`; the engine impls of `Discrete<V>` and
    `Conservative`.
- **A value has no memory; a carrier has** (HIST-01, HIST-02; decision A4.7, which reverses the first "no"; the
  draft's section 12). The value of an expression has no memory. A carrier has: its past in time and its last
  iterate. An operator that reads a memory is a function over a carrier, bounded by the carrier's capability:

  ```rust
  pub extern "intrinsic" fn ddt<N: Continuous>(a: N, b: N?) -> f64;
  pub extern "intrinsic" fn delay<N: Continuous>(a: N, td: f64, max: f64?, b: N?) -> f64;
  pub extern "intrinsic" fn last_accepted<N: Continuous>(a: N, b: N?) -> f64?;
  pub extern "intrinsic" fn cross<N: Continuous>(a: N, b: N?, ttol: f64?, etol: f64?) -> Event;
  ```

  `convolve` and `limit` likewise; `above`, `absdelta` and `last_crossing` of `std::analog` take a carrier. Each reads
  and places nothing, so T1 admits it where it admits a probe and a `fn` or a closure that receives a carrier may call
  it. An `f64` in the place of the carrier is an unsatisfied bound (`E0187`). The tolerance of a state is the `ABSTOL`
  of its nature; `ddt` takes none. No trait `History`: every continuous carrier has a past, so the bound is
  `Continuous`. The discrete side already reads so (`changed`, `prev`, `rise`, `fall`) and does not change.

  An expression kept over time is a signal. `std::analog` gains the signal-flow natures `Charge`, `Flux` and `Tracked`
  and the probes `charge` and `flux`. A signal-flow node whose one potential contribution does not depend on the
  node's own potential within the solve (the test of §8.3.5 that `E0353` uses) is **explicit**: its potential is that
  expression, and the solver holds no unknown for it when only its module reads it. `ddt(q)` of it lowers to the
  `TIME_DERIVATIVE` term of the expression, `delay` and `convolve` to their terms, `cross` and `limit` to the crossing
  and the limit of it (ABI §6): the IR is the one `ddt(expr)` gives on `main`, so no ngspice number moves. An explicit
  node connected to an instance compiled apart gets an unknown from the plan, as fusion is the plan's choice.

  `idt`, `idtmod`, `slew`, `transition`, the `laplace_*` and the `zi_*` keep their operands: each holds its state in a
  signal of its own and reads its operand now. A module that needs the past of an operand makes it a signal of its
  own, so the history is the instance's by ownership. Decision 4 of the draft's section 8 stands: the line is placed
  against called, and `E0324` keeps its sentence. The intrinsic modules of `std::core` with a result go from eight to
  two (`at`, `noise`).

  A reaction may read `ddt(q)`: the derivative at the instant its event fired. The rate of a term is not in the
  solution vector; T496 verifies whether a reaction reaches it and, if not, adds the read to ABI §6 and to the analog
  solver.
  - **Location**: `std/core.msl`, `std/analog.msl`; `src/types/` (the six typed as functions over `N: Continuous`);
    `src/elaboration/` (the explicit nodes of a body, the substitution of the defining expression, one history per
    node); `docs/abi/part_ii_tables.md` and `crates/piperine-analog-solver` only if T496 finds the read missing.
  - **Deleted**: six intrinsic modules with a value operand and the anonymous instance and path of each call;
    `E0350` for them in a `fn` or a closure; the `abstol` argument of `ddt`; the helper `potential_rate`; the rows of
    T1 for "the other inputs of the core modules" that existed for `ddt`, `delay` and `cross`.
  - **Order**: sub-phase 7d. Until then the nine take values as on `main`, and phase 2c writes `last_accepted` over a
    value (Rework, below). The sites are rewritten in two steps so the tree builds at every commit: each expression
    becomes a signal read through its probe (`ddt(charge(q))`, legal before and after the explicit-node rule), then one
    commit per family changes the declarations and drops the probe (`ddt(q)`).
- **Not adopted**: a type `Analog<T>`; the trait form `impl Analog<Output = T>`; `analog for M` as `impl Analog for M`;
  a struct as a carrier type; quantities with a dimension (`v(a) * i(b)` of type `Power`: a feature of its own);
  `+>` as a trait on branch kinds (the statement stays; after NAME-15 its target is already checked by a bound); a
  noise source as a contributed value of its own type (the first candidate of a later amendment).

### Decided fixes

| Fix | Where it lands |
| --- | --- |
| F1 ownership (T2) | `src/types/carrier/`, `src/elaboration/digital/` (drives, initial values, arrays of carriers element by element) |
| F2 `where` | grammar and POM for a signal `where`; a check at each commit in generated code (`E0231`); `piperine-api` re-checks a param's and a module's `where` at every `set` in the derivation plan (`E0802`) |
| F3 fixed point | `std/values.msl` only (MSL): `SFix`, `UFix`, operator impls with `{N + M}` arguments; the buck's PID in `examples/buck` |
| F4 streams | a stream table keyed by name for the design (`piperine-ir`, `piperine-api`); `(t, n)` and the instance path in each record; streams looked up apart from signals (H17) |
| F5 diagnostics | `src/msl/` (lexer, parser: CD-39 to CD-44, CD-97, CD-111); a `Severity` on `Diagnostic`, `Wppnn` codes, `--deny-warnings`; `std` spans printed (CD-91); §0.3 defines `Pnnnn` |
| F6 visibility, coherence | `src/types/` (member access), `src/types/traits/coherence.rs`; the whole-crate check drives every declaration |
| F7 generated items, reach, names | `src/elaboration/structure/generation.rs`, `reach/`; metadata of named `let`s in `piperine-api` (H4) |
| F8 alias target | `src/pom/aliases.rs`, `E0380` |
| F9 owner, solvers, ABI, host | `piperine-solver`, `piperine-analog-solver`, `piperine-digital-solver`, `piperine-abi` (validation V4, `size`, default shapes, facets), `piperine-api`, `piperine-cli` (run keys) |
| F10 text | `docs/spec/`, `docs/abi/`, the Book |

---

## Normative tables

These three tables are data, not rules. The amendment of phase 0 cuts them into the spec (T1 replaces B.2.1 to B.2.3,
which become a derived print of it).

### T1. Positions

"Admits" is the latest stage. A param read in a row marked † becomes structural (P4.6).

| Position | Admits | Emits | Places | Code when exceeded |
| --- | --- | --- | --- | --- |
| initializer of a `const`; array length; bound of a range index; const generic argument; discriminant; `where` of a `fn`; argument of a `#[stage(const)]` parameter (a stream name excepted) † | `const` | no | no (`E0352`) | `E0188`; a false `fn` `where` is `E0127` |
| integer or float width † | `const` | no | no | `E0103` |
| range or condition of a `for`/`if` at the statement level of a module body or of a `digital` block (generation) † | `const` | no | no | `E0340` |
| the template at the head of a placement; a condition, index or call that chooses structure (P2.4): a connection, the target of a contribution or a definition, an event head † | `const` | no | no | `E0362` (template), `E0188` (an index that does not fold), `E0133` (a condition or a call) |
| stream name of `emit` | `const` | n/a | no | `E0602`; not identifiers joined by `.` `E0607` |
| argument of `include_str` | `const` | no | no | `E0611` |
| default of a param † | `const` | no | no (`E0352`) | `E0321`; `E0323` when the excess is an `analysis`-stage read |
| bound param value (a placement's block, an alias's block, a template) | `param` | no | no (`E0352`) | `E0321`; `E0323` likewise |
| `where` of a param (this param and earlier ones); `where` of a module (const generics and params) | `param` | no | no | `E0318`; module: `E0304`, and `E0802` when a host `set` makes it false |
| initial value `= expr` of a signal, a port, a bundle field, a node | `param` | no | no | `E0210`; `E0323` for an `analysis`-stage read |
| `where` of a signal (the committed value, and what a param `where` reads) | `param` | no | no | `E0318`; false at a commit `E0231` (run); a false initial value `E0231` at elaboration |
| definition, anonymous definition, the delay of its `after` | `discrete` | no | yes | `E0336` |
| argument of an `in` port | `discrete` | no | yes | `E0316` |
| argument of `at` | `discrete` | no | yes | `E0442` |
| `td` of `delay` when `max` is left out (exception 8) | `analysis` | no | yes | `E0452` |
| selector of a contribution to a branch that has a potential contribution (§11 rule 3) | `solve` | no | n/a | `E0414`. When every selector of the branch is at most `param`, those params are structural (exception 11) and two kinds enabled together are `E0415`; else `E0418` in the run |
| trip count of a loop whose body places or contributes (P2.5) † | `const` | no | n/a | `E0416` (places or contributes; `E0351` retired) |
| `second_integral`, `steady`, `response` of `convolve` | `analysis` | no | no | `E0458` |
| body `let`; operand of a module with a result (amendment A4; "argument of a value input" before it); result expression; event head of `on`; the other inputs of the core modules, the input of `last_accepted` included (its result is `solve`, so it has no direct dependence on its input, §8.3.5) | `continuous` | no | yes | `E0450` |
| connection of a carrier or node port | a reference (identity only) | no | no | `E0133`; an expression at an `out` port `E0314`, at a carrier port that is no `in` port `E0315` |
| reaction body: guard, statements, the value and the `after` of a commit, the field values of an `emit` | `continuous` | yes | no (`E0350`, an event source included) | `E0450` |
| `analog` block: statements, the right side of `+>`, the field values of an `emit` | `linearized` | yes, a trace: never `sim`, `checks` (`E0603`) | yes | none |
| body of a `fn`, a method, a closure | what the call site admits, at most `continuous` | if the call site does | no (`E0350`) | `E0450` for `linearized`; otherwise, at the call, the code of the caller's position |

`emit` where the position does not emit is `E0601`. `<-` and `+>` in a block of the wrong kind are `E0404`, in a `fn`
`E0121`. One row is owed to the amendment (design item D-3): the `ttol` and `etol` of `cross`.

### T2. Ownership: who drives, and what `= expr` means

Corrected from the model as `critique-v9` minor 1 requires: the last column is stated **per drive**.

| Declared thing | Who drives it | `= expr` on its declaration | With no `= expr` |
| --- | --- | --- | --- |
| param | the last of: its default, an alias's block, the placement's block, the host (§21 rule 11) | the value when nothing else binds it | required (`E0319`); a param whose type implements `Omittable` is `Omittable::omitted()`, `None` for `T?` and `Option<T>` (§8.1.17) |
| signal; `out` port; field of a bundle with `out` | the declaring module, by definitions or by commits, never both (`E0221`); a carrier handed to an `out` port is the instance's | the first commit of that drive | the drive starts at the `Default` of the driven type, else `E0187` (§5.2.12); a carrier an undelayed definition drives needs none: its first evaluation is its first value (§3.3.4) |
| resolved carrier or port (the nature has `Resolve`, decided per instantiation) | one drive from each module that can name it | the first commit of the declarer's drive | each drive starts at the `Default` of its driven type, else `E0187`; a module that holds no drive gives none and needs none (§5.2.3) |
| `in` port | the placer | the value when no instance connects it, which is the top; a connection gives the value and the `= value` is discarded, with the warning `W0301` | at the top: `= value`, else the host's value, else `Default`, else `E0187` (§23.1 rule 9) |
| node declared in a body | contributions of every module that can name it | the initial guess of the solve and the initial condition of the transient; one that a potential loop contradicts is `E0503` | none |
| port of a continuous nature; operand | the placer's node; an argument | `E0311` | n/a |
| bundle port | by its fields | `E0264` | n/a |

A definition or a commit to what the module does not drive is `E0222`. An initial value given by a module that does
not hold the drive, or twice, is `E0223`; on levels a definition without `after` drives, `E0338`. Direction is the
statement of who drives a one-driver port, so a port of any other kind takes none (`E0310`). An initial value, a
definition, a commit and a connection of an array of carriers are those of each element.

### T3. Closed tables kept as they are

The attributes (A.4, `E0904`, with the derivable set, which gains `TableRow`). The quantity keys of a nature (`access`,
`units`, `abstol`) left with amendment A4: `UNITS` and `ABSTOL` are associated constants of an `impl`.

---

## Code map (changes to the spec's error tables)

| Code | Change |
| --- | --- |
| `E0122` | retired. Its cases: a definition `E0336`; a const position `E0188`; a param default or bound value `E0321`/`E0323`; `linearized` outside `analog` `E0450`; an emitting call `E0601`; a placement `E0350` |
| `E0131` | retired: the four names are free in any `impl`; on a nature an inherent function hides the carrier method |
| `E0132`, `E0134` | retired: an `impl` on a nature or a bundle is an `impl` like any |
| `E0361` | retired: a template value takes a block |
| `E0440` | retired (amendment A1): `!` on an `Event` and `bool && Event` outside a guard and a reaction body have no impl, `E0180` |
| `E0443` | retired: an `at` in `analog` is a placement like any; in a reaction body or a `fn` it is `E0350`; `cross` places nothing (A4.7: §13 rules 10 and 22) |
| `E0610` | retired; `E0611` reworded ("not a `str` known at elaboration") |
| `E0205`, `E0206` | retired (amendment A4): a probe name is a declared function, and a probe on a nature without the capability is an unsatisfied bound, `E0187`. `E0201` is reworded (a nature that implements both `Discrete` and `Potential`, neither, two of one, or `Flow` without `Potential`); `E0204` keeps the `ABSTOL` that is not positive |
| `E0125` | gains `trait` among what `extern "intrinsic"` marks, and `#[stage]` outside `std` |
| `E0126` | narrowed: a recursion whose body makes structure and whose depth is not `const` |
| `E0133` | row rewritten: structure chosen by a value later than `const` |
| `E0162` | gains "a function declared by two inherent `impl`s whose headers overlap" |
| `E0171` | loses "a root file stem that rule 4 forbids" (H18, §3.6.4 amended; open question 21) |
| `E0185` | narrowed (amendment A2): loses "`?` in a function or closure whose result type is not an `Option`", which is `E0180`, no `Try` impl; `?` outside a function and a closure stays, as `return` there |
| `E0188` | loses the `const fn` clause and the node that is only probed; gains "a discriminant, the `where` of a `fn`, an argument of a parameter declared `const`"; keeps the constant that depends on itself |
| `E0210` | loses the `analysis`-stage read to `E0323` |
| `E0304` | reworded: "a `bool` expression over const generics and params" |
| `E0318` | gains the `where` of a signal |
| `E0380` | reworded: the target is not a module with a body, an `extern` module or an alias |
| `E0382` | narrowed: an alias in a type position other than the head of an `impl` |
| `E0441` | narrowed: an `Event` read as a `bool` outside a guard or a reaction body; an `Event` carried, or committed where the type is not `bool` |
| `E0450`, `E0601` | reworded: one condition each, written or reached through a function |
| `E0457` | kept, its set changed: any item and any binding of a value named `gnd`; `Nature` and `str` leave the row |
| `E0112`, `E0606` | rows unchanged; `()` leaves both |
| `E0341` | defined as the instance-depth limit of C.2 |
| `E0182`, `E0183`, `E0185`, `E0187`, `E0211`, `E0224`, `E0230`, `E0243`, `E0314`, `E0352`, `E0414`, `E0416`, `E0452` | used as written (the model corrected earlier rounds that named the wrong code) |
| `E0351` | retired: a placement in a loop whose trip count is not a constant is `E0416`, the one code of §11 rule 12 (ELAB-04 AC 1) |
| `E0803` | not touched: reaching it is L61, outside |
| new `E0106` | a required evaluation passes the step limit of C.2, or one function passes the specialisation limit |
| new `E0164` | two candidates of one rank for a method call (closes G.67) |
| new `E0189` | a trait used as a type |
| new `E0231` | the `where` of a signal is false at a commit (run) or for its initial value (elaboration) |
| new `E0459` | the first argument of `ddx` depends on the probe through a call of a function pointer |
| new `E0607` | a stream name that is not identifiers joined by `.` (open question 9 (b)) |
| new `W0101`, `W0501` | `x as T` with `x: T`; a non-finite value of a `cross` expression |
| new `W0301` | a connected `in` port discards its `= value` (open question 18 (b)) |
| new `E0324` | a parameter of a value type in the port list of a module with no result (amendment A4) |
| `E0187`, `E0350` (amendment A4, A4.7) | `E0187` is also the code of an `f64` where `ddt`, `delay`, `convolve`, `last_accepted`, `cross`, `above`, `absdelta`, `last_crossing` or `limit` asks a carrier. `E0350` no longer names these: they place nothing |

The new codes of this map (nine before amendment A4 added `E0324`) are free in `docs/spec/`, `docs/abi/`, `crates/`, `GAPS.md`, the Book and `STATE.md` (critic,
rounds 2 and 9; `W0301` was in the model as the code of open question 18). SM-18 adds no code: `last_accepted` uses
`E0450` and `E0350` like every core module, and from sub-phase 7d `E0187` like every function over a carrier (A4.7).

---

## Exceptions that remain (8)

Everything the amended spec states that is not a consequence of P1 to P5 or a row of T1 to T3. Four stand only
because a decision was kept (1, 3, 12, 13); the user kept them on 2026-12-11 (open question 2), with 10, which
amendment A4 deleted the same day, and SM-23 deleted 12 on 2026-12-22 (eleven remain; the numbers are kept, so the
list has no row 10 and no row 12 in force). Numbering
changed on 2026-12-11: the draft's exceptions 1 and 2 left the list (below) and the others moved up by two.

| # | Exception | Why no principle absorbs it |
| --- | --- | --- |
| 1 | **Deleted by the simplification wave** (user decision on finding 31): an optional reference takes `None` and `Some(n)` (it was: it has no expression) | P2 and §3.2.10 cover it |
| 2 | Two natures connect when they are one type; two continuous natures also when both implement `Potential<Q>` for one `Q` and, where both implement `Flow`, `Flow<Q>` for one `Q` (amendment A4 restates it on the traits) | Two notions of "same nature"; a definition of the carriers |
| 3 | An alias cannot target an intrinsic module, a function, a type or a nature (`E0380`) | Decided (CD-33); P5.5 alone would allow `alias A = ddt {}` |
| 4 | The `std` privilege: `extern "intrinsic"` and `#[stage]` in `std` alone; intrinsic traits take impls in `std` alone; no crate is named `std`; arrays and tuples count as `std`'s for inherent impls; one link table to engine bodies, of which one fact is semantic (the body of `emit` is what "emits") | Something must say where the engine's items are declared |
| 5 | The named variadic `..name: F` with `F: RecordFields` | The one signature form of `emit` |
| 6 | Four traits whose impls are not MSL text: `Fn`, `RecordFields`, `Probe`; `Nature` from a `nature` declaration (amendment A4: `Discrete<V>`, `Potential<Q>`, `Flow<Q>` are impls a model writes, `Continuous` and `Conservative` blanket impls of `std`). Also `Changes<V>` for a param name and a field or element of a carrier, `As<uN>` for an enum without fields, and `RecordValue` for a struct or enum with no `#[derive]`. The `Probe` impl carries one fact: a probe call against a `Probe` bound is the reference to its branch | No MSL text can write them |
| 7 | What `std::core` cannot say about its own integers: the prelude answers a family of names (`uN`, `iN`, `fN`), and the header of `UInt` names itself (`const N: usize`, `usize` being `UInt<64>`) | A declaration cannot quantify over names |
| 8 | **Deleted by the simplification wave**: `delay` and `delay_within` declare the stage of each time (it was: `delay` without `max` needs a `td` constant during an analysis, `E0452`) | No bound depends on whether another argument is given |
| 9 | `inflow()` needs a port (`E0243`) | The one condition of a carrier method its trait bound cannot state |
| 10 | **Deleted by amendment A4 (2026-12-11).** It read: a generic over `N: Nature` is checked at each instantiation for probes and carrier methods (CD-2). `potential` and `flow` now carry the bounds `Continuous` and `Conservative`, so such a generic is checked in its definition like every other. The numbers of the other exceptions are kept | The user's sentence of 2026-12-11, later than CD-2: "Pq não ter o tipo Electrical e poder aplicar apenas em impl AnalogNature ou algo assim?" |
| 11 | A param that alone selects the kind of a branch is structural (§11 rule 3) | No `const` position reads it; kept as today |
| 12 | **Deleted by SM-23 (user-approved 2026-12-22).** It read: `ddx`, `ac_stim`, `bound_step` are written in the `analog` block. The numbers of the other exceptions are kept | Decided (CD-64); the stage order alone would let a `fn` called there hold them. The user, on open question 27: "ddx é operador analógico" |
| 13 | **Deleted by the simplification wave** (finding 32): `gnd` is a keyword like any added one (it was: a contextual keyword that no item and no binding can take) | The keyword rule covers it |

### What left the list on 2026-12-11, and why

The user's rule of that day: "tudo seja types nessa linguagem … types e capabilities é a abstração correta". Each
item below was a rule the compiler stated for one form; each is now the call of a `std` trait, and the compiler names
no type in it.

- **The event forms** (the draft's exception 1, `E0440`). `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b`
  is `LogicalAnd::logical_and(a, || b)` (P1.16). The right operand is a closure by the operator's signature, so
  short-circuit is what the body of `bool`'s impl does (`if self { true } else { rhs() }`, MSL) and not a rule of
  evaluation, and the guard of `ev && c` is called in the microstep the event fires, which is §13 rule 1's "`c` is
  evaluated in that microstep". `impl LogicalOr for Event` fires when either fires (one run of the reaction);
  `impl LogicalAnd<bool> for Event` fires when the event fires and the guard holds. `!` has no `Not` impl on `Event`
  and `bool && Event` has no impl, so both are the ordinary `E0180`; `E0440` is retired, not narrowed. What else the
  exception carried is given by principles: "an event position" is P2.7 (an `Event` stands wherever a value of its
  type may, T1 says where it is placed and where it is read); "an `Event` reads as a `bool` in a guard and a
  reaction body" is P2.8, and with P1.9's second rank it gives `!en.changed()` and `a.rise() || busy` there their
  `bool` meaning; `settle() || ev` (§13 rule 14) is `Event || Event`. Every `on a.rise() || b.rise()` of the Book is
  unchanged (NAME-11 AC 8). The `||` and `&&` link to their traits is P1.10's link of an operator to its trait.
- **The `Option` sugar** (the draft's exception 2). Three pieces, each now a trait:
  - `?` is `match Try::branch(x) { Continue(v) => v, Break(r) => return r }` (P1.17); `Option` implements `Try` in
    MSL. "`?` needs a function that returns an `Option`" leaves the definitions: it is the absence of an impl
    (`E0180`).
  - Leaving a parameter out is the capability `Omittable` of the parameter's type: the optional parameters are the
    maximal trailing run whose type implements it, as §3.2.7 says today of `Option<T>`; a left-out one is
    `Omittable::omitted()`.
  - Passing `x` for an `Option<T>` parameter is the capability `Lift<T>` of `Option<T>`: an argument that does not
    unify with its parameter's type goes through the one impl that accepts it, at argument positions only, one step.
  - `Option` itself is an ordinary enum: derived layout (one tag level and `T`, the layout of §2's table today), H.4
    methods in MSL. `T?` is type syntax for `Option<T>` in every type position (grammar), so a `T?` in an `analog`
    `let` is a type like any and nothing about it is "inside the solver".
  What remains is which `std` traits the call rule consults. That is stated in P5.1 as P1.10 states which trait each
  operator calls, and the link from the rule to the trait is `LanguageItem::PATHS` by declaration identity (P1.7),
  which exception 4 already holds. It is therefore a principle statement, not an exception and not a new fact of
  exception 4.

### The same lens on the thirteen of before amendment A4

Where an exception could become "a type plus a `std` trait":

| # | Result | Why |
| --- | --- | --- |
| 1 | Stays | The parameter is now `H?`, omitted by `Omittable` and given a reference by `Lift`, so the traits cover the call. What stays is the decided refusal of a written `None` or `Some(n)`: a type rule would accept both (P2.7). Only reversing CD-102 removes it, and the user kept it |
| 2 | Stays | Nominal identity for discrete natures and identity by quantity names for continuous ones is a definition of type equality; a trait cannot make two types equal. Making continuous natures structural types (as tuples are, P1.12) restates the same rule |
| 3 | Stays | Decided; a template of an intrinsic module is a type like any by P5.5 |
| 4 | Stays | The privilege is what makes traits with engine bodies possible at all |
| 5 | Stays | `F: RecordFields` is already a trait; the residue is a binding rule (named arguments collected into a record type the engine makes) that no trait signature can state |
| 6 | Stays | These are the impls; the exception lists where MSL text cannot write one |
| 7 | Stays | A family of names, not a type |
| 8 | Stays | A stage of one parameter that depends on whether another is left out: stages are P4, not types, and two intrinsic modules would need the stage of an `Option`'s tag apart from its payload |
| 9 | Stays | A port and a node have one type by design; a `Port<N>` type would split every signature that takes a terminal |
| 10 | **Gone (amendment A4)** | The bound (`N: Continuous`, `N: Conservative`) is the "type plus trait" form. It was offered in open question 2 and declined (CD-2); the user asked for it on 2026-12-11 and CD-2 is reversed |
| 11 | Stays | A stage fact about params, not a type |
| 12 | Stays | Decided (CD-64), confirmed by the user's note on question 27 |
| 13 | Stays | Decided (SC-9); a prelude declaration would be the trait-free form, declined in open question 2 |

`last_accepted` (SM-18) adds no exception: it is an intrinsic item of `std` (a module in phase 2, a function over a carrier from sub-phase 7d) with `#[stage(solve)]` on its result;
its tangent 0 follows from its stage (P3.9: a value fixed during the solve has no tangent), and the legal feedback
through it follows from §8.3.5 with P5.4, because a result fixed during a solve has no direct dependence on its input.
The one fact of the engine is its body, as for every intrinsic module (exception 4).

Kept as **grammar** (11): `analog`/`digital` contextual before `for` or `<`; `path(..)` and `path { .. }` classified by
what the path resolves to; `nature`, `module`, `alias` and behavior blocks at namespace scope; a behavior block repeats
its module's generics; `after` only on a definition or a commit; the place of a definition or commit takes no
parentheses; the left side of `+>` is a probe call; the Rust forms of B.3.6 with their own messages; the attribute
table (T3); the path keywords; the type form `T?` for `Option<T>`, with `x as T?` read as
`(x as T)?`.

Kept as **definitions** (14): a dependency's name against an item; a module, a unit struct and an alias occupy both
name tables; an identifier pattern that resolves to a constant or variant is a path; an SI-suffixed literal is `f64`;
an assignment evaluates its right side first; a range index is no place; what a place is; a closure does not call
itself; at `(0, 0)` the first commit is a change but `rise()`/`fall()` do not fire; the top takes no operand
(`E0811`); the values of `freq()`, `gmin()`, `source_scale()` in a reaction; the bare name `settle`; the leaf rule of
`ddx` (§14.2.3); `x as T` with `x: T` is `x`.

Size, plainly: five principles with 52 numbered statements (18, 12, 10, 7, 5: P1 gains P1.16 `||` and `&&`, P1.17
`?`, P1.18 `Option` an ordinary enum with `T?`; P5.1 is restated over `Omittable` and `Lift`), T1 with 24 rows (the D-3 row included), T2 with
7, ten groups of decided fixes (F9 alone is about 30 unrelated fixes), 12 exceptions (13 before amendment A4), 11 grammar items, 14
definitions. Against today: five placement matrices, four function classes, five inliners, two evaluators, 18 builtin
rows, 522 refusal rows.

---

## The refusal map

End state of `src/refusal/forms.rs`: no `Unswept` row, no row owned by `spec-closure`; four rows stay, owned by
`foreign-models`: `ExternFunction` (L12), `ExternModule` (L33), `CallOfFunctionWithNoBodyExtern` (L12),
`CallOfGenericExternFunction` (L12), plus any row the task finds whose text is only about an `extern` function with no
body (the no-body cases of `Call*InsideDdx` and of the recursion rows). A row is deleted in the commits that empty it.

| Family (rows) | Sub-family | By | Outcome |
| --- | --- | --- | --- |
| Constant (99) | all | P3.5 | implemented; type errors `E0180`, failures `E0104`, past the bound `E0106`; table deleted |
| Pattern (24) | all | P3.6 | implemented; a pattern over a type it cannot match `E0180`, a second `..` `E0184` |
| EventFunction (11) | all (L75) | P2.2, P2.6, P3.4 | implemented (T278); an `on` head whose carrier the run chooses `E0133`, a loop that gives the event with no constant trip count `E0416` |
| Value (212) | syntax kinds "not typed here" (about 75 rows) | P3.6, T1 | unreachable, deleted |
| | `Option` as a pair | P3 (`Option` an IR enum) | implemented |
| | control flow and `let` forms | P3.6 | implemented; `break`/`continue`/`return` outside its target `E0185` |
| | elaboration values | P2 | implemented; structure chosen at run time `E0133`; carried `E0112`; a name parameter not `const` `E0188` |
| | reach | F7.1, F7.2, T2 | implemented; no such item `E0161`, not `pub` `E0343`, not elaborated `E0342`, not its drive `E0222` |
| | wrong kind of name (L83) | F5 | `E0161`, `E0180`, `E0187`, `E0189`; `NamedArgumentOfConstructor` is `E0140` (P5.1) |
| | types | P3.5, P5.2, P2, P1.12 | implemented or the code of the type rule |
| | places (`AssignmentTo*`) | §1.5.12 | a field or element of a local is a place; anything else `E0183` |
| | items in odd positions | grammar, T1 | `ItemInsideBlock` implemented; the rest `E0121`, `E0404`, `E0125`, `E0188` |
| | six rows named with their codes | P2, P3.9, T1 | `NodeOrPortReadAsValue` `E0180`; `FlowProbeReadAsValue` implemented; `GenericParameterReadAsValue` `E0161`; `OutsideFunctionThatReturnsOption` `E0185` outside a function, `E0180` with no `Try` impl; `ValueParameterInWhereOfFn` `E0188`; `FnCalledInsideDdxThatForksInto` implemented |
| | checker left no answer | F5 | deleted: elaboration does not run after a failed check; an invariant is `P0004` |
| | the four `extern` rows | outside | stay, owned by `foreign-models` |
| Analog (70) | `fn` under `ddx`, flow of a branch with no potential contribution | P3.9 | implemented; no probe `E0451`; a function pointer `E0459` |
| | "binds a local" inputs | P3.6 | implemented |
| | event forms | P2, P3.6 | implemented |
| | node and probe arguments | P2.7 | implemented; misuse `E0180`, `E0206`, `E0413`; out of reach `E0244`; a target that is no probe `E0410` |
| | `str` readers | P4.5, P5.2, P1.14 | implemented; not `const` `E0188`; malformed `E0702`, `E0703`, `E0706` |
| | loops | P3.6, P2.5 | a run-time loop that makes no structure is lowered as a loop; else `E0416` (`E0351` retired) |
| | `AnalysisOf…`, `CorePrimitive`, `EncodeOn…`, `LevelCast…`, wrong argument count | P4, P1.2, P5.1 | implemented; `E0141` |
| Digital (31) | arrays of carriers | T2, P3.5 | implemented, element by element; a length not `const` `E0188` |
| | `LetInsideDefinition`, `DriveValue`, `Field*`, `Element*`, `Index*PastIts` | P3.6 | implemented; out of range `E0342` or `E0105` |
| | `Method{Prev,Others}OnThisReceiver` | P1.5 | implemented; no impl `E0230`, `E0224`, `E0211` |
| | `CarrierOfSingleVariantEnum…`, `CarrierWhoseValueTypeHasNoValue` | P1.12, P2.9 | the first implemented; the second `E0112` |
| | `ValueInputPortOfType` (L87), generic-argument rows | P2.10 | implemented; `E0187` |
| Structure (42) | templates | P2, P5.5 | implemented |
| | generation (L76) | P3.7, F7.1 | implemented; a gap read `E0342` |
| | initial values and params (SM-09, L93, SM-04, SM-06) | T1, T2, P2.10, P3.6 | implemented; `E0311` where T2 says, `E0210` past `param` |
| | const arguments | P3.5 | implemented; wrong type `E0180` |
| | instances (L95) | P5.3, P5.4, T2 | implemented; an expression at an `out` port `E0314`; feedback with no unknown `E0353` |
| | under `ddx` and recursion | P3.9, P3.8 | implemented; `E0126`; the no-body cases re-owned |
| Generics (10) | all | P5.2, P3.5, P1.9, P1.10 | implemented, or `E0161`, `E0180`, `E0187`, `E0904` |
| Item (24) | all | grammar | rows deleted; a parse error or `E0383`, `E0121`, `E0303`; value items in a block legal |

Total 523 = 212 + 99 + 70 + 42 + 31 + 24 + 24 + 11 + 10; 496 `Unswept`, 27 with a GAPS owner, emptied with their L
rows.

---

## Items carried from critique v9 for the task breakdown

The critic's four listed edits are applied above and in the spec. Its other minors are tasks of the amendment or of a
phase; none changes a principle.

| # | Item | Proposed outcome | Phase |
| --- | --- | --- | --- |
| D-1 | Twenty-one rows of the refusal table are named by no sub-family pattern; the sub-families carry no counts, so the sums 212 / 70 / 31 cannot be checked from the table | The task enumerates every row with its sub-family and its outcome, and the guard checks the sums. Expected outcomes, each to confirm at its raise site. Value: `ComparisonOfValuesThatAreNeither…` `E0180`; `IsEmptyOfRangeWithMissingBound` implemented; `LengthOrBoundThatIsNotInteger` `E0180`; `MethodOutsideCatalogue` `E0161`; `NameOfWhichHasFieldsUsedAs`, `NameWithNoValueHere` `E0161`; `NodeOfChildReadAsValue` `E0180`; `PatternOtherThanNameOrTupleOf` implemented; `PatternWithFieldsThatNamesNoVariant` `E0161`; `PrimitiveWithNoSignatureRow` deleted (P1.14: every primitive has a signature); `ResolvedCarrierWhoseDriveTypeHasNo` `E0187`; `ThatReadsParam` implemented (T1); `TuplePatternOverValueThatIsNot`, `ValueThatIsNotArray`, `IndexOfValueThatIsNotArray` `E0180`; `WhereThatIsNotBool` `E0318`. Analog: `GeneratedNodeOutsideGenerationThatDeclaresIt` F7.1; `IndexOfValueThatIsNoArray` `E0180`; `MethodOnThisReceiver` `E0230`; `ThatIsNotConstantOrParam` see D-3. Digital: `TargetThatIsNotCarrierOfThis` `E0222` | 0 (list), 6 to 9 |
| D-2 | `NamedArgumentOfConstructor` sat under "wrong kind of name" | `E0140`, by P5.1 (applied in the map above) | 4 |
| D-3 | The `ttol` and `etol` of `cross` have no row in T1; today they must be a constant or a param (`src/elaboration/digital/events.rs:367`) and the solver reads them once | Declare them `#[stage(param)]` on `cross` and give the row its code in the amendment. The code is not settled by the model: the task reads the `cross` rows of §13 and proposes one for the user | 0 |
| D-4 | The name of an anonymous instance whose head is no path (`mk()(x)`, `(if K { a } else { b })(x)`) | The name of the module the one leaf resolves to (GEN-03 AC 2). The claim "the path is a function of the source text alone" then excepts these heads, and the amendment says so | 0, 7 |
| D-5 | `W::<16>::mk(192)` with `fn mk(b: Int<N>) -> W<N>` types as `W<32>` today (`E0210`): the unsuffixed literal beats the written arguments. No CD or GAPS row carries it and it is F3's own spelling | Fixed by P5.2 (CALL-02 AC 2); named in phase 4 with CD-49, with the probe `f3.msl` as its test | 4 |
| D-6 | The `Out` of an operator | Inferred like any generic argument; two impls that differ only in `Out` make `a * b` with no expected type `E0181`, as §5.2.15 rules for `Resolve` (NAME-07 AC 8). One sentence in P1.10's amendment. Superseded 2026-12-17 (4g ruling, pending user review): two impls with one Rhs are E0187 (H.10 rule 2); E0181 only for different Rhs. | 0, 4 |
| D-7 | The row "the code of a diagnostic" of the compatibility list lacked `E0210` to `E0323` | Added (spec, "Changes to programs accepted today") | 0 |
| D-8 | F2: which code a false initial value has, and when | `E0231` at elaboration; after a host `set` of a param it reads, the first commit of the analysis is checked like any commit (CHK-01 AC 3; spec Assumptions) | 0, 8 |
| D-9 | P2.8 lists three bounds under which a reference stays a reference; `Changes<V>`, `Shared<V>`, `Conserved` are also implemented for natures | The amendment says "a trait implemented for a nature and not for its value" (ELAB-07 AC 2) | 0 |
| D-10 | P1.9 against P2.8: for a user nature with `impl Add for MyNature`, `a + b` (operands read) and `a.add(b)` (the nature first) differ | Recommended: an operator is the path form `Add::add(a, b)`, which already chooses the nature's impl first and the value's after; then the two agree, and every program of today is unchanged because no `std` nature implements an operator. The amendment settles it in one line | 0 |
| D-11 | CD-126 against T2: the top's `in` port with both `= value` and a host value | T2's `in` row now states §23.1 rule 9's order (applied) | 0 |
| D-12 | F4 moves the `force` record and every run-time warning to `sim`; §19 rules 2, 4 and 15 change and the model named no text | Added to phase 0's list: rule 2 (names are no longer relative to the instance), rule 4 and the `E0603` sentence (`sim` also takes the simulator's own records), rule 15 (the fields of a warning record). Rule 12 is kept as it is: same name, same type | 0 |
| D-13 | H18's fix could not work as written (A.1 rule 5 gives a raw form to seven keywords only) | §3.6.4 amended: the crate is named `<stem>_`, no error (CORE-03 AC 4; open question 21) | 0, 10 |
| D-14 | H4: an `analog` `let` that shadows a param or a body `let` | The body item keeps the path; the shadowing `let` is not listed (SM-03 AC 3; open question 20) | 0, 1 |
| D-15 | A host `set` of a param of an elaboration-value type | The metadata lists it as not settable (ELAB-09 AC 3); the code of a refused `set` is named in the amendment from Part VIII's table | 0 |
| D-16 | Amendment A1: the names and the signature of the operators `\|\|` and `&&` | `LogicalOr`, `LogicalAnd`, `<Rhs = Self, Out = Self>` as the six operator traits of `std/traits.msl`, functions `logical_or`, `logical_and`, right operand `F: Fn() -> Rhs`. The `bool` impls are MSL; the two `Event` impls are intrinsic. §13 rules 1, 2, 9 and 14 are restated as the impls and P2.8; the definition of "event position" leaves §13 | 0, 4 |
| D-17 | Amendment A2: the shape of `Try` with no associated type (B.3.6) | `Try<T, R>` and `enum ControlFlow<C, B>`, `R` the enclosing result type by P5.2; `E0185` keeps `?` outside a function, as `return` | 0, 4 |
| D-18 | Amendment A3: the scope of `Lift`, the one implicit conversion | Argument positions only (a call, a connection, a param-block value); after unification fails; one step; never a receiver, an operand, a `let`, a result or a field; never at a bare type parameter. Two impls accepting one argument `E0181`. `Lift` does not enter method lookup, so it cannot make an `E0164`. §3.2.3's "the only implicit conversion" stays true, now said of `Lift` | 0, 4 |
| D-19 | SM-18: how the analog solver keeps `last_accepted` | A term kind beside the delay and convolution terms of ABI Annex C ("term histories", updated at the acceptance of a solution), holding one `f64` per instance: the value at the last accepted point, `None` before the first. The ABI text and the term kind are phase 0 and 2; the task reads how TR-BDF2's internal stage and a rejected step reach the term histories today and keeps the accepted value through both | 0, 2 |
| D-20 | SM-11: an instance with a value input, fused into its placer today | Phase 1 keeps its path and branch currents in the metadata on today's fusion (the host reads `i(v1)`, sweeps `v1.dc`); the hoisting rules themselves go in phase 7 | 1, 7 |

---

## Phase plan

Each phase: its spec text first (reviewed), then code; the refusal rows it empties are deleted in the same commits;
its first task re-checks its part of "Changes to programs accepted today" against the suite (COMPAT-01). Two rules
order it: a phase depends only on what is before it, and no working path is deleted before its replacement covers
what it covers. Sizes: S under 10 tasks, M 10 to 25, L 25 to 50, XL above.

| # | Phase | Depends on | Size |
| --- | --- | --- | --- |
| 0 | **The amendment.** P1 to P5, T1 to T3, the code map, F1 to F8, the compatibility list; the text-only SC and CD entries (CD-96, 105 to 110, 118, 119); Appendices A, B, C (the three limits), G (the Verilog-AMS edition), H (the derivative column), `index.md`; the ABI text (CD-112, the bullets of CD-117, CD-140; the text leaf of a record field waits for T285); items D-1 to D-15. **Held back to the task that changes the code** (the spec is never ahead of the code, line 85; the verifier of phase 0 found them landed early, V-2, and the user ruled): index §0.10 rows 28 and 30, the warning-codes paragraph and the glossary rows (stage, reference, event position); §3.1.9 and the `E0132`/`E0134` retirement; §3.6.4 and `E0171` (H18); §19 rules 2, 4, 14, 15; the `E0802` text of Part VIII; Appendix C.2.3 per item, the run keys `ttol` and `dt_min`; G.38 per item, G.67 and G.68 closed; ABI §2.5, §5.3's `known`, §7.5 and §9.2, `WHOLE_ARRAY` on `DISCRETE_PIN_CHANGED`; the stage words and the B.2.1 row citations of Parts III and IV (phase 5); the sections of phases 1 to 3 (each with the code task of its receiver in `tasks.md`: T53, T57, T59, T60, T71, T84, T85, T94, T103, T104, T106, T112, T244); the ABI text of the text leaf (T285), of the last-accepted term (T104), CD-4 (T398), CD-24, CD-113, CD-114, CD-115 and CD-116 (T409), CD-79 (T410), CD-98 (T412); `E0164` (T154), `E0459` (T85), the `E0802` row (T348), Appendix C.2.3 and G.38 per item (T444), the warning record of §19 rule 15 (T366), the C.1.2 row "`let` and value inputs" (T56), §14.7.5's clause on a `limit` result read in a reaction (T274). The sections phases 1 to 3 need are written and reviewed first **Amendment A4** (2026-12-11) is applied to this plan after phase 0 closed: its text is written out and reviewed in sub-phase 0e before any of its code | none | M (text) |
| 1 | **Needs of the device library.** Code final: SM-02 (a result is a named value; the single-use check goes), SM-03 / H4 (named `let`s in the metadata, `--print`, records), SM-07 / L102 (analog solver). Tests final, lowering replaced in phase 6: SM-01 and SM-08 (the scope of a `noise` density and of a `convolve` input becomes the block's scope, on today's lowering), SM-04 / L101 and SM-09 / L97 (a bound param value and an initial value at stage `param`, on today's param lowering). Added 2026-12-11: SM-10 (a flow probe in a value input), SM-11 (an instance with a value input named in the metadata, D-20), SM-12 (an array carrier read in `analog`, the transpiler fix; an element assignment in a `fn`, final), SM-13 (a `ddt` input under an `if` over a body `let`), SM-14 (`unwrap` with no guard: the runtime gains the call; final with `Option` in MSL in phase 6), SM-15 (value forms in the argument of `at`), each on today's lowering with final tests | 0 | L |
| 2 | **`ddx`: the tangent rule in `piperine-ir`.** Tangents by shape, tangent statements, tangent functions, the block frame, second order, recursion, `rem_euclid`, `E0459`. SM-05 / L74, L73, CD-59, CD-19. Final. Added 2026-12-11: SM-16 (float `%` with its derivative row, lowered on today's paths; moved here from phase 4) and SM-18 (`last_accepted`: the `std` declaration, the term kind of D-19 in the ABI and the analog solver, tangent 0, the Meyer cell of T68; the sensitivity along a trajectory, SM-18 AC 6, moved to `gradients` on 2026-12-11). `analog/symbolic.rs`, `expansion.rs`, `partial.rs` stay and pass loops, early returns and composite calls through to the differentiator | 1 | M to L |
| 3 | **SM-06: lengths over const generics.** `IntegerFolder` gains const generics at an instantiation and the token-for-token comparison in a generic definition (final); the refusal at elaboration is lifted on today's param lowering. Added 2026-12-11: SM-17 (an `f64` method in a bound param value and in a `const`, on today's constant evaluator, bit for bit with the run) | 1 | M |
| — | **Merge point.** Phases 0 to 3 are what `spice-models` waits for: all eighteen needs, SM-01 to SM-18. Merging them to `main` before the rest needs the user's word, because the gate policy runs the full gate once per feature (Tech Decisions) | 3 | — |
| 3b | **`E0324` ahead of phase 7** (the orchestrator's ruling of 2026-12-12). It covers four things. A module template with a result satisfies `F: Fn(..) -> f64` with const generics substituted (`E0360`), and so do a type parameter's default and a trait constant that each impl gives. An array of nodes is written in place and read through the array port of a module with a result. An operand may have a composite value type. The sources of `std::spice` take carriers only: the independent sources take a waveform template and the behavioural sources a law template. `E0324` lands with the fixtures migrated. Closures and the sensing sources stay in phases 6f and 7c | merge point | M |
| 4 | **P1 with the checker half of P5.** Intrinsic structs and traits in `std`, `gnd`, the carrier traits, lookup with `E0164`, identity-only language items (`BUILTINS`, `CORE_NAMES`, `CARRIER_METHOD_NAMES` deleted; CD-30, CD-74). The one binder (CD-14, 28, 102) and expected types (CD-49, 50, 52, 57, 69, 71, 76; D-5). Operators as trait functions, `\|\|` and `&&` as `LogicalOr` and `LogicalAnd` with `E0440` retired (A1, D-16), `?` as `Try` (A2, D-17), `Option` an ordinary enum, `T?`, `Omittable` and `Lift` in the binder (A3, D-18), `As<T>`, associated constants, structural derive, `str` order, `Zero`, `IntoIterator`, Appendix H typed from signatures, the trait in the IR function name (CD-18), the Rust survey. F6. CD-15, 16, 25, 27, 29, 31, 36, 47, 48, 53, 56, 60, 66, 81, 93, 95. **Amendment A4:** the constants of `std` and of `std::spice` (NAME-14, SM-21); natures by capability: the bodiless `nature`, `Potential<Q>`, `Flow<Q>`, `Continuous`, the bounded probes, the kind of a nature from its impls, the migration of every nature declaration, a generic over a nature checked in its definition (NAME-15, NAME-16; exception 10 deleted) | 0; 2 for float `%` | XL |
| 5 | **P4.** The stage inference and T1 as data; `#[stage]`; `FunctionClass`, `judge_core_place`, continuity and the event slot removed; `E0122` retired; CD-2, 20, 21, 37, 38, 64, 67, 85, 88, and the classification half of CD-65 | 4 | M |
| 6 | **P3 and P2 together: the evaluator.** Known value and residual, the classes of P3.3, leaf sets with selector and environment, specialisation, the three limits, `Option` as an IR enum; the constant evaluator, the five inliners and the three language-side `ddx` files deleted. It lands by position family, each step deleting the old path of that family: const contexts (the `Constant` family to 0; CD-1, 17, 26, 46, 54, 55, 72, 73, 75; the equality target); the unroller reads a structural param (the other half of CD-65); reactions and definitions (`Pattern`, `EventFunction`; CD-51, 61, 70, 77, 78); `analog`; the body. Between steps a table says which family calls the evaluator; it shrinks to nothing. **Amendment A4:** a closure param called in `analog`, its environment recomputed at a host `set`, a read through a parameter is not content (ELAB-12, ELAB-13) | 2, 3, 4, 5 | XL (the largest) |
| 7 | **The rest of P5, and F7.** Instances without hoisting rules, a `const` choice elaborates one arm (P3.7), anonymous names by written position (CD-11, 120), templates and alias (CD-33, 34, 35, 62), generated arrays and reach (CD-3, 63, 84; L76, L87, L94 to L96). **Amendment A4:** a device's port list holds carriers (`E0324`, CALL-06, CALL-07), instance multiplicity (INST-01), and in `std::spice` the behavioural sources as closures, the independent sources with a waveform template and the adoption of `InstanceMultiplicity` (SM-19, SM-20, SM-22). **A4.7, last (sub-phase 7d):** a value has no memory: the explicit nodes, `Charge`, `Flux` and `Tracked`, every site of the nine operators rewritten over a signal, then their declarations as functions over a carrier, and `ddt` read in a reaction (HIST-01, HIST-02) | 6 | L |
| 8 | **T2, F2, F3.** Drives and initial values (CD-7, 32, 58, 87, 126), arrays of carriers (the `Digital` family to 0), `where` on signals and on a module at a host `set`, `expect` removed, `SFix`/`UFix` in `std` with the buck's PID rewritten | 4, 7 | L |
| 9 | **F4, F5.** Warnings (CD-80, 100; `W0301` of CD-32), lexer and parser fixes (CD-39 to 44, 97, 111), diagnostics (CD-82, 83, 91, 103, 108), global streams and `(t, n)` in records (CD-22, 68); the refusal table reaches its end state and the guard pins it | 5, 7, 8 | M |
| 10 | **F9.** Owner, solvers, ABI, the host rows in scope: CD-4, 5, 6, 8, 9, 10, 12, 13, 23, 24, 45, 79, 86, 89, 90, 94, 98 to 101, 104, SC-31; L62, §4.7-c; H3, H5, H9 (text), H16, H17, H18 | 9 | L |
| 11 | **Proof and records.** Four re-run tasks (L58, §4.7-b, D3, H9); galleries (U4, SC-22 to SC-25), Part V tests (U6), U1, U3, U8; the old spec's probes (G4, G5), §15.1's trace (SC-1); the Book (CD-121 to CD-148, the 11 uses of `.expect(`, the anonymous-instance paths, the listings with per-instance streams) under the Book review gate with the artifacts republished; `GAPS.md` and `ROADMAP.md` rewritten with the outside owners; the `MD` entries; the full gate once. **Amendment A4:** the Book's text on natures, constants, devices and sources, under the same review gate | all | L |

By the size classes the feature is between about 270 and 530 tasks (250 to 500 before 2026-12-11; SM-10 to SM-18
add about 15 to 25 tasks to phases 1 to 3, and amendments A1 to A3 about 5 to 10 to phase 4). It is the largest feature of the repository; phase
6 alone rewrites most of `src/elaboration/` (24 179 lines today).

```mermaid
flowchart LR
    P0[0 amendment] --> P1[1 device needs] --> P2[2 ddx tangent]
    P1 --> P3[3 lengths]
    P0 --> P4[4 P1 + binder]
    P2 --> P4
    P4 --> P5[5 stages]
    P2 --> P6[6 evaluator]
    P3 --> P6
    P5 --> P6
    P6 --> P7[7 instances, F7]
    P7 --> P8[8 T2, where, fixed point]
    P4 --> P8
    P8 --> P9[9 streams, diagnostics]
    P9 --> P10[10 F9]
    P10 --> P11[11 proof, Book, records]
```

### Rework: what is written and later replaced

No fixed small number is claimed. This is the price of unblocking the device library before the evaluator exists and
of landing P1 before it.

| What | Written in | Replaced in | Size of the part thrown away |
| --- | --- | --- | --- |
| The lowering of a `noise` density and of a `convolve` input in the block's scope (SM-01, SM-08) | 1 | 6 | S: two lowering files and their `Option` pair handling. The tests stay |
| A `let` or a `match` in a bound param value and in an initial value (SM-04, SM-09), on today's param lowering and `ConstFault` | 1 | 6 | S. The tests stay |
| The pass-through of loops, returns and composite calls in `symbolic.rs` and `expansion.rs` | 2 | 6 | S |
| `IntegerFolder` widened to const generics; composite param values of a computed length on today's param lowering (SM-06) | 3 | 6 | S. The comparison rule and the tests stay |
| SM-10, SM-12 to SM-15 on today's lowering; SM-17 on today's constant evaluator; float `%` (SM-16) on the old paths | 1 to 3 | 6 | S to M: the lowering cases and the evaluator rows. The tests stay |
| `\|\|` and `&&` typed through `LogicalOr` and `LogicalAnd` while today's lowering still evaluates `bool` and `Event` operands; `Option`'s H.4 methods and `Try` typed from their MSL declarations while today's pair lowering runs them | 4 | 6 | S: the bridge from the new typing to the old lowering |
| The forms phase 4 adds, made to run on the old paths: user operator impls, the associated constants, `str` order, `Zero`/`IntoIterator` and about seventeen surveyed methods, each a row in `src/elaboration/constants/evaluator/methods.rs` and in the five inliners, and for a user operator under `ddx` a case in `analog/symbolic.rs` | 4 | 6 | M: about 25 forms in up to seven places. Without them phase 4 cannot delete its refusal rows in the same commits. The alternative is to leave those refusal rows until phase 6 |
| The tangent of an `Option` local, on today's pair lowering | 2 | 6 | S: the rule and the tests stay |
| The stage inference reading closures and events from today's checked forms | 5 | 6 | S: the reader; the inference stays |
| The family table of phase 6 | 6 | 6 | S, gone at the end of the phase |
| Amendment A4: SM-10 and SM-11 on today's sources (T56, T57, T66 to T68: a device with a value input, `VoltageSource { .. }(a, gnd, None)`); a nature with fields read as the impls its fields stand for, while both forms parse | 1, 4 | 4, 7 | S: the fixtures' sources are re-pinned once by the tasks of SM-19 and SM-20, and the bridge from fields to impls goes with the task that refuses a nature with a body. The tests stay |
| Amendment A4, A4.7: `last_accepted` declared, typed and lowered as an intrinsic module over a value (T97, T101, T103, T105, T106); `ddt`, `delay`, `convolve`, `cross` and `limit` over values in every fixture written before 7d | 2, and 1 to 7c | 7 | S for the declaration and the position rule of `last_accepted`; the term kind, the solver and the tangent are final. The fixtures are rewritten once by T492 to T495 and their probes dropped by T497 and T498. The tests stay |
| Goldens: every path with `$`; the H4 paths of phase 1 that go through an anonymous instance; every record golden (CD-68) | 1 | 7, 9 | re-pins, each done once |

About 40 to 65 tasks in all: 25 to 40 in phases 1 to 3, 10 to 15 in phase 4, 5 to 10 for the reader of phase 5, the
family table of phase 6 and the re-pins.

### T559. Every operator is the call of its impl: the plan

Written 2026-12-24 from the source at `28a5b0613`, before any code. As the task was written it made the code larger (finding 1). What
follows is what was found, the smaller form, which is the one built, and the two decisions behind it.

**What an operator was.** `binary` and `infer_kind` (`types/value/expression.rs`) and `operator_by_trait` (`types/value/operators.rs`)
chose by the category of the left type. A struct, an enum or a type parameter is typed by `operator_call`, the call of the `impl`, and
the callee is recorded. Any other type is typed by the built-in rule (`operands_of`, `shift_amount`), and no callee is recorded. The
choice among `impl`s already reads the table for a primitive, once for each operator (`has_composite_right_operand`).

**Findings.**

1. *Recording a callee for a primitive adds code.* "This operator has no callee" is how the readers know that the engine runs it. At
   least four act wrongly on a recorded engine function: `lower_expression` and `compound_value` lower a call of a function with no body,
   `has_effect` (`argument_order.rs`) holds every arithmetic argument in a local, and the compound assignment of `symbolic.rs` leaves
   the tangent pass. Each would need the test "and the engine does not run it", which `None` states today. The traversals that follow
   callees (`call_graph.rs`, `intrinsic_reach.rs`, `stage/inference.rs`) would visit one more function for each operator.
2. *An open literal has no `impl` where it is typed.* `let n = 1 + 2;` waits for a use (§1.4.9), and `UInt<N>` and `Int<N>` both take it.
   A recorded callee needs a second pass once the literals settle, which the recorded type does not.
3. *The built-in rule is not only a category test.* `1 + x` and `x + 1` give one type because the operands meet in either order
   (`in_typing_order`), and an expected type reaches both operands (`operand_of_an_impl`, `E0432` in a commit). For an `impl` whose
   `Rhs` is `Self` that is the inference of the call (§1.4.4), so it stays whatever the entry is.
4. *The messages for a missing `impl` do not follow H.10 rule 1 for a type that is no struct and no enum.* `true + false` says "expected
   `f64`, found `bool`" twice, `"a" + "b"` and `(1u8, 2u8) + (1u8, 2u8)` too, `-true` and `!1.5` name `f64` and `bool`, and `1.0 & 2.0`
   names no trait. The rule, and NAME-07 AC 3, ask for the missing `impl`, as `Some(1u8) + Some(2u8)` says it. This is a divergence.

**What goes away, in the smaller form.** `takes_operator_traits` and `OperatorTyping`; the two cases of `==` that ask for the category; the
arms of `-`, `!`, `<<` and `>>` that ask for it. One entry takes the operator, the operands and the type expected, asks the table for the
`impl`s of the left type (its derive among them) and has three ends: the `impl` runs a body, and it is `operator_call`; the engine or a
derive runs it, and the operands meet by the rule of finding 3; there is none, and it is the one refusal, `operator_refused`.

**What stays, and why.** `operands_of` and `shift_amount`, as the inference of an engine `impl` (finding 3). `None` in `Types::callee` for an
operator the engine runs (findings 1 and 2): its meaning becomes the rule "the `impl` has no body", not "the type is a number". `Event`,
carriers, natures and values read through a template keep their own entry before this one.

**Codes.** Every refusal stays `E0180`, `E0181` for two `impl`s and `E0432` in a commit. `1u8 + 2u16` keeps its message and its place: the
operand is refused by the `Rhs` of the one `impl`. The six forms of finding 4 change their message, and those of `+`, `-` and `!` move
from the operand to the operator, two diagnostics becoming one.

**Cost.** Measured with the lane binary of `main` before this branch, on a loaded machine, 20 functions of 100 `f64` operators each: the
check goes from 0.38 s to 0.57 s, near 0.1 ms for each operator, and 1000 more `impl`s in the project do not change that difference
(0.76 s to 0.92 s). The walk over the table is not what an operator costs, so the plan asks for no new index. A body is checked once,
not once per instance, so the cost follows the source and not the size of the design. Recording a callee would add an entry of a
`BTreeMap` for each operator and buy nothing.

**Decisions** (PARA REVISÃO, 2026-12-24).

1. The criterion is: no test of the category of a type chooses how an operator is typed; an operator whose `impl` has a body, or that goes
   through a bound, is recorded as the call; one the engine runs has no callee.
2. A refusal follows H.10 rule 1: one `E0180`, at the operation, naming the missing `impl`.

**What was built.** `binary_operation` and `unary_operation` (`types/value/operators.rs`) are the one entry. `engine_runs` asks the table
whether an `impl` with an intrinsic body, or a derive, gives the operator for the type; `engine_takes` adds the right operand where the type
has a written `impl` as well (`impl BitAnd<Logic> for bool`). What it does not take is `operator_call`, which calls or refuses. `operands_of`
went too: with one rule, "the second operand is checked against the first" is one line. `||` and `&&` on any type but `bool` and
`Event` take the same refusal, by `LogicalOr` and `LogicalAnd`.

Three things the table does not say, and what was done:

- `std` has no `impl Neg for UInt<N>`, and §1.5.2, §1.5.20 and the paragraph before §1.5.1 give an unsigned integer a `-`; §22.7 lists
  `Neg` for `Int` and `Float` only. §1.5.20 defines it as `0 - x`, so `engine_runs` takes `-` where the engine runs `Sub`. The rule is
  better written as the missing `impl`, which needs the text of §22.7 changed: an open question.
- `impl LogicalOr for bool` has a body in MSL and no callee is recorded: a `bool` keeps its entry in `logical`, whose lowering is the
  short circuit.
- A bare integer literal on the left of a written `impl` (`3 & l`, `l: Logic<4>`) is weighed as an argument is (§1.4.9): the right operand
  gives the `impl`'s parameters first, and the literal takes the self type they make (`u4`); one that does not fit is `E0909` at the literal.

---

## Spec amendment plan

Which sections each phase rewrites. Phase 0 drafts the whole amendment once, so that it is reviewed as one text, under
`.specs/features/spec-closure/amendment/` (one file per Part). It lands in `docs/spec/` in two ways: phase 0 itself
lands the text-only entries, and the sections of phases 1 to 3 land in the task that changes the code each states (each such task
says "held back from phase 0"); every later phase moves its own sections into `docs/spec/` as its first task. So `docs/spec/`
on the branch is never ahead of the code by more than the phase in progress, and the merge point after phase 3 leaves `main` with a spec its code follows
(`CLAUDE.md` rule 1). The task that receives each section of each draft is named once, in
`compat/draft-receivers.md` (the phase 0 fix, round 3); that table is the one list, and the rows below summarise it by phase.

| Phase | Sections of `docs/spec/` (and `docs/abi/`) |
| --- | --- |
| 0 | Text only: §0.3 (`Pnnnn`), `index.md` (SC-6), §15.1 and §0.5 row 11 (SC-1), §19 Resolution (SC-7), §7 production (SC-10), §8 rule 6 (SC-11), §3.6.10, §3.2.12, H.8 rule 8 (CD-95), A.6 (CD-96), Part VII (CD-106 to CD-110, SC-15 to SC-17), Part VIII table (CD-105, SC-4), Appendices A and B (SC-14, 19, 20, 21, 27), Appendix C (SC-8, X2, C.2.1 rows of CD-119), Appendix G (SC-5), galleries (SC-22, 24, 25), SC-28 to SC-30. ABI: CD-112, the bullets of CD-117, CD-140, the text leaf of Part I waits for T285, and CD-113, CD-114, CD-115, CD-116, CD-98, CD-79 and CD-4 for the phase 10 code tasks (T398, T409, T410, T412). For phases 1 to 3 (written and reviewed in phase 0, landed by the code task that holds each, never by phase 0): §21 (named `let`s, rule 5), §8.3.5 and §14.7 (a result read many times), §14.2.3 amendment (the tangent rule replaces the list of forms), Appendix H derivative column, §3.9 and §1.2 (lengths over const generics), §14 inputs of `noise` and `convolve`, the T1 rows "bound param value" and "initial value"; for SM-10 to SM-18 (2026-12-11): §8.3 (an instance with a value input is named, SM-11), §1.5.12 (an element of a local array is a place), §14.6 and §13 rule 11 (value forms in an event argument; their stage wording lands with T205, phase 5), H.6 (float `%`), a new §14.15 `last_accepted` and its row of §8.3.6, the ABI's term kind and Annex C row (D-19) |
| 4 | Part I: §1.1 Resolution (`u8::MAX`), §1.3.7 (discriminants), §1.4.5 (`As`), §1.5.1 to §1.5.5 and §1.5.23 (operators by trait), §3 rule 10, §3.1.3, §3.1.7, §3.4.2, §3.7.7, §3.7.8 (lookup), §3.2.2 to §3.2.16 (one argument rule), §1.2.12, §1.4.4 (expected types), §3.3.4 list; Part II: §4 rule 11, §5.2.7, the per-method "applies to" lists (`part_ii_carriers.md:211`, `:295`, `:351`, `:353`, `:433`), `gnd` (`:410`, `:435`); Part IV §14 rule 1; Appendix A contextual keywords and rule 8; Appendix H: H.10 (rule 5 reversed, the operator traits), the method signatures, §22.9.1; Part VII `part_vii_stdlib.md:2518`; rows `E0131`, `E0132`, `E0134`, `E0164`, `E0189`, `E0457`, `E0162`, `E0182`, `E0125`. Amendments A1 to A3: §13 rules 1, 2, 9, 14 and the definition of an event position; §1.8.14 (`?`); §2's `Option` row (a consequence of the derived-enum rule); §3.2.2 to §3.2.10 (`Omittable`, `Lift`); §8.3.7; Appendix B (the type form `T?`); H.4 and H.10 (`LogicalOr`, `LogicalAnd`, `Try`, `ControlFlow`, `Omittable`, `Lift`); rows `E0440`, `E0185`. **A4** (each section's receiver is in `compat/draft-receivers.md`): Part I §1 constants table; Part II §4 (rewritten), §6 probe table and rules 4, 10; Part IV §11 (`Short`); Part VII §22 constants, §22.2.2, §22.13 rule 5, `std::carriers`; A.1 and A.4 (the words of a nature field leave), B.3.2 (`nature_decl`), B.1.1 and B.1.2 (the counts); H.2; Appendix I.2; rows `E0201`, `E0204`, `E0205`, `E0206` |
| 5 | Part I §3 rule 0, the class table, rule 6, §3.1.4; Appendix B.2.1 to B.2.3 (become the print of T1); Part IV §14 "Allowed in" column, rules 3 to 5, §14.2.1; §8.2.5 and its four restatements; §8.3.4 table; §8.1.2 (structural params by T1); rows `E0122`, `E0450`, `E0601`, `E0318`, `E0304`, `E0336`, `E0442`, `E0452`, `E0458` |
| 6 | Part I §1.2.9, §1.4.7, §1.5.11, §3 rule 7, §3.1.5, §3.1.6, §3.9.3, §3.9.4 (`const fn` leaves); Part II §7 rule 9; Part III §8.2.7, §8.2.12, §8.2.14, §8.3.14, §8.4.1, §8.4.6; Part IV §13 rule 8, §14 rule 9; Part VI `include_str` (`part_vi_io.md:168`); Appendix B.2.3; Appendix C.1.1 ("an implementation may inline" becomes a note) and C.2 (the three limits, the equality exposures); Appendix H `:191`, `:256`; rows `E0133`, `E0188`, `E0126`, `E0106`, `E0441`, `E0443`, `E0610`, `E0611`, `E0112`, `E0606`. **A4:** Part I §3 rule 7 (a closure parameter is a handle too), Part III §8.1.19 (the environment of a bound closure at a `set`), §8.4 (the example of a device that takes a closure) |
| 7 | Part III §8.3.6, §8.3.12 (hoisting leaves the normative text), §8.4.4, §8.6.2 to §8.6.11 (alias), §8.2.7 (generated arrays, gaps); Part VI §21 rules 1 to 3 (the anonymous component); rows `E0361`, `E0380`, `E0382`, `E0342`, `E0343`. **A4:** Part III §8 syntax, §8.1 intro and table, §8.1.4 (placed or called), §8.1.5 to §8.1.25 and §8.3 ("operand"), §8.1.14, §8.5.3, §8.5.5; Part I §3 rule 13, §3.3; Part II §6 rule 17; Part IV §11 rules 3, 5, 13, §14; Part VI §21 rule 8; Part VII §22.8, §22.13 rules 10, 11 and the new rule on closures and templates; B.2.1 row 20; G.54 and the new G entry; H.8; Appendix I.5 and `std::spice::multiplicity`; row `E0324`. **A4.7:** Part II §5.3 (history), §6 rule 2 and the new rule of the explicit node; Part IV §13 (`cross`), §14 table, §14.5 to §14.7, §14.9, §14.14, §18 (`limit`); Part VII §22.2 (`Charge`, `Flux`, `Tracked`, `above`, `absdelta`, `last_crossing`) and §22.8; B.2.1; Appendix C; ABI §6 if T496 adds the read of a term's rate |
| 8 | Part I §3.3.4; Part II §5.2 (drives, T2), §7 rule 10; Part III §8.1.1, §8.1.7, §8.1.17, §8.2.10 (the target table becomes T2); Part VII (`SFix`, `UFix`); Appendix G (G1, G2 recorded); H (`Option::expect` leaves); rows `E0231`, `E0311`, `E0264`, `E0223`, `E0338`, `E0802` |
| 9 | Part VI §19 (global streams, `(t, n)`), §22.9; Appendix A (lexer rules), B (parser rules), A.4 (attribute forms); the warning tables (`W0101`, `W0301`, `W0501`); rows `E0605`, `E0607`, `E0900`, `E0904`, `E0204` |
| 10 | Part V §15 steps 2 to 3, §16, §17.3 (`etol`), T2 to T4 rounding, `E0502`; Part VIII §23 (run keys `ttol`, `dt_min`; `set` and `where`); ABI §2.5, §5.3, §7.1, §9.2, §10, §13 |
| 11 | Appendix C.2.3 and G.38 (per item what runs), Appendix F.3 (`Dram1T1C`), Appendix I (the D6, D7 scope rows); the Book |

---

## Data Models

The models are the types named under each component. Their relationships:

```rust
/// When a value is fixed. The order is the language's (P4.1).
enum Stage { Const, Param, Analysis, Discrete, Solve, Continuous, Linearized }

/// One row of T1, as data.
struct PositionRow { position: Position, admits: Stage, emits: bool, places: Option<Code>, code: Code, structural: bool }

/// How the evaluator treats an expression in a position (P3.3).
enum PositionClass { Required, Conditional, Specialised, Residual }

/// A value with no `Repr` (P2.2).
struct ElaborationValue { leaves: LeafSet, selector: ExpressionId, environment: EnvironmentType }

/// What the evaluator returns for an expression.
struct Evaluated { residual: ExpressionId, known: Option<KnownValue>, value: Option<ElaborationValue> }

/// The path component of an anonymous instance (F7.3).
struct AnonymousComponent { module: Name, ordinal: u32, loops: Vec<u32> }
```

**Relationships**: `PositionRow.admits` bounds the `Stage` of the expression; a † row makes a param structural and
puts the expression in `PositionClass::Required`. An `ElaborationValue` has a `Stage` (its content stage). The POM
holds none of these: they live in `Types`, in the evaluator's side tables and in the IR.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| --- | --- | --- |
| An expression later than its position admits | The code of the position (T1), the message naming the chain through functions, `let`s and operands | One code per position, wherever the excess was written |
| A form the grammar does not derive | Parse error `E0900` (or the code of B.3.6) | No form is accepted by accident |
| A form valid by the spec and not implemented | `P0001` with an owner; after this feature only the four `extern` rows | `P0001` stops answering valid programs |
| A failed invariant of the tool | `P0004`, never `P0001` | A tool defect is named as one |
| A panic in a required evaluation | `E0104` at elaboration | The author sees it at `check` |
| A panic in a run (an index of a dispatch, a negative shift, crossed `clamp` bounds) | `E0105` naming the instance and the time; never a raw Rust panic | A run fails with a code |
| An evaluation or a specialisation that does not end | `E0106`; instance nesting `E0341` | A bound instead of a hang |
| A warning | `Wppnn`, no change of result or exit status; in a run a record on `sim`; `--deny-warnings` makes it an error | Advice that cannot break a build unless asked |
| A check that fails | Elaboration does not run | No second, misleading error |
| A solver singularity (a floating `switch` branch) | `E0503` | No panic on a user path |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| --- | --- | --- | --- |
| R-1. Phase 6 is the redesign: one phase rewrites most of `elaboration/` | `src/elaboration/` (24 179 lines), `src/elaboration/constants/evaluator/` (16 files) | A long branch on which old and new paths coexist | Landing by position family, each step deleting the old path of its family; the family table shrinks to nothing; the refusal table is the progress meter |
| R-2. Five inliners and a second evaluator give one construct several meanings today | `src/elaboration/digital/records.rs:78`, `functions/events.rs`, `functions/handles.rs`, `analog/symbolic.rs`, `value/returns.rs` | A form added before phase 6 needs a row in up to seven places (rework table) | The rework is sized and accepted; the alternative per form is to keep its refusal row until phase 6 |
| R-3. A third folder of constants exists because the elaborator's evaluator reads the finished type table | `src/types/value/lengths.rs:72` | SM-06 before phase 6 widens code that phase 6 deletes | The comparison rule and the tests are final; only the folder's new cases are thrown away |
| R-4. An environment that holds a value of its own type (a closure wrapping itself in a run-time loop) needs an indirect payload in the lowered enum | probe `q1c.msl`; `crates/piperine-ir/src/model/types.rs` | The IR may need a boxed payload | Phase 6's first task reads how today's lowering runs `q1c.msl`; I did not read it, so the mechanism is not asserted here |
| R-5. The differentiator handles one scalar variable and refuses a function that returns no `f64`, a recursive function and a local outside a function | `crates/piperine-ir/src/differentiate.rs:32`, `:55` | Phase 2 is a rewrite of the file, not an extension | It is in the IR crate, which survives; the tests compare against closed forms |
| R-6. The IR checks that a `limit` or `ac_stim` site is used by one expression | `crates/piperine-ir/src/model/check/code.rs:221` | SM-02 removes a check other code may lean on | Phase 1 replaces it by "a result is a named value" and runs the transpiler's targets |
| R-7. The code names an anonymous instance with `$`, the spec with `#` | `src/elaboration/structure/hoist.rs:233`; `spec/part_vi_io.md` §21 rule 3 | Every golden and `--print` path with `$` moves | One re-pin in phase 7; H4 paths of phase 1 through an anonymous instance are re-pinned then |
| R-8. A `const` choice prunes instances, and what is `const` depends on which params are structural | P3.7; `src/elaboration/structure/generation.rs` | A behaviour change that is not local to the `if` | Open question 17; anonymous names are numbered as written, so other paths do not move |
| R-9. CD-104 moves event instants of designs with a current `cross` | `piperine-solver`, `piperine-parity` twins | Parity numbers may move | They must stay inside `ToleranceContract`; no tolerance is retuned |
| R-10. Elaboration and run may differ in the last bit of an `f64` | `crates/piperine-transpile/src/runtime/real.rs`; `powi`, a cached library under another `libm`, a literal folded by the compiler | A const context could disagree with a run | A known value is never substituted outside a required evaluation; the equality target of EVAL-09; the three exposures are named in Appendix C |
| R-11. The solver refuses a param's derivative through a convolution by name | `crates/piperine-analog-solver/src/device/assembly.rs:767` | SM-07 is solver work, not front-end work | Phase 1; checked against a finite difference |
| R-12. The compatibility list is "what was found" | spec, "Changes to programs accepted today" | A program may change outcome with no row | COMPAT-01: each phase's first task diffs the suite; an unlisted change stops the phase |
| R-13. Two allowance files encode today's special cases (6 and 21 lines) | `crates/piperine-repository-guards/allowances/piperine-language/builtins_not_declared_in_std.tsv`, `std_items_found_by_spelling.tsv` | Guards fail as the special cases go | Each is a ratchet: a row is removed with the code it allows; the files are deleted at zero, in phase 4 |
| R-14. The Book has 11 uses of `.expect(`, per-instance streams and `$` paths | `docs/book/content.html` | A listing stops running in the phase that removes its form (8, 7, 9), before the Book phase | The phase that removes a form edits the listings that use it in the same commits, so the `book` target never goes red and no row is flipped to `refused`. The prose decisions (CD-121 to CD-148), the republished artifacts and the user's Book review happen once, in phase 11, before the merge. A refinement of the model, which named all Book edits in phase 11 |
| R-16. `Lift` is an implicit conversion a model may implement | P5.1; `src/types/value/call.rs` | A user impl could make a call accept arguments a reader does not expect, or make inference ambiguous | D-18's scope: argument positions only, after unification fails, one step, never at a bare type parameter, `E0181` for two candidates; it does not enter method lookup. A test per clause (CALL-01 AC 3 to AC 6) |
| R-17. `last_accepted` is a new kind of state in the analog solver | `crates/piperine-analog-solver`, ABI Annex C | TR-BDF2's internal stage or a rejected step could leak a value that was never accepted | D-19: the value is updated only at acceptance, as the term histories are; SM-18 AC 4 tests a rejected step and the TR stage; the Meyer cell compares with ngspice under `ToleranceContract` |
| R-18. `\|\|` and `&&` with a closure operand cost a call in every `bool` condition | `std/traits.msl`, the evaluator | Slower const evaluation and larger generated code before the evaluator inlines | The evaluator specialises a closure by its leaf set (P2, P3.3), so `a \|\| b` lowers to the `if` it was; until phase 6 the old lowering evaluates `bool` operands as today (rework table) |
| R-15. Size: 270 to 530 tasks by the size classes | this plan | Months of work on one branch | The merge point after phase 3; phases are whole units a worker batch can take |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| --- | --- | --- |
| Where the evaluator lives | A new module `src/evaluation/` used by `types/` and `elaboration/` | The model asks for one implementation both call; a module of `elaboration/` could not be called by the checker without a cycle (today's `ConstEval` takes `&Types`) |
| How an elaboration value is lowered | An IR enum over its leaves, tag = selector, payload = environment | `Option` becomes the same ordinary enum; a dispatch is a `match`; no new IR concept |
| T1 in the code | A data table `POSITIONS` compared with the spec's table by a guard | `CLAUDE.md` rule 7 (data tables, no macros); the table is normative, so it exists once in the code |
| How the amendment lands | Drafted whole in phase 0 under `amendment/`, moved into `docs/spec/` phase by phase | `CLAUDE.md` rule 1: the spec is never ahead of the code by more than a phase; the model said both "phase 0 writes the amendment" and "each phase amends first" |
| P3 and P2 in one phase | Phase 6, split by position family | A split by rule needs two expression lowerings to coexist |
| Device needs before the redesign | Phases 1 to 3 on today's paths, tests final | `spice-models` is blocked now; the rework is sized (40 to 65 tasks) |
| A merge point after phase 3 | Proposed; needs the user's word | The gate policy says the full gate runs once per feature; an early merge means a gate run for phases 0 to 3 and one at the end |
| H18 | Amend §3.6.4 (`<stem>_`, no error) | The model's raw-identifier fix cannot work (`r#extern` is `E0900`); the sentence already names the crate so |
| H4 collision | The body item keeps the path | Device models write `let rs = rs / m;` |
| `\|\|` and `&&` (A1) | Trait functions whose right operand is a closure | Short-circuit and the guard's evaluation at firing become the bodies of the impls; no rule of evaluation names `bool` or `Event` |
| Optional parameters and `Some` (A3) | Capabilities of the parameter's type, `Omittable` and `Lift` | `Default` would make every derived struct omissible; `From` would make every conversion implicit. Two narrow traits keep today's behaviour exactly with only `Option`'s impls |
| SC21 (SM-18) | A `std` intrinsic module with a declared stage, not a deviation from ngspice | The orchestrator's decision (delegated by the user); a module because it keeps state, as `delay`; `f64?` because "no previous point" is a value the model branches on |

| Requirement of `E0231` for an initial value | At elaboration | The old approved Q2 asked for it |

Project-level decisions (the five principles, T1 as the one description of a position, the stage list, the path of
an anonymous instance, streams global, `where` as the one check form, fixed point as a library) become `MD-95` and
following in `.specs/STATE.md` after the user approves them. None is written now.
