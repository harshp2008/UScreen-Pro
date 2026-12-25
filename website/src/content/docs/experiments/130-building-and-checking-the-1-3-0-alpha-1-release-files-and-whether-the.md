---
title: "130 Building and checking the 1.3.0-alpha.1 release files, and whether the branch is safe..."
sidebar:
  order: 90
  label: "130 Building and checking the 1.3.0-alpha.1 release files, a"
---

**Date**: 2026-12-25, 03:00 to 04:45 IST
**Branch**: `alpha/batch2`
**Build**: release files built from a1b913c plus the changes committed as 4f659cb; the tablet test from 9d86f61
**Verdict**: PASS. 1.3.0-alpha.1 is published as a prerelease; the published `.deb` downloads and installs on a clean Ubuntu 24.04.

| Field | Value |
| :-- | :-- |
| **ID** | 130 |
| **Date** | 2026-12-25 (as written in the file) |
| **Build** | `a1b913c`, `4f659cb`, `9d86f61`, `8f63253` (as written in the file) |
| **Verdict** | PASS. 1.3.0-alpha.1 is published as a prerelease; the published .deb downloads and installs on a clean Ubuntu 24.04. |
| **Raw results** | not recorded |

## What was tested

Machine: Main laptop (HP, Intel Core Ultra 7 155H, 22 GB RAM, Intel Arc Graphics, Ubuntu 24.04, GNOME Shell 46.0 on Wayland). Tablet: Samsung Galaxy Tab S9 FE+ (SM-X616B), USB.

```text
$ uname -a
Linux user 7.0.0-56-generic #56~24.04.1-Ubuntu SMP PREEMPT_DYNAMIC Thu Dec 10 13:49:54 UTC 2 x86_64 x86_64 x86_64 GNU/Linux
$ lscpu | head
Architecture: x86_64; CPU(s): 22; Vendor ID: GenuineIntel; Model name: Intel(R) Core(TM) Ultra 7 155H
$ free -h
Mem: 22Gi total, 15Gi used; Swap: 8.0Gi, 7.7Gi used
$ lspci | grep -i vga
00:02.0 VGA compatible controller: Intel Corporation Meteor Lake-P [Intel Arc Graphics] (rev 08)
```

### Faults in the release scripts, found by running them

| Fault | What it would have done | Fix |
| :--- | :--- | :--- |
| They needed a `distrobox` container that does not exist here | nothing could be released | Docker, with the two build machines described in `scripts/release-container.Dockerfile` |
| The capture helper was compiled without the X11 libraries it includes | the build fails | link them |
| The helper's built-in encoder was left out (`-DUSCREEN_NO_HELPER_ENCODE`) | **a release with about twice the lag of the build tested on the tablet** (record 107: 76 to 88 ms without it, 34 to 37 ms with it) | ship two helpers; the one with the encoder, compiled on Ubuntu 24.04, is used wherever its libraries load |
| Debian 12 as the build machine | programs need glibc 2.36, though the docs promise Ubuntu 22.04 (2.35) | build on Ubuntu 22.04 |
| `build-packages.sh` did not quote a path, which here has a space | the packages fail; an unquoted `rm -rf` sat on the next lines | quote nothing that can hold a space: `rpmbuild`'s tree is made inside the container |
| The release app's signing key did not exist | no signed app | made once: `~/.config/uscreen-pro-android/` |

**The signing key matters.** Every later release must be signed with it, or people cannot update the tablet app in place. Back up that folder.

Undo: revert 4f659cb.

### Installing the files, in clean containers

| File | Where | Result |
| :--- | :--- | :--- |
| `.deb` | Ubuntu 24.04 | installs, all libraries found, takes the helper with the encoder, removes cleanly |
| `.deb` | Ubuntu 22.04, Debian 12 | the same, with the portable helper |
| `.rpm` | Fedora 41 with RPM Fusion | installs, all libraries found, portable helper |
| tarball | Ubuntu 24.04, `scripts/install.sh` | takes the helper with the encoder; the portable one when `libavcodec` is taken away |
| `PKGBUILD` | Arch (FFmpeg 9.1), after the tag existed | builds, installs, stamp `8f63253`, APK identical to the release's, removes cleanly |

The installer's own tests: 60 passed, 0 failed.

### The Arch package was broken, found before publishing

