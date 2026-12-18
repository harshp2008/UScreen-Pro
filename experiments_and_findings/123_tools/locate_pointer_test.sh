#!/bin/bash
# Record 123 side check: does GNOME's Locate Pointer ripple (tap Ctrl) show on the tablet?
# Turns the setting on for this test only, records the tablet screen, taps Ctrl once with the
# pointer in the middle of the tablet, then turns the setting back to what it was.
set -u
cd "$(dirname "$0")"
: "${ANDROID_SERIAL:?set ANDROID_SERIAL to your tablet serial (adb devices)}"; export ANDROID_SERIAL
before=$(gsettings get org.gnome.desktop.interface locate-pointer)
echo "setting before: $before"
gsettings set org.gnome.desktop.interface locate-pointer true
adb shell rm -f /sdcard/lp123.mp4
adb shell screenrecord --time-limit 7 /sdcard/lp123.mp4 &
rec=$!
sleep 0.8
python3 locate_tap.py
wait $rec
gsettings set org.gnome.desktop.interface locate-pointer "$before"
echo "setting after: $(gsettings get org.gnome.desktop.interface locate-pointer)"
adb pull /sdcard/lp123.mp4 lp123.mp4
adb shell rm -f /sdcard/lp123.mp4
rm -rf frames; mkdir frames
ffmpeg -loglevel error -i lp123.mp4 -vf fps=10 frames/f%03d.png
ls frames | wc -l
python3 locate_diff.py
