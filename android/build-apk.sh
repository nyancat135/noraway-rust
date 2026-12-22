#!/usr/bin/env bash
# Build the Noraway Android debug APK with the Android SDK tools only.
# No Gradle and no Maven: aapt2 -> javac -> d8 -> zipalign -> apksigner.
#
# Needs: ANDROID_HOME (or ANDROID_SDK_ROOT) with build-tools and a platform,
# and a JDK (JAVA_HOME or javac/keytool on PATH). zip is needed too.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_DIR="$ROOT/android/app/src/main"
OUT_DIR="${OUT_DIR:-$ROOT/android/build}"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"

if [ -z "$SDK" ]; then
  echo "error: ANDROID_HOME or ANDROID_SDK_ROOT is not set" >&2
  exit 1
fi

BT="$(ls -d "$SDK"/build-tools/* 2>/dev/null | sort -V | tail -1)"
PLATFORM="$(ls -d "$SDK"/platforms/android-* 2>/dev/null | sort -V | tail -1)"
if [ -z "$BT" ] || [ -z "$PLATFORM" ]; then
  echo "error: build-tools or a platform is missing in $SDK" >&2
  exit 1
fi
ANDROID_JAR="$PLATFORM/android.jar"
if [ -n "${JAVA_HOME:-}" ]; then
  JAVAC="$JAVA_HOME/bin/javac"
  KEYTOOL="$JAVA_HOME/bin/keytool"
else
  JAVAC="javac"
  KEYTOOL="keytool"
fi

# Stamp the release version into the web UI. CI sets NORAWAY_VERSION to the
# release tag; local builds use android/version.txt.
RELEASE_VERSION="${NORAWAY_VERSION:-$(tr -d '[:space:]' < "$ROOT/android/version.txt")}"
printf "window.NORAWAY_RELEASE_VERSION = '%s';\n" "$RELEASE_VERSION" > "$ANDROID_DIR/assets/version.js"
echo "== Release version: $RELEASE_VERSION =="

# Android refuses to install an update with the same or lower versionCode, so
# every release needs a higher number. 0.2.25 becomes 2025, 0.2.27 becomes 2027.
VERSION_CODE="$(printf '%s' "$RELEASE_VERSION" | awk -F. '{printf "%d", (($1+0)*1000000)+(($2+0)*1000)+($3+0)}')"
case "$VERSION_CODE" in ''|0) VERSION_CODE=1 ;; esac
echo "== Version code: $VERSION_CODE =="

# The phone data comes from the Rust core, so the presets are the same as on PC.
if [ ! -s "$ANDROID_DIR/assets/data.js" ]; then
  echo "== Exporting presets from noraway-core =="
  mkdir -p "$ANDROID_DIR/assets"
  (printf 'window.NORAWAY_DATA = '; (cd "$ROOT" && cargo run -q -p noraway-core --example export_phone_state); printf ';\n') > "$ANDROID_DIR/assets/data.js"
fi

# The launcher icons, the adaptive foreground and the in-app logo are drawn from
# the PC icon artwork (android/icon.svg) by android/make_icons.py.
echo "== Icons from android/icon.svg =="
if ! command -v python3 >/dev/null 2>&1; then
  echo "error: python3 is needed to make the icons (android/make_icons.py)" >&2
  exit 1
fi
python3 "$ROOT/android/make_icons.py" "$ANDROID_DIR/res" "$ANDROID_DIR/assets/icon.png"

echo "== Android build tools: $BT"
echo "== Android platform:    $PLATFORM"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/gen" "$OUT_DIR/classes" "$OUT_DIR/dex" "$OUT_DIR/res"

echo "== aapt2 compile =="
"$BT/aapt2" compile --dir "$ANDROID_DIR/res" -o "$OUT_DIR/res/res.zip"

echo "== aapt2 link =="
"$BT/aapt2" link \
  -o "$OUT_DIR/base.apk" \
  -I "$ANDROID_JAR" \
  --manifest "$ANDROID_DIR/AndroidManifest.xml" \
  -A "$ANDROID_DIR/assets" \
  --java "$OUT_DIR/gen" \
  --min-sdk-version 26 \
  --target-sdk-version 34 \
  --version-code "$VERSION_CODE" \
  --version-name "$RELEASE_VERSION" \
  "$OUT_DIR/res/res.zip"

echo "== javac =="
find "$OUT_DIR/gen" "$ANDROID_DIR/java" -name '*.java' > "$OUT_DIR/sources.txt"
"$JAVAC" -source 8 -target 8 -Xlint:-options -encoding UTF-8 \
  -bootclasspath "$ANDROID_JAR" -classpath "$ANDROID_JAR" \
  -d "$OUT_DIR/classes" @"$OUT_DIR/sources.txt"

echo "== d8 =="
find "$OUT_DIR/classes" -name '*.class' > "$OUT_DIR/classes.txt"
"$BT/d8" --release --lib "$ANDROID_JAR" --min-api 26 --output "$OUT_DIR/dex" @"$OUT_DIR/classes.txt"

echo "== package =="
cp "$OUT_DIR/base.apk" "$OUT_DIR/unsigned.apk"
(cd "$OUT_DIR/dex" && zip -q "$OUT_DIR/unsigned.apk" classes.dex)
"$BT/zipalign" -f 4 "$OUT_DIR/unsigned.apk" "$OUT_DIR/aligned.apk"

echo "== sign with a debug key =="
KS="$OUT_DIR/debug.keystore"
"$KEYTOOL" -genkeypair -keystore "$KS" -storepass android -keypass android \
  -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
  -dname "CN=Android Debug,O=Android,C=US" >/dev/null 2>&1
"$BT/apksigner" sign --ks "$KS" --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias androiddebugkey \
  --out "$OUT_DIR/Noraway-android-debug.apk" "$OUT_DIR/aligned.apk"

echo "== verify =="
"$BT/apksigner" verify --verbose "$OUT_DIR/Noraway-android-debug.apk" | head -4
ls -la "$OUT_DIR/Noraway-android-debug.apk"
echo "APK: $OUT_DIR/Noraway-android-debug.apk"
