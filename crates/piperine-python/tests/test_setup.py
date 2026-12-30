"""`piperine py init` end to end (PYH-17): the CLI builds a real environment for a project.

The Rust tests of the command use a recording interpreter; this is the one real run. It creates
a virtual environment with the interpreter running the tests, installs the wheel the suite runs
against and pytest into it, and runs the generated test with that environment's own pytest. The
CLI itself runs no test; this test does. The checkout's source is not built here: a release build
of the extension takes minutes.
"""

from __future__ import annotations

import importlib.metadata
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from urllib.parse import urlparse
from urllib.request import url2pathname

import pytest

SOURCE = Path(__file__).resolve().parents[1]
EXAMPLE = SOURCE.parents[1] / "examples" / "rc"


def _cli(*arguments: str, cwd: Path) -> subprocess.CompletedProcess[str]:
    """Run ``piperine <arguments>``: the binary named by ``PIPERINE_CLI``, else built by cargo."""
    named = os.environ.get("PIPERINE_CLI")
    command = [named] if named else ["cargo", "run", "--quiet", "-p", "piperine-cli", "--manifest-path", str(SOURCE.parents[1] / "Cargo.toml"), "--"]
    return subprocess.run([*command, *arguments], cwd=cwd, capture_output=True, text=True, timeout=3600)


def _built_wheel() -> Path:
    """The wheel under test: ``PIPERINE_WHEEL``, else the file pip installed ``piperine`` from."""
    named = os.environ.get("PIPERINE_WHEEL")
    if not named:
        record = importlib.metadata.distribution("piperine").read_text("direct_url.json")
        named = url2pathname(urlparse(json.loads(record)["url"]).path) if record else ""
    wheel = Path(named)
    assert wheel.suffix == ".whl" and wheel.is_file(), f"no built wheel ({named!r}): install piperine from a wheel, or name one in PIPERINE_WHEEL"
    return wheel


@pytest.fixture(scope="module")
def initialised(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """A copy of the RC example after ``piperine py init --run step``."""
    project = tmp_path_factory.mktemp("setup") / "rc"
    shutil.copytree(EXAMPLE, project)
    result = _cli("py", "init", str(project), "--python", sys.executable, "--source", str(_built_wheel()), "--run", "step", cwd=project)
    assert result.returncode == 0, result.stderr
    return project


def test_init_creates_the_environment_and_the_test(initialised: Path) -> None:
    """The venv exists with the package and pytest, and the starting test is written."""
    interpreter = initialised / ".venv" / ("Scripts" if os.name == "nt" else "bin") / "python"
    assert interpreter.is_file()
    probe = subprocess.run([str(interpreter), "-c", "import piperine, pytest"], capture_output=True, text=True)
    assert probe.returncode == 0, probe.stderr
    assert (initialised / "tests" / "test_piperine.py").is_file()


def test_the_generated_test_passes_in_that_environment(initialised: Path) -> None:
    """The user's next step: pytest in the new environment opens the project and runs ``step``."""
    interpreter = initialised / ".venv" / ("Scripts" if os.name == "nt" else "bin") / "python"
    result = subprocess.run([str(interpreter), "-m", "pytest", "-q", str(initialised / "tests")], cwd=initialised, capture_output=True, text=True, timeout=3600)
    assert result.returncode == 0, result.stdout + result.stderr
    assert "2 passed" in result.stdout


def test_init_leaves_the_manifest_unchanged(initialised: Path) -> None:
    """``Piperine.toml`` is byte-identical to the example's."""
    assert (initialised / "Piperine.toml").read_bytes() == (EXAMPLE / "Piperine.toml").read_bytes()
