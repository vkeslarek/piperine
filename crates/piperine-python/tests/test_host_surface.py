"""The host-surface parity gate: every current Rust host item is mapped or an exact exception.

The checked-in ``host_surface.tsv`` is the review sheet. The gate enumerates the public types and
methods of the re-exported ``piperine-api`` host surface, resolves every bound Python member on
the installed package, inspects the installed ``_piperine`` classes too, and rejects a missing,
changed, stale or wildcard row. ``api_cases.tsv`` in the API test matrix uses the same
``rust_item`` and ``python_member`` keys.
"""

from __future__ import annotations

import dataclasses
import inspect
import re
import sys
from pathlib import Path

import pytest

import piperine
import piperine._piperine as native


REPOSITORY = Path(__file__).resolve().parents[3]
API_SOURCE = REPOSITORY / "crates" / "piperine-api" / "src"
TABLE = Path(__file__).with_name("host_surface.tsv")

FACADE_CLASSES = (
    "Project",
    "Checked",
    "Session",
    "Table",
    "Record",
    "Verdict",
    "Metadata",
    "ParamInfo",
    "PortInfo",
    "StreamInfo",
    "AliasInfo",
    "ItemInfo",
    "SiteInfo",
    "NodeSource",
    "NoiseReport",
    "Outcome",
    "FastReport",
    "Fourier",
    "FourierTable",
    "Gradient",
    "Gradients",
    "NoGradient",
    "Harmonic",
    "OperatingPointVariableInfo",
    "InstanceInfo",
    "NodeInfo",
    "CarrierInfo",
    "BranchInfo",
    "DriveInfo",
    "DocumentationInfo",
    "Built",
    "Failure",
    "PackageError",
    "DiagnosticsError",
    "RequestError",
    "NoRunError",
    "HostError",
    "BackendError",
    "SolverError",
    "IoError",
    "CancelledError",
    "StructureError",
    "InfeasibleError",
    "CompiledDesign",
    "CancelToken",
    "TransientStatistics",
    "Axis",
    "PointResult",
    "Draw",
    "SweptReport",
    "MonteCarloReport",
    "OptimizeReport",
    "Wait",
    "Instant",
    "Stop",
    "SessionState",
    "Progress",
)

NATIVE_CLASSES = {
    "_Project": "Project",
    "_Checked": "Checked",
    "_Session": "Session",
    "_Record": "Record",
    "_Table": "Table",
    "_Verdict": "Verdict",
    "_Metadata": "Metadata",
    "_ParamInfo": "ParamInfo",
    "_PortInfo": "PortInfo",
    "_StreamInfo": "StreamInfo",
    "_AliasInfo": "AliasInfo",
    "_ItemInfo": "ItemInfo",
    "_SiteInfo": "SiteInfo",
    "_NodeSource": "NodeSource",
    "_NoiseReport": "NoiseReport",
    "_Fourier": "Fourier",
    "_CompiledDesign": "CompiledDesign",
    "_CancelToken": "CancelToken",
    "_PointResult": "PointResult",
    "_Draw": "Draw",
    "_MonteCarloReport": "MonteCarloReport",
    "_OptimizeReport": "OptimizeReport",
}

FACADE_TO_NATIVE = {facade: native_name for native_name, facade in NATIVE_CLASSES.items()}

# The bound members that Python implements alone, with no member of the same name on the native
# class: dataclass fields, constants, and members built from other natives. Reviewed one by one; a
# bound member that is not here must be backed by a native member of the same name, so a removed
# native binding fails the gate even when the facade still resolves.
FACADE_ONLY = {
    ("NodeSource", "__init__"),  # `NodeSource::dc`: the Python constructor builds the native source at the call
    ("NodeSource", "with_ac"),  # builders that return a new Python source
    ("NodeSource", "with_corners"),
    ("Table", "plot"),  # Matplotlib presentation over `column` (MD-89)
    ("Table", "to_pandas"),  # pandas presentation over `column` (MD-89)
    ("Table", "to_polars"),  # Polars presentation over `column` (MD-89)
    ("Table", "to_csv"),  # CSV presentation over the expanded native cells (MD-89)
    ("Table", "__getitem__"),  # a column by name, over `columns` and `column`
    ("Table", "__len__"),  # `row_count`
    ("Record", "field"),  # a field by name over the native record's fields
    ("Session", "__enter__"),  # the context manager closes through `_Session.close`
    ("Session", "__exit__"),
    ("CancelToken", "__init__"),  # `CancelToken::new`: the constructor builds the native token
    ("Session", "__init__"),  # `Session::open`: the constructor opens through `_Project.session`
    ("Table", "records"),  # the records of an `analyze_here`, which `_Session.analyze_here` returns beside its table
}

