#!/usr/bin/env bash
# Build a release APK of Barley for GitHub Releases (PLAN.md D25): optimised,
# native code stripped, aligned and signed with the given keystore.
#
#   tools/release-apk.sh --keystore FILE [--alias NAME] [--target aarch64|x86_64] [--out DIR] [--test-trust ROOT.pub]
#
#   --keystore FILE   the app's signing keystore (keep it off every repository;
#                     the password is asked for, or read from BARLEY_KEYSTORE_PASS)
#   --alias NAME      key alias in the keystore (default: barley)
#   --target T        aarch64 for phones (default), x86_64 for the emulator
#   --out DIR         where the APK and its SHA-256 go (default: dist/)
#   --renderer R      gpu (default: the GPU renderer, OpenGL ES on Mali GPUs
#                     and Vulkan elsewhere, switching if a start fails; see
#                     gpu_backend in apps/barley/src/lib.rs), gl (OpenGL ES
#                     first everywhere), cpu (no GPU), or vello (the classic
#                     vello GPU renderer)
#   --features F      extra cargo features, e.g. frame-times (diagnostics:
#                     frame times in `adb logcat -s barley`); the APK is
#                     named after them
#   --test-trust F    a TEST build: new installations also trust this root key
#                     (a sheaf-root line, e.g. the throwaway test root's
#                     root.pub); the APK is named …-test.apk
#   --no-self-update  leave out Settings › Updates' downloads (PLAN.md D37) and
#                     the permission to install apps, for F-Droid and the like
#
# The APK's versionCode is apps/barley/build-number: raise it for every
# published build (Android installs no lower one over a higher one).
#
# Android only accepts an update signed with the same key, forever: the
# keystore must be kept safe and backed up, like the Sheaf root key.
# A new keystore (do this once, yourself):
#   keytool -genkeypair -keystore barley-release.jks -alias barley -keyalg EC -groupname secp256r1 -validity 10000 -dname "CN=Barley"
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
keystore= alias=barley target=aarch64 out=$here/dist test_trust= renderer=gpu extra= self_update=1
while [ $# -gt 0 ]; do
    case $1 in
        --keystore) keystore=$2; shift 2 ;;
        --alias) alias=$2; shift 2 ;;
        --target) target=$2; shift 2 ;;
        --out) out=$2; shift 2 ;;
        --test-trust) test_trust=$2; shift 2 ;;
        --renderer) renderer=$2; shift 2 ;;
        --features) extra=$2; shift 2 ;;
        --no-self-update) self_update= ; shift ;;
        -h|--help) sed -n '2,32p' "$0"; exit 0 ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
done
[ -f "$keystore" ] || { echo "--keystore FILE is required" >&2; exit 2; }
case $target in aarch64|x86_64) ;; *) echo "--target must be aarch64 or x86_64" >&2; exit 2 ;; esac
case $renderer in cpu|gpu|gl|vello) ;; *) echo "--renderer must be cpu, gpu, gl or vello" >&2; exit 2 ;; esac
case $(cd "$(dirname "$keystore")" && pwd) in "$here"*) echo "the keystore must not be inside the repository" >&2; exit 2 ;; esac

# every build trusts the project's root (barley-core::store::defaults); a
# test build trusts the given root as well, and follows test builds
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

export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/30.0.16248370}
export JAVA_HOME=${JAVA_HOME:-/opt/android-studio/jbr}
bt=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
app=$here/apps/barley
build=$(tr -d "[:space:]" < "$app/build-number")
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$app/Cargo.toml" | head -1)
# shown as 1.0, 1.1, … (update::version): Cargo's 1.1.0 is Barley 1.1
[[ $version =~ ^[0-9]+\.[0-9]+\.0$ ]] && version=${version%.0}
abi=$([ "$target" = aarch64 ] && echo arm64 || echo x86_64)

if [ -z "${BARLEY_KEYSTORE_PASS:-}" ]; then
    read -r -s -p "Keystore password: " BARLEY_KEYSTORE_PASS
    echo
fi

# 1. dx compiles the Rust code and writes the Gradle project (and builds it
# once itself, so our icon files from a previous run must go first: next to
# dx's own icons they are duplicate resources)
res=$app/target/dx/barley/release/android/app/app/src/main/res
if [ -d "$res" ]; then
    (cd "$app/android-res" && find . -type f) | while read -r f; do rm -f "$res/$f"; done
