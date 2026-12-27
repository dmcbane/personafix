#!/usr/bin/env python3
"""Compare the extracted SR6 data with every other source at hand.

    python3 -I tools/sr6_book/check.py [--books vendor/6e-books] [--data vendor/sr6-book]
                                       [--vendor vendor] [-v]

Fails if a row could not be read or was dropped. Differences between sources are listed, not
judged: the book wins, and a person decides about misprints. The output quotes the books, so it
is for the terminal only.
"""

import argparse
import copy
import json
import re
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import cities  # noqa: E402
import extract  # noqa: E402
import firing_squad  # noqa: E402
import layout  # noqa: E402
import values as v  # noqa: E402
from kinds import plain  # noqa: E402

SEATTLE = "CAT28000S_SR6_Core_City_Edition_Seattle.pdf"
FORK = "chummer6e/Chummer/data"

# Printed pages whose tables become entries, by source.
TABLE_PAGES = {
    "SR6": [(64, 64), (249, 263), (265, 283), (284, 291), (293, 295), (301, 302)],
    "SWC": [(91, 92), (109, 109), (117, 117), (131, 131), (189, 189)],
    "FS": [firing_squad.STATS],
}
# Headings of tables on those pages that hold rules rather than things to buy or choose.
RULES = r"actions?|results?|modifiers?|threshold|interval|optional powers|bone (lacing|density)"
# Pages with a few loose table cells that belong to no table an entry comes from.
IGNORED = {"SR6": {36, 69, 161, 185, 186, 209, 217, 317, *range(304, 310), 319, 320}, "SWC": {5, 158}, "FS": {2, 4, 23, 158}}


# Printed pages of the chapters whose headings are entries. Section headings are listed as left over.
CHAPTERS = {
    "SR6": [(70, 79), (92, 97), (121, 125), (127, 128), (132, 142), (144, 148), (156, 158), (162, 168), (184, 184), (189, 195), (220, 228)],
    "SWC": [(33, 48), (114, 114), (132, 142), (162, 172), (179, 189)],
    "FS": [firing_squad.EDGE, firing_squad.QUALITIES, firing_squad.ARTS, firing_squad.NETWORKS],
}  # fmt: skip
SHOPS = {"SR6": [(247, 302)], "SWC": [], "FS": [firing_squad.ITEMS]}
for city in cities.CITIES:
    CHAPTERS[city.source], SHOPS[city.source] = [city.qualities], [city.gear]
    TABLE_PAGES[city.source], IGNORED[city.source] = [city.gear], set()


class Report:
    def __init__(self, verbose):
        self.verbose, self.failed = verbose, 0

    def section(self, title, lines, summary, fails=False):
        print(f"\n{title}: {summary}")
        for line in lines if self.verbose or fails else lines[:25]:
            print(f"    {line}")
        if len(lines) > 25 and not self.verbose and not fails:
            print(f"    ... and {len(lines) - 25} more (-v shows all)")
        if fails and lines:
            self.failed += len(lines)


def load(folder):
    items = []
    for path in sorted(folder.glob("*.json")):
        f = json.loads(path.read_text(encoding="utf-8"))
        items += [{"kind": f["kind"]} | i for i in f["items"]]
    return items


def rows_by_name(page):
    for t in layout.find_tables(page):
        for r in t.rows:
            if t.labels[0] in r:
                yield t, r, r[t.labels[0]]


def city_rows(book, printed):
    """Many tables of a city are about one thing, and only their title has its name."""
    page = book.page(printed)
    for t, r, name in rows_by_name(page):
        yield t, r, name if t.labels[0] in cities.NAMES else t.title or firing_squad.title(page, t)


