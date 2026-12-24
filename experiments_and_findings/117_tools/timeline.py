#!/usr/bin/env python3
"""Record 117: join the window log, the 1 s sampler and the helper's 5 s stats into one timeline.
Usage: timeline.py winlog.txt samples.csv journal.txt"""
import re, sys, csv, collections

win = {}  # second -> (x, w)
cur = None
for line in open(sys.argv[1]):
    if line.startswith("=="):
        cur = line.split()[1][:8]
    elif cur and "google-chrome" in line:
        m = re.search(r"(\d+)x(\d+)@(-?\d+),(-?\d+)", line)
        if m:
            win[cur] = (int(m.group(3)), int(m.group(1)))

samp = {r["time"]: r for r in csv.DictReader(open(sys.argv[2]))}

grabs = {}
for line in open(sys.argv[3]):
    m = re.search(r"(\d\d:\d\d:\d\d) .*\[evdi-helper\] ([\d.]+) grabs/s", line)
    if m:
        grabs[m.group(1)] = float(m.group(2))
    m = re.search(r"(\d\d:\d\d:\d\d) .*\[evdi-helper\] stages: req→ready avg ([\d.]+)ms.*grab avg ([\d.]+)ms, conv avg ([\d.]+)ms, write avg ([\d.]+)ms", line)
    if m:
        grabs[m.group(1) + "s"] = m.groups()[1:]

def where(x, w):
    if x + w <= 1920: return "laptop"
    if x >= 1920: return "tablet"
    return f"both({100*(x+w-1920)//w}%tab)"

print("time      window            pkgC cpuMHz gpuMHz shellCPU shellGPU chromeCPU chromeGPU helperCPU helperVID | grabs/s req grab conv enc")
for t in sorted(set(samp) | set(grabs)):
    if len(t) != 8: continue
    s = samp.get(t)
    wx = win.get(t)
    g = grabs.get(t, "")
    st = grabs.get(t + "s", ("", "", "", ""))
    pos = where(*wx) if wx else ""
    if s:
        print(f"{t}  {pos:16} {s['pkg_c']:>4} {s['cpu_mhz']:>6} {s['gpu_mhz']:>6} {s['shell_cpu']:>8} {s['shell_render']:>8} "
              f"{s['chromegpu_cpu']:>9} {s['chromegpu_render']:>9} {s['helper_cpu']:>9} {s['helper_video']:>9} | {g} {' '.join(st)}")
