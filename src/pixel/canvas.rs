//! Canvas state: pixel buffer + live updates from packets.
//! Mirrors `util/canvas/Canvas.js` (pixelData ndarray, loadPixels,
//! loadCanvasData, setPixelData) and `NetUtil.getCanvasUrl`.

use super::color;
use crate::config::Config;
use crate::net::http::HttpClient;
use anyhow::Context;

pub const OCEAN: u16 = color::OCEAN;

/// Board templates (util/data/Data.js BoardTemplate).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardTemplate {
    Blank,
    PixelWorldWar,
    WorldWarNoBorders,
    Usa,
    Mexico,
    China,
    Russia,
    Other(i64),
}

impl BoardTemplate {
    pub fn from_id(v: i64) -> Self {
        match v {
            0 => Self::Blank,
            1 => Self::PixelWorldWar,
            2 => Self::WorldWarNoBorders,
            3 => Self::Usa,
            4 => Self::Mexico,
            5 => Self::China,
            6 => Self::Russia,
            other => Self::Other(other),
        }
    }
}

/// Painting metadata returned by get-painting.php.
#[derive(Debug, Clone)]
pub struct PaintingInfo {
    pub width: usize,
    pub height: usize,
    #[allow(dead_code)]
    pub template: BoardTemplate,
    pub user_id: i64,
    pub username: String,
    pub premium: bool,
}

/// Pixel canvas backed by a flat `u16` buffer (JS uses ndarray of Uint16).
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub template: Option<BoardTemplate>,
    pub board_id: Option<u32>,
    pixels: Vec<u16>,
    /// Initial CANVAS packet data received before the image finished loading.
    pending_canvas_packet: Option<Vec<[i32; 3]>>,
    packet_loaded: bool,
    image_loaded: bool,
}

impl Canvas {
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            template: None,
            board_id: None,
            pixels: Vec::new(),
            pending_canvas_packet: None,
            packet_loaded: false,
            image_loaded: false,
        }
    }

    pub fn allocate(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        // JS fills with WHITE because the board png only covers placed pixels.
        self.pixels = vec![color::WHITE; width * height];
        self.packet_loaded = false;
        self.image_loaded = false;
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> Option<u16> {
        if x as usize >= self.width || y as usize >= self.height {
            return None;
        }
        Some(self.pixels[y as usize * self.width + x as usize])
    }

    #[inline]
    pub fn set(&mut self, x: u32, y: u32, col: u16) {
        if x as usize >= self.width || y as usize >= self.height {
            return;
        }
        self.pixels[y as usize * self.width + x as usize] = col;
    }

    pub fn is_valid_position(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }

    /// JS `Canvas.setPixelData` — used while decoding the board PNG.
    fn set_from_rgba(&mut self, x: u32, y: u32, r: u8, g: u8, b: u8, a: u8) {
        if a == 0 {
            self.set(x, y, color::WHITE);
            return;
        }
        if r == 204 && g == 204 && b == 204 {
            self.set(x, y, OCEAN);
            return;
        }
        let col = color::color_id(r, g, b);
        if col != OCEAN {
            self.set(x, y, col);
        }
    }

    /// JS `Canvas.loadPixels` — live PIXEL packet application.
    pub fn load_pixels(&mut self, pixels: &[[i32; 3]]) {
        for px in pixels {
            let (x, y, col) = (px[0], px[1], px[2]);
            if x < 0 || y < 0 {
                continue;
            }
            let (x, y) = (x as u32, y as u32);
            if col == color::OCEAN_WIRE {
                self.set(x, y, OCEAN);
                continue;
            }
            if self.get(x, y) == Some(OCEAN) {
                continue;
            }
            if (0..=u16::MAX as i32).contains(&col) {
                self.set(x, y, col as u16);
            }
        }
    }

    /// JS `Canvas.loadCanvasData` — initial CANVAS packet.
    pub fn load_canvas_packet(&mut self, pixels: Vec<[i32; 3]>) {
        if !self.image_loaded || self.pixels.is_empty() {
            self.pending_canvas_packet = Some(pixels);
        } else {
            self.load_pixels(&pixels);
        }
        self.packet_loaded = true;
    }

    /// JS `Canvas.finishCanvas` — apply deferred packets after image load.
    fn finish(&mut self) {
        if let Some(pending) = self.pending_canvas_packet.take() {
            self.load_pixels(&pending);
        }
        self.packet_loaded = false;
    }

    pub fn fully_loaded(&self) -> bool {
        self.image_loaded && !self.pixels.is_empty()
    }

    /// Fetches painting metadata + board PNG and populates the buffer.
    /// Mirrors `Connection.Connect` -> `canvas.fetchCanvasData()` +
    /// `loadCanvasPicture()`.
    pub async fn fetch(
        &mut self,
        board_id: u32,
        http: &HttpClient,
        _cfg: &Config,
    ) -> anyhow::Result<PaintingInfo> {
        let info = http.get_painting(board_id).await.context("get-painting")?;
        self.board_id = Some(board_id);
        self.template = Some(info.template);
        self.allocate(info.width.max(1), info.height.max(1));

        let png = http
            .get_canvas_image(board_id)
            .await
            .context("canvas image")?;
        let img = image::load_from_memory(&png).context("decode canvas png")?;
        let rgba = img.to_rgba8();
        let (w, h) = (rgba.width(), rgba.height());
        for y in 0..h.min(self.height as u32) {
            for x in 0..w.min(self.width as u32) {
                let p = rgba.get_pixel(x, y);
                self.set_from_rgba(x, y, p[0], p[1], p[2], p[3]);
            }
        }
        self.image_loaded = true;
        self.finish();
        Ok(info)
    }
}
