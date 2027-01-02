#[inline]
pub fn sum(left: u64, right: u64, carry: &mut u64) -> u64 {
    let total = u128::from(left) + u128::from(right) + u128::from(*carry);
    *carry = (total >> 64) as u64;
    total as u64
}

#[inline]
pub fn difference(left: u64, right: u64, borrow: &mut u64) -> u64 {
    let (part, first) = left.overflowing_sub(right);
    let (result, second) = part.overflowing_sub(*borrow);
    *borrow = u64::from(first | second);
    result
}

#[inline]
pub fn product(left: u64, right: u64, term: u64, carry: &mut u64) -> u64 {
    let total = u128::from(left) * u128::from(right) + u128::from(term) + u128::from(*carry);
    *carry = (total >> 64) as u64;
    total as u64
}

pub fn read(bytes: &[u8], words: &mut [u64]) -> Option<()> {
    if bytes.len() > words.len() * 8 {
        return None;
    }
    words.fill(0);
    let full = bytes.len() / 8;
    let mut chunks = bytes.rchunks_exact(8);
    for (word, chunk) in words[..full].iter_mut().zip(&mut chunks) {
        *word = u64::from_be_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut value = 0;
        for &byte in rem {
            value = value << 8 | u64::from(byte);
        }
        words[full] = value;
    }
    Some(())
}

pub fn is_less(left: &[u64], right: &[u64]) -> bool {
    left.iter().rev().lt(right.iter().rev())
}

pub fn add(value: &mut [u64], other: &[u64]) -> bool {
    let mut carry = 0;
    for (word, &other) in value.iter_mut().zip(other) {
        *word = sum(*word, other, &mut carry);
    }
    carry != 0
}

pub fn subtract(value: &mut [u64], other: &[u64]) -> bool {
    let mut borrow = 0;
    for (word, &other) in value.iter_mut().zip(other) {
        *word = difference(*word, other, &mut borrow);
    }
    borrow != 0
}

pub trait Words: Clone + PartialEq + AsRef<[u64]> + AsMut<[u64]> {}

impl<T: Clone + PartialEq + AsRef<[u64]> + AsMut<[u64]>> Words for T {}

fn small<W: Words>(like: &W, value: u64) -> W {
    let mut words = like.clone();
    words.as_mut().fill(0);
    words.as_mut()[0] = value;
    words
}

pub struct Modulus<W> {
    pub words: W,
    one: W,
    square: W,
    inverse: u64,
}

impl<W: Words> Modulus<W> {
    pub fn new(words: W) -> Option<Self> {
        let mut modulus = Self::plain(words)?;
        let mut square = modulus.one.clone();
        for _ in 0..square.as_ref().len() {
            modulus.double(&mut square);
        }
        for _ in 0..6 {
            square = modulus.multiply(&square, &square);
        }
        modulus.square = square;
        Some(modulus)
    }

    pub fn plain(words: W) -> Option<Self> {
        let limbs = words.as_ref();
        let (&first, &last) = (limbs.first()?, limbs.last()?);
        if limbs.len() < 2 || first & 1 == 0 || last == 0 {
            return None;
        }
        let mut inverse = 1u64;
        for _ in 0..6 {
            inverse = inverse.wrapping_mul(2u64.wrapping_sub(first.wrapping_mul(inverse)));
        }
        let top = 63 - last.leading_zeros();
        let mut one = small(&words, 0);
        one.as_mut()[limbs.len() - 1] = 1 << top;
        let mut modulus = Self {
            square: one.clone(),
            one: one.clone(),
            inverse: inverse.wrapping_neg(),
            words,
        };
        for _ in top..64 {
            modulus.double(&mut one);
        }
        modulus.one = one;
        Some(modulus)
    }

    fn double(&self, value: &mut W) {
        let other = value.clone();
        let carry = add(value.as_mut(), other.as_ref());
        self.settle(value, carry);
    }

    fn settle(&self, value: &mut W, carry: bool) {
        self.settle_slice(value.as_mut(), carry);
    }

    #[inline]
    fn settle_slice(&self, value: &mut [u64], carry: bool) {
        if carry || !is_less(value, self.words.as_ref()) {
            subtract(value, self.words.as_ref());
        }
    }

    pub fn reduce(&self, mut value: W) -> W {
        self.settle(&mut value, false);
        value
    }

    pub fn multiply_into(&self, left: &[u64], right: &[u64], out: &mut [u64]) {
        let words = self.words.as_ref();
        let count = words.len();
        let right = &right[..count];
        let total = &mut out[..count];
        total.fill(0);
        let mut extra = 0;
        for &digit in &left[..count] {
            let (mut carry, mut second) = (0, 0);
            let low = product(digit, right[0], total[0], &mut carry);
            let factor = low.wrapping_mul(self.inverse);
            product(factor, words[0], low, &mut second);
            for index in 1..count {
                let low = product(digit, right[index], total[index], &mut carry);
                total[index - 1] = product(factor, words[index], low, &mut second);
            }
            let last = u128::from(extra) + u128::from(carry) + u128::from(second);
            total[count - 1] = last as u64;
            extra = (last >> 64) as u64;
        }
        self.settle_slice(total, extra != 0);
    }

