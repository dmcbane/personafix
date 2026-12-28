"""Tests with invented entries, laid out like the books. Run: make test-sr6-book"""

import json
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import characters  # noqa: E402
import cities  # noqa: E402
import extract  # noqa: E402
import firing_squad  # noqa: E402
import gear  # noqa: E402
import kinds  # noqa: E402
import layout  # noqa: E402
import life  # noqa: E402
import npcs  # noqa: E402
import values as v  # noqa: E402

FONTS = {
    "title": (13, "AAAAAA+Njord-Regular", "#990077"),
    "head": (7, "AAAAAA+Amplitude-Black", "#990077"),
    "cell": (7, "AAAAAA+Amplitude-Regular", "#000000"),
    "group": (19, "AAAAAA+Njord-Regular", "#000000"),
    "entry": (13, "AAAAAA+Njord-Regular", "#000000"),
    "prose": (11, "AAAAAA+Sabon-Roman", "#000000"),
    "sub": (9, "AAAAAA+Njord-Regular", "#990077"),
}


def page(*texts, number=1):
    """Text fragments as (role, x, y, markup) in points, turned into pdftohtml's XML."""
    ids = {name: i for i, name in enumerate(FONTS)}
    z = layout.ZOOM
    out = [f'<page number="{number}" position="absolute" top="0" left="0" height="{792 * z}" width="{612 * z}">']
    for name, (size, family, color) in FONTS.items():
        out.append(f'<fontspec id="{ids[name]}" size="{size * z}" family="{family}" color="{color}"/>')
    for role, x, y, text in texts:
        width = len(re.sub("<[^>]*>", "", text)) * FONTS[role][0] * 0.45
        if role == "head":
            text = f"<b>{text}</b>"
        out.append(
            f'<text top="{round(y * z)}" left="{round(x * z)}" width="{round(width * z)}" '
            f'height="{round(FONTS[role][0] * z)}" font="{ids[role]}">{text}</text>'
        )
    return "\n".join([*out, "</page>"])


def book(*pages, source="SR6"):
    xml = "".join(page(*p, number=i + 1) for i, p in enumerate(pages))
    return kinds.Book(layout.parse_xml(xml), source)


def row(y, *cells, role="cell", xs=(60, 160, 220, 270)):
    return [(role, x, y, c) for x, c in zip(xs, cells) if c]


class Tables(unittest.TestCase):
    def test_reads_rows_groups_and_names_on_two_lines(self):
        pages = layout.parse_xml(page(
            ("title", 60, 60, "WIDGETS"),
            *row(80, "WIDGET", "AVAIL", "COST", role="head"),
            *row(92, "Plain widget", "2", "100¥"),
            *row(103, "Widget family", "", ""),
            ("cell", 67, 114, "Small"), *row(114, "", "3", "5¥"),
            ("cell", 60, 125, "Very long North-"), ("cell", 60, 134, "South widget"), *row(129.5, "", "4(I)", "7¥"),
        ))  # fmt: skip
        (t,) = layout.find_tables(pages[0])
        self.assertEqual(t.labels, ["WIDGET", "AVAIL", "COST"])
        self.assertEqual([r.get("WIDGET") for r in t.rows], ["Plain widget", "Widget family", "Small", "Very long North-South widget"])
        self.assertEqual([r.indented for r in t.rows], [False, False, True, False])
        self.assertEqual(t.rows[3]["COST"], "7¥")

    def test_unread_cells_are_reported_and_kept_as_text(self):
        b = book([], [
            ("title", 60, 60, "TOOLS"),
            *row(80, "TOOL", "AVAIL", "COST", role="head"),
            *row(92, "Hammer", "2", "cheap"),
        ])  # fmt: skip
        t = b.table(1, "^tools$")
        ((r, name, _),) = gear.item_rows(b, t)
        fields = kinds.shared(b, "p. 1 Hammer", r)
        self.assertEqual((name, fields["availability"]), ("Hammer", 2))
        self.assertTrue(fields["unreadable"])
        self.assertEqual(len(b.problems), 1)

    def test_a_missing_table_is_a_problem(self):
        b = book([], [])
        self.assertEqual(b.table(1, "^tools$").rows, [])
        self.assertEqual(len(b.problems), 1)


class Entries(unittest.TestCase):
    def test_labels_stop_where_the_next_paragraph_starts(self):
        pages = layout.parse_xml(page(
            ("entry", 54, 60, "Loud Humming"),
            ("prose", 81, 80, "<b>Cost:</b> 9 Karma"),
            ("prose", 81, 95.7, "<b>Similar:</b> Whistling,"),
            ("prose", 81, 107, "Singing"),
            ("prose", 68, 122.7, "People hum."),
            ("prose", 54, 134, "All the time."),
        ))  # fmt: skip
        (e,) = layout.read_entries(pages)
        self.assertEqual(e.name, "Loud Humming")
        self.assertEqual(e.labels(), {"Cost": "9 Karma", "Similar": "Whistling, Singing"})

    def test_quality_fields(self):
        b = book([
            ("entry", 54, 60, "Loud Humming (1 to 3)"),
            ("prose", 81, 80, "<b>Bonus:</b> 9 Karma per level"),
        ])  # fmt: skip
        q = characters.quality(b, layout.read_entries(b.pages)[0], "Negative")
        self.assertEqual((q["name"], q["karma"], q["perLevel"], q["maxLevel"]), ("Loud Humming", "-9", True, 3))

    def test_a_quality_can_have_a_price_for_each_kind(self):
        b = book([
            ("entry", 54, 60, "Fear of Noise"),
            ("prose", 81, 80, "<b>Bonus:</b> Loud: 7 Karma; Very loud: 9 Karma"),
        ])  # fmt: skip
        q = characters.quality(b, layout.read_entries(b.pages)[0], "Negative")
        self.assertEqual(q["prices"], [{"label": "Loud", "karma": -7}, {"label": "Very loud", "karma": -9}])
        self.assertNotIn("karmaText", q)


