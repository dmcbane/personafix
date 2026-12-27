"""Weapons, armor, equipment, implants, vehicles and magical goods. See kinds.py."""

import re

import layout
import values as v
from kinds import PROSE, merge, plain, shared, title_case


def split_variants(row, labels):
    """One printed row for two models, such as `Something I/II` at `77¥/88¥`."""
    name_key = labels[0]
    name = row.get(name_key, "")
    parts = [p.strip() for p in re.split(r"\s*/\s*", name)]
    priced = [k for k in ("COST", "AVAIL", "AVAILABILITY") if k in row]
    paired = any(re.fullmatch(r"[^/]+/[^/]*\d[^/]*", row[k]) and "month" not in row[k] and "Rating" not in row[k] for k in priced)
    if len(parts) != 2 or not paired:
        return [row]
    first, second = parts
    if second.startswith("w "):
        second = f"{first} {second}"
    else:
        second = " ".join(first.split()[:-1] + [second])
    out = []
    for i, n in enumerate((first, second)):
        r = layout.Row(row)
        r.indented = row.indented
        for k, cell in row.items():
            halves = [c.strip() for c in cell.split("/")]
            if len(halves) == 2 and k not in ("SEAT", "HAND (ON/ OFF ROAD)", "MODES", "ATTRIBUTES (D/F)", "ATTRIBUTES (A/S)"):
                r[k] = halves[i]
                if k == "COST" and "¥" not in r[k]:
                    r[k] += "¥"
        r[name_key] = n
        r.sharedRow = True
        out.append(r)
    return out


def footnotes(t):
    """Marks such as `*` and the greatest range they stand for."""
    found = {}
    for row in t.rows:
        for m in re.finditer(r"([*†‡])\s*max\w* range (?:is )?(\d+) meters", " ".join(row.values()), re.I):
            found[m[1]] = int(m[2])
    return found


def is_footnote(row):
    text = " ".join(row.values())
    return len(row) == 1 and (text.startswith(("*", "†")) or "" in row)


def item_rows(book, t):
    """Rows of an item table: footnotes left out, shared rows split, groups worked out."""
    name_key, parent, last = t.labels[0], None, None
    started = False
    for raw in t.rows:
        if is_footnote(raw):
            continue
        for row in split_variants(raw, t.labels):
            name = row.get(name_key)
            if not name:
                book.problem(f"p. {t.page - 1} {t.title}: a row without a name: {dict(row)}")
                continue
            if len(row) == 1:
                parent, last, started = name, None, False
                continue
            if row.indented and parent is None:
                parent, started = last, True
            elif not row.indented and (started or parent):
                parent, started = None, False
            started = started or row.indented
            yield row, name, parent if row.indented else None
            if not row.indented:
                last = name


def full_name(name, parent):
    if not parent:
        return name
    words = {w.rstrip("s") for w in parent.lower().split()}
    if words & {w.rstrip("s") for w in name.lower().split()} or len(name.split()) > 1:
        return name
    return f"{parent}: {name}"


def weapons(book):
    grids = book.tables(248, 260, needs=("WEAPON", "DV", "ATTACK RATINGS", "COST"))
    if len(grids) < 14:
        book.problem(f"p. 249-259: {len(grids)} weapon tables, expected 14 or more")
    for t in grids:
        marks, last = footnotes(t), None
        category = title_case(t.title)
        for row, name, _ in item_rows(book, t):
            last = weapon(book, t, row, name, category, marks, last)
    for t in book.tables(263, title="^explosives$", needs=("GRENADES",)):
        blast_rows(book, t, "Grenades", "{} grenade")
    for t in book.tables(264, title="rockets and missiles"):
        blast_rows(book, t, "Rockets and Missiles", "{}")


