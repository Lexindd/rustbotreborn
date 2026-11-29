//! Görsel decode → resize → palet quantization.
//! Basit ve hızlı — ekstra işlem yok.

use super::color;
use super::modes::PixelSet;
use base64::Engine;

/// JS FilterMode (kütüphane uyumluluk)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    Standard,
    FloydSteinberg,
}

impl FilterMode {
    #[allow(dead_code)]
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_uppercase().as_str() {
            "FLOYD_STEINBERG" => Self::FloydSteinberg,
            _ => Self::Standard,
        }
    }
}

/// JS EffectMode (kütüphane uyumluluk)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectMode {
    None,
}

impl EffectMode {
    #[allow(dead_code)]
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_uppercase().as_str() {
            _ => Self::None,
        }
    }
}

/// Base64 görsel → resize → en yakın palet rengi → PixelSet
pub fn decode_to_pixel_set(
    image_b64: &str,
    width: u32,
    height: u32,
    bilinear: bool,
    _filter: FilterMode,
    _effect: EffectMode,
) -> anyhow::Result<PixelSet> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(image_b64)
        .map_err(|e| anyhow::anyhow!("invalid base64 image: {e}"))?;
    let img = image::load_from_memory(&raw)?;

    let resized = if width > 0 && height > 0 {
        let ft = if bilinear {
            image::imageops::FilterType::CatmullRom
        } else {
            image::imageops::FilterType::Nearest
        };
        img.resize_exact(width, height, ft)
    } else {
        img
    };

    let rgba = resized.to_rgba8();
    let mut set = PixelSet::new(
        rgba.width().max(1) as usize,
        rgba.height().max(1) as usize,
    );

    for y in 0..rgba.height() {
        for x in 0..rgba.width() {
            let p = rgba.get_pixel(x, y);
            if p[3] == 0 {
                continue; // şeffaf pikseller atlanır
            }
            set.set(x, y, color::closest_color_id(p[0], p[1], p[2]) as i32);
        }
    }
    Ok(set)
}
