"""Every current analysis returns the Rust table, in its columns, order and units.

``op``, ``dc``, ``ac``, ``transient``, ``noise``, ``tf``, ``pz``, ``sens`` and ``pss`` run through
the current session. A DC sweep's swept parameter is the first column; a noise run exposes the
Rust report beside its table, not only the table.
"""

from __future__ import annotations

import math
from pathlib import Path

import pytest

import piperine


def open_twin(repository: Path, name: str, **overrides: object) -> piperine.Session:
    """Open the twin ``name`` as a lone bench with the keyword overrides."""
    return piperine.Session(repository / "tests" / "e2e" / "twins" / f"{name}.msl", **overrides)


def signal_value(table: piperine.Table, signal: str) -> object:
    """The value row named ``signal`` of an operating point table."""
    return dict(zip(table["signal"].tolist(), table["value"].tolist()))[signal]


def test_op_returns_signal_and_value_in_print_order(repository: Path) -> None:
    session = open_twin(repository, "divider", analysis="op", print=["mid", "vin"])
    table = session.run()
    assert table.columns == ("signal", "value")
    assert table["signal"].tolist() == ["Divider.mid", "Divider.vin"]
    assert signal_value(table, "Divider.mid") == pytest.approx(7.5, abs=1e-9)
    assert signal_value(table, "Divider.vin") == pytest.approx(10.0, abs=1e-9)


def test_dc_puts_the_swept_axis_first(repository: Path) -> None:
    session = open_twin(repository, "divider", analysis="dc", sweep="v1.dc", **{"from": 0.0, "to": 10.0, "step": 2.5}, print=["mid"])
    table = session.run()
    assert table.columns == ("Divider.v1.dc", "Divider.mid")
    assert table["Divider.v1.dc"].tolist() == [0.0, 2.5, 5.0, 7.5, 10.0]
    assert table["Divider.mid"].tolist() == pytest.approx([0.75 * value for value in table["Divider.v1.dc"].tolist()], abs=1e-9)


def test_ac_returns_frequency_magnitude_and_phase(repository: Path) -> None:
    session = open_twin(repository, "ac_rc", analysis="ac", **{"from": 1e3, "to": 1e7}, per_decade=10, print=["out"])
    table = session.run()
    assert table.columns == ("freq", "mag(AcRc.out)", "phase(AcRc.out)")
    assert len(table) == 41
    corner = next(row for row, frequency in enumerate(table["freq"].tolist()) if abs(frequency / 1e5 - 1.0) <= 1e-9)
    assert table["mag(AcRc.out)"][corner] == pytest.approx(0.7071067811865476, abs=1e-3)
    assert table["phase(AcRc.out)"][corner] == pytest.approx(-45.0, abs=1e-2)


def test_transient_returns_time_then_the_printed_signals(repository: Path) -> None:
    session = open_twin(repository, "tran_rc", analysis="transient", stop=10e-6, max_step=1e-8, print_step=1e-7, print=["out"])
    table = session.run()
    assert table.columns == ("time", "TranRc.out")
    times = table["time"].tolist()
    assert times[0] == 0.0 and times[-1] == pytest.approx(10e-6, abs=1e-15)
    assert times == sorted(times) and len(set(times)) == len(times)
    rc = 1000.0 * 1.5915494309189535e-9
    time = next(value for value in times if value >= rc)
    row = times.index(time)
    assert table["TranRc.out"][row] == pytest.approx(1.0 - math.exp(-time / rc), abs=1e-3)


def test_noise_has_its_table_and_the_rust_report(repository: Path) -> None:
    session = open_twin(
        repository,
        "noise_rc",
        analysis="noise",
        output="out",
        input="v1",
        **{"from": 1e3, "to": 1e6},
        per_decade=100,
        temp=27,
    )
    assert session.outcome.noise is None, "no report before the run"
    table = session.run()
    assert table.columns == ("freq", "onoise", "inoise")
    report = session.outcome.noise
    assert isinstance(report, piperine.NoiseReport)
    assert report.frequencies[0] == pytest.approx(1e3, rel=1e-12) and report.frequencies[-1] == pytest.approx(1e6, rel=1e-12)
    assert len(report.frequencies) == 301
    assert table["freq"].tolist() == pytest.approx(report.frequencies, rel=1e-12)
    assert table["onoise"].tolist() == pytest.approx(report.output, rel=1e-12)
    assert report.input is not None
    assert table["inoise"].tolist() == pytest.approx(report.input, rel=1e-12)
    assert report.unit == "V/sqrt(Hz)"
    assert report.output[0] == pytest.approx(4.071169e-9, rel=1e-4)
    assert report.input[0] == pytest.approx(4.071372e-9, rel=1e-4)
    assert report.output_total == pytest.approx(1.556252e-6, rel=1e-4)
    assert report.input_total == pytest.approx(4.069336e-6, rel=1e-4)
    assert [name for name, _ in report.groups] == ["thermal"]
    assert report.groups[0][1] == pytest.approx(report.output, rel=1e-12)


def test_tf_returns_quantity_and_value(repository: Path) -> None:
    session = open_twin(repository, "tf_divider", analysis="tf", input="v1", output="vout")
    table = session.run()
    assert table.columns == ("quantity", "value")
    assert table["quantity"].tolist() == ["gain", "input_impedance", "output_impedance"]
    assert table["value"].tolist() == pytest.approx([0.75, 4000.0, 750.0], rel=1e-9)


def test_pz_lists_poles_then_zeros(repository: Path) -> None:
    session = open_twin(repository, "pz_lowpass", analysis="pz", input="v1", output="out")
    table = session.run()
    assert table.columns == ("kind", "real", "imag")
    assert table["kind"].tolist() == ["pole", "zero"]
    assert table["real"].tolist() == pytest.approx([-8.888889e2, -2.0e3], rel=1e-6)
    assert table["imag"].tolist() == [0.0, 0.0]


def test_sens_has_one_row_per_with_respect_to(repository: Path) -> None:
    session = open_twin(repository, "sens_divider", analysis="sens", wrt=["r1.r", "r2.r", "v1.dc"], print=["mid"])
    table = session.run()
    assert table.columns == ("param", "d(SensDivider.mid)")
    assert table["param"].tolist() == ["SensDivider.r1.r", "SensDivider.r2.r", "SensDivider.v1.dc"]
    assert table["d(SensDivider.mid)"].tolist() == pytest.approx([-1.875e-3, 6.25e-4, 0.75], rel=1e-9)


def test_pss_returns_one_period_from_tstab(repository: Path) -> None:
    session = open_twin(
        repository,
        "pss_rc",
        analysis="pss",
        period=4e-6,
        tstab=8e-6,
        max_step=1e-9,
        print_step=4e-8,
        print=["vout"],
    )
    table = session.run()
    assert table.columns == ("time", "PssRc.vout")
    times = table["time"].tolist()
    assert times[0] == pytest.approx(8e-6, abs=1e-12)
    assert times[-1] == pytest.approx(12e-6, abs=1e-12)
    assert len(times) == 101
    assert table["PssRc.vout"][0] == pytest.approx(table["PssRc.vout"][-1], abs=1e-3)
