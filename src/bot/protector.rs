//! Pixel protection. Port of `util/Protector.js` including the repair
//! cooldown (ADIM 171), LRU bound (ADIM 175) and FRONT-side repairs.

use hashbrown::HashMap;
use std::collections::VecDeque;

use crate::bot::stats::now_ms;
use crate::config::ProtectionConfig;
use crate::pixel::color;

#[inline]
pub fn pos_key(x: i32, y: i32) -> u64 {
    ((x as u64) << 32) | (y as u64 & 0xFFFF_FFFF)
}

/// A queued pixel order (JS `queuedPixel`).
pub struct QueuedPixel {
    pub data: PixelData,
    pub speed: f64,
    /// JS `_requeued` — suppresses dedup merging for re-added pixels.
    pub requeued: bool,
    /// JS `_nullRetry` counter.
    pub null_retry: u32,
    pub resolve: Option<ResolveFn>,
}

pub type ResolveFn = Box<dyn FnOnce(ResolveResult) + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelData {
    pub x: i32,
    pub y: i32,
    pub col: i32,
    pub brush: i32,
    pub protect: bool,
    pub wars: bool,
    pub force: bool,
    /// 0 = FRONT, 1 = BACK (JS QueueSide).
    pub side: u8,
}

impl PixelData {
    pub fn key(&self) -> u64 {
        pos_key(self.x, self.y)
    }
}

#[derive(Clone)]
pub struct ResolveResult {
    #[allow(dead_code)]
    pub pixel: PixelData,
    #[allow(dead_code)]
    pub old_color: Option<u16>,
}

pub struct Protector {
    cfg: ProtectionConfig,
    /// pos_key -> protected colour.
    protected_pixels: HashMap<u64, u16>,
    /// Repair cooldown map + insertion order (JS `_lastRepairAt`).
    last_repair_at: HashMap<u64, f64>,
    repair_order: VecDeque<u64>,
    /// CEKISME takibi: pos_key -> (flap_sayisi, son_flap_ts).
    flips: HashMap<u64, (u32, f64)>,
}

impl Protector {
    pub fn new(cfg: ProtectionConfig) -> Self {
        Self {
            cfg,
            protected_pixels: HashMap::with_capacity(16384),
            last_repair_at: HashMap::with_capacity(10000),
            repair_order: VecDeque::new(),
            flips: HashMap::with_capacity(4096),
        }
    }

    /// JS `updateProtection` (send_pixel doğrudan dallanır; rezerv).
    #[allow(dead_code)]
    pub fn update_protection(&mut self, protect: bool, x: i32, y: i32, col: i32) {
        if protect {
            self.protect(x, y, col, true);
        } else {
            self.unprotect(x, y);
        }
    }

    /// JS `protect` — registers a pixel for protection. Returns true when the
    /// map changed (used for the `protected` statistic).
    pub fn protect(&mut self, x: i32, y: i32, col: i32, replace_protection: bool) -> bool {
        if !(0..=255).contains(&col) || x < 0 || y < 0 {
            return false;
        }
        let key = pos_key(x, y);
        let existing = self.protected_pixels.get(&key).copied();
        if let Some(existing_col) = existing {
            if !replace_protection {
                return false;
            }
            if existing_col == col as u16 {
                return false;
            }
        }
        self.protected_pixels.insert(key, col as u16);
        existing.is_none()
    }

    /// JS `unprotect`. Returns true when a protection was removed.
    pub fn unprotect(&mut self, x: i32, y: i32) -> bool {
        self.protected_pixels.remove(&pos_key(x, y)).is_some()
    }

    /// JS `unprotectAll`.
    pub fn unprotect_all(&mut self) -> usize {
        let n = self.protected_pixels.len();
        self.protected_pixels.clear();
        n
    }

    pub fn get_protected_color(&self, x: i32, y: i32) -> Option<u16> {
        self.protected_pixels.get(&pos_key(x, y)).copied()
    }

    /// Sicak bolge sorgusu: koordinat yakin zamanda tamir edildiyse true.
    /// (bas -> yikilir -> tamir = 2 slot/px israfini onler)
    #[allow(dead_code)]
    pub fn is_hot(&self, x: i32, y: i32, now_ms: f64, within_ms: f64) -> bool {
        match self.last_repair_at.get(&pos_key(x, y)) {
            Some(&t) => now_ms - t < within_ms,
            None => false,
        }
    }

