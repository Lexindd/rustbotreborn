//! Drawing modes. Ports `util/data/Modes.js` (BaseModes + ModeConfigs +
//! Modes.of / Modes.toSort composition).
//!
//! Coordinates are produced exactly like the JS implementation: the base
//! traversal generates the initial ordering and every selected config
//! transforms that list in user-selected order.

use rand::Rng;

pub type Coord = (u32, u32);

/// JS `pixels` set passed to mode functions (`{width, height, pixels[x][y]}`).
/// `None` = transparent pixel (skipped at draw time).
#[derive(Debug, Clone)]
pub struct PixelSet {
    pub width: usize,
    pub height: usize,
    /// x-major grid: index = x * height + y.
    pub colors: Vec<Option<i32>>,
}

impl PixelSet {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            colors: vec![None; width.saturating_mul(height).max(1)],
        }
    }
    #[inline]
    pub fn get(&self, x: u32, y: u32) -> Option<i32> {
        self.colors
            .get(x as usize * self.height + y as usize)
            .copied()
            .flatten()
    }
    #[inline]
    pub fn set(&mut self, x: u32, y: u32, v: i32) {
        let idx = x as usize * self.height + y as usize;
        if idx < self.colors.len() {
            self.colors[idx] = Some(v);
        }
    }
}

// ---------------------------------------------------------------- //
// Base traversals                                                   //
// ---------------------------------------------------------------- //

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseMode {
    Rows,
    Columns,
    DiagonalTl,
    DiagonalTr,
    Random,
    SquareSpiral,
    CircleSpiral,
    SquareRings,
    Hilbert,
    HamiltonianSnake,
    Human,
    Fibonacci,
    SparseGrid,
    Doodle,
    HumanDoodle,
    Mandelbrot,
    SierpinskiTriangle,
    Kaleidoscope,
    Multiray,
    StraightRays,
    GgText,
}

