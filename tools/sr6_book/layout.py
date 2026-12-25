"""Turn a PDF into positioned text fragments, and fragments into tables and entries.

Everything here works on the XML that poppler's `pdftohtml -xml` prints, because that names the
font of every fragment: the books set table headings, table cells, entry headings and prose in
fonts of their own, so the font says what a fragment is.
"""

import html
import re
import subprocess
from dataclasses import dataclass, field

ZOOM = 3
LINE = 9.5  # lines of one cell are 9 pt apart, rows at least 9.6 pt


@dataclass
class Fragment:
    page: int  # page of the PDF, from 1
    x0: float
    x1: float
    y0: float
    y1: float
    markup: str  # with <b> and <i>
    size: float
    family: str
    color: str
    used: str = ""  # who read it, or why it is ignored

    @property
    def text(self):
        return clean(self.markup)

    @property
    def cx(self):
        return (self.x0 + self.x1) / 2

    @property
    def cy(self):
        return (self.y0 + self.y1) / 2

    @property
    def accent(self):
        """Printed in the book's own colour rather than black or white."""
        r, g, b = (int(self.color[i : i + 2], 16) for i in (1, 3, 5))
        return max(r, g, b) - min(r, g, b) > 40

    @property
    def bold(self):
        return self.markup.lstrip().startswith("<b>")

    @property
    def role(self):
        if self.family.startswith("Amplitude"):
            if self.size < 8.5:
                return "head" if self.accent and self.bold else "cell"
            return "box"
        if self.family.startswith("Njord"):
            if self.accent and 12.5 <= self.size < 14.5:
                return "title"
            if self.accent and self.size < 10 and 40 < self.x0 < 575 and self.y0 < 725:
                return "subtitle"  # e.g. the keywords of a spell, the cost of a lifestyle
            if self.accent or self.color == "#ffffff":
                return "page"  # running heads, page numbers, sidebar
            return "entry" if self.size < 14.5 else "section"
        if self.family.startswith(("Sabon", "Symbol")):
            return "prose"
        return "other"


def clean(markup):
    text = html.unescape(re.sub(r"</?[^>]+>", "", markup))
    return re.sub(r"\s+", " ", text.replace("\u00ad", "").replace("\u200b", "")).strip()


@dataclass
class Page:
    number: int
    width: float
    height: float
    fragments: list
    gutter: float  # x between the two text columns

    @property
    def printed(self):
        """The page number printed on the page; the PDF's own count is one ahead in every book."""
        numbers = [f.text for f in self.fragments if f.role == "page" and re.fullmatch(r"\d{1,3}", f.text)]
        return numbers[0] if len(numbers) == 1 else str(self.number - 1)


def read_pdf(path):
    out = subprocess.run(
        ["pdftohtml", "-xml", "-i", "-stdout", "-zoom", str(ZOOM), str(path)],
        check=True,
        capture_output=True,
    )
    return parse_xml(out.stdout.decode("utf-8", "replace"))


def parse_xml(xml):
    fonts, pages = {}, []
    for chunk in re.split(r"<page (?=number)", xml)[1:]:
        head = dict(re.findall(r'(\w+)="([^"]*)"', chunk[: chunk.index(">")]))
        for m in re.finditer(r"<fontspec ([^>]*)/>", chunk):
            a = dict(re.findall(r'(\w+)="([^"]*)"', m[1]))
            fonts[a["id"]] = (int(a["size"]) / ZOOM, a["family"].split("+")[-1], a["color"])
        number, frags, seen = int(head["number"]), [], set()
        for m in re.finditer(r"<text ([^>]*)>(.*?)</text>", chunk, re.S):
            a = dict(re.findall(r'(\w+)="([^"]*)"', m[1]))
            x, y, w, h = (int(a[k]) / ZOOM for k in ("left", "top", "width", "height"))
            if not clean(m[2]) or (x, y, m[2]) in seen:
                continue
            seen.add((x, y, m[2]))
            size, family, color = fonts[a["font"]]
            frags.append(Fragment(number, x, x + w, y, y + h, m[2], size, family, color))
        width = int(head["width"]) / ZOOM
        # Odd printed pages carry the sidebar on the right, even ones on the left.
        left_bar = any(f.role == "page" and f.x1 < 40 for f in frags)
        pages.append(Page(number, width, int(head["height"]) / ZOOM, frags, 326.5 if left_bar else 290.5))
    return pages


# -- Tables --


class Row(dict):
    """Cell text by column label; the key "" holds a line that runs across the table."""

    indented = False  # belongs to the row above it that is not indented


@dataclass
class Table:
    page: int
    title: str
    columns: list  # [(label, x0, x1)]
    rows: list = field(default_factory=list)  # [Row]
    y0: float = 0
    x0: float = 0
    lines: list = field(default_factory=list)  # every body fragment, for tables that are stat blocks

    @property
    def labels(self):
        return [c[0] for c in self.columns]


