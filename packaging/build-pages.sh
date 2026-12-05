#!/usr/bin/env bash
set -euo pipefail

out_dir="_site"
repo="abuhamza/omniline"
pages_url="https://abuhamza.github.io/omniline"
releases_dir=""
latest_tag=""
verify_pub=""

usage() {
  cat >&2 <<'EOF'
usage: build-pages.sh [--output DIR] [--repo OWNER/NAME] [--pages-url URL]
                      [--releases-dir DIR --latest-tag vX.Y.Z] [--verify-pub FILE]
EOF
  exit 1
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --output)
      [[ $# -ge 2 ]] || usage
      out_dir="$2"
      shift 2
      ;;
    --repo)
      [[ $# -ge 2 ]] || usage
      repo="$2"
      shift 2
      ;;
    --pages-url)
      [[ $# -ge 2 ]] || usage
      pages_url="${2%/}"
      shift 2
      ;;
    --releases-dir)
      [[ $# -ge 2 ]] || usage
      releases_dir="$2"
      shift 2
      ;;
    --latest-tag)
      [[ $# -ge 2 ]] || usage
      latest_tag="$2"
      shift 2
      ;;
    --verify-pub)
      [[ $# -ge 2 ]] || usage
      verify_pub="$2"
      shift 2
      ;;
    *)
      usage
      ;;
  esac
done

if [[ -z "${PACKAGE_SIGNING_KEY:-}" ]]; then
  echo "build-pages.sh: PACKAGE_SIGNING_KEY environment variable is required" >&2
  exit 1
fi

tmp_root="$(mktemp -d)"
trap 'rm -rf "$tmp_root"' EXIT

gpg_home="$tmp_root/gnupg"
mkdir -m 700 "$gpg_home"
export GNUPGHOME="$gpg_home"

printf '%s\n' "$PACKAGE_SIGNING_KEY" | gpg --batch --import
key_fpr="$(
  gpg --batch --with-colons --list-secret-keys \
    | awk -F: '$1 == "sec" { in_sec = 1; next } in_sec && $1 == "fpr" { print $10; exit }'
)"
if [[ ! "$key_fpr" =~ ^[0-9A-F]{40}$ ]]; then
  echo "build-pages.sh: failed to extract 40-char GPG key fingerprint" >&2
  exit 1
fi

if [[ -n "$verify_pub" ]]; then
  expected_fpr="$(
    gpg --batch --with-colons --import-options show-only --import < "$verify_pub" \
      | awk -F: '$1 == "pub" { in_pub = 1; next } in_pub && $1 == "fpr" { print $10; exit }'
  )"
  if [[ "$key_fpr" != "$expected_fpr" ]]; then
    echo "build-pages.sh: secret key fingerprint ($key_fpr) does not match $verify_pub ($expected_fpr)" >&2
    exit 1
  fi
fi

declare -a tags=()
if [[ -z "$releases_dir" ]]; then
  releases_dir="$tmp_root/releases"
  mkdir -p "$releases_dir"
  mapfile -t tags < <(
    gh release list -R "$repo" --exclude-drafts --exclude-pre-releases --limit 3 \
      --json tagName --jq '.[].tagName'
  )
  if [[ "${#tags[@]}" -eq 0 ]]; then
    echo "build-pages.sh: no published stable releases found for $repo" >&2
    exit 1
  fi
  latest_tag="${tags[0]}"
  for tag in "${tags[@]}"; do
    mkdir -p "$releases_dir/$tag"
    gh release download "$tag" -R "$repo" -D "$releases_dir/$tag" \
      -p 'SHA256SUMS.txt' -p '*.deb' -p '*.rpm'
  done
else
  if [[ -z "$latest_tag" ]]; then
    echo "build-pages.sh: --latest-tag is required when --releases-dir is set" >&2
    exit 1
  fi
  for dir in "$releases_dir"/*; do
    [[ -d "$dir" ]] || continue
    tags+=("$(basename "$dir")")
  done
  if [[ "${#tags[@]}" -eq 0 ]]; then
    echo "build-pages.sh: no release directories found in $releases_dir" >&2
    exit 1
  fi
fi

if [[ ! "$latest_tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "build-pages.sh: expected stable tag vX.Y.Z, got '$latest_tag'" >&2
  exit 1
fi

shopt -s nullglob
for tag in "${tags[@]}"; do
  tag_dir="$releases_dir/$tag"
  if [[ ! -f "$tag_dir/SHA256SUMS.txt" ]]; then
    echo "build-pages.sh: missing SHA256SUMS.txt in $tag_dir" >&2
    exit 1
  fi
  (
    cd "$tag_dir"
    checksums=$(grep -E '^[0-9a-fA-F]{64}  [^/]+\.(deb|rpm)$' SHA256SUMS.txt) || {
      echo "build-pages.sh: no package checksums found for $tag" >&2
      exit 1
    }
    for package in *.deb *.rpm; do
      if ! awk -v file="$package" '$2 == file { count++ } END { exit(count != 1) }' <<< "$checksums"; then
        echo "build-pages.sh: expected exactly one checksum for $tag/$package" >&2
        exit 1
      fi
    done
    sha256sum --strict -c - <<< "$checksums"
  )
done

latest_version="${latest_tag#v}"
win_zip="omniline-${latest_tag}-x86_64-pc-windows-msvc.zip"
win_sha="$(
  awk -v file="$win_zip" '$2 == file { print $1; exit }' "$releases_dir/$latest_tag/SHA256SUMS.txt"
)"
if [[ ! "$win_sha" =~ ^[0-9a-f]{64}$ ]]; then
  echo "build-pages.sh: missing SHA-256 checksum for $win_zip in $latest_tag/SHA256SUMS.txt" >&2
  exit 1
fi

rm -rf "$out_dir"
mkdir -p "$out_dir/images" "$out_dir/fonts"
touch "$out_dir/.nojekyll"

install -m 0755 packaging/install.sh "$out_dir/install.sh"
install -m 0644 packaging/install.ps1 "$out_dir/install.ps1"
cp docs/images/demo.mp4 docs/images/demo-poster.webp "$out_dir/images/"
cp docs/images/session-{claude,codex,agy,cursor}{.mp4,-poster.webp} "$out_dir/images/"
cp packaging/fonts/*.woff2 "$out_dir/fonts/"

sed \
  -e "s|{{VERSION}}|${latest_version}|g" \
  -e "s|{{PAGES_URL}}|${pages_url}|g" \
  -e "s|{{REPO}}|${repo}|g" \
  packaging/index.html > "$out_dir/index.html"

gpg --batch --armor --export "$key_fpr" > "$out_dir/gpg.key"
gpg --batch --export "$key_fpr" > "$out_dir/omniline.gpg"

# Build signed multi-arch APT repository
mkdir -p \
  "$out_dir/apt/pool/main/o/omniline" \
  "$out_dir/apt/dists/stable/main/binary-amd64" \
  "$out_dir/apt/dists/stable/main/binary-arm64"

deb_files=("$releases_dir"/*/*.deb)
if [[ "${#deb_files[@]}" -eq 0 ]]; then
  echo "build-pages.sh: no .deb packages found" >&2
  exit 1
fi
cp "${deb_files[@]}" "$out_dir/apt/pool/main/o/omniline/"

(
  cd "$out_dir/apt"
  dpkg-scanpackages --multiversion --arch amd64 pool > dists/stable/main/binary-amd64/Packages
  gzip -9nc dists/stable/main/binary-amd64/Packages > dists/stable/main/binary-amd64/Packages.gz
  dpkg-scanpackages --multiversion --arch arm64 pool > dists/stable/main/binary-arm64/Packages
  gzip -9nc dists/stable/main/binary-arm64/Packages > dists/stable/main/binary-arm64/Packages.gz
)

apt-ftparchive \
  -o APT::FTPArchive::Release::Origin="Omniline" \
  -o APT::FTPArchive::Release::Label="Omniline" \
  -o APT::FTPArchive::Release::Suite="stable" \
  -o APT::FTPArchive::Release::Codename="stable" \
  -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
  -o APT::FTPArchive::Release::Components="main" \
  -o APT::FTPArchive::Release::Description="Omniline APT Repository" \
  release "$out_dir/apt/dists/stable" > "$out_dir/apt/dists/stable/Release"

gpg --batch --yes --default-key "$key_fpr" --digest-algo SHA256 --clearsign \
  -o "$out_dir/apt/dists/stable/InRelease" "$out_dir/apt/dists/stable/Release"
gpg --batch --yes --default-key "$key_fpr" --digest-algo SHA256 --armor --detach-sign \
  -o "$out_dir/apt/dists/stable/Release.gpg" "$out_dir/apt/dists/stable/Release"

# Build signed multi-arch RPM repository
mkdir -p \
  "$out_dir/rpm/x86_64/Packages" \
  "$out_dir/rpm/aarch64/Packages"

rpm_x64=("$releases_dir"/*/*.x86_64.rpm)
rpm_arm=("$releases_dir"/*/*.aarch64.rpm)
if [[ "${#rpm_x64[@]}" -eq 0 || "${#rpm_arm[@]}" -eq 0 ]]; then
  echo "build-pages.sh: missing x86_64 or aarch64 .rpm packages" >&2
  exit 1
fi
cp "${rpm_x64[@]}" "$out_dir/rpm/x86_64/Packages/"
cp "${rpm_arm[@]}" "$out_dir/rpm/aarch64/Packages/"

rpmsign \
  --define "_gpg_name $key_fpr" \
  --define "_gpg_path $gpg_home" \
  --define "_gpg_digest_algo sha256" \
  --define "_gpg_sign_cmd_extra_args --batch" \
  --addsign "$out_dir"/rpm/x86_64/Packages/*.rpm "$out_dir"/rpm/aarch64/Packages/*.rpm

createrepo_c "$out_dir/rpm/x86_64"
createrepo_c "$out_dir/rpm/aarch64"

gpg --batch --yes --default-key "$key_fpr" --digest-algo SHA256 --armor --detach-sign \
  -o "$out_dir/rpm/x86_64/repodata/repomd.xml.asc" "$out_dir/rpm/x86_64/repodata/repomd.xml"
gpg --batch --yes --default-key "$key_fpr" --digest-algo SHA256 --armor --detach-sign \
  -o "$out_dir/rpm/aarch64/repodata/repomd.xml.asc" "$out_dir/rpm/aarch64/repodata/repomd.xml"

cat > "$out_dir/omniline.repo" <<EOF
[omniline]
name=Omniline
baseurl=${pages_url}/rpm/\$basearch
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=${pages_url}/gpg.key
EOF

# Build latest release metadata for `omniline update`
cat > "$out_dir/latest.json" <<EOF
{
  "version": "${latest_version}",
  "tag": "${latest_tag}",
  "release_url": "https://github.com/${repo}/releases/tag/${latest_tag}"
}
EOF

# Build Scoop manifest for latest release
cat > "$out_dir/omniline.json" <<EOF
{
  "version": "${latest_version}",
  "description": "Unified Rust statusline for Claude Code, Antigravity (agy), Gemini CLI, and Codex CLI",
  "homepage": "https://github.com/${repo}",
  "license": "MIT",
  "architecture": {
    "64bit": {
      "url": "https://github.com/${repo}/releases/download/${latest_tag}/${win_zip}",
      "hash": "${win_sha}"
    }
  },
  "bin": "omniline.exe",
  "post_install": "if (Test-Path -LiteralPath (Join-Path \$dir 'completions/register-completions.ps1')) { & (Join-Path \$dir 'completions/register-completions.ps1') (Join-Path \$dir 'completions/omniline.ps1') }",
  "checkver": "github",
  "autoupdate": {
    "architecture": {
      "64bit": {
        "url": "https://github.com/${repo}/releases/download/v\$version/omniline-v\$version-x86_64-pc-windows-msvc.zip"
      }
    }
  }
}
EOF

# Self-verify signatures, RPM packages, Scoop JSON, and rootless APT client resolution
abs_out="$(realpath "$out_dir")"

gpgv --keyring "$abs_out/omniline.gpg" "$abs_out/apt/dists/stable/InRelease"
gpgv --keyring "$abs_out/omniline.gpg" "$abs_out/apt/dists/stable/Release.gpg" "$abs_out/apt/dists/stable/Release"
gpgv --keyring "$abs_out/omniline.gpg" "$abs_out/rpm/x86_64/repodata/repomd.xml.asc" "$abs_out/rpm/x86_64/repodata/repomd.xml"
gpgv --keyring "$abs_out/omniline.gpg" "$abs_out/rpm/aarch64/repodata/repomd.xml.asc" "$abs_out/rpm/aarch64/repodata/repomd.xml"

rpm_db="$tmp_root/rpmdb"
mkdir -p "$rpm_db"
rpm --dbpath "$rpm_db" --import "$abs_out/gpg.key"
rpm --dbpath "$rpm_db" --checksig "$abs_out"/rpm/x86_64/Packages/*.rpm "$abs_out"/rpm/aarch64/Packages/*.rpm

apt_client="$tmp_root/apt-client"
mkdir -p "$apt_client/lists/partial" "$apt_client/cache/archives/partial"
touch "$apt_client/status"
printf 'deb [arch=amd64 signed-by=%s] file://%s/apt stable main\n' \
  "$abs_out/omniline.gpg" "$abs_out" > "$apt_client/sources.list"

apt-get \
  -o "Dir::Etc::sourcelist=$apt_client/sources.list" \
  -o "Dir::Etc::sourceparts=-" \
  -o "Dir::State::lists=$apt_client/lists" \
  -o "Dir::State::status=$apt_client/status" \
  -o "Dir::Cache=$apt_client/cache" \
  -o "APT::Get::List-Cleanup=0" \
  -o "APT::Sandbox::User=root" \
  update

apt-cache \
  -o "Dir::Etc::sourcelist=$apt_client/sources.list" \
  -o "Dir::Etc::sourceparts=-" \
  -o "Dir::State::lists=$apt_client/lists" \
  -o "Dir::State::status=$apt_client/status" \
  -o "Dir::Cache=$apt_client/cache" \
  show omniline | grep -Fx "Version: ${latest_version}"

python3 -c '
import json, sys
scoop = json.load(open(sys.argv[1]))
assert scoop["version"] == sys.argv[3]
assert scoop["architecture"]["64bit"]["hash"] == sys.argv[4]
assert scoop["bin"] == "omniline.exe"

latest = json.load(open(sys.argv[2]))
assert latest["version"] == sys.argv[3]
assert latest["tag"] == sys.argv[5]
assert latest["release_url"].endswith("/releases/tag/" + sys.argv[5])
' "$abs_out/omniline.json" "$abs_out/latest.json" "$latest_version" "$win_sha" "$latest_tag"

echo "Built and verified GitHub Pages site for ${latest_tag} in ${out_dir}"