def weapon(book, t, row, name, category, marks, last):
    """Add the weapon of a row. Gives the weapon that rows without a price belong to."""
    where = f"p. {t.page - 1} {name}"
    star = re.search(r"([*†‡])$", name)
    name = name.rstrip("*†‡ ")
    fields = merge(
        shared(book, where, row),
        book.read(f"{where} damage", v.damage, row["DV"]),
    )
    if row["ATTACK RATINGS"] not in v.NONE:
        fields = merge(fields, book.read(f"{where} attack", v.attack_ratings, row["ATTACK RATINGS"]))
    if row.get("MODES", "") not in v.NONE:
        fields = merge(fields, book.read(f"{where} modes", v.modes, row["MODES"]))
    if row.get("AMMO", "") not in v.NONE:
        fields = merge(fields, book.read(f"{where} ammo", v.ammo, row["AMMO"]))
    if "TYPE" in row:
        fields["skillSpecialization"] = row["TYPE"]
    for mark in fields.pop("attackRatingMarks", []):
        if mark["mark"] in marks:
            fields["maxRangeMeters"] = marks[mark["mark"]]
        else:
            book.problem(f"{where}: mark {mark['mark']} has no footnote")
    if star:
        fields["footnote"] = True
        if star[1] in marks:
            fields["maxRangeMeters"] = marks[star[1]]
    if "Rating" in " ".join(row.values()):
        fields["rated"] = True
    item_name = name
    if row.get("AVAILABILITY") in v.NONE and row.get("COST") in v.NONE and last:
        item_name = f"{last}: {name}"
        fields["partOf"] = last
    else:
        last = name
    book.add("weapons/weapons", item_name, t.page, category, **fields)
    return last


def blast_rows(book, t, category, pattern):
    for row, name, _ in item_rows(book, t):
        where = f"p. {t.page - 1} {name}"
        fields = shared(book, where, row)
        blast = {}
        for key, label in (("groundZero", "DV GZ"), ("close", "DV CLOSE"), ("near", "DV NEAR")):
            cell = row.get(label, "")
            if m := re.fullmatch(r"B(I{1,3})", cell):
                blast[key] = {"damageText": cell, "status": "Blinded", "statusLevel": len(m[1])}
            elif cell not in v.NONE:
                blast[key] = book.read(f"{where} {label}", v.damage, cell)
        if blast:
            fields["blastDamage"] = blast
        if m := re.fullmatch(r"(\d+)\s*m", row.get("BLAST", "")):
            fields["blastRadiusM"] = int(m[1])
        elif row.get("BLAST", "") not in v.NONE and not re.match("as ", row["BLAST"], re.I):
            book.problem(f"{where} blast: {row['BLAST']!r}")
        note = row.get("NOTES", "")
        if m := re.fullmatch(r"([+-]\d+) to Attack Rating", note):
            fields["attackRatingModifier"] = int(m[1])
        elif note:
            fields |= PROSE
        book.add("weapons/weapons", pattern.format(name.rstrip("*")), t.page, category, **fields)


def other_weapon_stats(book):
    """Shields and implant weapons: attack numbers of things sold elsewhere."""
    for page, title, category in ((267, "helmets and shields", "Shields"), (290, "implant weapons stats", "Implant Weapons")):
        for t in book.tables(page, title=title):
            if "ATTACK RATINGS" not in t.labels:
                continue
            for row in t.rows:
                key = t.labels[0]
                where = f"p. {page} {row.get(key)}"
                if len(row) != 4:
                    book.problem(f"{where}: incomplete row {dict(row)}")
                    continue
                book.add(
                    "weapons/weapons", row[key], t.page, category,
                    soldAs="armor/armors" if category == "Shields" else "cyberware/cyberwares",
                    skillSpecialization=row["TYPE"],
                    **merge(book.read(where, v.damage, row["DV"]), book.read(where, v.attack_ratings, row["ATTACK RATINGS"])),
                )  # fmt: skip


