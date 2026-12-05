#!/usr/bin/env sh
# Fetch the pinned Chinese sources into ingest/data/chinese (git-ignored; never committed)
# and annotate the Heart Sūtra: CBETA TEI P5 -> CoNLL-U with UD-Kanbun tags and pinyin.
# Then build with:
#   cargo run --release -p sangiti-ingest -- chinese \
#     --curriculum ingest/curricula/lzh-kieschnick-heart.toml \
#     --conllu ingest/data/chinese/t251.conllu --terms ingest/languages/lzh-terms.toml \
#     --text-id t251 --cbeta-id T08n0251 --source-version "$CBETA_COMMIT" \
#     --out ingest/items/chinese/heart-sutra
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
DATA="$HERE/../data/chinese"
mkdir -p "$DATA"
CBETA_COMMIT=7a838f655fbcc8232caccf9c155857e658452779
curl -fsSL -o "$DATA/T08n0251.xml" \
  "https://raw.githubusercontent.com/cbeta-org/xml-p5/$CBETA_COMMIT/T/T08/T08n0251.xml"
# Build-time annotation tools (Python): UD-Kanbun 3.4.9 (MIT) and pypinyin 0.55.0 (MIT).
[ -x "$DATA/venv/bin/python" ] || python3 -m venv "$DATA/venv"
"$DATA/venv/bin/pip" install -q "udkanbun==3.4.9" "pypinyin==0.55.0"
"$DATA/venv/bin/python" -I "$HERE/lzh-annotate.py" "$DATA/T08n0251.xml" > "$DATA/t251.conllu"
echo "CoNLL-U: $DATA/t251.conllu (CBETA xml-p5 @ $CBETA_COMMIT)"
