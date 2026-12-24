#!/usr/bin/env bash
# Build release binaries against an old glibc so they run on any current
# distribution. Built on the developer's own machine they required glibc 2.43
# (the old GUI) and 2.39 (uscreen), which rules out every Debian and Ubuntu
# release in use. Debian 12 has 2.36, and anything built there runs on
# everything newer.
#
# Needs a distrobox container named "uscreen-build" made from debian:12 with
# build-essential, pkg-config, libdrm-dev, libgtk-4-dev (pen menu), nodejs + npm and
# the Tauri/webkit2gtk-4.1 dev packages (desktop app), git, dpkg-dev, fakeroot, rpm and rustup.
# NOTE: the GUI and pen menu steps below were migrated from the retired egui app and have not
# been run; check them on the first release build.
set -euo pipefail
cd "$(dirname "$0")/.."
CONTAINER="${USCREEN_BUILD_CONTAINER:-uscreen-build}"
VERSION="$(sed -n 's/^VERSION = //p' Makefile)"
EVDI_TAG="v1.15.0"

# distrobox enter reports success whatever the inner command returned, so a
# sentinel file is the only reliable way to know the build actually finished.
rm -f target-deb12/.build-ok
# The tablet app is built first: the desktop app carries it inside itself (uscreen-pro-gui/src-tauri/build.rs).
( cd android && ./gradlew assembleRelease -q )
APK="$PWD/android/app/build/outputs/apk/release/app-release.apk"
[ -f "$APK" ] || { echo "!! no signed release APK (is android/keystore.properties there?)"; exit 1; }

distrobox enter "$CONTAINER" -- bash -lc "
  set -e
  export PATH=\"\$HOME/.cargo/bin:\$PATH\"
  cd '$PWD'
  export CARGO_TARGET_DIR='$PWD/target-deb12'
  export USCREEN_APK='$APK'
  cargo build --release --locked --manifest-path host/Cargo.toml
  cargo build --release --locked --manifest-path menu/Cargo.toml
  (cd uscreen-pro-gui && npm ci && npm run tauri build -- --no-bundle)

  # libevdi is not packaged on Debian 12, so the tarball carries its own copy
  # next to the helper, found through an \\\$ORIGIN rpath. It stays a separate
  # shared object (LGPL), replaceable by the user; only the kernel module has
  # to come from the target system.
  [ -d target-deb12/evdi-src ] || git clone -q --depth 1 --branch $EVDI_TAG https://github.com/DisplayLink/evdi target-deb12/evdi-src
  make -s -C target-deb12/evdi-src/library >/dev/null
  gcc -O3 -Ihost/evdi -DUSCREEN_NO_HELPER_ENCODE -o target-deb12/evdi_helper host/evdi/evdi_helper.c \\
      -Ltarget-deb12/evdi-src/library -levdi -lpthread -Wl,-rpath,'\$ORIGIN'
  touch target-deb12/.build-ok
"
[ -f target-deb12/.build-ok ] || { echo "!! build inside $CONTAINER failed"; exit 1; }

for b in target-deb12/release/uscreen target-deb12/release/uscreen-menu target-deb12/release/uscreen-pro-gui target-deb12/evdi_helper; do
  need="$(objdump -T "$b" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)"
  echo "  $(basename "$b"): needs $need"
  case "$need" in GLIBC_2.3[0-6]|GLIBC_2.[0-2]*|GLIBC_2.[0-9]) ;; *) echo "  !! $b needs $need — not portable"; exit 1;; esac
done

# Same layout as `make dist-local`, from the portable binaries.
D="dist/uscreen-pro-$VERSION"
rm -rf "$D"; mkdir -p "$D/bin" "$D/scripts" "$D/packaging"
cp target-deb12/release/uscreen target-deb12/release/uscreen-menu target-deb12/release/uscreen-pro-gui target-deb12/evdi_helper "$D/bin/"
cp target-deb12/evdi-src/library/libevdi.so.1.15.0 "$D/bin/"
ln -sf libevdi.so.1.15.0 "$D/bin/libevdi.so.1"
cp scripts/install.sh scripts/uscreen.desktop scripts/uscreen.service "$D/scripts/"
cp -r scripts/lib "$D/scripts/lib"     # install.sh sources these
mkdir -p "$D/extensions" && cp -r extensions/uscreen-app-lock "$D/extensions/" && rm -rf "$D/extensions/uscreen-app-lock/tests"
cp packaging/uscreen-evdi.conf packaging/uscreen-modules.conf packaging/uscreen.service packaging/60-uscreen-uinput.rules "$D/packaging/"
mkdir -p "$D/packaging/icons" && cp packaging/icons/uscreen.svg packaging/icons/uscreen-pen.svg "$D/packaging/icons/"
cp README.md "$D/"
cp "$APK" "$D/uscreen.apk"
tar -C dist -czf "dist/uscreen-pro-$VERSION-linux-x86_64.tar.gz" "uscreen-pro-$VERSION"

echo "  helper runpath: $(readelf -d "$D/bin/evdi_helper" | grep -i runpath | grep -oE "\[.*\]")"
echo "✓ dist/uscreen-pro-$VERSION-linux-x86_64.tar.gz (portable)"
