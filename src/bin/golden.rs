//! Golden hash'leri üretir (planlama çıktısı paritesi için).
#[path = "../pixel/modes.rs"]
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

fn main() {
    let n = 64;
    let mut px = modes::PixelSet::new(n, n);
    for x in 0..n {
        for y in 0..n {
            px.set(x as u32, y as u32, ((x * 7 + y * 13) % 32) as i32);
        }
    }
    let deterministic = [
        "ROWS",
        "COLUMNS",
        "DIAGONAL_TL",
        "DIAGONAL_TR",
        "SQUARE_SPIRAL",
        "CIRCLE_SPIRAL",
        "SQUARE_RINGS",
        "HILBERT",
        "FIBONACCI",
        "SPARSE_GRID",
        "DOODLE",
        "HUMAN_DOODLE",
        "MANDELBROT",
        "SIERPINSKI_TRIANGLE",
        "KALEIDOSCOPE",
        "MULTIRAY",
        "STRAIGHT_RAYS",
        "GG_TEXT",
    ];
    for name in deterministic {
        let m = modes::BaseMode::parse(name).unwrap();
        let coords = modes::compose(m, &[], &px);
        println!("{name}|{}|{:016x}", coords.len(), hash(&coords));
    }
}
