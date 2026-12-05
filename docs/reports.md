# Problem reports

Learners (Bahussuta) and scholars (the studio) can press **Report a problem**. The report goes to Saṅgīti's `reports` table and, a few hours later, becomes a GitHub issue in the repository that can fix it.

```
app ──insert (publishable key)──▶ public.reports ──read (secret key)──▶ Action ──▶ GitHub issue
```

- **No account and no personal data.** A report holds what the person typed, plus what they were looking at: app and version, platform (android/desktop/web), language, text, curriculum, lesson, exercise id, their answer, and the exercise prompt and expected answer. No IP address, device id or user id is stored.
- **Write-only.** `anon` and `authenticated` can insert and nothing else; there is no select policy, so reports can't be read back through the public API (migration `db/migrations/0007_reports.sql`).
- **Caps.** Message 2,000 characters, answer 500, context 4 KB. A trigger refuses inserts past 30 a minute or 500 a day across everyone (no addresses are kept, so the limit is global).
- **Offline.** Bahussuta queues a report on the device and sends it when it's next online. The id is a UUID made on the device, so a report sent twice is stored once (the second send gets 409, which the app treats as delivered).

## Routing

| Report | Issue in |
| --- | --- |
| Content: an exercise, lesson note, word or reading is wrong | `sangiti` |
| Bahussuta misbehaves, or anything else from Bahussuta | `bahussuta` |
| The studio misbehaves, or anything else from the studio | `sangiti-studio` |

Labels: `report`, `from:<app>`, `kind:<kind>`. Content issues link to the lesson in the studio, where a scholar can correct the exercise. Reporter text is quoted, with `@` and `#n` defused so it can't notify anyone or link issues.

## Setup (once)

1. Apply `db/migrations/0007_reports.sql` in the Supabase SQL editor.
2. In Supabase, **Project Settings > API Keys**, create a secret key named `reports-filer`. In GitHub, **sangiti > Settings > Secrets and variables > Actions**, add it as `SUPABASE_SECRET_KEY`.
3. Optional, so issues land in all three repositories: create a fine-grained personal access token with resource owner `dhammadana-commons`, repositories `bahussuta`, `sangiti`, `sangiti-studio`, permission **Issues: read and write**, and add it as the secret `REPORTS_GITHUB_TOKEN`. Without it, every issue opens in `sangiti` with a `for:<repo>` label.

The workflow `.github/workflows/reports.yml` runs every 6 hours and can be run by hand (Actions > File problem reports > Run workflow). Test the formatting locally with:

```sh
REPORTS_FILE=scripts/sample-reports.json DRY_RUN=1 CROSS_REPO=1 scripts/file-reports.sh
```

## Later

Content reports could also go straight into the studio's review queue (a `reports` panel on the lesson page, readable by scholars). Not built: the issue already links to the lesson, and a select policy for scholars is a one-line change when wanted.
