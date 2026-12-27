"""The chapters that only one printing of the core book has: its city. See kinds.py.

Each city is a source of its own, so a group can play without it. The rest of the book is the same
in all of them and comes from the printing that extract.py reads as the core book.
"""

import dataclasses
import re
from dataclasses import dataclass
from types import SimpleNamespace

import firing_squad
import gear
import values as v
from kinds import PROSE, Book, plain, shared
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
    gear: tuple = ()  # printed pages


CITIES = (
    City("HKG", "Hong Kong", ("Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Hong_Kong.pdf",), (329, 330), r"Guanxi:", (337, 338)),
    City("BER", "Berlin", ("Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Berlin.pdf", "CAT28000B_SR6_Berlin_Edition.pdf"), (330, 331), gear=(340, 344)),
    City("SEA", "Seattle", ("CAT28000S_SR6_Core_City_Edition_Seattle.pdf",), (327, 328), gear=(335, 336)),
)  # fmt: skip
SOURCES = frozenset(c.source for c in CITIES)
BY_SOURCE = {c.source: c for c in CITIES}


def path(folder, city):
    """The PDF with this city, if the user has it."""
    return next((folder / f for f in city.files if (folder / f).is_file()), None)


def book(pages, city):
    """Only the pages of the city; the others are left empty."""
    chapters = [c for c in (city.qualities, city.gear) if c]
    own = [p if any(first <= i <= last for first, last in chapters) else dataclasses.replace(p, fragments=[]) for i, p in enumerate(pages)]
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


# How each book names the columns of vehicles and other goods.
COLUMNS = (
    (r"AVAIL.*", "AVAILABILITY"), (r"ACCEL\.?", "ACCEL"), (r"(SPD |SPEED )?INT(ERVAL)?", "SPEED INTERVAL"),
    (r"TOP SPD", "TOP SPEED"), (r"ARM", "ARMOR"), (r"SENS", "SENSOR"), (r"CAP", "CAPACITY"), (r"DR", "DEFENSE RATING"),
    (r"ATTACK RATING", "ATTACK RATINGS"),
)  # fmt: skip
NAMES = {"ITEM", "TYPE", "VEHICLE"}
READ = NAMES | {
    "ACCEL", "ARMOR", "ATTACK RATINGS", "AVAILABILITY", "BODY", "CAPACITY", "COST", "DEFENSE RATING", "DV",
    "ESSENCE", "HANDL", "HANDLING", "PILOT", "SEAT", "SENSOR", "SIZE", "SPEED INTERVAL", "TOP SPEED",
}  # fmt: skip
OTHER = {"HANDL": "handling", "HANDLING": "handling", "ACCEL": "acceleration", "SPEED INTERVAL": "speedInterval", "TOP SPEED": "topSpeed"}
# A weapon in brackets.
WEAPON = re.compile(
    r"(?P<name>[^\[\]]+?) \[(?P<TYPE>[^,\]]+), DV (?P<DV>[^,]+), (?P<MODES>[A-Z/]+),\s*(?P<AR>[\d—/]+) ?,\s*"
    r"(?P<AMMO>[^,]+),\s*Avail: (?P<AVAILABILITY>[^,]+), Cost: (?P<COST>[\d,]+¥)\]"
)


def column(label):
    return next((name for pattern, name in COLUMNS if re.fullmatch(pattern, label)), label)


def tables(book):
    """The tables on the pages with goods, with one name for each column."""
    first, last = BY_SOURCE[book.source].gear
    for t in book.tables(first, last, needs=("COST",)):
        t.title = t.title or firing_squad.title(book.page(t.page - 1), t)
        t.columns = [(column(c[0]), *c[1:]) for c in t.columns]
        for r in t.rows:
            # One printing has a dot between the thousands.
            cells = {column(k): re.sub(r"(?<=\d)\.(?=\d{3}¥)", ",", x) for k, x in r.items()}
            r.clear()
            r.update(cells)
        yield t


