//! Connection engine: runs on its own thread, owns the RFCOMM link and the device
//! state, and publishes a [`Snapshot`] the UI reads every frame.
//!
//! * Opening the link: the GAIA control service (channel found through SDP), after a
//!   short warm-up because IOBluetooth refuses channel opens right after launch.
//! * One request at a time: each waits for its response (or an error packet).
//! * After connecting: register for change notifications, then read every setting.
//! * Writes update the state at once; settings the headphones do not push are read back.
//! * Battery and settings are polled now and then, in case the phone changed them.
//! * Reconnection with back-off while the headphones are connected to the Mac.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};
use momentum_bt::{LinkEvent, Service};
use momentum_protocol::{
    AntiWind, AudioMode, Charge, DeviceState, Kind, NoiseMode, Packet, Reassembler, cmd, presets,
    request,
};

const WARM_UP: Duration = Duration::from_secs(2);
const OPEN_TIMEOUT: Duration = Duration::from_secs(6);
const LOAD_TIMEOUT: Duration = Duration::from_secs(8);
const REPLY_TIMEOUT: Duration = Duration::from_millis(1500);
const WAIT_POLL: Duration = Duration::from_secs(2);
const MAX_BACKOFF: Duration = Duration::from_secs(15);
const BATTERY_POLL: Duration = Duration::from_secs(60);
const SETTINGS_POLL: Duration = Duration::from_secs(30);
const LOG_LINES: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// No device chosen.
    Idle,
    /// Device chosen, but not connected to the Mac (switched off, out of range…).
    Waiting,
    Connecting,
    /// Channel open, reading the settings.
    Loading,
    Ready,
    /// The control channel would not open; other apps most likely hold it.
    Busy,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// A setting was not acknowledged.
    NoAck,
    /// The link dropped while in use.
    Lost,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub phase: Phase,
    pub target: Option<Target>,
    pub state: DeviceState,
    /// Increments with each notice so the UI shows it once.
    pub notice: Option<(u64, Notice)>,
    pub log: Vec<String>,
    pub demo: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SetNoiseMode(NoiseMode),
    SetTransparency(u8),
    SetAntiWind(AntiWind),
    /// The whole curve; only the bands that changed are sent.
    SetEqualizer([i8; 5]),
    SetAudioMode(AudioMode),
    SetBassBoost(bool),
    SetSidetone(u8),
    SetComfortCall(bool),
    SetSmartPause(bool),
    SetAutoAnswer(bool),
    SetOnHeadDetection(bool),
    SetTouchControls(bool),
    SetAutoOff(u16),
    Refresh,
}

enum Msg {
    Connect(Target),
    Disconnect,
    Act(Action),
    Link(u64, LinkEvent),
    Shutdown,
}

#[derive(Clone)]
pub struct SessionHandle {
    tx: Sender<Msg>,
    snap: Arc<Mutex<Snapshot>>,
    /// Receives one message (or disconnects) when the session thread has ended.
    done: Receiver<()>,
}

type Repaint = Arc<dyn Fn() + Send + Sync>;

impl SessionHandle {
    pub fn spawn(repaint: impl Fn() + Send + Sync + 'static) -> Self {
        Self::start(Arc::new(repaint), false)
    }

    /// Simulated MOMENTUM 4 (screenshots, trying the app without headphones).
    pub fn spawn_demo(repaint: impl Fn() + Send + Sync + 'static) -> Self {
        Self::start(Arc::new(repaint), true)
    }

    fn start(repaint: Repaint, demo: bool) -> Self {
        let (tx, rx) = unbounded();
        let snap = Arc::new(Mutex::new(Snapshot {
            phase: Phase::Idle,
            target: None,
            state: DeviceState::new(),
            notice: None,
            log: Vec::new(),
            demo,
        }));
        let engine = Engine::new(snap.clone(), repaint, tx.clone(), demo);
        let (done_tx, done) = crossbeam_channel::bounded(1);
        std::thread::Builder::new()
            .name("momentum-session".into())
            .spawn(move || {
                engine.run(rx);
                let _ = done_tx.send(());
            })
            .expect("session thread");
        Self { tx, snap, done }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snap.lock().map(|s| s.clone()).unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn connect(&self, target: Target) {
        let _ = self.tx.send(Msg::Connect(target));
    }

    pub fn disconnect(&self) {
        let _ = self.tx.send(Msg::Disconnect);
    }

    pub fn act(&self, a: Action) {
        let _ = self.tx.send(Msg::Act(a));
    }

    /// Stops the session thread and waits for it (bounded: the thread may itself be
    /// waiting for the main thread, which is the one calling this).
    pub fn shutdown(&self) {
        let _ = self.tx.send(Msg::Shutdown);
        let _ = self.done.recv_timeout(Duration::from_millis(400));
    }
}

struct Engine {
    snap: Arc<Mutex<Snapshot>>,
    repaint: Repaint,
    tx: Sender<Msg>,
    demo: bool,
    started: Instant,

