#!/usr/bin/env bash
# Build desktop packages for KotoVox using the NSH CLI.
# Usage:
#   scripts/build-desktop.sh [host|macos|windows]
# Environment:
#   MACOS_SIGN_IDENTITY   Developer ID Application identity (required for macOS release builds)
#   WINDOWS_CERT_PATH     Optional .pfx path for a signed Windows MSIX (password in NSH_WINDOWS_CERT_PASSWORD)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

TARGET="${1:-host}"
if [[ "$TARGET" == "host" ]]; then
  case "$(uname -s)" in
    Darwin) TARGET="macos" ;;
    MINGW*|MSYS*|CYGWIN*) TARGET="windows" ;;
    *) echo "error: unsupported host $(uname -s); pass macos or windows" >&2; exit 2 ;;
  esac
fi

build_macos() {
  if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "error: macOS packages must be built on macOS" >&2
    exit 2
  fi
  local sign="${MACOS_SIGN_IDENTITY:-}"
  if [[ -z "$sign" || "$sign" == REPLACE_WITH_* ]]; then
    echo "error: set MACOS_SIGN_IDENTITY to a 'Developer ID Application: ...' identity." >&2
    echo "       macOS update archives are only produced for signed apps (see README.md)." >&2
    exit 2
  fi
  local arch="${MACOS_ARCH:-universal}"
  case "$arch" in
    arm64|x86_64|universal) ;;
    *) echo "error: MACOS_ARCH must be arm64, x86_64, or universal" >&2; exit 2 ;;
  esac
  nsh package --target macos --arch "$arch" --sign "$sign"
}

build_windows() {
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) ;;
    *)
      echo "error: Windows packaging requires a Windows host with Rust MSVC + NSH installed." >&2
      echo "       Run this script from Windows CI for x64 and arm64 runners." >&2
      exit 2
      ;;
  esac
  if [[ -n "${WINDOWS_CERT_PATH:-}" && "$WINDOWS_CERT_PATH" != REPLACE_WITH_* ]]; then
    nsh package --target windows --format msix --sign "$WINDOWS_CERT_PATH"
  else
    echo "warning: WINDOWS_CERT_PATH not set; producing an unsigned Windows package." >&2
    nsh package --target windows
  fi
}

case "$TARGET" in
  macos) build_macos ;;
  windows) build_windows ;;
  *) echo "usage: $0 [host|macos|windows]" >&2; exit 2 ;;
esac

echo "Done. Packages are under .nsh/out/."
