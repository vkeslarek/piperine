"""Builds index.html, the artifact page of mcu-toolkit, from the parts in page/ and the listings.

The files of page/, in name order, hold the prose, the tables and the figures. A line `<!--listing NAME | KIND | CAPTION-->` is replaced by
the file listings/NAME, escaped, in a captioned code box. KIND is `hoje` (the listing is copied from the repository
and runs today), `proposta` (proposed syntax, nothing runs it yet) or `chip` (code for the real chip, outside Piperine).
Run: python3 build.py
"""

import html
import pathlib
import re


class ArtifactPage:
    """The page and its listings."""

    TAGS = {"hoje": ("ok", "roda hoje"), "proposta": ("prop", "proposta"), "chip": ("chip", "chip real")}
    MARK = re.compile(r"^<!--listing (\S+) \| (\S+) \| (.*)-->$")

    def __init__(self, directory):
        self.directory = pathlib.Path(directory)

    def listing(self, name, kind, caption):
        """The code box of one listing."""
        text = (self.directory / "listings" / name).read_text(encoding="utf-8").rstrip("\n")
        css, label = self.TAGS[kind]
        return (
            f'<div class="codebox {css}"><div class="cap"><span>{caption}</span>'
            f'<span class="tag {css}">{label}</span><button class="copy" type="button">Copiar</button></div>'
            f"<pre><code>{html.escape(text, quote=False)}</code></pre></div>"
        )

    def build(self):
        """Writes index.html."""
        lines = []
        for part in sorted((self.directory / "page").glob("*.html")):
            for line in part.read_text(encoding="utf-8").splitlines():
                found = self.MARK.match(line.strip())
                lines.append(self.listing(*found.groups()) if found else line)
        (self.directory / "index.html").write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    ArtifactPage(pathlib.Path(__file__).parent).build()
