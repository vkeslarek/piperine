# Design Attributes Specification

**Approved**: not yet. Second draft, 2026-12-24, refined with the user's answers of the same day. The ten questions of the first draft are closed (table below). Five new ones are open; the criteria are written on the recommended option of each, and a criterion an answer changes names its question: (N2).

Plan only. No code is written from this file before the user approves it.

## Problem Statement

A plugin that turns a design into something else (a schematic, a KiCad project, generated code) needs facts the simulation does not: which symbol draws a module, which pin a port is, which footprint an instance uses. The schematic and KiCad tools live in plugins, outside the core, because of their licences. So the facts are declared by a plugin's package, written on items the package does not own (`std::spice::passive::Resistor`), and overridden by the design for one instance.

MSL has no place for them. Its attributes are seven names the compiler knows by spelling (Appendix A.1), each with a grammar and a place of its own; any other is `E0904`.

The user's direction (2026-12-24): an attribute is only a mark. It may stand anywhere, it is a value of an ordinary type, it is kept in the POM, and whoever wants it reads the POM. The compiler is one more reader: the seven built-in attributes become ordinary types of `std` with no rule of their own. "Language exceptions are bad."

## Goals

- [ ] A package declares an attribute as an ordinary type; a wrong value, a wrong place or an unknown name is an error of `piperine check`.
- [ ] An attribute may be written on every node that takes a doc comment today, and on a function parameter.
- [ ] A package marks an item of another package, `std` included, without editing it.
- [ ] A design overrides a mark for one instance or for the whole design, by one rule.
- [ ] A reader asks the POM for the value that holds on a declaration and where it came from; no reader repeats the rule.
- [ ] `derive`, `repr`, `derivative`, `link`, `doc`, `stage` and `on_demand` are types of `std`, found by the compiler as language items. The table of A.1 and its seven grammars are gone.
- [ ] No simulation result changes, and the generated device code is the same text before and after.

## Out of Scope

| Item | Reason |
| ---- | ------ |
| The symbol, pin and footprint attributes themselves | They belong to a plugin's package, never to `std` (user, 2026-12-12 and 2026-12-24) |
| A plugin that changes the POM or the behaviour of a design | The plugins feature: hooks at phases of the lifecycle, and a declared ability to modify (user, 2026-12-24). Here an attribute is written, checked and read |
| How a plugin is found, started and handed the POM | `cli-packages` CLP-09 and the plugins feature |
| A resolved copy of the attributes in the metadata of the elaborated design; a list in the Python host | Q8: the POM only |
| A value that depends on a param, a const generic or a loop index | An attribute is a constant of the source; a part that differs is an alias or an instance |
| Reading an attribute from MSL code | Attributes are for readers of the POM; a model that needs a value declares a param or a constant |
| A user trait that can be derived | No macro system (rule 7 of `CLAUDE.md`); `Derive` keeps the derivable set of H.8 |
| A `Type` value | It does not hold together: "Types and traits as arguments" below |

## Closed questions (user, 2026-12-24)

| Q | Answer | Where it is now |
| - | ------ | --------------- |
| Q1 | (b) a type becomes an attribute by a trait of `std::attributes`, and is written by its path | DAT-01, DAT-02. The form of the trait is asked again in N1, because Q6 changed the number of places from 4 to about 25 |
| Q2 | (b) an attribute nobody declared is an error | DAT-03: `E0161`, as any path that does not resolve |
| Q3 | (b) `use … as _` | DAT-04 |
| Q4 | (b) the crate nearest the design wins; a tie is an error, settled by one line in the design | DAT-05 |
| Q5 | (b) on the instance, and from outside by path | DAT-06; N4 asks how deep the path goes |
| Q6 | **anywhere**, and inspectable in the POM | DAT-02, DAT-07 |
| Q7 | `std` marks no physical part. Attributes are for plugins; a package marks items of other crates | Out of Scope, DAT-04 |
| Q8 | In the POM only. Who wins is a query of the POM that gives the value and its origin | DAT-08 |
| Q9 | A left-out field of `Option` type is `None`, everywhere | DAT-09, said of `Omittable` so that no rule names `Option` (§1.2.8) |
| Q10 | **changed to (b)**: the built-in attributes become ordinary types, with no rule of their own; the compiler reads the POM by language items | DAT-12, DAT-13, DAT-14 |
| `derive` | `#[Derive([Repr, PartialEq])]`, a struct that holds a list | DAT-12: the element is `Trait`, the length is inferred |
| plugins | A plugin that modifies is not this feature | Out of Scope |

Earlier decisions that still stand: an attribute is an ordinary type and writing it constructs a value, with no new keyword (2026-11-29); symbol and footprint are separate attributes, and an instance or the design overrides the footprint (2026-12-12).

## A full example

**New syntax** (does not pass today). The package of a schematic plugin, `kicad_parts`:

```rust
use std::attributes::Attribute;
use std::attributes::places::{Module, Port, Instance};

/// The schematic symbol of a module.
pub struct Symbol(pub str);
impl Attribute<Module> for Symbol {}

/// The footprint of a part: a module has a default one, an instance may have its own.
pub struct Footprint(pub str);
impl Attribute<Module> for Footprint {}
impl Attribute<Instance> for Footprint {}

/// The symbol pin a port connects to.
pub struct Pin(pub str);
impl Attribute<Port> for Pin {}

/// A free tag: it may stand anywhere.
pub struct Reviewed;
impl<P> Attribute<P> for Reviewed {}

// What it says about a module of `std`.
#[Symbol("Device:R")]
#[Footprint("Resistor_SMD:R_0603_1608Metric")]
use std::spice::passive::Resistor as _;
#[Pin("1")] use std::spice::passive::Resistor::p as _;
#[Pin("2")] use std::spice::passive::Resistor::n as _;
```

