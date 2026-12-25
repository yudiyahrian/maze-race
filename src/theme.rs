//! Colors, fonts and the few controls. The app looks like a running track: red ground, white
//! lines, and a dark scoreboard on top.

use crate::search::Algorithm;
use egui::{
    Align2, Color32, ColorImage, Context, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
    WidgetInfo, epaint::TextShape, pos2, vec2,
};
use std::sync::Arc;

pub const LINE: Color32 = Color32::from_rgb(0xFF, 0xF4, 0xE8);
pub const NIGHT: Color32 = Color32::from_rgb(0x16, 0x21, 0x1D);
pub const PANEL: Color32 = Color32::from_rgb(0x26, 0x35, 0x2F);
pub const PANEL_LIT: Color32 = Color32::from_rgb(0x35, 0x48, 0x40);
pub const DIM: Color32 = Color32::from_rgb(0xA9, 0xBA, 0xB1);
pub const YELLOW: Color32 = Color32::from_rgb(0xFF, 0xC5, 0x31);

pub const FLOOR: Color32 = Color32::from_rgb(0xFB, 0xF6, 0xEC);
pub const WALL: Color32 = Color32::from_rgb(0x22, 0x30, 0x2B);
pub const MUD: Color32 = Color32::from_rgb(0xDC, 0xC0, 0x98);
pub const MUD_DOTS: Color32 = Color32::from_rgb(0x93, 0x68, 0x37);
pub const WATER: Color32 = Color32::from_rgb(0xAE, 0xDC, 0xE6);
pub const WAVES: Color32 = Color32::from_rgb(0x2F, 0x83, 0x9C);

pub const fn runner(algorithm: Algorithm) -> Color32 {
    match algorithm {
        Algorithm::AStar => Color32::from_rgb(0x1D, 0x5F, 0xD6),
        Algorithm::Dijkstra => Color32::from_rgb(0xE0, 0x7A, 0x00),
        Algorithm::Bfs => Color32::from_rgb(0x8B, 0x35, 0xC9),
    }
}

/// Text to read.
pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Lane numbers, names and results.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn install(ctx: &Context) -> TextureHandle {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, family: FontFamily, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        fonts.families.entry(family).or_default().push(name.to_owned());
    };
    let barlow: &'static [u8] = include_bytes!("../assets/fonts/Barlow-Medium.ttf");
    add("Barlow", FontFamily::Proportional, barlow);
    add("Barlow", FontFamily::Monospace, barlow);
    let condensed: &'static [u8] = include_bytes!("../assets/fonts/BarlowCondensed-ExtraBold.ttf");
    add("Barlow Condensed", FontFamily::Name("bold".into()), condensed);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);

    ctx.load_texture("track", rubber(), TextureOptions::LINEAR_REPEAT)
}

/// The grainy rubber of a running track.
fn rubber() -> ColorImage {
    const SIZE: usize = 96;
    let mut rng = crate::rng::Rng::new(4);
    let pixels = (0..SIZE * SIZE)
        .map(|_| match rng.below(12) {
            0 => Color32::from_rgb(0xA3, 0x39, 0x22),
            1 => Color32::from_rgb(0xC4, 0x50, 0x34),
            2 | 3 => Color32::from_rgb(0xAE, 0x3F, 0x27),
            _ => Color32::from_rgb(0xB5, 0x43, 0x2A),
        })
        .collect();
    ColorImage::new([SIZE, SIZE], pixels)
}

pub fn paint_track(painter: &Painter, rect: Rect, track: &TextureHandle) {
    let size = track.resolution_vec2();
    let uv = Rect::from_min_max(
        pos2(rect.min.x / size.x, rect.min.y / size.y),
        pos2(rect.max.x / size.x, rect.max.y / size.y),
    );
    painter.image(track.id(), rect, uv, Color32::WHITE);
}