INSTANCE_ATTRIBUTES = {
    "Failure": {"message", "report", "stage", "code", "diagnostics"},
}

NATIVE_ONLY = {
    ("_Table", "kind"),
    ("_Table", "cell"),
    ("_Table", "expanded"),
}

MANUAL_RUST_ITEMS = {
    "NoiseProbe",
    "NoiseProbe::resolve",
    "NoiseProbe::unit",
    "NoiseOutput",
    "NoiseReport",
    "NoiseReport::of",
}


# A tuple of added parameters is the whole Python parameter list, in order.
# Reviewed signature adaptations (PYH-16.2): the Rust parameters Python does not take, and the Python
# parameters Rust does not have, per Rust item. Anything else must match the Rust parameter names in order.
SIGNATURE_ADAPTATIONS = {
    "Verdict::judge": ({"records"}, set(), "the session judges its own delivered records"),
    "NodeSource::dc": (set(), {"ac", "corners"}, "the constructor takes the optional AC stimulus and corners the Rust builders add"),
    "NodeSource::with_corners": ({"f64"}, set(), "the Rust parameter list is `&[(f64, f64)]`; Python takes the corners"),
    "Project::at": ({"dir"}, {"path"}, "Python opens a package directory or a lone `.msl` file by `path`"),
    "Project::request": ({"name"}, ("run", "overrides"), "Python names the run `run` and takes the overrides as keywords"),
    "Session::open": ({"project", "spec", "settings"}, ("path", "run", "overrides"), "the constructor opens through the project, the selected run and the environment's settings"),
    "CompiledDesign::build": ({"project", "spec", "settings"}, ("run", "overrides"), "the project builds the design of the selected run with the environment's settings"),
    "CompiledDesign::session": ({"spec"}, {"overrides"}, "the request is the one of the build with the keywords over it"),
    "Fourier::of": ({"request"}, ("table", "signal", "fundamental", "harmonics"), "Python gives the two numbers of the `FourierRequest` as arguments, `harmonics` with the Rust default"),
    "Table::expanded": ({"with_text"}, {"path"}, "`Table.to_csv(path)` writes the expanded cells with Python's CSV layout (MD-89)"),
    "Plot::of": ({"table", "analysis"}, set(), "`Table.plot()` plots its own table with Matplotlib (MD-89)"),
    "Session::run": ({"sink"}, ("sink",), "the sink is optional"),
    "Session::analyze_here": ({"analysis", "print", "sink"}, ("analysis", "print", "sink", "keys"), "the analysis is its name and its run keys as keywords; `print` and the sink are optional"),
    "Sweep::run": ({"design", "spec", "options", "sink"}, ("run", "axes", "jobs", "on_point", "overrides"), "the design, the request and the options come of the project, the run and the keywords; the batch's own fields are arguments, `jobs` and `on_point` the options and the sink"),
    "MonteCarlo::run": (
        {"design", "spec", "options", "sink"},
        ("run", "draws", "seed", "vary", "constraints", "axes", "jobs", "on_point", "overrides"),
        "the design, the request and the options come of the project, the run and the keywords; the batch's own fields are arguments, `jobs` and `on_point` the options and the sink",
    ),
    "Optimize::run": (
        {"design", "spec", "options", "sink"},
        ("run", "vary", "objectives", "constraints", "combine", "method", "objective", "max_iterations", "jobs", "on_point", "overrides"),
        "the design, the request and the options come of the project, the run and the keywords; the batch's own fields are arguments, `jobs` and `on_point` the options and the sink",
    ),
    "Optimize::run_yield": (
        {"monte_carlo", "design", "spec", "options", "sink"},
        ("run", "vary", "objectives", "constraints", "combine", "method", "objective", "max_iterations", "jobs", "on_point", "overrides"),
        "`objective=\"yield\"` asks it: the draws are the `mc` key, the rest comes as for `Optimize::run`",
    ),
}


