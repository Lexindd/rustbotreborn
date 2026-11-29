//! Sahte saldırgan simülasyonu (ağ yok).
//!   sim.exe [saldiri_pps] [sure_sn] [strateji: fifo|lifo]
//! Varsayılan: 20 pps, 3 sn, fifo.

#[path = "../simcore/mod.rs"]
#[allow(dead_code)]
mod simcore;

use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let attack_pps: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let seconds: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(3);
    let strategy = args.get(3).map(|s| s.as_str()).unwrap_or("fifo");

    println!(
        "[1/3] tuval ve sahte saldirgan hazirlaniyor ({attack_pps} pps, {seconds} sn, {strategy})"
    );
    let mut canvas = simcore::Canvas::new();
    canvas.fill_target(99);
    for y in 32..(simcore::H - 32) {
        for x in 32..(simcore::W - 32) {
            canvas.protect(x as i32, y as i32);
        }
    }
    let mut ring = simcore::RepairRing::new(4096);
    let mut rng = simcore::Rng::new(11);
    let mut corrupt_at: Vec<Instant> = vec![Instant::now(); simcore::W * simcore::H];
    let mut attacks = 0u64;
    let mut repairs = 0u64;
    let mut latency_us: Vec<u64> = Vec::with_capacity(4096);
    let mut pkt = [0u8; 64];

    println!("[2/3] saldiri + onarim dongusu ...");
    let start = Instant::now();
    let attack_interval = Duration::from_secs_f64(1.0 / attack_pps);
    let mut next_attack = start + attack_interval;
    let mut repairs_this_second = 0u64;
    let mut pps_samples = Vec::new();
    let mut second_mark = Instant::now();

    while start.elapsed() < Duration::from_secs(seconds) {
        // Soket→core aktarımını temsil eden sabit gecikme (simülasyona özgü).
        std::thread::sleep(Duration::from_micros(500));
        let got = if strategy == "lifo" {
            ring.pop_last()
        } else {
            ring.pop()
        };
        if let Some((x, y, c)) = got {
            let idx = y as usize * simcore::W + x as usize;
            if canvas.cur_at(x, y) != canvas.target_at(x, y) {
                canvas.set_cur(x, y, c);
                latency_us.push(corrupt_at[idx].elapsed().as_micros() as u64);
                repairs += 1;
                repairs_this_second += 1;
                let _ = simcore::write_packet(&mut pkt, x, y, c);
            }
        }
        if Instant::now() >= next_attack {
            let x = rng.below(simcore::W) as i32;
            let y = rng.below(simcore::H) as i32;
            if canvas.is_protected(x, y) {
                let wrong = canvas.target_at(x, y).wrapping_add(1);
                canvas.set_cur(x, y, wrong);
                corrupt_at[y as usize * simcore::W + x as usize] = Instant::now();
                let _ = ring.push(x, y, canvas.target_at(x, y));
                attacks += 1;
            }
            next_attack += attack_interval;
        }
        if second_mark.elapsed() >= Duration::from_secs(1) {
            pps_samples.push(repairs_this_second);
            repairs_this_second = 0;
            second_mark = Instant::now();
        }
    }

    println!("[3/3] restore olcumu ...");
    let attack_end = Instant::now();
    while !ring.is_empty() && attack_end.elapsed() < Duration::from_secs(5) {
        let got = if strategy == "lifo" {
            ring.pop_last()
        } else {
            ring.pop()
        };
        if let Some((x, y, c)) = got {
            canvas.set_cur(x, y, c);
            repairs += 1;
            let _ = simcore::write_packet(&mut pkt, x, y, c);
        }
    }
    let restore_ms = attack_end.elapsed().as_secs_f64() * 1000.0;
    latency_us.sort_unstable();
    let p50 = latency_us[latency_us.len() * 50 / 100] as f64;
    let p99 = latency_us[latency_us.len() * 99 / 100] as f64;
    let success = if attacks == 0 {
        100.0
    } else {
        repairs as f64 / attacks as f64 * 100.0
    };
    let avg_pps = repairs as f64 / start.elapsed().as_secs_f64();

    println!("strategy={strategy}");
    println!("attacks={attacks}");
    println!("repairs={repairs}");
    println!("reaction_p50_us={p50:.1}");
    println!("reaction_p99_us={p99:.1}");
    println!("restore_ms={restore_ms:.2}");
    println!("repair_success_pct={success:.2}");
    println!("achieved_pps={avg_pps:.2}");
    println!("per_second={:?}", pps_samples);
}
