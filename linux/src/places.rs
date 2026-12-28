// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the screens stand on the desktop: where a person wants them, and
//! never apart, for the pointer cannot cross a gap.

type Pair = (i32, i32);

/// A screen: left, top, width and height.
type Area = [i32; 4];

/// How far the second screen is after the end of the first one, or before
/// its start, across (0) or down (1). Zero when they touch; None when they
/// share a part of it.
fn apart(one: Area, other: Area, side: usize) -> Option<i32> {
    let after = other[side] - one[side] - one[side + 2];
    let before = other[side] + other[side + 2] - one[side];
    match (after >= 0, before <= 0) {
        (true, _) => Some(after),
        (_, true) => Some(before),
        _ => None,
    }
}

/// The straight way that the second screen goes to touch the first, right
/// and down. None when they lie over each other, or meet at a corner at most.
fn way(one: Area, other: Area) -> Option<Pair> {
    match (apart(one, other, 0), apart(one, other, 1)) {
        (Some(gap), None) => Some((-gap, 0)),
        (None, Some(gap)) => Some((0, -gap)),
        _ => None,
    }
}

fn overlap(one: Area, other: Area) -> bool {
    apart(one, other, 0).is_none() && apart(one, other, 1).is_none()
}

/// The screens with the gaps between them closed; the first one stays. None
/// when two lie over each other, or one has no straight way to the others.
fn together(mut areas: Vec<Area>) -> Option<Vec<Area>> {
    let mut order: Vec<usize> = (0..areas.len()).collect();
    order.sort_by_key(|at| (areas[*at][0], areas[*at][1]));
    for done in 1..order.len() {
        let (there, rest) = order.split_at(done);
        let near = |place: usize| {
            let ways = there.iter().filter_map(|old| way(areas[*old], areas[rest[place]]));
            ways.min_by_key(|(right, down)| right.abs() + down.abs())
        };
        let ways = (0..rest.len()).filter_map(|place| Some((near(place)?, place)));
        let ((right, down), place) = ways.min_by_key(|((right, down), _)| right.abs() + down.abs())?;
        order.swap(done, done + place);
        let area = &mut areas[order[done]];
        area[0] += right;
        area[1] += down;
    }
    let clear = |at: usize| areas[at + 1..].iter().all(|other| !overlap(areas[at], *other));
    (0..areas.len()).all(clear).then_some(areas)
}

/// The corner of each screen, from its size and the place wished for it. One
/// without a wish has its place in a row, in the order they come in. A gap is
/// closed. Where that is not possible, they stand in a row, or in a column if
/// that is what the places look like, in the order of the places.
pub fn corners(sizes: &[Pair], wishes: &[Option<Pair>]) -> Vec<Pair> {
    let row = sizes.iter().scan(0, |next, (width, _)| {
        let here = (*next, 0);
        *next += width;
        Some(here)
    });
    let goals: Vec<Pair> = row.zip(wishes).map(|(here, wish)| wish.unwrap_or(here)).collect();
    let areas = goals.iter().zip(sizes).map(|((x, y), (w, h))| [*x, *y, *w, *h]);
    if let Some(areas) = together(areas.collect()) {
        return areas.iter().map(|[x, y, ..]| (*x, *y)).collect();
    }
    let column = goals.iter().any(|w| w.1 != goals[0].1) && goals.iter().all(|w| w.0 == goals[0].0);
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|at| (goals[*at], wishes[*at].is_none()));
    let (mut all, mut next) = (vec![(0, 0); sizes.len()], 0);
    for at in order {
        all[at] = if column { (0, next) } else { (next, 0) };
        next += if column { sizes[at].1 } else { sizes[at].0 };
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [Pair; 2] = [(1920, 1080), (1080, 1920)];

    fn two(first: Pair, second: Pair) -> Vec<Pair> {
        corners(&SIZES, &[Some(first), Some(second)])
    }

    #[test]
    fn screens_stand_where_a_person_puts_them() {
        assert_eq!(two((0, 1920), (420, 0)), [(0, 1920), (420, 0)], "above");
        assert_eq!(two((1080, 0), (0, 0)), [(1080, 0), (0, 0)], "on the left");
        assert_eq!(corners(&[], &[]), []);
        assert_eq!(corners(&SIZES[..1], &[Some((2304, 0))]), [(2304, 0)]);
    }

    #[test]
    fn without_a_wish_they_stand_side_by_side() {
        for wishes in [[None, None], [Some((9, 9)), None]] {
            assert_eq!(corners(&SIZES, &wishes), [(0, 0), (1920, 0)]);
        }
    }

    #[test]
    fn one_wish_is_enough() {
        assert_eq!(
            corners(&SIZES, &[None, Some((-5000, 0))]),
            [(-3920, 0), (-5000, 0)],
            "far to the left"
        );
        assert_eq!(
            corners(&SIZES, &[None, Some((0, 0))]),
            [(1080, 0), (0, 0)],
            "in its place"
        );
        assert_eq!(
            corners(&SIZES, &[Some((5000, 100)), None]),
            [(3000, 100), (1920, 0)],
            "past the other"
        );
    }

    #[test]
    fn a_gap_is_closed_from_each_side() {
        assert_eq!(two((0, 0), (2304, 100)), [(0, 0), (1920, 100)]);
        assert_eq!(two((2304, 0), (0, 0)), [(1080, 0), (0, 0)]);
        assert_eq!(two((0, 0), (50, 1500)), [(0, 0), (50, 1080)]);
        assert_eq!(two((0, 3000), (50, 0)), [(0, 3000), (50, 1080)]);
    }

    #[test]
    fn screens_that_lie_over_each_other_or_meet_at_a_corner_keep_their_order() {
        assert_eq!(two((0, 0), (1919, 0)), [(0, 0), (1920, 0)]);
        assert_eq!(two((683, 0), (0, 0)), [(1080, 0), (0, 0)], "the left one grew");
        assert_eq!(two((0, 0), (1920, 1080)), [(0, 0), (1920, 0)], "a corner");
        assert_eq!(two((0, 0), (0, 700)), [(0, 0), (0, 1080)], "the upper one grew");
    }

    /// Whether the pointer can go from each screen to every other one.
    fn crossed(areas: &[Area]) -> bool {
        let mut seen = vec![0];
        let mut at = 0;
        while at < seen.len() {
            for next in 0..areas.len() {
                if !seen.contains(&next) && way(areas[seen[at]], areas[next]) == Some((0, 0)) {
                    seen.push(next);
                }
            }
            at += 1;
        }
        seen.len() == areas.len()
    }

    #[test]
    fn three_screens_always_touch_and_never_overlap() {
        let sizes = [(3, 2), (2, 3), (1, 1)];
        let places = || (0..7).flat_map(|x| (0..7).map(move |y| Some((x, y))));
        for (a, b, c) in places().flat_map(|a| places().flat_map(move |b| places().map(move |c| (a, b, c)))) {
            let found = corners(&sizes, &[a, b, c]);
            let areas: Vec<Area> = found.iter().zip(sizes).map(|((x, y), (w, h))| [*x, *y, w, h]).collect();
            assert!(crossed(&areas), "{a:?} {b:?} {c:?}: {areas:?}");
            for (one, other) in [(0, 1), (0, 2), (1, 2)] {
                assert!(!overlap(areas[one], areas[other]), "{a:?} {b:?} {c:?}: {areas:?}");
            }
        }
    }
}
