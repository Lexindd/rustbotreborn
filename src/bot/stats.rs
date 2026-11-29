//! Bot statistics. Mirrors `util/data/Statistics.js` defaultStatistics and
//! the per-second deltas computed in electron.js's statsInterval.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug)]
pub struct Stats {
    /// pixels confirmed placed by the server.
    pub placed: u64,
    /// Sunucu onay yankılarından hesaplanan son 1 sn pps.
    pub ack_pps: f64,
    /// pixels sent to the server.
    pub attempted: u64,
    /// pixels that timed out waiting for confirmation.
    pub failed: u64,
    pub first_time_ms: Option<f64>,
    pub last_pos: [i32; 2],
    pub colors: [u64; 256],
    pub repaired: u64,
    pub last_repair_ms: Option<f64>,
    pub socket_sent: u64,
    pub socket_received: u64,
    pub session_errors: u64,
    pub begin_time_ms: Option<f64>,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            placed: 0,
            ack_pps: 0.0,
            attempted: 0,
            failed: 0,
            first_time_ms: None,
            last_pos: [0, 0],
            colors: [0; 256],
            repaired: 0,
            last_repair_ms: None,
            socket_sent: 0,
            socket_received: 0,
            session_errors: 0,
            begin_time_ms: None,
        }
    }
}

/// Shared draw-pending counter used to detect `draw_finished`
/// (JS: `await bot.finishQueue()` after drawImage).
#[derive(Debug, Clone)]
pub struct DrawPending(pub Arc<AtomicUsize>);

impl DrawPending {
    pub fn new() -> Self {
        Self(Arc::new(AtomicUsize::new(0)))
    }
    pub fn add(&self, n: usize) {
        self.0.fetch_add(n, Ordering::SeqCst);
    }
    /// Mevcut bekleyen sayisi.
    #[allow(dead_code)]
    pub fn get(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
    /// Decrements; returns true when the counter just reached zero.
    pub fn dec(&self) -> bool {
        self.0
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                if v > 0 {
                    Some(v - 1)
                } else {
                    None
                }
            })
            .ok()
            == Some(0)
    }
}

pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0
}
