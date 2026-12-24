---
title: "127 Alpha prep, batch 1 (app ID, update check, links and old site files)"
sidebar:
  order: 87
  label: "127 Alpha prep, batch 1 (app ID, update check, links and old"
---

**Date**: 2026-12-17
**Branch**: `alpha/prep`, branched from `exp/zero-copy-encode` at 1a20b3a (which already holds `feat/upstream-sync-1.2.20`, record 108)
**Build**: 1a20b3a-dirty (uncommitted until this record was written)
**Verdict**: The tablet app now has its own ID (`com.harshp2008.uscreenpro`), the update check can see alpha releases, and the last links to the original project's issues and old site files are gone; all host and desktop-app tests pass, but nothing has been installed on the tablet yet.
**Status**: committed on `alpha/prep` (47646d5), then brought onto `alpha/batch2` on 24 Dec 2026; see "Brought onto alpha/batch2" below.
**Number note**: first written as record 110 on `alpha/prep`, which was branched before this branch used 110 (record 110 here is the Wi-Fi cursor leftovers one). Renumbered to 127 on 24 Dec. Commit 47646d5 still says "Record 110"; it means this record.

| Field | Value |
| :-- | :-- |
| **ID** | 127 |
| **Date** | 2026-12-17 (as written in the file) |
| **Build** | `1a20b3a-dirty`, `47646d5` (as written in the file) |
| **Verdict** | The tablet app now has its own ID (com.harshp2008.uscreenpro), the update check can see alpha releases, and the last links to the original project's issues and old site ... |
| **Raw results** | not recorded |

## What was tested

This is the first batch of the "before alpha" list in the release roadmap. It answers one question from Harsh first: the first-run GitHub overlay on the tablet. On `main` it still opens `github.com/majmichu1/UScreen`. On `feat/upstream-sync-1.2.20` (record 108), and so on this branch, `ConnectionScreen.kt` opens `github.com/harshp2008/UScreen-Pro`. So it was already fixed, but only on a branch that isn't merged into `main` yet.

### What was tested

- `cargo fmt --all -- --check`: clean.
- `cargo test -p uscreen`: 244 passed, 2 ignored, 0 failed (5 update-check tests, 4 of them new).
- `cargo test -p uscreen-pro-gui`: 12 passed, 0 failed.
- `cargo clippy -p uscreen -p uscreen-pro-gui --all-targets`: two warnings, both in files this batch did not touch (`host/src/capture/helper.rs:293`, `host/src/net/adb/display.rs:27`).
- Android: `./gradlew assembleDebug` with JDK 21. `aapt2 dump badging` on the APK gives `package: name='com.harshp2008.uscreenpro'`, label `UScreen Pro`, launch activity `com.uscreen.MainActivity`. The receivers keep their class names (`com.uscreen.IdentifyReceiver` and so on).
- `scripts/update-release-metadata.sh --check 1.3.0 2026-12-17`: only the packaging files are reported stale (they still say 1.2.12; that is batch 2). `bash -n` on the script: OK.
- Not installed on the laptop or the tablet: another task was testing on the tablet at the time.

### Brought onto alpha/batch2 (24 Dec 2026)

`alpha/batch2` was cut from `feat/pressure-watchdog` (ebddb6b), which has records 109 to 126 that this batch had not seen. 47646d5 was cherry-picked onto it.

- One conflict, the experiments index page. It is generated, so the record was renamed to 127 and the pages regenerated with `node website/scripts/convert-experiments.mjs`; only this record's page and its index row changed.
- Record 111 (added after this batch) sent its consent question to `com.uscreen/.LinkConsentReceiver`. With the new app ID that names the original UScreen or an old build, so the new app would never have been asked and every tablet would have looked like a pre-111 one. It now uses `APP_LINK_CONSENT_RECEIVER` (`com.harshp2008.uscreenpro/com.uscreen.LinkConsentReceiver`, `host/src/net/adb/mod.rs`), with a test (`the_question_goes_to_this_apps_receiver`) that fails if the short form comes back.
- A tree-wide search for other `com.uscreen/` component names and `pidof com.uscreen` found no more. The manifest declares no custom permission or provider authority, so the two apps can't collide on install.
- Checks after the port: `cargo fmt --all -- --check` clean (after `cargo fmt --all`, see record 128); `cargo test -p uscreen` 268 passed, 3 ignored; `cargo test -p uscreen-pro-gui` 13 passed; Android unit tests 73 passed; `assembleDebug` OK, `aapt2` shows `com.harshp2008.uscreenpro` with launch activity `com.uscreen.MainActivity`.


## Result

### What changed



### The tablet app has its own ID

In plain words: every Android app has an ID that the system uses to tell apps apart. UScreen Pro used the original's ID, `com.uscreen`. Two apps with the same ID can't be installed together, and Android treats a newer build of one as an update of the other.

Example: someone has the original UScreen on their tablet and tries UScreen Pro. Before: the install fails with a signature clash, or the wizard uninstalls their original app first. After: both apps sit side by side, and UScreen Pro's wizard only ever removes UScreen Pro.

