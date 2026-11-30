#!/bin/sh
set -eu

REPO="${OMNILINE_REPO:-abuhamza/omniline}"
INSTALL_DIR="${OMNILINE_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${1:-latest}"

uname_s="$(uname -s)"
uname_m="$(uname -m)"

case "$uname_s" in
  Linux)
    case "$uname_m" in
      x86_64|amd64) target="x86_64-unknown-linux-musl" ;;
      aarch64|arm64)
        if ls /lib/ld-musl-*.so.1 >/dev/null 2>&1 || (command -v ldd >/dev/null 2>&1 && ldd --version 2>&1 | grep -qi musl); then
          echo "omniline: prebuilt ARM64 Linux binaries target glibc; on musl/Alpine ARM64 install from source via 'cargo install --git https://github.com/${REPO}'" >&2
          exit 1
        fi
        target="aarch64-unknown-linux-gnu"
        ;;
      *) echo "omniline: unsupported Linux architecture: $uname_m" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    case "$uname_m" in
      x86_64) target="x86_64-apple-darwin" ;;
      arm64|aarch64) target="aarch64-apple-darwin" ;;
      *) echo "omniline: unsupported macOS architecture: $uname_m" >&2; exit 1 ;;
    esac
    ;;
  *)
    echo "omniline: unsupported OS '$uname_s' (use cargo install or Windows zip release)" >&2
    exit 1
    ;;
esac

if [ "$VERSION" = "latest" ]; then
  tag="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1)"
  if [ -z "$tag" ]; then
    echo "omniline: failed to resolve latest release tag" >&2
    exit 1
  fi
else
  case "$VERSION" in
    v*) tag="$VERSION" ;;
    *) tag="v$VERSION" ;;
  esac
fi

archive="omniline-${tag}-${target}.tar.gz"
base_url="https://github.com/${REPO}/releases/download/${tag}"
tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT

echo "Downloading ${archive}..."
curl -fsSL "${base_url}/${archive}" -o "${tmpdir}/${archive}"
curl -fsSL "${base_url}/SHA256SUMS.txt" -o "${tmpdir}/SHA256SUMS.txt"

expected="$(awk -v file="$archive" '$2 == file {print $1}' "${tmpdir}/SHA256SUMS.txt")"
if [ -z "$expected" ]; then
  echo "omniline: checksum entry for ${archive} missing" >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "${tmpdir}/${archive}" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  actual="$(shasum -a 256 "${tmpdir}/${archive}" | awk '{print $1}')"
else
  echo "omniline: sha256sum or shasum is required to verify download" >&2
  exit 1
fi

if [ "$expected" != "$actual" ]; then
  echo "omniline: SHA-256 mismatch (expected $expected, got $actual)" >&2
  exit 1
fi

tar -xzf "${tmpdir}/${archive}" -C "$tmpdir"
mkdir -p "$INSTALL_DIR"
install -m 755 "${tmpdir}/omniline" "${INSTALL_DIR}/omniline"

echo "Installed omniline ${tag} to ${INSTALL_DIR}/omniline"
case ":$PATH:" in
  *":$INSTALL_DIR:"*)
    echo "Run 'omniline init && omniline install' to get started."
    ;;
  *)
    echo "Add ${INSTALL_DIR} to your PATH (e.g. export PATH=\"${INSTALL_DIR}:\$PATH\") or run:"
    echo "  \"${INSTALL_DIR}/omniline\" init && \"${INSTALL_DIR}/omniline\" install"
    ;;
esac
