//! The tablet's own display: the highest refresh rate its panel supports.

use std::time::Duration;
use tokio::process::Command;

// PLATFORM(android): parses `dumpsys display`, whose `supportedModes [...]` lists each mode with `fps=` and `vsync=`
/// The highest refresh rate (Hz, rounded) that `dumpsys display` lists in any `supportedModes` entry.
///
/// Example line: `supportedModes [{id=1, width=1600, height=2560, fps=90.0, vsync=90.0, alternativeRefreshRates=[30.0, 60.0]}]`
/// gives 90. Values outside 24..=480 are ignored, and `None` means nothing usable was found.
pub fn parse_max_refresh(dumpsys: &str) -> Option<u32> {
    let mut best: Option<f32> = None;
    for line in dumpsys.lines() {
        let Some(start) = line.find("supportedModes [") else {
            continue;
        };
        let rest = &line[start..];
        for key in ["fps=", "vsync="] {
            let mut s = rest;
            while let Some(i) = s.find(key) {
                s = &s[i + key.len()..];
                let num: String = s
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let Ok(v) = num.parse::<f32>() {
                    if (24.0..=480.0).contains(&v) && best.map_or(true, |b| v > b) {
                        best = Some(v);
                    }
                }
            }
        }
    }
    best.map(|v| v.round() as u32)
}

/// Ask the tablet for its panel's highest refresh rate; `None` if adb could not tell within 4 s.
pub async fn max_refresh_hz(serial: &str) -> Option<u32> {
    let out = tokio::time::timeout(
        Duration::from_secs(4),
        Command::new("adb")
            .args(["-s", serial, "shell", "dumpsys", "display"])
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    parse_max_refresh(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::parse_max_refresh;

    /// The SM-X616B (Galaxy Tab S9 FE+) reports one 90 Hz mode with 30 and 60 as alternatives.
    #[test]
    fn reads_the_tablets_90hz_mode() {
        let s = "  mBaseDisplayInfo=DisplayInfo{\"Built-in Screen\", supportedModes [{id=1, parentModeId=-1, flags=, width=1600, height=2560, fps=90.0, vsync=90.0, synthetic=false, alternativeRefreshRates=[30.0, 60.0], supportedHdrTypes=[]}], renderFrameRate 90.0";
        assert_eq!(parse_max_refresh(s), Some(90));
    }

    /// Several modes: the highest wins, and nonsense values are ignored.
    #[test]
    fn picks_the_highest_mode() {
        let s = "supportedModes [{id=1, fps=60.0, vsync=60.0}, {id=2, fps=120.00001, vsync=120.00001}, {id=3, fps=9999.0}]";
        assert_eq!(parse_max_refresh(s), Some(120));
    }

    /// No modes listed: unknown, so nothing gets capped.
    #[test]
    fn unknown_without_modes() {
        assert_eq!(
            parse_max_refresh("Display Devices: size=1\nrenderFrameRate 60.0"),
            None
        );
    }
}
