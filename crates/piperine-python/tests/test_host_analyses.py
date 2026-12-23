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
        keywords = {"from": 1e3, "to": 1e9, "per_decade": 1, "ports": ["in", "out"], "z0": z0}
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
