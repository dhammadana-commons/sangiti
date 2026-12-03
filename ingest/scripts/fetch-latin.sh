#!/usr/bin/env sh
# Fetch the pinned Latin sources into ingest/data/latin (git-ignored; never committed).
set -eu
DATA="$(dirname "$0")/../data/latin"
mkdir -p "$DATA"
PERSEUS_REPO=https://github.com/PerseusDL/canonical-latinLit
[ -d "$DATA/canonical-latinLit" ] || git clone --filter=blob:none --sparse "$PERSEUS_REPO" "$DATA/canonical-latinLit"
git -C "$DATA/canonical-latinLit" sparse-checkout set data/phi0448/phi001
WORDS_COMMIT=e958a5bbc17327884dacfcfe8ec5df789a30eaa4
[ -d "$DATA/whitakers-words" ] || git clone https://github.com/mk270/whitakers-words "$DATA/whitakers-words"
git -C "$DATA/whitakers-words" checkout -q "$WORDS_COMMIT"
echo "TEI: $DATA/canonical-latinLit/data/phi0448/phi001/phi0448.phi001.perseus-lat2.xml"
echo "WORDS: $DATA/whitakers-words"
