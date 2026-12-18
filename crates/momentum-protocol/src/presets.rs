//! Equalizer presets offered by the app (gains in tenths of a dB, 5 bands: 63 Hz, 250 Hz,
//! 1 kHz, 4 kHz, 8 kHz). The headphones only store the five gains.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub key: &'static str,
    pub gains: [i8; 5],
}

pub const BANDS_HZ: [u32; 5] = [63, 250, 1000, 4000, 8000];

pub const ALL: [Preset; 6] = [
    Preset { key: "flat", gains: [0, 0, 0, 0, 0] },
    Preset { key: "bass", gains: [50, 30, 0, 0, 0] },
    Preset { key: "warm", gains: [30, 20, 0, -10, -20] },
    Preset { key: "vocal", gains: [-20, 0, 30, 20, 0] },
    Preset { key: "bright", gains: [0, 0, 0, 30, 50] },
    Preset { key: "vshape", gains: [40, 10, -20, 20, 40] },
];

/// The preset whose curve is exactly `gains`.
pub fn matching(gains: &[i8; 5]) -> Option<&'static Preset> {
    ALL.iter().find(|p| p.gains == *gains)
}