    pub fn square_into(&self, value: &[u64], out: &mut [u64], wide: &mut [u64]) {
        let words = self.words.as_ref();
        let count = words.len();
        let value = &value[..count];
        let wide = &mut wide[..count * 2];
        wide.fill(0);
        for row in 0..count - 1 {
            let limb = value[row];
            let mut carry = 0;
            for (slot, &other) in wide[row * 2 + 1..row + count]
                .iter_mut()
                .zip(&value[row + 1..count])
            {
                *slot = product(limb, other, *slot, &mut carry);
            }
            wide[row + count] = carry;
        }
        let mut above = 0;
        let mut carry = 0;
        for (pair, &limb) in wide.chunks_exact_mut(2).zip(value) {
            let square = u128::from(limb) * u128::from(limb);
            let w0 = pair[0];
            let w1 = pair[1];
            pair[0] = sum(w0 << 1 | above, square as u64, &mut carry);
            pair[1] = sum(w1 << 1 | (w0 >> 63), (square >> 64) as u64, &mut carry);
            above = w1 >> 63;
        }
        let mut extra = 0;
        for i in 0..count {
            let factor = wide[i].wrapping_mul(self.inverse);
            let mut carry = 0;
            product(factor, words[0], wide[i], &mut carry);
            for (slot, &word) in wide[i + 1..i + count].iter_mut().zip(&words[1..]) {
                *slot = product(factor, word, *slot, &mut carry);
            }
            let top = u128::from(wide[i + count]) + u128::from(carry) + u128::from(extra);
            wide[i + count] = top as u64;
            extra = (top >> 64) as u64;
        }
        let total = &mut out[..count];
        total.copy_from_slice(&wide[count..count * 2]);
        self.settle_slice(total, extra != 0);
    }

    pub fn multiply(&self, left: &W, right: &W) -> W {
        let mut result = small(left, 0);
        self.multiply_into(left.as_ref(), right.as_ref(), result.as_mut());
        result
    }

    pub fn enter(&self, value: &W) -> W {
        self.multiply(value, &self.square)
    }

    pub fn inverse(&self, value: &W) -> W {
        let zero = small(value, 0);
        let (mut a, mut b) = (value.clone(), self.words.clone());
        let (mut x, mut y) = (small(value, 1), zero.clone());
        while a != zero {
            while a.as_ref()[0] & 1 == 0 {
                let zeros = a.as_ref()[0].trailing_zeros().min(63);
                shift(a.as_mut(), zeros, 0);
                self.halve(x.as_mut(), zeros);
            }
            if is_less(a.as_ref(), b.as_ref()) {
                std::mem::swap(&mut a, &mut b);
                std::mem::swap(&mut x, &mut y);
            }
            subtract(a.as_mut(), b.as_ref());
            if subtract(x.as_mut(), y.as_ref()) {
                add(x.as_mut(), self.words.as_ref());
            }
        }
        y
    }

    fn halve(&self, value: &mut [u64], times: u32) {
        let factor = value[0].wrapping_mul(self.inverse) & ((1 << times) - 1);
        let mut carry = 0;
        for (word, &limb) in value.iter_mut().zip(self.words.as_ref()) {
            *word = product(factor, limb, *word, &mut carry);
        }
        shift(value, times, carry);
    }

    pub fn power_with(&self, base: &W, exponent: u64, wide: &mut [u64]) -> W {
        let mut result = self.one.clone();
        let mut scratch = small(base, 0);
        if exponent == 0 {
            return result;
        }
        let bits = 64 - exponent.leading_zeros();
        if exponent.count_ones() <= 4 || bits < 16 {
            for bit in (0..bits).rev() {
                self.square_into(result.as_ref(), scratch.as_mut(), wide);
                std::mem::swap(&mut result, &mut scratch);
                if exponent >> bit & 1 == 1 {
                    self.multiply_into(result.as_ref(), base.as_ref(), scratch.as_mut());
                    std::mem::swap(&mut result, &mut scratch);
                }
            }
            return result;
        }
        let count = self.words.as_ref().len();
        let mut table = vec![0; count * 16];
        table[..count].copy_from_slice(self.one.as_ref());
        table[count..count * 2].copy_from_slice(base.as_ref());
        for idx in 2..16 {
            let (prev, next) = table.split_at_mut(idx * count);
            self.multiply_into(&prev[(idx - 1) * count..], base.as_ref(), &mut next[..count]);
        }
        let windows = bits.div_ceil(4);
        let mut started = false;
        for w in (0..windows).rev() {
            let nibble = ((exponent >> (w * 4)) & 0xf) as usize;
            if started {
                for _ in 0..4 {
                    self.square_into(result.as_ref(), scratch.as_mut(), wide);
                    std::mem::swap(&mut result, &mut scratch);
                }
                if nibble != 0 {
                    let entry = &table[nibble * count..(nibble + 1) * count];
                    self.multiply_into(result.as_ref(), entry, scratch.as_mut());
                    std::mem::swap(&mut result, &mut scratch);
                }
            } else if nibble != 0 {
                result
                    .as_mut()
                    .copy_from_slice(&table[nibble * count..(nibble + 1) * count]);
                started = true;
            }
        }
        result
    }
}

fn shift(value: &mut [u64], times: u32, mut above: u64) {
    for word in value.iter_mut().rev() {
        let next = *word;
        *word = next >> times | above << (64 - times);
        above = next;
    }
}
