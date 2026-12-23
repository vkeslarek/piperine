# The Piperine device ABI

The device ABI is the binary contract between the solver and the code of a device. A device is
immutable data plus pure code, and has no memory: every value that outlives a call is kept by the solver.
The contract is read by device implementers in any language. It is separate from the language
specification ([`docs/spec/`](../spec/index.md)), which defines MSL; the ABI is versioned by its own symbol.

## Status

The contract is at **major 1, minor 0**. It is unreleased and changes in place: the symbol is
`piperine_abi_1`, `Library.minor` is 0, and there is no second symbol and no compatibility layer.

## The core and the catalogues

The ABI is presented on two levels: a few *kinds* of thing, and under each kind a closed catalogue. A
reader who holds the nine kinds is oriented and can place anything else by looking it up.

**The core: nine kinds.**

| # | Kind | What it is |
| --- | --- | --- |
| 1 | **Library and device type** | What is loaded: a versioned collection of device types; each device type is four entry points and a default shape. |
| 2 | **Instance** | One occurrence of a device type; to the solver, an opaque pointer with no memory the solver must know of. |
| 3 | **Shape** | The complete, immutable description of one instance: eleven tables. |
| 4 | **Layout** | The only description of bytes. |
| 5 | **Pin** | The instance's end of one net of the circuit. |
| 6 | **Linkage** | The field of a pin that says which net it is. |
| 7 | **Analog table** | A place where a result of analog code goes. |
| 8 | **Code** | A function (pure, called when a result is needed) or a reaction (called when an event fires; it makes commits through its commit sites). |
| 9 | **Aspect** | The one notation by which code names what it reads and writes: a facet of a table, and an index. |

**The catalogues: four, all closed.**

| Catalogue | Entries | Count |
| --- | --- | --- |
| Pins | continuous pin (on an *unknown*: a node potential or a branch flow), discrete pin (on a net of bytes), event pin (on an *event*) | 3 |
| Linkages | private; port; parameter; and the eleven *session nets*: temperature, temperature given, resolution, five analysis kinds, start, settle, session parameter | 14 |
| Analog tables | term, limit, small-signal source (a noise source or a stimulus source), crossing, operating-point variable, trace | 6 |
| Aspects | 20 facets of the eleven tables; the 7 values of the *call environment*; the *step bound* | 28 |

## The map

| File | Holds | Kind of text |
| --- | --- | --- |
| [`index.md`](index.md) | this page | |
| [`part_i_packaging.md`](part_i_packaging.md) | 1 Conventions, 2 Library and device type, 3 The shape | normative |
| [`part_ii_tables.md`](part_ii_tables.md) | 4 Pins, 5 Linkage, 6 The analog tables | normative |
| [`part_iii_code.md`](part_iii_code.md) | 7 Code, reads, writes and aspects, 8 Entry points, 9 Execution rules | normative |
| [`part_iv_conformance.md`](part_iv_conformance.md) | 10 Validation, 11 Versioning, 12 Threading, 13 Error reporting | normative |
| [`annex_a_concepts.md`](annex_a_concepts.md) | the twelve contracts, the three merges by judgement, "where does X go?" | informative |
| [`annex_b_glossary.md`](annex_b_glossary.md) | every noun against the language specification | informative |
| [`annex_c_runtime_areas.md`](annex_c_runtime_areas.md) | where memory is | informative |
| [`annex_d_solver_phases.md`](annex_d_solver_phases.md) | how each phase of the solver uses the ABI | informative |
| [`annex_e_rust_authoring.md`](annex_e_rust_authoring.md) | the Rust authoring surface and the attributes | normative for `piperine-abi` and `piperine-abi-macros`, informative for the contract |
| [`annex_f_previous_contract.md`](annex_f_previous_contract.md) | the mapping from the contract before this one | informative |
| `build.py` | builds the specification as one page | |

Chapters 1 to 13 are normative and use MUST, MUST NOT, MAY and SHOULD as RFC 2119 does. Annex E is normative for the two crates it names and adds nothing to the binary contract.

## How to cite

A section is cited as `ABI §n` for a chapter or `ABI §n.m` (or `ABI §n.m.k`) for a section, by the
number the text gives it: a heading `## n.`, `### n.m`, or a paragraph that begins with its number in
bold (`**n.m**` or `**n.m Title.**`); `ABI §m, §n` and `ABI §m and §n` cite two sections, and each is a
citation. A citation of a section that the text does not hold is a defect.
Rule names V1 to V9 (chapter 10) are cited by name. The specification is also published as one
page: [The Piperine device ABI](https://claude.ai/artifact/FHYayVm186xLUcgi1nvjsT), beside the
[MSL Specification](https://claude.ai/artifact/7L3EzuR5pFFbN1iU5fDpzv) and
[The MSL Book](https://claude.ai/artifact/6nvqf1rKtF3TteqjEv6z26).
