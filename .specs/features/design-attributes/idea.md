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
