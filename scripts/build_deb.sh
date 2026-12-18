#!/usr/bin/env bash
# Build a Debian package for ChillNote using only dpkg-deb + fakeroot.
# Usage: ./scripts/build_deb.sh
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
VERSION="0.1.0"
ARCH="$(dpkg --print-architecture)"
OUT="$ROOT/target/debian"
PKG="chillnote_${VERSION}_${ARCH}"
BUILD="$(mktemp -d)"
trap 'rm -rf "$BUILD"' EXIT

echo "Building release binary..."
cargo build --release

PKGDIR="$BUILD/$PKG"
mkdir -p \
  "$PKGDIR/DEBIAN" \
  "$PKGDIR/usr/bin" \
  "$PKGDIR/usr/share/applications" \
  "$PKGDIR/usr/share/icons/hicolor/256x256/apps" \
  "$PKGDIR/usr/share/doc/chillnote" \
  "$PKGDIR/usr/share/man/man1"

install -m 0755 "$ROOT/target/release/chillnote" "$PKGDIR/usr/bin/chillnote"
strip --strip-unneeded "$PKGDIR/usr/bin/chillnote"
install -m 0644 "$ROOT/assets/icon.png" \
  "$PKGDIR/usr/share/icons/hicolor/256x256/apps/chillnote.png"
install -m 0644 "$ROOT/CHANGELOG.md" "$PKGDIR/usr/share/doc/chillnote/CHANGELOG.md"
install -m 0644 "$ROOT/SECURITY.md" "$PKGDIR/usr/share/doc/chillnote/SECURITY.md"

cat > "$PKGDIR/usr/share/applications/chillnote.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=ChillNote
Comment=Catatan lokal dengan editor rich-text dan jurnal harian
Exec=chillnote
Icon=chillnote
Terminal=false
Categories=Office;TextEditor;
StartupWMClass=chillnote
EOF

cat > "$PKGDIR/usr/share/doc/chillnote/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: chillnote
Source: local build

Files: *
Copyright: 2026 ChillNote contributors
License: MIT
 Permission is hereby granted, free of charge, to any person obtaining a copy
 of this software and associated documentation files (the "Software"), to deal
 in the Software without restriction, including without limitation the rights
 to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 copies of the Software, and to permit persons to whom the Software is
 furnished to do so, subject to the following conditions:
 .
 The above copyright notice and this permission notice shall be included in
 all copies or substantial portions of the Software.
 .
 THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
 THE SOFTWARE.
EOF

cat > "$PKGDIR/usr/share/doc/chillnote/changelog" <<'EOF'
chillnote (0.1.0) unstable; urgency=low

  * Initial release with notes, daily notes, rich-text editor, inline images,
    search, tags, tasks and JSON/Markdown export/import.

 -- ChillNote <chillnote@example.com>  Thu, 17 Dec 2026 00:00:00 +0000
EOF
gzip -9n "$PKGDIR/usr/share/doc/chillnote/changelog"

cat > "$PKGDIR/usr/share/man/man1/chillnote.1" <<'EOF'
.TH CHILLNOTE 1 "2026-12-17" "chillnote 0.1.0" "User Commands"
.SH NAME
chillnote \- local-first note-taking app with a rich text editor
.SH SYNOPSIS
.B chillnote
.SH DESCRIPTION
ChillNote is an offline desktop note app built with Rust and egui. It stores
notes in a local SQLite database and supports a live-preview Markdown editor,
interactive checklists, inline resizable images, daily notes, full-text
search, tags, wiki-links, and JSON/Markdown export and import.
.SH FILES
.TP
.I ~/.local/share/chillnote/chillnote.db
Default SQLite database location.
.SH ENVIRONMENT
.TP
.B CHILLNOTE_DB
Override the database path.
EOF
gzip -9n "$PKGDIR/usr/share/man/man1/chillnote.1"

INSTALLED_KB=$(du -sk "$PKGDIR/usr" | cut -f1)
cat > "$PKGDIR/DEBIAN/control" <<EOF
Package: chillnote
Version: $VERSION
Section: editors
Priority: optional
Architecture: $ARCH
Installed-Size: $INSTALLED_KB
Depends: libc6, libgcc-s1
Maintainer: ChillNote <chillnote@example.com>
Description: Local-first note app with rich text editor and daily journal
 ChillNote is an offline desktop note-taking app built with Rust and egui.
 It features a live-preview Markdown editor with interactive checklists,
 inline resizable images, daily notes with a calendar, full-text search,
 tags, wiki-links, and JSON/Markdown export and import.
EOF

cat > "$PKGDIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q /usr/share/icons/hicolor 2>/dev/null || true
fi
EOF

# Normalize permissions: dpkg expects 0755 dirs, 0644 data, 0755 executables.
find "$PKGDIR" -type d -exec chmod 0755 {} +
find "$PKGDIR" -type f -exec chmod 0644 {} +
chmod 0755 "$PKGDIR/usr/bin/chillnote" "$PKGDIR/DEBIAN/postinst"

mkdir -p "$OUT"
fakeroot dpkg-deb --build "$PKGDIR" "$OUT/$PKG.deb"

echo ""
echo "Package ready: $OUT/$PKG.deb"
dpkg-deb --info "$OUT/$PKG.deb" | head -20
dpkg-deb --contents "$OUT/$PKG.deb"