impl BaseMode {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "ROWS" => Self::Rows,
            "COLUMNS" => Self::Columns,
            "DIAGONAL_TL" => Self::DiagonalTl,
            "DIAGONAL_TR" => Self::DiagonalTr,
            "RANDOM" => Self::Random,
            "SQUARE_SPIRAL" => Self::SquareSpiral,
            "CIRCLE_SPIRAL" => Self::CircleSpiral,
            "SQUARE_RINGS" => Self::SquareRings,
            "HILBERT" => Self::Hilbert,
            "HAMILTONIAN_SNAKE" => Self::HamiltonianSnake,
            "HUMAN" => Self::Human,
            "FIBONACCI" => Self::Fibonacci,
            "SPARSE_GRID" => Self::SparseGrid,
            "DOODLE" => Self::Doodle,
            "HUMAN_DOODLE" => Self::HumanDoodle,
            "MANDELBROT" => Self::Mandelbrot,
            "SIERPINSKI_TRIANGLE" => Self::SierpinskiTriangle,
            "KALEIDOSCOPE" => Self::Kaleidoscope,
            "MULTIRAY" => Self::Multiray,
            "STRAIGHT_RAYS" => Self::StraightRays,
            "GG_TEXT" => Self::GgText,
            _ => return None,
        })
    }

    pub fn generate(&self, px: &PixelSet) -> Vec<Coord> {
        let (w, h) = (px.width as u32, px.height as u32);
        match self {
            // ROWS
            Self::Rows => {
                let mut c = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        c.push((x, y));
                    }
                }
                c
            }
            // COLUMNS
            Self::Columns => {
                let mut c = Vec::with_capacity((w * h) as usize);
                for x in 0..w {
                    for y in 0..h {
                        c.push((x, y));
                    }
                }
                c
            }
            // DIAGONAL_TL
            Self::DiagonalTl => {
                let mut c = Vec::new();
                let max = w + h - 1;
                for d in 0..max {
                    let mut y = 0u32;
                    while y <= d {
                        let x = d - y;
                        if x < w && y < h {
                            c.push((x, y));
                        }
                        y += 1;
                    }
                }
                c
            }
            // DIAGONAL_TR
            Self::DiagonalTr => {
                let mut c = Vec::new();
                let max = w + h - 1;
                for d in 0..max {
                    let mut y = 0u32;
                    while y <= d {
                        let xi = w as i64 - 1 - (d - y) as i64;
                        if xi >= 0 && (xi as u32) < w && y < h {
                            c.push((xi as u32, y));
                        }
                        y += 1;
                    }
                }
                c
            }
            // RANDOM (fisher-yates identical to JS)
            Self::Random => {
                let mut c = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        c.push((x, y));
                    }
                }
                let mut rng = rand::thread_rng();
                if c.len() > 1 {
                    for i in (1..c.len()).rev() {
                        let j = rng.gen_range(0..=i);
                        c.swap(i, j);
                    }
                }
                c
            }
            // SQUARE_SPIRAL
            Self::SquareSpiral => {
                let mut c = Vec::new();
                let (mut x, mut y) = ((w / 2) as i64, (h / 2) as i64);
                let (mut dx, mut dy) = (1i64, 0i64);
                let (mut segment, mut step, mut changes) = (1i64, 0i64, 0i64);
                let total = (w * h) as i64;
                for _ in 0..total {
                    if x >= 0 && (x as u32) < w && y >= 0 && (y as u32) < h {
                        c.push((x as u32, y as u32));
                    }
                    x += dx;
                    y += dy;
                    step += 1;
                    if step == segment {
                        step = 0;
                        let t = dx;
                        dx = -dy;
                        dy = t;
                        changes += 1;
                        if changes & 1 == 0 {
                            segment += 1;
                        }
                    }
                }
                c
            }
            // CIRCLE_SPIRAL
            Self::CircleSpiral => {
                let mut c = Vec::new();
                let cx = (w as f64 / 2.0).floor();
                let cy = (h as f64 / 2.0).floor();
                let mut angle = 0f64;
                let scale = 0.05f64;
                let mut seen = std::collections::HashSet::new();
                loop {
                    let radius = scale * angle;
                    let x = (cx + angle.cos() * radius).floor() as i64;
                    let y = (cy + angle.sin() * radius).floor() as i64;
                    if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                        if radius > w.max(h) as f64 {
                            break;
                        }
                    } else if seen.insert((x, y)) {
                        c.push((x as u32, y as u32));
                    }
                    let step = 1.0 / radius.max(1.0);
                    angle += step;
                }
                c
            }
            // SQUARE_RINGS
            Self::SquareRings => {
                let mut c = Vec::new();
                let (cx, cy) = ((w / 2) as i64, (h / 2) as i64);
                let max = cx.max(cy);
                for r in 0..=max {
                    for x in (cx - r)..=(cx + r) {
                        for y in [cy - r, cy + r] {
                            if x >= 0 && (x as u32) < w && y >= 0 && (y as u32) < h {
                                c.push((x as u32, y as u32));
                            }
                        }
                    }
                    for y in (cy - r + 1)..=(cy + r - 1) {
                        for x in [cx - r, cx + r] {
                            if x >= 0 && (x as u32) < w && y >= 0 && (y as u32) < h {
                                c.push((x as u32, y as u32));
                            }
                        }
                    }
                }
                c
            }
            // HILBERT (d2xy over power-of-two curve, filtered to bounds)
            Self::Hilbert => {
                let mut c = Vec::new();
                if w == 0 || h == 0 {
                    return c;
                }
                let size: u64 = 1 << (w.max(h)).next_power_of_two().trailing_zeros();
                let coord_count = (w * h) as u64;
                let mut generated = 0u64;
                let mut i = 0u64;
                while generated < coord_count {
                    let (x, y) = hilbert_d2xy(size, i);
                    if x < w && y < h {
                        c.push((x, y));
                        generated += 1;
                    }
                    i += 1;
                }
                c
            }
            // HAMILTONIAN_SNAKE — backbite Hamiltonian cycle (JS: very slow).
            Self::HamiltonianSnake => hamiltonian_snake(w as usize, h as usize),
            // HUMAN v3 — dairesel yay karalamaları, açık oval döngüler.
            Self::Human => human_paint(w as usize, h as usize, false),
            // HUMAN_DOODLE — Human Painter + bilinçli duplicate geçişler.
            Self::HumanDoodle => human_paint(w as usize, h as usize, true),
            // FIBONACCI — altın oran spirali açısal sapmasına göre sıralama.
            Self::Fibonacci => {
                let mut c = Vec::new();
                if w == 0 || h == 0 {
                    return c;
                }
                let cx = w as f64 / 2.0;
                let cy = h as f64 / 2.0;
                let phi = (1.0 + 5f64.sqrt()) / 2.0;
                let k = (std::f64::consts::FRAC_PI_2) / phi.ln();
                let mut items: Vec<(f64, f64, Coord)> = Vec::with_capacity((w * h) as usize); // (|dtheta|, r)
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f64 - cx;
                        let dy = y as f64 - cy;
                        let r = (dx * dx + dy * dy).sqrt();
                        let th = dy.atan2(dx);
                        let ts = if r < 0.5 { 0.0 } else { r.ln() * k };
                        let d = th - ts;
                        let two_pi = std::f64::consts::TAU;
                        let d = d - two_pi * (d / two_pi).round();
                        items.push((d.abs(), r, (x, y)));
                    }
                }
                items.sort_by(|a, b| {
                    a.0.partial_cmp(&b.0)
                        .unwrap()
                        .then(a.1.partial_cmp(&b.1).unwrap())
                });
                c.extend(items.into_iter().map(|(_, _, c)| c));
                c
            }
            // SPARSE_GRID — seyrek izgara önce, merkeze yakınlıkla dolgu sonra.
            Self::SparseGrid => {
                let mut c = Vec::new();
                if w == 0 || h == 0 {
                    return c;
                }
                let gap = ((w.min(h) as f64) / 10.0).round().max(3.0) as u32;
                let mut seen = vec![false; (w * h) as usize];
                for y in 0..h {
                    for x in 0..w {
                        if x % gap == 0 || y % gap == 0 {
                            c.push((x, y));
                            seen[(y * w + x) as usize] = true;
                        }
                    }
                }
                let mut rest: Vec<(u32, u32, u32)> = Vec::new();
                for y in 0..h {
                    for x in 0..w {
                        if !seen[(y * w + x) as usize] {
                            let gx = x % gap;
                            let gy = y % gap;
                            let d = gx.min(gap - 1 - gx) + gy.min(gap - 1 - gy);
                            rest.push((x, y, d));
                        }
                    }
                }
                rest.sort_by_key(|r| r.2);
                c.extend(rest.into_iter().map(|(x, y, _)| (x, y)));
                c
            }
            // DOODLE — mulberry(42) seedli karalama; boundary bounce + bresenham.
            Self::Doodle => doodle(w as usize, h as usize),
            // MANDELBROT — iterasyon sayısı azalan (içeriden dışarıya).
            Self::Mandelbrot => {
                let mut c = Vec::new();
                if w == 0 || h == 0 {
                    return c;
                }
                let scale = (w.max(h)) as f64 / 3.0;
                let max_iter = 80u32;
                let mut items: Vec<(u32, Coord)> = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        let cr = (x as f64 - w as f64 / 2.0) / scale - 0.5;
                        let ci = (y as f64 - h as f64 / 2.0) / scale;
                        let (mut zr, mut zi) = (0.0f64, 0.0f64);
                        let mut it = 0u32;
                        while it < max_iter && zr * zr + zi * zi <= 4.0 {
                            let nzr = zr * zr - zi * zi + cr;
                            zi = 2.0 * zr * zi + ci;
                            zr = nzr;
                            it += 1;
                        }
                        items.push((it, (x, y)));
                    }
                }
                items.sort_by_key(|a| std::cmp::Reverse(a.0)); // descending, stable
                c.extend(items.into_iter().map(|(_, c)| c));
                c
            }
            // SIERPINSKI_TRIANGLE — fractal derinliği azalan, dışarıda kalanlar son.
            Self::SierpinskiTriangle => {
                let mut c = Vec::new();
                if w < 2 || h < 2 {
                    return rows_fallback(w, h);
                }
                fn depth(u: f64, v: f64) -> i32 {
                    let (mut u, mut v) = (u, v);
                    let mut d = 0i32;
                    while d < 32 {
                        if u >= 0.5 {
                            u = 2.0 * u - 1.0;
                            v *= 2.0;
                        } else if v >= 0.5 {
                            u *= 2.0;
                            v = 2.0 * v - 1.0;
                        } else if u + v < 0.5 {
                            u *= 2.0;
                            v *= 2.0;
                        } else {
                            return d;
                        }
                        d += 1;
                    }
                    d
                }
                let big_w = (w - 1) as f64;
                let big_h = (h - 1) as f64;
                let mut rest: Vec<(i32, Coord)> = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        let u = x as f64 / big_w;
                        let v = y as f64 / big_h;
                        if u + v <= 1.000_001 {
                            rest.push((depth(u, v), (x, y)));
                        } else {
                            rest.push((-1, (x, y)));
                        }
                    }
                }
                rest.sort_by_key(|a| std::cmp::Reverse(a.0)); // descending, stable
                c.extend(rest.into_iter().map(|(_, c)| c));
                c
            }
            // KALEIDOSCOPE — 8 sektör aynalama; fa sonra r sıralı.
            Self::Kaleidoscope => {
                let mut c = Vec::new();
                if w == 0 || h == 0 {
                    return c;
                }
                let cx = w as f64 / 2.0;
                let cy = h as f64 / 2.0;
                let sectors = 8.0f64;
                let half = std::f64::consts::PI / sectors;
                let mut items: Vec<(f64, f64, Coord)> = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f64 - cx;
                        let dy = y as f64 - cy;
                        let r = (dx * dx + dy * dy).sqrt();
                        let mut a = dy.atan2(dx);
                        let two_pi = std::f64::consts::TAU;
                        a -= two_pi * (a / two_pi).round();
                        let mut sector = (a / (half * 2.0)).floor();
                        if sector < 0.0 {
                            sector += sectors;
                        }
                        let mut fa = a - sector * half * 2.0;
                        if fa > half {
                            fa = half * 2.0 - fa;
                        }
                        items.push((fa, r, (x, y)));
                    }
                }
                items.sort_by(|p, q| {
                    p.0.partial_cmp(&q.0)
                        .unwrap()
                        .then(p.1.partial_cmp(&q.1).unwrap())
                });
                c.extend(items.into_iter().map(|(_, _, c)| c));
                c
            }
            // MULTIRAY — 8 yönlü ışın; yön sonra mesafe sıralı (eşzamanlı büyür).
            Self::Multiray => {
                let mut c = Vec::new();
                if w == 0 || h == 0 {
                    return c;
                }
                let cx = w as f64 / 2.0;
                let cy = h as f64 / 2.0;
                const DIRS: [[f64; 2]; 8] = [
                    [1.0, 0.0],
                    [-1.0, 0.0],
                    [0.0, 1.0],
                    [0.0, -1.0],
                    [1.0, 1.0],
                    [-1.0, 1.0],
                    [1.0, -1.0],
                    [-1.0, -1.0],
                ];
                let mut items: Vec<(usize, f64, Coord)> = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f64 - cx;
                        let dy = y as f64 - cy;
                        let r = (dx * dx + dy * dy).sqrt();
                        let mut best = 0usize;
                        let mut bd = f64::INFINITY;
                        for (d, dir) in DIRS.iter().enumerate() {
                            let nx = dx * dir[1] - dy * dir[0];
                            let ny = dx * dir[0] + dy * dir[1];
                            let dist = ny.atan2(nx).abs();
                            if dist < bd {
                                bd = dist;
                                best = d;
                            }
                        }
                        items.push((best, r, (x, y)));
                    }
                }
                items.sort_by(|p, q| p.0.cmp(&q.0).then(p.1.partial_cmp(&q.1).unwrap()));
                c.extend(items.into_iter().map(|(_, _, c)| c));
                c
            }
            // STRAIGHT_RAYS — 7 Bresenham çizgi eşzamanlı uzar, kalan satır dolgusu.
            Self::StraightRays => straight_rays(w as usize, h as usize),
            // GG_TEXT — blok bazlı GG damgası (ADIM 125).
            Self::GgText => {
                let pattern = [
                    [1u8, 1, 1, 0, 1, 1, 1],
                    [1, 0, 0, 0, 1, 0, 0],
                    [1, 0, 1, 0, 1, 0, 1],
                    [1, 1, 1, 0, 1, 1, 1],
                ];
                let (gw, gh) = (9usize, 6usize);
                let mut c = Vec::new();
                let (wu, hu) = (w as usize, h as usize);
                let mut by = 0usize;
                while by < hu {
                    let mut bx = 0usize;
                    while bx < wu {
                        for (y, row) in pattern.iter().enumerate() {
                            for (x, cell) in row.iter().enumerate() {
                                if *cell == 1 {
                                    let px = bx + x;
                                    let py = by + y;
                                    if px < wu && py < hu {
                                        c.push((px as u32, py as u32));
                                    }
                                }
                            }
                        }
                        bx += gw;
                    }
                    by += gh;
                }
                c
            }
        }
    }
}

