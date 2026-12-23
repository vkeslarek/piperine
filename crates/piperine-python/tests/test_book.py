"""The Python host listings of the Book (PYH-15.2), run with the installed package.

The Book is read, never copied. Every ``<pre data-lang="python" data-host-run="x">`` listing, in whatever
chapter it stands, is run in a directory laid out as the Book says at that point, and what it prints is the
Book's ``<pre data-host-output="x">`` text of the same scenario. A listing that changes in the Book changes
here.

The layout follows the command line's listings (``crates/piperine-cli/tests/book.rs``):
``data-host-project="rc"`` is a copy of ``examples/rc`` plus the files the Book adds to it; any other name is a
project assembled from the Book's own files; with no project the directory holds the Book's lone files. A file
of the Book is the ``<pre>`` blocks marked ``<!-- cli-file: <path> -->`` before the listing, joined in order.
The program runs inside the project directory, where the reader runs the ``piperine`` command.
"""

from __future__ import annotations

import html
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

import pytest

REPOSITORY = Path(__file__).resolve().parents[3]
BOOK = (REPOSITORY / "docs" / "book" / "content.html").read_text()

BLOCK = re.compile(r'(?:<!-- cli-file: (?P<file>\S+) -->\s*)?<pre data-lang="(?P<language>\w+)"(?P<attributes>[^>]*)>(?P<text>.*?)</pre>', re.S)
ATTRIBUTE = re.compile(r'([\w-]+)="([^"]*)"')


@dataclass(frozen=True)
class Block:
    """One code block of the Book: where it starts, its language, attributes, text and marked file."""

    offset: int
    language: str
    attributes: dict[str, str]
    text: str
    file: str | None

    @classmethod
    def every(cls) -> list[Block]:
        """Every block of the Book, in order."""
        return [
            cls(found.start("language"), found["language"], dict(ATTRIBUTE.findall(found["attributes"])), html.unescape(found["text"]), found["file"])
            for found in BLOCK.finditer(BOOK)
        ]


class Layout:
    """The directory a listing runs in, as the Book has written its files up to that listing."""

    @staticmethod
    def files_before(blocks: list[Block], offset: int) -> dict[str, str]:
        """The Book's marked files as they stand before ``offset``, by path."""
        files: dict[str, str] = {}
        for block in blocks:
            if block.file is not None and block.offset < offset:
                files[block.file] = files.get(block.file, "") + block.text + "\n"
        return files

    @classmethod
    def build(cls, blocks: list[Block], listing: Block, root: Path) -> Path:
        """Lay the listing's directory out under ``root`` and return where the program runs."""
        project = listing.attributes.get("data-host-project")
        directory = root / project if project else root
        if project == "rc":
            shutil.copytree(REPOSITORY / "examples" / "rc", directory)
        directory.mkdir(parents=True, exist_ok=True)
        for path, text in cls.files_before(blocks, listing.offset).items():
            head, _, rest = path.partition("/")
            if project and rest and head == project:
                target = directory / rest
            elif not project and not rest:
                target = directory / path
            else:
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)
        return directory


BLOCKS = Block.every()
LISTINGS = {block.attributes["data-host-run"]: block for block in BLOCKS if block.language == "python" and "data-host-run" in block.attributes}
OUTPUTS = {block.attributes["data-host-output"]: block.text for block in BLOCKS if "data-host-output" in block.attributes}


def test_every_python_listing_of_the_book_has_its_output() -> None:
    """Every Python block of the Book is a named scenario, each name once, each with the text it prints."""
    python = [block for block in BLOCKS if block.language == "python"]
    assert python, "the Book shows Python listings"
    assert all("data-host-run" in block.attributes for block in python), "a Python block of the Book is a listing this test runs"
    assert len(LISTINGS) == len(python), "a scenario has one Python listing"
    assert sorted(OUTPUTS) == sorted(LISTINGS)


@pytest.mark.parametrize("scenario", sorted(LISTINGS))
def test_the_listing_prints_what_the_book_shows(scenario: str, tmp_path: Path) -> None:
    """Run the listing as a reader would, in the directory the Book describes."""
    listing = LISTINGS[scenario]
    directory = Layout.build(BLOCKS, listing, tmp_path)
    result = subprocess.run([sys.executable, "-c", listing.text], cwd=directory, capture_output=True, text=True, timeout=600)
    assert result.returncode == 0, result.stderr
    assert result.stdout.rstrip() == OUTPUTS[scenario].rstrip()


