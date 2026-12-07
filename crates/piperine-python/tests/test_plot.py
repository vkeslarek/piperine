"""Plotting a table with Matplotlib.

The plot is Python-side presentation over the typed table: the labels are the column names and
the series are the table's values. It makes no claim to match the CLI's SVG bytes (MD-89). An
installed extra is required at the call; an unplottable table is a ``ValueError``.
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
import pytest

import piperine

# the optional extra `piperine[plot]`: a lane without it skips this module instead of failing collection
plt = pytest.importorskip("matplotlib.pyplot")


def test_the_rc_transient_plot_has_the_expected_labels_and_values(repository: Path) -> None:
    session = piperine.Project.open(repository / "examples" / "rc").session("step")
    table = session.run()
    axes = table.plot()
    try:
        assert axes.get_xlabel() == "time"
        lines = axes.get_lines()
        assert [line.get_label() for line in lines] == ["Step.vin", "Step.vout"]
        for line, name in zip(lines, ["Step.vin", "Step.vout"]):
            np.testing.assert_array_equal(line.get_xdata(), np.asarray(table["time"], dtype=np.float64))
            np.testing.assert_array_equal(line.get_ydata(), np.asarray(table[name], dtype=np.float64))
        expected = table["Step.vout"]
        np.testing.assert_array_equal(lines[1].get_ydata(), np.asarray(expected, dtype=np.float64))
    finally:
        plt.close(axes.figure)


def test_a_missing_plot_extra_is_import_error_naming_it(repository: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    table = piperine.Project.open(repository / "examples" / "rc").session("step").run()
    monkeypatch.setitem(sys.modules, "matplotlib", None)
    with pytest.raises(ImportError) as raised:
        table.plot()
    assert "piperine[plot]" in str(raised.value)


def test_an_unplottable_table_is_value_error(repository: Path) -> None:
    session = piperine.Project.open(repository / "examples" / "rc").session("op")
    table = session.run()
    assert table.columns == ("signal", "value")
    with pytest.raises(ValueError) as raised:
        table.plot()
    assert "numeric" in str(raised.value)


def test_a_plot_is_the_axes_of_every_numeric_column_against_the_first(repository: Path) -> None:
    """Book claim host~e526b25f: a Matplotlib plot of every numeric column against the first; it gives back the axes."""
    table = piperine.Project.open(repository / "examples" / "rc").session("step").run()
    axes = table.plot()
    try:
        assert len(axes.get_lines()) == len(table.columns) - 1
    finally:
        plt.close(axes.figure)
