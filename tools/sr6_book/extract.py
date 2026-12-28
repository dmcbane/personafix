#!/usr/bin/env python3
"""Turn the user's own Shadowrun Sixth World PDFs into catalogue files.

    python3 -I tools/sr6_book/extract.py [--books vendor/6e-books] [--out vendor/sr6-book]

Writes one JSON file for each kind of entry. The output holds the books' data, so it belongs in
the ignored vendor folder and must never be committed. Needs poppler's `pdftohtml`.
"""

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import characters  # noqa: E402
import cities  # noqa: E402
import firing_squad  # noqa: E402
import gear  # noqa: E402
import kinds  # noqa: E402
import layout  # noqa: E402
import life  # noqa: E402
import magic  # noqa: E402
import npcs  # noqa: E402

CORE = "Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Hong_Kong.pdf"
COMPANION = "Shadowrun_Sixth_World_Companion_(Core_Character_Rulebook).pdf"
COMBAT = "Shadowrun_Firing_Squad_(Core_Combat_Rulebook).pdf"  # may be absent
BOOKS = Path("vendor/6e-books")  # where the PDFs are


ALIASES = "aliases.json"  # {"name in one table": "name in the other"}

CORE_STEPS = (
    characters.priorities,
    characters.metatypes,
    characters.skills,
    characters.core_qualities,
    gear.weapons,
    gear.other_weapon_stats,
    gear.ammunition,
    gear.accessories,
    gear.explosives,
    gear.armor,
    gear.gear,
    gear.cyberware,
    gear.bioware,
    gear.vehicles,
    gear.magical_goods,
    magic.spells,
    magic.rituals,
    magic.adept_powers,
    magic.traditions,
    magic.mentors,
    magic.spirits,
    magic.critter_powers,
    magic.metamagics,
    magic.complex_forms,
    magic.sprites,
    magic.echoes,
    magic.programs,
    life.drugs,
    life.lifestyles,
    npcs.core,
)
COMPANION_STEPS = (
    characters.metavariants,
    characters.infected,
    characters.changelings,
    characters.companion_qualities,
    characters.metagenic_qualities,
    characters.infected_qualities,
    magic.companion_critter_powers,
    life.creation_methods,
    life.life_modules,
    life.lifestyle_parts,
    life.contacts,
    life.group_contacts,
)


class BadCorrection(Exception):
    pass


def read_core(path):
    core = kinds.Book(layout.read_pdf(path), "SR6")
    for step in CORE_STEPS:
        kinds.run(core, step)
    return core


def read_city(city, folder, read):
    """None: the user doesn't have this printing. `read`: the pages of a PDF, which can be the core book's."""
    path = cities.path(folder, city)
    if path is None:
        return None
    book = cities.book(read(path), city)
    for step in cities.STEPS:
        kinds.run(book, step)
    return book


def absent(books):
    """Sources of the books that the user may not have, and doesn't."""
    return ({"FS"} | cities.SOURCES) - {b.source for b in books}


def extract(folder, aliases=None):
    core = read_core(folder / CORE)
    core.add_itself("Shadowrun 6th Edition", 2)
    extra = kinds.Book(layout.read_pdf(folder / COMPANION), "SWC")
    extra.aliases = aliases or {}
    extra.add_itself("Shadowrun Sixth World Companion", 2)
    for step in COMPANION_STEPS:
        kinds.run(extra, step)
    for item in core.items:
        if item["kind"] == "metatypes/metatypes":
            more = getattr(extra, "base_details", {}).get(item["name"], {})
            item |= {k: more[k] for k in ("averageHeightM", "averageWeightKg") if k in more}
    books = [core, extra]
    if (folder / COMBAT).is_file():
        combat = kinds.Book(layout.read_pdf(folder / COMBAT), "FS")
        combat.core = core.items
        combat.aliases = aliases or {}
        for step in (*firing_squad.STEPS, npcs.combat):
            kinds.run(combat, step)
        books.append(combat)
    read = lambda path: core.pages if path.name == CORE else layout.read_pdf(path)  # noqa: E731
    books += filter(None, (read_city(city, folder, read) for city in cities.CITIES))
    return books, separate_ids([i for b in books for i in b.items])


