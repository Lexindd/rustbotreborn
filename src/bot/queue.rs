//! Pixel queue + PPS band-lock pacer.
//! Port of `bot/PixelQueue.js` (ADIM 66..175 behaviour preserved):
//!  - self-correcting pacer locked to `target_pps` with measured overhead
//!  - rolling-window burst guard
//!  - position dedup index with FRONT priority promotion
//!  - skip-ahead batch resolution handled by the bot core

use hashbrown::HashMap;
use std::collections::VecDeque;

use crate::bot::protector::{PixelData, QueuedPixel};
use crate::config::{PacerConfig, QueueConfig};

#[inline]
pub fn pos_key(x: i32, y: i32) -> u64 {
    ((x as u64) << 32) | (y as u64 & 0xFFFF_FFFF)
}

/// JS `validateCoord` / `validatePixelData`.
pub fn validate_pixel(data: &PixelData, max_coord: i64) -> bool {
    let coord_ok =
        data.x >= 0 && data.y >= 0 && (data.x as i64) < max_coord && (data.y as i64) < max_coord;
    let col_ok = (0..=255).contains(&data.col);
    let brush_ok = (1..=4).contains(&data.brush);
    coord_ok && col_ok && brush_ok
}

/// Ordered queue storage: `order` holds ids, `map` holds pixels. This gives
/// O(1) dedup updates (JS keeps object references) while preserving order.
pub struct PixelQueue {
    pub cfg: QueueConfig,
    order: VecDeque<u64>,
    map: HashMap<u64, QueuedPixel>,
    next_id: u64,
    /// pos_key -> id (JS `_queueIndex`).
    index: HashMap<u64, u64>,
    pub paused: bool,
    paused_queue: Vec<QueuedPixel>,
    /// JS `resendQueue` (war-deferred pixels).
    pub resend_queue: VecDeque<PixelData>,
    /// JS `sendAfterWarDone`.
    pub send_after_war_done: Vec<PixelData>,
    // ---- options (JS configureQueue defaults) ----
    pub dedup_enabled: bool,
    pub preclaim_enabled: bool,
    /// JS `configureQueue({ rateFloor })` — rate tabanı koruması (rezerv).
    #[allow(dead_code)]
    pub enforce_rate_floor: bool,
}