# Reviewed shape adaptations (PYH-16.2, audit M1): the public fields and enum variants of a bound Rust
# type that Python does not carry under the same name, each with the Python member that carries it and why.
SHAPE_ADAPTATIONS: dict[str, tuple[str, str]] = {
    **{
        f"Failure::{variant}": (f"{variant}Error", "each failure variant is one typed exception class")
        for variant in ("Package", "Diagnostics", "Request", "NoRun", "Host", "Backend", "Solver", "Io", "Cancelled", "Structure", "Infeasible")
    },
    "Failure::MarginNotFinite": ("InfeasibleError", "a candidate whose margin is not finite is infeasible, and the message names the target"),
    "Failure::Circuit": ("SolverError", "the faults of a circuit raise `SolverError` with `E0503`, each in its message"),
    "Checked.faults": ("Checked.warnings", "each fault is a warning line, `warning: E0503: ...`"),
    **{
        f"SessionBuilt::{variant}": ("Built.kind", "the build outcome is the `kind` name; `Built.source` carries the source")
        for variant in ("Compiled", "Cached")
    },
    **{
        f"SessionState::{variant}": ("SessionState.kind", "the variant is the `kind` name")
        for variant in ("Ready", "Suspended", "Finished", "Failed")
    },
    "At::Time": ("Session.force", "a time is a number of seconds where an action takes `at`"),
    "DrawOutcome.result": ("Draw.failure", "a draw that ran has `targets`, `requires` and `fatal`; one that did not has its `failure`"),
    **{
        f"NoGradient::{variant}": ("NoGradient.code", "the variant is its code; its fields are `cross` and `time`, `event` and `what`")
        for variant in ("Grazing", "EventAppears", "EventUndecided", "NotCarried", "Rounded", "NoDerivative")
    },
    "RunOutcome.timing": ("Session.run", "the timing of a run's phases is the Rust bench's measurement; a Python host times its own `run`"),
    "RunOutcome.fusion": ("Session.outcome", "the fusion report is the Rust host's diagnostic; a Python member waits for question D2's run key"),
    "FourierTable.beside_component": ("Session.run", "`Session.run` gives the table's warning, which names the component, to `warnings`"),
    "MonteCarloReport.not_varied": ("Project.monte_carlo", "the call gives the batch's warning, which names them, to `warnings`"),
    "OptimizeReport.not_varied": ("Project.optimize", "the call gives the batch's warning, which names them, to `warnings`"),
    "Table.rows": ("Table.row_count", "the rows are read through `row_count` and the typed columns"),
    "Gradients.signal_params": ("Gradients.signal_columns", "each name `d(<signal>)/d(<param>)` carries its param; the field serves `Gradients::lost`"),
}


# Reviewed default adaptations: a Rust `Option<..>` parameter that Python requires, and a Python
# parameter with a default whose Rust parameter is not an `Option`, per Rust item.
DEFAULT_ADAPTATIONS: dict[str, tuple[set[str], set[str], str]] = {
    "Session::set": (set(), {"at"}, "`at` defaults to `START`"),
    "Session::drive": (set(), {"at"}, "`at` defaults to `START`"),
    "Session::force": (set(), {"at"}, "`at` defaults to `NOW`"),
    "Session::release": (set(), {"at"}, "`at` defaults to `NOW`"),
    "Session::run_until": (set(), {"waits", "sink"}, "waits and sink are optional: no wait, no sink"),
}


