# Extensions Design

**Spec**: `.specs/features/extensions/spec.md`
**Status**: Draft, designed 2026-12-10 against `main` at `87f131f42`. Tasks are not written; `tasks.md` is written right before the feature runs, after the features listed in "What the earlier features change".

---

## Architecture Overview

One rule carries the design: **three origins of device code meet in one `&'static RawDeviceType` and one bind call.** What differs between a generated device, a package's device library and an OSDI model is only where the file and its expected hash come from. The front end stays pure: it never opens a binary. Everything that touches a file, the network, cargo or native code sits at or above `piperine-project` and `piperine-api`.

```mermaid
flowchart LR
    subgraph pure["pure: source, POM, IR (never read a binary)"]
        M["MSL module\nanalog / digital"] --> B["IR body\nBodyPlan"]
        XD["extern \"device\" / \"cosim\"\n#[link(\"avr\")]"] --> F["IR foreign body\nlink target, model,\ndeclared ports and params"]
        XO["extern \"osdi\"\n#[link(\"x.osdi\")]"] --> F
    end
    subgraph host["host: files, hashes, native code"]
        B --> T["Transpiler + rustc\ncache keyed with the ABI sources"]
        T --> L1["Loaded::open\nhash from the cache manifest"]
        F --> A["piperine-project Artifacts\nprebuilt for the host target,\nor cargo build; TOFU pin"]
        A --> N["piperine-native\nsha256, then ELF/Mach-O/PE check,\nthen dlopen"]
        N --> L2["Loaded::open\nsize, minor, fingerprint, flags"]
        N --> O["piperine-osdi\nOSDI 0.4 descriptor to an\nin-memory Library"]
        L2 --> C["DeclarationCheck\ndeclaration x default shape\nE0372, E0373, E0374"]
        O --> C
    end
    L1 --> D["&'static RawDeviceType"]
    C --> D
    D --> K["CircuitBuilder::device\none bind for the three"]
    K --> S["piperine-solver\nsub-solvers see piperine-abi only"]
```

The command line is a thin shell: every rule of resolution, trust and artifact choice runs in `piperine-project` and `piperine-api`, where the crates' tests reach it. `piperine-cli` parses, calls and prints.

### Approaches considered

| Approach | Verdict |
| -------- | ------- |
| **One load path, three sources of (file, hash)** (taken) | The modelling document's Q4 to Q6. No special case per ABI string (CLAUDE.md rule 8): `"cosim"` is a check on top of `"device"`, `"osdi"` an adapter that produces the same `Library`. |
| A descriptor file (JSON) published beside each plugin, read at elaboration | Rejected by Q6: a second source of truth that can disagree with the binary; the shape already is the descriptor. |
| Load the library at elaboration, as §8.5.10 reads today | Rejected by Q6: `piperine-language` would run native code; elaboration would stop being a function of the source. |
| An OSDI-specific solver path | Rejected by MD-11 and MD-62: the device ABI is the only contract; OSDI is one client behind an adapter. |

---

## Crates and boundaries

