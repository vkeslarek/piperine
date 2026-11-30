"""The Python host of the Piperine simulator.

The native extension is :mod:`piperine._piperine`; this package is the typed facade over it.
"""

from . import _piperine

__all__ = ["__version__"]

__version__ = _piperine.__version__