def ammunition(book, page=262):
    t = book.table(page, "ammo types")
    for row in t.rows:
        where = f"p. {page} {row.get('TYPES')}"
        ar, dv = row["AR"], row["DV"]
        fields = {
            "attackRatingModifier": 0 if ar in v.NONE else v.number(ar),
            "damageModifier": 0,
            "costMultiplier": v.number(row["COST MULTIPLIER"].lstrip("x")),
        }
        if dv not in v.NONE:
            m = re.fullmatch(r"([+–-]\d+)?\s*([PS])?(?:\((e)\))?", dv)
            if m:
                fields["damageModifier"] = v.number(m[1]) if m[1] else 0
                fields["damageType"] = m[2]
                fields["damageElement"] = "electricity" if m[3] else None
            else:
                book.problem(f"{where} damage: {dv!r}")
        book.add("weapons/ammunition", row["TYPES"], t.page, "Ammunition", **fields, **PROSE)
    t = book.table(page, "ammo costs")
    for row in t.rows:
        name = row["CLASS"]
        fields = shared(book, f"p. {page} {name}", row)
        heading = re.search(r"PER (\d+) ROUNDS", " ".join(t.labels))
        if heading:
            fields.setdefault("costPer", int(heading[1]))
        else:
            book.problem(f"p. {page} {name}: no number of rounds for the price")
        book.add("weapons/ammunitionprices", name, t.page, "Ammunition Price", weaponClasses=[c.strip() for c in name.split("/")], **fields)


def accessories(book, page=261):
    t = book.table(page, "weapon accessories")
    for row, name, _ in item_rows(book, t):
        mount = row["MOUNT"]
        mounts = [] if mount in v.NONE else [m.strip() for m in mount.split(" or ")]
        fields = shared(book, f"p. {page} {name}", row)
        book.add("weapons/accessories", name, t.page, "Accessory", mounts=mounts, **fields, **PROSE)


def explosives(book, page=264):
    t = book.table(page, "explosive packages")
    tiers = []
    for row, name, _ in item_rows(book, t):
        cells = {k: x for k, x in row.items() if k != "RATING"}
        fields = shared(book, f"p. {page} {name}", cells)
        if m := re.fullmatch(r"(\d+)\s*[–-]\s*(\d+)", name):
            tiers.append({"minRating": int(m[1]), "maxRating": int(m[2])} | fields)
        else:
            book.add("gear/gears", name, t.page, "Explosives", **fields)
    if [x["minRating"] for x in tiers[1:]] != [x["maxRating"] + 1 for x in tiers[:-1]]:
        book.problem(f"p. {page} explosive packages: ratings have a gap")
    book.add(
        "gear/gears", "Explosive package", t.page, "Explosives", minrating="1",
        rating=str(tiers[-1]["maxRating"]) if tiers else None, byRating=tiers,
    )  # fmt: skip


def armor(book, page=266):
    for t in book.tables(265, 267, needs=("COST",)):
        title = t.title.lower()
        if title not in ("clothes", "armor", "armor modifications", "helmets and shields"):
            continue
        kind = "armor/mods" if "modif" in title else "armor/armors"
        last = None
        for row, name, _ in item_rows(book, t):
            fields = shared(book, f"p. {t.page - 1} {name}", row)
            capacity = fields.get("capacity", "")
            if row.get("AVAIL") in v.NONE and last:
                fields["partOf"], name = last, f"{last}: {name}"
            else:
                last = name
            if kind == "armor/mods":
                if capacity == "[Rating]":
                    fields["rated"] = True
                elif capacity and not capacity.startswith("["):
                    fields["capacity"] = f"[{capacity}]"  # printed without brackets
                    book.note(f"p. {t.page - 1} {name}: capacity printed without brackets, read as taken up")
                fields |= PROSE
            book.add(kind, name, t.page, title_case(t.title), **fields)


# printed page, title, category, pattern for names that mean nothing on their own
GEAR = [
    (267, "^commlinks$", "Commlinks", "{}"),
    (267, "^cyberdecks$", "Cyberdecks", "{}"),
    (268, "^accessories$", "Electronics Accessories", "{}"),
    (269, "^rfid tags$", "RFID Tags", "{}"),
    (271, "^communications and countermeasures$", "Communications and Countermeasures", "{}"),
    (272, "^software$", "Software", "{}"),
    (273, "^credsticks$", "ID and Credit", "{} credstick"),
    (273, "^identification$", "ID and Credit", "{}"),
    (274, "^tools$", "Tools", "Tool {}"),
    (274, "^optical and imaging devices$", "Optical and Imaging Devices", "{}"),
    (275, "^visual enhancements$", "Visual Enhancements", "{}"),
    (276, "^audio enhancements$", "Audio Enhancements", "{}"),
    (276, "^auditory devices$", "Auditory Devices", "{}"),
    (277, "^sensors$", "Sensors", "{}"),
    (278, "^security and restraints$", "Security Devices", "{}"),
    (279, "^breaking and entering gear$", "Breaking and Entering Gear", "{}"),
    (279, "^industrial chemicals$", "Industrial Chemicals", "{}"),
    (280, "^survival gear$", "Survival Gear", "{}"),
    (281, "^grapple gun$", "Grapple Gun", "{}"),
    (282, "^biotech$", "Biotech", "{}"),
]


