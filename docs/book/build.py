#!/usr/bin/env python3
"""Builds the pages of the MSL Book.

    python3 docs/book/build.py                    docs/book/index.html and docs/book/params.html
    python3 docs/book/build.py --preview <dir>    the same two pages in <dir>, from the writers' branches too

The order of the Book is `order.txt`. A chapter's text is `chapters/<id>.html` when the file exists, else the
section of that id of `content.html`; an id with neither is not written yet and is left out, its number kept.
A reference `<a class="ch" href="#id">chapter N</a>` gets its number from the order; an id the order does not
have is an error.
"""
import dataclasses
import html
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
# The branches the preview reads chapter files from, in this order (a later one wins).
PREVIEW_BRANCHES = ["book-excellence/part1a", "book-excellence/part1b", "book-excellence/part1c", "book-excellence/part2",
                    "book-excellence/part3", "book-excellence/part3b", "book-excellence/part3c",
                    "book-excellence/part3d", "book-excellence/part3e", "book-excellence/part4",
                    "book-excellence/part5", "book-excellence/part6", "book-excellence/part6b"]
MAIN_PAGE = "index.html"
# The chapter numbers of the Book before it was reordered (`content.html`, and the MCU chapters after it). A text
# that was moved but not yet rewritten still names chapters by these.
OLD_NUMBERS = dict(enumerate("""welcome language types generics values natures modules analog digital mixed simulation
packages core-std errors cli cheatsheet pom abi device-authoring solver compiler structure host spice spice-passive
spice-sources spice-diode bipolar spice-jfet spice-mos spice-bsim spice-soi spice-lines spice-reference exploring
slopes sizing tolerances converter mcu-first mcu-measure mcu-buses mcu-time mcu-targets""".split(), start=1))

KW = set("""module nature signal on out flip after in extern analog digital for fn let mut pub use mod
crate self super Self struct enum impl trait const if else match while loop return where as true false
break continue type static unsafe dyn async ref move""".split())
CONSTS = {"Some", "None", "gnd", "Static", "Dc", "Transient", "Tran", "Ac", "Noise"}
PRIM = set("bool f16 f32 f64 f128 usize isize str u1 u2 u3 u4 u5 u8 u10 u16 u32 u64 u128 i2 i8 i16 i32 i40 i64 i128".split())

TOK = re.compile(r"""
 (?P<com>//[^\n]*)
|(?P<str>"(?:\\.|[^"\\])*")
|(?P<attr>\#\[[^\]\n]*\])
|(?P<mac>\b(?:emit|include_str)!)
|(?P<arr>\+>|<-)
|(?P<num>\b0x[0-9A-Fa-f_]+(?:[ui]\d+)?\b|\b\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?(?:[TGMkmunpfa](?![A-Za-z0-9_])|[ui]\d+\b|f\d+\b)?)
|(?P<life>'static)
|(?P<id>[A-Za-z_][A-Za-z0-9_]*)
""", re.X)


def hl_code(src):
    out, i = [], 0
    for m in TOK.finditer(src):
        out.append(html.escape(src[i:m.start()], quote=False))
        kind, t = m.lastgroup, m.group()
        e = html.escape(t, quote=False)
        if kind == "id":
            nxt = src[m.end():m.end() + 1]
            if t in KW or (t in ("potential", "flow", "value", "resolve") and nxt == ":"):
                cls = "kw"
            elif t in CONSTS:
                cls = "cn"
            elif t in PRIM or t[0].isupper():
                cls = "ty"
            elif nxt == "(":
                cls = "fn"
            else:
                cls = None
            out.append(f'<span class="{cls}">{e}</span>' if cls else e)
        else:
            cls = {"com": "com", "str": "st", "attr": "at", "mac": "mc", "arr": "ar", "num": "nu", "life": "kw"}[kind]
            out.append(f'<span class="{cls}">{e}</span>')
        i = m.end()
    out.append(html.escape(src[i:], quote=False))
    return "".join(out)


PY_KW = set("""import from as with for in if else elif try except raise def return print not and or is None True False
pass while class lambda yield assert del global""".split())
PY_TOK = re.compile(r'''
 (?P<com>\#[^\n]*)
|(?P<str>[fr]?"(?:\\.|[^"\\])*"|[fr]?'(?:\\.|[^'\\])*')
|(?P<num>\b\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?\b)
|(?P<id>[A-Za-z_][A-Za-z0-9_]*)
''', re.X)


