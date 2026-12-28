"""A PDF as lines with their fonts, in the order in which the book is read."""

import html
import re
import subprocess
from collections import Counter
from dataclasses import dataclass

ZOOM = 3
# Shops print the buyer's name and order number on every page. Neither is ever kept.
BUYER = re.compile(r"\border\s*#\s*\d+", re.I)


@dataclass(frozen=True)
class Style:
    size: int
    family: str
    color: str

    @property
    def stem(self):
        """The family without its cut: Garamond-Bold and Garamond-Italic are both Garamond."""
        return re.split(r"[-,]", self.family)[0]

    @property
    def bold(self):
        return bool(re.search(r"bold|black|heavy|-bd|-sb|demi", self.family, re.I))


@dataclass
class Line:
    page: int  # of the PDF, from 0
    x: int
    y: int
    parts: list  # of (Style, text)

    @property
    def style(self):
        return self.parts[0][0]

    @property
    def text(self):
        return "".join(t for _, t in self.parts)

    def uniform(self):
        return all(s == self.style or not t.strip() for s, t in self.parts)


# Words that end like the beginning of a word that was torn apart after a ligature.
WHOLE = {"off", "staff", "stuff", "cliff", "stiff", "bluff", "buff", "cuff", "puff", "sniff", "tariff", "sheriff", "sci-fi", "wi-fi", "hi-fi", "fluff", "handcuff", "scruff", "takeoff", "layoff", "payoff", "standoff", "cutoff", "gruff", "riff", "whiff", "skiff", "plaintiff", "scoff", "rebuff", "playoff", "knockoff", "sendoff", "castoff", "turnoff", "dropoff"}


def mended(text):
    """Some PDFs have a space after a ligature: "effi cient", "Th e"."""

    def join(m):
        return m[0] if m[1].lower() in WHOLE else m[1] + m[2]

    text = re.sub(r"\bTh +([a-z])", r"Th\1", text)
    text = re.sub(r"\b([Aa]ft) +(er)", r"\1\2", text)
    return re.sub(r"(?<![\w-])([\w-]*(?:ffi|ffl|ff|fi|fl)) +([a-z]+)", join, text)


# What stands above the numbers of a vehicle or a critter. Some books set it like a heading.
COLUMNS = set("handl handling accel speed pilot bod body arm armor sens sensor avail cost structure b a r s c i l w edg ess m init ip".split())


def titles_of_numbers(text):
    """Whether a line is the first row of a table of numbers: "Handl Accel Speed", "B A R S"."""
    words = re.findall(r"[a-z]+", text.lower())
    return len(words) >= 5 and sum(w in COLUMNS for w in words) * 4 >= len(words) * 3


def norm(text):
    return re.sub(r"[^a-z0-9+]+", "", text.lower())


def xml_of(pdf):
    out = subprocess.run(
        ["pdftohtml", "-xml", "-i", "-stdout", "-zoom", str(ZOOM), str(pdf)],
        capture_output=True,
        check=True,
    )
    return out.stdout.decode("utf-8", "replace")


FONT = re.compile(r'<fontspec id="(\d+)" size="(-?\d+)" family="([^"]*)" color="([^"]*)"')
TEXT = re.compile(
    r'<text top="(-?\d+)" left="(-?\d+)" width="(-?\d+)" height="(-?\d+)" font="(\d+)">(.*?)</text>',
    re.S,
)


def parse(xml):
    """The pages of a PDF, each a list of lines, without what is repeated on all of them."""
    fonts, pages = {}, []
    for number, chunk in enumerate(re.split(r"<page ", xml)[1:]):
        for m in FONT.finditer(chunk):
            family = html.unescape(re.sub(r"^[A-Z]{6}\+", "", m[3]))
            fonts[m[1]] = Style(int(m[2]), family, m[4])
        lines, end = [], 0
        for m in TEXT.finditer(chunk):
            top, left, width, height = (int(m[i]) for i in range(1, 5))
            text = html.unescape(re.sub(r"<[^>]+>", "", m[6])).replace("\xa0", " ").replace("\xad", "")
            text = mended(text)
            if not text.strip():
                continue
            style = fonts[m[5]]
            if lines and abs(lines[-1].y - top) < height * 0.5 and -5 <= left - end < 40:
                lines[-1].parts.append((style, text))
            else:
                lines.append(Line(number, left, top, [(style, text)]))
            end = left + width
        pages.append(lines)
    return pages


