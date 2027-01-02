// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is decided from plain numbers, so that it is tested without a
//! screen.

use std::ops::Range;

/// The bytes of each row of a picture of `size` pixels, four bytes each, and
/// where the row begins in memory that starts at `offset` and whose rows are
/// `stride` bytes apart. None when a row does not fit in its place, or when
/// the picture or the memory, of these `lengths`, is too short.
pub fn rows(
    [w, h]: [i32; 2],
    [offset, stride]: [i32; 2],
    [picture, memory]: [usize; 2],
) -> Option<impl Iterator<Item = (Range<usize>, usize)>> {
    let (row, count, start, step) = row_layout(w, h, offset, stride)?;
    row_fits(row, count, start, step, picture, memory)
        .then(|| (0..count).map(move |at| (at * row..(at + 1) * row, start + at * step)))
}

fn row_layout(w: i32, h: i32, offset: i32, stride: i32) -> Option<(usize, usize, usize, usize)> {
    let row = usize::try_from(w).ok()?.checked_mul(4)?;
    let count = usize::try_from(h).ok()?;
    let start = usize::try_from(offset).ok()?;
    let step = usize::try_from(stride).ok()?;
    Some((row, count, start, step))
}

fn row_fits(row: usize, count: usize, start: usize, step: usize, picture: usize, memory: usize) -> bool {
    let Some(last) = count.checked_sub(1).and_then(|n| step.checked_mul(n)) else {
        return false;
    };
    let Some(end) = start.checked_add(last).and_then(|n| n.checked_add(row)) else {
        return false;
    };
    let Some(bytes) = row.checked_mul(count) else {
        return false;
    };
    row <= step && bytes <= picture && end <= memory
}

/// The mode a screen starts with: the one it prefers, else the one with
/// the most pixels, the fastest of those. Each is width, height, rate in
/// thousandths of a hertz, and whether the screen prefers it.
pub fn best_mode(modes: &[(i32, i32, i32, bool)]) -> Option<usize> {
    let rank = |m: &(i32, i32, i32, bool)| (m.3, i64::from(m.0) * i64::from(m.1), m.2);
    (0..modes.len()).max_by_key(|at| rank(&modes[*at]))
}

/// The mode a person asked for: its size exactly, and the rate nearest to
/// theirs, or the fastest. None when the screen does not have that size.
pub fn mode_like(modes: &[(i32, i32, i32, bool)], wish: (i32, i32, Option<f64>)) -> Option<usize> {
    let (w, h, rate) = wish;
    let far = |m: &(i32, i32, i32, bool)| match rate {
        Some(rate) => (f64::from(m.2) - rate * 1000.0).abs(),
        None => -f64::from(m.2),
    };
    let fits = (0..modes.len()).filter(|at| (modes[*at].0, modes[*at].1) == (w, h));
    fits.min_by(|a, b| far(&modes[*a]).total_cmp(&far(&modes[*b])))
}

/// How large things are drawn on a screen of this many pixels and
/// millimetres: 1, 1.5 or 2. A screen that does not know its size gets 1.
pub fn scale(pixels: (i32, i32), millimetres: (i32, i32)) -> f64 {
    let ((w, h), (across, down)) = (pixels, millimetres);
    if across < 100 || down < 50 || h < 1000 {
        return 1.0;
    }
    match f64::from(w) * 25.4 / f64::from(across) {
        dots if dots >= 192.0 => 2.0,
        dots if dots >= 144.0 => 1.5,
        _ => 1.0,
    }
}

/// The parts of a window, `[x, y, width, height]`, that its round corners
/// leave whole: three bars that lie over each other.
pub fn cross([x, y, w, h]: [i32; 4], radius: i32) -> [[i32; 4]; 3] {
    let cut = radius.min(w / 2).min(h / 2).max(0);
    [
        [x + cut, y, w - 2 * cut, cut],
        [x, y + cut, w, h - 2 * cut],
        [x + cut, y + h - cut, w - 2 * cut, cut],
    ]
}

/// The pixels of a part of a screen, given in the units windows are placed
/// in: left, top, width and height. None is all of it; what is beyond the
/// screen is left out.
#[allow(clippy::cast_possible_truncation)] // a screen's pixels fit an i32
pub fn part(screen: [i32; 2], scale: f64, wish: Option<[i32; 4]>) -> Option<[i32; 4]> {
    let [across, down] = screen;
    let [x, y, w, h] = wish.map_or([0.0, 0.0, f64::from(across), f64::from(down)], |p| {
        p.map(|n| f64::from(n) * scale)
    });
    let ends = |from: f64, long: f64, most: i32| {
        let on = |n: f64| (n.round() as i32).clamp(0, most);
        (on(from), on(from + long))
    };
    let ((left, right), (top, low)) = (ends(x, w, across), ends(y, h, down));
    (right > left && low > top).then_some([left, top, right - left, low - top])
}

