# Extensions Specification

**Status**: Specified + Designed 2026-12-10; tasks pending (written before execution)

**Supersedes**: `.specs/features/device-plugins/idea.md`, `.specs/features/cli-packages/spec.md` and `.specs/features/foreign-models/spec.md`. Their requirement ids (CLP-nn, FM-nn) are cited below only to show where each one went.

**Source of the decisions**: the final modelling document "Pacotes que estendem o Piperine" (Claude artifact `436e1bbe-94da-4395-8ebf-33a685ee06b9`, version `1796854240-9716`, 2026-12-10), questions Q1 to Q20, all decided; the user's five binding decisions of 2026-12-10; and the user's two target decisions of the same day (prebuilt artifacts are tagged per machine target; one package ships many targets). Where this spec departs from the modelling document, the row is in "Differences from the source" and, when the departure is a decision, in "AFK decisions".

**Approval**: not yet approved by the user. The `**Approved**:` line is written when the user approves, before the tasks phase.

**Size**: Complex. About 95 tasks in eight phases (F0 to F7), delivered in three merges (M1, M2, M3). `design.md` holds the phase outline.

## Problem Statement

A Piperine package can hold one thing today: an MSL library (`src/lib.msl`), reached by a `path` or `git` dependency that the author adds by editing `Piperine.toml` by hand. A device that is not written in MSL (an MCU emulator, a co-simulated block, a compiled Verilog-A model) has one door, `CircuitBuilder::device`, a Rust call that only tests and fixtures use; `extern` modules parse and reflect and are then refused with `P0001`. The command line has no `add`, `remove`, `tree`, `update`, `--locked` or `--offline`, and no way for a team to ship a tool beside the built-in commands.

Three planned features covered this ground with three specs that shared five decisions (the manifest, the lockfile, how `#[link]` finds its file, trust, and the check of a declaration against a binary) and contradicted each other and the two specifications in seven places (C1 to C7 of the modelling document). This feature replaces them with one model: **a package has exactly three capabilities**, and one load path serves every binary device.

## Goals

- [ ] A package provides MSL libraries, and the command line manages packages: `add`, `remove`, `tree`, `update`, `--locked`, `--offline` (merge M1).
- [ ] A package provides binary devices and co-simulation: a library of the device ABI placed from MSL through `extern "device"`, the `"cosim"` profile of it, and OSDI models through an in-tree adapter (merges M2 and M3).
- [ ] A package provides command-line scripts and tools, run as `piperine <name>` (merge M3).
- [ ] Trust is trust-on-first-use through the lockfile: the first use records a pin silently, a later mismatch is an error, `--locked` adds nothing.
- [ ] A prebuilt artifact is tagged with its machine target; one package ships artifacts for many targets; a file of the wrong format or architecture is a named error and never a crash.
- [ ] A library built against another device contract is refused by name before any of its code runs.

## The user's binding decisions (2026-12-10)

| # | Decision |
| - | -------- |
| U1 | A package has exactly three capabilities: it provides MSL libraries; it provides binary devices or co-simulation (OSDI enters as a binary device through an adapter); it provides CLI scripts and tools. |
| U2 | `cli-packages` carries no add-ons. ngspice raw output, PNG and terminal plots go to a later feature `run-outputs`. The REPL goes to the host features. |
| U3 | Native functions (`extern "C" fn`, `#[derivative]`, `[native]`) are out. They stay refused with `P0001`. GAPS L12 gets the owner `native-functions`, a new ROADMAP row. |
| U4 | Trust is TOFU through the lockfile. The first use records the pin silently; a later mismatch is an error; `--locked` is for CI. A cargo-built artifact pins its input (commit, `Cargo.lock` hash, rustc version), in the style of `Cargo.lock`. A prebuilt binary and an `.osdi` file pin their output sha256. Amended by AFK-8: the rustc version leaves the pin and joins the local cache key. |
| U5 | The licence is the project author's choice. SPDX is shown and never blocks. Plugins run in-process in v1; out-of-process comes later and only for crash isolation. |
| U6 | A prebuilt artifact is tagged per machine target, the Rust target triple, plus optional CPU features. The host picks the artifact of its own target; with none, it builds from source when the package gives a source and cargo is there; otherwise a named error lists the targets offered and the host's. The lockfile pins per (artifact, target). Before `dlopen` the loader checks the file's format and architecture. The ABI fingerprint sits beside the target, not instead of it. `.osdi` files are native code and follow the same rules. |
| U7 | Many targets in one package is a first-class case: the manifest holds, per device library or tool, a table of target to artifact; a helper command builds every listed target and fills the table. |

## Out of Scope

| Feature | Owner | Reason |
| ------- | ----- | ------ |
| ngspice raw output, PNG plots, terminal plots (CLP-06 to CLP-08) | `run-outputs` (new ROADMAP row) | U2: no add-ons in this feature |
| The REPL (CLP-10) | `host-iii` (Rust line shell) and `python-host` (Python) | U2 |
| Native functions: `extern "C" fn`, `#[derivative]`, the `[native]` manifest table, `E0123`, `E0124` (FM-01 to FM-04) | `native-functions` (new ROADMAP row), GAPS L12 | U3; they stay `P0001` (DOC-05 holds the refusal) |
| Snapshot and restore of opaque state, the validity window of an input, cheaper wakes, the sink filter of a device's internal events | `arduino-simulator` | Q17: only the MCU simulators consume them |
| An AVR core, an ESP32 or Renode plugin | `arduino-simulator`, `esp32-simulator` | Own features; this one gives them the mechanism |
| A package registry, `piperine publish`, semver selection | after v1 | Q11: Part I §3.6.12 stays as it is |
| Out-of-process plugins | after v1 | U5: later, and only for crash isolation |
| Trust prompts, declared permissions, author signatures | none | U4: TOFU without a prompt is the decision |
| Compiling Verilog-A to OSDI | none (OpenVAF, outside Piperine) | Q14: the toolchain loads the compiler's output |
| `piperine spice-import` (SPICE source to MSL) | a client of capability 3, after `ngspice-models` | Q16: a tool, not a deliverable here |
| Templating an extern module, `Fn(P)` bounds over it (§8.5.12) beyond what `generics` already gives every module | `spec-closure` | An extern module is "a module in every other respect"; this feature adds no template rule |
| A fat container (one file holding several targets) | none | AFK-5: one file per target |
| Embedded Python in the host, plugin hooks inside the pipeline | none | Q13: a tool is an executable; there is no tool ABI |
| A general `str` param on an MSL module (GAPS L93) | `spec-closure` | This feature needs a text param on an extern module only (DEV-10) |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Q1 feature boundary | one feature, one spec, one design, one MD record; three merges M1 to M3 | modelling document Q1 | y - orchestrator, delegated |
| Q2 what leaves `cli-packages` | raw, PNG, terminal plot to `run-outputs`; REPL to the host features | U2 | y - user |
| Q3 checkable ABI | a fingerprint of the `piperine-abi` sources in `Library`, checked on every library the cache did not build; ABI release 1.0 closes the feature | modelling document Q3 | y - orchestrator, delegated |
| Q4 ABI string | `"device"` is the native ABI; `"cosim"` is a profile of it; `"osdi"` goes through the adapter | modelling document Q4 | y - orchestrator, delegated |
| Q5 `#[link]` | a bare name is `[device-libraries.<name>]` of the declaring package; a path is relative to the source file | modelling document Q5 | y - orchestrator, delegated |
| Q6 where the declaration is checked | in the host, after elaboration and before the run; `piperine check` checks when the artifact is already there | modelling document Q6; elaboration stays pure | y - orchestrator, delegated |
| Q7 who writes the declaration | `piperine plugin stub` generates it from the binary; the author reviews and commits it; the load checks it | modelling document Q7 | y - orchestrator, delegated |
| Q8 how a binary device is built | the prebuilt of the host's target when there is one; else `cargo build` with the user's cargo | modelling document Q8, U6 | y - user (U6) |
| Q9 isolation | in-process; the library flag `SERIAL_INSTANCES` for opaque state | U5 | y - user |
| Q10 trust | TOFU through the lockfile, no prompt, no permissions | U4 | y - user |
| Q11 registry | none in v1; `git` and `path`; one version of a package in the graph | modelling document Q11 | y - orchestrator, delegated |
| Q12 package kinds | the three capabilities, deduced from tables and files; no `kind` key | U1 | y - user |
| Q13 CLI extensions | `piperine-<name>`: the project's dependency tools, then `$PIPERINE_HOME/bin`, then `PATH` | modelling document Q13 | y - orchestrator, delegated |
| Q14 the OSDI adapter | an in-tree crate `piperine-osdi`, built into the host | modelling document Q14 | y - orchestrator, delegated |
| Q15 internal nodes of an OSDI model | private potential pins, an ABI addition | modelling document Q15 (T89 of `device-abi-simplification`) | y - orchestrator, delegated |
| Q16 SPICE import | a tool, after `ngspice-models`, not delivered here | modelling document Q16 | y - orchestrator, delegated |
| Q17 MCU additions | here: the text param, the `HORIZON` fix (R5), the bench V17; the rest in `arduino-simulator` | modelling document Q17 | y - orchestrator, delegated |
| Q18 licence | `license` (SPDX) shown by `add` and `tree --licenses`; never blocks | U5 | y - user |
| Q19 name | `extensions` | modelling document Q19 | y - orchestrator, delegated |
| Q20 what TOFU pins for a cargo-built artifact | the input: commit and sha256 of `Cargo.lock`; the rustc version and the host target are part of the local cache key, where the output hash also stays | U4, amended by AFK-8 | y - user for the input pin; n - AFK-8 for the rustc version |
| AFK-1 the text type | `str`, not `&str` | see AFK decisions | n - for the user's review |
| AFK-2 the interpreter's refusal (FM-15) | no requirement: `interpreter-removal` runs first | see AFK decisions | n - for the user's review |
| AFK-3 a package without `src/lib.msl` | still `E0175`: every package holds its crate | see AFK decisions | n - for the user's review |
| AFK-4 the fingerprint at release 1.0 | the field stays in `Library` and is 0 from 1.0 on | see AFK decisions | n - for the user's review |
| AFK-5 a fat container | none: one file per target, in a directory or behind a URL | see AFK decisions | n - for the user's review |
| AFK-6 §8.5.15 (`A2D`/`D2A` in front of analog pins) | applies to `"cosim"` only | see AFK decisions | n - for the user's review |
| AFK-7 a built artifact of a `path` package | not pinned, as a `path` package is not locked | see AFK decisions | n - for the user's review |
| AFK-8 the rustc version of a cargo-built artifact | out of the pin; in the local cache key with the host target | see AFK decisions | n - for the user's review |
| The host's target | the triple the running `piperine` was built for; matching is by exact triple | U6; today's `Toolchain::host_target` knows five triples and names Windows `x86_64-pc-windows-gnu` | n - planner |
| Telling a name from a path in `#[link]` | the string is a library name when it is an identifier (A.1); anything else is a path. A file with an identifier's spelling is written `./name` | Q5 leaves the test unsaid; an identifier holds no `/` and no `.` | n - planner |
| A relative path inside a text param | passed unchanged; the device resolves it against the process's working directory | the ABI passes bytes; a resolution rule belongs to the feature that reads files (`arduino-simulator`) | n - planner |
| A v1 lockfile | read as it is; the next write renders `version = 2`; under `--locked` a v1 lockfile that needs no addition is accepted | no user rewrites a lockfile by hand | n - planner |
| What `piperine check` does with artifacts | checks a declaration when its artifact is already in the cache or is a file path; never builds, fetches or writes an artifact pin; prints one note per library it could not check | Q6; `check` stays fast and offline-safe | n - planner |
| Exit codes | 0 success; 1 a refused or failed command; 2 a usage error | `crates/piperine-cli/src/exit.rs`, as `cli-packages` assumed | n - planner |
| New error codes | `E0177`, `E0178`, `E0179` (the three free codes of the package block) | `design.md` "Error-code plan"; F0 confirms each is still free | n - planner |
| GAPS V17 and MD-91 | both arrive with `digital-performance`; this spec cites them by name | the modelling document was written against that branch | y - code |

