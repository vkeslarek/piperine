"""The real cause of a build failure.

``Session.built`` reports compiled or cached. A missing compiler or an unusable cache is
``BackendError`` with the Rust cause; there is no fallback.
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
    assert built.own_linker is None, "the system linker links where `cc` answers"
    session.close()
    assert session.built == built, "the build provenance stays after close"