fn hilbert_d2xy(n: u64, mut d: u64) -> (u32, u32) {
    let (mut x, mut y) = (0u64, 0u64);
    let mut t = d;
    let mut s = 1u64;
    while s < n {
        let rx = 1 & (t >> 1);
        let ry = 1 & (t ^ rx);
        // rot(n, &mut x, &mut y, rx, ry)
        if ry == 0 {
            if rx == 1 {
                x = s - 1 - x;
                y = s - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += s * rx;
        y += s * ry;
        t >>= 2;
        s <<= 1;
    }
    d = 0; // silence potential unused warning pattern parity with JS
    let _ = d;
    (x as u32, y as u32)
}

// ---------------------------------------------------------------- //
// Mode configs                                                      //
// ---------------------------------------------------------------- //

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeConfig {
    Reverse,
    Rotate,
    Checkered,
    Checkered3Px,
    Snake,
    AngleCw,
    AngleCcw,
    CentralSort,
    DiamondSort,
    ReverseRows,
    ShuffleRows,
    ShuffleColumns,
    Mirror,
    SortByColor,
}

impl ModeConfig {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "REVERSE" => Self::Reverse,
            "ROTATE" => Self::Rotate,
            "CHECKERED" => Self::Checkered,
            "CHECKERED_3PX" => Self::Checkered3Px,
            "SNAKE" => Self::Snake,
            "ANGLE_CW" => Self::AngleCw,
            "ANGLE_CCW" => Self::AngleCcw,
            "CENTRAL_SORT" => Self::CentralSort,
            "DIAMOND_SORT" => Self::DiamondSort,
            "REVERSE_ROWS" => Self::ReverseRows,
            "SHUFFLE_ROWS" => Self::ShuffleRows,
            "SHUFFLE_COLUMNS" => Self::ShuffleColumns,
            "MIRROR" => Self::Mirror,
            "SORT_BY_COLOR" => Self::SortByColor,
            _ => return None,
        })
    }

    pub fn apply(&self, coords: Vec<Coord>, px: &PixelSet, base: BaseMode) -> Vec<Coord> {
        match self {
            Self::Reverse => {
                let mut c = coords;
                c.reverse();
                c
            }
            // ROTATE: default center + 90 degrees clockwise (JS defaults).
            Self::Rotate => {
                let cx = (px.width / 2) as f64;
                let cy = (px.height / 2) as f64;
                let angle = std::f64::consts::FRAC_PI_2;
                let (cos, sin) = (angle.cos(), angle.sin());
                coords
                    .into_iter()
                    .map(|(x, y)| {
                        let dx = x as f64 - cx;
                        let dy = y as f64 - cy;
                        let rx = (cx + dx * cos - dy * sin).round();
                        let ry = (cy + dx * sin + dy * cos).round();
                        (rx.max(0.0) as u32, ry.max(0.0) as u32)
                    })
                    .collect()
            }
            // CHECKERED: even parity first, odd second.
            Self::Checkered => {
                let mut first = Vec::new();
                let mut second = Vec::new();
                for c in coords {
                    if (c.0 + c.1) & 1 == 1 {
                        second.push(c);
                    } else {
                        first.push(c);
                    }
                }
                first.extend(second);
                first
            }
            // CHECKERED_3PX: 16 groups by (x%4, y%4).
            Self::Checkered3Px => {
                let mut groups: [Vec<Coord>; 16] = Default::default();
                for c in &coords {
                    groups[((c.0 % 4) * 4 + (c.1 % 4)) as usize].push(*c);
                }
                let mut out = Vec::with_capacity(coords.len());
                for g in groups {
                    out.extend(g);
                }
                out
            }
            // SNAKE: reverse every other row.
            Self::Snake => {
                let mut rows: Vec<Vec<Coord>> = vec![Vec::new(); px.height];
                for c in &coords {
                    if (c.1 as usize) < rows.len() {
                        rows[c.1 as usize].push(*c);
                    }
                }
                let mut result = Vec::with_capacity(coords.len());
                for (y, row) in rows.into_iter().enumerate() {
                    if y & 1 == 0 {
                        result.extend(row);
                    } else {
                        let mut r = row;
                        r.reverse();
                        result.extend(r);
                    }
                }
                result
            }
            // ANGLE_CW / ANGLE_CCW: sort by atan2 around centre.
            Self::AngleCw | Self::AngleCcw => {
                let cx = px.width as f64 / 2.0;
                let cy = px.height as f64 / 2.0;
                let mut keyed: Vec<(f64, Coord)> = coords
                    .into_iter()
                    .map(|c| ((c.1 as f64 - cy).atan2(c.0 as f64 - cx), c))
                    .collect();
                match self {
                    Self::AngleCw => keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap()),
                    _ => keyed.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap()),
                }
                keyed.into_iter().map(|(_, c)| c).collect()
            }
            // CENTRAL_SORT: distance sort (+ jitter when base is RANDOM).
            Self::CentralSort => {
                let cx = (px.width / 2) as f64;
                let cy = (px.height / 2) as f64;
                let jitter = base == BaseMode::Random;
                let mut rng = rand::thread_rng();
                let mut keyed: Vec<(f64, Coord)> = coords
                    .into_iter()
                    .map(|c| {
                        let d = (((c.0 as f64 - cx).powi(2) + (c.1 as f64 - cy).powi(2)).sqrt())
                            + if jitter {
                                (rng.gen_range(0..5) as f64) - 3.0
                            } else {
                                0.0
                            };
                        (d, c)
                    })
                    .collect();
                keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                keyed.into_iter().map(|(_, c)| c).collect()
            }
            // DIAMOND_SORT: manhattan distance sort.
            Self::DiamondSort => {
                let cx = (px.width / 2) as f64;
                let cy = (px.height / 2) as f64;
                let mut keyed: Vec<(f64, Coord)> = coords
                    .into_iter()
                    .map(|c| ((c.0 as f64 - cx).abs() + (c.1 as f64 - cy).abs(), c))
                    .collect();
                keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                keyed.into_iter().map(|(_, c)| c).collect()
            }
            // REVERSE_ROWS: reverse each row independently.
            Self::ReverseRows => {
                let mut rows: Vec<Vec<Coord>> = vec![Vec::new(); px.height];
                for c in &coords {
                    if (c.1 as usize) < rows.len() {
                        rows[c.1 as usize].push(*c);
                    }
                }
                let mut result = Vec::with_capacity(coords.len());
                for mut row in rows {
                    row.reverse();
                    result.extend(row);
                }
                result
            }
            // SHUFFLE_ROWS / SHUFFLE_COLUMNS: shuffle whole rows/columns.
            Self::ShuffleRows | Self::ShuffleColumns => {
                let by_x = matches!(self, Self::ShuffleColumns);
                let n = if by_x { px.width } else { px.height };
                let mut buckets: Vec<Vec<Coord>> = vec![Vec::new(); n];
                for c in &coords {
                    let idx = if by_x { c.0 } else { c.1 } as usize;
                    if idx < buckets.len() {
                        buckets[idx].push(*c);
                    }
                }
                let mut rng = rand::thread_rng();
                if buckets.len() > 1 {
                    for i in (1..buckets.len()).rev() {
                        let j = rng.gen_range(0..=i);
                        buckets.swap(i, j);
                    }
                }
                buckets.into_iter().flatten().collect()
            }
            // MIRROR: horizontal flip by default (JS default).
            Self::Mirror => coords
                .into_iter()
                .map(|(x, y)| (px.width as u32 - 1 - x, y))
                .collect(),
            // SORT_BY_COLOR: ascending colour id (undefined -> 0).
            Self::SortByColor => {
                let mut keyed: Vec<(i32, Coord)> = coords
                    .into_iter()
                    .map(|c| (px.get(c.0, c.1).unwrap_or(0), c))
                    .collect();
                keyed.sort_by_key(|(v, _)| *v);
                keyed.into_iter().map(|(_, c)| c).collect()
            }
        }
    }
}

