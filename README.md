# MOMENTUM Control for macOS (unofficial) — v1.0.2

A native macOS companion for the **Sennheiser MOMENTUM 4 Wireless**. Its design follows Sennheiser's own Smart Control app (light grey ground and white cards, Sennheiser blue, line icons, the noise control wave, a vertical-slider equalizer), redrawn for the Mac. Written in Rust (egui), it talks to the headphones directly over Bluetooth.

> **Unofficial, non-certified app.** Not made, affiliated with, endorsed or certified by Sennheiser or Sonova. "Sennheiser" and "MOMENTUM" are trademarks of Sennheiser electronic SE & Co. KG. Use at your own risk.

| My headphones | Equalizer | Settings |
|---|---|---|
| ![](docs/screenshots/controls-light.png) | ![](docs/screenshots/sound-dark.png) | ![](docs/screenshots/settings-light.png) |

| Dark mode | Menu bar panel |
|---|---|
| ![](docs/screenshots/controls-dark.png) | ![](docs/screenshots/menu-panel-dark.png) |

## Features

* **Battery**: level, charging state and an estimate of the listening time left.
* **Noise control**: *Adaptive*, *Custom* (a slider from full noise cancelling to full transparency) or *Off*, plus wind reduction (off, maximum, auto). The app follows changes made on the headphones or the phone.
* **Sound**: *Neutral*, *Equalizer* or *Podcast* mode; a 5-band curve (63 Hz–8 kHz, ±6 dB) you drag point by point, presets, and Bass Boost.
* **Headphone settings**: on-head detection, Smart Pause, touch controls, auto power off, auto-answer calls, Comfort Call and sidetone.
* **Details**: model, firmware, audio codec and sample rate, serial number, Bluetooth address, connection log.
* **Menu bar**: closing the window keeps the app running in the menu bar. Its icon opens a panel with the battery gauge, noise control tiles and Bass Boost. *Open* brings the window back; *Quit* or ⌘Q quits cleanly.
* **Languages**: English, French, Spanish, German and Italian (follows macOS by default). **Appearance**: System, Light or Dark.

## Compatibility

**macOS 11 Big Sur or later**, Apple Silicon and Intel (universal binary). Tested with a MOMENTUM 4 Wireless on firmware 3.38.3. Other Sennheiser headphones built on the same Qualcomm platform (ACCENTUM, MOMENTUM True Wireless 4) use related commands but are not supported yet.

## Install

Download `MOMENTUM-Control-1.0.2.dmg`, open it and drag *MOMENTUM Control* onto *Applications*. The app is not signed by an identified Apple developer: on first launch, use *System Settings > Privacy & Security > Open Anyway*. Allow Bluetooth access when asked.

Connect the headphones to the Mac as an audio device first (System Settings > Bluetooth), then pick them in the app. The headphones accept two control apps at a time; if the app keeps waiting, close Smart Control on your phone.

## How it works

The MOMENTUM 4 speaks Qualcomm **GAIA v3** over an RFCOMM channel (service `a2129ff3-081b-4c45-8afe-469d9c4842ec`). Almost every setting lives under Sennheiser's vendor ID `0x0495`. The app registers for change notifications, reads every setting, sends one request at a time, and reads back the settings the headphones don't push. Commands that could reset or unpair the headphones are never sent.

```
crates/
  momentum-protocol/  GAIA framing, command table, device state, requests (tested on captures)
  momentum-bt/        macOS IOBluetooth RFCOMM transport
  momentum-control/       the egui app, its session engine and the menu bar panel
packaging/            Info.plist, icon, read-me shipped in the installer
scripts/              bundle.sh, make_dmg.sh, dmg_layout.py
```

```sh
cargo run -p momentum-control -- --demo          # try the UI without headphones
cargo test --workspace
scripts/make_dmg.sh                          # dist/MOMENTUM-Control-<version>.dmg (universal)
cargo run -p momentum-bt --example probe     # list paired devices and their RFCOMM services
```

## Credits

The command numbers come from the community's reverse engineering of the MOMENTUM 4, checked again on real hardware for this app: [hushd](https://github.com/glaucomaa/hushd) (MIT), [momentumctl](https://github.com/gjabell/momentumctl) (MIT), [omarchy-momentum4](https://github.com/DanSmith888/omarchy-momentum4) (MIT), [sennheiser-control](https://github.com/xndbogdan/sennheiser-control) and [Gadgetbridge](https://codeberg.org/Freeyourgadget/Gadgetbridge). No code was copied from them.

## Licence

GPL-3.0-or-later. Inter font (Rasmus Andersson): SIL Open Font License 1.1.
