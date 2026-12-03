#!/usr/bin/env sh
# Fetch the pinned Sanskrit sources into ingest/data/sanskrit (git-ignored; never committed).
set -eu
DATA="$(dirname "$0")/../data/sanskrit"
mkdir -p "$DATA"
DCS_COMMIT=8aeed5a1343d0e48b64eb32af8c00e8c6eb29359
[ -d "$DATA/dcs" ] || git clone --filter=blob:none --no-checkout https://github.com/OliverHellwig/sanskrit "$DATA/dcs"
F=dcs/data/conllu/files
git -C "$DATA/dcs" -c core.quotepath=off ls-tree -r --name-only "$DCS_COMMIT" \
  "$F/Mahābhārata/" "$F/Yogasūtra/" "$F/Yogasūtrabhāṣya/" "$F/Haṭhayogapradīpikā/" \
  | grep -E '(BhaGī [0-9]+-[0-9]+|Yogasūtra|Yogasūtrabhāṣya|Haṭhayogapradīpikā)[^/]*\.conllu$' \
  | tr '\n' '\0' | xargs -0 git -C "$DATA/dcs" checkout -q "$DCS_COMMIT" --
CSL_COMMIT=cf53a4240ac83c8f7dfd275533ebd0a0639e6b57
[ -d "$DATA/csl-orig" ] || git clone --filter=blob:none --no-checkout https://github.com/sanskrit-lexicon/csl-orig "$DATA/csl-orig"
git -C "$DATA/csl-orig" checkout -q "$CSL_COMMIT" -- v02/md
echo "DCS: $DATA/dcs/$F"
echo "MD: $DATA/csl-orig/v02/md/md.txt"