/// The parent in a line of `/proc/<pid>/stat`: number, name, state, parent.
/// The name is in brackets and may hold any character, brackets too.
pub fn parent(stat: &str) -> Option<i32> {
    let (_, rest) = stat.rsplit_once(") ")?;
    rest.split(' ').nth(1)?.parse().ok()
}

/// Whether a line of `/proc/<pid>/stat` is that of a program that has ended
/// and waits for its parent to hear it. One whose other threads go on has not.
pub fn is_over(stat: &str) -> bool {
    let rest = stat.rsplit_once(") ").map(|(_, rest)| rest.split(' '));
    let Some(mut parts) = rest else { return false };
    let state = parts.next();
    matches!(state, Some("Z" | "X")) && parts.nth(16).is_some_and(|threads| matches!(threads, "0" | "1"))
}

/// The app in `/proc/<pid>/cgroup`, for a program that Flatpak started: it
/// runs in `app-flatpak-<app>-<number>.scope`, a hyphen written as `\x2d`.
pub fn flatpak(cgroup: &str) -> Option<String> {
    let units = cgroup.lines().filter_map(|line| line.trim_end().rsplit('/').next());
    let mut names = units.filter_map(|unit| unit.strip_prefix("app-flatpak-")?.strip_suffix(".scope"));
    let (app, _) = names.next()?.rsplit_once('-')?;
    (!app.is_empty()).then(|| app.replace("\\x2d", "-"))
}

/// The nearest point to `(x, y)` that is on one of the screens, each left,
/// top, width and height.
pub fn on_screen(screens: &[[i32; 4]], x: f64, y: f64) -> (f64, f64) {
    let clamp = |v: f64, start: i32, length: i32| {
        let start = f64::from(start);
        v.clamp(start, start + f64::from(length.max(1)) - 1.0)
    };
    let near = screens.iter().map(|[l, t, w, h]| (clamp(x, *l, *w), clamp(y, *t, *h)));
    let far = |(a, b): &(f64, f64)| (a - x).powi(2) + (b - y).powi(2);
    near.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or((x, y))
}

/// Which of the screens fingers touch: the built-in one, or the first.
pub fn with_glass(names: &[&str]) -> Option<usize> {
    let built_in = |name: &&str| ["eDP", "LVDS", "DSI"].iter().any(|kind| name.starts_with(kind));
    names.iter().position(built_in).or((!names.is_empty()).then_some(0))
}

/// How much of red, green and blue a screen shows, from dark to bright.
pub type Ramps = [Vec<u16>; 3];

/// A screen's own colours, in `steps` steps.
pub fn own_colours(steps: u32) -> Ramps {
    let last = steps.saturating_sub(1).max(1);
    let level = |at| u16::try_from(u64::from(at) * 65535 / u64::from(last)).unwrap_or(u16::MAX);
    let ramp: Vec<u16> = (0..steps).map(level).collect();
    [ramp.clone(), ramp.clone(), ramp]
}

/// Three ramps of the same length, one after the other.
pub fn ramps(bytes: &[u8]) -> Option<Ramps> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(6) {
        return None;
    }
    let ramp = |part: &[u8]| part.as_chunks().0.iter().map(|two| u16::from_ne_bytes(*two)).collect();
    let mut parts = bytes.chunks_exact(bytes.len() / 3).map(ramp);
    Some([parts.next()?, parts.next()?, parts.next()?])
}

/// Side of the pointer's picture, in pixels at a scale of 1.
pub const ARROW: i32 = 24;

/// The pointer: a black arrow with a white edge, `side` pixels square, as
/// blue, green, red and opacity.
pub fn arrow(side: i32) -> Vec<u8> {
    let unit = f64::from(side) / f64::from(ARROW);
    let mut pixels = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let (x, y) = ((f64::from(x) + 0.5) / unit, (f64::from(y) + 0.5) / unit);
            pixels.extend(match (in_arrow(x, y, 0.0), in_arrow(x, y, 1.0)) {
                (true, true) => [0, 0, 0, 255],
                (true, false) => [255; 4],
                _ => [0; 4],
            });
        }
    }
    pixels
}

