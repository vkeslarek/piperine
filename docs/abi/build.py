"""Builds the device ABI specification as one self-contained HTML page.

Usage: python3 docs/abi/build.py <output.html>

The page holds every file the map of `index.md` lists, in that order, each under its own section,
with an outline of every heading at the top. It uses the `markdown` package of docs/requirements.txt.
"""
import html
import pathlib
import re
import sys

import markdown


class SpecificationPage:
    """The specification of `docs/abi/`, read from its index and written as one page."""

    STYLE = (
        "body{font-family:system-ui,sans-serif;max-width:60rem;margin:2rem auto;padding:0 1rem;line-height:1.5}"
        "table{border-collapse:collapse;margin:1rem 0}td,th{border:1px solid #bbb;padding:.25rem .5rem;vertical-align:top}"
        "pre{background:#f4f4f4;padding:.75rem;overflow-x:auto}code{font-family:ui-monospace,monospace}"
        "nav.outline ul{list-style:none;padding-left:1rem}section{margin-top:3rem}"
    )

    def __init__(self, directory):
        self.directory = pathlib.Path(directory)

    def chapter_files(self):
        """The Markdown files the index maps, in the order of its map, `index.md` first."""
        index = (self.directory / "index.md").read_text()
        listed = re.findall(r"^\|[^|\n]*`([a-z_]+\.md)`", index, re.M)
        ordered = ["index.md"] + [name for name in listed if name != "index.md"]
        return list(dict.fromkeys(ordered))

    def render(self, name):
        """One file as HTML with identified headings, and its inter-file links turned into anchors of this page."""
        text = (self.directory / name).read_text()
        body = markdown.markdown(text, extensions=["tables", "fenced_code", "toc"])
        return re.sub(r'href="([a-z_]+\.md)(#[^"]*)?"', lambda found: f'href="{found.group(2) or "#" + found.group(1)[:-3]}"', body)

    def outline(self, bodies):
        """A nested list of every heading of the page, each linked to its identifier."""
        items = []
        for body in bodies:
            for level, identifier, title in re.findall(r'<h([1-3]) id="([^"]+)">(.*?)</h\1>', body):
                items.append(f'<li class="level{level}"><a href="#{identifier}">{title}</a></li>')
        return "<nav class=\"outline\"><h2>Outline</h2><ul>" + "".join(items) + "</ul></nav>"

    def page(self):
        """The whole page as text."""
        names = self.chapter_files()
        bodies = [self.render(name) for name in names]
        sections = "".join(f'<section id="{name[:-3]}">{body}</section>' for name, body in zip(names, bodies))
        return (
            "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">"
            f"<title>The Piperine device ABI</title><style>{self.STYLE}</style></head><body>"
            f"{self.outline(bodies)}{sections}</body></html>"
        )


class Command:
    """The command line of the builder."""

    @staticmethod
    def run(arguments):
        """Writes the page to the path given as the one argument."""
        if len(arguments) != 1:
            sys.exit("usage: python3 docs/abi/build.py <output.html>")
        output = pathlib.Path(arguments[0])
        output.write_text(SpecificationPage(pathlib.Path(__file__).parent).page())


if __name__ == "__main__":
    Command.run(sys.argv[1:])