**Open questions:** none - all resolved or logged above. The eight AFK rows are decided and wait for the user's review.

### AFK decisions

Each was found where the modelling document disagrees with the code or the specifications. Each is an **AFK decision 2026-12-10, approved by the orchestrator, for the user's review**.

| # | Question | Options | Taken |
| - | -------- | ------- | ----- |
| AFK-1 | The modelling document writes a text param as `firmware: &str`. Appendix G row V5 removed `&str` and lifetimes: the text type is `str` (§1.2.9). A `str` param of any module is `P0001` today (GAPS L93, owner `spec-closure`). | (a) `str` on an extern module only, added by this feature; a general `str` param stays L93. (b) wait for `spec-closure` to deliver `str` params everywhere. (c) keep text out and pass a firmware image as bytes. | **(a)**. The spelling follows the spec; the feature does not depend on how L93 is closed, and takes L93's implementation when it lands first. |
| AFK-2 | The modelling document keeps FM-15, "refused on the interpreter". `interpreter-removal` runs before this feature and removes the interpreter and the backend concept. | (a) no requirement. (b) a requirement that holds only while the interpreter exists. | **(a)**. If the order changes and the interpreter is still there, F2 adds one refusal by name (rule 2, fail loud) as a task, not as a requirement. |
| AFK-3 | The modelling document says a package "may have one, two or three capabilities" and deduces capability 1 from `src/lib.msl`. Part I §3.6 says a package "holds one crate" and a package without `src/lib.msl` is `E0175`. | (a) keep `E0175`: every package has its crate root, which may be empty; a tools-only package ships an empty `src/lib.msl`. (b) amend §3.6.2 and `E0175`: a package with `[device-libraries]` or `[tools]` may have no crate. | **(a)**. No amendment, one empty file, and a dependency key always names a crate. `tree` prints the tag `msl` only when the crate root declares at least one `pub` item. |
| AFK-4 | The modelling document says the fingerprint "disappears at release 1.0". Then a 1.0 host cannot tell a pre-release library (same symbol, `minor` 0) from a released one. | (a) the field stays in `Library`; a released contract writes 0; a loader of a released contract refuses any other value. (b) remove the field at 1.0. (c) a second exported symbol that 1.0 drops. | **(a)**. The comparison ends at 1.0, the refusal of pre-release libraries does not. |
| AFK-5 | The user asked whether one file should hold several targets (a universal binary, an archive with one member per target). | (a) no container: one file per target, at a `path` inside the package or behind a `url`; `piperine prebuild` lays them out as `prebuilt/<target>/<file>`. (b) an archive with one member per target. (c) fat binaries. | **(a)**. A `cdylib` universal binary exists on macOS only; an archive adds an unpack step and a second hash; a git package already is the archive. |
| AFK-6 | §8.5.15 says "a foreign model with analog pins sits behind `A2D` and `D2A`". An `extern "device"` module has analog pins of its own (the AVR's ADC pin). | (a) §8.5.15 applies to `"cosim"` only. (b) strike §8.5.15. | **(a)**. The rule was written for a discrete-only co-simulator, and stays true for it. |
| AFK-7 | U4 pins a cargo-built artifact by its inputs, the commit first. A `path` package has no commit and no `[[package]]` entry. | (a) a built artifact of a `path` package is not pinned: it is the user's working tree, rebuilt when its sources change. (b) pin `Cargo.lock` without a commit. | **(a)**. It is the rule `path` packages already follow. A prebuilt file and an `.osdi` file are pinned by sha256 wherever they live (U4). |
| AFK-8 | U4 puts the rustc version in the pin of a cargo-built artifact. Then two developers, or a developer and CI, with different compilers get `E0177` on the same sources, and a real `Cargo.lock` records no compiler. This departs from U4 as the user stated it. | (a) the pin is the commit and the `Cargo.lock` hash; the rustc version and the host target are part of the local cache key, so another compiler rebuilds. (b) keep the rustc version in the pin, as U4 says. | **(a)**, decided by the orchestrator. The pin says which source is trusted; the compiler is the machine's own, like the target. |

### Implicit-requirement dimensions

- **Input validation and bounds**: PKG-01 AC 3 to 5, PKG-07, DEV-01, DEV-04, ART-01, TOOL-02.
- **Failure and partial-failure states**: PKG-01 AC 6 (a failed resolve changes nothing), ART-03 AC 2 (a download that does not hash is deleted), DEV-05 AC 3 (a failed build), DEV-13 (a fault inside a device).
- **Idempotency, retry, duplicates**: PKG-04 AC 4 (`update` with nothing new), ART-04 AC 3 (a second use writes nothing), ART-11 AC 2 (one cache entry per content), OSD-02 AC 4 (one load per file).
- **Auth boundaries and rate limits**: N/A because git authentication is the user's git configuration, a prebuilt URL is fetched without credentials, and trust is ART-04 to ART-06.
- **Concurrency and ordering**: DEV-12 (`SERIAL_INSTANCES`), COS-05 (a step is never undone), ART-11 AC 3 (two processes filling the cache).
- **Data lifecycle and expiry**: PKG-08 (lockfile v1 to v2), ART-11 AC 4 (`clean` removes the plugin cache), DOC-02 (the fingerprint at release 1.0).
- **Observability**: PKG-03 (`tree`), ART-12 (the native notice of `add`), TOOL-05 (`--list`), OSD-06 (foreign names in the metadata).
- **External-dependency failure**: PKG-06 (no network), ART-02 AC 3 and 4 (no prebuilt, no cargo), OSD-04 AC 3 (`openvaf` absent).
- **State-transition integrity**: ART-04 to ART-07 (the TOFU states), OSD-08 (a reshape during a run).

---

## User Stories

Requirement ids are `<group>-<nn>`. The groups: `PKG` capability 1 (merge M1); `DEV`, `COS`, `ART` capability 2 (merge M2); `OSD` capability 2 (merge M3); `TOOL` capability 3 (merge M3); `DOC` the closing (merge M3).

### P1: Capability 1, MSL libraries and package management (merge M1) ⭐ MVP

**User Story**: As a package author, I want to add, remove, inspect and update dependencies from the command line and freeze them in CI, so that I never hand-edit `Piperine.toml` for a dependency and a build uses exactly what the lockfile says.

**Why P1**: GAPS H10. It delivers value alone, and capabilities 2 and 3 stand on its manifest and lockfile.

**PKG-01. `piperine add`** (CLP-01)

**Acceptance Criteria**:

1. WHEN `piperine add <name> --git <url> --tag <tag>` runs in a package THEN the system SHALL add the dependency to `[dependencies]`, resolve it, write the lockfile and exit 0.
2. WHEN `piperine add --path <dir>` runs without a name THEN the system SHALL add a path dependency named by the `[package] name` of the package at `<dir>`.
3. IF the dependency's name is already a key of `[dependencies]` THEN the system SHALL exit 1 naming it and leave the manifest and the lockfile byte-identical.
4. IF `--git` is given with more than one of `--rev`, `--tag` and `--branch`, or `--git` and `--path` are both given THEN the system SHALL exit 2 naming the flags.
5. IF `--path` names a directory with no `Piperine.toml` THEN the system SHALL exit 1 with `E0172`.
6. IF the resolution fails THEN the system SHALL leave `Piperine.toml` and `Piperine.lock` byte-identical and exit 1 with the resolver's error.
7. The system SHALL keep every comment and every untouched line of `Piperine.toml` byte-identical when it adds or removes a dependency.
8. WHEN `piperine add` runs outside a package THEN the system SHALL exit 1 with `E0170` naming the directory.

**PKG-02. `piperine remove`** (CLP-02)

**Acceptance Criteria**:

1. WHEN `piperine remove <name>` runs THEN the system SHALL remove the dependency from `[dependencies]`, remove from the lockfile every `[[package]]` and `[[artifact]]` entry that no remaining dependency reaches, and exit 0.
2. IF `<name>` is not a key of `[dependencies]` THEN the system SHALL exit 1 naming it and listing the keys.
3. WHEN `piperine add --path ../rc` and then `piperine remove rc` run in a copy of `examples/buck` THEN `Piperine.toml` SHALL be byte-identical to its start.

**PKG-03. `piperine tree`** (CLP-03)

**Acceptance Criteria**:

1. WHEN `piperine tree` runs THEN the system SHALL print the root package, then each dependency indented under its dependent with its version and its source (a path, or a git URL and the locked commit's first 7 digits), and a package seen twice marked `(*)` after its first listing.
2. The system SHALL print after each package the capabilities it has, in square brackets: `msl`, `device-library <name>` per entry of `[device-libraries]`, `tool <name>` per entry of `[tools]`.
3. WHERE `--licenses` is given the system SHALL print each package's `license` value in parentheses after its version, and `(no license)` for a package without the key.
4. WHEN `piperine tree` runs in a package with no dependency THEN the system SHALL print the root package's line only.

**PKG-04. `piperine update`** (CLP-03, CLP-04)

**Acceptance Criteria**:

1. WHEN `piperine update` runs THEN the system SHALL resolve every git dependency again to the current commit of its `branch` or `tag`, rewrite the lockfile, and print one line per package whose commit changed, with both commits.
2. WHEN `piperine update <name>` runs THEN the system SHALL update that package, and the `[[artifact]]` entries of that package, and nothing else.
3. WHEN a dependency is pinned by `rev` THEN `piperine update` SHALL leave its commit unchanged.
4. WHEN nothing changed upstream THEN `piperine update` SHALL leave the lockfile byte-identical and print nothing.
5. IF `<name>` names no package of the graph THEN the system SHALL exit 1 naming it and listing the packages.

**PKG-05. `--locked`** (CLP-05)

**Acceptance Criteria**:

1. WHERE `--locked` is given to `check`, `build`, `run`, `test` or `tree` the system SHALL fail with exit 1 and `E0178`, naming the first package whose entry is missing or would change, and SHALL write nothing.
2. IF `--locked` is given and there is no `Piperine.lock` while the graph holds a git package THEN the system SHALL exit 1 with `E0178` naming the missing file.
3. WHEN `--locked` is given and every package of the graph has its entry THEN the system SHALL run the command and leave the lockfile byte-identical.

**PKG-06. `--offline`** (CLP-05)

**Acceptance Criteria**:

1. WHERE `--offline` is given the system SHALL make no network access and take each git package from the checkout of its locked commit.
2. IF `--offline` is given and the checkout of a git package's locked commit is absent THEN the system SHALL exit 1 with `E0178` naming the package and the commit.
3. IF `--offline` is given and a git package has no lockfile entry THEN the system SHALL exit 1 with `E0178` naming the package.
4. WHEN the checkouts are present and the git URL is unreachable THEN `piperine build --offline --locked` SHALL succeed in `examples/buck` given a git dependency.

**PKG-07. Manifest keys `license` and `piperine`** (Q18, §3.6.3)

**Acceptance Criteria**:

1. WHEN a manifest gives `[package] license = "<text>"` THEN the system SHALL accept any non-empty string and carry it to `tree --licenses`, `add` and the lockfile.
2. The system SHALL never refuse, warn about or delay a command because of the value of `license`.
3. WHEN a manifest gives `[package] piperine = "<requirement>"` in a form of the requirement table of §3.6 THEN the system SHALL compare it with the running host's version before it resolves that package's dependencies or builds anything of it.
4. IF the host's version does not satisfy a package's `piperine` requirement THEN the system SHALL exit 1 with `E0173` naming the package, the requirement and the host's version.
5. IF `license` is not a string or is empty, or `piperine` is not a requirement of the table THEN the system SHALL report `E0171` naming the key.

**PKG-08. Lockfile version 2** (§3.6.13, §3.6.14)

**Acceptance Criteria**:

1. WHEN the system writes a lockfile THEN it SHALL write `version = 2`, one `[[package]]` per git package with `name`, `version`, `source`, `commit` and, when the package gives one, `license`, sorted by `name` then `source`.
2. WHEN the system reads a lockfile with `version = 1` THEN it SHALL use its entries as version 2 entries without `license`.
3. IF a lockfile gives a `version` other than 1 or 2, an unknown key, or a value of the wrong form THEN the system SHALL report `E0176` naming the entry and the key.
4. WHEN a locked package's source equals a dependency's and its recorded commit is used THEN the system SHALL leave the `[[package]]` entry byte-identical on the next write.

**PKG-09. One version of a package in the graph** (Q11)

**Acceptance Criteria**:

1. IF two dependencies of the graph locate packages of one `[package] name` at different sources or commits THEN the system SHALL exit 1 with `E0173` naming the package and both dependency paths from the root.
2. WHEN two dependencies locate the same package (§3.6.10) THEN the system SHALL keep naming one crate for both, as it does today.

**PKG-10. A root file whose stem is a keyword** (GAPS H18)

**Acceptance Criteria**:

1. WHEN `piperine check module.msl` runs on a single root file whose stem is a keyword or `std` THEN the system SHALL name the crate with a `_` appended and check the file, as §3.6.4 says.
2. The system SHALL report `E0171` for such a stem only where §3.6.4 forbids the name: a `[package] name` or a dependency key that is a keyword or `std`.

**Independent Test**: a package with a git dependency on a local bare repository: `add`, `tree`, a new commit, `update`, `build --locked --offline` with the remote removed, `remove`; every step asserted on the manifest's and the lockfile's bytes.

---

### P1: Capability 2, binary devices from MSL (merge M2) ⭐ MVP

**User Story**: As a designer, I want to place a device that was not written in MSL (an emulator, a hand-written model) like any module, by importing a package, so that my design uses it with no attribute and no host code on my side.

**Why P1**: GAPS L33; `device-plugins` gap 1 and FM-05 to FM-07 are the same requirement. `arduino-simulator` and `esp32-simulator` wait on it.

**DEV-01. The declaration of an extern module** (§8.5.7, §8.5.8, Q4)

**Acceptance Criteria**:

1. WHEN a source declares `#[link(…)] extern "device" module`, `extern "cosim" module` or `extern "osdi" module` with a body that lists params only THEN the checker SHALL accept it and reflect it in the POM as written.
2. IF an extern module's ABI string is other than `"device"`, `"cosim"`, `"osdi"` or, in the crate `std`, `"intrinsic"` THEN the system SHALL report `E0371` naming the string and the three strings a package may write.
3. IF an extern module has a body item that is not a param, or has a result, or has a value input THEN the system SHALL report `E0370` naming the item.
4. IF an extern module of an ABI string other than `"intrinsic"` has no `#[link]` THEN the system SHALL report `E0372` naming the module.
5. IF `#[link]` has a key other than `model`, or its first argument is not a string literal THEN the system SHALL report `E0372` naming the argument.
6. The system SHALL place an extern module wherever a module may be placed, with positional ports and named params, as §8.5.12 says.

**DEV-02. How `#[link]` finds its artifact** (§8.5.9, Q5)

**Acceptance Criteria**:

1. WHEN the first argument of `#[link]` is an identifier THEN the system SHALL read it as the entry `[device-libraries.<name>]` of the manifest of the package that holds the declaration.
2. WHEN the first argument of `#[link]` is not an identifier THEN the system SHALL read it as a path, relative to the directory of the source file that holds the `#[link]`.
3. IF `#[link]` names a library that the declaring package's manifest does not declare THEN the system SHALL report `E0372` naming the library and the libraries the manifest declares.
4. WHEN `#[link]` gives no `model` and the library holds exactly one device type THEN the system SHALL use that device type.
5. IF `#[link]` gives no `model` and the library holds several device types, or gives a `model` the library does not hold THEN the system SHALL report `E0372` at the span of the `#[link]`, naming the device types the library holds.

**DEV-03. A foreign instance in the IR** (Q6, CLAUDE.md "the POM mirrors the source")

**Acceptance Criteria**:

1. WHEN a design that places an extern module is elaborated THEN the elaborator SHALL emit a foreign body in the IR that holds the ABI string, the link target (the package and library name, or the resolved path), the model name, the declared ports and the declared params, and SHALL leave the POM unchanged.
2. The front end (`piperine-language`, `piperine-ir`, `piperine-plan`) SHALL never open, hash or read a foreign artifact.
3. WHEN the IR of a design with a foreign body is printed and parsed back THEN the parsed IR SHALL equal the first.
4. WHEN two placements name the same extern module THEN the IR SHALL hold one foreign body and two instances of it.

**DEV-04. The manifest table `[device-libraries]`** (Q12, U6, U7)

**Acceptance Criteria**:

1. WHEN a manifest gives `[device-libraries.<name>]` with `crate = "<dir>"` THEN the system SHALL read `<dir>`, relative to the manifest, as a cargo package that builds a `cdylib`.
2. WHEN a manifest gives `[device-libraries.<name>.prebuilt]` THEN the system SHALL read each of its keys as a target triple and each value as an artifact with exactly one of `path` and `url`, a `sha256` of 64 lowercase hexadecimal digits, and an optional `features` array of CPU feature names.
3. IF an entry of `[device-libraries]` has neither `crate` nor a `prebuilt` entry, a name that is no identifier, an unknown key, an artifact with both or neither of `path` and `url`, or a `sha256` of another form THEN the system SHALL report `E0171` naming the table and the key.
4. WHEN a manifest gives `[device-libraries.<name>]` with `format = "osdi"` THEN the system SHALL read its artifacts as OSDI files, and SHALL refuse `crate` beside it with `E0171`.
5. The system SHALL read `[device-libraries]` in a dependency's manifest as it does in the root's.

**DEV-05. Building a device library from source** (Q8)

**Acceptance Criteria**:

1. WHEN a device library has no prebuilt artifact for the host's target and gives a `crate` THEN the system SHALL run the user's `cargo build --release` in that crate with a target directory inside the Piperine cache, and take the `cdylib` it produces.
2. IF no `cargo` is found THEN the system SHALL exit 1 with `E0179` naming the library, the host's target and both ways out: install Rust, or ask the author for a prebuilt artifact.
3. IF `cargo build` fails THEN the system SHALL exit 1 with `E0179` naming the library and show cargo's own output.
4. WHEN the inputs of a built library (the package's commit or, for a path package, the crate's files; `Cargo.lock`; the rustc version; the host's target) are unchanged since the last build THEN the system SHALL load the cached output without running cargo.
5. WHEN the rustc version differs from the one that built the cached output and the pinned commit and `Cargo.lock` are unchanged THEN the system SHALL build again, keep the lockfile byte-identical and SHALL NOT report `E0177`.

**DEV-06. Loading a device library** (ABI §2.1, §11.1, §11.3, U6)

**Acceptance Criteria**:

1. WHEN the host loads a device library that the transpiler's cache did not build THEN it SHALL, in this order, compare the file's sha256 with the expected one, check the file's format and architecture (ART-08), open it, read `Library.size` and `Library.minor`, compare the fingerprint (DEV-11), and only then read anything else.
2. IF the file's sha256 differs from the expected one THEN the system SHALL refuse the library before opening it, naming the file and both hashes.
3. IF the library does not export `piperine_abi_1`, or its `size` is under the `Library` the host reads, or its `minor` is newer than the host's THEN the system SHALL report `E0372` naming the file and the cause.
4. The system SHALL keep a loaded library open until the process ends.
5. WHEN two extern modules name the same library THEN the system SHALL load it once.

**DEV-07. Checking a declaration against its binary** (§8.5.10, Q6)

**Acceptance Criteria**:

1. WHEN a session opens a design with a foreign body THEN the host SHALL check the declaration against the default shape of the named device type before any instance is created.
2. IF the declared ports differ from the shape's `PORT` pins in number, in the kind at a position (continuous or discrete), in the layout of a discrete port's type or in the direction of a discrete port THEN the system SHALL report `E0373` at the span of the first port that differs, naming what the declaration says and what the shape says.
3. IF a declared param names no `PARAMETER` pin of the shape, or its type's layout differs from the pin's THEN the system SHALL report `E0373` at the span of that param.
4. WHEN the shape has a parameter that the declaration does not list THEN the system SHALL create the instance with that parameter's own default and SHALL NOT report it.
5. WHEN `piperine check` runs and a foreign body's artifact is already in the cache or is a file path that exists THEN the system SHALL make the same check and SHALL NOT build, fetch or pin anything.
6. WHEN `piperine check` runs and a foreign body's artifact is not available THEN the system SHALL print one note naming the library and exit with the status the rest of the check gives.

**DEV-08. Binding and running a foreign instance** (Q4, modelling document §4.3.5)

**Acceptance Criteria**:

1. WHEN a design places a foreign instance THEN the host SHALL bind it through the same circuit builder call as a generated device: `PORT` pins by position, `PARAMETER` pins by name, session nets to the session, `PRIVATE` pins to nets the solver allocates.
2. WHEN the reference device library's linear resistor (1 kΩ) replaces the MSL resistor in the divider of `tests/ngspice/divider.cir` THEN `op` SHALL give the node potentials of the MSL divider twin to the bit.
3. WHEN the reference device library's diode with limiting replaces the MSL diode in the twins `diode_series` and `diode_iv` THEN `op` and the DC sweep SHALL agree with the ngspice goldens under `ToleranceContract::DC_VOLTAGE` and `DC_CURRENT`.
4. The system SHALL leave a foreign instance out of every fused unit.
5. WHEN a host asks a session for the metadata of a foreign instance THEN the system SHALL list its params, operating-point variables and private pins under the shape's names.
6. IF a host `set` gives a foreign instance param values for which its `create` returns `RESHAPE` during a run THEN the system SHALL refuse the set with `E0803` naming the instance and the param, and change nothing.

**DEV-09. `piperine plugin stub`** (Q7)

**Acceptance Criteria**:

1. WHEN `piperine plugin stub <library>` runs in a package that declares that device library THEN the system SHALL obtain the library for the host's target, read each device type's default shape, and print to standard output one `#[link("<library>", model = "<type>")] pub extern "device" module` declaration per device type, with a port per `PORT` pin in position order and a param per `PARAMETER` pin with its default.
2. WHEN every reaction of a device type is `IRREVERSIBLE` and every `PORT` pin is discrete THEN the stub SHALL declare it `extern "cosim"`.
3. WHEN the printed declarations are written into the package's crate THEN the check of DEV-07 SHALL pass on every one of them.
4. IF a pin's layout has no MSL type the stub can name THEN the system SHALL print the declaration with a comment line naming the pin and its layout, and exit 1.
5. WHERE `--out <file>` is given the system SHALL write the declarations to that file and refuse to overwrite an existing file without `--force`.

**DEV-10. A text param** (Q17, AFK-1)

**Acceptance Criteria**:

1. WHEN an extern module declares a param of type `str` and the shape's parameter of that name carries the flag `TEXT` THEN the system SHALL pass the text of the placement's literal, as UTF-8 bytes without a terminator, to `create`.
2. IF an extern module declares a `str` param for a parameter without the flag `TEXT`, or a param of another type for a parameter with it THEN the system SHALL report `E0373` at the span of the param.
3. IF a host `set` targets a text parameter during a run THEN the system SHALL refuse it with `E0803` naming the instance and the param.
4. WHEN a text param has no value at a placement and no default THEN the system SHALL pass the parameter's own default text.
5. IF an `"osdi"` module declares a `str` param THEN the system SHALL report `E0373` naming the param.

**DEV-11. The ABI fingerprint** (Q3, C1, ABI §11.1)

**Acceptance Criteria**:

1. The crate `piperine-abi` SHALL expose a 64-bit fingerprint of its own sources, and every `Library` built with it SHALL carry that value in its `fingerprint` field.
2. IF a library that the transpiler's cache did not build carries a fingerprint other than the host's THEN the system SHALL refuse it with `E0372` naming the file, both fingerprints as 16 hexadecimal digits, and the remedy: rebuild the library against this host's `piperine-abi`.
3. WHEN any source file of `piperine-abi` changes THEN a test SHALL fail until the fingerprint constant is updated to the new value.
4. The system SHALL record the contract of each artifact in the lockfile as `abi = "<major>.<minor>+<fingerprint>"`, beside its target.
5. IF a library's `size` is under the offset of the `fingerprint` field THEN the system SHALL refuse it with `E0372` saying the library predates the fingerprint.

**DEV-12. Library flags and `SERIAL_INSTANCES`** (Q9, C6, ABI §12.2)

**Acceptance Criteria**:

1. WHEN a library's `flags` holds `SERIAL_INSTANCES` THEN the solver SHALL never let two calls into that library overlap, whichever instances they are on.
2. IF a library's `flags` holds a bit the host does not know THEN the system SHALL refuse the library with `E0372` naming the bit.
3. IF a device type of a library with `SERIAL_INSTANCES` has a reaction that is not `IRREVERSIBLE` THEN the system SHALL refuse the library with `E0372` naming the device type and the reaction.

**DEV-13. A fault inside a device**

**Acceptance Criteria**:

1. WHEN an entry of a foreign device returns `FAULT` THEN the system SHALL fail the analysis with the instance path, the entry, the code and the device's message, as ABI §13 says.
2. WHEN the reference device library's entry panics THEN the system SHALL report the panic's text as a `FAULT` and SHALL NOT abort the process.

**Independent Test**: a test package with a hand-written device library (resistor, diode, a text-param echo) built by the test with cargo; an MSL design imports it with `use`, runs `op` and a DC sweep, and agrees with the MSL twins; a declaration with one port too many is `E0373` at that port.

---

### P1: Capability 2, the `"cosim"` profile and the horizon (merge M2) ⭐ MVP

**User Story**: As a mixed-signal designer, I want to place a block that runs in another simulator, so that it steps once per instant and is never run into a step that is later rejected.

**Why P1**: GAPS L33, the `"cosim"` half (FM-05 to FM-09); the ABI already carries `IRREVERSIBLE` and `HORIZON`.

**COS-01. The profile's ports** (§8.5.11)

**Acceptance Criteria**:

1. IF an `extern "cosim"` module declares a port that is not a carrier of a one-driver discrete nature with a direction `in` or `out` THEN the checker SHALL report `E0374` naming the port.
2. WHEN an `extern "device"` module declares nodes, carriers or both THEN the checker SHALL accept every port kind and leave the match to DEV-07.

**COS-02. The profile's reactions** (§8.5.8)

**Acceptance Criteria**:

1. IF the device type named by an `extern "cosim"` module has a reaction without the flag `IRREVERSIBLE`, or a continuous pin, or an analog function THEN the system SHALL report `E0374` at the span of the module's ABI string, naming the reaction, pin or function.

**COS-03. Running a `"cosim"` instance** (§8.5 contract table, FM-06)

**Acceptance Criteria**:

1. WHEN an `in` port of a `"cosim"` instance changes at microstep `(t, n)` THEN the system SHALL call the instance's reaction once at `(t, n)` with the values of its `in` ports.
2. WHEN the reaction commits to an `out` port THEN the system SHALL apply the commit at `(t, n + 1)` or at the commit's own delay.
3. WHEN the reaction commits a delayed wake to a private event pin THEN the system SHALL call the reaction at that time with the inputs of that instant.
4. WHILE an analysis does not advance time the system SHALL never call a reaction at a time the instance asked for (§8.5.14).
5. WHEN a `"cosim"` instance has no `in` port THEN the system SHALL call its reaction at time 0 and at each time it asks for.

**COS-04. Unknown inputs** (§8.5.16)

**Acceptance Criteria**:

1. WHEN an `in` port of a `"cosim"` module is declared `Option<T>` or `Logic<N>` THEN the system SHALL pass the reaction the bytes of that type, absent and unknown levels included.

**COS-05. A foreign step is never undone** (FM-08)

**Acceptance Criteria**:

1. WHEN a transient with the reference UART receiver beside an analog RC rejects analog steps THEN the receiver's call counter SHALL equal the number of instants at which COS-03 calls it, and the bytes it decodes SHALL equal the bytes sent.
2. The system SHALL give an `IRREVERSIBLE` reaction an exact horizon and SHALL call it only at instants the analog side has accepted.

**COS-06. The horizon reaches the end of the step** (ABI §7.1 aspect `HORIZON`, Annex D, device-plugins gap 4)

**Acceptance Criteria**:

1. WHEN a reaction that reads `HORIZON` belongs to an instance that a crossing reaches THEN the horizon it reads SHALL be the last tick through which nothing that triggers it or that it reads can change, and not the present tick.
2. WHEN the reference horizon reader runs beside an analog RC with a crossing every 1 ms and a 4 µs internal period THEN the number of its reaction calls SHALL be at most 2 per crossing plus 2, not one per internal period.

**COS-07. The bench V17**

**Acceptance Criteria**:

1. WHEN the bench `flops10000_horizon` (a horizon reader beside 10 000 MSL flops, GAPS V17) runs THEN the horizon reader SHALL be an `extern "device"` instance placed from MSL, loaded from the reference device library, with no call of `CircuitBuilder::device` in the bench's code.
2. WHEN that bench runs THEN its wall time SHALL meet the bound that `digital-performance` DP-P2 AC 9 sets for it.

**Independent Test**: the reference device library holds a UART receiver (`in clk`, `in rx`, `out byte`, `out dv`) that counts its calls; a design places it next to an RC whose crossings force rejected steps; the bytes, the `dv` pulses and the call count are asserted.

---

### P1: Capability 2, artifacts, targets and trust (merge M2) ⭐ MVP

**User Story**: As a user on any machine, I want the package to hand my host the binary built for it, pinned in the lockfile, so that an ARM machine never loads an x86 file, a republished binary is noticed, and CI adds nothing on its own.

**Why P1**: U4, U6 and U7. Without it a binary device is a file somebody copied.

**ART-01. An artifact names its target** (U6)

**Acceptance Criteria**:

1. The system SHALL identify a prebuilt artifact's target by a Rust target triple of four parts or three (`<arch>-<vendor>-<os>-<env>` or `<arch>-<vendor>-<os>`), which gives the architecture, the operating system and the libc or ABI environment.
2. IF a key of a `prebuilt` table is not a triple of that form THEN the system SHALL report `E0171` naming the key.
3. WHERE an artifact gives `features = [<names>]` the system SHALL treat the artifact as matching a host only when the host's CPU reports every named feature.
4. IF a `features` entry is a name the host cannot test on the artifact's architecture THEN the system SHALL report `E0171` naming the feature and the architecture.

**ART-02. The host picks the artifact of its target** (U6)

**Acceptance Criteria**:

1. WHEN a device library or a tool is needed THEN the system SHALL take, in this order: the cached artifact the lockfile pins for the host's target; the `prebuilt` entry whose key equals the host's triple and whose `features` the host has; a build from the entry's `crate`.
2. WHEN no `prebuilt` entry matches and the entry gives a `crate` and `cargo` is found THEN the system SHALL build from source (DEV-05).
3. IF no `prebuilt` entry matches and the entry gives no `crate`, or no `cargo` is found THEN the system SHALL exit 1 with `E0179` naming the library or tool, the host's target, and every target the package offers.
4. IF a `prebuilt` entry matches the host's triple but the host lacks one of its `features` THEN the `E0179` message SHALL also name the missing features.
5. The system SHALL never load, run or pin an artifact whose target key differs from the host's triple.

**ART-03. The author's hash** (modelling document §4.1.4)

**Acceptance Criteria**:

1. WHEN the system takes a `prebuilt` artifact from a `url` or a `path` THEN it SHALL compare the file's sha256 with the manifest's `sha256` before it pins, caches or opens the file.
2. IF the two differ THEN the system SHALL exit 1 with `E0179` naming the artifact and both hashes, and SHALL delete a downloaded file.
3. IF a download fails THEN the system SHALL exit 1 with `E0179` naming the URL and the cause, and leave the cache and the lockfile unchanged.

**ART-04. First use records the pin** (U4, U6)

**Acceptance Criteria**:

1. WHEN an artifact is used for the first time for a (package, library or tool, target) THEN the system SHALL append one `[[artifact]]` entry to the lockfile without asking: for `origin = "prebuilt"` and `origin = "file"` the output `sha256`; for `origin = "built"` the package's `commit` and the sha256 of the crate's `Cargo.lock`; and for every origin the `target` and, for a device library, `abi`.
2. WHEN a lockfile written on `x86_64-unknown-linux-gnu` is used on `aarch64-unknown-linux-gnu` THEN the system SHALL add the entry of the second target and SHALL leave the first target's entry byte-identical and unchecked.
3. WHEN an artifact's pin is already in the lockfile and matches THEN the system SHALL write nothing.
4. The system SHALL sort `[[artifact]]` entries by `package`, then `library` or `tool` or `file`, then `target`.

**ART-05. A later mismatch is an error** (U4)

**Acceptance Criteria**:

1. IF a `prebuilt` or `file` artifact's sha256 differs from the lockfile's entry for the host's target THEN the system SHALL exit 1 with `E0177` naming the package, the artifact, the target and both hashes, and the remedy `piperine update <package>`.
2. IF a `built` artifact's commit or `Cargo.lock` hash differs from its entry THEN the system SHALL exit 1 with `E0177` naming which of the two differs and both values.
3. WHEN a `built` artifact is rebuilt on another machine with the same commit and `Cargo.lock` and other output bytes THEN the system SHALL NOT report a mismatch.
4. WHEN `piperine update <package>` runs THEN the system SHALL record again the pins of that package's artifacts for the host's target and print one line per pin that changed.

**ART-06. `--locked` with artifacts** (U4, U6)

**Acceptance Criteria**:

1. IF `--locked` is given and an artifact needed for the host's target has no `[[artifact]]` entry THEN the system SHALL exit 1 with `E0178` naming the package, the artifact and the target, and SHALL write nothing.
2. WHEN `--locked` is given and every needed artifact has a matching entry THEN the system SHALL run and leave the lockfile byte-identical.

**ART-07. `--offline` with artifacts**

**Acceptance Criteria**:

1. WHERE `--offline` is given the system SHALL take a `prebuilt` artifact with a `url` from the cache only.
2. IF `--offline` is given and that artifact is not cached THEN the system SHALL exit 1 with `E0178` naming the artifact and its URL.
3. WHEN `--offline` is given and an artifact has a `path`, or is built from a `crate` whose cargo dependencies are vendored or cached THEN the system SHALL use it.

**ART-08. The file is checked before it is opened** (U6)

**Acceptance Criteria**:

1. WHEN the system is about to open a native file (a device library, an `.osdi` file) THEN it SHALL read the file's header and determine its container (ELF, Mach-O or PE) and its machine field before it calls the dynamic loader.
2. IF the container is not the host's, or the machine is not the host's architecture, or the header is none of the three THEN the system SHALL exit 1 with `E0372` naming the file, what the file is (for example `ELF aarch64`) and what the host loads (for example `ELF x86_64`).
3. WHEN the reference device library built for `aarch64-unknown-linux-gnu` is linked by path on an `x86_64` host THEN the run SHALL end with that `E0372` and exit 1, and SHALL NOT end by a signal.
4. WHEN a tool artifact is about to be run THEN the system SHALL make the same check when the file is ELF, Mach-O or PE, and SHALL run a file that starts with `#!` without it.

**ART-09. Many targets in one package** (U7)

**Acceptance Criteria**:

1. WHEN one package version declares `prebuilt` entries for `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin` and `x86_64-pc-windows-msvc` under one device library THEN the system SHALL accept the manifest and, on each of those hosts, use that host's entry only.
2. WHEN `piperine tree` prints a package with prebuilt artifacts THEN it SHALL print, after `device-library <name>` or `tool <name>`, the targets offered.
3. WHEN `piperine add` adds such a package on a host whose target is offered THEN the lockfile SHALL gain exactly one `[[artifact]]` entry per device library, for the host's target.
4. The system SHALL never download or hash an artifact of a target other than the host's during `add`, `build`, `run`, `test` or `update`.

**ART-10. `piperine prebuild`** (U7)

**Acceptance Criteria**:

1. WHEN `piperine prebuild --target <triple>` runs in a package, with `--target` given one or more times THEN the system SHALL run `cargo build --release --target <triple>` for every device library and tool that gives a `crate`, copy each output to `prebuilt/<triple>/<file>` in the package, and write or replace that target's entry (`path`, `sha256`) in each `prebuilt` table, keeping every other line of the manifest byte-identical.
2. WHEN `piperine prebuild` runs with no `--target` THEN the system SHALL rebuild every target that the manifest's `prebuilt` tables already list with a `path`.
3. IF cargo fails for one target THEN the system SHALL finish the other targets, leave the failed target's entry and file unchanged, name the failed targets and exit 1.
4. WHEN a `prebuild` output is a device library THEN the system SHALL check its container and machine field against the triple it was built for before it writes the entry.
5. WHERE `--library <name>` or `--tool <name>` is given the system SHALL build that entry only.

**ART-11. The artifact cache**

**Acceptance Criteria**:

1. The system SHALL keep every obtained artifact under `<cache>/plugins/<sha256>/`, in a directory with permission `0700` on Unix.
2. WHEN two packages give artifacts of equal bytes THEN the cache SHALL hold one entry.
3. WHEN two processes obtain the same artifact at once THEN each SHALL end with a complete entry, and neither SHALL load a partial file.
4. WHEN `piperine clean --cache` runs THEN the system SHALL remove the plugin cache with the compiled design cache.

**ART-12. What `add` says about native code** (U5, Q18)

**Acceptance Criteria**:

1. WHEN `piperine add` adds a package that declares a device library or a tool THEN the system SHALL print one line per such entry that names the package, the entry, its `license` value or `no license`, and whether it is prebuilt for the host's target or will be built from source.
2. The system SHALL NOT ask a question, wait for input or require a flag before it records a pin.

**Independent Test**: a test package with one device library and four `prebuilt` entries, two of them real files for the host and for a foreign architecture: the host loads its own, the lockfile gains one entry, a changed byte is `E0177`, `--locked` on a second target is `E0178`, the foreign file linked by path is `E0372`.

---

### P2: Capability 3, CLI scripts and tools (merge M3)

**User Story**: As a team, I want to ship our own commands in a package and run them as `piperine <name>`, so that our tools sit beside the built-in ones under the same lockfile.

**Why P2**: GAPS H10 "plugin scripts" (CLP-09), U1.

**TOOL-01. An external subcommand** (CLP-09, Q13)

**Acceptance Criteria**:

1. WHEN `piperine <name> [args]` names no built-in command THEN the system SHALL look for the tool `<name>` among the tools of the project's dependency graph, then for `piperine-<name>` in `$PIPERINE_HOME/bin`, then on `PATH`, run the first found with the arguments, and exit with its exit code.
2. WHEN the system runs a tool inside a package THEN it SHALL set `PIPERINE_ROOT` to the root package's directory.
3. IF nothing is found THEN the system SHALL exit 2 naming `<name>` and listing the built-in commands.
4. WHEN `PIPERINE_HOME` is not set THEN the system SHALL use `~/.piperine`.

**TOOL-02. The manifest table `[tools]`** (Q12, Q13, U7)

**Acceptance Criteria**:

1. WHEN a manifest gives `[tools.<name>]` with `crate = "<dir>"` THEN the system SHALL read `<dir>` as a cargo package that builds a binary named `piperine-<name>` or `<name>`.
2. WHEN a manifest gives `[tools.<name>]` with `script = "<file>"` THEN the system SHALL read `<file>`, relative to the manifest, as an executable file run as it is on every target.
3. WHEN a manifest gives `[tools.<name>.prebuilt]` THEN the system SHALL read it as it reads a device library's `prebuilt` table (DEV-04 AC 2).
4. IF a tool's name equals a built-in command, or a tool gives none or more than one of `crate` and `script`, or an unknown key THEN the system SHALL report `P0010` naming the tool and the key.

**TOOL-03. `piperine install` and `uninstall`** (Q13)

**Acceptance Criteria**:

1. WHEN `piperine install <tool> --git <url> --tag <tag>` or `--path <dir>` runs THEN the system SHALL resolve the package, obtain the tool for the host's target (ART-02) and place it as `$PIPERINE_HOME/bin/piperine-<tool>`.
2. WHEN `piperine uninstall <tool>` runs THEN the system SHALL remove that file and exit 0.
3. IF `uninstall` names a tool that is not installed THEN the system SHALL exit 1 naming it and listing the installed tools.
4. IF the package declares no tool of that name THEN `install` SHALL exit 1 naming the tools the package declares.
5. WHEN `install` runs THEN the system SHALL record the package's commit and the tool's pin in `$PIPERINE_HOME/tools.lock`, under the rules of ART-04 and ART-05.

**TOOL-04. A dependency's tool** (Q13, U4)

**Acceptance Criteria**:

1. WHEN a package of the project's graph declares `[tools.report]` THEN `piperine report` SHALL be available in the project, obtained for the host's target and pinned in the project's `Piperine.lock` as an `[[artifact]]` with `tool = "report"`.
2. WHEN a tool of the graph is run THEN the rules of ART-04 to ART-08 SHALL hold for it as for a device library.
3. IF two packages of the graph declare a tool of one name THEN the system SHALL exit 1 with `P0010` naming the tool and both packages.

**TOOL-05. `piperine --list`** (CLP-09)

**Acceptance Criteria**:

1. WHEN `piperine --list` runs THEN the system SHALL print three lines: `Built-in:` with the built-in commands, `Installed:` with the tools of `$PIPERINE_HOME/bin` and every `piperine-*` on `PATH`, and `Project:` with the tools of the graph and the dependency each comes from.
2. WHEN `piperine --list` runs outside a package THEN the system SHALL omit the `Project:` line.

**TOOL-06. A tool is an executable, not a hook**

**Acceptance Criteria**:

1. The system SHALL run a tool as a separate process and SHALL NOT load a tool into the host's process.
2. The system SHALL give a tool no access beyond its arguments, its environment with `PIPERINE_ROOT`, and its standard streams.

**Independent Test**: a test package with `[tools.hello]` as a script and `[tools.count]` as a cargo binary; `piperine hello world` inside a project that depends on it prints its arguments; `install` then `--list` then `uninstall`.

---

### P2: Capability 2, OSDI models through the adapter (merge M3)

**User Story**: As an analog designer, I want to place a Verilog-A model compiled to OSDI 0.4 as an `extern "osdi"` module, so that I use foundry models MSL does not ship.

**Why P2**: GAPS L33, the `"osdi"` half (FM-10 to FM-14). It needs the load path of M2 and one ABI addition.

**OSD-01. Declaring and elaborating an `"osdi"` module** (§8.5.8, §8.5.11)

**Acceptance Criteria**:

1. IF an `extern "osdi"` module declares a port that is not a node of a continuous nature THEN the checker SHALL report `E0374` naming the port.
2. WHEN `#[link]` of an `"osdi"` module is a path THEN the system SHALL read the file at that path as the OSDI library for the host, pinned with `origin = "file"`.
3. WHEN `#[link]` of an `"osdi"` module is a library name THEN the system SHALL read the entry `[device-libraries.<name>]` with `format = "osdi"` and take the `prebuilt` entry of the host's target (ART-02).
4. IF the file is not an OSDI library of version 0.4 THEN the system SHALL report `E0372` naming the resolved path and the version found.
5. IF the descriptor's terminals differ from the declared ports in number, or a declared param is not in the descriptor or has an incompatible type THEN the system SHALL report `E0373` at the span of the port list or of the param, naming both sides.

**OSD-02. The adapter serves a device-ABI library** (Q14)

**Acceptance Criteria**:

1. WHEN the adapter reads an OSDI 0.4 file THEN it SHALL build in memory one `Library` with one `DeviceType` per OSDI model, valid until the process ends, whose default shapes pass the ABI's validation (ABI §10).
2. The adapter SHALL map terminals to continuous `PORT` pins, internal nodes to private potential pins, params to `PARAMETER` pins, the resistive residual and Jacobian to terms with partials, the reactive part to `DDT` terms, `$limit` to the limit table, noise sources to small-signal sources and operating-point variables to the table of that name.
3. The crate `piperine-osdi` SHALL depend on `piperine-abi` and `piperine-native` only among the crates of the tree.
4. WHEN two extern modules name the same OSDI file THEN the system SHALL load it once.

**OSD-03. Private potential pins** (Q15, ABI §4.1, §5)

**Acceptance Criteria**:

1. WHEN a shape has a continuous pin with linkage `PRIVATE` and the flag `POTENTIAL` THEN the solver SHALL allocate a node unknown of the instance's own for it, with the `gmin`, `gshunt` and potential-tolerance treatment of a node.
2. WHEN a host probes `Top.x.<pin name>` for such a pin THEN the system SHALL give the node's potential.
3. IF the flag `POTENTIAL` is set on a pin whose linkage is not `PRIVATE`, or on a discrete or event pin THEN validation SHALL refuse the shape naming the pin.
4. WHEN a shape has no pin with the flag THEN the solver's unknown order and results SHALL be bit-identical to those before the flag existed.

**OSD-04. Running an `"osdi"` instance** (§8.5.13, FM-11)

**Acceptance Criteria**:

1. WHEN the hand-written OSDI resistor (`r` = 1 kΩ) is placed in the divider of `tests/ngspice/divider.cir` THEN `op` SHALL give the potentials of the MSL divider twin to the bit.
2. WHEN the hand-written OSDI diode with one internal node replaces the MSL diode in the twins `diode_series` and `diode_iv` THEN `op` and the DC sweep SHALL agree with the ngspice goldens under `ToleranceContract::DC_VOLTAGE` and `DC_CURRENT`.
3. WHERE `openvaf` is on `PATH` the OpenVAF-compiled diode SHALL meet the same criterion; where it is absent the test SHALL print one skip line naming the tool and pass.
4. WHEN a transient or `ac` runs a design with an `"osdi"` instance THEN the instance SHALL be evaluated in every solve and linearized in the small-signal sweep, its reactive part as `DDT` terms.
5. WHEN the OSDI model declares noise sources THEN the noise analysis SHALL include them.

**OSD-05. Limiting and faults** (§18 rule 9, FM-11 AC 3 and 4)

**Acceptance Criteria**:

1. WHILE an OSDI model's limiting is active the system SHALL hold convergence, as it does for an MSL `limit`.
2. IF the model's `eval` or `setup` reports an error THEN the system SHALL fail the analysis with a `FAULT` naming the instance and the model's message.

**OSD-06. Foreign names in the metadata** (§21 rule 9, FM-12)

**Acceptance Criteria**:

1. WHEN a host asks a session for the metadata of an `"osdi"` instance THEN the system SHALL list its params, operating-point variables, noise sources and internal nodes under the descriptor's names.

**OSD-07. Temperature and multiplicity** (§8.5.12)

**Acceptance Criteria**:

1. WHEN the run sets a temperature or the session parameter `multiplicity` THEN the system SHALL pass them to an `"osdi"` instance as the descriptor's temperature and multiplicity.
2. WHEN the run sets neither THEN the system SHALL leave the descriptor's own defaults.

**OSD-08. A change of structure** (§8.5.10, FM-14)

**Acceptance Criteria**:

1. IF a host `set` during a run gives an `"osdi"` instance param values for which its setup would collapse or restore an internal node THEN the system SHALL refuse the set with `E0803` naming the instance and the param, and change nothing.
2. WHEN a point of a `Dc` sweep gives such values THEN the system SHALL create that instance again with its new shape for that point.

**OSD-09. An `.osdi` file is a native artifact** (U4, U6)

**Acceptance Criteria**:

1. WHEN an `.osdi` file is used for the first time THEN the system SHALL pin its sha256 with `origin = "file"` (a path link) or `origin = "prebuilt"` (a library entry), its `target` and no `abi` key.
2. WHEN the system is about to open an `.osdi` file THEN the check of ART-08 SHALL run first.
3. IF the bytes of a pinned `.osdi` file change THEN the system SHALL report `E0177` as for any pinned artifact.

**Independent Test**: a test crate builds two OSDI 0.4 libraries by hand (a resistor; a diode with an internal node and `$limit`); the divider and diode twins run through `piperine-parity`.

---

### P3: The specifications, the Book and the records (merge M3)

**User Story**: As a reader of the specifications, the Book and `GAPS.md`, I want them to say what the binary does.

**Why P3**: no behaviour depends on it, and CLAUDE.md rule 1 (code follows the spec) makes it the feature's closing.

**DOC-01. The language specification is amended**

**Acceptance Criteria**:

1. WHEN merge M1 lands THEN Part I §3.6 SHALL hold the amendments A1 to A6 of "Spec amendments", each with an assertion in `crates/piperine-language/tests/spec_text.rs`.
2. WHEN merge M2 lands THEN Part III §8.5 SHALL hold the amendments A7 to A13, each with an assertion in the same target.

**DOC-02. The ABI specification is amended, and released**

**Acceptance Criteria**:

1. WHEN merge M2 lands THEN `docs/abi/` SHALL hold the amendments B1 to B5 of "Spec amendments", with the layout test of `piperine-abi` pinning the new sizes and offsets.
2. WHEN merge M3 lands THEN `docs/abi/` SHALL hold B6 and B7, the status of `docs/abi/index.md` SHALL read "released, 1.0", `Library.fingerprint` SHALL be 0 in every library the tree builds, and a library with another value SHALL be refused with `E0372`.

**DOC-03. The Book**

**Acceptance Criteria**:

1. WHEN merge M3 lands THEN the Book SHALL have one chapter that takes a reader from a package to a device through the three capabilities, and the chapter "The command line" SHALL show `add`, `remove`, `tree`, `update`, `--locked`, `--offline`, `install` and `--list`.
2. The system SHALL hold every listing of those chapters by a test in `tests/book/` and a row in `tests/book/inventory.tsv`.

**DOC-04. The records**

**Acceptance Criteria**:

1. WHEN merge M3 lands THEN `GAPS.md` SHALL no longer list L33, H18, V17 and the package and subcommand items of H10, and `.specs/STATE.md` SHALL record the feature's decisions as one `MD` entry.
2. WHEN merge M3 lands THEN `piperine --help` SHALL list every new command, and the command-line documentation test SHALL hold it.

**DOC-05. Native functions stay refused** (U3)

**Acceptance Criteria**:

1. WHEN a source declares or calls an `extern "C" fn` THEN the system SHALL refuse it with `P0001` naming the form, and the refusal table's row SHALL name the owner `native-functions`.
2. IF a manifest gives a `[native]` table THEN the system SHALL report `E0171` naming the table.

**Independent Test**: `cargo test -p piperine-language --test spec_text`, `cargo test -p piperine --test book`, the guards of `piperine-repository-guards`.

---

## Edge Cases

- IF a `"cosim"` reaction commits a wake earlier than the present instant THEN the system SHALL fail the run with a `FAULT` naming the instance and both times.
- IF a `"cosim"` reaction commits a wake outside the tick range THEN the system SHALL fail the run with `E0502` naming the instance.
- IF a `[device-libraries]` entry and a path-form `#[link]` name the same file THEN the system SHALL load it once and pin it once, under the library entry.
- IF a `prebuilt` entry's `path` leaves the package directory THEN the system SHALL report `E0171` naming the path.
- IF a `prebuilt` entry's `url` is not `https://` or `file://` THEN the system SHALL report `E0171` naming the URL.
- WHEN a package's manifest declares a device library that no `extern` module of the design names THEN the system SHALL neither obtain nor pin that library.
- WHEN the lockfile holds an `[[artifact]]` entry for a target other than the host's THEN the system SHALL keep it byte-identical on every write except `remove` and `update <package>` of a removed library.
- IF the root package itself declares a device library used by its own crate THEN the system SHALL treat it as a `path` package (AFK-7).
- WHEN `piperine prebuild` is given a triple the installed Rust toolchain has no standard library for THEN the system SHALL name the triple and the `rustup target add` command in the failure.
- IF a tool file is not executable on Unix THEN the system SHALL exit 1 naming the file.

---

## Spec amendments

To do, by the phase named. Nothing under `docs/` is edited by this spec. Each amendment is written with the user's approval of this spec as its warrant (CLAUDE.md rule 1) and held by an assertion in `spec_text.rs` or by the ABI layout test.

### Language specification, `docs/spec/`

| # | Section | Amendment | Phase |
| - | ------- | --------- | ----- |
| A1 | Part I §3.6.3 and the manifest key table | Add `[package] license` (string) and `[package] piperine` (requirement); add the table `[device-libraries.<name>]` with `crate`, `format`, and `prebuilt.<target>` entries of `path` or `url`, `sha256`, `features`. `[native]` is not added | F0 (text), F1 and F2 (code) |
| A2 | Part I §3.6.3, "Tables the language allows and does not define" | Add `[tools]`: defined by the host, and read in a dependency | F0, F5 |
| A3 | Part I §3.6.9, §3.6.10 | `piperine` is a requirement on the host's version. One `[package] name` is located at one source and commit in a graph (`E0173`) | F0, F1 |
| A4 | Part I §3.6.13, §3.6.14 | The lockfile is `version = 2`; version 1 is read. `[[package]]` gains `license`. New `[[artifact]]` entries: `package`, one of `library`, `tool`, `file`, `target`, `origin` (`prebuilt`, `file`, `built`), then `sha256` or (`commit`, `cargo-lock`), and `abi` for a device library. The trust rule: first use records, a mismatch is an error, an explicit update records again; entries of other targets are kept and not checked | F0, F1 (packages), F2 and F4 (artifacts) |
| A5 | Part I §3.6 errors | `E0171` gains the new keys' forms; `E0173` gains the host requirement and the one-version rule; `E0176` reads "`version` other than 1 or 2" and the artifact entry's forms; new `E0177` (a pin that does not match), `E0178` (a resolution refused under `--locked` or `--offline`), `E0179` (an artifact that cannot be obtained) | F0 |
| A6 | Part I §3.6.4 | No change of rule; the H18 defect is the code's (the message and the refusal of a single file). The amendment is one clarifying sentence: a single root file is never refused for its stem | F0, F1 |
| A7 | Part III §8.5.8 | The ABI string is `"device"`, `"cosim"`, `"osdi"` or, in `std` only, `"intrinsic"`. `"device"` is the device ABI itself: the library's shape decides the pins. `"cosim"` is a profile of `"device"`: discrete ports only, every reaction irreversible. `"osdi"` names the adapter, which is part of the implementation | F0, F2 |
| A8 | Part III §8.5.9 | The first argument of `#[link]` is a library name when it is an identifier: the entry `[device-libraries.<name>]` of the declaring package's manifest. Otherwise it is a path relative to the source file | F0, F2 |
| A9 | Part III §8.5.10 | Ports and params are checked against the foreign descriptor by the host, before the run and not at elaboration: elaboration reads no artifact. `check` makes the check when the artifact is at hand. Ports match in number, order, kind, layout and direction | F0, F2 |
| A10 | Part III §8.5.11 | The port table gains the row `"device"`: any port, as the shape declares | F0, F2 |
| A11 | Part III §8.5.15 | The rule applies to `"cosim"` (AFK-6) | F0 |
| A12 | Part III §8.5 errors | `E0371` lists the three strings. `E0372`: `#[link]` missing or malformed is raised at elaboration; a file or model that cannot be loaded (absent, wrong format or architecture, wrong contract, no such model) is raised by the host before the run. `E0373` and the binary half of `E0374` are raised by the host before the run. `E0374` gains "for `"cosim"`, a reaction that is not irreversible, a continuous pin or an analog function" | F0 |
| A13 | Part III §8.5.7, §8.1 | A param of an extern module may have the type `str` (AFK-1); its value is the text of a literal and it is structural | F0, F2 |
| A14 | Appendix G (scope) | Rows for the decisions Q3 to Q7, Q10, Q12, Q15 and for the native functions left out (G.65 is updated: the C interface of `"cosim"` is the device ABI under the `"cosim"` profile) | F0 |
| A15 | Part I §3 (rules 2, 10, 11) | No change. The refusal of `extern "C" fn` is a gap (L12), not a rule | none |

### Device ABI specification, `docs/abi/`

| # | Section | Amendment | Phase |
| - | ------- | --------- | ----- |
| B1 | ABI §2 (`Library`) | Append `fingerprint: u64` @64 and `flags: u32` @72; size 80. `library_flag::SERIAL_INSTANCES` = bit 0 | F0 (text), F2 (code) |
| B2 | ABI §11.1 | The promise "never loaded against another contract" holds for every library: one the cache built by its key, any other by the fingerprint, which the loader compares before it reads anything beyond `size`, `minor` and `fingerprint`. The fingerprint is a hash of the sources of `piperine-abi` | F0, F2 |
| B3 | ABI §11.3 | A loader MUST refuse a library whose `fingerprint` differs from its own, and one whose `flags` holds an unknown bit | F0, F2 |
| B4 | ABI §12.2 | A library whose `flags` holds `SERIAL_INSTANCES` MAY keep mutable state outside its shapes; the caller MUST NOT overlap two calls into it; every reaction of its device types MUST be `IRREVERSIBLE` | F0, F2 |
| B5 | ABI §4.2, §2.5, §5.2 | `discrete_pin_flag::TEXT`: a `PARAMETER` pin whose value is UTF-8 text of any length. Its `ParameterValue.bytes` is the text; it is given at `create` only; no function or reaction reads it; a host write to it is refused as structural (§9.3) | F0, F2 |
| B6 | ABI §4.1, §5 | `linkage_flag::POTENTIAL`: under `PRIVATE`, on a continuous pin, the net is a node unknown the solver allocates, with a node's `gmin`, shunt and tolerance treatment; validation rule for where the flag may stand; the probe name | F6 |
| B7 | ABI §11.1, `index.md` Status, the version | Release 1.0: the contract is released at major 1, minor 0; §11.2 governs from here; `fingerprint` MUST be 0 in a released contract and a loader of a released contract MUST refuse another value (AFK-4) | F7 |
| B8 | A new informative annex | "Annex G. Foreign libraries": how the host finds, checks and loads a library it did not build; the OSDI adapter's map (OSD-02 AC 2) | F2 (first half), F6 (OSDI) |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| PKG-01 | P1: capability 1 | F1 | In Design |
| PKG-02 | P1: capability 1 | F1 | In Design |
| PKG-03 | P1: capability 1 | F1 | In Design |
| PKG-04 | P1: capability 1 | F1 | In Design |
| PKG-05 | P1: capability 1 | F1 | In Design |
| PKG-06 | P1: capability 1 | F1 | In Design |
| PKG-07 | P1: capability 1 | F1 | In Design |
| PKG-08 | P1: capability 1 | F1 | In Design |
| PKG-09 | P1: capability 1 | F1 | In Design |
| PKG-10 | P1: capability 1 | F1 | In Design |
| DEV-01 | P1: capability 2, devices | F2 | In Design |
| DEV-02 | P1: capability 2, devices | F2 | In Design |
| DEV-03 | P1: capability 2, devices | F2 | In Design |
| DEV-04 | P1: capability 2, devices | F2 | In Design |
| DEV-05 | P1: capability 2, devices | F2 | In Design |
| DEV-06 | P1: capability 2, devices | F2 | In Design |
| DEV-07 | P1: capability 2, devices | F2 | In Design |
| DEV-08 | P1: capability 2, devices | F2 | In Design |
| DEV-09 | P1: capability 2, devices | F2 | In Design |
| DEV-10 | P1: capability 2, devices | F2 | In Design |
| DEV-11 | P1: capability 2, devices | F2 | In Design |
| DEV-12 | P1: capability 2, devices | F2 | In Design |
| DEV-13 | P1: capability 2, devices | F2 | In Design |
| COS-01 | P1: capability 2, cosim | F3 | In Design |
| COS-02 | P1: capability 2, cosim | F3 | In Design |
| COS-03 | P1: capability 2, cosim | F3 | In Design |
| COS-04 | P1: capability 2, cosim | F3 | In Design |
| COS-05 | P1: capability 2, cosim | F3 | In Design |
| COS-06 | P1: capability 2, cosim | F3 | In Design |
| COS-07 | P1: capability 2, cosim | F3 | In Design |
| ART-01 | P1: capability 2, artifacts | F4 | In Design |
| ART-02 | P1: capability 2, artifacts | F4 | In Design |
| ART-03 | P1: capability 2, artifacts | F4 | In Design |
| ART-04 | P1: capability 2, artifacts | F2 | In Design |
| ART-05 | P1: capability 2, artifacts | F2 | In Design |
| ART-06 | P1: capability 2, artifacts | F4 | In Design |
| ART-07 | P1: capability 2, artifacts | F4 | In Design |
| ART-08 | P1: capability 2, artifacts | F2 | In Design |
| ART-09 | P1: capability 2, artifacts | F4 | In Design |
| ART-10 | P1: capability 2, artifacts | F4 | In Design |
| ART-11 | P1: capability 2, artifacts | F4 | In Design |
| ART-12 | P1: capability 2, artifacts | F4 | In Design |
| TOOL-01 | P2: capability 3 | F5 | In Design |
| TOOL-02 | P2: capability 3 | F5 | In Design |
| TOOL-03 | P2: capability 3 | F5 | In Design |
| TOOL-04 | P2: capability 3 | F5 | In Design |
| TOOL-05 | P2: capability 3 | F5 | In Design |
| TOOL-06 | P2: capability 3 | F5 | In Design |
| OSD-01 | P2: capability 2, OSDI | F6 | In Design |
| OSD-02 | P2: capability 2, OSDI | F6 | In Design |
| OSD-03 | P2: capability 2, OSDI | F6 | In Design |
| OSD-04 | P2: capability 2, OSDI | F6 | In Design |
| OSD-05 | P2: capability 2, OSDI | F6 | In Design |
| OSD-06 | P2: capability 2, OSDI | F6 | In Design |
| OSD-07 | P2: capability 2, OSDI | F6 | In Design |
| OSD-08 | P2: capability 2, OSDI | F6 | In Design |
| OSD-09 | P2: capability 2, OSDI | F6 | In Design |
| DOC-01 | P3: documents | F0, F7 | In Design |
| DOC-02 | P3: documents | F0, F7 | In Design |
| DOC-03 | P3: documents | F7 | In Design |
| DOC-04 | P3: documents | F7 | In Design |
| DOC-05 | P3: documents | F0 | In Design |

**Coverage:** 62 total, 0 mapped to tasks (the tasks phase is deferred until right before execution).

## Requirements per capability

| Capability | Group | Requirements | Merge |
| ---------- | ----- | ------------ | ----- |
| 1. MSL libraries and package management | `PKG` | 10 | M1 |
| 2. Binary devices and co-simulation | `DEV` 13, `COS` 7, `ART` 12, `OSD` 9 | 41 | M2 (`DEV`, `COS`, `ART`), M3 (`OSD`) |
| 3. CLI scripts and tools | `TOOL` | 6 | M3 |
| Closing | `DOC` | 5 | M3 (amendment text in F0) |

## Where the superseded requirements went

| Old id | Now |
| ------ | --- |
| CLP-01, CLP-02 | PKG-01, PKG-02 |
| CLP-03, CLP-04 | PKG-03, PKG-04 |
| CLP-05 | PKG-05, PKG-06, ART-06, ART-07 |
| CLP-06, CLP-07, CLP-08 | out: `run-outputs` |
| CLP-09 | TOOL-01, TOOL-05 |
| CLP-10 | out: `host-iii`, `python-host` |
| CLP-11, CLP-12 | DOC-03, DOC-04 |
| FM-01 to FM-04 | out: `native-functions` (DOC-05 holds the refusal) |
| FM-05, FM-07 | DEV-01, DEV-02, DEV-07, COS-01, COS-02 |
| FM-06, FM-08 | COS-03, COS-04, COS-05 |
| FM-09 | DEV-07 AC 4 |
| FM-10 | OSD-01, OSD-02 |
| FM-11 | OSD-04, OSD-05 |
| FM-12, FM-13, FM-14 | OSD-06, OSD-07 (rewritten for the §8.5.12 of today: no `m`, no `dtemp`), OSD-08 |
| FM-15 | dropped (AFK-2) |
| FM-16 | DOC-01, DOC-04 |
| device-plugins gaps 1, 2 | DEV-01 to DEV-09, ART-01 to ART-12 |
| device-plugins gap 3 | DEV-10 |
| device-plugins gap 4 | COS-06, COS-07 |
| device-plugins gap 5 | DEV-12 (`SERIAL_INSTANCES`, `IRREVERSIBLE`); the snapshot hook is `arduino-simulator`'s |
| device-plugins gap 6 | out: `arduino-simulator` |
| device-plugins gap 7 | the reference device library (design.md "Test strategy") |
| device-plugins gap 8 | closed by history: `piperine-plugin` was deleted (MD-60) |

## Gaps closed

| GAPS id | Closed by | Merge |
| ------- | --------- | ----- |
| H10: `add`, `remove`, `tree`, `update`, `--locked`, `--offline` | PKG-01 to PKG-06 | M1 |
| H10: plugin scripts | TOOL-01 to TOOL-06 | M3 |
| H10: REPL, raw output, PNG and terminal plot | not closed here: rows move to `host-iii` and `run-outputs` | - |
| H18 | PKG-10 | M1 |
| L33: `"cosim"`, `#[link]`, and the new `"device"` | DEV-01 to DEV-13, COS-01 to COS-07 | M2 |
| L33: `"osdi"` | OSD-01 to OSD-09 | M3 |
| V17 (arrives with `digital-performance`) | COS-06, COS-07 | M2 |
| `E0371` to `E0374`, raised nowhere today | DEV-01, DEV-02, DEV-06, DEV-07, COS-01, COS-02 | M2 |
| L12, `E0123`, `E0124` | not closed: owner `native-functions` | - |

## Dependencies

| Depends on | For |
| ---------- | --- |
| `digital-performance` | the fused unit (MD-91) that foreign instances stay out of; V17 and DP-P2 AC 9; the plan's horizon code that COS-06 corrects |
| `interpreter-removal` | one backend: no `Backend` choice in the load path, no FM-15 |
| `spice-models` phases 0 and 9 | the front end's declaration code (`alias`) settles before `extern` modules touch it |
| `front-end-scaling` | the elaborator and the checker that DEV-01 and DEV-03 extend |
| the host improvements (`host-iii`, `host-analyses`) | `Session`'s open path, which DEV-07 and DEV-08 extend |
| `spec-closure` | GAPS L93 (a general `str` param), when it lands first |

## Differences from the source

No capture binds. The table lists where this spec departs from the modelling document.

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| `prebuilt` entries with a `url` only | `path` or `url` per target, CPU `features`, a per-target table for tools too, `piperine prebuild` | y - user decision 2026-12-10 (U6, U7) |
| No check of the file before `dlopen` | Container and machine checked first, for libraries and `.osdi` files | y - user decision 2026-12-10 (U6) |
| An `.osdi` file is reached by path only | By path, or by a `[device-libraries]` entry with `format = "osdi"` and one file per target | follows U6 ("`.osdi` files are native code too") |
| `firmware: &str` | `firmware: str` | AFK-1 |
| FM-15 kept | dropped | AFK-2 |
| A package may lack capability 1 | `src/lib.msl` stays required | AFK-3 |
| The fingerprint disappears at 1.0 | The field stays and is 0 | AFK-4 |
| The lockfile example pins a built artifact with a `commit` | The same for a git package; nothing pinned for a path package | AFK-7 |
| A built artifact's pin holds `rustc` (Q20, U4) | The pin is `commit` and `cargo-lock`; rustc and the target key the local cache | AFK-8 |
| `E0374` for a `"cosim"` reaction that is not irreversible, without saying who raises it | Raised by the host with the binary at hand (COS-02) | follows Q6 |

## Sources

- The modelling document, Claude artifact `436e1bbe-94da-4395-8ebf-33a685ee06b9` version `1796854240-9716` (sections 1 to 9, Q1 to Q20, phases F0 to F7).
- The user's decisions of 2026-12-10 (U1 to U7), relayed by the orchestrator.
- `docs/spec/part_i_values.md` §1.2.9, §3 rules 2, 10, 11, 15, §3.6; `docs/spec/part_iii_structure.md` §8.5.7 to §8.5.17 and its errors; `docs/spec/appendix_g_scope.md` V5, G.65.
- `docs/abi/part_i_packaging.md` §1, §2; `part_ii_tables.md` §4, §5; `part_iii_code.md` §7.1, §8.1.1, §9.3; `part_iv_conformance.md` §10 to §13; `annex_c_runtime_areas.md`, `annex_d_solver_phases.md`.
- `GAPS.md` L12, L33, L93, H10, H18; `ROADMAP.md` (the v1 order, items 10, 11, 15).
- `.specs/STATE.md` MD-11, MD-24, MD-58, MD-59, MD-60, MD-62, MD-63, MD-90.
- `.specs/features/{device-plugins/idea.md, cli-packages/spec.md, foreign-models/spec.md, msl-packages, plugin-interface-v2, solver-osdi-abi-completion, arduino-simulator, esp32-simulator}`.
- Code at `87f131f42`: `crates/piperine-project/src/{manifest,lockfile,resolver,git}.rs`, `crates/piperine-transpile/src/{load,cache,abi_source,toolchain}.rs`, `crates/piperine-solver/src/circuit/bind.rs`, `crates/piperine-api/src/{session,backend}.rs`, `crates/piperine-cli/src/cli.rs`, `crates/piperine-language/src/refusal/forms.rs`.

---

## Success Criteria

- [ ] `add` then `remove` leaves a manifest byte-identical; `build --locked --offline` runs `examples/buck` with a git dependency and no network.
- [ ] An MSL design imports a package, places its hand-written resistor and diode, and agrees with the MSL twins and ngspice under the unchanged `ToleranceContract`.
- [ ] A `"cosim"` UART receiver decodes its bytes in a mixed run with rejected steps and is called once per instant.
- [ ] One package with four targets serves each host its own file; the lockfile holds one pin per (artifact, target); a foreign-architecture file is `E0372`, never a signal.
- [ ] A changed prebuilt byte is `E0177`; `--locked` adds nothing; a library built against another contract is refused naming both fingerprints.
- [ ] `piperine <tool>` runs a dependency's tool under the project's lockfile.
- [ ] An OSDI resistor reproduces the divider to the bit; an OSDI diode agrees with ngspice.
- [ ] `E0371` to `E0374` and `E0177` to `E0179` each have a test that raises them; L33, H18, V17 and H10's package items leave `GAPS.md`; L12 stays, owned by `native-functions`.
- [ ] The device ABI is released at 1.0.
