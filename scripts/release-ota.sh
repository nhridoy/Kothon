#!/usr/bin/env bash
# Build and sign an OTA .nshpkg and the Ed25519-signed update manifest (latest.json + latest.json.sig).
# Usage:
#   scripts/release-ota.sh
# Environment:
#   NSH_RELEASE_SECRET_KEY_PATH  default keys/release.secret
#   NSH_RELEASE_CERT_PATH        default keys/release.cert
#   NSH_UPDATE_SECRET_KEY_PATH   default keys/update.secret
#   NOTES_FILE                   default CHANGES.md (release notes)
#   DIST_DIR                     default dist
#   OTA_BASE_URL                 default derived from nsh.json updater.url without /latest.json
#   PREVIOUS_PACKAGES            optional colon-separated earlier .nshpkg files for delta patches
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

RELEASE_KEY="${NSH_RELEASE_SECRET_KEY_PATH:-keys/release.secret}"
RELEASE_CERT="${NSH_RELEASE_CERT_PATH:-keys/release.cert}"
UPDATE_KEY="${NSH_UPDATE_SECRET_KEY_PATH:-keys/update.secret}"
NOTES_FILE="${NOTES_FILE:-CHANGES.md}"
DIST_DIR="${DIST_DIR:-dist}"

for f in "$RELEASE_KEY" "$RELEASE_CERT" "$UPDATE_KEY" "$NOTES_FILE"; do
  if [[ ! -f "$f" ]]; then
    echo "error: required file not found: $f" >&2
    echo "       see README.md#keygen for key generation and CHANGES.md for release notes" >&2
    exit 2
  fi
done

if ! command -v nsh >/dev/null 2>&1 || ! command -v node >/dev/null 2>&1; then
  echo "error: nsh and node must be installed" >&2
  exit 2
fi

# Refuse to sign a release with placeholder trust anchors: the app would reject it.
node -e '
  const c = JSON.parse(require("fs").readFileSync("nsh.json", "utf8"));
  const bad = (v) => !v || v === "REPLACE_WITH_PRODUCTION_KEY";
  const roots = c.updater && c.updater.packages && c.updater.packages.roots;
  if (bad(c.updater && c.updater.publicKey) || !Array.isArray(roots) || roots.length === 0 || roots.some(bad)) {
    console.error("error: configure real Ed25519 public keys in nsh.json updater.publicKey and updater.packages.roots first (see README.md#ota-and-update-keys)");
    process.exit(1);
  }
' || exit 2

APP_ID="$(node -p "JSON.parse(require('fs').readFileSync('nsh.json','utf8')).id")"
BUILD="$(node -p "JSON.parse(require('fs').readFileSync('nsh.json','utf8')).build")"
BASE_URL="${OTA_BASE_URL:-$(node -p "const c=JSON.parse(require('fs').readFileSync('nsh.json','utf8')); (c.updater&&c.updater.url||'').replace(/\\/latest\\.json$/,'')")}"
if [[ -z "$BASE_URL" || "$BASE_URL" != https://* ]]; then
  echo "error: OTA_BASE_URL must be an https:// URL (or set updater.url in nsh.json)" >&2
  exit 2
fi

mkdir -p "$DIST_DIR"
PKG="$DIST_DIR/${APP_ID}-${BUILD}.nshpkg"

echo "Publishing signed package for ${APP_ID} build ${BUILD}…"
nsh publish --key "$RELEASE_KEY" --cert "$RELEASE_CERT" -o "$PKG"

MANIFEST_ARGS=(
  --package "$PKG"
  --notes "$NOTES_FILE"
  --key "$UPDATE_KEY"
  --base-url "$BASE_URL"
  -o "$DIST_DIR"
)

if [[ -n "${PREVIOUS_PACKAGES:-}" ]]; then
  IFS=':' read -r -a previous <<< "$PREVIOUS_PACKAGES"
  for prev in "${previous[@]}"; do
    if [[ ! -f "$prev" ]]; then
      echo "error: previous package not found: $prev" >&2
      exit 2
    fi
    MANIFEST_ARGS+=(--previous-package "$prev")
  done
fi

echo "Writing signed manifest…"
nsh update-manifest "${MANIFEST_ARGS[@]}"

echo "Artifacts in $DIST_DIR:"
ls -1 "$DIST_DIR"
echo
echo "Upload ${PKG}, $DIST_DIR/latest.json, $DIST_DIR/latest.json.sig, and any .nshpatch files"
echo "with the package files uploaded before the manifest. Base URL: $BASE_URL"
