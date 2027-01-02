// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Frosted glass: what lies behind a panel is soft where the panel asks for
//! it, with `ext-background-effect-v1`.
//!
//! A [`Frost`] lies right behind the surface that asks. When something below
//! it changed, it copies that part of the screen into a small picture, an
//! eighth as wide and as high, and makes it soft in two passes. While nothing
//! changes, the small picture is drawn again and costs nothing more.

use crate::{
    kept::kept,
    round::{Shaders, half, pair, single},
    wm::Wm,
};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, BlitFrame, Color32F, Frame, FrameContext, Offscreen, Renderer, Texture, TextureFilter,
            element::{Element, Id, RenderElement},
            gles::{GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform},
            utils::{CommitCounter, with_renderer_surface_state},
        },
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform, user_data::UserDataMap},
    wayland::{
        background_effect::{BackgroundEffectSurfaceCachedState, ExtBackgroundEffectHandler},
        compositor::{RectangleKind, RegionAttributes, with_states},
    },
};
use std::{cell::RefCell, sync::Mutex};

/// The name of our piece beside those of the surface it belongs to. The
/// parts of a window have the first four.
const NAME: usize = 8;

/// The first copy is a quarter as wide and as high, the soft one an eighth;
/// on a screen of scale 2 half of that, so that it looks as soft.
const COPY: i32 = 4;
const SMALL: i32 = 8;

impl ExtBackgroundEffectHandler for Wm {}

/// The region that a surface asked for last, and how often it changed.
#[derive(Default)]
struct Asked(Mutex<(Vec<[i32; 4]>, CommitCounter)>);

/// A window's place, and the radius of its corners.
pub type Corners = (Rectangle<i32, Physical>, i32);

/// What is soft behind one surface.
pub struct Frost {
    id: Id,
    commit: CommitCounter,
    /// All of it on the screen, and its parts, seen from its corner.
    area: Rectangle<i32, Physical>,
    parts: Vec<Rectangle<i32, Physical>>,
    corners: Option<Corners>,
    /// The scale of the screen in whole numbers.
    scale: i32,
    soften: GlesTexProgram,
    window: GlesTexProgram,
}

/// The soft picture of a screen, and the two it is made from.
struct Pane {
    size: Size<i32, Physical>,
    copy: GlesTexture,
    soft: GlesTexture,
    half: GlesTexture,
}

/// The parts of a region that are within a surface of this size.
fn parts(region: &RegionAttributes, size: Size<i32, Logical>) -> Vec<Rectangle<i32, Logical>> {
    let mut parts = Vec::new();
    for (kind, area) in &region.rects {
        match kind {
            RectangleKind::Add => parts.extend(area.intersection(Rectangle::from_size(size))),
            RectangleKind::Subtract => parts = Rectangle::subtract_rects_many_in_place(parts, [*area]),
        }
    }
    parts.retain(|part| !part.is_empty());
    parts
}

fn blur_parts(surface: &WlSurface, size: Size<i32, Logical>) -> Option<(Vec<Rectangle<i32, Logical>>, CommitCounter)> {
    with_states(surface, |states| {
        let mut state = states.cached_state.get::<BackgroundEffectSurfaceCachedState>();
        let parts = parts(state.current().blur_region.as_ref()?, size);
        let asked = states.data_map.get_or_insert_threadsafe(Asked::default);
        let mut asked = asked.0.lock().ok()?;
        let plain: Vec<_> = parts.iter().map(plain_of).collect();
        if asked.0 != plain {
            asked.0 = plain;
            asked.1.increment();
        }
        Some((parts, asked.1))
    })
}

impl Frost {
    /// What `surface`, drawn at `at`, asks for.
    pub fn behind(
        shaders: &Shaders,
        surface: &WlSurface,
        (at, scale): (Point<i32, Physical>, Scale<f64>),
        corners: Option<Corners>,
    ) -> Option<Self> {
        let size = with_renderer_surface_state(surface, |state| state.surface_size())??;
        let (parts, commit) = blur_parts(surface, size)?;
        let whole = parts.iter().copied().reduce(Rectangle::merge)?;
        let area: Rectangle<i32, Physical> = whole.to_physical_precise_round(scale);
        let seen = |part: &Rectangle<i32, Logical>| {
            let mut part: Rectangle<i32, Physical> = part.to_physical_precise_round(scale);
            part.loc -= area.loc;
            part
        };
        Some(Self {
            id: Id::from_wayland_resource(surface).namespaced(NAME),
            commit,
            area: Rectangle::new(at + area.loc, area.size),
            parts: parts.iter().map(seen).collect(),
            corners,
            scale: Size::<i32, Logical>::from((1, 1))
                .to_physical_precise_round::<_, i32>(scale)
                .w
                .max(1),
            soften: shaders.frost.clone(),
            window: shaders.window.clone(),
        })
    }

    /// Copy what is on the screen in `area`, and make it soft.
    fn soften(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        area: Rectangle<i32, Physical>,
        pane: &mut Pane,
    ) -> Result<(), GlesError> {
        // The card holds the picture as the panel shows it, which may be turned.
        let turn = frame.transformation();
        let there = turn.transform_rect_in(area, &frame.output_size());
        let copied = Rectangle::from_size(pane.copy.size().to_logical(1, Transform::Normal).to_physical(1));
        let mut copy = frame.renderer().as_mut().bind(&mut pane.copy)?;
        let _ = frame.blit_to(&mut copy, there, copied, TextureFilter::Linear)?;
        drop(copy);
        let mut guard = frame.renderer();
        let renderer = guard.as_mut();
        let Size { w, h, .. } = pane.size;
        let step = |x: i32, y: i32| {
            let point = pair(1.0 / f64::from(w), 1.0 / f64::from(h));
            let next = (single(f64::from(x)) * point.0, single(f64::from(y)) * point.1);
            [
                Uniform::new("next", next),
                Uniform::new("rim", (point.0 / 2.0, point.1 / 2.0)),
            ]
        };
        fill(renderer, &pane.copy, &mut pane.soft, turn.invert(), None)?;
        fill(
            renderer,
            &pane.soft,
            &mut pane.half,
            Transform::Normal,
            Some((&self.soften, &step(1, 0))),
        )?;
        fill(
            renderer,
            &pane.half,
            &mut pane.soft,
            Transform::Normal,
            Some((&self.soften, &step(0, 1))),
        )
    }
}