def lost_rows(book, items):
    """Every first cell on the item pages must be found again in the name of an entry there."""
    names = defaultdict(set)
    for i in items:
        if i["source"] == book.source:
            names[int(i["page"])] |= {plain(i["name"]), plain(i.get("partOf", "")), plain(i.get("group", ""))}
            names[int(i["page"])] |= {plain(x) for x in (i.get("value", ""), i.get("infectedAs", ""), i.get("limb", ""))}
            names[int(i["page"])] |= {plain(i.get("otherSpelling", ""))}
    # The core metatypes are listed again for comparison; some goods stand in two tables.
    known = {plain(i["name"]) for i in items if i["category"] == "Metahuman" or "alsoCategory" in i}
    if book.source == "SWC":  # the attribute and points tables of one metatype are pages apart
        names[91] |= {n for i in items if i["kind"] == "metatypes/metatypes" for n in (plain(i["name"]), plain(i.get("otherSpelling", "")))}
    out, count = [], 0
    for first, last in TABLE_PAGES[book.source]:
        for printed in range(first, last + 1):
            found = city_rows(book, printed) if book.source in cities.SOURCES else rows_by_name(book.page(printed))
            for t, r, name in found:
                if re.search(RULES, f"{t.title} {t.labels[0]}", re.I):
                    continue
                count += 1
                if len(r) == 1 or name.startswith("*") or re.match(r"(Rating )?\d+\s*(–|-|$)", name):
                    continue  # group headings, footnotes and rating steps
                key = plain(re.sub(r"\s*\((rating )?[\d–-]+\)|\*", "", name, flags=re.I))
                here = {n for n in names[printed] if n}
                # Two models in one row share the start of their names.
                parts = [key] if key else []
                if "/" in name:
                    parts.append(plain(name.split("/")[0]))
                left_out = name in book.left_out
                if not left_out and key not in known and not any(p == n or p in n for p in parts for n in here):
                    out.append(f"p. {printed} {t.title}: {name}")
    return out, count


def silent_headings(book, items, chapters):
    """Headings in the chapters whose name isn't in the name of an entry."""
    stems = lambda text: {w.rstrip("s") for w in re.findall(r"\w{2,}", text.lower().replace("’s", ""))}  # noqa: E731
    names = [stems(" ".join([i["name"], i["category"], i.get("group", ""), i.get("qualityPath", ""), *i.get("similarModels", [])]))
             for i in items if i["source"] == book.source]  # fmt: skip
    count, out = 0, []
    for first, last in chapters:
        for e in layout.read_entries(book.pages[first : last + 1]):
            count += 1
            words = stems(re.sub(r"\(.*?\)", "", e.name)) - {"the", "of", "and", "event", "only"}
            if not any(words <= n for n in names):
                out.append((e.page - 1, e.name))
    return out, count


def loose_cells(book):
    """Table text that belongs to no table."""
    out = []
    for page in book.pages[1:]:
        printed = page.number - 1
        layout.find_tables(page)
        cells = [f.text for f in page.fragments if f.role == "cell" and not f.used]
        if cells and printed not in IGNORED[book.source]:
            out.append((printed, cells))
    return out


def differences(a, b, skip=()):
    """Entries of `a` and `b` matched by id, and the fields that differ."""
    left, right = ({(i["kind"], i["id"]): i for i in x} for x in (a, b))
    lines, fields = [], 0
    for key in sorted(left.keys() | right.keys()):
        if key not in left or key not in right:
            lines.append(f"{key[1]}: only in the {'second' if key in right else 'first'}")
            continue
        x, y = left[key], right[key]
        for f in sorted((x.keys() | y.keys()) - set(skip)):
            if x.get(f) != y.get(f):
                fields += 1
                lines.append(f"{key[1]} {f}: {x.get(f)!r} | {y.get(f)!r}")
    return lines, fields


def repeated_tables(books):
    """The books print some tables twice. Rows of the same name and headings must agree."""
    seen, out, compared = {}, [], 0
    for book in books:
        for page in book.pages[1:]:
            for t, r, name in rows_by_name(page):
                if not re.search("[A-Za-z]{3}", name) or re.match("rating", name, re.I):
                    continue
                if t.labels[0] == "RANGE":
                    continue  # one spell's own values
                if len(t.labels) < 3 and not {"COST", "KARMA"} & set(t.labels):
                    continue
                for label in t.labels[1:]:
                    if label not in r or not re.search(r"\d", r[label]):
                        continue
                    # The same thing in a table of other things may share its name only.
                    key = (book.source, plain(name), "AVAIL" if label == "AVAILABILITY" else label, table_kind(t))
                    value = re.sub(r"[\s*†]", "", r[label])
                    if key not in seen:
                        seen[key] = (value, page.number - 1)
                    elif seen[key][1] != page.number - 1:
                        compared += 1
                        if seen[key][0] != value:
                            out.append(f"{book.source} {name} {label}: {seen[key][0]} on p. {seen[key][1]}, {value} on p. {page.number - 1}")
    return out, compared