class RustHostInventory:
    """The public host items readable from ``piperine-api``'s source and re-exports."""

    def __init__(self, keys: set[str]) -> None:
        self.keys = keys

    @classmethod
    def read(cls) -> RustHostInventory:
        """The current public types and their public methods and constants."""
        lib = (API_SOURCE / "lib.rs").read_text()
        types = RustHostInventory._reexported(lib)
        keys = set(types) | set(MANUAL_RUST_ITEMS)
        for path in sorted(API_SOURCE.rglob("*.rs")):
            text = path.read_text()
            for header in re.finditer(r"^impl\b[^\n{]*\{", text, re.MULTILINE):
                name = RustHostInventory._self_type(header.group(0))
                if name is None or name not in types:
                    continue
                body = RustHostInventory._block(text, header.end() - 1)
                for member in re.finditer(r"^\s*pub\s+(?:const|fn)\s+([A-Za-z_][A-Za-z0-9_]*)", body, re.MULTILINE):
                    keys.add(f"{name}::{member.group(1)}")
        return RustHostInventory(keys)

    @staticmethod
    def signatures() -> dict[str, list[str]]:
        """The parameter names, `self` left out, of every `pub fn` of the host types' `impl` blocks, by `Type::name`."""
        types = RustHostInventory._reexported((API_SOURCE / "lib.rs").read_text())
        found: dict[str, list[str]] = {}
        for path in sorted(API_SOURCE.rglob("*.rs")):
            text = path.read_text()
            for header in re.finditer(r"^impl\b[^\n{]*\{", text, re.MULTILINE):
                owner = RustHostInventory._self_type(header.group(0))
                if owner is None or owner not in types:
                    continue
                body = RustHostInventory._block(text, header.end() - 1)
                for member in re.finditer(r"^\s*pub\s+fn\s+([A-Za-z_0-9]+)\s*(?:<[^>]*>)?\s*\(([^)]*)\)", body, re.MULTILINE | re.DOTALL):
                    parts = [part.strip() for part in re.split(r",(?![^<(\[]*[>)\]])", member.group(2)) if part.strip()]
                    found[f"{owner}::{member.group(1)}"] = [part.split(":")[0].strip() for part in parts if not re.match(r"&?\s*(mut\s+)?self\b", part)]
        return found

    @staticmethod
    def optional_parameters() -> dict[str, set[str]]:
        """The parameters typed `Option<..>` of every `pub fn` of the host types' `impl` blocks, by `Type::name`."""
        types = RustHostInventory._reexported((API_SOURCE / "lib.rs").read_text())
        found: dict[str, set[str]] = {}
        for path in sorted(API_SOURCE.rglob("*.rs")):
            text = path.read_text()
            for header in re.finditer(r"^impl\b[^\n{]*\{", text, re.MULTILINE):
                owner = RustHostInventory._self_type(header.group(0))
                if owner is None or owner not in types:
                    continue
                body = RustHostInventory._block(text, header.end() - 1)
                for member in re.finditer(r"^\s*pub\s+fn\s+([A-Za-z_0-9]+)\s*(?:<[^>]*>)?\s*\(([^)]*)\)", body, re.MULTILINE | re.DOTALL):
                    parts = [part.strip() for part in re.split(r",(?![^<(\[]*[>)\]])", member.group(2)) if part.strip()]
                    found[f"{owner}::{member.group(1)}"] = {part.split(":")[0].strip() for part in parts if re.search(r":\s*Option<", part)}
        return found

    @staticmethod
    def shapes() -> set[str]:
        """The public fields (`Type.field`) and enum variants (`Type::Variant`) of the re-exported host types."""
        types = RustHostInventory._reexported((API_SOURCE / "lib.rs").read_text())
        found: set[str] = set()
        for path in sorted(API_SOURCE.rglob("*.rs")):
            text = path.read_text()
            for header in re.finditer(r"^pub (struct|enum) (\w+)[^{;]*\{", text, re.MULTILINE):
                name = header.group(2)
                if name not in types:
                    continue
                body = RustHostInventory._block(text, header.end() - 1)
                if header.group(1) == "struct":
                    found |= {f"{name}.{field}" for field in re.findall(r"^\s*pub\s+(\w+)\s*:", body, re.MULTILINE)}
                else:
                    found |= {f"{name}::{variant}" for variant in RustHostInventory._variants(body)}
        return found

    @staticmethod
    def _variants(body: str) -> list[str]:
        depth = 0
        variants = []
        for line in body.splitlines():
            found = re.match(r"\s*([A-Z]\w*)", line)
            if depth == 0 and found:
                variants.append(found.group(1))
            depth += sum(line.count(opening) for opening in "{(") - sum(line.count(closing) for closing in "})")
        return variants

    @staticmethod
    def _reexported(lib: str) -> set[str]:
        names = set()
        for statement in re.finditer(r"pub use\s+([^;]+);", lib):
            body = statement.group(1)
            if "{" in body:
                inside = body[body.index("{") + 1 : body.rindex("}")]
                for part in inside.split(","):
                    name = part.strip().split(" as ")[-1].strip()
                    if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name):
                        names.add(name)
            else:
                name = body.strip().split("::")[-1]
                if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name):
                    names.add(name)
        return names

    @staticmethod
    def _self_type(header: str) -> str | None:
        found = re.search(r"impl\s*(?:<[^>]*>\s*)?(?:[^{}]*?\bfor\s+)?([A-Z][A-Za-z0-9_]*)", header)
        return found.group(1) if found else None

    @staticmethod
    def _block(text: str, opening: int) -> str:
        depth = 0
        for index in range(opening, len(text)):
            if text[index] == "{":
                depth += 1
            elif text[index] == "}":
                depth -= 1
                if depth == 0:
                    return text[opening + 1 : index]
        return text[opening + 1 :]


