"""Opponents with a stat block: people that a game master has others fight (core p. 204-210, FS p. 135-150).

The values stay as printed, such as "3(4)" or "3(+1)" for an attribute with its augmented value,
because the app reads the blocks of every edition in the same way (crates/data/src/opponents.rs).
"""

import re
from dataclasses import dataclass, replace

import magic
from kinds import plain, title_case

KIND = "opponents/opponents"
CORE = (204, 210)
COMBAT = (135, 150)
RATING = re.compile(r"Professional Rating (\d+)", re.I)
ATTRIBUTES = {"B": "bod", "A": "agi", "R": "rea", "S": "str", "W": "wil", "L": "log", "I": "int", "C": "cha", "M": "mag", "RS": "res", "ESS": "ess"}
WIDTH = 205  # of a block, from its first heading
MARGIN = 14  # its text begins so far to the left of that


@dataclass
class Block:
    page: int
    title: str
    cells: dict  # both rows, by heading
    lines: list  # the text below them


def apart(f):
    """Two values that stand close to each other are one fragment."""
    words = f.text.split(" ")
    if len(words) < 2 or not all(re.fullmatch(r"[\d.]+(\(\+?[\d.]+\))?", w) for w in words):
        return [f]
    f.used = "stat block"
    wide = (f.x1 - f.x0) / len(words)
    return [replace(f, markup=w, x0=f.x0 + i * wide, x1=f.x0 + (i + 1) * wide) for i, w in enumerate(words)]


def blocks(page):
    """Two blocks can stand side by side at nearly the same height, so each is read from its own place."""
    found = []
    for first in (f for f in page.fragments if f.role == "head" and f.text == "B"):
        own = [f for f in page.fragments if first.x0 - MARGIN <= f.x0 < first.x0 + WIDTH]
        heads = [f for f in own if f.role == "head" and -3 < f.y0 - first.y0 < 32]
        cells = [f for f in own if f.role == "cell" and f.y0 > first.y0]
        read = {}
        for h in heads:
            below = [x for f in cells for x in apart(f) if 4 < f.y0 - h.y0 < 14]
            near = min(below, key=lambda f: abs(f.cx - h.cx), default=None)
            if near and all(abs(near.cx - h.cx) <= abs(near.cx - o.cx) for o in heads if abs(o.y0 - h.y0) < 3):
                near.used = "stat block"
                read[h.text] = near.text
        last = max(h.y0 for h in heads) + 14
        lines = []
        for f in sorted((f for f in cells if f.y0 > last), key=lambda f: f.y0):
            if f.y0 - last > 20:
                break
            f.used, last = "stat block", f.y0
            lines.append(f)
        above = [f for f in own if f.role == "subtitle" and 0 < first.y0 - f.y0 < 38]
        name = " ".join(f.text for f in sorted(above, key=lambda f: f.y0))
        found.append((first.x0 > page.gutter, first.y0, Block(page.number, name, read, lines)))
    return [b for *_, b in sorted(found, key=lambda x: x[:2])]


def pieces(text):
    """Weapons stand one after the other, each with its values in brackets."""
    return [p.strip(" ,") for p in re.split(r"(?<=\])[\s,]+", text) if p.strip(" ,")]


def opponent(book, block, name, group, rating, lieutenant, note=""):
    where = f"p. {block.page - 1} {name}"
    attributes = {}
    for label, cell in block.cells.items():
        if key := ATTRIBUTES.get(label.upper()):
            if not re.fullmatch(r"[\d.]+(\s*\(\+?[\d.]+\)+)?", cell):
                book.problem(f"{where}: {label} is {cell!r}")
            attributes[key] = re.sub(r"\s|(?<=\))\)", "", cell)
    if missing := {"bod", "agi", "rea", "str", "wil", "log", "int", "cha", "ess"} - attributes.keys():
        book.problem(f"{where}: no {', '.join(sorted(missing))}")
    initiative = re.fullmatch(r"(\d+)\s*/\s*(\d+)", block.cells.get("I/ID", ""))
    boxes = block.cells.get("CM", "")
    if not initiative or not boxes.isdigit():
        book.problem(f"{where}: initiative {block.cells.get('I/ID')!r}, monitor {boxes!r}")
        return
    lines = magic.stat_text(block)
    skills = lines.pop("Skills", "")
    if not skills:
        book.problem(f"{where}: no skills")
    texts = [{"label": label, "texts": pieces(text) if label == "Weapons" else [text]} for label, text in lines.items() if text]
    book.add(
        KIND, name, block.page, group,
        professionalRating=rating, lieutenant="True" if lieutenant else None, attributes=attributes,
        initiative=initiative[1], initiativeDice=initiative[2], conditionMonitor=boxes,
        defenseRating=block.cells.get("DR"), movement=block.cells.get("MOVE"), skills=skills,
        lines=[*([{"label": "Notes", "texts": [note]}] if note else []), *texts],
    )  # fmt: skip


def core_names(entries):
    """Each rating has an ordinary opponent, and then a lieutenant."""
    for e in entries:
        if rating := RATING.match(e.name):
            group = e.name[rating.end() :].strip(" :") or e.name
            for i, name in enumerate(e.subtitles):
                yield title_case(name) if name.isupper() else name, group, rating[1], i > 0, ""


def combat_names(entries):
    """Here each has a heading of its own, with the rating below it. Other headings are groups."""
    group = ""
    for e in entries:
        ratings = [s for s in e.subtitles if RATING.search(s)]
        if ratings:
            note = re.sub(r"[(),]", " ", RATING.sub("", ratings[0])).strip()
            yield e.name, group, RATING.search(ratings[0])[1], False, note
        elif e.level > 10:
            group = e.name


def read(book, pages, names):
    found = [b for n in range(pages[0], pages[1] + 1) for b in blocks(book.page(n))]
    wanted = list(names(book.entries(*pages)))
    if len(found) != len(wanted):
        book.problem(f"p. {pages[0]}-{pages[1]}: {len(found)} stat blocks of opponents for {len(wanted)} names")
        return
    for block, (name, *about) in zip(found, wanted):
        if plain(block.title) != plain(name):
            book.note(f"p. {block.page - 1} {name}: its stat block is called {block.title!r}")
        opponent(book, block, name, *about)


def core(book):
    read(book, CORE, core_names)


def combat(book):
    read(book, COMBAT, combat_names)