The recipe downloads the release tag, so it could not be built until the tag existed. Read then, it had two faults:

- it installed **no tablet app**, so the daemon would have had nothing to put on the tablet;
- the tag's source archive has no git, so it would have stamped itself `1.3.0-alpha.1` while the released app carries `8f63253`. The two compare these stamps, and the tablet would have shown a version mismatch.

Fix: the recipe downloads the release's APK (checksum pinned), installs it at `/usr/share/uscreen/app-debug.apk`, and builds with `_commit` as its stamp; `packaging/build-packages.sh` fills in both. For the container test the APK was put next to the recipe, because a draft release cannot be downloaded from.

The `PKGBUILD.tar.gz` on the 1.3.0-alpha.1 release therefore comes from the commit after the tag; the tag did not move and the other five files are built from it. Undo: revert that commit and upload the old archive.

### The release app on the tablet

The release app is minified and signed with the new key, so it cannot replace the development build on the tablet without uninstalling it, and it had never run on hardware. For the test only, app and daemon were built with the package name `com.uscreen` (free since the old app was removed, record 129), installed beside the other, then uninstalled; the edit was not committed.

| Check | Result |
| :--- | :--- |
| Connects, picture, hardware decoder, sharpening | PASS (2560x1600, 403 frames in 6 s) |
| Settings screen; switching to Touchpad and back | PASS |
| Touch: tap and drag arrive on the laptop | PASS |
| Pen (mouse mode): clicks and drag at the right places | PASS |
| Crash log | empty |

Not repeated with it: the pen as a pressure tablet, the first-run note, Wi-Fi.

Seen once: with a `scrcpy` virtual screen open on the tablet and focused, `am start` opened the app on that screen instead of the tablet's own. UScreen's daemon starts the app the same way. Not changed.

### Is `alpha/batch2` safe to merge into `main`?

**Yes, with nothing left out.**

- `main` is this branch's 9f09c2d (record 107, squash-merged as #11) plus one test fix that the branch also has. It was recorded as merged with its tree unchanged, so the pull request has no conflicts.
- The program code added up to ebddb6b (records 108 to 126) is what Harsh has been running (686a829). Records 120 to 122, 125 and 126 are research: nothing of the native GNOME virtual screen is in the program. The memory watchdog only warns. The Dynamic pen style is marked experimental.
- This run's changes (records 127 to 130) were tested as written in those records.
- Not included: another task's uncommitted pen work in the main checkout.

The merge is a squash (the repository requires a linear history), so it is undone with `git revert <the squash commit>`.

### Publishing

| Step | Result |
| :--- | :--- |
| Pull request #12, all checks green (the docs check failed once: two `<...>` placeholders in doc comments were read as HTML; fixed) | squash-merged as 8f63253 |
| Tag `v1.3.0-alpha.1` on 8f63253 | the "Protect release tags" rule was switched off for the one push, as `docs/development.md` says, and is active again |
| `DRAFT=1 scripts/publish-release.sh`, all five files and `SHA256SUMS` downloaded back | checksums OK, stamp `8f63253`, APK signed `CN=UScreen Pro` |
| Published as a prerelease; every file fetched without signing in | PASS |
| Published `.deb` downloaded and installed in a clean `ubuntu:24.04` container | PASS |
| Published `PKGBUILD` in a clean `archlinux` container, sources fetched from their real addresses | PASS (APK checksum) |

To withdraw the release: `gh release edit v1.3.0-alpha.1 --draft=true`. To undo the merge: `git revert 8f63253`.

Also corrected afterwards: `docs/installation.md` said `makepkg -si` fetches `evdi-dkms` from the AUR (it cannot), and linked to `releases/latest`, which skips prereleases.

### After publishing: the laptop ran out of memory (11:27 to 11:31 IST)

The kernel and `systemd-oomd` killed browser, editor and other processes, and this session's terminal. No build or measurement of this run was going on (the last ended before 05:00; `QUIET` was 0), so no figure in records 128 to 130 is affected.

| What | Result |
| :--- | :--- |
| Memory watchdog (record 124), 11:27:32 | warned: 632 MB available; biggest `gortex` 2.4 GB, `python` 2.4 GB, `claude` 1.0 GB. No UScreen process among them |
| UScreen | lost a process to the OOM killer at 11:31:05 (it is set to go first, `OOMScoreAdjust=300`), stopped (`OOMPolicy=stop`) and was started again at 11:31:34 |
| After the restart, checked 11:36 | same build `8f63253`; guard healthy, no strikes; tablet connected, app in front, no crashes, 342 video frames in 5 s; laptop screen still primary |