@dataclasses.dataclass(frozen=True)
class MappingRow:
    """One reviewed line of the mapping table."""

    rust_item: str
    python_member: str
    kind: str
    reason: str


class HostSurface:
    """One gate evaluation over a table, the Rust inventory and the installed module."""

    def __init__(self, rows: list[MappingRow], rust_keys: set[str], facade: dict[str, set[str]], installed: dict[str, set[str]]) -> None:
        self.rows = rows
        self.rust_keys = rust_keys
        self.facade = facade
        self.installed = installed

    @classmethod
    def read_table(cls, path: Path = TABLE) -> list[MappingRow]:
        """Read the checked-in mapping rows; comments and blank lines are skipped."""
        rows = []
        for line in path.read_text().splitlines():
            if not line.strip() or line.startswith("#"):
                continue
            parts = line.split("\t")
            assert len(parts) == 4, f"a mapping row has four fields: {line!r}"
            rows.append(MappingRow(*parts))
        return rows

    @classmethod
    def installed(
        cls,
        extra_rust: set[str] | None = None,
        dropped: set[str] | None = None,
        added: list[MappingRow] | None = None,
        native_dropped: set[tuple[str, str]] | None = None,
    ) -> HostSurface:
        """The gate over the installed package, optionally over an injected surface."""
        rust = RustHostInventory.read().keys | (extra_rust or set())
        rows = cls.read_table()
        if dropped:
            rows = [row for row in rows if row.rust_item not in dropped]
        if added:
            rows = rows + added
        installed = cls._native_inventory()
        for owner, member in native_dropped or set():
            installed[owner] = installed.get(owner, set()) - {member}
        return cls(rows, rust, cls._facade_inventory(), installed)

    @staticmethod
    def _facade_inventory() -> dict[str, set[str]]:
        inventory = {}
        for name in FACADE_CLASSES:
            owner = getattr(piperine, name)
            members = {member for member in vars(owner) if not member.startswith("_")}
            if dataclasses.is_dataclass(owner):
                members |= {field.name for field in dataclasses.fields(owner)}
            inventory[name] = members
        return inventory

    @staticmethod
    def _native_inventory() -> dict[str, set[str]]:
        inventory = {}
        for name, owner in inspect.getmembers(native, inspect.isclass):
            if not name.startswith("_") or name.startswith("__"):
                continue
            inventory[name] = {member for member, _ in inspect.getmembers(owner) if not member.startswith("_")}
        return inventory

    def problems(self) -> list[str]:
        """Every missing, changed, stale, wildcard or unlisted item, in a stable order."""
        problems = []
        pairs = set()
        mapped_rust = {row.rust_item for row in self.rows}
        python_members = {(row.python_member.split(".")[0], row.python_member) for row in self.rows}
        for row in self.rows:
            if "*" in row.rust_item or "*" in row.python_member:
                problems.append(f"wildcard mapping row: {row.rust_item} -> {row.python_member}")
            if row.kind not in ("bound", "exception"):
                problems.append(f"unknown mapping kind `{row.kind}` for {row.rust_item}")
            if row.kind == "exception" and not row.reason.strip():
                problems.append(f"exception {row.rust_item} has no reason")
            pair = (row.rust_item, row.python_member)
            if pair in pairs:
                problems.append(f"duplicate mapping row: {row.rust_item} -> {row.python_member}")
            pairs.add(pair)
        for item in sorted(self.rust_keys - mapped_rust):
            problems.append(f"no mapping or exception for Rust item `{item}`")
        for item in sorted(mapped_rust - self.rust_keys):
            problems.append(f"stale mapping row for Rust item `{item}`")
        for row in self.rows:
            if row.kind != "bound":
                continue
            if not self._resolves(row.python_member):
                problems.append(f"bound Python member `{row.python_member}` for `{row.rust_item}` does not exist")
        for row in self.rows:
            if row.kind != "bound" or "." not in row.python_member:
                continue
            owner, member = row.python_member.split(".", 1)
            backing = FACADE_TO_NATIVE.get(owner)
            if backing is not None and (owner, member) not in FACADE_ONLY and member not in self.installed.get(backing, set()):
                problems.append(f"bound Python member `{row.python_member}` for `{row.rust_item}` has no native member `{backing}.{member}`")
        problems.extend(self._signature_problems())
        problems.extend(self._default_problems())
        problems.extend(self._shape_problems())
        for owner, members in sorted(self.facade.items()):
            for member in sorted(members):
                if (owner, f"{owner}.{member}") not in python_members:
                    problems.append(f"public Python member `{owner}.{member}` has no mapping row")
        for native_name, members in sorted(self.installed.items()):
            facade_name = NATIVE_CLASSES.get(native_name)
            for member in sorted(members):
                if (native_name, member) in NATIVE_ONLY:
                    continue
                if facade_name is None:
                    problems.append(f"installed native class `{native_name}` has no reviewed facade")
                    break
                if (facade_name, f"{facade_name}.{member}") not in python_members:
                    problems.append(f"installed native member `{native_name}.{member}` has no mapping row")
        return problems

    def _signature_problems(self) -> list[str]:
        """A bound function whose Python parameters are not the Rust parameters, up to a reviewed adaptation."""
        problems = []
        rust = RustHostInventory.signatures()
        for row in self.rows:
            if row.kind != "bound" or row.rust_item not in rust or "." not in row.python_member:
                continue
            owner, member = row.python_member.split(".", 1)
            target = getattr(getattr(piperine, owner, None), member, None)
            target = target.fget if isinstance(target, property) else target
            if not callable(target):
                continue
            try:
                python = [name for name in inspect.signature(target).parameters if name not in ("self", "cls")]
            except (TypeError, ValueError):
                continue
            dropped, added, _ = SIGNATURE_ADAPTATIONS.get(row.rust_item, (set(), set(), ""))
            wanted = list(added) if isinstance(added, tuple) else [name for name in rust[row.rust_item] if name not in dropped] + sorted(added)
            if python != wanted:
                problems.append(f"`{row.python_member}` takes {python} where Rust `{row.rust_item}` takes {rust[row.rust_item]} (adaptations: {SIGNATURE_ADAPTATIONS.get(row.rust_item)})")
        return problems

    def _default_problems(self) -> list[str]:
        """A bound function whose Python defaults are not the Rust `Option` parameters, up to a reviewed adaptation."""
        problems = []
        optional = RustHostInventory.optional_parameters()
        for row in self.rows:
            if row.kind != "bound" or row.rust_item not in optional or "." not in row.python_member:
                continue
            owner, member = row.python_member.split(".", 1)
            target = getattr(getattr(piperine, owner, None), member, None)
            target = target.fget if isinstance(target, property) else target
            if not callable(target):
                continue
            try:
                parameters = inspect.signature(target).parameters
            except (TypeError, ValueError):
                continue
            defaulted = {name for name, parameter in parameters.items() if parameter.default is not inspect.Parameter.empty}
            unequal = sorted(name for name in defaulted & optional[row.rust_item] if parameters[name].default is not None)
            if unequal and row.rust_item not in SIGNATURE_ADAPTATIONS:
                problems.append(f"`{row.python_member}` defaults {unequal} to a value where Rust `{row.rust_item}` takes `None` (an `Option`)")
            required_option, extra_default, _ = DEFAULT_ADAPTATIONS.get(row.rust_item, (set(), set(), ""))
            wanted = (optional[row.rust_item] - required_option) | extra_default
            if defaulted != wanted and row.rust_item not in SIGNATURE_ADAPTATIONS:
                problems.append(f"`{row.python_member}` defaults {sorted(defaulted)} where Rust `{row.rust_item}` has Option parameters {sorted(optional[row.rust_item])}")
        return problems

    def _shape_problems(self) -> list[str]:
        """A public field or enum variant of a bound Rust type that no Python member of that type carries."""
        bound_types = {row.rust_item for row in self.rows if row.kind == "bound" and row.python_member.count(".") == 0}
        problems = []
        for shape in sorted(RustHostInventory.shapes()):
            owner = shape.replace("::", ".").split(".")[0]
            if owner not in bound_types:
                continue
            if shape in SHAPE_ADAPTATIONS:
                carrier = SHAPE_ADAPTATIONS[shape][0]
                if not self._resolves(carrier):
                    problems.append(f"Rust `{shape}` is carried by `{carrier}`, which does not exist")
                continue
            name = shape.replace("::", ".").split(".")[1].lower()
            members = {row.python_member.split(".")[-1].lower() for row in self.rows if row.kind == "bound" and row.rust_item == owner}
            if name not in members:
                problems.append(f"Rust `{shape}` has no Python member of `{owner}` (adaptations: {SHAPE_ADAPTATIONS.get(shape)})")
        return problems

    @staticmethod
    def _resolves(member: str) -> bool:
        parts = member.split(".")
        owner: object = piperine
        for part in parts:
            if isinstance(owner, type) and dataclasses.is_dataclass(owner) and part in {field.name for field in dataclasses.fields(owner)}:
                return True
            if isinstance(owner, type) and part in INSTANCE_ATTRIBUTES.get(owner.__name__, set()):
                return True
            try:
                owner = getattr(owner, part)
            except AttributeError:
                return False
        return True


