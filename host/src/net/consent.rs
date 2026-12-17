//! Record 111: the phone or tablet decides whether it is used as a display.
//!
//! Before the daemon starts a virtual display for a device, or opens the app on it, it asks the
//! app with an ordered broadcast to [`APP_LINK_CONSENT_RECEIVER`]. That receiver is guarded by
//! the DUMP permission, so only adb's shell (and the system) can ask; other apps on the device
//! cannot. The app answers in the broadcast's result data:
//!
//! - `allow`: auto-connect is on, or the user tapped Connect on the device.
//! - `ask`: auto-connect is off. The app has posted a "Use as a second screen?" notification and
//!   the daemon waits until the user taps Connect there.
//! - `stopped`: the user tapped Disconnect on the device. The daemon leaves the device alone until
//!   the user opens UScreen on it again.
//!
//! An app older than this record has no receiver, so the broadcast comes back with no data. That
//! is [`Consent::Legacy`] and keeps the old behaviour, so an old app is not locked out before the
//! daemon's own version check has updated it.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tokio::process::Command;
use tracing::{info, warn};

use crate::net::adb::APP_LINK_CONSENT_RECEIVER;

/// What the device said about being used as a display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    /// Go ahead.
    Allow,
    /// Auto-connect is off; the device is asking its user.
    Ask,
    /// The user tapped Disconnect on the device.
    Stopped,
    /// The app is too old to answer (or is not installed): behave as before this record.
    Legacy,
}

impl Consent {
    /// Whether the daemon may start a display on the device and open the app.
    pub fn permits(self) -> bool {
        matches!(self, Consent::Allow | Consent::Legacy)
    }
}

/// How long one answer is reused. Short, so a tap on Disconnect or Connect is seen within seconds.
const CACHE_FOR: Duration = Duration::from_secs(4);

fn cache() -> &'static Mutex<HashMap<String, (Consent, Instant)>> {
    static C: OnceLock<Mutex<HashMap<String, (Consent, Instant)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn last_logged() -> &'static Mutex<HashMap<String, Consent>> {
    static C: OnceLock<Mutex<HashMap<String, Consent>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// This computer's name as the device shows it ("Second screen for <name>"): the kernel host
/// name, cut down to characters that are safe inside a quoted remote shell word.
pub fn computer_name() -> String {
    let raw = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    sanitize_name(raw.trim())
}

/// Keeps letters, digits, space, dot, dash and underscore, at most 40 characters; "this computer"
/// when nothing is left.
pub fn sanitize_name(raw: &str) -> String {
    let s: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_'))
        .take(40)
        .collect();
    let s = s.trim().to_string();
    if s.is_empty() {
        "this computer".to_string()
    } else {
        s
    }
}

/// Reads the answer out of `am broadcast` output (`Broadcast completed: result=-1, data="allow"`).
pub fn parse_answer(out: &str) -> Consent {
    let Some(i) = out.find("data=\"") else {
        return Consent::Legacy;
    };
    let rest = &out[i + 6..];
    let word = rest.split('"').next().unwrap_or("");
    match word {
        "allow" => Consent::Allow,
        "ask" => Consent::Ask,
        "stopped" => Consent::Stopped,
        _ => Consent::Legacy,
    }
}

/// The shell command that asks the app. `LINK_QUERY` is an action name the app declares, not its package ID, so it
/// keeps the `com.uscreen` prefix; the receiver is addressed by the app's own ID.
fn query_command(computer: &str) -> String {
    format!("am broadcast -n {APP_LINK_CONSENT_RECEIVER} -a com.uscreen.LINK_QUERY --es host '{computer}'")
}

