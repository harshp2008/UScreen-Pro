# Experiment & Finding 132: An independent UI/UX audit of the tablet apps

**Date**: 2026-12-25, 07:32 IST to (running)
**Branch**: `docs/ux-audit-2026-12-24-devices`, from `origin/main` 47014e9
**Verdict**: In progress. No product code is changed.

## Machine

Main laptop, hostname `harsh`: HP laptop, Intel Core Ultra 7 155H (22 threads), 22 GiB RAM, Ubuntu 24.04.5 LTS,
GNOME Shell 46.0 on Wayland, kernel 7.0.0-56-generic. Tablet: Samsung SM-X616B (Android 16, API 36), USB.

## How the audit was run

- The tablet was in use as a live second screen with windows on it, so nothing on it was changed: no app switch,
  rotation, font size, dark mode or disconnect. Each of those would have removed or reshaped the virtual screen
  and moved the windows on it. It was only read (package list, versions, APK copies, a screenshot later deleted).
- The three installed APKs were copied off the tablet and run in a headless Android 36 emulator with fresh data.
  The emulator and its adb server live in their own network namespace, so the running UScreen daemon cannot see
  it (and could not take it for a second tablet) and the apps cannot reach any real computer or clipboard group.
- Sandbox: `/tmp/w11c-sandbox.bpAMEA` (SDK, emulator, AVD, APKs, screenshots).

## Done / To do / Bugs

### Done
- Display layout and tablet settings recorded before starting.
- Installed versions: UScreen Pro 1.3.0-alpha.1+8f63253, clipsync 0.0.1-spike, MCP Gateway 0.7.1.

### To do
- Emulator set-up; audit of UScreen Pro app, laptop app and tray, clipsync, Gateway; reports; draft PRs; summary.

### Bugs
- (collected in the audit files)
