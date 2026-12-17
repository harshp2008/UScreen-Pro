//! The wait between relaunches of the tablet app.
//!
//! When the UScreen app is not running on a tablet, the adb monitor opens it again, and doubles
//! the wait before the next try (5 s, 10 s, 20 s, ... up to 10 minutes) so a tablet whose app
//! cannot start is not hammered with `am start` every few seconds.
//!
//! The wait drops back to 5 s once the app is seen running, but only when it has stayed up for
//! the whole current wait. Without that condition an app that crashes a moment after each launch
//! reset the wait on every watchdog tick that happened to catch it alive, so the doubling never
//! got past the first step and the tablet was relaunched every few seconds forever. (Same fix as
//! upstream UScreen 1.2.17.)

use std::time::Duration;

/// First wait after a relaunch, and the wait an app that stays up returns to.
pub(super) const RELAUNCH_WAIT_START: Duration = Duration::from_secs(5);
/// Upper bound of the doubling wait between relaunches (10 minutes).
pub(super) const RELAUNCH_WAIT_MAX: Duration = Duration::from_secs(600);

/// The wait to keep after the watchdog saw the app running, `since_relaunch` after the last
/// relaunch. Back to the start only once the app has outlived the current wait.
pub(super) fn wait_after_seen_running(wait: Duration, since_relaunch: Duration) -> Duration {
    if since_relaunch >= wait {
        RELAUNCH_WAIT_START
    } else {
        wait
    }
}

/// The wait after one more relaunch.
pub(super) fn next_wait(wait: Duration) -> Duration {
    (wait * 2).min(RELAUNCH_WAIT_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: fn(u64) -> Duration = Duration::from_secs;

    #[test]
    fn doubles_up_to_the_cap() {
        let mut w = RELAUNCH_WAIT_START;
        let mut seen = vec![];
        for _ in 0..10 {
            w = next_wait(w);
            seen.push(w.as_secs());
        }
        assert_eq!(seen, [10, 20, 40, 80, 160, 320, 600, 600, 600, 600]);
    }

    #[test]
    fn an_app_that_stays_up_resets_the_wait() {
        assert_eq!(wait_after_seen_running(S(40), S(40)), RELAUNCH_WAIT_START);
        assert_eq!(wait_after_seen_running(S(40), S(300)), RELAUNCH_WAIT_START);
    }

    #[test]
    fn an_app_caught_alive_just_after_a_relaunch_keeps_the_wait() {
        // Relaunched 6 s ago with a 40 s wait: one watchdog tick later it is up, but that says
        // nothing about whether it will crash again in a second.
        assert_eq!(wait_after_seen_running(S(40), S(6)), S(40));
    }

    /// The case the fix is for: the app dies ~2 s after every launch, and the 6 s watchdog
    /// sometimes catches it alive. The wait must still grow.
    #[test]
    fn a_crash_loop_backs_off() {
        let tick = S(6);
        let mut wait = RELAUNCH_WAIT_START;
        let mut since = S(60); // the monitor starts with the last relaunch a minute ago
        let mut relaunches = 0;
        for i in 0..200 {
            // Alive only on the first tick after a relaunch (it crashes 2 s after that).
            let alive = since <= tick && i % 2 == 0;
            if alive {
                wait = wait_after_seen_running(wait, since);
            } else if since >= wait {
                since = Duration::ZERO;
                wait = next_wait(wait);
                relaunches += 1;
            }
            since += tick;
        }
        // 200 ticks = 20 minutes. Without the fix the wait kept falling back to 5 s and this
        // relaunched every two or three ticks, dozens of times.
        assert!(
            relaunches < 15,
            "relaunched {relaunches} times in 20 minutes"
        );
        assert!(wait >= S(320), "wait only grew to {wait:?}");
    }
}