Code:
- `android/app/build.gradle.kts`: `applicationId = "com.harshp2008.uscreenpro"`. The Kotlin `namespace` stays `com.uscreen`, so no source file moved.
- Because the ID and the namespace now differ, every component name that the laptop sends over adb is written out in full, e.g. `com.harshp2008.uscreenpro/com.uscreen.MainActivity`. A short form like `com.uscreen/.MainActivity` would point at the old app.
- Host: `APP_PACKAGE` and `APP_ACTIVITY` in `host/src/net/adb/mod.rs`, used by `net/adb/app.rs` (`pidof`, the idle check, `am start`), `net/installer.rs` (`dumpsys package`) and `cli/doctor/tablet.rs`.
- Desktop app: `APP_PACKAGE`, `APP_ACTIVITY`, `APP_IDENTIFY_RECEIVER`, `APP_REMOVE_ADMIN_RECEIVER`, `APP_ADMIN_RECEIVER` in `uscreen-pro-gui/src-tauri/src/adb/mod.rs`, used by `devices.rs`, `install.rs` and `intents.rs`.
- `build-all.sh`, the manifest comment and the adb examples in `IdentifyReceiver.kt` and `RemoveAdminReceiver.kt`.
- `uscreen doctor` now matches the installed package list exactly, and warns when `com.uscreen` is also installed, with the hint `adb uninstall com.uscreen` if it is an old UScreen Pro build.

What it costs: a tablet that has an old UScreen Pro build (`com.uscreen`) keeps it after the new one is installed. It has to be uninstalled once by hand. The wizard no longer removes `com.uscreen` itself, because that could be the original UScreen that someone wants to keep. Record 48 had the wizard remove `com.uscreen` first; that is replaced here.

Undo: set `applicationId` back to `"com.uscreen"` in `build.gradle.kts` and set both `APP_PACKAGE` constants back to `"com.uscreen"` and the component constants back to `com.uscreen/com.uscreen.…` (or `git revert` the commit).

### The update check can see alpha releases

In plain words: the app asks GitHub for the newest release and shows a notice if it is newer than the running version. It used GitHub's "latest release" address, which never returns a prerelease, so an alpha could never be offered. It also compared versions as plain numbers, so `1.3.0-alpha.1` could not be compared at all.

Example: you run `1.3.0-alpha.1` and `1.3.0-alpha.2` is published. Before: no notice, ever. After: the notice shows. Someone on a stable `1.3.0` is not offered `1.4.0-alpha.1`; they only see stable releases.

Code: `host/src/daemon/update.rs`. It now reads the list of releases (`/releases?per_page=30`), skips drafts, and picks the newest tag with semantic-version ordering (`1.3.0-alpha.1 < 1.3.0-alpha.2 < 1.3.0-alpha.10 < 1.3.0-beta.1 < 1.3.0`). A prerelease build sees prereleases; a stable build ignores them. Tags that aren't `X.Y.Z` or `X.Y.Z-something` are ignored. The public functions (`current_version`, `is_newer`, `latest_release_tag`, `RELEASES_PAGE`) keep their names, so the tray and `uscreen doctor` didn't change.

Undo: `git checkout exp/zero-copy-encode -- host/src/daemon/update.rs`.

### Links and package details

- `docs/troubleshooting.md` and `docs/benchmarks.md` now send people to `harshp2008/UScreen-Pro/issues`. The Discussions link was removed (that repo has no Discussions).
- Package maintainer in `packaging/deb/control` and `packaging/arch/PKGBUILD` is now Harsh, with his GitHub no-reply address. The PKGBUILD credits the original project in a comment.
- The deb, rpm and Arch descriptions said "KDE Wayland"; they now say "GNOME Wayland".
- `docs/assets/social-preview.svg` (and its PNG) now shows "UScreen Pro" and `github.com/harshp2008/UScreen-Pro`.
- Links that point at the original project on purpose were left: the credits in `README.md`, `LICENSE`, `CITATION.cff`, the website's landing page, the changelog entries before the split (the changelog already says those are upstream's), and the rows in `docs/compatibility.md` that quote upstream's issue reports.

Undo: `git revert` the commit, or edit the files back.

### The old GitHub Pages files are gone

`docs/index.html`, `docs/llms.txt`, `docs/sitemap.xml` and `docs/robots.txt` were upstream's old site. They described the original project, and nothing published them: the site is built from `website/` by `.github/workflows/docs.yml`. `scripts/update-release-metadata.sh`, `docs/development.md` and `docs/file-headers.md` no longer mention them. `CITATION.cff` got back its `date-released` line, which the release script expects.

Undo: `git checkout exp/zero-copy-encode -- docs/index.html docs/llms.txt docs/sitemap.xml docs/robots.txt scripts/update-release-metadata.sh`.

### Found, not changed

- Issues are turned off on harshp2008/UScreen-Pro (GitHub reports `has_issues: false`). The issue links above won't open until Issues are turned on in the repo's settings.
- The social preview image still says "22 ms median, measured". That is upstream's figure; record 107 measured about 75 ms laptop to tablet here. It should be replaced after the side-by-side test against the original.
- The packaging files and the release scripts still expect plain `X.Y.Z` versions and the package name `uscreen`. Prerelease versions and the `uscreen-pro` package name are batch 2.

### Sources

- Release roadmap (Claude Doc "UScreen Pro alpha release roadmap", 17 Dec 2026).
- Code: the files named above; `android/app/src/main/java/com/uscreen/ui/ConnectionScreen.kt` for the overlay link.
- Records 48 (wizard uninstall), 107 (latency baseline), 108 (upstream sync and links).


## Not verified

- The new APK has not been installed on a tablet, so the connection, the first-run overlay and `am start` with the full component name have not been seen working on the device.
- The update check has only been tested against made-up release lists; no release exists on the repo yet.

## Sources

- [`experiments_and_findings/127_alpha_prep_identity_and_updates.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/127_alpha_prep_identity_and_updates.md)