impl PixelQueue {
    pub fn new(cfg: QueueConfig) -> Self {
        Self {
            cfg,
            order: VecDeque::with_capacity(4096),
            map: HashMap::with_capacity(8192),
            next_id: 1,
            index: HashMap::with_capacity(8192),
            paused: false,
            paused_queue: Vec::with_capacity(1024),
            resend_queue: VecDeque::with_capacity(512),
            send_after_war_done: Vec::with_capacity(512),
            dedup_enabled: true,
            preclaim_enabled: true,
            enforce_rate_floor: true,
        }
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// JS `addToSendQueue` — includes dedup merge + FRONT promotion.
    /// `resolve_chain` merging is expressed by the caller-provided closure so
    /// resolve ownership stays simple: when an existing entry absorbs the new
    /// order, `on_merged(prev_resolve_slot)` lets the caller chain callbacks.
    /// Returns true when the pixel was accepted (queued/merged).
    pub fn add_to_send_queue(&mut self, mut p: QueuedPixel) -> bool {
        if !validate_pixel(&p.data, self.cfg.max_coord) {
            log::warn!("~~WARN~~ Invalid pixel data rejected: {:?}", p.data);
            return false;
        }

        if self.paused {
            self.paused_queue.push(p);
            return true;
        }

        // Dedup: same coordinate waiting -> update instead of duplicating.
        if self.dedup_enabled && !p.data.force && !p.requeued {
            let key = p.data.key();
            let existing_id = self.index.get(&key).copied();
            if let Some(id) = existing_id {
                // Sadece index'in işaret ettiği piksel HÂLÂ kuyruktaysa merge
                // et; bayat kayıt ise temizleyip normal ekleme yap (piksel
                // yutma!). Bayat kayıtlar timeout->requeueFront döngüsünde
                // oluşabilir.
                let merged = match self.map.get_mut(&id) {
                    Some(existing) => {
                        existing.data.col = p.data.col;
                        existing.data.protect = existing.data.protect || p.data.protect;
                        // ---- ACIK FIX: resolve zinciri ----
                        // Merge edilen yeni emrin resolve'u artik HICBIR
                        // ZAMAN kaybolmaz; onceki ile ZINCIRLENIR (ikisi de
                        // calisir). Eski davranista incoming resolve dusuyor
                        // ve sayaç siziyordu -> cycle hang.
                        if let Some(new_res) = p.resolve.take() {
                            let mut prev = existing.resolve.take();
                            existing.resolve = Some(Box::new(move |r| {
                                if let Some(f) = prev.take() {
                                    f(r.clone());
                                }
                                new_res(r);
                            }));
                        }
                        true
                    }
                    None => false,
                };
                if merged {
                    // FRONT priority promotion (JS ADIM: öncelik yükseltme)
                    if p.data.side == 0 {
                        self.promote_to_front(id);
                    }
                    return true;
                }
                self.index.remove(&key);
            }
            self.index.insert(key, self.next_id);
        }

        let id = self.next_id;
        self.next_id += 1;
        match p.data.side {
            0 => {
                self.order.push_front(id);
                self.map.insert(id, p);
            }
            _ => {
                self.order.push_back(id);
                self.map.insert(id, p);
            }
        }
        true
    }

    fn promote_to_front(&mut self, id: u64) {
        if let Some(pos) = self.order.iter().position(|x| *x == id) {
            if pos > 0 {
                self.order.remove(pos);
                self.order.push_front(id);
            }
        }
    }

    /// JS `requeueFront` — timeout path; never duplicates when already queued.
    pub fn requeue_front(&mut self, mut qp: QueuedPixel) {
        let key = qp.data.key();
        if self.dedup_enabled && self.index.contains_key(&key) {
            return;
        }
        if self.dedup_enabled {
            self.index.insert(key, self.next_id);
        }
        qp.requeued = true;
        let id = self.next_id;
        self.next_id += 1;
        self.order.push_front(id);
        self.map.insert(id, qp);
    }

    /// Savunma modu rotasyonu icin: resolve'unu koruyarak sona ekler.
    #[allow(dead_code)]
    pub fn push_back_raw(&mut self, qp: QueuedPixel) {
        let id = self.next_id;
        self.next_id += 1;
        let key = qp.data.key();
        if self.dedup_enabled && !qp.requeued {
            self.index.insert(key, id);
        }
        self.order.push_back(id);
        self.map.insert(id, qp);
    }

    pub fn peek_front_data(&self) -> Option<&PixelData> {
        self.order
            .front()
            .and_then(|id| self.map.get(id))
            .map(|q| &q.data)
    }

    pub fn pop_front(&mut self) -> Option<QueuedPixel> {
        let id = self.order.pop_front()?;
        let qp = self.map.remove(&id)?;
        // Index'i koşulsuz senkronize et: requeued pikseller de indexlenmiş
        // olabilir (requeueFront). Bayat kayıt bırakmak sonraki eklemeleri
        // bozar.
        if self.index.get(&qp.data.key()) == Some(&id) {
            self.index.remove(&qp.data.key());
        }
        Some(qp)
    }

    /// JS `clearQueue` — returns queued pixels so callers can resolve them.
    pub fn clear_queue(&mut self) -> Vec<QueuedPixel> {
        self.index.clear();
        self.order.clear();
        let drained: Vec<QueuedPixel> = self.map.drain().map(|(_, v)| v).collect();
        drained
    }

    /// JS `pause`.
    pub fn pause(&mut self) {
        self.paused = true;
        let drained: Vec<QueuedPixel> = self
            .order
            .drain(..)
            .filter_map(|id| self.map.remove(&id))
            .collect();
        self.index.clear();
        self.paused_queue.extend(drained);
    }

    /// JS `start` — merges pausedQueue back through dedup.
    pub fn start(&mut self) {
        self.paused = false;
        let merged = std::mem::take(&mut self.paused_queue);
        for p in merged {
            self.add_to_send_queue(p);
        }
    }

    /// JS `sendWarPackets`.
    pub fn send_war_packets(&mut self) {
        let war = std::mem::take(&mut self.send_after_war_done);
        for px in war {
            self.resend_queue.push_back(px);
        }
    }
}

// ------------------------------------------------------------------ //
// Pacer                                                              //
// ------------------------------------------------------------------ //

/// PPS band-lock pacer + burst guard (JS `_recordSend` / `_burstGuardDelay`).
pub struct Pacer {
    pub cfg: PacerConfig,
    timestamps: VecDeque<f64>,
    pace_start: Option<f64>,
    pace_count: f64,
    pub next_gap: Option<f64>,
    /// Bir sonraki gönderimin mutlak hedef anı (SystemTime ms). Eşit aralık
    /// için pump bu değeri kullanır; overhead telafisi burst'e dönüşmez.
    pub next_send_at: Option<f64>,
    pub overhead: f64,
    last_record_at: Option<f64>,
    last_delay_ms: Option<f64>,
    last_interval_ms: Option<f64>,
    pub pace_pps: f64,
    pub burst_guard_hits: u32,
    pub draw_sent: u64,
    pub protect_sent: u64,
}

impl Pacer {
    pub fn new(cfg: PacerConfig) -> Self {
        Self {
            overhead: cfg.initial_overhead_ms,
            cfg,
            timestamps: VecDeque::new(),
            pace_start: None,
            pace_count: 0.0,
            next_gap: None,
            next_send_at: None,
            last_record_at: None,
            last_delay_ms: None,
            last_interval_ms: None,
            pace_pps: 0.0,
            burst_guard_hits: 0,
            draw_sent: 0,
            protect_sent: 0,
        }
    }

