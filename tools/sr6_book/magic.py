"""Spells, powers, traditions, spirits, and what technomancers use. See kinds.py."""

import re

import layout
import values as v
from kinds import ATTRIBUTES, PROSE, SHORT, labelled_list
from layout import clean


def spells(book, first=132, last=142):
    category = ""
    for e in book.entries(first, last):
        if m := re.fullmatch(r"(\w+) Spells", e.name):
            category = m[1]
            continue
        if re.fullmatch(r"counterspelling", e.name, re.I):
            break
        grids = [t for t in e.tables if {"RANGE", "TYPE", "DURATION", "DV"} <= set(t.labels)]
        if not grids:
            if category and not re.search("example", e.name, re.I):
                book.problem(f"p. {e.page - 1} {e.name}: a spell heading without its table")
            continue
        row = grids[0].rows[0] if grids[0].rows else {}
        where = f"p. {e.page - 1} {e.name}"
        keywords = [k for s in e.subtitles for k in v.split_list(s.strip("() "))]
        reach = re.fullmatch(r"(LOS|Touch|Self)\s*(\(A\))?", row.get("RANGE", ""))
        if not reach or len(grids[0].rows) != 1 or row.get("TYPE") not in ("P", "M") or row.get("DURATION") not in tuple("ISPL"):
            book.problem(f"{where}: {dict(row)}")
            continue
        damage = [d.strip() for d in row.get("DAMAGE", "").split(",") if d.strip()]
        book.add(
            "spells/spells", e.name, e.page, category,
            range=f"{reach[1]} (A)" if reach[2] else reach[1], area=bool(reach[2]), type=row["TYPE"], duration=row["DURATION"],
            drainValue=v.number(row["DV"]), damageType=damage[0] if damage else None,
            damageSpecial=True if "Special" in damage else None, keywords=keywords, **PROSE,
        )  # fmt: skip


def rituals(book, first=144, last=146):
    for e in book.section(first, last, "Rituals", "Conjuring"):
        m = re.match(r"(\d+)\b", e.labels().get("Threshold", ""))
        if not m:
            book.problem(f"p. {e.page - 1} {e.name}: no threshold")
            continue
        keywords = [k for s in e.subtitles for k in v.split_list(s.strip("() "))]
        book.add("spells/spells", e.name, e.page, "Rituals", threshold=int(m[1]), keywords=keywords, **PROSE)


def adept_powers(book, first=156, last=158):
    for e in book.section(first, last, "Adept Powers", "Mystic Adepts"):
        labels = e.labels()
        where = f"p. {e.page - 1} {e.name}"
        text = labels.get("Cost", "")
        fields = {}
        if m := re.fullmatch(r"([\d.]+) PP( per level)?", text.strip()):
            fields = {"points": m[1], "levels": "True" if m[2] else "False"}
        elif parts := re.findall(r"([A-Za-z ]+): ([\d.]+) PP per level", text):
            fields = {"levels": "True", "pointsBySkill": {n.strip().lower(): p for n, p in parts}}
        else:
            book.problem(f"{where}: cost {text!r}")
        activation = re.match(r"(Passive|(?:Minor|Major|Free) Action)\b", labels.get("Activation", ""))
        if not activation:
            book.problem(f"{where}: no activation")
        book.add("powers/powers", e.name, e.page, "Adept Power", activation=activation and activation[1], **fields, **PROSE)


def traditions(book, first=127, last=128):
    for e in book.section(first, last, "Traditions", "Recognizing Magic"):
        m = re.search(r"Tradition Attribute: (\w+)", " ".join(e.subtitles))
        if not m:
            book.problem(f"p. {e.page - 1} {e.name}: no tradition attribute")
            continue
        attribute = ATTRIBUTES[m[1].lower()].upper()
        book.add("traditions/traditions", e.name, e.page, "Tradition", traditionAttribute=attribute, drainAttributes=["WIL", attribute], **PROSE)