def gear(book):
    for page, title, category, pattern in GEAR:
        t = book.table(page, title)
        for row, name, parent in item_rows(book, t):
            where = f"p. {page} {name}"
            name, rating = v.rated_name(name)
            fields = merge(shared(book, where, row), rating)
            if "Rating" in " ".join(row.values()) and "rating" not in fields:
                fields["rated"] = True
            for label, keys in (("ATTRIBUTES (D/F)", ("dataProcessing", "firewall")), ("ATTRIBUTES (A/S)", ("attack", "sleaze"))):
                if label in row:
                    fields |= dict(zip(keys, (str(v.number(x)) for x in row[label].split("/")), strict=True))
            if "ACTIVE PROGRAM SLOTS" in row:
                fields["programSlots"] = v.number(row["ACTIVE PROGRAM SLOTS"])
            if "MAX VALUE" in row:
                fields["maxNuyen"] = v.number(row["MAX VALUE"].rstrip("¥"))
            if parent:
                fields["group"] = parent
            if category not in ("Commlinks", "Cyberdecks", "ID and Credit", "Software"):
                fields |= PROSE
            shown = pattern.format(name.lower() if pattern.startswith("Tool") else name)
            book.add("gear/gears", full_name(shown, parent), t.page, category, **fields)
    t = book.table(278, "sensor functions")
    for row in t.rows:
        name, reach = row[t.labels[0]], row["MAX RANGE"]
        m = re.fullmatch(r"([\d,]+) meters", reach)
        book.add(
            "gear/sensorfunctions", name, t.page, "Sensor Function",
            maxRangeMeters=v.number(m[1]) if m else None,
            maxRangeText=reach if reach not in v.NONE else None, **PROSE,
        )  # fmt: skip
    t = book.table(277, "sensor packages")
    for row in t.rows:
        book.add("gear/sensorpackages", row["PACKAGE"], t.page, "Sensor Package", maxSensorRating=v.number(row["MAX SENSOR RATING"]))
    t = book.table(197, "rigger command console")
    for row in t.rows:
        where = f"p. 197 {row['RCC']}"
        fields = shared(book, where, row)
        fields |= {"dataProcessing": str(v.number(row["DATA PROCESSING"])), "firewall": str(v.number(row["FIREWALL"]))}
        book.add("gear/gears", row["RCC"], t.page, "Rigger Command Consoles", **fields)


def by_rating(book, rows, where):
    """Rows `Rating 1`, `Rating 2`… become one item with a value for each rating."""
    fields = [shared(book, f"{where} rating {i + 1}", r) for i, r in enumerate(rows)]
    out = {"minrating": "1", "rating": str(len(rows))}
    for key in ("ess", "capacity", "cost", "availability"):
        if any(key in f for f in fields):
            found = [f.get(key, "0") for f in fields]
            out[key] = str(found[0]) if len(set(map(str, found))) == 1 else f"FixedValues({','.join(map(str, found))})"
    legality = {f.get("legality") for f in fields}
    if len(legality) != 1:
        book.problem(f"{where}: legality differs by rating")
    out["legality"] = fields[0].get("legality")
    if any("unreadable" in f for f in fields):
        out["unreadable"] = [u for f in fields for u in f.get("unreadable", [])]
    return out


