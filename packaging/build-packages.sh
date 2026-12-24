#!/usr/bin/env bash
# Build the .deb and .rpm from an already-built portable dist tree
# (scripts/build-release.sh). The .deb and .rpm are made inside the release build container,
# which has dpkg-deb and rpmbuild (scripts/release-container.Dockerfile).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$(sed -n 's/^VERSION = //p' Makefile)"
D="dist/uscreen-pro-$VERSION"
# The package formats spell a prerelease so that it sorts below the release (see update-release-metadata.sh).
TILDE="~"
PKGVER="${VERSION/-/$TILDE}"
ARCHVER="$(sed -E 's/-(alpha|beta|rc)\./\1/' <<<"$VERSION")"
[ -x "$D/bin/uscreen" ] || { echo "run scripts/build-release.sh first"; exit 1; }

docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -v "$PWD:$PWD" -w "$PWD" uscreen-build:portable bash -euc '
  set -e
  V='"$VERSION"'; P='"$PKGVER"'; D='"$D"'

  # ---- .deb ----
  R=dist/deb-root; rm -rf "$R"
  install -Dm755 $D/bin/uscreen        $R/usr/bin/uscreen
  install -Dm755 $D/bin/uscreen-menu   $R/usr/bin/uscreen-menu
  install -Dm755 $D/bin/uscreen-pro-gui $R/usr/bin/uscreen-pro-gui
  # postinst links evdi_helper to whichever of the two loads on the system.
  install -Dm755 $D/bin/evdi_helper       $R/usr/lib/uscreen/evdi_helper-portable
  install -Dm755 $D/bin/evdi_helper-vaapi $R/usr/lib/uscreen/evdi_helper-vaapi
  install -Dm755 $D/bin/libevdi.so.1.15.0 $R/usr/lib/uscreen/libevdi.so.1.15.0
  ln -sf libevdi.so.1.15.0 $R/usr/lib/uscreen/libevdi.so.1
  install -Dm644 $D/uscreen.apk $R/usr/share/uscreen/app-debug.apk
  install -Dm644 scripts/uscreen.desktop $R/usr/share/applications/uscreen.desktop
  install -Dm644 packaging/icons/uscreen.svg     $R/usr/share/icons/hicolor/scalable/apps/uscreen.svg
  install -Dm644 packaging/icons/uscreen-pen.svg $R/usr/share/icons/hicolor/scalable/apps/uscreen-pen.svg
  install -Dm644 packaging/uscreen.service $R/usr/lib/systemd/user/uscreen.service
  install -Dm644 packaging/uscreen-evdi.conf    $R/usr/lib/modprobe.d/uscreen-evdi.conf
  install -Dm644 packaging/uscreen-modules.conf $R/usr/lib/modules-load.d/uscreen.conf
  install -Dm644 packaging/60-uscreen-uinput.rules $R/usr/lib/udev/rules.d/60-uscreen-uinput.rules
  mkdir -p $R/DEBIAN
  sed "s/^Version: .*/Version: $P/" packaging/deb/control > $R/DEBIAN/control
  install -m755 packaging/deb/postinst $R/DEBIAN/postinst
  install -m755 packaging/deb/postrm   $R/DEBIAN/postrm
  fakeroot dpkg-deb --build --root-owner-group $R dist/uscreen-pro_${V}_amd64.deb
  dpkg-deb --info dist/uscreen-pro_${V}_amd64.deb | grep -E "Package|Version|Depends"

  # ---- .rpm ----
  # rpmbuild cannot work under a path with spaces, so its tree is made inside the container.
  RB=/tmp/rpmbuild; mkdir -p $RB/{SOURCES,SPECS,BUILD,RPMS,SRPMS}
  cp dist/uscreen-pro-$V-linux-x86_64.tar.gz $RB/SOURCES/
  sed -e "s/^Version:.*/Version:        $P/" -e "s/^%global tagver .*/%global tagver   $V/" packaging/rpm/uscreen.spec > $RB/SPECS/uscreen.spec
  rpmbuild --define "_topdir $RB" --define "_userunitdir /usr/lib/systemd/user" --define "_libdir /usr/lib64" \
           --define "_modprobedir /usr/lib/modprobe.d" --define "_modulesloaddir /usr/lib/modules-load.d" --define "_udevrulesdir /usr/lib/udev/rules.d" \
           -bb $RB/SPECS/uscreen.spec 2>&1 | grep -E "Wrote|error" 
  cp $RB/RPMS/x86_64/uscreen-pro-$P-*.rpm dist/uscreen-pro-$V-1.x86_64.rpm
  cp $D/uscreen.apk dist/uscreen-pro-$V.apk
'
# Arch users get the PKGBUILD as a release file too; makepkg needs the
# install script next to it, hence a small archive rather than a bare file.
# pkgver is set here like the deb and rpm versions above: copied as-is, the
# PKGBUILD in 1.1.0 through 1.2.6 still said 1.1.0 and built the old source
# (#21).
A="$(mktemp -d)"
COMMIT="$("$D/bin/uscreen" --version | awk '{print $2}')"
APKSUM="$(sha256sum "dist/uscreen-pro-$VERSION.apk" | cut -d' ' -f1)"
sed -e "s/^pkgver=.*/pkgver=$ARCHVER/" -e "s/^_tagver=.*/_tagver=$VERSION/" -e "s/^_commit=.*/_commit=$COMMIT/" \
    -e "s/^_apksum=.*/_apksum=$APKSUM/" packaging/arch/PKGBUILD > "$A/PKGBUILD"
cp packaging/arch/uscreen.install "$A/"
for want in "pkgver=$ARCHVER" "_commit=$COMMIT" "_apksum=$APKSUM"; do
  grep -qx "$want" "$A/PKGBUILD" || { echo "!! PKGBUILD has no line $want"; exit 1; }
done
tar -C "$A" -czf "dist/uscreen-pro-$VERSION-PKGBUILD.tar.gz" PKGBUILD uscreen.install
rm -rf "$A"

ls -la dist/*.deb dist/*.rpm dist/*PKGBUILD*