def hl_python(src):
    out, i = [], 0
    for m in PY_TOK.finditer(src):
        out.append(html.escape(src[i:m.start()], quote=False))
        kind, t = m.lastgroup, m.group()
        e = html.escape(t, quote=False)
        if kind == "id":
            nxt = src[m.end():m.end() + 1]
            cls = "kw" if t in PY_KW else "ty" if t[0].isupper() else "fn" if nxt == "(" else None
        else:
            cls = {"com": "com", "str": "st", "num": "nu"}[kind]
        out.append(f'<span class="{cls}">{e}</span>' if cls else e)
        i = m.end()
    out.append(html.escape(src[i:], quote=False))
    return "".join(out)


def hl_toml(src):
    lines = []
    for line in src.split("\n"):
        e = html.escape(line, quote=False)
        if line.strip().startswith("#"):
            lines.append(f'<span class="com">{e}</span>'); continue
        if re.match(r"\s*\[", line) and "=" not in line:
            lines.append(f'<span class="kw">{e}</span>'); continue
        # trailing comment
        com = ""
        m = re.search(r'\s#[^"]*$', line)
        if m:
            com = f'<span class="com">{html.escape(m.group(), quote=False)}</span>'
            line = line[:m.start()]
        parts = re.split(r'("(?:[^"\\]|\\.)*")', line)
        buf = []
        for j, p in enumerate(parts):
            if j % 2:
                buf.append(f'<span class="st">{html.escape(p, quote=False)}</span>')
            else:
                p2 = html.escape(p, quote=False)
                p2 = re.sub(r"^(\s*)([A-Za-z_][\w-]*)(\s*=)", r'\1<span class="ty">\2</span>\3', p2)
                p2 = re.sub(r"([{,]\s*)([A-Za-z_][\w-]*)(\s*=)", r'\1<span class="fn">\2</span>\3', p2)
                p2 = re.sub(r"(=\s*)(\d+)\b", r'\1<span class="nu">\2</span>', p2)
                buf.append(p2)
        lines.append("".join(buf) + com)
    return "\n".join(lines)


def hl_diag(src):
    lines = []
    for line in src.split("\n"):
        e = html.escape(line, quote=False)
        if line.startswith("error"):
            e = re.sub(r"^(error\[E\d+\])", r'<span class="er">\1</span>', e)
            e = f'<span class="dm">{e}</span>'
        elif "= help" in line:
            e = e.replace("= help:", '= <span class="hp">help:</span>')
        elif re.search(r"\^+", line) or re.search(r"-{3,}", line):
            e = re.sub(r"(\^+)", r'<span class="er">\1</span>', e)
            e = re.sub(r"(-{3,})", r'<span class="lb2">\1</span>', e)
            e = f'<span class="lb">{e}</span>' if "^" in line else e
        elif re.match(r"\s*-->", line) or re.match(r"\s*\d*\s*\|", line):
            e = re.sub(r"^(\s*\d*\s*\|)", r'<span class="gut">\1</span>', e)
            e = re.sub(r"^(\s*--&gt;)", r'<span class="gut">\1</span>', e)
        lines.append(e)
    return "\n".join(lines)


LANG_LABEL = {"msl": "msl", "rust": "rust · host", "toml": "toml", "text": "", "diag": "terminal", "sh": "shell", "python": "python · host"}
HIGHLIGHTERS = {"msl": hl_code, "rust": hl_code, "python": hl_python, "toml": hl_toml, "diag": hl_diag}


