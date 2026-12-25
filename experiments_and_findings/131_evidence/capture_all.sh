#!/usr/bin/env bash
# Retakes the screenshots, the tour GIF, the two site crops and the settings tour video into OUT.
# Run `npm run dev -- --port 1420` in uscreen-pro-gui, then from the repository root:
#   experiments_and_findings/131_evidence/in_sandbox.sh experiments_and_findings/131_evidence/capture_all.sh MODULES OUT
set -eu
MODULES=$(realpath "$1")
OUT=$(realpath -m "$2")
HERE=$(dirname "$(realpath "$0")")
: "${BOX:?run this through in_sandbox.sh}"
mkdir -p "$OUT/vid"

node "$HERE/capture_screens.mjs" "$MODULES" "$OUT"

# The tour: five of the dark pictures, 2.2 seconds each, 960x600 at 8 frames a second.
: >"$BOX/tour.txt"
for name in dark-settings-modes dark-device dark-health dark-wizard dark-advanced; do
    printf "file '%s'\nduration 2.2\n" "$OUT/$name.png" >>"$BOX/tour.txt"
done
printf "file '%s'\n" "$OUT/dark-advanced.png" >>"$BOX/tour.txt"
ffmpeg -v error -y -f concat -safe 0 -i "$BOX/tour.txt" \
    -vf "fps=8,scale=960:600:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse" "$OUT/tour.gif"

for name in set-display set-device; do
    ffmpeg -v error -y -i "$OUT/$name.png" -c:v libwebp -quality 85 "$OUT/$name.webp"
done

# The settings tour video, with the site's own recorder (it wants a headless Chrome on :9333).
google-chrome --headless=new --remote-debugging-port=9333 --user-data-dir="$BOX/chrome" about:blank \
    >"$BOX/chrome.log" 2>&1 &
chrome=$!
trap 'kill "$chrome" 2>/dev/null; wait "$chrome" 2>/dev/null || true' EXIT
for _ in $(seq 50); do curl -s -o /dev/null http://127.0.0.1:9333/json/version && break; sleep 0.2; done
VW=1060 VH=660 node "$HERE/../../website/scripts/capture/record.mjs" settings "$OUT/vid"
ffmpeg -v error -y -f concat -safe 0 -i "$OUT/vid/list.txt" -vf fps=30,format=yuv420p -c:v libx264 -crf 26 \
    "$OUT/settings-tour.mp4"
ffmpeg -v error -y -i "$OUT/vid/f0000.jpg" "$OUT/settings-tour.jpg"
