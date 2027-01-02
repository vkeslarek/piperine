"""The host analyses from Python: ``sp``, the Fourier tables and ``Fourier.of``, and the listed variables.

The expected numbers are the closed forms of the S-parameter and distortion criteria; each bound is the
one ``ToleranceContract`` states for that quantity, written out beside its use.
"""

from __future__ import annotations

import math
from pathlib import Path

import pytest

import piperine


class Bench:
    """Opens the twins these analyses are held to."""

    @staticmethod
    def twin(repository: Path, name: str, **overrides: object) -> piperine.Session:
        """The twin ``name`` as a lone bench with the keyword overrides."""
        return piperine.Session(repository / "tests" / "e2e" / "twins" / f"{name}.msl", **overrides)

    @staticmethod
    def s_parameters(repository: Path, z0: object) -> piperine.Table:
        """The S-matrix of ``sp_lpf`` over one point per decade from 1 kHz to 1 GHz."""
        keywords = {"from": 1e3, "to": 1e9, "per_decade": 1, "ports": ["input", "out"], "z0": z0}
        return Bench.twin(repository, "sp_lpf", analysis="sp", **keywords).run()

    @staticmethod
    def orbit(repository: Path, **overrides: object) -> piperine.Session:
        """The ``pss`` run of ``pss_rc`` with its raw orbit as the table."""
        keywords = {"analysis": "pss", "period": 4e-6, "tstab": 8e-6, "max_step": 1e-9, "print": ["vout"]}
        return Bench.twin(repository, "pss_rc", **{**keywords, **overrides})


def test_an_sp_session_returns_the_s_matrix(repository: Path) -> None:
    table = Bench.s_parameters(repository, 50)
    entries = [f"{part}(S{row}{column})" for row in (1, 2) for column in (1, 2) for part in ("mag", "phase")]
    assert table.columns == ("freq", *entries)
    at = next(row for row, frequency in enumerate(table["freq"].tolist()) if abs(frequency / 1e6 - 1.0) <= 1e-9)
    # ToleranceContract::AC_MAGNITUDE: reltol 1e-3, abstol 1e-12
    assert table["mag(S21)"][at] == pytest.approx(0.486673261223782, rel=1e-3, abs=1e-12)
    # ToleranceContract::AC_PHASE: 1e-4 rad, absolute
    assert table["phase(S21)"][at] == pytest.approx(-13.258180906118122, rel=0.0, abs=math.degrees(1e-4))
    assert Bench.s_parameters(repository, [50, 75]).columns == table.columns


def test_a_fourier_session_gives_a_table_per_signal_in_its_outcome(repository: Path) -> None:
    session = Bench.orbit(repository, fourier=250e3)
    assert len(session.outcome.fourier) == 0, "no table before the run"
    session.run()
    tables = session.outcome.fourier
    assert list(tables) == ["PssRc.vout"]
    found = tables["PssRc.vout"]
    assert isinstance(found, piperine.FourierTable) and found.signal == "PssRc.vout"
    assert [row.index for row in found.harmonics] == list(range(10))
    assert all(isinstance(row, piperine.Harmonic) for row in found.harmonics)
    # ToleranceContract::AC_MAGNITUDE: reltol 1e-3, abstol 1e-12
    assert found.hd3 == pytest.approx(12.893199735561177, rel=1e-3, abs=1e-12)


def test_fourier_of_a_table_is_the_run_keys_table(repository: Path) -> None:
    session = Bench.orbit(repository, fourier=250e3)
    table = session.run()
    # the same function over the same values: equal bit for bit
    assert piperine.Fourier.of(table, "PssRc.vout", 250e3) == session.outcome.fourier["PssRc.vout"]
    assert len(piperine.Fourier.of(table, "PssRc.vout", 250e3, harmonics=3).harmonics) == 4
    with pytest.raises(piperine.HostError) as missing:
        piperine.Fourier.of(table, "nothing", 250e3)
    assert missing.value.code == "E0801"
    with pytest.raises(piperine.HostError) as none:
        piperine.Fourier.of(table, "PssRc.vout", 250e3, harmonics=0)
    assert none.value.code == "P0010"


