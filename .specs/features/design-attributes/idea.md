# design-attributes — declared attributes on modules, ports and fields

**Status:** idea (user, 2026-11-29). Not planned yet; refine into a spec when its turn comes.
**V1 position:** after the core is closed (`spec-closure` + `conformance`), before `device-plugins` — plugins and packages are expected to declare their own attributes, so the mechanism should exist when they land. See `ROADMAP.md`.

## What the user wants

Modules play two different roles today, and nothing in the source says which:

- **convenience modules** — a `slew`, a converter, a wrapper: pieces of modelling, with no physical counterpart;
- **device modules** — a resistor, a 555, a MOSFET: the module *as a whole* stands for one physical part.

The user wants to mark them, so that tools can act on the marks later:

```rust
#[spice]
#[schematic_symbol(SchematicSymbol::Resistor)]
pub module Resistor(
    #[schematic_port("P")] p: Electrical,
    #[schematic_port("N")] n: Electrical,
) { r: f64 = 1k; }
```

and, much later, a physical layout for the pins, to seed a board design:

```rust
#[layout(Footprint::Axial { pitch: 10.16m })]
```

Uses named so far:

1. Tell device modules from convenience modules (`#[spice]`, or a more general "physical device" mark).
2. **Generate schematics** from a design: each device module carries its symbol, each port its symbol pin.
3. **Much later**, generate an initial PCB layout: each device carries a footprint and pin mapping.

## User decisions (2026-11-29)

