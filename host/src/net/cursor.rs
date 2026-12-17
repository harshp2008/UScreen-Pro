//! Tablet-drawn cursor (experiment 107).
//!
//! With `USCREEN_CURSOR_EVENTS=1` and the compositor's normal hardware cursor, EVDI leaves the
//! pointer out of the grabbed frames and reports it as events instead. The helper forwards them on
//! stdout (`CURSOR_SET`, `CURSOR_MOVE`); this module keeps the latest state per tablet slot and
//! turns it into the JSON the app draws from:
//!
//! * `{"type":"cursor_shape","visible":true,"id":..,"w":..,"h":..,"hot_x":..,"hot_y":..,"argb":".."}`
//!   when the pointer's picture or visibility changes. `argb` (base64, ARGB8888 little-endian
//!   words, premultiplied alpha) is only sent the first time a connection sees an `id`.
//! * `{"type":"cursor","x":..,"y":..,"mw":..,"mh":..}` for every move: the cursor plane's top-left
//!   corner in output pixels, plus the output's size so the app can scale to its view.
//!
//! Both travel on the input WebSocket, not the video socket, so a pointer move is never queued
//! behind encoded frames: the arrow on the tablet leads the video instead of lagging with it.
//! Positions go through a `watch` channel, so a slow link only ever sees the newest position.

use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::watch;
use tracing::warn;

/// Where the cursor plane's top-left corner is, in pixels of the virtual output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CursorPos {
    pub x: i32,
    pub y: i32,
    /// Size of the output the position is measured in.
    pub mode_w: u32,
    pub mode_h: u32,
    /// Bumped on every move, so two moves to the same pixel still count as a change.
    pub seq: u64,
    /// When the helper reported the move, in microseconds of this process's monotonic clock.
    /// The tablet times the pointer's speed by it, so the network's uneven delays don't show as
    /// uneven motion (experiment 107).
    pub t_us: u64,
}

/// Microseconds since this process first asked, on the monotonic clock.
pub fn now_us() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_micros() as u64
}

/// The pointer's picture and whether it is shown on this output.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CursorShape {
    /// False when the pointer is hidden (an app hid it, or it is on another screen).
    pub visible: bool,
    /// Hash of the image, from the helper. 0 when there is none.
    pub id: u32,
    pub w: u32,
    pub h: u32,
    pub hot_x: i32,
    pub hot_y: i32,
    /// Base64 pixels; empty when hidden.
    pub argb_b64: Arc<str>,
    /// Bumped on every report, so re-showing the same picture still reaches the app.
    pub seq: u64,
}

/// Per-slot channels.
struct Slot {
    pos: watch::Sender<CursorPos>,
    shape: watch::Sender<CursorShape>,
}

/// Process-wide cursor state keyed by tablet instance.
fn slots() -> &'static Mutex<HashMap<u32, Slot>> {
    /// The table, created on first use.
    static SLOTS: OnceLock<Mutex<HashMap<u32, Slot>>> = OnceLock::new();
    SLOTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Run `f` on the slot of `instance`, creating it on first use.
fn with_slot<R>(instance: u32, f: impl FnOnce(&Slot) -> R) -> R {
    let mut map = slots().lock().unwrap_or_else(|e| e.into_inner());
    let slot = map.entry(instance).or_insert_with(|| Slot {
        pos: watch::channel(CursorPos::default()).0,
        shape: watch::channel(CursorShape::default()).0,
    });
    f(slot)
}

/// Follow the cursor position of `instance`.
pub fn pos_rx(instance: u32) -> watch::Receiver<CursorPos> {
    with_slot(instance, |s| s.pos.subscribe())
}

/// Follow the cursor shape and visibility of `instance`.
pub fn shape_rx(instance: u32) -> watch::Receiver<CursorShape> {
    with_slot(instance, |s| s.shape.subscribe())
}

/// Hide the cursor of `instance` (the helper stopped, so nothing will report it any more).
pub fn hide(instance: u32) {
    with_slot(instance, |s| {
        s.shape.send_modify(|c| {
            c.visible = false;
            c.seq += 1;
        })
    });
}

/// Images the helper sent once, by id, so a re-shown pointer can be drawn without resending it.
#[derive(Default)]
pub struct ShapeCache {
    images: HashMap<u32, Arc<str>>,
}

/// How many distinct pointer pictures to remember (arrow, text beam, hand, resize arrows...).
const CACHE_MAX: usize = 64;

