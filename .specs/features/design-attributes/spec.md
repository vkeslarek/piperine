# Design Attributes Specification

**Approved**: not yet. This is a draft of 2026-12-24 for the user to judge. Nothing is implemented from it before the ten questions of "Open questions" are answered.

The criteria are written on the recommended option of each question. A criterion that an answer changes names the question: (Q3).

## Problem Statement

A tool that turns a design into something else (`kicad-plugin`: a schematic, footprints) needs facts the simulation does not: which symbol draws a module, which pin of it a port is, which footprint an instance uses. MSL has no place for them. Its seven attributes are a closed table (Appendix A.1), any other is `E0904`, and none is allowed on a port except `#[doc]` (and `#[stage]` in `std`).

Those facts also come from a third party: a KiCad package describes `std::spice::passive::Resistor`, which it does not own, and the design then overrides one instance. The language has to say how such a fact is written, who may attach it, which one wins, and how a tool reads it.

## Goals

- [ ] A package declares a typed attribute in ordinary MSL; a wrong value or a wrong place is an error of `piperine check`.
- [ ] A package attaches an attribute to a module, port or param of another package, `std` included, without editing it.
- [ ] A design overrides an attribute for one instance, or for the whole design, by one rule.
- [ ] A tool reads, for each instance of the elaborated design, the one value that holds and where it came from.
- [ ] No simulation result changes, and the generated device code is the same text with and without attributes.

## Out of Scope

| Item | Reason |
| ---- | ------ |
| The symbol, pin and footprint attributes themselves | They belong to a library, never to `std` (user, 2026-12-12) |
| The schematic, the footprint generator, any KiCad file | `kicad-plugin` |
| How a tool is found and started | `cli-packages` CLP-09: `piperine <name>` runs `piperine-<name>` with `PIPERINE_ROOT` |
| Attributes on struct fields, enum variants, functions, signals, statements | No reader needs them (Q6) |
| A value that depends on a param, a const generic or a loop index | An attribute is a constant of the source; a part that differs is an alias or an instance |
| Reading an attribute from MSL code | Attributes are for tools; a model that needs a value declares a param or a constant |
| A host that writes or sweeps an attribute | It is source, not a param |
| Code generation or new behaviour from an attribute | It carries data only (`CLAUDE.md` rules 7 and 8) |

## What the user already decided

| Date | Decision | Here |
| ---- | -------- | ---- |
| 2026-11-29 | An attribute is an ordinary type; writing it constructs a value. No new keyword or declaration form | kept: DAT-01, DAT-02 |
| 2026-11-29 | A type becomes an attribute by `#[attribute("name", Target::Module)]` | Q1 asks again: it predates "everything is a type plus `std` traits" (2026-12-11) |
| 2026-11-29 | An undeclared attribute is kept as free text, with a warning when it resembles a declared one | Q2 asks again |
| 2026-11-29 | A library attaches by writing the attribute on a `use` of the item | kept, with a correction: Q3 |
| 2026-11-29 | Two libraries on one item: the project chooses in `Piperine.toml` | Q4 asks again: a rule without a manifest table is possible |
| 2026-11-29 | A left-out field of `Option` type is `None`, as a general rule | kept: Q9 |
| 2026-12-12 | `std` declares no schematic or layout attribute; `#[spice]` only if the refine wants it | Q7 |
| 2026-12-12 | Symbol and footprint are separate attributes; an instance or the design overrides the footprint | DAT-05, DAT-06 |

One rule of the idea is corrected, not asked. It put the evaluated value and the outside attachments in the POM's own item. The POM mirrors the source: an attachment stays in the `use` that wrote it, "all attributes of this item" is a derived walk (as `alias_chain` is), and evaluated values live in the metadata of the elaborated design.

## A full example

**New syntax** (does not pass today). A package, `kicad_parts`:

