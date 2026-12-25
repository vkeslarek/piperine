# Language construct to POM

This page answers: *I wrote this in MSL; where is it in the model, and how do I get to it?*
Every production of the grammar's additions ([Appendix B.3.2](../spec/appendix_b_grammar.md)) has a
row, and so does every Rust item MSL inherits. Read a row left to right: the **construct**, its
**source form**, the **storage node** it becomes (see [Model](model.md)), the **handle** you read
it through and the **query** that reaches it (see [Reflection](reflection.md)).

Everywhere below `design` is a `Design`, `m` a `Module`, and `Declaration::children()` is the authored
tree one level at a time.

## Productions of the grammar's additions

| Construct | Source form | Storage node | Handle | Query |
| --- | --- | --- | --- | --- |
| `crate` | a package of the build: the root crate, a named dependency, or `std` | `CrateData` in `Design::crates`, linked from `SourceFileData::crate_id`, with `DependencyData` edges | `Crate` | `design.crate_named(name)`, `design.crates()`, `Crate::dependencies`, `Crate::dependency(name)`, `Reflect::owning_crate` |
| `file` | one source file: its inner docs (`//!`), then its items | `SourceFileData` (name, path, crate, text, `ast::File`), with the file's `Namespace` declaration as `root` | `Declaration` (the namespace) | `design.root().children()` |
| `item` | one top-level item of a file | `DeclarationKind` under the file's `NamespaceData` | `Declaration` | `design.root().children()` |
| `nature_decl` | `pub nature Electrical<..>;` | `DeclaredNatureData`, its generics the children | `ReflectedNature` | `design.nature("Electrical")`, `ReflectedNature::impls`, `ReflectedNature::kind`, `ReflectedNature::value_type` |
| `struct_field` | `pub in name: Type` in a struct | `FieldData` | `ReflectedField` | `Struct::fields`, `ReflectedField::direction` |
| `impl_block` | `impl<..> Trait for Type { .. }` | `ImplData` | `Impl` | `ReflectedNature::impls`, `Impl::trait_path`, `self_ty` |
| `impl_item` | `pub fn ..` or `pub const ..` inside an `impl` | `FnData`, `ConstData` (children of the impl) | `ReflectedFunction`, `Const` | `Impl::items` |
| `fn_decl` | `const? extern "C"? fn name<..>(..) -> T where c { .. }` | `FnData` | `ReflectedFunction` | `design.functions()`, `ReflectedFunction::params`, `ret`, `body` |
| `fn_param` | `self`, `name: Type` or the named variadic `..name: Type` | `FnParamData` | `ReflectedFnParam` | `ReflectedFunction::params`, `ReflectedFnParam::is_self` |
| `call` | `f(a, name: b)` | `BodyExpressionKind::Call` with `CallClass::Function` | `ReflectedExpression` | `ReflectedExpression::kind` |
| `argument` | `a`, `name: b` or the forwarded `..name` | `BodyArgument` (`name`, `forward`) | `ReflectedArgument` | `ReflectedArgument::name`, `ReflectedExpression::arguments` |
| `method_call` | `recv.m::<G>(a)` | `BodyExpressionKind::MethodCall` | `ReflectedExpression` | `ReflectedExpression::kind` (`res` holds the member) |
| `instance` | `Callee(a, b) { p: v }` | `BodyExpressionKind::Call` with `CallClass::Instance` | `ReflectedInstance` | `ReflectedModule::instances`, `ReflectedModule::instance(name)` |
| `callee` | the called path, call or `(expr)` | `BodyExpressionKind::Call::callee` | `ReflectedInstance` | `ReflectedInstance::callee` |
| `template` | `Path { f: v }` naming a module | `BodyExpressionKind::Struct` with `StructClass::Template` | `ReflectedExpression` | `ReflectedInstance::via`, `ReflectedInstance::via_template` |
| `module_decl` | `pub extern "abi"? module M<..>(ports) -> T where c { .. }` | `ModuleData` | `ReflectedModule` | `design.module("M")` |
| `alias_decl` | `alias A<..> = M::<..> { p: v };` | `AliasData` | `ReflectedAlias` | `design.alias("A")`, `ReflectedAlias::target`, `ReflectedAlias::chain`, `ReflectedInstance::alias` |
| `port` | `in a: Bit = false` | `PortData` | `ReflectedPort` | `ReflectedModule::ports`, `ReflectedModule::port(name)` |
| `dir` | `in` / `out` | `Direction` | `ReflectedPort`, `ReflectedField` | `ReflectedPort::direction` |
| `sigtype` | `flip Bit`, `[Bit; 4]` | `BodyTypeKind` (`Path`, `Array`, `Flip`) | `ReflectedType` | `ReflectedPort::value_type`, `Signal::value_type`, `Signal::nature` |
| `module_item` | a param, signal, `let`, definition or generation in a body | `DeclarationKind` under the `ModuleData` | `Declaration` | `ReflectedModule::items` |
| `param` | `r: f64 = 1k where r > 0.0;` | `ParamData` | `ReflectedParam` | `ReflectedModule::params`, `ReflectedModule::param(name)` |
| `signal_decl` | `signal s: Bit = false;` | `SignalData` | `Signal` | `ReflectedModule::signals`, `ReflectedModule::signal(name)` |
| `behavior_block` | `analog for M { .. }`, `digital for M { .. }` | `BehaviorData` | `Behavior` | `ReflectedModule::behaviors`, `analog_blocks`, `digital_blocks` |
| `names` | the `<N, M>` of `analog<N, M> for ..` | `BehaviorData::names` | `Behavior` | `Behavior::names` |
| `digital_item` | a reaction or a generation in a `digital` block | `ReactionData`, `GenerationData` | `ReflectedReaction`, `Generation` | `Behavior::reactions`, `Behavior::generations` |
| `gen<X>` | `for pat in e { .. }`, `if c { .. } else ..` over items | `GenerationData` | `Generation` | `ReflectedModule::generations`, `Generation::arms` |
| `reaction` | `on event { .. }` | `ReactionData` | `ReflectedReaction` | `Behavior::reactions` |
| `contribution` | `i(p, n) +> expr;` | `BodyStatementKind::Contribution` | `ReflectedContribution` | `Behavior::contributions` |
| `commit` | `q <- v after d;` | `BodyStatementKind::Commit` | `ReflectedCommit` | `ReflectedReaction::commits` |
| `place` | `s`, `s[i]`, `s.f` as the target of `=` or `<-`; a parenthesized place is `E0900` (B.3.2 note 4) | `BodyExpressionKind` (`Path`, `Index`, `Field`) | `ReflectedExpression` | `Definition::place`, `ReflectedCommit::place` |
| `attr_derivative` | `#[derivative(f, g)]` | `AttributeNode` | `ReflectedAttribute` | `Reflect::attribute("derivative")`, `ReflectedAttribute::paths` |
| `attr_derive` | `#[derive(Repr)]` | `AttributeNode` | `ReflectedAttribute` | `Reflect::attribute("derive")`, `ReflectedAttribute::paths` |
| `attr_link` | `#[link("x.osdi", model = "m")]` | `AttributeNode` | `ReflectedAttribute` | `Reflect::attribute("link")`, `ReflectedAttribute::positional`, `ReflectedAttribute::named` |
| `attr_repr` | `#[repr(u4)]` on an enum | `AttributeNode` | `ReflectedAttribute` | `Reflect::attribute("repr")`, `ReflectedAttribute::positional` |
| `attr_doc` | `#[doc = "text"]`, the form of a doc comment | `AttributeNode` | `ReflectedAttribute` | `Reflect::attribute("doc")` |
| `attr_stage` | `#[stage(analysis)]` on an `extern "intrinsic"` item of `std` or its parameter | `AttributeNode` | `ReflectedAttribute` | `Reflect::attribute("stage")`, `ReflectedAttribute::positional` |
| `STAGE` | the stage name `attr_stage` takes: `const` to `linearized` | `AttributeNode` | `ReflectedAttribute` | `Reflect::attribute("stage")`, `ReflectedAttribute::positional` |

