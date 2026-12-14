# Reflection

The reflection face of the POM: `Copy` handles that borrow a `Design`, and the methods that
answer questions without touching an arena or an id. This page lists every handle and every
method with its result, and gives a runnable example for each group. The storage the handles
read is in [Model](model.md).

## Conventions

* **Handles borrow the design.** A handle is a pair of `&Design` and one id: `Copy`, cheap, and
  tied to the design's lifetime (`'d` in the signatures below). It never owns data.
* **Equality** holds exactly when two handles come from the same `Design` (by address) and name
  the same node. Handles of two builds of the same text are not equal.
* **Order.** Every list is in source order. A list that says *deep* (`ReflectedModule::signals`,
  `lets`, `definitions`) includes items written inside generation; `items()` and
  `generations()` give the body as written, with a generation held as one item.
* **Options.** A method returns `Option` when the construct may be absent from the source (a
  default, a `where` clause) or when a link may be unresolved (the module of an instance).
  Methods never panic on any design, including a design of broken source.
* **Names.** `name()` is the declared identifier; it is `None` for an `impl`, a `use`, a
  behavior block, an error item and a file's root namespace.
* **Spans and text.** `span()` is a byte range of the declaring file's text; `text()` is that
  range. An item's span includes its attributes and doc comments.
* **Casts.** `Declaration::as_*` return a typed handle exactly when the kind matches. The typed handles
  are separate types: ask one for `declaration()` to get the generic `Declaration` back.

### `Design`

The entry point. Lookups, whole-design listings, files, diagnostics and the raw arenas. Every by-name lookup (`module`, `function`, `struct_named`, `nature`, `find`) prefers the root crate's declaration, else the first in crate order; every typed collection (`modules()`, `natures()`, `structs()`, `enums()`, `traits()`, `constants()`, `impls()`, `functions()`, `namespaces()`) lists the root crate only, in source order; `Crate::declarations()` and `Crate::modules()` list one crate. `declarations()` and `files()` list everything, `std` included; `std_crate().files()` gives the standard library's own files.

| Method | Returns | Meaning |
| --- | --- | --- |
| `check(&self)` | `Vec<String>` | The internal inconsistencies of the arenas, one message each; empty when the design is well formed. |
| `builder()` | `DesignBuilder` | A builder with no sources. |
| `load(root: impl Into<PathBuf>)` | `Design` | Read the tree rooted at `root` from disk: `mod b;` follows Rust's layout. An unreadable root gives an empty root and one `E0161`. |
| `load_crates(graph: CrateGraph)` | `Design` | Read every crate of the graph from disk, `std` last: each crate root and the files its `mod` items name. An unreadable root gives an empty crate and one `E0161`. |
| `from_json(text: &str)` | `Result<Design, Vec<String>>` | Read a design back from its JSON and validate it: `Err` lists the problems when the text is not a design or `check()` rejects what it holds; never panics. The derived `Deserialize` is unvalidated, so `from_json` is the entry point for text that did not come from `build`. |
| `diagnostics(&self)` | `&[DesignDiagnostic]` | Every diagnostic of the build, every diagnostic sorted by file, offset and code. |
| `expression_node(&self, id: BodyExpressionId)` | `&ExpressionNode` | The expression with this id. Ids come from this design. |
| `statement_node(&self, id: BodyStatementId)` | `&StatementNode` | The statement node with this id. |
| `pattern_node(&self, id: PatternId)` | `&PatternNode` | The pattern node with this id. |
| `type_node(&self, id: BodyTypeId)` | `&TypeNode` | The type node with this id. |
| `path_node(&self, id: PathId)` | `&PathNode` | The path node with this id. |
| `expression_count(&self)` | `usize` | The number of expression nodes. |
| `statement_count(&self)` | `usize` | The number of statement nodes. |
| `pattern_count(&self)` | `usize` | The number of pattern nodes. |
| `type_count(&self)` | `usize` | The number of type nodes. |
| `path_count(&self)` | `usize` | The number of path nodes. |
| `declaration_data(&self, id: DeclarationId)` | `&DeclarationData` | The declaration with this id. Ids come from this design. |
| `declaration_count(&self)` | `usize` | The number of declarations. |
| `dump(&self)` | `String` | One line per declaration, depth first, roots in file order: indent (two spaces per level), kind, name (`-` when none), `start..end`. |
| `files(&self)` | `Vec<SourceFile<'_>>` | Every file: the project's (the root, then loaded files), then the standard library's. |
| `expression(&self, id: BodyExpressionId)` | `ReflectedExpression<'_>` | A handle on the expression with this id. |
| `statement(&self, id: BodyStatementId)` | `ReflectedStatement<'_>` | A handle on the statement with this id. |
| `pattern(&self, id: PatternId)` | `ReflectedPattern<'_>` | A handle on the pattern with this id. |
| `value_type(&self, id: BodyTypeId)` | `ReflectedType<'_>` | A handle on the type with this id. |
| `path(&self, id: PathId)` | `ReflectedPath<'_>` | A handle on the path with this id. |
| `root(&self)` | `Declaration<'_>` | The root file's namespace. |
| `declaration(&self, id: DeclarationId)` | `Declaration<'_>` | The declaration with this id, as a handle: the way from a `PomResolution::Declaration(id)` to the declaration. Ids come from this design. |
| `declarations(&self)` | `Vec<Declaration<'_>>` | Every declaration of the design in arena (source) order, the project's files first. |
| `aliases(&self)` | `Vec<ReflectedAlias<'_>>` | Every alias of the root crate, in source order. |
| `alias(&self, name: &str)` | `Option<ReflectedAlias<'_>>` | The alias named `name`: the root crate's, else the first match in crate order. |
| `alias_target(&self, alias: DeclarationId)` | `Option<DeclarationId>` | The declaration the target of `alias` names, when name resolution linked it; `None` for a declaration that is no alias. |
| `alias_chain(&self, alias: DeclarationId)` | `Vec<DeclarationId>` | The aliases from `alias` to its module, `alias` first, each the target of the one before; it stops before an alias met a second time. |
| `alias_depends_on_itself(&self, alias: DeclarationId)` | `bool` | Whether the chain of `alias` comes back to an alias it already passed (§8.6.5, `E0381`). |
| `alias_module(&self, alias: DeclarationId)` | `Option<DeclarationId>` | The module `alias` places: the end of its chain, when every target resolved to an alias or a module and the chain does not depend on itself. |
| `alias_bindings(&self, alias: DeclarationId)` | `Vec<&BodyFieldInitializer>` | The bindings of the chain in the order they apply: the innermost alias's block first, then each alias outwards (a later binding of a param replaces an earlier one). |
| `alias_named_by(&self, expr: BodyExpressionId)` | `Option<DeclarationId>` | The alias the head of `expr` names as written: a path, a template written on one, or a call whose callee is one of these. |
| `fields_through_alias(&self, alias: Option<DeclarationId>, own: &[BodyFieldInitializer])` | `Vec<BodyFieldInitializer>` | The fields a placement or template through `alias` binds: the chain's bindings, innermost first, then `own`, a later binding of a name replacing an earlier one (§8.6.5, §8.6.6). |
| `crates(&self)` | `Vec<Crate<'_>>` | Every crate in graph order: the root crate first, `std` last. |
| `crate_named(&self, name: &str)` | `Option<Crate<'_>>` | The first crate of this name, in crate order; a dependency name is not a crate name. |
| `root_crate(&self)` | `Crate<'_>` | The crate the design was built from. |
| `std_crate(&self)` | `Crate<'_>` | The standard library. |
| `modules(&self)` | `Vec<ReflectedModule<'_>>` | Every module of the root crate, in source order. |
| `module(&self, name: &str)` | `Option<ReflectedModule<'_>>` | The module named `name`: the root crate's, else the first match in crate order. |
| `functions(&self)` | `Vec<ReflectedFunction<'_>>` | Every free function (a `fn` directly in a namespace) of the root crate, in source order. |
| `function(&self, name: &str)` | `Option<ReflectedFunction<'_>>` | The free function named `name`, project files first. |
| `structs(&self)` | `Vec<Struct<'_>>` | Every struct of the root crate, in source order. |
| `struct_named(&self, name: &str)` | `Option<Struct<'_>>` | The struct named `name`, project files first. |
| `enums(&self)` | `Vec<Enum<'_>>` | Every enum of the root crate, in source order. |
| `traits(&self)` | `Vec<ReflectedTrait<'_>>` | Every trait of the root crate, in source order. |
| `constants(&self)` | `Vec<Const<'_>>` | Every `const` item of the root crate, in source order. |
| `impls(&self)` | `Vec<Impl<'_>>` | Every `impl` block of the root crate, in source order. |
| `namespaces(&self)` | `Vec<Namespace<'_>>` | Every named namespace (`mod a { .. }` or `mod a;`) of the root crate; a file's unnamed root is not listed. |
| `natures(&self)` | `Vec<ReflectedNature<'_>>` | Every nature of the root crate, in source order. |
| `nature(&self, name: &str)` | `Option<ReflectedNature<'_>>` | The nature named `name`, project files first. |
| `find(&self, path: &str)` | `Option<Declaration<'_>>` | The declaration at a `::` path from the root, each segment a child name: `a::M` is `M` inside namespace `a`; or a name `qualified_name` printed (`a::E.A`, `impl S.X`), the first declaration with exactly it, project files first. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
mod a {
    pub nature Bit; impl Discrete<bool> for Bit {}
    pub struct P { x: f64 }
    pub fn helper() -> f64 { 1.0 }
    module M(x: Bit) { signal w: Bit; }
}
module Top() {}
"#;
let design = Design::builder().source("top.msl", src).build();
assert!(design.diagnostics().is_empty());

// Lookups by name or by `::` path from the root.
assert_eq!(design.module("M").unwrap().qualified_name(), "a::M");
assert_eq!(design.find("a::helper").unwrap().name(), Some("helper"));
assert!(design.find("a::nope").is_none());
assert_eq!(design.nature("Bit").unwrap().qualified_name(), "a::Bit");

// Whole-design listings, in source order.
assert_eq!(design.modules().len(), 2);
assert_eq!(design.functions().len(), 1);
assert_eq!(design.structs().len(), 1);
assert_eq!(design.namespaces().len(), 1);
assert_eq!(design.files().iter().filter(|f| !f.owning_crate().is_std()).count(), 1);