```rust
use std::attributes::{ModuleAttribute, PortAttribute, InstanceAttribute};

/// The schematic symbol of a module.
pub struct Symbol(pub str);
impl ModuleAttribute for Symbol {}

/// The footprint of a part: a module has a default one, an instance may have its own.
pub struct Footprint(pub str);
impl ModuleAttribute for Footprint {}
impl InstanceAttribute for Footprint {}

/// The symbol pin a port connects to.
pub struct Pin(pub str);
impl PortAttribute for Pin {}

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
use kicad_parts::Footprint;

module Top() {
    signal a: Electrical;
    let r1 = Resistor(a, gnd) { r: 1k };        // 0603, from the package
    #[Footprint("Resistor_SMD:R_1206_3216Metric")]
    let r2 = Resistor(a, gnd) { r: 10 };        // 1206, this instance alone
}
```

The structs and the empty `impl`s are today's language. New are: the traits of `std::attributes`, a type's path inside `#[…]`, `use … as _`, and a path to a port.

## Open questions

Answer as "1b, 2b, …". **Today** marks an example that passes `piperine check` with the trunk binary `ddbb2ca2f`; **New syntax** marks one that does not.

### Q1. How does a type become an attribute?

(a) By an attribute on its declaration that gives a name and the places (2026-11-29). **New syntax**:

```rust
#[attribute("footprint", Target::Module | Target::Instance)]
pub struct Footprint(pub str);
```

(b) By implementing a trait per place. The attribute is written by the type's path, `#[Footprint("…")]`. **Today** (the three traits would live in `std::attributes`):

```rust
pub trait ModuleAttribute {}
pub trait PortAttribute {}
pub trait InstanceAttribute {}

pub struct Footprint(pub str);
impl ModuleAttribute for Footprint {}
impl InstanceAttribute for Footprint {}

module Top() {}
```

(c) No attribute at all: a trait with constants, implemented for the module. It works now and needs no feature, but reaches neither a port nor an instance, and only the trait's own package may implement it for a `std` module (§3.7.7). **Today**:

```rust
use std::spice::passive::Resistor;

pub trait Schematic { const SYMBOL: str; const FOOTPRINT: str; }

impl Schematic for Resistor {
    const SYMBOL: str = "Device:R";
    const FOOTPRINT: str = "Resistor_SMD:R_0603_1608Metric";
}

module Top() {
    signal a: Electrical;
    let r1 = Resistor(a, gnd) { r: 1k };
}
```

**Recommendation: (b).** The place asks for a capability, as every rule of the language does (§3.7.13). The written name is a path, found, imported and renamed like any other, so the idea's open question of how an attribute name comes into scope disappears. The cost against (a): attributes are written `#[Footprint(…)]`, not `#[footprint(…)]`.

### Q2. An attribute nobody declared?

**New syntax**, a typo in a declared name:

```rust
#[Fotprint("Resistor_SMD:R_1206_3216Metric")]
let r2 = Resistor(a, gnd) { r: 10 };
```

(a) Kept as free text, with a warning when it resembles a declared one (2026-11-29). (b) An error, `E0161`, as any path that does not resolve.

**Recommendation: (b).** The typo would build a board with the wrong part. A free tag costs one line to declare: `pub struct Critical; impl InstanceAttribute for Critical {}`.

### Q3. How does a package attach an attribute to something it does not own?

(a) On an ordinary `use` (2026-11-29). It breaks on the second module, because a `use` also brings a name into the file and two `p` collide (`E0162`). **New syntax**:

```rust
#[Pin("1")] use std::spice::passive::Resistor::p;
#[Pin("1")] use std::spice::passive::Capacitor::p;   // `p` twice in one file
```

(b) On a `use … as _`, which names the item and brings in nothing (Rust has the form). The path may go on to a port, a param or an instance of the module. **New syntax**:

```rust
#[Pin("1")] use std::spice::passive::Resistor::p as _;
#[Pin("1")] use std::spice::passive::Capacitor::p as _;
```

(c) As (b) for modules, but no attribute on ports: the pins are data of the symbol. Less syntax, but a port named by a string is checked by the tool, not by the language. The value is **Today**:

```rust
pub struct Symbol<const N: usize> { pub name: str, pub pins: [(str, str); N] }
const RESISTOR: Symbol<2> = Symbol { name: "Device:R", pins: [("p", "1"), ("n", "2")] };

module Top() {}
```

**Recommendation: (b).** It keeps the form the user chose and a wrong port name is an error at `check`.

### Q4. Two packages give the same attribute to the same item. Which one holds?

