---
title: "120 Guards for when the laptop's RAM or CPU fills up (research only)"
sidebar:
  order: 81
  label: "120 Guards for when the laptop's RAM or CPU fills up (resear"
---

Date: 18 December 2026, 18:36 to 18:45 IST. Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7
155H, 22 threads, 23.4 GB RAM, 8 GB swap file, swappiness 10, GNOME 46.2 Wayland, Ubuntu 24.04);
tablet SM-X616B (7.6 GB RAM). Branch `feat/tablet-sharpen` (record 119). No code or setting was
changed for this record: it is reading and measuring only.

| Field | Value |
| :-- | :-- |
| **ID** | 120 |
| **Date** | not recorded |
| **Build** | not recorded |
| **Verdict** | not recorded |
| **Raw results** | not recorded |

## What was tested

### What the owner asked (18 Dec, 18:05 IST)

"Let's try to make 24.04 as livable as possible... Assuming that your RAM doesn't fill up, so we
need to safeguard against that. And the same thing with the CPU." Earlier that day (17:01) he saw
"CPU usage and CPU and RAM usage is skyrocketed".

### Short answer

- **Nothing in UScreen reacts to memory or CPU pressure today.** The host never reads the kernel's
  pressure numbers (PSI, `/proc/pressure`). UScreen itself is small and flat (service about
  107 MB, peak 112 MB), so it is a victim of pressure, not the cause.
- **Ubuntu's own guard can kill the wrong thing.** systemd-oomd watches the whole user session
  (`user@example.com`) and, when more than 50 % of the time is spent waiting on memory for 20 s,
  kills one whole app group with SIGKILL. In systemd's source the memory-pressure victim is the
  group that reclaimed the most memory recently (`oomd_kill_by_pgscan_rate`). That can be Chrome
  (the tab or game he is using) or GNOME Shell itself, which ends the session.
- **The "protect this app" switch doesn't work for user apps.** `ManagedOOMPreference=avoid` is
  ignored for groups not owned by root, which every app in his session is (Ubuntu developers say
  so in the 2022 desktop oomd thread). `OOMScoreAdjust` only affects the kernel's last-resort
  killer, not systemd-oomd.
- **Memory protection needs one root step.** `MemoryLow=` (keep this much of an app's memory out of
  reclaim) only works if every parent group also has protection. His session's parent
  (`user@example.com`) has 0, so a protection set only on GNOME Shell does nothing until he adds
  one line as root.
- **CPU limits are heat, not cores.** The chip's thermal throttle count is 21 399 since today's
  boot (15:27). The CPU had spare cores (load 2.7 on 22 threads at 18:37); the slowdowns come
  from the chip slowing itself when hot (record 117) and from single-threaded redraws (record 118).


## Result

### Measurements (18:36 to 18:38 IST)

| What | Value |
|---|---|
| RAM | 18.9 of 23.4 GB used, 4.6 GB available, 2.9 GB in swap |
| Memory pressure (PSI) | some 0.00 / full 0.00 (avg10, avg60, avg300) |
| CPU pressure (PSI) | some 0.00 |
| Biggest memory users | one Chrome renderer 2.7 GB (still the same PID as at 18:01, when it was 2.6 GB), a Java process 1.7 GB, gortex 1.6 GB, a second Java process 1.0 GB, Claude desktop 0.9 GB |
| uscreen.service | 107 MB now, 112 MB peak; app.slice, CPUWeight 50, Nice 5, OOMScoreAdjust 300 (record 56, on purpose so GNOME survives first) |
| GNOME Shell | session.slice, oom_score_adj 100, no memory protection |
| systemd-oomd | watching `user@example.com`: kill at 50 % memory pressure for 20 s; no swap-based killing; no kills in the last 7 days |
| Kernel OOM killer | no kills in the last 7 days |
| cgroup mount | `memory_recursiveprot` on (protection can flow down from a parent) |
| Tablet app | 262 MB (114 MB of it graphics); about 145 % CPU of 800 %, of which the sharpen thread is about 28 % of one core |
| Tablet | 2.9 of 7.6 GB available, memory pressure 0 |

### Options



### A. Pressure watchdog inside UScreen (code, no root, can be undone with a setting)

Every 2 s the host reads `/proc/pressure/memory`, `/proc/pressure/cpu` and `MemAvailable`.

- **Memory getting tight** (for example "some" over 10 % for 10 s, or under 1.5 GB available):
  the tray shows a warning that names the three biggest apps by memory, so he can close one
  himself. Example: "Memory is nearly full. Chrome (tab) 2.7 GB, Java 1.7 GB, gortex 1.6 GB."
  UScreen also drops the tablet to 60 fps to give memory bandwidth and CPU back.
- **CPU starved** (CPU "some" over 40 % for 5 s) or **chip throttling** (throttle count rising
  fast): lower the tablet's fps a step at a time (90, 60, 45) instead of stuttering, and go back
  up after 30 s of calm.
- It never kills or closes anything; only he does that.

Drawback: a smoother but lower frame rate during pressure; needs testing with a memory hog
(`stress-ng --vm`) and a CPU hog in a test run.

### B. Protect GNOME Shell's memory (one root line, then a user setting)

He adds `MemoryLow=2G` to `user@example.com` (root drop-in in
`/etc/systemd/system/user@example.com/`), then a user drop-in gives `session.slice` and
`user@example.com` `MemoryLow=1G`. The kernel then takes memory from other apps
first, so the compositor stays responsive, and it reclaims less, so oomd is less likely to pick
it. Undo: delete the two drop-ins and reload.

Drawback: under real pressure the other apps (Chrome, the Java daemons) get squeezed harder.

### C. Lower oomd's trigger so it acts before the freeze (root)

The systemd-oomd manual suggests a lower limit, for example 40 %, for `user@$UID.service` (Ubuntu ships 50 %). Earlier action means a shorter freeze but
a kill sooner. Not recommended without B, because it still picks the victim by reclaim.

### D. zram (compressed RAM swap, root)

Ubuntu 24.04 doesn't turn it on by default. With 23 GB RAM it would add room cheaply, but swap use
is already small (2.9 GB) at swappiness 10. Low priority.

### E. CPU share (user setting)

Give `session.slice` (GNOME) a higher CPUWeight than `app.slice`, so heavy apps yield to the
compositor. UScreen is in `app.slice` with weight 50 on purpose (record 56); this would keep that.
Helps only when cores are actually busy, which today they weren't; the heat limit stays.

### Recommendation

A first (no root, his to judge, fully undoable), then B if a freeze still happens under pressure.
C and D only if both don't help. E is cheap but showed no need today.

### Sources

- systemd-oomd manual: https://www.man7.org/linux/man-pages/man8/systemd-oomd.8.html
- Ubuntu developers on oomd on the desktop (ManagedOOMPreference ignored for non-root groups,
  OOMScoreAdjust not used by oomd): https://lists.ubuntu.com/archives/ubuntu-devel/2022-June/042144.html
- Readings on the laptop: `free -m`, `/proc/pressure/*`, `oomctl`, `systemctl --user show`,
  `/sys/fs/cgroup/.../memory.low`, `journalctl -u systemd-oomd`, `journalctl -k`, thermal throttle
  counter; on the tablet `dumpsys meminfo`, `top -H`.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/120_ram_and_cpu_guards_research.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/120_ram_and_cpu_guards_research.md)