def spelled(book, title):
    """A title in small letters, as the heading of its text spells it."""
    if title != title.lower():
        return title
    same = [e.name for e in book.entries(*BY_SOURCE[book.source].gear) if plain(e.name) == plain(title)]
    return next((n for n in same if n != n.lower()), title[:1].upper() + title[1:])


def goods(book):
    city = BY_SOURCE[book.source]
    if not city.gear:
        return
    for t in tables(book):
        if left := [c for c in t.labels if c not in READ]:
            book.problem(f"p. {t.page - 1} {t.title}: columns nobody reads: {', '.join(left)}")
            continue
        if t.labels[0] in NAMES:
            rows = [(row, name) for row, name, _ in gear.item_rows(book, t)]
        else:
            rows = [(row, spelled(book, t.title)) for row in t.rows if not gear.is_footnote(row)]
            if len(rows) != 1 or not t.title:
                book.problem(f"p. {t.page - 1} {t.title!r}: {len(rows)} rows without a name")
                continue
        for row, name in rows:
            item = thing(book, t, row, name)
            notes = " ".join(" ".join(r.values()) for r in t.rows if gear.is_footnote(r))
            if m := re.search(r"Similar Models: (.*?)(?: Standard Equipment|$)", notes):
                item["similarModels"] = v.split_list(m[1])
    bracketed(book)


def thing(book, t, row, name):
    """One row. Its columns say what it is."""
    where = f"p. {t.page - 1} {name}"
    if "ACCEL" in t.labels:
        other = {}
        for label, key in OTHER.items():
            if m := re.fullmatch(r"(\S+) \((\S+)\)", row.get(label, "")):
                row[label], other[key] = m[1], m[2]
        item = gear.vehicle(book, t, row, name, "Ground Craft", False)
        if other:
            item["otherMode"] = other
        return item
    if "DV" in t.labels:
        gear.weapon(book, t, row, name, "Clubs", {}, None)
        return book.items[-1]
    fields = {}
    if row.get("DEFENSE RATING") == "—":
        del row["DEFENSE RATING"]
    if "SIZE" in t.labels:  # it isn't worn
        fields = {"size": row.pop("SIZE"), "armorRating": v.number(row.pop("ARMOR"))}
    fields |= shared(book, where, row)
    if "Rating" in fields.get("cost", ""):
        fields["rated"] = True
    if "ESSENCE" in t.labels:
        kind, category = "cyberware/cyberwares", "Bodyware"
    elif "CAPACITY" in t.labels:
        kind, category = "armor/armors", "Armor"
    elif re.search(r"\bdrone\b", name, re.I):
        kind, category, fields["isDrone"] = "vehicles/vehicles", "Small Drones", True
    else:
        kind, category = "gear/gears", "Survival Gear"
    return book.add(kind, name, t.page, category, **fields, **PROSE)


def bracketed(book):
    first, last = BY_SOURCE[book.source].gear
    for number in range(first, last + 1):
        page = book.page(number)
        text = " ".join(f.text for f in sorted(page.fragments, key=lambda f: (f.x0 > 306, f.y0, f.x0)) if f.role in ("cell", "box"))
        found = list(WEAPON.finditer(text))
        # Each has its damage right after what it is.
        if len(found) != (all_ := len(re.findall(r"\[[^\]]*\bDV\b", text))):
            book.problem(f"p. {number}: {len(found)} of {all_} weapons in brackets can be read")
        for m in found:
            row = {k: x.strip() for k, x in m.groupdict().items() if k not in ("name", "TYPE", "AR")} | {"ATTACK RATINGS": m["AR"]}
            row["DV"] = re.sub(r"\(f\)$", "(fl)", row["DV"])  # flechettes, as the core book marks them
            category = firing_squad.weapon_class(m["TYPE"])
            name = m["name"].strip()
            if not category:
                book.problem(f"p. {number} {name}: {m['TYPE']!r} is no class of weapons")
            gear.weapon(book, SimpleNamespace(page=number + 1), row, name, category or "", {}, None)


STEPS = (itself, qualities, goods)
