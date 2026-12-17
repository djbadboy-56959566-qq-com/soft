#!/usr/bin/env bash
# Build dj56 (物流站点账本 Rust/Tauri Android) APKs on GitHub Actions ubuntu.
set -euo pipefail
cd "$(dirname "$0")"
VERSION=$(python3 -c "import json;print(json.load(open('src-tauri/tauri.conf.json'))['version'])")
echo "building dj56 v$VERSION"

# Rust + Android targets + Tauri CLI
rustup target add x86_64-linux-android aarch64-linux-android
if ! command -v cargo-tauri >/dev/null 2>&1; then
  cargo install tauri-cli --version '^2' --locked
fi

# Android SDK pieces (ANDROID_HOME is preinstalled on GH ubuntu runners)
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
SDKMANAGER="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
if [ -x "$SDKMANAGER" ]; then
  yes | "$SDKMANAGER" --licenses >/dev/null 2>&1 || true
  "$SDKMANAGER" "platforms;android-35" "build-tools;35.0.0" "ndk;27.1.12297006" "platform-tools"
fi
export NDK_HOME="$ANDROID_HOME/ndk/27.1.12297006"
export ANDROID_NDK_HOME="$NDK_HOME"
# Pin JDK 17: the locally verified AGP 8.8.2 / Kotlin 2.0.21 combo needs it.
if [ -d /usr/lib/jvm/java-17-openjdk-amd64 ]; then
  export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
else
  export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-17-openjdk-amd64}"
fi
export PATH="$JAVA_HOME/bin:$PATH"
java -version

# Icon: generate a simple PNG if the binary icon is not in the repo
if [ ! -f src-tauri/icons/icon.png ]; then
  mkdir -p src-tauri/icons
  python3 - <<'PY'
import struct, zlib
w=h=512
rows=b''.join(b'\x00'+bytes([0x0b,0x3d,0x91,255])*w for _ in range(h))
def chunk(t,d):
    c=t+d; return struct.pack('>I',len(d))+c+struct.pack('>I',zlib.crc32(c)&0xffffffff)
png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(rows))+chunk(b'IEND',b'')
open('src-tauri/icons/icon.png','wb').write(png)
PY
fi

# Generate Android project, then apply the same patches used locally:
# compile/target SDK 35, R8 minify + resource shrink OFF (R8 broke Tauri
# PluginManager/Jackson reflection and crashed at launch).
if [ ! -d src-tauri/gen/android ]; then
  cargo tauri android init --ci
fi
APP_GRADLE=src-tauri/gen/android/app/build.gradle.kts
sed -i -E 's/compileSdk = [0-9]+/compileSdk = 35/; s/targetSdk = [0-9]+/targetSdk = 35/; s/isMinifyEnabled = true/isMinifyEnabled = false/; s/isShrinkResources = true/isShrinkResources = false/' "$APP_GRADLE"
# Pin the exact toolchain verified locally: fresh `android init` generates
# AGP 9.x / Gradle 9.x / compileSdk 37, which does not build with SDK 35.
ROOT_GRADLE=src-tauri/gen/android/build.gradle.kts
sed -i -E 's#(com\.android\.tools\.build:gradle:)[0-9.]+#\18.8.2#; s#(org\.jetbrains\.kotlin:kotlin-gradle-plugin:)[0-9.]+#\12.0.21#' "$ROOT_GRADLE"
sed -i -E 's#^distributionUrl=.*#distributionUrl=https\\://services.gradle.org/distributions/gradle-8.13-bin.zip#' \
  src-tauri/gen/android/gradle/wrapper/gradle-wrapper.properties
grep -E 'gradle:|kotlin-gradle-plugin:' "$ROOT_GRADLE" || true
grep -E 'compileSdk|targetSdk|isMinifyEnabled|isShrinkResources' "$APP_GRADLE" || true
grep -q 'android.useAndroidX=true' src-tauri/gen/android/gradle.properties || echo 'android.useAndroidX=true' >> src-tauri/gen/android/gradle.properties

# Fixed debug signing key so every build can overwrite-install the last.
# The keystore itself is NOT in this public repo: CI reads it from the
# DJ56_DEBUG_KEYSTORE_B64 Actions secret (base64 of the keystore file,
# standard debug credentials android/androiddebugkey). Local builds point
# DJ56_KEYSTORE at the persisted file. Without either, Gradle generates a
# throwaway key and the APK signature changes every build.
KEYSTORE_PATH="${DJ56_KEYSTORE:-}"
if [ -z "$KEYSTORE_PATH" ] && [ -n "${DJ56_DEBUG_KEYSTORE_B64:-}" ]; then
  KEYSTORE_PATH="$(mktemp -d)/dj56-debug.keystore"
  printf '%s' "$DJ56_DEBUG_KEYSTORE_B64" | base64 -d > "$KEYSTORE_PATH"
fi
if [ -n "$KEYSTORE_PATH" ] && [ -f "$KEYSTORE_PATH" ]; then
  KEYSTORE_PATH="$KEYSTORE_PATH" python3 - <<'PY'
import os, pathlib
p = pathlib.Path('src-tauri/gen/android/app/build.gradle.kts')
s = p.read_text()
ks = os.environ['KEYSTORE_PATH']
block = ('    signingConfigs {\n'
         '        getByName("debug") {\n'
         f'            storeFile = file("{ks}")\n'
         '            storePassword = "android"\n'
         '            keyAlias = "androiddebugkey"\n'
         '            keyPassword = "android"\n'
         '        }\n'
         '    }\n')
if 'signingConfigs {' not in s:
    s = s.replace('    buildTypes {', block + '    buildTypes {', 1)
    p.write_text(s)
print('debug signing pinned to fixed keystore')
PY
else
  echo "WARNING: no fixed keystore (set DJ56_DEBUG_KEYSTORE_B64 secret); signature will differ from previous builds" >&2
fi

cargo tauri android build --apk --target x86_64
cp src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk "dj56-v${VERSION}-x86_64.apk"
cargo tauri android build --apk --target aarch64
cp src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk "dj56-v${VERSION}-arm64.apk"
ls -lh dj56-v*.apk

# Retention: keep only the latest dj56 release in this shared repo.
# Scoped strictly to dj56-v* tags; other projects' releases are untouched.
# Runs before the workflow creates the new release, so delete every older
# dj56-v* release except the version being built.
if [ -n "${GH_TOKEN:-}" ] && command -v gh >/dev/null 2>&1; then
  for tag in $(gh release list --limit 100 --json tagName --jq '.[].tagName' 2>/dev/null | grep '^dj56-v' || true); do
    if [ "$tag" != "dj56-v${VERSION}" ]; then
      echo "deleting old dj56 release $tag"
      gh release delete "$tag" --yes --cleanup-tag || true
    fi
  done
fi