/// Whether a point is in the arrow, `edge` units away from its outline.
fn in_arrow(x: f64, y: f64, edge: f64) -> bool {
    // Its left side is upright, its right one falls at 45 degrees, and the
    // lower one goes up to the left at the golden ratio.
    let lower = 19.0 - x / 1.618;
    x >= edge && y - x >= edge * 1.42 && y <= lower - edge * 1.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parent_is_found_behind_any_name() {
        assert_eq!(parent("7 (foot) S 5 7 7 0"), Some(5));
        assert_eq!(parent("7 (a) R 9 (b) S 5 7"), Some(5), "brackets in the name");
        assert_eq!(parent(""), None);
        assert_eq!(parent("7 (foot) S"), None);
    }

    #[test]
    fn a_program_is_over_when_its_last_thread_is() {
        let stat = |state: &str, threads: &str| format!("7 (a) b) {state} 5{} {threads} 0 9", " 0".repeat(15));
        assert!(is_over(&stat("Z", "1")) && is_over(&stat("X", "0")));
        assert!(!is_over(&stat("Z", "3")), "the others still hold what it had");
        assert!(!is_over(&stat("S", "1")) && !is_over("") && !is_over("7 (a) Z"));
    }

    #[test]
    fn flatpak_says_whose_program_it_is() {
        let of = |unit: &str| flatpak(&format!("0::/user.slice/user@1000.service/app.slice/{unit}\n"));
        assert_eq!(
            of("app-flatpak-com.google.Chrome-4242.scope").unwrap(),
            "com.google.Chrome"
        );
        assert_eq!(of("app-flatpak-org.a\\x2db.C-7.scope").unwrap(), "org.a-b.C");
        for other in [
            "foot.service",
            "app-flatpak-.scope",
            "app-flatpak--7.scope",
            "app-flatpak-a-7.service",
            "",
        ] {
            assert_eq!(of(other), None, "{other}");
        }
        assert_eq!(flatpak(""), None);
    }

    #[test]
    fn a_screen_starts_with_the_mode_it_prefers() {
        let modes = [
            (1920, 1080, 60_000, false),
            (1280, 800, 60_000, true),
            (1920, 1080, 144_000, false),
        ];
        assert_eq!(best_mode(&modes), Some(1));
        assert_eq!(
            best_mode(&[modes[0], modes[2]]),
            Some(1),
            "else the largest and fastest"
        );
        assert_eq!(best_mode(&[]), None);
    }

    #[test]
    fn a_person_chooses_the_size_and_the_rate() {
        let modes = [
            (1920, 1080, 59_940, true),
            (1920, 1080, 144_000, false),
            (1280, 720, 60_000, false),
        ];
        assert_eq!(mode_like(&modes, (1920, 1080, None)), Some(1), "the fastest");
        assert_eq!(mode_like(&modes, (1920, 1080, Some(60.0))), Some(0), "the nearest");
        assert_eq!(mode_like(&modes, (1280, 720, None)), Some(2));
        assert_eq!(mode_like(&modes, (800, 600, None)), None);
    }

    #[test]
    #[allow(clippy::float_cmp)] // three exact values
    fn a_dense_screen_draws_larger() {
        assert_eq!(scale((2560, 1600), (286, 179)), 2.0, "a 13-inch laptop");
        assert_eq!(scale((2560, 1440), (344, 194)), 1.5, "a 15-inch laptop");
        assert_eq!(scale((1920, 1080), (527, 296)), 1.0, "a 24-inch screen");
        assert_eq!(scale((3840, 2160), (597, 336)), 1.5, "a 27-inch screen with 4K");
        assert_eq!(scale((3840, 2160), (0, 0)), 1.0, "a projector that does not say");
        assert_eq!(scale((1280, 800), (120, 75)), 1.0, "too few lines to spare");
    }

    #[test]
    fn corners_leave_the_rest_of_a_window_whole() {
        let parts = cross([10, 20, 100, 50], 13);
        let has = |x, y| {
            parts
                .iter()
                .any(|[l, t, w, h]| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
        };
        for (x, y) in (10..110).flat_map(|x| (20..70).map(move |y| (x, y))) {
            let corner = !(23..97).contains(&x) && !(33..57).contains(&y);
            assert_eq!(has(x, y), !corner, "{x} {y}");
        }
        assert_eq!(cross([0, 0, 10, 10], 99)[1], [0, 5, 10, 0], "no more than there is");
    }

    #[test]
    fn a_picture_goes_into_memory_with_longer_rows() {
        let all = |size, place, lengths| rows(size, place, lengths).map(Vec::from_iter);
        assert_eq!(all([2, 2], [0, 8], [16, 16]), Some(vec![(0..8, 0), (8..16, 8)]));
        assert_eq!(all([2, 2], [3, 10], [16, 21]), Some(vec![(0..8, 3), (8..16, 13)]));
        // The dock's memory for a window of 770 by 680.
        let last = all([770, 680], [0, 3328], [2_094_400, 2_265_088]).unwrap()[679].clone();
        assert_eq!(last, (2_091_320..2_094_400, 2_259_712));
    }

    #[test]
    fn a_picture_never_leaves_the_memory() {
        let fits = |size, place, lengths| rows(size, place, lengths).is_some();
        assert!(!fits([2, 2], [3, 10], [16, 20]), "the memory ends one byte early");
        assert!(!fits([2, 2], [0, 8], [15, 16]), "the picture is too short");
        assert!(!fits([2, 2], [0, 7], [16, 99]), "a row does not fit in its place");
        for size in [[2, 0], [2, -1], [-2, 2]] {
            assert!(!fits(size, [0, 8], [99, 99]), "{size:?}");
        }
        for place in [[-1, 8], [0, -8]] {
            assert!(!fits([2, 2], place, [99, 99]), "{place:?}");
        }
        let most = i32::MAX;
        assert!(!fits([most, most], [most, most], [99, 99]));
        assert!(!row_fits(4, 1, usize::MAX, 4, 99, 99), "end offset overflow");
        assert!(!row_fits(usize::MAX, 2, 0, 0, 99, 99), "row*count overflow");
    }

    #[test]
    fn a_picture_shows_no_more_than_the_screen() {
        let of = |scale, wish| part([1920, 1080], scale, wish);
        assert_eq!(of(1.5, None), Some([0, 0, 1920, 1080]));
        assert_eq!(of(1.5, Some([10, 20, 100, 50])), Some([15, 30, 150, 75]));
        assert_eq!(of(1.0, Some([-50, 1000, 100, 500])), Some([0, 1000, 50, 80]));
        assert_eq!(of(1.0, Some([1920, 0, 10, 10])), None);
        assert_eq!(of(1.0, Some([0, 0, 0, 10])), None);
        let all = Some([i32::MIN, i32::MIN, i32::MAX, i32::MAX]);
        assert_eq!(of(2.0, all), None);
    }

    #[test]
    fn the_pointer_stays_on_a_screen() {
        let two = [[0, 0, 100, 100], [100, 0, 50, 50]];
        assert_eq!(on_screen(&two, 30.0, 40.0), (30.0, 40.0));
        assert_eq!(on_screen(&two, -5.0, 200.0), (0.0, 99.0));
        assert_eq!(on_screen(&two, 140.0, 60.0), (140.0, 49.0));
        assert_eq!(on_screen(&[], 7.0, 8.0), (7.0, 8.0));
    }

    #[test]
    fn fingers_touch_the_built_in_screen() {
        assert_eq!(with_glass(&["DP-1", "eDP-1"]), Some(1));
        assert_eq!(with_glass(&["DP-1", "HDMI-A-1"]), Some(0));
        assert_eq!(with_glass(&[]), None);
    }

    #[test]
    fn a_table_is_three_ramps() {
        assert_eq!(
            own_colours(3),
            [vec![0, 32767, 65535], vec![0, 32767, 65535], vec![0, 32767, 65535]]
        );
        assert_eq!(own_colours(0), [vec![], vec![], vec![]]);
        assert_eq!(own_colours(1), [vec![0], vec![0], vec![0]]);
        let bytes: Vec<u8> = (1..=6_u16).flat_map(u16::to_ne_bytes).collect();
        assert_eq!(ramps(&bytes), Some([vec![1, 2], vec![3, 4], vec![5, 6]]));
        assert_eq!(ramps(&bytes[..11]), None);
        assert_eq!(ramps(&[]), None);
    }

    #[test]
    fn the_arrow_has_its_tip_at_the_corner_and_an_edge_all_round() {
        let side = ARROW * 2;
        let pixels = arrow(side);
        assert_eq!(pixels.len(), usize::try_from(side * side * 4).unwrap());
        let at = |x: usize, y: usize| pixels[(y * 48 + x) * 4 + 3];
        assert_eq!((at(0, 1), at(47, 0), at(47, 47)), (255, 0, 0));
        let whites = pixels.chunks(4).filter(|p| p == &[255; 4]).count();
        let blacks = pixels.chunks(4).filter(|p| p == &[0, 0, 0, 255]).count();
        assert!(whites > 100 && blacks > whites, "{whites} {blacks}");
    }
}
