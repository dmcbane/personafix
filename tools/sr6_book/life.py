"""Drugs, lifestyles, contacts and the Companion's other ways to build a character. See kinds.py."""

import re

import layout
import values as v
from kinds import PROSE, labelled_list, plain, shared
from layout import clean


def drugs(book, first=121, last=125):
    prices = {}
    for t in book.tables(312, title="toxins and drugs"):
        for row in t.rows:
            prices[plain(row[t.labels[0]])] = (row, t)
    if not prices:
        book.problem("p. 312: no prices for toxins and drugs")
    category = ""
    for e in book.entries(first, last):
        if e.name in ("Toxins", "Drugs"):
            category = e.name
            continue
        labels = e.labels()
        if not category or "Vector" not in labels:
            continue
        where = f"p. {e.page - 1} {e.name}"
        effect = labels.get("Effect") or labels.get("Effects") or ""
        fields = {"vector": v.split_list(labels["Vector"]), "speedText": labels.get("Speed"), "durationText": labels.get("Duration")}
        parts = v.split_list(effect)
        changes = []
        for p in parts:
            if m := re.fullmatch(r"([+–-]\d+)(D6)? (.+)", p):
                changes.append({"value": v.number(m[1]), "dice": bool(m[2]), "target": m[3]})
        fields["modifiers"] = changes
        fields["statuses"] = [p for p in parts if re.search("status$", p)]
        fields["damageTypes"] = [p[0] for p in parts if re.fullmatch("(Stun|Physical) Damage", p, re.I)]
        if len(parts) > len(changes) + len(fields["statuses"]) + len(fields["damageTypes"]):
            fields |= PROSE
        names = [(e.name, labels.get("Power", ""))]
        if m := re.fullmatch(r"(.+?) \(((?:[IVX]+(?:, )?)+)\)", e.name):  # several strengths in one entry
            power = dict(p.split() for p in labels["Power"].split(";"))
            names = [(f"{m[1]} {s}", power.get(s, "")) for s in m[2].split(", ")]
        for name, power in names:
            row, t = prices.pop(plain(name), ({}, None))
            if not row:
                book.problem(f"{where}: no price for {name!r}")
            try:
                strength = {"power": v.number(power)}
            except v.Unreadable:
                strength = {"powerText": power}
                book.note(f"{where}: power is not a number: {power!r}")
            cells = {k: x for k, x in row.items() if k in ("COST", "AVAILABILITY")}
            book.add("drugs/drugs", name, e.page, category, **fields, **strength, **shared(book, where, cells))
    for row, t in prices.values():
        book.problem(f"p. 312 {row[t.labels[0]]}: a price without an entry")


def lifestyles(book, page=57):
    for e in book.entries(56, 57):
        m = re.search(r"Cost: (Free|([\d,]+) nuyen a month)", " ".join(e.subtitles))
        if m:
            book.add("lifestyles/lifestyles", e.name, e.page, "Lifestyle", cost=_digits(m[2]) if m[2] else "0", **PROSE)


def _digits(text):
    return text.replace(",", "")


def lifestyle_parts(book):
    category = ""
    for e in book.entries(178, 183):
        m = re.fullmatch(r"(\w+) \((\d+) LP\)", e.name)
        if m:
            book.add("lifestyles/components", f"{category}: {m[1]}", e.page, category, level=m[1], lp=int(m[2]), **PROSE)
        elif e.name in ("Necessities", "Comforts", "Security", "Entertainment", "Space"):
            category = e.name
    for start, stop, category in (("Positive Qualities", "Negative Qualities", "Positive"), ("Negative Qualities", None, "Negative")):
        for e in book.section(184, 189, start, stop):
            text = e.labels().get("Cost", "")
            m = re.match(r"([–-]?\d+) LP(/level)?", text, re.I)
            if not m:
                book.problem(f"p. {e.page - 1} {e.name}: cost {text[:40]!r}")
                continue
            fields = {"lp": v.number(m[1]), "perLevel": True if m[2] else None}
            if levels := re.match(r"[^.]*?\(maximum (\d+) levels\)", text):
                fields["maxLevel"] = int(levels[1])
            elif m[2]:
                numbered = [int(n) for p in e.paragraphs() for n in re.findall(r"\bLevel (\d)[a-z]?:", clean(p))]
                fields["maxLevel"] = max(numbered) if numbered else None
            if other := re.findall(r"([–-]?\d+) LP \(([^)]+)\)", text.split(". ")[0]):
                fields["lpByOption"] = {name: v.number(lp) for lp, name in other}
            elif pair := re.match(r"(\d+) LP/(\d+) LP", text):
                fields["lpOptions"] = [int(pair[1]), int(pair[2])]
            book.add("lifestyles/qualities", e.name, e.page, category, **fields, **PROSE)
    t = book.table(189, "lifestyle points")
    level = ""
    for row in t.rows:
        points, price = row["LIFESTYLE POINTS"], _digits(row["COST"])
        level = row.get("LIFESTYLE LEVEL", level)
        fields = {"cost": price.lstrip("+"), "level": level}
        if points.startswith("+"):
            fields["eachPointAbove"] = True
        else:
            fields["points"] = [v.number(p) for p in points.split("/")]
        book.add("lifestyles/points", f"{points} points", t.page, "Lifestyle Points", **fields)