class Priorities(unittest.TestCase):
    def test_one_entry_for_each_letter_and_column(self):
        xs = (60, 100, 240, 300, 350, 480)
        heads = ("PRIORITY", "METATYPE (ADJUSTMENT POINTS)", "ATTRIBUTES", "SKILLS", "MAGIC OR RESONANCE", "RESOURCES")
        b = book([], [
            ("title", 60, 60, "PRIORITY TABLE"),
            *row(80, *heads, role="head", xs=xs),
            *[f for i, p in enumerate("ABCDE") for f in row(92 + 12 * i, p, "Kobold, orc (7)", "31", "41", "Wizard: 5 Magic", "77,000¥", xs=xs)],
        ])  # fmt: skip
        characters.priorities(b, 1)
        self.assertEqual(b.problems, [])
        self.assertEqual(len(b.items), 25)
        heritage, attributes, *_ = b.items
        self.assertEqual((heritage["value"], heritage["category"]), ("A", "Heritage"))
        self.assertEqual((heritage["metatypeNames"], heritage["adjustmentPoints"]), (["Kobold", "orc"], 7))
        self.assertEqual(attributes["attributePoints"], 31)

    def test_racial_qualities(self):
        out = characters.racial_qualities("Tough Nose 2, Allergy (Soap, Mild), Movement: 1/2/+3 (Ground), 4/5/+6 (Air)")
        self.assertEqual([q["name"] for q in out], ["Tough Nose", "Allergy", "Movement"])
        self.assertEqual((out[0]["level"], out[1]["detail"]), (2, "Soap, Mild"))


class Sections(unittest.TestCase):
    def test_a_section_that_runs_past_its_pages_is_a_problem(self):
        b = book([("entry", 54, 60, "Songs"), ("entry", 54, 90, "Humming")])
        self.assertEqual([e.name for e in b.section(0, 0, "Songs", "Dances")], ["Humming"])
        self.assertEqual(len(b.problems), 1)


class LifeModules(unittest.TestCase):
    def module(self, *lines):
        b = book([("entry", 54, 60, "Hummer"), *(("prose", 81, 80 + 16 * i, x) for i, x in enumerate(lines))])
        life.life_module(b, layout.read_entries(b.pages)[0], "Career")
        return b

    def test_choices_money_and_knowledge(self):
        b = self.module(
            "You hummed.", "<b>Choose two:</b> +1 to Nose, Ear, or +7,000 nuyen", "+1 to three different skills",
            "<b>Knowledge skills:</b> choose any two new skills", "Then acquire a negative quality",
        )  # fmt: skip
        (m,) = b.items
        self.assertEqual(b.problems, [])
        self.assertEqual(m["choices"][0], {"choose": 2, "bonus": 1, "options": ["Nose", "Ear", "+7,000 nuyen"]})
        self.assertEqual((m["choices"][1]["choose"], m["knowledgeSkills"]), (3, 2))
        self.assertEqual(m["mayAcquireQuality"], ["Negative"])

    def test_lines_it_does_not_know_are_reported(self):
        b = self.module("<b>Choose seven:</b> +1 to Nose", "You also gain +3 noses", "You may sneeze")
        self.assertEqual(len(b.problems), 2)
        self.assertEqual(len(b.notes), 1)
        self.assertEqual(b.items[0]["linesInProse"], 1)


class Values(unittest.TestCase):
    def test_formulas(self):
        self.assertEqual(v.formula("Rating x 1,250"), "Rating * 1250")
        self.assertEqual(v.formula("(F x 2) – 3"), "(F * 2) - 3")
        for bad in ("cheap", "3 4", "(F x 2", ""):
            with self.assertRaises(v.Unreadable):
                v.formula(bad)

    def test_costs(self):
        self.assertEqual(v.cost("1,250¥")["cost"], "1250")
        self.assertEqual(v.cost("70¥ per 30m")["costPerMeters"], 30)
        self.assertEqual(v.cost("20–400¥")["cost"], "Variable(20-400)")
        self.assertEqual(v.cost("7,000+¥")["cost"], "Variable(7000+)")
        self.assertNotIn("cost", v.cost("—"))

    def test_availability(self):
        a = v.availability("7(I)")
        self.assertEqual((a["availability"], a["legality"]), (7, "illegal"))
        self.assertEqual(v.availability("7(L)")["legality"], "licence")
        with self.assertRaises(v.Unreadable):
            v.availability("7(Q)")

    def test_damage(self):
        d = v.damage("9S(e)")
        self.assertEqual((d["damageValue"], d["damageType"], d["damageElement"]), (9, "S", "electricity"))
        self.assertTrue(v.damage("9P + special")["damageSpecial"])
        with self.assertRaises(v.Unreadable):
            v.damage("9P(zz)")

    def test_a_range_is_not_a_subtraction(self):
        self.assertEqual(v.damage("7–9P"), {"damageText": "7–9P", "damageValue": 7, "damageUpTo": 9, "damageType": "P"})
        self.assertEqual(v.damage("(7–9) S")["damageUpTo"], 9)
        for text in ("[7-9]", "7/9"):
            with self.assertRaises(v.Unreadable):
                v.capacity(text)

    def test_a_weapon_can_do_damage_in_two_ways(self):
        both = v.damage("7S/9P")
        self.assertEqual((both["damageValue"], both["damageType"], both["otherDamage"]), (7, "S", {"damageValue": 9, "damageType": "P"}))
        self.assertEqual(v.damage("7P/S")["otherDamage"], {"damageValue": 7, "damageType": "S"})

    def test_attack_ratings_need_five_ranges(self):
        self.assertEqual(v.attack_ratings("9/8/—/—/—")["attackRatings"], [9, 8, None, None, None])
        with self.assertRaises(v.Unreadable):
            v.attack_ratings("9/8/7—/—")

    def test_modes(self):
        self.assertEqual(v.modes("SA/BF(short)"), {"firingModes": ["SA", "BF"], "firingModeNotes": {"BF": "short"}})
        with self.assertRaises(v.Unreadable):
            v.modes("SA/XX")


