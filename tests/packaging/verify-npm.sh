#!/usr/bin/env bash
set -euo pipefail

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin"
cat > "$tmp/bin/npm" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if [[ "$3" == dist-tags.latest ]]; then
  case "$NPM_TEST_MODE" in
    stale) echo '0.0.0' ;;
    newer) echo '999.0.0' ;;
    *) echo "$NPM_TEST_VERSION" ;;
  esac
  exit 0
fi
count=$(cat "$NPM_TEST_COUNT")
echo "$((count + 1))" > "$NPM_TEST_COUNT"
case "$NPM_TEST_MODE" in
  ready|stale|newer) echo "$NPM_TEST_VERSION" ;;
  delayed)
    if [[ "$count" -lt 2 ]]; then exit 1; fi
    echo "$NPM_TEST_VERSION"
    ;;
  wrong) echo '0.0.0' ;;
  unavailable) exit 1 ;;
esac
EOF
printf '#!/usr/bin/env bash\nexit 0\n' > "$tmp/bin/sleep"
chmod +x "$tmp/bin/"*
export PATH="$tmp/bin:$PATH"
export NPM_TEST_COUNT="$tmp/count"
NPM_TEST_VERSION=$(node -p "require('./packaging/npm/package.json').version")
export NPM_TEST_VERSION

for mode in ready delayed wrong unavailable stale newer; do
  export NPM_TEST_MODE="$mode"
  echo 0 > "$NPM_TEST_COUNT"
  if bash packaging/verify-npm.sh > "$tmp/output" 2>&1; then
    [[ "$mode" == ready || "$mode" == delayed || "$mode" == newer ]]
  else
    [[ "$mode" == wrong || "$mode" == unavailable || "$mode" == stale ]]
    grep -q 'not visible' "$tmp/output"
  fi
  case "$mode" in
    ready|newer) expected=1 ;;
    delayed) expected=3 ;;
    *) expected=20 ;;
  esac
  [[ "$(cat "$NPM_TEST_COUNT")" == "$expected" ]]
  echo "PASS: $mode"
done

# An older release checkout provides the package, and the workflow checkout provides the verifier.
retry_checkout="$tmp/retry"
mkdir -p "$retry_checkout/packaging/npm" "$retry_checkout/release-workflow/packaging"
printf '%s\n' '{"version":"0.0.1"}' > "$retry_checkout/packaging/npm/package.json"
cp packaging/verify-npm.sh "$retry_checkout/release-workflow/packaging/verify-npm.sh"
echo 0 > "$NPM_TEST_COUNT"
(
  cd "$retry_checkout"
  NPM_TEST_MODE=newer NPM_TEST_VERSION=0.0.1 bash release-workflow/packaging/verify-npm.sh
)
[[ "$(cat "$NPM_TEST_COUNT")" == 1 ]]
