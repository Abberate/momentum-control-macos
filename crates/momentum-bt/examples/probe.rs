//! Diagnostics: lists paired devices, the RFCOMM services of one of them, and optionally
//! opens an RFCOMM channel and sends raw frames.
//!
//!   cargo run -p momentum-bt --example probe                          # paired devices
//!   cargo run -p momentum-bt --example probe -- <address>             # services (SDP cache)
//!   cargo run -p momentum-bt --example probe -- <address> --open [--channel N] [--wait S] HEX...
//!
//! Each HEX argument is one frame (spaces allowed inside quotes), sent 400 ms apart.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use momentum_bt::{LinkEvent, Service, format_uuid, is_vendor_uuid};

fn hex(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

fn run(args: Vec<String>) {
    let mut it = args.iter().peekable();
    let mut address = None;
    let mut open = false;
    let mut channel = None;
    let mut wait = 4u64;
    let mut frames = Vec::new();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--open" => open = true,
            "--channel" => channel = it.next().and_then(|c| c.parse::<u8>().ok()),
            "--wait" => wait = it.next().and_then(|c| c.parse().ok()).unwrap_or(4),
            _ if address.is_none() => address = Some(a.clone()),
            _ => frames.extend(unhex(a)),
        }
    }
    let Some(address) = address else {
        for d in momentum_bt::paired_devices() {
            println!(
                "{:<28} {}  connected={}  sennheiser={}",
                d.name,
                d.address,
                d.connected,
                d.looks_like_sennheiser()
            );
        }
        std::process::exit(0);
    };
    println!("connected: {}", momentum_bt::is_connected(&address));
    for s in momentum_bt::services(&address) {
        let uuids: Vec<String> = s
            .uuids
            .iter()
            .map(|u| {
                format!(
                    "{}{}",
                    format_uuid(u),
                    if is_vendor_uuid(u) { " (gaia)" } else { "" }
                )
            })
            .collect();
        println!(
            "service {:?} channel={:?} uuids={:?}",
            s.name, s.channel, uuids
        );
    }
    if !open {
        std::process::exit(0);
    }
    std::thread::sleep(Duration::from_secs(1)); // IOBluetooth warm-up
    let (tx, rx) = mpsc::channel();
    let service = channel.map(Service::Channel).unwrap_or(Service::Control);
    let link = momentum_bt::Link::open(
        &address,
        service,
        Box::new(move |e| {
            let _ = tx.send(e);
        }),
    );
    let started = Instant::now();
    let mut deadline = started + Duration::from_secs(15);
    let mut pending = frames.into_iter();
    let mut next_send: Option<Instant> = None;
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if let Some(t) = next_send
            && now >= t
        {
            match pending.next() {
                Some(f) => {
                    println!("{:>6} TX {}", started.elapsed().as_millis(), hex(&f));
                    link.write(f);
                    next_send = Some(now + Duration::from_millis(400));
                }
                None => {
                    next_send = None;
                    deadline = now + Duration::from_secs(wait);
                }
            }
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(LinkEvent::Opened { channel }) => {
                println!("opened channel {channel}");
                next_send = Some(Instant::now() + Duration::from_millis(300));
            }
            Ok(LinkEvent::Data(d)) => {
                println!("{:>6} RX {}", started.elapsed().as_millis(), hex(&d))
            }
            Ok(other) => {
                println!("{other:?}");
                if matches!(other, LinkEvent::Failed(_) | LinkEvent::Closed) {
                    break;
                }
            }
            Err(_) => {}
        }
    }
    link.close();
    std::thread::sleep(Duration::from_millis(300));
    std::process::exit(0);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::thread::spawn(move || run(args));
    momentum_bt::run_main_loop();
}
