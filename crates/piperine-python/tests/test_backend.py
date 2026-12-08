"""Backend selection and the real cause of a build failure.

``Backend`` names Rust's two backends and ``Session.built`` reports compiled, cached or
interpreted. A missing compiler or an unusable cache is ``BackendError`` with the Rust cause;
there is no fallback. Explicit ``interp`` runs its supported subset without a compiler.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project

SOURCE = """
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    let v1 = Vsource(a, gnd) { dc: 10.0 };
    let r1 = Resistor(a, b) { r: 1k };
    let r2 = Resistor(b, gnd) { r: 3k };
}
"""

RUN = """
[run.main]
analysis = "op"
top = "Top"
print = ["b"]
"""


def signal_value(table: piperine.Table, signal: str) -> object:
    """The value row named ``signal`` of an operating point table."""
    return dict(zip(table["signal"].tolist(), table["value"].tolist()))[signal]


def test_backend_names_parse_and_session_type(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    assert piperine.Backend.ALL == ("interp", "rust")
    assert piperine.Backend.INTERPRETER == "interp"
    assert piperine.Backend.RUST == "rust"
    assert piperine.Backend.parse("interp") == piperine.Backend.INTERPRETER
    assert piperine.Backend.parse("rust").name == "rust"
    with pytest.raises(piperine.RequestError) as raised:
        piperine.Backend.parse("other")
    assert raised.value.code == "P0010"
    assert "other" in raised.value.message

    package = write_project(tmp_path, "names", RUN, {"src/lib.msl": SOURCE})
    project = piperine.Project.open(package)
    assert isinstance(project.session("main", backend="interp").backend, piperine.Backend)
    monkeypatch.setenv("PIPERINE_BACKEND", "interp")
    assert project.session("main").backend == piperine.Backend.INTERPRETER
    assert project.session("main", backend=piperine.Backend.RUST).backend == piperine.Backend.RUST


def test_an_invalid_compiler_is_backend_error_with_its_cause_and_no_fallback(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    package = write_project(tmp_path, "compiler", RUN, {"src/lib.msl": SOURCE})
    missing = str(tmp_path / "missing-rustc")
    monkeypatch.setenv("PIPERINE_RUSTC", missing)
    monkeypatch.setenv("PIPERINE_CACHE_DIR", str(tmp_path / "cache"))
    with pytest.raises(piperine.BackendError) as raised:
        piperine.Project.open(package).session("main")
    assert raised.value.stage == "backend"
    assert raised.value.code is None
    assert missing in raised.value.message
    assert "rustc" in raised.value.message

    session = piperine.Project.open(package).session("main", backend="interp")
    assert session.backend == piperine.Backend.INTERPRETER
    table = session.run()
    assert signal_value(table, "Top.b") == pytest.approx(7.5, abs=1e-9)
    assert session.built == piperine.Built("interpreted", None)


def test_an_unusable_cache_is_backend_error_naming_it(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    package = write_project(tmp_path, "cache", RUN, {"src/lib.msl": SOURCE})
    blocker = tmp_path / "cache-file"
    blocker.write_text("not a directory")
    cache = blocker / "cache"
    monkeypatch.setenv("PIPERINE_CACHE_DIR", str(cache))
    with pytest.raises(piperine.BackendError) as raised:
        piperine.Project.open(package).session("main")
    assert raised.value.stage == "backend"
    assert raised.value.code is None
    assert "cache" in raised.value.message
    assert str(cache) in raised.value.message


def test_built_reports_the_compiled_source(repository: Path) -> None:
    session = piperine.Project.open(repository / "examples" / "rc").session("op")
    built = session.built
    assert isinstance(built, piperine.Built)
    assert built.kind in ("compiled", "cached")
    assert built.source is not None and built.source.exists()
    session.close()
    assert session.built == built, "the build provenance stays after close"
