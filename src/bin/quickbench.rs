//! Hızlı ağsız ölçüm: olay→gönderim, planlama, pacer doğruluğu, allocation.
//! Kullanım:
//!   target\release\quickbench.exe            # bazla karşılaştır
//!   target\release\quickbench.exe --init     # ilk bazı yaz (sonra kullanma)

#[path = "../pixel/modes.rs"]
#[allow(dead_code, clippy::all)]
mod modes;
#[path = "../simcore/mod.rs"]
#[allow(dead_code)]
mod simcore;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

static COUNT: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicU64 = AtomicU64::new(0);
struct Counter;
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() && COUNT.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = System.realloc(p, l, n);
        if !q.is_null() && COUNT.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        q
    }
}
#[global_allocator]
static A: Counter = Counter;

fn make_px(n: usize) -> modes::PixelSet {
    let mut px = modes::PixelSet::new(n, n);
    for x in 0..n {
        for y in 0..n {
            px.set(x as u32, y as u32, ((x * 7 + y * 13) % 32) as i32);
        }
    }
    px
}

fn pct(mut v: Vec<u64>, p: usize) -> f64 {
    v.sort_unstable();
    v[(v.len() * p / 100).min(v.len() - 1)] as f64 / 1000.0 // µs
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let init = args.iter().any(|a| a == "--init");
    let long = args.iter().any(|a| a == "--long");
    let run_secs = if long { 55 } else { 3 };
    println!("[1/4] olay->gonderim hot path ...");
    let mut canvas = simcore::Canvas::new();
    canvas.fill_target(42);
    let mut ring = simcore::RepairRing::new(1024);
    let mut rng = simcore::Rng::new(7);
    let mut samples: Vec<u64> = Vec::with_capacity(200);
    let mut pkt = [0u8; 64];
    let mut event = [0u8; 64];

    COUNT.store(true, Ordering::Relaxed);
    ALLOCS.store(0, Ordering::Relaxed);
    for _ in 0..200 {
        let x = rng.below(simcore::W) as i32;
        let y = rng.below(simcore::H) as i32;
        let c = canvas.target_at(x, y);
        canvas.set_cur(x, y, c.wrapping_add(1));
        let n = simcore::write_packet(&mut event, x, y, c).unwrap();
        let t = Instant::now();
        let (px, py, pc) = simcore::parse_event(&event[..n]).unwrap();
        if canvas.cur_at(px, py) != canvas.target_at(px, py) && canvas.is_protected(px, py) {
            ring.push(px, py, pc);
        }
        if let Some((rx, ry, rc)) = ring.pop() {
            canvas.set_cur(rx, ry, rc);
            let _ = simcore::write_packet(&mut pkt, rx, ry, rc);
        }
        samples.push(t.elapsed().as_nanos() as u64);
    }
    let allocs = ALLOCS.load(Ordering::Relaxed);
    COUNT.store(false, Ordering::Relaxed);
    let p50 = pct(samples.clone(), 50);
    let p99 = pct(samples, 99);

    println!("[2/4] planlama 256x256 ROWS ...");
    let px = make_px(256);
    let mode = modes::BaseMode::Rows;
    let _ = modes::compose(mode, &[], &px);
    let mut plan = Vec::with_capacity(5);
    for _ in 0..5 {
        let t = Instant::now();
        let c = modes::compose(mode, &[], &px);
        plan.push(t.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(c.len());
    }
    plan.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let planning_ms = plan[2];

    println!("[3/4] pacer {run_secs} sn ...");
    let mut pacer = simcore::Pacer::new(84.0);
    let mut sent = 0u64;
    let mut windows = [0u64; 60];
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(run_secs) {
        let wait = pacer.arm(start.elapsed().as_nanos());
        let until = Instant::now() + Duration::from_nanos(wait as u64);
        while Instant::now() < until {
            std::hint::spin_loop();
        }
        sent += 1;
        let wi = (start.elapsed().as_secs() as usize).min(59);
        windows[wi] += 1;
    }
    let pps = sent as f64 / start.elapsed().as_secs_f64();
    let util = pps / 85.0 * 100.0;
    let overshoot = windows.iter().any(|w| *w > 86); // 1 sn pencerede 87+ = limit riski
    if long {
        for (i, w) in windows.iter().enumerate().take(run_secs as usize) {
            if w > &0 {
                println!("sn {:02}: {} pps", i + 1, w);
            }
        }
        println!("long_run_pps={pps:.2}");
        println!("long_run_utilization_pct={util:.2}");
        println!("long_run_overshoot={overshoot}");
        return;
    }
    println!("[4/4] baz kontrolu ...");

    println!("event_p50_us={p50:.3}");
    println!("event_p99_us={p99:.3}");
    println!("planning_ms={planning_ms:.3}");
    println!("allocs_per_event={:.3}", allocs as f64 / 200.0);
    println!("pacer_pps={pps:.2}");
    println!("utilization_pct={util:.2}");
    println!("one_second_overshoot={overshoot}");

    if init {
        let json = format!(
            "{{\n  \"event_p50_us\": {p50:.3},\n  \"event_p99_us\": {p99:.3},\n  \"planning_ms\": {planning_ms:.3},\n  \"allocs_per_event\": {:.3},\n  \"pacer_pps\": {pps:.2},\n  \"utilization_pct\": {util:.2},\n  \"one_second_overshoot\": {overshoot}\n}}\n",
            allocs as f64 / 200.0
        );
        std::fs::write("docs/bench-baseline.json", json).expect("baz yazilamadi");
        println!("BAZ_YAZILDI docs/bench-baseline.json");
        return;
    }

    let base = std::fs::read_to_string("docs/bench-baseline.json").expect("baz dosyasi yok");
    let b: serde_json::Value = serde_json::from_str(&base).expect("baz JSON bozuk");
    let num = |k: &str| b[k].as_f64().unwrap_or(0.0);
    let higher_worse = [
        ("event_p50_us", p50, num("event_p50_us")),
        ("event_p99_us", p99, num("event_p99_us")),
        ("planning_ms", planning_ms, num("planning_ms")),
        (
            "allocs_per_event",
            allocs as f64 / 200.0,
            num("allocs_per_event"),
        ),
    ];
    let mut bad = Vec::new();
    for (name, now, base) in higher_worse {
        let floor = if name.starts_with("event_") { 2.0 } else { 0.0 };
        let limit = (base * 1.10).max(base + floor);
        if base > 0.0 && now > limit {
            bad.push(format!(
                "{name}: {now:.3} > limit {limit:.3} (baz {base:.3})"
            ));
        }
    }
    let bp = num("pacer_pps");
    if bp > 0.0 && pps < bp * 0.90 {
        bad.push(format!("pacer_pps: {pps:.2} < baz {bp:.2} (%10)"));
    }
    if overshoot {
        bad.push("1 sn pencerede limit asimi".to_string());
    }
    if bad.is_empty() {
        println!("QUICKBENCH_OK");
    } else {
        for b in &bad {
            println!("QUICKBENCH_FAIL: {b}");
        }
        std::process::exit(1);
    }
}
