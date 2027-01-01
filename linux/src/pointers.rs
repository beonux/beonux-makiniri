// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pointer's pictures, from the theme that a person chose: an arrow,
//! a hand, a line in text. Each is read once, when it is first needed, at
//! the size that the screen's scale asks for. Without a theme there is an
//! arrow that we draw.

use crate::{plain, session::Programs, wm::Wm};
use makiniri_desk::{cursor, setup::Setup};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            },
            gles::GlesRenderer,
        },
    },
    input::pointer::{CursorIcon, CursorImageStatus, CursorImageSurfaceData},
    reexports::{
        calloop::timer::{TimeoutAction, Timer},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::compositor::with_states,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

/// The theme that GTK brings along.
const LAST: &str = "Adwaita";
/// How many themes are looked through, should they name each other.
const THEMES: usize = 16;

/// The point of a picture that a program drew, with which one points.
pub fn hotspot(picture: &WlSurface) -> Point<i32, Logical> {
    with_states(picture, |states| {
        let data = states.data_map.get::<CursorImageSurfaceData>();
        let data = data.and_then(|d| d.lock().ok());
        data.map(|d| d.hotspot).unwrap_or_default()
    })
}

struct Picture {
    buffer: MemoryRenderBuffer,
    size: (i32, i32),
    spot: Point<f64, Physical>,
}

/// One shape: its pictures, and how long each is seen.
struct Shape {
    pictures: Vec<Picture>,
    times: Vec<u32>,
}

/// The shapes that were needed so far.
#[derive(Default)]
pub struct Pointers {
    theme: Option<String>,
    size: u32,
    shapes: BTreeMap<(&'static str, u32), Shape>,
    /// A clock runs until the next picture of one that moves.
    ticks: bool,
}

/// Where themes are, the person's own first.
fn folders() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let data = data.or_else(|| Some(home.as_ref()?.join(".local/share")));
    let own = [data.map(|d| d.join("icons")), home.map(|h| h.join(".icons"))];
    let all = own.into_iter().flatten();
    all.chain([PathBuf::from("/usr/share/icons")]).collect()
}

/// The first file with one of these names, in this theme or in one that it
/// or its parents name.
fn find(folders: &[impl AsRef<Path>], theme: &str, names: &[&str]) -> Option<Vec<u8>> {
    let mut themes = vec![theme.to_owned()];
    let mut at = 0;
    while let Some(theme) = themes.get(at).cloned() {
        if let Some(file) = find_in_theme(folders, &theme, names, &mut themes) {
            return Some(file);
        }
        at += 1;
        if at == themes.len() && !themes.iter().any(|t| t == LAST) {
            themes.push(LAST.to_owned());
        }
    }
    None
}

fn find_in_theme(
    folders: &[impl AsRef<Path>],
    theme: &str,
    names: &[&str],
    themes: &mut Vec<String>,
) -> Option<Vec<u8>> {
    for folder in folders.iter().map(|f| f.as_ref().join(theme)) {
        if let Some(file) = names
            .iter()
            .find_map(|name| std::fs::read(folder.join("cursors").join(name)).ok())
        {
            return Some(file);
        }
        let index = std::fs::read_to_string(folder.join("index.theme")).unwrap_or_default();
        for parent in cursor::parents(&index) {
            if themes.len() < THEMES && !themes.contains(&parent) {
                themes.push(parent);
            }
        }
    }
    None
}

fn picture(pixels: &[u8], size: (i32, i32), spot: (i32, i32)) -> Picture {
    Picture {
        buffer: MemoryRenderBuffer::from_slice(pixels, Fourcc::Argb8888, size, 1, Transform::Normal, None),
        size,
        spot: (f64::from(spot.0), f64::from(spot.1)).into(),
    }
}

fn signed((a, b): (u32, u32)) -> (i32, i32) {
    (a.cast_signed(), b.cast_signed())
}

impl Shape {
    fn read(folders: &[impl AsRef<Path>], theme: &str, icon: CursorIcon, side: u32) -> Self {
        let names: Vec<&str> = [icon.name()].iter().chain(icon.alt_names()).copied().collect();
        let plain = CursorIcon::Default;
        let arrow: Vec<&str> = [plain.name()].iter().chain(plain.alt_names()).copied().collect();
        let read = |names: &[&str]| {
            let found = cursor::pictures(&find(folders, theme, names)?, side);
            (!found.is_empty()).then_some(found)
        };
        if let Some(found) = read(&names).or_else(|| read(&arrow)) {
            return Self {
                times: found.iter().map(|p| p.time).collect(),
                pictures: found
                    .iter()
                    .map(|p| picture(&p.pixels, signed(p.size), signed(p.spot)))
                    .collect(),
            };
        }
        let side = side.cast_signed();
        Self {
            pictures: vec![picture(&plain::arrow(side), (side, side), (0, 0))],
            times: Vec::new(),
        }
    }
}

impl Pointers {
    /// The pointer that the config file asks for, and programs draw too.
    pub fn start(setup: &Setup, programs: &mut Programs) -> Self {
        let mut pointers = Self::default();
        pointers.choose(setup.pointer.0.clone(), setup.pointer.1);
        let (theme, size) = pointers.told();
        programs.tell("XCURSOR_THEME", Some(theme));
        programs.tell("XCURSOR_SIZE", Some(&size.to_string()));
        pointers
    }

    /// The theme and the size from now on.
    pub fn choose(&mut self, theme: Option<String>, size: Option<u32>) {
        let theme = theme.or_else(|| std::env::var("XCURSOR_THEME").ok().filter(|t| cursor::is_name(t)));
        let size = size.or_else(|| std::env::var("XCURSOR_SIZE").ok()?.parse().ok());
        let size = size.filter(|s| (8..=256).contains(s)).unwrap_or(24);
        if (&theme, size) != (&self.theme, self.size) {
            (self.theme, self.size) = (theme, size);
            self.shapes.clear();
        }
    }

    /// What programs are told, so that they draw the same pointer.
    pub fn told(&self) -> (&str, u32) {
        (self.theme.as_deref().unwrap_or("default"), self.size)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // at most 256 times 10
    fn side(&self, scale: f64) -> u32 {
        (f64::from(self.size) * scale).round() as u32
    }

    /// The picture of this shape at `ms` milliseconds, with its point at
    /// `at`. It was read before.
    pub fn piece(
        &self,
        renderer: &mut GlesRenderer,
        icon: CursorIcon,
        (at, scale): (Point<f64, Logical>, Scale<f64>),
        ms: u64,
    ) -> Option<MemoryRenderBufferRenderElement<GlesRenderer>> {
        let shape = self.shapes.get(&(icon.name(), self.side(scale.x)))?;
        let picture = shape.pictures.get(cursor::turn(&shape.times, ms).0)?;
        #[allow(clippy::cast_possible_truncation)] // at most 512
        let units = |n: i32| (f64::from(n) / scale.x).round() as i32;
        let size = (units(picture.size.0), units(picture.size.1)).into();
        // All of the picture: else it is cut to `size` on a large scale.
        let all = Rectangle::from_size(Size::from(picture.size).to_f64());
        let corner = at.to_physical(scale) - picture.spot;
        let kind = Kind::Cursor;
        let buffer = &picture.buffer;
        MemoryRenderBufferRenderElement::from_buffer(renderer, corner, buffer, None, Some(all), Some(size), kind).ok()
    }
}

impl Wm {
    /// How far a pointer that moves is; the first picture for a person who
    /// wants no movement.
    pub fn pointer_time(&self) -> u64 {
        if self.desk.is_still() { 0 } else { self.since_start() }
    }

    /// Read the pointer's shape for every screen, and come back when its
    /// next picture is due.
    pub fn read_pointer(&mut self) {
        let CursorImageStatus::Named(icon) = self.cursor else {
            return;
        };
        let (mut next, now) = (None, self.pointer_time());
        for output in self.outputs() {
            let side = self.pointers.side(output.current_scale().fractional_scale());
            let theme = self.pointers.told().0.to_owned();
            let shape = self.pointers.shapes.entry((icon.name(), side));
            let shape = shape.or_insert_with(|| Shape::read(&folders(), &theme, icon, side));
            next = cursor::turn(&shape.times, now).1;
        }
        let Some(next) = next.filter(|_| !self.desk.is_still() && !self.pointers.ticks) else {
            return;
        };
        let timer = Timer::from_duration(Duration::from_millis(next));
        let added = self.events.insert_source(timer, |_, (), wm| {
            wm.pointers.ticks = false;
            wm.dirty = true;
            TimeoutAction::Drop
        });
        self.pointers.ticks = added.is_ok();
    }
}

#[cfg(test)]
mod tests {
    use super::{CursorIcon, LAST, Shape, find};
    use std::{fs, io, path::PathBuf};

    /// A folder with themes, gone at the end.
    struct Themes(PathBuf);

    impl Drop for Themes {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl Themes {
        fn new(name: &str) -> io::Result<Self> {
            let folder = std::env::temp_dir().join(format!("makiniri-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder)?;
            Ok(Self(folder))
        }

        /// A theme with the parents in `index`, and with one shape.
        fn theme(&self, name: &str, index: &str, shape: &str, file: &[u8]) -> io::Result<()> {
            let folder = self.0.join(name).join("cursors");
            fs::create_dir_all(&folder)?;
            fs::write(self.0.join(name).join("index.theme"), index)?;
            fs::write(folder.join(shape), file)
        }
    }

    /// A cursor file with one picture of one point, for `time` milliseconds.
    fn one_point(time: u32) -> Vec<u8> {
        let (header, list) = ([16, 0x1_0000, 1], [0xFFFD_0002, 24, 28]);
        let picture = [36, 0xFFFD_0002, 24, 1, 1, 1, 0, 0, time, 0xFFFF_FFFF];
        let numbers = header.into_iter().chain(list).chain(picture);
        let file = b"Xcur".iter().copied().chain(numbers.flat_map(u32::to_le_bytes));
        file.collect()
    }

    #[test]
    fn a_shape_that_a_theme_lacks_comes_from_its_parent_or_from_the_last_theme() -> io::Result<()> {
        let themes = Themes::new("parents")?;
        themes.theme("Child", "[Icon Theme]\nInherits=Child,Parent\n", "text", b"text")?;
        themes.theme("Parent", "Inherits=Child\n", "hand", b"hand")?;
        themes.theme(LAST, "", "wait", b"wait")?;
        let of = |name| find(&[&themes.0], "Child", &[name]);
        for name in ["text", "hand", "wait"] {
            assert_eq!(of(name).as_deref(), Some(name.as_bytes()), "{name}");
        }
        assert_eq!(of("move"), None, "themes that name each other come to an end");
        Ok(())
    }

    #[test]
    fn a_shape_that_no_theme_has_is_an_arrow() -> io::Result<()> {
        let themes = Themes::new("arrow")?;
        let drawn = Shape::read(&[&themes.0], "Nowhere", CursorIcon::Text, 24);
        assert_eq!((drawn.pictures[0].size, drawn.times.len()), ((24, 24), 0), "our own");
        themes.theme("Ours", "", "default", &one_point(70))?;
        themes.theme("Broken", "Inherits=Ours", "text", b"no picture")?;
        for theme in ["Ours", "Broken"] {
            let shape = Shape::read(&[&themes.0], theme, CursorIcon::Text, 24);
            assert_eq!(
                (shape.pictures[0].size, &shape.times[..]),
                ((1, 1), &[70][..]),
                "{theme}"
            );
        }
        Ok(())
    }
}
