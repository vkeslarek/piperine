"""Shared configuration of the Python host tests.

Every test runs against the installed package. Compiled designs share one cache under
``/var/tmp`` named for the checkout (two worktrees never share one) so a run does not rebuild a design another test already built; the process
environment that selects a backend is cleared before each test.
"""

from __future__ import annotations

import hashlib
import os
from pathlib import Path

import pytest

REPOSITORY = Path(__file__).resolve().parents[3]
COMPILE_CACHE = Path("/var/tmp") / f"piperine-python-cache-{hashlib.sha1(str(REPOSITORY).encode()).hexdigest()[:8]}"


@pytest.fixture(autouse=True)
def isolated_environment(monkeypatch: pytest.MonkeyPatch) -> None:
    """Clear the runtime selection and share one compile cache."""
    for name in ("PIPERINE_BACKEND", "PIPERINE_RUSTC"):
        monkeypatch.delenv(name, raising=False)
    COMPILE_CACHE.mkdir(parents=True, exist_ok=True)
    monkeypatch.setenv("PIPERINE_CACHE_DIR", str(COMPILE_CACHE))


@pytest.fixture
def repository() -> Path:
    """The checkout the installed package was built from."""
    return REPOSITORY


def write_project(root: Path, name: str, runs: str, sources: dict[str, str]) -> Path:
    """Write a package named ``name`` under ``root`` with ``runs`` and its sources."""
    package = root / name
    (package / "src").mkdir(parents=True)
    (package / "Piperine.toml").write_text(f'[package]\nname = "{name}"\nversion = "0.1.0"\n\n{runs}')
    for path, text in sources.items():
        target = package / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
    return package
