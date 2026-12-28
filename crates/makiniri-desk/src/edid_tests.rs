// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use std::path::Path;

/// An EDID with these texts, and the right sum.
fn screen(texts: &[(u8, &[u8])]) -> Vec<u8> {
    let mut bytes = vec![0; 128];
    bytes[..8].copy_from_slice(&START);
    bytes[8..16].copy_from_slice(&[0x10, 0xAC, 1, 2, 57, 48, 0, 0]);
    for (at, (kind, text)) in texts.iter().enumerate() {
        let start = 54 + at * 18;
        bytes[start + 3] = *kind;
        bytes[start + 5..start + 18].fill(b' ');
        bytes[start + 5..start + 5 + text.len()].copy_from_slice(text);
    }
    right(bytes)
}

fn right(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes[127] = 0;
    let sum = bytes.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
    bytes[127] = sum.wrapping_neg();
    bytes
}

fn about(make: &str, model: Option<&str>, serial: &str) -> About {
    About {
        make: Some(make.into()),
        model: model.map(Into::into),
        serial: Some(serial.into()),
    }
}

#[test]
fn a_screen_says_who_it_is() {
    let bytes = screen(&[(SERIAL, b"CN-0A\n"), (NAME, b"U2720Q\n")]);
    assert_eq!(read(&bytes), Some(about("DEL", Some("U2720Q"), "CN-0A")));
}

#[test]
fn a_built_in_screen_has_a_part_number() {
    let bytes = screen(&[(TEXT, b"LP133WQ1\n"), (TEXT, b"other\n")]);
    assert_eq!(read(&bytes), Some(about("DEL", Some("LP133WQ1"), "12345")));
}

#[test]
fn what_cannot_be_read_is_left_out() {
    let mut bytes = screen(&[(NAME, b"\n")]);
    bytes[8..16].fill(0);
    assert_eq!(read(&right(bytes)), Some(About::default()));
    let odd = screen(&[(NAME, b"\x1b[31mRed\xff")]);
    assert_eq!(read(&odd).unwrap().model.unwrap(), "[31mRed");
}

#[test]
fn damaged_bytes_say_nothing() {
    let good = screen(&[(NAME, b"U2720Q\n")]);
    assert_eq!(read(&good[..127]), None, "cut");
    let mut bad = good.clone();
    bad[60] ^= 1;
    assert_eq!(read(&bad), None, "wrong sum");
    bad = good;
    bad[0] = 1;
    assert_eq!(read(&right(bad)), None, "not an EDID");
}

#[test]
fn every_seed_of_the_fuzzer_can_be_shown() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/screen_edid");
    let seeds: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(seeds.len() >= 3);
    for seed in seeds {
        assert_eq!(check(&std::fs::read(seed).unwrap()), Ok(()));
    }
}
