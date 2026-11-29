//! Pong.alive generator. Direct port of `util/ping/PAlive.js`
//! (deobfuscated pixelplace ping.alive protocol).

use rand::Rng;

const CHARS1: &[u8] = b"abcdefghijklmnopqrstuvwxyz1234567890ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const CHARS2: &[u8] = b"gmbonjklezcfxta1234567890GMBONJKLEZCFXTA";
/// Digit -> char map (`paliveCharmap`).
const CHARMAP: [char; 10] = ['g', 'n', 'b', 'r', 'z', 's', 'l', 'x', 'i', 'o'];

fn random_string(list: &[u8], num: usize, rng: &mut impl Rng) -> String {
    (0..num)
        .map(|_| list[rng.gen_range(0..list.len())] as char)
        .collect()
}

/// JS `getTDelay`.
pub fn get_t_delay(server_time: f64) -> i64 {
    (server_time
        - (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64())) as i64
}

/// JS `getPalive(tDelay, userId)`.
pub fn get_palive(t_delay: i64, user_id: i64) -> String {
    let mut rng = rand::thread_rng();
    // [6,5,9,4,5] + wsv(3) + wsa(6) + wsb(6) + pSave(3)
    let sequence_lengths = [6usize, 5, 9, 4, 5, 3, 6, 6, 3];

    let current_timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + t_delay
        - 5400;
    let timestamp_chars: Vec<char> = current_timestamp.to_string().chars().collect();

    let mut result = String::new();
    for (i, &seq) in sequence_lengths.iter().enumerate() {
        let seq_str = if rng.gen_range(0..2) == 1 {
            random_string(CHARS2, seq, &mut rng)
        } else {
            random_string(CHARS1, seq, &mut rng)
        };
        result.push_str(&seq_str);
        let digit = timestamp_chars
            .get(i)
            .and_then(|c| c.to_digit(10))
            .unwrap_or(0) as usize;
        let letter = CHARMAP[digit];
        result.push(if rng.gen_range(0..2) == 0 {
            letter.to_ascii_uppercase()
        } else {
            letter
        });
    }
    // funny owicode !!!!
    result.push(user_id.to_string().chars().next().unwrap_or('0'));
    let tail = random_string(
        if rng.gen_range(0..2) == 1 {
            CHARS2
        } else {
            CHARS1
        },
        if rng.gen_range(0..2) == 1 {
            rng.gen_range(4..=20)
        } else {
            rng.gen_range(4..=25)
        },
        &mut rng,
    );
    result.push_str(&tail);
    result + "0="
}
