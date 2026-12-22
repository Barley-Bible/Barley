#!/usr/bin/env bash
# Build Barley for Linux (x86_64) as a tarball with an installer:
#
#   tools/release-linux.sh [--out DIR] [--test-trust ROOT.pub]
#
#   --out DIR         where the tarball and its SHA-256 go (default: dist/)
#   --test-trust F    a TEST build: new installations also trust this root key
#                     (a sheaf-root line, e.g. the throwaway test root's
#                     root.pub); the tarball is named …-test.tar.gz
#
# Needs the fontconfig development files to build (see CLAUDE.md). The
# tarball holds the binary (fonts are inside it), a desktop entry and icon, the
# licences, and install.sh, which installs for the current user only
# (~/.local/bin, ~/.local/share/applications).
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

mkdir -p "$out"
tar -C "$tmp" -czf "$out/$name.tar.gz" "$name"
rm -r -- "$tmp"
(cd "$out" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "wrote $out/$name.tar.gz ($(du -h "$out/$name.tar.gz" | cut -f1)); SHA-256 in $out/$name.tar.gz.sha256"