// A design checks itself and prints its declaration tree.
assert!(design.check().is_empty());
assert!(design.dump().starts_with("Namespace"));
```

A design is a plain value: it is `Clone`, comparable with `==`, and serializable. The retained
syntax tree is rebuilt from the text when a design is read back, so it is not part of the JSON. A float literal is serialized as its source text only (the value is recomputed on read), so a design holding `1e999` round-trips. The derived `Deserialize` checks nothing; read untrusted JSON with `Design::from_json`.

```rust
use piperine_language::pom::Design;

let design = Design::builder().source("top.msl", "module Top() {}").build();
let json = serde_json::to_string(&design).unwrap();
assert!(!json.contains("\"ast\""));
let back: Design = serde_json::from_str(&json).unwrap();
assert!(back == design);
assert_eq!(back.files()[0].ast(), design.files()[0].ast());

// `from_json` also validates.
assert!(Design::from_json(&json).is_ok());
assert!(Design::from_json("[1, 2]").is_err());
```

### `DesignBuilder`

Collects sources and builds. `build()` never fails.

| Method | Returns | Meaning |
| --- | --- | --- |
| `std_source(self, path: impl Into<String>, text: impl Into<String>)` | `Self` | A virtual file of the standard library, replacing the embedded one: the first is its root, the others are found by `mod`. The `pub` items of the namespace `prelude` of the root are visible in every file. |
| `source(self, path: impl Into<String>, text: impl Into<String>)` | `Self` | A virtual source file. The first one is the root; the others are found by the `mod` items of the files that name them. |
| `crates(self, graph: CrateGraph)` | `Self` | The crates to build, the first being the root crate. Each crate root is read from the virtual sources when any `source` was given, else from disk; a graph replaces `root_file`. An empty graph is no graph. |
| `root_file(self, path: impl Into<PathBuf>)` | `Self` | The root file, read from disk with the files its `mod` items name. A root file replaces the virtual sources. |
| `build(self)` | `Design` | Parse every file and assemble the design. Files are numbered the project's first (the root, then the files it loads), then the standard library's. A parse error never stops the build: the recovered tree is kept and each diagnostic is listed with its file. |

Sources are virtual files; the first is the root and the others are found by the `mod` items
that name them (`mod b;` loads `b.msl`, or `b/mod.msl`, beside the declaring file). The standard library is lowered after
the project and the `pub` items of its `prelude` are visible everywhere.

```rust
use piperine_language::pom::{Design, Reflect};

let design = Design::builder()
    .std_source("lib.msl", "pub mod prelude { pub nature Bit { value: bool } }")
    .source("top.msl", "mod b;\nmodule Top(p: Bit) {}")
    .source("b.msl", "pub module Inner() {}")
    .build();
assert!(design.diagnostics().is_empty());

// Files: the root, then loaded files, then the standard library's.
let names: Vec<_> = design.files().iter().map(|f| f.name().to_string()).collect();
assert_eq!(names, ["top.msl", "b.msl", "lib.msl"]);
assert!(design.files()[2].owning_crate().is_std());

// `mod b;` is a namespace whose source file was loaded.
let b = design.find("b").unwrap().as_namespace().unwrap();
assert_eq!(b.source_file().unwrap().name(), "b.msl");
assert_eq!(design.module("Inner").unwrap().qualified_name(), "b::Inner");
assert_eq!(design.module("Top").unwrap().port("p").unwrap().nature(), design.nature("Bit"));
```

A tree on disk is read with `Design::load(path)`; an unreadable root still returns a design (an
empty root and one `E0161`).

```rust
use piperine_language::pom::Design;

let design = Design::load("/definitely/not/here/top.msl");
assert_eq!(design.diagnostics().len(), 1);
assert_eq!(design.diagnostics()[0].diagnostic.code, "E0161");
assert!(design.modules().is_empty());
```

### `SourceFile`

One source file: its text, the syntax tree the parser returned, and the tree rebuilt from the POM.

| Method | Returns | Meaning |
| --- | --- | --- |
| `to_ast(self)` | `ast::File` | The syntax tree of this file, rebuilt from the declaration tree and the body arenas, spans included. |
| `id(self)` | `FileId` | The id of the file. |
| `name(self)` | `&'d str` | The name it was registered under, or its file name on disk. |
| `path(self)` | `Option<&'d FsPath>` | The path it was read from, virtual or on disk. |
| `text(self)` | `&'d str` | The text of the file, verbatim. |
| `ast(self)` | `&'d ast::File` | The syntax tree the parser returned, errors recovered. |
| `owning_crate(self)` | `Crate<'d>` | The crate the file belongs to. |

```rust
use piperine_language::pom::Design;

let src = "//! file docs\nmodule Top() {}\n";
let design = Design::builder().source("top.msl", src).build();
let file = &design.files()[0];
assert_eq!(file.name(), "top.msl");
assert_eq!(file.text(), src);
assert!(!file.owning_crate().is_std());

// The POM is lossless: the syntax tree rebuilt from it equals the one the parser returned.
assert_eq!(file.to_ast(), *file.ast());
```

### `Crate`

A crate of the design: the root crate, a dependency, or `std`. A design always holds its root crate first and `std` last.

| Method | Returns | Meaning |
| --- | --- | --- |
| `id(self)` | `CrateId` | The id of the crate. |
| `name(self)` | `&'d str` | The crate's name: its name in the graph, the stem of the root file (every other character `_`, a `_` before a digit) for a design built from one root file, `std` for the standard library. |
| `root(self)` | `Namespace<'d>` | The root namespace: the namespace of the root file. |
| `files(self)` | `Vec<SourceFile<'d>>` | Every file of the crate: its root file, then the files its `mod` items load. |
| `dependencies(self)` | `Vec<(&'d str, Crate<'d>)>` | The declared dependencies in declaration order, each as the name this crate gives it and the crate it names; `std` is implicit and not listed. |
| `dependency(self, name: &str)` | `Option<Crate<'d>>` | The crate this one reaches under that dependency name. |
| `declarations(self)` | `Vec<Declaration<'d>>` | Every declaration of this crate, in source order. |
| `modules(self)` | `Vec<ReflectedModule<'d>>` | Every module of this crate, in source order. |
| `find(self, path: &str)` | `Option<Declaration<'d>>` | The declaration at a `::` path from this crate's root, at the text `qualified_name()` prints for a declaration of this crate, or a method of an inherent `impl` at `namespace::Type::method` (`numbers::Float::sqrt`, the `sqrt` of `impl<const N: usize> Float<N>`). |
| `is_root(self)` | `bool` | Whether this is the crate the design was built from. |
| `is_std(self)` | `bool` | Whether this is the standard library. |

```rust
use piperine_language::pom::Design;

let design = Design::builder().source("top.msl", "mod b;").source("b.msl", "").build();
assert_eq!(design.root_crate().name(), "top");
assert_eq!(design.root_crate().files().len(), 2);
assert_eq!(design.crates().last().unwrap().name(), "std");
```

### `Reflect`

The trait every declaration handle implements. Only `declaration()` is required; everything else is provided.