/// JS `Modes.of(base, configs)` — full composition.
pub fn compose(base: BaseMode, configs: &[ModeConfig], px: &PixelSet) -> Vec<Coord> {
    let mut coords = base.generate(px);
    for cfg in configs {
        coords = cfg.apply(coords, px, base);
    }
    coords
}

// ------------------------------------------------------------------ //
// Shared helpers for the advanced base modes                          //
// ------------------------------------------------------------------ //

/// JS mulberry-style seeded PRNG (DOODLE seed=42, HUMAN_DOODLE seed=20260815).
pub struct Mulberry {
    s: i32,
}

impl Mulberry {
    pub fn new(seed: u32) -> Self {
        Self { s: seed as i32 }
    }
    pub fn next_f64(&mut self) -> f64 {
        // seed = seed + 0x6D2B79F5 | 0
        self.s = self.s.wrapping_add(0x6D2B79F5u32 as i32);
        // t = imul(seed ^ (seed >>> 15), 1 | seed)
        let a = self.s ^ ((self.s as u32 >> 15) as i32);
        let mut t = a.wrapping_mul(1i32 | self.s);
        // t = (t + imul(t ^ (t >>> 7), 61 | t)) ^ t
        let b = t ^ ((t as u32 >> 7) as i32);
        let m = b.wrapping_mul(61i32 | t);
        t = t.wrapping_add(m) ^ t;
        // return ((t ^ (t >>> 14)) >>> 0) / 4294967296
        let out = (t ^ ((t as u32 >> 14) as i32)) as u32;
        out as f64 / 4294967296.0
    }
}

