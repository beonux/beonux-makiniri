// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cursor files as they should be, and as they should not.

use super::*;

/// A file with these pictures: size, width, height and time. Each pixel of
/// a picture has its place in the list as its blue.
fn file(all: &[(u32, u32, u32, u32)]) -> Vec<u8> {
    let count = u32::try_from(all.len()).unwrap();
    let (mut list, mut parts) = (vec![MAGIC, 16, 0x1_0000, count], Vec::new());
    for (n, (size, wide, high, time)) in (0..).zip(all) {
        let at = 16 + 12 * count + 4 * u32::try_from(parts.len()).unwrap();
        list.extend([PICTURE, *size, at]);
        parts.extend([36, PICTURE, *size, 1, *wide, *high, 3, 99, *time]);
        parts.extend(vec![0xFF00_0000 + n; (wide * high).min(4096) as usize]);
    }
    list.into_iter().chain(parts).flat_map(u32::to_le_bytes).collect()
}

#[test]
fn the_nearest_size_is_taken() {
    let file = file(&[(24, 24, 20, 0), (48, 40, 48, 50), (48, 40, 48, 70)]);
    let small = pictures(&file, 30);
    assert_eq!(small.len(), 1);
    assert_eq!((small[0].size, small[0].spot), ((24, 20), (3, 19)), "the spot is in it");
    let large = pictures(&file, 400);
    assert_eq!(large.iter().map(|p| p.time).collect::<Vec<_>>(), [50, 70]);
    assert_eq!(large[1].pixels[..4], [2, 0, 0, 255]);
    assert_eq!(large[1].pixels.len(), 40 * 48 * 4);
}

#[test]
fn a_wrong_file_has_no_pictures() {
    let good = file(&[(24, 24, 24, 0)]);
    for length in 0..good.len() {
        assert_eq!(pictures(&good[..length], 24), [], "cut off at {length}");
    }
    let changed = |at: usize, value: u32| {
        let mut bad = good.clone();
        bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
        pictures(&bad, 24)
    };
    // The start of the file, the list, and the picture: each number that
    // says what or where, as large as it can be.
    for at in [0, 4, 16, 24, 28, 32, 44, 48] {
        assert_eq!(changed(at, u32::MAX), [], "at {at}");
    }
    assert_eq!(changed(44, 0), [], "no width");
    assert_eq!(changed(12, u32::MAX).len(), 1, "a list that is too long ends");
    assert_eq!(pictures(&file(&[(9, 513, 1, 0)]), 9), [], "too wide");
}

#[test]
fn pictures_take_turns() {
    assert_eq!(turn(&[], 5), (0, None));
    assert_eq!(turn(&[50], 5), (0, None));
    assert_eq!(turn(&[0, 0], 5), (0, None));
    let at = |ms| turn(&[50, 0, 70], ms);
    assert_eq!((at(0), at(49), at(50)), ((0, Some(50)), (0, Some(1)), (2, Some(70))));
    assert_eq!((at(119), at(120)), ((2, Some(1)), (0, Some(50))));
}

#[test]
fn a_theme_names_others() {
    let index = "[Icon Theme]\nName=x\nInherits = Adwaita, ../etc;.hid;b\n";
    assert_eq!(parents(index), ["Adwaita", "b"]);
    assert_eq!(parents("InheritsNot=a"), Vec::<String>::new());
    assert_eq!(parents(""), Vec::<String>::new());
}

/// What the fuzzer checks (`fuzz/fuzz_targets/cursor_file.rs`), without it.
#[test]
fn every_seed_of_the_fuzzer_is_read() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/cursor_file");
    let seeds: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(seeds.len() >= 3);
    for seed in seeds {
        let seed = std::fs::read(seed).unwrap();
        for picture in pictures(&seed[1..], seed[0].into()) {
            assert_eq!(picture.pixels.len(), (picture.size.0 * picture.size.1 * 4) as usize);
        }
    }
}