def overlaps(a0, a1, b0, b1, slack=0.0):
    return a0 < b1 - slack and b0 < a1 - slack


def group_lines(frags, gap):
    """Group fragments whose vertical neighbours are at most `gap` apart."""
    groups = []
    for f in sorted(frags, key=lambda f: (f.y0, f.x0)):
        if groups and f.y0 - groups[-1][-1].y0 <= gap:
            groups[-1].append(f)
        else:
            groups.append([f])
    return groups


def header_columns(heads):
    """Column labels from header fragments, which may take several lines or span columns."""
    clusters = []
    for f in sorted(heads, key=lambda f: -f.y0):
        under = [c for c in clusters if overlaps(f.x0, f.x1, c["x0"], c["x1"], 0.5)]
        if len(under) == 1:
            c = under[0]
            c["text"] = f"{f.text} {c['text']}"
            c["x0"], c["x1"] = min(c["x0"], f.x0), max(c["x1"], f.x1)
        elif under:
            for c in under:
                c["text"] = f"{f.text} {c['text']}"
        else:
            clusters.append({"text": f.text, "x0": f.x0, "x1": f.x1})
    clusters.sort(key=lambda c: c["x0"])
    return [(c["text"], c["x0"], c["x1"]) for c in clusters]


def find_tables(page):
    for f in page.fragments:
        if f.used.startswith("table"):
            f.used = ""  # read again from the start
    titles = [f for f in page.fragments if f.role == "title"]
    heads = [f for f in page.fragments if f.role == "head"] + bold_heads(page, titles)
    tables = []
    for block in header_blocks(page, heads, titles):
        columns = header_columns(block)
        x0, x1 = columns[0][1], columns[-1][2]
        t = Table(page.number, "", columns, y0=max(f.y1 for f in block), x0=x0)
        t.heads, t.top = block, min(f.y0 for f in block)
        t.lo, t.hi = 0.0, page.width
        tables.append(t)
        if x1 <= page.gutter + 4:
            t.hi = page.gutter + 4
        elif x0 >= page.gutter - 4:
            t.lo = page.gutter - 4
    for t in tables:
        if t.hi - t.lo < page.width and body_crosses_gutter(page, t, tables):
            t.lo, t.hi = 0.0, page.width
    tables = [half for t in tables for half in halves(t)]
    for t in tables:
        above = [
            f for f in titles
            if f.y0 < t.top and overlaps(f.x0, f.x1, t.columns[0][1] - 60, t.columns[-1][2] + 60)
        ]
        if above:
            last = max(above, key=lambda f: f.y0)
            line = [f for f in above if last.y0 - f.y0 < 20]
            t.title = " ".join(f.text for f in sorted(line, key=lambda f: (round(f.y0), f.x0)))
    for t in tables:
        fill_table(page, t, tables, titles)
        for f in t.heads:
            f.used = "table head"
    return tables


def bold_heads(page, titles):
    """A few tables have a black bold header line instead of a coloured one."""
    out = []
    for t in titles:
        below = [f for f in page.fragments if f.role in ("head", "cell") and 0 < f.y0 - t.y0 < 30]
        if not below:
            continue
        top = min(f.y0 for f in below)
        line = [f for f in below if f.y0 - top < 2]
        if len(line) > 2 and all(f.role == "cell" and f.markup.strip().endswith("</b>") for f in line):
            out += line
    return out


def halves(t):
    """A table printed as two columns of rows repeats its labels: read it as two tables."""
    n = len(t.columns) // 2
    if len(t.columns) % 2 or t.labels[:n] != t.labels[n:]:
        return [t]
    cut = (t.columns[n - 1][2] + t.columns[n][1]) / 2
    out = []
    for columns, lo, hi in ((t.columns[:n], t.lo, cut), (t.columns[n:], cut, t.hi)):
        half = Table(t.page, "", columns, y0=t.y0, x0=columns[0][1])
        half.heads, half.top, half.lo, half.hi = t.heads, t.top, lo, hi
        out.append(half)
    return out


def middle(frags):
    return (min(f.y0 for f in frags) + max(f.y1 for f in frags)) / 2