(a) The project says so in the manifest (2026-11-29). A new table, with an amendment of §3.6.3. **New syntax**:

```toml
[attributes]
Footprint = "my_house_parts"
```

(b) The nearer package: a package overrides the ones it depends on. The design depends on all, so it overrides all; a library overrides what the item's author wrote. Two packages of which neither depends on the other are an error, settled by one line in the design. **New syntax**:

```rust
#[Footprint("Resistor_SMD:R_0402_1005Metric")]
use std::spice::passive::Resistor as _;    // for every resistor of this design
```

**Recommendation: (b).** One rule gives "per design" and settles the conflict, with no table. Its cost: two packages that both describe forty devices need one line for each device the design uses, where (a) needs one line. If that happens in practice, a small package of one's own can hold those lines.

### Q5. How is one instance different?

(a) The attribute on its `let` only. **New syntax**:

```rust
#[Footprint("Resistor_SMD:R_1206_3216Metric")]
let r2 = Resistor(a, gnd) { r: 10 };
```

(b) As (a), and also from outside, for an instance inside a module the design does not own, by the form of Q3. It holds for every placement of `Filter`. **New syntax**:

```rust
#[Footprint("Resistor_SMD:R_1206_3216Metric")]
use filters::Filter::r1 as _;
```

(c) A param of the module. No new syntax, but the modules of `std` would each need the param. **Today**:

```rust
module PrintedResistor(p: Electrical, n: Electrical) {
    r: f64;
    footprint: str = "Resistor_SMD:R_0603_1608Metric";
}
analog for PrintedResistor { i(p, n) +> v(p, n) / r; }

module Top() {
    signal a: Electrical;
    let r1 = PrintedResistor(a, gnd) { r: 1k, footprint: "Resistor_SMD:R_1206_3216Metric" };
}
```

**Recommendation: (b).** The second form is not a second mechanism: an instance is one more thing the path of Q3 may name.

### Q6. Where may an attribute be written?

(a) Module (and alias), port, instance. (b) As (a), and param. (c) Everywhere the grammar takes a doc comment.

**New syntax**, what (b) adds, for the `Sim.*` fields of the KiCad schematic:

```rust
#[Field("Sim.Params", "r")] use std::spice::passive::Resistor::r as _;
```

**Recommendation: (b).** The approved v1 of `kicad-plugin` fills `Sim.*` from the params, so it needs the param; nothing needs the rest. A new place is later one more trait.

### Q7. Does `std` mark the modules that are physical parts (`#[spice]`)?

(a) No. A module with a symbol is a part; one without is a sheet, or an error of the tool when it has nothing to draw. (b) Yes, a `std` attribute on each device of `std::spice`. **New syntax**:

```rust
#[PhysicalPart]
pub module Resistor(p: Electrical, n: Electrical) { r: f64; }
```

**Recommendation: (a).** The symbol already says it, and a second mark can disagree with it. A library that wants the mark declares it in two lines.

### Q8. Where does a tool read them?

(a) In the POM alone: what each file wrote. The tool works out aliases, packages and overrides itself. (b) In the POM as written, and in the metadata of the elaborated design with one resolved value per instance. (c) As (b), and a command that prints them as JSON.

What (b) gives for the example above (host output, not MSL):

```text
Top.r1  kicad_parts::Footprint("Resistor_SMD:R_0603_1608Metric")   from kicad_parts
Top.r2  kicad_parts::Footprint("Resistor_SMD:R_1206_3216Metric")   from the placement
```

**Recommendation: (b).** Every tool would otherwise rewrite the rule of Q4. `piperine-kicad` is a Rust program over `piperine-api`, and Python has the same surface; a JSON command waits for a reader that is neither.

### Q9. May a field of `Option` type be left out of a struct literal?

Today it is written out. **Today**:

```rust
pub struct Layout { pub package: str, pub rotation: f64? }
const LAYOUT: Layout = Layout { package: "R_0603", rotation: None };

module Top() {}
```

(a) It may be left out everywhere, and is `None` (2026-11-29). **New syntax**:

```rust
const LAYOUT: Layout = Layout { package: "R_0603" };
```

(b) Not in this feature.