    fn prune_window(&mut self, now: f64) {
        let window = self.cfg.burst_window_ms as f64;
        while let Some(&front) = self.timestamps.front() {
            if now - front > window {
                self.timestamps.pop_front();
            } else {
                break;
            }
        }
    }

    /// JS `_burstGuardDelay`.
    pub fn burst_guard_delay(&mut self, now: f64, server_rate: f64) -> f64 {
        self.prune_window(now);
        let target_allowed = self.cfg.max_pps.max(1.0).round();
        let rate_allowed = if server_rate > 0.0 {
            (self.cfg.burst_window_ms as f64 / server_rate.clamp(10.0, 100.0)).ceil()
        } else {
            (self.cfg.burst_window_ms as f64 / self.cfg.target_pps.max(1.0)).ceil()
        };
        let rate_clamped = rate_allowed.min(self.cfg.burst_guard_max_pps);
        let allowed = target_allowed.max(rate_clamped);
        if self.timestamps.len() as f64 > allowed {
            self.burst_guard_hits += 1;
            let first = *self.timestamps.front().unwrap_or(&now);
            return (self.cfg.burst_window_ms as f64 - (now - first) + 1.0).max(0.0);
        }
        0.0
    }

    /// JS `_recordSend` — records a send and computes the next inter-pixel gap.
    pub fn record_send(&mut self, now: f64, was_protect: bool) {
        if was_protect {
            self.protect_sent += 1;
        } else {
            self.draw_sent += 1;
        }

        self.prune_window(now);

        // Long idle (>1s) resets pacing phase — stale plan avoidance.
        if self.timestamps.is_empty() {
            self.pace_start = Some(now);
            self.pace_count = 0.0;
            self.last_record_at = None;
            self.last_delay_ms = None;
            self.last_interval_ms = None;
        }

        // Overhead measurement: real interval minus planned delay.
        if let (Some(last), Some(delay)) = (self.last_record_at, self.last_delay_ms) {
            let iv = now - last;
            self.last_interval_ms = Some(iv);
            let ov = iv - delay;
            if ov > -5.0 && ov < 20.0 {
                let w = if ov < self.overhead { 0.5 } else { 0.3 };
                self.overhead = self.overhead * (1.0 - w) + ov * w;
            }
        }

        // Short-gap phase reset (ADIM 74): >50ms hole restarts clean rhythm.
        if let Some(iv) = self.last_interval_ms {
            if iv > self.cfg.phase_reset_gap_ms {
                self.pace_start = Some(now);
                self.pace_count = 0.0;
            }
        }

        self.last_record_at = Some(now);
        self.timestamps.push_back(now);
        // Memory safety trim (JS: >512 -> splice(0,256)).
        if self.timestamps.len() > self.cfg.timestamps_cap {
            let trim = self.cfg.timestamps_trim.min(self.timestamps.len());
            self.timestamps.drain(0..trim);
        }

        // PPS measurement over the window.
        let window = self.cfg.burst_window_ms as f64;
        self.pace_pps = self
            .timestamps
            .iter()
            .rev()
            .take_while(|&&t| now - t <= window)
            .count() as f64;

        // ---- MUTLAK ZAMAN IZGARASI ----
        // Her gonderim ideaI izgaraya kilitle: slot_N = pace_start + N*gap.
        // GERIDE KALINCA 0-DELAY PATLAMASI YAPILMAZ: kume gonderimler
        // sunucunun burst dedektorunu tetikleyip sessiz droplara -> "70'e
        // kilitlenme" olum dongusune yol aciyordu. Bunun yerine izgara
        // simdiye hizalanir ve temiz 11.11ms ritimle devam edilir.
        if self.pace_start.is_none() {
            self.pace_start = Some(now);
        }
        self.pace_count += 1.0;
        let target_gap = 1000.0 / self.cfg.target_pps;
        let ideal = self.pace_start.unwrap_or(now) + self.pace_count * target_gap;
        let mut gap = ideal - now;
        if gap <= 0.0 {
            // Geciken slot: en fazla BIR slot telafi (burst yok). Izgarayi
            // simdiye hizala, sonraki iletim tam bir aralik sonra.
            self.pace_start = Some(now);
            self.pace_count = 1.0;
            gap = target_gap;
        } else if gap > target_gap + 0.5 {
            // Birden fazla slot bos gecmedi: fazla krediyi sil (telafi <= 1 slot).
            self.pace_start = Some(now);
            self.pace_count = 1.0;
            gap = target_gap;
        }
        let cap = 1000.0 / self.cfg.min_pps.max(1.0);
        if gap > cap {
            gap = cap; // birden fazla slot geriden gitme
        }

        self.last_delay_ms = Some(gap);
        self.next_gap = Some(gap);
        self.next_send_at = Some(now + gap);
    }