**New syntax**. A design that depends on it:

```rust
use std::spice::passive::Resistor;
use kicad_parts::{Footprint, Reviewed};

#[Derive([Repr, PartialEq])]
enum Mode { Idle, Run }

#[Reviewed]
module Top() {
    signal a: Electrical;
    let r1 = Resistor(a, gnd) { r: 1k };        // 0603, from the package
    #[Footprint("Resistor_SMD:R_1206_3216Metric")]
    let r2 = Resistor(a, gnd) { r: 10 };        // 1206, this instance alone
}
```

What is today's language (each checked with the trunk binary, `piperine 0.4.0`, as a plain value outside `#[…]`): the structs, the trait with a parameter, `impl Attribute<Module> for Symbol {}`, the generic `impl<P> Attribute<P> for Reviewed {}`, and a tuple struct over `[T; N]` whose `N` is inferred from the list. New are: an expression inside `#[…]`, the items of `std::attributes`, a trait's path as a value, `use … as _`, and a path that goes on to a port.

## The design in five rules

1. **An attribute is `#[expr]`.** The expression is a const expression (§3.9). Its type implements `std::attributes::Attribute<P>`, `P` the place it stands on. There is no other attribute grammar.
2. **A place is a type of `std::attributes::places`,** one for each kind of node that takes attributes. An attribute type says where it may stand by the `impl`s it writes; `impl<P> Attribute<P> for T {}` is "anywhere".
3. **`#[…] use path as _;` marks what the path names,** from any crate that can see it. The path may go on from an item to a named member of it.
4. **Who wins is one query of the POM.** For a declaration and an attribute type: the values written by the crate nearest the design. For an instance: its own, then its alias chain, then its module.
5. **The compiler is one more reader.** `Derive`, `Representation`, `Derivative`, `Link`, `Doc`, `Stage` and `OnDemand` are declared in `std` and found by language item, as `Repr` and the operator traits are today (`pom/language_items.rs`). `///` is another way to write `#[Doc("…")]`.

### Places

"Anywhere" is every node the grammar writes with `attrs` (A.4 rule 1), and the function parameter, which loses its restriction. About 25 places; the names follow the POM's kinds and are fixed in the design phase:

| With a name: reachable by a path, so markable from outside | Without a name: marked only where they are written |
| --- | --- |
| namespace, constant, function, struct, enum, trait, nature, module, alias | `use`, `impl` block |
| port, param, signal, a named `let` of a module body (an instance or a value) | a `let` of a block, a definition, a generation `for` or `if` |
| a named field, a variant, a function parameter, an item of a trait | a tuple field, a statement, a contribution, a commit, a match arm |
| | a reaction, an `analog for` and a `digital for` block |

A generic parameter, `self` and a field of a struct expression take no attribute, as today: the grammar has no `attrs` there (B.3.6), for a doc comment either.

### Types and traits as arguments

The user proposed `#[Derive([Repr, PartialEq])]` over a struct that holds a list. It holds, with two adjustments.

**The list.** The language has no slice (§1.2.5), so the field is `[Trait; N]` and the struct is `Derive<const N: usize>`. `N` is inferred from the list by today's rule (§1.4.4): `Derive([1u8, 2u8, 3u8])` over `[u8; N]` checks today. An empty list and a list held in a `const` check today as well.

**`Trait` as a value: it holds, and it is small.** One rule: a path that names a trait, where a value is read, is a value of the type `std::attributes::Trait`. Today that position is always an error (`E0161`, "names no value: it is a `trait` item"), so nothing is taken from the language. The type positions do not change: a trait where a type stands is still `E0189`.

| Question | Answer |
| --- | --- |
| What is the value | An elaboration value (P2.1), as a `str`, a template and an iterator are: it names one trait declaration. `Trait` is an `extern "intrinsic"` struct of `std`, as `Range` is |
| What may be done with it | What P2.7 gives every elaboration value: bind it, pass it, return it, store it in an array, a tuple, a struct or a `const`. `const COMMON: [Trait; 2] = [Repr, PartialEq];` then `#[Derive(COMMON)]` |
| Compare | No `==` in this feature: `Trait` implements no trait. The compiler compares declarations, and no MSL code needs to |
| At run time | It has no `Repr`, so it is never carried, committed or a param: `E0112`, the code every type without `Repr` has. No new code |
| A trait with arguments | The expression form the language has: `PartialEq::<u8>` (B.3.7 reading rule 2). A bare `PartialEq` means the trait with its defaults, as a derive means today (H.8 rule 2). No `<` ambiguity is added |
| A bound form, `Fn(A) -> B` | Not a path, so not an expression: a parse error. No derive needs it |
| Calling through it | Nothing is called through a `Trait`: it is not a trait object, and §3.7 keeps "there is no trait object" |

**`Type` as a value: it does not hold.** `#[Representation(u2)]` would need a type's path to be a value. Three places break:

1. A unit struct's path is already its value: `Reviewed` is a `Reviewed`, not a `Type`.
2. `[u8; 4]` is already an array of four values and `(u8, u8)` a tuple: with `u8` a `Type`, they would be `[Type; 4]` and `(Type, Type)`, never the array type and the tuple type.
3. `Logic<4>` is a comparison in an expression; a type with arguments needs `Logic::<4>`.

