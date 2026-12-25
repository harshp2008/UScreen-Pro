//! Whether a tablet's virtual display is up, held or gone (record 134).
//!
//! Two settings decide it, besides the tablet's mode:
//!
//! * After an unplug (`keep_alive`, `keep_alive_minutes`): remove the display at once, hold it
//!   for N minutes, or hold it until the tablet comes back. A held display is throttled to 1 fps.
//! * While the tablet is attached but the UScreen app is not on its screen
//!   (`keep_display_in_background`): keep the display, or remove it so its windows move to the
//!   laptop and come back when the app does.
//!
//! The capture supervisor reads two signals per slot: `screen` (the tablet shows the display;
//! stream it) and `hold` (no one sees it, but keep the monitor). Neither true means the monitor
//! goes, which on every desktop moves its windows to the remaining screens.
//!
//! The app's state comes from its input link: the app says when it leaves and comes back
//! (`app_visibility`), and an input link that closes without a word counts too, after a longer
//! grace, so an app older than this record still has its display removed when it is closed.
//!
//! Layout: [`Presence`] is the pure state machine (tested below), [`link_opened`],
//! [`link_closed`] and [`told_visible`] feed the per-slot link registry, and [`spawn_gate`] runs
//! the state machine for one slot.

use crate::config::options::DeviceOptions;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use tracing::info;

/// How long the display stays after the app said it left: absorbs a quick switch away and back
/// (a notification, the recent-apps screen) without a monitor hotplug each time.
pub const GRACE_TOLD: Duration = Duration::from_secs(2);

/// How long it stays after the input link closed without a word. An unplug closes the link a
/// few seconds before adb reports the tablet gone (the device list is polled every 3 s), and a
/// Wi-Fi handover closes it for about a second; neither may remove the display.
pub const GRACE_DROPPED: Duration = Duration::from_secs(8);

/// How long a newly attached tablet gets for its app to open the input link before it counts
/// as not showing: the daemon launches the app on attach, which takes a few seconds.
pub const GRACE_ATTACH: Duration = Duration::from_secs(15);

/// What happens to the display after the tablet is unplugged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterUnplug {
    /// Remove it at once.
    Remove,
    /// Hold it this long, then remove it.
    HoldFor(Duration),
    /// Hold it until the tablet comes back.
    HoldForever,
}

/// The settings of one slot that this module acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// Display mode; Touchpad and Stylus mode never have a display.
    pub streams_video: bool,
    pub after_unplug: AfterUnplug,
    pub keep_in_background: bool,
}

impl Policy {
    /// The policy of a slot's effective options.
    pub fn from_options(o: &DeviceOptions) -> Self {
        let after_unplug = match (o.keep_alive, o.keep_alive_minutes) {
            (false, _) => AfterUnplug::Remove,
            (true, 0) => AfterUnplug::HoldForever,
            (true, m) => AfterUnplug::HoldFor(Duration::from_secs(u64::from(m) * 60)),
        };
        Self {
            streams_video: o.input_mode.streams_video(),
            after_unplug,
            keep_in_background: o.keep_display_in_background,
        }
    }
}

/// The app's input link as the registry last saw it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// An authenticated input connection is open.
    pub open: bool,
    /// What the app last said on that connection; `None` until it says something.
    pub visible: Option<bool>,
}

/// The two signals for the capture supervisor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// The tablet shows the display: keep it up and stream it.
    pub screen: bool,
    /// No one sees it, but keep the monitor (throttled). Only meaningful while `screen` is false.
    pub hold: bool,
}

/// Whether the app is on the tablet's screen, with the time it left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum App {
    /// Showing, or not known to be gone.
    Showing,
    /// Gone since `since`; counts once `grace` has passed.
    Left { since: Instant, grace: Duration },
}

/// The state machine of one slot.
#[derive(Debug)]
pub struct Presence {
    policy: Policy,
    tablet: bool,
    link: Link,
    app: App,
    /// When the tablet was unplugged, and whether its display was up then.
    unplugged: Option<(Instant, bool)>,
}

