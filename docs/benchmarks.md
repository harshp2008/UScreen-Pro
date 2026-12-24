<!--
  docs/benchmarks.md: latency and throughput numbers the project measured, with the test configuration and method.
  Owns measured results from one machine and one tablet; it makes no claim for other hardware.
-->
# Benchmarks

Numbers measured by the project, with the method, so they can be reproduced
or argued with. Each set is from one machine and one tablet; other hardware
will differ.

## UScreen Pro 1.3.0-alpha.1 next to the original UScreen 1.2.22

Measured on 2026-12-25, the two taking turns on the same laptop and tablet with
the same settings; medians of three runs. Intel Core Ultra 7 155H with Arc
Graphics, Ubuntu 24.04, GNOME 46 on Wayland; Galaxy Tab S9 FE+ over USB;
1472×920 at 90 Hz, H.264 through VAAPI, "performance" power profile.

| | Original 1.2.22 | UScreen Pro |
| --- | --- | --- |
| Frames a second on the tablet, still screen | 4.8 | **65.6** |
| Frames a second, a window moving | 73.3 | **78.1** |
| Cursor pictures a second | 59.1 | **68.9** |
| Latency, encode to screen, p50 | **15.0 ms** | 16.7 ms |
| Latency, encode to screen, p95 | **21.8 ms** | 22.1 ms |
| Laptop CPU, window moving (% of one core) | **64** | 66 |
| Laptop GPU engine time, window moving | **22.0 %** | 22.4 % |
| Tablet app CPU, window moving (% of one core) | **80** | 122 |
| Picture after replugging, still screen | none within 30 s | **3.6 s** |
| Picture after replugging, pointer moving | about 4 s | about 3–4 s |

Bold marks the better figure. Read with these in mind:

- The still-screen frame rate costs power. UScreen Pro sends every frame while
  the laptop is in the "performance" profile, about 30 a second otherwise; the
  original sends few when nothing changes.
- The higher tablet CPU is probably the sharpening of a picture smaller than the
  tablet's screen (on by default, can be turned off in the app's settings). It
  was not measured with sharpening off.
- The moving-pointer reconnect figures come from later runs with the laptop
  busier.

Script and raw output: `experiments_and_findings/129_tools/`; the full account is
experiment 129.

## The original project's measurements

Taken by the original UScreen's author on other hardware (1.0.0 to 1.2.0). They
are kept for the method and the comparisons between codecs and links; they are
not UScreen Pro's figures.

### Test configuration

| | |
| --- | --- |
| Date | 2026-08-26 to 2026-08-31 |
| UScreen | 1.0.0 – 1.1.0 |
| Host | Laptop, NVIDIA GeForce RTX 5060 Laptop GPU, Bazzite (Fedora Atomic) with KDE Plasma 6 on Wayland, kernel 7.2 |
| Tablet | Samsung Galaxy Tab S9 Ultra (Snapdragon 8 Gen 2), 2960×1848 @ 90 Hz |
| Link | USB-C cable, adb over USB; Wi-Fi tests on a 5 GHz (tablet) / 6 GHz (host) link to the same router, RSSI −37 / −44 dBm |
| Stream | 2960×1848, 90 fps target, constant-quality VBR (`quality = 12`, `bitrate` cap 60 Mbps), H.264 NVENC unless stated |
| Desktop content | a mostly static desktop with occasional window movement; bitrate on a static desktop settles around 0.5–4 Mbps |

## How latency is measured

The daemon stamps every encoded frame with a sequence number and starts a
clock. The app hands the sequence number to the decoder as the presentation
timestamp and, when Android's `onFrameRendered` callback fires for that frame,
sends it back over the input socket with the time it spent on the tablet
(arrival → on screen). The daemon then reports, every five seconds:

- **encode→display**: total time from the frame leaving the encoder to being
  on the tablet's screen, on the host's clock — no clock synchronisation
  needed;
- the tablet's **decode+render** share of that, and the remainder as **wire**.

It does not include capture (compositor → encoder), which the helper reports
separately (`capture→fifo`, typically 8–20 ms at 90 Hz and dominated by
waiting for the next compositor frame).

