"""Priorities, metatypes, skills and qualities. See kinds.py."""

import re

import values as v
from kinds import ATTRIBUTES, PROSE, SHORT, plain, title_case
from layout import clean


def priorities(book, page=64):
    t = book.table(page, r"^priority table$")
    for row in t.rows:
        letter = row.get("PRIORITY", "")
        where = f"p. {page} priority {letter}"
        if letter not in tuple("ABCDE") or len(row) != 6:
            book.problem(f"{where}: incomplete row")
            continue
        races = re.fullmatch(r"(.+?)\s*\((\d+)\)", row["METATYPE (ADJUSTMENT POINTS)"])
        talents = []
        if row["MAGIC OR RESONANCE"].lower() == "mundane":
            talents.append({"name": "Mundane"})
        else:
            for part in row["MAGIC OR RESONANCE"].split(","):
                m = re.fullmatch(r"\s*(.+?):\s*(\d+)\s+(Magic|Resonance)\s*", part)
                if m:
                    talents.append(
                        {"name": m[1], "attribute": ATTRIBUTES[m[3].lower()].upper(), "rating": int(m[2])}
                    )
                else:
                    book.problem(f"{where}: talent {part!r}")
        if not races:
            book.problem(f"{where}: metatypes {row['METATYPE (ADJUSTMENT POINTS)']!r}")
            continue
        columns = {
            "Heritage": {
                "adjustmentPoints": int(races[2]),
                "metatypeNames": [r.strip() for r in races[1].split(",")],
            },
            "Attributes": {"attributePoints": v.number(row["ATTRIBUTES"])},
            "Skills": {"skillPoints": v.number(row["SKILLS"])},
            "Talent": {"talentOptions": talents},
            "Resources": {"nuyen": v.number(row["RESOURCES"].rstrip("¥"))},
        }
        for category, fields in columns.items():
            book.add("priorities/priorities", f"{letter} - {category}", t.page, category, value=letter, **fields)


def racial_qualities(text):
    """`Tough Nose 2, Allergy (Soap, Mild)` -> names with their level or choice."""
    out = []
    for part in v.split_list(text):
        part = part.strip(" .")
        if part.lower() == "none":
            continue
        if out and re.match(r"\d[\d.]*/", part):  # a second movement rate
            out[-1] |= {k: f"{out[-1][k]}, {part}" for k in ("text", "detail")}
            continue
        q = {"text": part}
        m = re.fullmatch(r"([^(:]+?)\s*(?:\((.*)\)|(\d+)|:\s*(.*))?", part)
        q["name"] = m[1].strip() if m else part
        detail = m and (m[2] or m[3] or m[4])
        if detail and re.fullmatch(r"\d+", detail):
            q["level"] = int(detail)
        elif detail:
            q["detail"] = detail
        out.append(q)
    return out


def metatype_rows(book, tables):
    """Attribute rows, each followed by a line with the racial qualities."""
    out = []
    for t in tables:
        name = next((x for x in ("NAME", "Metatype") if x in t.labels), "")
        for row in t.rows:
            if name in row:
                attributes = {}
                for label in t.labels:
                    key = SHORT.get(label) or ATTRIBUTES.get(label.lower())
                    if label == name:
                        continue
                    where = f"p. {t.page - 1} {row[name]} {label}"
                    if key and label in row:
                        attributes[key] = book.read(where, v.span, row[label])
                    else:
                        book.problem(f"{where}: missing")
                out.append({"name": row[name], "attributes": attributes, "page": t.page, "title": t.title})
            elif out and (m := re.match(r"Racial (?:Qualities|Traits):\s*(.*)", row.get("", ""))):
                text, star, footnote = m[1].partition("*")
                out[-1]["racialQualities"] = racial_qualities(text)
                if star:
                    out[-1]["attributesAdjusted"] = True
            else:
                book.problem(f"p. {t.page - 1} {t.title}: row not understood: {dict(row)}")
    for r in out:
        if "racialQualities" not in r:
            book.problem(f"p. {r['page'] - 1} {r['name']}: no racial qualities")
    return out


