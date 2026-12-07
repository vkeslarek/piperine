"""The package and its private native extension import from an installed wheel.

The test lane installs the package into the feature virtual environment (or a fresh one for the
installed-package gate) and imports it; it never imports from the source directory.
"""

from importlib import metadata
from pathlib import Path

import piperine
import piperine._piperine as native


def test_the_facade_imports_the_native_extension() -> None:
    assert piperine._piperine is native
    assert native.__name__ == "piperine._piperine"
    assert native.__file__.endswith((".so", ".pyd"))


def test_the_facade_reports_the_workspace_version() -> None:
    assert piperine.__version__ == "0.4.0"
    assert native.__version__ == piperine.__version__


def test_the_wheel_carries_the_stable_abi_tag_of_the_floor() -> None:
    """PYH-01.1: the installed distribution is a CPython 3.11 stable-ABI wheel."""
    wheel = metadata.distribution("piperine").read_text("WHEEL")
    assert wheel is not None and "Tag: cp311-abi3-" in wheel, wheel


def test_the_package_is_imported_from_the_installation_not_the_checkout() -> None:
    """PYH-01.1: the import resolves outside the source tree and needs no plotting or DataFrame package."""
    checkout = Path(__file__).resolve().parents[3]
    assert not Path(piperine.__file__).resolve().is_relative_to(checkout)
    assert not Path(native.__file__).resolve().is_relative_to(checkout)
