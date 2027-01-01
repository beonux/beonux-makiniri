// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Round corners and shadows, drawn by small programs on the graphics card.

use crate::plain;
use makiniri_desk::{Form, Line};
use smithay::{
    backend::renderer::{
        Texture,
        element::{
            Element, Id, Kind, RenderElement,
            surface::{WaylandSurfaceRenderElement, WaylandSurfaceTexture},
        },
        gles::{
            GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexProgram, Uniform, UniformName, UniformType,
        },
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Point, Rectangle, Scale, Size, Transform, user_data::UserDataMap},
};

/// Draws a form: a line round a rectangle, or the rectangle filled.
const FORM: &str = include_str!("shaders/form.frag");
/// Draws a window without its corners.
const WINDOW: &str = include_str!("shaders/window.frag");
/// Makes a picture soft, in one direction.
const FROST: &str = include_str!("shaders/frost.frag");

/// The three programs, ready to use.
#[derive(Clone, Debug)]
pub struct Shaders {
    form: GlesPixelProgram,
    pub window: GlesTexProgram,
    pub frost: GlesTexProgram,
}

impl Shaders {
    /// Give them to the graphics card.
    pub fn new(renderer: &mut GlesRenderer) -> Result<Self, GlesError> {
        let name = |name, kind| UniformName::new(name, kind);
        let form = [
            name("middle", UniformType::_2f),
            name("reach", UniformType::_2f),
            name("radius", UniformType::_1f),
            name("wide", UniformType::_1f),
            name("soft", UniformType::_1f),
            name("lean", UniformType::_2f),
            name("colour", UniformType::_4f),
        ];
        let window = [
            name("from", UniformType::_2f),
            name("by", UniformType::_2f),
            name("reach", UniformType::_2f),
            name("radius", UniformType::_1f),
        ];
        let frost = [name("next", UniformType::_2f), name("rim", UniformType::_2f)];
        Ok(Self {
            form: renderer.compile_custom_pixel_shader(FORM, &form)?,
            window: renderer.compile_custom_texture_shader(WINDOW, &window)?,
            frost: renderer.compile_custom_texture_shader(FROST, &frost)?,
        })
    }
}

/// What a window's program drew, without the corners of the window. It gives
/// no storage: a screen that showed it by itself would show the corners.
pub struct Rounded {
    pub inner: WaylandSurfaceRenderElement<GlesRenderer>,
    pub program: GlesTexProgram,
    /// The window on the screen, and the radius of its corners.
    pub window: Rectangle<i32, Physical>,
    pub radius: i32,
    /// How large it is drawn: 1 is as it is.
    size: f64,
}

impl Rounded {
    pub fn new(
        inner: WaylandSurfaceRenderElement<GlesRenderer>,
        shaders: &Shaders,
        window: Rectangle<i32, Physical>,
        radius: i32,
    ) -> Self {
        Self {
            inner,
            program: shaders.window.clone(),
            window,
            radius,
            size: 1.0,
        }
    }

    /// Drawn smaller or larger, by `size`, around the window's top left corner.
    pub fn drawn_at(self, size: f64) -> Self {
        Self { size, ..self }
    }

    /// Whether it is as large as its program drew it.
    fn is_own(&self) -> bool {
        (self.size - 1.0).abs() < 1e-9
    }

    /// The size of the program's picture in its own pixels, as `src` counts.
    /// `buffer_size` counts in points, which is half of it for GTK 3 on a
    /// sharp screen.
    fn picture(&self) -> Size<f64, Buffer> {
        match self.inner.texture() {
            WaylandSurfaceTexture::Texture(texture) => texture.size().to_f64(),
            WaylandSurfaceTexture::SolidColor(_) => self.inner.src().size,
        }
    }

    fn resized(&self, area: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
        if self.is_own() {
            return area;
        }
        let corner = self.window.loc.to_f64();
        let from = corner + (area.loc.to_f64() - corner).upscale(self.size);
        Rectangle::new(from, area.size.to_f64().upscale(self.size)).to_i32_round()
    }
}

impl Element for Rounded {
    fn id(&self) -> &Id {
        self.inner.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.inner.src()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.resized(self.inner.geometry(scale))
    }

    fn transform(&self) -> Transform {
        self.inner.transform()
    }

    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        let damage = self.inner.damage_since(scale, commit);
        if self.is_own() {
            return damage;
        }
        let small = |d: &Rectangle<i32, Physical>| d.to_f64().upscale(self.size).to_i32_up();
        damage.iter().map(small).collect()
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if !self.is_own() || self.alpha() < 1.0 {
            return OpaqueRegions::default();
        }
        let at = self.geometry(scale).loc;
        let full = plain::cross(
            [
                self.window.loc.x - at.x,
                self.window.loc.y - at.y,
                self.window.size.w,
                self.window.size.h,
            ],
            self.radius,
        );
        let full = full.map(|[x, y, w, h]| Rectangle::new((x, y).into(), (w, h).into()));
        let regions = self.inner.opaque_regions(scale);
        let pairs = regions
            .iter()
            .flat_map(|r| full.iter().map(move |f| r.intersection(*f)));
        pairs.flatten().collect()
    }

    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }

    fn kind(&self) -> Kind {
        self.inner.kind()
    }
}

