// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of a pointer, read from a file of a cursor theme.
//!
//! Such a file begins with `Xcur`, then a list of what it holds: for each
//! picture its size and where it begins. A picture has its width, height,
//! the point that points, how long it is shown, and its pixels. A pointer
//! that moves has several pictures of one size.
//!
//! A theme can come from anywhere, so nothing here is trusted: a wrong
//! file has no pictures, or fewer.

/// `Xcur`, as a number.
const MAGIC: u32 = 0x7275_6358;
/// What the list calls a picture.
const PICTURE: u32 = 0xFFFD_0002;
/// The longest side of a picture, in pixels.
const SIDE: u32 = 512;
/// The most entries that are read; a pointer that moves has about 60, at
/// each of six sizes.
const MOST: u32 = 1024;

/// One picture of a pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Its width and height in pixels.
    pub size: (u32, u32),
    /// The point that points.
    pub spot: (u32, u32),
    /// Milliseconds until the next picture.
    pub time: u32,
    /// Blue, green, red and opacity of each pixel, row by row.
    pub pixels: Vec<u8>,
}

/// So many numbers that begin here.
fn words<const N: usize>(file: &[u8], at: usize) -> Option<[u32; N]> {
    let part = file.get(at..).filter(|part| part.len() >= 4 * N)?;
    Some(std::array::from_fn(|n| {
        let at = 4 * n;
        u32::from_le_bytes([part[at], part[at + 1], part[at + 2], part[at + 3]])
    }))
}

/// The pictures whose size is nearest to `side`, in their order.
#[must_use]
pub fn pictures(file: &[u8], side: u32) -> Vec<Picture> {
    let list = entries(file).unwrap_or_default();
    let nearest = list.iter().map(|(size, _)| *size).min_by_key(|s| s.abs_diff(side));
    let chosen = list.iter().filter(|(size, _)| Some(*size) == nearest);
    chosen.filter_map(|(_, at)| picture(file, *at)).collect()
}

/// The size of each picture, and where it begins.
fn entries(file: &[u8]) -> Option<Vec<(u32, usize)>> {
    let [_, head, _, count] = words::<4>(file, 0).filter(|[magic, ..]| *magic == MAGIC)?;
    let entry = |n: u32| words::<3>(file, (head as usize).saturating_add(12 * n as usize));
    let all = (0..count.min(MOST)).map_while(entry);
    let pictures = all.filter(|[kind, ..]| *kind == PICTURE);
    Some(pictures.map(|[_, size, at]| (size, at as usize)).collect())
}

fn picture(file: &[u8], at: usize) -> Option<Picture> {
    let good = |w: &[u32; 9]| w[1] == PICTURE && [w[4], w[5]].iter().all(|n| (1..=SIDE).contains(n));
    let [head, _, _, _, wide, high, x, y, time] = words(file, at).filter(good)?;
    let first = at.saturating_add(head as usize);
    let end = first.saturating_add((wide * high * 4) as usize);
    let pixels = file.get(first..end)?.to_vec();
    Some(Picture {
        size: (wide, high),
        spot: (x.min(wide - 1), y.min(high - 1)),
        time,
        pixels,
    })
}

/// Which picture is seen after `ms` milliseconds, and in how many the next
/// one comes; none for a pointer that stands still.
#[must_use]
pub fn turn(times: &[u32], ms: u64) -> (usize, Option<u64>) {
    let round: u64 = times.iter().map(|t| u64::from(*t)).sum();
    if times.len() < 2 || round == 0 {
        return (0, None);
    }
    find_turn(times, ms % round)
}

fn find_turn(times: &[u32], now: u64) -> (usize, Option<u64>) {
    let mut end = 0;
    times
        .iter()
        .enumerate()
        .find_map(|(at, &time)| {
            end += u64::from(time);
            (now < end).then(|| (at, Some(end - now)))
        })
        .unwrap_or((0, None))
}

/// The themes that a theme's `index.theme` names for what it lacks.
#[must_use]
pub fn parents(index: &str) -> Vec<String> {
    let line = index.lines().find_map(|l| l.trim().strip_prefix("Inherits"));
    let names = line.and_then(|l| l.trim_start().strip_prefix('=')).unwrap_or_default();
    let names = names.split([',', ';']).map(str::trim);
    names.filter(|n| is_name(n)).map(str::to_owned).collect()
}

/// Whether this is the name of a folder, and not a way out of it.
#[must_use]
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains('/')
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod tests;
