# The storage model

This page is the reference for what a `Design` stores: every id, node, payload and resolution
slot, with its fields. It is generated from the types of `crates/piperine-language/src/pom/` and
checked against them: every `pub struct`, `pub enum` and `pub trait` of that tree has a
``### `Name` `` heading here (or, for the handles, below in [Handles](#handles)).

Use it to understand what the data *is*. To read it, prefer the handles of
[Reflection](reflection.md): you will rarely touch a `*Data` or `*Node` value directly.

## How the storage is organised

```text
Design
 ├─ files:  Vec<SourceFileData>      text, retained syntax tree, root namespace
 ├─ declarations:  Vec<DeclarationData>            every item/port/param/signal/binding; the authored tree
 │            └─ kind: DeclarationKind      one variant per handle, with its payload (ModuleData, ..)
 ├─ expressions / statements / pats / types / paths      body nodes, addressed by BodyExpressionId, BodyStatementId, ..
 ├─ diagnostics: Vec<DesignDiagnostic>
 └─ index:  Index                    references / writers / instantiated_by
```

* **Arenas and ids.** Each arena is a `Vec`; a node is addressed by a `u32` newtype id. Nodes
  never move or disappear after the build, so an id is a stable identity: handle equality is
  "same design, same id".
* **Naming.** Storage types end in `Data` (a declaration payload) or `Node` (a body node);
  handles have the plain names (`Module` over `ModuleData`).
* **The authored tree.** `DeclarationData::parent` and `children` give the lexical tree exactly as
  written. Body nodes point to their children by id and to the declaration that owns them by
  `owner`.
* **Links are ids, never ownership.** `PomResolution::Declaration`, `BehaviorData::module`,
  `ModuleData::behaviors` and `CallClass::Instance` refer across the tree by `DeclarationId`.
* **Slots.** A resolution slot (`PomResolution`, `CallClass`, `StructClass`, `PortKind`,
  `StructData::bundle`, ..) starts in its first state at lowering and is written once by name
  resolution. Nothing else changes after lowering.
* **A `ReflectedInstance` is not stored.** It is a view over a `Call` expression classified as an
  instance, so classifying a call creates no node. Its name is the binding of the module-body
  `let` whose whole value is that call, when the pattern is one identifier.
* **Serialization.** Every storage type is `Serialize + Deserialize`. The retained syntax tree
  is not serialized: it is rebuilt from the file text on load. The derived `Deserialize` is unvalidated; `Design::from_json` is the entry point for text that did not come from `build`.

## Identifiers

Every arena index is a `u32` newtype. Ids are plain data: they are `Copy`, ordered, hashable, serializable, and meaningful only for the `Design` that issued them.

### `FileId`

*struct* in `src/pom/ids.rs`.

A source file of the design.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the file list. |

### `CrateId`

*struct* in `src/pom/ids.rs`.

A crate of a design, or of a crate graph.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the crate list. |

### `DeclarationId`

*struct* in `src/pom/ids.rs`.

A declaration of any kind.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the declaration arena. |

### `BodyExpressionId`

*struct* in `src/pom/ids.rs`.

An expression node.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the expression arena. |

### `BodyStatementId`

*struct* in `src/pom/ids.rs`.

A statement node.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the statement arena. |

### `PatternId`

*struct* in `src/pom/ids.rs`.

A pattern node.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the pattern arena. |

### `BodyTypeId`

*struct* in `src/pom/ids.rs`.

A type node.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the type arena. |

### `PathId`

*struct* in `src/pom/ids.rs`.

A path node.

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u32` | Index into the path arena. |

## The design and its builder

`Design` owns every arena; its fields are private and read through the methods of [Reflection](reflection.md). `DesignBuilder` collects sources and builds.

### `SourceFileData`

*struct* in `src/pom/design.rs`.

A source file as the design stores it: its text and the retained syntax tree. The tree is not part of the serialized form; it is rebuilt from the text (see `SourceFileRepr`).

Read through the handle `SourceFile` (see [Reflection](reflection.md#sourcefile)).

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `String` | As registered, or the file name on disk. |
| `path` | `Option<PathBuf>` | The path it was read from (virtual or on disk). |
| `crate_id` | `CrateId` | The crate the file belongs to. |
| `text` | `String` | The text, verbatim. |
| `ast` | `ast::File` | The retained syntax tree; not serialized, rebuilt from `text`. |
| `root` | `DeclarationId` | The file's `Namespace` declaration. |

### `SourceFileRepr`

*struct* in `src/pom/design.rs`.

The serialized shape of a `SourceFileData`: every field but the tree.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `String` | As in `SourceFileData`. |
| `path` | `Option<PathBuf>` | As in `SourceFileData`. |
| `crate_id` | `CrateId` | As in `SourceFileData`. |
| `text` | `String` | As in `SourceFileData`. |
| `root` | `DeclarationId` | As in `SourceFileData`. |

### `DesignDiagnostic`

*struct* in `src/pom/design.rs`.

A diagnostic and the file it was found in.

| Field | Type | Meaning |
| --- | --- | --- |
| `file` | `FileId` | The file the diagnostic was found in. |
| `diagnostic` | `Diagnostic` | The diagnostic: code, message, span, label. |

### `Design`

*struct* in `src/pom/design.rs`.

The owning, immutable object model of one set of sources. Build it with `Design::builder()` (or `Design::load` for a tree on disk); nothing mutates it afterwards. It is `Send + Sync`, `Clone`, comparable with `==` and serializable.

| Storage (private) | Type | Meaning |
| --- | --- | --- |
| `files` | `Vec<SourceFileData>` | Every file: the project's (the root, then files loaded by `mod name;`), then the standard library's. Read with `files()`. |
| `crates` | `Vec<CrateData>` | The crates in graph order, `std` last. Read with `crates()`, `root_crate()`, `std_crate()` and `Crate`. |
| `root_crate / std_crate` | `CrateId` | The crate the design was built from, and the standard library. |
| `declarations` | `Vec<DeclarationData>` | The declaration arena. Read with `declaration_data`, `declarations`, `Declaration`. |
| `expressions / statements / patterns / types / paths` | `Vec<..Node>` | The body arenas. Read with `expression_node`, `statement_node`, `pattern_node`, `type_node`, `path_node` or the handles `expression`, `statement`, `pattern`, `value_type`, `path`. |
| `diagnostics` | `Vec<DesignDiagnostic>` | Parse, loading and resolution diagnostics, in file then source order. Read with `diagnostics()`. |
| `index` | `PomIndex` | The reverse tables. |
| `names` | by-name tables | Sorted maps (name to declaration ids in source order; module and name to ports, params and signals) behind `Design::module`, `nature`, `struct_named`, `function` and `ReflectedModule::port`, `param`, `signal`. Built on first use from the finished arenas, never serialized, never part of equality, so a design read from JSON has them too. |
| `implementations` | `ImplementationIndex` | The `impl` blocks of each type, by the declaration their self type resolved to, in declaration order. Built by one pass over the declarations on first use after resolution, never serialized, never part of equality. Read with `Design::implementations()`. |
| `expression_parent / expression_statement` | `Vec<Option<BodyExpressionId>>`, `Vec<Option<BodyStatementId>>` | Side tables by `BodyExpressionId`, filled once after lowering from the one child enumeration: the expression that contains each one, and the statement that holds it directly. Read with `ReflectedExpression::parent` and `ReflectedExpression::statement`; `check()` verifies them against `ReflectedExpression::children`. |

### `DesignBuilder`

*struct* in `src/pom/design.rs`.

Collects virtual sources and the standard library's, then builds the [`Design`](#design). `build` never fails: a parse error keeps the recovered tree and is listed in `diagnostics()`.

| Storage (private) | Type | Meaning |
| --- | --- | --- |
| `std_sources` | `Vec<(String, String)>` | Virtual files of `std`, replacing the embedded ones; the first is its root. |
| `graph` | `CrateGraph` | The crates to build; empty means one root crate from `sources` or `root_file`. |
| `sources` | `Vec<(String, String)>` | Virtual files; the first is the root. |
| `root_file` | `Option<PathBuf>` | A root file on disk; replaces the virtual sources. |

## Source providers

Where the files of a source tree come from. `Design::builder()` uses `MemorySources`; `Design::load` uses `DiskSources`.

### `SourceProvider`

*trait* in `src/pom/source.rs`.

Where the files of a tree come from.

| Method | Meaning |
| --- | --- |
| `read(&self, path: &Path) -> Option<Vec<u8>>` | The bytes of the file at `path`; none when it cannot be read. |
| `canonical(&self, path: &Path) -> PathBuf` | The path in a form that is equal for two spellings of the same file; the cycle check of `mod` loading compares these. |

### `MemorySources`

*struct* in `src/pom/source.rs`.

Files held in memory, keyed by their normalized path (`.` removed, `..` folded).

| Storage (private) | Type | Meaning |
| --- | --- | --- |
| `files` | `BTreeMap<PathBuf, String>` | Text by normalized path. |

### `DiskSources`

*struct* in `src/pom/source.rs`.

The filesystem. `canonical` is `std::fs::canonicalize`, falling back to the path itself.

## Crates

A design is built over a crate graph: the root crate first, its dependencies in graph order and
`std` last. The storage keeps the crates as plain data beside the arenas, and every file knows
its crate; no declaration of one crate is a child of another's (the
[rule](index.md#the-one-rule)), so each crate keeps its authored tree.

```text
Design
 ├─ crates:      Vec<CrateData>      name, root file, root namespace, declared dependencies
 ├─ root_crate:  CrateId             the crate the design was built from
 ├─ std_crate:   CrateId             the standard library, last in `crates`
 └─ files:       Vec<SourceFileData> each with its `crate_name`; numbered crate by crate