def metatypes(book, page=64):
    points = {}
    for t in book.tables(page, title=r"^priority table$"):
        for row in t.rows:
            m = re.fullmatch(r"(.+?)\s*\((\d+)\)", row.get("METATYPE (ADJUSTMENT POINTS)", ""))
            for name in m[1].split(",") if m else ():
                points.setdefault(name.strip(), {})[row["PRIORITY"]] = int(m[2])
    for r in metatype_rows(book, book.tables(page, title="metatype attributes")):
        name = r.pop("name")
        r.pop("title")
        full = {p: points.get(name, {}).get(p) for p in "ABCDE"}
        book.add("metatypes/metatypes", name, r.pop("page"), "Metahuman", karma="0", adjustmentPoints=full, **r)


GROUPS = {"dwarf": "Dwarf", "elf": "Elf", "human": "Human", "ork": "Ork", "troll": "Troll"}


def variant_details(book, page=91):
    """Height, weight, Karma and adjustment points; the attribute tables come separately."""
    out = {}
    t = book.table(page, "General Info")
    for row in t.rows:
        name = row.get("METAVARIANT", "")
        if len(row) == 1:
            continue  # the line that introduces the metasapients
        points = {}
        for label, cell in row.items():
            if m := re.search(r"PRIORITY ([A-E])$", label):
                points[m[1]] = None if cell in v.NONE else v.number(cell)
        if len(points) != 5:
            book.problem(f"p. {page} {name}: {len(points)} priorities")
        karma = [v.number(k) for k in row["CUSTOMIZATION KARMA"].split("/")]
        out[name] = {
            "karma": str(karma[0]),
            "karmaByOption": karma if len(karma) > 1 else None,
            "averageHeightM": v.number(row["AVERAGE HEIGHT (M)"]),
            "averageWeightKg": v.number(row["AVERAGE WEIGHT (KG)"]),
            "adjustmentPoints": points,
        }
    return out


def metavariants(book, page=91):
    details = {
        plain(book.aliases.get(n, n)): (n, d) for n, d in variant_details(book, page).items()
    }
    seen = set()
    for r in metatype_rows(book, book.tables(page, page + 1, title="Variant Attribute Ranges")):
        name, title = r.pop("name"), r.pop("title")
        base = next((b for g, b in GROUPS.items() if title.lower().startswith(g)), None)
        printed, extra = details.get(plain(name), (name, None))
        if extra is None:
            book.problem(f"p. {page} {name}: in the attribute table only")
            extra = {}
        seen.add(plain(name))
        book.add(
            "metatypes/metatypes", name, r.pop("page"), "Metavariant" if base else "Metasapient",
            metatypeOf=base, **(r | extra),
            otherSpelling=printed if printed != name else None,
        )  # fmt: skip
    for key, (name, d) in details.items():
        if key not in seen and name not in GROUPS.values():
            book.problem(f"p. {page} {name}: in the points table only")
        if name in GROUPS.values():
            book.base_details = getattr(book, "base_details", {}) | {name: d}


def infected(book, page=109):
    for t in book.tables(page, title="infected metatype attributes"):
        for row in t.rows:
            maxima = {SHORT[k]: v.number(row[k]) for k in SHORT if k in row}
            if len(maxima) != 8:
                book.problem(f"p. {page} {row.get('TYPE')}: {len(maxima)} attributes")
            book.add(
                "metatypes/infected", f"{row['TYPE']} ({row['BASE']})", t.page, "Infected",
                infectedAs=row["TYPE"], metatypeOf=row["BASE"], maximum=maxima,
            )  # fmt: skip
    for t in book.tables(page, title="infected optional powers"):
        for row in t.rows:
            name, karma = row.get("QUALITY", ""), row.get("KARMA", "")
            per = re.search(r"\(per (\w+)\)", name)
            name = re.sub(r"\s*\(per \w+\)", "", name)
            book.add(
                "metatypes/infectedpowers", name, t.page, "Optional Power",
                karma=str(v.number(karma)), perLevel=True if per else None, **PROSE,
            )  # fmt: skip


