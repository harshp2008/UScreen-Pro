#!/usr/bin/env python3
"""Record 126: "ask GNOME for more frames than we want, then pace to 90 ourselves".

Makes a temporary GNOME virtual monitor (Mutter RemoteDesktop + linked ScreenCast,
RecordVirtual, cursor drawn into frames), receives its frames over PipeWire into GStreamer,
and asks for ASK frames a second (GNOME 46 also uses ASK as the monitor's refresh rate).
Then simulates the UScreen side: a 90 Hz sender that, on each 1/90 s tick, sends the newest
frame it has, or repeats the last one if nothing new came in.

Phases:
  pointer  nothing moving on the virtual monitor except the pointer, moved 120 times a second
           by NotifyPointerMotionAbsolute; measures move -> next frame time
  video    mpv test picture (1280x800, 120 fps) full screen on the virtual monitor

Usage: probe3.py WIDTH HEIGHT ASK SECONDS [dmabuf]
Nothing in UScreen changes; the virtual monitor goes away when the script ends."""
import math, os, re, statistics, subprocess, sys, time
import gi
gi.require_version("Gst", "1.0")
from gi.repository import Gio, GLib, Gst

W, H, ASK, SECS = (int(v) for v in sys.argv[1:5])
DMABUF = len(sys.argv) > 5 and sys.argv[5] == "dmabuf"
PACE = 90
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
PKG = None
for z in sorted(os.listdir("/sys/class/thermal")):
    try:
        if open(f"/sys/class/thermal/{z}/type").read().strip() == "x86_pkg_temp":
            PKG = f"/sys/class/thermal/{z}/temp"
    except OSError:
        pass
def temp():
    return int(open(PKG).read()) / 1000 if PKG else float("nan")

RD, SC = "org.gnome.Mutter.RemoteDesktop", "org.gnome.Mutter.ScreenCast"
rd_path, = call(RD, "/org/gnome/Mutter/RemoteDesktop", RD, "CreateSession", None, None, "(o)")
rd_id = call(RD, rd_path, "org.freedesktop.DBus.Properties", "Get", "(ss)",
             (RD + ".Session", "SessionId"), "(v)")[0]
sc_path, = call(SC, "/org/gnome/Mutter/ScreenCast", SC, "CreateSession", "(a{sv})",
                ({"remote-desktop-session-id": GLib.Variant("s", rd_id)},), "(o)")
st_path, = call(SC, sc_path, SC + ".Session", "RecordVirtual", "(a{sv})",
                ({"cursor-mode": GLib.Variant("u", 1)},), "(o)")
node = {}
bus.signal_subscribe(SC, SC + ".Stream", "PipeWireStreamAdded", st_path, None,
                     Gio.DBusSignalFlags.NONE,
                     lambda *a: node.setdefault("id", a[5].unpack()[0]), None)
call(RD, rd_path, RD + ".Session", "Start", None, None, None)
t_end = time.time() + 10
while "id" not in node and time.time() < t_end:
    ctx.iteration(False); time.sleep(0.01)
if "id" not in node:
    print("no PipeWire stream"); sys.exit(2)

mem = "(memory:DMABuf)" if DMABUF else ""
stamps = []
pipe = Gst.parse_launch(
    f"pipewiresrc path={node['id']} do-timestamp=true ! "
    f"video/x-raw{mem},width={W},height={H},max-framerate={ASK}/1 ! "
    f"fakesink name=sink signal-handoffs=true sync=false")
pipe.get_by_name("sink").connect("handoff", lambda *_: stamps.append(time.monotonic()))
pipe.set_state(Gst.State.PLAYING)
for _ in range(300):
    ctx.iteration(False); time.sleep(0.01)
    if stamps: break
caps = pipe.get_by_name("sink").get_static_pad("sink").get_current_caps()
print(f"pid {pid0}  ask {ASK}  {'dmabuf' if DMABUF else 'shm'}  negotiated "
      f"{caps.to_string() if caps else 'nothing'}", flush=True)
state = subprocess.run(["gdbus", "call", "--session", "--dest", "org.gnome.Mutter.DisplayConfig",
                        "--object-path", "/org/gnome/Mutter/DisplayConfig", "--method",
                        "org.gnome.Mutter.DisplayConfig.GetCurrentState"],
                       capture_output=True, text=True).stdout
