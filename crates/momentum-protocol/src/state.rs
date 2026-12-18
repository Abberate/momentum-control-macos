//! What the app knows about the headphones, updated from responses and notifications,
//! and the requests that read or change it.

use crate::cmd;
use crate::frame::{Kind, Packet, VENDOR_QTIL, VENDOR_SENNHEISER};

/// Noise control as the official app presents it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseMode {
    /// The headphones balance cancelling and transparency themselves.
    Adaptive,
    /// Fixed balance set by the slider (0 = most cancelling, 100 = most transparency).
    Custom,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiWind {
    Off,
    Max,
    Auto,
}

impl AntiWind {
    pub const ALL: [AntiWind; 3] = [AntiWind::Off, AntiWind::Max, AntiWind::Auto];

    fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Off),
            1 => Some(Self::Max),
            2 => Some(Self::Auto),
            _ => None,
        }
    }

    fn byte(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Max => 1,
            Self::Auto => 2,
        }
    }
}

/// Sound processing: the 5-band equalizer is only heard in `Equalizer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioMode {
    Neutral,
    Equalizer,
    Podcast,
}

impl AudioMode {
    pub const ALL: [AudioMode; 3] = [AudioMode::Neutral, AudioMode::Equalizer, AudioMode::Podcast];

    fn from_u16(v: u16) -> Option<Self> {
        match v {
            0 => Some(Self::Neutral),
            1 => Some(Self::Equalizer),
            2 => Some(Self::Podcast),
            _ => None,
        }
    }