## Constructs of B.1

The 64 constructs [Appendix B.1.2](../spec/appendix_b_grammar.md) lists as added to Rust, one row each, numbered as there, with the POM type or method that represents it. A construct that is a name (a core module, a core `fn`, a type or a carrier method) has no storage of its own: it is a declaration of `std`, found by its identity as a language item (see [Resolution](resolution.md)), and the call, instance or access that uses it carries a `PomResolution::Declaration` of it; `gnd`, the one keyword that names a value, carries `PomResolution::Ground`. `crates/piperine-language/tests/pom_docs.rs` (`every_construct_is_mapped`) reads the numbers and spellings of B.1.2 and fails when a construct has no row here.

| # | Construct | POM |
| --- | --- | --- |
| 1 | `module` | `ModuleData`, `Module`; `design.module(name)` |
| 2 | `nature` | `DeclaredNatureData`, `Nature`; `design.nature(name)` |
| 3 | `signal` | `SignalData`, `Signal`; `ReflectedModule::signals`, `ReflectedModule::signal` |
| 4 | `on` | `ReactionData`, `Reaction`; `Behavior::reactions` |
| 5 | `out` | `Direction` (`Direction::Out`); `ReflectedPort::direction`, `ReflectedField::direction` |
| 6 | `flip` | `BodyTypeKind::Flip`; `ReflectedType::kind` |
| 7 | `after` | `DefinitionData::after`, `BodyStatementKind::Commit`; `Definition::after`, `ReflectedCommit::after` |
| 8 | `in` (new use) | `Direction` (`Direction::In`); `ReflectedPort::direction`, `ReflectedField::direction` |
| 9 | `extern` (new use) | `ModuleData::abi`; `ReflectedModule::abi` |
| 10 | `analog` | `BehaviorKind::Analog`, `BehaviorData`; `Behavior::kind`, `ReflectedModule::analog_blocks` |
| 11 | `digital` | `BehaviorKind::Digital`, `BehaviorData`; `Behavior::kind`, `ReflectedModule::digital_blocks` |
| 12 | `potential` | `BodyExpressionKind::Call` of the `std` function `potential` (`Design::call_is_probe`); `Design::probe_role` (`ProbeRole::Potential`) |
| 13 | `flow` | `BodyExpressionKind::Call` of the `std` function `flow` (`Design::call_is_probe`); `Design::probe_role` (`ProbeRole::Flow`) |
| 15 | `+>` | `BodyStatementKind::Contribution`; `Contribution`, `Behavior::contributions` |
| 16 | `<-` | `BodyStatementKind::Commit`; `Commit`, `ReflectedReaction::commits` |
| 17 | optional trailing parameters | `PortData::default`; `ReflectedPort::default`, `ReflectedInstance::connection` (none for a left-out argument) |
| 18 | named arguments | `BodyArgument::name`; `ReflectedArgument::name`, `ReflectedExpression::arguments` |
| 19 | SI suffixes | `LiteralKind::Float`; `Literal::suffix` |
| 20 | `Event` | `LanguageItem::Event`, the intrinsic struct of `std::core`; `LanguageItems::primitive` (`PrimitiveType::Event`) |
| 21 | `Analysis` | `LanguageItem::AnalysisDc`, `LanguageItem::AnalysisTransient`, `LanguageItem::AnalysisAc`, `LanguageItem::AnalysisNoise`, the variants of the enum of `std::core`; `LanguageItems::names` |
| 22 | `uN` / `iN` / `fN` | `PomResolution::PreludeFamily`; `LanguageItems::primitive` (`PrimitiveType::Number`), `NumberFamily::of_name` |
| 23 | `Repr` | `LanguageItem::Repr`, the trait of `std::traits`; `LanguageItems::names` |
| 24 | `Nature` | `LanguageItem::NatureBound`, the intrinsic trait of `std::core`; `LanguageItems::names`, `Design::bound_gives_nature` |
| 25 | `changed` | `LanguageItem::ChangesChanged`; `LanguageItems::declaration`, `ReflectedExpression::resolution` |
| 26 | `prev` | `LanguageItem::ChangesPrevious`; `LanguageItems::declaration`, `ReflectedExpression::resolution` |
| 27 | `others` | `LanguageItem::SharedOthers`; `LanguageItems::declaration`, `ReflectedExpression::resolution` |
| 28 | `inflow` | `LanguageItem::ConservedInflow`; `LanguageItems::declaration`, `ReflectedExpression::resolution` |
| 29 | `at` | `BodyExpressionKind::Call` with `CallClass::Instance` of the `std` module `at`; `ReflectedInstance::module` |
| 30 | `cross` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `cross`; `ReflectedExpression::kind` |
| 31 | `settle` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `settle`; `ReflectedExpression::kind` |
| 32 | `ddt` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `ddt`; `ReflectedExpression::kind` |
| 33 | `delay` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `delay`; `ReflectedExpression::kind` |
| 34 | `ddx` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `ddx`; `ReflectedExpression::kind` |
| 35 | `limit` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `limit`; `ReflectedExpression::kind` |
| 36 | `noise` | `BodyExpressionKind::Call` with `CallClass::Instance` of the `std` module `noise`; `ReflectedInstance::module` |
| 37 | `ac_stim` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `ac_stim`; `ReflectedExpression::kind` |
| 38 | `bound_step` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `bound_step`; `ReflectedExpression::kind` |
| 39 | `now` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `now`; `ReflectedExpression::kind` |
| 40 | `freq` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `freq`; `ReflectedExpression::kind` |
| 41 | `temperature` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `temperature`; `ReflectedExpression::kind` |
| 42 | `simparam` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `simparam`; `ReflectedExpression::kind` |
| 43 | `analysis` | `BodyExpressionKind::Call` with `CallClass::Function` of the `std` function `analysis`; `ReflectedExpression::kind` |
| 44 | `#[derivative(f, …)]` | `AttributeNode`; `ReflectedAttribute`, `Reflect::attribute`, `ReflectedAttribute::paths` |
| 45 | `#[derive(Repr)]` | `AttributeNode`; `ReflectedAttribute`, `Reflect::attribute`, `ReflectedAttribute::paths` |
| 46 | `#[link(…)]` on an extern module | `AttributeNode`; `ReflectedAttribute`, `Reflect::attribute`, `ReflectedAttribute::named` |
| 47 | `gnd` | `PomResolution::Ground`; `PomResolution::GROUND_KEYWORD` |
| 48 | `"osdi"` | `ModuleData::abi`; `ReflectedModule::abi` |
| 49 | `"cosim"` | `ModuleData::abi`; `ReflectedModule::abi` |
| 50 | `sim` | `BodyExpressionKind::Call` of the `std` function `finish`; `ReflectedExpression::kind` |
| 51 | `checks` | `BodyExpressionKind::Call` of the `std` function `check`; `ReflectedExpression::kind` |
| 52 | bundle | `StructData::bundle`; `Struct::is_bundle`, `PortKind::Bundle` |
| 53 | template | `StructClass::Template`, `CallClass::Instance`; `ReflectedInstance::via_template`, `ReflectedInstance::via` |
| 54 | `Fn(P)` bound on modules | `GenericArgumentsNode::Parenthesized`; `ReflectedPath::segments` |
| 55 | operands and a result | `PortKind::ValueInput`, `ModuleData::result`; `ReflectedModule::result`, `ReflectedPort::kind` |
| 56 | `impl` on a nature or bundle | `ImplData`; `Impl`, `ReflectedNature::impls`, `Struct::impls` |
| 57 | `pub` on body items | `DeclarationData::public`; `Reflect::is_pub` |
| 58 | `where` over const generics | `FnData::where_`, `ModuleData::where_`; `ReflectedFunction::where_clause`, `ReflectedModule::where_clause` |
| 59 | `alias` | `AliasData`; `ReflectedAlias`, `ReflectedInstance::head`, `Design::alias_chain` |
| 60 | `convolve` | `BodyExpressionKind::Call` with `CallClass::Instance` of the `std` module `convolve`; `ReflectedInstance::module` |
| 61 | `Discrete` | `ImplData` of the `std` trait `Discrete`; `ReflectedNature::impls`, `ReflectedNature::value_type`, `NatureKind::Discrete` |
| 62 | `Potential` | `ImplData` of the `std` trait `Potential`; `ReflectedNature::impls`, `NatureKind::SignalFlow` |
| 63 | `Flow` | `ImplData` of the `std` trait `Flow`; `ReflectedNature::impls`, `NatureKind::Conservative` |
| 64 | `Continuous` | `ImplData` of the blanket impl of `std`; `ReflectedNature::kind` |
| 65 | `Conservative` | `ImplData` of the blanket impl of `std`; `ReflectedNature::kind` |

