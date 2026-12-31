#!/usr/bin/env bash
# Standalone development APK. Requires Android SDK 35, JDK 17+ and zip.
set -euo pipefail
cd "$(dirname "$0")"
tools=${BUILD_TOOLS:-${ANDROID_HOME:?}/build-tools/35.0.0}
platform=${ANDROID_JAR:-${ANDROID_HOME:?}/platforms/android-35/android.jar}
out="$(pwd)/../../artifacts"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
umask 077
mkdir -p "$out/keys" "$work/classes"
"$tools/aapt2" compile --dir res -o "$work/res.zip"
"$tools/aapt2" link -I "$platform" --manifest AndroidManifest.xml "$work/res.zip" -o "$work/app.apk"
java -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -encoding UTF-8 -bootclasspath "$platform:$tools/core-lambda-stubs.jar" -d "$work/classes" Remote.java Wake.java
"$tools/d8" --min-api 26 --lib "$platform" --output "$work" "$work"/classes/dev/boru/remote/*.class
zip -qj "$work/app.apk" "$work/classes.dex"
"$tools/zipalign" -f -p 4 "$work/app.apk" "$work/aligned.apk"
key="$out/keys/boru-dev.jks"
if [[ ! -f "$key" ]]; then
  keytool -genkeypair -keystore "$key" -alias boru -keyalg RSA -keysize 3072 -validity 3650 \
    -dname "CN=Boru Development" -storepass android -keypass android
fi
apk="$out/Boru-Android-Faz5.apk"
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$apk" "$work/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
"$tools/aapt" dump badging "$apk" | head -20
