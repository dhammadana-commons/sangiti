# Sources and licences

Every generated item records which sources it came from, so credits and licence rules apply item by item.

| Source | Used for | Licence | Conditions and notes |
| --- | --- | --- | --- |
| [SuttaCentral bilara-data](https://github.com/suttacentral/bilara-data) (Mahāsaṅgīti Pāli, Sujato translations) | Target texts, frequencies, aligned English | CC0 | SuttaCentral asks that its work not be used for AI projects. Used for counting only; kept out of AI generation unless they agree. Whether counting counts as "AI use" is an open question to them. |
| [Digital Pāḷi Dictionary](https://github.com/digitalpalidictionary/dpd-db) | Lemmas, paradigms, sandhi, grammar | CC BY-NC-SA 4.0 (docs site says CC BY-NC 4.0) | All Pāli content inherits NC and SA. Credit DPD and Bhikkhu Bodhirasa. |
| de Silva, *Pali Primer* (VRI) | Lesson order only | All rights reserved | Sequence credited; no text, vocabulary or exercises copied. |
| VRI Chaṭṭha Saṅgāyana (tipitaka.org XML) | Not used | Unclear | Avoid unless the licence is clarified. |
| [Perseus canonical-latinLit](https://github.com/PerseusDL/canonical-latinLit) (Caesar, *De Bello Gallico*, phi0448.phi001) | Latin target text, frequencies | CC BY-SA 4.0 | Fetched by `ingest/scripts/fetch-latin.sh`; never committed. Latin items inherit SA. |
| [Whitaker's Words](https://github.com/mk270/whitakers-words) (pinned commit e958a5b) | Latin stems, inflections, glosses | Free use and redistribution (William Whitaker's notice) | Credit William Whitaker. Lexicon is fetched, not committed. |
| [GLAUx](https://github.com/alekkeersmaekers/glaux) (Xenophon, *Anabasis*, text 0032-006; Perseus text) | Greek target text, lemmas, morphology, noun senses | CC BY-SA 4.0 | Automatic annotation (not hand-checked). Fetched by `ingest/scripts/fetch-greek.sh`; never committed. Greek items inherit SA. |
| [Dodson Greek Lexicon](https://github.com/biblicalhumanities/Dodson-Greek-Lexicon) | Greek English glosses | CC0 1.0 | Credited though not required. |
| Pāli Practice (QotoQot / DhammaBytes) | Not used; prior art only | CC BY-NC-SA (to confirm) | Don't reuse its code. |

Fetched data goes in `data/` (git-ignored).
