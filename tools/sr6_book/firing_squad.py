"""The stat tables of the combat book (source `FS`). See kinds.py.

It prints every weapon twice: in the tables at the back, which are read here, and beside its
description. The second table gives the class of the weapon, and differences between them are noted.
"""

import dataclasses
import difflib
import re

import characters
import gear
import layout
import values as v
from kinds import PROSE, merge, plain, shared

STATS = (152, 157)  # printed pages of the tables at the back
ITEMS = (11, 45)  # and of the descriptions
CUSTOM = (56, 74)  # changes to weapons and accessories, each with a box of its own
EDGE = (92, 96)
QUALITIES = (129, 130)
NETWORKS = (89, 91)
ARTS = (97, 106)
BOXES = (120,)  # pages with a quality in a box

COLUMNS = {"MODE": "MODES", "AVAIL": "AVAILABILITY", "DR": "DEFENSE RATING", "ATTACK RATING": "ATTACK RATINGS"}
WEAPON = {"WEAPON", "TYPE", "DV", "MODES", "ATTACK RATINGS", "AMMO", "AVAILABILITY", "COST"}
BLAST = {"WEAPON", "DV GZ", "DV CLOSE", "DV NEAR", "BLAST", "AVAILABILITY", "COST"}
AMMO = {"TYPE", "WEAPON", "DV", "ATTACK RATINGS", "AVAILABILITY", "COST", "COST MULTIPLIER"}
ARMOR = {"ITEM", "DEFENSE RATING", "SOCIAL", "CAPACITY", "AVAILABILITY", "COST"}
UNITS = {"UNIT", "DEVICE RATING", "D/F", "ACTIVE PROGRAM SLOTS", "AVAILABILITY", "COST"}
APPS = {"APP", "AVAILABILITY", "COST"}
MODS = {"GEAR", "CAPACITY", "AVAILABILITY", "COST"}

# How the book names the classes of weapons, and the core book's table for each.
CLASSES = (
    (r"(assault |sniper )?rifles?", "Rifles"),
    (r"shotguns?", "Shotguns"),
    (r"smg|submachine guns?", "Submachine Guns"),
    (r"machine pistols?", "Machine Pistols"),
    (r"light pistols?", "Light Pistols"),
    (r"heavy pistols?", "Heavy Pistols"),
    (r"hold-?outs?( pistols?)?", "Hold-Outs"),
    (r"[lmh]mg|assault cannons?|machine guns?", "Machine Guns/Assault Cannons"),
    (r"(grenade )?launchers?", "Launchers"),
    (r"tasers?", "Tasers"),
    (r"(collapsible cross)?bows?|thrown", "Throwing Weapons/Projectiles"),
    (r"blades?", "Blades"),
    (r"clubs?", "Clubs"),
    (r"unarmed", "Other Melee Weapons"),
    (r"exotic( melee weapons)?|dart pistol|gun gauntlet|special", "Exotic"),
)


def weapon_class(text):
    """The table of the core book for the first class the text names, if any."""
    found = [(m.start(), -len(m[0]), c) for p, c in CLASSES if (m := re.search(rf"\b(?:{p})\b", text, re.I))]
    return min(found)[2] if found else None


def title(page, t):
    """The small heading above a table."""
    first, last = t.columns[0][1] - 60, t.columns[-1][2] + 60
    above = [
        f for f in page.fragments
        if 0 < t.top - f.y0 < 45 and layout.overlaps(f.x0, f.x1, first, last)
        and (f.role == "subtitle" or f.role == "page" and f.y0 < 60 and 30 < f.x0 < 575)
    ]  # fmt: skip
    if not above:
        return ""
    y = max(f.y0 for f in above)
    return " ".join(f.text for f in sorted(above, key=lambda f: f.x0) if y - f.y0 < 3)


def tables(book, pages):
    """The tables of some pages, with the titles this book gives them and the core book's column names."""
    for number in range(pages[0], pages[1] + 1):
        page = book.page(number)
        for t in layout.find_tables(page):
            t.title = title(page, t)
            t.columns = [(COLUMNS.get(c[0], c[0]), *c[1:]) for c in t.columns]
            for r in t.rows:
                cells = {COLUMNS.get(k, k): x for k, x in r.items()}
                r.clear()
                r.update(cells)
            yield t


def reads(book, t, columns):
    """Whether these are the columns of the table. One that is left over would be lost in silence."""
    if left := [c for c in t.labels if c not in columns]:
        book.problem(f"p. {t.page - 1} {t.title}: columns nobody reads: {', '.join(left)}")


