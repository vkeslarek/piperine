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
    "NodeSource",
    "NoiseReport",
    "Backend",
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
    "TransientStatistics",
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
    "_NodeSource": "NodeSource",
    "_NoiseReport": "NoiseReport",
    "_Backend": "Backend",
}

FACADE_TO_NATIVE = {facade: native_name for native_name, facade in NATIVE_CLASSES.items()}

# The bound members that Python implements alone, with no member of the same name on the native
# class: dataclass fields, constants, and members built from other natives. Reviewed one by one; a
# bound member that is not here must be backed by a native member of the same name, so a removed
# native binding fails the gate even when the facade still resolves.
FACADE_ONLY = {
    ("Backend", "INTERPRETER"),  # the Rust variants as their names; `Backend.ALL` reads `_Backend.names`
    ("Backend", "RUST"),
    ("Backend", "ALL"),
    ("Backend", "name"),  # a property of the `str` subclass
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
    ("Session", "__init__"),  # `Session::open`: the constructor opens through `_Project.session`
}

INSTANCE_ATTRIBUTES = {
    "Failure": {"message", "report", "stage", "code", "diagnostics"},
}

NATIVE_ONLY = {
    ("_Table", "kind"),
    ("_Table", "cell"),
    ("_Table", "expanded"),
    ("_Backend", "names"),
}

MANUAL_RUST_ITEMS = {
    "NoiseProbe",
    "NoiseProbe::resolve",
    "NoiseProbe::unit",
    "NoiseOutput",
    "NoiseReport",
    "NoiseReport::of",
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