def mentors(book, first=162, last=166):
    powers = sorted((i["name"] for i in book.items if i["kind"] == "powers/powers"), key=len, reverse=True)
    for e in book.section(first, last, "Mentor Spirit Archetypes", "Initiation"):
        labels = e.labels()
        if not {"All", "Magician", "Adept"} <= set(labels):
            book.problem(f"p. {e.page - 1} {e.name}: advantages missing")
            continue
        given = []
        text = labels["Adept"]
        name = next((p for p in powers if re.sub(r"\s*\(.*", "", p).lower() in text.lower()), None)
        if name and re.search(r"\bfree\b", text, re.I):
            m = re.search(r"(\d+) free (levels?|\w+)", text)
            given = [{"name": name, "levels" if m and m[2].startswith("level") else "count": int(m[1]) if m else 1}]
        else:
            book.note(f"p. {e.page - 1} {e.name}: the adept advantage names no power")
        similar = v.split_list(labels.get("Similar Archetypes", ""))
        book.add("mentors/mentors", e.name, e.page, "Mentor Spirit", similarArchetypes=similar, adeptPowers=given, **PROSE)


def stat_text(t):
    """The labelled lines under a stat block."""
    joined, out = "", {}
    for f in sorted(t.lines, key=lambda f: (round(f.y0), f.x0)):
        joined = layout.join_markup(joined, f.markup.strip()) if joined else f.markup.strip()
    parts = re.split(r"<b>\s*([^<:]+):\s*</b>|<b>\s*([^<:]+)</b>\s*:", joined)
    for i in range(1, len(parts) - 2, 3):
        out[(parts[i] or parts[i + 1]).strip()] = clean(parts[i + 2])
    return out


def initiative(text):
    return re.sub(r"[\[\]]", "", text).replace("–", "-").strip()


def spirits(book, first=147, last=148):
    for e in book.section(first, last, "Types of Spirits", "Spirit Mindlink"):
        where = f"p. {e.page - 1} {e.name}"
        stats = next((t for t in e.tables if "B" in t.labels), None)
        more = next((t for t in e.tables if "MOVE" in t.labels), None)
        if not stats or not more or not stats.rows or not more.rows:
            book.problem(f"{where}: stat block missing")
            continue
        fields = {}
        for label, cell in stats.rows[0].items():
            fields[SHORT[label]] = str(book_formula(book, where, cell))
        if len(fields) != 10:
            book.problem(f"{where}: {len(fields)} attributes")
        head = more.rows[0]
        m = re.fullmatch(r"([\d.]+)/([\d.]+)/\+([\d.]+)", head.get("MOVE", "").replace(" ", ""))
        if m:
            fields |= {"walkM": v.number(m[1]), "sprintM": v.number(m[2]), "sprintPerHitM": v.number(m[3])}
        else:
            fields["movementText"] = head.get("MOVE")
            book.problem(f"{where}: movement {head.get('MOVE')!r}")
        # This cell stands left of its heading, so it is read as a line of its own.
        cells = [head.get("AC", ""), *(r.get("", "") for r in more.rows)]
        fields["actions"] = next((c for c in cells if re.fullmatch(r"A\d+, ?I\d+", c)), None)
        if not fields["actions"]:
            book.problem(f"{where}: no actions")
        fields["conditionMonitor"] = str(book_formula(book, where, head.get("CM", "")))
        lines = stat_text(more)
        fields["initiative"] = initiative(lines.pop("Initiative", ""))
        fields["astralInitiative"] = initiative(lines.pop("Astral Initiative", ""))
        fields["defenseRating"] = str(book_formula(book, where, lines.pop("Defense Rating", "")))
        for label, key in (("Skills", "skillList"), ("Powers", "powerList"), ("Weaknesses", "weaknessList"), ("Optional Powers", "optionalPowerList")):
            if label in lines:
                fields[key] = v.split_list(lines.pop(label))
            else:
                book.note(f"{where}: no {label.lower()} printed")
        fields["attacks"] = attacks(book, where, lines.pop("Attacks", ""))
        for label in lines:
            book.problem(f"{where}: line {label!r} not understood")
        book.add("traditions/spirits", re.sub(r"\s*\(.*", "", e.name), e.page, "Spirits", **fields)


def book_formula(book, where, text):
    try:
        return v.simple(text)
    except v.Unreadable as e:
        book.problem(f"{where}: {e}")
        return text


def attacks(book, where, text):
    out = []
    for m in re.finditer(r"([^\[\]]+?)\s*\[\(?DV\s*(.+?),?\s*Attack Ratings?\s*([^\]]+)\]", text):
        out.append({"name": m[1].strip(" ,;"), "damageText": m[2].strip(), "attackRatingsText": m[3].strip()})
        try:
            out[-1] |= {k: x for k, x in v.attack_ratings(m[3]).items() if k == "attackRatings"}
        except v.Unreadable as e:
            book.problem(f"{where} {m[1]}: {e}")
    if text and not out:
        book.problem(f"{where}: attacks not understood: {text!r}")
    return out