impl Presence {
    /// A slot with no tablet attached.
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            tablet: false,
            link: Link::default(),
            app: App::Showing,
            unplugged: None,
        }
    }

    /// The settings changed. A display that is no longer held stays gone: a longer keep-alive
    /// chosen after it was removed must not bring a monitor back for a tablet that is not there.
    pub fn set_policy(&mut self, policy: Policy, now: Instant) {
        if let Some((at, true)) = self.unplugged {
            if !self.output(now).hold {
                self.unplugged = Some((at, false));
            }
        }
        self.policy = policy;
    }

    /// The tablet was attached or unplugged.
    pub fn set_tablet(&mut self, attached: bool, now: Instant) {
        if attached == self.tablet {
            return;
        }
        if attached {
            self.tablet = true;
            self.unplugged = None;
            self.app = App::Showing;
            // An app that never opens its link after the attach is not on the screen.
            self.apply_link(now, GRACE_ATTACH);
        } else {
            let was_up = self.output(now).screen;
            self.tablet = false;
            self.unplugged = Some((now, was_up));
            self.app = App::Showing;
        }
    }

    /// The app's input link changed.
    pub fn set_link(&mut self, link: Link, now: Instant) {
        self.link = link;
        if self.tablet {
            self.apply_link(now, GRACE_DROPPED);
        }
    }

    /// Turn the link into the app's state; `closed_grace` is the grace for a link that is not open.
    fn apply_link(&mut self, now: Instant, closed_grace: Duration) {
        let left = |grace| App::Left { since: now, grace };
        let next = match (self.link.open, self.link.visible) {
            (_, Some(false)) => left(GRACE_TOLD),
            (true, _) => App::Showing,
            (false, _) => left(closed_grace),
        };
        self.app = match (self.app, next) {
            // Already gone: keep the time it left, so a second word does not restart the clock.
            (App::Left { since, grace }, App::Left { grace: g, .. }) => App::Left {
                since,
                grace: grace.min(g),
            },
            (_, n) => n,
        };
    }

    /// The signals at `now`.
    pub fn output(&self, now: Instant) -> Output {
        if !self.policy.streams_video {
            return Output::default();
        }
        if self.tablet {
            let gone = match self.app {
                App::Showing => false,
                App::Left { since, grace } => now >= since + grace,
            };
            return Output {
                screen: !gone || self.policy.keep_in_background,
                hold: false,
            };
        }
        let hold = match self.unplugged {
            Some((at, true)) => match self.policy.after_unplug {
                AfterUnplug::Remove => false,
                AfterUnplug::HoldForever => true,
                AfterUnplug::HoldFor(d) => now < at + d,
            },
            _ => false,
        };
        Output {
            screen: false,
            hold,
        }
    }

    /// The next time [`Presence::output`] can change without an input, if any.
    pub fn next_change(&self, now: Instant) -> Option<Instant> {
        if !self.policy.streams_video {
            return None;
        }
        let t = if self.tablet {
            match self.app {
                App::Left { since, grace } if !self.policy.keep_in_background => {
                    Some(since + grace)
                }
                _ => None,
            }
        } else {
            match (self.unplugged, self.policy.after_unplug) {
                (Some((at, true)), AfterUnplug::HoldFor(d)) => Some(at + d),
                _ => None,
            }
        };
        t.filter(|t| *t > now)
    }
}

/// Per-slot link state: the id of the slot's newest input connection and its [`Link`].
struct LinkSlot {
    conn: u64,
    tx: watch::Sender<Link>,
}

/// The link registry, by instance number.
fn links() -> &'static Mutex<HashMap<u32, LinkSlot>> {
    /// Process-wide table, created on first use.
    static LINKS: OnceLock<Mutex<HashMap<u32, LinkSlot>>> = OnceLock::new();
    LINKS.get_or_init(Default::default)
}

/// Run `f` on the link slot of `instance`, creating it on first use.
fn with_link<R>(instance: u32, f: impl FnOnce(&mut LinkSlot) -> R) -> R {
    let mut map = links().lock().unwrap_or_else(|e| e.into_inner());
    let slot = map.entry(instance).or_insert_with(|| LinkSlot {
        conn: 0,
        tx: watch::channel(Link::default()).0,
    });
    f(slot)
}

/// The app's input link of `instance`, live.
pub fn link_rx(instance: u32) -> watch::Receiver<Link> {
    with_link(instance, |s| s.tx.subscribe())
}

/// An authenticated input connection `conn` became the newest of `instance`. A new connection
/// is a new start of the app: what the old one said no longer holds.
pub fn link_opened(instance: u32, conn: u64) {
    with_link(instance, |s| {
        s.conn = conn;
        s.tx.send_replace(Link {
            open: true,
            visible: None,
        });
    });
}

