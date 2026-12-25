use super::*;

/// Display mode with the given unplug and background settings.
fn policy(after_unplug: AfterUnplug, keep_in_background: bool) -> Policy {
    Policy {
        streams_video: true,
        after_unplug,
        keep_in_background,
    }
}

/// An attached tablet whose app has opened its input link.
fn attached(pol: Policy, t0: Instant) -> Presence {
    let mut p = Presence::new(pol);
    p.set_tablet(true, t0);
    p.set_link(
        Link {
            open: true,
            visible: None,
        },
        t0,
    );
    p
}

const fn up() -> Output {
    Output {
        screen: true,
        hold: false,
    }
}
const fn held() -> Output {
    Output {
        screen: false,
        hold: true,
    }
}
const fn gone() -> Output {
    Output {
        screen: false,
        hold: false,
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The old `keep_alive = false`: an unplug removes the display at once.
#[test]
fn unplug_with_keep_alive_off_removes_at_once() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::Remove, true), t0);
    assert_eq!(p.output(t0), up());
    p.set_tablet(false, t0 + secs(1));
    assert_eq!(p.output(t0 + secs(1)), gone());
    assert_eq!(p.next_change(t0 + secs(1)), None);
}

/// The old `keep_alive = true`: held until the tablet comes back, however long that is.
#[test]
fn unplug_with_no_limit_holds_until_the_tablet_returns() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldForever, true), t0);
    p.set_tablet(false, t0);
    assert_eq!(p.output(t0 + secs(86_400)), held());
    assert_eq!(p.next_change(t0), None);
    p.set_tablet(true, t0 + secs(86_400));
    assert_eq!(p.output(t0 + secs(86_400)), up());
}

/// N minutes: held, then removed when the time is up; the gate is woken at that moment.
#[test]
fn unplug_with_minutes_holds_then_removes() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldFor(secs(600)), true), t0);
    p.set_tablet(false, t0);
    assert_eq!(p.output(t0 + secs(599)), held());
    assert_eq!(p.next_change(t0 + secs(1)), Some(t0 + secs(600)));
    assert_eq!(p.output(t0 + secs(600)), gone());
    assert_eq!(p.next_change(t0 + secs(600)), None);
}

/// Plugged back in within the time: the display is a screen again and nothing is removed.
#[test]
fn replug_within_the_time_keeps_the_display() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldFor(secs(600)), false), t0);
    p.set_tablet(false, t0);
    p.set_link(Link::default(), t0);
    p.set_tablet(true, t0 + secs(60));
    // The app has not reconnected yet, but it gets the attach grace before it counts as gone.
    assert_eq!(p.output(t0 + secs(60)), up());
    p.set_link(
        Link {
            open: true,
            visible: None,
        },
        t0 + secs(63),
    );
    assert_eq!(p.output(t0 + secs(1000)), up());
}

/// The input link closes a few seconds before adb reports the unplug. The unplug rule must
/// apply, not the background rule, so a held display is not removed on the way out.
#[test]
fn link_closing_just_before_the_unplug_still_holds() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldForever, false), t0);
    p.set_link(Link::default(), t0);
    assert_eq!(p.output(t0 + secs(3)), up());
    p.set_tablet(false, t0 + secs(3));
    assert_eq!(p.output(t0 + secs(3)), held());
}

/// Background, keep: the display stays while the app is away (what the daemon did before).
#[test]
fn background_keep_keeps_the_display() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::Remove, true), t0);
    p.set_link(
        Link {
            open: true,
            visible: Some(false),
        },
        t0,
    );
    assert_eq!(p.output(t0 + secs(3600)), up());
    assert_eq!(p.next_change(t0), None);
}

/// Background, remove: the app says it left; the display goes after the short grace and comes
/// back when the app does.
#[test]
fn background_remove_removes_after_the_app_says_it_left() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldForever, false), t0);
    p.set_link(
        Link {
            open: false,
            visible: Some(false),
        },
        t0,
    );
    assert_eq!(p.output(t0 + secs(1)), up());
    assert_eq!(p.next_change(t0), Some(t0 + GRACE_TOLD));
    assert_eq!(p.output(t0 + GRACE_TOLD), gone());
    p.set_link(
        Link {
            open: true,
            visible: None,
        },
        t0 + secs(30),
    );
    assert_eq!(p.output(t0 + secs(30)), up());
}

/// An app that stays connected in the background (keep_connected_in_background) is still away.
#[test]
fn background_remove_counts_a_connected_app_that_said_it_left() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::Remove, false), t0);
    p.set_link(
        Link {
            open: true,
            visible: Some(false),
        },
        t0,
    );
    assert_eq!(p.output(t0 + GRACE_TOLD), gone());
    p.set_link(
        Link {
            open: true,
            visible: Some(true),
        },
        t0 + secs(10),
    );
    assert_eq!(p.output(t0 + secs(10)), up());
}

/// An older app says nothing: a link that closes counts after the longer grace.
#[test]
fn background_remove_counts_a_silent_close_after_the_longer_grace() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::Remove, false), t0);
    p.set_link(Link::default(), t0);
    assert_eq!(p.output(t0 + GRACE_DROPPED - secs(1)), up());
    assert_eq!(p.output(t0 + GRACE_DROPPED), gone());
}