impl ShapeCache {
    /// Remember `b64` under `id`, forgetting everything once the cache is full.
    fn insert(&mut self, id: u32, b64: &str) -> Arc<str> {
        if self.images.len() >= CACHE_MAX && !self.images.contains_key(&id) {
            self.images.clear();
        }
        let v: Arc<str> = Arc::from(b64);
        self.images.insert(id, v.clone());
        v
    }
}

/// What one helper line means for the cursor.
#[derive(Debug, PartialEq, Eq)]
pub enum CursorLine {
    Move {
        x: i32,
        y: i32,
        mode_w: u32,
        mode_h: u32,
    },
    Hidden,
    Shown {
        id: u32,
        w: u32,
        h: u32,
        hot_x: i32,
        hot_y: i32,
        argb_b64: Option<String>,
    },
}

/// Parse a `CURSOR_MOVE` or `CURSOR_SET` line; `None` for any other line or a malformed one.
pub fn parse_line(line: &str) -> Option<CursorLine> {
    if let Some(rest) = line.strip_prefix("CURSOR_MOVE ") {
        let mut p = rest.split_whitespace();
        return Some(CursorLine::Move {
            x: p.next()?.parse().ok()?,
            y: p.next()?.parse().ok()?,
            mode_w: p.next()?.parse().ok()?,
            mode_h: p.next()?.parse().ok()?,
        });
    }
    let rest = line.strip_prefix("CURSOR_SET ")?;
    let mut p = rest.split_whitespace();
    let enabled: u8 = p.next()?.parse().ok()?;
    let id: u32 = p.next()?.parse().ok()?;
    let w: u32 = p.next()?.parse().ok()?;
    let h: u32 = p.next()?.parse().ok()?;
    let hot_x: i32 = p.next()?.parse().ok()?;
    let hot_y: i32 = p.next()?.parse().ok()?;
    if enabled == 0 || id == 0 || w == 0 || h == 0 {
        return Some(CursorLine::Hidden);
    }
    let argb_b64 = p.next().map(str::to_string);
    if let Some(b) = &argb_b64 {
        // 4 base64 characters per 3 bytes, 4 bytes per pixel.
        let expected = (w as usize * h as usize * 4).div_ceil(3) * 4;
        if b.len() != expected {
            return None;
        }
    }
    Some(CursorLine::Shown {
        id,
        w,
        h,
        hot_x,
        hot_y,
        argb_b64,
    })
}

/// Apply a helper line to `instance`'s cursor state. Returns true when the line was a cursor line
/// (even a malformed one), so the caller can skip its other parsers.
pub fn handle_helper_line(instance: u32, line: &str, cache: &mut ShapeCache) -> bool {
    if !line.starts_with("CURSOR_") {
        return false;
    }
    match parse_line(line) {
        Some(CursorLine::Move {
            x,
            y,
            mode_w,
            mode_h,
        }) => with_slot(instance, |s| {
            s.pos.send_modify(|p| {
                p.x = x;
                p.y = y;
                p.mode_w = mode_w;
                p.mode_h = mode_h;
                p.seq += 1;
                p.t_us = now_us();
            })
        }),
        Some(CursorLine::Hidden) => hide(instance),
        Some(CursorLine::Shown {
            id,
            w,
            h,
            hot_x,
            hot_y,
            argb_b64,
        }) => {
            let image = match argb_b64 {
                Some(b) => Some(cache.insert(id, &b)),
                None => cache.images.get(&id).cloned(),
            };
            match image {
                Some(argb_b64) => with_slot(instance, |s| {
                    s.shape.send_modify(|c| {
                        *c = CursorShape {
                            visible: true,
                            id,
                            w,
                            h,
                            hot_x,
                            hot_y,
                            argb_b64,
                            seq: c.seq + 1,
                        }
                    })
                }),
                None => {
                    warn!(
                        "Cursor image {} was never sent by the helper; hiding the tablet cursor",
                        id
                    );
                    hide(instance);
                }
            }
        }
        None => warn!("Unparseable cursor line from helper ({} bytes)", line.len()),
    }
    true
}