fn rows_fallback(w: u32, h: u32) -> Vec<Coord> {
    let mut c = Vec::new();
    for y in 0..h {
        for x in 0..w {
            c.push((x, y));
        }
    }
    c
}

/// HAMILTONIAN_SNAKE — JS backbite algoritması.
fn hamiltonian_snake(w: usize, h: usize) -> Vec<Coord> {
    if w < 2 || h < 2 || !w.is_multiple_of(2) || !h.is_multiple_of(2) {
        log::warn!("Hamiltonian Snake requires even width/height; falling back to rows");
        return rows_fallback(w as u32, h as u32);
    }
    let n = w * h;
    let xmax = w as i64 - 1;
    let ymax = h as i64 - 1;
    let in_lattice = |p: (i64, i64)| p.0 >= 0 && p.0 <= xmax && p.1 >= 0 && p.1 <= ymax;

    let mut rng = rand::thread_rng();
    let start = (rng.gen_range(0..w as i64), rng.gen_range(0..h as i64));
    let mut path: Vec<(i64, i64)> = vec![start];
    let nattempts = (10.0 * n as f64 * ((2 + n) as f64).ln().powi(2)).ceil() as usize;

    fn reverse_range(path: &mut [(i64, i64)], i1: usize, i2: usize) {
        let jlim = (i2 + 1 - i1) / 2;
        for j in 0..jlim {
            path.swap(i1 + j, i2 - j);
        }
    }

    let backbite_left = |path: &mut Vec<(i64, i64)>, step: (i64, i64)| -> bool {
        let neighbour = (path[0].0 + step.0, path[0].1 + step.1);
        if !in_lattice(neighbour) {
            return false;
        }
        let n_now = path.len();
        let mut j = 1usize;
        while j < n_now {
            if path[j] == neighbour {
                if j > 0 {
                    reverse_range(path, 0, j - 1);
                }
                return true;
            }
            j += 2;
        }
        false
    };
    let backbite_right = |path: &mut Vec<(i64, i64)>, step: (i64, i64)| -> bool {
        let n_now = path.len();
        let last = path[n_now - 1];
        let neighbour = (last.0 + step.0, last.1 + step.1);
        if !in_lattice(neighbour) {
            return false;
        }
        let mut j = n_now as i64 - 2;
        while j >= 0 {
            if path[j as usize] == neighbour {
                reverse_range(path, (j + 1) as usize, n_now - 1);
                return true;
            }
            j -= 2;
        }
        false
    };

    const STEPS: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let mut backbite = |path: &mut Vec<(i64, i64)>| {
        let s = STEPS[rng.gen_range(0..4)];
        if rng.gen::<f64>() < 0.5 {
            backbite_left(path, s);
        } else {
            backbite_right(path, s);
        }
    };

    let mut guard = 0usize;
    while path.len() < n {
        for _ in 0..nattempts {
            backbite(&mut path);
            if path.len() >= n {
                break;
            }
        }
        guard += 1;
        if guard > 128 {
            log::warn!("Hamiltonian Snake coverage cap reached");
            break;
        }
    }
    // close the cycle: minDist = 1 + (n % 2)
    let min_dist = 1 + (path.len() % 2) as i64;
    let mut close_guard = 0usize;
    while path.len() >= 2 {
        let a = path[path.len() - 1];
        let b = path[0];
        let manhattan = (a.0 - b.0).abs() + (a.1 - b.1).abs();
        if manhattan == min_dist {
            break;
        }
        backbite(&mut path);
        close_guard += 1;
        if close_guard > n * 16 {
            break;
        }
    }
    path.into_iter()
        .filter(|(x, y)| *x >= 0 && *y >= 0)
        .map(|(x, y)| (x as u32, y as u32))
        .collect()
}

const SQRT_2_M1: f64 = std::f64::consts::SQRT_2 - 1.0;

