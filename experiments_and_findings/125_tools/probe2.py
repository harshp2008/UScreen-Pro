#!/usr/bin/env python3
"""Record 125: why did GNOME's virtual monitor (RecordVirtual) give 40-47 fps instead of 60?

Like record 124's probe, but the content is a moving test picture (mpv testsrc2 at 120 fps)
played full screen on the virtual monitor itself, so every repaint has new pixels and no
pointer injection is involved. Prints frame rate, a histogram of gaps between frames,
gnome-shell CPU and CPU throttle events per phase.

Usage: probe2.py WIDTH HEIGHT MAX_FPS SECONDS [dmabuf]
MAX_FPS is what the receiver asks for; GNOME 46 also uses it as the monitor's refresh rate
(meta-screen-cast-virtual-stream-src.c, create_virtual_monitor). Nothing in UScreen changes."""
import os, re, subprocess, sys, time
import gi
gi.require_version("Gst", "1.0")
from gi.repository import Gio, GLib, Gst

W, H, FPS, SECS = (int(v) for v in sys.argv[1:5])
DMABUF = len(sys.argv) > 5 and sys.argv[5] == "dmabuf"
Gst.init(None)
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
ctx = GLib.MainContext.default()

def call(dest, path, iface, method, sig, args, ret):
    v = bus.call_sync(dest, path, iface, method, GLib.Variant(sig, args) if sig else None,
                      GLib.VariantType(ret) if ret else None, Gio.DBusCallFlags.NONE, 10000, None)
    return v.unpack() if v else None

HZ = os.sysconf("SC_CLK_TCK")
pid0 = int(subprocess.check_output(["pgrep", "-x", "gnome-shell"]).split()[0])
def cpu_ticks():
    f = open(f"/proc/{pid0}/stat").read().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])
def throttles():
    return int(open("/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count").read())

SC = "org.gnome.Mutter.ScreenCast"
sc_path, = call(SC, "/org/gnome/Mutter/ScreenCast", SC, "CreateSession", "(a{sv})", ({},), "(o)")
st_path, = call(SC, sc_path, SC + ".Session", "RecordVirtual", "(a{sv})",
                ({"cursor-mode": GLib.Variant("u", 1)},), "(o)")
node = {}
bus.signal_subscribe(SC, SC + ".Stream", "PipeWireStreamAdded", st_path, None,
                     Gio.DBusSignalFlags.NONE,
                     lambda *a: node.setdefault("id", a[5].unpack()[0]), None)
call(SC, sc_path, SC + ".Session", "Start", None, None, None)
t_end = time.time() + 10
while "id" not in node and time.time() < t_end:
    ctx.iteration(False); time.sleep(0.01)
if "id" not in node:
    print("no PipeWire stream"); sys.exit(2)

mem = "(memory:DMABuf)" if DMABUF else ""
stamps = []
pipe = Gst.parse_launch(
    f"pipewiresrc path={node['id']} do-timestamp=true ! "
    f"video/x-raw{mem},width={W},height={H},max-framerate={FPS}/1 ! "
    f"fakesink name=sink signal-handoffs=true sync=false")
pipe.get_by_name("sink").connect("handoff", lambda *_: stamps.append(time.monotonic()))
pipe.set_state(Gst.State.PLAYING)
for _ in range(300):
    ctx.iteration(False); time.sleep(0.01)
    if stamps: break
caps = pipe.get_by_name("sink").get_static_pad("sink").get_current_caps()
print(f"pid {pid0}  negotiated {caps.to_string() if caps else 'nothing'}", flush=True)

state = subprocess.run(["gdbus", "call", "--session", "--dest", "org.gnome.Mutter.DisplayConfig",
                        "--object-path", "/org/gnome/Mutter/DisplayConfig", "--method",
                        "org.gnome.Mutter.DisplayConfig.GetCurrentState"],
                       capture_output=True, text=True).stdout
m = re.search(r"\('(Meta-\d+)', 'MetaVendor'.*?\[\('([^']+)'", state)
conn = m.group(1) if m else "Meta-0"
print(f"virtual monitor {conn}, first mode {m.group(2) if m else '?'}", flush=True)

def phase(name, secs):
    del stamps[:]
    c0, th0, t0 = cpu_ticks(), throttles(), time.monotonic()
    while time.monotonic() - t0 < secs:
        ctx.iteration(False); time.sleep(0.002)
    dt = time.monotonic() - t0
    s = list(stamps)
    gaps = [(b - a) * 1000 for a, b in zip(s, s[1:])]
    edges = [0, 10, 13, 15.5, 18, 25, 31, 36, 50, 1e9]
    hist = [sum(lo <= g < hi for g in gaps) for lo, hi in zip(edges, edges[1:])]
    names = ["<10", "10-13", "13-15.5", "15.5-18", "18-25", "25-31", "31-36", "36-50", ">50"]
    print(f"{name:6s} frames {len(s):5d} fps {len(s)/dt:6.1f} cpu {(cpu_ticks()-c0)/HZ/dt*100:5.1f}% "
          f"throttle +{throttles()-th0}  gaps(ms): " +
          " ".join(f"{n}:{c}" for n, c in zip(names, hist) if c), flush=True)

mpv = None
try:
    phase("idle", SECS)
    mpv = subprocess.Popen(["mpv", "--no-config", "--really-quiet", "--no-audio", "--loop=inf",
                            "--fs", f"--fs-screen-name={conn}", f"--screen-name={conn}",
                            "--title=uscreen-r125-probe",
                            "av://lavfi:testsrc2=size=1280x800:rate=120"])
    phase("start", 3)          # let the window appear and go full screen
    phase("video", SECS)
finally:
    if mpv: mpv.terminate(); mpv.wait(5)
    pipe.set_state(Gst.State.NULL)
    try: call(SC, sc_path, SC + ".Session", "Stop", None, None, None)
    except Exception as ex: print("stop:", ex)
    time.sleep(1)
    print(f"gnome-shell pid after {subprocess.check_output(['pgrep','-x','gnome-shell']).split()[0].decode()} (before {pid0})")
