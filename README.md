# Colophon

Colophon is the shared course database for Stylus, plus the academic sign-in that controls who can change it. Scholars accept, reject or correct lesson items, and every change is attributed to a verified reviewer.

## Status

Private, pre-build. For Pāli lessons 1–3, review happens in a spreadsheet. Colophon's first content will be loaded from [ingest](https://github.com/stylus-commons/ingest).

## Design (decided 2026-12-03)

- **A database, not Git.** Items live in a hosted database. Anyone can read approved items; only signed-in reviewers can write, and only through policies the database enforces (Postgres row-level security or equivalent).
- **Auth is the core job.** Reviewers sign in with an email or institutional login; roles (reviewer, editor, admin) decide what they can change.
- **Every write is recorded.** Each change stores who made it, when, and the previous version. Items keep stable IDs; corrections create new versions.
- **Source ingestion is separate.** Ingest builds and verifies candidate items; Colophon only stores, reviews and publishes them.
- **Publishing:** approved items are exported as versioned lesson packs for Stylus.

Candidate host: Supabase (Postgres, auth and row-level security in one free tier). To confirm when the build starts.

## Open record

The live database is a convenience. Reviews are exported regularly to a public Git repo and published as versioned Zenodo snapshots with DOIs, which is the citable record. Scholar contributions are CC BY or CC BY-SA, except where an upstream source forces NC (Pāli via DPD).

## Stack and licence

Rust; code on GitHub. Code licence undecided (AGPL-3.0 or MIT), set before going public. Collect the minimum personal data (UK GDPR).