class Corrections(unittest.TestCase):
    def apply(self, corrections, items, problems=()):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "a.json").write_text(json.dumps(corrections), encoding="utf-8")
            problems = list(problems)
            return extract.apply_corrections(items, problems, Path(d)), problems

    def test_replaces_the_named_value_and_settles_the_problem(self):
        items = [{"kind": "k", "id": "x", "a": [{"b": 1}], "unreadable": ["odd"]}]
        n, left = self.apply([{"id": "x", "field": "a.0.b", "from": 1, "to": 2, "resolves": "odd x"}], items, ["odd x"])
        self.assertEqual((n, left, items), (1, [], [{"kind": "k", "id": "x", "a": [{"b": 2}]}]))

    def test_an_added_entry_can_be_corrected(self):
        items = []
        self.apply([{"add": {"kind": "k", "id": "x"}}, {"id": "x", "field": "a", "from": None, "to": 2}], items)
        self.assertEqual(items, [{"kind": "k", "id": "x", "a": 2}])

    def test_the_order_of_the_files_does_not_matter(self):
        items = []
        self.apply([{"id": "x", "field": "a", "from": None, "to": 2}, {"add": {"kind": "k", "id": "x"}}], items)
        self.assertEqual(items, [{"kind": "k", "id": "x", "a": 2}])

    def test_fails_when_the_value_is_not_what_it_replaces(self):
        for c in ({"id": "x", "field": "a", "from": 1, "to": 2}, {"id": "y", "field": "a", "from": 3, "to": 2}):
            with self.assertRaises(extract.BadCorrection):
                self.apply([c], [{"kind": "k", "id": "x", "a": 3}])


GUNS = ("WEAPON", "DV", "MODE", "ATTACK RATINGS", "AMMO", "AVAIL", "COST")
WIDE = (60, 170, 220, 270, 350, 410, 470)


