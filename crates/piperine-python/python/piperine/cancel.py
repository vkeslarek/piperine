"""Cancelling a run: the token another thread sets.

A run given a token as ``cancel=`` ends between two solves once the token is cancelled, and raises
:class:`piperine.CancelledError`.
"""

from __future__ import annotations

from . import _piperine


class CancelToken:
    """The one object another thread may touch while a run works: it asks the run to stop."""

    def __init__(self) -> None:
        self._native = _piperine._CancelToken()

    def cancel(self) -> None:
        """Ask every run that holds this token to stop; a cancelled token stays so."""
        self._native.cancel()

    @property
    def cancelled(self) -> bool:
        """Whether the token was cancelled."""
        return self._native.cancelled

    def __repr__(self) -> str:
        return f"CancelToken(cancelled={self.cancelled})"
