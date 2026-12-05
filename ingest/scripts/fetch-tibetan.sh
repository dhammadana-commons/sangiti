#!/usr/bin/env sh
# Fetch the pinned Classical Tibetan sources into ingest/data/tibetan (git-ignored; never committed).
#
# Classical Tibetan Corpus (Garrett, Hill, Rode, Solmsdorf, Wangyal; SOAS "Tibetan in Digital
# Communication" and "Lexicography in Motion"), CC BY 4.0: the Sutra of the Wise and the
# Foolish (mdzangs blun), segmented, lemmatised and part-of-speech tagged by hand, in CoNLL-U.
set -eu
DATA="$(dirname "$0")/../data/tibetan"
mkdir -p "$DATA"
CTC_COMMIT=ef1be0ab6cd226e6f5dff6371a2d1903b21c147b
[ -d "$DATA/ctc" ] || git clone --filter=blob:none --no-checkout https://github.com/tibetan-nlp/classical-tibetan-corpus "$DATA/ctc"
git -C "$DATA/ctc" checkout -q "$CTC_COMMIT" -- conllu/mdzangs_blun.conllu README.md
echo "CoNLL-U: $DATA/ctc/conllu/mdzangs_blun.conllu"
