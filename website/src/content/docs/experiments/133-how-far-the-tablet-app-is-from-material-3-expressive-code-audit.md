---
title: "133 How far the tablet app is from Material 3 Expressive (code audit)"
sidebar:
  order: 91
  label: "133 How far the tablet app is from Material 3 Expressive (co"
---

**Date**: 2026-12-25, 12:44 to 12:51 IST
**Branch**: `docs/burn-m3-audit` (from `origin/main` 92d447f)
**Kind**: audit only. No app code changed, nothing built, no device used, no new screenshots.
**Verdict**: 27 gaps (colour 6, type 5, shape 4, components 7, layout and states 3, motion 2). The theme is already
`MaterialExpressiveTheme` with the expressive motion scheme, so this is a token-and-component job, not a rewrite.

| Field | Value |
| :-- | :-- |
| **ID** | 133 |
| **Date** | 2026-12-25 (as written in the file) |
| **Build** | `92d447f` (as written in the file) |
| **Verdict** | 27 gaps (colour 6, type 5, shape 4, components 7, layout and states 3, motion 2). |
| **Raw results** | not recorded |

## What was tested

Work-queue item `burn-m3-audit` (the queued `m3-expressive-audit`), run unattended as a light run: read, write and git
only. Harsh, 25 Dec 01:24 IST: "All mobile apps must strictly follow Google 's MD3 expressive guidelines", with
UScreen Pro's green as the brand colour instead of blue.

### Machine and metadata

Main laptop, collected with commands at 12:47 IST:

```text
$ hostname                    user
$ lscpu                       Intel(R) Core(TM) Ultra 7 155H; 16 cores, 22 threads
$ free -h                     Mem: 22Gi total, 16Gi used, 6.6Gi available
$ /etc/os-release             Ubuntu 24.04.5 LTS
$ gnome-shell --version       GNOME Shell 46.0
$ uname -r                    7.0.0-56-generic
$ git --version               git version 2.43.0
$ uptime                      load average: 5.27, 2.85, 2.28 (20 claude processes; a heavy run beside this one)
```

- Repo: `harshp2008/UScreen-Pro`. Base and audited commit: `92d447f` (origin/main). The main checkout's uncommitted
  changes to `ActiveScreens.kt`, `ConnectionScreen.kt` and `SettingsSheet.kt` were **not** audited; line numbers are for
  92d447f.
- App: `android/` (package `com.uscreen`), Compose UI in `android/app/src/main/java/com/uscreen/ui/` (9 files, 2,603
  lines).
- Libraries (`android/app/build.gradle.kts:113-121`): Compose BOM **2025.09.00**, `material3` pinned to
  **1.5.0-alpha04**, `material-icons-extended`, `activity-compose` 1.8.2.
- Tools: none run. The search used `git grep`/`grep` on the worktree; gortex indexes the main checkout, whose
  uncommitted edits would have shifted line numbers.

### Sources

The Gateway app's M3 audit read the guidance the same morning (mcp-gateway, branch `docs/gateway-m3-audit`,
`docs/experiments/2026-12-25_0822_m3-audit.md`, "Sources"). This light run reuses that reading rather than fetch the
pages again; the links:

| What | Link |
| :--- | :--- |
| Compose Material 3 release notes | <https://developer.android.com/jetpack/androidx/releases/compose-material3> |
| Compose Material 3 guide | <https://developer.android.com/develop/ui/compose/designsystems/material3> |
| Colour roles | <https://m3.material.io/styles/color/roles> |
| Type scale and tokens | <https://m3.material.io/styles/typography/type-scale-tokens> |
| Shape (corner radius scale) | <https://m3.material.io/styles/shape/corner-radius-scale> |
| Button groups, chips, cards, lists, dialogs | `https://m3.material.io/components/{button-groups,chips,cards,lists,dialogs}/guidelines` |
| Loading indicator | <https://m3.material.io/components/loading-indicator/overview> |
| Window size classes, spacing | <https://m3.material.io/foundations/layout/applying-layout/window-size-classes> |

What matters here, from that reading: **material3 1.5.0 is the latest stable** (18 Nov 2026); 1.6.0-alpha03 is the
newest alpha. In 1.5.0, `MaterialExpressiveTheme`, `ButtonGroup`, `ToggleButton`, flexible top app bars, the expressive
`ListItem` and `SplitButton` are stable; `LoadingIndicator` and `MaterialShapes` are still experimental. Baseline type:
titleLarge 22, titleMedium 16, titleSmall 14, bodyLarge 16, bodyMedium 14, bodySmall 12, labelLarge 14, labelMedium 12,
labelSmall 11 sp. Baseline shape scale: extraSmall 4, small 8, medium 12, large 16, extraLarge 28 dp (Expressive adds
largeIncreased 20, extraLargeIncreased 32, extraExtraLarge 48). Minimum touch target 48 dp. M3 has no warning or
success role; extra meanings go in custom colours mapped onto the role system.

