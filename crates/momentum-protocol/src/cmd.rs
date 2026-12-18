//! Command numbers (request form; responses add `0x0100`, notifications `0x0080`).

// Qualcomm vendor (0x001D), core feature.
pub const QTIL_API_VERSION: u16 = 0x0000;
pub const QTIL_SERIAL: u16 = 0x0003;
pub const QTIL_VARIANT: u16 = 0x0004;

// Sennheiser vendor (0x0495). Feature numbers: 2 device, 3 battery, 4 generic audio,
// 8 user EQ, 9 versions, 11 MMI (touch), 13 noise control.
pub const REGISTER_NOTIFICATIONS: u16 = 0x0007;
/// Features whose changes the headphones push once registered.
pub const NOTIFY_FEATURES: [u8; 6] = [2, 3, 4, 8, 11, 13];

pub const ON_HEAD_SET: u16 = 0x0400;
pub const ON_HEAD_GET: u16 = 0x0401;

pub const AUTO_OFF_SET: u16 = 0x0600;
pub const AUTO_OFF_GET: u16 = 0x0601;
pub const CHARGING_GET: u16 = 0x0602;
pub const BATTERY_GET: u16 = 0x0603;

pub const CODEC_GET: u16 = 0x0800;
pub const AUDIO_MODE_SET: u16 = 0x0803;
pub const AUDIO_MODE_GET: u16 = 0x0804;
pub const SIDETONE_SET: u16 = 0x0805;
pub const SIDETONE_GET: u16 = 0x0806;
pub const AUTO_ANSWER_SET: u16 = 0x080A;
pub const AUTO_ANSWER_GET: u16 = 0x080B;
pub const SMART_PAUSE_SET: u16 = 0x080C;
pub const SMART_PAUSE_GET: u16 = 0x080D;
pub const COMFORT_CALL_SET: u16 = 0x0814;
pub const COMFORT_CALL_GET: u16 = 0x0815;
pub const SAMPLE_RATE_GET: u16 = 0x081A;

pub const EQ_CONFIG_GET: u16 = 0x1000;
pub const EQ_BAND_SET: u16 = 0x1001;
pub const EQ_BAND_GET: u16 = 0x1002;
pub const BASS_BOOST_SET: u16 = 0x1008;
pub const BASS_BOOST_GET: u16 = 0x1009;

pub const FIRMWARE_GET: u16 = 0x1201;
pub const MODEL_GET: u16 = 0x1206;

/// Touch controls; the value is inverted (0 = enabled).
pub const TOUCH_LOCK_SET: u16 = 0x1606;
pub const TOUCH_LOCK_GET: u16 = 0x1607;

/// `[pair, value]`: 1 anti-wind (0 off, 1 max, 2 auto), 2 comfort, 3 adaptive.
pub const ANC_PAIR_SET: u16 = 0x1A00;
pub const ANC_PAIRS_GET: u16 = 0x1A01;
/// 0 = strongest noise cancelling, 100 = strongest transparency.
pub const TRANSPARENCY_SET: u16 = 0x1A02;
pub const TRANSPARENCY_GET: u16 = 0x1A03;
pub const ANC_SET: u16 = 0x1A04;
pub const ANC_GET: u16 = 0x1A05;

pub const PAIR_ANTI_WIND: u8 = 1;
pub const PAIR_COMFORT: u8 = 2;
pub const PAIR_ADAPTIVE: u8 = 3;
