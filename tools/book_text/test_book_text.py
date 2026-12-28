"""Tests for the reader of descriptions. Every text in here is invented."""

import contextlib
import io
import sqlite3
import sys
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).parent))

import extract  # noqa: E402
from extract import pdf_for  # noqa: E402
from find import Finder, names, same  # noqa: E402
from pages import Book, mended, parse, titles_of_numbers  # noqa: E402

BODY, HEAD, CELL, STRONG, BIG, HUGE, OTHER = range(7)
FONTS = """
<fontspec id="0" size="26" family="ABCDEF+Goose" color="#000000"/>
<fontspec id="1" size="30" family="Swan" color="#000000"/>
<fontspec id="2" size="22" family="Duck-Cn" color="#ffffff"/>
<fontspec id="3" size="26" family="Goose-Bold" color="#000000"/>
<fontspec id="4" size="48" family="Swan" color="#000000"/>
<fontspec id="5" size="144" family="Swan" color="#000000"/>
<fontspec id="6" size="26" family="Heron" color="#000000"/>
"""


def page(number, *lines):
    """Each line is (font, text) or (font, text, x) or a list of (font, text) side by side."""
    out, y = [f'<page number="{number}">', FONTS], 200
    for line in lines:
        parts = line if isinstance(line, list) else [line]
        x = parts[0][2] if len(parts[0]) > 2 else 100
        for font, text, *_ in parts:
            width = len(text) * 10
            out.append(f'<text top="{y}" left="{x}" width="{width}" height="30" font="{font}">{text}</text>')
            x += width
        y += 34
    out.append(f'<text top="2000" left="100" width="20" height="30" font="0">{number + 2}</text>')
    out.append('<text top="2040" left="100" width="300" height="30" font="0">Some Body (Order #123456)</text>')
    out.append(f'<text top="2080" left="100" width="300" height="30" font="1">Geese of the World</text></page>')
    return "".join(out)


def filler(first):
    return [page(n, (HEAD, chr(96 + n) * 9), (BODY, f"Nothing about {chr(96 + n) * 9} stands here, page after page, line after line.")) for n in range(first, 12)]


def finder(*pages):
    return Finder(Book(parse("".join([*pages, *filler(len(pages) + 1)]))))


