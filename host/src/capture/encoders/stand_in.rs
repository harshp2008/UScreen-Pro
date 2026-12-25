//! An encoder used in place of the configured one, for this run of the daemon only.
//!
//! Record 134: on 25 Dec the daemon started right after GNOME Shell had crashed, the VA-API test
//! frame failed twice in four seconds ("No VA display found"), and the daemon saved
//! `encoder = "libx264"` to the config. A minute later VA-API worked again, but the config said
//! libx264 from then on: the stream became 14-slice software video at 90 fps, ffmpeg took two
//! thirds of a core, and the tablet began flashing grey bands, each exactly one x264 slice.
//!
//! So a failed test frame no longer changes the config. The daemon keeps the configured encoder
//! on disk, uses a working one meanwhile, and asks the configured one again each time the virtual
//! display is about to be created (a tablet connecting), at most once a minute. The config only
//! changes when the owner changes it.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a failed configured encoder is left alone before it is tried again.
pub const RECHECK_AFTER: Duration = Duration::from_secs(60);

/// The configured encoder that failed, what is used meanwhile, why, and when it was last tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandIn {
    /// What the config (or the device profile) asks for.
    pub configured: String,
    /// What the daemon encodes with until `configured` works again.
    pub using: String,
    /// ffmpeg's own reason for the last failure.
    pub reason: String,
    /// When `configured` last failed its test frame.
    pub failed_at: Instant,
}

/// What to do when a pipeline is about to start with `configured`.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// No stand-in for this encoder: use it.
    UseConfigured,
    /// The stand-in, without asking again (it failed less than [`RECHECK_AFTER`] ago).
    UseStandIn(String),
    /// Test the configured encoder again, then [`State::after_recheck`].
    Recheck,
}

/// The stand-in, if there is one. Kept apart from the global so the rules can be tested.
#[derive(Default, Debug)]
pub struct State {
    current: Option<StandIn>,
}

impl State {
    /// Remembers that `configured` failed and `using` replaces it.
    pub fn note(&mut self, configured: &str, using: &str, reason: &str, now: Instant) {
        self.current = Some(StandIn {
            configured: configured.to_string(),
            using: using.to_string(),
            reason: reason.to_string(),
            failed_at: now,
        });
    }

    /// The encoder to use for `configured` without testing anything.
    pub fn effective(&self, configured: &str) -> String {
        match &self.current {
            Some(s) if s.configured == configured => s.using.clone(),
            _ => configured.to_string(),
        }
    }

    /// What to do at the start of a pipeline that asks for `configured`.
    pub fn plan(&self, configured: &str, now: Instant) -> Plan {
        match &self.current {
            Some(s) if s.configured == configured => {
                if now.saturating_duration_since(s.failed_at) >= RECHECK_AFTER {
                    Plan::Recheck
                } else {
                    Plan::UseStandIn(s.using.clone())
                }
            }
            _ => Plan::UseConfigured,
        }
    }

    /// The outcome of testing `configured` again: back to it when it worked (the stand-in is
    /// dropped), otherwise the stand-in stays and the clock restarts. Returns the encoder to use.
    pub fn after_recheck(
        &mut self,
        configured: &str,
        result: Result<(), String>,
        now: Instant,
    ) -> String {
        match (&mut self.current, result) {
            (Some(s), Ok(())) if s.configured == configured => {
                self.current = None;
                configured.to_string()
            }
            (Some(s), Err(reason)) if s.configured == configured => {
                s.reason = reason;
                s.failed_at = now;
                s.using.clone()
            }
            _ => configured.to_string(),
        }
    }

    /// The stand-in in use, for status lines and the doctor.
    pub fn current(&self) -> Option<StandIn> {
        self.current.clone()
    }
}

/// The daemon's one stand-in state.
static STATE: Mutex<State> = Mutex::new(State { current: None });

/// Locks the daemon's state; a panic elsewhere cannot poison what is only a remembered name.
fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Records that `configured` failed its test frame and `using` stands in for it.
pub fn note(configured: &str, using: &str, reason: &str) {
    state().note(configured, using, reason, Instant::now());
}

/// The encoder to run for `configured` right now, without testing anything.
pub fn effective(configured: &str) -> String {
    state().effective(configured)
}