def header_blocks(page, heads, titles):
    """Header fragments of each table. Two tables may stand side by side."""
    blocks = []
    for group in group_lines(heads, 8.5):
        left = [f for f in group if f.x1 <= page.gutter + 4]
        right = [f for f in group if f.x0 >= page.gutter - 4]
        if not left or not right or len(left) + len(right) < len(group):
            blocks.append(group)
            continue
        above = [t for t in titles if 0 < group[0].y0 - t.y0 < 60]
        if above:
            in_left = [t for t in above if t.x1 <= page.gutter + 4]
            in_right = [t for t in above if t.x0 >= page.gutter - 4]
            split = bool(in_left and in_right)
            if len(in_left + in_right) == len(above) and not split:
                # A table as wide as the page has no prose beside its title.
                top = min(t.y0 for t in above)
                split = any(
                    f.role in ("prose", "entry", "section")
                    and top <= f.y0 <= group[0].y1
                    and (f.x0 >= page.gutter - 6 if in_left else f.x1 <= page.gutter + 6)
                    for f in page.fragments
                )
        else:
            shared = {f.text for f in left} & {f.text for f in right}
            split = len(shared) > 1 or abs(middle(left) - middle(right)) > 2
        if split:
            blocks += group_lines(left, 8.5) + group_lines(right, 8.5)
        else:
            blocks.append(group)
    return blocks


def body_crosses_gutter(page, t, tables):
    end = min((u.top for u in tables if u.top > t.top + 12), default=page.height)
    return any(
        f.role == "cell" and t.y0 - 1 < f.y0 < end and f.x0 < page.gutter - 8 and f.x1 > page.gutter + 8
        and f.y0 - t.y0 < 40
        for f in page.fragments
    )


