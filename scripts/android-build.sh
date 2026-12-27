#!/usr/bin/env bash
# Builds Melody's Android app into dist-android/Melody_<version>_android.apk, and the
# app for Wear OS watches (wear/) into dist-android/Melody_<version>_watch.apk.
# Needs the Android SDK and NDK (NDK_HOME), Java 17+, Node and Rust with the
# aarch64-linux-android target. The Android project is generated fresh each time
# (src-tauri/gen/android isn't kept in git) and adjusted by android-patch.mjs.
# Set ANDROID_KEYSTORE_B64 (a base64 .jks), ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS
# and ANDROID_KEY_PASSWORD to sign with the release key; otherwise a temporary key is used.
set -euo pipefail
cd "$(dirname "$0")/.."

# GitHub's Ubuntu runners have the NDK, named by ANDROID_NDK_LATEST_HOME.
export NDK_HOME="${NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:-}}}"

if [ -n "${ANDROID_KEYSTORE_B64:-}" ]; then
  ks="$(mktemp -d)/melody.jks"
  echo "$ANDROID_KEYSTORE_B64" | base64 -d > "$ks"
  export ANDROID_KEYSTORE_FILE="$ks"
  echo "Signing with the release key"
else
  # No release key (forks, local builds): a throwaway key, so the APK still installs.
  echo "No release key: signing with a temporary key"
  ks="$(mktemp -d)/temporary.jks"
  keytool -genkeypair -keystore "$ks" -alias melody -keyalg RSA -keysize 2048 -validity 3650 \
    -storepass temporary -keypass temporary -dname "CN=Melody (unofficial build)" >/dev/null
  export ANDROID_KEYSTORE_FILE="$ks" ANDROID_KEYSTORE_PASSWORD=temporary
  export ANDROID_KEY_ALIAS=melody ANDROID_KEY_PASSWORD=temporary
fi

rm -rf src-tauri/gen/android
npx tauri android init --ci
npx tauri icon src-tauri/icons/icon.png
node scripts/android-patch.mjs
npx tauri android build --apk --ci --target aarch64
# With the same key: otherwise the watch and the phone app can't talk to each other.
src-tauri/gen/android/gradlew -p wear assembleRelease

version=$(node -p "require('./src-tauri/tauri.conf.json').version")
apk=$(find src-tauri/gen/android/app/build/outputs/apk -name '*.apk' | grep -i release | head -1)
mkdir -p dist-android
cp "$apk" "dist-android/Melody_${version}_android.apk"
cp wear/build/outputs/apk/release/*-release.apk "dist-android/Melody_${version}_watch.apk"
ls -l dist-android
