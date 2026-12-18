//! Pages: controls, sound, settings and the connection screen.

use egui::{
    Align2, CornerRadius, Id, Painter, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};
use momentum_protocol::{AntiWind, AudioMode, Charge, NoiseMode, codec_name, presets};

use super::app::{Modal, MomentumApp, ThemePref, open_bluetooth_settings, pill};
use super::art;
use super::i18n::{Lang, T, preset_name, t};
use super::theme::{self, pal};
use super::widgets::{self, ButtonKind, card, fit_text, paragraph, paragraph_height};
use crate::session::{Action, Phase, Snapshot, Target};

/// A switch row: title, description, value, enabled, action that sets it.
type ToggleRow = (T, T, Option<bool>, bool, fn(bool) -> Action);

const GAP: f32 = 20.0;
const PAD: f32 = 28.0;
/// Listening time of a full battery, for the time-left estimate.
const FULL_BATTERY_HOURS: f32 = 60.0;

fn mode_label(m: NoiseMode) -> &'static str {
    match m {
        NoiseMode::Adaptive => t(T::ModeAdaptive),
        NoiseMode::Custom => t(T::ModeCustom),
        NoiseMode::Off => t(T::ModeOff),
    }
}

fn mode_desc(m: NoiseMode) -> &'static str {
    match m {
        NoiseMode::Adaptive => t(T::DescAdaptive),
        NoiseMode::Custom => t(T::DescCustom),
        NoiseMode::Off => t(T::DescOff),
    }
}

fn mode_icon(p: &Painter, m: NoiseMode, c: egui::Pos2, size: f32, color: egui::Color32) {
    match m {
        NoiseMode::Adaptive => art::icon_adaptive(p, c, size, color),
        NoiseMode::Custom => art::icon_anc(p, c, size, color),
        NoiseMode::Off => art::icon_off(p, c, size, color),
    }
}

fn audio_label(m: AudioMode) -> &'static str {
    match m {
        AudioMode::Neutral => t(T::AudioNeutral),
        AudioMode::Equalizer => t(T::AudioEqualizer),
        AudioMode::Podcast => t(T::AudioPodcast),
    }
}

fn audio_desc(m: AudioMode) -> &'static str {
    match m {
        AudioMode::Neutral => t(T::DescNeutral),
        AudioMode::Equalizer => t(T::DescEqualizer),
        AudioMode::Podcast => t(T::DescPodcast),
    }
}

fn battery_color(pct: u8, charging: bool) -> egui::Color32 {
    let pl = pal();
    if charging {
        pl.good
    } else if pct <= 20 {
        pl.warn
    } else {
        pl.text
    }
}

/// Name of the curve on the headphones.
fn eq_name(gains: &[i8; 5]) -> &'static str {
    presets::matching(gains)
        .map(|p| preset_name(p.key))
        .unwrap_or(t(T::Custom))
}

/// Gains → points of a smooth curve across `r` (±6 dB full scale).
fn curve_points(r: Rect, gains: &[i8; 5]) -> Vec<egui::Pos2> {
    let n = gains.len();
    let xs: Vec<f32> = (0..n)
        .map(|i| r.left() + r.width() * (i as f32 + 0.5) / n as f32)
        .collect();
    let y = |g: i8| r.center().y - (g as f32 / 60.0).clamp(-1.0, 1.0) * r.height() / 2.0;
    let pts: Vec<egui::Pos2> = xs.iter().zip(gains).map(|(x, g)| pos2(*x, y(*g))).collect();
    // Catmull-Rom through the band points, flat beyond the ends.
    let mut out = vec![pos2(r.left(), pts[0].y)];
    for i in 0..pts.len() - 1 {
        let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
        let (p1, p2) = (pts[i], pts[i + 1]);
        let p3 = if i + 2 < pts.len() { pts[i + 2] } else { pts[i + 1] };
        for k in 0..16 {
            let s = k as f32 / 16.0;
            let s2 = s * s;
            let s3 = s2 * s;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * ((2.0 * b)
                    + (-a + c) * s
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * s2
                    + (-a + 3.0 * b - 3.0 * c + d) * s3)
            };
            out.push(pos2(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y)));
        }
    }
    out.push(*pts.last().expect("points"));
    out.push(pos2(r.right(), pts[n - 1].y));
    out
}

fn draw_curve(p: &Painter, r: Rect, gains: &[i8; 5], fill: bool, dim: bool) {
    let pl = pal();
    let color = if dim { pl.text_faint } else { pl.accent };
    let pts = curve_points(r, gains);
    if fill {
        let base = r.center().y;
        for w in pts.windows(2) {
            let quad = vec![w[0], w[1], pos2(w[1].x, base), pos2(w[0].x, base)];
            p.add(Shape::convex_polygon(quad, color.gamma_multiply(0.10), Stroke::NONE));
        }
    }
    p.add(Shape::line(pts, Stroke::new(2.4, color)));
}

/// An on/off switch; returns true when clicked.
fn switch(ui: &Ui, p: &Painter, r: Rect, on: bool, enabled: bool, id: &str) -> bool {
    let pl = pal();
    let resp = widgets::hit(ui, r.expand(6.0), ("switch", id), enabled);
    let track = if on { pl.accent } else { pl.stroke };
    let track = if enabled { track } else { track.gamma_multiply(0.5) };
    p.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), track);
    let k = r.height() - 6.0;
    let kx = if on { r.right() - 3.0 - k / 2.0 } else { r.left() + 3.0 + k / 2.0 };
    p.circle_filled(pos2(kx, r.center().y), k / 2.0, egui::Color32::WHITE);
    resp.clicked() && enabled
}

impl MomentumApp {
    // ---------------------------------------------------------------------------------
    // shared pieces
    // ---------------------------------------------------------------------------------

