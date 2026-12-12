# KiCad plugin — idea

Status: **idea** (user, 2026-12-12). No spec yet. It needs a refine against the code of the day before tasks are planned.

The user's words: "E se eu criar um plugin? Mesmo estilo que estamos pensando para os emuladores? Aí posso lançar CC, gerar kicad, etc... e não shipar isso no core. [...] É um atalho para ter um produto usável logo de cara, útil e com funções interessantes. No caso do pump action, eu tive que pedir para uma IA montar os arquivos do kicad na mão saca?"

## Goal

A Piperine design becomes a KiCad project: a schematic with simulation fields, and footprints ready for the board. The work is done by a tool that lives **outside the core**, in its own repository and package, under its own licence.

## Why a plugin and not the core

- **Licences.** The KiCad libraries are CC-BY-SA 4.0 with a design exception. `kicad-footprint-generator` is GPL-3.0+. A separate package can ship or derive from both, while Piperine stays MIT. Footprints the package generates from its own package data can be CC0.
- **Reach.** The tool can grow features that do not belong in a simulator: a BOM, part numbers, a board outline, a round trip back from a KiCad schematic, and other EDA targets later.
- **No new core mechanism.** It uses what already exists or is planned:
  - `cli-packages` Q1 (a) (approved 2026-11-18): `piperine <name>` runs `piperine-<name>` found on `PATH`, so `piperine kicad` runs `piperine-kicad`.
  - The POM's reflection (`docs/pom/`): the tool reads the authored design, with every name resolved.
  - `design-attributes`: declared, typed attributes for schematic symbols, pins and footprints, reflected in the POM. This is roadmap item 11, and its idea already names "schematic symbols and pins, later PCB layout".

The emulators use `device-plugins` (a device behind the ABI). This is the tooling side of the same idea: a package that extends the tooling, as in Rust.

## Shape (from the research of 2026-12-12)

- **Schematic.** The tool has its own S-expression printer for `.kicad_sch`, written in Rust. Symbols are embedded in `lib_symbols`, placed on a grid, and joined by net labels. Optionally, the JSON input of `schematizer` (MIT, Rust engine) gives routed wires. The output is checked with `kicad-cli sch erc`.
- **Equivalences as data.** A table maps each MSL device (std, `std::spice`) to:
  - a symbol;
  - a default footprint;
  - `Sim.Device`, `Sim.Type`, `Sim.Pins` and the parameter mapping.

  A design overrides an entry through `design-attributes`.
- **Footprints.** An IPC-7351B generator from package data, with CC0 output, covers the footprints the std devices need. For everything else the project references the user's installed KiCad library by name, so nothing from it is redistributed. LibrePCB (CC0) is the cross-check.
- **Board.** KiCad's own "Update PCB from Schematic" builds the board. The tool does not lay out copper.

The library table, the licence texts and the tool list with sources are in `research-2026-12-12.md`, beside this file.

## Depends on

- `spec-closure`, merged: a stable POM.
- `design-attributes`.
- The external subcommand of `cli-packages`.

## Decisions (user, 2026-12-12)

The user took the recommendations, with the exceptions below. Their words: "Vou com a recomendação com algumas excessões. Numero 3 eu acho que attribute é o caminho correto. No design attributes tem a opção de marcar o atributo em um package externo e isso que vai trazer por exemplo o schematic correto. Eu desvincularia o attribute do schematic symbol do footprint pq um BJT pode ter mais de um footprint, inclusive o mesmo part number poder ter vários. Isso funciona para o 4, alguém que quer colocar um footprint específico, usa o attribute específico do footprint que sobrescreve o padrão. [...] No 6, recomendo algo para gerar um schema bonito. Isso é chamariz do projeto. E quanto ao quando fazer: No ultimo lugar, pos emuladores esp32 e arduino."

| # | Question | Decision |
|---|---|---|
| 1 | Scope of v1 | **(b)**: the schematic with `Sim.*` fields, and the footprints assigned, so KiCad's "Update PCB" places the parts. BOM and part numbers come later. |
| 2 | Direction | Piperine → KiCad only. KiCad → Piperine comes later. |
| 3 | Where symbol and footprint come from | **Attributes, not an equivalence table in the plugin.** `design-attributes` lets an external package attach an attribute to an item it does not own (`design-attributes/idea.md`), so a package brings the right symbol for, say, `std::spice::Resistor`. **The symbol attribute and the footprint attribute are separate**, because one BJT can have several footprints, and so can one part number. |
| 4 | When a device names no package | **The footprint attribute.** A component library may give a BJT a default footprint, and a user overrides it with the same attribute mechanism, per instance or per design. |
| 5 | Hierarchy | **(a)**: hierarchical sheets that mirror the POM. |
| 6 | Schematic layout | **A beautiful schematic**: real placement and routing, because it is what draws people to the project. A grid joined by net labels is not the target. The engine is chosen at refine; `schematizer` (MIT, Rust) is a candidate. |
| 7 | Where it lives | Rust, its own repository, MIT code. Generated footprints are CC0; the official KiCad library is referenced by name and never embedded. |
| 8 | When | **Last**, after the emulators (`arduino-simulator`, then `esp32-simulator`). |

The "Equivalences as data" bullet under "Shape" is superseded by decisions 3 and 4: the mapping lives in attributes, not in a table inside the plugin.

**Amendment (user, 2026-12-12).** `std` declares no schematic or layout attribute. The symbol, pin and footprint attributes are declared by a library, which is this plugin's package or one it depends on, and the attachment mechanism of `design-attributes` puts them on `std` items.

**How it is designed (user, 2026-12-12).** "Quando chegar a hora, eu desenho junto contigo ok?" The design of this feature is done with the user, live. It is never delegated or decided while the user is away.