| Crate | Change | In-tree dependencies after the change |
| ----- | ------ | ------------------------------------- |
| `piperine-native` (**new**, leaf) | `HostTarget` (the host's triple and CPU features), `TargetTriple`, `NativeImage` (container and machine read from a file header), `LoadRequest`, `NativeLibrary` (hash, image check, `dlopen`, leak). The one place a foreign file is opened | none |
| `piperine-osdi` (**new**) | OSDI 0.4 reader and adapter: `OsdiLibrary::open(&LoadRequest)` returns a `&'static RawLibrary` built in memory | `piperine-abi`, `piperine-native` |
| `piperine-osdi-fixtures` (**new**, test-only, `cdylib`s) | Hand-written OSDI 0.4 libraries: a resistor; a diode with an internal node and `$limit` | none |
| `piperine-language` | Accepts `extern "device"`, `"cosim"`, `"osdi"` modules; raises `E0370`, `E0371`, the declaration half of `E0372` and `E0374`; elaborates a foreign body. Never reads a binary | unchanged |
| `piperine-ir` | `ForeignBody` (a body kind), printed, parsed and checked | none (leaf) |
| `piperine-plan` | A foreign body has no `BodyPlan`; `PlanNetlist::circuit` asks `Modules::module` for it as for any body; the `HORIZON` correction (COS-06) | unchanged |
| `piperine-project` | Manifest v2, lockfile v2, `ManifestEditor`, `artifacts/` (choice by target, fetch, cargo build, cache), `TrustLedger`, `FrozenMode` | `piperine-language`, `piperine-native` |
| `piperine-transpile` | `Loaded::open` takes a `LoadRequest` and a `Contract`; opens through `piperine-native` | adds `piperine-native` |
| `piperine-abi` | `Library.fingerprint`, `Library.flags`, `discrete_pin_flag::TEXT`, `linkage_flag::POTENTIAL`, validation rules; later the release | none (leaf) |
| `piperine-solver`, `piperine-analog-solver`, `piperine-digital-solver` | `ParamValue::Text`; a node for a private potential pin; serial calls into a `SERIAL_INSTANCES` library. Nothing else | unchanged: sub-solvers depend on `piperine-abi` only |
| `piperine-api` | `ForeignLibraries`, `DeclarationCheck`, `DeclarationStub`; `Session::open` and `ApiProject::check` use them | adds `piperine-osdi`, `piperine-native` |
| `piperine-cli` | Rows of the command table: `add`, `remove`, `tree`, `update`, `install`, `uninstall`, `plugin stub`, `prebuild`, `--list`; `--locked`, `--offline`; external subcommands | unchanged |

Dependency arrows of CLAUDE.md, checked:

- `piperine-abi`, `piperine-ir`, `piperine-numbers` stay leaves. `piperine-native` is a fourth leaf; the `boundaries` guard gains its row.
- The sub-solvers gain no dependency. A foreign device reaches them as a `RawDeviceType`, as today.
- Generated device code still links `piperine-abi` and the embedded runtime only (MD-63 item 1). `piperine-native` is never embedded.
- `unsafe` stays where it is allowed plus two new homes, each one file: `piperine-native/src/library.rs` (`dlopen`, the leak) and `piperine-osdi/src/calls.rs` (the OSDI C calls). `piperine-transpile/src/load.rs` keeps the reads of `Library`.
- The POM is not written (the UNBREAKABLE RULE): an extern module is reflected as authored; the foreign body is an IR node.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to use |
| --------- | -------- | ---------- |
| `Loaded` | `crates/piperine-transpile/src/load.rs` | Keep its `size`/`minor` read and `module(name)`; widen `open` to a `LoadRequest`; the cache path builds its request from `CacheManifest::library_sha256` |
| `AbiSource::FILES` | `crates/piperine-transpile/src/abi_source.rs` | The fingerprint is computed over exactly this table; the existing test that compares the table with the crate's directory keeps both honest |
| `Modules` | `crates/piperine-plan/src/netlist.rs:14` | `ForeignLibraries` answers `module(body)` for foreign bodies; `PlanNetlist::circuit` does not change shape |
| `CircuitBuilder::device`, `ParamValue` | `crates/piperine-solver/src/circuit/{builder,bind}.rs` | The bind of a foreign instance; `ParamValue` gains `Text` |
| `Resolver`, `PackageGraph`, `ResolverOptions` | `crates/piperine-project/src/resolver.rs` | The graph gains each package's device libraries and tools; `ResolverOptions` gains `FrozenMode` |
| `Lockfile`, `LockedPackage` | `crates/piperine-project/src/lockfile.rs` | Extended to version 2 and `[[artifact]]` |
| `GitCheckout` | `crates/piperine-project/src/git.rs` | Unchanged; `update` calls it without the locked commit |
| `Toolchain::host_target` | `crates/piperine-transpile/src/toolchain.rs:82` | Moves to `piperine-native::HostTarget`; the toolchain reads it from there |
| `CommandRow`, `ArgumentRow` tables | `crates/piperine-cli/src/cli.rs` | New commands are rows (rule 7: data tables, no macros) |
| `RefusalRow` table | `crates/piperine-language/src/refusal/forms.rs` | `ExternModule` leaves it; `ExternFunction` gets the owner `native-functions` |
| `piperine-device-fixtures` | `crates/piperine-device-fixtures` | Its resistor, diode and UART types become the reference device library's device types (one source, two packagings) |
| `ToleranceContract`, the twins | `crates/piperine-parity` | The parity of DEV-08 and OSD-04, unchanged tolerances |
| The validation of shapes | `crates/piperine-abi/src/validate.rs` | Runs on every foreign default shape before the declaration check |

### Integration Points

| System | Integration method |
| ------ | ------------------ |
| `Session::open` (`crates/piperine-api/src/session.rs:381`) | After elaboration and before `bind`: obtain artifacts, load, check declarations, then pass `ForeignLibraries` beside the compiled library as `Modules` |
| `ApiProject::check` | Runs `DeclarationCheck` for foreign bodies whose artifact is at hand (DEV-07 AC 5) |
| The transpiler's fused unit (MD-91, from `digital-performance`) | A foreign body is never a member of a fused unit; the fusion pass skips the body kind |
| The Python host (`piperine-python`, `host_surface.tsv`) | No new host surface in v1: the failures are `Failure` variants that already cross; the gate file gains no row unless `Failure` gains a variant |

---

## Components

### `HostTarget`, `TargetTriple` (`piperine-native`)

- **Purpose**: say what this host loads.
- **Location**: `crates/piperine-native/src/target.rs`
- **Interfaces**:
  - `HostTarget::current() -> HostTarget`: the triple the binary was built for, from a data table over `(ARCH, OS, target_env)`.
  - `HostTarget::triple(&self) -> &TargetTriple`
  - `HostTarget::has_feature(&self, name: &str) -> Option<bool>`: `None` for a name the architecture cannot test (ART-01 AC 4).
  - `TargetTriple::parse(text) -> Result<TargetTriple, TargetError>`; `architecture()`, `operating_system()`, `environment()`.
- **Dependencies**: the standard library's feature detection.
- **Reuses**: `Toolchain::host_target`'s table.

### `NativeImage` (`piperine-native`)

- **Purpose**: read what a file is before the dynamic loader sees it (ART-08).
- **Location**: `crates/piperine-native/src/image.rs`
- **Interfaces**:
  - `NativeImage::read(file: &Path) -> Result<NativeImage, NativeError>`: the first 64 bytes; container `Elf | MachO | Pe | Script | Unknown`, and the machine (`e_machine`; the Mach-O `cputype`; the PE `Machine` at the offset `e_lfanew` gives).
  - `NativeImage::admits(&self, host: &HostTarget) -> Result<(), ImageMismatch>`: both sides named, ready for the `E0372` text.
- **Dependencies**: none. No `unsafe`: it parses bytes.
- **Note**: a Mach-O universal header is reported as `MachO universal` and refused (AFK-5: no fat container).

### `LoadRequest`, `NativeLibrary` (`piperine-native`)

- **Purpose**: the one sequence by which a foreign file becomes code in the process.
- **Location**: `crates/piperine-native/src/library.rs` (the crate's only `unsafe`)
- **Interfaces**:
  - `LoadRequest { file: PathBuf, sha256: Sha256Digest }`
  - `NativeLibrary::open(request: &LoadRequest, host: &HostTarget) -> Result<NativeLibrary, NativeError>`: (1) hash the bytes and compare, (2) `NativeImage::read` and `admits`, (3) `dlopen`, (4) leak the handle.
  - `NativeLibrary::symbol<T: Copy>(&self, name: &str) -> Option<T>`
- **Dependencies**: `libloading`, `sha2` (both already in the workspace, through `piperine-transpile`).

### `Loaded` (`piperine-transpile`, changed)

- **Purpose**: a device-ABI library, opened and admitted.
- **Interfaces**:
  - `Loaded::open(request: &LoadRequest, contract: Contract) -> Result<Loaded, TranspileError>`
  - `Contract::CacheBuilt` (the cache key vouches for the contract, as today) or `Contract::Fingerprint(u64)` (compare `Library.fingerprint`).
  - unchanged: `names()`, `module(name)`, `derive(…)`.
- **Order** (DEV-06): `NativeLibrary::open`; the symbol `piperine_abi_1`; `size`, `minor`; `fingerprint`; `flags`; then the tables.

### `OsdiLibrary`, `OsdiAdapter` (`piperine-osdi`)

- **Purpose**: serve an OSDI 0.4 file as a device-ABI `Library`.
- **Location**: `crates/piperine-osdi/src/{descriptor,adapter,calls,shape}.rs`
- **Interfaces**:
  - `OsdiLibrary::open(request: &LoadRequest, host: &HostTarget) -> Result<&'static RawLibrary, OsdiError>`
  - `OsdiDescriptor`: the 0.4 descriptor read as plain values (terminals, internal nodes, params, opvars, noise sources, the Jacobian's entries).
  - `OsdiAdapter::device_type(&OsdiDescriptor) -> DeviceType` through the typed authoring surface of `piperine-abi` (`DeviceImplementation`), not through hand-built raw tables.
- **The map** (OSD-02 AC 2): terminal to a continuous `PORT` pin; internal node to a `PRIVATE` continuous pin with `POTENTIAL`; param to a `PARAMETER` pin (`F64` or an integer leaf); the resistive residual and Jacobian to terms with partials; the reactive part to `DDT` terms; `$limit` to the limit table; a noise source to a small-signal source; an opvar to an operating-point variable; temperature and multiplicity to session nets (`TEMPERATURE`, `SESSION_PARAMETER "multiplicity"`, both `OPTIONAL`).
- **Node collapse**: the collapsed pairs depend on params, so `create` returns the instance's own shape; a `set` that changes it is `RESHAPE` (ABI §9.3), which the host turns into `E0803` during a run (OSD-08).

### `ForeignBody` (`piperine-ir`)

- **Purpose**: the elaborated form of an extern module: what the declaration says, nothing the binary says.
- **Location**: `crates/piperine-ir/src/foreign.rs`
- **Interfaces**: see "Data Models". Printed and parsed by the IR's printer and parser; `Ir::check` holds that every foreign instance names a foreign body and gives no more ports than it declares.

### `ProjectManifest` v2, `ManifestEditor` (`piperine-project`)

- **Purpose**: the three capabilities in `Piperine.toml`; edits that keep the author's bytes.
- **Location**: `crates/piperine-project/src/manifest.rs`, `manifest/{device_library,tool,prebuilt}.rs`, `manifest_editor.rs`
- **Interfaces**:
  - `ProjectManifest::device_libraries() -> &[DeviceLibrary]`, `tools() -> &[Tool]`, `license()`, `host_requirement()`
  - `Capabilities::of(&ProjectManifest, crate_root: &Path) -> Capabilities` (deduced, no `kind` key)
  - `ManifestEditor::open(dir)`, `add_dependency(&Dependency)`, `remove_dependency(name)`, `set_prebuilt(entry, target, &PrebuiltArtifact)`, `write()`: format-preserving (`toml_edit`).
- **Reuses**: `ProjectManifest::parse`, `Requirement`.

### `Artifacts` (`piperine-project`)

- **Purpose**: turn "this entry, for this host" into a file and its hash.
- **Location**: `crates/piperine-project/src/artifacts/{choice,fetch,cargo_build,cache}.rs`
- **Interfaces**:
  - `ArtifactChoice::of(entry: &ArtifactEntry, host: &HostTarget, pins: &TrustLedger) -> Result<ArtifactSource, PackageError>`: the order of ART-02 AC 1; the `E0179` that lists the targets offered.
  - `ArtifactSource::{Cached, Prebuilt { target, location, sha256 }, Built { crate_directory }, File { path }}`
  - `Artifacts::obtain(&self, request: &ArtifactRequest, mode: FrozenMode) -> Result<ObtainedArtifact, PackageError>`
  - `ObtainedArtifact { file, sha256, pin: ArtifactPin }`
  - `CargoBuild::run(crate_directory, target: Option<&TargetTriple>) -> Result<PathBuf, PackageError>`: `PIPERINE_CARGO`, else `cargo` on `PATH`.
  - `ArtifactCache::store(bytes) -> PathBuf` under `<cache>/plugins/<sha256>/`, written to a temporary name and renamed (ART-11 AC 3).
- **Dependencies**: `ureq`, `sha2`, `piperine-native`.

### `Lockfile` v2, `TrustLedger`, `FrozenMode` (`piperine-project`)

- **Purpose**: the pins and the TOFU rule.
- **Location**: `crates/piperine-project/src/lockfile.rs`, `trust.rs`
- **Interfaces**:
  - `Lockfile::artifacts() -> &[LockedArtifact]`
  - `TrustLedger::judge(&self, pin: &ArtifactPin) -> TrustVerdict`: `FirstUse`, `Matches`, `Differs { recorded, found }`.
  - `TrustLedger::record(&mut self, pin: ArtifactPin, mode: FrozenMode) -> Result<(), PackageError>`: `E0178` under `--locked`.
  - `FrozenMode { locked: bool, offline: bool }`, a field of `ResolverOptions`.

### `ForeignLibraries` (`piperine-api`)

- **Purpose**: the session's table from a foreign body to its device type.
- **Location**: `crates/piperine-api/src/foreign/{libraries,declaration_check,stub}.rs`
- **Interfaces**:
  - `ForeignLibraries::open(ir: &Ir, graph: &PackageGraph, artifacts: &Artifacts, mode: FrozenMode) -> Result<ForeignLibraries, Failure>`: for each distinct link target: obtain, load (device library through `Loaded`, OSDI through `OsdiLibrary`), validate the default shape, run `DeclarationCheck`.
  - `impl Modules for ForeignLibraries`
  - `DeclarationCheck::of(body: &ForeignBody, shape: &ShapeView) -> Vec<Failure>`: `E0373` per port and param with its span; the `"cosim"` profile (`E0374`); the text-flag rule.
  - `DeclarationStub::of(library: &Loaded) -> String`: the inverse of the check, printed MSL (DEV-09).
- **Dependencies**: `piperine-project`, `piperine-transpile`, `piperine-osdi`, `piperine-plan`.

### `ExternalCommand`, `ToolTable` (`piperine-api` for the lookup, `piperine-cli` for the spawn)

- **Purpose**: `piperine <name>` for a name that is no built-in.
- **Interfaces**:
  - `ToolTable::of(graph: Option<&PackageGraph>, home: &Path, path: &OsStr) -> ToolTable`: the three sources in order, clashes refused (TOOL-04 AC 3).
  - `ToolTable::find(name) -> Option<FoundTool>`, `ToolTable::listing() -> ToolListing` (the three lines of `--list`).
  - `ExternalCommand::run(tool: &FoundTool, arguments, root: Option<&Path>) -> ExitCode` (in the CLI: it spawns).

---

## Data Models

### The manifest, version 2

```toml
[package]
name = "avr"
version = "0.3.0"
license = "GPL-3.0-or-later"        # new: shown, never blocks
piperine = "0.5"                    # new: a requirement on the host's version

[dependencies]                      # capability 1: src/lib.msl and what it uses
pins = { git = "https://example.org/piperine-pins", tag = "v1.2.0" }

[device-libraries.avr]              # capability 2: one device-ABI library
crate = "native"                    # optional source: a cargo cdylib crate, relative to the manifest

[device-libraries.avr.prebuilt]     # one package, many targets: target -> artifact
x86_64-unknown-linux-gnu  = { path = "prebuilt/x86_64-unknown-linux-gnu/libavr.so",   sha256 = "9f2c…" }
aarch64-unknown-linux-gnu = { path = "prebuilt/aarch64-unknown-linux-gnu/libavr.so",  sha256 = "07d1…" }
aarch64-apple-darwin      = { path = "prebuilt/aarch64-apple-darwin/libavr.dylib",    sha256 = "41be…" }
x86_64-pc-windows-msvc    = { url = "https://example.org/avr-0.3.0-x64.dll",          sha256 = "c3aa…", features = ["avx2"] }

[device-libraries.bsim4]            # capability 2: OSDI files, one per target
format = "osdi"
[device-libraries.bsim4.prebuilt]
x86_64-unknown-linux-gnu = { path = "models/x86_64-unknown-linux-gnu/bsim4.osdi", sha256 = "5e0b…" }

[tools.avr-flash]                   # capability 3: a compiled tool
crate = "tools/flash"
[tools.avr-flash.prebuilt]
x86_64-unknown-linux-gnu = { path = "prebuilt/x86_64-unknown-linux-gnu/piperine-avr-flash", sha256 = "88a0…" }

[tools.avr-report]                  # capability 3: a script, the same file on every target
script = "tools/report.py"
```

| Rule | |
| ---- | - |
| Target key | A Rust target triple. It gives the architecture, the operating system and the libc or ABI environment (`gnu`, `musl`, `msvc`). |
| `features` | Optional CPU features the artifact needs. The artifact matches only a host that has them all. One entry per triple: a package that wants a baseline and an AVX2 build ships the baseline as prebuilt and leaves AVX2 to a source build. |
| `path` or `url` | Exactly one. A `path` stays inside the package directory. A `url` is `https://` or `file://`. |
| `sha256` | Required: the author's hash, checked on fetch, before the pin. `piperine prebuild` writes it. |
| `crate` | Optional when a `prebuilt` entry exists; the fallback for a host no entry matches. Not allowed with `format = "osdi"`. |
| Layout written by `prebuild` | `prebuilt/<target>/<file name the platform gives>`. No fat container (AFK-5). |

### The lockfile, version 2

```toml
version = 2

[[package]]
name = "avr"
version = "0.3.0"
source = "git+https://example.org/avr-piperine?tag=v0.3.0"
commit = "4e1d2a9c0b7f3e8a11d6c2b94f0a5e7d3c1b2a90"
license = "GPL-3.0-or-later"

[[artifact]]                        # prebuilt: pinned by its output, per target
package = "avr"
library = "avr"
target = "x86_64-unknown-linux-gnu"
origin = "prebuilt"
sha256 = "9f2c…"
abi = "1.0+3b7e91a2c4d5e6f7"

[[artifact]]                        # the same library on another machine: added on first use there
package = "avr"
library = "avr"
target = "aarch64-unknown-linux-gnu"
origin = "prebuilt"
sha256 = "07d1…"
abi = "1.0+3b7e91a2c4d5e6f7"

[[artifact]]                        # built by cargo: pinned by its input (Cargo.lock style)
package = "avr"
library = "avr"
target = "riscv64gc-unknown-linux-gnu"
origin = "built"
commit = "4e1d2a9c0b7f3e8a11d6c2b94f0a5e7d3c1b2a90"
cargo-lock = "c07a…"                # no rustc: the compiler keys the local cache (AFK-8)
abi = "1.0+3b7e91a2c4d5e6f7"

[[artifact]]                        # an .osdi file linked by path: native code, pinned by its output
package = "blink"
file = "models/bsim4.osdi"
target = "x86_64-unknown-linux-gnu"
origin = "file"
sha256 = "5e0b…"

[[artifact]]                        # a tool
package = "avr"
tool = "avr-flash"
target = "x86_64-unknown-linux-gnu"
origin = "prebuilt"
sha256 = "88a0…"
```

| Rule | |
| ---- | - |
| Identity of an entry | (`package`, one of `library`, `tool`, `file`, `target`). One entry per identity. |
| Order | By `package`, then the name, then `target`: a stable diff. |
| Other targets | Kept byte-identical and never checked on this host. |
| A script tool | Pinned with `target = "any"`, `origin = "file"`. |
| A built artifact of a `path` package | No entry (AFK-7). |
| `abi` | Only for a device library that exports `piperine_abi_1`. `"<major>.<minor>+<fingerprint as 16 hex digits>"` before the release; `"1.0"` after it. Informative beside the load-time check; a different `abi` on a matching `sha256` cannot happen. |
| `$PIPERINE_HOME/tools.lock` | The same format, for `piperine install` (TOOL-03 AC 5). |

### `ForeignBody` (IR)

```rust
/// The elaborated form of one extern module.
pub struct ForeignBody {
    pub name: String,                    // the module's path
    pub contract: ForeignContract,       // Device | Cosim | Osdi
    pub link: LinkTarget,
    pub model: Option<String>,
    pub ports: Vec<ForeignPort>,         // in declaration order
    pub params: Vec<ForeignParam>,
    pub origin: Origin,                  // the span of the ABI string
}
pub enum LinkTarget {
    Library { package: String, library: String },   // #[link("avr")]
    File { path: PathBuf },                         // #[link("../models/x.osdi")], resolved
}
pub struct ForeignPort { pub name: String, pub kind: ForeignPortKind, pub origin: Origin }
pub enum ForeignPortKind {
    Node { nature: NatureId },
    Carrier { layout: LayoutId, direction: Direction },
}
pub struct ForeignParam { pub name: String, pub value_type: ForeignParamType, pub default: Option<ConstId>, pub origin: Origin }
pub enum ForeignParamType { Layout(LayoutId), Text }
```

**Relationships**: an instance of the IR names a `ForeignBody` as it names any body. Nothing in the POM changes.

### ABI additions

```rust
#[repr(C)] pub struct Library {
    pub size: u32,                          // @0
    pub minor: u32,                         // @4
    pub name: Str,                          // @8
    pub build: Str,                         // @24
    pub device_types: List<DeviceType>,     // @40
    pub fingerprint: u64,                   // @64   new
    pub flags: u32,                         // @72   new: library_flag::SERIAL_INSTANCES 1     size 80
}
// discrete_pin_flag::TEXT      — a PARAMETER whose value is UTF-8 of any length, given at create only
// linkage_flag::POTENTIAL      — under PRIVATE on a continuous pin: a node unknown of the instance's own
```

The first 64 bytes do not move, so a loader finds `fingerprint` at a fixed offset before it trusts anything else.

---

## The load path

One sequence for every library the cache did not build. Each step names the failure it owns.

| # | Step | Owner | Failure |
| - | ---- | ----- | ------- |
| 1 | Resolve the graph; check each package's `piperine` requirement | `Resolver` | `E0172` to `E0174`, `E0173` (host requirement) |
| 2 | Elaborate; collect the distinct `LinkTarget`s of the foreign bodies | `piperine-language`, `ForeignLibraries` | `E0370`, `E0371`, `E0372` (no `#[link]`, unknown library name), `E0374` (declared ports) |
| 3 | Choose the artifact for the host's target | `ArtifactChoice` | `E0179` (no target matches and no build possible; lists the targets) |
| 4 | Obtain it: the cache, else fetch and compare with the author's `sha256`, else `cargo build` | `Artifacts` | `E0179` (download, author hash, cargo), `E0178` (`--offline`) |
| 5 | Judge the pin: first use records, a match passes, a difference stops | `TrustLedger` | `E0177` (differs), `E0178` (`--locked` would add) |
| 6 | Hash the file's bytes against the expected sha256 | `NativeLibrary::open` | `E0372` |
| 7 | Read the header: container and machine against the host | `NativeImage` | `E0372` ("`ELF aarch64`, this host loads `ELF x86_64`") |
| 8 | `dlopen`; leak the handle | `NativeLibrary::open` | `E0372` |
| 9 | Device library: find `piperine_abi_1`; read `size`, `minor`; compare `fingerprint`; read `flags`. OSDI: read the descriptor's version, build the `Library` | `Loaded`, `OsdiLibrary` | `E0372` |
| 10 | Validate each default shape (ABI §10) | `piperine-abi` | the validation's own report (ABI §13) |
| 11 | Find the model; check the declaration against the default shape | `DeclarationCheck` | `E0372` (no such model), `E0373`, `E0374` (profile) |
| 12 | Bind: `PlanNetlist::circuit` with `ForeignLibraries` as `Modules` | `piperine-plan`, `piperine-solver` | the bind's own errors |

Steps 6 to 8 are the same code for a generated library (its hash comes from the cache manifest) and for an `.osdi` file. Step 7 runs before step 8 everywhere, so a file of another architecture is a named error and never a crash.

```mermaid
sequenceDiagram
    participant C as piperine run
    participant S as Session::open
    participant P as piperine-project
    participant N as piperine-native
    participant L as Loaded / OsdiLibrary
    participant K as DeclarationCheck
    C->>S: project, run, FrozenMode
    S->>P: resolve graph
    S->>S: elaborate (pure), collect link targets
    S->>P: obtain(artifact, host target)
    P-->>S: file, sha256, pin
    S->>P: judge and record pin (TOFU)
    S->>N: open(LoadRequest)
    N->>N: sha256, then header, then dlopen
    N-->>L: NativeLibrary
    L->>L: size, minor, fingerprint, flags
    L-->>S: &'static RawLibrary
    S->>K: declaration x default shape
    K-->>S: ok, or E0373 at a span
    S->>S: bind (one call for generated and foreign)
```

---

## The TOFU state machine

One machine per identity (`package`, name, `target`), for the host's target only. `m` is the `FrozenMode`.

```mermaid
stateDiagram-v2
    [*] --> Absent
    Absent --> Pinned: first use, not locked / record silently
    Absent --> Refused_E0178: first use, --locked / write nothing
    Pinned --> Pinned: use, pin matches / load, write nothing
    Pinned --> Refused_E0177: use, pin differs / name both values
    Refused_E0177 --> Pinned: piperine update <package> / record again
    Pinned --> Absent: piperine remove, or the library leaves the manifest
    Refused_E0178 --> Absent: (no state change)
```

| What is compared | `prebuilt`, `file` | `built` |
| ---------------- | ------------------ | ------- |
| The pin | the output `sha256` | `commit`, sha256 of `Cargo.lock` |
| "Matches" | the file's bytes hash to the pin | the commit and the `Cargo.lock` hash equal the pin; the compiler and the output's bytes are not compared |
| Where the output hash lives | the lockfile | the local cache only |
| The local cache key | the output `sha256` | commit (or, for a `path` package, a hash of the crate's files), `Cargo.lock` hash, rustc version, host target |
| Another rustc on the same pin | n/a | a cache miss: build again; the lockfile is untouched and there is no `E0177` (AFK-8) |
| A build with other bytes on another machine | n/a | not a mismatch (ART-05 AC 3) |

Order with the author's hash: fetch, compare with the manifest's `sha256` (`E0179` on a difference), then judge the pin. A package republished under the same tag with a new binary and a new manifest `sha256` passes the author's check and stops at the pin with `E0177`: that is the case TOFU exists for.

Entries of other targets are outside the machine: never read as a verdict, never removed by a use.

`--offline` is orthogonal: it removes the fetch transitions and turns "not in the cache" into `E0178`.

---

## ABI version and capability negotiation

| Layer | What is compared | Rule | When it ends |
| ----- | ---------------- | ---- | ------------ |
| Machine | The file's container and machine against the host (ART-08) | Equal, or `E0372` | never |
| Major | The exported symbol `piperine_abi_1` | Present, or `E0372` | never |
| Size | `Library.size` against the offsets the host reads | At least through `flags`, or `E0372` "predates the fingerprint" | never (ABI §11.3) |
| Minor | `Library.minor` | Not newer than the host's, or `E0372` (ABI §11.3) | never |
| Fingerprint | `Library.fingerprint` against `piperine_abi::FINGERPRINT` | Equal, or `E0372` naming both. Skipped for `Contract::CacheBuilt` | At release 1.0 the constant becomes 0 and the rule becomes "is 0" (AFK-4) |
| Flags | `Library.flags` | Every bit known; `SERIAL_INSTANCES` implies every reaction `IRREVERSIBLE` | never |
| Capabilities | none as flags | The shape says what a device does (its tables, its reactions' flags). No capability flag duplicates the shape | n/a |
| Host version | `[package] piperine` against the running version | The requirement table of §3.6 | never |

**The fingerprint.** `piperine_abi::FINGERPRINT: u64` is a constant in `crates/piperine-abi/src/fingerprint.rs`: the first 8 bytes of the SHA-256 over the files of `AbiSource::FILES` in table order (each as path, a zero byte, the text), `fingerprint.rs` itself left out. A test of `piperine-transpile` recomputes it and fails with the value to paste. No build script, no macro: a constant and a ratchet. A plugin author gets the value by depending on `piperine-abi`; the typed authoring surface writes it into `Library`.

It is conservative on purpose: a comment edit in `piperine-abi` changes it and every prebuilt plugin must be rebuilt. That is the cost of an unreleased contract, and release 1.0 (F7) ends it.

**`SERIAL_INSTANCES`.** The solver keeps, per loaded library that carries the flag, one lock that every call into the library takes. Today no two device calls overlap at all, so the lock is uncontended; it is the rule that a later parallel evaluation must keep.

---

## The stub and the check

The check and the stub are the two directions of one table, `DeclarationRule`, so they cannot drift apart.

| Declaration | Default shape | Check (`E0373` unless said) | Stub writes |
| ----------- | ------------- | --------------------------- | ----------- |
| Port `i`, a node of nature `N` | The continuous pin with `port(i)` | A continuous pin stands at position `i` | `<pin name>: Electrical` (the nature of the pin's unit; `Electrical` for `V`) |
| Port `i`, `in`/`out` carrier of type `T` | The discrete pin with `port(i)` | Kind; `T`'s layout equals the pin's; `in` reads only, `out` is written | `in <name>: <type of the layout>` |
| Port count | The highest `port_position` + 1 | Equal | all of them |
| Param `p: T` | The `PARAMETER` pin named `p` | Exists; `T`'s layout equals the pin's | `p: <type> = <initial value>;` |
| Param `p: str` | The `PARAMETER` pin named `p` with `TEXT` | The flag is there (and absent for every other type) | `p: str = "<initial text>";` |
| (not listed) | Another `PARAMETER` pin | Allowed: it keeps its default (§8.5.10) | listed anyway: the author deletes what the user should not see |
| `"cosim"` | Reactions, pins, functions | Every reaction `IRREVERSIBLE`, no continuous pin, no analog function (`E0374`) | `extern "cosim"` when all three hold, else `extern "device"` |
| `"osdi"` | The adapter's shape | No `str` param; ports are nodes | not generated in v1 for OSDI (the descriptor's names are the model's documentation); `plugin stub` on an `.osdi` path is refused by name with the owner in `GAPS.md` |

Port names are not compared: §8.5.10 matches terminals "in number and order". The stub writes the pin's names so that a hand reader sees them.

A layout the stub cannot name as an MSL type (a struct layout with no declaration in reach) is printed as a comment and the command exits 1 (DEV-09 AC 4): the author writes that type by hand.

Where each check runs:

| Check | Where | Why there |
| ----- | ----- | --------- |
| The ABI string, `#[link]`'s form, body items, declared port kinds of `"cosim"` and `"osdi"` | `piperine-language` (checker and elaborator) | They read the source only |
| Library name against the manifest | `ForeignLibraries`, with the `PackageGraph` | `piperine-language` does not read manifests of device libraries |
| Everything against the binary | `DeclarationCheck` in `piperine-api`, before the bind; also in `check` when the artifact is at hand | Q6: elaboration reads no artifact |

---

## The CLI subcommands

Every command is a `CommandRow`; every rule it applies lives in `piperine-project` or `piperine-api`.

| Command | Arguments | Does | Phase |
| ------- | --------- | ---- | ----- |
| `piperine add [<name>]` | `--git <url>` with at most one of `--rev`, `--tag`, `--branch`; or `--path <dir>`; `--locked` is refused (exit 2) | Edit the manifest, resolve, write the lockfile; print the native notice | F1, F4 (notice) |
| `piperine remove <name>` | | Edit the manifest, drop unreachable lockfile entries | F1 |
| `piperine tree` | `--licenses`, `--locked`, `--offline` | Print the graph with capabilities and targets | F1, F4 (targets) |
| `piperine update [<package>]` | `--offline` is refused (exit 2) | Resolve again; record artifact pins again for the host's target | F1, F2 (artifacts) |
| `--locked`, `--offline` | on `check`, `build`, `run`, `test`, `tree` | `FrozenMode` | F1, F4 (artifacts) |
| `piperine plugin stub <library>` | `--out <file>`, `--force` | Print the declarations of a device library | F2 |
| `piperine prebuild` | `--target <triple>` (repeatable), `--library <name>`, `--tool <name>` | Cross-build with `cargo build --release --target`, lay out `prebuilt/<target>/`, fill the `prebuilt` tables | F4 (libraries), F5 (tools) |
| `piperine install <tool>` | `--git …` or `--path <dir>` | Build or fetch a tool into `$PIPERINE_HOME/bin` | F5 |
| `piperine uninstall <tool>` | | Remove it | F5 |
| `piperine --list` | | Built-in, installed, project tools | F5 |
| `piperine <name> [args]` | anything | An external subcommand: graph tools, `$PIPERINE_HOME/bin`, `PATH` | F5 |
| `piperine clean --cache` | (exists) | Also removes `<cache>/plugins/` | F4 |

Output style follows the modelling document's §5: a right-aligned verb, then the fact (`Resolving`, `Native`, `Locked`, `Added`, `Building`, `Installed`). The exact lines are pinned by the CLI's tests when the tasks are written; the Book's listings then hold them.

---

## Error-code plan

Proposed codes. F0 confirms each is still free on the day (the features ahead of this one may take codes) and writes them into `docs/spec/`.

| Code | State today | After | Raised by | Requirements |
| ---- | ----------- | ----- | --------- | ------------ |
| `E0170` | raised | unchanged; also `add` outside a package | `piperine-project` | PKG-01 |
| `E0171` | raised | + `license`, `piperine`, `[device-libraries]` and its `prebuilt` entries, a triple that does not parse, an unknown CPU feature, a `[native]` table | `ProjectManifest::parse` | PKG-07, DEV-04, ART-01, DOC-05 |
| `E0172` | raised | unchanged | `Resolver` | PKG-01 |
| `E0173` | raised | + a `piperine` requirement the host does not satisfy; + one package name at two sources or commits | `Resolver` | PKG-07, PKG-09 |
| `E0176` | raised | `version` 1 or 2; the forms of `[[artifact]]` | `Lockfile::parse` | PKG-08 |
| `E0177` | **new** | a package's artifact that does not match its lockfile pin | `TrustLedger` | ART-05, OSD-09 |
| `E0178` | **new** | a resolution refused by `--locked` (something would be added or changed) or by `--offline` (something is not local) | `Resolver`, `TrustLedger`, `Artifacts` | PKG-05, PKG-06, ART-06, ART-07 |
| `E0179` | **new** | an artifact that cannot be obtained: no artifact for the host's target and no build possible, a failed download, an author hash that does not match, a failed cargo build | `Artifacts` | DEV-05, ART-02, ART-03 |
| `E0370` | in the spec, raised for `"intrinsic"` | raised for every extern module | checker | DEV-01 |
| `E0371` | in the spec, raised nowhere | raised; lists three strings | checker | DEV-01 |
| `E0372` | in the spec, raised nowhere | elaboration: `#[link]` missing or malformed. Host: unknown library name, hash, format or architecture, `dlopen`, symbol, size, minor, fingerprint, flags, OSDI version, model | checker; `ForeignLibraries`, `piperine-native`, `Loaded`, `OsdiLibrary` | DEV-01, DEV-02, DEV-06, DEV-11, DEV-12, ART-08, OSD-01 |
| `E0373` | in the spec, raised nowhere | host: a port or a param that does not match the shape | `DeclarationCheck` | DEV-07, DEV-10, OSD-01 |
| `E0374` | in the spec, raised nowhere | checker: a declared port the ABI string does not allow. Host: the `"cosim"` profile against the binary | checker; `DeclarationCheck` | COS-01, COS-02, OSD-01 |
| `E0803` | raised | + a `set` of a text param; + a `set` that would reshape a foreign instance | `piperine-api` | DEV-08, DEV-10, OSD-08 |
| `E0502`, `E0507` | raised | unchanged; reached by a foreign device's wake and values | solver | edge cases |
| `P0010` | raised (host usage) | + `[tools]` entries: a clash with a built-in, a clash between two packages, a malformed entry | `ToolTable` | TOOL-02, TOOL-04 |
| `P0001` | `extern module`, `extern function` | `extern module` leaves the refusal table; `extern function` stays with the owner `native-functions` | checker | DOC-05 |
| `E0123`, `E0124` | in the spec, raised nowhere | unchanged: `native-functions` | - | out of scope |

Every failure message names the thing, both values where two are compared, and the way out (CLAUDE.md rule 2). No `unwrap` or `expect` on a path that a manifest, a lockfile, a URL, a file header or a foreign library can reach (rule 9).

---

## Test strategy

Tests derive from the spec's criteria. A target lives in the crate it exercises; root `tests/` holds only the integrated ones.

| Layer | Target (new unless said) | Holds |
| ----- | ------------------------ | ----- |
| `piperine-native` | `tests/image.rs`, `tests/target.rs`, `tests/library.rs` | Header tables for ELF, Mach-O and PE on each machine, written by the test as 64-byte files: no cross toolchain is needed to prove ART-08. Triple parsing. The order hash, header, `dlopen` (a file with a good header and a bad hash is never opened) |
| `piperine-project` | `tests/manifest_v2.rs`, `tests/lockfile_v2.rs`, `tests/manifest_editor.rs`, `tests/artifact_choice.rs`, `tests/trust.rs`, `tests/frozen.rs` | Every `E0171`/`E0176` form; byte-identical edits; the choice table of ART-02 as data rows (host, entries, expected source or the `E0179` text); every transition of the TOFU machine; `--locked` and `--offline` against a local bare repository and `file://` URLs, no network |
| `piperine-language` | existing `spec_text.rs`; `tests/extern_modules.rs` | Each amended sentence; `E0370`, `E0371`, the elaboration half of `E0372`, `E0374`; the POM unchanged by elaboration (reflection before and after) |
| `piperine-ir` | existing printer/parser round-trip target | `ForeignBody` round-trips; `Ir::check` refusals |
| `piperine-abi` | existing layout test; `tests/fingerprint.rs` lives in `piperine-transpile` beside `abi_source.rs` | New offsets and size; validation rules for `TEXT` and `POTENTIAL`; the fingerprint ratchet |
| `piperine-transpile` | `tests/load_foreign.rs` | `Contract::Fingerprint` refusals: wrong fingerprint, short `size`, unknown flag, newer `minor` |
| `piperine-osdi` | `tests/descriptor.rs`, `tests/adapter.rs` | The fixtures' descriptors read; the adapter's shapes pass validation; partials pass `PartialsCheck` |
| `piperine-api` | `tests/foreign_devices.rs`, `tests/declaration_check.rs`, `tests/stub.rs`, `tests/tools.rs` | The reference package end to end: `use`, place, run; every `E0373` row with its span; stub then check passes; the tool table's order and clashes |
| `piperine-parity` | twins `foreign_divider`, `foreign_diode`, `osdi_divider`, `osdi_diode` | Parity with the MSL twins and ngspice under the unchanged `ToleranceContract`; the OpenVAF diode with a skip line when the tool is absent |
| `piperine-cli` | `tests/packages.rs`, `tests/external_commands.rs` | Exit codes and printed lines of each command |
| Root | `tests/integrated/extensions.rs`; `tests/book/` chapter module | A project that depends on the reference package by git (a local bare repository): `add`, `run --locked`, a flipped byte, `update`. The Book's listings |
| Benches | `flops10000_horizon` (from `digital-performance`) | COS-07 |
| Guards | `piperine-repository-guards` | `boundaries` (the new crates' rows), `structure`, the `test = false` list if a target is slow |

**The reference package** (`tests/e2e/packages/reference-devices/`): a Piperine package with `src/lib.msl` (the stub's output, committed), `[device-libraries.reference]` with `crate = "native"`, and a script tool. Its `native/` crate is a `cdylib` over `piperine-abi` (by path) whose device types are `piperine-device-fixtures`' resistor, diode with limiting, UART receiver with a call counter, horizon reader, a text-param echo and a panicking device. Tests build it once per test process with cargo into the per-worktree `CARGO_TARGET_DIR`. It closes device-plugins gap 7 (stock devices outside test helpers).

**No network in any test.** Git dependencies use local bare repositories; prebuilt URLs use `file://`.

**Multi-target without four machines.** The choice, the lockfile and the pre-`dlopen` check are tested with data: a manifest of four `prebuilt` entries, a `HostTarget` constructed for each triple, and header-only fixture files. One real load runs on the test machine's own target.

**Memory and disk** (project limits): the reference package's cargo build is one heavy job; the tasks keep it out of parallel with other builds.

---

## Phase outline

Tasks are not written here. Counts are estimates for sizing the batches.

| Phase | Content | Requirements | Tasks (about) | Merge |
| ----- | ------- | ------------ | ------------- | ----- |
| F0 | Spec text: amendments A1 to A14 and B1 to B5 written into `docs/spec/` and `docs/abi/` with `spec_text.rs` assertions pinned to today's refusals where code is not there yet; the `MD` record; the refusal row of `extern function` gets its owner; `crates/piperine-language/tests/support/code_owners.tsv` repoints `E0371` to `E0374` to `extensions` and `E0123`, `E0124` to `native-functions`; artifacts of the Book and the specs republished | DOC-01 (text), DOC-02 (text), DOC-05 | 4 | |
| F1 | Capability 1: `ManifestEditor`; `license`, `piperine`; lockfile v2 (packages); `add`, `remove`, `tree`, `update`; `FrozenMode` for packages; the one-version rule; H18 | PKG-01 to PKG-10 | 14 | **M1** |
| F2 | Capability 2, the core: `piperine-native`; `Loaded` over `LoadRequest`; fingerprint and `Library.flags`; `extern "device"` in the checker; `ForeignBody` in IR and plan; `[device-libraries]` with `crate`; `CargoBuild`; `[[artifact]]` and `TrustLedger` for built and file origins; the pre-`dlopen` check; `ForeignLibraries`, `DeclarationCheck`; the reference package; `plugin stub`; the text param; faults; parity twins | DEV-01 to DEV-13, ART-04, ART-05, ART-08 | 24 | |
| F3 | Capability 2, `"cosim"` and the horizon: the profile's two checks; the UART receiver run; unknown inputs; the `HORIZON` correction in the plan; the bench V17 as an `extern "device"` | COS-01 to COS-07 | 10 | |
| F4 | Capability 2, prebuilt artifacts and targets: the `prebuilt` table with `path`, `url`, `features`; `ArtifactChoice`; fetch and the author's hash; the plugin cache; `--locked` and `--offline` with artifacts; many targets in one package; `piperine prebuild`; the native notice of `add`; targets in `tree` | ART-01 to ART-03, ART-06, ART-07, ART-09 to ART-12 | 13 | **M2** |
| F5 | Capability 3: `[tools]` (crate, script, prebuilt); `ToolTable`; external subcommands; `install`, `uninstall`, `tools.lock`; dependency tools under the ledger; `--list`; `prebuild --tool` | TOOL-01 to TOOL-06 | 8 | |
| F6 | Capability 2, OSDI: `piperine-osdi-fixtures`; the descriptor reader; private potential pins in the ABI and the analog solver (B6); the adapter's map; limiting, noise, opvars, metadata; temperature and multiplicity; reshape; `format = "osdi"` entries and `.osdi` pins; parity twins; the OpenVAF twin | OSD-01 to OSD-09 | 16 | |
| F7 | Closing: the Book chapter and listings; amendments B6 to B8 in the text; ABI release 1.0 (the fingerprint becomes 0, B7); `GAPS.md`, `ROADMAP.md`, `ARCHITECTURE.md`, CLAUDE.md's crate table; the full gate once | DOC-01 to DOC-04 | 6 | **M3** |
| | | 62 requirements | about 95 | |

Order constraints:

- F1 stands alone and can merge as M1 before F2 starts.
- F2 before F3, F4 and F6. F3 and F4 are independent of each other.
- F5 needs F4's `ArtifactChoice` and `TrustLedger` (tools are artifacts).
- F6 needs F2's load path and F4's `prebuilt` table (for `format = "osdi"`).
- The ABI release (F7) is last: every ABI addition of F2 and F6 lands in the unreleased contract, in place.
- Each merge is the repository owner's (MD-86); a Book change ends with the published artifacts and the user's Book review before the merge.

---

## What the earlier features change

The design is drawn against `main` at `87f131f42`. These features run first and touch the same code. `tasks.md` is written after them, against the code of that day.

| Feature | Touches | What this design expects afterwards |
| ------- | ------- | ----------------------------------- |
| `digital-performance` | `piperine-plan` (the fused unit, MD-91; the horizon and `crossing_reach`), the digital solver, `GAPS.md` V17 | The fusion pass has a body-kind test where foreign bodies are skipped. COS-06 corrects the horizon in the plan code as that feature leaves it; the fix may already be partly there (DP-P2 AC 9 is its gate) |
| `interpreter-removal` | `piperine-api/src/{backend,session}.rs` (`Backend`, `Session::bind`'s match), `piperine-plan`'s `Modules` doc, `piperine-interpreter` gone | One path through `Session::bind`: `ForeignLibraries` joins the compiled library there. `Modules` stays as the seam, or its successor does; if it is removed, `PlanNetlist::circuit` takes the two tables directly. No FM-15 (AFK-2) |
| `spice-models` phase 0 (`alias`) and phase 9 (`convolve`) | The checker's declaration code and the resolver of names; an ABI or solver addition for `convolve` | `extern` module declarations are checked beside `alias` declarations; an ABI addition of that feature changes the fingerprint's inputs but not its mechanism. The error codes it takes are re-read in F0 |
| `front-end-scaling` | The elaborator's structure, how bodies are produced and cached, the IR's arenas | `ForeignBody` is one more body kind in whatever arena layout that feature leaves; the elaboration of a placement of an extern module follows the new placement path. The IR printer and parser gain the node either way |
| The host improvements (`host-iii`, `host-analyses`, `sweeps-montecarlo-optimization`, `gradients`, `live-param-defaults`) | `Session` (continued transients, `force`/`release`, waits), `Params`, the metadata, `Failure` | `ForeignLibraries` is built once per session open and outlives continuations. A foreign device with `IRREVERSIBLE` reactions makes a session non-rewindable: `host-iii`'s continue and any rewind must refuse by name there. Gradients through a foreign device are refused by name unless its partials verify. `live-param-defaults` never targets a text param (it is structural) |
| `spec-closure` | GAPS L93 (`str` params), the refusal table's sweep | If `str` params run generally, DEV-10 only adds the `TEXT` flag mapping. The refusal row `ExternModule` may have been given this feature as owner |
| The transpile cache and loading | `piperine-transpile/src/{cache,load}.rs` | `Loaded::open(&CacheEntry)` becomes `Loaded::open(&LoadRequest, Contract)`; the cache builds the request. If the cache moved or was renamed, the same split applies at its new home |

---

## Error Handling Strategy

| Error scenario | Handling | User impact |
| -------------- | -------- | ----------- |
| No prebuilt for this host, no cargo | `E0179` before anything is written | Names the library, the host's target, the targets offered, and the two ways out |
| A prebuilt for the right triple needing CPU features the host lacks | Treated as no match; falls back to a build; else `E0179` naming the features | Same message plus the features |
| A republished binary | `E0177` | Names package, artifact, target, both hashes, `piperine update <package>` |
| CI meets an unpinned artifact | `E0178`, nothing written | Names what would be added |
| A file for another architecture | `E0372` from the header check, before `dlopen` | "`libavr.so` is `ELF aarch64`; this host loads `ELF x86_64`" |
| A library built against another contract | `E0372` naming both fingerprints | Rebuild against this host's `piperine-abi` |
| A declaration that drifted from its binary | `E0373` at the port's or param's span | Regenerate with `piperine plugin stub` |
| A panic inside a Rust device | Caught by the authoring surface: `FAULT` (ABI §8.1.1, §13) | The analysis fails with the instance path and the text |
| A segfault inside a device | Not handled: the process dies (U5: in-process in v1) | Documented in the Book chapter; out-of-process is the later answer |
| A partial download or a second process writing the cache | Temporary file, hash, rename | Never observed |
| A failed `add` | The manifest and lockfile are written only after the resolve succeeds | Byte-identical files |

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| The host's triple is a five-row table and names Windows `x86_64-pc-windows-gnu`; a package may ship `x86_64-pc-windows-msvc` | `crates/piperine-transpile/src/toolchain.rs:82` | A Windows host built for `gnu` finds no match in a package that ships `msvc` only, and falls back to a build | Exact-triple matching is the rule (U6). `HostTarget::current` reads `target_env`, so an `msvc`-built host matches `msvc`. A compatibility table between environments is a later, explicit amendment; the `E0179` text lists the targets, so the cause is visible |
| The fingerprint changes on any edit of `piperine-abi`, comments included | `crates/piperine-transpile/src/abi_source.rs` | Every prebuilt plugin is refused after an unrelated ABI-crate commit | Accepted while unreleased (Q3). The refusal names the remedy. F7's release ends it. The ratchet test makes each change deliberate |
| A built artifact's pin does not name the compiler (AFK-8) | `TrustLedger`, the `built` origin | Two machines with different compilers load different bytes from the same pinned source, and the lockfile does not show it | Intended: the pin says which source is trusted, as `Cargo.lock` does. The rustc version and the target key the local cache, so a new compiler rebuilds and never reuses another compiler's output. A package that needs one compiler pins it with `rust-toolchain.toml` in its crate, or ships a prebuilt entry |
| An `.osdi` file the user recompiles is pinned by its bytes | U4 | Each recompile of a model under development is `E0177` until `piperine update` | The message names the command. If it proves too sharp in use, a `path`-package exemption like AFK-7 is one amendment away; not taken now because U4 names `.osdi` files explicitly |
| `Loaded::open` is tied to `CacheEntry` and is the transpiler's only `unsafe` file | `crates/piperine-transpile/src/load.rs:53` | Widening it touches the cache path that every run uses | The cache path keeps its behaviour through `Contract::CacheBuilt`; the existing load tests run unchanged before any foreign test is added |
| `Lockfile::parse` is strict: exactly four keys, `version` 1 | `crates/piperine-project/src/lockfile.rs:50` | An older `piperine` reading a v2 lockfile fails with `E0176` | Correct behaviour (fail loud). `[package] piperine` gives authors the way to say which host they need |
| The resolver keeps checkouts under the root package's `target/deps` | `crates/piperine-project/src/resolver.rs:66` | `piperine install` has no root package | `install` resolves under `$PIPERINE_HOME/deps`; the artifact cache is global (`<cache>/plugins/`), checkouts stay per project |
| `ParameterValue.bytes` "MUST have the size of that pin's layout" | ABI §2.5 | A text of any length breaks the rule as written | Amendment B5 scopes the rule: a `TEXT` pin's value is its bytes whole; validation refuses `TEXT` on anything but a `PARAMETER` |
| A private potential pin changes how unknowns are numbered | `piperine-analog-solver` assembly | Golden numbers could move | OSD-03 AC 4: with no such pin the order and the results are bit-identical; private nodes are allocated after every netlist node |
| `cargo build` of a plugin is slow and heavy | the test machines (7.5 GB, no swap) | Test time, memory | One reference package, built once per test process; never in parallel with another heavy build; `--no-run` lines added to the build README if a target becomes `test = false` |
| An in-process plugin can do anything the user can | U5 | A malicious package | Out of scope by decision: TOFU detects change, not intent. The native notice of `add` (ART-12) and `tree --licenses` make native code visible. The Book says it plainly |
| OSDI 0.4 details the adapter needs (callback set, node collapse, noise) are read from the OSDI header, which is not in the tree | - | A wrong assumption propagates into F6's tasks | F6's first task is a written reading of `osdi_0_4.h` against the adapter's map, with the hand-written fixtures as the executable form. Anything the header contradicts is raised before the adapter is coded. I could not verify the header's details from this repository |
| Test coverage of the paths this feature extends | `piperine-project` has no test of concurrent cache writes; `Session::open` has no seam test for `Modules` composition | Regressions hide | The tasks add both before the feature code that leans on them |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Where a foreign file is opened | A new leaf crate `piperine-native` | Two loaders need the same three steps (hash, header, `dlopen`): the transpiler's and the OSDI adapter's. One home for the `unsafe`, and `piperine-osdi` need not depend on the transpiler |
| The fingerprint's form | A checked-in constant with a ratchet test | No build script in a crate that is embedded as source into generated code; no macro (rule 7) |
| The fingerprint at 1.0 | The field stays, value 0 (AFK-4) | A released loader still refuses pre-release libraries |
| Manifest editing | `toml_edit` | PKG-01 AC 7 needs untouched bytes; the parser (`toml`) stays for reading |
| `[tools]` is a host table | Listed with `[run]` in §3.6.3, read in dependencies | The language does not define what a tool is; its errors are host errors (`P0010`) |
| OSDI by library name | `format = "osdi"` on a `[device-libraries]` entry | An `.osdi` file is per-target native code (U6); the per-target table already exists, so OSDI packages get many targets for free |
| The adapter's construction | Through `piperine-abi`'s typed authoring surface | The same validation and the same thunks as any Rust device; no second way to build a `Library` |
| No capability flags | The shape is the capability statement; one library flag only | Q3's table: a flag that repeats the shape can disagree with it |
| Checks against the binary | One `DeclarationRule` table read by the check and by the stub | The two cannot drift |
| Cross-target tests | Header-only fixture files and constructed `HostTarget`s | Proves the rule on one machine, with no cross toolchain |

**Project-level decision to record at F0** (one `MD` entry, the next free number): the three capabilities of a package; the `"device"` ABI string with `"cosim"` as its profile and `"osdi"` through the in-tree adapter; the declaration checked by the host and never at elaboration; TOFU through the lockfile with input pins (commit and `Cargo.lock` hash) for cargo builds; artifacts tagged per target and checked before `dlopen`; the ABI fingerprint until release 1.0; native functions out, owned by `native-functions`. It supersedes MD-60's "plugins go away for now" and conforms to MD-11, MD-24, MD-58, MD-59, MD-62, MD-63, MD-86 and MD-90.
