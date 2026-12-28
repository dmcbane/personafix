"""Finds what a book says about something: its heading, and the text down to the next one."""

import re
from dataclasses import dataclass

from pages import BUYER, mended, norm, titles_of_numbers

MOST = 9000  # letters; more than that is a chapter, not a description
FAR = 12  # pages between a table and the texts of what is in it
RUN_IN = re.compile(r"^\s*([A-Z0-9][^.:;!?]{1,60}?)\s*:\s+\S")


@dataclass
class Found:
    text: str
    heading: str  # as it is printed
    exact: bool  # the heading is the name itself, not that of a group it belongs to
    page: int  # as it is printed


def bare(name):
    return re.sub(r"\s*[\(\[][^)\]]*[\)\]]", "", name).strip()


def names(name):
    """What the heading can be: pairs of a normalized name and whether it is the thing itself."""
    out = [(name, True), (bare(name), True)]
    plain = bare(name)
    if m := re.fullmatch(r"(.+?),? (?:Rating )?(?:\d+|[IVX]{1,4})", plain):
        out.append((m[1], True))
    if ", " in plain:
        first, last = plain.split(", ", 1)
        out.append((f"{last} {first}", True))
    for sign in (": ", " - ", " – "):
        if sign in plain:
            group, own = plain.split(sign, 1)
            out += [(own, True), (group, False)]
    if ", " in plain:
        out.append((plain.split(", ", 1)[0], False))
    if m := re.search(r"[\(\[]([^)\]]{4,})[\)\]]", name):
        out.append((m[1], False))
    seen, result = set(), []
    for text, exact in out:
        key = norm(text)
        if len(key) > 1 and key not in seen:
            seen.add(key)
            result.append((key, exact))
    return result


def same(printed, wanted):
    """Whether a heading is this name, also with something in parentheses or as a plural."""
    for text in (printed, bare(printed), re.sub(r"\s*[\(\[].*", "", printed), re.sub(r"\s+[\d/–-]+$", "", printed)):
        key = norm(text)
        if key and (key == wanted or key + "s" == wanted or key == wanted + "s"):
            return True
    return False


def in_group(printed, wanted):
    """Whether a heading is this name after that of its group: "Manipulation: Body Glove"."""
    group, colon, own = printed.partition(": ")
    return bool(colon and group.strip()) and same(own, wanted)


def says_something(text):
    """A sentence, not only a line of numbers."""
    return any(len(re.findall(r"\b[a-z]{2,}\b", s)) >= 5 for s in re.split(r"(?<=[.!?])\s", text) if re.search(r"[.!?]\W*$", s))