/// Marks input connection `conn` of `instance` open for as long as it lives: whichever way the
/// connection's task ends, the drop closes it.
pub struct LinkGuard {
    instance: u32,
    conn: u64,
}

impl LinkGuard {
    /// Open the link of `instance` as connection `conn`.
    pub fn open(instance: u32, conn: u64) -> Self {
        link_opened(instance, conn);
        Self { instance, conn }
    }
}

impl Drop for LinkGuard {
    /// The connection ended.
    fn drop(&mut self) {
        link_closed(self.instance, self.conn);
    }
}

/// Input connection `conn` of `instance` closed. Ignored when a newer one took over.
pub fn link_closed(instance: u32, conn: u64) {
    with_link(instance, |s| {
        if s.conn == conn {
            s.tx.send_modify(|l| l.open = false);
        }
    });
}

/// The app of `instance` said it is on the screen or has left it.
pub fn told_visible(instance: u32, visible: bool) {
    with_link(instance, |s| {
        s.tx.send_if_modified(|l| {
            let changed = l.visible != Some(visible);
            l.visible = Some(visible);
            changed
        });
    });
}

/// Run the state machine of `instance`: `tablet_rx` is whether the tablet is attached; the
/// result goes to `screen_tx` and `hold_tx`, which the capture supervisor and the main-screen
/// watcher read. Ends when `tablet_rx`'s sender is dropped.
pub fn spawn_gate(
    instance: u32,
    mut tablet_rx: watch::Receiver<bool>,
    screen_tx: watch::Sender<bool>,
    hold_tx: watch::Sender<bool>,
) -> tokio::task::JoinHandle<()> {
    let mut opts_rx = crate::config::options::options_rx(instance);
    let mut link_rx = link_rx(instance);
    tokio::spawn(async move {
        let mut p = Presence::new(Policy::from_options(&opts_rx.borrow_and_update()));
        p.set_link(*link_rx.borrow_and_update(), Instant::now());
        p.set_tablet(*tablet_rx.borrow_and_update(), Instant::now());
        let mut last = Output::default();
        loop {
            let now = Instant::now();
            let out = p.output(now);
            if out != last {
                log_change(instance, last, out, &p.policy);
                // Hold first: when the screen goes, the supervisor must already see whether to
                // keep the monitor.
                hold_tx.send_if_modified(|h| std::mem::replace(h, out.hold) != out.hold);
                screen_tx.send_if_modified(|s| std::mem::replace(s, out.screen) != out.screen);
                last = out;
            }
            let wake = p.next_change(now);
            tokio::select! {
                r = tablet_rx.changed() => {
                    if r.is_err() { break }
                    p.set_tablet(*tablet_rx.borrow_and_update(), Instant::now());
                }
                r = opts_rx.changed() => {
                    if r.is_err() { break }
                    p.set_policy(Policy::from_options(&opts_rx.borrow_and_update()), Instant::now());
                }
                r = link_rx.changed() => {
                    if r.is_err() { break }
                    p.set_link(*link_rx.borrow_and_update(), Instant::now());
                }
                _ = sleep_until(wake) => {}
            }
        }
    })
}

/// Sleep until `t`, or forever without one.
async fn sleep_until(t: Option<Instant>) {
    match t {
        Some(t) => tokio::time::sleep_until(t).await,
        None => std::future::pending().await,
    }
}

/// Say in the journal why the display of `instance` changed.
fn log_change(instance: u32, from: Output, to: Output, policy: &Policy) {
    let slot = instance + 1;
    match (from.screen, to.screen, to.hold) {
        (_, true, _) => info!("Slot {slot}: the tablet shows the virtual display"),
        (true, false, true) => info!(
            "Slot {slot}: tablet unplugged — holding the virtual display at 1 fps ({})",
            match policy.after_unplug {
                AfterUnplug::HoldFor(d) => format!("for {} min", d.as_secs() / 60),
                _ => "until it comes back".to_string(),
            }
        ),
        (true, false, false) => info!(
            "Slot {slot}: no one sees the virtual display (tablet unplugged, app closed or not in Display mode) — removing it"
        ),
        (false, false, false) if from.hold => {
            info!("Slot {slot}: keep-alive time is up — removing the held virtual display")
        }
        _ => {}
    }
}

/// Tests for the state machine, the link registry and the gate task.
#[cfg(test)]
mod tests;
