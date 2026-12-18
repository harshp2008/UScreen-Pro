#!/usr/bin/env python3
"""Record 117: peaks (0.5 s windows) per drag phase from gpuprobe.py output.
Usage: gpuphase.py LABEL GPU_CSV"""
import csv, os, sys, datetime as dt
base = os.path.expanduser("~/.local/share/uscreen-research/117/")
label, fn = sys.argv[1], sys.argv[2]
def ts(s): h, m, x = s.split(":"); return int(h) * 3600 + int(m) * 60 + float(x)
def tod(e):
    d = dt.datetime.fromtimestamp(e); return d.hour * 3600 + d.minute * 60 + d.second + d.microsecond / 1e6
marks = [(ts(l.split()[0]), " ".join(l.split()[1:])) for l in open(base + f"marks-{label}.txt")]
starts = [(t, n.replace(" start", "")) for t, n in marks if n.endswith("start")]
R = []
for r in csv.DictReader(open(base + fn)):
    ct = {k: float(v) for k, v in (x.split(":") for x in r["cgpu_threads"].split(";") if x)}
    R.append((tod(float(r["t"])), float(r["shell_gpu_ns"]), float(r["cgpu_gpu_ns"]),
              float(r["shell_main_cpu"]), float(r["shell_other_cpu"]), ct))
print(f"{'phase':12} {'shellGPU%':>9} {'chromeGPU%':>10} {'shellMain%':>10} {'shellOther%':>11} {'chromeTopThread%':>16}")
for t0, name in starts:
    rows = [x for x in R if t0 <= x[0] <= t0 + 7]
    pk = [0] * 5
    for i in range(len(rows) - 8):
        a, b = rows[i], rows[i + 8]; dtm = b[0] - a[0]
        vals = [(b[1] - a[1]) / 1e9 / dtm * 100, (b[2] - a[2]) / 1e9 / dtm * 100,
                (b[3] - a[3]) / dtm * 100, (b[4] - a[4]) / dtm * 100,
                max((b[5].get(k, 0) - v) for k, v in a[5].items()) / dtm * 100]
        pk = [max(p, v) for p, v in zip(pk, vals)]
    print(f"{name:12} {pk[0]:9.0f} {pk[1]:10.0f} {pk[2]:10.0f} {pk[3]:11.0f} {pk[4]:16.0f}")