m = re.search(r"\('(Meta-\d+)', 'MetaVendor'.*?\[\('([^']+)'", state)
conn = m.group(1) if m else "Meta-0"
print(f"virtual monitor {conn}, mode {m.group(2) if m else '?'}", flush=True)

def pct(vals, p):
    if not vals: return float("nan")
    v = sorted(vals); return v[min(len(v) - 1, int(p / 100 * len(v)))]

def paced(s, t0, t1):
    """90 Hz sender: per tick, is there a frame newer than the last one sent? Also how old the
    sent frame is at the tick (waiting time the sender adds)."""
    ticks = int((t1 - t0) * PACE)
    i, last_sent, new, ages = 0, None, 0, []
    for k in range(1, ticks + 1):
        tk = t0 + k / PACE
        while i < len(s) and s[i] <= tk: i += 1
        if i == 0: continue
        newest = s[i - 1]
        if newest != last_sent:
            new += 1; last_sent = newest; ages.append((tk - newest) * 1000)
    return new / (t1 - t0), ticks - new, ages

def report(name, t0, extra=""):
    t1 = time.monotonic()
    s = [x for x in stamps if t0 <= x <= t1]
    gaps = [(b - a) * 1000 for a, b in zip(s, s[1:])]
    pfps, repeats, ages = paced(s, t0, t1)
    sd = statistics.pstdev(gaps) if len(gaps) > 1 else float("nan")
    print(f"{name:7s} raw {len(s)/(t1-t0):6.1f} fps  gap p50 {pct(gaps,50):5.1f} p95 {pct(gaps,95):5.1f} "
          f"max {max(gaps) if gaps else float('nan'):5.1f} sd {sd:4.1f} ms | paced-to-90 {pfps:5.1f} fps, "
          f"repeats {repeats}, wait p50 {pct(ages,50):4.1f} p95 {pct(ages,95):4.1f} ms | "
          f"gnome-shell {(cpu_ticks()-report.c0)/HZ/(t1-t0)*100:5.1f}%  throttle +{throttles()-report.th0}  "
          f"pkg {report.temp0:.0f}->{temp():.0f}C{extra}", flush=True)

def start():
    report.c0, report.th0, report.temp0 = cpu_ticks(), throttles(), temp()
    return time.monotonic()

mpv = None
try:
    # pointer phase: circle inside the virtual monitor, record move -> next frame
    lat = []
    t0 = start(); k = 0
    moves = []
    while time.monotonic() - t0 < SECS:
        a = k / 120 * 2 * math.pi
        call(RD, rd_path, RD + ".Session", "NotifyPointerMotionAbsolute", "(sdd)",
             (st_path, W / 2 + 200 * math.cos(a), H / 2 + 200 * math.sin(a)), None)
        moves.append(time.monotonic()); k += 1
        nxt = t0 + k / 120
        while time.monotonic() < nxt:
            ctx.iteration(False); time.sleep(0.0005)
    s = sorted(stamps); j = 0
    for mv in moves:
        while j < len(s) and s[j] <= mv: j += 1
        if j < len(s): lat.append((s[j] - mv) * 1000)
    report("pointer", t0, f"  move->frame p50 {pct(lat,50):.1f} p95 {pct(lat,95):.1f} ms")

    mpv = subprocess.Popen(["mpv", "--no-config", "--really-quiet", "--no-audio", "--loop=inf",
                            "--fs", f"--fs-screen-name={conn}", f"--screen-name={conn}",
                            "--title=uscreen-r126-probe",
                            "av://lavfi:testsrc2=size=1280x800:rate=120"])
    t0 = time.monotonic()
    while time.monotonic() - t0 < 3:
        ctx.iteration(False); time.sleep(0.002)
    t0 = start()
    while time.monotonic() - t0 < SECS:
        ctx.iteration(False); time.sleep(0.002)
    report("video", t0)
finally:
    if mpv: mpv.terminate(); mpv.wait(5)
    pipe.set_state(Gst.State.NULL)
    for p, i in ((sc_path, SC), (rd_path, RD)):
        try: call(i, p, i + ".Session", "Stop", None, None, None)
        except Exception as ex: print("stop:", str(ex)[:80])
    time.sleep(1)
    print(f"gnome-shell pid after {subprocess.check_output(['pgrep','-x','gnome-shell']).split()[0].decode()} (before {pid0})", flush=True)