def critter_powers(book, first=220, last=228):
    for e in book.section(first, last, "Powers", "Weaknesses"):
        grids = [t for t in e.tables if {"TYPE", "ACTION", "RANGE", "DURATION"} <= set(t.labels)]
        if len(grids) != 1 or len(grids[0].rows) != 1 or len(grids[0].rows[0]) != 4:
            book.problem(f"p. {e.page - 1} {e.name}: a power heading without its table")
            continue
        row = grids[0].rows[0]
        book.add("critterpowers/powers", e.name, e.page, "Critter Power", type=row["TYPE"], action=row["ACTION"], range=row["RANGE"], duration=row["DURATION"], **PROSE)


def companion_critter_powers(book):
    for e in book.section(114, 114, "New Critter Powers"):
        labels = e.labels()
        if not {"Type", "Action", "Range", "Duration"} <= set(labels):
            book.problem(f"p. {e.page - 1} {e.name}: a power without its values")
            continue
        book.add("critterpowers/powers", e.name, e.page, "Critter Power", **{k.lower(): labels[k] for k in ("Type", "Action", "Range", "Duration")}, **PROSE)


def metamagics(book, first=167, last=168):
    for e in book.section(first, last, "Metamagics"):
        name = re.sub(r"\s*\(Adepts Only\)", "", e.name, flags=re.I)
        book.add("metamagic/metamagics", name, e.page, "Metamagic", adeptsOnly=True if name != e.name else None, **PROSE)


def complex_forms(book, first=189, last=191):
    for e in book.section(first, last, "Complex Forms", "Sprites"):
        rows = [r for t in e.tables if "FADE VALUE" in t.labels for r in t.rows]
        where = f"p. {e.page - 1} {e.name}"
        if len(rows) != 1 or rows[0].get("DURATION", "").upper() not in tuple("IPS"):
            book.problem(f"{where}: no fade value")
            continue
        fade = rows[0]["FADE VALUE"]
        if fade in v.NONE:
            book.note(f"{where}: no fade value printed")
        book.add(
            "complexforms/complexforms", e.name, e.page, "Complex Form",
            fadeValue=None if fade in v.NONE else v.number(fade), duration=rows[0]["DURATION"].upper(), **PROSE,
        )  # fmt: skip


def sprites(book, first=193, last=195):
    for e in book.section(first, last, "Types of Sprites", "Sprite Powers"):
        where = f"p. {e.page - 1} {e.name}"
        t = next((t for t in e.tables if "SLEAZE" in t.labels), None)
        row = t.rows[0] if t and t.rows else {}
        fields = {}
        joint = row.get("DATA PROC FIREWALL", "").split()
        cells = {
            "attack": row.get("ATTACK"), "sleaze": row.get("SLEAZE"), "res": row.get("RES"),
            "dataProcessing": row.get("DATA PROC") or (joint[0] if len(joint) == 2 else None),
            "firewall": row.get("FIREWALL") or (joint[1] if len(joint) == 2 else None),
        }  # fmt: skip
        for key, cell in cells.items():
            if cell is None:
                book.problem(f"{where}: no {key}")
            else:
                fields[key] = str(book_formula(book, where, cell))
        fields["initiative"] = initiative(row.get("INIT", ""))
        text = " ".join(clean(p) for p in e.paragraphs())
        for label, key in (("Skills", "skillList"), ("Powers", "powerList")):
            m = re.search(rf"{label}:\s*([^;.]+)", text)
            if m:
                fields[key] = v.split_list(m[1])
            else:
                book.problem(f"{where}: no {label.lower()}")
        book.add("streams/spirits", e.name, e.page, "Sprites", **fields)
    for e in book.section(first, last, "Sprite Powers", "Submersion"):
        book.add("critterpowers/powers", e.name, e.page, "Sprite Power", **PROSE)


def echoes(book):
    for e in book.entries(195, 195):
        if e.name == "Echoes":
            labelled_list(book, e, "echoes/echoes", "Echo")
        elif re.match("Increased Maximum", e.name):
            book.add("echoes/echoes", e.name, e.page, "Submersion", **PROSE)


def programs(book):
    for e in book.section(184, 184, "Programs"):
        labelled_list(book, e, "programs/programs", e.name)