The specification's B.1.2 no longer lists the contextual keyword `resolve`, the literal `Unknown` and the method `level` (explicit-unknowns, D7). The literal `Unknown` and the `level` builtin are gone from the code (`Unknown` is an ordinary name that resolves to nothing, `level` a method no type has); the nature field `resolve` went with `resolved-nets` T16 (the trait `Resolve` replaces it). Row 14, the nature field `value`, is retired with every nature field (amendment A4): a nature has no body, and its capabilities are the impls of rows 61 to 65. `pom_docs::the_pom_docs_that_wait_for_the_code_stay_honest` lists each statement of these pages that waits for the code and fails when its form leaves the code.

## Rust items MSL keeps

| Construct | Source form | Storage node | Handle | Query |
| --- | --- | --- | --- | --- |
| file | one source text | `SourceFileData` and its root `NamespaceData` | `SourceFile`, `Namespace` | `design.files()` |
| `mod` | `mod a { .. }` or `mod a;` | `NamespaceData` with a `NamespaceOrigin` | `Namespace` | `design.namespaces()`, `Namespace::origin`, `source_file` |
| `use` | `use a::{b, c as d, e::*};` | `UseData` (the tree and its `Import` leaves) | `Use` | `Use::tree`, `Use::imports` |
| `const` | `const K: T = v;` | `ConstData` | `Const` | `Declaration::as_const` |
| `struct` | `struct S<..> { f: T }` | `StructData`, `FieldData` children | `Struct` | `design.structs()`, `Struct::fields`, `is_bundle` |
| `enum` | `enum E { A = 1, B(T), C { f: T } }` | `EnumData`, `DeclaredVariantData` children | `Enum` | `Declaration::as_enum`, `Enum::variants` |
| `trait` | `trait T: Super { fn f(self); }` | `TraitData` | `ReflectedTrait` | `Declaration::as_trait`, `ReflectedTrait::items` |
| generic parameter | `<T: Bound = D>`, `<const N: u32 = 4>` | `GenericParamData` | `ReflectedGenericParam` | `ReflectedFunction::generics`, `ReflectedModule::generics`, ... |
| body `let` | `let pat = expr;` in a module body | `LetData` with `BindingData` children | `Let`, `ReflectedBinding` | `ReflectedModule::lets`, `ReflectedModule::named(name)` |
| block `let` | `let pat: T = e else { .. };` | `BodyStatementKind::Let` with `BindingData` declarations | `ReflectedStatement`, `ReflectedBinding` | `ReflectedStatement::kind` |
| expression | every other expression | `BodyExpressionKind` | `ReflectedExpression` | `ReflectedExpression::kind`, `ReflectedExpression::text`, `ReflectedExpression::as_path`, `ReflectedExpression::target` |
| pattern | `(a, b)`, `S { x, .. }`, `a \| b` | `BodyPatternKind` | `ReflectedPattern` | `Let::pattern` |
| type | `[T; N]`, `(A, B)`, `flip T` | `BodyTypeKind` | `ReflectedType` | `ReflectedPort::value_type`, `ReflectedField::value_type` |
| path | `a::b<T>::c` | `PathNode` with `PathSegment`s | `ReflectedPath` | `ReflectedPath::segments`, `ReflectedPath::target` (the declaration it names) |
| doc comment | `/// text`, `//! text` | `PomDoc` in `PomMetadata` (`inner`, `file`) | `Reflect` | `Reflect::docs` |
| attribute | `#[a(b)]` | `AttributeNode` in `PomMetadata` | `ReflectedAttribute` | `Reflect::attributes`, `Reflect::attribute(name)` |
| malformed item or expression | any text the parser rejected | `DeclarationKind::Error`, `BodyExpressionKind::Error` | `Declaration`, `ReflectedExpression` | `Declaration::kind` |

