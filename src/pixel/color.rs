//! PixelPlace color palette.
//! Mirrors `util/canvas/Canvas.js` (`rgbToColor`) and `util/data/Color.js`.

/// JS `Color.OCEAN` — 65535 (Uint16 sentinel).
pub const OCEAN: u16 = 65535;
/// JS `Color.WHITE`.
pub const WHITE: u16 = 0;
/// Wire sentinel for "place ocean" on the pixel packet. JS sendPixel.
pub const OCEAN_WIRE: i32 = -100;

/// (id -> [r,g,b]) — exact table from Canvas.rgbToColor.
pub const COLOR_TO_RGB: &[(u16, [u8; 3])] = &[
    (0, [255, 255, 255]),
    (1, [196, 196, 196]),
    (60, [166, 166, 166]),
    (2, [136, 136, 136]),
    (61, [111, 111, 111]),
    (3, [85, 85, 85]),
    (62, [58, 58, 58]),
    (4, [34, 34, 34]),
    (5, [0, 0, 0]),
    (39, [0, 54, 56]),
    (6, [0, 102, 0]),
    (40, [71, 112, 80]),
    (49, [27, 116, 0]),
    (7, [34, 177, 76]),
    (8, [2, 190, 1]),
    (9, [81, 225, 25]),
    (10, [148, 224, 68]),
    (51, [52, 235, 107]),
    (41, [152, 251, 152]),
    (50, [117, 206, 169]),
    (58, [202, 255, 112]),
    (11, [251, 255, 91]),
    (12, [229, 217, 0]),
    (52, [255, 204, 0]),
    (57, [193, 161, 98]),
    (13, [230, 190, 12]),
    (14, [229, 149, 0]),
    (42, [255, 112, 0]),
    (21, [255, 57, 4]),
    (20, [229, 0, 0]),
    (43, [206, 41, 57]),
    (44, [255, 65, 106]),
    (19, [159, 0, 0]),
    (63, [77, 8, 44]),
    (18, [107, 0, 0]),
    (55, [68, 4, 20]),
    (23, [255, 117, 95]),
    (15, [160, 106, 66]),
    (17, [99, 60, 31]),
    (16, [153, 83, 13]),
    (22, [187, 79, 0]),
    (24, [255, 196, 159]),
    (25, [255, 223, 204]),
    (54, [255, 126, 187]),
    (26, [255, 167, 209]),
    (28, [236, 8, 236]),
    (53, [187, 39, 108]),
    (27, [207, 110, 228]),
    (45, [125, 38, 205]),
    (29, [130, 0, 128]),
    (56, [89, 28, 145]),
    (46, [51, 0, 119]),
    (31, [2, 7, 99]),
    (30, [81, 0, 255]),
    (32, [0, 0, 234]),
    (33, [4, 75, 255]),
    (59, [1, 49, 130]),
    (47, [0, 91, 161]),
    (34, [101, 131, 207]),
    (35, [54, 186, 255]),
    (36, [0, 131, 199]),
    (37, [0, 211, 221]),
    (38, [69, 255, 200]),
    (48, [181, 232, 238]),
];

/// Exact rgb -> id lookup (JS `rgbToColor` map).
pub fn exact_color_id(r: u8, g: u8, b: u8) -> Option<u16> {
    COLOR_TO_RGB
        .iter()
        .find(|(_, c)| c[0] == r && c[1] == g && c[2] == b)
        .map(|(id, _)| *id)
}

/// JS `Canvas.getClosestColorId` — nearest palette entry by euclidean RGB
/// distance. The OCEAN colour is not part of the palette, so this never
/// returns OCEAN (matching the JS behaviour where null is only produced when
/// the closest would be ocean, which cannot occur with the fixed palette).
pub fn closest_color_id(r: u8, g: u8, b: u8) -> u16 {
    let (r, g, b) = (r as i32, g as i32, b as i32);
    let mut min_distance = i64::MAX;
    let mut closest = OCEAN;
    for (id, c) in COLOR_TO_RGB {
        let dr = r - c[0] as i32;
        let dg = g - c[1] as i32;
        let db = b - c[2] as i32;
        // Math.hypot ordering is equivalent to squared-distance ordering.
        let distance = (dr * dr + dg * dg + db * db) as i64;
        if distance < min_distance {
            min_distance = distance;
            closest = *id;
        }
    }
    closest
}

/// JS `Canvas.getColorId` — exact match first, then closest.
pub fn color_id(r: u8, g: u8, b: u8) -> u16 {
    exact_color_id(r, g, b).unwrap_or_else(|| closest_color_id(r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_and_closest() {
        assert_eq!(exact_color_id(255, 255, 255), Some(WHITE));
        assert_eq!(color_id(204, 204, 204), 1); // #CCC maps to light gray family
        assert_ne!(closest_color_id(10, 200, 30), OCEAN);
    }
}