def is_weapons(t):
    # The table of the book's own ammunition looks like one of melee weapons.
    return {"WEAPON", "DV", "ATTACK RATINGS"} <= set(t.labels) and not is_ammunition(t)


def is_ammunition(t):
    return "ammo" in t.title.lower().split() and "ATTACK RATINGS" in t.labels


def squash(text):
    text = re.sub(r"[\s*†‡()¥]", "", text.replace("–", "-").replace("—", "-"))
    return re.sub(r"(?<=\d),(?=\d{3})", "", text).lower()


def parts(cell):
    """The pieces of a cell that may stand on lines of their own: firing modes and magazines."""
    return cell.split("/") if re.fullmatch(r"[A-Z/]+", cell) else cell.split(" or ")


def described(book):
    """The tables beside the descriptions: page, title, and the text of each row with what it runs into."""
    found = []
    for t in tables(book, ITEMS):
        rows = [" ".join(r.values()) for r in t.rows]
        whole = " ".join(rows)
        # A row whose cells don't line up is read as several, so only complete ones stand for themselves.
        complete = [r for r in rows if re.search(r"/.*/.*/.*/", r) and "¥" in r]
        found += [(t.page - 1, t.title, r if len(complete) > 1 and r in complete else whole) for r in rows]
    return found


def second_table(row, name, all_):
    """What the description's table says of the weapon in a row: the one that shares most with it."""
    words = {plain(w) for w in re.findall(r"\w+", name) if len(w) > 1}

    def score(entry):
        text = squash(entry[2])
        same = 3 * (squash(row.get("ATTACK RATINGS", "?")) in text) + (squash(row.get("COST", "?")) in text)
        titled = {plain(w) for w in re.findall(r"\w+", f"{entry[1]} {entry[2]}")}
        return same + 4 * len(words & titled) / max(1, len(words))

    best = max(all_, key=score, default=None)
    return best if best and score(best) >= 4 else None


def weapons(book):
    all_ = described(book)
    for t in tables(book, STATS):
        if not is_weapons(t):
            continue
        reads(book, t, WEAPON)
        last, of_table = None, weapon_class(t.title)
        for row, name, _ in gear.item_rows(book, t):
            where = f"p. {t.page - 1} {name}"
            if missing := [c for c in t.labels if c not in row]:
                book.problem(f"{where}: no {', '.join(missing)}")
                continue
            second = second_table(row, name, all_)
            if second:
                page, _, text = second
                cells = [x for k, x in row.items() if k not in ("WEAPON", "TYPE")]
                wrong = [x for x in cells if not all(squash(p) in squash(text) for p in parts(x))]
                if wrong:
                    book.note(f"{where}: p. {page} differs in {'; '.join(wrong)}: {text}")
            else:
                book.note(f"{where}: no table beside its description")
            built_in = row.get("AVAILABILITY", "?") in v.NONE and row["COST"] in v.NONE and last
            named = weapon_class(name) if built_in else None
            category = named or weapon_class(row.get("TYPE", "")) or (of_table != "Exotic" and of_table)
            category = category or weapon_class(second[2] if second else "") or of_table or weapon_class(name)
            if category == "Exotic":
                category = "Special Weapons (Exotic)" if "MODES" in row else "Other Melee Weapons"
            if not category:
                book.problem(f"{where}: no class of weapon")
                category = ""
            kind = row.pop("TYPE", None)
            last = gear.weapon(book, t, row, name, category, {}, last)
            if category == "Other Melee Weapons":
                book.items[-1]["skillSpecialization"] = "Unarmed" if kind and "unarmed" in kind.lower() else "Exotic"


def grenades(book):
    called = {plain(t.title) for t in tables(book, ITEMS) if "GRENADES" in t.labels}
    for t in tables(book, STATS):
        if "STATS" in t.labels or "modification" in t.title.lower() and "BLAST" in t.labels:
            for r in t.rows:
                name = r["WEAPON"]
                price = {k: r[k] for k in ("AVAILABILITY", "COST") if r[k] != "Special"}
                fields = shared(book, f"p. {t.page - 1} {name}", price)
                book.add("weapons/mods", name, t.page, "Grenade Modifications", **fields, **PROSE)
        elif "BLAST" in t.labels:
            reads(book, t, BLAST)
            for r in t.rows:
                if "COST" not in r and "¥" in r.get("BLAST", ""):  # a row with fewer columns, pushed to the left
                    size, avail, cost = r.pop("DV CLOSE"), r.pop("DV NEAR"), r.pop("BLAST")
                    r |= {"BLAST": size, "AVAILABILITY": avail, "COST": cost}
                name = r["WEAPON"]
                if plain(f"{name} grenade") in called:
                    r["WEAPON"] = f"{name} grenade"
            gear.blast_rows(book, t, "Grenades", "{}")