## Worked examples

Each pair is the same source twice: first as MSL, then read back through the POM.

### A nature

A nature has no body: `nature N;` declares the carrier type, and its capabilities are impls of the traits of
`std::core` (`Discrete<V>`, `Potential<Q>`, `Flow<Q>`). The POM holds the declaration as a `DeclaredNatureData` and each
impl as an `ImplData` beside it, as written; its kind is the one its impls give.

```msl
pub nature Wire;
impl Potential<Voltage> for Wire { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
impl Flow<Current> for Wire { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
```

```rust
use piperine_language::pom::{Design, NatureKind, Reflect};

let src = r#"
pub nature Wire;
impl Potential<Voltage> for Wire { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
impl Flow<Current> for Wire { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
"#;
let design = Design::builder().source("top.msl", src).build();
let wire = design.nature("Wire").unwrap();
assert_eq!(wire.kind(), NatureKind::Conservative);          // Potential + Flow
assert!(wire.is_pub());
// The impls are written beside the nature, not inside it: the nature has no child.
assert!(wire.declaration().children().is_empty());
let capabilities: Vec<_> = wire.impls().iter().filter_map(|i| i.trait_path()).map(|p| p.text()).collect();
assert_eq!(capabilities, ["Potential<Voltage>", "Flow<Current>"]);
```