    /// Son ölçülen gerçek gönderim aralığı (ms) — teşhis.
    pub fn last_interval(&self) -> Option<f64> {
        self.last_interval_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::protector::{PixelData, QueuedPixel, ResolveFn};

    fn px(x: i32, y: i32) -> PixelData {
        PixelData {
            x,
            y,
            col: 1,
            brush: 1,
            protect: false,
            wars: false,
            force: false,
            side: 1,
        }
    }
    fn qp(x: i32, y: i32) -> QueuedPixel {
        QueuedPixel {
            data: px(x, y),
            speed: 0.0,
            requeued: false,
            null_retry: 0,
            resolve: None,
        }
    }

    #[test]
    fn dedup_merge_then_pop_leaves_no_stale_index() {
        let mut q = PixelQueue::new(Default::default());
        q.requeue_front(qp(5, 5));
        assert_eq!(q.len(), 1);

        // same coordinate -> merge (no duplicate)
        q.add_to_send_queue(qp(5, 5));
        assert_eq!(q.len(), 1);

        let popped = q.pop_front().expect("pixel present");
        assert_eq!(popped.data.x, 5);
        assert!(q.is_empty());

        // regression: previously a stale index entry silently dropped this add
        q.add_to_send_queue(qp(5, 5));
        assert_eq!(q.len(), 1, "stale dedup index dropped a fresh pixel");
    }
}
