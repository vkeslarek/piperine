"""Python-side edges of the host: NumPy scalars, column indexes, backend names and CLI-only keys.

Each case holds a place where the Python host once diverged from the Rust host (audit L5 to L8): the
Rust host refuses these through typed errors and takes a table cell as a value.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pytest

import piperine

from test_host_actions import ACTION_RUN, action_session


def test_a_numpy_scalar_drives_like_the_python_scalar_it_is(tmp_path: Path) -> None:
    """A cell read from a table (``numpy.int64``, ``numpy.bool_``) is a valid drive value."""
    session = action_session(tmp_path)
    session.drive("clk", np.bool_(False), 0.0)
    session.drive("level", np.int64(7), 0.0)
    session.drive("clk", np.bool_(True), 1e-6)
    session.run()
    edges = [record for record in session.records if record.stream == "edge"]
    assert len(edges) == 1
    assert edges[0].field("level") == 7


def test_a_negative_column_index_counts_from_the_last_column(repository: Path) -> None:
    """``table.column(-1)`` is the last column; an index past either end is an ``IndexError``."""
    with piperine.Project.open(repository / "examples" / "rc").session("step") as session:
        table = session.run()
    assert np.array_equal(table.column(-1), table["Step.vout"])
    assert np.array_equal(table.column(0), table["time"])
    with pytest.raises(IndexError):
        table.column(3)
    with pytest.raises(IndexError):
        table.column(-4)


def test_an_unknown_backend_name_is_the_request_error_p0010() -> None:
    """``Backend("x")`` fails as the Rust host's parse does, not as a ``ValueError``."""
    with pytest.raises(piperine.RequestError) as caught:
        piperine.Backend("compiled")
    assert caught.value.code == "P0010"
    assert piperine.Backend.ALL == ("interp", "rust")
    assert piperine.Backend("rust") == "rust"


@pytest.mark.parametrize("key,value", [("csv", "out.csv"), ("records", "out.jsonl"), ("plot", "out.svg"), ("all_checks", True)])
def test_a_command_line_output_key_is_refused_not_ignored(repository: Path, key: str, value: object) -> None:
    """``session(csv=...)`` and its siblings are command-line destinations: refused with ``P0010``."""
    project = piperine.Project.open(repository / "examples" / "rc")
    with pytest.raises(piperine.RequestError) as caught:
        project.session("step", **{key: value})
    assert caught.value.code == "P0010"
    assert key in str(caught.value)
