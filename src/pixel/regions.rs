//! World-war board region data (board 7).
//! Port of Canvas.js `REGIONS` + `loadRegionData` + `getRegionAt`:
//! custom varint RLE grid (2500x2088) decoded from mapdata.bin.

use std::sync::OnceLock;

/// Region metadata table — exact copy of Canvas.js REGIONS.
#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub name: &'static str,
    pub can_bot: bool,
    pub can_protect: bool,
}

pub const REGIONS: &[(i32, Region)] = &[
    (
        -1,
        Region {
            name: "0,0",
            can_bot: true,
            can_protect: true,
        },
    ),
    (
        0,
        Region {
            name: "Ocean",
            can_bot: true,
            can_protect: true,
        },
    ),
    (
        1,
        Region {
            name: "Antarctica",
            can_bot: true,
            can_protect: true,
        },
    ),
    (
        2,
        Region {
            name: "Coin Islands",
            can_bot: true,
            can_protect: true,
        },
    ),
    (
        3,
        Region {
            name: "Renkolandia",
            can_bot: true,
            can_protect: true,
        },
    ),
    (
        4,
        Region {
            name: "Premium Island",
            can_bot: true,
            can_protect: true,
        },
    ),
    (
        5,
        Region {
            name: "Russia",
            can_bot: true,
            can_protect: false,
        },
    ),
    (
        6,
        Region {
            name: "Greenland",
            can_bot: true,
            can_protect: false,
        },
    ),
    (
        7,
        Region {
            name: "South America",
            can_bot: true,
            can_protect: false,
        },
    ),
    (
        8,
        Region {
            name: "USA",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        9,
        Region {
            name: "Central America",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        10,
        Region {
            name: "Canada",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        11,
        Region {
            name: "Alaska",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        12,
        Region {
            name: "Australia",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        13,
        Region {
            name: "Africa",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        14,
        Region {
            name: "Europe",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        15,
        Region {
            name: "Turkey",
            can_bot: false,
            can_protect: false,
        },
    ),
    (
        16,
        Region {
            name: "Asia",
            can_bot: false,
            can_protect: false,
        },
    ),
];

pub fn region_by_code(code: i32) -> Region {
    REGIONS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, r)| *r)
        .unwrap_or(REGIONS[0].1)
}

#[allow(dead_code)]
pub const PREMIUM_ISLAND_CODE: i32 = 4;

pub const GRID_W: usize = 2500;
pub const GRID_H: usize = 2088;

/// JS decodeVarInt — custom varint with flag bit in the first byte.
fn decode_var_int(buf: &[u8], start: usize) -> (i32, i32, usize) {
    let mut result: i32 = 0;
    let mut shift: u32 = 0;
    let mut pos = start;
    let mut flag: i32 = 0;
    loop {
        let byte = buf[pos];
        pos += 1;
        if shift == 0 {
            flag = (byte & 1) as i32;
        }
        let shift_bits = if shift == 0 { 1u32 } else { 0u32 };
        let payload = ((byte & 0x7F) >> shift_bits) as i32;
        result |= payload << shift;
        shift += if shift == 0 { 6 } else { 7 };
        if byte & 0x80 == 0 {
            break;
        }
    }
    (result, flag, pos)
}

pub struct RegionMap {
    /// x-major flat grid: index = x * GRID_H + y.
    data: Vec<i32>,
}

impl RegionMap {
    /// JS loadRegionData — decodes the embedded mapdata.bin asset.
    pub fn load_embedded() -> anyhow::Result<Self> {
        static ASSET: &[u8] = include_bytes!("../../assets/mapdata.bin");
        let mut data = vec![0i32; GRID_W * GRID_H];
        let mut i = 0usize;
        let mut x = 0usize;
        let mut y = 0usize;
        while i < ASSET.len() {
            let (code, _, ni) = decode_var_int(ASSET, i);
            let (track, _, ni2) = decode_var_int(ASSET, ni);
            i = ni2;
            for _ in 0..track {
                if x < GRID_W && y < GRID_H {
                    data[x * GRID_H + y] = code;
                }
                x += 1;
                if x >= GRID_W {
                    x = 0;
                    y += 1;
                }
            }
        }
        // "im a lazy fuck and i cant be bothered to edit the file" — JS fix
        data[0] = -1;
        Ok(Self { data })
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> Option<i32> {
        if x as usize >= GRID_W || y as usize >= GRID_H {
            return None;
        }
        Some(self.data[x as usize * GRID_H + y as usize])
    }
}

static REGION_MAP: OnceLock<RegionMap> = OnceLock::new();

/// Loads the region map once (board 7 world war only).
pub fn ensure_loaded() -> bool {
    match REGION_MAP.get() {
        Some(_) => true,
        None => match RegionMap::load_embedded() {
            Ok(m) => {
                let _ = REGION_MAP.set(m);
                true
            }
            Err(e) => {
                log::warn!("region map load failed: {e}");
                false
            }
        },
    }
}

/// JS `Canvas.getRegionAt` — ocean check is done by the caller (needs canvas).
pub fn region_at(x: u32, y: u32, pixel_is_ocean: bool) -> Option<Region> {
    let map = REGION_MAP.get()?;
    if pixel_is_ocean {
        return Some(region_by_code(0));
    }
    map.get(x, y).map(region_by_code)
}