So a type could be written only as a bare path that names no unit struct, and each of the three is an exception. The smallest alternative is the way the language already passes a type: as a type argument. `pub struct Representation<T>;` with `const R: Representation<u2> = Representation::<u2>;` checks today. N2 asks between that and a plain number.

**Functions** need nothing new: a function item is already a value (§1.2.10). `Derivative([dx, dy])` over `pub struct Derivative<F, const N: usize>(pub [F; N]);` checks today.

### The built-in attributes as types

**New syntax.** What `std` declares (names and files are settled in the design phase):

```rust
pub trait Attribute<P> {}

extern "intrinsic" pub struct Trait;

pub struct Derive<const N: usize>(pub [Trait; N]);
impl<const N: usize> Attribute<places::Struct> for Derive<N> {}
impl<const N: usize> Attribute<places::Enum> for Derive<N> {}

pub struct Representation<T>;                          // N2
impl<T> Attribute<places::Enum> for Representation<T> {}

pub struct Derivative<F, const N: usize>(pub [F; N]);
impl<F, const N: usize> Attribute<places::Function> for Derivative<F, N> {}

pub struct Link { pub library: str, pub model: str? }
impl Attribute<places::Module> for Link {}

pub struct Doc(pub str);
impl<P> Attribute<P> for Doc {}

enum Stage { Const, Param, Analysis, Discrete, Solve, Continuous, Linearized }
struct OnDemand;
```

| Today | After | Uses in `.msl` files |
| --- | --- | --- |
| `#[derive(Repr, PartialEq)]` | `#[Derive([Repr, PartialEq])]` | 107 |
| `#[repr(u2)]` | `#[Representation::<u2>]` (N2) | 13 |
| `#[derivative(dx, dy)]` | `#[Derivative([dx, dy])]` | 0 |
| `#[link("bsim4.osdi", model = "bsim4")]` | `#[Link { library: "bsim4.osdi", model: "bsim4" }]` | 0 |
| `#[doc = "text"]`, `/// text` | `#[Doc("text")]`, `/// text` | 0, and about 43 000 `///` lines that do not change |
| `#[stage(discrete)]` | `#[Stage::Discrete]` | 50, all in `std` |
| `#[on_demand]` | `#[OnDemand]` | 2, both in `std` |

There is no eighth attribute: no `#[test]`, `#[cfg]` or `#[allow]` exists in the language, the source or the tests. They are `E0904` today and become `E0161`, as any name nobody declared.

What each row keeps is the rule of its own feature, under that feature's code, not an attribute rule: `Link` on a module that is not `extern` is `E0372`; a `Derivative` with the wrong functions is `E0124`; a tag that does not fit is `E0111`; a `Stage` on an item that is not `extern "intrinsic"` is `E0125`. `Stage` and `OnDemand` are declared without `pub` at the root of `std`, so "in `std` alone" is the visibility rule of §3.4.13 and no rule of the attribute.

### The bootstrap

The prelude uses `Derive`, `Stage` and `Doc` and also declares them. That needs no special order: the items of a namespace are visible in all of it, before their declaration too (§3.4.14), and a path inside `#[…]` is resolved in the same pass as every other path. `Derive` itself carries no `Derive`.

Two knots are real, and the design phase must prove both before any task is written:

- **The checker reads `Derive` before the design is elaborated.** It must know which impls a type has. The checker already evaluates const expressions for array lengths (§1.2.3), so the mechanism exists; what is new is an attribute whose value needs an impl that the same attribute gives. That is a constant that depends on itself: `E0188`, naming the chain.
- **The loader reads `OnDemand` before every file is read**, since the mark decides whether a file is read. It resolves the path in the root file of `std`, which is always read.

If either proof fails, the smallest fallback is to require that the argument of an attribute the compiler reads be written in place (a literal list, not a constant). That would be one exception, and it comes back to the user.

### What `///` becomes

`/// text` is `#[Doc("text")]` written another way, and each line is one `Doc`. `Doc` there is the language item of `std`, found by identity, so a model's own `struct Doc` in scope does not capture a doc comment. The POM keeps which of the two was written. `//!` stays the doc of the file: there is no inner attribute form. A doc comment on a function parameter becomes legal, since `Doc` goes anywhere (it is `E0900` today).

### The POM mirrors the source

- An attribute is stored on the node it was written on, as the expression the author wrote. Resolution adds the link from each path to its declaration; today the path of an attribute stays unresolved.
- A mark written on `use … as _` stays on that `use`. "The attributes of this item, with those written from outside" is a derived walk that stores nothing, as `alias_chain` is.
- The value of an attribute, and the answer to "which one holds", are queries. Nothing evaluated or chosen is written into the authored tree; the elaborator still never writes the POM.
- `///` and `#[Doc("…")]` are kept as written and printed back as written.

## Language exceptions, before and after

Before: 25 rules that hold for attributes alone.

| # | Before | Count |
| - | ------ | ----- |
| 1 | Seven names the compiler knows by spelling. They are neither keywords nor declarations, against A.1 rule 8 ("there is no third kind") | 7 |
| 2 | Six productions, one per attribute (`attr_derive` … `attr_stage`), and the bare form of `on_demand` | 7 |
| 3 | The argument grammar `attr_arg` (a literal, `name = literal`, a path), used nowhere else; the stage words, one of which is the keyword `const` | 2 |
| 4 | Place rules: a port takes `doc` and `stage` only; a parameter takes `stage` only and no doc comment; each of the seven names has its own "On" column, checked by a table in the compiler | 3 |
| 5 | `derive` is a third place where a trait is named (§3.7.10); `RecordValue` is never written in it (`E0904`); `repr` above 128 is `E0904`, not `E0111`; `#[doc]` is the one attribute with a second spelling; `stage` and `on_demand` are legal in `std` alone by a rule of their own; the path of an attribute is the one path the POM leaves unresolved | 6 |