def render_blocks(content):
    """The code blocks, diagrams and inline code of `content` as the page shows them."""
    store = []

    def keep(s):
        store.append(s)
        return f"\x00{len(store) - 1}\x00"

    def pre_block(m):
        # Extra attributes of the <pre> (data-cli-output: a listing the command line prints) are kept on the block.
        lang, attrs, raw = m.group(1), m.group(2), m.group(3)
        raw = raw.strip("\n")
        # A block may be written with its marks escaped; the highlighters escape it, so it must not arrive escaped.
        raw = re.sub(r"&(?:lt|gt|amp);", lambda mark: html.unescape(mark.group()), raw)
        # data-cli-lines="a-b" (or "a"): the block holds the command's whole output, which the CLI's
        # Book guard holds to the binary; the page shows only those lines, 1-based and inclusive.
        # data-host-lines="a-b" does the same for a host program: the block holds the whole program, which the
        # Book's host tests build and run; the page shows only the lines that are new to the reader.
        sel = re.search(r'data-(?:cli|host)-lines="(\d+)(?:-(\d+))?"', attrs)
        if sel:
            a, b = int(sel.group(1)), int(sel.group(2) or sel.group(1))
            raw = "\n".join(raw.split("\n")[a - 1:b])
        body = HIGHLIGHTERS[lang](raw) if lang in HIGHLIGHTERS else html.escape(raw, quote=False)
        label = LANG_LABEL.get(lang, lang)
        if "data-cli-output" in attrs or "data-host-output" in attrs:
            label = "output"
        lab = f'<span class="lang">{label}</span>' if label else ""
        return keep(f'<div class="code {lang}"{attrs}>{lab}<pre><code>{body}</code></pre></div>')

    content = re.sub(r'<pre data-lang="(\w+)"([^>]*)>(.*?)</pre>', pre_block, content, flags=re.S)
    content = re.sub(r'<pre class="mermaid">(.*?)</pre>', lambda m: keep(f'<div class="diagram"><pre class="mermaid">{m.group(1)}</pre></div>'), content, flags=re.S)

    def code_inline(m):
        raw = html.unescape(m.group(1))
        return f"<code>{html.escape(raw, quote=False)}</code>"

    content = re.sub(r"<code>(.*?)</code>", code_inline, content, flags=re.S)
    return re.sub(r"\x00(\d+)\x00", lambda m: store[int(m.group(1))], content)


@dataclasses.dataclass
class Entry:
    """One line of `order.txt`: a part, or a chapter with its number as shown (`None` for a joined section)."""
    id: str
    label: str | None = None
    page: str = MAIN_PAGE
    title: str = ""
    lead: str = ""
    is_part: bool = False
    appendix: bool = False


def read_order():
    entries, chapter, part, appendix = [], 0, 0, 0
    for line in (HERE / "order.txt").read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("part "):
            pid, title, lead = (field.strip() for field in line[5:].split("|", 2))
            part += 1
            entries.append(Entry(pid, str(part), title=title, lead=lead, is_part=True))
        elif line.startswith("appendix "):
            _, cid, page = line.split()
            entries.append(Entry(cid, "ABCDEFGH"[appendix], page=page, appendix=True))
            appendix += 1
        elif line.startswith("+"):
            entries.append(Entry(line[1:]))
        else:
            chapter += 1
            entries.append(Entry(line, str(chapter)))
    return entries


SECTION = re.compile(r'<section id="([\w-]+)" class="chapter">.*?</section>', re.S)


def git(*words):
    return subprocess.run(["git", "-C", str(ROOT), *words], capture_output=True, text=True, check=False)


def branch_chapters():
    """The chapter files of the writers' branches, read by `git show`: id -> (branch, text).

    A branch may carry another's file as it was when it started from it, so of the branches that hold a file the
    one whose last commit to it is newest wins.
    """
    found = {}
    for branch in PREVIEW_BRANCHES:
        ref = next((r for r in (branch, f"origin/{branch}") if git("rev-parse", "--verify", "--quiet", r).returncode == 0), None)
        if ref is None:
            print(f"warning: no branch {branch}", file=sys.stderr)
            continue
        for path in git("ls-tree", "-r", "--name-only", ref, "docs/book/chapters/").stdout.split():
            if path.endswith(".html"):
                cid = pathlib.PurePath(path).stem
                written = int(git("log", "-1", "--format=%ct", ref, "--", path).stdout or 0)
                if cid not in found or written > found[cid][0]:
                    found[cid] = (written, branch, git("show", f"{ref}:{path}").stdout)
    return {cid: (branch, text) for cid, (_, branch, text) in found.items()}


def same_text(text):
    """`text` with what the build itself rewrites taken out, to tell a rewritten chapter from a moved one."""
    text = re.sub(r'<p class="ch-num">[^<]*</p>', "", text)
    text = re.sub(r'<a class="ch"[^>]*>(.*?)</a>', r"\1", text, flags=re.S)
    return re.sub(r"\s+", " ", re.sub(r"\d+", "#", text)).strip()