/// Human Painter (HUMAN) ve Human Doodle (HUMAN_DOODLE) ortak gövdesi.
/// `doodle=true` -> bilinçli duplicate geçişler, kalem kaldırma, el kayması.
fn human_paint(w: usize, h: usize, doodle: bool) -> Vec<Coord> {
    let w = w as i64;
    let h = h as i64;
    let n = (w * h) as usize;
    if n == 0 {
        return Vec::new();
    }

    let mut seeded = Mulberry::new(if doodle { 20260815 } else { 42 });
    let mut rnd = move || -> f64 {
        if doodle {
            seeded.next_f64()
        } else {
            rand::thread_rng().gen::<f64>()
        }
    };

    // unvisited set (JS: unvisited array + uidx index map)
    let mut unvisited: Vec<i64> = Vec::with_capacity(n);
    let mut uidx: Vec<u32> = vec![0; n];
    let mut u = 0usize;
    for k in 0..n as i64 {
        unvisited.push(k);
        uidx[k as usize] = u as u32 + 1;
        u += 1;
    }

    let _remove_key = |unvisited: &mut Vec<i64>, uidx: &mut [u32], u: &mut usize, k: i64| -> bool {
        let idx = uidx[k as usize] as usize;
        if idx == 0 {
            return false;
        }
        let i = idx - 1;
        *u -= 1;
        let last = unvisited[*u];
        if i != *u {
            unvisited[i] = last;
            uidx[last as usize] = i as u32 + 1;
        }
        uidx[k as usize] = 0;
        true
    };

    let mut coords: Vec<Coord> = Vec::with_capacity(n);
    #[allow(unused_assignments)]
    let (mut lx, mut ly) = (0i64, 0i64);

    let random_index =
        |u: usize, rnd: &mut dyn FnMut() -> f64| -> usize { (rnd() * u as f64) as usize };
    let near = |unvisited: &[i64],
                u: usize,
                cx: i64,
                cy: i64,
                rnd: &mut dyn FnMut() -> f64|
     -> Option<i64> {
        if u == 0 {
            return None;
        }
        let mut best: Option<i64> = None;
        let mut bd = f64::INFINITY;
        let mut s = 0;
        while s < 8 && u > 0 {
            let k = unvisited[random_index(u, rnd)];
            let kx = k % w;
            let ky = k / w;
            let dx = kx - cx;
            let dy = ky - cy;
            let d = (dx * dx + dy * dy) as f64;
            if d < bd {
                bd = d;
                best = Some(k);
            }
            s += 1;
        }
        best
    };
    let mut step_spacing = |rnd: &mut dyn FnMut() -> f64| -> f64 {
        let r = rnd();
        if r < 0.01 {
            3.5 + rnd() * 0.7
        } else if r < 0.19 {
            0.63 + rnd() * 0.28
        } else {
            1.4 + rnd() * 0.42
        }
    };

    struct Ctx<'a> {
        w: i64,
        h: i64,
        coords: &'a mut Vec<Coord>,
        lx: &'a mut i64,
        ly: &'a mut i64,
        unvisited: &'a mut Vec<i64>,
        uidx: &'a mut Vec<u32>,
        u: &'a mut usize,
        doodle: bool,
    }
    impl Ctx<'_> {
        fn place(&mut self, x: i64, y: i64) {
            if x < 0 || x >= self.w || y < 0 || y >= self.h {
                return;
            }
            let k = y * self.w + x;
            if remove_key_pub(self.unvisited, self.uidx, self.u, k) || self.doodle {
                self.coords.push((x as u32, y as u32));
                *self.lx = x;
                *self.ly = y;
            }
        }
    }
    fn remove_key_pub(unvisited: &mut [i64], uidx: &mut [u32], u: &mut usize, k: i64) -> bool {
        let idx = uidx[k as usize] as usize;
        if idx == 0 {
            return false;
        }
        let i = idx - 1;
        *u -= 1;
        let last = unvisited[*u];
        if i != *u {
            unvisited[i] = last;
            uidx[last as usize] = i as u32 + 1;
        }
        uidx[k as usize] = 0;
        true
    }

    let curve = |ctx: &mut Ctx,
                 rnd: &mut dyn FnMut() -> f64,
                 spacing: &mut dyn FnMut(&mut dyn FnMut() -> f64) -> f64,
                 x0: i64,
                 y0: i64,
                 x1: i64,
                 y1: i64| {
        let dx = (x1 - x0) as f64;
        let dy = (y1 - y0) as f64;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 2.0 {
            ctx.place(x1, y1);
            return;
        }
        let mx = (x0 + x1) as f64 / 2.0;
        let my = (y0 + y1) as f64 / 2.0;
        let px = -dy / dist;
        let py = dx / dist;
        let mut hh = (rnd() * 2.0 - 1.0) * dist * 0.5;
        if hh.abs() < dist * 0.12 {
            hh = if hh < 0.0 { -1.0 } else { 1.0 } * dist * 0.12;
        }
        let ox = mx + px * hh;
        let oy = my + py * hh;
        let a0 = ((y0 as f64) - oy).atan2((x0 as f64) - ox);
        let a1 = ((y1 as f64) - oy).atan2((x1 as f64) - ox);
        let mut d = a1 - a0;
        while d < -std::f64::consts::PI {
            d += std::f64::consts::TAU;
        }
        while d > std::f64::consts::PI {
            d -= std::f64::consts::TAU;
        }
        if rnd() < 0.15 && dist > 15.0 {
            d -= std::f64::consts::TAU * if d >= 0.0 { 1.0 } else { -1.0 };
        }
        let r = (((x0 as f64) - ox).powi(2) + ((y0 as f64) - oy).powi(2)).sqrt();
        let arclen = d.abs() * r;
        let steps = ((arclen / spacing(rnd)).round() as i64).max(2);
        for i in 1..=steps {
            let t = a0 + d * (i as f64) / (steps as f64);
            let px = (ox + r * t.cos()).round() as i64;
            let py = (oy + r * t.sin()).round() as i64;
            ctx.place(px, py);
        }
    };

    // baslangic noktasi
    let k0 = unvisited[random_index(u, &mut rnd)];
    let mut bx = k0 % w;
    let mut by = k0 / w;
    lx = bx;
    ly = by;

    let mut ctx = Ctx {
        w,
        h,
        coords: &mut coords,
        lx: &mut lx,
        ly: &mut ly,
        unvisited: &mut unvisited,
        uidx: &mut uidx,
        u: &mut u,
        doodle,
    };
    curve(&mut ctx, &mut rnd, &mut step_spacing, bx, by, bx, by);
    ctx.place(bx, by);

    let mut unproductive = 0usize;
    let mut arc_steps: i64 = 0;
    while *ctx.u > 0 {
        if rnd() < 0.06 {
            let j = ctx.unvisited[random_index(*ctx.u, &mut rnd)];
            bx = j % w;
            by = j / w;
        } else if let Some(nk) = near(ctx.unvisited, *ctx.u, *ctx.lx, *ctx.ly, &mut rnd) {
            bx = nk % w;
            by = nk / w;
        }
        if *ctx.u == 0 {
            break;
        }

        let r = rnd();
        let (rx, ry): (i64, i64) = if r < 0.38 {
            (3 + (rnd() * 26.0) as i64, 2 + (rnd() * 8.0) as i64)
        } else if r < 0.76 {
            (2 + (rnd() * 8.0) as i64, 3 + (rnd() * 26.0) as i64)
        } else {
            (3 + (rnd() * 14.0) as i64, 3 + (rnd() * 14.0) as i64)
        };
        let phi = rnd() * std::f64::consts::PI;
        let span = if doodle {
            (0.7 + rnd() * 0.5) * std::f64::consts::PI
        } else {
            (1.5 + rnd() * 0.45) * std::f64::consts::PI
        };
        let t0 = rnd() * std::f64::consts::TAU;
        let big_a = rx as f64 * phi.cos();
        let big_b = ry as f64 * phi.sin();
        let big_c = rx as f64 * phi.sin();
        let big_d = ry as f64 * phi.cos();
        let step_v = step_spacing(&mut rnd);
        let w_scale = if step_v > 3.2 { 0.25 } else { 1.0 };
        let step_arc = step_v / (rx.max(ry)) as f64;
        let cd = step_arc.cos();
        let sd = step_arc.sin();
        let f1 = 1.0 + rnd() * 1.5;
        let p1 = rnd() * std::f64::consts::TAU;
        let f2 = 3.0 + rnd() * 2.0;
        let p2 = rnd() * std::f64::consts::TAU;
        let sw1 = (f1 * step_arc).sin();
        let cw1 = (f1 * step_arc).cos();
        let sw2 = (f2 * step_arc).sin();
        let cw2 = (f2 * step_arc).cos();
        let mut ct = t0.cos();
        let mut st_ = t0.sin();
        let mut w1 = (t0 * f1 + p1).sin();
        let mut c1 = (t0 * f1 + p1).cos();
        let mut w2 = (t0 * f2 + p2).sin();
        let mut c2 = (t0 * f2 + p2).cos();
        let end = t0 + span;

        let wob0 = 1.0 + 0.06 * w1 + 0.025 * w2;
        let ex = bx + (wob0 * (big_a * ct - big_b * st_)).round() as i64;
        let ey = by + (wob0 * (big_c * ct + big_d * st_)).round() as i64;
        let start_lx = *ctx.lx;
        let start_ly = *ctx.ly;
        curve(
            &mut ctx,
            &mut rnd,
            &mut step_spacing,
            start_lx,
            start_ly,
            ex,
            ey,
        );

        let before = *ctx.u;
        let s0 = arc_steps;

        if doodle {
            let passes = 1 + ((rnd() * 2.0) as usize);
            for pass in 0..passes {
                let pt0 = t0 + pass as f64 * span * 0.5;
                let mut cpt = pt0.cos();
                let mut spt = pt0.sin();
                let pend = pt0 + span;
                let ccx = bx as f64 + (rnd() * 2.0 - 1.0) * 1.6;
                let ccy = by as f64 + (rnd() * 2.0 - 1.0) * 1.6;
                let mut t = pt0;
                while t < pend {
                    arc_steps += 1;
                    let wob = 1.0 + w_scale * (0.06 * w1 + 0.025 * w2);
                    if rnd() >= 0.14 {
                        let ox = big_a * cpt - big_b * spt;
                        let oy = big_c * cpt + big_d * spt;
                        ctx.place(
                            (ccx + wob * ox + (rnd() * 2.0 - 1.0) * 0.35).round() as i64,
                            (ccy + wob * oy + (rnd() * 2.0 - 1.0) * 0.35).round() as i64,
                        );
                    }
                    let nct = cpt * cd - spt * sd;
                    let nst = spt * cd + cpt * sd;
                    cpt = nct;
                    spt = nst;
                    let nw1 = w1 * cw1 + c1 * sw1;
                    let nc1 = c1 * cw1 - w1 * sw1;
                    w1 = nw1;
                    c1 = nc1;
                    let nw2 = w2 * cw2 + c2 * sw2;
                    let nc2 = c2 * cw2 - w2 * sw2;
                    w2 = nw2;
                    c2 = nc2;
                    t += step_arc;
                }
            }
        } else {
            let mut t = t0;
            while t < end {
                arc_steps += 1;
                let wob = 1.0 + w_scale * (0.06 * w1 + 0.025 * w2);
                let ox = big_a * ct - big_b * st_;
                let oy = big_c * ct + big_d * st_;
                ctx.place(
                    bx + (wob * ox).round() as i64,
                    by + (wob * oy).round() as i64,
                );
                let nct = ct * cd - st_ * sd;
                let nst = st_ * cd + ct * sd;
                ct = nct;
                st_ = nst;
                let nw1 = w1 * cw1 + c1 * sw1;
                let nc1 = c1 * cw1 - w1 * sw1;
                w1 = nw1;
                c1 = nc1;
                let nw2 = w2 * cw2 + c2 * sw2;
                let nc2 = c2 * cw2 - w2 * sw2;
                w2 = nw2;
                c2 = nc2;
                t += step_arc;
            }
        }

        let placed = before - *ctx.u;
        let coverage = if doodle { n - *ctx.u } else { ctx.coords.len() };
        if placed <= 4
            || arc_steps > coverage as i64 * 8 + 20000
            || (arc_steps - s0) > placed as i64 * 30 + 200
        {
            unproductive += 1;
            if unproductive >= 6 {
                while *ctx.u > 0 {
                    let fk = match near(ctx.unvisited, *ctx.u, *ctx.lx, *ctx.ly, &mut rnd) {
                        Some(k) => k,
                        None => break,
                    };
                    let tx = fk % w;
                    let ty = fk / w;
                    let flx = *ctx.lx;
                    let fly = *ctx.ly;
                    curve(&mut ctx, &mut rnd, &mut step_spacing, flx, fly, tx, ty);
                    let _ = (bx, by); // JS: firca son noktaya gonderilir
                }
                break;
            }
        } else {
            unproductive = 0;
        }
        bx = *ctx.lx;
        by = *ctx.ly;
    }

    let _ = SQRT_2_M1;
    ctx.coords.clone()
}

