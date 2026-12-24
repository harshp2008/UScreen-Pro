#!/usr/bin/env python3
# Record 117: average the 1 s sampler, the 0.2 s throttle log and the helper's
# 5 s journal stats over each phase of a movetest run.
import os
import csv, re, sys, datetime as dt
label = sys.argv[1]
base = os.path.expanduser("~/.local/share/uscreen-research/117/")
def ts(s): h, m, x = s.split(":"); return int(h) * 3600 + int(m) * 60 + float(x)
marks = [(ts(l.split()[0]), " ".join(l.split()[1:])) for l in open(base + f"marks-{label}.txt")]
phases = []
for (t0, n0), (t1, n1) in zip(marks, marks[1:]):
    name = n0.replace(" start", " move") if n0.endswith("start") else n0.replace(" end", " hold after")
    phases.append((name, t0, t1))
S = list(csv.DictReader(open(base + "samples-1642.csv")))
F = list(csv.DictReader(open(base + "fast-1652.csv")))
J = []
cur = None
for line in open(base + (sys.argv[2] if len(sys.argv) > 2 else "journal-move2.txt")):
    m = re.match(r"\w+ \d+ (\d+:\d+:\d+\.\d+)", line)
    if not m: continue
    t = ts(m.group(1))
    g = re.search(r"([\d.]+) grabs/s", line)
    if g: cur = {"t": t, "grabs": float(g.group(1))}; J.append(cur)
    s = re.search(r"req→ready avg ([\d.]+)ms.*grab avg ([\d.]+)ms, conv avg ([\d.]+)ms", line)
    if s and cur: cur.update(rr=float(s.group(1)), grab=float(s.group(2)), conv=float(s.group(3)))
    e = re.search(r"encode: (\d+) frames, avg ([\d.]+)ms", line)
    if e and cur: cur.update(enc=float(e.group(2)), frames=int(e.group(1)))
def avg(rows, k):
    v = [float(r[k]) for r in rows if r.get(k) not in (None, "")]
    return sum(v) / len(v) if v else float("nan")
print(f"{'phase':22} shell% chromeGPU% cr_render% helper% hl_video% avgMHz thr_ms/s | grabs/s rr_ms conv_ms enc_ms")
for name, t0, t1 in phases:
    s = [r for r in S if t0 <= ts(r["time"]) < t1]
    f = [r for r in F if t0 <= ts(r["t"]) < t1]
    j = [r for r in J if t0 + 2 <= r["t"] <= t1 + 3]  # stats cover the 5 s before each line
    thr = (int(f[-1]["pkg_thr_ms"]) - int(f[0]["pkg_thr_ms"])) / (t1 - t0) if len(f) > 1 else float("nan")
    print(f"{name:22} {avg(s,'shell_cpu'):6.0f} {avg(s,'chromegpu_cpu'):10.0f} {avg(s,'chromegpu_render'):10.0f} "
          f"{avg(s,'helper_cpu'):7.0f} {avg(s,'helper_video'):9.0f} {avg(f,'avg_mhz'):6.0f} {thr:8.0f} | "
          f"{avg(j,'grabs'):7.1f} {avg(j,'rr'):5.1f} {avg(j,'conv'):7.1f} {avg(j,'enc'):6.1f}")
