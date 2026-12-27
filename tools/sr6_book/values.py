"""Read the short notations of the books' tables: prices, availabilities, damage, attack ratings.

Each reader returns the fields it understood and raises Unreadable for the rest, so that nothing
is guessed. Formulas come out in the app's own notation, e.g. `Rating * 250`.
"""

import re


class Unreadable(ValueError):
    pass


NONE = {"", "—", "–", "-", "n/a", "N/A"}
WORDS = {"rating": "Rating", "force": "Rating", "capacity": "Rating", "f": "F", "l": "L"}


def number(text):
    t = text.replace(",", "").replace("–", "-").replace("−", "-").strip()
    if not re.fullmatch(r"[+-]?\d*\.?\d+", t):
        raise Unreadable(f"not a number: {text!r}")
    value = float(t)
    return int(value) if value == int(value) else value


def formula(text):
    """`Rating x 77` -> `Rating * 77`. Only numbers, known words and arithmetic are allowed."""
    t = text.replace("–", "-").replace("−", "-").replace("×", "x").replace("¥", " ")
    t = re.sub(r"(?<=\d),(?=\d{3})", "", t).strip()
    out = []
    for token in re.findall(r"[A-Za-z]+|\d*\.?\d+|\S", t):
        if token.lower() == "x":
            out.append("*")
        elif token.lower() in WORDS:
            out.append(WORDS[token.lower()])
        elif re.fullmatch(r"\d*\.?\d+", token):
            out.append("0" + token if token.startswith(".") else token)
        elif token in "+-*/()":
            out.append(token)
        else:
            raise Unreadable(f"not a formula: {text!r}")
    joined = " ".join(out).replace("( ", "(").replace(" )", ")")
    if not re.search(r"[\dA-Za-z]", joined) or joined.count("(") != joined.count(")"):
        raise Unreadable(f"not a formula: {text!r}")
    if re.search(r"[\w)] [\w(]", joined):
        raise Unreadable(f"two values side by side: {text!r}")
    while joined.startswith("(") and joined.endswith(")") and _wraps(joined):
        joined = joined[1:-1]
    return joined


def _wraps(t):
    depth = 0
    for i, c in enumerate(t):
        depth += (c == "(") - (c == ")")
        if depth == 0 and i < len(t) - 1:
            return False
    return True


def simple(text):
    """A number if it is one, otherwise a formula."""
    try:
        return number(text)
    except Unreadable:
        return formula(text)


def cost(text):
    """Fields for a price."""
    t = text.strip()
    out = {"costText": t}
    if t in NONE:
        return out
    if m := re.fullmatch(r"([\d,]+)(¥?)\s*/\s*month or ([\d,]+)¥/\s*year", t):
        return out | {"cost": _plain(m[1]), "costPerMonth": number(m[1]), "costPerYear": number(m[3])}
    if m := re.fullmatch(r"([\d,]+)¥?\s*[–-]\s*([\d,]+)¥", t):
        return out | {"cost": f"Variable({_plain(m[1])}-{_plain(m[2])})"}
    if m := re.fullmatch(r"([\d,]+)\+¥", t):
        return out | {"cost": f"Variable({_plain(m[1])}+)"}
    if m := re.fullmatch(r"x\s*([\d.]+)", t):
        return out | {"costMultiplier": number(m[1])}
    if m := re.fullmatch(r"(.*¥)\s*per (\d+)m", t):
        return cost(m[1]) | out | {"costPerMeters": int(m[2])}
    if m := re.fullmatch(r"As \w+ \+ (?:\w+ )?(rating x [\d,]+¥)", t, re.I):
        return out | {"cost": formula(m[1]), "costIsAddedToParent": True}
    if m := re.fullmatch(r"(.*¥)\s*per (\d+)", t):
        return cost(m[1]) | out | {"costPer": int(m[2])}
    if m := re.fullmatch(r"(.*¥)\s*per year", t):
        return cost(m[1]) | out | {"costFor": "year"}
    if m := re.fullmatch(r"Armor cost increased (\d+)%", t, re.I):
        return out | {"cost": "0", "holderPercent": int(m[1])}
    if m := re.fullmatch(r"([^+]*¥)\s*\+\s*([A-Za-z\d].*[A-Za-z].*)", t):
        return cost(m[1]) | out | {"costExtra": m[2]}
    if t.startswith("+"):
        return out | {"cost": formula(t[1:]), "costIsAddedToParent": True}
    return out | {"cost": formula(t)}


def _plain(text):
    return text.replace(",", "")


LEGALITY = {"L": "licence", "I": "illegal", "": ""}


def availability(text):
    """Fields for an availability such as `3(L)`, `6I`, `(Force +3) L` or `+1`."""
    t = text.strip()
    out = {"availabilityText": t}
    if t in NONE:
        return out
    if m := re.fullmatch(r"Rating \((\d+)\s*[–-]\s*(\d+)\)", t):
        t = "Rating"
    m = re.fullmatch(r"(.*?)\s*(?:\(([LI])\)|([LI]))?", t)
    value, letter = m[1].strip(), m[2] or m[3] or ""
    out["legality"] = LEGALITY[letter]
    if not value:
        return out | {"availabilityFromParent": True}
    if re.match(r"[+–-]\s*\d", value):
        return out | {"availabilityModifier": number(value)}
    out["availability"] = simple(value)
    return out


MARKS = {"e": {"damageElement": "electricity"}, "fl": {"flechette": True}}