/// DOODLE — seed 42 mulberry karalama (JS birebir).
fn doodle(w: usize, h: usize) -> Vec<Coord> {
    let w = w as i64;
    let h = h as i64;
    let n = (w * h) as usize;
    if n == 0 {
        return Vec::new();
    }
    let mut rnd = Mulberry::new(42);
    let mut coords: Vec<Coord> = Vec::new();
    let mut seen = vec![false; n];

    macro_rules! add {
        ($x:expr, $y:expr) => {{
            let x: i64 = $x;
            let y: i64 = $y;
            if x >= 0 && x < w && y >= 0 && y < h {
                let k = (y * w + x) as usize;
                if !seen[k] {
                    seen[k] = true;
                    coords.push((x as u32, y as u32));
                }
            }
        }};
    }

    let strokes = ((n as f64) / 400.0).round().max(6.0) as i64;
    let step_base = ((w.min(h)) as f64 / 60.0).clamp(1.5, f64::MAX);
    let total_steps = ((n as i64) * 12).max(30000);

    for _s in 0..strokes {
        let mut x = rnd.next_f64() * w as f64;
        let mut y = rnd.next_f64() * h as f64;
        let mut ang = rnd.next_f64() * std::f64::consts::TAU;
        let steps = (total_steps as f64 / strokes as f64).round() as i64;
        for _i in 0..steps {
            ang += (rnd.next_f64() - 0.5) * 0.6;
            if rnd.next_f64() < 0.02 {
                ang += (rnd.next_f64() - 0.5) * std::f64::consts::PI;
            }
            if rnd.next_f64() < 0.01 {
                ang += std::f64::consts::PI;
            }
            let step = step_base * (0.5 + rnd.next_f64());
            let mut nx = x + ang.cos() * step;
            let mut ny = y + ang.sin() * step;
            if nx < 0.0 {
                nx = -nx;
                ang = std::f64::consts::PI - ang;
            }
            if nx >= w as f64 {
                nx = 2.0 * (w - 1) as f64 - nx;
                ang = std::f64::consts::PI - ang;
            }
            if ny < 0.0 {
                ny = -ny;
                ang = -ang;
            }
            if ny >= h as f64 {
                ny = 2.0 * (h - 1) as f64 - ny;
                ang = -ang;
            }
            let x0 = x.round() as i64;
            let y0 = y.round() as i64;
            let x1 = nx.round() as i64;
            let y1 = ny.round() as i64;
            let ddx = (x1 - x0).abs();
            let ddy = (y1 - y0).abs();
            let ln = ddx.max(ddy);
            if ln > 0 {
                for k in 1..=ln {
                    add!(
                        x0 + (((x1 - x0) * k) as f64 / ln as f64).round() as i64,
                        y0 + (((y1 - y0) * k) as f64 / ln as f64).round() as i64
                    );
                }
            }
            add!(x1, y1);
            x = nx;
            y = ny;
        }
    }

    let mut rest: Vec<(i64, Coord)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if !seen[(y * w + x) as usize] {
                let d = x.min(w - 1 - x).min(y.min(h - 1 - y));
                rest.push((d, (x as u32, y as u32)));
            }
        }
    }
    rest.sort_by_key(|a| std::cmp::Reverse(a.0)); // descending
    coords.extend(rest.into_iter().map(|(_, c)| c));
    coords
}