/// The stand-in in use, if any.
pub fn current() -> Option<StandIn> {
    state().current()
}

/// The encoder to start a new pipeline with: `configured`, or its stand-in, after testing
/// `configured` again when it last failed at least [`RECHECK_AFTER`] ago.
pub async fn for_new_pipeline(configured: &str) -> String {
    let plan = state().plan(configured, Instant::now());
    match plan {
        Plan::UseConfigured => configured.to_string(),
        Plan::UseStandIn(name) => name,
        Plan::Recheck => {
            let result = super::probe(configured).await;
            let ok = result.is_ok();
            let reason = result.as_ref().err().cloned().unwrap_or_default();
            let chosen = state().after_recheck(configured, result, Instant::now());
            if ok {
                tracing::info!("Encoder {} works again; using it from now on", configured);
            } else {
                tracing::info!(
                    "Encoder {} still fails ({}); keeping {} for now (the config still says {})",
                    configured,
                    reason,
                    chosen,
                    configured
                );
            }
            chosen
        }
    }
}

/// Tests of when the stand-in is used, tested again and dropped.
#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    /// Without a failure the configured encoder is used and nothing is tested.
    #[test]
    fn no_stand_in_means_the_configured_encoder() {
        let s = State::default();
        assert_eq!(s.effective("h264_vaapi"), "h264_vaapi");
        assert_eq!(s.plan("h264_vaapi", t0()), Plan::UseConfigured);
        assert!(s.current().is_none());
    }

    /// The 25 Dec case: VA-API failed at start, libx264 stands in, and within the first minute
    /// a new pipeline keeps libx264 without testing again.
    #[test]
    fn a_fresh_failure_uses_the_stand_in_without_testing() {
        let now = t0();
        let mut s = State::default();
        s.note("h264_vaapi", "libx264", "No VA display found", now);
        assert_eq!(s.effective("h264_vaapi"), "libx264");
        assert_eq!(
            s.plan("h264_vaapi", now + Duration::from_secs(30)),
            Plan::UseStandIn("libx264".into())
        );
    }

    /// A minute later the next pipeline tests VA-API again; it works, so it is used and the
    /// stand-in is gone for good.
    #[test]
    fn the_configured_encoder_comes_back_once_it_works() {
        let now = t0();
        let mut s = State::default();
        s.note("h264_vaapi", "libx264", "No VA display found", now);
        let later = now + RECHECK_AFTER;
        assert_eq!(s.plan("h264_vaapi", later), Plan::Recheck);
        assert_eq!(s.after_recheck("h264_vaapi", Ok(()), later), "h264_vaapi");
        assert_eq!(s.effective("h264_vaapi"), "h264_vaapi");
        assert!(s.current().is_none());
    }

    /// Still failing: the stand-in stays, the reason is updated and the next test waits another
    /// minute.
    #[test]
    fn a_second_failure_keeps_the_stand_in_and_restarts_the_clock() {
        let now = t0();
        let mut s = State::default();
        s.note("h264_vaapi", "libx264", "No VA display found", now);
        let later = now + RECHECK_AFTER;
        assert_eq!(
            s.after_recheck("h264_vaapi", Err("still broken".into()), later),
            "libx264"
        );
        let cur = s.current().unwrap();
        assert_eq!(cur.reason, "still broken");
        assert_eq!(cur.failed_at, later);
        assert_eq!(
            s.plan("h264_vaapi", later + Duration::from_secs(59)),
            Plan::UseStandIn("libx264".into())
        );
    }

    /// The owner picked another encoder (or a device profile names one): the stand-in is for
    /// the failed encoder only and never overrides a different choice.
    #[test]
    fn another_choice_is_never_overridden() {
        let mut s = State::default();
        s.note("h264_vaapi", "libx264", "x", t0());
        assert_eq!(s.effective("h264_nvenc"), "h264_nvenc");
        assert_eq!(s.plan("h264_nvenc", t0()), Plan::UseConfigured);
        assert_eq!(s.after_recheck("h264_nvenc", Ok(()), t0()), "h264_nvenc");
        assert!(s.current().is_some(), "the VA-API stand-in is untouched");
    }
}