def contacts(book, first=162, last=172):
    seen = 0
    for e in book.entries(first, last):
        labels = e.labels()
        rating = labels.get("Typical Connection Rating")
        if rating is None:
            continue
        seen += 1
        text = labels.get("Type") or labels.get("Types") or ""
        m = re.match(r"(\w+)(?:\s*\((?:also )?([^)]*)\))?", text)
        if not m:
            book.problem(f"p. {e.page - 1} {e.name}: type {text!r}")
            continue
        also = [a.strip() for a in re.split(r",|\bor\b|\band\b", m[2] or "") if a.strip()]
        fields = {"connection": v.number(rating.strip(" .")), "type": m[1], "alsoTypes": also}
        if also and re.match("any", also[0]):
            fields["alsoTypes"], fields["alsoTypesText"] = [], m[2]
        book.add("contacts/contacts", e.name, e.page, "Contact", similarContacts=v.split_list(labels.get("Similar Contacts", "").strip(". ")), **fields)
    if not seen:
        book.problem(f"p. {first}-{last}: no contacts")
    types = next((e for e in book.entries(160, 161) if e.name == "Contact Types"), None)
    if types:
        labelled_list(book, types, "contacts/types", "Contact Type")


def group_contacts(book, page=176):
    pages = [book.page(page)]
    e = next((e for e in layout.read_entries(pages) if e.name == "Sample Group Contacts"), None)
    if not e:
        book.problem(f"p. {page}: no group contacts")
        return
    labels = [clean(p) for p in e.paragraphs()]
    types = [p.split(":", 1)[1].strip() for p in labels if p.startswith("Type:")]
    ratings = [v.number(p.split(":", 1)[1]) for p in labels if p.lower().startswith("connection rating:")]
    names = e.subtitles
    grids = [t for t in e.tables if "SCOPE" in t.labels]
    if not len(names) == len(types) == len(ratings) == len(grids):
        book.problem(f"p. {page} group contacts: {len(names)} names, {len(types)} types, {len(ratings)} ratings, {len(grids)} tables")
        return
    for name, kind, rating, t in zip(names, types, ratings, grids, strict=True):
        row = t.rows[0]
        book.add(
            "contacts/groups", name, t.page, "Group Contact", type=kind, connection=rating,
            membership=v.number(row["MEM."]), scope=v.number(row["SCOPE"]), resources=v.number(row["RESOURCES"]),
            magic=v.number(row["MAGIC"]), matrix=v.number(row["MATRIX"]),
        )  # fmt: skip


def creation_methods(book):
    """Numbers of the other ways to build a character, which stand in running text."""
    def text_of(name):
        e = next((e for e in book.entries(27, 29) if re.fullmatch(name, e.name, re.I)), None)
        if not e:
            book.problem(f"p. 27-29: no section {name!r}")
            return "", 28
        return " ".join(clean(p) for p in e.paragraphs()), e.page

    def numbers(name, patterns):
        text, page = text_of(name)
        out = {}
        for key, pattern in patterns.items():
            m = re.search(pattern, text, re.I)
            if m:
                out[key] = v.number(m[1])
            else:
                book.problem(f"p. {page - 1} {name}: {key} not found")
        return out, page

    text, page = text_of("Sum-to-Ten")
    costs = {}
    for letter in "ABCDE":
        m = re.search(rf"\b(?:priority )?{letter} costs (no|\d+) points?", text)
        if m:
            costs[letter] = 0 if m[1] == "no" else int(m[1])
    if len(costs) != 5:
        book.problem(f"p. {page - 1} Sum-to-Ten: costs for {sorted(costs)} only")
    book.add("creation/methods", "Sum-to-Ten", page, "Creation Method", points=10, pointsByPriority=costs, **PROSE)
    fields, page = numbers("Point Buy", {"characterPoints": r"(\d+) CP", "customizationKarma": r"(\d+) points of customization Karma"})
    for section, patterns in (
        ("Choose Mundane, Awakened, or Emerged", {"awakenedOrEmergedCost": r"Emerged: (\d+) CP", "adeptPowerPointCost": r"\(PP\) for (\d+) CP", "mysticAdeptPowerPointCost": r"\((\d+) CP each for mystic"}),
        (r"Purchase Special/\s*Metatype Adjustment Points with CP", {"freeAdjustmentPoints": r"start with (\d+)", "maxAdjustmentPointsBought": r"up to (\d+)", "adjustmentPointCost": r"at (\d+) CP"}),
        ("Purchase Attributes with CP", {"freeAttributePoints": r"start with (\d+)", "maxAttributePointsBought": r"up to (\d+)", "attributePointCost": r"for (\d+) CP"}),
        ("Purchase Skills with CP", {"freeSkillPoints": r"start with (\d+)", "maxSkillPointsBought": r"up to (\d+)", "skillPointCost": r"cost of (\d+) CP"}),
        ("Purchasing Resources with CP", {"freeNuyen": r"start with ([\d,]+)", "maxNuyenBought": r"up to ([\d,]+)", "nuyenPerPoint": r"at ([\d,]+) nuyen per CP"}),
    ):  # fmt: skip
        more, _ = numbers(section, patterns)
        fields |= more
    book.add("creation/methods", "Point Buy", page, "Creation Method", **fields, **PROSE)
    book.add("creation/methods", "Life Path", 31, "Creation Method", modulesKind="lifemodules/modules", **PROSE)