```

`Design::check()` verifies the crate table: every link in range, each crate rooted at a file of
its own whose root namespace is the crate's root declaration, and no dependency cycle. Read it
through `Design::crates()`, `crate_named(name)` and the `Crate` handle; see [Reflection](reflection.md).

## The crate graph

A build over several crates takes a `CrateGraph`: plain data, built by the host (the package loader or a test), with no manifest and no file read. A rejected call leaves the graph unchanged.

### `CrateGraph`

*struct* in `src/pom/crates.rs`.

The crates of a build in insertion order; the first is the root crate.

| Method | Meaning |
| --- | --- |
| `new() -> CrateGraph` | An empty graph. |
| `add_crate(&mut self, name: &str, root: impl Into<PathBuf>) -> Result<CrateId, GraphError>` | Add a crate; `InvalidName` unless `CrateGraph::is_crate_name(name)`. |
| `add_dependency(&mut self, from: CrateId, name: &str, to: CrateId) -> Result<(), GraphError>` | Give `from` a dependency called `name` on `to`; `UnknownCrate`, `InvalidName`, `DuplicateDependency` or `Cycle`. |
| `crates(&self) -> &[CrateNode]` | The crates in insertion order. |

`CrateGraph::is_crate_name(name: &str) -> bool` is true for one identifier that is no keyword and not `std`.

### `CrateNode`

*struct* in `src/pom/crates.rs`.

One crate of a graph.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `String` | The crate's name. |
| `root` | `PathBuf` | The crate root file. |
| `dependencies` | `Vec<DependencyData>` | Its named dependencies, in the order added. |

### `DependencyData`

*struct* in `src/pom/crates.rs`.

An edge of the graph.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `String` | The name the depending crate gives it. |
| `crate_id` | `CrateId` | The crate it names. |

### `CrateData`

*struct* in `src/pom/crates.rs`.

A crate as the design stores it. Read through the handle `Crate` (see [Reflection](reflection.md#crate)).

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `String` | The crate's name. |
| `root_file` | `FileId` | The file the crate is read from. |
| `root` | `DeclarationId` | The root `Namespace` declaration: the root file's. |
| `dependencies` | `Vec<DependencyData>` | As declared; `std` is implicit and not listed. |

### `GraphError`

*enum* in `src/pom/crates.rs`.

Why a call on a `CrateGraph` was refused.

| Variant | Meaning |
| --- | --- |
| `InvalidName { name }` | Not an identifier, a keyword, or `std`. |
| `DuplicateDependency { crate_name, name }` | The crate already has a dependency of this name. |
| `UnknownCrate { id }` | The id does not belong to the graph. |
| `Cycle { names }` | The edge would close a cycle; `names` lists it, the first crate repeated last. |

## Declarations

Every item, field, port, parameter, signal and binding is a `DeclarationData` in the declaration arena; `kind` carries the kind-specific payload. `parent` and `children` form the authored tree, exactly as written.

### `Name`

*struct* in `src/pom/declaration.rs`.

An identifier as written, with its range.

| Field | Type | Meaning |
| --- | --- | --- |
| `text` | `String` | The identifier text, without any `r#` prefix. |
| `raw` | `bool` | Written `r#text` (one of the seven added keywords); `to_ast` restores the prefix. |
| `span` | `Span` | Byte range in the file text. |

### `DeclarationData`

*struct* in `src/pom/declaration.rs`.

One declaration. `children` is in source order and complete: every declaration lexically inside this one, at the first level.