def separate_ids(items):
    """The books list some things twice. Equal entries are kept once, others get their own id."""
    out, seen = [], {}
    ignore = ("category", "page", "name", "effectInProse")
    for i in items:
        first = seen.get((i["kind"], i["id"]))
        if first is None:
            seen[(i["kind"], i["id"])] = i
        elif all(first.get(k, x) == x for k, x in i.items() if k not in ignore):
            first |= {k: x for k, x in i.items() if k not in first}
            if i["category"] != first["category"]:
                first["alsoCategory"] = i["category"]
            continue
        else:
            i["id"] += "-" + kinds.slug(i.get("metagenicCategory") or i["category"])
            seen[(i["kind"], i["id"])] = i
        out.append(i)
    return out


def read_aliases(folder):
    path = folder / ALIASES
    return json.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}


def link_qualities(items, aliases):
    """Point racial qualities at the quality, or else the critter power, of the same name."""
    known = {}
    for kind, field in (("qualities/qualities", "qualityId"), ("critterpowers/powers", "powerId")):
        for whole in (True, False):
            for i in items:
                if i["kind"] == kind:
                    name = i["name"] if whole else re.sub(r"\(.*?\)", "", i["name"])
                    known.setdefault(kinds.plain(name), (field, i["id"]))
    missing = Counter()
    for i in items:
        for field in ("racialQualities", "positiveQualities", "negativeQualities"):
            for q in i.get(field, ()):
                names = [aliases.get(q["text"]), q["text"], aliases.get(q["name"]), q["name"]]
                found = next((known[n] for n in map(kinds.plain, filter(None, names)) if n in known), None)
                if found:
                    q[found[0]] = found[1]
                elif q["name"] != "Movement":
                    q["unresolved"] = True
                    missing[q["text"]] += 1
    return missing


def link_infected(items):
    """Give each kind of infection the highest attributes it leaves, by metatype."""
    known = {i["name"]: i for i in items if i["kind"] == "qualities/qualities" and i.get("infected")}
    for i in items:
        if i["kind"] == "metatypes/infected" and i["infectedAs"] in known:
            most = known[i["infectedAs"]].setdefault("infectedMaximums", {})
            most[i["metatypeOf"]] = i["maximum"]


def apply_corrections(items, problems, folder, without=()):
    """Each correction names the value it replaces, so it fails once that value changes.

    {"id": "...", "field": "a.0.b", "from": old, "to": new, "resolves": "text of a problem"}
    `to: null` removes the field. {"add": {entry with its kind}} adds an entry. Those for entries
    of a book in `without`, which the user doesn't have, are left out.
    """
    by_id = {(i["kind"], i["id"]): i for i in items}
    ids = {i["id"]: i for i in items}
    done = 0
    paths = sorted(p for p in folder.glob("*.json") if p.name != ALIASES)
    files = [(path, json.loads(path.read_text(encoding="utf-8"))) for path in paths]
    left_out = tuple(f"{source.lower()}-" for source in without)
    files = [(path, [c for c in all_ if not c.get("add", c)["id"].startswith(left_out)]) for path, all_ in files]
    # An entry can be corrected by another file than the one that adds it.
    for adding in (True, False):
        for path, c in ((path, c) for path, all_ in files for c in all_ if ("add" in c) == adding):
            if adding:
                key = (c["add"]["kind"], c["add"]["id"])
                if key in by_id:
                    raise BadCorrection(f"{path.name}: {key[1]} exists already")
                items.append(c["add"])
                by_id[key] = ids[key[1]] = c["add"]
            else:
                if c["id"] not in ids:
                    raise BadCorrection(f"{path.name}: no entry {c['id']}")
                replace(ids[c["id"]], c, f"{path.name}: {c['id']}")
            if "resolves" in c:
                if c["resolves"] not in problems:
                    raise BadCorrection(f"{path.name}: no problem reads {c['resolves']!r}")
                problems.remove(c["resolves"])
                ids.get(c.get("id"), {}).pop("unreadable", None)
            done += 1
    return done


