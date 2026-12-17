//! "A newer release exists" — nothing more.
//!
//! This deliberately does not download or install anything. On Linux the
//! package manager is the update mechanism, and a daemon that overwrites its
//! own binary behind the package manager's back is how systems end up in
//! states nobody can explain. So the daemon only asks GitHub what the latest
//! tag is, and the tray icon and `uscreen doctor` say so if it is newer.
//!
//! Uses curl rather than an HTTP client crate: one HTTPS GET a day is not
//! worth a dependency tree, and curl is on every system this runs on.

use std::time::Duration;
use tokio::sync::watch;
use tracing::{debug, info};

/// GitHub API endpoint listing UScreen Pro's releases, newest first.
///
/// This pointed at the upstream UScreen repository until 17 Dec 2026. It then read `/releases/latest`, which GitHub
/// answers with the newest *stable* release only, so a tester on an alpha would never hear about the next alpha.
/// The list holds prereleases too; [`pick_newest`] keeps the ones this build's channel should see. A repository with
/// no published release answers an empty list, which reads as "nothing newer".
const RELEASES_API: &str =
    "https://api.github.com/repos/harshp2008/UScreen-Pro/releases?per_page=30";
/// Human-readable page the update notice points to (lists prereleases as well as stable releases).
pub const RELEASES_PAGE: &str = "https://github.com/harshp2008/UScreen-Pro/releases";

/// Delay before the first check, so startup is not spent waiting on the
/// network, and the interval between checks after that.
const FIRST_CHECK: Duration = Duration::from_secs(30);
/// Time between update checks after the first one.
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Version string of a newer release, if one exists.
pub type Available = Option<String>;

/// This build's semantic version (from Cargo).
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// One identifier of a prerelease tag (`alpha`, `1`): numbers sort below words and by value, as semver says.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PreId {
    Num(u64),
    Word(String),
}

/// A parsed version: `1.3.0` or `1.3.0-alpha.1`. A leading `v` and any `+build` part are ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    core: (u64, u64, u64),
    /// Prerelease identifiers; empty for a stable release.
    pre: Vec<PreId>,
}

impl Version {
    /// `None` for anything that is not `X.Y.Z` with an optional `-pre`, so a malformed tag can never look like an
    /// upgrade.
    fn parse(v: &str) -> Option<Self> {
        let v = v.trim().trim_start_matches('v');
        let v = v.split('+').next()?;
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (v, None),
        };
        let mut parts = core.split('.');
        let mut num = || parts.next()?.parse::<u64>().ok();
        let core = (num()?, num()?, num()?);
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre {
            None => Vec::new(),
            Some(p) => p
                .split('.')
                .map(|id| {
                    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
                        None
                    } else if let Ok(n) = id.parse::<u64>() {
                        Some(PreId::Num(n))
                    } else {
                        Some(PreId::Word(id.to_string()))
                    }
                })
                .collect::<Option<Vec<_>>>()?,
        };
        Some(Version { core, pre })
    }

    fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    /// Semver precedence: the core first; for the same core a stable release is above any prerelease, and
    /// prereleases compare identifier by identifier, a shorter list being lower when the rest are equal.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering::*;
        self.core
            .cmp(&other.core)
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Equal,
                (true, false) => Greater,
                (false, true) => Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

/// True when `candidate` is a strictly higher version than `current`. An unparseable candidate is never newer.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (Version::parse(candidate), Version::parse(current)) {
        (Some(c), Some(cur)) => c > cur,
        (Some(_), None) => true,
        _ => false,
    }
}

/// From the release list JSON, the tag of the highest release this build's channel should see: a stable build sees
/// stable releases only, a prerelease build (an alpha or beta) sees prereleases as well. Drafts are skipped.
fn pick_newest(body: &str, current: &str) -> Option<String> {
    let list: serde_json::Value = serde_json::from_str(body).ok()?;
    let wants_pre = Version::parse(current).is_some_and(|v| v.is_prerelease());
    list.as_array()?
        .iter()
        .filter(|r| !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(|r| {
            let tag = r.get("tag_name")?.as_str()?;
            let v = Version::parse(tag)?;
            let marked_pre = r
                .get("prerelease")
                .and_then(|p| p.as_bool())
                .unwrap_or(false);
            (wants_pre || (!v.is_prerelease() && !marked_pre)).then(|| (v, tag.to_string()))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, tag)| tag)
}

/// Fetch the newest release tag for this build's channel from GitHub with a short timeout; `None` on any failure or
/// when no release fits.
pub async fn latest_release_tag() -> Option<String> {
    let out = tokio::process::Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "4",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: uscreen/{}", current_version()),
            RELEASES_API,
        ])
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        debug!("update check: curl exited {}", out.status);
        return None;
    }
    pick_newest(&String::from_utf8_lossy(&out.stdout), current_version())
}

