#!/usr/bin/env bash
# Makes game_data.db, the whole way from its sources. Use it through make:
#   make game-data            fetch or read whatever source is missing, then make the file
#   make rebuild-game-data    make the file anew from the sources in vendor/, without fetching
#   make game-data-status     say which sources are there
#   make copy-book-data FROM=host:Projects/personafix    the private files, from another machine
# The file is written elsewhere first, so a failure leaves the one that is there alone.
set -euo pipefail
cd "$(dirname "$0")/.."

MAKE=${MAKE:-make}
out=game_data.db
new=target/game_data.new.db
chummer="vendor/chummer5a/Chummer/data vendor/ChummerGenSR4/bin/data vendor/chummer6e/Chummer/data"
books=vendor/6e-books
core="Shadowrun_Sixth_World_Core_Rulebook_City_Edition_Hong_Kong.pdf"
companion="Shadowrun_Sixth_World_Companion_(Core_Character_Rulebook).pdf"

has_json() { # folder
  local f
  for f in "$1"/*.json; do [ -e "$f" ] && return 0; done
  return 1
}

line() { # what, there or not, what to do without it
  if [ "$2" = yes ]; then printf '  ok       %s\n' "$1"; else printf '  missing  %s\n           %s\n' "$1" "$3"; fi
}

status() {
  local dir there
  echo "Sources of $out:"
  for dir in $chummer; do
    there=no; [ -d "$dir" ] && there=yes
    line "$dir" "$there" "needed; \`make chummer-data\` fetches it"
  done
  there=no; has_json vendor/sr6-book && there=yes
  line "vendor/sr6-book" "$there" "without it, SR6 has only a few entries; read from your PDFs or copied"
  for dir in sr4 sr5 sr6; do
    there=no; has_json "vendor/$dir-book/corrections" && there=yes
    line "vendor/$dir-book/corrections" "$there" "optional, made by hand; \`make copy-book-data\` copies it from another machine"
  done
  if [ -f "$out" ]; then echo "Made: $(ls -l "$out")"; else echo "$out isn't made yet"; fi
}

read_sr6_book() {
  if has_json vendor/sr6-book; then
    echo "vendor/sr6-book is there already"
    return
  fi
  if [ ! -f "$books/$core" ] || [ ! -f "$books/$companion" ]; then
    echo "warning: no SR6 book data, and not both PDFs in $books/. SR6 will have only a few entries." >&2
    return
  fi
  if ! command -v pdftohtml >/dev/null 2>&1 || ! command -v python3 >/dev/null 2>&1; then
    echo "Error: reading the SR6 PDFs needs python3 and poppler (Debian: poppler-utils, macOS: brew install poppler)" >&2
    exit 1
  fi
  # It also fails when it wrote the files but couldn't read some values.
  if ! "$MAKE" --no-print-directory extract-sr6-book; then
    if ! has_json vendor/sr6-book; then
      echo "Error: the SR6 books weren't read, see above" >&2
      exit 1
    fi
    echo "warning: some SR6 values weren't read, see UNREAD above. Carrying on without them." >&2
  fi
}

write_db() {
  local dir
  for dir in $chummer; do
    if [ ! -d "$dir" ]; then
      echo "Error: $dir is missing. Run \`make game-data\`, or \`make chummer-data\` to fetch it." >&2
      exit 1
    fi
  done
  mkdir -p target
  rm -f "$new" "$new"-*
  trap 'rm -f "$new" "$new"-*' EXIT
  "$MAKE" --no-print-directory migrate GAME_DATA="$new"
  mv -f "$new" "$out"
  echo "Wrote $out. If the app is open, load the game data again there."
}

copy() { # the other checkout, as host:path or a folder
  local from=${1%/} name
  if [ -z "$from" ]; then
    echo "Usage: make copy-book-data FROM=host:Projects/personafix" >&2
    exit 1
  fi
  command -v rsync >/dev/null 2>&1 || { echo "Error: rsync is missing" >&2; exit 1; }
  mkdir -p vendor
  local found=no code
  for name in sr4-book sr5-book sr6-book; do
    code=0
    # --update keeps a file that is newer here.
    rsync -a --update "$from/vendor/$name" vendor/ || code=$?
    case $code in
      0) echo "Copied vendor/$name"; found=yes ;;
      23) echo "warning: vendor/$name wasn't copied, or not all of it, see above" >&2 ;;
      *) exit "$code" ;;
    esac
  done
  [ "$found" = yes ] || { echo "Error: nothing was copied from $from" >&2; exit 1; }
}

case ${1:-} in
  build)
    "$MAKE" --no-print-directory chummer-data
    read_sr6_book
    write_db
    status
    ;;
  rebuild) write_db ;;
  status) status ;;
  copy) copy "${2:-}" ;;
  *) echo "Usage: bash tools/game_data.sh build|rebuild|status|copy <from>" >&2; exit 1 ;;
esac