def cyberware(book):
    kind = "cyberware/cyberwares"
    t = book.table(284, "^cyberjacks$")
    rows = [r for r in t.rows if re.match(r"Rating \d", r.get("CYBERJACK", ""))]
    fields = by_rating(book, rows, "p. 284 cyberjacks")
    pairs = [list(map(v.number, r["ATTRIBUTES (D/F)"].split("/"))) for r in rows]
    fields["dataProcessingByRating"] = [p[0] for p in pairs]
    fields["firewallByRating"] = [p[1] for p in pairs]
    fields["vrInitiativeDiceByRating"] = [v.number(r["VR MATRIX INIT DICE BONUS"]) for r in rows]
    book.add(kind, "Cyberjack", t.page, "Headware", **fields)

    grids = [
        (284, "^headware$", "Headware"), (285, "^eyeware$", "Eyeware"), (286, "^earware$", "Earware"),
        (288, "^bodyware$", "Bodyware"), (289, "^cyberlimb accessories$", "Cyberlimb Accessories"),
        (290, "^cyber implant weapons$", "Cyber Implant Weapons"),
    ]  # fmt: skip
    for page, title, category in grids:
        t = book.table(page, title)
        ratings, system = [], None
        for row in t.rows:
            if len(row) == 1 and not is_footnote(row):
                system = row[t.labels[0]]
            elif system and re.fullmatch(r"Rating \d", row.get(t.labels[0], "")):
                ratings.append(row)
        if system:
            book.add(kind, system, t.page, category, **by_rating(book, ratings, f"p. {page} {system}"))
        for row, name, _ in item_rows(book, t):
            if re.fullmatch(r"Rating \d", name):
                continue
            where = f"p. {page} {name}"
            name, rating = v.rated_name(name)
            fields = merge(shared(book, where, row), rating)
            if "Rating" in " ".join(row.values()) and "rating" not in fields:
                fields["rated"] = True
            book.add(kind, name, t.page, category, **fields, **PROSE)

    t = book.table(289, "cyberlimb cost")
    for row in t.rows:
        for look in ("SYNTHETIC", "OBVIOUS"):
            m = re.fullmatch(r"([\d,]+¥)\s*\((\d+)\)", row.get(f"{look} COST (CAPACITY)", ""))
            if not m:
                book.problem(f"p. 289 {row.get('LIMB')} {look}: price and capacity")
                continue
            cells = {"ESSENCE": row["ESSENCE"], "AVAIL": row["AVAIL"], "COST": m[1], "CAPACITY": m[2]}
            book.add(
                kind, f"{row['LIMB']}, {look.lower()}", t.page, "Cyberlimbs", limb=row["LIMB"], obvious=look == "OBVIOUS",
                **shared(book, f"p. 289 {row['LIMB']}", cells), **PROSE,
            )  # fmt: skip

    lacing = {r["LACING"]: r for r in book.table(286, "bone lacing").rows}
    for item in book.items:
        m = re.search(r"lacing \((\w+)\)", item["name"], re.I)
        if item["kind"] == kind and m:
            row = lacing.pop(m[1].title(), None)
            if not row:
                book.problem(f"p. 286 bone lacing: no row for {m[1]}")
                continue
            item |= {"bodyBonus": v.number(row["BODY"]), "defenseRating": v.number(row.get("DEFENSE RATING") or row["DEFENSE"])}
            item |= {"unarmedAttackRatingModifier": v.number(row["UNARMED AR"])}
            item["unarmedDamage"] = book.read("p. 286 bone lacing", v.damage, row["UNARMED DV"])
    if lacing:
        book.problem(f"p. 286 bone lacing: rows without an item: {list(lacing)}")

    for row in book.table(282, "implant grades").rows:
        book.add(
            "cyberware/grades", row["GRADE"], 283, "Grade",
            essMultiplier=v.number(row["ESS COST"].lstrip("x")),
            costMultiplier=v.number(row["COST"].lstrip("x")),
            availabilityModifier=v.number(row["AVAIL"]),
        )  # fmt: skip


def bioware(book):
    for page, title, category in ((293, "^bioware$", "Basic"), (294, "^cultured bioware$", "Cultured")):
        t = book.table(page, title)
        for row, name, _ in item_rows(book, t):
            fields = shared(book, f"p. {page} {name}", row)
            book.add("bioware/biowares", name, t.page, category, **fields, **PROSE)
    t = book.table(291, "bone density ratings")
    bone = next((i for i in book.items if i["kind"] == "bioware/biowares" and re.match("bone density", i["name"], re.I)), None)
    if not bone:
        book.problem("p. 291 bone density: no item for the table")
        return
    bone["unarmedDamageByRating"] = [r["DV"] for r in t.rows]
    bone["unarmedAttackRatingModifierByRating"] = [v.number(r["AR"]) for r in t.rows]


