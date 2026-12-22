#!/usr/bin/env bash
# Build Barley for Linux (x86_64) as a tarball with an installer:
#
#   tools/release-linux.sh [--out DIR] [--test-trust ROOT.pub]
#
#   --out DIR         where the files and their SHA-256 go (default: dist/)
#   --test-trust F    a TEST build: new installations also trust this root key
#                     (a sheaf-root line, e.g. the throwaway test root's
#                     root.pub); the files are named …-test
#
# Makes two files. The tarball holds the binary (fonts are inside it), a
# desktop entry and icon, the licences, and install.sh, which installs for the
# current user only (~/.local/bin, ~/.local/share/applications). The Debian
# package (.deb: Debian, Ubuntu, Pop!_OS, Mint, …) installs for everyone, and
# its program is built with BARLEY_PACKAGE=deb, so that it updates through the
# system's installer (update.rs). Needs the fontconfig development files to
# build (see CLAUDE.md), and dpkg-deb and dpkg-shlibdeps for the package.
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
out=$here/dist test_trust=
while [ $# -gt 0 ]; do
    case $1 in
        --out) out=$2; shift 2 ;;
        --test-trust) test_trust=$2; shift 2 ;;
        -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
done
suffix=
if [ -n "$test_trust" ]; then
    line=$(grep -m1 '^sheaf-root ' "$test_trust" || true)
    [ -n "$line" ] || { echo "--test-trust: no sheaf-root line in $test_trust" >&2; exit 2; }
    export BARLEY_TEST_TRUST=$line
    suffix=-test
else
    unset BARLEY_TEST_TRUST
fi
# only builds made here update themselves (apps/barley/src/update.rs)
export BARLEY_RELEASE_BUILD=1
unset BARLEY_PACKAGE

app=$here/apps/barley
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$app/Cargo.toml" | head -1)
# shown as 1.0, 1.1, … (update::version): Cargo's 1.1.0 is Barley 1.1
[[ $version =~ ^[0-9]+\.[0-9]+\.0$ ]] && version=${version%.0}
(cd "$app" && cargo build --release --bin barley)

