---
title: "136 Resuming after the crash, and the software encoder the release saved by itself"
sidebar:
  order: 91
  label: "136 Resuming after the crash, and the software encoder the r"
---

**Date**: 2026-12-26, from 18:25 IST
**Branch**: `docs/record-136-resume`
**Build**: the live install, `8f63253` (release 1.3.0-alpha.1), not changed
**Verdict**: the release saves the software encoder into the config if it starts while nobody is logged in. Found in the logs of 25 December; not fixed.

| Field | Value |
| :-- | :-- |
| **ID** | 136 |
| **Date** | 2026-12-26 (as written in the file) |
| **Build** | `8f63253` (as written in the file) |
| **Verdict** | the release saves the software encoder into the config if it starts while nobody is logged in. |
| **Raw results** | not recorded |

## What was tested

Machine: Main laptop (HP, Intel Core Ultra 7 155H, 22 GB RAM, Intel Arc Graphics, Ubuntu 24.04, GNOME Shell 46.0 on Wayland). Tablet: Samsung Galaxy Tab S9 FE+ (SM-X616B), USB.

```text
$ uname -a
Linux user 7.0.0-56-generic #56~24.04.1-Ubuntu SMP PREEMPT_DYNAMIC Thu Dec 10 13:49:54 UTC 2 x86_64 x86_64 x86_64 GNU/Linux
$ lscpu | head
Architecture: x86_64; CPU(s): 22; Vendor ID: GenuineIntel; Model name: Intel(R) Core(TM) Ultra 7 155H
$ free -h
Mem: 22Gi total, 9.9Gi used, 12Gi available; Swap: 15Gi, 2.3Gi used
$ lspci | grep -i vga
00:02.0 VGA compatible controller: Intel Corporation Meteor Lake-P [Intel Arc Graphics] (rev 08)
```

### Encoder and decoder since the pause

**Encoder**: `h264_vaapi`. The config was changed back from `libx264` on 25 December at 21:01 at Harsh's request (backup `config.toml.bak-20261225-encoder`).

| Daemon start | Encoder |
| :--- | :--- |
| 24 to 25 December, the release run (records 128 to 130) | `h264_vaapi` |
| 25 December 11:31:35 and 11:42:55 | `h264_vaapi` |
| 25 December 11:45:58, until 21:00 | **`libx264`** |
| 25 December 21:00:57 and 26 December 13:43:22 | `h264_vaapi` |

**Decoder**: a separate run on 26 December worked on the tablet's hardware decoder failures (record 135, pull request #20, a draft). Its fixes are **not installed**: the live build is still `8f63253`. It found the chip slowing over a session of 6 to 10 hours with either encoder, so the encoder change is not the cause; the cause is open.

### Found: a start with nobody logged in replaces the chosen encoder for good

What the log shows for 25 December:

| Time | Event |
| :--- | :--- |
| 11:45:42 | GNOME has crashed; the session is removed and the login screen's session starts |
| 11:45:54 | the daemon starts; `h264_vaapi failed a test frame (No VA display found for device /dev/dri/renderD128.)`, and again 3 s later |
| 11:45:58 | `Saved encoder = libx264 to the config` |
| 11:46:48 | Harsh logs in; the daemon carries on with `libx264` |
| 21:00:57 | first start with `h264_vaapi` again, after Harsh asked for it |

**Cause**: this user is not in the `render` group. Access to `/dev/dri/renderD128` comes from an access-list entry that belongs to whoever is at the screen, so at the login screen the daemon cannot open the GPU. `host/src/daemon/mod.rs` (around line 89) then writes the fallback into the config. The 3 s retry in `host/src/capture/encoders.rs` was made for a GPU that is slow to wake, and does not cover this.

**What it means**: after any logout or desktop crash that restarts the daemon, UScreen encodes in software, silently, until someone changes the setting back. The step from "no session" to "no VA display" is inferred from the permissions; it was not reproduced, which needs a logout.

**Not fixed**. The likely fix is not to save a fallback when the GPU device cannot be opened at all, and to probe again once a session exists. Pull request #14 edits the same lines and still saves it, so the two have to be combined.

### Redoing what was marked invalid

One result in record 130 was marked invalid: the check at 11:47 on 25 December. It was taken during the failure, and, as found above, on `libx264`.

**Not yet redone**: the tablet was not connected to the laptop at 18:27 (last USB event: disconnect at 14:58).

### Done, to do, bugs

**Done**: the steps of record 130; this finding.

**To do**: redo the 11:47 reading when the tablet is connected.

**Open bugs**: the fallback encoder is saved at the login screen (above); unanswered `adb connect` processes pile up (record 130); the hardware decoder slows over a long session (record 135); a killed capture helper removes the screen abruptly (record 130).

### Sources

- `journalctl --user -u uscreen`, 25 and 26 December
- `host/src/capture/encoders.rs`, `host/src/daemon/mod.rs`
- Records 130 and 135


## Result

not recorded as a separate section; see What was tested.

## Not verified

- That the tablet screen comes back by itself after a desktop crash and login: it cannot be repeated without logging Harsh out.

## Sources

- [`experiments_and_findings/136_resume_after_the_crash_and_the_saved_software_encoder.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/136_resume_after_the_crash_and_the_saved_software_encoder.md)
