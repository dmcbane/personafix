# Texts from your own books

The app can show what your own rulebooks say about a thing: a quality, a weapon, a spell, an action. Click the
small **i** beside its name, while building a character, on the sheet or in play. Without the books it shows
the title of the book and the page.

personafix has no texts of the books and never will. A program reads them from the PDFs you own, on your
computer, into a file that stays there.

## Reading them

You need the PDFs, Python 3 and `pdftohtml` (from poppler), and the game data (`make migrate`). Put the PDFs in
`vendor/4e-books/`, `vendor/5e-books/` and `vendor/6e-books/`, then:

```sh
make extract-texts
```

It takes a minute or two and writes to `vendor/book-text/`:

- `texts.db`: the texts, which the app reads. It is looked for in `vendor/book-text/` beside the
  `game_data.db` you load, so take the folder along if you move that file.
- `missing.tsv`: everything without a text, with the reason: `no PDF of the book`, `no heading with a text`
  (often things that only stand in a table) or `the game data has no page`.

Run it again after `make migrate` if things were added, or when you have another book.

A PDF is found by the title in its file name; of several printings the last one counts. If one isn't found, or
the wrong one is taken, say so in `vendor/book-text/books.json`, with the code of the book as in the game data:

```json
{"SR5": {"SR5": "my core rulebook.pdf"}}
```

## What to expect

- The texts are in the language of your PDFs, whatever language the app has.
- The program knows headings, body text and tables by their fonts and places. It gets most texts right, but not all:
  a table in the middle can leave a stray line, and a text can end too early. An unfinished one ends in "…".
  The page is always there to look it up.
- If only a group is described, such as all sizes of something, the app shows that text and says so.

## They stay with you

The texts are the publisher's. The file is in an ignored folder, so it can't get into the repository or a
release. No text is copied into the game data or a character, so none is in a campaign file, an export, a
sheet, what a plugin sees, or what goes to a hub. Tests make sure of that
(`apps/desktop/src-tauri/src/commands/book_texts.rs`). The line with the buyer's name that some shops print on each
page is left out. Don't pass the folder on.

## For developers

`tools/book_text/pages.py` reads the pages (`pdftohtml -xml`), `find.py` finds a name and the text under it, and
`extract.py` goes through the game data. `crates/data/src/book_text.rs` is the only code that reads the
file, for the command `describe_entry`; `apps/desktop/src/components/BookText.tsx` has the button (`About`) and
the dialog. Tests only have invented texts: `make test-book-text`.