- **Position:** before `device-plugins` (confirmed).
- **What `std` declares — the minimum:** `#[spice]`, `#[schematic_symbol(…)]` and `#[schematic_port(…)]` (with the `SchematicSymbol` vocabulary they need). Everything else — `#[layout(…)]`, footprints, other tool vocabularies — **comes from libraries**, which declare their own attributes.
- **Amended (user, 2026-12-12):** `std` declares **no** schematic or layout attribute. `#[schematic_symbol(…)]`, `#[schematic_port(…)]`, `#[layout(…)]` and footprints all live in libraries; the KiCad integration (`kicad-plugin`) brings them. The user said: "Eu nem sei se vamos no std com schematic_symbol ou layout viu... Estou achando melhor manter ele somente em lib por ser mais fácil... Aí integramos o kicad". `std` keeps only the attribute mechanism itself, and `#[spice]` if the refine still wants it.
- **A library must be able to attach attributes to items it does not own**, including native/`std` items (e.g. a layout library gives `std::spice::Resistor` a footprint, or a schematic library gives a symbol to a module of another package). The user does not know yet whether this is a trait, something else, or a new form — the spec must answer it. Candidates to weigh:
  1. **Trait implementation as the attachment.** An attribute's data is a trait the library declares (`trait Footprint { const FOOTPRINT: …; }`) and the library writes `impl Footprint for std::spice::Resistor { … }` — reuses coherence rules (who may implement what for whom, §3.7.7), no new syntax; `#[schematic_symbol(…)]` on the item would then be sugar for an impl of a std trait.
  2. **Out-of-line attribute blocks.** A form like `#[schematic_port("P")] for Resistor::p;` that a library writes elsewhere; needs its own coherence rule (one owner per attribute and item).
  3. **Attribute overlays in the package manifest or a side file** — data, not MSL; simplest for tools, weakest for type checking.
  **Superseded the same day by "Chosen design" below.** Port- and field-level attributes cannot be traits (one impl per type), and the user wants no new keywords. The text that follows is kept as history: **Earlier direction (user, 2026-11-29: "Gostei, pode registrar"): option 1.** An attribute's data is a trait; attaching it to an item — owned or foreign, `std` or native — is an `impl` of that trait, under the ordinary coherence rules (§3.7.7). An attribute written on an item (`#[schematic_symbol(SchematicSymbol::Resistor)]`) is sugar for the impl of the corresponding `std` trait; no special case in the compiler. The spec still states the coherence rule for two libraries attaching the same trait to the same item (today's rules would refuse it as a conflicting impl — confirm that is the wanted behaviour) and how port-level attributes (`#[schematic_port("P")]` on a port) map onto traits (e.g. an associated constant indexed by port, or a trait on the port's path).

## Chosen design (user, 2026-11-29: "Amei!")

**An attribute is an ordinary type, and writing it constructs a value of that type.** No new keyword and no new declaration form.

```rust
// std/schematic.msl — only structs and enums
pub enum SymbolKind { Resistor, Capacitor, Diode, Npn, Nmos, OpAmp, Box }

/// A module that stands for one physical part, simulated by a SPICE model.
#[attribute("spice", Target::Module)]
pub struct Spice;

/// The symbol of a device module.
#[attribute("schematic_symbol", Target::Module)]
pub struct SchematicSymbol(pub SymbolKind);

/// The pin of the symbol a port connects to.
#[attribute("schematic_port", Target::Port)]
pub struct SchematicPort(pub str);
```

```rust
#[spice]
#[schematic_symbol(SymbolKind::Resistor)]
pub module Resistor(
    #[schematic_port("1")] p: Electrical,
    #[schematic_port("2")] n: Electrical,
) { r: f64 = 1k; }

// a library's attribute with named fields
#[attribute("layout", Target::Module)]
pub struct Layout { pub package: Package, pub rotation: Option<f64> }
#[layout { package: Package::Axial { pitch: 10.16m } }]

// attaching to an item of another package: the attribute goes on a `use` of it
#[layout { package: Package::Axial { pitch: 10.16m } }]
use std::spice::passive::Resistor;
#[pad(1)] use std::spice::passive::Resistor::p;
```

Rules:

1. An attribute whose name is declared by some type's `#[attribute("name", …)]` in scope is **typed**: its argument must construct that type (tuple-struct call or struct literal, constant-evaluated at elaboration); a wrong value is a compile error.
2. An attribute whose name no `#[attribute(...)]` in scope declares (`#[abc(...)]`) is **free**: kept as raw tokens in the POM, never interpreted. A free name that looks like a declared one gets a warning ("did you mean `schematic_symbol`?") — fail loud on typos without forbidding free tags.
3. **A type becomes an attribute by `#[attribute("name", targets)]` on its declaration** (user, 2026-11-29): the written name is decoupled from the type name (`#[schematic_port("1")]` constructs a `SchematicPort`), and the targets say where it may be written (`Target::Module`, `Target::Port`, … — several as a list or `|`, to fix in the spec). `attribute` here is itself an ordinary attribute declared in `std` — no new keyword. Questions for the spec: how an attribute name comes into scope (importing the type brings its attribute name? or a crate-graph-wide attribute namespace with collisions resolved in `Piperine.toml`); whether one type may declare several names.
4. An attribute written on a `use` attaches to the imported item (module, port, field…). When two libraries attach the same attribute to the same item, the project chooses the winner in `Piperine.toml` (user's point 1), e.g. `[attributes] Layout = "kicad-layout"`.
5. In the POM every item carries its list of attribute values: the resolved type (or none, for a free one), the evaluated value (or tokens), and where it came from (written on the item, or attached by which package). The host API, CLI and plugins read them typed.
6. The only language changes: a type expression is allowed inside `#[…]`; attributes are allowed on ports, fields, params and `use` items (today `E0900` on parameters). The three existing attributes (`derive`, `derivative`, `link`) stay; whether they become ordinary std types under this scheme is a spec question.
7. **A field of `Option` type may be left out** when the attribute is written, and takes its default (`None`): `#[layout { package: Package::Axial { pitch: 10.16m } }]` leaves `rotation` out (user, 2026-11-29). This should be the general rule for struct literals of the language (an `Option` field may be omitted, like a left-out `Option` parameter), not an attribute-only special case — confirm against the spec's struct-literal rule (§1.3.3 names every field today) when the spec is written.
8. Attributes are written in lower case, as in Rust (`#[schematic_port("1")]`); typed vs free is told by whether the name is declared by some `#[attribute(...)]` in scope, not by its case.

`std` declares only `Spice`, `SchematicSymbol` (+ `SymbolKind`) and `SchematicPort`; `Layout`, `Pad`, footprints and the rest come from libraries.

## Why it is a language matter

MSL today has exactly three attributes (`#[derive(…)]`, `#[derivative(…)]`, `#[link(…)]`), each with meaning built into the compiler, and an attribute on a parameter is `E0900`. What the user describes needs:

- **attributes on more places**: modules (have), ports and fields/params (refused today);
- **attributes that the compiler does not interpret** — they carry data for tools, not semantics for the solver;
- **declared, typed attributes**, not free-form tags: `SchematicSymbol::Resistor` is an enum value someone declared, and a typo must be an error. In keeping with "no language special cases", an attribute should be an item: declared in `std` or in a package (`attribute schematic_symbol(symbol: SchematicSymbol);`, exact form to design), resolved like any other name, its arguments type-checked;
- **reflection**: the attributes of a module, port or field are part of the POM (it mirrors the source), so the host API, the CLI and plugins can read them.

## Design questions to settle in the spec

1. Declaration form of an attribute (an `attribute` item? a struct used as an attribute?), where it may be placed (module, port, field, param, instance?), and how many times.
2. Argument values: constants of declared types only (enums, numbers, strings, structs)?
3. Who declares the schematic/layout vocabulary: `std` (a `std::schematic` namespace) or a package/plugin (likely: a schematic-generator package declares its own attributes and reads them back — fits `device-plugins` + `cli-packages`).
4. How the three existing attributes fit: keep them as compiler-meaning attributes, or re-express `derive`/`link` through the same declaration mechanism with the compiler giving meaning to declared items (as `LanguageItems` does for std items).
5. Relaxing `E0900` for attributes on ports, fields and params; what stays refused (inner attributes `#![..]`).
6. Does `std::spice` (from `spice-models`) carry the device mark on its models once this exists — and does the mark belong to `std` (a general "physical part" attribute) rather than to SPICE?
7. Host API / CLI surface to list and read attributes (e.g. `piperine` subcommand that dumps a netlist with symbols for a schematic tool).

## Out of scope here

The schematic generator and the layout generator themselves — they are tools (likely plugins) that read the attributes; this feature only makes the attributes exist, typed and reflected.
