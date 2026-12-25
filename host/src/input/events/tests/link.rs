//! Tests of link and settings messages.

use crate::input::*;

/// The greeting sent to the tablet includes the computer's stream settings when they are known.
#[test]
fn the_greeting_carries_the_computers_stream_settings_when_it_has_them() {
    let with = InputResponse {
        status: "connected".into(),
        width: 2800,
        height: 1752,
        codec: "h264".into(),
        pen_only: false,
        fps: Some(90),
        bitrate_kbps: Some(30000),
        host_version: None,
    };
    let v: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&with).unwrap()).unwrap();
    assert_eq!(v["fps"], 90);
    assert_eq!(v["bitrate_kbps"], 30000);
    // An older tablet app, or a session without settings, sees no new keys.
    let without = InputResponse {
        fps: None,
        bitrate_kbps: None,
        ..with
    };
    let v: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&without).unwrap()).unwrap();
    assert!(v.get("fps").is_none() && v.get("bitrate_kbps").is_none());
}

/// A tablet decoder report (record 114) parses, with or without its detail, and a message whose
/// type the daemon doesn't know still fails to parse rather than landing in the new variant.
#[test]
fn a_tablet_decoder_report_parses_with_or_without_detail() {
    match serde_json::from_str::<InputEvent>(
        r#"{"type":"decoder_event","event":"tier","detail":"0->2 output stall"}"#,
    )
    .unwrap()
    {
        InputEvent::DecoderEvent { event, detail } => {
            assert_eq!(event, "tier");
            assert_eq!(detail, "0->2 output stall");
        }
        other => panic!("parsed as {:?}", other),
    }
    match serde_json::from_str::<InputEvent>(r#"{"type":"decoder_event","event":"summary"}"#)
        .unwrap()
    {
        InputEvent::DecoderEvent { detail, .. } => assert!(detail.is_empty()),
        other => panic!("parsed as {:?}", other),
    }
    assert!(serde_json::from_str::<InputEvent>(r#"{"type":"decoder_evnt","event":"x"}"#).is_err());
}

/// The app's visibility message (record 134) parses in both directions; it decides whether the
/// display stays while the app is in the background.
#[test]
fn the_app_visibility_message_parses() {
    for (text, want) in [
        (r#"{"type":"app_visibility","visible":false}"#, false),
        (r#"{"type":"app_visibility","visible":true}"#, true),
    ] {
        match serde_json::from_str::<InputEvent>(text).unwrap() {
            InputEvent::AppVisibility { visible } => assert_eq!(visible, want),
            other => panic!("parsed as {other:?}"),
        }
    }
    assert!(serde_json::from_str::<InputEvent>(r#"{"type":"app_visibility"}"#).is_err());
}