**Recommendation: (a).** KiCad does not need it on the first day, but it lets a library add an optional field without breaking its users, and a param of `Option` type already works so. It is the easiest item to cut.

### Q10. The seven attributes the language has today (`derive`, `repr`, `derivative`, `link`, `doc`, `stage`, `on_demand`)?

(a) They stay as they are: a closed table, in lower case, with a meaning in the compiler. **Today**:

```rust
#[derive(Repr, PartialEq)] #[repr(u2)]
enum Mode { Idle, Run }

module Top() {}
```

(b) They become types of `std` too. **New syntax**:

```rust
#[Link { library: "bsim4.osdi", model: "bsim4" }]
extern "osdi" module Bsim4(d: Electrical, g: Electrical, s: Electrical, b: Electrical) {}
```

**Recommendation: (a).** `derive(Repr)` takes traits and `repr(u2)` a type, which no struct literal holds, so (b) would keep exceptions and still rewrite every source. The case tells them apart: lower case is the language, a type's name is data.

## Assumptions & Open Questions

The questions for the user are the section above. The rows below are defaults the author picked; correct any of them.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| What stands inside `#[…]` | a constructor of a struct or enum variant (§1.3.3, §1.3.6): `#[S]`, `#[S(…)]`, `#[S { … }]`, each argument a const expression | the literal forms of the language, with no call of a function | n |
| The same attribute twice on one item, in one package | `E0911` | one value per item; a list is a field of the value | n |
| An alias | takes `ModuleAttribute`, as §8.6.2 says an alias takes attributes as a module does; `Alias::p as _` names a port as seen through the alias | one part number may need other pins than its module | n |
| Order for an instance | its own value, then the alias at its head and that alias's chain, then the module; on each of them the nearer package (Q4) | the order in which params are bound (§8.6.6) | n |
| `pub` | a private item cannot be attached to (`E0161`); the ports, params and instances of a visible module can, `pub` or not | `pub` in a body is what a parent instance may use (§8.2); the host sees every member (§21 rule 5) | n |
| Conflict between packages | reported only for an item the design places | as two glob imports collide only on use (§3.4.9) | n |
| Codes | `E0904` for a wrong place, `E0161` for a name, the usual code for a value; one new code, `E0911` (free today) | fewest new codes | n |

---

## User Stories

### P1: Declare and write a typed attribute (MVP)

**User Story**: As the author of a package, I want to declare an attribute as a type and write it on my modules, ports, params and instances so that a tool gets checked data.

**Why P1**: nothing else exists without it.

**Acceptance Criteria**:

1. The system SHALL declare in `std::attributes` the traits `ModuleAttribute`, `PortAttribute`, `ParamAttribute` and `InstanceAttribute`, with no items, implementable by any crate for its own types (DAT-01; Q1, Q6)
2. WHEN `#[P]`, `#[P(…)]` or `#[P { … }]` stands on a module, alias, port, param or body `let` and `P` names a struct or an enum variant whose type implements the trait of that place THEN `piperine check` SHALL accept it (DAT-02; Q1)
3. IF the type does not implement the trait of the place THEN the system SHALL report `E0904` naming the type, the place and the missing trait (DAT-03)
4. IF the path of an attribute is not a name of A.1 and does not resolve THEN the system SHALL report `E0161` at the path (DAT-03; Q2)
5. IF an argument has the wrong type, is missing or is not a const expression THEN the system SHALL report the code the same constructor gives in a `const` item (DAT-03)
6. IF an attribute that is not of A.1 stands on any other node THEN the system SHALL report `E0904` (DAT-03; Q6)
7. IF `InstanceAttribute` data stands on a `let` whose expression is not one placement (§8.2.14) THEN the system SHALL report `E0904` (DAT-03)
8. IF one crate gives one item two values of one attribute type THEN the system SHALL report `E0911` naming both places (DAT-03)
9. The system SHALL generate the same device source for a design with attributes and for the same design without them (DAT-10)

**Independent Test**: the package of "A full example", without its `use … as _` lines, checks; each refusal is one short source with its code.

---

### P1: Attach to an item of another package (MVP)

**User Story**: As the author of a KiCad package, I want to give a symbol, pins and a footprint to the modules of `std` so that a design that imports my package is ready to draw.

