//! Original vector artwork drawn in code: a generic over-ear headphone illustration and
//! the app's icons. No product photography or brand artwork is used.

use std::f32::consts::{PI, TAU};

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::theme::pal;

fn arc_points(c: Pos2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

fn ellipse(c: Pos2, rx: f32, ry: f32, n: usize) -> Vec<Pos2> {
    (0..n)
        .map(|i| {
            let a = TAU * i as f32 / n as f32;
            c + vec2(a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

/// Over-ear headphones seen from the front, in the spirit of the MOMENTUM 4: a slim
/// headband, tall oval cups, metal sliders. Fitted in `r` (aspect ≈ 1 : 1). Original
/// drawing: no product photography or logo.
pub fn headphones(p: &Painter, r: Rect, _accent: Color32) {
    let pl = pal();
    let s = r.width().min(r.height()) / 200.0;
    let c = r.center();
    let at = |x: f32, y: f32| c + vec2(x * s, y * s);
    let metal = if pl.dark {
        Color32::from_rgb(0x86, 0x86, 0x8C)
    } else {
        Color32::from_rgb(0xA4, 0xA4, 0xAA)
    };
    let shine = Color32::from_white_alpha(if pl.dark { 40 } else { 70 });

    // Soft floor shadow.
    p.add(Shape::convex_polygon(
        ellipse(at(0.0, 96.0), 74.0 * s, 6.0 * s, 48),
        Color32::from_black_alpha(if pl.dark { 80 } else { 26 }),
        Stroke::NONE,
    ));

    // Headband: shell, fabric top, highlight.
    let band_c = at(0.0, 6.0);
    p.add(Shape::line(
        arc_points(band_c, 79.0 * s, PI * 1.04, PI * 1.96, 72),
        Stroke::new(12.0 * s, pl.product),
    ));
    p.add(Shape::line(
        arc_points(band_c, 79.0 * s, PI * 1.12, PI * 1.88, 72),
        Stroke::new(5.0 * s, pl.product_hi),
    ));
    p.add(Shape::line(
        arc_points(band_c, 84.5 * s, PI * 1.18, PI * 1.62, 48),
        Stroke::new(1.4 * s, shine),
    ));

    for side in [-1.0f32, 1.0] {
        let x = side * 77.0;
        // Metal slider and the yoke holding the cup.
        p.line_segment([at(x, 0.0), at(x, 26.0)], Stroke::new(4.5 * s, metal));
        p.add(Shape::line(
            vec![at(x, 24.0), at(x + side * 3.0, 34.0), at(x + side * 3.0, 46.0)],
            Stroke::new(4.0 * s, metal),
        ));
        // Ear cup: shell, outer face, rim light, cushion peeking inwards.
        let cup = at(x + side * 3.0, 64.0);
        p.add(Shape::convex_polygon(
            ellipse(cup + vec2(-side * 10.0 * s, 0.0), 14.0 * s, 40.0 * s, 48),
            Color32::from_black_alpha(if pl.dark { 140 } else { 200 }),
            Stroke::NONE,
        ));
        p.add(Shape::convex_polygon(
            ellipse(cup, 30.0 * s, 42.0 * s, 64),
            pl.product,
            Stroke::NONE,
        ));
        p.add(Shape::convex_polygon(
            ellipse(cup + vec2(side * 1.5 * s, 0.0), 24.0 * s, 35.0 * s, 64),
            widgets_lerp(pl.product, pl.product_hi, 0.45),
            Stroke::NONE,
        ));
        // Rim light on the upper edge of the cup.
        p.add(Shape::line(
            arc_points(cup, 28.0 * s, PI * 1.22, PI * 1.78, 24),
            Stroke::new(1.2 * s, shine),
        ));
    }
}

fn widgets_lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Noise cancelling: a wave stopped by a shield-like arc.
pub fn icon_anc(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let st = Stroke::new(1.9 * s, color);
    p.add(Shape::line(
        arc_points(c, 9.0 * s, -PI * 0.75, PI * 0.75, 32),
        st,
    ));
    p.add(Shape::line(
        arc_points(c, 4.5 * s, -PI * 0.75, PI * 0.75, 24),
        st,
    ));
    p.line_segment(
        [c + vec2(-9.0 * s, -9.0 * s), c + vec2(9.0 * s, 9.0 * s)],
        st,
    );
}

/// Normal: a plain note-like dot with a ring.
pub fn icon_normal(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    p.circle_stroke(c, 8.5 * s, Stroke::new(1.9 * s, color));
    p.circle_filled(c, 3.0 * s, color);
}

/// Transparency: sound coming in from both sides.
pub fn icon_transparency(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let st = Stroke::new(1.9 * s, color);
    p.circle_filled(c, 2.6 * s, color);
    for (r, a) in [(6.0, 0.32), (10.5, 0.30)] {
        p.add(Shape::line(arc_points(c, r * s, -PI * a, PI * a, 16), st));
        p.add(Shape::line(
            arc_points(c, r * s, PI - PI * a, PI + PI * a, 16),
            st,
        ));
    }
}

/// Horizontal battery with `fraction` filled.
pub fn battery(p: &Painter, r: Rect, fraction: f32, color: Color32, charging: bool) {
    let pl = pal();
    let body = Rect::from_min_max(r.min, pos2(r.right() - 3.0, r.bottom()));
    p.rect_stroke(
        body,
        CornerRadius::same(4),
        Stroke::new(1.6, pl.text_dim),
        egui::StrokeKind::Inside,
    );
    p.rect_filled(
        Rect::from_center_size(
            pos2(r.right() - 1.0, r.center().y),
            vec2(2.5, r.height() * 0.4),
        ),
        CornerRadius::same(1),
        pl.text_dim,
    );
    let inner = body.shrink(3.0);
    let w = inner.width() * fraction.clamp(0.0, 1.0);
    if w > 0.5 {
        p.rect_filled(
            Rect::from_min_size(inner.min, vec2(w, inner.height())),
            CornerRadius::same(2),
            color,
        );
    }
    if charging {
        bolt(
            p,
            body.center(),
            body.height() * 0.95,
            if fraction > 0.45 { pl.surface } else { pl.text },
        );
    }
}

pub fn bolt(p: &Painter, c: Pos2, h: f32, color: Color32) {
    let s = h / 12.0;
    p.add(Shape::convex_polygon(
        vec![
            c + vec2(1.0 * s, -6.0 * s),
            c + vec2(-3.5 * s, 1.0 * s),
            c + vec2(0.0, 1.0 * s),
            c + vec2(-s, 6.0 * s),
            c + vec2(3.5 * s, -s),
            c + vec2(0.0, -s),
        ],
        color,
        Stroke::NONE,
    ));
}

pub fn chevron_down(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 2.0;
    p.add(Shape::line(
        vec![
            c + vec2(-s, -s * 0.45),
            c + vec2(0.0, s * 0.45),
            c + vec2(s, -s * 0.45),
        ],
        Stroke::new(1.8, color),
    ));
}

pub fn chevron_right(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 2.0;
    p.add(Shape::line(
        vec![
            c + vec2(-s * 0.45, -s),
            c + vec2(s * 0.45, 0.0),
            c + vec2(-s * 0.45, s),
        ],
        Stroke::new(1.8, color),
    ));
}

pub fn warning(p: &Painter, c: Pos2, size: f32, color: Color32) {
    p.circle_filled(c, size / 2.0, color);
    let s = size / 20.0;
    p.line_segment(
        [c + vec2(0.0, -5.0 * s), c + vec2(0.0, 1.5 * s)],
        Stroke::new(2.2 * s, Color32::WHITE),
    );
    p.circle_filled(c + vec2(0.0, 5.0 * s), 1.3 * s, Color32::WHITE);
}

/// Small three-slider glyph for the equalizer.
pub fn icon_eq(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    for (i, knob) in [(-1.0f32, -3.0f32), (0.0, 4.0), (1.0, -1.0)] {
        let x = c.x + i * 7.0 * s;
        p.line_segment(
            [pos2(x, c.y - 9.0 * s), pos2(x, c.y + 9.0 * s)],
            Stroke::new(1.6 * s, color.gamma_multiply(0.5)),
        );
        p.circle_filled(pos2(x, c.y + knob * s), 3.0 * s, color);
    }
}

/// Adaptive: a large and a small four-point sparkle.
pub fn icon_adaptive(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let star = |o: Pos2, r: f32| {
        let k = r * 0.28;
        vec![
            o + vec2(0.0, -r),
            o + vec2(k, -k),
            o + vec2(r, 0.0),
            o + vec2(k, k),
            o + vec2(0.0, r),
            o + vec2(-k, k),
            o + vec2(-r, 0.0),
            o + vec2(-k, -k),
        ]
    };
    p.add(Shape::convex_polygon(star(c + vec2(-2.5 * s, 1.5 * s), 8.5 * s), color, Stroke::NONE));
    p.add(Shape::convex_polygon(star(c + vec2(6.5 * s, -6.0 * s), 4.0 * s), color, Stroke::NONE));
}

/// Off: a ring with a stroke through it.
pub fn icon_off(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let st = Stroke::new(1.9 * s, color);
    p.circle_stroke(c, 8.5 * s, st);
    p.line_segment([c + vec2(-6.0 * s, 6.0 * s), c + vec2(6.0 * s, -6.0 * s)], st);
}

/// Wind: three flowing lines.
pub fn icon_wind(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let st = Stroke::new(1.9 * s, color);
    for (dy, len) in [(-5.0, 14.0), (0.5, 18.0), (6.0, 11.0)] {
        let y = c.y + dy * s;
        let x0 = c.x - 9.0 * s;
        let pts: Vec<Pos2> = (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                pos2(x0 + t * len * s, y + (t * PI * 2.0).sin() * 1.2 * s)
            })
            .collect();
        p.add(Shape::line(pts, st));
    }
}

/// Round "i" badge.
pub fn info(p: &Painter, c: Pos2, size: f32, color: Color32) {
    p.circle_filled(c, size / 2.0, color);
    let s = size / 20.0;
    p.circle_filled(c + vec2(0.0, -5.0 * s), 1.3 * s, Color32::WHITE);
    p.line_segment(
        [c + vec2(0.0, -1.5 * s), c + vec2(0.0, 5.0 * s)],
        Stroke::new(2.2 * s, Color32::WHITE),
    );
}

/// The app icon (same artwork as the bundle's AppIcon), as textures.
pub struct IconTextures {
    pub small: egui::TextureHandle,
    pub large: egui::TextureHandle,
}

const ICON_PNG: &[u8] = include_bytes!("../../../../packaging/icon_1024.png");

pub fn load_icon(ctx: &egui::Context) -> IconTextures {
    let img = image::load_from_memory(ICON_PNG)
        .expect("app icon")
        .into_rgba8();
    let make = |size: u32, name: &str| {
        let r = image::imageops::resize(&img, size, size, image::imageops::FilterType::Lanczos3);
        let ci =
            egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], r.as_raw());
        ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
    };
    IconTextures {
        small: make(128, "app-icon-small"),
        large: make(512, "app-icon-large"),
    }
}

/// Draws the icon so that its visible body (824 of 1024 px) fills `r`.
pub fn draw_icon(p: &Painter, tex: &egui::TextureHandle, r: Rect) {
    let full = r.expand(r.width() * (1024.0 / 824.0 - 1.0) / 2.0);
    p.image(
        tex.id(),
        full,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// Menu bar glyph: black headphones on transparent, 36×36 px (shown at 18 pt).
pub fn menu_bar_png() -> Vec<u8> {
    const N: u32 = 36;
    let rr = |px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32| {
        let qx = (px - cx).abs() - (hw - r);
        let qy = (py - cy).abs() - (hh - r);
        (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
    };
    let inside = |px: f32, py: f32| {
        let (cx, cy) = (18.0, 19.0);
        let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
        let band = (d - 12.5).abs() <= 2.0 && py <= cy + 2.0;
        let cups = [-1.0f32, 1.0]
            .iter()
            .any(|s| rr(px, py, cx + s * 11.5, 25.0, 3.6, 6.5, 3.0) <= 0.0);
        band || cups
    };
    let mut img = image::RgbaImage::new(N, N);
    for y in 0..N {
        for x in 0..N {
            let mut hits = 0;
            for s in 0..16 {
                let px = x as f32 + ((s % 4) as f32 + 0.5) / 4.0;
                let py = y as f32 + ((s / 4) as f32 + 0.5) / 4.0;
                if inside(px, py) {
                    hits += 1;
                }
            }
            img.put_pixel(x, y, image::Rgba([0, 0, 0, (hits * 255 / 16) as u8]));
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    let _ = img.write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}

// ---------------------------------------------------------------------------------------
// Line icons in the spirit of Sennheiser's app (thin strokes, 20 pt grid)
// ---------------------------------------------------------------------------------------

fn st(size: f32, color: Color32) -> Stroke {
    Stroke::new((size / 20.0 * 1.6).max(1.2), color)
}

/// Noise control: sound waves reaching a wall.
pub fn icon_noise(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.line_segment([c + vec2(3.0 * s, -8.0 * s), c + vec2(3.0 * s, 8.0 * s)], k);
    for (i, h) in [3.0f32, 6.0, 4.0].iter().enumerate() {
        let x = c.x - 7.0 * s + i as f32 * 3.2 * s;
        p.line_segment([pos2(x, c.y - h * s), pos2(x, c.y + h * s)], k);
    }
    p.line_segment([c + vec2(6.5 * s, 0.0), c + vec2(9.0 * s, 0.0)], k);
}

/// My sound: a note.
pub fn icon_music(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.circle_stroke(c + vec2(-3.5 * s, 5.0 * s), 3.0 * s, k);
    p.line_segment([c + vec2(-0.5 * s, 5.0 * s), c + vec2(-0.5 * s, -8.0 * s)], k);
    p.line_segment([c + vec2(-0.5 * s, -8.0 * s), c + vec2(6.5 * s, -5.5 * s)], k);
    p.line_segment([c + vec2(6.5 * s, -5.5 * s), c + vec2(6.5 * s, -2.5 * s)], k);
}

/// Bass Boost: a speaker cone.
pub fn icon_bass(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.rect_stroke(
        Rect::from_center_size(c, vec2(14.0 * s, 17.0 * s)),
        CornerRadius::same((3.0 * s) as u8),
        k,
        egui::StrokeKind::Middle,
    );
    p.circle_stroke(c + vec2(0.0, 2.5 * s), 4.0 * s, k);
    p.circle_filled(c + vec2(0.0, -5.0 * s), 1.2 * s, color);
}

/// On-head sensor: headphones with a dot.
pub fn icon_sensor(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.add(Shape::line(arc_points(c + vec2(0.0, 2.0 * s), 7.5 * s, PI, TAU, 20), k));
    for side in [-1.0f32, 1.0] {
        p.rect_stroke(
            Rect::from_center_size(c + vec2(side * 7.5 * s, 4.5 * s), vec2(3.6 * s, 7.0 * s)),
            CornerRadius::same((1.5 * s) as u8),
            k,
            egui::StrokeKind::Middle,
        );
    }
    p.circle_filled(c + vec2(0.0, 3.0 * s), 1.6 * s, color);
}

/// Smart Pause: pause bars in a circle.
pub fn icon_pause(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.circle_stroke(c, 8.5 * s, k);
    p.line_segment([c + vec2(-2.5 * s, -3.5 * s), c + vec2(-2.5 * s, 3.5 * s)], k);
    p.line_segment([c + vec2(2.5 * s, -3.5 * s), c + vec2(2.5 * s, 3.5 * s)], k);
}

/// Touch controls: a tap with ripples.
pub fn icon_touch(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.circle_filled(c + vec2(0.0, 1.0 * s), 2.2 * s, color);
    p.add(Shape::line(arc_points(c + vec2(0.0, 1.0 * s), 5.5 * s, PI * 1.15, PI * 1.85, 12), k));
    p.add(Shape::line(arc_points(c + vec2(0.0, 1.0 * s), 9.0 * s, PI * 1.2, PI * 1.8, 14), k));
    p.line_segment([c + vec2(0.0, 3.2 * s), c + vec2(0.0, 8.5 * s)], k);
}

/// Auto power off: the power symbol.
pub fn icon_power(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.add(Shape::line(arc_points(c + vec2(0.0, 1.0 * s), 7.5 * s, -PI * 0.3, PI * 1.3, 28), k));
    p.line_segment([c + vec2(0.0, -8.5 * s), c + vec2(0.0, 0.5 * s)], k);
}

/// Calls: a phone.
pub fn icon_phone(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.rect_stroke(
        Rect::from_center_size(c, vec2(10.0 * s, 17.0 * s)),
        CornerRadius::same((2.5 * s) as u8),
        k,
        egui::StrokeKind::Middle,
    );
    p.line_segment([c + vec2(-1.5 * s, 6.0 * s), c + vec2(1.5 * s, 6.0 * s)], k);
}

/// Comfort Call: a phone with sound waves.
pub fn icon_comfort(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    icon_phone(p, c + vec2(-3.0 * s, 0.0), size * 0.9, color);
    let k = st(size, color);
    for r in [3.5f32, 6.5] {
        p.add(Shape::line(arc_points(c + vec2(2.5 * s, 0.0), r * s, -PI * 0.3, PI * 0.3, 10), k));
    }
}

/// Sidetone: a microphone.
pub fn icon_mic(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.rect_stroke(
        Rect::from_center_size(c + vec2(0.0, -3.0 * s), vec2(6.0 * s, 10.0 * s)),
        CornerRadius::same((3.0 * s) as u8),
        k,
        egui::StrokeKind::Middle,
    );
    p.add(Shape::line(arc_points(c + vec2(0.0, -s), 6.0 * s, 0.0, PI, 16), k));
    p.line_segment([c + vec2(0.0, 5.0 * s), c + vec2(0.0, 8.5 * s)], k);
}

/// Auto-answer: a phone with a check.
pub fn icon_answer(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    icon_phone(p, c + vec2(-3.0 * s, 0.0), size * 0.9, color);
    let k = st(size, color);
    p.add(Shape::line(
        vec![c + vec2(3.5 * s, -s), c + vec2(5.5 * s, 1.5 * s), c + vec2(9.5 * s, -3.5 * s)],
        k,
    ));
}

/// Firmware / refresh: two arrows in a circle.
pub fn icon_refresh(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.add(Shape::line(arc_points(c, 7.5 * s, -PI * 0.9, PI * 0.15, 20), k));
    p.add(Shape::line(arc_points(c, 7.5 * s, PI * 0.1, PI * 1.15, 20), k));
    let tip = c + vec2((PI * 0.15).cos(), (PI * 0.15).sin()) * 7.5 * s;
    p.line_segment([tip, tip + vec2(-3.0 * s, -0.5 * s)], k);
    p.line_segment([tip, tip + vec2(0.5 * s, -3.0 * s)], k);
}

/// Language: a globe.
pub fn icon_globe(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.circle_stroke(c, 8.0 * s, k);
    p.add(Shape::closed_line(ellipse(c, 3.6 * s, 8.0 * s, 32), k));
    p.line_segment([c + vec2(-8.0 * s, 0.0), c + vec2(8.0 * s, 0.0)], k);
}

/// Appearance: a half-filled disc.
pub fn icon_appearance(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.circle_stroke(c, 8.0 * s, k);
    let mut half = arc_points(c, 8.0 * s, -PI / 2.0, PI / 2.0, 20);
    half.push(c + vec2(0.0, -8.0 * s));
    p.add(Shape::convex_polygon(half, color, Stroke::NONE));
}

/// Headphones (device details).
pub fn icon_headphones(p: &Painter, c: Pos2, size: f32, color: Color32) {
    icon_sensor_plain(p, c, size, color);
}

fn icon_sensor_plain(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.add(Shape::line(arc_points(c + vec2(0.0, 2.0 * s), 7.5 * s, PI, TAU, 20), k));
    for side in [-1.0f32, 1.0] {
        p.rect_stroke(
            Rect::from_center_size(c + vec2(side * 7.5 * s, 4.5 * s), vec2(3.6 * s, 7.0 * s)),
            CornerRadius::same((1.5 * s) as u8),
            k,
            egui::StrokeKind::Middle,
        );
    }
}

/// Bluetooth rune.
pub fn icon_bluetooth(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    let pts = vec![
        c + vec2(-4.5 * s, -4.0 * s),
        c + vec2(4.5 * s, 4.0 * s),
        c + vec2(0.0, 8.5 * s),
        c + vec2(0.0, -8.5 * s),
        c + vec2(4.5 * s, -4.0 * s),
        c + vec2(-4.5 * s, 4.0 * s),
    ];
    p.add(Shape::line(pts, k));
}

/// "Info" in a circle, as a line icon.
pub fn icon_info(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 20.0;
    let k = st(size, color);
    p.circle_stroke(c, 8.0 * s, k);
    p.line_segment([c + vec2(0.0, -s), c + vec2(0.0, 4.5 * s)], k);
    p.circle_filled(c + vec2(0.0, -4.0 * s), 1.1 * s, color);
}

/// Chevron pointing left (back).
pub fn chevron_left(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let s = size / 2.0;
    p.add(Shape::line(
        vec![c + vec2(s * 0.5, -s), c + vec2(-s * 0.5, 0.0), c + vec2(s * 0.5, s)],
        Stroke::new(1.8, color),
    ));
}

/// Noise control picture from Sennheiser's app: a ribbon of thin waves (the sound around
/// you) on the left, the headphones as a vertical line, and on the right what reaches
/// your ears. `heard` goes from 0 (silence) to 1 (the full ambient sound).
pub fn noise_waves(p: &Painter, r: Rect, heard: f32, color: Color32, phase: f32) {
    let pl = pal();
    let n = 34;
    let cx = r.center().x;
    let amp = r.height() * 0.44;
    let smooth = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // Envelope: rises from the left edge, constant to the centre, then eases to `heard`
    // and fades to a thin line at the right edge.
    let heard = heard.clamp(0.0, 1.0);
    let env = |x: f32| -> f32 {
        let u = (x - r.left()) / r.width();
        let rise = smooth(0.0, 0.32, u);
        let cut = smooth(0.46, 0.56, u);
        let level = 1.0 - cut * (1.0 - heard);
        let fade = 1.0 - smooth(0.72, 1.0, u) * 0.88;
        rise * level * if u > 0.5 { fade } else { 1.0 }
    };
    let steps = (r.width() / 3.0) as usize;
    let freq = std::f32::consts::TAU * 4.2 / r.width();
    for k in 0..n {
        let spread = (PI * k as f32 / (n - 1) as f32).cos();
        let alpha = 0.18 + 0.55 * (1.0 - spread.abs());
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let x = r.left() + r.width() * i as f32 / steps as f32;
                let wobble = (x * freq * 0.37 + k as f32 * 0.21 + phase * 0.6).sin() * 0.18;
                let y = r.center().y
                    + env(x) * amp * spread * ((x - r.left()) * freq + phase + wobble).sin();
                pos2(x, y)
            })
            .collect();
        p.add(Shape::line(pts, Stroke::new(1.0, color.gamma_multiply(alpha))));
    }
    // The headphones.
    p.line_segment(
        [pos2(cx, r.top() + 6.0), pos2(cx, r.bottom() - 6.0)],
        Stroke::new(1.0, pl.text_faint.gamma_multiply(0.6)),
    );
}
