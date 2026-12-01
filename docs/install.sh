#!/usr/bin/env bash
set -euo pipefail

VERSION="v0.2.0"
URL="https://github.com/kgoutham745/nl-terminal/releases/download/${VERSION}/nlterm-${VERSION}-linux-x86_64"
EXPECTED_SHA256="3a5194e14d430988ec37f034e5bf0e6bc5428b8f54e63b7aa9e068334d422a56"

ARCH="$(uname -m)"
if [ "$ARCH" != "x86_64" ] && [ "$ARCH" != "amd64" ]; then
  echo "Prebuilt binary targets x86_64 (detected: $ARCH). You can install from source via:"
  echo "  cargo install --git https://github.com/kgoutham745/nl-terminal.git"
  exit 1
fi

INSTALL_DIR="${NLTERM_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$INSTALL_DIR"

TMP_BIN="$(mktemp)"
trap 'rm -f "$TMP_BIN"' EXIT

echo "Downloading NL-Terminal (${VERSION}) for Linux..."
if command -v curl >/dev/null 2>&1; then
  curl -fSL "$URL" -o "$TMP_BIN"
elif command -v wget >/dev/null 2>&1; then
  wget -qO "$TMP_BIN" "$URL"
else
  echo "Error: curl or wget is required." >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL_SHA256="$(sha256sum "$TMP_BIN" | awk '{print $1}')"
  if [ "$ACTUAL_SHA256" != "$EXPECTED_SHA256" ]; then
    echo "SHA256 mismatch! Expected $EXPECTED_SHA256, got $ACTUAL_SHA256" >&2
    exit 1
  fi
fi

chmod +x "$TMP_BIN"
mv "$TMP_BIN" "$INSTALL_DIR/nlterm"

echo "Installed nlterm to $INSTALL_DIR/nlterm"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "Add $INSTALL_DIR to your PATH: export PATH=\"$INSTALL_DIR:\$PATH\"" ;;
esac
echo "Run 'nlterm --setup' to configure your AI provider, model, and API key."
