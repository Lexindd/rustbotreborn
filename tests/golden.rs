//! Planlama paritesi: deterministik modların çizim planı hash'leri sabit kalmak zorunda.
//! Rastgelelik kullanan RANDOM / HAMILTONIAN_SNAKE / HUMAN bu teste dahil değildir.

#[path = "../src/pixel/modes.rs"]
#[allow(dead_code, clippy::all)]
mod modes;

fn hash(coords: &[(u32, u32)]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &(x, y) in coords {
        for b in x.to_le_bytes().iter().chain(y.to_le_bytes().iter()) {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

#[test]
fn deterministic_plan_hashes_match_baseline() {
    let n = 64;
    let mut px = modes::PixelSet::new(n, n);
    for x in 0..n {
        for y in 0..n {
            px.set(x as u32, y as u32, ((x * 7 + y * 13) % 32) as i32);
        }
    }
    let expected: &[(&str, usize, u64)] = &[
        ("ROWS", 4096, 0xea6d64ccfaff6325),
        ("COLUMNS", 4096, 0x646062d6ee916325),
        ("DIAGONAL_TL", 4096, 0xc9b409810034d725),
        ("DIAGONAL_TR", 4096, 0x2f6e55b33e4a7525),
        ("SQUARE_SPIRAL", 3969, 0xb4ac037cec43e445),
        ("CIRCLE_SPIRAL", 4096, 0x8443902488053385),
        ("SQUARE_RINGS", 4097, 0xea60af3413a3adc5),
        ("HILBERT", 4096, 0x3b00715e974c2325),
        ("FIBONACCI", 4096, 0x7ed1e8e543cc7145),
        ("SPARSE_GRID", 4096, 0xa6d2e89187510de5),
        ("DOODLE", 4096, 0x53f16c6ad4640d45),
        ("HUMAN_DOODLE", 13983, 0xe3313ef2d7f53581),
        ("MANDELBROT", 4096, 0x587cec08e0ee1a05),
        ("SIERPINSKI_TRIANGLE", 4096, 0xf5671c0ecfc0ece5),
        ("KALEIDOSCOPE", 4096, 0x81bc112a7b099c45),
        ("MULTIRAY", 4096, 0x20471b460111f1c5),
        ("STRAIGHT_RAYS", 4096, 0xa1e857fb0b134065),
        ("GG_TEXT", 1430, 0xc2e13e3ef8290ee1),
    ];
    for &(name, len, want) in expected {
        let mode = modes::BaseMode::parse(name).expect("geçerli mod");
        let coords = modes::compose(mode, &[], &px);
        assert_eq!(coords.len(), len, "{name} uzunluğu değişti");
        assert_eq!(
            hash(&coords),
            want,
            "{name} plan hash'i değişti (parite bozuldu)"
        );
    }
}
