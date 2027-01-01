// SPDX-FileCopyrightText: 2027 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows that belong to one task come back together: on a desktop of
//! their own, in their order and with their widths. It is one step, so
//! nobody sees them on the way.

use makiniri_layout::{Width, WindowId};

use crate::Desk;

impl Desk {
    /// Put these windows on an empty desktop of the screen in use, from left
    /// to right, each with its share of the screen, and use the first one.
    /// Those that stand like this already stay where they are. One that is
    /// gone or floats is left out.
    ///
    /// # Errors
    ///
    /// When none is left; nothing changes then.
    pub(crate) fn place_windows(&mut self, wanted: &[(u64, f64)]) -> Result<(), String> {
        let row = self.tiled(wanted);
        let (first, _) = *row.first().ok_or("no such window")?;
        self.set_overview(false);
        if !self.stand_alone(&row) {
            self.gather(&row);
        }
        for (id, share) in row {
            self.forget_squeeze(id);
            self.set_full(id, false);
            let strip = self.layout.strip_of(WindowId(id));
            // Each of them stands in a row now.
            let _ = strip.map(|s| s.set_width(WindowId(id), Width::Proportion(share)));
        }
        self.focus(first);
        Ok(())
    }

    /// Those of them that are there and do not float, each once.
    fn tiled(&self, wanted: &[(u64, f64)]) -> Vec<(u32, f64)> {
        let mut row: Vec<(u32, f64)> = Vec::new();
        for (id, share) in wanted {
            let known = self.window(*id).ok().filter(|id| !self.floats(*id));
            row.extend(
                known
                    .filter(|id| row.iter().all(|(o, _)| o != id))
                    .map(|id| (id, *share)),
            );
        }
        row
    }

    /// Whether these, and no others, are the columns of one desktop.
    fn stand_alone(&self, row: &[(u32, f64)]) -> bool {
        let (homes, places) = (self.homes(), self.places());
        let home = homes.get(&row[0].0);
        let beside = homes.values().filter(|h| Some(*h) == home).count();
        let in_order = |(at, (id, _)): (u64, &(u32, f64))| homes.get(id) == home && places.get(id) == Some(&(at, 1));
        home.is_some() && beside == row.len() && (1..).zip(row).all(in_order)
    }

    /// Bring them to the empty desktop that the screen in use keeps last.
    fn gather(&mut self, row: &[(u32, f64)]) {
        // One that waits in the dock has a place again first.
        for (id, _) in row {
            self.layout.bring_back(WindowId(*id));
        }
        let key = self.layout.spaces().find(|s| s.focused).map(|s| s.key);
        let last = self
            .layout
            .spaces()
            .filter(|s| Some(s.key) == key)
            .last()
            .map(|s| s.number);
        // It was there a moment ago.
        let _ = last.map(|number| self.layout.go_to(number));
        for (id, _) in row {
            self.layout.bring(WindowId(*id));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Desk;
    use crate::desk::tests::{desk, told};
    use crate::shell::tests::act;

    /// Five windows on one screen, a third of it each.
    fn five() -> Desk {
        let mut desk = desk(1);
        for name in ["b", "c", "d", "e"] {
            desk.open(told(name), 0).unwrap();
        }
        desk
    }

    /// What a program sends, and what it does to the desk.
    fn place(desk: &mut Desk, windows: &str) -> Result<(), String> {
        let line = format!(r#"{{"Action":{{"PlaceWindows":{{"windows":[{windows}]}}}}}}"#);
        act(desk, &line).map(|effect| assert_eq!(effect, None))
    }

    /// The columns of the desktop in use.
    fn row(desk: &Desk) -> Vec<u32> {
        let (homes, places) = (desk.homes(), desk.places());
        let here = homes[&desk.focused().unwrap()];
        let mut row: Vec<_> = places.iter().filter(|(id, _)| homes[id] == here).collect();
        row.sort_by_key(|(_, place)| **place);
        row.into_iter().map(|(id, _)| *id).collect()
    }

    fn width(desk: &Desk, id: u32) -> i32 {
        desk.state()
            .windows
            .iter()
            .find(|w| w.id == u64::from(id))
            .unwrap()
            .size
            .0
    }

    #[test]
    fn windows_of_a_task_come_to_a_desktop_of_their_own() {
        let mut desk = five();
        let others = desk.homes()[&1];
        desk.put_away(4);
        place(&mut desk, r#"{"id":4,"width":61.8},{"id":2,"width":38.2}"#).unwrap();
        assert_eq!(row(&desk), [4, 2], "in this order");
        assert_eq!(desk.focused(), Some(4));
        assert!(width(&desk, 4) > width(&desk, 2));
        assert_eq!([1, 3, 5].map(|id| desk.homes()[&id]), [others; 3], "the others stay");
    }

    #[test]
    fn a_second_press_moves_nothing() {
        let mut desk = five();
        let asked = r#"{"id":5,"width":50},{"id":3,"width":50}"#;
        place(&mut desk, asked).unwrap();
        let before = (desk.homes(), desk.places(), desk.shown());
        desk.focus(1);
        place(&mut desk, asked).unwrap();
        assert_eq!((desk.homes(), desk.places(), desk.shown()), before);
        place(&mut desk, r#"{"id":3,"width":50},{"id":5,"width":50}"#).unwrap();
        assert_eq!(row(&desk), [3, 5], "another order is another wish");
    }

    #[test]
    fn a_window_that_is_gone_or_floats_is_left_out() {
        let mut desk = five();
        desk.pop_out(2);
        let home = desk.homes()[&2];
        place(
            &mut desk,
            r#"{"id":2,"width":50},{"id":99,"width":50},{"id":1,"width":40},{"id":1,"width":90}"#,
        )
        .unwrap();
        assert_eq!(row(&desk), [1]);
        assert_eq!(desk.homes()[&2], home);
        let before = desk.homes();
        assert!(place(&mut desk, r#"{"id":99,"width":50}"#).is_err());
        assert_eq!(desk.homes(), before, "nothing changes when none is left");
    }

    #[test]
    fn a_wish_that_is_not_whole_is_refused() {
        let many = vec![r#"{"id":1,"width":50}"#; 33].join(",");
        for words in [
            "",
            r#"{"id":1}"#,
            r#"{"width":50}"#,
            r#"{"id":"1","width":50}"#,
            r#"{"id":1,"width":4}"#,
            r#"{"id":1,"width":101}"#,
            &many,
        ] {
            assert!(place(&mut five(), words).is_err(), "{words}");
        }
        assert!(act(&mut five(), r#"{"Action":{"PlaceWindows":{"windows":5}}}"#).is_err());
    }
}