def table_kind(t):
    labels = set(t.labels)
    if {"Body", "BODY", "B"} & labels:
        return "attributes"
    if "ESSENCE" in labels or re.search("cyber|limb", t.title, re.I):
        return "implants"  # share names with the gear they are built from
    return "goods" if {"COST", "AVAIL", "AVAILABILITY"} & labels else "other"


def tag(block, name):
    m = re.search(rf"<{name}>(.*?)</{name}>", block, re.S)
    return m[1].strip() if m else ""


def fork(folder, items):
    """The entries of the Chummer fork that cite these books."""
    out, compared = [], 0
    by_name = defaultdict(list)
    for i in items:
        by_name[(i["kind"], plain(re.sub(r"\(.*?\)", "", i["name"])))].append(i)
        for other in i.get("replaces", ()):
            by_name[(i["kind"], plain(other))].append(i)

    def blocks(file, element):
        text = (folder / f"{file}.xml").read_text(encoding="utf-8-sig")
        text = re.sub(r"<!--.*?-->", "", text, flags=re.S)
        return re.findall(rf"<{element}>.*?</{element}>", text, re.S)

    for b in blocks("qualities", "quality"):
        if tag(b, "source") not in ("SR6", "SWC"):
            continue
        name = tag(b, "name")
        found = by_name[("qualities/qualities", plain(re.sub(r"\(.*?\)", "", name)))]
        found = found or by_name[("qualities/qualities", plain(name))]
        if not found:
            out.append(f"quality {name}: not in the books")
            continue
        for field, of_fork in (("karma", tag(b, "karma")), ("page", tag(b, "page")), ("category", tag(b, "category"))):
            compared += 1
            ours = [i.get(field) for i in found]
            if field == "karma":  # the fork has an entry for each level of some qualities
                ours += [str(int(i["karma"]) * n) for i in found if i.get("karma") for n in range(1, i.get("maxLevel", 1) + 1)]
                ours += [str(i["karmaTo"] + a + s) for i in found for a in i.get("allergenKarmaModifier", {}).values()
                         for s in i["severityKarmaModifier"].values()]  # fmt: skip
            if of_fork not in ours:
                out.append(f"quality {name} {field}: fork {of_fork}, book {ours[0]}")
    for b in blocks("priorities", "priority"):
        table = tag(b, "prioritytable")
        ours = next(i for i in by_name[("priorities/priorities", plain(f"{tag(b, 'value')} - {tag(b, 'category')}"))])
        for theirs, field in (("attributes", "attributePoints"), ("skills", "skillPoints"), ("resources", "nuyen")):
            if tag(b, theirs) and table in ("", "Standard"):
                compared += 1
                if int(tag(b, theirs)) != ours[field]:
                    out.append(f"priority {ours['name']}: fork {tag(b, theirs)}, book {ours[field]}")
    for b in blocks("metatypes", "metatype"):
        if tag(b, "source") not in ("SR6", "SWC"):
            continue
        ours = by_name[("metatypes/metatypes", plain(tag(b, "name")))][0]
        for key, limits in ours["attributes"].items():
            compared += 1
            if tag(b, f"{key}max") != str(limits["max"]):
                out.append(f"metatype {ours['name']} {key}: fork {tag(b, f'{key}max')}, book {limits['max']}")
    for b in blocks("skills", "skill"):
        if tag(b, "source") not in ("SR6", "SWC"):
            continue
        name = tag(b, "name").split(" - ")[0]
        ours = by_name[("skills/skills", plain(name))]
        compared += 1
        if not ours or tag(b, "attribute") not in [ours[0]["attribute"], *ours[0]["otherAttributes"]]:
            out.append(f"skill {tag(b, 'name')}: fork {tag(b, 'attribute')}, book {ours and ours[0]['attribute']}")
    return out, compared


INDEXED = {
    "spells/spells": "spell", "powers/powers": "power", "critterpowers/powers": "power",
    "complexforms/complexforms": "complex form", "qualities/qualities": "quality", "mentors/mentors": "",
    "metamagic/metamagics": "", "gear/gears": "", "cyberware/cyberwares": "", "bioware/biowares": "",
    "skills/skills": "skill", "echoes/echoes": "echo",
}  # fmt: skip


