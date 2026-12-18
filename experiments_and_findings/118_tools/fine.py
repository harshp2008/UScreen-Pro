#!/usr/bin/env python3
"""Record 117: 20 Hz probe. Counts the helper's write calls (one burst per frame
sent to the daemon), gnome-shell main-thread CPU and the Chrome GPU process CPU.
Usage: fine.py <secs> <out.csv>"""
import os, sys, time
secs, out = float(sys.argv[1]), sys.argv[2]
import subprocess
HELPER = int(subprocess.run(["pgrep", "-x", "evdi_helper"], capture_output=True, text=True).stdout.split()[0])
SHELL, CGPU = 6613, 209619
TCK = os.sysconf("SC_CLK_TCK")
def io(pid):
    d = {}
    for l in open(f"/proc/{pid}/io"):
        k, v = l.split(":"); d[k] = int(v)
    return d
def cpu(path):
    f = open(path).read().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / TCK
with open(out, "w") as fh:
    fh.write("t,helper_wr,helper_wchar,shell_main_cpu,shell_all_cpu,cgpu_cpu\n")
    end = time.time() + secs
    while time.time() < end:
        a = io(HELPER)
        fh.write(f"{time.time():.3f},{a['syscw']},{a['wchar']},{cpu(f'/proc/{SHELL}/task/{SHELL}/stat'):.2f},"
                 f"{cpu(f'/proc/{SHELL}/stat'):.2f},{cpu(f'/proc/{CGPU}/stat'):.2f}\n")
        time.sleep(0.05)