After: 3.

| # | After | Why it stays |
| - | ----- | ------------ |
| 1 | `///` is a second spelling of `#[Doc("…")]` | Nobody writes 43 000 doc lines as attributes |
| 2 | On `use … as _` an attribute marks what the path names, not the `use` | It is the form the user chose for marking from outside (Q3) |
| 3 | The compiler reads `Derive`, `Representation`, `Derivative`, `Link`, `Stage` and `OnDemand` only on the item itself; one of them written from outside is `E0904` | Without it a design could change a derive or a model file of a crate it does not own. Changing behaviour from outside belongs to the plugins feature |

That a generic parameter, `self` and a struct-literal field take no attribute is counted in neither column: it is the grammar, and it holds for a doc comment too.

One rule is added to the value language and is not an exception: a path that names a trait, read as a value, is a `Trait`.

## Migration, with counts

Counted on this branch, 2026-12-24, with `grep -E '#\[(derive|repr|derivative|link|doc|stage|on_demand)\b'`.

| What | Occurrences | Files |
| ---- | ----------- | ----- |
| `std/*.msl` | 64 (12 `derive`, 50 `stage`, 2 `on_demand`) | 12 |
| Other `.msl` (parity targets, examples, fixtures) | 108 (95 `derive`, 13 `repr`) | 56 |
| MSL inside Rust tests and fixtures | about 426 lines | 97 |
| Compiler sources and comments that name a form | about 147 lines | 50 |
| `docs/spec` | 193 (100 `stage`, 44 `derive`, 13 `repr`, 12 `link`, 10 `derivative`, 9 `doc`, 5 `on_demand`) | 11 |
| The Book, `docs/book/content.html` | 61 (38 `derive`, 23 `repr`) | 1 |
| `tests/book` | 29 | 14 |
| `docs/pom` | 22 | 3 |

About 1 050 places in all. Of the 6 843 `.msl` files of the repository, 68 change. Doc comments do not change.

The old forms are refused, not kept beside the new ones (N3). `#[derive(Repr)]` is then the expression `derive(Repr)`, a call of a function nobody declared: `E0161`, with a help line that shows the new form. A task confirms, before the cut, that the frozen corpora (`tests/fixtures*`, the twin goldens) hold none of the seven forms outside the sources counted above.

The Book changes, so the feature ends with the Book and Spec artifacts republished and the user's Book review before the merge.

## Open questions

Answer as "N1b, N2a, …". **Today** marks an example that passes `piperine check` with the trunk binary (`piperine 0.4.0`); **New syntax** marks one that does not.

### N1. With "anywhere", how does a type say where it may stand?

You chose a trait for each place when there were four places. Now there are about 25.

(a) One trait per place. A free tag that goes anywhere writes 25 impls, and a new place breaks it. **Today** (three of the 25):

```rust
pub trait ModuleAttribute {}
pub trait PortAttribute {}
pub trait InstanceAttribute {}
pub struct Footprint(pub str);
impl ModuleAttribute for Footprint {}
impl InstanceAttribute for Footprint {}
module Top() {}
```

(b) One trait with the place as its argument. One impl for each place, or one generic impl for all. **Today** (the place types and the trait would live in `std::attributes`):

```rust
pub struct Module; pub struct Instance;
pub trait Attribute<P> {}

pub struct Footprint(pub str);
impl Attribute<Module> for Footprint {}
impl Attribute<Instance> for Footprint {}

pub struct Reviewed;
impl<P> Attribute<P> for Reviewed {}       // anywhere

module Top() {}
```

(c) One trait and no place at all. The language checks the name and the value; the plugin says when the place is wrong. **Today**:

```rust
pub trait Attribute {}
pub struct Pin(pub str);
impl Attribute for Pin {}
module Top() {}
```

**Recommendation: (b).** It is still "the place asks for a capability" (§3.7.13), with one trait in place of 25, and `#[Pin("1")]` on a module is an error at `check`, before any plugin runs. Under (c) `Derive` on a module would have to be refused by the compiler one case at a time.

### N2. `repr`: how is the tag's size written?

A type cannot be a value (see "Types and traits as arguments").

(a) As a type argument. **Today**, as a value; inside `#[…]` it is new:

```rust
pub struct Representation<T>;
const R: Representation<u2> = Representation::<u2>;
module Top() {}
```

written `#[Representation::<u2>] enum Mode { Idle, Run }`.

(b) As a number of levels, which is all the rule of §2 reads. **New syntax**:

```rust
#[Representation(2)]
enum Mode { Idle, Run }
```

(c) A `Type` value, written `#[Representation(u2)]`, with the three exceptions listed above.

**Recommendation: (a).** It keeps `u2`, which reads as the type of the tag, and adds nothing to the language. Its cost is the `::<`. (b) is shorter and equally free of exceptions; take it if the `::<` bothers you. About 100 uses change either way (13 in `.msl`, 23 in the Book, about 62 in tests).

### N3. The old lower-case forms

**New syntax** (what a user sees after the change):

```text
E0161: `derive` names nothing
  help: attributes are values now: write `#[Derive([Repr, PartialEq])]`
