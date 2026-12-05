#!/usr/bin/env bash
# File new problem reports (db table public.reports) as GitHub issues, then mark each
# report as filed. Run by .github/workflows/reports.yml on a schedule.
#
# Routing:
#   kind=content (an exercise, lesson note, word or reading is wrong) -> sangiti
#   app=bahussuta, other kinds                                         -> bahussuta
#   app=studio, other kinds                                            -> sangiti-studio
# With only the workflow's own GITHUB_TOKEN (no REPORTS_GITHUB_TOKEN), every issue goes
# to this repository instead, labelled with the repository it belongs in.
#
# Environment:
#   SUPABASE_URL          https://<project>.supabase.co
#   SUPABASE_SECRET_KEY   server-side key (bypasses row-level security); an Actions secret
#   GH_TOKEN              token that can open issues (REPORTS_GITHUB_TOKEN or GITHUB_TOKEN)
#   GH_OWNER              organisation, e.g. dhammadana-commons
#   CROSS_REPO            1 if GH_TOKEN can open issues in all three repositories
#   FALLBACK_REPO         repository used when CROSS_REPO is not 1 (default: sangiti)
#   DRY_RUN=1             print the issues instead of opening them; nothing is marked
#   REPORTS_FILE          read reports from this JSON file instead of Supabase (testing)
#   LIMIT                 most reports per run (default 50)
set -euo pipefail

OWNER="${GH_OWNER:-dhammadana-commons}"
FALLBACK="${FALLBACK_REPO:-sangiti}"
LIMIT="${LIMIT:-50}"
STUDIO_URL="${STUDIO_URL:-https://dhammadana-commons.github.io/sangiti-studio/}"
DRY="${DRY_RUN:-0}"

# New-style keys (sb_secret_...) go in the apikey header only; a legacy service_role JWT
# (eyJ...) also needs to be the bearer token.
supabase() { # method path [body]
  local auth=()
  [[ "$SUPABASE_SECRET_KEY" == eyJ* ]] && auth=(-H "Authorization: Bearer $SUPABASE_SECRET_KEY")
  local out
  if ! out=$(curl -sS --fail-with-body -X "$1" "$SUPABASE_URL/rest/v1/$2" \
      -H "apikey: $SUPABASE_SECRET_KEY" "${auth[@]}" \
      -H "Content-Type: application/json" -H "Prefer: return=minimal" ${3:+--data "$3"}); then
    echo "Supabase $1 $2 failed: $out" >&2
    return 1
  fi
  printf '%s' "$out"
}

if [[ -n "${REPORTS_FILE:-}" ]]; then
  reports=$(cat "$REPORTS_FILE")
else
  reports=$(supabase GET "reports?filed_at=is.null&order=created_at.asc&limit=$LIMIT&select=*")
fi
count=$(jq 'length' <<<"$reports")
echo "$count new report(s)"
[[ "$count" == 0 ]] && exit 0

# Reporter text goes into the issue as a quote. "@name" would notify a GitHub user and
# "#12" would link an issue, so both are broken with a zero-width space; markdown is
# otherwise left alone (the repositories are private and only the team reads them).
filed=0
while IFS= read -r r; do
  id=$(jq -r '.id' <<<"$r")
  issue=$(jq -c --arg owner "$OWNER" --arg fallback "$FALLBACK" --arg cross "${CROSS_REPO:-0}" --arg studio "$STUDIO_URL" '
    def tame: gsub("@"; "@​") | gsub("#(?<n>[0-9])"; "#​\(.n)");
    def quote: tame | split("\n") | map("> " + .) | join("\n");
    def row(k; v): if (v // "") == "" then empty else "| \(k) | \(v | tostring | tame | gsub("\\|"; "\\|") | gsub("\n"; " ")) |" end;
    (if .kind == "content" then "sangiti" elif .app == "studio" then "sangiti-studio" else "bahussuta" end) as $home
    | (if $cross == "1" then $home else $fallback end) as $repo
    | (.message | gsub("\\s+"; " ") | ltrimstr(" ")) as $one
    | {
        repo: $repo,
        title: ("Report (\(.kind)): " + (if ($one | length) > 70 then $one[0:70] + "…" else $one end) | tame),
        labels: (["report", "from:\(.app)", "kind:\(.kind)"] + (if $repo != $home then ["for:\($home)"] else [] end)),
        body: ([
          "Sent from the \(.app) app\(if .app_version then " \(.app_version)" else "" end)\(if .platform then " on \(.platform)" else "" end), \(.created_at). Anonymous: only what the reporter typed is stored.",
          "",
          (.message | quote),
          "",
          "| Field | Value |", "| --- | --- |",
          row("Language"; .language_id), row("Text"; .text_id), row("Curriculum"; .curriculum_id),
          row("Lesson"; .lesson), row("Exercise"; .item_id), row("Screen"; .screen),
          row("Their answer"; .answer),
          (if .curriculum_id and .lesson != null then row("Review in studio"; "\($studio)#/c/\(.curriculum_id | @uri)/\(.lesson)") else empty end),
          (.context // {} | to_entries[] | row(.key; .value)),
          "",
          "Report `\(.id)`"
        ] | join("\n"))
      }' <<<"$r")
  repo=$(jq -r '.repo' <<<"$issue")
  if [[ "$DRY" == 1 ]]; then
    echo "---- $OWNER/$repo"; jq -r '"# " + .title, "labels: " + (.labels | join(", ")), "", .body' <<<"$issue"
    continue
  fi
  url=$(curl -sS --fail-with-body -X POST "https://api.github.com/repos/$OWNER/$repo/issues" \
    -H "Authorization: Bearer $GH_TOKEN" -H "Accept: application/vnd.github+json" \
    --data "$(jq -c '{title, body, labels}' <<<"$issue")" | jq -r '.html_url')
  supabase PATCH "reports?id=eq.$id" "$(jq -nc --arg u "$url" '{filed_at: (now | todate), issue_url: $u}')"
  echo "report $id -> $url"
  filed=$((filed + 1))
done < <(jq -c '.[]' <<<"$reports")
echo "filed $filed"
