<!--
  docs/fix-history.md: one line per problem: what you see, why it happened, what changed, where it is written up, how to undo it.
  Owns: the index from a symptom to its record, commit and backup.
  Does not own: the measurements (the experiment records) or release notes (CHANGELOG.md).
-->

# Fix history: symptom, cause, change, undo

When something breaks, look for the symptom here first. Each row points to the record with the
measurements, the commit that changed the code, and the backup that was taken before it was installed.
Newest first. Everything was measured on one machine (HP Laptop 15, Intel Core Ultra 7 155H, GNOME 46
Wayland) with a Galaxy Tab S9 FE+ (SM-X616B) unless a record says otherwise.

Backups live in `~/.local/share/uscreen-backups/` on the owner's laptop. Each holds the laptop binaries,
the APK, `config.toml` and a `SHA256SUMS` file; the record's "How to undo" section has the exact steps.

| Date | What you see | Why it happened | What changed | Record | Commit, branch | Backup |
|---|---|---|---|---|---|---|
| 18 Dec 2026 | Owner wants Linux, not only Ubuntu, with each desktop's own virtual screen where one exists and EVDI as the fallback | Today every desktop gets its tablet screen from the EVDI kernel module | Nothing changed. Plan: one screen-source interface (EVDI, GNOME Mutter RecordVirtual, KDE 6.8+ virtual monitor, sway/Hyprland headless output), chosen automatically, with a test plan and four decisions for the owner | [122](../experiments_and_findings/122_native_virtual_screen_backends_plan.md) | `feat/tablet-sharpen` | none (record only) |
| 18 Dec 2026 | Owner asked whether scrolling feels different on the two screens because of scale | Scroll distance already matches (a logical pixel is 0.180 mm on the laptop and 0.181 mm on the tablet); the difference is the tablet picture arriving about 25 ms later, plus rare slow decodes | Nothing changed. Measured 76 to 80 fps on the tablet while scrolling | [121](../experiments_and_findings/121_scroll_feel_research.md) | `feat/tablet-sharpen` | none (record only) |
| 18 Dec 2026 | Owner asked for guards so RAM and CPU never fill up | No guard exists: systemd-oomd only kills a whole group at 50 % memory pressure for 20 s, and UScreen has no pressure handling | Nothing changed. Options written up; pick is a pressure watchdog inside UScreen that warns and lowers fps, then protected memory for the desktop (needs one root line) | [120](../experiments_and_findings/120_ram_and_cpu_guards_research.md) | `feat/tablet-sharpen` | none (record only) |
| 18 Dec 2026 | The 1472x920 tablet mode from record 118 is smooth but softer; owner asked for an upscaler on the tablet to get the crisp look back | When the computer sends fewer pixels, the tablet only stretched them (display hardware, no sharpening) | Tablet app sharpens the picture on its GPU with SGSR 1 (Qualcomm, BSD-3) while stretching it. About 3 ms more delay (estimate), fps kept, GPU 67 % busy at its lowest clock, text edges 13 % sharper with small halos. Settings switch "Sharpen lower-resolution picture", on by default, only runs below full resolution | [119](../experiments_and_findings/119_tablet_sharpen_pass.md) | `feat/tablet-sharpen` | `2026-12-18-1819-apk-before-sharpen` (previous APK), `2026-12-18-1806-before-1472-trial` |
| 18 Dec 2026 | Same drag stutter as record 117; owner asked for a way to reduce it | Same rule: the redraw at the edge is single-threaded CPU work in GNOME and Chrome (GNOME main thread about 90 %), the GPU sits mostly idle. Newer GNOME keeps the rule | Nothing kept. Tested four setups with virtual-mouse drags: tablet 1472x920 at 1x (same size as 175 %) removed the spike (GNOME 29 % against 94 %); both screens at 1.25x cut it to 56 %; tablet-only 1.25x did not help. All restored to 2560x1600 at 175 % | [118](../experiments_and_findings/118_drag_lag_scale_and_resolution_tests.md) | none | `2026-12-18-1720-before-scale-test` (config.toml, monitors.xml) |
| 18 Dec 2026 | Dragging a window from the laptop to the tablet drops the tablet to 3 to 25 fps for several seconds; the other way is fine. A game in Chrome dips to 35 fps | GNOME gives a window the highest scale of any screen it touches. When the window first touches the tablet (1.75x), Chrome redraws at about 3x the pixels and GNOME's main thread runs at 100 % for about 1 to 1.5 s, while the window is on the tablet's slow path. Going back, the switch to 1x happens only after the window has left the tablet, so it shows up on the laptop as a small dip. On top of that, the CPU overheats and slows itself (about 10 400 times since boot, down to about 270 MHz during his drags), which makes the whole laptop lag | Nothing yet. Priority bump dropped (it can't help when the chip slows itself). Balanced and Performance measured the same. Scale and resolution tests: record 118 | [117](../experiments_and_findings/117_drag_lag_scale_switch_and_heat.md) | none | none |
| 18 Dec 2026 | No pointer over the UScreen Pro window on the tablet (it shows over Chrome) | The laptop sends each pointer's picture once per connection; it often arrived before the tablet's screen was ready and was thrown away | Keep the picture, show it when the screen is ready, draw a built-in arrow if a picture is missing | [116](../experiments_and_findings/116_cursor_wiggle_and_invisible_pointer.md) | `8169905`, `fix/r116-cursor-wiggle` | `before-install-1622-r116b` |
| 18 Dec 2026 | The pointer wiggles against the mouse in Chrome on the tablet | With Chrome on the tablet, GNOME reported pointer moves 40 to 160 ms apart; the tablet guessed ahead, eased back and jumped forward | Catch-up mode: when moves come unevenly, no guessing past the newest move | [116](../experiments_and_findings/116_cursor_wiggle_and_invisible_pointer.md) | `d6c5026`, `fix/r116-cursor-wiggle` | `before-install-1610-r116` |
| 18 Dec 2026 | GNOME Shell crashed (blank screen) after the tablet display was removed and re-added quickly | Re-adding the display about 3 s after removing it froze mutter on an EVDI page flip for 10 s, then Xwayland hit a fatal error | Wait 8 s before re-adding (also across restarts); after a stall, remove the display only once the compositor answers again | [115](../experiments_and_findings/115_tablet_lag_load_and_heat.md) | `c29c9bb`, `perf/r115-tablet-lag` | `before-install-1535-r115` |
| 18 Dec 2026 | Scrolling on the tablet lags, more with the mouse moving and with Chrome open | Load and heat: GNOME's frame copy slows from about 3 ms to 8 to 10 ms with Chrome running; thermal throttling; no code fault | No code change for the lag itself; measurements, encoder tuner run | [115](../experiments_and_findings/115_tablet_lag_load_and_heat.md) | `3114502` (docs) | `config-before-r115-1459.toml` |
| 18 Dec 2026 | The tablet's picture fell back to the slow CPU decoder and stayed there | A configuration refusal during a retry was not handled, so the hardware decoder was never tried again | Retry the hardware decoder tiers instead of staying on the CPU | [114](../experiments_and_findings/114_decoder_fell_back_to_cpu.md) | `8525e7a`, `fix/decoder-recovery` | `before-install-1346-r114` |
| 18 Dec 2026 | Moving between USB and Wi-Fi shows a blank or frozen picture | The tablet showed nothing while the link switched | A choice of what the tablet shows during the switch (notice, screen, nothing) | [113](../experiments_and_findings/113_handover_switch_notice.md) | `d2b5ac9`, `feat/handover-switch-notice` | `before-install-0225-r113` |
| 18 Dec 2026 | A copy of the mouse arrow stays on the tablet | The tablet-drawn cursor was not the default, so the old software cursor path came back | Tablet-drawn cursor by default | [112](../experiments_and_findings/112_cursor_copy_left_on_the_tablet.md) | `fix/tablet-cursor-default` | `before-install-0118` |
| 17 Dec 2026 | The phone or tablet connects by itself; old devices over Wi-Fi | No consent step; old Android has no secure wireless debugging | The device asks first, a Disconnect button, port 5555 only on Android 10 and older | [111](../experiments_and_findings/111_device_consent_and_old_devices.md) | `feat/seamless-handover` | see record |
| 17 Dec 2026 | Cursor leftovers and lag on Wi-Fi; the phone display stuck in a crash loop | The copy-free encoder fails at some screen sizes (width not a multiple of 64 or height not of 16) | Fall back to the copy path at those sizes instead of crashing | [110](../experiments_and_findings/110_wifi_cursor_leftovers_and_lag.md) | `feat/seamless-handover` | `before-phone-unlink-2243` |
| 17 Dec 2026 | "Connection refused" over Wi-Fi | UScreen never made a Wi-Fi adb link | Find Android's encrypted wireless-debugging port; never open port 5555 on Android 11 and newer; USB and Wi-Fi hand over | [109](../experiments_and_findings/109_secure_wifi_and_seamless_handover.md) | `04cf148`, `70c4672`, `518a327` | see record |

## Lessons that keep coming back

- **Test in real Chrome, not only in a test pattern.** Chrome on the tablet changes how evenly GNOME
  reports the pointer (record 116) and how long GNOME's frame copy takes (record 115).
- **Anything sent once per connection must survive arriving early.** The pointer picture (record 116)
  is the example: cache first, then look for who should show it.
- **Heat and power limits look like software lag.** Check `package_throttle_count` and the GPU's
  `throttle_reason_*` files before changing code (records 115, 117).
- **Mixed scales cost a redraw at the screen edge.** A window touching the 1.75x tablet is redrawn at
  1.75x at once, and back to 1x only when it has left the tablet fully. A lag that happens in one
  direction only is likely this (record 117).
- **Test with a real drag, not only scripted moves.** Script moves did not show the 3 fps stutter;
  a virtual-mouse drag across the edge did (record 117).
- **Fewer tablet pixels beat a lower scale.** Running the tablet at a lower resolution at 1x, the
  same size as 175 %, removed the drag spike; a lower scale at full resolution did not (record 118).
- **Never re-add the display quickly after removing it.** The guard waits 8 s (record 115).
- **`make update` restarts the UScreen Pro window, which reopens on the laptop screen.** Move it back
  before testing anything over it (record 116).
