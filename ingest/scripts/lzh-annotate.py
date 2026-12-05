#!/usr/bin/env python3
"""Turn a CBETA TEI P5 text into CoNLL-U for the Rust engine (`sangiti-ingest chinese`).

Build-time only. Steps: take the sūtra body (`cb:div type="jing"` onward; prefaces and
apparatus notes dropped, the base-text reading of each variant kept), split it into
clauses at ，。；：！？ (the edition's punctuation; a list joined by 、 stays one clause), segment and tag each with UD-Kanbun (Yasuoka, MIT; model trained on
UD Classical Chinese Kyoto), and add a Mandarin reading per word with pypinyin (MIT) as
`Reading=` in MISC. Word merges, parts of speech and readings that the tools get wrong
for Buddhist Chinese are corrected later, in Rust, from the language's terms file.

Usage: lzh-annotate.py <T....xml> > out.conllu
"""
import re
import sys

import udkanbun
from pypinyin import Style, pinyin

xml = open(sys.argv[1], encoding="utf-8").read()
start = xml.find('<cb:div type="jing">')
end = xml.rfind("</cb:div>", 0, xml.find("</body>"))  # drop the closing title
if start < 0 or end < 0:
    sys.exit("no <cb:div type=\"jing\"> body found")
body = xml[start:end]
body = re.sub(r"<note\b.*?</note>", "", body, flags=re.S)
body = re.sub(r"<rdg\b.*?</rdg>", "", body, flags=re.S)  # keep the base text (<lem>)
body = re.sub(r"<[^>]+>", "", body)
body = re.sub(r"\s+", "", body).replace("　", "")

sentences = [s for s in re.split(r"(?<=[，。；：！？])", body) if re.search(r"[㐀-鿿]", s)]
lzh = udkanbun.load()
out = sys.stdout
for n, sent in enumerate(sentences, 1):
    display = sent.strip("「」『』")
    plain = re.sub(r"[^㐀-鿿\U00020000-\U0002ffff]", "", sent)
    out.write(f"## chapter: 1\n# sent_counter = {n}\n# text = {display}\n")
    k = 0
    for line in str(lzh(plain)).splitlines():
        if not line or line.startswith("#"):
            continue
        c = line.split("\t")
        if c[3] == "PUNCT":
            continue
        k += 1
        reading = " ".join(p[0] for p in pinyin(c[1], style=Style.TONE, heteronym=False))
        misc = [m for m in c[9].split("|") if m and m != "_" and not m.startswith("SpaceAfter")]
        misc.append("Reading=" + reading.replace(" ", ""))
        c[0] = str(k)
        c[6] = "_"
        c[7] = "_"
        c[9] = "|".join(misc)
        out.write("\t".join(c) + "\n")
    out.write("\n")