    /// Cekismeli mi? (flap sayisi esigi asti ve window icinde)
    #[allow(dead_code)]
    pub fn is_contested(&self, x: i32, y: i32, now_ms: f64) -> bool {
        match self.flips.get(&pos_key(x, y)) {
            Some((c, t)) => {
                *c >= self.cfg.contest_flip_threshold && now_ms - *t < self.cfg.contest_window_ms
            }
            None => false,
        }
    }

    #[allow(dead_code)]
    pub fn is_protected(&self, x: i32, y: i32) -> bool {
        self.get_protected_color(x, y).is_some()
    }

    /// Bayat cekisme kayitlarini temizle (tick'ten cagrilir).
    pub fn prune_flips(&mut self, now: f64) {
        let w = self.cfg.contest_window_ms * 2.0;
        self.flips.retain(|_, (_, ts)| now - *ts < w);
    }

    pub fn len(&self) -> usize {
        self.protected_pixels.len()
    }

    /// Su an cekismeli (gecici birakilmis) koordinat sayisi.
    pub fn contested_count(&self, now: f64, window_ms: f64) -> usize {
        self.flips
            .values()
            .filter(|(c, t)| *c >= self.cfg.contest_flip_threshold && now - *t < window_ms)
            .count()
    }

    /// Dynamic repair cooldown: `clamp(round(confirmPing * 1.5), 8..20)` ms
    /// (Protector ADIM 171).
    fn cooldown_ms(&self, confirm_ping: f64) -> f64 {
        if confirm_ping > 0.0 {
            (confirm_ping * self.cfg.repair_cooldown_ping_factor)
                .round()
                .clamp(
                    self.cfg.repair_cooldown_min_ms,
                    self.cfg.repair_cooldown_max_ms,
                )
        } else {
            12.0 // JS fallback when ping unknown
        }
    }

    /// JS `detectPixels` — inspects incoming PIXEL packets and produces repair
    /// orders for protected pixels that were overwritten by others.
    pub fn detect_pixels(&mut self, pixels: &[[i32; 3]], confirm_ping: f64) -> Vec<PixelData> {
        // Korunan piksel yoksa tarama yapma — yogun board'da her PIXEL
        // paketinde binlerce gereksiz lookup'u engeller.
        if self.protected_pixels.is_empty() {
            return Vec::new();
        }
        let now = now_ms();
        let cooldown = self.cooldown_ms(confirm_ping);
        let mut repairs = Vec::with_capacity(pixels.len().min(64));
        for px in pixels {
            let (x, y, col) = (px[0], px[1], px[2]);
            let Some(protect_color) = self.get_protected_color(x, y) else {
                continue;
            };
            if protect_color == col as u16 {
                continue;
            }
            // ---- CEKISME SAYACI (savunma modu tetikleyicisi) ----
            // Ayni koordinat kisa surede tekrar yikiliyorsa flap sayaci artar;
            // esik asilinca cekirdek SAVUNMA MODU'na gecer (cizim durur, tam
            // bant tamire). Pikseller ASLA birakilmaz.
            let fentry = self.flips.entry(pos_key(x, y)).or_insert((0u32, 0.0));
            if now - fentry.1 < self.cfg.contest_window_ms {
                fentry.0 += 1;
            } else {
                fentry.0 = 1;
            }
            fentry.1 = now;
            let key = pos_key(x, y);
            if let Some(&last) = self.last_repair_at.get(&key) {
                if now - last < cooldown {
                    continue;
                }
                self.last_repair_at.remove(&key);
                // keep insertion order tidy
                if let Some(pos) = self.repair_order.iter().position(|k| *k == key) {
                    self.repair_order.remove(pos);
                }
            }
            self.last_repair_at.insert(key, now);
            self.repair_order.push_back(key);
            // LRU eviction (ADIM 175)
            while self.last_repair_at.len() > self.cfg.repair_map_max_entries {
                if let Some(oldest) = self.repair_order.pop_front() {
                    self.last_repair_at.remove(&oldest);
                } else {
                    break;
                }
            }
            repairs.push(PixelData {
                x,
                y,
                col: protect_color as i32,
                protect: true,
                brush: 1,
                wars: false,
                force: false,
                side: if self.cfg.front_repairs { 0 } else { 1 },
            });
        }
        repairs
    }

    /// Colour constant kept local to avoid an extra import in match arms.
    #[allow(dead_code)]
    pub const OCEAN: u16 = color::OCEAN;
}