VARIABLES = """module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
module G(d: Electrical, s: Electrical) { k: f64 = 2e-3; let conducting = k > 0.0; }
analog for G { let id = k * v(d, s) * v(d, s); i(d, s) +> id; }
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 1.5 };
    let g1 = G(a, gnd);
    let g2 = G(a, gnd);
}
"""


def test_metadata_lists_the_operating_point_variables(tmp_path: Path) -> None:
    bench = tmp_path / "variables.msl"
    bench.write_text(VARIABLES)
    listed = piperine.Session(bench, top="Top", analysis="op").metadata().operating_point_variables
    assert all(isinstance(entry, piperine.OperatingPointVariableInfo) for entry in listed)
    assert [(entry.path, entry.value_type) for entry in listed] == [
        ("Top.g1.conducting", "bool"),
        ("Top.g1.id", "f64"),
        ("Top.g2.conducting", "bool"),
        ("Top.g2.id", "f64"),
    ]


DEFINED = """module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
module Cap(a: Electrical) { signal held: Tracked; signal own: Tracked; }
analog for Cap { potential(held) +> 2.0 * v(a); potential(own) +> 0.5 * potential(own) + v(a); i(a) +> 1u * ddt(held); }
module Top() {
    signal x: Electrical;
    let v1 = Vsource(x, gnd) { dc: 1.5 };
    let c = Cap(x);
}
"""


def test_metadata_lists_a_signal_the_analog_block_defines(tmp_path: Path) -> None:
    bench = tmp_path / "defined.msl"
    bench.write_text(DEFINED)
    metadata = piperine.Session(bench, top="Top", analysis="op").metadata()
    # `own` reads itself, so the solver holds an unknown for it, and `held` is its expression: both are listed
    assert [(entry.path, entry.value_type) for entry in metadata.operating_point_variables] == [("Top.c.held", "f64"), ("Top.c.own", "f64")]
    assert [node.path for node in metadata.nodes] == ["Top.x", "Top.c.held", "Top.c.own"]


def test_the_outcome_holds_noise_fourier_and_statistics(repository: Path) -> None:
    keywords = {"analysis": "noise", "output": "out", "input": "v1", "from": 1e3, "to": 1e6, "per_decade": 10}
    noise = Bench.twin(repository, "noise_rc", **keywords)
    noise.run()
    assert noise.outcome.noise is not None and len(noise.outcome.fourier) == 0 and noise.outcome.statistics is None

    keywords = {"analysis": "transient", "stop": 12e-6, "max_step": 1e-8, "fourier": 250e3, "print": ["vout"]}
    transient = Bench.twin(repository, "pss_rc", **keywords)
    transient.run()
    outcome = transient.outcome
    assert outcome.noise is None and outcome.statistics is not None
    found = outcome.fourier["PssRc.vout"]
    fundamental = found.harmonics[1]
    assert (fundamental.normalized_magnitude, fundamental.normalized_phase) == (1.0, 0.0)
    for row in found.harmonics[1:]:
        assert row.frequency == row.index * 250e3
        assert row.normalized_magnitude == row.magnitude / fundamental.magnitude
        assert math.isfinite(row.phase)
    assert found.hd2 == 100.0 * found.harmonics[2].normalized_magnitude
    assert found.thd >= found.hd3


def test_a_fourier_beside_the_orbit_of_a_pss_run_is_refused(repository: Path) -> None:
    with pytest.raises(piperine.HostError, match="the frequency of the orbit, 250000 Hz"):
        Bench.orbit(repository, fourier=3e5, max_step=1e-8).run()


def test_a_fourier_that_leaves_a_component_of_the_orbit_out_warns(repository: Path) -> None:
    session = Bench.orbit(repository, fourier=5e5, max_step=1e-8)
    with pytest.warns(UserWarning, match="250000 Hz.*the THD does not count it"):
        session.run()