/// STRAIGHT_RAYS — 7 Bresenham çizgi eşzamanlı büyür.
fn straight_rays(w: usize, h: usize) -> Vec<Coord> {
    let w = w as i64;
    let h = h as i64;
    let n = (w * h) as usize;
    if n == 0 {
        return Vec::new();
    }
    let mut coords: Vec<Coord> = Vec::new();
    let mut seen = vec![false; n];

    macro_rules! add {
        ($x:expr, $y:expr) => {{
            let x: i64 = $x;
            let y: i64 = $y;
            if x >= 0 && x < w && y >= 0 && y < h {
                let k = (y * w + x) as usize;
                if !seen[k] {
                    seen[k] = true;
                    coords.push((x as u32, y as u32));
                }
            }
        }};
    }

    fn line(x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<(i64, i64)> {
        let mut pts = Vec::new();
        let dx = (x1 - x0).abs();
        let sx: i64 = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy: i64 = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let (mut x, mut y) = (x0, y0);
        loop {
            pts.push((x, y));
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
        pts
    }

    let cy = h / 2;
    let lines = vec![
        line(0, 0, w - 1, h - 1),
        line(w - 1, 0, 0, h - 1),
        line(w - 1, h - 1, 0, 0),
        line(0, h - 1, w - 1, 0),
        line(0, cy - 1, w - 1, cy - 1),
        line(0, cy + 1, w - 1, cy + 1),
        line(0, cy, w - 1, cy),
    ];
    let max_len = lines.iter().map(|l| l.len()).max().unwrap_or(0);
    for i in 0..max_len {
        for l in &lines {
            if i < l.len() {
                add!(l[i].0, l[i].1);
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            if !seen[(y * w + x) as usize] {
                coords.push((x as u32, y as u32));
            }
        }
    }
    coords
}