name=Barley-$version-linux-x86_64$suffix
tmp=$(mktemp -d "${TMPDIR:-/tmp}/barley-linux.XXXXXX")
pkg=$tmp/$name
mkdir -p "$pkg/licenses"
cp "$app/target/release/barley" "$pkg/barley"
strip "$pkg/barley"
cp "$app"/assets/fonts/*.txt "$app"/assets/licenses/*.txt "$pkg/licenses/"
cp "$app/assets/logo/barley-256.png" "$pkg/barley.png"
[ -f "$here/LICENSE-MIT" ] && cp "$here"/LICENSE-* "$pkg/licenses/" || true
cat > "$pkg/barley.desktop" <<'DESK'
[Desktop Entry]
Type=Application
Name=Barley
GenericName=Bible study
Comment=Bible study, offline and open
Exec=barley
Icon=barley
StartupWMClass=barley
Terminal=false
Categories=Education;
DESK
cat > "$pkg/install.sh" <<'INST'
#!/usr/bin/env bash
# Install Barley for this user: ~/.local/bin/barley and a menu entry.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
install -m 755 barley "$HOME/.local/bin/barley"
mkdir -p "$HOME/.local/share/icons/hicolor/256x256/apps"
install -m 644 barley.png "$HOME/.local/share/icons/hicolor/256x256/apps/barley.png"
sed "s|^Exec=barley|Exec=$HOME/.local/bin/barley|" barley.desktop > "$HOME/.local/share/applications/barley.desktop"
echo "Installed $HOME/.local/bin/barley; Barley is in the applications menu."
echo "Your library and notes are kept in ~/.local/share/barley."
INST
chmod 755 "$pkg/install.sh"
if [ -n "$suffix" ]; then
    echo "TEST BUILD: new installations trust the throwaway test root key ($line). Not for release." > "$pkg/TEST-BUILD.txt"
fi
build=$(tr -d "[:space:]" < "$app/build-number")

mkdir -p "$out"
tar -C "$tmp" -czf "$out/$name.tar.gz" "$name"
(cd "$out" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "wrote $out/$name.tar.gz ($(du -h "$out/$name.tar.gz" | cut -f1)); SHA-256 in $out/$name.tar.gz.sha256"

# the Debian package: the program again, built to update through the system's
# installer; Version is VERSION-BUILD (update.rs deb::package_version)
(cd "$app" && BARLEY_PACKAGE=deb cargo build --release --bin barley)
deb=$tmp/deb
mkdir -p "$deb/DEBIAN" "$deb/usr/bin" "$deb/usr/share/applications" "$deb/usr/share/metainfo" \
    "$deb/usr/share/icons/hicolor/256x256/apps" "$deb/usr/share/icons/hicolor/512x512/apps" "$deb/usr/share/doc/barley/licenses"
install -m 755 "$app/target/release/barley" "$deb/usr/bin/barley"
strip "$deb/usr/bin/barley"
install -m 644 "$app/assets/logo/barley-256.png" "$deb/usr/share/icons/hicolor/256x256/apps/barley.png"
install -m 644 "$app/assets/logo/barley-512.png" "$deb/usr/share/icons/hicolor/512x512/apps/barley.png"
install -m 644 "$pkg/barley.desktop" "$deb/usr/share/applications/barley.desktop"
install -m 644 "$pkg"/licenses/* "$deb/usr/share/doc/barley/licenses/"
[ -n "$suffix" ] && install -m 644 "$pkg/TEST-BUILD.txt" "$deb/usr/share/doc/barley/"
cat > "$deb/usr/share/doc/barley/copyright" <<COPY
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Barley
Source: https://github.com/Barley-Bible/Barley

Files: *
Copyright: the Barley project
License: MIT or Apache-2.0
 The full texts, and the licences of the bundled fonts and libraries, are in
 /usr/share/doc/barley/licenses/.
COPY
sed "s/@VERSION@/$version/; s/@DATE@/$(date -u +%Y-%m-%d)/" "$app/linux/io.github.barley_bible.barley.metainfo.xml" > "$deb/usr/share/metainfo/io.github.barley_bible.barley.metainfo.xml"
chmod -R u=rwX,go=rX "$deb/usr"
desktop-file-validate "$deb/usr/share/applications/barley.desktop"
# the libraries the program needs, as Debian works them out
shl=$tmp/shlibs
mkdir -p "$shl/debian"
printf 'Source: barley\n\nPackage: barley\nArchitecture: any\n' > "$shl/debian/control"
depends=$(cd "$shl" && dpkg-shlibdeps -O -e "$deb/usr/bin/barley" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')
[ -n "$depends" ] || { echo "dpkg-shlibdeps found no dependencies" >&2; exit 1; }
cat > "$deb/DEBIAN/control" <<CTRL
Package: barley
Version: $version-$build
Architecture: amd64
Maintainer: Barley project <362892963+barleybible@users.noreply.github.com>
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Depends: $depends
Section: education
Priority: optional
Homepage: https://github.com/Barley-Bible/Barley
Description: Bible study, offline and open
 Barley is a free, open-source Bible study app. Read Bibles side by side,
 including Hebrew and Greek, study words with lexicons and grammar, and read
 commentaries, dictionaries and books, all offline. Notes, highlights,
 bookmarks and reading plans sync directly between your own devices.
 Resources come as signed Sheaf packs.
CTRL
debname=barley_$version-${build}_amd64$suffix.deb
dpkg-deb --root-owner-group -Zgzip --build "$deb" "$out/$debname" >/dev/null
rm -r -- "$tmp"
(cd "$out" && sha256sum "$debname" > "$debname.sha256")
echo "wrote $out/$debname ($(du -h "$out/$debname" | cut -f1)); SHA-256 in $out/$debname.sha256"
