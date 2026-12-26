# Record 135 tools

Tools used in [record 135](../135_tablet_video_chip_stops.md). None of them is part of UScreen
Pro; nothing here is installed on the tablet. Their output holds device logs: keep it on the laptop
(the scripts write to `~/uscreen-decoder-logs/r135/`), never commit it.

## DecoderProbe.java: one decoder, one saved stream, no app

Feeds a saved Annex-B H.264 file to one MediaCodec decoder at a fixed frame rate, with the app's
settings, into an `ImageReader`, and prints decode time (queued to out) and input-buffer waits every
5 s, then a `RESULT` line. Runs with `app_process`, so it needs no install and shows nothing.

Build on the laptop (JDK 21, Android SDK platform 36, build-tools 36.0.0), in a scratch folder:

```sh
javac --release 11 -cp ~/Android/Sdk/platforms/android-36/android.jar -d build DecoderProbe.java
~/Android/Sdk/build-tools/36.0.0/d8 --min-api 30 --output build build/*.class
adb -s <serial> shell mkdir -p /data/local/tmp/r135
adb -s <serial> push build/classes.dex /data/local/tmp/r135/probe.dex
adb -s <serial> push stream.h264 /data/local/tmp/r135/
```

Run (all arguments `key=value`, every one optional but `file`):

```sh
adb -s <serial> shell 'cd /data/local/tmp/r135 && CLASSPATH=/data/local/tmp/r135/probe.dex \
  app_process / DecoderProbe file=/data/local/tmp/r135/stream.h264 codec=c2.exynos.h264.decoder \
  w=1472 h=920 fps=90 seconds=15 hints=1 priority=0 rate=90 pts_start_s=0 pts_step_us=10000 label=A0'
```

`hints=1` adds the app's tier-0 low-latency keys, `priority`/`rate` set `KEY_PRIORITY` and
`KEY_OPERATING_RATE` (-1 / 0 leave them out), `pts=clock` uses the monotonic clock as timestamp.

A test stream like the laptop's (ffmpeg 6.1.1, VA-API, the evdi helper's settings):

```sh
# 10 s of a moving test picture
ffmpeg -vaapi_device /dev/dri/renderD128 -f lavfi -i "testsrc2=size=1472x920:rate=90" -t 10 \
  -vf 'format=nv12,hwupload' -c:v h264_vaapi -rc_mode CQP -qp 24 -g 90 -bf 0 -idr_interval 1 \
  -async_depth 1 -color_primaries bt709 -color_trc bt709 -colorspace bt709 -color_range tv \
  -bsf:v h264_metadata=aud=insert -f h264 busy_vaapi.h264
# 200,000 frames (37 min) of one still picture, for first-against-last tests
ffmpeg -vaapi_device /dev/dri/renderD128 -f lavfi -i "testsrc2=size=1472x920:rate=90,trim=end_frame=1" \
  -vf 'loop=loop=-1:size=1,trim=end_frame=200000,format=nv12,hwupload' -c:v h264_vaapi -rc_mode CQP \
  -qp 24 -g 90 -bf 0 -idr_interval 1 -async_depth 1 -bsf:v h264_metadata=aud=insert -f h264 long200k.h264
```

The probe splits access units at the access unit delimiters, so a stream needs them
(`h264_metadata=aud=insert`).

Remove the tablet folder afterwards: `adb -s <serial> shell rm -rf /data/local/tmp/r135`.

## switch_run.sh: one test-switch run of the real app

`switch_run.sh <label> <mode> <seconds on> <seconds after>` sets `debug.uscreen.fake_hw` to the
mode (`stuck`, `stall`, `refuse`, `slow<ms>`, `pts<seconds>`), restarts the app the way the
daemon starts it, samples, about every 3 s, whether the "Slower picture" note is on screen
(uiautomator), clears the switch, keeps sampling, then copies the run's decoder events.

## monitor.sh: the tablet over hours

`monitor.sh <minutes>` appends, every 5 minutes, the app's decoder statistics, the sharpen pass's
frame rate, free memory, load, the app's CPU time, threads and memory, to
`~/uscreen-decoder-logs/r135/monitor/monitor.txt`. Read-only on the tablet.
