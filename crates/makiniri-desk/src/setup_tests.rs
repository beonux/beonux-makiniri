// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Agents, Does, Held, Keyboard, Setup, check};
use crate::{Desk, hand::After};
use makiniri_ipc::Shape;

const LOGO: Held = Held {
    ctrl: false,
    alt: false,
    shift: false,
    logo: true,
};

fn alone(text: &str) -> Setup {
    Setup::read(text, &|_| None).unwrap()
}

fn list(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn a_key_starts_a_program_closes_a_window_or_moves_the_focus() {
    let setup = alone(
        r#"binds {
            Mod+Return { spawn "kitty" "--single-instance"; }
            Super+Shift+E { quit; }
            F11 { fullscreen-window; }
            F10 { toggle-window-floating; }
            Mod+M { minimize-window; }
            Mod+minus { set-column-width "-10%"; }
            Mod+Q { close-window; }
            Ctrl+Alt+T { spawn-sh "kitty | cat"; }
            Mod+H { focus-column-left; }
            Mod+2 { focus-workspace 2; }
        }"#,
    );
    assert_eq!(setup.left, Vec::<String>::new());
    let start = Does::Start(list(&["kitty", "--single-instance"]));
    assert_eq!(setup.does(LOGO, "Return", false), Some(&start));
    assert_eq!(setup.does(LOGO, "q", false), Some(&Does::Close));
    assert_eq!(setup.does(Held { shift: true, ..LOGO }, "e", false), Some(&Does::Quit));
    assert_eq!(setup.does(Held::default(), "F11", false), Some(&Does::Full));
    assert_eq!(setup.does(Held::default(), "F10", false), Some(&Does::Float));
    assert_eq!(setup.does(LOGO, "e", false), None);
    assert_eq!(setup.does(LOGO, "m", false), Some(&Does::Away));
    let less = Does::Command(list(&["width-by", "-0.1"]));
    assert_eq!(setup.does(LOGO, "minus", false), Some(&less));
    for wrong in ["", "\"10%\"", "\"+x%\"", "\"+900%\"", "5"] {
        assert_eq!(
            alone(&format!("binds {{ Mod+A {{ set-column-width {wrong}; }}; }}"))
                .left
                .len(),
            1,
            "{wrong}"
        );
    }
    let both = Held {
        ctrl: true,
        alt: true,
        ..Held::default()
    };
    let line = Does::Start(list(&["sh", "-c", "kitty | cat"]));
    assert_eq!(setup.does(both, "t", false), Some(&line));
    let left = Does::Command(list(&["focus-left"]));
    assert_eq!(setup.does(LOGO, "h", false), Some(&left));
    let second = Does::Command(list(&["workspace", "2"]));
    assert_eq!(setup.does(LOGO, "2", false), Some(&second));
}

#[test]
fn a_locked_screen_takes_only_the_keys_allowed_there() {
    let setup = alone(
        r#"binds {
            XF86AudioMute allow-when-locked=true { spawn "mute"; }
            Mod+T allow-when-locked=false { spawn "kitty"; }
        }"#,
    );
    let none = Held::default();
    let mute = Does::Start(list(&["mute"]));
    assert_eq!(setup.does(none, "XF86AudioMute", true), Some(&mute));
    assert_eq!(setup.does(LOGO, "t", true), None);
    assert!(setup.does(LOGO, "t", false).is_some());
}

#[test]
fn a_held_key_goes_on_unless_it_must_not() {
    let setup = alone(
        r#"binds {
            Mod+H { focus-column-left; }
            Mod+T repeat=false { spawn "kitty"; }
            Mod+Q { close-window; }
            Mod+S types-into=true { spawn "launcher"; }
        }"#,
    );
    let after = ["h", "t", "q", "x", "s"].map(|key| setup.after(LOGO, key));
    let nothing = After::Nothing;
    assert_eq!(after, [After::Again, nothing, nothing, nothing, After::Typing]);
}

