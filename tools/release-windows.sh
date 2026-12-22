#!/usr/bin/env bash
# Build Barley for Windows (x86_64) and its setup program, on Linux:
#
#   tools/release-windows.sh [--out DIR] [--test-trust ROOT.pub]
#
#   --out DIR         where the setup and its SHA-256 go (default: dist/)
#   --test-trust F    a TEST build: new installations also trust this root
#                     key; the setup is named …-test-setup.exe
#
# Cross-compiles with llvm-mingw (free, Apache-2.0 WITH LLVM-exception;
# https://github.com/mstorsjo/llvm-mingw) for x86_64-pc-windows-gnullvm, and
# makes the setup with NSIS (zlib licence) from apps/barley/windows/barley.nsi.
# LLVM_MINGW and NSIS name their folders (defaults: ~/toolchains/llvm-mingw-*
# and ~/toolchains/nsis, where Ubuntu's nsis and nsis-common packages are
# unpacked). The study assistant's local engine is left out for now: on
# Windows it answers with a model on a server.
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
out=$here/dist test_trust=
while [ $# -gt 0 ]; do
    case $1 in
        --out) out=$2; shift 2 ;;
        --test-trust) test_trust=$2; shift 2 ;;
        -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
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

mingw=${LLVM_MINGW:-$(ls -d "$HOME"/toolchains/llvm-mingw-* 2>/dev/null | sort -V | tail -1)}
nsis=${NSIS:-$HOME/toolchains/nsis}
[ -x "$mingw/bin/x86_64-w64-mingw32-clang" ] || { echo "no llvm-mingw at '$mingw' (set LLVM_MINGW)" >&2; exit 2; }
[ -x "$nsis/usr/bin/makensis" ] || { echo "no makensis in $nsis/usr/bin (set NSIS)" >&2; exit 2; }
export PATH=$mingw/bin:$PATH
target=x86_64-pc-windows-gnullvm
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang CXX_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang++
export AR_x86_64_pc_windows_gnullvm=llvm-ar CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang

app=$here/apps/barley
build=$(tr -d "[:space:]" < "$app/build-number")
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$app/Cargo.toml" | head -1)
IFS=. read -r major minor patch <<< "$version"
# shown as 1.0, 1.1, … (update::version): Cargo's 1.1.0 is Barley 1.1
[[ $version =~ ^[0-9]+\.[0-9]+\.0$ ]] && version=${version%.0}
(cd "$app" && cargo build --release --target $target --no-default-features --features gpu,self-update --bin barley)

tmp=$(mktemp -d "${TMPDIR:-/tmp}/barley-windows.XXXXXX")
src=$tmp/src
mkdir -p "$src/licenses"
cp "$app/target/$target/release/barley.exe" "$src/barley.exe"
llvm-strip "$src/barley.exe"
cp "$app"/assets/fonts/*.txt "$app"/assets/licenses/*.txt "$src/licenses/"
[ -f "$here/LICENSE-MIT" ] && cp "$here"/LICENSE-* "$src/licenses/" || true
if [ -n "$suffix" ]; then
    echo "TEST BUILD: new installations trust the throwaway test root key ($line). Not for release." > "$src/licenses/TEST-BUILD.txt"
fi

name=Barley-$version-windows-x86_64$suffix-setup.exe
mkdir -p "$out"
(cd "$app/windows" && NSISDIR=$nsis/usr/share/nsis "$nsis/usr/bin/makensis" -V2 \
    -DVERSION="$version" -DVIVERSION="$major.$minor.$patch.$build" -DSRC="$src" -DOUTFILE="$out/$name" barley.nsi)
rm -r -- "$tmp"
(cd "$out" && sha256sum "$name" > "$name.sha256")
echo "wrote $out/$name ($(du -h "$out/$name" | cut -f1)); SHA-256 in $out/$name.sha256"
