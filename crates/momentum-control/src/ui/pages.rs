//! Pages, laid out after Sennheiser's Smart Control app: the headphones, noise control and
//! "My sound" on the first page, the equalizer on its own, then the settings list.

use egui::{Align2, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use momentum_protocol::{AntiWind, AudioMode, Charge, NoiseMode, codec_name, presets};

use super::app::{Modal, MomentumControl, ThemePref, open_bluetooth_settings};
use super::art;
use super::i18n::{Lang, T, preset_name, t};
use super::theme::{self, pal};
use super::widgets::{self, ButtonKind, card, card_header, fit_text, paragraph, paragraph_height};
use crate::session::{Action, Phase, Snapshot, Target};

type Icon = fn(&Painter, Pos2, f32, Color32);
/// A settings row: icon, title, description, value, enabled, action that sets it.
type ToggleRow = (Icon, T, T, Option<bool>, bool, fn(bool) -> Action);

const GAP: f32 = 16.0;
const PAD: f32 = 22.0;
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

fn audio_label(m: AudioMode) -> &'static str {
    match m {
        AudioMode::Neutral => t(T::AudioNeutral),
        AudioMode::Equalizer => t(T::AudioEqualizer),
        AudioMode::Podcast => t(T::AudioPodcast),
    }
}

fn audio_icon(m: AudioMode) -> Icon {
    match m {
        AudioMode::Neutral => art::icon_music,
        AudioMode::Equalizer => art::icon_eq,
        AudioMode::Podcast => art::icon_mic,
    }
}

fn battery_color(pct: u8, charging: bool) -> Color32 {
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
    presets::matching(gains).map(|p| preset_name(p.key)).unwrap_or(t(T::Custom))
}

/// (ANC %, transparency %) as Smart Control shows them for the custom balance.
fn balance_pct(level: u8) -> (u32, u32) {
    let l = level.min(100) as i32;
    (((50 - l).max(0) * 2) as u32, ((l - 50).max(0) * 2) as u32)
}

/// How much ambient sound reaches you, for the wave picture.
fn heard(mode: Option<NoiseMode>, level: u8) -> f32 {
    match mode {
        Some(NoiseMode::Custom) => {
            let l = level.min(100) as f32 / 100.0;
            if l < 0.5 { 0.42 * l / 0.5 } else { 0.42 + 0.58 * (l - 0.5) / 0.5 }
        }
        Some(NoiseMode::Adaptive) => 0.14,
        _ => 0.42,
    }
}

/// An on/off switch; returns true when clicked.
fn switch(ui: &Ui, p: &Painter, r: Rect, on: bool, enabled: bool, id: &str) -> bool {
    let pl = pal();
    let resp = widgets::hit(ui, r.expand(6.0), ("switch", id), enabled);
    let off_track = if pl.dark { Color32::from_rgb(0x3A, 0x3A, 0x3E) } else { Color32::from_rgb(0xE2, 0xE2, 0xE6) };
    let track = if on { pl.accent } else { off_track };
    let track = if enabled { track } else { track.gamma_multiply(0.5) };
    p.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), track);
    let k = r.height() - 4.0;
    let kx = if on { r.right() - 2.0 - k / 2.0 } else { r.left() + 2.0 + k / 2.0 };
    p.circle_filled(pos2(kx, r.center().y + 0.6), k / 2.0, Color32::from_black_alpha(40));
    p.circle_filled(pos2(kx, r.center().y), k / 2.0, Color32::WHITE);
    resp.clicked() && enabled
}

/// Smart Control's chevron.
fn chevron(p: &Painter, c: Pos2) {
    art::chevron_right(p, c, 11.0, pal().text_dim);
}

/// Equalizer handle: a grey disc with a grip, blue when active.
fn eq_handle(p: &Painter, c: Pos2, active: bool, live: bool) {
    let pl = pal();
    let (fill, grip) = if active || live {
        (pl.accent, Color32::WHITE)
    } else {
        (if pl.dark { Color32::from_rgb(0x4A, 0x4A, 0x4F) } else { Color32::from_rgb(0xC8, 0xC8, 0xCD) }, pl.text_dim)
    };
    p.circle_filled(c, if active { 13.0 } else { 11.5 }, fill);
    for dy in [-2.5f32, 2.5] {
        p.line_segment([c + vec2(-4.5, dy), c + vec2(4.5, dy)], Stroke::new(1.4, grip));
    }
}

impl MomentumControl {
    // ---------------------------------------------------------------------------------
    // shared pieces
    // ---------------------------------------------------------------------------------