def life_modules(book, first=33, last=48):
    for start, stop, category in (("Choices Life Modules", "Event Life Modules", "Career"), ("Event Life Modules", "Life Path Example", "Event")):
        for e in book.section(first, last, start, stop):
            life_module(book, e, category)


NUMBERS = {"one": 1, "two": 2, "three": 3, "four": 4}


def life_module(book, e, category):
    where = f"p. {e.page - 1} {e.name}"
    only = re.search(r"\s*\(?\b(Adepts|Awakened|Emerged|Technomancers) only\)?", e.name)
    name = e.name[: only.start()] if only else e.name
    choices, fields, others = [], {}, 0
    paragraphs = [clean(p) for p in e.paragraphs()]
    for p in paragraphs:
        label, _, rest = p.partition(":")
        rest = rest.strip()
        gives = re.match(r"\+\s*(\d+) (?:to )?(.+)", rest if label.lower().startswith("choose") else p)
        if gives:
            word = label.lower().removeprefix("choose ").strip() if label.lower().startswith("choose") else "one"
            count = NUMBERS.get(word)
            if count is None:
                book.problem(f"{where}: how many to choose: {label!r}")
            # A choice may end in money instead of an attribute.
            options = [o.strip(" .") for o in re.split(r",\s*(?:or\s+)?(?!\d{3})|\s+or\s+", gives[2]) if o.strip(" .")]
            options = [re.sub(r"/\s+", "/", o) for o in options]
            if len(options) == 1 and (m := re.fullmatch(r"(two|three|four) different skills", options[0])):
                count, options = NUMBERS[m[1]], ["any skill"]
            choices.append({"choose": count, "bonus": int(gives[1]), "options": options})
        elif label == "Resources" and (m := re.match(r"\+([\d,]+) nuyen", rest)):
            fields["nuyen"] = v.number(m[1])
        elif label == "Contact Points" and (m := re.match(r"(\d+)", rest)):
            fields["contactPoints"] = int(m[1])
        elif label == "Contact Types":
            fields["contactTypes"] = v.split_list(re.split(r"\s+One rank", rest)[0])
        elif re.match("Knowledge skills?", label):
            m = re.search(r"choose (?:any |up to )?(\w+)", p, re.I)
            fields["knowledgeSkills"] = NUMBERS.get(m[1]) if m else 1
            if fields["knowledgeSkills"] is None:
                book.problem(f"{where}: how many knowledge skills: {p[:60]!r}")
            fields["knowledgeSkillSuggestions"] = [] if re.match("choose", rest, re.I) else [re.sub("^or ", "", s) for s in v.split_list(rest)]
        elif re.match("Choose an alignment", label, re.I):
            fields["alignments"] = [re.sub(r"^or |(?<=/)\s+", "", a) for a in v.split_list(rest)]
        elif m := re.search(r"should be preceded by (?:an? |the )?(.+?)(?: life)? module", p):
            fields["precededBy"] = re.split(r" or (?:the )?", re.sub(r"/\s+", "/", m[1]))
        elif re.match("One rank in any language skill", p, re.I):
            fields["languageRanks"] = 1
        elif m := re.search(r"\bacquire (?:one|a) (positive|negative)( or negative)? quality", p, re.I):
            fields["mayAcquireQuality"] = [m[1].title()] + (["Negative"] if m[2] else [])
        elif re.search(r"\+\s*\d|\d+ nuyen", p):
            book.problem(f"{where}: line not understood: {p[:80]!r}")
        elif choices or fields:  # below the introduction, so it matters
            others += 1
            book.note(f"{where}: a line that only the book's text describes: {p[:60]!r}")
    if others:
        fields["linesInProse"] = others
    if not choices and "nuyen" not in fields:
        book.note(f"{where}: grants only described in prose")
    book.add(
        "lifemodules/modules", name, e.page, category, requires=only[1] if only else None,
        choices=choices, **fields, **PROSE,
    )  # fmt: skip