def test_the_checked_in_table_covers_the_installed_host_surface() -> None:
    assert HostSurface.installed().problems() == []


def test_a_missing_binding_and_an_unbound_rust_member_each_fail() -> None:
    missing = HostSurface.installed(dropped={"Session::run","Session"})
    assert any("no mapping or exception for Rust item `Session::run`" in problem for problem in missing.problems())
    unbound = HostSurface.installed(extra_rust={"Session::future_operation"})
    assert any("Session::future_operation" in problem for problem in unbound.problems())
    assert any("public Python member `Session.run` has no mapping row" in problem for problem in missing.problems())


def test_a_stale_row_a_wildcard_and_a_changed_member_each_fail() -> None:
    stale = HostSurface.installed(added=[MappingRow("Session::removed_operation", "Session.removed", "exception", "no longer exists")])
    assert any("stale mapping row for Rust item `Session::removed_operation`" in problem for problem in stale.problems())
    wildcard = HostSurface.installed(added=[MappingRow("Session::future", "*", "exception", "wildcard")])
    assert any("wildcard" in problem for problem in wildcard.problems())
    changed = HostSurface.installed(added=[MappingRow("Session", "Session.nope", "bound", "changed")])
    assert any("Session.nope" in problem for problem in changed.problems())


def test_a_changed_signature_fails_the_gate(monkeypatch: pytest.MonkeyPatch) -> None:
    """A Rust function that gains a parameter fails until Python follows or the adaptation is reviewed."""
    real = RustHostInventory.signatures()
    real["Session::drive"] = [*real["Session::drive"], "mode"]
    monkeypatch.setattr(RustHostInventory, "signatures", staticmethod(lambda: real))
    problems = HostSurface.installed().problems()
    assert any("`Session.drive` takes" in problem and "'mode'" in problem for problem in problems), problems