### A module head: ports and parameters

```msl
module Vco(in vctl: Electrical, out clk: Bit) {
    f0: f64 = 1M;
    kvco: f64 = 1M;
    signal phase: Electrical;
}
```

```rust
use piperine_language::pom::{Design, Direction, PortKind, Reflect};

let src = r#"
nature Electrical; impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; } impl Flow<Current> for Electrical { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
nature Bit; impl Discrete<bool> for Bit {}
module Vco(in vctl: Electrical, out clk: Bit) {
    f0: f64 = 1M;
    kvco: f64 = 1M;
    signal phase: Electrical;
}
"#;
let design = Design::builder().source("top.msl", src).build();
let vco = design.module("Vco").unwrap();
// The two ports are carriers; `f0` and `kvco` are params of the body.
assert_eq!(vco.ports().len(), 2);
assert_eq!(vco.port("vctl").unwrap().direction(), Some(Direction::In));
assert_eq!(vco.port("vctl").unwrap().kind(), PortKind::Carrier);
assert_eq!(vco.port("clk").unwrap().kind(), PortKind::Carrier);
assert_eq!(vco.param("f0").unwrap().default().unwrap().text(), "1M");
assert_eq!(vco.signal("phase").unwrap().nature(), design.nature("Electrical"));
```

