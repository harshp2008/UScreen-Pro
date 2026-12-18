#!/usr/bin/env python3
"""Record 123: probe GNOME's built-in virtual monitor (Mutter ScreenCast RecordVirtual).

Steps:
 1. Make a remote-desktop session and a linked screen-cast session (so we can move the pointer
    inside the virtual monitor with absolute coordinates, the way a native UScreen backend would).
 2. RecordVirtual asks Mutter for a new, invisible-to-the-eye virtual monitor; we receive its
    frames over PipeWire with GStreamer (shared-memory copy, WIDTHxHEIGHT asked in the caps).
 3. Phases: idle (nothing moves), pointer circling inside the virtual monitor.
    For each phase: frames, fps, longest gap, gnome-shell CPU %.
 4. Stop the sessions; the virtual monitor goes away.
Usage: virtual_probe.py WIDTH HEIGHT FPS SECONDS_PER_PHASE
Nothing in UScreen is changed. If gnome-shell restarts, stop and tell Harsh."""
import math, os, subprocess, sys, time
import gi
gi.require_version("Gst", "1.0")
from gi.repository import Gio, GLib, Gst

W, H, FPS, SECS = (int(v) for v in sys.argv[1:5])
Gst.init(None)
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

def call(dest, path, iface, method, sig, args, ret):
    v = bus.call_sync(dest, path, iface, method, GLib.Variant(sig, args) if sig else None,
                      GLib.VariantType(ret) if ret else None, Gio.DBusCallFlags.NONE, 10000, None)
    return v.unpack() if v else None

def shell_pid():
    return int(subprocess.check_output(["pgrep", "-x", "gnome-shell"]).split()[0])

def cpu_ticks(pid):
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])

HZ = os.sysconf("SC_CLK_TCK")
pid0 = shell_pid()
print(f"gnome-shell pid {pid0}", flush=True)

RD, SC = "org.gnome.Mutter.RemoteDesktop", "org.gnome.Mutter.ScreenCast"
rd_path, = call(RD, "/org/gnome/Mutter/RemoteDesktop", RD, "CreateSession", None, None, "(o)")
rd_id = call(RD, rd_path, "org.freedesktop.DBus.Properties", "Get", "(ss)",
             (RD + ".Session", "SessionId"), "(v)")[0]
sc_path, = call(SC, "/org/gnome/Mutter/ScreenCast", SC, "CreateSession", "(a{sv})",
                ({"remote-desktop-session-id": GLib.Variant("s", rd_id)},), "(o)")
st_path, = call(SC, sc_path, SC + ".Session", "RecordVirtual", "(a{sv})",
                ({"cursor-mode": GLib.Variant("u", 1)},), "(o)")   # 1 = cursor drawn into the frames
print(f"sessions {rd_path} {sc_path} stream {st_path}", flush=True)

node = {}
def on_added(_c, _s, _p, _i, _sig, params, _u):
    node["id"] = params.unpack()[0]
bus.signal_subscribe(SC, SC + ".Stream", "PipeWireStreamAdded", st_path, None,
                     Gio.DBusSignalFlags.NONE, on_added, None)
call(RD, rd_path, RD + ".Session", "Start", None, None, None)
ctx = GLib.MainContext.default()
t_end = time.time() + 10
while "id" not in node and time.time() < t_end:
    ctx.iteration(False); time.sleep(0.01)
if "id" not in node:
    print("no PipeWire stream arrived"); sys.exit(2)
print(f"pipewire node {node['id']}", flush=True)

stamps = []
pipe = Gst.parse_launch(
    f"pipewiresrc path={node['id']} do-timestamp=true ! "
    f"video/x-raw,width={W},height={H},max-framerate={FPS}/1 ! "
    f"fakesink name=sink signal-handoffs=true sync=false")
pipe.get_by_name("sink").connect("handoff", lambda *_: stamps.append(time.monotonic()))
pipe.set_state(Gst.State.PLAYING)
for _ in range(300):
    ctx.iteration(False); time.sleep(0.01)
    if stamps: break
caps = pipe.get_by_name("sink").get_static_pad("sink").get_current_caps()
print(f"negotiated {caps.to_string() if caps else 'nothing'}", flush=True)

state = subprocess.run(["gdbus", "call", "--session", "--dest", "org.gnome.Mutter.DisplayConfig",
                        "--object-path", "/org/gnome/Mutter/DisplayConfig", "--method",
                        "org.gnome.Mutter.DisplayConfig.GetCurrentState"],
                       capture_output=True, text=True).stdout
for word in ("Meta-0", "Virtual", "MetaVendor"):
    if word in state:
        i = state.index(word); print(f"display state mentions {word}: ...{state[max(0,i-80):i+120]}...")
        break

def phase(name, mover):
    del stamps[:]
    c0, t0 = cpu_ticks(pid0), time.monotonic()
    k = 0
    while time.monotonic() - t0 < SECS:
        if mover: mover(k)
        k += 1
        ctx.iteration(False)
        time.sleep(1 / 120)
    dt = time.monotonic() - t0
    cpu = (cpu_ticks(pid0) - c0) / HZ / dt * 100
    gaps = [b - a for a, b in zip(stamps, stamps[1:])]
    big = max(gaps) * 1000 if gaps else float("nan")
    print(f"{name:8s} frames {len(stamps):5d} fps {len(stamps)/dt:6.1f} longest gap {big:7.1f} ms "
          f"gaps>50ms {sum(g > 0.05 for g in gaps):3d} gnome-shell cpu {cpu:5.1f}%", flush=True)

def circle(k):
    a = k * 2 * math.pi / 120          # one turn per second at 120 moves/s
    x, y = W / 2 + W / 4 * math.cos(a), H / 2 + H / 4 * math.sin(a)
    call(RD, rd_path, RD + ".Session", "NotifyPointerMotionAbsolute", "(sdd)", (st_path, x, y), None)

try:
    phase("idle", None)
    phase("pointer", circle)
    phase("idle2", None)
finally:
    pipe.set_state(Gst.State.NULL)
    try: call(RD, rd_path, RD + ".Session", "Stop", None, None, None)
    except Exception as ex: print("stop:", ex)
    time.sleep(1)
    print(f"gnome-shell pid after {shell_pid()} (before {pid0})")
