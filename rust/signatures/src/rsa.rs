use crate::number::{Modulus, difference, is_less, read, subtract};

const DIGEST_INFO: [u8; 19] = [
    0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05,
    0x00, 0x04, 0x20,
];

pub fn verify_rsa(signature: &[u8], digest: &[u8; 32], modulus: &[u8], exponent: &[u8]) -> bool {
    check(signature, digest, modulus, exponent).unwrap_or(false)
}

fn check(signature: &[u8], digest: &[u8; 32], modulus: &[u8], exponent: &[u8]) -> Option<bool> {
    let size = modulus.len();
    if !(128..=1024).contains(&size)
        || size == 128 && modulus[0] < 0x80
        || signature.len() != size
        || exponent.last()? & 1 == 0
    {
        return None;
    }
    let count = size.div_ceil(8);
    let (mut words, mut power) = (vec![0; count], [0]);
    let (mut value, mut expected) = (vec![0; count], vec![0; count]);
    read(modulus, &mut words)?;
    read(signature, &mut value)?;
    read(exponent, &mut power)?;
    if power == [1] || !is_less(&value, &words) {
        return None;
    }
    fill_padded(size, digest, &mut expected);
    let ring = Modulus::plain(words)?;
    let mut wide_buf = [0u64; 256];
    let wide = &mut wide_buf[..count * 2];
    let mut half = ring.power_with(&shifted(value.clone(), &ring.words), power[0] >> 1, wide);
    let mut squared_buf = [0u64; 128];
    let squared = &mut squared_buf[..count];
    ring.square_into(&half, squared, wide);
    ring.multiply_into(squared, &value, &mut half);
    Some(half == expected)
}

fn fill_padded(size: usize, digest: &[u8; 32], expected: &mut [u64]) {
    let mut block = [0xffu8; 1024];
    let block = &mut block[..size];
    block[..2].copy_from_slice(&[0, 1]);
    block[size - 52] = 0;
    block[size - 51..size - 32].copy_from_slice(&DIGEST_INFO);
    block[size - 32..].copy_from_slice(digest);
    let _ = read(block, expected);
}

fn shifted(mut rest: Vec<u64>, words: &[u64]) -> Vec<u64> {
    let count = words.len();
    let shift = words[count - 1].leading_zeros();
    let top =
        |high: u64, low: u64| ((u128::from(high) << 64 | u128::from(low)) << shift >> 64) as u64;
    let d = top(words[count - 1], words[count - 2]);
    let reciprocal = d.checked_add(1).map(|divisor| {
        let num = (u128::from(u64::MAX - divisor) << 64) | u128::from(u64::MAX);
        (num / u128::from(divisor)) as u64
    });
    for _ in 0..count {
        let high = top(rest[count - 1], rest[count - 2]);
        let low = top(rest[count - 2], rest[count - 3]);
        let digit = match reciprocal {
            Some(rec) => {
                let u = u128::from(high) << 64 | u128::from(low);
                ((u128::from(high) * u128::from(rec) + u) >> 64) as u64
            }
            None => high,
        };
        let (mut borrow, mut previous) = (0, 0);
        for (word, &limb) in rest.iter_mut().zip(words) {
            let part = u128::from(digit) * u128::from(limb) + u128::from(borrow);
            let mut under = 0;
            let next = difference(previous, part as u64, &mut under);
            previous = std::mem::replace(word, next);
            borrow = (part >> 64) as u64 + under;
        }
        let mut extra = previous.wrapping_sub(borrow);
        while extra != 0 || !is_less(&rest, words) {
            extra = extra.wrapping_sub(u64::from(subtract(&mut rest, words)));
        }
    }
    rest
}
