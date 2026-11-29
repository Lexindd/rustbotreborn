//! Ağsız simülasyon çekirdeği (yalnızca quickbench/sim binary'leri kullanır).
//! Gerçek bot kodunu değiştirmez; sıcak yolu modelleyen sabit boyutlu yapılar.

pub const W: usize = 256;
pub const H: usize = 256;

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 16) as u32
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u32() as usize) % n
    }
}

/// Düz tuval: idx = y*W + x. Koruma alanı bitset.
pub struct Canvas {
    pub cur: Vec<u8>,
    pub target: Vec<u8>,
    protected: Vec<u64>,
}
impl Canvas {
    pub fn new() -> Self {
        Self {
            cur: vec![0; W * H],
            target: vec![0; W * H],
            protected: vec![0; (W * H).div_ceil(64)],
        }
    }
    #[inline]
    pub fn index(x: i32, y: i32) -> usize {
        y as usize * W + x as usize
    }
    #[inline]
    pub fn target_at(&self, x: i32, y: i32) -> u8 {
        self.target[Self::index(x, y)]
    }
    #[inline]
    pub fn cur_at(&self, x: i32, y: i32) -> u8 {
        self.cur[Self::index(x, y)]
    }
    #[inline]
    pub fn set_cur(&mut self, x: i32, y: i32, c: u8) {
        self.cur[Self::index(x, y)] = c;
    }
    #[inline]
    pub fn is_protected(&self, x: i32, y: i32) -> bool {
        let i = Self::index(x, y);
        self.protected[i / 64] & (1u64 << (i % 64)) != 0
    }
    #[inline]
    pub fn protect(&mut self, x: i32, y: i32) {
        let i = Self::index(x, y);
        self.protected[i / 64] |= 1u64 << (i % 64);
    }
    pub fn fill_target(&mut self, seed: u64) {
        let mut rng = Rng::new(seed);
        for i in 0..self.target.len() {
            self.target[i] = (rng.next_u32() % 32) as u8;
        }
        self.cur.copy_from_slice(&self.target);
    }
}

/// Önceden ayrılmış SPSC halka tampon (tek üretici/tek tüketici modeli).
pub struct RepairRing {
    buf: Vec<(i32, i32, u8)>,
    head: usize,
    len: usize,
}
impl RepairRing {
    pub fn new(cap: usize) -> Self {
        Self {
            buf: vec![(0, 0, 0); cap],
            head: 0,
            len: 0,
        }
    }
    #[inline]
    pub fn push(&mut self, x: i32, y: i32, c: u8) -> bool {
        if self.len == self.buf.len() {
            return false;
        }
        let idx = (self.head + self.len) % self.buf.len();
        self.buf[idx] = (x, y, c);
        self.len += 1;
        true
    }
    #[inline]
    pub fn pop(&mut self) -> Option<(i32, i32, u8)> {
        if self.len == 0 {
            return None;
        }
        let v = self.buf[self.head];
        self.head = (self.head + 1) % self.buf.len();
        self.len -= 1;
        Some(v)
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    /// Strateji karşılaştırması için: en yeni onarımı al.
    #[inline]
    pub fn pop_last(&mut self) -> Option<(i32, i32, u8)> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        let idx = (self.head + self.len) % self.buf.len();
        Some(self.buf[idx])
    }
}

/// Bayt dilimi üzerinde elle ayrıştırma: `42["p",[[x,y,c]]]`.
/// Hata durumunda çağıran genel ayrıştırıcıya düşer (None).
#[inline]
pub fn parse_event(bytes: &[u8]) -> Option<(i32, i32, u8)> {
    let mut nums = [0u32; 3];
    let mut n = 0;
    let mut i = 0;
    let mut neg = false;
    let mut in_num = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            let d = (b - b'0') as u32;
            if n < 3 {
                nums[n] = nums[n].wrapping_mul(10).wrapping_add(d);
                in_num = true;
            }
        } else if b == b'-' && !in_num {
            neg = true;
        } else if in_num {
            if neg {
                nums[n] = nums[n].wrapping_neg();
                neg = false;
            }
            n += 1;
            in_num = false;
            if n == 3 {
                break;
            }
        }
        i += 1;
    }
    if in_num {
        if neg {
            nums[n] = nums[n].wrapping_neg();
        }
        n += 1;
    }
    if n < 3 {
        return None;
    }
    Some((nums[0] as i32, nums[1] as i32, nums[2] as u8))
}

/// Önceden hazırlanmış paket şablonuna koordinat/renk yazar.
#[inline]
pub fn write_packet(out: &mut [u8], x: i32, y: i32, c: u8) -> Option<usize> {
    const PREFIX: &[u8] = b"42[\"p\",[[";
    const SUFFIX: &[u8] = b",1]]]";
    if out.len() < PREFIX.len() + SUFFIX.len() + 12 {
        return None;
    }
    let mut i = 0;
    out[i..i + PREFIX.len()].copy_from_slice(PREFIX);
    i += PREFIX.len();
    i = write_int(out, i, x);
    out[i] = b',';
    i += 1;
    i = write_int(out, i, y);
    out[i] = b',';
    i += 1;
    i = write_int(out, i, c as i32);
    out[i..i + SUFFIX.len()].copy_from_slice(SUFFIX);
    i += SUFFIX.len();
    Some(i)
}

#[inline]
fn write_int(out: &mut [u8], mut i: usize, mut v: i32) -> usize {
    if v < 0 {
        out[i] = b'-';
        i += 1;
        v = v.wrapping_neg();
    }
    let mut digits = [0u8; 10];
    let mut n = 0;
    loop {
        digits[n] = b'0' + (v % 10) as u8;
        n += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        out[i] = digits[n];
        i += 1;
    }
    i
}

/// Mutlak deadline pacer modeli (telafi burst'ü sınırlı).
pub struct Pacer {
    pub interval_ns: u128,
    next: u128,
    pub last_gap_ns: u128,
    times: std::collections::VecDeque<u128>,
    window_cap: usize,
}
impl Pacer {
    pub fn new(target_pps: f64) -> Self {
        let interval = (1_000_000_000.0 / target_pps) as u128;
        Self {
            interval_ns: interval,
            next: 0,
            last_gap_ns: interval,
            times: std::collections::VecDeque::with_capacity(128),
            window_cap: target_pps as usize,
        }
    }
    pub fn arm(&mut self, now_ns: u128) -> u128 {
        while self
            .times
            .front()
            .is_some_and(|t| now_ns.saturating_sub(*t) >= 1_000_000_000)
        {
            self.times.pop_front();
        }
        if self.next == 0 {
            self.next = now_ns + self.interval_ns;
        }
        let mut wait = self.next.saturating_sub(now_ns);
        if wait > self.interval_ns * 2 {
            wait = self.interval_ns;
            self.next = now_ns + wait;
        }
        // 1 sn'lik kayar pencerede hedef sayıyı ASLA aşma (limit cezası).
        if self.times.len() >= self.window_cap {
            let earliest = self.times.front().copied().unwrap_or(now_ns) + 1_000_000_000;
            wait = wait.max(earliest.saturating_sub(now_ns));
            self.next = now_ns + wait;
        }
        self.last_gap_ns = wait;
        let planned = now_ns.saturating_add(wait);
        self.times.push_back(planned);
        self.next += self.interval_ns;
        wait
    }
}