fi
(cd "$app" && dx build --android --target "$target-linux-android" --release --renderer native --no-default-features --features "$renderer${self_update:+ self-update}${extra:+ $extra}")
gradle_dir=$app/target/dx/barley/release/android/app

# this build's number (dx always writes 1)
gradle=$gradle_dir/app/build.gradle.kts
sed -i -E "s/^( *versionCode = )[0-9]+$/\\1$build/" "$gradle"
grep -q "versionCode = $build$" "$gradle" || { echo "couldn't set versionCode in $gradle" >&2; exit 1; }
sed -i -E "s/^( *versionName = )\"[^\"]*\"$/\1\"$version\"/" "$gradle"
grep -q "versionName = \"$version\"$" "$gradle" || { echo "couldn't set versionName in $gradle" >&2; exit 1; }
if [ -z "$self_update" ]; then
    m=$gradle_dir/app/src/main/AndroidManifest.xml
    sed -i '/<!-- self-update: begin/,/<!-- self-update: end/d' "$m"
    ! grep -q "REQUEST_INSTALL_PACKAGES\|UpdateProvider" "$m" || { echo "the manifest still has the self-update parts" >&2; exit 1; }
fi

# only this build's native library: dx leaves other targets' from earlier builds
for d in "$gradle_dir"/app/src/main/jniLibs/*/; do
    [ "$(basename "$d")" = "$([ "$target" = aarch64 ] && echo arm64-v8a || echo x86_64)" ] || rm -r -- "$d"
done

# Barley's launcher icon (apps/barley/android-res, made from assets/logo)
# in place of the default one dx writes
res=$gradle_dir/app/src/main/res
rm -f "$res"/mipmap-*/ic_launcher.webp "$res"/mipmap-*/ic_launcher_round.webp \
      "$res"/drawable*/ic_launcher_foreground.xml "$res"/drawable*/ic_launcher_background.xml
cp -r "$app"/android-res/. "$res"/
# the car's meta-data (Android Auto, Gearslip) names a resource of ours, so
# it is turned on only now
m=$gradle_dir/app/src/main/AndroidManifest.xml
sed -i -e '/<!-- car: begin/d' -e '/car: end -->/d' "$m"
grep -q 'android:resource="@xml/automotive_app_desc"' "$m" && ! grep -q 'car: begin' "$m" || { echo "couldn't turn on the car meta-data in $m" >&2; exit 1; }

# 2. the release build shrinks Java code: keep what Rust calls by name over JNI
cat > "$gradle_dir/app/barley-keep.pro" <<'EOF'
# MainActivity's methods are called from Rust (apps/barley/src/picker.rs, share.rs)
-keep class dev.dioxus.main.MainActivity { *; }
EOF
(cd "$gradle_dir" && ./gradlew -q assembleRelease)
unsigned=$gradle_dir/app/build/outputs/apk/release/app-release-unsigned.apk
[ -f "$unsigned" ] || { echo "no unsigned release APK at $unsigned" >&2; exit 1; }

# 3. align, then sign (v2/v3 signatures)
mkdir -p "$out"
badging=$("$bt/aapt2" dump badging "$unsigned")
[[ $badging == *"versionCode='$build'"* ]] || { echo "the APK's versionCode isn't $build" >&2; exit 1; }
variant=$([ -n "$self_update" ] || echo -noupdate)$([ "$renderer" = gpu ] || echo "-$renderer")$([ -z "$extra" ] || echo "-$extra" | tr ' ,' '--')
apk=$out/Barley-$version-$abi$variant$suffix.apk
tmp=$(mktemp -d "${TMPDIR:-/tmp}/barley-apk.XXXXXX")
"$bt/zipalign" -f -p 4 "$unsigned" "$tmp/aligned.apk"
BARLEY_KEYSTORE_PASS=$BARLEY_KEYSTORE_PASS "$bt/apksigner" sign --ks "$keystore" --ks-key-alias "$alias" \
    --ks-pass env:BARLEY_KEYSTORE_PASS --key-pass env:BARLEY_KEYSTORE_PASS --out "$apk" "$tmp/aligned.apk"
rm -f "$apk.idsig"
"$bt/apksigner" verify --print-certs "$apk" | grep -E "Signer #1 certificate (DN|SHA-256)"
(cd "$out" && sha256sum "$(basename "$apk")" > "$(basename "$apk").sha256")
echo "wrote $apk ($(du -h "$apk" | cut -f1)); SHA-256 in $apk.sha256"
