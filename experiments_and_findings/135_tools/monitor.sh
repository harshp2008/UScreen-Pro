#!/bin/bash
# Record 135 monitor: every 5 min, read-only snapshots from the tablet. Stops after $1 minutes.
OUT=~/uscreen-decoder-logs/r135/monitor
END=$(( $(date +%s) + ${1:-360}*60 ))
D=R52X708AEHK
while [ $(date +%s) -lt $END ]; do
  T=$(date '+%m-%d %H:%M:%S')
  {
    echo "=== $T"
    adb -s $D shell 'tail -n 400 /sdcard/Android/data/com.harshp2008.uscreenpro/files/diag/decoder.log | grep -E " stats | summary " | tail -3'
    adb -s $D shell 'logcat -d -t 2000 -s UScreenSharpen:I | grep fps | tail -2'
    adb -s $D shell 'grep -E "MemAvailable|MemFree|SwapFree" /proc/meminfo | tr "\n" " "; echo; cat /proc/loadavg; P=$(pidof com.harshp2008.uscreenpro); cat /proc/$P/stat | cut -d" " -f14,15; grep -E "Threads|VmRSS" /proc/$P/status | tr "\n" " "; echo'
    adb -s $D shell 'dumpsys SurfaceFlinger 2>/dev/null | grep -cE "^\+ (Layer|BufferStateLayer)"' 2>/dev/null
  } >> $OUT/monitor.txt 2>&1
  sleep 300
done