### Parameters and signals inside the body

```msl
module Osc() {
    gain: f64 = 2.0 where gain > 0.0;
    signal s: Bit = false;
    signal bus: [Bit; 4];
}
```

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module Osc() {
    gain: f64 = 2.0 where gain > 0.0;
    signal s: Bit = false;
    signal bus: [Bit; 4];
}
"#;
let design = Design::builder().source("top.msl", src).build();
let osc = design.module("Osc").unwrap();
let gain = osc.param("gain").unwrap();
assert_eq!(gain.default().unwrap().text(), "2.0");
assert_eq!(gain.where_clause().unwrap().text(), "gain > 0.0");
assert_eq!(osc.signal("s").unwrap().initial_value().unwrap().text(), "false");
assert_eq!(osc.signal("bus").unwrap().value_type().text(), "[Bit; 4]");
// Both signals are in module `Osc`, nowhere else.
assert!(osc.signals().iter().all(|s| s.declared_in().unwrap() == osc.declaration()));
```

### A definition, a `let` and an instance

```msl
module Top(a: Bit, y: Bit) {
    signal n: Bit;
    n = !a after 1n;
    let inv = Inverter(n, y) { tpd: 2n };
}
```

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module Inverter(a: Bit, y: Bit) { tpd: f64 = 1n; }
module Top(a: Bit, y: Bit) {
    signal n: Bit;
    n = !a after 1n;
    let inv = Inverter(n, y) { tpd: 2n };
}
"#;
let design = Design::builder().source("top.msl", src).build();
let top = design.module("Top").unwrap();

// `n = ..` is a definition: place, value, delay.
let def = top.definitions()[0];
assert_eq!((def.place().text(), def.value().text(), def.after().unwrap().text()), ("n", "!a", "1n"));

// `let inv = ..` is a `let`, the name `inv` is a binding, and its value is an instance.
assert_eq!(top.lets().len(), 1);
let inv = top.named("inv").unwrap().instance().unwrap();
assert_eq!(inv.module(), design.module("Inverter"));
assert_eq!(inv.param_bindings()[0].name(), "tpd");
assert_eq!(inv.connection(design.module("Inverter").unwrap().port("a").unwrap()).unwrap().text(), "n");
```

### Generation is not unrolled