impl RenderElement<GlesRenderer> for Rounded {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        let picture = self.picture();
        // Where a point of the program's picture is within the window. The
        // picture may be larger than the window, or a part of it.
        let by = (
            picture.w / src.size.w * f64::from(dst.size.w),
            picture.h / src.size.h * f64::from(dst.size.h),
        );
        let from = (
            f64::from(dst.loc.x - self.window.loc.x) - src.loc.x / picture.w * by.0,
            f64::from(dst.loc.y - self.window.loc.y) - src.loc.y / picture.h * by.1,
        );
        let uniforms = vec![
            Uniform::new("from", pair(from.0, from.1)),
            Uniform::new("by", pair(by.0, by.1)),
            Uniform::new("reach", half(self.window.size)),
            Uniform::new("radius", single(f64::from(self.radius))),
        ];
        frame.override_default_tex_program(self.program.clone(), uniforms);
        let drawn = RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque, cache);
        frame.clear_tex_program_override();
        drawn
    }
}

/// A form that stays the same keeps this, and so costs nothing in the next
/// picture.
#[derive(Clone, Debug, Default)]
pub struct Kept {
    id: Option<Id>,
    commit: CommitCounter,
    line: Option<Line>,
}

impl Kept {
    /// It is this line now.
    pub fn update(&mut self, line: Line) {
        self.id.get_or_insert_with(Id::new);
        if self.line != Some(line) {
            self.line = Some(line);
            self.commit.increment();
        }
    }
}

/// A form on the screen.
pub struct Drawn {
    program: GlesPixelProgram,
    id: Id,
    commit: CommitCounter,
    line: Line,
    form: Form,
    area: Rectangle<i32, Physical>,
    scale: f64,
}

impl Drawn {
    /// `kept` at `at` on a screen of this scale.
    pub fn new(shaders: &Shaders, kept: &Kept, at: Point<i32, Physical>, scale: Scale<f64>) -> Option<Self> {
        let line = kept.line?;
        let size = Size::<i32, smithay::utils::Logical>::from((line.area[2], line.area[3]));
        Some(Self {
            program: shaders.form.clone(),
            id: kept.id.clone()?,
            commit: kept.commit,
            line,
            form: line.form?,
            area: Rectangle::new(at, size.to_physical_precise_round(scale)),
            scale: scale.x,
        })
    }
}

impl Element for Drawn {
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

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for Drawn {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _: &[Rectangle<i32, Physical>],
        _: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        let [left, top, ..] = self.line.area;
        let [x, y, w, h] = self.form.frame;
        let pixels = |n: i32| f64::from(n) * self.scale;
        let lean = self.form.lean.unwrap_or((1000, 0));
        let [red, green, blue, cover] = self.line.colour.map(|c| f32::from(c) / 255.0);
        let uniforms = [
            Uniform::new(
                "middle",
                pair(pixels(x - left) + pixels(w) / 2.0, pixels(y - top) + pixels(h) / 2.0),
            ),
            Uniform::new("reach", pair(pixels(w) / 2.0, pixels(h) / 2.0)),
            Uniform::new("radius", single(pixels(self.form.radius))),
            // Wider than any screen: filled.
            Uniform::new("wide", single(self.form.wide.map_or(1e6, pixels))),
            Uniform::new("soft", single(pixels(self.form.soft).max(0.5))),
            Uniform::new("lean", pair(f64::from(lean.0) / 1000.0, f64::from(lean.1) / 1000.0)),
            Uniform::new("colour", (red * cover, green * cover, blue * cover, cover)),
        ];
        // The whole form, also when only a part of it is drawn.
        let size = (self.area.size.w, self.area.size.h).into();
        frame.render_pixel_shader_to(&self.program, src, dst, size, Some(damage), 1.0, &uniforms)
    }
}

#[allow(clippy::cast_possible_truncation)] // the card counts in f32
pub fn single(n: f64) -> f32 {
    n as f32
}

pub fn pair(a: f64, b: f64) -> (f32, f32) {
    (single(a), single(b))
}

pub fn half(size: Size<i32, Physical>) -> (f32, f32) {
    pair(f64::from(size.w) / 2.0, f64::from(size.h) / 2.0)
}