```

(a) Refused at once, with that help line for each of the seven old forms. Every source in the repository is migrated in this feature.
(b) Both forms are accepted for a while. The seven exceptions stay in the compiler until a later feature removes them.
(c) Refused, with the plain `E0161` and no help.

**Recommendation: (a).** The help is seven rows of text in the diagnostics, as `emit!(` has today (A.1 rule 4), and no rule of the language. (b) keeps what you asked to remove.

### N4. How deep does a path from outside go?

**Today** (the design; the marking line is new):

```rust
module Filter(a: Electrical) { let r1 = std::spice::passive::Resistor(a, gnd) { r: 1k }; }
module Top() { signal a: Electrical; let f1 = Filter(a); let f2 = Filter(a); }
```

(a) To a member of the item named. `Filter::r1` marks `r1` in every `Filter`. To change `r1` of `f1` alone, the design writes an alias or a second module.

(b) Through an instance into the module it places. **New syntax**:

```rust
#[Footprint("Resistor_SMD:R_1206_3216Metric")]
use crate::Top::f1::r1 as _;                 // r1 of f1 alone
```

**Recommendation: (b).** A board often needs one part changed in one place, and the path is the one a host already prints (`Top.f1.r1`). The rule that goes with it: the longer path wins over the shorter, and between equal paths the nearer crate. Cost: about three tasks, and the query takes a chain of instances where (a) takes one declaration. An element of a generated array cannot be picked out (`f[2]::r1`), since a value cannot depend on a loop index.

### N5. The same attribute twice on one item?

**New syntax**:

```rust
#[Footprint("Resistor_SMD:R_0603_1608Metric")]
#[Footprint("Resistor_SMD:R_0805_2012Metric")]
let r1 = Resistor(a, gnd) { r: 1k };
```

(a) Allowed. The query gives both, in order, and the reader decides: the compiler joins `Doc` lines, unions `Derive` lists (two `#[derive]` on one type check today) and refuses two `Link`s (`E0372`, as today). A plugin that wants one footprint reports the second.
(b) An error for every attribute but `Doc`.

**Recommendation: (a).** Three doc lines are three `Doc`s, so (b) needs an exception on its first day. "The nearest crate wins" then means: all the values that crate wrote.

## Assumptions

Defaults the author picked. Correct any of them.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| What stands inside `#[…]` | any const expression (§3.9): a constructor, a constant's name, a call of a function | one rule; the constructor is the common case | n |
| `use path as _;` with no attribute | legal, and does nothing | no rule is needed to refuse it; the language has no lints (A.1) | n |
| An attribute on an ordinary `use` | marks the `use` itself (place `Use`), as a doc comment on it does today | "anywhere" | n |
| An alias | is its own place; `Alias::p as _` names a port as seen through the alias | one part number may need other pins than its module (§8.6.2) | n |
| Order for an instance | its own value, then the alias at its head and that alias's chain, then the module; on each of them the nearer crate (Q4) | the order in which params are bound (§8.6.6) | n |
| `pub` | a private item cannot be marked from outside (`E0161`); the named members of a visible item can, `pub` or not | `pub` in a body is what a parent instance may use (§8.2); the host sees every member (§21 rule 5) | n |
| A tie between crates | reported only for an item the design places or names | as two glob imports collide only on use (§3.4.9) | n |
| `Stage` and `OnDemand` | declared without `pub` at the root of `std` | "in `std` alone" by visibility, with no rule of its own | n |
| `Derive`, `Representation`, `Derivative`, `Link`, `Doc`, `Trait`, `Attribute` | re-exported by the prelude; the place types are not | a design writes the first five often; a place type is written by a plugin's package | n |
| A doc comment on a function parameter | legal | `Doc` goes anywhere | n |
| Q9 | a left-out field whose type implements `Omittable` is `Omittable::omitted()` | the rule a left-out parameter has (§3.2.2); no rule names `Option` | n |
| Codes | `E0904` for a wrong place, `E0161` for a name, the usual code for a value, `E0188` for a value that depends on itself; one new code, `E0911` (free today), for a tie | fewest new codes | n |

---

## User Stories

### P1: An attribute is a value of an ordinary type (MVP)

**User Story**: As the author of a package, I want to declare an attribute as a type and write it wherever I need it so that a plugin gets checked data.

**Why P1**: nothing else exists without it.

**Acceptance Criteria**:

1. The system SHALL declare in `std::attributes` the trait `Attribute<P>` with no items, and one place type for each kind of node of "Places", implementable by any crate for its own types (DAT-01; N1)
2. WHEN `#[expr]` stands on a node of "Places" and `expr` is a const expression whose type implements `Attribute<P>` for the place of that node THEN `piperine check` SHALL accept it (DAT-02)
3. IF the type does not implement `Attribute<P>` for the place THEN the system SHALL report `E0904` naming the type, the place and the missing impl (DAT-03)
4. IF a path inside `#[…]` does not resolve THEN the system SHALL report `E0161` at the path (DAT-03; Q2)
5. IF the expression has a wrong argument, leaves one out or is not a const expression THEN the system SHALL report the code the same expression gives in a `const` item (DAT-03)
6. IF the value of an attribute depends on a fact that the attribute itself decides THEN the system SHALL report `E0188` naming the chain (DAT-03)
7. WHEN one item carries several attributes of one type THEN the system SHALL keep all of them in the order written (DAT-02; N5)
8. The system SHALL generate the same device source for a design with attributes and for the same design without them (DAT-10)

**Independent Test**: the package of "A full example", without its `use … as _` lines, checks; each refusal is one short source with its code; one source carries `Reviewed` on every place of the table.

---

### P1: A trait's path is a value (MVP)

**User Story**: As the author of `std`, I want to hold a list of traits in a struct so that `Derive` is an ordinary type.

**Why P1**: Q10 and the user's form of `derive` rest on it.

**Acceptance Criteria**:

1. WHEN a path that names a trait stands where a value is read THEN its type SHALL be `std::attributes::Trait` and its value SHALL name that trait's declaration (DAT-12)
2. The system SHALL let a `Trait` be bound, passed, returned and stored in an array, a tuple, a struct and a `const`, as any elaboration value (DAT-12)
3. IF a `Trait` stands where a value with `Repr` is required THEN the system SHALL report `E0112` (DAT-12)
4. IF a trait is named where a type stands THEN the system SHALL report `E0189`, as today (DAT-12)
5. WHEN `Derive([A, B])` is written over `pub struct Derive<const N: usize>(pub [Trait; N]);` THEN the system SHALL infer `N` from the list (DAT-12)

**Independent Test**: `const COMMON: [Trait; 2] = [Repr, PartialEq];` checks; a `Trait` as a param is `E0112`.

---

### P1: The built-in attributes are types of `std` (MVP)

**User Story**: As the user, I want `derive`, `repr`, `derivative`, `link`, `doc`, `stage` and `on_demand` to follow the rule every attribute follows so that the language has no table of exceptions.

**Why P1**: Q10.

**Acceptance Criteria**:

1. The system SHALL declare `Derive`, `Representation`, `Derivative`, `Link`, `Doc`, `Stage` and `OnDemand` in `std` as ordinary structs and enums, each with the `impl`s of `Attribute<P>` for its places (DAT-13)
2. The system SHALL find each of them once, by its path in `std`, as a language item, and SHALL compare declarations, never names (DAT-13)
3. WHEN a model declares its own `Derive` and writes `#[Derive(…)]` with it in scope THEN the system SHALL treat it as the model's type and SHALL derive nothing (DAT-13)
4. The system SHALL give each migrated form the meaning its old form had: the impls of §2 and H.8, the tag of §2 rule 5, the derivatives of §3 rule 11, the artifact of §8.5.9, the stage of §3 rule 10, the on-demand namespace of §3.6.2 (DAT-13)
5. IF `Link` stands on a module that is not `extern`, `Derivative` on a function that is not `extern "C"`, or `Stage` on an item that is not `extern "intrinsic"` THEN the system SHALL report the code of that feature (`E0372`, `E0124`, `E0125`) (DAT-13)
6. IF `Derive`, `Representation`, `Derivative`, `Link`, `Stage` or `OnDemand` is written on a `use … as _` THEN the system SHALL report `E0904`, saying that the compiler reads it on the item alone (DAT-13)
7. WHEN `/// text` is read THEN the system SHALL treat it as `#[Doc("text")]` with `Doc` the language item, whatever `Doc` is in scope, and the POM SHALL keep the form written (DAT-14)
8. The system SHALL remove the table of A.1, the productions `attr_derive` to `attr_stage` and `attr_arg`, and the catalogue of `types/attributes.rs` (DAT-13)
9. IF one of the seven old forms is written THEN the system SHALL report `E0161` with a help line that shows the new form (DAT-15; N3)
10. The system SHALL migrate every `.msl` file, every MSL text in a test, the specification, the Book and `docs/pom` to the new forms, and no test SHALL lose an assertion (DAT-15)

**Independent Test**: the full gate passes with no numeric result moved; a `grep` for the seven old forms finds them only in the tests of criterion 9.

---

### P1: Mark an item of another package (MVP)

**User Story**: As the author of a schematic plugin, I want to give a symbol, pins and a footprint to the modules of `std` so that a design that depends on my package is ready to draw.

**Why P1**: Q3 and Q7.

**Acceptance Criteria**:

1. WHEN `#[A] use path as _;` is read THEN the system SHALL treat `A` as written on the item `path` names, SHALL check it against the place of that item, and SHALL bring no name into scope (DAT-04)
2. WHEN the path goes on past an item THEN the system SHALL resolve each further segment to a named member of what precedes it: a port, a param, a signal or a named `let` of a module or alias; a field of a struct; a variant of an enum; an item of a trait; a parameter of a function (DAT-04)
3. WHEN a segment names an instance and another follows THEN the system SHALL resolve the next one in the module that instance places (DAT-04; N4)
4. WHEN a crate of the design's package graph marks an item THEN the mark SHALL hold in the whole design, whether or not another file names that crate (DAT-04)
5. IF the path names nothing, or an item the crate cannot see, THEN the system SHALL report `E0161` at the segment that fails (DAT-04)
6. WHEN several crates give one item values of one attribute type THEN the values of the crate that depends, directly or not, on all the others SHALL hold (DAT-05; Q4)
7. IF there is no such crate and the design places or names the item THEN the system SHALL report `E0911`, naming the crates and showing the line that settles it (DAT-05; Q4)

**Independent Test**: three packages on disk (a design, two libraries that both describe `Resistor`): `E0911`; one line in the design settles it.

---

### P1: Override for one instance (MVP)

**User Story**: As a designer, I want another footprint for one resistor so that a power resistor is not drawn as a 0603.

**Why P1**: Q5.

**Acceptance Criteria**:

1. WHEN a `let` that places a module carries an attribute THEN that value SHALL hold for the instance it names, and the module's other instances SHALL keep theirs (DAT-06)
2. WHEN an instance has no value of its own THEN the value of the alias at its head SHALL hold, then of the alias's chain from the nearest to the farthest, then of the module (DAT-06)
3. WHEN the `let` stands in a generation `for` THEN the value SHALL hold for every element (DAT-06)
4. WHEN a mark is written on `Module::instance` THEN it SHALL hold for that instance in every placement of `Module` (DAT-06; Q5)
5. WHEN marks are written on paths of different lengths that reach one instance THEN the longest path SHALL hold, and between equal paths the rule of DAT-05 (DAT-06; N4)

**Independent Test**: a design with a plain, an aliased, an overridden and a generated resistor, and two filters of which one has its `r1` changed; the query gives the expected footprint for each.

---

### P1: Read the attributes in the POM (MVP)

**User Story**: As the author of a plugin, I want to receive the POM and find in it every attribute, and the one that holds, so that I need not know the rules of the language.

**Why P1**: Q6 and Q8. Without a reader the attributes do nothing.

**Acceptance Criteria**:

1. WHEN a reader calls `Reflect::attributes` on any node of "Places" THEN the POM SHALL return the attributes written on it and no other, in order, each as the authored expression with every path resolved (DAT-07)
2. The system SHALL rebuild from the POM a syntax tree equal to the parser's for every new form, `///` and `#[Doc("…")]` kept apart (DAT-07)
3. WHEN a reader asks for the marks written from outside on a declaration THEN the system SHALL return each with the `use` and the crate that wrote it, by a derived walk that stores nothing in the authored tree (DAT-08)
4. WHEN a reader asks which values of an attribute type hold on a declaration, or on an instance reached by a chain of placements, THEN the system SHALL return the values of DAT-05 and DAT-06 and their origin: the placement, an alias, the module, or the `use` and crate that wrote them (DAT-08; Q8)
5. WHEN a reader asks for the value of an attribute THEN the system SHALL return the evaluated constant, with the full path of its type and its crate (DAT-08)
6. WHEN an attribute is absent THEN the query SHALL return none, and SHALL NOT invent a default (DAT-08)
7. The system SHALL give, for each instance of the elaborated design, the POM declaration of the `let` that placed it, so that a reader joins the two (DAT-08)
8. The system SHALL NOT write a value, a winner or a mark from outside into the authored tree, and the elaborator SHALL NOT write the POM (DAT-07)

**Independent Test**: a Rust test over the full example prints, from the POM alone:

```text
Top.r1  kicad_parts::Footprint("Resistor_SMD:R_0603_1608Metric")   from kicad_parts, on std::spice::passive::Resistor
Top.r2  kicad_parts::Footprint("Resistor_SMD:R_1206_3216Metric")   from the placement
```

---

### P2: Leave out an optional field

**User Story**: As the author of a library, I want to add an optional field to my attribute without breaking the designs that write it.

**Why P2**: decided as a general rule (Q9); `Link { library: "x.so" }` uses it.

**Acceptance Criteria**:

1. WHEN a struct expression, of a struct or of a variant, leaves out a named field whose type implements `Omittable` THEN the field SHALL be `Omittable::omitted()`, in an attribute and in every other place; for `T?` that is `None` (DAT-09)
2. IF it leaves out a field of any other type THEN the system SHALL report `E0186`, as today (DAT-09)

**Independent Test**: `Layout { package: "R_0603" }` and `Layout { package: "R_0603", rotation: None }` are one value.

---

### P2: Documents and tools agree

**User Story**: As a reader of the specification, I want one account of attributes.

**Why P2**: rule 1 of `CLAUDE.md`; it follows the behaviour.

**Acceptance Criteria**:

1. The system SHALL amend `docs/spec`: A.1 (the table goes; attribute names are declarations), A.4, A.6 (`E0904`, `E0911`), B.3.2, B.3.5, B.3.6, B.3.7 (`attr`, `use_tree`), §1.3.3, §1.5 (a trait's path as a value), §2, §3 rules 10 and 11, §3.4.12, §3.6.2, §3.7 (the head and §3.7.10), §8.1, §8.2, §8.5, §8.6.2, §21, §22 (a section for `std::attributes`), H.8 and G.61 (DAT-11)
2. The system SHALL describe the new forms and the queries in `docs/pom`, and attributes in one section of the Book, each listing held by a test (DAT-11)
3. WHEN `piperine fmt` formats a file with the new forms THEN the result SHALL parse to the same tree (DAT-11)
4. The system SHALL republish the Book and Spec artifacts, and the user SHALL review the Book before the merge (DAT-11)

**Independent Test**: the spec corpus, the POM's listings and the target `book`.

---

## Edge Cases

- WHEN a model declares a function named `derive` THEN `#[derive(Repr)]` SHALL be a call of it, judged as any attribute, and SHALL NOT get the help of N3 (DAT-15)
- WHEN `#[Derive([])]` is written THEN `N` SHALL be 0 and nothing SHALL be derived (DAT-12)
- WHEN `#[Derive([RecordValue])]` or any trait outside the derivable set of H.8 is written THEN the system SHALL report the code a non-derivable trait has, by the rule of H.8 and no rule of its own (DAT-13)
- WHEN an instance is placed through a template value or a template param THEN it SHALL take the values of the module it places, since no alias stands at its head (DAT-06)
- WHEN a generation arm is pruned THEN the join of DAT-08 criterion 7 SHALL list no instance of it (DAT-08)
- WHEN a package marks an item of `std::spice` THEN the system SHALL read that file of `std` in every design that depends on the package (§3.6.2); the design phase measures the cost for a package that covers all of `std::spice` (DAT-04)
- IF a crate marks an item of a crate it does not depend on THEN the system SHALL report `E0161` (§3.6.12) (DAT-04)
- IF a path reaches a node without a name (a statement, a reaction, a tuple field) THEN the system SHALL report `E0161`: such a node is marked only where it is written (DAT-04)
- IF an attribute stands on a generic parameter, on `self` or on a field of a struct expression THEN the system SHALL report the code of today (B.3.6) (DAT-03)

Implicit requirements: input validation is DAT-03; duplicates and ordering are DAT-05 and DAT-06; observability is the origin of DAT-08. Remaining dimensions N/A for this scope: nothing here runs, waits, stores or reaches a network.

## Requirement Traceability

| Requirement ID | Story | Questions | Status |
| -------------- | ----- | --------- | ------ |
| DAT-01 | An attribute is a value: the trait and the places | Q1, Q6, N1 | Pending |
| DAT-02 | An attribute is a value: `#[expr]` anywhere | Q6, N5 | Pending |
| DAT-03 | An attribute is a value: refusals | Q2 | Pending |
| DAT-04 | Mark an item of another package | Q3, Q7, N4 | Pending |
| DAT-05 | Mark: which crate holds | Q4 | Pending |
| DAT-06 | Override for one instance | Q5, N4 | Pending |
| DAT-07 | Read: the POM as written | Q6, Q8 | Pending |
| DAT-08 | Read: the queries | Q8 | Pending |
| DAT-09 | Leave out a field | Q9 | Pending |
| DAT-10 | No effect on the simulation | none | Pending |
| DAT-11 | Documents | all | Pending |
| DAT-12 | A trait's path is a value | Q10, `derive` | Pending |
| DAT-13 | The built-in attributes are types of `std` | Q10, N2 | Pending |
| DAT-14 | `///` is `Doc` | Q10 | Pending |
| DAT-15 | Migration and the old forms | Q10, N3 | Pending |

**Coverage:** 15 total, 0 mapped to tasks (no plan before the approval).

## Estimate of the tasks

An estimate for the user to weigh the feature, not a plan. About 59 tasks, 62 with N4 (b).

| Phase | Tasks | What |
| ----- | ----- | ---- |
| 0. Proofs of the design | 2 | the checker reads `Derive` by evaluation, with the `E0188` cycle; the loader reads `OnDemand` |
| 1. An attribute is an expression | 9 | grammar and parser; the POM node and its rebuild; printer and formatter; `Attribute<P>` and the places; the place check; the `Trait` value (2); `Omittable` fields; attributes on parameters |
| 2. The built-in attributes | 10 | `Derive` (2), `Representation`, `Derivative`, `Link`, `Doc` and `///` (2), `Stage`, `OnDemand`, the catalogue removed and the help lines |
| 3. Migration | 13 | `std` (64 uses); other `.msl` (108); MSL in Rust tests (426 lines, 3 tasks); re-pinned diagnostics; the specification (193, 3 tasks); the Book and its tests (90, 2 tasks); `docs/pom`; guards, `GAPS.md`, `CLAUDE.md` |
| 4. Marking from outside | 5 (+3 with N4 b) | `use … as _`; paths to members (2); marks of the whole package graph; refusals |
| 5. The queries | 7 | written attributes; marks from outside; who wins, with origin (2); the instance order; the value; the join with the elaborated design |
| 6. Documents | 6 | new spec sections (2); `docs/pom`; the Book section and its tests (2); `fmt` |
| 7. Verification | 7 | one independent verifier per phase 1 to 6, and the full gate once |

Phases 1 and 2 are delicate core work (the checker and the loader). Phase 3 is mechanical and wide. The Book review gate applies.

## What a schematic plugin needs, and where it is

| Need (`kicad-plugin/idea.md`) | Requirement |
| ----------------------------- | ----------- |
| Symbol and footprint as separate attributes, declared by its own package | DAT-01, DAT-02 |
| A symbol for a `std` module it does not own | DAT-04 |
| Pins of the symbol; `Sim.Pins`, `Sim.Params` | DAT-02 on ports and params, DAT-04 |
| A default footprint, overridden per design or per instance | DAT-05, DAT-06 |
| Sheets that mirror the POM | DAT-07, and the join of DAT-08 |
| The POM handed to the plugin | the plugins feature |

## Sources

- `.specs/features/design-attributes/idea.md`, `.specs/features/kicad-plugin/idea.md`, `~/Git/piperine-decisoes.md` (2026-12-24 19:41 and 19:45) - the user's decisions
- `docs/spec` A.1, A.4, B.3, §1.2, §1.3, §1.4, §1.5, §2, §3 rules 10 and 11, §3.2.2, §3.4, §3.6, §3.7, §3.9, §8.2, §8.5, §8.6, §21, H.8; `docs/pom` - the rules of today
- `crates/piperine-language/src/pom/language_items.rs`, `types/attributes.rs`, `pom/standard_library.rs` - how the compiler knows a `std` item and an attribute today
- `cli-packages` CLP-09 on `origin/feature/cli-packages` - how a tool is started

## Success Criteria

- [ ] The full example checks, and a Rust test reads from the POM the two lines of "Read the attributes in the POM".
- [ ] A package outside the repository gives symbols to `std::spice` with no change to `std`.
- [ ] `grep` finds no table of attribute names in the compiler and none of the seven old forms in a source.
- [ ] The full gate passes with no numeric result moved, and the generated device source of every test design is the same text as before.