**Why P1**: the user's decision 3 of `kicad-plugin`.

**Acceptance Criteria**:

1. WHEN `#[A(…)] use path as _;` is read THEN the system SHALL attach the value to the item `path` names and SHALL bring no name into scope (DAT-04; Q3)
2. WHEN the last segment follows a module or an alias THEN the system SHALL resolve it to a port, a param or a named instance of that module (DAT-04; Q3, Q5)
3. WHEN a crate of the design's package graph attaches a value THEN the value SHALL hold in the whole design, whether or not another file names that crate (DAT-04)
4. IF `path` names nothing THEN the system SHALL report `E0161` at the segment that fails (DAT-04)
5. IF a `use … as _` has no attribute, or an attribute stands on any other form of `use` (a name, a group, a glob), THEN the system SHALL report `E0904` with the correct form in the help (DAT-04)
6. WHEN several crates give one item a value of one type THEN the value of the crate that depends, directly or not, on all the others SHALL hold (DAT-05; Q4)
7. IF there is no such crate and the design places the item THEN the system SHALL report `E0911`, naming the crates and showing the line that settles it (DAT-05; Q4)

**Independent Test**: three packages on disk (a design, two libraries that both describe `Resistor`): `E0911`; one line in the design settles it.

---

### P1: Override for one instance (MVP)

**User Story**: As a designer, I want another footprint for one resistor so that a power resistor is not drawn as a 0603.

**Why P1**: the user's decision 4 of `kicad-plugin`.

**Acceptance Criteria**:

1. WHEN a body `let` that places a module carries an attribute THEN that value SHALL hold for the instance it names, and the module's other instances SHALL keep theirs (DAT-06; Q5)
2. WHEN an instance has no value of its own THEN the value of the alias at its head SHALL hold, then of the alias's chain from the nearest to the farthest, then of the module (DAT-06)
3. WHEN the `let` stands in a generation `for` THEN the value SHALL hold for every element (DAT-06)
4. WHEN an attribute is attached to `Module::instance` THEN it SHALL hold for that instance in every placement of `Module` (DAT-06; Q5)

**Independent Test**: a design with a plain, an aliased, an overridden and a generated resistor; the metadata shows the four expected footprints.

---

### P1: Read the attributes (MVP)

**User Story**: As the author of a tool, I want the written and the resolved attributes so that I need not know the rules of the language.

**Why P1**: without a reader the attributes do nothing.

**Acceptance Criteria**:

1. WHEN a tool calls `Reflect::attributes` on a declaration THEN the POM SHALL return the attributes written on it and no other, each with its path resolved and its arguments as authored expressions (DAT-07)
2. WHEN a tool asks the POM for the attachments of a declaration THEN the POM SHALL return each value with the `use` and the crate that wrote it, by a derived walk that stores nothing (DAT-07)
3. The system SHALL rebuild from the POM a syntax tree equal to the parser's for every new form (DAT-07)
4. WHEN a design is elaborated THEN its metadata SHALL list, for each instance path, its attributes and those of its ports and params: the type's full path with its crate, the evaluated value, and the origin (`placement`, `alias <path>`, `module`, and the attaching crate when there is one) (DAT-08; Q8)
5. The system SHALL give the Python host the same list, with its row in `host_surface.tsv` (DAT-08)
6. WHEN an attribute is absent THEN the metadata SHALL list none, and SHALL NOT invent a default (DAT-08)

**Independent Test**: a Rust and a Python test print the table of Q8 for the full example.

---

### P2: Leave out an optional field

**User Story**: As the author of a library, I want to add an optional field to my attribute without breaking the designs that write it.

**Why P2**: decided as a general rule, but the KiCad case works without it.

**Acceptance Criteria**:

1. WHEN a struct expression, of a struct or of a variant, leaves out a named field of `Option` type THEN the field SHALL be `None`, in an attribute and in every other place (DAT-09; Q9)
2. IF it leaves out a field of another type THEN the system SHALL report `E0186`, as today (DAT-09)

**Independent Test**: the `Layout` of Q9 with and without `rotation` gives one value.

---

### P2: Documents and tools agree