class Finder:
    def __init__(self, book):
        self.book = book

    def _title(self, i):
        """A heading that begins here, which can go on in the next lines. Returns its text and its end."""
        lines, text, j = self.book.lines, self.book.lines[i].text.strip(), i + 1
        while j < len(lines) and j < i + 3 and lines[j].style == lines[i].style and lines[j].page == lines[i].page:
            if not self.book.heading(lines[j]) or not 0 < lines[j].y - lines[j - 1].y < lines[i].style.size * 1.6:
                break
            text += " " + lines[j].text.strip()
            j += 1
        return text, j

    def _run_in(self, i):
        """The name at the beginning of a paragraph: "strong" in a font of its own, "plain" before a colon."""
        line = self.book.lines[i]
        if not self.book.prose(line) and not self.book.prose(self.book.lines[min(i + 1, len(self.book.lines) - 1)]):
            return None
        first, rest = line.parts[0], "".join(t for _, t in line.parts[1:])
        if first[0] != self.book.body and rest.strip() and (first[0].bold or first[0].stem != self.book.body.stem):
            return "strong", first[1].strip().rstrip(":.").strip()
        if (m := RUN_IN.match(line.text)) and self._begins(i):
            return "plain", m[1]
        return None

    def _begins(self, i):
        """Whether a paragraph begins here."""
        lines = self.book.lines
        if i == 0 or not self.book.prose(lines[i - 1]) or lines[i].page != lines[i - 1].page:
            return True
        return lines[i].x - lines[i - 1].x > 15 or bool(re.search(r"[.!?:”\")]\s*$", lines[i - 1].text))

    def _body(self, start, stop, prose=None):
        """The lines of running text from here to where `stop` says, or to a heading of the same rank."""
        lines, out, letters = self.book.lines, [], 0
        prose = prose or self.book.prose
        i = start
        while i < len(lines) and lines[i].page <= lines[start].page + 2 and letters < MOST:
            if stop(i):
                on = self._goes_on(out, i, prose)
                if on is None:
                    break
                i = on
            if prose(lines[i]):
                if out and self._backwards(out[-1], lines[i]):
                    # The file has the columns in another order: what follows is on the next page.
                    after = out[-1].page + 1
                    on = self._goes_on(out, self.book.start[after], prose) if after < len(self.book.pages) else None
                    if on is None:
                        if not self._ends(out[-1]):
                            out.append("…")
                        break
                    i = on
                out.append(lines[i])
                letters += len(lines[i].text)
            i += 1
        return out, i

    @staticmethod
    def _backwards(before, line):
        """Up and to the left on the same page, where nobody goes on reading."""
        return line.page == before.page and line.y < before.y and line.x < before.x - 250

    @staticmethod
    def _ends(line):
        return bool(re.search(r"[.!?:…”\"’)]\s*$", line.text))

    def _goes_on(self, out, i, prose):
        """Where a sentence goes on that a table or the end of a page has cut."""
        if not out or self._ends(out[-1]):
            return None
        lines = self.book.lines
        for j in range(i, min(i + 80, len(lines))):
            if prose(lines[j]):
                return j if re.match(r"\s*[a-z]", lines[j].text) else None
        return None

    def _other_font(self, i, at):
        """Some books set descriptions in a font of their own: then what is right below the heading counts."""
        lines, head = self.book.lines, self.book.lines[i]
        if at >= len(lines):
            return None
        first = lines[at]
        below = 0 < first.y - head.y < head.style.size * 3 and abs(first.x - head.x) < 90 and first.page == head.page
        if not below or self.book.prose(first) or first.style == head.style or len(first.text.strip()) < 30:
            return None
        return lambda line: line.style.stem == first.style.stem and line.style.size == first.style.size and line.style != head.style

    def _own(self, i, at):
        """Whether the running text after a heading stands below it, or at the top of the next column."""
        lines, head = self.book.lines, self.book.lines[i]
        first = next((l for l in lines[at : at + 40] if self.book.prose(l)), None)
        if first is None or first.page > head.page + 1:
            return False
        if first.page > head.page:
            return True
        if head.style.size > 2 * self.book.body.size:  # the title of a whole page
            return True
        return abs(first.x - head.x) < 130 and first.y - head.y < 700 if first.y > head.y else first.x > head.x

    @staticmethod
    def _without_cells(lines):
        """A text begins with a capital. Before it there can be ends of cells in the body's font, which are
        short; anything else is the middle of another text, and then there is nothing."""
        for n, line in enumerate(lines):
            if isinstance(line, str) or not re.match(r"\W*[a-z]", line.text):
                return lines[n:]
            if len(line.text.strip()) > 45:
                return []
        return []

    def _near(self, i, first):
        head = self.book.lines[i]
        return first.page > head.page or first.y < head.y or first.y - head.y < head.style.size * 6

    def _under(self, i):
        """What is under a heading, in the font of the body or, if there is nothing right below it, in
        that of the lines there."""
        at = self._title(i)[1]
        usual = self._text_of(i, None) if self._own(i, at) else []
        first = next((l for l in usual if not isinstance(l, str)), None)
        good = bool(first) and says_something(self.join(usual))
        if good and self._near(i, first) and not isinstance(usual[0], str):
            return usual
        other = self._other_font(i, at)
        found = self._text_of(i, other) if other else []
        return found if says_something(self.join(found)) else usual

    def _text_of(self, i, prose):
        """The text under a heading. Related things can stand above one text; then it is that of all."""
        lines, book = self.book.lines, self.book
        style = lines[i].style

        def stop(j):
            if prose and prose(lines[j]):
                return False
            if j == at and titles_of_numbers(lines[j].text):
                return False
            return book.heading(lines[j]) and (lines[j].style == style or lines[j].style.size >= style.size)

        _, at = self._title(i)
        out = []
        for _ in range(6):
            more, end = self._body(at, stop, prose)
            out += more
            if end == at:  # two in a row without anything between them: a list
                return []
            if says_something(self.join(out)) or end >= len(lines) or lines[end].style != style or lines[end].page > lines[i].page + 1:
                break
            title, at = self._title(end)
            out.append(title)
        return out

    def _after(self, i, how):
        """What follows a name at the beginning of a paragraph, down to the next such paragraph."""
        lines, book = self.book.lines, self.book
        style = lines[i].style

        def stop(j):
            if j == i:
                return False
            if book.heading(lines[j]):
                return True
            other = self._run_in(j)
            return bool(other) and other[0] == how and (how == "plain" or lines[j].style == style)

        return self._body(i, stop)[0]

    def join(self, lines):
        """Lines as paragraphs, with words that were split at the end of a line put together."""
        paragraphs, before = [], None
        for line in lines:
            text = line.strip() if isinstance(line, str) else re.sub(r"\s+", " ", line.text).strip()
            if isinstance(line, str):
                paragraphs.append(text)
                before = None
                continue
            new = before is None or (line.x - before.x > 15 and line.x - before.x < 90 and line.page == before.page)
            if new:
                paragraphs.append(text)
            elif m := re.search(r"([A-Za-z]+)-$", paragraphs[-1]):
                paragraphs[-1] = self._mended(paragraphs[-1], m[1], text)
            else:
                paragraphs[-1] += " " + text
            before = line
        return "\n".join(re.sub(r"(?<=\w) ([.,;])(?=\s|$)", r"\1", mended(p)) for p in paragraphs if p)

    def _mended(self, text, head, rest):
        tail = re.match(r"[A-Za-z]+", rest)
        if not tail or not rest[0].islower():
            return text + rest
        whole, split = (head + tail[0]).lower(), f"{head}-{tail[0]}".lower()
        keep = self.book.words[split] > self.book.words[whole]
        return (text if keep else text[:-1]) + rest

    def find(self, name, page):
        """What the book says about `name`, said to be on this printed page. That can be the page of a table,
        and the text a few pages away; then only the name itself counts."""
        at = page + self.book.offset
        found = self._best(name, (at, at + 1, at - 1), True)
        if not found or not found.exact:
            around = [at + d * way for d in range(2, FAR + 1) for way in (1, -1)]
            found = self._best(name, around, False) or found
        if found and BUYER.search(found.text):
            raise ValueError(f"the buyer's line is in the text of {name}")
        return found

    def _best(self, name, pages, groups):
        book, best = self.book, None
        for rank, (wanted, exact) in enumerate(names(name)):
            if not exact and not groups:
                continue
            for near, p in enumerate(pages):
                if not 0 <= p < len(book.pages):
                    continue
                for i in range(book.start[p], book.start[p + 1]):
                    got = self._try(i, wanted, exact)
                    if not got:
                        continue
                    form, heading, lines = got
                    text = self.join(lines)
                    # A name before a colon can be anything, if it isn't where it should be.
                    if not says_something(text) or (not groups and form > 1):
                        continue
                    score = (not exact, near > 0, form, rank, near)
                    if best is None or score < best[0]:
                        text = text if len(text) < MOST else text[:MOST].rsplit(" ", 1)[0] + " …"
                        best = score, Found(text, heading, exact, p - book.offset)
        return best and best[1]

    def _try(self, i, wanted, exact):
        book = self.book
        if book.heading(book.lines[i]):
            for title in {self._title(i)[0], book.lines[i].text.strip()}:
                own = same(title, wanted)
                if (own or exact and in_group(title, wanted)) and (lines := self._under(i)):
                    kept = self._without_cells(lines)
                    first = next((l for l in kept if not isinstance(l, str)), None)
                    if first:
                        form = 0 if kept == lines and self._near(i, first) else 3
                        return (form if own else max(form, 2)), title, kept
        if (run := self._run_in(i)) and same(run[1], wanted):
            return (1 if run[0] == "strong" else 2), run[1], self._after(i, run[0])
        return None
