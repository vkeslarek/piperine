"""The Python listings of the Book's host chapter (PYH-15.2), run with the installed package.

The Book is read, never copied: every ``<pre data-lang="python" data-host-run="x">`` listing is run in a
directory that holds a copy of ``examples/rc`` as ``rc``, and what it prints is the Book's
``<pre data-host-output="x">`` text for the same scenario. A listing that changes in the Book changes here.
"""

from __future__ import annotations

import html
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

REPOSITORY = Path(__file__).resolve().parents[3]
BOOK = (REPOSITORY / "docs" / "book" / "content.html").read_text()

LISTING = re.compile(r'<pre data-lang="python" data-host-run="([a-z]+)">(.*?)</pre>', re.S)
OUTPUT = re.compile(r'<pre data-lang="text" data-host-output="([a-z]+)">(.*?)</pre>', re.S)

LISTINGS = {name: html.unescape(text) for name, text in LISTING.findall(BOOK)}
OUTPUTS = {name: html.unescape(text) for name, text in OUTPUT.findall(BOOK)}


def test_the_book_shows_five_python_scenarios_with_their_output() -> None:
    """Five scenarios, each with the text its listing prints."""
    assert sorted(LISTINGS) == ["a", "b", "c", "d", "e"]
    assert sorted(OUTPUTS) == sorted(LISTINGS)


@pytest.mark.parametrize("scenario", sorted(LISTINGS))
def test_the_listing_prints_what_the_book_shows(scenario: str, tmp_path: Path) -> None:
    """Run the listing as a user would, from the directory that holds ``rc``."""
    shutil.copytree(REPOSITORY / "examples" / "rc", tmp_path / "rc")
    result = subprocess.run([sys.executable, "-c", LISTINGS[scenario]], cwd=tmp_path, capture_output=True, text=True, timeout=600)
    assert result.returncode == 0, result.stderr
    assert result.stdout.rstrip() == OUTPUTS[scenario].rstrip()