    /// Card shown while the headphones are not ready. Returns its bottom.
    #[allow(clippy::too_many_arguments)]
    fn status_card(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x0: f32,
        cw: f32,
        y: f32,
        snap: &Snapshot,
        now: f64,
    ) -> f32 {
        let pl = pal();
        let (title, hint) = match &snap.phase {
            Phase::Ready | Phase::Idle => return y,
            Phase::Waiting => (t(T::PhaseWaiting), Some(t(T::HintWaiting))),
            Phase::Connecting => (t(T::PhaseConnecting), None),
            Phase::Loading => (t(T::PhaseLoading), None),
            Phase::Busy => (t(T::PhaseBusy), Some(t(T::HintBusy))),
            Phase::Failed(_) => (t(T::PhaseFailed), Some(t(T::HintWaiting))),
        };
        let text_w = cw - 2.0 * PAD - 44.0;
        let hint_h = hint
            .map(|h| paragraph_height(p, text_w, h, theme::regular(13.5)))
            .unwrap_or(0.0);
        let h = 64.0 + hint_h + if hint.is_some() { 64.0 } else { 0.0 };
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, h));
        card(p, r);
        let c = pos2(r.left() + PAD + 12.0, r.top() + 34.0);
        if matches!(snap.phase, Phase::Busy | Phase::Failed(_)) {
            art::warning(p, c, 22.0, pl.warn);
        } else {
            let a0 = (now * 4.0) as f32;
            let pts: Vec<_> = (0..=24)
                .map(|i| {
                    let a = a0 + i as f32 / 24.0 * 4.4;
                    c + vec2(a.cos(), a.sin()) * 9.0
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(2.4, pl.accent)));
        }
        fit_text(
            p,
            pos2(r.left() + PAD + 36.0, r.top() + 34.0),
            Align2::LEFT_CENTER,
            title,
            theme::semibold(16.0),
            text_w,
            pl.text,
        );
        if let Some(hint) = hint {
            paragraph(
                p,
                pos2(r.left() + PAD + 36.0, r.top() + 58.0),
                text_w,
                hint,
                theme::regular(13.5),
                pl.text_dim,
            );
            let by = r.bottom() - 56.0;
            let retry = t(T::Retry);
            let bw = widgets::button_width(p, retry, 14.0);
            if widgets::button(
                ui,
                p,
                Rect::from_min_size(pos2(r.left() + PAD + 36.0, by), vec2(bw, 38.0)),
                retry,
                ButtonKind::Primary,
                true,
            ) {
                self.act(Action::Refresh);
            }
            let other = t(T::MyDevices);
            let ow = widgets::button_width(p, other, 14.0);
            if widgets::button(
                ui,
                p,
                Rect::from_min_size(pos2(r.left() + PAD + 48.0 + bw, by), vec2(ow, 38.0)),
                other,
                ButtonKind::Secondary,
                true,
            ) {
                self.modal = Modal::Devices;
            }
        }
        r.bottom() + GAP
    }

    /// A settings row: title, description, switch. Returns the row height.
    #[allow(clippy::too_many_arguments)]
    fn toggle_row(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x: f32,
        y: f32,
        w: f32,
        title: &str,
        desc: &str,
        value: Option<bool>,
        enabled: bool,
        make: fn(bool) -> Action,
    ) -> f32 {
        let pl = pal();
        let text_w = w - 70.0;
        fit_text(
            p,
            pos2(x, y + 14.0),
            Align2::LEFT_TOP,
            title,
            theme::medium(14.5),
            text_w,
            pl.text,
        );
        let dh = paragraph(
            p,
            pos2(x, y + 38.0),
            text_w,
            desc,
            theme::regular(13.0),
            pl.text_dim,
        );
        let h = 38.0 + dh + 14.0;
        let sr = Rect::from_min_size(pos2(x + w - 46.0, y + h / 2.0 - 13.0), vec2(46.0, 26.0));
        let on = value.unwrap_or(false);
        if switch(ui, p, sr, on, enabled && value.is_some(), title) {
            self.act(make(!on));
        }
        h
    }

    // ---------------------------------------------------------------------------------
    // controls
    // ---------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(super) fn page_controls(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x0: f32,
        cw: f32,
        top: f32,
        snap: &Snapshot,
        now: f64,
    ) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let mut y = self.status_card(ui, p, x0, cw, top, snap, now);

        // Hero: illustration, name, battery.
        let hero = Rect::from_min_size(pos2(x0, y), vec2(cw, 236.0));
        card(p, hero);
        let art_r = Rect::from_min_size(hero.left_top() + vec2(24.0, 18.0), vec2(200.0, 200.0));
        p.circle_filled(art_r.center(), 92.0, pl.accent_soft);
        art::headphones(p, art_r.shrink(14.0), pl.accent);
        let tx = art_r.right() + 24.0;
        let tw = hero.right() - PAD - tx;
        let name = snap
            .target
            .as_ref()
            .map(|t| t.name.as_str())
            .unwrap_or("MOMENTUM 4");
        fit_text(
            p,
            pos2(tx, hero.top() + 52.0),
            Align2::LEFT_CENTER,
            name,
            theme::semibold(26.0),
            tw,
            pl.text,
        );
        let mut sub = st.model.clone().unwrap_or_default();
        if let Some(fw) = &st.firmware {
            if !sub.is_empty() {
                sub.push_str(" · ");
            }
            sub.push_str(&format!("{} {fw}", t(T::Firmware)));
        }
        fit_text(
            p,
            pos2(tx, hero.top() + 84.0),
            Align2::LEFT_CENTER,
            &sub,
            theme::regular(13.5),
            tw,
            pl.text_dim,
        );
        let by = hero.top() + 136.0;
        fit_text(
            p,
            pos2(tx, by - 22.0),
            Align2::LEFT_CENTER,
            &t(T::Battery).to_uppercase(),
            theme::medium(11.5),
            tw,
            pl.text_faint,
        );
        match st.battery.filter(|_| ready) {
            Some(pct) => {
                let charging = st.charge == Some(Charge::Charging);
                let color = battery_color(pct, charging);
                art::battery(
                    p,
                    Rect::from_min_size(pos2(tx, by - 9.0), vec2(40.0, 19.0)),
                    pct as f32 / 100.0,
                    color,
                    charging,
                );
                let r = fit_text(
                    p,
                    pos2(tx + 52.0, by),
                    Align2::LEFT_CENTER,
                    &format!("{pct} %"),
                    theme::semibold(22.0),
                    90.0,
                    pl.text,
                );
                let label = match st.charge {
                    Some(Charge::Charging) => Some((t(T::Charging).to_string(), pl.good)),
                    Some(Charge::Full) => Some((t(T::Charged).to_string(), pl.good)),
                    _ => {
                        let h = (pct as f32 / 100.0 * FULL_BATTERY_HOURS).round() as u32;
                        (h > 0).then(|| (t(T::Hours).replace("{h}", &h.to_string()), pl.text_dim))
                    }
                };
                if let Some((label, color)) = label {
                    pill(
                        p,
                        pos2(r.right() + 12.0, by - 12.0),
                        &label,
                        color,
                        color.gamma_multiply(0.14),
                    );
                }
            }
            None => {
                fit_text(
                    p,
                    pos2(tx, by),
                    Align2::LEFT_CENTER,
                    "—",
                    theme::semibold(22.0),
                    60.0,
                    pl.text_faint,
                );
            }
        }
        let (label, color) = if ready {
            (t(T::Connected), pl.good)
        } else {
            (t(T::NotConnected), pl.text_faint)
        };
        let sy = hero.bottom() - 41.0;
        p.circle_filled(pos2(tx + 5.0, sy), 4.5, color);
        let codec = st.codec.and_then(codec_name).filter(|_| ready);
        let status = match codec {
            Some(c) => format!("{label} · {c}"),
            None => label.to_string(),
        };
        fit_text(
            p,
            pos2(tx + 16.0, sy),
            Align2::LEFT_CENTER,
            &status,
            theme::medium(13.0),
            tw - 16.0,
            pl.text_dim,
        );
        y = hero.bottom() + GAP;

        // Noise control.
        y = self.noise_card(ui, p, x0, cw, y, snap, now) + GAP;

        // Sound summary.
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, 200.0));
        card(p, r);
        let resp = widgets::hit(ui, r, "sound-card", true);
        widgets::section_title(p, r.left_top() + vec2(PAD, PAD), t(T::TabSound), cw - 2.0 * PAD - 30.0);
        art::chevron_right(p, pos2(r.right() - PAD - 4.0, r.top() + PAD + 11.0), 12.0, pl.text_dim);
        let mode = st.audio_mode.unwrap_or(AudioMode::Neutral);
        let gains = st.eq_gains();
        let mut line = audio_label(mode).to_string();
        if mode == AudioMode::Equalizer {
            line = format!("{line} · {}", eq_name(&gains));
        }
        if st.bass_boost == Some(true) {
            line = format!("{line} · {}", t(T::BassBoost));
        }
        fit_text(
            p,
            r.left_top() + vec2(PAD, PAD + 30.0),
            Align2::LEFT_TOP,
            &line,
            theme::medium(14.0),
            cw - 2.0 * PAD,
            pl.accent,
        );
        let graph = Rect::from_min_max(r.left_top() + vec2(PAD, PAD + 66.0), r.right_bottom() - vec2(PAD, PAD));
        p.hline(graph.left()..=graph.right(), graph.center().y, Stroke::new(1.0, pl.stroke));
        draw_curve(p, graph, &gains, true, mode != AudioMode::Equalizer);
        if resp.clicked() {
            self.tab = super::app::Tab::Sound;
        }
        r.bottom()
    }

    /// Mode tiles, balance slider, anti-wind and description. Returns the card's bottom.
    #[allow(clippy::too_many_arguments)]
    fn noise_card(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x0: f32,
        cw: f32,
        y: f32,
        snap: &Snapshot,
        now: f64,
    ) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let current = st.noise_mode();
        let desc = current.map(mode_desc).unwrap_or("");
        let inner = cw - 2.0 * PAD;
        let desc_h = paragraph_height(p, inner, desc, theme::regular(13.5));
        let slider_h = if current == Some(NoiseMode::Custom) { 86.0 } else { 0.0 };
        let wind_h = 62.0;
        let h = 66.0 + 128.0 + 16.0 + desc_h + 18.0 + slider_h + wind_h + PAD - 8.0;
        let nc = Rect::from_min_size(pos2(x0, y), vec2(cw, h));
        card(p, nc);
        widgets::section_title(p, nc.left_top() + vec2(PAD, PAD), t(T::NoiseControl), inner);
        let modes = [NoiseMode::Adaptive, NoiseMode::Custom, NoiseMode::Off];
        let n = modes.len() as f32;
        let tile_w = (inner - (n - 1.0) * 14.0) / n;
        for (i, m) in modes.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(nc.left() + PAD + i as f32 * (tile_w + 14.0), nc.top() + 66.0),
                vec2(tile_w, 128.0),
            );
            let selected = current == Some(*m);
            let resp = widgets::hit(ui, r, ("mode", i), ready);
            let (fill, stroke) = if selected {
                (pl.accent_soft, pl.accent)
            } else if resp.hovered() {
                (pl.surface_hi, pl.stroke)
            } else {
                (pl.surface, pl.stroke)
            };
            p.rect(
                r,
                CornerRadius::same(18),
                fill,
                Stroke::new(if selected { 1.6 } else { 1.0 }, stroke),
                StrokeKind::Inside,
            );
            let c = pos2(r.center().x, r.top() + 46.0);
            p.circle_filled(c, 25.0, if selected { pl.accent } else { pl.surface_hi });
            mode_icon(p, *m, c, 26.0, if selected { pl.on_accent } else { pl.text_dim });
            fit_text(
                p,
                pos2(r.center().x, r.top() + 98.0),
                Align2::CENTER_CENTER,
                mode_label(*m),
                theme::medium(14.0),
                r.width() - 16.0,
                if selected { pl.text } else { pl.text_dim },
            );
            if resp.clicked() && !selected {
                self.act(Action::SetNoiseMode(*m));
            }
        }
        let mut dy = nc.top() + 66.0 + 128.0 + 16.0;
        dy += paragraph(p, pos2(nc.left() + PAD, dy), inner, desc, theme::regular(13.5), pl.text_dim) + 18.0;

        // Balance between cancelling and transparency.
        if current == Some(NoiseMode::Custom) {
            let level = self.balance_draft.unwrap_or(st.transparency.unwrap_or(0));
            let track = Rect::from_min_size(pos2(nc.left() + PAD + 10.0, dy + 16.0), vec2(inner - 20.0, 6.0));
            let resp = ui.interact(
                track.expand2(vec2(10.0, 16.0)),
                Id::unique("balance"),
                if ready { Sense::click_and_drag() } else { Sense::hover() },
            );
            if ready && resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let mut value = level;
            if (resp.dragged() || resp.clicked())
                && let Some(pos) = resp.interact_pointer_pos()
            {
                value = (((pos.x - track.left()) / track.width()).clamp(0.0, 1.0) * 100.0).round() as u8;
                self.balance_draft = Some(value);
            }
            let x = track.left() + track.width() * value as f32 / 100.0;
            p.rect_filled(track, CornerRadius::same(3), pl.surface_hi);
            p.rect_filled(
                Rect::from_min_max(track.min, pos2(x, track.bottom())),
                CornerRadius::same(3),
                pl.accent,
            );
            p.circle_filled(pos2(x, track.center().y), 11.0, pl.surface);
            p.circle_stroke(pos2(x, track.center().y), 11.0, Stroke::new(2.4, pl.accent));
            let changed = self.balance_draft.is_some_and(|d| Some(d) != st.transparency);
            if changed && (resp.drag_stopped() || resp.clicked() || now - self.balance_sent_at > 0.2) {
                self.balance_sent_at = now;
                self.act(Action::SetTransparency(value));
            }
            if !resp.dragged() && !resp.clicked() && self.balance_draft == st.transparency {
                self.balance_draft = None;
            }
            if resp.drag_stopped() {
                self.balance_draft = None;
            }
            fit_text(
                p,
                pos2(track.left() - 10.0, dy + 46.0),
                Align2::LEFT_TOP,
                t(T::SliderAnc),
                theme::medium(12.5),
                inner / 2.0,
                pl.text_dim,
            );
            fit_text(
                p,
                pos2(track.right() + 10.0, dy + 46.0),
                Align2::RIGHT_TOP,
                t(T::SliderTransparency),
                theme::medium(12.5),
                inner / 2.0,
                pl.text_dim,
            );
            dy += slider_h;
        }

        // Anti-wind.
        widgets::divider(p, nc.left() + PAD, nc.right() - PAD, dy - 6.0);
        let row = Rect::from_min_size(pos2(nc.left() + PAD, dy + 4.0), vec2(inner, 44.0));
        art::icon_wind(p, pos2(row.left() + 11.0, row.center().y), 22.0, pl.text_dim);
        fit_text(
            p,
            pos2(row.left() + 32.0, row.center().y),
            Align2::LEFT_CENTER,
            t(T::AntiWind),
            theme::medium(14.0),
            inner * 0.4 - 32.0,
            pl.text,
        );
        let seg_w = 300.0f32.min(inner * 0.6);
        let seg = Rect::from_min_size(pos2(row.right() - seg_w, row.center().y - 19.0), vec2(seg_w, 38.0));
        let selected = st
            .anti_wind
            .and_then(|w| AntiWind::ALL.iter().position(|x| *x == w))
            .unwrap_or(usize::MAX);
        if let Some(i) = widgets::segmented(
            ui,
            p,
            seg,
            &[t(T::WindOff), t(T::WindMax), t(T::WindAuto)],
            selected,
            "wind",
        ) && ready
            && i != selected
        {
            self.act(Action::SetAntiWind(AntiWind::ALL[i]));
        }
        nc.bottom()
    }

    // ---------------------------------------------------------------------------------
    // sound
    // ---------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(super) fn page_sound(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x0: f32,
        cw: f32,
        top: f32,
        snap: &Snapshot,
        now: f64,
    ) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let inner = cw - 2.0 * PAD;
        let mut y = self.status_card(ui, p, x0, cw, top, snap, now);

        // Sound mode.
        let mode = st.audio_mode.unwrap_or(AudioMode::Neutral);
        let desc_h = paragraph_height(p, inner, audio_desc(mode), theme::regular(13.5));
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 40.0 + 44.0 + 16.0 + desc_h + PAD));
        card(p, r);
        widgets::section_title(p, r.left_top() + vec2(PAD, PAD), t(T::SoundMode), inner);
        let seg = Rect::from_min_size(pos2(r.left() + PAD, r.top() + PAD + 40.0), vec2(inner, 42.0));
        let selected = AudioMode::ALL.iter().position(|m| *m == mode).unwrap_or(0);
        let labels: Vec<&str> = AudioMode::ALL.iter().map(|m| audio_label(*m)).collect();
        if let Some(i) = widgets::segmented(ui, p, seg, &labels, selected, "audio-mode")
            && ready
            && i != selected
        {
            self.act(Action::SetAudioMode(AudioMode::ALL[i]));
        }
        paragraph(
            p,
            pos2(r.left() + PAD, seg.bottom() + 16.0),
            inner,
            audio_desc(mode),
            theme::regular(13.5),
            pl.text_dim,
        );
        y = r.bottom() + GAP;

        // Curve editor.
        let current = st.eq_gains();
        let editor = Rect::from_min_size(pos2(x0, y), vec2(cw, 400.0));
        card(p, editor);
        widgets::section_title(p, editor.left_top() + vec2(PAD, PAD), t(T::YourCurve), inner - 150.0);
        let gains = self.eq_draft.unwrap_or(current);
        fit_text(
            p,
            editor.left_top() + vec2(PAD, PAD + 28.0),
            Align2::LEFT_TOP,
            eq_name(&gains),
            theme::medium(14.0),
            inner - 150.0,
            pl.accent,
        );
        if ready && gains != [0; 5] {
            let rw = widgets::button_width(p, t(T::Reset), 14.0);
            let rr = Rect::from_min_size(pos2(editor.right() - PAD - rw, editor.top() + PAD), vec2(rw, 36.0));
            if widgets::button(ui, p, rr, t(T::Reset), ButtonKind::Secondary, true) {
                self.custom_eq = [0; 5];
                self.eq_draft = None;
                self.act(Action::SetEqualizer([0; 5]));
            }
        }
        let graph = Rect::from_min_max(
            editor.left_top() + vec2(PAD + 34.0, PAD + 86.0),
            editor.right_bottom() - vec2(PAD + 8.0, PAD + 70.0),
        );
        for (g, label) in [(60, "+6"), (30, ""), (0, "0"), (-30, ""), (-60, "−6")] {
            let gy = graph.center().y - g as f32 / 60.0 * graph.height() / 2.0;
            let stroke = if g == 0 {
                Stroke::new(1.2, pl.stroke)
            } else {
                Stroke::new(1.0, pl.stroke.gamma_multiply(0.6))
            };
            p.hline(graph.left()..=graph.right(), gy, stroke);
            if !label.is_empty() {
                fit_text(
                    p,
                    pos2(graph.left() - 12.0, gy),
                    Align2::RIGHT_CENTER,
                    label,
                    theme::regular(11.5),
                    30.0,
                    pl.text_faint,
                );
            }
        }
        let heard = mode == AudioMode::Equalizer;
        draw_curve(p, graph, &gains, true, !heard && self.eq_draft.is_none());
        let n = gains.len();
        let mut new_gains = gains;
        let mut changed = false;
        for i in 0..n {
            let x = graph.left() + graph.width() * (i as f32 + 0.5) / n as f32;
            let gy = graph.center().y - gains[i] as f32 / 60.0 * graph.height() / 2.0;
            let column = Rect::from_min_max(pos2(x - 28.0, graph.top() - 14.0), pos2(x + 28.0, graph.bottom() + 14.0));
            let resp = ui.interact(
                column,
                Id::unique(("eq-band", i)),
                if ready { Sense::click_and_drag() } else { Sense::hover() },
            );
            if ready && resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            let active = resp.dragged() || self.eq_drag == Some(i);
            if ready
                && (resp.dragged() || resp.clicked())
                && let Some(pos) = resp.interact_pointer_pos()
            {
                let v = ((graph.center().y - pos.y) / (graph.height() / 2.0) * 60.0).clamp(-60.0, 60.0);
                let v = ((v / 5.0).round() * 5.0) as i8;
                if v != new_gains[i] {
                    new_gains[i] = v;
                    changed = true;
                }
                self.eq_drag = Some(i);
            }
            if resp.drag_stopped() || (resp.clicked() && !resp.dragged()) {
                self.eq_drag = None;
                changed = true;
            }
            p.circle_filled(pos2(x, gy), if active { 10.0 } else { 8.0 }, pl.surface);
            p.circle_stroke(
                pos2(x, gy),
                if active { 10.0 } else { 8.0 },
                Stroke::new(2.4, if heard || self.eq_draft.is_some() { pl.accent } else { pl.text_faint }),
            );
            if active || resp.hovered() {
                let db = gains[i] as f32 / 10.0;
                let label = if db > 0.0 { format!("+{db:.1}") } else { format!("{db:.1}") };
                pill(p, pos2(x - 22.0, gy - 40.0), &label, pl.on_accent, pl.accent);
            }
            let hz = presets::BANDS_HZ[i];
            let label = if hz >= 1000 { format!("{}k", hz / 1000) } else { hz.to_string() };
            fit_text(
                p,
                pos2(x, graph.bottom() + 24.0),
                Align2::CENTER_CENTER,
                &label,
                theme::regular(12.0),
                44.0,
                pl.text_faint,
            );
        }
        if changed && ready {
            self.eq_draft = Some(new_gains);
            self.custom_eq = new_gains;
            if self.eq_drag.is_none() || now - self.eq_sent_at > 0.25 {
                self.eq_sent_at = now;
                self.act(Action::SetEqualizer(new_gains));
            }
        }
        if self.eq_drag.is_none() && self.eq_draft.is_some_and(|d| d == current) {
            self.eq_draft = None;
        }
        paragraph(
            p,
            pos2(editor.left() + PAD, editor.bottom() - PAD - 22.0),
            inner,
            t(T::CustomHint),
            theme::regular(12.5),
            pl.text_faint,
        );
        y = editor.bottom() + GAP;

        // Presets.
        let mut items: Vec<(String, Option<[i8; 5]>)> = presets::ALL
            .iter()
            .map(|p| (preset_name(p.key).to_string(), Some(p.gains)))
            .collect();
        items.push((t(T::Custom).to_string(), None));
        let mut rows: Vec<Vec<(usize, f32)>> = vec![Vec::new()];
        let mut line_w = 0.0;
        for (i, (label, _)) in items.iter().enumerate() {
            let w = widgets::chip_width(p, label).min(inner);
            if line_w > 0.0 && line_w + 10.0 + w > inner {
                rows.push(Vec::new());
                line_w = 0.0;
            }
            line_w += if line_w > 0.0 { 10.0 } else { 0.0 } + w;
            rows.last_mut().expect("row").push((i, w));
        }
        let sub_h = paragraph_height(p, inner, t(T::EqSubtitle), theme::regular(13.0));
        let presets_r = Rect::from_min_size(
            pos2(x0, y),
            vec2(cw, PAD + 30.0 + sub_h + 18.0 + rows.len() as f32 * 46.0 + PAD - 10.0),
        );
        card(p, presets_r);
        widgets::section_title(p, presets_r.left_top() + vec2(PAD, PAD), t(T::Presets), inner);
        paragraph(
            p,
            presets_r.left_top() + vec2(PAD, PAD + 30.0),
            inner,
            t(T::EqSubtitle),
            theme::regular(13.0),
            pl.text_dim,
        );
        let matching = presets::matching(&current).map(|p| p.gains);
        let mut cy = presets_r.top() + PAD + 30.0 + sub_h + 18.0;
        for row in rows {
            let mut cx = presets_r.left() + PAD;
            for (i, w) in row {
                let (label, g) = &items[i];
                let selected = match g {
                    Some(g) => matching == Some(*g) && heard,
                    None => matching.is_none() && heard,
                };
                let r = Rect::from_min_size(pos2(cx, cy), vec2(w, 36.0));
                if widgets::chip(ui, p, r, label, selected, ("preset", i)) && ready && !selected {
                    self.eq_draft = None;
                    let gains = g.unwrap_or(self.custom_eq);
                    if gains == current {
                        self.act(Action::SetAudioMode(AudioMode::Equalizer));
                    } else {
                        self.act(Action::SetEqualizer(gains));
                    }
                }
                cx += w + 10.0;
            }
            cy += 46.0;
        }
        y = presets_r.bottom() + GAP;

        // Bass Boost.
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, 10.0));
        let h = {
            let probe = paragraph_height(p, inner - 70.0, t(T::BassBoostDesc), theme::regular(13.0));
            38.0 + probe + 14.0
        };
        let r = Rect::from_min_size(r.min, vec2(cw, h + 2.0 * (PAD - 14.0)));
        card(p, r);
        self.toggle_row(
            ui,
            p,
            r.left() + PAD,
            r.top() + PAD - 14.0,
            inner,
            t(T::BassBoost),
            t(T::BassBoostDesc),
            st.bass_boost,
            ready,
            Action::SetBassBoost,
        );
        r.bottom()
    }

    // ---------------------------------------------------------------------------------
    // settings
    // ---------------------------------------------------------------------------------

    /// A card of switch rows. Returns its bottom.
    #[allow(clippy::too_many_arguments)]
    fn toggles_card(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x0: f32,
        cw: f32,
        y: f32,
        title: &str,
        rows: &[ToggleRow],
        ready: bool,
        extra_h: f32,
    ) -> (Rect, f32) {
        let inner = cw - 2.0 * PAD;
        let rows_h: f32 = rows
            .iter()
            .map(|(_, d, _, _, _)| 38.0 + paragraph_height(p, inner - 70.0, t(*d), theme::regular(13.0)) + 14.0)
            .sum();
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 36.0 + rows_h + extra_h + PAD - 10.0));
        card(p, r);
        widgets::section_title(p, r.left_top() + vec2(PAD, PAD), title, inner);
        let mut ry = r.top() + PAD + 36.0;
        for (i, (title, desc, value, enabled, make)) in rows.iter().enumerate() {
            if i > 0 {
                widgets::divider(p, r.left() + PAD, r.right() - PAD, ry);
            }
            ry += self.toggle_row(
                ui,
                p,
                r.left() + PAD,
                ry,
                inner,
                t(*title),
                t(*desc),
                *value,
                ready && *enabled,
                *make,
            );
        }
        (r, ry)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn page_settings(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x0: f32,
        cw: f32,
        top: f32,
        snap: &Snapshot,
        now: f64,
    ) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let inner = cw - 2.0 * PAD;
        let mut y = self.status_card(ui, p, x0, cw, top, snap, now);
        let dash = |o: Option<String>| o.unwrap_or_else(|| "—".into());

        // Wearing: sensor, smart pause, touch, auto power off.
        // Smart Pause needs the on-head sensor.
        let sensor = st.on_head_detection != Some(false);
        let wear_rows: [ToggleRow; 3] = [
            (T::OnHead, T::OnHeadDesc, st.on_head_detection, true, Action::SetOnHeadDetection),
            (T::SmartPause, T::SmartPauseDesc, st.smart_pause, sensor, Action::SetSmartPause),
            (T::TouchControls, T::TouchDesc, st.touch_enabled, true, Action::SetTouchControls),
        ];
        let off_desc_h = paragraph_height(p, inner, t(T::AutoOffDesc), theme::regular(13.0));
        let (r, ry) = self.toggles_card(
            ui,
            p,
            x0,
            cw,
            y,
            t(T::SecWearing),
            &wear_rows,
            ready,
            64.0 + off_desc_h + 8.0,
        );
        widgets::divider(p, r.left() + PAD, r.right() - PAD, ry);
        let ar = Rect::from_min_size(pos2(r.left() + PAD, ry + 10.0), vec2(inner, 44.0));
        fit_text(
            p,
            pos2(ar.left(), ar.center().y),
            Align2::LEFT_CENTER,
            t(T::AutoOff),
            theme::medium(14.5),
            inner * 0.4,
            pl.text,
        );
        let seg_w = 320.0f32.min(inner * 0.6);
        let seg = Rect::from_min_size(pos2(ar.right() - seg_w, ar.center().y - 19.0), vec2(seg_w, 38.0));
        let options = [0u16, 900, 1800, 3600];
        let selected = st
            .auto_off
            .and_then(|s| options.iter().position(|o| *o == s))
            .unwrap_or(usize::MAX);
        if let Some(i) = widgets::segmented(
            ui,
            p,
            seg,
            &[t(T::Never), t(T::Min15), t(T::Min30), t(T::Hour1)],
            selected,
            "auto-off",
        ) && ready
            && i != selected
        {
            self.act(Action::SetAutoOff(options[i]));
        }
        paragraph(
            p,
            pos2(r.left() + PAD, ar.bottom() + 6.0),
            inner,
            t(T::AutoOffDesc),
            theme::regular(13.0),
            pl.text_dim,
        );
        y = r.bottom() + GAP;

        // Calls.
        let call_rows: [ToggleRow; 2] = [
            (T::AutoAnswer, T::AutoAnswerDesc, st.auto_answer, true, Action::SetAutoAnswer),
            (T::ComfortCall, T::ComfortCallDesc, st.comfort_call, true, Action::SetComfortCall),
        ];
        let side_desc_h = paragraph_height(p, inner, t(T::SidetoneDesc), theme::regular(13.0));
        let (r, ry) = self.toggles_card(
            ui,
            p,
            x0,
            cw,
            y,
            t(T::SecCalls),
            &call_rows,
            ready,
            64.0 + side_desc_h + 8.0,
        );
        widgets::divider(p, r.left() + PAD, r.right() - PAD, ry);
        let ar = Rect::from_min_size(pos2(r.left() + PAD, ry + 10.0), vec2(inner, 44.0));
        fit_text(
            p,
            pos2(ar.left(), ar.center().y),
            Align2::LEFT_CENTER,
            t(T::Sidetone),
            theme::medium(14.5),
            inner * 0.4,
            pl.text,
        );
        let seg_w = 320.0f32.min(inner * 0.6);
        let seg = Rect::from_min_size(pos2(ar.right() - seg_w, ar.center().y - 19.0), vec2(seg_w, 38.0));
        let selected = st.sidetone.map(|s| s.min(4) as usize).unwrap_or(usize::MAX);
        if let Some(i) = widgets::segmented(ui, p, seg, &[t(T::OffShort), "1", "2", "3", "4"], selected, "sidetone")
            && ready
            && i != selected
        {
            self.act(Action::SetSidetone(i as u8));
        }
        paragraph(
            p,
            pos2(r.left() + PAD, ar.bottom() + 6.0),
            inner,
            t(T::SidetoneDesc),
            theme::regular(13.0),
            pl.text_dim,
        );
        y = r.bottom() + GAP;

        // Headphones.
        let rate = st.sample_rate.map(|hz| format!("{:.1} kHz", hz as f32 / 1000.0));
        let codec = match (st.codec.and_then(codec_name), rate) {
            (Some(c), Some(r)) => Some(format!("{c} · {r}")),
            (Some(c), None) => Some(c.to_string()),
            _ => None,
        };
        let rows = [
            (t(T::DeviceName), snap.target.as_ref().map(|t| t.name.clone())),
            (t(T::Model), st.model.clone().or_else(|| st.variant.clone())),
            (t(T::Firmware), st.firmware.clone()),
            (t(T::Codec), codec),
            (t(T::Serial), st.serial.clone()),
            (
                t(T::Address),
                snap.target.as_ref().map(|t| t.address.replace('-', ":").to_uppercase()),
            ),
        ];
        let n = rows.len();
        let dev = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 40.0 + n as f32 * 48.0 + 20.0 + 40.0 + PAD));
        card(p, dev);
        widgets::section_title(p, dev.left_top() + vec2(PAD, PAD), t(T::SecDevice), inner);
        let mut ry = dev.top() + PAD + 40.0;
        for (i, (label, value)) in rows.into_iter().enumerate() {
            widgets::info_row(
                p,
                Rect::from_min_size(pos2(dev.left() + PAD, ry), vec2(inner, 48.0)),
                label,
                &dash(value),
            );
            ry += 48.0;
            if i + 1 < n {
                widgets::divider(p, dev.left() + PAD, dev.right() - PAD, ry);
            }
        }
        let by = dev.bottom() - PAD - 40.0;
        let mut bx = dev.left() + PAD;
        for (label, kind, action) in [
            (t(T::Refresh), ButtonKind::Secondary, 0),
            (t(T::ViewLog), ButtonKind::Secondary, 1),
            (t(T::Disconnect), ButtonKind::Danger, 2),
        ] {
            if action == 2 && self.demo {
                continue;
            }
            let w = widgets::button_width(p, label, 14.0);
            if widgets::button(ui, p, Rect::from_min_size(pos2(bx, by), vec2(w, 40.0)), label, kind, true) {
                match action {
                    0 => self.act(Action::Refresh),
                    1 => self.modal = Modal::Log,
                    _ => self.disconnect(),
                }
            }
            bx += w + 12.0;
        }
        y = dev.bottom() + GAP;

        // App.
        let app = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 40.0 + 56.0 + 56.0 + PAD - 8.0));
        card(p, app);
        widgets::section_title(p, app.left_top() + vec2(PAD, PAD), t(T::SecApp), inner);
        let lang_row = Rect::from_min_size(pos2(app.left() + PAD, app.top() + PAD + 40.0), vec2(inner, 56.0));
        let resp = widgets::hit(ui, lang_row, "lang-row", true);
        if resp.hovered() {
            p.rect_filled(lang_row.expand2(vec2(10.0, 0.0)), CornerRadius::same(12), pl.surface_hi);
        }
        let value = match self.lang_pref {
            Some(l) => l.native_name().to_string(),
            None => format!("{} · {}", t(T::SystemLanguage), Lang::system().native_name()),
        };
        widgets::info_row(p, lang_row.with_max_x(lang_row.right() - 20.0), t(T::Language), &value);
        art::chevron_right(p, pos2(lang_row.right() - 4.0, lang_row.center().y), 11.0, pl.text_dim);
        if resp.clicked() {
            self.modal = Modal::Language;
        }
        widgets::divider(p, app.left() + PAD, app.right() - PAD, lang_row.bottom());
        let ar = Rect::from_min_size(pos2(app.left() + PAD, lang_row.bottom()), vec2(inner, 56.0));
        fit_text(
            p,
            pos2(ar.left(), ar.center().y),
            Align2::LEFT_CENTER,
            t(T::Appearance),
            theme::regular(14.0),
            inner * 0.4,
            pl.text_dim,
        );
        let seg_w = 300.0f32.min(inner * 0.6);
        let seg = Rect::from_min_size(pos2(ar.right() - seg_w, ar.center().y - 19.0), vec2(seg_w, 38.0));
        let selected = match self.theme_pref {
            ThemePref::System => 0,
            ThemePref::Light => 1,
            ThemePref::Dark => 2,
        };
        if let Some(i) = widgets::segmented(
            ui,
            p,
            seg,
            &[t(T::ThemeSystem), t(T::ThemeLight), t(T::ThemeDark)],
            selected,
            "theme",
        ) {
            self.theme_pref = [ThemePref::System, ThemePref::Light, ThemePref::Dark][i];
        }
        y = app.bottom() + GAP;

        // About.
        let texts = [t(T::Disclaimer), t(T::Credits), t(T::Trademarks)];
        let texts_h: f32 = texts
            .iter()
            .map(|s| paragraph_height(p, inner, s, theme::regular(13.0)) + 10.0)
            .sum();
        let about = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 40.0 + 30.0 + texts_h + PAD - 10.0));
        card(p, about);
        widgets::section_title(p, about.left_top() + vec2(PAD, PAD), t(T::SecAbout), inner);
        let mut ay = about.top() + PAD + 40.0;
        fit_text(
            p,
            pos2(about.left() + PAD, ay),
            Align2::LEFT_TOP,
            &format!("{} · {} {}", super::app::APP_NAME, t(T::Version), env!("CARGO_PKG_VERSION")),
            theme::medium(14.0),
            inner,
            pl.text,
        );
        ay += 30.0;
        for (i, s) in texts.iter().enumerate() {
            let color = if i == 0 { pl.text } else { pl.text_dim };
            ay += paragraph(p, pos2(about.left() + PAD, ay), inner, s, theme::regular(13.0), color) + 10.0;
        }
        about.bottom()
    }

    // ---------------------------------------------------------------------------------
    // connection screen
    // ---------------------------------------------------------------------------------

    pub(super) fn connect_screen(
        &mut self,
        ui: &Ui,
        p: &Painter,
        rect: Rect,
        _snap: &Snapshot,
        now: f64,
    ) -> f32 {
        let pl = pal();
        self.refresh_paired(now);
        let cw = 540.0f32.min(rect.width() - 48.0);
        let x0 = rect.center().x - cw / 2.0;
        let mut y = rect.top() + 24.0;
        let art_r = Rect::from_center_size(pos2(rect.center().x, y + 96.0), vec2(176.0, 176.0));
        art::draw_icon(p, &self.icon.large, art_r);
        y = art_r.bottom() + 22.0;
        fit_text(
            p,
            pos2(rect.center().x, y),
            Align2::CENTER_TOP,
            super::app::APP_NAME,
            theme::semibold(30.0),
            cw,
            pl.text,
        );
        y += 46.0;
        let h = paragraph_height(p, cw, t(T::Tagline), theme::regular(15.0));
        let g = p.layout(
            t(T::Tagline).to_string(),
            theme::regular(15.0),
            pl.text_dim,
            cw,
        );
        p.galley(pos2(rect.center().x - g.size().x / 2.0, y), g, pl.text_dim);
        y += h + 30.0;

        // Devices.
        fit_text(
            p,
            pos2(x0 + 4.0, y),
            Align2::LEFT_TOP,
            &t(T::MyDevices).to_uppercase(),
            theme::medium(12.0),
            cw,
            pl.text_faint,
        );
        y += 26.0;
        let devices = self.visible_devices();
        let list_h = if devices.is_empty() {
            paragraph_height(p, cw - 2.0 * PAD, t(T::NoDevices), theme::regular(13.5)) + 2.0 * 22.0
        } else {
            devices.len() as f32 * 72.0
        };
        let list = Rect::from_min_size(pos2(x0, y), vec2(cw, list_h));
        card(p, list);
        if devices.is_empty() {
            paragraph(
                p,
                list.left_top() + vec2(PAD, 22.0),
                cw - 2.0 * PAD,
                t(T::NoDevices),
                theme::regular(13.5),
                pl.text_dim,
            );
        }
        for (i, d) in devices.iter().enumerate() {
            let row = Rect::from_min_size(pos2(x0, y + i as f32 * 72.0), vec2(cw, 72.0));
            p.circle_filled(pos2(row.left() + 44.0, row.center().y), 22.0, pl.surface_hi);
            art::headphones(
                p,
                Rect::from_center_size(
                    pos2(row.left() + 44.0, row.center().y - 1.0),
                    vec2(32.0, 32.0),
                ),
                pl.accent,
            );
            let bw = widgets::button_width(p, t(T::Connect), 14.0).max(110.0);
            fit_text(
                p,
                pos2(row.left() + 80.0, row.center().y - 10.0),
                Align2::LEFT_CENTER,
                &d.name,
                theme::medium(15.5),
                cw - 80.0 - bw - 40.0,
                pl.text,
            );
            let sub = if d.connected {
                t(T::Connected)
            } else {
                t(T::NotConnected)
            };
            fit_text(
                p,
                pos2(row.left() + 80.0, row.center().y + 12.0),
                Align2::LEFT_CENTER,
                sub,
                theme::regular(12.5),
                cw - 80.0 - bw - 40.0,
                pl.text_dim,
            );
            let br = Rect::from_center_size(
                pos2(row.right() - 24.0 - bw / 2.0, row.center().y),
                vec2(bw, 40.0),
            );
            if widgets::button(ui, p, br, t(T::Connect), ButtonKind::Primary, true) {
                self.connect(Target {
                    name: d.name.clone(),
                    address: d.address.clone(),
                });
            }
            if i + 1 < devices.len() {
                widgets::divider(p, row.left() + 80.0, row.right() - 24.0, row.bottom());
            }
        }
        y = list.bottom() + 12.0;
        let toggle = if self.show_all {
            t(T::ShowSennheiserOnly)
        } else {
            t(T::ShowAllPaired)
        };
        let tw = widgets::button_width(p, toggle, 14.0);
        if widgets::button(
            ui,
            p,
            Rect::from_min_size(pos2(x0 - 6.0, y), vec2(tw.min(cw / 2.0 + 40.0), 36.0)),
            toggle,
            ButtonKind::Quiet,
            true,
        ) {
            self.show_all = !self.show_all;
            self.refresh_paired(f64::MAX);
        }
        let pw = widgets::button_width(p, t(T::PairNew), 14.0);
        if widgets::button(
            ui,
            p,
            Rect::from_min_size(
                pos2(x0 + cw - pw + 6.0, y),
                vec2(pw.min(cw / 2.0 - 40.0), 36.0),
            ),
            t(T::PairNew),
            ButtonKind::Quiet,
            true,
        ) {
            open_bluetooth_settings();
        }
        y += 56.0;

        // Language and disclaimer.
        let lang = format!("{} · {}", t(T::Language), self.current_lang().native_name());
        let lw = widgets::button_width(p, &lang, 14.0);
        if widgets::button(
            ui,
            p,
            Rect::from_center_size(pos2(rect.center().x, y + 18.0), vec2(lw, 36.0)),
            &lang,
            ButtonKind::Secondary,
            true,
        ) {
            self.modal = Modal::Language;
        }
        y += 56.0;
        let g = p.layout(
            t(T::Disclaimer).to_string(),
            theme::regular(12.0),
            pl.text_faint,
            cw,
        );
        let dh = g.size().y;
        p.galley(
            pos2(rect.center().x - g.size().x / 2.0, y),
            g,
            pl.text_faint,
        );
        y + dh
    }
}