/// The `cursor_shape` message for `shape`. The pixels are included only when `sent_ids` does not
/// already hold `shape.id`; the id is then remembered.
pub fn shape_json(shape: &CursorShape, sent_ids: &mut Vec<u32>) -> String {
    if !shape.visible {
        return json!({"type": "cursor_shape", "visible": false}).to_string();
    }
    let mut msg = json!({
        "type": "cursor_shape",
        "visible": true,
        "id": shape.id,
        "w": shape.w,
        "h": shape.h,
        "hot_x": shape.hot_x,
        "hot_y": shape.hot_y,
    });
    if !sent_ids.contains(&shape.id) {
        msg["argb"] = json!(&*shape.argb_b64);
        if sent_ids.len() >= CACHE_MAX {
            sent_ids.clear();
        }
        sent_ids.push(shape.id);
    }
    msg.to_string()
}

/// The `cursor` message for `pos`.
pub fn pos_json(pos: &CursorPos) -> String {
    json!({"type": "cursor", "x": pos.x, "y": pos.y, "mw": pos.mode_w, "mh": pos.mode_h, "t": pos.t_us}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1x1 opaque red pixel, little-endian ARGB8888 bytes 00 00 FF FF.
    const RED_1X1: &str = "AAD//w==";

    #[test]
    fn parses_a_move() {
        assert_eq!(
            parse_line("CURSOR_MOVE -3 711 2560 1600"),
            Some(CursorLine::Move {
                x: -3,
                y: 711,
                mode_w: 2560,
                mode_h: 1600
            })
        );
    }

    #[test]
    fn a_disabled_set_hides() {
        assert_eq!(
            parse_line("CURSOR_SET 0 0 0 0 0 0"),
            Some(CursorLine::Hidden)
        );
    }

    #[test]
    fn a_set_with_pixels_of_the_wrong_length_is_rejected() {
        assert_eq!(parse_line("CURSOR_SET 1 7 2 2 0 0 AAD//w=="), None);
    }

    #[test]
    fn other_lines_are_left_alone() {
        let mut cache = ShapeCache::default();
        assert!(!handle_helper_line(
            9001,
            "MODE_CHANGED 2560 1600 60",
            &mut cache
        ));
        assert!(!handle_helper_line(9001, "POINTER_IN_TABLET 1", &mut cache));
    }

    #[test]
    fn a_reshown_picture_comes_from_the_cache_and_is_sent_once_per_connection() {
        let instance = 9002;
        let mut cache = ShapeCache::default();
        let rx = shape_rx(instance);
        assert!(handle_helper_line(
            instance,
            &format!("CURSOR_SET 1 42 1 1 0 0 {RED_1X1}"),
            &mut cache
        ));
        assert!(rx.borrow().visible);
        assert!(handle_helper_line(
            instance,
            "CURSOR_SET 0 0 0 0 0 0",
            &mut cache
        ));
        assert!(!rx.borrow().visible);
        // The helper does not resend pixels it already sent.
        assert!(handle_helper_line(
            instance,
            "CURSOR_SET 1 42 1 1 0 0",
            &mut cache
        ));
        let shape = rx.borrow().clone();
        assert!(shape.visible);
        assert_eq!(&*shape.argb_b64, RED_1X1);

        let mut sent = Vec::new();
        let first = shape_json(&shape, &mut sent);
        assert!(first.contains("\"argb\""));
        let second = shape_json(&shape, &mut sent);
        assert!(
            !second.contains("\"argb\""),
            "a connection gets the pixels once"
        );
    }

    #[test]
    fn an_unknown_picture_hides_instead_of_drawing_garbage() {
        let instance = 9003;
        let mut cache = ShapeCache::default();
        let rx = shape_rx(instance);
        assert!(handle_helper_line(
            instance,
            "CURSOR_SET 1 99 1 1 0 0",
            &mut cache
        ));
        assert!(!rx.borrow().visible);
    }

    #[test]
    fn moves_update_the_position_and_count() {
        let instance = 9004;
        let mut cache = ShapeCache::default();
        let rx = pos_rx(instance);
        handle_helper_line(instance, "CURSOR_MOVE 10 20 2560 1600", &mut cache);
        handle_helper_line(instance, "CURSOR_MOVE 10 20 2560 1600", &mut cache);
        let p = *rx.borrow();
        assert_eq!(
            (p.x, p.y, p.mode_w, p.mode_h, p.seq),
            (10, 20, 2560, 1600, 2)
        );
        assert_eq!(
            pos_json(&p),
            format!(
                r#"{{"mh":1600,"mw":2560,"t":{},"type":"cursor","x":10,"y":20}}"#,
                p.t_us
            )
        );
    }
}
