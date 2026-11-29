//! Ağsız mock sunucu + gerçekçi saldırgan.
//!   mockserver.exe [sure_sn] [old|new]
//! Varsayılan: 20 sn, new. Komut 60 sn'yi geçmez.

#[path = "../simcore/mod.rs"]
#[allow(dead_code)]
mod simcore;

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const TARGET: f64 = 84.0;
const WINDOW_ACCEPT: usize = 9; // 100 ms'de en fazla 9 paket (10. olay reddedilir)

fn percentile(mut v: Vec<f64>, p: usize) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[(v.len() * p / 100).min(v.len() - 1)]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let mode = args.get(2).map(|s| s.as_str()).unwrap_or("new");
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::Media::timeBeginPeriod(1);
    }
    println!("[1/4] mock sunucu hazir ({} sn, {} pacer)", secs, mode);

    let mut canvas = simcore::Canvas::new();
    canvas.fill_target(42);
    for y in 0..simcore::H as i32 { for x in 0..simcore::W as i32 { canvas.protect(x, y); } }
    let mut rng = simcore::Rng::new(2026);
    let start = Instant::now();
    let mut pacer = simcore::Pacer::new(TARGET);
    let mut repairs: VecDeque<(i32, i32, u8, Instant)> = VecDeque::new();
    let mut draws: Vec<(i32, i32, u8)> = Vec::new();
    for y in 0..8 { for x in 0..35 { draws.push((x, y, canvas.target_at(x, y))); } }
    let mut draw_idx = 0usize;

    let mut sends: Vec<Instant> = Vec::new();
    let mut intervals: Vec<f64> = Vec::new();
    let mut win100: VecDeque<Instant> = VecDeque::new();
    let mut win1s: VecDeque<Instant> = VecDeque::new();
    let mut max100 = 0usize;
    let mut max1s = 0usize;
    let mut accepted = 0u64;
    let mut rejected = 0u64;
    let mut buckets: HashMap<u128, usize> = HashMap::new();
    let mut pending_ack: VecDeque<(Instant, i32, i32, u8, Instant)> = VecDeque::new();
    let mut retry_at: VecDeque<(Instant, i32, i32, u8)> = VecDeque::new();
    let mut retry_delays: Vec<u64> = Vec::new();
    let mut last_send: Option<Instant> = None;
    let mut last_attack = Instant::now();

    println!("[2/4] saldiri + gonderim dongusu (70 silme/sn, RTT 30-60ms)");
    while start.elapsed() < Duration::from_secs(secs) {
        let now = Instant::now();
        // Rakip: 70 silme/sn, her piksel ~0.4 sn bozuk kalir.
        if now.duration_since(last_attack) >= Duration::from_secs_f64(1.0 / 70.0) {
            last_attack = now;
            let x = rng.below(35) as i32;
            let y = rng.below(8) as i32;
            canvas.set_cur(x, y, canvas.target_at(x, y).wrapping_add(1));
            repairs.push_back((x, y, canvas.target_at(x, y), now));
        }
        // Onaylar (30-60 ms RTT).
        while pending_ack.front().is_some_and(|(at, ..)| *at <= now) {
            let (_, x, y, c, sent) = pending_ack.pop_front().unwrap();
            canvas.set_cur(x, y, c);
            let _ = sent;
        }
        // Reddedilen piksellerin tekrari (kuyruk onceligi: onarim once).
        while retry_at.front().is_some_and(|(at, ..)| *at <= now) {
            let (_, x, y, c) = retry_at.pop_front().unwrap();
            repairs.push_front((x, y, c, now));
        }

        let mut wait = pacer.arm(start.elapsed().as_nanos()) as u64;
        if mode == "old" {
            // Eski davranis: overhead telafisi kredisi (burst).
            let jitter = (pacer.last_gap_ns / 4).max(1u128) as u64;
            wait = wait.saturating_add(jitter);
        }
        let until = Instant::now() + Duration::from_nanos(wait);
        while Instant::now() < until {
            std::hint::spin_loop();
        }

        let n = Instant::now();
        win100.retain(|t| n.duration_since(*t) < Duration::from_millis(100));
        win1s.retain(|t| n.duration_since(*t) < Duration::from_secs(1));
        max100 = max100.max(win100.len() + 1);
        max1s = max1s.max(win1s.len() + 1);
        if let Some(prev) = last_send {
            let gap = (n - prev).as_secs_f64() * 1000.0;
            intervals.push(gap);
        }
        last_send = Some(n);
        sends.push(n);

        // Sunucu kabul penceresi.
        let bucket = (n - start).as_millis() / 100;
        let bucket_count = buckets.entry(bucket).or_insert(0);
        if *bucket_count >= WINDOW_ACCEPT {
            rejected += 1;
            if let Some((x, y, c, _)) = repairs.pop_front() {
                retry_delays.push(0); // asagida geri alma aninda gecikme yazilir
                retry_at.push_back((n + Duration::from_millis(20), x, y, c));
            }
        } else {
            *bucket_count += 1;
            accepted += 1;
            win100.push_back(n);
            win1s.push_back(n);
            let rtt = 30 + (rng.next_u32() % 31) as u64;
            let ack_at = n + Duration::from_millis(rtt);
            if let Some((x, y, c, detected)) = repairs.pop_front() {
                pending_ack.push_back((ack_at, x, y, c, detected));
                let _ = detected;
            } else if draw_idx < draws.len() {
                let (x, y, c) = draws[draw_idx];
                draw_idx += 1;
                pending_ack.push_back((ack_at, x, y, c, n));
            }
        }
    }

    println!("[3/4] metrikler");
    let elapsed = start.elapsed().as_secs_f64();
    let pps = accepted as f64 / elapsed;
    let util = pps / TARGET * 100.0;
    let mut wrong = 0usize;
    for y in 0..8 { for x in 0..35 {
        if canvas.cur_at(x, y) != canvas.target_at(x, y) { wrong += 1; }
    }}
    let correct_pct = (280 - wrong) as f64 / 280.0 * 100.0;

    println!("[4/4] rapor");
    println!("mode={mode}");
    println!("send_interval_min_ms={:.3}", percentile(intervals.clone(), 0));
    println!("send_interval_p50_ms={:.3}", percentile(intervals.clone(), 50));
    println!("send_interval_p99_ms={:.3}", percentile(intervals, 99));
    println!("max_packets_100ms={max100}");
    println!("max_packets_1s={max1s}");
    println!("accepted={accepted}");
    println!("rejected={rejected}");
    println!("reject_pct={:.2}", rejected as f64 / (accepted + rejected).max(1) as f64 * 100.0);
    println!("pps={pps:.2}");
    println!("utilization_pct={util:.2}");
    println!("correct_pixels_pct={correct_pct:.2}");
    println!("retry_count={}", retry_delays.len());
}
