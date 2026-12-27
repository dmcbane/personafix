"""The chapters that only one printing of the core book has: its city. See kinds.py.

Each city is a source of its own, so a group can play without it. The rest of the book is the same
in all of them and comes from the printing that extract.py reads as the core book.
"""

import dataclasses
import re
from dataclasses import dataclass

from kinds import PROSE, Book
from layout import clean

# Berlin's chapter prints most prices without the bold label that the other books have.
PRICE = re.compile(
    r"\b(?P<label>Cost|Bonus):\s*(?P<n>\d+)(?: or (?P<other>\d+))?(?P<unit>\s*(?:Karma|Points)\b)?"
    r"(?P<each>\s*(?:/|per )\s*level)?(?:\s*\(max(?:imum)? level (?P<most>\d+)\))?"
)


@dataclass(frozen=True)
class City:
    source: str
    name: str
    files: tuple  # the first of them that is there
    qualities: tuple  # printed pages
    stop: str = ""  # heading after the last quality


CITIES = (
    City("HKG", "Hong Kong", ("Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Hong_Kong.pdf",), (329, 330), r"Guanxi:"),
    City("BER", "Berlin", ("Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Berlin.pdf", "CAT28000B_SR6_Berlin_Edition.pdf"), (330, 331)),
    City("SEA", "Seattle", ("CAT28000S_SR6_Core_City_Edition_Seattle.pdf",), (327, 328)),
)  # fmt: skip
SOURCES = frozenset(c.source for c in CITIES)
BY_SOURCE = {c.source: c for c in CITIES}


def path(folder, city):
    """The PDF with this city, if the user has it."""
    return next((folder / f for f in city.files if (folder / f).is_file()), None)


def book(pages, city):
    """Only the pages of the city; the others are left empty."""
    first, last = city.qualities
    own = [p if first <= i <= last else dataclasses.replace(p, fragments=[]) for i, p in enumerate(pages)]
    return Book(own, city.source)


def itself(book):
    """The city in the list of books that a table chooses from."""
    book.add("books/books", f"City Edition: {BY_SOURCE[book.source].name}", BY_SOURCE[book.source].qualities[0] + 1, code=book.source)
    book.items[-1]["source"] = ""


def qualities(book):
    """The label of the price says whether it is a positive or a negative one."""
    city = BY_SOURCE[book.source]
    for e in book.entries(*city.qualities):
        if city.stop and re.fullmatch(city.stop, e.name):
            break
        text = " ".join(clean(p) for p in e.paragraphs())
        if not text:  # a district, or the title of the chapter
            continue
        prices = list(PRICE.finditer(text))
        where = f"p. {e.page - 1} {e.name}"
        if len(prices) != 1:
            # The text below the title of the chapter isn't about a quality.
            if "Game Effect" in text or e.level < 20:
                book.problem(f"{where}: {len(prices)} prices, expected 1")
            continue
        m = prices[0]
        sign, category = (1, "Positive") if m["label"] == "Cost" else (-1, "Negative")
        if not m["unit"] or "Karma" not in m["unit"]:
            book.note(f"{where}: the price has no unit or another one, and is taken for Karma")
        if m["other"]:
            fields = {"prices": [{"label": f"{n} Karma", "karma": sign * int(n)} for n in (m["n"], m["other"])]}
        else:
            fields = {"karma": str(sign * int(m["n"]))}
        if m["each"]:
            most = m["most"] or next(iter(re.findall(r"\(maximum (\d+)\)", text)), None)
            if not most:
                book.problem(f"{where}: no highest level")
            fields |= {"perLevel": True, "minLevel": 1, "maxLevel": int(most or 1)}
        book.add("qualities/qualities", e.name, e.page, category, **fields, **PROSE)


STEPS = (itself, qualities)
