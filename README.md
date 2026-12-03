# Colophon

Colophon is the scholar app for Stylus. Reviewers accept, reject or correct generated exercises and add course material. Every contribution carries the reviewer's name, and the full record can be exported.

## Status

Private, pre-build. Nothing to build yet: for the current milestone (Pāli lessons 1–3), review happens in a spreadsheet. This repo starts when the pipeline in [stylus](https://github.com/stylus-commons/stylus) produces items worth reviewing.

## Open decision: backend

| Option | Reviewer login | Cost | Ops effort | Notes |
| --- | --- | --- | --- | --- |
| Git-backed, static review UI | GitHub account, or a small serverless proxy | Free | Low | Bilara (SuttaCentral) works this way; provenance comes free with Git |
| Managed backend (Supabase, or Cloudflare Workers + D1) | Email or magic link | Free tier to a few £/month | Low | Best fit for non-technical scholars |
| Self-hosted VPS + Postgres | Anything | Cheap | High | Only once a grant pays for it |

## Fixed rules

- Whatever the backend, reviews are exported regularly to a public Git repo and published as versioned Zenodo snapshots with DOIs. The open record is canonical; the live backend is a convenience.
- Items keep stable IDs. A correction creates a new version; history is never overwritten.
- Each item records its sources, so licences and credits apply item by item (Pāli items are CC BY-NC-SA 4.0 via DPD).
- Scholar contributions are licensed CC BY or CC BY-SA, without NC, except where an upstream source forces NC.
- Collect the minimum personal data (UK GDPR).

## Licence

Code licence undecided (AGPL-3.0 or MIT, same decision as Stylus). Set before the repo goes public.