| Method | Returns | Meaning |
| --- | --- | --- |
| `declaration(self)` | `Declaration<'d>` | The generic handle; the one method an implementor provides. |
| `name(self)` | `Option<&'d str>` | The declared name; none for an `impl`, a `use`, a behavior block, an error item or a file's root namespace. |
| `span(self)` | `Span` | The range of the whole declaration (an item's span includes its attributes and docs). |
| `file(self)` | `SourceFile<'d>` | The file the declaration is written in. |
| `owning_crate(self)` | `Crate<'d>` | The crate the declaration is written in. |
| `text(self)` | `&'d str` | The authored text of the declaration. |
| `docs(self)` | `&'d [Doc]` | The doc comments in order, one per comment. On a file's root namespace these are the file's `//!` comments. |
| `attributes(self)` | `Vec<ReflectedAttribute<'d>>` | The attributes in order. |
| `attribute(self, name: &str)` | `Option<ReflectedAttribute<'d>>` | The first attribute whose path is written `name`. |
| `is_pub(self)` | `bool` | Whether the item is written `pub`. |
| `module(self)` | `Option<ReflectedModule<'d>>` | The module this declaration belongs to: itself for a module, else the nearest enclosing module (through generation). None outside any module, and for a `signal` written outside a module body (the parser reported it). |
| `declared_in(self)` | `Option<Declaration<'d>>` | The declaration that lexically contains this one; none for a file's root namespace. |
| `expressions(self)` | `Vec<ReflectedExpression<'d>>` | Every expression of the declaration's own body in pre-order source order, each followed by its descendants; none that belongs to a nested item. A function lists its body, a module its lets, signal initializers, definitions, generation conditions and result, a behavior block its statements, a reaction its event and body; a `const`, `signal`, `let` or definition its value; every other kind nothing. |
| `references(self)` | `Vec<ReflectedReference<'d>>` | Every path with a segment, every member expression and every identifier pattern that resolved to this declaration, in source order. |
| `qualified_name(self)` | `String` | The namespace path joined by `::`, then the member chain joined by `.`: signal `w` of module `M` in `mod a` is `a::M.w`. An `impl` adds its header (`impl S`, `impl Tr for S`) and a behavior block its own (`analog for M`), so their items do not share a name with another impl's or the module's: `impl Tr for S.X`, `analog for M.z`. A generation, a `use` and a file's root namespace add no segment. |

Every declaration handle (`ReflectedModule`, `ReflectedPort`, `Signal`, ..., and the generic `Declaration`) implements
`Reflect`, so these methods are available on all of them.

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
mod a {
    /// A cell.
    #[derive(Repr)]
    pub module Cell(p: Bit) {
        pub signal q: Bit;
    }
}
"#;
let design = Design::builder().source("top.msl", src).build();
let cell = design.module("Cell").unwrap();
let q = cell.signal("q").unwrap();

assert_eq!(cell.name(), Some("Cell"));
assert!(cell.is_pub() && q.is_pub());
assert_eq!(cell.docs()[0].text.trim(), "A cell.");
assert_eq!(cell.attribute("derive").unwrap().paths()[0].text(), "Repr");

// Where a declaration lives, and its qualified name.
assert_eq!(q.declared_in().unwrap().name(), Some("Cell"));
assert_eq!(q.module(), Some(cell));
assert_eq!(q.qualified_name(), "a::Cell.q");
assert_eq!(q.text(), "pub signal q: Bit;");
assert_eq!(q.file().name(), "top.msl");
```

### `Declaration`

The generic declaration handle, over any kind. The `as_*` casts return the typed handle exactly when the kind matches.

| Method | Returns | Meaning |
| --- | --- | --- |
| `as_nature(self)` | `Option<ReflectedNature<'d>>` | The declaration as a `ReflectedNature` handle when its kind matches; none otherwise. |
| `as_quantity(self)` | `Option<ReflectedQuantity<'d>>` | The declaration as a `ReflectedQuantity` handle when its kind matches; none otherwise. |
| `as_module(self)` | `Option<ReflectedModule<'d>>` | The declaration as a `ReflectedModule` handle when its kind matches; none otherwise. |
| `as_alias(self)` | `Option<ReflectedAlias<'d>>` | The declaration as a `ReflectedAlias` handle when its kind matches; none otherwise. |
| `as_port(self)` | `Option<ReflectedPort<'d>>` | The declaration as a `ReflectedPort` handle when its kind matches; none otherwise. |
| `as_param(self)` | `Option<ReflectedParam<'d>>` | The declaration as a `ReflectedParam` handle when its kind matches; none otherwise. |
| `as_signal(self)` | `Option<Signal<'d>>` | The declaration as a `Signal` handle when its kind matches; none otherwise. |
| `as_let(self)` | `Option<Let<'d>>` | The declaration as a `Let` handle when its kind matches; none otherwise. |
| `as_binding(self)` | `Option<ReflectedBinding<'d>>` | The declaration as a `ReflectedBinding` handle when its kind matches; none otherwise. |
| `as_definition(self)` | `Option<Definition<'d>>` | The declaration as a `Definition` handle when its kind matches; none otherwise. |
| `as_generation(self)` | `Option<Generation<'d>>` | The declaration as a `Generation` handle when its kind matches; none otherwise. |
| `as_behavior(self)` | `Option<Behavior<'d>>` | The declaration as a `Behavior` handle when its kind matches; none otherwise. |
| `as_reaction(self)` | `Option<ReflectedReaction<'d>>` | The declaration as a `ReflectedReaction` handle when its kind matches; none otherwise. |
| `as_const(self)` | `Option<Const<'d>>` | The declaration as a `Const` handle when its kind matches; none otherwise. |
| `as_function(self)` | `Option<ReflectedFunction<'d>>` | The declaration as a `ReflectedFunction` handle when its kind matches; none otherwise. |
| `as_fn_param(self)` | `Option<ReflectedFnParam<'d>>` | The declaration as a `ReflectedFnParam` handle when its kind matches; none otherwise. |
| `as_generic_param(self)` | `Option<ReflectedGenericParam<'d>>` | The declaration as a `ReflectedGenericParam` handle when its kind matches; none otherwise. |
| `as_struct(self)` | `Option<Struct<'d>>` | The declaration as a `Struct` handle when its kind matches; none otherwise. |
| `as_field(self)` | `Option<ReflectedField<'d>>` | The declaration as a `ReflectedField` handle when its kind matches; none otherwise. |
| `as_enum(self)` | `Option<Enum<'d>>` | The declaration as a `Enum` handle when its kind matches; none otherwise. |
| `as_variant(self)` | `Option<ReflectedVariant<'d>>` | The declaration as a `ReflectedVariant` handle when its kind matches; none otherwise. |
| `as_trait(self)` | `Option<ReflectedTrait<'d>>` | The declaration as a `ReflectedTrait` handle when its kind matches; none otherwise. |
| `as_impl(self)` | `Option<Impl<'d>>` | The declaration as a `Impl` handle when its kind matches; none otherwise. |
| `as_use(self)` | `Option<Use<'d>>` | The declaration as a `Use` handle when its kind matches; none otherwise. |
| `as_namespace(self)` | `Option<Namespace<'d>>` | The declaration as a `Namespace` handle when its kind matches; none otherwise. |
| `id(self)` | `DeclarationId` | The id of the node in its arena. |
| `design(self)` | `&'d Design` | The design the handle borrows. |
| `data(self)` | `&'d DeclarationData` | The raw storage of this declaration. |
| `kind(self)` | `&'d DeclarationKind` | The kind and payload of the declaration. |
| `children(self)` | `Vec<Declaration<'d>>` | The declarations lexically inside this one, at the first level, in source order. |

`Declaration` is the generic handle. Every typed handle is one `as_*` away, and the cast succeeds
only when the kind matches. `children()` is the authored tree, one level.

```rust
use piperine_language::pom::{Design, Reflect};

let design = Design::builder()
    .source("top.msl", "nature Bit; impl Discrete<bool> for Bit {}\nmodule Top(p: Bit) { signal s: Bit; }")
    .build();
let top = design.find("Top").unwrap();
assert!(top.as_module().is_some());
assert!(top.as_signal().is_none());
let kinds: Vec<_> = top.children().iter().map(|c| c.kind().label()).collect();
assert_eq!(kinds, ["Port", "Signal"]);

// The root is the file's namespace; `id()` is stable for the life of the design.
assert!(design.root().as_namespace().is_some());
assert_eq!(top.design().declaration_data(top.id()).name.as_ref().unwrap().text, "Top");
```

### `ReflectedAttribute`

One attribute: `#[path]`, `#[path(args)]` or `#[path = expr]`.

| Method | Returns | Meaning |
| --- | --- | --- |
| `node(self)` | `&'d AttributeNode` | The raw attribute node. |
| `name(self)` | `String` | The path as written, segments joined by `::`. |
| `path(self)` | `ReflectedPath<'d>` | The attribute's path node; its resolution stays `Unresolved`. |
| `span(self)` | `Span` | The byte range of the attribute. |
| `text(self)` | `&'d str` | The authored text, `#[...]` included. |
| `input(self)` | `&'d AttributeInputNode` | The raw arguments of the attribute. |
| `value(self)` | `Option<ReflectedExpression<'d>>` | The `= expr` value of `#[path = expr]`. |
| `positional(self)` | `Vec<&'d Literal>` | The literal arguments written without a name, in order. |
| `paths(self)` | `Vec<ReflectedPath<'d>>` | The path arguments, as in `#[derive(Repr, Clone)]`, in order. |
| `named(self, name: &str)` | `Option<&'d Literal>` | The value of the argument `name = lit`. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
#[link("x.osdi", model = "bsim4")]
#[derive(Repr, Clone)]
#[doc = "hello"]
extern "osdi" module Dev() {}
"#;
let design = Design::builder().source("top.msl", src).build();
let dev = design.module("Dev").unwrap();
let attributes = dev.attributes();
assert_eq!(attributes.len(), 3);

let link = dev.attribute("link").unwrap();
assert_eq!(link.name(), "link");
assert_eq!(link.positional().len(), 1);          // "x.osdi"
assert!(link.named("model").is_some());          // model = "bsim4"
assert_eq!(link.text(), "#[link(\"x.osdi\", model = \"bsim4\")]");

let paths: Vec<_> = dev.attribute("derive").unwrap().paths().iter().map(|p| p.text()).collect();
assert_eq!(paths, ["Repr", "Clone"]);
assert_eq!(dev.attribute("doc").unwrap().value().unwrap().text(), "\"hello\"");
assert!(dev.is_extern());
assert_eq!(dev.abi(), Some("osdi"));
```

### `Namespace`

A namespace: a file's top, `mod a { }` or `mod a;`.

| Method | Returns | Meaning |
| --- | --- | --- |
| `origin(self)` | `&'d NamespaceOrigin` | Whether it is a file root, an inline `mod`, or an external `mod a;` and the file loaded. |
| `items(self)` | `Vec<Declaration<'d>>` | Every declaration directly inside, in source order. |
| `submodules(self)` | `Vec<Namespace<'d>>` | The namespaces directly inside, in source order. |
| `source_file(self)` | `Option<SourceFile<'d>>` | The file this namespace is the top of: a file's root namespace, or the file `mod a;` loaded. None for an inline module and for a `mod a;` whose file was not loaded. |

```rust
use piperine_language::pom::{Design, NamespaceOrigin, Reflect};

let src = r#"
mod a { pub fn f() -> f64 { 1.0 } mod b {} }
use a::f;
"#;
let design = Design::builder().source("top.msl", src).build();
let a = design.find("a").unwrap().as_namespace().unwrap();
assert_eq!(*a.origin(), NamespaceOrigin::Inline);
assert_eq!(a.items().len(), 2);
assert_eq!(a.submodules().len(), 1);
assert!(a.source_file().is_none());               // an inline module has no file of its own

let root = design.root().as_namespace().unwrap();
assert_eq!(*root.origin(), NamespaceOrigin::Root);
assert!(root.source_file().is_some());
```

### `Use`

`use a::{b, c as d};`

| Method | Returns | Meaning |
| --- | --- | --- |
| `tree(self)` | `&'d UseTreeNode` | The tree as written. |
| `imports(self)` | `Vec<ImportRef<'d>>` | One entry per leaf, in source order. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = "mod a { pub fn f() {} pub fn g() {} }\nuse a::{f, g as h};\n";
let design = Design::builder().source("top.msl", src).build();
let u = design.root().children().into_iter().find_map(|d| d.as_use()).unwrap();
let imports = u.imports();
assert_eq!(imports.len(), 2);
assert_eq!(imports[0].path.segments().last().unwrap().name.text, "f");
assert_eq!(imports[1].alias, Some("h"));
assert!(!imports[0].glob);
```

### `Const`

`const NAME: ty = value;`

| Method | Returns | Meaning |
| --- | --- | --- |
| `value_type(self)` | `ReflectedType<'d>` | The declared type. |
| `value(self)` | `Option<ReflectedExpression<'d>>` | The value expression; none for a trait's constant declaration. |

### `ReflectedFunction`

`fn name<..>(params) -> ret where cond { body }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `is_const(self)` | `bool` | Whether the function is `const`. |
| `abi(self)` | `Option<&'d str>` | The ABI string of `extern "C" fn`, without quotes. |
| `is_intrinsic(self)` | `bool` | Whether the ABI is `"intrinsic"`: an `extern "intrinsic" fn` the engine implements, declared only in the crate `std`. |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The generic parameters of the function. |
| `params(self)` | `Vec<ReflectedFnParam<'d>>` | The parameters in source order; a method's `self` comes first. |
| `return_type(self)` | `Option<ReflectedType<'d>>` | The `-> ty` return type. |
| `where_clause(self)` | `Option<ReflectedExpression<'d>>` | The `where` condition. |
| `body(self)` | `Option<ReflectedBlock<'d>>` | The body block; none for a declaration ending in `;`. The raw block is `ReflectedBlock::node()`. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
const fn twice<T>(x: f64, y: f64) -> f64 where x > 0.0 { x + y }
fn declared(self);
"#;
let design = Design::builder().source("top.msl", src).build();
let f = design.functions()[0];
assert_eq!(f.name(), Some("twice"));
assert!(f.is_const());
assert_eq!(f.generics().len(), 1);
assert_eq!(f.params().len(), 2);
assert_eq!(f.params()[0].name(), Some("x"));
assert_eq!(f.return_type().unwrap().text(), "f64");
assert!(f.where_clause().is_some());
assert!(f.body().is_some());
// A declaration ending in `;` has no body, and `self` is a parameter.
let g = design.functions()[1];
assert!(g.body().is_none());
assert!(g.params()[0].is_self());
```

### `ReflectedFnParam`

One parameter of a function.

| Method | Returns | Meaning |
| --- | --- | --- |
| `is_self(self)` | `bool` | Whether the parameter is `self`. |
| `value_type(self)` | `Option<ReflectedType<'d>>` | The declared type; none for `self` and for a malformed parameter. |

### `ReflectedGenericParam`

`<T: Bound = Default>` or `<const N: u32 = 4>`.

| Method | Returns | Meaning |
| --- | --- | --- |
| `is_const(self)` | `bool` | Whether it is `const`. |
| `bounds(self)` | `Vec<ReflectedPath<'d>>` | The bounds of a type parameter, in source order. |
| `const_type(self)` | `Option<ReflectedType<'d>>` | The type of a const parameter. |
| `default_value(self)` | `Option<ReflectedExpression<'d>>` | The default of a const parameter. |

### `Struct`

`struct S<..> { fields }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `form(self)` | `DeclaredFieldsForm` | Named, tuple or unit, as written. |
| `is_intrinsic(self)` | `bool` | Whether the struct is `extern "intrinsic"`: a type of `std` whose layout the core provides (`Range`, `Iterator`). |
| `bundle(self)` | `Option<bool>` | Whether the struct is a bundle; none until classification. |
| `is_bundle(self)` | `bool` | Whether a field is a carrier, an array of carriers or a bundle. |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The generic parameters of the struct. |
| `fields(self)` | `Vec<ReflectedField<'d>>` | The fields in source order. |
| `impls(self)` | `Vec<Impl<'d>>` | The `impl` blocks written for this struct, inherent and trait impls, in source order. |
| `method(self, name: &str)` | `Option<ReflectedFunction<'d>>` | The function called `name` in one of `impls()`. |

A struct whose field is a carrier (a nature, an array of one, or another bundle) is a *bundle*;
the classification is written into `bundle()` after name resolution.

```rust
use piperine_language::pom::{Design, DeclaredFieldsForm, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
struct Point { x: f64, y: f64 }
struct Bus { valid: Bit, data: [Bit; 4] }
struct Pair(f64, f64);
"#;
let design = Design::builder().source("top.msl", src).build();
let structs = design.structs();
let (point, bus, pair) = (structs[0], structs[1], structs[2]);
assert_eq!(point.form(), DeclaredFieldsForm::Named);
assert_eq!(pair.form(), DeclaredFieldsForm::Tuple);
assert_eq!(point.fields().len(), 2);
assert_eq!(point.bundle(), Some(false));
assert!(bus.is_bundle());
assert_eq!(bus.fields()[1].value_type().text(), "[Bit; 4]");
```

### `ReflectedField`

A field of a struct or of a variant.

| Method | Returns | Meaning |
| --- | --- | --- |
| `direction(self)` | `Option<Direction>` | The direction word written before the name. |
| `value_type(self)` | `ReflectedType<'d>` | The declared type. |
| `initial_value(self)` | `Option<ReflectedExpression<'d>>` | The initial value written after the type, `= value`. |

### `Enum`

`enum E<..> { variants }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The generic parameters of the enum. |
| `variants(self)` | `Vec<ReflectedVariant<'d>>` | The variants in source order. |
| `impls(self)` | `Vec<Impl<'d>>` | The `impl` blocks written for this enum, inherent and trait impls, in source order. |
| `method(self, name: &str)` | `Option<ReflectedFunction<'d>>` | The function called `name` in one of `impls()`. |

```rust
use piperine_language::pom::{Design, DeclaredFieldsForm, Reflect};

let src = "enum Logic { L = 0, H = 1, Pair(f64, f64), Named { a: f64 } }";
let design = Design::builder().source("top.msl", src).build();
let e = design.root().children()[0].as_enum().unwrap();
let variants = e.variants();
assert_eq!(variants.len(), 4);
assert_eq!(variants[0].discriminant().unwrap().text(), "0");
assert_eq!(variants[2].form(), DeclaredFieldsForm::Tuple);
assert_eq!(variants[3].fields()[0].name(), Some("a"));
```

### `ReflectedVariant`

A variant of an enum.

| Method | Returns | Meaning |
| --- | --- | --- |
| `form(self)` | `DeclaredFieldsForm` | How the variant lists its fields. |
| `fields(self)` | `Vec<ReflectedField<'d>>` | The fields of the variant, in source order. |
| `discriminant(self)` | `Option<ReflectedExpression<'d>>` | The `= value` after the variant. |

### `ReflectedTrait`

`trait Name<..>: Super { items }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The generic parameters of the trait. |
| `impls(self)` | `Vec<Impl<'d>>` | The `impl Trait for Type` blocks of this trait (its implementors), in source order. |
| `abi(self)` | `Option<&'d str>` | The ABI string of `extern "intrinsic" trait`, without quotes; none for a plain trait. |
| `is_intrinsic(self)` | `bool` | Whether the trait is `extern "intrinsic"`: a trait of `std` the core provides. |
| `supertraits(self)` | `Vec<ReflectedPath<'d>>` | The `: Super` bounds, as paths. |
| `items(self)` | `Vec<Declaration<'d>>` | The functions and constants, in source order. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
trait Shape: Clone { fn area(self) -> f64; const SIDES: u32; }
struct Sq { s: f64 }
impl Shape for Sq { fn area(self) -> f64 { 1.0 } const SIDES: u32 = 4; }
"#;
let design = Design::builder().source("top.msl", src).build();
let kids = design.root().children();
let tr = kids[0].as_trait().unwrap();
assert_eq!(tr.supertraits().len(), 1);
assert_eq!(tr.items().len(), 2);
let im = kids[2].as_impl().unwrap();
assert_eq!(im.trait_path().unwrap().text(), "Shape");
assert_eq!(im.self_value_type().text(), "Sq");
assert_eq!(im.items().len(), 2);
assert!(kids[2].as_trait().is_none());
```

### `Impl`

`impl<..> Trait for Type { items }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The generic parameters of the impl. |
| `trait_path(self)` | `Option<ReflectedPath<'d>>` | The trait of `impl Trait for Type`; none for an inherent impl. |
| `self_value_type(self)` | `ReflectedType<'d>` | The type the impl is for. |
| `items(self)` | `Vec<Declaration<'d>>` | The functions and constants, in source order. |

### `ReflectedNature`

`nature Name { potential: .., flow: .., value: .. }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `kind(self)` | `NatureKind` | `Conservative`, `SignalFlow`, `Discrete` or `Invalid`, by the fields declared. A discrete nature is resolved when an `impl Resolve<X, V>` is written for it (`impls`). |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The generic parameters of the nature. |
| `quantities(self)` | `Vec<ReflectedQuantity<'d>>` | The quantities in source order, repeated ones included. |
| `potential(self)` | `Option<ReflectedQuantity<'d>>` | The first `potential` quantity. |
| `flow(self)` | `Option<ReflectedQuantity<'d>>` | The first `flow` quantity. |
| `impls(self)` | `Vec<Impl<'d>>` | The `impl` blocks written for this nature, in source order. |
| `value_type(self)` | `Option<ReflectedType<'d>>` | The type of the first `value: T` field. |

```rust
use piperine_language::pom::{Design, NatureKind, QuantityRole, Reflect};

let src = r#"
nature Electrical {
    potential: Voltage { access: v, units: "V", abstol: 1u },
    flow:      Current { access: i, units: "A", abstol: 1p },
}
nature Bit { value: bool }
nature Wire { value: bool }
impl Resolve<bool> for Wire { fn resolve<const N: usize>(d: [bool; N]) -> bool { false } }
nature Sig { potential: Level { access: lvl, units: "1", abstol: 1u } }
"#;
let design = Design::builder().source("top.msl", src).build();
let e = design.nature("Electrical").unwrap();
assert_eq!(e.kind(), NatureKind::Conservative);
assert_eq!(e.quantities().len(), 2);
let v = e.potential().unwrap();
assert_eq!(v.name(), Some("Voltage"));
assert_eq!(v.role(), QuantityRole::Potential);
assert_eq!(v.access().unwrap().text(), "v");
assert_eq!(v.units().unwrap().text(), "\"V\"");
assert_eq!(e.flow().unwrap().name(), Some("Current"));

assert_eq!(design.nature("Bit").unwrap().kind(), NatureKind::Discrete);
assert_eq!(design.nature("Bit").unwrap().value_type().unwrap().text(), "bool");
assert_eq!(design.nature("Wire").unwrap().kind(), NatureKind::Discrete);
assert_eq!(design.nature("Wire").unwrap().impls().len(), 1);
assert_eq!(design.nature("Sig").unwrap().kind(), NatureKind::SignalFlow);
```

### `ReflectedQuantity`

`potential: Voltage { access: v, units: "V", abstol: 1u }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `role(self)` | `QuantityRole` | `Potential` or `Flow`. |
| `access(self)` | `Option<ReflectedExpression<'d>>` | The `access: v` attribute: the name of the access function. |
| `units(self)` | `Option<ReflectedExpression<'d>>` | The `units:` attribute. |
| `abstol(self)` | `Option<ReflectedExpression<'d>>` | The `abstol:` attribute. |

### `ReflectedAlias`

`alias Name<..> = Target { bindings };` (§8.6): an item as written. Its target is a module or another alias; the walk to the module goes through the targets one at a time, and nothing of the target is copied into the alias.

| Method | Returns | Meaning |
| --- | --- | --- |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The alias's generic parameters in declaration order. |
| `target_path(self)` | `ReflectedPath<'d>` | The target path as written, with its generic arguments. |
| `target(self)` | `Option<Declaration<'d>>` | The declaration the target names, when name resolution linked it: a module or another alias. |
| `bindings(self)` | `Vec<FieldBinding<'d>>` | The bindings of its own block as written, in order; an alias of an alias does not repeat its target's. |
| `chain(self)` | `Vec<ReflectedAlias<'d>>` | This alias and each alias its target reaches, this one first; it stops at the first target that is no alias and before an alias met twice. |
| `module(self)` | `Option<ReflectedModule<'d>>` | The module the alias places: the end of its chain, when every target resolved and the chain does not depend on itself. |

### `ReflectedModule`

`[extern "abi"] module Name<..>(ports) -> ret where cond { body }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `generics(self)` | `Vec<ReflectedGenericParam<'d>>` | The generic parameters of the head. |
| `behaviors(self)` | `Vec<Behavior<'d>>` | The behavior blocks of this module (in its file), in source order. |
| `instances(self)` | `Vec<ReflectedInstance<'d>>` | Every instance placed by this module's body and blocks, in source order: named ones written as `let name = Callee(..)` and anonymous ones (a built-in or declared module called in a block). Generation is not unrolled: an instance in a loop body is listed once. |
| `instance(self, name: &str)` | `Option<ReflectedInstance<'d>>` | The instance named `name` by its `let`. |
| `analog_blocks(self)` | `Vec<Behavior<'d>>` | The `analog` blocks of this module, in source order. |
| `digital_blocks(self)` | `Vec<Behavior<'d>>` | The `digital` blocks of this module, in source order. |
| `ports(self)` | `Vec<ReflectedPort<'d>>` | The ports in source order. |
| `port(self, name: &str)` | `Option<ReflectedPort<'d>>` | The port named `name`. |
| `items(self)` | `Vec<Declaration<'d>>` | The body's items in source order, generation held as one item. |
| `params(self)` | `Vec<ReflectedParam<'d>>` | The params in source order. |
| `param(self, name: &str)` | `Option<ReflectedParam<'d>>` | The param named `name`. |
| `signals(self)` | `Vec<Signal<'d>>` | The signals in source order, including those written inside generation. |
| `signal(self, name: &str)` | `Option<Signal<'d>>` | The signal named `name`. |
| `lets(self)` | `Vec<Let<'d>>` | The `let` items in source order, including those inside generation. |
| `named(self, name: &str)` | `Option<ReflectedBinding<'d>>` | The named expression `name` introduced by a body `let`. |
| `definitions(self)` | `Vec<Definition<'d>>` | The definitions in source order, including those inside generation. |
| `generations(self)` | `Vec<Generation<'d>>` | The generation items written directly in the body. |
| `member(self, name: &str)` | `Option<Declaration<'d>>` | What the name `name` denotes in the module: a port, param, signal or `let`-named expression, as a declaration. |
| `result(self)` | `Option<ReflectedExpression<'d>>` | The trailing expression: the module's result. |
| `result_type(self)` | `Option<ReflectedType<'d>>` | The `-> T` type. |
| `where_clause(self)` | `Option<ReflectedExpression<'d>>` | The `where` condition of the head. |
| `is_extern(self)` | `bool` | Whether the module is written `extern "abi"`. |
| `abi(self)` | `Option<&'d str>` | The ABI string of `extern "abi" module`, without quotes. |
| `is_intrinsic(self)` | `bool` | Whether the module is `extern "intrinsic"`: a core module of `std` whose body the simulator provides (`ddt`, `cross`). |
| `instantiated_by(self)` | `Vec<ReflectedInstance<'d>>` | Every instance, in the whole design, whose `module()` is this module, in source order. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module Cell(p: Bit) {}
module Top(in a: Bit, out y: Bit, g: f64 = 1.0) -> f64 where g > 0.0 {
    gain: f64 = 2.0;
    signal s: Bit;
    let u = Cell(s);
    y = a;
    if true { signal t: Bit; }
    g
}
"#;
let design = Design::builder().source("top.msl", src).build();
let top = design.module("Top").unwrap();

// Head: ports in order, the result type, the `where` condition.
assert_eq!(top.ports().len(), 3);
assert_eq!(top.port("y").unwrap().index(), 1);
assert_eq!(top.result_type().unwrap().text(), "f64");
assert!(top.where_clause().is_some());
assert_eq!(top.result().unwrap().text(), "g");

// Body: params, signals, lets, definitions. The listings are deep: they include the
// items written inside generation (`t` is inside the `if`).
assert_eq!(top.params().len(), 1);
assert_eq!(top.param("gain").unwrap().default().unwrap().text(), "2.0");
let signals: Vec<_> = top.signals().iter().map(|s| s.name().unwrap()).collect();
assert_eq!(signals, ["s", "t"]);
assert_eq!(top.lets().len(), 1);
assert_eq!(top.definitions().len(), 1);

// `items()` is the body as written; a generation is one item.
assert_eq!(top.items().len(), 5);
assert_eq!(top.generations().len(), 1);
assert!(top.signal("t").unwrap().generation().is_some());

// `member(name)` finds any named thing the module declares.
assert!(top.member("a").unwrap().as_port().is_some());
assert!(top.member("s").unwrap().as_signal().is_some());
assert!(top.member("u").unwrap().as_binding().is_some());

// A named `let` introduces a binding, and a call of a module is an instance.
assert_eq!(top.named("u").unwrap().instance().unwrap().module(), design.module("Cell"));
assert_eq!(top.instances().len(), 1);
assert_eq!(top.instance("u").unwrap().callee().text(), "Cell");
```

### `ReflectedPort`

One port of a module.

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The 0-based position among the module's ports. |
| `direction(self)` | `Option<Direction>` | `In`, `Out` or none when no word is written. |
| `value_type(self)` | `ReflectedType<'d>` | The declared type, as written. |
| `default(self)` | `Option<ReflectedExpression<'d>>` | The `= expr` default of the port (a driven carrier or value input). |
| `kind(self)` | `PortKind` | The classification of the port (`Unknown` until classified). |
| `nature(self)` | `Option<ReflectedNature<'d>>` | The nature of the port's type, through arrays and `flip`. |
| `bundle_view(self)` | `Option<BundleView>` | The view of a bundle port (`Producer`, `Consumer` for `flip`, `Observer` for `in`); none for any other port. A bundle port stays one port with its bundle type: the fields it stands for are no ports of the module. |
| `writers(self)` | `Vec<ReflectedWriter<'d>>` | Every definition and commit whose place is rooted at this port, or ends in this port as a member of an instance (`c.p`), in source order. |

```rust
use piperine_language::pom::{Design, Direction, PortKind, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
struct Bus { valid: Bit }
module M(in a: Bit, out y: Bit = false, bus: Bus, k: f64) {}
"#;
let design = Design::builder().source("top.msl", src).build();
let m = design.module("M").unwrap();
let a = m.port("a").unwrap();
assert_eq!(a.direction(), Some(Direction::In));
assert_eq!(a.kind(), PortKind::Carrier);
assert_eq!(a.nature(), design.nature("Bit"));
assert_eq!(a.value_type().text(), "Bit");
assert_eq!(m.port("y").unwrap().default().unwrap().text(), "false");
assert_eq!(m.port("bus").unwrap().kind(), PortKind::Bundle);
assert_eq!(m.port("k").unwrap().kind(), PortKind::ValueInput);
assert_eq!(m.port("k").unwrap().nature(), None);
```

### `ReflectedParam`

`name: ty = default where cond;` in a module body.

| Method | Returns | Meaning |
| --- | --- | --- |
| `value_type(self)` | `ReflectedType<'d>` | The declared type. |
| `default(self)` | `Option<ReflectedExpression<'d>>` | The default; none makes the param required (unless the type is an `Option`). |
| `where_clause(self)` | `Option<ReflectedExpression<'d>>` | The `where` condition. |
| `is_required(self)` | `bool` | Syntactic: no default, and a type that is not a path ending in `Option`. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = "module M() { r: f64 = 1k; n: f64; m: Option<f64>; }";
let design = Design::builder().source("top.msl", src).build();
let m = design.module("M").unwrap();
assert!(!m.param("r").unwrap().is_required());   // has a default
assert!(m.param("n").unwrap().is_required());    // no default
assert!(!m.param("m").unwrap().is_required());   // an Option may be left out
assert_eq!(m.param("r").unwrap().value_type().text(), "f64");
```

### `Signal`

`signal name: ty = init;`

| Method | Returns | Meaning |
| --- | --- | --- |
| `value_type(self)` | `ReflectedType<'d>` | The declared type. |
| `initial_value(self)` | `Option<ReflectedExpression<'d>>` | The `= init` value. |
| `nature(self)` | `Option<ReflectedNature<'d>>` | The nature of the signal's type, through arrays and `flip`. |
| `generation(self)` | `Option<Generation<'d>>` | The generation the signal is written in, if its parent is one. |
| `writers(self)` | `Vec<ReflectedWriter<'d>>` | Every definition and commit whose place is rooted at this signal (`s`, `s[i]`, `s.f`), or ends in it as a member of an instance (`c.w`, `c.w[i]`), in source order. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module M() {
    signal a: Bit = false;
    signal buf: [Bit; 4];
    for k in 0..4 { signal s: Bit; }
}
"#;
let design = Design::builder().source("top.msl", src).build();
let m = design.module("M").unwrap();
let a = m.signal("a").unwrap();
assert_eq!(a.initial_value().unwrap().text(), "false");
assert_eq!(a.nature(), design.nature("Bit"));
assert!(a.generation().is_none());
// Through an array type the nature is still found.
assert_eq!(m.signal("buf").unwrap().nature(), design.nature("Bit"));
// The loop body is ONE declaration, whatever the bound.
let s = m.signal("s").unwrap();
assert!(s.generation().unwrap().is_for());
assert_eq!(m.signals().len(), 3);
```

### `Let`

`let pat = value;` in a module body.

| Method | Returns | Meaning |
| --- | --- | --- |
| `pattern(self)` | `ReflectedPattern<'d>` | The pattern of the `let`. |
| `value(self)` | `ReflectedExpression<'d>` | The whole value expression. |
| `bindings(self)` | `Vec<ReflectedBinding<'d>>` | The names the pattern introduces, in source order. |

```rust
use piperine_language::pom::{Design, BindingOrigin, Reflect};

let src = "module M() { let (a, b) = pair(); let c = 1.0; }";
let design = Design::builder().source("top.msl", src).build();
let m = design.module("M").unwrap();
let lets = m.lets();
assert_eq!(lets[0].pattern().text(), "(a, b)");
assert_eq!(lets[0].value().text(), "pair()");
let names: Vec<_> = lets[0].bindings().iter().map(|b| b.name().unwrap()).collect();
assert_eq!(names, ["a", "b"]);
let c = m.named("c").unwrap();
assert_eq!(c.origin(), BindingOrigin::BodyLet);
assert_eq!(c.value().unwrap().text(), "1.0");
assert_eq!(c.let_item(), Some(lets[1]));
```

### `ReflectedBinding`

One identifier a pattern introduces.

| Method | Returns | Meaning |
| --- | --- | --- |
| `origin(self)` | `BindingOrigin` | The syntactic place the binding comes from. |
| `is_binding(self)` | `bool` | Does the name bind a value? `false` when the pattern is a plain identifier that names a constant, a unit variant or a unit struct: it is a path then (§1), and this declaration stays for navigation. |
| `pattern(self)` | `ReflectedPattern<'d>` | The pattern that introduces the name. |
| `let_item(self)` | `Option<Let<'d>>` | The `let` item the name comes from, for a body `let`. |
| `instance(self)` | `Option<ReflectedInstance<'d>>` | The instance this name names: the `let` value is a call classified as an instance and the pattern is this one identifier. |
| `value(self)` | `Option<ReflectedExpression<'d>>` | The value of the `let` the name comes from: the whole expression, the pattern is not matched against it. |

### `Definition`

`place = value after delay;`

| Method | Returns | Meaning |
| --- | --- | --- |
| `place(self)` | `ReflectedExpression<'d>` | The assigned place. |
| `value(self)` | `ReflectedExpression<'d>` | The value. |
| `after(self)` | `Option<ReflectedExpression<'d>>` | The `after` delay. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = "nature Bit; impl Discrete<bool> for Bit {}\nmodule M(a: Bit) { signal q: Bit; q = !a after 1n; }";
let design = Design::builder().source("top.msl", src).build();
let d = design.module("M").unwrap().definitions()[0];
assert_eq!(d.place().text(), "q");
assert_eq!(d.value().text(), "!a");
assert_eq!(d.after().unwrap().text(), "1n");
```

### `Generation`

A generation `for` or `if` over module or digital items.

| Method | Returns | Meaning |
| --- | --- | --- |
| `is_for(self)` | `bool` | Whether the generation is a `for` (else an `if`). |
| `pattern(self)` | `Option<ReflectedPattern<'d>>` | The pattern of a `for`. |
| `iter(self)` | `Option<ReflectedExpression<'d>>` | The iterated expression of a `for`. |
| `items(self)` | `Vec<Declaration<'d>>` | The items of the `for` body, or of every arm of an `if` chain in source order (`else if` arms included; the nested generation is not itself an item here, see `arms()`). |
| `arms(self)` | `Vec<GenerationArm<'d>>` | The arms of an `if` chain in order: each `if` and `else if` condition, then the final `else` with none. A `for` has no arms. |
| `generations(self)` | `Vec<Generation<'d>>` | The generations written directly inside this one (an `else if` is one of them). |

Generation is held as written: nothing is unrolled. A `for` has an iterator and a body; an `if`
chain is a list of arms.

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module M() {
    for k in 0..1000 { signal s: Bit; }
    if true { signal a: Bit; } else if false { signal b: Bit; } else { signal c: Bit; }
}
"#;
let design = Design::builder().source("top.msl", src).build();
let m = design.module("M").unwrap();
let gens = m.generations();
assert_eq!(gens.len(), 2);

let f = gens[0];
assert!(f.is_for());
assert_eq!(f.pattern().unwrap().text(), "k");
assert_eq!(f.iter().unwrap().text(), "0..1000");
assert_eq!(f.items().len(), 1);                   // one declaration for a thousand iterations

let i = gens[1];
assert!(!i.is_for());
let arms = i.arms();
assert_eq!(arms.len(), 3);
assert_eq!(arms[0].condition().unwrap().text(), "true");
assert_eq!(arms[1].condition().unwrap().text(), "false");
assert!(arms[2].condition().is_none());            // the final `else`
assert_eq!(arms[2].items()[0].name(), Some("c"));
```

### `GenerationArm`

One arm of a generation `if` chain.

| Method | Returns | Meaning |
| --- | --- | --- |
| `condition(self)` | `Option<ReflectedExpression<'d>>` | The arm's condition; none for the final `else`. |
| `items(self)` | `Vec<Declaration<'d>>` | The items of the arm. |

### `Behavior`

`analog<N> for Target { .. }` or `digital for Target { .. }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `kind(self)` | `BehaviorKind` | `Analog` or `Digital`. |
| `names(self)` | `Vec<&'d str>` | The generic names of `analog<N, M>`, in order. |
| `module(self)` | `Option<ReflectedModule<'d>>` | The module this block belongs to: the one its target names, when that module is declared in the same file and is not `extern`. |
| `target(self)` | `ReflectedPath<'d>` | The target path as written, generic arguments included. |
| `statements(self)` | `Vec<ReflectedStatement<'d>>` | The statements of an `analog` block; none for `digital`. |
| `contributions(self)` | `Vec<ReflectedContribution<'d>>` | Every contribution of an `analog` block at any depth, in source order. |
| `reactions(self)` | `Vec<ReflectedReaction<'d>>` | The reactions of a `digital` block in source order, including those inside generation. |
| `generations(self)` | `Vec<Generation<'d>>` | The generation items written directly in a `digital` block. |

```rust
use piperine_language::pom::{BehaviorKind, Design, Reflect};

let src = r#"
nature Electrical;
impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
impl Flow<Current> for Electrical { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
nature Bit; impl Discrete<bool> for Bit {}
module R(p: Electrical, n: Electrical, in clk: Bit, out q: Bit) { r: f64 = 1k; }
analog for R { i(p, n) +> v(p, n) / r; }
digital for R { on clk { q <- true after 1n; } }
analog for Missing {}
"#;
let design = Design::builder().source("top.msl", src).build();
let r = design.module("R").unwrap();
assert_eq!(r.behaviors().len(), 2);

let analog = &r.analog_blocks()[0];
assert_eq!(analog.kind(), BehaviorKind::Analog);
assert_eq!(analog.module(), Some(r));
assert_eq!(analog.target().text(), "R");
let c = analog.contributions()[0];
assert_eq!(c.left().text(), "i(p, n)");
assert_eq!(c.right().text(), "v(p, n) / r");

let digital = &r.digital_blocks()[0];
let reaction = digital.reactions()[0];
assert_eq!(reaction.event().text(), "clk");
assert_eq!(reaction.commits()[0].place().text(), "q");
assert_eq!(reaction.commits()[0].after().unwrap().text(), "1n");

// A block that names no module stays in the tree with `module() == None`, and E0401 is reported.
let missing = design.root().children().into_iter().filter_map(|d| d.as_behavior()).last().unwrap();
assert!(missing.module().is_none());
assert!(design.diagnostics().iter().any(|d| d.diagnostic.code == "E0401"));
```

### `ReflectedReaction`

`on event { .. }`

| Method | Returns | Meaning |
| --- | --- | --- |
| `event(self)` | `ReflectedExpression<'d>` | The event expression after `on`. |
| `body(self)` | `ReflectedBlock<'d>` | The block of statements and commits. The raw block is `ReflectedBlock::node()`. |
| `commits(self)` | `Vec<ReflectedCommit<'d>>` | Every commit of the body at any depth, in source order. |

### `ReflectedContribution`

`lhs +> rhs;`

| Method | Returns | Meaning |
| --- | --- | --- |
| `statement(self)` | `ReflectedStatement<'d>` | The statement this is a view of. |
| `left(self)` | `ReflectedExpression<'d>` | The left side: the probe (`i(p, n)`). |
| `right(self)` | `ReflectedExpression<'d>` | The contributed expression. |

### `ReflectedCommit`

`place <- value [after delay];`

| Method | Returns | Meaning |
| --- | --- | --- |
| `statement(self)` | `ReflectedStatement<'d>` | The statement this is a view of. |
| `place(self)` | `ReflectedExpression<'d>` | The written place. |
| `value(self)` | `ReflectedExpression<'d>` | The committed value. |
| `after(self)` | `Option<ReflectedExpression<'d>>` | The `after` delay. |

### `ReflectedInstance`

A placement: a view over a call expression classified as an instance. It is not a declaration and not a node of its own.

| Method | Returns | Meaning |
| --- | --- | --- |
| `expression(self)` | `ReflectedExpression<'d>` | The call expression. |
| `name(self)` | `Option<&'d str>` | The name of the `let` whose whole value is this call, when its pattern is one identifier; none for an anonymous instance. |
| `is_anonymous(self)` | `bool` | Whether the instance has no name (no `let name =` around the call). |
| `module(self)` | `Option<ReflectedModule<'d>>` | The module placed, when a declaration names it. |
| `via(self)` | `Option<Declaration<'d>>` | The template (param, value input, constant, binding or function) the call was written through. |
| `via_template(self)` | `bool` | Whether the call was written through a template. |
| `callee(self)` | `ReflectedExpression<'d>` | The called expression. |
| `head(self)` | `Option<Declaration<'d>>` | The declaration the head names as written: the alias a placement is written through, else the module, template value or function. |
| `alias(self)` | `Option<ReflectedAlias<'d>>` | The alias the placement is written through, when its head names one (§8.6.6); `module()` is then the alias's module. |
| `declared_in(self)` | `Declaration<'d>` | The declaration the placement is written in: the module body or generation for a `let`, the block or reaction otherwise. |
| `connections(self)` | `Vec<ReflectedExpression<'d>>` | The connection arguments, in order. |
| `connection(self, port: ReflectedPort<'d>)` | `Option<ReflectedExpression<'d>>` | The argument written for `port`: the connection named after it, else the unnamed one at its position. None when the instance's module is unknown, is not the port's module, or no argument is written there. |
| `param_bindings(self)` | `Vec<FieldBinding<'d>>` | The `{ name: value }` param bindings as written, as handles (the same as `expression().fields()`). |
| `core_module(self)` | `Option<ReflectedModule<'d>>` | The core module this call places (`cross(x)`, `ddt(x)`): the `extern "intrinsic"` module of `std` its callee names. None for a module of the design and for a call the classifier could not place. |

An instance is a view over a call classified as a module instantiation. It is never a node of its
own: `ReflectedInstance::expression()` is the call expression, and its name is the `let` around it.

```rust
use piperine_language::pom::{Design, Reflect};

let src = r#"
nature Electrical;
impl Potential<Voltage> for Electrical { const UNITS: str = "V"; const ABSTOL: f64 = 1u; }
impl Flow<Current> for Electrical { const UNITS: str = "A"; const ABSTOL: f64 = 1p; }
module Resistor(p: Electrical, n: Electrical, tc: Option<f64>) { r: f64 = 1.0; }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    let r1 = Resistor(a, b) { r: 1k };
    let r2 = Resistor(a, b, tc: 0.5);
}
"#;
let design = Design::builder().source("top.msl", src).build();
let resistor = design.module("Resistor").unwrap();
let top = design.module("Top").unwrap();

let r1 = top.instance("r1").unwrap();
assert_eq!(r1.name(), Some("r1"));
assert_eq!(r1.module(), Some(resistor));
assert_eq!(r1.callee().text(), "Resistor");
assert_eq!(r1.declared_in(), top.declaration());
let conns: Vec<_> = r1.connections().iter().map(|c| c.text()).collect();
assert_eq!(conns, ["a", "b"]);
assert_eq!(r1.param_bindings()[0].name(), "r");

// `connection(port)` finds the argument for a port by name or by position.
let (p, tc) = (resistor.port("p").unwrap(), resistor.port("tc").unwrap());
assert_eq!(r1.connection(p).unwrap().text(), "a");
let r2 = top.instance("r2").unwrap();
assert_eq!(r2.connection(tc).unwrap().text(), "0.5");   // written `tc: 0.5`

// An instance is a view of its call, and the call knows it.
assert_eq!(r1.expression().as_instance(), Some(r1));
assert!(!r1.is_anonymous() && !r1.via_template());
assert_eq!(resistor.instantiated_by().len(), 2);
```

### `ReflectedExpression`

An expression node.

| Method | Returns | Meaning |
| --- | --- | --- |
| `id(self)` | `BodyExpressionId` | The id of the node in its arena. |
| `node(self)` | `&'d ExpressionNode` | The raw storage node. |
| `kind(self)` | `&'d BodyExpressionKind` | What it is, with its payload. |
| `span(self)` | `Span` | The byte range in the file text. |
| `enclosing(self)` | `Declaration<'d>` | The nearest declaration that contains this expression. |
| `text(self)` | `&'d str` | The authored text of the expression. |
| `as_instance(self)` | `Option<ReflectedInstance<'d>>` | The instance this call is, when it is classified as one. |
| `as_path(self)` | `Option<ReflectedPath<'d>>` | The path this expression is, when it is a path expression (`s`, `a::X`). |
| `resolution(self)` | `PomResolution` | What this expression names: a path's last segment, a struct literal's path, a field access or method call's member, a call's callee. Every other expression names nothing and answers `Unresolved`. |
| `target(self)` | `Option<Declaration<'d>>` | The declaration `resolution()` names, as a handle; none for an unresolved name, a built-in or a deferred one. |
| `children(self)` | `Vec<ReflectedExpression<'d>>` | The direct sub-expressions in source order (a call: callee, argument values, param-block values; an `if`: the condition, the expressions of the `then` statements, the `else`). A form holding a block lists the expressions of the block's statements. Types, patterns and generic arguments are not expressions and are not entered. |
| `statement(self)` | `Option<ReflectedStatement<'d>>` | The nearest statement that holds this expression or an expression above it: its own statement when a statement lists it among its `children()`, else the one of its nearest ancestor that has one. |
| `arguments(self)` | `Vec<ReflectedArgument<'d>>` | The call arguments of a call or a method call, in source order; empty for every other expression. |
| `fields(self)` | `Vec<FieldBinding<'d>>` | The `name: value` initializers of a struct expression and of a call's param block, in source order; empty for every other expression. |
| `parent(self)` | `Option<ReflectedExpression<'d>>` | The expression that lists this one among its `children()`; none when no expression contains it (a statement's own expression, a declaration's value). A side table filled after lowering and verified against `children()` by `Design::check`. |

Body nodes are read through `ReflectedExpression`, `ReflectedStatement`, `ReflectedPattern`, `Type` and `Path`. Each gives the node
(`kind()`), its range (`span()`), its authored text and the declaration that owns it.

```rust
use piperine_language::pom::{Design, BodyExpressionKind, Reflect};

let src = "const K: f64 = 1.5 + 2.0 * 3.0;";
let design = Design::builder().source("top.msl", src).build();
let k = design.root().children()[0].as_const().unwrap();
let value = k.value().unwrap();
assert_eq!(value.text(), "1.5 + 2.0 * 3.0");
assert!(matches!(value.kind(), BodyExpressionKind::Binary { .. }));
assert_eq!(value.enclosing(), k.declaration());
assert_eq!(&src[value.span().range()], value.text());
assert!(value.as_instance().is_none());
assert_eq!(k.value_type().text(), "f64");
```

### `ReflectedStatement`

A statement node.

| Method | Returns | Meaning |
| --- | --- | --- |
| `id(self)` | `BodyStatementId` | The id of the node in its arena. |
| `node(self)` | `&'d StatementNode` | The raw storage node. |
| `kind(self)` | `&'d BodyStatementKind` | What it is, with its payload. |
| `span(self)` | `Span` | The byte range in the file text. |
| `enclosing(self)` | `Declaration<'d>` | The nearest declaration that contains it. |
| `text(self)` | `&'d str` | The authored text. |
| `docs(self)` | `&'d [Doc]` | The doc comments written before the statement, one per comment. |
| `children(self)` | `Vec<ReflectedExpression<'d>>` | The expressions the statement holds with no expression above them, in source order: a `let`'s initializer (and the expressions of its `else` block's statements), an expression statement's expression, both sides of a contribution, the place, value and delay of a commit. An item, a signal, a reaction and a lone `;` hold none; a nested block's statements are reached through the expression that owns the block. |