def ammunition(book):
    for t in tables(book, STATS):
        if not is_ammunition(t):
            continue
        reads(book, t, AMMO)
        for row in t.rows:
            name = row[t.labels[0]]
            where = f"p. {t.page - 1} {name}"
            by_range = [0 if x.strip() in v.NONE else v.number(x) for x in row["ATTACK RATINGS"].split("/")]
            if len(by_range) != 5:
                book.problem(f"{where}: {len(by_range)} attack ratings, not 5")
            price = row.get("COST MULTIPLIER") or row["COST"]
            fields = {
                "attackRatingModifiers": by_range,
                "damageModifier": 0 if row["DV"] in v.NONE else v.number(row["DV"]),
                "costMultiplier": v.number(price.strip("x¥ ")),
            }
            fields = merge(fields, book.read(f"{where} availability", v.availability, row["AVAILABILITY"]))
            book.add("weapons/ammunition", name, t.page, "Ammunition", **fields, **PROSE)


def sections(book, pages):
    """The entries of some pages, with the large headings above them."""
    above, done = [], True
    for e in book.entries(*pages):
        if e.level > 17:
            above = above * (not done) + [e.name]
            done = False
        else:
            done = True
            yield " ".join(above), e


def like(a, b):
    a, b = (re.sub(r"\W", "", plain(x)) for x in (a, b))
    return difflib.SequenceMatcher(None, a, b).ratio() + (a in b or b in a)


def customizing(book):
    """What goes on weapons. Each has a box with its price, which may stand far from its text, so
    the title of the box says whose it is."""
    known = list(sections(book, CUSTOM))
    core = {plain(i["name"]): i for i in book.core if i["kind"] == "weapons/accessories"}
    priced, last = set(), None
    for t in tables(book, CUSTOM):
        if (same := core.get(plain(t.title))) and same.get("cost") == v.formula(t.rows[0].get("COST", "0")):
            book.note(f"p. {t.page - 1} {t.title}: in the core book too, not added again")
            book.left_out.append(t.title)
            continue
        if t.title:
            near = [(s, e) for s, e in known if abs(e.page - t.page) <= 1]
            last = max(near, key=lambda x: like(x[1].name, t.title), default=None)
            if not last or like(last[1].name, t.title) < 0.75:
                book.problem(f"p. {t.page - 1} {t.title}: no text for this box")
                last = None
        if not last:
            continue
        section, entry = last
        priced.add(id(entry))
        if "MODES" in t.labels:
            for row, name, _ in gear.item_rows(book, t):
                # Two columns that stand too close to be told apart.
                if m := re.fullmatch(r"(.*?)\s*(\d+(?:\([LI]\))?)", row.pop("AMMO AVAIL", "")):
                    row |= {"AMMO": m[1] or "—", "AVAILABILITY": m[2]}
                row["DV"] = row["DV"].rstrip("*†")
                # A number alone doesn't say how it is loaded.
                rounds = row.pop("AMMO") if row.get("AMMO", "").isdigit() else None
                gear.weapon(book, t, row, f"Underbarrel {re.sub(r' .exotic.$', '', name)}", "Underbarrel Weapons", {}, None)
                if rounds:
                    book.items[-1]["magazines"] = [{"rounds": int(rounds), "load": ""}]
            continue
        kind, category = "weapons/mods", section.replace("Weapon Modifications", "Modifications")
        if section.endswith("Accessories"):
            kind, category = "weapons/accessories", "Accessories"
        for row in t.rows:
            if "AVAILABILITY" not in row or "COST" not in row:
                continue  # a note, or a line of one
            called = next((row[c] for c in ("ITEM", "WEAPON", "SIZE", "OPTIONS") if c in row), "")
            name = entry.name
            if called:
                words = [{w.rstrip("s") for w in re.findall(r"\w+", x.lower())} for x in (called, name)]
                same = words[0] & words[1]
                name = called if same or "OPTIONS" in row else f"{name}, {called}"
            where = f"p. {t.page - 1} {name}"
            fields = shared(book, where, row)
            if "OPTIONS" in row:
                category = "Security Options"
                fields["capacity"] = f"[{row['CAP']}]"
            if row.get("DV", "—") not in v.NONE:
                fields = merge(fields, book.read(f"{where} damage", v.damage, row["DV"].rstrip("*")))
            if row.get("ATTACK RATINGS", "—") not in v.NONE:
                fields = merge(fields, book.read(f"{where} attack", v.attack_ratings, row["ATTACK RATINGS"]))
                fields.pop("attackRatingMarks", None)
            if "Rating" in row["COST"]:
                fields["rated"] = True
            book.add(kind, name, entry.page, category, **fields, **PROSE)
    for section, e in known:
        if e.paragraphs() and id(e) not in priced:
            book.problem(f"p. {e.page - 1} {e.name}: no box with its price")