def damage(text):
    """Fields for a damage value such as `6S(e)` or `(Rating/2)P`."""
    t = text.strip()
    out = {"damageText": t}
    if t in NONE:
        return out
    if m := re.fullmatch(r"(.*[PS].*?)\s*\+\s*special", t, re.I):
        return damage(m[1]) | out | {"damageSpecial": True}
    if m := re.fullmatch(r"(\d+)([PS])\s*/\s*(\d*)([PS])", t):  # two ways to strike
        other = {"damageValue": int(m[3] or m[1]), "damageType": m[4]}
        return out | {"damageValue": int(m[1]), "damageType": m[2], "otherDamage": other}
    if m := re.fullmatch(r"\(?(\d+)\s*[–-]\s*(\d+)\)?\s*([PS])", t):  # the attacker chooses
        return out | {"damageValue": int(m[1]), "damageUpTo": int(m[2]), "damageType": m[3]}
    m = re.fullmatch(r"(.*?)\s*([PS])\s*(?:\(([a-z]+)\))?", t)
    if m and re.search(r"\d|Rating|F\b", m[1]):
        out |= {"damageValue": simple(m[1]), "damageType": m[2]}
        if m[3]:
            if m[3] not in MARKS:
                raise Unreadable(f"unknown damage mark: {text!r}")
            out |= MARKS[m[3]]
        return out
    if re.search(r"\d", t):
        raise Unreadable(f"damage value: {text!r}")
    return out | {"damageSpecial": True}


def attack_ratings(text):
    """Five values: close, near, medium, far, extreme. `—` is out of range (null)."""
    parts, depth, last = [], 0, ""
    for c in text.strip():
        depth += (c == "(") - (c == ")")
        if c == "/" and depth == 0:
            parts.append(last)
            last = ""
        else:
            last += c
    parts.append(last)
    if len(parts) != 5:
        raise Unreadable(f"{len(parts)} attack ratings, not 5: {text!r}")
    values, marks = [], []
    for i, p in enumerate(parts):
        p = p.strip()
        if m := re.fullmatch(r"(.*?)\s*([*†‡])", p):
            p = m[1]
            marks.append({"range": i, "mark": m[2]})
        values.append(None if p in NONE else simple(p))
    out = {"attackRatings": values, "attackRatingsText": text.strip()}
    if marks:
        out["attackRatingMarks"] = marks
    return out


MODES = {"SS", "SA", "BF", "FA"}


def modes(text):
    """`SA/BF(short)` -> the modes, with what the brackets say about one of them."""
    found, notes = [], {}
    for part in text.split("/"):
        m = re.fullmatch(r"\s*([A-Z]{2})\s*(?:\((\w+)\))?\s*", part)
        if not m or m[1] not in MODES:
            raise Unreadable(f"firing modes: {text!r}")
        found.append(m[1])
        if m[2]:
            notes[m[1]] = m[2]
    return {"firingModes": found} | ({"firingModeNotes": notes} if notes else {})


def ammo(text):
    """`7(c) or 77(belt)` -> the magazines a weapon takes."""
    found = [{"rounds": int(n), "load": load} for n, load in re.findall(r"(\d+)\s*\((\w+)\)", text)]
    rest = re.sub(r"\d+\s*\(\w+\)|\bor\b|[\s/,]", "", text)
    if rest or not found:
        raise Unreadable(f"ammo: {text!r}")
    return {"magazines": found}


def capacity(text):
    """In the app's notation: `4` holds four, `[2]` takes two of the parent's."""
    t = text.strip()
    if t in NONE:
        return {}
    if re.fullmatch(r"\[\d+\s*[–-]\s*\d+\]|\d+\s*/\s*\d+", t):
        raise Unreadable(f"capacity: {text!r}")  # neither a subtraction nor a division
    if m := re.fullmatch(r"\[(.+)\]", t):
        return {"capacity": f"[{formula(m[1])}]"}
    if m := re.fullmatch(r"(\d+)\s*[–-]\s*(\d+)", t):
        return {"capacity": "Rating", "minrating": m[1], "rating": m[2], "ratingIs": "capacity"}
    return {"capacity": formula(t)}


def essence(text):
    t = text.strip()
    return {"ess": "0" if t in NONE else formula(t)}


def rated_name(name):
    """`Gizmo (Rating 1–9)` -> `Gizmo` with its lowest and highest rating."""
    m = re.search(r"\s*,?\s*\(?(?:rating\s*)?(\d+)\s*(?:[–-]|to)\s*(\d+)\)", name, re.I)
    if not m:
        return name, {}
    rest = (name[: m.start()] + (")" if "(" in name[: m.start()] else "") + name[m.end() :]).strip()
    return rest, {"minrating": m[1], "rating": m[2]}


def span(text):
    """An attribute range such as `1–7`, with an optional mark for a footnote."""
    m = re.fullmatch(r"(\d+)\s*[–-]\s*(\d+)(\*?)", text.strip())
    if not m:
        raise Unreadable(f"range: {text!r}")
    return {"min": int(m[1]), "max": int(m[2])}


def split_list(text):
    """Split at commas that are not inside brackets."""
    out, depth, last = [], 0, ""
    for c in text:
        depth += (c in "([") - (c in ")]")
        if c == "," and depth <= 0:
            out.append(last.strip())
            last = ""
        else:
            last += c
    out.append(last.strip())
    return [re.sub(r"^and ", "", o) for o in out if o]