    target: Option<Target>,
    phase: Phase,
    state: DeviceState,
    link: Option<momentum_bt::Link>,
    generation: u64,
    reasm: Reassembler,

    open_deadline: Option<Instant>,
    load_deadline: Option<Instant>,
    retry_at: Option<Instant>,
    backoff: Duration,
    battery_at: Option<Instant>,
    settings_at: Option<Instant>,

    queue: VecDeque<Packet>,
    inflight: Option<(Packet, Instant)>,
    notice_seq: u64,
    notice: Option<(u64, Notice)>,
    log: VecDeque<String>,
    dirty: bool,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

fn is_write(p: &Packet) -> bool {
    matches!(
        p.base(),
        cmd::ON_HEAD_SET
            | cmd::AUTO_OFF_SET
            | cmd::AUDIO_MODE_SET
            | cmd::SIDETONE_SET
            | cmd::AUTO_ANSWER_SET
            | cmd::SMART_PAUSE_SET
            | cmd::COMFORT_CALL_SET
            | cmd::EQ_BAND_SET
            | cmd::BASS_BOOST_SET
            | cmd::TOUCH_LOCK_SET
            | cmd::ANC_PAIR_SET
            | cmd::TRANSPARENCY_SET
            | cmd::ANC_SET
    ) && p.vendor == momentum_protocol::VENDOR_SENNHEISER
}

impl Engine {
    fn new(snap: Arc<Mutex<Snapshot>>, repaint: Repaint, tx: Sender<Msg>, demo: bool) -> Self {
        Self {
            snap,
            repaint,
            tx,
            demo,
            started: Instant::now(),
            target: None,
            phase: Phase::Idle,
            state: DeviceState::new(),
            link: None,
            generation: 0,
            reasm: Reassembler::new(),
            open_deadline: None,
            load_deadline: None,
            retry_at: None,
            backoff: Duration::from_secs(2),
            battery_at: None,
            settings_at: None,
            queue: VecDeque::new(),
            inflight: None,
            notice_seq: 0,
            notice: None,
            log: VecDeque::new(),
            dirty: true,
        }
    }

