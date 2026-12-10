#!/usr/bin/env bash
set -euo pipefail

version=$(node -p "require('./packaging/npm/package.json').version")
registry=https://registry.npmjs.org

# npm can accept a publish before the new version is readable. Verify retries too.
for attempt in {1..20}; do
  if published=$(npm view "omniline@$version" version --registry="$registry" --fetch-retries=0 --fetch-timeout=15000) &&
    [[ "$published" == "$version" ]] &&
    latest=$(npm view omniline dist-tags.latest --registry="$registry" --fetch-retries=0 --fetch-timeout=15000) &&
    [[ "$latest" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] &&
    [[ "$(printf '%s\n' "$version" "$latest" | sort -V | tail -n 1)" == "$latest" ]]; then
    echo "Verified omniline@$version on $registry (latest: $latest)"
    exit 0
  fi
  if [[ "$attempt" -lt 20 ]]; then
    sleep 15
  fi
done

echo "omniline@$version is not visible or latest is stale on $registry after polling; check npm processing before retrying publication." >&2
exit 1
