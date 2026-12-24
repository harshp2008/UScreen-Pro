//! Move the desktop's main screen back to the laptop when a tablet stops being a screen or the daemon stops, so the
//! top bar never stays on a screen nobody can see (record 128). The layout work is in `desktop/gnome/primary.rs`.

use crate::desktop::gnome::primary::{self, Leaving};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::watch;

/// How long a screen has to stay gone before the main screen moves: a wiggled cable or a quick app restart keeps the
/// user's choice.
const GRACE: Duration = Duration::from_secs(3);

/// Slots that can be watched; matches the most tablets the daemon serves at once, with room to spare.
const SLOTS: usize = 8;

/// Bumped each time a slot gets a new watcher, so an old one does not act for a tablet that has come back.
static GENERATION: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

/// Watch the display gate of `instance` (true while the tablet is a screen). After it turns false, or the slot is
/// dropped while it was true, and it stays that way for [`GRACE`], move the main screen off that slot's display.
pub fn watch_slot(instance: u32, mut gate: watch::Receiver<bool>) {
    if !crate::desktop::gnome::display::active() {
        return;
    }
    let slot = &GENERATION[instance as usize % SLOTS];
    let mine = slot.fetch_add(1, Ordering::SeqCst) + 1;
    tokio::spawn(async move {
        let mut was_screen = *gate.borrow_and_update();
        loop {
            let open = gate.changed().await.is_ok();
            let is_screen = open && *gate.borrow_and_update();
            if was_screen && !is_screen {
                tokio::time::sleep(GRACE).await;
                let back = gate.has_changed().is_ok() && *gate.borrow();
                if !back && slot.load(Ordering::SeqCst) == mine {
                    primary::reset(Leaving::Slot(instance), false).await;
                }
            }
            if !open {
                return;
            }
            was_screen = *gate.borrow();
        }
    });
}

/// Before the daemon tears its displays down: if one of them is the main or the only screen, hand the laptop back.
pub async fn on_exit() {
    if !crate::desktop::gnome::display::active() {
        return;
    }
    let _ = tokio::time::timeout(Duration::from_secs(5), primary::reset(Leaving::All, false)).await;
}
