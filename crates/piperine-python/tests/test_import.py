"""The package and its private native extension import from an installed wheel.

The test lane installs the package into the feature virtual environment (or a fresh one for the
installed-package gate) and imports it; it never imports from the source directory.
"""

import piperine
import piperine._piperine as native


def test_the_facade_imports_the_native_extension() -> None:
    assert piperine._piperine is native
    assert native.__name__ == "piperine._piperine"
    assert native.__file__.endswith((".so", ".pyd"))


def test_the_facade_reports_the_workspace_version() -> None:
    assert piperine.__version__ == "0.4.0"
    assert native.__version__ == piperine.__version__