```rust
use piperine_language::pom::{Design, Reflect, BodyStatementKind};

let src = "nature Bit; impl Discrete<bool> for Bit {}\nmodule M(a: Bit, out q: Bit) {}\ndigital for M { on a { q <- true; let x = 1; } }";
let design = Design::builder().source("top.msl", src).build();
let reaction = design.module("M").unwrap().digital_blocks()[0].reactions()[0];
let statements = reaction.body().statements();
let first = statements[0];
assert!(matches!(first.kind(), BodyStatementKind::Commit { .. }));
assert_eq!(first.text(), "q <- true;");
assert_eq!(first.enclosing(), reaction.declaration());
assert!(matches!(statements[1].kind(), BodyStatementKind::Let { .. }));
```

### `ReflectedBlock`

A block of statements: the body of a function or a reaction. Its storage type is `BlockNode` (see [Model](model.md)).

| Method | Returns | Meaning |
| --- | --- | --- |
| `node(self)` | `&'d BlockNode` | The raw storage block. |
| `statements(self)` | `Vec<ReflectedStatement<'d>>` | The statements in source order. |
| `value(self)` | `Option<ReflectedExpression<'d>>` | The block's value: the expression of a last statement written without a `;`. |
| `span(self)` | `Span` | The range of the braces and everything between them. |

