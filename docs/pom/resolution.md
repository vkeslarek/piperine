# Name resolution

Name resolution runs inside `build()`, after lowering, in a fixed sequence of stages. It reads
the immutable arenas, computes answers, and writes them only into the *slots* the nodes
already have (a `PomResolution`, a `CallClass`, a `StructClass`, a `PortKind`, the bundle flag of a
struct) and into the diagnostics list. It never adds, removes or moves a node, so the structure
you read (see [the rule](index.md#the-one-rule)) is the structure that was written.

A name that cannot be resolved is a hole in the navigation, not a failure: the slot stays
`Unresolved`, one `E0161` is reported at the path, and everything else still resolves.

## The stages

| Stage | What it does | Writes |
| --- | --- | --- |
| 0. Load | finds and reads the files of the source tree (`mod b;` follows Rust's layout) | files, `E0161` for a missing, ambiguous or cyclic `mod` file |
| 1. Lower | builds the declaration tree and the body arenas from the syntax tree, with every slot unset | all nodes |
| 2. Scopes | per-namespace type and value tables, per-module member tables | `E0330`, `E0162` |
| 3. Imports | `use` items, `self`/`super`/`crate`, visibility, `std::prelude` | import resolution |
| 4. Behaviors | binds each `analog`/`digital` block to its module | `BehaviorData::module`, `ModuleData::behaviors`, `E0401`, `E0402`, `E0403` |
| 5. Names | every path with its lexical scope stack; then the chains of the aliases | `PathSegment::resolution`, `E0161`, `E0380`, `E0381`, `E0382` |
| 6. Classification | calls, struct expressions, ports, bundles, probe calls | `CallClass`, `StructClass`, `PortKind`, `StructData::bundle` |
| 7. Members | `e.name` and `e.m()` through declared types | `BodyExpressionKind::Field::resolution`, `BodyExpressionKind::MethodCall::resolution`, `E0343` |
| 8. Shape | the structural checks that read declarations only: `extern` modules and their ABI strings, function bodies, the capability impls of a nature, bundle fields | `E0370`, `E0371`, `E0125`, `E0201`, `E0260`, `E0261`, `E0262`, `E0264`, `E0321` |

Diagnostics are sorted by file, then span start, then code after the last stage, so their order
does not depend on the stage that found them. The reverse tables (`references`, `writers`,
`instantiated_by`, the [`PomIndex`](model.md#pomindex)) are no stage: they are built the first time a design is asked.

## Scope order

A single-segment name is looked up in this order; the first hit wins.

1. **The lexical scope stack**, innermost first: block `let`s and block items, a binder's pattern
   (closure parameters, `match` arms, `for`), function parameters, the generics of every enclosing
   declaration, `Self`, and the members of the enclosing module (its ports, params, signals
   and body `let` names). An item nested in a block does not see the locals and generics around
   it, only the items of the blocks it sits in. A `use` in a block is one of those items: its
   names are visible in the whole block (also before the `use`), not outside it, and a path that
   does not resolve is one `E0161`, as at the top level.
2. **The items and imports of the enclosing namespace**: its own declarations, its `use` leaves
   and its glob imports.
3. **The dependency names of the crate** that holds the path (`std` among them): the name resolves to the root namespace of that crate, so `util::cells::Cell` reads a module of the dependency `util`. In an ordinary path an item or an import of step 2 wins over a dependency of the same name, when it is in the type namespace (a `mod`, `struct`, `enum`, `nature`, `module` or `trait`, or an import of one): the first segment of a longer path is looked up there only, so a `fn` or `const` of that name hides nothing; the first segment of a `use` path that names both is `E0163`. `crate` is the root namespace of the crate that holds the path.
4. **The prelude**: the `pub` items of the namespace `prelude` of the standard library (`std::prelude`) are visible in every file; a dependency name hides a prelude item.
5. **The prelude families and `gnd`** (below): a name of a family of numbers (`u8`, `i32`, `f64`, `usize`, `isize`)
   resolves to `PomResolution::PreludeFamily`, and the keyword `gnd` to `PomResolution::Ground`.

A multi-segment path resolves one segment at a time: the first as above (or `crate`, `self`,
`super`), each next one inside what the previous named (a namespace's items, a module's
members, an enum's variants, the associated items of a type). Each segment keeps its own
`res`; the path's resolution is its last segment's.

Names live in two tables per namespace, **types** and **values**. A path in a type position
prefers the type table, a path in an expression prefers the values; a module is in both, so a
module can be named as a type (`p: Cell`) and called (`Cell(..)`).

**Visibility.** An item without `pub` is visible inside its own namespace and the namespaces
below it. A path that reaches a private item of another namespace still resolves (navigation
works) and reports `E0161` with the label "private item". A module's members are reached by
member access with `E0343` instead (see [Members](#members)).

**Behavior blocks.** The generic names a block lists stand for the module's generics of the same name,
never the one at the same position; when they differ from the module's the block gets `E0403` and a
name the module has no generic of stays `Unresolved`. A block binds to a module of any namespace of
its file (`a::M`, `super::a::M`). A `signal` statement inside a block is only ever misplaced: its
declaration stays in the tree, its name is in no scope, and no module lists it.

**Identifier patterns.** A plain identifier pattern (no `mut`, `ref` or `@`) whose name resolves to a
const, a unit variant, a unit struct or a variant of `std` but `Some` is a path to it: `BodyPatternKind::Identifier::res`
holds the target, `ReflectedBinding::is_binding()` is `false`, the name enters no scope, and the pattern is
listed in the target's `references()`. Every other identifier pattern is a binding. The `Binding`
declaration and the pattern node stay, and the pattern is still `BodyPatternKind::Identifier`.

**Repeated names.** A lookup of a name declared twice returns the first declaration. Both stay
in the tree; a repeated member name of a module is reported as `E0330`. A namespace has one type
table and one value table; a hardware module and a unit struct are in both. A name declared twice in
one table, an explicit `use` that collides with an item or another explicit `use`, and a name used
while two glob imports provide it for different declarations are `E0162` (§3.4.7 to §3.4.9); two
functions of one name stay the parser's `E0143`. An item or an explicit `use` shadows a glob.

```msl
nature Bit; impl Discrete<bool> for Bit {}
const K: f64 = 1.0;
module Top(a: Bit) {
    signal K: Bit;          // a signal of the body shadows the namespace item
    signal s: Bit;
    s = a;                  // `a`: a port of the enclosing module
}
```

```rust
use piperine_language::pom::{Design, ReflectedReference, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
const K: f64 = 1.0;
module Top(a: Bit) {
    signal K: Bit;
    signal s: Bit;
    s = a;
}
"#;
let design = Design::builder().source("top.msl", src).build();
assert!(design.diagnostics().is_empty());
let top = design.module("Top").unwrap();
// `a` resolved to the port of the enclosing module.
assert_eq!(top.port("a").unwrap().references().len(), 1);
// The namespace-level `K` is not referenced: the signal `K` shadows it in `Top`.
let k = design.root().children().into_iter().find_map(|d| d.as_const()).unwrap();
assert!(k.declaration().references().is_empty());
```

### Crates and the standard library

A crate names another by the dependency name its graph gives it; `std` is a dependency of every
crate, and its `prelude` namespace is visible everywhere. Only `pub` items cross a crate.

```rust
use piperine_language::pom::{CrateGraph, Design, Reflect};

let mut graph = CrateGraph::new();
let app = graph.add_crate("app", "app/lib.msl").unwrap();
let util = graph.add_crate("util", "util/lib.msl").unwrap();
graph.add_dependency(app, "util", util).unwrap();
let design = Design::builder()
    .std_source("lib.msl", "pub mod core { pub extern \"intrinsic\" struct bool; pub extern \"intrinsic\" trait Nature {} pub trait Discrete<V>: Nature {} }\npub mod prelude { pub nature Bit; impl crate::core::Discrete<crate::core::bool> for Bit {} }")
    .source("app/lib.msl", "module Top(p: Bit) { let c = util::Cell(p); }")
    .source("util/lib.msl", "pub module Cell(p: Bit) {}")
    .crates(graph)
    .build();
assert!(design.diagnostics().is_empty());
// `util` is a dependency name, `Bit` comes from `std::prelude`; the instance is linked across crates.
let top = design.module("Top").unwrap();
let cell = design.module("Cell").unwrap();
assert_eq!(top.instance("c").unwrap().module(), Some(cell));
assert_eq!(cell.owning_crate().name(), "util");
assert_eq!(top.port("p").unwrap().nature(), design.nature("Bit"));
```

## Primitives and language items

Every name a model writes resolves to a declaration of a crate, `std` included, or to the keyword `gnd` (NAME-01). No
table of names stands beside `std`: the primitive types, the bounds and the carrier methods are declarations of
`std::core`, and the compiler recognises each by the identity of its declaration, the language item
`LanguageItem::PATHS` links to its path (`Design::language_items()`), never by its spelling or the length of the path
written: `potential(n)`, `std::core::solve::potential(n)` and a re-export are one call, `bool` and `std::core::bool` one
type.

| What | Names | Declarations |
| --- | --- | --- |
| the primitive structs | `bool`, `str`, `Event`, `UInt`, `Int`, `Float` | `core::bool`, `core::str`, `core::Event`, `core::UInt`, `core::Int`, `core::Float` |
| the bounds | `Nature`, `Fn` | `core::Nature`, `core::Fn` |
| the carrier methods | `changed`, `prev`, `others`, `inflow` | `core::Changes::changed`, `core::Changes::prev`, `core::Shared::others`, `core::Conserved::inflow` |
| the prelude families | `u1`..`u128`, `i1`..`i128`, `f16`, `f32`, `f64`, `f128`, `usize`, `isize` | `core::UInt`, `core::Int`, `core::Float`, with the width the name gives |
| the keyword | `gnd` | none: `PomResolution::Ground` |

A primitive name resolves to `PomResolution::Declaration` of its struct, and a family name, after every scope and the
prelude found nothing, to `PomResolution::PreludeFamily { declaration, width }`: `u8` is the declaration of `UInt` with
the width 8 (exception 7); `LanguageItems::primitive` reads either as a `PrimitiveType`. A design whose `std` does not
declare a family leaves its names `Unresolved` (`E0161`). The methods `changed`, `prev`, `others` and `inflow` of a carrier
resolve to the functions of the blanket `impl`s of the carrier traits, which the checker's one method lookup confirms or overrules (§3.7.8). The constants of §1 (`PI`,
`EULER_NUMBER`, `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `inf` and the others) are items of `std::constants`, found
through the prelude like any library item. Standard-library modules such as `idt`, `transition` and `above` are declared in
the standard library (Part VII of the specification), and a design that does not load them leaves them `Unresolved`. The
library traits (`Repr`, the traits of H.8 and H.10, `Resolve`) are declared in `std::traits`, the core functions of §14
(`potential`, `flow`, `ddx`, `ac_stim`, `bound_step`, `temperature`, `simparam`, `analysis`, `settle`, `is_static`,
`now`, `freq`, `gmin`, `source_scale`, and the ones over a carrier `ddt`, `delay`, `convolve`, `last_accepted`, `limit` and
`cross`), the core modules (`noise` and `at`, each an `extern "intrinsic" module`) and the enum `Analysis` in `std::core`; each resolves through the prelude to its declaration.
The variants of `Analysis` are written with their enum (`Analysis::Dc`), so a bare `Dc` names nothing, and `Static` is
`is_static()`. `Option` and its variants `Some` and `None` are declared in `std::option`, and the prelude re-exports the
enum and its variants, so `Some(x)` and `None` resolve to the variants' declarations. A method on a value needs its
receiver's type and stays `Deferred(ReceiverTypeUnknown)`, and so does an associated item of a primitive (`u8::MAX`). An
associated name written through a generic (`A::WIDTH`) resolves through its bounds: an item of a trait it is bounded by
(`Repr::WIDTH` of `std::traits` for `A: Repr`), `E0161` when no bound has it and none leaves it to the checker, and
`Deferred(BuiltinTraitMember)` (silently) through a library trait whose items the core gives each type (`Default`,
`PartialOrd`, ..), `Nature` or `Fn`. `Mode::WIDTH` on a struct or an enum reads the item of `Repr` the same way. A namespace
item named like a core function or module of `std::core` shadows it like any imported item; `gnd` is a keyword, so no item
takes the name.

```rust
use piperine_language::pom::{Design, LanguageItem, NumberFamily, PomResolution, PrimitiveType};

assert_eq!(NumberFamily::of_name("u8"), Some((NumberFamily::Unsigned, 8)));
assert_eq!(NumberFamily::of_name("usize"), Some((NumberFamily::Unsigned, 64)));
assert!(NumberFamily::of_name("u0").is_none() && NumberFamily::of_name("nothing").is_none());

// A path to a family name resolves to the declaration of the family in `std::core`, with its width.
let design = Design::builder().source("top.msl", "const K: u12 = 1;").build();
let items = design.language_items();
let unsigned = items.declaration(LanguageItem::UnsignedFamily).unwrap();
match &design.type_node(piperine_language::pom::BodyTypeId(0)).kind {
    piperine_language::pom::BodyTypeKind::Path(p) => {
        let resolution = design.path_node(*p).segments[0].resolution;
        assert_eq!(resolution, PomResolution::PreludeFamily { declaration: unsigned, width: 12 });
        assert_eq!(items.primitive(resolution), Some(PrimitiveType::Number { family: NumberFamily::Unsigned, width: Some(12) }));
    }
    other => panic!("{other:?}"),
}
// `changed` is the function of the carrier trait `Changes` of `std::core`, known by its language item.
let changed = items.declaration(LanguageItem::ChangesChanged).unwrap();
assert_eq!(items.item(changed), Some(LanguageItem::ChangesChanged));
assert_eq!(design.declaration_data(changed).name.as_ref().map(|name| name.text.as_str()), Some("changed"));
```

## Classification

Some shapes are decided by what a name resolves to, not by syntax ([Appendix B.3.3](../spec/appendix_b_grammar.md)). The POM
writes the decision into the node's slot, so the call, the struct expression or the port keeps
its authored shape.

| Shape | Slot | Value | When |
| --- | --- | --- | --- |
| `path(..)` | `BodyExpressionKind::Call::class` | `CallClass::Instance { module, via }` | the callee names a module, or a value that names one (`via` is that template, param, binding or function) |
| | | `CallClass::Function` | otherwise; a probe is a call of `potential`, `flow` or a function that forwards to one, and `Design::call_is_probe` answers it from the callee's path |
| `Path { .. }` | `BodyExpressionKind::Struct::class` | `StructClass::Template(decl)` | the path names a module |
| | | `StructClass::BundleLiteral` | the path names a bundle |
| | | `StructClass::StructLiteral` | otherwise |
| `name: T` in a port list | `PortData::kind` | `PortKind::Carrier` | `T` resolves to a nature, or to a generic whose bound resolves to the core `Nature` (or an array / `flip` of one) |
| | | `PortKind::Bundle` | `T` resolves to a bundle struct |
| | | `PortKind::ValueInput` | `T` is a value type |
| | | `PortKind::Unknown` | `T` does not resolve, or is a generic with a bound that does not resolve |
| `struct S { .. }` | `StructData::bundle` | `Some(true)` | a field is a carrier, an array of carriers or a bundle |
| | | `Some(false)` | no field is: a plain value struct |

A call whose head is a module only by the type of the expression (a name a tuple pattern or a generic function's result binds,
a method's result, `Some(t).unwrap()`) is a `CallClass::Function` in the POM: no declaration says it places. The checker
places it (§8.4.1) and keeps it beside the POM, so a tool that reads the POM alone does not list it among the instances. So
is a block applied to such a value (`one { r: 1k }`): the POM leaves it `StructClass::Unclassified` with its params unlinked.

`StructData::bundle` is `None` only on a design that has not been resolved; after `build()`
every struct carries `Some(_)`. A named argument of an instance (`n: b`) links to the port it
names (`BodyArgument::resolution`), and a name in a param block links to the param (`BodyFieldInitializer::resolution`).

```rust
use piperine_language::pom::{CallClass, Design, BodyExpressionKind, Reflect};

let src = r#"
module Cell(p: Electrical) {}
fn half(x: f64) -> f64 { x / 2.0 }
module Top(a: Electrical) {
    let c = Cell(a);
    let h = half(1.0);
    let p = v(a);
}
"#;
let design = Design::builder().source("top.msl", src).build();
let top = design.module("Top").unwrap();
let class = |name: &str| match top.named(name).unwrap().value().unwrap().kind() {
    BodyExpressionKind::Call { class, .. } => *class,
    other => panic!("{other:?}"),
};
assert!(matches!(class("c"), CallClass::Instance { module: Some(_), .. }));
assert_eq!(class("h"), CallClass::Function);
assert_eq!(class("p"), CallClass::Function);
let probe = top.named("p").unwrap().value().unwrap();
assert!(design.call_is_probe(probe.id()));
```

## Members

`Self::NAME` inside a trait resolves through the supertraits, as the name after a generic's bounds does:
first the trait's own items, then each supertrait in the order written. A user supertrait gives its
item, `Repr` gives its own (`Self::WIDTH` is `Repr::WIDTH` of `std::traits`), any other library supertrait gives
`Deferred(BuiltinTraitMember)`, and a name found nowhere is `E0161` at the path. Resolution writes the
slot only.

`e.name` and `e.m()` are linked when the declarations alone decide the type of `e`:

| Receiver | `e.name` resolves to | `e.m()` resolves to |
| --- | --- | --- |
| an instance of a known module | the module's item of that name: a port, param, signal or `let` | |
| a value of a declared struct or bundle type (a port, signal or `let` with that annotated type) | the field | |
| a carrier of a nature | | in order: the methods of the carrier traits of `std::core` (`changed`, `prev`, `others`, `inflow`), the `impl` blocks of the nature (or bundle), then the `impl` blocks of the nature's value type, then a blanket `impl<T: Repr> Tr for T` (or `impl<T> Tr for T`) of a trait that has the method and is in scope at the call |
| `self` in an `impl` | | a value of the impl's self type, then as above |
| anything else | `Deferred` | `Deferred` |

* The blanket step, for a `Repr` bound or none, links `d.known()` to `Known::known`; an impl with any other bound is not searched.
  Only a trait in scope at the call links: declared in, imported into (by name or glob) or reached through the prelude from the
  namespace that holds the call, as in Rust; a trait of another namespace that is not imported never links. Two traits in scope
  with the method: the first in declaration order links, with no diagnostic (G.67).
  The call is listed in that method's `references()`. A value receiver stays `Deferred(ReceiverTypeUnknown)`:
  the POM does no trait solving, so a type checker links it.
* A member item that is not `pub` still resolves, and `E0343` is reported at the member name. A
  member that the instance's module does not have stays `Unresolved` and is also `E0343` (§8.4.8). A non-`pub` node that is the operand of a probe or a contribution is `E0244` instead (§6 rule 7).
* A field a declared struct does not have stays `Unresolved` with no diagnostic: the POM has no
  code for it (only the eight binding codes), and a type checker reports it.
* A method a known receiver does not have stays `Unresolved`, with no diagnostic.
* A receiver whose type needs inference is `PomResolution::Deferred(DeferReason::ReceiverTypeUnknown)`
  with no diagnostic: a type checker fills it later.

```rust
use piperine_language::pom::{DeferReason, Design, BodyExpressionKind, Reflect, PomResolution};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
impl Bit { pub fn rise(self) -> bool { true } }
struct Bus { valid: Bit }
module Cell(q: Bit) { pub signal res: Bit; }
module Top(clk: Bit, bus: Bus) {
    let c = Cell(clk);
    signal r: Bit;
    r = c.res;
    let x = clk.rise();
    let y = bus.valid;
    let z = unknown().field;
}
"#;
let design = Design::builder().source("top.msl", src).build();
let top = design.module("Top").unwrap();
let member = |name: &str| match top.named(name).unwrap().value().unwrap().kind() {
    BodyExpressionKind::Field { resolution, .. } | BodyExpressionKind::MethodCall { resolution, .. } => *resolution,
    other => panic!("{other:?}"),
};
let cell = design.module("Cell").unwrap();
// `impls()[0]` is `impl Discrete<bool>`, which declares nothing; `rise` is the item of `impl Bit`.
assert_eq!(member("x"), PomResolution::Declaration(design.nature("Bit").unwrap().impls()[1].items()[0].id()));
assert_eq!(member("y"), PomResolution::Declaration(design.structs()[0].fields()[0].declaration().id()));
assert_eq!(member("z"), PomResolution::Deferred(DeferReason::ReceiverTypeUnknown));
// `c.res` is a reference to the `pub signal res` of `Cell`.
assert_eq!(cell.signal("res").unwrap().references().len(), 1);
```

## Behavior blocks

A behavior block is bound to the module its target path names, by the module's file: the block and
its module share one file. The link is `Behavior::module()` (and the reverse, `ReflectedModule::behaviors()`).
A block that cannot be bound stays in the tree with `module() == None`; the names inside it
are then resolved without the module's members, and a name that finds nothing there is not reported again.

| Code | When |
| --- | --- |
| `E0401` | the target names no module, names something that is not a module, or names a module declared in another file |
| `E0402` | the target is an `extern` module (it takes no behavior block); the block is still bound |
| `E0403` | the generic names of `analog<N, M>` are not those of the module |

## Diagnostics

Every diagnostic the POM reports, with the span it points at. Parse diagnostics (codes of the
parser, such as `E0900`) are copied into `Design::diagnostics()` first, with their file.

| Code | Stage | Defined in | Meaning | Span |
| --- | --- | --- | --- | --- |
| `E0125` | 8 | `§3` | an `extern` function with a body, or a function that is neither `extern` nor a trait item without one; an `extern "intrinsic"` function in a crate other than `std` (the help reads `only the standard library declares intrinsic functions`). `ReflectedFunction::is_intrinsic` is true exactly for the ABI `intrinsic`; an `extern "intrinsic" fn` of `std` is reported nothing and a call to it is an ordinary `CallClass::Function`. A struct takes the ABI `"intrinsic"` alone, in `std` alone, with no field (`Struct::is_intrinsic`) | the item's name |
| `E0140` | 6 | `§3.2` | a named argument of a call or an instance that names no parameter written `Option<..>`, or one an earlier argument bound (§3.2.9); its slot stays `Unresolved` | the name |
| `E0161` | 0, 3, 5 | `§3.4` | a name that resolves to nothing, a private item reached through a path, including a private item or a private namespace of another crate; a first segment that names a crate of the design that is no dependency of the containing crate (the help reads `name it under [dependencies] in Piperine.toml`); `super` at a crate root; an unreadable root file or crate root; a `mod b;` with no file, with two candidate files, or in a cycle | the path (or the `mod` item) |
| `E0162` | 2, 3, 5 | `§3.4` | a name declared twice in one table of a namespace or of a block (§3.4.10); an explicit `use` colliding with an item or another explicit `use`; a name used while two globs provide it for different declarations (the slot stays `Unresolved`, no `E0161`) | the later name, or the use |
| `E0163` | 3, 5 | `§3.5` | the first segment of a `use` path (also in a block) names both a dependency of the crate and an item or an import of the enclosing namespace (a type-namespace one: a `fn` or `const` of that name is no clash); the path stays `Unresolved`, no `E0161`; the name the `use` binds is an errored binding, so a later read of it reports nothing more; the help names `package = ".."` in the manifest and `crate::<name>` | the `use` path |
| `E0171` | 0 | `§3.6` | the file stem of a single root file is a keyword or `std`, so it cannot name the root crate; the crate is named with a `_` appended | the start of the root file |
| `E0186` | 6 | `§1.3` | a field that a struct literal or a struct pattern names and the struct or variant does not have | the name |
| `E0201` | 8 | `§4` | a nature that implements both `Discrete<V>` and `Potential<Q>`, neither, one of them twice, or `Flow<Q>` without `Potential`; its `kind()` is `Invalid` | the nature's name |
| `E0211` | 7 | `§5.1` | a carrier method (one of B.1, or a function of the element nature's `impl`) called on an array of carriers; the method stays `Unresolved` and `arr[i].m()` resolves | the method name |
| `E0244` | 7 | `§6` | a node of an instance that is not `pub`, named as the operand of a probe or a contribution (`v(c.x)`, `i(c.x) +> ..`): the module cannot reach it (§6 rule 7); the member is still resolved | the member name |
| `E0260` | 8 | `§7` | a `struct` that is a bundle (it has a carrier field, directly or through a bundle field) and has a field of a value type (§7 rule 1); the message names that field and a carrier field | the value field's name |
| `E0261` | 8 | `§7` | a field of a bundle whose nature is one-driver (a discrete nature with no `impl Resolve`) and has no `in` or `out`, or whose nature is any other (a resolved nature, `Electrical`, a signal-flow nature) and has a direction (§7 rule 2); a field of a generic nature is not judged; a field with an initial value (`= value`) that is no `in` or `out` carrier field of a bundle: a field of a value `struct`, a nested bundle field, a field with no direction (§7 rule 10) | the field's name |
| `E0262` | 8 | `§7` | `flip` on a type that is no bundle (§7 rule 6); `out` on a bundle port (§7 rule 6); `in` or `out` on a field whose type is a bundle (§7 rule 5); a generic or unresolved type is not judged | the field, the port or the `flip` type |
| `E0263` | 6 | `§7` | a bundle literal that names a field the bundle lacks, or names one twice | the name (the second, when repeated) |
| `E0264` | 8 | `§7` | a bundle at a declaration that makes it a value: a type argument of a nature (`Bit<Stream>`), a function result (§7 rule 9), or a bundle signal or port with an initial value (§7 rule 10); the operand and literal positions are the checker's | the type or the initial value |
| `E0320` | 6 | `§8.1` | a param block or a template field list that names no param of the module, or names one twice | the name (the second, when repeated) |
| `E0321` | 8 | `§8.1` | a param of bundle type: a bundle is no param value, it is passed by a port (§7 rule 9) | the param |
| `E0330` | 2 | `§8.2` | a name defined more than once in a module (the second is reported, with a label on the first) | the repeated name |
| `E0343` | 7 | `§8.2` | a member of an instance that is missing or not `pub`, named from outside its module (§8.4.8) | the member name |
| `E0370` | 8 | `§8.5` | an `extern` module with a body item that is not a param, with a result type, or with a value input | the item, the result type or the port |
| `E0371` | 8 | `§8.5` | an `extern` module whose ABI string is not `"osdi"` or `"cosim"` (`"intrinsic"` in `std` aside) | the ABI string |
| `E0380` | 5 | `§8.6` | the target of an `alias` resolves to something that is no module and no alias: a function, a type, a nature, a built-in name (a target that resolves to nothing is `E0161`) | the target path |
| `E0381` | 5 | `§8.6` | an `alias` whose chain of targets comes back to an alias it passed, itself included; the message names the chain, and `Design::alias_module` is `None` for each alias of it. Reported after the names, once per alias of the cycle | the alias's target path |
| `E0382` | 5 | `§8.6` | an `alias` named in a type position (a port, a param, a field or a result type); the module's name goes there, and the value `Alias` is a template | the type's path |
| `E0401` | 4 | `§10` | a behavior block with no usable module | the target path |
| `E0402` | 4 | `§10` | a behavior block for an `extern` module | the target path |
| `E0403` | 4 | `§10` | the generic names of a behavior block differ from its module's | the head of the block |

```msl
module M() { signal s: Bit; signal s: Bit; }     // E0330
analog for Nowhere { }                           // E0401
```

```rust
use piperine_language::pom::{Design, Reflect};

fn codes(src: &str) -> Vec<String> {
    let design = Design::builder().source("top.msl", src).build();
    design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect()
}

assert_eq!(codes("const K: f64 = missing;"), ["E0161"]);
assert_eq!(codes("mod a { fn hidden() {} }\nconst K: f64 = a::hidden;"), ["E0161"]);
assert_eq!(codes("nature Bit; impl Discrete<bool> for Bit {}\nmodule M() { signal s: Bit; signal s: Bit; }"), ["E0330"]);
assert_eq!(codes("fn gnd() {}"), ["E0903"]);
assert_eq!(codes("fn ddt() {}"), Vec::<String>::new());
assert_eq!(codes("analog for Nowhere {}"), ["E0401"]);
assert_eq!(codes("extern \"osdi\" module D() {}\nanalog for D {}"), ["E0402"]);
assert_eq!(codes("module M() {}\nanalog<N> for M {}"), ["E0403"]);

// A module and its block share a file; the diagnostic points at the target path.
let design = Design::builder().source("top.msl", "analog for Nowhere {}").build();
let span = design.diagnostics()[0].diagnostic.primary.0;
assert_eq!(&design.files()[0].text()[span.range()], "Nowhere");
```

### E0343 in practice

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module Cell(p: Bit) { signal hidden: Bit; pub signal shown: Bit; }
module Top(p: Bit) {
    let c = Cell(p);
    signal a: Bit;
    signal b: Bit;
    a = c.shown;
    b = c.hidden;
}
"#;
let design = Design::builder().source("top.msl", src).build();
let codes: Vec<_> = design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect();
assert_eq!(codes, ["E0343"]);
let span = design.diagnostics()[0].diagnostic.primary.0;
assert_eq!(&design.files()[0].text()[span.range()], "hidden");
// The member is still linked: the misuse is reported, the navigation works.
assert_eq!(design.module("Cell").unwrap().signal("hidden").unwrap().references().len(), 1);
```
