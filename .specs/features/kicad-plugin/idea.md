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