class FiringSquad(unittest.TestCase):
    """The book prints its tables under small headings, and names some columns otherwise."""

    def items(self, step, *pages, stats=()):
        """A book of item pages with one page of tables at the back."""
        b = book(*pages, stats, source="FS")
        firing_squad.STATS, firing_squad.ITEMS = (len(pages), len(pages)), (0, len(pages) - 1)
        step(b)
        return b

    def test_modes_and_built_in_weapons_are_read(self):
        b = self.items(
            firing_squad.weapons,
            [("sub", 60, 50, "zap 9"), *row(80, "TYPE", "DV", "MODE", "ATTACK RATINGS", "AMMO", "AVAIL", "COST", role="head", xs=WIDE),
             *row(95, "Shotgun", "7P", "SA/BF", "3/3/3/—/—", "77(c)", "7(L)", "777¥", xs=WIDE)],
            stats=[("sub", 60, 50, "special"), *row(80, *GUNS, role="head", xs=WIDE),
             *row(95, "Zap 9", "7P", "SA/BF", "3/3/3/—/—", "77(c)", "7(L)", "777¥", xs=WIDE),
             *row(110, "Pea Shooter", "Per pea", "SS", "9/9/—/—/—", "77(c)", "—", "—", xs=WIDE)],
        )  # fmt: skip
        zap, pea = b.items
        self.assertEqual((zap["firingModes"], zap["category"]), (["SA", "BF"], "Shotguns"))
        self.assertEqual((pea["partOf"], pea["name"]), ("Zap 9", "Zap 9: Pea Shooter"))
        self.assertEqual(b.problems, [])

    def test_what_the_two_tables_of_a_weapon_say_differently_is_noted(self):
        head = row(80, "TYPE", "DV", "MODE", "ATTACK RATINGS", "AMMO", "AVAIL", "COST", role="head", xs=WIDE)
        b = self.items(
            firing_squad.weapons,
            [("sub", 60, 50, "zap 9"), *head, *row(95, "Shotgun", "7P", "SA", "3/3/3/—/—", "77(c)", "7(L)", "999¥", xs=WIDE)],
            stats=[("sub", 60, 50, "shotguns"), *row(80, *GUNS, role="head", xs=WIDE),
             *row(95, "Zap 9", "7P", "SA", "3/3/3/—/—", "77(c)", "7(L)", "777¥", xs=WIDE)],
        )  # fmt: skip
        self.assertTrue(any("Zap 9" in n and "999¥" in n for n in b.notes), b.notes)

    def test_a_column_nobody_reads_is_a_problem(self):
        b = self.items(firing_squad.weapons, [], stats=[
            ("sub", 60, 50, "blades"), *row(80, "WEAPON", "DV", "ATTACK RATINGS", "SMELL", "COST", role="head", xs=WIDE),
            *row(95, "Zap", "7P", "3/3/3/—/—", "bad", "777¥", xs=WIDE)])  # fmt: skip
        self.assertTrue(any("SMELL" in p for p in b.problems), b.problems)

    def test_armor_the_core_book_has_is_noted_and_not_added(self):
        cols = ("ITEM", "DR", "SOCIAL", "CAPACITY", "AVAIL", "COST")
        b = book([("sub", 60, 50, "armor"), *row(80, *cols, role="head", xs=WIDE),
                  *row(95, "Tin Hat", "+7", "–7", "7", "7", "777¥", xs=WIDE), *row(110, "Tin Coat", "+9", "+3", "9", "9", "999¥", xs=WIDE)], source="FS")  # fmt: skip
        b.core = [{"kind": "armor/armors", "name": "Tin hat", "defenseRating": 5, "cost": "777", "capacity": "7"}]
        firing_squad.STATS = (0, 0)
        firing_squad.armor(b)
        self.assertEqual([(i["name"], i["defenseRating"], i["socialRating"]) for i in b.items], [("Tin Coat", 9, 3)])
        self.assertTrue(any("Tin Hat" in n and "defenseRating" in n for n in b.notes), b.notes)
        self.assertEqual((b.core[0]["socialRating"], b.core[0]["defenseRating"]), (-7, 5))

    def test_ammunition_has_a_modifier_for_each_range(self):
        cols = ("TYPE", "DV", "ATTACK RATINGS", "AVAIL", "COST MULTIPLIER")
        b = self.items(firing_squad.ammunition, [], stats=[
            ("sub", 60, 50, "ammo"), *row(80, *cols, role="head", xs=WIDE), *row(95, "Peas", "–7", "+7/+9/—/–3/–3", "7(L)", "x7", xs=WIDE)])  # fmt: skip
        peas = b.items[0]
        self.assertEqual((peas["attackRatingModifiers"], peas["damageModifier"], peas["costMultiplier"]), ([7, 9, 0, -3, -3], -7, 7))

    def test_edge_actions_and_boosts_have_their_cost(self):
        b = book([
            ("entry", 54, 40, "New Edge Actions"),
            ("entry", 54, 60, "Loud Humming"), ("prose", 68, 80, "Hum at them. Cost: 7 Edge"),
            ("entry", 54, 100, "Silent Humming"), ("prose", 68, 120, "Nobody knows."),
            ("entry", 54, 140, "New Edge Boosts"), ("entry", 54, 160, "9-Edge Boost"),
            ("entry", 54, 180, "Whistle (Q)"), ("prose", 68, 200, "Whistle."),
            ("entry", 54, 220, "Martial Arts"),
        ], source="FS")  # fmt: skip
        firing_squad.EDGE = (0, 0)
        firing_squad.edge(b)
        self.assertEqual([(i["name"], i["edge"]["cost"]) for i in b.items], [("Loud Humming", 7), ("Whistle", 9)])
        self.assertTrue(any("Silent Humming" in p for p in b.problems), b.problems)

    def test_martial_arts_name_what_comes_with_them(self):
        columns = (60, 160, 260, 320)
        b = book([
            ("entry", 54, 40, "Traditional Martial Arts"),
            ("entry", 54, 60, "Mopping"),
            ("prose", 68, 80, "Old. Categories: Wet, Dry Signature Technique: Low Swing"),
            ("entry", 54, 100, "Red Broom and Blue Broom"),
            ("prose", 68, 120, "Category: Dry Signature Techniques: Aim (Walls) (Blue Broom)/Low Swing (Red Broom)"),
            ("entry", 54, 140, "Dusting"), ("prose", 68, 160, "Category: Dry Signature Technique: Unheard Of"),
            ("entry", 54, 180, "Low Swing"), ("prose", 68, 200, "Swing. Category: Wet"),
            ("entry", 54, 220, "Aim"), ("prose", 68, 240, "Aim. Categories: Dry, Wet; requires the Low Swing technique"),
            ("entry", 54, 260, "New Statuses"),
            ("title", 60, 300, "LEARNING"),
            *row(320, "ART", "LEARNING TIME", "KARMA", "INSTRUCTION COST", role="head", xs=columns),
            *row(332, "New Style", "9 days", "3", "700¥", xs=columns),
            *row(344, "New Technique", "2 days", "1", "90¥", xs=columns),
        ], source="FS")  # fmt: skip
        firing_squad.ARTS = (0, 0)
        firing_squad.martial_arts(b)
        arts = {i["name"]: i for i in b.items}
        self.assertEqual(sorted(arts), ["Aim", "Blue Broom", "Dusting", "Low Swing", "Mopping", "Red Broom"])
        swing = {"id": "fs-martialarts-techniques-low-swing"}
        self.assertEqual(arts["Mopping"]["art"], {"karma": 3, "categories": ["Wet", "Dry"], "signature": swing})
        self.assertEqual((arts["Mopping"]["cost"], arts["Mopping"]["learningTime"]), ("700", "9 days"))
        self.assertEqual(arts["Red Broom"]["art"]["signature"], swing)
        aim = {"id": "fs-martialarts-techniques-aim", "choice": "Walls"}
        self.assertEqual(arts["Blue Broom"]["art"]["signature"], aim)
        self.assertEqual(arts["Aim"]["art"], {"karma": 1, "categories": ["Dry", "Wet"], "requires": [swing["id"]]})
        self.assertEqual(len(b.problems), 1)
        self.assertIn("Unheard Of", b.problems[0])

    def test_networks_get_their_whole_names_from_the_headings(self):
        two, six = (60, 160, 260), (60, 160, 230, 290, 380, 450)
        b = book([
            ("entry", 54, 40, "CHOIR Tenor"), ("prose", 68, 60, "Sings."),
            ("title", 60, 200, "CHOIR STATS"),
            *row(220, "UNIT", "DEVICE RATING", "D/F", "ACTIVE PROGRAM SLOTS", "AVAIL", "COST", role="head", xs=six),
            *row(232, "Tenor", "8", "9/2", "3", "7(L)", "700¥", xs=six),
            *row(244, "Alto", "9", "9/3", "3", "7(L)", "800¥", xs=six),
            ("title", 60, 400, "SONG STATS"),
            *row(420, "APP", "AVAIL", "COST", role="head", xs=two),
            *row(432, "Hum", "3(I)", "90¥", xs=two),
        ], source="FS")  # fmt: skip
        firing_squad.NETWORKS = (0, 0)
        firing_squad.networks(b)
        tenor, hum = b.items
        self.assertEqual((tenor["name"], hum["name"]), ("CHOIR Tenor", "Hum"))
        numbers = [tenor[k] for k in ("deviceRating", "dataProcessing", "firewall", "programSlots", "cost")]
        self.assertEqual(numbers, [8, "9", "2", 3, "700"])
        self.assertNotEqual(tenor["category"], hum["category"])
        self.assertEqual(len(b.problems), 1)
        self.assertIn("Alto", b.problems[0])

    def test_qualities_are_read_from_the_text_and_from_boxes(self):
        b = book([
            ("entry", 54, 40, "(New and Modified Qualities)"),
            ("entry", 54, 60, "Hums"), ("entry", 54, 76, "(Tune, 1 to 3)"), ("prose", 81, 95, "<b>Bonus:</b> 9 Karma per level"),
            ("entry", 54, 140, "Quality Paths"),
        ], [
            ("sub", 60, 50, "new quality: Tone-Deaf (1-3)"), ("prose", 60, 70, "You can’t hum."), ("sub", 60, 90, "Bonus"),
            ("prose", 70, 105, "7 Karma per level"), ("sub", 60, 120, "Game Effect"), ("prose", 60, 135, "Costs 3 Karma more."),
        ], source="FS")  # fmt: skip
        firing_squad.QUALITIES, firing_squad.BOXES = (0, 0), (1,)
        firing_squad.qualities(b)
        got = [(i["name"], i["karma"], i["maxLevel"]) for i in b.items]
        self.assertEqual(got, [("Hums (Tune)", "-9", 3), ("Tone-Deaf", "-7", 3)])

    def test_parts_of_weapons_have_the_price_of_their_own_box(self):
        two, xs = ("AVAIL", "COST"), (60, 150)
        b = book([
            ("group", 54, 30, "Weapon"), ("group", 54, 50, "Modifications"),
            ("entry", 54, 70, "Bubble Nozzle"), ("prose", 68, 85, "It bubbles."),
            ("entry", 54, 105, "Loud Whistle (pipes)"), ("prose", 68, 120, "It is loud."),
            ("entry", 54, 140, "Forgotten Thing"), ("prose", 68, 155, "Nobody priced it."),
            # The boxes are in another order than the texts.
            ("sub", 60, 200, "loud whistle"), *row(220, *two, role="head", xs=xs), *row(235, "7(L)", "777¥", xs=xs),
            ("sub", 60, 300, "bubble nozle"), *row(320, *two, role="head", xs=xs), *row(335, "9", "(Rating x 9)¥", xs=xs),
        ], [
            ("group", 54, 30, "Weapon"), ("group", 54, 50, "Accessories"),
            ("entry", 54, 70, "Slings"), ("prose", 68, 85, "Two of them."),
            ("sub", 60, 200, "slings"), *row(220, "ITEM", "AVAIL", "COST", role="head", xs=(60, 150, 240)),
            *row(235, "Red sling", "3", "33¥", xs=(60, 150, 240)), *row(250, "Blue sling", "3", "99¥", xs=(60, 150, 240)),
        ], source="FS")  # fmt: skip
        firing_squad.CUSTOM = (0, 1)
        firing_squad.customizing(b)
        got = [(i["kind"], i["name"], i["cost"], i["category"]) for i in b.items]
        self.assertEqual(got, [
            ("weapons/mods", "Loud Whistle (pipes)", "777", "Modifications"),
            ("weapons/mods", "Bubble Nozzle", "Rating * 9", "Modifications"),
            ("weapons/accessories", "Red sling", "33", "Accessories"),
            ("weapons/accessories", "Blue sling", "99", "Accessories"),
        ])
        self.assertTrue(b.items[1]["rated"])
        self.assertEqual([p for p in b.problems if "Forgotten Thing" not in p], [])
        self.assertTrue(b.problems)

    def test_the_core_books_own_accessories_are_not_added_again(self):
        b = book([("group", 54, 30, "Accessories"), ("entry", 54, 70, "Hum Sight, Green"), ("prose", 68, 85, "It hums."),
                  ("sub", 60, 200, "hum sight, green"), *row(220, "AVAIL", "COST", role="head", xs=(60, 150)), *row(235, "7", "777¥", xs=(60, 150)),
                  ("sub", 60, 300, "hum sight"), *row(320, "AVAIL", "COST", role="head", xs=(60, 150)), *row(335, "3", "333¥", xs=(60, 150))], source="FS")  # fmt: skip
        b.core = [{"kind": "weapons/accessories", "name": "Hum sight", "cost": "333"}]
        firing_squad.CUSTOM = (0, 0)
        firing_squad.customizing(b)
        self.assertEqual([i["name"] for i in b.items], ["Hum Sight, Green"])
        self.assertTrue(any("hum sight" in n for n in b.notes), b.notes)

    def test_grenades_can_be_changed(self):
        cols = ("WEAPON", "DV GZ", "DV CLOSE", "DV NEAR", "BLAST", "AVAIL", "COST")
        b = self.items(firing_squad.grenades, [], stats=[
            ("sub", 60, 50, "modifications"), *row(80, *cols, role="head", xs=WIDE),
            *row(95, "Ticking", "As it", "As it", "As it", "As it", "+7(L)", "+99¥", xs=WIDE)])  # fmt: skip
        (it,) = b.items
        self.assertEqual((it["kind"], it["cost"], it["availabilityModifier"]), ("weapons/mods", "99", 7))

    def test_the_book_can_be_chosen(self):
        b = self.items(firing_squad.itself, [], stats=[])
        self.assertEqual([(i["kind"], i["code"]) for i in b.items], [("books/books", "FS")])
        self.assertEqual(b.items[0]["source"], "")  # it's no entry of a book

    def test_the_core_book_and_the_companion_can_be_chosen(self):
        pages = [layout.Page(n, 1, 1, [], 0) for n in range(3)]
        core = lambda path: kinds.Book(pages, "SR6")  # noqa: E731
        with (
            unittest.mock.patch.object(extract, "read_core", core),
            unittest.mock.patch.object(extract, "COMPANION_STEPS", ()),
            unittest.mock.patch.object(extract.layout, "read_pdf", lambda path: pages),
        ):
            _, items = extract.extract(Path("no-such-folder"))
        books = [(i["kind"], i["code"], i["source"]) for i in items]
        self.assertEqual(books, [("books/books", "SR6", ""), ("books/books", "SWC", "")])

    def test_corrections_of_a_book_that_is_not_there_are_left_out(self):
        with tempfile.TemporaryDirectory() as d:
            all_ = [{"id": "fs-k-x", "field": "a", "from": 1, "to": 2}, {"add": {"kind": "k", "id": "fs-k-y"}}]
            (Path(d) / "a.json").write_text(json.dumps(all_), encoding="utf-8")
            self.assertEqual(extract.apply_corrections([], [], Path(d), without={"FS"}), 0)
            with self.assertRaises(extract.BadCorrection):
                extract.apply_corrections([], [], Path(d))