/// One program, and what it is told.
type Pass<'a> = Option<(&'a GlesTexProgram, &'a [Uniform<'a>])>;

/// Draw all of one picture over all of another.
fn fill(
    renderer: &mut GlesRenderer,
    from: &GlesTexture,
    to: &mut GlesTexture,
    turn: Transform,
    pass: Pass<'_>,
) -> Result<(), GlesError> {
    let size = to.size().to_logical(1, Transform::Normal).to_physical(1);
    let whole = Rectangle::from_size(size);
    let all = Rectangle::from_size(from.size().to_f64());
    let mut target = renderer.bind(to)?;
    let mut frame = renderer.render(&mut target, size, Transform::Normal)?;
    frame.clear(Color32F::BLACK, &[whole])?;
    let (program, told) = pass.unzip();
    frame.render_texture_from_to(
        from,
        all,
        whole,
        &[whole],
        &[],
        turn,
        1.0,
        program,
        told.unwrap_or_default(),
    )?;
    // The card does one after the other; nothing here waits for it.
    frame.finish().map(drop)
}

impl Pane {
    /// Three pictures for an area this large, each with two points at least.
    fn new(renderer: &mut GlesRenderer, (area, turn, scale): Shape) -> Result<Self, GlesError> {
        let part = |n: i32| Size::<i32, Buffer>::from(((area.w / n / scale).max(2), (area.h / n / scale).max(2)));
        let mut make = |size| renderer.create_buffer(Fourcc::Abgr8888, size);
        Ok(Self {
            size: part(SMALL).to_logical(1, Transform::Normal).to_physical(1),
            copy: make(turn.transform_size(part(COPY)))?,
            soft: make(part(SMALL))?,
            half: make(part(SMALL))?,
        })
    }
}

fn plain_of(area: &Rectangle<i32, Logical>) -> [i32; 4] {
    [area.loc.x, area.loc.y, area.size.w, area.size.h]
}

/// What a pane is made for: the size of the area, the turn of the screen and
/// its scale in whole numbers.
type Shape = (Size<i32, Physical>, Transform, i32);

/// A pane and its shape. Without a pane the last copy failed, and nothing is
/// drawn.
type Held = Option<(Shape, Option<Pane>)>;

impl Element for Frost {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        self.commit
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        let size = self.area.size;
        Rectangle::from_size((f64::from(size.w), f64::from(size.h)).into())
    }

    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.area
    }

    fn is_framebuffer_effect(&self) -> bool {
        true
    }
}

impl RenderElement<GlesRenderer> for Frost {
    fn capture_framebuffer(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), GlesError> {
        let held = cache.get_or_insert(|| RefCell::new(Held::None));
        let mut held = held.borrow_mut();
        let made_for = (dst.size, frame.transformation(), self.scale);
        let pane = held
            .take()
            .filter(|(was, _)| *was == made_for)
            .and_then(|(_, pane)| pane);
        let made = match pane {
            Some(pane) => Ok(pane),
            None => Pane::new(frame.renderer().as_mut(), made_for),
        };
        let soft = made.and_then(|mut pane| self.soften(frame, dst, &mut pane).map(|()| pane));
        *held = Some((made_for, kept(soft, "a panel stays clear")));
        Ok(())
    }

    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        let Some(held) = cache.and_then(UserDataMap::get::<RefCell<Held>>) else {
            return Ok(());
        };
        let held = held.borrow();
        let Some((_, Some(pane))) = &*held else { return Ok(()) };
        let parts = self.parts.iter();
        let damage: Vec<_> = parts
            .flat_map(|p| damage.iter().filter_map(|d| d.intersection(*p)))
            .collect();
        if damage.is_empty() {
            return Ok(());
        }
        // Half a point less on each side: past the rim the picture begins again.
        let size = pane.soft.size().to_f64();
        let inner = Rectangle::new((0.5, 0.5).into(), (size.w - 1.0, size.h - 1.0).into());
        let told = self.corners.map(|(window, radius)| {
            // Where a point of the soft picture is within the window.
            let (wide, high) = (
                f64::from(dst.size.w) / inner.size.w,
                f64::from(dst.size.h) / inner.size.h,
            );
            let at = (dst.loc - window.loc).to_f64();
            [
                Uniform::new("from", pair(at.x - wide * inner.loc.x, at.y - high * inner.loc.y)),
                Uniform::new("by", pair(wide * size.w, high * size.h)),
                Uniform::new("reach", half(window.size)),
                Uniform::new("radius", single(f64::from(radius))),
            ]
        });
        let program = told.as_ref().map(|_| &self.window);
        let told = told.as_ref().map_or(&[][..], |t| &t[..]);
        frame.render_texture_from_to(
            &pane.soft,
            inner,
            dst,
            &damage,
            &[],
            Transform::Normal,
            1.0,
            program,
            told,
        )
    }
}
