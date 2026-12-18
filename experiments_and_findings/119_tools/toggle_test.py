#!/usr/bin/env python3
"""Record 119: press the new Settings switch on the tablet twice (off, then on again) and check
that the decoder rebuilds each way. Opens Settings with Back, closes it with Back."""
import re, subprocess, time

S = ["adb"]  # set ANDROID_SERIAL to the tablet serial

def sh(*a):
    return subprocess.run(S + list(a), capture_output=True, text=True).stdout

def dump():
    sh("shell", "uiautomator", "dump", "/sdcard/ui119.xml")
    return sh("shell", "cat", "/sdcard/ui119.xml")

def find_switch(xml):
    # the row's text node, then the next checkable node after it
    i = xml.find("Sharpen lower-resolution picture")
    if i < 0:
        return None
    rest = xml[i:]
    m = re.search(r'checkable="true" checked="(true|false)"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', rest)
    if not m:
        m2 = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml[xml.rfind("<node", 0, i):])
        x0, y0, x1, y1 = map(int, m2.groups())
        return None, (x0 + x1) // 2, (y0 + y1) // 2
    c, x0, y0, x1, y1 = m.group(1), *map(int, m.groups()[1:])
    return c, (x0 + x1) // 2, (y0 + y1) // 2

sh("logcat", "-c")
sh("shell", "input", "keyevent", "KEYCODE_BACK")
time.sleep(2)
for attempt in range(6):
    xml = dump()
    hit = find_switch(xml)
    if hit:
        break
    sh("shell", "input", "swipe", "1280", "1300", "1280", "500", "300")
    time.sleep(1)
print("switch:", hit)
if hit:
    for _ in range(2):
        state, x, y = find_switch(dump())
        print("tap at", x, y, "was", state)
        sh("shell", "input", "tap", str(x), str(y))
        time.sleep(6)
sh("shell", "input", "keyevent", "KEYCODE_BACK")
time.sleep(4)
log = sh("logcat", "-d")
for line in log.splitlines():
    if "sharpen" in line.lower() and ("UScreenDecoder" in line or "UScreenSharpen: Started" in line or "Released" in line):
        print(line[:160])
sh("shell", "rm", "/sdcard/ui119.xml")
