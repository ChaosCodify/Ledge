#!/usr/bin/env bash
# Build Ledge on Linux or macOS.
#
#   bash scripts/build.sh            # the app for this computer
#   bash scripts/build.sh --web      # also the browser zip (Ledge-Web-<version>.zip)
#   bash scripts/build.sh --test     # run the Rust tests first
#   bash scripts/build.sh --check    # only report the tools and libraries
#
# Linux: an AppImage, a .deb, and a tarball-free copy in src-tauri/target/release.
# macOS: a .app and a .dmg, for the processor of this Mac (arm64 or x64).
#
# The AppImage is one file that runs on most 64-bit Linux systems. Give it the
# execute bit (chmod +x) and start it. It needs FUSE; without FUSE, run it with
# --appimage-extract-and-run.

set -euo pipefail
cd "$(dirname "$0")/.."

WANT_WEB=0
WANT_TEST=0
CHECK_ONLY=0
for arg in "$@"; do
  case "$arg" in
    --web) WANT_WEB=1 ;;
    --test) WANT_TEST=1 ;;
    --check) CHECK_ONLY=1 ;;
    -h|--help) sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown option: $arg. Try --help."; exit 2 ;;
  esac
done

say() { printf '%s\n' "$*"; }
have() { command -v "$1" >/dev/null 2>&1; }
MISSING=0

say ""
say "Ledge build"
say "-----------"

OS="$(uname -s)"
case "$OS" in
  Linux) say "System: Linux" ;;
  Darwin) say "System: macOS" ;;
  *)
    say "System: $OS"
    say "This script is for Linux and macOS."
    say "On Windows, use: npm run tauri build"
    exit 1
    ;;
esac

# ---- Tools ---------------------------------------------------------------
for tool in node npm cargo rustc; do
  if have "$tool"; then
    say "  ok   $tool $("$tool" --version 2>/dev/null | head -1 | cut -c1-40)"
  else
    say "  MISSING $tool"
    MISSING=1
  fi
done

if [ "$MISSING" = "1" ]; then
  say ""
  say "Install the missing tools first:"
  say "  Rust:  https://rustup.rs"
  say "  Node:  https://nodejs.org (22 or newer)"
  exit 1
fi

# ---- Libraries the window needs -----------------------------------------
if [ "$OS" = "Linux" ]; then
  check_pkg() {
    if have pkg-config && pkg-config --exists "$1" 2>/dev/null; then
      say "  ok   $1"
    else
      say "  MISSING $1"
      MISSING=1
    fi
  }
  check_pkg gtk+-3.0
  check_pkg webkit2gtk-4.1
  for tool in patchelf file; do
    if have "$tool"; then say "  ok   $tool"; else say "  MISSING $tool"; MISSING=1; fi
  done

  if [ "$MISSING" = "1" ]; then
    say ""
    say "Install the Linux packages (Debian or Ubuntu):"
    say "  sudo apt-get update"
    say "  sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev \\"
    say "    libayatana-appindicator3-dev librsvg2-dev patchelf file"
    say ""
    say "Fedora: sudo dnf install webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel patchelf"
    exit 1
  fi
fi

if [ "$OS" = "Darwin" ] && ! xcode-select -p >/dev/null 2>&1; then
  say "  MISSING the Xcode command line tools"
  say "  Run: xcode-select --install"
  exit 1
fi

if [ "$CHECK_ONLY" = "1" ]; then
  say ""
  say "Everything this script needs is here."
  exit 0
fi

# ---- Build ---------------------------------------------------------------
say ""
say "Installing JavaScript packages"
npm ci

say ""
say "Building the page"
npm run build

if [ "$WANT_TEST" = "1" ]; then
  say ""
  say "Running the Rust tests"
  ( cd src-tauri && cargo test --quiet )
fi

say ""
if [ "$OS" = "Linux" ]; then
  say "Building the app, the AppImage and the .deb"
  npm run tauri build -- --bundles appimage,deb
else
  say "Building the app and the .dmg"
  npm run tauri build -- --bundles app,dmg
fi

if [ "$WANT_WEB" = "1" ]; then
  say ""
  say "Building the browser zip"
  if ! rustup target list --installed | grep -q '^wasm32-unknown-unknown$'; then
    say "Adding the WebAssembly target"
    rustup target add wasm32-unknown-unknown
  fi
  npm run pack:web
fi

# ---- What came out -------------------------------------------------------
say ""
say "Done. These files are ready:"
BUNDLE="src-tauri/target/release/bundle"
if [ "$OS" = "Linux" ]; then
  ls -lh "$BUNDLE"/appimage/*.AppImage 2>/dev/null || true
  ls -lh "$BUNDLE"/deb/*.deb 2>/dev/null || true
else
  ls -lh "$BUNDLE"/macos/*.app 2>/dev/null || true
  ls -lh "$BUNDLE"/dmg/*.dmg 2>/dev/null || true
fi
ls -lh src-tauri/target/release/ledge 2>/dev/null || true
if [ "$WANT_WEB" = "1" ]; then
  ls -lh release/*.zip 2>/dev/null || true
fi
say ""
say "The AppImage is the file to hand to a Linux user."
say "Run it: chmod +x Ledge_*.AppImage && ./Ledge_*.AppImage"