/// Runs for the life of the daemon, publishing the newer version (if any) on
/// `tx`. Failures are silent at info level and below: no network is not an
/// error condition for a second-screen daemon.
pub async fn run(tx: watch::Sender<Available>) {
    tokio::time::sleep(FIRST_CHECK).await;
    loop {
        if let Some(tag) = latest_release_tag().await {
            let latest = tag.trim_start_matches('v').to_string();
            if is_newer(&latest, current_version()) {
                info!(
                    "A newer release is available: {} (running {}). {}",
                    latest,
                    current_version(),
                    RELEASES_PAGE
                );
                let _ = tx.send(Some(latest));
            } else {
                debug!("update check: {} is current", current_version());
                let _ = tx.send(None);
            }
        }
        tokio::time::sleep(INTERVAL).await;
    }
}

/// Tests for version comparison and release list parsing.
#[cfg(test)]
mod tests {
    use super::*;

    /// A version is newer only if it is strictly greater; a leading `v` is ignored.
    #[test]
    fn version_comparison() {
        assert!(is_newer("1.1.0", "1.0.2"));
        assert!(is_newer("v1.1.0", "1.0.2"));
        assert!(is_newer("2.0.0", "1.9.9"));
        assert!(!is_newer("1.0.2", "1.0.2"));
        assert!(!is_newer("1.0.1", "1.0.2"));
        assert!(!is_newer("garbage", "1.0.2"));
        assert!(!is_newer("1.2", "1.0.2"));
        assert!(!is_newer("1.2.3.4", "1.0.2"));
    }

    /// Prereleases order as semver says: alpha.1 < alpha.2 < alpha.10 < beta < beta.1 < rc.1 < the release.
    #[test]
    fn prerelease_ordering() {
        let order = [
            "1.3.0-alpha.1",
            "1.3.0-alpha.2",
            "1.3.0-alpha.10",
            "1.3.0-beta",
            "1.3.0-beta.1",
            "1.3.0-rc.1",
            "1.3.0",
            "1.3.1-alpha.1",
        ];
        for w in order.windows(2) {
            assert!(
                is_newer(w[1], w[0]),
                "{} should be newer than {}",
                w[1],
                w[0]
            );
            assert!(
                !is_newer(w[0], w[1]),
                "{} should not be newer than {}",
                w[0],
                w[1]
            );
        }
        assert!(is_newer("1.3.0-alpha.1", "1.2.20"));
        assert!(!is_newer("1.3.0-alpha..1", "1.2.0"));
        assert!(!is_newer("1.3.0-al_pha", "1.2.0"));
        assert!(!is_newer("1.3.0+build.5", "1.3.0"));
    }

    const LIST: &str = r#"[
        {"tag_name":"v1.3.0-alpha.3","draft":true,"prerelease":true},
        {"tag_name":"v1.3.0-alpha.2","draft":false,"prerelease":true},
        {"tag_name":"v1.3.0-alpha.1","draft":false,"prerelease":true},
        {"tag_name":"v1.2.0","draft":false,"prerelease":false},
        {"tag_name":"nightly","draft":false,"prerelease":true}
    ]"#;

    /// An alpha build sees the newest published alpha; drafts and unparseable tags are skipped.
    #[test]
    fn alpha_build_sees_alphas() {
        assert_eq!(
            pick_newest(LIST, "1.3.0-alpha.1").as_deref(),
            Some("v1.3.0-alpha.2")
        );
        assert!(is_newer("1.3.0-alpha.2", "1.3.0-alpha.1"));
    }

    /// A stable build sees stable releases only, even when a higher prerelease exists.
    #[test]
    fn stable_build_ignores_prereleases() {
        assert_eq!(pick_newest(LIST, "1.1.0").as_deref(), Some("v1.2.0"));
        let only_pre = r#"[{"tag_name":"v2.0.0-alpha.1","draft":false,"prerelease":true}]"#;
        assert_eq!(pick_newest(only_pre, "1.1.0"), None);
        // A plain version tag marked as a prerelease on GitHub is a prerelease too.
        let marked = r#"[{"tag_name":"v2.0.0","draft":false,"prerelease":true}]"#;
        assert_eq!(pick_newest(marked, "1.1.0"), None);
    }

    /// No releases, an error object or invalid JSON give `None`.
    #[test]
    fn empty_or_bad_lists_give_nothing() {
        assert_eq!(pick_newest("[]", "1.3.0-alpha.1"), None);
        assert_eq!(pick_newest(r#"{"message":"Not Found"}"#, "1.3.0"), None);
        assert_eq!(pick_newest("not json", "1.3.0"), None);
    }
}