def index(book, items, first=304, last=309):
    """The index lists names with pages, set by other hands than the tables."""
    text = ""
    for page in book.pages[first : last + 1]:
        cells = [f for f in page.fragments if f.role in ("cell", "head")]
        columns = sorted({round(f.x0 / 12) for f in cells if re.match("[A-Z]", f.text)})
        starts = [columns[0]] + [b for a, b in zip(columns, columns[1:], strict=False) if b - a > 5]
        side = lambda f: max((i for i, s in enumerate(starts) if f.x0 / 12 >= s - 1.2), default=0)  # noqa: E731
        for f in sorted(cells, key=lambda f: (side(f), round(f.y0), f.x0)):
            text += f.text.strip() + " "
    out, right, missing, named, absent = [], 0, [], 0, 0
    for i in items:
        if i["source"] != book.source or i["kind"] not in INDEXED:
            continue
        name = re.sub(r"\s*\(.*", "", i["name"])
        found = re.findall(rf"(?<![\w-]){re.escape(name)}(?: {INDEXED[i['kind']] or 'x'})?,? ((?:\d+(?:–\d+)?,? ?)+)", text, re.I)
        pages = set()
        for a, b in re.findall(r"(\d+)(?:–(\d+))?", " ".join(found)):
            pages |= set(range(int(a), int(b or a) + 1))
        if not pages:
            absent += 1
        elif any(abs(p - int(i["page"])) <= 1 for p in pages):
            right += 1
        elif i["kind"].split("/")[0] in ("gear", "cyberware", "bioware"):
            named += 1  # the index gives the page of the description, not of the price table
        else:
            out.append(f"{i['kind']} {i['name']}: p. {i['page']}, index {sorted(pages)}")
    known = {plain(re.sub(r"\(.*", "", i["name"])) for i in items}
    for name in set(re.findall(r"(?<=\d )([A-Z][\w’' -]{2,30}?) (?:spell|complex form|adept power|quality), \d", text)):
        if plain(name) not in known:
            missing.append(f"{name}: in the index as a spell, complex form, power or quality, but no entry")
    return out, right, sorted(missing), named, absent


def nuyen_signs(folder, book, items):
    """Count prices in plain text made by another program, page by page."""
    ours = defaultdict(int)
    for i in items:
        if i["source"] != book.source or i["kind"].startswith(("priorities", "lifestyles", "creation", "lifemodules")):
            continue
        texts = {(i.get("costText", ""), i["name"])} | {(r["costText"], str(r["minRating"])) for r in i.get("byRating", ())}
        ours[int(i["page"])] += sum(t.count("¥") for t, _ in texts)
        if m := re.fullmatch(r"FixedValues\((.*)\)", str(i.get("cost"))):
            ours[int(i["page"])] += len(m[1].split(","))
        ours[int(i["page"])] += "maxNuyen" in i
    out, total = [], 0
    for printed in [*range(249, 264), *range(265, 296), 301, 302]:
        text = subprocess.run(
            ["pdftotext", "-f", str(printed + 1), "-l", str(printed + 1), "-layout", str(folder / extract.CORE), "-"],
            check=True, capture_output=True, text=True,
        ).stdout  # fmt: skip
        total += text.count("¥")
        if text.count("¥") != ours[printed]:
            out.append(f"p. {printed}: {text.count('¥')} nuyen signs in the plain text, {ours[printed]} in the entries")
    return out, total


def adjustment_points(books, items):
    """The Companion prints the core metatypes' adjustment points again."""
    again = getattr(books[1], "base_details", {})
    out, compared = [], 0
    for i in items:
        if i["kind"] == "metatypes/metatypes" and i["name"] in again:
            for letter, points in i["adjustmentPoints"].items():
                compared += 1
                other = again[i["name"]]["adjustmentPoints"][letter]
                if other != points:
                    out.append(f"{i['name']} at priority {letter}: core {points}, Companion {other}")
    return out, compared