class Book:
    def __init__(self, pages):
        self.offset = self._offset(pages)
        self.pages = [[l for l in p if not BUYER.search(l.text)] for p in pages]
        self.pages = self._without_furniture(self.pages, self.offset)
        self.lines = [l for p in self.pages for l in p]
        self.start = []
        at = 0
        for p in self.pages:
            self.start.append(at)
            at += len(p)
        self.start.append(at)
        weight = Counter()
        for l in self.lines:
            for style, text in l.parts:
                weight[style] += len(text)
        self.body = weight.most_common(1)[0][0] if weight else Style(0, "", "")
        self.boxes = self._boxes()
        self.boxes |= {id(l) for l in self._cells() if not self._has_text(l)}
        self.words = Counter(re.findall(r"[a-z]+(?:-[a-z]+)*", " ".join(l.text for l in self.lines).lower()))

    @staticmethod
    def _offset(pages):
        """How far the count of the PDF is ahead of the printed numbers."""
        found = Counter()
        for i, page in enumerate(pages):
            for l in page:
                if re.fullmatch(r"\s*\d{1,3}\s*", l.text) and -8 <= i - int(l.text) <= 8:
                    found[i - int(l.text)] += 1
        return found.most_common(1)[0][0] if found else None

    @staticmethod
    def _without_furniture(pages, offset):
        """Drops page numbers and running titles: the same words at the same height on many pages."""

        def key(l):
            return re.sub(r"\d+", "", l.text).strip().lower(), l.y // 12

        seen = Counter(k for p in pages for k in {key(l) for l in p})
        many = max(4, len(pages) // 40)
        return [
            [l for l in p if l.text.strip() != str(i - (offset or 0)) and (seen[key(l)] < many or not key(l)[0])]
            for i, p in enumerate(pages)
        ]

    def _boxes(self):
        """Lines of examples and stories: running text, but in another font than the body."""
        out, run = set(), []
        for line in [*self.lines, None]:
            if line and run and line.style == run[-1].style and line.page == run[-1].page and 0 < line.y - run[-1].y < line.style.size * 1.7:
                run.append(line)
                continue
            if len(run) > 3 and run[0].style.stem != self.body.stem and sum(len(l.text) for l in run) > 25 * len(run):
                out.update(map(id, run))
            run = [line]
        return out

    def _cells(self):
        """Lines with a neighbour in the same row: a table. The columns of a page are farther apart."""
        out = {}
        for page in self.pages:
            others = sorted((l for l in page if not self.prose(l)), key=lambda l: l.y)
            for i, a in enumerate(others):
                for b in others[i + 1 :]:
                    if b.y - a.y >= 10:
                        break
                    if 0 < abs(b.x - a.x) < 550:
                        out |= {id(a): a, id(b): b}
        return out.values()

    def _has_text(self, line):
        """Whether running text begins right below it: then it is a heading that has another one beside it."""
        return any(
            self.prose(l) and 0 < l.y - line.y < line.style.size * 2.5 and -20 < l.x - line.x < 70
            for l in self.pages[line.page]
        )

    def prose(self, line):
        """A line of running text: in the family of the body, and about its size."""
        first = next((s for s, t in line.parts if t.strip()), line.style)
        styles = [s for s, t in line.parts if t.strip()]
        near = [s for s in styles if s.stem == self.body.stem and abs(s.size - self.body.size) <= 2]
        return first in near or len(near) * 2 > len(styles)

    def heading(self, line):
        """A line of its own that isn't in the body's font. Cells of tables are smaller than the body."""
        style = line.style
        if not line.uniform() or len(line.text) > 90 or id(line) in self.boxes:
            return False
        if style.stem == self.body.stem:
            return style.size > self.body.size + 2 or (style.bold and not self.body.bold and style.size >= self.body.size)
        return style.size >= self.body.size