BARE = re.compile(r"(?<![\w#/-])([Cc]hapters?)(\s+|&nbsp;)(\d+)((?:(?:\s*,\s*|\s+and\s+|\s+to\s+|\s+or\s+|\s*–\s*)\d+(?!\w|\.\d))*)")
UNREFERENCED = re.compile(r'(<pre\b.*?</pre>|<a class="ch".*?</a>|<p class="ch-num">.*?</p>|<!--.*?-->)', re.S)


def link_old_references(text):
    """Every bare "chapter N" of `text`'s prose, N a number of the old order, written as a reference by id."""

    def anchor(number, shown):
        cid = OLD_NUMBERS.get(int(number))
        return f'<a class="ch" href="#{cid}">{shown}</a>' if cid else shown

    def link(m):
        word, space, first, rest = m.groups()
        if word.lower() == "chapter" and not rest:
            return anchor(first, f"{word}{space}{first}")
        return word + space + anchor(first, first) + re.sub(r"\d+", lambda n: anchor(n.group(), n.group()), rest)

    pieces = UNREFERENCED.split(text)
    return "".join(piece if at % 2 else BARE.sub(link, piece) for at, piece in enumerate(pieces))


PART = re.compile(r'<div class="part" id="([\w-]+)".*?<div class="part-lead">.*?</div>\s*</div>', re.S)
REFERENCE = re.compile(r'<a class="ch" href="#([\w-]+)">(.*?)</a>', re.S)


