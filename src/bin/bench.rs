//! Ağ kullanmayan planlama benchmark'ı ve örnekleme profilcisi.
//! Bot mantığını değiştirmez; yalnızca pixel/modes.rs API'sini çağırır.
//!
//! Kullanım (derleme ayrı yapılır):
//!   cargo build --release --bin bench
//!   target\release\bench.exe run 64 ROWS     # tek test
//!   target\release\bench.exe run 64          # 64x64, 21 mod
//!   target\release\bench.exe run             # tüm boyutlar, tüm modlar
//!   target\release\bench.exe profile         # örnekleme profili
//!
//! Her test ayrı bir süreçte çalışır; 10 saniyeyi aşarsa süreç öldürülür.
//! Ölçülen kod yolunda ağ, kanal, mutex, sleep veya pacer yoktur.

#[path = "../pixel/modes.rs"]
#[allow(dead_code, clippy::all)]
mod modes;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(10);

static COUNT: AtomicBool = AtomicBool::new(false);
static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE_BYTES: AtomicI64 = AtomicI64::new(0);

struct CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() && COUNT.load(Ordering::Relaxed) {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as i64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        if COUNT.load(Ordering::Relaxed) {
            LIVE_BYTES.fetch_sub(layout.size() as i64, Ordering::Relaxed);
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = System.realloc(ptr, layout, new_size);
        if !new_ptr.is_null() && COUNT.load(Ordering::Relaxed) {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(new_size as i64 - layout.size() as i64, Ordering::Relaxed);
        }
        new_ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Deterministik sentetik görsel: her piksel bir palet id'si (0..31).
/// x*7 + y*13 mod 32; transparent piksel yok, sıralama işi maksimum.
fn make_set(n: usize) -> modes::PixelSet {
    let mut px = modes::PixelSet::new(n, n);
    for x in 0..n {
        for y in 0..n {
            let c = (x.wrapping_mul(7).wrapping_add(y.wrapping_mul(13)) % 32) as i32;
            px.set(x as u32, y as u32, c);
        }
    }
    px
}

const MODE_NAMES: &[&str] = &[
    "ROWS",
    "COLUMNS",
    "DIAGONAL_TL",
    "DIAGONAL_TR",
    "RANDOM",
    "SQUARE_SPIRAL",
    "CIRCLE_SPIRAL",
    "SQUARE_RINGS",
    "HILBERT",
    "HAMILTONIAN_SNAKE",
    "HUMAN",
    "FIBONACCI",
    "SPARSE_GRID",
    "DOODLE",
    "HUMAN_DOODLE",
    "MANDELBROT",
    "SIERPINSKI_TRIANGLE",
    "KALEIDOSCOPE",
    "MULTIRAY",
    "STRAIGHT_RAYS",
    "GG_TEXT",
];

fn median(mut values: Vec<Duration>) -> Duration {
    values.sort_unstable();
    values[values.len() / 2]
}

fn allocations_for(mode: modes::BaseMode, px: &modes::PixelSet) -> (u64, u64, i64) {
    COUNT.store(true, Ordering::Relaxed);
    ALLOC_COUNT.store(0, Ordering::Relaxed);
    ALLOC_BYTES.store(0, Ordering::Relaxed);
    LIVE_BYTES.store(0, Ordering::Relaxed);

    let coords = modes::compose(mode, &[], px);
    let count = ALLOC_COUNT.load(Ordering::Relaxed);
    let bytes = ALLOC_BYTES.load(Ordering::Relaxed);
    let live = LIVE_BYTES.load(Ordering::Relaxed);
    COUNT.store(false, Ordering::Relaxed);

    std::hint::black_box(coords.len());
    (count, bytes, live)
}

/// Çocuk süreç: tek testi çalıştırır ve tek satırlık metrik basar.
fn single(size: usize, mode_name: &str) {
    let px = make_set(size);
    let mode = modes::BaseMode::parse(mode_name).expect("geçerli mod adı");
    let reps = match size {
        64 => 10,
        256 => 3,
        _ => 1,
    };

    let mut samples = Vec::with_capacity(reps);
    for _ in 0..reps {
        let started = Instant::now();
        let coords = modes::compose(mode, &[], &px);
        samples.push(started.elapsed());
        std::hint::black_box(coords.len());
    }
    let med = median(samples);
    let (count, bytes, live) = allocations_for(mode, &px);

    println!(
        "METRIC|{:.3}|{:.0}|{}|{}|{}|{}",
        med.as_secs_f64() * 1000.0,
        (size * size) as f64 / med.as_secs_f64(),
        count,
        bytes,
        live,
        reps
    );
}

struct Row {
    mode: String,
    size: usize,
    result: String,
}

/// Ebeveyn süreç: her testi ayrı süreçte, 10 sn üst sınırla çalıştırır.
fn run(size_arg: Option<usize>, mode_arg: Option<&str>) {
    let exe = std::env::current_exe().expect("çalıştırılabilir yol");
    let sizes: Vec<usize> = match size_arg {
        Some(s) => vec![s],
        None => vec![64, 256, 1024],
    };
    let modes_to_run: Vec<&str> = match mode_arg {
        Some(m) => vec![m],
        None => MODE_NAMES.to_vec(),
    };

    let mut rows = Vec::new();
    for &size in &sizes {
        for &name in &modes_to_run {
            println!("[START] {} {}x{}", name, size, size);
            let _ = std::io::Write::flush(&mut std::io::stdout());

            let mut child = std::process::Command::new(&exe)
                .args(["single", &size.to_string(), name])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("test süreci başlatılamadı");

            let started = Instant::now();
            let mut timed_out = false;
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if started.elapsed() >= TIMEOUT => {
                        timed_out = true;
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                    Err(_) => {
                        timed_out = true;
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }

            let result = if timed_out {
                format!("TIMEOUT >{}s", TIMEOUT.as_secs())
            } else {
                let output = child.wait_with_output().expect("çıktı okunamadı");
                let text = String::from_utf8_lossy(&output.stdout);
                text.lines()
                    .find_map(|l| l.strip_prefix("METRIC|"))
                    .map(|m| m.to_string())
                    .unwrap_or_else(|| "NO_METRIC".to_string())
            };
            println!(
                "[END]   {} {}x{} -> {} ({:.1?})",
                name,
                size,
                size,
                result,
                started.elapsed()
            );
            let _ = std::io::Write::flush(&mut std::io::stdout());
            rows.push(Row {
                mode: name.to_string(),
                size,
                result,
            });
        }
    }

    println!();
    println!("| Mod | Boyut | Medyan (ms) | Piksel/s | Allocation | Ayrılan bayt | Canlı bayt | Tekrar |");
    println!("|---|---|---:|---:|---:|---:|---:|---:|");
    for row in &rows {
        let fields: Vec<&str> = row.result.split('|').collect();
        let cells = if fields.len() == 6 {
            fields.join(" | ")
        } else {
            ["-", "-", "-", "-", "-", "-"].join(" | ")
        };
        println!("| {} | {}x{} | {} |", row.mode, row.size, row.size, cells);
    }
    println!();
    println!("not: `Canlı bayt`, coords hâlâ ayakta iken ölçüldü; timeout testleri öldürüldü.");
}

fn profile() {
    use std::backtrace::Backtrace;
    use std::collections::HashMap;
    use std::sync::Mutex;

    let px = make_set(256);
    let sampled: &'static Mutex<HashMap<String, usize>> =
        Box::leak(Box::new(Mutex::new(HashMap::new())));
    let running = std::sync::Arc::new(AtomicBool::new(true));
    let running_for_sampler = std::sync::Arc::clone(&running);

    let sampler = std::thread::spawn(move || {
        while running_for_sampler.load(Ordering::Relaxed) {
            let text = Backtrace::force_capture().to_string();
            let mut user_frame = None;
            for line in text.lines() {
                let trimmed = line.trim_start();
                let Some(rest) = trimmed.strip_prefix(|c: char| c.is_ascii_digit()) else {
                    continue;
                };
                let Some(rest) = rest.strip_prefix(": ") else {
                    continue;
                };
                let name = rest.split(" at ").next().unwrap_or(rest).trim();
                if name.contains("backtrace")
                    || name.starts_with("core::")
                    || name.starts_with("std::")
                    || name.contains("bench::profile")
                    || name.contains("dbghelp")
                {
                    continue;
                }
                if !name.is_empty() {
                    user_frame = Some(name.to_string());
                    break;
                }
            }
            if let Some(frame) = user_frame {
                *sampled.lock().unwrap().entry(frame).or_insert(0) += 1;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });

    // HAMILTONIAN_SNAKE ve DOODLE patolojik olduğu için profil döngüsüne alınmaz;
    // ayrıca her mod arasında süre kontrolü yapılır (tek mod dakikalar sürmesin).
    let heavy = [
        "HUMAN",
        "HUMAN_DOODLE",
        "MANDELBROT",
        "KALEIDOSCOPE",
        "HILBERT",
        "MULTIRAY",
        "FIBONACCI",
    ];
    let started = Instant::now();
    'outer: while started.elapsed() < Duration::from_secs(15) {
        for name in heavy {
            if started.elapsed() >= Duration::from_secs(15) {
                break 'outer;
            }
            let mode = modes::BaseMode::parse(name).expect("geçerli mod");
            let coords = modes::compose(mode, &[], &px);
            std::hint::black_box(coords.len());
        }
    }
    running.store(false, Ordering::Relaxed);
    sampler.join().unwrap();

    let mut rows: Vec<(String, usize)> = sampled
        .lock()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    rows.sort_unstable_by_key(|r| std::cmp::Reverse(r.1));
    let total: usize = rows.iter().map(|r| r.1).sum();

    println!("# sampling profile (backtrace, ~100ms aralık, 256x256, 15s)");
    println!("| # | Fonksiyon (ilk kullanıcı frame'i) | Örnek | Oran |");
    println!("|---:|---|---:|---:|");
    for (i, (name, count)) in rows.iter().take(20).enumerate() {
        let pct = if total == 0 {
            0.0
        } else {
            *count as f64 / total as f64 * 100.0
        };
        println!("| {} | {} | {} | {:.1}% |", i + 1, name, count, pct);
    }
    if total == 0 {
        println!("UYARI: sembol yok. RUSTFLAGS=\"-C debuginfo=2 -C strip=none\" ile derle.");
    }
}

/// Stage bazlı profil: flamegraph/perf/backtrace bu ortamda kullanılamadığı için
/// compose() içindeki adımları ayrı ayrı zamanlar (bot kodunu değiştirmeden).
fn stages() {
    let px = make_set(256);
    let mut rows: Vec<(String, Duration)> = Vec::new();

    // HAMILTONIAN_SNAKE patolojik (>10sn) olduğu için stage profilinden çıkarıldı.
    for name in MODE_NAMES
        .iter()
        .copied()
        .filter(|n| *n != "HAMILTONIAN_SNAKE")
    {
        let mode = modes::BaseMode::parse(name).expect("geçerli mod");
        let started = Instant::now();
        let coords = modes::compose(mode, &[], &px);
        rows.push((format!("base.generate({name})"), started.elapsed()));
        std::hint::black_box(coords.len());
    }

    let coords = modes::compose(modes::BaseMode::Rows, &[], &px);
    let configs = [
        "REVERSE",
        "ROTATE",
        "CHECKERED",
        "CHECKERED_3PX",
        "SNAKE",
        "ANGLE_CW",
        "ANGLE_CCW",
        "CENTRAL_SORT",
        "DIAMOND_SORT",
        "REVERSE_ROWS",
        "SHUFFLE_ROWS",
        "SHUFFLE_COLUMNS",
        "MIRROR",
        "SORT_BY_COLOR",
    ];
    let mut work = coords;
    for name in configs {
        let cfg = modes::ModeConfig::parse(name).expect("geçerli config");
        let started = Instant::now();
        work = cfg.apply(work, &px, modes::BaseMode::Rows);
        rows.push((format!("config.apply({name})"), started.elapsed()));
    }
    std::hint::black_box(work.len());

    rows.sort_unstable_by_key(|r| std::cmp::Reverse(r.1));
    println!("# stage profile (256x256, tek geçiş, sıralı)");
    println!("| # | Aşama | Süre (ms) |");
    println!("|---:|---|---:|");
    for (i, (name, dur)) in rows.iter().take(20).enumerate() {
        println!(
            "| {} | {} | {:.3} |",
            i + 1,
            name,
            dur.as_secs_f64() * 1000.0
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("single") => {
            let size = args.get(2).expect("boyut").parse().expect("sayısal boyut");
            single(size, args.get(3).expect("mod adı"));
        }
        Some("profile") => profile(),
        Some("stages") => stages(),
        Some("run") | None => {
            let size = args.get(2).and_then(|s| s.parse::<usize>().ok());
            run(size, args.get(3).map(|s| s.as_str()));
        }
        Some(other) => eprintln!("bilinmeyen komut: {other} (run | single | profile | stages)"),
    }
}
