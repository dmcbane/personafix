"""Reads what your own books say about the things in the game data. See docs/book-texts.md.

The texts are for you alone: they stay in an ignored folder, in a file that nothing else reads
but the app on this machine.
"""

import argparse
import json
import re
import sqlite3
import sys
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from find import Finder  # noqa: E402
from pages import BUYER, Book, norm, parse, xml_of  # noqa: E402

# What nobody picks or uses under its own name: settings, tables, and lists of other things.
SKIPPED = re.compile(
    r"^(references|settings|sheets|priorities|ranges|packs|licenses|improvements|options|books|surroundings|people|tips)/"
    r"|/(categories|grades|costs|safehousecosts|prices|ammunitionprices|hobbiesvices|points|knowledgeskills)$"
)
NO_PDF = "no PDF of the book"
PRINTINGS = ("second", "third", "fourth", "fifth", "corrected")


def key(name):
    """The title in the name of a file or of a book, without what all of them have."""
    name = re.sub(r"\(.*?printing\)|\(.*?\)|\.pdf$", " ", name, flags=re.I).replace("_", " ").replace("&", " and ")
    name = re.sub(r"\b(cat\w+|shadowrun|sr\d\w?|4e|5e|6e|4th|5th|6th|fifth|sixth world|20th|anniversary|core|edition|rulebook|the)\b", " ", name, flags=re.I)
    return norm(name)


def printing(path):
    return max([i + 1 for i, word in enumerate(PRINTINGS) if re.search(rf"{word}\b.*printing", path.name, re.I)], default=0)


def pdf_for(title, files):
    """The PDF of a book. Of several printings, the last. A core rulebook has nothing left in its key, and
    each city's edition has all of the core rulebook."""
    if not title:
        return None
    wanted = key(title)
    fits = [f for f in files if key(f.name) == wanted]
    if not fits and not wanted:
        fits = [f for f in files if key(f.name).startswith("city")]
    return max(fits, key=printing) if fits else None


def rows_of(game):
    db = sqlite3.connect(f"file:{game}?mode=ro", uri=True)
    titles = {}
    for edition, data in db.execute("select edition, data_json from catalog where kind = 'books/books'"):
        book = json.loads(data)
        if book.get("code"):
            titles[edition, book["code"]] = book["name"]
    books = defaultdict(list)
    for edition, kind, id_, name, source, page in db.execute("select edition, kind, id, name, source, page from catalog"):
        if not SKIPPED.search(kind) and source:
            books[edition, source].append((kind, id_, name, page or ""))
    return titles, books


def read(job):
    """One book: its texts, and what wasn't found."""
    (edition, source), pdf, rows = job
    book = Book(parse(xml_of(pdf)))
    if book.offset is None:
        return (edition, source), [], [(kind, id_, name, page, "the PDF has no printed page numbers") for kind, id_, name, page in rows]
    finder, texts, missing = Finder(book), [], []
    for kind, id_, name, page in rows:
        number = re.match(r"\s*(\d+)", page)
        if not number or int(number[1]) == 0:
            missing.append((kind, id_, name, page, "the game data has no page"))
        elif found := finder.find(name, int(number[1])):
            texts.append((edition, kind, id_, found.heading, int(found.exact), source, str(found.page), found.text))
        else:
            missing.append((kind, id_, name, page, "no heading with a text"))
    return (edition, source), texts, missing


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--books", action="append", required=True, metavar="EDITION=FOLDER")
    args.add_argument("--game-data", default="game_data.db")
    args.add_argument("--out", type=Path, default=Path("vendor/book-text"))
    args.add_argument("--only", help="codes of books, with commas between them")
    args.add_argument("--jobs", type=int, default=4)
    args = args.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    folders = dict(b.split("=", 1) for b in args.books)
    files = {e: sorted(Path(f).glob("*.pdf")) for e, f in folders.items()}
    own = args.out / "books.json"  # {"SR4": {"XY": "name of the file.pdf"}}
    chosen = json.loads(own.read_text()) if own.exists() else {}
    titles, books = rows_of(args.game_data)
    jobs, missing = [], []
    for (edition, source), rows in sorted(books.items()):
        if args.only and source not in args.only.split(","):
            continue
        if named := chosen.get(edition, {}).get(source):
            pdf = Path(folders[edition]) / named
            if not pdf.exists():
                sys.exit(f"{own}: there is no {pdf}")
        else:
            pdf = pdf_for(titles.get((edition, source), ""), files.get(edition, []))
        if pdf:
            jobs.append(((edition, source), pdf, rows))
        else:
            missing += [(edition, source, kind, id_, name, page, NO_PDF) for kind, id_, name, page in rows]
    file = args.out / "texts.db.new"
    file.unlink(missing_ok=True)
    db = sqlite3.connect(file)
    db.execute(
        "create table texts (edition text, kind text, id text, heading text, exact integer, source text, page text, text text,"
        " primary key (edition, kind, id)) without rowid"
    )
    names = {(e, s): p.name for (e, s), p, _ in jobs}
    with ProcessPoolExecutor(args.jobs) as pool:
        for (edition, source), texts, gone in pool.map(read, jobs):
            if any(BUYER.search(t[-1]) for t in texts):
                sys.exit(f"{edition} {source}: the buyer's line is in a text")
            db.executemany("insert into texts values (?,?,?,?,?,?,?,?)", texts)
            missing += [(edition, source, *m) for m in gone]
            print(f"{edition} {source:5} {len(texts):5} of {len(texts) + len(gone):5}  {names[edition, source]}")
    # The app tells a book that isn't there from a text that wasn't found.
    db.execute("create table no_pdf (edition text, source text, primary key (edition, source)) without rowid")
    db.executemany("insert into no_pdf values (?,?)", sorted({m[:2] for m in missing if m[-1] == NO_PDF}))
    db.commit()
    db.close()
    if not args.only:
        file.replace(args.out / "texts.db")
    with open(args.out / "missing.tsv", "w") as out:
        out.writelines("\t".join(map(str, m)) + "\n" for m in sorted(missing))
    print("\nNot found, listed in", args.out / "missing.tsv")
    for why, n in Counter(m[-1] for m in missing).most_common():
        print(f"{n:6}  {why}")


if __name__ == "__main__":
    main()
