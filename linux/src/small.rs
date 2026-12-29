// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A picture made smaller, so that small letters stay as readable as they
//! can: each new pixel is the mean of all that it covers, by their share.

/// Width and height with the longer side at most `largest`, in the same
/// proportion, and never larger than before.
pub fn fit([wide, high]: [u32; 2], largest: u32) -> [u32; 2] {
    let longer = wide.max(high);
    if longer <= largest {
        return [wide, high];
    }
    let part = |side: u32| u64::from(side) * u64::from(largest) / u64::from(longer);
    [part(wide), part(high)].map(|side| u32::try_from(side).unwrap_or(largest).max(1))
}

/// Which of `from` places each of `to` places covers, and the share of each.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)] // sides of a screen
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f64 / to as f64;
    let one = |at: usize| {
        let (start, end) = (at as f64 * step, (at + 1) as f64 * step);
        let covered = start as usize..(end.ceil() as usize).min(from);
        let share = |place: usize| (end.min(place as f64 + 1.0) - start.max(place as f64)) / step;
        covered.map(|place| (place, share(place) as f32)).collect()
    };
    (0..to).map(one).collect()
}

/// Make a picture of four bytes a pixel smaller.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a mean of bytes fits a byte
pub fn shrink(pixels: &[u8], [wide, high]: [u32; 2], new: [u32; 2]) -> Vec<u8> {
    if [wide, high] == new {
        return pixels.to_vec();
    }
    let (wide, high) = (wide as usize, high as usize);
    let across = shares(wide, new[0] as usize);
    let mut all = Vec::with_capacity(across.len() * new[1] as usize * 4);
    for rows in shares(high, new[1] as usize) {
        let mut line = vec![0.0_f32; wide * 4];
        for (row, share) in rows {
            let bytes = pixels[row * wide * 4..].iter();
            line.iter_mut()
                .zip(bytes)
                .for_each(|(sum, byte)| *sum += share * f32::from(*byte));
        }
        for places in &across {
            let mean = |colour: usize| {
                places
                    .iter()
                    .map(|(at, share)| share * line[at * 4 + colour])
                    .sum::<f32>()
            };
            all.extend([0, 1, 2, 3].map(|colour| mean(colour).round() as u8));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_proportion() {
        assert_eq!(fit([3840, 2160], 1568), [1568, 882]);
        assert_eq!(fit([1080, 1920], 960), [540, 960]);
        assert_eq!(fit([300, 200], 1568), [300, 200], "it is never made larger");
        assert_eq!(fit([4000, 1], 100), [100, 1], "and never nothing");
    }

    #[test]
    fn a_new_pixel_is_the_mean_of_those_it_covers() {
        let row = |values: &[u8]| values.iter().flat_map(|v| [*v, 0, 0, 255]).collect::<Vec<u8>>();
        assert_eq!(shrink(&row(&[0, 100, 200, 100]), [4, 1], [2, 1]), row(&[50, 150]));
        // Three into two: each covers one and a half.
        assert_eq!(shrink(&row(&[0, 90, 180]), [3, 1], [2, 1]), row(&[30, 150]));
        assert_eq!(shrink(&row(&[0, 100, 200, 100]), [2, 2], [1, 1]), row(&[100]));
        assert_eq!(shrink(&row(&[7, 9]), [2, 1], [2, 1]), row(&[7, 9]));
    }

    #[test]
    fn one_colour_stays_that_colour() {
        for (from, to) in [([37, 23], [11, 7]), ([100, 60], [99, 59])] {
            let same = shrink(&[13, 200, 255, 255].repeat((from[0] * from[1]) as usize), from, to);
            assert_eq!(same, [13, 200, 255, 255].repeat((to[0] * to[1]) as usize));
        }
    }
}