def formula_values(items):
    """Every price, availability, Essence and capacity must be a number or a formula."""
    out, texts = [], Counter()
    for i in items:
        for field in ("cost", "availability", "ess", "capacity"):
            value = i.get(field)
            if value is None:
                texts[f"{i['kind']} without {field}"] += field + "Text" in i
                continue
            inner = re.sub(r"^(FixedValues|Variable)\((.*)\)$", r"\2", str(value)).strip("[]")
            for part in re.split(r",|(?<=\d)-(?=\d)", inner):
                try:
                    v.simple(part)
                except v.Unreadable as e:
                    out.append(f"{i['id']} {field}: {e}")
    return out, texts


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--books", type=Path, default=extract.BOOKS, help="folder with the PDFs")
    p.add_argument("--vendor", type=Path, default=Path("vendor"), help="folder with the Chummer fork")
    p.add_argument("--data", type=Path, default=Path("vendor/sr6-book"))
    p.add_argument("-v", "--verbose", action="store_true")
    args = p.parse_args()
    for needed in (args.books / extract.CORE, args.books / extract.COMPANION):
        if not needed.is_file():
            print(f"Not found: {needed}. Nothing was checked.", file=sys.stderr)
            return 1
    items = load(args.data)
    if not items:
        print(f"No entries in {args.data}; run `make extract-sr6-book` first.", file=sys.stderr)
        return 1
    report = Report(args.verbose)

    aliases = extract.read_aliases(args.data / "corrections")
    books, fresh = extract.extract(args.books, aliases)
    core = books[0]
    raw = copy.deepcopy(fresh)
    problems = [x for b in books for x in b.problems]
    extract.apply_corrections(fresh, problems, args.data / "corrections", extract.absent(books))
    extract.link_qualities(fresh, aliases)
    extract.link_infected(fresh)
    problems += extract.check_ids(fresh) + extract.check_prose(fresh)
    report.section("Rows that could not be read", problems, f"{len(problems)}", fails=True)
    stale, _ = differences(fresh, items)
    report.section("Files that differ from a fresh extraction", stale, f"{len(stale)}", fails=True)

    for book in books:
        lost, count = lost_rows(book, items)
        report.section(f"{book.source}: table rows without an entry", lost, f"{len(lost)} of {count} rows", fails=True)
        for title, chapters in (("chapter", CHAPTERS), ("equipment", SHOPS)):
            silent, count = silent_headings(book, items, chapters[book.source])
            report.section(f"{book.source}: {title} headings without an entry", [f"p. {p}: {n}" for p, n in silent], f"{len(silent)} of {count}")
        loose = [f"p. {n}: {len(c)} cells, such as {c[:3]}" for n, c in loose_cells(book)]
        report.section(f"{book.source}: table text outside any table", loose, f"{len(loose)} pages", fails=True)

    bad, texts = formula_values(items)
    report.section("Numbers and formulas that can't be read", bad, f"{len(bad)}", fails=True)
    absent = [f"{n} {k}" for k, n in sorted(texts.items()) if n]
    report.section("Values the books give in words or as a dash", absent, f"{sum(texts.values())}")

    lines, compared = repeated_tables(books)
    report.section("Tables printed twice", lines, f"{len(lines)} of {compared} repeated values differ")
    lines, compared = adjustment_points(books, items)
    report.section("Core and Companion adjustment points", lines, f"{len(lines)} of {compared} differ")
    wrong, right, missing, named, absent = index(core, items)
    report.section("Index of the core book", wrong + missing, f"{right} pages agree, {len(wrong)} differ, {named} goods listed at their description, {absent} entries not found in it, {len(missing)} index names without an entry")
    lines, total = nuyen_signs(args.books, core, items)
    report.section("Nuyen signs in plain text", lines, f"{total} signs, {len(lines)} pages differ")

    if (args.vendor / FORK).is_dir():
        lines, compared = fork(args.vendor / FORK, items)
        report.section("Chummer fork", lines, f"{len(lines)} differences in {compared} values")
    else:
        print(f"\nChummer fork: not checked, {args.vendor / FORK} is missing")
    if (args.books / SEATTLE).is_file():
        other = extract.read_core(args.books / SEATTLE)
        ours = [i for i in raw if i["source"] == core.source]
        lines, fields = differences(ours, extract.separate_ids(other.items), ("averageHeightM", "averageWeightKg"))
        report.section("Seattle printing (Hong Kong | Seattle)", lines, f"{fields} values differ, {len(lines) - fields} entries in one printing only")
        report.section("Seattle printing: rows that could not be read", other.problems, f"{len(other.problems)}")
    else:
        print(f"\nSeattle printing: not checked, {args.books / SEATTLE} is missing")

    print(f"\n{len(items)} entries checked, {report.failed} failures")
    return 1 if report.failed else 0


if __name__ == "__main__":
    sys.exit(main())
