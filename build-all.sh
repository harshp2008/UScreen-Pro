#!/usr/bin/env bash
# UScreen Pro Master Unified Build Pipeline
# Builds Android APK, Rust Host Daemon, and Tauri 2.0 Frontend into dist/,
# then force-deploys them to ~/.local/bin so a stale copy can never keep running.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# Build at low priority so a tablet that is streaming right now does not stutter (compiling at full
# priority took the laptop's load to 14 and the stream to 3-16 fps on 17 Dec 2026). USCREEN_BUILD_NICE=0 builds at full speed.
renice -n "${USCREEN_BUILD_NICE:-10}" -p $$ >/dev/null 2>&1 || true
ionice -c 3 -p $$ >/dev/null 2>&1 || true

# 1. Deterministic version string extraction
GIT_HASH=$(git rev-parse --short HEAD 2>/dev/null || echo "unknown")
IS_DIRTY=$(git status --porcelain 2>/dev/null || true)
if [ -n "$IS_DIRTY" ]; then
    export GIT_VERSION_STRING="${GIT_HASH}-dirty"
else
    export GIT_VERSION_STRING="${GIT_HASH}"
fi

# Start a long-lived program without this script's other open files. The app outlives the build: left open in it, a
# lock the caller took with `flock ... ./build-all.sh` stays held for as long as the app runs.
launch_detached() {
    (
        for f in /proc/"$BASHPID"/fd/*; do
            n=${f##*/}
            if [ "$n" -gt 2 ] && [ "$n" -ne 255 ]; then { exec {n}>&-; } 2>/dev/null || true; fi
        done
        exec setsid nohup "$@" >/dev/null 2>&1
    ) &
}

echo "=========================================================="
echo "  UScreen Pro Master Unified Build Pipeline"
echo "  Version Stamp: ${GIT_VERSION_STRING}"
echo "=========================================================="

