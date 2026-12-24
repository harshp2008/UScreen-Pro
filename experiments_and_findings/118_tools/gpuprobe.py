#!/usr/bin/env python3
"""Record 117: is the drag hitch CPU-bound or GPU-bound? 20 Hz probe of
 - GPU render-engine busy time (ns) for gnome-shell and the Chrome GPU process,
   from /proc/<pid>/fdinfo (i915 drm-engine-render, one count per drm-client-id)
 - CPU of gnome-shell's main thread, all its other threads, and Chrome GPU's
   busiest thread.
Usage: gpuprobe.py <secs> <out.csv>"""
import os, sys, time
secs, out = float(sys.argv[1]), sys.argv[2]
SHELL, CGPU = 6613, 209619
TCK = os.sysconf("SC_CLK_TCK")

def gpu_ns(pid):
    seen, total = set(), 0
    d = f"/proc/{pid}/fdinfo"
    for fd in os.listdir(d):
        try:
            txt = open(f"{d}/{fd}").read()
        except OSError:
            continue
        if "drm-engine-render" not in txt:
            continue
        cid = ns = None
        for l in txt.splitlines():
            if l.startswith("drm-client-id:"): cid = l.split()[1]
            if l.startswith("drm-engine-render:"): ns = int(l.split()[1])
        if cid not in seen and ns is not None:
            seen.add(cid); total += ns
    return total

def threads(pid):
    r = {}
    for tid in os.listdir(f"/proc/{pid}/task"):
        try:
            f = open(f"/proc/{pid}/task/{tid}/stat").read().rsplit(")", 1)[1].split()
            r[int(tid)] = (int(f[11]) + int(f[12])) / TCK
        except OSError:
            pass
    return r

with open(out, "w") as o:
    o.write("t,shell_gpu_ns,cgpu_gpu_ns,shell_main_cpu,shell_other_cpu,cgpu_threads\n")
    end = time.time() + secs
    while time.time() < end:
        st = threads(SHELL); ct = threads(CGPU)
        main = st.get(SHELL, 0.0); other = sum(v for k, v in st.items() if k != SHELL)
        cts = ";".join(f"{k}:{v:.2f}" for k, v in ct.items())
        o.write(f"{time.time():.3f},{gpu_ns(SHELL)},{gpu_ns(CGPU)},{main:.2f},{other:.2f},{cts}\n")
        time.sleep(0.05)
