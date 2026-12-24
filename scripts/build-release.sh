#!/usr/bin/env bash
# Build the release tarball: the tablet app here, the Linux programs in containers
# (scripts/release-container.Dockerfile) so that they run on older distributions than the
# developer's. Built on the developer's own machine they required a newer glibc than any
# Debian or Ubuntu release in use.
#
# Needs: Docker, a JDK 21 and the Android SDK for the app, and android/keystore.properties
# (the release signing key, never committed). USCREEN_BUILD_JOBS limits the compile jobs.
#
# The tarball carries two capture helpers: bin/evdi_helper-vaapi encodes the video itself
# (less lag; needs libavcodec 60, as on Ubuntu 24.04) and bin/evdi_helper leaves that to
# ffmpeg. scripts/install.sh and the packages use the first wherever its libraries load.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$(sed -n 's/^VERSION = //p' Makefile)"
JOBS="${USCREEN_BUILD_JOBS:-4}"
EVDI_TAG="v1.15.0"
OUT=target-release
mkdir -p "$OUT/cargo-registry"

# One stamp for both ends: the daemon reinstalls the tablet app when its commit differs.
GIT_VERSION_STRING="$(git rev-parse --short HEAD)"
[ -z "$(git status --porcelain)" ] || GIT_VERSION_STRING="$GIT_VERSION_STRING-dirty"
export GIT_VERSION_STRING

# The tablet app is built first: the desktop app carries it inside itself (uscreen-pro-gui/src-tauri/build.rs).
( cd android && ./gradlew assembleRelease -q --max-workers="$JOBS" )
APK="android/app/build/outputs/apk/release/app-release.apk"
[ -f "$APK" ] || { echo "!! no signed release APK (is android/keystore.properties there?)"; exit 1; }

docker build -q -f scripts/release-container.Dockerfile --target portable -t uscreen-build:portable scripts >/dev/null
docker build -q -f scripts/release-container.Dockerfile --target helper-vaapi -t uscreen-build:helper-vaapi scripts >/dev/null

# Runs a command in a build container, as you, with the repository at its own path.
in_container() {
  local image=$1
  shift
  docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -e GIT_VERSION_STRING -e CARGO_BUILD_JOBS="$JOBS" \
    -e CARGO_TARGET_DIR="$PWD/$OUT" -e USCREEN_APK="$PWD/$APK" -v "$PWD:$PWD" \
    -v "$PWD/$OUT/cargo-registry:/opt/cargo/registry" -w "$PWD" "$image" bash -euc "$*"
}

# libevdi is not packaged everywhere, so the tarball carries its own copy next to the helper,
# found through an $ORIGIN rpath. It stays a separate shared object (LGPL), replaceable by the
# user; only the kernel module has to come from the target system.
# shellcheck disable=SC2016  # the single-quoted parts are for the container's shell
in_container uscreen-build:portable '
  cargo build --release --locked --manifest-path host/Cargo.toml
  cargo build --release --locked --manifest-path menu/Cargo.toml
  (cd uscreen-pro-gui && npm ci --no-audit --no-fund && npm run tauri build -- --no-bundle)
  [ -d '"$OUT"'/evdi-src ] || git clone -q --depth 1 --branch '"$EVDI_TAG"' https://github.com/DisplayLink/evdi '"$OUT"'/evdi-src
  make -s -C '"$OUT"'/evdi-src/library >/dev/null
  gcc -O3 -Ihost/evdi -DUSCREEN_NO_HELPER_ENCODE -o '"$OUT"'/evdi_helper host/evdi/evdi_helper.c \
      -L'"$OUT"'/evdi-src/library -levdi -lpthread -lX11 -lXrandr -Wl,-rpath,"\$ORIGIN"'
# shellcheck disable=SC2016
in_container uscreen-build:helper-vaapi '
  gcc -O3 -Ihost/evdi -o '"$OUT"'/evdi_helper-vaapi host/evdi/evdi_helper.c \
      -L'"$OUT"'/evdi-src/library -levdi -lpthread -lX11 -lXrandr \
      $(pkg-config --cflags --libs libavcodec libavutil libva) -Wl,-rpath,"\$ORIGIN"'

# Highest glibc symbol version a binary asks for, checked against what its target system has.
check_glibc() {
  local need
  need="$(objdump -T "$1" | grep -oE 'GLIBC_[0-9.]+' | sed 's/^GLIBC_//' | sort -V | tail -1)"
  echo "  $(basename "$1"): needs glibc $need (limit $2)"
  [ "$(printf '%s\n' "$need" "$2" | sort -V | tail -1)" = "$2" ] || { echo "  !! $1 is not portable enough"; exit 1; }
}
for b in "$OUT/release/uscreen" "$OUT/release/uscreen-menu" "$OUT/release/uscreen-pro-gui" "$OUT/evdi_helper"; do
  check_glibc "$b" 2.35
done
check_glibc "$OUT/evdi_helper-vaapi" 2.39

# Same layout as `make dist-local`, from the portable binaries.
D="dist/uscreen-pro-$VERSION"
rm -rf "dist/uscreen-pro-$VERSION"; mkdir -p "$D/bin" "$D/scripts" "$D/packaging"
cp "$OUT/release/uscreen" "$OUT/release/uscreen-menu" "$OUT/release/uscreen-pro-gui" \
   "$OUT/evdi_helper" "$OUT/evdi_helper-vaapi" "$D/bin/"
cp "$OUT/evdi-src/library/libevdi.so.1.15.0" "$D/bin/"
ln -sf libevdi.so.1.15.0 "$D/bin/libevdi.so.1"
cp scripts/install.sh scripts/uscreen.desktop scripts/uscreen.service "$D/scripts/"
cp -r scripts/lib "$D/scripts/lib"     # install.sh sources these
mkdir -p "$D/extensions" && cp -r extensions/uscreen-app-lock "$D/extensions/" && rm -rf "dist/uscreen-pro-$VERSION/extensions/uscreen-app-lock/tests"
cp packaging/uscreen-evdi.conf packaging/uscreen-modules.conf packaging/uscreen.service packaging/60-uscreen-uinput.rules "$D/packaging/"
mkdir -p "$D/packaging/icons" && cp packaging/icons/uscreen.svg packaging/icons/uscreen-pen.svg "$D/packaging/icons/"
cp README.md LICENSE THIRD_PARTY_LICENSES.md "$D/"
cp "$APK" "$D/uscreen.apk"
tar -C dist -czf "dist/uscreen-pro-$VERSION-linux-x86_64.tar.gz" "uscreen-pro-$VERSION"

echo "  helper runpath: $(readelf -d "$D/bin/evdi_helper" | grep -i runpath | grep -oE "\[.*\]")"
echo "✓ dist/uscreen-pro-$VERSION-linux-x86_64.tar.gz"