**Found then: unanswered Wi-Fi connects pile up.** 21 to 22 `adb connect` processes, about 160 MB together, steady over 200 s, all children of the daemon, all to a tablet address that does not answer. `adb_connect_ok` in `host/src/net/pairing.rs` stops waiting after 5 s but does not set `kill_on_drop`, so each process lives until the network gives up, about 130 s. It did not cause the memory shortage. **Not fixed**: the change is one line (`.kill_on_drop(true)`), and it needs a test on Wi-Fi and a new release.

### A second shortage, 11:42 to 11:45, and the desktop went down

| Time | What the logs show |
| :--- | :--- |
| 11:41:57 | the OOM killer takes a process of `uscreen.service` |
| 11:42:17 | the capture helper is gone and the virtual screen with it (kernel: `evdi` card0 disconnected) |
| 11:42:18 | UScreen's guard: compositor probe stalled |
| 11:42:33 and 11:42:54 | UScreen is started again (killed once more in between) |
| 11:42:55 on | the new daemon finds GNOME not answering; the guard waits and creates no screen |
| 11:42:56 | GNOME Shell logs two failed monitor assertions (`logical_monitor != NULL`) |
| 11:43:49 | a command from another session, not this one, runs `swapoff -a` with swap in use, then installs zram |
| 11:44:04 | GNOME Shell crashes: "Received an X Window System error", signal 5 |
| 11:45:42 | the session is over; the laptop is at the login screen |

**Did UScreen take part?** Its screen vanished abruptly and GNOME stalled a second later, so it may have. The laptop was out of memory at the same moment, and `swapoff` came on top, so the logs cannot separate them. The table is what the logs show happened during the failure. It is not a test result, of the guard or of anything else.

**INVALID** (taken after 11:42, during the failure): the check at 11:47, after the login, which read guard `display_up`, no strikes and 396 video frames on the tablet in 5 s. Whether the tablet screen comes back by itself after such a failure is **not verified**.

**Open question, not changed**: `OOMScoreAdjust=300` makes UScreen go first so that the desktop survives, but that also removes a monitor abruptly at the worst moment. Protecting the helper alone, or the whole service, is a choice with its own risk and needs a test.

### Paused, 11:48 IST

Harsh paused the run: the laptop had run out of memory (11:27, 11:42, 11:44), GNOME Shell had crashed, and the tablet was reported dead. No measurement or test was running. Since then the tablet has not been touched and nothing has been restarted or installed. Nothing resumes until the tablet is reported back.

| Result | Taken | Stands? |
| :--- | :--- | :--- |
| Everything in records 128 and 129, and the release checks above | 24 to 25 December, before 05:00 | yes |
| 342 video frames after the first restart | 11:36:59 | yes |
| 21 to 22 `adb connect` processes over 200 s | ended 11:40:45 | yes |
| The check after the login | 11:47 | **INVALID** |

### Found, not changed

- The `.rpm` and the Arch package have not been run with a tablet.
- The installer asks for `sudo` even when told to skip the system part.

### Done, to do, bugs

**Done**: steps 1 to 6.

**To do**: nothing for this release. Next: the items under "Not verified" and the open bugs.

**Open bugs**: the tablet stays on the software decoder after a fallback; unanswered `adb connect` processes pile up to about 22 (cause found, above); the desktop stalled twice when one daemon replaced another (record 129); after a safety trip and a restart the tablet has no picture until `uscreen reset-guard`; a killed capture helper removes the screen abruptly, and GNOME stalled right after (once, above).

### Sources

- `scripts/build-release.sh`, `scripts/release-container.Dockerfile`, `packaging/`
- Records 107 (helper encoder), 127, 128, 129


## Result

not recorded as a separate section; see What was tested.

## Not verified

- Any computer but this one with a tablet; openSUSE; the Arch package with a tablet.
- That the signing key survives a reinstall of this laptop (it is a file; back it up).

## Sources

- [`experiments_and_findings/130_release_1.3.0-alpha.1.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/130_release_1.3.0-alpha.1.md)