```msl
module Chain(a: Bit) {
    for k in 0..1000 { signal s: Bit; let u = Cell(s); }
}
```

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module Cell(p: Bit) {}
module Chain(a: Bit) {
    for k in 0..1000 { signal s: Bit; let u = Cell(s); }
}
"#;
let design = Design::builder().source("top.msl", src).build();
let chain = design.module("Chain").unwrap();
assert_eq!(chain.generations().len(), 1);
assert_eq!(chain.signals().len(), 1);          // one declaration, not a thousand
assert_eq!(chain.instances().len(), 1);        // one placement
let generation = chain.generations()[0];
assert_eq!(generation.iter().unwrap().text(), "0..1000");
assert_eq!(chain.signal("s").unwrap().generation(), Some(generation));
```

### Analog behavior

```msl
module Res(p: Electrical, n: Electrical) { r: f64 = 1k; }
analog for Res { i(p, n) +> v(p, n) / r; }
```

```rust
use piperine_language::pom::{BehaviorKind, Design, Reflect};

let src = r#"
nature Electrical; impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; } impl Flow<Current> for Electrical { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
module Res(p: Electrical, n: Electrical) { r: f64 = 1k; }
analog for Res { i(p, n) +> v(p, n) / r; }
"#;
let design = Design::builder().source("top.msl", src).build();
let resolution = design.module("Res").unwrap();
let block = &resolution.analog_blocks()[0];
assert_eq!(block.kind(), BehaviorKind::Analog);
assert_eq!(block.module(), Some(resolution));            // the block is linked to its module
let c = block.contributions()[0];
assert_eq!(c.left().text(), "i(p, n)");
assert_eq!(c.right().text(), "v(p, n) / r");
```

### Digital behavior

```msl
module Reg(in clk: Bit, in d: Bit, out q: Bit) {}
digital for Reg { on clk.rise() { q <- d after 1n; } }
```

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module Reg(in clk: Bit, in d: Bit, out q: Bit) {}
digital for Reg { on clk.rise() { q <- d after 1n; } }
"#;
let design = Design::builder().source("top.msl", src).build();
let reg = design.module("Reg").unwrap();
let reaction = reg.digital_blocks()[0].reactions()[0];
assert_eq!(reaction.event().text(), "clk.rise()");
let commit = reaction.commits()[0];
assert_eq!(commit.place().text(), "q");
assert_eq!(commit.value().text(), "d");
assert_eq!(commit.after().unwrap().text(), "1n");
// The reverse view: this commit is a writer of the port `q`.
assert_eq!(reg.port("q").unwrap().writers().len(), 1);
```

### A bundle

```msl
struct Stream { valid: Bit, in ready: Bit, data: [Bit; 8] }
```

```rust
use piperine_language::pom::{Design, Direction, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
struct Stream { valid: Bit, in ready: Bit, data: [Bit; 8] }
struct Plain { x: f64 }
"#;
let design = Design::builder().source("top.msl", src).build();
let stream = design.structs()[0];
assert!(stream.is_bundle());                       // it has carrier fields
assert_eq!(stream.fields()[1].direction(), Some(Direction::In));
assert!(!design.structs()[1].is_bundle());         // only values
```

### Modules and `use`

```msl
mod analog_lib {
    pub module Cell(p: Electrical) {}
}
use analog_lib::Cell;
```

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Electrical; impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; } impl Flow<Current> for Electrical { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
mod analog_lib {
    pub module Cell(p: Electrical) {}
}
"#;
let design = Design::builder().source("top.msl", src).build();
// The hierarchy is the one written: `Cell` is inside `analog_lib`.
let cell = design.module("Cell").unwrap();
assert_eq!(cell.qualified_name(), "analog_lib::Cell");
assert_eq!(cell.declared_in().unwrap().name(), Some("analog_lib"));
```

### Attributes and docs

```msl
/// A transistor model.
#[link("bsim4.osdi", model = "bsim4")]
extern "osdi" module Nmos(d: Electrical, g: Electrical, s: Electrical, b: Electrical) {}
```

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
/// A transistor model.
#[link("bsim4.osdi", model = "bsim4")]
extern "osdi" module Nmos() {}
"#;
let design = Design::builder().source("top.msl", src).build();
let nmos = design.module("Nmos").unwrap();
assert_eq!(nmos.docs()[0].text.trim(), "A transistor model.");
let link = nmos.attribute("link").unwrap();
assert_eq!(link.positional().len(), 1);
assert!(link.named("model").is_some());
assert_eq!(nmos.abi(), Some("osdi"));
```