def fill_table(page, t, tables, titles):
    ends = [u.top for u in tables if u is not t and u.top > t.top and overlaps(u.lo, u.hi, t.lo, t.hi, 10)]
    ends += [f.y0 for f in titles if f.y0 > t.top and f.x0 >= t.lo - 1 and f.x1 <= t.hi + 1]
    end = min(ends, default=page.height + 50)
    body = [
        f for f in page.fragments
        if f.role == "cell" and t.top < f.y0 < end - 1 and f.x0 >= t.lo - 1 and f.x1 <= t.hi + 1
        and not f.used
    ]
    t.lines = body
    first = t.columns[0]
    if any(f.x1 < first[1] - 1 and not is_span(f, t, []) for f in body):
        t.columns = [("NAME", min(f.x0 for f in body), first[1] - 1)] + t.columns
    cells, spans = {}, []
    for f in sorted(body, key=lambda f: (f.y0, f.x0)):
        f.used = "table"
        if is_span(f, t, spans):
            spans.append(f)
            continue
        hit = [i for i, c in enumerate(t.columns) if overlaps(f.x0, f.x1, c[1], c[2], 1)]
        i = hit[0] if hit else min(
            range(len(t.columns)), key=lambda i: abs((t.columns[i][1] + t.columns[i][2]) / 2 - f.cx)
        )
        cells.setdefault(i, []).append(f)
    names = cells.get(0, [])
    left = min((f.x0 for f in names), default=0)
    middles = sorted(f.cx for f in names) or [0]
    centred = sum(abs(f.cx - middles[len(middles) // 2]) < 1.5 for f in names)
    aligned = sum(abs(f.x0 - left) < 1 for f in names) >= max(2, centred)
    placed = []  # (centre, column, text, fragments)
    for i, frags in cells.items():
        for g in group_lines(frags, LINE):
            y = (min(f.y0 for f in g) + max(f.y1 for f in g)) / 2
            placed.append((y, i, join_lines(g), g))
    for g in group_lines(spans, LINE):
        placed.append(((g[0].y0 + g[-1].y1) / 2, -1, join_lines(g), g))
    placed.sort(key=lambda p: p[0])
    rows = []
    for y, i, text, g in placed:
        if not (rows and i != -1 and -1 not in rows[-1][1] and i not in rows[-1][1] and y - rows[-1][0] < 4.5):
            rows.append((y, {}, []))
        rows[-1][1][i] = text
        if i == 0:
            spaces = len(g[0].markup) - len(g[0].markup.lstrip())
            rows[-1][2].append(spaces > 1 or (aligned and 3 < g[0].x0 - left < 14))
    for _, cells_of_row, indented in rows:
        row = Row({"" if i == -1 else t.columns[i][0]: v for i, v in sorted(cells_of_row.items())})
        row.indented = any(indented)
        t.rows.append(row)


def is_span(f, t, spans):
    """Whether a fragment is a line across the table rather than one cell."""
    markup = f.markup.strip()
    if markup.startswith("<b>") and clean(markup.split("</b>", 1)[-1]) and ":" in f.text:
        return True
    if any(abs(f.x0 - s.x0) < 3 and 0 < f.y0 - s.y0 <= LINE for s in spans):
        return True
    return sum(overlaps(f.x0, f.x1, c[1], c[2], 1) for c in t.columns) > 1


def join_lines(frags):
    """Join the lines of a cell, closing words split by a hyphen at the end of a line."""
    out = ""
    for f in sorted(frags, key=lambda f: (round(f.y0), f.x0)):
        if out.endswith("-") and out[-2:-1].isalpha() and f.text[:1].islower():
            out = out[:-1] + f.text
        elif re.search(r"\w-$", out) and f.text[:1].isalnum():
            out += f.text  # a double name broken at its hyphen
        else:
            out = f"{out} {f.text}".strip()
    return out


# -- Entries: a heading, the prose under it, and any small table inside --


@dataclass
class Entry:
    page: int
    name: str
    level: float  # size of the heading font
    path: tuple = ()  # larger headings above it
    lines: list = field(default_factory=list)  # (markup, starts a paragraph), one per printed line
    tables: list = field(default_factory=list)
    subtitles: list = field(default_factory=list)

    def paragraphs(self):
        """Printed lines joined; indents, space above, bullets and bold labels start a new paragraph."""
        out, bullet = [], False
        for line, indented in self.lines:
            text = clean(line)
            if text == "•":
                bullet = True
                continue
            if text.startswith("•"):
                bullet, line = True, line.replace("•", "", 1)
            if indented or bullet or not out or LABEL.match(line.strip()):
                out.append(line.strip())
            else:
                out[-1] = join_markup(out[-1], line.strip())
            bullet = False
        return out

    def labels(self):
        """Text after each label such as `Cost:`, by label."""
        found = {}
        for p in self.paragraphs():
            m = LABEL.match(p)
            if m:
                found.setdefault(clean(m[1]).rstrip(": "), clean(p[m.end() :]))
        return found


LABEL = re.compile(r"((?:<i>)?<b>(?:<i>)?[^<:]{2,40}(?::\s*(?:</i>)?</b>(?:</i>)?|(?:</i>)?</b>(?:</i>)?\s*:))")


def join_markup(a, b):
    plain = re.sub(r"(</?[bi]>)+$", "", a)
    if plain.endswith("-") and plain[-2:-1].isalpha() and clean(b)[:1].islower():
        return plain[:-1] + a[len(plain) :] + b
    return f"{a} {b}"


def read_entries(pages, roles=("prose",)):
    """All headings of the pages in reading order, with what stands under each."""
    entries, stack = [], []
    last, before = None, 0
    for page in pages:
        tables = find_tables(page)
        items = []
        for f in page.fragments:
            if f.role in ("entry", "section", "subtitle") or f.role in roles:
                side = 0 if f.x0 < page.gutter - 6 else 1
                items.append((side, f.y0, f.x0, f))
        for t in tables:
            wide = t.columns[0][1] < page.gutter < t.columns[-1][2]
            side = 0 if t.x0 < page.gutter - 6 or wide else 1
            items.append((side, t.top, t.x0, t))
        items.sort(key=lambda i: i[:3])
        for side, y, _, item in lines_in_order(items):
            if isinstance(item, Table):
                if entries:
                    entries[-1].tables.append(item)
                last = None
                continue
            f = item
            if f.role == "subtitle":
                f.used = "subtitle"
                follows = last and last[0] == (page.number, side, "subtitle") and 0 < y - last[1] < 14
                if entries and follows:
                    entries[-1].subtitles[-1] += f" {f.text}"
                elif entries:
                    entries[-1].subtitles.append(f.text)
                last = ((page.number, side, "subtitle"), y)
            elif f.role in ("entry", "section"):
                f.used = "heading"
                same = last and last[0] == (page.number, side, f.size) and 0 <= y - last[1] < 19
                if same:
                    entries[-1].name = f"{entries[-1].name} {f.text}"
                    stack[-1] = (f.size, entries[-1].name)
                else:
                    while stack and stack[-1][0] <= f.size:
                        stack.pop()
                    entries.append(Entry(page.number, f.text, f.size, tuple(s[1] for s in stack)))
                    stack.append((f.size, f.text))
                last = ((page.number, side, f.size), y)
            else:
                f.used = "prose"
                gap = last and last[0] == (page.number, side, "prose") and y - last[1] > 13.3
                last = ((page.number, side, "prose"), y)
                base = page.gutter + (4.2 if side else -236.5)
                indent = f.x0 - base
                outdent = 20 < before < 60 and before - indent > 9  # the text after a bulleted line
                if entries:
                    entries[-1].lines.append((f.markup, bool(gap or outdent) or 10 < indent - before < 17 and before < 60))
                before = indent if f.text != "•" else 99
    return entries


def lines_in_order(items):
    """Sort fragments of one printed line by x even when their tops differ by a point or two."""
    out, i = [], 0
    while i < len(items):
        j = i + 1
        while j < len(items) and items[j][0] == items[i][0] and items[j][1] - items[i][1] < 4:
            j += 1
        out += sorted(items[i:j], key=lambda t: t[2])
        i = j
    return out