class Book:
    """The Book as assembled: the entries of the order, and the section of each that has a text."""

    def __init__(self, preview):
        self.entries = read_order()
        self.errors = []
        base = {m.group(1): m.group(0) for m in SECTION.finditer((HERE / "content.html").read_text())}
        files = {path.stem: ("chapters/", path.read_text()) for path in sorted((HERE / "chapters").glob("*.html"))}
        if preview:
            files.update(branch_chapters())
        # `chapters/parts.html` holds the writers' lead of each part; a name with a dot is a piece of a chapter.
        leads = files.pop("parts", ("", ""))[1]
        self.parts = {found.group(1): found.group(0) for found in PART.finditer(leads)}
        files = {cid: found for cid, found in files.items() if "." not in cid}
        ids = [entry.id for entry in self.entries if not entry.is_part]
        self.errors += [f"{cid}: the order does not have this chapter" for cid in {*base, *files} - set(ids)]
        self.errors += [f"{cid}: listed twice in order.txt" for cid in {cid for cid in ids if ids.count(cid) > 1}]
        self.by_id = {entry.id: entry for entry in self.entries if not entry.is_part}
        self.sections, self.new = {}, set()
        for entry in self.by_id.values():
            if entry.id in files:
                text = SECTION.search(files[entry.id][1])
                if text is None or text.group(1) != entry.id:
                    self.errors.append(f'{entry.id}: {files[entry.id][0]} has no <section id="{entry.id}" class="chapter">')
                    continue
                section = text.group(0)
                if entry.id not in base or same_text(section) != same_text(base[entry.id]):
                    self.new.add(entry.id)
                self.sections[entry.id] = self.renumber(entry, section)
            elif entry.id in base:
                self.sections[entry.id] = base[entry.id]

    def renumber(self, entry, section):
        """A file that still carries its old number was moved and not rewritten: its bare references are old numbers."""
        shown = re.search(r'<p class="ch-num">Chapter (\d+)</p>', section)
        if shown and shown.group(1) != entry.label and OLD_NUMBERS.get(int(shown.group(1))) == entry.id:
            return link_old_references(section)
        for piece in UNREFERENCED.split(section)[::2]:
            for bare in BARE.finditer(piece):
                print(f'warning: {entry.id}: bare reference "{bare.group()}"; write it by id', file=sys.stderr)
        return section

    def page_of(self, anchor):
        entry = self.by_id.get(anchor)
        return entry.page if entry else MAIN_PAGE

    def resolve(self, section, entry):
        """`section` with its number, its references' numbers, and links that cross pages."""
        label = f"Appendix {entry.label}" if entry.appendix else f"Chapter {entry.label}"
        number = f'<p class="ch-num">{label}</p>' if entry.label else ""
        section = re.sub(r'<p class="ch-num">[^<]*</p>\n?', number + "\n", section, count=1)

        def reference(m):
            target, text = m.group(1), m.group(2)
            other = self.by_id.get(target)
            while other is not None and other.label is None:
                other = self.entries[self.entries.index(other) - 1]
            if other is None:
                self.errors.append(f"{entry.id}: a reference to `{target}`, which order.txt does not have")
                return text
            kind = "appendix" if other.appendix else "chapter"
            if re.fullmatch(r"\s*\d+\s*", text):
                shown = other.label
            else:
                shown = f"{kind.capitalize() if text.lstrip()[:1].isupper() else kind} {other.label}"
            if target not in self.sections:
                return shown
            return f'<a class="ch" href="#{target}">{shown}</a>'

        section = REFERENCE.sub(reference, section)

        def cross(m):
            page = self.page_of(m.group(1))
            return m.group() if page == entry.page else f'href="{page}#{m.group(1)}"'

        return re.sub(r'href="#([\w-]+)"', cross, section)

    def content_and_nav(self, page):
        """The content and the chapter list of the page `page`."""
        content, rows, part, chapters, parts = [], [], None, 0, []
        prefix = lambda entry: "" if entry.page == page else entry.page
        for entry in self.entries:
            if entry.is_part:
                part = entry
                continue
            if entry.id not in self.sections:
                continue
            if part is not None:
                parts.append(part)
                rows.append(f'<li class="part-row"><a href="{"" if page == MAIN_PAGE else MAIN_PAGE}#{part.id}"><span class="p">Part {part.label}</span><span class="pt">{part.title}</span></a></li>')
                if page == MAIN_PAGE:
                    content.append(self.parts.get(part.id) or f'<div class="part" id="{part.id}" data-part="{part.label}" data-title="{part.title}">\n<div class="part-num">Part {part.label}</div>\n'
                                   f'<div class="part-title">{part.title}</div>\n<div class="part-lead">{html.escape(part.lead, quote=False)}</div>\n</div>')
                part = None
            section = self.sections[entry.id]
            if entry.page == page:
                content.append(self.resolve(section, entry))
            if entry.label is None:
                continue
            chapters += not entry.appendix
            title = re.search(r"<h2>(.*?)</h2>", section, re.S).group(1)
            badge = ' <span class="new">new</span>' if entry.id in self.new else ""
            target = f' data-target="{entry.id}"' if entry.page == page else ""
            rows.append(f'<li><a href="{prefix(entry)}#{entry.id}"{target}><span class="n">{entry.label}</span><span class="t">{title}{badge}</span></a></li>')
        return "\n\n".join(content), "\n".join(rows), chapters, parts

    def write(self, out):
        """Writes each page into `out`; `False` when the Book has an error (nothing is written then)."""
        template = (HERE / "template.html").read_text()
        pages = {}
        for page in [MAIN_PAGE, *sorted({entry.page for entry in self.entries} - {MAIN_PAGE})]:
            content, nav, chapters, parts = self.content_and_nav(page)
            text = render_blocks(content)
            listed = "".join(f"<span>Part {part.label}: {part.title}</span>" for part in parts)
            filled = (template.replace("{{NAV}}", nav).replace("{{CHAPTERS}}", str(chapters)).replace("{{PARTS}}", str(len(parts)))
                      .replace("{{PARTLIST}}", listed).replace("{{CONTENT}}", text))
            if page != MAIN_PAGE:
                filled = filled.replace('href="#welcome"', f'href="{MAIN_PAGE}#welcome"')
            pages[page] = filled
        if self.errors:
            for error in dict.fromkeys(self.errors):
                print(f"error: {error}", file=sys.stderr)
            return False
        out.mkdir(parents=True, exist_ok=True)
        for page, text in pages.items():
            (out / page).write_text(text)
            print(out / page, len(text))
        if self.new:
            print("new:", " ".join(entry.id for entry in self.entries if entry.id in self.new))
        return True


def main(arguments):
    """`--preview <dir>`; any other argument is the caller's (the MkDocs hook runs this file with its own)."""
    preview = "--preview" in arguments
    out = HERE
    if preview:
        at = arguments.index("--preview")
        if at + 1 >= len(arguments):
            sys.exit("usage: build.py [--preview <out dir>]")
        out = pathlib.Path(arguments[at + 1]).resolve()
    if not Book(preview).write(out):
        sys.exit(1)


if __name__ == "__main__":
    main(sys.argv[1:])