Read through the handle `Declaration` (see [Reflection](reflection.md#decl)).

| Field | Type | Meaning |
| --- | --- | --- |
| `kind` | `DeclarationKind` | The kind and its payload. |
| `name` | `Option<Name>` | The declared name; none for an `impl`, a `use`, a behavior block, an error item and a file root. |
| `parent` | `Option<DeclarationId>` | The declaration that lexically contains this one; none for a file root. |
| `children` | `Vec<DeclarationId>` | The declarations lexically inside this one, in source order. |
| `file` | `FileId` | The file the declaration is written in. |
| `span` | `Span` | Byte range of the whole item, attributes and docs included. |
| `generics_span` | `Option<Span>` | The range of the `<..>` list when the declaration wrote one (even an empty one); its parameters are `GenericParam` children. |
| `public` | `bool` | Whether the item is written `pub`. |
| `meta` | `PomMetadata` | Doc comments and attributes. |

### `DeclarationKind`

*enum* in `src/pom/declaration.rs`.

What a declaration is, with its payload.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Namespace` | `(NamespaceData)` | A file root or a `mod`. |
| `Use` | `(UseData)` | A `use` item. |
| `Const` | `(ConstData)` | A `const` item. |
| `Fn` | `(FnData)` | A `fn` item. |
| `FnParam` | `(FnParamData)` | A function parameter. |
| `Struct` | `(StructData)` | A `struct`. |
| `Field` | `(FieldData)` | A field of a struct or variant. |
| `Enum` | `(EnumData)` | An `enum`. |
| `Variant` | `(DeclaredVariantData)` | A variant of an enum. |
| `Trait` | `(TraitData)` | A `trait`. |
| `Impl` | `(ImplData)` | An `impl` block. |
| `GenericParam` | `(GenericParamData)` | A generic parameter of any generic item. |
| `Nature` | `(DeclaredNatureData)` | A `nature`. |
| `Quantity` | `(QuantityData)` | A `potential` or `flow` field of a nature. |
| `Module` | `(ModuleData)` | A `module`. |
| `Port` | `(PortData)` | A port in a module head. |
| `Param` | `(ParamData)` | A parameter of a module body (`name: ty = default;`). |
| `Signal` | `(SignalData)` | A `signal` declaration. |
| `Let` | `(LetData)` | A module-body `let`. |
| `Binding` | `(BindingData)` | One identifier a pattern introduces. |
| `Definition` | `(DefinitionData)` | A `place = value;` definition. |
| `Generation` | `(GenerationData)` | A generation `for` or `if` over module or digital items. |
| `Behavior` | `(BehaviorData)` | An `analog` or `digital` block. |
| `Reaction` | `(ReactionData)` | An `on event { }` reaction. |
| `Alias` | `(AliasData)` | An `alias` item: a module with some of its params bound, under a name, as written (§8.6). |
| `Error` | — | The span of a malformed item. |

### `NamespaceOrigin`

*enum* in `src/pom/declaration.rs`.

Where a namespace comes from.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Root` | — | The top of a file. |
| `Inline` | — | `mod a { ... }` |
| `External` | `{ file: Option<FileId> }` | `mod a;`: `file` is the loaded file, none when no file was loaded, which is also a `mod` item of `std` no file read names (§3.6.2: such a file is not read, and its items are not in the design). |

### `NamespaceData`

*struct* in `src/pom/declaration.rs`.

Payload of a `Namespace` declaration (a file root or a `mod`).

Read through the handle `Namespace` (see [Reflection](reflection.md#namespace)).

| Field | Type | Meaning |
| --- | --- | --- |
| `origin` | `NamespaceOrigin` | Where the namespace comes from. |

### `UseData`

*struct* in `src/pom/declaration.rs`.

`use a::{b, c as d, e::*};`: the tree as written, and the same imports flattened to one entry per leaf.

Read through the handle `Use` (see [Reflection](reflection.md#use)).

| Field | Type | Meaning |
| --- | --- | --- |
| `tree` | `UseTreeNode` | The tree as written. |
| `imports` | `Vec<Import>` | The leaves, one per imported name, in order. |

### `UseTreeNode`

*struct* in `src/pom/declaration.rs`.

One node of a `use` tree: the path written at this level and what follows.

| Field | Type | Meaning |
| --- | --- | --- |
| `path` | `Vec<Name>` | The path written at this level. |
| `kind` | `UseTreeKind` | What follows the path. |
| `span` | `Span` | Byte range in the file text. |

### `UseTreeKind`

*enum* in `src/pom/declaration.rs`.

What follows the path at one level of a `use` tree.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Simple` | `{ alias: Option<Name> }` | A leaf, optionally `as alias`. |
| `Glob` | — | `path::*`. |
| `Group` | `(Vec<UseTreeNode>)` | `path::{a, b}`. |

### `Import`

*struct* in `src/pom/declaration.rs`.

One leaf of a `use` tree with its full path (every segment from the root of the tree; a `self` leaf names its prefix, so it has no `self` segment). The path node spans only the segments the leaf itself writes, never the braces or the other leaves around it.

| Field | Type | Meaning |
| --- | --- | --- |
| `path` | `PathId` | The full path of the leaf. |
| `alias` | `Option<Name>` | The `as` name. |
| `glob` | `bool` | Whether the leaf is a `*` import. |

### `ConstData`

*struct* in `src/pom/declaration.rs`.

`const NAME: ty = value;`; the value is absent in a trait.

Read through the handle `Const` (see [Reflection](reflection.md#const)).

| Field | Type | Meaning |
| --- | --- | --- |
| `value_type` | `BodyTypeId` | The declared type. |
| `value` | `Option<BodyExpressionId>` | The value. |

### `FnData`

*struct* in `src/pom/declaration.rs`.

`fn name<..>(params) -> ret where cond { body }`.

Read through the handle `Function` (see [Reflection](reflection.md#function)).

| Field | Type | Meaning |
| --- | --- | --- |
| `is_const` | `bool` | Whether the function is `const`. |
| `abi` | `Option<Literal>` | `extern "C" fn`: the ABI string. |
| `return_type` | `Option<BodyTypeId>` | The `-> ty`. |
| `where_` | `Option<BodyExpressionId>` | The `where` condition. |
| `body` | `Option<BlockNode>` | None for a declaration ending in `;`. |

### `FnParamData`

*enum* in `src/pom/declaration.rs`.

One parameter of a function.

Read through the handle `ReflectedFnParam` (see [Reflection](reflection.md#reflectedfnparam)).

| Variant | Payload | Meaning |
| --- | --- | --- |
| `SelfValue` | — | `self` |
| `Named` | `{ value_type: BodyTypeId }` | A parameter `name: ty`. |
| `Error` | — | A malformed parameter already reported by a diagnostic. |

### `DeclaredFieldsForm`

*enum* in `src/pom/declaration.rs`.

How a struct or a variant lists its fields.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Named` | — | `{ a: T }` |
| `Tuple` | — | `(T, U)` |
| `Unit` | — | no fields |

### `StructData`

*struct* in `src/pom/declaration.rs`.

`struct S<..> { fields }`; the fields are children after the generics.

Read through the handle `Struct` (see [Reflection](reflection.md#struct)).

| Field | Type | Meaning |
| --- | --- | --- |
| `form` | `DeclaredFieldsForm` | How the fields are listed. |
| `abi` | `Option<Literal>` | `extern "intrinsic" struct`: the ABI string of a struct whose layout the core provides (§3 rule 10). |
| `bundle` | `Option<bool>` | Classification slot: none until the classification pass sets it. |

### `FieldData`

*struct* in `src/pom/declaration.rs`.

`dir name: ty = init`; the name is absent in a tuple field.

Read through the handle `Field` (see [Reflection](reflection.md#field)).

| Field | Type | Meaning |
| --- | --- | --- |
| `direction` | `Option<Direction>` | The direction written before the name. |
| `value_type` | `BodyTypeId` | The declared type. |
| `initial_value` | `Option<BodyExpressionId>` | The `= value` after the type of an `in` or `out` field of a bundle: the initial value of the carrier the field becomes on the side that drives it, the producer for `out`, the `flip` consumer for `in` (§7 rule 10). |

### `EnumData`

*struct* in `src/pom/declaration.rs`.

`enum E<..> { variants }`; the variants are children after the generics.

Read through the handle `Enum` (see [Reflection](reflection.md#enum)).

### `DeclaredVariantData`

*struct* in `src/pom/declaration.rs`.

`Name`, `Name(T)`, `Name { f: T }`, with an optional `= discriminant`; the fields are children.

Read through the handle `Variant` (see [Reflection](reflection.md#variant)).

| Field | Type | Meaning |
| --- | --- | --- |
| `form` | `DeclaredFieldsForm` | How the fields are listed. |
| `discriminant` | `Option<BodyExpressionId>` | The `= expr` value. |

### `TraitData`

*struct* in `src/pom/declaration.rs`.

`trait Name<..>: Super { items }`; generics and items are children.

Read through the handle `Trait` (see [Reflection](reflection.md#trait)).

| Field | Type | Meaning |
| --- | --- | --- |
| `supertraits` | `Vec<PathId>` | The `: Super` bounds. |

### `ImplData`

*struct* in `src/pom/declaration.rs`.

`impl<..> Trait for Type { items }`; generics and items are children.

Read through the handle `Impl` (see [Reflection](reflection.md#impl)).

| Field | Type | Meaning |
| --- | --- | --- |
| `trait_` | `Option<PathId>` | The trait of `impl Trait for Type`; none for an inherent impl. |
| `self_value_type` | `BodyTypeId` | The type the impl is for. |

### `GenericParamData`

*enum* in `src/pom/declaration.rs`.

`<T: Bound = Default>` or `<const N: u32 = 4>`.

Read through the handle `GenericParam` (see [Reflection](reflection.md#genericparam)).

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Type` | `{ bounds: Vec<PathId>, default: Option<BodyTypeId> }` | `T: Bound = Default`. |
| `Const` | `{ value_type: BodyTypeId, default: Option<BodyExpressionId> }` | `const N: ty = default`. |

### `DeclaredNatureData`

*struct* in `src/pom/declaration.rs`.

`nature Name<..> { potential: Voltage { .. }, flow: Current { .. }, value: T }`; generics and quantities are children.

Read through the handle `Nature` (see [Reflection](reflection.md#nature)).

| Field | Type | Meaning |
| --- | --- | --- |
| `fields` | `Vec<NatureFieldNode>` | The fields in source order, repeated and mixed ones included. |
| `kind` | `NatureKind` | Computed from the declared fields. |

### `NatureFieldNode`

*enum* in `src/pom/declaration.rs`.

One field of a nature, as written.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Quantity` | `(DeclarationId)` | `potential: Voltage { .. }` or `flow: ..`: the `Quantity` declaration. |
| `Value` | `{ meta: PomMetadata, value_type: BodyTypeId, span: Span }` | `value: T`; `span` covers the whole field; `meta` holds its docs and attributes (a quantity keeps them on its declaration). |

### `QuantityData`

*struct* in `src/pom/declaration.rs`.

`potential: Voltage { access: v, units: "V" }`: the attribute list as written.

Read through the handle `Quantity` (see [Reflection](reflection.md#quantity)).

| Field | Type | Meaning |
| --- | --- | --- |
| `role` | `QuantityRole` | `Potential` or `Flow`. |
| `attributes` | `Vec<BodyFieldInitializer>` | The `{ access: v, units: "V", abstol: 1u }` entries as written. |

### `AliasData`

*struct* in `src/pom/declaration.rs`.

`alias Name<..> = Target { name: value, .. };` as written (§8.6); its generics are children. Nothing here is the expansion: the chain alias, alias, module is walked through the targets' resolutions (`Design::alias_chain`, `ReflectedAlias::chain`), and a placement through an alias keeps the alias as its head.

Read through the handle `ReflectedAlias` (see [Reflection](reflection.md#reflectedalias)).

| Field | Type | Meaning |
| --- | --- | --- |
| `target` | `PathId` | The target as written: a module or another alias, with its generic arguments. |
| `bindings` | `Option<Vec<BodyFieldInitializer>>` | The binding block as written, in order; `None` when the alias has no block. Classification links each name to the param of the alias's module it binds (`E0320` for a name that is none, or repeats). |

### `ModuleData`

*struct* in `src/pom/declaration.rs`.

`[extern "abi"] module Name<..>(ports) -> ret where cond { items result }`; generics, ports and body items are children, in that order.

Read through the handle `Module` (see [Reflection](reflection.md#module)).

| Field | Type | Meaning |
| --- | --- | --- |
| `abi` | `Option<Literal>` | The ABI string of `extern "abi" module`. |
| `return_type` | `Option<BodyTypeId>` | The `-> ty` result type. |
| `where_` | `Option<BodyExpressionId>` | The `where` condition. |
| `result` | `Option<BodyExpressionId>` | The trailing expression: the module's result. |
| `behaviors` | `Vec<DeclarationId>` | The behavior blocks bound to this module, in source order; filled by name resolution. |
| `instances` | `Vec<BodyExpressionId>` | Every call of this module's body and blocks classified as an instance, in source order; filled by classification. An instance is a view over the call, not a node. |

### `PortData`

*struct* in `src/pom/declaration.rs`.

`dir name: ty = default`.

Read through the handle `Port` (see [Reflection](reflection.md#port)).

| Field | Type | Meaning |
| --- | --- | --- |
| `direction` | `Option<Direction>` | The direction word (`in`, `out`, `inout`) when written. |
| `value_type` | `BodyTypeId` | The declared type. |
| `default` | `Option<BodyExpressionId>` | The default expression. |
| `kind` | `PortKind` | Classification slot: unknown until the classification pass sets it. |

### `ParamData`

*struct* in `src/pom/declaration.rs`.

`name: ty = default where cond;`

Read through the handle `Param` (see [Reflection](reflection.md#param)).

| Field | Type | Meaning |
| --- | --- | --- |
| `value_type` | `BodyTypeId` | The declared type. |
| `default` | `Option<BodyExpressionId>` | The default; a param with none is required. |
| `where_` | `Option<BodyExpressionId>` | The `where` condition. |

### `SignalData`

*struct* in `src/pom/declaration.rs`.

`signal name: ty = init;`

Read through the handle `Signal` (see [Reflection](reflection.md#signal)).

| Field | Type | Meaning |
| --- | --- | --- |
| `value_type` | `BodyTypeId` | The declared type. |
| `initial_value` | `Option<BodyExpressionId>` | The initial value. |

### `LetData`

*struct* in `src/pom/declaration.rs`.

`let pat = value;` in a module body; the bindings of the pattern are children.

Read through the handle `Let` (see [Reflection](reflection.md#let)).

| Field | Type | Meaning |
| --- | --- | --- |
| `pattern` | `PatternId` | The pattern. |
| `value` | `BodyExpressionId` | The whole right-hand side. |

### `BindingData`

*struct* in `src/pom/declaration.rs`.

One identifier a pattern introduces.

Read through the handle `Binding` (see [Reflection](reflection.md#binding)).

| Field | Type | Meaning |
| --- | --- | --- |
| `pattern` | `PatternId` | The pattern that introduces it (the whole struct pattern for the shorthand `S { x }`). |
| `origin` | `BindingOrigin` | The syntactic place the binding comes from. |

### `BindingOrigin`

*enum* in `src/pom/declaration.rs`.

The syntactic place a binding comes from.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `BodyLet` | — | A module-body `let`. |
| `Local` | — | A `let` statement in a block. |
| `ClosureParam` | — | A closure parameter. |
| `MatchArm` | — | A match arm pattern. |
| `For` | — | A `for` loop pattern in a body. |
| `IfLet` | — | `if let` / `while let`. |
| `GenerationFor` | — | The pattern of a generation `for`. |

### `DefinitionData`

*struct* in `src/pom/declaration.rs`.

`place = value after delay;`

Read through the handle `Definition` (see [Reflection](reflection.md#definition)).

| Field | Type | Meaning |
| --- | --- | --- |
| `place` | `BodyExpressionId` | The assigned place. |
| `value` | `BodyExpressionId` | The value. |
| `after` | `Option<BodyExpressionId>` | The `after` delay. |

### `GenerationData`

*enum* in `src/pom/declaration.rs`.

`for pat in iter { items }` or `if cond { items } else ..` over module or digital items, held as written: nothing is unrolled. The items are children.

Read through the handle `Generation` (see [Reflection](reflection.md#generation)).

| Variant | Payload | Meaning |
| --- | --- | --- |
| `For` | `{ pattern: PatternId, iter: BodyExpressionId, body: Vec<DeclarationId> }` | The bindings of `pat` are children before the items. |
| `If` | `{ condition: BodyExpressionId, then: Vec<DeclarationId>, else_: Option<GenerationElseNode> }` | `if cond { items } else ..`. |

### `GenerationElseNode`

*enum* in `src/pom/declaration.rs`.

What follows `else` in a generation `if`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Block` | `(Vec<DeclarationId>)` | `else { items }`. |
| `If` | `(DeclarationId)` | `else if ..`: the nested `Generation`, a child of this one. |

### `BehaviorData`

*struct* in `src/pom/declaration.rs`.

`analog<N> for Target { .. }` or `digital for Target { .. }`; an analog block's bindings and items, a digital block's reactions and generations, are children.

Read through the handle `Behavior` (see [Reflection](reflection.md#behavior)).

| Field | Type | Meaning |
| --- | --- | --- |
| `kind` | `BehaviorKind` | `Analog` or `Digital`. |
| `names` | `Vec<Name>` | The module names written after `for`. |
| `target` | `PathId` | The path written after `for`. |
| `body` | `Vec<BodyStatementId>` | The statements of an `analog` block; empty for `digital`. |
| `module` | `Option<DeclarationId>` | The module of the same file the target names; filled by name resolution, none when the target names no usable module. |

### `ReactionData`

*struct* in `src/pom/declaration.rs`.

`on event { ... }`

Read through the handle `Reaction` (see [Reflection](reflection.md#reaction)).

| Field | Type | Meaning |
| --- | --- | --- |
| `event` | `BodyExpressionId` | The event expression. |
| `body` | `BlockNode` | The block. |

## Body nodes

Expressions, statements, patterns, types and paths live in their own arenas. A node names its children by id and its owner by `DeclarationId`. Nothing is desugared: one node kind per syntax-tree variant.

### `PathNode`

*struct* in `src/pom/body.rs`.

`a::b<T>::c`. A path's resolution is its last segment's.

| Field | Type | Meaning |
| --- | --- | --- |
| `segments` | `Vec<PathSegment>` | The segments in order; `self`, `Self`, `super` and `crate` are segments too. |
| `span` | `Span` | Byte range in the file text. |
| `owner` | `DeclarationId` | The nearest enclosing declaration; ties the node to the authored tree. |

### `PathSegment`

*struct* in `src/pom/body.rs`.

One segment; `self`, `Self`, `super` and `crate` are segments too.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `Name` | The identifier of the segment. |
| `arguments` | `Option<GenericArgumentsNode>` | The `<..>` arguments written on this segment. |
| `resolution` | `PomResolution` | What the name refers to (`Unresolved` until name resolution). |

### `GenericArgumentsNode`

*enum* in `src/pom/body.rs`.

The generic arguments of one path segment.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Angle` | `{ arguments: Vec<GenericArgumentNode>, after_double_colon: bool, span: Span }` | `<A, B>` or the turbofish `::<A, B>`. |
| `Parenthesized` | `{ inputs: Vec<BodyTypeId>, output: Option<BodyTypeId>, span: Span }` | The `Fn(P) -> R` bound sugar. |

### `GenericArgumentNode`

*enum* in `src/pom/body.rs`.

One generic argument.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Type` | `(BodyTypeId)` | A type argument. |
| `Const` | `(BodyExpressionId)` | A const argument: a literal or a `{ block }`. |

### `TypeNode`

*struct* in `src/pom/body.rs`.

A type expression node. Types live in their own arena (`BodyTypeId`).

| Field | Type | Meaning |
| --- | --- | --- |
| `kind` | `BodyTypeKind` | What the type is. |
| `span` | `Span` | Byte range in the file text. |
| `owner` | `DeclarationId` | The nearest enclosing declaration; ties the node to the authored tree. |

### `BodyTypeKind`

*enum* in `src/pom/body.rs`.

The forms of a type expression.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Path` | `(PathId)` | A named type, `a::T<U>`. |
| `Array` | `{ element: BodyTypeId, len: BodyExpressionId }` | `[T; N]`: `len` is a const expression. |
| `Tuple` | `(Vec<BodyTypeId>)` | `(A, B)`; the empty tuple is `()`. |
| `Flip` | `(BodyTypeId)` | `flip T` |
| `FnPointer` | `{ params: Vec<BodyTypeId>, return_type: Option<BodyTypeId> }` | `fn(A, B) -> R`; `ret` is `None` for `fn()`. |
| `Infer` | — | `_` |

### `PatternNode`

*struct* in `src/pom/body.rs`.

A pattern node. Patterns live in their own arena (`PatternId`).

| Field | Type | Meaning |
| --- | --- | --- |
| `kind` | `BodyPatternKind` | What the pattern is. |
| `span` | `Span` | Byte range in the file text. |
| `owner` | `DeclarationId` | The nearest enclosing declaration; ties the node to the authored tree. |

### `BodyPatternKind`

*enum* in `src/pom/body.rs`.

The forms of a pattern.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Wild` | — | `_` |
| `Rest` | — | `..` |
| `Identifier` | `{ name: Name, sub: Option<PatternId>, binding: DeclarationId, res: PomResolution }` | `x`, `x @ p`. `binding` is the `Binding` declaration the identifier introduces (the lowering cannot tell a binder from a constant name; resolution can). `res` is what a plain name resolves to when it names a constant, a unit variant, a unit struct or a built-in variant but `Some`: the pattern is a path then and binds nothing; it stays `Unresolved` for a binder. |
| `Literal` | `(BodyExpressionId)` | A literal, possibly negated. |
| `Path` | `(PathId)` | A path naming a constant or a unit variant. |
| `Tuple` | `(Vec<PatternId>)` | `(a, b)` |
| `TupleStruct` | `{ path: PathId, patterns: Vec<PatternId> }` | `Path(a, b)` |
| `Struct` | `{ path: PathId, fields: Vec<FieldPatternNode>, rest: bool }` | `Path { a, b: p, .. }`; `rest` is the trailing `..`. |
| `Or` | `(Vec<PatternId>)` | `a \| b` |
| `Range` | `{ low: Option<BodyExpressionId>, high: Option<BodyExpressionId>, inclusive: bool }` | `lo..hi` or `lo..=hi`. |
| `Array` | `(Vec<PatternId>)` | `[a, b]`, `[first, .., last]` |

### `FieldPatternNode`

*struct* in `src/pom/body.rs`.

`name: pat` in a struct pattern. The shorthand `Point { x }` has no `pat` and introduces the `Binding` named by `binding`.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `Name` | The field name. |
| `pattern` | `Option<PatternId>` | The sub-pattern; none in the shorthand. |
| `binding` | `Option<DeclarationId>` | The `Binding` the shorthand introduces. |
| `resolution` | `PomResolution` | The field of the struct or variant the name stands for; `Unresolved` when it has none. |
| `span` | `Span` | Byte range in the file text. |

### `ExpressionNode`

*struct* in `src/pom/body.rs`.

An expression node. Expressions live in their own arena (`BodyExpressionId`); children are ids.

| Field | Type | Meaning |
| --- | --- | --- |
| `kind` | `BodyExpressionKind` | What the expression is. |
| `span` | `Span` | Byte range in the file text. |
| `owner` | `DeclarationId` | The nearest enclosing declaration; ties the node to the authored tree. |

### `BodyArgument`

*struct* in `src/pom/body.rs`.

An argument: positional, or `name: value` after the positional ones. The name links to the port, param or field it names once the callee is classified.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `Option<Name>` | The `name:` of a named argument. |
| `value` | `BodyExpressionId` | The argument expression. |
| `resolution` | `PomResolution` | What the name refers to (`Unresolved` until name resolution). |
| `span` | `Span` | Byte range in the file text. |

### `BodyFieldInitializer`

*struct* in `src/pom/body.rs`.

`name: value` in a struct expression, a template or an instance's param block.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `Name` | The field, param or port name. |
| `value` | `BodyExpressionId` | The value expression. |
| `shorthand` | `bool` | Written `{ r }` for `{ r: r }` (`is_shorthand()`); `to_ast` restores the form. |
| `resolution` | `PomResolution` | What the name refers to (`Unresolved` until name resolution). |
| `span` | `Span` | Byte range in the file text. |

### `BodyArm`

*struct* in `src/pom/body.rs`.

One arm of a `match`: `#[attrs] pat if guard => body`.

| Field | Type | Meaning |
| --- | --- | --- |
| `meta` | `PomMetadata` | Docs and attributes of the arm. |
| `pattern` | `PatternId` | The pattern. |
| `guard` | `Option<BodyExpressionId>` | The `if` guard. |
| `body` | `BodyExpressionId` | The arm expression. |
| `span` | `Span` | Byte range in the file text. |

### `BodyClosureParam`

*struct* in `src/pom/body.rs`.

One parameter of a closure: `pat: ty`.

| Field | Type | Meaning |
| --- | --- | --- |
| `pattern` | `PatternId` | The parameter pattern. |
| `value_type` | `Option<BodyTypeId>` | The annotated type. |
| `span` | `Span` | Byte range in the file text. |

### `BlockNode`

*struct* in `src/pom/body.rs`.

`{ statements }`, held by value by the node that owns it.

| Field | Type | Meaning |
| --- | --- | --- |
| `statements` | `Vec<BodyStatementId>` | The statements in order. |
| `span` | `Span` | Byte range of the braces and everything between them. |

### `BodyExpressionKind`

*enum* in `src/pom/body.rs`.

One variant per `ast::BodyExpressionKind` variant.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Literal` | `(Literal)` | A literal. |
| `Path` | `(PathId)` | A path used as a value: `x`, `a::b`. |
| `Unary` | `{ op: SyntaxUnaryOperator, expression: BodyExpressionId }` | `-x`, `!x`, `*x` ... |
| `Binary` | `{ op: BinaryOperator, left: BodyExpressionId, right: BodyExpressionId }` | `a + b` and every other binary operator. |
| `Assign` | `{ op: Option<BinaryOperator>, left: BodyExpressionId, right: BodyExpressionId }` | `lhs = rhs` (`op: None`) or `lhs += rhs`. |
| `Cast` | `{ expression: BodyExpressionId, value_type: BodyTypeId }` | `expr as ty`. |
| `Call` | `{ callee: BodyExpressionId, arguments: Vec<BodyArgument>, params: Option<Vec<BodyFieldInitializer>>, class: CallClass }` | `params` is the `{ name: value }` block of an instance. |
| `MethodCall` | `{ receiver: BodyExpressionId, method: Name, generics: Option<GenericArgumentsNode>, arguments: Vec<BodyArgument>, resolution: PomResolution }` | `recv.method::<G>(args)`; `res` is the member the resolver found. |
| `Field` | `{ expression: BodyExpressionId, name: Name, resolution: PomResolution }` | `e.name`; a tuple index `e.0` has the digits as its name. |
| `Index` | `{ expression: BodyExpressionId, index: BodyExpressionId }` | `expr[index]`. |
| `Range` | `{ low: Option<BodyExpressionId>, high: Option<BodyExpressionId>, inclusive: bool }` | `lo..hi`, `lo..=hi`, `..hi`, `lo..`. |
| `Parenthesized` | `(BodyExpressionId)` | `(expr)`; parentheses are kept. |
| `Tuple` | `(Vec<BodyExpressionId>)` | `(a, b)`. |
| `Array` | `(Vec<BodyExpressionId>)` | `[a, b]`. |
| `ArrayRepeat` | `{ element: BodyExpressionId, len: BodyExpressionId }` | `[elem; len]`. |
| `Struct` | `{ path: PathId, fields: Vec<BodyFieldInitializer>, class: StructClass }` | `Path { f: v }`: a struct literal, a bundle literal or a template (see `StructClass`). |
| `Block` | `(BlockNode)` | `{ statements }`. |
| `If` | `{ condition: BodyExpressionId, then: BlockNode, else_: Option<BodyExpressionId> }` | `if cond { then } else ..`; `else_` is a block expression or a nested `if`. |
| `Let` | `{ pattern: PatternId, expression: BodyExpressionId }` | `let pat = expr` in a condition. |
| `Match` | `{ scrutinee: BodyExpressionId, arms: Vec<BodyArm> }` | `match scrutinee { arms }`. |
| `While` | `{ condition: BodyExpressionId, body: BlockNode }` | `while cond { body }`. |
| `Loop` | `{ body: BlockNode }` | `loop { body }`. |
| `For` | `{ pattern: PatternId, iter: BodyExpressionId, body: BlockNode }` | `for pat in iter { body }`. |
| `Break` | `(Option<BodyExpressionId>)` | `break value?`. |
| `Continue` | — | `continue`. |
| `Return` | `(Option<BodyExpressionId>)` | `return value?`. |
| `Closure` | `{ params: Vec<ClosureParam>, return_type: Option<BodyTypeId>, body: BodyExpressionId }` | `\|p: T\| -> R body`. |
| `Try` | `(BodyExpressionId)` | `e?` |
| `Error` | — | A malformed expression already reported by a diagnostic. |

### `StatementNode`

*struct* in `src/pom/body.rs`.

A statement node. Statements live in their own arena (`BodyStatementId`).

| Field | Type | Meaning |
| --- | --- | --- |
| `meta` | `PomMetadata` | The outer doc comments and attributes written before the statement, in order (an item statement keeps its own on the item). |
| `kind` | `BodyStatementKind` | What the statement is. |
| `span` | `Span` | Byte range in the file text. |
| `owner` | `DeclarationId` | The nearest enclosing declaration; ties the node to the authored tree. |

### `BodyStatementKind`

*enum* in `src/pom/body.rs`.

The forms of a statement.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Let` | `{ pattern: PatternId, value_type: Option<BodyTypeId>, initial_value: Option<BodyExpressionId>, else_: Option<BlockNode> }` | `let pat: ty = init else { diverge };` |
| `Expression` | `{ expression: BodyExpressionId, semi: bool }` | `semi: false` on the last statement of a block is the block's value. |
| `Item` | `(DeclarationId)` | An item written inside a block; the declaration is a child of the enclosing declaration. |
| `Contribution` | `{ left: BodyExpressionId, right: BodyExpressionId }` | `lhs +> rhs;` |
| `Commit` | `{ place: BodyExpressionId, value: BodyExpressionId, after: Option<BodyExpressionId> }` | `place <- value [after delay];` |
| `Empty` | — | A lone `;`. |
| `Signal` | `(DeclarationId)` | `signal name: type = init;`: the `Signal` declaration. |
| `Reaction` | `(DeclarationId)` | `on event { ... }`: the `Reaction` declaration. |

## Resolution slots

Every slot that name resolution writes starts in its first state (`Unresolved`, `Unclassified`, `Unknown`). Resolution only fills these slots and appends diagnostics; it never adds, removes or moves a node.

### `PomResolution`

*enum* in `src/pom/resolution.rs`.

What a name refers to.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Unresolved` | — | Not looked at yet, or nothing has that name (then `E0161`). |
| `Declaration` | `(DeclarationId)` | A declaration of this design. |
| `Builtin` | `(BuiltinId)` | An entry of the built-in table. |
| `Deferred` | `(DeferReason)` | Needs type inference; no diagnostic. |

### `DeferReason`

*enum* in `src/pom/resolution.rs`.

Why a member was left `Deferred` instead of resolved.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `ReceiverTypeUnknown` | — | The receiver type cannot be read from a declaration. |
| `AmbiguousAccess` | — | An access call (`v(x)`) whose access name several natures declare and the argument does not decide. |
| `BuiltinTraitMember` | — | An associated name written through a generic bounded by a library trait whose items the core gives each type (`T: PartialOrd`, `T::foo`), or by `Nature` or `Fn`. |

### `CallClass`

*enum* in `src/pom/resolution.rs`.

What a call expression is.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Unclassified` | — | Not classified (before resolution, or in a place it does not run). |
| `Function` | — | A call of a function. |
| `Instance` | `{ module: Option<DeclarationId>, via: Option<DeclarationId> }` | A module instantiation; `via` is the template it was written through. |
| `Probe` | — | A call whose callee is a nature quantity (`v(p, n)`) or the built-in `potential` / `flow`. |

### `StructClass`

*enum* in `src/pom/resolution.rs`.

What a `Path { ... }` expression is.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Unclassified` | — | Not classified. |
| `StructLiteral` | — | A literal of a struct whose fields are values. |
| `BundleLiteral` | — | A literal of a bundle (a struct with carrier fields). |
| `Template` | `(DeclarationId)` | A module template; the id is the template declaration. |

### `PortKind`

*enum* in `src/pom/resolution.rs`.

The kind of a module port, from its declared type.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Unknown` | — | Not classified. |
| `Carrier` | — | The port type resolves to a nature (a carrier of that nature). |
| `Bundle` | — | The port type resolves to a bundle struct. |
| `ValueInput` | — | The port type is a value type (a built-in or a declared non-bundle type): the port carries a value, not a signal. |

### `BundleView`

*enum* in `src/pom/bundles.rs`.

The way one module sees a bundle (spec part II §7): `ReflectedPort::bundle_view` reads it from the port as written. The checker and the elaborator
read the fields the port stands for from a side table of the design, never from `children`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Producer` | — | `tx: Stream`: drives the `out` fields, reads the `in` fields. |
| `Consumer` | — | `rx: flip Stream`: every direction of a one-driver field reversed. |
| `Observer` | — | `in s: Stream`: every one-driver field an input. |

### `NatureKind`

*enum* in `src/pom/resolution.rs`.

The kind of a nature, from the fields it declares.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Discrete` | — | Only a `value` field (resolved when an `impl Resolve` is written for it). |
| `Conservative` | — | `potential` and `flow`. |
| `SignalFlow` | — | `potential` only. |
| `Invalid` | — | Any other combination. |

## Documentation and attributes

What precedes an item: doc comments and attributes, kept in order and verbatim.

### `PomDoc`

*struct* in `src/pom/meta.rs`.

A doc comment: the text after the marker, or between the markers of a block comment, verbatim.

| Field | Type | Meaning |
| --- | --- | --- |
| `text` | `String` | The text after the marker (or between the block markers), verbatim. |
| `block` | `bool` | Whether it is a block comment. |
| `inner` | `bool` | Whether it was written `//!` or `/*! */`: it documents the namespace around it. |
| `file` | `FileId` | The file the comment was written in; `span` is an offset in that file. |
| `span` | `Span` | Byte range of the comment. |

### `PomMetadata`

*struct* in `src/pom/meta.rs`.

What precedes an item, field, port, variant or match arm, in order.

| Field | Type | Meaning |
| --- | --- | --- |
| `docs` | `Vec<PomDoc>` | The doc comments in order. |
| `attributes` | `Vec<AttributeNode>` | The attributes in order. |

### `AttributeNode`

*struct* in `src/pom/meta.rs`.

`#[path]`, `#[path(args)]` or `#[path = expr]`. The path is stored as written and is not resolved.

| Field | Type | Meaning |
| --- | --- | --- |
| `path` | `PathId` | The attribute path as written. |
| `input` | `AttributeInputNode` | Its arguments. |
| `span` | `Span` | Byte range in the file text. |

### `AttributeInputNode`

*enum* in `src/pom/meta.rs`.

The arguments of an attribute.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `None` | — | `#[path]`. |
| `Eq` | `(BodyExpressionId)` | `#[doc = "text"]` |
| `List` | `(Vec<AttributeArgumentNode>)` | `#[derive(Repr, PartialEq)]`, `#[link("x.osdi", model = "bsim4")]` |

### `AttributeArgumentNode`

*enum* in `src/pom/meta.rs`.

One argument inside an attribute list.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Path` | `(PathId)` | A path argument. |
| `Literal` | `(Literal)` | A literal argument. |
| `NameValue` | `(Name, Literal)` | `name = lit`. |

## Reverse index

Tables computed once after resolution: where each declaration is named, who writes it, who instantiates it. They are read through `references()`, `writers()` and `instantiated_by()`.

### `ReferenceId`

*enum* in `src/pom/index.rs`.

A node that names a declaration.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Path` | `(PathId)` | A path with a segment that resolved to the declaration. |
| `Member` | `(BodyExpressionId)` | A `.name` or `.method()` expression that resolved to it. |
| `Pattern` | `(PatternId)` | An identifier pattern that names it (a constant, a unit variant, a unit struct). |

### `WriterId`

*enum* in `src/pom/index.rs`.

A statement or item that writes a place.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Definition` | `(DeclarationId)` | `place = value;` in a module body. |
| `Commit` | `(BodyStatementId)` | `place <- value;` in a reaction. |

### `PomIndex`

*struct* in `src/pom/index.rs`.

The three reverse tables, each indexed by `DeclarationId`. Read them through `Reflect::references`, `Signal::writers`, `ReflectedPort::writers` and `ReflectedModule::instantiated_by`.

| Storage (private) | Type | Meaning |
| --- | --- | --- |
| `references` | `Vec<Vec<ReferenceId>>` | Per declaration: the paths and members that name it, in source order. |
| `writers` | `Vec<Vec<WriterId>>` | Per declaration: the definitions and commits whose place is rooted at it or ends in it as a member of an instance (`c.w`; the instance's own name is then not written), in source order. |
| `instantiated_by` | `Vec<Vec<BodyExpressionId>>` | Per module: the instance calls that place it. |

### `ImplementationIndex`

*struct* in `src/pom/index.rs`.

The `impl` blocks of each type: a side table of a resolved design, derived from its declarations and never written into
the authored tree. `of(target)` answers what a scan of every declaration answers (the impls whose self type, under
arrays and `flip`, is a path that resolved to `target`), in declaration order; `declarations_visited()` counts the
declarations the one pass that built it visited. Read it through `Design::implementations()`; resolution, which still
writes the self types, never builds it.

| Storage (private) | Type | Meaning |
| --- | --- | --- |
| `by_target` | `BTreeMap<DeclarationId, Vec<DeclarationId>>` | Per type that has one: its impls, in declaration order. |
| `declarations_visited` | `usize` | The declarations the pass visited. |

## Language items

Some declarations of the standard library mean something to the compiler: the functions whose types it checks by their contract (`parse_table`, `logic`, ..), the core functions of `std::core` the simulator gives a value (`now`, `potential`, `ddx`, ..) and the enum `Analysis`, the struct `Logic` whose width it reads, and the library traits of `std::traits` (`Repr`, `PartialEq`, the operator traits, ..) whose implementations it gives the built-in types and whose functions an operator calls. The compiler finds each of them once, by its path from the root of `std`, when the design is built, and from then on compares declaration ids, never names. A model's own item of the same name is another declaration, so a call of it is an ordinary call. Read them through `Design::language_items()`.

### `LanguageItem`

*enum* in `src/pom/language_items.rs`.

A `std` item the compiler gives meaning to. `LanguageItem::all()` lists them; `path()` gives the path of each from the root of `std`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `ParseTable` | — | `std::io::parse_table`, the table reader of §22.6.4. |
| `ParseHex` | — | `std::io::parse_hex`, the hex image reader of §22.6.4. |
| `TableModel` | — | `std::analog::table_model`, the interpolated table of §22.2.15. |
| `LogicFunction` | — | `std::values::logic`, which makes a `Logic<N>` from a pattern (§22.1.4). |
| `MatchesBits` | — | `std::values::matches_bits`, the pattern test of §22.1.4. |
| `Logic` | — | `std::logic::Logic`, the four-state struct of §22.1. |
| `Repr` | — | `std::traits::Repr`, the layout of a value on levels (§2). |
| `ReprWidth` | — | `std::traits::Repr::WIDTH`, the level count of a type (§2). |
| `ReprEncode` | — | `std::traits::Repr::encode`, the levels of a value (§2). |
| `ReprDecode` | — | `std::traits::Repr::decode`, the value of levels (§2). |
| `PartialEq` | — | `std::traits::PartialEq`, `==` and `!=` (H.8 rule 2). |
| `Eq` | — | `std::traits::Eq` (H.8 rule 2). |
| `PartialOrd` | — | `std::traits::PartialOrd`, the ordering operators (H.8 rule 3). |
| `Ord` | — | `std::traits::Ord` (H.8 rule 3). |
| `Default` | — | `std::traits::Default`, the value with no initial value (H.8 rule 4). |
| `Debug` | — | `std::traits::Debug` (H.8 rule 5). |
| `Hash` | — | `std::traits::Hash` (H.8 rule 5). |
| `From` | — | `std::traits::From`, a total conversion (H.8 rule 8). |
| `BitAnd` | — | `std::traits::BitAnd`, `a & b` (H.10). |
| `BitOr` | — | `std::traits::BitOr`, `a | b` (H.10). |
| `BitXor` | — | `std::traits::BitXor`, `a ^ b` (H.10). |
| `Not` | — | `std::traits::Not`, `!a` (H.10). |
| `Shl` | — | `std::traits::Shl`, `a << k` (H.10). |
| `Shr` | — | `std::traits::Shr`, `a >> k` (H.10). |
| `Resolve` | — | `std::traits::Resolve`, the drives of a discrete nature combined (§4 rule 8). |
| `DefaultFunction` | — | `std::traits::Default::default`, the default value (H.8 rule 4). |
| `ResolveFunction` | — | `std::traits::Resolve::resolve`, the function that combines the drives of a discrete net (§4 rule 8). |
| `Prelude` | — | `std::prelude`, the namespace whose `pub` items every file sees without a `use` (§3.4). |
| `FromFunction` | — | `std::traits::From::from`, the conversion (H.8 rule 8). |
| `EqualFunction` | — | `std::traits::PartialEq::eq`, the function of `==` (H.8 rule 2). |
| `NotEqualFunction` | — | `std::traits::PartialEq::ne`, the function of `!=` (H.8 rule 2). |
| `BitAndFunction` | — | `std::traits::BitAnd::bitand`, the function of `&` (H.10). |
| `BitOrFunction` | — | `std::traits::BitOr::bitor`, the function of `|` (H.10). |
| `BitXorFunction` | — | `std::traits::BitXor::bitxor`, the function of `^` (H.10). |
| `NotFunction` | — | `std::traits::Not::not`, the function of `!` (H.10). |
| `ShlFunction` | — | `std::traits::Shl::shl`, the function of `<<` (H.10). |
| `ShrFunction` | — | `std::traits::Shr::shr`, the function of `>>` (H.10). |
| `Analysis` | — | `std::core::Analysis`, the kinds of analysis (§11.1.1). |
| `AnalysisDc` | — | `std::core::Analysis::Dc`, an operating point or a DC sweep (§11.1.1). |
| `AnalysisTransient` | — | `std::core::Analysis::Transient`, a transient (§11.1.1). |
| `AnalysisAc` | — | `std::core::Analysis::Ac`, a small-signal sweep (§11.1.1). |
| `AnalysisNoise` | — | `std::core::Analysis::Noise`, a noise sweep (§11.1.1). |
| `Probe` | — | `std::core::Probe`, what the second argument of `ddx` is (§14.2.2). |
| `Temperature` | — | `std::core::temperature`, the run's temperature (§14.4). |
| `Simparam` | — | `std::core::simparam`, a session parameter (§14.4.6). |
| `AnalysisFunction` | — | `std::core::analysis`, whether the analysis is of a kind (§14.4). |
| `CoreSolve` | — | `std::core::solve`, the namespace of the functions that read the solve (§3, §14.4.2). |
| `Potential` | — | `std::core::solve::potential`, the potential probe (§14.1). |
| `Flow` | — | `std::core::solve::flow`, the flow probe (§14.1). |
| `Now` | — | `std::core::solve::now`, the time of the solve (§14.4). |
| `Frequency` | — | `std::core::solve::freq`, the frequency of the sweep point (§14.4). |
| `Gmin` | — | `std::core::solve::gmin`, the shunt conductance (§14.4.7). |
| `SourceScale` | — | `std::core::solve::source_scale`, the source factor (§14.4.7). |
| `IsStatic` | — | `std::core::solve::is_static`, whether the solve is an equilibrium solve (§11.1.1). |
| `CoreAnalog` | — | `std::core::analog`, the namespace of the functions allowed in `analog` alone (§14.2.1, §14.3.1). |
| `Ddx` | — | `std::core::analog::ddx`, the partial derivative (§14.2). |
| `AcStim` | — | `std::core::analog::ac_stim`, the small-signal stimulus (§14.3). |
| `Range` | — | `std::sequences::Range`, the type of a range expression (§1.5.11, H.6). |
| `FloatAbs` … `BoolThenSome` | — | The intrinsic methods of `std/numbers.msl`, one variant per declaration (`FloatSqrt` is `std::numbers::Float::sqrt`, `SignedAbs` is `std::numbers::Int::abs`): the methods of Appendix H.1 to H.3, each lowered through `IntrinsicBinding` (`types/callee.rs`). |
| `OptionIsSome` … `IteratorAll` | — | The intrinsic methods of `std/option.msl` and `std/sequences.msl`, one variant per declaration (`OptionMap` is `std::option::Option::map`, `ArrayLen` is `std::sequences::[T; N]::len`): the methods of Appendix H.4 to H.7, each lowered through `IntrinsicBinding`. |
| `Iterator` | — | `std::sequences::Iterator`, the type of an iterator (H.7). |

### `LanguageItems`

*struct* in `src/pom/language_items.rs`.

The declarations of the language items of one design, found once from `std`'s own files. A `std` written for a test may declare only some: an absent item is reported as `P0004` where the compiler needs it, never replaced by a fallback.

| Method | Meaning |
| --- | --- |
| `declaration(item)` | The `DeclarationId` of `item`, `None` when `std` does not declare it. |
| `item(declaration)` | The language item `declaration` is, `None` for any other declaration. |
| `resolved(resolution)` | The language item a name resolved to, `None` for any other resolution. |
| `names(resolution, item)` | Whether a name resolved to the declaration of `item`. |
| `core_function(resolution)` | The core function of `std::core` a name resolved to, `None` for any other resolution. |
| `names_probe_function(resolution)` | Whether a name resolved to `potential` or `flow`. |
| `probe_role(resolution)` | The quantity a call of `potential` or `flow` reads (`QuantityRole::Potential`, `QuantityRole::Flow`), `None` for any other name. |

`Design::is_library_member(segment, item)` says whether a path segment names a member of a library trait (`T::WIDTH`), and `Design::is_library_name(name, item)` whether a method name is the name of one (`x.encode()`). `Design::core_function_class(declaration)` is the class of a core function, read from the namespace that declares it, `None` for any other declaration.

### `ItemShape`

*enum* in `src/pom/language_items.rs`.

The kind of declaration a language item is in `std`, the third column of `LanguageItem::PATHS`: a declaration of another kind at the item's path is not the item. `describes(kind)` says whether a `DeclarationKind` has the shape.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Function` | — | A `fn`, of a namespace or of a trait. |
| `Module` | — | A `module`: the core modules. |
| `Struct` | — | A `struct`. |
| `Const` | — | A `const`: an associated constant of a trait. |
| `Trait` | — | A `trait`. |
| `Enum` | — | An `enum`. |
| `Variant` | — | A variant of an `enum`. |
| `Namespace` | — | A namespace (`mod`). |
| `Method` | — | A `fn` of an inherent `impl`; its path is the namespace of the `impl`, the head of the type it is written for, then the method (`numbers::Float::sqrt`). |

### `CoreFunctionClass`

*enum* in `src/pom/language_items.rs`.

Where a core function of `std/core.msl` may be called (§14 table, "Allowed in"), read from the namespace its declaration sits in.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Constant` | — | Declared in `std::core`: constant during an analysis, allowed in every position a run evaluates (§14.4.1). |
| `Solve` | — | Declared in `std::core::solve`: reads the solve, so a call is continuous and solve-reading (§14.4.2, §3). |
| `Analog` | — | Declared in `std::core::analog`: allowed in `analog` alone (§14.2.1, §14.3.1). |

### `DeclaredStage`

*enum* in `src/pom/declared_stage.rs`.

The stage `#[stage(S)]` on an `extern "intrinsic"` item gives to its result (Appendix A.1), read from the attribute as written by `Design::declared_stage(declaration)`; nothing is stored. `DeclaredStage::named(name)` spells a stage and `reads_the_solve()` is true for `Solve`, `Continuous` and `Linearized`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Const` | — | Known at elaboration. |
| `Param` | — | Fixed once per run. |
| `Analysis` | — | Fixed by the analysis in progress. |
| `Discrete` | — | Changes at discrete events only. |
| `Solve` | — | Read from the solve. |
| `Continuous` | — | A continuous quantity. |
| `Linearized` | — | A continuous quantity with a small-signal linearization. |

### `StandardLibrary`

*struct* in `src/pom/standard_library.rs`.

The embedded standard library as a host or a test reads it. `StandardLibrary::file("std/traits.msl")` is the text of one embedded file, for a design that builds its own `std` from some of them; `StandardLibrary::paths()` is the path of every embedded file, the root first. A design reads a file of `std` only when a file it has read names its namespace (§3.6.2), so a namespace no path reaches is not in its POM.

## The built-in table

The closed table of names the language provides without a declaration.

### `BuiltinKind`

*enum* in `src/pom/builtin.rs`.

What a built-in is.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Type` | — | A primitive or built-in type. |
| `Trait` | — | A built-in bound. |
| `Method` | — | A built-in method (`changed`, `prev`, `others`, `inflow`); reached only as a member, never as a name. |
| `Node` | — | A reference node (`gnd`). |

### `BuiltinInfo`

*struct* in `src/pom/builtin.rs`.

One row of `BUILTINS`.

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `&'static str` | The spelling; `uN`, `iN` and `fN` stand for every width of the family. |
| `kind` | `BuiltinKind` | What the built-in is. |
| `role` | `BuiltinRole` | What the row is, which the readers of the table match instead of its spelling. |
| `section` | `&'static str` | The spec section that defines it. |

### `BuiltinRole`

*enum* in `src/pom/builtin.rs`.

What a row of `BUILTINS` is to the checker and the elaborator: the one place a primitive, a family, a bound, `gnd` or a carrier method is told from another. `BuiltinId::role` gives it.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `SizedUnsigned` | — | `uN`: the unsigned integer of each width 1 to 128. |
| `SizedSigned` | — | `iN`: the signed integer of each width 1 to 128. |
| `SizedFloat` | — | `fN`: the float of width 16, 32, 64 or 128. |
| `Bool` | — | `bool`. |
| `Usize` | — | `usize`, `UInt<64>` (§1 Resolution). |
| `Isize` | — | `isize`, `Int<64>` (§1 Resolution). |
| `UnsignedFamily` | — | `UInt`, written with its width: `UInt<N>`. |
| `SignedFamily` | — | `Int`, written with its width: `Int<N>`. |
| `FloatFamily` | — | `Float`, written with its width: `Float<N>`. |
| `Event` | — | `Event` (§13). |
| `Str` | — | `str` (§1.2.9). |
| `NatureBound` | — | The bound `Nature` (§4). |
| `FnBound` | — | The bound `Fn` (§3). |
| `Ground` | — | `gnd` (§6). |
| `Carrier` | `CarrierMethod` | A method of a carrier. |

### `NumberFamily`

*enum* in `src/pom/builtin.rs`.

A family of number types written with its width as a generic argument (§1). `BuiltinId::number_family` gives it for the rows `UInt`, `Int` and `Float`; `name()` is its spelling.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Unsigned` | — | `UInt<N>`, the unsigned integers. |
| `Signed` | — | `Int<N>`, the signed integers. |
| `Float` | — | `Float<N>`, the IEEE 754 floats. |

### `CarrierMethod`

*enum* in `src/pom/builtin.rs`.

The four methods of a carrier that stay rows of `BUILTINS` (`std/lib.msl`, `Kept S13`). `BuiltinId::carrier_method` gives it for those rows.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Changed` | — | `changed`, §14.9. |
| `Previous` | — | `prev`, §14.12. |
| `Others` | — | `others`, §14.12. |
| `Inflow` | — | `inflow`, §14.1. |

### `BuiltinId`

*struct* in `src/pom/builtin.rs`.

An entry of the built-in table. The low byte is the row of `BUILTINS`; the high byte is the width of a `uN`, `iN` or `fN` type (0 otherwise).

| Field | Type | Meaning |
| --- | --- | --- |
| `0` | `u16` | The row index. |

## Handles

The reflection handles are `Copy` views over a `&Design`: a pair of the design and one id, equal exactly when they come from the same design and name the same node. Their methods are listed in [Reflection](reflection.md); this section records only what each handle is.

### `SourceFile`

*struct* in `src/pom/reflect/body.rs`. A source file of a `Design`: its name, text and retained syntax tree.

Methods: [Reflection](reflection.md#sourcefile).

### `ReflectedExpression`

*struct* in `src/pom/reflect/body.rs`. An expression node.

Methods: [Reflection](reflection.md#expr).

### `ReflectedStatement`

*struct* in `src/pom/reflect/body.rs`. A statement node.

Methods: [Reflection](reflection.md#stmt).

### `ReflectedPattern`

*struct* in `src/pom/reflect/body.rs`. A pattern node.

Methods: [Reflection](reflection.md#pat).

### `ReflectedType`

*struct* in `src/pom/reflect/body.rs`. A type node.

Methods: [Reflection](reflection.md#type).

### `ReflectedPath`

*struct* in `src/pom/reflect/body.rs`. A path node.

Methods: [Reflection](reflection.md#path).

### `ReflectedContribution`

*struct* in `src/pom/reflect/body.rs`. `lhs +> rhs;`

Methods: [Reflection](reflection.md#contribution).

### `ReflectedCommit`

*struct* in `src/pom/reflect/body.rs`. `place <- value [after delay];`

Methods: [Reflection](reflection.md#commit).

### `ReflectedNature`

*struct* in `src/pom/reflect/nature.rs`. `nature Name { potential: .., flow: .., value: .. }`

Methods: [Reflection](reflection.md#nature).

### `ReflectedQuantity`

*struct* in `src/pom/reflect/nature.rs`. `potential: Voltage { access: v, units: "V", abstol: 1u }`

Methods: [Reflection](reflection.md#quantity).

### `ReflectedModule`

*struct* in `src/pom/reflect/module.rs`. `[extern "abi"] module Name<..>(ports) -> ret where cond { body }`

Methods: [Reflection](reflection.md#module).

### `ReflectedPort`

*struct* in `src/pom/reflect/module.rs`. One port of a module.

Methods: [Reflection](reflection.md#port).

### `ReflectedParam`

*struct* in `src/pom/reflect/module.rs`. `name: ty = default where cond;` in a module body.

Methods: [Reflection](reflection.md#param).

### `Signal`

*struct* in `src/pom/reflect/module.rs`. `signal name: ty = init;`

Methods: [Reflection](reflection.md#signal).

### `Let`

*struct* in `src/pom/reflect/module.rs`. `let pat = value;` in a module body.

Methods: [Reflection](reflection.md#let).

### `ReflectedBinding`

*struct* in `src/pom/reflect/module.rs`. One identifier a pattern introduces.

Methods: [Reflection](reflection.md#binding).

### `Definition`

*struct* in `src/pom/reflect/module.rs`. `place = value after delay;`

Methods: [Reflection](reflection.md#definition).

### `Generation`

*struct* in `src/pom/reflect/module.rs`. A generation `for` or `if` over module or digital items.

Methods: [Reflection](reflection.md#generation).

### `GenerationArm`

*struct* in `src/pom/reflect/module.rs`. One arm of a generation `if` chain.

Methods: [Reflection](reflection.md#genarm).

### `Behavior`

*struct* in `src/pom/reflect/behavior.rs`. `analog<N> for Target { .. }` or `digital for Target { .. }`

Methods: [Reflection](reflection.md#behavior).

### `ReflectedReaction`

*struct* in `src/pom/reflect/behavior.rs`. `on event { .. }`

Methods: [Reflection](reflection.md#reaction).

### `ReflectedInstance`

*struct* in `src/pom/reflect/instance.rs`. A placement: a view over a call expression classified as an instance. It is not a declaration and not a node of its own.

Methods: [Reflection](reflection.md#instance).

### `ReflectedReference`

*enum* in `src/pom/reflect/index.rs`.

A node that names a declaration: see `Reflect::references`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Path` | `(ReflectedPath<'d>)` | A path (a segment of it resolved to the declaration). |
| `Member` | `(ReflectedExpression<'d>)` | A `.name` or `.method()` expression. |

### `ReflectedWriter`

*enum* in `src/pom/reflect/index.rs`.

Something that writes a place: see `Signal::writers`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Definition` | `(Definition<'d>)` | `place = value;` in a module body. |
| `Commit` | `(ReflectedCommit<'d>)` | `place <- value;` in a reaction. |

### `Const`

*struct* in `src/pom/reflect/items.rs`. `const NAME: ty = value;`

Methods: [Reflection](reflection.md#const).

### `ReflectedFunction`

*struct* in `src/pom/reflect/items.rs`. `fn name<..>(params) -> ret where cond { body }`

Methods: [Reflection](reflection.md#function).

### `ReflectedFnParam`

*struct* in `src/pom/reflect/items.rs`. One parameter of a function.

Methods: [Reflection](reflection.md#reflectedfnparam).

### `ReflectedGenericParam`

*struct* in `src/pom/reflect/items.rs`. `<T: Bound = Default>` or `<const N: u32 = 4>`.

Methods: [Reflection](reflection.md#genericparam).

### `Struct`

*struct* in `src/pom/reflect/items.rs`. `struct S<..> { fields }`

Methods: [Reflection](reflection.md#struct).

### `ReflectedField`

*struct* in `src/pom/reflect/items.rs`. A field of a struct or of a variant.

Methods: [Reflection](reflection.md#field).

### `Enum`

*struct* in `src/pom/reflect/items.rs`. `enum E<..> { variants }`

Methods: [Reflection](reflection.md#enum).

### `ReflectedVariant`

*struct* in `src/pom/reflect/items.rs`. A variant of an enum.

Methods: [Reflection](reflection.md#variant).

### `ReflectedTrait`

*struct* in `src/pom/reflect/items.rs`. `trait Name<..>: Super { items }`

Methods: [Reflection](reflection.md#trait).

### `Impl`

*struct* in `src/pom/reflect/items.rs`. `impl<..> Trait for Type { items }`

Methods: [Reflection](reflection.md#impl).

### `Use`

*struct* in `src/pom/reflect/items.rs`. `use a::{b, c as d};`

Methods: [Reflection](reflection.md#use).

### `ImportRef`

*struct* in `src/pom/reflect/items.rs`. One flattened leaf of a `use` tree.

Methods: [Reflection](reflection.md#importref).

### `Namespace`

*struct* in `src/pom/reflect/items.rs`. A namespace: a file's top, `mod a { }` or `mod a;`.

Methods: [Reflection](reflection.md#namespace).

### `Declaration`

*struct* in `src/pom/reflect.rs`. The generic declaration handle: any kind, read through `Declaration::kind`.

Methods: [Reflection](reflection.md#decl).

### `Reflect`

*trait* in `src/pom/reflect.rs`. What every declaration handle answers. Implementors give `Reflect::declaration`; the rest are plain provided methods.

Methods: [Reflection](reflection.md#reflect).

### `ReflectedAttribute`

*struct* in `src/pom/reflect.rs`. An attribute: `#[path]`, `#[path(args)]` or `#[path = expr]`.

Methods: [Reflection](reflection.md#attr).

## Syntax types the POM re-exports

These come from the syntax tree and appear in POM payloads unchanged.

### `Literal`

*struct*. A literal with its position. Re-exported from the syntax tree (`msl::ast`).

Shape: `pub kind: LiteralKind`, `pub span: Location`.

### `LiteralKind`

*enum*. The literal forms. `Integer` keeps the text with its type suffix; `Float` keeps the SI-scaled value and the raw text (serialized as the raw text only: the value is recomputed from it on read, so `1e999` round-trips through JSON); `Str` keeps escapes unprocessed.

Shape: `Integer(String)`, `Float { value: f64, raw: String }`, `Str { text: String, raw_hash_count: Option<u8> }`, `Bool(bool)`.

### `SyntaxUnaryOperator`

*enum*. Unary operators.

Shape: `Neg`, `Not`.

### `BinaryOperator`

*enum*. Binary operators.

Shape: `Add`, `Sub`, `Mul`, `Div`, `Rem`, `BitXor`, `BitAnd`, `BitOr`, `Shl`, `Shr`, `And`, `Or`, `Eq`, `Ne`, `LessThan`, `LessEqual`, `GreaterThan`, `GreaterEqual`.

### `Direction`

*enum*. A port or field direction.

Shape: `In`, `Out`.

### `BehaviorKind`

*enum*. Which behavior block a `Behavior` is.

Shape: `Analog`, `Digital`.

### `QuantityRole`

*enum*. The role of a nature quantity (the syntax tree's `Quantity`, renamed because the handle `Quantity` takes the name).

Shape: `Potential`, `Flow`.

### `Span`

*struct*. A byte range in a file's text. `range()` gives it as `start..end`.

Shape: `pub start: usize`, `pub end: usize`.

### `Diagnostic`

*struct*. A reported problem: a stable code (`E0161`), a message, a primary label and optional secondary labels and help. Defined by the parser crate module `msl` and carried unchanged by `DesignDiagnostic`.

Shape: `code`, `message`, `primary: (Span, String)`, `secondary: Vec<(Span, String)>`, `help: Option<String>`.