#[test]
fn a_later_file_has_the_last_word() {
    let files = |path: &str| match path {
        "own.kdl" => Some(r#"binds { Mod+T { spawn "two"; }; }"#.to_owned()),
        "round.kdl" => Some(r#"include "round.kdl""#.to_owned()),
        "bad.kdl" => Some("binds {".to_owned()),
        _ => None,
    };
    let first = r#"binds { Mod+T { spawn "one"; }; }"#;
    let read = |rest: &str| Setup::read(&format!("{first}\n{rest}"), &files);
    let setup = read("include optional=true \"none.kdl\"\ninclude \"own.kdl\"").unwrap();
    let two = Does::Start(list(&["two"]));
    assert_eq!(setup.does(LOGO, "t", false), Some(&two));
    assert_eq!(read("include \"none.kdl\"").unwrap_err(), "none.kdl cannot be read");
    assert_eq!(read("include 1").unwrap_err(), "line 2: include takes a path");
    assert!(read("include \"bad.kdl\"").unwrap_err().starts_with("bad.kdl: line 1"));
    let round = read("include \"round.kdl\"").unwrap_err();
    assert!(round.ends_with("files include each other"), "{round}");
}

#[test]
fn a_later_file_has_the_last_word_on_the_layout() {
    let files = |_: &str| Some("layout { gaps 45; default-column-width { proportion 0.38197; }; }".to_owned());
    let ours = "layout { gaps 13; default-column-width { proportion 0.61803; }; }";
    let read = |text: String| Setup::read(&text, &files).unwrap();
    let after = read(format!("{ours}\ninclude \"own.kdl\""));
    assert_eq!((after.gap, after.share), (Some(45.0), Some(0.38197)));
    let before = read(format!("include \"own.kdl\"\n{ours}"));
    assert_eq!((before.gap, before.share), (Some(13.0), Some(0.61803)));
}

#[test]
fn what_cannot_be_done_is_named() {
    let setup = alone(
        r"binds {
            Hyper+A { quit; }
            Mod+ { quit; }
            Mod+A { quit; close-window; }
            Mod+B { spawn; }
            Mod+C { fly; }
            Mod+D { show-hotkey-overlay; }
        }",
    );
    assert_eq!(
        setup.left,
        [
            "line 2: Hyper+A: takes Mod, Ctrl, Alt, Shift or Super before the key",
            "line 3: Mod+: names no key",
            "line 4: Mod+A: takes one action",
            "line 5: Mod+B: names no program",
            "line 6: Mod+C: a niri action Makiniri does not have",
            "line 7: Mod+D: not on Linux yet",
        ]
    );
}

#[test]
fn who_may_look_at_the_screen_is_read() {
    assert_eq!(alone("spawn-agent").agent, None);
    assert_eq!(alone(r#"agents "ask""#).agents, Agents::Ask);
    assert_eq!(alone("").pictures, None);
    assert_eq!(alone("pictures-by").pictures, Some(vec![]));
    assert!(alone("first-pill").first_pill && !alone("first-pill false").first_pill && !alone("").first_pill);
    let by = alone(r#"pictures-by "/usr/bin/dms" "/usr/bin/grim""#);
    assert_eq!(by.pictures, Some(list(&["/usr/bin/dms", "/usr/bin/grim"])));
    for off in ["", "agents", r#"agents "yes""#, r#"agents "ask" "all""#] {
        assert_eq!(alone(off).agents, Agents::Off, "{off}");
    }
}

#[test]
fn the_session_the_layout_and_the_devices_are_read() {
    let setup = alone(
        r#"
        spawn-at-startup "bar" "-c" 3
        spawn-sh-at-startup "a; b"
        spawn-agent "term" "claude"
        environment { TERMINAL "kitty"; DISPLAY null; }
        layout {
            gaps 8
            preset-column-widths { proportion 0.38197; proportion 0.61803; }
            default-column-width { proportion 0.61803; }
        }
        input {
            keyboard {
                xkb { layout "gb,fr"; variant ",bepo"; options "caps:escape"; model "x"; }
                repeat-delay 250
                repeat-rate 40
                track-layout "window"
            }
            touchpad { tap; natural-scroll false; }
            mouse { natural-scroll; }
        }
        cursor { }"#,
    );
    assert_eq!(setup.start, [list(&["bar", "-c"]), list(&["sh", "-c", "a; b"])]);
    let env = [("TERMINAL".into(), Some("kitty".into())), ("DISPLAY".into(), None)];
    assert_eq!(setup.env, env);
    assert_eq!(setup.agent, Some(list(&["term", "claude"])));
    assert_eq!((setup.gap, setup.share), (Some(8.0), Some(0.61803)));
    assert_eq!((setup.touchpad.tap, setup.touchpad.natural), (true, false));
    let keyboard = Keyboard {
        layout: "gb,fr".into(),
        variant: ",bepo".into(),
        options: Some("caps:escape".into()),
        delay: 250,
        rate: 40,
        hands: false,
    };
    assert_eq!(setup.keyboard, keyboard);
    assert!(alone("input { keyboard { super-for-apps; }; }").keyboard.hands);
    assert!(!alone("input { keyboard { super-for-apps false; }; }").keyboard.hands);
    let mut desk = Desk::new(8.0);
    for line in &setup.layout {
        let words: Vec<&str> = line.iter().map(String::as_str).collect();
        desk.command(&words).unwrap();
    }
    assert_eq!(setup.layout.len(), 1);
}

#[test]
fn an_odd_number_leaves_the_keyboard_as_it_was() {
    let odd = "input { keyboard { repeat-delay 0; repeat-rate \"fast\"; }; }";
    assert_eq!(alone(odd).keyboard, Keyboard::default());
    assert!(Setup::read("binds {", &|_| None).is_err());
}

#[test]
fn every_seed_reads_one_way() {
    let seeds = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fuzz/seeds/config_kdl");
    let mut count = 0;
    for seed in std::fs::read_dir(seeds).unwrap() {
        let bytes = std::fs::read(seed.unwrap().path()).unwrap();
        assert_eq!(check(&bytes), Ok(()));
        count += 1;
    }
    assert!(count >= 3);
}

#[test]
fn a_screen_has_its_size_and_scale() {
    let setup = alone(
        r#"output "DP-1" { mode "2560x1440@59.9"; scale 1.5; }
        output "BOE X 1" { mode "800x600"; mode "wide"; mode "1x1@fast"; mode "ax1"; mode "1xa"; scale 99; max-bpc 8; }
        output { off; }"#,
    );
    let shapes = [
        ("DP-1".to_owned(), Shape::Mode(Some((2560, 1440, Some(59.9))))),
        ("DP-1".to_owned(), Shape::Scale(Some(1.5))),
        ("BOE X 1".to_owned(), Shape::Mode(Some((800, 600, None)))),
    ];
    assert_eq!(setup.screens, shapes);
    assert_eq!(setup.left.len(), 6);
    assert_eq!(setup.left[5], "line 2: output max-bpc: not on Linux yet");
}

#[test]
fn a_screen_is_turned_and_put_in_its_place() {
    let setup = alone(
        r#"output "DP-1" { transform "90"; position x=1920 y=-40; }
        output "DP-2" { transform "flipped-270"; transform "normal"; transform "up"; position x=1; position x=99999 y=0; off; }"#,
    );
    let shapes = [
        ("DP-1".to_owned(), Shape::Turn(1)),
        ("DP-1".to_owned(), Shape::Place(Some((1920, -40)))),
        ("DP-2".to_owned(), Shape::Turn(7)),
        ("DP-2".to_owned(), Shape::Turn(0)),
        ("DP-2".to_owned(), Shape::On(false)),
    ];
    assert_eq!(setup.screens, shapes);
    assert_eq!(setup.left.len(), 3);
}

#[test]
fn windows_have_corners_and_a_shadow() {
    let look = |text| alone(text).look;
    let ours = look("layout { shadow { on; softness 40; }; }\nwindow-rule { geometry-corner-radius 13; }");
    assert_eq!((ours.radius, ours.shadow), (13, true));
    let none = look("layout { shadow { off; }; }\nwindow-rule { match app-id=\"x\"; geometry-corner-radius 13; }");
    assert_eq!(none, crate::Look::default());
    assert_eq!(look("window-rule { geometry-corner-radius 999; }").radius, 0);
    assert_eq!(look("window-rule { opacity 1; }").radius, 0);
}

#[test]
fn the_file_can_stop_all_movement() {
    let calm = |text: &str| Setup::read(text, &|_| None).unwrap().calm;
    assert!(calm("animations { off; }"));
    assert!(!calm("animations { slowdown 2.0; }"));
}

#[test]
fn a_person_chooses_the_pointer() {
    let pointer = |text: &str| Setup::read(text, &|_| None).unwrap().pointer;
    let ours = pointer("cursor { xcursor-theme \"Big\"; xcursor-size 48; hide-when-typing; }");
    assert_eq!(ours, (Some("Big".into()), Some(48)));
    assert_eq!(
        pointer("cursor { xcursor-theme \"../x\"; xcursor-size 4; }"),
        (None, None)
    );
    let left = Setup::read("cursor {\n  hide-when-typing\n}", &|_| None).unwrap().left;
    assert_eq!(left, ["line 2: hide-when-typing: does nothing in cursor"]);
}

#[test]
fn the_system_names_the_keyboard_when_the_file_does_not() {
    let system = "KEYMAP=x\nXKBLAYOUT=\"us,ru\"\nXKBVARIANT=,phonetic\nXKBOPTIONS=grp:alt_shift_toggle\nnothing\n";
    let keyboard = |text: &str| {
        let mut keyboard = alone(text).keyboard;
        keyboard.or_system(system);
        (keyboard.layout, keyboard.variant, keyboard.options)
    };
    let theirs = ("us,ru".into(), ",phonetic".into(), Some("grp:alt_shift_toggle".into()));
    assert_eq!(keyboard("input { keyboard { repeat-rate 40; }; }"), theirs);
    let own = ("de".into(), String::new(), None);
    assert_eq!(keyboard("input { keyboard { xkb { layout \"de\"; }; }; }"), own);
}

#[test]
fn the_card_of_the_overview_has_the_colour_of_the_last_file() {
    let card = |text: &str| Setup::read(text, &|_| None).unwrap().look.card;
    assert_eq!(card("overview {\n zoom 0.4\n}"), None);
    let dark = "overview { backdrop-color \"#0d0d18\"; }\n";
    assert_eq!(card(dark), Some([0x0D, 0x0D, 0x18]));
    let light = "overview { backdrop-color \"#F2ECE3\"; }\n";
    assert_eq!(card(&[dark, light].concat()), Some([0xF2, 0xEC, 0xE3]));
    for odd in ["\"red\"", "\"#12345\"", "\"#12345g\"", "\"#+12345\"", "7", ""] {
        let text = format!("{dark}overview {{ backdrop-color {odd}; }}\n");
        assert_eq!(card(&text), Some([0x0D, 0x0D, 0x18]), "{odd}");
    }
}

#[test]
fn a_key_says_what_it_does_in_the_words_of_the_file() {
    let setup = alone(
        r#"binds { Mod+Q hotkey-overlay-title="Close the window" { close-window; }
        Mod+W hotkey-overlay-title=null { close-window; }; Mod+E { close-window; }; }"#,
    );
    let logo = Held {
        logo: true,
        ..Held::default()
    };
    let title = |key| setup.title(logo, key);
    assert_eq!(
        [title("q"), title("w"), title("e"), title("r")],
        [Some("Close the window"), None, None, None]
    );
    assert_eq!(setup.title(Held::default(), "q"), None);
}

#[test]
fn the_keys_do_what_the_corners_do() {
    let setup = alone("binds { Mod+A { show-app-windows; }; Mod+D { show-desktop; }; }");
    let logo = Held {
        logo: true,
        ..Held::default()
    };
    for (key, does) in [("a", Does::App), ("d", Does::Aside)] {
        assert_eq!(setup.does(logo, key, false), Some(&does));
        assert_eq!(setup.after(logo, key), After::Nothing);
    }
}

#[test]
fn a_word_that_changes_nothing_is_told() {
    let setup = alone("window-rule { match app-id=\"^film$\"; open-floating true; tiled-state false; }");
    assert_eq!(setup.left.len(), 1);
    assert!(setup.left[0].starts_with("line 1: window-rule: tiled-state changes nothing"));
}

#[test]
fn a_line_of_the_layout_that_does_nothing_is_named() {
    let text = "layout {\n row-across-screens \"maybe\"\n gaps \"x\"\n fly 3\n gaps 8\n shadow { on; }\n}";
    let setup = alone(text);
    let named: Vec<&str> = setup.left.iter().filter_map(|l| l.split(": ").nth(1)).collect();
    assert_eq!(named, ["layout.row-across-screens", "layout.gaps", "layout.fly"]);
    assert!(setup.left[0].starts_with("line 2: "));
    assert_eq!(setup.gap, Some(8.0));
}

#[test]
fn a_section_that_nobody_knows_is_named() {
    let known = "agents \"ask\"\nfirst-pill\npictures-by \"/usr/bin/grim\"\nspawn-agent \"a\"\nprefer-no-csd\nlayer-rule { }\nclipboard { }";
    assert_eq!(alone(known).left, Vec::<String>::new());
    assert_eq!(
        alone("layoot { gaps 8; }").left,
        ["line 1: layoot: not a niri or Makiniri setting"]
    );
}

#[test]
fn the_ground_has_a_colour_until_the_wallpaper_is_there() {
    let ground = |text: &str| alone(text).look.ground;
    assert_eq!(ground("layout { gaps 8; }"), None);
    let quiet = "layout { background-color \"#2f3454\"; }\n";
    assert_eq!(ground(quiet), Some([0x2f, 0x34, 0x54]));
    assert_eq!(alone(quiet).left, Vec::<String>::new());
    // A word that is no colour changes nothing.
    assert_eq!(
        ground(&format!("{quiet}layout {{ background-color \"blue\"; }}")),
        Some([0x2f, 0x34, 0x54])
    );
}
