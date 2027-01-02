#!/usr/bin/env bash
set -euo pipefail

REPO="nhridoy/Kothon"
VERSION="${KOTHON_VERSION:-0.1.2}"
TAG="v${VERSION}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Darwin) PLATFORM="macos" ;;
  Linux) PLATFORM="linux" ;;
  *)
    echo "Unsupported operating system: $OS" >&2
    exit 1
    ;;
esac

case "$ARCH" in
  x86_64|amd64) MAC_ARCH="x86_64"; LINUX_ARCH="x86_64"; DEB_ARCH="amd64" ;;
  arm64|aarch64) MAC_ARCH="arm64"; LINUX_ARCH="aarch64"; DEB_ARCH="arm64" ;;
  *)
    echo "Unsupported CPU architecture: $ARCH" >&2
    exit 1
    ;;
esac

confirm_update() {
  local installed="$1"
  if [ -z "$installed" ]; then
    return 0
  fi
  if [ "$installed" = "$VERSION" ]; then
    echo "Kothon $VERSION is already installed."
    exit 0
  fi
  echo "Kothon $installed is installed. Update to $VERSION?"
  read -r -p "Continue? [y/N] " answer
  case "$answer" in
    y|Y|yes|YES) return 0 ;;
    *) echo "Update skipped."; exit 0 ;;
  esac
}

download() {
  local url="$1"
  local out="$2"
  curl -fL --progress-bar -o "$out" "$url"
}

if [ "$PLATFORM" = "macos" ]; then
  APP="/Applications/Kothon.app"
  installed=""
  if [ -d "$APP" ]; then
    installed="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist" 2>/dev/null || true)"
  fi
  confirm_update "$installed"

  asset="Kothon-${VERSION}-macos-${MAC_ARCH}.dmg"
  url="https://github.com/${REPO}/releases/download/${TAG}/${asset}"
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  echo "Downloading $asset..."
  download "$url" "$tmp/$asset"

  mountpoint="$tmp/Kothon"
  mkdir -p "$mountpoint"
  hdiutil attach "$tmp/$asset" -nobrowse -mountpoint "$mountpoint" >/dev/null
  if [ ! -d "$mountpoint/Kothon.app" ]; then
    hdiutil detach "$mountpoint" >/dev/null 2>&1 || true
    echo "Kothon.app was not found in the disk image." >&2
    exit 1
  fi

  if [ -d "$APP" ]; then
    if [ -w /Applications ]; then
      rm -rf "$APP"
    else
      sudo rm -rf "$APP"
    fi
  fi

  if [ -w /Applications ]; then
    cp -R "$mountpoint/Kothon.app" /Applications/
  else
    sudo cp -R "$mountpoint/Kothon.app" /Applications/
  fi

  hdiutil detach "$mountpoint" >/dev/null 2>&1 || true
  echo "Kothon $VERSION installed in /Applications."
  exit 0
fi

# Linux
if command -v dpkg >/dev/null 2>&1; then
  installed=""
  if dpkg-query -W -f='${Status}' kothon 2>/dev/null | grep -q "install ok installed"; then
    installed="$(dpkg-query -W -f='${Version}' kothon 2>/dev/null || true)"
  fi
  confirm_update "$installed"

  asset="kothon_${VERSION}_${DEB_ARCH}.deb"
  url="https://github.com/${REPO}/releases/download/${TAG}/${asset}"
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  echo "Downloading $asset..."
  download "$url" "$tmp/$asset"
  sudo dpkg -i "$tmp/$asset"
  echo "Kothon $VERSION installed."
  exit 0
fi

# Non-Debian Linux: use the portable tarball.
installed=""
if [ -d /opt/Kothon ]; then
  installed="$(/opt/Kothon/Kothon --version 2>/dev/null || true)"
fi
confirm_update "$installed"

asset="Kothon-${VERSION}-linux-${LINUX_ARCH}.tar.gz"
url="https://github.com/${REPO}/releases/download/${TAG}/${asset}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
echo "Downloading $asset..."
download "$url" "$tmp/$asset"

sudo mkdir -p /opt/Kothon
sudo rm -rf /opt/Kothon/*
sudo tar -xzf "$tmp/$asset" -C /opt/Kothon --strip-components=1
sudo ln -sf /opt/Kothon/Kothon /usr/local/bin/Kothon
echo "Kothon $VERSION installed in /opt/Kothon."
