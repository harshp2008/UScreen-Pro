#!/usr/bin/env python3
"""Record 117: once a second, log CPU clock, package temperature, GPU clock and how busy the
GPU engines are per process (gnome-shell, Chrome's GPU process, evdi_helper), plus CPU use.
Read-only: it only reads /proc and /sys. Usage: sampler.py SECONDS OUT.csv"""
import glob, os, sys, time

secs = int(sys.argv[1]); out = sys.argv[2]
HZ = os.sysconf("SC_CLK_TCK")

def pids():
    found = {}
    for p in glob.glob("/proc/[0-9]*"):
        try:
            cmd = open(p + "/cmdline", "rb").read().split(b"\0")
        except OSError:
            continue
        if not cmd or not cmd[0]:
            continue
        joined = b" ".join(cmd)
        # Chrome rewrites its argv into one string with spaces, so split on spaces too.
        exe = os.path.basename(joined.split()[0].decode(errors="replace"))
        if exe == "gnome-shell":
            found["shell"] = p
        elif exe == "evdi_helper":
            found["helper"] = p
        elif exe == "chrome" and b"--type=gpu-process" in joined:
            found["chromegpu"] = p
        elif exe == "Xwayland":
            found["xwayland"] = p
    return found

def engines(p):
    seen = {}
    for f in glob.glob(p + "/fdinfo/*"):
        try:
            txt = open(f).read()
        except OSError:
            continue
        if "drm-engine-render" not in txt:
            continue
        d = dict(l.split(":\t", 1) for l in txt.splitlines() if ":\t" in l)
        cid = d.get("drm-client-id")
        if cid in seen:
            continue
        seen[cid] = (int(d.get("drm-engine-render", "0 ns").split()[0]),
                     int(d.get("drm-engine-video", "0 ns").split()[0]))
    r = sum(v[0] for v in seen.values()); v = sum(v[1] for v in seen.values())
    return r, v

def cpu_ticks(p):
    try:
        f = open(p + "/stat").read().rsplit(")", 1)[1].split()
        return int(f[11]) + int(f[12])
    except (OSError, IndexError):
        return 0

def mhz():
    vals = [int(open(f).read()) for f in glob.glob("/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq")]
    return sum(vals) / len(vals) / 1000 if vals else 0

def pkg_temp():
    for z in glob.glob("/sys/class/thermal/thermal_zone*"):
        try:
            if open(z + "/type").read().strip() == "x86_pkg_temp":
                return int(open(z + "/temp").read()) / 1000
        except OSError:
            pass
    return 0

def gpu_mhz():
    try:
        return int(open("/sys/class/drm/card1/gt/gt0/rps_cur_freq_mhz").read())
    except OSError:
        try:
            return int(open("/sys/class/drm/card1/gt_cur_freq_mhz").read())
        except OSError:
            return 0

names = ["shell", "chromegpu", "helper", "xwayland"]
with open(out, "w") as fh:
    fh.write("time,cpu_mhz,pkg_c,gpu_mhz," + ",".join(f"{n}_cpu,{n}_render,{n}_video" for n in names) + "\n")
    prev = None; ps = pids(); last_scan = time.time()
    t_end = time.time() + secs
    while time.time() < t_end:
        if time.time() - last_scan > 10:
            ps = pids(); last_scan = time.time()
        now = time.time()
        cur = {n: (cpu_ticks(ps[n]),) + engines(ps[n]) if n in ps else (0, 0, 0) for n in names}
        if prev:
            dt = now - prev[0]
            cols = []
            for n in names:
                c0, r0, v0 = prev[1][n]; c1, r1, v1 = cur[n]
                cols += [f"{max(0,c1-c0)/HZ/dt*100:.0f}", f"{max(0,r1-r0)/1e9/dt*100:.0f}", f"{max(0,v1-v0)/1e9/dt*100:.0f}"]
            fh.write(time.strftime("%H:%M:%S") + f",{mhz():.0f},{pkg_temp():.0f},{gpu_mhz()}," + ",".join(cols) + "\n")
            fh.flush()
        prev = (now, cur)
        time.sleep(1)
