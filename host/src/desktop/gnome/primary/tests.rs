//! Tests of the main-screen planner, on `GetCurrentState` documents shaped like the ones this laptop gave
//! (GNOME 46.2, record 128).

use super::*;

/// One physical monitor in busctl's JSON form, with a current mode only when `on`.
fn monitor(connector: &str, vendor: &str, serial: &str, size: (u32, u32), on: bool) -> String {
    let (w, h) = size;
    let builtin = connector.starts_with("eDP");
    let current = if on {
        r#""is-current":{"type":"b","data":true},"#
    } else {
        ""
    };
    format!(
        r#"[["{connector}","{vendor}","x","{serial}"],
        [["{w}x{h}@60",{w},{h},60.0,1.0,[1.0,2.0],{{{current}"is-preferred":{{"type":"b","data":true}}}}],
         ["1024x768@60",1024,768,60.0,1.0,[1.0],{{}}]],
        {{"is-builtin":{{"type":"b","data":{builtin}}}}}]"#
    )
}

/// One logical monitor.
fn logical(x: i32, y: i32, primary: bool, connector: &str) -> String {
    format!(r#"[{x},{y},1.0,0,{primary},[["{connector}","a","b","c"]],{{}}]"#)
}

/// A whole state: the laptop panel, the screens of the tablet slots in `tablets`, and `extra` monitors.
fn state(monitors: &[String], logicals: &[String]) -> State {
    let json = format!(
        r#"{{"type":"x","data":[7,[{}],[{}],{{"layout-mode":{{"type":"u","data":1}}}}]}}"#,
        monitors.join(","),
        logicals.join(",")
    );
    parse_state(&json).expect("test state parses")
}

fn laptop(on: bool) -> String {
    monitor("eDP-1", "AUO", "0x00000000", (1920, 1080), on)
}

fn tablet(n: u32, on: bool) -> String {
    monitor(
        &format!("DVI-I-{n}"),
        "USC",
        &format!("0x{n:08x}"),
        (1472, 920),
        on,
    )
}

/// The normal layout: nothing to do, automatically or on request.
#[test]
fn a_laptop_that_is_already_the_main_screen_is_left_alone() {
    let s = state(
        &[tablet(1, true), laptop(true)],
        &[
            logical(0, 0, true, "eDP-1"),
            logical(1920, 0, false, "DVI-I-1"),
        ],
    );
    for leaving in [Leaving::Slot(0), Leaving::All] {
        assert_eq!(plan(&s, leaving, false), None);
        assert_eq!(plan(&s, leaving, true), None);
    }
}

/// The tablet was made primary with the laptop panel still on: the main role moves, nothing else does.
#[test]
fn a_primary_tablet_hands_the_main_role_back_without_moving_screens() {
    let s = state(
        &[tablet(1, true), laptop(true)],
        &[
            logical(0, 120, false, "eDP-1"),
            logical(1920, 0, true, "DVI-I-1"),
        ],
    );
    let p = plan(&s, Leaving::Slot(0), false).unwrap();
    assert!(p[0].primary && !p[1].primary);
    assert_eq!((p[0].x, p[0].y), (0, 120));
    assert_eq!((p[1].x, p[1].y), (1920, 0));
    assert_eq!(plan(&s, Leaving::All, false), Some(p));
}

/// Super+P "External only": the panel is off and the tablet is the only screen. The panel comes back on, as the
/// main screen at the top left, with its preferred mode, and the tablet moves to its right.
#[test]
fn external_only_switches_the_laptop_panel_back_on() {
    let s = state(
        &[tablet(1, true), laptop(false)],
        &[logical(0, 0, true, "DVI-I-1")],
    );
    let p = plan(&s, Leaving::Slot(0), false).unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!(
        p[0].monitors,
        [("eDP-1".to_string(), "1920x1080@60".into())]
    );
    assert!(p[0].primary && (p[0].x, p[0].y) == (0, 0) && p[0].scale == 1.0);
    assert!(!p[1].primary);
    assert_eq!((p[1].x, p[1].y), (1920, 0));
}

/// Another tablet's screen leaving does not take the main role from a tablet that stays.
#[test]
fn a_second_tablet_leaving_does_not_touch_the_first_ones_primary() {
    let s = state(
        &[tablet(1, true), tablet(2, true), laptop(true)],
        &[
            logical(0, 0, false, "eDP-1"),
            logical(1920, 0, true, "DVI-I-1"),
            logical(3392, 0, false, "DVI-I-2"),
        ],
    );
    assert_eq!(plan(&s, Leaving::Slot(1), false), None);
    assert!(plan(&s, Leaving::Slot(0), false).is_some());
    assert!(plan(&s, Leaving::All, false).is_some());
}

/// A real external monitor the user made primary is their choice: automatic callers leave it, the explicit
/// action still brings the main screen to the laptop.
#[test]
fn a_primary_external_monitor_is_only_moved_on_request() {
    let hdmi = monitor("HDMI-1", "DEL", "0x42", (2560, 1440), true);
    let s = state(
        &[tablet(1, true), laptop(true), hdmi],
        &[
            logical(0, 0, false, "eDP-1"),
            logical(1920, 0, true, "HDMI-1"),
            logical(4480, 0, false, "DVI-I-1"),
        ],
    );
    assert_eq!(plan(&s, Leaving::All, false), None);
    let p = plan(&s, Leaving::All, true).unwrap();
    assert!(p[0].primary && !p[1].primary && !p[2].primary);
}

/// A desktop PC without a built-in panel: the first real monitor gets the main role.
#[test]
fn without_a_built_in_panel_a_real_monitor_gets_the_main_role() {
    let hdmi = monitor("HDMI-1", "DEL", "0x42", (2560, 1440), true);
    let s = state(
        &[tablet(1, true), hdmi],
        &[
            logical(0, 0, false, "HDMI-1"),
            logical(2560, 0, true, "DVI-I-1"),
        ],
    );
    let p = plan(&s, Leaving::All, false).unwrap();
    assert!(p[0].primary && !p[1].primary);
}

/// Once Mutter has removed the virtual display and fixed things itself, there is nothing to do; with no real
/// screen at all there is nowhere to go.
#[test]
fn nothing_to_do_without_a_tablet_screen_or_without_a_real_one() {
    let fixed = state(&[laptop(true)], &[logical(0, 0, true, "eDP-1")]);
    assert_eq!(plan(&fixed, Leaving::All, false), None);
    let only_tablet = state(&[tablet(1, true)], &[logical(0, 0, true, "DVI-I-1")]);
    assert_eq!(plan(&only_tablet, Leaving::All, false), None);
    assert_eq!(plan(&only_tablet, Leaving::All, true), None);
}

/// The virtual display vanished while the panel was still off: the panel is switched on.
#[test]
fn a_laptop_left_with_no_screen_gets_its_panel_back() {
    let s = state(&[laptop(false)], &[]);
    let p = plan(&s, Leaving::All, false).unwrap();
    assert_eq!(p.len(), 1);
    assert!(p[0].primary);
}

/// A closed lid keeps the panel off; an open one, or a panel that is already on, does not block.
#[test]
fn a_closed_lid_blocks_switching_the_panel_on() {
    let off = state(
        &[tablet(1, true), laptop(false)],
        &[logical(0, 0, true, "DVI-I-1")],
    );
    assert!(blocked_by_lid(&off, true));
    assert!(!blocked_by_lid(&off, false));
    let on = state(
        &[tablet(1, true), laptop(true)],
        &[
            logical(0, 0, false, "eDP-1"),
            logical(1920, 0, true, "DVI-I-1"),
        ],
    );
    assert!(!blocked_by_lid(&on, true));
}

/// The pointer watcher finds the tablet's screen by its connector, wherever the main role is.
#[test]
fn a_tablet_screen_is_found_by_its_serial_even_when_it_is_primary() {
    let s = state(
        &[tablet(1, true), tablet(2, true), laptop(true)],
        &[
            logical(0, 0, true, "DVI-I-2"),
            logical(1472, 0, false, "eDP-1"),
            logical(3392, 0, false, "DVI-I-1"),
        ],
    );
    assert_eq!(screen_position(&s, 0), Some((3392, 0)));
    assert_eq!(screen_position(&s, 1), Some((0, 0)));
    assert_eq!(screen_position(&s, 2), None);
}

/// Against a real Mutter (headless, private D-Bus; run by `experiments_and_findings/128_tools/headless.sh`): the
/// layouts the planner builds are accepted and do what they say. Virtual monitors have no UScreen vendor, so the test
/// marks the second one as a tablet in the state it reads.
#[tokio::test]
#[ignore = "needs the headless Mutter that headless.sh starts"]
async fn headless_mutter_accepts_the_planned_layouts() {
    assert!(
        std::env::var_os("R128_HEADLESS").is_some(),
        "run through headless.sh, never against the real session"
    );
    async fn read() -> State {
        let mut s = current_state().await.expect("state");
        let tablet = s.ids.get_mut("Meta-1").expect("second virtual monitor");
        tablet[0] = "USC".into();
        tablet[2] = "0x00000001".into();
        s
    }
    let on = |s: &State| -> Vec<(String, bool, i32, i32)> {
        let mut v: Vec<_> = s
            .logical
            .iter()
            .map(|l| (l.monitors[0].0.clone(), l.primary, l.x, l.y))
            .collect();
        v.sort();
        v
    };

    // Tablet primary with both screens on.
    let s = read().await;
    let mut layout = s.logical.clone();
    for l in &mut layout {
        l.primary = l.monitors[0].0 == "Meta-1";
    }
    apply(s.serial, &layout).await.expect("make tablet primary");
    let s = read().await;
    println!("before: {:?}", on(&s));
    let p = plan(&s, Leaving::Slot(0), false).expect("a plan");
    apply(s.serial, &p).await.expect("mutter accepts it");
    let s = read().await;
    println!("after:  {:?}", on(&s));
    assert!(on(&s)[0].1 && !on(&s)[1].1, "Meta-0 is primary");

    // "External only": the tablet alone at the top left, the panel off.
    let mut only = vec![s
        .logical
        .iter()
        .find(|l| l.monitors[0].0 == "Meta-1")
        .unwrap()
        .clone()];
    (only[0].x, only[0].y, only[0].primary) = (0, 0, true);
    apply(s.serial, &only).await.expect("external only");
    let s = read().await;
    println!("before: {:?}", on(&s));
    let p = plan(&s, Leaving::All, false).expect("a plan");
    apply(s.serial, &p).await.expect("mutter accepts it");
    let s = read().await;
    println!("after:  {:?}", on(&s));
    assert_eq!(on(&s).len(), 2, "the panel is back on");
    assert_eq!((on(&s)[0].0.as_str(), on(&s)[0].1), ("Meta-0", true));
    assert_eq!((on(&s)[0].2, on(&s)[0].3), (0, 0));
    assert_eq!(reset(Leaving::All, false).await, Outcome::Unchanged);
}
