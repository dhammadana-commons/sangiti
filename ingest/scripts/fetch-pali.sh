#!/usr/bin/env bash
# Fetch the Pāli sources into data/ (git-ignored). Sources are never committed;
# the commits below are the exact versions the committed results were built from.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p data && cd data

SC_COMMIT=f6d46478c00fe266557f4520d0ca6cf3af7a9f05    # suttacentral/bilara-data, branch published
DPD_COMMIT=2cbc27e7bdb44bb57a12d1474132a0e177d6153b   # digitalpalidictionary/dpd-db, branch main

if [ ! -d bilara-data ]; then
  git clone --filter=blob:none --no-checkout https://github.com/suttacentral/bilara-data
fi
git -C bilara-data sparse-checkout set root/pli/ms   # the whole canon: sutta, vinaya, abhidhamma
git -C bilara-data fetch --depth 1 origin "$SC_COMMIT" && git -C bilara-data checkout -q "$SC_COMMIT"

if [ ! -d dpd-db ]; then
  git clone --filter=blob:none --no-checkout https://github.com/digitalpalidictionary/dpd-db
  git -C dpd-db sparse-checkout set --no-cone /LICENSE '/db/backup_tsv/*.tsv' /db/inflections/templates/
fi
git -C dpd-db fetch --depth 1 origin "$DPD_COMMIT" && GIT_LFS_SKIP_SMUDGE=1 git -C dpd-db checkout -q "$DPD_COMMIT"