### What the app does today

- `ui/Theme.kt:179-198`: `MaterialExpressiveTheme` with `MotionScheme.expressive()`, a hand-made colour scheme from the
  desktop GUI's CSS tokens (green primary `#34D399` dark / `#047857` light), a shrunken type scale and the desktop radius
  scale. `CalmMotion` (`Theme.kt:206-214`) swaps in `MotionScheme.standard()` for dense rows. No dynamic colour (right:
  the brand green must win).
- Screens: onboarding wizard (`Onboarding.kt`), connection screen with overlays (`ConnectionScreen.kt`,
  `HostOverlays.kt`, `LinkChange.kt`), touchpad (`ActiveScreens.kt`), settings as a full-screen dialog of collapsible
  cards (`SettingsSheet.kt`, `SettingsParts.kt`), the wireless pairing guide (`PairingGuideScreen.kt`).
- Components used (call counts): `Button` 9, `Surface` 8, `AnimatedVisibility` 8, `OutlinedButton` 4,
  `CircularProgressIndicator` 3, `Slider` 2, `Switch` 1, `SegmentedButton` 1, `FilterChip` 1, `IconButton` 1. No
  `Scaffold`, top app bar, `ListItem`, `Card`, snackbar or loading indicator.
- Text sizes are mostly literals: **73 `fontSize = N.sp`** in the UI files (11 sp ×17, 12 ×9, 13 ×9, 14 ×14, 15 ×4,
  16 ×1, 20 ×5, 22 ×4, 42 ×1) against the theme's type roles. 25 `Color(0x…)` literals and 11 `RoundedCornerShape(…)`
  literals sit outside `Theme.kt`.

Existing screenshots (from before this audit, not retaken): `docs/assets/screenshots/` has the desktop GUI only
(`dark-device.png`, `light-settings.png`, …). The tablet app's screenshots are in record 132 (`132_ux_audit_tablet_apps.md`,
branch `docs/ux-audit-2026-12-24-devices`), not on main.

### Gap list

Size: **S** under an hour, **M** a few hours, **L** a day or more. "Breaks" is what a fix would change or risk.

### Colour (C)

