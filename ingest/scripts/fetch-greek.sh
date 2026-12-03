#!/usr/bin/env sh
# Fetch the pinned Ancient Greek sources into ingest/data/greek (git-ignored; never committed).
set -eu
DATA="$(dirname "$0")/../data/greek"
mkdir -p "$DATA"
GLAUX_COMMIT=b077d8f6ff429a5c7245954bc16bb7d1d7948823
[ -d "$DATA/glaux" ] || git clone --filter=blob:none --no-checkout https://github.com/alekkeersmaekers/glaux "$DATA/glaux"
git -C "$DATA/glaux" checkout -q "$GLAUX_COMMIT" -- xml/0032-006.xml metadata.txt
DODSON_COMMIT=74f70358d4acfaf2f980bf2feb58ab7115cbbcbc
[ -d "$DATA/dodson" ] || git clone https://github.com/biblicalhumanities/Dodson-Greek-Lexicon "$DATA/dodson"
git -C "$DATA/dodson" checkout -q "$DODSON_COMMIT"
echo "TREEBANK: $DATA/glaux/xml/0032-006.xml"
echo "DODSON: $DATA/dodson/dodson.xml"