    fn value(self) -> u16 {
        match self {
            Self::Neutral => 0,
            Self::Equalizer => 1,
            Self::Podcast => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    Discharging,
    Charging,
    Full,
}

/// Audio codec names (`0x0800`).
pub fn codec_name(c: u8) -> Option<&'static str> {
    Some(match c {
        0 => "SBC",
        1 => "AAC",
        2 => "aptX",
        3 => "aptX Low Latency",
        5 => "aptX HD",
        8 => "aptX Adaptive",
        9 => "aptX Lossless",
        10 => "LC3",
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DeviceState {
    pub battery: Option<u8>,
    pub charge: Option<Charge>,
    pub anc_on: Option<bool>,
    pub adaptive: Option<bool>,
    pub anti_wind: Option<AntiWind>,
    /// 0 = strongest cancelling … 100 = strongest transparency.
    pub transparency: Option<u8>,
    pub eq_bands: [Option<i8>; 5],
    /// Allowed gain range in tenths of a dB (±60 on the MOMENTUM 4).
    pub eq_range: (i8, i8),
    pub bass_boost: Option<bool>,
    pub audio_mode: Option<AudioMode>,
    /// Hearing your own voice in calls, 0 (off) to 4.
    pub sidetone: Option<u8>,
    pub comfort_call: Option<bool>,
    pub smart_pause: Option<bool>,
    pub auto_answer: Option<bool>,
    pub on_head_detection: Option<bool>,
    /// Seconds; 0 = never.
    pub auto_off: Option<u16>,
    pub touch_enabled: Option<bool>,
    pub codec: Option<u8>,
    pub sample_rate: Option<u32>,
    pub firmware: Option<String>,
    pub model: Option<String>,
    pub variant: Option<String>,
    pub serial: Option<String>,
}

impl DeviceState {
    pub fn new() -> Self {
        Self {
            eq_range: (-60, 60),
            ..Default::default()
        }
    }

    pub fn noise_mode(&self) -> Option<NoiseMode> {
        match (self.anc_on?, self.adaptive) {
            (false, _) => Some(NoiseMode::Off),
            (true, Some(true)) => Some(NoiseMode::Adaptive),
            (true, _) => Some(NoiseMode::Custom),
        }
    }

    pub fn eq_gains(&self) -> [i8; 5] {
        self.eq_bands.map(|b| b.unwrap_or(0))
    }

    /// Enough is known to show the controls.
    pub fn ready(&self) -> bool {
        self.battery.is_some() && self.anc_on.is_some()
    }

    /// Applies a response or notification. `request` is the command it answers, when
    /// known (the equalizer band answer carries no band number). Returns whether anything
    /// changed.
    pub fn apply(&mut self, p: &Packet, request: Option<&Packet>) -> bool {
        if !matches!(p.kind(), Kind::Response | Kind::Notification) {
            return false;
        }
        let before = self.clone();
        let b = &p.payload;
        let byte = |i: usize| b.get(i).copied();
        let flag = |i: usize| b.get(i).map(|v| *v != 0);
        let text = || {
            let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
            String::from_utf8_lossy(&b[..end]).trim().to_string()
        };
        if p.vendor == VENDOR_QTIL {
            match p.base() {
                cmd::QTIL_SERIAL if !b.is_empty() => self.serial = Some(text()),
                cmd::QTIL_VARIANT if !b.is_empty() => self.variant = Some(text()),
                _ => {}
            }
            return *self != before;
        }
        if p.vendor != VENDOR_SENNHEISER {
            return false;
        }
        match p.base() {
            cmd::BATTERY_GET => {
                if let Some(v) = byte(0) {
                    self.battery = (v <= 100).then_some(v);
                }
            }
            cmd::CHARGING_GET if !b.is_empty() => {
                self.charge = Some(if b.contains(&1) {
                    Charge::Charging
                } else if b.contains(&2) {
                    Charge::Full
                } else {
                    Charge::Discharging
                });
            }
            cmd::ANC_GET => self.anc_on = flag(0).or(self.anc_on),
            cmd::TRANSPARENCY_GET => {
                if let Some(v) = byte(0) {
                    self.transparency = Some(v.min(100));
                }
            }
            cmd::ANC_PAIRS_GET | cmd::ANC_PAIR_SET => {
                for pair in b.as_chunks::<2>().0 {
                    match pair[0] {
                        cmd::PAIR_ANTI_WIND => {
                            self.anti_wind = AntiWind::from_byte(pair[1]).or(self.anti_wind)
                        }
                        cmd::PAIR_ADAPTIVE => self.adaptive = Some(pair[1] != 0),
                        _ => {}
                    }
                }
            }
            cmd::EQ_CONFIG_GET => {
                if let (Some(lo), Some(hi)) = (byte(1), byte(2)) {
                    let (lo, hi) = (lo as i8, hi as i8);
                    if lo < 0 && hi > 0 {
                        self.eq_range = (lo, hi);
                    }
                }
            }
            cmd::EQ_BAND_GET | cmd::EQ_BAND_SET => {
                // Notifications carry [band, gain]; a get response only the gain.
                let (band, gain) = match b.as_slice() {
                    [band, gain] => (Some(*band), Some(*gain)),
                    [gain] => (request.and_then(|r| r.payload.first().copied()), Some(*gain)),
                    _ => (None, None),
                };
                if let (Some(band), Some(gain)) = (band, gain)
                    && (band as usize) < self.eq_bands.len()
                {
                    self.eq_bands[band as usize] = Some(gain as i8);
                }
            }
            cmd::BASS_BOOST_GET => self.bass_boost = flag(0).or(self.bass_boost),
            cmd::AUDIO_MODE_GET => {
                let v = match b.as_slice() {
                    [hi, lo] => Some(u16::from_be_bytes([*hi, *lo])),
                    [v] => Some(*v as u16),
                    _ => None,
                };
                if let Some(m) = v.and_then(AudioMode::from_u16) {
                    self.audio_mode = Some(m);
                }
            }
            cmd::SIDETONE_GET => self.sidetone = byte(0).or(self.sidetone),
            cmd::COMFORT_CALL_GET => self.comfort_call = flag(0).or(self.comfort_call),
            cmd::SMART_PAUSE_GET => self.smart_pause = flag(0).or(self.smart_pause),
            cmd::AUTO_ANSWER_GET => self.auto_answer = flag(0).or(self.auto_answer),
            cmd::ON_HEAD_GET => self.on_head_detection = flag(0).or(self.on_head_detection),
            cmd::AUTO_OFF_GET => {
                if let [_, hi, lo] = b.as_slice() {
                    self.auto_off = Some(u16::from_be_bytes([*hi, *lo]));
                }
            }
            cmd::TOUCH_LOCK_GET => {
                if let Some(v) = byte(0) {
                    self.touch_enabled = Some(v == 0);
                }
            }
            cmd::CODEC_GET => self.codec = byte(0).or(self.codec),
            cmd::SAMPLE_RATE_GET => {
                if let [a, b2, c, d] = b.as_slice() {
                    let hz = u32::from_be_bytes([*a, *b2, *c, *d]);
                    self.sample_rate = (hz > 0).then_some(hz);
                }
            }
            cmd::FIRMWARE_GET => {
                if let [a, b2, c, d, e, f] = b.as_slice() {
                    let v = |h: u8, l: u8| u16::from_be_bytes([h, l]);
                    self.firmware = Some(format!("{}.{}.{}", v(*a, *b2), v(*c, *d), v(*e, *f)));
                }
            }
            cmd::MODEL_GET if !b.is_empty() => self.model = Some(text()),
            _ => {}
        }
        *self != before
    }
}

/// Requests: reads and the writes the official app sends.
pub mod request {
    use super::{AntiWind, AudioMode, NoiseMode};
    use crate::cmd;
    use crate::frame::{Packet, VENDOR_QTIL, VENDOR_SENNHEISER};

    fn s(command: u16, payload: &[u8]) -> Packet {
        Packet::command(VENDOR_SENNHEISER, command, payload)
    }

    /// Asks for change notifications on the features the app shows.
    pub fn register_notifications() -> Vec<Packet> {
        cmd::NOTIFY_FEATURES
            .iter()
            .map(|f| s(cmd::REGISTER_NOTIFICATIONS, &[*f]))
            .collect()
    }

    /// Everything the app reads after connecting.
    pub fn read_all() -> Vec<Packet> {
        let mut out = vec![
            Packet::command(VENDOR_QTIL, cmd::QTIL_VARIANT, &[]),
            Packet::command(VENDOR_QTIL, cmd::QTIL_SERIAL, &[]),
            s(cmd::MODEL_GET, &[]),
            s(cmd::FIRMWARE_GET, &[]),
            s(cmd::BATTERY_GET, &[]),
            s(cmd::CHARGING_GET, &[]),
            s(cmd::ANC_GET, &[]),
            s(cmd::ANC_PAIRS_GET, &[]),
            s(cmd::TRANSPARENCY_GET, &[]),
            s(cmd::EQ_CONFIG_GET, &[]),
        ];
        out.extend((0..5).map(|b| s(cmd::EQ_BAND_GET, &[b])));
        out.extend(read_settings());
        out
    }

    /// Settings the headphones do not push when they change elsewhere (polled).
    pub fn read_settings() -> Vec<Packet> {
        vec![
            s(cmd::BASS_BOOST_GET, &[]),
            s(cmd::AUDIO_MODE_GET, &[]),
            s(cmd::SIDETONE_GET, &[]),
            s(cmd::COMFORT_CALL_GET, &[]),
            s(cmd::SMART_PAUSE_GET, &[]),
            s(cmd::AUTO_ANSWER_GET, &[]),
            s(cmd::ON_HEAD_GET, &[]),
            s(cmd::AUTO_OFF_GET, &[0]),
            s(cmd::TOUCH_LOCK_GET, &[]),
            s(cmd::CODEC_GET, &[]),
            s(cmd::SAMPLE_RATE_GET, &[]),
        ]
    }

    pub fn battery() -> Vec<Packet> {
        vec![s(cmd::BATTERY_GET, &[]), s(cmd::CHARGING_GET, &[])]
    }

    /// The sequences Smart Control sends for each noise mode.
    pub fn noise_mode(m: NoiseMode) -> Vec<Packet> {
        match m {
            NoiseMode::Adaptive => vec![
                s(cmd::ANC_SET, &[1]),
                s(cmd::ANC_PAIR_SET, &[cmd::PAIR_ADAPTIVE, 1]),
            ],
            NoiseMode::Custom => vec![
                s(cmd::ANC_PAIR_SET, &[cmd::PAIR_ADAPTIVE, 0]),
                s(cmd::ANC_SET, &[1]),
            ],
            NoiseMode::Off => vec![
                s(cmd::ANC_PAIR_SET, &[cmd::PAIR_ADAPTIVE, 0]),
                s(cmd::ANC_SET, &[0]),
            ],
        }
    }

    pub fn transparency(level: u8) -> Vec<Packet> {
        vec![s(cmd::TRANSPARENCY_SET, &[level.min(100)])]
    }

    pub fn anti_wind(w: AntiWind) -> Vec<Packet> {
        vec![s(cmd::ANC_PAIR_SET, &[cmd::PAIR_ANTI_WIND, w.byte()])]
    }

    pub fn eq_band(band: u8, gain: i8) -> Packet {
        s(cmd::EQ_BAND_SET, &[band, gain as u8])
    }

    pub fn audio_mode(m: AudioMode) -> Vec<Packet> {
        vec![s(cmd::AUDIO_MODE_SET, &m.value().to_be_bytes())]
    }

    pub fn bass_boost(on: bool) -> Vec<Packet> {
        vec![s(cmd::BASS_BOOST_SET, &[u8::from(on)])]
    }

    pub fn sidetone(level: u8) -> Vec<Packet> {
        vec![s(cmd::SIDETONE_SET, &[level.min(4)])]
    }

    pub fn comfort_call(on: bool) -> Vec<Packet> {
        vec![s(cmd::COMFORT_CALL_SET, &[u8::from(on)])]
    }

    pub fn smart_pause(on: bool) -> Vec<Packet> {
        vec![s(cmd::SMART_PAUSE_SET, &[u8::from(on)])]
    }

    pub fn auto_answer(on: bool) -> Vec<Packet> {
        vec![s(cmd::AUTO_ANSWER_SET, &[u8::from(on)])]
    }

    pub fn on_head_detection(on: bool) -> Vec<Packet> {
        vec![s(cmd::ON_HEAD_SET, &[u8::from(on)])]
    }

    pub fn touch_enabled(on: bool) -> Vec<Packet> {
        vec![s(cmd::TOUCH_LOCK_SET, &[u8::from(!on)])]
    }

    /// `seconds`: 0 (never), 900, 1800 or 3600.
    pub fn auto_off(seconds: u16) -> Vec<Packet> {
        let [hi, lo] = seconds.to_be_bytes();
        vec![s(cmd::AUTO_OFF_SET, &[0, hi, lo])]
    }

    /// Read-back after a write, for settings the headphones do not push.
    pub fn read_back(write: &Packet) -> Option<Packet> {
        let get = match write.base() {
            cmd::ON_HEAD_SET => cmd::ON_HEAD_GET,
            cmd::AUTO_OFF_SET => return Some(s(cmd::AUTO_OFF_GET, &[0])),
            cmd::AUDIO_MODE_SET => cmd::AUDIO_MODE_GET,
            cmd::SIDETONE_SET => cmd::SIDETONE_GET,
            cmd::AUTO_ANSWER_SET => cmd::AUTO_ANSWER_GET,
            cmd::SMART_PAUSE_SET => cmd::SMART_PAUSE_GET,
            cmd::COMFORT_CALL_SET => cmd::COMFORT_CALL_GET,
            cmd::BASS_BOOST_SET => cmd::BASS_BOOST_GET,
            cmd::TOUCH_LOCK_SET => cmd::TOUCH_LOCK_GET,
            cmd::TRANSPARENCY_SET => cmd::TRANSPARENCY_GET,
            cmd::ANC_SET => cmd::ANC_GET,
            cmd::ANC_PAIR_SET => cmd::ANC_PAIRS_GET,
            cmd::EQ_BAND_SET => return Some(s(cmd::EQ_BAND_GET, &write.payload[..1])),
            _ => return None,
        };
        Some(s(get, &[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Reassembler;

    /// Answers captured from a MOMENTUM 4 (firmware 3.38.3), in request order.
    const CAPTURE: &[&[u8]] = &[
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x07, 0x03, 0x5a],
        &[0xff, 0x03, 0x00, 0x02, 0x04, 0x95, 0x07, 0x02, 0x00, 0x00],
        &[0xff, 0x03, 0x00, 0x06, 0x04, 0x95, 0x1b, 0x01, 0x01, 0x02, 0x02, 0x00, 0x03, 0x00],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x1b, 0x05, 0x01],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x1b, 0x03, 0x00],
        &[0xff, 0x03, 0x00, 0x05, 0x04, 0x95, 0x11, 0x00, 0x05, 0xc4, 0x3c, 0x00, 0x00],
        &[0xff, 0x03, 0x00, 0x02, 0x04, 0x95, 0x09, 0x04, 0x00, 0x00],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x11, 0x09, 0x00],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x09, 0x06, 0x02],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x09, 0x15, 0x01],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x09, 0x0d, 0x01],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x09, 0x0b, 0x01],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x05, 0x01, 0x01],
        &[0xff, 0x03, 0x00, 0x03, 0x04, 0x95, 0x07, 0x01, 0x00, 0x03, 0x84],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x09, 0x00, 0x01],
        &[0xff, 0x03, 0x00, 0x06, 0x04, 0x95, 0x13, 0x01, 0x00, 0x03, 0x00, 0x26, 0x00, 0x03],
        &[0xff, 0x03, 0x00, 0x0d, 0x04, 0x95, 0x13, 0x06, b'M', b'4', b'A', b'E', b'B', b'T', b' ',
          b'B', b'l', b'a', b'c', b'k', 0x00],
        &[0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x17, 0x07, 0x00],
        &[0xff, 0x03, 0x00, 0x04, 0x04, 0x95, 0x09, 0x1a, 0x00, 0x00, 0xac, 0x44],
        &[0xff, 0x03, 0x00, 0x0a, 0x00, 0x1d, 0x01, 0x04, b'M', b'O', b'M', b'E', b'N', b'T', b'U',
          b'M', b' ', b'4'],
    ];

    #[test]
    fn reads_a_real_capture() {
        let mut st = DeviceState::new();
        let mut r = Reassembler::new();
        for bytes in CAPTURE {
            for p in r.push(bytes) {
                st.apply(&p, None);
            }
        }
        assert_eq!(st.battery, Some(90));
        assert_eq!(st.charge, Some(Charge::Discharging));
        assert_eq!(st.noise_mode(), Some(NoiseMode::Custom));
        assert_eq!(st.anti_wind, Some(AntiWind::Auto));
        assert_eq!(st.transparency, Some(0));
        assert_eq!(st.eq_range, (-60, 60));
        assert_eq!(st.audio_mode, Some(AudioMode::Neutral));
        assert_eq!(st.bass_boost, Some(false));
        assert_eq!(st.sidetone, Some(2));
        assert_eq!(st.comfort_call, Some(true));
        assert_eq!(st.smart_pause, Some(true));
        assert_eq!(st.auto_answer, Some(true));
        assert_eq!(st.on_head_detection, Some(true));
        assert_eq!(st.auto_off, Some(900));
        assert_eq!(st.codec.and_then(codec_name), Some("AAC"));
        assert_eq!(st.firmware.as_deref(), Some("3.38.3"));
        assert_eq!(st.model.as_deref(), Some("M4AEBT Black"));
        assert_eq!(st.touch_enabled, Some(true));
        assert_eq!(st.sample_rate, Some(44_100));
        assert_eq!(st.variant.as_deref(), Some("MOMENTUM 4"));
        assert!(st.ready());
    }

    #[test]
    fn band_answers_and_notifications() {
        let mut st = DeviceState::new();
        let req = request::eq_band(3, 0);
        let get = request::read_back(&req).expect("read back");
        assert_eq!(get.encode(), [0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x10, 0x02, 0x03]);
        let answer = Packet { vendor: VENDOR_SENNHEISER, command: 0x1102, payload: vec![0xE2] };
        assert!(st.apply(&answer, Some(&get)));
        assert_eq!(st.eq_bands[3], Some(-30));
        let push = Packet { vendor: VENDOR_SENNHEISER, command: 0x1082, payload: vec![1, 20] };
        assert!(st.apply(&push, None));
        assert_eq!(st.eq_gains(), [0, 20, 0, -30, 0]);
        // Adaptive on through a pair notification.
        let pair = Packet { vendor: VENDOR_SENNHEISER, command: 0x1A81, payload: vec![3, 1] };
        st.anc_on = Some(true);
        assert!(st.apply(&pair, None));
        assert_eq!(st.noise_mode(), Some(NoiseMode::Adaptive));
    }

    #[test]
    fn write_sequences() {
        let bytes: Vec<Vec<u8>> = request::noise_mode(NoiseMode::Off).iter().map(Packet::encode).collect();
        assert_eq!(bytes[0], [0xff, 0x03, 0x00, 0x02, 0x04, 0x95, 0x1a, 0x00, 0x03, 0x00]);
        assert_eq!(bytes[1], [0xff, 0x03, 0x00, 0x01, 0x04, 0x95, 0x1a, 0x04, 0x00]);
        let off = request::auto_off(1800);
        assert_eq!(off[0].payload, [0x00, 0x07, 0x08]);
        assert_eq!(request::touch_enabled(true)[0].payload, [0]);
        assert_eq!(request::audio_mode(AudioMode::Equalizer)[0].payload, [0, 1]);
    }
}