    /// Card shown while the headphones are not ready. Returns where the page goes on.
    #[allow(clippy::too_many_arguments)]
    fn status_card(&mut self, ui: &Ui, p: &Painter, x0: f32, cw: f32, y: f32, snap: &Snapshot, now: f64) -> f32 {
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
        let hint_h = hint.map(|h| paragraph_height(p, text_w, h, theme::regular(13.5))).unwrap_or(0.0);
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
            p.add(Shape::line(pts, Stroke::new(2.2, pl.accent)));
        }
        fit_text(p, pos2(r.left() + PAD + 36.0, r.top() + 34.0), Align2::LEFT_CENTER, title, theme::medium(16.0), text_w, pl.text);
        if let Some(hint) = hint {
            paragraph(p, pos2(r.left() + PAD + 36.0, r.top() + 58.0), text_w, hint, theme::regular(13.5), pl.text_dim);
            let by = r.bottom() - 56.0;
            let retry = t(T::Retry);
            let bw = widgets::button_width(p, retry, 14.0);
            if widgets::button(ui, p, Rect::from_min_size(pos2(r.left() + PAD + 36.0, by), vec2(bw, 36.0)), retry, ButtonKind::Primary, true) {
                self.act(Action::Refresh);
            }
            let other = t(T::MyDevices);
            let ow = widgets::button_width(p, other, 14.0);
            if widgets::button(ui, p, Rect::from_min_size(pos2(r.left() + PAD + 48.0 + bw, by), vec2(ow, 36.0)), other, ButtonKind::Secondary, true) {
                self.modal = Modal::Devices;
            }
        }
        r.bottom() + GAP
    }

    /// Height of a settings row with this description.
    fn row_height(p: &Painter, w: f32, desc: &str) -> f32 {
        44.0 + paragraph_height(p, w - 110.0, desc, theme::regular(13.0)) + 12.0
    }

    /// A settings row: icon, title, grey description, switch. Returns the row height.
    #[allow(clippy::too_many_arguments)]
    fn toggle_row(
        &mut self,
        ui: &Ui,
        p: &Painter,
        x: f32,
        y: f32,
        w: f32,
        icon: Icon,
        title: &str,
        desc: &str,
        value: Option<bool>,
        enabled: bool,
        make: fn(bool) -> Action,
    ) -> f32 {
        let pl = pal();
        let h = Self::row_height(p, w, desc);
        let fg = if enabled { pl.text } else { pl.text_faint };
        icon(p, pos2(x + 10.0, y + 24.0), 20.0, fg);
        fit_text(p, pos2(x + 34.0, y + 14.0), Align2::LEFT_TOP, title, theme::medium(15.0), w - 110.0, fg);
        paragraph(p, pos2(x + 34.0, y + 37.0), w - 110.0, desc, theme::regular(13.0), pl.text_dim);
        let sr = Rect::from_min_size(pos2(x + w - 50.0, y + h / 2.0 - 15.0), vec2(50.0, 30.0));
        let on = value.unwrap_or(false);
        if switch(ui, p, sr, on, enabled && value.is_some(), title) {
            self.act(make(!on));
        }
        h
    }

    // ---------------------------------------------------------------------------------
    // My headphones
    // ---------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(super) fn page_controls(&mut self, ui: &Ui, p: &Painter, x0: f32, cw: f32, top: f32, snap: &Snapshot, now: f64) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let mut y = self.status_card(ui, p, x0, cw, top, snap, now);

        // The headphones, on the page itself as in Smart Control.
        let hero = Rect::from_min_size(pos2(x0, y), vec2(cw, 232.0));
        let art_r = Rect::from_min_size(hero.left_top() + vec2(0.0, 6.0), vec2(220.0, 220.0));
        art::headphones(p, art_r.shrink(8.0), pl.accent);
        let tx = art_r.right() + 22.0;
        let tw = hero.right() - tx;
        let name = snap.target.as_ref().map(|t| t.name.as_str()).unwrap_or("MOMENTUM 4");
        fit_text(p, pos2(tx, hero.top() + 50.0), Align2::LEFT_CENTER, name, theme::bold(28.0), tw, pl.text);
        // Connection line in blue with the Bluetooth rune.
        let (status, color) = if ready {
            let mut s = t(T::Connected).to_string();
            if let Some(c) = st.codec.and_then(codec_name) {
                s = format!("{s} · {c}");
            }
            (s, pl.accent)
        } else {
            (t(T::NotConnected).to_string(), pl.text_faint)
        };
        art::icon_bluetooth(p, pos2(tx + 7.0, hero.top() + 86.0), 16.0, color);
        fit_text(p, pos2(tx + 20.0, hero.top() + 86.0), Align2::LEFT_CENTER, &status, theme::medium(14.0), tw - 20.0, color);
        // Battery.
        let by = hero.top() + 134.0;
        match st.battery.filter(|_| ready) {
            Some(pct) => {
                let charging = st.charge == Some(Charge::Charging);
                art::battery(p, Rect::from_min_size(pos2(tx, by - 9.0), vec2(36.0, 18.0)), pct as f32 / 100.0, battery_color(pct, charging), charging);
                let r = fit_text(p, pos2(tx + 46.0, by), Align2::LEFT_CENTER, &format!("{pct} %"), theme::semibold(22.0), 90.0, pl.text);
                let label = match st.charge {
                    Some(Charge::Charging) => Some((t(T::Charging).to_string(), pl.good)),
                    Some(Charge::Full) => Some((t(T::Charged).to_string(), pl.good)),
                    _ => {
                        let h = (pct as f32 / 100.0 * FULL_BATTERY_HOURS).round() as u32;
                        (h > 0).then(|| (t(T::Hours).replace("{h}", &h.to_string()), pl.text_dim))
                    }
                };
                if let Some((label, color)) = label {
                    fit_text(p, pos2(r.right() + 12.0, by + 1.0), Align2::LEFT_CENTER, &label, theme::regular(14.0), tw - (r.right() - tx) - 12.0, color);
                }
            }
            None => {
                fit_text(p, pos2(tx, by), Align2::LEFT_CENTER, "—", theme::semibold(22.0), 60.0, pl.text_faint);
            }
        }
        let mut sub = st.model.clone().unwrap_or_default();
        if let Some(fw) = &st.firmware {
            if !sub.is_empty() {
                sub.push_str(" · ");
            }
            sub.push_str(&format!("{} {fw}", t(T::Firmware)));
        }
        fit_text(p, pos2(tx, hero.top() + 176.0), Align2::LEFT_CENTER, &sub, theme::regular(13.0), tw, pl.text_dim);
        y = hero.bottom() + 6.0;

        y = self.noise_card(ui, p, x0, cw, y, snap, now) + GAP;
        self.sound_card(ui, p, x0, cw, y, snap)
    }

    /// Noise control: modes, the wave picture with its balance slider, anti-wind.
    #[allow(clippy::too_many_arguments)]
    fn noise_card(&mut self, ui: &Ui, p: &Painter, x0: f32, cw: f32, y: f32, snap: &Snapshot, now: f64) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let current = st.noise_mode();
        let inner = cw - 2.0 * PAD;
        let custom = current == Some(NoiseMode::Custom);
        let desc = current.filter(|m| *m != NoiseMode::Custom).map(mode_desc).unwrap_or("");
        let desc_h = if desc.is_empty() { 0.0 } else { paragraph_height(p, inner, desc, theme::regular(13.0)) + 6.0 };
        let wind_h = 72.0;
        let h = PAD + 46.0 + 16.0 + 38.0 + 14.0 + 130.0 + if custom { 70.0 } else { desc_h + 8.0 } + wind_h + PAD - 8.0;
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, h));
        card(p, r);
        let mut cy = card_header(p, pos2(r.left() + PAD, r.top() + PAD), inner, art::icon_noise, t(T::NoiseControl), t(T::NoiseControlSub)) + 16.0;

        let modes = [NoiseMode::Adaptive, NoiseMode::Custom, NoiseMode::Off];
        let labels: Vec<&str> = modes.iter().map(|m| mode_label(*m)).collect();
        let selected = current.and_then(|c| modes.iter().position(|m| *m == c)).unwrap_or(usize::MAX);
        let seg = Rect::from_min_size(pos2(r.left() + PAD, cy), vec2(inner, 38.0));
        if let Some(i) = widgets::segmented(ui, p, seg, &labels, selected, "noise-mode")
            && ready
            && i != selected
        {
            self.act(Action::SetNoiseMode(modes[i]));
        }
        cy = seg.bottom() + 14.0;

        let level = self.balance_draft.unwrap_or(st.transparency.unwrap_or(0));
        let waves = Rect::from_min_size(pos2(r.left() + PAD, cy), vec2(inner, 130.0));
        art::noise_waves(p, waves, heard(current, level), pl.accent, 0.4);
        cy = waves.bottom();

        if custom {
            let (anc, tr) = balance_pct(level);
            fit_text(p, pos2(r.left() + PAD, cy + 12.0), Align2::LEFT_TOP, &t(T::AncPct).replace("{n}", &anc.to_string()), theme::medium(12.5), inner / 2.0, if anc > 0 { pl.accent } else { pl.text_dim });
            fit_text(p, pos2(r.right() - PAD, cy + 12.0), Align2::RIGHT_TOP, &t(T::TransparencyPct).replace("{n}", &tr.to_string()), theme::medium(12.5), inner / 2.0, if tr > 0 { pl.accent } else { pl.text_dim });
            let track = Rect::from_min_size(pos2(r.left() + PAD, cy + 44.0), vec2(inner, 2.0));
            let resp = ui.interact(track.expand2(vec2(10.0, 16.0)), Id::unique("balance"), if ready { Sense::click_and_drag() } else { Sense::hover() });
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
            let mid = track.center().x;
            p.rect_filled(track, CornerRadius::same(1), pl.stroke);
            p.rect_filled(Rect::from_min_max(pos2(x.min(mid), track.top()), pos2(x.max(mid), track.bottom())), CornerRadius::same(1), pl.accent);
            p.circle_filled(pos2(mid, track.center().y), 3.5, pl.accent);
            p.circle_filled(pos2(x, track.center().y), 9.0, pl.accent);
            let changed = self.balance_draft.is_some_and(|d| Some(d) != st.transparency);
            if changed && (resp.drag_stopped() || resp.clicked() || now - self.balance_sent_at > 0.2) {
                self.balance_sent_at = now;
                self.act(Action::SetTransparency(value));
            }
            if (!resp.dragged() && !resp.clicked() && self.balance_draft == st.transparency) || resp.drag_stopped() {
                self.balance_draft = None;
            }
            cy += 70.0;
        } else {
            if !desc.is_empty() {
                cy += 6.0 + paragraph(p, pos2(r.left() + PAD, cy + 6.0), inner, desc, theme::regular(13.0), pl.text_dim);
            }
            cy += 8.0;
        }

        // Anti-wind.
        widgets::divider(p, r.left() + PAD, r.right() - PAD, cy + 4.0);
        let row_y = cy + 18.0;
        art::icon_wind(p, pos2(r.left() + PAD + 10.0, row_y + 12.0), 20.0, pl.text);
        let seg_w = 250.0f32.min(inner * 0.46);
        fit_text(p, pos2(r.left() + PAD + 34.0, row_y), Align2::LEFT_TOP, t(T::AntiWind), theme::medium(15.0), inner - seg_w - 44.0, pl.text);
        fit_text(p, pos2(r.left() + PAD + 34.0, row_y + 22.0), Align2::LEFT_TOP, t(T::AntiWindSub), theme::regular(13.0), inner - seg_w - 44.0, pl.text_dim);
        let seg = Rect::from_min_size(pos2(r.right() - PAD - seg_w, row_y + 2.0), vec2(seg_w, 34.0));
        let selected = st.anti_wind.and_then(|w| AntiWind::ALL.iter().position(|x| *x == w)).unwrap_or(usize::MAX);
        if let Some(i) = widgets::segmented(ui, p, seg, &[t(T::WindOff), t(T::WindMax), t(T::WindAuto)], selected, "wind")
            && ready
            && i != selected
        {
            self.act(Action::SetAntiWind(AntiWind::ALL[i]));
        }
        r.bottom()
    }

    /// "My sound": the three sound modes as tiles, and Bass Boost.
    fn sound_card(&mut self, ui: &Ui, p: &Painter, x0: f32, cw: f32, y: f32, snap: &Snapshot) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let inner = cw - 2.0 * PAD;
        let bass_h = Self::row_height(p, inner, t(T::BassBoostDesc));
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 46.0 + 16.0 + 92.0 + 14.0 + bass_h + PAD - 12.0));
        card(p, r);
        let head = Rect::from_min_size(pos2(r.left() + PAD, r.top() + PAD - 4.0), vec2(inner, 50.0));
        let head_resp = widgets::hit(ui, head, "my-sound-head", true);
        let cy = card_header(p, pos2(r.left() + PAD, r.top() + PAD), inner, art::icon_music, t(T::MySound), t(T::MySoundSub)) + 16.0;
        chevron(p, pos2(r.right() - PAD - 4.0, r.top() + PAD + 18.0));
        if head_resp.clicked() {
            self.tab = super::app::Tab::Sound;
        }
        let mode = st.audio_mode.unwrap_or(AudioMode::Neutral);
        let gap = 10.0;
        let tw = (inner - 2.0 * gap) / 3.0;
        for (i, m) in AudioMode::ALL.iter().enumerate() {
            let tile = Rect::from_min_size(pos2(r.left() + PAD + i as f32 * (tw + gap), cy), vec2(tw, 92.0));
            let resp = widgets::hit(ui, tile, ("audio-tile", i), ready);
            let selected = *m == mode;
            let (fill, fg) = if selected {
                (pl.accent, pl.on_accent)
            } else if resp.hovered() {
                (pl.surface_hi, pl.text)
            } else {
                (pl.surface, pl.text)
            };
            p.rect(tile, CornerRadius::same(8), fill, Stroke::new(1.0, if selected { pl.accent } else { pl.stroke }), StrokeKind::Inside);
            fit_text(p, tile.left_top() + vec2(14.0, 14.0), Align2::LEFT_TOP, audio_label(*m), theme::medium(14.5), tw - 28.0, fg);
            audio_icon(*m)(p, pos2(tile.left() + 22.0, tile.bottom() - 22.0), 18.0, fg);
            if *m == AudioMode::Equalizer {
                art::chevron_right(p, pos2(tile.right() - 18.0, tile.bottom() - 22.0), 10.0, fg);
            }
            if resp.clicked() {
                if *m == AudioMode::Equalizer && selected {
                    self.tab = super::app::Tab::Sound;
                } else if !selected {
                    self.act(Action::SetAudioMode(*m));
                }
            }
        }
        let by = cy + 92.0 + 14.0;
        widgets::divider(p, r.left() + PAD, r.right() - PAD, by);
        self.toggle_row(ui, p, r.left() + PAD, by + 2.0, inner, art::icon_bass, t(T::BassBoost), t(T::BassBoostDesc), st.bass_boost, ready, Action::SetBassBoost);
        r.bottom()
    }

    // ---------------------------------------------------------------------------------
    // equalizer
    // ---------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub(super) fn page_sound(&mut self, ui: &Ui, p: &Painter, x0: f32, cw: f32, top: f32, snap: &Snapshot, now: f64) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let inner = cw - 2.0 * PAD;
        let mut y = self.status_card(ui, p, x0, cw, top, snap, now);
        let current = st.eq_gains();
        let mode = st.audio_mode.unwrap_or(AudioMode::Neutral);
        let heard = mode == AudioMode::Equalizer;

        // Presets, as the preset field and list of Smart Control.
        let mut items: Vec<(String, Option<[i8; 5]>)> = presets::ALL.iter().map(|p| (preset_name(p.key).to_string(), Some(p.gains))).collect();
        items.push((t(T::Custom).to_string(), None));
        let mut rows: Vec<Vec<(usize, f32)>> = vec![Vec::new()];
        let mut line_w = 0.0;
        for (i, (label, _)) in items.iter().enumerate() {
            let w = widgets::chip_width(p, label).min(inner);
            if line_w > 0.0 && line_w + 8.0 + w > inner {
                rows.push(Vec::new());
                line_w = 0.0;
            }
            line_w += if line_w > 0.0 { 8.0 } else { 0.0 } + w;
            rows.last_mut().expect("row").push((i, w));
        }
        let hint = t(T::EqModeHint).replace("{mode}", audio_label(mode));
        let hint_h = if heard { 0.0 } else { paragraph_height(p, inner, &hint, theme::regular(13.0)) + 12.0 };
        let pr = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 46.0 + 14.0 + hint_h + rows.len() as f32 * 44.0 + PAD - 8.0));
        card(p, pr);
        let shown = self.eq_draft.unwrap_or(current);
        let mut cy = card_header(p, pos2(pr.left() + PAD, pr.top() + PAD), inner - 160.0, art::icon_eq, t(T::Preset), eq_name(&shown)) + 14.0;
        if ready && shown != [0; 5] {
            let rw = widgets::button_width(p, t(T::Reset), 14.0);
            let rr = Rect::from_min_size(pos2(pr.right() - PAD - rw, pr.top() + PAD + 2.0), vec2(rw, 34.0));
            if widgets::button(ui, p, rr, t(T::Reset), ButtonKind::Secondary, true) {
                self.custom_eq = [0; 5];
                self.eq_draft = None;
                self.act(Action::SetEqualizer([0; 5]));
            }
        }
        if !heard {
            cy += paragraph(p, pos2(pr.left() + PAD, cy), inner, &hint, theme::regular(13.0), pl.text_dim) + 12.0;
        }
        let matching = presets::matching(&current).map(|p| p.gains);
        for row in rows {
            let mut cx = pr.left() + PAD;
            for (i, w) in row {
                let (label, g) = &items[i];
                let selected = heard && match g {
                    Some(g) => matching == Some(*g),
                    None => matching.is_none(),
                };
                let cr = Rect::from_min_size(pos2(cx, cy), vec2(w, 34.0));
                if widgets::chip(ui, p, cr, label, selected, ("preset", i)) && ready && !selected {
                    self.eq_draft = None;
                    let gains = g.unwrap_or(self.custom_eq);
                    if gains == current {
                        self.act(Action::SetAudioMode(AudioMode::Equalizer));
                    } else {
                        self.act(Action::SetEqualizer(gains));
                    }
                }
                cx += w + 8.0;
            }
            cy += 44.0;
        }
        y = pr.bottom() + GAP;

        // Vertical sliders joined by the curve, as in Smart Control's EQ screen.
        let editor = Rect::from_min_size(pos2(x0, y), vec2(cw, 470.0));
        card(p, editor);
        let n = shown.len();
        let col_w = inner / n as f32;
        let graph = Rect::from_min_max(pos2(editor.left() + PAD, editor.top() + PAD + 70.0), pos2(editor.right() - PAD, editor.bottom() - PAD - 84.0));
        let ys = |g: i8| graph.center().y - g as f32 / 60.0 * graph.height() / 2.0;
        let xs = |i: usize| graph.left() + col_w * (i as f32 + 0.5);
        // Band headers.
        for (i, g) in shown.iter().enumerate() {
            let hz = presets::BANDS_HZ[i];
            let label = if hz >= 1000 { format!("{}k", hz / 1000) } else { hz.to_string() };
            fit_text(p, pos2(xs(i), editor.top() + PAD + 6.0), Align2::CENTER_TOP, &label, theme::regular(12.5), col_w - 8.0, pl.text_dim);
            let db = *g as f32 / 10.0;
            let v = if *g > 0 { format!("+{db:.1}dB") } else if *g < 0 { format!("{db:.1}dB") } else { "0".to_string() };
            fit_text(p, pos2(xs(i), editor.top() + PAD + 26.0), Align2::CENTER_TOP, &v, theme::medium(13.0), col_w - 8.0, if *g != 0 { pl.accent } else { pl.text });
        }
        // Tracks and the zero line.
        p.hline(graph.left()..=graph.right(), graph.center().y, Stroke::new(1.0, pl.stroke.gamma_multiply(0.7)));
        for i in 0..n {
            p.line_segment([pos2(xs(i), graph.top()), pos2(xs(i), graph.bottom())], Stroke::new(2.0, pl.stroke));
        }
        // Curve through the handles.
        let pts: Vec<Pos2> = (0..n).map(|i| pos2(xs(i), ys(shown[i]))).collect();
        let mut curve = Vec::new();
        for i in 0..n - 1 {
            let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
            let (p1, p2) = (pts[i], pts[i + 1]);
            let p3 = if i + 2 < n { pts[i + 2] } else { pts[i + 1] };
            for k in 0..16 {
                let s = k as f32 / 16.0;
                let (s2, s3) = (s * s, s * s * s);
                let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * ((2.0 * b) + (-a + c) * s + (2.0 * a - 5.0 * b + 4.0 * c - d) * s2 + (-a + 3.0 * b - 3.0 * c + d) * s3);
                curve.push(pos2(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y)));
            }
        }
        curve.push(pts[n - 1]);
        let live = heard || self.eq_draft.is_some();
        p.add(Shape::line(curve, Stroke::new(3.0, if live { pl.accent } else { pl.text_faint })));
        // Handles.
        let mut new_gains = shown;
        let mut changed = false;
        for i in 0..n {
            let column = Rect::from_min_max(pos2(xs(i) - col_w / 2.0 + 4.0, graph.top() - 16.0), pos2(xs(i) + col_w / 2.0 - 4.0, graph.bottom() + 16.0));
            let resp = ui.interact(column, Id::unique(("eq-band", i)), if ready { Sense::click_and_drag() } else { Sense::hover() });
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
            eq_handle(p, pts[i], active, live && shown[i] != 0);
        }
        // Bass / Mid / Treble under the sliders.
        let ly = graph.bottom() + 30.0;
        fit_text(p, pos2((xs(0) + xs(1)) / 2.0, ly), Align2::CENTER_CENTER, t(T::BandBass), theme::regular(13.0), col_w * 2.0, pl.text_dim);
        fit_text(p, pos2(xs(2), ly), Align2::CENTER_CENTER, t(T::BandMid), theme::regular(13.0), col_w, pl.text_dim);
        fit_text(p, pos2((xs(3) + xs(4)) / 2.0, ly), Align2::CENTER_CENTER, t(T::BandTreble), theme::regular(13.0), col_w * 2.0, pl.text_dim);
        paragraph(p, pos2(editor.left() + PAD, editor.bottom() - PAD - 22.0), inner, t(T::CustomHint), theme::regular(12.5), pl.text_faint);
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
        editor.bottom()
    }

    // ---------------------------------------------------------------------------------
    // settings
    // ---------------------------------------------------------------------------------

    /// A card of switch rows with a heading. Returns the card and the y after the rows.
    #[allow(clippy::too_many_arguments)]
    fn toggles_card(&mut self, ui: &Ui, p: &Painter, x0: f32, cw: f32, y: f32, title: &str, rows: &[ToggleRow], ready: bool, extra_h: f32) -> (Rect, f32) {
        let inner = cw - 2.0 * PAD;
        let rows_h: f32 = rows.iter().map(|(_, _, d, _, _, _)| Self::row_height(p, inner, t(*d))).sum();
        let r = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 30.0 + rows_h + extra_h + PAD - 12.0));
        card(p, r);
        fit_text(p, pos2(r.left() + PAD, r.top() + PAD), Align2::LEFT_TOP, title, theme::semibold(16.0), inner, pal().text);
        let mut ry = r.top() + PAD + 30.0;
        for (i, (icon, title, desc, value, enabled, make)) in rows.iter().enumerate() {
            if i > 0 {
                widgets::divider(p, r.left() + PAD + 34.0, r.right() - PAD, ry);
            }
            ry += self.toggle_row(ui, p, r.left() + PAD, ry, inner, *icon, t(*title), t(*desc), *value, ready && *enabled, *make);
        }
        (r, ry)
    }

    /// Height of a [`Self::choice_row`].
    fn choice_height(p: &Painter, w: f32, labels: usize, desc: &str) -> f32 {
        let seg_w = (labels as f32 * 70.0).min(w * 0.55);
        (44.0 + paragraph_height(p, w - seg_w - 50.0, desc, theme::regular(13.0)) + 12.0).max(64.0)
    }

    /// A row with an icon, a title, a description under it and a segmented control on the
    /// right. Returns the row height and the index picked.
    #[allow(clippy::too_many_arguments)]
    fn choice_row(&mut self, ui: &Ui, p: &Painter, x: f32, y: f32, w: f32, icon: Icon, title: &str, desc: &str, labels: &[&str], selected: usize, id: &str) -> (f32, Option<usize>) {
        let pl = pal();
        icon(p, pos2(x + 10.0, y + 24.0), 20.0, pl.text);
        let seg_w = (labels.len() as f32 * 70.0).min(w * 0.55);
        fit_text(p, pos2(x + 34.0, y + 14.0), Align2::LEFT_TOP, title, theme::medium(15.0), w - seg_w - 50.0, pl.text);
        let dh = paragraph(p, pos2(x + 34.0, y + 37.0), w - seg_w - 50.0, desc, theme::regular(13.0), pl.text_dim);
        let h = (44.0 + dh + 12.0).max(64.0);
        let seg = Rect::from_min_size(pos2(x + w - seg_w, y + h / 2.0 - 17.0), vec2(seg_w, 34.0));
        let out = widgets::segmented(ui, p, seg, labels, selected, id);
        (h, out)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn page_settings(&mut self, ui: &Ui, p: &Painter, x0: f32, cw: f32, top: f32, snap: &Snapshot, now: f64) -> f32 {
        let pl = pal();
        let st = &snap.state;
        let ready = snap.phase == Phase::Ready;
        let inner = cw - 2.0 * PAD;
        let mut y = self.status_card(ui, p, x0, cw, top, snap, now);
        let dash = |o: Option<String>| o.unwrap_or_else(|| "—".into());

        // Wearing: sensor, Smart Pause, touch, auto power off.
        let sensor = st.on_head_detection != Some(false);
        let wear_rows: [ToggleRow; 3] = [
            (art::icon_sensor, T::OnHead, T::OnHeadDesc, st.on_head_detection, true, Action::SetOnHeadDetection),
            (art::icon_pause, T::SmartPause, T::SmartPauseDesc, st.smart_pause, sensor, Action::SetSmartPause),
            (art::icon_touch, T::TouchControls, T::TouchDesc, st.touch_enabled, true, Action::SetTouchControls),
        ];
        let off_h = Self::choice_height(p, inner, 4, t(T::AutoOffDesc));
        let (r, ry) = self.toggles_card(ui, p, x0, cw, y, t(T::SecWearing), &wear_rows, ready, off_h);
        widgets::divider(p, r.left() + PAD + 34.0, r.right() - PAD, ry);
        let options = [0u16, 900, 1800, 3600];
        let selected = st.auto_off.and_then(|s| options.iter().position(|o| *o == s)).unwrap_or(usize::MAX);
        let (_, pick) = self.choice_row(ui, p, r.left() + PAD, ry, inner, art::icon_power, t(T::AutoOff), t(T::AutoOffDesc), &[t(T::Never), t(T::Min15), t(T::Min30), t(T::Hour1)], selected, "auto-off");
        if let Some(i) = pick
            && ready
            && i != selected
        {
            self.act(Action::SetAutoOff(options[i]));
        }
        y = r.bottom() + GAP;

        // Calls.
        let call_rows: [ToggleRow; 2] = [
            (art::icon_answer, T::AutoAnswer, T::AutoAnswerDesc, st.auto_answer, true, Action::SetAutoAnswer),
            (art::icon_comfort, T::ComfortCall, T::ComfortCallDesc, st.comfort_call, true, Action::SetComfortCall),
        ];
        let side_h = Self::choice_height(p, inner, 5, t(T::SidetoneDesc));
        let (r, ry) = self.toggles_card(ui, p, x0, cw, y, t(T::SecCalls), &call_rows, ready, side_h);
        widgets::divider(p, r.left() + PAD + 34.0, r.right() - PAD, ry);
        let selected = st.sidetone.map(|s| s.min(4) as usize).unwrap_or(usize::MAX);
        let (_, pick) = self.choice_row(ui, p, r.left() + PAD, ry, inner, art::icon_mic, t(T::Sidetone), t(T::SidetoneDesc), &[t(T::OffShort), "1", "2", "3", "4"], selected, "sidetone");
        if let Some(i) = pick
            && ready
            && i != selected
        {
            self.act(Action::SetSidetone(i as u8));
        }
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
            (t(T::Address), snap.target.as_ref().map(|t| t.address.replace('-', ":").to_uppercase())),
        ];
        let n = rows.len();
        let dev = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 30.0 + n as f32 * 46.0 + 18.0 + 36.0 + PAD));
        card(p, dev);
        art::icon_headphones(p, pos2(dev.left() + PAD + 10.0, dev.top() + PAD + 10.0), 20.0, pl.text);
        fit_text(p, pos2(dev.left() + PAD + 34.0, dev.top() + PAD), Align2::LEFT_TOP, t(T::SecDevice), theme::semibold(16.0), inner, pl.text);
        let mut ry = dev.top() + PAD + 30.0;
        for (i, (label, value)) in rows.into_iter().enumerate() {
            widgets::info_row(p, Rect::from_min_size(pos2(dev.left() + PAD, ry), vec2(inner, 46.0)), label, &dash(value));
            ry += 46.0;
            if i + 1 < n {
                widgets::divider(p, dev.left() + PAD, dev.right() - PAD, ry);
            }
        }
        let by = dev.bottom() - PAD - 36.0;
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
            if widgets::button(ui, p, Rect::from_min_size(pos2(bx, by), vec2(w, 36.0)), label, kind, true) {
                match action {
                    0 => self.act(Action::Refresh),
                    1 => self.modal = Modal::Log,
                    _ => self.disconnect(),
                }
            }
            bx += w + 10.0;
        }
        y = dev.bottom() + GAP;

        // App.
        let app = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 30.0 + 56.0 + 56.0 + PAD - 10.0));
        card(p, app);
        fit_text(p, pos2(app.left() + PAD, app.top() + PAD), Align2::LEFT_TOP, t(T::SecApp), theme::semibold(16.0), inner, pl.text);
        let lang_row = Rect::from_min_size(pos2(app.left() + PAD, app.top() + PAD + 30.0), vec2(inner, 56.0));
        let resp = widgets::hit(ui, lang_row, "lang-row", true);
        if resp.hovered() {
            p.rect_filled(lang_row.expand2(vec2(8.0, 0.0)), CornerRadius::same(6), pl.surface_hi);
        }
        art::icon_globe(p, pos2(lang_row.left() + 10.0, lang_row.center().y), 20.0, pl.text);
        let value = match self.lang_pref {
            Some(l) => l.native_name().to_string(),
            None => format!("{} · {}", t(T::SystemLanguage), Lang::system().native_name()),
        };
        widgets::info_row(p, Rect::from_min_max(pos2(lang_row.left() + 34.0, lang_row.top()), pos2(lang_row.right() - 22.0, lang_row.bottom())), t(T::Language), &value);
        chevron(p, pos2(lang_row.right() - 4.0, lang_row.center().y));
        if resp.clicked() {
            self.modal = Modal::Language;
        }
        widgets::divider(p, app.left() + PAD + 34.0, app.right() - PAD, lang_row.bottom());
        let ar = Rect::from_min_size(pos2(app.left() + PAD, lang_row.bottom()), vec2(inner, 56.0));
        art::icon_appearance(p, pos2(ar.left() + 10.0, ar.center().y), 20.0, pl.text);
        fit_text(p, pos2(ar.left() + 34.0, ar.center().y), Align2::LEFT_CENTER, t(T::Appearance), theme::regular(14.0), inner * 0.4, pl.text_dim);
        let seg_w = 280.0f32.min(inner * 0.6);
        let seg = Rect::from_min_size(pos2(ar.right() - seg_w, ar.center().y - 17.0), vec2(seg_w, 34.0));
        let selected = match self.theme_pref {
            ThemePref::System => 0,
            ThemePref::Light => 1,
            ThemePref::Dark => 2,
        };
        if let Some(i) = widgets::segmented(ui, p, seg, &[t(T::ThemeSystem), t(T::ThemeLight), t(T::ThemeDark)], selected, "theme") {
            self.theme_pref = [ThemePref::System, ThemePref::Light, ThemePref::Dark][i];
        }
        y = app.bottom() + GAP;

        // About.
        let texts = [t(T::Disclaimer), t(T::Credits), t(T::Trademarks)];
        let texts_h: f32 = texts.iter().map(|s| paragraph_height(p, inner, s, theme::regular(13.0)) + 10.0).sum();
        let about = Rect::from_min_size(pos2(x0, y), vec2(cw, PAD + 30.0 + 30.0 + texts_h + PAD - 10.0));
        card(p, about);
        art::icon_info(p, pos2(about.left() + PAD + 10.0, about.top() + PAD + 10.0), 20.0, pl.text);
        fit_text(p, pos2(about.left() + PAD + 34.0, about.top() + PAD), Align2::LEFT_TOP, t(T::SecAbout), theme::semibold(16.0), inner, pl.text);
        let mut ay = about.top() + PAD + 34.0;
        fit_text(p, pos2(about.left() + PAD, ay), Align2::LEFT_TOP, &format!("{} · {} {}", super::app::APP_NAME, t(T::Version), env!("CARGO_PKG_VERSION")), theme::medium(14.0), inner, pl.text);
        ay += 28.0;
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
