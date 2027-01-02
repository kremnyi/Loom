use super::Words;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    Finite,
    Within(f32),
    Indices(usize),
    Joints(usize),
    Shares,
    Times(f32),
    Rotations,
}

impl Rule {
    pub fn holds(self, bytes: &[u8]) -> bool {
        let words = Words::from_little_endian_words(bytes.as_chunks().0);
        match self {
            Self::Finite => magnitude_le(words.0, f32::INFINITY.to_bits() - 1),
            Self::Within(bound) => {
                if bound >= 0.0 {
                    magnitude_le(words.0, bound.abs().to_bits())
                } else {
                    words.0.is_empty()
                }
            }
            Self::Indices(count) => !words.0.is_empty() && all_below_u32(words.0, count),
            Self::Joints(count) => {
                let items = bytes.as_chunks::<2>().0;
                items.is_empty() || usize::from(max_u16(items)) < count
            }
            Self::Shares => shares_hold(words.0.as_chunks::<4>().0),
            Self::Times(duration) => times_hold(words.0, duration + 0.01),
            Self::Rotations => rotations_hold(words.0.as_chunks::<4>().0),
        }
    }
}

fn magnitude_le(words: &[[u8; 4]], limit: u32) -> bool {
    let limit = limit as i32;
    let (chunks, rest) = words.as_chunks::<64>();
    for chunk in chunks {
        let mut ok = true;
        for w in chunk {
            ok &= ((u32::from_le_bytes(*w) & 0x7fff_ffff) as i32) <= limit;
        }
        if !ok {
            return false;
        }
    }
    let mut ok = true;
    for w in rest {
        ok &= ((u32::from_le_bytes(*w) & 0x7fff_ffff) as i32) <= limit;
    }
    ok
}

fn all_below_u32(words: &[[u8; 4]], count: usize) -> bool {
    let Ok(limit) = u32::try_from(count) else {
        return true;
    };
    let shifted_limit = (limit ^ 0x8000_0000) as i32;
    let (chunks, rest) = words.as_chunks::<64>();
    for chunk in chunks {
        let mut ok = true;
        for w in chunk {
            ok &= ((u32::from_le_bytes(*w) ^ 0x8000_0000) as i32) < shifted_limit;
        }
        if !ok {
            return false;
        }
    }
    let mut ok = true;
    for w in rest {
        ok &= ((u32::from_le_bytes(*w) ^ 0x8000_0000) as i32) < shifted_limit;
    }
    ok
}

fn max_u16(items: &[[u8; 2]]) -> u16 {
    let mut acc = [0u16; 16];
    let (chunks, rest) = items.as_chunks::<16>();
    for chunk in chunks {
        for i in 0..16 {
            acc[i] = acc[i].max(u16::from_le_bytes(chunk[i]));
        }
    }
    let mut best = 0u16;
    for value in acc {
        best = best.max(value);
    }
    for item in rest {
        best = best.max(u16::from_le_bytes(*item));
    }
    best
}

#[inline]
fn share_ok(q: &[[u8; 4]; 4]) -> bool {
    let [a, b, c, d] = q.map(f32::from_le_bytes);
    let in_range = (a >= 0.0) & (a <= 1.01)
        & (b >= 0.0) & (b <= 1.01)
        & (c >= 0.0) & (c <= 1.01)
        & (d >= 0.0) & (d <= 1.01);
    let sum = ((a + b) + c) + d;
    in_range & ((sum - 1.0).abs() <= 0.02)
}

fn shares_hold(quads: &[[[u8; 4]; 4]]) -> bool {
    let (chunks, rest) = quads.as_chunks::<64>();
    for chunk in chunks {
        let mut ok = true;
        for q in chunk {
            ok &= share_ok(q);
        }
        if !ok {
            return false;
        }
    }
    let mut ok = true;
    for q in rest {
        ok &= share_ok(q);
    }
    ok
}

fn times_hold(words: &[[u8; 4]], limit: f32) -> bool {
    let Some((first, tail)) = words.split_first() else {
        return true;
    };
    let mut prev = f32::from_le_bytes(*first);
    if !((0.0 <= prev) & (prev <= limit)) {
        return false;
    }
    let (chunks, rest) = tail.as_chunks::<64>();
    for chunk in chunks {
        let mut ok = (prev <= f32::from_le_bytes(chunk[0])) & (f32::from_le_bytes(chunk[0]) <= limit);
        for i in 1..64 {
            let a = f32::from_le_bytes(chunk[i - 1]);
            let b = f32::from_le_bytes(chunk[i]);
            ok &= (a <= b) & (b <= limit);
        }
        if !ok {
            return false;
        }
        prev = f32::from_le_bytes(chunk[63]);
    }
    let mut ok = true;
    for w in rest {
        let t = f32::from_le_bytes(*w);
        ok &= (prev <= t) & (t <= limit);
        prev = t;
    }
    ok
}

fn rotations_hold(quads: &[[[u8; 4]; 4]]) -> bool {
    let (chunks, rest) = quads.as_chunks::<64>();
    for chunk in chunks {
        let mut ok = true;
        for q in chunk {
            ok &= quaternion(q);
        }
        if !ok {
            return false;
        }
    }
    let mut ok = true;
    for q in rest {
        ok &= quaternion(q);
    }
    ok
}

#[inline]
pub(super) fn quaternion(words: &[[u8; 4]]) -> bool {
    let [x, y, z, w] = words else { return false };
    let [x, y, z, w] = [x, y, z, w].map(|b| f32::from_le_bytes(*b));
    let squares = [x * x, y * y, z * z, w * w];
    #[cfg(target_vendor = "apple")]
    let squared = (squares[0] + squares[2]) + (squares[1] + squares[3]);
    #[cfg(not(target_vendor = "apple"))]
    let squared = ((squares[0] + squares[1]) + squares[2]) + squares[3];
    (squared >= 0.96) & (squared <= 1.04)
}