| # | Gap | Where | Size | Breaks |
| :--- | :--- | :--- | :--- | :--- |
| C1 | Only part of the scheme is set: `tertiaryContainer`, `onTertiaryContainer`, `errorContainer`, `onErrorContainer`, `inverse*`, `surfaceDim`, `surfaceBright`, `scrim` and the fixed roles keep the **baseline purple** defaults. Any component that reaches for them (a tertiary or error container, a snackbar's inverse surface) comes out purple. | `ui/Theme.kt:86-135` | S | nothing; fills holes. Generate the full scheme from the green seed (Material Theme Builder, "expressive" variant) and keep `#047857` / `#34D399` as primary. |
| C2 | `tertiary` is the success green (`p.ok`), a third green beside primary and secondary. M3: tertiary is a *contrasting* accent. | `ui/Theme.kt:95`, `:121` | S | anything Material tints tertiary changes hue; `Ok` itself is not used in `ui/`. |
| C3 | `secondary` is near-white mint in dark (`#CFE9DB`) and near-black in light (`#0B2A1D`): it reads as on-surface, not as a secondary accent. | `ui/Theme.kt:91`, `:117` | S | secondary-tinted controls (none found by name) |
| C4 | Hard-coded reds outside the scheme: `0xFFEF5350` "Host Offline" title and icon, `0xFFD32F2F` and `0xD9B71C1C` banners. Should be `error` / `errorContainer`. | `ui/Onboarding.kt:326`, `:330`; `ui/ConnectionScreen.kt:367`, `:404` | S | look of the offline and error states (wanted) |
| C5 | A second copy of the brand green, `GuideGreen = 0xFF047857`, ignores dark mode. | `ui/PairingGuideScreen.kt:50-51` | S | pairing guide colours in dark mode (wanted) |
| C6 | `Warn` (`#F2C46D` / `#7A5900`) is a custom colour with no container/on-container pair and no harmonisation; used 6 times as plain text tint. | `ui/Theme.kt:40`, `ui/Onboarding.kt:353` | S | define warn + onWarn + warnContainer as a documented custom colour (M3 "custom colours"). |

Overlays drawn on the video (`ConnectionScreen.kt:340`, `:396`, `:437`, `:462`, `:481`, `HostOverlays.kt:67`, `:137`,
`LinkChange.kt:50`, `:69`, the touchpad in `ActiveScreens.kt:147-221`) use black/white alpha on purpose so they read
over any picture. Counted as **deviations with a reason**, not gaps; `scrim` would be the role to name them by.

### Type (T)

| # | Gap | Where | Size | Breaks |
| :--- | :--- | :--- | :--- | :--- |
| T1 | The whole scale is 2 sp under baseline (titleLarge 20, titleMedium 14, bodyLarge 14, bodyMedium 12, bodySmall 11, labelLarge 12, labelSmall 10), copied from the desktop's 12 px base. | `ui/Theme.kt:160-172` | M | every screen gets taller; settings rows may wrap. Restore baseline sizes. |
| T2 | 73 literal `fontSize`s bypass the roles; e.g. switch-row title 14 over description **11 sp**. | `ui/SettingsParts.kt:141-142`, `ui/SettingsSheet.kt` (28 literals) | M | layout of every row; do it with T1 |
| T3 | Page titles are 20 sp Bold literals, not `headlineSmall`/`titleLarge`; Bold is not in the M3 weights (400/500, emphasized for emphasis). | `ui/SettingsSheet.kt:122`, `ui/PairingGuideScreen.kt:76`, `ui/Onboarding.kt:330`, `:353` | S | none |
| T4 | The 42 sp wizard heading has no role (`displaySmall` is 36, `headlineLarge` 32). | `ui/Onboarding.kt:311` | S | wizard heading size |
| T5 | Emphasized styles (Expressive's main type tool) are not used anywhere; section titles fake emphasis with SemiBold. | `ui/SettingsParts.kt:106` | S | none |

### Shape (S)

| # | Gap | Where | Size | Breaks |
| :--- | :--- | :--- | :--- | :--- |
| S1 | Shape scale is the desktop's: small 6, medium 8, large 12, extraLarge 12 (baseline 8 / 12 / 16 / 28). Dialogs, sheets and menus get 12 dp where M3 gives 28. | `ui/Theme.kt:141-147` | S | every rounded component looks rounder (wanted) |
| S2 | Literal radii (8, 12, 16, 6 dp) instead of `MaterialTheme.shapes`. | `ui/ConnectionScreen.kt:341`, `:405`, `:438`, `:461`, `:480`; `ui/SettingsParts.kt:90`, `:98`; `ui/PairingGuideScreen.kt:78`; `ui/LinkChange.kt:70`; `ui/ActiveScreens.kt:175-176` | S | none |
| S3 | No shape morphing: Expressive buttons and toggle buttons change shape on press/selection; the app uses fixed-shape `Button` and `FilterChip`. | `ui/SettingsParts.kt:160`, `ui/Onboarding.kt:341-403` | M | comes with K2/K3 |
| S4 | No Expressive shape tokens (`largeIncreased`, `extraLargeIncreased`, `extraExtraLarge`) set. | `ui/Theme.kt:141` | S | none |

### Components (K)

| # | Gap | Where | Size | Breaks |
| :--- | :--- | :--- | :--- | :--- |
| K1 | Settings is a hand-made full-screen `Dialog` with a floating close `IconButton`, no top app bar. M3: a full-screen dialog has a top app bar with close and title; Expressive offers the flexible (medium/large) top app bar that collapses on scroll. | `ui/SettingsParts.kt:60-73`, `ui/SettingsSheet.kt:112-123` | M | the drag-vs-scroll fix in `FullScreenPage`'s comment must be kept (no sheet) |
| K2 | Mutually exclusive options are `FilterChip` rows that wrap (`FlowRow`). M3 Expressive: single-select is a connected `ButtonGroup` of `ToggleButton`s, which must not wrap; filter chips are for filtering content. | `ui/SettingsParts.kt:150-166` (`ChipChoice`) | M | rows with many options need a menu instead of a group |
| K3 | The input-mode `SingleChoiceSegmentedButtonRow`: Expressive replaces segmented buttons with connected button groups. | `ui/SettingsSheet.kt:134-139` | S | none |
| K4 | `CircularProgressIndicator` for waits under ~5 s; Expressive's `LoadingIndicator` (experimental in 1.5.0) is the indeterminate wait. | `ui/HostOverlays.kt:96`, `:143`, `ui/Onboarding.kt:369` | S | opt-in to an experimental API |
| K5 | Settings sections are collapsible `Surface`s, closed by default: M3 lists show rows, and Expressive's segmented `ListItem` groups do the card look. Collapsed sections hide settings. | `ui/SettingsParts.kt:80-125` | L | the whole settings page; needs a design call (Q2) |
| K6 | Switch rows are a `Row` of two `Text`s and a `Switch`, not `ListItem` (headline bodyLarge, supporting bodyMedium, 56-72 dp row). | `ui/SettingsParts.kt:129-146` | M | with K5 |
| K7 | Library: `material3:1.5.0-alpha04` on BOM 2025.09.00; 1.5.0 stable is out. | `android/app/build.gradle.kts:113-118` | S | API renames between alpha04 and stable; needs a build and the unit tests |

### Layout and states (L)

| # | Gap | Where | Size | Breaks |
| :--- | :--- | :--- | :--- | :--- |
| L1 | Minimum touch target lowered to **40 dp** for the whole settings page; M3 minimum is 48 dp. | `ui/SettingsSheet.kt:114` | S | settings page grows; an accessibility gain |
| L2 | One column on a tablet (Tab S9 FE+, expanded width): no window size class; M3 goes to two panes from 840 dp (settings: list + detail). | `ui/SettingsSheet.kt:116-121` | L | layout of settings |
| L3 | Padding 24 dp sides / 8 dp top, 16 dp gaps: not on M3's 16/24 margins per size class (compact 16, medium/expanded 24). Small. | `ui/SettingsSheet.kt:120` | S | none |

### Motion (M)

| # | Gap | Where | Size | Breaks |
| :--- | :--- | :--- | :--- | :--- |
| M1 | `AnimatedVisibility` with default `fadeIn() + expandVertically()` specs instead of `MaterialTheme.motionScheme` springs (`defaultSpatialSpec`, `fastEffectsSpec`). The expressive scheme is set but nothing reads it except Material components. | `ui/SettingsParts.kt:116-120`; 6 more in `ConnectionScreen.kt`, 1 in `HostOverlays.kt` | S | timing of reveals |
| M2 | No predictive back: one `BackHandler`, no `PredictiveBackHandler`, settings dialog closes without the back preview. | `ui/ConnectionScreen.kt:175` | M | back behaviour in immersive mode; test on the tablet |

### Count

27 gaps: colour 6, type 5, shape 4, components 7, layout and states 3, motion 2. S: 18, M: 7, L: 2 (K5 and L2).


## Result

### Deviations to keep (with reason)

- Video overlays in black/white alpha (listed under Colour): they sit on an arbitrary picture, where tonal surfaces
  would vanish. Name them by `scrim` / `inverseSurface` when touched.
- No dynamic colour: the brand green is the point (Harsh's rule).
- Calm motion on dense rows (`CalmMotion`): M3 itself says to use the standard scheme for utility UI; keep it.

### Suggested fix order (one queued run)

1. C1-C6 and S1, S4, K7 in `Theme.kt` and the build file (backend-first in spirit: tokens before screens). One build,
   unit tests, screenshots.
2. T1-T5 with the literal clean-up (T2, S2), screen by screen.
3. K2/K3 (button groups), K4, M1, L1.
4. K1, K5/K6, L2 after Harsh answers Q2. M2 last, on the tablet.

### Questions for Harsh (NEEDS_HARSH, nothing is blocked)

- **Q1 Type size.** Example: a switch row is 14 sp over 11 sp today; M3 is 16 over 14. Settings would be ~25 % longer.
  *Suggested:* go to baseline (16/14); the tablet has the room.
- **Q2 Collapsed settings sections.** Today every section starts closed. *Suggested:* open lists in M3 segmented
  `ListItem` groups, and two panes on the tablet (list left, detail right).
- **Q3 Desktop parity.** The theme comment says it matches the desktop GUI's radius and 12 px text. M3 on the tablet
  means the two drift. *Suggested:* the tablet follows M3; keep only the colour tokens shared.

### Choices (with how to undo)

1. Audited `origin/main` 92d447f in a worktree, not the main checkout (which has uncommitted UI edits). Undo: rerun the
   counts on the main checkout once those edits land.
2. Reused the Gateway audit's same-day reading of m3.material.io instead of fetching again (light run). Undo: re-read
   the pages in the fix run before designing.
3. Video overlays counted as deviations, not gaps. Undo: move them into the Colour table.

### Revert

Documentation only: `git revert` the commits of this record on `docs/burn-m3-audit`, or close its PR.

### Done / To do / Bugs

- [x] Library versions, theme, type, shape, colour roles, components and motion read from code at 92d447f.
- [x] Gap list with file:line, size and what breaks; fix order; questions.
- [ ] Not done (light run): fetch the guidance pages again; screenshots (none on main for the tablet app).
- Bugs found: none functional. C1 (baseline purple in unset roles) is a latent look bug.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/133_m3_expressive_audit_android.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/133_m3_expressive_audit_android.md)