class Cities(unittest.TestCase):
    CITY = cities.City("BER", "Molehill", ("a.pdf", "b.pdf"), (0, 1), "People")

    def setUp(self):
        known = {**cities.BY_SOURCE, "BER": self.CITY}
        patch = unittest.mock.patch.object(cities, "BY_SOURCE", known)
        patch.start()
        self.addCleanup(patch.stop)

    def read(self, *texts):
        shown = [("group", 54, 20, "Molehill"), *texts]
        b = cities.book([*book(shown, [("entry", 54, 40, "People"), ("prose", 54, 60, "Cost: 3 Karma")]).pages, *book(shown).pages], self.CITY)
        cities.qualities(b)
        return b

    def test_the_label_of_the_price_says_what_kind_it_is(self):
        b = self.read(
            ("entry", 54, 60, "Tunnel Nose"), ("prose", 54, 80, "You dig."), ("prose", 54, 95, "Cost: 7"),
            ("prose", 54, 110, "Game Effect: You dig faster."),
            ("entry", 54, 140, "Blinking"), ("prose", 54, 160, "<b>Bonus:</b> 4 Points"),
            ("entry", 54, 200, "Deep"), ("prose", 54, 220, "Cost: 9 Karma/level (max level 6)"),
            ("entry", 54, 260, "Wet"), ("prose", 54, 280, "Cost: 8 Karma per level"), ("prose", 54, 295, "One paw for each level (maximum 5)."),
            ("entry", 54, 330, "Uncle"), ("prose", 54, 350, "Cost: 11 or 13 Karma"),
        )  # fmt: skip
        self.assertEqual(b.problems, [])
        got = [(i["name"], i["category"], i.get("karma"), i.get("maxLevel")) for i in b.items]
        self.assertEqual(got, [
            ("Tunnel Nose", "Positive", "7", None), ("Blinking", "Negative", "-4", None),
            ("Deep", "Positive", "9", 6), ("Wet", "Positive", "8", 5), ("Uncle", "Positive", None, None),
        ])  # fmt: skip
        self.assertEqual([p["karma"] for p in b.items[-1]["prices"]], [11, 13])
        self.assertEqual({i["source"] for i in b.items}, {"BER"})

    def test_a_quality_without_a_price_is_a_problem(self):
        b = self.read(("entry", 54, 60, "Tunnel Nose"), ("prose", 54, 80, "You dig."))
        self.assertEqual((len(b.items), len(b.problems)), (0, 1))

    def test_a_printing_that_is_not_there_is_left_out(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertIsNone(extract.read_city(self.CITY, Path(d), None))
            (Path(d) / "b.pdf").touch()
            self.assertEqual(cities.path(Path(d), self.CITY).name, "b.pdf")
            b = extract.read_city(self.CITY, Path(d), lambda path: book([], []).pages)
        self.assertEqual([i["code"] for i in b.items], ["BER"])
        self.assertEqual(extract.absent([b]), {"FS", "HKG", "SEA"})

    def shelf(self, *texts, headings=()):
        """The second page has the goods."""
        city = cities.City("BER", "Molehill", ("a.pdf",), (0, 0), gear=(1, 1))
        with unittest.mock.patch.object(cities, "BY_SOURCE", {"BER": city}):
            b = cities.book(book([("prose", 54, 60, "Cost: 3 Karma")], [*headings, *texts]).pages, city)
            cities.goods(b)
        return b

    def test_a_table_without_names_is_about_what_its_title_says(self):
        b = self.shelf(
            ("title", 60, 160, "rubber boots"),
            *row(180, "ARMOR", "SIZE", "AVAIL", "COST", role="head"), *row(192, "3", "Huge", "2", "1,100¥"),
            ("title", 60, 260, "digging pole"),
            *row(280, "DV", "ATTACK RATING", "AVAIL", "COST", role="head"), *row(292, "2S", "7/—/—/—/—", "4", "70¥"),
            ("title", 60, 360, "glowing paws"),
            *row(380, "ESSENCE", "CAPACITY", "AVAIL", "COST", role="head"), *row(392, ".07", "—", "4", "70¥"),
            headings=[("entry", 54, 60, "Rubber Boots")],
        )  # fmt: skip
        self.assertEqual(b.problems, [])
        got = [(i["kind"], i["name"], i["cost"], i["page"]) for i in b.items]
        self.assertEqual(got, [
            ("gear/gears", "Rubber Boots", "1100", "1"), ("weapons/weapons", "Digging pole", "70", "1"),
            ("cyberware/cyberwares", "Glowing paws", "70", "1"),
        ])  # fmt: skip
        self.assertEqual((b.items[0]["armorRating"], b.items[0]["size"]), (3, "Huge"))
        self.assertEqual(b.items[1]["attackRatings"], [7, None, None, None, None])
        self.assertEqual(b.items[2]["ess"], "0.07")

    def test_clothes_can_cost_part_of_what_they_go_on(self):
        b = self.shelf(
            ("title", 60, 160, "mud gear"),
            *row(180, "ITEM", "DR", "CAP", "AVAIL", "COST", role="head", xs=(60, 200, 240, 280, 330)),
            *row(192, "Cap", "+2", "—", "3", "Armor cost increased 7%", xs=(60, 200, 240, 280, 330)),
            *row(204, "Poncho", "—", "—", "3", "7¥", xs=(60, 200, 240, 280, 330)),
            ("title", 60, 260, "maps"),
            *row(280, "ITEM", "AVAIL", "COST", role="head"),
            *row(292, "Sniffer", "3", "(rating x 30)¥ per year"), *row(304, "Mole drone", "4", "90¥"),
        )  # fmt: skip
        self.assertEqual(b.problems, [])
        cap, poncho, sniffer, drone = b.items
        self.assertEqual((cap["kind"], cap["cost"], cap["holderPercent"], cap["defenseRating"]), ("armor/armors", "0", 7, 2))
        self.assertNotIn("defenseRating", poncho)
        self.assertEqual((sniffer["cost"], sniffer["costFor"], sniffer["rated"]), ("Rating * 30", "year", True))
        self.assertEqual((drone["kind"], drone["isDrone"]), ("vehicles/vehicles", True))

    def test_vehicles_can_lack_a_pilot_and_have_a_second_way_to_move(self):
        heads = ("HANDL", "ACCEL.", "INTERVAL", "TOP SPD", "BODY", "ARM", "PILOT", "SENS", "SEAT", "AVAIL (HERE)", "COST")
        at = tuple(range(60, 60 + 45 * 11, 45))
        b = self.shelf(
            ("title", 60, 160, "Mole Cart"),
            *row(180, *heads, role="head", xs=at),
            *row(192, "4/3 (2)", "8 (15)", "10", "60 (90)", "8", "6", "—", "—", "2/8", "4(I)", "32.000¥", xs=at),
            ("cell", 60, 210, "Similar Models: Vole Cart, Shrew Standard Equipment: a bell"),
        )  # fmt: skip
        self.assertEqual(b.problems, [])
        (cart,) = b.items
        self.assertEqual((cart["name"], cart["cost"], cart["handlingThresholdOffRoad"]), ("Mole Cart", "32000", 3))
        self.assertEqual((cart["acceleration"], cart["seatCountSecond"], cart["legality"]), (8, 8, "illegal"))
        self.assertNotIn("pilotRating", cart)
        self.assertEqual(cart["otherMode"], {"handling": "2", "acceleration": "15", "topSpeed": "90"})
        self.assertEqual(cart["similarModels"], ["Vole Cart", "Shrew"])

    def test_weapons_can_stand_in_brackets(self):
        b = self.shelf(
            ("cell", 60, 160, "Pea Shooter 3 [Heavy Pistol, DV 2P, SA/BF, 9/8/7/—/— ,"),
            ("cell", 66, 172, "12(c), Avail: 5(L), Cost: 1,250¥]"),
            ("cell", 60, 190, "Bean Thrower [Shotgun, DV 3P(f), SA, 1/2/3/4/5, 5(m), Avail: 2, Cost: 20¥]"),
        )  # fmt: skip
        self.assertEqual(b.problems, [])
        pea, bean = b.items
        self.assertEqual((pea["name"], pea["category"], pea["cost"]), ("Pea Shooter 3", "Heavy Pistols", "1250"))
        self.assertEqual((pea["attackRatings"], pea["firingModes"]), ([9, 8, 7, None, None], ["SA", "BF"]))
        self.assertEqual((bean["damageValue"], bean["flechette"], bean["category"]), (3, True, "Shotguns"))

    def test_goods_nobody_can_read_are_a_problem(self):
        b = self.shelf(
            ("title", 60, 160, "odd things"),
            *row(180, "ITEM", "SMELL", "COST", role="head"), *row(192, "Sock", "bad", "2¥"),
            ("cell", 60, 260, "Pea Shooter 3 [Heavy Pistol, DV 2P]"),
        )  # fmt: skip
        self.assertEqual(len(b.problems), 2, b.problems)


class Links(unittest.TestCase):
    def test_an_infection_knows_the_highest_attributes_it_leaves(self):
        rot = {"kind": "qualities/qualities", "id": "rot", "name": "Rotter", "infected": True}
        row = {"kind": "metatypes/infected", "infectedAs": "Rotter", "metatypeOf": "Mole", "maximum": {"bod": 11}}
        extract.link_infected([rot, row, {**row, "metatypeOf": "Vole", "maximum": {"bod": 3}}, {**row, "infectedAs": "X"}])
        self.assertEqual(rot["infectedMaximums"], {"Mole": {"bod": 11}, "Vole": {"bod": 3}})


class Output(unittest.TestCase):
    def test_running_text_is_reported(self):
        items = [{"id": "x", "speed": "Slow. You hum"}, {"id": "y", "speed": "9 minutes"}]
        self.assertEqual(len(extract.check_prose(items)), 1)

    def test_equal_entries_are_kept_once_and_others_get_their_own_id(self):
        items = [{"kind": "k", "id": "x", "name": "X", "category": c, "cost": n} for c, n in (("A", 1), ("B", 1), ("C", 2))]
        out = extract.separate_ids(items)
        self.assertEqual([i["id"] for i in out], ["x", "x-c"])
        self.assertEqual(out[0]["alsoCategory"], "B")


LETTERS = ("B", "A", "R", "S", "W", "L", "I", "C", "ESS")


def stat_block(x, y, name, values, *lines, more=("7", "8/2", "A1, I3", "11", "9/9/+1"), heads=LETTERS):
    """As the books print them: a name, two rows of values, and lines with labels."""
    xs = [x + 10 + 21 * i for i in range(len(heads))]
    second = [x + 50 + 24 * i for i in range(5)]
    out = [("sub", x, y, name), *row(y + 18, *heads, role="head", xs=xs), *row(y + 27, *values, xs=xs)]
    out += [*row(y + 41, "DR", "I/ID", "AC", "CM", "MOVE", role="head", xs=second), *row(y + 50, *more, xs=second)]
    return out + [("cell", x, y + 66 + 8 * i, text) for i, text in enumerate(lines)]


VALUES = ("4", "3(5)", "3", "3", "4", "2", "3", "2", "6")


class Opponents(unittest.TestCase):
    def two(self, name="flock of geese"):
        return [
            ("group", 54, 40, "Professional Rating 2: Pond Life"),
            *stat_block(60, 100, name, VALUES, "<b>Skills:</b> Honking 3 (Loud +2),", "Biting 2", "<b>Weapons:</b>", "Beak [Blade, DV 1P] Wing [Club, DV 2S]"),
            *stat_block(310, 104, "Old Swan", ("5(+2)", *VALUES[1:]), "<b>Skills:</b> Hissing 5"),
        ]

    def test_two_blocks_beside_each_other_are_an_opponent_and_a_lieutenant(self):
        b = book(self.two())
        npcs.read(b, (0, 0), npcs.core_names)
        self.assertEqual(b.problems, [])
        geese, swan = b.items
        self.assertEqual((geese["name"], geese["category"], geese["professionalRating"]), ("flock of geese", "Pond Life", "2"))
        self.assertEqual(geese["attributes"], dict(zip(("bod", "agi", "rea", "str", "wil", "log", "int", "cha", "ess"), VALUES)))
        self.assertEqual((geese["initiative"], geese["initiativeDice"], geese["conditionMonitor"]), ("8", "2", "11"))
        self.assertEqual(geese["skills"], "Honking 3 (Loud +2), Biting 2")
        self.assertEqual(geese["lines"], [{"label": "Weapons", "texts": ["Beak [Blade, DV 1P]", "Wing [Club, DV 2S]"]}])
        self.assertEqual((swan["attributes"]["bod"], swan["lieutenant"], geese.get("lieutenant")), ("5(+2)", "True", None))

    def test_headings_with_a_rating_are_opponents_and_others_are_groups(self):
        b = book([
            ("group", 54, 40, "Pond Life"), ("entry", 54, 60, "Goose"), ("sub", 54, 75, "(Swan, Professional Rating 4)"),
            *stat_block(60, 130, "goose", VALUES, "<b>Skills:</b> Honking 3"),
        ])  # fmt: skip
        npcs.read(b, (0, 0), npcs.combat_names)
        self.assertEqual((b.problems, b.notes), ([], []))
        (goose,) = b.items
        self.assertEqual((goose["category"], goose["professionalRating"]), ("Pond Life", "4"))
        self.assertEqual(goose["lines"], [{"label": "Notes", "texts": ["Swan"]}])

    def test_a_name_without_its_block_and_a_value_nobody_reads_are_problems(self):
        b = book([*self.two(), ("sub", 60, 500, "Duck")])
        npcs.read(b, (0, 0), npcs.core_names)
        self.assertEqual((len(b.problems), b.items), (1, []))
        b = book([("group", 54, 40, "Professional Rating 2"), *stat_block(60, 100, "Goose", ("many", *VALUES[1:]), "<b>Skills:</b> Honking 3")])
        npcs.read(b, (0, 0), npcs.core_names)
        self.assertEqual(len(b.problems), 1)

    def test_values_that_touch_are_told_apart(self):
        f = layout.Fragment(1, 100, 140, 5, 12, "6(8) 6(10)", 7, "Amplitude", "#000000")
        self.assertEqual([(x.text, x.x0) for x in npcs.apart(f)], [("6(8)", 100), ("6(10)", 120)])
        f.markup = "A1, I3"
        self.assertEqual(npcs.apart(f), [f])


class Books(unittest.TestCase):
    def run_in_empty_folder(self, script, *args):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(__file__).resolve().parent / script
            return subprocess.run([sys.executable, "-I", str(path), *args], cwd=folder, capture_output=True, text=True)

    def test_the_pdfs_are_looked_for_in_the_folder_of_the_6e_books(self):
        for script in ("extract.py", "check.py"):
            done = self.run_in_empty_folder(script)
            self.assertEqual(done.returncode, 1, script)
            self.assertIn(f"Not found: vendor/6e-books/{extract.CORE}", done.stderr, script)

    def test_another_folder_can_be_named(self):
        for script in ("extract.py", "check.py"):
            done = self.run_in_empty_folder(script, "--books", "shelf")
            self.assertEqual(done.returncode, 1, script)
            self.assertIn(f"Not found: shelf/{extract.CORE}", done.stderr, script)


if __name__ == "__main__":
    unittest.main()