def test_a_changed_default_or_shape_fails_the_gate(monkeypatch: pytest.MonkeyPatch) -> None:
    """A new Rust `Option` parameter, field or variant fails until Python follows or the adaptation is reviewed."""
    optional = RustHostInventory.optional_parameters()
    optional["Session::drive"] = optional["Session::drive"] | {"at"}
    monkeypatch.setattr(RustHostInventory, "optional_parameters", staticmethod(lambda: optional))
    shapes = RustHostInventory.shapes() | {"Metadata.warnings", "Failure::Future"}
    monkeypatch.setattr(RustHostInventory, "shapes", staticmethod(lambda: shapes))
    problems = HostSurface.installed().problems()
    assert any("`Session.drive` defaults" in problem for problem in problems), problems
    assert any("Metadata.warnings" in problem for problem in problems), problems
    assert any("Failure::Future" in problem for problem in problems), problems


def test_a_reordered_parameter_list_fails_the_gate(monkeypatch: pytest.MonkeyPatch) -> None:
    """The parameters are compared in order: a permutation of the Rust names is a change."""
    real = RustHostInventory.signatures()
    real["Session::drive"] = list(reversed(real["Session::drive"]))
    monkeypatch.setattr(RustHostInventory, "signatures", staticmethod(lambda: real))
    problems = HostSurface.installed().problems()
    assert any("`Session.drive` takes" in problem for problem in problems), problems