def changelings(book, page=117):
    for t in book.tables(page, title="changelings"):
        for row in t.rows:
            karma = row.get("KARMA", row.get("KARMA COST", ""))
            book.add(
                "metatypes/changelings", row["TYPE"], t.page, title_case(t.title),
                karma=str(v.number(karma)),
                metatypesText=row["METATYPE"],
                positiveQualities=racial_qualities(row["POSITIVE METAGENIC QUALITIES"]),
                negativeQualities=racial_qualities(row["NEGATIVE METAGENIC QUALITIES"]),
            )  # fmt: skip


def skills(book, first=92, last=97):
    for e in book.section(first, last, "Show Your Talents", "Social Test Edge"):
        labels = e.labels()
        if not labels:
            continue  # a heading inside a skill
        where = f"p. {e.page - 1} {e.name}"
        specs = labels.get("Specialization") or labels.get("Specializations")
        linked = next((labels[k] for k in ("Primary Linked Attribute", "Linked Attribute", "Primary Attribute") if k in labels), "")
        second = labels.get("Secondary Linked Attribute") or labels.get("Secondary Linked Attributes")
        attribute = ATTRIBUTES.get(re.match(r"\w*", linked)[0].lower())
        if not specs or not attribute or labels.get("Untrained") not in ("Yes", "No"):
            book.problem(f"{where}: specializations, attribute or untrained use missing")
        others = []
        for part in (second or "").split(";"):
            m = re.match(r"\s*(\w+)\b", part)
            if m and m[1].lower() in ATTRIBUTES:
                others.append(ATTRIBUTES[m[1].lower()].upper())
            elif part.strip():
                book.problem(f"{where}: second attribute {part!r}")
        fixed = [] if re.match("see below", specs or "", re.I) else v.split_list(specs or "")
        free = [s for s in fixed if re.match("by environment", s, re.I)]
        book.add(
            "skills/skills", e.name, e.page, "Active Skill",
            attribute=(attribute or "").upper(),
            otherAttributes=others,
            untrained=labels.get("Untrained") == "Yes",
            specializations=[s for s in fixed if s not in free],
            freeSpecialization=True if free or not fixed else None,
            effectInProse=True if others else None,  # when the other attributes are used
        )  # fmt: skip


def karma_value(text):
    m = re.match(r"(\d+)\s*Karma\b", text)
    return int(m[1]) if m else None


def level_range(name, text):
    """Levels from a name such as `Something (1 to 4)` or a cost such as `(max level 3)`."""
    name, rating = v.rated_name(name)
    fields = {}
    if rating:
        fields = {"minLevel": int(rating["minrating"]), "maxLevel": int(rating["rating"])}
    elif m := re.search(r"max(?:imum)?\s*(?:level\s*)?(\d+)", text):
        fields = {"minLevel": 1, "maxLevel": int(m[1])}
    return name, fields


def quality(book, e, category, kind="qualities/qualities", **extra):
    labels = e.labels()
    label = "Cost" if category == "Positive" else "Bonus"
    text = labels.get(label) or labels.get("Cost") or labels.get("Bonus")
    if text is None:  # a label that lost its bold type
        joined = " ".join(clean(p) for p in e.paragraphs())
        m = re.search(r"\b(?:Cost|Bonus):\s*(\d+ Karma[^.]*?)(?:\s*Game Effect|\s*$|(?<=Karma)\s)", joined)
        text = m[1] if m else None
    where = f"p. {e.page - 1} {e.name}"
    name, levels = level_range(e.name, text or "")
    fields = dict(extra) | levels | PROSE
    sign = -1 if category == "Negative" else 1
    amount = karma_value(text or "")
    if amount is not None:
        fields["karma"] = str(sign * amount)
        if re.search(r"per level|/level|\(per ", text, re.I):
            fields["perLevel"] = True
        if m := re.match(r"\d+ Karma per (?!level)(\w+)", text):
            fields["karmaPer"] = m[1]
        if m := re.match(r"(\d+)\s*to\s*(\d+)\s*Karma", text):
            fields["karma"] = None
    elif text and (m := re.match(r"(\d+)\s*to\s*(\d+)\s*Karma", text)):
        fields |= {"karmaFrom": sign * int(m[1]), "karmaTo": sign * int(m[2])}
    elif text and re.match("none", text, re.I):
        fields["karma"] = "0"
    elif prices := re.findall(r"([A-Z][\w ]*):\s*(\d+) Karma", text or ""):
        fields["prices"] = [{"label": label, "karma": sign * int(n)} for label, n in prices]
    elif text and re.search(r"\d", text):
        fields["karmaText"] = re.split(r"(?<=[a-z\d])\. ", text)[0][:60]
    else:
        fields["karmaMissing"] = True
        book.note(f"{where}: the book prints no Karma value")
    return book.add(kind, name, e.page, category, **fields)


