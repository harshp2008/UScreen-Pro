#!/usr/bin/env python3
"""Record 117 round 3: per-phase numbers for one run3.sh label.
For each phase (a 4 s move plus the 3 s after it, where the hitch lands):
  shell   = gnome-shell main thread, peak CPU % over any 0.5 s
  chrome  = Chrome GPU process, peak CPU % over any 0.5 s
  busy_s  = seconds with the shell main thread above 60 %
  wr_min  = fewest helper writes in any 0.5 s (tablet output; 0 means frozen)
  grabs   = helper grabs/s from the journal lines covering the phase (5 s lines)
Usage: phase3.py LABEL [LABEL ...]"""
import csv, re, sys, os, datetime as dt
base = os.path.expanduser("~/.local/share/uscreen-research/117/")
def ts(s): h, m, x = s.split(":"); return int(h) * 3600 + int(m) * 60 + float(x)
def tod(epoch):
    d = dt.datetime.fromtimestamp(epoch); return d.hour * 3600 + d.minute * 60 + d.second + d.microsecond / 1e6

for label in sys.argv[1:]:
    marks = [(ts(l.split()[0]), " ".join(l.split()[1:])) for l in open(base + f"marks-{label}.txt")]
    starts = [(t, n.replace(" start", "")) for t, n in marks if n.endswith("start")]
    F = [(tod(float(r["t"])), r) for r in csv.DictReader(open(base + f"fine-{label}.csv"))]
    J = []
    for line in open(base + f"journal-{label}.txt"):
        m = re.match(r"\w+ \d+ (\d+:\d+:\d+\.\d+)", line); g = re.search(r"([\d.]+) grabs/s", line)
        if m and g: J.append((ts(m.group(1)), float(g.group(1))))
    print(f"\n{label}")
    print(f"{'phase':12} {'shell%':>6} {'chrome%':>7} {'busy_s':>6} {'wr_min':>6} {'grabs':>12}")
    agg = {}
    for t0, name in starts:
        t1 = t0 + 7.0
        rows = [(t, r) for t, r in F if t0 <= t <= t1]
        def win(k, scale):  # values over 0.5 s windows (10 samples at 20 Hz)
            out = []
            for i in range(0, len(rows) - 10):
                (ta, a), (tb, b) = rows[i], rows[i + 10]
                out.append((float(b[k]) - float(a[k])) * scale / (tb - ta))
            return out
        sh = win("shell_main_cpu", 100); cg = win("cgpu_cpu", 100); wr = win("helper_wr", 0.5)
        # busy seconds: count of 1 s steps above 60 %
        busy = sum(1 for i in range(0, len(sh), 20) if sh[i] > 60)
        g = [v for t, v in J if t0 + 2 <= t <= t1 + 3]
        print(f"{name:12} {max(sh):6.0f} {max(cg):7.0f} {busy:6d} {min(wr):6.0f} {str(g):>12}")
        kind = name.split()[1]
        agg.setdefault(kind, []).append((max(sh), max(cg), busy, min(wr), min(g) if g else float("nan")))
    for kind, v in agg.items():
        n = len(v)
        print(f"  avg {kind:7} shell {sum(x[0] for x in v)/n:4.0f}  chrome {sum(x[1] for x in v)/n:4.0f}  "
              f"busy {sum(x[2] for x in v)/n:3.1f}  wr_min {sum(x[3] for x in v)/n:4.0f}  grabs_min {sum(x[4] for x in v)/n:5.1f}")
