//! Olay telemetrisi: ayrı thread'e kanalla CSV yazar; sıcak yolu bloklamaz.
//! Varsayılan kapalı (`config.toml` -> [telemetry]).

use std::sync::mpsc;

pub struct Telemetry {
    tx: mpsc::Sender<String>,
    opponent_tx: Option<mpsc::Sender<String>>,
}

impl Telemetry {
    pub fn new(enabled: bool, opponent_enabled: bool) -> Option<Self> {
        if !enabled && !opponent_enabled {
            return None;
        }
        let (tx, rx) = mpsc::channel::<String>();
        if enabled {
            std::thread::spawn(move || {
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open("telemetry-events.csv")
                {
                    use std::io::Write;
                    let _ = writeln!(f, "time_ms,event,latency_us,ack_pps,queue");
                    for line in rx {
                        let _ = writeln!(f, "{line}");
                    }
                }
            });
        }

        let mut opponent_tx = None;
        if opponent_enabled {
            let (otx, orx) = mpsc::channel::<String>();
            std::thread::spawn(move || {
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open("telemetry-opponent.csv")
                {
                    use std::io::Write;
                    let _ = writeln!(f, "time_ms,x,y,col,event");
                    for line in orx {
                        let _ = writeln!(f, "{line}");
                    }
                }
            });
            opponent_tx = Some(otx);
        }
        Some(Self { tx, opponent_tx })
    }

    /// Non-blocking: kanal doluysa olay düşer, bot asla beklemez.
    #[inline]
    pub fn event(&self, kind: &str, latency_us: u64, ack_pps: f64, queue: usize) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        let line = format!("{now:.1},{kind},{latency_us},{ack_pps:.2},{queue}");
        // std mpsc unbounded: gönderen alıcıyı beklemez (yalnızca küçük bir
        // ayırma yapar); sıcak yolu bloklayan kilit/kanal dolması yok.
        let _ = self.tx.send(line);
    }

    #[inline]
    pub fn opponent(&self, x: i32, y: i32, col: u8, kind: &str) {
        if let Some(tx) = &self.opponent_tx {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            let _ = tx.send(format!("{now:.1},{x},{y},{col},{kind}"));
        }
    }
}