```rust
use piperine_language::pom::Design;

let design = Design::builder().source("top.msl", "fn f() -> f64 { let a = 1.0; a + 2.0 }").build();
let body = design.function("f").unwrap().body().unwrap();
assert_eq!(body.statements().len(), 2);
assert_eq!(body.value().unwrap().text(), "a + 2.0");
assert_eq!(body.value().unwrap().statement(), body.statements().last().copied());
assert_eq!(body.node().statements.len(), 2);
```

### `ReflectedArgument`

A call argument, positional or `name: value`. Reached from `ReflectedExpression::arguments`.

| Method | Returns | Meaning |
| --- | --- | --- |
| `node(self)` | `&'d BodyArgument` | The raw storage node. |
| `name(self)` | `Option<&'d str>` | The written name; none for a positional argument. |
| `value(self)` | `ReflectedExpression<'d>` | The argument's expression. |
| `target(self)` | `Option<Declaration<'d>>` | The port, param or field the name links to, as classification set it; none for a positional argument and for a name nothing declares. |
| `span(self)` | `Span` | The byte range of the argument. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = "module R(p: Bit, tc: Option<f64>) {}\nmodule T() { signal a: Bit; let x = R(a, tc: 0.5); }";
let design = Design::builder().source("top.msl", src).build();
let x = design.module("T").unwrap().instance("x").unwrap();
let arguments = x.expression().arguments();
assert_eq!(arguments[0].name(), None);
assert_eq!(arguments[1].name(), Some("tc"));
assert_eq!(arguments[1].value().text(), "0.5");
assert_eq!(arguments[1].target(), design.module("R").unwrap().port("tc").map(|p| p.declaration()));
```

### `FieldBinding`

`name: value` of a struct expression or an instance's param block. Reached from `ReflectedExpression::fields` and `ReflectedInstance::param_bindings`.

| Method | Returns | Meaning |
| --- | --- | --- |
| `node(self)` | `&'d BodyFieldInitializer` | The raw storage node. |
| `name(self)` | `&'d str` | The field's name. |
| `value(self)` | `ReflectedExpression<'d>` | The initializer's expression. |
| `target(self)` | `Option<Declaration<'d>>` | The param, field or port the name links to, as classification set it; none for a name nothing declares. |
| `is_shorthand(self)` | `bool` | Whether the field was written `name` for `name: name`. |
| `span(self)` | `Span` | The byte range of the initializer. |