def replace(item, c, where):
    *path, last = [int(k) if k.isdigit() else k for k in c["field"].split(".")]
    for k in path:
        item = item[k]
    old = item.get(last) if isinstance(item, dict) else item[last]
    if old != c.get("from"):
        raise BadCorrection(f"{where}: {c['field']} is {old!r}, not {c.get('from')!r}")
    if c["to"] is None:
        item.pop(last)
    else:
        item[last] = c["to"]


def strings(value, path=""):
    if isinstance(value, dict):
        for k, x in value.items():
            yield from strings(x, f"{path}.{k}" if path else k)
    elif isinstance(value, list):
        for x in value:
            yield from strings(x, path)
    elif isinstance(value, str):
        yield path, value


def check_prose(items):
    """The files hold numbers and names. A sentence means a cell or label ran on."""
    out = []
    for i in items:
        if i.get("kind") == npcs.KIND:
            continue  # its equipment is kept as printed
        for path, text in strings(i):
            sentence = re.search(r"[a-z]{3}[.!?] [A-Z]|\b(?:is an?|are|you|this|which) ", text)
            if path not in ("id", "qualityId", "name") and (sentence or len(text) > 90):
                out.append(f"{i['id']} {path}: looks like running text: {text[:50]!r}")
    return out


def check_ids(items):
    twice = [i for i, n in Counter((x["kind"], x["id"]) for x in items).items() if n > 1]
    return [f"two entries share the id {i} in {k}" for k, i in twice]


def write(items, out):
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.json"):
        old.unlink()
    groups = defaultdict(list)
    for i in items:
        groups[i["kind"]].append({k: x for k, x in i.items() if k != "kind"})
    for kind, rows in sorted(groups.items()):
        path = out / f"{kind.replace('/', '.')}.json"
        text = json.dumps({"kind": kind, "items": rows}, ensure_ascii=False, indent=1)
        path.write_text(text + "\n", encoding="utf-8")
    return groups


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--books", type=Path, default=BOOKS, help="folder with the PDFs")
    p.add_argument("--out", type=Path, default=Path("vendor/sr6-book"))
    args = p.parse_args()
    needed = [n for n in (CORE, COMPANION) if not (args.books / n).is_file()]
    if needed:
        for n in needed:
            print(f"Not found: {args.books / n}", file=sys.stderr)
        print("SR6 book data was not extracted.", file=sys.stderr)
        return 1
    aliases = read_aliases(args.out / "corrections")
    books, items = extract(args.books, aliases)
    problems = [x for b in books for x in b.problems]
    try:
        corrected = apply_corrections(items, problems, args.out / "corrections", absent(books))
    except BadCorrection as e:
        print(f"Correction not applied: {e}", file=sys.stderr)
        return 1
    unlinked = link_qualities(items, aliases)
    link_infected(items)
    problems += check_ids(items) + check_prose(items) + [f"{i['id']}: {u}" for i in items for u in i.get("unreadable", [])]
    groups = write(items, args.out)
    for kind, rows in sorted(groups.items()):
        print(f"{len(rows):5}  {kind}")
    print(f"{len(items):5}  entries, {corrected} corrections applied")
    for text in sorted(unlinked):
        print(f"NOTE    quality without an entry: {text}")
    for x in (x for b in books for x in b.notes):
        print(f"NOTE    {x}")
    for x in problems:
        print(f"UNREAD  {x}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
