#!/usr/bin/env bash
# Fetches the parts of Chummer that the game data and the tests are made from, at known states.
# Usage: bash tools/chummer_data.sh [folder] [6e]. Leaves alone what is there already.
# With "6e" it fetches only the SR6 fork, which `make check-sr6-book` compares the books with.
set -euo pipefail
to=${1:-vendor}
what=${2:-}

fetch() { # name, address, commit, folders...
  local at=$to/$1 url=$2 commit=$3
  shift 3
  if [ -e "$at" ]; then
    echo "$at is there already"
    return
  fi
  git init -q "$at"
  git -C "$at" remote add origin "$url"
  git -C "$at" sparse-checkout set --no-cone "$@"
  git -C "$at" fetch -q --depth 1 --filter=blob:none origin "$commit"
  git -C "$at" checkout -q FETCH_HEAD
}

if [ "$what" = 6e ]; then
  fetch chummer6e https://github.com/Codemuncher/chummer6e.git \
    64477a0fc94075536c4a177b85004fac4abd3432 /Chummer/data/ /Chummer/lang/
  exit
fi
fetch chummer5a https://github.com/chummer5a/chummer5a.git \
  3799b8a19bd700b96a42f13b3a917f669249b0ab /Chummer/data/ /Chummer/lang/ /Chummer.Tests/TestFiles/
fetch ChummerGenSR4 https://github.com/Agorath/ChummerGenSR4 \
  587a3916b84d7a300889803ad8768a01f67aa5f3 /bin/data/ /bin/lang/ /bin/saves/
