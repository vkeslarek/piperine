"""The optional extras the package names (PYH-12.1, PYH-18.3): ``piperine[plot]``, ``[pandas]`` and ``[polars]``.

``table.plot()`` tells a user without Matplotlib to install ``piperine[plot]``; the extra has to exist.
"""

from __future__ import annotations

from importlib import metadata


def test_the_extras_the_error_messages_name_are_declared() -> None:
    """``plot``, ``pandas`` and ``polars`` are extras of the installed distribution, each with its library."""
    distribution = metadata.metadata("piperine")
    extras = set(distribution.get_all("Provides-Extra") or [])
    assert {"plot", "pandas", "polars", "all"} <= extras
    requires = metadata.requires("piperine") or []
    for extra, library in (("plot", "matplotlib"), ("pandas", "pandas"), ("polars", "polars")):
        assert any(requirement.startswith(library) and f"extra == '{extra}'" in requirement.replace('"', "'") for requirement in requires), (extra, requires)