## Results

### End-to-end, USB

| codec | p50 | p95 | notes |
| --- | --- | --- | --- |
| H.264 (NVENC) | 18–22 ms | 23–31 ms | default |
| HEVC (NVENC) | 15–18 ms | 20–23 ms | tablet has a dedicated low-latency HEVC decoder |
| HEVC Main10 (10-bit) | 16–17 ms | 19–22 ms | no measurable cost over 8-bit |

Split of the ~22 ms H.264 figure: tablet decode+render ≈ 15 ms, USB/adb hop
≈ 5–7 ms, encoder < 1 ms. The tablet's decoder is ~7–8 ms fixed plus ~1.2 ms
per megapixel, which is why `stream_scale = 2` (a quarter of the pixels)
brought p50 from 22 ms to 16 ms at the cost of softer text.

### USB vs Wi-Fi (H.264, quiet link)

| | USB | Wi-Fi, no radio lock | Wi-Fi, with lock (1.0.0+) |
| --- | --- | --- | --- |
| p50 (median of 5-second windows) | 22.0 ms | 32.0 ms | 22.8 ms |
| p95 (median of windows) | 25.3 ms | 113.7 ms | 78.6 ms |
| windows with p95 < 60 ms | 7/7 | 14/73 | 10/31 |
| worst single frame | 32 ms | 5775 ms | 2546 ms |

The app's low-latency Wi-Fi lock fixed the median (Android was dozing the
radio between frames). The tail is the wireless medium and the router, and no
signal strength fixes it — these figures are from a link with none of the
usual excuses. Wi-Fi stays a fallback.

### Host CPU

| encoder path | pipeline CPU (helper + encoder) |
| --- | --- |
| ffmpeg child process (default) | ~190 % of a core |
| in-process libavcodec (`--features inproc-encoder`) | ~97 % |

Latency identical either way; the encoder is not on the critical path.

Capture helper while the output is disabled (tablet unplugged, or graphics-
tablet mode): 96 % of a core before 0.4.0 (a poll loop with a deadline in the
past), 1.6 % after.

With ffmpeg 8 the encoder process was found at ~280 % of a core: the BT.709
tags passed as output options made ffmpeg convert every frame through RGB on
the CPU. Tagging the input instead (1.2.0) brings it to ~12 % at 90 fps.

### Frame rate ceiling of the EVDI capture cycle

The cycle is serial by the driver's design: the compositor renders the
virtual output and copies it out of the GPU into the EVDI framebuffer, the
helper copies that into its own buffer, and only then does the compositor
start the next frame. Measured on the reference laptop at 2960×1848 under
continuous motion (the helper prints both halves every 5 s):

| half of the cycle | 1.1.0 | 1.2.0 |
| --- | --- | --- |
| compositor answers a request | 9–11 ms | 9–11 ms |
| helper copies the frame (`evdi_grab_pixels`) | 6.3–6.7 ms | 4.0–5.0 ms (huge pages) |
| frames delivered at a 90 fps target | 52–57 /s | 58–63 /s |

So native resolution tops out around 60 frames/s on this hardware whatever
the target is, and the compositor's copy is the part nothing on our side can
shorten. `stream_scale` does not help here (it scales after the grab); a
smaller virtual mode does. A capture path that takes the frame from the
compositor as a GPU buffer (PipeWire/dmabuf) would remove both copies and is
on the roadmap.

## Limitations

- One host, one tablet model. The tablet's decoder dominates the budget, so
  other tablets will land elsewhere; a Snapdragon 8 Gen 2 is a fast one.
- The wire figure lumps adb, USB and the app's socket read together.
- "Windows with p95 < 60 ms" is a coarse stutter indicator, not a standard.
- No measurement yet of AMD/Intel VAAPI encoders or of libx264.

Reports with other hardware are welcome as
[compatibility issues](https://github.com/harshp2008/UScreen-Pro/issues/new?template=compatibility.yml);
the daemon's `Latency encode→display` log line is all it takes.