DIST_DIR="$SCRIPT_DIR/dist"
mkdir -p "$DIST_DIR"
# Drop old APKs so dist/ does not accumulate versions
rm -f "$DIST_DIR"/*.apk

# 2. Build Android APK via Gradle
echo ""
echo "==> [1/4] Building Android Client APK via Gradle..."
(
    cd android
    export GIT_VERSION_STRING
    ./gradlew assembleDebug --no-daemon
)

APK_SRC="android/app/build/outputs/apk/debug/app-debug.apk"
if [ -f "$APK_SRC" ]; then
    cp "$APK_SRC" "$DIST_DIR/app-debug.apk"
    cp "$APK_SRC" "$DIST_DIR/uscreen-v${GIT_VERSION_STRING}.apk"
    echo "  ✓ APK copied -> $DIST_DIR/uscreen-v${GIT_VERSION_STRING}.apk"
else
    echo "  ✗ Error: APK was not generated at $APK_SRC" >&2
    exit 1
fi

# 2b. EVDI helper (C). It reports pointer crossings for idle dimming, so the daemon and the helper
#     must be built together; `make build-helper` also installs it next to the daemon.
echo ""
echo "==> [1b/4] Building EVDI helper (make build-helper)..."
make build-helper

# 3. Build Rust Host Daemon
echo ""
echo "==> [2/4] Building Rust Host Daemon (cargo build --release -p uscreen)..."
export GIT_VERSION_STRING
cargo build --release -p uscreen

DAEMON_SRC="target/release/uscreen"
if [ -f "$DAEMON_SRC" ]; then
    cp --remove-destination "$DAEMON_SRC" "$DIST_DIR/uscreen"
    echo "  ✓ Daemon copied -> $DIST_DIR/uscreen"
else
    echo "  ✗ Error: Daemon was not generated at $DAEMON_SRC" >&2
    exit 1
fi

# The pen menu window (GTK 4; needs libgtk-4-dev). It is a separate program the daemon launches.
echo ""
echo "==> [2b/4] Building the pen menu window (cargo build --release -p uscreen-menu)..."
cargo build --release -p uscreen-menu
cp --remove-destination "target/release/uscreen-menu" "$DIST_DIR/uscreen-menu"
echo "  ✓ Pen menu copied -> $DIST_DIR/uscreen-menu"

# Copy evdi_helper if available
if [ -f "target/release/evdi_helper" ]; then
    cp --remove-destination "target/release/evdi_helper" "$DIST_DIR/evdi_helper"
    echo "  ✓ EVDI Helper copied -> $DIST_DIR/evdi_helper"
fi

# 4. Build Tauri 2.0 MD3 Frontend
echo ""
echo "==> [3/4] Building UScreen Pro Tauri 2.0 Frontend (npm run tauri build)..."
(
    cd uscreen-pro-gui
    export GIT_VERSION_STRING
    npm run tauri build -- --no-bundle
)

TAURI_SRC="target/release/uscreen-pro-gui"
if [ -f "$TAURI_SRC" ]; then
    # Exact process name only (-x). "-f" searches whole command lines, so it also kills any shell, editor or
    # agent that merely mentions the name (experiments_and_findings/128).
    pkill -x uscreen-pro-gui 2>/dev/null || true
    cp --remove-destination "$TAURI_SRC" "$DIST_DIR/uscreen-pro-gui"
    echo "  ✓ Tauri Desktop App copied -> $DIST_DIR/uscreen-pro-gui"
else
    echo "  ✗ Error: Tauri binary was not found at $TAURI_SRC" >&2
    exit 1
fi

# 5. Force global deployment: kill running GUI instances, overwrite installed binaries
echo ""
echo "==> [4/4] Deploying to ~/.local/bin (forced)..."
BIN_DIR="$HOME/.local/bin"
SHARE_DIR="$HOME/.local/share/uscreen"
mkdir -p "$BIN_DIR" "$SHARE_DIR"

pkill -9 -x uscreen-pro-gui 2>/dev/null || true
sleep 0.5

cp --remove-destination "$DIST_DIR/uscreen-pro-gui" "$BIN_DIR/uscreen-pro-gui"
cp --remove-destination "$DIST_DIR/uscreen" "$BIN_DIR/uscreen"
cp --remove-destination "$DIST_DIR/uscreen-menu" "$BIN_DIR/uscreen-menu"
# The GUI installs this APK onto tablets, so it must match the build above.
cp --remove-destination "$DIST_DIR/app-debug.apk" "$SHARE_DIR/app-debug.apk"

for pair in "uscreen-pro-gui:$BIN_DIR/uscreen-pro-gui" "uscreen:$BIN_DIR/uscreen" "uscreen-menu:$BIN_DIR/uscreen-menu" "app-debug.apk:$SHARE_DIR/app-debug.apk"; do
    name="${pair%%:*}"
    dest="${pair#*:}"
    if cmp -s "$DIST_DIR/$name" "$dest"; then
        echo "  ✓ $dest ($(stat -c '%y' "$dest" | cut -d. -f1))"
    else
        echo "  ✗ Deployed file differs from build output: $dest" >&2
        exit 1
    fi
done

# 5b. Retire leftovers of the old UI so nothing can launch it again: the legacy GUI binary, its
#     "UScreen" menu entry and its old-logo theme icons. (Single named files only, nothing recursive.)
echo ""
echo "==> Removing retired legacy GUI artifacts..."
for stale in \
    "$BIN_DIR/uscreen-gui" \
    "$HOME/.local/share/applications/uscreen.desktop" \
    "$HOME/.local/share/icons/hicolor/scalable/apps/uscreen.svg" \
    "$HOME/.local/share/icons/hicolor/scalable/apps/uscreen-pen.svg"; do
    if [ -e "$stale" ]; then rm -f -- "$stale" && echo "  ✓ removed $stale"; fi
done

# 5c. A daemon that is still running keeps the old binary (and its old tray icon) in memory, so
#     restart it when it runs under the user service; the new binary takes over.
# PLATFORM(systemd): restarts the user service after deploying new binaries
if systemctl --user is-active --quiet uscreen.service 2>/dev/null; then
    echo ""
    echo "==> Restarting uscreen.service so the new daemon (and tray) replaces the old one..."
    systemctl --user restart uscreen.service && echo "  ✓ uscreen.service restarted"
fi
if ! systemctl --user is-active --quiet uscreen.service 2>/dev/null && pgrep -x uscreen >/dev/null; then
    echo "  ! A uscreen daemon is running outside uscreen.service; it keeps the old version until you restart it" >&2
fi

# 5d. The build closes the desktop app; open it again so the new version is what is on screen. A terminal without a
#     graphical environment borrows the session's from systemd.
if [ -z "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ]; then
    eval "$(systemctl --user show-environment 2>/dev/null | grep -E '^(WAYLAND_DISPLAY|DISPLAY|XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS)=' | sed 's/^/export /')"
fi
if [ -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ]; then
    launch_detached "$BIN_DIR/uscreen-pro-gui"
    sleep 2
    if pgrep -x uscreen-pro-gui >/dev/null; then echo "  ✓ UScreen Pro reopened"; else echo "  ! UScreen Pro did not reopen; start it from the app grid" >&2; fi
fi

# 6. Desktop integration: launcher icon (hicolor theme) and .desktop entry, so the dock and the
#    app grid show the UScreen Pro icon instead of a generic one.
echo ""
echo "==> Installing launcher icon and desktop entry..."
ICON_SRC="$SCRIPT_DIR/uscreen-pro-gui/src-tauri/icons"
ICON_ROOT="$HOME/.local/share/icons/hicolor"
APPS_DIR="$HOME/.local/share/applications"
mkdir -p "$APPS_DIR"
for pair in "32:32x32.png" "64:64x64.png" "128:128x128.png" "256:128x128@2x.png" "512:icon.png"; do
    size="${pair%%:*}"
    file="${pair#*:}"
    mkdir -p "$ICON_ROOT/${size}x${size}/apps"
    cp --remove-destination "$ICON_SRC/$file" "$ICON_ROOT/${size}x${size}/apps/uscreen-pro.png"
done
cat > "$APPS_DIR/uscreen-pro.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=UScreen Pro
Comment=Use your Android device as a USB second display
Exec=$BIN_DIR/uscreen-pro-gui
Icon=uscreen-pro
StartupWMClass=uscreen-pro-gui
Terminal=false
Categories=Utility;Settings;
Keywords=display;tablet;second screen;monitor;
DESKTOP
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$ICON_ROOT" 2>/dev/null || true
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS_DIR" 2>/dev/null || true
if command -v desktop-file-validate >/dev/null 2>&1; then desktop-file-validate "$APPS_DIR/uscreen-pro.desktop" && echo "  ✓ $APPS_DIR/uscreen-pro.desktop (valid)"; else echo "  ✓ $APPS_DIR/uscreen-pro.desktop"; fi
cmp -s "$ICON_SRC/icon.png" "$ICON_ROOT/512x512/apps/uscreen-pro.png" && echo "  ✓ $ICON_ROOT/512x512/apps/uscreen-pro.png" || { echo "  ✗ icon install mismatch" >&2; exit 1; }

# 7. One version everywhere. The settings app, the daemon and the helper above share
#    GIT_VERSION_STRING. The tablet app is updated by the daemon itself: on connect it compares the
#    tablet's version with its own and installs ~/.local/share/uscreen/app-debug.apk when they differ.
#    Wait for that here, so the build ends with all three on one version (or says which is not).
echo ""
echo "==> Checking versions (desktop app, daemon, connected tablets)..."
echo "  desktop app + daemon: $("$BIN_DIR/uscreen" --version 2>/dev/null | awk '{print $NF}')"
if command -v adb >/dev/null 2>&1 && systemctl --user is-active --quiet uscreen.service 2>/dev/null; then
    for serial in $(adb devices 2>/dev/null | awk 'NR>1 && $2=="device" {print $1}'); do
        ver=""
        for _ in $(seq 1 45); do
            ver=$(adb -s "$serial" shell dumpsys package com.harshp2008.uscreenpro 2>/dev/null | awk -F= '/versionName=/{print $2; exit}' | tr -d '\r')
            ver=${ver##*+} # versionName is <release>+<commit>
            [ "$ver" = "$GIT_VERSION_STRING" ] && break
            sleep 2
        done
        if [ "$ver" = "$GIT_VERSION_STRING" ]; then
            echo "  ✓ tablet $serial: $ver"
        else
            echo "  ! tablet $serial still has ${ver:-no app}; it updates the next time it connects" >&2
        fi
    done
fi

echo ""
echo "=========================================================="
echo "  ✓ All Deliverables Assembled in dist/"
echo "=========================================================="
ls -lh "$DIST_DIR"
echo "Build pipeline completed successfully!"
