#!/usr/bin/env bash
# Record 134: build the decoder probe APK without Gradle (javac, d8, aapt2, apksigner).
# Signed with a throwaway key made in the build folder, never the release key.
# Usage: build.sh BUILD_DIR   -> BUILD_DIR/decoder-probe.apk
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh BUILD_DIR}
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
bt=$sdk/build-tools/36.0.0
jar=$sdk/platforms/android-36/android.jar
jdk=${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk-amd64}
mkdir -p "$out/classes" "$out/dex"
# Paths may hold spaces (the repo lives under "GITHUB PROJECTS"): collect the file lists as arrays.
mapfile -t srcs < <(find "$here/src" -name '*.java')
# android.jar goes on the class path (it has no LambdaMetafactory, so it cannot be the boot class
# path); java.* resolves from the JDK's Java 11 API, and d8 desugars the lambdas.
"$jdk/bin/javac" -nowarn --release 11 -classpath "$jar" -d "$out/classes" "${srcs[@]}"
mapfile -t classes < <(find "$out/classes" -name '*.class')
"$bt/d8" --min-api 30 --lib "$jar" --output "$out/dex" "${classes[@]}"
"$bt/aapt2" link -o "$out/unsigned.apk" -I "$jar" --manifest "$here/AndroidManifest.xml"
(cd "$out/dex" && zip -q -j "$out/unsigned.apk" classes.dex)
"$bt/zipalign" -f 4 "$out/unsigned.apk" "$out/aligned.apk"
if [ ! -f "$out/probe.keystore" ]; then
  "$jdk/bin/keytool" -genkeypair -keystore "$out/probe.keystore" -storepass probepass -keypass probepass \
    -alias probe -keyalg RSA -keysize 2048 -validity 365 -dname "CN=decoder probe" >/dev/null 2>&1
fi
"$bt/apksigner" sign --ks "$out/probe.keystore" --ks-pass pass:probepass --out "$out/decoder-probe.apk" "$out/aligned.apk"
echo "$out/decoder-probe.apk"