def core_qualities(book, first=70, last=79):
    parts = (
        ("Positive", "Positive Qualities", "Negative Qualities"),
        ("Negative", "Negative Qualities", None),
    )
    for category, start, stop in parts:
        for e in book.section(first, last, start, stop):
            item = quality(book, e, category)
            allergy = [t for t in e.tables if "ALLERGEN" in t.labels]
            if allergy:
                item["allergenKarmaModifier"] = {}
                item["severityKarmaModifier"] = {}
                for row in allergy[0].rows:
                    less = 0 if row["BONUS MODIFIER"] in v.NONE else -v.number(row["BONUS MODIFIER"])
                    item["allergenKarmaModifier"][row["ALLERGEN"]] = less
                    item["severityKarmaModifier"][row["SEVERITY"]] = less
            for t in e.tables:
                if "WITHDRAWAL TIME" in t.labels:
                    item["withdrawalTime"] = [r["WITHDRAWAL TIME"] for r in t.rows]


def companion_qualities(book):
    for category, start, stop in (
        ("Positive", "Positive Qualities", "Negative Qualities"),
        ("Negative", "Negative Qualities", "Quality Paths"),
    ):
        for e in book.section(132, 142, start, stop):
            quality(book, e, category)
    path = ""
    for e in book.section(132, 142, "Quality Paths"):
        if m := re.match(r"Quality Path:\s*(.*)", e.name):
            path = title_case(m[1])
            continue
        labels = e.labels()
        category = "Negative" if "Bonus" in labels else "Positive" if "Cost" in labels else "Path Event"
        quality(book, e, category, qualityPath=path)


def metagenic_qualities(book, page=131):
    seen = set()
    for t in book.tables(page, title="metagenic qualities"):
        category = "Negative" if re.search("negative", t.title, re.I) else "Positive"
        for row in t.rows:
            name, karma = row.get("QUALITY"), row.get("KARMA")
            if not name or not karma:
                book.problem(f"p. {page} metagenic qualities: row not understood: {dict(row)}")
                continue
            if (name, row.get("CATEGORY")) in seen:
                book.note(f"p. {page} {name}: printed in both metagenic tables, the first one is used")
                continue
            seen.add((name, row.get("CATEGORY")))
            sign = -1 if category == "Negative" else 1
            fields = {"metagenic": True, "metagenicCategory": row.get("CATEGORY")} | PROSE
            numbers = [int(n) for n in re.findall(r"\d+", karma)]
            if numbers:
                fields["karma"] = str(sign * numbers[0])
                if len(numbers) > 1:
                    fields["karmaByOption"] = [sign * n for n in numbers]
            if per := re.search(r"\(per (\w+)\)", karma):
                fields["karmaPer"] = per[1]
                fields["perLevel"] = True if per[1] == "level" else None
            if not numbers:
                fields["karmaNotInTable"] = True
                if any(r.get("QUALITY", "").startswith(f"{name} (") for r in t.rows):
                    fields["isGroup"] = True
            if name.endswith("*"):
                fields["footnote"], name = True, name.rstrip("*")
            book.add("qualities/qualities", name, t.page, category, **fields)


def infected_qualities(book, page=108):
    for t in book.tables(page, page + 1, title=r"^(positive|negative) infected qualities"):
        category = "Negative" if re.search("negative", t.title, re.I) else "Positive"
        for row in t.rows:
            m = re.fullmatch(r"(\d+)\s*(\(see desc\.\))?", row.get("KARMA", ""))
            if not m:
                book.problem(f"p. {t.page - 1} {row}")
                continue
            sign = -1 if category == "Negative" else 1
            book.add(
                "qualities/qualities", row["QUALITY"], t.page, category, infected=True,
                karma=str(sign * int(m[1])), karmaVaries=True if m[2] else None, **PROSE,
            )  # fmt: skip