```rust
use piperine_language::pom::{Design, Reflect};

let src = "module R() { r: f64 = 1.0; }\nmodule T() { r: f64 = 2.0; let x = R() { r }; }";
let design = Design::builder().source("top.msl", src).build();
let x = design.module("T").unwrap().instance("x").unwrap();
let binding = x.param_bindings()[0];
assert_eq!(binding.name(), "r");
assert!(binding.is_shorthand());
assert_eq!(binding.target(), design.module("R").unwrap().param("r").map(|p| p.declaration()));
```

### `ReflectedPattern`

A pattern node.

| Method | Returns | Meaning |
| --- | --- | --- |
| `id(self)` | `PatternId` | The id of the node in its arena. |
| `node(self)` | `&'d PatternNode` | The raw storage node. |
| `kind(self)` | `&'d BodyPatternKind` | What it is, with its payload. |
| `span(self)` | `Span` | The byte range in the file text. |
| `enclosing(self)` | `Declaration<'d>` | The nearest declaration that contains it. |
| `text(self)` | `&'d str` | The authored text. |

```rust
use piperine_language::pom::{Design, BodyPatternKind, Reflect};

let design = Design::builder().source("top.msl", "module M() { let (a, b) = pair(); }").build();
let l = design.module("M").unwrap().lets()[0];
let pattern = l.pattern();
assert!(matches!(pattern.kind(), BodyPatternKind::Tuple(items) if items.len() == 2));
assert_eq!(pattern.text(), "(a, b)");
```

