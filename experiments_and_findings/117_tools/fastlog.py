#!/usr/bin/env python3
# Record 117: fast log of CPU clock, package temp, thermal-throttle counters and
# package power, every 0.2 s, to line up hard throttling with the lag moments.
import glob, sys, time

dur = float(sys.argv[1]); out = sys.argv[2]
freqs = glob.glob("/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq")
tt = "/sys/devices/system/cpu/cpu0/thermal_throttle/"
def rd(p):
    try: return int(open(p).read())
    except Exception: return -1
pkgz = None
for z in glob.glob("/sys/class/thermal/thermal_zone*"):
    if open(z + "/type").read().strip() == "x86_pkg_temp": pkgz = z + "/temp"
en = "/sys/class/powercap/intel-rapl:0/energy_uj"
fans = glob.glob("/sys/class/hwmon/hwmon*/fan*_input")
with open(out, "w") as fh:
    fh.write("t,avg_mhz,min_mhz,pkg_c,pkg_thr_cnt,pkg_thr_ms,core_thr_cnt,pkg_w,fan\n")
    e0 = rd(en); t0 = time.time(); end = t0 + dur
    while time.time() < end:
        time.sleep(0.2)
        v = [rd(f) for f in freqs]
        e1 = rd(en); t1 = time.time()
        w = (e1 - e0) / 1e6 / (t1 - t0) if e1 >= e0 and e0 >= 0 else -1
        e0, t0 = e1, t1
        fan = ",".join(str(rd(f)) for f in fans)
        fh.write(time.strftime("%H:%M:%S") + f".{int(t1*10)%10},{sum(v)/len(v)/1000:.0f},{min(v)/1000:.0f},"
                 f"{rd(pkgz)/1000:.0f},{rd(tt+'package_throttle_count')},{rd(tt+'package_throttle_total_time_ms')},"
                 f"{rd(tt+'core_throttle_count')},{w:.1f},{fan}\n")
        fh.flush()
