<p align="center"><img src="brand/logo/dhammadana-logo.svg" width="180" alt="Dhammadāna logo: the Dhamma wheel over an open book in an open hand"></p>

# Saṅgīti

[![License: CC BY-NC-SA 4.0](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey.svg)](https://creativecommons.org/licenses/by-nc-sa/4.0/)

> **About AI.** The code in this repository was written largely with an AI coding assistant (Claude), directed and reviewed by a human maintainer. Some course text (lesson explanations, sentence templates, some glosses) was drafted with it too, and stays a proposal until a scholar reviews it. The exercises themselves are computed by deterministic rules from dictionaries (for Pāli, the Digital Pāḷi Dictionary) and the texts, SuttaCentral's texts are never sent to a language model, and no AI runs in the apps. Full details, and how to raise a concern: [AI-USE.md](AI-USE.md).

*Saṅgīti* (Pāli: "reciting together") is the name of the councils where the Buddha's disciples recited the teaching together and checked it, so that it was handed down intact. This repo does the same job for courses: it holds the course database, runs the ingestion engine that builds candidate lessons from the Buddhist texts, and gives scholars a small web UI to review, correct and extend them. Every change is made by a signed-in reviewer and attributed to them.

It is part of **Dhammadāna**, the gift of the Dhamma: all content is free. Pāli comes first (the Majjhima Nikāya, then the other Nikāyas one by one). The engine stays multilingual so Buddhist texts in Sanskrit, Classical Chinese and Tibetan can follow. Non-Buddhist courses built earlier are archived: [docs/archive.md](docs/archive.md).

[Bahussuta](https://github.com/dhammadana-commons/bahussuta), the learner app, only downloads the approved, published lesson packs.

## Parts

| Path | What it does | Status |
| --- | --- | --- |
| `ingest/` | Ingestion engine: sources → candidate items → verifier → database | Pāli: 32 lessons plus a reading phase. Sanskrit: Bodhicaryāvatāra demo, 11 lessons plus 3 reading stages |
| `db/` | Database schema, access policies, migrations; academic sign-in and roles | Live on Supabase |
| `studio/` | Older copy of the scholar web UI | Superseded by [sangiti-studio](https://github.com/dhammadana-commons/sangiti-studio) |

Publishing approved items as versioned lesson packs for Bahussuta comes after the studio.

## Design rules

- **Database, not Git.** Reads are open for approved items; writes only from credentialed reviewers, enforced by the database.
- **Every write is attributed and versioned.** Items keep stable IDs; corrections create new versions.
- **Rules generate, the verifier checks, scholars decide.** The ingestion engine and the apps never call an AI model. Text drafted with an AI coding assistant is a proposal until a scholar approves it ([AI-USE.md](AI-USE.md)).
- **Open record.** Reviews are exported regularly to a public Git repo and published as versioned Zenodo snapshots with DOIs, the citable record.
- Collect the minimum personal data (UK GDPR).

Logo, colours and icons for every Dhammadāna product: [docs/brand.md](docs/brand.md).

How a course is meant to teach someone to read a text, and how we will know it works: [docs/pedagogy.md](docs/pedagogy.md).

## Licence

Copyright © 2026 Dhammadāna Commons contributors. Code and content are licensed under [Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International](LICENSE) (CC BY-NC-SA 4.0), unless `REUSE.toml` declares otherwise for a path. That means anyone may use, share and adapt this work for non-commercial purposes, with attribution, under the same licence. CC BY-NC-SA is not an OSI open-source licence; that is deliberate.

**Dhammadāna.** These tools and courses are a gift of the Dhamma, and the Dhamma is not for sale. Please do not clone them into a paid product: the licence forbids it, and so does the spirit in which they are given.

**Attribution.** Credit "Dhammadāna Commons contributors" with a link to this repository, plus the upstream sources listed in [SOURCES.md](SOURCES.md) where you reuse course content.

Contributions are welcome under the same licence, with a DCO sign-off: see [CONTRIBUTING.md](CONTRIBUTING.md).

| Path | Licence |
| --- | --- |
| Everything, including code (default) | CC BY-NC-SA 4.0 |
| `ingest/items/pali/` | CC BY-NC-SA 4.0, also required by DPD |
| `ingest/items/sanskrit/`, `ingest/items/chinese/` | CC BY-NC-SA 4.0, also required by the Cologne dictionaries and CBETA |
| `ingest/items/tibetan/` | CC BY 4.0 (declared before this decision; the Classical Tibetan Corpus is CC BY 4.0) |
| Archived Latin and Greek items (git history only, see [docs/archive.md](docs/archive.md)) | CC BY-SA 4.0, required by Perseus and GLAUx |

Declared per path in `REUSE.toml`. Upstream sources and their conditions are in `SOURCES.md`.

## Stack

Rust, one Cargo workspace. Code hosted on GitHub.
