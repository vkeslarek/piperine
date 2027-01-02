"""Verdicts from the Rust host: pass/fail, checks, fatal records, target margins and cover hits.

The verdict is ``Verdict``'s. A model ``fatal`` is an outcome of a completed run, not an
exception; a target's margin, negative or not, informs and never fails a check; before a completed
run the call refuses instead of reporting a pass.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import piperine

from conftest import write_project

NEGATIVE_TARGET_SOURCE = """
module Mon() {}
digital for Mon {
    on at(0.5u) { target("gain", -0.25); }
    on at(1u) { require("ok", true); }
}
module Top() { let m = Mon(); }
"""

COVER_SOURCE = """
module Mon() {}
digital for Mon {
    on at(0.5u) { cover("seen", true); }
    on at(1u) { cover("never", false); cover("seen", false); }
}
module Top() { let m = Mon(); }
"""

PIECES_SOURCE = """
module Mon() {}
digital for Mon {
    on at(0.5u) { require("low", false); }
    on at(1.5u) { require("high", true); }
}
module Top() { let m = Mon(); }
"""

KEPT_SOURCE = """
module Mon() {}
digital for Mon {
    on at(0.5u) { emit("seen", t: now()); }
    on at(1u) { require("low", false); }
}
module Top() { let m = Mon(); }
"""

NEGATIVE_TARGET_RUN = """
[run.main]
analysis = "transient"
stop = 2e-6
max_step = 1e-7
top = "Top"
"""


def test_a_passing_run_reports_its_checks(repository: Path) -> None:
    project = piperine.Project.open(repository / "crates" / "piperine-cli" / "tests" / "projects" / "one_pass_one_fail")
    session = project.session("good")
    session.run()
    verdict = session.verdict()
    assert isinstance(verdict, piperine.Verdict)
    assert verdict.passed is True
    assert verdict.checks == 1
    assert verdict.failed == ()
    assert verdict.fatal is None
    assert verdict.targets == ()
    session.close()
    assert session.verdict().passed is True


def test_a_failing_check_is_reported_verbatim(repository: Path) -> None:
    project = piperine.Project.open(repository / "crates" / "piperine-cli" / "tests" / "projects" / "one_pass_one_fail")
    session = project.session("bad")
    session.run()
    verdict = session.verdict()
    assert verdict.passed is False
    assert verdict.checks == 1
    assert len(verdict.failed) == 1
    failed = verdict.failed[0]
    assert failed.stream == "checks"
    assert failed.field("kind") == "require"
    assert failed.field("name") == "under_limit"
    assert failed.field("pass") is False
    assert verdict.fatal is None


def test_a_model_fatal_is_a_verdict_not_an_exception(repository: Path) -> None:
    project = piperine.Project.open(repository / "crates" / "piperine-cli" / "tests" / "projects" / "fatal_run")
    session = project.session("fatal")
    table = session.run()
    assert len(table) > 0
    verdict = session.verdict()
    assert verdict.passed is False
    assert verdict.checks == 0
    assert verdict.failed == ()
    assert verdict.fatal is not None
    assert verdict.fatal.stream == "sim"
    assert verdict.fatal.field("finish") is True
    assert verdict.fatal.field("failed") is True
    assert verdict.fatal.field("msg") == "boom"


def test_targets_keep_the_last_margin_and_never_fail_a_run(repository: Path) -> None:
    """Book claim host~cf9dc36f: a margin informs; it never fails a run."""
    project = piperine.Project.open(repository / "crates" / "piperine-cli" / "tests" / "projects" / "fatal_and_target")
    session = project.session("margins")
    session.run()
    verdict = session.verdict()
    assert verdict.passed is True
    assert verdict.checks == 0, "a target is no check"
    assert verdict.failed == ()
    assert verdict.fatal is None
    assert verdict.targets == (("Margins.m.gain", -0.25), ("Margins.m.power", 1.5))


def test_a_negative_target_does_not_fail_a_passing_require(tmp_path: Path) -> None:
    package = write_project(tmp_path, "negative_target", NEGATIVE_TARGET_RUN, {"src/lib.msl": NEGATIVE_TARGET_SOURCE})
    session = piperine.Project.open(package).session("main")
    session.run()
    verdict = session.verdict()
    assert verdict.passed is True
    assert verdict.checks == 1
    assert verdict.failed == ()
    assert verdict.targets == (("Top.m.gain", -0.25),)


def test_covers_count_their_hits_by_name_and_never_fail_a_run(tmp_path: Path) -> None:
    package = write_project(tmp_path, "covers", NEGATIVE_TARGET_RUN, {"src/lib.msl": COVER_SOURCE})
    session = piperine.Project.open(package).session("main")
    session.run()
    verdict = session.verdict()
    assert verdict.covers == (("seen", 1), ("never", 0))
    assert verdict.passed is True
    assert verdict.checks == 0, "a cover is no check"


def test_a_verdict_before_a_completed_run_refuses(repository: Path) -> None:
    project = piperine.Project.open(repository / "crates" / "piperine-cli" / "tests" / "projects" / "one_pass_one_fail")
    session = project.session("good")
    with pytest.raises(piperine.HostError) as raised:
        session.verdict()
    assert raised.value.code is None
    assert "not completed a run" in raised.value.message
    session.run()
    assert session.verdict().passed is True


def test_a_failed_run_has_no_verdict(repository: Path) -> None:
    package = repository / "crates" / "piperine-cli" / "tests" / "projects" / "fails_after_emit"
    session = piperine.Project.open(package).session("grow")
    with pytest.raises(piperine.SolverError):
        session.run()
    with pytest.raises(piperine.HostError) as raised:
        session.verdict()
    assert raised.value.code is None


def test_a_verdict_is_of_every_piece_of_the_run(tmp_path: Path) -> None:
    package = write_project(tmp_path, "pieces", NEGATIVE_TARGET_RUN, {"src/lib.msl": PIECES_SOURCE})
    session = piperine.Project.open(package).session("main")
    session.run_until(stop=1e-6)
    with pytest.raises(piperine.HostError) as raised:
        session.verdict()
    assert "not completed a run" in raised.value.message
    session.run_until()
    verdict = session.verdict()
    assert verdict.checks == 2
    assert verdict.passed is False, "the check that failed in the first piece counts"
    assert [record.field("name") for record in verdict.failed] == ["low"]


def test_the_verdict_reads_the_checks_a_session_does_not_keep(tmp_path: Path) -> None:
    package = write_project(tmp_path, "kept", NEGATIVE_TARGET_RUN, {"src/lib.msl": KEPT_SOURCE})
    session = piperine.Project.open(package).session("main", streams=["seen"])
    session.run()
    # what fails the verdict is shown whatever streams the session keeps
    assert [record.stream for record in session.records] == ["seen", "checks"]
    verdict = session.verdict()
    assert verdict.passed is False
    assert [failed.field("name") for failed in verdict.failed] == ["low"]
