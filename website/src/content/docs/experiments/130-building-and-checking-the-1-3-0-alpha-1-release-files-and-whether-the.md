---
title: "130 Building and checking the 1.3.0-alpha.1 release files, and whether the branch is safe..."
sidebar:
  order: 90
  label: "130 Building and checking the 1.3.0-alpha.1 release files, a"
---

**Date**: 2026-12-25, 03:00 to 04:15 IST
**Branch**: `alpha/batch2`
**Build**: release files built from a1b913c plus the changes committed as 4f659cb; the tablet test from 9d86f61
**Verdict**: The release files build, install and run as far as they were tested. Safe to merge. Publishing comes after this record; its outcome is on the release page.

| Field | Value |
| :-- | :-- |
| **ID** | 130 |
| **Date** | 2026-12-25 (as written in the file) |
| **Build** | `a1b913c`, `4f659cb`, `9d86f61` (as written in the file) |
| **Verdict** | The release files build, install and run as far as they were tested. |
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
| `PKGBUILD` | | **not built**: it downloads the release tag, which did not exist yet |

The installer's own tests: 60 passed, 0 failed.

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

### Found, not changed

- The `.rpm` and the Arch package have not been run with a tablet.
- The installer asks for `sudo` even when told to skip the system part.

### Done, to do, bugs

**Done**: steps 1 to 5, and the release files of step 6.

**To do**: push, pull request, merge, tag, publish, check the published `.deb`.

**Open bugs**: the tablet stays on the software decoder after a fallback; the daemon keeps trying `adb connect` to an unreachable Wi-Fi address; the desktop stalled twice when one daemon replaced another (record 129); after a safety trip and a restart the tablet has no picture until `uscreen reset-guard`.

### Sources

- `scripts/build-release.sh`, `scripts/release-container.Dockerfile`, `packaging/`
- Records 107 (helper encoder), 127, 128, 129


## Result

not recorded as a separate section; see What was tested.

## Not verified

- Any computer but this one with a tablet; openSUSE; the Arch package.
- That the signing key survives a reinstall of this laptop (it is a file; back it up).

## Sources

- [`experiments_and_findings/130_release_1.3.0-alpha.1.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/130_release_1.3.0-alpha.1.md)
