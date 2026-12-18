//! Control protocol of the Sennheiser MOMENTUM 4 Wireless: Qualcomm GAIA v3 packets over
//! RFCOMM, with Sennheiser's vendor features (vendor ID `0x0495`).
//!
//! Command numbers come from community reverse engineering, checked on a real
//! MOMENTUM 4 (firmware 3.38.3); see the README for the sources.

pub mod cmd;
mod frame;
pub mod presets;
mod state;

pub use frame::{Kind, Packet, Reassembler, VENDOR_QTIL, VENDOR_SENNHEISER};
pub use state::{AntiWind, AudioMode, Charge, DeviceState, NoiseMode, codec_name, request};