### `ReflectedType`

A type node.

| Method | Returns | Meaning |
| --- | --- | --- |
| `id(self)` | `BodyTypeId` | The id of the node in its arena. |
| `node(self)` | `&'d TypeNode` | The raw storage node. |
| `kind(self)` | `&'d BodyTypeKind` | What it is, with its payload. |
| `span(self)` | `Span` | The byte range in the file text. |
| `enclosing(self)` | `Declaration<'d>` | The nearest declaration that contains it. |
| `text(self)` | `&'d str` | The authored text. |

```rust
use piperine_language::pom::{Design, Reflect, BodyTypeKind};

let src = "nature Bit; impl Discrete<bool> for Bit {}\nmodule M(a: [flip Bit; 4]) {}";
let design = Design::builder().source("top.msl", src).build();
let value_type = design.module("M").unwrap().port("a").unwrap().value_type();
assert_eq!(value_type.text(), "[flip Bit; 4]");
assert!(matches!(value_type.kind(), BodyTypeKind::Array { .. }));
```

### `ReflectedPath`

A path node.

| Method | Returns | Meaning |
| --- | --- | --- |
| `id(self)` | `PathId` | The id of the node in its arena. |
| `node(self)` | `&'d PathNode` | The raw storage node. |
| `segments(self)` | `&'d [PathSegment]` | The path segments in order. |
| `span(self)` | `Span` | The byte range in the file text. |
| `enclosing(self)` | `Declaration<'d>` | The nearest declaration that contains it. |
| `text(self)` | `&'d str` | The authored text. |
| `resolution(self)` | `PomResolution` | What the path names: the resolution of its last segment. |
| `target(self)` | `Option<Declaration<'d>>` | The declaration the path names, as a handle; none when the last segment is unresolved, a built-in or deferred. |