    fn run(mut self, rx: Receiver<Msg>) {
        if self.demo {
            self.demo_connect();
        }
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Msg::Shutdown) => {
                    self.close_link();
                    return;
                }
                Ok(m) => self.handle(m),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return,
            }
            self.tick();
            self.publish();
        }
    }

    fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        log::debug!("{line}");
        if self.log.len() == LOG_LINES {
            self.log.pop_front();
        }
        let t = self.started.elapsed().as_secs_f32();
        self.log.push_back(format!("{t:8.2}  {line}"));
        self.dirty = true;
    }

    fn set_phase(&mut self, p: Phase) {
        if self.phase != p {
            self.log(format!("phase {p:?}"));
            self.phase = p;
            self.dirty = true;
        }
    }

    fn notify(&mut self, n: Notice) {
        self.notice_seq += 1;
        self.notice = Some((self.notice_seq, n));
        self.dirty = true;
    }

    fn publish(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        {
            let mut s = self.snap.lock().unwrap_or_else(|e| e.into_inner());
            s.phase = self.phase.clone();
            s.target = self.target.clone();
            s.state = self.state.clone();
            s.notice = self.notice;
            s.log = self.log.iter().cloned().collect();
        }
        (self.repaint)();
    }

    // ---------------------------------------------------------------------------------
    // messages
    // ---------------------------------------------------------------------------------

    fn handle(&mut self, m: Msg) {
        match m {
            Msg::Connect(t) => {
                if self.demo {
                    return;
                }
                self.close_link();
                self.log(format!("connect {} ({})", t.name, t.address));
                self.state = DeviceState::new();
                self.target = Some(t);
                self.backoff = Duration::from_secs(2);
                self.retry_at = Some(Instant::now());
                self.set_phase(Phase::Waiting);
            }
            Msg::Disconnect => {
                if self.demo {
                    return;
                }
                self.close_link();
                self.target = None;
                self.retry_at = None;
                self.state = DeviceState::new();
                self.set_phase(Phase::Idle);
            }
            Msg::Act(a) => self.act(a),
            Msg::Link(generation, ev) if generation == self.generation => self.on_link(ev),
            Msg::Link(..) | Msg::Shutdown => {}
        }
    }

    fn act(&mut self, a: Action) {
        let st = &mut self.state;
        let writes: Vec<Packet> = match a {
            Action::SetNoiseMode(m) => {
                match m {
                    NoiseMode::Adaptive => {
                        st.anc_on = Some(true);
                        st.adaptive = Some(true);
                    }
                    NoiseMode::Custom => {
                        st.anc_on = Some(true);
                        st.adaptive = Some(false);
                    }
                    NoiseMode::Off => {
                        st.anc_on = Some(false);
                        st.adaptive = Some(false);
                    }
                }
                request::noise_mode(m)
            }
            Action::SetTransparency(level) => {
                st.transparency = Some(level.min(100));
                // Only the latest position matters while the slider moves.
                self.queue.retain(|p| p.base() != cmd::TRANSPARENCY_SET);
                request::transparency(level)
            }
            Action::SetAntiWind(w) => {
                st.anti_wind = Some(w);
                request::anti_wind(w)
            }
            Action::SetEqualizer(gains) => {
                let (lo, hi) = st.eq_range;
                let old = st.eq_gains();
                let mut out = Vec::new();
                for (i, g) in gains.iter().enumerate() {
                    let g = (*g).clamp(lo, hi);
                    if st.eq_bands[i] != Some(g) || old[i] != g {
                        st.eq_bands[i] = Some(g);
                        self.queue
                            .retain(|p| !(p.base() == cmd::EQ_BAND_SET && p.payload.first() == Some(&(i as u8))));
                        out.push(request::eq_band(i as u8, g));
                    }
                }
                // The curve is only heard in Equalizer mode.
                if !out.is_empty() && st.audio_mode != Some(AudioMode::Equalizer) {
                    st.audio_mode = Some(AudioMode::Equalizer);
                    out.extend(request::audio_mode(AudioMode::Equalizer));
                }
                out
            }
            Action::SetAudioMode(m) => {
                st.audio_mode = Some(m);
                request::audio_mode(m)
            }
            Action::SetBassBoost(on) => {
                st.bass_boost = Some(on);
                request::bass_boost(on)
            }
            Action::SetSidetone(l) => {
                st.sidetone = Some(l.min(4));
                request::sidetone(l)
            }
            Action::SetComfortCall(on) => {
                st.comfort_call = Some(on);
                request::comfort_call(on)
            }
            Action::SetSmartPause(on) => {
                st.smart_pause = Some(on);
                request::smart_pause(on)
            }
            Action::SetAutoAnswer(on) => {
                st.auto_answer = Some(on);
                request::auto_answer(on)
            }
            Action::SetOnHeadDetection(on) => {
                st.on_head_detection = Some(on);
                request::on_head_detection(on)
            }
            Action::SetTouchControls(on) => {
                st.touch_enabled = Some(on);
                request::touch_enabled(on)
            }
            Action::SetAutoOff(s) => {
                st.auto_off = Some(s);
                request::auto_off(s)
            }
            Action::Refresh => {
                if self.phase == Phase::Ready {
                    self.queue.extend(request::read_all());
                } else if self.target.is_some() && !self.demo {
                    self.close_link();
                    self.backoff = Duration::from_secs(2);
                    self.retry_at = Some(Instant::now());
                    self.set_phase(Phase::Waiting);
                }
                Vec::new()
            }
        };
        self.dirty = true;
        if self.demo || self.phase != Phase::Ready {
            return;
        }
        for w in writes {
            let back = request::read_back(&w);
            self.queue.push_back(w);
            // Read back what the headphones do not push, so the app shows the truth.
            if let Some(r) = back
                && !matches!(r.base(), cmd::TRANSPARENCY_GET | cmd::ANC_GET | cmd::ANC_PAIRS_GET)
            {
                self.queue.retain(|p| *p != r);
                self.queue.push_back(r);
            }
        }
    }

    fn send(&mut self, p: &Packet) {
        let bytes = p.encode();
        self.log(format!("TX {}", hex(&bytes)));
        if let Some(link) = &self.link {
            link.write(bytes);
        }
    }

    // ---------------------------------------------------------------------------------
    // link
    // ---------------------------------------------------------------------------------

    fn open_link(&mut self) {
        let Some(t) = self.target.clone() else { return };
        self.generation += 1;
        let generation = self.generation;
        let tx = self.tx.clone();
        self.reasm = Reassembler::new();
        self.link = Some(momentum_bt::Link::open(
            &t.address,
            Service::Control,
            Box::new(move |ev| {
                let _ = tx.send(Msg::Link(generation, ev));
            }),
        ));
        self.open_deadline = Some(Instant::now() + OPEN_TIMEOUT);
        self.set_phase(Phase::Connecting);
    }

    fn close_link(&mut self) {
        if let Some(link) = self.link.take() {
            link.close();
        }
        self.generation += 1;
        self.open_deadline = None;
        self.load_deadline = None;
        self.queue.clear();
        self.inflight = None;
    }

    fn retry_later(&mut self, phase: Phase) {
        self.close_link();
        self.set_phase(phase);
        self.retry_at = Some(Instant::now() + self.backoff);
        self.backoff = (self.backoff * 2).min(MAX_BACKOFF);
    }

    fn on_link(&mut self, ev: LinkEvent) {
        match ev {
            LinkEvent::Opened { channel } => {
                self.log(format!("channel {channel} open"));
                self.open_deadline = None;
                self.load_deadline = Some(Instant::now() + LOAD_TIMEOUT);
                self.set_phase(Phase::Loading);
                self.queue.clear();
                self.queue.extend(request::register_notifications());
                self.queue.extend(request::read_all());
                let now = Instant::now();
                self.battery_at = Some(now + BATTERY_POLL);
                self.settings_at = Some(now + SETTINGS_POLL);
            }
            LinkEvent::Data(bytes) => {
                self.log(format!("RX {}", hex(&bytes)));
                for p in self.reasm.push(&bytes) {
                    self.on_packet(p);
                }
            }
            LinkEvent::Closed => {
                self.log("channel closed");
                let was_ready = self.phase == Phase::Ready;
                self.link = None;
                if was_ready {
                    self.notify(Notice::Lost);
                }
                self.backoff = Duration::from_secs(2);
                self.retry_later(Phase::Waiting);
            }
            LinkEvent::Failed(msg) => {
                self.log(format!("failed: {msg}"));
                self.link = None;
                let busy = msg.contains("0x38f") || msg.contains("Exclusive") || msg.contains("Busy");
                let phase = if busy { Phase::Busy } else { Phase::Failed(msg) };
                self.retry_later(phase);
            }
        }
    }

    fn on_packet(&mut self, p: Packet) {
        let answers_inflight = self
            .inflight
            .as_ref()
            .is_some_and(|(q, _)| q.vendor == p.vendor && q.base() == p.base())
            && matches!(p.kind(), Kind::Response | Kind::Error);
        let request = if answers_inflight {
            self.inflight.take().map(|(q, _)| q)
        } else {
            None
        };
        if p.kind() == Kind::Error {
            let status = p.payload.first().copied().unwrap_or(0xFF);
            // 0x80: "already set", treated as success by the official app.
            if status != 0x80 {
                self.log(format!("error {:04x} status {status:#04x}", p.base()));
                if request.as_ref().is_some_and(is_write) && self.phase == Phase::Ready {
                    self.notify(Notice::NoAck);
                    if let Some(r) = request.as_ref().and_then(request::read_back) {
                        self.queue.push_back(r);
                    }
                }
            }
            return;
        }
        if self.state.apply(&p, request.as_ref()) {
            self.dirty = true;
        }
        if self.phase == Phase::Loading && self.state.ready() && self.queue.is_empty() {
            self.load_deadline = None;
            self.backoff = Duration::from_secs(2);
            self.set_phase(Phase::Ready);
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if self.demo {
            return;
        }
        // (Re)connect.
        if self.link.is_none()
            && let (Some(t), Some(at)) = (self.target.clone(), self.retry_at)
            && now >= at
        {
            if !momentum_bt::is_connected(&t.address) {
                self.set_phase(Phase::Waiting);
                self.retry_at = Some(now + WAIT_POLL);
            } else if self.started.elapsed() < WARM_UP {
                self.retry_at = Some(self.started + WARM_UP);
            } else {
                self.retry_at = None;
                self.open_link();
            }
        }
        // Channel never opened: other apps hold it.
        if self.open_deadline.is_some_and(|d| now >= d) {
            self.log("no answer: channel probably in use by other apps");
            self.retry_later(Phase::Busy);
        }
        // Settings never came.
        if self.load_deadline.is_some_and(|d| now >= d) {
            if self.state.ready() {
                self.load_deadline = None;
                self.set_phase(Phase::Ready);
            } else {
                self.retry_later(Phase::Failed("no answer to the settings requests".into()));
            }
        }
        // Requests, one at a time.
        if let Some((q, sent)) = &self.inflight
            && now.duration_since(*sent) >= REPLY_TIMEOUT
        {
            let write = is_write(q);
            let base = q.base();
            self.inflight = None;
            self.log(format!("no reply to {base:04x}"));
            if write && self.phase == Phase::Ready {
                self.notify(Notice::NoAck);
            }
        }
        if self.phase == Phase::Ready {
            if self.battery_at.is_some_and(|t| now >= t) {
                self.battery_at = Some(now + BATTERY_POLL);
                self.queue.extend(request::battery());
            }
            if self.settings_at.is_some_and(|t| now >= t) {
                self.settings_at = Some(now + SETTINGS_POLL);
                for r in request::read_settings() {
                    if !self.queue.contains(&r) {
                        self.queue.push_back(r);
                    }
                }
            }
        }
        if self.inflight.is_none()
            && self.link.is_some()
            && matches!(self.phase, Phase::Loading | Phase::Ready)
            && let Some(p) = self.queue.pop_front()
        {
            self.send(&p);
            self.inflight = Some((p, now));
        }
        if self.phase == Phase::Loading && self.state.ready() && self.queue.is_empty() && self.inflight.is_none() {
            self.load_deadline = None;
            self.backoff = Duration::from_secs(2);
            self.set_phase(Phase::Ready);
        }
    }

    // ---------------------------------------------------------------------------------
    // demo
    // ---------------------------------------------------------------------------------

    fn demo_connect(&mut self) {
        let scene = std::env::var("MOMENTUM_SCENE").unwrap_or_default();
        self.target = Some(Target {
            name: "MOMENTUM 4".into(),
            address: "00-00-00-00-00-00".into(),
        });
        let custom = scene == "custom" || scene == "eq";
        self.state = DeviceState {
            battery: Some(80),
            charge: Some(if scene == "charging" { Charge::Charging } else { Charge::Discharging }),
            anc_on: Some(true),
            adaptive: Some(!custom),
            anti_wind: Some(AntiWind::Auto),
            transparency: Some(if custom { 35 } else { 0 }),
            eq_bands: presets::ALL[if custom { 2 } else { 0 }].gains.map(Some),
            eq_range: (-60, 60),
            bass_boost: Some(false),
            audio_mode: Some(if custom { AudioMode::Equalizer } else { AudioMode::Neutral }),
            sidetone: Some(2),
            comfort_call: Some(true),
            smart_pause: Some(true),
            auto_answer: Some(false),
            on_head_detection: Some(true),
            auto_off: Some(1800),
            touch_enabled: Some(true),
            codec: Some(1),
            sample_rate: Some(44_100),
            firmware: Some("3.38.3".into()),
            model: Some("M4AEBT Black".into()),
            variant: Some("MOMENTUM 4".into()),
            serial: Some("DEMO00000000".into()),
        };
        self.phase = match scene.as_str() {
            "waiting" => Phase::Waiting,
            "busy" => Phase::Busy,
            _ => Phase::Ready,
        };
        self.dirty = true;
    }
}
