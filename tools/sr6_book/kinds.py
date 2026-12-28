"""What each kind of entry looks like in the books, and the fields it becomes.

Tables are found by their printed title and column headings, prose entries by the pages of their
chapter. Nothing here may name an item of the books: this file is public, the books are not.
Field meanings: docs/parity/sr6-data.md.
"""

import re
import traceback
import unicodedata

import layout
import values as v

RANGES = ["close", "near", "medium", "far", "extreme"]
ATTRIBUTES = {
    "body": "bod", "agility": "agi", "reaction": "rea", "strength": "str", "willpower": "wil",
    "logic": "log", "intuition": "int", "charisma": "cha", "edge": "edg", "magic": "mag",
    "resonance": "res",
}  # fmt: skip
SHORT = {
    "B": "bod", "A": "agi", "R": "rea", "S": "str", "W": "wil", "L": "log", "I": "int",
    "C": "cha", "M": "mag", "ESS": "ess", "BOD": "bod", "AGI": "agi", "REA": "rea", "STR": "str",
    "WIL": "wil", "LOG": "log", "INT": "int", "CHA": "cha", "EDG": "edg",
}  # fmt: skip


def slug(text):
    return re.sub(r"[^\w]+", "-", text.lower().replace("’", "").replace("'", "")).strip("-_")


class Book:
    """One PDF: its tables and entries, plus what could not be read."""

    def __init__(self, pages, source):
        self.pages, self.source = pages, source
        self.items, self.problems, self.notes = [], [], []
        self._tables, self._entries = {}, {}
        self.left_out = []  # names of rows that are no entry on purpose; a note says why
        self.core = []  # entries of the core book, for the books that repeat some
        self.aliases = {}  # names the book spells in two ways, from the corrections folder

    def page(self, printed):
        return self.pages[printed]  # the cover is page 0 of the list and has no number

    def tables(self, first, last=None, title=None, needs=()):
        found = []
        for n in range(first, (last or first) + 1):
            if n not in self._tables:
                self._tables[n] = layout.find_tables(self.page(n))
            for t in self._tables[n]:
                if title and not re.search(title, t.title, re.I):
                    continue
                if set(needs) <= set(t.labels):
                    found.append(t)
        return found

    def table(self, printed, title, needs=()):
        found = self.tables(printed, printed, title, needs)
        if len(found) != 1:
            self.problem(f"p. {printed}: {len(found)} tables titled {title!r}, expected 1")
        return found[0] if found else layout.Table(0, "", [])

    def entries(self, first, last):
        key = (first, last)
        if key not in self._entries:
            self._entries[key] = layout.read_entries(self.pages[first : last + 1])
        return self._entries[key]

    def section(self, first, last, start, stop=None):
        """Entries below the heading `start` up to the heading `stop` (both patterns)."""
        out, on = [], False
        for e in self.entries(first, last):
            if stop and on and re.fullmatch(stop, e.name, re.I):
                stop = None
                break
            if on:
                out.append(e)
            if re.fullmatch(start, e.name, re.I):
                on = True
        if not on:
            self.problem(f"p. {first}-{last}: no heading matches {start!r}")
        elif stop:
            self.problem(f"p. {first}-{last}: {start!r} doesn't end at {stop!r}")
        return out

    def problem(self, text):
        self.problems.append(f"{self.source} {text}")

    def note(self, text):
        self.notes.append(f"{self.source} {text}")

    def add(self, kind, name, page, category="", **fields):
        name = re.sub(r"\s+", " ", name).strip()
        fields.pop("name", None)
        item = {
            "kind": kind,
            "id": f"{self.source}-{slug(kind)}-{slug(name)}".lower(),
            "name": name,
            "category": category,
            "source": self.source,
            "page": self.pages[page - 1].printed,
        }
        item |= {k: x for k, x in fields.items() if x is not None}
        self.items.append(item)
        return item

    def add_itself(self, name, page):
        """The book in the list that a table chooses from."""
        self.add("books/books", name, page, code=self.source)["source"] = ""

    def read(self, where, reader, text):
        """Apply a reader of values.py; what it can't read is reported and kept as text."""
        try:
            return reader(text)
        except v.Unreadable as e:
            self.problem(f"{where}: {e}")
            return {"unreadable": [str(e)]}


def title_case(text):
    small = {"and", "of", "the", "with"}
    words = re.split(r"([ /()-])", text.lower())
    words = [w.upper() if w in ("vtol", "vstol", "id", "rfid") else w for w in words]
    return "".join(w if w in small and i else w[:1].upper() + w[1:] for i, w in enumerate(words))


def merge(*parts):
    out, bad = {}, []
    for p in parts:
        bad += p.pop("unreadable", [])
        out |= p
    if bad:
        out["unreadable"] = bad
    return out


PROSE = {"effectInProse": True}


def plain(name):
    """For matching the same name in two tables: no accents, no plural, no case."""
    t = unicodedata.normalize("NFD", name.lower())
    return "".join(c for c in t if c.isalnum()).rstrip("s")


def shared(book, where, row, note_missing_sign=True):
    """Price, availability, capacity and Essence, which most item tables have."""
    fields = {}
    for label, cell in row.items():
        if label.startswith("COST") and "MULTIPLIER" not in label:
            fields = merge(fields, book.read(f"{where} cost", v.cost, cell))
            if note_missing_sign and "¥" not in cell and re.search(r"\d", cell):
                book.note(f"{where}: price printed without a nuyen sign: {cell!r}")
        elif label in ("AVAIL", "AVAILABILITY"):
            fields = merge(fields, book.read(f"{where} availability", v.availability, cell))
        elif label == "CAPACITY":
            fields = merge(fields, book.read(f"{where} capacity", v.capacity, cell))
        elif label in ("ESSENCE", "ESS"):
            fields = merge(fields, book.read(f"{where} essence", v.essence, cell))
        elif label == "DEVICE RATING" and cell not in v.NONE and not cell.startswith("—"):
            fields = merge(fields, {"deviceRating": v.number(cell)})
        elif label == "DEFENSE RATING":
            fields = merge(fields, {"defenseRating": v.number(cell)})
        elif label == "RATING":
            if cell not in v.NONE:
                m = re.fullmatch(r"(\d+)\s*[–-]\s*(\d+)", cell)
                if m:
                    fields |= {"minrating": m[1], "rating": m[2]}
                else:
                    book.problem(f"{where} rating: {cell!r}")
    if re.search("force", " ".join(row.values()), re.I):
        fields["ratingIs"] = "force"
    return fields


def labelled_list(book, e, kind, category):
    names = [n for n in e.labels()]
    if not names:
        book.problem(f"p. {e.page - 1} {e.name}: no entries")
    for n in names:
        book.add(kind, n, e.page, category, **PROSE)


def run(book, step):
    try:
        step(book)
    except (KeyError, IndexError, v.Unreadable, ValueError, AttributeError, TypeError) as e:
        line = traceback.extract_tb(e.__traceback__)[-1].lineno
        book.problem(f"{step.__name__}: stopped: {type(e).__name__} {e} (line {line})")