/// A link that closes and reopens within the grace (Wi-Fi handover) removes nothing.
#[test]
fn a_quick_reconnect_removes_nothing() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::Remove, false), t0);
    p.set_link(Link::default(), t0);
    p.set_link(
        Link {
            open: true,
            visible: None,
        },
        t0 + secs(1),
    );
    assert_eq!(p.output(t0 + secs(60)), up());
    assert_eq!(p.next_change(t0 + secs(1)), None);
}

/// A second word from the app does not restart the grace.
#[test]
fn the_grace_counts_from_the_first_word() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::Remove, false), t0);
    p.set_link(
        Link {
            open: true,
            visible: Some(false),
        },
        t0,
    );
    p.set_link(
        Link {
            open: false,
            visible: Some(false),
        },
        t0 + secs(1),
    );
    assert_eq!(p.output(t0 + GRACE_TOLD), gone());
}

/// A tablet whose app never opens its link (closed, never launched) counts as not showing after
/// the attach grace.
#[test]
fn an_app_that_never_connects_counts_after_the_attach_grace() {
    let t0 = Instant::now();
    let mut p = Presence::new(policy(AfterUnplug::Remove, false));
    p.set_tablet(true, t0);
    assert_eq!(p.output(t0 + GRACE_ATTACH - secs(1)), up());
    assert_eq!(p.output(t0 + GRACE_ATTACH), gone());
}

/// Unplugging a tablet whose display was already removed for the background rule holds nothing.
#[test]
fn unplug_after_a_background_removal_holds_nothing() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldForever, false), t0);
    p.set_link(
        Link {
            open: false,
            visible: Some(false),
        },
        t0,
    );
    p.set_tablet(false, t0 + secs(30));
    assert_eq!(p.output(t0 + secs(30)), gone());
}

/// Touchpad and Stylus mode never have a display, keep-alive or not.
#[test]
fn touchpad_mode_has_no_display() {
    let t0 = Instant::now();
    let mut pol = policy(AfterUnplug::HoldForever, true);
    pol.streams_video = false;
    let mut p = attached(pol, t0);
    assert_eq!(p.output(t0), gone());
    p.set_tablet(false, t0);
    assert_eq!(p.output(t0), gone());
}

/// Switching to Touchpad mode while a display is held removes it.
#[test]
fn touchpad_mode_while_held_removes_the_display() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldForever, true), t0);
    p.set_tablet(false, t0);
    let mut pol = policy(AfterUnplug::HoldForever, true);
    pol.streams_video = false;
    p.set_policy(pol, t0 + secs(5));
    assert_eq!(p.output(t0 + secs(5)), gone());
}

/// A removed display stays removed when a longer keep-alive is chosen afterwards.
#[test]
fn a_longer_keep_alive_after_removal_brings_nothing_back() {
    let t0 = Instant::now();
    let mut p = attached(policy(AfterUnplug::HoldFor(secs(60)), true), t0);
    p.set_tablet(false, t0);
    assert_eq!(p.output(t0 + secs(61)), gone());
    p.set_policy(policy(AfterUnplug::HoldForever, true), t0 + secs(120));
    assert_eq!(p.output(t0 + secs(120)), gone());
    // Turning keep-alive off while held removes at once.
    let mut q = attached(policy(AfterUnplug::HoldForever, true), t0);
    q.set_tablet(false, t0);
    q.set_policy(policy(AfterUnplug::Remove, true), t0 + secs(5));
    assert_eq!(q.output(t0 + secs(5)), gone());
}

/// The settings map onto the policy: off, minutes, 0 for no limit.
#[test]
fn policy_from_the_settings() {
    let mut o = DeviceOptions::resolve(&crate::config::FileConfig::default(), None);
    assert_eq!(Policy::from_options(&o).after_unplug, AfterUnplug::Remove);
    assert!(Policy::from_options(&o).keep_in_background);
    o.keep_alive = true;
    assert_eq!(
        Policy::from_options(&o).after_unplug,
        AfterUnplug::HoldForever
    );
    o.keep_alive_minutes = 15;
    assert_eq!(
        Policy::from_options(&o).after_unplug,
        AfterUnplug::HoldFor(secs(900))
    );
    o.keep_display_in_background = false;
    assert!(!Policy::from_options(&o).keep_in_background);
}

/// The registry: a new connection resets what the app said; a superseded connection's close is
/// ignored; repeating the same word wakes no one.
#[test]
fn link_registry_follows_the_newest_connection() {
    let slot = 7001;
    let mut rx = link_rx(slot);
    link_opened(slot, 1);
    told_visible(slot, false);
    link_opened(slot, 2);
    assert_eq!(
        *rx.borrow_and_update(),
        Link {
            open: true,
            visible: None
        }
    );
    link_closed(slot, 1);
    assert!(!rx.has_changed().unwrap());
    told_visible(slot, true);
    rx.borrow_and_update();
    told_visible(slot, true);
    assert!(!rx.has_changed().unwrap());
    link_closed(slot, 2);
    assert_eq!(
        *rx.borrow_and_update(),
        Link {
            open: false,
            visible: Some(true)
        }
    );
}