/// The number on a runner's shirt, slightly tilted, with a safety pin in every corner.
pub fn paint_bib(painter: &Painter, center: Pos2, height: f32, text: &str) {
    let angle = -0.09_f32;
    let galley = painter.layout_no_wrap(text.to_owned(), bold(height * 0.74), NIGHT);
    let half = vec2(galley.size().x / 2.0 + height * 0.34, height / 2.0);
    let turn = |v: Vec2| center + vec2(v.x * angle.cos() - v.y * angle.sin(), v.x * angle.sin() + v.y * angle.cos());
    let corners = [vec2(-half.x, -half.y), vec2(half.x, -half.y), half, vec2(-half.x, half.y)];
    let outline = Stroke::new(height * 0.05, NIGHT);
    painter.add(Shape::convex_polygon(corners.map(turn).to_vec(), Color32::WHITE, outline));
    for corner in corners {
        painter.circle_filled(
            turn(corner - vec2(corner.x.signum(), corner.y.signum()) * height * 0.15),
            height * 0.04,
            NIGHT,
        );
    }
    let top_left = turn(-galley.size() / 2.0);
    painter.add(TextShape::new(top_left, galley, NIGHT).with_angle(angle));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// The one thing to press next.
    Main,
    Plain,
    /// One of several choices.
    Choice {
        chosen: bool,
    },
}

pub fn button(ui: &Ui, rect: Rect, text: &str, look: Look, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(("button", text)), sense);
    let chosen = look == Look::Choice { chosen: true };
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, text));

    let lit = response.hovered() && enabled;
    let (fill, ink) = match look {
        Look::Main => (if lit { Color32::from_rgb(0xFF, 0xD8, 0x6B) } else { YELLOW }, NIGHT),
        Look::Choice { chosen: true } => (LINE, NIGHT),
        _ if !enabled => (NIGHT, Color32::from_rgb(0x66, 0x78, 0x70)),
        _ => (if lit { PANEL_LIT } else { PANEL }, LINE),
    };
    let rect = if response.is_pointer_button_down_on() { rect.shrink(1.0) } else { rect };
    let radius = CornerRadius::same(3);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    if response.has_focus() {
        painter.rect_stroke(rect.expand(3.0), radius, Stroke::new(2.0, LINE), StrokeKind::Middle);
    }
    let font =
        if look == Look::Main { bold(rect.height() * 0.6) } else { body((rect.height() * 0.42).clamp(14.0, 17.0)) };
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, ink);
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// Cuts a strip off a rectangle.
pub fn cut_top(rect: &mut Rect, height: f32) -> Rect {
    let (top, rest) = rect.split_top_bottom_at_y(rect.top() + height);
    *rect = rest;
    top
}

pub fn cut_bottom(rect: &mut Rect, height: f32) -> Rect {
    let (rest, bottom) = rect.split_top_bottom_at_y(rect.bottom() - height);
    *rect = rest;
    bottom
}

pub fn cut_left(rect: &mut Rect, width: f32) -> Rect {
    let (left, rest) = rect.split_left_right_at_x(rect.left() + width);
    *rect = rest;
    left
}

pub fn cut_right(rect: &mut Rect, width: f32) -> Rect {
    let (rest, right) = rect.split_left_right_at_x(rect.right() - width);
    *rect = rest;
    right
}

/// Splits a rectangle into columns of the same width.
pub fn columns<const N: usize>(rect: Rect, gap: f32) -> [Rect; N] {
    let width = (rect.width() - gap * (N as f32 - 1.0)) / N as f32;
    std::array::from_fn(|n| {
        Rect::from_min_size(rect.min + vec2(n as f32 * (width + gap), 0.0), vec2(width, rect.height()))
    })
}

pub fn rows<const N: usize>(rect: Rect, gap: f32) -> [Rect; N] {
    let height = (rect.height() - gap * (N as f32 - 1.0)) / N as f32;
    std::array::from_fn(|n| {
        Rect::from_min_size(rect.min + vec2(0.0, n as f32 * (height + gap)), vec2(rect.width(), height))
    })
}