def vehicles(book, first=301, last=302):
    drones = re.compile("drone", re.I)
    for t in book.tables(first, last, needs=("ACCEL", "TOP SPEED", "COST")):
        category = title_case(t.labels[0])
        for row, name, _ in item_rows(book, t):
            where = f"p. {t.page - 1} {name}"
            fields = shared(book, where, row)
            handling = next((row[k] for k in t.labels if k.startswith("HAND")), "")
            hand = [v.number(h) for h in handling.split("/")]
            fields["handlingThreshold"] = hand[0]
            fields["handlingThresholdOffRoad"] = hand[1] if len(hand) > 1 else None
            for label, key in (
                ("ACCEL", "acceleration"), ("SPEED INTERVAL", "speedInterval"), ("TOP SPEED", "topSpeed"),
                ("BODY", "bodyRating"), ("ARMOR", "armorRating"), ("PILOT", "pilotRating"), ("SENSOR", "sensorRating"),
            ):  # fmt: skip
                try:
                    fields[key] = v.number(row.get(label, ""))
                except v.Unreadable as e:
                    book.problem(f"{where} {label}: {e}")
            seats = row.get("SEAT", "")
            if m := re.fullmatch(r"(\d+)(?:/(\d+))?", seats):
                fields["seatCount"] = int(m[1])
                fields["seatCountSecond"] = int(m[2]) if m[2] else None
            elif seats not in v.NONE:
                book.problem(f"{where} seats: {seats!r}")
            fields["isDrone"] = bool(drones.search(category))
            if getattr(row, "sharedRow", False) and "/" in seats:
                book.note(f"{where}: two models share one row; seats {seats!r} kept for both")
            book.add("vehicles/vehicles", name, t.page, category, **fields)
    known = {plain(i["name"]): i for i in book.items if i["kind"] == "vehicles/vehicles"}
    t = book.table(296, "other makes")
    for row in t.rows:
        target = known.get(plain(row["VEHICLE"]))
        if target:
            target["similarModels"] = v.split_list(row["SIMILAR MODELS"])
        else:
            book.note(f"p. 296: similar models for {row['VEHICLE']!r}, a name the vehicle table spells differently")
    t = book.table(295, "vehicle modifications")
    for row, name, _ in item_rows(book, t):
        book.add("vehicles/mods", name, t.page, "Modification", **shared(book, f"p. 295 {name}", row), **PROSE)


def magical_goods(book, page=294):
    for t in book.tables(page, title="magical goods"):
        first = t.labels[0]
        if first == "FORMULAE":
            formulae(book, t)
            continue
        for row, name, _ in item_rows(book, t):
            where = f"p. {page} {name}"
            fields = shared(book, where, row)
            if "BONDING COST (IN KARMA)" in row:
                fields["bondingKarma"] = v.formula(row["BONDING COST (IN KARMA)"])
            category = "Foci" if first == "TYPE" else "Magical Supplies"
            book.add("gear/gears", name, t.page, category, **fields, **PROSE)


def formulae(book, t):
    """Set tighter than other tables: one printed line is one row."""
    rows = []
    for f in sorted(t.lines, key=lambda f: (f.cy, f.x0)):
        if rows and f.cy - rows[-1][0].cy < 3:
            rows[-1].append(f)
        else:
            rows.append([f])
    group = None
    for r in rows:
        cells = [f.text for f in sorted(r, key=lambda f: f.x0)]
        if len(cells) == 1:
            group = cells[0]
            continue
        if len(cells) != 3:
            book.problem(f"p. {t.page - 1} formulae: {cells}")
            continue
        name, avail, price = cells
        fields = {"costText": price, "availabilityText": avail}
        if m := re.fullmatch(r"Focus cost x ([\d.]+)", price):
            fields["costOfFocusMultiplier"] = v.number(m[1])
        else:
            fields = merge(book.read(name, v.cost, price), book.read(name, v.availability, avail))
        book.add("gear/gears", f"{group}, {name}" if group else name, t.page, "Magical Formulae", **fields)