**User Story**: As a reader of the specification, I want one account of attributes.

**Why P2**: rule 1 of `CLAUDE.md`; it follows the behaviour.

**Acceptance Criteria**:

1. The system SHALL amend `docs/spec` at A.1, A.4, A.6, B.3 (`attr`, `port`, `use_tree`), B.3.6, §1.3.3, §3.4.12, §8.1, §8.2, §8.6.2, §21 and §22, and G.61, which says that attributes are no extension point (DAT-11)
2. The system SHALL describe the new forms in `docs/pom` and in one section of the Book, each listing held by a test (DAT-11)
3. WHEN `piperine fmt` formats a file with the new forms THEN the result SHALL parse to the same tree (DAT-11)

**Independent Test**: the spec corpus, the POM's listings and the target `book`.

---

## Edge Cases

- WHEN a type is named as an attribute of A.1 (`struct link`) THEN `#[link(…)]` SHALL mean the row of A.1 (DAT-03)
- WHEN an instance is anonymous THEN it SHALL take the values of its alias or module (DAT-06)
- WHEN an instance is placed through a template value or a template param THEN it SHALL take the values of the module it places, since no alias stands at its head (DAT-06)
- WHEN a generation arm is pruned THEN the metadata SHALL list no attribute of its instances (DAT-08)
- WHEN a package attaches to an item of `std::spice` THEN the system SHALL read that file of `std` in every design that depends on the package (§3.6.2); the design phase measures the cost for a package that covers all of `std::spice` (DAT-04)
- IF an attribute stands on a `let` of a behavior block THEN the system SHALL report `E0904` (DAT-03)
- IF a crate attaches to an item of a crate it does not depend on THEN the system SHALL report `E0161` (§3.6.12) (DAT-04)

Implicit requirements: input validation is DAT-03; duplicates and ordering are DAT-05; observability is the origin of DAT-08. Remaining dimensions N/A for this scope: nothing here runs, waits, stores or reaches a network.

## Requirement Traceability

| Requirement ID | Story | Questions | Status |
| -------------- | ----- | --------- | ------ |
| DAT-01 | P1: Declare and write | Q1, Q6, Q7 | Pending |
| DAT-02 | P1: Declare and write | Q1, Q10 | Pending |
| DAT-03 | P1: Declare and write (refusals) | Q2, Q6 | Pending |
| DAT-04 | P1: Attach | Q3 | Pending |
| DAT-05 | P1: Attach (which one holds) | Q4 | Pending |
| DAT-06 | P1: Override | Q5 | Pending |
| DAT-07 | P1: Read (POM) | Q8 | Pending |
| DAT-08 | P1: Read (metadata, both hosts) | Q8 | Pending |
| DAT-09 | P2: Leave out a field | Q9 | Pending |
| DAT-10 | P1: Declare and write (no effect on the simulation) | none | Pending |
| DAT-11 | P2: Documents | all | Pending |

**Coverage:** 11 total, 0 mapped to tasks (no plan before the approval).

## What `kicad-plugin` needs, and where it is

| Need (`kicad-plugin/idea.md`) | Requirement |
| ----------------------------- | ----------- |
| Symbol and footprint as separate attributes, declared by its own package | DAT-01, DAT-02 |
| A symbol for a `std` module it does not own | DAT-04 |
| Pins of the symbol; `Sim.Pins`, `Sim.Params` | DAT-02 on ports and params, DAT-04 |
| A default footprint, overridden per design or per instance | DAT-05, DAT-06 |
| Sheets that mirror the POM | DAT-07, and the instance paths of DAT-08 |

## Sources

- `.specs/features/design-attributes/idea.md`, `.specs/features/kicad-plugin/idea.md` - the user's decisions
- `docs/spec` A.1, A.4, B.3, §1.3, §3.1, §3.4, §3.6, §3.7, §8.2, §8.6, §21; `docs/pom` - the rules of today
- `cli-packages` CLP-09 on `origin/feature/cli-packages` - how a tool is started

## Success Criteria

- [ ] The full example checks, and both hosts read from it the table of Q8.
- [ ] A package outside the repository gives symbols to `std::spice` with no change to `std`.
- [ ] The full gate passes with no numeric result moved.
