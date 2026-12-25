#!/usr/bin/env bash
# Record 134: build the test streams the tablet decoder probe replays.
#
# Content is like a quiet desktop: a still, textured wallpaper, a small square moving like a
# pointer, refreshed 11 times a second and repeated to 90 fps (what the helper's Max Performance
# mode sends), with a "window" opening and closing every 2 s for some larger frames.
# Each stream is encoded with the encoder arguments the live daemon uses (host/src/capture/spawn.rs),
# then cut into access units by split_au.py.
#
# Usage: make_streams.sh OUT_DIR [SECONDS] [busy|quiet]
#   busy  (default): a noisy wallpaper and a window opening every 2 s, 15 kB frames
#   quiet: a smooth wallpaper and only the moving square, about 1 kB frames like the live stream
#          (mostly skipped macroblocks); writes *_quiet.bin
set -euo pipefail
out=${1:?usage: make_streams.sh OUT_DIR [SECONDS] [busy|quiet]}
secs=${2:-60}
kind=${3:-busy}
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
W=1472 H=920 FPS=90

base=$out/base_$kind.png
if [ ! -f "$base" ]; then
  noise=",noise=alls=10"
  [ "$kind" = quiet ] && noise=",gblur=sigma=3"
  ffmpeg -hide_banner -v error -f lavfi \
    -i "gradients=s=${W}x${H}:n=5:seed=7:speed=0.0001$noise" \
    -frames:v 1 "$base"
fi
win="lt(mod(t,4),2)"
[ "$kind" = quiet ] && win=0
sfx=""
[ "$kind" = quiet ] && sfx=_quiet

# Raw NV12 at 90 fps on stdout, limited range BT.709 like the helper's.
source_nv12() {
  ffmpeg -hide_banner -v error -loop 1 -framerate 11 -i "$base" \
    -f lavfi -i "color=c=white:s=40x40:r=11" \
    -f lavfi -i "color=c=0x30343c:s=700x460:r=11" \
    -filter_complex "[0][2]overlay=x=300:y=200:enable='$win'[w];[w][1]overlay=x='mod(t*300,1400)':y='400+200*sin(t)',fps=${FPS},scale=out_range=tv:out_color_matrix=bt709,format=nv12" \
    -t "$secs" -f rawvideo -pix_fmt nv12 -
}

tags=(-color_primaries bt709 -color_trc bt709 -colorspace bt709 -color_range tv)
raw_in=(-f rawvideo -pix_fmt nv12 -s ${W}x${H} -framerate $FPS -i -)

# A: libx264 exactly as the live daemon runs it (14 slices on this 22-thread laptop).
x264_live=(-c:v libx264 -preset ultrafast -tune zerolatency -crf 24 -maxrate 30000k -bufsize 666k -g 90 -x264-params scenecut=0)
source_nv12 | ffmpeg -hide_banner -v error "${tags[@]}" "${raw_in[@]}" "${x264_live[@]}" -f h264 -y "$out/x264_live$sfx.h264"

# B: libx264 with one slice per frame (the fix candidate): one encoding thread, no sliced threads.
x264_one=(-c:v libx264 -preset ultrafast -tune zerolatency -crf 24 -maxrate 30000k -bufsize 666k -g 90 -x264-params scenecut=0:sliced-threads=0:threads=1)
source_nv12 | ffmpeg -hide_banner -v error "${tags[@]}" "${raw_in[@]}" "${x264_one[@]}" -f h264 -y "$out/x264_one_slice$sfx.h264"

# C: h264_vaapi as the daemon runs it (one slice per frame).
source_nv12 | ffmpeg -hide_banner -v error -vaapi_device /dev/dri/renderD128 "${tags[@]}" "${raw_in[@]}" \
  -vf format=nv12,hwupload -c:v h264_vaapi -rc_mode CQP -qp 24 -maxrate 30000k -bf 0 -g 90 -idr_interval 1 -async_depth 1 \
  -f h264 -y "$out/vaapi$sfx.h264"

for s in x264_live x264_one_slice vaapi; do
  python3 -I "$here/split_au.py" "$out/$s$sfx.h264" "$out/$s$sfx.bin"
done