def test_a_keyword_the_library_refuses_is_a_request_error(tmp_path: Path) -> None:
    """Book claims host~9820f291 and host~7c1064cf: an unknown keyword and a value of the wrong kind are P0010."""
    import piperine

    directory = Layout.build(BLOCKS, LISTINGS["actions"], tmp_path)
    for keywords in ({"no_such_key": 1}, {"stop": "soon"}, {"resolution": 1e-12, "time_resolution": 1e-12}):
        with pytest.raises(piperine.RequestError) as raised:
            piperine.Session(directory / "divider.msl", analysis="transient", **keywords)
        assert raised.value.code == "P0010"


def test_a_second_run_is_a_backend_error_and_a_refused_keyword_is_a_request_error_of_the_host_stage(tmp_path: Path) -> None:
    """Chapter 23: a second `run()` is a `BackendError`; a refused keyword is a `RequestError` with the stage `host`."""
    import piperine

    directory = Layout.build(BLOCKS, LISTINGS["actions"], tmp_path)
    session = piperine.Session(directory / "divider.msl", analysis="op")
    session.run()
    with pytest.raises(piperine.BackendError) as second:
        session.run()
    assert second.value.stage == "backend"
    refused = pytest.raises(piperine.RequestError, piperine.Session, directory / "divider.msl", analysis="op", no_such_key=1)
    assert refused.value.stage == "host"
    assert "<code>BackendError</code> (<code>Failure::Backend</code> in Rust)" in BOOK
    assert "or <code>host</code> when the key has no place in a manifest" in BOOK


def test_the_buck_readme_sketch_is_marked_as_deferred_to_host_iii() -> None:
    """PYH-15.1: a sketch that needs waits, reads at an instant or `until` is marked deferred, not claimed runnable."""
    readme = (REPOSITORY / "examples" / "buck" / "README.md").read_text()
    before, fence, _ = readme.partition("```python")
    assert fence, "the README keeps its sketch"
    preamble = before[-600:]
    assert "deferred to `host-iii`" in preamble and "not runnable" in preamble
    assert "No such host exists yet for Python" not in readme


def test_the_outcome_of_the_chapter_is_a_mapping_of_fourier_tables(tmp_path: Path) -> None:
    """The ``outcome`` listing's request: nothing before the run, then one table by signal, which ``Fourier.of`` gives again."""
    import piperine

    directory = Layout.build(BLOCKS, LISTINGS["outcome"], tmp_path)
    keywords = {"analysis": "pss", "period": 4e-6, "tstab": 8e-6, "max_step": 1e-9, "print": ["vout"], "fourier": 250e3}
    with piperine.Session(directory / "pulse.msl", **keywords) as session:
        assert (session.outcome.noise, dict(session.outcome.fourier), session.outcome.statistics) == (None, {}, None)
        table = session.run()
        tables = session.outcome.fourier
    assert list(tables) == ["Steady.vout"]
    found = tables["Steady.vout"]
    assert [harmonic.index for harmonic in found.harmonics] == list(range(10))
    assert f"{found.thd:.1f}" == "14.0"
    assert f"{piperine.Fourier.of(table, 'Steady.vout', 250e3).thd:.1f}" == "14.0"


def test_the_host_chapter_outcome_claims_hold(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]) -> None:
    """Chapter 23 claims host~c3ca6aa0, host~2e9b18dd, host~cf031d09, host~a88812e8, host~a05cecec,
    host~cf9dc36f, host~fd0455cc and host~44f20c77, each held at the code the sentence describes."""
    import piperine

    project = piperine.Project.open(REPOSITORY / "examples" / "rc")
    # host~c3ca6aa0, host~2e9b18dd, host~cf031d09: run gives the table; a transient has time and the printed signals, an operating point signal and value
    session = project.session("step")
    metadata_before = session.metadata()
    table = session.run()
    assert isinstance(table, piperine.Table) and len(table) == table.row_count == 6
    assert table.columns[0] == "time" and len(table.columns) > 1
    assert project.session("op").run().columns == ("signal", "value")
    # host~af78276c: metadata describes an open session before or after its run
    assert session.metadata() == metadata_before
    # host~a88812e8: a node source is a DC value, optional AC and corners
    source = piperine.NodeSource(1.5).with_ac(1.0, 0.5).with_corners([(0.0, 0.0), (1e-6, 1.5)])
    assert (source.dc, source.ac, tuple(source.corners)) == (1.5, (1.0, 0.5), ((0.0, 0.0), (1e-6, 1.5)))
    # host~44f20c77: the library never prints a failure by itself
    capsys.readouterr()
    with pytest.raises(piperine.RequestError):
        project.session("step", no_such_key=1)
    captured = capsys.readouterr()
    assert (captured.out, captured.err) == ("", "")
    # host~fd0455cc: a compiler that is missing or fails is the backend's failure
    monkeypatch.setenv("PIPERINE_RUSTC", "/no/such/rustc")
    with pytest.raises(piperine.BackendError):
        project.session("step")