def armor(book):
    core = {plain(i["name"]): i for i in book.core if i["kind"].startswith("armor/")}
    for t in tables(book, STATS):
        if "SOCIAL" in t.labels:
            reads(book, t, ARMOR)
            kind, category = "armor/armors", "Armor"
        elif t.labels[0] == "GEAR":
            reads(book, t, MODS)
            kind, category = "armor/mods", "Armor Modifications"
        else:
            continue
        for row, name, _ in gear.item_rows(book, t):
            where = f"p. {t.page - 1} {name}"
            social = row.pop("SOCIAL", "—")
            fields = shared(book, where, row)
            if kind == "armor/mods":
                fields |= PROSE | ({"rated": True} if "Rating" in " ".join(row.values()) else {})
            elif social not in v.NONE:
                fields["socialRating"] = v.number(social)
            if same := core.get(plain(book.aliases.get(name, name))):
                if "socialRating" in fields:  # the core book has none
                    same["socialRating"] = fields["socialRating"]
                other = [k for k in ("defenseRating", "capacity", "cost", "availability") if k in same and same[k] != fields.get(k)]
                says = ", ".join(f"{k} {fields.get(k)}, not {same[k]}" for k in other)
                book.note(f"{where}: in the core book too, not added again{f'; differs in {says}' if other else ''}")
                book.left_out.append(name)
                continue
            book.add(kind, name, t.page, category, **fields)


def edge(book):
    actions = book.section(*EDGE, "New Edge Actions", "New Edge Boosts")
    for e in actions:
        text = " ".join(layout.clean(p) for p in e.paragraphs())
        if m := re.search(r"Cost: (\d+) Edge$", text):
            goes_with = ", ".join(re.sub(r"^\((.*)\)$", r"\1", s) for s in e.subtitles)
            fields = {"cost": int(m[1])} | ({"with": goes_with} if goes_with else {})
            book.add("edge/uses", e.name, e.page, "Edge actions", edge=fields)
        else:
            book.problem(f"p. {e.page - 1} {e.name}: no cost in Edge")
    cost = None
    for e in book.section(*EDGE, "New Edge Boosts", "Martial Arts"):
        if m := re.fullmatch(r"(\d+)-Edge Boost", e.name, re.I):
            cost = int(m[1])
        elif cost:
            book.add("edge/uses", re.sub(r" \(\w\)$", "", e.name), e.page, "Boosts", edge={"cost": cost})
        else:
            book.problem(f"p. {e.page - 1} {e.name}: no cost in Edge")


def qualities(book):
    """All of them are negative ones."""
    above = ""
    for e in book.section(QUALITIES[0], QUALITIES[1], r"\(New and Modified Qualities\)", "Quality Paths"):
        if not e.paragraphs():  # the brackets are a heading of their own
            above = e.name
            continue
        whole = dataclasses.replace(e, name=f"{above} {e.name}".strip())
        above = ""
        characters.quality(book, whole, "Negative")
    for n in BOXES:
        texts = sorted(book.page(n).fragments, key=lambda f: f.y0)
        titles = [(f, m[1]) for f in texts if (m := re.match(r"new quality: (.+)", f.text, re.I))]
        if not titles:
            book.problem(f"p. {n}: no box with a new quality")
        for title, name in titles:
            below = [f for f in texts if f.y0 > title.y0 and abs(f.x0 - title.x0) < 25]
            labels = [i for i, f in enumerate(below) if f.text in ("Bonus", "Game Effect")]
            words = [f.text for f in below[labels[0] + 1 : labels[1]]] if len(labels) > 1 else []
            lines = [(f"<b>Bonus:</b> {' '.join(words)}", True)]
            characters.quality(book, layout.Entry(title.page, name, title.size, lines=lines), "Negative")