/// Asks the device, reusing an answer younger than a few seconds. A failed adb call keeps the
/// last answer (or [`Consent::Legacy`] when there is none), so a hiccup does not tear a working
/// display down.
pub async fn query(serial: &str) -> Consent {
    if let Ok(c) = cache().lock() {
        if let Some((answer, at)) = c.get(serial) {
            if at.elapsed() < CACHE_FOR {
                return *answer;
            }
        }
    }
    let cmd = query_command(&computer_name());
    let out = tokio::time::timeout(
        Duration::from_secs(4),
        Command::new("adb")
            .args(["-s", serial, "shell", &cmd])
            .output(),
    )
    .await;
    let answer = match out {
        Ok(Ok(o)) if o.status.success() => parse_answer(&String::from_utf8_lossy(&o.stdout)),
        _ => {
            let prev = cache()
                .lock()
                .ok()
                .and_then(|c| c.get(serial).map(|e| e.0))
                .unwrap_or(Consent::Legacy);
            warn!(
                "Could not ask {} whether it may be used as a display; keeping {:?}",
                serial, prev
            );
            prev
        }
    };
    if let Ok(mut c) = cache().lock() {
        c.insert(serial.to_string(), (answer, Instant::now()));
    }
    if let Ok(mut l) = last_logged().lock() {
        if l.get(serial) != Some(&answer) {
            l.insert(serial.to_string(), answer);
            match answer {
                Consent::Allow => info!("{} allows being used as a display", serial),
                Consent::Ask => info!(
                    "{} has auto-connect off: waiting for Connect on the device before starting a display",
                    serial
                ),
                Consent::Stopped => info!(
                    "{} was disconnected on the device: leaving it alone until UScreen is opened there",
                    serial
                ),
                Consent::Legacy => info!(
                    "{}: the app does not answer the display question (older than record 111); behaving as before",
                    serial
                ),
            }
        }
    }
    answer
}

/// Forgets the cached answer, so the next [`query`] asks the device again.
pub fn forget(serial: &str) {
    if let Ok(mut c) = cache().lock() {
        c.remove(serial);
    }
}

/// Tests for parsing the device's answer and the computer name.
#[cfg(test)]
mod tests {
    use super::*;

    /// A short component name such as `com.uscreen/.LinkConsentReceiver` would ask the original UScreen (or an old
    /// build), not this app, and every tablet would look like a pre-record-111 one.
    #[test]
    fn the_question_goes_to_this_apps_receiver() {
        let cmd = query_command("laptop");
        let expected = format!(
            "am broadcast -n {}/com.uscreen.LinkConsentReceiver ",
            crate::net::adb::APP_PACKAGE
        );
        assert!(cmd.starts_with(&expected), "{cmd}");
    }

    #[test]
    fn parses_each_answer() {
        assert_eq!(
            parse_answer("Broadcasting: Intent\nBroadcast completed: result=-1, data=\"allow\"\n"),
            Consent::Allow
        );
        assert_eq!(
            parse_answer("Broadcast completed: result=0, data=\"ask\""),
            Consent::Ask
        );
        assert_eq!(
            parse_answer("Broadcast completed: result=0, data=\"stopped\""),
            Consent::Stopped
        );
    }

    #[test]
    fn no_receiver_is_legacy() {
        assert_eq!(
            parse_answer("Broadcast completed: result=0\n"),
            Consent::Legacy
        );
        assert_eq!(parse_answer(""), Consent::Legacy);
        assert_eq!(
            parse_answer("Broadcast completed: result=0, data=\"x\""),
            Consent::Legacy
        );
    }

    #[test]
    fn only_allow_and_legacy_permit() {
        assert!(Consent::Allow.permits());
        assert!(Consent::Legacy.permits());
        assert!(!Consent::Ask.permits());
        assert!(!Consent::Stopped.permits());
    }

    #[test]
    fn names_are_shell_safe() {
        assert_eq!(sanitize_name("harsh"), "harsh");
        assert_eq!(sanitize_name("a'b;rm -rf $HOME"), "abrm -rf HOME");
        assert_eq!(sanitize_name("   "), "this computer");
        assert_eq!(sanitize_name(&"x".repeat(60)).len(), 40);
    }
}
