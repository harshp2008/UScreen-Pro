//! Connections between the host and the tablet.
//!
//! - [`adb`]: device discovery, `adb reverse` port forwarding, app launching and the monitor loop.
//! - [`pairing`]: wireless pairing and the legacy `adb tcpip` fallback.
//! - [`installer`]: the queue that installs the bundled APK on tablets.
//! - [`stream`]: the loopback video socket.
//! - [`handover`]: moving a live session between USB and Wi-Fi (record 109).
//! - [`mdns`]: finding the tablet's wireless-debugging port without `adb mdns` (record 109).
//! - [`consent`]: asking the phone or tablet whether it may be used as a display (record 111).
//! - [`notices`]: one-shot status messages pushed to the tablet over the input socket.
//! - [`cursor`]: the pointer's position and picture, forwarded for the tablet to draw (experiment 107).
//!
//! The input socket itself lives in [`crate::input`] because it owns the uinput devices.

pub mod adb;
pub mod consent;
pub mod cursor;
pub mod handover;
pub mod installer;
pub mod mdns;
pub mod notices;
pub mod pairing;
pub mod stream;