def martial_arts(book):
    """Styles and techniques. Both say their categories at the end; a style also what comes with it."""
    prices = {}
    for n in range(ARTS[0], ARTS[1] + 1):
        for t in layout.find_tables(book.page(n)):
            if {"ART", "KARMA"} <= set(t.labels):
                for r in t.rows:
                    price = shared(book, f"p. {n} {r['ART']}", {"COST": r["INSTRUCTION COST"]})
                    kind = "techniques" if "technique" in r["ART"].lower() else "martialarts"
                    prices[kind] = (int(r["KARMA"]), price | {"learningTime": r["LEARNING TIME"]})
    styles, techniques, needs = [], {}, {}

    def add(kind, name, e, categories):
        karma, fields = prices[kind]
        kinds = [c.strip() for c in categories.split(",")]
        above = "Martial arts" if kind == "martialarts" else kinds[0]
        fields = fields | PROSE | {"art": {"karma": karma, "categories": kinds}}
        return book.add(f"martialarts/{kind}", re.sub(r"(?<=/) ", "", name), e.page, above, **fields)

    for e in book.section(*ARTS, "Traditional Martial Arts", "New Statuses"):
        text = " ".join(layout.clean(p) for p in e.paragraphs())
        text = re.sub(r"(?<=[a-z])- (?=[a-z])", "", text)
        end = re.search(r"\bCategor(?:y|ies): ([\w, ]+?)(?:;? ([Rr]equires .*))?(?:;.*)?(?: (?:Signature )?Techniques?: (.+))?\.?$", text)
        if not end:
            if e.level < 15 and text:
                book.problem(f"p. {e.page - 1} {e.name}: no category")
            continue
        categories, required, signature = end[1], end[2] or end[0], end[3]
        if not signature:
            item = add("techniques", e.name, e, categories)
            techniques[item["id"]] = item
            if m := re.search(r"requires the (.+?) technique", required):
                needs[item["id"]] = m[1]
            continue
        # One text for two styles: "A (Red)/B (Blue)".
        parts = [re.fullmatch(r"(.+) \((.+?)\)", s) for s in signature.split("/")]
        if len(parts) > 1 and all(parts):
            styles += [(add("martialarts", m[2], e, categories), m[1]) for m in parts]
        else:
            styles.append((add("martialarts", e.name, e, categories), signature))

    by_name = {plain(t["name"]): id for id, t in techniques.items()}
    for item, signature in styles:
        found = {"id": by_name.get(plain(signature))}
        if not found["id"] and (m := re.fullmatch(r"(.+) \((.+)\)", signature)):
            found = {"id": by_name.get(plain(m[1])), "choice": m[2]}
        if not found["id"]:
            book.problem(f"p. {item['page']} {item['name']}: there is no technique {signature!r}")
            continue
        item["art"]["signature"] = found
    for id, name in needs.items():
        techniques[id]["art"]["requires"] = [by_name[plain(name)]]


def networks(book):
    """Devices that link a team, whose table has only the end of their names, and what runs on them."""
    names = [e.name for e in book.entries(*NETWORKS)]
    for t in tables(book, NETWORKS):
        if "UNIT" in t.labels:
            reads(book, t, UNITS)
            category = "Tactical Networks"
        elif t.labels[0] == "APP":
            reads(book, t, APPS)
            category = "Tactical Network Apps"
        else:
            continue
        for r in t.rows:
            name = r.get("APP") or next((n for n in names if n.endswith(" " + r["UNIT"])), "")
            if not name:
                book.problem(f"p. {t.page - 1} {r['UNIT']}: no heading with its whole name")
                continue
            fields = shared(book, f"p. {t.page - 1} {name}", {k: r[k] for k in ("AVAILABILITY", "COST")})
            if "UNIT" in r:
                processing, firewall = r["D/F"].split("/")
                fields |= {
                    "deviceRating": v.number(r["DEVICE RATING"]), "programSlots": v.number(r["ACTIVE PROGRAM SLOTS"]),
                    "dataProcessing": processing, "firewall": firewall,
                }  # fmt: skip
            book.add("gear/gears", name, t.page, category, **fields, **PROSE)


def itself(book):
    """The book in the list that a table chooses from. The fork lists the other two."""
    book.add("books/books", "Shadowrun: Firing Squad", 2, code=book.source)
    book.items[-1]["source"] = ""


STEPS = (itself, weapons, grenades, ammunition, customizing, armor, edge, qualities, martial_arts, networks)