A path stores one resolution per segment (`segments()[i].res`); the path's own resolution is that
of its last segment. `target()` turns it into the declaration handle.

```rust
use piperine_language::pom::{Design, Reflect, PomResolution};

let src = "mod a { pub const X: f64 = 1.0; }\nconst Y: f64 = a::X;\n";
let design = Design::builder().source("top.msl", src).build();
let y = design.find("Y").unwrap().as_const().unwrap();
let kinds = y.value().unwrap();
let a_x = design.find("a::X").unwrap();
// The value of `Y` is the path `a::X`: two segments, the last resolved to the const `X`.
let path = match kinds.kind() {
    piperine_language::pom::BodyExpressionKind::Path(p) => design.path(*p),
    other => panic!("{other:?}"),
};
assert_eq!(path.text(), "a::X");
assert_eq!(path.segments().len(), 2);
assert_eq!(path.segments()[1].resolution, PomResolution::Declaration(a_x.id()));
assert_eq!(path.enclosing(), y.declaration());
```

### `ReflectedReference`

A node that names a declaration: see `Reflect::references`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Path` | `(ReflectedPath<'d>)` | A path (a segment of it resolved to the declaration). |
| `Member` | `(ReflectedExpression<'d>)` | A `.name` or `.method()` expression. |
| `Pattern` | `(ReflectedPattern<'d>)` | An identifier pattern that names the declaration (a constant, a unit variant, a unit struct). |

```rust
use piperine_language::pom::{Design, ReflectedReference, Reflect};

let src = "nature Bit; impl Discrete<bool> for Bit {}\nmodule M(a: Bit) { signal s: Bit; s = a; let u = a; }";
let design = Design::builder().source("top.msl", src).build();
let a = design.module("M").unwrap().port("a").unwrap();
let refs = a.references();
assert_eq!(refs.len(), 2);                              // `s = a;` and `let u = a;`
assert!(refs.iter().all(|r| matches!(r, ReflectedReference::Path(p) if p.text() == "a")));
// The nature `Bit` is referenced by the type of `a` and of `s`, and by its `impl Discrete<bool> for Bit`.
assert_eq!(design.nature("Bit").unwrap().references().len(), 3);
```

Navigating from a use to its definition: a signal read in a reaction, the path it is, the
declaration it names, and the module that declares it.

```rust
use piperine_language::pom::{Design, Reflect, PomResolution};

let src = "nature Bit; impl Discrete<bool> for Bit {}\nmodule M(a: Bit, out q: Bit) { signal s: Bit; s = a; }\ndigital for M { on a { q <- s; } }";
let design = Design::builder().source("top.msl", src).build();
let m = design.module("M").unwrap();
let commit = m.digital_blocks()[0].reactions()[0].commits()[0];
let read = commit.value();                        // the `s` of `q <- s;`
let signal = read.target().unwrap().as_signal().unwrap();
assert_eq!(signal, m.signal("s").unwrap());
assert_eq!(signal.declared_in(), Some(m.declaration()));
// The same through the id a resolution holds.
let PomResolution::Declaration(id) = read.resolution() else { panic!("resolved") };
assert_eq!(design.declaration(id), signal.declaration());
// From the declaration back to its uses: the read is among them.
assert!(signal.references().iter().any(|r| matches!(r, piperine_language::pom::ReflectedReference::Path(p) if p.target() == Some(signal.declaration()))));
```

### `ReflectedWriter`

Something that writes a place: see `Signal::writers`.

Something that writes a place: see `Signal::writers`.

| Variant | Payload | Meaning |
| --- | --- | --- |
| `Definition` | `(Definition<'d>)` | `place = value;` in a module body. |
| `Commit` | `(ReflectedCommit<'d>)` | `place <- value;` in a reaction. |

```rust
use piperine_language::pom::{Design, Reflect, ReflectedWriter};

let src = r#"
nature Bit; impl Discrete<bool> for Bit {}
module M(a: Bit, out q: Bit) { signal s: Bit; s = a; }
digital for M { on a { q <- s; s[0] <- false; } }
"#;
let design = Design::builder().source("top.msl", src).build();
let m = design.module("M").unwrap();
let s = m.signal("s").unwrap().writers();
assert_eq!(s.len(), 2);
assert!(matches!(s[0], ReflectedWriter::Definition(d) if d.place().text() == "s"));
assert!(matches!(s[1], ReflectedWriter::Commit(c) if c.place().text() == "s[0]"));   // rooted at `s`
assert_eq!(m.port("q").unwrap().writers().len(), 1);
assert!(m.port("a").unwrap().writers().is_empty());                         // reads are not writes
```

## Helpers on storage types

A few public functions live on storage types rather than handles.

#### `BuiltinId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `info(self)` | `&'static BuiltinInfo` | The table row; for a sized type, the row of its family. |
| `number_family(self)` | `Option<NumberFamily>` | The family of the rows `UInt`, `Int` and `Float`, the names written with a width argument. |
| `carrier_method(self)` | `Option<CarrierMethod>` | The carrier method this entry is when it is one of the four method rows. |
| `width(self)` | `Option<u8>` | The width of a `uN`, `iN` or `fN` entry. |
| `name(self)` | `String` | The exact spelling: `u8` for the entry the family row `uN` gives width 8. |

#### `PomIndex`

| Method | Returns | Meaning |
| --- | --- | --- |
| `references(&self, decl: DeclarationId)` | `&[ReferenceId]` | The paths and members that name `decl`, in source order. |
| `writers(&self, decl: DeclarationId)` | `&[WriterId]` | The definitions and commits whose place is rooted at `decl`, or ends in it as a member of an instance, in source order. |
| `instantiated_by(&self, decl: DeclarationId)` | `&[BodyExpressionId]` | The instance calls that place module `decl`, in source order. |

#### `DeclarationKind`

| Method | Returns | Meaning |
| --- | --- | --- |
| `label(&self)` | `&'static str` | The variant's name, as `dump()` prints it. |

#### `MemorySources`

| Method | Returns | Meaning |
| --- | --- | --- |
| `new()` | `Self` | An empty set of files. |
| `insert(&self, path: impl AsRef<Path>, text: impl Into<String>)` | `()` | Add or replace the file at `path`. |

#### `SourceProvider`

| Method | Returns | Meaning |
| --- | --- | --- |
| `read(&self, path: &Path)` | `Option<Vec<u8>>` | The bytes of the file at `path`; none when it cannot be read. |
| `canonical(&self, path: &Path)` | `PathBuf` | The path in a form that is equal for two spellings of the same file; the cycle check compares these. |

#### `FileId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The id as a `usize`. |

#### `DeclarationId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The id as a `usize`. |

#### `BodyExpressionId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The id as a `usize`. |

#### `BodyStatementId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The id as a `usize`. |

#### `PatternId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The id as a `usize`. |

#### `BodyTypeId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The id as a `usize`. |

#### `PathId`

| Method | Returns | Meaning |
| --- | --- | --- |
| `index(self)` | `usize` | The id as a `usize`. |