class Headings(unittest.TestCase):
    def test_from_the_heading_to_the_next_one(self):
        f = finder(page(1, (BIG, "BIRDS"), (HEAD, "GREY GOOSE (LARGE)"), (BODY, "It honks at every-"), (BODY, "body who comes near it."),
                        (BODY, "It also bites, if it has to do so.", 140), (HEAD, "SWAN"), (BODY, "It is another bird that is white.")))
        found = f.find("Grey Goose", 3)
        self.assertEqual(found.text, "It honks at everybody who comes near it.\nIt also bites, if it has to do so.")
        self.assertEqual((found.heading, found.exact, found.page), ("GREY GOOSE (LARGE)", True, 3))

    def test_a_table_that_names_it_first_is_not_it(self):
        f = finder(page(1, (CELL, "Grey Goose"), (CELL, "12¥"), (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come near."), (CELL, "Honk"), (BODY, "Then it goes away to sleep.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near. Then it goes away to sleep.")

    def test_a_box_or_a_table_in_the_middle_of_a_sentence(self):
        table = [(HEAD, "BIRDS", 900), (HEAD, "PRICE", 1000)]
        f = finder(page(1, (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come"), *table, (BODY, "near, by day and by night."), (HEAD, "SWAN"), (BODY, "it is another bird that is white.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near, by day and by night.")
        box = [(HEAD, f"Once upon a time there was a goose, {n}", 900) for n in range(5)]
        f = finder(page(1, (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come near."), *box, (BODY, "It does so by day and by night.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near. It does so by day and by night.")

    def test_a_cell_in_the_font_of_a_heading_has_no_text(self):
        f = finder(page(1, (HEAD, "Grey Goose", 900), (HEAD, "12¥", 1100), (BODY, "Swans are birds that are all white.")))
        self.assertIsNone(f.find("Grey Goose", 3))
        row = page(1, (BODY, "Birds and what they cost are here."), (BODY, "It honks at all who come near.")).replace("</page>", "")
        cells = '<text top="110" left="100" width="90" height="30" font="1">Grey Goose</text><text top="110" left="300" width="90" height="30" font="1">12¥</text>'
        f = finder(row.replace('<text top="200"', cells + '<text top="200"') + "</page>")
        self.assertIsNone(f.find("Grey Goose", 3))

    def test_two_headings_side_by_side(self):
        rows = [(1, 200, 100, "GREY GOOSE"), (1, 200, 600, "SWAN"), (0, 240, 100, "It honks at all who come near."), (0, 240, 600, "It is another bird that is white.")]
        text = "".join(f'<text top="{y}" left="{x}" width="300" height="30" font="{f}">{t}</text>' for f, y, x, t in (rows[0], rows[2], rows[1], rows[3]))
        f = finder(f'<page number="1">{FONTS}{text}</page>')
        self.assertEqual(f.find("Grey Goose", 3).text, rows[2][3])
        self.assertEqual(f.find("Swan", 3).text, rows[3][3])

    def test_over_the_end_of_a_page(self):
        f = finder(page(1, (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come")), page(2, (BODY, "near, by day and by night."), (HEAD, "SWAN")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near, by day and by night.")

    def test_the_page_is_one_off(self):
        f = finder(page(1, (BODY, "Birds are on the next page of it.")), page(2, (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come near.")))
        self.assertEqual(f.find("Grey Goose", 3).page, 4)

    def test_the_page_is_that_of_a_table(self):
        f = finder(page(1, (CELL, "Grey Goose"), (CELL, "12¥")), page(2, (BODY, "Birds are on the next page of it.")), page(3, (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come near.")))
        self.assertEqual(f.find("Grey Goose", 3).page, 5)
        # The group that something belongs to is only looked for where it should be.
        self.assertIsNone(f.find("Grey Goose: Feather", 3))

    def test_several_headings_above_one_text(self):
        f = finder(page(1, (HEAD, "Peck"), (BODY, "Type: P"), (HEAD, "Bite (Hard)"), (BODY, "Type: M"), (BODY, "Both of these do hurt a lot."), (HEAD, "Hiss"), (BODY, "It only sounds bad to the ear.")))
        self.assertEqual(f.find("Peck", 3).text, "Type: P\nBite (Hard)\nType: M Both of these do hurt a lot.")
        self.assertEqual(f.find("Bite", 3).text, "Type: M Both of these do hurt a lot.")

    def test_nothing_is_made_up(self):
        f = finder(page(1, (HEAD, "GREY GOOSE"), (HEAD, "SWAN"), (BODY, "It is another bird that is white.")), page(2, (CELL, "Duck"), (BODY, "12¥")))
        self.assertIsNone(f.find("Duck", 4))
        self.assertIsNone(f.find("Heron", 3))


    def test_the_end_of_a_cell_before_the_text(self):
        f = finder(page(1, (HEAD, "GREY GOOSE"), (BODY, "minimum 1 egg"), (BODY, "Geese honk at all who come near.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "Geese honk at all who come near.")
        f = finder(page(1, (HEAD, "GREY GOOSE"), (BODY, "swans, on the other hand, are birds that are all white from birth."), (BODY, "Ducks are not white at all but brown.")))
        self.assertIsNone(f.find("Grey Goose", 3))


    def test_a_text_in_a_font_of_its_own(self):
        f = finder(page(1, (HEAD, "GREY GOOSE"), (OTHER, "It honks at all who come near to"), (OTHER, "its pond."), (HEAD, "SWAN"), (BODY, "It is another bird that is white.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near to its pond.")

    def test_the_titles_of_a_table_of_numbers_are_no_heading(self):
        for titles in ("Handl Accel Speed Pilot Body Armor Sensor Avail Cost", "B A R S C I L W EDG ESS M Init IP"):
            f = finder(page(1, (OTHER, "GREY GOOSE"), (STRONG, titles), (CELL, "+1"), (BODY, "It honks at all who come near."), (STRONG, "SWAN"), (BODY, "It is another bird that is white.")))
            self.assertEqual(f.find("Grey Goose", 3).text, f"{titles} It honks at all who come near.")
        # Below a text it belongs to what comes next.
        f = finder(page(1, (OTHER, "GREY GOOSE"), (BODY, "It honks at all who come near."), (STRONG, titles), (CELL, "+1"), (STRONG, "SWAN"), (BODY, "It is another bird that is white.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near.")
        self.assertEqual(f.find("Swan", 3).text, "It is another bird that is white.")
        self.assertFalse(titles_of_numbers("Armor and Body"))
        self.assertFalse(titles_of_numbers("The Speed and Handling of a Pilot"))

    def test_numbers_in_another_font_are_not_the_text(self):
        f = finder(page(1, (HEAD, "GREY GOOSE"), (OTHER, "Price: 12¥ for each and every one"), (BODY, "It honks at all who come near."), (HEAD, "SWAN")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near.")

    def test_columns_in_another_order(self):
        right = page(1, (HEAD, "GREY GOOSE", 900), (BODY, "It honks at all who come", 900)).replace("</page>", "")
        left = '<text top="100" left="100" width="300" height="30" font="0">Swans, however, never bite.</text></page>'
        f = finder(right.replace('top="200"', 'top="900"').replace('top="234"', 'top="934"') + left, page(2, (BODY, "near, by day and by night."), (HEAD, "SWAN"), (BODY, "It is another bird that is white.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near, by day and by night.")

    def test_a_page_for_each(self):
        f = finder(page(1, (HUGE, "GREY GOOSE", 600), (CELL, "Honk"), (BODY, "It honks at all who come near.")), page(2, (HUGE, "SWAN", 600), (BODY, "It is another bird that is white.")))
        self.assertEqual(f.find("Grey Goose", 3).text, "It honks at all who come near.")


class RunIns(unittest.TestCase):
    def test_a_name_in_bold_at_the_beginning_of_a_paragraph(self):
        f = finder(page(1, [(STRONG, "Honk: "), (BODY, "It is loud in the")], (BODY, "whole of the village."), [(STRONG, "Hiss: "), (BODY, "It is not as loud as that.")]))
        self.assertEqual(f.find("Honk", 3).text, "Honk: It is loud in the whole of the village.")

    def test_a_name_before_a_colon(self):
        f = finder(page(1, (BODY, "Honk: It is loud in the", 140), (BODY, "whole of the village. Note: all of it."), (BODY, "Hiss: It is not as loud as that.", 140)))
        self.assertEqual(f.find("Honk", 3).text, "Honk: It is loud in the whole of the village. Note: all of it.")


    def test_it_is_better_than_a_heading_far_above_other_things(self):
        f = finder(page(1, (HEAD, "Honk"), *[(CELL, f"{n} feathers {n}") for n in range(8)], (BODY, "Birds are animals that can fly."), [(STRONG, "Honk: "), (BODY, "It is loud in the whole village.")]))
        self.assertEqual(f.find("Honk", 3).text, "Honk: It is loud in the whole village.")


class Names(unittest.TestCase):
    def test_a_group_is_no_exact_match(self):
        f = finder(page(1, (HEAD, "FEATHERS"), (BODY, "They come in all sizes and colors.")))
        found = f.find("Feathers: Blue", 3)
        self.assertEqual((found.heading, found.exact), ("FEATHERS", False))
        self.assertTrue(f.find("Feathers 2", 3).exact)

    def test_a_heading_that_names_the_group_first(self):
        birds = (HEAD, "Birds: Grey Goose (Large)"), (BODY, "It honks at all who come near.")
        found = finder(page(1, *birds)).find("Grey Goose", 3)
        self.assertEqual((found.text, found.heading, found.exact), ("It honks at all who come near.", "Birds: Grey Goose (Large)", True))
        # A heading with only the name is better, and on another page such a heading can be about anything.
        self.assertEqual(finder(page(1, *birds, (HEAD, "Grey Goose"), (BODY, "It also bites when it has to."))).find("Grey Goose", 3).text, "It also bites when it has to.")
        self.assertIsNone(finder(page(1, *birds)).find("Grey Goose", 6))
        self.assertIsNone(finder(page(1, *birds)).find("Goose", 3))

    def test_what_a_name_can_look_like(self):
        self.assertIn(("bluefeathers", True), names("Feathers, Blue"))
        self.assertTrue(same("Blue Feather (Rare)", "bluefeathers"))
        self.assertFalse(same("Blue Feathered Hat", "bluefeathers"))
        self.assertTrue(same("Blue Feathers 3", "bluefeathers"))

    def test_words_torn_apart_after_a_ligature(self):
        self.assertEqual(mended("Th e effi  cient staff of the fl ying goose"), "The efficient staff of the flying goose")


class Files(unittest.TestCase):
    def test_the_file_of_a_book(self):
        files = [Path(f) for f in ("Shadowrun 4E - Geese.pdf", "Shadowrun 4E - Geese (Second Printing).pdf", "Shadowrun_Swan_&_Duck.pdf", "CAT1_SR6_Core_City_Edition_Pond.pdf")]
        name = lambda title: (found := pdf_for(title, files)) and found.name
        self.assertEqual(name("Geese"), files[1].name)
        self.assertEqual(name("Swan and Duck"), files[2].name)
        self.assertEqual(name("City Edition: Pond"), files[3].name)
        self.assertEqual(name("Shadowrun 6th Edition"), files[3].name)
        self.assertIsNone(name("Goose"))
        self.assertIsNone(name(""))


class Whole(unittest.TestCase):
    """The program from the game data to the file that the app reads."""

    def test_what_the_app_gets(self):
        with tempfile.TemporaryDirectory() as folder:
            at = Path(folder)
            db = sqlite3.connect(at / "game.db")
            db.execute("create table catalog (edition, kind, id, name, source, page, data_json)")
            db.executemany("insert into catalog values ('SR9', ?, ?, ?, ?, ?, ?)", [
                ("books/books", "g", "Geese", "", "", '{"code": "G", "name": "Geese"}'),
                ("birds/birds", "grey", "Grey Goose", "G", "3", "{}"),
                ("birds/birds", "blue", "Blue Goose", "G", "3", "{}"),
                ("birds/birds", "swan", "Swan", "S", "3", "{}"),
            ])
            db.commit()
            (at / "Geese.pdf").write_bytes(b"")
            pages = "".join([page(1, (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come near.")), *filler(2)])
            options = ["extract.py", "--books", f"SR9={at}", "--game-data", str(at / "game.db"), "--out", str(at / "out")]
            with mock.patch.object(extract, "xml_of", lambda _: pages), mock.patch.object(extract, "ProcessPoolExecutor", ThreadPoolExecutor), \
                 mock.patch.object(sys, "argv", options), contextlib.redirect_stdout(io.StringIO()):
                extract.main()
            made = sqlite3.connect(at / "out/texts.db")
            self.assertEqual(made.execute("select id, heading, exact, source, page, text from texts").fetchall(),
                             [("grey", "GREY GOOSE", 1, "G", "3", "It honks at all who come near.")])
            self.assertEqual(made.execute("select * from no_pdf").fetchall(), [("SR9", "S")])
            missing = (at / "out/missing.tsv").read_text().splitlines()
            self.assertEqual([m.split("\t")[3] for m in missing], ["blue", "swan"])


class Private(unittest.TestCase):
    def test_the_buyer_is_never_in_a_text(self):
        f = finder(page(1, (HEAD, "GREY GOOSE"), (BODY, "It honks at all who come")), page(2, (BODY, "near, by day and by night.")))
        text = f.find("Grey Goose", 3).text
        for word in ("Order", "Some Body", "Geese of the World"):
            self.assertNotIn(word, text)
        self.assertNotIn("Order", " ".join(l.text for l in f.book.lines))


if __name__ == "__main__":
    unittest.main()
