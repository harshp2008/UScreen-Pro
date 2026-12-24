Name:           uscreen-pro
Version:        1.3.0~alpha.1
# The release tag's spelling, which names the tarball and its folder; Version uses ~ to sort below 1.3.0.
%global tagver   1.3.0-alpha.1
Release:        1%{?dist}
Summary:        Android tablet as a USB second display and graphics tablet
License:        MIT
URL:            https://github.com/harshp2008/UScreen-Pro
Source0:        uscreen-pro-%{tagver}-linux-x86_64.tar.gz
BuildArch:      x86_64
Requires:       ffmpeg android-tools gtk4
# The desktop app. Fedora and openSUSE name the package differently.
Requires:       (webkit2gtk4.1 or libwebkit2gtk-4_1-0)
# The same files as the package named uscreen: the original UScreen, or a UScreen Pro build from before 1.3.0.
Conflicts:      uscreen
Obsoletes:      uscreen < 1.3.0
# The helper ships with its own libevdi next to it (LGPL, $ORIGIN rpath), so
# only the kernel module is needed from the system. That is packaged on
# openSUSE (evdi) and not on Fedora at all, hence Recommends rather than
# Requires: the package must still install on Fedora, where evdi is built from
# source.
Recommends:     evdi
# The helper with its own encoder needs FFmpeg 6 libraries; where they are missing the other one is used,
# so they are not requirements of the package.
%global __requires_exclude ^lib(avcodec|avutil|va)\\.so.*$

%description
Turns an Android tablet into a low-latency second monitor for a GNOME Wayland
desktop over USB, with touch and stylus forwarded back. Can also act as a
plain graphics tablet for the host's own screen.

%prep
%setup -q -n uscreen-pro-%{tagver}

%install
install -Dm644 uscreen.apk           %{buildroot}%{_datadir}/uscreen/app-debug.apk
install -Dm755 bin/uscreen          %{buildroot}%{_bindir}/uscreen
install -Dm755 bin/uscreen-menu     %{buildroot}%{_bindir}/uscreen-menu
install -Dm755 bin/uscreen-pro-gui  %{buildroot}%{_bindir}/uscreen-pro-gui
# %%post links evdi_helper to whichever of the two loads on the system.
install -Dm755 bin/evdi_helper       %{buildroot}%{_libdir}/uscreen/evdi_helper-portable
install -Dm755 bin/evdi_helper-vaapi %{buildroot}%{_libdir}/uscreen/evdi_helper-vaapi
install -Dm755 bin/libevdi.so.1.15.0 %{buildroot}%{_libdir}/uscreen/libevdi.so.1.15.0
ln -sf libevdi.so.1.15.0            %{buildroot}%{_libdir}/uscreen/libevdi.so.1
install -Dm644 scripts/uscreen.desktop %{buildroot}%{_datadir}/applications/uscreen.desktop
install -Dm644 packaging/icons/uscreen.svg     %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/uscreen.svg
install -Dm644 packaging/icons/uscreen-pen.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/uscreen-pen.svg
install -Dm644 packaging/uscreen.service %{buildroot}%{_userunitdir}/uscreen.service
install -Dm644 packaging/uscreen-evdi.conf    %{buildroot}%{_modprobedir}/uscreen-evdi.conf
install -Dm644 packaging/uscreen-modules.conf %{buildroot}%{_modulesloaddir}/uscreen.conf
install -Dm644 packaging/60-uscreen-uinput.rules %{buildroot}%{_udevrulesdir}/60-uscreen-uinput.rules

%post
helper=evdi_helper-vaapi
if ! libs="$(ldd %{_libdir}/uscreen/$helper 2>&1)" || echo "$libs" | grep -q "not found"; then
    helper=evdi_helper-portable
fi
ln -sfn $helper %{_libdir}/uscreen/evdi_helper
# initial_device_count is only read when evdi loads. Reload it so a device
# exists now, not only after the next reboot.
if lsmod | grep -q '^evdi'; then
    modprobe -r evdi 2>/dev/null && modprobe evdi 2>/dev/null || \
        echo "uscreen: evdi is in use; reboot for the virtual display device to appear."
else
    modprobe evdi 2>/dev/null || true
fi
# Icon caches go by directory mtime; touch the theme so menus pick the
# icon up without a logout.
touch /usr/share/icons/hicolor 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t /usr/share/icons/hicolor 2>/dev/null || true
modprobe uinput 2>/dev/null || true
udevadm control --reload 2>/dev/null || true
udevadm trigger --name-match=uinput 2>/dev/null || true

%files
%{_bindir}/uscreen
%{_bindir}/uscreen-menu
%{_bindir}/uscreen-pro-gui
%ghost %{_libdir}/uscreen/evdi_helper
%{_libdir}/uscreen/evdi_helper-portable
%{_libdir}/uscreen/evdi_helper-vaapi
%{_libdir}/uscreen/libevdi.so.1
%{_libdir}/uscreen/libevdi.so.1.15.0
%{_datadir}/uscreen/app-debug.apk
%{_datadir}/applications/uscreen.desktop
%{_datadir}/icons/hicolor/scalable/apps/uscreen.svg
%{_datadir}/icons/hicolor/scalable/apps/uscreen-pen.svg
%{_userunitdir}/uscreen.service
%{_modprobedir}/uscreen-evdi.conf
%{_modulesloaddir}/uscreen.conf
%{_udevrulesdir}/60-uscreen-uinput.rules