def test_a_default_that_is_not_none_fails_the_gate_unless_reviewed(monkeypatch: pytest.MonkeyPatch) -> None:
    """A Rust `Option` is `None` in Python: another default value is a change, up to a reviewed adaptation."""
    optional = RustHostInventory.optional_parameters()
    optional["NodeSource::dc"] = optional["NodeSource::dc"] | {"corners"}
    monkeypatch.setattr(RustHostInventory, "optional_parameters", staticmethod(lambda: optional))
    assert HostSurface.installed().problems() == [], "reviewed: the constructor's corners default to ()"
    reviewed = {key: value for key, value in SIGNATURE_ADAPTATIONS.items() if key != "NodeSource::dc"}
    monkeypatch.setattr(sys.modules[__name__], "SIGNATURE_ADAPTATIONS", reviewed)
    problems = HostSurface.installed().problems()
    assert any("`NodeSource.__init__`" in problem and "corners" in problem for problem in problems), problems


def test_every_signature_adaptation_names_a_bound_row() -> None:
    """An adaptation is reviewed against a row that exists; a stale one fails."""
    bound = {row.rust_item for row in HostSurface.read_table() if row.kind == "bound"}
    assert set(SIGNATURE_ADAPTATIONS) <= bound
    assert all(reason for _, _, reason in SIGNATURE_ADAPTATIONS.values())


def test_a_removed_native_binding_fails_the_gate() -> None:
    """Dropping ``_Session.run`` from the installed inventory fails, though the facade still resolves ``Session.run``."""
    surface = HostSurface.installed(native_dropped={("_Session", "run")})
    assert any("`Session.run`" in problem and "no native member `_Session.run`" in problem for problem in surface.problems()), surface.problems()
    assert HostSurface._resolves("Session.run"), "the facade alone would have passed"


def test_the_gate_inspects_the_installed_module_not_only_the_stub() -> None:
    assert native.__file__.endswith((".so", ".pyd"))
    assert not str(Path(piperine.__file__).resolve()).startswith(str(REPOSITORY / "crates")), "the facade must come from the installed package"
    assert hasattr(native, "_Session")
    assert hasattr(native._Session, "run")
